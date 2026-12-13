#![cfg(feature = "instruments")]
// An instrument (the tests' audit, 2026-12-08): out of the suite, kept behind the
// crate's `instruments` feature; run it with `--features instruments -- --ignored`.
//! Why an AI actor with throttle on does not move: a scratch diagnostic.
//!
//! ```text
//! MERCS_PRJ=".../MW2.PRJ" cargo test -p mercs-app --test integration ai_drive_diagnostic:: -- --ignored --nocapture
//! ```

use crate::common::archive;
use mercs_app::geometry::measure_actors;
use mercs_app::world;
use mercs_assets::mission_runtime as assembly;
use mercs_sim::mech::MechInput;
use mercs_sim::mission_runtime::StandIns;
use mercs_sim::weapons::WeaponClass;

fn catalog(class: u32) -> Option<WeaponClass> {
    mercs_sim::weapon_catalog::class(class)
}

fn stand_ins() -> StandIns {
    StandIns {
        place_player_at_spawn: false,
        ..crate::common::stand_ins()
    }
}

#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn ai_drive_diagnostic() {
    let bytes = archive();
    let resources = assembly::bwd_resources(&bytes);
    let scene = std::env::var("MERCS_SCENE").unwrap_or_else(|_| "lut4scn1".to_string());
    let closure = assembly::closure_of(&resources, &scene);
    let groups = mercs_assets::groups::assemble(&closure, |_| None);
    let (mut runtime, report) =
        assembly::assemble(&bytes, &closure, &groups, &catalog, stand_ins()).expect("assembles");
    measure_actors(&bytes, &mut runtime, &report);
    let scene_world = world::assemble(&bytes, &closure);
    scene_world.install(&mut runtime, &report.statics);
    let spawns: Vec<_> = runtime.ai.iter().map(|a| a.mech.position).collect();
    let input = MechInput::default();
    let ticks: u32 = std::env::var("MERCS_TICKS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(3_000);
    for tick in 1..=ticks {
        runtime.step(&input);
        if matches!(tick, 1 | 50 | 200 | 500 | 1_000) || tick % 2_000 == 0 || tick == ticks {
            println!("-- tick {tick}");
            for (i, actor) in runtime.ai.iter().enumerate() {
                let m = &actor.mech;
                let dx = m.position.x - spawns[i].x;
                let dz = m.position.z - spawns[i].z;
                println!(
                    "ai {i}: state {} input.throttle {:.3} ramp {:.3} supported {} power {:?} shut {} destroyed {} impairment {:.2} movement {} vel ({:.3}, {:.3}, {:.3}) pos ({:.1}, {:.1}, {:.1}) moved {:.1}",
                    actor.rules.state,
                    actor.input.throttle,
                    m.throttle_ramp.current,
                    m.supported,
                    m.power,
                    m.heat.shut_down,
                    m.destroyed,
                    m.impairment,
                    m.spec.movement,
                    m.motion_x.velocity,
                    m.motion_y.velocity,
                    m.motion_z.velocity,
                    m.position.x,
                    m.position.y,
                    m.position.z,
                    (dx * dx + dz * dz).sqrt()
                );
            }
        }
    }
}
