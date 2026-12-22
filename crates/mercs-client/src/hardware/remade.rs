//! **The remade Mechs' mission pipeline** (ADR 0043, build order step 4): a
//! model the device holds, drawn in the world's own render pass against its
//! own depth buffer, in submission order.
//!
//! The first mission pass that is not flat-shaded, under the conditions ADR
//! 0022 set and ADR 0043 carried over: every other pass keeps its fans and
//! `VertexShading::Flat`, `Face` does not grow, the geometry is its own
//! vertex buffer uploaded once per chassis, and the software device never
//! sees it (`Device::holds_resident` is false there, and the caller hands it
//! the archive's faces).
//!
//! **What is uploaded once**: each chassis's rest pose, one vertex a corner
//! carrying its part's slot, and its seven maps, at 1024² unless the caller
//! asks for full size (section 12); the team insignia and the company crest,
//! linear and premultiplied; the digit strip; the mission's cloud sheet.
//! **What is written each frame**: one block of the frame's terms, and per
//! Mech its parts' placements about the eye and its livery's constants.
//!
//! Self-contained within the device: the client's examples include
//! `hardware.rs` by path, so nothing here reaches past it for more than
//! `mercs_render` and the shell's texture helper.
#![allow(dead_code)] // the examples include `hardware.rs` by path and draw no mission
use super::shell_world::textures::{Pixels, encode_half};
use super::{Command, DEPTH_FORMAT, FRAME_FORMAT, Hardware, block_on, shadow_map};
use crate::hardware::pipeline_cache::CachedPipelines as _;
use mercs_render::device::{ResidentDraw, ResidentFrame};
use mercs_render::shadow::TERMS_FLOATS;
use std::num::NonZeroU64;
use wgpu::util::DeviceExt;

/// The shader, with a double-braced hole for each of `crate::remake`'s
/// constants; [`Upload::constants`] fills them.
pub const SHADER_TEMPLATE: &str =
    concat!(include_str!("remade.wgsl"), include_str!("fog_layer.wgsl"));
/// **The archive Mechs' paint by projection** (ADR 0265, a trial): the
/// fragment stage `fs_archive`, appended to the shader's text only where an
/// upload names a model it draws ([`Upload::archive`]).
pub const ARCHIVE_PAINT: &str = include_str!("archive_paint.wgsl");
/// **The blend** (ADR 0265's amendment, `MERCS_ARCHIVE_PAINT=blend`): its own
/// vertex and fragment stages, appended after [`ARCHIVE_PAINT`] with its
/// tune's constant `AB_TUNE` only under that word.
pub const ARCHIVE_BLEND: &str = include_str!("archive_blend.wgsl");
/// The most parts a model may have: the shader's `Draw::parts` holds three
/// rows for each.
pub const MAX_PARTS: usize = 32;
/// The livery's constants a draw carries after its parts: `Draw` from `base`
/// to `tint`, in vec4s.
pub const LIVERY: usize = 18;
/// Everything a draw carries after its parts: the livery, then the battle
/// wear's two vec4s and the hull's one, then the Mech's own light's
/// (ADR 0233, `mech_glow::row`), which the shader reads only where a lever
/// is on (`mech_glow::patched`); then its gun barrels' ([`BARRELS`]).
pub const CONSTANTS: usize = LIVERY + 9;
/// The Mech's own light's row ([`CONSTANTS`]).
pub const GLOW: usize = LIVERY + 3;
/// **The gun barrels' rows** (`crate::barrels`; [`CONSTANTS`]): each
/// barrel's heat, then each one's tip at rest in the vertex space, `w` 1
/// where there is one.
pub const BARRELS: usize = GLOW + 1;
/// A vertex's part word: the slot in its low byte, this bit on the glass,
/// and the part's section from [`SECTION_SHIFT`] (`0xFF` for none).
pub const GLASS: u32 = 0x100;
pub const SECTION_SHIFT: u32 = 16;
/// The most point lights one frame hands the shader.
const MAX_LIGHTS: usize = 32;
/// The shader's `Frame` and `Draw`, in bytes, and the slots each takes in
/// the uniform buffer, at the dynamic-offset alignment.
const FRAME_SIZE: u64 = 80
    + 64
    + 10 * 16
    + 2 * MAX_LIGHTS as u64 * 16
    + super::lamp_light::TERMS_BYTES
    + mercs_render::shadow::TERMS_BYTES
    + mercs_render::fog_layer::TERMS_BYTES;
const FRAME_SLOT: u64 = FRAME_SIZE.div_ceil(256) * 256;
const DRAW_SIZE: u64 = (3 * MAX_PARTS as u64 + CONSTANTS as u64) * 16;
const DRAW_SLOT: u64 = DRAW_SIZE.div_ceil(256) * 256;
/// The atlas's side in a mission unless full size is asked for.
pub const MISSION_ATLAS: u32 = 1024;

/// One corner of a model's rest pose, as the vertex buffer holds it.
#[derive(Clone, Copy, Debug)]
pub struct Vertex {
    pub position: [f32; 3],
    pub normal: [f32; 3],
    pub uv: [f32; 2],
    /// The part's slot, `| GLASS` on the windscreen.
    pub part: u32,
}
const STRIDE: u64 = 36;
const ATTRIBUTES: [wgpu::VertexAttribute; 4] = wgpu::vertex_attr_array![
    0 => Float32x3, 1 => Float32x3, 2 => Float32x2, 3 => Uint32
];
/// **The caster's corners** (ADR 0148): a place and the part's slot.
const CASTER_STRIDE: u64 = 16;
const CASTER_ATTRIBUTES: [wgpu::VertexAttribute; 2] = wgpu::vertex_attr_array![
    0 => Float32x3, 3 => Uint32
];

/// **`MERCS_REMADE_CASTER=welded|full`** (ADR 0148): the Mechs cast into
/// the shadow map from their corners welded where they share a place and a
/// part, a place alone each ([`caster_mesh`], the default), or from the
/// model's own corners through `vs_main` (`full`, the control). The same
/// triangles either way; welded, the vertex stage runs about a third as
/// often, the model's corners being one a triangle's corner.
pub const CASTER_LEVER: &str = "MERCS_REMADE_CASTER";

/// Whether [`CASTER_LEVER`] leaves the welded caster.
fn caster_welded() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| {
        !std::env::var(CASTER_LEVER).is_ok_and(|v| v.trim().eq_ignore_ascii_case("full"))
    })
}

/// **`MERCS_REMADE_CASTER=none`**, for measuring (the Mali lane's second
/// session): the remade Mechs draw nothing into the shadow map, so a timed
/// flight says what their casters cost there. **Not a setting**: no Mech
/// then casts a shadow.
fn caster_none() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| {
        std::env::var(CASTER_LEVER).is_ok_and(|v| v.trim().eq_ignore_ascii_case("none"))
    })
}

/// **`MERCS_REMADE_WELD=on`** (ADR 0223): a remade Mech's corners held once
/// where its triangles can share them ([`welded`]). The packages are
/// exported flat-shaded, a normal a triangle's corner, so a model holds
/// nearly three corners a triangle (the Catapult 118,885 for 40,012
/// triangles) and the vertex stage runs once for each. Welded, a flat
/// triangle's normal is its own plane's, found in the fragment stage, and
/// its corners are shared by place and texels (about 30,000). Off, the
/// default: the model's own corners, as before, and the shader's text as it
/// was.
pub const WELD_LEVER: &str = "MERCS_REMADE_WELD";

/// Whether a [`WELD_LEVER`] word asks for the weld.
#[must_use]
pub fn weld_from(word: Option<&str>) -> bool {
    word.is_some_and(|w| matches!(w.trim().to_ascii_lowercase().as_str(), "on" | "1"))
}

fn weld_on() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| weld_from(std::env::var(WELD_LEVER).ok().as_deref()))
}

/// The cosine a flat triangle's stored normal keeps to its own plane's: one
/// degree.
const FLAT_COSINE: f64 = 0.999_85;

/// **A model's corners welded** ([`WELD_LEVER`]): its triangles in their
/// order over corners held once.
///
/// - **A flat triangle** carries one normal at its three corners (to a ten
///   thousandth a component) and that normal is its own plane's to within a
///   degree. Its corners give the normal up (zero: the fragment stage takes
///   the plane, the shader's `welded_geometry`), so two flat triangles that
///   meet share their corners whatever their planes. Where its winding ran
///   against its normal, two of its corners change places, so every flat
///   triangle's winding says which way it faces.
/// - **Any other** keeps its corners' normals, and shares a corner only
///   with one that has the same.
///
/// Corners are one where their place, normal, texels and part word are the
/// same to the bit.
#[must_use]
pub fn welded(vertices: &[Vertex], indices: &[u32]) -> (Vec<Vertex>, Vec<u32>) {
    type Key = ([u32; 3], [u32; 3], [u32; 2], u32);
    let mut seen: std::collections::HashMap<Key, u32> =
        std::collections::HashMap::with_capacity(vertices.len() / 2);
    let mut corners: Vec<Vertex> = Vec::with_capacity(vertices.len() / 2);
    let mut out = Vec::with_capacity(indices.len());
    let f64s = |v: [f32; 3]| v.map(f64::from);
    let dot = |a: [f64; 3], b: [f64; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    for triangle in indices.chunks_exact(3) {
        let Some(mut held) = triangle
            .iter()
            .map(|&i| vertices.get(i as usize).copied())
            .collect::<Option<Vec<Vertex>>>()
        else {
            out.extend([0, 0, 0]);
            continue;
        };
        let [a, b, c] = [held[0], held[1], held[2]].map(|v| f64s(v.position));
        let (u, v): ([f64; 3], [f64; 3]) = (
            std::array::from_fn(|k| b[k] - a[k]),
            std::array::from_fn(|k| c[k] - a[k]),
        );
        let plane = [
            u[1] * v[2] - u[2] * v[1],
            u[2] * v[0] - u[0] * v[2],
            u[0] * v[1] - u[1] * v[0],
        ];
        let normal = f64s(held[0].normal);
        let lengths = (dot(plane, plane) * dot(normal, normal)).sqrt();
        let one_normal = held
            .iter()
            .all(|w| (0..3).all(|k| (w.normal[k] - held[0].normal[k]).abs() < 1.0e-4));
        let along = if lengths > 0.0 {
            dot(plane, normal) / lengths
        } else {
            0.0
        };
        if one_normal && along.abs() >= FLAT_COSINE {
            if along < 0.0 {
                held.swap(1, 2);
            }
            for w in &mut held {
                w.normal = [0.0; 3];
            }
        }
        for w in held {
            let key: Key = (
                w.position.map(f32::to_bits),
                w.normal.map(f32::to_bits),
                w.uv.map(f32::to_bits),
                w.part,
            );
            let next = corners.len() as u32;
            let at = *seen.entry(key).or_insert(next);
            if at == next {
                corners.push(w);
            }
            out.push(at);
        }
    }
    (corners, out)
}

/// **The shader reading a welded model** ([`WELD_LEVER`]): a corner with no
/// normal is a flat triangle's, whose normal is its own plane's, the cross
/// of its place's screen derivatives turned by its facing. `None` where the
/// text has not the two lines this stands in for.
#[must_use]
pub fn weld_patched(source: &str) -> Option<String> {
    const ENTRY: &str = "fn fs_main(in: Varyings) -> @location(0) vec4<f32> {\n";
    const NORMAL: &str = "    let geometry = normalize(in.normal);\n";
    if source.matches(ENTRY).count() != 1 || source.matches(NORMAL).count() != 1 {
        return None;
    }
    Some(
        source
            .replacen(
                ENTRY,
                "fn fs_main(in: Varyings, @builtin(front_facing) facing: bool) -> @location(0) vec4<f32> {\n",
                1,
            )
            .replacen(
                NORMAL,
                "    // A welded model's flat triangle (`remade.rs`, `welded`): its own\n    // plane, facing as its winding does.\n    var plane = cross(dpdx(in.position), dpdy(in.position));\n    if dot(plane, plane) > 0.0 {\n        plane = normalize(plane);\n    } else {\n        plane = vec3<f32>(0.0, 1.0, 0.0);\n    }\n    if (dot(plane, in.position) > 0.0) == facing {\n        plane = -plane;\n    }\n    var geometry = plane;\n    if dot(in.normal, in.normal) >= 0.25 {\n        geometry = normalize(in.normal);\n    }\n",
                1,
            ),
    )
}

/// **A model's caster mesh** (ADR 0148): its corners welded where their
/// place (to the bit) and their part's slot agree, each a place and the
/// slot, and its triangles in their own order over them. What the vertex
/// stage places from a corner is its place and its part's rows alone, so a
/// welded corner is placed where each corner it stands for was.
fn caster_mesh(vertices: &[Vertex], indices: &[u32]) -> (Vec<u8>, Vec<u32>) {
    let mut welded: std::collections::HashMap<([u32; 3], u32), u32> =
        std::collections::HashMap::with_capacity(vertices.len());
    let mut bytes = Vec::with_capacity(vertices.len() * CASTER_STRIDE as usize);
    let mut map = Vec::with_capacity(vertices.len());
    for v in vertices {
        let slot = v.part & 0xFF;
        let key = (v.position.map(f32::to_bits), slot);
        let next = welded.len() as u32;
        let at = *welded.entry(key).or_insert_with(|| {
            for f in v.position {
                bytes.extend_from_slice(&f.to_le_bytes());
            }
            bytes.extend_from_slice(&slot.to_le_bytes());
            next
        });
        map.push(at);
    }
    let indices = indices
        .iter()
        .map(|&i| map.get(i as usize).copied().unwrap_or(0))
        .collect();
    (bytes, indices)
}

/// **Where a section's sparks and flames come from**: a point on its
/// surface at rest, the way out of it, the part it is on (the part word, as
/// a vertex's) and a seed. The shader's `Anchor`.
#[derive(Clone, Copy, Debug)]
pub struct Anchor {
    pub position: [f32; 3],
    pub normal: [f32; 3],
    pub part: u32,
    pub seed: f32,
}
const ANCHOR_STRIDE: u64 = 32;
const ANCHOR_ATTRIBUTES: [wgpu::VertexAttribute; 4] = wgpu::vertex_attr_array![
    0 => Float32x3, 1 => Float32x3, 2 => Uint32, 3 => Float32
];
/// The shader's PARTICLES: each anchor's billboards, six corners each.
const PARTICLES: u32 = 12;

/// One chassis to hold: its rest pose and its seven maps, in the package's
/// order (albedo, normal, orm, paint mask, camo, number, insignia).
pub struct Model<'a> {
    pub vertices: Vec<Vertex>,
    pub indices: Vec<u32>,
    pub anchors: Vec<Anchor>,
    pub maps: [&'a image::RgbaImage; 7],
}

/// What the glass reflects, linear: the sky colour, the reflected ground
/// (its mean, shaded and half its hue), the cloud sheet's mean where there
/// is a sheet, and the horizon band's colour. `camo_preview.py`'s terms.
#[derive(Clone, Copy, Debug)]
pub struct Sky {
    pub sky: [f32; 3],
    pub ground: [f32; 3],
    pub sheet_mean: Option<[f32; 3]>,
    pub horizon: [f32; 3],
}

/// Everything a mission's remade Mechs need resident.
pub struct Upload<'a> {
    pub models: Vec<Model<'a>>,
    /// **Another albedo for a model** (a package's dark face,
    /// `crate::remake::Package::albedo_dark`): each held as a model of its
    /// own at index `models.len()` on, in this order, sharing its model's
    /// geometry and every other map.
    pub variants: Vec<(u32, &'a image::RgbaImage)>,
    /// Indexed from one by a draw's `image`; zero is none.
    pub insignia: Vec<&'a image::RgbaImage>,
    pub digits: &'a image::RgbaImage,
    pub sheet: Option<&'a image::RgbaImage>,
    pub sky: Sky,
    pub full_size: bool,
    /// The shader's holes and what fills them.
    pub constants: Vec<(&'static str, String)>,
    pub look: Look,
    /// **The Atlas's eye dots' places** (ADR 0233, `mech_glow::EyeDots`),
    /// where an Atlas is among the models; the patched shader draws them on
    /// a draw whose glow row asks.
    pub eye_dots: Option<super::mech_glow::EyeDots>,
    /// **The lights on the Mechs** (ADR 0261, `mech_lights::Placed`), where
    /// `MERCS_MECH_LIGHTS` asks; empty otherwise, and the shader's text then
    /// takes none of them.
    pub lights: Vec<super::mech_lights::Placed>,
    /// **The models an archive Mech's paint draws** (ADR 0265,
    /// `MERCS_ARCHIVE_PAINT=projection`): their fragments by `fs_archive`.
    /// Empty but under the lever, and then the shader's text and the
    /// pipelines are as they were.
    pub archive: Vec<u32>,
    /// **The blend's tune** (ADR 0265's amendment, `MERCS_ARCHIVE_PAINT=blend`),
    /// where the lever asks for it: the caller's reading of the lever, since
    /// the examples build this file without the client's `archive_paint`.
    pub archive_blend: Option<usize>,
}

/// **The look's switches** (ADR 0043, step 4): the recovered law's `abs` on
/// the directional term or a clamp at the terminator, the sun's highlight
/// off the paint (`0` for none), and the glass's strength (`1` the
/// reference's). Step 5's: how much of the brightness a windscreen coating
/// takes it gives back (`0` none), how far the battle wear is lifted toward
/// the clean paint (`0` the bay's), and whether the damage's detail is drawn.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    pub recovered_law: bool,
    pub highlight: f32,
    pub glass: f32,
    pub visor_keep: f32,
    pub wear_lift: f32,
    pub detail: bool,
}

struct Held {
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
    count: u32,
    /// [`caster_mesh`]'s corners and triangles (ADR 0148), where the
    /// caster is welded.
    caster: Option<(wgpu::Buffer, wgpu::Buffer)>,
    anchors: Option<wgpu::Buffer>,
    anchor_count: u32,
    maps: wgpu::BindGroup,
    /// The seven maps' views `maps` binds, for a variant to share.
    views: Vec<wgpu::TextureView>,
    /// The maps' size as held, their largest level.
    size: (u32, u32),
    /// **Its triangles by part** (K7): each run of consecutive triangles on
    /// one part, its first index, its end and its part's slot ([`MIXED`]
    /// for a triangle whose corners lie on more than one), in the index
    /// buffer's order.
    runs: Vec<(u32, u32, u32)>,
    /// Each part's box at rest, least and most corner; `None` for a slot
    /// with no corner.
    boxes: Vec<PartBox>,
    /// **The glass's slots**, a bit each (ADR 0233): the parts whose
    /// corners carry [`GLASS`], what a Mech that is not hot draws again
    /// into the bloom's glow.
    glass: u32,
}

/// A run of triangles on more than one part: always drawn.
const MIXED: u32 = u32::MAX;
/// A part's box at rest, least and most corner (K7).
type PartBox = Option<([f32; 3], [f32; 3])>;

/// **`MERCS_REMADE_PART_CULL=off|on`** (K7): whether a view draws a remade
/// Mech part by part, leaving out the parts the frame hides (the player's
/// own head and canopy from the cockpit, a lost section) and those whose
/// box lies wholly outside the view, in the order the whole draw takes
/// them. A part left out drew nothing on screen: its corners all stood at
/// the eye, or all past one side of the view. On by default; `off` draws
/// every Mech whole, every corner through the vertex shader, as before.
/// The shadow cascades draw every Mech whole.
pub const PART_CULL: &str = "MERCS_REMADE_PART_CULL";

fn part_cull() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| {
        let on = !std::env::var(PART_CULL).is_ok_and(|v| v.trim().eq_ignore_ascii_case("off"));
        println!(
            "remade Mechs: {} ({PART_CULL}={})",
            if on {
                "drawn part by part, the parts hidden or wholly outside the view left out (K7)"
            } else {
                "drawn whole, every part through the vertex shader"
            },
            if on { "on" } else { "off" }
        );
        on
    })
}

/// **Whether a box can show in the view** (K7): its eight corners placed by
/// `rows` (`[linear | translation]`, as a part's) and taken through `clip`
/// (column-major, the shader's own matrix); `false` only where every corner
/// lies past one and the same plane of the clip volume (`-w < x, y < w`,
/// `0 < z < w`), so nothing of what the box holds is drawn. The box is
/// grown by a hundredth of its size and a unit first, against the rounding
/// between these sums and the shader's.
pub(super) fn box_seen(clip: &[f32; 16], rows: &[[f32; 4]; 3], lo: [f32; 3], hi: [f32; 3]) -> bool {
    let grow: [f32; 3] = std::array::from_fn(|k| (hi[k] - lo[k]).abs() * 0.01 + 1.0);
    let lo: [f32; 3] = std::array::from_fn(|k| lo[k] - grow[k]);
    let hi: [f32; 3] = std::array::from_fn(|k| hi[k] + grow[k]);
    // Whether every corner so far lies outside each plane.
    let mut outside = [true; 6];
    for corner in 0..8 {
        let v = [
            if corner & 1 == 0 { lo[0] } else { hi[0] },
            if corner & 2 == 0 { lo[1] } else { hi[1] },
            if corner & 4 == 0 { lo[2] } else { hi[2] },
        ];
        let p: [f32; 3] = std::array::from_fn(|r| {
            rows[r][0] * v[0] + rows[r][1] * v[1] + rows[r][2] * v[2] + rows[r][3]
        });
        let c: [f32; 4] = std::array::from_fn(|i| {
            clip[i] * p[0] + clip[4 + i] * p[1] + clip[8 + i] * p[2] + clip[12 + i]
        });
        let w = c[3];
        let inside = [
            c[0] >= -w,
            c[0] <= w,
            c[1] >= -w,
            c[1] <= w,
            c[2] >= 0.0,
            c[2] <= w,
        ];
        for (o, i) in outside.iter_mut().zip(inside) {
            *o &= !i;
        }
    }
    !outside.iter().any(|&o| o)
}

/// **The runs a mask of parts keeps** (K7), consecutive runs merged: the
/// index ranges drawn, in order. A mixed run is always kept.
fn kept_ranges(runs: &[(u32, u32, u32)], mask: u32) -> Vec<std::ops::Range<u32>> {
    let mut out: Vec<std::ops::Range<u32>> = Vec::new();
    for &(start, end, part) in runs {
        let kept = part == MIXED || (part < 32 && mask & (1 << part) != 0);
        if !kept {
            continue;
        }
        match out.last_mut() {
            Some(last) if last.end == start => last.end = end,
            _ => out.push(start..end),
        }
    }
    out
}

/// **A model's runs and boxes** (K7): see [`Held::runs`].
fn runs_and_boxes(vertices: &[Vertex], indices: &[u32]) -> (Vec<(u32, u32, u32)>, Vec<PartBox>) {
    let mut boxes: Vec<PartBox> = vec![None; MAX_PARTS];
    for v in vertices {
        let slot = (v.part & 0xFF) as usize;
        if slot >= MAX_PARTS {
            continue;
        }
        let b = boxes[slot].get_or_insert((v.position, v.position));
        for k in 0..3 {
            b.0[k] = b.0[k].min(v.position[k]);
            b.1[k] = b.1[k].max(v.position[k]);
        }
    }
    let mut runs: Vec<(u32, u32, u32)> = Vec::new();
    for (t, tri) in indices.chunks_exact(3).enumerate() {
        let part_of = |i: u32| vertices.get(i as usize).map_or(MIXED, |v| v.part & 0xFF);
        let [a, b, c] = [tri[0], tri[1], tri[2]].map(part_of);
        let part = if a == b && b == c { a } else { MIXED };
        let start = (t * 3) as u32;
        match runs.last_mut() {
            Some(last) if last.2 == part && last.1 == start => last.1 = start + 3,
            _ => runs.push((start, start + 3, part)),
        }
    }
    (runs, boxes)
}

/// The pipeline and what it holds, on the device.
pub(super) struct Remade {
    pipeline: wgpu::RenderPipeline,
    /// The sparks and flames, additive, after every Mech.
    effects: wgpu::RenderPipeline,
    /// **The Mech's own light alone** (ADR 0233), into the bloom's glow;
    /// where a lever asks for it.
    glow: Option<wgpu::RenderPipeline>,
    /// The livery alone, in the atlas's space, for the test that holds it
    /// to `crate::remake::compose`.
    atlas: wgpu::RenderPipeline,
    /// **The archive Mechs' paint** (ADR 0265): its pipeline and the models
    /// it draws, where an upload names any.
    archive: Option<(wgpu::RenderPipeline, Vec<u32>)>,
    frame_layout: wgpu::BindGroupLayout,
    draw_layout: wgpu::BindGroupLayout,
    maps_sampler: wgpu::Sampler,
    wrap_sampler: wgpu::Sampler,
    digits: wgpu::TextureView,
    sheet: wgpu::TextureView,
    insignia: Vec<wgpu::TextureView>,
    models: Vec<Held>,
    buffer: wgpu::Buffer,
    frame_group: wgpu::BindGroup,
    draw_groups: Vec<wgpu::BindGroup>,
    sky: Sky,
    look: Look,
    /// **The modern shadows' caster** (N18): the Mech's depth alone into a
    /// cascade, where the map is drawn; and the map the frame's group binds.
    caster: Option<wgpu::RenderPipeline>,
    shadow: shadow_map::Binding,
    /// The frame group the caster is drawn with: the map's stand-in bound.
    caster_group: wgpu::BindGroup,
}

/// One recorded draw, replayed in the world's render pass.
pub(super) struct Recorded {
    pub model: u32,
    pub image: u32,
    pub frame: u32,
    pub draw: u32,
    /// The draw's sparks and flames rather than its Mech.
    pub effects: bool,
    /// **The parts drawn**, a bit a slot (K7, [`PART_CULL`]); every bit for
    /// the whole model.
    pub parts: u32,
    /// Whether the frame left out a part the model has (the player's own
    /// head from the cockpit, a lost section): what the device's counts
    /// tell the player's own body apart by.
    pub cut: bool,
    /// **Its own light** (ADR 0233): whether its glass glows, and whether
    /// its metal does (the draw's glow row), for the bloom's glow.
    pub eyes: bool,
    pub hot: bool,
}

fn uniform_entry(binding: u32, size: u64) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
        ty: wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Uniform,
            has_dynamic_offset: true,
            min_binding_size: NonZeroU64::new(size),
        },
        count: None,
    }
}

fn texture_entry(binding: u32) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable: true },
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled: false,
        },
        count: None,
    }
}

fn sampler_entry(binding: u32) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
        count: None,
    }
}

/// A map as the mission holds it: its mip chain, less the levels above
/// `most` on a side.
fn fitted(image: &image::RgbaImage, colour: bool, most: u32) -> Pixels {
    let mut pixels = Pixels::rgba(image, colour);
    while pixels.levels > 1 && pixels.width.max(pixels.height) > most {
        let top = (pixels.width * pixels.height * 4) as usize;
        pixels.bytes.drain(..top);
        pixels.width = (pixels.width / 2).max(1);
        pixels.height = (pixels.height / 2).max(1);
        pixels.levels -= 1;
    }
    pixels
}

/// One level, as it is: the digit strip and the sheet.
fn single(image: &image::RgbaImage, format: wgpu::TextureFormat) -> Pixels {
    Pixels {
        width: image.width(),
        height: image.height(),
        levels: 1,
        format,
        bytes: image.as_raw().clone(),
    }
}

fn linear(c: u8) -> f32 {
    let c = f32::from(c) / 255.;
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

/// An insignia linear and premultiplied, in half floats, as
/// `crate::remake::compose` filters one.
fn premultiplied(image: &image::RgbaImage) -> Pixels {
    let mut bytes = Vec::with_capacity(image.as_raw().len() * 2);
    for p in image.pixels() {
        let a = f32::from(p[3]) / 255.;
        for v in [linear(p[0]) * a, linear(p[1]) * a, linear(p[2]) * a, a] {
            bytes.extend_from_slice(&encode_half(v).to_le_bytes());
        }
    }
    Pixels {
        width: image.width(),
        height: image.height(),
        levels: 1,
        format: wgpu::TextureFormat::Rgba16Float,
        bytes,
    }
}

fn view(texture: &wgpu::Texture) -> wgpu::TextureView {
    texture.create_view(&wgpu::TextureViewDescriptor::default())
}

impl Remade {
    fn uniform_buffer(device: &wgpu::Device, size: u64) -> wgpu::Buffer {
        device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("remade uniforms"),
            size,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        })
    }

    /// The bind groups that name the uniform buffer, remade with it.
    fn bind_buffer(&mut self, device: &wgpu::Device) {
        let binding = |size: u64| {
            wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                buffer: &self.buffer,
                offset: 0,
                size: NonZeroU64::new(size),
            })
        };
        let frame_group = |[map, compare]: [wgpu::BindGroupEntry<'_>; 2]| {
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("remade frame"),
                layout: &self.frame_layout,
                entries: &[
                    map,
                    compare,
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: binding(FRAME_SIZE),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::Sampler(&self.maps_sampler),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: wgpu::BindingResource::Sampler(&self.wrap_sampler),
                    },
                    wgpu::BindGroupEntry {
                        binding: 3,
                        resource: wgpu::BindingResource::TextureView(&self.digits),
                    },
                    wgpu::BindGroupEntry {
                        binding: 4,
                        resource: wgpu::BindingResource::TextureView(&self.sheet),
                    },
                ],
            })
        };
        let (made, caster) = (
            frame_group(self.shadow.entries()),
            frame_group(self.shadow.caster_entries()),
        );
        self.frame_group = made;
        self.caster_group = caster;
        self.draw_groups = self
            .insignia
            .iter()
            .map(|image| {
                device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("remade draw"),
                    layout: &self.draw_layout,
                    entries: &[
                        wgpu::BindGroupEntry {
                            binding: 0,
                            resource: binding(DRAW_SIZE),
                        },
                        wgpu::BindGroupEntry {
                            binding: 1,
                            resource: wgpu::BindingResource::TextureView(image),
                        },
                    ],
                })
            })
            .collect();
    }
}

/// The GL-style projection a frame carries, into the device's clip space:
/// depth into `0..1` and then into the viewport's range, as `device.wgsl`
/// maps a fan's depth. Column-major for WGSL.
pub(super) fn clip_matrix(
    view_projection: mercs_render::math::Mat4,
    range: (f32, f32),
) -> [f32; 16] {
    let m = view_projection.0;
    let (near, far) = range;
    let mut rows = [[0.0f32; 4]; 4];
    for (row, out) in rows.iter_mut().enumerate() {
        out.copy_from_slice(&m[row * 4..row * 4 + 4]);
    }
    let (z, w) = (rows[2], rows[3]);
    for column in 0..4 {
        let unit = 0.5 * z[column] + 0.5 * w[column];
        rows[2][column] = near * w[column] + (far - near) * unit;
    }
    std::array::from_fn(|i| rows[i % 4][i / 4])
}

impl Hardware {
    /// **Make a mission's remade Mechs resident**: the pipeline, each
    /// chassis's rest pose and maps, the insignia, the digit strip and the
    /// sky. Replaces whatever was held. An error is the reason, and the
    /// caller draws the archive's.
    pub fn upload_remade(&mut self, upload: &Upload<'_>) -> Result<(), String> {
        self.remade = None;
        if upload.models.is_empty() {
            return Ok(());
        }
        let mut source = SHADER_TEMPLATE.to_owned();
        for (name, value) in &upload.constants {
            source = source.replace(&format!("{{{{{name}}}}}"), value);
        }
        if source.contains("{{") {
            return Err("the remade shader has a hole the client did not fill".into());
        }
        source.push_str(&shadow_map::receiving_at(true, "frame.shadow"));
        source.push_str(super::lamp_light::SHADER);
        // **The Mech's own light** (ADR 0233): the emissive term and the
        // glow-only fragment where a lever asks, under Enhanced's look; the
        // text as it was otherwise.
        // The lights (ADR 0261) ride on the same patch: with no other
        // lever on, its terms are multiplied by zeros.
        let lit = super::mech_lights::on();
        let glowing = match ((super::mech_glow::levers().shades() || lit)
            && !super::image_look::classic_images())
        .then(|| super::mech_glow::patched(&source, &super::mech_glow::levers(), upload.eye_dots))
        .flatten()
        {
            Some(patched) => {
                source = patched;
                true
            }
            None => false,
        };
        if glowing && lit {
            match super::mech_lights::patched(&source, &upload.lights) {
                Some(patched) => source = patched,
                None => println!("mech lights: the remade shader has not the lines; no lights"),
            }
        }
        // The models' corners welded, and the shader that reads them
        // ([`WELD_LEVER`]); neither without the other.
        let welding = match weld_on().then(|| weld_patched(&source)).flatten() {
            Some(patched) => {
                source = patched;
                true
            }
            None => false,
        };
        if !upload.archive.is_empty() {
            source.push_str(ARCHIVE_PAINT);
        }
        // ADR 0265's amendment: the blend's stages and its tune, only under
        // `MERCS_ARCHIVE_PAINT=blend`.
        let blend = upload.archive_blend.filter(|_| !upload.archive.is_empty());
        if let Some(tune) = blend {
            source.push_str(&format!("\nconst AB_TUNE: u32 = {tune}u;\n"));
            source.push_str(ARCHIVE_BLEND);
        }
        let device = &self.gpu.device;
        device.push_error_scope(wgpu::ErrorFilter::Validation);
        let [map_entry, compare_entry] = shadow_map::layout_entries();
        let frame_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("remade frame"),
            entries: &[
                uniform_entry(0, FRAME_SIZE),
                sampler_entry(1),
                sampler_entry(2),
                texture_entry(3),
                texture_entry(4),
                map_entry,
                compare_entry,
            ],
        });
        let model_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("remade model"),
            entries: &(0..7).map(texture_entry).collect::<Vec<_>>(),
        });
        let draw_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("remade draw"),
            entries: &[uniform_entry(0, DRAW_SIZE), texture_entry(1)],
        });
        super::world::module_out("remade", &source);
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("remade.wgsl"),
            source: wgpu::ShaderSource::Wgsl(source.into()),
        });
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("remade"),
            bind_group_layouts: &[&frame_layout, &model_layout, &draw_layout],
            push_constant_ranges: &[],
        });
        let mesh_pipeline = |label: &str, vertex: &str, fragment: &str| {
            device.render_pipeline_cached(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(&layout),
                vertex: wgpu::VertexState {
                    module: &module,
                    entry_point: Some(vertex),
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                    buffers: &[wgpu::VertexBufferLayout {
                        array_stride: STRIDE,
                        step_mode: wgpu::VertexStepMode::Vertex,
                        attributes: &ATTRIBUTES,
                    }],
                },
                primitive: wgpu::PrimitiveState {
                    topology: wgpu::PrimitiveTopology::TriangleList,
                    cull_mode: None,
                    ..wgpu::PrimitiveState::default()
                },
                // The world's own depth: written, and tested less-or-equal, the
                // original's compare.
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: DEPTH_FORMAT,
                    depth_write_enabled: true,
                    depth_compare: wgpu::CompareFunction::LessEqual,
                    stencil: wgpu::StencilState::default(),
                    bias: wgpu::DepthBiasState::default(),
                }),
                multisample: wgpu::MultisampleState::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &module,
                    entry_point: Some(fragment),
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: FRAME_FORMAT,
                        blend: None,
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                multiview: None,
                cache: None,
            })
        };
        let pipeline = mesh_pipeline("remade", "vs_main", "fs_main");
        crate::flight_loading::breathe();
        // ADR 0265: a second pipeline only where an upload asks for it; the
        // blend's stages under its word.
        let archive = (!upload.archive.is_empty()).then(|| {
            let pipeline = if blend.is_some() {
                mesh_pipeline("archive blend", "vs_archive_blend", "fs_archive_blend")
            } else {
                mesh_pipeline("archive paint", "vs_main", "fs_archive")
            };
            (pipeline, upload.archive.clone())
        });
        // **The modern shadows' caster** (N18): the same vertex stage, its
        // parts placed by the draw, into a cascade's depth alone.
        crate::flight_loading::breathe();
        let caster = self.gpu.shadow.live().then(|| {
            device.render_pipeline_cached(&wgpu::RenderPipelineDescriptor {
                label: Some("remade caster"),
                layout: Some(&layout),
                // ADR 0148: welded, a place and a slot a corner.
                vertex: if caster_welded() {
                    wgpu::VertexState {
                        module: &module,
                        entry_point: Some("vs_caster"),
                        compilation_options: wgpu::PipelineCompilationOptions::default(),
                        buffers: &[wgpu::VertexBufferLayout {
                            array_stride: CASTER_STRIDE,
                            step_mode: wgpu::VertexStepMode::Vertex,
                            attributes: &CASTER_ATTRIBUTES,
                        }],
                    }
                } else {
                    wgpu::VertexState {
                        module: &module,
                        entry_point: Some("vs_main"),
                        compilation_options: wgpu::PipelineCompilationOptions::default(),
                        buffers: &[wgpu::VertexBufferLayout {
                            array_stride: STRIDE,
                            step_mode: wgpu::VertexStepMode::Vertex,
                            attributes: &ATTRIBUTES,
                        }],
                    }
                },
                primitive: shadow_map::caster_primitive(),
                depth_stencil: Some(shadow_map::caster_depth()),
                multisample: wgpu::MultisampleState::default(),
                fragment: None,
                multiview: None,
                cache: None,
            })
        });
        crate::flight_loading::breathe();
        let effects = device.render_pipeline_cached(&wgpu::RenderPipelineDescriptor {
            label: Some("remade effects"),
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("vs_effect"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                buffers: &[wgpu::VertexBufferLayout {
                    array_stride: ANCHOR_STRIDE,
                    step_mode: wgpu::VertexStepMode::Instance,
                    attributes: &ANCHOR_ATTRIBUTES,
                }],
            },
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                cull_mode: None,
                ..wgpu::PrimitiveState::default()
            },
            // Against the world's depth, and not written to it: a light.
            depth_stencil: Some(wgpu::DepthStencilState {
                format: DEPTH_FORMAT,
                depth_write_enabled: false,
                depth_compare: wgpu::CompareFunction::LessEqual,
                stencil: wgpu::StencilState::default(),
                bias: wgpu::DepthBiasState::default(),
            }),
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("fs_effect"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: FRAME_FORMAT,
                    // Premultiplied: flames and sparks add (no cover), smoke
                    // covers.
                    blend: Some(wgpu::BlendState {
                        color: wgpu::BlendComponent {
                            src_factor: wgpu::BlendFactor::One,
                            dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
                            operation: wgpu::BlendOperation::Add,
                        },
                        alpha: wgpu::BlendComponent::REPLACE,
                    }),
                    write_mask: wgpu::ColorWrites::COLOR,
                })],
            }),
            multiview: None,
            cache: None,
        });
        // **The Mech's own light drawn again for the bloom's glow** (ADR
        // 0233): the same corners, the emissive alone, added, against the
        // glow's depth and not written to it.
        crate::flight_loading::breathe();
        let glow = glowing.then(|| {
            device.render_pipeline_cached(&wgpu::RenderPipelineDescriptor {
                label: Some("remade glow"),
                layout: Some(&layout),
                vertex: wgpu::VertexState {
                    module: &module,
                    entry_point: Some("vs_main"),
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                    buffers: &[wgpu::VertexBufferLayout {
                        array_stride: STRIDE,
                        step_mode: wgpu::VertexStepMode::Vertex,
                        attributes: &ATTRIBUTES,
                    }],
                },
                primitive: wgpu::PrimitiveState {
                    topology: wgpu::PrimitiveTopology::TriangleList,
                    cull_mode: None,
                    ..wgpu::PrimitiveState::default()
                },
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: DEPTH_FORMAT,
                    depth_write_enabled: false,
                    depth_compare: wgpu::CompareFunction::LessEqual,
                    stencil: wgpu::StencilState::default(),
                    bias: wgpu::DepthBiasState::default(),
                }),
                multisample: wgpu::MultisampleState::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &module,
                    entry_point: Some("fs_glow"),
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: FRAME_FORMAT,
                        blend: Some(wgpu::BlendState {
                            color: wgpu::BlendComponent {
                                src_factor: wgpu::BlendFactor::One,
                                dst_factor: wgpu::BlendFactor::One,
                                operation: wgpu::BlendOperation::Add,
                            },
                            alpha: wgpu::BlendComponent {
                                src_factor: wgpu::BlendFactor::Zero,
                                dst_factor: wgpu::BlendFactor::One,
                                operation: wgpu::BlendOperation::Add,
                            },
                        }),
                        write_mask: wgpu::ColorWrites::COLOR,
                    })],
                }),
                multiview: None,
                cache: None,
            })
        });
        crate::flight_loading::breathe();
        let maps_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("remade maps"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::FilterMode::Linear,
            anisotropy_clamp: 8,
            ..wgpu::SamplerDescriptor::default()
        });
        let wrap_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("remade sheet"),
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..wgpu::SamplerDescriptor::default()
        });
        let most = if upload.full_size {
            u32::MAX
        } else {
            MISSION_ATLAS
        };
        let mut models = Vec::new();
        for model in &upload.models {
            // A load turns the window's loop between models (ADR 0315).
            crate::flight_loading::breathe();
            if model
                .vertices
                .iter()
                .any(|v| (v.part & 0xFF) as usize >= MAX_PARTS)
            {
                return Err(format!("a model has more than {MAX_PARTS} parts"));
            }
            let welded_model;
            let (model_vertices, model_indices) = if welding {
                welded_model = welded(&model.vertices, &model.indices);
                println!(
                    "remade weld ({WELD_LEVER}=on): a model's {} corners held as {} for its {} triangles",
                    model.vertices.len(),
                    welded_model.0.len(),
                    welded_model.1.len() / 3
                );
                (&welded_model.0, &welded_model.1)
            } else {
                (&model.vertices, &model.indices)
            };
            let mut bytes = Vec::with_capacity(model_vertices.len() * STRIDE as usize);
            for v in model_vertices {
                for f in v.position.iter().chain(&v.normal).chain(&v.uv) {
                    bytes.extend_from_slice(&f.to_le_bytes());
                }
                bytes.extend_from_slice(&v.part.to_le_bytes());
            }
            let vertices = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("remade vertices"),
                contents: &bytes,
                usage: wgpu::BufferUsages::VERTEX,
            });
            let indices = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("remade indices"),
                contents: &model_indices
                    .iter()
                    .flat_map(|i| i.to_le_bytes())
                    .collect::<Vec<_>>(),
                usage: wgpu::BufferUsages::INDEX,
            });
            let levels: Vec<Pixels> = model
                .maps
                .iter()
                .enumerate()
                .map(|(i, map)| {
                    crate::flight_loading::breathe();
                    fitted(map, i == 0, most)
                })
                .collect();
            let size = (levels[0].width, levels[0].height);
            let views: Vec<wgpu::TextureView> = levels
                .iter()
                .map(|pixels| {
                    crate::flight_loading::breathe();
                    view(&pixels.upload(self, "remade map"))
                })
                .collect();
            let maps = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("remade model"),
                layout: &model_layout,
                entries: &views
                    .iter()
                    .enumerate()
                    .map(|(i, v)| wgpu::BindGroupEntry {
                        binding: i as u32,
                        resource: wgpu::BindingResource::TextureView(v),
                    })
                    .collect::<Vec<_>>(),
            });
            let anchors = (!model.anchors.is_empty()).then(|| {
                let mut bytes = Vec::with_capacity(model.anchors.len() * ANCHOR_STRIDE as usize);
                for a in &model.anchors {
                    for f in a.position.iter().chain(&a.normal) {
                        bytes.extend_from_slice(&f.to_le_bytes());
                    }
                    bytes.extend_from_slice(&a.part.to_le_bytes());
                    bytes.extend_from_slice(&a.seed.to_le_bytes());
                }
                device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some("remade anchors"),
                    contents: &bytes,
                    usage: wgpu::BufferUsages::VERTEX,
                })
            });
            let (runs, boxes) = runs_and_boxes(model_vertices, model_indices);
            let glass = model_vertices
                .iter()
                .filter(|v| v.part & GLASS != 0)
                .fold(0u32, |mask, v| mask | (1 << (v.part & 0xFF)));
            let caster = (self.gpu.shadow.live() && caster_welded()).then(|| {
                let (corners, triangles) = caster_mesh(model_vertices, model_indices);
                (
                    device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                        label: Some("remade caster corners"),
                        contents: &corners,
                        usage: wgpu::BufferUsages::VERTEX,
                    }),
                    device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                        label: Some("remade caster indices"),
                        contents: &triangles
                            .iter()
                            .flat_map(|i| i.to_le_bytes())
                            .collect::<Vec<_>>(),
                        usage: wgpu::BufferUsages::INDEX,
                    }),
                )
            });
            models.push(Held {
                vertices,
                indices,
                count: model.indices.len() as u32,
                caster,
                anchors,
                anchor_count: model.anchors.len() as u32,
                maps,
                views,
                size,
                runs,
                boxes,
                glass,
            });
        }
        // Each variant: its model's buffers and maps, its own albedo.
        let own = models.len();
        for &(of, albedo) in &upload.variants {
            crate::flight_loading::breathe();
            let base: &Held = models
                .get(of as usize)
                .filter(|_| (of as usize) < own)
                .ok_or_else(|| format!("a variant of model {of}, which is not held"))?;
            let pixels = fitted(albedo, true, most);
            if (pixels.width, pixels.height) != base.size {
                return Err(format!("model {of}'s variant albedo is not its maps' size"));
            }
            let mut views = base.views.clone();
            views[0] = view(&pixels.upload(self, "remade map"));
            let maps = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("remade model variant"),
                layout: &model_layout,
                entries: &views
                    .iter()
                    .enumerate()
                    .map(|(i, v)| wgpu::BindGroupEntry {
                        binding: i as u32,
                        resource: wgpu::BindingResource::TextureView(v),
                    })
                    .collect::<Vec<_>>(),
            });
            let variant = Held {
                vertices: base.vertices.clone(),
                indices: base.indices.clone(),
                count: base.count,
                caster: base.caster.clone(),
                anchors: base.anchors.clone(),
                anchor_count: base.anchor_count,
                maps,
                views,
                size: base.size,
                runs: base.runs.clone(),
                boxes: base.boxes.clone(),
                glass: base.glass,
            };
            models.push(variant);
        }
        let blank = image::RgbaImage::new(1, 1);
        let insignia = std::iter::once(&blank)
            .chain(upload.insignia.iter().copied())
            .map(|image| view(&premultiplied(image).upload(self, "remade insignia")))
            .collect();
        let digits =
            view(&single(upload.digits, wgpu::TextureFormat::Rgba8Unorm).upload(self, "digits"));
        let sheet = view(
            &single(
                upload.sheet.unwrap_or(&blank),
                wgpu::TextureFormat::Rgba8UnormSrgb,
            )
            .upload(self, "remade sheet"),
        );
        let buffer = Remade::uniform_buffer(&self.gpu.device, 64 * DRAW_SLOT);
        // The frame's group is made by `bind_buffer` below; the device's own
        // blank stands in until then.
        let atlas = device.render_pipeline_cached(&wgpu::RenderPipelineDescriptor {
            label: Some("remade atlas"),
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("vs_atlas"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                buffers: &[],
            },
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("fs_atlas"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: wgpu::TextureFormat::Rgba8Unorm,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview: None,
            cache: None,
        });
        let mut remade = Remade {
            pipeline,
            effects,
            glow,
            atlas,
            archive,
            frame_layout,
            draw_layout,
            maps_sampler,
            wrap_sampler,
            digits,
            sheet,
            insignia,
            models,
            frame_group: self.gpu.blank.clone(),
            draw_groups: Vec::new(),
            buffer,
            sky: upload.sky,
            look: upload.look,
            caster,
            shadow: self.gpu.shadow.binding(),
            caster_group: self.gpu.blank.clone(),
        };
        remade.bind_buffer(&self.gpu.device);
        if let Some(error) = block_on(self.gpu.device.pop_error_scope()) {
            return Err(format!("the remade pipeline was refused: {error}"));
        }
        self.remade = Some(remade);
        Ok(())
    }

    /// **A model's livery drawn in its atlas's own space**, one texel a
    /// fragment, read back: what `crate::remake::compose` composes on the
    /// CPU, for the test that holds the two equal. Uses the uniform buffer
    /// between frames, so not while a pass is recorded.
    pub fn remade_atlas(
        &mut self,
        model: u32,
        constants: &[[f32; 4]],
        image: Option<u32>,
    ) -> Result<image::RgbaImage, String> {
        let remade = self.remade.as_ref().ok_or("nothing remade is held")?;
        let held = remade.models.get(model as usize).ok_or("no such model")?;
        if constants.len() != CONSTANTS {
            return Err("the wrong number of constants".into());
        }
        let group = remade
            .draw_groups
            .get(image.unwrap_or(0) as usize)
            .ok_or("no such insignia")?;
        let mut floats = vec![0.0f32; 3 * MAX_PARTS * 4];
        floats.extend(constants.iter().flatten());
        let mut bytes = Vec::new();
        push_block(&mut bytes, &[0.0; (FRAME_SIZE / 4) as usize], FRAME_SLOT);
        let draw_at = push_block(&mut bytes, &floats, DRAW_SLOT);
        let device = &self.gpu.device;
        let queue = &self.gpu.queue;
        queue.write_buffer(&remade.buffer, 0, &bytes);
        let (width, height) = held.size;
        let target = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("remade atlas"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let padded = (width * 4).div_ceil(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT)
            * wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
        let readback = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("remade atlas read-back"),
            size: u64::from(padded) * u64::from(height),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("remade atlas"),
        });
        {
            let target_view = view(&target);
            let pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("remade atlas"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &target_view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
            });
            let mut pass =
                crate::hardware::pass_census::Pass::new(pass, "remade remade_atlas pass");
            pass.set_pipeline(&remade.atlas);
            pass.set_bind_group(0, &remade.frame_group, &[0]);
            pass.set_bind_group(1, &held.maps, &[]);
            pass.set_bind_group(2, group, &[draw_at]);
            pass.draw(0..3, 0..1);
        }
        encoder.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture: &target,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &readback,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(padded),
                    rows_per_image: Some(height),
                },
            },
            wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
        );
        queue.submit([encoder.finish()]);
        super::gpu_wait::map_read(device, readback.slice(..), "reading a remade livery back")?;
        let data = readback.slice(..).get_mapped_range();
        let mut out = image::RgbaImage::new(width, height);
        for (y, row) in data.chunks_exact(padded as usize).enumerate() {
            for x in 0..width as usize {
                let texel = &row[x * 4..x * 4 + 4];
                out.put_pixel(
                    x as u32,
                    y as u32,
                    image::Rgba([texel[0], texel[1], texel[2], texel[3]]),
                );
            }
        }
        Ok(out)
    }

    /// Change the trial's look for the frames after this one.
    pub fn set_remade_look(&mut self, look: Look) {
        if let Some(remade) = &mut self.remade {
            remade.look = look;
        }
    }

    pub(super) fn holds_remade(&self) -> bool {
        self.remade.is_some()
    }

    /// Record a frame's remade draws into the pass: the frame's block, then
    /// one block and one command a draw.
    pub(super) fn record_remade(
        &mut self,
        frame: &ResidentFrame<'_>,
        draws: &[ResidentDraw<'_>],
    ) -> bool {
        let Some(remade) = &self.remade else {
            return false;
        };
        let mut floats: Vec<f32> = Vec::with_capacity((FRAME_SIZE / 4) as usize);
        let clip = clip_matrix(frame.view_projection, self.viewport.depth_range);
        floats.extend(clip);
        let d = frame.lighting.sun_direction();
        floats.extend(mercs_render::scene_light::SceneLight::uniform(
            frame.lighting.scene,
            frame.eye,
        ));
        floats.extend([d.x, d.y, d.z, frame.lighting.ambient]);
        let lights: Vec<_> = frame.lighting.dynamic.iter().take(MAX_LIGHTS).collect();
        // **Part by part** (K7) in the view; a cascade draws every Mech whole.
        let by_part = part_cull() && !self.shadow.recording();
        floats.extend([
            frame.lighting.directional,
            if remade.look.recovered_law { 1.0 } else { 0.0 },
            remade.look.highlight,
            if crate::light_pick::skipped("remade") {
                0.0
            } else {
                lights.len() as f32
            },
        ]);
        match frame.fog {
            Some(fog) => {
                floats.extend([fog.distance, fog.scale, 1.0, fog.curve.index()]);
                floats.extend(fog.colour.map(|c| f32::from(c) / 255.));
                floats.push(1.0);
            }
            None => floats.extend([0.0; 8]),
        }
        let sky = remade.sky;
        floats.extend(sky.sky);
        floats.push(1.0);
        floats.extend(sky.ground);
        floats.push(1.0);
        floats.extend(sky.sheet_mean.unwrap_or(sky.sky));
        floats.push(if sky.sheet_mean.is_some() { 1.0 } else { 0.0 });
        floats.extend(sky.horizon);
        floats.push(1.0);
        floats.extend([
            frame.sky.scroll[0],
            frame.sky.scroll[1],
            frame.sky.heading_degrees.to_radians(),
            remade.look.glass,
        ]);
        floats.extend([
            remade.look.visor_keep,
            remade.look.wear_lift,
            if remade.look.detail { 1.0 } else { 0.0 },
            // The world's light space (F4): the Mech lit as the world is.
            if self.gpu.look.linear_light() {
                1.0
            } else {
                0.0
            },
        ]);
        for light in &lights {
            let at = light.position.minus(frame.eye);
            floats.extend([at.x, at.y, at.z, light.packed_radius()]);
            floats.extend(light.colour);
            floats.push(0.0);
        }
        // The street lamps (the city uplift), after the handful's places.
        floats.resize(
            (FRAME_SIZE / 4) as usize
                - TERMS_FLOATS
                - super::lamp_light::TERMS_FLOATS
                - mercs_render::fog_layer::TERMS_FLOATS,
            0.0,
        );
        floats.extend(super::lamp_light::floats(&self.lamps, frame.eye));
        floats.resize(
            (FRAME_SIZE / 4) as usize - TERMS_FLOATS - mercs_render::fog_layer::TERMS_FLOATS,
            0.0,
        );
        floats.extend(self.shadow.floats_for("remade"));
        // The mist's layer of fog (ADR 0207), the block's last row.
        floats.extend(mercs_render::raster::FogLayer::terms(
            frame.fog.and_then(|fog| fog.layer),
        ));
        let frame_at = push_block(&mut self.pass.resident, &floats, FRAME_SLOT);
        // A cascade's casters (N18) draw no sparks.
        let detail = remade.look.detail && !self.shadow.recording();
        let models = remade.models.len();
        let images = remade.insignia.len();
        let mut effects = Vec::new();
        for draw in draws {
            if draw.model as usize >= models
                || draw.parts.len() > MAX_PARTS
                || draw.constants.len() != CONSTANTS
            {
                continue;
            }
            let mut floats: Vec<f32> = Vec::with_capacity((DRAW_SIZE / 4) as usize);
            for part in 0..MAX_PARTS {
                match draw.parts.get(part).copied().flatten() {
                    Some(rows) => floats.extend(rows.iter().flatten()),
                    None => floats.extend([0.0; 12]),
                }
            }
            floats.extend(draw.constants.iter().flatten());
            let draw_at = push_block(&mut self.pass.resident, &floats, DRAW_SLOT);
            let image = draw.image.filter(|&i| (i as usize) < images).unwrap_or(0);
            // The parts it has that the frame leaves out, and those drawn.
            let held = &remade.models[draw.model as usize];
            let rows_of = |slot: usize| draw.parts.get(slot).copied().flatten();
            let cut = held
                .boxes
                .iter()
                .enumerate()
                .any(|(slot, b)| b.is_some() && rows_of(slot).is_none());
            let parts = if by_part {
                held.boxes
                    .iter()
                    .enumerate()
                    .filter(|(slot, b)| match (b, rows_of(*slot)) {
                        (Some((lo, hi)), Some(rows)) => box_seen(&clip, &rows, *lo, *hi),
                        _ => false,
                    })
                    .fold(0u32, |mask, (slot, _)| mask | (1 << slot))
            } else {
                u32::MAX
            };
            let own = draw.constants[GLOW];
            self.pass.commands.push(Command::Resident(Recorded {
                model: draw.model,
                image,
                frame: frame_at,
                draw: draw_at,
                effects: false,
                parts,
                cut,
                eyes: own[1] > 0.0 || own[2] > 0.0,
                // A Mech with lights (ADR 0261) whole, as a hot one.
                // And one with a hot gun barrel.
                hot: own[0] > 0.0
                    || own[3] != 0.0
                    || draw.constants[BARRELS].iter().any(|heat| *heat > 0.0),
            }));
            if detail {
                effects.push(Command::Resident(Recorded {
                    model: draw.model,
                    image,
                    frame: frame_at,
                    draw: draw_at,
                    effects: true,
                    parts: u32::MAX,
                    cut,
                    eyes: false,
                    hot: false,
                }));
            }
        }
        // The sparks and flames after every Mech, so none is drawn over them.
        self.pass.commands.extend(effects);
        true
    }

    /// Put the pass's remade blocks in the uniform buffer, growing it and
    /// its bind groups when the pass outgrew it.
    pub(super) fn upload_remade_pass(&mut self) {
        let Some(remade) = &mut self.remade else {
            return;
        };
        let bytes = self.pass.resident.len() as u64;
        if bytes == 0 {
            return;
        }
        if bytes > remade.buffer.size() {
            remade.buffer = Remade::uniform_buffer(&self.gpu.device, bytes.next_power_of_two());
            remade.bind_buffer(&self.gpu.device);
        }
        self.gpu
            .queue
            .write_buffer(&remade.buffer, 0, &self.pass.resident);
    }

    /// Replay one recorded draw in the world's render pass. Leaves the
    /// pass's pipeline, bind groups and vertex buffer changed.
    pub(super) fn encode_remade(&self, pass: &mut wgpu::RenderPass<'_>, recorded: &Recorded) {
        let pass = &mut crate::hardware::pass_census::In::new(pass, "remade encode_remade");
        let Some(remade) = &self.remade else {
            return;
        };
        let Some(model) = remade.models.get(recorded.model as usize) else {
            return;
        };
        let Some(group) = remade.draw_groups.get(recorded.image as usize) else {
            return;
        };
        if recorded.effects {
            let Some(anchors) = &model.anchors else {
                return;
            };
            pass.set_pipeline(&remade.effects);
            pass.set_bind_group(0, &remade.frame_group, &[recorded.frame]);
            pass.set_bind_group(1, &model.maps, &[]);
            pass.set_bind_group(2, group, &[recorded.draw]);
            pass.set_vertex_buffer(0, anchors.slice(..));
            pass.draw(0..PARTICLES * 6, 0..model.anchor_count);
            return;
        }
        // **Part by part** (K7): the runs the recorded parts keep, in the
        // whole draw's order; every part, the whole model in one draw.
        let ranges = if recorded.parts == u32::MAX {
            std::iter::once(0..model.count).collect()
        } else {
            kept_ranges(&model.runs, recorded.parts)
        };
        if ranges.is_empty() {
            return;
        }
        match &remade.archive {
            Some((archive, models)) if models.contains(&recorded.model) => {
                pass.set_pipeline(archive);
            }
            _ => pass.set_pipeline(&remade.pipeline),
        }
        pass.set_bind_group(0, &remade.frame_group, &[recorded.frame]);
        pass.set_bind_group(1, &model.maps, &[]);
        pass.set_bind_group(2, group, &[recorded.draw]);
        pass.set_vertex_buffer(0, model.vertices.slice(..));
        pass.set_index_buffer(model.indices.slice(..), wgpu::IndexFormat::Uint32);
        for range in ranges {
            pass.draw_indexed(range, 0, 0..1);
        }
    }

    /// **Replay one recorded Mech's own light into the bloom's glow** (ADR
    /// 0233, `bloom::encode_glow`): a hot Mech whole, as the frame drew it;
    /// one that is not, its glass alone; its sparks, and a Mech that gives
    /// no light, nothing. Whether it drew.
    pub(super) fn encode_remade_glow(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        recorded: &Recorded,
    ) -> bool {
        let Some(remade) = &self.remade else {
            return false;
        };
        let Some(glow) = &remade.glow else {
            return false;
        };
        if recorded.effects || !(recorded.eyes || recorded.hot) {
            return false;
        }
        let (Some(model), Some(group)) = (
            remade.models.get(recorded.model as usize),
            remade.draw_groups.get(recorded.image as usize),
        ) else {
            return false;
        };
        let parts = if recorded.hot {
            recorded.parts
        } else {
            recorded.parts & model.glass
        };
        let ranges = if parts == u32::MAX {
            std::iter::once(0..model.count).collect()
        } else {
            kept_ranges(&model.runs, parts)
        };
        if ranges.is_empty() {
            return false;
        }
        pass.set_pipeline(glow);
        pass.set_bind_group(0, &remade.frame_group, &[recorded.frame]);
        pass.set_bind_group(1, &model.maps, &[]);
        pass.set_bind_group(2, group, &[recorded.draw]);
        pass.set_vertex_buffer(0, model.vertices.slice(..));
        pass.set_index_buffer(model.indices.slice(..), wgpu::IndexFormat::Uint32);
        for range in ranges {
            pass.draw_indexed(range, 0, 0..1);
        }
        true
    }

    /// The triangles a recorded Mech casts (N18); its sparks none.
    pub(super) fn remade_caster_triangles(&self, recorded: &Recorded) -> u64 {
        self.remade
            .as_ref()
            .and_then(|remade| remade.models.get(recorded.model as usize))
            .filter(|_| !recorded.effects)
            .map_or(0, |model| u64::from(model.count) / 3)
    }

    /// **Replay one recorded Mech into a cascade of the shadow map** (N18):
    /// its parts through the caster, depth alone. Its sparks cast nothing.
    pub(super) fn encode_remade_caster(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        recorded: &Recorded,
    ) {
        let pass = &mut crate::hardware::pass_census::In::new(pass, "remade encode_remade_caster");
        let Some(remade) = &self.remade else {
            return;
        };
        let (Some(caster), false) = (&remade.caster, recorded.effects) else {
            return;
        };
        let Some(model) = remade.models.get(recorded.model as usize) else {
            return;
        };
        let Some(group) = remade.draw_groups.get(recorded.image as usize) else {
            return;
        };
        // `MERCS_REMADE_CASTER=none`, for measuring: no Mech casts.
        if caster_none() {
            return;
        }
        pass.set_pipeline(caster);
        pass.set_bind_group(0, &remade.caster_group, &[recorded.frame]);
        pass.set_bind_group(1, &model.maps, &[]);
        pass.set_bind_group(2, group, &[recorded.draw]);
        // ADR 0148: the welded corners where the caster was made for them.
        let (corners, triangles) = match &model.caster {
            Some((corners, triangles)) if caster_welded() => (corners, triangles),
            _ => (&model.vertices, &model.indices),
        };
        pass.set_vertex_buffer(0, corners.slice(..));
        pass.set_index_buffer(triangles.slice(..), wgpu::IndexFormat::Uint32);
        pass.draw_indexed(0..model.count, 0, 0..1);
    }
}

/// The shader with its holes filled by stand-ins (the tests').
#[cfg(test)]
pub(crate) fn filled_for_tests() -> String {
    tests::filled()
}

/// Append a block of floats at the next slot boundary, returning its offset.
fn push_block(bytes: &mut Vec<u8>, floats: &[f32], slot: u64) -> u32 {
    let at = bytes.len().div_ceil(256) * 256;
    bytes.resize(at, 0);
    for f in floats {
        bytes.extend_from_slice(&f.to_le_bytes());
    }
    bytes.resize(at + slot as usize, 0);
    at as u32
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    /// **The blocks are the shader's structs**, byte for byte: `Frame` is a
    /// matrix, nine vec4s and the lights; `Draw` is the parts' rows and the
    /// livery's constants.
    pub(crate) fn the_blocks_are_the_shaders_structs() {
        // The street lamps, then the modern shadows' terms (N18) last: four
        // matrices, seven vec4s.
        assert_eq!(FRAME_SIZE, 80 + 64 + 160 + 1024 + 528 + 784 + 80);
        assert!(SHADER_TEMPLATE.contains("lights: array<vec4<f32>, 64>,\n    // The street lamps"));
        assert!(SHADER_TEMPLATE.contains("lamps: LampTerms,\n    // The modern"));
        assert!(SHADER_TEMPLATE.contains("extra: vec4<f32>,\n    // Two rows a light"));
        assert!(SHADER_TEMPLATE.contains("const PARTICLES: u32 = 12u;"));
        assert_eq!(PARTICLES, 12);
        assert_eq!(DRAW_SIZE, (96 + 27) * 16);
        assert!(SHADER_TEMPLATE.contains(
            "wear: array<vec4<f32>, 2>,
    // Where"
        ));
        assert!(SHADER_TEMPLATE.contains("const SECTION_SHIFT: u32 = 16u;"));
        assert!(SHADER_TEMPLATE.contains("lights: array<vec4<f32>, 64>"));
        assert!(SHADER_TEMPLATE.contains("parts: array<vec4<f32>, 96>"));
        assert!(SHADER_TEMPLATE.contains("const MAX_LIGHTS: u32 = 32u;"));
        assert_eq!(FRAME_SLOT % 256, 0);
        assert_eq!(DRAW_SLOT % 256, 0);
    }

    /// **The battle wear is the bay's**: every line of `shell_world.wgsl`'s
    /// wear functions is in this shader as it is there.
    #[test]
    fn the_battle_wear_is_the_bays() {
        let bay = include_str!("shell_world.wgsl");
        let start = bay.find("fn wear_hash").expect("the bay's wear");
        let end = bay[start..].find("@vertex").expect("the bay's wear ends") + start;
        let lines: Vec<&str> = bay[start..end]
            .lines()
            .filter(|l| !l.trim().is_empty())
            .collect();
        assert!(lines.len() >= 15, "{lines:?}");
        for line in lines {
            assert!(SHADER_TEMPLATE.contains(line), "not in remade.wgsl: {line}");
        }
    }

    /// The projection's depth lands where a fan's does: `z / w` into `0..1`,
    /// then into the viewport's range.
    #[test]
    fn the_clip_matrix_maps_depth_as_the_device_does() {
        use mercs_render::math::{Mat4, Vec3};
        let projection = Mat4::perspective(1.0, 1.5, 100.0, 4_000_000.0);
        for (range, point) in [
            ((0.0, 1.0), Vec3::new(3.0, -2.0, -500.0)),
            ((0.0, 0.01), Vec3::new(0.0, 0.0, -120.0)),
        ] {
            let gl = projection.transform_point(point);
            let expected = range.0 + (gl[2] / gl[3] * 0.5 + 0.5) * (range.1 - range.0);
            let m = clip_matrix(projection, range);
            let row = |r: usize| [m[r], m[4 + r], m[8 + r], m[12 + r]];
            let clip: Vec<f32> = (0..4)
                .map(|r| {
                    row(r)[0] * point.x + row(r)[1] * point.y + row(r)[2] * point.z + row(r)[3]
                })
                .collect();
            let depth = clip[2] / clip[3];
            assert!((depth - expected).abs() < 1e-6, "{depth} {expected}");
            assert!((clip[3] - gl[3]).abs() < 1e-3);
        }
    }

    /// **A part is left out only where nothing of it shows** (K7): a box
    /// wholly behind the eye, past a side, or nearer than the near plane is
    /// not seen; one straddling a side, or about the eye, is.
    #[test]
    fn a_box_is_seen_unless_wholly_past_one_plane() {
        // A plain perspective about the eye, looking down -z, depth 0..1.
        let projection = mercs_render::math::Mat4::perspective(1.0, 1.0, 10.0, 10_000.0);
        let clip = clip_matrix(projection, (0.0, 1.0));
        let at =
            |x: f32, y: f32, z: f32| [[1.0, 0.0, 0.0, x], [0.0, 1.0, 0.0, y], [0.0, 0.0, 1.0, z]];
        let (lo, hi) = ([-5.0; 3], [5.0; 3]);
        assert!(box_seen(&clip, &at(0.0, 0.0, -100.0), lo, hi), "ahead");
        assert!(!box_seen(&clip, &at(0.0, 0.0, 100.0), lo, hi), "behind");
        assert!(
            !box_seen(&clip, &at(1000.0, 0.0, -100.0), lo, hi),
            "far right"
        );
        // The frame's half-width at 100 ahead is 100 tan 0.5, 54.6.
        assert!(
            box_seen(&clip, &at(55.0, 0.0, -100.0), lo, hi),
            "on the right edge"
        );
        assert!(
            !box_seen(&clip, &at(0.0, 0.0, 0.0), lo, hi),
            "nearer than the near plane"
        );
        assert!(
            box_seen(&clip, &at(0.0, 0.0, 0.0), [-50.0; 3], [50.0; 3]),
            "about the eye"
        );
        assert!(
            !box_seen(&clip, &at(0.0, 0.0, -20_000.0), lo, hi),
            "past the far plane"
        );
    }

    /// **The kept runs are the whole draw's, in order**, adjacent ones
    /// merged; a mixed run always kept.
    #[test]
    fn kept_runs_merge_in_order() {
        let runs = [
            (0, 6, 0),
            (6, 9, 1),
            (9, 12, MIXED),
            (12, 18, 2),
            (18, 21, 0),
        ];
        assert_eq!(kept_ranges(&runs, u32::MAX), vec![0..21]);
        assert_eq!(kept_ranges(&runs, 0b001), vec![0..6, 9..12, 18..21]);
        assert_eq!(kept_ranges(&runs, 0b110), vec![6..18]);
        assert_eq!(kept_ranges(&runs, 0), vec![9..12]);
        let v = |part: u32| Vertex {
            position: [(part & 0xFF) as f32; 3],
            normal: [0.0; 3],
            uv: [0.0; 2],
            part,
        };
        let vertices = [v(0), v(0), v(0), v(1), v(1), v(1 | GLASS)];
        let (runs, boxes) = runs_and_boxes(&vertices, &[0, 1, 2, 3, 4, 5, 2, 3, 4, 0, 1, 2]);
        assert_eq!(runs, vec![(0, 3, 0), (3, 6, 1), (6, 9, MIXED), (9, 12, 0)]);
        assert_eq!(boxes[1], Some(([1.0; 3], [1.0; 3])));
        assert_eq!(boxes[2], None);
    }

    /// **The welded caster places every corner where the model's did**
    /// (ADR 0148): each triangle's corners keep their place to the bit and
    /// their part's slot; corners that share both are one; a corner on
    /// another part, or a place a bit apart, stays its own.
    #[test]
    fn the_welded_caster_keeps_every_corner_and_part() {
        let v = |position: [f32; 3], part: u32| Vertex {
            position,
            normal: [position[2], 0.0, 1.0],
            uv: [position[0], 0.5],
            part,
        };
        let (a, b, c) = ([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]);
        let nudged = [f32::from_bits(1.0f32.to_bits() + 1), 0.0, 0.0];
        // Two triangles of part 1 (one of them glass, its normals apart),
        // one of part 2 on the same places, and one a bit apart.
        let vertices = [
            v(a, 1),
            v(b, 1),
            v(c, 1),
            v(a, 1 | GLASS),
            v(c, 1 | 3 << SECTION_SHIFT),
            v(b, 1),
            v(a, 2),
            v(b, 2),
            v(c, 2),
            v(a, 1),
            v(nudged, 1),
            v(c, 1),
        ];
        let indices: Vec<u32> = (0..12).collect();
        let (bytes, welded) = caster_mesh(&vertices, &indices);
        let corners: Vec<([f32; 3], u32)> = bytes
            .chunks_exact(CASTER_STRIDE as usize)
            .map(|c| {
                let f = |k: usize| f32::from_le_bytes(c[k * 4..k * 4 + 4].try_into().unwrap());
                (
                    [f(0), f(1), f(2)],
                    u32::from_le_bytes(c[12..16].try_into().unwrap()),
                )
            })
            .collect();
        assert_eq!(corners.len(), 7, "{corners:?}");
        assert_eq!(welded.len(), indices.len());
        for (&i, &w) in indices.iter().zip(&welded) {
            let (place, slot) = corners[w as usize];
            let source = vertices[i as usize];
            assert_eq!(place.map(f32::to_bits), source.position.map(f32::to_bits));
            assert_eq!(slot, source.part & 0xFF);
        }
    }

    /// The shader with its holes filled by stand-ins of their kinds, and the
    /// blocks `upload_remade` puts after it.
    pub(crate) fn filled() -> String {
        let mut source = SHADER_TEMPLATE.to_owned();
        while let Some(at) = source.find("{{") {
            let end = at + source[at..].find("}}").expect("a hole closes") + 2;
            let value = if source[at..end].contains("NUMBER_") {
                "0.5, 0.5, 0.5"
            } else {
                "0.5"
            };
            source.replace_range(at..end, value);
        }
        source.push_str(&shadow_map::receiving_at(true, "frame.shadow"));
        source.push_str(super::super::lamp_light::SHADER);
        source
    }

    /// **The welded model's shader validates** (a shader that fails draws
    /// nothing), as the one it is made from does; its two lines are found
    /// once each, and a text without them is left alone.
    pub(crate) fn the_welded_shader_validates() {
        let validate = |source: &str, what: &str| {
            let module = wgpu::naga::front::wgsl::parse_str(source)
                .unwrap_or_else(|e| panic!("{what} parses: {}", e.emit_to_string(source)));
            wgpu::naga::valid::Validator::new(
                wgpu::naga::valid::ValidationFlags::all(),
                wgpu::naga::valid::Capabilities::all(),
            )
            .validate(&module)
            .unwrap_or_else(|e| panic!("{what} validates: {e:?}"));
        };
        let source = filled();
        validate(&source, "the model's own corners");
        let patched = weld_patched(&source).expect("the two lines");
        validate(&patched, "welded");
        assert!(patched.contains("@builtin(front_facing) facing: bool"));
        assert!(!patched.contains("let geometry = normalize(in.normal);"));
        assert!(!source.contains("front_facing"));
        assert_eq!(weld_patched("fn other() {}\n"), None);
        assert!(weld_from(Some("on")) && weld_from(Some(" 1 ")));
        assert!(!weld_from(None) && !weld_from(Some("off")) && !weld_from(Some("")));
    }

    /// **A flat triangle's corners give up their normal and are shared; any
    /// other keeps its own.** Two flat triangles of a quad, exported a
    /// corner a triangle's corner, become its four corners; one whose
    /// winding ran against its normal is turned; a smooth triangle keeps
    /// its three normals; a texel seam and another part stay apart.
    #[test]
    fn a_flat_models_corners_are_welded_and_a_smooth_ones_kept() {
        let v = |position: [f32; 3], normal: [f32; 3], uv: [f32; 2], part: u32| Vertex {
            position,
            normal,
            uv,
            part,
        };
        let up = [0.0, 1.0, 0.0];
        let (a, b, c, d) = (
            [0.0, 0.0, 0.0],
            [0.0, 0.0, 1.0],
            [1.0, 0.0, 1.0],
            [1.0, 0.0, 0.0],
        );
        let uv = |p: [f32; 3]| [p[0], p[2]];
        // `a, b, c` winds about +y: (b - a) x (c - a) = (0, 0, 1) x (1, 0, 1).
        let mut vertices = vec![
            v(a, up, uv(a), 1),
            v(b, up, uv(b), 1),
            v(c, up, uv(c), 1),
            v(a, up, uv(a), 1),
            v(c, up, uv(c), 1),
            v(d, up, uv(d), 1),
        ];
        // The same triangle again, wound the other way under the same normal.
        vertices.extend([v(a, up, uv(a), 1), v(c, up, uv(c), 1), v(b, up, uv(b), 1)]);
        // A smooth one: a normal a corner.
        let lean = |x: f32| {
            let l = (1.0 + x * x).sqrt();
            [x / l, 1.0 / l, 0.0]
        };
        vertices.extend([
            v(a, lean(-0.3), uv(a), 1),
            v(b, lean(-0.3), uv(b), 1),
            v(c, lean(0.3), uv(c), 1),
        ]);
        // A flat one across a texel seam, and one of another part.
        vertices.extend([
            v(a, up, [0.5, 0.5], 1),
            v(b, up, uv(b), 1),
            v(c, up, uv(c), 1),
        ]);
        vertices.extend([v(a, up, uv(a), 2), v(b, up, uv(b), 2), v(c, up, uv(c), 2)]);
        let indices: Vec<u32> = (0..vertices.len() as u32).collect();
        let (corners, triangles) = welded(&vertices, &indices);
        assert_eq!(triangles.len(), indices.len());
        // The quad's four, the smooth triangle's three, the seam's one, the
        // other part's three.
        assert_eq!(corners.len(), 4 + 3 + 1 + 3, "{corners:?}");
        assert_eq!(triangles[..6], [0, 1, 2, 0, 2, 3]);
        // Turned: its winding now says +y, as its normal did.
        assert_eq!(triangles[6..9], [0, 1, 2]);
        assert!(corners[..4].iter().all(|w| w.normal == [0.0; 3]));
        let smooth: Vec<_> = triangles[9..12]
            .iter()
            .map(|&i| corners[i as usize].normal)
            .collect();
        assert_eq!(smooth, [lean(-0.3), lean(-0.3), lean(0.3)]);
        assert_eq!(corners[triangles[12] as usize].uv, [0.5, 0.5]);
        assert_eq!(triangles[13..15], [1, 2]);
        assert!(
            triangles[15..]
                .iter()
                .all(|&i| corners[i as usize].part == 2)
        );
        // Every corner stands where its triangle's did.
        for (t, triangle) in triangles.chunks_exact(3).enumerate() {
            let mut was: Vec<_> = (0..3).map(|k| vertices[3 * t + k].position).collect();
            let mut is: Vec<_> = triangle
                .iter()
                .map(|&i| corners[i as usize].position)
                .collect();
            was.sort_by(|x, y| x.partial_cmp(y).unwrap());
            is.sort_by(|x, y| x.partial_cmp(y).unwrap());
            assert_eq!(was, is, "triangle {t}");
        }
    }
}
