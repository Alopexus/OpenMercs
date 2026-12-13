//! The `XPLO` and `BTHG` readers against the shipped corpus.
//!
//! ```text
//! MERCS_PRJ=".../MW2.PRJ" cargo test -p mercs-formats --test integration effect_binding_corpus:: -- --ignored
//! ```
//!
//! These two families answer one question: **what an effect looks like**. The
//! compiled effect table says how long an effect lives and what it damages and
//! nothing at all about its appearance, because the appearance is authored — an
//! `XPLO` names the `OBJ\0` placement before it and the effect index that
//! placement serves, and the loader binds that placement's scene node into the
//! runtime effect pool. Every figure below was measured from the archive before
//! the reader existed and is recorded in `docs/formats/bwd-effect-bindings.md`.
//!
//! The suite leans on the binding rule rather than on fixtures. A wrong field
//! offset cannot survive it: the instance keys would stop matching the
//! placements, the geometry identifiers would stop resolving in `POLY`, and the
//! registry identifiers would stop being ones `MW2_XPL1` binds.

use mercs_formats::bwd::{self, BwdFile, ReferenceKind};
use mercs_formats::bwd_scene::{
    self, EFFECT_BINDING_TAG, EFFECT_INDEX_COUNT, PLACEMENT_TAG, PROJECTILE_BINDING_TAG, SceneChunk,
};
use mercs_formats::image_registry;
use mercs_formats::prj_directory::{self, PrjGroupIndex};
use std::collections::{BTreeMap, BTreeSet};

/// The three resources that author effect bindings at all.
const LIBRARIES: [&str; 3] = ["MW2_SHT1", "MW2_SHT2", "MERCSHT1"];
/// The one of the three any shipped scene actually includes.
const LIVE_LIBRARY: &str = "MW2_SHT1";
/// The image library `MW2_SHT1` includes, and where its frame sets are bound.
const IMAGE_LIBRARY: &str = "MW2_XPL1";
/// Effect-pool slots the runtime holds; no library may author more.
const EFFECT_POOL_CAPACITY: usize = 255;

fn archive() -> Vec<u8> {
    let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ is not set; point it at an archive");
    match std::fs::read(&path) {
        Ok(bytes) => bytes,
        Err(error) => panic!("MERCS_PRJ is set to {path:?} but could not be read: {error}"),
    }
}

fn group(bytes: &[u8], tag: &str) -> PrjGroupIndex {
    prj_directory::parse_group(bytes, tag).unwrap_or_else(|error| panic!("{tag} group: {error}"))
}

/// Every BWD resource that parses, as `(name, content)`, in identifier order.
fn worlds<'a>(bytes: &'a [u8], bwd_group: &PrjGroupIndex) -> Vec<(String, &'a [u8])> {
    let names: BTreeMap<u16, &str> = bwd_group
        .symbols
        .iter()
        .map(|symbol| (symbol.resource_id, symbol.name.as_str()))
        .collect();
    bwd_group
        .resources
        .iter()
        .filter_map(|entry| {
            let content = prj_directory::resource_content(bytes, entry).ok()?;
            bwd::parse(content).ok()?;
            Some((
                names.get(&entry.id).copied().unwrap_or_default().to_owned(),
                content,
            ))
        })
        .collect()
}

fn world_named<'a>(bytes: &'a [u8], bwd_group: &PrjGroupIndex, name: &str) -> &'a [u8] {
    let id = bwd_group
        .symbols
        .iter()
        .find(|symbol| symbol.name.eq_ignore_ascii_case(name))
        .unwrap_or_else(|| panic!("the archive should hold a BWD named {name}"))
        .resource_id;
    let entry = bwd_group
        .resources
        .iter()
        .find(|entry| entry.id == id)
        .unwrap_or_else(|| panic!("{name} should have an index entry"));
    prj_directory::resource_content(bytes, entry).expect("content")
}

fn chunks<'a>(content: &'a [u8], file: &BwdFile) -> Vec<(&'a str, SceneChunk<'a>)> {
    file.chunks
        .iter()
        .filter_map(|chunk| {
            let bytes = bwd::chunk_bytes(content, chunk).ok()?;
            let scene = SceneChunk::new(chunk.offset, bytes);
            scene.tag().map(|tag| (tag, scene))
        })
        .collect()
}

/// `XPLO` and `BTHG` occur in exactly three resources, and nowhere else.
///
/// The counts are the ones `docs/formats/bwd-world-construction.md` records
/// from an independently written walker, so this is a second reading of the
/// same corpus rather than a restatement of the first.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn effect_bindings_live_in_three_resources_and_every_record_reads() {
    let bytes = archive();
    let bwd_group = group(&bytes, "BWD");
    let mut effect_totals: BTreeMap<String, usize> = BTreeMap::new();
    let mut projectile_totals: BTreeMap<String, usize> = BTreeMap::new();

    for (name, content) in worlds(&bytes, &bwd_group) {
        let file = bwd::parse(content).expect("already parsed");
        for (tag, chunk) in chunks(content, &file) {
            match tag {
                EFFECT_BINDING_TAG => {
                    let record = bwd_scene::read_effect_binding(chunk)
                        .unwrap_or_else(|error| panic!("{name}: {error}"));
                    let (index, substituted) = record.effect_index();
                    assert!(
                        !substituted,
                        "{name} authors effect index {} which the loader would replace",
                        record.authored_effect_index
                    );
                    assert!((0..EFFECT_INDEX_COUNT).contains(&index));
                    *effect_totals.entry(name.clone()).or_default() += 1;
                }
                PROJECTILE_BINDING_TAG => {
                    bwd_scene::read_projectile_binding(chunk)
                        .unwrap_or_else(|error| panic!("{name}: {error}"));
                    *projectile_totals.entry(name.clone()).or_default() += 1;
                }
                _ => {}
            }
        }
    }

    let effect_libraries: Vec<&str> = effect_totals.keys().map(String::as_str).collect();
    let mut expected: Vec<&str> = LIBRARIES.to_vec();
    expected.sort_unstable();
    assert_eq!(
        effect_libraries, expected,
        "only these resources should author XPLO"
    );
    assert_eq!(
        projectile_totals
            .keys()
            .map(String::as_str)
            .collect::<Vec<_>>(),
        expected,
        "BTHG should be authored by the same three"
    );
    assert_eq!(effect_totals["MW2_SHT1"], 226);
    assert_eq!(effect_totals["MW2_SHT2"], 162);
    assert_eq!(effect_totals["MERCSHT1"], 226);
    assert_eq!(effect_totals.values().sum::<usize>(), 614);
    assert_eq!(projectile_totals.values().sum::<usize>(), 573);

    for (name, authored) in &effect_totals {
        assert!(
            *authored <= EFFECT_POOL_CAPACITY,
            "{name} authors {authored} effect bindings, more than the pool's {EFFECT_POOL_CAPACITY} slots"
        );
    }
}

/// Every binding names the placement immediately before it.
///
/// This is the property that makes the field offsets checkable at all, and it
/// is exact over the whole corpus: 1,187 bindings, 1,187 matches, and every
/// placement in the three libraries claimed by exactly one binding.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn every_binding_names_the_placement_before_it() {
    let bytes = archive();
    let bwd_group = group(&bytes, "BWD");
    let mut checked = 0usize;

    for library in LIBRARIES {
        let content = world_named(&bytes, &bwd_group, library);
        let file = bwd::parse(content).expect("library should parse");
        let sequence = chunks(content, &file);
        let mut previous_placement: Option<i16> = None;
        let mut placements = 0usize;
        let mut claimed: BTreeSet<i16> = BTreeSet::new();

        for (tag, chunk) in &sequence {
            match *tag {
                PLACEMENT_TAG => {
                    let placement = bwd_scene::read_placement(*chunk).expect("placement");
                    previous_placement = Some(placement.authored_instance_key);
                    placements += 1;
                }
                EFFECT_BINDING_TAG | PROJECTILE_BINDING_TAG => {
                    let key = if *tag == EFFECT_BINDING_TAG {
                        bwd_scene::read_effect_binding(*chunk)
                            .expect("binding")
                            .authored_instance_key
                    } else {
                        bwd_scene::read_projectile_binding(*chunk)
                            .expect("binding")
                            .authored_instance_key
                    };
                    assert_eq!(
                        Some(key),
                        previous_placement,
                        "{library}: binding at {} does not name the placement before it",
                        chunk.offset
                    );
                    assert!(
                        claimed.insert(key),
                        "{library}: placement {key} is claimed by two bindings"
                    );
                    previous_placement = None;
                    checked += 1;
                }
                _ => {}
            }
        }

        assert_eq!(
            claimed.len(),
            placements,
            "{library}: every placement should be claimed by exactly one binding"
        );
    }

    assert_eq!(checked, 1187, "the corpus's 614 XPLO and 573 BTHG together");
}

/// The placement an `XPLO` names always carries a `POLY` model.
///
/// An effect is geometry, not a sprite: all 202 distinct geometry identifiers
/// the live library's effect placements name resolve in the `POLY` group, and
/// their symbols are the authored explosion models.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn every_effect_placement_names_a_poly_model() {
    let bytes = archive();
    let bwd_group = group(&bytes, "BWD");
    let poly = group(&bytes, "POLY");
    let poly_ids: BTreeSet<u16> = poly.resources.iter().map(|entry| entry.id).collect();

    let content = world_named(&bytes, &bwd_group, LIVE_LIBRARY);
    let file = bwd::parse(content).expect("library should parse");
    let sequence = chunks(content, &file);
    let mut geometry: BTreeMap<i16, i16> = BTreeMap::new();
    let mut projectile_geometry: BTreeSet<i16> = BTreeSet::new();
    let mut previous: Option<i16> = None;

    for (tag, chunk) in &sequence {
        match *tag {
            PLACEMENT_TAG => {
                previous = Some(
                    bwd_scene::read_placement(*chunk)
                        .expect("placement")
                        .geometry_id,
                );
            }
            EFFECT_BINDING_TAG => {
                let record = bwd_scene::read_effect_binding(*chunk).expect("binding");
                let geometry_id = previous.expect("a placement precedes every binding");
                geometry.insert(geometry_id, record.authored_effect_index);
                previous = None;
            }
            PROJECTILE_BINDING_TAG => {
                let geometry_id = previous.expect("a placement precedes every binding");
                projectile_geometry.insert(geometry_id);
                previous = None;
            }
            _ => {}
        }
    }

    assert_eq!(geometry.len(), 183, "distinct effect models in the library");
    assert_eq!(projectile_geometry.len(), 19, "distinct projectile models");
    assert!(
        geometry.keys().all(|id| !projectile_geometry.contains(id)),
        "no model serves both an effect and a projectile"
    );
    for geometry_id in geometry.keys() {
        let id = u16::try_from(*geometry_id)
            .unwrap_or_else(|_| panic!("effect geometry {geometry_id} should not be a sentinel"));
        assert!(
            poly_ids.contains(&id),
            "effect geometry {id} should resolve in the POLY group"
        );
    }
}

/// Every frame set an `XPLO` asks for is one the included image library binds.
///
/// The live library carries 226 bindings; 32 animate nothing and the other 194
/// name identifiers, all of which `MW2_XPL1` binds with a `BMID`. That closes
/// the loop between the two resources without either naming the other's
/// contents.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn every_frame_set_an_effect_asks_for_is_bound_by_the_image_library() {
    let bytes = archive();
    let bwd_group = group(&bytes, "BWD");

    let images = world_named(&bytes, &bwd_group, IMAGE_LIBRARY);
    let image_file = bwd::parse(images).expect("image library should parse");
    let registry =
        image_registry::resolve_file(images, &image_file).expect("image library should resolve");
    let bound: BTreeSet<u16> = registry
        .ids
        .iter()
        .filter(|state| state.frame_set.is_some())
        .map(|state| state.registry_id)
        .collect();

    let content = world_named(&bytes, &bwd_group, LIVE_LIBRARY);
    let file = bwd::parse(content).expect("library should parse");
    let mut animated = 0usize;
    let mut still = 0usize;

    for (tag, chunk) in chunks(content, &file) {
        if tag != EFFECT_BINDING_TAG {
            continue;
        }
        let record = bwd_scene::read_effect_binding(chunk).expect("binding");
        match record.image_registry_id() {
            None => still += 1,
            Some(registry_id) => {
                let registry_id = u16::try_from(registry_id).expect("non-negative");
                assert!(
                    bound.contains(&registry_id),
                    "effect frame set {registry_id} is not bound by {IMAGE_LIBRARY}"
                );
                animated += 1;
            }
        }
    }

    assert_eq!(still, 32, "bindings that animate no texture");
    assert_eq!(animated, 194, "bindings that name a frame set");
}

/// The live library is the only one anything includes, and nine effect indices
/// have no appearance in it at all.
///
/// The nine are the consequence worth carrying: an effect index with no `XPLO`
/// finds no pool slot bound to it and therefore never spawns. Eight of the nine
/// are muzzle records, which leaves exactly one muzzle flash in the whole game
/// with anything to draw.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn only_one_library_is_included_and_nine_effect_indices_have_no_appearance() {
    let bytes = archive();
    let bwd_group = group(&bytes, "BWD");
    let mut includes: BTreeMap<String, usize> = BTreeMap::new();

    for (_, content) in worlds(&bytes, &bwd_group) {
        let file = bwd::parse(content).expect("already parsed");
        for reference in bwd::resource_references(content, &file).expect("references") {
            if reference.kind != ReferenceKind::Include {
                continue;
            }
            *includes
                .entry(reference.name.to_ascii_uppercase())
                .or_default() += 1;
        }
    }

    assert_eq!(includes.get(LIVE_LIBRARY), Some(&108));
    assert_eq!(includes.get("MW2_SHT2"), None);
    assert_eq!(includes.get("MERCSHT1"), None);
    assert_eq!(includes.get(IMAGE_LIBRARY), Some(&110));

    let content = world_named(&bytes, &bwd_group, LIVE_LIBRARY);
    let file = bwd::parse(content).expect("library should parse");
    let mut present: BTreeSet<i16> = BTreeSet::new();
    for (tag, chunk) in chunks(content, &file) {
        if tag != EFFECT_BINDING_TAG {
            continue;
        }
        present.insert(
            bwd_scene::read_effect_binding(chunk)
                .expect("binding")
                .effect_index()
                .0,
        );
    }

    let missing: Vec<i16> = (0..EFFECT_INDEX_COUNT)
        .filter(|index| !present.contains(index))
        .collect();
    assert_eq!(
        missing,
        vec![24, 26, 27, 28, 29, 30, 31, 32, 33],
        "effect indices with no authored appearance"
    );
    assert!(
        missing.iter().all(|index| (23..=33).contains(index)),
        "every index without an appearance should be a muzzle record"
    );
    assert!(
        present.contains(&23),
        "muzzle A of the ballistic classes is the one muzzle flash that draws"
    );
}
