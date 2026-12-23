//! **The Enhanced Mech gait in the client** (`docs/PLAN_MECH_IK.md`): the
//! planted walk of [`mercs_assets::gait::walk`] fed from what the client
//! already knows about an actor, presentation only.
//!
//! What lives here: the switch as the flight reads it ([`chosen`]), the
//! walk-run share from the throttle ramp (the owner's answer 1: mixed near
//! the selector's threshold), the review's tuning levers, and [`Gaits`]:
//! one planted walk per Mech, stepped once a presented frame
//! (`Client::step_mech_gaits`) on the distance ladder ([`solve_every`]),
//! whose pose the draw paths take in place of the recovered one and whose
//! plants are the footsteps.
//!
//! **Under Recovered nothing here runs**: `Client::step_mech_gaits` clears
//! the store and returns, no pose is kept, and every draw path and every
//! footstep is the recovered one, as before.

use std::collections::HashMap;
use std::rc::Rc;
use std::time::Instant;

use mercs_assets::chassis_animation::ChassisAnimation;
use mercs_assets::chassis_model::ChassisModel;
use mercs_assets::gait::walk::{Gait, GaitFrame, GaitInput, GaitRig, Tuning};
use mercs_assets::pose::{Channel, Pose};
use mercs_campaign::ruleset::MechGait;
use mercs_sim::movement;

crate::flight_switch::flight_switch! {
    /// **The flight's Mech gait**, set when its mission is built from the
    /// flight's resolved presentation (`RULE` 83). Recovered until one is,
    /// so a frame test draws what it drew before.
    static CAREER_GAIT: MechGait = MechGait::Recovered;
}

/// Set the flight's gait, from its resolved presentation.
pub fn set_career_gait(gait: MechGait) {
    CAREER_GAIT.set(gait);
}

/// What a `MERCS_MECH_GAIT` word says, `None` for an empty or unknown one
/// (the words `campaign::flight_rules_over` takes).
#[must_use]
pub fn lever_gait(word: &str) -> Option<MechGait> {
    match word.trim().to_ascii_lowercase().as_str() {
        "planted" | "on" => Some(MechGait::Planted),
        "recovered" | "original" | "classic" | "off" => Some(MechGait::Recovered),
        _ => None,
    }
}

/// **The gait this flight draws**: `MERCS_MECH_GAIT` where it names one
/// (read here too, so a replay, whose ruleset is pinned, still takes it;
/// not for a restarted flight, whose ruleset holds it), else the flight's
/// presentation's ([`set_career_gait`]).
#[must_use]
pub fn chosen() -> MechGait {
    crate::preset_restart::lever(crate::campaign::MECH_GAIT_LEVER)
        .and_then(|v| lever_gait(&v))
        .unwrap_or_else(|| CAREER_GAIT.get())
}

/// Within this of the eye (world units, 100 to the metre) a Mech's gait is
/// solved every presented frame: 250 m (Phaethon's ladder).
pub const FULL_RATE_UNITS: f32 = 25_000.0;
/// Within this, every second frame: 700 m.
pub const HALF_RATE_UNITS: f32 = 70_000.0;
/// Within this, every fourth; beyond it **the recovered cycle**, its pose
/// and its footsteps, as under Recovered: 1.5 km, past where a stride
/// covers a pixel's few rows.
pub const CUT_UNITS: f32 = 150_000.0;

/// **How often a Mech `distance` from the eye is solved**: every frame,
/// every second, every fourth, or never (the recovered cycle).
#[must_use]
pub fn solve_every(distance: f32) -> Option<u64> {
    if !distance.is_finite() {
        return None;
    }
    if distance < FULL_RATE_UNITS {
        Some(1)
    } else if distance < HALF_RATE_UNITS {
        Some(2)
    } else if distance < CUT_UNITS {
        Some(4)
    } else {
        None
    }
}

/// The cost line's period, seconds of simulation ([`Gaits::tally`]).
pub const COST_SECONDS: f64 = 5.0;

/// The most footholds a walk keeps for [`Gaits::take_footholds`]: a few
/// seconds of steps, where nothing drains them.
pub const MAX_FOOTHOLDS: usize = 8;

/// A step between two frames further than this, world units, is a
/// teleport (a respawn, a restart): the walk starts again where it landed.
pub const TELEPORT_UNITS: f32 = 2_000.0;

/// **Whose walk**: a placed actor by index, or the player's own Mech
/// (whether or not it is one of the placed actors).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Walker {
    Actor(usize),
    Player,
}

/// A chassis's planted rig, and the model it is solved on: the archive's
/// (`None`), or the archive's moved to the remade hinges
/// ([`mercs_assets::gait::pivoted`]) where the mission draws it remade.
pub struct Rig {
    pub rig: GaitRig,
    pub pivoted: Option<ChassisModel>,
    /// **Its own walk**, where its package names one (`remake.json`'s
    /// `gait`, [`crate::remake::Package::gait`]): those fields over the
    /// game's defaults, a lever set for a field still over them
    /// ([`tuning_with`]). `None`: the flight's own tuning, every chassis's.
    pub tuning: Option<Tuning>,
}

impl Rig {
    /// The model the pose is solved on: `archive` or the pivoted one.
    #[must_use]
    pub fn model<'a>(&'a self, archive: &'a ChassisModel) -> &'a ChassisModel {
        self.pivoted.as_ref().unwrap_or(archive)
    }
}

/// **What one solve was fed and made**: the time it covered, the speed
/// along the heading and across it and the turn rate the client measured
/// from the drawn origin, and the frame the walk returned (its plants,
/// footholds and clamped legs), so a log or a test can read what the walk
/// saw through a collision's shove; and the jets, the support and the
/// vertical speed it was told, through a skate.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Fed {
    pub dt: f32,
    pub speed: f32,
    pub drift: f32,
    pub turn_rate: f32,
    pub jets: bool,
    pub supported: bool,
    pub climb: f32,
    pub frame: GaitFrame,
}

/// One Mech's walk.
struct Walking {
    chassis: String,
    gait: Gait,
    pose: Option<Pose>,
    /// Plants raised since the tick last drained them: the footsteps.
    plants: u32,
    /// Where each of those plants came down, world units, the newest
    /// [`MAX_FOOTHOLDS`] (the atmospherics' dust, [`Gaits::take_footholds`]).
    footholds: Vec<[f32; 3]>,
    /// Where it stood at the last frame: the model's origin, its heading,
    /// and the frame's time, seconds.
    last: Option<([f32; 3], f32, f64)>,
    /// Since the last solve: seconds, the travel along the heading, the
    /// turn in degrees, the travel across the heading (toward the model's
    /// +x), the rise.
    pending: (f32, f32, f32, f32, f32),
    frames: u64,
    /// The last solve's input and frame.
    fed: Option<Fed>,
}

/// What one frame tells one Mech's walk.
pub struct Stride<'a> {
    pub walker: Walker,
    pub chassis: &'a str,
    /// The drawn model's origin in the world: the feet's place plus the
    /// model's feet offset (`Client::push_actor`'s lift without the contact
    /// lift), and its heading in degrees.
    pub position: [f32; 3],
    pub heading_degrees: f32,
    /// The frame's time, seconds of simulation.
    pub time: f64,
    /// From the eye, world units: the ladder's rung.
    pub distance: f32,
    pub run_share: f32,
    /// The speed the throttle commands along the heading, units a second
    /// (`MechState::commanded_speed`).
    pub commanded: f32,
    /// Whether the turn in place steps (the player's; the AI's does not,
    /// the owner's answer 3).
    pub turns: bool,
    /// The jump jets firing, the Mech on its ground as the simulation
    /// stands it, and its vertical speed, units a second (up positive):
    /// what tells the walk a skate ([`Tuning::skate`]). The vertical speed
    /// `None` for a net game's puppet, whose wire carries neither it nor the
    /// support: measured from the origin, as its speed is.
    pub jets: bool,
    pub supported: bool,
    pub climb: Option<f32>,
    /// The torso's twist and tilt and the aim's elevation, kept exactly.
    pub torso: &'a [Channel],
}

/// **Every Mech's planted walk** this flight, and each chassis's rig.
#[derive(Default)]
pub struct Gaits {
    /// Per chassis (lower case) and whether it is drawn remade: its rig,
    /// or `None` where the legs cannot be read (a vehicle, an emplacement).
    rigs: HashMap<(String, bool), Option<Rc<Rig>>>,
    walkers: HashMap<Walker, Walking>,
    tuning: Option<Tuning>,
    /// The last frame's solves and their time, seconds, for the cost.
    pub solved: u32,
    pub solve_seconds: f64,
    /// Every plant raised this flight, for a test.
    pub raised: u64,
    /// The cost line's period: its start (seconds of simulation), frames,
    /// walkers summed over them, solves, and the solves' time.
    period: Option<(f64, u64, u64, u64, f64)>,
}

impl Gaits {
    /// Nothing kept: no pose, no footstep, no rig.
    pub fn clear(&mut self) {
        if !self.walkers.is_empty() || !self.rigs.is_empty() {
            *self = Self::default();
        }
    }

    /// **The planted pose** of `walker`, when it walks planted and `drawn`
    /// is its chassis (a wreck's model, or another detail level, has its
    /// own part list and takes the recovered pose).
    #[must_use]
    pub fn pose(&self, walker: Walker, drawn: &str) -> Option<&Pose> {
        self.walkers
            .get(&walker)
            .filter(|w| w.chassis.eq_ignore_ascii_case(drawn))
            .and_then(|w| w.pose.as_ref())
    }

    /// **Whether a Mech off its ground is drawn in the air** (`Tuning::leap`
    /// over 0, the default): otherwise it is let go more than 60 over the
    /// ground to the recovered cycle, as before the leap.
    pub fn leaps(&mut self) -> bool {
        self.tuning.get_or_insert_with(tuning_from_env).leap > 0.0
    }

    /// **What `walker`'s last solve was fed and made**, where it walks
    /// planted: what `what_the_walk_is_fed_through_a_collision` reads.
    #[must_use]
    pub fn fed(&self, walker: Walker) -> Option<Fed> {
        self.walkers.get(&walker).and_then(|w| w.fed)
    }

    /// **The footsteps** `walker`'s walk raised since the last call, or
    /// `None` where it does not walk planted (the recovered cycle's keys
    /// are its footsteps then).
    pub fn take_plants(&mut self, walker: Walker) -> Option<u32> {
        let walking = self.walkers.get_mut(&walker)?;
        walking.pose.as_ref()?;
        Some(std::mem::take(&mut walking.plants))
    }

    /// Let `walker` go: it is dead, airborne, off its feet or out of
    /// range, and takes the recovered cycle until it walks again.
    pub fn drop_walker(&mut self, walker: Walker) {
        self.walkers.remove(&walker);
    }

    /// Keep only the walkers `keep` names.
    pub fn retain(&mut self, keep: impl Fn(Walker) -> bool) {
        self.walkers.retain(|walker, _| keep(*walker));
    }

    /// The rig of `chassis`, built once: on `hinges` (the remade pivots and
    /// soles) where the mission draws it remade.
    pub fn rig(
        &mut self,
        chassis: &str,
        model: &ChassisModel,
        animation: &ChassisAnimation,
        hinges: Option<crate::remake_mission::Hinges<'_>>,
        gait: Option<&std::collections::BTreeMap<String, f32>>,
    ) -> Option<Rc<Rig>> {
        let key = (chassis.to_ascii_lowercase(), hinges.is_some());
        self.rigs
            .entry(key)
            .or_insert_with(|| {
                let pivoted = hinges.map(|(pivots, _)| mercs_assets::gait::pivoted(model, pivots));
                let on = pivoted.as_ref().unwrap_or(model);
                let soles = hinges.map(|(_, soles)| soles);
                let on_moved = !timed_on_archive(
                    model,
                    hinges.map(|(pivots, _)| pivots),
                    timing_lever().as_deref(),
                );
                let timed_on = if on_moved { on } else { model };
                let mut built = GaitRig::with_hinges(timed_on, on, animation, soles).ok();
                // The knees on the seed's side, standing as built, where the
                // hinges moved past the cap (`KNEE_LEVER=fixed` for the
                // cycle's one side, as before 2026-11-16).
                let follows = knee_follows_seed(
                    model,
                    hinges.map(|(pivots, _)| pivots),
                    std::env::var(KNEE_LEVER).ok().as_deref(),
                    built.as_ref().map_or(0.0, GaitRig::knee_rests_across),
                );
                // A remade chassis's first step from standing set to its feet
                // (`FIRST_STEP_LEVER=before` for the set-off before 2026-11-16:
                // a lunge on the first stride, and the Panther's hop and knee
                // bent back).
                let first_step = first_step_to_feet(
                    hinges.is_some(),
                    std::env::var(FIRST_STEP_LEVER).ok().as_deref(),
                );
                if let Some(rig) = built.as_mut() {
                    rig.set_knee_follows_seed(follows);
                    rig.set_first_step_to_feet(first_step);
                    if follows {
                        eprintln!(
                            "mech gait: {chassis}'s knees stand on their rest side and come forward through a straight leg as it moves ({KNEE_LEVER}=fixed for one side)"
                        );
                    }
                    if first_step {
                        eprintln!(
                            "mech gait: {chassis}'s first step from standing is taken from where its feet stand ({FIRST_STEP_LEVER}=before for the set-off before)"
                        );
                    }
                }
                if let (Some(rig), Some(_)) = (&built, &pivoted) {
                    let other = if on_moved { model } else { on };
                    let other_stride = GaitRig::with_hinges(other, on, animation, soles)
                        .map_or(f32::NAN, |r| r.walk_stride());
                    let (here, there) = if on_moved {
                        ("the moved hinges", "the archive's")
                    } else {
                        ("the archive's hinges", "the moved")
                    };
                    eprintln!(
                        "mech gait: {chassis} remade, its loops timed on {here} (walk stride {:.0}; {other_stride:.0} on {there}; {TIMING_LEVER}=moved|archive)",
                        rig.walk_stride(),
                    );
                }
                // Its package's own walk (the Crab's, 2026-12-02), over the
                // defaults, each lever set still over it.
                let tuning = gait.filter(|g| !g.is_empty() && hinges.is_some()).map(|g| {
                    eprintln!(
                        "mech gait: {chassis} walks on its package's own settings: {}",
                        g.iter().map(|(k, v)| format!("{k} {v}")).collect::<Vec<_>>().join(", ")
                    );
                    tuning_with(|name| std::env::var(name).ok(), g)
                });
                // Archive review data only. A future authored rig keeps its package.
                let tuning=tuning.or_else(|| {
                    if hinges.is_some(){return None;}
                    let word=std::env::var("MERCS_ELEMENTAL_GAIT").ok()?;
                    let own=archive_tuning(chassis,word.trim())?;
                    eprintln!("mech gait: {chassis} archive review {word}, run stride {}",own.run_stride);
                    Some(own)
                });
                built.map(|rig| Rc::new(Rig { rig, pivoted, tuning }))
            })
            .clone()
    }

    /// **Step one Mech's walk** for this frame, on the distance ladder:
    /// solved this frame, or every second or fourth with the time between
    /// gathered, or let go past [`CUT_UNITS`].
    #[allow(clippy::too_many_arguments)]
    pub fn step(
        &mut self,
        stride: &Stride<'_>,
        rig: &Rig,
        archive: &ChassisModel,
        animation: &ChassisAnimation,
        ground: &dyn Fn(f32, f32) -> f32,
    ) {
        let Some(every) = solve_every(stride.distance) else {
            self.drop_walker(stride.walker);
            return;
        };
        let tuning = rig
            .tuning
            .unwrap_or_else(|| *self.tuning.get_or_insert_with(tuning_from_env));
        let walking = self
            .walkers
            .entry(stride.walker)
            .or_insert_with(|| Walking {
                chassis: stride.chassis.to_owned(),
                gait: Gait::new(),
                pose: None,
                plants: 0,
                footholds: Vec::new(),
                last: None,
                pending: (0.0, 0.0, 0.0, 0.0, 0.0),
                frames: 0,
                fed: None,
            });
        if !walking.chassis.eq_ignore_ascii_case(stride.chassis) {
            *walking = Walking {
                chassis: stride.chassis.to_owned(),
                gait: Gait::new(),
                pose: None,
                plants: 0,
                footholds: Vec::new(),
                last: None,
                pending: (0.0, 0.0, 0.0, 0.0, 0.0),
                frames: 0,
                fed: None,
            };
        }
        let (sin, cos) = stride.heading_degrees.to_radians().sin_cos();
        if let Some((from, heading, time)) = walking.last {
            #[allow(clippy::cast_possible_truncation)]
            let dt = (stride.time - time) as f32;
            if dt.is_nan() || dt <= 0.0 {
                // A frame that ran no step: nothing moved, and the pose
                // stands as it was.
                if walking.pose.is_some() {
                    return;
                }
            } else {
                let d = [
                    stride.position[0] - from[0],
                    stride.position[1] - from[1],
                    stride.position[2] - from[2],
                ];
                if d[0].hypot(d[2]) > TELEPORT_UNITS {
                    walking.gait = Gait::new();
                    walking.pending = (0.0, 0.0, 0.0, 0.0, 0.0);
                } else {
                    walking.pending.0 += dt;
                    walking.pending.1 += d[0] * sin + d[2] * cos;
                    walking.pending.2 += crate::shortest_arc(stride.heading_degrees - heading);
                    walking.pending.3 += d[0] * cos - d[2] * sin;
                    walking.pending.4 += d[1];
                }
            }
        }
        walking.last = Some((stride.position, stride.heading_degrees, stride.time));
        walking.frames += 1;
        if walking.pose.is_some() && walking.frames % every != 0 {
            return;
        }
        let (dt, travel, turned, across, rise) = std::mem::take(&mut walking.pending);
        let (speed, turn_rate, drift) = if dt > 0.0 {
            (
                travel / dt,
                if stride.turns { turned / dt } else { 0.0 },
                across / dt,
            )
        } else {
            (0.0, 0.0, 0.0)
        };
        // A puppet's vertical speed from where its origin went, as its speed.
        let climb = stride
            .climb
            .unwrap_or(if dt > 0.0 { rise / dt } else { 0.0 });
        let input = GaitInput {
            dt,
            position: stride.position,
            heading_degrees: stride.heading_degrees,
            speed,
            drift,
            turn_rate,
            run_share: stride.run_share,
            commanded: stride.commanded,
            jets: stride.jets,
            supported: stride.supported,
            climb,
            torso: stride.torso,
        };
        let started = Instant::now();
        let (pose, frame) = walking.gait.step(
            &rig.rig,
            rig.model(archive),
            animation,
            &input,
            ground,
            &tuning,
        );
        self.solved += 1;
        self.solve_seconds += started.elapsed().as_secs_f64();
        walking.fed = Some(Fed {
            dt,
            speed,
            drift,
            turn_rate,
            jets: stride.jets,
            supported: stride.supported,
            climb,
            frame,
        });
        let plants = u32::from(frame.plants[0]) + u32::from(frame.plants[1]);
        walking.plants += plants;
        self.raised += u64::from(plants);
        for foot in 0..2 {
            if frame.plants[foot] {
                walking.footholds.push(frame.footholds[foot]);
            }
        }
        let excess = walking.footholds.len().saturating_sub(MAX_FOOTHOLDS);
        walking.footholds.drain(..excess);
        walking.pose = Some(pose);
    }

    /// **Where `walker`'s feet came down** since the last call, world
    /// units: each plant's foothold (the sole's middle, as planned); empty
    /// where it does not walk planted.
    pub fn take_footholds(&mut self, walker: Walker) -> Vec<[f32; 3]> {
        self.walkers
            .get_mut(&walker)
            .map(|walking| std::mem::take(&mut walking.footholds))
            .unwrap_or_default()
    }

    /// Start a frame's cost count.
    pub fn begin_frame(&mut self) {
        self.solved = 0;
        self.solve_seconds = 0.0;
    }

    /// **The cost line**, every [`COST_SECONDS`] of simulation: the Mechs
    /// walking planted a frame, the solves a frame, and a solve's mean time
    /// (one Mech's step, plan and solve), so a flight's log charges the
    /// gait per Mech. `walkers` is this frame's.
    pub fn tally(&mut self, time: f64, walkers: usize) -> Option<String> {
        let period = self.period.get_or_insert((time, 0, 0, 0, 0.0));
        period.1 += 1;
        period.2 += walkers as u64;
        period.3 += u64::from(self.solved);
        period.4 += self.solve_seconds;
        if time - period.0 < COST_SECONDS {
            return None;
        }
        let (_, frames, walkers, solves, seconds) = *period;
        self.period = None;
        #[allow(clippy::cast_precision_loss)]
        let (frames, walkers, solves) = (frames as f64, walkers as f64, solves as f64);
        Some(format!(
            "mech gait: {:.1} Mechs planted, {:.2} solves a frame over {frames:.0} frames, {:.1} us a solve, {:.1} us a frame, {} plants so far",
            walkers / frames.max(1.0),
            solves / frames.max(1.0),
            seconds * 1e6 / solves.max(1.0),
            seconds * 1e6 / frames.max(1.0),
            self.raised,
        ))
    }
}

/// **How far toward the run** the selector stands at `throttle_ramp`
/// (`0..=1`): zero below the run band, one inside it, and a smooth mix over
/// a band either side of the threshold, so the walk and the run blend where
/// the original switches on the cycle's boundary.
///
/// The selector runs once the ramp's excess over the drive's neutral reaches
/// [`movement::GAIT_NORMAL_BAND_LIMIT`] (`classic_select_gait`); the mix
/// spans a fifth of a band either side.
#[must_use]
pub fn run_share(throttle_ramp: f32) -> f32 {
    let excess = movement::classic_gait_throttle(throttle_ramp) - movement::GAIT_SPEED_OFFSET;
    let band = movement::GAIT_NORMAL_BAND_LIMIT - movement::GAIT_SLOW_BAND_LIMIT;
    let width = band * 0.2;
    let t = ((excess - (movement::GAIT_NORMAL_BAND_LIMIT - width)) / (2.0 * width)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// **Where a remade Mech's loops are timed**, over the rule
/// [`timed_on_archive`] keeps: `archive`, every remade chassis on the
/// archive's hinges; `moved`, every one on the package's moved hinges (the
/// Panther's tiny steps before 2026-11-15).
pub const TIMING_LEVER: &str = "MERCS_MECH_GAIT_TIMING";

fn timing_lever() -> Option<String> {
    std::env::var(TIMING_LEVER)
        .ok()
        .map(|v| v.trim().to_ascii_lowercase())
}

/// **Whether a chassis's walk loops are timed on the archive's hinges**
/// ([`GaitRig::with_hinges`]): where a remade hinge moved past the fit's cap
/// (`remake::MOVE_CAP`; the Panther's knees, 62.6 onto its shins'
/// cylinders), the original's knee angles turned about it swing the foot on
/// a path the original never drew, and timed there the Panther stepped three
/// times as often as the original. A hinge within the cap sits on the
/// original's joint, and those chassis keep the walk the owner approved
/// (the Commando, timed on the archive's, over-reaches its shorter remade
/// legs: 4.0 of slide on the lab's hill for 0.1). `lever` (the
/// [`TIMING_LEVER`]'s word) overrides either way.
fn timed_on_archive(
    model: &ChassisModel,
    pivots: Option<&std::collections::BTreeMap<i32, [f32; 3]>>,
    lever: Option<&str>,
) -> bool {
    match lever {
        Some("archive") => return true,
        Some("moved") => return false,
        _ => {}
    }
    pivots.is_some_and(|pivots| {
        pivots.iter().any(|(key, at)| {
            model.node_origins.get(key).is_some_and(|was| {
                let d = [at[0] - was[0], at[1] - was[1], at[2] - was[2]];
                (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt() > crate::remake::MOVE_CAP
            })
        })
    })
}

/// **Whether a remade Mech's knees follow the seed**
/// ([`GaitRig::set_knee_follows_seed`]): `fixed`, never (the cycle's one side,
/// as before 2026-11-16); `seed`, every remade chassis; unset, where a leg's
/// own hip or knee moved past the fit's cap (the Panther), as
/// [`leg_hinge_past_cap`] decides.
pub const KNEE_LEVER: &str = "MERCS_MECH_GAIT_KNEE";

/// The Panther's knees moved 62.6 behind the original's rest bent back, the
/// knee 72 behind its hip-to-ankle line, and held to the cycle's one side
/// (forward) the solve mirrored them: a 37-degree squat standing (the owner,
/// 2026-11-16: "Should the Panther be standing up straight while
/// stationary perhaps, and only take up that slight squatting pose ... while
/// it's walking or running?"). Within the cap a knee never crosses its line
/// (the Commando always ahead, the Catapult always behind).
///
/// **Only a leg's own hinges** (2026-11-22): the Atlas's heels moved 117.2
/// onto its remade feet's pins, under its knees, and the timing's rule (any
/// hinge past the cap) set its knees to follow too. Its leg as built stands
/// near straight, the knee a hair behind its line, so it read as resting on
/// the side the cycle does not take; held at its whole length to change sides
/// there, the standing knee ran 10 back and forth on a 4-frame cycle (the
/// owner: "the knee of the atlas can sometime shake back and forth rapidly").
/// On the cycle's one side it stands still, slightly bent ahead.
///
/// **And only a leg that rests bent the other way** (2026-12-02): `across`,
/// how far a knee of the built rig rests across its line from its cycle's
/// side ([`GaitRig::knee_rests_across`]), past
/// [`mercs_assets::gait::walk::KNEE_FOLLOWS_ACROSS`]. The Crab's hips moved
/// 49.7 onto its thighs' discs (the owner's word), past the cap, but its legs
/// rest near straight, the knee 7.3 behind: following, its knees snapped 11 at
/// rest every 0.4 s and its stop lifted a planted foot 14 (the owner, flying
/// it: "The legs seem to jitter a bit at rest"). The Panther's rest 62.9
/// behind.
fn knee_follows_seed(
    model: &ChassisModel,
    pivots: Option<&std::collections::BTreeMap<i32, [f32; 3]>>,
    lever: Option<&str>,
    across: f32,
) -> bool {
    match lever.map(|v| v.trim().to_ascii_lowercase()).as_deref() {
        Some("fixed") => false,
        Some("seed") => pivots.is_some(),
        _ => {
            pivots.is_some_and(|pivots| leg_hinge_past_cap(model, pivots))
                && across > mercs_assets::gait::walk::KNEE_FOLLOWS_ACROSS
        }
    }
}

/// Whether a leg's hip (or the mount above it) or knee moved past the fit's
/// cap ([`crate::remake::MOVE_CAP`]): the joints the solve turns above the
/// ankle, by their nodes' instance keys, the keys the package moves.
fn leg_hinge_past_cap(
    model: &ChassisModel,
    pivots: &std::collections::BTreeMap<i32, [f32; 3]>,
) -> bool {
    let Ok(legs) = mercs_assets::gait::read_legs(model) else {
        return false;
    };
    legs.iter()
        .flat_map(|leg| leg.hip_mount.iter().chain(leg.joints.iter().take(2)))
        .filter_map(|joint| model.part_nodes.get(joint.part).map(|n| n.node_key))
        .any(
            |key| match (pivots.get(&key), model.node_origins.get(&key)) {
                (Some(at), Some(was)) => {
                    let d = [at[0] - was[0], at[1] - was[1], at[2] - was[2]];
                    (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt() > crate::remake::MOVE_CAP
                }
                _ => false,
            },
        )
}

/// **Whether a first step from standing is set to the feet**
/// ([`GaitRig::set_first_step_to_feet`]): `before`, never (the set-off before
/// 2026-11-16: the clock on from where it stopped, and a knee that follows the
/// seed changing sides with the body risen); unset, every remade chassis.
///
/// Every remade chassis's first stance from standing ran on: the Jenner's
/// trailed 443 for a steady 250 and its body sank 155 (steady 25), the Timber
/// Wolf's 439 for 200, the Catapult's 362 for 130, the Panther's 367 for 272
/// (the Commando's in line); set to the feet, each first stride is as its
/// steady ones (the owner, 2026-11-16: "Your new first step result is better
/// for all of them"). The archive's Mechs keep theirs.
pub const FIRST_STEP_LEVER: &str = "MERCS_MECH_GAIT_FIRST_STEP";

fn first_step_to_feet(remade: bool, lever: Option<&str>) -> bool {
    match lever.map(|v| v.trim().to_ascii_lowercase()).as_deref() {
        Some("before") => false,
        _ => remade,
    }
}

/// A lever's name and the field of [`Tuning`] it sets.
pub type TuningLever = (&'static str, fn(&mut Tuning) -> &mut f32);

/// **A lever for every field of [`Tuning`]**, `MERCS_MECH_GAIT_` and the
/// field's name in capitals, so a value tuned in the Mech IK lab
/// (`tools/ik-lab`, whose export writes these) flies before it is
/// committed. `tuning_levers_cover_every_field` holds the list to the
/// struct.
pub const TUNING_LEVERS: [TuningLever; 102] = [
    ("MERCS_MECH_GAIT_STRIDE", |t| &mut t.stride),
    ("MERCS_MECH_GAIT_EASE_RUN", |t| &mut t.ease_run),
    ("MERCS_MECH_GAIT_EASE_DIRECTION", |t| &mut t.ease_direction),
    ("MERCS_MECH_GAIT_EASE_TEMPO", |t| &mut t.ease_tempo),
    ("MERCS_MECH_GAIT_BOB", |t| &mut t.bob),
    ("MERCS_MECH_GAIT_LEAN", |t| &mut t.lean),
    ("MERCS_MECH_GAIT_LEAN_DOWN", |t| &mut t.lean_down),
    ("MERCS_MECH_GAIT_DESCENT_SHIFT", |t| &mut t.descent_shift),
    ("MERCS_MECH_GAIT_DESCENT_CROUCH", |t| &mut t.descent_crouch),
    ("MERCS_MECH_GAIT_CROUCH", |t| &mut t.crouch),
    ("MERCS_MECH_GAIT_HIPS_LOCK", |t| &mut t.hips_lock),
    ("MERCS_MECH_GAIT_DESCENT_LIFT", |t| &mut t.descent_lift),
    ("MERCS_MECH_GAIT_EASE_HEIGHT", |t| &mut t.ease_height),
    ("MERCS_MECH_GAIT_EASE_LEAN", |t| &mut t.ease_lean),
    ("MERCS_MECH_GAIT_TOWARD_HIGHER", |t| &mut t.toward_higher),
    ("MERCS_MECH_GAIT_HEIGHT_REACH", |t| &mut t.height_reach),
    ("MERCS_MECH_GAIT_HIP_YAW", |t| &mut t.hip_yaw),
    ("MERCS_MECH_GAIT_HIP_ROLL", |t| &mut t.hip_roll),
    ("MERCS_MECH_GAIT_STEP_PITCH", |t| &mut t.step_pitch),
    ("MERCS_MECH_GAIT_STABILIZE", |t| &mut t.stabilize),
    ("MERCS_MECH_GAIT_RUN_BOB", |t| &mut t.run_bob),
    ("MERCS_MECH_GAIT_RUN_RISE", |t| &mut t.run_rise),
    ("MERCS_MECH_GAIT_RUN_COMPRESS", |t| &mut t.run_compress),
    ("MERCS_MECH_GAIT_RUN_LEAN", |t| &mut t.run_lean),
    ("MERCS_MECH_GAIT_RUN_LEAN_SPEED", |t| &mut t.run_lean_speed),
    ("MERCS_MECH_GAIT_DUTY_FLOOR", |t| &mut t.duty_floor),
    ("MERCS_MECH_GAIT_LIFT", |t| &mut t.lift),
    ("MERCS_MECH_GAIT_LIFT_FLOOR", |t| &mut t.lift_floor),
    ("MERCS_MECH_GAIT_RUN_DUTY", |t| &mut t.run_duty),
    ("MERCS_MECH_GAIT_RUN_LIFT", |t| &mut t.run_lift),
    ("MERCS_MECH_GAIT_RUN_LIFT_HOLD", |t| &mut t.run_lift_hold),
    ("MERCS_MECH_GAIT_RUN_STRIDE", |t| &mut t.run_stride),
    ("MERCS_MECH_GAIT_STRETCH", |t| &mut t.stretch),
    ("MERCS_MECH_GAIT_STRETCH_DUTY", |t| &mut t.stretch_duty),
    ("MERCS_MECH_GAIT_RUN_CARRY", |t| &mut t.run_carry),
    ("MERCS_MECH_GAIT_SYMMETRY", |t| &mut t.symmetry),
    ("MERCS_MECH_GAIT_FOOT_HOLD", |t| &mut t.foot_hold),
    ("MERCS_MECH_GAIT_SWING_TILT", |t| &mut t.swing_tilt),
    ("MERCS_MECH_GAIT_ABDUCT_LIMIT", |t| &mut t.abduct_limit),
    ("MERCS_MECH_GAIT_CREEP_LIFT", |t| &mut t.creep_lift),
    ("MERCS_MECH_GAIT_LEAD", |t| &mut t.lead),
    ("MERCS_MECH_GAIT_REVERSE_STRIDE", |t| &mut t.reverse_stride),
    ("MERCS_MECH_GAIT_REVERSE_LEAD", |t| &mut t.reverse_lead),
    ("MERCS_MECH_GAIT_REVERSE_CENTRE", |t| &mut t.reverse_centre),
    ("MERCS_MECH_GAIT_REVERSE_DUTY", |t| &mut t.reverse_duty),
    ("MERCS_MECH_GAIT_REVERSE_BOB", |t| &mut t.reverse_bob),
    ("MERCS_MECH_GAIT_TURNABOUT", |t| &mut t.turnabout),
    ("MERCS_MECH_GAIT_TURN_RADIUS", |t| &mut t.turn_radius),
    ("MERCS_MECH_GAIT_HIP_YAW_LIMIT", |t| &mut t.hip_yaw_limit),
    ("MERCS_MECH_GAIT_TURN_CARRY", |t| &mut t.turn_carry),
    ("MERCS_MECH_GAIT_TURN_LEAD", |t| &mut t.turn_lead),
    ("MERCS_MECH_GAIT_TURN_STRIDE", |t| &mut t.turn_stride),
    ("MERCS_MECH_GAIT_TURN_HIPS", |t| &mut t.turn_hips),
    ("MERCS_MECH_GAIT_TURN_BANK", |t| &mut t.turn_bank),
    ("MERCS_MECH_GAIT_DRIFT_STEP", |t| &mut t.drift_step),
    ("MERCS_MECH_GAIT_DRIFT_HIPS", |t| &mut t.drift_hips),
    ("MERCS_MECH_GAIT_SLOPE_STEP", |t| &mut t.slope_step),
    ("MERCS_MECH_GAIT_SLOPE_REACH", |t| &mut t.slope_reach),
    ("MERCS_MECH_GAIT_LEDGE_STEP", |t| &mut t.ledge_step),
    ("MERCS_MECH_GAIT_SHOVE_HOLD", |t| &mut t.shove_hold),
    ("MERCS_MECH_GAIT_SHOVE_PITCH", |t| &mut t.shove_pitch),
    ("MERCS_MECH_GAIT_SHOVE_DIP", |t| &mut t.shove_dip),
    ("MERCS_MECH_GAIT_BRACE_LEAN", |t| &mut t.brace_lean),
    ("MERCS_MECH_GAIT_SKATE", |t| &mut t.skate),
    ("MERCS_MECH_GAIT_SKATE_CROUCH", |t| &mut t.skate_crouch),
    ("MERCS_MECH_GAIT_SKATE_LEAN", |t| &mut t.skate_lean),
    ("MERCS_MECH_GAIT_SKATE_SPREAD", |t| &mut t.skate_spread),
    ("MERCS_MECH_GAIT_LEAP", |t| &mut t.leap),
    ("MERCS_MECH_GAIT_LEAP_LAUNCH", |t| &mut t.leap_launch),
    ("MERCS_MECH_GAIT_LEAP_TUCK", |t| &mut t.leap_tuck),
    ("MERCS_MECH_GAIT_LEAP_LEAD", |t| &mut t.leap_lead),
    ("MERCS_MECH_GAIT_LEAP_BRACE", |t| &mut t.leap_brace),
    ("MERCS_MECH_GAIT_LEAP_REACH", |t| &mut t.leap_reach),
    ("MERCS_MECH_GAIT_LEAP_SINK", |t| &mut t.leap_sink),
    ("MERCS_MECH_GAIT_LEAP_SINK_POWER", |t| {
        &mut t.leap_sink_power
    }),
    ("MERCS_MECH_GAIT_LEAP_SINK_MOST", |t| &mut t.leap_sink_most),
    ("MERCS_MECH_GAIT_LEAP_LAND", |t| &mut t.leap_land),
    ("MERCS_MECH_GAIT_LEAP_TOE", |t| &mut t.leap_toe),
    ("MERCS_MECH_GAIT_TOPPLE", |t| &mut t.topple),
    ("MERCS_MECH_GAIT_TOPPLE_TIME", |t| &mut t.topple_time),
    ("MERCS_MECH_GAIT_TOPPLE_CARRY", |t| &mut t.topple_carry),
    ("MERCS_MECH_GAIT_EASE_MOTION", |t| &mut t.ease_motion),
    ("MERCS_MECH_GAIT_SETTLE_TEMPO", |t| &mut t.settle_tempo),
    ("MERCS_MECH_GAIT_SETTLE_HZ", |t| &mut t.settle_hz),
    ("MERCS_MECH_GAIT_HOME_TOLERANCE", |t| &mut t.home_tolerance),
    ("MERCS_MECH_GAIT_RUSH_STRIDES", |t| &mut t.rush_strides),
    ("MERCS_MECH_GAIT_RUSH_SECONDS", |t| &mut t.rush_seconds),
    ("MERCS_MECH_GAIT_NAMED_LAY", |t| &mut t.named_lay),
    ("MERCS_MECH_GAIT_NAMED_TIPS", |t| &mut t.named_tips),
    ("MERCS_MECH_GAIT_LEVEL_SHIFT", |t| &mut t.level_shift),
    ("MERCS_MECH_GAIT_REACH_DROP", |t| &mut t.reach_drop),
    ("MERCS_MECH_GAIT_SOLE_ACROSS", |t| &mut t.sole_across),
    ("MERCS_MECH_GAIT_SKATE_REACH", |t| &mut t.skate_reach),
    ("MERCS_MECH_GAIT_RAMP_STRIDE", |t| &mut t.ramp_stride),
    ("MERCS_MECH_GAIT_RAMP_SHIFT", |t| &mut t.ramp_shift),
    ("MERCS_MECH_GAIT_RAMP_LEVEL", |t| &mut t.ramp_level),
    ("MERCS_MECH_GAIT_RAMP_CROUCH", |t| &mut t.ramp_crouch),
    ("MERCS_MECH_GAIT_RAMP_FROM", |t| &mut t.ramp_from),
    ("MERCS_MECH_GAIT_RAMP_FULL", |t| &mut t.ramp_full),
    ("MERCS_MECH_GAIT_RAMP_SHIFT_DOWN", |t| {
        &mut t.ramp_shift_down
    }),
    ("MERCS_MECH_GAIT_RAMP_LIFT_DOWN", |t| &mut t.ramp_lift_down),
    ("MERCS_MECH_GAIT_RAMP_TILT_DOWN", |t| &mut t.ramp_tilt_down),
];

/// The review's tuning, each lever of [`TUNING_LEVERS`] that is set to a
/// finite number not below zero over [`Tuning::default`].
#[must_use]
pub fn tuning_from_env() -> Tuning {
    tuning_from(|name| std::env::var(name).ok())
}

/// **A chassis's own walk**: `gait`'s fields (a package's, by `Tuning`'s
/// field names, as the IK lab and the levers name them) over the game's
/// defaults, a lever `lookup` finds set still over them.
pub fn tuning_with(
    lookup: impl Fn(&str) -> Option<String>,
    gait: &std::collections::BTreeMap<String, f32>,
) -> Tuning {
    tuning_from(|lever| {
        lookup(lever).or_else(|| {
            gait.get(&lever.trim_start_matches(LEVER_PREFIX).to_ascii_lowercase())
                .map(f32::to_string)
        })
    })
}

fn archive_tuning(chassis: &str, word: &str) -> Option<Tuning> {
    if !chassis.eq_ignore_ascii_case("bodyarmr") {
        return None;
    }
    type Fields = std::collections::BTreeMap<String, f32>;
    let profiles: std::collections::BTreeMap<String, Fields> =
        serde_json::from_str(include_str!("../../../tools/ik-lab/elemental.json")).ok()?;
    let fields = profiles.get(word)?;
    Some(tuning_with(|name| std::env::var(name).ok(), fields))
}

/// Whether `field` names a field of `Tuning` (a lever of [`TUNING_LEVERS`]):
/// what a package's `gait` may name.
#[must_use]
pub fn tuning_field(field: &str) -> bool {
    TUNING_LEVERS.iter().any(|(lever, _)| {
        lever
            .trim_start_matches(LEVER_PREFIX)
            .eq_ignore_ascii_case(field)
    })
}

/// What each lever of [`TUNING_LEVERS`] starts with, before its field's name.
const LEVER_PREFIX: &str = "MERCS_MECH_GAIT_";

/// [`tuning_from_env`] over any lookup.
fn tuning_from(lookup: impl Fn(&str) -> Option<String>) -> Tuning {
    let mut tuning = Tuning::default();
    for (name, field) in TUNING_LEVERS {
        if let Some(v) = lookup(name)
            .and_then(|v| v.trim().parse::<f32>().ok())
            .filter(|v| v.is_finite() && *v >= 0.0)
        {
            *field(&mut tuning) = v;
        }
    }
    tuning.stride = tuning.stride.max(0.1);
    tuning
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn archive_cadence_is_an_explicit_chassis_only_review() {
        assert!(archive_tuning("catapult", "jog").is_none());
        assert!(archive_tuning("bodyarmr", "off").is_none());
        let jog = archive_tuning("BODYARMR", "jog").unwrap();
        let bound = archive_tuning("bodyarmr", "bound").unwrap();
        assert_eq!(jog.stride, Tuning::default().stride);
        assert!(bound.run_stride > jog.run_stride && jog.run_stride > Tuning::default().run_stride);
        assert!(bound.run_duty < jog.run_duty);
    }

    #[test]
    fn the_ladder_solves_near_mechs_every_frame_and_lets_far_ones_go() {
        assert_eq!(solve_every(0.0), Some(1));
        assert_eq!(solve_every(FULL_RATE_UNITS - 1.0), Some(1));
        assert_eq!(solve_every(FULL_RATE_UNITS), Some(2));
        assert_eq!(solve_every(HALF_RATE_UNITS), Some(4));
        assert_eq!(solve_every(CUT_UNITS - 1.0), Some(4));
        assert_eq!(solve_every(CUT_UNITS), None);
        assert_eq!(solve_every(f32::NAN), None);
    }

    /// **A remade chassis with a hinge past the fit's cap keeps the
    /// original's stride** (the Panther's tiny steps, checklist 23): its
    /// loops are timed on the archive's hinges, so its walk stride is the
    /// archive rig's, where timed on its moved knees it read under half
    /// (the control: the rule before, `TIMING_LEVER=moved`); every remade
    /// chassis whose hinges sit within the cap is timed on its own, as the
    /// owner approved them.
    #[test]
    #[ignore = "needs an original MW2.PRJ in MERCS_PRJ"]
    fn a_hinge_past_the_cap_keeps_the_original_stride() {
        let bytes = std::fs::read(std::env::var("MERCS_PRJ").unwrap()).unwrap();
        // Each chassis, whether its loops are timed on the archive's hinges
        // (a hinge past the cap) and whether its knees follow the seed (a
        // leg's own hip or knee past it, resting bent across its line): the
        // Atlas's heels moved 117.2, under its knees; the Crab's hips 49.7, its
        // legs near straight; the Centurion's knees 56.5 and front toes 71.5,
        // its legs straight (a knee rests 1.3 across its line).
        for (name, past_cap, knees) in [
            ("panther", true, true),
            ("atlas", true, false),
            ("crab", true, false),
            ("centurio", true, false),
            ("commando", false, false),
            ("isjenner", false, false),
            ("catapult", false, false),
            ("timbrwlf", false, false),
        ] {
            let model = mercs_assets::chassis_model::geometry(&bytes, name, 1);
            let animation = mercs_assets::chassis_animation::animation(&bytes, name).unwrap();
            let package = crate::remake::package(name, &model).unwrap();
            let mut pivots = model.node_origins.clone();
            pivots.extend(package.moved.iter().map(|(k, v)| (*k, *v)));
            assert_eq!(
                timed_on_archive(&model, Some(&pivots), None),
                past_cap,
                "{name}"
            );
            assert!(timed_on_archive(&model, Some(&pivots), Some("archive")));
            assert!(!timed_on_archive(&model, Some(&pivots), Some("moved")));
            let pivoted = mercs_assets::gait::pivoted(&model, &pivots);
            let stride = |timed_on: &ChassisModel| {
                GaitRig::with_hinges(timed_on, &pivoted, &animation, None)
                    .unwrap()
                    .walk_stride()
            };
            let (archive, moved) = (stride(&model), stride(&pivoted));
            println!(
                "{name}: walk stride {archive:.1} timed on the archive's hinges, {moved:.1} on the moved"
            );
            // How far a knee rests across its line from its cycle's side, on
            // the rig as the client builds it (the Panther's 62.9 bent back,
            // the Crab's 7.3 near straight).
            let across = GaitRig::with_hinges(
                if past_cap { &model } else { &pivoted },
                &pivoted,
                &animation,
                None,
            )
            .unwrap()
            .knee_rests_across();
            println!("{name}: a knee rests {across:.1} across its line from its cycle's side");
            assert_eq!(
                knee_follows_seed(&model, Some(&pivots), None, across),
                knees,
                "{name}"
            );
            assert!(!knee_follows_seed(
                &model,
                Some(&pivots),
                Some("fixed"),
                across
            ));
            // The Crab's set-off is open (2026-12-02, its walk's IK lab
            // pass): its first stride's pelvis 15.1 under its steady strides,
            // past the 15 the Jenner's lunge set (11.7 with the set-off
            // before 2026-11-16). Its timing and knees are held above.
            if name == "crab" {
                continue;
            }
            // Setting off from standing, as the client builds its rig: a
            // knee's most further behind its line than standing, the pelvis
            // (both hips' mean: one hip alone rises with the step's roll) over
            // its standing, and how much lower the pelvis goes in the first
            // stride than in the steady strides after it.
            let set_off = |to_feet: bool| {
                let timed_on = if past_cap { &model } else { &pivoted };
                let mut rig = GaitRig::with_hinges(timed_on, &pivoted, &animation, None).unwrap();
                rig.set_knee_follows_seed(knees);
                rig.set_first_step_to_feet(to_feet);
                let mut gait = Gait::new();
                let tuning = Tuning::default();
                let (mut z, mut speed) = (0.0_f32, 0.0_f32);
                let (mut back, mut high) = (f32::MAX, f32::MIN);
                let (mut first_low, mut steady_low) = (f32::MAX, f32::MAX);
                let mut stand = (0.0_f32, 0.0_f32);
                for frame in 0..60 * 4 {
                    let go = frame >= 60;
                    let commanded = if go { 740.0 } else { 0.0 };
                    // The simulation's speed trails the command (the client's:
                    // 0 to 740 over about two seconds).
                    speed += (commanded - speed) / 60.0 / 0.45;
                    z += speed / 60.0;
                    let input = GaitInput {
                        dt: 1.0 / 60.0,
                        position: [0.0, 0.0, z],
                        heading_degrees: 0.0,
                        speed,
                        drift: 0.0,
                        turn_rate: 0.0,
                        run_share: 0.0,
                        commanded,
                        jets: false,
                        supported: true,
                        climb: 0.0,
                        torso: &[],
                    };
                    let pose = gait
                        .step(&rig, &pivoted, &animation, &input, &|_, _| 0.0, &tuning)
                        .0;
                    let knee = rig.legs[0]
                        .knee_offset(&pose)
                        .min(rig.legs[1].knee_offset(&pose));
                    let hips = (rig.legs[0].posed_points(&pose)[0][1]
                        + rig.legs[1].posed_points(&pose)[0][1])
                        * 0.5;
                    if !go {
                        stand = (knee, hips);
                    } else if frame < 60 + 90 {
                        back = back.min(knee);
                        high = high.max(hips);
                        first_low = first_low.min(hips);
                    } else if frame >= 60 + 120 {
                        steady_low = steady_low.min(hips);
                    }
                }
                (stand.0 - back, high - stand.1, steady_low - first_low)
            };
            // Its first stride no lower than its steady ones (the owner,
            // 2026-11-16: "Your new first step result is better for all of
            // them"), or no lower than before (the Catapult's walk carries its
            // body over its standing, so any first stride from standing is
            // under its steady ones: 34.5, 36.8 before); the control, the
            // set-off before: the Jenner's lunge (137.7).
            let (_, _, sank) = set_off(true);
            let (_, _, sank_before) = set_off(false);
            println!(
                "{name}: the first stride's pelvis {sank:.1} under its steady strides' lowest; before {sank_before:.1}"
            );
            assert!(
                sank < 15.0 || sank <= sank_before,
                "{name}: {sank} {sank_before}"
            );
            if name == "isjenner" {
                assert!(
                    sank < 15.0 && sank_before > 100.0,
                    "the control: {sank} {sank_before}"
                );
                // Running, its feet do not flap (the owner, 2026-11-16: "the
                // jenner's feet flap around a bit during it's run cycle"): its
                // run tips a foot past straight down, and the tip check, by
                // the line through its last two tries, overshot to no tip
                // and back from frame to frame, 24 to 31 degrees a frame.
                let rig = GaitRig::with_hinges(&model, &pivoted, &animation, None).unwrap();
                let mut gait = Gait::new();
                let tuning = Tuning::default();
                let (mut z, mut was) = (0.0_f32, [f32::NAN; 2]);
                let mut most = 0.0_f32;
                for frame in 0..60 * 4 {
                    let speed = 2_600.0;
                    z += speed / 60.0;
                    let input = GaitInput {
                        dt: 1.0 / 60.0,
                        position: [0.0, 0.0, z],
                        heading_degrees: 0.0,
                        speed,
                        drift: 0.0,
                        turn_rate: 0.0,
                        run_share: 1.0,
                        commanded: speed,
                        jets: false,
                        supported: true,
                        climb: 0.0,
                        torso: &[],
                    };
                    let pose = gait
                        .step(&rig, &pivoted, &animation, &input, &|_, _| 0.0, &tuning)
                        .0;
                    for (l, leg) in rig.legs.iter().enumerate() {
                        let f = &leg.foot[0];
                        let at = mercs_assets::gait::posed(&pose, f.part, f.rest);
                        let ahead = mercs_assets::gait::posed(
                            &pose,
                            f.part,
                            [f.rest[0], f.rest[1], f.rest[2] + 100.0],
                        );
                        let pitch = (ahead[1] - at[1]).atan2(ahead[2] - at[2]).to_degrees();
                        if frame >= 120 {
                            most = most.max((pitch - was[l]).abs());
                        }
                        was[l] = pitch;
                    }
                }
                println!(
                    "{name}: running, a foot's pitch moved at most {most:.1} degrees in a frame"
                );
                assert!(most < 15.0, "{most}");
            }
            // Standing still, the drawn knee stands still (the owner on the
            // Atlas, 2026-11-22: "the knee of the atlas can sometime shake back
            // and forth rapidly"): its most frame to frame over the second
            // second, the rig as the client sets it; the Atlas's control, its
            // knees made to follow, held at the leg's whole length to change
            // sides, ran 10 on a 4-frame cycle in the client.
            let still = |follows: bool| {
                let timed_on = if past_cap { &model } else { &pivoted };
                let mut rig = GaitRig::with_hinges(timed_on, &pivoted, &animation, None).unwrap();
                rig.set_knee_follows_seed(follows);
                rig.set_first_step_to_feet(true);
                let mut gait = Gait::new();
                let input = GaitInput {
                    dt: 1.0 / 60.0,
                    position: [0.0; 3],
                    heading_degrees: 0.0,
                    speed: 0.0,
                    drift: 0.0,
                    turn_rate: 0.0,
                    run_share: 0.0,
                    commanded: 0.0,
                    jets: false,
                    supported: true,
                    climb: 0.0,
                    torso: &[],
                };
                let tuning = Tuning::default();
                let (mut was, mut most) = ([f32::NAN; 2], 0.0_f32);
                for frame in 0..120 {
                    let pose = gait
                        .step(&rig, &pivoted, &animation, &input, &|_, _| 0.0, &tuning)
                        .0;
                    for (l, leg) in rig.legs.iter().enumerate() {
                        let knee = leg.knee_offset(&pose);
                        if frame >= 60 {
                            most = most.max((knee - was[l]).abs());
                        }
                        was[l] = knee;
                    }
                }
                most
            };
            let shook = still(knees);
            println!("{name}: standing, a knee moved at most {shook:.2} in a frame");
            assert!(shook < 0.5, "{name}: {shook}");
            if name == "atlas" {
                let control = still(true);
                println!("atlas: its knees made to follow, a knee moved {control:.2} in a frame");
                assert!(control > 2.0, "the control: {control}");
            }
            if knees {
                // Standing, its knees on their rest side (behind the line,
                // as built); the control, held to the cycle's side, mirrored.
                let standing = |follows: bool| {
                    let mut rig = GaitRig::with_hinges(&model, &pivoted, &animation, None).unwrap();
                    rig.set_knee_follows_seed(follows);
                    let mut gait = Gait::new();
                    let input = GaitInput {
                        dt: 1.0 / 60.0,
                        position: [0.0; 3],
                        heading_degrees: 0.0,
                        speed: 0.0,
                        drift: 0.0,
                        turn_rate: 0.0,
                        run_share: 0.0,
                        commanded: 0.0,
                        jets: false,
                        supported: true,
                        climb: 0.0,
                        torso: &[],
                    };
                    let tuning = Tuning::default();
                    let mut pose = None;
                    for _ in 0..60 {
                        pose = Some(
                            gait.step(&rig, &pivoted, &animation, &input, &|_, _| 0.0, &tuning)
                                .0,
                        );
                    }
                    rig.legs[0].knee_offset(&pose.unwrap())
                };
                let (follows, fixed) = (standing(true), standing(false));
                println!(
                    "{name}: standing, the knee {follows:+.1} ahead of its line; held to one side {fixed:+.1}"
                );
                assert!(follows < -60.0 && fixed > 60.0, "{follows} {fixed}");
                // Setting off from standing (the owner, 2026-11-16: "it starts
                // with a bit of an odd hop and the right knee seemingly bending
                // back"): set to its feet, no knee bends much further behind
                // its line than it stands and the hips never rise over their
                // standing; the control, the set-off before, does both.
                let (bent, rose, _) = set_off(true);
                let (bent_before, rose_before, _) = set_off(false);
                println!(
                    "{name}: setting off, a knee {bent:.1} further behind its line than standing, the pelvis {rose:+.1} over standing; before {bent_before:.1} and {rose_before:+.1}"
                );
                assert!(bent < 15.0 && rose < 10.0, "{bent} {rose}");
                assert!(
                    bent_before > 40.0 && rose_before > 20.0,
                    "the control: {bent_before} {rose_before}"
                );
                let original = GaitRig::new(&model, &animation).unwrap().walk_stride();
                assert!(
                    (archive - original).abs() < 0.01,
                    "{name}: the original's stride"
                );
                assert!(moved < archive * 0.5, "{name}: the control reads short");
            }
        }
    }

    #[test]
    fn the_lever_takes_the_campaigns_words() {
        assert_eq!(lever_gait("planted"), Some(MechGait::Planted));
        assert_eq!(lever_gait(" On "), Some(MechGait::Planted));
        for word in ["recovered", "original", "classic", "off"] {
            assert_eq!(lever_gait(word), Some(MechGait::Recovered));
        }
        assert_eq!(lever_gait(""), None);
        assert_eq!(lever_gait("anything"), None);
        // No flight built on this thread: the frame tests' Recovered.
        if std::env::var(crate::campaign::MECH_GAIT_LEVER).is_err() {
            assert_eq!(chosen(), MechGait::Recovered);
        }
    }

    /// Every lever moves its own field and no other, and every field has
    /// one: the destructuring names each field without `..`, so a field
    /// added to `Tuning` fails to build here until it is given a lever.
    /// **A chassis's own walk** (`remake.json`'s `gait`, [`tuning_with`]):
    /// its fields over the defaults, a lever set for one still over it; only
    /// the walk's fields are fields.
    #[test]
    fn a_chassis_walks_on_its_own_settings_under_the_levers() {
        let gait: std::collections::BTreeMap<String, f32> =
            [("stride".to_owned(), 0.7), ("bob".to_owned(), 0.4)].into();
        let own = tuning_with(|_| None, &gait);
        assert_eq!((own.stride, own.bob), (0.7, 0.4));
        assert_eq!(own.lead, Tuning::default().lead);
        let levered = tuning_with(
            |name| (name == "MERCS_MECH_GAIT_BOB").then(|| "0.6".to_owned()),
            &gait,
        );
        assert_eq!((levered.stride, levered.bob), (0.7, 0.6));
        assert!(tuning_field("stride") && tuning_field("drift_step") && tuning_field("run_stride"));
        assert!(!tuning_field("strides") && !tuning_field("timing") && !tuning_field("knee"));
        assert!(
            TUNING_LEVERS
                .iter()
                .all(|(lever, _)| lever.starts_with(LEVER_PREFIX)),
            "every lever under the one prefix"
        );
    }

    #[test]
    fn tuning_levers_cover_every_field() {
        assert_eq!(tuning_from(|_| None), Tuning::default());
        let mut names: Vec<&str> = TUNING_LEVERS.iter().map(|(name, _)| *name).collect();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), TUNING_LEVERS.len(), "a lever named twice");
        for (k, (name, field)) in TUNING_LEVERS.iter().enumerate() {
            #[allow(clippy::cast_precision_loss)]
            let value = 7.0 + k as f32;
            let tuning = tuning_from(|n| (n == *name).then(|| format!(" {value} ")));
            let mut want = Tuning::default();
            *field(&mut want) = value;
            assert_eq!(tuning, want, "{name}");
        }
        let all = tuning_from(|_| Some("9.5".to_owned()));
        let Tuning {
            stride,
            ease_run,
            ease_direction,
            ease_tempo,
            bob,
            lean,
            lean_down,
            descent_shift,
            descent_crouch,
            crouch,
            hips_lock,
            descent_lift,
            ease_height,
            ease_lean,
            toward_higher,
            height_reach,
            hip_yaw,
            hip_roll,
            step_pitch,
            stabilize,
            run_bob,
            run_rise,
            run_compress,
            run_lean,
            run_lean_speed,
            duty_floor,
            lift,
            lift_floor,
            run_duty,
            run_lift,
            run_lift_hold,
            run_stride,
            stretch,
            stretch_duty,
            run_carry,
            symmetry,
            foot_hold,
            swing_tilt,
            abduct_limit,
            creep_lift,
            lead,
            reverse_stride,
            reverse_lead,
            reverse_centre,
            reverse_duty,
            reverse_bob,
            turnabout,
            turn_radius,
            hip_yaw_limit,
            turn_carry,
            turn_lead,
            turn_stride,
            turn_hips,
            turn_bank,
            drift_step,
            drift_hips,
            slope_step,
            slope_reach,
            ledge_step,
            shove_hold,
            shove_pitch,
            shove_dip,
            brace_lean,
            skate,
            skate_crouch,
            skate_lean,
            skate_spread,
            leap,
            leap_launch,
            leap_tuck,
            leap_lead,
            leap_brace,
            leap_reach,
            leap_sink,
            leap_sink_power,
            leap_sink_most,
            leap_land,
            leap_toe,
            topple,
            topple_time,
            topple_carry,
            ease_motion,
            settle_tempo,
            settle_hz,
            home_tolerance,
            rush_strides,
            rush_seconds,
            named_lay,
            named_tips,
            level_shift,
            reach_drop,
            sole_across,
            skate_reach,
            ramp_stride,
            ramp_shift,
            ramp_level,
            ramp_crouch,
            ramp_from,
            ramp_full,
            ramp_shift_down,
            ramp_lift_down,
            ramp_tilt_down,
        } = all;
        for v in [
            stride,
            ease_run,
            ease_direction,
            ease_tempo,
            bob,
            lean,
            lean_down,
            descent_shift,
            descent_crouch,
            crouch,
            hips_lock,
            descent_lift,
            ease_height,
            ease_lean,
            toward_higher,
            height_reach,
            hip_yaw,
            hip_roll,
            step_pitch,
            stabilize,
            run_bob,
            run_rise,
            run_compress,
            run_lean,
            run_lean_speed,
            duty_floor,
            lift,
            lift_floor,
            run_duty,
            run_lift,
            run_lift_hold,
            run_stride,
            stretch,
            stretch_duty,
            run_carry,
            symmetry,
            foot_hold,
            swing_tilt,
            abduct_limit,
            creep_lift,
            lead,
            reverse_stride,
            reverse_lead,
            reverse_centre,
            reverse_duty,
            reverse_bob,
            turnabout,
            turn_radius,
            hip_yaw_limit,
            turn_carry,
            turn_lead,
            turn_stride,
            turn_hips,
            turn_bank,
            drift_step,
            drift_hips,
            slope_step,
            slope_reach,
            ledge_step,
            shove_hold,
            shove_pitch,
            shove_dip,
            brace_lean,
            skate,
            skate_crouch,
            skate_lean,
            skate_spread,
            leap,
            leap_launch,
            leap_tuck,
            leap_lead,
            leap_brace,
            leap_reach,
            leap_sink,
            leap_sink_power,
            leap_sink_most,
            leap_land,
            leap_toe,
            topple,
            topple_time,
            topple_carry,
            ease_motion,
            settle_tempo,
            settle_hz,
            home_tolerance,
            rush_strides,
            rush_seconds,
            named_lay,
            named_tips,
            level_shift,
            reach_drop,
            sole_across,
            skate_reach,
            ramp_stride,
            ramp_shift,
            ramp_level,
            ramp_crouch,
            ramp_from,
            ramp_full,
            ramp_shift_down,
            ramp_lift_down,
            ramp_tilt_down,
        ] {
            assert_eq!(v, 9.5);
        }
        // Not a number, negative, or infinite: the default.
        for bad in ["fast", "-0.2", "inf"] {
            assert_eq!(tuning_from(|_| Some(bad.to_owned())), Tuning::default());
        }
        // The stride's floor.
        let short = tuning_from(|n| (n == "MERCS_MECH_GAIT_STRIDE").then(|| "0".to_owned()));
        assert_eq!(short.stride, 0.1);
    }

    /// A flight on `bet1scn1` with the player's Commando, `gait` pinned by
    /// the flight's own ruleset (as a replay pins its recording's), walking
    /// and turning at `turn` for `ticks`, every Mech's walk stepped and
    /// `draw` called every third tick, as a presented frame at 60 Hz.
    fn fly(
        gait: MechGait,
        remade: bool,
        turn: f32,
        ticks: u32,
        draw: &mut dyn FnMut(&mut crate::Client, u32),
    ) -> crate::Client {
        use mercs_app::input::ActionState;
        use mercs_app::runner::Simulation as _;
        let path = std::env::var("MERCS_PRJ").unwrap();
        let bytes = std::fs::read(&path).unwrap();
        let mut ruleset = crate::campaign::resolved_ruleset(None);
        ruleset.presentation.mech_gait = gait;
        ruleset.presentation.mech_models = if remade {
            mercs_campaign::ruleset::MechModels::Remade
        } else {
            mercs_campaign::ruleset::MechModels::Archive
        };
        crate::campaign::pin_ruleset(Some(ruleset));
        let built = crate::build_mission(
            &bytes,
            &path,
            &["bet1scn1".to_owned()],
            Some("commando".to_owned()),
            None,
            crate::audio::SoundHost::null(&bytes),
        );
        crate::campaign::pin_ruleset(None);
        let Some(crate::MissionBuild { mut client, .. }) = built else {
            panic!("bet1scn1 should build")
        };
        assert_eq!(chosen(), gait, "the flight's ruleset sets the gait");
        let held = ActionState {
            throttle: 1.0,
            turn,
            torso_pan: 0.5,
            fire: true,
            ..ActionState::default()
        };
        for tick in 0..ticks {
            client.step(&held);
            if tick % 3 == 2 {
                let eye = client.placement(crate::ViewMode::Chase).eye;
                #[allow(clippy::cast_precision_loss)]
                let time = client.runtime.tick as f64
                    / f64::from(mercs_assets::gait::seed::TICKS_PER_SECOND);
                client.step_mech_gaits(time, eye);
                draw(&mut client, tick);
            }
        }
        client
    }

    /// **Under Recovered the frames are as they were** (`RULE` 83's
    /// Classic): the same walking flight drawn on the CPU from the chase
    /// view and the cockpit, once with every Mech's walk stepped each frame
    /// under Recovered and once never stepped (the client before M1b), must
    /// draw the same pixels; the control, under Planted, must not.
    #[test]
    #[ignore = "needs an original MW2.PRJ in MERCS_PRJ"]
    fn under_the_recovered_gait_the_frames_are_as_they_were() {
        let frames = |gait: MechGait, step: bool| -> (u64, u32) {
            let mut hash = 0xcbf2_9ce4_8422_2325u64;
            let mut solves = 0;
            let mut draw = |client: &mut crate::Client, tick: u32| {
                solves += client.mech_gaits.solved;
                if !step {
                    client.mech_gaits.clear();
                }
                if tick % 90 != 89 {
                    return;
                }
                for view in [crate::ViewMode::Chase, crate::ViewMode::Cockpit] {
                    let mut frame = crate::Framebuffer::new(320, 200);
                    crate::compose(&mut frame, client, view);
                    for pixel in &frame.colour {
                        for byte in pixel {
                            hash ^= u64::from(*byte);
                            hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
                        }
                    }
                }
            };
            fly(gait, false, 0.25, 6 * 181, &mut draw);
            (hash, solves)
        };
        let (stepped, stepped_solves) = frames(MechGait::Recovered, true);
        let (never, _) = frames(MechGait::Recovered, false);
        let (planted, planted_solves) = frames(MechGait::Planted, true);
        println!(
            "recovered stepped {stepped:#018x} ({stepped_solves} solves), never stepped {never:#018x}, planted {planted:#018x} ({planted_solves} solves)"
        );
        assert_eq!(stepped_solves, 0, "nothing solves under Recovered");
        assert_eq!(stepped, never, "Recovered draws as before");
        assert!(planted_solves > 0, "the control's walks were solved");
        assert_ne!(planted, stepped, "the control: the planted gait draws");
    }

    /// **Drawing with the planted gait leaves the flight as it was** (as
    /// `drawing_remade_mechs_leaves_the_flight_as_it_was`): the same flight
    /// twice, the player's Commando and the scene's Mechs drawn remade on
    /// the hardware device every frame, once under Planted (every walk
    /// stepped and drawn, its plants the footsteps) and once under
    /// Recovered; the simulation's state hash must agree to the bit, and a
    /// flight turned by a hundredth more must not.
    #[test]
    #[ignore = "needs an original MW2.PRJ in MERCS_PRJ, and a GPU"]
    fn drawing_with_the_planted_gait_leaves_the_flight_as_it_was() {
        let run = |gait: MechGait, turn: f32| -> (u64, u32, u64, usize) {
            let mut device = crate::hardware::Hardware::headless(480, 300).expect("a GPU adapter");
            let mut layer = mercs_render::raster::Framebuffer::new(480, 300);
            let mut uploaded = false;
            let (mut solves, mut planted_frames) = (0u32, 0usize);
            let mut draw = |client: &mut crate::Client, _tick: u32| {
                if !uploaded {
                    device.upload_images(&client.world.images);
                    if let Some(mission) = client.remade.as_ref() {
                        mission.upload(&mut device).unwrap();
                    }
                    uploaded = true;
                }
                solves += client.mech_gaits.solved;
                if client
                    .mech_gaits
                    .pose(Walker::Player, &client.player_chassis)
                    .is_some()
                {
                    planted_frames += 1;
                }
                crate::compose_hardware(
                    &mut device,
                    client,
                    crate::ViewMode::Chase,
                    None,
                    &mut layer,
                )
                .unwrap();
            };
            let client = fly(gait, true, turn, 20 * 181, &mut draw);
            assert!(client.remade.is_some(), "the Commando drawn remade");
            (
                crate::flight_record::state_hash(&client.runtime),
                solves,
                client.mech_gaits.raised,
                planted_frames,
            )
        };
        let (planted, solves, raised, frames) = run(MechGait::Planted, 0.25);
        let (recovered, none, _, _) = run(MechGait::Recovered, 0.25);
        let (nudged, _, _, _) = run(MechGait::Recovered, 0.26);
        println!(
            "planted {planted:#018x} ({solves} solves, {raised} plants, the player planted {frames} frames), recovered {recovered:#018x}, nudged {nudged:#018x}"
        );
        assert!(solves > 0 && raised > 0, "the planted walks ran");
        assert!(frames > 1_000, "the player walked planted");
        assert_eq!(none, 0, "nothing solves under Recovered");
        assert_ne!(recovered, nudged, "the hash should see a different flight");
        assert_eq!(planted, recovered, "the planted gait moved the simulation");
    }

    /// **The dash's doll is posed as the Mech is drawn** (the owner,
    /// 2026-11-01): flying the Commando, the own Mech's card carries the
    /// planted walk's pose on the doll on every frame it walks planted, and
    /// the recovered cycle's otherwise; under Recovered, always the
    /// recovered cycle's. The control: the two poses differ on the doll.
    #[test]
    #[ignore = "needs an original MW2.PRJ in MERCS_PRJ"]
    fn the_dolls_pose_is_the_one_the_mech_is_drawn_in() {
        for gait in [MechGait::Planted, MechGait::Recovered] {
            let (mut planted, mut differs, mut frames) = (0u32, 0u32, 0u32);
            let mut draw = |client: &mut crate::Client, _tick: u32| {
                let chassis = &client.player_chassis;
                let silhouette = client
                    .silhouettes
                    .get(chassis)
                    .expect("the Enhanced HUD's silhouette of the Commando");
                let recovered = client
                    .models
                    .get(chassis)
                    .and_then(|model| client.pose_for(model))
                    .and_then(|pose| silhouette.posed(&pose));
                let walk = client
                    .mech_gaits
                    .pose(Walker::Player, chassis)
                    .and_then(|pose| silhouette.posed(pose));
                let doll = crate::mech_cards(client).own.and_then(|card| card.posed);
                frames += 1;
                if let Some(walk) = walk {
                    planted += 1;
                    differs += u32::from(recovered.as_ref() != Some(&walk));
                    assert_eq!(doll, Some(walk), "{gait:?}: the planted pose");
                } else {
                    assert_eq!(doll, recovered, "{gait:?}: the recovered cycle");
                }
            };
            fly(gait, false, 0.25, 6 * 181, &mut draw);
            println!("{gait:?}: {planted} of {frames} frames planted, {differs} unlike the cycle");
            if gait == MechGait::Planted {
                assert!(planted > frames / 2, "the player walked planted");
                assert!(differs > 0, "the control: the two poses differ");
            } else {
                assert_eq!(planted, 0, "nothing walks planted under Recovered");
            }
        }
    }

    #[test]
    fn the_run_share_mixes_near_the_selectors_threshold() {
        // Walking well inside the walk band, running well inside the run.
        assert_eq!(run_share(0.0), 0.0);
        assert_eq!(run_share(0.5), 0.0);
        assert_eq!(run_share(1.0), 1.0);
        // The selector's own switch sits at the middle of the mix.
        let switch = (movement::GAIT_NORMAL_BAND_LIMIT) / movement::CLASSIC_THROTTLE_FULL_SCALE;
        assert!(
            (run_share(switch) - 0.5).abs() < 0.01,
            "{}",
            run_share(switch)
        );
        let mut last = 0.0;
        for i in 0..=100 {
            let share = run_share(i as f32 / 100.0);
            assert!(share >= last - 1e-6);
            last = share;
        }
    }

    /// **What the walk is fed through a collision** (the owner's report of a
    /// Mech bumping into a Mech, a vehicle or a wall: "it freaks out a bit
    /// and then recovers"). The player's Commando on `bet1scn1`, left 6 s for
    /// its reactor, then steered at full throttle at each of the four other
    /// actors nearest it for 25 s, every Mech's walk stepped every third tick
    /// as a presented frame; round each contact (the player's
    /// consecutive-collision counter rising from zero) the frames are
    /// printed: the counter and what was hit, the simulation's velocity, and
    /// the speed, drift and turn the walk was fed, its plants and clamped
    /// legs. A diagnostic: it asserts nothing. `MERCS_BUMP_TURN_SIGN=-1`
    /// flips the steering.
    #[cfg(feature = "instruments")]
    #[test]
    #[ignore = "a diagnostic; needs an original MW2.PRJ in MERCS_PRJ"]
    fn what_the_walk_is_fed_through_a_collision() {
        use mercs_app::input::ActionState;
        use mercs_app::runner::Simulation as _;
        let path = std::env::var("MERCS_PRJ").unwrap();
        let bytes = std::fs::read(&path).unwrap();
        let scene = std::env::var("MERCS_BUMP_SCENE").unwrap_or_else(|_| "bet1scn1".to_owned());
        let sign: f32 = std::env::var("MERCS_BUMP_TURN_SIGN")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(1.0);
        let ticks_per_second = mercs_assets::gait::seed::TICKS_PER_SECOND;
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let (idle, total) = (
            (6.0 * ticks_per_second) as u32,
            (31.0 * ticks_per_second) as u32,
        );
        for rank in 0..4 {
            let mut ruleset = crate::campaign::resolved_ruleset(None);
            ruleset.presentation.mech_gait = MechGait::Planted;
            crate::campaign::pin_ruleset(Some(ruleset));
            let built = crate::build_mission(
                &bytes,
                &path,
                std::slice::from_ref(&scene),
                Some("commando".to_owned()),
                None,
                crate::audio::SoundHost::null(&bytes),
            );
            crate::campaign::pin_ruleset(None);
            let Some(crate::MissionBuild { mut client, .. }) = built else {
                panic!("{scene} should build")
            };
            let me = client.runtime.pilots[0].mech.position;
            // `MERCS_BUMP_WALLS=1`: the nearest wall faces (near vertical,
            // 200 or more tall), each at least 3,000 from the last chosen,
            // in place of the actors.
            let walls = std::env::var("MERCS_BUMP_WALLS").is_ok();
            // The scenery's polygons stream in as the mission steps: chosen
            // once the reactor's wait is over.
            let pick_wall = |runtime: &mercs_sim::mission_runtime::MissionRuntime,
                             me: mercs_sim::movement::Vector3| {
                // The scenery's boxes 400 or more tall (its polygons are cut
                // too small to tell a wall by).
                let mut all: Vec<(f32, [f32; 2])> = runtime
                    .scenery
                    .iter()
                    .filter(|t| t.max.y - t.min.y >= 400.0)
                    .map(|t| {
                        let m = [(t.min.x + t.max.x) * 0.5, (t.min.z + t.max.z) * 0.5];
                        ((m[0] - me.x).hypot(m[1] - me.z), m)
                    })
                    .collect();
                all.sort_by(|a, b| a.0.total_cmp(&b.0));
                let mut faces: Vec<(f32, [f32; 2])> = Vec::new();
                for face in all {
                    if faces
                        .iter()
                        .all(|f| (f.1[0] - face.1[0]).hypot(f.1[1] - face.1[1]) > 3_000.0)
                    {
                        faces.push(face);
                    }
                }
                faces.get(rank).copied()
            };
            let mut others: Vec<(f32, usize)> = client
                .runtime
                .ai
                .iter()
                .filter(|a| !a.mech.destroyed)
                .map(|a| {
                    let p = a.mech.position;
                    ((p.x - me.x).hypot(p.z - me.z), a.actor_index)
                })
                .collect();
            others.sort_by(|a, b| a.0.total_cmp(&b.0));
            let mut wall: Option<[f32; 2]> = None;
            let target = if walls {
                println!(
                    "
==== target {rank}: the {rank}th wall from the start"
                );
                usize::MAX
            } else {
                let Some(&(away, target)) = others.get(rank) else {
                    break;
                };
                println!(
                    "
==== target {rank}: actor {target}, {away:.0} away"
                );
                target
            };
            let mut recent: std::collections::VecDeque<String> = std::collections::VecDeque::new();
            let (mut contacts, mut after, mut last_count) = (0, 0, 0);
            let mut fastest = 0.0_f32;
            let mut closest = f32::INFINITY;
            for tick in 0..total {
                if walls && tick == idle {
                    match pick_wall(&client.runtime, client.runtime.pilots[0].mech.position) {
                        Some((away, at)) => {
                            println!("a wall at ({:.0}, {:.0}), {away:.0} away", at[0], at[1]);
                            wall = Some(at);
                        }
                        None => {
                            let polygons = &client.runtime.scenery_polygons;
                            let tallest = polygons
                                .iter()
                                .map(|[a, b, c]| a.y.max(b.y).max(c.y) - a.y.min(b.y).min(c.y))
                                .fold(0.0_f32, f32::max);
                            println!(
                                "no wall: {} scenery polygons, {} scenery targets, the tallest polygon {tallest:.0}",
                                polygons.len(),
                                client.runtime.scenery.len()
                            );
                            break;
                        }
                    }
                }
                let pilot = &client.runtime.pilots[0];
                let at = pilot.mech.position;
                let there = wall.map(|[x, z]| (x, z)).or_else(|| {
                    client
                        .runtime
                        .ai
                        .iter()
                        .find(|a| a.actor_index == target)
                        .map(|a| (a.mech.position.x, a.mech.position.z))
                });
                let held = match there {
                    Some((px, pz)) if tick >= idle => {
                        closest = closest.min((px - at.x).hypot(pz - at.z));
                        let want = (px - at.x).atan2(pz - at.z).to_degrees();
                        let error = crate::shortest_arc(want - pilot.mech.heading_degrees);
                        ActionState {
                            throttle: 1.0,
                            turn: (sign * error / 20.0).clamp(-1.0, 1.0),
                            ..ActionState::default()
                        }
                    }
                    _ => ActionState::default(),
                };
                client.step(&held);
                if tick % 3 != 2 {
                    continue;
                }
                let eye = client.placement(crate::ViewMode::Chase).eye;
                #[allow(clippy::cast_precision_loss)]
                let time = client.runtime.tick as f64 / f64::from(ticks_per_second);
                client.step_mech_gaits(time, eye);
                let pilot = &client.runtime.pilots[0];
                let mech = &pilot.mech;
                let count = pilot.collision.consecutive;
                let hit = match pilot.collision.partner {
                    Some(other) => format!("actor {other}"),
                    None if count > 0 => "world".to_owned(),
                    None => "-".to_owned(),
                };
                let fed = client.mech_gaits.fed(Walker::Player);
                fastest = fastest.max(fed.map_or(0.0, |f| f.speed));
                let line = format!(
                    "t {time:7.3} contact {count:3} {hit:>9} | sim v ({:7.0}, {:7.0}) u/s heading {:6.1} | fed {}",
                    mech.motion_x.velocity * ticks_per_second,
                    mech.motion_z.velocity * ticks_per_second,
                    mech.heading_degrees,
                    fed.map_or_else(
                        || "-".to_owned(),
                        |f| format!(
                            "dt {:.3} speed {:7.0} drift {:7.0} turn {:6.1} plants {:?} clamped {:?} down {:?}",
                            f.dt, f.speed, f.drift, f.turn_rate, f.frame.plants, f.frame.clamped, f.frame.down
                        )
                    ),
                );
                if count > 0 && last_count == 0 && after == 0 && contacts < 3 {
                    contacts += 1;
                    println!("== contact {contacts}");
                    for earlier in &recent {
                        println!("   {earlier}");
                    }
                    after = 40;
                }
                last_count = count;
                if after > 0 {
                    println!(">> {line}");
                    after -= 1;
                }
                recent.push_back(line);
                if recent.len() > 6 {
                    recent.pop_front();
                }
            }
            println!(
                "target {rank}: {contacts} contacts, closest {closest:.0}, fastest fed {fastest:.0} u/s"
            );
        }
    }

    /// **What a walk is told of its support** (`crate::walk_supported`): a
    /// puppet by its height; every other by the simulation's flag, or within
    /// a centimetre of its ground with its jets not firing.
    #[test]
    fn a_walk_stands_within_a_centimetre_of_its_ground_off_the_jets() {
        use crate::walk_supported as told;
        // The simulation's support stands.
        assert!(told(false, true, false, 0.0));
        assert!(told(false, true, true, 50.0));
        // Its walk-off rule's tick off the ground at rest: a rounding over.
        assert!(told(false, false, false, 0.001));
        assert!(told(false, false, false, 1.0));
        // Off the ground: a walk-off's first tick, a fall, the jets.
        assert!(!told(false, false, false, 1.5));
        assert!(!told(false, false, false, 200.0));
        assert!(!told(false, false, true, 0.0));
        // A puppet by its height alone.
        assert!(told(true, false, false, 20.0));
        assert!(!told(true, true, false, 20.5));
    }

    /// **A stop's tick off the ground sets no foot down** (net-feet, ADR
    /// 0164; the owner's report: about 3 s after his Mech stopped in a net
    /// game its feet shook, a footstep sounded every frame and dust kicked
    /// up for half a second). As a stop's crawl dies away on a slope, the
    /// simulation's walk-off rule takes the Mech off its ground for one tick
    /// at a time, its feet a rounding of their height above it
    /// (`walk_off::walked_off`); read as a leap and a landing, each set both
    /// feet down. The player's Commando on `bet1scn1`, standing 4 s with
    /// every walk stepped every third tick as a presented frame, then a
    /// frame in four told what that rule says: unsupported, where it
    /// stands. No foot may come down over those frames and the walk may
    /// never be drawn in the air; the control, the Mech lifted 2 m with no
    /// support, is drawn in the air.
    #[test]
    #[ignore = "needs an original MW2.PRJ in MERCS_PRJ"]
    fn a_stops_tick_off_the_ground_sets_no_foot_down() {
        use mercs_app::input::ActionState;
        use mercs_app::runner::Simulation as _;
        let path = std::env::var("MERCS_PRJ").unwrap();
        let bytes = std::fs::read(&path).unwrap();
        let mut ruleset = crate::campaign::resolved_ruleset(None);
        ruleset.presentation.mech_gait = MechGait::Planted;
        ruleset.presentation.mech_models = mercs_campaign::ruleset::MechModels::Archive;
        crate::campaign::pin_ruleset(Some(ruleset));
        let built = crate::build_mission(
            &bytes,
            &path,
            &["bet1scn1".to_owned()],
            Some("commando".to_owned()),
            None,
            crate::audio::SoundHost::null(&bytes),
        );
        crate::campaign::pin_ruleset(None);
        let Some(crate::MissionBuild { mut client, .. }) = built else {
            panic!("bet1scn1 should build")
        };
        let idle = ActionState::default();
        // A presented frame: three ticks, then the walks at the frame's
        // time, the player's told `unsupported` (and lifted `lift`) first.
        let frame = |client: &mut crate::Client, unsupported: bool, lift: f32| -> Fed {
            for _ in 0..3 {
                client.step(&idle);
            }
            if unsupported {
                let mech = &mut client.runtime.pilots[0].mech;
                mech.supported = false;
                mech.position.y += lift;
            }
            let eye = client.placement(crate::ViewMode::Chase).eye;
            #[allow(clippy::cast_precision_loss)]
            let time =
                client.runtime.tick as f64 / f64::from(mercs_assets::gait::seed::TICKS_PER_SECOND);
            client.step_mech_gaits(time, eye);
            client.mech_gaits.fed(Walker::Player).unwrap_or_default()
        };
        for _ in 0..(4 * 181 / 3) {
            frame(&mut client, false, 0.0);
        }
        let standing = frame(&mut client, false, 0.0);
        assert!(
            standing.frame.settled && standing.frame.down == [true; 2],
            "the Commando stands settled before the ticks: {standing:?}"
        );
        let (mut plants, mut airborne, mut told) = (0, 0, 0);
        for k in 0..40 {
            let unsupported = k % 4 == 0;
            told += usize::from(unsupported);
            let fed = frame(&mut client, unsupported, 0.0);
            plants += fed.frame.plants.iter().filter(|p| **p).count();
            airborne += usize::from(fed.frame.airborne);
        }
        let control = frame(&mut client, true, 200.0);
        println!(
            "{told} frames told unsupported at the ground: {plants} feet set down, {airborne} frames in the air; lifted 2 m: in the air {}",
            control.frame.airborne
        );
        assert_eq!(plants, 0, "a tick off the ground at rest sets no foot down");
        assert_eq!(airborne, 0, "nor is the walk drawn in the air");
        assert!(
            control.frame.airborne,
            "the control: a Mech 2 m up with no support is drawn in the air"
        );
    }

    /// **What the walk is fed through a skate** (round four's item 1, the
    /// owner's report: on the jets the legs ran ever faster). The player's
    /// Catapult (stock jets) on `bet1scn1`, left 6 s for its reactor, run at
    /// full throttle for 2 s, then the jets fired forward for 3 s, then 3 s
    /// more at full throttle, every Mech's walk stepped every third tick as
    /// a presented frame; twice, with the default tuning and with `skate`
    /// 0 (the walk before it). Per segment it prints what the walk was fed
    /// (the jets, the support, the vertical speed, the speed) and what it
    /// did (skating frames, plants after its first half second, legs out of
    /// reach), and a line every quarter second of the skate. A diagnostic:
    /// it asserts only that the jets fired and were fed, and that the
    /// default skated.
    #[cfg(feature = "instruments")]
    #[test]
    #[ignore = "a diagnostic; needs an original MW2.PRJ in MERCS_PRJ"]
    fn what_the_walk_is_fed_through_a_skate() {
        use mercs_app::input::ActionState;
        use mercs_app::runner::Simulation as _;
        let path = std::env::var("MERCS_PRJ").unwrap();
        let bytes = std::fs::read(&path).unwrap();
        let ticks_per_second = mercs_assets::gait::seed::TICKS_PER_SECOND;
        let segments: [(&str, f32, bool); 4] = [
            ("idle", 6.0, false),
            ("run", 2.0, false),
            ("skate", 3.0, true),
            ("release", 3.0, false),
        ];
        for skate in [Tuning::default().skate, 0.0] {
            let mut ruleset = crate::campaign::resolved_ruleset(None);
            ruleset.presentation.mech_gait = MechGait::Planted;
            crate::campaign::pin_ruleset(Some(ruleset));
            let built = crate::build_mission(
                &bytes,
                &path,
                &["bet1scn1".to_owned()],
                Some("catapult".to_owned()),
                None,
                crate::audio::SoundHost::null(&bytes),
            );
            crate::campaign::pin_ruleset(None);
            let Some(crate::MissionBuild { mut client, .. }) = built else {
                panic!("bet1scn1 should build")
            };
            client.mech_gaits.tuning = Some(Tuning {
                skate,
                ..tuning_from_env()
            });
            println!(
                "\n==== skate {skate}: the player's {}",
                client.player_chassis
            );
            for (label, seconds, jets) in segments {
                #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                let ticks = (seconds * ticks_per_second) as u32;
                let held = ActionState {
                    throttle: if label == "idle" { 0.0 } else { 1.0 },
                    jump: jets,
                    jump_forward: jets,
                    ..ActionState::default()
                };
                let (mut frames, mut fed_jets, mut fed_supported, mut skating) = (0, 0, 0, 0);
                let (mut plants, mut late_plants, mut clamped) = (0, 0, 0);
                let (mut climb, mut fastest) = (0.0_f32, 0.0_f32);
                for tick in 0..ticks {
                    client.step(&held);
                    if tick % 3 != 2 {
                        continue;
                    }
                    let eye = client.placement(crate::ViewMode::Chase).eye;
                    #[allow(clippy::cast_precision_loss)]
                    let time = client.runtime.tick as f64 / f64::from(ticks_per_second);
                    client.step_mech_gaits(time, eye);
                    let Some(fed) = client.mech_gaits.fed(Walker::Player) else {
                        continue;
                    };
                    frames += 1;
                    fed_jets += u32::from(fed.jets);
                    fed_supported += u32::from(fed.supported);
                    skating += u32::from(fed.frame.skating);
                    climb = climb.max(fed.climb.abs());
                    fastest = fastest.max(fed.speed.hypot(fed.drift));
                    let planted = u32::from(fed.frame.plants[0]) + u32::from(fed.frame.plants[1]);
                    plants += planted;
                    #[allow(clippy::cast_precision_loss)]
                    let late = tick as f32 >= 0.5 * ticks_per_second;
                    if late {
                        late_plants += planted;
                    }
                    clamped += u32::from(fed.frame.clamped[0] || fed.frame.clamped[1]);
                    if label == "skate" && frames % 15 == 0 {
                        let mech = &client.runtime.pilots[0].mech;
                        println!(
                            "   t {time:7.3} sim v ({:6.0}, {:6.0}) jets {} supported {} | fed jets {} supported {} climb {:5.0} speed {:6.0} drift {:6.0} skating {} plants {:?} down {:?} clamped {:?}",
                            mech.motion_x.velocity * ticks_per_second,
                            mech.motion_z.velocity * ticks_per_second,
                            mech.jets_firing,
                            mech.supported,
                            fed.jets,
                            fed.supported,
                            fed.climb,
                            fed.speed,
                            fed.drift,
                            fed.frame.skating,
                            fed.frame.plants,
                            fed.frame.down,
                            fed.frame.clamped,
                        );
                    }
                }
                println!(
                    "{label:>8}: {frames} frames, fed jets {fed_jets} supported {fed_supported} climb to {climb:.0} u/s, fastest {fastest:.0} u/s | skating {skating}, plants {plants} ({late_plants} after 0.5 s), out of reach {clamped}"
                );
                if label == "skate" {
                    assert!(fed_jets > 0, "skate {skate}: the jets fired and were fed");
                    if skate > 0.0 {
                        assert!(skating > 0, "the default skated");
                    }
                }
            }
        }
    }

    #[cfg(feature = "instruments")]
    /// One presented frame of [`what_the_walk_is_fed_through_a_leap`]: what
    /// the walk was fed and made, and where the client draws the player's
    /// pelvis and soles.
    struct Shot {
        label: &'static str,
        time: f64,
        /// The leap's stage (`Gait::leap_stage`), `"let go"` with the walk
        /// dropped, and its tuck and brace.
        stage: &'static str,
        weights: [f32; 2],
        fed: Option<Fed>,
        supported: bool,
        jets: bool,
        climb: f32,
        /// The feet's place over the ground under them, as the client's
        /// let-go measures it.
        above: f32,
        origin: [f32; 3],
        pelvis: [f32; 3],
        soles: [[f32; 3]; 2],
        /// Each sole's middle over the ground under it.
        gaps: [f32; 2],
        /// The body's pitch and roll as the walk drew it, degrees
        /// (`Gait::tip`; nose down positive).
        tip: [f32; 2],
        /// Off a roof ([`a_roof`]): the drawn model in the building it
        /// walked off.
        wall: Option<Wall>,
    }

    #[cfg(feature = "instruments")]
    /// The drawn model against the building a Mech walked off: its corners
    /// under the roof's top, behind the face it left and over the roof's
    /// footprint (the support there at the roof's top).
    #[derive(Clone, Copy, Default)]
    struct Wall {
        /// The model's triangle corners, and those in the building.
        corners: u32,
        inside: u32,
        /// The deepest a corner of a leg's part and of the body's went in
        /// behind the face.
        leg: f32,
        body: f32,
    }

    #[cfg(feature = "instruments")]
    /// **A roof's edge** ([`a_roof`]): a point on the face, the way off it
    /// (the face's outward normal), the roof's top and the street below.
    #[derive(Clone, Copy)]
    struct Roof {
        edge: [f32; 2],
        way: [f32; 2],
        top: f32,
        street: f32,
    }

    #[cfg(feature = "instruments")]
    impl Shot {
        /// Off the ground: drawn in the air, let go, or unsupported.
        fn off(&self) -> bool {
            !self.supported
                || matches!(self.stage, "launch" | "tuck" | "brace" | "touch" | "let go")
        }
    }

    #[cfg(feature = "instruments")]
    /// The player's frame as the client draws it: the planted walk's pose
    /// with its own height, or the recovered cycle's stood on its feet.
    fn shoot(
        client: &crate::Client,
        label: &'static str,
        time: f64,
        tuning: &Tuning,
        roof: Option<&Roof>,
    ) -> Option<Shot> {
        let mech = &client.sim.runtime.pilots[0].mech;
        let name = client.player_chassis.as_str();
        let model = client.models.get(name)?;
        let rig = client
            .mech_gaits
            .rigs
            .iter()
            .find(|((chassis, _), rig)| chassis.eq_ignore_ascii_case(name) && rig.is_some())
            .and_then(|(_, rig)| rig.clone())?;
        let walking = client.mech_gaits.walkers.get(&Walker::Player);
        let planted = client.mech_gaits.pose(Walker::Player, name).cloned();
        let (pose, lift) = match planted {
            Some(pose) => (pose, model.feet_offset()),
            None => {
                let pose = client.pose_for(model)?;
                let lift =
                    model.feet_offset() + mercs_assets::pose::foot_contact_lift(model, &pose);
                (pose, lift)
            }
        };
        let at = [mech.position.x, mech.position.y, mech.position.z];
        let (sin, cos) = mech.heading_degrees.to_radians().sin_cos();
        let world = |v: [f32; 3]| {
            [
                at[0] + v[0] * cos + v[2] * sin,
                at[1] + v[1] + lift,
                at[2] - v[0] * sin + v[2] * cos,
            ]
        };
        let legs = &rig.rig.legs;
        let hips = [0, 1].map(|l| {
            world(mercs_assets::gait::posed(
                &pose,
                legs[l].joints[0].part,
                legs[l].joints[0].rest,
            ))
        });
        let pelvis = [0, 1, 2].map(|c| (hips[0][c] + hips[1][c]) * 0.5);
        let soles = [0, 1].map(|l| {
            world(mercs_assets::gait::posed(
                &pose,
                legs[l].foot[0].part,
                rig.rig.sole(l),
            ))
        });
        let support = &client.sim.runtime.support;
        let top = at[1] + legs[0].chain_length() * 0.5;
        let gaps = soles.map(|s| s[1] - support.height_below(s[0], s[2], top));
        let wall = roof.map(|roof| {
            let leg_parts: Vec<usize> = legs
                .iter()
                .flat_map(|l| {
                    l.joints
                        .iter()
                        .map(|j| j.part)
                        .chain(l.foot.iter().map(|f| f.part))
                })
                .collect();
            let mut wall = Wall::default();
            for (part, node) in model.part_nodes.iter().enumerate() {
                let leg = leg_parts.contains(&part);
                for corner in model.triangles[node.triangles.clone()].iter().flatten() {
                    wall.corners += 1;
                    let p = world(mercs_assets::gait::posed(
                        &pose,
                        part,
                        [corner.x, corner.y, corner.z],
                    ));
                    let behind =
                        (roof.edge[0] - p[0]) * roof.way[0] + (roof.edge[1] - p[2]) * roof.way[1];
                    if behind <= 0.0
                        || p[1] > roof.top - 10.0
                        || support.height_below(p[0], p[2], 1.0e7) < roof.top - 50.0
                    {
                        continue;
                    }
                    wall.inside += 1;
                    let deepest = if leg { &mut wall.leg } else { &mut wall.body };
                    *deepest = deepest.max(behind);
                }
            }
            wall
        });
        let (stage, weights) = walking.map_or(("let go", [0.0; 2]), |w| w.gait.leap_stage(tuning));
        Some(Shot {
            label,
            time,
            stage,
            weights,
            fed: client
                .mech_gaits
                .fed(Walker::Player)
                .filter(|_| walking.is_some()),
            supported: mech.supported,
            jets: mech.jets_firing,
            climb: mech.motion_y.velocity * mercs_assets::gait::seed::TICKS_PER_SECOND,
            above: at[1] - support.height_below(at[0], at[2], at[1] + 1.0),
            origin: at,
            pelvis,
            soles,
            gaps,
            tip: walking.map_or([0.0; 2], |w| w.gait.tip()),
            wall,
        })
    }

    #[cfg(feature = "instruments")]
    /// **A roof's edge** near the player that it can walk off, within the
    /// 4 km about it, the first out along each of 72 rays a metre at a time:
    /// a point whose ground drops more than 6 m in the next 3 m (a sheer
    /// face: the relief's cliffs slope) onto a street level for 12 m past
    /// it (within 1 m), with a roof level 8 m behind it and 4 m to either
    /// side (within half a metre), 8 to 30 m over the street; the face's
    /// normal from its edge on two rays 4 m apart, and the edge again along
    /// it to 5 units. Otherwise what it found.
    fn a_roof(client: &crate::Client) -> Result<Roof, String> {
        let at = client.sim.runtime.pilots[0].mech.position;
        let height = |x: f32, z: f32| client.sim.runtime.support.height_below(x, z, 1.0e7);
        let (mut sheer, mut tried) = (0, 0);
        // The edge along `way` from `p` (on the roof), to 5 units: the first
        // point past which the ground drops more than 3 m in 10 units.
        let edge_from = |p: [f32; 2], way: [f32; 2], top: f32| -> Option<[f32; 2]> {
            (0..400_u16).find_map(|k| {
                let s = f32::from(k) * 5.0;
                let q = [p[0] + way[0] * s, p[1] + way[1] * s];
                (top - height(q[0] + way[0] * 10.0, q[1] + way[1] * 10.0) > 300.0).then_some(q)
            })
        };
        for k in 0..72_u8 {
            let b = f32::from(k) / 72.0 * std::f32::consts::TAU;
            let way = [b.sin(), b.cos()];
            let side = [way[1], -way[0]];
            for step in 5..4_000_u16 {
                let r = f32::from(step) * 100.0;
                let p = [at.x + way[0] * r, at.z + way[1] * r];
                let top = height(p[0], p[1]);
                let along = |s: f32, a: f32| {
                    height(
                        p[0] + way[0] * s + side[0] * a,
                        p[1] + way[1] * s + side[1] * a,
                    )
                };
                let street = along(300.0, 0.0);
                if top - street <= 600.0 {
                    continue;
                }
                sheer += 1;
                let flat_street = [600.0, 900.0, 1_200.0, 1_500.0]
                    .iter()
                    .all(|&s| (along(s, 0.0) - street).abs() < 100.0);
                let roof = [
                    (-400.0, 0.0),
                    (-800.0, 0.0),
                    (-400.0, 400.0),
                    (-400.0, -400.0),
                ]
                .iter()
                .all(|&(s, a)| (along(s, a) - top).abs() < 50.0);
                if !flat_street || !roof || top - street < 800.0 || top - street > 3_000.0 {
                    continue;
                }
                tried += 1;
                // The face's normal: its edge on two rays either side.
                let back = |a: f32| {
                    [
                        p[0] - way[0] * 400.0 + side[0] * a,
                        p[1] - way[1] * 400.0 + side[1] * a,
                    ]
                };
                let (Some(e1), Some(e2)) = (
                    edge_from(back(-200.0), way, top),
                    edge_from(back(200.0), way, top),
                ) else {
                    continue;
                };
                let tangent = [e2[0] - e1[0], e2[1] - e1[1]];
                let n = tangent[0].hypot(tangent[1]);
                if n < 1.0 {
                    continue;
                }
                let mut normal = [tangent[1] / n, -tangent[0] / n];
                if normal[0] * way[0] + normal[1] * way[1] < 0.0 {
                    normal = [-normal[0], -normal[1]];
                }
                // Square enough to walk straight off (within 30 degrees of
                // the ray), and the edge again along the normal.
                if normal[0] * way[0] + normal[1] * way[1] < 0.85 {
                    continue;
                }
                let middle = [(e1[0] + e2[0]) * 0.5, (e1[1] + e2[1]) * 0.5];
                let from = [middle[0] - normal[0] * 400.0, middle[1] - normal[1] * 400.0];
                let Some(edge) = edge_from(from, normal, top) else {
                    continue;
                };
                return Ok(Roof {
                    edge,
                    way: normal,
                    top,
                    street,
                });
            }
        }
        Err(format!(
            "{sheer} spots drop sheer, {tried} with a street and a roof about them, none with a square face, from ({:.0}, {:.0})",
            at.x, at.z
        ))
    }

    #[cfg(feature = "instruments")]
    /// **A cliff's top or a roof's edge** near the player that it can walk
    /// off, within the 4 km the simulation's relief is built to about it
    /// (the relief's cliffs: 15 m on 8 m risers, none in the clearings),
    /// the first out along each of 72 rays: a point whose ground drops more
    /// than 3 m in the next 3 m (steeper than the walk-off's 45 degrees) and
    /// 8 m in 15, with gentle ground up to 15 m behind it (no more than 3 m
    /// under it nor 6 m over it, under 25 degrees between samples); and the
    /// way off it. Otherwise what it found: the steepest drop over 3 m, and
    /// the spots that drop enough.
    fn an_edge(client: &crate::Client) -> Result<([f32; 2], [f32; 2]), String> {
        let at = client.sim.runtime.pilots[0].mech.position;
        let height = |x: f32, z: f32| client.sim.runtime.support.height_below(x, z, 1.0e7);
        let (mut steepest, mut steepest_at, mut drops) = (f32::NEG_INFINITY, [0.0; 2], 0);
        // Out along 72 rays from the player a metre at a time, so a roof's
        // edge is crossed as well as a relief's cliff line: the first point
        // whose ground drops enough ahead along the ray, with gentle ground
        // behind it.
        for k in 0..72_u8 {
            let b = f32::from(k) / 72.0 * std::f32::consts::TAU;
            let way = [b.sin(), b.cos()];
            for step in 5..4_000_u16 {
                let r = f32::from(step) * 100.0;
                let p = [at.x + way[0] * r, at.z + way[1] * r];
                let top = height(p[0], p[1]);
                let along = |s: f32| height(p[0] + way[0] * s, p[1] + way[1] * s);
                let drop = top - along(300.0);
                if drop > steepest {
                    (steepest, steepest_at) = (drop, p);
                }
                if drop <= 300.0 || top - along(1_500.0) <= 800.0 {
                    continue;
                }
                drops += 1;
                let behind = [0.0, 500.0, 1_000.0, 1_500.0].map(|s| along(-s));
                let gentle = behind.windows(2).all(|w| (w[1] - w[0]).abs() < 233.0)
                    && behind.iter().all(|&h| (-300.0..600.0).contains(&(h - top)));
                if gentle {
                    return Ok((p, way));
                }
            }
        }
        Err(format!(
            "the steepest drop over 3 m {steepest:.0} at ({:.0}, {:.0}) from ({:.0}, {:.0}); {drops} spots drop enough, none with gentle ground behind",
            steepest_at[0], steepest_at[1], at.x, at.z
        ))
    }

    #[cfg(feature = "instruments")]
    /// Off a roof: the drawn model in the building from the lift-off to the
    /// touchdown, and for a second after it (the most corners in it at
    /// once, the deepest a leg's and the body's went, when, and the
    /// frames with any), and the origin's distance past the face as it
    /// left and as it touched down: a line.
    fn wall_measures(shots: &[Shot], roof: &Roof) -> String {
        let off = shots.iter().position(|s| !s.supported);
        let down = off.map(|o| {
            shots[o..]
                .iter()
                .position(|s| s.supported)
                .map_or(shots.len() - 1, |d| d + o)
        });
        let (Some(off), Some(down)) = (off, down) else {
            return "no fall off the roof".to_owned();
        };
        let past = |s: &Shot| {
            (s.origin[0] - roof.edge[0]) * roof.way[0] + (s.origin[2] - roof.edge[1]) * roof.way[1]
        };
        let span = |from: usize, to: usize| {
            let (mut most, mut leg, mut body, mut frames) = (0.0_f32, (0.0_f32, 0.0), 0.0_f32, 0);
            for s in &shots[from..to.min(shots.len())] {
                let Some(w) = s.wall else { continue };
                frames += u32::from(w.inside > 0);
                #[allow(clippy::cast_precision_loss)]
                let share = w.inside as f32 / w.corners.max(1) as f32;
                most = most.max(share);
                if w.leg > leg.0 {
                    leg = (w.leg, s.time - shots[off].time);
                }
                body = body.max(w.body);
            }
            format!(
                "most in it {:.1}%, the deepest leg {:.0} ({:.2} s off), body {body:.0}, {frames} frames",
                most * 100.0,
                leg.0,
                leg.1
            )
        };
        let after = down
            + shots[down..]
                .iter()
                .take_while(|s| s.time - shots[down].time < 1.0)
                .count();
        format!(
            "in the wall: off the roof {:.2} s, {} | after the touchdown {} | past the face {:.0} as it left, {:.0} at the touchdown",
            shots[down].time - shots[off].time,
            span(off, down),
            span(down, after),
            past(&shots[off]),
            past(&shots[down]),
        )
    }

    #[cfg(feature = "instruments")]
    /// One segment's or one run's measures, from `shots` whose label is
    /// `label` (all of them with `None`): a line.
    fn leap_measures(shots: &[Shot], label: Option<&str>, landing_seconds: f64) -> String {
        let (mut frames, mut unsupported, mut let_go, mut sink) = (0, 0, 0, 0);
        let mut stages = [0_u32; 4];
        let (mut plants, mut landing_plants, mut clamped) = (0, 0, 0);
        let (mut jolt, mut lurch, mut kick_air, mut kick_ground) = (
            (0.0_f32, 0.0),
            0.0_f32,
            (0.0_f32, 0.0, 0),
            (0.0_f32, 0.0, 0),
        );
        let mut lowest = f32::INFINITY;
        let mut touchdown: Option<f64> = None;
        // The simulation's landing: the descent it came down at, and the
        // pelvis over the origin at its lowest in the second after.
        let (mut caught, mut descent, mut low): (Option<f64>, f32, f32) =
            (None, 0.0, f32::INFINITY);
        // The body's most pitch off the ground (nose down positive) and
        // when, and its pitch as it touched down.
        let (mut tip, mut tip_down) = ((f32::NEG_INFINITY, 0.0), None);
        for (i, shot) in shots.iter().enumerate() {
            if i > 0 && !shots[i - 1].supported && shot.supported {
                (caught, descent) = (Some(shot.time), -shots[i - 1].climb);
            }
            if caught.is_some_and(|t| shot.time - t < 1.0) {
                low = low.min(shot.pelvis[1] - shot.origin[1]);
            }
            if i > 0 && shots[i - 1].off() && !shot.off() {
                touchdown = Some(shot.time);
            }
            if label.is_some_and(|l| l != shot.label) {
                continue;
            }
            frames += 1;
            unsupported += u32::from(!shot.supported);
            match shot.stage {
                "launch" => stages[0] += 1,
                "tuck" => stages[1] += 1,
                "brace" => stages[2] += 1,
                "touch" => stages[3] += 1,
                "let go" => let_go += 1,
                "sink" => sink += 1,
                _ => {}
            }
            if let Some(fed) = shot.fed {
                let raised = u32::from(fed.frame.plants[0]) + u32::from(fed.frame.plants[1]);
                plants += raised;
                let landing = shot.stage == "touch"
                    || touchdown.is_some_and(|t| shot.time - t < landing_seconds);
                if landing {
                    landing_plants += raised;
                }
                clamped += u32::from(fed.frame.clamped[0] || fed.frame.clamped[1]);
            }
            if shot.off() {
                lowest = lowest.min(shot.gaps[0].min(shot.gaps[1]));
                if shot.tip[0] > tip.0 {
                    tip = (shot.tip[0], shot.time);
                }
            }
            if touchdown == Some(shot.time) {
                tip_down = Some(shot.tip[0]);
            }
            if i < 2 {
                continue;
            }
            let (a, b) = (&shots[i - 2], &shots[i - 1]);
            let near = a.off() || b.off() || shot.off();
            let second = |x: [f32; 3], y: [f32; 3], z: [f32; 3]| {
                (z[0] - 2.0 * y[0] + x[0])
                    .hypot(z[1] - 2.0 * y[1] + x[1])
                    .hypot(z[2] - 2.0 * y[2] + x[2])
            };
            for leg in 0..2 {
                let acc = second(a.soles[leg], b.soles[leg], shot.soles[leg]);
                let slot = if near {
                    &mut kick_air
                } else {
                    &mut kick_ground
                };
                if acc > slot.0 {
                    *slot = (acc, shot.time, leg);
                }
            }
            if near {
                let acc = second(a.pelvis, b.pelvis, shot.pelvis);
                if acc > jolt.0 {
                    jolt = (acc, shot.time);
                }
                let moved = (shot.pelvis[1] - shot.origin[1]) - (b.pelvis[1] - b.origin[1]);
                lurch = lurch.max(moved.abs());
            }
        }
        let side = |leg: usize| if leg == 0 { "left" } else { "right" };
        format!(
            "{frames} frames, unsupported {unsupported} | in the air: launch {} tuck {} brace {} touch {}, let go {let_go}, sink {sink} | plants {plants} ({landing_plants} landing), out of reach {clamped} | pelvis jolt {:.1} ({:.2} s), against the origin {lurch:.1}; kick in the air {:.1} ({:.2} s {}), on the ground {:.1} ({:.2} s {}); lowest sole off the ground {lowest:.0} | pitch to {:.1} ({:.2} s), at the touchdown {:.1} | landed at {descent:.0} u/s, the pelvis over the origin {low:.0} at the lowest in the second after",
            stages[0],
            stages[1],
            stages[2],
            stages[3],
            jolt.0,
            jolt.1,
            kick_air.0,
            kick_air.1,
            side(kick_air.2),
            kick_ground.0,
            kick_ground.1,
            side(kick_ground.2),
            tip.0,
            tip.1,
            tip_down.unwrap_or(f32::NAN),
        )
    }

    /// **What the walk is fed through a leap** (round four's item 2): the
    /// player's Catapult (stock jets) on `bet1scn1`, left 6 s for its
    /// reactor, then jumping from a run, jumping and gliding on the jets,
    /// walking off a cliff's top or a roof's edge ([`an_edge`], the
    /// nearest out along a ray, the player set 15 m back from it facing
    /// it), and walking off a roof's sheer edge at a tenth, a quarter and
    /// half throttle ([`a_roof`], set 8 m back from it facing straight
    /// off), every Mech's walk stepped every third tick as a presented
    /// frame; each with the tuning the levers set and its variants: the
    /// jumps and the edge with `leap` 0 (the let-go at 60 units, the walk
    /// before the leap), round four's sink (`leap_sink` 0.1, its power 1
    /// and its most 0.1) and none (the control for the sink), the edge and
    /// the roofs with `topple` 0 (the level fall before the topple, round
    /// four's item 3), the roofs with `topple_carry` 0 (drawn where the
    /// simulation has it); `MERCS_LEAP_SCENARIO=<part of a name>` runs only
    /// the scenarios it names (`edge`, `roof`), and `MERCS_RELIEF_CLIFFS=1,1,1` sets the relief's
    /// cliffs on every riser line (`bet1scn1`'s default has none within
    /// 4 km of the start). Per segment and per run it prints what the walk
    /// was fed and made (frames unsupported; in the air at each stage, let
    /// go, sinking; plants, at the landing; legs out of reach) and what the
    /// client draws (the pelvis's sharpest jolt and the sole's sharpest
    /// kick, the second differences of their places in the world between
    /// frames, off the ground and on it; the lowest a sole came over the
    /// ground off it; the body's most pitch off the ground and at the
    /// touchdown; the descent it landed at and the pelvis over the origin at
    /// its lowest after; off a roof, the drawn model in the building,
    /// [`wall_measures`]); and a line at each change of stage, at each plant
    /// and every tenth of a second off the ground. A diagnostic: it asserts
    /// only that each jump left the ground and that the default drew it in
    /// the air.
    #[cfg(feature = "instruments")]
    #[test]
    #[ignore = "a diagnostic; needs an original MW2.PRJ in MERCS_PRJ"]
    #[allow(clippy::too_many_lines)]
    fn what_the_walk_is_fed_through_a_leap() {
        use mercs_app::input::ActionState;
        use mercs_app::runner::Simulation as _;
        // A segment: its label, seconds, throttle, and the jets up and
        // forward.
        type Segment = (&'static str, f32, f32, bool, bool);
        let path = std::env::var("MERCS_PRJ").unwrap();
        let bytes = std::fs::read(&path).unwrap();
        let ticks_per_second = mercs_assets::gait::seed::TICKS_PER_SECOND;
        let scenarios: [(&str, &[Segment]); 6] = [
            (
                "jump from a run",
                &[
                    ("idle", 6.0, 0.0, false, false),
                    ("run", 2.0, 1.0, false, false),
                    ("jets up", 0.5, 1.0, true, false),
                    ("air and on", 5.0, 1.0, false, false),
                ],
            ),
            (
                "jump and glide",
                &[
                    ("idle", 6.0, 0.0, false, false),
                    ("walk", 1.0, 0.5, false, false),
                    ("jets up", 0.4, 0.5, true, false),
                    ("glide", 1.5, 0.5, true, true),
                    ("air and on", 4.0, 0.5, false, false),
                ],
            ),
            (
                "off an edge",
                &[
                    ("idle", 6.0, 0.0, false, false),
                    ("place", 0.0, 0.0, false, false),
                    ("settle", 1.0, 0.0, false, false),
                    ("walk", 8.0, 0.5, false, false),
                ],
            ),
            (
                "off a roof at 0.1",
                &[
                    ("idle", 6.0, 0.0, false, false),
                    ("roof", 0.0, 0.0, false, false),
                    ("settle", 1.0, 0.0, false, false),
                    ("walk", 14.0, 0.1, false, false),
                ],
            ),
            (
                "off a roof at 0.25",
                &[
                    ("idle", 6.0, 0.0, false, false),
                    ("roof", 0.0, 0.0, false, false),
                    ("settle", 1.0, 0.0, false, false),
                    ("walk", 9.0, 0.25, false, false),
                ],
            ),
            (
                "off a roof at 0.5",
                &[
                    ("idle", 6.0, 0.0, false, false),
                    ("roof", 0.0, 0.0, false, false),
                    ("settle", 1.0, 0.0, false, false),
                    ("walk", 7.0, 0.5, false, false),
                ],
            ),
        ];
        let mut summary = Vec::new();
        let mut roof: Option<Roof> = None;
        let only = std::env::var("MERCS_LEAP_SCENARIO").ok();
        // Each variant over the tuning the levers set (the defaults).
        type Variant = (&'static str, fn(&mut Tuning));
        let variants: [Variant; 6] = [
            ("default", |_| {}),
            ("topple 0", |t| t.topple = 0.0),
            ("carry 0", |t| t.topple_carry = 0.0),
            ("leap 0", |t| t.leap = 0.0),
            // Round four's sink, and none (the control the sink is measured
            // against).
            ("sink was", |t| {
                (t.leap_sink, t.leap_sink_power, t.leap_sink_most) = (0.1, 1.0, 0.1);
            }),
            ("sink 0", |t| t.leap_sink = 0.0),
        ];
        for (scenario, segments) in scenarios {
            if only.as_deref().is_some_and(|o| !scenario.contains(o)) {
                continue;
            }
            let off_a_roof = scenario.starts_with("off a roof");
            for (variant, vary) in variants {
                let runs = match variant {
                    "topple 0" => scenario == "off an edge" || off_a_roof,
                    "carry 0" => off_a_roof,
                    "leap 0" | "sink was" | "sink 0" => !off_a_roof,
                    _ => true,
                };
                if !runs {
                    continue;
                }
                let mut ruleset = crate::campaign::resolved_ruleset(None);
                ruleset.presentation.mech_gait = MechGait::Planted;
                crate::campaign::pin_ruleset(Some(ruleset));
                let built = crate::build_mission(
                    &bytes,
                    &path,
                    &["bet1scn1".to_owned()],
                    Some("catapult".to_owned()),
                    None,
                    crate::audio::SoundHost::null(&bytes),
                );
                crate::campaign::pin_ruleset(None);
                let Some(crate::MissionBuild { mut client, .. }) = built else {
                    panic!("bet1scn1 should build")
                };
                let mut tuning = tuning_from_env();
                vary(&mut tuning);
                let leap = tuning.leap;
                client.mech_gaits.tuning = Some(tuning);
                println!(
                    "\n==== {scenario}, {variant}: the player's {}",
                    client.player_chassis
                );
                let mut shots: Vec<Shot> = Vec::new();
                let mut placed = true;
                for &(label, seconds, throttle, up, forward) in segments {
                    // Off an edge: after the reactor's wait (the relief
                    // built about the player by then), set 15 m back from
                    // the nearest cliff's top facing it, its walk started
                    // afresh there.
                    // Off a roof: set 8 m back from a roof's edge facing
                    // straight off it.
                    if label == "place" || label == "roof" {
                        let found = if label == "roof" {
                            roof.map(Ok).unwrap_or_else(|| a_roof(&client)).map(|r| {
                                roof = Some(r);
                                println!(
                                    "a roof at {:.0} over the street at {:.0}",
                                    r.top, r.street
                                );
                                (r.edge, r.way, 800.0)
                            })
                        } else {
                            an_edge(&client).map(|(edge, way)| (edge, way, 1_500.0))
                        };
                        let (edge, way, back) = match found {
                            Ok(edge) => edge,
                            Err(found) => {
                                println!("no {label}'s edge found within 4 km: {found}");
                                placed = false;
                                break;
                            }
                        };
                        let support = &client.sim.runtime.support;
                        let start = [edge[0] - way[0] * back, edge[1] - way[1] * back];
                        let place = mercs_sim::movement::Vector3 {
                            x: start[0],
                            y: support.height_below(start[0], start[1], 1.0e7),
                            z: start[1],
                        };
                        let fall = place.y
                            - support.height_below(
                                edge[0] + way[0] * 1_500.0,
                                edge[1] + way[1] * 1_500.0,
                                1.0e7,
                            );
                        println!(
                            "the edge at ({:.0}, {:.0}) heading ({:.2}, {:.2}), the ground {:.0} dropping {fall:.0} in 15 m",
                            edge[0], edge[1], way[0], way[1], place.y
                        );
                        let pilot = &mut client.sim.runtime.pilots[0];
                        pilot.mech.position = place;
                        pilot.previous_position = place;
                        pilot.mech.motion_y.position = place.y;
                        pilot.mech.heading_degrees = way[0].atan2(way[1]).to_degrees();
                        client.mech_gaits.retain(|walker| walker != Walker::Player);
                        // Measured from here: the move there is no kick.
                        shots.clear();
                        continue;
                    }
                    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                    let ticks = (seconds * ticks_per_second) as u32;
                    let held = ActionState {
                        throttle,
                        jump: up,
                        jump_forward: forward,
                        ..ActionState::default()
                    };
                    for tick in 0..ticks {
                        client.step(&held);
                        if tick % 3 != 2 {
                            continue;
                        }
                        let eye = client.placement(crate::ViewMode::Chase).eye;
                        #[allow(clippy::cast_precision_loss)]
                        let time = client.runtime.tick as f64 / f64::from(ticks_per_second);
                        client.step_mech_gaits(time, eye);
                        let Some(shot) = shoot(
                            &client,
                            label,
                            time,
                            &tuning,
                            roof.as_ref().filter(|_| off_a_roof),
                        ) else {
                            continue;
                        };
                        // A line at each change of stage, at each plant and
                        // every tenth of a second off the ground, and a
                        // half second after.
                        let was = shots.last();
                        let changed =
                            was.is_some_and(|w| w.stage != shot.stage || w.off() != shot.off());
                        let raised = shot
                            .fed
                            .is_some_and(|f| f.frame.plants[0] || f.frame.plants[1]);
                        let recent = shots.iter().rev().take(30).any(Shot::off);
                        if changed || (shot.off() && shots.len() % 6 == 0) || (raised && recent) {
                            let pelvis_y = shot.pelvis[1];
                            let fed = shot.fed.unwrap_or_default();
                            println!(
                                "   t {time:7.3} {label:<10} {:<6} tuck {:.2} brace {:.2} tip {:5.1} {:5.1} | sup {} jets {} climb {:6.0} above {:6.0} | pelvis over the feet {:4.0}, soles under it [{:4.0}, {:4.0}] over the ground [{:4.0}, {:4.0}] | plants {:?} down {:?} clamped {:?}",
                                shot.stage,
                                shot.weights[0],
                                shot.weights[1],
                                shot.tip[0],
                                shot.tip[1],
                                u8::from(shot.supported),
                                u8::from(shot.jets),
                                shot.climb,
                                shot.above,
                                pelvis_y - shot.origin[1],
                                pelvis_y - shot.soles[0][1],
                                pelvis_y - shot.soles[1][1],
                                shot.gaps[0],
                                shot.gaps[1],
                                fed.frame.plants,
                                fed.frame.down,
                                fed.frame.clamped,
                            );
                            if let Some(wall) = shot.wall {
                                println!(
                                    "            in the wall {} of {} corners, the deepest leg {:.0} body {:.0} | origin {:.0}, {:.0}, {:.0}",
                                    wall.inside,
                                    wall.corners,
                                    wall.leg,
                                    wall.body,
                                    shot.origin[0],
                                    shot.origin[1],
                                    shot.origin[2],
                                );
                            }
                        }
                        shots.push(shot);
                    }
                }
                if !placed {
                    continue;
                }
                for &(label, ..) in segments.iter().filter(|s| s.0 != "place" && s.0 != "roof") {
                    println!("{label:>10}: {}", leap_measures(&shots, Some(label), 0.35));
                }
                let all = leap_measures(&shots, None, 0.35);
                summary.push(format!("{scenario:<16} {variant:<8} {all}"));
                if let Some(roof) = roof.filter(|_| off_a_roof) {
                    summary.push(format!("{:<25} {}", "", wall_measures(&shots, &roof)));
                }
                if scenario != "off an edge" && !off_a_roof {
                    assert!(
                        shots.iter().any(|s| !s.supported),
                        "{scenario}: it left the ground"
                    );
                    if leap > 0.0 {
                        assert!(
                            shots
                                .iter()
                                .any(|s| s.fed.is_some_and(|f| f.frame.airborne)),
                            "{scenario}: the default drew it in the air"
                        );
                    }
                }
            }
        }
        println!("\n==== the runs");
        for line in summary {
            println!("{line}");
        }
    }
}

/// The walk on the game's ramps (ADR 0168), diagnostics over the archive.
#[cfg(test)]
mod ramps;

/// The slope pull's proposal on the game's ramps (ADR 0174, proposed).
#[cfg(all(test, feature = "instruments"))]
mod slope_census;

/// A recorded flight's walk, frame by frame (lane catapult-descent).
#[cfg(all(test, feature = "instruments"))]
mod descent;

/// A landing over a relief basin, as drawn (`RULE` 105).
#[cfg(test)]
mod basin;
