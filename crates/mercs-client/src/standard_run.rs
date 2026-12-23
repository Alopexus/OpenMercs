//! **The standard performance run** (task B3 of
//! [the Enhanced world and VR plan](../../../docs/PLAN_ENHANCED_WORLD_AND_VR.md)):
//! one scripted Catapult flight on `sig2scn1`, recorded once and replayed
//! under the profile at fixed settings, so that every stream measures the
//! same frames and reports against one baseline (`docs/perf/baseline.md`).
//!
//! **Nobody flies it.** The pilot is [`LEGS`] and [`INPUTS`]: the reactor's
//! start-up, a walk, turns both ways, the torso swept across the world and
//! tilted up and down, a target taken and three weapons fired in bursts, a
//! reverse, and a look round standing still, seventy seconds in all. The
//! torso's twist is a rate, so a second of it reaches the stop.
//!
//! `--record-standard-run <file>` steps it with no window and writes an
//! ordinary recorded flight (`flight_record`), its
//! ruleset and presentation resolved from the environment as any flight's
//! are, so the Classic and the Enhanced runs are two recordings of the same
//! script. `--selftest --replay <file>` with `MERCS_SELFTEST_PROFILE` then
//! composes the cockpit view of every frame offscreen at
//! `MERCS_RESOLUTION`, and the recording's checkpoints say whether the
//! build replayed the flight it was given (`tools/perf/baseline.py`).
//!
//! **The frames are the self-test's**: sixty a second of 16,667 µs each
//! through a [`Session`], the palette's frame after each, as the self-test's
//! loop has them, so a replay steps exactly what was recorded and ends on
//! the recording's last tick. The camera's eye reaches the simulation every
//! [`VIEWER_FRAMES`] frames, where the window's loop hands it every frame
//! (the missile trails spawn only within its reach): a tenth of a second
//! keeps the file small, and a replay feeds whatever was recorded.
//!
//! **A second script for the Classic rules** (the owner's answer to wave
//! 1's Q13): under them the standard script's Catapult is destroyed 25 s in
//! on `sig2scn1`, so [`CLASSIC_RULES_LEGS`] flies the same stretches turned
//! away from that map's hostiles, and `MERCS_STANDARD_RUN_SCRIPT=classic-rules`
//! records it ([`Script`]).
use std::path::Path;

use mercs_app::clock::StepAccumulator;
use mercs_app::input::ActionState;
use mercs_app::replay::Recorder;
use mercs_app::session::{Frame, Session};
use mercs_campaign::ruleset::{Rules, Ruleset};
use mercs_render::camera::ViewMode;

use crate::flight_record::SimInput;
use crate::{audio, build_mission};

/// The mission the run flies.
pub const SCENE: &str = "sig2scn1";
/// **The same script on another map** (F3 measured the world renderer on
/// `lut4scn1` and `bet1scn1`): `MERCS_STANDARD_RUN_SCENE=<scene>` when
/// recording. A replay flies whatever scene its recording names.
pub const SCENE_LEVER: &str = "MERCS_STANDARD_RUN_SCENE";

/// The scene a recording flies: [`SCENE_LEVER`]'s where it is set, else
/// [`SCENE`].
#[must_use]
pub fn scene() -> String {
    std::env::var(SCENE_LEVER)
        .ok()
        .map(|v| v.trim().to_ascii_lowercase())
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| SCENE.to_owned())
}
/// The player's Mech, the remade cockpit being the batch's test platform.
pub const MECH: &str = "catapult";
/// How long the run is, seconds: a multiple of ten, the profile's fold.
pub const SECONDS: u32 = 70;
/// Frames a second, and each frame's length, as the self-test's loop.
const FRAMES_PER_SECOND: u32 = 60;
const FRAME_MICROS: u64 = 16_667;
/// How often the camera's eye is handed to the simulation, frames.
pub const VIEWER_FRAMES: u32 = 6;

/// **A stretch of the flight**: from `from` seconds, these controls held
/// until the next stretch.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Leg {
    pub from: f32,
    pub throttle: f32,
    pub reverse: bool,
    pub turn: f32,
    pub pan: f32,
    pub tilt: f32,
    pub fire: bool,
}

const fn leg(from: f32, throttle: f32, turn: f32, pan: f32, tilt: f32, fire: bool) -> Leg {
    Leg {
        from,
        throttle,
        reverse: false,
        turn,
        pan,
        tilt,
        fire,
    }
}

/// **The pilot's controls, stretch by stretch.**
pub const LEGS: [Leg; 34] = [
    // The reactor's start-up: a mission opens powered down.
    leg(0.0, 0.0, 0.0, 0.0, 0.0, false),
    // Walk straight ahead, then turn left at a walk.
    leg(9.0, 1.0, 0.0, 0.0, 0.0, false),
    leg(16.0, 1.0, -1.0, 0.0, 0.0, false),
    // Slower, the torso swept right, left and back across the world.
    leg(22.0, 0.6, 0.0, 1.0, 0.0, false),
    leg(24.0, 0.6, 0.0, -1.0, 0.0, false),
    leg(28.0, 0.6, 0.0, 1.0, 0.0, false),
    leg(30.0, 0.6, 0.0, 0.0, 0.0, false),
    // The first weapon in bursts.
    leg(31.0, 0.6, 0.0, 0.0, 0.0, true),
    leg(32.0, 0.6, 0.0, 0.0, 0.0, false),
    leg(33.0, 0.6, 0.0, 0.0, 0.0, true),
    leg(34.0, 0.6, 0.0, 0.0, 0.0, false),
    leg(35.0, 0.6, 0.0, 0.0, 0.0, true),
    leg(36.0, 0.6, 0.0, 0.0, 0.0, false),
    // The second, turning right at full throttle.
    leg(37.0, 1.0, 1.0, 0.0, 0.0, true),
    leg(38.5, 1.0, 1.0, 0.0, 0.0, false),
    leg(40.0, 1.0, 1.0, 0.0, 0.0, true),
    leg(41.5, 1.0, 1.0, 0.0, 0.0, false),
    // Looking up, left, down, right and level again, slowly walking.
    leg(43.0, 0.4, 0.0, 0.0, 1.0, false),
    leg(44.0, 0.4, 0.0, -1.0, 0.0, false),
    leg(46.0, 0.4, 0.0, 0.0, -1.0, false),
    leg(48.0, 0.4, 0.0, 1.0, 0.0, false),
    leg(50.0, 0.4, 0.0, 0.0, 1.0, false),
    // The third weapon in bursts, a gentle left turn.
    leg(51.0, 1.0, -0.5, 0.0, 0.0, false),
    leg(52.0, 1.0, -0.5, 0.0, 0.0, true),
    leg(53.0, 1.0, -0.5, 0.0, 0.0, false),
    leg(54.0, 1.0, -0.5, 0.0, 0.0, true),
    leg(55.0, 1.0, -0.5, 0.0, 0.0, false),
    leg(56.0, 1.0, -0.5, 0.0, 0.0, true),
    leg(57.0, 1.0, -0.5, 0.0, 0.0, false),
    // Backing off at half throttle.
    Leg {
        reverse: true,
        ..leg(58.0, 0.5, 0.0, 0.0, 0.0, false)
    },
    // Standing still, the torso swept right, left and back.
    leg(62.0, 0.0, 0.0, 1.0, 0.0, false),
    leg(64.0, 0.0, 0.0, -1.0, 0.0, false),
    leg(67.0, 0.0, 0.0, 1.0, 0.0, false),
    leg(68.5, 0.0, 0.0, 0.0, 0.0, false),
];

/// **The pilot's keys**, at the second each is pressed: targets taken and
/// weapons chosen.
pub const INPUTS: [(f32, SimInput); 7] = [
    (9.0, SimInput::TargetNearest),
    (31.0, SimInput::SelectWeapon(Some(0))),
    (37.0, SimInput::SelectWeapon(Some(1))),
    (45.0, SimInput::TargetNext),
    (51.0, SimInput::SelectWeapon(Some(2))),
    (56.0, SimInput::TargetNearest),
    (62.0, SimInput::SelectWeapon(Some(0))),
];

/// **The Classic-rules script**: [`LEGS`] with three turns changed, so the
/// Catapult lives through the run under the Classic rules.
///
/// Why: on `sig2scn1` the standard walk leads west, toward the map's
/// hostiles: two pairs of Mechs standing still about 160 m north-west of
/// the spawn (groups 6 and 7), and one that sets off toward the player 21 s
/// in from 310 m west (group 1). Under the Classic rules (the authored
/// armour, not doubled) three hits from the west, all on the rear,
/// destroyed the Catapult 25.4 s in, about 100 m from the standing pairs,
/// before it fired a shot. The changes, each to keep the walk heading east,
/// away from them:
/// - 9 to 11 s: the walk opens with a half turn right (a turn at full
///   throttle is about 90° a second), then goes straight;
/// - 16 to 22 s: the left turn is one circle (4 s) and 2 s straight, where
///   the standard's one and a half circles end facing back;
/// - 37 to 43 s: the right turn while firing is one circle (4 s) and the
///   rest straight, for the same reason.
///
/// Everything else (the start-up, the sweeps, the three weapons in bursts,
/// the looks, the reverse, the look round standing) is the standard's, at
/// the same seconds, and so are the keys ([`CLASSIC_RULES_INPUTS`]).
/// Recorded under the Classic rules on the three maps, the Catapult ends
/// with 229 of its 264 points of armour and structure on `sig2scn1` (the
/// long-range fire at 24 to 31 s breaches the centre torso's rear) and
/// untouched on `lut4scn1` and `bet1scn1`.
pub const CLASSIC_RULES_LEGS: [Leg; 37] = [
    leg(0.0, 0.0, 0.0, 0.0, 0.0, false),
    // A half turn right, then the walk straight ahead and a full circle
    // left.
    leg(9.0, 1.0, 1.0, 0.0, 0.0, false),
    leg(11.0, 1.0, 0.0, 0.0, 0.0, false),
    leg(16.0, 1.0, -1.0, 0.0, 0.0, false),
    leg(20.0, 1.0, 0.0, 0.0, 0.0, false),
    leg(22.0, 0.6, 0.0, 1.0, 0.0, false),
    leg(24.0, 0.6, 0.0, -1.0, 0.0, false),
    leg(28.0, 0.6, 0.0, 1.0, 0.0, false),
    leg(30.0, 0.6, 0.0, 0.0, 0.0, false),
    leg(31.0, 0.6, 0.0, 0.0, 0.0, true),
    leg(32.0, 0.6, 0.0, 0.0, 0.0, false),
    leg(33.0, 0.6, 0.0, 0.0, 0.0, true),
    leg(34.0, 0.6, 0.0, 0.0, 0.0, false),
    leg(35.0, 0.6, 0.0, 0.0, 0.0, true),
    leg(36.0, 0.6, 0.0, 0.0, 0.0, false),
    // The second weapon: a full circle right, then straight.
    leg(37.0, 1.0, 1.0, 0.0, 0.0, true),
    leg(38.5, 1.0, 1.0, 0.0, 0.0, false),
    leg(40.0, 1.0, 1.0, 0.0, 0.0, true),
    leg(41.0, 1.0, 0.0, 0.0, 0.0, true),
    leg(41.5, 1.0, 0.0, 0.0, 0.0, false),
    leg(43.0, 0.4, 0.0, 0.0, 1.0, false),
    leg(44.0, 0.4, 0.0, -1.0, 0.0, false),
    leg(46.0, 0.4, 0.0, 0.0, -1.0, false),
    leg(48.0, 0.4, 0.0, 1.0, 0.0, false),
    leg(50.0, 0.4, 0.0, 0.0, 1.0, false),
    leg(51.0, 1.0, -0.5, 0.0, 0.0, false),
    leg(52.0, 1.0, -0.5, 0.0, 0.0, true),
    leg(53.0, 1.0, -0.5, 0.0, 0.0, false),
    leg(54.0, 1.0, -0.5, 0.0, 0.0, true),
    leg(55.0, 1.0, -0.5, 0.0, 0.0, false),
    leg(56.0, 1.0, -0.5, 0.0, 0.0, true),
    leg(57.0, 1.0, -0.5, 0.0, 0.0, false),
    Leg {
        reverse: true,
        ..leg(58.0, 0.5, 0.0, 0.0, 0.0, false)
    },
    leg(62.0, 0.0, 0.0, 1.0, 0.0, false),
    leg(64.0, 0.0, 0.0, -1.0, 0.0, false),
    leg(67.0, 0.0, 0.0, 1.0, 0.0, false),
    leg(68.5, 0.0, 0.0, 0.0, 0.0, false),
];

/// The Classic-rules script's keys: the standard's.
pub const CLASSIC_RULES_INPUTS: [(f32, SimInput); 7] = INPUTS;

/// The frame a second falls on.
fn frame_of(seconds: f32) -> u32 {
    (seconds * FRAMES_PER_SECOND as f32).round() as u32
}

/// **Which script a recording flies**: `MERCS_STANDARD_RUN_SCRIPT=<name>`
/// when recording, [`Script::Standard`] when unset. A replay flies whatever
/// was recorded, so the lever matters only to `--record-standard-run`.
pub const SCRIPT_LEVER: &str = "MERCS_STANDARD_RUN_SCRIPT";

/// **The scripts the run can fly.**
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Script {
    /// [`LEGS`] and [`INPUTS`], recorded under the Enhanced rules for both
    /// presentations.
    Standard,
    /// [`CLASSIC_RULES_LEGS`] and [`CLASSIC_RULES_INPUTS`], recorded under
    /// the Classic rules, where the standard script's Catapult is destroyed
    /// 25 s in on `sig2scn1`.
    ClassicRules,
}

impl Script {
    /// The script [`SCRIPT_LEVER`] names, or `Err` with what it said.
    pub fn from_env() -> Result<Self, String> {
        match std::env::var(SCRIPT_LEVER) {
            Err(_) => Ok(Self::Standard),
            Ok(v) => Self::named(&v).ok_or(v),
        }
    }

    /// The script a name spells, as [`Self::name`] writes it.
    #[must_use]
    pub fn named(name: &str) -> Option<Self> {
        match name.trim().to_ascii_lowercase().as_str() {
            "" | "standard" => Some(Self::Standard),
            "classic-rules" => Some(Self::ClassicRules),
            _ => None,
        }
    }

    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Standard => "standard",
            Self::ClassicRules => "classic-rules",
        }
    }

    #[must_use]
    pub fn legs(self) -> &'static [Leg] {
        match self {
            Self::Standard => &LEGS,
            Self::ClassicRules => &CLASSIC_RULES_LEGS,
        }
    }

    #[must_use]
    pub fn inputs(self) -> &'static [(f32, SimInput)] {
        match self {
            Self::Standard => &INPUTS,
            Self::ClassicRules => &CLASSIC_RULES_INPUTS,
        }
    }

    /// **The controls held through `frame`.**
    #[must_use]
    pub fn actions_at(self, frame: u32) -> ActionState {
        let legs = self.legs();
        let at = legs.partition_point(|leg| frame_of(leg.from) <= frame);
        let leg = legs[at.saturating_sub(1)];
        ActionState {
            throttle: leg.throttle,
            reverse: leg.reverse,
            turn: leg.turn,
            torso_pan: leg.pan,
            torso_tilt: leg.tilt,
            fire: leg.fire,
            ..ActionState::default()
        }
    }
}

/// **The self-test's length for a replayed flight**, seconds: enough of
/// its frames to reach the recording's last tick.
#[must_use]
pub fn seconds_of(end_tick: i32) -> u32 {
    let micros =
        u64::try_from(end_tick.max(0)).unwrap_or(0) * mercs_app::SIMULATION_STEP_MICROSECONDS;
    let frames = micros.div_ceil(FRAME_MICROS);
    u32::try_from(frames.div_ceil(u64::from(FRAMES_PER_SECOND)))
        .unwrap_or(u32::MAX)
        .max(1)
}

/// **The run recorded** to `out`, with no window and no sound; whether it
/// was written. Prints where the Mech was every ten seconds and a summary.
pub fn record(bytes: &[u8], path: &str, out: &Path) -> bool {
    let scene = scene();
    let script = match Script::from_env() {
        Ok(script) => script,
        Err(name) => {
            eprintln!("standard run: {SCRIPT_LEVER}={name} names no script");
            return false;
        }
    };
    let arguments = vec![scene.clone(), "--mech".to_owned(), MECH.to_owned()];
    let sound = audio::SoundHost::null(bytes);
    let Some(built) = build_mission(bytes, path, &arguments, Some(MECH.to_owned()), None, sound)
    else {
        eprintln!("standard run: {scene} did not assemble");
        return false;
    };
    println!(
        "standard run: recording the {} script on {scene}",
        script.name()
    );
    let mut client = built.client;
    let folder = out
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    // Ours, in place of any the graphics settings started (dropped unwritten:
    // nothing has been stepped).
    client.flight_recording = crate::flight_recording(
        folder,
        &built.scene,
        bytes.len(),
        &arguments,
        Some(MECH.to_owned()),
        None,
        &client.runtime,
    );
    let Some(recording) = client.flight_recording.as_mut() else {
        return false;
    };
    // The remade sheets it collides with, under the relief rule and the
    // world assets lever (W5), so its replay collides with the same.
    recording
        .flight
        .header
        .set_remade_sheets(&built.sheets.records);
    // And the recipe its ground relief is built by (N09), as a flight's
    // recording names it, so a replay past the cap keeps its ground.
    if ruleset_of(&recording.flight.header)
        .is_some_and(|r| r.rules.ground_relief == mercs_campaign::ruleset::GroundRelief::Detailed)
    {
        recording
            .flight
            .header
            .set_relief_recipe(Some(crate::relief_recipe::in_force().version()));
    }
    // **The Classic-rules script is for the Classic rules**: it was shaped
    // to keep the Catapult alive under them, and a recording under any
    // other would be a third flight under the Enhanced column's rules.
    if script == Script::ClassicRules {
        let rules = ruleset_of(&recording.flight.header).map(|r| r.rules);
        if rules != Some(Rules::CLASSIC) {
            eprintln!(
                "standard run: the {} script is recorded under the Classic rules, not {rules:?}",
                script.name()
            );
            // Dropped unwritten: nothing has been stepped.
            return false;
        }
    }
    recording.path = out.to_path_buf();
    let mut session = Session::new(StepAccumulator::new(
        mercs_app::SIMULATION_STEP_MICROSECONDS,
        64,
    ));
    let mut recorder = Recorder::new(0);
    let mut next_input = 0;
    for frame in 0..SECONDS * FRAMES_PER_SECOND {
        while let Some((at, input)) = script.inputs().get(next_input)
            && frame_of(*at) <= frame
        {
            if !client.sim_input(*input) {
                println!("standard run: {input:?} at {at} s was refused");
            }
            next_input += 1;
        }
        if let Frame::Stepped(due) = session.frame(
            &mut client,
            &mut recorder,
            FRAME_MICROS,
            script.actions_at(frame),
        ) {
            // The self-test's frame hooks, so a replay under it meets the
            // state this recording left.
            client.sky.advance(due);
            let at = client.runtime.pilots[0].mech.position;
            client.hud_frame_ticks.set(Some(due as i32));
            if let Some(refused) = client.frame_palette([at.x, at.z], due) {
                println!("standard run: {refused}");
            }
        }
        if frame % VIEWER_FRAMES == 0 {
            let eye = client.viewer_eye(ViewMode::Cockpit);
            client.sim_input(SimInput::Viewer([eye.x, eye.y, eye.z]));
        }
        if (frame + 1) % (10 * FRAMES_PER_SECOND) == 0 {
            report(&client, (frame + 1) / FRAMES_PER_SECOND);
        }
    }
    let Some(recording) = client.flight_recording.take() else {
        return false;
    };
    let flight = &recording.flight;
    println!(
        "standard run: {} s, {} ticks, {} action changes, {} inputs, {} checkpoints; {} shots fired, {} impacts; the Catapult {}",
        SECONDS,
        flight.end_tick,
        flight.actions.len(),
        flight.inputs.len(),
        flight.checkpoints.len(),
        client.shot_tally.fired,
        client.shot_tally.impacts,
        if client.runtime.pilots[0].mech.destroyed {
            "destroyed"
        } else {
            "alive at the end"
        }
    );
    // Written as it drops.
    drop(recording);
    out.is_file()
}

/// Where the run stands, a line every ten seconds: with the armour and
/// structure left (the eight sections' sums) and the nearest standing Mech
/// of another group, which is what decides whether a script lives.
fn report(client: &crate::Client, second: u32) {
    let runtime = &client.runtime;
    let mech = &runtime.pilots[0].mech;
    let armour: f32 = mech
        .sections
        .iter()
        .map(|s| s.front_armor.max(0.0) + s.rear_armor.max(0.0))
        .sum();
    let structure: f32 = mech.sections.iter().map(|s| s.internal.max(0.0)).sum();
    let nearest = runtime
        .ai
        .iter()
        .filter(|ai| ai.group != runtime.pilots[0].group && !ai.mech.destroyed)
        .map(|ai| {
            let (dx, dz) = (
                ai.mech.position.x - mech.position.x,
                ai.mech.position.z - mech.position.z,
            );
            (dx.hypot(dz), ai.group)
        })
        .min_by(|a, b| a.0.total_cmp(&b.0));
    let nearest = nearest.map_or_else(
        || "none".to_owned(),
        |(range, group)| format!("{range:.0} (group {group})"),
    );
    println!(
        "standard run: t={second}s tick {} at ({:.0}, {:.0}, {:.0}) heading {:.1} torso {:+.1} power {} heat {:.1} target {:?} armour {armour:.0} structure {structure:.0} nearest other Mech {nearest} destroyed {}",
        runtime.tick,
        mech.position.x,
        mech.position.y,
        mech.position.z,
        mech.heading_degrees,
        mech.torso_pan_ramp.current,
        mech.power.state,
        mech.heat.current,
        runtime.pilots[0].lock,
        mech.destroyed
    );
}

/// The ruleset a recording's header was resolved under, if it decodes.
fn ruleset_of(header: &crate::flight_record::Header) -> Option<Ruleset> {
    let bytes = crate::flight_record::from_hex(&header.ruleset).ok()?;
    mercs_campaign::save::decode_ruleset(&bytes).ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::flight_record;

    const SCRIPTS: [Script; 2] = [Script::Standard, Script::ClassicRules];

    /// **Each script is in order and inside the run**, and it changes the
    /// controls seldom enough that the recording stays small: the actions
    /// are kept only where they change.
    #[test]
    fn the_script_is_in_order_and_inside_the_run() {
        assert_eq!(SECONDS % 10, 0, "the profile folds every ten seconds");
        let last = SECONDS * FRAMES_PER_SECOND;
        for script in SCRIPTS {
            let (legs, inputs) = (script.legs(), script.inputs());
            assert_eq!(legs[0].from, 0.0, "{script:?}: the run starts on a stretch");
            for pair in legs.windows(2) {
                assert!(frame_of(pair[0].from) < frame_of(pair[1].from), "{pair:?}");
            }
            for pair in inputs.windows(2) {
                assert!(pair[0].0 <= pair[1].0, "{pair:?}");
            }
            assert!(legs.iter().all(|leg| frame_of(leg.from) < last));
            assert!(inputs.iter().all(|(at, _)| frame_of(*at) < last));
            let changes = (1..last)
                .filter(|&f| script.actions_at(f) != script.actions_at(f - 1))
                .count();
            assert_eq!(changes, legs.len() - 1, "{script:?}: one change a stretch");
        }
    }

    /// **A stretch's controls hold until the next**, the reverse with them.
    #[test]
    fn a_stretch_holds_until_the_next() {
        for script in SCRIPTS {
            let actions_at = |frame| script.actions_at(frame);
            assert_eq!(actions_at(0), ActionState::default());
            assert_eq!(actions_at(frame_of(9.0) - 1), ActionState::default());
            assert_eq!(actions_at(frame_of(9.0)).throttle, 1.0);
            let firing = actions_at(frame_of(31.5));
            assert!(firing.fire && (firing.throttle - 0.6).abs() < 1e-6);
            assert!(!actions_at(frame_of(32.0)).fire);
            let backing = actions_at(frame_of(60.0));
            assert!(backing.reverse && (backing.throttle - 0.5).abs() < 1e-6);
            assert_eq!(
                actions_at(SECONDS * FRAMES_PER_SECOND - 1),
                ActionState::default()
            );
        }
    }

    /// **The Classic-rules script is the standard one with three turns
    /// changed**: the two differ only within 9 to 11 s, 16 to 22 s and 37 to
    /// 43 s, only in the turn, and press the same keys at the same seconds.
    #[test]
    fn the_classic_rules_script_differs_only_in_three_turns() {
        let changed = [(9.0, 11.0), (16.0, 22.0), (37.0, 43.0)];
        for frame in 0..SECONDS * FRAMES_PER_SECOND {
            let (standard, classic) = (
                Script::Standard.actions_at(frame),
                Script::ClassicRules.actions_at(frame),
            );
            let inside = changed
                .iter()
                .any(|&(from, to)| frame_of(from) <= frame && frame < frame_of(to));
            if inside {
                assert_eq!(
                    ActionState {
                        turn: standard.turn,
                        ..classic
                    },
                    standard,
                    "frame {frame}: only the turn"
                );
            } else {
                assert_eq!(classic, standard, "frame {frame}");
            }
        }
        assert_eq!(Script::ClassicRules.inputs(), Script::Standard.inputs());
        // The first walk turns right, away from sig2scn1's hostiles.
        assert!(Script::ClassicRules.actions_at(frame_of(10.0)).turn > 0.0);
    }

    /// **The lever spells a script by its name**, and an unknown one is
    /// refused rather than read as the standard.
    #[test]
    fn the_lever_names_a_script() {
        for script in SCRIPTS {
            assert_eq!(Script::named(script.name()), Some(script));
        }
        assert_eq!(Script::named(""), Some(Script::Standard));
        assert_eq!(Script::named(" Classic-Rules "), Some(Script::ClassicRules));
        assert_eq!(Script::named("classic"), None);
    }

    /// **A replay runs long enough to reach its last tick**: the run's own
    /// length, the self-test's frames stepping as the recording did.
    #[test]
    fn a_replay_runs_to_the_recordings_end() {
        let mut clock = StepAccumulator::new(mercs_app::SIMULATION_STEP_MICROSECONDS, 64);
        let mut ticks = 0i32;
        for _ in 0..SECONDS * FRAMES_PER_SECOND {
            ticks += clock.advance(FRAME_MICROS) as i32;
        }
        assert_eq!(seconds_of(ticks), SECONDS);
        assert_eq!(seconds_of(0), 1);
        assert_eq!(seconds_of(1), 1);
    }

    /// **The committed recordings still replay at this commit**
    /// (`tools/perf/standard-run`): every checkpoint matches, so the
    /// baseline's figures are flown over the flight they were recorded
    /// from. A change to the simulation fails it; record the flights again
    /// (`python tools/perf/baseline.py record`) and say so where the
    /// figures are reported. The two presets fly the same flight, on
    /// `sig2scn1` and on the two maps F3 measured the world renderer on.
    /// **The Classic-rules recording** (the owner's Q13) flies its own
    /// script under the Classic rules and presentation, and its Catapult is
    /// alive at the end too. **The ground detail recordings** (G3) fly the
    /// standard script on `sig2scn1` over the relief.
    #[test]
    #[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
    fn the_committed_standard_runs_replay_to_every_checkpoint() {
        for scene in [SCENE, "lut4scn1", "bet1scn1"] {
            replays_to_every_checkpoint(scene);
        }
        ground_on_replays_to_every_checkpoint();
    }

    /// **Why a recording keeps its own hull** (wave 5, A5; `RULE` version
    /// 16): each committed `sig2scn1` flight, recorded before the realigned
    /// hull's volumes followed its drawing, replayed once as recorded (every
    /// checkpoint) and once with its ruleset rewritten to the corrected hull,
    /// the control. The control's checkpoints are counted, not asserted: a
    /// flight that never meets the hulls matches either way, and the count
    /// says which flights the version protects.
    #[test]
    #[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
    fn a_recording_replays_with_the_hull_it_was_flown_with() {
        use mercs_app::runner::Simulation;
        use mercs_campaign::ruleset::HullAlignment;
        let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ");
        let bytes = std::fs::read(&path).expect("the archive");
        let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tools/perf/standard-run");
        for name in [
            "classic",
            "enhanced",
            "classic-rules",
            "classic-ground-on",
            "enhanced-ground-on",
        ] {
            let flight = flight_record::Flight::load(&folder.join(format!("{name}.flight.json")))
                .expect("the recording");
            let recorded = ruleset_of(&flight.header).expect("its ruleset");
            assert_eq!(recorded.rules.hull_alignment, HullAlignment::Authored);
            let mut corrected = flight.clone();
            corrected.header.ruleset = flight_record::to_hex(
                &mercs_campaign::save::encode_ruleset(&mercs_campaign::ruleset::Ruleset {
                    rules: mercs_campaign::ruleset::Rules {
                        hull_alignment: HullAlignment::Realigned,
                        ..recorded.rules
                    },
                    ..recorded
                }),
            );
            let mut matched = Vec::new();
            for replayed in [flight, corrected] {
                let (end, checkpoints) = (replayed.end_tick, replayed.checkpoints.len());
                let sound = audio::SoundHost::null(&bytes);
                let mut built = crate::replay_mission(&bytes, &path, replayed, sound)
                    .expect("its mission builds");
                let idle = ActionState::default();
                while built.client.runtime.tick < end {
                    built.client.step(&idle);
                }
                let playback = built.client.flight_playback.take().expect("a playback");
                matched.push((playback.matched, checkpoints, playback.diverged_at));
            }
            println!(
                "{name}: as recorded {} of {}; with the corrected hull {} of {} (drift at {:?})",
                matched[0].0, matched[0].1, matched[1].0, matched[1].1, matched[1].2
            );
            assert_eq!(matched[0].0, matched[0].1, "{name}: as recorded, every one");
            assert_eq!(matched[0].2, None, "{name}: as recorded, no drift");
        }
    }

    /// **The ground detail recordings** (G3, ADR 0048,
    /// `<preset>-ground-on.flight.json`): the standard script on `sig2scn1`
    /// under each preset's rules with the relief on at its starting
    /// strength. Each replays every checkpoint of its own and parts from its
    /// flat floor's flight, and the two presets fly one flight.
    fn ground_on_replays_to_every_checkpoint() {
        use mercs_app::runner::Simulation;
        use mercs_campaign::ruleset::{GROUND_RELIEF_STRENGTH, GroundRelief};
        let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ");
        let bytes = std::fs::read(&path).expect("the archive");
        let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tools/perf/standard-run");
        let mut hashes = Vec::new();
        for preset in ["classic", "enhanced"] {
            let label = format!("{SCENE} {preset} ground on");
            let load = |name: String| flight_record::Flight::load(&folder.join(name));
            let flight = load(format!("{preset}-ground-on.flight.json")).expect("the recording");
            let flat = load(format!("{preset}.flight.json")).expect("the flat recording");
            assert_eq!(
                flight.header.arguments.first().map(String::as_str),
                Some(SCENE),
                "{label}: recorded on {SCENE}"
            );
            let ruleset = ruleset_of(&flight.header).expect("its ruleset");
            // Recorded before the missile lock's rule (14): the lock as
            // recorded, the selected weapon's (ADR 0051); and before the
            // hull's volumes followed it (16): authored; and before the lock's
            // sight line (18): the original's lock through anything; and
            // before the nuke markers were passed through (20): solid; and
            // before a NARC hit planted its beacon (21): none; and before the
            // stray wreck part was gathered in (23): authored; and before the
            // missiles steered as the original's (25): the sphere's centre;
            // and before an empty section stood until struck (27): lost; and
            // before a lost leg granted a disable objective (28): the deadline;
            // and before the AI was taught the relief (29): the recovered AI;
            // and before the pair test compared origins, the flyers were drawn
            // and a head kill threw the head (30): positions, rest height, kept.
            // and before sig2's power plant was settled (31): authored;
            // and before a dead flyer fell and a walk-off fell by gravity
            // (32): hovering and following; and before buz1's mesa came down
            // (34): the tall mesa; and before a splash measured from the
            // origin and a wreck's fire followed it (36): from the position,
            // V10's fire.
            // (34): the tall mesa; and before the path tasks' corrections
            // (38): as before.
            assert_eq!(
                ruleset.rules,
                Rules {
                    ground_relief: GroundRelief::Detailed,
                    ground_relief_strength: GROUND_RELIEF_STRENGTH,
                    relief_ai: mercs_campaign::ruleset::ReliefAi::Recovered,
                    pair_frame: mercs_campaign::ruleset::PairFrame::Positions,
                    flyer_class: mercs_campaign::ruleset::FlyerClass::RestHeight,
                    head_throw: mercs_campaign::ruleset::HeadThrow::Kept,
                    structure_footing: mercs_campaign::ruleset::StructureFooting::Authored,
                    flyer_wrecks: mercs_campaign::ruleset::FlyerWrecks::Hover,
                    walk_off: mercs_campaign::ruleset::WalkOff::Follow,
                    buz1_mesa: mercs_campaign::ruleset::Buz1Mesa::Authored,
                    splash_centre: mercs_campaign::ruleset::SplashCentre::Position,
                    wreck_burn: mercs_campaign::ruleset::WreckBurn::AtDeath,
                    ai_probe: mercs_campaign::ruleset::AiProbe::Level,
                    path_repairs: mercs_campaign::ruleset::PathRepairs::Before,
                    // And before G9's (43): the AI on the compiled 1.0 and
                    // spa2 as it ran.
                    actor_gravity: mercs_campaign::ruleset::ActorGravity::Standard,
                    spa2_repairs: mercs_campaign::ruleset::Spa2Repairs::Before,
                    // And before G10's (46): every spawn left to fall.
                    spawn_drop: mercs_campaign::ruleset::SpawnDrop::Fall,
                    // And before G11's (49): the jump gate asked of every
                    // class.
                    manoeuvre_gate: mercs_campaign::ruleset::ManoeuvreGate::Every,
                    // And before R10's (50): the recovered steering.
                    ai_steering: mercs_campaign::ruleset::AiSteering::Recovered,
                    // And before G12's (52): the mission tables as authored.
                    objective_repairs: mercs_campaign::ruleset::ObjectiveRepairs::Authored,
                    // And before R11's (54): the authored start and the
                    // centre's side.
                    spawn_placement: mercs_campaign::ruleset::SpawnPlacement::Authored,
                    obstacle_side: mercs_campaign::ruleset::ObstacleSide::Centre,
                    // And before W15's (55): a destroyed static still
                    // swept and stood on, an overhang stood on.
                    world_collision: mercs_campaign::ruleset::WorldCollision::Before,
                    // And before R11's follow-up (56): the hand-back.
                    ai_hold: mercs_campaign::ruleset::AiHold::HandedBack,
                    // And before R11's second follow-up (57): every probe from
                    // the actor's centre.
                    ai_reach: mercs_campaign::ruleset::AiReach::FromCentre,
                    // And before D9 (59): a splash's heat delivered.
                    splash_heat: mercs_campaign::ruleset::SplashHeat::Delivered,
                    // And before R12 (60): R11's start beside a building alone.
                    spawn_clear: mercs_campaign::ruleset::SpawnClear::Buildings,
                    // And before G13 (61): a record that bound nothing kept
                    // pending.
                    unbound_targets: mercs_campaign::ruleset::UnboundTargets::Pending,
                    // And before R12's follow-up (62): an AI jump pushed anywhere.
                    jump_landing: mercs_campaign::ruleset::JumpLanding::Anywhere,
                    // And before R13 (63): the controller's 300 a tick, a
                    // waiting fighter still, the cached refresh.
                    craft_climb: mercs_campaign::ruleset::CraftClimb::PerUpdate,
                    craft_patrol: mercs_campaign::ruleset::CraftPatrol::Held,
                    craft_course: mercs_campaign::ruleset::CraftCourse::Cached,
                    // And before R14 (64): every formation slot unconverted.
                    formation_frame: mercs_campaign::ruleset::FormationFrame::Unconverted,
                    // And before D10 (65): a flamer's heat uncapped.
                    flamer_heat_cap: mercs_campaign::ruleset::FlamerHeatCap::Uncapped,
                    // And before R15 (66): bet2's tank held in its fight, on
                    // its own armour.
                    tank_drive: mercs_campaign::ruleset::TankDrive::Held,
                    tank_armour: mercs_campaign::ruleset::TankArmour::AsAuthored,
                    // And before R16 (67): lut4's and wol1's as authored.
                    held_wake: mercs_campaign::ruleset::HeldWake::Authored,
                    craft_defence: mercs_campaign::ruleset::CraftDefence::Authored,
                    // And before G15r (68): the mission tables as authored.
                    dependency_repairs: mercs_campaign::ruleset::DependencyRepairs::Authored,
                    // And before R17 (69): spa3 at both builds' pace.
                    spa3_pace: mercs_campaign::ruleset::Spa3Pace::Original,
                    // And before R18 (70): a class 8 craft's smoke at the nose.
                    craft_trail: mercs_campaign::ruleset::CraftTrail::Nose,
                    // And before R19 (71): the stand-in's reticle.
                    player_attack: mercs_campaign::ruleset::PlayerAttack::Aimed,
                    // And before R15t (72): bet2's LBTs withdraw as authored.
                    lbt_flee: mercs_campaign::ruleset::LbtFlee::Authored,
                    // And before R17b (74): debris thrown and dropped as at 1 g.
                    debris_gravity: mercs_campaign::ruleset::DebrisGravity::OneG,
                    // And before R19s (77): the entry writes neither.
                    entry_flags: mercs_campaign::ruleset::EntryFlags::Before,
                    // And before R17c (78): debris rises through a roof.
                    debris_roof: mercs_campaign::ruleset::DebrisRoof::Through,
                    // And before the weapon pace (81): the records as
                    // recovered.
                    weapon_pace: mercs_campaign::ruleset::WeaponPace::Recovered,
                    roof_tiers: mercs_campaign::ruleset::RoofTiers::Bare,
                    cosmetic_draws: mercs_campaign::ruleset::CosmeticDraws::Simulation,
                    // And before the jump lift (89): the original's snap.
                    jump_lift: mercs_campaign::ruleset::JumpLift::Recovered,
                    // And before the walk-off push (93): the original's drop.
                    walkoff_push: mercs_campaign::ruleset::WalkOffPush::Recovered,
                    // And before the missile let-go (94): the original's crawl.
                    missile_let_go: mercs_campaign::ruleset::MissileLetGo::Crawl,
                    // And before the torso draw (95): the roll from the tick.
                    torso_draw: mercs_campaign::ruleset::TorsoDraw::Salted,
                    // And before the thrown muzzles (95's second byte): a
                    // weapon whose muzzle is thrown fires on.
                    thrown_muzzles: mercs_campaign::ruleset::ThrownMuzzles::FireOn,
                    missing_muzzles: mercs_campaign::ruleset::MissingMuzzles::StandIn,
                    // And before the MEK join (98): the first match.
                    mek_join: mercs_campaign::ruleset::MekJoin::FirstMatch,
                    // And before the slope pull (99): the drive walks level.
                    slope_pull: mercs_campaign::ruleset::SlopePull::Level,
                    // And before the missile lead (100): pursuit.
                    missile_lead: mercs_campaign::ruleset::MissileLead::Pursuit,
                    // And before the splash crowd (101): one crowd.
                    splash_crowd: mercs_campaign::ruleset::SplashCrowd::Shared,
                    // And before the turned boxes (102): the world box.
                    turned_boxes: mercs_campaign::ruleset::TurnedBoxes::World,
                    // And before the shot ground (104): the plane.
                    shot_ground: mercs_campaign::ruleset::ShotGround::Plane,
                    // And before the actor ground (105): the plane.
                    actor_ground: mercs_campaign::ruleset::ActorGround::Plane,
                    // And before the chassis roots (106): as authored.
                    chassis_roots: mercs_campaign::ruleset::ChassisRoots::Authored,
                    // And before the state entry (107): held.
                    state_entry: mercs_campaign::ruleset::StateEntry::Held,
                    // And before the sheet floats (108): authored.
                    sheet_floats: mercs_campaign::ruleset::SheetFloats::Authored,
                    // And before the path clearance (109): authored.
                    path_clearance: mercs_campaign::ruleset::PathClearance::Authored,
                    // And before the actor rest (110): both builds'.
                    actor_rest: mercs_campaign::ruleset::ActorRest::Before,
                    // And before the missile agility (111): both builds'.
                    missile_agility: mercs_campaign::ruleset::MissileAgility::Recovered,
                    // And before the anti-missile system (112): absent.
                    anti_missile: mercs_campaign::ruleset::AntiMissile::Absent,
                    // And before the slender boxes (113): boxed.
                    slender_boxes: mercs_campaign::ruleset::SlenderBoxes::Boxed,
                    // And before the path ground (114): authored.
                    path_ground: mercs_campaign::ruleset::PathGround::Authored,
                    // And before the lead rise (115): level.
                    lead_rise: mercs_campaign::ruleset::LeadRise::Level,
                    // And before the path keep-off (116): the charge.
                    path_keep_off: mercs_campaign::ruleset::PathKeepOff::Charges,
                    // And before the stripped wreck (117): the whole box.
                    stripped_wreck: mercs_campaign::ruleset::StrippedWreck::WholeBox,
                    // And before the AI lead (118): unled.
                    ai_lead: mercs_campaign::ruleset::AiLead::Unled,
                    // And before the AI group fire (119): the cursor's slot.
                    ai_group_fire: mercs_campaign::ruleset::AiGroupFire::Cursor,
                    // And before the sealed boxes (120): boxed.
                    sealed_boxes: mercs_campaign::ruleset::SealedBoxes::Boxed,
                    // And before the landing (121): where it ended.
                    landing: mercs_campaign::ruleset::Landing::Hover,
                    // And before the sealed floor (122): RULE 120's.
                    sealed_floor: mercs_campaign::ruleset::SealedFloor::Wide,
                    // And before the open boxes (123): boxed.
                    open_boxes: mercs_campaign::ruleset::OpenBoxes::Boxed,
                    // And before the backoff (124): forward.
                    ai_backoff: mercs_campaign::ruleset::AiBackoff::Forward,
                    // And before the standoff (125): flat.
                    ai_standoff: mercs_campaign::ruleset::AiStandoff::Flat,
                    // And before the craft routes (126): straight.
                    craft_routes: mercs_campaign::ruleset::CraftRoutes::Straight,
                    // And before the group keys (129): the walk.
                    group_keys: mercs_campaign::ruleset::GroupKeys::Walk,
                    // And before the open floor (131): RULE 123's.
                    open_floor: mercs_campaign::ruleset::OpenFloor::Wide,
                    // And before the open probe (132): the drawn piece.
                    open_probe: mercs_campaign::ruleset::OpenProbe::Drawn,
                    // And before the bot react (136): the bot keeps its target.
                    bot_react: mercs_campaign::ruleset::BotReact::Kept,
                    // And before the machine gun rounds (138): one a unit.
                    machine_gun_rounds: mercs_campaign::ruleset::MachineGunRounds::One,
                    // And before the torso in target (141): a plain pilot's legs.
                    target_aim: mercs_campaign::ruleset::TargetAim::Legs,
                    // And before the hover strafe (143): none.
                    hover_strafe: mercs_campaign::ruleset::HoverStrafe::Off,
                    // And before the craft spacing (145): none.
                    craft_spacing: mercs_campaign::ruleset::CraftSpacing::Off,
                    // And before the trap markers (146): their own.
                    trap_markers: mercs_campaign::ruleset::TrapMarkers::Windows,
                    // And before the MASC (147): none.
                    masc: mercs_campaign::ruleset::Masc::Absent,
                    // Nor a hired fighter (149).
                    hired_fighter: mercs_campaign::ruleset::HiredFighter::Absent,
                    hired_conduct: mercs_campaign::ruleset::HiredConduct::Escort,
                    hired_model: mercs_campaign::ruleset::HiredModel::Stuka,
                    leader_selector: mercs_campaign::ruleset::LeaderSelector::WorldSlot,
                    // Nor a lost arrival granted (152).
                    craft_arrivals: mercs_campaign::ruleset::CraftArrivals::Awaited,
                    // Nor a fighter's crash without its engines (153).
                    engine_loss: mercs_campaign::ruleset::EngineLoss::Hovers,
                    // Nor sol1's champions in their caves (154).
                    arena_starts: mercs_campaign::ruleset::ArenaStarts::Titanium,
                    // Nor a Clan Jenner on its own chassis (155).
                    clan_jenner: mercs_campaign::ruleset::ClanJenner::InnerSphere,
                    // Nor wou1's lance in its formation (156).
                    scene_formations: mercs_campaign::ruleset::SceneFormations::Authored,
                    // Nor an actor's way out of what it presses on (157).
                    way_out: mercs_campaign::ruleset::WayOut::Presses,
                    // Nor the held Mechs near one that is hit woken with it (158).
                    wake_together: mercs_campaign::ruleset::WakeTogether::Alone,
                    // Nor a Mech woken by an attack started quickly (159).
                    quick_start: mercs_campaign::ruleset::QuickStart::Cold,
                    // Nor less damage past the listed range (160).
                    range_falloff: mercs_campaign::ruleset::RangeFalloff::Whole,
                    // Nor an AI pilot's fire past his listed range (161).
                    long_fire: mercs_campaign::ruleset::LongFire::Listed,
                    // And before the original's difficulty (39, D6): no
                    // multiplier, at Enhanced's doubled durability, its
                    // column then (as the flat floor's recordings).
                    difficulty: mercs_campaign::ruleset::Difficulty::Unscaled,
                    durability_scale: 2.0,
                    // And before a splash reached by the stored sphere (40,
                    // D7): the farthest corner from the origin.
                    splash_sphere: mercs_campaign::ruleset::SplashSphere::Origin,
                    missile_lock: mercs_campaign::ruleset::MissileLock::SelectedWeapon,
                    hull_alignment: mercs_campaign::ruleset::HullAlignment::Authored,
                    missile_sight: mercs_campaign::ruleset::MissileSight::Ignored,
                    nuke_markers: mercs_campaign::ruleset::NukeMarkers::Solid,
                    narc_beacon: mercs_campaign::ruleset::NarcBeacon::Unplanted,
                    wreck_parts: mercs_campaign::ruleset::WreckParts::Authored,
                    missile_aim: mercs_campaign::ruleset::MissileAim::SphereCentre,
                    empty_sections: mercs_campaign::ruleset::EmptySections::Lost,
                    disable_on_leg: mercs_campaign::ruleset::DisableOnLeg::Deadline,
                    ..Rules::ENHANCED
                },
                "{label}: the rules, the lock as recorded"
            );
            // Recorded at `RULE` version 12, before the fan (13), with the
            // remade Mechs: the fan takes the default column, as the flat
            // floor's recordings' does.
            assert_eq!(
                ruleset.presentation.world_fan,
                mercs_campaign::ruleset::WorldFan::Faces,
                "{label}: the fan, from the default column"
            );
            let (end, checkpoints) = (flight.end_tick, flight.checkpoints.clone());
            assert_eq!(seconds_of(end), SECONDS, "{label}: the run's length");
            assert_ne!(
                checkpoints, flat.checkpoints,
                "{label}: the relief moves it"
            );
            let sound = audio::SoundHost::null(&bytes);
            let mut built =
                crate::replay_mission(&bytes, &path, flight, sound).expect("its mission builds");
            let idle = ActionState::default();
            while built.client.runtime.tick < end {
                built.client.step(&idle);
            }
            let playback = built.client.flight_playback.take().expect("a playback");
            assert_eq!(playback.diverged_at, None, "{label}: no drift");
            assert_eq!(playback.matched, checkpoints.len(), "{label}: every one");
            assert!(
                !built.client.runtime.pilots[0].mech.destroyed,
                "{label}: alive at the end"
            );
            println!(
                "{label}: {} of {} checkpoints",
                playback.matched,
                checkpoints.len()
            );
            hashes.push(checkpoints);
        }
        assert_eq!(hashes[0], hashes[1], "the presets fly one flight");
    }

    fn replays_to_every_checkpoint(scene: &str) {
        use mercs_app::runner::Simulation;
        use mercs_campaign::ruleset::{LightLaw, Presentation, WorldFan};
        let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ");
        let bytes = std::fs::read(&path).expect("the archive");
        let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tools/perf/standard-run");
        let mut hashes = Vec::new();
        for preset in ["classic", "enhanced", "classic-rules"] {
            let name = if scene == SCENE {
                format!("{preset}.flight.json")
            } else {
                format!("{scene}-{preset}.flight.json")
            };
            let flight = flight_record::Flight::load(&folder.join(name)).expect("the recording");
            assert_eq!(
                flight.header.arguments.first().map(String::as_str),
                Some(scene),
                "{preset}: recorded on {scene}"
            );
            let ruleset = ruleset_of(&flight.header).expect("its ruleset");
            // **Recorded at `RULE` version 11, before the GPU world's fan
            // (13)**, and every one with the remade Mechs, which make its
            // presentation Custom: so the fan takes the default column, the
            // faces' own (`save::read_ruleset`), under every preset. The
            // standard run's Classic presets set `MERCS_WORLD_FAN=original`
            // over it (`gpu_passes.PRESETS`), and the fan reaches no
            // checkpoint.
            assert_eq!(
                ruleset.presentation.world_fan,
                WorldFan::Faces,
                "{scene} {preset}: the fan, from the default column"
            );
            // **The light law (15) likewise**: the falloff, from the default
            // column; the Classic presets set `MERCS_LIGHT_FALLOFF=off` over
            // it, and no light reaches a checkpoint (ADR 0052).
            assert_eq!(
                ruleset.presentation.light_law,
                LightLaw::Falloff,
                "{scene} {preset}: the light law, from the default column"
            );
            // **Every one predates the realigned hull's volumes (16)**, so
            // each replays with them where the archive put them.
            assert_eq!(
                ruleset.rules.hull_alignment,
                mercs_campaign::ruleset::HullAlignment::Authored,
                "{scene} {preset}: the hull as flown"
            );
            // **And every one predates the lock's sight line (18)**, so each
            // replays with the original's lock through anything; **and the
            // nuke markers' pass-through (20)**, so each replays with them
            // solid; **and the NARC beacon (21)**, so with none planted;
            // **and the gathered wreck part (23)**, so with it authored;
            // **and the original's missile aim (25)**, so at the sphere's
            // centre; **and the empty sections' standing (27)**, so with
            // sig2scn1's turrets lost on the first tick; **and the disable on a
            // lost leg (28)**, so with the original's deadline; **and the AI
            // taught the relief (29)**, so with the recovered AI; **and the
            // origins, the drawn flyers and the thrown head (30)**, so at the
            // positions, by the rest height and with the head kept; **and
            // sig2's power plant settled (31)**, so with it where the archive
            // puts it; **and a dead flyer's fall and a walk-off's fall
            // (32)**, so with the wreck hovering and the band on the face;
            // **and buz1's mesa lowered (34)**, so on the tall mesa; **and a
            // splash from the origin and a wreck's fire following it (36)**,
            // so from the position, with V10's fire.
            // **and buz1's mesa lowered (34)**, so on the tall mesa; **and the
            // path tasks' corrections (38)**, so with the rules before.
            let authored = |rules: Rules| Rules {
                relief_ai: mercs_campaign::ruleset::ReliefAi::Recovered,
                pair_frame: mercs_campaign::ruleset::PairFrame::Positions,
                flyer_class: mercs_campaign::ruleset::FlyerClass::RestHeight,
                head_throw: mercs_campaign::ruleset::HeadThrow::Kept,
                structure_footing: mercs_campaign::ruleset::StructureFooting::Authored,
                flyer_wrecks: mercs_campaign::ruleset::FlyerWrecks::Hover,
                walk_off: mercs_campaign::ruleset::WalkOff::Follow,
                buz1_mesa: mercs_campaign::ruleset::Buz1Mesa::Authored,
                splash_centre: mercs_campaign::ruleset::SplashCentre::Position,
                wreck_burn: mercs_campaign::ruleset::WreckBurn::AtDeath,
                ai_probe: mercs_campaign::ruleset::AiProbe::Level,
                path_repairs: mercs_campaign::ruleset::PathRepairs::Before,
                // **And before G9's (43)**, so with the AI on the compiled
                // 1.0 and spa2 as it ran.
                actor_gravity: mercs_campaign::ruleset::ActorGravity::Standard,
                spa2_repairs: mercs_campaign::ruleset::Spa2Repairs::Before,
                // **And before G10's (46)**, so every spawn left to fall.
                spawn_drop: mercs_campaign::ruleset::SpawnDrop::Fall,
                // **And before G11's (49)**, so the jump gate asked of every
                // class.
                manoeuvre_gate: mercs_campaign::ruleset::ManoeuvreGate::Every,
                // **And before R10's (50)**, so the recovered steering.
                ai_steering: mercs_campaign::ruleset::AiSteering::Recovered,
                // And before G12's (52): the mission tables as authored.
                objective_repairs: mercs_campaign::ruleset::ObjectiveRepairs::Authored,
                // And before R11's (54): the authored start and the centre's
                // side.
                spawn_placement: mercs_campaign::ruleset::SpawnPlacement::Authored,
                obstacle_side: mercs_campaign::ruleset::ObstacleSide::Centre,
                // **And before W15's (55)**, so a destroyed static still
                // swept and stood on, an overhang stood on.
                world_collision: mercs_campaign::ruleset::WorldCollision::Before,
                // And before R11's follow-up (56): the hand-back.
                ai_hold: mercs_campaign::ruleset::AiHold::HandedBack,
                // And before R11's second follow-up (57): every probe from the
                // actor's centre.
                ai_reach: mercs_campaign::ruleset::AiReach::FromCentre,
                // And before D9 (59): a splash's heat delivered.
                splash_heat: mercs_campaign::ruleset::SplashHeat::Delivered,
                // And before R12 (60): R11's start beside a building alone.
                spawn_clear: mercs_campaign::ruleset::SpawnClear::Buildings,
                // And before G13 (61): a record that bound nothing kept
                // pending.
                unbound_targets: mercs_campaign::ruleset::UnboundTargets::Pending,
                // And before R12's follow-up (62): an AI jump pushed anywhere.
                jump_landing: mercs_campaign::ruleset::JumpLanding::Anywhere,
                // And before R13 (63): the controller's 300 a tick, a
                // waiting fighter still, the cached refresh.
                craft_climb: mercs_campaign::ruleset::CraftClimb::PerUpdate,
                craft_patrol: mercs_campaign::ruleset::CraftPatrol::Held,
                craft_course: mercs_campaign::ruleset::CraftCourse::Cached,
                // And before R14 (64): every formation slot unconverted.
                formation_frame: mercs_campaign::ruleset::FormationFrame::Unconverted,
                // And before D10 (65): a flamer's heat uncapped.
                flamer_heat_cap: mercs_campaign::ruleset::FlamerHeatCap::Uncapped,
                // And before R15 (66): bet2's tank held in its fight, on
                // its own armour.
                tank_drive: mercs_campaign::ruleset::TankDrive::Held,
                tank_armour: mercs_campaign::ruleset::TankArmour::AsAuthored,
                // And before R16 (67): lut4's and wol1's as authored.
                held_wake: mercs_campaign::ruleset::HeldWake::Authored,
                craft_defence: mercs_campaign::ruleset::CraftDefence::Authored,
                // And before G15r (68): the mission tables as authored.
                dependency_repairs: mercs_campaign::ruleset::DependencyRepairs::Authored,
                // And before R17 (69): spa3 at both builds' pace.
                spa3_pace: mercs_campaign::ruleset::Spa3Pace::Original,
                // And before R18 (70): a class 8 craft's smoke at the nose.
                craft_trail: mercs_campaign::ruleset::CraftTrail::Nose,
                // And before R19 (71): the stand-in's reticle.
                player_attack: mercs_campaign::ruleset::PlayerAttack::Aimed,
                // And before R15t (72): bet2's LBTs withdraw as authored.
                lbt_flee: mercs_campaign::ruleset::LbtFlee::Authored,
                // And before R17b (74): debris thrown and dropped as at 1 g.
                debris_gravity: mercs_campaign::ruleset::DebrisGravity::OneG,
                // And before R19s (77): the entry writes neither.
                entry_flags: mercs_campaign::ruleset::EntryFlags::Before,
                // And before R17c (78): debris rises through a roof.
                debris_roof: mercs_campaign::ruleset::DebrisRoof::Through,
                // And before the weapon pace (81): the records as recovered.
                weapon_pace: mercs_campaign::ruleset::WeaponPace::Recovered,
                roof_tiers: mercs_campaign::ruleset::RoofTiers::Bare,
                cosmetic_draws: mercs_campaign::ruleset::CosmeticDraws::Simulation,
                // And before the jump lift (89): the original's snap.
                jump_lift: mercs_campaign::ruleset::JumpLift::Recovered,
                // And before the walk-off push (93): the original's drop.
                walkoff_push: mercs_campaign::ruleset::WalkOffPush::Recovered,
                // And before the missile let-go (94): the original's crawl.
                missile_let_go: mercs_campaign::ruleset::MissileLetGo::Crawl,
                // And before the torso draw (95): the roll from the tick.
                torso_draw: mercs_campaign::ruleset::TorsoDraw::Salted,
                // And before the thrown muzzles (95's second byte): a weapon
                // whose muzzle is thrown fires on.
                thrown_muzzles: mercs_campaign::ruleset::ThrownMuzzles::FireOn,
                missing_muzzles: mercs_campaign::ruleset::MissingMuzzles::StandIn,
                // And before the MEK join (98): the first match.
                mek_join: mercs_campaign::ruleset::MekJoin::FirstMatch,
                // And before the slope pull (99): the drive walks level.
                slope_pull: mercs_campaign::ruleset::SlopePull::Level,
                // And before the missile lead (100): pursuit.
                missile_lead: mercs_campaign::ruleset::MissileLead::Pursuit,
                // And before the splash crowd (101): one crowd.
                splash_crowd: mercs_campaign::ruleset::SplashCrowd::Shared,
                // And before the turned boxes (102): the world box.
                turned_boxes: mercs_campaign::ruleset::TurnedBoxes::World,
                // And before the shot ground (104): the plane.
                shot_ground: mercs_campaign::ruleset::ShotGround::Plane,
                // And before the actor ground (105): the plane.
                actor_ground: mercs_campaign::ruleset::ActorGround::Plane,
                // And before the chassis roots (106): as authored.
                chassis_roots: mercs_campaign::ruleset::ChassisRoots::Authored,
                // And before the state entry (107): held.
                state_entry: mercs_campaign::ruleset::StateEntry::Held,
                // And before the sheet floats (108): authored.
                sheet_floats: mercs_campaign::ruleset::SheetFloats::Authored,
                // And before the path clearance (109): authored.
                path_clearance: mercs_campaign::ruleset::PathClearance::Authored,
                // And before the actor rest (110): both builds'.
                actor_rest: mercs_campaign::ruleset::ActorRest::Before,
                // And before the missile agility (111): both builds'.
                missile_agility: mercs_campaign::ruleset::MissileAgility::Recovered,
                // And before the anti-missile system (112): absent.
                anti_missile: mercs_campaign::ruleset::AntiMissile::Absent,
                // And before the slender boxes (113): boxed.
                slender_boxes: mercs_campaign::ruleset::SlenderBoxes::Boxed,
                // And before the path ground (114): authored.
                path_ground: mercs_campaign::ruleset::PathGround::Authored,
                // And before the lead rise (115): level.
                lead_rise: mercs_campaign::ruleset::LeadRise::Level,
                // And before the path keep-off (116): the charge.
                path_keep_off: mercs_campaign::ruleset::PathKeepOff::Charges,
                // And before the stripped wreck (117): the whole box.
                stripped_wreck: mercs_campaign::ruleset::StrippedWreck::WholeBox,
                // And before the AI lead (118): unled.
                ai_lead: mercs_campaign::ruleset::AiLead::Unled,
                // And before the AI group fire (119): the cursor's slot.
                ai_group_fire: mercs_campaign::ruleset::AiGroupFire::Cursor,
                // And before the sealed boxes (120): boxed.
                sealed_boxes: mercs_campaign::ruleset::SealedBoxes::Boxed,
                // And before the landing (121): where it ended.
                landing: mercs_campaign::ruleset::Landing::Hover,
                // And before the sealed floor (122): RULE 120's.
                sealed_floor: mercs_campaign::ruleset::SealedFloor::Wide,
                // And before the open boxes (123): boxed.
                open_boxes: mercs_campaign::ruleset::OpenBoxes::Boxed,
                // And before the backoff (124): forward.
                ai_backoff: mercs_campaign::ruleset::AiBackoff::Forward,
                // And before the standoff (125): flat.
                ai_standoff: mercs_campaign::ruleset::AiStandoff::Flat,
                // And before the craft routes (126): straight.
                craft_routes: mercs_campaign::ruleset::CraftRoutes::Straight,
                // And before the group keys (129): the walk.
                group_keys: mercs_campaign::ruleset::GroupKeys::Walk,
                // And before the open floor (131): RULE 123's.
                open_floor: mercs_campaign::ruleset::OpenFloor::Wide,
                // And before the open probe (132): the drawn piece.
                open_probe: mercs_campaign::ruleset::OpenProbe::Drawn,
                // And before the bot react (136): the bot keeps its target.
                bot_react: mercs_campaign::ruleset::BotReact::Kept,
                // And before the machine gun rounds (138): one a unit.
                machine_gun_rounds: mercs_campaign::ruleset::MachineGunRounds::One,
                // And before the torso in target (141): a plain pilot's legs.
                target_aim: mercs_campaign::ruleset::TargetAim::Legs,
                // And before the hover strafe (143): none.
                hover_strafe: mercs_campaign::ruleset::HoverStrafe::Off,
                // And before the craft spacing (145): none.
                craft_spacing: mercs_campaign::ruleset::CraftSpacing::Off,
                // And before the trap markers (146): their own.
                trap_markers: mercs_campaign::ruleset::TrapMarkers::Windows,
                // And before the MASC (147): none.
                masc: mercs_campaign::ruleset::Masc::Absent,
                // Nor a hired fighter (149).
                hired_fighter: mercs_campaign::ruleset::HiredFighter::Absent,
                hired_conduct: mercs_campaign::ruleset::HiredConduct::Escort,
                hired_model: mercs_campaign::ruleset::HiredModel::Stuka,
                leader_selector: mercs_campaign::ruleset::LeaderSelector::WorldSlot,
                // Nor a lost arrival granted (152).
                craft_arrivals: mercs_campaign::ruleset::CraftArrivals::Awaited,
                // Nor a fighter's crash without its engines (153).
                engine_loss: mercs_campaign::ruleset::EngineLoss::Hovers,
                // Nor sol1's champions in their caves (154).
                arena_starts: mercs_campaign::ruleset::ArenaStarts::Titanium,
                // Nor a Clan Jenner on its own chassis (155).
                clan_jenner: mercs_campaign::ruleset::ClanJenner::InnerSphere,
                // Nor wou1's lance in its formation (156).
                scene_formations: mercs_campaign::ruleset::SceneFormations::Authored,
                // Nor an actor's way out of what it presses on (157).
                way_out: mercs_campaign::ruleset::WayOut::Presses,
                // Nor the held Mechs near one that is hit woken with it (158).
                wake_together: mercs_campaign::ruleset::WakeTogether::Alone,
                // Nor a Mech woken by an attack started quickly (159).
                quick_start: mercs_campaign::ruleset::QuickStart::Cold,
                // Nor less damage past the listed range (160).
                range_falloff: mercs_campaign::ruleset::RangeFalloff::Whole,
                // Nor an AI pilot's fire past his listed range (161).
                long_fire: mercs_campaign::ruleset::LongFire::Listed,
                // **And before the original's difficulty (39)**, so with no
                // multiplier; **and before the stored sphere (40)**, so the
                // farthest corner from the origin.
                difficulty: mercs_campaign::ruleset::Difficulty::Unscaled,
                splash_sphere: mercs_campaign::ruleset::SplashSphere::Origin,
                hull_alignment: mercs_campaign::ruleset::HullAlignment::Authored,
                missile_sight: mercs_campaign::ruleset::MissileSight::Ignored,
                nuke_markers: mercs_campaign::ruleset::NukeMarkers::Solid,
                narc_beacon: mercs_campaign::ruleset::NarcBeacon::Unplanted,
                wreck_parts: mercs_campaign::ruleset::WreckParts::Authored,
                missile_aim: mercs_campaign::ruleset::MissileAim::SphereCentre,
                empty_sections: mercs_campaign::ruleset::EmptySections::Lost,
                disable_on_leg: mercs_campaign::ruleset::DisableOnLeg::Deadline,
                ..rules
            };
            // **The mission music (17) likewise**: the remade set, looped,
            // from the default column. Sound only: it reaches no checkpoint
            // and no frame.
            assert_eq!(
                (
                    ruleset.presentation.soundtrack,
                    ruleset.presentation.music_loop
                ),
                (
                    mercs_campaign::ruleset::Soundtrack::Remade,
                    mercs_campaign::ruleset::MusicLoop::Seamless
                ),
                "{scene} {preset}: the mission music, from the default column"
            );
            if preset == "classic-rules" {
                // **Recorded with the hard pan**, Classic's column before
                // `RULE` version 36 moved it to the soft law (V11, the
                // owner's Q19); a recording keeps what it was flown with.
                assert_eq!(
                    ruleset.rules,
                    authored(Rules {
                        sound_pan: mercs_campaign::ruleset::SoundPan::HardOver,
                        ..Rules::CLASSIC
                    }),
                    "{scene} {preset}: the rules"
                );
                assert_eq!(
                    Presentation {
                        mech_models: Presentation::CLASSIC.mech_models,
                        world_fan: Presentation::CLASSIC.world_fan,
                        light_law: Presentation::CLASSIC.light_law,
                        effect_cards: Presentation::CLASSIC.effect_cards,
                        soundtrack: Presentation::CLASSIC.soundtrack,
                        music_loop: Presentation::CLASSIC.music_loop,
                        // Recorded before the falls (W7, `RULE` version 26):
                        // it replays with nothing falling, as it was drawn.
                        falls: Presentation::CLASSIC.falls,
                        // Recorded before the rotor (V11, `RULE` version
                        // 36), as before the falls: its look is not
                        // Classic's column as `save::decode_ruleset` compares
                        // it, so the rotor takes Enhanced's, spun.
                        // Presentation only: it reaches no checkpoint.
                        rotor: Presentation::CLASSIC.rotor,
                        // Recorded before the thermal view (B12, `RULE`
                        // version 41), as the rotor: it takes Enhanced's
                        // column, through the glass. Presentation only.
                        thermal: Presentation::CLASSIC.thermal,
                        // Recorded before the planted gait (`RULE` version
                        // 83), as the thermal view: it takes Enhanced's
                        // column, planted. Presentation only.
                        mech_gait: Presentation::CLASSIC.mech_gait,
                        ..ruleset.presentation
                    },
                    // **Recorded before Classic took its three corrections**
                    // (K6, `RULE` version 20), and a recording replays with
                    // what it was flown with: Classic's column of then.
                    Presentation::CLASSIC_UNCORRECTED,
                    "{scene} {preset}: the presentation, the remade Mechs, the fan, the light law, the music and the falls aside"
                );
            } else {
                // **Recorded before the missile lock's rule (14)**, so it
                // replays with the lock it was flown with, the selected
                // weapon's (`save::decode_ruleset`, ADR 0051); **and before
                // Enhanced flew the relief (29)**, so on the flat floor it
                // was flown on.
                assert_eq!(
                    ruleset.rules,
                    authored(Rules {
                        missile_lock: mercs_campaign::ruleset::MissileLock::SelectedWeapon,
                        ground_relief: mercs_campaign::ruleset::GroundRelief::Flat,
                        ground_relief_strength: mercs_campaign::ruleset::GROUND_RELIEF_STRENGTH,
                        // Enhanced's doubled durability, its column until
                        // `RULE` version 39 (D6).
                        durability_scale: 2.0,
                        ..Rules::ENHANCED
                    }),
                    "{scene} {preset}: the rules, the lock as recorded"
                );
            }
            let label = format!("{scene} {preset}");
            let (end, checkpoints) = (flight.end_tick, flight.checkpoints.clone());
            assert_eq!(seconds_of(end), SECONDS, "{label}: the run's length");
            let sound = audio::SoundHost::null(&bytes);
            let mut built =
                crate::replay_mission(&bytes, &path, flight, sound).expect("its mission builds");
            let idle = ActionState::default();
            while built.client.runtime.tick < end {
                built.client.step(&idle);
            }
            let playback = built.client.flight_playback.take().expect("a playback");
            assert_eq!(playback.diverged_at, None, "{label}: no drift");
            assert_eq!(playback.matched, checkpoints.len(), "{label}: every one");
            assert!(
                !built.client.runtime.pilots[0].mech.destroyed,
                "{label}: alive at the end"
            );
            println!(
                "{label}: {} of {} checkpoints",
                playback.matched,
                checkpoints.len()
            );
            hashes.push(checkpoints);
        }
        assert_eq!(hashes[0], hashes[1], "the presets fly one flight");
        assert_ne!(hashes[0], hashes[2], "the Classic rules fly another");
    }

    /// **The dash's cached screens show what a redraw shows over the
    /// standard run** (task B4, the screens' cache): both recordings
    /// replayed tick by tick, a frame composed as the self-test composes
    /// them, and each frame two sets of the Catapult's instruments handed
    /// the flight's own readings, one caching and one drawing every screen
    /// every frame as before. Each set shares its glyph atlas with the
    /// Enhanced HUD drawn over the frame, as in flight; laid out flat
    /// (`enhanced_hud::draw`) at 4K it fills the atlas far more often than
    /// in the cockpit (288 restarts over the run on 2026-10-03, against one
    /// in the profiled self-test), so every restart's effect on the cache is
    /// tried many times. Every frame the screens handed to the device must
    /// be the same bytes; the reactor's start-up (Enhanced), the walk, the
    /// turns, the torso's sweep, the target, the shots and the damage taken
    /// are all in it.
    #[test]
    #[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
    fn the_cached_screens_draw_what_a_redraw_draws_over_the_standard_run() {
        use crate::cockpit_instruments::{CacheMode, CockpitInstruments};
        use crate::instrument::{Canvas, GlyphAtlas};
        use mercs_app::runner::Simulation;
        use std::sync::Arc;
        let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ");
        let bytes = std::fs::read(&path).expect("the archive");
        let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tools/perf/standard-run");
        let interior = Arc::new(
            crate::remake_cockpit::load(&crate::remake::root().join(MECH))
                .expect("it validates")
                .expect("it has one"),
        );
        let turn = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
        // **Each radar map waited for as it is asked** (as the archive
        // suites' `MERCS_RADAR_MAP_WAIT=1` does): the map being drawn is the
        // process's one, taken up by the first atlas to ask once it is
        // ready, so without this the two sets' atlases took theirs frames
        // apart (at a tick set by how long the bake took: 436, or 342) and
        // every screen of one set was handed over again on a frame the
        // other's was not.
        let _maps = crate::radar_map::wait_on_this_thread();
        for preset in ["enhanced", "classic"] {
            let flight = flight_record::Flight::load(&folder.join(format!("{preset}.flight.json")))
                .expect("the recording");
            let end = flight.end_tick;
            let sound = audio::SoundHost::null(&bytes);
            let mut built =
                crate::replay_mission(&bytes, &path, flight, sound).expect("its mission builds");
            let mut cached = CockpitInstruments::new(interior.clone());
            let mut drawn = CockpitInstruments::new(interior.clone());
            cached.set_cache(CacheMode::On);
            drawn.set_cache(CacheMode::Off);
            let (mut atlas_cached, mut atlas_drawn) = (GlyphAtlas::new(), GlyphAtlas::new());
            let mut clock = StepAccumulator::new(mercs_app::SIMULATION_STEP_MICROSECONDS, 64);
            let idle = ActionState::default();
            let (mut frames, mut paged, mut booting) = (0usize, 0usize, 0usize);
            while built.client.runtime.tick < end {
                for _ in 0..clock.advance(FRAME_MICROS) {
                    built.client.step(&idle);
                }
                // **The flight's HUD, every frame**: the switch is the
                // process's, and an archive test beside this one may set it
                // to its own flight's at any moment.
                crate::enhanced_hud::set_enabled(preset == "enhanced");
                let readings = built.client.instrument_readings();
                let mechs = crate::mech_cards(&built.client);
                paged += usize::from(readings.pages.is_some());
                booting += usize::from(readings.boot.is_some());
                let one = cached.update(&readings, &mechs, turn, false, 1, &mut atlas_cached);
                let other = drawn.update(&readings, &mechs, turn, false, 1, &mut atlas_drawn);
                let differ: Vec<_> = one
                    .drawn
                    .iter()
                    .filter(|x| !other.drawn.contains(x))
                    .chain(other.drawn.iter().filter(|y| !one.drawn.contains(y)))
                    .map(|x| x.0)
                    .collect();
                assert!(
                    differ.is_empty(),
                    "{preset}: at tick {}, the cached screens differ from the redrawn ones at {differ:?}",
                    readings.tick
                );
                assert_eq!(
                    one.pixels, other.pixels,
                    "{preset}: at tick {}",
                    readings.tick
                );
                drop((one, other));
                // The Enhanced HUD over the frame, from the same atlas.
                if readings.pages.is_some() {
                    for atlas in [&mut atlas_cached, &mut atlas_drawn] {
                        let mut canvas = Canvas::new((3840, 2160), atlas);
                        crate::enhanced_hud::draw(
                            &mut canvas,
                            &readings.hud,
                            readings.tick,
                            &mechs,
                        );
                    }
                }
                frames += 1;
            }
            let (served, redrawn) = (cached.cache_tally(), drawn.cache_tally());
            println!(
                "{preset}: {frames} frames, {paged} with the Enhanced HUD's pages, {booting} starting up; cached {served:?}, redrawn {redrawn:?}; the atlas started over {} and {} times",
                atlas_cached.restarts, atlas_drawn.restarts
            );
            // The controls: the run was flown, the pages were the ones
            // expected (but for the odd frame a test beside this one turned
            // the HUD's switch between its setting and its reading), the
            // start-up was drawn under Enhanced, the cache served most
            // screens and the other set none, and the two atlases kept step.
            assert!(frames > 4_000, "{preset}: {frames} frames");
            let expected = if preset == "enhanced" { frames } else { 0 };
            assert!(
                paged.abs_diff(expected) < frames / 20,
                "{preset}: {paged} of {frames} frames paged"
            );
            if preset == "enhanced" {
                assert!(booting > 0, "{preset}: the start-up drawn");
            }
            assert_eq!(redrawn.served, 0);
            assert!(served.served > served.drawn, "{preset}: {served:?}");
            assert_eq!(atlas_cached.restarts, atlas_drawn.restarts);
        }
    }
}
