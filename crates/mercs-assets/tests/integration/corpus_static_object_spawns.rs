//! Which spawned actors are class 3 — the original's static objects, the one
//! class besides the shared movement family that registers a shadow mark —
//! over every mission scene in the archive.
//!
//! **Ignored by default.** It needs the original `MW2.PRJ`:
//!
//! ```text
//! MERCS_PRJ=".../MW2.PRJ" cargo test -p mercs-assets --test integration corpus_static_object_spawns:: -- --ignored --nocapture
//! ```
//!
//! The shadows document's open item asked what the world loader creates per
//! scenery record and whether it reaches class 3's constructor. Read
//! 2026-09-08: only the `GP` arm of the BWD dispatcher allocates an actor,
//! with the class from the chassis's `GP` chunk; the `GT` arm makes a
//! static-contact record and no actor, and the deferred placement
//! instantiation makes nodes. So the static objects that cast a shadow in
//! the original are exactly the spawned actors whose chassis is class 3,
//! and this counts them. See `docs/reverse-engineering/shadows.md`.

use std::collections::{BTreeMap, BTreeSet};

use mercs_assets::groups;
use mercs_assets::mission_runtime as assembly;
use mercs_formats::bwd;

fn archive() -> Vec<u8> {
    let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ is not set; point it at an archive");
    match std::fs::read(&path) {
        Ok(bytes) => bytes,
        Err(error) => panic!("MERCS_PRJ is set to {path:?} but could not be read: {error}"),
    }
}

/// The raw actor class a chassis `BWD` authors: the second `i16` of its `GP`
/// chunk's body, which is what the dispatcher matches against the class
/// table.
fn gp_class(chassis: &[u8]) -> Option<i16> {
    let file = bwd::parse(chassis).ok()?;
    let chunk = file.chunks.iter().find(|chunk| chunk.tag == "GP\0\0")?;
    let body = bwd::chunk_bytes(chassis, chunk).ok()?;
    // The chunk's bytes include its eight-byte header; the class is at
    // `+0x0A`.
    let at = body.get(0x0A..0x0C)?;
    Some(i16::from_le_bytes([at[0], at[1]]))
}

#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn every_scenes_class_3_spawns_are_counted() {
    let bytes = archive();
    let resources = assembly::bwd_resources(&bytes);
    let scenes = assembly::mission_scenes(&resources);
    assert!(scenes.len() > 100, "{} scenes", scenes.len());

    let mut per_class: BTreeMap<i16, usize> = BTreeMap::new();
    let mut class_3_chassis: BTreeSet<String> = BTreeSet::new();
    let mut scenes_with_class_3 = 0usize;
    let mut unclassed = 0usize;
    for scene in &scenes {
        let closure = assembly::closure_of(&resources, scene);
        if closure.is_empty() {
            continue;
        }
        let assembled = groups::assemble(&closure, |_| None);
        let mut here = 0usize;
        for member in &assembled.members {
            let name = member.chassis_resource.to_ascii_lowercase();
            let Some(class) = resources.get(&name).and_then(|bwd| gp_class(bwd)) else {
                unclassed += 1;
                continue;
            };
            *per_class.entry(class).or_default() += 1;
            if class == 3 {
                here += 1;
                class_3_chassis.insert(member.chassis_resource.to_ascii_uppercase());
            }
        }
        if here > 0 {
            scenes_with_class_3 += 1;
        }
        if scene == "lut4scn1" || scene == "bet1scn1" {
            println!(
                "{scene}: {here} class-3 spawns of {}",
                assembled.members.len()
            );
            assert_eq!(here, 0, "{scene} spawns no static object");
        }
    }
    println!(
        "spawns per class over {} scenes: {per_class:?}; {unclassed} with no chassis class",
        scenes.len()
    );
    println!(
        "{scenes_with_class_3} scenes spawn a class-3 actor; the class-3 chassis spawned: {class_3_chassis:?}"
    );
    let authored: BTreeSet<&str> = [
        "BUILDING", "DUMBTURT", "SAMSITE", "TURRETA", "TURRETB", "TURRETC", "TURRETD", "TURRETE",
        "TURRETF", "TURRETG", "TURRETH", "TURRETI", "TURRETJ",
    ]
    .into_iter()
    .collect();
    for chassis in &class_3_chassis {
        assert!(
            authored.contains(chassis.as_str()),
            "{chassis} is spawned as class 3 but the class table does not author it"
        );
    }
    // The measurement, held: 27 static objects over 13 of the 108 scenes,
    // from five of the thirteen class-3 chassis, and none on the two maps
    // the harness flies.
    assert_eq!(per_class.get(&3).copied().unwrap_or(0), 27);
    assert_eq!(scenes_with_class_3, 13);
    assert_eq!(
        class_3_chassis
            .iter()
            .map(String::as_str)
            .collect::<Vec<_>>(),
        ["BUILDING", "SAMSITE", "TURRETB", "TURRETE", "TURRETI"]
    );
    assert_eq!(unclassed, 0);
}
