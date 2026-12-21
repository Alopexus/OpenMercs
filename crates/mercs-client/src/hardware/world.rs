//! **The mission world resident on the GPU** (stream F, tasks F1 and F2 of
//! `docs/PLAN_ENHANCED_WORLD_AND_VR.md`): the world's faces, the backdrop's
//! and the floor's, uploaded once a mission, placed about the eye in `f64`
//! each frame, and drawn in the frame's own render pass against its depth
//! buffer, in submission order, as the remade Mechs are (`remade.rs`, ADR
//! 0043).
//!
//! **Behind a lever, and beside the stage rather than in place of it.**
//! `MERCS_WORLD_RENDERER=gpu` asks for it (`crate::resident_world`); with it
//! off nothing here is made and the frame is the stage's. The stage
//! (`mercs_render::submit::Stage`) stays the reference this path is diffed
//! against, and the software rasteriser keeps it.
//!
//! **What is uploaded once**: every face the client marks as drawn here, one
//! vertex a corner, in the chunk's own coordinates (a chunk is a placement's
//! faces, a run no placement claims, the backdrop, or the floor, measured
//! from its own centre in `f64`), fanned as the device fans a submission,
//! each triangle begun by its own corner. Each corner carries what the stage
//! computes per face and per mission: the texel pair as the face's
//! normalisation leaves it before the clip, the face's normal and centre,
//! **the face's flat light term** (the ambient and directional term the
//! stage computes from the mission's fixed light), its image's height, where
//! the face's corners start and how many there are, a word of its albedo,
//! damage level and what its texels take, and the plane and texel map of
//! the fan triangle it begins. Runs of consecutive faces that bind one image (and agree on whether
//! it keys, the sky channel and the depth offset) are kept in the face list's
//! own order, so a draw of any run of faces is a few indexed draws, and
//! coplanar faces meet the depth test in the order the stage submits them.
//!
//! **What is written each frame**: one block of the pass's terms, and per
//! draw its placement about the eye. An object a path task moves, a
//! destroyed form carried to where its object died, the backdrop re-centred
//! on the camera and the floor under it change their placement and never
//! their mesh; the floor's texels, which are anchored to the world, come in
//! the pass's block.
//!
//! **What the stage does and the shader does too**: the back-face test
//! against the face's normal and first corner, the far test on every corner,
//! the light with the frame's point lights at the face's centre and the
//! damage appearance folded in, the flat colour's truncation and the
//! textured face's 8.8 modulation, the normalisation's two laws (a
//! translucent image's `v` rebased on the polygon the near plane leaves,
//! which the vertex stage finds by reading its face's other corners from the
//! vertex buffer, bound a second time as storage), the sky channel's scroll
//! and turn, the keyed mode's discard and blend, the floor's depth offset,
//! the nearest or linear fetch, and the per-fragment fog.
//!
//! **The texels are found per fragment, not interpolated.** A pixel's ray
//! from the eye meets its triangle's plane and the triangle's map gives the
//! texels ([`triangle_map`]), so a corner the GPU's own clip throws ten
//! million pixels off the frame (a backdrop face the near plane cuts) costs
//! no precision. And where the triangles matter, the stage's are used: a
//! face whose texels are not one affine map of its corners ([`affine`]; one
//! textured world face in seven across the archive, and six of a backdrop's
//! nineteen, by `mercs-app`'s `resident_world_census`) shows what its
//! triangles make of it, and the stage,
//! as the original's plugin does (`docs/formats/render-vertex.md`, *Fan
//! expansion* and *Clipping*), clips each face to the near plane and the
//! frame's sides and fans what is left from its first corner. For such a
//! face, once a plane cuts it, the fragment interpolates in the stage's fan
//! triangle under it, as the device interpolates a submission; the floor,
//! which the planes always cut, goes the same way. What this path still does
//! not reproduce is listed in `crate::resident_world`.
//!
//! **The fan is cut once a face a frame** (task F2b): a compute pass
//! (`world_fan.wgsl`, [`Hardware::encode_world_fans`]) runs ahead of each
//! render pass that draws the world, one thread a non-affine face of each
//! recorded draw, clips the face's corners as the stage does and writes the
//! fan it leaves to a storage buffer; the fragment stage only finds its fan
//! triangle there. Until F2b the fragment stage reran the clip itself, for
//! every fragment of every such face and of the floor, about 5 ms at 4K
//! against the stage's 0.2 (`docs/perf/world-renderer.md`).
//!
//! **Under Enhanced the faces keep their own triangles** ([`WorldFan`], ADR
//! 0045's departure, the owner's answer 2 of wave 1): nothing is marked
//! non-affine, nothing goes through the fan, and a face's texels stay put as
//! the frame's edge crosses it. Classic keeps the original's fan.
//!
//! Self-contained within the device: the client's examples include
//! `hardware.rs` by path, so nothing here reaches past it for more than
//! `mercs_render`.
#![allow(dead_code)] // the examples include `hardware.rs` by path and draw no mission
use super::{Command, DEPTH_FORMAT, FRAME_FORMAT, Hardware, block_on, select_variant, shadow_map};
use crate::hardware::pipeline_cache::CachedPipelines as _;
use mercs_campaign::ruleset::LightLaw;
use mercs_render::device::{
    DeviceVertex, ResidentWorldDraw, ResidentWorldFrame, fan, winding_normal,
};
use mercs_render::math::Vec3;
use mercs_render::raster::{
    DEVICE_DEPTH_STEP, DamageAppearance, Face, Lighting, MAX_FACE_CORNERS, PointLight,
};
use mercs_render::shadow::TERMS_FLOATS;
use mercs_render::texture::{ANIMATED_SKY_CHANNEL, Normalisation, Texture};
use std::num::NonZeroU64;
use std::ops::Range;
use wgpu::util::DeviceExt;

/// A point light reaches a remade sheet's whole mesh or none of it (N04).
#[path = "light_gate.rs"]
pub mod light_gate;

/// Each corner's steepness for the steep band, so a face's material does
/// not swap at its edge (T6).
#[path = "slope_seams.rs"]
pub mod slope_seams;

/// The remade sheets and structures drawn from shared corners (ADR 0223).
#[path = "world_mesh.rs"]
pub mod mesh;

/// The shader, with double-braced holes for the modulation's shift and the
/// depth step, and the filter's two `fetch` blocks; [`shader_source`] fills
/// and selects them.
pub const SHADER_TEMPLATE: &str =
    concat!(include_str!("world.wgsl"), include_str!("fog_layer.wgsl"));
/// The compute pass that cuts the original's fan of each non-affine face
/// once a frame (task F2b). See [`Hardware::encode_world_fans`]. Its
/// `Frame` is the world's, the mist's layer's rows (`fog_layer.wgsl`)
/// included and unread.
pub const FAN_SHADER: &str = concat!(
    include_str!("world_fan.wgsl"),
    include_str!("fog_layer.wgsl")
);
/// The most point lights one frame hands the shader, as the remade Mechs'.
pub const MAX_LIGHTS: usize = 32;
/// A vertex's word: its albedo's three bytes, then the damage level in the
/// low nibble of the fourth and the four flags above it.
pub const DAMAGE_SHIFT: u32 = 24;
pub const TEXTURED: u32 = 1 << 28;
/// On the animated sky channel, with texels the stage normalises: the
/// pass's scroll and turn apply.
pub const SKY: u32 = 1 << 29;
/// A translucent image's normalisation, `v` rebased on the clipped polygon.
pub const REBASED: u32 = 1 << 30;
/// The floor, whose texels are the frame's.
pub const FLOOR: u32 = 1 << 31;
/// A vertex's face word: the face's first corner in the vertex buffer, its
/// corner count in the three bits from this one, and [`NON_AFFINE`] above.
pub const CORNER_SHIFT: u32 = 28;
/// A textured face whose texels are not one affine map of its corners
/// ([`affine`]): what its fragments show depends on the fan the stage cuts
/// it into, which the shader then reproduces wherever a plane cuts it. The
/// floor carries it too: see the shader's `fanned_texels`.
pub const NON_AFFINE: u32 = 1 << 31;
// The count fits in its three bits.
const _: () = assert!(MAX_FACE_CORNERS < 1 << 3);
/// The shader's `Frame`: the clip matrix and the ray matrix, twelve vec4s
/// of terms (the material blend's origin, N12, then the craters' and the
/// building holes', ADR 0125, last), two vec4s a light, and the modern
/// shadows' terms (N18) at the very end.
const FRAME_SIZE: u64 = 80
    + 64
    + 64
    + 16 * 16
    + 2 * MAX_LIGHTS as u64 * 16
    + super::lamp_light::TERMS_BYTES
    + mercs_render::shadow::TERMS_BYTES
    + mercs_render::fog_layer::TERMS_BYTES;
const FRAME_SLOT: u64 = FRAME_SIZE.div_ceil(256) * 256;
/// The shader's `Draw`: three rows, one vec4 of flags and the lights'
/// gate ([`light_gate`]).
const DRAW_SIZE: u64 = 5 * 16;
/// The shaders' `Fan`: its count padded to a vec4, twelve corners and
/// twelve texel pairs.
const FAN_SIZE: u64 = 16 + 12 * 16 + 12 * 8;
/// A fan job: the draw and the face's rank.
const JOB_SIZE: u64 = 8;
/// The fan pass's workgroup, as `world_fan.wgsl` declares it.
const FAN_WORKGROUP: u32 = 64;
/// A vertex's rank among the non-affine faces when its face is not one.
pub const NO_FAN: u32 = u32::MAX;

/// **Whose triangles a non-affine face is drawn with** on this path (ADR
/// 0045, the owner's answer 2 of wave 1).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WorldFan {
    /// The original's: a face a plane cuts is clipped to the near plane and
    /// the frame's sides and fanned from the first corner left, as the
    /// stage does and as the original's plugin does, so its texels inside
    /// it move as the frame's edge crosses it. Classic's.
    Original,
    /// The face's own triangles, `k, k + 1, 0` from its authored first
    /// corner, however the frame cuts it, so its texels stay put. A
    /// departure, Enhanced's.
    Faces,
}

/// One corner as the vertex buffer holds it. See the module's account.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Vertex {
    pub position: [f32; 3],
    pub uv: [f32; 2],
    pub normal: [f32; 3],
    pub centre: [f32; 3],
    /// The face's flat light term, and its image's height (a rebased face
    /// divides its `v` by it; zero otherwise).
    pub light_height: [f32; 2],
    pub face: u32,
    pub word: u32,
    /// **The fan triangle this corner begins** (corner `k` of `k, k + 1,
    /// 0`; nothing for the first corner and the last): its plane's normal,
    /// and how its texel pair changes across it, `u` and `v` per unit of
    /// each axis, in the chunk's coordinates. See [`triangle_map`].
    pub plane: [f32; 3],
    pub map_u: [f32; 3],
    pub map_v: [f32; 3],
    /// The face's rank among the faces drawn through the original's fan,
    /// [`NO_FAN`] for any other.
    pub fan: u32,
}
const STRIDE: u64 = 100;
/// The vertex in four-byte words, and where its texel `v` sits: what the
/// shader's storage view of the buffer indexes by.
const WORDS: u64 = STRIDE / 4;
const V_WORD: u64 = 4;
const ATTRIBUTES: [wgpu::VertexAttribute; 11] = wgpu::vertex_attr_array![
    0 => Float32x3, 1 => Float32x2, 2 => Float32x3, 3 => Float32x3,
    4 => Float32x2, 5 => Uint32, 6 => Uint32, 7 => Float32x3,
    8 => Float32x3, 9 => Float32x3, 10 => Uint32
];

/// A chunk of the faces measured from one origin: a placement's, a run no
/// placement claims, the backdrop, or the floor.
#[derive(Clone, Debug, PartialEq)]
pub struct Chunk {
    pub faces: Range<usize>,
    pub origin: [f64; 3],
}

/// Source and endpoint normal for each corner of a remade sheet triangle.
pub type SmoothNormalCorners = [[[f32; 3]; 3]; 2];
pub type SmoothNormalSource<'a> = &'a dyn Fn(usize) -> Option<SmoothNormalCorners>;

/// Everything the meshes are built from.
pub struct Upload<'a> {
    /// **The remade terrain sheets' face ranges** (M9,
    /// `resident_world::sheet_variety`), each with the word a draw of it
    /// carries in its record's `gate.w`: 1 draws M8's variety, 2 marks it
    /// for a debug view; every other draw carries 0. Empty: none.
    pub sheets: &'a [(Range<usize>, u32)],
    /// **The steep bands its sheets' packages name** (ADR 0211,
    /// [`super::sheet_surface`]), as a material's (`1 - cos`): a sheet's
    /// word names one by `sheet_surface::band_bits`. Empty: none, and the
    /// shader is the one it was.
    pub sheet_bands: &'a [[f32; 2]],
    /// **The ground's layer on its sheets** (ADR 0211, a preview behind
    /// `MERCS_SHEET_COVER`): `None`, and nothing of it made, with the
    /// lever off or on a map whose ground takes no layer.
    pub sheet_cover: Option<super::sheet_surface::Cover>,
    /// **The images a covered sheet's road binds** (ADR 0252,
    /// `MERCS_SHEET_COVER=roads` alone): a mesh piece of a covered sheet in
    /// one of them is drawn without the cover's bits
    /// ([`super::sheet_surface::road_word`]), and with the bits it takes in
    /// their place (the road's snow, `MERCS_SHEET_COVER=roads`; none under
    /// `roads-bare`). Empty: none, and every piece carries its draw's word
    /// as before.
    pub sheet_roads: &'a [(usize, u32)],
    /// Optional endpoint target, evaluated one face at a time at upload.
    pub morph_target: Option<&'a dyn Fn(usize) -> Option<Face>>,
    /// Source/endpoint normals for smooth sheet shading only; never the cull.
    pub smooth_normals: Option<SmoothNormalSource<'a>>,
    /// The faces, in the order a draw names them: the world's, then the
    /// backdrop's, then the floor.
    pub faces: &'a [Face],
    /// The mission's images, as [`Hardware::upload_images`] took them.
    pub images: &'a [Texture],
    /// Per image, its texture key over its decoded pixels, which a material
    /// is found by (F4, `world_materials`); empty when none is known.
    pub keys: &'a [Option<mercs_texgen::TextureKey>],
    /// The chunks, covering every face drawn here, in face order.
    pub chunks: &'a [Chunk],
    /// Per face: whether this path draws it. The rest stay with the stage.
    pub drawn: &'a [bool],
    /// Which face is the floor, whose texels a frame hands in.
    pub floor: Option<usize>,
    /// The light the flat term is computed with: the world passes' own,
    /// [`Lighting::default`]'s direction, ambient and directional terms.
    pub lighting: Lighting<'a>,
    /// Whose triangles a non-affine face is drawn with.
    pub fan: WorldFan,
    /// **The ranges of faces drawn as indexed meshes** ([`mesh`], ADR
    /// 0223), in face order, no two meeting: a remade run, or each of a
    /// sheet's levels. Every face of one is a triangle. Empty: none, and
    /// every face goes by its own corners, as before. Under a plain variant
    /// of the shader they go by their own corners too.
    pub meshes: &'a [Range<usize>],
}

/// A run of consecutive faces that draw alike: one image (`None`: flat),
/// whether that image carries alpha, whether the faces are on the animated
/// sky channel, and whether they carry the depth offset. The first three
/// decide the stage's mode, which a pass's sky animation completes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Run {
    pub faces: Range<u32>,
    pub image: Option<u32>,
    pub alpha: bool,
    pub sky: bool,
    pub offset: bool,
    /// A remade sheet's horizon (`resident_world::HORIZON_LEVER`): the
    /// original's faces, drawn by their own pipeline ([`HORIZON_WORD`]).
    pub horizon: bool,
    /// The faces of an indexed mesh ([`mesh`]): they add nothing to the
    /// faces' buffers, and a range of them is a range of the mesh's indices.
    pub mesh: Option<mesh::MeshRun>,
}

impl Run {
    /// The stage's choice of the keyed mode for a face of this run in a pass
    /// with `sky_keyed`: a textured face whose image carries alpha, unless it
    /// is on the sky channel in a pass that draws that channel opaque.
    #[must_use]
    pub fn keys(&self, sky_keyed: bool) -> bool {
        self.image.is_some() && self.alpha && (sky_keyed || !self.sky)
    }
}

/// The meshes built on the CPU, before they go up: what the tests read.
#[derive(Debug, Default)]
pub struct Built {
    pub vertices: Vec<Vertex>,
    pub indices: Vec<u32>,
    /// Per face, where its indices start; one more entry than faces.
    pub first_index: Vec<u32>,
    pub runs: Vec<Run>,
    /// How many faces were drawn here.
    pub faces: usize,
    /// The depth offset the floor carries, in the stage's steps.
    pub offset_steps: f32,
    /// The floor's first three corners in its chunk's coordinates, which a
    /// frame's texels are mapped over.
    pub floor_corners: Option<[[f32; 3]; 3]>,
    /// **The faces drawn through the original's fan**, by rank: each one's
    /// index in the face list, ascending, and its face word.
    pub fan_faces: Vec<u32>,
    pub fan_words: Vec<u32>,
    /// The faces' boxes, which the lights' mesh gate reads.
    pub bounds: light_gate::Bounds,
    /// The indexed meshes ([`Upload::meshes`]).
    pub mesh: mesh::Built,
}

/// **How a triangle's texel pair changes across its plane**: its unit
/// normal, and the two rows `m_u`, `m_v` with `uv(p) = uv(a) + (m_u · (p −
/// a), m_v · (p − a))` for any point `p` of the plane, from its corners `a`,
/// `b`, `c` and their texels. Solved in `f64`; a triangle with no area
/// changes nothing across it.
///
/// **Why the texels are found this way.** The stage clips a face to the
/// near plane and to the frame's sides in clip space, so every corner the
/// device interpolates between is on the screen. The GPU clips to the near
/// plane alone and rasterises the rest against a guard band, so a face that
/// crosses the near plane far from the eye (the backdrop's, a million units
/// across, `camera::NEAR_PLANE` at a hundred) has corners ten million pixels
/// off the screen, and the texels interpolated between them land a pixel
/// apart. The fragment stage instead casts the pixel's own ray at the
/// triangle's plane and reads the texels off this map, which needs no
/// corner on the screen.
#[must_use]
pub fn triangle_map(corners: [[f64; 3]; 3], texels: [[f64; 2]; 3]) -> [[f32; 3]; 3] {
    let sub = |a: [f64; 3], b: [f64; 3]| [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
    let dot = |a: [f64; 3], b: [f64; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let e1 = sub(corners[1], corners[0]);
    let e2 = sub(corners[2], corners[0]);
    let normal = [
        e1[1] * e2[2] - e1[2] * e2[1],
        e1[2] * e2[0] - e1[0] * e2[2],
        e1[0] * e2[1] - e1[1] * e2[0],
    ];
    let length = dot(normal, normal).sqrt();
    let (g11, g12, g22) = (dot(e1, e1), dot(e1, e2), dot(e2, e2));
    let determinant = g11 * g22 - g12 * g12;
    if length == 0.0 || determinant == 0.0 {
        return [[0.0; 3]; 3];
    }
    // The point `a + s e1 + t e2` has `(s, t)` = G⁻¹ (e1 · d, e2 · d) for
    // `d = p − a`, so `s` and `t` are these two rows dotted with `d`.
    let row_s: [f64; 3] = std::array::from_fn(|i| (g22 * e1[i] - g12 * e2[i]) / determinant);
    let row_t: [f64; 3] = std::array::from_fn(|i| (g11 * e2[i] - g12 * e1[i]) / determinant);
    let map = |axis: usize| -> [f32; 3] {
        let d1 = texels[1][axis] - texels[0][axis];
        let d2 = texels[2][axis] - texels[0][axis];
        std::array::from_fn(|i| (d1 * row_s[i] + d2 * row_t[i]) as f32)
    };
    [normal.map(|n| (n / length) as f32), map(0), map(1)]
}

/// **Whether a face's texels are one affine map of its corners**: every
/// corner past the third lies in the plane of the first three and carries
/// the texels their map gives it (to a hundredth of a unit and a
/// millionth of the face's size, and to a ten-thousandth of the texel pair
/// as normalised). Such a face shows the same texels however it is
/// cut into triangles; any other shows what its triangles make of it, and
/// the stage's triangles are the ones the clip leaves.
#[must_use]
pub fn affine(positions: &[Vec3], texels: &[[f32; 2]]) -> bool {
    if positions.len() < 4 {
        return true;
    }
    let point = |i: usize| {
        let p = positions[i];
        [f64::from(p.x), f64::from(p.y), f64::from(p.z)]
    };
    let sub = |a: [f64; 3], b: [f64; 3]| [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
    let dot = |a: [f64; 3], b: [f64; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let (e1, e2) = (sub(point(1), point(0)), sub(point(2), point(0)));
    let (g11, g12, g22) = (dot(e1, e1), dot(e1, e2), dot(e2, e2));
    let determinant = g11 * g22 - g12 * g12;
    if determinant == 0.0 {
        return false;
    }
    (3..positions.len()).all(|k| {
        let d = sub(point(k), point(0));
        let (d1, d2) = (dot(e1, d), dot(e2, d));
        let s = (g22 * d1 - g12 * d2) / determinant;
        let t = (g11 * d2 - g12 * d1) / determinant;
        let off: [f64; 3] = std::array::from_fn(|i| d[i] - s * e1[i] - t * e2[i]);
        let texel = |i: usize, axis: usize| f64::from(texels[i][axis]);
        dot(off, off).sqrt() <= 0.01 + 1.0e-6 * g11.max(g22).sqrt()
            && (0..2).all(|axis| {
                let expected = texel(0, axis)
                    + s * (texel(1, axis) - texel(0, axis))
                    + t * (texel(2, axis) - texel(0, axis));
                (expected - texel(k, axis)).abs() <= 1.0e-4
            })
    })
}

/// A 4×4 matrix's inverse in `f64`, row-major as [`mercs_render::math::Mat4`]
/// holds it; `None` for a singular one.
fn inverse(m: [f32; 16]) -> Option<[f64; 16]> {
    let mut a: [[f64; 8]; 4] = std::array::from_fn(|r| {
        std::array::from_fn(|c| {
            if c < 4 {
                f64::from(m[r * 4 + c])
            } else if c - 4 == r {
                1.0
            } else {
                0.0
            }
        })
    });
    for column in 0..4 {
        let pivot =
            (column..4).max_by(|&x, &y| a[x][column].abs().total_cmp(&a[y][column].abs()))?;
        if a[pivot][column] == 0.0 {
            return None;
        }
        a.swap(column, pivot);
        let scale = a[column][column];
        for value in &mut a[column] {
            *value /= scale;
        }
        for row in 0..4 {
            if row != column {
                let factor = a[row][column];
                let pivot_row = a[column];
                for (value, p) in a[row].iter_mut().zip(pivot_row) {
                    *value -= factor * p;
                }
            }
        }
    }
    Some(std::array::from_fn(|i| a[i / 4][4 + i % 4]))
}

/// The light the stage's [`mercs_render::submit::Stage::faces`] computes for
/// a face before the frame's point lights: `ambient + (1 − ambient) ×
/// |n · l| × directional`, the same expression in the same order on the same
/// `f32`s, so the shader's truncation to 8.8 lands where the stage's does.
#[must_use]
pub fn flat_term(lighting: &Lighting<'_>, normal: Vec3) -> f32 {
    let light = lighting.sun_direction();
    let normal = normal.normalised();
    let lambert = (-normal.dot(light)).abs();
    lighting.ambient + (1.0 - lighting.ambient) * lambert * lighting.directional
}

/// The image a face draws with on this path, as the stage chooses it: its
/// image when it resolves to a consistent one, else none, and flat.
fn bound_image<'a>(face: &Face, images: &'a [Texture]) -> Option<(usize, &'a Texture)> {
    let index = face.image?;
    images
        .get(index)
        .filter(|image| image.is_consistent())
        .map(|image| (index, image))
}

/// The centre of a face's live corners, as `mercs_render::raster` takes it
/// for the point lights: summed in corner order, then divided.
fn centre_of(positions: &[Vec3]) -> Vec3 {
    let count = positions.len().max(1) as f32;
    let sum = positions.iter().fold(Vec3::new(0.0, 0.0, 0.0), |acc, p| {
        Vec3::new(acc.x + p.x, acc.y + p.y, acc.z + p.z)
    });
    Vec3::new(sum.x / count, sum.y / count, sum.z / count)
}

/// A world point in a chunk's coordinates, the difference taken in `f64`.
fn local(point: Vec3, origin: [f64; 3]) -> [f32; 3] {
    [
        (f64::from(point.x) - origin[0]) as f32,
        (f64::from(point.y) - origin[1]) as f32,
        (f64::from(point.z) - origin[2]) as f32,
    ]
}

/// **A face's texels as the stage's normalisation leaves them before the
/// clip**, and the flags and height the shader finishes them with.
///
/// `mercs_render::texture::normalise_face` runs after the near clip. Its
/// division by the dimension less one is linear, so it is taken here once
/// and the GPU's clip interpolates the result as the stage's interpolates
/// the source. The sky channel's scroll and turn are affine and per pass, so
/// they are left to the shader. The rebasing is not linear in the clip: `v`
/// loses the minimum over the clipped polygon, which the shader finds, so
/// here `u` is divided by the width and `v` is kept as authored, with the
/// height beside it. A face whose texels are normalised already (the floor)
/// takes none of it, as the stage gives it none.
fn texels_of(
    face: &Face,
    image: Option<&Texture>,
    corners: usize,
) -> ([[f32; 2]; MAX_FACE_CORNERS], u32, f32) {
    let mut texels = [[0.0f32; 2]; MAX_FACE_CORNERS];
    texels[..corners].copy_from_slice(&face.texels[..corners]);
    let Some(image) = image.filter(|_| !face.texels_normalised) else {
        return (texels, 0, 0.0);
    };
    let width = f32::from(image.width);
    let height = f32::from(image.height);
    let mut flags = 0;
    let mut divisor = 0.0;
    match image.normalisation_on(face.channel) {
        Normalisation::RebasedByDimension => {
            for pair in &mut texels[..corners] {
                pair[0] /= width;
            }
            flags |= REBASED;
            divisor = height;
        }
        Normalisation::ByDimensionLessOne => {
            for pair in &mut texels[..corners] {
                pair[0] /= width - 1.0;
                pair[1] /= height - 1.0;
            }
        }
    }
    if face.channel == ANIMATED_SKY_CHANNEL {
        flags |= SKY;
    }
    (texels, flags, divisor)
}

/// **What a world's meshes come to, counted from its faces before any is
/// built** (wave 3, H2): the faces that add to them, their corners (one
/// vertex each) and their fan triangles' indices.
///
/// Until H2 the vertices were built first, pushed one at a time, and only
/// then held against the device's limits: a remade world (W4, 456 MB of
/// vertices) on a device of `wgpu`'s default limits grew its `Vec` by
/// doubling to exactly 800 MiB before it was refused, and on the owner's
/// machine, near its commit limit beside SteamVR, that one allocation
/// ended the VR flight ("memory allocation of 838860800 bytes failed").
/// Now the sizes are known first, a world past the limits is refused with
/// nothing allocated for it, and one that fits is built into vectors
/// reserved once.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Measured {
    pub faces: usize,
    pub vertices: usize,
    pub indices: usize,
    /// The faces of them that go to an indexed mesh ([`Upload::meshes`]):
    /// they add no vertex and no index here.
    pub mesh_faces: usize,
}

impl Measured {
    /// The vertex buffer's bytes.
    #[must_use]
    pub fn vertex_bytes(&self) -> u64 {
        self.vertices as u64 * STRIDE
    }

    /// The index buffer's bytes.
    #[must_use]
    pub fn index_bytes(&self) -> u64 {
        self.indices as u64 * 4
    }

    /// **Why a device of `limits` cannot hold these meshes**, or `None` when
    /// it can. The vertices are bound as storage too, so they must fit a
    /// storage binding as well as a buffer; a buffer past the device's
    /// limits fails its mapping, which panics, so it is refused here.
    #[must_use]
    pub fn refused_by(&self, limits: &wgpu::Limits) -> Option<String> {
        let (vertices, indices) = (self.vertex_bytes(), self.index_bytes());
        let storage = u64::from(limits.max_storage_buffer_binding_size);
        let past =
            vertices > limits.max_buffer_size.min(storage) || indices > limits.max_buffer_size;
        past.then(|| {
            format!(
                "{} MB of vertices and {} MB of indices, past the device's {} MB a buffer and {} MB a storage binding; nothing was built",
                vertices >> 20,
                indices >> 20,
                limits.max_buffer_size >> 20,
                limits.max_storage_buffer_binding_size >> 20
            )
        })
    }
}

/// Each face's chunk origin, `None` for a face no chunk covers.
fn chunk_origins(upload: &Upload<'_>) -> Vec<Option<[f64; 3]>> {
    let mut origin_of: Vec<Option<[f64; 3]>> = vec![None; upload.faces.len()];
    for chunk in upload.chunks {
        for slot in origin_of.get_mut(chunk.faces.clone()).into_iter().flatten() {
            *slot = Some(chunk.origin);
        }
    }
    origin_of
}

/// Whether face `index` is drawn here: marked so, three corners or more,
/// and in a chunk.
fn draws(upload: &Upload<'_>, index: usize, corners: usize, origin: Option<[f64; 3]>) -> bool {
    upload.drawn.get(index).copied().unwrap_or(false) && corners >= 3 && origin.is_some()
}

/// Whether face `index` adds to the faces' meshes: drawn here ([`draws`]),
/// and not a face of an indexed mesh ([`meshed`]).
fn adds(upload: &Upload<'_>, index: usize, corners: usize, origin: Option<[f64; 3]>) -> bool {
    draws(upload, index, corners, origin) && meshed(upload, index).is_none()
}

/// The indexed mesh face `index` lies in ([`Upload::meshes`]), by its
/// place among them.
fn meshed(upload: &Upload<'_>, index: usize) -> Option<u32> {
    let at = upload.meshes.partition_point(|range| range.end <= index);
    upload
        .meshes
        .get(at)
        .filter(|range| range.contains(&index))
        .map(|_| at as u32)
}

/// **Each added corner's steepness** ([`slope_seams::steepness`]), in the
/// order [`build`] adds them: every face but the floor and the sky's is
/// smoothed, welded within its chunk, and a corner on the floor's plane
/// meets the floor.
fn steepness_of(upload: &Upload<'_>) -> Vec<f32> {
    let origin_of = chunk_origins(upload);
    let floor_y = upload
        .floor
        .and_then(|f| upload.faces.get(f))
        .and_then(|f| f.live_positions().first())
        .map(|p| p.y);
    let faces = upload.faces.iter().enumerate().filter_map(|(index, face)| {
        let positions = face.live_positions();
        let origin = origin_of[index];
        if !adds(upload, index, positions.len(), origin) {
            return None;
        }
        Some(slope_seams::FaceIn {
            origin: origin?,
            positions,
            normal: face
                .normal()
                .unwrap_or_else(|| winding_normal(positions[0], positions[1], positions[2])),
            smoothed: upload.floor != Some(index) && face.channel != ANIMATED_SKY_CHANNEL,
        })
    });
    slope_seams::steepness(faces, floor_y)
}

/// **Count the meshes [`build`] would make**, without making them.
#[must_use]
pub fn measure(upload: &Upload<'_>) -> Measured {
    let origin_of = chunk_origins(upload);
    let mut measured = Measured::default();
    for (index, face) in upload.faces.iter().enumerate() {
        // A load turns the window's loop between faces (ADR 0315).
        if index % 1024 == 0 {
            crate::flight_loading::breathe();
        }
        let corners = face.live_positions().len();
        if adds(upload, index, corners, origin_of[index]) {
            measured.faces += 1;
            measured.vertices += corners;
            measured.indices += 3 * (corners - 2);
        } else if draws(upload, index, corners, origin_of[index]) {
            measured.faces += 1;
            measured.mesh_faces += 1;
        }
    }
    measured
}

#[cfg(test)]
thread_local! {
    /// How many times this thread built a world's meshes: what the tests
    /// read to see that a refused world was never built.
    static BUILDS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// Build the meshes. A face the client did not mark, and one with fewer than
/// three corners (which the stage counts as degenerate and draws nothing
/// of), contributes no indices.
#[must_use]
pub fn build(upload: &Upload<'_>) -> Built {
    build_measured(upload, measure(upload))
}

/// [`build`], into vectors reserved once for what [`measure`] counted.
fn build_measured(upload: &Upload<'_>, measured: Measured) -> Built {
    #[cfg(test)]
    BUILDS.with(|builds| builds.set(builds.get() + 1));
    let faces = upload.faces;
    let origin_of = chunk_origins(upload);
    // The horizons' faces (`HORIZON_WORD`), each run of them its own.
    let mut horizon = vec![
        false;
        if upload.sheets.iter().any(|(_, w)| *w == HORIZON_WORD) {
            faces.len()
        } else {
            0
        }
    ];
    for (range, _) in upload.sheets.iter().filter(|(_, w)| *w == HORIZON_WORD) {
        if let Some(marks) = horizon.get_mut(range.start..range.end.min(faces.len())) {
            marks.fill(true);
        }
    }
    let mut built = Built {
        vertices: Vec::with_capacity(measured.vertices),
        indices: Vec::with_capacity(measured.indices),
        first_index: Vec::with_capacity(faces.len() + 1),
        mesh: mesh::Built::for_faces(measured.mesh_faces),
        ..Built::default()
    };
    built.first_index.push(0);
    // The indexed mesh the last face lay in, whose corners the next of its
    // faces may share.
    let mut open_mesh: Option<u32> = None;
    for (index, face) in faces.iter().enumerate() {
        // A load turns the window's loop between faces (ADR 0315).
        if index % 256 == 0 {
            crate::flight_loading::breathe();
        }
        let positions = face.live_positions();
        let origin = origin_of[index];
        let image = bound_image(face, upload.images);
        let offset = face.depth_offset_steps != 0.0;
        if offset {
            built.offset_steps = face.depth_offset_steps;
        }
        let mut run = Run {
            faces: index as u32..index as u32 + 1,
            image: image.map(|(index, _)| index as u32),
            alpha: image.is_some_and(|(_, image)| image.carries_alpha()),
            sky: face.channel == ANIMATED_SKY_CHANNEL,
            offset,
            horizon: horizon.get(index).copied().unwrap_or(false),
            mesh: None,
        };
        // **A face of an indexed mesh** ([`mesh`]): three indices of the
        // mesh's, whatever it is, so a face is always three on from the
        // last; its corners shared with its range's.
        let in_mesh = meshed(upload, index);
        if let Some(range) = in_mesh {
            if open_mesh != Some(range) {
                built.mesh.begin();
            }
            let mut found = mesh::MeshRun {
                range,
                first: built.mesh.indices.len() as u32,
                word: 0,
                smooth: false,
            };
            let drawn = draws(upload, index, positions.len(), origin) && positions.len() == 3;
            if let Some(origin) = origin.filter(|_| drawn) {
                built.faces += 1;
                built.bounds.add(
                    index as u32,
                    origin,
                    positions.iter().map(|p| local(*p, origin)),
                );
                let (texels, texel_flags, _) = texels_of(face, image.map(|(_, image)| image), 3);
                // **The albedo only where it is drawn**: a textured face's
                // colour is its texels', so its word leaves the albedo out,
                // and a placement's pieces in several images share one word
                // (and so one record: their depth and their shadows are then
                // one draw, as a face draw's are).
                found.word = u32::from(face.damage_level.min(15)) << DAMAGE_SHIFT
                    | if image.is_some() {
                        TEXTURED | texel_flags
                    } else {
                        u32::from(face.albedo[0])
                            | u32::from(face.albedo[1]) << 8
                            | u32::from(face.albedo[2]) << 16
                    };
                let target = upload.morph_target.and_then(|get| get(index));
                let smooth = target
                    .as_ref()
                    .and_then(|_| upload.smooth_normals.and_then(|get| get(index)));
                found.smooth = smooth.is_some();
                built.mesh.triangle(std::array::from_fn(|corner| {
                    let position = local(positions[corner], origin);
                    mesh::Corner {
                        position,
                        uv: texels[corner],
                        normal: smooth.map_or([0.0; 3], |n| n[0][corner]),
                        target_position: target
                            .as_ref()
                            .map_or(position, |f| local(f.positions[corner], origin)),
                        target_uv: target.as_ref().map_or(texels[corner], |f| f.texels[corner]),
                        target_normal: smooth.map_or([0.0; 3], |n| n[1][corner]),
                    }
                }));
            } else {
                built.mesh.blank();
            }
            let same = |open: &Run| {
                (&open.image, open.alpha, open.sky, open.offset, open.horizon)
                    == (&run.image, run.alpha, run.sky, run.offset, run.horizon)
                    && open.mesh.is_some_and(|m| {
                        (m.range, m.word, m.smooth) == (range, found.word, found.smooth)
                    })
            };
            match built.runs.last_mut() {
                Some(open) if same(open) => open.faces.end = index as u32 + 1,
                _ => {
                    run.mesh = Some(found);
                    built.runs.push(run);
                }
            }
            open_mesh = in_mesh;
            built.first_index.push(built.indices.len() as u32);
            continue;
        }
        open_mesh = None;
        // A run breaks where the way its faces draw does; a face that adds
        // no indices joins whatever run of the faces' is open.
        let adds = adds(upload, index, positions.len(), origin);
        match (adds, built.runs.last_mut()) {
            (false, Some(open)) if open.mesh.is_none() => open.faces.end = index as u32 + 1,
            (true, Some(open))
                if open.mesh.is_none()
                    && (&open.image, open.alpha, open.sky, open.offset, open.horizon)
                        == (&run.image, run.alpha, run.sky, run.offset, run.horizon) =>
            {
                open.faces.end = index as u32 + 1;
            }
            _ => built.runs.push(run),
        }
        let Some(origin) = origin.filter(|_| adds) else {
            built.first_index.push(built.indices.len() as u32);
            continue;
        };
        built.faces += 1;
        built.bounds.add(
            index as u32,
            origin,
            positions.iter().map(|p| local(*p, origin)),
        );
        let normal = face
            .normal()
            .unwrap_or_else(|| winding_normal(positions[0], positions[1], positions[2]));
        let unit = normal.normalised();
        let centre = centre_of(positions);
        let (texels, texel_flags, height) =
            texels_of(face, image.map(|(_, image)| image), positions.len());
        let base = built.vertices.len() as u32;
        let word = u32::from(face.albedo[0])
            | u32::from(face.albedo[1]) << 8
            | u32::from(face.albedo[2]) << 16
            | u32::from(face.damage_level.min(15)) << DAMAGE_SHIFT
            | if image.is_some() {
                TEXTURED | texel_flags
            } else {
                0
            }
            | if upload.floor == Some(index) {
                FLOOR
            } else {
                0
            };
        // **Through the original's fan**: a textured face whose texels its
        // triangles decide, and the floor, under the original's fan.
        let fanned = upload.fan == WorldFan::Original
            && image.is_some()
            && (upload.floor == Some(index) || !affine(positions, &texels[..positions.len()]));
        let face_word =
            base | (positions.len() as u32) << CORNER_SHIFT | if fanned { NON_AFFINE } else { 0 };
        let rank = if fanned {
            built.fan_faces.push(index as u32);
            built.fan_words.push(face_word);
            built.fan_words.len() as u32 - 1
        } else {
            NO_FAN
        };
        let centre_local = local(centre, origin);
        let light = flat_term(&upload.lighting, normal);
        let corners: Vec<[f64; 3]> = positions
            .iter()
            .map(|p| {
                [
                    f64::from(p.x) - origin[0],
                    f64::from(p.y) - origin[1],
                    f64::from(p.z) - origin[2],
                ]
            })
            .collect();
        let target = upload.morph_target.and_then(|get| get(index));
        let smooth = target
            .as_ref()
            .filter(|_| positions.len() == 3)
            .and_then(|_| upload.smooth_normals.and_then(|get| get(index)));
        let count = positions.len();
        for (corner, position) in positions.iter().enumerate() {
            // Corner `k` begins the fan triangle `k, k + 1, 0`.
            let [plane, map_u, map_v] = if (1..count - 1).contains(&corner) {
                let texel = |i: usize| texels[i].map(f64::from);
                triangle_map(
                    [corners[corner], corners[corner + 1], corners[0]],
                    [texel(corner), texel(corner + 1), texel(0)],
                )
            } else {
                [[0.0; 3]; 3]
            };
            built.vertices.push(Vertex {
                position: local(*position, origin),
                uv: texels[corner],
                normal: smooth.map_or([unit.x, unit.y, unit.z], |n| n[0][corner]),
                centre: centre_local,
                light_height: [light, height],
                face: face_word,
                word,
                // Morph draws reuse triangle-only plane/map storage. Ordinary
                // draws retain the original layout and arithmetic exactly.
                plane: target
                    .as_ref()
                    .map_or(plane, |f| local(f.positions[corner], origin)),
                map_u: target.as_ref().map_or(map_u, |f| {
                    [
                        f.texels[corner][0],
                        f.texels[corner][1],
                        if smooth.is_some() { 1.0 } else { 0.0 },
                    ]
                }),
                map_v: smooth.map_or(map_v, |n| n[1][corner]),
                fan: rank,
            });
        }
        if upload.floor == Some(index) {
            built.floor_corners = Some(std::array::from_fn(|i| corners[i].map(|v| v as f32)));
        }
        // **Each fan triangle begun by its own corner**, `k, k + 1, 0`
        // rather than `0, k, k + 1`: the same triangle, and its first
        // corner, whose values a flat varying takes, is one no other
        // triangle of the face begins with.
        for [a, b, c] in fan(count) {
            built
                .indices
                .extend([base + b as u32, base + c as u32, base + a as u32]);
        }
        built.first_index.push(built.indices.len() as u32);
    }
    debug_assert_eq!(
        (built.faces, built.vertices.len(), built.indices.len()),
        (measured.faces, measured.vertices, measured.indices),
        "the meshes as measured"
    );
    built.bounds.finish();
    built
}

/// **`MERCS_WORLD_SPLIT=on|off`** (the M2's frame, 2026-10-29): the
/// Enhanced world's faces drawn by a build of its shader for their kind
/// ([`face_kind`], the shader's `FACES`), each without the other kinds'
/// paths. The shader is one for every face, and its largest path (a remade
/// terrain material's layers) slowed every world fragment on the M2: the
/// `sig2scn1` self-test's heaviest views took about 3.8 ms less of the GPU
/// (25.1 to 21.35), its p95 frame about 4.7 less. The same arithmetic: the
/// Commando's stills the same to the byte, and of the shading review's 20
/// views of `sig2scn1` 19, the last 3 pixels by one level (Metal's
/// rounding in the material's build). **On by default everywhere since
/// 2026-10-29** (the 3090 under Vulkan: the stills and a sig2 self-test's
/// frames the same to the byte, the GPU 0.06 ms less busy in quiet flight,
/// 0.05 in the city); `off` draws with one build, as before.
pub const SPLIT_LEVER: &str = "MERCS_WORLD_SPLIT";

/// **`MERCS_WORLD_FOG_EXIT=on|off`** (the M2's frame, 2026-10-29): the
/// Enhanced world's opaque faces past the fog's end, where it takes the
/// whole of their colour and nothing they glow shows through, drawn as the
/// fog without being lit (the shader's `FOG_EXIT`). On `sig2scn1` the GPU's
/// time followed the remade sheets' farthest level, up to 285,000 triangles
/// past 2.2 km, all of it under the fog. The same to the byte (the shading
/// review's 20 views of `sig2scn1`, its distance sweep past the fog among
/// them, and the Commando's stills); about 0.8 ms off the self-test's
/// heaviest views. The triangles themselves still cost about 2 ms more
/// there, which only a coarser far level would take. **On by default
/// everywhere since 2026-10-29** (the 3090 under Vulkan: the stills and a
/// sig2 self-test's frames the same to the byte, the GPU 0.11 ms less busy
/// in quiet flight, 0.04 in the city); `off` lights every face, as before.
pub const FOG_EXIT_LEVER: &str = "MERCS_WORLD_FOG_EXIT";

/// Whether [`FOG_EXIT_LEVER`] leaves it on (all but `off`).
#[must_use]
pub fn fog_exit_on() -> bool {
    !std::env::var(FOG_EXIT_LEVER).is_ok_and(|v| v.trim().eq_ignore_ascii_case("off"))
}

/// **`MERCS_WORLD_SHADER_OUT=<folder>`** (the android lane's phase D, a
/// measurement instrument): each world module's WGSL written there as the
/// device is handed it (`world-<n>.wgsl`), and a line with the pipeline
/// overrides a flight gives it, for a vendor's offline compiler
/// (`shader_dump`'s `MERCS_SHADER_EXTRA`). Unset, nothing is written.
pub const SHADER_OUT_LEVER: &str = "MERCS_WORLD_SHADER_OUT";

/// [`SHADER_OUT_LEVER`]'s work for one module.
fn written_out(source: &str, materials: bool, falloff: bool) {
    static WRITTEN: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let Some(folder) = std::env::var_os(SHADER_OUT_LEVER).filter(|v| !v.is_empty()) else {
        return;
    };
    let n = WRITTEN.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let path = std::path::Path::new(&folder).join(format!("world-{n}.wgsl"));
    let written = std::fs::create_dir_all(&folder).and_then(|()| std::fs::write(&path, source));
    println!(
        "world shader: {} {} (materials {materials}; GLOW_TIGHT {}, FOG_EXIT {}, PROBE {}, falloff {falloff}; {SHADER_OUT_LEVER})",
        path.display(),
        if written.is_ok() {
            "written"
        } else {
            "NOT written"
        },
        u8::from(falloff && glow() != Glow::Exact),
        u8::from(fog_exit_on()),
        probe_bits(),
    );
}

/// [`SHADER_OUT_LEVER`] for another module of the frame (the cockpit
/// interior's, the remade Mechs', the dressing's; the Mali lane,
/// 2026-11-30): its WGSL as the device is handed it, written as
/// `<name>.wgsl`, the last one made of a name kept. Unset, nothing is
/// written.
pub(super) fn module_out(name: &str, source: &str) {
    let Some(folder) = std::env::var_os(SHADER_OUT_LEVER).filter(|v| !v.is_empty()) else {
        return;
    };
    let path = std::path::Path::new(&folder).join(format!("{name}.wgsl"));
    let written = std::fs::create_dir_all(&folder).and_then(|()| std::fs::write(&path, source));
    println!(
        "{name} shader: {} {} ({SHADER_OUT_LEVER})",
        path.display(),
        if written.is_ok() {
            "written"
        } else {
            "NOT written"
        },
    );
}

/// **`MERCS_WORLD_PROBE=<bits>`** (lane city960, a measurement instrument):
/// the world shader's `PROBE` override, each bit leaving one part of the
/// enhanced shading out (`world.wgsl` names them); unset or 0 draws as
/// before.
fn probe_bits() -> f64 {
    std::env::var("MERCS_WORLD_PROBE")
        .ok()
        .and_then(|v| v.trim().parse::<u32>().ok())
        .map_or(0.0, f64::from)
}

/// **`MERCS_WORLD_PREPASS=on|off`** (lane city-gpu, 2026-11-05; **on by
/// default** since 2026-11-06, the owner's word, Classic too, ADR 0156):
/// under the enhanced variant (which Classic on the GPU device takes too,
/// with its linear filter and mips) the resident world's opaque faces
/// (neither keyed, nor the floor's depth offset, nor a horizon) have their
/// depth drawn first, with no colour, before anything else of the view's
/// pass but the cockpit's depth, and are then drawn shaded as before
/// against it. On the
/// GTX 960 in the owner's city flight the faces were shaded several times a
/// pixel, the street's buildings lying in no order to the eye. Exact: with
/// the depth test less-or-equal, the face that wins a pixel is the last of
/// those nearest the eye either way, so the same face is shaded there and
/// everything else of the pass meets the same nearest depth it would have
/// met by the end. The two passes must place every corner at the same depth
/// to the bit, so the shader's position is `@invariant` while it is on (as
/// the cockpit's own depth pass, `interior.rs`), which moved 4 of the 6.2
/// million pixels of three stills at 45 s into the owner's city flight on
/// the GTX 960 (one by 36 levels, an edge's z-fight), the shading the same
/// elsewhere to the byte; the world's faces 0.4 to 0.9 ms less busy there.
/// `off` (or `0`) draws as before, the shader as it was, every face shaded
/// as it comes; any other word is on. Said once on the console.
///
/// **Off by default on Android** (the owner's word, 2026-12-03): a
/// tile-based GPU removes hidden surfaces itself, and the second trip
/// through its tiler cost the phone 0.8 to 3 ms on sig2scn1 with the remade
/// world indexed and nothing on bet1scn1, its stills showing no anomaly
/// (ADR 0223). A word there turns it on.
pub const PREPASS_LEVER: &str = "MERCS_WORLD_PREPASS";

/// Whether a [`PREPASS_LEVER`] word leaves it on: all but `off` or `0`, and
/// with no word all but Android.
#[must_use]
pub fn prepass_from(word: Option<&str>) -> bool {
    match word {
        Some(word) => !matches!(word.trim().to_ascii_lowercase().as_str(), "off" | "0"),
        None => !super::ANDROID,
    }
}

/// [`prepass_from`] the environment's word, said once.
#[must_use]
pub fn prepass_on() -> bool {
    static SAID: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *SAID.get_or_init(|| {
        let on = prepass_from(std::env::var(PREPASS_LEVER).ok().as_deref());
        println!(
            "world prepass: {} ({PREPASS_LEVER})",
            if on {
                "the opaque faces' depth drawn first, then shaded against it"
            } else {
                "off, every face shaded as it comes"
            }
        );
        on
    })
}

/// The shader's position made `@invariant`, for the depth drawn twice.
#[must_use]
pub fn invariant_position(source: &str) -> String {
    source.replace(
        "    @builtin(position) clip: vec4<f32>,",
        "    @invariant @builtin(position) clip: vec4<f32>,",
    )
}

/// Whether [`SPLIT_LEVER`] leaves it on (all but `off`).
#[must_use]
pub fn split_on() -> bool {
    !std::env::var(SPLIT_LEVER).is_ok_and(|v| v.trim().eq_ignore_ascii_case("off"))
}

/// **`MERCS_WORLD_UNLIT=on|off`** (lane city960, ADR 0161; on by default):
/// under the Enhanced variant a piece that no point light can reach is drawn
/// by a build of the world's shader without the point lights' fragment
/// loops (the shader's `POINT_LIGHTS` false). Chosen per draw on the CPU,
/// each frame ([`unlit_draw`]): no point light this frame, or the draw's
/// gate (N04) marks no light and gates every face it holds, the piece not
/// holding the floor on an ordinary draw (the floor keeps the stage's own law).
/// Exact by construction: there each loop adds `0 × (a finite blast term)`
/// or runs no iteration, and the lamps are kept. On the GTX 960 in the
/// owner's city flight the loops' code cost the world's faces about 2.5 ms
/// with no light bit set on any world draw; `off` draws every piece with
/// the loops built in, as before.
pub const UNLIT_LEVER: &str = "MERCS_WORLD_UNLIT";

/// Whether a [`UNLIT_LEVER`] word leaves it on (all but `off` or `0`).
#[must_use]
pub fn unlit_from(word: Option<&str>) -> bool {
    !word.is_some_and(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "off" | "0"))
}

/// [`unlit_from`] the environment's word.
#[must_use]
pub fn unlit_on() -> bool {
    unlit_from(std::env::var(UNLIT_LEVER).ok().as_deref())
}

/// **`MERCS_WORLD_GLOW=exact|tight|merged[:<metres>]`** (lane glow-cheap,
/// ADR 0171; `tight` by default since the owner's word of 2026-11-06): how
/// the point lights' glow on the world's material faces is summed under the
/// falloff. `exact` as before round nine. `tight`
/// sums a gated draw's lights by `1 / r²` and one inverse square root
/// without branches, and reads the blast's cube once for the lights it
/// shadows rather than once a light (the shader's `GLOW_TIGHT`). `merged`
/// is `tight` with the fires that stand in one cube of a world-anchored
/// grid `<metres>` on a side (default [`GLOW_MERGE_METRES`]) drawn on the
/// world's faces as one light at their middle, their colours summed
/// ([`merged_lights`]).
pub const GLOW_LEVER: &str = "MERCS_WORLD_GLOW";

/// The side, metres, of the grid's cubes [`Glow::Merged`] gathers by default.
pub const GLOW_MERGE_METRES: f32 = 12.0;

/// How the glow is summed ([`GLOW_LEVER`]).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Glow {
    Exact,
    Tight,
    /// Tight, the fires gathered in cubes this many archive units across.
    Merged(f32),
}

/// What a [`GLOW_LEVER`] word says: `tight` for none, an empty or an
/// unknown one.
#[must_use]
pub fn glow_from(word: Option<&str>) -> Glow {
    let word = word
        .map(|w| w.trim().to_ascii_lowercase())
        .unwrap_or_default();
    let (head, metres) = word.split_once(':').unwrap_or((word.as_str(), ""));
    match head {
        "exact" => Glow::Exact,
        "merged" | "merge" => {
            let metres = metres
                .parse::<f32>()
                .ok()
                .filter(|m| m.is_finite() && *m > 0.0)
                .unwrap_or(GLOW_MERGE_METRES);
            Glow::Merged(metres * 100.0)
        }
        _ => Glow::Tight,
    }
}

/// [`glow_from`] the environment's word, said once when it is not the
/// default `tight`.
#[must_use]
pub fn glow() -> Glow {
    static SAID: std::sync::OnceLock<Glow> = std::sync::OnceLock::new();
    *SAID.get_or_init(|| {
        let glow = glow_from(std::env::var(GLOW_LEVER).ok().as_deref());
        match glow {
            Glow::Tight => {}
            Glow::Exact => println!("world glow: exact, as before round nine ({GLOW_LEVER})"),
            Glow::Merged(units) => println!(
                "world glow: tight, the fires in {:.1} m cubes gathered ({GLOW_LEVER})",
                units / 100.0
            ),
        }
        glow
    })
}

/// **The frame's point lights with the fires gathered** ([`Glow::Merged`]):
/// of the first [`MAX_LIGHTS`], the falloff lights that stand in one cube
/// of a grid `within` on a side, anchored to the world (so a group never
/// depends on the list's order, which the frame's pick changes as the eye
/// moves), and share a reach and a colour's hue (a fire's, flickering:
/// every channel in the same ratio to within a thousandth) are one group;
/// the light whose cube shadows (`keep`, within 8 units, as `blast_lit`
/// finds it) stays alone. A group is one light at its lights' middle
/// weighted by their strength (so the sum's first-order change across the
/// group cancels), their colours summed, in the order of its first light.
/// A light alone stays as it was, to the bit.
#[must_use]
pub fn merged_lights(lights: &[PointLight], keep: Option<Vec3>, within: f32) -> Vec<PointLight> {
    struct Group {
        cell: [i64; 3],
        lights: Vec<PointLight>,
    }
    #[allow(clippy::cast_possible_truncation)]
    let cell = |p: Vec3| [p.x, p.y, p.z].map(|c| (f64::from(c) / f64::from(within)).floor() as i64);
    let kept = |light: &PointLight| {
        keep.is_some_and(|k| {
            let d = light.position.minus(k);
            d.dot(d) <= 64.0
        })
    };
    let hue = |a: [f32; 3], b: [f32; 3]| {
        let (sa, sb) = (a[0] + a[1] + a[2], b[0] + b[1] + b[2]);
        sa > 0.0 && sb > 0.0 && (0..3).all(|c| (a[c] / sa - b[c] / sb).abs() <= 1.0e-3)
    };
    let mut groups: Vec<Group> = Vec::new();
    for light in lights.iter().take(MAX_LIGHTS) {
        let joins = (light.falloff && !kept(light))
            .then(|| {
                let at = cell(light.position);
                groups.iter().position(|g| {
                    let other = &g.lights[0];
                    g.cell == at
                        && other.falloff
                        && !kept(other)
                        && other.radius == light.radius
                        && hue(other.colour, light.colour)
                })
            })
            .flatten();
        match joins {
            Some(g) => groups[g].lights.push(*light),
            None => groups.push(Group {
                cell: cell(light.position),
                lights: vec![*light],
            }),
        }
    }
    groups
        .into_iter()
        .map(|g| {
            if g.lights.len() == 1 {
                return g.lights[0];
            }
            let strength = |l: &PointLight| l.colour[0] + l.colour[1] + l.colour[2];
            let total: f32 = g.lights.iter().map(strength).sum();
            let mut at = [0.0f64; 3];
            let mut colour = [0.0f32; 3];
            for l in &g.lights {
                let w = f64::from(strength(l) / total);
                at[0] += w * f64::from(l.position.x);
                at[1] += w * f64::from(l.position.y);
                at[2] += w * f64::from(l.position.z);
                for (sum, c) in colour.iter_mut().zip(l.colour) {
                    *sum += c;
                }
            }
            #[allow(clippy::cast_possible_truncation)]
            PointLight {
                position: Vec3::new(at[0] as f32, at[1] as f32, at[2] as f32),
                colour,
                ..g.lights[0]
            }
        })
        .collect()
}

/// **Whether no point light can add to any face of a piece** (`gate` its
/// draw record's words, `lights` the frame's count, `holds_floor` whether
/// the floor's face is among its faces): no light this frame; or the gate on
/// (`y`), no light marked (`x`), and not an ordinary draw (`z`) holding the
/// floor, which takes the lights by the stage's box whatever the gate.
#[must_use]
pub fn unlit_draw(gate: [u32; 4], lights: usize, holds_floor: bool) -> bool {
    lights == 0 || (gate[1] != 0 && gate[0] == 0 && !(gate[2] != 0 && holds_floor))
}

/// **The unlit build a piece takes** ([`World::unlit`]), by its kind
/// ([`face_kind`]) where the kinds are split, and whether it keys; none
/// for the floor's offset ones and the horizons.
#[must_use]
fn unlit_slot(split: bool, kind: usize, pipeline: usize) -> Option<usize> {
    if pipeline == HORIZON_SLOT || pipeline & pipeline_slot(false, true) != 0 {
        return None;
    }
    let keyed = pipeline & pipeline_slot(true, false);
    Some(if split { 2 * (kind - 1) + keyed } else { keyed })
}

/// **The kind of face a piece holds**, as the shader's `FACES` numbers it:
/// 1 an image with a remade material, 2 an image without one, 3 flat.
#[must_use]
fn face_kind(image: Option<u32>, materials: Option<&super::world_materials::Slots>) -> usize {
    match image {
        None => 3,
        Some(index) if materials.is_some_and(|slots| slots.has_material(index)) => 1,
        Some(_) => 2,
    }
}

/// **The word a remade sheet's horizon carries** (`Upload::sheets`, the
/// draw record's `gate.w`; `resident_world::HORIZON_LEVER`): its faces are
/// the original's, drawn by [`World::horizon`]'s pipeline.
pub const HORIZON_WORD: u32 = 3;

/// The pipeline a horizon's piece names, past [`pipeline_slot`]'s four.
const HORIZON_SLOT: usize = 4;

/// `MERCS_DRAW_LEAN=on` (the android lane, 2026-11-29): state set on a pass
/// only where it changes. The world's material slots' group (group 2) is
/// set with each new image only when it is another group, and the stage's
/// draws set their pipeline only when another is in force. A frame on the
/// phone set group 2 again unchanged 457 times and the stage's pipeline 31,
/// each a call through wgpu's recording and Mali's driver. The state the
/// GPU draws with is the same; off (the default), every set as before.
pub const DRAW_LEAN_LEVER: &str = "MERCS_DRAW_LEAN";

/// Whether [`DRAW_LEAN_LEVER`] is on.
#[must_use]
pub fn draw_lean() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| {
        std::env::var(DRAW_LEAN_LEVER).is_ok_and(|v| v.trim().eq_ignore_ascii_case("on"))
    })
}

/// `MERCS_SHEET_BATCH=on|off` (lane sheet-batch): `resident_world::BATCH_LEVER`
/// tells what it does. Named and read here, as the device's probes build
/// this module without the client's.
pub const SHEET_BATCH_LEVER: &str = "MERCS_SHEET_BATCH";

/// Whether [`SHEET_BATCH_LEVER`] is on: anything but `off`.
#[must_use]
pub fn sheet_batch_on() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| sheet_batch_from(std::env::var(SHEET_BATCH_LEVER).ok().as_deref()))
}

/// [`SHEET_BATCH_LEVER`]'s value read.
#[must_use]
pub fn sheet_batch_from(value: Option<&str>) -> bool {
    !value.is_some_and(|v| v.trim().eq_ignore_ascii_case("off"))
}

/// **The remade sheets' ranges put in order** (lane sheet-batch,
/// `resident_world::BATCH_LEVER`): by their first face, and whether no two
/// of them meet, which is what lets [`sheet_word`] search them. Ranges that
/// meet are left as they came, and every one is asked, as before.
#[must_use]
pub fn sheets_ordered(sheets: Vec<(Range<u32>, u32)>) -> (Vec<(Range<u32>, u32)>, bool) {
    let mut ordered = sheets.clone();
    ordered.sort_by_key(|(r, _)| (r.start, r.end));
    if ordered.windows(2).all(|w| w[0].0.end <= w[1].0.start) {
        (ordered, true)
    } else {
        (sheets, false)
    }
}

/// **The word the draw beginning at `face` carries** (`gate.w`): that of
/// the remade sheet's range holding it, 0 for any other draw. `in_order`
/// ([`sheets_ordered`]) finds the one range that can hold it by a search;
/// otherwise the first of `sheets` that holds it, each asked in turn (on
/// out1's terrain made anew 1,143 ranges a draw, about 600 draws a frame).
#[must_use]
pub fn sheet_word(sheets: &[(Range<u32>, u32)], in_order: bool, face: u32) -> u32 {
    if in_order {
        let at = sheets.partition_point(|(r, _)| r.end <= face);
        sheets
            .get(at)
            .filter(|(r, _)| r.contains(&face))
            .map_or(0, |(_, word)| *word)
    } else {
        sheets
            .iter()
            .find(|(r, _)| r.contains(&face))
            .map_or(0, |(_, word)| *word)
    }
}

/// The pipelines a draw chooses between: whether it keys, and whether it
/// carries the floor's depth offset.
fn pipeline_slot(keyed: bool, offset: bool) -> usize {
    usize::from(keyed) | usize::from(offset) << 1
}

/// `MERCS_WORLD_BATCH=on` (the android lane, 2026-11-29): a recorded call's
/// opaque pieces drawn in order of their state. On the phone a frame drew
/// 482 world pieces, nearly each with another image (two bind groups
/// each), every call through wgpu's recording and Mali's driver. Under the
/// lever [`Hardware::encode_world`] draws them in [`batched`]'s order: sorted,
/// those that then meet joined. The depth prepass and the shadow casters
/// keep the recorded order: they join a placement's pieces across images
/// (sorted, they drew 499 and 416 times a frame against 96 and 83). **Not
/// exact**: where two opaque faces lie at one depth the later one drawn
/// wins (`LessEqual`), and the order changes. Off (the default), the
/// pieces as recorded.
pub const BATCH_LEVER: &str = "MERCS_WORLD_BATCH";

/// Whether [`BATCH_LEVER`] is on.
#[must_use]
pub fn batch_on() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| {
        std::env::var(BATCH_LEVER).is_ok_and(|v| v.trim().eq_ignore_ascii_case("on"))
    })
}

/// **The opaque pieces in order of their state** ([`BATCH_LEVER`]). A keyed
/// piece (it blends) and a horizon's piece stay where they are, and no
/// piece passes one: the runs of other pieces between them are each sorted
/// by pipeline, unlit build and image (stable, so a draw's own pieces keep
/// their order), and pieces that then meet (one image, one placement, one
/// pipeline and build, indices running on) are joined, as `record_world`
/// joins them.
#[must_use]
pub fn batched(pieces: Vec<Piece>) -> Vec<Piece> {
    let barrier = |piece: &Piece| {
        piece.pipeline == HORIZON_SLOT || piece.pipeline & pipeline_slot(true, false) != 0
    };
    let mut sorted = Vec::with_capacity(pieces.len());
    let mut run: Vec<Piece> = Vec::new();
    let flush = |run: &mut Vec<Piece>, sorted: &mut Vec<Piece>| {
        run.sort_by_key(|p| (p.pipeline, p.unlit, p.image));
        sorted.append(run);
    };
    for piece in pieces {
        if barrier(&piece) {
            flush(&mut run, &mut sorted);
            sorted.push(piece);
        } else {
            run.push(piece);
        }
    }
    flush(&mut run, &mut sorted);
    let mut joined: Vec<Piece> = Vec::with_capacity(sorted.len());
    for piece in sorted {
        match joined.last_mut() {
            Some(last)
                if !barrier(&piece)
                    && last.image == piece.image
                    && last.instance == piece.instance
                    && last.pipeline == piece.pipeline
                    && last.unlit == piece.unlit
                    && last.indices.end == piece.indices.start =>
            {
                last.indices.end = piece.indices.end;
            }
            _ => joined.push(piece),
        }
    }
    joined
}

/// One piece of a recorded draw: an image (`None`: flat), a range of the
/// index buffer, the draw record it is placed by, and its pipeline.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Piece {
    pub image: Option<u32>,
    pub indices: Range<u32>,
    pub instance: u32,
    pub pipeline: usize,
    /// No point light can reach it ([`unlit_draw`]): drawn by an unlit
    /// build where there is one ([`unlit_slot`]).
    pub unlit: bool,
}

/// **The faces whose indices a piece's `indices` hold**, or a few more:
/// from the last face beginning at or before its first index to the first
/// face beginning at or past its end (faces adding no indices between are
/// taken in, which only widens a light test).
#[must_use]
pub fn piece_faces(first_index: &[u32], indices: &Range<u32>) -> Range<u32> {
    let from = first_index
        .partition_point(|&i| i <= indices.start)
        .saturating_sub(1);
    let to = first_index.partition_point(|&i| i < indices.end);
    from as u32..to.max(from) as u32
}

/// The indexed draws a run of faces is in a pass with `sky_keyed`: one per
/// run it crosses, empty ones left out.
#[must_use]
pub fn pieces(
    built_runs: &[Run],
    first_index: &[u32],
    faces: Range<u32>,
    instance: u32,
    sky_keyed: bool,
) -> Vec<Piece> {
    let mut out = Vec::new();
    let count = first_index.len().saturating_sub(1) as u32;
    let (start, end) = (faces.start.min(count), faces.end.min(count));
    if start >= end {
        return out;
    }
    let from = built_runs.partition_point(|run| run.faces.end <= start);
    for run in &built_runs[from..] {
        if run.faces.start >= end {
            break;
        }
        let a = first_index[run.faces.start.max(start) as usize];
        let b = first_index[run.faces.end.min(end) as usize];
        if a < b {
            out.push(Piece {
                image: run.image,
                indices: a..b,
                instance,
                pipeline: if run.horizon {
                    HORIZON_SLOT
                } else {
                    pipeline_slot(run.keys(sky_keyed), run.offset)
                },
                unlit: false,
            });
        }
    }
    out
}

/// Whether a placement's linear part is the identity, to the bit: such a
/// draw takes the face's uploaded flat term, and any other recomputes it
/// from the turned normal, as the stage does from the carried corners.
#[must_use]
pub fn is_unturned(rows: &[[f32; 4]; 3]) -> bool {
    (0..3).all(|r| (0..3).all(|c| rows[r][c] == if r == c { 1.0 } else { 0.0 }))
}

/// The damage appearance as the shader's mode number.
fn damage_mode(appearance: DamageAppearance) -> f32 {
    match appearance {
        DamageAppearance::Darkens => 0.0,
        DamageAppearance::DarkensGraded => 1.0,
        DamageAppearance::Brightens => 2.0,
    }
}

/// **`MERCS_SLOPE_LEAN=on|<least weight>`** (ADR 0225): the steep rock's
/// layer read only where it is seen. The layer is nine filtered samples a
/// fragment (albedo, surface and normal along each of three axes) over the
/// base layer's three and its emission, and on the phone's sig2scn1 it was
/// half the frame (17 ms of 33). Under the lever:
///
/// - **an axis whose weight is under `least` is not read** (0.01 with `on`):
///   the weights are a fourth power, so a wall that faces one axis reads
///   that axis alone, three samples for nine. The axes read are weighed
///   among themselves, so nothing darkens; a texel moves by under `least`
///   of the rock's own contrast;
/// - **the base layer is not read where the rock covers it whole** (its
///   weight 1, on a face that neither keys nor carries windows): its three
///   samples and its emission were multiplied by nought there. Exact.
///
/// The relief ground's shader holds the same function and reads it by the
/// first rule too (`terrain::ground_source_with`), its riverbeds with it,
/// where `terrain::LEAN_GROUND_LEVER` lets it (not by default on Android);
/// the second is the world's faces' alone.
///
/// **On by default at 0.01** (the owner's word, 2026-12-03: Enhanced
/// everywhere). `off` (or `0`): the shader's text as it was. It acts only
/// where a paired material's steep rock is drawn.
pub const SLOPE_LEAN_LEVER: &str = "MERCS_SLOPE_LEAN";

/// The least weight an axis is read at by default ([`SLOPE_LEAN_LEVER`]).
pub const SLOPE_LEAN_LEAST: f32 = 0.01;

/// What a [`SLOPE_LEAN_LEVER`] word asks: the least weight an axis is read
/// at, or `None` for the layer as it was (`off` or `0`). A number between
/// nought and 0.3 is that least; any other word, or none, is
/// [`SLOPE_LEAN_LEAST`].
#[must_use]
pub fn slope_lean_from(word: Option<&str>) -> Option<f32> {
    let word = word.map(|word| word.trim().to_ascii_lowercase());
    match word.as_deref() {
        Some("off" | "0") => None,
        Some(word) => Some(
            word.parse::<f32>()
                .ok()
                .filter(|least| (0.0..0.3).contains(least) && *least > 0.0)
                .unwrap_or(SLOPE_LEAN_LEAST),
        ),
        None => Some(SLOPE_LEAN_LEAST),
    }
}

#[cfg(test)]
thread_local! {
    /// A test's own choice of [`SLOPE_LEAN_LEVER`], this thread's.
    pub(super) static SLOPE_LEAN_FORCED: std::cell::Cell<Option<Option<f32>>> =
        const { std::cell::Cell::new(None) };
}

/// [`slope_lean_from`] the environment's word. The world's shader and the
/// relief ground's (`terrain::ground_source_with`) both ask.
pub(super) fn slope_lean() -> Option<f32> {
    #[cfg(test)]
    if let Some(forced) = SLOPE_LEAN_FORCED.with(std::cell::Cell::get) {
        return forced;
    }
    static LEAST: std::sync::OnceLock<Option<f32>> = std::sync::OnceLock::new();
    *LEAST.get_or_init(|| {
        let least = slope_lean_from(std::env::var(SLOPE_LEAN_LEVER).ok().as_deref());
        if let Some(least) = least {
            println!(
                "world shader: the steep rock read only where it is seen: an axis under {least} of the weight not read, a face's base layer not read under the whole rock ({SLOPE_LEAN_LEVER}; the relief ground's rock follows unless {} is off, as it is by default on Android)",
                super::terrain::LEAN_GROUND_LEVER
            );
        }
        least
    })
}

/// **The steep rock's function read lean** ([`SLOPE_LEAN_LEVER`]): `source`
/// with `slope_surface` reading only the axes at `least` of the weight or
/// more. The world's shader and the relief ground's hold the same function
/// (`slope_materials.wgsl`), and both take this. `None` where the text has
/// no such function (a variant without the materials).
#[must_use]
pub fn slope_surface_lean(source: &str, least: f32) -> Option<String> {
    let body = format!(
        "    let q = (p + frame.slope_origin.xyz) * frame.slope_origin.w;
    let dx = px * frame.slope_origin.w;
    let dy = py * frame.slope_origin.w;
    let raw = pow(abs(n), vec3<f32>(4.0));
    let w = raw / max(dot(raw, vec3<f32>(1.0)), 0.00001);
    // **Only the axes that are seen** (`MERCS_SLOPE_LEAN`): one whose
    // weight is under the least adds under that share of the rock's own
    // contrast, and is not read; those read are weighed among themselves.
    var albedo = vec3<f32>(0.0);
    var orm = vec3<f32>(0.0);
    var bump = vec3<f32>(0.0);
    var kept = 0.0;
    if w.x >= {least:?} {{
        albedo += textureSampleGrad(slope_albedo, material_sampler, q.zy, dx.zy, dy.zy).rgb * w.x;
        orm += textureSampleGrad(slope_orm, material_sampler, q.zy, dx.zy, dy.zy).rgb * w.x;
        let t = textureSampleGrad(slope_normal, material_sampler, q.zy, dx.zy, dy.zy).xy * 2.0 - vec2<f32>(1.0);
        bump += vec3<f32>(0.0, -t.y, t.x) * w.x;
        kept += w.x;
    }}
    if w.y >= {least:?} {{
        albedo += textureSampleGrad(slope_albedo, material_sampler, q.xz, dx.xz, dy.xz).rgb * w.y;
        orm += textureSampleGrad(slope_orm, material_sampler, q.xz, dx.xz, dy.xz).rgb * w.y;
        let t = textureSampleGrad(slope_normal, material_sampler, q.xz, dx.xz, dy.xz).xy * 2.0 - vec2<f32>(1.0);
        bump += vec3<f32>(t.x, 0.0, -t.y) * w.y;
        kept += w.y;
    }}
    if w.z >= {least:?} {{
        albedo += textureSampleGrad(slope_albedo, material_sampler, q.xy, dx.xy, dy.xy).rgb * w.z;
        orm += textureSampleGrad(slope_orm, material_sampler, q.xy, dx.xy, dy.xy).rgb * w.z;
        let t = textureSampleGrad(slope_normal, material_sampler, q.xy, dx.xy, dy.xy).xy * 2.0 - vec2<f32>(1.0);
        bump += vec3<f32>(t.x, -t.y, 0.0) * w.z;
        kept += w.z;
    }}
    let share = 1.0 / max(kept, 0.00001);
    bump *= share;
    var out: SlopeSurface;
    out.albedo = albedo * share;
    out.orm = orm * share;
    out.normal = normalize(n + bump - n * dot(n, bump));
    return out;
"
    );
    mesh::rebodied(
        source,
        "fn slope_surface(p: vec3<f32>, n: vec3<f32>, px: vec3<f32>, py: vec3<f32>) -> SlopeSurface {",
        &body,
    )
}

/// **The steep rock's function from two projections** (ADR 0225; the
/// relief ground's `MERCS_SLOPE_LEAN_GROUND=biplanar`): `source` with
/// `slope_surface` reading the axis the normal leans on most and the next,
/// six samples at every pixel alike and no branch around them (on Mali a
/// pixel's branch cost more than the samples it skipped). The weights are
/// Quilez's biplanar mapping's: nought at 1/sqrt(3) of the unit normal,
/// where the two smaller axes can meet, so the second projection changes
/// axis unseen; shaped by a square root, as his exponent k/8 at the whole
/// function's 4. The planes and the normal map's turn per axis are the
/// whole function's. `None` where the text has no such function.
#[must_use]
pub fn slope_surface_biplanar(source: &str) -> Option<String> {
    const BODY: &str = "    let q = (p + frame.slope_origin.xyz) * frame.slope_origin.w;
    let dx = px * frame.slope_origin.w;
    let dy = py * frame.slope_origin.w;
    // **Two projections, read alike everywhere** (`MERCS_SLOPE_LEAN_GROUND=biplanar`).
    let a = abs(n) / max(length(n), 0.00001);
    let major = select(select(2u, 1u, a.y > a.z), 0u, a.x > a.y && a.x > a.z);
    let m1 = (major + 1u) % 3u;
    let m2 = (major + 2u) % 3u;
    let median = select(m1, m2, slope_axis(a, m1) < slope_axis(a, m2));
    let ua = slope_plane(q, major);
    let ub = slope_plane(q, median);
    let xa = slope_plane(dx, major);
    let ya = slope_plane(dy, major);
    let xb = slope_plane(dx, median);
    let yb = slope_plane(dy, median);
    let ca = textureSampleGrad(slope_albedo, material_sampler, ua, xa, ya).rgb;
    let cb = textureSampleGrad(slope_albedo, material_sampler, ub, xb, yb).rgb;
    let oa = textureSampleGrad(slope_orm, material_sampler, ua, xa, ya).rgb;
    let ob = textureSampleGrad(slope_orm, material_sampler, ub, xb, yb).rgb;
    let ta = textureSampleGrad(slope_normal, material_sampler, ua, xa, ya).xy * 2.0 - vec2<f32>(1.0);
    let tb = textureSampleGrad(slope_normal, material_sampler, ub, xb, yb).xy * 2.0 - vec2<f32>(1.0);
    let reach = vec2<f32>(slope_axis(a, major), slope_axis(a, median));
    let w = sqrt(clamp((reach - vec2<f32>(0.57735)) / (1.0 - 0.57735), vec2<f32>(0.0), vec2<f32>(1.0)));
    let wa = max(w.x, 0.00001);
    let share = 1.0 / (wa + w.y);
    let bump = (slope_turned(ta, major) * wa + slope_turned(tb, median) * w.y) * share;
    var out: SlopeSurface;
    out.albedo = (ca * wa + cb * w.y) * share;
    out.orm = (oa * wa + ob * w.y) * share;
    out.normal = normalize(n + bump - n * dot(n, bump));
    return out;
";
    let out = mesh::rebodied(
        source,
        "fn slope_surface(p: vec3<f32>, n: vec3<f32>, px: vec3<f32>, py: vec3<f32>) -> SlopeSurface {",
        BODY,
    )?;
    Some(with_axis_helpers(out))
}

/// `source` with [`AXIS_HELPERS`] after it, once.
fn with_axis_helpers(source: String) -> String {
    if source.contains("fn slope_plane(") {
        source
    } else {
        source + AXIS_HELPERS
    }
}

/// The steep rock's functions by an axis, for the forms that read one or two
/// projections ([`slope_surface_biplanar`], [`slope_surface_form`]).
const AXIS_HELPERS: &str = "
// The steep rock by an axis: an axis's component (0 x, 1 y, 2 z).
fn slope_axis(v: vec3<f32>, axis: u32) -> f32 {
    return select(select(v.z, v.y, axis == 1u), v.x, axis == 0u);
}

// The plane an axis projects on, as `slope_surface` whole reads it: x on zy,
// y on xz, z on xy.
fn slope_plane(v: vec3<f32>, axis: u32) -> vec2<f32> {
    return select(select(v.xy, v.xz, axis == 1u), v.zy, axis == 0u);
}

// A normal map's offset turned into the world for an axis, as
// `slope_surface` whole turns it.
fn slope_turned(t: vec2<f32>, axis: u32) -> vec3<f32> {
    return select(
        select(vec3<f32>(t.x, -t.y, 0.0), vec3<f32>(t.x, 0.0, -t.y), axis == 1u),
        vec3<f32>(0.0, -t.y, t.x),
        axis == 0u,
    );
}
";

/// **`MERCS_ROCK_FORM=<form>[/world|/ground]`** (ADR 0225, 2026-12-04): the
/// steep rock's function in a cheaper form, on both shaders or the one
/// named. **`one`, the default everywhere (the owner's word, 2026-12-04)**,
/// reads the axis the normal leans on most (three samples for up to nine).
/// On his phone with the patches read once ([`PATCH_FORM_LEVER`]) sig2's
/// GPU time fell from 16.2 ms to 12.4 and bet1's by 1.0 and 1.5 ms; the GTX
/// 960's frame by 0.76 to 1.23 ms in its four cases; the desktop's ground
/// and world rows fell. His look checks: sig2's cliffs and out1's ranges,
/// no seam seen. **`whole`** (or `off`, `0`) gives the rock as it was (lean
/// or whole as `MERCS_SLOPE_LEAN` says). The probes of the same day stay:
/// `one2` without the normal map (two), `one1` its colour alone (one, the
/// surface a constant); `-iso` after any, or `three-iso`, reads at a level
/// worked from the gradients, so the sampler's anisotropy is not used. Any
/// other word is the default.
pub const ROCK_FORM_LEVER: &str = "MERCS_ROCK_FORM";

/// The default [`RockForm`]: one projection, its three samples.
pub const ROCK_FORM_DEFAULT: RockForm = RockForm {
    axes: 1,
    reads: 3,
    level: false,
};

#[cfg(test)]
thread_local! {
    /// A test's own words for [`ROCK_FORM_LEVER`] and [`PATCH_FORM_LEVER`],
    /// this thread's (`Some(None)` as unset).
    pub(super) static FORMS_FORCED: std::cell::Cell<Option<(Option<&'static str>, Option<&'static str>)>> =
        const { std::cell::Cell::new(None) };
}

/// The [`ROCK_FORM_LEVER`] and [`PATCH_FORM_LEVER`] words in force.
fn form_words() -> (Option<String>, Option<String>) {
    #[cfg(test)]
    if let Some((rock, patch)) = FORMS_FORCED.with(std::cell::Cell::get) {
        return (rock.map(str::to_owned), patch.map(str::to_owned));
    }
    (
        std::env::var(ROCK_FORM_LEVER).ok(),
        std::env::var(PATCH_FORM_LEVER).ok(),
    )
}

/// A [`ROCK_FORM_LEVER`] form: the axes read (1 or 3), the samples an axis
/// (1 to 3), and whether at a level (no anisotropy).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RockForm {
    pub axes: u32,
    pub reads: u32,
    pub level: bool,
}

/// What a [`ROCK_FORM_LEVER`] word asks of a shader (`ground` true for the
/// relief ground's); `None` for the rock as it was. A form named for the
/// other shader alone leaves this one as it was.
#[must_use]
pub fn rock_form_from(word: Option<&str>, ground: bool) -> Option<RockForm> {
    let Some(word) = word else {
        return Some(ROCK_FORM_DEFAULT);
    };
    let word = word.trim().to_ascii_lowercase();
    if matches!(word.as_str(), "whole" | "off" | "0") {
        return None;
    }
    let (form, which) = word.split_once('/').unwrap_or((word.as_str(), "both"));
    match (which, ground) {
        ("both", _) | ("ground", true) | ("world", false) => {}
        ("ground" | "world", _) => return None,
        _ => return Some(ROCK_FORM_DEFAULT),
    }
    let (form, level) = form
        .strip_suffix("-iso")
        .map_or((form, false), |form| (form, true));
    let (axes, reads) = match form {
        "one" => (1, 3),
        "one2" => (1, 2),
        "one1" => (1, 1),
        "three" if level => (3, 3),
        _ => return Some(ROCK_FORM_DEFAULT),
    };
    Some(RockForm { axes, reads, level })
}

/// **The steep rock's function in a [`RockForm`]**: `source` with
/// `slope_surface` rebodied. `None` where the text has no such function.
#[must_use]
pub fn slope_surface_form(source: &str, form: RockForm) -> Option<String> {
    let sample = |texture: &str, uv: &str, gx: &str, gy: &str, lod: &str| {
        if form.level {
            format!("textureSampleLevel({texture}, material_sampler, {uv}, {lod})")
        } else {
            format!("textureSampleGrad({texture}, material_sampler, {uv}, {gx}, {gy})")
        }
    };
    let mut body = String::from(
        "    let q = (p + frame.slope_origin.xyz) * frame.slope_origin.w;
    let dx = px * frame.slope_origin.w;
    let dy = py * frame.slope_origin.w;
    // **A probe's form** (`MERCS_ROCK_FORM`).
    let side = f32(max(textureDimensions(slope_albedo).x, textureDimensions(slope_albedo).y));
",
    );
    if form.axes == 1 {
        body.push_str(
            "    let a = abs(n);
    let major = select(select(2u, 1u, a.y > a.z), 0u, a.x > a.y && a.x > a.z);
    let uv = slope_plane(q, major);
    let gx = slope_plane(dx, major);
    let gy = slope_plane(dy, major);
    let lod = log2(max(max(length(gx), length(gy)) * side, 1.0));
",
        );
        let s = |t: &str| sample(t, "uv", "gx", "gy", "lod");
        body.push_str(&format!("    let c = {}.rgb;\n", s("slope_albedo")));
        body.push_str(&if form.reads >= 2 {
            format!("    let o = {}.rgb;\n", s("slope_orm"))
        } else {
            "    let o = vec3<f32>(1.0, 0.8, 0.0);\n".to_owned()
        });
        body.push_str(&if form.reads >= 3 {
            format!(
                "    let bump = slope_turned({}.xy * 2.0 - vec2<f32>(1.0), major);\n",
                s("slope_normal")
            )
        } else {
            "    let bump = vec3<f32>(0.0);\n".to_owned()
        });
        body.push_str(
            "    var out: SlopeSurface;
    out.albedo = c;
    out.orm = o;
    out.normal = normalize(n + bump - n * dot(n, bump));
    return out;
",
        );
    } else {
        body.push_str(
            "    let raw = pow(abs(n), vec3<f32>(4.0));
    let w = raw / max(dot(raw, vec3<f32>(1.0)), 0.00001);
    var albedo = vec3<f32>(0.0);
    var orm = vec3<f32>(0.0);
    var bump = vec3<f32>(0.0);
",
        );
        for (axis, plane, turn) in [
            (0, "zy", "vec3<f32>(0.0, -t.y, t.x)"),
            (1, "xz", "vec3<f32>(t.x, 0.0, -t.y)"),
            (2, "xy", "vec3<f32>(t.x, -t.y, 0.0)"),
        ] {
            let weight = ["w.x", "w.y", "w.z"][axis];
            let (uv, gx, gy) = (
                format!("q.{plane}"),
                format!("dx.{plane}"),
                format!("dy.{plane}"),
            );
            let lod = format!("log2(max(max(length({gx}), length({gy})) * side, 1.0))");
            let s = |t: &str| sample(t, &uv, &gx, &gy, &lod);
            body.push_str(&format!(
                "    {{\n        albedo += {}.rgb * {weight};\n        orm += {}.rgb * {weight};\n        let t = {}.xy * 2.0 - vec2<f32>(1.0);\n        bump += {turn} * {weight};\n    }}\n",
                s("slope_albedo"),
                s("slope_orm"),
                s("slope_normal"),
            ));
        }
        body.push_str(
            "    var out: SlopeSurface;
    out.albedo = albedo;
    out.orm = orm;
    out.normal = normalize(n + bump - n * dot(n, bump));
    return out;
",
        );
    }
    let out = mesh::rebodied(
        source,
        "fn slope_surface(p: vec3<f32>, n: vec3<f32>, px: vec3<f32>, py: vec3<f32>) -> SlopeSurface {",
        &body,
    )?;
    Some(with_axis_helpers(out))
}

/// `source` as [`ROCK_FORM_LEVER`] asks of it (`ground` for the relief
/// ground's); unchanged where it is unset or the text has no rock. Says once
/// a shader what it did.
#[must_use]
pub fn rock_formed(source: String, ground: bool) -> String {
    let Some(form) = rock_form_from(form_words().0.as_deref(), ground) else {
        return source;
    };
    let Some(out) = slope_surface_form(&source, form) else {
        return source;
    };
    static SAID: [std::sync::atomic::AtomicBool; 2] = [
        std::sync::atomic::AtomicBool::new(false),
        std::sync::atomic::AtomicBool::new(false),
    ];
    if !SAID[usize::from(ground)].swap(true, std::sync::atomic::Ordering::Relaxed) {
        println!(
            "rock form: the {} shader's steep rock read {form:?} ({ROCK_FORM_LEVER})",
            if ground { "relief ground's" } else { "world's" },
        );
    }
    out
}

/// **`MERCS_PATCH_FORM=plain|cells|tint`** (ADR 0225, 2026-12-04: the
/// terrain variety's patches, the family's variant, layer B, read across
/// every patch): **`plain`, the default wherever the rock is read in one
/// projection ([`ROCK_FORM_LEVER`]; the owner's word, 2026-12-04)**, reads
/// layer B once at one orientation (two samples where the cells' sum takes
/// up to eight); the patches keep their places, tone and material, the
/// grain inside them laid one way. On the GTX 960 `plain` alone was slower
/// (bet1's flight 0.96 ms) and with the one-projection rock faster, so the
/// default pairs them. **`cells`** (or `off`, `0`) gives the cells' sum as it
/// was. `tint`, a probe that lost on the desktop, reads layer B not at all,
/// layer B the paired layer A paler and drier. On the relief ground and the
/// remade sheets alike. Any other word is the default.
pub const PATCH_FORM_LEVER: &str = "MERCS_PATCH_FORM";

/// What a [`PATCH_FORM_LEVER`] word asks of a shader whose rock is read in
/// one projection or not (`rock_one`): `Some(true)` the tint, `Some(false)`
/// layer B once, `None` the cells' sum as it was.
#[must_use]
pub fn patch_form_from(word: Option<&str>, rock_one: bool) -> Option<bool> {
    match word.map(|w| w.trim().to_ascii_lowercase()).as_deref() {
        Some("tint") => Some(true),
        Some("plain") => Some(false),
        Some("cells" | "off" | "0") => None,
        _ => rock_one.then_some(false),
    }
}

/// [`PATCH_FORM_LEVER`]'s text: `tint` true for the tint, false for `plain`.
/// `None` where the text has not the variety's summed layer B once.
#[must_use]
pub fn patch_form_text(source: &str, tint: bool) -> Option<String> {
    const B_CALL: &str =
        "            let b = variety_sum(lattice, metres, size, per_metre, gx, gy, true, edge);\n";
    const NEED_A: &str = "            need_a = wb < 1.0 - 0.2 * edge + 0.001;\n";
    if source.matches(B_CALL).count() != 1 {
        return None;
    }
    if tint {
        if source.matches(NEED_A).count() != 1 {
            return None;
        }
        let b = "            // `MERCS_PATCH_FORM=tint`: layer B from layer A.
            var b: VarietySum;
            let grey = vec3<f32>(dot(a_albedo, vec3<f32>(0.3, 0.59, 0.11)));
            b.albedo = min(mix(a_albedo, grey, 0.35) * 1.12, vec3<f32>(1.0));
            b.normal = a_normal;
            b.orm = a_orm;
            b.samples = 0.0;
";
        Some(
            source
                .replacen(NEED_A, "            need_a = true;\n", 1)
                .replacen(B_CALL, b, 1),
        )
    } else {
        let b = "            // `MERCS_PATCH_FORM=plain`: layer B once, at one orientation.
            let b_tap = variety_tap_b(variety_cell(vec2<i32>(0), 28u), metres * per_metre, gx, gy);
            var b: VarietySum;
            b.albedo = b_tap.albedo;
            b.normal = b_tap.normal;
            b.orm = b_tap.orm;
            b.samples = 2.0;
";
        Some(source.replacen(B_CALL, b, 1))
    }
}

/// `source` as [`PATCH_FORM_LEVER`] asks; unchanged where it is unset or the
/// text has no variety. Says once a shader what it did.
#[must_use]
pub fn patch_formed(source: String, ground: bool) -> String {
    let (rock, patch) = form_words();
    let rock_one = rock_form_from(rock.as_deref(), ground).is_some_and(|f| f.axes == 1);
    let Some(tint) = patch_form_from(patch.as_deref(), rock_one) else {
        return source;
    };
    let Some(out) = patch_form_text(&source, tint) else {
        return source;
    };
    static SAID: [std::sync::atomic::AtomicBool; 2] = [
        std::sync::atomic::AtomicBool::new(false),
        std::sync::atomic::AtomicBool::new(false),
    ];
    if !SAID[usize::from(ground)].swap(true, std::sync::atomic::Ordering::Relaxed) {
        println!(
            "patch form: the {} shader's patches {} ({PATCH_FORM_LEVER})",
            if ground { "relief ground's" } else { "world's" },
            if tint {
                "tinted from layer A"
            } else {
                "read once, one orientation"
            },
        );
    }
    out
}

/// **The Enhanced variant's text under [`SLOPE_LEAN_LEVER`]**: `source`
/// with the steep rock's function read lean ([`slope_surface_lean`]) and
/// the base layer's samples left out where the rock covers it whole. `None`
/// where the text has not the lines this stands in for (a plain variant's).
#[must_use]
pub fn slope_lean_patched(source: &str, least: f32) -> Option<String> {
    let mut out = slope_surface_lean(source, least)?;
    for (from, to) in [
        (
            "    var albedo: vec4<f32>;\n",
            "    var albedo: vec4<f32>;\n    // The rock covers the base layer whole (`MERCS_SLOPE_LEAN`): its\n    // samples are multiplied by nought, and are not read.\n    let lean_covered = !KEYED && covered >= 1.0 && material.glow.z <= 0.5;\n",
        ),
        (
            "        albedo = textureSampleGrad(material_albedo, material_sampler, base_uv, base_x, base_y);\n        if (PROBE & 32768u) == 0u {\n",
            "        albedo = vec4<f32>(0.0, 0.0, 0.0, 1.0);\n        if !lean_covered {\n            albedo = textureSampleGrad(material_albedo, material_sampler, base_uv, base_x, base_y);\n        }\n        if (PROBE & 32768u) == 0u && !lean_covered {\n",
        ),
        (
            "    if (PROBE & 64u) == 0u {\n        glow = textureSampleGrad(material_emission,",
            "    if (PROBE & 64u) == 0u && !lean_covered {\n        glow = textureSampleGrad(material_emission,",
        ),
    ] {
        if out.matches(from).count() != 1 {
            return None;
        }
        out = out.replacen(from, to, 1);
    }
    Some(out)
}

/// **`MERCS_ROCK_PROBE=<word>`** (a measurement instrument, 2026-12-04, the
/// owner's question of what the steep rock costs the phone): the steep
/// rock's block left out of the world's and the relief ground's fragment
/// stages, so a run's difference is its cost, the terrain variety kept
/// (`MERCS_SLOPE_MATERIALS=off` took both). `cut` makes the block dead text
/// (the driver drops it and its registers), `zero` keeps it but never takes
/// it (its weight times a uniform's step that is always nought), so `cut`
/// against `zero` is what the code's presence costs. Either also keeps the
/// lean world's base layer read where the rock would cover it. `-ground` or
/// `-world` after the word acts on that shader alone. The riverbed's stone
/// is kept. Unset, or any other word, changes nothing.
pub const ROCK_PROBE_LEVER: &str = "MERCS_ROCK_PROBE";

/// What a [`ROCK_PROBE_LEVER`] word asks of a shader (`ground` true for the
/// relief ground's, false for the world's): `Some(true)` the rock's block
/// cut, `Some(false)` kept and never taken, `None` as it is.
#[must_use]
pub fn rock_probe_from(word: Option<&str>, ground: bool) -> Option<bool> {
    let word = word?.trim().to_ascii_lowercase();
    let (how, which) = word.split_once('-').unwrap_or((word.as_str(), "both"));
    let cut = match how {
        "cut" => true,
        "zero" => false,
        _ => return None,
    };
    match (which, ground) {
        ("both", _) | ("ground", true) | ("world", false) => Some(cut),
        _ => None,
    }
}

/// `source` (the world's or the relief ground's fragment text) as
/// [`ROCK_PROBE_LEVER`] asks; unchanged where it is unset or its anchor is
/// not in the text. Says once a shader what it did.
#[must_use]
pub fn rock_probed(source: String, ground: bool) -> String {
    let Some(cut) = rock_probe_from(std::env::var(ROCK_PROBE_LEVER).ok().as_deref(), ground) else {
        return source;
    };
    let Some(out) = rock_probe_text(&source, cut) else {
        return source;
    };
    static SAID: [std::sync::atomic::AtomicBool; 2] = [
        std::sync::atomic::AtomicBool::new(false),
        std::sync::atomic::AtomicBool::new(false),
    ];
    if !SAID[usize::from(ground)].swap(true, std::sync::atomic::Ordering::Relaxed) {
        println!(
            "rock probe: the {} shader's steep rock {} ({ROCK_PROBE_LEVER})",
            if ground { "relief ground's" } else { "world's" },
            if cut {
                "cut from the text"
            } else {
                "kept in the text, never taken"
            }
        );
    }
    out
}

/// [`rock_probed`]'s text: the rock's block cut (`cut`) or kept and never
/// taken, the lean world's base layer read where the rock would cover it.
/// `None` where the text has not the block once.
#[must_use]
pub fn rock_probe_text(source: &str, cut: bool) -> Option<String> {
    const BLOCK: &str = "    if weight > 0.0 {\n        samples += 9.0;\n        let surface = slope_surface(p, n, px, py);\n";
    const COVERED: &str = "    let lean_covered = !KEYED && covered >= 1.0";
    if source.matches(BLOCK).count() != 1 {
        return None;
    }
    let test = if cut {
        "false && weight > 0.0"
    } else {
        "weight * step(1.0e30, frame.slope_origin.w) > 0.0"
    };
    Some(
        source
            .replacen(BLOCK, &BLOCK.replacen("weight > 0.0", test, 1), 1)
            .replacen(
                COVERED,
                "    let lean_covered = false && !KEYED && covered >= 1.0",
                1,
            ),
    )
}

/// The shader for one filter: the modulation's shift from
/// [`DeviceVertex::FULL`], the depth step from [`DEVICE_DEPTH_STEP`], and
/// the fetch the device's own shader uses; its point lights the original's
/// box or the owner's falloff, as [`light_falloff`] says. Under
/// [`SLOPE_LEAN_LEVER`] the Enhanced variant's steep rock is read lean.
#[must_use]
pub fn shader_source(filter: &str) -> String {
    let source = shader_source_whole(filter);
    if filter != "enhanced" {
        return source;
    }
    let source = slope_lean()
        .and_then(|least| slope_lean_patched(&source, least))
        .unwrap_or(source);
    patch_formed(rock_formed(rock_probed(source, false), false), false)
}

/// [`shader_source`] before [`SLOPE_LEAN_LEVER`] is asked.
fn shader_source_whole(filter: &str) -> String {
    select_law(&select_variant(SHADER_TEMPLATE, filter), light_falloff())
        .replace(
            "{{MODULATION_SHIFT}}",
            &format!("{}u", DeviceVertex::FULL.trailing_zeros()),
        )
        .replace("{{DEVICE_DEPTH_STEP}}", &format!("{DEVICE_DEPTH_STEP:e}"))
        .replace("{{SLOPE_MATERIALS}}", include_str!("slope_materials.wgsl"))
        // M9: M8's variety, drawn on a remade sheet's draw alone.
        .replace("{{TERRAIN_VARIETY}}", &super::variety_path::shader_block())
        // ADR 0125: the craters on the faces that face up.
        .replace("{{CRATERS}}", &super::craters::shader_block())
        // ADR 0125: the holes blown in buildings' faces.
        .replace("{{HOLES}}", &super::holes::shader_block())
        // The ground's noise baked (item 17, `ground_noise.rs`).
        .replace("{{GROUND_NOISE}}", &super::ground_noise::shader_constants())
        .replace(
            "{{SEAM_WIDTH}}",
            &format!("{:.1}", slope_seams::width_in_force_units()),
        )
        + &shadow_map::receiving_at(filter == "enhanced", "frame.shadow")
        + super::lamp_light::SHADER
}

/// **The lever over the flight's light law** (ADR 0052): `on`, `falloff`
/// or `enhanced` the falloff, `off`, `box`, `original` or `classic` the box.
pub const FALLOFF_LEVER: &str = "MERCS_LIGHT_FALLOFF";

/// What a `MERCS_LIGHT_FALLOFF` word says, `None` for an empty or unknown
/// one.
#[must_use]
pub fn lever_law(word: &str) -> Option<LightLaw> {
    match word.trim().to_ascii_lowercase().as_str() {
        "on" | "1" | "falloff" | "enhanced" => Some(LightLaw::Falloff),
        "off" | "0" | "box" | "original" | "classic" => Some(LightLaw::Box),
        _ => None,
    }
}

crate::flight_switch::flight_switch! {
    /// The flight's presentation's law, set when its mission is built
    /// ([`set_career_law`]); the box until one is, so a device test that
    /// builds its own lights draws the law it built them for. A flight's
    /// switch (`flight_switch`): each test thread's own under test.
    static CAREER_FALLOFF: bool = false;
}

/// Set what the flight's resolved presentation says.
pub fn set_career_law(law: LightLaw) {
    CAREER_FALLOFF.set(law == LightLaw::Falloff);
}

crate::flight_switch::flight_switch! {
    /// **The flight's law already holds the lever** (a flight restarted as
    /// the other preset, `preset_restart::set_levers_resolved`): the lever
    /// is not laid over it again. A flight's switch (`flight_switch`).
    static LEVER_RESOLVED: bool = false;
}

/// Set by `preset_restart` for a restarted flight.
pub fn set_lever_resolved(resolved: bool) {
    LEVER_RESOLVED.set(resolved);
}

/// **Whether point lights fall off with distance** (ADR 0052; the owner's
/// Q8 of the wave 4 review, chosen after flying both on 2026-10-12):
/// `MERCS_LIGHT_FALLOFF` where it is set, and otherwise the flight's
/// presentation, the box under Classic and the falloff under Enhanced. The
/// lights' packing (`raster::PointLight::falloff`) and the world's shader,
/// built with each mission's world, both read it, so they agree. A
/// restarted flight's ruleset already holds the lever (`preset_restart`).
#[must_use]
pub fn light_falloff() -> bool {
    static LEVER: std::sync::OnceLock<Option<LightLaw>> = std::sync::OnceLock::new();
    LEVER
        .get_or_init(|| {
            std::env::var(FALLOFF_LEVER)
                .ok()
                .and_then(|v| lever_law(&v))
        })
        .as_ref()
        .filter(|_| !LEVER_RESOLVED.get())
        .copied()
        .map_or_else(|| CAREER_FALLOFF.get(), |law| law == LightLaw::Falloff)
}

/// **The point lights' law chosen in the shader's text**: lines between
/// `//[[box]]` and the next marker kept for the original's box, between
/// `//[[falloff]]` and the next for the falloff, and from `//[[end]]` on for
/// both. Built so, the box's shader is the text it was before the falloff
/// existed: with the two laws as branches in one shader, the world's row
/// cost 1.4 ms more with no light lit (2026-10-12).
fn select_law(source: &str, falloff: bool) -> String {
    let mut out = String::with_capacity(source.len());
    let mut keeping = true;
    for line in source.lines() {
        match line.trim() {
            "//[[box]]" => keeping = !falloff,
            "//[[falloff]]" => keeping = falloff,
            "//[[end]]" => keeping = true,
            _ => {
                if keeping {
                    out.push_str(line);
                    out.push('\n');
                }
            }
        }
    }
    out
}

/// What a frame block is computed against besides the pass's terms: the
/// viewport in force, the floor's corners, and the light the flat term was
/// computed with.
struct Held {
    viewport: mercs_render::device::Viewport,
    floor_corners: Option<[[f32; 3]; 3]>,
    light: (Vec3, f32, f32),
}

/// The terms of one pass as the shader's `Frame` reads them; `fans` is the
/// call's first fan job and how many it has.
fn frame_floats(
    frame: &ResidentWorldFrame<'_>,
    held: &Held,
    fans: [u32; 2],
    lamps: &[mercs_render::device::LampLight],
    shadow: &[f32; TERMS_FLOATS],
    craters: [f32; 4],
    holes: [f32; 4],
) -> Vec<f32> {
    let lighting = &frame.lighting;
    let direction = lighting.sun_direction();
    let flat_valid = (lighting.direction, lighting.ambient, lighting.directional) == held.light;
    let lights: Vec<_> = lighting.dynamic.iter().take(MAX_LIGHTS).collect();
    let mut floats: Vec<f32> = Vec::with_capacity((FRAME_SIZE / 4) as usize);
    floats.extend(super::remade::clip_matrix(
        frame.view_projection,
        held.viewport.depth_range,
    ));
    // **The ray matrix**: the projection about the eye undone, column by
    // column as WGSL reads a matrix, so a pixel's ray comes out of it.
    let ray = inverse(frame.view_projection.0).unwrap_or_default();
    floats.extend((0..16).map(|i| ray[(i % 4) * 4 + i / 4] as f32));
    floats.extend(mercs_render::scene_light::SceneLight::uniform(
        lighting.scene,
        frame.eye,
    ));
    floats.extend([direction.x, direction.y, direction.z, lighting.ambient]);
    floats.extend([
        lighting.directional,
        damage_mode(lighting.damage),
        if flat_valid { 1.0 } else { 0.0 },
        if crate::light_pick::skipped("world") {
            0.0
        } else {
            lights.len() as f32
        },
    ]);
    match frame.fog {
        // `z` is 1 plus the fog's ramp (N11, `fog_visibility` in the shader).
        Some(fog) => floats.extend([fog.distance, fog.scale, 1.0 + fog.curve.index()]),
        None => floats.extend([0.0, 0.0, 0.0]),
    }
    floats.push(if frame.far.is_finite() {
        frame.far
    } else {
        f32::MAX
    });
    let colour = frame.fog.map_or([0; 3], |fog| fog.colour);
    floats.extend(colour.map(|c| f32::from(c) / 255.0));
    floats.push(if frame.backface { 1.0 } else { 0.0 });
    // The near plane as the stage measures it: `z + w` of the projection
    // about the eye, which `Mat4` holds row by row.
    let m = frame.view_projection.0;
    floats.extend(std::array::from_fn::<f32, 4, _>(|c| m[8 + c] + m[12 + c]));
    // `animate_sky`'s terms: the scroll, and the turn by the heading
    // negated, its sine and cosine taken as the stage takes them.
    let theta = -frame.sky.heading_degrees.to_radians();
    let (sine, cosine) = theta.sin_cos();
    floats.extend([frame.sky.scroll[0], frame.sky.scroll[1], cosine, sine]);
    // The viewport, in the target's pixels, that a fragment's position is
    // measured in.
    let rect = held.viewport.rect;
    floats.extend([
        rect.x as f32,
        rect.y as f32,
        rect.width.max(1) as f32,
        rect.height.max(1) as f32,
    ]);
    // The floor's texels this frame, and how they change across it: the
    // floor's map from its first three corners, as a face's is built.
    let texels = frame.floor_texels.unwrap_or_default();
    floats.extend(texels.as_flattened());
    let [_, map_u, map_v] = held.floor_corners.map_or([[0.0; 3]; 3], |corners| {
        let corner = |i: usize| corners[i].map(f64::from);
        let texel = |i: usize| texels[i].map(f64::from);
        triangle_map(
            [corner(1), corner(2), corner(0)],
            [texel(1), texel(2), texel(0)],
        )
    });
    floats.extend(map_u);
    floats.push(0.0);
    floats.extend(map_v);
    floats.push(0.0);
    floats.extend([fans[0] as f32, fans[1] as f32, 0.0, 0.0]);
    for light in &lights {
        // About the eye, the difference in `f64`.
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
        // Its reach's reciprocal square, which only the glow's tight sum
        // reads (lane glow-cheap).
        floats.push(1.0 / (light.radius * light.radius).max(f32::MIN_POSITIVE));
    }
    // The street lamps (the city uplift), after the handful's places.
    floats.resize(
        (FRAME_SIZE / 4) as usize
            - 16
            - TERMS_FLOATS
            - super::lamp_light::TERMS_FLOATS
            - mercs_render::fog_layer::TERMS_FLOATS,
        0.0,
    );
    floats.extend(super::lamp_light::floats(lamps, frame.eye));
    floats.extend(super::world_materials::slope_origin(frame.eye));
    floats.extend(super::world_materials::blend_origin(frame.eye));
    floats.extend(craters);
    floats.extend(holes);
    floats.extend(shadow);
    // The mist's layer of fog (ADR 0207), the block's last row.
    floats.extend(mercs_render::raster::FogLayer::terms(
        frame.fog.and_then(|fog| fog.layer),
    ));
    floats
}

/// **A world call's craters' terms** (ADR 0125): the grid's origin less
/// the call's eye, the eye's height, and 1 when the pass's words hold any;
/// the words packed about the first call's eye, which every call of the
/// pass then reads (as `terrain.rs`'s ground calls do). None when the
/// mission has none or none is in the grid.
fn crater_terms(
    pending: &mut Pending,
    list: &[mercs_render::device::TerrainCrater],
    eye: Vec3,
) -> [f32; 4] {
    if list.is_empty() {
        return [0.0; 4];
    }
    let origin = *pending.crater_origin.get_or_insert_with(|| {
        let origin = super::craters::origin_about([f64::from(eye.x), f64::from(eye.z)]);
        pending.craters = super::craters::pack(list, origin);
        origin
    });
    if pending.craters.is_empty() {
        return [0.0; 4];
    }
    [
        (origin[0] - f64::from(eye.x)) as f32,
        (origin[1] - f64::from(eye.z)) as f32,
        eye.y,
        1.0,
    ]
}

/// **A world call's building holes' terms** (ADR 0125), as
/// [`crater_terms`]: the grid's origin less the call's eye, the eye's
/// height, and 1 when the pass's words hold any; packed about the first
/// call's eye.
fn hole_terms(
    pending: &mut Pending,
    list: &[mercs_render::device::WallHole],
    eye: Vec3,
) -> [f32; 4] {
    if list.is_empty() {
        return [0.0; 4];
    }
    let origin = *pending.hole_origin.get_or_insert_with(|| {
        let origin = super::craters::origin_about([f64::from(eye.x), f64::from(eye.z)]);
        pending.holes = super::holes::pack(list, origin);
        origin
    });
    if pending.holes.is_empty() {
        return [0.0; 4];
    }
    [
        (origin[0] - f64::from(eye.x)) as f32,
        (origin[1] - f64::from(eye.z)) as f32,
        eye.y,
        1.0,
    ]
}

/// What a world whose sheets take the ground's layer holds for it (ADR
/// 0211): the foliage's window's copy and the floor's plane (world `y`).
struct WorldCover {
    view: wgpu::TextureView,
    sampler: wgpu::Sampler,
    floor_y: f32,
    /// The mountains' look (`mountain_look.rs`, under its lever alone): the
    /// floor's albedo and its variant's for the sheets' foot (a texel of
    /// its mean colour for both until the floor's material arrives), the
    /// floor's normal, ORM and variant surface (flat, unoccluded texels
    /// until then), and the floor's image.
    foot: Option<super::mountain_look::FootViews>,
    /// Whether the foot's ground is lit by the floor's maps: the last three
    /// of `foot` are in the group's layout and the shader names them.
    foot_lit: bool,
    floor_image: Option<usize>,
    /// **The road's snow baked** (ADR 0252's third amendment,
    /// `sheet_surface::bake`): its layers and sampler, in the group's
    /// layout and named by the shader where the world's roads were baked.
    road_bake: Option<(wgpu::TextureView, wgpu::Sampler)>,
}

/// What the device holds.
pub(super) struct World {
    /// By [`pipeline_slot`]: opaque, keyed, the floor's offset, and both.
    pipelines: [wgpu::RenderPipeline; 4],
    /// **The same four for each kind of face** ([`SPLIT_LEVER`]): the
    /// remade materials', the other images', the flat faces', each by
    /// [`pipeline_slot`] after the kind's [`face_kind`] less one times four.
    split: Option<Vec<wgpu::RenderPipeline>>,
    /// **The builds without the point lights' fragment loops**
    /// ([`UNLIT_LEVER`]), by [`unlit_slot`]; none under the plain variants
    /// or with the lever off.
    unlit: Option<Vec<wgpu::RenderPipeline>>,
    /// The floor's face, which keeps the stage's own light on an ordinary
    /// draw whatever the gate says (the shader's `floor_kept`).
    floor: Option<u32>,
    /// Whether the shader was built under the falloff ([`light_falloff`]):
    /// a light then adds nothing past its reach, so [`UNLIT_LEVER`]'s gate
    /// may be asked of a piece's own faces.
    falloff: bool,
    /// **The horizons' pipeline** ([`HORIZON_WORD`], the shader's `HORIZON`):
    /// the fog's colour past the fog's end, nothing nearer.
    horizon: Option<wgpu::RenderPipeline>,
    layout: wgpu::BindGroupLayout,
    vertices: wgpu::Buffer,
    /// Each vertex's steepness for the steep band (T6, [`slope_seams`]).
    steepness: wgpu::Buffer,
    indices: wgpu::Buffer,
    first_index: Vec<u32>,
    runs: Vec<Run>,
    frames: wgpu::Buffer,
    draws: wgpu::Buffer,
    group: wgpu::BindGroup,
    /// **The original's fan, cut once a face a frame** (F2b): the compute
    /// pipeline and its layout and group, the faces it cuts by rank (each
    /// one's index in the face list, and its face word on the GPU), the
    /// pass's jobs, and the fans they write.
    fan_pipeline: wgpu::ComputePipeline,
    fan_layout: wgpu::BindGroupLayout,
    fan_group: wgpu::BindGroup,
    fan_faces: Vec<u32>,
    fan_words: wgpu::Buffer,
    jobs: wgpu::Buffer,
    fans: wgpu::Buffer,
    /// The terms the flat term was computed with.
    direction: Vec3,
    ambient: f32,
    directional: f32,
    /// The floor's first three corners, which a frame's texels map over.
    floor_corners: Option<[[f32; 3]; 3]>,
    pub faces: usize,
    /// The images' material slots, the pipelines' third group, under the
    /// Enhanced look's variant alone (F4); a material arriving later is
    /// bound into them (T4, `world_materials`).
    pub(super) materials: Option<super::world_materials::Slots>,
    /// The faces' boxes, and whether a remade sheet's draw is lit by the
    /// lights that reach its mesh (N04: the Enhanced variant, unless
    /// `MERCS_LIGHT_GATE=face`).
    bounds: light_gate::Bounds,
    gate_meshes: bool,
    /// The remade sheets' face ranges and their draws' word (M9,
    /// [`Upload::sheets`]); in the ranges' order where [`Self::sheets_in_order`].
    sheets: Vec<(Range<u32>, u32)>,
    /// Lane sheet-batch (`resident_world::BATCH_LEVER`): [`Self::sheets`]
    /// put in order, no two meeting, so a draw's word is found by
    /// [`sheet_word`]'s search rather than by asking every range.
    sheets_in_order: bool,
    /// **The images a covered sheet's road binds** ([`Upload::sheet_roads`],
    /// ADR 0252): empty unless `MERCS_SHEET_COVER=roads` or `roads-bare`.
    sheet_roads: Vec<(u32, u32)>,
    /// **The modern shadows' casters** (N18), under the Enhanced variant
    /// with the map drawn: the faces' depth alone, and the keyed faces' with
    /// their cut-outs; and the map the group binds for the receivers.
    casters: Option<[wgpu::RenderPipeline; 2]>,
    /// **The opaque faces' depth drawn first** ([`PREPASS_LEVER`]), under
    /// the Enhanced variant: `vs_main`, no colour.
    prepass: Option<wgpu::RenderPipeline>,
    shadow: shadow_map::Binding,
    /// **The ground's layer on the sheets** (ADR 0211): the window's copy
    /// the group binds and the floor's plane; `None` with the lever off.
    cover: Option<WorldCover>,
    /// The frame group the casters are drawn with: the map's stand-in in
    /// its place, as the map's own pass may not bind it.
    caster_group: wgpu::BindGroup,
    /// **The craters' words** (ADR 0125, [`super::craters`]) the faces that
    /// face up read under the Enhanced variant, the words last written,
    /// and the mission's craters this frame ([`Hardware::set_world_craters`]).
    craters: wgpu::Buffer,
    craters_held: Vec<u32>,
    crater_list: Vec<mercs_render::device::TerrainCrater>,
    /// **Whether the remade sheets draw the footprints** (ADR 0200's *On
    /// the remade sheets*, its shader patched at the upload), and the soles'
    /// masks' words last written past the craters' words.
    sheet_prints: bool,
    masks_held: Vec<u32>,
    /// **The building holes' words** (ADR 0125, [`super::holes`]) the
    /// Enhanced variant's faces read, the words last written, and the
    /// mission's holes this frame ([`Hardware::set_world_holes`]).
    holes: wgpu::Buffer,
    holes_held: Vec<u32>,
    hole_list: Vec<mercs_render::device::WallHole>,
    /// **The remade sheets and structures as indexed meshes** ([`mesh`],
    /// ADR 0223); `None` with the lever off, and under a plain variant.
    meshes: Option<mesh::Held>,
}

/// What a pass accumulates for the world between its first submission and
/// the boundary: the frames' blocks, the draws' records, the fan jobs, and
/// per call with any, its frame block and how many jobs it has.
#[derive(Default)]
pub(super) struct Pending {
    frames: Vec<u8>,
    draws: Vec<u8>,
    jobs: Vec<u8>,
    dispatches: Vec<(u32, u32)>,
    /// **The craters' words for the pass** (ADR 0125), packed about the
    /// eye of its first call, and the grid's origin.
    craters: Vec<u32>,
    crater_origin: Option<[f64; 2]>,
    /// **The building holes' words for the pass** (ADR 0125), packed about
    /// the eye of its first call, and the grid's origin.
    holes: Vec<u32>,
    hole_origin: Option<[f64; 2]>,
}

/// One recorded call, replayed in the world's render pass.
pub(super) struct Recorded {
    frame: u32,
    pieces: Vec<Piece>,
    /// Whether the call's pass has a far distance and runs the back-face
    /// test: which of the indexed meshes' builds draw it ([`mesh::Build`]).
    far: bool,
    cull: bool,
}

impl Recorded {
    /// The triangles this call casts into the shadow map (N18): every
    /// piece's but the floor's offset ones.
    pub(super) fn caster_triangles(&self) -> u64 {
        self.pieces
            .iter()
            .filter(|piece| {
                piece.pipeline & pipeline_slot(false, true) == 0 && piece.pipeline != HORIZON_SLOT
            })
            .map(|piece| u64::from(piece.indices.end - piece.indices.start) / 3)
            .sum()
    }
}

/// The fan slots of the non-affine faces of `faces` (by index in the face
/// list) among `fan_faces`: the ranks they hold, a range, since both are
/// ascending.
#[must_use]
pub fn fan_ranks(fan_faces: &[u32], faces: Range<u32>) -> Range<u32> {
    let start = fan_faces.partition_point(|&face| face < faces.start);
    let end = fan_faces.partition_point(|&face| face < faces.end);
    start as u32..end.max(start) as u32
}

impl World {
    /// Whether this world casts into the modern shadows' map (N18).
    pub(super) fn casts(&self) -> bool {
        self.casters.is_some()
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

    /// **The floor's albedo for the sheets' foot** (`mountain_look.rs`):
    /// where this world draws the look and the material that arrived
    /// dresses the floor's image (`images`), its albedo takes the stand-in
    /// texel's place and the group is made again.
    pub(super) fn take_foot(
        &mut self,
        device: &wgpu::Device,
        images: &[usize],
        foot: super::mountain_look::FootViews,
    ) {
        let Some(cover) = self.cover.as_mut().filter(|c| c.foot.is_some()) else {
            return;
        };
        if !cover.floor_image.is_some_and(|i| images.contains(&i)) {
            return;
        }
        cover.foot = Some(foot);
        self.bind(device);
        println!(
            "mountain look: the floor's albedo bound for the sheets' foot as its material arrived"
        );
    }

    fn bind(&mut self, device: &wgpu::Device) {
        // ADR 0211: the frame block's two rows more, where the sheets take
        // the ground's layer; they lie in the slot's spare bytes.
        let frame_size = FRAME_SIZE
            + self
                .cover
                .as_ref()
                .map_or(0, |_| super::sheet_surface::COVER_BYTES);
        let frame = || {
            wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                buffer: &self.frames,
                offset: 0,
                size: NonZeroU64::new(frame_size),
            })
        };
        let group = |[map, compare]: [wgpu::BindGroupEntry<'_>; 2]| {
            let mut entries = vec![
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: frame(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: self.draws.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: self.vertices.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: self.fans.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 4,
                    resource: self.steepness.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 5,
                    resource: self.craters.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 6,
                    resource: self.holes.as_entire_binding(),
                },
                map,
                compare,
            ];
            if let Some(cover) = &self.cover {
                entries.extend(super::sheet_surface::cover_bindings(
                    &cover.view,
                    &cover.sampler,
                ));
                if let Some(foot) = &cover.foot {
                    entries.extend(super::mountain_look::bindings(foot, cover.foot_lit));
                }
                if let Some((view, sampler)) = &cover.road_bake {
                    entries.push(wgpu::BindGroupEntry {
                        binding: 16,
                        resource: wgpu::BindingResource::TextureView(view),
                    });
                    entries.push(wgpu::BindGroupEntry {
                        binding: 17,
                        resource: wgpu::BindingResource::Sampler(sampler),
                    });
                }
            }
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("world"),
                layout: &self.layout,
                entries: &entries,
            })
        };
        let (made, caster) = (
            group(self.shadow.entries()),
            group(self.shadow.caster_entries()),
        );
        self.group = made;
        self.caster_group = caster;
        self.fan_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("world fans"),
            layout: &self.fan_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: frame(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: self.draws.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: self.vertices.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: self.fans.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 4,
                    resource: self.jobs.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 5,
                    resource: self.fan_words.as_entire_binding(),
                },
            ],
        });
    }
}

/// A bind group layout entry for a storage buffer.
fn storage_entry(
    binding: u32,
    visibility: wgpu::ShaderStages,
    read_only: bool,
    min: u64,
) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility,
        ty: wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Storage { read_only },
            has_dynamic_offset: false,
            min_binding_size: NonZeroU64::new(min),
        },
        count: None,
    }
}

/// The frame block's entry: a uniform at a dynamic offset.
fn frame_entry(visibility: wgpu::ShaderStages) -> wgpu::BindGroupLayoutEntry {
    frame_entry_of(visibility, FRAME_SIZE)
}

/// [`frame_entry`] for a block of `size` bytes (ADR 0211: the sheets'
/// cover adds two rows).
fn frame_entry_of(visibility: wgpu::ShaderStages, size: u64) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding: 0,
        visibility,
        ty: wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Uniform,
            has_dynamic_offset: true,
            min_binding_size: NonZeroU64::new(size),
        },
        count: None,
    }
}

/// **One vertex as the buffer holds it**, little-endian, in the layout
/// [`ATTRIBUTES`] and the shaders' storage view read: [`STRIDE`] bytes.
fn encode_vertex(v: &Vertex, out: &mut [u8]) {
    let words = v
        .position
        .iter()
        .chain(&v.uv)
        .chain(&v.normal)
        .chain(&v.centre)
        .chain(&v.light_height)
        .map(|f| f.to_le_bytes())
        .chain([v.face.to_le_bytes(), v.word.to_le_bytes()])
        .chain(
            v.plane
                .iter()
                .chain(&v.map_u)
                .chain(&v.map_v)
                .map(|f| f.to_le_bytes()),
        )
        .chain([v.fan.to_le_bytes()]);
    for (word, at) in words.zip(out.chunks_exact_mut(4)) {
        at.copy_from_slice(&word);
    }
}

/// The most a [`streamed_buffer`] stages at once.
const STREAM_BYTES: usize = 64 << 20;

/// **A buffer of `size` bytes written a run of `items` at a time**, each
/// item's `item_size` bytes encoded by `encode` straight into the run's
/// staging slice, and the run carried and finished
/// ([`super::gpu_wait::settle`]) before the next is staged. A buffer mapped
/// at its creation is not the device's own memory: `wgpu` stages the whole
/// of it, zeroed, and holds that copy until a submission carries it, which
/// for a remade world was 963 MB more commit held to the first frame. Here
/// at most [`STREAM_BYTES`] is staged, and nothing past the load. Bytes past
/// the items read zero, as the mapping's did. The buffer is `descriptor`'s,
/// copied into as well; its size and `item_size` are multiples of four, as
/// a copy asks.
fn streamed_buffer<T>(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    descriptor: &wgpu::BufferDescriptor<'_>,
    items: &[T],
    item_size: usize,
    encode: impl Fn(&T, &mut [u8]),
) -> wgpu::Buffer {
    let size = descriptor.size;
    let label = descriptor.label.unwrap_or("a buffer");
    debug_assert_eq!(size % wgpu::COPY_BUFFER_ALIGNMENT, 0);
    debug_assert_eq!(item_size as u64 % wgpu::COPY_BUFFER_ALIGNMENT, 0);
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        usage: descriptor.usage | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
        ..*descriptor
    });
    let fits = usize::try_from(size).unwrap_or(usize::MAX) / item_size;
    let per_run = (STREAM_BYTES / item_size).max(1);
    for (run, chunk) in items[..items.len().min(fits)].chunks(per_run).enumerate() {
        let offset = (run * per_run * item_size) as u64;
        let Some(bytes) = wgpu::BufferSize::new((chunk.len() * item_size) as u64) else {
            continue;
        };
        if let Some(mut staged) = queue.write_buffer_with(&buffer, offset, bytes) {
            for (item, out) in chunk.iter().zip(staged.chunks_exact_mut(item_size)) {
                encode(item, out);
            }
        }
        if let Err(error) = super::gpu_wait::settle(device, queue, label) {
            println!("renderer: {label}: the device did not finish an upload: {error}");
        }
    }
    buffer
}

impl Hardware {
    /// **Make the mission's world resident**: the pipelines and the meshes.
    /// Replaces whatever was held; the images must be up already
    /// ([`Hardware::upload_images`]), since a draw binds them by index. An
    /// error is the reason, and the caller draws the world through the
    /// stage.
    pub fn upload_world(&mut self, upload: &Upload<'_>) -> Result<usize, String> {
        let limits = self.gpu.device.limits();
        self.upload_world_within(upload, &limits)
    }

    /// [`Hardware::upload_world`] against `limits` rather than the
    /// device's own: a test forces them low.
    pub(crate) fn upload_world_within(
        &mut self,
        upload: &Upload<'_>,
        limits: &wgpu::Limits,
    ) -> Result<usize, String> {
        self.world = None;
        // **Measured, then refused or built** ([`Measured`]): a world past
        // the device's limits is refused before anything is allocated for
        // it, and one that fits is built into vectors reserved once.
        // **The indexed meshes are the Enhanced variant's** ([`mesh`]): under
        // the nearest fetch their faces go by their own corners, as before.
        let by_faces = Upload {
            meshes: &[],
            ..*upload
        };
        let upload = if self.gpu.look.world_variant_enhanced(true) {
            upload
        } else {
            &by_faces
        };
        let mut measured = measure(upload);
        println!(
            "renderer: world buffers measured: {} vertex bytes, {} index bytes",
            measured.vertex_bytes(),
            measured.index_bytes()
        );
        if measured.indices == 0 && measured.mesh_faces == 0 {
            return Ok(0);
        }
        if let Some(reason) = measured.refused_by(limits) {
            return Err(reason);
        }
        let device = &self.gpu.device;
        device.push_error_scope(wgpu::ErrorFilter::Validation);
        let both = wgpu::ShaderStages::VERTEX_FRAGMENT;
        let [map_entry, compare_entry] = shadow_map::layout_entries();
        let compute = wgpu::ShaderStages::COMPUTE;
        let fan_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("world fans"),
            entries: &[
                frame_entry(compute),
                storage_entry(1, compute, true, DRAW_SIZE),
                storage_entry(2, compute, true, STRIDE),
                storage_entry(3, compute, false, FAN_SIZE),
                storage_entry(4, compute, true, JOB_SIZE),
                storage_entry(5, compute, true, 4),
            ],
        });
        let fan_module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("world_fan.wgsl"),
            source: wgpu::ShaderSource::Wgsl(
                format!(
                    "{FAN_SHADER}{}{}",
                    shadow_map::TERMS,
                    super::lamp_light::SHADER
                )
                .into(),
            ),
        });
        let fan_pipeline = device.compute_pipeline_cached(&wgpu::ComputePipelineDescriptor {
            label: Some("world fans"),
            layout: Some(
                &device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                    label: Some("world fans"),
                    bind_group_layouts: &[&fan_layout],
                    push_constant_ranges: &[],
                }),
            ),
            module: &fan_module,
            entry_point: Some("cs_fan"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            cache: None,
        });
        let materials = self.world_material_slots(upload);
        // The linear filter with no material and neither lever of the look
        // is a plain variant too: no indexed mesh under it either.
        let upload = if !upload.meshes.is_empty()
            && !self.gpu.look.world_variant_enhanced(materials.is_some())
        {
            measured = measure(&by_faces);
            if let Some(reason) = measured.refused_by(limits) {
                block_on(device.pop_error_scope());
                return Err(reason);
            }
            &by_faces
        } else {
            upload
        };
        // **Built after the materials are up**, so the meshes' 963 MB (a
        // remade world's) is not held beside the materials' maps while
        // they go to the device.
        crate::flight_loading::breathe();
        let mut built = build_measured(upload, measured);
        if let Some(reason) = built.mesh.refused_by(limits) {
            block_on(device.pop_error_scope());
            return Err(reason);
        }
        // **Each corner's steepness** (T6, [`slope_seams`]), where the
        // materials are drawn and the lever leaves the seams blended; one
        // word that keeps every face's own otherwise.
        crate::flight_loading::breathe();
        let mut steepness: Vec<f32> = if materials.is_some() && slope_seams::smooth_in_force() {
            steepness_of(upload)
        } else {
            vec![slope_seams::KEEP]
        };
        // One word at least (a world whose every face is an indexed mesh's
        // has no corner here): the group binds the buffer.
        if steepness.is_empty() {
            steepness.push(slope_seams::KEEP);
        }
        let steepness = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("world steepness"),
            contents: &steepness
                .iter()
                .flat_map(|v| v.to_le_bytes())
                .collect::<Vec<u8>>(),
            usage: wgpu::BufferUsages::STORAGE,
        });
        let prepassing = self.gpu.look.world_variant_enhanced(materials.is_some()) && prepass_on();
        // The law the shader below is built under (`world_shader`'s).
        let falloff = light_falloff();
        // **A sheet's own steep band, and the ground's layer on the sheets**
        // (ADR 0211): read by the shader only where the upload carries
        // either and the text is the materials'; else the text, the frame
        // block and the group's layout are the ones they were, and the
        // words keep their low byte.
        let source = self.gpu.look.world_shader(materials.is_some());
        let layer = upload
            .sheet_cover
            .filter(|_| materials.is_some())
            .map(|cover| (cover, super::terrain::foliage_layer_block()));
        let surfaced = super::sheet_surface::patched(
            &source,
            upload.sheet_bands,
            layer.as_ref().map(|(cover, block)| (cover, block.as_str())),
        );
        let covered = layer.filter(|_| surfaced.is_some()).map(|(cover, _)| cover);
        let sheet_bits = if surfaced.is_some() {
            u32::MAX
        } else {
            super::sheet_surface::WORD_MASK
        };
        let source = surfaced.unwrap_or(source);
        // **The mountains' look** (`mountain_look.rs`): over the cover's
        // text alone, so a world whose sheets take no cover holds none of
        // it; said where it is drawn, or where its lever asked and it is
        // not.
        if covered.is_none() {
            self.terrain.no_sheet_cover();
        }
        let look = super::mountain_look::look();
        // The foot's ground lit as the relief ground is, where the device
        // has room for the floor's three maps more and the lever does not
        // say `flat`.
        let foot_lit = look.is_some_and(|look| look.foot && !look.flat)
            && super::mountain_look::lit_on(&self.gpu.device);
        let looked = look
            .filter(|_| covered.is_some())
            .and_then(|look| super::mountain_look::patched(&source, look, foot_lit));
        if let Some(look) = look.filter(|_| looked.is_some() || super::mountain_look::asked()) {
            println!(
                "mountain look: {} ({}): {look:?}",
                if looked.is_some() {
                    "the sheets that are not the floor's image draw the candidates"
                } else {
                    "not drawn (it needs MERCS_SHEET_COVER and the materials' shader)"
                },
                super::mountain_look::LEVER
            );
        }
        let foot_bound = looked.is_some();
        let foot_came = materials.as_ref().and_then(|slots| slots.foot.clone());
        if foot_bound {
            println!(
                "mountain look: the floor's albedo for the sheets' foot {}; its ground is lit {}",
                if foot_came.is_some() {
                    "came with the world's materials"
                } else {
                    "is a texel of its mean colour until its material arrives"
                },
                if foot_lit {
                    "by the floor's own normal and occlusion, as the relief ground is"
                } else if look.is_some_and(|look| look.flat) {
                    "flat (the lever's word)"
                } else {
                    "flat (the device has no room for three textures more)"
                }
            );
        }
        let source = looked.unwrap_or(source);
        // **The snow on a covered sheet's road** (ADR 0252's amendment,
        // world-remake-8; `MERCS_SHEET_COVER=roads`): read by the shader
        // only where a road piece takes the snow's bit, over the cover's
        // text; else the text is the one it was, to the byte.
        let snowed = covered.is_some()
            && upload
                .sheet_roads
                .iter()
                .any(|(_, bits)| bits & super::sheet_surface::ROAD_SNOW != 0);
        // **The road's snow baked at load** (ADR 0252's third amendment,
        // lane snowbake2; `MERCS_ROAD_SNOW_BAKE`): where every snowed road
        // lays the edge's chart, the flight's blend is known and the device
        // has room for one texture more, the weight's noises and the ends'
        // fade are drawn once here by place and the text reads them in one
        // sample; else (and under `off`) the text is today's, to the byte.
        let mut road_bake: Option<(wgpu::TextureView, wgpu::Sampler)> = None;
        let source = if snowed {
            let tune = super::sheet_surface::road_tune();
            let ends = super::sheet_surface::road_ends();
            let text = if super::sheet_surface::bake_on() {
                let room = self
                    .gpu
                    .device
                    .limits()
                    .max_sampled_textures_per_shader_stage
                    >= super::sheet_surface::BAKE_TEXTURES;
                let edged = upload.sheet_roads.iter().all(|(_, bits)| {
                    bits & super::sheet_surface::ROAD_SNOW == 0
                        || bits & super::sheet_surface::ROAD_EDGE != 0
                });
                let corner = super::world_materials::blend_corner();
                let sheets = super::sheet_surface::road_sheets();
                let began = std::time::Instant::now();
                let baked = match corner {
                    Some(corner) if room && edged => {
                        super::sheet_surface::bake(&sheets, &ends, corner, tune)
                    }
                    _ => None,
                };
                let seconds = began.elapsed().as_secs_f64();
                let ended = !ends.is_empty() && tune.end > 0.0;
                let text = baked.as_ref().and_then(|baked| {
                    super::sheet_surface::road_patched(&source, tune, foot_bound, &[]).and_then(
                        |text| super::sheet_surface::bake_patched(&text, baked, tune, ended),
                    )
                });
                match (&text, &baked) {
                    (Some(_), Some(baked)) => {
                        road_bake = Some(super::sheet_surface::bake_upload(
                            &self.gpu.device,
                            &self.gpu.queue,
                            baked,
                        ));
                        println!(
                            "road snow bake: {} roads' {} triangles baked by place in {:.2} s into {} tiles of {} m ({} x {} texels, {} m a texel, {} levels, {:.1} MB; grid {} x {} from {:?} m of the blend), {} texels reached from two heights; the ends' fade {} ({}=off draws today's procedural snow)",
                            sheets.len(),
                            sheets.iter().map(|s| s.triangles.len()).sum::<usize>(),
                            seconds,
                            baked.tiles,
                            super::sheet_surface::BAKE_CORE,
                            baked.width,
                            baked.height,
                            super::sheet_surface::BAKE_TEXEL,
                            baked.mips.len(),
                            baked.bytes() as f64 / 1_048_576.0,
                            baked.grid[0],
                            baked.grid[1],
                            baked.origin,
                            baked.clashes,
                            if ended { "baked" } else { "none" },
                            super::sheet_surface::BAKE_LEVER
                        );
                    }
                    _ => println!(
                        "road snow bake: not baked ({} roads, every road on the edge's chart {edged}, the blend's corner {corner:?}, room for its texture {room}): today's procedural snow",
                        sheets.len()
                    ),
                }
                text
            } else {
                None
            };
            match text
                .or_else(|| super::sheet_surface::road_patched(&source, tune, foot_bound, &ends))
            {
                Some(text) => {
                    println!(
                        "sheet cover: roads: the road's snow drawn at its edges and on its surface, edge x{} surface x{}, fading out over {} m before {} road ends ({}), its snow {}",
                        tune.edge,
                        tune.surface,
                        tune.end,
                        ends.len(),
                        super::sheet_surface::ROAD_TUNE_LEVER,
                        if foot_bound {
                            "the mountains' foot's ground (the floor's albedo)"
                        } else {
                            "the floor's mean colour (the mountains' foot is not bound)"
                        }
                    );
                    text
                }
                None => {
                    println!(
                        "sheet cover: roads: the road's snow is not drawn (an anchor of the world's text is missing)"
                    );
                    source
                }
            }
        } else {
            source
        };
        // **The footprints on the remade terrain sheets** (ADR 0200's *On
        // the remade sheets*, `MERCS_FOOTPRINTS_SHEETS`): the faces of a
        // terrain sheet's run read the prints, where the mission draws them
        // there and the upload carries such a run; else the text is the one
        // it was, to the byte, and no binding is added.
        let printed = super::craters::sheet_prints() != 0
            && upload
                .sheets
                .iter()
                .any(|(_, word)| super::craters::is_terrain_sheet(*word))
            && super::craters::sheet_prints_patched(&source).is_some();
        let source = if printed {
            println!(
                "footprints: the remade terrain sheets' faces that face up read the prints ({})",
                super::craters::SHEETS_LEVER
            );
            super::craters::sheet_prints_patched(&source).unwrap_or(source)
        } else {
            source
        };
        let sheet_prints = printed;
        let mut entries = vec![
            frame_entry(both),
            storage_entry(1, both, true, DRAW_SIZE),
            storage_entry(2, both, true, STRIDE),
            storage_entry(3, wgpu::ShaderStages::FRAGMENT, true, FAN_SIZE),
            storage_entry(4, both, true, 4),
            // The craters' words (ADR 0125), read by the fragment.
            storage_entry(5, wgpu::ShaderStages::FRAGMENT, true, 4),
            // The building holes' words (ADR 0125), read by the fragment.
            storage_entry(6, wgpu::ShaderStages::FRAGMENT, true, 4),
            map_entry,
            compare_entry,
        ];
        if covered.is_some() {
            entries[0] = frame_entry_of(both, FRAME_SIZE + super::sheet_surface::COVER_BYTES);
            entries.extend(super::sheet_surface::cover_entries());
            if foot_bound {
                entries.extend(super::mountain_look::entries(foot_lit));
            }
            if road_bake.is_some() {
                entries.extend(super::sheet_surface::bake_entries());
            }
        }
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("world"),
            entries: &entries,
        });
        let source = if prepassing {
            invariant_position(&source)
        } else {
            source
        };
        written_out(&source, materials.is_some(), falloff);
        // The indexed meshes' module: this text, their section after it.
        let mesh_source = if built.mesh.is_empty() {
            None
        } else {
            let Some(text) = mesh::shader(&source, falloff, prepassing) else {
                block_on(device.pop_error_scope());
                return Err(
                    "the indexed meshes' shader could not be made of the world's text".to_owned(),
                );
            };
            Some(text)
        };
        crate::flight_loading::breathe();
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("world.wgsl"),
            source: wgpu::ShaderSource::Wgsl(source.into()),
        });
        let mut groups = vec![&layout, &self.gpu.image_layout];
        groups.extend(materials.as_ref().map(|slots| &slots.layout));
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("world"),
            bind_group_layouts: &groups,
            push_constant_ranges: &[],
        });
        // A load turns the window's loop between pipelines (ADR 0315): a
        // pipeline's first compile on a machine is the longest single piece.
        let pipeline_lit = |keyed: bool, offset: bool, faces: u32, horizon: bool, lit: bool| {
            crate::flight_loading::breathe();
            let constants = [
                ("POINT_LIGHTS", if lit { 1.0 } else { 0.0 }),
                (
                    "GLOW_TIGHT",
                    if falloff && glow() != Glow::Exact {
                        1.0
                    } else {
                        0.0
                    },
                ),
                ("HORIZON", if horizon { 1.0 } else { 0.0 }),
                ("FACES", f64::from(faces)),
                ("FOG_EXIT", if fog_exit_on() { 1.0 } else { 0.0 }),
                ("PROBE", probe_bits()),
                ("KEYED", if keyed { 1.0 } else { 0.0 }),
                (
                    "OFFSET_STEPS",
                    if offset {
                        f64::from(built.offset_steps)
                    } else {
                        0.0
                    },
                ),
            ];
            let options = wgpu::PipelineCompilationOptions {
                constants: &constants,
                ..wgpu::PipelineCompilationOptions::default()
            };
            device.render_pipeline_cached(&wgpu::RenderPipelineDescriptor {
                label: Some(&format!(
                    "world keyed {keyed} offset {offset} faces {faces} lit {lit}"
                )),
                layout: Some(&pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &module,
                    entry_point: Some("vs_main"),
                    compilation_options: options.clone(),
                    buffers: &[wgpu::VertexBufferLayout {
                        array_stride: STRIDE,
                        step_mode: wgpu::VertexStepMode::Vertex,
                        attributes: &ATTRIBUTES,
                    }],
                },
                // **No cull**: the back-face test is the stage's, on the
                // face's own normal, in the vertex shader.
                primitive: wgpu::PrimitiveState {
                    topology: wgpu::PrimitiveTopology::TriangleList,
                    cull_mode: None,
                    ..wgpu::PrimitiveState::default()
                },
                // The frame's depth: written, and tested less-or-equal, the
                // original's compare, as the device's face pipelines do,
                // keyed or not.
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
                    entry_point: Some(if offset { "fs_offset" } else { "fs_main" }),
                    compilation_options: options,
                    targets: &[Some(wgpu::ColorTargetState {
                        format: FRAME_FORMAT,
                        // The keyed mode blends as the device's does.
                        blend: keyed.then_some(wgpu::BlendState::ALPHA_BLENDING),
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                multiview: None,
                cache: None,
            })
        };
        let pipeline = |keyed: bool, offset: bool, faces: u32, horizon: bool| {
            pipeline_lit(keyed, offset, faces, horizon, true)
        };
        let pipelines = [
            pipeline(false, false, 0, false),
            pipeline(true, false, 0, false),
            pipeline(false, true, 0, false),
            pipeline(true, true, 0, false),
        ];
        let split =
            (split_on() && self.gpu.look.world_variant_enhanced(materials.is_some())).then(|| {
                (1..=3)
                    .flat_map(|faces| {
                        [(false, false), (true, false), (false, true), (true, true)]
                            .map(|(keyed, offset)| pipeline(keyed, offset, faces, false))
                    })
                    .collect::<Vec<_>>()
            });
        // **The same builds without the point lights' fragment loops**
        // ([`UNLIT_LEVER`]): the opaque and keyed ones of the set in use
        // (by [`unlit_slot`]); the floor's offset ones stay lit.
        let unlit =
            (unlit_on() && self.gpu.look.world_variant_enhanced(materials.is_some())).then(|| {
                let kinds: &[u32] = if split.is_some() { &[1, 2, 3] } else { &[0] };
                kinds
                    .iter()
                    .flat_map(|&faces| {
                        [false, true].map(|keyed| pipeline_lit(keyed, false, faces, false, false))
                    })
                    .collect::<Vec<_>>()
            });
        let horizon = (upload.sheets.iter().any(|(_, w)| *w == HORIZON_WORD)
            && self.gpu.look.world_variant_enhanced(materials.is_some()))
        .then(|| pipeline(false, false, 0, true));
        // **The opaque faces' depth first** (lane city-gpu): the shaded
        // pipelines' vertex stage and primitive, the depth written and tested
        // as theirs, no colour.
        crate::flight_loading::breathe();
        let prepass = prepassing.then(|| {
            device.render_pipeline_cached(&wgpu::RenderPipelineDescriptor {
                label: Some("world prepass"),
                layout: Some(&pipeline_layout),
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
                    depth_write_enabled: true,
                    depth_compare: wgpu::CompareFunction::LessEqual,
                    stencil: wgpu::StencilState::default(),
                    bias: wgpu::DepthBiasState::default(),
                }),
                multisample: wgpu::MultisampleState::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &module,
                    entry_point: Some("fs_prepass"),
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: FRAME_FORMAT,
                        blend: None,
                        write_mask: wgpu::ColorWrites::empty(),
                    })],
                }),
                multiview: None,
                cache: None,
            })
        });
        // **The modern shadows' casters** (N18): the faces into a cascade of
        // the map, depth alone (`vs_shadow`, the placement and the sheets'
        // morph, nothing lit), and a keyed face through its own vertex stage
        // with its cut-out (`fs_shadow_keyed`). Only under the Enhanced
        // variant with the map drawn.
        crate::flight_loading::breathe();
        let casters = (self.gpu.shadow.live()
            && self.gpu.look.world_variant_enhanced(materials.is_some()))
        .then(|| {
            let caster = |keyed: bool| {
                device.render_pipeline_cached(&wgpu::RenderPipelineDescriptor {
                    label: Some(if keyed {
                        "world caster keyed"
                    } else {
                        "world caster"
                    }),
                    layout: Some(&pipeline_layout),
                    vertex: wgpu::VertexState {
                        module: &module,
                        entry_point: Some(if keyed { "vs_main" } else { "vs_shadow" }),
                        compilation_options: wgpu::PipelineCompilationOptions::default(),
                        buffers: &[wgpu::VertexBufferLayout {
                            array_stride: STRIDE,
                            step_mode: wgpu::VertexStepMode::Vertex,
                            attributes: &ATTRIBUTES,
                        }],
                    },
                    primitive: shadow_map::caster_primitive(),
                    depth_stencil: Some(shadow_map::caster_depth()),
                    multisample: wgpu::MultisampleState::default(),
                    fragment: keyed.then(|| wgpu::FragmentState {
                        module: &module,
                        entry_point: Some("fs_shadow_keyed"),
                        compilation_options: wgpu::PipelineCompilationOptions::default(),
                        targets: &[],
                    }),
                    multiview: None,
                    cache: None,
                })
            };
            [caster(false), caster(true)]
        });
        // **Written straight into staging as they are encoded**, a run at a
        // time ([`streamed_buffer`]), with no whole byte copy of the meshes
        // between: a remade world's vertices are 963 MB. The vertices are
        // let go as soon as they are written.
        let queue = &self.gpu.queue;
        crate::flight_loading::breathe();
        let vertices = streamed_buffer(
            device,
            queue,
            &wgpu::BufferDescriptor {
                label: Some("world vertices"),
                // One vertex at least: the group binds the buffer.
                size: measured.vertex_bytes().max(STRIDE),
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::STORAGE,
                mapped_at_creation: false,
            },
            &built.vertices,
            STRIDE as usize,
            encode_vertex,
        );
        built.vertices = Vec::new();
        crate::flight_loading::breathe();
        let indices = streamed_buffer(
            device,
            queue,
            &wgpu::BufferDescriptor {
                label: Some("world indices"),
                size: measured.index_bytes().max(4),
                usage: wgpu::BufferUsages::INDEX,
                mapped_at_creation: false,
            },
            &built.indices,
            4,
            |i, out| out.copy_from_slice(&i.to_le_bytes()),
        );
        built.indices = Vec::new();
        // **The indexed meshes** ([`mesh`], ADR 0223): their streams, their
        // module, and the builds Enhanced's own pass draws with.
        crate::flight_loading::breathe();
        let meshes = mesh_source.map(|source| {
            let bytes = built.mesh.bytes();
            println!(
                "renderer: world meshes indexed ({}=indexed): {} corners for {} triangles, {} place bytes, {} surface bytes, {} index bytes",
                mesh::LEVER,
                built.mesh.corners.len(),
                built.mesh.indices.len() / 3,
                bytes[0],
                bytes[1],
                bytes[2]
            );
            let held = mesh::Held::new(mesh::Parts {
                device,
                queue,
                built: &built.mesh,
                source,
                layout: pipeline_layout.clone(),
                constants: vec![
                    (
                        "GLOW_TIGHT",
                        if falloff && glow() != Glow::Exact {
                            1.0
                        } else {
                            0.0
                        },
                    ),
                    ("HORIZON", 0.0),
                    ("FOG_EXIT", if fog_exit_on() { 1.0 } else { 0.0 }),
                    ("PROBE", probe_bits()),
                    ("OFFSET_STEPS", 0.0),
                ],
                kinds: if split.is_some() { &[1, 2, 3][..] } else { &[0][..] },
                unlit: unlit.is_some(),
                prepass: prepass.is_some(),
                casters: casters.is_some(),
            });
            built.mesh = mesh::Built::default();
            held
        });
        crate::flight_loading::breathe();
        let frames = World::buffer(
            device,
            "world frames",
            4 * FRAME_SLOT,
            wgpu::BufferUsages::UNIFORM,
        );
        let draws = World::buffer(
            device,
            "world draws",
            1024 * DRAW_SIZE,
            wgpu::BufferUsages::STORAGE,
        );
        // The faces the fan pass cuts, by rank; one word at least, as a
        // binding cannot be empty.
        let mut words: Vec<u8> = built
            .fan_words
            .iter()
            .flat_map(|w| w.to_le_bytes())
            .collect();
        words.resize(words.len().max(4), 0);
        let fan_words = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("world fan faces"),
            contents: &words,
            usage: wgpu::BufferUsages::STORAGE,
        });
        let jobs = World::buffer(
            device,
            "world fan jobs",
            1024 * JOB_SIZE,
            wgpu::BufferUsages::STORAGE,
        );
        let fans = World::buffer(
            device,
            "world fans",
            1024 * FAN_SIZE,
            wgpu::BufferUsages::STORAGE,
        );
        let craters = World::buffer(
            device,
            "world craters",
            (super::craters::WORDS * 4) as u64,
            wgpu::BufferUsages::STORAGE,
        );
        let holes = World::buffer(
            device,
            "world holes",
            (super::holes::WORDS * 4) as u64,
            wgpu::BufferUsages::STORAGE,
        );
        let group = self.gpu.blank.clone();
        // The sheets' ranges and words, in order for a search where the
        // lane sheet-batch's lever is on.
        let sheets: Vec<(Range<u32>, u32)> = upload
            .sheets
            .iter()
            .map(|(r, word)| (r.start as u32..r.end as u32, *word & sheet_bits))
            .collect();
        let (sheets, sheets_in_order) = if sheet_batch_on() {
            sheets_ordered(sheets)
        } else {
            (sheets, false)
        };
        let mut world = World {
            pipelines,
            split,
            unlit,
            floor: upload.floor.map(|f| f as u32),
            falloff,
            horizon,
            layout,
            vertices,
            steepness,
            indices,
            first_index: built.first_index,
            runs: built.runs,
            frames,
            draws,
            fan_group: group.clone(),
            group,
            fan_pipeline,
            fan_layout,
            fan_faces: built.fan_faces,
            fan_words,
            jobs,
            fans,
            direction: upload.lighting.direction,
            ambient: upload.lighting.ambient,
            directional: upload.lighting.directional,
            floor_corners: built.floor_corners,
            faces: built.faces,
            gate_meshes: light_gate::meshes()
                && self.gpu.look.world_variant_enhanced(materials.is_some()),
            materials,
            bounds: std::mem::take(&mut built.bounds),
            sheets,
            sheets_in_order,
            sheet_roads: upload
                .sheet_roads
                .iter()
                .map(|(i, bits)| (*i as u32, *bits))
                .collect(),
            casters,
            prepass,
            shadow: self.gpu.shadow.binding(),
            cover: covered.map(|cover| {
                let (view, sampler) = self.terrain.sheet_cover(&self.gpu.device);
                WorldCover {
                    view,
                    sampler,
                    floor_y: cover.floor_y,
                    foot: foot_bound.then(|| {
                        if let Some(views) = foot_came.clone() {
                            return views;
                        }
                        let texel = cover.floor.map(|c| (c * 255.0).round() as u8);
                        let one = |label: &'static str, texel: [u8; 4]| {
                            self.gpu
                                .device
                                .create_texture_with_data(
                                    &self.gpu.queue,
                                    &wgpu::TextureDescriptor {
                                        label: Some(label),
                                        size: wgpu::Extent3d {
                                            width: 1,
                                            height: 1,
                                            depth_or_array_layers: 1,
                                        },
                                        mip_level_count: 1,
                                        sample_count: 1,
                                        dimension: wgpu::TextureDimension::D2,
                                        format: wgpu::TextureFormat::Rgba8Unorm,
                                        usage: wgpu::TextureUsages::TEXTURE_BINDING,
                                        view_formats: &[],
                                    },
                                    wgpu::util::TextureDataOrder::LayerMajor,
                                    &texel,
                                )
                                .create_view(&wgpu::TextureViewDescriptor::default())
                        };
                        let mean = one(
                            "the floor's mean colour",
                            [texel[0], texel[1], texel[2], 255],
                        );
                        // Until the floor's material arrives its ground is
                        // lit as the foot always was: a normal straight up,
                        // no occlusion, the foot's roughness (0.9).
                        let up = one("the floor's stand-in normal", [128, 128, 255, 255]);
                        let orm = one("the floor's stand-in ORM", [255, 230, 0, 255]);
                        let surface = one("the floor's stand-in surface", [128, 128, 230, 255]);
                        [mean.clone(), mean, up, orm, surface]
                    }),
                    foot_lit,
                    floor_image: cover.floor_image,
                    road_bake,
                }
            }),
            caster_group: self.gpu.blank.clone(),
            craters,
            craters_held: Vec::new(),
            crater_list: Vec::new(),
            sheet_prints,
            masks_held: Vec::new(),
            holes,
            holes_held: Vec::new(),
            hole_list: Vec::new(),
            meshes,
        };
        world.bind(device);
        if let Some(error) = block_on(self.gpu.device.pop_error_scope()) {
            return Err(format!("the world pipeline was refused: {error}"));
        }
        let faces = world.faces;
        self.world = Some(world);
        Ok(faces)
    }

    pub(super) fn holds_world_meshes(&self) -> bool {
        self.world.is_some()
    }

    /// Record one call's draws into the pass: the frame's block, a record
    /// a draw, and one command for the lot.
    pub(super) fn record_world(
        &mut self,
        frame: &ResidentWorldFrame<'_>,
        draws: &[ResidentWorldDraw],
    ) -> bool {
        let Some(world) = &self.world else {
            return false;
        };
        if draws.is_empty() {
            return true;
        }
        // **The fires gathered** on the world's faces ([`Glow::Merged`]),
        // the light whose cube shadows kept as it is.
        let merged_lights_store;
        let merged_frame;
        let frame = match glow() {
            Glow::Merged(within) if light_falloff() => {
                let shadow = self.shadow.floats_for("world");
                let c = &shadow[TERMS_FLOATS - 8..TERMS_FLOATS - 4];
                let keep = (c[3] >= 0.5)
                    .then(|| Vec3::new(c[0] + frame.eye.x, c[1] + frame.eye.y, c[2] + frame.eye.z));
                merged_lights_store = merged_lights(frame.lighting.dynamic, keep, within);
                merged_frame = ResidentWorldFrame {
                    lighting: Lighting {
                        dynamic: &merged_lights_store,
                        ..frame.lighting
                    },
                    ..*frame
                };
                &merged_frame
            }
            _ => frame,
        };
        let pending = &mut self.pass.world;
        // **The fan jobs**: each non-affine face of each draw's range, its
        // slot counted on from the pass's last. A draw's record names the
        // slot of its first such face and that face's rank.
        let first_job = (pending.jobs.len() as u64 / JOB_SIZE) as u32;
        let mut fan_flags: Vec<[f32; 2]> = Vec::with_capacity(draws.len());
        for (k, draw) in draws.iter().enumerate() {
            let instance = (pending.draws.len() as u64 / DRAW_SIZE) as u32 + k as u32;
            let ranks = fan_ranks(&world.fan_faces, draw.faces.clone());
            let slot = (pending.jobs.len() as u64 / JOB_SIZE) as u32;
            fan_flags.push([slot as f32, ranks.start as f32]);
            for rank in ranks {
                pending.jobs.extend_from_slice(&instance.to_le_bytes());
                pending.jobs.extend_from_slice(&rank.to_le_bytes());
            }
        }
        let jobs = (pending.jobs.len() as u64 / JOB_SIZE) as u32 - first_job;
        // What every fragment's light loops run over (lane city-gpu).
        #[allow(clippy::cast_precision_loss)]
        {
            super::gpu_counts::note(
                "world_lights",
                frame.lighting.dynamic.len().min(MAX_LIGHTS) as f64,
            );
            super::gpu_counts::note("world_lamps", self.lamps.len() as f64);
        }
        let craters = crater_terms(pending, &world.crater_list, frame.eye);
        let holes = hole_terms(pending, &world.hole_list, frame.eye);
        let floats = frame_floats(
            frame,
            &Held {
                viewport: self.viewport,
                floor_corners: world.floor_corners,
                light: (world.direction, world.ambient, world.directional),
            },
            [first_job, jobs],
            &self.lamps,
            &self.shadow.floats_for("world"),
            craters,
            holes,
        );
        let at = pending.frames.len().div_ceil(256) * 256;
        pending.frames.resize(at, 0);
        for f in &floats {
            pending.frames.extend_from_slice(&f.to_le_bytes());
        }
        // ADR 0211: the sheets' cover's two rows, in the slot's spare bytes.
        if let Some(cover) = &world.cover {
            for f in super::sheet_surface::cover_floats(
                [frame.eye.x, frame.eye.y, frame.eye.z],
                cover.floor_y,
                self.terrain.foliage_ground(),
            ) {
                pending.frames.extend_from_slice(&f.to_le_bytes());
            }
        }
        pending.frames.resize(at + FRAME_SLOT as usize, 0);
        if jobs > 0 {
            pending.dispatches.push((at as u32, jobs));
        }
        // **The lights that reach a remade sheet's mesh** (N04), about the
        // eye as the frame's block places them.
        let lights: Vec<([f64; 3], f32)> = if world.gate_meshes {
            light_gate::about_eye(frame.lighting.dynamic, frame.eye, MAX_LIGHTS)
        } else {
            Vec::new()
        };
        let mut joined: Vec<Piece> = Vec::new();
        // **The indexed meshes' pieces' own records** ([`mesh`]): a piece's
        // word is its record's, so each has one, after the draws' own (whose
        // places the fan jobs above already name).
        let mut mesh_records: Vec<[u8; DRAW_SIZE as usize]> = Vec::new();
        let first_mesh_record =
            (pending.draws.len() as u64 / DRAW_SIZE) as u32 + draws.len() as u32;
        // The point lights' count as the frame's block carries it (`terms.w`).
        let frame_lights = if crate::light_pick::skipped("world") {
            0
        } else {
            frame.lighting.dynamic.len().min(MAX_LIGHTS)
        };
        // The floor's face's indices, which an ordinary draw's pieces keep lit.
        let floor_indices = world.floor.and_then(|f| {
            let f = f as usize;
            Some(*world.first_index.get(f)?..*world.first_index.get(f + 1)?)
        });
        // The gate's own figures (`MERCS_LIGHT_GATE_STATS=1`): its time, the
        // draws it gated and the light bits it set.
        let stats = light_gate::stats_on();
        let (mut gate_seconds, mut gated, mut reached) = (0.0f64, 0u64, 0u64);
        if stats {
            light_gate::take_tests();
        }
        for (draw, [slot, rank]) in draws.iter().zip(fan_flags) {
            let instance = (pending.draws.len() as u64 / DRAW_SIZE) as u32;
            for f in draw.rows.iter().flatten() {
                pending.draws.extend_from_slice(&f.to_le_bytes());
            }
            for f in [
                if is_unturned(&draw.rows) { 0.0f32 } else { 1.0 },
                slot,
                rank,
                draw.morph,
            ] {
                pending.draws.extend_from_slice(&f.to_le_bytes());
            }
            let began = stats.then(std::time::Instant::now);
            let mut words = light_gate::gate(&world.bounds, world.gate_meshes, draw, &lights);
            // M9: a remade sheet's draw says so (`gate.w`), the rest 0.
            words[3] = sheet_word(&world.sheets, world.sheets_in_order, draw.faces.start);
            if let Some(began) = began {
                gate_seconds += began.elapsed().as_secs_f64();
                gated += u64::from(words[1]);
                reached += u64::from(words[0].count_ones());
            }
            for word in words {
                pending.draws.extend_from_slice(&word.to_le_bytes());
            }
            for mut piece in pieces(
                &world.runs,
                &world.first_index,
                draw.faces.clone(),
                instance,
                frame.sky.keyed,
            ) {
                // **No point light reaches it** (ADR 0161): drawn without
                // the lights' fragment loops where there is such a build.
                // The floor is asked of the piece, not the draw: an
                // ordinary draw may hold the whole of a world's faces.
                // Under the falloff a marked light adds nothing past its
                // reach, so the piece's own faces are gated too; under the
                // box a marked light lights the whole mesh.
                if world.unlit.is_some() {
                    let mut gate = words;
                    if world.falloff && gate[0] != 0 {
                        let faces = piece_faces(&world.first_index, &piece.indices);
                        gate[0] &= world.bounds.mask(&faces, &draw.rows, &lights);
                    }
                    piece.unlit = unlit_draw(
                        gate,
                        frame_lights,
                        floor_indices.as_ref().is_some_and(|f| {
                            f.start < piece.indices.end && piece.indices.start < f.end
                        }),
                    );
                }
                // **Joined where they meet**: one image, one placement, one
                // pipeline, indices running on.
                match joined.last_mut() {
                    Some(last)
                        if last.image == piece.image
                            && last.instance == piece.instance
                            && last.pipeline == piece.pipeline
                            && last.unlit == piece.unlit
                            && last.indices.end == piece.indices.start =>
                    {
                        last.indices.end = piece.indices.end;
                    }
                    _ => joined.push(piece),
                }
            }
            if world.meshes.is_none() {
                continue;
            }
            for found in mesh::pieces(&world.runs, draw.faces.clone(), frame.sky.keyed) {
                let mut piece = found.piece;
                let [albedo, high] = mesh::flags(found.word, found.smooth);
                let floats = draw.rows.iter().flatten().copied().chain([
                    if is_unturned(&draw.rows) { 0.0f32 } else { 1.0 },
                    albedo,
                    high,
                    draw.morph,
                ]);
                let mut record = [0u8; DRAW_SIZE as usize];
                // **A road's own surface** (ADR 0252): a covered sheet's
                // road piece without the cover's bits, under its lever
                // alone (the list is empty otherwise).
                let mut words = words;
                if !world.sheet_roads.is_empty() {
                    words[3] =
                        super::sheet_surface::road_word(words[3], piece.image, &world.sheet_roads);
                }
                let bytes = floats
                    .map(f32::to_le_bytes)
                    .chain(words.map(u32::to_le_bytes));
                for (word, at) in bytes.zip(record.chunks_exact_mut(4)) {
                    at.copy_from_slice(&word);
                }
                if world.unlit.is_some() {
                    let mut gate = words;
                    if world.falloff && gate[0] != 0 {
                        gate[0] &= world.bounds.mask(&found.faces, &draw.rows, &lights);
                    }
                    piece.unlit = unlit_draw(gate, frame_lights, false);
                }
                // **One record for the pieces that say the same**: the last
                // one's again where its words are these (a placement's
                // pieces in several images, a draw's next cell), so the
                // depth prepass and the casters, which read no image, draw
                // them as one where their indices run on.
                if mesh_records.last() != Some(&record) {
                    mesh_records.push(record);
                }
                piece.instance = first_mesh_record + mesh_records.len() as u32 - 1;
                // **Joined where they meet**, as the faces' pieces are: one
                // image, one record, one build, indices running on.
                match joined.last_mut() {
                    Some(last)
                        if last.image == piece.image
                            && last.instance == piece.instance
                            && last.pipeline == piece.pipeline
                            && last.unlit == piece.unlit
                            && last.indices.end == piece.indices.start =>
                    {
                        last.indices.end = piece.indices.end;
                    }
                    _ => joined.push(piece),
                }
            }
        }
        pending.draws.extend_from_slice(mesh_records.as_flattened());
        if stats {
            light_gate::record(
                lights.len(),
                gated,
                light_gate::take_tests(),
                reached,
                gate_seconds,
            );
        }
        self.pass.commands.push(Command::World(Recorded {
            frame: at as u32,
            pieces: joined,
            far: frame.far.is_finite(),
            cull: frame.backface,
        }));
        true
    }

    /// Put the pass's world blocks in their buffers, growing them and the
    /// bind groups when the pass outgrew them; at a frame's first pass, bind
    /// a remade texture that arrived (T4).
    pub(super) fn upload_world_pass(&mut self) {
        self.dress_arrivals();
        let Some(world) = &mut self.world else {
            return;
        };
        let pending = &self.pass.world;
        if pending.frames.is_empty() {
            return;
        }
        let device = &self.gpu.device;
        let mut rebind = false;
        let jobs = pending.jobs.len() as u64 / JOB_SIZE;
        for (buffer, label, wanted, usage) in [
            (
                &mut world.frames,
                "world frames",
                pending.frames.len() as u64,
                wgpu::BufferUsages::UNIFORM,
            ),
            (
                &mut world.draws,
                "world draws",
                pending.draws.len() as u64,
                wgpu::BufferUsages::STORAGE,
            ),
            (
                &mut world.jobs,
                "world fan jobs",
                pending.jobs.len() as u64,
                wgpu::BufferUsages::STORAGE,
            ),
            (
                &mut world.fans,
                "world fans",
                jobs * FAN_SIZE,
                wgpu::BufferUsages::STORAGE,
            ),
        ] {
            if wanted > buffer.size() {
                *buffer = World::buffer(device, label, wanted.next_power_of_two(), usage);
                rebind = true;
            }
        }
        if rebind {
            world.bind(device);
        }
        self.gpu
            .queue
            .write_buffer(&world.frames, 0, &pending.frames);
        if !pending.draws.is_empty() {
            self.gpu.queue.write_buffer(&world.draws, 0, &pending.draws);
        }
        if !pending.jobs.is_empty() {
            self.gpu.queue.write_buffer(&world.jobs, 0, &pending.jobs);
        }
        // The craters' words (ADR 0125), when they are not those held.
        if !pending.craters.is_empty() && pending.craters != world.craters_held {
            let bytes: Vec<u8> = pending
                .craters
                .iter()
                .flat_map(|w| w.to_le_bytes())
                .collect();
            self.gpu.queue.write_buffer(&world.craters, 0, &bytes);
            world.craters_held.clone_from(&pending.craters);
        }
        // The soles' masks (ADR 0200), past the words, where the remade
        // sheets draw the prints (ADR 0200's *On the remade sheets*), when
        // they are not those held.
        if world.sheet_prints && self.terrain.sole_mask_words() != world.masks_held.as_slice() {
            let bytes: Vec<u8> = self
                .terrain
                .sole_mask_words()
                .iter()
                .flat_map(|w| w.to_le_bytes())
                .collect();
            self.gpu
                .queue
                .write_buffer(&world.craters, (super::craters::MASKS * 4) as u64, &bytes);
            world.masks_held = self.terrain.sole_mask_words().to_vec();
        }
        // The building holes' words (ADR 0125), likewise.
        if !pending.holes.is_empty() && pending.holes != world.holes_held {
            let bytes: Vec<u8> = pending.holes.iter().flat_map(|w| w.to_le_bytes()).collect();
            self.gpu.queue.write_buffer(&world.holes, 0, &bytes);
            world.holes_held.clone_from(&pending.holes);
        }
    }

    /// **The mission's building holes the world's faces draw this frame**
    /// (ADR 0125) under the Enhanced variant; none until the world is
    /// uploaded.
    pub fn set_world_holes(&mut self, holes: &[mercs_render::device::WallHole]) {
        if let Some(world) = &mut self.world
            && world.hole_list != holes
        {
            world.hole_list = holes.to_vec();
        }
    }

    /// **The mission's craters the world's faces draw this frame** (ADR
    /// 0125): those that face up (a terrain sheet, a road) under the
    /// Enhanced variant; none until the world is uploaded.
    pub fn set_world_craters(&mut self, craters: &[mercs_render::device::TerrainCrater]) {
        if let Some(world) = &mut self.world
            && world.crater_list != craters
        {
            world.crater_list = craters.to_vec();
        }
    }

    /// **Cut this pass's fans**, ahead of its render pass in the same
    /// encoder: one dispatch a recorded call with any non-affine face, its
    /// frame block bound, a thread a job. Nothing when there are none.
    pub(super) fn encode_world_fans(&self, encoder: &mut wgpu::CommandEncoder) {
        let Some(world) = &self.world else {
            return;
        };
        let dispatches = &self.pass.world.dispatches;
        if dispatches.is_empty() {
            return;
        }
        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("world fans"),
            timestamp_writes: None,
        });
        pass.set_pipeline(&world.fan_pipeline);
        for &(frame, jobs) in dispatches {
            pass.set_bind_group(0, &world.fan_group, &[frame]);
            pass.dispatch_workgroups(jobs.div_ceil(FAN_WORKGROUP), 1, 1);
        }
    }

    /// Replay one recorded call in the world's render pass. Leaves the
    /// pass's pipeline, bind groups and buffers changed.
    pub(super) fn encode_world(&self, pass: &mut wgpu::RenderPass<'_>, recorded: &Recorded) {
        let pass = &mut crate::hardware::pass_census::In::new(pass, "world encode_world");
        let Some(world) = &self.world else {
            return;
        };
        if recorded.pieces.is_empty() {
            return;
        }
        pass.set_bind_group(0, &world.group, &[recorded.frame]);
        // Whose buffers are in force: the faces', or the indexed meshes'.
        let mut meshed: Option<bool> = None;
        let mut bound: Option<Option<u32>> = None;
        let mut pipeline: Option<usize> = None;
        // The material slots' group in force (`DRAW_LEAN_LEVER`).
        let lean = draw_lean();
        let mut slots_bound: Option<&wgpu::BindGroup> = None;
        #[allow(clippy::cast_precision_loss)]
        crate::lit_split::tally("n: draws world", recorded.pieces.len() as f64);
        let mut unlit_drawn = 0u32;
        // The faces timed by kind in the world's own pass
        // (`MERCS_WORLD_TIMERS=kinds`, lane city-gpu).
        let by_kind = super::gpu_timer::world_kinds()
            && self.gpu.timer.scene() == super::gpu_timer::Part::World;
        // In order of their state where the lever asks (`BATCH_LEVER`).
        let ordered;
        let pieces = if batch_on() {
            ordered = batched(recorded.pieces.clone());
            &ordered
        } else {
            &recorded.pieces
        };
        if crate::lit_split::on() {
            // How many of the pieces are one mesh placed again: what drawing
            // a mesh's placements as instances would join.
            let meshes: std::collections::HashSet<_> = pieces
                .iter()
                .map(|p| (p.image, p.indices.clone(), p.pipeline, p.unlit))
                .collect();
            #[allow(clippy::cast_precision_loss)]
            {
                crate::lit_split::tally("n: world pieces drawn", pieces.len() as f64);
                crate::lit_split::tally("n: world pieces' meshes", meshes.len() as f64);
            }
        }
        for piece in pieces {
            if by_kind && piece.pipeline != HORIZON_SLOT {
                use super::gpu_timer::Part;
                let (part, label) = if piece.pipeline & 1 != 0 {
                    (Part::WorldKeyed, "view_world_keyed")
                } else {
                    match face_kind(piece.image, world.materials.as_ref()) {
                        1 => (Part::WorldMaterial, "view_world_material"),
                        2 => (Part::WorldImage, "view_world_image"),
                        _ => (Part::WorldFlat, "view_world_flat"),
                    }
                };
                self.gpu.timer.switch_in_pass(&self.gpu.device, pass, part);
                // The device's counts the same way (`MERCS_GROUND_TALLY_GPU`).
                super::gpu_counts::stretch(&self.gpu.device, pass, label);
            }
            let in_mesh = piece.pipeline & mesh::SLOT != 0;
            if meshed != Some(in_mesh) {
                match (&world.meshes, in_mesh) {
                    (Some(meshes), true) => {
                        let [places, surfaces, indices] = meshes.buffers();
                        pass.set_vertex_buffer(0, places.slice(..));
                        pass.set_vertex_buffer(1, surfaces.slice(..));
                        pass.set_index_buffer(indices.slice(..), wgpu::IndexFormat::Uint32);
                    }
                    (None, true) => continue,
                    (_, false) => {
                        pass.set_vertex_buffer(0, world.vertices.slice(..));
                        pass.set_index_buffer(world.indices.slice(..), wgpu::IndexFormat::Uint32);
                    }
                }
                meshed = Some(in_mesh);
            }
            // **A piece of an indexed mesh** ([`mesh`]): its own build, by
            // its kind as a face piece's, and by the call's pass.
            let mesh_build;
            // The kind's own build of the same pipeline (`SPLIT_LEVER`): the
            // material a piece's image holds is known only now, as its maps
            // may arrive after the call was recorded.
            let chosen = match &world.split {
                _ if in_mesh => {
                    let Some(meshes) = &world.meshes else {
                        continue;
                    };
                    let kind = if world.split.is_some() {
                        face_kind(piece.image, world.materials.as_ref())
                    } else {
                        0
                    };
                    let keyed = piece.pipeline & pipeline_slot(true, false) != 0;
                    let lit = !(piece.unlit && world.unlit.is_some());
                    unlit_drawn += u32::from(!lit);
                    mesh_build = meshes.pipeline(
                        &self.gpu.device,
                        mesh::Build::Shaded {
                            far: recorded.far,
                            cull: recorded.cull,
                            kind: kind as u32,
                            keyed,
                            lit,
                        },
                    );
                    let slot = 64
                        + kind * 16
                        + usize::from(keyed)
                        + 2 * usize::from(lit)
                        + 4 * usize::from(recorded.far)
                        + 8 * usize::from(recorded.cull);
                    (slot, &mesh_build)
                }
                _ if piece.pipeline == HORIZON_SLOT => match &world.horizon {
                    Some(horizon) => (usize::MAX, horizon),
                    None => continue,
                },
                Some(split) => {
                    let kind = face_kind(piece.image, world.materials.as_ref());
                    let slot = 4 * (kind - 1) + piece.pipeline;
                    (4 + slot, &split[slot])
                }
                None => (piece.pipeline, &world.pipelines[piece.pipeline]),
            };
            // **Without the point lights' loops** where none reaches it
            // (ADR 0161), past the lit builds' numbers.
            let unlit = world
                .unlit
                .as_ref()
                .filter(|_| piece.unlit && !in_mesh)
                .and_then(|unlit| {
                    let kind = face_kind(piece.image, world.materials.as_ref());
                    unlit_slot(world.split.is_some(), kind, piece.pipeline)
                        .map(|slot| (slot, unlit))
                });
            let chosen = match unlit {
                Some((slot, unlit)) => {
                    unlit_drawn += 1;
                    (16 + slot, &unlit[slot])
                }
                None => chosen,
            };
            if pipeline != Some(chosen.0) {
                pass.set_pipeline(chosen.1);
                pipeline = Some(chosen.0);
            }
            if bound != Some(piece.image) {
                let group = match piece.image {
                    Some(index) => match self.textures.get(index as usize) {
                        Some(Some(group)) => group,
                        // An image the device does not hold: the upload
                        // decided it was textured, so this is a caller's
                        // error and draws nothing, as the stage's would.
                        _ => continue,
                    },
                    None => &self.gpu.blank,
                };
                pass.set_bind_group(1, group, &[]);
                if let Some(slots) = &world.materials {
                    let slots_group = slots.group(piece.image);
                    if !lean || slots_bound != Some(slots_group) {
                        pass.set_bind_group(2, slots_group, &[]);
                        slots_bound = Some(slots_group);
                    }
                }
                bound = Some(piece.image);
            }
            pass.draw_indexed(piece.indices.clone(), 0, piece.instance..piece.instance + 1);
        }
        crate::lit_split::tally("n: draws world unlit", f64::from(unlit_drawn));
    }

    /// Whether the world's opaque faces are drawn depth first
    /// ([`PREPASS_LEVER`]).
    pub(super) fn world_prepasses(&self) -> bool {
        self.world.as_ref().is_some_and(|w| w.prepass.is_some())
    }

    /// **One recorded call's opaque faces, depth alone** ([`PREPASS_LEVER`]):
    /// its pieces neither keyed, nor offset, nor a horizon, with an image the
    /// device holds (as [`Self::encode_world`] draws them), the opaque pieces
    /// of one draw whose indices run on drawn as one, in order.
    pub(super) fn encode_world_prepass(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        recorded: &Recorded,
    ) {
        let pass = &mut crate::hardware::pass_census::In::new(pass, "world encode_world_prepass");
        let Some(world) = &self.world else {
            return;
        };
        let Some(prepass) = &world.prepass else {
            return;
        };
        if recorded.pieces.is_empty() {
            return;
        }
        pass.set_pipeline(prepass);
        pass.set_bind_group(0, &world.group, &[recorded.frame]);
        pass.set_vertex_buffer(0, world.vertices.slice(..));
        pass.set_index_buffer(world.indices.slice(..), wgpu::IndexFormat::Uint32);
        let mut bound = false;
        let mut gathered: Option<(u32, std::ops::Range<u32>)> = None;
        for piece in &recorded.pieces {
            if piece.pipeline != pipeline_slot(false, false) {
                continue;
            }
            let group = match piece.image {
                Some(index) => match self.textures.get(index as usize) {
                    Some(Some(group)) => group,
                    _ => continue,
                },
                None => &self.gpu.blank,
            };
            // The groups the layout asks for, bound once: nothing here reads
            // them.
            if !bound {
                pass.set_bind_group(1, group, &[]);
                if let Some(slots) = &world.materials {
                    pass.set_bind_group(2, slots.group(piece.image), &[]);
                }
                bound = true;
            }
            if let Some((instance, indices)) = &mut gathered
                && *instance == piece.instance
                && indices.end == piece.indices.start
            {
                indices.end = piece.indices.end;
                continue;
            }
            if let Some((instance, indices)) = gathered.take() {
                pass.draw_indexed(indices, 0, instance..instance + 1);
            }
            gathered = Some((piece.instance, piece.indices.clone()));
        }
        if let Some((instance, indices)) = gathered {
            pass.draw_indexed(indices, 0, instance..instance + 1);
        }
        // **The indexed meshes' opaque pieces** ([`mesh`]): their depth by
        // the places' stream alone, pieces of one record running on as one.
        let Some(meshes) = &world.meshes else {
            return;
        };
        let mut gathered: Option<(u32, std::ops::Range<u32>)> = None;
        let mut begun = false;
        for piece in &recorded.pieces {
            if piece.pipeline != mesh::SLOT {
                continue;
            }
            let group = match piece.image {
                Some(index) => match self.textures.get(index as usize) {
                    Some(Some(group)) => group,
                    _ => continue,
                },
                None => &self.gpu.blank,
            };
            if !begun {
                pass.set_pipeline(&meshes.pipeline(
                    &self.gpu.device,
                    mesh::Build::Prepass {
                        far: recorded.far,
                        cull: recorded.cull,
                    },
                ));
                let [places, _, indices] = meshes.buffers();
                pass.set_vertex_buffer(0, places.slice(..));
                pass.set_index_buffer(indices.slice(..), wgpu::IndexFormat::Uint32);
                // The groups the layout asks for: nothing here reads them.
                pass.set_bind_group(1, group, &[]);
                if let Some(slots) = &world.materials {
                    pass.set_bind_group(2, slots.group(piece.image), &[]);
                }
                begun = true;
            }
            if let Some((instance, indices)) = &mut gathered
                && *instance == piece.instance
                && indices.end == piece.indices.start
            {
                indices.end = piece.indices.end;
                continue;
            }
            if let Some((instance, indices)) = gathered.take() {
                pass.draw_indexed(indices, 0, instance..instance + 1);
            }
            gathered = Some((piece.instance, piece.indices.clone()));
        }
        if let Some((instance, indices)) = gathered {
            pass.draw_indexed(indices, 0, instance..instance + 1);
        }
    }

    /// **Replay one recorded call into a cascade of the shadow map** (N18):
    /// each piece through the caster for its mode, its image bound for a
    /// keyed one's cut-out; the floor's offset pieces cast nothing (the
    /// floor lies under everything it could shadow). **An opaque piece's
    /// image is not read** (`vs_shadow`, depth alone, reads the frame and
    /// its draw's placement), so opaque pieces of one draw whose indices run
    /// on are drawn as one, the same triangles in the same order (item 17:
    /// in the city 1,353 draws a frame became 240); a piece whose image is
    /// not held is still left out, as before.
    pub(super) fn encode_world_caster(&self, pass: &mut wgpu::RenderPass<'_>, recorded: &Recorded) {
        let pass = &mut crate::hardware::pass_census::In::new(pass, "world encode_world_caster");
        let Some(world) = &self.world else {
            return;
        };
        let Some(casters) = &world.casters else {
            return;
        };
        if recorded.pieces.is_empty() {
            return;
        }
        pass.set_bind_group(0, &world.caster_group, &[recorded.frame]);
        // Whose buffers are in force: the faces', or the indexed meshes'.
        let mut meshed: Option<bool> = None;
        let mut bound: Option<Option<u32>> = None;
        let mut pipeline: Option<usize> = None;
        // The opaque draw being gathered: its draw's instance and indices.
        let mut gathered: Option<(u32, std::ops::Range<u32>)> = None;
        let mut draws = 0u32;
        let mut flush = |pass: &mut wgpu::RenderPass<'_>, gathered: &mut Option<_>| {
            let pass =
                &mut crate::hardware::pass_census::In::new(pass, "world encode_world_caster flush");
            if let Some((instance, indices)) = gathered.take() {
                pass.draw_indexed(indices, 0, instance..instance + 1);
                draws += 1;
            }
        };
        for piece in &recorded.pieces {
            if piece.pipeline & pipeline_slot(false, true) != 0 || piece.pipeline == HORIZON_SLOT {
                continue;
            }
            let group = match piece.image {
                Some(index) => match self.textures.get(index as usize) {
                    Some(Some(group)) => group,
                    _ => continue,
                },
                None => &self.gpu.blank,
            };
            let keyed = usize::from(piece.pipeline & pipeline_slot(true, false) != 0);
            let in_mesh = piece.pipeline & mesh::SLOT != 0;
            if keyed == 0
                && meshed == Some(in_mesh)
                && let Some((instance, indices)) = &mut gathered
                && *instance == piece.instance
                && indices.end == piece.indices.start
            {
                indices.end = piece.indices.end;
                continue;
            }
            flush(pass, &mut gathered);
            // **A piece of an indexed mesh** ([`mesh`]): the meshes' own
            // casters, an opaque one by the places' stream alone.
            if meshed != Some(in_mesh) {
                match (&world.meshes, in_mesh) {
                    (Some(meshes), true) => {
                        let [places, surfaces, indices] = meshes.buffers();
                        pass.set_vertex_buffer(0, places.slice(..));
                        pass.set_vertex_buffer(1, surfaces.slice(..));
                        pass.set_index_buffer(indices.slice(..), wgpu::IndexFormat::Uint32);
                    }
                    (None, true) => continue,
                    (_, false) => {
                        pass.set_vertex_buffer(0, world.vertices.slice(..));
                        pass.set_index_buffer(world.indices.slice(..), wgpu::IndexFormat::Uint32);
                    }
                }
                meshed = Some(in_mesh);
            }
            let slot = keyed + 2 * usize::from(in_mesh);
            if pipeline != Some(slot) {
                match &world.meshes {
                    Some(meshes) if in_mesh => pass.set_pipeline(
                        &meshes
                            .pipeline(&self.gpu.device, mesh::Build::Caster { keyed: keyed == 1 }),
                    ),
                    _ => pass.set_pipeline(&casters[keyed]),
                }
                pipeline = Some(slot);
            }
            // A keyed piece's cut-out reads its image; an opaque piece's
            // groups are bound once, as the layout asks.
            if bound != Some(piece.image) && (keyed == 1 || bound.is_none()) {
                pass.set_bind_group(1, group, &[]);
                if let Some(slots) = &world.materials {
                    pass.set_bind_group(2, slots.group(piece.image), &[]);
                }
                bound = Some(piece.image);
            }
            gathered = Some((piece.instance, piece.indices.clone()));
            if keyed == 1 {
                flush(pass, &mut gathered);
            }
        }
        flush(pass, &mut gathered);
        crate::lit_split::tally("n: draws world shadow", f64::from(draws));
    }
}

#[cfg(test)]
#[path = "world_mesh_tests.rs"]
pub(super) mod mesh_tests;

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use mercs_render::texture::SkyAnimation;

    fn piece(image: u32, indices: Range<u32>, instance: u32, pipeline: usize) -> Piece {
        Piece {
            image: Some(image),
            indices,
            instance,
            pipeline,
            unlit: false,
        }
    }

    #[test]
    fn batched_sorts_opaque_runs_by_state_and_joins_what_meets() {
        let keyed = pipeline_slot(true, false);
        let floor = pipeline_slot(false, true);
        let pieces = vec![
            piece(7, 0..6, 0, 0),
            piece(3, 6..12, 0, 0),
            piece(7, 12..18, 0, 0),
            piece(3, 30..36, 1, floor),
            // A keyed piece blends: nothing passes it.
            piece(5, 40..46, 2, keyed),
            piece(9, 50..56, 3, 0),
            piece(1, 56..62, 3, 0),
        ];
        let out = batched(pieces);
        assert_eq!(
            out,
            vec![
                piece(3, 6..12, 0, 0),
                // image 7's two pieces of one placement now meet: 0..6 and
                // 12..18 do not run on, so both stay
                piece(7, 0..6, 0, 0),
                piece(7, 12..18, 0, 0),
                piece(3, 30..36, 1, floor),
                piece(5, 40..46, 2, keyed),
                piece(1, 56..62, 3, 0),
                piece(9, 50..56, 3, 0),
            ]
        );
    }

    #[test]
    fn batched_joins_pieces_that_meet_once_sorted_and_keeps_barriers() {
        let horizon = HORIZON_SLOT;
        let pieces = vec![
            piece(2, 0..6, 0, 0),
            piece(4, 100..106, 1, 0),
            piece(2, 6..12, 0, 0),
            piece(8, 200..206, 2, horizon),
            piece(2, 12..18, 0, 0),
        ];
        let out = batched(pieces);
        assert_eq!(
            out,
            vec![
                piece(2, 0..12, 0, 0),
                piece(4, 100..106, 1, 0),
                piece(8, 200..206, 2, horizon),
                piece(2, 12..18, 0, 0),
            ]
        );
        assert!(batched(Vec::new()).is_empty());
    }

    /// **A GPU test that outlives its deadline ends the process.** `wgpu`
    /// 26's `poll` and the device's `block_on` wait without a limit, so a
    /// test held by a stalled GPU would spin and keep its device, and with
    /// it the GPU, from every other process on the machine (2026-10-03, F2b).
    /// Aborting releases the device. Dropped when the test ends.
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

    fn quad(at: [f32; 3], image: Option<usize>) -> Face {
        let mut face = Face::triangle(
            [
                Vec3::new(at[0], at[1], at[2]),
                Vec3::new(at[0] + 10.0, at[1], at[2]),
                Vec3::new(at[0] + 10.0, at[1] + 10.0, at[2]),
            ],
            [200, 100, 50],
        );
        face.positions[3] = Vec3::new(at[0], at[1] + 10.0, at[2]);
        face.texels[..4].copy_from_slice(&[[0.0, 0.0], [8.0, 0.0], [8.0, 8.0], [0.0, 8.0]]);
        face.corners = 4;
        face.image = image;
        face.channel = 0x16C;
        face
    }

    fn image() -> Texture {
        Texture {
            width: 8,
            height: 8,
            mode_word: 0,
            texels: vec![[10, 20, 30, 255]; 64],
        }
    }

    fn upload<'a>(
        faces: &'a [Face],
        images: &'a [Texture],
        chunks: &'a [Chunk],
        drawn: &'a [bool],
        floor: Option<usize>,
    ) -> Upload<'a> {
        Upload {
            sheets: &[],
            sheet_bands: &[],
            sheet_cover: None,
            sheet_roads: &[],
            morph_target: None,
            smooth_normals: None,
            faces,
            images,
            keys: &[],
            chunks,
            drawn,
            floor,
            lighting: Lighting::default(),
            fan: WorldFan::Original,
            meshes: &[],
        }
    }

    /// **The layout is the shader's**: the stride is the sum of the
    /// attributes, `Frame` is a matrix, eight vec4s and the lights, and the
    /// shader's constants say so.
    #[test]
    fn smooth_sheet_normals_preserve_geometry_and_vertex_stride() {
        let face = Face::triangle(
            [
                Vec3::new(0.0, 0.0, 0.0),
                Vec3::new(10.0, 0.0, 0.0),
                Vec3::new(0.0, 0.0, 10.0),
            ],
            [200, 100, 50],
        );
        let faces = [face];
        let chunks = [Chunk {
            faces: 0..1,
            origin: [0.0; 3],
        }];
        let source = [[0.1, 0.99, 0.0], [0.0, 1.0, 0.0], [-0.1, 0.99, 0.0]];
        let endpoint = [[0.0, 0.99, 0.1]; 3];
        let target = |_index| Some(face);
        let normals = |_index| Some([source, endpoint]);
        let mut input = upload(&faces, &[], &chunks, &[true], None);
        let flat = build(&input);
        input.morph_target = Some(&target);
        input.smooth_normals = Some(&normals);
        let smooth = build(&input);
        assert_eq!(STRIDE, 100, "no vertex size growth");
        assert_eq!(flat.indices, smooth.indices);
        for (i, (a, b)) in flat.vertices.iter().zip(&smooth.vertices).enumerate() {
            assert_eq!(a.position, b.position);
            assert_eq!(b.position, b.plane, "identity endpoint position");
            assert_eq!(b.normal, source[i]);
            assert_eq!(b.map_v, endpoint[i]);
            assert_eq!(b.map_u[2], 1.0, "explicit shading-only marker");
        }
    }

    /// **The box's shader carries no falloff and the falloff's no box**
    /// (2026-10-12): every marker taken out; the falloff's helper and its
    /// weighed sums only in its own build; the box's tests and sums only in
    /// the box's, for every filter's variant.
    #[test]
    fn each_law_builds_its_own_shader() {
        for filter in ["nearest", "linear", "enhanced"] {
            let template = select_variant(SHADER_TEMPLATE, filter);
            let boxed = select_law(&template, false);
            let falling = select_law(&template, true);
            for source in [&boxed, &falling] {
                assert!(!source.contains("//[["), "{filter}: a marker left");
            }
            assert!(
                !boxed.contains("light_reach"),
                "{filter}: falloff in the box"
            );
            assert!(
                boxed.contains("if any(abs(d) > vec3<f32>(light.w)) {"),
                "{filter}: the box's test"
            );
            assert!(falling.contains("fn light_reach("), "{filter}");
            assert!(
                falling.contains("* cosine * reach;"),
                "{filter}: the falloff's sum"
            );
            assert!(
                !falling.contains("if any(abs(d) > vec3<f32>(light.w)) {"),
                "{filter}: the box in the falloff"
            );
        }
        // The text outside the sections is both builds'.
        let source = "a\n//[[box]]\nb\n//[[falloff]]\nc\n//[[end]]\nd\n";
        assert_eq!(select_law(source, false), "a\nb\nd\n");
        assert_eq!(select_law(source, true), "a\nc\nd\n");
    }

    #[test]
    fn the_layout_is_the_shaders() {
        let sizes: u64 = ATTRIBUTES.iter().map(|a| a.format.size()).sum();
        assert_eq!(sizes, STRIDE);
        // The material blend's origin (N12) after the slope origin, and the
        // modern shadows' terms (N18) last, as `shadow_receive.wgsl`'s
        // struct: four matrices and seven vec4s.
        assert_eq!(FRAME_SIZE, 80 + 64 + 64 + 256 + 1024 + 528 + 784 + 80);
        assert_eq!(FRAME_SLOT % 256, 0);
        for constant in [
            "const MAX_LIGHTS: u32 = 32u;",
            "lights: array<vec4<f32>, 64>",
            "floor_texels: array<vec4<f32>, 2>",
            "const DAMAGE_SHIFT: u32 = 24u;",
            "const TEXTURED: u32 = 0x10000000u;",
            "const SKY: u32 = 0x20000000u;",
            "const REBASED: u32 = 0x40000000u;",
            "const FLOOR: u32 = 0x80000000u;",
            "const CORNER_SHIFT: u32 = 28u;",
            "const WORDS: u32 = 25u;",
            "const V_WORD: u32 = 4u;",
        ] {
            assert!(SHADER_TEMPLATE.contains(constant), "{constant}");
        }
        // The fan pass reads the same vertex, frame, draw and fan.
        for constant in [
            "const CORNER_SHIFT: u32 = 28u;",
            "const REBASED: u32 = 0x40000000u;",
            "const FLOOR: u32 = 0x80000000u;",
            "const WORDS: u32 = 25u;",
            "const U_WORD: u32 = 3u;",
            "const V_WORD: u32 = 4u;",
            "const HEIGHT_WORD: u32 = 12u;",
            "const VERTEX_WORD: u32 = 14u;",
            "@compute @workgroup_size(64)",
        ] {
            assert!(FAN_SHADER.contains(constant), "{constant}");
        }
        assert_eq!(FAN_WORKGROUP, 64);
        // The words: the texel pair after the position, the height after
        // the normal and centre, the face word and the vertex word after it.
        assert_eq!((3 + 2 + 3 + 3 + 1, 3 + 2 + 3 + 3 + 2 + 1), (12, 14));
        let fields = |source: &str, name: &str| -> Vec<String> {
            let at = source
                .find(&format!("struct {name} {{"))
                .unwrap_or_else(|| panic!("struct {name}"));
            let end = source[at..].find("\n}").expect("its end");
            let body = &source[at..at + end];
            body.lines()
                .map(str::trim)
                .filter(|line| !line.is_empty() && !line.starts_with("//"))
                .map(str::to_owned)
                .collect()
        };
        for name in ["Frame", "Draw", "Fan"] {
            assert_eq!(
                fields(SHADER_TEMPLATE, name),
                fields(FAN_SHADER, name),
                "{name}"
            );
        }
        assert_eq!(FAN_SIZE, 304);
        assert_eq!(JOB_SIZE, 8);
        // Three rows, the flags and the lights' gate (N04).
        assert_eq!(DRAW_SIZE, 80);
        assert!(SHADER_TEMPLATE.contains("gate: vec4<u32>,"));
        assert_eq!(
            (TEXTURED, SKY, REBASED, FLOOR),
            (0x1000_0000, 0x2000_0000, 0x4000_0000, 0x8000_0000)
        );
        assert_eq!((WORDS, V_WORD), (25, 4));
        for filter in ["nearest", "linear"] {
            let source = shader_source(filter);
            assert!(!source.contains("{{"), "{filter}");
            assert_eq!(source.matches("fn fetch(").count(), 1, "{filter}");
        }
    }

    /// **Every build of the world's shader validates** (the tests' audit,
    /// 2026-12-08: five tests of one shape folded; a shader that fails
    /// draws nothing, silently): the Enhanced source with the street lamps
    /// in, under either light law; the depth prepass's (lane city-gpu: the
    /// position `@invariant` exactly once, `fs_prepass` there); the unlit
    /// build (ADR 0161: `POINT_LIGHTS` false, each of its three fragment
    /// loops behind it); the tight glow (ADR 0171: the falloff's shader with
    /// `GLOW_TIGHT` on); and every path of the variants' cells (a remade
    /// sheet's draw; ground-variety, round five). Then the prepass's and the
    /// unlit build's levers' words. Each text and each assertion names the
    /// test it replaces.
    pub(crate) fn every_shader_of_this_module_validates() {
        use crate::hardware::variety_path::{self as variety, path_of};
        const LIT: &str = "override POINT_LIGHTS: bool = true;";
        const EXACT: &str = "override GLOW_TIGHT: bool = false;";
        let enhanced = |falloff: bool| {
            select_law(&shader_source("enhanced"), falloff)
                .replace("{{MIPS}}", "true")
                .replace("{{LINEAR_LIGHT}}", "true")
                .replace("{{EXPOSURE}}", "1.0")
                .replace("{{SHADING_DEBUG}}", "0u")
        };
        let mut texts: Vec<(String, String)> = Vec::new();
        for falloff in [false, true] {
            let source = enhanced(falloff);
            let lamps = format!("the_enhanced_world_validates_with_the_lamps: {falloff}");
            assert!(source.contains("lamp_light(bumped, p)"), "{lamps}");
            texts.push((lamps, source.clone()));
            let prepass = format!("the_prepass_shader_validates: {falloff}");
            let invariant = invariant_position(&source);
            assert_eq!(invariant.matches("@invariant").count(), 1, "{prepass}");
            assert!(invariant.contains("fn fs_prepass()"), "{prepass}");
            texts.push((prepass, invariant));
            let unlit = format!("the_unlit_shader_validates: {falloff}");
            assert_eq!(source.matches(LIT).count(), 1, "{unlit}");
            assert_eq!(source.matches("!POINT_LIGHTS").count(), 3, "{unlit}");
            texts.push((
                unlit,
                source.replace(LIT, "override POINT_LIGHTS: bool = false;"),
            ));
        }
        let world = enhanced(true);
        assert_eq!(
            world.matches(EXACT).count(),
            1,
            "the_tight_glow_shader_validates"
        );
        texts.push((
            "the_tight_glow_shader_validates".to_owned(),
            world.replace(EXACT, "override GLOW_TIGHT: bool = true;"),
        ));
        let ours = variety::path_line(path_of(std::env::var(variety::PATH_LEVER).ok().as_deref()));
        assert!(
            world.contains(&ours),
            "every_variety_path_validates_on_the_sheets: {ours}"
        );
        for bits in 0..4u32 {
            texts.push((
                format!("every_variety_path_validates_on_the_sheets: path {bits}"),
                world.replace(&ours, &variety::path_line(bits)),
            ));
        }
        for (name, source) in &texts {
            let module = wgpu::naga::front::wgsl::parse_str(source)
                .unwrap_or_else(|e| panic!("{name} parses: {}", e.emit_to_string(source)));
            wgpu::naga::valid::Validator::new(
                wgpu::naga::valid::ValidationFlags::all(),
                wgpu::naga::valid::Capabilities::all(),
            )
            .validate(&module)
            .unwrap_or_else(|e| panic!("{name} validates: {e:?}"));
        }
        assert_eq!(
            prepass_from(None),
            !crate::hardware::ANDROID,
            "the_prepass_shader_validates: on by default (ADR 0156), off on Android (ADR 0223)"
        );
        assert!(prepass_from(Some("")), "the_prepass_shader_validates");
        assert!(prepass_from(Some(" On ")), "the_prepass_shader_validates");
        assert!(prepass_from(Some("1")), "the_prepass_shader_validates");
        assert!(!prepass_from(Some(" Off ")), "the_prepass_shader_validates");
        assert!(!prepass_from(Some("0")), "the_prepass_shader_validates");
        assert!(unlit_from(None), "the_unlit_shader_validates");
        assert!(unlit_from(Some(" On ")), "the_unlit_shader_validates");
        assert!(!unlit_from(Some(" Off ")), "the_unlit_shader_validates");
        assert!(!unlit_from(Some("0")), "the_unlit_shader_validates");
    }

    /// **The glow lever's words** ([`GLOW_LEVER`]): tight unless it says
    /// otherwise (the owner's default, 2026-11-06); `merged` takes metres,
    /// its default for none or nonsense.
    #[test]
    fn the_glow_lever_reads_its_words() {
        assert_eq!(glow_from(None), Glow::Tight);
        assert_eq!(glow_from(Some("")), Glow::Tight);
        assert_eq!(glow_from(Some("nonsense")), Glow::Tight);
        assert_eq!(glow_from(Some(" Exact ")), Glow::Exact);
        assert_eq!(glow_from(Some(" Tight ")), Glow::Tight);
        assert_eq!(
            glow_from(Some("merged")),
            Glow::Merged(GLOW_MERGE_METRES * 100.0)
        );
        assert_eq!(glow_from(Some("merged:20")), Glow::Merged(2000.0));
        assert_eq!(
            glow_from(Some("merged:-3")),
            Glow::Merged(GLOW_MERGE_METRES * 100.0)
        );
    }

    /// **The fires gathered** ([`merged_lights`]): two fires 5 m apart one
    /// light at their strength's middle, their colours summed; a fire 50 m
    /// off, another hue, a box light and the shadowing light kept as they
    /// were, to the bit, in their order.
    #[test]
    fn near_fires_are_gathered_and_the_rest_kept() {
        let fire = |x: f32, s: f32| PointLight {
            position: Vec3::new(x, 100.0, 0.0),
            radius: 20_000.0,
            colour: [0.8 * s, 0.45 * s, 0.16 * s],
            falloff: true,
        };
        let blast = PointLight {
            colour: [1.0, 0.9, 0.5],
            ..fire(200.0, 1.0)
        };
        let boxed = PointLight {
            falloff: false,
            ..fire(300.0, 1.0)
        };
        let lights = [
            fire(0.0, 1.0),
            fire(500.0, 0.5),
            blast,
            fire(5_000.0, 1.0),
            boxed,
            fire(100.0, 1.0),
        ];
        let merged = merged_lights(&lights, Some(Vec3::new(100.0, 100.0, 0.0)), 1_200.0);
        // The first two gathered, at a third of the way (strengths 1 and
        // 0.5); the one at 100 is the shadowing light's and stays alone.
        assert_eq!(merged.len(), 5);
        assert!((merged[0].position.x - 500.0 / 3.0).abs() < 1.0e-3);
        assert!((merged[0].colour[0] - 1.2).abs() < 1.0e-6);
        assert_eq!(merged[1], blast);
        assert_eq!(merged[2], lights[3]);
        assert_eq!(merged[3], boxed);
        assert_eq!(merged[4], lights[5]);
        // Without a shadowing light the one at 100 joins the first.
        assert_eq!(merged_lights(&lights, None, 1_200.0).len(), 4);
        // The groups are the grid's, whatever the list's order: reversed,
        // the same lights at the same places; across a cube's side, apart.
        let mut reversed = lights;
        reversed.reverse();
        let mut places: Vec<f32> =
            merged_lights(&reversed, Some(Vec3::new(100.0, 100.0, 0.0)), 1_200.0)
                .iter()
                .map(|l| l.position.x)
                .collect();
        places.sort_by(f32::total_cmp);
        let mut expected: Vec<f32> = merged.iter().map(|l| l.position.x).collect();
        expected.sort_by(f32::total_cmp);
        assert_eq!(places.len(), expected.len());
        assert!(
            places
                .iter()
                .zip(&expected)
                .all(|(a, b)| (a - b).abs() < 1.0e-3)
        );
        assert_eq!(
            merged_lights(&[fire(1_150.0, 1.0), fire(1_250.0, 1.0)], None, 1_200.0).len(),
            2
        );
    }

    /// **A draw is unlit only where no light can add** (ADR 0161): no light
    /// this frame whatever the gate; else the gate on with no light marked,
    /// and no ordinary draw holding the floor; the floor's offset pieces and
    /// the horizons take no unlit build.
    #[test]
    fn a_draw_is_unlit_only_where_no_light_can_add() {
        assert!(unlit_draw([0; 4], 0, true));
        assert!(unlit_draw([5, 1, 1, 0], 0, true));
        assert!(!unlit_draw([0; 4], 3, false));
        assert!(!unlit_draw([1, 1, 0, 0], 3, false));
        assert!(unlit_draw([0, 1, 0, 0], 3, true));
        assert!(unlit_draw([0, 1, 1, 0], 3, false));
        assert!(!unlit_draw([0, 1, 1, 0], 3, true));
        assert_eq!(unlit_slot(false, 2, pipeline_slot(false, false)), Some(0));
        assert_eq!(unlit_slot(false, 1, pipeline_slot(true, false)), Some(1));
        assert_eq!(unlit_slot(true, 1, pipeline_slot(false, false)), Some(0));
        assert_eq!(unlit_slot(true, 3, pipeline_slot(true, false)), Some(5));
        assert_eq!(unlit_slot(true, 2, pipeline_slot(false, true)), None);
        assert_eq!(unlit_slot(false, 2, pipeline_slot(true, true)), None);
        assert_eq!(unlit_slot(true, 1, HORIZON_SLOT), None);
        // A piece's faces from its indices: faces 1 and 2 add none; index 6
        // is face 3's.
        let first_index = [0, 6, 6, 6, 12, 18];
        assert_eq!(piece_faces(&first_index, &(0..6)), 0..1);
        assert_eq!(piece_faces(&first_index, &(6..12)), 3..4);
        assert_eq!(piece_faces(&first_index, &(6..18)), 3..5);
        assert_eq!(piece_faces(&first_index, &(12..18)), 4..5);
    }

    /// **The flat term is the stage's to the bit**, so the 8.8 truncation
    /// lands where the stage's does.
    #[test]
    fn the_flat_term_is_the_stages() {
        let lighting = Lighting::default();
        for normal in [
            Vec3::new(0.0, 1.0, 0.0),
            Vec3::new(0.3, -0.2, 0.9),
            Vec3::new(-5.0, 2.0, 0.5),
        ] {
            let light = lighting.sun_direction();
            let unit = normal.normalised();
            let lambert = (-unit.dot(light)).abs();
            let stage =
                lighting.ambient + (1.0 - lighting.ambient) * lambert * lighting.directional;
            assert_eq!(flat_term(&lighting, normal).to_bits(), stage.to_bits());
        }
    }

    /// **A triangle's map gives the texels its corners carry, and the plane's
    /// in between**: from the first corner, the change to each other corner
    /// is that corner's texels less the first's, and a point of the plane
    /// takes the affine blend; the ray matrix undoes the projection.
    #[test]
    fn a_triangles_map_carries_its_texels_across_its_plane() {
        let corners = [
            [1_000.0, 20.0, -3.0],
            [1_400.0, 20.0, 97.0],
            [1_000.0, 320.0, -3.0],
        ];
        let texels = [[0.5, 2.0], [4.5, 1.0], [0.5, 8.0]];
        let [normal, map_u, map_v] = triangle_map(corners, texels);
        let length = normal.iter().map(|n| n * n).sum::<f32>().sqrt();
        assert!((length - 1.0).abs() < 1e-6);
        let at = |p: [f64; 3]| -> [f64; 2] {
            let d: [f64; 3] = std::array::from_fn(|i| p[i] - corners[0][i]);
            let dot = |m: [f32; 3]| (0..3).map(|i| f64::from(m[i]) * d[i]).sum::<f64>();
            [texels[0][0] + dot(map_u), texels[0][1] + dot(map_v)]
        };
        for (corner, expected) in corners.iter().zip(texels) {
            let got = at(*corner);
            assert!((got[0] - expected[0]).abs() < 1e-5, "{got:?}");
            assert!((got[1] - expected[1]).abs() < 1e-5, "{got:?}");
        }
        // Half along the first edge and a quarter along the second: the
        // blend.
        let p: [f64; 3] = std::array::from_fn(|i| {
            corners[0][i]
                + 0.5 * (corners[1][i] - corners[0][i])
                + 0.25 * (corners[2][i] - corners[0][i])
        });
        let got = at(p);
        assert!((got[0] - 2.5).abs() < 1e-5, "{got:?}");
        assert!((got[1] - 3.0).abs() < 1e-5, "{got:?}");
        // No area, no change.
        assert_eq!(triangle_map([corners[0]; 3], texels), [[0.0; 3]; 3]);
        // The ray matrix undoes the projection about the eye.
        let projection = mercs_render::math::Mat4::perspective(1.0, 1.6, 100.0, 4_000_000.0);
        let ray = inverse(projection.0).expect("invertible");
        let point = [30.0f32, -12.0, -5_000.0];
        let clip = projection.transform_point(Vec3::new(point[0], point[1], point[2]));
        let ndc = [
            f64::from(clip[0] / clip[3]),
            f64::from(clip[1] / clip[3]),
            1.0,
            1.0,
        ];
        let back: [f64; 4] = std::array::from_fn(|r| (0..4).map(|c| ray[r * 4 + c] * ndc[c]).sum());
        let direction = [back[0] / back[3], back[1] / back[3], back[2] / back[3]];
        let scale = f64::from(point[2]) / direction[2];
        for axis in 0..3 {
            let error = (direction[axis] * scale - f64::from(point[axis])).abs();
            assert!(error < 1e-2, "{axis}: {error}");
        }
    }

    /// Faces fan from corner 0, in the chunk's own coordinates, and runs
    /// break where the way they draw does and nowhere else; an unmarked face
    /// adds no indices and joins the open run.
    #[test]
    fn faces_fan_in_their_chunk_and_runs_follow_the_image() {
        let images = [image(), image()];
        let faces = [
            quad([100_000.0, 0.0, -300_000.0], Some(0)),
            quad([100_010.0, 0.0, -300_000.0], Some(0)),
            quad([100_020.0, 0.0, -300_000.0], None),
            quad([100_030.0, 0.0, -300_000.0], Some(1)),
            quad([100_040.0, 0.0, -300_000.0], Some(1)),
        ];
        let chunks = [Chunk {
            faces: 0..5,
            origin: [100_000.0, 0.0, -300_000.0],
        }];
        let drawn = [true, true, true, false, true];
        let built = build(&upload(&faces, &images, &chunks, &drawn, None));
        assert_eq!(built.faces, 4);
        assert_eq!(built.vertices.len(), 16);
        assert_eq!(&built.indices[..6], &[1, 2, 0, 2, 3, 0]);
        assert_eq!(built.vertices[0].position, [0.0, 0.0, 0.0]);
        assert_eq!(built.vertices[4].position, [10.0, 0.0, 0.0]);
        // Each corner names its face's first corner and the count.
        assert_eq!(built.vertices[5].face, 4 | 4 << CORNER_SHIFT);
        assert_eq!(built.first_index, vec![0, 6, 12, 18, 18, 24]);
        let run = |faces: Range<u32>, image: Option<u32>| Run {
            faces,
            image,
            alpha: false,
            sky: false,
            offset: false,
            horizon: false,
            mesh: None,
        };
        // Face 3 is not drawn here, so it joins the flat run before it.
        assert_eq!(
            built.runs,
            vec![run(0..2, Some(0)), run(2..4, None), run(4..5, Some(1))]
        );
        // Normalised over the face: an image eight texels wide, mode zero.
        assert_eq!(built.vertices[2].uv, [8.0 / 7.0, 8.0 / 7.0]);
        assert_eq!(built.vertices[8].word & TEXTURED, 0);
        assert_eq!(built.vertices[0].word & TEXTURED, TEXTURED);
        assert_eq!(built.vertices[0].word & 0xFF_FFFF, 0x32_64C8);
        // A run of faces is one draw a run of images it crosses.
        let piece = |image: Option<u32>, indices: Range<u32>| Piece {
            image,
            indices,
            instance: 7,
            pipeline: 0,
            unlit: false,
        };
        assert_eq!(
            pieces(&built.runs, &built.first_index, 1..5, 7, true),
            vec![
                piece(Some(0), 6..12),
                piece(None, 12..18),
                piece(Some(1), 18..24)
            ]
        );
        assert_eq!(
            pieces(&built.runs, &built.first_index, 3..4, 0, true),
            Vec::new()
        );
        assert_eq!(
            pieces(&built.runs, &built.first_index, 9..12, 0, true),
            Vec::new()
        );
    }

    /// A world of quads, triangles and faces that add nothing (unmarked,
    /// degenerate, outside any chunk), for the measuring tests.
    fn mixed_world() -> (Vec<Face>, Vec<Chunk>, Vec<bool>) {
        let mut faces: Vec<Face> = (0..12)
            .map(|k| quad([1_000.0 + 20.0 * k as f32, 0.0, -500.0], Some(k % 2)))
            .collect();
        faces[3].corners = 3;
        faces[5].corners = 2;
        faces[7].corners = 5;
        faces[7].positions[4] = Vec3::new(1_145.0, 5.0, -500.0);
        let chunks = vec![
            Chunk {
                faces: 0..6,
                origin: [1_000.0, 0.0, -500.0],
            },
            Chunk {
                faces: 6..10,
                origin: [1_120.0, 0.0, -500.0],
            },
        ];
        let drawn = vec![
            true, true, false, true, true, true, true, true, true, true, true, true,
        ];
        (faces, chunks, drawn)
    }

    /// **The meshes are counted as they are built** (H2): what [`measure`]
    /// counts is what [`build`] makes, and the vectors are reserved once,
    /// so a world never grows its vertices by doubling.
    #[test]
    fn the_meshes_are_counted_as_they_are_built() {
        let images = [image(), image()];
        let (faces, chunks, drawn) = mixed_world();
        let upload = upload(&faces, &images, &chunks, &drawn, Some(6));
        let measured = measure(&upload);
        // Faces 2 (unmarked), 5 (two corners), 10 and 11 (no chunk) add
        // nothing: six quads, a triangle and a pentagon.
        assert_eq!(
            measured,
            Measured {
                faces: 8,
                vertices: 6 * 4 + 3 + 5,
                indices: 6 * 6 + 3 + 9,
                mesh_faces: 0,
            }
        );
        let built = build(&upload);
        assert_eq!(
            (built.faces, built.vertices.len(), built.indices.len()),
            (measured.faces, measured.vertices, measured.indices)
        );
        assert_eq!(built.vertices.capacity(), measured.vertices);
        assert_eq!(built.indices.capacity(), measured.indices);
        let empty = Upload {
            sheets: &[],
            sheet_bands: &[],
            sheet_cover: None,
            sheet_roads: &[],
            morph_target: None,
            smooth_normals: None,
            faces: &[],
            chunks: &[],
            drawn: &[],
            ..upload
        };
        assert_eq!(measure(&empty), Measured::default());
    }

    /// The bytes a vertex takes in the buffer are the attributes' own, in
    /// their order: every field lands at its attribute's offset.
    #[test]
    fn a_vertex_is_encoded_at_its_attributes_offsets() {
        let vertex = Vertex {
            position: [1.0, 2.0, 3.0],
            uv: [4.0, 5.0],
            normal: [6.0, 7.0, 8.0],
            centre: [9.0, 10.0, 11.0],
            light_height: [12.0, 13.0],
            face: 14,
            word: 15,
            plane: [16.0, 17.0, 18.0],
            map_u: [19.0, 20.0, 21.0],
            map_v: [22.0, 23.0, 24.0],
            fan: 25,
        };
        let mut bytes = [0u8; STRIDE as usize];
        encode_vertex(&vertex, &mut bytes);
        let word = |at: u64| <[u8; 4]>::try_from(&bytes[at as usize..at as usize + 4]).unwrap();
        for (k, attribute) in ATTRIBUTES.iter().enumerate() {
            let at = attribute.offset;
            let first = match k {
                5 | 6 | 10 => u32::from_le_bytes(word(at)) as f32,
                _ => f32::from_le_bytes(word(at)),
            };
            let expected = [1.0, 4.0, 6.0, 9.0, 12.0, 14.0, 15.0, 16.0, 19.0, 22.0, 25.0][k];
            assert_eq!(first, expected, "attribute {k} at {at}");
        }
        assert_eq!(f32::from_le_bytes(word(4 * 24 - 4)), 24.0);
    }

    /// **A world past the device's limits is refused before it is built**
    /// (H2, the VR abort): under limits forced low, the refusal says what
    /// the world would have taken and that nothing was built, and this
    /// thread never built its meshes. Under the device's own limits the
    /// same world is built, once (the control).
    #[test]
    fn a_world_past_a_low_limit_is_refused_by_its_measure() {
        let images = [image(), image()];
        let (faces, chunks, drawn) = mixed_world();
        let upload = upload(&faces, &images, &chunks, &drawn, None);
        let measured = measure(&upload);
        let low = wgpu::Limits {
            max_buffer_size: measured.vertex_bytes() - 4,
            ..wgpu::Limits::default()
        };
        let reason = measured
            .refused_by(&low)
            .expect("refused under the low limit");
        assert!(reason.contains("nothing was built"), "{reason}");
        let storage = wgpu::Limits {
            max_storage_buffer_binding_size: measured.vertex_bytes() as u32 - 4,
            ..wgpu::Limits::default()
        };
        assert!(measured.refused_by(&storage).is_some());
        let indices = wgpu::Limits {
            max_buffer_size: measured.index_bytes() - 4,
            ..wgpu::Limits::default()
        };
        assert!(measured.refused_by(&indices).is_some());
        assert_eq!(measured.refused_by(&wgpu::Limits::default()), None);
        // A storage binding of wgpu's defaults holds 1.34 M of these
        // vertices; W4's remade sig2scn1 has about 4.56 M (456 MB): refused
        // at its measure, as on the VR device before H2.
        let remade = Measured {
            faces: 1_590_000,
            vertices: 4_560_000,
            indices: 3 * 1_590_000,
            mesh_faces: 0,
        };
        assert!(remade.refused_by(&wgpu::Limits::default()).is_some());
    }

    /// **`upload_world` refuses a world over a forced-low limit before
    /// allocating for it** (H2's acceptance): the device holds no world, and
    /// this thread built no meshes. The control: the same world under the
    /// device's own limits is built, once, and held.
    #[test]
    #[ignore = "needs a GPU or a fallback adapter"]
    fn upload_world_refuses_a_world_past_a_forced_low_limit_before_building_it() {
        let _watchdog =
            watchdog("upload_world_refuses_a_world_past_a_forced_low_limit_before_building_it");
        let mut device = Hardware::headless(64, 64).expect("an adapter");
        let images = [image(), image()];
        device.upload_images(&images);
        let (faces, chunks, drawn) = mixed_world();
        let upload = upload(&faces, &images, &chunks, &drawn, None);
        let measured = measure(&upload);
        let low = wgpu::Limits {
            max_buffer_size: measured.vertex_bytes() / 2,
            ..device.gpu.device.limits()
        };
        let builds = || BUILDS.with(std::cell::Cell::get);
        let before = builds();
        let refused = device.upload_world_within(&upload, &low);
        let reason = refused.expect_err("refused under the forced-low limit");
        assert!(reason.contains("nothing was built"), "{reason}");
        assert_eq!(builds(), before, "a refused world is never built");
        assert!(!device.holds_world_meshes());
        assert_eq!(device.upload_world(&upload), Ok(measured.faces));
        assert_eq!(builds(), before + 1, "the control is built once");
        assert!(device.holds_world_meshes());
    }

    /// **The modes follow the stage's choice**: a translucent image keys and
    /// is rebased, `u` over the width and `v` as authored with the height
    /// beside it; the sky channel takes the less-one law whatever its image,
    /// and keys only in a pass that keys it; the floor keeps its own texels
    /// and draws through the offset's pipeline.
    #[test]
    fn the_modes_follow_the_stages_choice() {
        let opaque = image();
        let keyed = Texture {
            mode_word: 2,
            ..image()
        };
        let images = [opaque, keyed];
        let mut translucent = quad([0.0, 0.0, -50.0], Some(1));
        translucent.texels[..4].copy_from_slice(&[
            [4.0, 3.0],
            [12.0, 3.0],
            [12.0, 9.0],
            [4.0, 9.0],
        ]);
        let mut sky = quad([20.0, 0.0, -50.0], Some(1));
        sky.channel = ANIMATED_SKY_CHANNEL;
        let mut floor = quad([40.0, 0.0, -50.0], Some(0));
        floor.texels_normalised = true;
        floor.depth_offset_steps = 1.0;
        floor.texels[..4].copy_from_slice(&[[0.5, 0.5]; 4]);
        let faces = [translucent, sky, floor];
        let chunks = [Chunk {
            faces: 0..3,
            origin: [0.0; 3],
        }];
        let built = build(&upload(&faces, &images, &chunks, &[true; 3], Some(2)));
        let v = &built.vertices;
        assert_eq!(v[1].uv, [12.0 / 8.0, 3.0]);
        assert_eq!(v[1].light_height[1], 8.0);
        assert_eq!(v[1].word & (REBASED | SKY | FLOOR), REBASED);
        assert_eq!(v[6].uv, [8.0 / 7.0, 8.0 / 7.0]);
        assert_eq!(v[6].word & (REBASED | SKY | FLOOR), SKY);
        assert_eq!(v[10].uv, [0.5, 0.5]);
        assert_eq!(v[10].word & (REBASED | SKY | FLOOR), FLOOR);
        assert_eq!(built.offset_steps, 1.0);
        let slots = |sky_keyed: bool| -> Vec<usize> {
            pieces(&built.runs, &built.first_index, 0..3, 0, sky_keyed)
                .iter()
                .map(|piece| piece.pipeline)
                .collect()
        };
        assert_eq!(slots(true), vec![1, 1, 2]);
        assert_eq!(slots(false), vec![1, 0, 2]);
    }

    #[test]
    fn only_the_identity_is_unturned() {
        let identity = [
            [1.0, 0.0, 0.0, 5.0e5],
            [0.0, 1.0, 0.0, -3.0],
            [0.0, 0.0, 1.0, 7.0],
        ];
        assert!(is_unturned(&identity));
        let mut turned = identity;
        turned[0][2] = 1.0e-7;
        assert!(!is_unturned(&turned));
    }

    /// **Lane sheet-batch: a draw's word searched for is the word found by
    /// asking every range**: the sheets' ranges as a world hands them over
    /// (three levels a placement, the horizons' after them, some empty),
    /// put in order, at every face; ranges that meet are left to be asked
    /// one by one.
    #[test]
    fn a_sheets_word_searched_is_the_word_asked() {
        // Placements' ranges in the list's order, a gap of ordinary faces
        // between some, an empty level among them; then the horizons'.
        let mut sheets: Vec<(Range<u32>, u32)> = Vec::new();
        let mut at = 100u32;
        for placement in 0..40u32 {
            for level in 0..3u32 {
                let len = if placement % 7 == 3 && level == 2 {
                    0
                } else {
                    30 >> level
                };
                sheets.push((at..at + len, 1 | placement << 8));
                at += len;
            }
            at += placement % 3;
        }
        let end = at + 20;
        let horizons: Vec<(Range<u32>, u32)> = (0..5)
            .map(|k| (end + 10 * k..end + 10 * k + 10, HORIZON_WORD))
            .collect();
        // The horizons first: out of order as they come.
        let given: Vec<(Range<u32>, u32)> = horizons.iter().chain(&sheets).cloned().collect();
        let (ordered, in_order) = sheets_ordered(given.clone());
        assert!(in_order);
        assert_eq!(ordered.len(), given.len());
        for face in 0..end + 80 {
            assert_eq!(
                sheet_word(&ordered, true, face),
                sheet_word(&given, false, face),
                "face {face}"
            );
        }
        assert_eq!(sheet_word(&ordered, true, 100), 1);
        assert_eq!(sheet_word(&ordered, true, 99), 0);
        assert_eq!(sheet_word(&ordered, true, end), HORIZON_WORD);
        assert_eq!(sheet_word(&[], true, 5), 0);
        // Two ranges that meet: not in order, each asked as before.
        let meeting = vec![(10..20, 1u32), (15..30, 2)];
        let (kept, in_order) = sheets_ordered(meeting.clone());
        assert!(!in_order);
        assert_eq!(kept, meeting);
        assert_eq!(sheet_word(&kept, in_order, 17), 1);
    }

    /// A checker of two colours, sixteen texels a side, the second at
    /// `alpha`; mode 2 when it keys.
    fn checker(a: [u8; 3], b: [u8; 3], alpha: u8) -> Texture {
        let texels = (0..256)
            .map(|i| {
                if (i % 16 + i / 16) % 2 == 0 {
                    [a[0], a[1], a[2], 255]
                } else {
                    [b[0], b[1], b[2], alpha]
                }
            })
            .collect();
        Texture {
            width: 16,
            height: 16,
            mode_word: if alpha == 255 { 0 } else { 2 },
            texels,
        }
    }

    /// A face turned to face `eye`, by reversing its corners if it is not.
    fn facing(mut face: Face, eye: Vec3) -> Face {
        let n = face.corners;
        if face
            .normal()
            .expect("a face")
            .dot(face.positions[0].minus(eye))
            .is_sign_positive()
        {
            face.positions[..n].reverse();
            face.texels[..n].reverse();
        }
        face
    }

    /// One face drawn through the stage and through the resident path under
    /// the nearest fetch, unlit and unfogged, from `eye` along `forward`,
    /// the device with `fan`'s triangles: the two frames' colours, the
    /// background red.
    #[test]
    #[ignore = "needs a GPU or a fallback adapter"]
    fn authored_rgb_matches_the_cpu_stage() {
        let _watchdog = watchdog("authored_rgb_matches_the_cpu_stage");
        let eye = band_eye();
        let face = band(eye);
        let images = [checker([240; 3], [160; 3], 255)];
        for record in [
            "mission=test amb=10,10,10 wa=35,35,55,D,-1,-1,0 wb=0,0,30,D,1,1,0",
            "mission=test amb=50,50,20 wa=255,255,200,D,-1,-1,-1 wb=100,100,50,D,1,-1,1",
        ] {
            let parameters = mercs_formats::skygnd::parse(record.as_bytes());
            let scene = mercs_app::environment::lighting_for(&parameters, "test");
            let (cpu, gpu) = both_ways_lit(
                face,
                &images,
                eye,
                Vec3::new(0., 0., -1.),
                (480, 270),
                WorldFan::Original,
                Lighting {
                    scene: Some(scene),
                    ..Lighting::default()
                },
            );
            let covered = cpu.iter().filter(|p| p[..3] != [255, 0, 0]).count();
            let differ = cpu
                .iter()
                .zip(&gpu)
                .filter(|(a, b)| a[..3] != b[..3])
                .count();
            assert!(covered > 5000);
            assert!(
                differ * 200 < covered,
                "{differ}/{covered} RGB pixels differ"
            );
            assert!(
                cpu.iter().any(|p| p[..3] != [255, 0, 0] && p[0] != p[2]),
                "authored colour must reach pixels"
            );
        }
    }

    fn both_ways(
        face: Face,
        images: &[Texture],
        eye: Vec3,
        forward: Vec3,
        size: (u32, u32),
        fan: WorldFan,
    ) -> (Vec<[u8; 4]>, Vec<[u8; 4]>) {
        both_ways_lit(
            face,
            images,
            eye,
            forward,
            size,
            fan,
            Lighting {
                ambient: 1.0,
                ..Lighting::default()
            },
        )
    }

    fn both_ways_lit(
        face: Face,
        images: &[Texture],
        eye: Vec3,
        forward: Vec3,
        size: (u32, u32),
        fan: WorldFan,
        lighting: Lighting<'_>,
    ) -> (Vec<[u8; 4]>, Vec<[u8; 4]>) {
        use super::super::TextureFilter;
        use mercs_render::device::Device;
        use mercs_render::math::Mat4;
        use mercs_render::raster::{DrawStats, Reach};
        use mercs_render::submit::Stage;
        let projection = Mat4::perspective(1.0, size.0 as f32 / size.1 as f32, 100.0, 4_000_000.0);
        let up = Vec3::new(0.0, 1.0, 0.0);
        let mut device = Hardware::headless_filtered(size.0, size.1, TextureFilter::Nearest)
            .expect("an adapter");
        device.upload_images(images);
        assert_eq!(device.begin_frame([255, 0, 0, 255]), Ok(true));
        let mvp = projection.multiply(Mat4::look_along(eye, forward, up));
        Stage::new(&mut device, size).faces(
            &mut DrawStats::default(),
            mvp,
            &[face],
            lighting,
            images,
            SkyAnimation::STILL,
            Reach {
                far: f32::INFINITY,
                fog: None,
                eye: Some(eye),
            },
        );
        device.frame_boundary();
        let stage = device.read_back().expect("a read-back").colour;
        let origin = [f64::from(eye.x), f64::from(eye.y), f64::from(eye.z)];
        let chunks = [Chunk {
            faces: 0..1,
            origin,
        }];
        device
            .upload_world(&Upload {
                sheets: &[],
                sheet_bands: &[],
                sheet_cover: None,
                sheet_roads: &[],
                morph_target: None,
                smooth_normals: None,
                fan,
                ..upload(&[face], images, &chunks, &[true], None)
            })
            .expect("held");
        assert_eq!(device.begin_frame([255, 0, 0, 255]), Ok(true));
        let identity = std::array::from_fn(|r| {
            let mut row = [0.0f32; 4];
            row[r] = 1.0;
            row
        });
        assert!(device.draw_world(
            &ResidentWorldFrame {
                view_projection: projection.multiply(Mat4::look_along(
                    Vec3::new(0.0, 0.0, 0.0),
                    forward,
                    up,
                )),
                eye,
                lighting,
                fog: None,
                far: f32::INFINITY,
                backface: true,
                sky: SkyAnimation::STILL,
                floor_texels: None,
            },
            &[ResidentWorldDraw {
                morph: 0.0,
                faces: 0..1,
                rows: identity,
            }],
        ));
        device.frame_boundary();
        (stage, device.read_back().expect("a read-back").colour)
    }

    /// **A face whose texels are not one affine map follows where it is
    /// cut**: a trapezoid of a dome's band with a rectangle of texels, as
    /// 6 of the backdrop's 19 faces are on most maps. Wholly in the frame,
    /// the stage's fan and the device's are the same two triangles. Cut by
    /// the frame's edge, the stage fans the polygon the cut leaves, from
    /// another corner, so its texels inside the face move with the cut, as
    /// the original's plugin's do (it clips to the frame and fans from the
    /// first corner, `docs/formats/render-vertex.md`); the device reruns
    /// that clip for such a face and follows. Before it did, 8,656 of the
    /// 31,136 pixels of the cut case differed; the face's own two triangles
    /// are what the device draws for an affine face, and a cut one.
    #[test]
    #[ignore = "needs a GPU or a fallback adapter"]
    fn a_face_whose_texels_are_not_affine_follows_its_cut() {
        let _watchdog = watchdog("a_face_whose_texels_are_not_affine_follows_its_cut");
        let size = (480u32, 270u32);
        let eye = band_eye();
        let face = band(eye);
        let images = [checker([250, 250, 250], [10, 10, 10], 255)];
        let differing = |forward: Vec3| -> (usize, usize) {
            let (stage, device) = both_ways(
                face,
                &images,
                eye,
                forward.normalised(),
                size,
                WorldFan::Original,
            );
            let covered = stage.iter().filter(|c| c[..3] != [255, 0, 0]).count();
            let differ = stage
                .iter()
                .zip(&device)
                .filter(|(a, b)| a[..3] != b[..3])
                .count();
            (covered, differ)
        };
        // Wholly in the frame, looking straight at it.
        let (covered, inside) = differing(Vec3::new(0.0, 0.0, -1.0));
        // Turned until the frame's left edge cuts it.
        let (cut_covered, cut) = differing(Vec3::new(0.55, 0.0, -1.0));
        println!(
            "in the frame: {inside} of {covered} pixels differ; cut by its edge: {cut} of {cut_covered}"
        );
        assert!(covered > 5_000 && cut_covered > 5_000);
        assert!(inside * 200 < covered, "{inside} of {covered}");
        assert!(cut * 200 < cut_covered, "{cut} of {cut_covered}");
    }

    /// The eye the band of a dome is seen from.
    fn band_eye() -> Vec3 {
        Vec3::new(250_000.0, 120.0, -180_000.0)
    }

    /// **A trapezoid of a dome's band with a rectangle of texels**, as 6 of
    /// the backdrop's 19 faces are on most maps, 1.4 million units out
    /// from `eye`, forty degrees across, facing it: a face whose texels are
    /// not one affine map of its corners.
    fn band(eye: Vec3) -> Face {
        let radius = 1_400_000.0f64;
        let around = |degrees: f64, reach: f64, up: f64| -> Vec3 {
            let (s, c) = degrees.to_radians().sin_cos();
            Vec3::new(
                (f64::from(eye.x) + radius * reach * s) as f32,
                (f64::from(eye.y) + radius * up) as f32,
                (f64::from(eye.z) - radius * reach * c) as f32,
            )
        };
        let mut face = Face::triangle(
            [
                around(-20.0, 1.0, -0.1),
                around(20.0, 1.0, -0.1),
                around(20.0, 0.6, 0.25),
            ],
            [255, 255, 255],
        );
        face.positions[3] = around(-20.0, 0.6, 0.25);
        face.corners = 4;
        face.texels[..4].copy_from_slice(&[[0.0, 16.0], [32.0, 16.0], [32.0, 0.0], [0.0, 0.0]]);
        face.image = Some(0);
        face.channel = 0x16C;
        facing(face, eye)
    }

    /// **Under the faces, a cut face's texels stay put; under the
    /// original's fan, they move with the cut** (ADR 0045's departure, the
    /// owner's answer 2 of wave 1). The band seen with the frame's left edge
    /// across it, and the same view in a frame twice as wide with the same
    /// height and vertical field, which shows every ray of the narrow frame
    /// half the narrow width to the right, and leaves the face uncut. Under
    /// the faces the two agree pixel for pixel but for edges; under the
    /// original's fan the narrow frame re-fans the cut polygon from another
    /// corner and they do not, as the stage's do not.
    #[test]
    #[ignore = "needs a GPU or a fallback adapter"]
    fn under_the_faces_a_cut_faces_texels_stay_put() {
        let _watchdog = watchdog("under_the_faces_a_cut_faces_texels_stay_put");
        let eye = band_eye();
        let face = band(eye);
        let images = [checker([250, 250, 250], [10, 10, 10], 255)];
        let forward = Vec3::new(0.55, 0.0, -1.0).normalised();
        let (narrow, wide) = ((480u32, 270u32), (960u32, 270u32));
        let moved = |fan: WorldFan| -> (usize, usize, usize) {
            let (stage, cut) = both_ways(face, &images, eye, forward, narrow, fan);
            let (_, whole) = both_ways(face, &images, eye, forward, wide, fan);
            let (mut covered, mut differ, mut stage_differ) = (0, 0, 0);
            for y in 0..narrow.1 {
                for x in 0..narrow.0 {
                    let a = cut[(y * narrow.0 + x) as usize];
                    let b = whole[(y * wide.0 + x + narrow.0 / 2) as usize];
                    if a[..3] == [255, 0, 0] {
                        continue;
                    }
                    covered += 1;
                    differ += usize::from(a[..3] != b[..3]);
                    let s = stage[(y * narrow.0 + x) as usize];
                    stage_differ += usize::from(s[..3] != a[..3]);
                }
            }
            (covered, differ, stage_differ)
        };
        let (covered, faces, faces_from_stage) = moved(WorldFan::Faces);
        let (original_covered, original, original_from_stage) = moved(WorldFan::Original);
        println!(
            "cut against uncut: the faces {faces} of {covered} pixels differ ({faces_from_stage} from the stage's), the original's fan {original} of {original_covered} ({original_from_stage} from the stage's)"
        );
        assert!(covered > 5_000 && original_covered > 5_000);
        // The control: the original's fan moves the texels, as the stage's.
        assert!(
            original * 10 > original_covered,
            "{original} of {original_covered}"
        );
        assert!(original_from_stage * 200 < original_covered);
        // The departure: the faces' own triangles do not.
        assert!(faces * 200 < covered, "{faces} of {covered}");
        assert!(
            faces_from_stage * 10 > covered,
            "{faces_from_stage} of {covered}"
        );
    }

    /// **A face the near plane cuts a million units out, against the
    /// truth**: a triangle of the backdrop's size wrapping round the eye,
    /// seen at the frame's left edge, drawn through the stage and through
    /// the resident path under the nearest fetch, and each pixel's texel
    /// compared with the one an `f64` ray through the pixel's centre meets.
    /// Prints how many pixels of each are wrong, and where.
    #[test]
    #[ignore = "needs a GPU or a fallback adapter; an instrument"]
    fn a_face_the_near_plane_cuts_far_out() {
        let _watchdog = watchdog("a_face_the_near_plane_cuts_far_out");
        use super::super::TextureFilter;
        use mercs_render::math::Mat4;
        use mercs_render::raster::{DrawStats, Reach};
        use mercs_render::submit::Stage;
        let (width, height) = (960u32, 540u32);
        let eye = Vec3::new(250_000.0, 120.0, -180_000.0);
        let forward = Vec3::new(0.0, 0.0, -1.0);
        let fov = 1.0f32;
        let aspect = width as f32 / height as f32;
        let radius = 1_400_000.0f64;
        let around = |degrees: f64, up: f64| -> Vec3 {
            let (s, c) = degrees.to_radians().sin_cos();
            Vec3::new(
                (f64::from(eye.x) - radius * s) as f32,
                (f64::from(eye.y) + radius * up) as f32,
                (f64::from(eye.z) - radius * c) as f32,
            )
        };
        let mut face = Face::triangle(
            [around(30.0, -0.15), around(120.0, -0.15), around(75.0, 0.3)],
            [255, 255, 255],
        );
        face.texels[..3].copy_from_slice(&[[0.0, 0.0], [64.0, 0.0], [32.0, 40.0]]);
        face.image = Some(0);
        face.channel = 0x16C;
        let face = facing(face, eye);
        let image = checker([250, 250, 250], [10, 10, 10], 255);
        let images = vec![image];
        let projection = Mat4::perspective(fov, aspect, 100.0, 4_000_000.0);
        let up = Vec3::new(0.0, 1.0, 0.0);
        let lighting = Lighting {
            ambient: 1.0,
            ..Lighting::default()
        };
        let reach = Reach {
            far: f32::INFINITY,
            fog: None,
            eye: Some(eye),
        };
        let mut device =
            Hardware::headless_filtered(width, height, TextureFilter::Nearest).expect("an adapter");
        device.upload_images(&images);
        let stage_frame = {
            use mercs_render::device::Device;
            assert_eq!(device.begin_frame([255, 0, 0, 255]), Ok(true));
            let mvp = projection.multiply(Mat4::look_along(eye, forward, up));
            let mut stats = DrawStats::default();
            Stage::new(&mut device, (width, height)).faces(
                &mut stats,
                mvp,
                &[face],
                lighting,
                &images,
                SkyAnimation::STILL,
                reach,
            );
            assert_eq!(stats.clipped_near_plane, 1, "the near plane cuts it");
            device.frame_boundary();
            device.read_back().expect("a read-back")
        };
        let origin = [
            f64::from(eye.x),
            f64::from(eye.y),
            f64::from(eye.z) - radius,
        ];
        let chunks = [Chunk {
            faces: 0..1,
            origin,
        }];
        device
            .upload_world(&upload(&[face], &images, &chunks, &[true], None))
            .expect("held");
        let world_frame = {
            use mercs_render::device::Device;
            assert_eq!(device.begin_frame([255, 0, 0, 255]), Ok(true));
            let frame = ResidentWorldFrame {
                view_projection: projection.multiply(Mat4::look_along(
                    Vec3::new(0.0, 0.0, 0.0),
                    forward,
                    up,
                )),
                eye,
                lighting,
                fog: None,
                far: f32::INFINITY,
                backface: true,
                sky: SkyAnimation::STILL,
                floor_texels: None,
            };
            let e = [f64::from(eye.x), f64::from(eye.y), f64::from(eye.z)];
            let rows = std::array::from_fn(|r| {
                let mut row = [0.0f32; 4];
                row[r] = 1.0;
                row[3] = (origin[r] - e[r]) as f32;
                row
            });
            assert!(device.draw_world(
                &frame,
                &[ResidentWorldDraw {
                    morph: 0.0,
                    faces: 0..1,
                    rows
                }]
            ));
            device.frame_boundary();
            device.read_back().expect("a read-back")
        };
        // The truth: each pixel centre's ray, in `f64`, met with the
        // triangle; its texel by the stage's normalisation and fetch.
        let corners: Vec<[f64; 3]> = face.positions[..3]
            .iter()
            .map(|p| {
                [
                    f64::from(p.x) - f64::from(eye.x),
                    f64::from(p.y) - f64::from(eye.y),
                    f64::from(p.z) - f64::from(eye.z),
                ]
            })
            .collect();
        let sub = |a: [f64; 3], b: [f64; 3]| [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
        let dot = |a: [f64; 3], b: [f64; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
        let cross = |a: [f64; 3], b: [f64; 3]| {
            [
                a[1] * b[2] - a[2] * b[1],
                a[2] * b[0] - a[0] * b[2],
                a[0] * b[1] - a[1] * b[0],
            ]
        };
        let (e1, e2) = (sub(corners[1], corners[0]), sub(corners[2], corners[0]));
        let normal = cross(e1, e2);
        let tan_v = (f64::from(fov) / 2.0).tan();
        let tan_h = tan_v * f64::from(aspect);
        let (mut stage_wrong, mut world_wrong, mut covered) = (0usize, 0usize, 0usize);
        let mut columns = std::collections::BTreeMap::<u32, (usize, usize)>::new();
        for y in 0..height {
            for x in 0..width {
                let nx = (f64::from(x) + 0.5) / f64::from(width) * 2.0 - 1.0;
                let ny = 1.0 - (f64::from(y) + 0.5) / f64::from(height) * 2.0;
                let ray = [nx * tan_h, ny * tan_v, -1.0];
                let t = dot(normal, corners[0]) / dot(normal, ray);
                if t <= 0.0 {
                    continue;
                }
                let p = sub([ray[0] * t, ray[1] * t, ray[2] * t], corners[0]);
                // Barycentric by the Gram matrix.
                let (g11, g12, g22) = (dot(e1, e1), dot(e1, e2), dot(e2, e2));
                let det = g11 * g22 - g12 * g12;
                let (d1, d2) = (dot(e1, p), dot(e2, p));
                let s = (g22 * d1 - g12 * d2) / det;
                let r = (g11 * d2 - g12 * d1) / det;
                if s < 0.0 || r < 0.0 || s + r > 1.0 {
                    continue;
                }
                covered += 1;
                let texel = |axis: usize| {
                    let t: [f64; 3] = std::array::from_fn(|i| f64::from(face.texels[i][axis]));
                    (t[0] + s * (t[1] - t[0]) + r * (t[2] - t[0])) / 15.0
                };
                let (u, v) = (texel(0), texel(1));
                let tx = ((u * 16.0).floor() as i64).rem_euclid(16);
                let ty = ((v * 16.0).floor() as i64).rem_euclid(16);
                let light = (tx + ty) % 2 == 0;
                let index = (y * width + x) as usize;
                let is_light = |c: [u8; 4]| c[0] > 128 && c[1] > 128;
                let (bad_stage, bad_world) = (
                    is_light(stage_frame.colour[index]) != light,
                    is_light(world_frame.colour[index]) != light,
                );
                stage_wrong += usize::from(bad_stage);
                world_wrong += usize::from(bad_world);
                let column = columns.entry(x / 120).or_default();
                column.0 += usize::from(bad_stage);
                column.1 += usize::from(bad_world);
            }
        }
        println!(
            "{covered} pixels on the face; the stage's texel is wrong at {stage_wrong}, the device's at {world_wrong}; by 120-pixel column (stage, device): {columns:?}"
        );
        assert!(covered > 1_000, "{covered}");
    }

    /// **The device draws the world the stage draws**, on a world far from
    /// the origin: textured and flat faces, one turned away, one hurt, a
    /// run carried and turned, a point light and the fog; a keyed image on a
    /// wall the near plane cuts, which the stage rebases on what the clip
    /// leaves; a face on the sky channel under a scroll and a turn; a face
    /// whose sphere reaches inside the far distance and whose corners do
    /// not; and a floor with the depth offset under a road in its own plane.
    /// Drawn through the stage's fans and through the resident path,
    /// compared in RGB under both filters. The difference is where the two
    /// rasterise an edge or a texel boundary differently, and is measured
    /// rather than assumed none.
    #[test]
    #[ignore = "needs a GPU or a fallback adapter"]
    fn the_device_draws_the_world_the_stage_draws() {
        let _watchdog = watchdog("the_device_draws_the_world_the_stage_draws");
        use super::super::TextureFilter;
        use mercs_render::math::Mat4;
        use mercs_render::raster::{DrawStats, Fog, PointLight, Reach};
        use mercs_render::submit::Stage;
        let (width, height) = (320u32, 200u32);
        let eye = Vec3::new(250_000.0, 120.0, -180_000.0);
        let forward = Vec3::new(0.25, -0.15, -1.0).normalised();
        let images = vec![
            checker([200, 60, 40], [40, 160, 200], 255),
            checker([250, 250, 250], [20, 20, 20], 255),
            checker([240, 200, 40], [0, 0, 0], 0),
        ];
        // Turned away first: the winding reversed, so the stage drops it.
        // Then a field of quads in front of the eye, slanted.
        let mut away = quad([eye.x - 300.0, 0.0, eye.z - 1_500.0], Some(0));
        away.positions[..4].reverse();
        let mut faces = vec![away];
        for row in 0..4 {
            for column in 0..5 {
                let x = eye.x - 2_000.0 + column as f32 * 900.0;
                let y = -200.0 + row as f32 * 350.0;
                let z = eye.z - 3_000.0 - row as f32 * 2_500.0;
                let mut face = quad([x, y, z], [Some(0), Some(1), None][(row + column) % 3]);
                for p in &mut face.positions[..4] {
                    *p = Vec3::new(
                        x + (p.x - x) * 60.0,
                        y + (p.y - y) * 60.0,
                        z + (column as f32 - 2.0) * (p.x - x) * 10.0,
                    );
                }
                for t in &mut face.texels[..4] {
                    *t = [t[0] * 3.0, t[1] * 3.0];
                }
                face.damage_level = if row == 1 && column == 1 { 6 } else { 0 };
                faces.push(face);
            }
        }
        // A keyed wall to the right, from behind the eye to ahead of it, so
        // the near plane cuts it and its `v` runs along it.
        let wx = eye.x + 60.0;
        let mut wall = quad([0.0; 3], Some(2));
        wall.positions[..4].copy_from_slice(&[
            Vec3::new(wx, eye.y - 80.0, eye.z + 150.0),
            Vec3::new(wx, eye.y - 80.0, eye.z - 900.0),
            Vec3::new(wx, eye.y + 60.0, eye.z - 900.0),
            Vec3::new(wx, eye.y + 60.0, eye.z + 150.0),
        ]);
        wall.texels[..4].copy_from_slice(&[[0.0, 5.0], [0.0, 75.0], [9.0, 75.0], [9.0, 5.0]]);
        faces.push(facing(wall, eye));
        // On the sky channel, ahead and above.
        let mut sky = quad([0.0; 3], Some(1));
        sky.positions[..4].copy_from_slice(&[
            Vec3::new(eye.x - 900.0, 400.0, eye.z - 2_500.0),
            Vec3::new(eye.x + 300.0, 400.0, eye.z - 2_500.0),
            Vec3::new(eye.x + 300.0, 1_000.0, eye.z - 2_500.0),
            Vec3::new(eye.x - 900.0, 1_000.0, eye.z - 2_500.0),
        ]);
        sky.channel = ANIMATED_SKY_CHANNEL;
        faces.push(facing(sky, eye));
        // Beyond the far distance at every corner, its sphere inside it: a
        // wide face square to the view, just past the far distance.
        let mut beyond = quad([0.0; 3], None);
        beyond.albedo = [255, 0, 255];
        let right = forward.cross(Vec3::new(0.0, 1.0, 0.0)).normalised();
        let upward = right.cross(forward).normalised();
        let at = |d: f32, side: f32, up: f32| {
            Vec3::new(
                eye.x + forward.x * d + right.x * side + upward.x * up,
                eye.y + forward.y * d + right.y * side + upward.y * up,
                eye.z + forward.z * d + right.z * side + upward.z * up,
            )
        };
        beyond.positions[..4].copy_from_slice(&[
            at(40_600.0, -30_000.0, -3_000.0),
            at(40_600.0, 30_000.0, -3_000.0),
            at(40_600.0, 30_000.0, 3_000.0),
            at(40_600.0, -30_000.0, 3_000.0),
        ]);
        faces.push(facing(beyond, eye));
        // A road in the floor's plane, then the floor with its offset.
        let floor_y = -400.0;
        let mut road = quad([0.0; 3], None);
        road.albedo = [30, 30, 30];
        road.positions[..4].copy_from_slice(&[
            Vec3::new(eye.x - 150.0, floor_y, eye.z - 300.0),
            Vec3::new(eye.x + 150.0, floor_y, eye.z - 300.0),
            Vec3::new(eye.x + 150.0, floor_y, eye.z - 9_000.0),
            Vec3::new(eye.x - 150.0, floor_y, eye.z - 9_000.0),
        ]);
        faces.push(facing(road, eye));
        let half = 20_000.0f32;
        let span = 700.0f32;
        let floor_at = |cx: f32, cz: f32| {
            let mut floor = quad([0.0; 3], Some(1));
            let corners = [
                (cx - half, cz + half),
                (cx + half, cz + half),
                (cx + half, cz - half),
                (cx - half, cz - half),
            ];
            for (slot, (x, z)) in corners.into_iter().enumerate() {
                floor.positions[slot] = Vec3::new(x, floor_y, z);
                floor.texels[slot] = [x / span, z / span];
            }
            floor.texels_normalised = true;
            floor.depth_offset_steps = 1.0;
            floor.channel = 0;
            floor
        };
        let floor_index = faces.len();
        faces.push(floor_at(0.0, 0.0));
        let split = 12;
        let chunks = [
            Chunk {
                faces: 0..split,
                origin: [f64::from(eye.x) - 500.0, 0.0, f64::from(eye.z) - 4_000.0],
            },
            Chunk {
                faces: split..floor_index,
                origin: [
                    f64::from(eye.x) + 1_000.5,
                    -10.0,
                    f64::from(eye.z) - 9_000.25,
                ],
            },
            Chunk {
                faces: floor_index..floor_index + 1,
                origin: [0.0; 3],
            },
        ];
        // The second chunk's first eight faces carried: a tenth of a turn
        // about Y through its origin, then a step. The rest stand.
        let carried_end = split + 8;
        let (s, c) = (0.1f64 * std::f64::consts::TAU).sin_cos();
        let o = chunks[1].origin;
        let turn = [[c, 0.0, s], [0.0, 1.0, 0.0], [-s, 0.0, c]];
        let carry: [[f64; 4]; 3] = std::array::from_fn(|r| {
            let t = o[r] - (0..3).map(|k| turn[r][k] * o[k]).sum::<f64>() + [40.0, 0.0, -60.0][r];
            [turn[r][0], turn[r][1], turn[r][2], t]
        });
        let floor = floor_at(eye.x, eye.z);
        let stage_faces: Vec<Face> = faces
            .iter()
            .enumerate()
            .map(|(i, face)| {
                if i == floor_index {
                    return floor;
                }
                let mut out = *face;
                if (split..carried_end).contains(&i) {
                    for p in &mut out.positions[..out.corners] {
                        let q = [f64::from(p.x), f64::from(p.y), f64::from(p.z)];
                        let r =
                            |row: [f64; 4]| row[0] * q[0] + row[1] * q[1] + row[2] * q[2] + row[3];
                        *p = Vec3::new(r(carry[0]) as f32, r(carry[1]) as f32, r(carry[2]) as f32);
                    }
                }
                out
            })
            .collect();
        let lights = [PointLight {
            position: Vec3::new(eye.x + 300.0, 200.0, eye.z - 5_000.0),
            radius: 3_000.0,
            colour: [0.6, 0.5, 0.1],
            falloff: false,
        }];
        let lighting = Lighting {
            dynamic: &lights,
            damage: DamageAppearance::DarkensGraded,
            ..Lighting::default()
        };
        let fog = Fog {
            distance: 25_000.0,
            colour: [90, 100, 110],
            scale: 1.0,
            curve: mercs_render::raster::FogCurve::Linear,
            layer: None,
        };
        let reach = Reach {
            far: 40_000.0,
            fog: Some(fog),
            eye: Some(eye),
        };
        let sky_animation = SkyAnimation::reflecting([0.3, 0.1], 25.0);
        let projection = Mat4::perspective(1.0, width as f32 / height as f32, 1.0, 4_000_000.0);
        let up = Vec3::new(0.0, 1.0, 0.0);
        let background = [12, 34, 56, 255];
        let rows = |origin: [f64; 3], m: [[f64; 4]; 3]| -> [[f32; 4]; 3] {
            let e = [f64::from(eye.x), f64::from(eye.y), f64::from(eye.z)];
            std::array::from_fn(|r| {
                let at = (0..3).map(|k| m[r][k] * origin[k]).sum::<f64>() + m[r][3];
                [
                    m[r][0] as f32,
                    m[r][1] as f32,
                    m[r][2] as f32,
                    (at - e[r]) as f32,
                ]
            })
        };
        let identity = [
            [1.0, 0.0, 0.0, 0.0],
            [0.0, 1.0, 0.0, 0.0],
            [0.0, 0.0, 1.0, 0.0],
        ];
        // The floor, uploaded about the world's origin, is carried to the
        // camera: its corners stand `half` either side of the eye.
        let floor_carry: [[f64; 4]; 3] = std::array::from_fn(|r| {
            let mut row = identity[r];
            row[3] = [f64::from(eye.x), 0.0, f64::from(eye.z)][r];
            row
        });
        for filter in [TextureFilter::Nearest, TextureFilter::Linear] {
            let mut device =
                Hardware::headless_filtered(width, height, filter).expect("an adapter");
            device.upload_images(&images);
            let mut stage_frame = {
                use mercs_render::device::Device;
                assert_eq!(device.begin_frame(background), Ok(true));
                let mvp = projection.multiply(Mat4::look_along(eye, forward, up));
                let mut stats = DrawStats::default();
                Stage::new(&mut device, (width, height)).faces(
                    &mut stats,
                    mvp,
                    &stage_faces,
                    lighting,
                    &images,
                    sky_animation,
                    reach,
                );
                assert_eq!(stats.rejected_back_facing, 1, "the turned-away face");
                assert_eq!(stats.rejected_far, 1, "the face beyond the far distance");
                assert!(stats.clipped_near_plane >= 2, "the wall and the floor");
                device.frame_boundary();
                device.read_back().expect("a read-back")
            };
            let drawn = vec![true; faces.len()];
            let held = device
                .upload_world(&upload(&faces, &images, &chunks, &drawn, Some(floor_index)))
                .expect("the world held");
            assert_eq!(held, faces.len());
            let world_frame = {
                use mercs_render::device::Device;
                assert_eq!(device.begin_frame(background), Ok(true));
                let mut floor_texels = [[0.0; 2]; 4];
                floor_texels.copy_from_slice(&floor.texels[..4]);
                let frame = ResidentWorldFrame {
                    view_projection: projection.multiply(Mat4::look_along(
                        Vec3::new(0.0, 0.0, 0.0),
                        forward,
                        up,
                    )),
                    eye,
                    lighting,
                    fog: reach.fog,
                    far: reach.far,
                    backface: true,
                    sky: sky_animation,
                    floor_texels: Some(floor_texels),
                };
                let draws = [
                    ResidentWorldDraw {
                        morph: 0.0,
                        faces: 0..split as u32,
                        rows: rows(chunks[0].origin, identity),
                    },
                    ResidentWorldDraw {
                        morph: 0.0,
                        faces: split as u32..carried_end as u32,
                        rows: rows(chunks[1].origin, carry),
                    },
                    ResidentWorldDraw {
                        morph: 0.0,
                        faces: carried_end as u32..floor_index as u32,
                        rows: rows(chunks[1].origin, identity),
                    },
                    ResidentWorldDraw {
                        morph: 0.0,
                        faces: floor_index as u32..floor_index as u32 + 1,
                        rows: rows(chunks[2].origin, floor_carry),
                    },
                ];
                assert!(device.draw_world(&frame, &draws));
                device.frame_boundary();
                device.read_back().expect("a read-back")
            };
            let mut covered = 0usize;
            let mut differing = 0usize;
            let mut far_off = 0usize;
            let mut worst = 0u8;
            let mut magenta = 0usize;
            for (a, b) in stage_frame.colour.iter_mut().zip(&world_frame.colour) {
                if a[..3] != background[..3] {
                    covered += 1;
                }
                if b[0] > 200 && b[1] < 40 && b[2] > 200 {
                    magenta += 1;
                }
                let d = (0..3).map(|k| a[k].abs_diff(b[k])).max().unwrap_or(0);
                if d > 0 {
                    differing += 1;
                }
                if d > 8 {
                    far_off += 1;
                }
                worst = worst.max(d);
            }
            let total = (width * height) as usize;
            // `MERCS_WORLD_TEST_OUT=<folder>`: both frames and their
            // difference, for a look.
            if let Ok(folder) = std::env::var("MERCS_WORLD_TEST_OUT") {
                let difference: Vec<[u8; 4]> = stage_frame
                    .colour
                    .iter()
                    .zip(&world_frame.colour)
                    .map(|(a, b)| {
                        let d = (0..3).map(|k| a[k].abs_diff(b[k])).max().unwrap_or(0);
                        [
                            d.saturating_mul(16),
                            d.saturating_mul(16),
                            d.saturating_mul(16),
                            255,
                        ]
                    })
                    .collect();
                for (name, pixels) in [
                    ("stage", &stage_frame.colour),
                    ("resident", &world_frame.colour),
                    ("difference", &difference),
                ] {
                    let path = std::path::Path::new(&folder).join(format!("{filter:?}-{name}.png"));
                    std::fs::write(path, mercs_render::png::encode_rgba(width, height, pixels))
                        .expect("written");
                }
            }
            println!(
                "{filter:?}: {covered} of {total} pixels drawn by the stage; \
                 {differing} differ in RGB, {far_off} by more than 8 levels, the worst by {worst}"
            );
            // The control: the stage drew most of the frame, so a match is
            // not two empty frames agreeing.
            assert!(covered > total / 2, "{covered}");
            assert_eq!(magenta, 0, "the face beyond the far distance was drawn");
            assert!(far_off * 200 < total, "{far_off} pixels far off");
            // The filtered fetch moves with any difference in the texel
            // pair at all, so only the nearest one is held to a count.
            if filter == TextureFilter::Nearest {
                assert!(differing * 20 < total, "{differing} pixels differ");
            }
        }
    }
}
