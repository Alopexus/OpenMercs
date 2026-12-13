//! **Census of the archive's path tasks**: every type 5 `TSK\0`, the object it
//! names, the path it runs and the mission scenes that load it.
//!
//! **Ignored by default.** It needs the original `MW2.PRJ`:
//!
//! ```text
//! MERCS_PRJ=".../MW2.PRJ" cargo test -p mercs-assets --release --test integration corpus_path_tasks:: -- --ignored --nocapture
//! ```
//!
//! See `docs/formats/bwd-path-tasks.md`. What is asserted is what the
//! document states as counts; the rest is printed, one row a task, so a
//! reader choosing a scene to fly can see the kind of object, how far it goes
//! and how long it takes.

use mercs_assets::mission_runtime as assembly;
use mercs_formats::{anim, bwd, bwd_graph, bwd_scene, path_task};
use std::collections::{BTreeMap, BTreeSet};

fn archive() -> Vec<u8> {
    let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ is not set; point it at an archive");
    match std::fs::read(&path) {
        Ok(bytes) => bytes,
        Err(error) => panic!("MERCS_PRJ is set to {path:?} but could not be read: {error}"),
    }
}

/// One `TSK\0` of type 5, as its resource authors it.
struct Row {
    resource: String,
    task_parameter: u32,
    text: String,
    task: Option<path_task::PathTask>,
    path: Option<path_task::PathTable>,
    /// The placement the object key names in the task's own resource.
    placement: Option<bwd_scene::PlacementRecord>,
    /// A `GT\0\0` record standing on that placement.
    statics: Vec<bwd::StaticObjectRecord>,
}

fn payload<'a>(content: &'a [u8], chunk: &bwd::BwdChunk) -> Option<&'a [u8]> {
    let start = usize::try_from(chunk.offset).ok()?.checked_add(8)?;
    let end = start.checked_add(usize::try_from(chunk.size).ok()?.checked_sub(8)?)?;
    content.get(start..end)
}

#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn every_path_task_names_a_loaded_path_and_an_authored_placement() {
    let bytes = archive();
    let resources = assembly::bwd_resources(&bytes);

    // Which mission scenes load each resource.
    let mut scenes_of: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for scene in assembly::mission_scenes(&resources) {
        for (name, _) in assembly::closure_of(&resources, &scene) {
            scenes_of
                .entry(bwd_graph::fold_name(&name))
                .or_default()
                .insert(scene.clone());
        }
    }

    // The paths every resource authors, in chunk order, for the name lookup.
    let mut paths_by_name: BTreeMap<String, Vec<(String, path_task::PathTable)>> = BTreeMap::new();
    let mut ptbl_chunks = 0usize;
    let mut rows = Vec::new();
    for (name, content) in &resources {
        let Ok(file) = bwd::parse(content) else {
            continue;
        };
        for chunk in &file.chunks {
            if chunk.tag == "PTBL" {
                ptbl_chunks += 1;
                if let Some(path) = payload(content, chunk).and_then(path_task::parse_path_table) {
                    paths_by_name
                        .entry(path.name.to_ascii_lowercase())
                        .or_default()
                        .push((name.clone(), path));
                }
            }
        }
        let placements = bwd::parse(content)
            .ok()
            .and_then(|file| bwd_scene::scene_chunks(content, &file).ok())
            .map(|chunks| bwd_scene::resolve(&chunks, bwd_scene::PLACEMENT_ROTATION_ORDER))
            .map(|resolution| resolution.placements)
            .unwrap_or_default();
        let statics = bwd::static_object_records(content, &file).unwrap_or_default();
        for chunk in &file.chunks {
            if chunk.tag != "TSK\0" {
                continue;
            }
            let Some(task) = payload(content, chunk).and_then(|p| anim::parse_task(p).ok()) else {
                continue;
            };
            if task.task_type != path_task::PATH_TASK_TYPE {
                continue;
            }
            let parsed = path_task::parse_path_task(&task.text);
            let placement = parsed.as_ref().and_then(|t| {
                placements
                    .iter()
                    .find(|p| i32::from(p.record.authored_instance_key) == t.object_key)
                    .map(|p| p.record)
            });
            let on_it = parsed
                .as_ref()
                .map(|t| {
                    statics
                        .iter()
                        .filter(|s| {
                            i32::from(s.placement_key) == t.object_key
                                || i32::from(s.secondary_placement_key) == t.object_key
                        })
                        .cloned()
                        .collect()
                })
                .unwrap_or_default();
            rows.push(Row {
                resource: name.clone(),
                task_parameter: task.task_parameter,
                text: task.text.clone(),
                task: parsed,
                path: None,
                placement,
                statics: on_it,
            });
        }
    }
    for row in &mut rows {
        let Some(task) = &row.task else { continue };
        // Prefer a path the task's own resource authors; the table is global,
        // so report where else the name is found too.
        let candidates = paths_by_name
            .get(&task.path.to_ascii_lowercase())
            .cloned()
            .unwrap_or_default();
        row.path = candidates
            .iter()
            .find(|(resource, _)| *resource == row.resource)
            .or_else(|| candidates.first())
            .map(|(_, path)| path.clone());
    }

    println!("PTBL chunks: {ptbl_chunks}");
    println!("type 5 tasks: {}", rows.len());
    let mut stationary = 0;
    let mut moving = 0;
    let mut by_mode: BTreeMap<String, usize> = BTreeMap::new();
    let mut by_parameter: BTreeMap<u32, usize> = BTreeMap::new();
    for row in &rows {
        let scenes = scenes_of
            .get(&bwd_graph::fold_name(&row.resource))
            .map(|set| set.iter().cloned().collect::<Vec<_>>().join(" "))
            .unwrap_or_default();
        *by_parameter.entry(row.task_parameter).or_default() += 1;
        let (Some(task), Some(path)) = (&row.task, &row.path) else {
            println!(
                "{:<10} {:<34} NO PATH/TASK  scenes [{scenes}]",
                row.resource, row.text
            );
            continue;
        };
        *by_mode.entry(format!("{:?}", task.mode)).or_default() += 1;
        if path.is_stationary() {
            stationary += 1;
        } else {
            moving += 1;
        }
        let total: i64 = path.points.iter().map(|p| i64::from(p.duration)).sum();
        let length: f32 = path
            .points
            .windows(2)
            .map(|pair| {
                let d = [0, 1, 2].map(|i| pair[1].position[i] - pair[0].position[i]);
                (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt()
            })
            .sum();
        let object = match (&row.placement, row.statics.first()) {
            (None, _) => "NO PLACEMENT".to_owned(),
            (Some(p), Some(s)) => format!(
                "kind {} attach {} geo {} static {:?} hp {} key {}/{}",
                p.authored_node_kind,
                p.authored_attachment,
                p.geometry_id,
                s.name,
                s.hit_points,
                s.placement_key,
                s.secondary_placement_key
            ),
            (Some(p), None) => format!(
                "kind {} attach {} geo {} scenery",
                p.authored_node_kind, p.authored_attachment, p.geometry_id
            ),
        };
        println!(
            "{:<10} {:<30} param {:>4} pts {:>2} {} dur {:>7} len {:>9.0} | {object} | [{scenes}]",
            row.resource,
            row.text,
            row.task_parameter,
            path.points.len(),
            if path.is_stationary() {
                "STILL"
            } else {
                "MOVES"
            },
            total,
            length,
        );
    }
    println!("stationary {stationary}, moving {moving}");
    println!("modes {by_mode:?}");
    println!("task parameters {by_parameter:?}");

    assert!(
        rows.iter()
            .all(|row| row.task.is_some() && row.path.is_some())
    );
    assert!(rows.iter().all(|row| row.placement.is_some()));
    // Every task's path is authored in the task's own resource, ahead of it.
    let foreign: Vec<&str> = rows
        .iter()
        .filter(|row| {
            let wanted = row.task.as_ref().map(|t| t.path.to_ascii_lowercase());
            !paths_by_name
                .get(wanted.as_deref().unwrap_or_default())
                .is_some_and(|found| found.iter().any(|(resource, _)| *resource == row.resource))
        })
        .map(|row| row.text.as_str())
        .collect();
    assert!(foreign.is_empty(), "paths authored elsewhere: {foreign:?}");
    assert_eq!(rows.len(), 87);
    assert_eq!((stationary, moving), (4, 83));
}
