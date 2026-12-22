//! **An AI Mech keeps off the path of a ground vehicle it is destroying**
//! (both presets, `RULE` version 116, ADR 0237; the owner's checklist of
//! 2026-12-06, of `tra3scn1`: "ensuring that Dead-Eye keeps a minimum
//! distance away from the path the trucks are moving on so that he doesn't
//! comedically trample and walk on top of the trucks as he's destroying
//! them, which he currently usually does", and "Dead-eye's standoff from the
//! trucks can be an enhanced and classic fix").
//!
//! **The fault.** `tra3scn1`'s Dead-Eye is told to destroy six hover trucks,
//! statics carried along a road by path tasks. The combat manoeuvre layer
//! picks where he stands: arm 0 closes to its standoff, and once the target
//! is inside 4,500 units it asks for manoeuvre 10, the unstick
//! (`0x100636B6`, [`crate::manoeuvre::ARM0_REQUEST_DISTANCE`]), which runs
//! flat out at the target with avoidance off. A truck is one box 4.56 m
//! high, under the 6.54 m a Catapult's swept segment is lifted, so the box
//! is never a wall and its top is support: he charged each truck and walked
//! onto it (in his flight 30.7 of 47 s in the unstick, 5.25 s standing on a
//! live truck, 0.7 m from one's centre at the closest). The request is the
//! recovered one, wired on 2026-09-18 because without it he stood still
//! inside his standoff while a truck drove past behind his torso (an AI Mech
//! that is not moving cannot turn, `0x1003AC7E`).
//!
//! **The departure, both columns.** Under [`PathKeepOff::Beside`] an AI
//! Mech (class 1, a Mech's manoeuvre table) whose working target is a
//! static carried by a path task that keeps near the ground
//! ([`on_the_ground`]: every point of its path under [`GROUND_HEIGHT`] over
//! the floor plane; `wol1scn1`'s flying target is not one):
//!
//! - arm 0 writes **no unstick request** for it, and
//! - **its legs are given a place beside the path** ([`place`]): a point
//!   [`PLACE_MARGIN`] beyond the keep-off distance ([`KEEP_OFF`], 30 m; the
//!   runtime's `path_keep_off_distance`, which a flight's lever may change)
//!   from the line the vehicle drives along ([`course`]), **on the Mech's own
//!   side of it**, [`LEAD`] ahead of the vehicle, so he walks abreast of it
//!   and never stands on its line, crosses it or follows a vehicle along it.
//!   The legs drive at the place whatever arm runs (but a holding arm, which
//!   writes no drive, and the suicide run), at a throttle that tapers to
//!   [`PLACE_STANDOFF`] and never wide open; **the torso keeps tracking and
//!   firing** at the vehicle (`aim_and_fire` measures its window against the
//!   torso). The place moves with the vehicle, so the Mech keeps walking,
//!   and a walking Mech turns: a vehicle passing him is turned after and
//!   kept in the torso's reach, which is what the 2026-09-18 request was
//!   for.
//!
//! A destroyed vehicle is no longer a target: its wreck's place is ordinary
//! ground (its box is unlinked, `RULE` 55). [`PathKeepOff::Charges`] is the
//! rule before: every recording made before `RULE` version 116 and
//! `MERCS_PATH_KEEP_OFF=charge`.

use crate::path_motion::MovingPlacement;
use mercs_maths::Maths;

/// Whether an AI Mech keeps off the path of a ground vehicle it attacks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PathKeepOff {
    /// The rule before `RULE` version 116: arm 0 asks for the unstick inside
    /// 4,500 units and the charge runs at the vehicle. Every recording made
    /// before 116; the default of a runtime built without a ruleset.
    #[default]
    Charges,
    /// The departure, both columns: no charge, and the legs walk to a place
    /// beside the path.
    Beside,
}

/// **The keep-off distance**, world units (30 m): the least distance from
/// the vehicle's line the place stands at, and so the least the Mech walks
/// to. A truck's box is 3.5 m to its side and a Catapult's reach 6.4 m: box
/// contact is about 10 m across.
pub const KEEP_OFF: f32 = 3_000.0;

/// **How far beyond the keep-off the place stands** (10 m): the reach
/// within which the legs' throttle reads arrival ([`PLACE_STANDOFF`]) and
/// the swing of a walking Mech's turn when the place falls behind him, so a
/// Mech about its place is still outside the keep-off.
pub const PLACE_MARGIN: f32 = 1_000.0;

/// **The standoff the legs' throttle tapers to at the place** (5 m): the
/// throttle rule's approach inside twice it and nothing inside it.
pub const PLACE_STANDOFF: f32 = 500.0;

/// **How far ahead of the vehicle along its course the place stands**
/// (15 m): a little ahead, so a Mech keeping pace walks with the vehicle in
/// front of his shoulder rather than square to it.
pub const LEAD: f32 = 1_500.0;

/// **How far beyond the place's own distance from the line the legs walk
/// to it without the avoidance pass** (20 m; 60 m from the line with the
/// keep-off at 30 m): nearer the road the pass's detours round the vehicles
/// and the actors about them can swing a Mech back across it; farther out
/// it steps round what stands in the way.
pub const NEAR_MARGIN: f32 = 2_000.0;

/// **The height under which a path keeps to the ground**, world units over
/// the floor plane (50 m): `tra3scn1`'s trucks and `bet2scn1`'s cars run on
/// it; `wol1scn1`'s target flies at 60 m and more.
pub const GROUND_HEIGHT: f64 = 5_000.0;

/// **Whether `task`'s path keeps near the ground**: it has points, and
/// every one of them stands under [`GROUND_HEIGHT`] over the floor plane
/// where the placement puts it (authored, before any lift or rest).
#[must_use]
pub fn on_the_ground(task: &MovingPlacement) -> bool {
    let points = task.motion.points();
    !points.is_empty()
        && points
            .iter()
            .all(|point| task.placed_point(point.position)[1] < GROUND_HEIGHT)
}

/// **The unit direction across the ground the vehicle drives along now**:
/// the segment its last tick was on, as the placement puts its two points
/// (`x`, `z`); a segment with no length across the ground (a hold, a climb)
/// gives way to the next one that has, then to the last before it. `None`
/// for a path with no such segment: it does not drive.
#[must_use]
pub fn course(task: &MovingPlacement) -> Option<[f32; 2]> {
    let points = task.motion.points();
    let count = points.len();
    if count < 2 {
        return None;
    }
    let now = task
        .motion
        .progress()
        .map_or(0, |(segment, _)| segment)
        .min(count - 2);
    let along = |segment: usize| {
        let a = task.placed_point(points[segment].position);
        let b = task.placed_point(points[segment + 1].position);
        let (dx, dz) = (b[0] - a[0], b[2] - a[2]);
        let length = dx.hypotenuse(dz);
        (length > 1.0).then(|| [(dx / length) as f32, (dz / length) as f32])
    };
    (now..count - 1).chain((0..now).rev()).find_map(along)
}

/// **The place beside the path**: from the vehicle at `vehicle` (`x`, `z`)
/// driving along `course` (a unit vector), [`LEAD`] ahead of it and
/// `keep_off + PLACE_MARGIN` to the side of its line that `mech` stands on
/// (the left, as `course` turns, for a Mech exactly on the line).
#[must_use]
pub fn place(vehicle: [f32; 2], course: [f32; 2], mech: [f32; 2], keep_off: f32) -> [f32; 2] {
    let normal = [-course[1], course[0]];
    let offset = (mech[0] - vehicle[0]) * normal[0] + (mech[1] - vehicle[1]) * normal[1];
    let side = if offset < 0.0 { -1.0 } else { 1.0 };
    let lateral = side * (keep_off + PLACE_MARGIN);
    [
        vehicle[0] + course[0] * LEAD + normal[0] * lateral,
        vehicle[1] + course[1] * LEAD + normal[1] * lateral,
    ]
}

/// **How far `point` stands from the line through `vehicle` along
/// `course`**, across the ground.
#[must_use]
pub fn off_the_line(vehicle: [f32; 2], course: [f32; 2], point: [f32; 2]) -> f32 {
    ((point[0] - vehicle[0]) * -course[1] + (point[1] - vehicle[1]) * course[0]).abs()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// **The place is on the Mech's own side, beyond the keep-off, a little
    /// ahead**: a vehicle driving north (`+z`) at the origin.
    #[test]
    fn the_place_is_beside_the_line_on_the_mechs_side() {
        let north = [0.0, 1.0];
        for (mech, side) in [
            ([-5_000.0, -20_000.0], -1.0),
            ([-100.0, 30_000.0], -1.0),
            ([4_000.0, 0.0], 1.0),
            ([0.0, 9_000.0], -1.0),
        ] {
            let [x, z] = place([0.0, 0.0], north, mech, KEEP_OFF);
            assert_eq!(x, side * (KEEP_OFF + PLACE_MARGIN), "{mech:?}");
            assert_eq!(z, LEAD, "{mech:?}");
            assert!(off_the_line([0.0, 0.0], north, [x, z]) >= KEEP_OFF);
        }
        // Any course: the place's distance from the line is the keep-off
        // and the margin, and it is on the Mech's side.
        let course = [0.6, -0.8];
        let mech = [12_000.0, 7_000.0];
        let vehicle = [1_000.0, 2_000.0];
        let at = place(vehicle, course, mech, 4_000.0);
        let off = off_the_line(vehicle, course, at);
        assert!((off - (4_000.0 + PLACE_MARGIN)).abs() < 0.5, "{off}");
        let side = |p: [f32; 2]| (p[0] - vehicle[0]) * -course[1] + (p[1] - vehicle[1]) * course[0];
        assert!(side(at) * side(mech) > 0.0);
    }

    /// **A walk from the Mech to its place never crosses the line**: the
    /// place is on his side, so the segment between them stays there.
    #[test]
    fn the_walk_to_the_place_stays_on_the_mechs_side() {
        let course = [0.0, -1.0];
        let vehicle = [64_800.0, -100_000.0];
        for mech in [
            [64_700.0, -130_000.0],
            [62_900.0, -95_000.0],
            [66_000.0, -60_000.0],
        ] {
            let at = place(vehicle, course, mech, KEEP_OFF);
            let side =
                |p: [f32; 2]| (p[0] - vehicle[0]) * -course[1] + (p[1] - vehicle[1]) * course[0];
            for step in 0..=10 {
                let t = step as f32 / 10.0;
                let p = [
                    mech[0] + (at[0] - mech[0]) * t,
                    mech[1] + (at[1] - mech[1]) * t,
                ];
                assert!(side(p) * side(mech) > 0.0, "{mech:?} at {t}");
            }
        }
    }
}
