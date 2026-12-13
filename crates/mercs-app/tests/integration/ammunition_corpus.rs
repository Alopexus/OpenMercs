//! What every shipped configuration's ammunition records actually size.
//!
//! **Ignored by default**; it needs an original archive.
//!
//! ```text
//! MERCS_PRJ=".../MW2.PRJ" \
//!   cargo test -p mercs-app --test integration ammunition_corpus:: -- --ignored --nocapture
//! ```
//!
//! The capacity rule is recovered — `0x10030534` walks a configuration's
//! ammunition records, computes `rounds_per_ton x projectiles_per_cycle` from the
//! catalog for each, and adds it to the bin its **class** owns. This measures that
//! rule against the whole corpus rather than against a fixture, because the two
//! places it could still be wrong are both corpus questions: whether every
//! authored record resolves to a catalog class at all, and whether any class
//! reaches a figure the original's sixteen-bit per-ton store could not hold.
//!
//! It reports the resources it could not parse as well as the ones it could.
//! `docs/formats/mek.md` records 292 parsed resources carrying 669 ammunition
//! records against the 291 and 663 this path reaches; the difference is one
//! resource this parser rejects and that one accepts, and the listing is here so
//! the next reader can see which rather than wonder.
//!
//! See `mercs_sim::ammunition` and `docs/behavior/weapons-and-projectiles.md`.

use std::collections::BTreeMap;

use crate::common::archive;
use mercs_formats::{mek, prj_directory};
use mercs_sim::ammunition::{self, Bin};
use mercs_sim::weapon_catalog::{self, CATALOG_LEN};

/// One class's presence in the corpus: how many records name it, and over how
/// many configurations.
#[derive(Default)]
struct Population {
    records: usize,
    configurations: usize,
    largest_bin: i32,
}

#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn every_authored_ammunition_record_sizes_a_bin_the_original_could_hold() {
    let bytes = archive();
    let group = prj_directory::parse_group(&bytes, "MEK").expect("MEK group should parse");

    let mut population: BTreeMap<u32, Population> = BTreeMap::new();
    let mut configurations = 0usize;
    let mut records = 0usize;
    let mut unresolved: Vec<u32> = Vec::new();
    let mut failed: Vec<(u16, String)> = Vec::new();
    let mut energy_classes: Vec<u32> = Vec::new();

    for entry in &group.resources {
        let Ok(content) = prj_directory::resource_content(&bytes, entry) else {
            continue;
        };
        let config = match mek::parse(content) {
            Ok(config) => config,
            Err(error) => {
                failed.push((entry.id, format!("{error:?}")));
                continue;
            }
        };
        configurations += 1;

        // The same fold the construction does: one bin per class, one record a ton.
        let mut tons: BTreeMap<u32, i32> = BTreeMap::new();
        for round in &config.ammunition {
            records += 1;
            let class = round.weapon_code / 100;
            if weapon_catalog::entry_at(class).is_none() {
                if !unresolved.contains(&class) {
                    unresolved.push(class);
                }
                continue;
            }
            if !ammunition::needs_a_bin(class) && !energy_classes.contains(&class) {
                energy_classes.push(class);
            }
            *tons.entry(class).or_default() += 1;
        }

        for (class, tons) in tons {
            let Some(record) = weapon_catalog::entry_at(class) else {
                continue;
            };
            let held = Bin::capacity_for(
                record.class.ammunition_per_ton,
                record.class.projectiles_per_cycle,
                tons,
            );
            let slot = population.entry(class).or_default();
            slot.records += tons as usize;
            slot.configurations += 1;
            slot.largest_bin = slot.largest_bin.max(held);
        }
    }

    println!(
        "{} MEK resources, {configurations} parsed, {records} ammunition records",
        group.resources.len()
    );
    if !failed.is_empty() {
        println!("resources that did not parse: {failed:?}");
    }
    println!();
    println!(
        "{:<10} {:>7} {:>7} {:>8} {:>8} {:>10}",
        "class", "recs", "configs", "per ton", "cycle", "largest"
    );
    for (class, slot) in &population {
        let record = weapon_catalog::entry_at(*class).expect("resolved above");
        let per_ton = Bin::capacity_for(
            record.class.ammunition_per_ton,
            record.class.projectiles_per_cycle,
            1,
        );
        println!(
            "{:<10} {:>7} {:>7} {:>8} {:>8} {:>10}",
            record.name,
            slot.records,
            slot.configurations,
            per_ton,
            record.class.projectiles_per_cycle,
            slot.largest_bin
        );
    }
    println!();

    assert!(
        unresolved.is_empty(),
        "ammunition records name classes past the {CATALOG_LEN}-record catalog: {unresolved:?}"
    );

    // **Every class the archive feeds needs a bin.** An energy record would build
    // one holding a negative count rather than an unlimited one — see
    // `Bin::capacity_for` — so the gate that drops it is the only thing between
    // that and a weapon that reads as permanently dry.
    println!("ammunition records naming an energy class: {energy_classes:?}");
    assert!(
        energy_classes.is_empty(),
        "an energy class is fed by the archive, which the negative product does not survive"
    );

    // **The original stores the per-ton figure in a word and reads it back signed.**
    // Nothing the archive carries comes near the edge, which is what makes leaving
    // the narrowing out safe.
    for class in population.keys() {
        let record = weapon_catalog::entry_at(*class).expect("resolved above");
        let per_ton = Bin::capacity_for(
            record.class.ammunition_per_ton,
            record.class.projectiles_per_cycle,
            1,
        );
        assert!(
            i16::try_from(per_ton).is_ok(),
            "{} holds {per_ton} a ton, past the original's signed word",
            record.name
        );
    }

    // **A bin holds whole salvos.** The cycle factor is what makes this true, and
    // it is the check that caught the straight product: without it a launcher
    // could carry less than one salvo however many tons it was given.
    for (class, slot) in &population {
        let record = weapon_catalog::entry_at(*class).expect("resolved above");
        let cycle = record.class.projectiles_per_cycle;
        assert!(
            slot.largest_bin >= cycle,
            "{} holds {} against a cycle of {cycle}",
            record.name,
            slot.largest_bin
        );
        assert_eq!(
            slot.largest_bin % cycle,
            0,
            "{} holds {} which is not a whole number of salvos",
            record.name,
            slot.largest_bin
        );
    }

    assert!(records > 0, "the archive should author ammunition");
}
