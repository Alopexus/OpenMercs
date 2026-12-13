//! `OBJL` is the chassis's node-to-section binding, and this is its corpus.
//!
//! The world loader's `OBJL` arm (`0x1007265E`) reads an `i16` instance key
//! at `+0x08`, rebases it by the namespace in force, resolves it to the node's
//! object, and stores the `i16` at `+0x0A` on that object; the object builder
//! stamps the value into the node descriptor's `+0x16`, which is what the
//! section-destruction handler's thrower (`0x1005B528`) compares against the
//! destroyed section. So a chassis authors, per model node, which body section
//! the node belongs to, and that is what falls off when the section goes. See
//! `docs/formats/bwd-model-states.md`, *`OBJL` is a section tag*.
//!
//! Every number here is the archive's, and each is asserted so that a change
//! to the reader breaks a count rather than a limb.

use std::collections::{BTreeMap, HashMap};

use mercs_formats::bwd_scene::{self, ActorMarkerKind};
use mercs_formats::{bwd, prj_directory};

fn archive() -> Vec<u8> {
    let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ is not set; point it at an archive");
    std::fs::read(&path).unwrap_or_else(|error| panic!("{path:?}: {error}"))
}

/// One authored binding, resolved.
struct Tag {
    section: i16,
    part: Option<String>,
}

#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn every_objl_binds_a_chassis_node_to_one_of_its_eight_sections() {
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

    let mut records = 0usize;
    let mut resources = 0usize;
    let mut unresolved = 0usize;
    let mut sections: BTreeMap<i16, usize> = BTreeMap::new();
    let mut names_by_section: BTreeMap<i16, BTreeMap<String, usize>> = BTreeMap::new();
    let mut origins: BTreeMap<u8, BTreeMap<String, usize>> = BTreeMap::new();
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
        let resolved = bwd_scene::resolve(&chunks, bwd_scene::PLACEMENT_ROTATION_ORDER);
        let lists: Vec<_> = resolved
            .actor_markers
            .iter()
            .filter(|m| m.kind == ActorMarkerKind::ModelList)
            .collect();
        if lists.is_empty() {
            continue;
        }
        resources += 1;
        let by_key: HashMap<i32, &bwd_scene::ResolvedPlacement> = resolved
            .placements
            .iter()
            .map(|p| (p.instance_key, p))
            .collect();
        // A chassis opens one namespace, and every OBJL follows the GP that
        // opens it; the base every placement registered under is the one the
        // marker's key rebases by.
        let base = resolved.placements.first().map_or(0, |p| p.namespace_base);
        let mut tags = Vec::new();
        for marker in lists {
            records += 1;
            let key = i32::from(marker.payload_word as u16 as i16) + base;
            let section = (marker.payload_word >> 16) as u16 as i16;
            *sections.entry(section).or_insert(0) += 1;
            let part = by_key.get(&key).and_then(|p| {
                u16::try_from(p.record.geometry_id)
                    .ok()
                    .and_then(|id| poly_names.get(&id))
                    .map(|n| (*n).to_string())
            });
            if part.is_none() {
                unresolved += 1;
            }
            if let Some(name) = &part {
                *names_by_section
                    .entry(section)
                    .or_default()
                    .entry(name[3..].to_string())
                    .or_insert(0) += 1;
            }
            tags.push(Tag { section, part });
        }
        for form in resolved
            .actor_markers
            .iter()
            .filter(|m| m.kind == ActorMarkerKind::Form)
        {
            let key = form.fire_origin_instance_key().map(|k| i32::from(k) + base);
            let part = key
                .and_then(|k| by_key.get(&k))
                .and_then(|p| u16::try_from(p.record.geometry_id).ok())
                .and_then(|id| poly_names.get(&id))
                .map_or("?", |n| &n[3..]);
            if let Some(location) = form.fire_origin_location() {
                *origins
                    .entry(location)
                    .or_default()
                    .entry(part.to_string())
                    .or_insert(0) += 1;
            }
        }
        if shown < 4 {
            shown += 1;
            let name = symbol_names.get(&entry.id).copied().unwrap_or("?");
            let listed: Vec<String> = tags
                .iter()
                .map(|t| format!("{}:{}", t.section, t.part.as_deref().unwrap_or("?")))
                .collect();
            println!("{name}: {listed:?}");
        }
    }
    println!("{records} OBJL records over {resources} resources, {unresolved} keys unresolved");
    println!("sections: {sections:?}");
    for (section, names) in &names_by_section {
        let mut shown: Vec<(&String, &usize)> = names.iter().collect();
        shown.sort_by(|a, b| b.1.cmp(a.1));
        let top: Vec<String> = shown
            .iter()
            .take(8)
            .map(|(n, c)| format!("{n}x{c}"))
            .collect();
        println!("  section {section}: {top:?}");
    }

    for (location, names) in &origins {
        let mut shown: Vec<(&String, &usize)> = names.iter().collect();
        shown.sort_by(|a, b| b.1.cmp(a.1));
        let top: Vec<String> = shown
            .iter()
            .take(6)
            .map(|(n, c)| format!("{n}x{c}"))
            .collect();
        println!("  fire origins at location {location}: {top:?}");
    }

    assert_eq!(records, 1_233, "the specification's OBJL count");
    assert_eq!(resources, 124, "the specification's resource count");
    // One-based, as the section-destruction handler indexes its own array:
    // `sections[(section - 1)]` at `0x10036AB3`.
    assert!(
        sections.keys().all(|s| (1..=8).contains(s)),
        "every tag names one of the eight body sections, one-based: {sections:?}"
    );
    assert_eq!(
        unresolved, 0,
        "every key names a placement of its own chassis"
    );
}

/// The assembled chassis carries the tags: an Atlas's arms, legs, head and
/// windshield each know their section, its decals know none, and the
/// mirror the animation leg found is here too — the `R`-named parts are the
/// left side.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn an_assembled_chassis_knows_which_section_each_part_falls_off_with() {
    use mercs_assets::chassis_model;
    let bytes = archive();
    let model = chassis_model::geometry(&bytes, "ATLAS", chassis_model::NEAREST_DETAIL_LEVEL);
    assert_eq!(model.part_sections.len(), model.part_nodes.len());
    let section_of = |name: &str| -> Option<u8> {
        let index = model.part_names.iter().position(|n| n == name)?;
        model.part_sections[index]
    };
    // Zero-based: head, left torso, centre torso, right torso, left arm,
    // right arm, left leg, right leg.
    assert_eq!(
        section_of("AT1WINSH"),
        Some(0),
        "the windshield is the head"
    );
    assert_eq!(
        section_of("AT1_HEAD"),
        Some(2),
        "the head part is the centre torso"
    );
    assert_eq!(section_of("AT1_HIPS"), Some(2));
    assert_eq!(section_of("AT1_RARM"), Some(4), "R-named, tagged left");
    assert_eq!(section_of("AT1_LARM"), Some(5), "L-named, tagged right");
    assert_eq!(section_of("AT1RULEG"), Some(6));
    assert_eq!(section_of("AT1LLLEG"), Some(7));
    assert_eq!(section_of("AT1DECLL"), None, "a decal stays on the wreck");
    for section in 0..8u8 {
        let parts = model.section_parts(section);
        let point = model.section_throw_point(section);
        println!(
            "ATLAS section {section}: {} parts {:?}, throw point {point:?}",
            parts.len(),
            parts
                .iter()
                .map(|p| model.part_names[*p].as_str())
                .collect::<Vec<_>>()
        );
        assert_eq!(parts.is_empty(), point.is_none());
    }
    assert!(
        model.section_parts(1).is_empty(),
        "no Atlas part is the left torso"
    );
    assert_eq!(
        model.section_parts(7).len(),
        4,
        "left-named leg, foot and two toes"
    );
    let (_, radius) = model.section_throw_point(5).expect("an arm");
    assert!(
        radius > 50.0 && radius < 2_000.0,
        "an arm's half-diagonal: {radius}"
    );
}

/// The per-node throw order the section-destruction thrower produces, over
/// every chassis the archive spawns: descendants before their parent, no node
/// twice in one section's list, and every tagged part reachable from some
/// section. Prints a few for the eye, and counts what a thrown subtree
/// carries beyond the section's own tag.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn a_section_throws_its_subtree_descendants_first_and_no_node_twice() {
    use mercs_assets::chassis_model;
    let bytes = archive();
    let bwd_group = prj_directory::parse_group(&bytes, "BWD").expect("BWD group");
    let mut chassis_seen = 0usize;
    let mut cross_tagged = 0usize;
    let mut removed = 0usize;
    let mut bare_bodies = 0usize;
    let mut bodies = 0usize;
    for symbol in &bwd_group.symbols {
        let model =
            chassis_model::geometry(&bytes, &symbol.name, chassis_model::NEAREST_DETAIL_LEVEL);
        if model.part_sections.iter().all(Option::is_none) {
            continue;
        }
        chassis_seen += 1;
        assert_eq!(
            model.node_order.len(),
            model
                .node_order
                .iter()
                .collect::<std::collections::BTreeSet<_>>()
                .len(),
            "{}: each node once in attachment order",
            symbol.name
        );
        let mut reached: BTreeMap<usize, u8> = BTreeMap::new();
        for section in 0..8u8 {
            let throws = model.section_part_throws(section);
            let names: Vec<String> = throws
                .iter()
                .map(|t| {
                    let name = t.part.map_or("bare", |p| &model.part_names[p][3..]);
                    let tag = model.node_sections.get(&t.node).copied();
                    let mark = match (t.flies, tag) {
                        (true, Some(s)) if s == section => String::new(),
                        (true, Some(s)) => {
                            cross_tagged += 1;
                            format!("(tagged {s})")
                        }
                        (true, None) => "(untagged)".to_string(),
                        (false, _) => {
                            removed += 1;
                            "(removed)".to_string()
                        }
                    };
                    if t.flies {
                        bodies += 1;
                        if t.part.is_none() {
                            bare_bodies += 1;
                        }
                    }
                    format!("{name}{mark}")
                })
                .collect();
            if chassis_seen <= 3 && !names.is_empty() {
                println!("{} section {section}: {names:?}", symbol.name);
            }
            let mut seen = std::collections::BTreeSet::new();
            for (mine, throw) in throws.iter().enumerate() {
                assert!(
                    seen.insert(throw.node),
                    "{}: node {} twice in section {section}",
                    symbol.name,
                    throw.node
                );
                if let Some(part) = throw.part {
                    reached.entry(part).or_insert(section);
                }
                // Descendants before their parent: the node's parent, if it is
                // in the list, comes later.
                let parent = model.node_parents.get(&throw.node).copied();
                if let Some(later) = throws.iter().position(|t| Some(t.node) == parent) {
                    assert!(
                        later > mine,
                        "{}: node {} thrown after its parent",
                        symbol.name,
                        throw.node
                    );
                }
            }
        }
        for (index, tag) in model.part_sections.iter().enumerate() {
            if tag.is_some() {
                assert!(
                    reached.contains_key(&index),
                    "{}: tagged part {} thrown by nobody",
                    symbol.name,
                    model.part_names[index]
                );
            }
        }
    }
    println!(
        "{chassis_seen} tagged chassis; {bodies} bodies over all eight sections, {bare_bodies} bare,          {cross_tagged} under another section's node, {removed} removed without a body"
    );
    assert!(chassis_seen > 20, "the roster's chassis: {chassis_seen}");

    // The Atlas, by name. The L-named leg is tagged the right leg (7); its
    // decal is category zero and is removed; the muzzle marker under an arm
    // is category `0x70` and is removed too (`0x10014D2E`, then
    // `0x10014D70`; this read it as flying until 2026-09-18).
    let atlas = chassis_model::geometry(&bytes, "ATLAS", chassis_model::NEAREST_DETAIL_LEVEL);
    let names = |section: u8| -> Vec<String> {
        atlas
            .section_part_throws(section)
            .iter()
            .map(|t| {
                let name = t
                    .part
                    .map_or("bare".to_string(), |p| atlas.part_names[p].clone());
                if t.flies { name } else { format!("{name}-") }
            })
            .collect()
    };
    assert_eq!(
        names(7),
        ["AT1LRTOE", "AT1DECLL-", "AT1LFTOE", "AT1LLLEG", "AT1LULEG"],
        "rear toe first (the last-attached child's subtree), the decal removed,          then the lower leg's children in attachment order, then up the chain"
    );
    assert_eq!(
        names(5),
        ["bare-", "AT1_LARM"],
        "the muzzle marker, removed, then the arm"
    );
    // The head answers with its windshield; that the runtime never asks for
    // the head — the handler throws for arms, legs and the centre torso only
    // — is the runtime's rule, not this one's.
    assert_eq!(names(0), ["AT1WINSH"]);
    assert_eq!(
        names(2).last().map(String::as_str),
        Some("AT1_HIPS"),
        "the centre torso is the root's subtree, the hips last"
    );
    assert_eq!(
        names(2).len(),
        atlas.node_order.len() - 1,
        "everything but the root"
    );

    // The two body nodes the fall tests against the ground: the torso part
    // and the bare arm mount, in registration order.
    let [torso, mount] = atlas.landing_nodes();
    let torso = torso.expect("a torso node");
    let mount = mount.expect("an arm mount");
    let head = atlas
        .part_names
        .iter()
        .position(|n| n == "AT1_HEAD")
        .unwrap();
    assert_eq!(
        atlas.thing_nodes.first().copied(),
        Some(atlas.part_nodes[head].node_key)
    );
    assert!(
        (torso.position[1] - atlas.min_y - 774.0).abs() < 2.0,
        "the torso node's origin above the feet: {torso:?}"
    );
    assert!(
        (torso.radius - 446.0).abs() < 2.0,
        "the torso geometry's sphere: {torso:?}"
    );
    assert_eq!(mount.radius, 0.0, "a bare node has no sphere");
    assert!(
        mount.position[1] > torso.position[1],
        "the mount sits higher: {mount:?}"
    );
}

/// **A wreck's scatter throws the whole model**, over every tagged chassis:
/// `0x1003551A` throws from the `GP\0\0`'s top node with a section argument
/// that is not zero, so every node is listed exactly once, descendants before
/// their parents, the top node last; the ones that fly are exactly the tagged
/// nodes not of category `0x70`, and every other node is finished. Key 1 is
/// walked as key 0's child, as its attachment names it.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn a_scatter_throws_every_node_once_and_flies_the_tagged_ones() {
    use mercs_assets::chassis_model;
    let bytes = archive();
    let bwd_group = prj_directory::parse_group(&bytes, "BWD").expect("BWD group");
    let (mut chassis_seen, mut flying) = (0usize, 0usize);
    for symbol in &bwd_group.symbols {
        let model =
            chassis_model::geometry(&bytes, &symbol.name, chassis_model::NEAREST_DETAIL_LEVEL);
        if model.part_sections.iter().all(Option::is_none) {
            continue;
        }
        chassis_seen += 1;
        let throws = model.scatter_throws();
        let nodes: std::collections::BTreeSet<i32> = throws.iter().map(|t| t.node).collect();
        assert_eq!(nodes.len(), throws.len(), "{}: a node twice", symbol.name);
        assert_eq!(
            nodes.len(),
            model.node_order.len(),
            "{}: every node, once",
            symbol.name
        );
        let top = throws.last().expect("a model");
        assert_eq!(
            top.node, model.node_namespace_base,
            "{}: key 0 last",
            symbol.name
        );
        assert!(!top.flies, "{}: the top node is finished", symbol.name);
        for (mine, throw) in throws.iter().enumerate() {
            let parent = model
                .node_parents
                .get(&throw.node)
                .or_else(|| model.node_named_parents.get(&throw.node))
                .copied()
                // `WARHAWK`'s key 0 names itself, which degrades to a root.
                .filter(|parent| *parent != throw.node);
            if let Some(later) = throws.iter().position(|t| Some(t.node) == parent) {
                assert!(
                    later > mine,
                    "{}: {} after its parent",
                    symbol.name,
                    throw.node
                );
            }
            let tagged = model.node_sections.contains_key(&throw.node);
            let marker = model.node_categories.get(&throw.node) == Some(&0x70);
            assert_eq!(
                throw.flies,
                tagged && !marker,
                "{}: {}",
                symbol.name,
                throw.node
            );
            flying += usize::from(throw.flies);
        }
    }
    println!("{chassis_seen} chassis, {flying} pieces");
    assert!(chassis_seen > 20);

    // A tank comes apart in five: the barrel, the two treads, the turret,
    // and last the hull.
    let tank = chassis_model::geometry(&bytes, "TANKA", chassis_model::NEAREST_DETAIL_LEVEL);
    let pieces: Vec<&str> = tank
        .scatter_throws()
        .iter()
        .filter(|t| t.flies)
        .filter_map(|t| t.part.map(|p| tank.part_names[p].as_str()))
        .collect();
    assert_eq!(
        pieces,
        ["KA1BAREL", "KA1LTRED", "KA1RTRED", "KA1TURRT", "KA1_MAIN"]
    );
}
