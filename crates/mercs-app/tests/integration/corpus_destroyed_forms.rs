//! A destroyed form hangs off a hidden stub, and so it is hidden too.
//!
//! **Ignored by default**; it needs an original archive.
//!
//! ```text
//! MERCS_PRJ=".../MW2.PRJ" cargo test -p mercs-app --release --test integration corpus_destroyed_forms:: -- --ignored --nocapture
//! ```
//!
//! A destructible object's `GT\0\0` record names a **second** placement, and the
//! loader hides that placement at load (`0x1005F27B`) and reveals it when the
//! object dies (`0x1005F301`). The second placement is not the wreck: it is a
//! one-triangle stub, and the wreck model is **parented** to it. `0x1005F52B`
//! walks every node once a frame and sets the hidden bit on any node whose
//! parent carries it, so hiding the stub takes the wreck with it.
//!
//! **A reader that hides the stub alone draws every wreck inside the thing it is
//! the wreck of.** The project owner reported it twice from flights: the training
//! ground's dropship with its own crashed hull inside it, and the compound's
//! fence with rubble against all nine sections. The assertions here are over the
//! whole archive, because the pattern is not one map's.

use std::collections::{BTreeMap, BTreeSet};

use crate::common::archive;
use mercs_app::world;
use mercs_assets::mission_runtime as assembly;
use mercs_assets::scene;
use mercs_formats::bwd_scene::PlacementSpace;
use mercs_formats::{bwd, prj_directory};

/// A `POLY` symbol per geometry identifier, for naming what a placement drew.
fn poly_names(bytes: &[u8]) -> BTreeMap<i16, String> {
    let group = prj_directory::parse_group(bytes, "POLY").expect("the POLY group");
    let mut names = BTreeMap::new();
    for symbol in &group.symbols {
        names
            .entry(symbol.resource_id as i16)
            .or_insert_with(|| symbol.name.clone());
    }
    names
}

/// **The archive's own name for a destroyed form.** A standing object is `S_` or
/// `V_` and its wreck is `SC` or `VC`, sharing the rest of the name: `S_AFENCJ`
/// and `SCEFENCJ`, `V_BDROPC` and `VCCDROPC`. The convention is what lets this
/// suite say *which* placements must be hidden rather than merely counting how
/// many are.
///
/// **It is a naming convention and it is not exclusive**, which is why the
/// caller below restricts it to world resources. The same two prefixes mark a
/// chassis's damage states — `SC1_HIPS` and `SC3WINSH` on a Stormcrow, `VC1_MAIN`
/// on a vehicle — and those are model-state records on a different language
/// entirely, with no static contact and nothing to hide them from.
fn is_wreck(symbol: &str) -> bool {
    symbol.starts_with("SC") || symbol.starts_with("VC")
}

#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn every_wreck_hangs_off_the_stub_its_object_hides() {
    let bytes = archive();
    let names = poly_names(&bytes);
    let resources = assembly::bwd_resources(&bytes);

    let mut wrecks = 0usize;
    let mut under_a_hidden_stub = 0usize;
    let mut orphans: Vec<(String, i16, String)> = Vec::new();
    let mut resources_seen: BTreeSet<String> = BTreeSet::new();

    for (name, content) in &resources {
        let Ok(file) = bwd::parse(content) else {
            continue;
        };
        let Ok(records) = bwd::static_object_records(content, &file) else {
            continue;
        };
        let Ok(chunks) = mercs_formats::bwd_scene::scene_chunks(content, &file) else {
            continue;
        };
        let resolution = mercs_formats::bwd_scene::resolve(
            &chunks,
            mercs_formats::bwd_scene::PLACEMENT_ROTATION_ORDER,
        );
        // **World resources only.** A chassis speaks the model-state language and
        // opens no block; its `SC`-named parts are damage states of the Mech and
        // reach the frame through the actor path, which has no stub and no static
        // contact. See [`is_wreck`].
        if resolution.blocks.is_empty() {
            continue;
        }
        let stubs: BTreeSet<i16> = records
            .iter()
            .filter(|record| record.secondary_placement_key >= 0)
            .map(|record| record.secondary_placement_key)
            .collect();

        for placement in &resolution.placements {
            let Some(symbol) = names.get(&placement.record.geometry_id) else {
                continue;
            };
            if !is_wreck(symbol) {
                continue;
            }
            wrecks += 1;
            resources_seen.insert(name.clone());
            // **The whole ancestor chain, not the parent alone.** Hiding
            // propagates down the tree, so a wreck two nodes below a stub goes
            // with it; a check on the direct parent would call that an orphan.
            let mut cursor = Some(placement.index);
            let mut depth = 0usize;
            let mut found = false;
            while let Some(index) = cursor {
                depth += 1;
                if depth > resolution.placements.len() {
                    break;
                }
                let Some(current) = resolution.placements.get(index) else {
                    break;
                };
                if index != placement.index && stubs.contains(&current.record.authored_instance_key)
                {
                    found = true;
                    break;
                }
                cursor = match current.space {
                    PlacementSpace::ParentInstance { placement: parent } => Some(parent),
                    _ => None,
                };
            }
            if found {
                under_a_hidden_stub += 1;
            } else {
                orphans.push((
                    name.clone(),
                    placement.record.authored_instance_key,
                    symbol.clone(),
                ));
            }
        }
    }

    println!(
        "{wrecks} wreck placements across {} world resources, {under_a_hidden_stub} under a hidden stub",
        resources_seen.len()
    );
    for orphan in &orphans {
        println!("  not under a hidden stub: {orphan:?}");
    }
    assert_eq!(
        (wrecks, under_a_hidden_stub),
        (WRECKS, WRECKS_UNDER_A_STUB),
        "a wreck that hangs off nothing the loader hides would be drawn beside the \
         object it is the wreck of: {orphans:?}"
    );
}

/// Wreck placements in the archive's world resources, and how many of them hang
/// under a stub some object's `GT\0\0` record hides.
///
/// **They are not equal, and the gap is the point.** A handful of wrecks are
/// authored under no stub at all; they are listed by the suite when it fails and
/// are not a fault this project introduced. Pinning both figures means a change
/// that starts drawing one of them fails here rather than in a flight.
const WRECKS: usize = 835;
const WRECKS_UNDER_A_STUB: usize = 831;

#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn no_mission_draws_a_wreck() {
    let bytes = archive();
    let names = poly_names(&bytes);
    let resources = assembly::bwd_resources(&bytes);
    let scenes = assembly::mission_scenes(&resources);

    let mut drawn: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut hidden_total = 0usize;
    for scene_name in &scenes {
        let closure = assembly::closure_of(&resources, scene_name);
        let built = world::assemble(&bytes, &closure);
        let Some((runtime_statics, _)) = statics_of(&bytes, &closure) else {
            continue;
        };
        // Every face range the client hides: each hidden stub's whole subtree.
        let mut hidden: BTreeSet<usize> = BTreeSet::new();
        for placed in &runtime_statics {
            if placed.destroyed_placement_key < 0 {
                continue;
            }
            for range in subtree_faces(&built, &placed.resource, placed.destroyed_placement_key) {
                hidden.extend(range);
            }
        }
        hidden_total += hidden.len();

        for entry in &scene::resolve_closure(&closure) {
            let Some(resolution) = entry.resolution.as_ref() else {
                continue;
            };
            for placement in &resolution.placements {
                let Some(symbol) = names.get(&placement.record.geometry_id) else {
                    continue;
                };
                if !is_wreck(symbol) {
                    continue;
                }
                let key = (
                    entry.name.to_ascii_uppercase(),
                    placement.record.authored_instance_key,
                );
                let Some(range) = built.placement_faces.get(&key) else {
                    continue;
                };
                if range.clone().any(|face| !hidden.contains(&face)) {
                    drawn
                        .entry(scene_name.clone())
                        .or_default()
                        .push(symbol.clone());
                }
            }
        }
    }

    println!(
        "{} scenes, {hidden_total} faces hidden as destroyed forms",
        scenes.len()
    );
    for (scene_name, symbols) in drawn.iter().take(8) {
        println!("  {scene_name} still draws {symbols:?}");
    }
    assert!(
        drawn.is_empty(),
        "{} scenes draw a wreck beside the object it is the wreck of",
        drawn.len()
    );
    assert!(
        hidden_total > 0,
        "a run that hides nothing proves nothing; the archive's missions do author \
         destroyed forms"
    );
}

/// The client's own rule, reproduced here so the suite measures what it draws.
fn subtree_faces(
    built: &world::MissionWorld,
    resource: &str,
    root: i16,
) -> Vec<std::ops::Range<usize>> {
    let mut wanted = vec![root];
    let mut index = 0;
    while index < wanted.len() {
        let parent = wanted[index];
        index += 1;
        for ((owner, child), carried) in &built.placement_parents {
            if owner == resource && *carried == parent && !wanted.contains(child) {
                wanted.push(*child);
            }
        }
    }
    wanted
        .iter()
        .filter_map(|key| {
            built
                .placement_faces
                .get(&(resource.to_owned(), *key))
                .cloned()
        })
        .collect()
}

/// The statics one scene places, through the assembler the client uses.
fn statics_of(
    bytes: &[u8],
    closure: &[(String, Vec<u8>)],
) -> Option<(Vec<mercs_assets::mission_runtime::PlacedStatic>, ())> {
    let groups = mercs_assets::groups::assemble(closure, |_| None);
    let (_, report) = assembly::assemble(
        bytes,
        closure,
        &groups,
        &|class| mercs_sim::weapon_catalog::class(class),
        stand_ins(),
    )?;
    Some((report.statics, ()))
}

fn stand_ins() -> mercs_sim::mission_runtime::StandIns {
    mercs_sim::mission_runtime::StandIns {
        place_player_at_spawn: false,
        convergence: mercs_sim::convergence::Convergence::Converged,
        ..crate::common::stand_ins()
    }
}
