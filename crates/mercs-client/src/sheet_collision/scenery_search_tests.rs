// Included in sheet_collision's tests: uses the real package loader, without GPU.
#[test]
#[ignore = "needs an original MW2.PRJ and remade sheets; set MERCS_PRJ and MERCS_WORLD_ASSETS_DIR"]
fn scenery_search_matches_exhaustive_over_real_remade_sheets() {
    use mercs_sim::polygon_grid::PolygonGrids;
    use mercs_sim::projectiles::segment_hit_indexed;
    use mercs_sim::scenery_search::TargetIndex;
    let bytes = archive();
    let (closure, mut world) = mission(&bytes, "sig2scn1");
    let placement = sheet_collision::place(&bytes, &closure, &world, &packages());
    assert_eq!(
        placement.placed.len(),
        9,
        "the nine remade sheets must actually load"
    );
    let mut statics = vec![None; world.scenery.len()];
    let mut subtrees = Vec::new();
    let removed = BTreeSet::new();
    let mut grids = PolygonGrids::new();
    let installed = sheet_collision::install_into(
        sheet_collision::Collision {
            support: &mut world.support,
            scenery: &mut world.scenery,
            polygons: &mut world.scenery_polygons,
            statics: &mut statics,
            subtrees: &mut subtrees,
            removed: &removed,
            grids: &mut grids,
        },
        &placement.placed,
        sheet_collision::CHUNK_TRIANGLES,
    )
    .expect("the actual remade collision installs");
    assert_eq!(installed.placements, 9);
    assert!(!grids.is_empty());
    let mut grid_hits = 0;
    let index = TargetIndex::new(&world.scenery);
    let (mut queried, mut candidates, mut exhaustive, mut hits_seen) = (0, 0, 0, 0);
    for target in &world.scenery {
        let Some(range) = target.polygons else {
            continue;
        };
        if range.count == 0 {
            continue;
        }
        let triangle = world.scenery_polygons[range.start as usize + range.count as usize / 2];
        let normal = winding(&triangle);
        let centre = Vector3 {
            x: (triangle[0].x + triangle[1].x + triangle[2].x) / 3.0,
            y: (triangle[0].y + triangle[1].y + triangle[2].y) / 3.0,
            z: (triangle[0].z + triangle[1].z + triangle[2].z) / 3.0,
        };
        let point = |distance: f32| Vector3 {
            x: centre.x + normal.x * distance,
            y: centre.y + normal.y * distance,
            z: centre.z + normal.z * distance,
        };
        // Include level and sloped ground probes as well as both face directions.
        let across = |offset: f32, rise: f32| Vector3 {
            x: centre.x + offset,
            y: centre.y + rise,
            z: centre.z - offset,
        };
        for (from, to) in [
            (point(3000.0), point(-100.0)),
            (point(-3000.0), point(100.0)),
            (across(-1500.0, 0.0), across(1500.0, 0.0)),
            (across(1500.0, 250.0), across(-1500.0, -250.0)),
        ] {
            let found = |slot: usize, indexed: bool| {
                let collider = &world.scenery[slot];
                let hit = if indexed {
                    segment_hit_indexed(from, to, collider, &world.scenery_polygons, &grids)
                } else {
                    segment_hit(from, to, collider, &world.scenery_polygons)
                };
                hit.map(|hit| {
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
            };
            let selected: Vec<_> = index.candidates(from, to, world.scenery.len()).collect();
            let actual: Vec<_> = selected
                .iter()
                .filter_map(|&slot| found(slot, true))
                .collect();
            let expected: Vec<_> = (0..world.scenery.len())
                .filter_map(|slot| found(slot, false))
                .collect();
            assert_eq!(actual, expected, "{from:?} -> {to:?}");
            for &(slot, _) in &actual {
                if let Some(range) = world.scenery[slot].polygons
                    && grids
                        .get(&range.start)
                        .is_some_and(|grid| grid.count == range.count as usize)
                {
                    grid_hits += 1;
                }
            }
            queried += 1;
            candidates += selected.len();
            exhaustive += world.scenery.len();
            hits_seen += actual.len();
        }
    }
    assert!(grid_hits > 0, "at least one hit must exercise the grid");
    assert!(candidates < exhaustive);
    println!(
        "G6 remade sheets: {installed}; queries={queried}, candidates={candidates}, exhaustive={exhaustive}, ordered hits={hits_seen}, grid hits={grid_hits}"
    );
}
