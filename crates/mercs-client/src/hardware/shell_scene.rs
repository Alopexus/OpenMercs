//! Authored environment packages and deterministic, independent animation clocks.
use super::super::Hardware;
use super::textures::{Material, Pixels};
use super::{CameraLight, Mesh, ResidentMesh, World, gpu_projection};
use mercs_render::math::{Mat4, Vec3};
use serde::Deserialize;
use std::{
    collections::BTreeMap,
    io::Read,
    path::{Path, PathBuf},
};

#[derive(Clone, Deserialize)]
pub struct Channel {
    pub file: String,
}
#[derive(Clone, Deserialize)]
pub struct Batch {
    pub id: String,
    /// The mesh's local axis-aligned box, `[min, max]`, where the authoring
    /// pipeline recorded one. Used to derive a sliding leaf's clip plane from
    /// its own closed pose. See `shell_navigation::clip_plane`.
    #[serde(default)]
    pub bounds: Option<[[f32; 3]; 2]>,
    pub mesh: String,
    pub channels: BTreeMap<String, Channel>,
    pub matrix: [[f32; 4]; 4],
    pub motion_target: Option<String>,
    pub casts_shadow: bool,
    pub glass: bool,
}
#[derive(Clone, Deserialize)]
pub struct Sample {
    pub matrix: Option<[[f32; 4]; 4]>,
    pub energy: Option<f32>,
    pub colour: Option<[f32; 3]>,
}
#[derive(Clone, Deserialize)]
pub struct Action {
    pub action: String,
    pub target: String,
    pub source: String,
    pub policy: String,
    pub duration_seconds: f64,
    pub default_active: bool,
    pub kind: String,
    pub samples: Vec<Sample>,
}
#[derive(Clone, Deserialize)]
pub struct Screen {
    pub clip: String,
    pub fit: String,
    pub duration_seconds: f64,
    pub frame_seconds: f64,
    pub aspect: Option<f32>,
}
#[derive(Clone, Deserialize)]
pub struct Flipbook {
    pub batch: String,
    pub frames: Vec<String>,
    pub frame_seconds: f64,
}
#[derive(Clone, Deserialize)]
pub struct Camera {
    pub position_m: [f32; 3],
    pub target_m: [f32; 3],
    pub view_matrix_rows: [[f32; 4]; 4],
    pub projection_matrix_rows: [[f32; 4]; 4],
}
#[derive(Clone, Deserialize)]
pub struct Cameras {
    #[serde(rename = "CAM_REFERENCE")]
    pub reference: Camera,
    #[serde(rename = "CAM_PREVIEW")]
    pub preview: Option<Camera>,
}
#[derive(Clone, Deserialize)]
pub struct Light {
    pub name: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub position: [f32; 3],
    pub direction: [f32; 3],
    pub colour: [f32; 3],
    pub energy: f32,
    pub cone_cos: Option<f32>,
    pub radius: Option<f32>,
}
/// **A change the client makes to one practical light for a frame**, on
/// top of what the package's own actions set: the MechBay's ambience
/// (`crate::shell_ambience`). The default changes nothing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LightTweak {
    /// Multiplies the light's energy.
    pub energy: f32,
    /// Replaces its colour.
    pub colour: Option<[f32; 3]>,
    /// The light's fitting: emission within this many metres of it is
    /// scaled by `emission`. Zero is no fitting.
    pub emitter: f32,
    pub emission: f32,
    /// The fitting's emission also follows the light's energy against its
    /// baseline, for lights the package animates.
    pub follow: bool,
}
impl Default for LightTweak {
    fn default() -> Self {
        Self {
            energy: 1.,
            colour: None,
            emitter: 0.,
            emission: 1.,
            follow: false,
        }
    }
}
/// **A light the client adds**, packed as the shader reads a practical: a
/// point light all round, with no baseline, so baked surfaces take all of it.
/// Its direction is only there to be normalisable; the cone of -1 ignores it.
pub fn point_light(position: [f32; 3], colour: [f32; 3], energy: f32, radius: f32) -> [f32; 20] {
    let mut out = [0.; 20];
    out[..3].copy_from_slice(&position);
    out[3] = radius;
    out[4..7].copy_from_slice(&[0., 0., -1.]);
    out[7] = -1.;
    out[8..11].copy_from_slice(&colour);
    out[11] = energy;
    out
}
impl Light {
    fn tweaked(&self, baseline: &Self, tweak: LightTweak) -> [f32; 20] {
        let mut out = self.packed(baseline);
        out[8..11].copy_from_slice(&tweak.colour.unwrap_or(self.colour));
        out[11] = self.energy * tweak.energy;
        out[17] = tweak.emitter;
        out[18] = tweak.emission
            * if tweak.follow {
                self.energy / baseline.energy.max(0.001)
            } else {
                1.
            };
        out
    }
    fn packed(&self, baseline: &Self) -> [f32; 20] {
        let mut out = [0.; 20];
        out[..3].copy_from_slice(&self.position);
        out[3] = self
            .radius
            .unwrap_or((self.energy.sqrt() * 0.8).clamp(4., 32.));
        out[4..7].copy_from_slice(&self.direction);
        out[7] = self
            .cone_cos
            .unwrap_or(if self.kind == "SPOT" { 0.7 } else { -1. });
        out[8..11].copy_from_slice(&self.colour);
        out[11] = self.energy;
        out[12..15].copy_from_slice(&baseline.colour);
        out[15] = baseline.energy;
        out[16] = if self.kind == "SUN" { 1. } else { 0. };
        out
    }
}
#[derive(Clone, Deserialize)]
pub struct Manifest {
    #[serde(default)]
    pub roster_stands: Vec<[f32; 3]>,
    pub version: u32,
    pub scene: String,
    pub batches: Vec<Batch>,
    pub actions: Vec<Action>,
    pub screens: Vec<Screen>,
    pub cameras: Cameras,
    pub lights: Vec<Light>,
    #[serde(default)]
    pub flipbooks: Vec<Flipbook>,
}
#[derive(Clone, Deserialize)]
pub struct Lighting {
    pub probe_mean: [f32; 3],
    pub probe: String,
    pub look: String,
    pub bloom_threshold: f32,
    pub bloom_strength: f32,
    pub fog_density: f32,
    pub exposure: f32,
}
pub fn row_matrix(a: [[f32; 4]; 4]) -> Mat4 {
    Mat4(
        a.into_iter()
            .flatten()
            .collect::<Vec<_>>()
            .try_into()
            .unwrap(),
    )
}
/// The byte limits of a room's half-float maps: a base, a light or emission
/// map, a flipbook's frame.
const BASE_HDR_LIMIT: u64 = 16 * 1024 * 1024;
const MAP_HDR_LIMIT: u64 = 128 * 1024 * 1024;
const FRAME_HDR_LIMIT: u64 = 8 * 1024 * 1024;

/// Whether a batch is a screen the shell writes its video into.
pub fn is_screen(id: &str) -> bool {
    id.starts_with("video-") || id.starts_with("screen-")
}

pub fn read_bounded(path: &Path, limit: u64) -> Result<Vec<u8>, String> {
    let mut b = Vec::new();
    std::fs::File::open(path)
        .map_err(|e| format!("{}: {e}", path.display()))?
        .take(limit + 1)
        .read_to_end(&mut b)
        .map_err(|e| e.to_string())?;
    if b.len() as u64 > limit {
        Err("asset exceeds byte limit".into())
    } else {
        Ok(b)
    }
}
pub fn asset_path(root: &Path, name: &str) -> Result<PathBuf, String> {
    if name.is_empty()
        || name.len() > 128
        || name.contains("..")
        || !name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b))
    {
        return Err("invalid asset filename".into());
    }
    let base = root.canonicalize().map_err(|e| e.to_string())?;
    let p = base.join(name).canonicalize().map_err(|e| e.to_string())?;
    if !p.starts_with(&base) {
        return Err("asset escapes package directory".into());
    }
    Ok(p)
}
fn image(root: &Path, name: &str, opaque: bool) -> Result<image::RgbaImage, String> {
    decoded(
        read_bounded(&asset_path(root, name)?, 64 * 1024 * 1024)?,
        opaque,
    )
}

/// **A room's 8-bit map as the device takes it**: its blocks from the ASTC
/// file beside it where the device takes ASTC and the file is this
/// source's (the android lane's phase D3, [`astc_pixels`]); else decoded,
/// made opaque and its levels made, as before.
pub fn map_pixels(root: &Path, name: &str, colour: bool) -> Result<Pixels, String> {
    use crate::hardware::compression::Loose;
    let path = asset_path(root, name)?;
    let bytes = read_bounded(&path, 64 * 1024 * 1024)?;
    let kind = if colour { Loose::Colour } else { Loose::Data };
    if let Some(pixels) = astc_pixels(&path, &bytes, kind) {
        return Ok(pixels);
    }
    Ok(Pixels::rgba(&decoded(bytes, true)?, colour))
}

/// **A room's half-float map as the device takes it** (`.rgba16f`): its
/// ASTC HDR blocks where the device takes them ([`astc_pixels`]), else read
/// and its levels made, as before.
pub fn hdr_pixels(root: &Path, name: &str, limit: u64) -> Result<Pixels, String> {
    use crate::hardware::compression::Loose;
    let path = asset_path(root, name)?;
    let bytes = read_bounded(&path, limit)?;
    if let Some(pixels) = astc_pixels(&path, &bytes, Loose::Hdr) {
        return Ok(pixels);
    }
    unpack_hdr(name, &bytes, limit)
}

/// Staged static light and emission maps may contain a zlib stream of the
/// original little-endian RGBA16F file. Check the ASTC digest against the
/// actual on-disk file first. Dynamic displays never enter this path.
fn unpack_hdr(name: &str, bytes: &[u8], limit: u64) -> Result<Pixels, String> {
    if name.ends_with(".rgba16fz") {
        let raw = miniz_oxide::inflate::decompress_to_vec_zlib_with_limit(bytes, limit as usize)
            .map_err(|_| "invalid or oversized compressed HDR map")?;
        Pixels::hdr(&raw)
    } else {
        Pixels::hdr(bytes)
    }
}

/// **A map's ASTC blocks from beside it** (D3): where the device takes
/// `kind` as ASTC (`compression::loose_astc`, never a desktop with BC), and
/// the `.astcz` file beside the map names exactly these source bytes, this
/// kind and a whole chain of a shape the device takes.
fn astc_pixels(
    path: &Path,
    source: &[u8],
    kind: crate::hardware::compression::Loose,
) -> Option<Pixels> {
    use crate::hardware::compression;
    if !compression::loose_astc(kind) {
        return None;
    }
    let (width, height, levels) = compression::loose_shape(path)?;
    let whole = 32 - width.max(height).max(1).leading_zeros();
    if width == 0
        || height == 0
        || width > 4096
        || height > 4096
        || width % 4 != 0
        || height % 4 != 0
        || levels != whole
    {
        return None;
    }
    let bytes = compression::read_loose(path, source, kind, (width, height, levels))?;
    Some(Pixels {
        width,
        height,
        levels,
        format: kind.format(),
        bytes,
    })
}

/// An image's bytes decoded, bounded, and made opaque where asked.
fn decoded(bytes: Vec<u8>, opaque: bool) -> Result<image::RgbaImage, String> {
    let mut reader = image::ImageReader::new(std::io::Cursor::new(bytes))
        .with_guessed_format()
        .map_err(|e| e.to_string())?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(4096);
    limits.max_image_height = Some(4096);
    limits.max_alloc = Some(128 * 1024 * 1024);
    reader.limits(limits);
    let mut image = reader.decode().map_err(|e| e.to_string())?.to_rgba8();
    if opaque {
        for p in image.pixels_mut() {
            p.0[3] = 255;
        }
    }
    Ok(image)
}
pub struct Package {
    pub manifest: Manifest,
    pub lighting: Lighting,
    pub meshes: Vec<(Mesh, Material)>,
    pub lut: image::RgbaImage,
    pub probe: Vec<u8>,
    pub flipbooks: Vec<Vec<Pixels>>,
}
impl Package {
    pub fn load(root: &Path) -> Result<Self, String> {
        Self::load_named(root, "scene.json")
    }
    pub fn load_roster(root: &Path) -> Result<Self, String> {
        Self::load_named(root, "scene-roster.json")
    }
    fn load_named(root: &Path, name: &str) -> Result<Self, String> {
        let manifest: Manifest =
            serde_json::from_slice(&read_bounded(&root.join(name), 16 * 1024 * 1024)?)
                .map_err(|e| e.to_string())?;
        if !manifest.roster_stands.is_empty()
            && (manifest.scene != "mechbay"
                || manifest.roster_stands
                    != [
                        [-30., 18., 0.],
                        [-10., 18., 0.],
                        [10., 18., 0.],
                        [30., 18., 0.],
                    ])
        {
            return Err("unsupported roster clearance layout".into());
        }
        if manifest.version != 2
            || !matches!(
                manifest.scene.as_str(),
                "dropship" | "mechbay" | "office" | "spaceport"
            )
            || manifest.batches.is_empty()
            || manifest.batches.len() > 64
            || manifest.actions.len() > 128
            || manifest.screens.len() > 8
            || manifest.flipbooks.len() > 8
            || manifest.lights.len() > 96
        {
            return Err("invalid shell manifest".into());
        }
        if !lights_valid(&manifest.lights) {
            return Err("invalid practical light".into());
        }
        for s in &manifest.screens {
            if !matches!(s.clip.as_str(), "ship" | "mbay" | "offlogo")
                || !matches!(s.fit.as_str(), "contain" | "stretch")
                || s.aspect
                    .is_some_and(|v| !v.is_finite() || !(0.05..=20.).contains(&v))
            {
                return Err("invalid local screen binding".into());
            }
        }
        for c in
            std::iter::once(&manifest.cameras.reference).chain(manifest.cameras.preview.as_ref())
        {
            if c.position_m
                .iter()
                .chain(&c.target_m)
                .chain(c.view_matrix_rows.iter().flatten())
                .chain(c.projection_matrix_rows.iter().flatten())
                .any(|v| !v.is_finite())
            {
                return Err("invalid authored camera".into());
            }
        }
        for a in &manifest.actions {
            if !a.duration_seconds.is_finite()
                || a.duration_seconds <= 0.
                || a.duration_seconds > 600.
                || a.samples.is_empty()
                || a.samples.len() > 10000
                || !matches!(a.policy.as_str(), "ambient_loop" | "one_shot_hold")
            {
                return Err("invalid action clock".into());
            }
            for sample in &a.samples {
                if sample
                    .matrix
                    .iter()
                    .flatten()
                    .flatten()
                    .any(|v| !v.is_finite())
                    || sample.energy.is_some_and(|v| !v.is_finite() || v < 0.)
                    || sample
                        .colour
                        .is_some_and(|c| c.iter().any(|v| !v.is_finite()))
                {
                    return Err("invalid action sample".into());
                }
            }
        }
        let lighting: Lighting =
            serde_json::from_slice(&read_bounded(&root.join("lighting.json"), 65536)?)
                .map_err(|e| e.to_string())?;
        if lighting
            .probe_mean
            .iter()
            .chain([
                &lighting.bloom_threshold,
                &lighting.bloom_strength,
                &lighting.fog_density,
                &lighting.exposure,
            ])
            .any(|v| !v.is_finite())
        {
            return Err("invalid lighting metadata".into());
        }
        let mut meshes = Vec::new();
        let mut budget = 0usize;
        let mut geometry_budget = 0usize;
        for b in &manifest.batches {
            if b.matrix.iter().flatten().any(|v| !v.is_finite()) {
                return Err("invalid batch matrix".into());
            }
            let mesh = Mesh::decode(&read_bounded(
                &asset_path(root, &b.mesh)?,
                160 * 1024 * 1024,
            )?)?;
            geometry_budget += mesh.vertices.len() * 52 + mesh.indices.len() * 4;
            if geometry_budget > 256 * 1024 * 1024 {
                return Err("scene geometry exceeds 256 MiB".into());
            }
            let channel = |key: &str| {
                b.channels
                    .get(key)
                    .map(|c| c.file.as_str())
                    .ok_or_else(|| format!("missing material channel {key}"))
            };
            let base_name = channel("base")?;
            // A screen's base takes its frames texel by texel as they play
            // (a flipbook's, or the shell's video), so it stays
            // uncompressed (D3).
            let written = is_screen(&b.id) || manifest.flipbooks.iter().any(|f| f.batch == b.id);
            let base = match (base_name.ends_with(".rgba16f"), written) {
                (true, false) => hdr_pixels(root, base_name, BASE_HDR_LIMIT)?,
                (true, true) => Pixels::hdr(&read_bounded(
                    &asset_path(root, base_name)?,
                    BASE_HDR_LIMIT,
                )?)?,
                (false, false) => map_pixels(root, base_name, true)?,
                (false, true) => Pixels::rgba(&image(root, base_name, true)?, true),
            };
            let material = Material {
                base,
                normal: map_pixels(root, channel("normal")?, false)?,
                orm: map_pixels(root, channel("orm")?, false)?,
                light: if let Some(c) = b.channels.get("light") {
                    hdr_pixels(root, &c.file, MAP_HDR_LIMIT)?
                } else {
                    Pixels::constant([0, 0, 0, 255], false)
                },
                emission: hdr_pixels(root, channel("emission")?, MAP_HDR_LIMIT)?,
                baked: b.channels.contains_key("light"),
                glass: b.glass,
                video: is_screen(&b.id),
            };
            budget += [
                &material.base,
                &material.normal,
                &material.orm,
                &material.light,
                &material.emission,
            ]
            .iter()
            .map(|p| p.bytes.len())
            .sum::<usize>();
            if budget > 1024 * 1024 * 1024 {
                return Err("scene material budget exceeds 1 GiB".into());
            }
            meshes.push((mesh, material));
        }
        let mut flipbooks = Vec::new();
        for f in &manifest.flipbooks {
            if f.frames.is_empty()
                || f.frames.len() > 120
                || !f.frame_seconds.is_finite()
                || f.frame_seconds < 0.01
                || f.frame_seconds > 1.
            {
                return Err("invalid screen flipbook".into());
            }
            let mut frames = Vec::new();
            for name in &f.frames {
                // Uncompressed: a frame is written into its screen's base
                // texel by texel as it plays (`Instance::update_pixels`).
                let p = Pixels::hdr(&read_bounded(&asset_path(root, name)?, FRAME_HDR_LIMIT)?)?;
                budget += p.bytes.len();
                if budget > 1024 * 1024 * 1024 {
                    return Err("scene texture budget exceeded".into());
                }
                frames.push(p);
            }
            flipbooks.push(frames);
        }
        // **Said where any map came as ASTC** (D3): how many, and the bytes
        // the room's maps take on the device.
        let maps: Vec<&Pixels> = meshes
            .iter()
            .flat_map(|(_, m)| [&m.base, &m.normal, &m.orm, &m.light, &m.emission])
            .collect();
        let astc = maps
            .iter()
            .filter(|p| matches!(p.format, wgpu::TextureFormat::Astc { .. }))
            .count();
        if astc > 0 {
            println!(
                "shell rooms: {}: {astc} of {} maps as ASTC from beside them, {} MiB of maps on the device",
                manifest.scene,
                maps.len(),
                maps.iter().map(|p| p.bytes.len()).sum::<usize>() >> 20
            );
        }
        let lut = image(root, &lighting.look, true)?;
        let probe = read_bounded(&asset_path(root, &lighting.probe)?, 16 * 1024 * 1024)?;
        Ok(Self {
            manifest,
            lighting,
            meshes,
            lut,
            probe,
            flipbooks,
        })
    }
}

/// Whether every practical light is finite and within the manifest's bounds.
fn lights_valid(lights: &[Light]) -> bool {
    lights.iter().all(|l| {
        !(l.position
            .iter()
            .chain(&l.direction)
            .chain(&l.colour)
            .chain([&l.energy])
            .any(|v| !v.is_finite())
            || l.energy < 0.
            || l.energy > 1_000_000.
            || l.radius
                .is_some_and(|v| !v.is_finite() || v <= 0. || v > 1000.)
            || l.cone_cos
                .is_some_and(|v| !v.is_finite() || !(-1. ..=1.).contains(&v)))
    })
}

/// **A room's light without its room** (the preview studio, ADR 0310): its
/// practical lights packed as the room packs them at rest, the direction
/// its sun travels (`None` without one), its lighting metadata, its display
/// transform and its reflection probe. Read from the same authored package
/// a room loads, its meshes and maps left unread.
pub struct RoomLight {
    pub lights: Vec<[f32; 20]>,
    pub sun: Option<[f32; 3]>,
    /// Where the room centres its sun's shadow for a chosen Mech (its
    /// preview camera's target, as [`Scene::camera`] takes it), `None`
    /// without a sun.
    pub shadow_centre: Option<[f32; 3]>,
    pub lighting: Lighting,
    pub lut: image::RgbaImage,
    pub probe: Vec<u8>,
}

impl RoomLight {
    pub fn load(root: &Path) -> Result<Self, String> {
        let manifest: Manifest =
            serde_json::from_slice(&read_bounded(&root.join("scene.json"), 16 * 1024 * 1024)?)
                .map_err(|e| e.to_string())?;
        if manifest.version != 2 || manifest.lights.len() > 96 || !lights_valid(&manifest.lights) {
            return Err("invalid shell manifest's lights".into());
        }
        let lighting: Lighting =
            serde_json::from_slice(&read_bounded(&root.join("lighting.json"), 65536)?)
                .map_err(|e| e.to_string())?;
        if lighting
            .probe_mean
            .iter()
            .chain([
                &lighting.bloom_threshold,
                &lighting.bloom_strength,
                &lighting.fog_density,
                &lighting.exposure,
            ])
            .any(|v| !v.is_finite())
        {
            return Err("invalid lighting metadata".into());
        }
        let sun = manifest
            .lights
            .iter()
            .find(|l| l.kind == "SUN")
            .map(|l| l.direction);
        let preview = manifest
            .cameras
            .preview
            .as_ref()
            .unwrap_or(&manifest.cameras.reference);
        Ok(Self {
            lights: manifest.lights.iter().map(|l| l.packed(l)).collect(),
            sun,
            shadow_centre: sun.map(|_| preview.target_m),
            lut: image(root, &lighting.look, true)?,
            probe: read_bounded(&asset_path(root, &lighting.probe)?, 16 * 1024 * 1024)?,
            lighting,
        })
    }
}

/// A room's shadow caster: its mesh and its batch's matrix (row-major).
pub type Caster = (Mesh, [[f32; 4]; 4]);

/// **The room's own shadow casters, without its maps** (the preview
/// studio's shadowed sun, ADR 0310): each batch a room draws into its cached
/// sun shadow (`Scene::upload`: casting, not glass, not a screen, and baked,
/// so `World::render`'s cached pass takes it), its mesh and its matrix.
pub fn room_casters(root: &Path) -> Result<Vec<Caster>, String> {
    let manifest: Manifest =
        serde_json::from_slice(&read_bounded(&root.join("scene.json"), 16 * 1024 * 1024)?)
            .map_err(|e| e.to_string())?;
    let mut casters = Vec::new();
    let mut budget = 0usize;
    for b in &manifest.batches {
        if !b.casts_shadow || b.glass || is_screen(&b.id) || !b.channels.contains_key("light") {
            continue;
        }
        if b.matrix.iter().flatten().any(|v| !v.is_finite()) {
            return Err("invalid batch matrix".into());
        }
        let mesh = Mesh::decode(&read_bounded(
            &asset_path(root, &b.mesh)?,
            160 * 1024 * 1024,
        )?)?;
        budget += mesh.vertices.len() * 52 + mesh.indices.len() * 4;
        if budget > 256 * 1024 * 1024 {
            return Err("scene geometry exceeds 256 MiB".into());
        }
        casters.push((mesh, b.matrix));
    }
    Ok(casters)
}

#[derive(Clone)]
pub struct Clock {
    pub started: f64,
    pub running: bool,
    pub hold: bool,
}
/// The interval the authoring pipeline bakes a sample at — about fourteen a
/// second. It is the source of the stepping [`Action::sample_at`] smooths
/// over: a door's whole slide is eleven of these.
pub const SAMPLE_SECONDS: f64 = 0.071;

impl Action {
    pub fn sample_index(&self, clock: &Clock, now: f64) -> Option<usize> {
        self.sample_at(clock, now).map(|(i, _, _)| i)
    }

    /// **Where this action is at `now`**: the two samples either side of it
    /// and how far between them, `0.0` at the first.
    ///
    /// The bake is about fourteen samples a second, and until 2026-09-20 the
    /// pose was snapped to the nearest one — so a door's slide was eleven
    /// discrete jumps however fast the client was drawing. The owner reported
    /// the doors as jagged; this is why.
    ///
    /// **A one-shot is also eased.** Every door in every room is baked with
    /// exactly constant velocity — each of `SDOORA`'s ten steps moves it
    /// 0.2756 — so it starts and stops dead, with no weight. Easing the
    /// *time* rather than the samples gives a sliding door its inertia
    /// without touching a single authored package, and it cannot double up
    /// with easing in the bake because there is none. Loops are left alone:
    /// a light cycle or a monitor is a continuous motion and would pulse.
    pub fn sample_at(&self, clock: &Clock, now: f64) -> Option<(usize, usize, f32)> {
        if !clock.running || self.samples.is_empty() {
            return None;
        }
        let last = self.samples.len() - 1;
        let elapsed = (now - clock.started).max(0.);
        let looping = self.policy == "ambient_loop";
        let t = if looping {
            elapsed.rem_euclid(self.duration_seconds)
        } else {
            elapsed.min(self.duration_seconds)
        };
        // **A loop runs on the sample grid; a one-shot runs on its
        // duration.** The bake sets `duration_seconds` to the sample count
        // times [`SAMPLE_SECONDS`], so a loop's position wraps naturally at
        // the end, while a one-shot's *span* is one interval shorter than its
        // duration — the last sample is held through the final slice. Mapping
        // a one-shot by duration lands it on its closing pose exactly when it
        // is due, which is also when the transition's fade is timed from.
        let position = if looping || self.duration_seconds <= 0. {
            t / SAMPLE_SECONDS
        } else {
            ease(t / self.duration_seconds) * last as f64
        };
        let i = (position.floor() as usize).min(last);
        let blend = (position - position.floor()) as f32;
        let j = if looping {
            (i + 1) % self.samples.len()
        } else {
            (i + 1).min(last)
        };
        Some((i, j, if j == i { 0. } else { blend }))
    }
}

/// Ease-in-out over `0..=1`: smoothstep.
///
/// A sliding door gathers and loses speed rather than starting and stopping
/// at full pace. This is the mildest curve that gives it that, and it is
/// symmetric, so a door closing is the mirror of one opening.
fn ease(t: f64) -> f64 {
    let t = t.clamp(0., 1.);
    t * t * (3. - 2. * t)
}

/// Blend two poses. The doors translate along one axis and never rotate
/// between samples, so component-wise is exact for them; for anything that
/// did rotate it is the usual small-angle approximation, and nothing in
/// these packages rotates within an action.
fn blend_matrix(a: [[f32; 4]; 4], b: [[f32; 4]; 4], f: f32) -> [[f32; 4]; 4] {
    let mut out = a;
    for r in 0..4 {
        for c in 0..4 {
            out[r][c] = a[r][c] + (b[r][c] - a[r][c]) * f;
        }
    }
    out
}
pub struct Scene {
    pub manifest: Manifest,
    pub lighting: Lighting,
    pub world: World,
    pub meshes: Vec<ResidentMesh>,
    pub clocks: Vec<Clock>,
    lights: Vec<Light>,
    flipbooks: Vec<Vec<Pixels>>,
    last_flipbooks: Vec<Option<usize>>,
    started: f64,
    last_samples: Vec<Option<usize>>,
    /// **Meshes this client fits into an authored room**, drawn beside its
    /// own but paired with no batch and driven by no action.
    ///
    /// Kept apart from [`Self::meshes`] deliberately: everything else in this
    /// file pairs a mesh with the batch at the same index, and an extra one
    /// in that list would break the pairing silently. There is one use, the
    /// pockets the shell's sliding doors need and the packages do not have.
    pub fitted: Vec<ResidentMesh>,
    /// Per practical light, in the manifest's order; missing ones are
    /// untouched. See [`LightTweak`].
    pub tweaks: Vec<LightTweak>,
    /// Lights the client adds after the package's, packed: the MechBay's
    /// welding arcs. See [`point_light`].
    pub extra_lights: Vec<[f32; 20]>,
    pub last_error: Option<String>,
}
impl Scene {
    pub fn upload(h: &Hardware, package: Package, now: f64) -> Result<Self, String> {
        let mut world = World::new(h)?;
        world.post.set_lut(h, &package.lut)?;
        world.set_probe(h, &package.probe)?;
        world.post.effects = [
            package.lighting.exposure,
            package.lighting.bloom_threshold,
            package.lighting.bloom_strength,
            0.,
        ];
        let mut meshes = Vec::new();
        for ((mesh, material), batch) in package.meshes.iter().zip(&package.manifest.batches) {
            let mut gpu = world.upload_material(h, mesh, material)?;
            gpu.casts_shadow = batch.casts_shadow && !material.glass && !material.video;
            gpu.pose(h, row_matrix(batch.matrix), None)?;
            meshes.push(gpu);
        }
        let clocks = package
            .manifest
            .actions
            .iter()
            .map(|a| Clock {
                started: now,
                running: a.default_active && a.policy == "ambient_loop",
                hold: a.policy == "one_shot_hold",
            })
            .collect();
        let count = package.manifest.actions.len();
        let lights = package.manifest.lights.clone();
        world.set_lights(h, &lights.iter().map(|l| l.packed(l)).collect::<Vec<_>>())?;
        Ok(Self {
            manifest: package.manifest,
            lighting: package.lighting,
            world,
            meshes,
            clocks,
            lights,
            last_flipbooks: vec![None; package.flipbooks.len()],
            flipbooks: package.flipbooks,
            started: now,
            last_samples: vec![None; count],
            fitted: Vec::new(),
            tweaks: Vec::new(),
            extra_lights: Vec::new(),
            last_error: None,
        })
    }
    pub fn trigger(&mut self, name: &str, now: f64) -> bool {
        let Some(i) = self
            .manifest
            .actions
            .iter()
            .position(|a| a.action == name || a.source.eq_ignore_ascii_case(name))
        else {
            return false;
        };
        let target = self.manifest.actions[i].target.clone();
        for (j, a) in self.manifest.actions.iter().enumerate() {
            if a.target == target {
                self.clocks[j].running = false;
            }
        }
        self.clocks[i] = Clock {
            started: now,
            running: true,
            hold: self.manifest.actions[i].policy == "one_shot_hold",
        };
        self.last_samples[i] = None;
        true
    }
    pub fn tick(&mut self, h: &Hardware, now: f64) {
        for (i, f) in self.manifest.flipbooks.iter().enumerate() {
            let frame =
                (((now - self.started).max(0.) / f.frame_seconds) as usize) % f.frames.len();
            if self.last_flipbooks[i] != Some(frame) {
                if let Some(b) = self.manifest.batches.iter().position(|b| b.id == f.batch) {
                    if let Err(e) = self.meshes[b].update_pixels(h, &self.flipbooks[i][frame]) {
                        self.last_error = Some(e);
                    }
                    self.last_flipbooks[i] = Some(frame);
                }
            }
        }

        for (i, a) in self.manifest.actions.iter().enumerate() {
            let Some((frame, next, blend)) = a.sample_at(&self.clocks[i], now) else {
                continue;
            };
            // A held one-shot that has reached its end blends nothing and
            // stays on its last sample, so the old skip still applies there
            // and a finished door costs nothing per frame.
            if blend == 0. && self.last_samples[i] == Some(frame) {
                continue;
            }
            self.last_samples[i] = Some(frame);
            if let Some(light) = self.lights.iter_mut().find(|l| l.name == a.target) {
                if let Some(energy) = a.samples[frame].energy {
                    let to = a.samples[next].energy.unwrap_or(energy);
                    light.energy = energy + (to - energy) * blend;
                }
                if let Some(colour) = a.samples[frame].colour {
                    let to = a.samples[next].colour.unwrap_or(colour);
                    light.colour = [
                        colour[0] + (to[0] - colour[0]) * blend,
                        colour[1] + (to[1] - colour[1]) * blend,
                        colour[2] + (to[2] - colour[2]) * blend,
                    ];
                }
            }
            if let Some(pose) = a.samples[frame].matrix {
                let pose = match a.samples[next].matrix {
                    Some(to) if blend > 0. => blend_matrix(pose, to, blend),
                    _ => pose,
                };
                for (batch, mesh) in self.manifest.batches.iter().zip(&self.meshes) {
                    if batch.motion_target.as_ref() == Some(&a.target) {
                        if let Err(e) = mesh.pose(h, row_matrix(pose), None) {
                            self.last_error = Some(e);
                        }
                    }
                }
            }
        }
        if let Err(e) = self.world.set_lights(
            h,
            &self
                .lights
                .iter()
                .zip(&self.manifest.lights)
                .enumerate()
                .map(|(i, (l, b))| l.tweaked(b, self.tweaks.get(i).copied().unwrap_or_default()))
                .chain(self.extra_lights.iter().copied())
                .collect::<Vec<_>>(),
        ) {
            self.last_error = Some(e);
        }
    }
    pub fn camera(&self, preview: bool) -> CameraLight {
        let c = if preview {
            self.manifest
                .cameras
                .preview
                .as_ref()
                .unwrap_or(&self.manifest.cameras.reference)
        } else {
            &self.manifest.cameras.reference
        };
        let point = if self.manifest.scene == "mechbay" {
            Vec3::new(-4., 8., 14.)
        } else {
            Vec3::new(c.position_m[0], c.position_m[1] + 2., c.position_m[2] + 2.)
        };
        let target = Vec3::new(c.target_m[0], c.target_m[1], c.target_m[2]);
        let point = self
            .manifest
            .lights
            .iter()
            .find(|l| l.kind == "SUN")
            .map_or(point, |l| {
                target.minus(Vec3::new(
                    l.direction[0] * 50.,
                    l.direction[1] * 50.,
                    l.direction[2] * 50.,
                ))
            });
        let direction = target.minus(point).normalised();
        CameraLight {
            view_projection: gpu_projection(row_matrix(c.projection_matrix_rows))
                .multiply(row_matrix(c.view_matrix_rows)),
            shadow_projection: gpu_projection(Mat4::orthographic(32., 32., 0.1, 150.))
                .multiply(Mat4::look_at(point, target, Vec3::new(0., 0., 1.))),
            eye: c.position_m,
            direction: [direction.x, direction.y, direction.z],
            key: [0., 0., 0.],
            ambience: [0.; 4],
            ambient: self
                .lighting
                .probe_mean
                .map(|v| (v * 0.3).clamp(0.015, 0.35)),
            fog_density: self.lighting.fog_density,
            shadows: true,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn action(policy: &str) -> Action {
        Action {
            action: "test".into(),
            target: "door".into(),
            source: "test.smk".into(),
            policy: policy.into(),
            duration_seconds: 0.213,
            default_active: true,
            kind: "transform".into(),
            samples: vec![
                Sample {
                    matrix: None,
                    energy: None,
                    colour: None
                };
                3
            ],
        }
    }
    #[test]
    fn independent_loop_and_one_shot_hold() {
        let c = Clock {
            started: 10.,
            running: true,
            hold: false,
        };
        let a = action("ambient_loop");
        assert_eq!(a.sample_index(&c, 10.15), Some(2));
        assert_eq!(a.sample_index(&c, 10.23), Some(0));
        let b = action("one_shot_hold");
        assert_eq!(b.sample_index(&c, 100.), Some(2));
    }
    /// **A one-shot is no longer snapped to a baked sample.** The bake is
    /// about fourteen a second and a door's whole slide is eleven of them, so
    /// snapping is what made the doors jagged.
    #[test]
    fn a_one_shot_blends_between_its_samples() {
        let c = Clock {
            started: 0.,
            running: true,
            hold: true,
        };
        let a = action("one_shot_hold");
        // Three samples, so the span is two. Half way along, smoothstep
        // leaves progress at a half and the pose sits on the middle sample.
        let (i, _, f) = a.sample_at(&c, 0.213 / 2.).expect("running");
        assert_eq!(i, 1, "the middle sample");
        assert!(f.abs() < 1e-5, "landing on it exactly, with no blend: {f}");
        // A quarter of the way, it is between the first two and **behind**
        // where a constant speed would put it, which is the ease-in.
        let (i, j, f) = a.sample_at(&c, 0.213 / 4.).expect("running");
        assert_eq!((i, j), (0, 1));
        assert!(f > 0. && f < 0.5, "eased in, not linear: {f}");
    }

    /// The ease is symmetric, so a door closing mirrors one opening, and it
    /// still reaches both ends exactly.
    #[test]
    fn the_ease_is_symmetric_and_reaches_both_ends() {
        assert!((ease(0.) - 0.).abs() < 1e-9);
        assert!((ease(1.) - 1.).abs() < 1e-9);
        assert!((ease(0.5) - 0.5).abs() < 1e-9);
        for t in [0.1, 0.25, 0.4] {
            assert!(
                (ease(t) + ease(1. - t) - 1.).abs() < 1e-9,
                "ease({t}) and ease({}) should mirror",
                1. - t
            );
            assert!(ease(t) < t, "the first half is slower than constant");
        }
    }

    /// A finished one-shot rests on its last sample with nothing to blend, so
    /// the per-frame skip still applies and a held door costs nothing.
    #[test]
    fn a_finished_one_shot_rests_and_costs_nothing() {
        let c = Clock {
            started: 0.,
            running: true,
            hold: true,
        };
        let a = action("one_shot_hold");
        let (i, j, f) = a.sample_at(&c, 100.).expect("held");
        assert_eq!((i, j), (2, 2), "the last sample");
        assert_eq!(f, 0., "and no blend, so the draw skips it");
    }

    /// A loop is interpolated too — the light cycles are baked at the same
    /// fourteen a second — and wraps from its last sample to its first.
    #[test]
    fn a_loop_blends_and_wraps() {
        let c = Clock {
            started: 0.,
            running: true,
            hold: false,
        };
        let a = action("ambient_loop");
        let (i, j, _) = a.sample_at(&c, 0.071 * 2.5).expect("running");
        assert_eq!((i, j), (2, 0), "the last sample wraps to the first");
        // A loop is not eased: a light cycle would pulse.
        let (i, _, f) = a.sample_at(&c, 0.071 * 0.5).expect("running");
        assert_eq!(i, 0);
        assert!((f - 0.5).abs() < 1e-5, "constant speed through a loop: {f}");
    }

    #[test]
    fn filenames_cannot_escape_package() {
        for name in ["../a", "C:\\x", "https://x", "x/y", "..", "a:b"] {
            assert!(asset_path(Path::new("."), name).is_err());
        }
    }
}

/// **The rooms' maps baked as ASTC** (the android lane's phase D3): a
/// desktop tool, as `shader_dump` is; the rooms' `.astcz` files are not
/// committed (their sources are 1.4 GB in the tree), and ship beside the
/// maps in a build for a device without BC.
#[cfg(test)]
mod room_astc {
    use super::*;
    use crate::hardware::compression::Loose;
    #[cfg(feature = "instruments")]
    use crate::hardware::compression::{self, Astcenc};

    /// The kind a batch's channel bakes as, or `None` for one that stays as
    /// it is (a screen's base takes its frames texel by texel).
    fn kind_of(channel: &str, file: &str, written: bool) -> Option<Loose> {
        match channel {
            "base" if written => None,
            "base" if file.ends_with(".rgba16f") => Some(Loose::Hdr),
            "base" => Some(Loose::Colour),
            "normal" | "orm" => Some(Loose::Data),
            "light" | "emission" => Some(Loose::Hdr),
            _ => None,
        }
    }

    /// CPU-only package reads. The second pass may reuse the OS file cache.
    /// A first read here does not imply a cold system cache.
    #[test]
    #[ignore = "loads all five room packages twice from an explicit MERCS_SHELL_ASSETS"]
    fn measure_shell_package_reads() {
        let root =
            PathBuf::from(std::env::var_os("MERCS_SHELL_ASSETS").expect("explicit room root"));
        for (name, roster) in [
            ("spaceport", false),
            ("office", false),
            ("mechbay", false),
            ("mechbay", true),
            ("dropship", false),
        ] {
            let path = root.join(name).join("runtime");
            for pass in 1..=2 {
                let started = std::time::Instant::now();
                let room = if roster {
                    Package::load_roster(&path)
                } else {
                    Package::load(&path)
                }
                .unwrap_or_else(|error| panic!("{name} roster={roster}: {error}"));
                let elapsed = started.elapsed();
                assert_eq!(room.manifest.scene, name);
                assert_eq!(!room.manifest.roster_stands.is_empty(), roster);
                assert_eq!(room.meshes.len(), room.manifest.batches.len());
                let mip_bytes: usize = room
                    .meshes
                    .iter()
                    .flat_map(|(_, m)| [&m.base, &m.normal, &m.orm, &m.light, &m.emission])
                    .map(|p| p.bytes.len())
                    .sum();
                let galleries = room.manifest.batches.iter().any(|b| b.id == "galleries");
                println!(
                    "room={name} roster={roster} galleries={galleries} pass={pass} cpu_read_us={} mip_bytes={mip_bytes}",
                    elapsed.as_micros()
                );
            }
        }
    }

    #[test]
    fn packed_light_matches_all_raw_mips_and_is_bounded() {
        let mut raw = Vec::from([2, 0, 0, 0, 2, 0, 0, 0]);
        for value in [0_u16, 0x3800, 0x3c00, 0x4c00] {
            raw.extend(value.to_le_bytes().repeat(4));
        }
        let packed = miniz_oxide::deflate::compress_to_vec_zlib(&raw, 3);
        let decode = |bytes: &[u8], limit| unpack_hdr("light.rgba16fz", bytes, limit);
        let plain = unpack_hdr("light.rgba16f", &raw, MAP_HDR_LIMIT).unwrap();
        let expanded = decode(&packed, raw.len() as u64).unwrap();
        assert_eq!(expanded.levels, 2);
        assert_eq!(expanded.bytes, plain.bytes);
        assert!(decode(&packed, raw.len() as u64 - 1).is_err());
        assert!(decode(&packed[..packed.len() - 2], MAP_HDR_LIMIT).is_err());
        raw[9] = 0x7c;
        assert!(
            decode(
                &miniz_oxide::deflate::compress_to_vec_zlib(&raw, 3),
                MAP_HDR_LIMIT
            )
            .is_err()
        );
    }

    #[test]
    fn a_channel_bakes_as_its_loader_reads_it() {
        assert_eq!(kind_of("base", "a.png", false), Some(Loose::Colour));
        assert_eq!(kind_of("base", "a.rgba16f", false), Some(Loose::Hdr));
        assert_eq!(kind_of("base", "a.png", true), None);
        assert_eq!(kind_of("normal", "a.png", false), Some(Loose::Data));
        assert_eq!(kind_of("light", "a.rgba16f", false), Some(Loose::Hdr));
        assert_eq!(kind_of("other", "a.png", false), None);
        assert!(is_screen("video-office") && is_screen("screen-1") && !is_screen("desk"));
    }

    /// `MERCS_ROOMS_ASTC_OUT=<folder>` (`<room>/runtime/<map>.astcz` under
    /// it), `MERCS_ASTCENC=<astcenc>`, `MERCS_ROOMS_ROOT=<shell-environments>`
    /// (the tree's by default): every room's batch maps, each made as the
    /// loader makes it (`map_pixels`, `hdr_pixels`), baked and read back.
    #[cfg(feature = "instruments")]
    #[test]
    #[ignore = "writes files: MERCS_ROOMS_ASTC_OUT=<folder>, MERCS_ASTCENC=<astcenc>"]
    fn room_astc_bake() {
        // A tool run: skipped, not failed, unless both are named (the
        // archive suites run every ignored test).
        let (Some(out), Some(exe)) = (
            std::env::var_os("MERCS_ROOMS_ASTC_OUT").map(PathBuf::from),
            std::env::var_os("MERCS_ASTCENC").map(PathBuf::from),
        ) else {
            eprintln!("MERCS_ROOMS_ASTC_OUT and MERCS_ASTCENC not both set; skipped");
            return;
        };
        let encoder = Astcenc::at(&exe).expect("astcenc runs");
        let rooms = std::env::var_os("MERCS_ROOMS_ROOT").map_or_else(
            || Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/shell-environments"),
            PathBuf::from,
        );
        let threads = std::thread::available_parallelism().map_or(1, usize::from);
        println!("room astc: {} ({})", encoder.version, encoder.sha256);
        let (mut baked, mut kept, mut skipped, mut bytes_in, mut bytes_out) = (0, 0, 0, 0u64, 0u64);
        for room in ["dropship", "mechbay", "office", "spaceport"] {
            let root = rooms.join(room).join("runtime");
            let mut seen = std::collections::BTreeSet::new();
            for name in ["scene.json", "scene-roster.json"] {
                let Ok(text) = std::fs::read(root.join(name)) else {
                    continue;
                };
                let manifest: Manifest = serde_json::from_slice(&text).expect("the manifest");
                for b in &manifest.batches {
                    let written =
                        is_screen(&b.id) || manifest.flipbooks.iter().any(|f| f.batch == b.id);
                    for (channel, c) in &b.channels {
                        let Some(kind) = kind_of(channel, &c.file, written) else {
                            continue;
                        };
                        if !seen.insert(c.file.clone()) {
                            continue;
                        }
                        let source_path = asset_path(&root, &c.file).expect("the map");
                        let source = std::fs::read(&source_path).expect("the map's bytes");
                        let pixels = match kind {
                            Loose::Hdr => {
                                unpack_hdr(&c.file, &source, MAP_HDR_LIMIT).expect("an HDR map")
                            }
                            _ => Pixels::rgba(
                                &decoded(source.clone(), true).expect("an image"),
                                kind == Loose::Colour,
                            ),
                        };
                        let shape = (pixels.width, pixels.height, pixels.levels);
                        if pixels.width % 4 != 0 || pixels.height % 4 != 0 {
                            println!(
                                "room astc: {room}/{}: {}x{}, not whole blocks; left",
                                c.file, shape.0, shape.1
                            );
                            skipped += 1;
                            continue;
                        }
                        let file = out
                            .join(room)
                            .join("runtime")
                            .join(format!("{}.astcz", c.file));
                        bytes_in += pixels.bytes.len() as u64;
                        if compression::read_loose_at(&file, &source, kind, shape).is_some() {
                            kept += 1;
                            bytes_out += std::fs::metadata(&file).map_or(0, |m| m.len());
                            continue;
                        }
                        let started = std::time::Instant::now();
                        let written = compression::bake_loose(
                            &file,
                            &source,
                            kind,
                            shape,
                            &pixels.bytes,
                            threads,
                            &encoder,
                        )
                        .unwrap_or_else(|e| panic!("{room}/{}: {e}", c.file));
                        assert!(
                            compression::read_loose_at(&file, &source, kind, shape).is_some(),
                            "{room}/{} reads back",
                            c.file
                        );
                        baked += 1;
                        bytes_out += written;
                        println!(
                            "room astc: {room}/{} {kind:?} {}x{}: {} -> {written} bytes in {:.1} s",
                            c.file,
                            shape.0,
                            shape.1,
                            pixels.bytes.len(),
                            started.elapsed().as_secs_f64()
                        );
                    }
                }
            }
        }
        println!(
            "room astc: {baked} baked, {kept} kept, {skipped} left; {bytes_in} bytes on the device uncompressed, {bytes_out} in the files"
        );
    }
}
