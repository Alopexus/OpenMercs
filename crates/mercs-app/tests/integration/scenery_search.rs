//! Real archive scenery: every ordered hit agrees with the exhaustive walk.
use mercs_app::world;
use mercs_assets::mission_runtime as assembly;
use mercs_sim::movement::Vector3;
use mercs_sim::projectiles::{Target, segment_hit};
use mercs_sim::scenery_search::TargetIndex;

fn hits(
    targets: &[Target],
    polygons: &[[Vector3; 3]],
    from: Vector3,
    to: Vector3,
    indices: impl Iterator<Item = usize>,
) -> Vec<(usize, [u32; 4])> {
    indices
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
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn scenery_search_matches_every_archive_hit() {
    let bytes = std::fs::read(std::env::var("MERCS_PRJ").expect("MERCS_PRJ")).expect("archive");
    let resources = assembly::bwd_resources(&bytes);
    for scene in ["sig2scn1", "lut4scn1", "bet1scn1"] {
        let closure = assembly::closure_of(&resources, scene);
        let world = world::assemble(&bytes, &closure);
        assert!(!world.scenery.is_empty());
        let index = TargetIndex::new(&world.scenery);
        let mut count = 0;
        let mut exhaustive = 0;
        let mut hits_seen = 0;
        for target in &world.scenery {
            for at in [target.min, target.max, target.sphere_centre] {
                for offset in [
                    Vector3 {
                        x: 0.0,
                        y: 2000.0,
                        z: 0.0,
                    },
                    Vector3 {
                        x: 8000.0,
                        y: 100.0,
                        z: 8000.0,
                    },
                ] {
                    let from = Vector3 {
                        x: at.x - offset.x,
                        y: at.y + offset.y,
                        z: at.z - offset.z,
                    };
                    let to = Vector3 {
                        x: at.x + offset.x,
                        y: at.y - offset.y,
                        z: at.z + offset.z,
                    };
                    let candidates: Vec<_> =
                        index.candidates(from, to, world.scenery.len()).collect();
                    let actual = hits(
                        &world.scenery,
                        &world.scenery_polygons,
                        from,
                        to,
                        candidates.iter().copied(),
                    );
                    let expected = hits(
                        &world.scenery,
                        &world.scenery_polygons,
                        from,
                        to,
                        0..world.scenery.len(),
                    );
                    assert_eq!(actual, expected, "{scene}: {from:?} -> {to:?}");
                    count += candidates.len();
                    exhaustive += world.scenery.len();
                    hits_seen += actual.len();
                }
            }
        }
        assert!(hits_seen > 0, "{scene}: no positive control");
        assert!(count < exhaustive, "{scene}: rejected no candidates");
        println!(
            "G6 {scene}: targets={}, candidates={count}, exhaustive={exhaustive}, ordered hits={hits_seen}",
            world.scenery.len()
        );
    }
}
