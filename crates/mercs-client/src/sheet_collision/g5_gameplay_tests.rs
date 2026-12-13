// G5 acceptance: identical geometric opportunities, then deterministic dynamic
// diagnostics. Dynamic totals across different geometry are NOT causal AI tests.
use super::*;
use mercs_sim::{mech::MechInput, scenery_search::TargetIndex};

#[derive(Debug, PartialEq)]
struct Diagnostic {
    checkpoints: Vec<u64>,
    counts: [u64; 11],
    stationary_driving_windows: usize,
    driving_windows: usize,
}

fn build_case(bytes: &[u8], scene: &str, relief: bool, remade: bool) -> crate::Client {
    let mut record = header(bytes, &[]);
    record.arguments[0] = scene.to_owned();
    let mut rules = mercs_campaign::ruleset::Ruleset::ENHANCED;
    if relief {
        rules.rules.ground_relief = mercs_campaign::ruleset::GroundRelief::Detailed;
        rules.rules.ground_relief_strength = 1.0;
    } else {
        // Enhanced now includes relief. This control explicitly asks for
        // the flat plane, independently of either preset's current default.
        rules.rules.ground_relief = mercs_campaign::ruleset::GroundRelief::Flat;
    }
    record.ruleset = crate::flight_record::to_hex(&mercs_campaign::save::encode_ruleset(&rules));
    if relief && remade {
        let (closure, world) = mission(bytes, scene);
        let placed = sheet_collision::place(bytes, &closure, &world, &packages());
        let records: Vec<_> = placed
            .records
            .iter()
            .map(|record| RecordedSheet::of(record, sheet_collision::CHUNK_TRIANGLES))
            .collect();
        if scene == "sig2scn1" {
            assert_eq!(records.len(), 9, "SIG2 must actually install nine sheets");
        }
        println!(
            "G5 {scene}: {} remade collision records, {} triangles",
            records.len(),
            records.iter().map(|r| r.triangles).sum::<usize>()
        );
        record.set_remade_sheets(&records);
    }
    let client = built(bytes, record).expect("G5 mission assembles");
    assert_eq!(
        client.runtime.support.relief().is_some(),
        relief,
        "actual relief installation"
    );
    client
}

fn finite(p: Vector3) -> bool {
    p.x.is_finite() && p.y.is_finite() && p.z.is_finite()
}

fn drive(client: &mut crate::Client) -> Diagnostic {
    let runtime = &mut client.runtime;
    let mut result = Diagnostic {
        checkpoints: Vec::new(),
        counts: [0; 11],
        stationary_driving_windows: 0,
        driving_windows: 0,
    };
    let mut starts: Vec<_> = runtime.ai.iter().map(|a| a.mech.position).collect();
    let mut driving = vec![0; starts.len()];
    for tick in 1..=5400 {
        let step = runtime.step(&MechInput {
            throttle: 0.6,
            turn: if tick / 900 % 2 == 0 { 0.12 } else { -0.12 },
            selected_weapon: Some(0),
            fire: true,
            ..Default::default()
        });
        let counts = [
            step.fired,
            step.ai_fired,
            step.impacts,
            step.scenery_impacts,
            step.relief_impacts,
            step.splash_hits,
            step.world_collisions,
            step.actor_collisions,
            step.refused_spawns,
            step.weapon_selections,
            step.weapon_holds,
        ];
        for (sum, value) in result.counts.iter_mut().zip(counts) {
            *sum += value;
        }
        assert!(finite(runtime.pilots[0].mech.position));
        for (at, actor) in runtime.ai.iter().enumerate() {
            assert!(finite(actor.mech.position));
            if !actor.mech.destroyed && actor.input.throttle.abs() > 0.1 {
                driving[at] += 1;
            }
        }
        if tick % 900 == 0 {
            result
                .checkpoints
                .push(crate::flight_record::state_hash(runtime));
            for (at, actor) in runtime.ai.iter().enumerate() {
                if driving[at] >= 450 {
                    result.driving_windows += 1;
                    if (actor.mech.position.x - starts[at].x)
                        .hypot(actor.mech.position.z - starts[at].z)
                        < 100.0
                    {
                        result.stationary_driving_windows += 1;
                    }
                }
                starts[at] = actor.mech.position;
                driving[at] = 0;
            }
        }
    }
    assert_eq!(result.counts[8], 0, "no projectile pool refusal");
    result
}

// Fixed X/Z and fixed absolute ray endpoints come from the archive world,
// shared by all four variants before either dynamic trajectory is advanced.
// Every accelerated answer is checked against the exhaustive collider oracle.
type OpportunityAnswers = Vec<(u32, Vec<(usize, [u32; 4])>)>;

fn opportunities(client: &mut crate::Client, points: &[Vector3]) -> OpportunityAnswers {
    for point in points {
        client.runtime.build_relief_ahead(*point, 6000.0);
    }
    let runtime = &client.runtime;
    let index = TargetIndex::new(&runtime.scenery);
    let mut result = Vec::new();
    let (mut hits, mut walkable, mut blocked) = (0, 0, 0);
    let mut raised_support = 0;
    let mut highest_support = 0.0f32;
    for point in points {
        let height = runtime.support.height_below(point.x, point.z, f32::MAX);
        assert!(height.is_finite());
        raised_support += usize::from(height > 1.0);
        highest_support = highest_support.max(height);
        for (from, to) in [
            (
                Vector3 {
                    y: point.y + 5000.0,
                    ..*point
                },
                Vector3 {
                    y: -10000.0,
                    ..*point
                },
            ),
            (
                Vector3 {
                    x: point.x - 6000.0,
                    y: point.y + 800.0,
                    ..*point
                },
                Vector3 {
                    x: point.x + 6000.0,
                    y: point.y + 800.0,
                    ..*point
                },
            ),
        ] {
            let hit = |slot: usize| {
                segment_hit(from, to, &runtime.scenery[slot], &runtime.scenery_polygons).map(
                    |hit| {
                        (
                            slot,
                            [
                                hit.distance.to_bits(),
                                hit.normal.x.to_bits(),
                                hit.normal.y.to_bits(),
                                hit.normal.z.to_bits(),
                            ],
                        )
                    },
                )
            };
            let expected: Vec<_> = (0..runtime.scenery.len()).filter_map(hit).collect();
            let actual: Vec<_> = index
                .candidates(from, to, runtime.scenery.len())
                .filter_map(hit)
                .collect();
            assert_eq!(actual, expected, "fixed opportunity {from:?} -> {to:?}");
            for (slot, value) in &actual {
                hits += 1;
                if runtime.scenery[*slot].contributes_support
                    && f32::from_bits(value[2]) >= mercs_sim::steering::WALKABLE_NORMAL_Y
                {
                    walkable += 1;
                } else {
                    blocked += 1;
                }
            }
            result.push((height.to_bits(), actual));
        }
    }
    assert!(hits > 0, "queries must meet actual scenery");
    println!(
        "G5 support: {} fixed columns, {raised_support} above 1cm, highest {highest_support}cm",
        points.len()
    );
    println!(
        "G5 fixed opportunities: {} rays; {hits} ordered hits, {walkable} walk-over normals, {blocked} blocking normals",
        result.len()
    );
    result
}

#[test]
#[ignore = "G5 CPU archive acceptance; set MERCS_PRJ and MERCS_WORLD_ASSETS_DIR; run alone"]
fn g5_four_maps_matched_geometry_and_repeatable_ai() {
    let mut env = crate::test_switches::Environment::hold();
    env.set("MERCS_DRESSING", "off");
    env.set("MERCS_WORLD_ASSETS", "original");
    env.set("MERCS_TEXTURES", "original");
    env.set("MERCS_SKY", "original");
    env.set("MERCS_VR", "off");
    let bytes = archive();
    let selected = std::env::var("MERCS_G5_SCENE").ok();
    assert!(
        selected
            .as_deref()
            .is_none_or(|s| ["sig2scn1", "lut4scn1", "bet1scn1", "gra1scn1"].contains(&s)),
        "unknown G5 scene"
    );
    for scene in ["sig2scn1", "lut4scn1", "bet1scn1", "gra1scn1"] {
        if selected
            .as_deref()
            .is_some_and(|selected| selected != scene)
        {
            continue;
        }
        let (_, world) = mission(&bytes, scene);
        let control = build_case(&bytes, scene, false, false);
        let spawn = control.runtime.pilots[0].mech.position;
        let mut points = Vec::new();
        for x in -2..=2 {
            for z in -2..=2 {
                points.push(Vector3 {
                    x: spawn.x + x as f32 * 5000.0,
                    y: spawn.y,
                    z: spawn.z + z as f32 * 5000.0,
                });
            }
        }
        let stride = (world.scenery_polygons.len() / 64).max(1);
        for triangle in world.scenery_polygons.iter().step_by(stride).take(64) {
            points.push(Vector3 {
                x: (triangle[0].x + triangle[1].x + triangle[2].x) / 3.0,
                y: (triangle[0].y + triangle[1].y + triangle[2].y) / 3.0,
                z: (triangle[0].z + triangle[1].z + triangle[2].z) / 3.0,
            });
        }
        drop(control);
        let mut off_control = None;
        for relief in [false, true] {
            for remade in [false, true] {
                let mut client = build_case(&bytes, scene, relief, remade);
                println!(
                    "G5 CASE {scene} relief={relief} remade={remade}: {} AI, {} path tasks, {} scenery targets; actor classes {:?}",
                    client.runtime.ai.len(),
                    client.runtime.path_tasks.len(),
                    client.runtime.scenery.len(),
                    client
                        .runtime
                        .ai
                        .iter()
                        .map(|a| a.mech.spec.actor_class)
                        .collect::<Vec<_>>()
                );
                let static_answers = opportunities(&mut client, &points);
                let first = drive(&mut client);
                drop(client);
                let mut repeat = build_case(&bytes, scene, relief, remade);
                let second = drive(&mut repeat);
                assert_eq!(
                    first, second,
                    "{scene} {relief} {remade}: repeated diagnostic is exact"
                );
                println!("G5 {scene} relief={relief} remade={remade}: {first:?}");
                if !relief {
                    if remade {
                        assert_eq!(
                            off_control.as_ref(),
                            Some(&(static_answers, first)),
                            "assets with relief off cannot change collision or gameplay"
                        );
                    } else {
                        off_control = Some((static_answers, first));
                    }
                }
            }
        }
    }
}
