//! `EYEO` is the chassis's aim node, and this is its corpus.
//!
//! The `BWD` dispatcher's `EYEO` arm (`0x100722AC`) reads an `i16` instance
//! key at `+0x08`, rebases it by the namespace in force, resolves it to a node
//! and stores the node on the actor's object at `+0x44` — the node the
//! projectile direction helper reads every shot's facing from, and the node
//! the cockpit view is positioned at (`0x100235E1` transforms the origin by
//! its world matrix). So a chassis authors, once, where its pilot sits and
//! which way its guns point; the per-location `POFO` origins say where each
//! barrel is. See `docs/formats/bwd-model-states.md`, *`EYEO` is the aim
//! node*.
//!
//! Every number here is the archive's, and each is asserted so that a change
//! to the reader breaks a count rather than a cockpit.

use std::collections::{BTreeMap, HashMap};

use mercs_assets::chassis_model;
use mercs_formats::bwd_scene::{self, ActorMarkerKind};
use mercs_formats::{bwd, prj_directory};

fn archive() -> Vec<u8> {
    let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ is not set; point it at an archive");
    std::fs::read(&path).unwrap_or_else(|error| panic!("{path:?}: {error}"))
}

/// The raw chunk: twelve bytes, one per actor-bearing resource, the high
/// halfword unused, and every key resolving to a placement of the resource.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn every_eyeo_is_one_twelve_byte_marker_naming_a_placement() {
    let bytes = archive();
    let bwd_group = prj_directory::parse_group(&bytes, "BWD").expect("BWD group");
    let poly_group = prj_directory::parse_group(&bytes, "POLY").expect("POLY group");
    let poly_names: HashMap<u16, &str> = poly_group
        .symbols
        .iter()
        .map(|s| (s.resource_id, s.name.as_str()))
        .collect();
    let symbol_names: HashMap<u16, &str> = bwd_group
        .symbols
        .iter()
        .map(|s| (s.resource_id, s.name.as_str()))
        .collect();

    let mut chunks_seen = 0usize;
    let mut resources = 0usize;
    let mut per_resource: BTreeMap<usize, usize> = BTreeMap::new();
    let mut lengths: BTreeMap<usize, usize> = BTreeMap::new();
    let mut high_halves: BTreeMap<i16, usize> = BTreeMap::new();
    let mut unresolved = 0usize;
    let mut with_forms = 0usize;
    let mut without_forms = 0usize;
    let mut parts: BTreeMap<String, usize> = BTreeMap::new();
    let mut shown = 0;
    for entry in &bwd_group.resources {
        let Ok(content) = prj_directory::resource_content(&bytes, entry) else {
            continue;
        };
        let Ok(file) = bwd::parse(content) else {
            continue;
        };
        let Ok(chunks) = bwd_scene::scene_chunks(content, &file) else {
            continue;
        };
        let eyes: Vec<_> = chunks
            .iter()
            .filter(|c| c.tag() == Some(bwd_scene::ACTOR_EYE_TAG))
            .collect();
        if eyes.is_empty() {
            continue;
        }
        resources += 1;
        chunks_seen += eyes.len();
        *per_resource.entry(eyes.len()).or_insert(0) += 1;
        for eye in &eyes {
            *lengths.entry(eye.bytes.len()).or_insert(0) += 1;
        }
        let resolved = bwd_scene::resolve(&chunks, bwd_scene::PLACEMENT_ROTATION_ORDER);
        let forms = resolved
            .actor_markers
            .iter()
            .filter(|m| m.kind == ActorMarkerKind::Form)
            .count();
        if forms > 0 {
            with_forms += 1;
        } else {
            without_forms += 1;
        }
        let by_key: HashMap<i32, &bwd_scene::ResolvedPlacement> = resolved
            .placements
            .iter()
            .map(|p| (p.instance_key, p))
            .collect();
        let base = resolved.placements.first().map_or(0, |p| p.namespace_base);
        for marker in resolved
            .actor_markers
            .iter()
            .filter(|m| m.kind == ActorMarkerKind::Eye)
        {
            let high = (marker.payload_word >> 16) as u16 as i16;
            *high_halves.entry(high).or_insert(0) += 1;
            let key = marker.eye_instance_key().map(|k| i32::from(k) + base);
            let part = key
                .and_then(|k| by_key.get(&k))
                .and_then(|p| u16::try_from(p.record.geometry_id).ok())
                .and_then(|id| poly_names.get(&id))
                .map(|n| (*n).to_string());
            match &part {
                Some(name) => {
                    *parts
                        .entry(name.get(3..).unwrap_or(name).to_string())
                        .or_insert(0) += 1;
                }
                None => unresolved += 1,
            }
            if shown < 6 {
                shown += 1;
                println!(
                    "  {}: EYEO key {:?} -> {}",
                    symbol_names.get(&entry.id).copied().unwrap_or("?"),
                    marker.eye_instance_key(),
                    part.as_deref().unwrap_or("(no placement)")
                );
            }
        }
    }
    println!(
        "EYEO chunks {chunks_seen} in {resources} resources; per resource {per_resource:?}; lengths {lengths:?}; high halves {high_halves:?}; unresolved {unresolved}; with POFO {with_forms}, without {without_forms}"
    );
    println!("  parts named: {parts:?}");
    assert!(chunks_seen > 0, "no EYEO in the archive");
    assert_eq!(lengths.keys().copied().collect::<Vec<_>>(), vec![12]);
    assert_eq!(unresolved, 0, "an EYEO key that names no placement");
}

/// **Every armed Mech authors an aim node, and it sits on the torso**: the
/// eye turns with the torso's pan and tilt about the same pivot the muzzles
/// do, which is what makes the cockpit look where the guns point.
///
/// **Two torsos are asked, and both are pinned.** The node the articulation
/// turns, [`chassis_model::ChassisModel::torso_node`], has been the chassis's
/// first `THNG` registration since `d1396b1e` (2026-09-18, the owner's call:
/// the original's node). On the Cicada that registration is the model's root,
/// so its eye turns with it, as its legs do, and every eye hangs off the node
/// that turns. The name rule, [`chassis_model::ChassisModel::named_torso_node`]
/// (the ancestor of the cockpit that hangs off the hips, which `torso_node` was
/// until then), is the control that the eye sits on the upper body by
/// structure: it finds a torso on every armed chassis but the Cicada, whose
/// root is its body, and the eye hangs off it on all of them. These were this
/// test's pins before `d1396b1e`; the archive gives them unchanged.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn every_mech_chassis_authors_an_aim_node_on_its_torso() {
    let bytes = archive();
    let group = prj_directory::parse_group(&bytes, "BWD").expect("BWD group should parse");
    let mut names: Vec<&str> = group.symbols.iter().map(|s| s.name.as_str()).collect();
    names.sort_unstable();
    names.dedup();

    let mut armed = 0usize;
    let mut with_eye = 0usize;
    let mut on_torso = 0usize;
    let mut silent: Vec<&str> = Vec::new();
    let mut off_torso: Vec<&str> = Vec::new();
    let mut no_torso: Vec<&str> = Vec::new();
    let mut root_torso: Vec<&str> = Vec::new();
    // The same three by the name rule.
    let mut on_named = 0usize;
    let mut off_named: Vec<&str> = Vec::new();
    let mut no_named: Vec<&str> = Vec::new();
    // The eye against the head origin and the torso pivot, per chassis.
    let mut above_head: Vec<f32> = Vec::new();
    let mut above_pivot: Vec<f32> = Vec::new();
    let mut off_centre: Vec<f32> = Vec::new();
    let mut eye_is_head_origin = 0usize;
    for name in names {
        let model = chassis_model::geometry(&bytes, name, chassis_model::NEAREST_DETAIL_LEVEL);
        // "Mech-shaped" is asked of the geometry, as the fire-origin census
        // asks it: two named arms. The two armed dropships author the eight
        // origins too, and their eye hangs off their hull, not a torso.
        if model.fire_origins.iter().any(Option::is_none)
            || model.part_box("_LARM").is_none()
            || model.part_box("_RARM").is_none()
        {
            continue;
        }
        armed += 1;
        let Some(eye) = model.eye_origin else {
            silent.push(name);
            continue;
        };
        with_eye += 1;
        // The node the articulation turns. Where it is the model's root (the
        // Cicada's, authored key 1 as `gait::walk` asks it), everything hangs
        // off it, the eye with the legs.
        if model.eye_hangs_off_torso() {
            on_torso += 1;
        } else if model.torso_node().is_some() {
            off_torso.push(name);
        } else {
            no_torso.push(name);
        }
        if model.torso_node() == Some(1) {
            root_torso.push(name);
        }
        // The name rule's torso, which never is the root.
        match model.named_torso_node() {
            Some(named) => {
                let key = named + model.node_namespace_base;
                if model.eye_chain().iter().any(|(node, _)| *node == key) {
                    on_named += 1;
                } else {
                    off_named.push(name);
                }
            }
            None => no_named.push(name),
        }
        if model.eye_node == model.fire_origin_nodes[0] {
            eye_is_head_origin += 1;
        }
        if let Some(head) = model.fire_origins[0] {
            above_head.push(eye[1] - head[1]);
        }
        if let Some(pivot) = model.torso_pivot() {
            above_pivot.push(eye[1] - pivot[1]);
        }
        off_centre.push(eye[0]);
        if name.eq_ignore_ascii_case("timbrwlf") {
            println!(
                "Timber Wolf: eye at ({:.0}, {:.0}, {:.0}), node {:?}, chain {:?}; head origin {:?}, pivot {:?}, height {:.0}",
                eye[0],
                eye[1],
                eye[2],
                model.eye_node,
                model.eye_chain(),
                model.fire_origins[0],
                model.torso_pivot(),
                model.height()
            );
        }
    }
    let stats = |values: &[f32]| {
        let min = values.iter().copied().fold(f32::INFINITY, f32::min);
        let max = values.iter().copied().fold(f32::NEG_INFINITY, f32::max);
        let mean = values.iter().sum::<f32>() / values.len().max(1) as f32;
        format!("min {min:.0} mean {mean:.0} max {max:.0}")
    };
    println!(
        "armed chassis {armed}: with an eye {with_eye}, on the torso {on_torso}, the eye is the head origin's node on {eye_is_head_origin}"
    );
    println!("  eye above the head origin: {}", stats(&above_head));
    println!("  eye above the torso pivot: {}", stats(&above_pivot));
    println!("  eye off the centre line (x): {}", stats(&off_centre));
    println!("  no eye: {silent:?}; off the torso: {off_torso:?}; no torso: {no_torso:?}");
    println!("  the torso node is the root on: {root_torso:?}");
    println!(
        "  by the name rule: on the torso {on_named}, off it {off_named:?}, no torso {no_named:?}"
    );
    assert!(armed > 60, "{armed} armed chassis");
    assert_eq!(with_eye, armed, "armed chassis without an EYEO: {silent:?}");
    // The node that turns: every eye hangs off it, and on the Cicada alone it
    // is the root.
    assert!(
        off_torso.is_empty(),
        "eyes off a torso the chassis has: {off_torso:?}"
    );
    assert!(
        no_torso.is_empty(),
        "armed chassis with no torso node: {no_torso:?}"
    );
    assert_eq!(on_torso, with_eye);
    assert_eq!(root_torso, ["CICADA"], "the Cicada turns its root");
    // The name rule, the control: the upper body by structure, which the
    // Cicada does not have.
    assert!(
        off_named.is_empty(),
        "eyes off the torso the name rule finds: {off_named:?}"
    );
    assert_eq!(no_named, ["CICADA"], "the Cicada's root is its body");
    assert_eq!(on_named, with_eye - 1);
}
