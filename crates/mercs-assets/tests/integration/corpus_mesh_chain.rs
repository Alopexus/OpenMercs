//! A `POLY`'s chained blocks are alternatives, and exactly one is drawn.
//!
//! **Ignored by default**; it needs an original archive.
//!
//! ```text
//! MERCS_PRJ=".../MW2.PRJ" cargo test -p mercs-assets --test integration corpus_mesh_chain:: -- --ignored --nocapture
//! ```
//!
//! The loader hangs every block whose flags carry `0x1000` with `0x2000` clear
//! off one scene node in ascending key order, and the model draw `0x10055950`
//! walks that chain and takes **one** entry. Blocks with `0x2000` are parts of a
//! single model and are all drawn. `docs/formats/poly.md` has the recovery.
//!
//! **The defect this guards is invisible to a test that only counts faces.**
//! Concatenating a chain draws a model on top of the coarser models it is
//! supposed to be replaced by, which reads as extra structure rather than as
//! missing structure: the compound's fence appeared to have rubble heaped
//! against it, and the owner reported it from a flight. So the assertions below
//! name the block that must survive and the blocks that must not.

use std::collections::BTreeMap;

use mercs_assets::mesh;
use mercs_assets::scene::SCENE_BASIS;
use mercs_formats::poly::{self, FLAG_LINKAGE_VERTEX, FLAG_NAME_SUFFIX};
use mercs_formats::prj_directory;

fn archive() -> Vec<u8> {
    let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ is not set; point it at an archive");
    match std::fs::read(&path) {
        Ok(bytes) => bytes,
        Err(error) => panic!("MERCS_PRJ is set to {path:?} but could not be read: {error}"),
    }
}

fn resource_by_symbol(bytes: &[u8], wanted: &str) -> poly::PolyResource {
    let group = prj_directory::parse_group(bytes, "POLY").expect("the POLY group");
    let symbol = group
        .symbols
        .iter()
        .find(|symbol| symbol.name == wanted)
        .unwrap_or_else(|| panic!("the archive should carry {wanted}"));
    let entry = group
        .resources
        .iter()
        .find(|entry| entry.id == symbol.resource_id)
        .expect("a symbol should name a resource");
    let content = prj_directory::resource_content(bytes, entry).expect("resource content");
    poly::parse(content).expect("the resource should parse")
}

#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn a_chained_model_draws_one_alternative_and_every_part() {
    let bytes = archive();

    // The compound's fence: two alternatives, keyed 1 and 47,500. Only the near
    // one is drawn, so the model is its 50 triangles and not all 83.
    let fence = mesh::build(&resource_by_symbol(&bytes, "S_AFENCJ"), SCENE_BASIS);
    assert_eq!(fence.blocks.len(), 2, "the fence stores two alternatives");
    assert_eq!(fence.chain_entries(), 2);
    assert_eq!(
        fence.blocks[0].chain_threshold,
        Some(1.0),
        "every shipped chain keys its nearest entry at 1"
    );
    assert_eq!(fence.blocks[1].chain_threshold, Some(47_500.0));
    assert_eq!(fence.triangle_count(), 83, "both alternatives are stored");
    let near: usize = fence.drawn_blocks(0.0).map(|b| b.triangles.len()).sum();
    assert_eq!(near, 50, "and the near one alone is drawn");
    let far: usize = fence
        .drawn_blocks(47_500.0)
        .map(|b| b.triangles.len())
        .sum();
    assert_eq!(far, 33, "the far one replaces it rather than joining it");

    // The Mech bay: three alternatives, so two of its three were being drawn
    // inside the one that replaces them.
    let bay = mesh::build(&resource_by_symbol(&bytes, "S_BMHGRC"), SCENE_BASIS);
    assert_eq!(bay.chain_entries(), 3);
    assert_eq!(bay.triangle_count(), 86);
    let drawn: usize = bay.drawn_blocks(0.0).map(|b| b.triangles.len()).sum();
    assert_eq!(
        drawn, 34,
        "the bay is 34 triangles, not three models at once"
    );

    // The fence's wreck is the other arm of the same bit pair: six blocks with
    // `0x2000` set are parts of one model and every one of them is drawn.
    let wreck = mesh::build(&resource_by_symbol(&bytes, "SCEFENCJ"), SCENE_BASIS);
    assert_eq!(wreck.blocks.len(), 6);
    assert_eq!(
        wreck.chain_entries(),
        0,
        "a part carries no chain key, because `0x2000` is the loader's own gate"
    );
    let rubble: usize = wreck.drawn_blocks(0.0).map(|b| b.triangles.len()).sum();
    assert_eq!(
        rubble,
        wreck.triangle_count(),
        "all six pieces of the rubble are drawn"
    );
}

#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn the_selection_takes_the_largest_key_at_or_below_the_depth() {
    let bytes = archive();
    let bay = mesh::build(&resource_by_symbol(&bytes, "S_BMHGRC"), SCENE_BASIS);
    let keys: Vec<Option<f32>> = bay.blocks.iter().map(|b| b.chain_threshold).collect();
    assert_eq!(keys, vec![Some(1.0), Some(17_500.0), Some(45_000.0)]);

    // Below every key the nearest entry still draws: the chain is never
    // empty-handed, which is what makes a static assembly at depth zero correct
    // rather than merely convenient.
    assert_eq!(bay.chain_entry_for(0.0), Some(0));
    assert_eq!(bay.chain_entry_for(1.0), Some(0));
    assert_eq!(bay.chain_entry_for(17_499.0), Some(0));
    assert_eq!(bay.chain_entry_for(17_500.0), Some(1));
    assert_eq!(bay.chain_entry_for(44_999.0), Some(1));
    assert_eq!(bay.chain_entry_for(45_000.0), Some(2));
    assert_eq!(bay.chain_entry_for(f32::MAX), Some(2));

    // A model with no chain has nothing to select and every block is drawn.
    let marker = mesh::build(&resource_by_symbol(&bytes, "SA1FENCJ"), SCENE_BASIS);
    assert_eq!(marker.chain_entry_for(0.0), None);
    assert_eq!(marker.drawn_blocks(0.0).count(), marker.blocks.len());
}

#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn how_much_of_the_archive_is_chained() {
    let bytes = archive();
    let group = prj_directory::parse_group(&bytes, "POLY").expect("the POLY group");

    let mut parsed = 0usize;
    let mut chained = 0usize;
    let mut lengths: BTreeMap<usize, usize> = BTreeMap::new();
    let mut faces = 0usize;
    let mut faces_past_the_first = 0usize;
    let mut mixed = Vec::new();
    for entry in &group.resources {
        let Ok(content) = prj_directory::resource_content(&bytes, entry) else {
            continue;
        };
        let Ok(resource) = poly::parse(content) else {
            continue;
        };
        parsed += 1;
        let chain: Vec<&poly::PolyBlock> = resource
            .blocks
            .iter()
            .filter(|block| {
                block.flags & FLAG_NAME_SUFFIX != 0 && block.flags & FLAG_LINKAGE_VERTEX == 0
            })
            .collect();
        faces += resource.blocks.iter().map(|b| b.faces.len()).sum::<usize>();
        if chain.len() > 1 {
            chained += 1;
            *lengths.entry(chain.len()).or_default() += 1;
            faces_past_the_first += chain.iter().skip(1).map(|b| b.faces.len()).sum::<usize>();
            // A chain entry without a key would have no place in an ordered
            // chain, and the selection would be arbitrary.
            if chain.iter().any(|block| {
                block
                    .name_suffix()
                    .and_then(|s| s.chain_threshold)
                    .is_none()
            }) {
                mixed.push(entry.id);
            }
        }
    }

    println!("{parsed} resources parsed, {chained} chained, lengths {lengths:?}");
    println!("{faces} faces in every block, {faces_past_the_first} past the first chain entry");
    assert!(
        mixed.is_empty(),
        "every chain entry carries a numeric key: {mixed:?}"
    );
    assert_eq!(
        (parsed, chained),
        (9_153, 685),
        "the archive's chained models"
    );
    assert_eq!(
        lengths,
        BTreeMap::from([(2, 414), (3, 269), (4, 1), (8, 1)]),
        "chain lengths"
    );
    assert_eq!(
        (faces, faces_past_the_first),
        (198_078, 23_078),
        "one face in nine was drawn on top of the model that replaces it"
    );
}
