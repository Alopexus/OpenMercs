#![cfg(feature = "instruments")]
// An instrument (the tests' audit, 2026-12-08): out of the suite, kept behind the
// crate's `instruments` feature; run it with `--features instruments -- --ignored`.
//! Why a lance jams against scenery when the player is placed: a scratch
//! diagnostic.
//!
//! ```text
//! MERCS_PRJ=".../MW2.PRJ" cargo test -p mercs-app --test integration avoidance_diagnostic:: -- --ignored --nocapture
//! ```
//!
//! `MERCS_SCENE`, `MERCS_TICKS` and `MERCS_PLACE_PLAYER` select what to look at;
//! the defaults are the case the handover names, `bet3scn1` with the player
//! where the mission puts him.

use crate::common::archive;
use mercs_app::geometry::measure_actors;
use mercs_app::world;
use mercs_assets::mission_runtime as assembly;
use mercs_sim::mech::MechInput;
use mercs_sim::mission_runtime::StandIns;
use mercs_sim::weapons::WeaponClass;
use std::collections::BTreeMap;

fn catalog(class: u32) -> Option<WeaponClass> {
    mercs_sim::weapon_catalog::class(class)
}

fn stand_ins(place: bool) -> StandIns {
    StandIns {
        place_player_at_spawn: place,
        // Mirrors the client: the stand-in is on unless asked for the module's
        // own behaviour, so a probe run reads what a flight would show.
        spawn_fall_is_harmless: !std::env::var("MERCS_SPAWN_FALL")
            .is_ok_and(|v| v.trim() == "harmful"),
        ..crate::common::stand_ins()
    }
}

#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn avoidance_diagnostic() {
    let bytes = archive();
    let resources = assembly::bwd_resources(&bytes);
    let scene = std::env::var("MERCS_SCENE").unwrap_or_else(|_| "bet3scn1".to_string());
    let place = std::env::var("MERCS_PLACE_PLAYER").is_ok_and(|v| v == "1");
    let ticks: u32 = std::env::var("MERCS_TICKS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(40_000);
    let closure = assembly::closure_of(&resources, &scene);
    let groups = mercs_assets::groups::assemble(&closure, |_| None);
    let (mut runtime, report) =
        assembly::assemble(&bytes, &closure, &groups, &catalog, stand_ins(place))
            .expect("assembles");
    measure_actors(&bytes, &mut runtime, &report);
    let scene_world = world::assemble(&bytes, &closure);
    scene_world.install(&mut runtime, &report.statics);

    if std::env::var("MERCS_SNAP").is_ok_and(|v| v == "1") {
        runtime.pilots[0].mech.horizontal_velocity_snap = true;
        for actor in &mut runtime.ai {
            actor.mech.horizontal_velocity_snap = true;
        }
    }
    let drive_player = std::env::var("MERCS_DRIVE_PLAYER").is_ok_and(|v| v == "1");
    let count = runtime.ai.len();
    let spawns: Vec<_> = runtime.ai.iter().map(|a| a.mech.position).collect();
    let player_spawn = runtime.pilots[0].mech.position;
    let mut states: Vec<BTreeMap<i16, u64>> = vec![BTreeMap::new(); count];
    let mut contact_ticks = vec![0u64; count];
    let mut avoiding_ticks = vec![0u64; count];
    let mut side_held_ticks = vec![0u64; count];
    let mut travelled = vec![0f64; count];
    let mut last: Vec<_> = spawns.clone();
    let mut throttle_ticks = vec![0u64; count];

    println!("scene {scene}, player placed {place}, {count} actors, {ticks} ticks");
    println!(
        "player spawn ({:.0}, {:.0}), actor spawns at {:.0}..{:.0} from it",
        player_spawn.x,
        player_spawn.z,
        spawns
            .iter()
            .map(|s| ((s.x - player_spawn.x).powi(2) + (s.z - player_spawn.z).powi(2)).sqrt())
            .fold(f32::INFINITY, f32::min),
        spawns
            .iter()
            .map(|s| ((s.x - player_spawn.x).powi(2) + (s.z - player_spawn.z).powi(2)).sqrt())
            .fold(0.0, f32::max),
    );

    for (star, kinds) in runtime.kinds.iter().enumerate() {
        let group = runtime.mission.spec.stars.get(star).map(|s| s.group_index);
        println!(
            "star {star} (group {group:?}) kinds {:?}",
            kinds.iter().map(|k| format!("{k:#x}")).collect::<Vec<_>>()
        );
    }
    println!(
        "stars {:?} groups {:?}",
        runtime.mission.current_objective,
        runtime.ai.iter().map(|a| a.group).collect::<Vec<_>>(),
    );

    let mut transitions: Vec<Vec<(u32, i16)>> = vec![Vec::new(); count];
    let mut previous_state: Vec<i16> = runtime.ai.iter().map(|a| a.rules.state).collect();
    let mut objective_log: Vec<(u32, Vec<Option<usize>>)> =
        vec![(0, runtime.mission.current_objective.clone())];

    let watch: usize = std::env::var("MERCS_STAR")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(7);
    let dump = |m: &mercs_sim::mission::MissionState, tick: u32| {
        let Some(star) = m.spec.stars.get(watch) else {
            println!("  tick {tick}: no star {watch} in this scene");
            return;
        };
        println!("  tick {tick}: star {watch} objectives");
        for (i, (spec, state)) in star
            .objectives
            .iter()
            .zip(m.objectives[watch].iter())
            .enumerate()
        {
            println!(
                "    {i}: kind {:#x} req {:?} deps {:?}/{:?} -> {:?} visible {}",
                spec.kind_mask,
                spec.requirement,
                spec.dependency_mode,
                spec.dependencies,
                state.status,
                state.visible,
            );
        }
    };
    dump(&runtime.mission, 0);
    println!("  bound targets for star {watch}:");
    for (i, bound) in runtime.bound.get(watch).into_iter().flatten().enumerate() {
        let described: Vec<String> = bound
            .handles()
            .iter()
            .map(|h| {
                let p = runtime.world.position(*h);
                let r = runtime.world.marker_radius(*h);
                let d = p.map(|p| {
                    let (dx, dy, dz) = (
                        p.x - player_spawn.x,
                        p.y - player_spawn.y,
                        p.z - player_spawn.z,
                    );
                    (dx * dx + dy * dy + dz * dz).sqrt()
                });
                format!(
                    "{:?} at {p:?} radius {r:?} player-distance {d:?}",
                    h.family()
                )
            })
            .collect();
        if !described.is_empty() {
            println!("    record {i}: {described:?}");
        }
    }

    // `MERCS_SPAWN_PROBE=1`: the first ticks of the mission, per actor, for a
    // report of Mechs falling out of the sky onto their legs.
    if std::env::var("MERCS_SPAWN_PROBE").is_ok_and(|v| v == "1") {
        let structure = |m: &mercs_sim::mech::MechState| -> f32 {
            m.sections
                .iter()
                .map(|s| s.front_armor + s.rear_armor + s.internal)
                .sum()
        };
        let opening: Vec<f32> = runtime.ai.iter().map(|a| structure(&a.mech)).collect();
        println!(
            "spawn probe: player spawn y {:.1}",
            runtime.pilots[0].mech.position.y
        );
        println!("spawn probe: y at spawn, then every 200 ticks to 4000");
        // The true nearest surface under each spawn, ignoring the support band,
        // so the drop can be attributed to the band or to the world being empty.
        let under = |x: f32, z: f32| -> Option<f32> {
            let mut best: Option<f32> = None;
            let mut keep = |h: f32| {
                if best.is_none_or(|b: f32| h > b) {
                    best = Some(h);
                }
            };
            for b in runtime.support.boxes().iter().filter(|b| b.contains(x, z)) {
                keep(b.top);
            }
            for t in runtime.support.polygons() {
                // Point in triangle on the XZ plane, then the plane's height.
                let (a, b2, c) = (t[0], t[1], t[2]);
                let sign = |p: mercs_sim::movement::Vector3,
                            q: mercs_sim::movement::Vector3,
                            r: mercs_sim::movement::Vector3| {
                    (p.x - r.x) * (q.z - r.z) - (q.x - r.x) * (p.z - r.z)
                };
                let here = mercs_sim::movement::Vector3 { x, y: 0.0, z };
                let (d1, d2, d3) = (sign(here, a, b2), sign(here, b2, c), sign(here, c, a));
                let neg = d1 < 0.0 || d2 < 0.0 || d3 < 0.0;
                let pos = d1 > 0.0 || d2 > 0.0 || d3 > 0.0;
                if neg && pos {
                    continue;
                }
                let denom = (b2.z - c.z) * (a.x - c.x) + (c.x - b2.x) * (a.z - c.z);
                if denom.abs() < 1e-6 {
                    continue;
                }
                let l1 = ((b2.z - c.z) * (x - c.x) + (c.x - b2.x) * (z - c.z)) / denom;
                let l2 = ((c.z - a.z) * (x - c.x) + (a.x - c.x) * (z - c.z)) / denom;
                keep(l1 * a.y + l2 * b2.y + (1.0 - l1 - l2) * c.y);
            }
            best
        };
        println!(
            "  world: {} triangles, {} faces, {} backdrop",
            scene_world.triangles.len(),
            scene_world.faces.len(),
            scene_world.backdrop.len()
        );
        let ys: Vec<f32> = scene_world
            .triangles
            .iter()
            .flat_map(|t| [t.positions[0].y, t.positions[1].y, t.positions[2].y])
            .collect();
        if !ys.is_empty() {
            let lo = ys.iter().copied().fold(f32::INFINITY, f32::min);
            let hi = ys.iter().copied().fold(f32::NEG_INFINITY, f32::max);
            println!("  world triangle y range {lo:.0}..{hi:.0}");
        }
        println!(
            "  support: {} boxes, {} polygons",
            runtime.support.boxes().len(),
            runtime.support.polygons().len()
        );
        for (i, a) in runtime.ai.iter().enumerate() {
            let p = a.mech.position;
            println!(
                "  ai {i:2} spawn ({:9.0}, {:9.1}, {:9.0})  best box under it {:?}",
                p.x,
                p.y,
                p.z,
                under(p.x, p.z)
            );
        }
        let pp = runtime.pilots[0].mech.position;
        println!(
            "  player spawn ({:9.0}, {:9.1}, {:9.0})  best box under it {:?}",
            pp.x,
            pp.y,
            pp.z,
            under(pp.x, pp.z)
        );
        let mut landing: Vec<f32> = vec![0.0; runtime.ai.len()];
        let mut landed_at: Vec<Option<u32>> = vec![None; runtime.ai.len()];
        for tick in 1..=4_000u32 {
            runtime.step(&MechInput::default());
            for (i, a) in runtime.ai.iter().enumerate() {
                if let Some(d) = a.mech.last_landing_damage {
                    landing[i] = landing[i].max(d);
                    landed_at[i].get_or_insert(tick);
                }
            }
            if tick % 200 == 0 {
                let line: Vec<String> = runtime
                    .ai
                    .iter()
                    .enumerate()
                    .map(|(i, a)| {
                        format!(
                            "{i}:y{:.0}/v{:.1}/{}{}",
                            a.mech.position.y,
                            a.mech.motion_y.velocity,
                            if a.mech.supported { "S" } else { "-" },
                            if a.mech.destroyed { "X" } else { "" },
                        )
                    })
                    .collect();
                println!("  t{tick:4} {}", line.join("  "));
            }
        }
        for (i, a) in runtime.ai.iter().enumerate() {
            let lost = opening[i] - structure(&a.mech);
            println!(
                "  ai {i:2} lost {lost:8.1} of {:.1} durability, destroyed {},                  worst landing damage {:.1} at {:?}",
                opening[i], a.mech.destroyed, landing[i], landed_at[i]
            );
        }
        return;
    }

    let input = if drive_player {
        MechInput {
            throttle: 0.6,
            selected_weapon: Some(0),
            fire: true,
            ..MechInput::default()
        }
    } else {
        MechInput::default()
    };
    for tick in 1..=ticks {
        runtime.step(&input);
        if tick <= 3 {
            dump(&runtime.mission, tick);
        }
        if runtime.mission.current_objective != objective_log.last().unwrap().1 {
            objective_log.push((tick, runtime.mission.current_objective.clone()));
        }
        for (i, actor) in runtime.ai.iter().enumerate() {
            if actor.rules.state != previous_state[i] {
                if transitions[i].len() < 12 {
                    transitions[i].push((tick, actor.rules.state));
                }
                previous_state[i] = actor.rules.state;
            }
        }
        for (i, actor) in runtime.ai.iter().enumerate() {
            *states[i].entry(actor.rules.state).or_default() += 1;
            if actor.collision.collided() {
                contact_ticks[i] += 1;
            }
            if actor.avoidance.blocking.is_some() {
                avoiding_ticks[i] += 1;
            }
            if actor.avoidance.side != 0 {
                side_held_ticks[i] += 1;
            }
            if actor.input.throttle.abs() > 0.01 {
                throttle_ticks[i] += 1;
            }
            let p = actor.mech.position;
            let (dx, dz) = (p.x - last[i].x, p.z - last[i].z);
            travelled[i] += f64::from((dx * dx + dz * dz).sqrt());
            last[i] = p;
        }
    }

    for i in 0..count {
        let p = runtime.ai[i].mech.position;
        let net = ((p.x - spawns[i].x).powi(2) + (p.z - spawns[i].z).powi(2)).sqrt();
        println!(
            "ai {i:2}: states {:?}  contact {:6}  avoiding {:6}  side-held {:6}  throttle {:6}  travelled {:9.0}  net {:8.0}  manoeuvre {}",
            states[i],
            contact_ticks[i],
            avoiding_ticks[i],
            side_held_ticks[i],
            throttle_ticks[i],
            travelled[i],
            net,
            runtime.ai[i].manoeuvre.current,
        );
        println!("        first transitions {:?}", transitions[i]);
    }
    println!("objective changes {objective_log:?}");
}
