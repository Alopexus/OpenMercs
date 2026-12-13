//! Scenery between the pilot and the outside eye. Read only geometry
//! already present in the mission. No change to the simulation's contact set.
use super::Vec3;
use mercs_sim::{
    movement::Vector3,
    polygon_grid::PolygonGrids,
    projectiles::{Target, segment_hit_indexed},
};
use std::collections::BTreeSet;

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
            (hit.distance > 0.0).then_some(hit.distance)
        })
        .min_by(f32::total_cmp)
}

#[cfg(test)]
mod tests {
    use super::*;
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
