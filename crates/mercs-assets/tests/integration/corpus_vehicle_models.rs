//! **What the shared family's other chassis — raw classes 2, 4, 5 and 8 —
//! look like to the Mech model reader**, and which node their aim turns.
//!
//! ```text
//! MERCS_PRJ=".../MW2.PRJ" cargo test -p mercs-assets --release --test integration corpus_vehicle_models:: -- --ignored --nocapture
//! ```
//!
//! These classes install the Mech's own callbacks. The physical update ends by
//! sending the torso articulation to the node at `+0xD90` (`0x1003A3E3`) and
//! an elevation to the node at `+0xD94` (`0x1003A365`), the chassis's first
//! two `THNG` registrations. See `docs/behavior/non-mech-movement-classes.md`.

use mercs_assets::chassis_model;
use mercs_formats::{bwd, mgeo, prj_directory};

fn archive() -> Vec<u8> {
    let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ is not set; point it at an archive");
    std::fs::read(&path).expect("archive readable")
}

#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn every_shared_family_vehicle_reads_as_a_model() {
    let bytes = archive();
    let bwd_group = prj_directory::parse_group(&bytes, "BWD").expect("BWD");
    let mgeo_group = prj_directory::parse_group(&bytes, "MGEO").expect("MGEO");
    let mut count = 0;
    for symbol in &bwd_group.symbols {
        let Some(entry) = bwd_group
            .resources
            .iter()
            .find(|e| e.id == symbol.resource_id)
        else {
            continue;
        };
        let Ok(content) = prj_directory::resource_content(&bytes, entry) else {
            continue;
        };
        let Ok(file) = bwd::parse(content) else {
            continue;
        };
        let Ok(classes) = bwd::actor_class_records(content, &file) else {
            continue;
        };
        let class = classes.first().map(|c| c.class);
        if !matches!(class, Some(2 | 4 | 5 | 8)) {
            continue;
        }
        count += 1;
        let definition = bwd::model_definition_records(content, &file)
            .ok()
            .and_then(|d| d.first().cloned());
        let record = definition.as_ref().and_then(|d| {
            let s = mgeo_group
                .symbols
                .iter()
                .find(|s| s.name.eq_ignore_ascii_case(&d.name))?;
            let e = mgeo_group
                .resources
                .iter()
                .find(|e| e.id == s.resource_id)?;
            mgeo::parse(prj_directory::resource_content(&bytes, e).ok()?).ok()
        });
        let model =
            chassis_model::geometry(&bytes, &symbol.name, chassis_model::NEAREST_DETAIL_LEVEL);
        let tasks = file.chunks.iter().filter(|c| c.tag == "TSK\0").count();
        println!(
            "== class {class:?} {} anim {:?} mgeo {:?} tasks {tasks} parts {} triangles {} height {:.0} sphere {:.0} bounds {:?}",
            symbol.name,
            mercs_assets::chassis_animation::animation(&bytes, &symbol.name)
                .map(|a| (a.keys.len(), a.tracks.len())),
            record.map(|r| r.decoded),
            model.parts,
            model.triangles.len(),
            model.height(),
            model.sphere_radius,
            model.bounds
        );
        println!(
            "   thing nodes {:?} torso {:?} eye {:?} fire origins {:?}",
            model.thing_nodes,
            model.torso_node(),
            model.eye_node,
            model.fire_origin_nodes
        );
        for (index, name) in model.part_names.iter().enumerate() {
            let node = &model.part_nodes[index];
            println!(
                "   part {name:<10} node {} parent {:?} section {:?} origin {:?}",
                node.node_key,
                node.parent_key,
                model.part_sections[index],
                model.node_origins.get(&node.node_key)
            );
        }
    }
    assert_eq!(
        count, 45,
        "24 of class 2, 6 of class 4, 13 of class 5, 2 of class 8"
    );
}

/// **The node this project names a Mech's torso is the first `THNG` node on
/// 62 of the 67 Mech chassis, and on no other chassis.** The name rule
/// (`ChassisModel::torso_node`) walks up from `_HEAD` or `WINSH`; the original
/// turns `+0xD90` for every class in the shared family. On a Mech the two
/// agree but for `CICADA`, `DUMBFUCK`, `PEGASUS`, `SAVANNA` and `VEHICLEI`;
/// off the Mechs the name rule finds a hull or nothing, which is why every
/// other class is posed about its mount.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn the_torso_name_rule_is_the_first_thing_node_on_a_mech_alone() {
    let bytes = archive();
    let bwd_group = prj_directory::parse_group(&bytes, "BWD").expect("BWD");
    let mut mech_disagreements = Vec::new();
    let (mut mech_agreements, mut other_agreements) = (0, 0);
    for symbol in &bwd_group.symbols {
        let Some(entry) = bwd_group
            .resources
            .iter()
            .find(|e| e.id == symbol.resource_id)
        else {
            continue;
        };
        let Ok(content) = prj_directory::resource_content(&bytes, entry) else {
            continue;
        };
        let Ok(file) = bwd::parse(content) else {
            continue;
        };
        let Some(class) = bwd::actor_class_records(content, &file)
            .ok()
            .and_then(|classes| classes.first().map(|c| c.class))
        else {
            continue;
        };
        let model =
            chassis_model::geometry(&bytes, &symbol.name, chassis_model::NEAREST_DETAIL_LEVEL);
        let torso = model
            .named_torso_node()
            .map(|key| key + model.node_namespace_base);
        // The node the articulation turns is the registration everywhere.
        if let Some(first) = model.mount_nodes().0 {
            assert_eq!(
                model
                    .torso_node()
                    .map(|key| key + model.node_namespace_base),
                Some(first),
                "{}",
                symbol.name
            );
        }
        let agrees = torso.is_some() && torso == model.mount_nodes().0;
        match (class, agrees) {
            (1, true) => mech_agreements += 1,
            (1, false) => mech_disagreements.push(symbol.name.to_ascii_uppercase()),
            (_, true) => other_agreements += 1,
            _ => {}
        }
    }
    mech_disagreements.sort();
    assert_eq!(mech_agreements, 62);
    assert_eq!(
        mech_disagreements,
        ["CICADA", "DUMBFUCK", "PEGASUS", "SAVANNA", "VEHICLEI"]
    );
    assert_eq!(other_agreements, 0);
}

/// **A tank's aim turns its turret and the guns on it, and not its hull.**
/// `TANKB`'s first `THNG` node is `KB1TURRT`, and both guns hang off the
/// second, which hangs off the turret; a pan of 90 degrees carries a gun a
/// quarter turn about the turret, and the hull stays where it is.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn a_tanks_pan_turns_its_turret_about_its_mount() {
    use mercs_assets::pose;
    let bytes = archive();
    let model = chassis_model::geometry(&bytes, "TANKB", chassis_model::NEAREST_DETAIL_LEVEL);
    let part = |name: &str| {
        model
            .part_names
            .iter()
            .position(|part| part == name)
            .unwrap_or_else(|| panic!("no {name}"))
    };
    let (turret, gun, hull) = (part("KB1TURRT"), part("KB1_LGUN"), part("KB1_MAIN"));
    let mount = model.mount_nodes().0.expect("a mount");
    assert_eq!(model.part_nodes[turret].node_key, mount);
    let pivot = model.mount_pivot().expect("a pivot");

    let panned = pose::compose(&model, &pose::mount_torso_channels(&model, 0.0, 90.0));
    let rest = pose::Pose::rest(&model);
    assert!(panned.transforms[hull] == rest.transforms[hull]);
    let muzzle = [pivot[0] + 100.0, pivot[1] + 50.0, pivot[2] + 800.0];
    let turned = panned.turn_about(gun, pivot, muzzle);
    let before = [muzzle[0] - pivot[0], muzzle[2] - pivot[2]];
    let after = [turned[0] - pivot[0], turned[2] - pivot[2]];
    let dot = before[0] * after[0] + before[1] * after[1];
    let length = |v: [f32; 2]| (v[0] * v[0] + v[1] * v[1]).sqrt();
    assert!(dot.abs() < 1.0, "{before:?} to {after:?}");
    assert!((length(before) - length(after)).abs() < 1.0);
    assert!((turned[1] - muzzle[1]).abs() < 1.0, "a pan does not lift");
}

/// **The aim's elevation turns a Mech's two arms and a tank's barrel, and
/// nothing else.** The shared family's second `THNG` node is the bare node
/// both arms hang off on every Mech, and `KA1BAREL` on `TANKA`; twenty
/// degrees on it moves each of those parts and leaves the torso, the legs
/// and the turret where they were.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn the_elevation_turns_the_arms_and_the_barrel_alone() {
    use mercs_assets::pose;
    let bytes = archive();
    for (chassis, turned) in [
        ("TIMBRWLF", &["TW1_LARM", "TW1_RARM"][..]),
        ("TANKA", &["KA1BAREL"][..]),
    ] {
        let model = chassis_model::geometry(&bytes, chassis, chassis_model::NEAREST_DETAIL_LEVEL);
        let posed = pose::compose(&model, &pose::elevation_channels(&model, 20.0));
        let rest = pose::Pose::rest(&model);
        for (index, name) in model.part_names.iter().enumerate() {
            let moved = posed.transforms[index] != rest.transforms[index];
            assert_eq!(
                moved,
                turned.contains(&name.as_str()),
                "{chassis}: {name} moved {moved}"
            );
        }
    }
}
