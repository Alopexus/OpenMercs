use super::*;
use crate::projectiles::{PolygonRange, segment_hit};

fn point(x: f32, y: f32, z: f32) -> Vector3 {
    Vector3 { x, y, z }
}

fn scene() -> (Vec<Target>, Vec<[Vector3; 3]>) {
    let mut targets = Vec::new();
    let mut polygons = Vec::new();
    for z in 0..32 {
        for x in 0..32 {
            let centre = point(x as f32 * 2000.0, (x % 5) as f32 * 100.0, z as f32 * 2000.0);
            let mut target = Target::cube(targets.len() as u32, centre, 500.0);
            if x % 2 == 0 {
                let start = polygons.len() as u32;
                let a = point(centre.x - 500.0, centre.y, centre.z - 500.0);
                let b = point(centre.x - 500.0, centre.y + 100.0, centre.z + 500.0);
                let c = point(centre.x + 500.0, centre.y, centre.z + 500.0);
                let d = point(centre.x + 500.0, centre.y, centre.z - 500.0);
                polygons.extend([[a, b, c], [a, c, d]]);
                target.polygons = Some(PolygonRange { start, count: 2 });
                target.contributes_support = true;
            }
            targets.push(target);
        }
    }
    (targets, polygons)
}

fn hits(
    targets: &[Target],
    polygons: &[[Vector3; 3]],
    from: Vector3,
    to: Vector3,
    slots: impl Iterator<Item = usize>,
) -> Vec<(usize, [u32; 4])> {
    slots
        .filter_map(|slot| {
            segment_hit(from, to, &targets[slot], polygons).map(|hit| {
                (
                    slot,
                    [
                        hit.distance.to_bits(),
                        hit.normal.x.to_bits(),
                        hit.normal.y.to_bits(),
                        hit.normal.z.to_bits(),
                    ],
                )
            })
        })
        .collect()
}

#[test]
fn grouped_search_matches_every_ordered_hit_and_rejects_distant_chunks() {
    let (targets, polygons) = scene();
    let index = TargetIndex::new(&targets);
    let mut tested = 0;
    let mut exhaustive = 0;
    let mut hits_seen = 0;
    let mut group_tests = 0;
    for z in -1..=32 {
        for x in -1..=32 {
            for offset in [0.0, -500.0, 500.0] {
                let from = point(
                    x as f32 * 2000.0 + offset,
                    2000.0,
                    z as f32 * 2000.0 + offset,
                );
                for to in [
                    point(from.x, -2000.0, from.z),
                    point(from.x + 12000.0, 0.0, from.z + 12000.0),
                    from,
                ] {
                    let mut group = 0;
                    while let Some(bounds) = index.groups.get(group) {
                        group_tests += 1;
                        group = if bounds.may_meet(from, to) {
                            group + 1
                        } else {
                            bounds.escape
                        };
                    }
                    let candidates: Vec<_> = index.candidates(from, to, targets.len()).collect();
                    assert!(candidates.windows(2).all(|w| w[0] < w[1]));
                    let actual = hits(&targets, &polygons, from, to, candidates.iter().copied());
                    let expected = hits(&targets, &polygons, from, to, 0..targets.len());
                    assert_eq!(actual, expected, "{from:?} -> {to:?}");
                    hits_seen += actual.len();
                    tested += candidates.len();
                    exhaustive += targets.len();
                }
            }
        }
    }
    assert!(hits_seen > 1000);
    assert!(tested * 5 < exhaustive, "{tested}/{exhaustive}");
    eprintln!(
        "G6 group tests={group_tests}, candidates={tested}, exhaustive={exhaustive}, ordered hits={hits_seen}"
    );
}

#[test]
fn boundaries_ties_large_coordinates_and_nonfinite_inputs_keep_exact_hits() {
    let (mut targets, polygons) = scene();
    targets[9] = targets[0];
    targets[9].actor = 9;
    targets[0].polygons = None;
    targets[9].polygons = None;
    for shift in [0.0, 1.0e8, -1.0e8] {
        let shifted: Vec<_> = targets
            .iter()
            .map(|target| {
                let mut t = *target;
                t.polygons = None;
                for v in [&mut t.min, &mut t.max, &mut t.sphere_centre] {
                    v.x += shift;
                    v.z += shift;
                }
                t
            })
            .collect();
        let index = TargetIndex::new(&shifted);
        for x in [
            -500.00003,
            -500.0,
            -499.99997,
            0.0,
            500.0,
            f32::NAN,
            f32::INFINITY,
        ] {
            let from = point(x + shift, 2000.0, shift);
            for to in [
                point(x + shift, -2000.0, shift),
                point(x + shift + f32::EPSILON, 2000.0, shift),
            ] {
                assert_eq!(
                    hits(
                        &shifted,
                        &polygons,
                        from,
                        to,
                        index.candidates(from, to, shifted.len())
                    ),
                    hits(&shifted, &polygons, from, to, 0..shifted.len())
                );
            }
        }
        let from = point(shift, 2000.0, shift);
        let to = point(shift, -2000.0, shift);
        let found = hits(
            &shifted,
            &polygons,
            from,
            to,
            index.candidates(from, to, shifted.len()),
        );
        assert_eq!(found[0].0, 0);
        assert_eq!(found[1].0, 9);
        assert_eq!(found[0].1[0], found[1].1[0]);
    }
}

#[test]
fn moving_removed_appended_and_replaced_targets_match_the_exhaustive_walk() {
    let (mut targets, polygons) = scene();
    for phase in 0..4 {
        if phase > 0 {
            // Rebuild after motion, including a same-length replacement.
            targets[10] = Target::cube(10, point(0.0, 1200.0 + phase as f32, 0.0), 10.0);
        }
        let index = TargetIndex::new(&targets);
        targets.push(Target::cube(
            targets.len() as u32,
            point(0.0, 1800.0, 0.0),
            10.0,
        ));
        let from = point(0.0, 3000.0, 0.0);
        let to = point(0.0, -3000.0, 0.0);
        let live = |slot: &usize| !slot.is_multiple_of(3);
        assert_eq!(
            hits(
                &targets,
                &polygons,
                from,
                to,
                index.candidates(from, to, targets.len()).filter(live)
            ),
            hits(
                &targets,
                &polygons,
                from,
                to,
                (0..targets.len()).filter(live)
            )
        );
        targets.truncate(400);
        assert_eq!(
            hits(
                &targets,
                &polygons,
                from,
                to,
                index.candidates(from, to, targets.len())
            ),
            hits(&targets, &polygons, from, to, 0..targets.len())
        );
    }
}

#[test]
fn malformed_bounds_fail_open_and_tiny_or_empty_lists_are_exhaustive() {
    let (mut targets, polygons) = scene();
    targets[8].min.x = f32::NAN;
    targets[12].max.y = f32::INFINITY;
    targets[19].min.z = targets[19].max.z + 1.0;
    for count in [0, 1, 8, 9, targets.len()] {
        let slice = &targets[..count];
        let index = TargetIndex::new(slice);
        for x in [0.0, 16000.0, 24000.0, 38000.0] {
            let from = point(x, 3000.0, 0.0);
            let to = point(x, -3000.0, 0.0);
            assert_eq!(
                hits(
                    slice,
                    &polygons,
                    from,
                    to,
                    index.candidates(from, to, count)
                ),
                hits(slice, &polygons, from, to, 0..count)
            );
        }
    }
}

#[test]
fn line_of_fire_overlap_exclusions_preserve_the_exhaustive_answer() {
    let (targets, polygons) = scene();
    let index = TargetIndex::new(&targets);
    for own in targets.iter().step_by(19) {
        let overlap = |slot: &usize| {
            let b = &targets[*slot];
            !(own.min.x <= b.max.x
                && b.min.x <= own.max.x
                && own.min.y <= b.max.y
                && b.min.y <= own.max.y
                && own.min.z <= b.max.z
                && b.min.z <= own.max.z)
        };
        let to = own.sphere_centre;
        let from = point(to.x - 25000.0, to.y + 100.0, to.z - 25000.0);
        assert_eq!(
            hits(
                &targets,
                &polygons,
                from,
                to,
                index.candidates(from, to, targets.len()).filter(overlap)
            ),
            hits(
                &targets,
                &polygons,
                from,
                to,
                (0..targets.len()).filter(overlap)
            )
        );
    }
}
