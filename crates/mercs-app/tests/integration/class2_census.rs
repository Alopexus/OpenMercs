//! **Census of the class 2 faces a mission draws** (wave 5, V12): every
//! world placement and every placed actor's chassis (its own model and its
//! wreck) carrying a class 2 face over the 108 mission scenes, with the
//! words, the channels and what each mission's registry binds to them.
//!
//! **Ignored by default.** It needs the original `MW2.PRJ`:
//!
//! ```text
//! MERCS_PRJ=".../MW2.PRJ" cargo test -p mercs-app --release --test integration class2_census:: -- --ignored --nocapture
//! ```
//!
//! What `docs/formats/poly-surface-word.md` states as counts is asserted: the
//! rotor craft and the world's class 2 placements by scene, every rotor
//! channel bound to a nine-frame set where a rotor is placed, and the four
//! words the archive carries.

use std::collections::{BTreeMap, BTreeSet};

use mercs_app::world;
use mercs_assets::chassis_model;
use mercs_assets::mission_runtime as assembly;
use mercs_formats::poly::{SurfaceClass, SurfaceWord};

/// What the mission's registry binds to `channel`: the frame names, the
/// period and the mode, or "unbound".
fn binding(built: &world::MissionWorld, channel: u16) -> String {
    let Some(state) = built.registry.id(channel) else {
        return "unbound".to_owned();
    };
    let Some(set) = state
        .frame_set
        .and_then(|set| built.registry.frame_set(set))
    else {
        return format!("no frame set (state {})", state.state);
    };
    let names: Vec<&str> = set.frames.iter().map(|frame| frame.name.as_str()).collect();
    format!(
        "{} frames {}..{} period {} mode {} state {}",
        names.len(),
        names.first().copied().unwrap_or("-"),
        names.last().copied().unwrap_or("-"),
        state.period,
        state.mode,
        state.state
    )
}

#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn every_class_2_face_a_mission_draws() {
    let bytes = crate::common::archive();
    let resources = assembly::bwd_resources(&bytes);
    let scenes = assembly::mission_scenes(&resources);
    assert_eq!(scenes.len(), 108, "every mission scene");
    // scene -> (world placements "RES#key POLY words", rotor craft)
    let mut world_rows: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut craft_rows: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let mut words_seen: BTreeMap<u16, usize> = BTreeMap::new();
    let mut models: BTreeMap<(String, u8), Vec<u16>> = BTreeMap::new();
    for scene in &scenes {
        let closure = assembly::closure_of(&resources, scene);
        let built = world::assemble(&bytes, &closure);
        // The world's: grouped by placement.
        let mut by_placement: BTreeMap<(String, i16), Vec<u16>> = BTreeMap::new();
        for face in &built.class2.world {
            *words_seen.entry(face.word).or_default() += 1;
            let owner = built
                .placement_faces
                .iter()
                .find(|(_, range)| range.contains(&face.index))
                .map_or_else(|| ("?".to_owned(), -1), |(pair, _)| pair.clone());
            by_placement.entry(owner).or_default().push(face.word);
        }
        for face in &built.class2.backdrop {
            *words_seen.entry(face.word).or_default() += 1;
            by_placement
                .entry(("(backdrop)".to_owned(), -1))
                .or_default()
                .push(face.word);
        }
        let moving: BTreeSet<(String, i16)> = built
            .path_tasks
            .iter()
            .flat_map(|task| {
                task.subtree
                    .iter()
                    .map(|key| (task.resource.clone(), *key))
                    .collect::<Vec<_>>()
            })
            .collect();
        for ((resource, key), words) in &by_placement {
            let mut counted: BTreeMap<u16, usize> = BTreeMap::new();
            for word in words {
                *counted.entry(*word).or_default() += 1;
            }
            let channels: Vec<String> = counted
                .keys()
                .map(|word| {
                    let channel = SurfaceWord::new(*word).biased_channel();
                    format!("{channel:#05x}: {}", binding(&built, channel))
                })
                .collect();
            let row = format!(
                "{resource}#{key} {} faces {:?}{}; {}",
                words.len(),
                counted
                    .iter()
                    .map(|(w, n)| format!("{w:#06x} x{n}"))
                    .collect::<Vec<_>>(),
                if moving.contains(&(resource.clone(), *key)) {
                    ", on a path task"
                } else {
                    ", placed"
                },
                channels.join("; ")
            );
            println!("class 2: {scene}: world {row}");
            world_rows.entry(scene.clone()).or_default().push(row);
        }
        // The path tasks that carry one, and the shape of their paths.
        for task in &built.path_tasks {
            if !task
                .subtree
                .iter()
                .any(|key| by_placement.contains_key(&(task.resource.clone(), *key)))
            {
                continue;
            }
            let points: Vec<String> = task
                .points
                .iter()
                .map(|point| {
                    format!(
                        "({:.0}, {:.0}, {:.0}) {}t",
                        point.position[0], point.position[1], point.position[2], point.duration
                    )
                })
                .collect();
            println!(
                "class 2: {scene}: path task {}#{} {:?}, {} points: {}",
                task.resource,
                task.key,
                task.mode,
                task.points.len(),
                points.join(", ")
            );
        }
        // The actors': every placed chassis and its wreck.
        let groups = mercs_assets::groups::assemble(&closure, |_| None);
        let catalog = |class: u32| mercs_sim::weapon_catalog::class(class);
        let Some((_, report)) = assembly::assemble(
            &bytes,
            &closure,
            &groups,
            &catalog,
            crate::common::stand_ins(),
        ) else {
            continue;
        };
        let chassis: BTreeSet<&String> = report.actor_chassis.iter().collect();
        for name in chassis {
            for level in [1u8, 2] {
                let words = models
                    .entry((name.to_ascii_lowercase(), level))
                    .or_insert_with(|| {
                        let model = chassis_model::geometry(&bytes, name, level);
                        model
                            .faces
                            .iter()
                            .filter(|face| face.class == SurfaceClass::Class2)
                            .map(|face| face.surface_word)
                            .collect()
                    })
                    .clone();
                if words.is_empty() {
                    continue;
                }
                let channels: BTreeSet<u16> = words
                    .iter()
                    .map(|w| SurfaceWord::new(*w).biased_channel())
                    .collect();
                let bound: Vec<String> = channels
                    .iter()
                    .map(|channel| format!("{channel:#05x}: {}", binding(&built, *channel)))
                    .collect();
                let row = format!(
                    "{name} level {level}: {} class 2 faces; {}",
                    words.len(),
                    bound.join("; ")
                );
                println!("class 2: {scene}: actor {row}");
                craft_rows.entry(scene.clone()).or_default().insert(row);
            }
        }
    }
    println!("class 2: world faces drawn by word over every scene {words_seen:x?}");
    println!(
        "class 2: {} scenes draw a world class 2 face, {} place a craft carrying one",
        world_rows.len(),
        craft_rows.len()
    );
    for ((name, level), words) in &models {
        if !words.is_empty() {
            println!(
                "class 2: chassis {name} level {level}: {} faces",
                words.len()
            );
        }
    }
    // What the census found (V12), both archives alike: two words drawn in
    // the world, bet4's and wol1's tandem craft on their path tasks and the
    // three lattice towers of mcc1 and mcc2; AIRCRFTA the only rotor craft
    // placed, its rotor channel bound to the nine blur frames everywhere.
    assert_eq!(
        words_seen,
        BTreeMap::from([(0x2447, 8), (0x24C6, 315)]),
        "the world's class 2 faces by word"
    );
    assert_eq!(
        world_rows.keys().cloned().collect::<Vec<_>>(),
        ["bet4scn1", "mcc1scn1", "mcc2scn1", "wol1scn1"]
    );
    for scene in ["bet4scn1", "wol1scn1"] {
        let rows = &world_rows[scene];
        assert_eq!(rows.len(), 1, "{scene}");
        assert!(
            rows[0].contains("on a path task") && rows[0].contains("0x147: 9 frames a9hele01"),
            "{scene}: {}",
            rows[0]
        );
    }
    assert_eq!(
        craft_rows.keys().cloned().collect::<Vec<_>>(),
        [
            "bet1scn1", "bet2scn1", "bet5scn1", "iva2scn1", "iva4scn1", "sur1scn1"
        ]
    );
    for rows in craft_rows.values() {
        assert!(
            rows.iter()
                .all(|row| row.starts_with("aircrfta") && row.contains("0x147: 9 frames a9hele01")),
            "{rows:?}"
        );
    }
}
