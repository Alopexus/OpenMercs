//! **The AI steers round an obstacle at its speed** (wave 5, R10; the
//! owner's Q12 of stage 7: "Dead-Eye still slows down and struggles a bit at
//! the lip that had him stuck previously. Navigating around it while
//! maintaining full speed would be much better"; his Q21: "the hostile
//! vehicles within the city are terrible at navigating around the
//! buildings").
//!
//! **Measured before it was built** (the client's `r10_steering_tests`, his
//! stage 8 flights replayed with no window; `docs/behavior/ai-targeting-and-navigation.md`,
//! *Steering round at speed (Enhanced)*). The recovered pass
//! (`steering::classic_avoidance_pass`, `0x100643E1`; the 8-bit build's
//! `0x1004A330`, the same rule) does four things an actor meeting a lip or a
//! building pays for, and its probe misses a fifth:
//!
//! - **It crawls**: every refresh whose straight-ahead probe is blocked
//!   writes a quarter of full throttle (`1/256` against `1/64`) and holds it
//!   for 90 ticks. Dead-Eye at tra3's lip: 25.9 s avoiding at 4.5 m/s against
//!   his 11.9.
//! - **It turns back into the obstacle**: once the straight probe clears it
//!   hands the steering back to the pursuit with the obstacle still cached,
//!   and the pursuit turns straight at the target (behind the obstacle) and
//!   holds that for 90 ticks, so the next refresh is blocked again: a
//!   one-second cycle of crawl and turn-back, along a dune face or a
//!   building's side.
//! - **It turns toward the obstacle's centre**: the side is the sign of the
//!   bearing of the blocking record's position (`0x10064A18`), and the yaw is
//!   its negated sum, a turn toward that bearing; bet4's SRM Carrier turned
//!   into the building it was skirting and pressed against it.
//! - **Its probes start at its centre**: a vehicle's probe (halved for every
//!   class but 1, floored at 15 m) is no longer than its own collision reach
//!   (bet4's Armored Scout: 15 m against 14.8 m), so the wall it presses into
//!   at full throttle is never probed.
//! - **Its level cast can meet nothing on the slope it climbs**: climbing
//!   tra3's dune, the cast from Dead-Eye's feet met no face ahead where L10's
//!   ground-following ray (`relief_ai::AiProbe::Ground`) found the wall
//!   49 m off; that ray runs only behind a walkable hit, so it never ran.
//!
//! [`AiSteering::Round`], Enhanced's (`Rules::ai_steering`, `RULE` version 50,
//! a placeholder), keeps the recovered pass, its cadence, its cached
//! obstacle, its fan and its yaw, and changes only those, around it: every
//! probe reaches the actor's own collision radius further; a new obstacle's
//! side is the way that is clear (else away from its centre); the crawl
//! stands only where the straight probe meets the obstacle within the
//! actor's turning radius at the yaw the pass wrote; a hand-back whose line
//! to the goal is still blocked holds the course instead; and L10's ray runs
//! where the level cast met nothing too (`relief_ai`). Every `classic_*`
//! function is untouched; [`AiSteering::Recovered`] calls them as they are.
//!
//! **Classic's clear side** (wave 5's R11; the owner's Q11 of stage 9, a
//! correction of both builds, "clear-side turn only is acceptable"):
//! under [`AiSteering::Recovered`] with [`ObstacleSide::Clear`]
//! (`Rules::obstacle_side`, `RULE` version 54, a placeholder) the recovered
//! driver and pass run over a world that reports a new obstacle's bearing on
//! the clear side, chosen as the rule above chooses it, with no reach added:
//! the crawl, the hand-back, the probe length and the cadence stay the
//! recovered pass's. [`ObstacleSide::Centre`] is both builds' turn toward
//! the obstacle's centre.
//!
//! **And Classic's held course** (R11's follow-up; the owner: "Lets see how
//! classic goes with R10's 'hold the course while the goal is blocked' as
//! well"): with [`AiHold::Held`] (`Rules::ai_hold`, `RULE` version 56) the
//! recovered pass's hand-back is judged as the round rule judges it. Its
//! crawl stays the recovered one. [`AiReach::PastSize`], R10's probe past the
//! actor's size for every actor, is a measurement's knob only (measured on
//! top of the held course it freed bet4's Armored Scout but pressed mcc5's
//! Mongoose into a building); [`AiReach::PastSizeWhereShort`], the same only
//! for a ground actor whose own size reaches its probe's length, is
//! `Rules::ai_reach` (`RULE` version 57; R11's second follow-up, ADR 0080).

use mercs_maths::Maths;
use std::cell::Cell;

use super::{ActorObstacles, TargetHandle, Who};
use crate::steering::{
    self, AI_FULL_THROTTLE, AVOIDANCE_CRAWL_THROTTLE, AVOIDANCE_SUPPRESSED_MOBILITY_CLASS,
    Avoidance, AvoidanceState, BlockingObject, DriveCommands, ObstacleWorld, ProbeRequest, Pursuit,
    PursuitActor, PursuitState, PursuitTarget,
};

/// **How the AI steers round an obstacle** (`Rules::ai_steering`, `RULE`
/// version 50, placeholder).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AiSteering {
    /// The recovered pass as it is. Classic's, and every recording's made
    /// before the rule.
    #[default]
    Recovered,
    /// The recovered pass with the four changes the module names.
    Round,
}

/// **Which side of a new obstacle the recovered pass turns to**
/// (`Rules::obstacle_side`, `RULE` version 54, a placeholder; wave 5's R11).
///
/// Both builds' side helper (16-bit `0x10064A18`, 8-bit `0x1004A860`) takes
/// the bearing of the blocking record's own position and turns the actor
/// toward it (R10's read). The owner's Q11 of stage 9: "this strikes me as a
/// bug (if an AI hits an obstacle, it should attempt to go around it, not
/// through it, obviously) so we'll treat this as a bug fix for Classic as
/// well", and in the session, "clear-side turn only is acceptable". So under
/// [`AiSteering::Recovered`] the side alone is corrected; the probe length,
/// the crawl, the cadence and the hand-back stay the recovered pass's.
/// [`AiSteering::Round`] chooses its side the same way already, with its own
/// reach, and does not read this.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ObstacleSide {
    /// Both builds': toward the obstacle's centre. Every recording made
    /// before the version, and the runtime's default (every harness).
    #[default]
    Centre,
    /// The correction, R10's rule: the fan's diagonal that is clear, at the
    /// recovered probe's own length; with both clear or both blocked, away
    /// from the obstacle's centre. Both presets' column.
    Clear,
}

/// **Whether the recovered pass hands the steering back while its goal is
/// still behind the obstacle** (`Rules::ai_hold`, `RULE` version 56, a
/// placeholder; R11's follow-up, the owner's "Lets see how classic goes with
/// R10's 'hold the course while the goal is blocked' as well").
/// [`AiSteering::Round`] holds its course itself and does not read this.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AiHold {
    /// Both builds': once the way ahead clears, the pursuit turns straight at
    /// the goal with the obstacle still cached. The runtime's default.
    #[default]
    HandedBack,
    /// R10's item 4: a hand-back whose line toward the goal (held to a right
    /// angle, no longer than the goal is far or the probe) is still blocked
    /// holds the course at the straight throttle until the next refresh.
    Held,
}

/// **How far the recovered pass's probes reach** (`Rules::ai_reach`, `RULE`
/// version 57, a placeholder, sets [`Self::FromCentre`] or
/// [`Self::PastSizeWhereShort`]; [`Self::PastSize`] is a measurement's knob,
/// left out; ADR 0080 sections 4 and 5). [`AiSteering::Round`] reaches past
/// the actor's size itself and does not read this.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AiReach {
    /// Both builds': the lookahead from the actor's centre, so a vehicle's
    /// (halved, floored at 15 m) can be no longer than its own collision
    /// reach. The runtime's default.
    #[default]
    FromCentre,
    /// R10's item 1: every probe cast the actor's collision radius further.
    PastSize,
    /// R10's item 1 **only for a ground actor whose own collision radius
    /// reaches its recovered probe's length** (R11's second follow-up, the owner:
    /// "if it's proving to give a better result then yes"): a probe that
    /// cannot see past the actor's own body (bet4's Armored Scout: 15 m
    /// against 15 m) is cast its radius further; every other actor's is the
    /// recovered one.
    PastSizeWhereShort,
}

/// Whether the recovered probe this pass casts is no longer than the
/// prober's own collision radius: its lookahead as the pass takes it (the
/// cached one while a side is held, else recomputed from its speed) against
/// [`reach_of`].
fn probe_short_of_its_size(
    actor: &PursuitActor,
    state: &AvoidanceState,
    world: &ActorObstacles<'_>,
) -> bool {
    let lookahead = if state.side == 0 {
        steering::classic_lookahead(actor.horizontal_speed, actor.mobility_class)
    } else {
        state.lookahead
    };
    // A ground actor's alone (bet4's vehicle's case): a flyer's or an
    // emplacement's probe is not a ground route's.
    let ground = match world.index {
        Who::Ai(index) => world.runtime.ai.get(index).map(|actor| &actor.mech),
        Who::Pilot(p) => world.runtime.pilots.get(p).map(|pilot| &pilot.mech),
    }
    .is_some_and(crate::spawn_drop::is_ground_actor);
    let reach = reach_of(world);
    ground && reach > 0.0 && reach >= steering::classic_probe_length(lookahead)
}

/// **Which of R10's changes round the recovered pass**: every one under
/// [`AiSteering::Round`]; under [`AiSteering::Recovered`] the corrections
/// the rules name (R11), none of them the crawl's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Changes {
    reach: bool,
    /// The reach only where the probe is short of the actor's size.
    reach_where_short: bool,
    side: bool,
    crawl: bool,
    hold: bool,
}

impl Changes {
    /// What the runtime's rules ask of the pass; `None` where it is the
    /// recovered pass exactly.
    fn of(world: &ActorObstacles<'_>) -> Option<Self> {
        let ai = &world.runtime.relief_ai;
        if ai.steering == AiSteering::Round {
            return Some(Self {
                reach: true,
                reach_where_short: false,
                side: true,
                crawl: true,
                hold: true,
            });
        }
        let changes = Self {
            reach: ai.reach == AiReach::PastSize,
            reach_where_short: ai.reach == AiReach::PastSizeWhereShort,
            side: ai.obstacle_side == ObstacleSide::Clear,
            crawl: false,
            hold: ai.hold == AiHold::Held,
        };
        (changes.reach || changes.reach_where_short || changes.side || changes.hold)
            .then_some(changes)
    }
}

/// **The bearing, in degrees either side of straight ahead, a new
/// obstacle's two sides are looked at by**: the fan's own diagonal
/// (`steering::PROBE_DIRECTION_DIVISORS`' entries 2 and 14, `(1, 1)`).
pub const SIDE_PROBE_DEGREES: f32 = 45.0;

/// **How far a hand-back looks toward its goal**, either side of straight
/// ahead: a goal further round than this is looked for here, the way the
/// actor will turn.
pub const GOAL_PROBE_LIMIT_DEGREES: f32 = 90.0;

/// What the actor is steering at, as the hand-back needs it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Goal {
    /// Its handle: a probe that meets the goal itself is not blocked by it.
    pub handle: TargetHandle,
    /// How far it is, in plan: a probe toward it stops there.
    pub distance: f32,
    /// The recovered throttle helper's answer for an actor going straight
    /// (no turning reduction), which a held course is given.
    pub straight_throttle: f32,
}

/// **Each decision the rule makes, counted** (the brief's "count decisions").
/// Diagnostics only: nothing reads them back.
#[derive(Debug, Default)]
pub struct SteerCounts {
    /// Refreshes the recovered pass ran under the rule.
    pub passes: Cell<u64>,
    /// New obstacles: sides chosen by the one clear diagonal, and by turning
    /// away from the centre (both clear or both blocked); of them, the ones
    /// that differ from the recovered side.
    pub sides_by_clear: Cell<u64>,
    pub sides_away: Cell<u64>,
    pub sides_changed: Cell<u64>,
    /// Crawls the recovered pass wrote: kept (blocked within the turn) and
    /// lifted to the normal throttle.
    pub crawls_kept: Cell<u64>,
    pub crawls_lifted: Cell<u64>,
    /// Hand-backs with an obstacle still cached: held on course (the goal's
    /// line blocked) and let through to the pursuit.
    pub holds: Cell<u64>,
    pub hand_backs: Cell<u64>,
    /// Refreshes whose probe reached past the actor's size because it was
    /// short of it (`AiReach::PastSizeWhereShort`).
    pub reaches_where_short: Cell<u64>,
}

fn bump(cell: &Cell<u64>) {
    cell.set(cell.get() + 1);
}

/// **The pursuit driver under the rule**: `steering::classic_pursuit_update`
/// itself under [`AiSteering::Recovered`]; under [`AiSteering::Round`] the
/// same order, avoidance then throttle then yaw, with [`avoidance_pass`]'s
/// pass in the recovered one's place.
pub(super) fn pursuit_update(
    state: PursuitState,
    actor: &PursuitActor,
    target: &PursuitTarget,
    avoidance: &mut AvoidanceState,
    absolute_ticks: i32,
    world: &mut ActorObstacles<'_>,
) -> Pursuit {
    let pursuit = pursuit_under_rule(state, actor, target, avoidance, absolute_ticks, world);
    // R13: a flying craft re-probes at the player's cadence under the rule.
    crate::craft_course::prompt(
        world.runtime.craft_course,
        prober_flies(world),
        avoidance,
        absolute_ticks,
    );
    pursuit
}

/// Whether the prober is a flying craft (`MechState::flies`).
fn prober_flies(world: &ActorObstacles<'_>) -> bool {
    match world.index {
        Who::Ai(index) => world
            .runtime
            .ai
            .get(index)
            .is_some_and(|actor| actor.mech.flies()),
        Who::Pilot(p) => world.runtime.pilots[p].mech.flies(),
    }
}

fn pursuit_under_rule(
    state: PursuitState,
    actor: &PursuitActor,
    target: &PursuitTarget,
    avoidance: &mut AvoidanceState,
    absolute_ticks: i32,
    world: &mut ActorObstacles<'_>,
) -> Pursuit {
    let Some(changes) = Changes::of(world) else {
        return steering::classic_pursuit_update(
            state,
            actor,
            target,
            avoidance,
            absolute_ticks,
            world,
        );
    };
    let bearing = if state.reverses_bearing() {
        steering::classic_flee_bearing(target.bearing_degrees)
    } else {
        target.bearing_degrees
    };
    let bearing_error = steering::classic_bearing_error(bearing, actor.heading_degrees);
    let preferred = steering::classic_preferred_distance(target.handle, target.marker_radius);
    let throttle_at = |yaw: f32| {
        if state.uses_fixed_throttle() {
            AI_FULL_THROTTLE
        } else {
            steering::classic_ai_throttle_command(
                target.distance,
                preferred,
                yaw,
                actor.mobility_class,
                actor.heat,
            )
        }
    };
    let goal = Goal {
        handle: target.handle,
        // Flee runs from its target: its way lies along the reversed
        // bearing, as far as a probe reaches.
        distance: if state.reverses_bearing() {
            f32::INFINITY
        } else {
            target.distance
        },
        straight_throttle: throttle_at(0.0),
    };
    let mut probing = *actor;
    probing.bearing_error_degrees = bearing_error;
    let result = round_pass(&probing, avoidance, absolute_ticks, world, goal, changes);
    if result.overrides_pursuit {
        return Pursuit {
            commands: result.commands,
            bearing_error_degrees: bearing_error,
            avoided: true,
        };
    }
    Pursuit {
        commands: Some(DriveCommands {
            yaw: steering::classic_ai_yaw_command(bearing_error),
            throttle: throttle_at(actor.previous_yaw_command),
        }),
        bearing_error_degrees: bearing_error,
        avoided: false,
    }
}

/// **The avoidance pass under the rule**: `steering::classic_avoidance_pass`
/// itself under [`AiSteering::Recovered`], the rule's around it under
/// [`AiSteering::Round`]. `goal` is what the actor drives at.
pub(super) fn avoidance_pass(
    actor: &PursuitActor,
    state: &mut AvoidanceState,
    absolute_ticks: i32,
    world: &mut ActorObstacles<'_>,
    goal: Goal,
) -> Avoidance {
    let avoided = match Changes::of(world) {
        None => steering::classic_avoidance_pass(actor, state, absolute_ticks, world),
        Some(changes) => round_pass(actor, state, absolute_ticks, world, goal, changes),
    };
    // R13: a flying craft re-probes at the player's cadence under the rule.
    crate::craft_course::prompt(
        world.runtime.craft_course,
        prober_flies(world),
        state,
        absolute_ticks,
    );
    avoided
}

/// **A side the rule chose, counted**: by the one clear diagonal or away
/// from the centre, and whether it differs from the recovered side (the
/// sign of the hit's own bearing; exactly zero takes the positive turn).
/// `side` is the side the pass cached.
fn count_side(counts: &SteerCounts, chosen: Option<(f32, f32)>, side: i16) {
    let Some((recovered_bearing, turn)) = chosen else {
        return;
    };
    if turn == 0.0 {
        bump(&counts.sides_away);
    } else {
        bump(&counts.sides_by_clear);
    }
    let recovered_turn = if recovered_bearing < 0.0 { -1 } else { 1 };
    if (side < 0) != (recovered_turn > 0) {
        bump(&counts.sides_changed);
    }
}

/// The prober's collision radius, the reach its swept query adds to its
/// path (`collision::classic_sweep_extension` on level travel).
fn reach_of(world: &ActorObstacles<'_>) -> f32 {
    let mech = match world.index {
        Who::Ai(index) => world.runtime.ai.get(index).map(|actor| &actor.mech),
        Who::Pilot(p) => world.runtime.pilots.get(p).map(|pilot| &pilot.mech),
    };
    mech.map_or(0.0, |mech| mech.spec.collision_radius.max(0.0))
}

/// The radius of the circle the actor drives at its speed under `yaw`: the
/// leg-yaw envelope's degrees a legacy second at that command
/// (`0x1003AC4F`), the yaw-rate ramp's lag left out.
fn turning_radius(actor: &PursuitActor, yaw: f32) -> f32 {
    let rate = (crate::movement::classic_yaw_envelope(actor.mobility_class) * yaw.abs()
        / crate::movement::LEG_PAN_INPUT_RANGE)
        .to_radians();
    if rate > 0.0 {
        actor.horizontal_speed * 181.0 / rate
    } else {
        f32::INFINITY
    }
}

/// A probe at `degrees` off straight ahead (positive the way a positive
/// yaw turns), `length` long, in the actor's own frame.
fn probe_at(degrees: f32, length: f32) -> ProbeRequest {
    let (sin, cos) = degrees.to_radians().sine_cosine();
    ProbeRequest {
        probe: 0,
        direction: 0,
        lateral: length * sin,
        forward: length * cos,
        lateral_origin_offset: 0.0,
    }
}

/// Whether a cast meets something the actor must go round: a hit the
/// recovered dismissal does not accept, and not the goal itself.
fn blocks(hit: Option<BlockingObject>, goal: Option<TargetHandle>) -> bool {
    hit.is_some_and(|hit| !hit.dismissed && goal.is_none_or(|goal| hit.id != u32::from(goal.0)))
}

/// **The world the recovered pass probes under the rule**: every probe
/// lengthened by the actor's reach; and while the pass meets a new obstacle,
/// its bearing reported on the side the actor should turn to.
struct RoundWorld<'w, 'a> {
    inner: &'w mut ActorObstacles<'a>,
    reach: f32,
    /// Whether this pass started with no obstacle cached, so its first
    /// blocking hit picks the side; cleared once it has.
    choosing: bool,
    /// The recovered side the first hit would have given, and the one the
    /// rule reported, for the counts.
    chosen: Option<(f32, f32)>,
}

impl ObstacleWorld for RoundWorld<'_, '_> {
    fn probe(&mut self, probe: ProbeRequest) -> Option<BlockingObject> {
        let length = probe.lateral.hypotenuse(probe.forward);
        let scale = if length > 0.0 && self.reach != 0.0 {
            (length + self.reach) / length
        } else {
            1.0
        };
        let request = ProbeRequest {
            lateral: probe.lateral * scale,
            forward: probe.forward * scale,
            ..probe
        };
        let hit = self.inner.probe(request);
        let Some(mut found) = hit.filter(|hit| !hit.dismissed) else {
            return hit;
        };
        if !self.choosing {
            return Some(found);
        }
        self.choosing = false;
        // **The side**: the diagonal that is clear, at the probe's own
        // length; with both clear or both blocked, away from the obstacle's
        // centre. The recovered pass turns toward the bearing it is handed
        // (its yaw is the negated sum of the opposite sign), so the bearing
        // is reported with the turn's sign.
        let reach = length + self.reach;
        let clockwise = blocks(self.inner.probe(probe_at(SIDE_PROBE_DEGREES, reach)), None);
        let anticlockwise = blocks(self.inner.probe(probe_at(-SIDE_PROBE_DEGREES, reach)), None);
        let away = if found.relative_bearing_degrees > 0.0 {
            -1.0
        } else {
            1.0
        };
        let turn = match (clockwise, anticlockwise) {
            (false, true) => 1.0,
            (true, false) => -1.0,
            _ => away,
        };
        let magnitude = found.relative_bearing_degrees.abs().max(1.0);
        self.chosen = Some((
            found.relative_bearing_degrees,
            if clockwise == anticlockwise {
                0.0
            } else {
                turn
            },
        ));
        found.relative_bearing_degrees = turn * magnitude;
        Some(found)
    }
}

/// The rule's pass: the recovered pass over [`RoundWorld`], then the crawl
/// and the hand-back judged, each as `changes` asks (every one under the
/// round rule; under the recovered pass the corrections the rules name).
fn round_pass(
    actor: &PursuitActor,
    state: &mut AvoidanceState,
    absolute_ticks: i32,
    world: &mut ActorObstacles<'_>,
    goal: Goal,
    changes: Changes,
) -> Avoidance {
    let refresh_before = state.next_refresh_tick;
    let short = changes.reach_where_short && probe_short_of_its_size(actor, state, world);
    let reach = if changes.reach || short {
        reach_of(world)
    } else {
        0.0
    };
    let mut round = RoundWorld {
        inner: world,
        reach,
        choosing: changes.side && state.side == 0,
        chosen: None,
    };
    let mut result = steering::classic_avoidance_pass(actor, state, absolute_ticks, &mut round);
    let chosen = round.chosen;
    // Only a refresh the pass ran is judged: a gated or cached tick wrote
    // nothing and the commands standing are the last refresh's.
    if state.next_refresh_tick == refresh_before {
        return result;
    }
    let counts = &world.runtime.relief_ai.steer_counts;
    bump(&counts.passes);
    if short {
        bump(&counts.reaches_where_short);
    }
    count_side(counts, chosen, state.side);
    let length = steering::classic_probe_length(state.lookahead) + reach;
    if changes.crawl
        && let Some(commands) = result.commands.as_mut()
        && commands.throttle == AVOIDANCE_CRAWL_THROTTLE
        && actor.mobility_class != AVOIDANCE_SUPPRESSED_MOBILITY_CLASS
        && actor.mobility_class != crate::mech::EMPLACEMENT_CLASS
    {
        // **The crawl**: kept where the straight probe meets the obstacle
        // within the turn the actor makes at its speed under the yaw the
        // pass wrote (the leg-yaw envelope's degrees a second at that
        // command, `0x1003AC4F`), and its reach; anywhere else lifted to the
        // normal throttle. An emplacement, which never drives, keeps the
        // recovered command.
        let radius = turning_radius(actor, commands.yaw);
        let ahead = (radius + reach).min(length);
        if blocks(world.probe(probe_at(0.0, ahead)), None) {
            bump(&counts.crawls_kept);
        } else {
            bump(&counts.crawls_lifted);
            commands.throttle = if actor.is_player_object {
                actor.player_normal_throttle
            } else {
                AI_FULL_THROTTLE
            };
        }
    }
    if changes.hold && !result.overrides_pursuit && state.side != 0 {
        // **The hand-back**: the pursuit would turn at the goal with the
        // obstacle still cached. Where the line toward the goal (round no
        // further than a right angle, to the goal or the probe's length) is
        // still blocked, the actor holds its course, going straight, until
        // the next refresh asks again.
        let toward = actor
            .bearing_error_degrees
            .clamp(-GOAL_PROBE_LIMIT_DEGREES, GOAL_PROBE_LIMIT_DEGREES);
        let ahead = length.min(goal.distance);
        if ahead > 0.0 && blocks(world.probe(probe_at(toward, ahead)), Some(goal.handle)) {
            bump(&counts.holds);
            result = Avoidance {
                overrides_pursuit: true,
                commands: Some(DriveCommands {
                    yaw: 0.0,
                    throttle: goal.straight_throttle,
                }),
            };
        } else {
            bump(&counts.hand_backs);
        }
    }
    result
}
