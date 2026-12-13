//! An included resource is placed by the `BLKX` accumulator standing before it.
//!
//! **Ignored by default**; it needs an original archive.
//!
//! ```text
//! MERCS_PRJ=".../MW2.PRJ" cargo test -p mercs-assets --test integration corpus_include_transform:: -- --ignored --nocapture
//! ```
//!
//! The mechanism is one global and an include arm that does not touch it:
//! `0x1005EF87` writes the accumulator to `0x1009FC00`, `0x1005EA6E` captures it
//! into a block and restores the compiled default from `0x1009FC28`, and the
//! `INCL` arm at `0x100731B0` neither saves nor clears it. See
//! `docs/formats/bwd-world-construction.md`.
//!
//! **What is guarded here is the thing that was wrong and the thing that is easy
//! to get wrong again.** Resolving each resource of a closure from the compiled
//! default loses every include's transform; resolving a resource *whole* before
//! descending into its includes loses almost as much, because it hands each
//! include the last `BLKX` in the file instead of the one standing before it. The
//! second fault passes any test that only asks whether a transform was applied,
//! so the assertions below name which transform reached which instance.

use std::collections::{BTreeMap, BTreeSet};

use mercs_assets::{mission_runtime, scene};
use mercs_formats::{bwd, bwd_graph, bwd_scene, prj_directory};

fn archive() -> Vec<u8> {
    let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ is not set; point it at an archive");
    match std::fs::read(&path) {
        Ok(bytes) => bytes,
        Err(error) => panic!("MERCS_PRJ is set to {path:?} but could not be read: {error}"),
    }
}

/// The four `rec1are2` instances of the compound mission, in chunk order, as the
/// specification's table records them.
const COMPOUND_HANGARS: [([i32; 3], f64); 4] = [
    ([-126_100, 0, -48_300], 45.0),
    ([-127_100, 0, -62_300], 135.0),
    ([-134_100, 0, -43_500], 0.0),
    ([-134_100, 0, -65_300], 180.0),
];

#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn the_compounds_four_hangars_each_take_their_own_transform() {
    let bytes = archive();
    let resources = mission_runtime::bwd_resources(&bytes);
    let closure = mission_runtime::closure_of(&resources, "rec1scn1");
    let resolved = scene::resolve_closure(&closure);

    let mut hangars = Vec::new();
    for entry in &resolved {
        if !entry.name.eq_ignore_ascii_case("rec1are2") {
            continue;
        }
        let resolution = entry
            .resolution
            .as_ref()
            .expect("a hangar resource should resolve");
        assert_eq!(
            resolution.blocks.len(),
            1,
            "rec1are2 opens one block, and that one block is what the include places"
        );
        hangars.push(resolution.blocks[0].clone());
    }
    assert_eq!(
        hangars.len(),
        4,
        "the compound instances its hangar four times"
    );

    for (index, (translation, rotation)) in COMPOUND_HANGARS.iter().enumerate() {
        let block = &hangars[index];
        assert!(
            block.transform_carried,
            "hangar {index} is placed by a `BLKX` in rec1wld1, not by one of its own"
        );
        assert_eq!(
            block.transform.translation, *translation,
            "hangar {index} took the wrong `BLKX`; a walk that descends only after \
             reading a resource whole gives every include the last one in the file"
        );
        assert_eq!(
            block.transform.rotation_degrees()[1],
            *rotation,
            "hangar {index} took the wrong rotation"
        );
    }

    // All four are distinct places. This is the assertion the defect failed: they
    // stood on top of each other at the world origin.
    let places: BTreeSet<[i32; 3]> = hangars
        .iter()
        .map(|block| block.transform.translation)
        .collect();
    assert_eq!(places.len(), 4, "the four hangars stand in four places");
}

#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn no_mission_closure_loses_a_block_transform() {
    let bytes = archive();
    let resources = mission_runtime::bwd_resources(&bytes);
    let scenes = mission_runtime::mission_scenes(&resources);
    assert_eq!(scenes.len(), 108, "the archive's mission scenes");

    let mut lost: BTreeMap<String, usize> = BTreeMap::new();
    let mut placed = 0usize;
    let mut scenes_placing = 0usize;
    for name in &scenes {
        let closure = mission_runtime::closure_of(&resources, name);
        let resolved = scene::resolve_closure(&closure);
        let mut here = 0usize;
        for entry in &resolved {
            let Some(resolution) = entry.resolution.as_ref() else {
                continue;
            };
            let discarded = resolution
                .issues
                .iter()
                .filter(|issue| {
                    matches!(issue, bwd_scene::SceneIssue::BlockTransformDiscarded { .. })
                })
                .count();
            if discarded > 0 {
                *lost.entry(name.clone()).or_default() += discarded;
            }
            here += resolution
                .blocks
                .iter()
                .filter(|block| block.transform_carried)
                .count();
        }
        if here > 0 {
            scenes_placing += 1;
            placed += here;
        }
    }
    println!(
        "{placed} placed includes across {scenes_placing} of {} scenes",
        scenes.len()
    );
    assert!(
        lost.is_empty(),
        "every `BLKX` in a mission closure is consumed by the include that follows it, \
         but these scenes dropped one: {lost:?}"
    );
    assert_eq!(
        (placed, scenes_placing),
        (74, 40),
        "the archive's 74 `BLKX`-before-`INCL` pairs, in 40 of its 108 mission scenes"
    );
}

#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn what_the_archive_asks_of_a_placed_include() {
    // The three facts that make the remaining questions moot rather than merely
    // unlikely, so a later revision that needs them can see them fail. See the
    // corpus table in the specification.
    let bytes = archive();
    let group = prj_directory::parse_group(&bytes, "BWD").expect("the BWD group");
    let by_id: BTreeMap<u16, &prj_directory::PrjResourceEntry> =
        group.resources.iter().map(|e| (e.id, e)).collect();
    let mut all: BTreeMap<String, Vec<u8>> = BTreeMap::new();
    for symbol in &group.symbols {
        let Some(entry) = by_id.get(&symbol.resource_id) else {
            continue;
        };
        let Ok(content) = prj_directory::resource_content(&bytes, entry) else {
            continue;
        };
        all.insert(bwd_graph::fold_name(&symbol.name), content.to_vec());
    }

    let mut targets: BTreeSet<String> = BTreeSet::new();
    let mut includes_in_a_block_scope = Vec::new();
    for (name, content) in &all {
        let Ok(file) = bwd::parse(content) else {
            continue;
        };
        let Ok(references) = bwd::resource_references(content, &file) else {
            continue;
        };
        let mut pending = false;
        let mut depth = 0usize;
        for chunk in &file.chunks {
            match chunk.tag.as_str() {
                bwd_scene::BLOCK_TRANSFORM_TAG => pending = true,
                bwd_scene::BLOCK_TAG => {
                    pending = false;
                    depth += 1;
                }
                bwd_scene::BLOCK_END_TAG => depth = depth.saturating_sub(1),
                bwd_scene::INCLUDE_TAG => {
                    if depth > 0 {
                        includes_in_a_block_scope.push(name.clone());
                    }
                    if pending {
                        pending = false;
                        if let Some(reference) =
                            references.iter().find(|r| r.chunk_offset == chunk.offset)
                        {
                            targets.insert(bwd_graph::fold_name(&reference.name));
                        }
                    }
                }
                _ => {}
            }
        }
    }

    assert_eq!(targets.len(), 66, "distinct resources an `INCL` places");
    assert!(
        includes_in_a_block_scope.is_empty(),
        "no `INCL` stands inside an open block scope, so a placed include's blocks \
         never have to nest in the including resource's: {includes_in_a_block_scope:?}"
    );

    let mut with_own_transform = Vec::new();
    let mut with_own_include = Vec::new();
    let mut wrong_block_count = Vec::new();
    let mut contacts = 0usize;
    let mut resources_with_contacts = 0usize;
    for target in &targets {
        let Some(content) = all.get(target) else {
            panic!("a placed include names a resource the archive does not carry: {target}");
        };
        let file = bwd::parse(content).expect("a placed include parses");
        let mut blocks = 0usize;
        let mut here_contacts = 0usize;
        for chunk in &file.chunks {
            match chunk.tag.as_str() {
                bwd_scene::BLOCK_TAG => blocks += 1,
                bwd_scene::BLOCK_TRANSFORM_TAG => with_own_transform.push(target.clone()),
                bwd_scene::INCLUDE_TAG => with_own_include.push(target.clone()),
                "GT\0\0" => here_contacts += 1,
                _ => {}
            }
        }
        if blocks != 1 {
            wrong_block_count.push((target.clone(), blocks));
        }
        if here_contacts > 0 {
            resources_with_contacts += 1;
            contacts += here_contacts;
        }
    }

    assert!(
        wrong_block_count.is_empty(),
        "every placed include opens exactly one block, so the accumulator places \
         the whole resource: {wrong_block_count:?}"
    );
    assert!(
        with_own_transform.is_empty(),
        "no placed include carries a `BLKX` of its own, which is why whether an \
         inner one composes or replaces never arises: {with_own_transform:?}"
    );
    assert!(
        with_own_include.is_empty(),
        "no placed include includes anything itself: {with_own_include:?}"
    );
    assert_eq!(
        (contacts, resources_with_contacts),
        (224, 45),
        "the static contacts that travel with a placed building"
    );
}
