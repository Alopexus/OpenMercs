#![cfg(feature = "instruments")]
// An instrument (the tests' audit, 2026-12-08): out of the suite, kept behind the
// crate's `instruments` feature; run it with `--features instruments -- --ignored`.
//! Which weapon sits in which slot, for every authored configuration.
//!
//! **Ignored by default**; it needs an original archive.
//!
//! ```text
//! MERCS_PRJ=".../MW2.PRJ" \
//!   cargo test -p mercs-app --test integration weapon_loadouts:: -- --ignored --nocapture
//! ```
//!
//! Reports the loadout of each shipped `(chassis, configuration)` pair by name,
//! in the slot order the trigger sees. **The names come from the authored
//! equipment codes, not from matching a `WeaponClass`** — forty of the sixty-six
//! records share a firing cycle with another and are separated only by their
//! range fields, so a search for matching fields picks the wrong variant more
//! often than not. See `mercs_sim::weapon_catalog`.
//!
//! Takes an optional filter through `MERCS_WEAPON` — a record name such as
//! `GAUSS` or `erPPC` — and then lists only the configurations carrying it, with
//! the slot number a player would press.

use std::collections::{BTreeMap, BTreeSet};

use crate::common::archive;
use mercs_formats::{bwd, mek, prj_directory};
use mercs_sim::weapon_catalog;

/// Every `(chassis, configuration)` pair any spawn record names.
fn authored_pairs(bytes: &[u8]) -> Vec<(String, String)> {
    let group = prj_directory::parse_group(bytes, "BWD").expect("BWD group should parse");
    let mut seen = BTreeSet::new();
    let mut pairs = Vec::new();
    for entry in &group.resources {
        let Ok(content) = prj_directory::resource_content(bytes, entry) else {
            continue;
        };
        let Ok(file) = bwd::parse(content) else {
            continue;
        };
        let Ok(records) = bwd::actor_spawn_records(content, &file) else {
            continue;
        };
        for record in records {
            let pair = (
                record.resource_name.to_ascii_uppercase(),
                record.configuration_name.to_ascii_uppercase(),
            );
            if seen.insert(pair.clone()) {
                pairs.push(pair);
            }
        }
    }
    pairs
}

/// One configuration's weapons, in slot order, as catalog records.
///
/// A code whose class is past the table is reported as `None` rather than
/// skipped, so the slot numbering stays the one the firing path uses.
fn loadout(
    bytes: &[u8],
    mek_id: u16,
) -> Option<Vec<Option<&'static weapon_catalog::CatalogEntry>>> {
    let group = prj_directory::parse_group(bytes, "MEK").ok()?;
    let entry = group.resources.iter().find(|e| e.id == mek_id)?;
    let content = prj_directory::resource_content(bytes, entry).ok()?;
    let config = mek::parse(content).ok()?;
    Some(
        config
            .weapons
            .iter()
            .map(|weapon| weapon_catalog::entry_at(weapon.weapon_class))
            .collect(),
    )
}

#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn every_authored_configuration_reports_its_weapons_by_slot() {
    let bytes = archive();
    let mek_group = prj_directory::parse_group(&bytes, "MEK").expect("MEK group should parse");
    let mek_ids: BTreeMap<String, u16> = mek_group
        .symbols
        .iter()
        .map(|s| (s.name.to_ascii_uppercase(), s.resource_id))
        .collect();

    let wanted = std::env::var("MERCS_WEAPON").ok();
    let pairs = authored_pairs(&bytes);
    println!("{} authored (chassis, configuration) pairs", pairs.len());
    if let Some(name) = &wanted {
        println!("listing only configurations carrying {name}");
    }

    let mut resolved = 0usize;
    let mut carrying = 0usize;
    let mut population: BTreeMap<&'static str, usize> = BTreeMap::new();

    for (chassis, configuration) in &pairs {
        let Some(mek_id) = mek_ids.get(configuration).copied() else {
            continue;
        };
        let Some(slots) = loadout(&bytes, mek_id) else {
            continue;
        };
        resolved += 1;
        for slot in slots.iter().flatten() {
            *population.entry(slot.name).or_default() += 1;
        }

        let matches = |name: &str| {
            slots
                .iter()
                .any(|slot| slot.is_some_and(|record| record.name.eq_ignore_ascii_case(name)))
        };
        if wanted.as_deref().is_some_and(|name| !matches(name)) {
            continue;
        }
        carrying += 1;

        let listed: Vec<String> = slots
            .iter()
            .enumerate()
            .map(|(index, slot)| match slot {
                Some(record) => {
                    let key = if index < 9 {
                        (b'1' + index as u8) as char
                    } else {
                        '-'
                    };
                    format!("{key}:{}", record.name)
                }
                None => format!("-:?{index}"),
            })
            .collect();
        println!("{chassis:9} {configuration:9} {}", listed.join(" "));
    }

    println!("\n{resolved} configurations resolved, {carrying} listed");
    println!("weapon population across every authored configuration:");
    let mut by_count: Vec<(&&str, &usize)> = population.iter().collect();
    by_count.sort_by(|a, b| b.1.cmp(a.1).then(a.0.cmp(b.0)));
    for (name, count) in by_count {
        println!("  {name:10} {count:4} mounts");
    }

    assert!(resolved > 0, "no configuration resolved at all");
}

/// Which chassis each scene hands the **player**, and what it carries.
///
/// A loadout is only reachable in play if some scene gives it to the player, and
/// the player Mech is authored per scene rather than chosen. This is how to find
/// a scene that puts a particular weapon under the trigger.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn every_scene_reports_the_chassis_it_hands_the_player() {
    use mercs_assets::mission_runtime as assembly;

    let bytes = archive();
    let mek_group = prj_directory::parse_group(&bytes, "MEK").expect("MEK group should parse");
    let mek_ids: BTreeMap<String, u16> = mek_group
        .symbols
        .iter()
        .map(|s| (s.name.to_ascii_uppercase(), s.resource_id))
        .collect();

    let wanted = std::env::var("MERCS_WEAPON").ok();
    let resources = assembly::bwd_resources(&bytes);
    let scenes = assembly::mission_scenes(&resources);
    println!("{} scenes", scenes.len());

    let mut listed = 0usize;
    for scene in &scenes {
        let closure = assembly::closure_of(&resources, scene);
        if closure.is_empty() {
            continue;
        }
        let groups = mercs_assets::groups::assemble(&closure, |_| None);
        let Some((_, report)) = assembly::assemble(
            &bytes,
            &closure,
            &groups,
            &|class| mercs_sim::weapon_catalog::class(class),
            stand_ins(),
        ) else {
            continue;
        };
        let configuration = report.player_configuration.to_ascii_uppercase();
        let Some(mek_id) = mek_ids.get(&configuration).copied() else {
            continue;
        };
        let Some(slots) = loadout(&bytes, mek_id) else {
            continue;
        };
        let matches = |name: &str| {
            slots
                .iter()
                .any(|slot| slot.is_some_and(|record| record.name.eq_ignore_ascii_case(name)))
        };
        if wanted.as_deref().is_some_and(|name| !matches(name)) {
            continue;
        }
        listed += 1;
        let names: Vec<String> = slots
            .iter()
            .enumerate()
            .map(|(index, slot)| {
                let key = if index < 9 {
                    (b'1' + index as u8) as char
                } else {
                    '-'
                };
                match slot {
                    Some(record) => format!("{key}:{}", record.name),
                    None => format!("{key}:?"),
                }
            })
            .collect();
        println!(
            "{scene:10} {:9} {:9} {}",
            report.player_chassis.to_ascii_uppercase(),
            configuration,
            names.join(" ")
        );
    }
    println!("{listed} scenes listed");
}

/// The client's own stand-ins, so a scene assembles the same way it does in play.
fn stand_ins() -> mercs_sim::mission_runtime::StandIns {
    mercs_sim::mission_runtime::StandIns {
        place_player_at_spawn: false,
        ..crate::common::stand_ins()
    }
}
