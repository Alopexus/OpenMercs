//! Archive regression for the iva1 reinforcements and bet3 ambush.
// A test may measure by the system's own functions; the crates may not (ADR 0317).
#![allow(clippy::disallowed_methods)]

use mercs_campaign::ruleset::Ruleset;
use mercs_session::{assembly, rules::FlightRules, world_repair};
use mercs_sim::mission::Status;
use mercs_sim::mission_runtime::MissionRuntime;

fn mission(bytes: &[u8], scene: &str, preset: Ruleset) -> MissionRuntime {
    let rules = FlightRules::of(preset);
    assembly::assemble(
        bytes,
        &[scene.to_owned()],
        None,
        None,
        &rules,
        world_repair::options(&rules),
    )
    .unwrap()
    .session
    .runtime
}

const SECOND: i32 = 181;

#[test]
#[ignore = "needs MERCS_PRJ"]
fn savannahs_wait_for_both_groups_then_approach_the_base() {
    let bytes = std::fs::read(std::env::var("MERCS_PRJ").unwrap()).unwrap();
    let mut expected = None;
    for (preset, follow) in [
        (Ruleset::ENHANCED, false),
        (Ruleset::ENHANCED, true),
        (Ruleset::ENHANCED, true), // replay the two scripted results
        (Ruleset::CLASSIC, true),
    ] {
        let mut rt = mission(&bytes, "iva1scn1", preset);
        rt.follow_relief = follow;
        if !follow {
            // The control stands against the hills as it did before `RULE`
            // 157, which would drive it round them.
            rt.way_out = mercs_sim::way_out::WayOut::Presses;
        }
        let xs = |r: &MissionRuntime| {
            r.ai.iter()
                .filter(|a| a.group == 4)
                .map(|a| a.mech.position.x / 100.)
                .collect::<Vec<_>>()
        };
        let mut checkpoints = Vec::new();
        let start = xs(&rt);
        assert_eq!(start.len(), 4);
        for t in 0..=85 * SECOND {
            if t == 5 * SECOND || t == 10 * SECOND {
                let group = if t == 5 * SECOND { 2 } else { 3 };
                assert_eq!(xs(&rt), start);
                assert_eq!(rt.mission.objectives[0][11].status, Status::Pending);
                for a in &mut rt.ai {
                    if a.group == group {
                        a.mech.destroyed = true;
                    }
                }
            }
            rt.step(&Default::default());
            if t % SECOND == 0 {
                checkpoints.push((
                    mercs_session::flight_record::state_hash(&rt),
                    rt.mission.objectives.clone(),
                ));
            }
            if t % (10 * SECOND) == 0 {
                println!(
                    "follow={follow}, relief={} t={} x(m)={:?}",
                    rt.relief_active(),
                    t / SECOND,
                    xs(&rt)
                );
            }
        }
        assert_eq!(rt.mission.objectives[0][11].status, Status::Succeeded);
        assert_eq!(rt.ai_live_record[&4], Some(1));
        if follow && rt.relief_active() {
            if let Some(first) = expected {
                assert_eq!(checkpoints, first);
                println!(
                    "iva1 repeated inputs: {} simulation and objective checkpoints matched",
                    checkpoints.len()
                );
            }
            expected = Some(checkpoints);
        }
        let end = xs(&rt);
        if follow {
            assert!(end.iter().all(|&x| x < 1000.), "{end:?}");
        } else {
            assert!(end.iter().all(|&x| x > 1800.), "{end:?}");
        }
    }
}

#[test]
#[ignore = "needs MERCS_PRJ"]
fn betx_carriers_wake_on_approach() {
    let bytes = std::fs::read(std::env::var("MERCS_PRJ").unwrap()).unwrap();
    let resources = mercs_assets::mission_runtime::bwd_resources(&bytes);
    assert!(!resources.contains_key("betgxcam1"));
    let def = mercs_formats::campaign::parse(&resources["betxcam1"]).unwrap();
    let scenario = def.header.unwrap().scenario;
    assert_eq!(scenario, "bet3scn1");
    let mut rt = mission(&bytes, &scenario, Ruleset::ENHANCED);
    let carriers = |r: &MissionRuntime| {
        r.ai.iter()
            .filter(|a| matches!(a.group, 2 | 4))
            .map(|a| a.state())
            .collect::<Vec<_>>()
    };
    for _ in 0..10 * SECOND {
        rt.step(&Default::default());
    }
    assert_eq!(carriers(&rt), [10, 10, 10]);
    rt.pilots[0].mech.position.x = 16000.;
    rt.pilots[0].mech.position.z = 0.;
    for _ in 0..10 * SECOND {
        rt.step(&Default::default());
    }
    assert_eq!(carriers(&rt), [3, 3, 3]);
}

#[test]
#[ignore = "needs MERCS_PRJ"]
fn audit_vehicle_holds() {
    use mercs_assets::mission_runtime as archive;
    use mercs_sim::mission::kind::{TIMED_ORDER_B, TIMED_ORDER_C};
    let bytes = std::fs::read(std::env::var("MERCS_PRJ").unwrap()).unwrap();
    let resources = archive::bwd_resources(&bytes);
    let scenes = archive::mission_scenes(&resources);
    assert_eq!(scenes.len(), 108);
    let rules = FlightRules::of(Ruleset::ENHANCED);
    let mut seen = 0;
    for scene in scenes {
        let closure = archive::closure_of(&resources, &scene);
        let groups = mercs_assets::groups::assemble(&closure, |_| None);
        let Some((rt, report)) = archive::assemble(
            &bytes,
            &closure,
            &groups,
            &assembly::catalog,
            assembly::stand_ins(&rules),
        ) else {
            println!("{scene} did not assemble");
            continue;
        };
        let mut moving = false;
        for a in &rt.ai {
            let spec = &a.mech.spec;
            let name = &report.actor_chassis[a.actor_index];
            let low = spec.vertical_extent < spec.collision_radius;
            moving |= low && spec.movement > 0 && !a.mech.is_emplacement();
            let Some(star) = rt
                .mission
                .spec
                .stars
                .iter()
                .find(|s| s.group_index == i32::from(a.group))
            else {
                continue;
            };
            let holds: Vec<_> = star
                .objectives
                .iter()
                .enumerate()
                .filter(|(_, o)| matches!(o.kind_mask, TIMED_ORDER_B | TIMED_ORDER_C))
                .map(|(i, o)| (i, o.kind_mask, o.deadline_seconds))
                .collect();
            if !holds.is_empty() || low {
                println!("{scene} {name} g{} low={low} holds={holds:?}", a.group);
            }
            if name == "savanna" && scene == "iva1scn1" {
                assert!(low);
                assert_eq!(holds, [(2, TIMED_ORDER_C, -1)]);
                seen += 1;
            }
        }
        if !moving {
            continue;
        }
        // Distinguish a scripted hold or parked turret from a vehicle
        // commanding speed for many ticks but making almost no progress.
        let mut flight = mission(&bytes, &scene, Ruleset::ENHANCED);
        let mut sample = vec![(0, 0.0f32); flight.ai.len()];
        for _ in 0..30 * SECOND {
            flight.step(&Default::default());
            for (a, (ticks, distance)) in flight.ai.iter().zip(&mut sample) {
                if !a.mech.destroyed && a.mech.commanded_speed().abs() > 1. {
                    *ticks += 1;
                    let p = a.mech.position;
                    let prev = a.previous_position;
                    *distance += (p.x - prev.x).hypot(p.z - prev.z) / 100.;
                }
            }
        }
        for (a, (ticks, distance)) in flight.ai.iter().zip(sample) {
            let spec = &a.mech.spec;
            if spec.vertical_extent < spec.collision_radius
                && spec.movement > 0
                && !a.mech.is_emplacement()
            {
                println!(
                    "motion {scene} {} g{} state={} ticks={ticks} metres={distance:.1}",
                    report.actor_chassis[a.actor_index],
                    a.group,
                    a.state()
                );
            }
        }
    }
    assert_eq!(seen, 4);
}
