//! The thirteen MercNet maps, assembled headless over the archive: a census
//! of everything each one names and where it resolves from.
//!
//! **Ignored by default.** It needs the original `MW2.PRJ` and the install
//! tree's `Missions` directory beside it:
//!
//! ```text
//! MERCS_PRJ=".../MW2.PRJ" cargo test -p mercs-app --test integration mercnet_maps:: -- --ignored --nocapture
//! ```
//!
//! Each map's `.MWM` is laid beneath the archive's `BWD` group, as the
//! simulation searches them (`mercs_assets::mwm`), the closure of its scene
//! `<id>scn1` (the root the shell names) is walked, the world is assembled
//! from it as a single-player mission's is, and the census counts, per map:
//!
//! - **resources** (`BWD`): the closure's distinct names from the map, from the
//!   archive, and missing. A missing `en%02dstar` is the shell's: it writes one
//!   per player at launch as a loose file (`docs/behavior/netmech.md`), so it is
//!   counted apart and is not a fault. A map member the walk never reaches is
//!   listed too, and a map member the archive's copy shadows.
//! - **models** (`POLY`): the distinct geometry the world places, and how many
//!   placements name geometry the archive does not hold.
//! - **textures** (`CEL`): the images the world's registry binds, and the
//!   registry identifiers whose image is not in the archive.
//! - **palettes** (`PAL`): the twenty slots of the map's `PALG`, and how many
//!   resolve.
//! - **actors**: what the mission assembler places, with no player spawn
//!   (the shell's star files are what would add the players).
//!
//! The table it prints is in `docs/PLAN_MULTIPLAYER.md`, phase 1.

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use mercs_app::{palette_flash, world};
use mercs_assets::face_images::Unbound;
use mercs_assets::mission_runtime as assembly;
use mercs_assets::mwm::{self, MercNetMap};
use mercs_formats::bwd_graph;
use mercs_sim::mission_runtime::StandIns;
use mercs_sim::weapons::WeaponClass;

fn archive_path() -> PathBuf {
    PathBuf::from(std::env::var("MERCS_PRJ").expect("MERCS_PRJ is not set; point it at an archive"))
}

fn catalog(class: u32) -> Option<WeaponClass> {
    mercs_sim::weapon_catalog::class(class)
}

fn stand_ins() -> StandIns {
    StandIns {
        place_player_at_spawn: false,
        ..crate::common::stand_ins()
    }
}

/// `en00star` .. `en07star`: the shell's per-player star files.
fn is_launch_written(name: &str) -> bool {
    let bytes = name.as_bytes();
    bytes.len() == 8
        && name.starts_with("en")
        && name.ends_with("star")
        && bytes[2].is_ascii_digit()
        && bytes[3].is_ascii_digit()
}

#[derive(Debug, Default)]
struct Census {
    id: String,
    name: String,
    scene: String,
    /// Walked names only the map holds.
    from_map: usize,
    /// Walked names the archive holds, so the archive supplies them.
    from_archive: Vec<String>,
    /// Of `from_archive`, names the map also holds with the same bytes.
    map_same_as_archive: Vec<String>,
    /// Of `from_archive`, names the map also holds with other bytes: the
    /// archive's shadow the map's.
    map_shadowed: Vec<String>,
    launch_written: usize,
    missing: Vec<String>,
    unreached: Vec<String>,
    models: usize,
    placements: usize,
    models_missing: usize,
    images: usize,
    images_missing: usize,
    unbound_faces: usize,
    palettes_named: usize,
    palettes_resolved: usize,
    palette_ids: BTreeSet<i16>,
    actors: Option<usize>,
    spawns: usize,
    dynamic_references: usize,
    triangles: usize,
    /// What the walk leaves out, and how each compares with the archive.
    notes: Vec<String>,
}

/// A `BWD` resource's `PALG` slots, or `None`.
fn palg(bytes: &[u8]) -> Option<Vec<i16>> {
    let file = mercs_formats::bwd::parse(bytes).ok()?;
    let records = mercs_formats::bwd::palette_group_records(bytes, &file).ok()?;
    records.last().map(|record| record.slots.to_vec())
}

fn census(bytes: &[u8], base: &BTreeMap<String, Vec<u8>>, map: &MercNetMap) -> Census {
    let mut census = Census {
        id: map.id.clone(),
        name: map.display_name().unwrap_or_default(),
        ..Census::default()
    };
    let own = map.bwd_resources();
    let mut resources = base.clone();
    map.layer_under(&mut resources);

    // The scene is the map's one member carrying a `STAR`, and the shell
    // names it as the root: `<id>scn1`.
    let scenes = assembly::mission_scenes(&own);
    assert_eq!(scenes, [map.scene()], "{}: the scene", map.id);
    census.scene = map.scene();

    let graph = bwd_graph::build(&census.scene, |wanted| resources.get(wanted).cloned());
    assert!(!graph.limit_reached, "{}: the walk hit a limit", map.id);
    census.dynamic_references = graph.dynamic_references.len();
    for name in &graph.distinct_resources {
        if base.contains_key(name) {
            census.from_archive.push(name.clone());
            match own.get(name) {
                Some(mine) if *mine == base[name] => census.map_same_as_archive.push(name.clone()),
                Some(_) => census.map_shadowed.push(name.clone()),
                None => {}
            }
        } else if own.contains_key(name) {
            census.from_map += 1;
        }
    }
    census.unreached = own
        .keys()
        .filter(|n| !graph.distinct_resources.contains(n))
        .cloned()
        .collect();
    // The image library the walk reaches from the archive, to compare the
    // map's own unreached copy with.
    let walked_library = graph
        .distinct_resources
        .iter()
        .find(|n| n.ends_with("map1") && !own.contains_key(*n))
        .cloned();
    for name in &census.unreached {
        let mine = &own[name];
        let archive = match base.get(name) {
            None => "not in the archive",
            Some(theirs) if theirs == mine => "the archive's bytes",
            Some(_) => "differs from the archive's",
        };
        let mut note = format!("unreached {name} ({} bytes): {archive}", mine.len());
        if name.ends_with("map1")
            && let Some(library) = &walked_library
            && let Some(walked) = base.get(library)
        {
            note.push_str(&format!(
                "; the walk's {library} is {} bytes, {}",
                walked.len(),
                if walked == mine {
                    "the same"
                } else {
                    "different"
                }
            ));
        }
        if let Some(slots) = palg(mine) {
            note.push_str(&format!("; PALG {slots:?}"));
        }
        census.notes.push(note);
    }
    for name in &census.map_shadowed {
        census.notes.push(format!(
            "shadowed {name}: the map's PALG {:?}, the archive's (flown) {:?}",
            palg(&own[name]),
            base.get(name).and_then(|b| palg(b))
        ));
    }
    let unresolved: BTreeSet<String> = graph
        .unresolved
        .iter()
        .map(|u| u.folded_name.clone())
        .collect();
    for name in unresolved {
        if is_launch_written(&name) {
            census.launch_written += 1;
        } else {
            census.missing.push(name);
        }
    }

    let closure = assembly::closure_of(&resources, &census.scene);
    let scene_world = world::assemble(bytes, &closure);
    census.triangles = scene_world.triangles.len();
    census.models_missing = scene_world.unresolved_geometry();
    let mut models = BTreeSet::new();
    for resource in mercs_assets::scene::resolve_closure(&closure) {
        if let Some(resolution) = resource.resolution {
            for placement in &resolution.placements {
                if placement.record.geometry_id > 0 {
                    census.placements += 1;
                    models.insert(placement.record.geometry_id);
                }
            }
        }
    }
    census.models = models.len();
    census.images = scene_world.bindings.images().len();
    census.images_missing = scene_world
        .bindings
        .unbound_reasons()
        .get(&Unbound::ImageNotInArchive)
        .copied()
        .unwrap_or(0);
    census.unbound_faces = scene_world
        .unbound_faces
        .iter()
        .filter(|(reason, _)| *reason == Unbound::ImageNotInArchive)
        .map(|(_, count)| count)
        .sum();
    if let Some(slots) = palette_flash::slots_for(bytes, &closure) {
        census.palettes_named = slots.ids.len();
        census.palettes_resolved = slots.resolved();
        census.palette_ids = slots.ids.iter().copied().collect();
    }

    let groups = mercs_assets::groups::assemble(&closure, |_| None);
    census.spawns = groups.members.len();
    census.actors = assembly::assemble(bytes, &closure, &groups, &catalog, stand_ins())
        .map(|(_, report)| report.actors_live);
    census
}

#[test]
#[ignore = "needs MERCS_PRJ and the install tree's Missions directory"]
fn the_thirteen_mercnet_maps_assemble_with_everything_they_name_resolved() {
    let path = archive_path();
    let bytes = std::fs::read(&path).unwrap_or_else(|e| panic!("{path:?}: {e}"));
    let base = assembly::bwd_resources(&bytes);
    let maps = mwm::maps_beside_archive(&path);
    assert_eq!(maps.len(), 13, "the install tree's maps: {maps:?}");

    let mut all = Vec::new();
    for map_path in &maps {
        let map = MercNetMap::read(map_path).unwrap_or_else(|e| panic!("{map_path:?}: {e}"));
        let census = census(&bytes, &base, &map);
        println!(
            "| {} | {} | `{}` | {} | {} | {} | {} | {} / {} | {}, {} missing | {} | {}/{} | {} spawns, {} |",
            census.id,
            census.name,
            census.scene,
            census.from_map,
            census.from_archive.len(),
            census.launch_written,
            census.missing.len(),
            census.models,
            census.placements,
            census.images,
            census.images_missing,
            census.unbound_faces,
            census.palettes_resolved,
            census.palettes_named,
            census.spawns,
            census
                .actors
                .map_or_else(|| "no Mech to fly".to_string(), |n| format!("{n} actors")),
        );
        println!(
            "    archive: {:?}; map copy same as archive: {:?}; map copy shadowed: {:?}; unreached: {:?}; missing: {:?}; models missing {}; triangles {}; palettes {:?}; dynamic references {}",
            census.from_archive,
            census.map_same_as_archive,
            census.map_shadowed,
            census.unreached,
            census.missing,
            census.models_missing,
            census.triangles,
            census.palette_ids,
            census.dynamic_references,
        );
        for note in &census.notes {
            println!("    {note}");
        }
        all.push(census);
    }

    for census in &all {
        assert!(
            census.missing.is_empty(),
            "{}: missing {:?}",
            census.id,
            census.missing
        );
        assert_eq!(
            census.models_missing, 0,
            "{}: geometry the archive lacks",
            census.id
        );
        assert_eq!(
            census.images_missing, 0,
            "{}: images the archive lacks",
            census.id
        );
        assert_eq!(
            census.palettes_resolved, census.palettes_named,
            "{}: palettes the archive lacks",
            census.id
        );
        assert!(census.palettes_named > 0, "{}: no PALG", census.id);
        assert!(census.triangles > 0, "{}: an empty world", census.id);
    }
    // **One map copy differs from the archive's and is walked**, measured
    // 2026-10-31: BAS1's palette group, whose slots 12 to 15 name `PAL` 110
    // where the archive's name 108. The archive's is the one flown.
    let shadowed: Vec<(&str, &str)> = all
        .iter()
        .flat_map(|c| c.map_shadowed.iter().map(|n| (c.id.as_str(), n.as_str())))
        .collect();
    assert_eq!(shadowed, [("BAS1", "br0npal1")]);
}
