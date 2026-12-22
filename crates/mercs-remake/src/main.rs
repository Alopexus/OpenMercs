//! The archive end of the asset-remake pipeline.
//!
//! ```text
//! mercs-remake turnaround <MW2.PRJ> <chassis> <output-directory> [--scene <scene>] [--panel <pixels>]
//!     [--glass <r,g,b>]
//! mercs-remake world-turnaround <MW2.PRJ> <output-directory> [--panel <pixels>]
//! mercs-remake skies <MW2.PRJ> <output-directory>
//! mercs-remake world-census <MW2.PRJ> <output-directory> [--no-renders] [--panel <pixels>]
//!     [--only <scene-substring>]
//! mercs-remake world-export <MW2.PRJ> <output-directory> (<block>... | --all) [--scene <scene>] [--buz1-mended]
//! mercs-remake world-roundtrip <MW2.PRJ> <output-directory> [--per-group <n>] [--panel <pixels>]
//!     [--only <scene-substring>]
//! mercs-remake world-compare <exported.glb | directory> <returned.glb | directory> [--csv <file>]
//! mercs-remake world-box-check <exported.glb | directory> <remade.glb | directory> [--tolerance <metres>]
//!     [--csv <file>]
//! mercs-remake world-sheet-check <MW2.PRJ> <scene> <remade.glb | directory> [--class <ground class>]
//!     [--step <metres>] [--tolerance <metres>] [--csv <file>] [--views <new directory>] [--markers <file>]
//!     [--outline original|new] [--outside <metres>] [--bury <metres>] [--structure-rise <metres>] [--buz1-mended] [--recipe <relief recipe>]
//! ```
//!
//! Draws one chassis from every side at **one scale**, and writes down what a
//! remodel of it has to fit. A new Mech is not a free-standing mesh: the walk
//! data rotates the original's nodes about the original's pivots, shots leave
//! from authored fire-origin nodes, the cockpit camera sits on the aim node and
//! a destroyed section throws the nodes tagged with it. A remodel that keeps
//! those working is cut into the same parts, pivoted where they are.
//!
//! Written to `<output-directory>/<chassis>/`:
//!
//! - `turnaround.png`, the six views on one sheet, three across and two down:
//!   front, left, back / right, top, three-quarter. Every orthographic view
//!   shares one pixels-per-unit, so a width in one panel is the same width in
//!   the next. This is the picture an image model is given.
//! - `view-<name>.png`, each panel on its own.
//! - `parts.json`, the target the remodel is fitted to: every part with its
//!   section and box, every node with its parent, pivot and animated channels,
//!   the fire origins, the aim node and the torso pivot.
//! - `original.obj`, the geometry itself, one object per part, in the same
//!   units and axes as `parts.json`.
//!
//! **The windscreen** is drawn as a mission draws it, the animated sky
//! channel, which on a grey cloud sheet reads as more armour to an image
//! model. `--glass <r,g,b>` draws it instead as glossy coloured glass (the
//! owner's call on the Catapult, 2026-09-27): the colour graded lighter at
//! the top and darker below, with a diagonal highlight across it, painted
//! over the windscreen's own outline as the depth left it (a second pass
//! draws the glass alone, everything else in black).
//!
//! **Axes.** Model units as the archive stores them, `y` up, and the Mech faces
//! `+z` — at heading zero `mercs_render::camera::direction` is `+z` — so its own
//! left is `+x`. "Left" in a view name is the Mech's left, not the viewer's.
//!
//! **The skin is borrowed.** A face names a registry identifier and a registry
//! is built by a mission's load, so the chassis is dressed from one scene's
//! closure, the compound's by default, as the shell's hangar does.
//!
//! `skies` writes what a remade windscreen reflects, per mission, to
//! `<output-directory>/skies/`: `<scene>.png`, the mission's cloud sheet
//! flattened onto its sky colour exactly as the client already makes it for
//! the archive's canopies, and `skies.json`, each scene's sheet, sky colour
//! (`SKYGND.PAR`, read beside the archive) and ground colour (the mean of its
//! ground image). The remake's glass reflects the sheet above the horizon and
//! the ground below it; `tools/remake/camo_preview.py` draws it.
//!
//! `world-turnaround` draws the same six-view sheet for every standing world
//! block (structures, face sets, decorations) and lists every actor chassis
//! the scenes spawn with its class, for remaking what is not a Mech. See
//! [`world_turnaround`].
//!
//! `world-census` lists every `POLY` block a world placement draws across
//! every mission scene, grouped by what it is, with contact renders: stream
//! W's worklist. See [`world_census`] and [`world_census_run`].
//!
//! `world-export` writes world blocks as glTF in the archive's own placement
//! axes, with their images and their collision, for Blender;
//! `world-roundtrip` proves on every block that the file reads back to what
//! the archive draws, to the pixel; `world-compare` checks per face what
//! Blender hands back. See [`world_export`] and [`world_export_run`], and
//! `tools/remake/world_block_roundtrip.py` for the Blender side.
//!
//! `world-box-check` measures how far a remade structure reaches past the
//! original's collision box, the limit of the detail pass. See
//! [`world_box_check`] and `tools/remake/world_structure_detail.py`.
//!
//! `world-sheet-check` measures how far a remade terrain sheet's border lies
//! from the floor's relief (ADR 0048), placement by placement, and writes the
//! review renders' cameras and relief patches. See [`world_sheet_check`] and
//! `tools/remake/world_sheet_detail.py`.
//!
//! This reads the player's own archive and writes into a directory they name.
//! Nothing it writes belongs in the repository.

mod buz1_mended;
mod gltf;
mod world_box_check;
mod world_census;
mod world_census_render;
mod world_census_run;
mod world_export;
mod world_export_run;
mod world_sheet_check;
mod world_turnaround;

use std::collections::BTreeMap;
use std::path::Path;
use std::process::ExitCode;

use mercs_assets::chassis_animation;
use mercs_assets::chassis_model::{self, ChassisModel, NEAREST_DETAIL_LEVEL};
use mercs_assets::face_images;
use mercs_assets::lod;
use mercs_assets::mission_runtime as assembly;
use mercs_render::math::{Mat4, Vec3};
use mercs_render::raster::{self, Face, Framebuffer, Lighting};
use mercs_render::texture::{SkyAnimation, Texture};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

/// The scene whose closure dresses the chassis: the compound, whose registry
/// the hangar borrows and `corpus_hangar_scene` asserts every chassis face
/// binds against.
const REGISTRY_SCENE: &str = "rec1scn1";

/// One panel's side, in output pixels.
const PANEL: u32 = 768;

/// Drawn at this multiple and box-filtered down. The rasteriser has no
/// antialiasing, and a stair-stepped silhouette is detail an image model will
/// faithfully reproduce.
const SUPERSAMPLE: u32 = 2;

/// Light and neutral, so it separates from the archive's darker skins and
/// carries no colour into the reimagining.
const BACKGROUND: [u8; 4] = [228, 228, 228, 255];

/// A face whose image does not resolve, matching the render tests.
const FALLBACK: [u8; 3] = [190, 190, 200];

/// Sections in the `MEK` record's body-location order, which is the order
/// `part_sections`, `node_sections` and `fire_origins` are indexed in.
const LOCATIONS: [&str; 8] = [
    "head",
    "left_torso",
    "centre_torso",
    "right_torso",
    "left_arm",
    "right_arm",
    "left_leg",
    "right_leg",
];

/// Orthographic views leave this fraction of the panel around the largest
/// extent.
const MARGIN: f32 = 1.12;

pub(crate) struct View {
    name: &'static str,
    /// From the model's centre toward the eye.
    toward_eye: [f32; 3],
    up: [f32; 3],
    perspective: bool,
}

/// Sheet order, three across. The top view is drawn with the Mech's front at
/// the bottom of the panel, so it reads as the front view seen from above: in
/// both, the Mech's left is on the viewer's right.
pub(crate) const VIEWS: [View; 6] = [
    View {
        name: "front",
        toward_eye: [0.0, 0.0, 1.0],
        up: [0.0, 1.0, 0.0],
        perspective: false,
    },
    View {
        name: "left",
        toward_eye: [1.0, 0.0, 0.0],
        up: [0.0, 1.0, 0.0],
        perspective: false,
    },
    View {
        name: "back",
        toward_eye: [0.0, 0.0, -1.0],
        up: [0.0, 1.0, 0.0],
        perspective: false,
    },
    View {
        name: "right",
        toward_eye: [-1.0, 0.0, 0.0],
        up: [0.0, 1.0, 0.0],
        perspective: false,
    },
    View {
        name: "top",
        toward_eye: [0.0, 1.0, 0.0],
        up: [0.0, 0.0, -1.0],
        perspective: false,
    },
    View {
        name: "three-quarter",
        toward_eye: [0.62, 0.38, 0.69],
        up: [0.0, 1.0, 0.0],
        perspective: true,
    },
];
pub(crate) const COLUMNS: u32 = 3;

fn main() -> ExitCode {
    match run(std::env::args().skip(1).collect()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("mercs-remake: {message}");
            ExitCode::FAILURE
        }
    }
}

fn usage() -> String {
    "usage: mercs-remake turnaround <MW2.PRJ> <chassis> <output-directory> \
     [--scene <scene>] [--panel <pixels>] [--glass <r,g,b>]\n       \
     mercs-remake world-turnaround <MW2.PRJ> <output-directory> [--panel <pixels>]\n       \
     mercs-remake skies <MW2.PRJ> <output-directory>\n       \
     mercs-remake world-census <MW2.PRJ> <output-directory> [--no-renders] [--panel <pixels>] \
     [--only <scene-substring>]\n       \
     mercs-remake world-export <MW2.PRJ> <output-directory> (<block>... | --all) [--scene <scene>] [--buz1-mended]\n       \
     mercs-remake world-roundtrip <MW2.PRJ> <output-directory> [--per-group <n>] [--panel <pixels>] \
     [--only <scene-substring>]\n       \
     mercs-remake world-compare <exported.glb | directory> <returned.glb | directory> [--csv <file>]
            mercs-remake world-box-check <exported.glb | directory> <remade.glb | directory>      [--tolerance <metres>] [--csv <file>]
       mercs-remake world-sheet-check <MW2.PRJ> <scene> <remade.glb | directory> [--class <ground class>]      [--step <metres>] [--tolerance <metres>] [--csv <file>] [--views <new directory>] [--markers <file>] [--outline original|new] [--outside <metres>] [--bury <metres>] [--structure-rise <metres>] [--buz1-mended] [--recipe <relief recipe>]"
        .to_owned()
}

fn run(args: Vec<String>) -> Result<(), String> {
    if args.first().is_some_and(|c| c == "world-box-check") {
        return world_box_check::run(args.into_iter().skip(1).collect());
    }
    if args.first().is_some_and(|c| c == "world-sheet-check") {
        return world_sheet_check::run(args.into_iter().skip(1).collect());
    }
    if let Some(command) = args.first().filter(|c| {
        matches!(
            c.as_str(),
            "world-export" | "world-roundtrip" | "world-compare"
        )
    }) {
        let command = command.clone();
        return world_export_run::run(&command, args.into_iter().skip(1).collect());
    }
    let mut positional = Vec::new();
    let mut scene = REGISTRY_SCENE.to_owned();
    let mut panel = PANEL;
    let mut glass = None;
    let mut renders = true;
    let mut only = None;
    let mut panel_set = false;
    let mut rest = args.into_iter();
    while let Some(arg) = rest.next() {
        match arg.as_str() {
            "--scene" => scene = rest.next().ok_or_else(usage)?,
            "--panel" => {
                panel = rest
                    .next()
                    .and_then(|value| value.parse().ok())
                    .filter(|&value| value >= 64)
                    .ok_or_else(|| "--panel takes a size of at least 64".to_owned())?;
                panel_set = true;
            }
            "--no-renders" => renders = false,
            "--only" => only = Some(rest.next().ok_or_else(usage)?),
            "--glass" => {
                let colour: Vec<u8> = rest
                    .next()
                    .unwrap_or_default()
                    .split(',')
                    .filter_map(|v| v.trim().parse().ok())
                    .collect();
                let [r, g, b] = colour[..] else {
                    return Err("--glass takes a colour, r,g,b".to_owned());
                };
                glass = Some([r, g, b]);
            }
            _ => positional.push(arg),
        }
    }
    match positional.as_slice() {
        [command, archive, chassis, output] if command == "turnaround" => turnaround(
            Path::new(archive),
            chassis,
            Path::new(output),
            &scene,
            panel,
            glass,
        ),
        [command, archive, output] if command == "world-turnaround" => world_turnaround::run(
            Path::new(archive),
            Path::new(output),
            if panel_set { panel } else { PANEL },
        ),
        [command, archive, output] if command == "skies" => {
            skies(Path::new(archive), Path::new(output))
        }
        [command, archive, output] if command == "world-census" => world_census_run::run(
            Path::new(archive),
            Path::new(output),
            &world_census_run::Options {
                renders,
                panel: if panel_set { panel } else { 512 },
                only,
            },
        ),
        _ => Err(usage()),
    }
}

/// Every mission's cloud sheet, sky colour and ground colour: what a remade
/// windscreen reflects. See the module's head.
fn skies(archive: &Path, output: &Path) -> Result<(), String> {
    let bytes = std::fs::read(archive)
        .map_err(|error| format!("{} is unreadable: {error}", archive.display()))?;
    let parameters = mercs_app::environment::read_beside(archive);
    let resources = assembly::bwd_resources(&bytes);
    let directory = output.join("skies");
    std::fs::create_dir_all(&directory).map_err(|error| error.to_string())?;
    let mut scenes = serde_json::Map::new();
    for scene in resources.keys().filter(|name| name.contains("scn")) {
        let closure = assembly::closure_of(&resources, scene);
        let bindings = face_images::bind(&bytes, &face_images::registry_from_closure(&closure));
        let bound = |registry| {
            bindings
                .resolve_registry_id(registry)
                .ok()
                .map(|slot| &bindings.images()[slot])
        };
        let Some(sheet) = bound(mercs_render::texture::ANIMATED_SKY_CHANNEL) else {
            continue;
        };
        let Some(texture) = Texture::from_decoded(&sheet.decoded) else {
            continue;
        };
        let [r, g, b, _] = mercs_app::environment::background_for(&parameters, scene);
        // The client's own flattening, so the remake reflects the sheet the
        // archive's canopies show.
        let flattened = texture.flattened_over([r, g, b]);
        let file = format!("{scene}.png");
        write_png(
            &directory.join(&file),
            u32::from(flattened.width),
            u32::from(flattened.height),
            &flattened.texels,
        )?;
        let ground = bound(face_images::GROUND_REGISTRY_ID).map(|image| {
            let pixels = &image.decoded.image.pixels;
            let count = (pixels.len() / 4).max(1) as f64;
            let mean = |channel: usize| {
                let total: f64 = pixels
                    .chunks_exact(4)
                    .map(|texel| f64::from(texel[channel]))
                    .sum();
                (total / count).round() as u8
            };
            [mean(0), mean(1), mean(2)]
        });
        scenes.insert(
            scene.clone(),
            json!({
                "sheet": file,
                "sheet_image": format!("{:#x}", sheet.image_id),
                "sky": [r, g, b],
                "ground": ground,
            }),
        );
    }
    let count = scenes.len();
    let report = json!({
        "archive_sha256": hex(&Sha256::digest(&bytes)),
        "scenes": scenes,
    });
    let text = serde_json::to_string_pretty(&report).map_err(|error| error.to_string())?;
    write(&directory.join("skies.json"), text.as_bytes())?;
    println!("skies: {count} scenes written to {}", directory.display());
    Ok(())
}

fn turnaround(
    archive: &Path,
    chassis: &str,
    output: &Path,
    scene: &str,
    panel: u32,
    glass: Option<[u8; 3]>,
) -> Result<(), String> {
    let bytes = std::fs::read(archive)
        .map_err(|error| format!("{} is unreadable: {error}", archive.display()))?;
    let archive_sha256 = hex(&Sha256::digest(&bytes));

    let model = chassis_model::geometry(&bytes, chassis, NEAREST_DETAIL_LEVEL);
    if model.faces.is_empty() {
        return Err(format!("{chassis}: the archive assembles no faces for it"));
    }

    // The registry as a mission has it, and the chassis bound through it by
    // the same join the client uses.
    let resources = assembly::bwd_resources(&bytes);
    let closure = assembly::closure_of(&resources, scene);
    if closure.is_empty() {
        return Err(format!("{scene}: no such scene in the archive"));
    }
    let bindings = face_images::bind(&bytes, &face_images::registry_from_closure(&closure));
    let mut images = Vec::new();
    let mut remap = vec![None; bindings.images().len()];
    for (slot, bound) in bindings.images().iter().enumerate() {
        if let Some(texture) = Texture::from_decoded(&bound.decoded) {
            remap[slot] = Some(images.len());
            images.push(texture);
        }
    }
    let faces: Vec<Face> = model
        .faces
        .iter()
        .map(|face| mercs_app::world::bind_face(face, &bindings, &remap, FALLBACK))
        .collect();
    let bound = faces.iter().filter(|face| face.image.is_some()).count();
    // The windscreen's faces, for `--glass`.
    let mut is_glass = vec![false; faces.len()];
    for (name, part) in model.part_names.iter().zip(&model.part_nodes) {
        if name.to_ascii_uppercase().ends_with("WINSH") {
            for flag in &mut is_glass[part.faces.clone()] {
                *flag = true;
            }
        }
    }

    let directory = output.join(chassis.to_ascii_lowercase());
    std::fs::create_dir_all(&directory)
        .map_err(|error| format!("{} cannot be created: {error}", directory.display()))?;

    let rows = VIEWS.len() as u32 / COLUMNS;
    let mut sheet = vec![BACKGROUND; (panel * COLUMNS * panel * rows) as usize];
    for (index, view) in VIEWS.iter().enumerate() {
        let pixels = draw_view(
            [model.bounds.min, model.bounds.max],
            &faces,
            &images,
            view,
            panel,
            glass.zip(Some(&is_glass)),
        );
        write_png(
            &directory.join(format!("view-{}.png", view.name)),
            panel,
            panel,
            &pixels,
        )?;
        let (column, row) = (index as u32 % COLUMNS, index as u32 / COLUMNS);
        for y in 0..panel {
            let from = (y * panel) as usize;
            let to = ((row * panel + y) * panel * COLUMNS + column * panel) as usize;
            sheet[to..to + panel as usize].copy_from_slice(&pixels[from..from + panel as usize]);
        }
    }
    write_png(
        &directory.join("turnaround.png"),
        panel * COLUMNS,
        panel * rows,
        &sheet,
    )?;

    let report = parts_report(&bytes, chassis, &model, scene, &archive_sha256, panel);
    let text = serde_json::to_string_pretty(&report).map_err(|error| error.to_string())?;
    write(&directory.join("parts.json"), text.as_bytes())?;
    write(
        &directory.join("original.obj"),
        obj(chassis, &model).as_bytes(),
    )?;

    println!(
        "{chassis}: {} parts, {} faces, {bound} bound to an image from {scene}",
        model.parts,
        faces.len()
    );
    println!(
        "  height {:.0}, box {:?} .. {:?}",
        model.height(),
        model.bounds.min,
        model.bounds.max
    );
    for (index, name) in model.part_names.iter().enumerate() {
        let centre = model.part_bounds[index].centre();
        println!(
            "  {name:<12} section {:<13} centre x {:>8.1} ({})",
            model.part_sections[index].map_or("untagged", |section| LOCATIONS[section as usize]),
            centre[0],
            side(&model, centre[0])
        );
    }
    println!("  wrote {}", directory.display());
    Ok(())
}

/// One view, drawn at [`SUPERSAMPLE`] and filtered down to `panel` square.
pub(crate) fn draw_view(
    bounds: [[f32; 3]; 2],
    faces: &[Face],
    images: &[Texture],
    view: &View,
    panel: u32,
    glass: Option<([u8; 3], &Vec<bool>)>,
) -> Vec<[u8; 4]> {
    let [min, max] = bounds;
    let centre = Vec3::new(
        (min[0] + max[0]) * 0.5,
        (min[1] + max[1]) * 0.5,
        (min[2] + max[2]) * 0.5,
    );
    // One extent for every view, so the scale is shared across the sheet.
    let extent = (0..3)
        .map(|axis| max[axis] - min[axis])
        .fold(1.0f32, f32::max);
    let toward = Vec3::new(view.toward_eye[0], view.toward_eye[1], view.toward_eye[2]).normalised();
    let up = Vec3::new(view.up[0], view.up[1], view.up[2]);

    let (distance, projection) = if view.perspective {
        let distance = extent * 2.4;
        let fov = 2.0 * ((extent * MARGIN * 0.5) / distance).atan();
        (
            distance,
            Mat4::perspective(fov, 1.0, extent * 0.2, extent * 6.0),
        )
    } else {
        let half = extent * MARGIN * 0.5;
        (
            extent * 2.0,
            Mat4::orthographic(half, half, extent * 0.25, extent * 4.0),
        )
    };
    let eye = Vec3::new(
        centre.x + toward.x * distance,
        centre.y + toward.y * distance,
        centre.z + toward.z * distance,
    );
    let view_matrix = Mat4::look_along(eye, Vec3::new(-toward.x, -toward.y, -toward.z), up);

    // Lit from over the viewer's left shoulder, and with more ambient than a
    // mission, so no side of the Mech falls into black.
    let right = Vec3::new(-toward.x, -toward.y, -toward.z)
        .cross(up)
        .normalised();
    let light = Vec3::new(
        -toward.x + right.x * 0.5 - up.x * 0.8,
        -toward.y + right.y * 0.5 - up.y * 0.8,
        -toward.z + right.z * 0.5 - up.z * 0.8,
    )
    .normalised();
    let lighting = Lighting {
        direction: light,
        ambient: 0.45,
        ..Lighting::default()
    };

    let size = panel * SUPERSAMPLE;
    let mut frame = Framebuffer::new(size, size);
    frame.clear(BACKGROUND);
    // The windscreen is the animated sky channel; drawn as a mission draws it,
    // reflecting the camera's heading, so it reads as glass.
    let heading = (-toward.x).atan2(-toward.z).to_degrees();
    raster::draw_faces_animated(
        &mut frame,
        projection.multiply(view_matrix),
        faces,
        lighting,
        images,
        SkyAnimation::reflecting([0.0, 0.0], heading),
    );
    if let Some((colour, is_glass)) = glass {
        // The glass alone, white and unlit, everything else black: its
        // outline as the depth leaves it.
        let masked: Vec<Face> = faces
            .iter()
            .zip(is_glass)
            .map(|(face, &glass)| {
                let mut face = *face;
                face.image = None;
                face.albedo = if glass { [255; 3] } else { [0; 3] };
                face
            })
            .collect();
        let mut mask = Framebuffer::new(size, size);
        mask.clear([0, 0, 0, 255]);
        raster::draw_faces(
            &mut mask,
            projection.multiply(view_matrix),
            &masked,
            Lighting {
                ambient: 1.0,
                directional: 0.0,
                ..Lighting::default()
            },
            images,
        );
        paint_glass(&mut frame.colour, &mask.colour, size, colour);
    }
    downsample(&frame.colour, size, SUPERSAMPLE)
}

/// **Glossy glass over the windscreen's outline**: `colour` graded from a
/// lighter tint at the outline's top to a darker one at its foot, and a soft
/// diagonal highlight across it, so an image model reads it as glass.
fn paint_glass(pixels: &mut [[u8; 4]], mask: &[[u8; 4]], size: u32, colour: [u8; 3]) {
    let (mut left, mut top, mut right, mut bottom) = (u32::MAX, u32::MAX, 0, 0);
    for y in 0..size {
        for x in 0..size {
            if mask[(y * size + x) as usize][0] > 127 {
                left = left.min(x);
                right = right.max(x);
                top = top.min(y);
                bottom = bottom.max(y);
            }
        }
    }
    if left > right {
        return;
    }
    let (w, h) = ((right - left + 1) as f32, (bottom - top + 1) as f32);
    let shade = |c: u8, by: f32| (f32::from(c) * by).clamp(0.0, 255.0);
    for y in top..=bottom {
        for x in left..=right {
            let at = (y * size + x) as usize;
            let cover = f32::from(mask[at][0]) / 255.0;
            if cover <= 0.0 {
                continue;
            }
            let (u, v) = ((x - left) as f32 / w, (y - top) as f32 / h);
            // Lighter above, darker below.
            let grade = 1.35 - 0.75 * v;
            // A diagonal streak, and a thinner one beside it.
            let across = u + 0.6 * v;
            let streak = (1.0 - ((across - 0.32) / 0.07).abs()).max(0.0)
                + 0.6 * (1.0 - ((across - 0.48) / 0.025).abs()).max(0.0);
            let glossy: [f32; 3] = std::array::from_fn(|c| {
                shade(colour[c], grade) + (255.0 - shade(colour[c], grade)) * 0.75 * streak.min(1.0)
            });
            for c in 0..3 {
                let old = f32::from(pixels[at][c]);
                pixels[at][c] = (old + (glossy[c] - old) * cover).round() as u8;
            }
        }
    }
}

fn downsample(pixels: &[[u8; 4]], size: u32, factor: u32) -> Vec<[u8; 4]> {
    let out = size / factor;
    let mut result = Vec::with_capacity((out * out) as usize);
    for y in 0..out {
        for x in 0..out {
            let mut sum = [0u32; 4];
            for dy in 0..factor {
                for dx in 0..factor {
                    let pixel = pixels[((y * factor + dy) * size + x * factor + dx) as usize];
                    for channel in 0..4 {
                        sum[channel] += u32::from(pixel[channel]);
                    }
                }
            }
            let count = factor * factor;
            result.push(sum.map(|total| ((total + count / 2) / count) as u8));
        }
    }
    result
}

/// Which side of the centre line an `x` falls on, in the Mech's own terms.
/// Within a twentieth of the model's width of the line is the centre.
fn side(model: &ChassisModel, x: f32) -> &'static str {
    let width = model.bounds.max[0] - model.bounds.min[0];
    let middle = (model.bounds.max[0] + model.bounds.min[0]) * 0.5;
    if (x - middle).abs() < width * 0.05 {
        "centre"
    } else if x > middle {
        "left"
    } else {
        "right"
    }
}

fn parts_report(
    bytes: &[u8],
    chassis: &str,
    model: &ChassisModel,
    scene: &str,
    archive_sha256: &str,
    panel: u32,
) -> Value {
    let animation = chassis_animation::animation(bytes, chassis);

    // Every channel the walk cycle drives, by the rebased key it lands on.
    let mut channels: BTreeMap<i32, Vec<Value>> = BTreeMap::new();
    if let Some(animation) = &animation {
        for (track, bound) in animation.tracks.iter().enumerate() {
            channels
                .entry(model.node_key_for_binding(bound.node_key))
                .or_default()
                .push(json!({
                    "track": track,
                    "kind": bound.kind,
                    "primary": bound.primary,
                }));
        }
    }

    let parts: Vec<Value> = model
        .part_names
        .iter()
        .enumerate()
        .map(|(index, name)| {
            let bounds = model.part_bounds[index];
            let node = model.part_nodes.get(index);
            json!({
                "name": name,
                "part": lod::parse(name).map(|detail| detail.part),
                // The recovered tag, which is what destroys the part. It can
                // name the opposite side to the part's own name (ADR 0024).
                "section": model.part_sections[index].map(|section| LOCATIONS[section as usize]),
                "side_by_position": side(model, bounds.centre()[0]),
                "node": node.map(|node| node.node_key),
                "triangles": node.map(|node| node.triangles.len()),
                "bounds": { "min": bounds.min, "max": bounds.max },
            })
        })
        .collect();

    let nodes: Vec<Value> = model
        .node_order
        .iter()
        .map(|&key| {
            let parent = model
                .node_parents
                .get(&key)
                .or_else(|| model.node_named_parents.get(&key))
                .copied()
                // `WARHAWK`'s node 0 is attached to itself, the only record in the
                // archive that is. It is the root; written as its own parent, it hangs
                // every tool that walks up to the root.
                .filter(|&parent| parent != key);
            json!({
                "key": key,
                "authored_key": key - model.node_namespace_base,
                "parent": parent,
                "pivot": model.node_origin(key),
                "section": model.node_sections.get(&key).map(|&section| LOCATIONS[section as usize]),
                "category": model.node_categories.get(&key),
                "parts": model
                    .part_nodes
                    .iter()
                    .enumerate()
                    .filter(|(_, node)| node.node_key == key)
                    .map(|(index, _)| model.part_names[index].clone())
                    .collect::<Vec<_>>(),
                "animated": channels.get(&key).cloned().unwrap_or_default(),
            })
        })
        .collect();

    let fire_origins: serde_json::Map<String, Value> = LOCATIONS
        .iter()
        .enumerate()
        .filter_map(|(index, location)| {
            let position = model.fire_origins[index]?;
            // Keyed by the recovered location, which is what the simulation
            // fires from; on some chassis that is the anatomical opposite of
            // where the node sits (ADR 0024), so the position's side is
            // reported beside it.
            Some((
                (*location).to_owned(),
                json!({
                    "node": model.fire_origin_nodes[index],
                    "position": position,
                    "side_by_position": side(model, position[0]),
                }),
            ))
        })
        .collect();

    let orthographic_units_per_pixel = {
        let extent = (0..3)
            .map(|axis| model.bounds.max[axis] - model.bounds.min[axis])
            .fold(1.0f32, f32::max);
        extent * MARGIN / panel as f32
    };

    json!({
        "schema": "mercs-remake-parts/1",
        "chassis": chassis.to_ascii_lowercase(),
        "archive_sha256": archive_sha256,
        "registry_scene": scene,
        "detail_level": NEAREST_DETAIL_LEVEL,
        "axes": "archive model units, y up; the Mech faces +z, so its own left is +x",
        "bounds": { "min": model.bounds.min, "max": model.bounds.max },
        "height": model.height(),
        "sphere": { "centre": model.sphere_centre, "radius": model.sphere_radius },
        "sheet": {
            "panel_pixels": panel,
            "layout": [["front", "left", "back"], ["right", "top", "three-quarter"]],
            "orthographic_units_per_pixel": orthographic_units_per_pixel,
            "top_view": "the Mech's front toward the bottom of the panel",
            "left_and_right": "the Mech's own left and right",
        },
        // `torso_node` answers in authored keys; every other key here is
        // rebased, so it is carried across.
        "torso": {
            "node": model.torso_node().map(|key| model.node_key_for_binding(key)),
            "pivot": model.torso_pivot(),
        },
        "eye": { "node": model.eye_node, "position": model.eye_origin },
        "fire_origins": fire_origins,
        "animation": animation.as_ref().map(|animation| json!({
            "tracks": animation.tracks.len(),
            "period": animation.period,
        })),
        "parts": parts,
        "nodes": nodes,
    })
}

/// The geometry as Wavefront OBJ, one object per part, unwelded. Untextured:
/// it is the shape a remodel is fitted to, not a skin.
fn obj(chassis: &str, model: &ChassisModel) -> String {
    use std::fmt::Write as _;
    let mut out = format!(
        "# {chassis}, detail level {NEAREST_DETAIL_LEVEL}, from mercs-remake\n\
         # archive model units, y up, facing +z; pivots are in parts.json\n"
    );
    let mut next = 1usize;
    let mut emit =
        |out: &mut String, name: &str, triangles: &[[mercs_assets::mesh::MeshVertex; 3]]| {
            let _ = writeln!(out, "o {name}");
            for triangle in triangles {
                for vertex in triangle {
                    let _ = writeln!(out, "v {} {} {}", vertex.x, vertex.y, vertex.z);
                }
            }
            for _ in triangles {
                let _ = writeln!(out, "f {} {} {}", next, next + 1, next + 2);
                next += 3;
            }
        };
    if model.part_nodes.len() == model.part_names.len() {
        for (index, name) in model.part_names.iter().enumerate() {
            let range = model.part_nodes[index].triangles.clone();
            emit(&mut out, name, &model.triangles[range]);
        }
    } else {
        emit(&mut out, chassis, &model.triangles);
    }
    out
}

pub(crate) fn write_png(
    path: &Path,
    width: u32,
    height: u32,
    pixels: &[[u8; 4]],
) -> Result<(), String> {
    write(path, &mercs_render::png::encode_rgba(width, height, pixels))
}

pub(crate) fn write(path: &Path, contents: &[u8]) -> Result<(), String> {
    std::fs::write(path, contents)
        .map_err(|error| format!("{} cannot be written: {error}", path.display()))
}

pub(crate) fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02X}")).collect()
}
