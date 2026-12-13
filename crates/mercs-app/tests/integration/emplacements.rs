//! **An emplacement fights and dies in its own mission.**
//!
//! ```text
//! MERCS_PRJ=".../MW2.PRJ" cargo test -p mercs-app --release --test integration emplacements:: -- --ignored --nocapture
//! ```
//!
//! Raw class 3 — turrets, SAM sites, buildings — is the one non-Mech family
//! this project builds. `iva1scn1` authors two `turretb` turrets flying the
//! Panther configuration, and its player star's fifth objective is to destroy
//! them. Before the class was built they stood as contacts that could not
//! die, so that objective could never complete. See
//! `docs/behavior/class-3-emplacements.md`.

use crate::common::{archive, stand_ins};
use mercs_app::geometry::measure_actors;
use mercs_app::world;
use mercs_assets::mission_runtime as assembly;
use mercs_sim::mech::MechInput;
use mercs_sim::mission::Status;
use mercs_sim::movement::Vector3;
use mercs_sim::sensors::ContactFlags;

#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn a_turret_aims_fires_and_dies_and_its_objective_completes() {
    let bytes = archive();
    let resources = assembly::bwd_resources(&bytes);
    let closure = assembly::closure_of(&resources, "iva1scn1");
    let groups = mercs_assets::groups::assemble(&closure, |_| None);
    let catalog = |class: u32| mercs_sim::weapon_catalog::class(class);
    let (mut runtime, report) =
        assembly::assemble(&bytes, &closure, &groups, &catalog, stand_ins())
            .expect("iva1scn1 assembles");
    measure_actors(&bytes, &mut runtime, &report);
    world::assemble(&bytes, &closure).install(&mut runtime, &report.statics);
    // **The aim is measured with the splash measured from the feet**, the
    // rule before `RULE` version 36 (V11): from the origin, as both builds
    // measure it, the turrets' impacts on the player standing still splash
    // it too and kill it before the first turret has finished turning onto
    // it, so the pan read on its last living tick is a turret still turning,
    // not a turret missing. `MERCS_EMPLACEMENT_SPLASH=origin` runs it under
    // the runtime's own rule (the control).
    if !std::env::var("MERCS_EMPLACEMENT_SPLASH").is_ok_and(|v| v == "origin") {
        runtime.splash_centre = mercs_sim::splash_centre::SplashCentre::Position;
    }

    let turrets: Vec<usize> = (0..runtime.ai.len())
        .filter(|index| runtime.ai[*index].mech.is_emplacement())
        .collect();
    assert_eq!(turrets.len(), 2, "iva1scn1 authors two turrets");
    assert!(
        !runtime.pilots[0].mech.is_emplacement(),
        "the player flies a Mech"
    );
    let posts: Vec<Vector3> = turrets
        .iter()
        .map(|index| runtime.ai[*index].mech.position)
        .collect();

    // **Aim and fire.** The player is put five thousand units off the first
    // turret and left standing.
    let post = posts[0];
    runtime.pilots[0].mech.position = Vector3 {
        x: post.x + 5_000.0,
        y: post.y,
        z: post.z + 2_500.0,
    };
    runtime.pilots[0].previous_position = runtime.pilots[0].mech.position;
    let mut fired = 0;
    // **The aim is read on the last tick the player is alive.** The turrets
    // kill a player who stands still in about 2,370 ticks, and leaving
    // `attack` then levels the turret through the state exit arm
    // (`0x1000A4E4`), so a pan read after the kill is the turret giving up,
    // not the turret missing.
    let mut pan = runtime.ai[turrets[0]].mech.torso_pan_ramp.current;
    let mut died = None;
    for tick in 0..2_600 {
        fired += runtime.step(&MechInput::default()).ai_fired;
        if !runtime.pilots[0].mech.destroyed {
            pan = runtime.ai[turrets[0]].mech.torso_pan_ramp.current;
        } else if died.is_none() {
            died = Some(tick);
        }
    }
    println!(
        "splash from the {:?}: the player died at tick {died:?}, the first turret panned {pan:.2}",
        runtime.splash_centre
    );
    let first = &runtime.ai[turrets[0]].mech;
    assert_eq!(first.power.state, mercs_sim::movement::power::RUNNING);
    assert_eq!(first.position, post, "a turret does not move");
    // The bearing to the player less the turret's own heading.
    let bearing = 5_000.0f32.atan2(2_500.0).to_degrees();
    let off = (bearing - first.heading_degrees - pan).rem_euclid(360.0);
    assert!(
        !(1.0..=359.0).contains(&off),
        "the turret is panned {pan} from a heading of {}, not onto the player at {bearing}",
        first.heading_degrees
    );
    assert!(fired > 0, "the turrets fired nothing");

    // **Die.** Shots from the player into each turret's body until it is
    // destroyed, through the ordinary impact path. This harness does not
    // measure the part boxes a hit resolves against (the client does), so a
    // hit takes the resolver's salted fallback over the eight sections; the
    // seven-tick cadence is one whose salts reach the centre torso.
    let source = runtime.player_shot_source();
    let mut blasts_near_turrets = 0;
    for tick in 0..6_000 {
        if tick % 7 == 0 {
            let from = Vector3 {
                x: runtime.pilots[0].mech.position.x,
                y: runtime.pilots[0].mech.position.y + 800.0,
                z: runtime.pilots[0].mech.position.z,
            };
            for (index, post) in turrets.iter().zip(&posts) {
                if runtime.ai[*index].mech.destroyed {
                    continue;
                }
                let d = [post.x - from.x, post.y + 250.0 - from.y, post.z - from.z];
                let length = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
                let _ = runtime.projectiles.spawn(mercs_sim::projectiles::Spawn {
                    position: from,
                    velocity: Vector3 {
                        x: d[0] / length * 200.0,
                        y: d[1] / length * 200.0,
                        z: d[2] / length * 200.0,
                    },
                    acceleration: Vector3::default(),
                    damage: 30.0,
                    heat_payload: 0.0,
                    source,
                    impact_effect: 1,
                    lifetime_ticks: 1_000,
                    cadence_remainder: 0,
                    weapon_type: 0,
                    streak: false,
                    carries_light: false,
                    target: None,
                });
            }
        }
        runtime.step(&MechInput::default());

        blasts_near_turrets += runtime
            .effects
            .live()
            .filter(|effect| effect.index == mercs_sim::effects::DEATH_INDEX as usize)
            .filter(|effect| {
                posts.iter().any(|post| {
                    (effect.position.x - post.x).abs() < 3_000.0
                        && (effect.position.z - post.z).abs() < 3_000.0
                })
            })
            .count();
    }
    for (index, post) in turrets.iter().zip(&posts) {
        let actor = &runtime.ai[*index];
        assert!(actor.mech.destroyed, "turret {index} survived");
        assert_eq!(actor.mech.position, *post, "a wreck stays put");
        let handle = runtime.actor_handles[actor.actor_index].expect("a handle");
        assert!(
            runtime
                .world
                .flags(handle)
                .is_some_and(|flags| flags.contains(ContactFlags::DESTRUCTION_B))
        );
    }
    assert_eq!(
        blasts_near_turrets, 0,
        "an emplacement's death lights no effect 13"
    );
    // The player star's destroy-the-turrets objective.
    let star = runtime.mission.player_star().expect("a player star");
    let objective = runtime.mission.objectives[star][4];
    assert_eq!(runtime.kinds[star][4], 0x2);
    assert_eq!(objective.status, Status::Succeeded);
}
