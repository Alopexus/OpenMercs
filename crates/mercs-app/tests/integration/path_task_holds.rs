#![cfg_attr(not(feature = "instruments"), allow(unused_imports))]
// The census is an instrument (the tests' audit, 2026-12-08, C146): out of the suite, kept
// behind the crate's `instruments` feature (`--features instruments -- --ignored`); its one
// assertion (buz1scn1 has path tasks) is made by `held_dropships` and `mission_world`. `hold_of`
// stays, `held_dropships` calls it.
//! **Census: every path task whose object stands still before it moves**
//! (wave 5, G11; the owner's note after stage 8: "The dropship that lands at
//! the end of the mission on buz1scn1 is visible the whole time up high, lets
//! have it be invisible until it starts moving").
//!
//! ```text
//! MERCS_PRJ=".../MW2.PRJ" cargo test -p mercs-app --release --features instruments --test integration path_task_holds:: -- --ignored --nocapture
//! ```
//!
//! Every task starts when the world loads (`bwd-path-tasks.md`, *Who ticks
//! it*): its first tick puts the object at point 0, so a path that opens
//! with segments of no length holds it there, drawn, until the first segment
//! that goes somewhere. Per task in every mission scene: the path, its mode,
//! where point 0 stands in the runtime frame, the support under it and its
//! height over it, and the ticks it holds before it first moves (`moves at`),
//! of the whole path's.

use crate::common::archive;
use mercs_app::world;
use mercs_assets::mission_runtime as assembly;
use mercs_sim::path_motion::{PathMode, PathPoint};

/// The ticks a path holds its object at point 0 before its first segment of
/// any length begins, and whether it ever moves.
pub(crate) fn hold_of(points: &[PathPoint]) -> (i32, bool) {
    let mut held = 0;
    for pair in points.windows(2) {
        if pair[0].position != pair[1].position {
            return (held, true);
        }
        held += pair[0].duration;
    }
    (held, false)
}

#[cfg(feature = "instruments")]
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn every_path_task_s_hold_before_it_moves() {
    let bytes = archive();
    let resources = assembly::bwd_resources(&bytes);
    let scenes = assembly::mission_scenes(&resources);
    let mut tasks = 0usize;
    let mut held = Vec::new();
    let mut buz1 = Vec::new();
    for scene in &scenes {
        let closure = assembly::closure_of(&resources, scene);
        let built = world::assemble(&bytes, &closure);
        if built.path_tasks.is_empty() {
            continue;
        }
        let resolved = mercs_assets::scene::resolve_closure(&closure);
        for task in &built.path_tasks {
            tasks += 1;
            let path = resolved
                .iter()
                .filter(|r| r.name.eq_ignore_ascii_case(&task.resource))
                .flat_map(|r| &r.path_tasks)
                .find(|t| t.task.object_key == i32::from(task.key))
                .map_or("?".to_owned(), |t| t.path.name.clone());
            let Some(first) = task.points.first() else {
                continue;
            };
            let [x, y, z] = first.position.map(f64::from);
            let at = task.space.apply([x, y, -z]);
            let ground = f64::from(built.support.height_below(
                at[0] as f32,
                at[2] as f32,
                at[1] as f32,
            ));
            let (hold, moves) = hold_of(&task.points);
            let total: i32 = task.points.iter().map(|p| p.duration).sum();
            let mode = match task.mode {
                PathMode::OneShot => "oneshot",
                PathMode::Repeat => "repeat",
                PathMode::Loop => "loop",
            };
            let line = format!(
                "{scene} {}#{} path {path} {mode}{}: point 0 at ({:.0}, {:.0}, {:.0}), ground {ground:.0}, \
                 {:.1} m over it; holds {hold} ticks ({:.1} s) of {total}{}",
                task.resource,
                task.key,
                if task.rotate { " rotate" } else { "" },
                at[0],
                at[1],
                at[2],
                (at[1] - ground) / 100.0,
                f64::from(hold) / 181.0,
                if moves { "" } else { ", never moves" },
            );
            println!("path hold: {line}");
            if moves && hold > 0 {
                held.push(line.clone());
            }
            if scene == "buz1scn1" {
                buz1.push((
                    task.resource.clone(),
                    task.key,
                    path,
                    hold,
                    moves,
                    at,
                    ground,
                ));
            }
        }
    }
    println!(
        "path hold: {tasks} tasks; {} hold before they move:",
        held.len()
    );
    for line in &held {
        println!("path hold:   {line}");
    }
    assert!(!buz1.is_empty(), "buz1scn1 has path tasks");
}
