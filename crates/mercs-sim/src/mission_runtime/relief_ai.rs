//! **The AI over the ground relief** (wave 5, R8; the owner's T3 of
//! 2026-10-16: "(b) and it might require some improvements to the AI so that
//! it knows how to navigate those changes also. We'll keep this as an
//! enhanced-only change.").
//!
//! **Measured before it was built** (`mercs-app`'s `relief_ai` instruments,
//! eight maps, the flat floor, recipe 4 and recipe 5 at strength 20, all
//! else held still). Two recovered rules meet the relief recipe 5 lays inside
//! the play area (ADR 0048's recipe 5 section):
//!
//! - **The avoidance probe runs level from the actor's feet**
//!   (`0x1006484C`), and a hit on ground it may walk over **stops the pass**
//!   (the per-hit dismissal at `0x10064806`; `steering::classic_avoidance_pass`).
//!   On relief rising ahead it meets the slope first and stops there. **The
//!   measurement found no consequence**: every AI Mech sent on a forced leg
//!   to its farthest nav marker walked the same path to the metre, arrived
//!   at the same tick and stalled and touched the world as often on recipe 5
//!   as on the flat floor (the relief is under the walkable 40° everywhere).
//!   So it is counted ([`MissionRuntime::note_probe_on_relief`]) and left as
//!   recovered.
//! - **Enhanced holds fire while the world is in the way** (ADR 0035), and a
//!   ridge between an actor and its target is the world. The recovered
//!   manoeuvres choose a standoff and a sector and never a sight line, so an
//!   actor holds behind a crest for as long as its manoeuvre lasts. **This is
//!   what the measurement found**: with the player advancing on `sig2scn1`,
//!   the relief held 52% of the AI's granted shots, in runs of 14 s and one
//!   still held at 64 s; on `lut1scn1` 20%, `out1scn1` 6%, `rog1scn1` 10%.
//!
//! [`ReliefAi::Aware`], the Enhanced rule, changes only the second: an actor
//! in `attack` whose fire the relief has held for [`REGAIN_TICKS`] in a row
//! is sent to close on its target ([`MissionRuntime::ai_fire_gate`]) through
//! the recovered selector's own door, its close arm (2), not by a new
//! manoeuvre. Every `classic_*` function is untouched. [`ReliefAi::Recovered`],
//! Classic's and every harness's, counts and changes nothing.

use mercs_maths::Maths;
use std::cell::Cell;

use super::{MissionRuntime, TargetHandle};

/// **What the AI does about the ground relief** (`Rules::relief_ai`, `RULE`
/// version 29, placeholder).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ReliefAi {
    /// The recovered rules as they are: a crest holds an attacking actor's
    /// fire for as long as its manoeuvre lasts. Classic's, and every
    /// recording's made before the rule.
    #[default]
    Recovered,
    /// Fire the relief has held for [`REGAIN_TICKS`] sends an attacking
    /// actor to close on its target.
    Aware,
}

/// **How long the relief may hold an attacking actor's fire before it
/// closes**: two seconds of held opportunities in a row (362 ticks at
/// 181 Hz), past the recovered firing cadence's longest gap.
pub const REGAIN_TICKS: i32 = 362;

/// The recovered selector's close arm: run at the target to 55 m and give up
/// inside a speed-scaled range (`manoeuvre::standoff`'s arms 2 and 3).
pub const CLOSE_ARM: i32 = 2;

/// **The counts the rule is measured by** (the brief's "count decisions,
/// hold all else still"). Diagnostics only: nothing reads them back.
#[derive(Debug, Default)]
pub struct ReliefAiCounts {
    /// AI fire decisions the recovered cadence granted.
    pub fire_opportunities: u64,
    /// Of those, the ones the world's line held (ADR 0035).
    pub held_by_world: u64,
    /// Of those, the ones a relief tile held.
    pub held_by_relief: u64,
    /// Relief tiles an avoidance probe met on ground the actor may walk
    /// over: the recovered pass stops on the nearest such hit.
    pub probes_stopped_by_relief: Cell<u64>,
    /// Attacking actors sent to close by the rule.
    pub closes_requested: u64,
    /// Runs of fire held by the relief that ended (an actor's held
    /// opportunities in a row, ended by a clear one or by the rule's close),
    /// and of them the ones of [`REGAIN_TICKS`] or more; and the longest, in
    /// ticks. A run still open at the end is
    /// [`ReliefAiState::longest_open_hold`]'s.
    pub relief_holds_ended: u64,
    pub relief_holds_long: u64,
    pub longest_relief_hold: i32,
}

/// **How an avoidance probe meets a slope** (L10; the owner's Q10 of stage
/// 6: "Sgt Unther (Dead-Eye) gets stuck on some of the geometry on tra3
/// along the way to Nav Alpha, so we'll likely either want to correct his
/// routing there or smooth that edge").
///
/// **What it answers, measured** (`docs/world-assets/geometric-rollout.md`,
/// *L10*; the owner's flight replayed): the recovered probe runs level from
/// the actor's feet (`0x1006484C`), so an actor climbing a walkable face
/// meets that face first, a hit the recovered dismissal accepts
/// (`0x10064806`), and the pass stops there: a wall past 45 degrees further
/// up the same slope is never probed, and the actor presses into it at full
/// throttle. Dead-Eye did, against `TLADUNI`'s 47.3 degree face, whose
/// remade surface stops a Mech as the archive's does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AiProbe {
    /// The recovered probe: level, at the actor's own height. Classic's and
    /// every recording's made before the rule.
    #[default]
    Level,
    /// The recovered probe first; where its nearest hit is ground the actor
    /// may walk over (where the recovered pass stops), a second ray along
    /// the ground underfoot, raised [`GROUND_PROBE_LIFT`] over the actor's
    /// feet and tilted by the grade it stands on (held to the walkable 40
    /// degrees), so the slope lies along it and a face steeper than the slope
    /// rises into it; its nearest scenery face the recovered dismissal does
    /// not accept is the hit the pass steers by. Anywhere else the recovered
    /// probe's answer stands.
    Ground,
}

/// How far over its feet a ground-following probe starts: two metres.
pub const GROUND_PROBE_LIFT: f32 = 200.0;
/// Across how much ground about the actor the grade underfoot is read:
/// five metres, a Mech's stride.
pub const GROUND_PROBE_GRADE_SPAN: f32 = 500.0;

/// **One avoidance probe as the pass saw it** (R10's instrument): who cast
/// it, from where to where in plan, the recovered level cast's nearest hit
/// and the hit the pass was handed (L10's ground ray's, where it replaced
/// it). Recorded only while [`ReliefAiState::probe_trace`] is `Some`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ProbeTrace {
    pub tick: i32,
    /// The AI actor, or the pilot whose autopilot probed.
    pub prober: super::Who,
    pub from: (f32, f32),
    pub to: (f32, f32),
    /// The prober's height, the level cast's.
    pub height: f32,
    pub level: Option<super::BlockingObject>,
    pub handed: Option<super::BlockingObject>,
}

/// The rule, its counts and each actor's run of held fire.
#[derive(Debug, Default)]
pub struct ReliefAiState {
    pub rule: ReliefAi,
    /// L10: how the avoidance probe meets a slope.
    pub probe: AiProbe,
    pub counts: ReliefAiCounts,
    /// R10: how the AI steers round an obstacle
    /// ([`super::steer_round::AiSteering`]), and that rule's decisions
    /// counted.
    pub steering: super::steer_round::AiSteering,
    pub steer_counts: super::steer_round::SteerCounts,
    /// R11: which side of a new obstacle the recovered pass turns to
    /// ([`super::steer_round::ObstacleSide`]; [`super::steer_round::AiSteering::Round`]
    /// takes the clear side itself and does not read it).
    pub obstacle_side: super::steer_round::ObstacleSide,
    /// R11: whether the recovered pass holds its course while its goal is
    /// behind the obstacle, and how far its probes reach
    /// ([`super::steer_round::AiHold`], [`super::steer_round::AiReach`]; the
    /// round rule does both itself).
    pub hold: super::steer_round::AiHold,
    pub reach: super::steer_round::AiReach,
    /// **R10's probe trace**, a diagnostic: `None` (every flight and
    /// harness) records nothing; `Some` collects every probe cast until the
    /// caller drains it.
    pub probe_trace: Option<std::cell::RefCell<Vec<ProbeTrace>>>,
    /// The tick each AI actor's current run of fire held by the relief
    /// began, by AI index.
    held_since: Vec<Option<i32>>,
    /// **Each AI actor's trigger, counted by what decided it** (item 27's
    /// instrument): `None` (every flight and harness) counts nothing; `Some`
    /// keeps one [`FireGateTrace`] an AI index. Nothing reads it back.
    pub fire_trace: Option<Vec<FireGateTrace>>,
}

/// **One AI actor's trigger, counted by what decided it**, over the ticks a
/// firing state asked the gate ([`MissionRuntime::ai_fire_gate`]): the
/// recovered cadence's schedule and draw, the aim windows, the line of fire
/// and the weapon selection. A diagnostic only.
#[derive(Debug, Clone, Copy, Default)]
pub struct FireGateTrace {
    /// Ticks the gate was asked.
    pub asked: u64,
    /// Of those, the first decision being scheduled (entering the state).
    pub scheduled: u64,
    /// Of those, the decision not yet due.
    pub not_due: u64,
    /// Of those, a draw taken and not zero.
    pub draw_refused: u64,
    /// A zero draw with the bearing outside its window.
    pub bearing_out: u64,
    /// A zero draw inside the bearing with the elevation outside its window.
    pub elevation_out: u64,
    /// The recovered decision granted the shot.
    pub granted: u64,
    /// Of those, held by the world's line (ADR 0035), and by a relief tile.
    pub held_by_world: u64,
    pub held_by_relief: u64,
    /// Passed the gate.
    pub passed: u64,
    /// Passed, and the weapon selection found nothing to fire.
    pub weapon_held: u64,
    /// The last collider that held the line, by scenery index.
    pub last_blocker: Option<usize>,
    /// The last bearing and elevation errors the windows were read against.
    pub last_bearing: f32,
    pub last_elevation: f32,
}

impl ReliefAiState {
    /// The longest run of fire held by the relief still open at `tick`.
    #[must_use]
    pub fn longest_open_hold(&self, tick: i32) -> i32 {
        self.open_holds(tick)
            .map(|(_, ticks)| ticks)
            .max()
            .unwrap_or(0)
    }

    /// Every run of fire held by the relief still open at `tick`, as `(AI
    /// index, ticks)`.
    pub fn open_holds(&self, tick: i32) -> impl Iterator<Item = (usize, i32)> + '_ {
        self.held_since
            .iter()
            .enumerate()
            .filter_map(move |(index, since)| since.map(|since| (index, tick - since)))
    }
}

impl MissionRuntime {
    /// **An AI actor's trigger**: the recovered decision, then the line of
    /// fire, exactly as `fire_decision(..) && !line_of_fire_blocked(..)`
    /// asked it, with the draws taken in the same order; counted, and under
    /// [`ReliefAi::Aware`] an attacking actor whose fire the relief has held
    /// for [`REGAIN_TICKS`] is sent to close.
    pub(super) fn ai_fire_gate(
        &mut self,
        index: usize,
        aimed: f32,
        elevated: f32,
        target: TargetHandle,
    ) -> bool {
        self.trace_fire(index, |t| {
            t.asked += 1;
            t.last_bearing = aimed;
            t.last_elevation = elevated;
        });
        if !self.fire_decision(index, aimed, elevated) {
            return false;
        }
        self.relief_ai.counts.fire_opportunities += 1;
        let blocked = self.line_of_fire_blocked(index, target);
        // What held it, asked again only when something did: the same cast,
        // its relief already built.
        let blocker = if blocked {
            self.line_of_fire_ends(index, target)
                .and_then(|(from, aim_at)| {
                    let storeys = self.is_hired_fighter(index);
                    self.line_of_fire_blocker(from, aim_at, target, storeys)
                })
        } else {
            None
        };
        let by_relief = blocker
            .is_some_and(|blocker| self.relief.as_ref().is_some_and(|r| r.is_relief(blocker)));
        if blocked {
            self.relief_ai.counts.held_by_world += 1;
        }
        if by_relief {
            self.relief_ai.counts.held_by_relief += 1;
        }
        self.trace_fire(index, |t| {
            t.granted += 1;
            if blocked {
                t.held_by_world += 1;
                t.last_blocker = blocker;
            } else {
                t.passed += 1;
            }
            if by_relief {
                t.held_by_relief += 1;
            }
        });
        self.track_relief_hold(index, by_relief);
        !blocked
    }

    /// Count into AI actor `index`'s [`FireGateTrace`], where the instrument
    /// is on.
    pub(super) fn trace_fire(&mut self, index: usize, count: impl FnOnce(&mut FireGateTrace)) {
        if let Some(traces) = self.relief_ai.fire_trace.as_mut() {
            if traces.len() <= index {
                traces.resize(index + 1, FireGateTrace::default());
            }
            count(&mut traces[index]);
        }
    }

    /// Each actor's run of fire held by the relief, and the close the rule
    /// sends an attacking actor on once the run reaches [`REGAIN_TICKS`].
    fn track_relief_hold(&mut self, index: usize, by_relief: bool) {
        let tick = self.tick;
        let held = &mut self.relief_ai.held_since;
        if held.len() <= index {
            held.resize(index + 1, None);
        }
        if !by_relief {
            if let Some(since) = held[index].take() {
                let counts = &mut self.relief_ai.counts;
                counts.relief_holds_ended += 1;
                counts.relief_holds_long += u64::from(tick - since >= REGAIN_TICKS);
                counts.longest_relief_hold = counts.longest_relief_hold.max(tick - since);
            }
            return;
        }
        let since = *held[index].get_or_insert(tick);
        if self.relief_ai.rule != ReliefAi::Aware
            || tick - since < REGAIN_TICKS
            || self.ai[index].rules.state != crate::ai::AiState::Attack as i16
        {
            return;
        }
        held[index] = None;
        let counts = &mut self.relief_ai.counts;
        counts.relief_holds_ended += 1;
        counts.relief_holds_long += 1;
        counts.longest_relief_hold = counts.longest_relief_hold.max(tick - since);
        // Through the recovered selector's own door: the running arm ends
        // as a deadline would end it, and the request replaces the next
        // draw, as manoeuvre 9's queued jump does.
        if self.ai[index].manoeuvre.running() {
            self.tear_down_manoeuvre(index, false);
        }
        self.ai[index].manoeuvre.request = CLOSE_ARM;
        self.relief_ai.counts.closes_requested += 1;
    }

    /// **The heights the ground-following ray runs between**
    /// ([`AiProbe::Ground`]), from the actor's feet at `height` from `from`
    /// to `to` in plan: [`GROUND_PROBE_LIFT`] over them at `from`, rising or
    /// falling by the grade of the ground the actor stands on, read across
    /// [`GROUND_PROBE_GRADE_SPAN`] about it along the ray's line and held
    /// within the walkable 40 degrees. **The ground underfoot, not ahead**:
    /// a grade read ahead would climb a building's roof or a wall's top and
    /// tilt the ray over the very thing it should meet; a support higher
    /// than a walkable rise across the span is not ground (the reads stop
    /// under it).
    pub(super) fn probe_heights(
        &self,
        from: (f32, f32),
        to: (f32, f32),
        height: f32,
    ) -> (f32, f32) {
        let (dx, dz) = (to.0 - from.0, to.1 - from.1);
        let length = dx.hypotenuse(dz);
        let start = height + GROUND_PROBE_LIFT;
        if length <= 0.0 {
            return (start, start);
        }
        let walkable = 40.0f32.to_radians().tangent();
        let half = GROUND_PROBE_GRADE_SPAN * 0.5;
        let (ux, uz) = (dx / length, dz / length);
        let ceiling = height + half * walkable + 1.0;
        let ahead = self
            .support
            .height_below(from.0 + ux * half, from.1 + uz * half, ceiling);
        let behind = self
            .support
            .height_below(from.0 - ux * half, from.1 - uz * half, ceiling);
        let grade = ((ahead - behind) / GROUND_PROBE_GRADE_SPAN).clamp(-walkable, walkable);
        (start, start + grade * length)
    }

    /// **Count an avoidance probe's hit** on a relief tile the recovered
    /// dismissal accepts (ground the actor may walk over), which stops the
    /// pass as it does on an authored sheet. Counted under either rule and
    /// changing nothing: the measurement found the stop costs nothing on
    /// relief held under the walkable 40° (the module's documentation).
    pub(super) fn note_probe_on_relief(&self, on_relief: bool, dismissed: bool) {
        if on_relief && dismissed {
            let counts = &self.relief_ai.counts;
            counts
                .probes_stopped_by_relief
                .set(counts.probes_stopped_by_relief.get() + 1);
        }
    }
}

impl super::ActorObstacles<'_> {
    /// **[`AiProbe::Ground`]'s second ray** (L10): `level` is the recovered
    /// probe's answer from `from` to `to` at the actor's feet, `height`.
    /// Under the rule, and only where that answer is ground the actor may
    /// walk over (where the recovered pass stops), the ray along the ground
    /// underfoot ([`MissionRuntime::probe_heights`]) is cast against the
    /// scenery, the same test a shot and the level probe take, and its
    /// nearest face the recovered dismissal does not accept is the hit;
    /// with none, `level` stands. Anything else is `level` as it is.
    pub(super) fn ground_probe(
        &self,
        level: Option<super::BlockingObject>,
        from: (f32, f32),
        to: (f32, f32),
        height: f32,
        heading_degrees: f32,
    ) -> Option<super::BlockingObject> {
        let handed = self.ground_probe_answer(level, from, to, height, heading_degrees);
        if let Some(trace) = &self.runtime.relief_ai.probe_trace {
            trace.borrow_mut().push(ProbeTrace {
                tick: self.runtime.tick,
                prober: self.index,
                from,
                to,
                height,
                level,
                handed,
            });
        }
        handed
    }

    fn ground_probe_answer(
        &self,
        level: Option<super::BlockingObject>,
        from: (f32, f32),
        to: (f32, f32),
        height: f32,
        heading_degrees: f32,
    ) -> Option<super::BlockingObject> {
        // R10: under Enhanced's steering the ray runs where the level cast
        // met nothing at all, too: measured climbing tra3's dune, the
        // level cast from the feet met nothing ahead where the ray found
        // the wall at 49 m (`steer_round`).
        let unseen = level.is_none()
            && self.runtime.relief_ai.steering == super::steer_round::AiSteering::Round;
        if self.runtime.relief_ai.probe != AiProbe::Ground
            || !(unseen || level.is_some_and(|hit| hit.dismissed))
        {
            return level;
        }
        let (from_y, to_y) = self.runtime.probe_heights(from, to, height);
        let from3 = super::Vector3 {
            x: from.0,
            y: from_y,
            z: from.1,
        };
        let to3 = super::Vector3 {
            x: to.0,
            y: to_y,
            z: to.1,
        };
        let mut nearest: Option<(f32, super::BlockingObject)> = None;
        for index in self
            .runtime
            .scenery_index
            .candidates(from3, to3, self.runtime.scenery.len())
        {
            // A piece drawn open as Classic's AI probes it (`RULE` 132).
            let collider = &self.probed(index);
            let Some(hit) = crate::projectiles::segment_hit_indexed(
                from3,
                to3,
                collider,
                &self.runtime.scenery_polygons,
                &self.runtime.scenery_grids,
            ) else {
                continue;
            };
            if self.dismisses(collider, &hit) || nearest.is_some_and(|(d, _)| d <= hit.distance) {
                continue;
            }
            let at = (
                (collider.min.x + collider.max.x) * 0.5,
                (collider.min.z + collider.max.z) * 0.5,
            );
            nearest = Some((
                hit.distance,
                super::BlockingObject {
                    id: super::SCENERY_TARGET_BASE + index as u32,
                    relative_bearing_degrees: crate::steering::classic_signed_angle(
                        (at.0 - from.0).arctangent2(at.1 - from.1).to_degrees() - heading_degrees,
                    ),
                    dismissed: false,
                },
            ));
        }
        nearest.map(|(_, blocking)| blocking).or(level)
    }
}
