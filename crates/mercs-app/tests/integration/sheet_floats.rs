//! **The terrain sheets a scene holds over its floor** (the owner's
//! checklist 27: "A few of myb1scn1's mountains (especially g-marker) are
//! raised a bit too high above the ground relief ... (same likely goes for
//! the originals in classic)").
//!
//! ```text
//! MERCS_PRJ=".../MW2.PRJ" cargo test -p mercs-app --release --test integration sheet_floats:: -- --ignored --nocapture
//! ```
//!
//! The census: over every mission scene, every kind-5 sheet the world
//! stands a Mech on whose lowest corner lies over the floor plane, with how
//! far, how much of it lies at that level, and how its placement is
//! authored. It measures the world as assembled (the faces it draws, and
//! beside them its collision's own polygons), not a reading of the archive
//! beside it.
use std::collections::{BTreeMap, HashMap};

use crate::common::archive;
use mercs_app::world;
use mercs_app::world_repairs::AssembleOptions;
use mercs_assets::mission_runtime as assembly;
use mercs_assets::scene;

/// The floor's band, archive units: a corner within it is on the floor
/// (`mercs-remake`'s `world_sheet_check::FLOOR_BAND`).
const FLOOR_BAND: f32 = 0.5;

/// One sheet held over the floor.
struct Float {
    scene: String,
    poly: String,
    resource: String,
    key: i16,
    kind: i16,
    lift: f32,
    top: f32,
    corners: usize,
    at_lift: usize,
    plan: [f32; 2],
    /// The lowest corner of its collision (the world's scenery polygons).
    stood: Option<f32>,
    authored: String,
}

fn floats(bytes: &[u8], options: AssembleOptions) -> Vec<Float> {
    let resources = assembly::bwd_resources(bytes);
    let scenes = assembly::mission_scenes(&resources);
    assert_eq!(scenes.len(), 108, "every mission scene");
    let group = mercs_formats::prj_directory::parse_group(bytes, "POLY").expect("a POLY group");
    let names: HashMap<i16, String> = group
        .symbols
        .iter()
        .filter_map(|s| Some((i16::try_from(s.resource_id).ok()?, s.name.clone())))
        .collect();
    let mut out = Vec::new();
    for name in &scenes {
        let closure = assembly::closure_of(&resources, name);
        let world = world::assemble_with(bytes, &closure, options);
        // Each placement as the archive authors it.
        let mut placed: HashMap<(String, i16), (i16, i16, String)> = HashMap::new();
        for resource in scene::resolve_closure(&closure) {
            let Some(resolved) = resource.resolution.as_ref() else {
                continue;
            };
            for placement in &resolved.placements {
                let record = &placement.record;
                placed.insert(
                    (
                        resource.name.to_ascii_uppercase(),
                        record.authored_instance_key,
                    ),
                    (
                        record.geometry_id,
                        placement.node_kind,
                        format!(
                            "{:?} at {:?} scale {:?}",
                            placement.space, record.translation, record.build_scale
                        ),
                    ),
                );
            }
        }
        // The collision's lowest corner of each kind-5 target, by placement.
        let mut stood: HashMap<(String, i16), f32> = HashMap::new();
        for (index, target) in world.scenery.iter().enumerate() {
            let Some(range) = target.polygons else {
                continue;
            };
            if !target.contributes_support {
                continue;
            }
            let start = range.start as usize;
            let low = world.scenery_polygons[start..start + range.count as usize]
                .iter()
                .flatten()
                .map(|c| c.y)
                .fold(f32::INFINITY, f32::min);
            let entry = stood
                .entry(world.scenery_keys[index].clone())
                .or_insert(f32::INFINITY);
            *entry = entry.min(low);
        }
        // What is drawn: every kind-5 placement's faces.
        for (pair, range) in &world.placement_faces {
            let Some((geometry, kind, authored)) = placed.get(pair).cloned() else {
                continue;
            };
            if kind != 5 {
                continue;
            }
            let corners: Vec<[f32; 3]> = world.faces[range.clone()]
                .iter()
                .flat_map(|face| {
                    face.positions[..face.corners]
                        .iter()
                        .map(|c| [c.x, c.y, c.z])
                })
                .collect();
            if corners.is_empty() {
                continue;
            }
            let low = corners.iter().map(|c| c[1]).fold(f32::INFINITY, f32::min);
            if low <= FLOOR_BAND {
                continue;
            }
            let span = |axis: usize| {
                let (lo, hi) = corners
                    .iter()
                    .fold((f32::INFINITY, f32::NEG_INFINITY), |(lo, hi), c| {
                        (lo.min(c[axis]), hi.max(c[axis]))
                    });
                hi - lo
            };
            out.push(Float {
                scene: name.clone(),
                poly: names.get(&geometry).cloned().unwrap_or_default(),
                resource: pair.0.clone(),
                key: pair.1,
                kind,
                lift: low,
                top: corners
                    .iter()
                    .map(|c| c[1])
                    .fold(f32::NEG_INFINITY, f32::max),
                corners: corners.len(),
                at_lift: corners.iter().filter(|c| c[1] - low <= FLOOR_BAND).count(),
                plan: [span(0), span(2)],
                stood: stood.get(pair).copied(),
                authored,
            });
        }
    }
    out.sort_by(|a, b| (&a.scene, &a.poly, a.key).cmp(&(&b.scene, &b.poly, b.key)));
    out
}

/// **The rule** (`RULE` 108, `mercs_app::sheet_floats`): under it every
/// group of touching sheets wholly over its floor, within a metre, lies at
/// the authors' own centimetre, drawn and stood on alike; what stands on a
/// sheet that reaches the floor, what is at the margin already and what
/// stands past the reach are where the archive puts them. Prints what
/// moved, scene by scene.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn the_rule_sets_the_floating_groups_down_and_nothing_else() {
    use mercs_app::sheet_floats::SheetFloats;
    let bytes = archive();
    let authored = floats(&bytes, AssembleOptions::default());
    let ruled = floats(
        &bytes,
        AssembleOptions {
            sheet_floats: SheetFloats::SetDown,
            ..AssembleOptions::default()
        },
    );
    let lift_in = |found: &[Float], scene: &str, poly: &str| {
        found
            .iter()
            .find(|f| f.scene == scene && f.poly.eq_ignore_ascii_case(poly))
            .map(|f| f.lift)
    };
    // the_sheets_a_scene_holds_over_its_floor (the tests' audit, C148: the census
    // that asserted only that it found the sheets the sheet checks' logs name,
    // over the same `floats` call): which sheets of which scenes stand wholly
    // over the floor, and how far.
    let mut by_scene: BTreeMap<&str, Vec<&Float>> = BTreeMap::new();
    for float in &authored {
        by_scene.entry(&float.scene).or_default().push(float);
    }
    println!(
        "{} sheets over the floor in {} of 108 scenes",
        authored.len(),
        by_scene.len()
    );
    for (scene, rows) in &by_scene {
        println!("{scene}: {}", rows.len());
        for f in rows {
            println!(
                "   {:<9} {}#{:<3} kind {} lift {:>9.2} top {:>9.1}  {:>4} of {:>4} corners at the lift  plan {:>6.0} x {:>6.0}  collision from {:?}  {}",
                f.poly,
                f.resource,
                f.key,
                f.kind,
                f.lift,
                f.top,
                f.at_lift,
                f.corners,
                f.plan[0],
                f.plan[1],
                f.stood,
                f.authored
            );
        }
    }
    // What the sheet checks' logs say of the four scenes that share out1's
    // mountains: range G's `GA` 0.43 m over myb1's floor and 0.15 m over
    // dom1's, range L 0.26 m over rog1's.
    let census = "the_sheets_a_scene_holds_over_its_floor";
    assert_eq!(
        lift_in(&authored, "myb1scn1", "TLAMTNGA"),
        Some(43.0),
        "{census}"
    );
    assert_eq!(
        lift_in(&authored, "dom1scn1", "TLAMTNGA"),
        Some(15.0),
        "{census}"
    );
    assert_eq!(
        lift_in(&authored, "rog1scn1", "TLAMTNLA"),
        Some(26.0),
        "{census}"
    );
    // And two things the logs do not say. A sheet over the floor is not
    // always one in the air: out1's crater rings (`T_ACRTRA`, 0.54 m) stand
    // on their own aprons, which lie 1 cm up, as `TLAMTNDA` does on dom1.
    // And the out maps' range J is 8 to 10 cm up on out1 itself.
    assert_eq!(
        lift_in(&authored, "out1scn1", "TLAMTNJA"),
        Some(10.0),
        "{census}"
    );
    assert_eq!(
        lift_in(&authored, "out1scn1", "T_ACRTRA"),
        Some(54.0),
        "{census}"
    );
    assert_eq!(
        lift_in(&authored, "out1scn1", "T_ACRTZA"),
        Some(1.0),
        "{census}"
    );
    assert_eq!(
        lift_in(&authored, "dom1scn1", "TLAMTNDA"),
        Some(1.0),
        "{census}"
    );
    // What moved: every sheet whose lift changed, by scene.
    let mut moved: BTreeMap<&str, Vec<String>> = BTreeMap::new();
    let mut count = 0;
    for before in &authored {
        let after = ruled
            .iter()
            .find(|f| {
                f.scene == before.scene && f.resource == before.resource && f.key == before.key
            })
            .map(|f| f.lift);
        // A sheet set down to the floor's band is no longer in the census.
        let now = after.unwrap_or(0.0);
        if (now - before.lift).abs() > 0.01 {
            count += 1;
            moved
                .entry(&before.scene)
                .or_default()
                .push(format!("{} {:.0} to {:.0}", before.poly, before.lift, now));
        }
        // Drawn and stood on alike, before and after.
        assert_eq!(
            before.stood,
            Some(before.lift),
            "{} {}",
            before.scene,
            before.poly
        );
    }
    for after in &ruled {
        assert_eq!(
            after.stood,
            Some(after.lift),
            "{} {}",
            after.scene,
            after.poly
        );
    }
    println!("{count} sheets set down in {} scenes", moved.len());
    for (scene, rows) in &moved {
        println!("{scene}: {}", rows.join("; "));
    }
    // Nothing is new in the census, and nothing moved up.
    assert!(ruled.len() <= authored.len());
    for after in &ruled {
        let before = authored
            .iter()
            .find(|f| f.scene == after.scene && f.resource == after.resource && f.key == after.key)
            .unwrap_or_else(|| {
                panic!(
                    "{} {} was not over the floor before",
                    after.scene, after.poly
                )
            });
        assert!(after.lift <= before.lift, "{} {}", after.scene, after.poly);
        // What is left over the floor within the reach is at the margin, or
        // stands in a group that reaches the floor (a ring on its apron, a
        // line over its strip), or keeps its place in a group that moved
        // (range J's higher sheets).
        assert!(after.lift >= 1.0, "{} {}", after.scene, after.poly);
    }
    // The mountains he named, and the ones he was told of.
    for (scene, poly, before, after) in [
        ("myb1scn1", "TLAMTNGA", 43.0, 1.0),
        ("med1scn1", "TLAMTNGA", 43.0, 1.0),
        ("dom1scn1", "TLAMTNGA", 15.0, 1.0),
        ("rog1scn1", "TLAMTNLA", 26.0, 1.0),
        ("sur1scn1", "TLBMTNXA", 28.0, 1.0),
        // Range J is one group: its lowest sheet to the margin, the two
        // that stood 2 cm over it still 2 cm over it.
        ("out1scn1", "TLAMTNJB", 8.0, 1.0),
        ("out1scn1", "TLAMTNJA", 10.0, 3.0),
        // Left exactly where they are: a ring on its apron, the apron at
        // the margin, lines over a strip on the floor, the training
        // runway, sig1's mesas, buz1's top.
        ("out1scn1", "T_ACRTRA", 54.0, 54.0),
        ("out1scn1", "T_ACRTZA", 1.0, 1.0),
        ("dom1scn1", "TLAMTNDA", 1.0, 1.0),
        ("mcc4scn1", "TL1LINEB", 32.0, 32.0),
        ("tra1scn1", "TL1STRPQ", 129.0, 129.0),
        ("sig1scn1", "TMBMESAT", 163.0, 163.0),
        ("buz1scn1", "TL1STRPQ", 10_003.0, 10_003.0),
    ] {
        assert_eq!(
            lift_in(&authored, scene, poly),
            Some(before),
            "{scene} {poly} before"
        );
        assert_eq!(
            lift_in(&ruled, scene, poly),
            Some(after),
            "{scene} {poly} after"
        );
    }
}

/// **How the sheets of the scenes that move touch one another** (prints):
/// for each pair that shares a placed corner, each one's own lowest
/// corner, how many corners they share and between what heights. What
/// decides whether a group moves whole or each sheet on its own.
#[cfg(feature = "instruments")]
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn how_the_floating_sheets_touch() {
    let bytes = archive();
    let resources = assembly::bwd_resources(&bytes);
    let group = mercs_formats::prj_directory::parse_group(&bytes, "POLY").expect("a POLY group");
    let entries: HashMap<u16, &mercs_formats::prj_directory::PrjResourceEntry> =
        group.resources.iter().map(|e| (e.id, e)).collect();
    let names: HashMap<i16, String> = group
        .symbols
        .iter()
        .filter_map(|s| Some((i16::try_from(s.resource_id).ok()?, s.name.clone())))
        .collect();
    let mesh_of = |id: i16| {
        let entry = entries.get(&u16::try_from(id).ok()?)?;
        let content = mercs_formats::prj_directory::resource_content(&bytes, entry).ok()?;
        let resource = mercs_formats::poly::parse(content).ok()?;
        Some(mercs_assets::mesh::build(&resource, scene::SCENE_BASIS))
    };
    for name in [
        "dom1scn1", "med1scn1", "out1scn1", "rog1scn1", "sur1scn1", "dou1scn1", "mcc4scn1",
        "mcc2scn1", "sig1scn1",
    ] {
        let closure = assembly::closure_of(&resources, name);
        for resource in scene::resolve_closure(&closure) {
            let Some(resolved) = resource.resolution.as_ref() else {
                continue;
            };
            let poly = |key: i16| {
                resolved
                    .placements
                    .iter()
                    .find(|p| p.record.authored_instance_key == key)
                    .and_then(|p| names.get(&p.record.geometry_id))
                    .cloned()
                    .unwrap_or_default()
            };
            let touches = mercs_app::sheet_floats::touches(resolved, mesh_of);
            // Only the pairs with a member over the floor.
            for t in touches
                .iter()
                .filter(|t| t.lows.iter().any(|low| *low > 0.5))
            {
                println!(
                    "{name} {:<9} low {:>7.1}  with {:<9} low {:>7.1}: {:>3} corners shared, {:.1} to {:.1}",
                    poly(t.keys[0]),
                    t.lows[0],
                    poly(t.keys[1]),
                    t.lows[1],
                    t.shared,
                    t.shared_span[0],
                    t.shared_span[1]
                );
            }
        }
    }
}
