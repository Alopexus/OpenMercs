//! The world-block commands: export, the round trip, and the comparison
//! Blender's return is checked with. See [`crate::world_export`] for the file
//! they write.
//!
//! ```text
//! mercs-remake world-export <MW2.PRJ> <output-directory> (<block>... | --all) [--scene <scene>]
//! mercs-remake world-roundtrip <MW2.PRJ> <output-directory> [--per-group <n>] [--panel <pixels>]
//!     [--only <scene-substring>]
//! mercs-remake world-compare <exported.glb | directory> <returned.glb | directory> [--csv <file>]
//! ```
//!
//! A block is named by its `POLY` symbol (any case) or its geometry
//! identifier. Its images are bound through the registry of the first mission
//! scene that places it (the census's representative), or of `--scene`
//! (`random:<area>` for a random contract's area). The output folder must not
//! exist yet.
//!
//! **`world-roundtrip`** is the proof that the export loses nothing a mission
//! draws. For **every** block the census lists it exports the block, reads
//! the file back into the archive's mesh form, and then:
//!
//! - compares the two meshes field by field (vertices, faces, their order,
//!   chain keys, linkage), the images texel by texel, and the collision box
//!   and triangles against the ones measured from the archive;
//! - draws both through the mission's own CPU stage
//!   (`mercs_render::raster::draw_faces_reach`: `submit::Stage` over the
//!   software device) from four cameras — flat albedo three-quarter and plan,
//!   as the census draws; lit with back faces culled in perspective from the
//!   other side and orthographic from below — and counts the pixels whose RGB
//!   differs;
//! - draws a **control that must differ**: the read-back mesh moved by 2% of
//!   its size along `x`.
//!
//! It writes `roundtrip.csv` (every block), `summary.json`, and for
//! `--per-group` blocks of every group (default 4, spread through the group's
//! worklist order, the largest terrain sheet added) the exported `.glb` under
//! `glb/<group>/` and a sheet under `sheets/<group>/`: the original, the round
//! trip, their difference in magenta and the control's difference in orange.
//!
//! **`world-compare`** reads two files' triangles per node in archive units,
//! whatever wrote them, and compares them per face — by position and winding,
//! with their materials — never by vertex count, because Blender's exporter
//! splits vertices. With two folders it compares every `.glb` under the first
//! with the same path under the second. It fails unless every file matches.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::time::Instant;

use mercs_assets::face_images::ImageBindings;
use mercs_assets::mesh::Mesh;
use mercs_assets::mission_runtime as assembly;
use mercs_render::math::{Mat4, Vec3};
use mercs_render::raster::{self, Face, Framebuffer, Lighting, MAX_FACE_CORNERS, Reach};
use mercs_render::texture::{SkyAnimation, Texture};
use serde_json::{Value, json};

use crate::world_census::{self, BlockEntry, Census, GeometryCache, Role, file_safe};
use crate::world_census_render::{self as render, BACKGROUND, THREE_QUARTER};
use crate::world_census_run::{census_pass, scene_world};
use crate::world_export::{self, Collider, ExportImage, Source, flat_colour};

/// Run one of the world-block commands. `args` follows the command's name.
pub fn run(command: &str, args: Vec<String>) -> Result<(), String> {
    let mut positional = Vec::new();
    let mut scene = None;
    let mut all = false;
    let mut per_group = 4usize;
    let mut panel = 384u32;
    let mut only = None;
    let mut csv = None;
    let mut mended = false;
    let mut rest = args.into_iter();
    while let Some(arg) = rest.next() {
        let mut value = |flag: &str| rest.next().ok_or_else(|| format!("{flag} takes a value"));
        match arg.as_str() {
            "--scene" => scene = Some(value("--scene")?),
            "--all" => all = true,
            "--only" => only = Some(value("--only")?),
            "--csv" => csv = Some(PathBuf::from(value("--csv")?)),
            crate::buz1_mended::FLAG => mended = true,
            "--per-group" => {
                per_group = value("--per-group")?
                    .parse()
                    .map_err(|_| "--per-group takes a count".to_owned())?;
            }
            "--panel" => {
                panel = value("--panel")?
                    .parse()
                    .ok()
                    .filter(|&p| p >= 64)
                    .ok_or_else(|| "--panel takes a size of at least 64".to_owned())?;
            }
            _ => positional.push(arg),
        }
    }
    match (command, positional.as_slice()) {
        ("world-export", [archive, output, blocks @ ..]) if all || !blocks.is_empty() => {
            export_command(
                Path::new(archive),
                Path::new(output),
                blocks,
                all,
                scene.as_deref(),
                mended,
            )
        }
        ("world-roundtrip", [archive, output]) => roundtrip_command(
            Path::new(archive),
            Path::new(output),
            per_group,
            panel,
            only.as_deref(),
        ),
        ("world-compare", [a, b]) => compare_command(Path::new(a), Path::new(b), csv.as_deref()),
        _ => Err(crate::usage()),
    }
}

/// An exported file, the images it carries, and the image each surface word
/// binds among them.
type Exported = (Vec<u8>, Vec<ExportImage>, BTreeMap<u16, usize>);

/// A drawn sheet: its width, height and pixels.
type Sheet = (u32, u32, Vec<[u8; 4]>);

/// The archive, its worlds and the census over them.
struct Loaded {
    bytes: Vec<u8>,
    resources: BTreeMap<String, Vec<u8>>,
    census: Census,
    image_names: BTreeMap<u16, String>,
}

fn load(archive: &Path, only: Option<&str>) -> Result<Loaded, String> {
    let bytes = std::fs::read(archive)
        .map_err(|error| format!("{} is unreadable: {error}", archive.display()))?;
    let resources = assembly::bwd_resources(&bytes);
    let (census, _, _) = census_pass(&bytes, &resources, only)?;
    let image_names = world_census::image_names(&bytes);
    Ok(Loaded {
        bytes,
        resources,
        census,
        image_names,
    })
}

fn new_folder(output: &Path) -> Result<(), String> {
    if output.exists() {
        return Err(format!(
            "{} exists; the command writes into a new folder",
            output.display()
        ));
    }
    std::fs::create_dir_all(output)
        .map_err(|error| format!("{} cannot be created: {error}", output.display()))
}

fn write(path: &Path, contents: &[u8]) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|error| format!("{} cannot be created: {error}", parent.display()))?;
    }
    std::fs::write(path, contents)
        .map_err(|error| format!("{} cannot be written: {error}", path.display()))
}

/// The images a mesh's faces bind through `bindings`, once each, and the
/// image each surface word binds. A frame set that decodes to no texture the
/// renderer can take (`Texture::from_decoded`) binds nothing, as the census
/// draws it.
fn block_images(
    mesh: &Mesh,
    bindings: &ImageBindings,
    names: &BTreeMap<u16, String>,
) -> (Vec<ExportImage>, BTreeMap<u16, usize>) {
    let mut images = Vec::new();
    let mut by_slot: BTreeMap<usize, Option<usize>> = BTreeMap::new();
    let mut by_word = BTreeMap::new();
    for block in &mesh.blocks {
        for face in &block.faces {
            let Ok(slot) = bindings.resolve(face.surface_word) else {
                continue;
            };
            let index = *by_slot.entry(slot).or_insert_with(|| {
                let bound = &bindings.images()[slot];
                let texture = Texture::from_decoded(&bound.decoded)?;
                let pixels = &bound.decoded.image;
                images.push(ExportImage {
                    name: names
                        .get(&bound.image_id)
                        .cloned()
                        .unwrap_or_else(|| format!("cel-{}", bound.image_id)),
                    image_id: bound.image_id,
                    pixel_key: world_census::pixel_key(pixels.width, pixels.height, &pixels.pixels),
                    texture,
                });
                Some(images.len() - 1)
            });
            if let Some(index) = index {
                by_word.insert(face.surface_word, index);
            }
        }
    }
    (images, by_word)
}

/// What the census knows of a block, for the root's extras.
fn census_extras(block: &BlockEntry, label: &str, archive_sha256: &str) -> Value {
    json!({
        "scene": label,
        "role": block.role().as_str(),
        "kinds": block.kinds.iter().map(|(k, n)| (k.to_string(), json!(n))).collect::<serde_json::Map<_, _>>(),
        "collision": block.collision(),
        "build_scales": block.build_scales,
        "representative": block.representative,
        "scenes": block.scenes.len(),
        "random_areas": block.random_areas.len(),
        "instances": block.instances,
        "authored_placements": block.authored.len(),
        "archive_sha256": archive_sha256,
        "images": block.images.iter().map(|(id, image)| json!({
            "image_id": id,
            "cel": image.name,
            "keys": image.keys,
        })).collect::<Vec<_>>(),
    })
}

fn colliders(block: &BlockEntry) -> BTreeSet<Collider> {
    block
        .kinds
        .keys()
        .filter_map(|&kind| Collider::of_kind(kind))
        .collect()
}

/// A block's file name: `<id>-<name>`.
fn stem(block: &BlockEntry) -> String {
    format!("{}-{}", block.geometry_id, file_safe(&block.name))
}

/// Export one block bound through `world`'s registry.
fn export_one(
    loaded: &Loaded,
    block: &BlockEntry,
    mesh: &Mesh,
    bindings: &ImageBindings,
    label: &str,
    more: Option<&Value>,
) -> Result<Exported, String> {
    let (images, by_word) = block_images(mesh, bindings, &loaded.image_names);
    let mut extras = census_extras(block, label, &loaded.census.archive_sha256);
    if let (Some(Value::Object(more)), Some(map)) = (more, extras.as_object_mut()) {
        for (key, value) in more {
            map.insert(key.clone(), value.clone());
        }
    }
    let image_of = |word: u16| by_word.get(&word).copied();
    let bytes = world_export::export(&Source {
        name: &block.name,
        geometry_id: block.geometry_id,
        mesh,
        images: &images,
        image_of: &image_of,
        colliders: colliders(block),
        extras,
    })?;
    Ok((bytes, images, by_word))
}

/// The blocks a command names, by symbol or identifier.
fn named<'c>(census: &'c Census, names: &[String]) -> Result<Vec<&'c BlockEntry>, String> {
    names
        .iter()
        .map(|name| {
            census
                .blocks
                .values()
                .find(|b| {
                    b.name.eq_ignore_ascii_case(name)
                        || name.parse::<i16>().ok() == Some(b.geometry_id)
                })
                .ok_or_else(|| format!("no block placed in a world is named {name}"))
        })
        .collect()
}

fn export_command(
    archive: &Path,
    output: &Path,
    names: &[String],
    all: bool,
    scene: Option<&str>,
    mended: bool,
) -> Result<(), String> {
    let started = Instant::now();
    let loaded = load(archive, None)?;
    // `--buz1-mended`: buz1scn1's mesa as the mission draws it.
    let mended = if mended {
        crate::buz1_mended::sheets(&loaded.bytes, &loaded.resources)?
    } else {
        BTreeMap::new()
    };
    let blocks: Vec<&BlockEntry> = if all {
        loaded.census.blocks.values().collect()
    } else {
        named(&loaded.census, names)?
    };
    new_folder(output)?;
    let mut geometry = GeometryCache::new(&loaded.bytes);
    let mut by_label: BTreeMap<String, Vec<&BlockEntry>> = BTreeMap::new();
    for block in blocks {
        let label = scene
            .map(str::to_owned)
            .or_else(|| block.representative.as_ref().map(|r| r.0.clone()));
        by_label
            .entry(label.ok_or_else(|| format!("{} has no scene", block.name))?)
            .or_default()
            .push(block);
    }
    let mut listing = Vec::new();
    for (label, blocks) in by_label {
        let world = scene_world(
            &loaded.bytes,
            &loaded.resources,
            &label,
            &mut geometry,
            &loaded.image_names,
        );
        for block in blocks {
            let Some(mesh) = geometry.get(block.geometry_id).map(|g| g.mesh.clone()) else {
                return Err(format!("{} does not decode", block.name));
            };
            let shaped = mended.get(&block.name.to_ascii_uppercase());
            let mesh = shaped.map_or(mesh, |sheet| sheet.mesh.clone());
            let more = shaped.map(crate::buz1_mended::extras);
            let (bytes, images, _) = export_one(
                &loaded,
                block,
                &mesh,
                &world.bindings,
                &label,
                more.as_ref(),
            )?;
            let path = PathBuf::from(block.role().as_str()).join(format!("{}.glb", stem(block)));
            write(&output.join(&path), &bytes)?;
            listing.push(json!({
                "file": path.to_string_lossy().replace('\\', "/"),
                "geometry_id": block.geometry_id,
                "poly": block.name,
                "role": block.role().as_str(),
                "scene": label,
                "images": images.len(),
                "bytes": bytes.len(),
            }));
        }
    }
    let count = listing.len();
    write(
        &output.join("export.json"),
        serde_json::to_string_pretty(&json!({
            "archive_sha256": loaded.census.archive_sha256,
            "blocks": listing,
        }))
        .map_err(|e| e.to_string())?
        .as_bytes(),
    )?;
    println!(
        "world-export: {count} blocks into {} in {:.1} s",
        output.display(),
        started.elapsed().as_secs_f64()
    );
    Ok(())
}

/// One of the round trip's four cameras.
struct View {
    name: &'static str,
    toward: [f64; 3],
    up: [f64; 3],
    perspective: bool,
    lit: bool,
}

const VIEWS: [View; 4] = [
    View {
        name: "three-quarter, flat",
        toward: THREE_QUARTER,
        up: [0.0, 1.0, 0.0],
        perspective: false,
        lit: false,
    },
    View {
        name: "plan, flat",
        toward: [0.0, 1.0, 0.0],
        up: [0.0, 0.0, -1.0],
        perspective: false,
        lit: false,
    },
    View {
        name: "perspective from behind, lit, culled",
        toward: [-0.6, 0.45, -0.66],
        up: [0.0, 1.0, 0.0],
        perspective: true,
        lit: true,
    },
    View {
        name: "from below, lit, culled",
        toward: [0.25, -1.0, 0.3],
        up: [0.0, 0.0, 1.0],
        perspective: false,
        lit: true,
    },
];

fn normalised(v: [f64; 3]) -> [f64; 3] {
    let length = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2])
        .sqrt()
        .max(f64::MIN_POSITIVE);
    v.map(|c| c / length)
}

fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn vec3(v: [f64; 3]) -> Vec3 {
    Vec3::new(v[0] as f32, v[1] as f32, v[2] as f32)
}

/// A camera framing `points` (relative to the frame's centre), and its eye
/// for the back-face test.
fn camera(points: &[[f64; 3]], view: &View) -> (Mat4, Vec3) {
    let toward = normalised(view.toward);
    let forward = toward.map(|c| -c);
    let radius = points
        .iter()
        .map(|p| dot(*p, *p).sqrt())
        .fold(1.0f64, f64::max);
    if view.perspective {
        let distance = radius * 2.6;
        let eye = toward.map(|c| c * distance);
        let projection = Mat4::perspective(
            45f32.to_radians(),
            1.0,
            (distance - radius * 1.2) as f32,
            (distance + radius * 1.5) as f32,
        );
        let matrix = Mat4::look_along(vec3(eye), vec3(forward), vec3(view.up));
        return (projection.multiply(matrix), vec3(eye));
    }
    let right = normalised(cross(forward, view.up));
    let true_up = cross(right, forward);
    let (mut low, mut high) = ([f64::MAX; 2], [f64::MIN; 2]);
    for p in points {
        let (r, u) = (dot(*p, right), dot(*p, true_up));
        low = [low[0].min(r), low[1].min(u)];
        high = [high[0].max(r), high[1].max(u)];
    }
    let half = ((high[0] - low[0]).max(high[1] - low[1]) * 0.5).max(1.0) * 1.08;
    let offset = [(high[0] + low[0]) * 0.5, (high[1] + low[1]) * 0.5];
    let centre: [f64; 3] = std::array::from_fn(|i| right[i] * offset[0] + true_up[i] * offset[1]);
    let distance = radius * 2.0;
    let eye: [f64; 3] = std::array::from_fn(|i| centre[i] + toward[i] * distance);
    let matrix = Mat4::look_along(vec3(eye), vec3(forward), vec3(view.up));
    let projection = Mat4::orthographic(
        half as f32,
        half as f32,
        (radius * 0.5) as f32,
        (radius * 3.5) as f32,
    );
    (projection.multiply(matrix), vec3(eye))
}

/// A mesh's drawn faces as the stage takes them, about `centre`, moved
/// `shift` along `x` (the control).
fn faces_of(
    mesh: &Mesh,
    image_of: &dyn Fn(u16) -> Option<usize>,
    centre: [f64; 3],
    shift: f64,
) -> Vec<Face> {
    let mut out = Vec::new();
    for block in mesh.drawn_blocks(0.0) {
        for face in &block.faces {
            let corners = face.live_indices();
            if corners.len() < 3 || corners.iter().any(|&i| i as usize >= block.vertices.len()) {
                continue;
            }
            let mut drawn = Face {
                positions: [Vec3::new(0.0, 0.0, 0.0); MAX_FACE_CORNERS],
                texels: [[0.0; 2]; MAX_FACE_CORNERS],
                corners: corners.len().min(MAX_FACE_CORNERS),
                albedo: flat_colour(face.surface_word),
                image: image_of(face.surface_word),
                channel: face.biased_channel,
                texels_normalised: false,
                ground_light: false,
                depth_offset_steps: 0.0,
                damage_level: 0,
                outline: None,
                normal_corners: face.normal_corners,
                palette_word: None,
            };
            for (corner, &index) in corners.iter().take(MAX_FACE_CORNERS).enumerate() {
                let v = block.vertices[index as usize];
                drawn.positions[corner] = Vec3::new(
                    (f64::from(v.x) + shift - centre[0]) as f32,
                    (f64::from(v.y) - centre[1]) as f32,
                    (f64::from(v.z) - centre[2]) as f32,
                );
                drawn.texels[corner] = [f32::from(v.texel_u), f32::from(v.texel_v)];
            }
            out.push(drawn);
        }
    }
    out
}

fn draw(
    faces: &[Face],
    images: &[Texture],
    mvp: Mat4,
    eye: Vec3,
    view: &View,
    panel: u32,
) -> Vec<[u8; 4]> {
    let mut frame = Framebuffer::new(panel, panel);
    frame.clear(BACKGROUND);
    let (lighting, reach) = if view.lit {
        (
            Lighting::default(),
            Reach {
                eye: Some(eye),
                ..Reach::UNBOUNDED
            },
        )
    } else {
        (
            Lighting {
                ambient: 1.0,
                directional: 0.0,
                ..Lighting::default()
            },
            Reach::UNBOUNDED,
        )
    };
    raster::draw_faces_reach(
        &mut frame,
        mvp,
        faces,
        lighting,
        images,
        SkyAnimation::STILL,
        reach,
    );
    frame.colour
}

/// Pixels whose RGB differs.
fn differing(a: &[[u8; 4]], b: &[[u8; 4]]) -> usize {
    a.iter().zip(b).filter(|(x, y)| x[..3] != y[..3]).count() + a.len().abs_diff(b.len())
}

/// The difference drawn: `mark` where the RGB differs, the original dimmed
/// elsewhere.
fn difference(a: &[[u8; 4]], b: &[[u8; 4]], mark: [u8; 4]) -> Vec<[u8; 4]> {
    a.iter()
        .zip(b)
        .map(|(x, y)| {
            if x[..3] == y[..3] {
                [x[0] / 3 + 60, x[1] / 3 + 60, x[2] / 3 + 60, 255]
            } else {
                mark
            }
        })
        .collect()
}

/// One block's round trip.
#[derive(Debug, Clone, Default)]
struct Outcome {
    geometry_id: i16,
    name: String,
    role: &'static str,
    scene: String,
    blocks: usize,
    faces: usize,
    triangles: usize,
    images: usize,
    dropped_faces: usize,
    mesh: Option<String>,
    image_check: Option<String>,
    collision: Option<String>,
    differing: [usize; 4],
    control: [usize; 4],
    drawn_faces: usize,
    glb_bytes: usize,
}

impl Outcome {
    fn exact(&self) -> bool {
        self.mesh.is_none()
            && self.image_check.is_none()
            && self.collision.is_none()
            && self.differing.iter().all(|&d| d == 0)
    }

    /// Whether the control did what a control must: differ, wherever there
    /// is anything drawn.
    fn control_differs(&self) -> bool {
        self.drawn_faces == 0 || self.control.iter().sum::<usize>() > 0
    }
}

/// Export, read back, compare and draw one block. Returns the glb and, when
/// `sheet` is asked for, the comparison sheet.
#[allow(clippy::too_many_arguments)]
fn roundtrip_one(
    loaded: &Loaded,
    block: &BlockEntry,
    mesh: &Mesh,
    bindings: &ImageBindings,
    label: &str,
    panel: u32,
    sheet: bool,
) -> Result<(Outcome, Vec<u8>, Option<Sheet>), String> {
    let (bytes, images, by_word) = export_one(loaded, block, mesh, bindings, label, None)?;
    let imported = world_export::import(&bytes).map_err(|e| format!("{}: {e}", block.name))?;
    let kept = world_export::kept(mesh);
    let mut outcome = Outcome {
        geometry_id: block.geometry_id,
        name: block.name.clone(),
        role: block.role().as_str(),
        scene: label.to_owned(),
        blocks: mesh.blocks.len(),
        faces: mesh.blocks.iter().map(|b| b.faces.len()).sum(),
        triangles: mesh.triangle_count(),
        images: images.len(),
        dropped_faces: imported.dropped_faces,
        mesh: world_export::mesh_difference(&kept, &imported.mesh),
        glb_bytes: bytes.len(),
        ..Outcome::default()
    };
    if (
        imported.name.as_str(),
        imported.geometry_id,
        imported.extras["scene"].as_str(),
    ) != (block.name.as_str(), block.geometry_id, Some(label))
    {
        outcome.mesh = Some("the root's name, identifier or scene".to_owned());
    }
    // Every word binds, after the trip, an image equal to the one it bound.
    let mut problems = Vec::new();
    for (word, &index) in &by_word {
        match imported.image_of_word.get(word) {
            None => problems.push(format!("word {word:04x} lost its image")),
            Some(&slot) => {
                if let Some(d) =
                    world_export::texture_difference(&images[index].texture, &imported.images[slot])
                {
                    problems.push(format!("word {word:04x}: {d}"));
                }
            }
        }
    }
    if imported.image_of_word.len() != by_word.len() {
        problems.push("a word gained an image".to_owned());
    }
    outcome.image_check = (!problems.is_empty()).then(|| problems.join("; "));
    // The collision, against what the archive's own mesh measures.
    let wanted = colliders(block);
    let box_expected = (!wanted.is_empty())
        .then(|| world_export::drawn_box(mesh))
        .flatten();
    let triangles_expected = if wanted.contains(&Collider::SheetTriangles)
        || wanted.contains(&Collider::FaceTriangles)
    {
        world_export::drawn_triangles(mesh)
    } else {
        Vec::new()
    };
    let mut collision = Vec::new();
    if imported.collision_box != box_expected {
        collision.push(format!(
            "box {:?} against {:?}",
            imported.collision_box, box_expected
        ));
    }
    if imported.collision_triangles != triangles_expected {
        collision.push(format!(
            "{} triangles against {}",
            imported.collision_triangles.len(),
            triangles_expected.len()
        ));
    }
    outcome.collision = (!collision.is_empty()).then(|| collision.join("; "));

    // The drawing, framed on the original.
    let points: Vec<[f64; 3]> = mesh
        .drawn_blocks(0.0)
        .flat_map(|b| {
            b.vertices
                .iter()
                .map(|v| [f64::from(v.x), f64::from(v.y), f64::from(v.z)])
        })
        .collect();
    let Some(extent) = world_census::Extent::of(points.iter().copied()) else {
        return Ok((outcome, bytes, None));
    };
    let centre: [f64; 3] = std::array::from_fn(|i| (extent.min[i] + extent.max[i]) * 0.5);
    let relative: Vec<[f64; 3]> = points
        .iter()
        .map(|p| [p[0] - centre[0], p[1] - centre[1], p[2] - centre[2]])
        .collect();
    let size = (0..3)
        .map(|i| extent.max[i] - extent.min[i])
        .fold(0.0, f64::max);
    let original_images: Vec<Texture> = images.iter().map(|i| i.texture.clone()).collect();
    let original_of = |word: u16| by_word.get(&word).copied();
    let imported_of = |word: u16| imported.image_of_word.get(&word).copied();
    let original = faces_of(mesh, &original_of, centre, 0.0);
    let returned = faces_of(&imported.mesh, &imported_of, centre, 0.0);
    let moved = faces_of(&imported.mesh, &imported_of, centre, size * 0.02);
    outcome.drawn_faces = original.len();
    let mut rows: [Vec<Vec<[u8; 4]>>; 4] = Default::default();
    for (index, view) in VIEWS.iter().enumerate() {
        let (mvp, eye) = camera(&relative, view);
        let a = draw(&original, &original_images, mvp, eye, view, panel);
        let b = draw(&returned, &imported.images, mvp, eye, view, panel);
        let c = draw(&moved, &imported.images, mvp, eye, view, panel);
        outcome.differing[index] = differing(&a, &b);
        outcome.control[index] = differing(&a, &c);
        if sheet {
            rows[2].push(difference(&a, &b, [255, 0, 255, 255]));
            rows[3].push(difference(&a, &c, [255, 140, 0, 255]));
            rows[0].push(a);
            rows[1].push(b);
        }
    }
    let sheet = sheet.then(|| {
        let lines = vec![
            format!(
                "{}  -  {}  -  id {}  -  images bound in {}",
                block.name, outcome.role, block.geometry_id, label
            ),
            format!(
                "rows: archive / exported and read back / their RGB difference (magenta: {} px) / \
                 control moved 2% (orange: {} px)",
                outcome.differing.iter().sum::<usize>(),
                outcome.control.iter().sum::<usize>()
            ),
            format!(
                "columns: {}",
                VIEWS.iter().map(|v| v.name).collect::<Vec<_>>().join(" / ")
            ),
            format!(
                "mesh {}  images {}  collision {}  -  {} faces, {} triangles, {} blocks",
                outcome.mesh.as_deref().unwrap_or("equal"),
                outcome.image_check.as_deref().unwrap_or("equal"),
                outcome.collision.as_deref().unwrap_or("equal"),
                outcome.faces,
                outcome.triangles,
                outcome.blocks
            ),
        ];
        stack(&rows, panel, &lines)
    });
    Ok((outcome, bytes, sheet))
}

/// Rows of panels under one label strip.
fn stack(rows: &[Vec<Vec<[u8; 4]>>], panel: u32, lines: &[String]) -> (u32, u32, Vec<[u8; 4]>) {
    let (width, top, mut pixels) = render::sheet(&rows[0], panel, lines);
    for row in &rows[1..] {
        for y in 0..panel {
            for p in row {
                let from = (y * panel) as usize;
                pixels.extend_from_slice(&p[from..from + panel as usize]);
            }
        }
    }
    let height = top + panel * (rows.len() as u32 - 1);
    debug_assert_eq!(pixels.len(), (width * height) as usize);
    (width, height, pixels)
}

/// Which blocks of each group get a sheet and a glb: `per_group` spread
/// through the group in worklist order, and the largest terrain sheet.
fn sample(census: &Census, per_group: usize) -> BTreeSet<i16> {
    let mut all: Vec<&BlockEntry> = census.blocks.values().collect();
    world_census::sort_worklist(&mut all);
    let mut by_role: BTreeMap<Role, Vec<&BlockEntry>> = BTreeMap::new();
    for block in all {
        by_role.entry(block.role()).or_default().push(block);
    }
    let mut out = BTreeSet::new();
    for list in by_role.values() {
        let take = per_group.min(list.len());
        for i in 0..take {
            out.insert(list[i * list.len() / take].geometry_id);
        }
    }
    if let Some(largest) = census
        .blocks
        .values()
        .filter(|b| b.role() == Role::TerrainSheet && per_group > 0)
        .max_by(|a, b| {
            let across = |b: &BlockEntry| b.model_extent.map_or(0.0, |e| e.across_metres());
            across(a).total_cmp(&across(b))
        })
    {
        out.insert(largest.geometry_id);
    }
    out
}

fn csv_row(o: &Outcome) -> String {
    let field = |v: &Option<String>| world_census::csv_field(v.as_deref().unwrap_or("equal"));
    format!(
        "{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{}\n",
        o.geometry_id,
        world_census::csv_field(&o.name),
        o.role,
        world_census::csv_field(&o.scene),
        o.blocks,
        o.faces,
        o.triangles,
        o.images,
        o.dropped_faces,
        field(&o.mesh),
        field(&o.image_check),
        field(&o.collision),
        o.differing[0],
        o.differing[1],
        o.differing[2],
        o.differing[3],
        o.control.iter().sum::<usize>(),
        o.exact(),
        o.glb_bytes,
    )
}

fn roundtrip_command(
    archive: &Path,
    output: &Path,
    per_group: usize,
    panel: u32,
    only: Option<&str>,
) -> Result<(), String> {
    let started = Instant::now();
    let loaded = load(archive, only)?;
    new_folder(output)?;
    let chosen = sample(&loaded.census, per_group);
    let mut geometry = GeometryCache::new(&loaded.bytes);
    let mut by_label: BTreeMap<String, Vec<&BlockEntry>> = BTreeMap::new();
    for block in loaded.census.blocks.values() {
        if let Some((label, _)) = &block.representative {
            by_label.entry(label.clone()).or_default().push(block);
        }
    }
    let mut outcomes = Vec::new();
    for (label, blocks) in &by_label {
        let world = scene_world(
            &loaded.bytes,
            &loaded.resources,
            label,
            &mut geometry,
            &loaded.image_names,
        );
        for block in blocks {
            let Some(mesh) = geometry.get(block.geometry_id).map(|g| g.mesh.clone()) else {
                return Err(format!("{} does not decode", block.name));
            };
            let wanted = chosen.contains(&block.geometry_id);
            let (outcome, bytes, sheet) =
                roundtrip_one(&loaded, block, &mesh, &world.bindings, label, panel, wanted)?;
            if wanted {
                let role = block.role().as_str();
                write(
                    &output
                        .join("glb")
                        .join(role)
                        .join(format!("{}.glb", stem(block))),
                    &bytes,
                )?;
                if let Some((w, h, pixels)) = sheet {
                    let path = output
                        .join("sheets")
                        .join(role)
                        .join(format!("{}.png", stem(block)));
                    if let Some(parent) = path.parent() {
                        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
                    }
                    let flat: Vec<u8> = pixels.iter().flatten().copied().collect();
                    image::save_buffer(&path, &flat, w, h, image::ExtendedColorType::Rgba8)
                        .map_err(|e| format!("{} cannot be written: {e}", path.display()))?;
                }
            }
            if !outcome.exact() {
                println!(
                    "  {} ({}): mesh {:?} images {:?} collision {:?} differing {:?}",
                    outcome.name,
                    outcome.role,
                    outcome.mesh,
                    outcome.image_check,
                    outcome.collision,
                    outcome.differing
                );
            }
            outcomes.push(outcome);
        }
    }
    let mut csv = String::from(
        "geometry_id,poly,group,images_from,blocks,faces,triangles,images,dropped_faces,mesh,image_check,\
         collision,differing_three_quarter,differing_plan,differing_perspective_lit,differing_below_lit,\
         control_differing,exact,glb_bytes\n",
    );
    for o in &outcomes {
        csv.push_str(&csv_row(o));
    }
    write(&output.join("roundtrip.csv"), csv.as_bytes())?;
    let mut groups: BTreeMap<&str, Value> = BTreeMap::new();
    for role in Role::ALL {
        let of_role: Vec<&Outcome> = outcomes
            .iter()
            .filter(|o| o.role == role.as_str())
            .collect();
        if of_role.is_empty() {
            continue;
        }
        groups.insert(
            role.as_str(),
            json!({
                "blocks": of_role.len(),
                "exact": of_role.iter().filter(|o| o.exact()).count(),
                "controls_differing": of_role.iter().filter(|o| o.control_differs()).count(),
                "drawn_faces": of_role.iter().map(|o| o.drawn_faces).sum::<usize>(),
                "sampled": of_role.iter().filter(|o| chosen.contains(&o.geometry_id)).map(|o| &o.name).collect::<Vec<_>>(),
            }),
        );
    }
    let exact = outcomes.iter().filter(|o| o.exact()).count();
    let controls = outcomes.iter().filter(|o| o.control_differs()).count();
    let summary = json!({
        "archive_sha256": loaded.census.archive_sha256,
        "blocks": outcomes.len(),
        "exact": exact,
        "controls_differing": controls,
        "dropped_faces": outcomes.iter().map(|o| o.dropped_faces).sum::<usize>(),
        "panel": panel,
        "views": VIEWS.iter().map(|v| v.name).collect::<Vec<_>>(),
        "groups": groups,
        "not_round_tripped": loaded.census.unplaced_names,
    });
    write(
        &output.join("summary.json"),
        serde_json::to_string_pretty(&summary)
            .map_err(|e| e.to_string())?
            .as_bytes(),
    )?;
    for (role, group) in &groups {
        println!(
            "  {role:<14} {:>4} blocks, {:>4} exact, {:>4} controls differing",
            group["blocks"], group["exact"], group["controls_differing"]
        );
    }
    println!(
        "world-roundtrip: {exact} of {} blocks exact (mesh, images, collision, and every pixel of four views); \
         {controls} controls differ; {} sampled; {:.1} s",
        outcomes.len(),
        chosen.len(),
        started.elapsed().as_secs_f64()
    );
    if exact != outcomes.len() || controls != outcomes.len() {
        return Err("the round trip is not exact for every block".to_owned());
    }
    Ok(())
}

/// Whether the returned file still reads back, through
/// [`world_export::import`], to the exported one's mesh, images and
/// collision: more than the per-face check asks, and reported beside it.
/// A file an editor reshaped will not, and need not.
fn whole_block(exported: &[u8], returned: &[u8]) -> String {
    let (a, b) = match (
        world_export::import(exported),
        world_export::import(returned),
    ) {
        (Ok(a), Ok(b)) => (a, b),
        (Err(e), _) => return format!("the exported file does not read: {e}"),
        (_, Err(e)) => return format!("no ({e})"),
    };
    if let Some(d) = world_export::mesh_difference(&a.mesh, &b.mesh) {
        return format!("no ({d})");
    }
    if (a.collision_box, &a.collision_triangles) != (b.collision_box, &b.collision_triangles) {
        return "no (the collision)".to_owned();
    }
    for (word, &slot) in &a.image_of_word {
        let same = b
            .image_of_word
            .get(word)
            .and_then(|&other| b.images.get(other))
            .is_some_and(|other| {
                world_export::texture_difference(&a.images[slot], other).is_none()
            });
        if !same {
            return format!("no (the image of word {word:04x})");
        }
    }
    "yes, exactly".to_owned()
}

/// Every `.glb` under `root`, by its path relative to `root`.
fn glbs(root: &Path) -> Result<Vec<PathBuf>, String> {
    let mut out = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        for entry in std::fs::read_dir(&dir).map_err(|e| format!("{}: {e}", dir.display()))? {
            let path = entry.map_err(|e| e.to_string())?.path();
            if path.is_dir() {
                stack.push(path);
            } else if path
                .extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("glb"))
            {
                out.push(
                    path.strip_prefix(root)
                        .map_err(|e| e.to_string())?
                        .to_path_buf(),
                );
            }
        }
    }
    out.sort();
    Ok(out)
}

fn compare_command(a: &Path, b: &Path, csv: Option<&Path>) -> Result<(), String> {
    let pairs: Vec<(PathBuf, PathBuf, String)> = if a.is_dir() {
        glbs(a)?
            .into_iter()
            .map(|relative| {
                (
                    a.join(&relative),
                    b.join(&relative),
                    relative.to_string_lossy().replace('\\', "/"),
                )
            })
            .collect()
    } else {
        vec![(a.to_path_buf(), b.to_path_buf(), a.display().to_string())]
    };
    if pairs.is_empty() {
        return Err(format!("no .glb under {}", a.display()));
    }
    let mut rows = String::from(
        "file,nodes,triangles,missing,extra,missing_zero_area,material_changed,missing_nodes,extra_nodes,\
         identical,reads_back_as_the_archive_mesh\n",
    );
    let mut failed = 0;
    for (left, right, label) in &pairs {
        let read = |p: &Path| std::fs::read(p).map_err(|e| format!("{}: {e}", p.display()));
        let (comparison, whole) = match (read(left), read(right)) {
            (Ok(x), Ok(y)) => (world_export::compare(&x, &y)?, whole_block(&x, &y)),
            (_, Err(e)) | (Err(e), _) => {
                println!("{label}: {e}");
                failed += 1;
                continue;
            }
        };
        let identical = comparison.identical();
        failed += usize::from(!identical);
        println!(
            "{label}: {} nodes, {} triangles, {} missing ({} of zero area), {} extra, {} with another material{}; \
             as the archive's mesh: {whole}",
            comparison.nodes,
            comparison.triangles,
            comparison.missing,
            comparison.missing_degenerate,
            comparison.extra,
            comparison.material_changed,
            if identical { ", identical" } else { "" }
        );
        if !comparison.missing_nodes.is_empty() || !comparison.extra_nodes.is_empty() {
            println!(
                "  nodes missing {:?}, extra {:?}",
                comparison.missing_nodes, comparison.extra_nodes
            );
        }
        rows.push_str(&format!(
            "{},{},{},{},{},{},{},{},{},{},{}\n",
            world_census::csv_field(label),
            comparison.nodes,
            comparison.triangles,
            comparison.missing,
            comparison.extra,
            comparison.missing_degenerate,
            comparison.material_changed,
            world_census::csv_field(&comparison.missing_nodes.join(" ")),
            world_census::csv_field(&comparison.extra_nodes.join(" ")),
            identical,
            world_census::csv_field(&whole),
        ));
    }
    if let Some(csv) = csv {
        write(csv, rows.as_bytes())?;
    }
    println!(
        "world-compare: {} of {} files identical per face",
        pairs.len() - failed,
        pairs.len()
    );
    if failed > 0 {
        return Err(format!("{failed} files differ"));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_camera_holds_every_point() {
        let points = [
            [-50.0, -2.0, -900.0],
            [70.0, 30.0, 400.0],
            [0.0, 0.0, 0.0],
            [10.0, -40.0, 5.0],
        ];
        for view in &VIEWS {
            let (mvp, _) = camera(&points, view);
            for p in points {
                let [x, y, z, w] =
                    mvp.transform_point(Vec3::new(p[0] as f32, p[1] as f32, p[2] as f32));
                let (x, y, z) = (x / w, y / w, z / w);
                assert!(
                    w > 0.0 && x.abs() <= 1.0 && y.abs() <= 1.0 && (-1.0..=1.0).contains(&z),
                    "{}: {p:?} fell outside: {x} {y} {z}",
                    view.name
                );
            }
        }
    }

    #[test]
    fn differences_count_rgb_and_not_alpha() {
        let a = [[1, 2, 3, 255], [1, 2, 3, 255]];
        let b = [[1, 2, 3, 0], [1, 2, 4, 255]];
        assert_eq!(differing(&a, &b), 1);
        assert_eq!(difference(&a, &b, [9, 9, 9, 9])[1], [9, 9, 9, 9]);
    }

    #[test]
    fn rows_stack_under_one_label() {
        let panel = 4;
        let tile = |v: u8| vec![[v, v, v, 255]; 16];
        let rows = vec![vec![tile(1), tile(2)], vec![tile(3), tile(4)]];
        let (w, h, pixels) = stack(&rows, panel, &["x".to_owned()]);
        assert_eq!((w, h), (8, render::label_height(1) + 8));
        assert_eq!(pixels.len(), (w * h) as usize);
        assert_eq!(pixels[((h - 1) * w + 7) as usize], [4, 4, 4, 255]);
    }
}
