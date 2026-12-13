//! **Census of the face tasks** (G8): every type 1 `TSK\0` in the archive,
//! and every mission scene whose closure reaches one, bound to the faces its
//! node drew as the client draws them.
//!
//! **Ignored by default.** It needs the original `MW2.PRJ`:
//!
//! ```text
//! MERCS_PRJ=".../MW2.PRJ" cargo test -p mercs-app --release --test integration face_task_census:: -- --ignored --nocapture
//! ```
//!
//! What `docs/behavior/face-tasks.md` states as counts is asserted: 346
//! tasks in 21 resources; 324 star twinkles (`"88,92,93,94,95"`) on seven
//! `*STAR` resources; six whose only frame is 0, all `SPA2ARE5`'s cages,
//! which draw palette entry 0 on every face from the first tick.

use std::collections::{BTreeMap, BTreeSet};

use crate::common::archive;
use mercs_app::{face_tasks, world};
use mercs_assets::mission_runtime as assembly;
use mercs_formats::face_task::class0_palette_index;

#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn every_face_task_is_read_and_bound() {
    let bytes = archive();
    let resources = assembly::bwd_resources(&bytes);
    let mut total = 0usize;
    let mut texts: BTreeMap<String, usize> = BTreeMap::new();
    let mut carriers: BTreeMap<String, usize> = BTreeMap::new();
    let mut black_only = Vec::new();
    for (name, content) in &resources {
        for (_, interval, task) in face_tasks::face_tasks_of(content) {
            total += 1;
            let frames: Vec<String> = task
                .frames
                .iter()
                .map(|word| class0_palette_index(*word).to_string())
                .collect();
            *texts.entry(frames.join(",")).or_default() += 1;
            *carriers.entry(name.to_ascii_uppercase()).or_default() += 1;
            if task.frames == [0] {
                black_only.push((name.to_ascii_uppercase(), task.node_key, interval));
            }
        }
    }
    println!("face tasks: {total} in {} resources", carriers.len());
    for (text, count) in &texts {
        println!("face tasks: {count:>4} draw palette entries {text}");
    }
    for (resource, count) in &carriers {
        println!("face tasks: {resource} carries {count}");
    }
    assert_eq!(total, 346, "346 type 1 tasks in the archive");
    assert_eq!(carriers.len(), 21, "in 21 resources");
    assert_eq!(texts.get("88,92,93,94,95"), Some(&324), "324 star twinkles");
    assert_eq!(
        black_only,
        (3..=8)
            .map(|key| ("SPA2ARE5".to_string(), key, 10))
            .collect::<Vec<_>>(),
        "six tasks write palette entry 0 alone, spa2's cages, every 10 ticks"
    );

    let scenes = assembly::mission_scenes(&resources);
    assert_eq!(scenes.len(), 108, "every mission scene");
    let mut reaching = BTreeSet::new();
    let mut spa2_cage_faces = 0usize;
    for scene in &scenes {
        let closure = assembly::closure_of(&resources, scene);
        let built = world::assemble(&bytes, &closure);
        let tasks = &built.face_tasks;
        if tasks.bound.is_empty() && tasks.unbound.is_empty() {
            continue;
        }
        reaching.insert(scene.clone());
        let mut by_resource: BTreeMap<&str, (usize, usize)> = BTreeMap::new();
        for bound in &tasks.bound {
            let entry = by_resource.entry(bound.resource.as_str()).or_default();
            entry.0 += 1;
            entry.1 += bound.faces.len();
            // Where its faces stand, the middle of their corners.
            let corners: Vec<[f32; 3]> = built.faces[bound.faces.clone()]
                .iter()
                .flat_map(|face| {
                    face.positions[..face.corners]
                        .iter()
                        .map(|p| [p.x, p.y, p.z])
                })
                .collect();
            let low =
                [0, 1, 2].map(|axis| corners.iter().map(|c| c[axis]).fold(f32::MAX, f32::min));
            let high =
                [0, 1, 2].map(|axis| corners.iter().map(|c| c[axis]).fold(f32::MIN, f32::max));
            println!(
                "face tasks: {scene}: {}#{} spans {low:?} to {high:?}",
                bound.resource, bound.key
            );
            let middle = [0, 1, 2].map(|axis| {
                corners.iter().map(|c| c[axis]).sum::<f32>() / corners.len().max(1) as f32
            });
            println!(
                "face tasks: {scene}: {}#{} every {} ticks, palette {:?}, faces {:?} about ({:.0}, {:.0}, {:.0})",
                bound.resource,
                bound.key,
                bound.interval,
                bound
                    .task
                    .frames
                    .iter()
                    .map(|w| class0_palette_index(*w))
                    .collect::<Vec<_>>(),
                bound.faces,
                middle[0],
                middle[1],
                middle[2]
            );
            if scene == "spa2scn1" && bound.resource == "SPA2ARE5" {
                spa2_cage_faces += bound.faces.len();
                for index in bound.faces.clone() {
                    for clock in [0, 1, 9, 10, 5_000] {
                        assert_eq!(tasks.word(index, clock), Some(0), "{index} at {clock}");
                    }
                }
            }
        }
        // An unbound task's node drew no face in the world: hidden at load,
        // or every face of fewer than three corners, which the world drops
        // (each `STAR` point is one one-corner face).
        let mut unbound: BTreeMap<&str, usize> = BTreeMap::new();
        for (resource, _) in &tasks.unbound {
            *unbound.entry(resource.as_str()).or_default() += 1;
        }
        println!("face tasks: {scene}: unbound by resource {unbound:?}");
        println!(
            "face tasks: {scene}: {} bound to {} faces, {} unbound; by resource {by_resource:?}",
            tasks.bound.len(),
            tasks.face_count(),
            tasks.unbound.len()
        );
    }
    assert!(reaching.contains("spa2scn1"));
    assert_eq!(
        spa2_cage_faces, 36,
        "spa2's six cage nodes draw six faces each"
    );
}
