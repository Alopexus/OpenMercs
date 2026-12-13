//! **What the 8-bit build's libraries bind and Titanium's leave out**
//! (`mercs_app::restored_images`, wave 5 E5), held at the world's assembly.
//!
//! ```text
//! MERCS_PRJ=".../MW2.PRJ" cargo test -p mercs-app --release --test integration restored_images:: -- --ignored
//! MERCS_PRJ_8BIT=".../Install/8bit/MW2.PRJ" (the table's regeneration)
//! MERCS_CENSUS_OUT=<absolute path> (the census, as Markdown)
//! ```
use std::collections::BTreeMap;
use std::fmt::Write as _;

use crate::common::archive;
use mercs_app::restored_images::{self, Category};
use mercs_app::world::{self, MissionWorld};
use mercs_app::world_repairs::AssembleOptions;
use mercs_assets::mission_runtime as assembly;

/// Classic's world: the cards and the scenery.
const CLASSIC: AssembleOptions = AssembleOptions {
    effect_cards: true,
    ..AssembleOptions::AUTHORED
};

fn classic() -> AssembleOptions {
    AssembleOptions {
        effect_cards: true,
        ..AssembleOptions::default()
    }
}

fn scene(bytes: &[u8], name: &str, options: AssembleOptions) -> MissionWorld {
    let resources = assembly::bwd_resources(bytes);
    let closure = assembly::closure_of(&resources, name);
    world::assemble_with(bytes, &closure, options)
}

/// The faces of `resource#key`, in the world's list.
fn faces_of<'w>(
    world: &'w MissionWorld,
    resource: &str,
    key: i16,
) -> &'w [mercs_render::raster::Face] {
    let range = world
        .placement_faces
        .get(&(resource.to_owned(), key))
        .unwrap_or_else(|| panic!("{resource}#{key} draws faces"))
        .clone();
    &world.faces[range]
}

/// What the simulation is built from, as a comparable string.
fn simulated(world: &MissionWorld) -> String {
    let mut bodies: Vec<_> = world
        .bodies
        .iter()
        .map(|(key, body)| format!("{key:?}{body:?}"))
        .collect();
    bodies.sort();
    format!(
        "{:?}|{:?}|{:?}|{:?}|{bodies:?}",
        world.support, world.scenery, world.scenery_polygons, world.scenery_keys
    )
}

/// **The committed table is the 8-bit archive's**: regenerated from it, it
/// is the same table, entry for entry.
#[test]
#[ignore = "needs the 8-bit build's MW2.PRJ; set MERCS_PRJ_8BIT"]
fn the_committed_table_is_the_8_bit_archive_s() {
    let path = std::env::var("MERCS_PRJ_8BIT").expect("MERCS_PRJ_8BIT");
    let bytes = std::fs::read(&path).expect("the 8-bit archive");
    let generated = restored_images::generate::generate(&bytes);
    let committed = restored_images::generate::Generated::committed();
    assert_eq!(generated, committed);
    // Every library but one binds the card block; that one is SPA2MAP1.
    let cards = generated
        .libraries
        .iter()
        .filter(|(_, profile)| {
            generated.profiles[*profile]
                .iter()
                .any(|(id, ..)| restored_images::EFFECT_CARD_IDS.contains(id))
        })
        .count();
    assert_eq!(cards, 69, "67 map libraries, MW2_MAP1 and MW2_MAP3");
}

/// **`sig2scn1`'s two tower cards draw the smoke as the 8-bit build binds
/// it**: `0x1AD` and `0x1AE` on the 19 frames of `A9SMO3`, at 20 and 21
/// ticks, from `SIG2MAP1`; each card's texels span the 64×64 frame; and
/// nothing the simulation reads moves.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn sig2s_tower_cards_draw_the_smoke_column() {
    let bytes = archive();
    let titanium = scene(&bytes, "sig2scn1", AssembleOptions::AUTHORED);
    let world = scene(&bytes, "sig2scn1", CLASSIC);
    assert!(
        world.omitted_images.is_empty(),
        "{:?}",
        world.omitted_images
    );
    let restored: Vec<(u16, usize, u16, &str)> = world
        .restored
        .ids
        .iter()
        .map(|id| {
            (
                id.registry_id,
                id.frames.len(),
                id.period,
                id.library.as_str(),
            )
        })
        .collect();
    assert_eq!(
        restored,
        vec![(0x1AD, 19, 20, "SIG2MAP1"), (0x1AE, 19, 21, "SIG2MAP1")]
    );
    for id in &world.restored.ids {
        assert_eq!(id.size_8bit, [83, 103]);
        assert_eq!(id.size_16bit, [64, 64]);
        assert_eq!(id.category, Category::EffectCard);
        let state = world.registry.id(id.registry_id).expect("in the registry");
        assert_eq!((state.state, state.mode, state.period), (1, 1, id.period));
    }
    assert_eq!(world.restored.rescaled_faces, 2);
    for (key, channel) in [(9, 0x1AD), (10, 0x1AE)] {
        let [face] = faces_of(&world, "SIG2ARE2", key) else {
            panic!("one face");
        };
        assert_eq!(face.channel, channel);
        let image = face.image.expect("an image");
        assert_eq!(image, world.restored.get(channel).unwrap().frames[0]);
        assert!(world.images[image].carries_alpha(), "mode 3: blended");
        let max = face.texels[..face.corners]
            .iter()
            .fold([0.0f32; 2], |m, t| [m[0].max(t[0]), m[1].max(t[1])]);
        assert_eq!(max, [63.0, 63.0], "card {key}");
    }
    // Two faces more, and their images after every one there was.
    assert_eq!(world.faces.len(), titanium.faces.len() + 2);
    assert_eq!(world.images[..titanium.images.len()], titanium.images[..]);
    assert_eq!(world.images.len(), titanium.images.len() + 19);
    assert_eq!(simulated(&world), simulated(&titanium));
    // The Enhanced default leaves them out, as Titanium does.
    let enhanced = scene(&bytes, "sig2scn1", AssembleOptions::default());
    assert!(enhanced.restored.ids.is_empty());
    assert_eq!(enhanced.omitted_images.len(), 2);
    assert_eq!(enhanced.images.len(), titanium.images.len());
}

/// **`lut2scn1`'s crash smoke rides its path**: the card the `smoke` task
/// moves now draws, restored.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn lut2s_crash_smoke_is_drawn_on_its_path() {
    let bytes = archive();
    let world = scene(&bytes, "lut2scn1", classic());
    let task = world
        .path_tasks
        .iter()
        .find(|task| task.resource == "LUT2ARE2" && task.key == 13)
        .expect("the smoke task");
    assert!(task.points.len() >= 2);
    println!(
        "lut2are2 #13 smoke: {:?} {:?} {:?}",
        task.mode, task.load, task.points
    );
    let [face] = faces_of(&world, "LUT2ARE2", 13) else {
        panic!("one face");
    };
    assert_eq!(face.channel, 0x1AD);
    assert!(face.image.is_some());
    assert!(world.restored.animates(0x1AD));
}

/// **The census**: every mission scene, which placements draw a restored
/// image, under Classic's options and under the default (Enhanced's); the
/// faces Titanium's world left out; the fire cards' sound tasks.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn the_census_of_restored_faces() {
    let bytes = archive();
    let resources = assembly::bwd_resources(&bytes);
    let poly_names: BTreeMap<u16, String> =
        mercs_formats::prj_directory::parse_group(&bytes, "POLY")
            .map(|g| {
                g.symbols
                    .iter()
                    .map(|s| (s.resource_id, s.name.to_ascii_uppercase()))
                    .collect()
            })
            .unwrap_or_default();
    let mut rows = String::new();
    let mut titanium_left_out = 0;
    let mut classic_left_out = 0;
    let mut enhanced_left_out = 0;
    let mut classic_faces: BTreeMap<Category, usize> = BTreeMap::new();
    let mut enhanced_faces = 0;
    let mut sounds = String::new();
    let mut places = String::new();
    let mut scenes_with = BTreeMap::<Category, usize>::new();
    for name in assembly::mission_scenes(&resources) {
        let closure = assembly::closure_of(&resources, &name);
        let titanium = world::assemble_with(&bytes, &closure, AssembleOptions::AUTHORED);
        let world = world::assemble_with(&bytes, &closure, classic());
        let enhanced = world::assemble(&bytes, &closure);
        titanium_left_out += titanium.omitted_images.len();
        classic_left_out += world.omitted_images.len();
        enhanced_left_out += enhanced.omitted_images.len();
        // The placements a restored face is in, by the omissions Titanium
        // made, with each placement's POLY.
        let geometry: BTreeMap<(String, i16), u16> = mercs_assets::scene::resolve_closure(&closure)
            .iter()
            .filter_map(|r| Some((r.name.to_ascii_uppercase(), r.resolution.as_ref()?)))
            .flat_map(|(resource, resolution)| {
                resolution.placements.iter().filter_map(move |p| {
                    Some((
                        (resource.clone(), p.record.authored_instance_key),
                        u16::try_from(p.record.geometry_id).ok()?,
                    ))
                })
            })
            .collect();
        let mut seen = std::collections::BTreeSet::new();
        for omitted in &titanium.omitted_images {
            let pair = (omitted.resource.clone(), omitted.key);
            let restored = world.restored.get(omitted.channel);
            let in_enhanced = enhanced.restored.get(omitted.channel).is_some();
            let category = restored_images::category(omitted.channel);
            if let (Some(_), Some(category)) = (restored, category) {
                *classic_faces.entry(category).or_default() += 1;
                if seen.insert(category) {
                    *scenes_with.entry(category).or_default() += 1;
                }
            }
            if in_enhanced {
                enhanced_faces += 1;
            }
            let poly = geometry
                .get(&pair)
                .and_then(|id| poly_names.get(id))
                .cloned()
                .unwrap_or_default();
            let _ = writeln!(
                rows,
                "| `{name}` | `{}#{}` | `{poly}` | `{:#05x}` | {} | {} | {} |",
                omitted.resource,
                omitted.key,
                omitted.channel,
                restored.map_or_else(
                    || "not bound in 8-bit".to_owned(),
                    |id| format!(
                        "{} {} frame{} at {} ticks (`{}`)",
                        id.library,
                        id.frames.len(),
                        if id.frames.len() == 1 { "" } else { "s" },
                        id.period,
                        id.image_ids
                            .first()
                            .map_or(String::new(), |c| format!("CEL {c}"))
                    )
                ),
                if restored.is_some() {
                    "drawn"
                } else {
                    "left out"
                },
                if in_enhanced { "drawn" } else { "left out" },
            );
        }
        // **Where each restored face stands and which way it faces**, in
        // world axes (archive units), for a camera on its front: the faces
        // are single-sided and culled from behind, as the original's
        // emitters cull every model face.
        let pairs: std::collections::BTreeSet<(String, i16)> = titanium
            .omitted_images
            .iter()
            .map(|o| (o.resource.clone(), o.key))
            .collect();
        for pair in pairs {
            let Some(range) = world.placement_faces.get(&pair) else {
                continue;
            };
            let moved = world
                .path_tasks
                .iter()
                .any(|t| t.resource == pair.0 && t.subtree.contains(&pair.1));
            for face in &world.faces[range.clone()] {
                if world.restored.get(face.channel).is_none() {
                    continue;
                }
                let n = face.corners as f32;
                let c = face.positions[..face.corners]
                    .iter()
                    .fold([0.0f32; 3], |s, p| {
                        [s[0] + p.x / n, s[1] + p.y / n, s[2] + p.z / n]
                    });
                let normal = face.normal().map_or([0.0; 3], |v| {
                    let v = v.normalised();
                    [v.x, v.y, v.z]
                });
                let _ = writeln!(
                    places,
                    "| `{name}` | `{}#{}` | `{:#05x}` | ({:.0}, {:.0}, {:.0}) | ({:.2}, {:.2}, {:.2}) | {} |",
                    pair.0,
                    pair.1,
                    face.channel,
                    c[0],
                    c[1],
                    c[2],
                    normal[0],
                    normal[1],
                    normal[2],
                    if moved { "a path task moves it" } else { "" }
                );
            }
        }
        // The fire cards' crackle: type-4 tasks naming `mecfire1`.
        for (resource, content) in &closure {
            let Ok(file) = mercs_formats::bwd::parse(content) else {
                continue;
            };
            for chunk in file.chunks.iter().filter(|c| c.tag == "TSK\0") {
                let Ok(payload) = mercs_formats::bwd::chunk_bytes(content, chunk) else {
                    continue;
                };
                let Ok(task) =
                    mercs_formats::anim::parse_task(payload.get(8..).unwrap_or_default())
                else {
                    continue;
                };
                if task.text.to_ascii_lowercase().contains("mecfire") {
                    let _ = writeln!(
                        sounds,
                        "| `{name}` | `{}` | {} | `{}` |",
                        resource.to_ascii_uppercase(),
                        task.task_type,
                        task.text
                    );
                }
            }
        }
    }
    let mut out = String::new();
    let _ = writeln!(
        out,
        "| Scene | Placement | POLY | Identifier | Bound in the 8-bit library | Classic | Enhanced |\n| --- | --- | --- | --- | --- | --- | --- |"
    );
    out.push_str(&rows);
    let _ = writeln!(
        out,
        "\nTotals: Titanium's world leaves out {titanium_left_out} faces; Classic's {classic_left_out}; Enhanced's {enhanced_left_out}. Classic draws {:?} restored faces (in {:?} scenes); Enhanced draws {enhanced_faces}.\n",
        classic_faces, scenes_with
    );
    let _ = writeln!(
        out,
        "| Scene | Placement | Identifier | Centre | Normal | |
| --- | --- | --- | --- | --- | --- |
{places}"
    );
    let _ = writeln!(
        out,
        "| Scene | Resource | Task type | Text |\n| --- | --- | --- | --- |\n{sounds}"
    );
    if let Ok(path) = std::env::var("MERCS_CENSUS_OUT") {
        std::fs::write(&path, &out).expect("the census written");
    }
    println!("{out}");
    assert_eq!(titanium_left_out, 19, "N02's census");
    assert_eq!(enhanced_left_out + enhanced_faces, 19);
    assert_eq!(classic_left_out + classic_faces.values().sum::<usize>(), 19);
}
