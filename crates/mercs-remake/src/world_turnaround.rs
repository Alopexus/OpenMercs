//! `world-turnaround`: the turnaround sheet for everything in the world that
//! is not a Mech, for an image model to reimagine.
//!
//! ```text
//! mercs-remake world-turnaround <MW2.PRJ> <new-output-directory> [--panel <pixels>]
//! ```
//!
//! **Blocks.** Every standing block of the census's worklist whose group is
//! `structure`, `face-set` or `decoration` (see [`crate::world_census`]) is
//! drawn on the same six-view sheet the chassis turnaround draws, lit the
//! same way, at one scale across the five flat views. Each is dressed from
//! the scene its census render is drawn from, at that placement's build
//! scale, centred on its own box. Terrain sheets, destroyed forms, stubs,
//! hidden and empty blocks and the backdrop are left out.
//!
//! Written to `<output>/blocks/<name>/`: `turnaround.png` and `info.json`
//! (the census's facts about the block, the names a player is shown for it,
//! its size in metres, and the share of its faces bound to an image a
//! terrain sheet also binds, which marks a rock or a mound). `blocks.json`
//! at the top lists every block's `info.json` in worklist order.
//!
//! **Actors.** `actors.csv` lists every chassis resource a mission scene's
//! spawn records name, with its actor class (`GP` record; 1 is a Mech, and
//! also the Elemental, the turret, the vehicle and the Savanna), its labels,
//! configurations and spawn count. Drawing an actor is the chassis
//! turnaround's job (`mercs-remake turnaround`).

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::path::Path;

use mercs_assets::face_images::ImageBindings;
use mercs_assets::mesh::{Mesh, MeshVertex};
use mercs_assets::mission_runtime as assembly;
use mercs_assets::scene::{DEFAULT_BIAS, scaled_vertex};
use mercs_formats::bwd;
use mercs_render::raster::Face;
use serde_json::{Value, json};

use crate::world_census::{self, BlockEntry, Extent, GeometryCache, Role, UNITS_PER_METRE};
use crate::world_census_render::{self as render, FLAT_FACE, SceneImages};
use crate::world_census_run::{census_pass, scene_world};
use crate::{BACKGROUND, COLUMNS, VIEWS, draw_view, write, write_png};

/// The groups drawn: what stands in the world and is not ground.
const GROUPS: [Role; 3] = [Role::Structure, Role::FaceSet, Role::Decoration];

pub fn run(archive: &Path, output: &Path, panel: u32) -> Result<(), String> {
    if output.exists() {
        return Err(format!(
            "{} exists already; name a new folder",
            output.display()
        ));
    }
    let bytes = std::fs::read(archive)
        .map_err(|error| format!("{} is unreadable: {error}", archive.display()))?;
    let resources = assembly::bwd_resources(&bytes);
    let (census, _, _) = census_pass(&bytes, &resources, None)?;

    let worklist = census.worklist();
    let ranks: BTreeMap<i16, usize> = worklist
        .iter()
        .enumerate()
        .map(|(rank, block)| (block.geometry_id, rank + 1))
        .collect();
    let terrain_images: BTreeSet<u16> = census
        .blocks
        .values()
        .filter(|block| block.role() == Role::TerrainSheet)
        .flat_map(|block| block.images.keys().copied())
        .collect();
    let chosen: Vec<&BlockEntry> = worklist
        .iter()
        .copied()
        .filter(|block| GROUPS.contains(&block.role()))
        .collect();
    let mut by_scene: BTreeMap<&str, Vec<&BlockEntry>> = BTreeMap::new();
    for block in &chosen {
        if let Some((scene, _)) = &block.representative {
            by_scene.entry(scene.as_str()).or_default().push(block);
        }
    }

    std::fs::create_dir_all(output.join("blocks"))
        .map_err(|error| format!("{} cannot be created: {error}", output.display()))?;
    let images = world_census::image_names(&bytes);
    let mut geometry = GeometryCache::new(&bytes);
    let mut folders: BTreeSet<String> = BTreeSet::new();
    let mut infos: BTreeMap<usize, Value> = BTreeMap::new();
    for (scene, blocks) in &by_scene {
        let world = scene_world(&bytes, &resources, scene, &mut geometry, &images);
        let scene_images = SceneImages::new(&world.bindings);
        for block in blocks {
            let scale = block.representative.as_ref().map_or([1, 1, 1], |r| r.1);
            let Some(decoded) = geometry.get(block.geometry_id) else {
                continue;
            };
            let Some((faces, extent)) =
                block_faces(&decoded.mesh, &world.bindings, &scene_images, scale)
            else {
                continue;
            };
            let mut folder = block.name.to_ascii_lowercase();
            if !folders.insert(folder.clone()) {
                folder = format!("{folder}-{}", block.geometry_id);
                folders.insert(folder.clone());
            }
            let directory = output.join("blocks").join(&folder);
            std::fs::create_dir_all(&directory)
                .map_err(|error| format!("{} cannot be created: {error}", directory.display()))?;
            let centre: [f64; 3] =
                std::array::from_fn(|axis| (extent.min[axis] + extent.max[axis]) * 0.5);
            let bounds = [
                std::array::from_fn(|axis| (extent.min[axis] - centre[axis]) as f32),
                std::array::from_fn(|axis| (extent.max[axis] - centre[axis]) as f32),
            ];
            let sheet = draw_sheet(bounds, &faces, &scene_images, panel);
            let rows = VIEWS.len() as u32 / COLUMNS;
            write_png(
                &directory.join("turnaround.png"),
                panel * COLUMNS,
                panel * rows,
                &sheet,
            )?;
            let rank = ranks.get(&block.geometry_id).copied().unwrap_or(0);
            let info = block_info(block, rank, &folder, scene, scale, extent, &terrain_images);
            let text = serde_json::to_string_pretty(&info).map_err(|error| error.to_string())?;
            write(&directory.join("info.json"), text.as_bytes())?;
            infos.insert(rank, info);
        }
        println!("  {scene}: {} blocks drawn so far", infos.len());
    }
    let list: Vec<Value> = infos.into_values().collect();
    let text = serde_json::to_string_pretty(&json!({
        "archive_sha256": census.archive_sha256,
        "units_per_metre": UNITS_PER_METRE,
        "blocks": list,
    }))
    .map_err(|error| error.to_string())?;
    write(&output.join("blocks.json"), text.as_bytes())?;

    let actors = actor_census(&resources);
    write(&output.join("actors.csv"), actors.as_bytes())?;
    println!(
        "world-turnaround: {} of {} blocks drawn into {}",
        list.len(),
        chosen.len(),
        output.display()
    );
    Ok(())
}

/// The block's faces at `scale`, centred on its own box, and that box.
fn block_faces(
    mesh: &Mesh,
    bindings: &ImageBindings,
    images: &SceneImages,
    scale: [i32; 3],
) -> Option<(Vec<Face>, Extent)> {
    let scale = scale.map(|axis| axis as f32);
    let place = |v: &MeshVertex| {
        let s = scaled_vertex(*v, scale, DEFAULT_BIAS);
        [f64::from(s.x), f64::from(s.y), f64::from(s.z)]
    };
    let mut points = Vec::new();
    for block in mesh.drawn_blocks(0.0) {
        points.extend(block.vertices.iter().map(place));
    }
    let extent = Extent::of(points.iter().copied())?;
    let centre: [f64; 3] = std::array::from_fn(|axis| (extent.min[axis] + extent.max[axis]) * 0.5);
    let mut faces = Vec::new();
    for drawn in mesh.drawn_blocks(0.0) {
        for face in &drawn.faces {
            if let Some(face) = render::submitted(
                face,
                &drawn.vertices,
                bindings,
                images,
                FLAT_FACE,
                place,
                centre,
            ) {
                faces.push(keyed_to_flat(face, images));
            }
        }
    }
    (!faces.is_empty()).then_some((faces, extent))
}

/// **A face whose image is mostly keyed out is drawn flat.** The random
/// contracts' city buildings bind their walls through the planet a contract
/// picks; through the census's planet some walls bind an image that is
/// mostly transparent and the wall vanishes from the sheet. A turnaround
/// wants the wall's shape, so it takes the flat face colour instead.
fn keyed_to_flat(mut face: Face, images: &SceneImages) -> Face {
    if let Some(texture) = face.image.and_then(|index| images.images.get(index))
        && texture.mode_word != 0
    {
        let clear = texture.texels.iter().filter(|t| t[3] < 128).count();
        if clear * 2 > texture.texels.len() {
            face.image = None;
        }
    }
    face
}

/// The six views on one sheet, as the chassis turnaround lays them out.
fn draw_sheet(
    bounds: [[f32; 3]; 2],
    faces: &[Face],
    images: &SceneImages,
    panel: u32,
) -> Vec<[u8; 4]> {
    let rows = VIEWS.len() as u32 / COLUMNS;
    let mut sheet = vec![BACKGROUND; (panel * COLUMNS * panel * rows) as usize];
    for (index, view) in VIEWS.iter().enumerate() {
        let pixels = draw_view(bounds, faces, &images.images, view, panel, None);
        let (column, row) = (index as u32 % COLUMNS, index as u32 / COLUMNS);
        for y in 0..panel {
            let from = (y * panel) as usize;
            let to = ((row * panel + y) * panel * COLUMNS + column * panel) as usize;
            sheet[to..to + panel as usize].copy_from_slice(&pixels[from..from + panel as usize]);
        }
    }
    sheet
}

fn block_info(
    block: &BlockEntry,
    rank: usize,
    folder: &str,
    scene: &str,
    scale: [i32; 3],
    extent: Extent,
    terrain_images: &BTreeSet<u16>,
) -> Value {
    let size: Vec<f64> = (0..3)
        .map(|axis| {
            ((extent.max[axis] - extent.min[axis]) / UNITS_PER_METRE * 100.0).round() / 100.0
        })
        .collect();
    let bound_faces: usize = block.images.values().map(|image| image.faces).sum();
    let terrain_faces: usize = block
        .images
        .iter()
        .filter(|(id, _)| terrain_images.contains(id))
        .map(|(_, image)| image.faces)
        .sum();
    let images: Vec<Value> = block
        .images
        .iter()
        .map(|(id, image)| {
            json!({
                "id": id,
                "name": image.name,
                "faces": image.faces,
                "terrain": terrain_images.contains(id),
            })
        })
        .collect();
    let kinds: BTreeMap<String, usize> = block
        .kinds
        .iter()
        .map(|(kind, count)| (kind.to_string(), *count))
        .collect();
    json!({
        "name": block.name,
        "folder": folder,
        "geometry_id": block.geometry_id,
        "group": block.role().as_str(),
        "rank": rank,
        "display_names": block.display_names,
        "scenes": block.scenes,
        "random_areas": block.random_areas,
        "instances": block.instances,
        "authored_placements": block.authored.len(),
        "destructible": block.destructible,
        "moved": block.moved,
        "triangles": block.triangles,
        "faces": block.faces,
        "parts": block.parts,
        "block_names": block.block_names,
        "kinds": kinds,
        "collision": block.collision(),
        "drawn_from": scene,
        "build_scale": scale,
        "size_m": size,
        "images": images,
        "bound_faces": bound_faces,
        "terrain_image_faces": terrain_faces,
        "untextured_faces": block.untextured_faces,
        "unbound_faces": block.unbound_faces,
    })
}

#[derive(Default)]
struct ActorRow {
    class: Option<i64>,
    spawns: usize,
    scenes: BTreeSet<String>,
    labels: BTreeMap<String, usize>,
    configurations: BTreeMap<String, usize>,
}

/// Every chassis a mission scene's spawn records name, as CSV.
fn actor_census(resources: &BTreeMap<String, Vec<u8>>) -> String {
    let mut rows: BTreeMap<String, ActorRow> = BTreeMap::new();
    for scene in assembly::mission_scenes(resources) {
        let closure = assembly::closure_of(resources, &scene);
        if closure.is_empty() {
            continue;
        }
        for member in &mercs_assets::groups::assemble(&closure, |_| None).members {
            let chassis = member.chassis_resource.to_ascii_lowercase();
            let row = rows.entry(chassis).or_default();
            row.spawns += 1;
            row.scenes.insert(scene.clone());
            *row.labels
                .entry(member.label_a.trim().to_owned())
                .or_default() += 1;
            *row.configurations
                .entry(member.configuration.to_ascii_lowercase())
                .or_default() += 1;
        }
    }
    for (chassis, row) in &mut rows {
        let bytes = resources
            .get(chassis)
            .or_else(|| resources.get(&chassis.to_ascii_uppercase()));
        row.class = bytes.and_then(|bytes| {
            let file = bwd::parse(bytes).ok()?;
            let classes = bwd::actor_class_records(bytes, &file).ok()?;
            classes.first().map(|record| i64::from(record.class))
        });
    }
    let join = |map: &BTreeMap<String, usize>| {
        map.iter()
            .map(|(name, count)| format!("{name}:{count}"))
            .collect::<Vec<_>>()
            .join(" | ")
    };
    let mut out = String::from("chassis,class,spawns,scenes,first_scene,labels,configurations\n");
    for (chassis, row) in &rows {
        let _ = writeln!(
            out,
            "{chassis},{},{},{},{},\"{}\",\"{}\"",
            row.class
                .map_or_else(|| "-".to_owned(), |class| class.to_string()),
            row.spawns,
            row.scenes.len(),
            row.scenes.iter().next().map_or("", String::as_str),
            join(&row.labels).replace('"', "'"),
            join(&row.configurations).replace('"', "'"),
        );
    }
    out
}
