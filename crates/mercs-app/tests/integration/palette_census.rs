//! **Census of the class 0 and class 1 faces a mission's world draws**
//! (wave 5, E6): every one over the 108 mission scenes, by scene and
//! placement, with its model, its word, the palette entry it names (a class
//! 1 face's in the full light), that entry's colour in the scene's palette
//! (the day clock's base, `restored_images::SCENERY_PALETTE_SLOT`), and the
//! invented class colour `mercs_app::world` drew it in until E6.
//!
//! **Ignored by default.** It needs the original `MW2.PRJ`:
//!
//! ```text
//! MERCS_PRJ=".../MW2.PRJ" cargo test -p mercs-app --release --test integration palette_census:: -- --ignored --nocapture
//! ```
//!
//! Each row is printed as `palette census:` and tab-separated fields; the
//! counts the docs give are asserted: sol1's six beams and four beacons,
//! sol4's five and three, and that only those two scenes place either model.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use mercs_app::world;
use mercs_assets::mission_runtime as assembly;
use mercs_formats::{poly, prj_directory};
use mercs_render::palette_shade;

/// `albedo_for`'s stand-in for class 0 and class 1, as it was.
const STANDIN: [[u8; 3]; 2] = [[122, 126, 118], [138, 116, 88]];

#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn every_class_0_and_1_face_a_mission_draws() {
    let bytes = crate::common::archive();
    let resources = assembly::bwd_resources(&bytes);
    let scenes = assembly::mission_scenes(&resources);
    assert_eq!(scenes.len(), 108, "every mission scene");
    let polys = prj_directory::parse_group(&bytes, "POLY").expect("POLY group");
    let names: HashMap<u16, String> = polys
        .symbols
        .iter()
        .map(|s| (s.resource_id, s.name.to_ascii_uppercase()))
        .collect();
    let by_id: HashMap<u16, &prj_directory::PrjResourceEntry> =
        polys.resources.iter().map(|e| (e.id, e)).collect();
    // A model's blocks' flags: whether any carries the descriptor bit 0x400.
    let mut flagged: HashMap<u16, bool> = HashMap::new();
    let mut beams: BTreeMap<String, usize> = BTreeMap::new();
    let mut beacons: BTreeMap<String, usize> = BTreeMap::new();
    let mut totals = [0usize; 2];
    let mut imaged = 0usize;
    let mut changed_scenes: BTreeSet<String> = BTreeSet::new();
    let mut with_0x400 = 0usize;
    println!(
        "palette census:\tscene\tplacement\tmodel\tword\tclass\tfaces\tentry\tcolour\tstand-in\tmoving\ttask\tbit 0x400"
    );
    for scene in &scenes {
        let closure = assembly::closure_of(&resources, scene);
        let built = world::assemble(&bytes, &closure);
        let table = mercs_app::palette_flash::slots_for(&bytes, &closure).and_then(|slots| {
            slots
                .palette(mercs_app::restored_images::SCENERY_PALETTE_SLOT)
                .map(mercs_formats::palette::Palette::widened_table)
        });
        // The placements' models.
        let mut models: HashMap<(String, i16), (String, u16)> = HashMap::new();
        for resource in &mercs_assets::scene::resolve_closure(&closure) {
            let Some(resolved) = resource.resolution.as_ref() else {
                continue;
            };
            for placement in &resolved.placements {
                let Ok(id) = u16::try_from(placement.record.geometry_id) else {
                    continue;
                };
                if let Some(name) = names.get(&id) {
                    models.insert(
                        (
                            resource.name.to_ascii_uppercase(),
                            placement.record.authored_instance_key,
                        ),
                        (name.clone(), id),
                    );
                }
            }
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
        // Grouped by placement and word.
        let mut rows: BTreeMap<((String, i16), u16), (usize, bool)> = BTreeMap::new();
        for found in &built.palette_faces.world {
            let face = &built.faces[found.index];
            if face.image.is_some() {
                imaged += 1;
                continue;
            }
            let owner = built
                .placement_faces
                .iter()
                .find(|(_, range)| range.contains(&found.index))
                .map_or_else(|| ("?".to_owned(), -1), |(pair, _)| pair.clone());
            let row = rows.entry((owner, found.word)).or_insert((0, false));
            row.0 += 1;
            row.1 |= built.face_tasks.covers(found.index);
        }
        for ((owner, word), (count, task)) in &rows {
            let class = usize::from(word >> 12);
            totals[class] += count;
            let (model, id) = models
                .get(owner)
                .cloned()
                .unwrap_or_else(|| ("?".to_owned(), 0));
            let bit = *flagged.entry(id).or_insert_with(|| {
                by_id
                    .get(&id)
                    .and_then(|entry| prj_directory::resource_content(&bytes, entry).ok())
                    .and_then(|content| poly::parse(content).ok())
                    .is_some_and(|parsed| parsed.blocks.iter().any(|b| b.flags & 0x400 != 0))
            });
            if bit && class == 1 {
                with_0x400 += count;
            }
            let entry = palette_shade::entry_in_full_light(*word).expect("class 0 or 1");
            let colour = table.map(|t| t[usize::from(entry)]);
            if colour.is_some_and(|c| c != STANDIN[class]) {
                changed_scenes.insert(scene.clone());
            }
            if model == "S_1LASER" {
                *beams.entry(scene.clone()).or_default() += 1;
            }
            if model == "S_1LIGHT" {
                *beacons.entry(scene.clone()).or_default() += 1;
            }
            println!(
                "palette census:\t{scene}\t{}#{}\t{model}\t{word:#06x}\t{class}\t{count}\t{entry}\t{}\t{:?}\t{}\t{}\t{}",
                owner.0,
                owner.1,
                colour.map_or_else(|| "no palette".to_owned(), |c| format!("{c:?}")),
                STANDIN[class],
                moving.contains(owner),
                task,
                bit
            );
        }
        for found in &built.palette_faces.backdrop {
            println!(
                "palette census:\t{scene}\t(backdrop)\t-\t{:#06x}\t{}\t1\t{}\t-\t-\tfalse\tfalse\tfalse",
                found.word,
                found.word >> 12,
                palette_shade::entry_in_full_light(found.word).unwrap_or(0)
            );
        }
    }
    println!(
        "palette census: totals: class 0 {}, class 1 {} world faces drawn flat; {imaged} bound an image; {} class 1 faces on a model with bit 0x400; {} scenes change colour: {:?}",
        totals[0],
        totals[1],
        with_0x400,
        changed_scenes.len(),
        changed_scenes
    );
    println!("palette census: beams {beams:?}, beacons {beacons:?}");
    // sol1's six beams and four beacons, sol4's five and three (the stage 9
    // read), one placement a row; no other scene places either model.
    assert_eq!(
        beams,
        BTreeMap::from([("sol1scn1".to_owned(), 6), ("sol4scn1".to_owned(), 5)])
    );
    assert_eq!(
        beacons,
        BTreeMap::from([("sol1scn1".to_owned(), 4), ("sol4scn1".to_owned(), 3)])
    );
}
