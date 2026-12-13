//! **What the class 3 chassis look like to the Mech model reader.**
//!
//! ```text
//! MERCS_PRJ=".../MW2.PRJ" cargo test -p mercs-assets --release --test integration corpus_class3_models:: -- --ignored --nocapture
//! ```
//!
//! Class 3 — `BUILDING`, `DUMBTURT`, `SAMSITE`, `TURRETA`–`TURRETJ` — is its
//! own callback family (`0x10058E16`, `0x100587E0`, `0x10058A32`,
//! `0x10058B17`): no translating physics, a pan node at `+0xD90` and a tilt
//! node at `+0xD94`. See `docs/behavior/non-mech-movement-classes.md`.

use mercs_assets::chassis_model;
use mercs_formats::{bwd, mgeo, prj_directory};

fn archive() -> Vec<u8> {
    let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ is not set; point it at an archive");
    std::fs::read(&path).expect("archive readable")
}

#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn every_class_3_chassis_reads_as_a_model() {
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
        if classes.first().map(|c| c.class) != Some(3) {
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
            "== {} mgeo {:?} tasks {tasks} parts {} triangles {} height {:.0} sphere {:.0} bounds {:?}",
            symbol.name,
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
    assert_eq!(count, 13);
}

/// **A turret's pose turns its guns about its mount.** `TURRETB`'s pan node
/// is `TB1_BODY` and its tilt node hangs off it with both guns; a pan of 90
/// degrees carries a gun a quarter turn about the mount's vertical axis, and
/// a tilt raises its muzzle end. The base does not move.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn a_turrets_pose_turns_its_guns_about_its_mount() {
    use mercs_assets::pose;
    let bytes = archive();
    let model = chassis_model::geometry(&bytes, "TURRETB", chassis_model::NEAREST_DETAIL_LEVEL);
    let (pan, tilt) = model.mount_nodes();
    assert!(pan.is_some() && tilt.is_some());
    let pivot = model.mount_pivot().expect("a mount");
    let gun = model
        .part_names
        .iter()
        .position(|name| name == "TB1_LGUN")
        .expect("a left gun");
    let base = model
        .part_names
        .iter()
        .position(|name| name == "TB1_BASE")
        .expect("a base");
    // A point ahead of the mount on the gun's own line.
    let muzzle = [pivot[0] + 100.0, pivot[1] + 270.0, pivot[2] + 800.0];

    let panned = pose::compose(&model, &pose::emplacement_channels(&model, 0.0, 90.0));
    assert!(panned.transforms[base] == pose::Pose::rest(&model).transforms[base]);
    let turned = panned.turn_about(gun, pivot, muzzle);
    let before = [muzzle[0] - pivot[0], muzzle[2] - pivot[2]];
    let after = [turned[0] - pivot[0], turned[2] - pivot[2]];
    // A quarter turn in the horizontal plane keeps the length and makes the
    // two offsets perpendicular.
    let dot = before[0] * after[0] + before[1] * after[1];
    let length = |v: [f32; 2]| (v[0] * v[0] + v[1] * v[1]).sqrt();
    assert!(dot.abs() < 1.0, "{before:?} to {after:?}");
    assert!((length(before) - length(after)).abs() < 1.0);
    assert!((turned[1] - muzzle[1]).abs() < 1.0, "a pan does not lift");

    let tilted = pose::compose(&model, &pose::emplacement_channels(&model, 20.0, 0.0));
    let tilt_origin = model
        .node_origins
        .get(&tilt.expect("a tilt node"))
        .copied()
        .expect("where the tilt node sits");
    let raised = tilted.turn_about(gun, tilt_origin, muzzle);
    assert!(
        raised[1] > muzzle[1] + 100.0,
        "a positive tilt raises the muzzle: {raised:?}"
    );
}
