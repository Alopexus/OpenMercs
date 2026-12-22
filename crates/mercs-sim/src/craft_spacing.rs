//! **Craft of one flight keep their distance** (`RULE` version 145,
//! Enhanced's column, ADR 0288; a tester of `spa2scn1`: "the two mercenary
//! fighters do not respect each other's space").
//!
//! **What both builds do.** Nothing keeps two AI craft apart but the actor
//! sweep, which stops two collision spheres at touching and reflects them
//! (`docs/behavior/actor-collision.md`). An AI actor steers at its own
//! target with its own avoidance pass, which looks for scenery and actors
//! across its path, never for a craft flying beside it on the same course.
//! Measured on `spa2scn1` (the client's archive test
//! `spa2_fighters_spacing_diagnostic`, the player idle at his spawn), both
//! presets alike: the two fighters of `SPA2ENS4` wait on their circles
//! 120 m apart; released together at tick 22,600 they fly in `target` at
//! the one station, on courses 2 degrees apart, and close from 81 m to
//! 35 m in 40 s; then they fly abreast at 32 to 36 m between centres for
//! 45 s, their 15 m spheres touching (16 contact ticks in Classic, 29 in
//! Enhanced), and in `attack` they cross at the target as close as 30 m.
//! Their own drawn shapes overlap long before their spheres touch.
//!
//! **The departure, Enhanced's column** ([`CraftSpacing::Kept`]): once an
//! update, before any AI actor moves, every fighter
//! ([`crate::craft_patrol::is_fighter`]) an AI state runs is read where it
//! stands and as it moves. A pair of one group gives way when it is within
//! the reach ([`MARGIN`] times the distance) or its straight courses would
//! bring it there inside [`LOOKAHEAD_TICKS`] ([`closes_within`]). Of the two,
//! **one gives way**: never the one its orders hold still (no throttle: a
//! craft waiting, or circling on its patrol); the one on its attack run
//! ([`on_run`]) keeps it against one that is not; otherwise the later AI
//! slot gives way, a wingman to its leader. **Inside the reach the other
//! gives way too**, unless held or on its run. A craft giving way to several
//! gives way to the nearest. Giving way ([`steer`]) is a turn by the AI's own
//! yaw law, straight away from the other when it is abeam or behind, square
//! across the line between them when it is ahead, with the throttle eased to
//! [`EASED_THROTTLE`]; on the update's integration alone, so its state,
//! target and orders are untouched and it turns back to them the update the
//! other is clear. Nothing else of the AI moves; no Mech, ground vehicle,
//! DropShip or path task's craft. [`CraftSpacing::Off`] is both builds':
//! Classic's column and every recording made before version 145.

use crate::movement::Vector3;
use mercs_maths::Maths;

/// **Whether craft of one flight keep their distance** (`RULE` version
/// 145).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CraftSpacing {
    /// Both builds: nothing but the collision sweep keeps them apart.
    /// Classic's column and every recording made before version 145.
    #[default]
    Off,
    /// A fighter gives way to another of its group within the distance:
    /// Enhanced's column.
    Kept,
}

impl CraftSpacing {
    /// Whether the craft give way.
    #[must_use]
    pub fn keeps(self) -> bool {
        self == Self::Kept
    }
}

/// **The spacing distance's stand-in**, in world units (100 a metre):
/// 60 m between centres, twice the 30 m at which `spa2scn1`'s fighters'
/// spheres touch, which leaves a clear sphere's width between them. The
/// session's lever `MERCS_CRAFT_SPACING_DISTANCE` (metres) sets another.
pub const DISTANCE: f32 = 6_000.0;

/// **How much wider than the distance a pair starts to give way**: a turn
/// takes time to move a craft (its yaw ramp, then its velocity half a second
/// behind its heading), so a pair that began at the distance itself dipped
/// up to 10 m inside it (measured on spa1, spa2, out2 and wol2); giving way
/// from a quarter wider holds it.
pub const MARGIN: f32 = 1.25;

/// The least spacing distance a lever may set: the touching distance of
/// two of the archive's largest fighters' spheres.
pub const DISTANCE_MINIMUM: f32 = 1_000.0;

/// The most a lever may set: 500 m.
pub const DISTANCE_MAXIMUM: f32 = 50_000.0;

/// **How far ahead a pair's courses are read**, in ticks (three seconds at
/// 181 a second): a pair whose straight courses, as they move now, would
/// bring them within the distance inside this time gives way now
/// ([`closes_within`]). Two craft meeting head on (spa2's fighters close at
/// up to 44 units a tick, 80 m/s) turn early enough; a craft's velocity
/// trails its heading by half a second (the drive's response) and its yaw
/// builds over its ramp, so one second was too short (measured on spa2).
pub const LOOKAHEAD_TICKS: f32 = 543.0;

/// **The throttle a craft giving way to one ahead of it is held to**, of
/// full: it drops back as it turns aside rather than turning about.
pub const EASED_THROTTLE: f32 = 0.5;

/// **An attack run**: the target within this many degrees of the nose...
pub const RUN_CONE_DEGREES: f32 = 30.0;

/// ...and within this plan distance, in world units (200 m): a stand-in,
/// near enough that a turn away would spoil the pass.
pub const RUN_RANGE: f32 = 20_000.0;

/// One craft as the rule reads it at the start of the AI's update.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Craft {
    /// Its AI slot.
    pub slot: usize,
    /// Its group: the flight.
    pub group: u8,
    pub position: Vector3,
    /// Its velocity, units a tick, for the closest approach.
    pub step: Vector3,
    pub heading_degrees: f32,
    /// Its orders give it no throttle: it cannot give way.
    pub held: bool,
    /// It is on its attack run ([`on_run`]).
    pub on_run: bool,
}

impl Craft {
    /// Its precedence: held, then on its run, then the rest.
    fn rank(&self) -> u8 {
        if self.held { 2 } else { u8::from(self.on_run) }
    }
}

/// **Whether a craft is on its attack run**: in `target` or `attack`, its
/// target within [`RUN_CONE_DEGREES`] of its nose and [`RUN_RANGE`] of it in
/// plan. `bearing_error` is the signed angle from its heading to the target.
#[must_use]
pub fn on_run(attacking: bool, plan_distance: f32, bearing_error: f32) -> bool {
    attacking && plan_distance <= RUN_RANGE && bearing_error.abs() <= RUN_CONE_DEGREES
}

/// **Whether a pair `apart` (the first's place less the second's) moving
/// at `relative` (the first's motion less the second's, units a tick) is
/// within `distance` now or will be inside [`LOOKAHEAD_TICKS`]**: their
/// closest approach on straight courses, no further ahead than that.
#[must_use]
pub fn closes_within(apart: Vector3, relative: Vector3, distance: f32) -> bool {
    let speed = relative.x * relative.x + relative.y * relative.y + relative.z * relative.z;
    let toward = -(relative.x * apart.x + relative.y * apart.y + relative.z * apart.z);
    let t = if speed > 0.0 {
        (toward / speed).clamp(0.0, LOOKAHEAD_TICKS)
    } else {
        0.0
    };
    let nearest = Vector3 {
        x: apart.x + relative.x * t,
        y: apart.y + relative.y * t,
        z: apart.z + relative.z * t,
    };
    length(nearest) < distance
}

fn sub(a: Vector3, b: Vector3) -> Vector3 {
    Vector3 {
        x: a.x - b.x,
        y: a.y - b.y,
        z: a.z - b.z,
    }
}

fn length(v: Vector3) -> f32 {
    (v.x * v.x + v.y * v.y + v.z * v.z).sqrt()
}

/// **Which craft give way this update, and to whom**: for each craft that
/// gives way, its slot and the slot of the nearest craft it gives way to,
/// with the distance between them. Pairs of one group alone; of a pair, one
/// gives way ([`Craft`]'s precedence, then the later slot), and inside the
/// distance itself the other too unless it is held or on its run; a pair
/// both held, neither.
#[must_use]
pub fn give_way(craft: &[Craft], distance: f32) -> Vec<(usize, usize, f32)> {
    let reach = distance * MARGIN;
    let mut yielding: Vec<(usize, usize, f32)> = Vec::new();
    for (i, a) in craft.iter().enumerate() {
        for b in &craft[i + 1..] {
            if a.group != b.group || (a.held && b.held) {
                continue;
            }
            let apart = sub(a.position, b.position);
            let d = length(apart);
            if !closes_within(apart, sub(a.step, b.step), reach) {
                continue;
            }
            let (keeper, giver) = match a.rank().cmp(&b.rank()) {
                std::cmp::Ordering::Greater => (a, b),
                std::cmp::Ordering::Less => (b, a),
                std::cmp::Ordering::Equal if a.slot < b.slot => (a, b),
                std::cmp::Ordering::Equal => (b, a),
            };
            let mut give = |giver: &Craft, keeper: &Craft| match yielding
                .iter_mut()
                .find(|(s, _, _)| *s == giver.slot)
            {
                Some(entry) if entry.2 <= d => {}
                Some(entry) => *entry = (giver.slot, keeper.slot, d),
                None => yielding.push((giver.slot, keeper.slot, d)),
            };
            give(giver, keeper);
            // **Inside the distance itself, the keeper gives way too**,
            // unless its orders hold it or it is on its run: the one giving
            // way cannot outrun a craft of its own speed turning into it.
            if d < reach && keeper.rank() == 0 {
                give(keeper, giver);
            }
        }
    }
    yielding.sort_unstable_by_key(|&(slot, _, _)| slot);
    yielding
}

/// **How a craft at `giver` gives way to `keeper`**: the bearing it turns
/// to, in the runtime's convention (degrees, `atan2(x, z)`), and whether it
/// eases its throttle to [`EASED_THROTTLE`]. With the other behind or
/// abeam, straight away from it in plan, at its orders' throttle; with the
/// other ahead (more than 90 degrees between the heading and straight away),
/// square across the line between them on the side nearer its heading, and
/// eased, so it passes behind rather than turning about.
#[must_use]
pub fn steer(giver: Vector3, keeper: Vector3, heading_degrees: f32) -> (f32, bool) {
    let away = away_bearing(giver, keeper, heading_degrees);
    let error = signed(away - heading_degrees);
    if error.abs() <= 90.0 {
        return (away, false);
    }
    let side = if error > 0.0 {
        away - 90.0
    } else {
        away + 90.0
    };
    (side.rem_euclid(360.0), true)
}

/// The signed angle in `-180..=180`.
fn signed(degrees: f32) -> f32 {
    let d = degrees.rem_euclid(360.0);
    if d > 180.0 { d - 360.0 } else { d }
}

/// **The bearing a craft at `giver` turns to, away from `keeper`**, in the
/// runtime's convention (degrees, `atan2(x, z)`): straight away in plan.
/// Two craft at one plan point: the giver turns to `heading` less 90
/// degrees.
#[must_use]
pub fn away_bearing(giver: Vector3, keeper: Vector3, heading_degrees: f32) -> f32 {
    let (x, z) = (giver.x - keeper.x, giver.z - keeper.z);
    if x == 0.0 && z == 0.0 {
        return (heading_degrees - 90.0).rem_euclid(360.0);
    }
    x.arctangent2(z).to_degrees().rem_euclid(360.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(x: f32, z: f32) -> Vector3 {
        Vector3 {
            x: 200_000.0 + x,
            y: 212_000.0,
            z: 100_000.0 + z,
        }
    }

    fn craft(slot: usize, position: Vector3, step: Vector3) -> Craft {
        Craft {
            slot,
            group: 4,
            position,
            step,
            heading_degrees: 0.0,
            held: false,
            on_run: false,
        }
    }

    const AHEAD: Vector3 = Vector3 {
        x: 0.0,
        y: 0.0,
        z: 22.0,
    };

    /// **Two abreast inside the distance: both give way**, each straight
    /// away from the other.
    #[test]
    fn two_abreast_inside_the_distance_both_give_way() {
        let pair = [
            craft(3, at(0.0, 0.0), AHEAD),
            craft(4, at(-3_500.0, 0.0), AHEAD),
        ];
        assert_eq!(
            give_way(&pair, DISTANCE),
            vec![(3, 4, 3_500.0), (4, 3, 3_500.0)]
        );
        let away = away_bearing(pair[1].position, pair[0].position, 0.0);
        assert!((away - 270.0).abs() < 0.01, "{away}");
        // Outside the reach (a quarter wider) and not closing, nothing.
        let apart = [pair[0], craft(4, at(-7_600.0, 0.0), AHEAD)];
        assert!(give_way(&apart, DISTANCE).is_empty());
    }

    /// **Closing, they give way earlier**: head on at 22 units a tick each,
    /// 13,000 apart, they meet inside three seconds; opening, never; on
    /// courses that pass 80 m apart, never.
    #[test]
    fn a_closing_pair_gives_way_early() {
        let back = Vector3 {
            x: 0.0,
            y: 0.0,
            z: -22.0,
        };
        let pair = [
            craft(3, at(0.0, 0.0), AHEAD),
            craft(4, at(0.0, 13_000.0), back),
        ];
        assert_eq!(give_way(&pair, DISTANCE).len(), 1);
        let opening = [
            craft(3, at(0.0, 0.0), back),
            craft(4, at(0.0, 13_000.0), AHEAD),
        ];
        assert!(give_way(&opening, DISTANCE).is_empty());
        let wide = [
            craft(3, at(0.0, 0.0), AHEAD),
            craft(4, at(8_000.0, 13_000.0), back),
        ];
        assert!(give_way(&wide, DISTANCE).is_empty());
        // Too far to meet inside the lookahead.
        let far = [
            craft(3, at(0.0, 0.0), AHEAD),
            craft(4, at(0.0, 40_000.0), back),
        ];
        assert!(give_way(&far, DISTANCE).is_empty());
    }

    /// **Precedence**: the held one never gives way, the one on its run
    /// keeps it, two held give way to nothing, and other groups are not
    /// the flight's.
    #[test]
    fn the_held_and_the_running_keep_their_course() {
        let mut leader = craft(3, at(0.0, 0.0), AHEAD);
        let wingman = craft(4, at(-3_000.0, 0.0), AHEAD);
        leader.held = true;
        assert_eq!(
            give_way(&[leader, wingman], DISTANCE),
            vec![(4, 3, 3_000.0)]
        );
        leader.held = false;
        let mut running = wingman;
        running.on_run = true;
        assert_eq!(
            give_way(&[leader, running], DISTANCE),
            vec![(3, 4, 3_000.0)]
        );
        let mut held = running;
        held.held = true;
        leader.held = true;
        assert!(give_way(&[leader, held], DISTANCE).is_empty());
        leader.held = false;
        let mut other = wingman;
        other.group = 5;
        assert!(give_way(&[leader, other], DISTANCE).is_empty());
    }

    /// **Of several, a craft gives way to the nearest.**
    #[test]
    fn of_several_the_nearest() {
        let three = [
            craft(1, at(0.0, 0.0), AHEAD),
            craft(2, at(0.0, 5_000.0), AHEAD),
            craft(3, at(2_000.0, 0.0), AHEAD),
        ];
        assert_eq!(
            give_way(&three, DISTANCE),
            vec![(1, 3, 2_000.0), (2, 1, 5_000.0), (3, 1, 2_000.0)]
        );
    }

    #[test]
    fn the_run_is_the_target_ahead_and_near() {
        assert!(on_run(true, 15_000.0, -20.0));
        assert!(!on_run(false, 15_000.0, 0.0));
        assert!(!on_run(true, 25_000.0, 0.0));
        assert!(!on_run(true, 15_000.0, 45.0));
    }

    #[test]
    fn two_at_one_point_turn_a_quarter() {
        let p = at(0.0, 0.0);
        assert_eq!(away_bearing(p, p, 10.0), 280.0);
    }
}

#[cfg(test)]
mod steer_tests {
    use super::*;

    fn at(x: f32, z: f32) -> Vector3 {
        Vector3 { x, y: 0.0, z }
    }

    /// **The other abeam or behind: straight away, the throttle kept; the
    /// other ahead: square across, eased.**
    #[test]
    fn behind_it_turns_aside_and_drops_back() {
        // Heading 0 (+z); the keeper abeam at -x: away is +x, 90 degrees.
        assert_eq!(steer(at(0.0, 0.0), at(-1.0, 0.0), 0.0), (90.0, false));
        // The keeper behind: away is ahead, 0 degrees.
        let (bearing, eased) = steer(at(0.0, 0.0), at(0.0, -1.0), 0.0);
        assert!(bearing.abs() < 1e-3 && !eased);
        // The keeper ahead and a little to -x: away is about 180, more
        // than 90 off the nose; square across on the nearer side, +x.
        let (bearing, eased) = steer(at(0.0, 0.0), at(-0.1, 1.0), 0.0);
        assert!(eased);
        assert!((bearing - 84.29).abs() < 0.1, "{bearing}");
        // And a little to +x: the other side.
        let (bearing, _) = steer(at(0.0, 0.0), at(0.1, 1.0), 0.0);
        assert!((bearing - 275.71).abs() < 0.1, "{bearing}");
    }
}

#[cfg(test)]
mod inside_tests {
    use super::*;

    fn craft(slot: usize, x: f32) -> Craft {
        Craft {
            slot,
            group: 1,
            position: Vector3 { x, y: 0.0, z: 0.0 },
            step: Vector3::default(),
            heading_degrees: 0.0,
            held: false,
            on_run: false,
        }
    }

    /// **Inside the reach both give way; closing on it from outside, the
    /// wingman alone; a leader on its run keeps it.**
    #[test]
    fn inside_the_reach_both_give_way() {
        let near = [craft(1, 0.0), craft(2, 5_000.0)];
        assert_eq!(
            give_way(&near, DISTANCE),
            vec![(1, 2, 5_000.0), (2, 1, 5_000.0)]
        );
        let mut running = near;
        running[0].on_run = true;
        assert_eq!(give_way(&running, DISTANCE), vec![(2, 1, 5_000.0)]);
        // Closing at 2 units a tick from 8,000: within the reach inside
        // the lookahead, not now.
        let mut closing = [craft(1, 0.0), craft(2, 8_000.0)];
        closing[1].step.x = -2.0;
        assert_eq!(give_way(&closing, DISTANCE), vec![(2, 1, 8_000.0)]);
    }
}
