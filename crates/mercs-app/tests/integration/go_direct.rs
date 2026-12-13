#![cfg(feature = "instruments")]
// An instrument (the tests' audit, 2026-12-08): out of the suite, kept behind the
// crate's `instruments` feature; run it with `--features instruments -- --ignored`.
//! **An AI sent direct to a nav marker the mission authors unused** (wave 5,
//! R15; the owner's Q6c of stage 11, bet2's friendly tank: "it needs to get
//! moving towards Nav Alpha (which is a real nav point in that mission, at
//! least from the player's perspective and so the tank should be able to
//! use it too)").
//!
//! ```text
//! MERCS_PRJ=".../MW2.PRJ" cargo test -p mercs-app --release --test integration go_direct:: -- --ignored --nocapture
//! ```
//!
//! A work assignment of kind `0x20`, `0x100`, `0x200` or `0x400` puts an
//! actor in go-direct at the record's bound target. Where that is a nav
//! marker whose slot word (`NAVP +0x18`, marker `+0x00`) is authored zero,
//! the marker validator rejects it before it writes any solution (`-3`,
//! `0x10066F5D`; the 8-bit build's `0x1004C2E4`), so the resolver never
//! reads the marker's position.

use crate::common::archive;
use mercs_app::geometry::measure_actors;
use mercs_app::world;
use mercs_assets::mission_runtime as assembly;
use mercs_sim::ai::{AiState, TargetFamily, TargetHandle};
use mercs_sim::bet2_tank::{self, TankArmour, TankDrive};
use mercs_sim::mech::MechInput;
use mercs_sim::mission_runtime::{MissionRuntime, StandIns};
use mercs_sim::weapons::WeaponClass;

fn catalog(class: u32) -> Option<WeaponClass> {
    mercs_sim::weapon_catalog::class(class)
}

/// The client's stand-ins as far as a fight needs (as `start_inside`'s).
fn stand_ins() -> StandIns {
    StandIns {
        spawn_fall_is_harmless: true,
        ..crate::common::stand_ins()
    }
}

struct Assembled {
    runtime: MissionRuntime,
    labels: Vec<String>,
}

fn assemble(bytes: &[u8], scene: &str) -> Option<Assembled> {
    let resources = assembly::bwd_resources(bytes);
    let closure = assembly::closure_of(&resources, scene);
    if closure.is_empty() {
        return None;
    }
    let groups = mercs_assets::groups::assemble(&closure, |_| None);
    let (mut runtime, report) =
        assembly::assemble(bytes, &closure, &groups, &catalog, stand_ins())?;
    measure_actors(bytes, &mut runtime, &report);
    world::assemble(bytes, &closure).install(&mut runtime, &report.statics);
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
            format!("{} ({chassis})", label.trim())
        })
        .collect();
    Some(Assembled { runtime, labels })
}

/// R15's two rules, by the environment: `MERCS_R15_TANK_DRIVE=ordered` puts
/// bet2's friendly tank on its way as its orders send it;
/// `MERCS_R15_TANK=doubled` doubles its armour, `MERCS_R15_TANK=<n>`
/// multiplies it by n (R15r).
fn rules_from_environment(runtime: &mut MissionRuntime, scene: &str) {
    let drive = if std::env::var("MERCS_R15_TANK_DRIVE").is_ok_and(|v| v == "ordered") {
        TankDrive::Ordered
    } else {
        TankDrive::Held
    };
    let armour = match std::env::var("MERCS_R15_TANK").as_deref() {
        Ok("doubled") => TankArmour::Times(2),
        Ok(n) => n.parse().map_or(TankArmour::AsAuthored, TankArmour::Times),
        Err(_) => TankArmour::AsAuthored,
    };
    let doubled = bet2_tank::apply(runtime, scene, armour, drive);
    println!(
        "#tank {drive:?} {armour:?}: doubled {doubled:?}, ordered group {:?}",
        runtime.tank_drive_group
    );
}

/// What the census keeps per actor and marker: (first tick, ticks so, plan
/// distance moved so, in use, name).
type Seen = (i32, i32, f32, bool, String);

/// The marker an actor's working target names, when it is one.
fn marker_of(runtime: &MissionRuntime, slot: usize) -> Option<(u8, bool, String)> {
    let handle = TargetHandle(runtime.ai[slot].rules.targets.working);
    if handle.family() != Some(TargetFamily::NavigationMarker) {
        return None;
    }
    let marker = runtime.world.markers.get(i32::from(handle.slot()))?;
    let name = String::from_utf8_lossy(&marker.name)
        .trim_end_matches('\0')
        .to_owned();
    Some((handle.slot(), marker.in_use, name))
}

/// **bet2's friendly tank, traced** (R15): bet2scn1 flown with the player
/// idle at the start (`MERCS_R15_TICKS`, default five minutes; R15's rules
/// by the environment, as the census; `MERCS_R15_DIFFICULTY=medium` the
/// client's difficulty, whose friendly armour multiplier is the flight's),
/// once a second: each class 4 actor's position, state, working target,
/// armour left and whether it is destroyed.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn bet2s_tank_traced() {
    let bytes = archive();
    let ticks: i32 = std::env::var("MERCS_R15_TICKS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(54_300);
    let resources = assembly::bwd_resources(&bytes);
    let closure = assembly::closure_of(&resources, "bet2scn1");
    let groups = mercs_assets::groups::assemble(&closure, |_| None);
    let mut ins = stand_ins();
    if std::env::var("MERCS_R15_DIFFICULTY").is_ok_and(|v| v == "medium") {
        ins.difficulty = Some(mercs_sim::difficulty::Difficulty::Medium);
    }
    let (mut runtime, report) =
        assembly::assemble(&bytes, &closure, &groups, &catalog, ins).expect("bet2scn1 assembles");
    measure_actors(&bytes, &mut runtime, &report);
    world::assemble(&bytes, &closure).install(&mut runtime, &report.statics);
    rules_from_environment(&mut runtime, "bet2scn1");
    let tanks: Vec<usize> = (0..runtime.ai.len())
        .filter(|i| runtime.ai[*i].mech.spec.actor_class == 4)
        .collect();
    for (i, m) in runtime.world.markers.iter().enumerate() {
        println!(
            "#marker {i} {:?} in_use {} radius {:.0} flags {:#06x} at ({:.0}, {:.0}) m",
            String::from_utf8_lossy(&m.name).trim_end_matches('\0'),
            m.in_use,
            m.radius,
            m.flags.0,
            m.position.x / 100.0,
            m.position.z / 100.0
        );
    }
    for (star, spec) in runtime.mission.spec.stars.iter().enumerate() {
        for (record, objective) in spec.objectives.iter().enumerate() {
            let bound: Vec<String> = runtime
                .bound
                .get(star)
                .and_then(|s| s.get(record))
                .map(|b| {
                    b.handles()
                        .iter()
                        .map(|h| format!("{:#06x}", h.0))
                        .collect()
                })
                .unwrap_or_default();
            println!(
                "#record group {} record {record} kind {:#x} mode {} deadline {} bound {bound:?}",
                spec.group_index,
                objective.kind_mask,
                objective.assignment_mode,
                objective.deadline_seconds
            );
        }
    }
    let armour = |rt: &MissionRuntime, t: usize| -> f32 {
        rt.ai[t]
            .mech
            .sections
            .iter()
            .map(|s| s.front_armor + s.rear_armor)
            .sum()
    };
    println!("s\tslot\tgroup\tx_m\tz_m\tstate\ttarget\tarmour\tdestroyed");
    let input = MechInput::default();
    // `MERCS_R15_RULES_AT=<tick>,<tick>...` prints the friendly tank's rule
    // state (its saved excursions, layers, orders) at those ticks.
    let rules_at: Vec<i32> = std::env::var("MERCS_R15_RULES_AT")
        .ok()
        .map(|v| v.split(',').filter_map(|s| s.trim().parse().ok()).collect())
        .unwrap_or_default();
    for _ in 0..ticks {
        runtime.step(&input);
        if rules_at.contains(&runtime.tick) {
            for t in &tanks {
                if runtime.ai[*t].group == 4 {
                    println!(
                        "#rules tick {} slot {t}: {:?}; order flags {:#06x}",
                        runtime.tick, runtime.ai[*t].rules, runtime.ai[*t].order_flags
                    );
                }
            }
        }
        if runtime.tick % 181 != 0 {
            continue;
        }
        for t in &tanks {
            let a = &runtime.ai[*t];
            println!(
                "{}\t{t}\t{}\t{:.1}\t{:.1}\t{}\t{:#06x}\t{:.0}\t{}",
                runtime.tick / 181,
                a.group,
                a.mech.position.x / 100.0,
                a.mech.position.z / 100.0,
                a.rules.state,
                a.rules.targets.working,
                armour(&runtime, *t),
                a.mech.destroyed
            );
        }
    }
}

/// **Every record that sends a group direct to a marker not in use**, read
/// from the assembled tables (no flight): each group's record of a
/// go-direct kind (`0x20`, `0x100`, `0x200`, `0x400`) and every nav marker
/// it bound, with the marker's slot word, name and place, and the group's
/// actors; a row per marker not in use, counted against those in use.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn every_go_direct_record_at_a_marker_not_in_use() {
    let bytes = archive();
    let resources = assembly::bwd_resources(&bytes);
    let scenes = assembly::mission_scenes(&resources);
    println!("scene\tgroup\trecord\tkind\tmarker\tname\tin_use\tat_m\tactors");
    let (mut unused, mut used) = (0, 0);
    let mut scenes_unused = std::collections::BTreeSet::new();
    for scene in &scenes {
        let Some(run) = assemble(&bytes, scene) else {
            continue;
        };
        let rt = &run.runtime;
        for (star, spec) in rt.mission.spec.stars.iter().enumerate() {
            for (record, objective) in spec.objectives.iter().enumerate() {
                if !matches!(objective.kind_mask, 0x20 | 0x100 | 0x200 | 0x400) {
                    continue;
                }
                let Some(bound) = rt.bound.get(star).and_then(|s| s.get(record)) else {
                    continue;
                };
                for handle in bound.handles() {
                    if handle.family() != Some(TargetFamily::NavigationMarker) {
                        continue;
                    }
                    let Some(marker) = rt.world.markers.get(i32::from(handle.slot())) else {
                        continue;
                    };
                    if marker.in_use {
                        used += 1;
                        continue;
                    }
                    unused += 1;
                    scenes_unused.insert(scene.clone());
                    let actors: Vec<String> = rt
                        .ai
                        .iter()
                        .enumerate()
                        .filter(|(_, a)| i32::from(a.group) == spec.group_index)
                        .map(|(i, _)| run.labels[i].clone())
                        .collect();
                    println!(
                        "{scene}\t{}\t{record}\t{:#x}\t{}\t{}\t{}\t({:.0}, {:.0})\t{actors:?}",
                        spec.group_index,
                        objective.kind_mask,
                        handle.slot(),
                        String::from_utf8_lossy(&marker.name).trim_end_matches('\0'),
                        marker.in_use,
                        marker.position.x / 100.0,
                        marker.position.z / 100.0,
                    );
                }
            }
        }
    }
    println!(
        "go-direct records at a marker not in use: {unused} in {} scenes {:?}; at a marker in use: {used}",
        scenes_unused.len(),
        scenes_unused
    );
}

/// **Every actor sent direct to a marker not in use, over the corpus**: each
/// scene flown idle (`MERCS_R15_TICKS`, default five minutes), every AI actor
/// traced per tick; a row for each that enters go-direct at a nav marker
/// whose slot word is zero: when, which marker, how long it stays so, and how
/// far it goes (in plan) meanwhile. A row too for every go-direct at a marker
/// in use, counted, for the contrast. `MERCS_R15_SCENES` limits the scenes.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn every_go_direct_to_a_marker_not_in_use() {
    let bytes = archive();
    let resources = assembly::bwd_resources(&bytes);
    let scenes = assembly::mission_scenes(&resources);
    let only = std::env::var("MERCS_R15_SCENES").ok();
    let ticks: i32 = std::env::var("MERCS_R15_TICKS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(54_300);
    let input = MechInput::default();
    println!(
        "scene\tslot\tgroup\twho\tclass\tmarker\tname\tin_use\tfirst_s\tticks_so\tmoved_m_meanwhile\tdestroyed_s"
    );
    let (mut unused_actors, mut used_actors) = (0, 0);
    let mut scenes_unused = std::collections::BTreeSet::new();
    for scene in &scenes {
        if only
            .as_ref()
            .is_some_and(|o| !o.split(',').any(|s| s == scene))
        {
            continue;
        }
        let Some(mut run) = assemble(&bytes, scene) else {
            continue;
        };
        rules_from_environment(&mut run.runtime, scene);
        let rt = &mut run.runtime;
        let n = rt.ai.len();
        // Per actor and marker: (first tick, ticks so, plan distance moved so,
        // in use, name).
        let mut seen: Vec<std::collections::BTreeMap<u8, Seen>> = vec![Default::default(); n];
        let mut last: Vec<_> = rt.ai.iter().map(|a| a.mech.position).collect();
        let mut died: Vec<Option<i32>> = vec![None; n];
        for _ in 0..ticks {
            rt.step(&input);
            for slot in 0..n {
                let a = &rt.ai[slot];
                let p = a.mech.position;
                let moved = (p.x - last[slot].x).hypot(p.z - last[slot].z);
                last[slot] = p;
                if a.mech.destroyed {
                    died[slot].get_or_insert(rt.tick);
                    continue;
                }
                if a.rules.state != AiState::GoDirect as i16 {
                    continue;
                }
                if let Some((marker, in_use, name)) = marker_of(rt, slot) {
                    let e = seen[slot]
                        .entry(marker)
                        .or_insert((rt.tick, 0, 0.0, in_use, name));
                    e.1 += 1;
                    e.2 += moved;
                }
            }
        }
        for (slot, markers) in seen.iter().enumerate() {
            for (marker, (first, so, moved, in_use, name)) in markers {
                if *in_use {
                    used_actors += 1;
                } else {
                    unused_actors += 1;
                    scenes_unused.insert(scene.clone());
                }
                println!(
                    "{scene}\t{slot}\t{}\t{}\t{}\t{marker}\t{name}\t{in_use}\t{:.1}\t{so}\t{:.1}\t{}",
                    rt.ai[slot].group,
                    run.labels[slot],
                    rt.ai[slot].mech.spec.actor_class,
                    *first as f32 / 181.0,
                    moved / 100.0,
                    died[slot].map_or("-".to_owned(), |t| format!("{:.1}", t as f32 / 181.0)),
                );
            }
        }
    }
    println!(
        "go-direct at a marker not in use: {unused_actors} actor-markers in {} scenes {:?}; at a marker in use: {used_actors}",
        scenes_unused.len(),
        scenes_unused
    );
}
