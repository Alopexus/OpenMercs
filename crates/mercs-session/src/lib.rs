//! **The simulation's session** (ADR 0111): a mission assembled and stepped
//! with no window, no sound device and no GPU.
//!
//! The client (`mercs-client`) wraps a [`Session`] and draws it; a
//! dedicated server, the tests and the headless replay check (`mercs-headless`)
//! run one alone. The rule for what lives here: **anything whose state feeds
//! the next tick or the checkpoint hash is the simulation's**, and is here;
//! anything that only reads the simulation to draw it, sound it or log it
//! (prop breakage, debris, wading, rotors, walk cycles and footsteps, the
//! run log) stays in the client.
//!
//! - [`Session`]: the runtime, the controller that turns a pilot's actions
//!   into the runtime's input, and the flight being recorded or replayed;
//!   [`Session::step`] is one tick, and [`Session::step_pilots`] one tick
//!   with every pilot's actions (phase 2).
//! - [`assembly`]: a mission built from the archive, in phases the client
//!   interleaves with its own presentation and a server runs back to back.
//! - [`flight_record`]: the flight record's format, its recording and its
//!   replay, and the checkpoint hash.
//! - [`rules`]: the flight's rules as the simulation takes them.
//! - [`launch`]: a campaign launch put into an assembled mission.
//! - [`levers`]: the environment's levers as the assembly reads them, sealed
//!   for a net game; [`net_game`]: a net game's mission from the match's
//!   settings alone.
//! - [`replay`]: a recorded flight's mission built again and flown to its
//!   end with nothing drawn, which `mercs-headless --replay-check` runs.

// A test may measure by the system's own functions; the crate may not (ADR 0317).
#![cfg_attr(test, allow(clippy::disallowed_methods))]

pub mod assembly;
pub mod coop;
pub mod flight_record;
pub mod launch;
pub mod levers;
pub mod net_game;
pub mod net_sheets;
pub mod relief_recipe;
pub mod replay;
pub mod roof_tier_layout;
pub mod rules;
pub mod sheet_package;
pub mod world_repair;

/// **The archive tests that set or read the environment's levers take this
/// first**, so one test's levers never reach another's assembly (the test
/// threads share one environment).
#[cfg(test)]
pub(crate) fn lever_lock() -> std::sync::MutexGuard<'static, ()> {
    static LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
    LOCK.lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

use mercs_app::controller::PlayerController;
use mercs_app::input::ActionState;
use mercs_sim::mission_runtime::{MissionRuntime, StepReport};

use flight_record::{RecordedInput, SimInput};

/// How far the camera can see, in world units.
///
/// **Set by the backdrop rather than by taste.** The skydome reaches about 1.43
/// million units on each horizontal axis, so a far plane inside that clips the sky
/// off at the horizon — which reads as the world ending in a wall of clear colour.
/// The previous value was four times the reference plane's half-extent, and the
/// reference plane is gone.
///
/// The simulation reads it too: a viewer's position ([`SimInput::Viewer`])
/// reaches the effect pool with this range, within which the trail clouds
/// spawn.
pub const VIEW_DISTANCE: f32 = 4_000_000.0;

/// **One mission's simulation**: the runtime, the pilot's controller, and
/// the flight being recorded or replayed.
pub struct Session {
    pub runtime: MissionRuntime,
    /// Pilot 0's controller: single player's one pilot.
    pub controller: PlayerController,
    /// **The controllers of the pilots past 0** (phase 2), `[p - 1]` pilot
    /// `p`'s, each made for his own Mech: empty in single player.
    pub pilot_controllers: Vec<PlayerController>,
    /// The actions the last step took: the pilot's, or a replayed flight's.
    pub actions: ActionState,
    /// **The flight being recorded** (`MERCS_RECORD_FLIGHTS`), written when
    /// the session goes; and **the flight being replayed** (`--replay`),
    /// whose inputs the steps take instead of the pilot's. See
    /// [`flight_record`].
    pub flight_recording: Option<flight_record::Recording>,
    pub flight_playback: Option<flight_record::Playback>,
}

/// **What one step did**, for the presentation that follows it.
pub struct Stepped {
    /// The tick the step started from.
    pub tick: i32,
    /// A replayed flight's inputs applied before the step, in order, each
    /// with the pilot it was for.
    pub replayed: Vec<RecordedInput>,
    /// The runtime's own report of the step.
    pub report: StepReport,
    /// How long the runtime's step took, and the relief tiles and scenery
    /// polygons it built on the way (a stalled step is named by them).
    pub took: std::time::Duration,
    pub relief_tiles_built: usize,
    pub scenery_polygons_added: usize,
}

impl Session {
    /// A session over an assembled runtime, its controller made for the
    /// player's Mech; each pilot past 0 gets a controller made for his.
    #[must_use]
    pub fn new(runtime: MissionRuntime, controller: PlayerController) -> Self {
        let pilot_controllers = runtime
            .pilots
            .iter()
            .skip(1)
            .map(|pilot| PlayerController::new(pilot.mech.spec.torso_pan_limit_degrees))
            .collect();
        let mut session = Self {
            runtime,
            controller,
            pilot_controllers,
            actions: ActionState::default(),
            flight_recording: None,
            flight_playback: None,
        };
        // The one cursor's start (slot 0, ADR 0260) shown from the first
        // frame, before any step.
        session.mirror_cursor();
        session
    }

    /// **One weapon cursor** (`RULE` 133, ADR 0260): each controller is
    /// told the simulation's cursor, so the HUD, Tab and the next step's
    /// input read the cursor the trigger fires, the group keys select and a
    /// release steps. Nothing under the sweep or the walk.
    fn mirror_cursor(&mut self) {
        if !self.runtime.group_keys.one_cursor() {
            return;
        }
        let mut cursors = self
            .runtime
            .pilots
            .iter()
            .map(|pilot| pilot.mech.group_cursor);
        if let Some(cursor) = cursors.next() {
            self.controller.select_weapon(cursor);
        }
        for (controller, cursor) in self.pilot_controllers.iter_mut().zip(cursors) {
            controller.select_weapon(cursor);
        }
    }

    /// **One tick**: a replayed flight's inputs due before it and its
    /// actions in place of `actions`, the actions recorded, the controller's
    /// intent stepped through the runtime, and a checkpoint every
    /// [`flight_record::CHECKPOINT_TICKS`], kept or compared. Pilot 0's
    /// actions: [`Self::step_pilots`] with one.
    pub fn step(&mut self, actions: &ActionState) -> Stepped {
        self.step_pilots(std::slice::from_ref(actions))
    }

    /// **One tick with every pilot's actions** (phase 2): `actions[p]` pilot
    /// `p`'s, each turned into his intent by his own controller, and the
    /// runtime stepped with them all ([`MissionRuntime::step_pilots`]). A
    /// pilot past the end of `actions` asks for nothing this tick.
    ///
    /// A replayed flight's actions are pilot 0's, and a recording keeps
    /// pilot 0's: a flight's record holds one pilot's actions (its inputs
    /// carry their pilot, [`RecordedInput`]).
    pub fn step_pilots(&mut self, actions: &[ActionState]) -> Stepped {
        // **A replayed flight's inputs instead of the pilot's**: those due
        // before this step, then its actions (`flight_record`).
        let tick = self.runtime.tick;
        let replayed = self.flight_playback.as_mut().map(|playback| {
            let due = playback.inputs_at(tick);
            (due, playback.actions_at(tick))
        });
        let mut applied = Vec::new();
        let first = match replayed {
            Some((due, recorded)) => {
                for input in due {
                    self.apply_input_for(input.pilot, input.input);
                    applied.push(input);
                }
                recorded
            }
            None => actions.first().copied().unwrap_or_default(),
        };
        if let Some(recording) = self.flight_recording.as_mut() {
            recording.actions(tick, first);
        }
        // The loop hands the sampled intent to every step of this frame, and the
        // controller converts it into the simulation's own units.
        self.actions = first;
        let mut intents = Vec::with_capacity(self.runtime.pilots.len());
        intents.push(self.controller.intent(&first));
        for (p, controller) in self.pilot_controllers.iter().enumerate() {
            let actions = actions.get(p + 1).copied().unwrap_or_default();
            intents.push(controller.intent(&actions));
        }
        // **A step that stalls is named** (2026-10-12): the headset's worst
        // hitches are steps of 10 to 100 ms, and the leading reading is the
        // relief the simulation builds on demand; each such step logs what
        // it built of it.
        let tiles_before = self.runtime.support.relief().map_or(0, |r| r.tiles_built());
        let scenery_before = self.runtime.scenery_polygons.len();
        let started = std::time::Instant::now();
        let report = self.runtime.step_pilots(&intents);
        let took = started.elapsed();
        // **One weapon cursor** (`RULE` 133, ADR 0260): each controller is
        // told the simulation's cursor after the step.
        self.mirror_cursor();
        let relief_tiles_built =
            self.runtime.support.relief().map_or(0, |r| r.tiles_built()) - tiles_before;
        let scenery_polygons_added = self.runtime.scenery_polygons.len() - scenery_before;
        // **A checkpoint every second**, kept or compared.
        if self.runtime.tick % flight_record::CHECKPOINT_TICKS == 0
            && (self.flight_recording.is_some() || self.flight_playback.is_some())
        {
            let hash = flight_record::state_hash(&self.runtime);
            let tick = self.runtime.tick;
            if let Some(recording) = self.flight_recording.as_mut() {
                recording.checkpoint(tick, hash);
                recording.ended_at(tick);
            }
            if let Some(playback) = self.flight_playback.as_mut() {
                playback.check(tick, hash);
            }
        }
        if let Some(playback) = self.flight_playback.as_mut() {
            playback.announce_end(self.runtime.tick);
        }
        if let Some(recording) = self.flight_recording.as_mut() {
            recording.ended_at(self.runtime.tick);
        }
        Stepped {
            tick,
            replayed: applied,
            report,
            took,
            relief_tiles_built,
            scenery_polygons_added,
        }
    }

    /// **An input the pilot gives the simulation between frames**: applied,
    /// and kept with the tick it acts before when the flight is recorded;
    /// ignored while a recorded flight is replayed, whose own inputs the
    /// steps take (`flight_record`). Whether it took (a formation can be
    /// refused). Pilot 0's: [`Self::sim_input_for`].
    pub fn sim_input(&mut self, input: SimInput) -> bool {
        self.sim_input_for(0, input)
    }

    /// **An input pilot `pilot` gives the simulation between frames**, as
    /// [`Self::sim_input`] does pilot 0's: applied, and kept with its tick
    /// and its pilot when the flight is recorded.
    pub fn sim_input_for(&mut self, pilot: usize, input: SimInput) -> bool {
        if self.flight_playback.is_some() {
            return false;
        }
        let took = self.apply_input_for(pilot, input);
        if let Some(recording) = self.flight_recording.as_mut() {
            recording.input_for(self.runtime.tick, pilot, input);
        }
        took
    }

    /// **What each input does**, live or replayed: pilot 0's
    /// ([`Self::apply_input_for`]).
    pub fn apply_input(&mut self, input: SimInput) -> bool {
        self.apply_input_for(0, input)
    }

    /// **What each input does for pilot `pilot`**, live or replayed. A pilot
    /// the mission does not seat takes nothing. The effects' viewer is one,
    /// pilot 0's (the census's D15): another pilot's eye is refused.
    pub fn apply_input_for(&mut self, pilot: usize, input: SimInput) -> bool {
        use SimInput as I;
        if pilot >= self.runtime.pilots.len() {
            return false;
        }
        let p = pilot;
        let runtime = &mut self.runtime;
        match input {
            // Under `RULE` 133 key `0` (no slot) leaves the one cursor where it
            // is: the original has no key that empties it.
            I::SelectWeapon(None) if runtime.group_keys.one_cursor() => {
                return false;
            }
            I::SelectWeapon(slot) => match p.checked_sub(1) {
                None => self.controller.select_weapon(slot),
                Some(other) => match self.pilot_controllers.get_mut(other) {
                    Some(controller) => controller.select_weapon(slot),
                    None => return false,
                },
            },
            I::TargetNearest => {
                runtime.target_nearest_enemy(p);
            }
            I::TargetNext => {
                runtime.step_target(p, true);
            }
            I::TargetPrevious => {
                runtime.step_target(p, false);
            }
            I::TargetAtReticle => {
                runtime.target_at_reticle(p);
            }
            I::TargetFriendly => {
                runtime.target_friendly(p);
            }
            I::ClearTarget => runtime.clear_target(p),
            I::Inspect => runtime.request_inspect(p),
            I::NavPoint { forward } => {
                runtime.step_navpoint(
                    p,
                    if forward {
                        mercs_sim::sensors::RingStep::Forward
                    } else {
                        mercs_sim::sensors::RingStep::Backward
                    },
                );
            }
            I::Autopilot => runtime.request_autopilot_toggle(p),
            I::PowerToggle => runtime.request_power_toggle(p),
            I::ShutdownOverride => runtime.request_shutdown_override(p),
            I::JettisonAmmo => runtime.request_jettison(p),
            I::Eject => runtime.request_eject(p),
            I::Regenerate => runtime.request_regeneration(p),
            I::ToggleAms => runtime.request_ams_toggle(p),
            I::AddressPoint(addressee) => runtime.address_point(p, addressee),
            I::IssueOrder { addressee, command } => {
                runtime.issue_order(p, addressee, command);
            }
            I::ChangeFormation(index) => return runtime.change_formation(p, index),
            I::Viewer([x, y, z]) => {
                if p != 0 {
                    return false;
                }
                runtime
                    .effects
                    .set_viewer(mercs_sim::movement::Vector3 { x, y, z }, VIEW_DISTANCE);
            }
        }
        true
    }
}
