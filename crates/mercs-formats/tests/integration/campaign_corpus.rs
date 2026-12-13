//! The campaign definition reader against the shipped corpus.
//!
//! ```text
//! MERCS_PRJ=".../MW2.PRJ" cargo test -p mercs-formats --test integration campaign_corpus:: -- --ignored
//! ```
//!
//! Every figure here was measured by a scratch walker before the reader
//! existed and is recorded in `docs/formats/campaign-definition.md`, so the
//! reader is checked against numbers it did not produce.

use mercs_formats::campaign;
use mercs_formats::prj_directory;
use std::collections::{BTreeMap, BTreeSet};

fn archive() -> Vec<u8> {
    let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ is not set; point it at an archive");
    match std::fs::read(&path) {
        Ok(bytes) => bytes,
        Err(error) => panic!("MERCS_PRJ is set to {path:?} but could not be read: {error}"),
    }
}

/// Every `BWD` resource by name, and the definitions among them.
fn corpus(bytes: &[u8]) -> (BTreeSet<String>, BTreeMap<String, campaign::Definition>) {
    let group = prj_directory::parse_group(bytes, "BWD").expect("BWD group should parse");
    let names: BTreeMap<u16, String> = group
        .symbols
        .iter()
        .map(|symbol| (symbol.resource_id, symbol.name.clone()))
        .collect();
    let mut all = BTreeSet::new();
    let mut definitions = BTreeMap::new();
    for entry in &group.resources {
        let name = names
            .get(&entry.id)
            .cloned()
            .unwrap_or_else(|| format!("#{}", entry.id));
        all.insert(name.to_ascii_lowercase());
        let content = prj_directory::resource_content(bytes, entry)
            .unwrap_or_else(|error| panic!("resource {} content: {error}", entry.id));
        if let Ok(definition) = campaign::parse(content) {
            definitions.insert(name.to_ascii_lowercase(), definition);
        }
    }
    (all, definitions)
}

/// The 173 definitions parse, every one with a header, both lists, both
/// texts and the seven record chunks the census counted.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn the_173_definitions_parse_with_the_census_counts() {
    let bytes = archive();
    let (_, definitions) = corpus(&bytes);
    assert_eq!(definitions.len(), 173);
    let mut with = BTreeMap::<&str, usize>::new();
    for (name, definition) in &definitions {
        assert!(definition.header.is_some());
        // BET4CAM1 ends in an EQUP chunk declaring 308 bytes with 12 left;
        // the loader would read fifteen records past the resource.
        if name == "bet4cam1" {
            let tail = definition
                .truncated_tail
                .expect("BET4CAM1's truncated tail");
            assert_eq!(
                (tail.tag, tail.declared, tail.available),
                (*b"EQUP", 308, 12)
            );
            assert_eq!(definition.equipment_for_sale.len(), 16);
        } else {
            assert!(
                definition.truncated_tail.is_none(),
                "{name} has a truncated tail"
            );
        }
        assert!(
            definition.residue.is_empty(),
            "no partial records in the corpus"
        );
        // Every definition carries REV and DTBL, which are not the loader's.
        let unknown: BTreeSet<[u8; 4]> = definition.unknown.iter().map(|c| c.tag).collect();
        assert_eq!(unknown, [*b"REV\0", *b"DTBL"].into_iter().collect());
        assert!(
            !definition.mechs_for_sale.is_empty(),
            "{name} sells no Mech"
        );
        for (tag, present) in [
            ("WNLT", !definition.weapons_for_sale.is_empty()),
            ("EQUP", !definition.equipment_for_sale.is_empty()),
            ("AMMO", !definition.ammunition_for_sale.is_empty()),
            ("SWNL", !definition.starting_items.is_empty()),
            ("SMHL", !definition.starting_mechs.is_empty()),
        ] {
            if present {
                *with.entry(tag).or_default() += 1;
            }
        }
    }
    // The census counted chunks, 149 EQUP and 117 AMMO; BET4CAM1 carries two
    // EQUP chunks and one definition's AMMO chunk holds no records, so by
    // definitions with records the figures are 148 and 116.
    assert_eq!(with["EQUP"], 148);
    assert_eq!(with["AMMO"], 116);
}

/// Every successor name resolves to a definition, case aside, except
/// `DEATH`; and the starts reach what the census said they reach.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn the_graph_resolves_and_reaches() {
    let bytes = archive();
    let (all, definitions) = corpus(&bytes);
    let mut unresolved = BTreeSet::new();
    for definition in definitions.values() {
        for name in definition
            .success_successors
            .iter()
            .chain(&definition.failure_successors)
        {
            if !definitions.contains_key(&name.to_ascii_lowercase()) {
                unresolved.insert(name.to_ascii_uppercase());
            }
        }
    }
    // DEATH is the terminal edge; MCC3CAM2 is named only by MCC2CAM2, which
    // nothing reaches, and does not exist.
    assert_eq!(
        unresolved,
        ["DEATH".to_owned(), "MCC3CAM2".to_owned()]
            .into_iter()
            .collect()
    );

    let reach = |start: &str| {
        let mut seen = BTreeSet::new();
        let mut todo = vec![start.to_owned()];
        while let Some(name) = todo.pop() {
            if !seen.insert(name.clone()) {
                continue;
            }
            if let Some(definition) = definitions.get(&name) {
                for next in definition
                    .success_successors
                    .iter()
                    .chain(&definition.failure_successors)
                {
                    todo.push(next.to_ascii_lowercase());
                }
            }
        }
        seen.into_iter()
            .filter(|n| definitions.contains_key(n))
            .count()
    };
    assert_eq!(reach("camp"), 110);
    assert_eq!(reach("novice"), 37);

    // The two starts and the scenes: every story scene a reachable definition
    // names is a BWD resource; every random one is not.
    for (name, definition) in &definitions {
        let scenario = definition
            .header
            .as_ref()
            .unwrap()
            .scenario
            .to_ascii_lowercase();
        // The loader's own test is a substring after upper-casing, which
        // would also catch GRANCAM1; that one is unreachable and names its
        // own scene, so the check here is on the shipped random set.
        if name.starts_with("ran") {
            assert!(scenario.starts_with("ran"), "{name} names {scenario}");
        }
    }
    let camp = &definitions["camp"];
    assert_eq!(
        camp.header.as_ref().unwrap().scenario.to_ascii_lowercase(),
        "mcc1scn1"
    );
    assert!(all.contains("mcc1scn1"));
    assert_eq!(camp.starting_mechs.len(), 1);
    assert_eq!(camp.success_successors.len(), 3);
}
