//! **Census of the missions' sound tasks** (S8): every type 4 `TSK\0` each of
//! the 108 mission scenes reaches, in its world or on an actor's chassis,
//! bound as the client's runner binds it.
//!
//! **Ignored by default.** It needs the original `MW2.PRJ`:
//!
//! ```text
//! MERCS_PRJ=".../MW2.PRJ" cargo test -p mercs-app --release --test integration sound_task_census:: -- --ignored --nocapture
//! ```
//!
//! One row per task, so the table in `docs/behavior/sound-tasks.md` can be
//! read off it; what that document states as counts is asserted.

use std::collections::{BTreeMap, BTreeSet};

use crate::common::{archive, stand_ins};
use mercs_app::sound_tasks::{self, SoundClass};
use mercs_app::world;
use mercs_assets::mission_runtime as assembly;

#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn every_missions_sound_tasks_bind_to_a_node_and_a_sound() {
    let bytes = archive();
    let resources = assembly::bwd_resources(&bytes);
    let scenes = assembly::mission_scenes(&resources);
    assert_eq!(scenes.len(), 108, "every mission scene");

    // The archive's type 4 tasks, everywhere, for the totals.
    let mut archive_tasks = 0usize;
    let mut chassis_tasks: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for (name, content) in &resources {
        let tasks = sound_tasks::sound_tasks_of(content);
        archive_tasks += tasks.len();
        if !tasks.is_empty() {
            chassis_tasks.insert(
                name.to_ascii_uppercase(),
                tasks.iter().map(|(_, t)| t.sound.clone()).collect(),
            );
        }
    }
    println!("sound tasks: {archive_tasks} type 4 tasks in the archive");

    let mut scenes_with = 0usize;
    let mut world_rows = 0usize;
    let mut unplaced = 0usize;
    let mut by_sound: BTreeMap<String, usize> = BTreeMap::new();
    let mut silent: BTreeSet<String> = BTreeSet::new();
    let mut actor_scenes: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for scene in &scenes {
        let closure = assembly::closure_of(&resources, scene);
        let scene_world = world::assemble(&bytes, &closure);
        let bound = sound_tasks::bind(&bytes, &closure, &scene_world);
        // The actors whose chassis carries a sound task, as the mission
        // places them.
        let groups = mercs_assets::groups::assemble(&closure, |_| None);
        let catalog = |class: u32| mercs_sim::weapon_catalog::class(class);
        let assembled = assembly::assemble(&bytes, &closure, &groups, &catalog, stand_ins());
        let mut carriers: BTreeMap<String, usize> = BTreeMap::new();
        if let Some((runtime, report)) = &assembled {
            for actor in &runtime.ai {
                let Some(chassis) = report.actor_chassis.get(actor.actor_index) else {
                    continue;
                };
                let chassis = chassis.to_ascii_uppercase();
                if chassis_tasks.contains_key(&chassis) {
                    *carriers.entry(chassis.clone()).or_default() += 1;
                    actor_scenes
                        .entry(chassis)
                        .or_default()
                        .insert(scene.clone());
                }
            }
        }
        if bound.emitters.is_empty() && carriers.is_empty() {
            println!("sound tasks: {scene}: none");
            continue;
        }
        if let Some((runtime, _)) = &assembled {
            let p = runtime.pilots[0].mech.position;
            println!(
                "sound tasks:   the player starts at ({:.0}, {:.0}, {:.0})",
                p.x, p.y, p.z
            );
        }
        scenes_with += 1;
        let names: Vec<String> = bound
            .emitters
            .iter()
            .map(|e| e.task.sound.clone())
            .chain(carriers.iter().flat_map(|(c, n)| {
                chassis_tasks[c]
                    .iter()
                    .map(move |s| format!("{s} x{n} on {c}"))
            }))
            .collect();
        println!("sound tasks: {scene}: {}", names.join(", "));
        for anchor in &bound.anchors {
            // `mercs_audio::emitter::ScrollTile::classic`'s arm for an anchor
            // with children, which every shipped one has.
            #[allow(clippy::cast_possible_truncation)]
            let size = (anchor.extent[0] as i32).max(anchor.extent[1] as i32);
            let tile = (size / 0x4000 + 1) * 0x4000;
            println!(
                "sound tasks:   anchor {}#{} at ({:.0}, {:.0}, {:.0}) extent {:?} children {} tile {}",
                anchor.resource,
                anchor.key,
                anchor.placed[0],
                anchor.placed[1],
                anchor.placed[2],
                anchor.extent,
                anchor.has_children,
                tile
            );
        }
        for e in &bound.emitters {
            world_rows += 1;
            *by_sound.entry(e.task.sound.clone()).or_default() += 1;
            if e.placed.is_none() {
                unplaced += 1;
            }
            if !matches!(e.sound, Some((_, SoundClass::Riff))) {
                silent.insert(format!("{} ({:?})", e.task.sound, e.sound));
            }
            println!(
                "sound tasks:   {}#{} @{:#x}: {} -> {:?}, range {} m, switch {}, at {:?}, path task {:?}, orbit {:?}, anchor {:?}",
                e.resource,
                e.node_key,
                e.chunk_offset,
                e.task.sound,
                e.sound,
                e.task.range,
                e.task.switch,
                e.placed.map(|p| [p[0].round(), p[1].round(), p[2].round()]),
                e.path_task,
                e.orbit.as_ref().map(|o| (o.radius, o.period, o.switch)),
                e.anchor
            );
        }
    }
    println!(
        "sound tasks: {scenes_with} of {} scenes carry them; {world_rows} placed in worlds ({unplaced} on no node); by sound {by_sound:?}; not playable {silent:?}",
        scenes.len()
    );
    for (chassis, scenes) in &actor_scenes {
        println!(
            "sound tasks: actors of {chassis} ({:?}) in {} scenes: {:?}",
            chassis_tasks[chassis],
            scenes.len(),
            scenes
        );
    }
    assert_eq!(archive_tasks, 62, "the archive's type 4 tasks");
    assert_eq!(unplaced, 0, "every task names a node its resource places");
}
