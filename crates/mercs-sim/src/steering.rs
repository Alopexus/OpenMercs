//! Pursuit steering: how an AI actor's *decisions* become drive commands.
//!
//! [`crate::ai_rules`] decides which state and which target. This module is the
//! other half — bearing, preferred distance, the obstacle probe fan, and the
//! order the three are written to the actor's drive input in.
//!
//! The yaw and throttle arithmetic itself lives in [`crate::ai`] and is
//! re-exported here rather than copied, for the reason recorded in the Stage 5
//! handover: a second copy of a shared rule eventually disagrees with the first.
//!
//! As everywhere else in this crate, the world is injected. The kernel decides
//! *what to ask* — which probe, from where, how long — and an [`ObstacleWorld`]
//! answers. Rotation into world space and the collision test are the caller's,
//! exactly as the trigonometry behind a contact solution is.
//!
//! See `docs/behavior/ai-targeting-and-navigation.md`.

use crate::ai::{TargetFamily, TargetHandle};

pub use crate::ai::{
    AI_APPROACH_THROTTLE, AI_FULL_THROTTLE, AI_HEAT_SLOWDOWN_THRESHOLD,
    AI_LINEAR_YAW_WINDOW_DEGREES, AI_MAXIMUM_YAW, AI_MINIMUM_THROTTLE, classic_ai_throttle_command,
    classic_ai_yaw_command,
};

/// Half a turn, and the limit either signed comparison uses.
pub const SIGNED_ANGLE_LIMIT: f32 = 180.0;
/// A whole turn.
pub const FULL_TURN_DEGREES: f32 = 360.0;

/// Reduce an angle difference to the signed region in **one step**.
///
/// This is not a modulo and must not be replaced by one. The recovered helper
/// adds or subtracts a single turn, which is exact for a difference of two
/// angles that are each already inside one turn — the only way it is reached —
/// and leaves anything wider alone. A modulo would silently accept, and quietly
/// repair, an input the original would have mishandled, which hides a caller
/// bug rather than reproducing the engine.
///
/// The upper comparison is inclusive of the limit and the lower is strict, so
/// exactly `180` stays and exactly `-180` stays.
#[must_use]
pub fn classic_signed_angle(degrees: f32) -> f32 {
    if degrees <= SIGNED_ANGLE_LIMIT {
        if degrees < -SIGNED_ANGLE_LIMIT {
            degrees + FULL_TURN_DEGREES
        } else {
            degrees
        }
    } else {
        degrees - FULL_TURN_DEGREES
    }
}

/// The resolved target's bearing, taken relative to the chassis heading.
///
/// Both the yaw command and the firing path consume this one value, which is
/// why the recovered engine computes it in a helper rather than at each site.
#[must_use]
pub fn classic_bearing_error(target_bearing_degrees: f32, heading_degrees: f32) -> f32 {
    classic_signed_angle(target_bearing_degrees - heading_degrees)
}

/// The bearing a fleeing actor steers on: the target's, reversed.
///
/// Flee is not a separate steering rule. It turns the pursuit bearing around
/// and then runs the ordinary yaw command against it, which is why an actor
/// fleeing an obstacle-free field behaves exactly like one pursuing something
/// diametrically opposite.
#[must_use]
pub fn classic_flee_bearing(target_bearing_degrees: f32) -> f32 {
    (target_bearing_degrees + SIGNED_ANGLE_LIMIT) % FULL_TURN_DEGREES
}

/// The floor every preferred distance is clamped back up to.
pub const PREFERRED_DISTANCE_MINIMUM: f32 = 100.0;
/// The preferred distance an actor or a static world object carries.
pub const PREFERRED_DISTANCE_OBJECT: f32 = 10_000.0;

/// The distance the throttle bands are measured against.
///
/// It is a property of the **target's family**, not of the pursuer: a
/// navigation marker carries its own radius, an actor or a static object uses a
/// fixed ten thousand, and a handle belonging to no family — an unresolved or
/// invalidated one — uses the floor. `marker_radius` is consulted only for the
/// marker family, so a caller with no marker table can pass anything.
#[must_use]
pub fn classic_preferred_distance(handle: TargetHandle, marker_radius: f32) -> f32 {
    let preferred = match handle.family() {
        Some(TargetFamily::NavigationMarker) => marker_radius,
        Some(TargetFamily::Actor) | Some(TargetFamily::StaticWorldObject) => {
            PREFERRED_DISTANCE_OBJECT
        }
        None => PREFERRED_DISTANCE_MINIMUM,
    };
    if preferred < PREFERRED_DISTANCE_MINIMUM {
        PREFERRED_DISTANCE_MINIMUM
    } else {
        preferred
    }
}

/// Probes cast per avoidance pass.
pub const OBSTACLE_PROBES: usize = 4;
/// Entries in the probe direction table.
pub const PROBE_DIRECTION_COUNT: usize = 16;

/// The probe direction table, as the **divisors** the recovered code stores.
///
/// An endpoint component is `length / divisor`, and a zero divisor yields zero
/// rather than an infinity. Storing reciprocals is why the fan is exactly this
/// shape: the sixteen endpoints lie on the perimeter of a square of half-width
/// `length`, not on a circle, so the diagonal probes reach about forty percent
/// further than the straight-ahead one.
///
/// Entry order is a full turn, so entry `n` and entry `16 - n` are mirrors.
/// That is what [`classic_probe_direction`] uses to flip the fan to the other
/// side without a second table.
pub const PROBE_DIRECTION_DIVISORS: [(f32, f32); PROBE_DIRECTION_COUNT] = [
    (0.0, 1.0),
    (2.0, 1.0),
    (1.0, 1.0),
    (1.0, 2.0),
    (1.0, 0.0),
    (1.0, -2.0),
    (1.0, -1.0),
    (2.0, -1.0),
    (0.0, -1.0),
    (-2.0, -1.0),
    (-1.0, -1.0),
    (-1.0, -2.0),
    (-1.0, 0.0),
    (-1.0, 2.0),
    (-1.0, 1.0),
    (-2.0, 1.0),
];

/// The direction-table entry a probe uses on a given side.
///
/// A non-negative side walks the table forwards; a negative side mirrors each
/// index around the turn. Probe zero is the same entry either way — it is
/// straight ahead — so a pass whose first probe is clear never depends on which
/// side was cached.
#[must_use]
pub fn classic_probe_direction(side: i16, probe: usize) -> usize {
    if side < 0 {
        (PROBE_DIRECTION_COUNT - probe) % PROBE_DIRECTION_COUNT
    } else {
        probe % PROBE_DIRECTION_COUNT
    }
}

/// A probe endpoint in the actor's own frame, before the caller rotates it.
///
/// `length` is the probe length from [`classic_probe_length`]. Forward is the
/// second component, matching the direction table's straight-ahead entry.
#[must_use]
pub fn classic_probe_endpoint(side: i16, probe: usize, length: f32) -> (f32, f32) {
    let (lateral_divisor, forward_divisor) =
        PROBE_DIRECTION_DIVISORS[classic_probe_direction(side, probe)];
    let lateral = if lateral_divisor == 0.0 {
        0.0
    } else {
        length / lateral_divisor
    };
    let forward = if forward_divisor == 0.0 {
        0.0
    } else {
        length / forward_divisor
    };
    (lateral, forward)
}

/// Horizontal speed is divided by this to give the lookahead.
pub const LOOKAHEAD_SPEED_DIVISOR: f32 = 7.7;
/// Every mobility class but the primary one halves its lookahead.
pub const LOOKAHEAD_SECONDARY_DIVISOR: f32 = 2.0;
/// The lookahead floor, which a stopped actor always takes.
pub const LOOKAHEAD_MINIMUM: f32 = 0.3;
/// Lookahead to probe length.
pub const PROBE_LENGTH_SCALE: f32 = 5_000.0;
/// The mobility class that keeps its full lookahead.
pub const PRIMARY_MOBILITY_CLASS: i32 = 1;
/// The one mobility class whose avoidance writes no command at all.
pub const AVOIDANCE_SUPPRESSED_MOBILITY_CLASS: i32 = 6;

/// The speed-derived lookahead, in the units the probe length scales from.
///
/// The floor is what makes a **stationary** actor still probe: without it a
/// stopped actor's lookahead would be zero and every probe would degenerate to
/// its own position, so it could never discover that it is boxed in.
#[must_use]
pub fn classic_lookahead(horizontal_speed: f32, mobility_class: i32) -> f32 {
    let mut lookahead = horizontal_speed / LOOKAHEAD_SPEED_DIVISOR;
    if mobility_class != PRIMARY_MOBILITY_CLASS {
        lookahead /= LOOKAHEAD_SECONDARY_DIVISOR;
    }
    if lookahead < LOOKAHEAD_MINIMUM {
        lookahead = LOOKAHEAD_MINIMUM;
    }
    lookahead
}

/// The probe length a lookahead produces.
#[must_use]
pub fn classic_probe_length(lookahead: f32) -> f32 {
    lookahead * PROBE_LENGTH_SCALE
}

/// The yaw one blocked probe contributes, before truncation.
pub const PROBE_YAW_DIVISOR: f32 = 4.0;

/// The yaw a single blocked probe adds to the pass total.
///
/// Four probes at maximum deflection sum to 816, just inside the 819.2 clamp:
/// the divisor and the probe count are the same design decision seen twice, and
/// changing either alone makes a wholly blocked actor turn either less than
/// fully or not measurably more than a partly blocked one.
///
/// The truncation is the legacy float-to-integer conversion and is toward zero,
/// so the contribution is 204 rather than 204.8 on either side.
#[must_use]
pub fn classic_probe_yaw(side: i16) -> f32 {
    ((f32::from(side) * AI_MAXIMUM_YAW) / PROBE_YAW_DIVISOR).trunc()
}

/// The bearing error inside which a cached avoidance is abandoned.
pub const AVOIDANCE_CLEAR_BEARING_DEGREES: f32 = 1.0;
/// The throttle an actively blocked actor is given.
pub const AVOIDANCE_CRAWL_THROTTLE: f32 = 0.003_906_25;

/// Ticks before the player-controlled object re-runs the query.
pub const PLAYER_REFRESH_TICKS: i32 = 10;
/// Ticks before any other object re-runs it **with** an obstacle cached.
pub const BLOCKED_REFRESH_TICKS: i32 = 90;
/// Ticks before any other object re-runs it with none.
pub const CLEAR_REFRESH_TICKS: i32 = 181;

/// When the avoidance query next runs.
///
/// The two non-player intervals are the way round that costs work when it buys
/// something: an actor that knows it is blocked re-probes twice as often as one
/// in open ground. `docs/behavior/ai-targeting-and-navigation.md` had these
/// swapped until the arithmetic was read twice, once decompiled and once as
/// instructions; the note there records the correction.
#[must_use]
pub fn classic_next_refresh_tick(
    absolute_ticks: i32,
    is_player_object: bool,
    obstacle_cached: bool,
) -> i32 {
    if is_player_object {
        absolute_ticks + PLAYER_REFRESH_TICKS
    } else if obstacle_cached {
        absolute_ticks + BLOCKED_REFRESH_TICKS
    } else {
        absolute_ticks + CLEAR_REFRESH_TICKS
    }
}

/// How near vertical a surface's normal must be for an actor to walk over it
/// rather than around it.
///
/// **Recovered, and it is a slope limit.** The per-hit dismissal at `0x10064806`
/// accepts a hit when the object's node kind contributes a support height *and*
/// the collision normal's `Y` reaches this. The stored constant is
/// `0.765999972820282`, which is `cos(40°)` — so a surface tilted no more than
/// forty degrees from horizontal is something to walk over, and a steeper one is
/// something to go around.
///
/// The global it is compared against is identified by
/// `docs/behavior/collision-damage.md` as the collision normal's `Y` component:
/// the contact-location resolver at `0x1003519E` bands the same global against
/// `-0.866` for a head hit, which is the boundary that document already records.
///
/// The pairing is what makes the rule read as one idea rather than two. The kinds
/// with a third dispatch entry are exactly the kinds the support query keeps a
/// candidate from — so the test is "could I stand on this, and is it flat enough
/// to stand on **here**".
pub const WALKABLE_NORMAL_Y: f32 = 0.766;

/// Which way a blocking object lies, as the avoidance records it.
///
/// The sign is **opposite** to the object's own bearing, and the yaw command is
/// then the negation of the accumulated side — two inversions that cancel. The
/// result is that the fan is cast across the obstacle to measure how wide it
/// is, and the actor turns away by an amount that grows with the count of
/// blocked probes.
///
/// Zero is not a possible answer: a bearing of exactly zero takes the negative
/// side, because the recovered test is on the sign bit alone.
#[must_use]
pub fn classic_avoidance_side(relative_bearing_degrees: f32) -> i16 {
    if relative_bearing_degrees.is_sign_negative() && relative_bearing_degrees != 0.0 {
        1
    } else {
        -1
    }
}

/// What one probe found.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BlockingObject {
    /// Identifies the object, so a cached obstacle can be compared and reported.
    /// The kernel never interprets it.
    pub id: u32,
    /// The object's bearing relative to the actor's heading, already wrapped.
    /// The caller owns that trigonometry, as it owns a contact solution's.
    pub relative_bearing_degrees: f32,
    /// The recovered per-hit dismissal. A dismissed hit **stops the pass**
    /// rather than contributing to it, so it is not the same as a clear probe.
    pub dismissed: bool,
}

/// The world question an avoidance pass asks.
pub trait ObstacleWorld {
    /// Cast one probe and report what blocks it, if anything.
    ///
    /// `lateral_origin_offset` displaces the probe's start sideways in the
    /// actor's own frame; it is zero for every probe of the ordinary fan and
    /// non-zero only for the single mirrored re-probe, which starts at the edge
    /// of the actor rather than its centre.
    fn probe(&mut self, probe: ProbeRequest) -> Option<BlockingObject>;
}

/// One probe, in the actor's own frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ProbeRequest {
    /// Which of the four, in cast order.
    pub probe: usize,
    /// The direction-table entry, already resolved for the side.
    pub direction: usize,
    /// Endpoint offset across the actor's forward axis.
    pub lateral: f32,
    /// Endpoint offset along it.
    pub forward: f32,
    /// Sideways displacement of the probe's **origin**.
    pub lateral_origin_offset: f32,
}

/// The avoidance state an actor carries between passes.
///
/// It is deliberately not rebuilt per update. The cadence is the point: an
/// actor re-probes at most once every ninety ticks and steers on the answer in
/// between, so this is where the answer lives.
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct AvoidanceState {
    /// The absolute tick the query may next run on.
    pub next_refresh_tick: i32,
    /// The cached blocking object, if the last pass found one.
    pub blocking: Option<u32>,
    /// The cached side, zero when not avoiding.
    pub side: i16,
    /// The cached lookahead, recomputed only when no side is held.
    pub lookahead: f32,
}

/// The drive commands one update writes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DriveCommands {
    pub yaw: f32,
    pub throttle: f32,
}

/// What an avoidance pass decided.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Avoidance {
    /// Whether ordinary pursuit steering is suppressed this update.
    ///
    /// This is the pass's return value in the recovered engine, and it is true
    /// on a cached tick as well as on a refresh tick — so an actor that probed
    /// eighty ticks ago and found something keeps avoiding without re-probing.
    pub overrides_pursuit: bool,
    /// The commands written, when the pass wrote any.
    ///
    /// `None` on a cached tick, on a pass that found nothing, and for the one
    /// suppressed mobility class. A cached tick writing nothing is what leaves
    /// the previous update's commands standing.
    pub commands: Option<DriveCommands>,
}

/// The actor state the pursuit path reads.
///
/// The avoidance pass consults a subset; the two are one struct because they
/// are one object in the engine and splitting them would invite a caller to
/// build the halves from different ticks.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PursuitActor {
    /// The raw `GP` movement class.
    pub mobility_class: i32,
    /// Whether this is the player-controlled object, which the cadence and the
    /// normal-throttle source both branch on.
    pub is_player_object: bool,
    /// Horizontal speed, for the lookahead.
    pub horizontal_speed: f32,
    /// The movement-state value that gates the query entirely. Its meaning is
    /// not established beyond *the query does not run when it is zero*; it is
    /// named for what it does rather than for what it is.
    pub movement_gate: f32,
    /// The throttle currently commanded on the drive input.
    pub commanded_throttle: f32,
    /// The reverse-direction input flag.
    pub reversing: bool,
    /// The chassis heading every bearing is taken relative to.
    pub heading_degrees: f32,
    /// The bearing error to the actor's resolved target.
    ///
    /// [`classic_pursuit_update`] fills this in from the target and the
    /// heading; a caller running the pass on its own supplies it.
    pub bearing_error_degrees: f32,
    /// The normal throttle written when the way ahead has cleared.
    ///
    /// Only the player-controlled object supplies one. Every other object uses
    /// [`AI_FULL_THROTTLE`], and the recovered player source is recorded in the
    /// behaviour document as a quantity that is read from a field holding
    /// something else.
    pub player_normal_throttle: f32,
    /// The yaw command standing on the drive input, which the throttle's
    /// turning reduction reads. On any ordinary update it is the **previous**
    /// update's; see [`classic_pursuit_update`].
    pub previous_yaw_command: f32,
    /// Current heat, for the throttle's heat halving.
    pub heat: f32,
}

/// Run one obstacle-avoidance pass.
///
/// The order is load-bearing at three points and each is a defect if moved:
///
/// - **The three entry gates run before the cadence gate**, so a reversing or
///   stopped actor neither probes nor consumes its cached answer.
/// - **The cadence gate returns the cached verdict and writes nothing.** An
///   implementation that recomputed commands here would steer on stale probe
///   geometry every tick instead of holding the last command.
/// - **The lookahead is recomputed only when no side is cached.** An actor that
///   is already avoiding keeps the lookahead it discovered the obstacle with,
///   which is what stops the probe fan collapsing as the actor slows down into
///   the thing it is avoiding.
pub fn classic_avoidance_pass<W: ObstacleWorld + ?Sized>(
    actor: &PursuitActor,
    state: &mut AvoidanceState,
    absolute_ticks: i32,
    world: &mut W,
) -> Avoidance {
    let idle = state.side == 0 && actor.commanded_throttle == 0.0;
    if actor.movement_gate == 0.0 || idle || actor.reversing {
        return Avoidance {
            overrides_pursuit: false,
            commands: None,
        };
    }

    if absolute_ticks < state.next_refresh_tick {
        return Avoidance {
            overrides_pursuit: state.blocking.is_some(),
            commands: None,
        };
    }

    if state.side == 0 {
        state.lookahead = classic_lookahead(actor.horizontal_speed, actor.mobility_class);
    }
    let length = classic_probe_length(state.lookahead);

    let mut yaw_total = 0.0f32;
    let mut probes_cast = 0usize;

    for probe in 0..OBSTACLE_PROBES {
        probes_cast = probe;
        let (lateral, forward) = classic_probe_endpoint(state.side, probe, length);
        let hit = world.probe(ProbeRequest {
            probe,
            direction: classic_probe_direction(state.side, probe),
            lateral,
            forward,
            lateral_origin_offset: 0.0,
        });

        let Some(hit) = hit else {
            if probe == 0 {
                if actor.bearing_error_degrees.abs() <= AVOIDANCE_CLEAR_BEARING_DEGREES {
                    state.blocking = None;
                    state.side = 0;
                }
                if state.side != 0 {
                    yaw_total += mirrored_reprobe(state.side, length, world);
                }
            }
            break;
        };

        if hit.dismissed {
            break;
        }
        if state.side == 0 {
            state.side = classic_avoidance_side(hit.relative_bearing_degrees);
            state.blocking = Some(hit.id);
        }
        yaw_total += classic_probe_yaw(state.side);
    }

    let commands = if yaw_total == 0.0 {
        None
    } else {
        let clamped = yaw_total.clamp(-AI_MAXIMUM_YAW, AI_MAXIMUM_YAW);
        let normal = if actor.is_player_object {
            actor.player_normal_throttle
        } else {
            AI_FULL_THROTTLE
        };
        let throttle = if probes_cast == 0 {
            normal
        } else {
            AVOIDANCE_CRAWL_THROTTLE
        };
        if actor.mobility_class == AVOIDANCE_SUPPRESSED_MOBILITY_CLASS {
            Some(DriveCommands {
                yaw: 0.0,
                throttle: 0.0,
            })
        } else {
            Some(DriveCommands {
                yaw: -clamped,
                throttle,
            })
        }
    };

    state.next_refresh_tick = classic_next_refresh_tick(
        absolute_ticks,
        actor.is_player_object,
        state.blocking.is_some(),
    );

    Avoidance {
        overrides_pursuit: yaw_total != 0.0,
        commands,
    }
}

/// The single re-probe of the opposite side, run only when the way ahead has
/// cleared while a side is still held.
///
/// Its contribution is the bare side value rather than a probe's share, so it
/// is three orders of magnitude below the clamp. It does not steer: what it
/// does is keep the total non-zero, which is the condition for writing a
/// command at all — so a still-boxed-in actor gets the **normal** throttle
/// rather than being left to accelerate on stale commands.
fn mirrored_reprobe<W: ObstacleWorld + ?Sized>(side: i16, length: f32, world: &mut W) -> f32 {
    let mirrored = -side;
    let (lateral, forward) = classic_probe_endpoint(mirrored, 1, length);
    let hit = world.probe(ProbeRequest {
        probe: 1,
        direction: classic_probe_direction(mirrored, 1),
        lateral,
        forward,
        lateral_origin_offset: f32::from(side),
    });
    match hit {
        Some(hit) if !hit.dismissed => f32::from(side),
        _ => 0.0,
    }
}

/// The states that share the pursuit driver.
///
/// They differ in exactly two ways — whether the bearing is reversed and
/// whether the throttle is computed or fixed — and in nothing else, which is
/// why one function covers all six.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PursuitState {
    Target,
    Flee,
    Follow,
    Recon,
    Patrol,
    GoDirect,
}

impl PursuitState {
    /// The pursuit driver covers states 2 and 4 through 8. Every other state
    /// steers somewhere else or not at all.
    #[must_use]
    pub fn from_legacy(state: u16) -> Option<Self> {
        Some(match state {
            2 => Self::Target,
            4 => Self::Flee,
            5 => Self::Follow,
            6 => Self::Recon,
            7 => Self::Patrol,
            8 => Self::GoDirect,
            _ => return None,
        })
    }

    /// Flee steers on the reversed bearing; the rest steer on the target's.
    #[must_use]
    pub fn reverses_bearing(self) -> bool {
        matches!(self, Self::Flee)
    }

    /// Flee runs at a fixed full throttle instead of the distance bands. It is
    /// the one state that does not slow down as it approaches something.
    #[must_use]
    pub fn uses_fixed_throttle(self) -> bool {
        matches!(self, Self::Flee)
    }
}

/// What one pursuit update produced.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pursuit {
    /// The commands to write, or `None` when the update wrote none — a cached
    /// avoidance tick, which leaves the previous ones standing.
    pub commands: Option<DriveCommands>,
    /// The bearing error the firing path consumes.
    ///
    /// It is produced whether or not avoidance overrode the steering, because
    /// an actor that is driving around a rock still shoots at what it was
    /// chasing.
    pub bearing_error_degrees: f32,
    /// Whether avoidance suppressed ordinary steering.
    pub avoided: bool,
}

/// The world facts one pursuit update needs about its target.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PursuitTarget {
    pub handle: TargetHandle,
    /// The target's bearing, before the actor's heading is taken off it.
    pub bearing_degrees: f32,
    /// Distance to the target, as the throttle bands measure it.
    pub distance: f32,
    /// The marker radius, consulted only for the marker family.
    pub marker_radius: f32,
}

/// Drive one update of a pursuing actor.
///
/// The recovered order is **avoidance, then throttle, then yaw**, and the
/// middle step reads the yaw command already on the input — which on any update
/// that reaches it is the *previous* update's. The turning reduction therefore
/// lags the turn by one tick. That is reproduced rather than repaired: closing
/// the loop within a tick makes a hard-turning actor slow down one tick sooner
/// and changes every approach it makes.
///
/// [`PursuitActor::previous_yaw_command`] is that lagging value.
pub fn classic_pursuit_update<W: ObstacleWorld + ?Sized>(
    state: PursuitState,
    actor: &PursuitActor,
    target: &PursuitTarget,
    avoidance: &mut AvoidanceState,
    absolute_ticks: i32,
    world: &mut W,
) -> Pursuit {
    let bearing = if state.reverses_bearing() {
        classic_flee_bearing(target.bearing_degrees)
    } else {
        target.bearing_degrees
    };
    let bearing_error = classic_bearing_error(bearing, actor.heading_degrees);

    let mut probing = *actor;
    probing.bearing_error_degrees = bearing_error;
    let result = classic_avoidance_pass(&probing, avoidance, absolute_ticks, world);

    if result.overrides_pursuit {
        return Pursuit {
            commands: result.commands,
            bearing_error_degrees: bearing_error,
            avoided: true,
        };
    }

    let throttle = if state.uses_fixed_throttle() {
        AI_FULL_THROTTLE
    } else {
        let preferred = classic_preferred_distance(target.handle, target.marker_radius);
        classic_ai_throttle_command(
            target.distance,
            preferred,
            actor.previous_yaw_command,
            actor.mobility_class,
            actor.heat,
        )
    };
    let yaw = classic_ai_yaw_command(bearing_error);

    Pursuit {
        commands: Some(DriveCommands { yaw, throttle }),
        bearing_error_degrees: bearing_error,
        avoided: false,
    }
}

/// The torso sweep a searching actor performs.
///
/// It belongs with steering because it shares the drive input and the tick
/// cadence, but it is a separate motion: the actor's body pursues while its
/// torso swings across the front looking for something. Only the primary
/// mobility class does it.
pub mod sweep {
    /// Degrees added or removed each time the sweep steps.
    pub const SWEEP_STEP_DEGREES: f32 = 5.0;
    /// The magnitude past which the sweep reverses. The comparison is strict,
    /// so a sweep that lands exactly on the limit takes one more step outward.
    pub const SWEEP_LIMIT_DEGREES: f32 = 45.0;
    /// Ticks between steps while the actor is under throttle.
    pub const SWEEP_MOVING_TICKS: i32 = 32;
    /// Ticks between steps while it is not.
    pub const SWEEP_STOPPED_TICKS: i32 = 64;
    /// The magnitude at or above which the actor counts as under throttle. It
    /// is the engine-wide epsilon, so any commanded throttle at all qualifies.
    pub const SWEEP_THROTTLE_EPSILON: f32 = 1e-7;

    /// The sweep's own state.
    #[derive(Debug, Default, Clone, Copy, PartialEq)]
    pub struct SweepState {
        /// The absolute tick the next step is due on.
        pub next_step_tick: i32,
        /// Torso pan, in degrees.
        pub pan_degrees: f32,
        /// Which way the sweep is currently going.
        pub outward: bool,
    }

    /// Step the sweep, returning whether it moved.
    ///
    /// The deadline is **clamped down** before it is tested, which is what lets
    /// an actor that stops and starts pick the shorter interval up immediately
    /// rather than serving out a deadline set while it was stationary.
    pub fn classic_sweep_update(
        state: &mut SweepState,
        absolute_ticks: i32,
        commanded_throttle: f32,
    ) -> bool {
        let interval = if commanded_throttle.abs() >= SWEEP_THROTTLE_EPSILON {
            SWEEP_MOVING_TICKS
        } else {
            SWEEP_STOPPED_TICKS
        };
        let deadline = absolute_ticks + interval;
        if deadline < state.next_step_tick {
            state.next_step_tick = deadline;
        }
        if state.next_step_tick > absolute_ticks {
            return false;
        }
        state.pan_degrees += if state.outward {
            SWEEP_STEP_DEGREES
        } else {
            -SWEEP_STEP_DEGREES
        };
        if state.pan_degrees.abs() > SWEEP_LIMIT_DEGREES {
            state.outward = !state.outward;
        }
        state.next_step_tick = deadline;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::sweep::*;
    use super::*;

    #[derive(Default)]
    struct Probes {
        /// One answer per probe index, consumed in cast order.
        answers: Vec<Option<BlockingObject>>,
        requests: Vec<ProbeRequest>,
    }

    impl ObstacleWorld for Probes {
        fn probe(&mut self, probe: ProbeRequest) -> Option<BlockingObject> {
            self.requests.push(probe);
            if self.answers.is_empty() {
                return None;
            }
            self.answers.remove(0)
        }
    }

    /// A world whose probes answer in cast order, then run clear.
    fn probes(answers: Vec<Option<BlockingObject>>) -> Probes {
        Probes {
            answers,
            requests: Vec::new(),
        }
    }

    fn block(bearing: f32) -> Option<BlockingObject> {
        Some(BlockingObject {
            id: 7,
            relative_bearing_degrees: bearing,
            dismissed: false,
        })
    }

    fn actor() -> PursuitActor {
        PursuitActor {
            mobility_class: 1,
            is_player_object: false,
            horizontal_speed: 77.0,
            movement_gate: 1.0,
            commanded_throttle: AI_FULL_THROTTLE,
            reversing: false,
            heading_degrees: 0.0,
            bearing_error_degrees: 30.0,
            player_normal_throttle: 0.0,
            previous_yaw_command: 0.0,
            heat: 0.0,
        }
    }

    #[test]
    fn the_signed_wrap_is_one_step_and_keeps_both_limits() {
        assert_eq!(classic_signed_angle(10.0), 10.0);
        assert_eq!(classic_signed_angle(180.0), 180.0);
        assert_eq!(classic_signed_angle(-180.0), -180.0);
        assert_eq!(classic_signed_angle(181.0), -179.0);
        assert_eq!(classic_signed_angle(-181.0), 179.0);
        // Wider than a turn is left alone, because the recovered helper adds
        // exactly one turn and never loops.
        assert_eq!(classic_signed_angle(540.0), 180.0);
    }

    #[test]
    fn a_bearing_error_wraps_the_short_way_round() {
        assert_eq!(classic_bearing_error(350.0, 10.0), -20.0);
        assert_eq!(classic_bearing_error(10.0, 350.0), 20.0);
    }

    #[test]
    fn fleeing_steers_on_the_reversed_bearing() {
        assert_eq!(classic_flee_bearing(10.0), 190.0);
        assert_eq!(classic_flee_bearing(200.0), 20.0);
    }

    #[test]
    fn preferred_distance_comes_from_the_target_family() {
        let marker = TargetHandle::new(TargetFamily::NavigationMarker, 3);
        assert_eq!(classic_preferred_distance(marker, 750.0), 750.0);
        // The floor applies to a marker whose own radius is below it.
        assert_eq!(classic_preferred_distance(marker, 20.0), 100.0);

        let actor = TargetHandle::new(TargetFamily::Actor, 1);
        assert_eq!(classic_preferred_distance(actor, 750.0), 10_000.0);
        let object = TargetHandle::new(TargetFamily::StaticWorldObject, 1);
        assert_eq!(classic_preferred_distance(object, 750.0), 10_000.0);

        // A handle belonging to no family takes the floor, not the object
        // distance: an unresolved target is approached, not stood off from.
        assert_eq!(classic_preferred_distance(TargetHandle(0), 750.0), 100.0);
    }

    #[test]
    fn the_probe_fan_mirrors_around_the_straight_ahead_entry() {
        assert_eq!(classic_probe_direction(1, 0), 0);
        assert_eq!(classic_probe_direction(-1, 0), 0);
        assert_eq!(classic_probe_direction(1, 3), 3);
        assert_eq!(classic_probe_direction(-1, 3), 13);

        let (right, forward) = classic_probe_endpoint(1, 2, 100.0);
        let (left, mirrored_forward) = classic_probe_endpoint(-1, 2, 100.0);
        assert_eq!(right, 100.0);
        assert_eq!(left, -100.0);
        assert_eq!(forward, mirrored_forward);
    }

    #[test]
    fn probe_endpoints_lie_on_a_square_not_a_circle() {
        // The straight-ahead probe reaches `length`; the diagonal reaches the
        // corner. Asserting the geometry rather than a tuned number is what
        // makes this a test of the divisor table.
        let (lateral, forward) = classic_probe_endpoint(1, 0, 500.0);
        assert_eq!((lateral, forward), (0.0, 500.0));
        let (lateral, forward) = classic_probe_endpoint(1, 2, 500.0);
        assert_eq!((lateral, forward), (500.0, 500.0));
    }

    #[test]
    fn a_stopped_actor_still_probes_at_the_floor() {
        assert_eq!(classic_lookahead(0.0, 1), LOOKAHEAD_MINIMUM);
        assert_eq!(classic_probe_length(LOOKAHEAD_MINIMUM), 1_500.0);
    }

    #[test]
    fn every_class_but_the_primary_one_halves_its_lookahead() {
        let primary = classic_lookahead(77.0, 1);
        assert_eq!(primary, 10.0);
        assert_eq!(classic_lookahead(77.0, 2), 5.0);
        assert_eq!(classic_lookahead(77.0, 8), 5.0);
    }

    #[test]
    fn four_blocked_probes_stop_just_short_of_the_yaw_clamp() {
        assert_eq!(classic_probe_yaw(1), 204.0);
        assert_eq!(classic_probe_yaw(-1), -204.0);
        assert!(classic_probe_yaw(1) * 4.0 < AI_MAXIMUM_YAW);
        assert!(classic_probe_yaw(1) * 5.0 > AI_MAXIMUM_YAW);
    }

    #[test]
    fn the_avoidance_side_opposes_the_obstacle_and_zero_takes_the_negative() {
        assert_eq!(classic_avoidance_side(-30.0), 1);
        assert_eq!(classic_avoidance_side(30.0), -1);
        assert_eq!(classic_avoidance_side(0.0), -1);
    }

    #[test]
    fn the_query_does_not_run_for_a_stopped_or_reversing_actor() {
        let mut world = Probes::default();
        let mut state = AvoidanceState::default();

        let mut stopped = actor();
        stopped.commanded_throttle = 0.0;
        let result = classic_avoidance_pass(&stopped, &mut state, 0, &mut world);
        assert!(!result.overrides_pursuit);
        assert!(world.requests.is_empty());

        let mut reversing = actor();
        reversing.reversing = true;
        let result = classic_avoidance_pass(&reversing, &mut state, 0, &mut world);
        assert!(!result.overrides_pursuit);
        assert!(world.requests.is_empty());

        let mut gated = actor();
        gated.movement_gate = 0.0;
        let result = classic_avoidance_pass(&gated, &mut state, 0, &mut world);
        assert!(!result.overrides_pursuit);
        assert!(world.requests.is_empty());
    }

    /// An actor already holding a side keeps probing even at zero throttle:
    /// the idle gate tests **both**, which is what lets an actor that has been
    /// stopped by its own avoidance discover that the way is clear again.
    #[test]
    fn a_stopped_actor_that_is_already_avoiding_still_probes() {
        let mut world = Probes::default();
        let mut state = AvoidanceState {
            side: 1,
            lookahead: 1.0,
            ..AvoidanceState::default()
        };
        let mut stopped = actor();
        stopped.commanded_throttle = 0.0;
        classic_avoidance_pass(&stopped, &mut state, 0, &mut world);
        assert!(!world.requests.is_empty());
    }

    #[test]
    fn a_blocked_pass_turns_away_and_crawls() {
        let mut world = probes(vec![block(-20.0), block(-20.0), None]);
        let mut state = AvoidanceState::default();

        let result = classic_avoidance_pass(&actor(), &mut state, 0, &mut world);
        assert!(result.overrides_pursuit);
        let commands = result.commands.expect("a blocked pass writes commands");
        // The obstacle is at a negative bearing, the side is positive, and the
        // command is the negation of the sum — so the actor turns negative,
        // away from the two probes that found the obstacle on its positive side.
        assert_eq!(commands.yaw, -408.0);
        assert_eq!(commands.throttle, AVOIDANCE_CRAWL_THROTTLE);
        assert_eq!(state.side, 1);
        assert_eq!(state.blocking, Some(7));
        assert_eq!(state.next_refresh_tick, BLOCKED_REFRESH_TICKS);
    }

    #[test]
    fn a_wholly_blocked_pass_is_clamped_below_the_maximum_yaw() {
        let mut world = probes(vec![block(20.0), block(20.0), block(20.0), block(20.0)]);
        let mut state = AvoidanceState::default();
        let result = classic_avoidance_pass(&actor(), &mut state, 0, &mut world);
        assert_eq!(world.requests.len(), 4);
        assert_eq!(result.commands.unwrap().yaw, 816.0);
    }

    #[test]
    fn a_clear_pass_writes_nothing_and_waits_a_full_second() {
        let mut world = Probes::default();
        let mut state = AvoidanceState::default();
        let result = classic_avoidance_pass(&actor(), &mut state, 5, &mut world);
        assert!(!result.overrides_pursuit);
        assert_eq!(result.commands, None);
        assert_eq!(world.requests.len(), 1);
        assert_eq!(state.next_refresh_tick, 5 + CLEAR_REFRESH_TICKS);
    }

    #[test]
    fn a_cached_pass_reports_the_verdict_and_probes_nothing() {
        let mut world = Probes::default();
        let mut state = AvoidanceState {
            next_refresh_tick: 100,
            blocking: Some(7),
            side: 1,
            lookahead: 1.0,
        };
        let result = classic_avoidance_pass(&actor(), &mut state, 50, &mut world);
        assert!(result.overrides_pursuit);
        assert_eq!(result.commands, None);
        assert!(world.requests.is_empty());
        assert_eq!(state.next_refresh_tick, 100);
    }

    #[test]
    fn the_player_object_refreshes_far_more_often() {
        let mut world = Probes::default();
        let mut state = AvoidanceState::default();
        let mut player = actor();
        player.is_player_object = true;
        classic_avoidance_pass(&player, &mut state, 0, &mut world);
        assert_eq!(state.next_refresh_tick, PLAYER_REFRESH_TICKS);
    }

    /// The interval that the behaviour document had the wrong way round.
    #[test]
    fn a_cached_obstacle_shortens_the_interval_rather_than_lengthening_it() {
        assert_eq!(classic_next_refresh_tick(0, false, true), 90);
        assert_eq!(classic_next_refresh_tick(0, false, false), 181);
        assert!(
            classic_next_refresh_tick(0, false, true) < classic_next_refresh_tick(0, false, false)
        );
    }

    #[test]
    fn a_dismissed_hit_stops_the_pass_without_contributing() {
        let mut world = probes(vec![Some(BlockingObject {
            id: 3,
            relative_bearing_degrees: -20.0,
            dismissed: true,
        })]);
        let mut state = AvoidanceState::default();
        let result = classic_avoidance_pass(&actor(), &mut state, 0, &mut world);
        assert!(!result.overrides_pursuit);
        assert_eq!(state.side, 0);
        assert_eq!(state.blocking, None);
    }

    /// Clearing needs the way ahead **and** the target roughly straight on.
    #[test]
    fn a_cached_avoidance_clears_only_when_the_target_is_almost_dead_ahead() {
        let mut world = Probes::default();
        let mut aligned = actor();
        aligned.bearing_error_degrees = 0.5;
        let mut state = AvoidanceState {
            side: 1,
            blocking: Some(7),
            lookahead: 1.0,
            next_refresh_tick: 0,
        };
        let result = classic_avoidance_pass(&aligned, &mut state, 0, &mut world);
        assert_eq!(state.side, 0);
        assert_eq!(state.blocking, None);
        assert_eq!(result.commands, None);
        // Only the straight-ahead probe was cast, and no mirrored re-probe
        // followed it, because the side had already been cleared.
        assert_eq!(world.requests.len(), 1);
    }

    #[test]
    fn a_still_boxed_in_actor_keeps_the_normal_throttle_rather_than_the_crawl() {
        // Straight ahead is clear; the mirrored re-probe is not.
        let mut world = probes(vec![None, block(10.0)]);
        let mut off_target = actor();
        off_target.bearing_error_degrees = 40.0;
        let mut state = AvoidanceState {
            side: 1,
            blocking: Some(7),
            lookahead: 1.0,
            next_refresh_tick: 0,
        };
        let result = classic_avoidance_pass(&off_target, &mut state, 0, &mut world);
        assert!(result.overrides_pursuit);
        let commands = result.commands.expect("the re-probe keeps the pass alive");
        assert_eq!(commands.throttle, AI_FULL_THROTTLE);
        assert_eq!(commands.yaw, -1.0);
        assert_eq!(world.requests.len(), 2);
        assert_eq!(world.requests[1].lateral_origin_offset, 1.0);
    }

    #[test]
    fn the_suppressed_mobility_class_writes_neither_command() {
        let mut world = probes(vec![block(-20.0)]);
        let mut suppressed = actor();
        suppressed.mobility_class = AVOIDANCE_SUPPRESSED_MOBILITY_CLASS;
        let mut state = AvoidanceState::default();
        let result = classic_avoidance_pass(&suppressed, &mut state, 0, &mut world);
        assert!(result.overrides_pursuit);
        assert_eq!(
            result.commands,
            Some(DriveCommands {
                yaw: 0.0,
                throttle: 0.0
            })
        );
    }

    #[test]
    fn an_avoiding_actor_keeps_the_lookahead_it_found_the_obstacle_with() {
        let mut world = probes(vec![block(-20.0), None]);
        let mut state = AvoidanceState::default();
        classic_avoidance_pass(&actor(), &mut state, 0, &mut world);
        let discovered = state.lookahead;

        // The actor has since slowed to a stop, but it is still avoiding.
        let mut slowed = actor();
        slowed.horizontal_speed = 0.0;
        world.answers = vec![None];
        classic_avoidance_pass(&slowed, &mut state, 90, &mut world);
        assert_eq!(state.lookahead, discovered);
        assert!(discovered > LOOKAHEAD_MINIMUM);
    }

    #[test]
    fn the_pursuit_driver_covers_six_states_and_no_others() {
        assert_eq!(PursuitState::from_legacy(2), Some(PursuitState::Target));
        assert_eq!(PursuitState::from_legacy(3), None);
        assert_eq!(PursuitState::from_legacy(8), Some(PursuitState::GoDirect));
        assert_eq!(PursuitState::from_legacy(9), None);
    }

    fn target() -> PursuitTarget {
        PursuitTarget {
            handle: TargetHandle::new(TargetFamily::Actor, 4),
            bearing_degrees: 30.0,
            distance: 30_000.0,
            marker_radius: 0.0,
        }
    }

    #[test]
    fn an_unobstructed_pursuit_turns_toward_the_target_and_opens_up() {
        let mut world = Probes::default();
        let mut state = AvoidanceState::default();
        let result = classic_pursuit_update(
            PursuitState::Target,
            &actor(),
            &target(),
            &mut state,
            0,
            &mut world,
        );
        assert!(!result.avoided);
        assert_eq!(result.bearing_error_degrees, 30.0);
        let commands = result.commands.unwrap();
        // Thirty degrees is inside the proportional window.
        assert_eq!(commands.yaw, AI_MAXIMUM_YAW * (30.0 / 45.0));
        // Three times the preferred ten thousand, so full throttle.
        assert_eq!(commands.throttle, AI_FULL_THROTTLE);
    }

    #[test]
    fn fleeing_reverses_the_bearing_and_ignores_the_distance_bands() {
        let mut world = Probes::default();
        let mut state = AvoidanceState::default();
        let mut close = target();
        close.distance = 1.0;
        let result = classic_pursuit_update(
            PursuitState::Flee,
            &actor(),
            &close,
            &mut state,
            0,
            &mut world,
        );
        // Thirty degrees reversed is 210, which wraps to -150 — the same
        // heading the pursuit error of +30 points directly away from.
        assert_eq!(result.bearing_error_degrees, -150.0);
        // Pursuit at this distance would command zero throttle.
        assert_eq!(result.commands.unwrap().throttle, AI_FULL_THROTTLE);
    }

    #[test]
    fn avoidance_replaces_the_steering_but_not_the_firing_bearing() {
        let mut world = probes(vec![block(-20.0), None]);
        let mut state = AvoidanceState::default();
        let result = classic_pursuit_update(
            PursuitState::Target,
            &actor(),
            &target(),
            &mut state,
            0,
            &mut world,
        );
        assert!(result.avoided);
        assert_eq!(result.bearing_error_degrees, 30.0);
        assert_eq!(result.commands.unwrap().yaw, -204.0);
    }

    /// The throttle's turning reduction reads the *previous* yaw, so a turn
    /// costs speed one tick after it is commanded rather than during it.
    #[test]
    fn the_turning_reduction_lags_the_turn_by_one_tick() {
        let mut world = Probes::default();
        let mut state = AvoidanceState::default();
        let straight = classic_pursuit_update(
            PursuitState::Target,
            &actor(),
            &target(),
            &mut state,
            0,
            &mut world,
        );
        assert_eq!(straight.commands.unwrap().throttle, AI_FULL_THROTTLE);

        let mut state = AvoidanceState::default();
        let mut turned = actor();
        turned.previous_yaw_command = AI_MAXIMUM_YAW;
        let turning = classic_pursuit_update(
            PursuitState::Target,
            &turned,
            &target(),
            &mut state,
            0,
            &mut world,
        );
        assert!(turning.commands.unwrap().throttle < AI_FULL_THROTTLE);
    }

    #[test]
    fn the_sweep_reverses_past_its_limit_and_paces_on_throttle() {
        let mut state = SweepState::default();
        assert!(classic_sweep_update(&mut state, 0, AI_FULL_THROTTLE));
        assert_eq!(state.pan_degrees, -SWEEP_STEP_DEGREES);
        assert_eq!(state.next_step_tick, SWEEP_MOVING_TICKS);

        // Nothing happens between steps.
        assert!(!classic_sweep_update(&mut state, 1, AI_FULL_THROTTLE));
        assert_eq!(state.pan_degrees, -SWEEP_STEP_DEGREES);

        // Walk it out to the limit. Nine steps reach -45, which is not past it;
        // the tenth reaches -50 and reverses.
        let mut tick = SWEEP_MOVING_TICKS;
        for _ in 0..8 {
            assert!(classic_sweep_update(&mut state, tick, AI_FULL_THROTTLE));
            tick += SWEEP_MOVING_TICKS;
        }
        assert_eq!(state.pan_degrees, -45.0);
        assert!(!state.outward);
        assert!(classic_sweep_update(&mut state, tick, AI_FULL_THROTTLE));
        assert_eq!(state.pan_degrees, -50.0);
        assert!(state.outward);
    }

    #[test]
    fn stopping_lengthens_the_sweep_and_starting_shortens_it_at_once() {
        let mut state = SweepState::default();
        classic_sweep_update(&mut state, 0, 0.0);
        assert_eq!(state.next_step_tick, SWEEP_STOPPED_TICKS);
        // Under throttle again, the longer deadline is pulled in immediately
        // rather than served out.
        assert!(!classic_sweep_update(&mut state, 1, AI_FULL_THROTTLE));
        assert_eq!(state.next_step_tick, 1 + SWEEP_MOVING_TICKS);
    }
}
