//! **Many copies of one mesh, drawn instanced** (stream F, task F6 of
//! `docs/PLAN_ENHANCED_WORLD_AND_VR.md`): the hook the world's dressing is
//! drawn through (D3), its trees, rocks, shrubs and grass.
//!
//! **What is uploaded once**: the meshes, each a run of one vertex buffer and
//! one index buffer, a vertex its position, normal, texture coordinates and
//! **sway weight** (the dressing's `_SWAY`, 0 where rigid and rising to 1 at
//! the tips, `mercs_dressing::package`). **What is written each frame**: a
//! block of the pass's terms (the camera about the eye, the light, the fog,
//! the wind) and a record a copy, in an instance buffer: its placement about
//! the eye as the top three rows `[linear | translation]` of its transform
//! (the translation taken off the eye in `f64` by [`about_eye`], so no world
//! coordinate reaches the shader), its colour, and its sway's amplitude and
//! phase. A batch of copies of one mesh is one instanced draw.
//!
//! **What it draws**: each copy lit with the stage's flat term at the
//! fragment's normal (`ambient + (1 − ambient) |n · l| directional`), times
//! its colour, fogged as the world is, depth-tested and written, both sides
//! (a card of foliage is seen from either). A vertex moves along the wind by
//! its weight times its copy's amplitude times `sin(2π f t + phase)`.
//!
//! **Materials** (D3, `crate::dressing`): each mesh is held with one of the
//! materials uploaded beside it ([`Hardware::upload_instanced_with`]): an
//! albedo (its alpha cut out at one half where the material says so), a
//! normal and an ORM map, each with its levels, and whether the mesh is a
//! **card** (a tree's impostor, turned about `y` to face the eye in the
//! vertex stage) or lit by its maps (the remade textures' law). A mesh held
//! with none ([`Hardware::upload_instanced`]) takes a white texel and draws
//! as F6 drew before. The level of detail and the culling are the caller's.
#![allow(dead_code)] // the examples include `hardware.rs` by path and draw no mission
use super::world_materials::Map;
use super::{Command, DEPTH_FORMAT, FRAME_FORMAT, Hardware, block_on, image_look, shadow_map};
use crate::hardware::pipeline_cache::CachedPipelines as _;
use mercs_render::device::{
    InstanceBatch, MAX_WIND_BLASTS, ResidentInstance, ResidentWorldFrame, Wind,
};
use mercs_render::shadow::TERMS_FLOATS;
use std::num::NonZeroU64;
use std::ops::Range;

/// The shader.
pub const SHADER: &str = concat!(
    include_str!("instanced.wgsl"),
    include_str!("fog_layer.wgsl")
);
/// The shader's `Frame`: the clip matrix and four vec4s, two vec4s a blast
/// (`WindBlast`), the point lights' count and two vec4s a light, the
/// street lamps (`lamp_light`), then the modern shadows' terms (N18).
const FRAME_SIZE: u64 = 80
    + 64
    + 4 * 16
    + GROUND_FLOATS as u64 * 4
    + 2 * MAX_WIND_BLASTS as u64 * 16
    + 16
    + 2 * MAX_LIGHTS as u64 * 16
    + super::lamp_light::TERMS_BYTES
    + mercs_render::shadow::TERMS_BYTES
    + mercs_render::fog_layer::TERMS_BYTES;
/// The frame's point lights a copy takes, as the world's and the Mechs'.
const MAX_LIGHTS: usize = super::world::MAX_LIGHTS;
const FRAME_SLOT: u64 = FRAME_SIZE.div_ceil(256) * 256;
/// A vertex: position, normal, texture coordinates, sway weight and its
/// mesh's [`InstancedMesh::ground`], and its morph targets (N10): position
/// and sway, normal, texture coordinates.
const VERTEX_STRIDE: u64 = 4 * (3 + 3 + 2 + 2 + 4 + 3 + 2);
const VERTEX_ATTRIBUTES: [wgpu::VertexAttribute; 7] = wgpu::vertex_attr_array![
    0 => Float32x3, 1 => Float32x3, 2 => Float32x2, 3 => Float32x2,
    10 => Float32x4, 11 => Float32x3, 12 => Float32x2
];

/// **The low cover drawn into the ground** (ADR 0206 section 6): the
/// frame's four `vec4`s of it, [`GroundBlend::floats`]; all nought draws
/// every copy as before.
pub const GROUND_FLOATS: usize = 16;

/// **How the low cover is drawn into the ground** (ADR 0206 section 6,
/// the owner: the grass and bushes "don't appear to blend particularly
/// well with the ground ... the appearance of lego scattered across the
/// ground"): the meshes held with a [`InstancedMesh::ground`] (the grass
/// tufts, the ground cover's fans and the shrubs and bushes) are lit as
/// the ground they stand on is, their colours drawn toward the ground's,
/// their roots and cut edges in its colour and the far ones melting into
/// it. Every other mesh draws as before.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GroundBlend {
    /// The ground's colour, sRGB `0..1`: the floor image's mean.
    pub colour: [f32; 3],
    /// How far a fragment's normal is bent from its card's toward its
    /// copy's up, `0..1`.
    pub bend: f32,
    /// How much of its colour's saturation is taken away, `0..1`.
    pub grey: f32,
    /// How far its colour is drawn toward the ground's, `0..1`.
    pub toward: f32,
    /// The share of its height up from its foot over which its root turns
    /// from the ground's colour to its own.
    pub root: f32,
    /// The root's colour as a share of the ground's (darker under 1).
    pub dark: f32,
    /// How far its cut edge (its albedo's alpha from one half up) takes
    /// the ground's colour, `0..1`.
    pub edge: f32,
    /// The most the far copies melt into the ground's colour, `0..1`, and
    /// the distances, world units, it begins and reaches its most.
    pub melt: f32,
    pub near: f32,
    pub far: f32,
}

impl GroundBlend {
    /// The frame's terms: the colour and a flag of one, then the terms.
    #[must_use]
    pub fn floats(&self) -> [f32; GROUND_FLOATS] {
        let [r, g, b] = self.colour;
        [
            r,
            g,
            b,
            1.0, //
            self.bend,
            self.grey,
            self.toward,
            self.root, //
            self.dark,
            self.edge,
            self.melt,
            0.0, //
            self.near,
            self.far,
            0.0,
            0.0,
        ]
    }
}
/// A copy: three rows, its colour, its sway, its level's basis, how far
/// its level is morphed toward the next (N10), and the band of its mesh's
/// heights drawn and its glow (item 10), with one float spare; then the
/// frame's point lights and the street lamps that reach it (ADR 0147), a
/// word of bits each.
const INSTANCE_STRIDE: u64 = 4 * (12 + 4 + 2 + 2 + 1 + 4) + 4 * 2;
const INSTANCE_ATTRIBUTES: [wgpu::VertexAttribute; 9] = wgpu::vertex_attr_array![
    4 => Float32x4, 5 => Float32x4, 6 => Float32x4, 7 => Float32x4, 8 => Float32x2, 9 => Float32x2,
    13 => Float32, 14 => Float32x4, 15 => Uint32x2
];

/// The material block's bytes: one `vec4<f32>`.
const MATERIAL_BLOCK: u64 = 16;

/// One mesh to hold: its vertices' attributes, all of one length, its
/// triangles, and the material it is drawn in (an index into the materials
/// uploaded with it; past them, the white texel).
#[derive(Clone, Copy, Debug)]
pub struct InstancedMesh<'a> {
    pub positions: &'a [[f32; 3]],
    pub normals: &'a [[f32; 3]],
    pub uvs: &'a [[f32; 2]],
    /// The sway weight; empty for a rigid mesh.
    pub sway: &'a [f32],
    pub indices: &'a [u32],
    pub material: u32,
    /// Where each vertex goes as a copy's level morphs onto the next
    /// (N10); `None` keeps every vertex where it is.
    pub morph: Option<InstancedMorph<'a>>,
    /// **Drawn into the ground** ([`GroundBlend`]): one over the height of
    /// the low plant it is part of, in its own coordinates, so a vertex's
    /// share of the way up it is its `y` times this; `0` for a mesh drawn
    /// as before (a tree, a rock, a street prop, a debris piece).
    pub ground: f32,
}

/// One mesh's morph targets (N10), each as long as its vertices.
#[derive(Clone, Copy, Debug)]
pub struct InstancedMorph<'a> {
    pub positions: &'a [[f32; 3]],
    pub normals: &'a [[f32; 3]],
    pub uvs: &'a [[f32; 2]],
    pub sway: &'a [f32],
}

/// **One material for the instanced draw** (D3): its maps, each with its
/// levels made ([`Map::chain`]) or made here, and how it is drawn.
#[derive(Clone, Debug)]
pub struct InstancedMaterial {
    /// sRGB colour, straight alpha.
    pub albedo: Map,
    /// Tangent-space, +Y up the image; `None` for flat.
    pub normal: Option<Map>,
    /// Occlusion, roughness, metal; `None` for none, rough and dull.
    pub orm: Option<Map>,
    /// Cut out where the albedo's alpha is under one half.
    pub cutout: bool,
    /// A card turned about `y` to face the eye, shaded by its normal map in
    /// its own frame.
    pub card: bool,
    /// Lit by the normal and ORM maps (the remade textures' law).
    pub mapped: bool,
    /// The sun's highlight's strength under `mapped`.
    pub highlight: f32,
    /// Whether its coordinates wrap (bark, rock) or stop at the edge (an
    /// atlas).
    pub tiles: bool,
}

/// **A transform placed about the eye**: the top three rows `[linear |
/// translation]` of a transform in world units, its translation taken off
/// `eye` in `f64` and only then rounded, so a copy 600 km out stands where
/// it should to the bit an `f32` near the eye can say.
#[must_use]
pub fn about_eye(rows: [[f64; 4]; 3], eye: [f64; 3]) -> [[f32; 4]; 3] {
    std::array::from_fn(|r| {
        [
            rows[r][0] as f32,
            rows[r][1] as f32,
            rows[r][2] as f32,
            (rows[r][3] - eye[r]) as f32,
        ]
    })
}

/// Where one mesh lies in the held buffers, and its material's group;
/// and for its copies' lights (ADR 0147) the farthest any vertex or morph
/// target lies from its origin, and its largest sway weight.
#[derive(Clone, Debug, PartialEq)]
struct Held {
    indices: Range<u32>,
    base_vertex: i32,
    material: usize,
    reach: f32,
    sway_most: f32,
    /// Its material cuts nothing out (no `cutout`), so a whole copy of it
    /// casts with no fragment stage ([`CASTER_DEPTH_LEVER`]).
    solid: bool,
}

/// What the device holds.
pub(super) struct Instanced {
    pipeline: wgpu::RenderPipeline,
    /// **The modern shadows' caster** (N18): a copy's depth into a cascade,
    /// cut where it draws nothing; and the map the group binds.
    caster: Option<wgpu::RenderPipeline>,
    /// **The same caster with no fragment stage** ([`CASTER_DEPTH_LEVER`]):
    /// for the copies that could cut nothing, so Mali keeps its early depth.
    caster_depth: Option<wgpu::RenderPipeline>,
    shadow: shadow_map::Binding,
    caster_group: wgpu::BindGroup,
    layout: wgpu::BindGroupLayout,
    /// The materials' groups' layout, which the foliage's pipelines share.
    material_layout: wgpu::BindGroupLayout,
    group: wgpu::BindGroup,
    frames: wgpu::Buffer,
    instances: wgpu::Buffer,
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
    meshes: Vec<Held>,
    /// One group a material, the white texel's last.
    materials: Vec<wgpu::BindGroup>,
    /// What the caller named the set by ([`Hardware::upload_instanced_with`]).
    key: u64,
    /// The bytes the materials' maps hold on the device.
    material_bytes: u64,
    /// The low cover's terms ([`GroundBlend::floats`]), nought for none.
    ground: [f32; GROUND_FLOATS],
}

/// What a pass accumulates between its first submission and the boundary:
/// the frames' blocks and the copies' records.
#[derive(Default)]
pub(super) struct Pending {
    frames: Vec<u8>,
    instances: Vec<u8>,
}

/// One recorded call, replayed in the world's render pass: its frame block,
/// and per batch its mesh and its copies' records.
pub(super) struct Recorded {
    frame: u32,
    pieces: Vec<(usize, Range<u32>)>,
    /// **A cascade's whole copies first** ([`CASTER_DEPTH_LEVER`]): how many
    /// of each piece's copies, from its first, cast with no fragment stage;
    /// empty where none were sorted (a view's call, or the lever off).
    solid: Vec<u32>,
    /// The foliage's cells drawn with this call's frame block (ADR 0209,
    /// [`super::foliage`]); none for a call of copies.
    foliage: Option<super::foliage::Recorded>,
}

impl Recorded {
    /// A call of the foliage's cells alone, its frame block at `frame`.
    pub(super) fn foliage(frame: u32, foliage: super::foliage::Recorded) -> Self {
        Recorded {
            frame,
            pieces: Vec::new(),
            solid: Vec::new(),
            foliage: Some(foliage),
        }
    }
}

impl Pending {
    /// A call's frame block laid in the pass's, and where.
    pub(super) fn push_frame(&mut self, floats: &[f32]) -> u32 {
        let at = self.frames.len().div_ceil(256) * 256;
        self.frames.resize(at, 0);
        for f in floats {
            self.frames.extend_from_slice(&f.to_le_bytes());
        }
        self.frames.resize(at + FRAME_SLOT as usize, 0);
        at as u32
    }
}

impl Instanced {
    /// What the foliage's pipelines and draws share ([`super::foliage`]):
    /// the frame blocks' group and its layout, the materials' layout and
    /// groups, and the low cover's terms.
    pub(super) fn layout(&self) -> &wgpu::BindGroupLayout {
        &self.layout
    }
    pub(super) fn material_layout(&self) -> &wgpu::BindGroupLayout {
        &self.material_layout
    }
    pub(super) fn group(&self) -> &wgpu::BindGroup {
        &self.group
    }
    /// The group of material `index`, the white texel's past the last.
    pub(super) fn material_index(&self, index: u32) -> usize {
        (index as usize).min(self.materials.len() - 1)
    }
    pub(super) fn material_group(&self, index: usize) -> &wgpu::BindGroup {
        &self.materials[index.min(self.materials.len() - 1)]
    }
    pub(super) fn ground(&self) -> &[f32; GROUND_FLOATS] {
        &self.ground
    }

    fn bind(&mut self, device: &wgpu::Device) {
        self.group = group(device, &self.layout, &self.frames, self.shadow.entries());
        self.caster_group = group(
            device,
            &self.layout,
            &self.frames,
            self.shadow.caster_entries(),
        );
    }
}

fn group(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    frames: &wgpu::Buffer,
    [map, compare]: [wgpu::BindGroupEntry<'_>; 2],
) -> wgpu::BindGroup {
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("instanced"),
        layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                    buffer: frames,
                    offset: 0,
                    size: NonZeroU64::new(FRAME_SIZE),
                }),
            },
            map,
            compare,
        ],
    })
}

fn buffer(
    device: &wgpu::Device,
    label: &str,
    size: u64,
    usage: wgpu::BufferUsages,
) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some(label),
        size,
        usage: usage | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

/// **The shader as the pipeline is given it**: in linear light or not, at
/// the look's exposure, with the shadows' and the street lamps' terms
/// appended.
pub(super) fn shader_source(linear_light: bool, exposure: f32) -> String {
    SHADER
        .replace(
            "{{LINEAR_LIGHT}}",
            if linear_light { "true" } else { "false" },
        )
        .replace("{{EXPOSURE}}", &format!("{exposure:?}"))
        + &shadow_map::receiving_at(true, "frame.shadow")
        + super::lamp_light::SHADER
}

/// The terms of one call as the shader's `Frame` reads them.
pub(super) fn frame_floats(
    frame: &ResidentWorldFrame<'_>,
    wind: Wind,
    depth_range: (f32, f32),
    lamps: &[mercs_render::device::LampLight],
    shadow: &[f32; TERMS_FLOATS],
    ground: &[f32; GROUND_FLOATS],
) -> Vec<f32> {
    let lighting = &frame.lighting;
    let direction = lighting.sun_direction();
    let mut floats: Vec<f32> = Vec::with_capacity((FRAME_SIZE / 4) as usize);
    floats.extend(super::remade::clip_matrix(
        frame.view_projection,
        depth_range,
    ));
    floats.extend(mercs_render::scene_light::SceneLight::uniform(
        lighting.scene,
        frame.eye,
    ));
    floats.extend([direction.x, direction.y, direction.z, lighting.ambient]);
    match frame.fog {
        Some(fog) => {
            floats.extend([lighting.directional, 1.0, fog.distance, fog.scale]);
            floats.extend(fog.colour.map(|c| f32::from(c) / 255.0));
            // N11: the fog's ramp, in the colour's spare lane.
            floats.push(fog.curve.index());
        }
        None => {
            floats.extend([lighting.directional, 0.0, 0.0, 0.0]);
            floats.extend([0.0; 4]);
        }
    }
    floats.extend([
        wind.direction[0],
        wind.direction[1],
        wind.seconds,
        wind.frequency,
    ]);
    // **The low cover drawn into the ground** (ADR 0206 section 6).
    floats.extend(ground);
    // **The blasts pushing the copies**, about the eye already.
    for blast in &wind.blasts {
        floats.extend(blast.at);
        floats.push(blast.seconds);
        floats.extend([blast.reach, blast.push, blast.speed, 0.0]);
    }
    // **The frame's point lights**, about the eye in `f64`.
    let lights: Vec<_> = lighting.dynamic.iter().take(MAX_LIGHTS).collect();
    // Beside the lights' count, the blasts' (none past the first with no
    // push), so a frame with none skips the shader's loop.
    let blasts = wind.blasts.iter().take_while(|b| b.push > 0.0).count();
    // `MERCS_LIGHTS_SKIP=props` (a measuring lever) hands the copies none.
    let taken = if crate::light_pick::skipped("props") {
        0.0
    } else {
        lights.len() as f32
    };
    floats.extend([taken, blasts as f32, 0.0, 0.0]);
    let start = floats.len();
    for light in &lights {
        let at = [
            f64::from(light.position.x) - f64::from(frame.eye.x),
            f64::from(light.position.y) - f64::from(frame.eye.y),
            f64::from(light.position.z) - f64::from(frame.eye.z),
        ];
        floats.extend([
            at[0] as f32,
            at[1] as f32,
            at[2] as f32,
            light.packed_radius(),
        ]);
        floats.extend(light.colour);
        floats.push(0.0);
    }
    floats.resize(start + MAX_LIGHTS * 8, 0.0);
    floats.extend(super::lamp_light::floats(lamps, frame.eye));
    floats.resize(
        (FRAME_SIZE / 4) as usize - TERMS_FLOATS - mercs_render::fog_layer::TERMS_FLOATS,
        0.0,
    );
    floats.extend(shadow);
    // The mist's layer of fog (ADR 0207), the block's last row.
    floats.extend(mercs_render::raster::FogLayer::terms(
        frame.fog.and_then(|fog| fog.layer),
    ));
    floats
}

/// **A mesh's reach for its copies' lights** (ADR 0147): the farthest any
/// of its vertices and morph targets lies from its origin, and its largest
/// sway weight, either.
fn mesh_reach(mesh: &InstancedMesh<'_>) -> (f32, f32) {
    let length = |p: &[f32; 3]| (p[0] * p[0] + p[1] * p[1] + p[2] * p[2]).sqrt();
    let mut reach = mesh.positions.iter().map(length).fold(0.0f32, f32::max);
    let mut sway = mesh.sway.iter().map(|w| w.abs()).fold(0.0f32, f32::max);
    if let Some(m) = &mesh.morph {
        reach = m.positions.iter().map(length).fold(reach, f32::max);
        sway = m.sway.iter().map(|w| w.abs()).fold(sway, f32::max);
    }
    (reach, sway)
}

/// **The lights of one call of copies** (ADR 0147): the frame's point
/// lights the block hands (each about the eye as the block rounds it, a
/// falloff's radius or the box's corner), and the street lamps'.
fn copies_field(
    frame: &ResidentWorldFrame<'_>,
    lamps: &[mercs_render::device::LampLight],
) -> super::light_cull::Field {
    use super::light_cull::Reach;
    let eye = [
        f64::from(frame.eye.x),
        f64::from(frame.eye.y),
        f64::from(frame.eye.z),
    ];
    let points: Vec<Reach> = frame
        .lighting
        .dynamic
        .iter()
        .take(MAX_LIGHTS)
        .map(|light| {
            let at = [
                (f64::from(light.position.x) - eye[0]) as f32,
                (f64::from(light.position.y) - eye[1]) as f32,
                (f64::from(light.position.z) - eye[2]) as f32,
            ];
            if light.packed_radius() >= 0.0 {
                Reach::of_box(at, light.radius)
            } else {
                Reach::new(at, light.radius)
            }
        })
        .collect();
    let lamp_reaches: Vec<Reach> = lamps
        .iter()
        .take(super::lamp_light::MOST)
        .map(|lamp| {
            Reach::new(
                std::array::from_fn(|k| (lamp.lens[k] - eye[k]) as f32),
                lamp.reach,
            )
        })
        .collect();
    super::light_cull::Field::new(&points, &lamp_reaches)
}

/// **The ball a copy can draw in** (ADR 0147), about the eye: its origin,
/// and its mesh's reach by the rows' size (their Frobenius norm, which no
/// turn and scale of a vertex exceeds; a card's turn to the eye by its
/// basis's length besides) and the farthest the wind and the blasts move a
/// vertex of its largest sway weight.
fn copy_ball(instance: &ResidentInstance, mesh: &Held, wind: &Wind) -> ([f64; 3], f64) {
    let rows = instance.rows.map(|r| r.map(f64::from));
    let centre = [rows[0][3], rows[1][3], rows[2][3]];
    let size = rows
        .iter()
        .flat_map(|r| r[..3].iter())
        .map(|v| v * v)
        .sum::<f64>()
        .sqrt();
    let basis = f64::from(instance.lod_right[0]).hypot(f64::from(instance.lod_right[1]));
    let shaken = f64::from(wind.direction[0]).hypot(f64::from(wind.direction[1]))
        + wind
            .blasts
            .iter()
            .map(|b| f64::from(b.push).abs())
            .sum::<f64>();
    let moved = f64::from(mesh.sway_most) * f64::from(instance.sway[0]).abs() * shaken;
    (
        centre,
        f64::from(mesh.reach) * size * basis.max(1.0) + moved,
    )
}

/// A copy's record as the instance buffer holds it, put in one piece, with
/// its lights' bits (ADR 0147).
/// **`MERCS_CASTER_DEPTH_ONLY=on|off`** (the Mali lane's third session): the
/// props' whole copies of a solid material cast into a cascade through a
/// caster with no fragment stage. `fs_shadow` cuts a copy only where its
/// coverage fades it (`colour.a` under one), its material is a cut-out, or
/// its keep cuts it away; a copy with none of those draws the same depth
/// either way, and a fragment stage that may discard costs Mali its early
/// depth test. In the owner's flight the city's props took cascades 0 and 1
/// from 0.15-0.2 ms each to 0.45-0.65. **Unset, on on Android** (his
/// recorded flight's city 0.1 to 0.2 ms cheaper, cascade 1 0.83 to 0.57 ms;
/// the desktop's city stills the same to the byte) **and off elsewhere**.
pub const CASTER_DEPTH_LEVER: &str = "MERCS_CASTER_DEPTH_ONLY";

/// Whether [`CASTER_DEPTH_LEVER`] asks for the depth-only caster.
fn caster_depth_on() -> bool {
    caster_depth_from(std::env::var(CASTER_DEPTH_LEVER).ok().as_deref())
}

fn caster_depth_from(word: Option<&str>) -> bool {
    word.map_or(cfg!(target_os = "android"), |w| {
        matches!(w.trim().to_ascii_lowercase().as_str(), "on" | "1")
    })
}

/// **A copy `fs_shadow` never cuts**: whole coverage and no keep, so on a
/// solid material its depth is the same with no fragment stage.
fn cuts_nothing(instance: &ResidentInstance) -> bool {
    instance.colour[3] >= 1.0 && instance.keep[0] <= -1.0e38 && instance.keep[1] >= 1.0e38
}

fn instance_bytes(instance: &ResidentInstance, lights: u64, out: &mut Vec<u8>) {
    let mut record = [0u8; INSTANCE_STRIDE as usize];
    let floats = instance
        .rows
        .iter()
        .flatten()
        .chain(&instance.colour)
        .chain(&instance.sway)
        .chain(&instance.lod_right)
        .chain(std::iter::once(&instance.morph))
        .chain(&instance.keep)
        .chain(std::iter::once(&instance.glow));
    for (slot, f) in record.chunks_exact_mut(4).zip(floats) {
        slot.copy_from_slice(&f.to_le_bytes());
    }
    let words = INSTANCE_STRIDE as usize - 8;
    record[words..words + 4].copy_from_slice(&(lights as u32).to_le_bytes());
    record[words + 4..].copy_from_slice(&((lights >> 32) as u32).to_le_bytes());
    out.extend_from_slice(&record);
}

/// The material groups' layout: the block, three maps and a sampler.
fn material_layout(device: &wgpu::Device) -> wgpu::BindGroupLayout {
    let texture = |binding: u32| wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable: true },
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled: false,
        },
        count: None,
    };
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("instanced material"),
        entries: &[
            wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: NonZeroU64::new(MATERIAL_BLOCK),
                },
                count: None,
            },
            texture(1),
            texture(2),
            texture(3),
            wgpu::BindGroupLayoutEntry {
                binding: 4,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                count: None,
            },
        ],
    })
}

/// A map on the device with its levels, and the bytes it holds.
fn map_view(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    map: &Map,
    format: wgpu::TextureFormat,
    colour: bool,
    keyed: bool,
) -> (wgpu::TextureView, u64) {
    let (levels, bytes) = if map.levels > 1 {
        (map.levels, std::borrow::Cow::Borrowed(map.rgba.as_slice()))
    } else {
        let (levels, chain) =
            image_look::mip_chain(map.width, map.height, &map.rgba, colour, keyed);
        (levels, std::borrow::Cow::Owned(chain))
    };
    // `MERCS_DRESSING_MAP_SKIP`: the map from a smaller level on.
    let (mut width, mut height, mut levels, mut from) = (map.width, map.height, levels, 0usize);
    for _ in 0..dressing_map_skip() {
        if levels <= 1 {
            break;
        }
        from += (width * height * 4) as usize;
        (width, height, levels) = ((width / 2).max(1), (height / 2).max(1), levels - 1);
    }
    let bytes = &bytes[from.min(bytes.len())..];
    let texture = image_look::upload(device, queue, width, height, levels, format, bytes);
    (
        texture.create_view(&wgpu::TextureViewDescriptor::default()),
        bytes.len() as u64,
    )
}

/// **`MERCS_DRESSING_MAP_SKIP=<levels>`**, for measuring (the Mali lane's
/// second session): the dressing's maps (the props' and the plants') go to
/// the device from that level of their chain on, a quarter of the bytes a
/// level, so a timed flight says what their memory costs a frame. **Not a
/// setting**: the maps are drawn that much coarser. Unset, whole.
fn dressing_map_skip() -> u32 {
    static READ: std::sync::OnceLock<u32> = std::sync::OnceLock::new();
    *READ.get_or_init(|| {
        std::env::var("MERCS_DRESSING_MAP_SKIP")
            .ok()
            .and_then(|v| v.trim().parse::<u32>().ok())
            .map_or(0, |n| n.min(4))
    })
}

/// One material's group on the device, and the bytes its maps hold.
fn material_group(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    layout: &wgpu::BindGroupLayout,
    material: Option<&InstancedMaterial>,
    linear_light: bool,
) -> (wgpu::BindGroup, u64) {
    use wgpu::util::DeviceExt;
    let white = Map::flat([255; 4]);
    let flat_normal = Map::flat([128, 128, 255, 255]);
    let flat_orm = Map::flat([255, 255, 0, 255]);
    let format = wgpu::TextureFormat::Rgba8Unorm;
    let cutout = material.is_some_and(|m| m.cutout);
    let (albedo, a) = map_view(
        device,
        queue,
        material.map_or(&white, |m| &m.albedo),
        if linear_light {
            wgpu::TextureFormat::Rgba8UnormSrgb
        } else {
            format
        },
        true,
        cutout,
    );
    let (normal, n) = map_view(
        device,
        queue,
        material
            .and_then(|m| m.normal.as_ref())
            .unwrap_or(&flat_normal),
        format,
        false,
        false,
    );
    let (orm, o) = map_view(
        device,
        queue,
        material.and_then(|m| m.orm.as_ref()).unwrap_or(&flat_orm),
        format,
        false,
        false,
    );
    let flag = |on: bool| if on { 1.0f32 } else { 0.0 };
    let block: [f32; 4] = material.map_or([0.0; 4], |m| {
        [flag(m.cutout), flag(m.card), flag(m.mapped), m.highlight]
    });
    let block_bytes: Vec<u8> = block.iter().flat_map(|f| f.to_le_bytes()).collect();
    let uniform = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("instanced material"),
        contents: &block_bytes,
        usage: wgpu::BufferUsages::UNIFORM,
    });
    let address = if material.is_none_or(|m| m.tiles) {
        wgpu::AddressMode::Repeat
    } else {
        wgpu::AddressMode::ClampToEdge
    };
    let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
        label: Some("instanced material"),
        address_mode_u: address,
        address_mode_v: address,
        address_mode_w: address,
        mag_filter: wgpu::FilterMode::Linear,
        min_filter: wgpu::FilterMode::Linear,
        mipmap_filter: wgpu::FilterMode::Linear,
        anisotropy_clamp: dressing_anisotropy(),
        ..wgpu::SamplerDescriptor::default()
    });
    let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("instanced material"),
        layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: uniform.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::TextureView(&albedo),
            },
            wgpu::BindGroupEntry {
                binding: 2,
                resource: wgpu::BindingResource::TextureView(&normal),
            },
            wgpu::BindGroupEntry {
                binding: 3,
                resource: wgpu::BindingResource::TextureView(&orm),
            },
            wgpu::BindGroupEntry {
                binding: 4,
                resource: wgpu::BindingResource::Sampler(&sampler),
            },
        ],
    });
    (group, a + n + o)
}

/// The most of the dressing's bytes staged at once as it goes up
/// ([`Hardware::upload_instanced_with`]).
const STAGED_LOT: u64 = 32 << 20;

impl Hardware {
    /// **Hold `meshes` for instanced draws**, replacing whatever was held;
    /// a draw names a mesh by its index here. Every mesh takes the white
    /// texel. An error is the reason.
    pub fn upload_instanced(&mut self, meshes: &[InstancedMesh<'_>]) -> Result<usize, String> {
        self.upload_instanced_with(meshes, &[], 0)
    }

    /// The key the held set was uploaded under, if one is held.
    #[must_use]
    pub fn instanced_key(&self) -> Option<u64> {
        self.instanced.as_ref().map(|held| held.key)
    }

    /// The bytes the held materials' maps take on the device.
    #[must_use]
    pub fn instanced_material_bytes(&self) -> u64 {
        self.instanced
            .as_ref()
            .map_or(0, |held| held.material_bytes)
    }

    /// **Hold `meshes` and their `materials` for instanced draws** (D3),
    /// under `key`, replacing whatever was held: each mesh is drawn in the
    /// material its `material` names. An error is the reason.
    pub fn upload_instanced_with(
        &mut self,
        meshes: &[InstancedMesh<'_>],
        materials: &[InstancedMaterial],
        key: u64,
    ) -> Result<usize, String> {
        self.instanced = None;
        // The foliage's pipelines are made beside this set's.
        self.foliage = None;
        let mut vertex_bytes: Vec<u8> = Vec::new();
        let mut index_bytes: Vec<u8> = Vec::new();
        let mut held = Vec::with_capacity(meshes.len());
        let mut vertex_count = 0u32;
        let mut index_count = 0u32;
        for (k, mesh) in meshes.iter().enumerate() {
            // A load turns the window's loop between pieces (ADR 0315).
            crate::flight_loading::breathe();
            let count = mesh.positions.len();
            if mesh.normals.len() != count
                || mesh.uvs.len() != count
                || !(mesh.sway.is_empty() || mesh.sway.len() == count)
            {
                return Err(format!("mesh {k}: its attributes differ in length"));
            }
            if let Some(index) = mesh.indices.iter().find(|&&i| i as usize >= count) {
                return Err(format!("mesh {k}: index {index} past its {count} vertices"));
            }
            if let Some(m) = &mesh.morph
                && (m.positions.len() != count
                    || m.normals.len() != count
                    || m.uvs.len() != count
                    || m.sway.len() != count)
            {
                return Err(format!("mesh {k}: its morph targets differ in length"));
            }
            for v in 0..count {
                let sway = mesh.sway.get(v).copied().unwrap_or(0.0);
                // A mesh without targets morphs onto itself.
                let (to, to_sway, to_normal, to_uv) = match &mesh.morph {
                    Some(m) => (m.positions[v], m.sway[v], m.normals[v], m.uvs[v]),
                    None => (mesh.positions[v], sway, mesh.normals[v], mesh.uvs[v]),
                };
                for f in mesh.positions[v]
                    .iter()
                    .chain(&mesh.normals[v])
                    .chain(&mesh.uvs[v])
                    .chain(std::iter::once(&sway))
                    .chain(std::iter::once(&mesh.ground))
                    .chain(&to)
                    .chain(std::iter::once(&to_sway))
                    .chain(&to_normal)
                    .chain(&to_uv)
                {
                    vertex_bytes.extend_from_slice(&f.to_le_bytes());
                }
            }
            for i in mesh.indices {
                index_bytes.extend_from_slice(&i.to_le_bytes());
            }
            let (reach, sway_most) = mesh_reach(mesh);
            held.push(Held {
                indices: index_count..index_count + mesh.indices.len() as u32,
                base_vertex: vertex_count as i32,
                material: (mesh.material as usize).min(materials.len()),
                reach,
                sway_most,
                solid: !materials
                    .get(mesh.material as usize)
                    .is_some_and(|m| m.cutout),
            });
            vertex_count += count as u32;
            index_count += mesh.indices.len() as u32;
        }
        if index_count == 0 {
            return Ok(0);
        }
        let device = &self.gpu.device;
        device.push_error_scope(wgpu::ErrorFilter::Validation);
        let [mut map_entry, mut compare_entry] = shadow_map::layout_entries();
        // The foliage's vertex stage reads the map once a plant (ADR 0209,
        // `foliage.wgsl`): under its lever, and only then, the dressing's
        // group shows the map to both stages.
        if mercs_dressing::foliage::chosen() {
            map_entry.visibility |= wgpu::ShaderStages::VERTEX;
            compare_entry.visibility |= wgpu::ShaderStages::VERTEX;
        }
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("instanced"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: true,
                        min_binding_size: NonZeroU64::new(FRAME_SIZE),
                    },
                    count: None,
                },
                map_entry,
                compare_entry,
            ],
        });
        crate::flight_loading::breathe();
        let source = shader_source(self.gpu.look.linear_light(), image_look::exposure());
        super::world::module_out("instanced", &source);
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("instanced.wgsl"),
            source: wgpu::ShaderSource::Wgsl(source.into()),
        });
        println!(
            "dressing light space: {}; fog in the same space; exposure {}",
            if self.gpu.look.linear_light() {
                "linear"
            } else {
                "srgb"
            },
            image_look::exposure()
        );
        let material_layout = material_layout(device);
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("instanced"),
            bind_group_layouts: &[&layout, &material_layout],
            push_constant_ranges: &[],
        });
        crate::flight_loading::breathe();
        let pipeline = device.render_pipeline_cached(&wgpu::RenderPipelineDescriptor {
            label: Some("instanced"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("vs_main"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                buffers: &[
                    wgpu::VertexBufferLayout {
                        array_stride: VERTEX_STRIDE,
                        step_mode: wgpu::VertexStepMode::Vertex,
                        attributes: &VERTEX_ATTRIBUTES,
                    },
                    wgpu::VertexBufferLayout {
                        array_stride: INSTANCE_STRIDE,
                        step_mode: wgpu::VertexStepMode::Instance,
                        attributes: &INSTANCE_ATTRIBUTES,
                    },
                ],
            },
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                cull_mode: None,
                ..wgpu::PrimitiveState::default()
            },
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
                entry_point: Some("fs_main"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: FRAME_FORMAT,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview: None,
            cache: None,
        });
        // **The modern shadows' caster** (N18): the same vertex stage, the
        // sway and a card's turn included, into a cascade's depth; its
        // fragment stage only cuts where the copy draws nothing.
        let caster_with = |label: &str, fragment: Option<wgpu::FragmentState<'_>>| {
            crate::flight_loading::breathe();
            device.render_pipeline_cached(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(&pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &module,
                    entry_point: Some("vs_main"),
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                    buffers: &[
                        wgpu::VertexBufferLayout {
                            array_stride: VERTEX_STRIDE,
                            step_mode: wgpu::VertexStepMode::Vertex,
                            attributes: &VERTEX_ATTRIBUTES,
                        },
                        wgpu::VertexBufferLayout {
                            array_stride: INSTANCE_STRIDE,
                            step_mode: wgpu::VertexStepMode::Instance,
                            attributes: &INSTANCE_ATTRIBUTES,
                        },
                    ],
                },
                primitive: shadow_map::caster_primitive(),
                depth_stencil: Some(shadow_map::caster_depth()),
                multisample: wgpu::MultisampleState::default(),
                fragment,
                multiview: None,
                cache: None,
            })
        };
        let caster = self.gpu.shadow.live().then(|| {
            caster_with(
                "instanced caster",
                Some(wgpu::FragmentState {
                    module: &module,
                    entry_point: Some("fs_shadow"),
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                    targets: &[],
                }),
            )
        });
        let caster_depth = (self.gpu.shadow.live() && caster_depth_on())
            .then(|| caster_with("instanced caster, depth only", None));
        let shadow = self.gpu.shadow.binding();
        use wgpu::util::DeviceExt;
        let vertices = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("instanced vertices"),
            contents: &vertex_bytes,
            usage: wgpu::BufferUsages::VERTEX,
        });
        let indices = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("instanced indices"),
            contents: &index_bytes,
            usage: wgpu::BufferUsages::INDEX,
        });
        let frames = buffer(
            device,
            "instanced frames",
            4 * FRAME_SLOT,
            wgpu::BufferUsages::UNIFORM,
        );
        let instances = buffer(
            device,
            "instanced copies",
            1024 * INSTANCE_STRIDE,
            wgpu::BufferUsages::VERTEX,
        );
        let caster_group = group(device, &layout, &frames, shadow.caster_entries());
        let group = group(device, &layout, &frames, shadow.entries());
        // One group a material, then the white texel's for the rest.
        let mut material_bytes = 0;
        let mut groups = Vec::with_capacity(materials.len() + 1);
        // **Their staging copies let go a lot at a time** ([`STAGED_LOT`]),
        // the meshes' first: a city's are 285 MB held to the load's end
        // otherwise, which a phone's graphics driver gave back in one step
        // three seconds into the flight, the frame there waiting 80 to 115 ms.
        let let_go = |what: &str| {
            if let Err(error) = super::gpu_wait::settle(device, &self.gpu.queue, what) {
                println!("renderer: dressing: the device did not finish an upload: {error}");
            }
        };
        let mut staged = (vertex_bytes.len() + index_bytes.len()) as u64;
        for material in materials.iter().map(Some).chain([None]) {
            crate::flight_loading::breathe();
            if staged >= STAGED_LOT {
                let_go("putting the dressing up");
                staged = 0;
            }
            let (made, bytes) = material_group(
                device,
                &self.gpu.queue,
                &material_layout,
                material,
                self.gpu.look.linear_light(),
            );
            material_bytes += bytes;
            staged += bytes;
            groups.push(made);
        }
        let instanced = Instanced {
            pipeline,
            caster,
            caster_depth,
            shadow,
            caster_group,
            layout,
            material_layout,
            group,
            frames,
            instances,
            vertices,
            indices,
            meshes: held,
            materials: groups,
            key,
            material_bytes,
            ground: [0.0; GROUND_FLOATS],
        };
        if let Some(error) = block_on(device.pop_error_scope()) {
            return Err(format!("the instanced pipeline was refused: {error}"));
        }
        let count = instanced.meshes.len();
        self.instanced = Some(instanced);
        Ok(count)
    }

    pub(super) fn holds_instanced(&self) -> bool {
        self.instanced.is_some()
    }

    /// **The low cover drawn into the ground or not** ([`GroundBlend`])
    /// from the next call on, for the set held now; `None` draws every
    /// copy as before. A set put on afterwards starts with none.
    pub fn set_instanced_ground(&mut self, blend: Option<GroundBlend>) {
        if let Some(held) = &mut self.instanced {
            held.ground = blend.map_or([0.0; GROUND_FLOATS], |b| b.floats());
        }
    }

    /// Record one call's batches into the pass: the frame's block, a record
    /// a copy, and one command for the lot. A batch naming a mesh the device
    /// does not hold draws nothing.
    pub(super) fn record_instances(
        &mut self,
        frame: &ResidentWorldFrame<'_>,
        wind: Wind,
        batches: &[InstanceBatch<'_>],
    ) -> bool {
        let Some(held) = &self.instanced else {
            return false;
        };
        let mut ground = held.ground;
        ground[15] = f32::from(u8::from(self.mask_sheen_plants()));
        let pending = &mut self.pass.instanced;
        let floats = frame_floats(
            frame,
            wind,
            self.viewport.depth_range,
            &self.lamps,
            &self.shadow.floats_for("dressing"),
            &ground,
        );
        let at = pending.frames.len().div_ceil(256) * 256;
        pending.frames.resize(at, 0);
        for f in &floats {
            pending.frames.extend_from_slice(&f.to_le_bytes());
        }
        pending.frames.resize(at + FRAME_SLOT as usize, 0);
        // **The lights each copy takes** (ADR 0147), or every one with the
        // lever off.
        let began = super::light_cull::stats_on().then(std::time::Instant::now);
        let field = copies_field(frame, &self.lamps);
        let (mut marked, mut copies) = (0u64, 0u64);
        let every = if super::light_cull::on() {
            None
        } else {
            let points = frame.lighting.dynamic.len().min(MAX_LIGHTS);
            let lamps = self.lamps.len().min(super::lamp_light::MOST);
            Some(super::light_cull::all(points) | (super::light_cull::all(lamps) << 32))
        };
        let mut pieces = Vec::with_capacity(batches.len());
        // **A cascade's whole copies first** (`CASTER_DEPTH_LEVER`): while
        // the casters are recorded, a solid mesh's copies that cut nothing
        // are written ahead of the rest of its batch, so the caster draws
        // them with no fragment stage. A view's order is left as it was.
        let sorting = held.caster_depth.is_some() && self.shadow.recording();
        let mut solid = Vec::new();
        for batch in batches {
            let mesh = batch.mesh as usize;
            if mesh >= held.meshes.len() || batch.instances.is_empty() {
                continue;
            }
            let first = (pending.instances.len() as u64 / INSTANCE_STRIDE) as u32;
            pending
                .instances
                .reserve(batch.instances.len() * INSTANCE_STRIDE as usize);
            let held_mesh = &held.meshes[mesh];
            let ordered: Vec<&ResidentInstance> = if sorting && held_mesh.solid {
                let (whole, cut): (Vec<_>, Vec<_>) =
                    batch.instances.iter().partition(|i| cuts_nothing(i));
                solid.push(whole.len() as u32);
                whole.into_iter().chain(cut).collect()
            } else {
                if sorting {
                    solid.push(0);
                }
                batch.instances.iter().collect()
            };
            for instance in ordered {
                let lights = match every {
                    Some(every) => every,
                    None if field.is_empty() => 0,
                    None => {
                        let (centre, radius) = copy_ball(instance, held_mesh, &wind);
                        field.mask(centre, radius)
                    }
                };
                marked += u64::from(lights.count_ones());
                copies += 1;
                instance_bytes(instance, lights, &mut pending.instances);
            }
            pieces.push((mesh, first..first + batch.instances.len() as u32));
        }
        if let Some(began) = began {
            // The whole recording, the copies' records with it.
            super::light_cull::record(
                super::light_cull::Kind::Copies,
                copies,
                (frame.lighting.dynamic.len().min(MAX_LIGHTS)
                    + self.lamps.len().min(super::lamp_light::MOST)) as u64,
                marked,
                began.elapsed().as_secs_f64(),
            );
        }
        if sorting {
            static SAID: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
            let whole: u64 = solid.iter().map(|&n| u64::from(n)).sum();
            if whole > 0 && !SAID.swap(true, std::sync::atomic::Ordering::Relaxed) {
                println!(
                    "instanced: the props' casters, {whole} of a cascade's {copies} copies drawn with no fragment stage ({CASTER_DEPTH_LEVER})"
                );
            }
        }
        self.pass.commands.push(Command::Instanced(Recorded {
            frame: at as u32,
            pieces,
            solid,
            foliage: None,
        }));
        true
    }

    /// Put the pass's blocks in their buffers, growing them and the bind
    /// group when the pass outgrew them.
    pub(super) fn upload_instanced_pass(&mut self) {
        let Some(held) = &mut self.instanced else {
            return;
        };
        let pending = &self.pass.instanced;
        if pending.frames.is_empty() {
            return;
        }
        let device = &self.gpu.device;
        if pending.frames.len() as u64 > held.frames.size() {
            held.frames = buffer(
                device,
                "instanced frames",
                (pending.frames.len() as u64).next_power_of_two(),
                wgpu::BufferUsages::UNIFORM,
            );
            held.bind(device);
        }
        if pending.instances.len() as u64 > held.instances.size() {
            held.instances = buffer(
                device,
                "instanced copies",
                (pending.instances.len() as u64).next_power_of_two(),
                wgpu::BufferUsages::VERTEX,
            );
        }
        self.gpu
            .queue
            .write_buffer(&held.frames, 0, &pending.frames);
        if !pending.instances.is_empty() {
            self.gpu
                .queue
                .write_buffer(&held.instances, 0, &pending.instances);
        }
    }

    /// Replay one recorded call in the world's render pass. Leaves the
    /// pass's pipeline, bind group and buffers changed.
    pub(super) fn encode_instanced(&self, pass: &mut wgpu::RenderPass<'_>, recorded: &Recorded) {
        let pass = &mut crate::hardware::pass_census::In::new(pass, "instanced encode_instanced");
        let Some(held) = &self.instanced else {
            return;
        };
        // The foliage's cells (ADR 0209), a call of their own.
        if let Some(foliage) = &recorded.foliage {
            self.encode_foliage(pass, held, recorded.frame, foliage);
        }
        if recorded.pieces.is_empty() {
            return;
        }
        pass.set_pipeline(&held.pipeline);
        pass.set_bind_group(0, &held.group, &[recorded.frame]);
        pass.set_vertex_buffer(0, held.vertices.slice(..));
        pass.set_vertex_buffer(1, held.instances.slice(..));
        pass.set_index_buffer(held.indices.slice(..), wgpu::IndexFormat::Uint32);
        let mut bound = None;
        #[allow(clippy::cast_precision_loss)]
        crate::lit_split::tally("n: draws instanced", recorded.pieces.len() as f64);
        for (mesh, instances) in &recorded.pieces {
            let mesh = &held.meshes[*mesh];
            if bound != Some(mesh.material) {
                pass.set_bind_group(1, &held.materials[mesh.material], &[]);
                bound = Some(mesh.material);
            }
            pass.draw_indexed(mesh.indices.clone(), mesh.base_vertex, instances.clone());
        }
    }

    /// The triangles a recorded call casts (N18): each batch's mesh times
    /// its copies.
    pub(super) fn instanced_caster_triangles(&self, recorded: &Recorded) -> u64 {
        let Some(held) = &self.instanced else {
            return 0;
        };
        recorded
            .pieces
            .iter()
            .map(|(mesh, copies)| {
                let mesh = &held.meshes[*mesh];
                u64::from(mesh.indices.end - mesh.indices.start) / 3
                    * u64::from(copies.end - copies.start)
            })
            .sum()
    }

    /// **Replay one recorded call into a cascade of the shadow map** (N18):
    /// every batch through the caster, its material bound for the cut-out.
    pub(super) fn encode_instanced_caster(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        recorded: &Recorded,
    ) {
        let pass =
            &mut crate::hardware::pass_census::In::new(pass, "instanced encode_instanced_caster");
        let Some(held) = &self.instanced else {
            return;
        };
        let Some(caster) = &held.caster else {
            return;
        };
        if recorded.pieces.is_empty() {
            return;
        }
        pass.set_bind_group(0, &held.caster_group, &[recorded.frame]);
        pass.set_vertex_buffer(0, held.vertices.slice(..));
        pass.set_vertex_buffer(1, held.instances.slice(..));
        pass.set_index_buffer(held.indices.slice(..), wgpu::IndexFormat::Uint32);
        let mut bound = None;
        #[allow(clippy::cast_precision_loss)]
        crate::lit_split::tally("n: draws instanced shadow", recorded.pieces.len() as f64);
        // The whole copies first, with no fragment stage (the depth they
        // leave is the same in any order); then every other copy cut.
        let sorted = recorded.solid.len() == recorded.pieces.len();
        let whole = |k: usize| if sorted { recorded.solid[k] } else { 0 };
        if let Some(depth) = held.caster_depth.as_ref().filter(|_| sorted) {
            pass.set_pipeline(depth);
            for (k, (mesh, instances)) in recorded.pieces.iter().enumerate() {
                let n = whole(k);
                if n == 0 {
                    continue;
                }
                let mesh = &held.meshes[*mesh];
                if bound != Some(mesh.material) {
                    pass.set_bind_group(1, &held.materials[mesh.material], &[]);
                    bound = Some(mesh.material);
                }
                pass.draw_indexed(
                    mesh.indices.clone(),
                    mesh.base_vertex,
                    instances.start..instances.start + n,
                );
            }
        }
        pass.set_pipeline(caster);
        for (k, (mesh, instances)) in recorded.pieces.iter().enumerate() {
            let rest = instances.start + whole(k)..instances.end;
            if rest.is_empty() {
                continue;
            }
            let mesh = &held.meshes[*mesh];
            if bound != Some(mesh.material) {
                pass.set_bind_group(1, &held.materials[mesh.material], &[]);
                bound = Some(mesh.material);
            }
            pass.draw_indexed(mesh.indices.clone(), mesh.base_vertex, rest);
        }
    }
}

/// `MERCS_DRESSING_ANISOTROPY=<1..16>`: the anisotropic taps the dressing's
/// material sampler (the props and the plants) allows; unset, the most,
/// [`image_look::ANISOTROPY`] (the android lane's Mali work, 2026-11-27: a
/// lever to measure the plants' fragment stage by).
fn dressing_anisotropy() -> u16 {
    std::env::var("MERCS_DRESSING_ANISOTROPY")
        .ok()
        .and_then(|v| v.trim().parse::<u16>().ok())
        .map_or(image_look::ANISOTROPY, |n| {
            n.clamp(1, image_look::ANISOTROPY)
        })
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use mercs_render::device::Device;
    use mercs_render::math::{Mat4, Vec3};

    /// `MERCS_CASTER_DEPTH_ONLY`: on only when asked; a copy casts with no
    /// fragment stage only whole and kept whole.
    #[test]
    fn the_depth_only_caster_takes_whole_copies_alone() {
        assert_eq!(caster_depth_from(None), cfg!(target_os = "android"));
        assert!(caster_depth_from(Some(" ON ")));
        assert!(caster_depth_from(Some("1")));
        assert!(!caster_depth_from(Some("off")));
        let copy = |coverage: f32, keep: [f32; 2]| ResidentInstance {
            rows: [
                [1.0, 0.0, 0.0, 0.0],
                [0.0, 1.0, 0.0, 0.0],
                [0.0, 0.0, 1.0, 0.0],
            ],
            colour: [1.0, 1.0, 1.0, coverage],
            sway: [0.0, 0.0],
            lod_right: [1.0, 0.0],
            morph: 0.0,
            keep,
            glow: 0.0,
        };
        let all = mercs_render::device::KEEP_ALL;
        assert!(cuts_nothing(&copy(1.0, all)));
        // Fading in or out, or a stump's keep: the fragment stage cuts.
        assert!(!cuts_nothing(&copy(0.6, all)));
        assert!(!cuts_nothing(&copy(-0.3, all)));
        assert!(!cuts_nothing(&copy(1.0, [-3.0e38, 120.0])));
        assert!(!cuts_nothing(&copy(1.0, [50.0, 3.0e38])));
    }
    use mercs_render::raster::{Fog, Lighting};
    use mercs_render::texture::SkyAnimation;

    /// **A GPU test that outlives its deadline ends the process**, as the
    /// world's do (`hardware::world`'s tests): a stalled GPU otherwise holds
    /// every other process's device with it.
    struct Watchdog(std::sync::mpsc::Sender<()>);

    fn watchdog(test: &'static str) -> Watchdog {
        const LIMIT: std::time::Duration = std::time::Duration::from_secs(120);
        let (done, wait) = std::sync::mpsc::channel::<()>();
        std::thread::spawn(move || {
            if let Err(std::sync::mpsc::RecvTimeoutError::Timeout) = wait.recv_timeout(LIMIT) {
                eprintln!("{test}: no result in {LIMIT:?}; aborting to release the GPU");
                std::process::abort();
            }
        });
        Watchdog(done)
    }

    impl Drop for Watchdog {
        fn drop(&mut self) {
            let _ = self.0.send(());
        }
    }

    /// **About the eye, in `f64`**: a copy 600,000 units out, seen from a
    /// quarter of a unit away, stands a quarter of a unit away.
    #[test]
    fn a_far_copy_is_placed_about_the_eye_exactly() {
        let rows = [
            [0.0, 0.0, 2.0, 600_000.25],
            [0.0, 2.0, 0.0, 10.0],
            [-2.0, 0.0, 0.0, -600_000.5],
        ];
        let placed = about_eye(rows, [600_000.0, 10.0, -600_000.0]);
        assert_eq!(placed[0], [0.0, 0.0, 2.0, 0.25]);
        assert_eq!(placed[1], [0.0, 2.0, 0.0, 0.0]);
        assert_eq!(placed[2], [-2.0, 0.0, 0.0, -0.5]);
        // The layout is the shader's: the strides are the attributes'.
        let sum = |a: &[wgpu::VertexAttribute]| a.iter().map(|a| a.format.size()).sum::<u64>();
        assert_eq!(sum(&VERTEX_ATTRIBUTES), VERTEX_STRIDE);
        assert_eq!(sum(&INSTANCE_ATTRIBUTES), INSTANCE_STRIDE);
        assert_eq!(INSTANCE_STRIDE, 108);
        // ADR 0147: the lights' two words last, after the spare float.
        assert_eq!(INSTANCE_ATTRIBUTES[8].offset, 100);
        assert_eq!(INSTANCE_ATTRIBUTES[8].shader_location, 15);
        assert_eq!(INSTANCE_ATTRIBUTES[7].offset, 84);
        assert_eq!(INSTANCE_ATTRIBUTES[7].shader_location, 14);
        assert_eq!(INSTANCE_ATTRIBUTES[5].offset, 72);
        assert_eq!(INSTANCE_ATTRIBUTES[5].shader_location, 9);
        assert_eq!(INSTANCE_ATTRIBUTES[6].offset, 80);
        assert_eq!(INSTANCE_ATTRIBUTES[6].shader_location, 13);
        // The sway weight and the mesh's ground term (ADR 0206 section 6)
        // a `vec2` each vertex.
        assert_eq!(VERTEX_STRIDE, 76);
        assert_eq!(VERTEX_ATTRIBUTES[4].offset, 40);
        assert_eq!(VERTEX_ATTRIBUTES[6].shader_location, 12);
        // Then the low cover's ground terms (four vec4s, ADR 0206 section
        // 6), the blasts (two vec4s each), the point lights, the street
        // lamps, then the modern shadows' terms (N18): four matrices, seven
        // vec4s; and last the mist's layer of fog (ADR 0207): five vec4s.
        assert_eq!(FRAME_SIZE, 208 + 64 + 256 + 16 + 1024 + 528 + 784 + 80);
        assert!(SHADER.contains("const MAX_LIGHTS: u32 = 32u;"));
        assert!(SHADER.contains("lights: array<vec4<f32>, 64>,"));
        assert_eq!(MAX_LIGHTS, 32);
        assert!(SHADER.contains("const MAX_BLASTS: u32 = 8u;"));
        assert!(SHADER.contains("blasts: array<vec4<f32>, 16>,"));
        assert_eq!(MAX_WIND_BLASTS, 8);
    }

    /// A mesh's attributes, owned.
    struct Owned {
        positions: Vec<[f32; 3]>,
        normals: Vec<[f32; 3]>,
        uvs: Vec<[f32; 2]>,
        sway: Vec<f32>,
        indices: Vec<u32>,
    }

    impl Owned {
        fn mesh(&self) -> InstancedMesh<'_> {
            InstancedMesh {
                positions: &self.positions,
                normals: &self.normals,
                uvs: &self.uvs,
                sway: &self.sway,
                indices: &self.indices,
                material: 0,
                morph: None,
                ground: 0.0,
            }
        }
    }

    /// A cone of `sides` sides, `height` tall and `radius` wide at its
    /// foot, its sway weight rising from 0 at the foot to 1 at the tip
    /// (`rigid`: none).
    fn cone(sides: usize, height: f32, radius: f32, rigid: bool) -> Owned {
        let mut out = Owned {
            positions: Vec::new(),
            normals: Vec::new(),
            uvs: Vec::new(),
            sway: Vec::new(),
            indices: Vec::new(),
        };
        for k in 0..sides {
            let a = k as f32 / sides as f32 * std::f32::consts::TAU;
            let b = (k + 1) as f32 / sides as f32 * std::f32::consts::TAU;
            let base = out.positions.len() as u32;
            let mid = (a + b) * 0.5;
            let normal = [mid.cos(), radius / height, mid.sin()];
            for (p, s) in [
                ([radius * a.cos(), 0.0, radius * a.sin()], 0.0),
                ([0.0, height, 0.0], 1.0),
                ([radius * b.cos(), 0.0, radius * b.sin()], 0.0),
            ] {
                out.positions.push(p);
                out.normals.push(normal);
                out.uvs.push([s, s]);
                if !rigid {
                    out.sway.push(s);
                }
            }
            out.indices.extend([base, base + 1, base + 2]);
        }
        out
    }

    /// The copies of the equality test: an 8 × 8 field far from the origin,
    /// each turned, scaled, coloured and phased its own way.
    fn field(eye: [f64; 3]) -> Vec<ResidentInstance> {
        (0..64)
            .map(|k| {
                let (row, column) = (f64::from(k / 8), f64::from(k % 8));
                let angle = f64::from(k) * 0.37;
                let scale = 0.6 + f64::from(k % 5) * 0.2;
                let (s, c) = angle.sin_cos();
                let at = [
                    eye[0] - 3_500.0 + column * 1_000.0,
                    -150.0 + f64::from(k % 3) * 40.0,
                    eye[2] - 2_500.0 - row * 1_200.0,
                ];
                let rows = [
                    [scale * c, 0.0, scale * s, at[0]],
                    [0.0, scale, 0.0, at[1]],
                    [-scale * s, 0.0, scale * c, at[2]],
                ];
                ResidentInstance {
                    rows: about_eye(rows, eye),
                    colour: [
                        0.3 + (k % 7) as f32 * 0.1,
                        0.9 - (k % 4) as f32 * 0.15,
                        0.2 + (k % 3) as f32 * 0.2,
                        1.0,
                    ],
                    sway: [40.0, k as f32 * 0.9],
                    lod_right: [1.0, 0.0],
                    morph: 0.0,
                    keep: mercs_render::device::KEEP_ALL,
                    glow: 0.0,
                }
            })
            .collect()
    }

    /// The camera of the GPU tests, about the eye.
    fn frame_at<'a>(eye: Vec3, forward: Vec3, aspect: f32) -> ResidentWorldFrame<'a> {
        let projection = Mat4::perspective(1.0, aspect, 100.0, 4_000_000.0);
        ResidentWorldFrame {
            view_projection: projection.multiply(Mat4::look_along(
                Vec3::new(0.0, 0.0, 0.0),
                forward.normalised(),
                Vec3::new(0.0, 1.0, 0.0),
            )),
            eye,
            lighting: Lighting::default(),
            fog: Some(Fog {
                distance: 14_000.0,
                colour: [90, 100, 110],
                scale: 0.8,
                curve: mercs_render::raster::FogCurve::Linear,
                layer: None,
            }),
            far: f32::INFINITY,
            backface: true,
            sky: SkyAnimation::STILL,
            floor_texels: None,
        }
    }

    /// **N copies drawn instanced equal N separate draws, pixel for
    /// pixel**: 64 copies of two meshes (a cone that sways and a rigid
    /// one), far from the origin, each turned, scaled, coloured and phased
    /// its own way, under a wind and the fog, drawn as two instanced draws
    /// and as 64 calls of one copy each. **The controls**: the frame is
    /// covered well beyond its background, and moving one copy by three
    /// units changes it.
    #[test]
    #[ignore = "needs a GPU or a fallback adapter"]
    fn n_copies_drawn_instanced_equal_n_separate_draws() {
        let _watchdog = watchdog("n_copies_drawn_instanced_equal_n_separate_draws");
        let (width, height) = (480u32, 270u32);
        let eye = Vec3::new(250_000.0, 300.0, -180_000.0);
        let eye64 = [f64::from(eye.x), f64::from(eye.y), f64::from(eye.z)];
        let swaying = cone(9, 2_400.0, 500.0, false);
        let rigid = cone(4, 900.0, 700.0, true);
        let mut device = Hardware::headless(width, height).expect("an adapter");
        let held = device
            .upload_instanced(&[swaying.mesh(), rigid.mesh()])
            .expect("held");
        assert_eq!(held, 2);
        let frame = frame_at(
            eye,
            Vec3::new(0.1, -0.12, -1.0),
            width as f32 / height as f32,
        );
        let wind = Wind {
            direction: [0.6, 0.8],
            seconds: 1.7,
            frequency: 0.4,
            ..Wind::default()
        };
        let copies = field(eye64);
        let background = [12, 34, 56, 255];
        let mut draw = |calls: &[Vec<InstanceBatch<'_>>]| {
            assert_eq!(device.begin_frame(background), Ok(true));
            for batches in calls {
                assert!(device.draw_instances(&frame, wind, batches));
            }
            device.frame_boundary();
            device.read_back().expect("a read-back").colour
        };
        fn two(copies: &[ResidentInstance]) -> Vec<Vec<InstanceBatch<'_>>> {
            vec![vec![
                InstanceBatch {
                    mesh: 0,
                    instances: &copies[..40],
                },
                InstanceBatch {
                    mesh: 1,
                    instances: &copies[40..],
                },
            ]]
        }
        let instanced = draw(&two(&copies));
        let separate: Vec<Vec<InstanceBatch<'_>>> = copies
            .iter()
            .enumerate()
            .map(|(k, copy)| {
                vec![InstanceBatch {
                    mesh: u32::from(k >= 40),
                    instances: std::slice::from_ref(copy),
                }]
            })
            .collect();
        let separate = draw(&separate);
        let mut moved = copies.clone();
        moved[13].rows[0][3] += 3.0;
        let control = draw(&two(&moved));
        let differing = |a: &[[u8; 4]], b: &[[u8; 4]]| {
            a.iter().zip(b).filter(|(a, b)| a[..3] != b[..3]).count()
        };
        let covered = instanced
            .iter()
            .filter(|c| c[..3] != background[..3])
            .count();
        let differ = differing(&instanced, &separate);
        let control_differ = differing(&instanced, &control);
        println!(
            "64 copies: {covered} of {} pixels covered; instanced against 64 separate draws, {differ} differ in RGB; one copy moved three units, {control_differ} differ",
            width * height
        );
        assert!(covered * 10 > (width * height) as usize, "{covered}");
        assert_eq!(differ, 0);
        assert!(control_differ > 0);
    }

    /// **The shader parses and validates** as the pipeline is given it, in
    /// either light space and at each kind of exposure (a WGSL error
    /// refuses the pipeline, and the dressing then goes undrawn without a
    /// word), **and its `Frame` is the size the uniform is filled to**, so
    /// a term added to one and not the other is caught here.
    pub(crate) fn the_shader_validates_and_its_frame_is_the_uniforms_size() {
        for (linear, exposure) in [(false, 0.0), (true, 0.0), (true, -1.0), (true, 1.25)] {
            let source = shader_source(linear, exposure);
            let module = wgpu::naga::front::wgsl::parse_str(&source)
                .unwrap_or_else(|e| panic!("parses ({linear}, {exposure}): {e:?}"));
            wgpu::naga::valid::Validator::new(
                wgpu::naga::valid::ValidationFlags::all(),
                wgpu::naga::valid::Capabilities::all(),
            )
            .validate(&module)
            .unwrap_or_else(|e| panic!("validates ({linear}, {exposure}): {e:?}"));
            let span = module
                .types
                .iter()
                .find_map(|(_, ty)| match (&ty.name, &ty.inner) {
                    (Some(name), wgpu::naga::TypeInner::Struct { span, .. }) if name == "Frame" => {
                        Some(*span)
                    }
                    _ => None,
                })
                .expect("a Frame struct");
            assert_eq!(u64::from(span), FRAME_SIZE);
        }
    }

    /// **A blast pushes the copies its front has passed, and no others**
    /// (the owner, 2026-11-01): the 64 copies under no wind, the last 24
    /// with no sway, as a rock or a broken tree has none; a blast in the
    /// field's middle whose front has not yet reached a copy draws exactly
    /// as none, and once it has crossed the field the swaying copies move
    /// and the rigid ones, drawn alone, do not.
    #[test]
    #[ignore = "needs a GPU or a fallback adapter"]
    fn a_blast_pushes_the_copies_its_front_has_passed() {
        let _watchdog = watchdog("a_blast_pushes_the_copies_its_front_has_passed");
        let (width, height) = (480u32, 270u32);
        let eye = Vec3::new(250_000.0, 300.0, -180_000.0);
        let eye64 = [f64::from(eye.x), f64::from(eye.y), f64::from(eye.z)];
        let swaying = cone(9, 2_400.0, 500.0, false);
        let rigid = cone(4, 900.0, 700.0, true);
        let mut device = Hardware::headless(width, height).expect("an adapter");
        device
            .upload_instanced(&[swaying.mesh(), rigid.mesh()])
            .expect("held");
        let frame = frame_at(
            eye,
            Vec3::new(0.1, -0.12, -1.0),
            width as f32 / height as f32,
        );
        let mut copies = field(eye64);
        for copy in &mut copies[40..] {
            copy.sway[0] = 0.0;
        }
        let background = [12, 34, 56, 255];
        let mut draw = |wind: Wind, rigid_only: bool| {
            assert_eq!(device.begin_frame(background), Ok(true));
            let mut batches = vec![InstanceBatch {
                mesh: 1,
                instances: &copies[40..],
            }];
            if !rigid_only {
                batches.push(InstanceBatch {
                    mesh: 0,
                    instances: &copies[..40],
                });
            }
            assert!(device.draw_instances(&frame, wind, &batches));
            device.frame_boundary();
            device.read_back().expect("a read-back").colour
        };
        // The field's middle, about the eye; every copy within 5,500 of it.
        let blast = |seconds: f32| {
            let mut wind = Wind::default();
            wind.blasts[0] = mercs_render::device::WindBlast {
                at: [0.0, -150.0, -6_700.0],
                seconds,
                speed: 25_000.0,
                reach: 20_000.0,
                push: 10.0,
            };
            wind
        };
        let differing = |a: &[[u8; 4]], b: &[[u8; 4]]| {
            a.iter().zip(b).filter(|(a, b)| a[..3] != b[..3]).count()
        };
        let still = draw(Wind::default(), false);
        let coming = draw(blast(0.01), false);
        let passed = draw(blast(0.3), false);
        let rigid_still = draw(Wind::default(), true);
        let rigid_passed = draw(blast(0.3), true);
        let (before, after, rigid) = (
            differing(&still, &coming),
            differing(&still, &passed),
            differing(&rigid_still, &rigid_passed),
        );
        println!(
            "a blast: {before} pixels differ before its front reaches a copy, {after} once it has crossed the field, {rigid} of the rigid copies alone"
        );
        assert_eq!(before, 0, "nothing moves before the front arrives");
        assert!(after > 100, "the swaying copies are pushed: {after}");
        assert_eq!(rigid, 0, "a copy with no sway stands still");
    }

    #[test]
    #[ignore = "bounded GPU coverage check"]
    fn lod_coverage_partitions_the_mesh_in_both_eyes() {
        let _watchdog = watchdog("lod_coverage_partitions_the_mesh_in_both_eyes");
        let quad = Owned {
            positions: vec![
                [-500.0, -500.0, 0.0],
                [500.0, -500.0, 0.0],
                [500.0, 500.0, 0.0],
                [-500.0, 500.0, 0.0],
            ],
            normals: vec![[0.0, 0.0, 1.0]; 4],
            uvs: vec![[0.0, 0.0]; 4],
            sway: vec![0.0; 4],
            indices: vec![0, 1, 2, 0, 2, 3],
        };
        let mut device = Hardware::headless(256, 256).unwrap();
        device.upload_instanced(&[quad.mesh()]).unwrap();
        for eye_x in [-3.2, 3.2] {
            let frame = ResidentWorldFrame {
                fog: None,
                ..frame_at(Vec3::new(eye_x, 0.0, 0.0), Vec3::new(0.0, 0.0, -1.0), 1.0)
            };
            let instance = ResidentInstance {
                rows: [
                    [1.0, 0.0, 0.0, -eye_x],
                    [0.0, 1.0, 0.0, 0.0],
                    [0.0, 0.0, 1.0, -2000.0],
                ],
                colour: [1.0; 4],
                sway: [0.0, 2.0],
                lod_right: [1.0, 0.0],
                morph: 0.0,
                keep: mercs_render::device::KEEP_ALL,
                glow: 0.0,
            };
            let mut render = |coverage: &[f32]| {
                let copies: Vec<_> = coverage
                    .iter()
                    .map(|&coverage| ResidentInstance {
                        colour: [1.0, 1.0, 1.0, coverage],
                        ..instance
                    })
                    .collect();
                assert_eq!(device.begin_frame([0, 0, 0, 255]), Ok(true));
                assert!(device.draw_instances(
                    &frame,
                    Wind::default(),
                    &[InstanceBatch {
                        mesh: 0,
                        instances: &copies
                    }]
                ));
                device.frame_boundary();
                device.read_back().unwrap().colour
            };
            let full = render(&[1.0]);
            let pixels = full.iter().filter(|p| p[..3] != [0, 0, 0]).count();
            assert!(pixels > 1000);
            for t in [0.0, 0.25, 0.5, 0.75, 1.0] {
                assert_eq!(
                    render(&[1.0 - t, -t]),
                    full,
                    "complementary coverage at {t} eye {eye_x}"
                );
            }
            let half = render(&[0.5]);
            let half_pixels = half.iter().filter(|p| p[..3] != [0, 0, 0]).count();
            assert!(
                half_pixels * 10 > pixels * 4 && half_pixels * 10 < pixels * 6,
                "must-differ coverage control"
            );
        }
    }

    /// **A material's map, its cut-out and a card** (D3): a quad 10 m wide
    /// and 20 m tall facing `+z`, its albedo red on the left half and clear
    /// on the right, drawn from straight ahead and from 80° round to the
    /// side. Held as a card it faces both eyes alike; held as a plain mesh
    /// it is nearly edge-on from the side. Cut out, it covers half what it
    /// covers drawn opaque, and what it covers is the map's red.
    #[test]
    #[ignore = "needs a GPU or a fallback adapter"]
    fn a_card_faces_the_eye_and_a_cutout_keeps_its_maps_coverage() {
        let _watchdog = watchdog("a_card_faces_the_eye_and_a_cutout_keeps_its_maps_coverage");
        let (width, height) = (320u32, 240u32);
        let quad = Owned {
            positions: vec![
                [-500.0, 0.0, 0.0],
                [500.0, 0.0, 0.0],
                [500.0, 2_000.0, 0.0],
                [-500.0, 2_000.0, 0.0],
            ],
            normals: vec![[0.0, 0.0, 1.0]; 4],
            uvs: vec![[0.0, 1.0], [1.0, 1.0], [1.0, 0.0], [0.0, 0.0]],
            sway: vec![0.0; 4],
            indices: vec![0, 1, 2, 0, 2, 3],
        };
        let side = 16u32;
        let rgba: Vec<u8> = (0..side * side)
            .flat_map(|k| {
                if k % side < side / 2 {
                    [220, 20, 20, 255]
                } else {
                    [20, 220, 20, 0]
                }
            })
            .collect();
        let material = |cutout: bool, card: bool| InstancedMaterial {
            albedo: Map {
                width: side,
                height: side,
                rgba: rgba.clone(),
                levels: 1,
                recipe: None,
            },
            normal: None,
            orm: None,
            cutout,
            card,
            mapped: false,
            highlight: 1.0,
            tiles: false,
        };
        let mut device = Hardware::headless(width, height).expect("an adapter");
        let background = [12, 34, 56, 255];
        // From straight ahead along `-z`, and from 80° round to the side,
        // 60 m off, the quad standing at the eye's height less 10 m.
        let mut shoot = |cutout: bool, card: bool, degrees: f32| {
            let mut held = quad.mesh();
            held.material = 0;
            device
                .upload_instanced_with(&[held], &[material(cutout, card)], 7)
                .expect("held");
            let (s, c) = degrees.to_radians().sin_cos();
            let at = [f64::from(s) * 6_000.0, -1_000.0, f64::from(c) * 6_000.0];
            let rows = [
                [1.0, 0.0, 0.0, at[0]],
                [0.0, 1.0, 0.0, at[1]],
                [0.0, 0.0, 1.0, at[2]],
            ];
            let copy = ResidentInstance {
                rows: about_eye(rows, [0.0; 3]),
                colour: [1.0; 4],
                sway: [0.0, 0.0],
                lod_right: [-c, s],
                morph: 0.0,
                keep: mercs_render::device::KEEP_ALL,
                glow: 0.0,
            };
            let frame = frame_at(
                Vec3::new(0.0, 0.0, 0.0),
                Vec3::new(s, 0.0, c),
                width as f32 / height as f32,
            );
            let frame = ResidentWorldFrame { fog: None, ..frame };
            assert_eq!(device.begin_frame(background), Ok(true));
            assert!(device.draw_instances(
                &frame,
                Wind::default(),
                &[InstanceBatch {
                    mesh: 0,
                    instances: std::slice::from_ref(&copy),
                }],
            ));
            device.frame_boundary();
            let frame = device.read_back().expect("a read-back").colour;
            let covered: Vec<&[u8; 4]> =
                frame.iter().filter(|c| c[..3] != background[..3]).collect();
            // In 16 bits: twice a channel past 127 overflows a byte.
            let red = covered
                .iter()
                .filter(|c| u16::from(c[0]) > 2 * u16::from(c[1].max(c[2])))
                .count();
            (covered.len(), red)
        };
        let ahead = shoot(false, false, 0.0);
        let cut = shoot(true, false, 0.0);
        let plain_side = shoot(true, false, 80.0);
        let card_ahead = shoot(true, true, 0.0);
        let card_side = shoot(true, true, 80.0);
        println!(
            "covered (red): opaque {ahead:?}, cut out {cut:?}, plain from the side {plain_side:?}, card ahead {card_ahead:?}, card from the side {card_side:?}"
        );
        assert!(ahead.0 > 1_000, "{ahead:?}");
        let half = cut.0 as f64 / ahead.0 as f64;
        assert!((0.4..0.6).contains(&half), "{half}");
        assert!(
            cut.1 * 10 >= cut.0 * 9,
            "the cut-out's texels are the map's red"
        );
        assert!(plain_side.0 * 4 < cut.0, "{plain_side:?}");
        let turned = card_side.0 as f64 / card_ahead.0 as f64;
        assert!((0.85..1.15).contains(&turned), "{turned}");
    }

    /// Numeric CPU/GPU check, not visual evidence of a mission's appearance.
    #[test]
    #[ignore = "needs a GPU or a fallback adapter"]
    fn prop_light_and_fog_match_the_selected_space() {
        let _watchdog = watchdog("prop_light_and_fog_match_the_selected_space");
        fn decode(x: f32) -> f32 {
            if x <= 0.04045 {
                x / 12.92
            } else {
                ((x + 0.055) / 1.055).powf(2.4)
            }
        }
        fn encode(x: f32) -> f32 {
            if x <= 0.0031308 {
                x * 12.92
            } else {
                1.055 * x.powf(1.0 / 2.4) - 0.055
            }
        }
        let quad = Owned {
            positions: vec![
                [-1000., -1000., 0.],
                [1000., -1000., 0.],
                [1000., 1000., 0.],
                [-1000., 1000., 0.],
            ],
            normals: vec![[0., 0., 1.]; 4],
            uvs: vec![[0., 0.]; 4],
            sway: vec![],
            indices: vec![0, 1, 2, 0, 2, 3],
        };
        let material = InstancedMaterial {
            albedo: Map::flat([128, 64, 192, 255]),
            normal: None,
            orm: None,
            cutout: false,
            card: false,
            mapped: false,
            highlight: 0.,
            tiles: true,
        };
        let copy = ResidentInstance {
            rows: [[1., 0., 0., 0.], [0., 1., 0., 0.], [0., 0., 1., -2000.]],
            colour: [0.6, 0.8, 1., 1.],
            sway: [0.; 2],
            lod_right: [1.0, 0.0],
            morph: 0.0,
            keep: mercs_render::device::KEEP_ALL,
            glow: 0.0,
        };
        // N11: the line and the ease-out (whose share at half the distance
        // is 0.75, where the line's and the smoothstep's are 0.5).
        for (linear, curve) in [false, true].into_iter().flat_map(|linear| {
            [
                mercs_render::raster::FogCurve::Linear,
                mercs_render::raster::FogCurve::Haze,
            ]
            .map(|curve| (linear, curve))
        }) {
            let share = curve.share(0.5);
            let look = image_look::Look::choose(
                super::super::TextureFilter::Linear,
                Some("on"),
                Some(if linear { "linear" } else { "srgb" }),
            );
            image_look::with_look(look, || {
                image_look::with_exposure(0., || {
                    let mut device =
                        Hardware::headless_filtered(64, 64, super::super::TextureFilter::Linear)
                            .expect("adapter");
                    device
                        .upload_instanced_with(&[quad.mesh()], std::slice::from_ref(&material), 1)
                        .unwrap();
                    let mut frame = frame_at(Vec3::new(0., 0., 0.), Vec3::new(0., 0., -1.), 1.);
                    frame.lighting = Lighting {
                        ambient: 0.5,
                        directional: 0.,
                        scene: None,
                        ..Lighting::default()
                    };
                    frame.fog = Some(Fog {
                        distance: 4000.,
                        scale: 1.,
                        colour: [180, 140, 100],
                        curve,
                        layer: None,
                    });
                    device.begin_frame([1, 2, 3, 255]).unwrap();
                    assert!(device.draw_instances(
                        &frame,
                        Wind::default(),
                        &[InstanceBatch {
                            mesh: 0,
                            instances: std::slice::from_ref(&copy)
                        }]
                    ));
                    device.frame_boundary();
                    let actual = device.read_back().unwrap().colour[32 * 64 + 32];
                    for (channel, (albedo, fog)) in [128., 64., 192.]
                        .into_iter()
                        .zip([180., 140., 100.])
                        .enumerate()
                    {
                        let (a, t, f) = (albedo / 255., copy.colour[channel], fog / 255.);
                        let expected = if linear {
                            encode((1. - share) * (decode(a) * decode(t) * 0.5) + share * decode(f))
                        } else {
                            (1. - share) * (a * t * 0.5) + share * f
                        };
                        let expected = (expected * 255.).round() as i32;
                        assert!(
                            (i32::from(actual[channel]) - expected).abs() <= 2,
                            "linear={linear} curve={curve:?} channel={channel} actual={actual:?} expected={expected}"
                        );
                    }
                })
            });
        }
    }

    /// **What the dressing costs, drawn instanced**: an instrument, not a
    /// check. D1's package for one biome (`MERCS_DRESSING_PACKAGE=<folder>`
    /// holding its `props.glb`; the share's grassland by default), every
    /// prop at one level of detail, `n` copies of them spread over a field
    /// 300 m wide and deep in front of a cockpit's eye at 4K, swaying, each
    /// part one instanced draw. Prints, per level and count, the triangles a
    /// frame and the least and median frame time over twenty-four frames
    /// (recording, upload and the GPU, waited for), and of it the wait
    /// after the frame was submitted, which is the GPU's: wall-clock
    /// figures, the least the frame least disturbed by other work on the
    /// machine.
    #[cfg(feature = "instruments")]
    #[test]
    #[ignore = "an instrument: needs a GPU and D1's packages"]
    fn the_dressing_drawn_instanced_costs() {
        let _watchdog = watchdog("the_dressing_drawn_instanced_costs");
        let folder = std::env::var("MERCS_DRESSING_PACKAGE")
            .expect("MERCS_DRESSING_PACKAGE names D1's grassland library folder");
        let glb = std::fs::read(std::path::Path::new(&folder).join("props.glb"))
            .unwrap_or_else(|e| panic!("{folder}/props.glb: {e}"));
        let meshes = crate::remake::glb_meshes(&glb).expect("D1's props");
        let names: Vec<&String> = meshes.keys().collect();
        let held: Vec<InstancedMesh<'_>> = names
            .iter()
            .map(|name| {
                let mesh = &meshes[*name];
                InstancedMesh {
                    positions: &mesh.positions,
                    normals: &mesh.normals,
                    uvs: &mesh.uvs,
                    sway: mesh.extra.get("_SWAY").map_or(&[][..], Vec::as_slice),
                    indices: &mesh.indices,
                    material: 0,
                    morph: None,
                    ground: 0.0,
                }
            })
            .collect();
        let (width, height) = (3840u32, 2160u32);
        let mut device = Hardware::headless(width, height).expect("an adapter");
        assert_eq!(device.upload_instanced(&held).expect("held"), names.len());
        // A part is `<prop>.lod<level>.<material>`.
        let level_of = |name: &str| name.split('.').nth(1).unwrap_or("").to_owned();
        let props: std::collections::BTreeSet<&str> = names
            .iter()
            .filter_map(|name| name.split('.').next())
            .collect();
        let eye = Vec3::new(250_000.0, 900.0, -180_000.0);
        let eye64 = [f64::from(eye.x), f64::from(eye.y), f64::from(eye.z)];
        let frame = frame_at(
            eye,
            Vec3::new(0.0, -0.08, -1.0),
            width as f32 / height as f32,
        );
        let wind = Wind {
            direction: [0.8, 0.6],
            seconds: 3.25,
            frequency: 0.3,
            ..Wind::default()
        };
        // Twenty-four frames of `calls`, waited for, after two: the least
        // and the median seconds a frame, and of them the wait after the
        // frame was submitted, which is the GPU's (it starts on the frame
        // only when it is submitted). The least is the frame least disturbed
        // by whatever else shares the GPU.
        let mut measure = |calls: &[InstanceBatch<'_>]| {
            let (mut totals, mut waits) = (Vec::new(), Vec::new());
            for k in 0..26 {
                let started = std::time::Instant::now();
                assert_eq!(device.begin_frame([90, 100, 110, 255]), Ok(true));
                if !calls.is_empty() {
                    assert!(device.draw_instances(&frame, wind, calls));
                }
                device.frame_boundary();
                device.present().expect("presented");
                let submitted = std::time::Instant::now();
                device.wait().expect("finished");
                if k >= 2 {
                    totals.push(started.elapsed().as_secs_f64() * 1e3);
                    waits.push(submitted.elapsed().as_secs_f64() * 1e3);
                }
            }
            let least_and_median = |mut v: Vec<f64>| {
                v.sort_by(f64::total_cmp);
                (v[0], v[v.len() / 2])
            };
            (least_and_median(totals), least_and_median(waits))
        };
        let (empty, empty_wait) = measure(&[]);
        println!(
            "{} props, {} parts held; an empty 4K frame {:.2} ms least, {:.2} median; the GPU's wait {:.2} least, {:.2} median",
            props.len(),
            names.len(),
            empty.0,
            empty.1,
            empty_wait.0,
            empty_wait.1
        );
        for level in ["lod0", "lod1", "lod2"] {
            for count in [1_000usize, 4_000, 16_000, 64_000] {
                // Copies of each prop in turn, on a jittered grid.
                let side = (count as f64).sqrt().ceil() as usize;
                let spacing = 30_000.0 / side as f64;
                let copies: Vec<(usize, ResidentInstance)> = (0..count)
                    .map(|k| {
                        let jitter = |salt: u64| {
                            let h = (k as u64 + 1).wrapping_mul(0x9e37_79b9_7f4a_7c15) ^ salt;
                            ((h >> 11) % 1_000) as f64 / 1_000.0
                        };
                        let x = eye64[0] - 15_000.0 + ((k % side) as f64 + jitter(1)) * spacing;
                        let z = eye64[2] - 500.0 - ((k / side) as f64 + jitter(2)) * spacing;
                        let (s, c) = (jitter(3) * std::f64::consts::TAU).sin_cos();
                        let rows = [[c, 0.0, s, x], [0.0, 1.0, 0.0, 0.0], [-s, 0.0, c, z]];
                        (
                            k % props.len(),
                            ResidentInstance {
                                rows: about_eye(rows, eye64),
                                colour: [0.55, 0.6, 0.45, 1.0],
                                sway: [25.0, jitter(4) as f32 * std::f32::consts::TAU],
                                lod_right: [1.0, 0.0],
                                morph: 0.0,
                                keep: mercs_render::device::KEEP_ALL,
                                glow: 0.0,
                            },
                        )
                    })
                    .collect();
                let prop_names: Vec<&str> = props.iter().copied().collect();
                let mut by_mesh: Vec<Vec<ResidentInstance>> = vec![Vec::new(); names.len()];
                let mut triangles = 0usize;
                for (prop, copy) in &copies {
                    for (mesh, name) in names.iter().enumerate() {
                        if name.split('.').next() == Some(prop_names[*prop])
                            && level_of(name) == level
                        {
                            by_mesh[mesh].push(*copy);
                            triangles += meshes[*name].indices.len() / 3;
                        }
                    }
                }
                let batches: Vec<InstanceBatch<'_>> = by_mesh
                    .iter()
                    .enumerate()
                    .filter(|(_, copies)| !copies.is_empty())
                    .map(|(mesh, copies)| InstanceBatch {
                        mesh: mesh as u32,
                        instances: copies,
                    })
                    .collect();
                let (frame_ms, wait_ms) = measure(&batches);
                println!(
                    "{level}: {count} props, {} draws, {:.1} M triangles: frame {:.2} ms least, {:.2} median; the GPU's wait {:.2} least ({:.2} over the empty frame's), {:.2} median",
                    batches.len(),
                    triangles as f64 / 1e6,
                    frame_ms.0,
                    frame_ms.1,
                    wait_ms.0,
                    wait_ms.0 - empty_wait.0,
                    wait_ms.1,
                );
                if frame_ms.1 > 250.0 {
                    println!("{level}: stopping at {count}, past a quarter second a frame");
                    break;
                }
            }
        }
    }

    /// **A dressing set handed after the foliage lets it go** (the owner's
    /// co-op pass 6: the roof tiers' set, then the whole dressing's after
    /// the foliage's first frame, and a guest flew with no plants): the
    /// device says so, and the foliage is held again once handed again
    /// (`dressing::foliage::draw` asks `holds_foliage` every frame).
    #[test]
    #[ignore = "bounded GPU coverage check"]
    fn a_later_dressing_set_lets_the_foliage_go_and_it_is_taken_again() {
        let _watchdog = watchdog("a_later_dressing_set_lets_the_foliage_go_and_it_is_taken_again");
        let quad = Owned {
            positions: vec![
                [-50.0, -50.0, 0.0],
                [50.0, -50.0, 0.0],
                [50.0, 50.0, 0.0],
                [-50.0, 50.0, 0.0],
            ],
            normals: vec![[0.0, 0.0, 1.0]; 4],
            uvs: vec![[0.0, 0.0]; 4],
            sway: vec![0.0; 4],
            indices: vec![0, 1, 2, 0, 2, 3],
        };
        let corners = vec![0.0f32; mercs_render::device::FOLIAGE_CORNER_FLOATS * 3];
        let library = mercs_render::device::FoliageLibrary {
            corners: &corners,
            material: 0,
        };
        let mut device = Hardware::headless(64, 64).unwrap();
        assert!(!device.holds_foliage(), "nothing handed yet");
        assert!(
            !Device::upload_foliage(&mut device, &library),
            "no dressing set held: no foliage"
        );
        // The roof tiers' set first, and the foliage made beside it.
        device.upload_instanced(&[quad.mesh()]).unwrap();
        assert!(Device::upload_foliage(&mut device, &library));
        assert!(device.holds_foliage());
        // The whole dressing's set a moment later lets it go.
        device
            .upload_instanced(&[quad.mesh(), quad.mesh()])
            .unwrap();
        assert!(
            !device.holds_foliage(),
            "the later set drops the foliage's pipelines"
        );
        // Handed again, beside the new set.
        assert!(Device::upload_foliage(&mut device, &library));
        assert!(device.holds_foliage());
    }
}
