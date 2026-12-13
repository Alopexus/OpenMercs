//! **Starts inside a building: the census of every mission** (wave 5,
//! R11; `mercs_sim::spawn_beside`, `RULE` version 54, a placeholder).
//!
//! ```text
//! MERCS_PRJ=".../MW2.PRJ" cargo test -p mercs-app --release --test integration spawn_beside:: -- --ignored --nocapture
//! ```
//!
//! Every scene that carries a `STAR` is assembled as the client assembles
//! it (the player at his spawn, the world installed, the actors measured,
//! the ground relief off) and the runtime's own test,
//! [`spawn_beside::enclosures`], names each ground actor (and the player)
//! whose start lies inside a box collider: the scene, the actor, the
//! placement it lies in (resource and key), that box's size and how deep
//! inside. Each such scene is then flown idle twice for
//! [`WATCH_TICKS`]:
//! - **[`SpawnPlacement::Authored`]**, the original's: the tick each one
//!   leaves its box (pushed out through a wall by the swept query), if it
//!   does;
//! - **[`SpawnPlacement::Beside`]**, Enhanced's: where each was put and how
//!   far, and that none starts or ever stands inside a box in the run.

use crate::common::archive;
use mercs_app::geometry::measure_actors;
use mercs_app::world;
use mercs_assets::mission_runtime as assembly;
use mercs_sim::mech::MechInput;
use mercs_sim::mission_runtime::{MissionRuntime, StandIns};
use mercs_sim::spawn_beside::{self, SpawnPlacement};
use mercs_sim::weapons::WeaponClass;

/// Thirty seconds: bet4's two vehicles first move at 6.4 s.
const WATCH_TICKS: i32 = 5_430;

fn catalog(class: u32) -> Option<WeaponClass> {
    mercs_sim::weapon_catalog::class(class)
}

/// The client's stand-ins as far as a start needs (as `spawn_ground`'s).
fn stand_ins() -> StandIns {
    StandIns {
        spawn_fall_is_harmless: true,
        ..crate::common::stand_ins()
    }
}

/// One scene assembled as the client assembles it, under `rule`, with each
/// AI slot's label and each scenery entry's placement.
struct Assembled {
    runtime: MissionRuntime,
    labels: Vec<String>,
    keys: Vec<(String, i16)>,
}

fn assemble(bytes: &[u8], scene: &str, rule: SpawnPlacement) -> Option<Assembled> {
    let resources = assembly::bwd_resources(bytes);
    let closure = assembly::closure_of(&resources, scene);
    if closure.is_empty() {
        return None;
    }
    let mut groups = mercs_assets::groups::assemble(&closure, |_| None);
    // `MERCS_R14_FRAME=before` places every formation member as before
    // `RULE` version 64 (R14), the slot unconverted.
    if std::env::var("MERCS_R14_FRAME").is_ok_and(|v| v == "before") {
        groups.formation_frame = mercs_sim::formation::FormationFrame::Unconverted;
    }
    let (mut runtime, report) =
        assembly::assemble(bytes, &closure, &groups, &catalog, stand_ins())?;
    measure_actors(bytes, &mut runtime, &report);
    let scene_world = world::assemble(bytes, &closure);
    scene_world.install(&mut runtime, &report.statics);
    runtime.spawn_placement = rule;
    let labels = runtime
        .ai
        .iter()
        .map(|actor| {
            let label = report
                .actor_labels
                .get(actor.actor_index)
                .map(String::as_str)
                .unwrap_or_default();
            let chassis = report
                .actor_chassis
                .get(actor.actor_index)
                .map(String::as_str)
                .unwrap_or_default();
            if label.trim().is_empty() {
                chassis.to_owned()
            } else {
                format!("{label} ({chassis})")
            }
        })
        .collect();
    Some(Assembled {
        runtime,
        labels,
        keys: scene_world.scenery_keys.clone(),
    })
}

fn mech_of(runtime: &MissionRuntime, slot: Option<usize>) -> &mercs_sim::mech::MechState {
    match slot {
        None => &runtime.pilots[0].mech,
        Some(slot) => &runtime.ai[slot].mech,
    }
}

/// Whether `slot`'s swept query starts inside any box now.
fn inside_any(runtime: &MissionRuntime, slot: Option<usize>) -> Option<usize> {
    spawn_beside::enclosures(runtime)
        .iter()
        .find(|found| found.slot.ai() == slot)
        .map(|found| found.collider)
}

#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn every_start_inside_a_building_is_found_and_moved_beside_it_under_enhanced() {
    let bytes = archive();
    let resources = assembly::bwd_resources(&bytes);
    let scenes = assembly::mission_scenes(&resources);
    assert_eq!(scenes.len(), 108, "every scene with a STAR");
    let input = MechInput::default();
    let mut rows = 0;
    let mut scenes_with = 0;
    let mut failures: Vec<String> = Vec::new();
    println!(
        "scene\tslot\twho\tclass\tradius_m\tplacement\tbox_m (x by z by y)\tdepth_m\tauthored: leaves the box at tick\tbeside: moved_m\tto (x, z) m\tbeside: inside a box at any tick"
    );
    for scene in &scenes {
        let Some(authored) = assemble(&bytes, scene, SpawnPlacement::Authored) else {
            println!("{scene}\t(does not assemble)");
            continue;
        };
        let found = spawn_beside::enclosures(&authored.runtime);
        if found.is_empty() {
            continue;
        }
        scenes_with += 1;
        // The original's: when does each leave its box?
        let mut run = authored;
        let mut left: Vec<Option<i32>> = vec![None; found.len()];
        let start = run.runtime.tick;
        for _ in 0..WATCH_TICKS {
            run.runtime.step(&input);
            for (n, enclosed) in found.iter().enumerate() {
                if left[n].is_none()
                    && inside_any(&run.runtime, enclosed.slot.ai()) != Some(enclosed.collider)
                {
                    left[n] = Some(run.runtime.tick - start);
                }
            }
        }
        // Enhanced's: where each was put, and never inside a box after.
        let mut beside = assemble(&bytes, scene, SpawnPlacement::Beside).expect("assembles twice");
        beside.runtime.step(&input);
        let moved = beside.runtime.spawns_moved_beside.clone();
        let mut ever_inside: Vec<Option<(i32, usize)>> = vec![None; found.len()];
        for (n, enclosed) in found.iter().enumerate() {
            if let Some(collider) = inside_any(&beside.runtime, enclosed.slot.ai()) {
                ever_inside[n] = Some((1, collider));
            }
        }
        for _ in 1..WATCH_TICKS {
            beside.runtime.step(&input);
            for (n, enclosed) in found.iter().enumerate() {
                if ever_inside[n].is_none()
                    && let Some(collider) = inside_any(&beside.runtime, enclosed.slot.ai())
                {
                    ever_inside[n] = Some((beside.runtime.tick - start, collider));
                }
            }
        }
        for (n, enclosed) in found.iter().enumerate() {
            rows += 1;
            let mech = mech_of(&run.runtime, enclosed.slot.ai());
            let target = &run.runtime.scenery[enclosed.collider];
            let (resource, key) = run
                .keys
                .get(enclosed.collider)
                .cloned()
                .unwrap_or_else(|| ("?".to_owned(), -1));
            let who = enclosed
                .slot
                .ai()
                .map_or_else(|| "player".to_owned(), |slot| run.labels[slot].clone());
            let mine = moved.iter().find(|m| m.slot == enclosed.slot);
            let (moved_m, to) = mine.map_or(("-".to_owned(), "-".to_owned()), |m| {
                (
                    format!("{:.1}", m.distance() / 100.0),
                    m.to.map_or("none clear".to_owned(), |to| {
                        format!("({:.1}, {:.1})", to.x / 100.0, to.z / 100.0)
                    }),
                )
            });
            println!(
                "{scene}\t{}\t{who}\t{}\t{:.1}\t{resource} #{key}\t{:.1} by {:.1} by {:.1}\t{:.1}\t{}\t{moved_m}\t{to}\t{}",
                enclosed
                    .slot
                    .ai()
                    .map_or_else(|| "player".to_owned(), |s| s.to_string()),
                mech.spec.actor_class,
                mech.spec.collision_radius / 100.0,
                (target.max.x - target.min.x) / 100.0,
                (target.max.z - target.min.z) / 100.0,
                (target.max.y - target.min.y) / 100.0,
                enclosed.depth / 100.0,
                left[n].map_or("stays inside".to_owned(), |t| t.to_string()),
                ever_inside[n].map_or("never".to_owned(), |(t, c)| format!(
                    "tick {t} in {:?}",
                    beside.keys.get(c)
                )),
            );
            match mine {
                None => failures.push(format!(
                    "{scene} {:?}: not moved under Beside",
                    enclosed.slot
                )),
                Some(m) if m.to.is_none() => {
                    failures.push(format!("{scene} {:?}: no clear spot", enclosed.slot));
                }
                _ => {}
            }
            if let Some((tick, collider)) = ever_inside[n] {
                failures.push(format!(
                    "{scene} {:?}: inside {:?} at tick {tick} under Beside",
                    enclosed.slot,
                    beside.keys.get(collider)
                ));
            }
        }
        // Nobody else moved.
        for m in &moved {
            if !found.iter().any(|f| f.slot == m.slot) {
                failures.push(format!("{scene} {:?}: moved but not inside", m.slot));
            }
        }
    }
    println!("starts inside a building: {rows} in {scenes_with} scenes");
    for failure in &failures {
        println!("FAILED {failure}");
    }
    assert!(failures.is_empty(), "{} failures", failures.len());
    assert!(
        rows >= 2,
        "bet4's Armored Scout and SRM Carrier are among them"
    );
}

/// **What each start inside a building is ordered to do** (R11's
/// follow-up, the owner's "that sounds unintentional"): its group's mission
/// table, record by record (what it asks, mandatory or not, shown or not,
/// what it waits on, its key and its description), every other group's
/// record that names it, and, flown idle three minutes under the original's
/// placement, when it first moves, each state and working target it takes
/// and when it leaves its box. Printed, a reading for the decision whether
/// one is authored to wait hidden.
#[cfg(feature = "instruments")]
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn the_orders_of_each_start_inside_a_building() {
    let bytes = archive();
    let input = MechInput::default();
    for scene in ["bet2scn1", "bet3scn1", "bet4scn1", "bet5scn1"] {
        let resources = assembly::bwd_resources(&bytes);
        let closure = assembly::closure_of(&resources, scene);
        let tables = assembly::mission_tables(&closure);
        let mut run = assemble(&bytes, scene, SpawnPlacement::Authored).expect("assembles");
        let found = spawn_beside::enclosures(&run.runtime);
        for enclosed in &found {
            let Some(slot) = enclosed.slot.ai() else {
                continue;
            };
            let group = i32::from(run.runtime.ai[slot].group);
            println!(
                "== {scene} actor {slot} {} group {group} (player's group {:?}), state {}, order flags {:#x}, engage at will {}",
                run.labels[slot],
                run.runtime.mission.player_group,
                run.runtime.ai[slot].rules.state,
                run.runtime.ai[slot].order_flags,
                run.runtime.ai[slot].engage_at_will
            );
            for table in &tables {
                for (record, objective) in table.records.iter().enumerate() {
                    let own = table.group_index == group;
                    let names = i32::from(objective.target_group) == group;
                    if !own && !names {
                        continue;
                    }
                    println!(
                        "  {} group {} record {record}: kind {:#x} {:?} {:?} deps {:?} {:?} deadline {} key {:?} target ({}, {}) {:?}",
                        if own { "own" } else { "names it:" },
                        table.group_index,
                        objective.kind_mask,
                        objective.requirement,
                        objective.visibility,
                        objective.dependency_mode,
                        objective
                            .dependencies
                            .iter()
                            .map(|d| (d.relation, d.group, d.record))
                            .collect::<Vec<_>>(),
                        objective.deadline_seconds,
                        objective.key,
                        objective.target_group,
                        objective.target_record,
                        objective.description
                    );
                }
            }
        }
        let start = run.runtime.tick;
        let from: Vec<_> = run.runtime.ai.iter().map(|a| a.mech.position).collect();
        let mut seen: Vec<(i16, u16, bool, bool)> = run
            .runtime
            .ai
            .iter()
            .map(|a| (a.rules.state, a.rules.targets.working, false, true))
            .collect();
        for _ in 0..32_580 {
            run.runtime.step(&input);
            let tick = run.runtime.tick - start;
            for enclosed in &found {
                let Some(slot) = enclosed.slot.ai() else {
                    continue;
                };
                let actor = &run.runtime.ai[slot];
                let last = seen[slot];
                if actor.rules.state != last.0 || actor.rules.targets.working != last.1 {
                    println!(
                        "  tick {tick} actor {slot}: state {} -> {}, working {:#06x} -> {:#06x}",
                        last.0, actor.rules.state, last.1, actor.rules.targets.working
                    );
                }
                let p = actor.mech.position;
                let moved = (p.x - from[slot].x).hypot(p.z - from[slot].z) > 100.0;
                if moved && !last.2 {
                    println!("  tick {tick} actor {slot}: first moves a metre");
                }
                let inside =
                    inside_any(&run.runtime, enclosed.slot.ai()) == Some(enclosed.collider);
                if !inside && last.3 {
                    println!("  tick {tick} actor {slot}: out of its box");
                }
                seen[slot] = (
                    actor.rules.state,
                    actor.rules.targets.working,
                    last.2 || moved,
                    inside,
                );
            }
        }
        for enclosed in &found {
            let Some(slot) = enclosed.slot.ai() else {
                continue;
            };
            let p = run.runtime.ai[slot].mech.position;
            println!(
                "  end actor {slot}: at ({:.1}, {:.1}) m, destroyed {}, state {}",
                p.x / 100.0,
                p.z / 100.0,
                run.runtime.ai[slot].mech.destroyed,
                run.runtime.ai[slot].rules.state
            );
        }
    }
}
