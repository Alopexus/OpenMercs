//! **Census of the spin tasks** (W8): every type 0 `TSK\0` in the archive,
//! and every mission scene whose closure reaches one, bound to the node its
//! resource places as the client's `turbines` binds it.
//!
//! **Ignored by default.** It needs the original `MW2.PRJ`:
//!
//! ```text
//! MERCS_PRJ=".../MW2.PRJ" cargo test -p mercs-app --release --test integration spin_task_census:: -- --ignored --nocapture
//! ```
//!
//! What `docs/behavior/spin-tasks.md` states as counts is asserted: six
//! tasks, all `IVA1ARE1`'s, on its six "Blade" placements, reached by
//! `iva1scn1` alone; one with no period authored, which W9's correction
//! (the owner's Q7) and nothing else meets.

use std::collections::BTreeSet;

use crate::common::archive;
use mercs_app::{spin_tasks, world};
use mercs_assets::mission_runtime as assembly;

#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn every_spin_task_turns_a_placed_blade() {
    let bytes = archive();
    let resources = assembly::bwd_resources(&bytes);
    let mut carriers = BTreeSet::new();
    let mut total = 0usize;
    let mut unperiodic = 0usize;
    let mut corrected = Vec::new();
    for (name, content) in &resources {
        for (offset, task) in spin_tasks::spin_tasks_of(content) {
            total += 1;
            unperiodic += usize::from(task.period_seconds.is_none());
            if let (meant, Some(_)) = spin_tasks::corrected(name, task.clone()) {
                corrected.push((name.to_ascii_uppercase(), task.node_key, meant.degrees));
            }
            carriers.insert(name.to_ascii_uppercase());
            println!(
                "spin tasks: {name} at {offset}: node {} turns {:?} degrees a period of {:?} s ({} ticks)",
                task.node_key,
                task.degrees,
                task.period_seconds,
                task.ticks_per_period()
            );
        }
    }
    assert_eq!(total, 6, "six type 0 tasks in the archive");
    assert_eq!(unperiodic, 1, "one, \"26;0,0,1201.0\", authors no period");
    // W9: the owner's correction meets that one task and no other.
    assert_eq!(
        corrected,
        vec![("IVA1ARE1".to_string(), 26, [0.0, 0.0, 120.0])],
        "the correction takes blade 26 alone to 120 degrees a second"
    );
    assert_eq!(
        carriers.into_iter().collect::<Vec<_>>(),
        vec!["IVA1ARE1".to_string()]
    );

    let scenes = assembly::mission_scenes(&resources);
    assert_eq!(scenes.len(), 108, "every mission scene");
    let mut reaching = Vec::new();
    for scene in &scenes {
        let closure = assembly::closure_of(&resources, scene);
        let tasks: Vec<(String, mercs_formats::spin_task::SpinTask)> = closure
            .iter()
            .flat_map(|(name, content)| {
                spin_tasks::spin_tasks_of(content)
                    .into_iter()
                    .map(|(_, task)| (name.to_ascii_uppercase(), task))
            })
            .collect();
        if tasks.is_empty() {
            continue;
        }
        reaching.push(scene.clone());
        let built = world::assemble(&bytes, &closure);
        for (resource, task) in &tasks {
            let key = i16::try_from(task.node_key).expect("a key");
            let pair = (resource.clone(), key);
            let frame = built
                .placement_frames
                .get(&pair)
                .unwrap_or_else(|| panic!("{scene}: {resource}#{key} is placed"));
            let faces = built
                .placement_faces
                .get(&pair)
                .unwrap_or_else(|| panic!("{scene}: {resource}#{key} draws faces"));
            let parent = built.placement_parents.get(&pair).copied();
            let hub = frame.apply([0.0, 0.0, 0.0]);
            println!(
                "spin tasks: {scene}: {resource}#{key} under #{parent:?}, {} faces, its hub at ({:.0}, {:.0}, {:.0}), its axle along ({:.3}, {:.3}, {:.3})",
                faces.len(),
                hub[0],
                hub[1],
                hub[2],
                frame.rows[0][2],
                frame.rows[1][2],
                frame.rows[2][2]
            );
            assert!(!faces.is_empty());
            assert!(parent.is_some(), "a blade hangs from its turbine");
        }
    }
    assert_eq!(reaching, vec!["iva1scn1".to_string()]);
}
