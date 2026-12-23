//! Scenery between the pilot and the outside eye. Read only geometry
//! already present in the mission. No change to the simulation's contact set.
use super::Vec3;
use mercs_sim::{
    movement::Vector3,
    polygon_grid::PolygonGrids,
    projectiles::{Target, segment_hit_indexed},
};
use std::collections::BTreeSet;

/// **How narrow a thing the camera looks past**, units: a pole, a mast, a
/// lamp post, a trunk, no more than this across either way. It hides the
/// Mech for a moment and never fills the picture, so it does not shorten the
/// boom; a camera drawn in for every pole it swung past and out after it
/// pumped (`bet2scn1`'s masts, a metre across and 80 m tall).
const NARROW: f32 = 250.0;

/// How far across a piece of scenery that [`NARROW`] is, corner to corner;
/// `None` for a wider one.
fn narrow(target: &Target) -> Option<f32> {
    let (x, z) = (target.max.x - target.min.x, target.max.z - target.min.z);
    (x <= NARROW && z <= NARROW).then(|| x.hypot(z))
}

/// **One frame of the outside camera behind the pilot's aim**
/// (`Track::step_aim`) in the mission's world: its ground, and its scenery
/// as [`obstruction`] reads it. `at` is the Mech's eye point and `ray` its
/// aim, `ticks` since the camera's last frame.
pub(super) fn follow(
    track: &mut mercs_render::camera::Track,
    runtime: &mercs_sim::mission_runtime::MissionRuntime,
    at: Vec3,
    ray: Vec3,
    ticks: f32,
    orbit_per_tick: f32,
    previous_eye: Vec3,
) {
    track.step_aim(
        at,
        ray,
        ticks,
        orbit_per_tick,
        previous_eye,
        &|x, z, y| runtime.support.height_at(x, z, y),
        |a, b| {
            obstruction(
                a,
                b,
                &runtime.scenery,
                &runtime.scenery_removed,
                &runtime.scenery_polygons,
                &runtime.scenery_grids,
            )
        },
    );
}

/// **How far along the way from `at` to `eye` is clear of the scenery**, the
/// nearest hit; `None` with all of it clear. What encloses `at` is ignored,
/// and so is a [`narrow`] thing, unless the eye would stand in it or within
/// two metres behind it.
pub(super) fn obstruction(
    at: Vec3,
    eye: Vec3,
    scenery: &[Target],
    removed: &BTreeSet<usize>,
    polygons: &[[Vector3; 3]],
    grids: &PolygonGrids,
) -> Option<f32> {
    let point = |p: Vec3| Vector3 {
        x: p.x,
        y: p.y,
        z: p.z,
    };
    let (from, to) = (point(at), point(eye));
    let length = eye.minus(at).length();
    scenery
        .iter()
        .enumerate()
        .filter_map(|(i, target)| {
            // Reject distant buildings before the polygon and removal queries.
            if target.max.x < at.x.min(eye.x)
                || target.min.x > at.x.max(eye.x)
                || target.max.z < at.z.min(eye.z)
                || target.min.z > at.z.max(eye.z)
                || target.max.y < at.y.min(eye.y)
                || target.min.y > at.y.max(eye.y)
                || removed.contains(&i)
            {
                return None;
            }
            let hit = segment_hit_indexed(from, to, target, polygons, grids)?;
            // Ignore boxes already enclosing the subject.
            let past = length - hit.distance;
            (hit.distance > 0.0 && narrow(target).is_none_or(|across| past < across + 200.0))
                .then_some(hit.distance)
        })
        .min_by(f32::total_cmp)
}

/// Whether any scenery stands between the subject `at` and the `eye`.
#[cfg(test)]
pub(super) fn behind_scenery(
    runtime: &mercs_sim::mission_runtime::MissionRuntime,
    at: Vec3,
    eye: Vec3,
) -> bool {
    obstruction(
        at,
        eye,
        &runtime.scenery,
        &runtime.scenery_removed,
        &runtime.scenery_polygons,
        &runtime.scenery_grids,
    )
    .is_some()
}

/// What the boom from `at` through the `eye` meets first, past where the eye
/// stands: its place in the scenery, its size and how far it is.
#[cfg(test)]
pub(super) fn met(
    runtime: &mercs_sim::mission_runtime::MissionRuntime,
    at: Vec3,
    eye: Vec3,
    distance: f32,
) -> Option<(usize, [f32; 3], f32)> {
    let along = (distance + 150.0) / distance.max(1.0);
    let point = |p: Vec3| Vector3 {
        x: p.x,
        y: p.y,
        z: p.z,
    };
    let off = eye.minus(at);
    let end = Vec3::new(
        at.x + off.x * along,
        at.y + off.y * along,
        at.z + off.z * along,
    );
    runtime
        .scenery
        .iter()
        .enumerate()
        .filter(|(i, _)| !runtime.scenery_removed.contains(i))
        .filter_map(|(i, t)| {
            let hit = segment_hit_indexed(
                point(at),
                point(end),
                t,
                &runtime.scenery_polygons,
                &runtime.scenery_grids,
            )?;
            let size = [t.max.x - t.min.x, t.max.y - t.min.y, t.max.z - t.min.z];
            (hit.distance > 0.0).then_some((i, size, hit.distance))
        })
        .min_by(|a, b| a.2.total_cmp(&b.2))
}

/// Whether the `eye` stands in a solid box of the scenery that does not hold
/// the subject `at` too, or within its near plane of a mesh's surface that
/// stands between them.
#[cfg(test)]
pub(super) fn inside_scenery(
    runtime: &mercs_sim::mission_runtime::MissionRuntime,
    at: Vec3,
    eye: Vec3,
) -> bool {
    let holds = |t: &Target, p: Vec3| {
        (t.min.x..=t.max.x).contains(&p.x)
            && (t.min.y..=t.max.y).contains(&p.y)
            && (t.min.z..=t.max.z).contains(&p.z)
    };
    runtime.scenery.iter().enumerate().any(|(i, t)| {
        if runtime.scenery_removed.contains(&i) || !holds(t, eye) || holds(t, at) {
            return false;
        }
        if t.polygons.is_none() {
            return true;
        }
        let point = |p: Vec3| Vector3 {
            x: p.x,
            y: p.y,
            z: p.z,
        };
        let reach = eye.minus(at).length();
        segment_hit_indexed(
            point(at),
            point(eye),
            t,
            &runtime.scenery_polygons,
            &runtime.scenery_grids,
        )
        .is_some_and(|hit| hit.distance > 0.0 && hit.distance > reach - 100.0)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    /// **A pole across the way does not shorten the boom**, one the eye
    /// would stand in or just behind does, and a wall as thin does.
    #[test]
    fn a_pole_does_not_shorten_the_boom_unless_the_eye_is_at_it() {
        let boxed = |half_x: f32, z: f32| {
            let centre = Vector3 {
                x: 0.0,
                y: 1200.0,
                z,
            };
            let half = Vector3 {
                x: half_x,
                y: 4000.0,
                z: 50.0,
            };
            Target::boxed(0, centre, half)
        };
        let cast = |scenery: &[Target]| {
            obstruction(
                Vec3::new(0.0, 1200.0, 0.0),
                Vec3::new(0.0, 1200.0, -4000.0),
                scenery,
                &BTreeSet::new(),
                &[],
                &PolygonGrids::default(),
            )
        };
        assert_eq!(cast(&[boxed(50.0, -2000.0)]), None, "a pole half way");
        assert!((cast(&[boxed(50.0, -3900.0)]).unwrap() - 3850.0).abs() < 0.01);
        assert!((cast(&[boxed(800.0, -2000.0)]).unwrap() - 1950.0).abs() < 0.01);
    }

    #[test]
    fn nearest_standing_wall_controls_the_boom() {
        let wall = |z| {
            Target::boxed(
                0,
                Vector3 {
                    x: 0.0,
                    y: 1200.0,
                    z,
                },
                Vector3 {
                    x: 200.0,
                    y: 500.0,
                    z: 50.0,
                },
            )
        };
        let scenery = [wall(-2400.0), wall(0.0), wall(-900.0), wall(1000.0)];
        let cast = |removed| {
            obstruction(
                Vec3::new(0.0, 1200.0, 0.0),
                Vec3::new(0.0, 1200.0, -4000.0),
                &scenery,
                &removed,
                &[],
                &PolygonGrids::default(),
            )
        };
        assert!((cast(BTreeSet::new()).unwrap() - 850.0).abs() < 0.01);
        assert!((cast(BTreeSet::from([2])).unwrap() - 2350.0).abs() < 0.01);
        assert!(cast(BTreeSet::from([0, 2])).is_none());
    }
}
