//! **A slow walk-off is pushed out from the wall it left** (Enhanced,
//! `RULE` version 93, ADR 0128; the owner, 2026-11-02).
//!
//! **What both original builds do.** [`crate::walk_off`] and the support's
//! own rule: the update a supported actor's ground drops away under its step
//! (more than [`crate::movement::GROUND_FOLLOW_BAND`], or a face steeper than
//! 45 degrees) it is unsupported, and
//! from the next update it falls by the map's gravity with its horizontal
//! velocity kept, the drive gated off. Nothing moves it away from the face.
//! So a slow walk-off falls almost straight down the face of the building or
//! cliff it left: at a tenth of throttle off a 10 m ledge a Catapult's centre
//! lands 1 to 2 m past the face, its 6.4 m collision radius and its drawn
//! legs and body still in the wall.
//!
//! **The departure, Enhanced only.** Under [`WalkOffPush::Clear`], on the
//! update an actor walks off an edge, its horizontal velocity takes the
//! least outward addition that carries its collision radius clear of the
//! face by the update it lands, and nothing more: outward along the normal
//! of the edge it left, measured from the support it lost (a ring of the
//! support's heights at its collision radius, and the face's distance
//! behind it along that normal), the landing's update counted from the drop
//! and the map's gravity the same way the fall integrates it. A walk-off
//! whose own outward speed already carries it that far takes nothing, so
//! the push scales away to zero above that speed. The landing takes it back
//! out of the velocity (`MechState::walkoff_pushed`), so the actor lands at
//! the speed it walked off at. A face lower than the
//! actor's own vertical extent ([`least_drop`]) pushes nothing. A jump, a
//! flyer and a wreck let go are untouched.
//! [`WalkOffPush::Recovered`] is the original's drop (Classic, every
//! recording made before `RULE` version 93, `MERCS_WALKOFF_PUSH=recovered`).

use crate::movement::Vector3;
use mercs_maths::Maths;

/// Whether a walk-off is pushed out from the face it left.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum WalkOffPush {
    /// **Both original builds' drop**: the walk-off keeps the horizontal
    /// velocity it had, however slow.
    #[default]
    Recovered,
    /// **Enhanced's push**: the least outward speed that lands the actor's
    /// collision radius clear of the face.
    Clear,
}

/// **The lowest face a walk-off is pushed from**: the actor's own vertical
/// extent (`MGEO` field 0's, the swept query's measure of its height; a
/// Catapult's 654). Off a lower face the drawn Mech steps down with its legs
/// rather than falling past a wall, and the push such a short fall would need
/// to carry a collision radius clear in its few updates is a leap, not a
/// nudge (off a 1.5 m step, which the band catches half a metre down, a
/// Catapult's 640 in about sixty updates).
#[must_use]
pub fn least_drop(vertical_extent: f32) -> f32 {
    vertical_extent.max(crate::movement::GROUND_FOLLOW_BAND)
}

/// How many directions the ring around the drop asks the support in.
pub const RING_DIRECTIONS: usize = 16;

/// How many halvings place the face behind the drop along its normal.
pub const FACE_HALVINGS: usize = 12;

/// **The update a fall of `drop` lands on**, counted from the drop's own
/// update: the fall starts from rest and gains `gravity` a tick on each
/// update before it moves, so after `n` updates it has fallen
/// `gravity * n * (n + 1) / 2` (`movement::integrate_classic_axis` with the
/// position stepped by the updated velocity). `None` for no drop or no
/// gravity.
#[must_use]
pub fn landing_update(drop: f32, gravity: f32) -> Option<u32> {
    if drop <= 0.0 || gravity <= 0.0 || !drop.is_finite() || !gravity.is_finite() {
        return None;
    }
    let estimate = ((-1.0 + (1.0 + 8.0 * f64::from(drop) / f64::from(gravity)).sqrt()) / 2.0)
        .ceil()
        .max(1.0);
    let mut n = estimate as u32;
    let fallen = |n: u32| f64::from(gravity) * f64::from(n) * f64::from(n + 1) / 2.0;
    while n > 1 && fallen(n - 1) >= f64::from(drop) {
        n -= 1;
    }
    while fallen(n) < f64::from(drop) {
        n += 1;
    }
    Some(n)
}

/// **The edge an actor has just walked off**, from the support around it:
/// the outward normal of the face (horizontal, unit length, pointing away
/// from the top it left) and how far behind the actor's position the face
/// lies along it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Edge {
    pub normal_x: f32,
    pub normal_z: f32,
    pub behind: f32,
}

/// **Find the face an actor at `at` has just walked off**, asking `support`
/// (the integration's own query, `y` the actor's) in a ring of
/// [`RING_DIRECTIONS`] at `radius`. A height above the middle of the drop,
/// between `top` (what it stood on) and `low` (what is under it now), is the
/// top. The normal points away from the ring's top directions; the face is
/// placed behind the actor along it by halving. `None` when the ring finds
/// no top, or finds it all round.
pub fn find_edge<F>(at: Vector3, top: f32, low: f32, radius: f32, support: &mut F) -> Option<Edge>
where
    F: FnMut(Vector3) -> f32,
{
    if radius <= 0.0 || top <= low {
        return None;
    }
    let middle = low + (top - low) * 0.5;
    let mut is_top = |x: f32, z: f32| support(Vector3 { x, y: at.y, z }) > middle;
    let (mut sum_x, mut sum_z, mut tops) = (0.0f32, 0.0f32, 0usize);
    for k in 0..RING_DIRECTIONS {
        let angle = k as f32 * std::f32::consts::TAU / RING_DIRECTIONS as f32;
        let (dx, dz) = (angle.cosine(), angle.sine());
        if is_top(at.x + dx * radius, at.z + dz * radius) {
            sum_x += dx;
            sum_z += dz;
            tops += 1;
        }
    }
    let length = sum_x.hypotenuse(sum_z);
    if tops == 0 || tops == RING_DIRECTIONS || length < 1e-3 {
        return None;
    }
    let (normal_x, normal_z) = (-sum_x / length, -sum_z / length);
    // The face behind along the normal: the top at `radius` back, open
    // ground at the position itself. A corner whose top lies off the
    // normal's line is taken as the face at the position.
    let behind = if is_top(at.x - normal_x * radius, at.z - normal_z * radius) {
        let (mut open, mut solid) = (0.0f32, radius);
        for _ in 0..FACE_HALVINGS {
            let mid = (open + solid) * 0.5;
            if is_top(at.x - normal_x * mid, at.z - normal_z * mid) {
                solid = mid;
            } else {
                open = mid;
            }
        }
        (open + solid) * 0.5
    } else {
        0.0
    };
    Some(Edge {
        normal_x,
        normal_z,
        behind,
    })
}

/// **The outward speed a walk-off is given**, added to its horizontal
/// velocity `(velocity_x, velocity_z)` on its drop's update: the least that
/// carries its centre `radius` out from `edge`'s face by the update a fall
/// of `drop` under `gravity` lands on, less the outward speed it already
/// has; `None` when it needs none.
#[must_use]
pub fn push(
    edge: Edge,
    velocity_x: f32,
    velocity_z: f32,
    radius: f32,
    drop: f32,
    gravity: f32,
) -> Option<(f32, f32)> {
    let updates = landing_update(drop, gravity)?;
    let short = radius - edge.behind;
    if short <= 0.0 {
        return None;
    }
    let needed = short / updates as f32;
    let outward = velocity_x * edge.normal_x + velocity_z * edge.normal_z;
    let added = needed - outward;
    (added > 0.0).then_some((added * edge.normal_x, added * edge.normal_z))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_landing_update_is_the_fall_s_own_count() {
        // Fallen after n updates: g n (n + 1) / 2.
        let g = 0.03;
        let n = landing_update(1_000.0, g).unwrap();
        assert!(g * (n * (n + 1)) as f32 / 2.0 >= 1_000.0);
        assert!(g * ((n - 1) * n) as f32 / 2.0 < 1_000.0);
        assert_eq!(landing_update(0.0, g), None);
        assert_eq!(landing_update(10.0, 0.0), None);
        assert_eq!(landing_update(0.01, g), Some(1));
    }

    #[test]
    fn the_edge_is_the_face_s_normal_and_distance() {
        // A top for z < 0 at 1,000; open ground beyond. The actor 37 past.
        let mut support = |at: Vector3| if at.z < 0.0 { 1_000.0 } else { 0.0 };
        let at = Vector3 {
            x: 5.0,
            y: 1_000.0,
            z: 37.0,
        };
        let edge = find_edge(at, 1_000.0, 0.0, 640.0, &mut support).unwrap();
        assert!(edge.normal_z > 0.99, "{edge:?}");
        assert!((edge.behind - 37.0).abs() < 0.5, "{edge:?}");
        // A diagonal face, the top where x + z < 0.
        let mut diagonal = |at: Vector3| if at.x + at.z < 0.0 { 1_000.0 } else { 0.0 };
        let at = Vector3 {
            x: 10.0,
            y: 1_000.0,
            z: 10.0,
        };
        let edge = find_edge(at, 1_000.0, 0.0, 640.0, &mut diagonal).unwrap();
        let half = std::f32::consts::FRAC_1_SQRT_2;
        assert!((edge.normal_x - half).abs() < 0.05, "{edge:?}");
        assert!((edge.normal_z - half).abs() < 0.05, "{edge:?}");
        assert!((edge.behind - 20.0 * half).abs() < 1.0, "{edge:?}");
        // No top anywhere, or top all round: no edge.
        assert_eq!(find_edge(at, 1_000.0, 0.0, 640.0, &mut |_| 0.0), None);
        assert_eq!(find_edge(at, 1_000.0, 0.0, 640.0, &mut |_| 1_000.0), None);
    }

    #[test]
    fn the_push_is_what_the_walk_lacks_and_nothing_above_it() {
        let edge = Edge {
            normal_x: 0.0,
            normal_z: 1.0,
            behind: 40.0,
        };
        let g = 0.03;
        let n = landing_update(1_000.0, g).unwrap() as f32;
        let (x, z) = push(edge, 0.0, 0.5, 640.0, 1_000.0, g).unwrap();
        assert_eq!(x, 0.0);
        assert!(((0.5 + z) * n + 40.0 - 640.0).abs() < 1e-2, "{z}");
        // Fast enough already: nothing.
        assert_eq!(push(edge, 0.0, 600.0 / n + 0.01, 640.0, 1_000.0, g), None);
        // Already clear: nothing.
        let clear = Edge {
            behind: 700.0,
            ..edge
        };
        assert_eq!(push(clear, 0.0, 0.0, 640.0, 1_000.0, g), None);
    }
}
