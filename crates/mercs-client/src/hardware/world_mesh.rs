//! **The remade world's meshes, indexed** (`docs/BRIEF_REMADE_MESH_PATH.md`,
//! ADR 0223): a second path beside the faces' for the remade terrain sheets
//! and structures, behind `MERCS_WORLD_MESH=indexed`.
//!
//! **Why.** The faces' path (`world.rs`) was built for the original's
//! polygons, whose data is a face's: every corner carries its face's flat
//! light, centre, word and texel map in 100 bytes, so no two triangles
//! share a corner, and a remade sheet's morph reads its triangle's other
//! corners from the vertex buffer bound as storage. For the archive's two
//! thousand faces that is nothing. For sig2scn1's remade world it is 9.7
//! million corners, 974 MB resident, the vertex stage run three times a
//! triangle; on a tile-based GPU, which shades every corner and bins every
//! triangle before any fragment, that was 21 ms of the phone's frame.
//!
//! **What this path holds.** For each range of faces the upload names
//! ([`super::Upload::meshes`]: a remade run, or one of a sheet's levels),
//! the same triangles in the same order from **corners shared wherever two
//! triangles' corners are the same to the bit** ([`Built`]), in two
//! streams: where a corner stands and where its level's morph carries it
//! ([`PLACE_STRIDE`] bytes, all the depth prepass and the shadow casters
//! read), and its texels and normal with their endpoints
//! ([`SURFACE_STRIDE`]). A corner's values are the ones the faces' path
//! gave it (the same placing, the same texels, the same smooth normals), so
//! the triangles land on the same pixels at the same depth.
//!
//! **What was a face's** is its draw's record (the albedo, the damage
//! level, what the texels take: [`Found::word`]) or the fragment's (the
//! triangle's own plane, from the screen derivatives of its place):
//! `world_mesh.wgsl` says how. The look's laws are the faces' own text: the
//! mesh's module is the Enhanced variant's with that section after it
//! ([`shader`]).
//!
//! **A draw still names faces.** The client's lists, levels and cells are
//! face ranges (`crate::resident_world`); a face of a mesh is a triangle
//! of it in the same place, so a range of faces is a range of the mesh's
//! indices ([`pieces`]).
//!
//! **The levels are born here.** A level's corners are its own (a coarser
//! level's are the fewer it keeps), each with the corner of the next level
//! it collapses to, so the morph is two attributes and no lookup. A level
//! built by another method need only hand its triangles with each corner's
//! endpoint, as `Upload::morph_target` does.

use super::super::pipeline_cache::CachedPipelines as _;
use super::super::{DEPTH_FORMAT, FRAME_FORMAT, shadow_map};
use super::{Piece, Run};
use std::collections::HashMap;
use std::ops::Range;
use std::sync::Mutex;

/// `MERCS_WORLD_MESH` chooses how the remade sheets and structures are
/// drawn. **Indexed by default** (the owner's word, 2026-12-02: "Enhanced
/// everywhere once the archive suites pass"): by this path. `faces` (or
/// `off`, `0`) draws them by the faces' path, as before ADR 0223. It acts
/// only where the remade world's assets are drawn under the Enhanced
/// variant, which Classic does not do.
pub const LEVER: &str = "MERCS_WORLD_MESH";

/// Whether a [`LEVER`] word leaves this path on: all but `faces`, `off` or
/// `0`.
#[must_use]
pub fn from(word: Option<&str>) -> bool {
    !matches!(
        word.map(|w| w.trim().to_ascii_lowercase()).as_deref(),
        Some("faces" | "off" | "0")
    )
}

/// [`from`] the environment's word.
#[must_use]
pub fn on() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| from(std::env::var(LEVER).ok().as_deref()))
}

/// A corner's place and its morph's endpoint: two `vec3<f32>`.
pub const PLACE_STRIDE: u64 = 24;
/// A corner's texels and normal and their endpoints.
pub const SURFACE_STRIDE: u64 = 40;
/// A mesh piece's pipeline slot ([`Piece::pipeline`]), with the keyed bit
/// below it as a face piece's: past the faces' four and the horizon's.
pub const SLOT: usize = 8;
/// The bit of a mesh draw's `flags.z` that says it shades by its corners'
/// normals (the shader's `MESH_SMOOTH`).
pub const SMOOTH: u32 = 0x100;

const PLACE: [wgpu::VertexAttribute; 2] = wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3];
const SURFACE: [wgpu::VertexAttribute; 4] = wgpu::vertex_attr_array![
    2 => Float32x2, 3 => Float32x3, 4 => Float32x2, 5 => Float32x3
];

/// The shader's section, after the Enhanced variant's text.
pub const SECTION: &str = include_str!("world_mesh.wgsl");

/// One corner of a mesh, as the two streams hold it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Corner {
    pub position: [f32; 3],
    pub uv: [f32; 2],
    /// The smooth normal; zero for a mesh shaded by its triangles' planes.
    pub normal: [f32; 3],
    pub target_position: [f32; 3],
    pub target_uv: [f32; 2],
    pub target_normal: [f32; 3],
}

impl Corner {
    /// Its sixteen words, which two corners share when they are one.
    fn key(&self) -> [u32; 16] {
        let mut key = [0u32; 16];
        let floats = self
            .position
            .iter()
            .chain(&self.uv)
            .chain(&self.normal)
            .chain(&self.target_position)
            .chain(&self.target_uv)
            .chain(&self.target_normal);
        for (word, f) in key.iter_mut().zip(floats) {
            *word = f.to_bits();
        }
        key
    }

    fn encode_place(&self, out: &mut [u8]) {
        let floats = self.position.iter().chain(&self.target_position);
        for (f, at) in floats.zip(out.chunks_exact_mut(4)) {
            at.copy_from_slice(&f.to_le_bytes());
        }
    }

    fn encode_surface(&self, out: &mut [u8]) {
        let floats = self
            .uv
            .iter()
            .chain(&self.normal)
            .chain(&self.target_uv)
            .chain(&self.target_normal);
        for (f, at) in floats.zip(out.chunks_exact_mut(4)) {
            at.copy_from_slice(&f.to_le_bytes());
        }
    }
}

/// **A corner's words folded to a hash**, a multiply a word: a remade world
/// asks for nearly ten million corners as it loads, and the default
/// hasher's care against chosen keys buys nothing here.
#[derive(Default)]
pub struct Fold(u64);

impl Fold {
    fn word(&mut self, word: u64) {
        self.0 = (self.0.rotate_left(5) ^ word).wrapping_mul(0x517c_c1b7_2722_0a95);
    }
}

impl std::hash::Hasher for Fold {
    fn finish(&self) -> u64 {
        // The map reads the hash's top bits and its low ones.
        self.0 ^ (self.0 >> 29)
    }

    fn write(&mut self, bytes: &[u8]) {
        let mut chunks = bytes.chunks_exact(8);
        for chunk in &mut chunks {
            self.word(u64::from_le_bytes(chunk.try_into().unwrap_or_default()));
        }
        for &byte in chunks.remainder() {
            self.word(u64::from(byte));
        }
    }

    fn write_usize(&mut self, value: usize) {
        self.word(value as u64);
    }
}

/// **The meshes built on the CPU**: the corners, each once a range, in the
/// order the triangles first name them, and three indices a face.
#[derive(Debug, Default)]
pub struct Built {
    pub corners: Vec<Corner>,
    pub indices: Vec<u32>,
    /// The open range's corners, by their words.
    seen: HashMap<[u32; 16], u32, std::hash::BuildHasherDefault<Fold>>,
}

impl Built {
    /// Room for `faces` triangles: their indices, and two corners to three
    /// faces (a closed sheet has one to two; a structure cut by its texel
    /// seams more).
    #[must_use]
    pub fn for_faces(faces: usize) -> Self {
        Self {
            corners: Vec::with_capacity(faces * 2 / 3),
            indices: Vec::with_capacity(faces * 3),
            seen: HashMap::default(),
        }
    }

    /// **A new range begins**: it shares no corner with the last, so a
    /// range's corners lie together and a level's are its own.
    pub fn begin(&mut self) {
        self.seen.clear();
    }

    /// One triangle, its corners shared with the range's where they are the
    /// same to the bit.
    pub fn triangle(&mut self, corners: [Corner; 3]) {
        for corner in corners {
            let next = self.corners.len() as u32;
            let index = *self.seen.entry(corner.key()).or_insert(next);
            if index == next {
                self.corners.push(corner);
            }
            self.indices.push(index);
        }
    }

    /// A face that draws nothing: its three indices, to one corner, so a
    /// face is always three indices on from the last.
    pub fn blank(&mut self) {
        if self.corners.is_empty() {
            self.corners.push(Corner::default());
        }
        let last = self.corners.len() as u32 - 1;
        self.indices.extend([last; 3]);
    }

    /// Whether anything was built.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.indices.is_empty()
    }

    /// The streams' bytes: the places', the surfaces', the indices'.
    #[must_use]
    pub fn bytes(&self) -> [u64; 3] {
        let corners = self.corners.len() as u64;
        [
            corners * PLACE_STRIDE,
            corners * SURFACE_STRIDE,
            self.indices.len() as u64 * 4,
        ]
    }

    /// Why a device of `limits` cannot hold these meshes, or `None`.
    #[must_use]
    pub fn refused_by(&self, limits: &wgpu::Limits) -> Option<String> {
        let bytes = self.bytes();
        bytes.iter().any(|b| *b > limits.max_buffer_size).then(|| {
            format!(
                "the meshes' {} MB of places, {} MB of surfaces and {} MB of indices, past the device's {} MB a buffer; nothing was uploaded",
                bytes[0] >> 20,
                bytes[1] >> 20,
                bytes[2] >> 20,
                limits.max_buffer_size >> 20
            )
        })
    }
}

/// **A run of a mesh's faces** ([`Run::mesh`]): which of the upload's
/// ranges it lies in, where its first face's indices start, the word its
/// faces would carry, and whether it shades by its corners' normals.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MeshRun {
    pub range: u32,
    pub first: u32,
    pub word: u32,
    pub smooth: bool,
}

/// One piece of a draw that falls in a mesh: the piece (its indices the
/// mesh's, its instance the caller's to fill), the faces it holds, and what
/// its draw's record says of them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Found {
    pub piece: Piece,
    pub faces: Range<u32>,
    pub word: u32,
    pub smooth: bool,
}

/// **The mesh pieces a run of faces is** in a pass with `sky_keyed`: one a
/// mesh run it crosses, three indices a face.
#[must_use]
pub fn pieces(runs: &[Run], faces: Range<u32>, sky_keyed: bool) -> Vec<Found> {
    let mut out = Vec::new();
    let from = runs.partition_point(|run| run.faces.end <= faces.start);
    for run in &runs[from..] {
        if run.faces.start >= faces.end {
            break;
        }
        let Some(mesh) = run.mesh else {
            continue;
        };
        let held = run.faces.start.max(faces.start)..run.faces.end.min(faces.end);
        if held.is_empty() {
            continue;
        }
        let at = |face: u32| mesh.first + 3 * (face - run.faces.start);
        out.push(Found {
            piece: Piece {
                image: run.image,
                indices: at(held.start)..at(held.end),
                instance: 0,
                pipeline: SLOT | usize::from(run.keys(sky_keyed)),
                unlit: false,
            },
            faces: held,
            word: mesh.word,
            smooth: mesh.smooth,
        });
    }
    out
}

/// **A mesh draw's `flags.y` and `flags.z`**: the word's albedo (24 bits,
/// which a float holds whole), and its fourth byte with [`SMOOTH`].
#[must_use]
pub fn flags(word: u32, smooth: bool) -> [f32; 2] {
    #[allow(clippy::cast_precision_loss)]
    [
        (word & 0x00FF_FFFF) as f32,
        ((word >> 24) | if smooth { SMOOTH } else { 0 }) as f32,
    ]
}

/// `source` with the body of the function that begins `signature` replaced
/// by `body`; `None` unless the signature is found exactly once.
pub(super) fn rebodied(source: &str, signature: &str, body: &str) -> Option<String> {
    if source.matches(signature).count() != 1 {
        return None;
    }
    let open = source.find(signature)? + signature.len();
    let close = open + source[open..].find("\n}\n")?;
    Some(format!(
        "{}\n{body}{}",
        &source[..open],
        &source[close + 1..]
    ))
}

/// **The meshes' module**: `world`, the Enhanced variant's text as the
/// faces' module is handed it, with a fragment's place and texels taken as
/// they are interpolated (the two functions that met the pixel's ray with
/// a face's plane), and [`SECTION`] after it, its point lights under the
/// same law and its position `@invariant` where the faces' is. `None`
/// where the text is not the Enhanced variant's.
#[must_use]
pub fn shader(world: &str, falloff: bool, invariant: bool) -> Option<String> {
    let out = rebodied(
        world,
        "fn fragment_at(in: Varyings) -> vec3<f32> {",
        "    return in.at;\n",
    )?;
    let mut out = rebodied(
        &out,
        "fn planar_texels(in: Varyings) -> vec2<f32> {",
        "    return in.uv;\n",
    )?;
    out.push_str(&super::select_law(SECTION, falloff).replace(
        "{{MESH_INVARIANT}}",
        if invariant { "@invariant " } else { "" },
    ));
    Some(out)
}

/// One of the meshes' pipelines.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) enum Build {
    /// Shaded: whether its pass has a far distance, whether the back faces
    /// are left out, the kind of face (the shader's `FACES`), whether it
    /// keys, and whether a point light can reach it.
    Shaded {
        far: bool,
        cull: bool,
        kind: u32,
        keyed: bool,
        lit: bool,
    },
    /// The opaque triangles' depth first.
    Prepass { far: bool, cull: bool },
    /// Into a cascade of the shadow map; a keyed one with its cut-out.
    Caster { keyed: bool },
}

/// What the device holds of the meshes.
pub(super) struct Held {
    places: wgpu::Buffer,
    surfaces: wgpu::Buffer,
    indices: wgpu::Buffer,
    module: wgpu::ShaderModule,
    layout: wgpu::PipelineLayout,
    /// The overrides every shaded build takes, as the faces' builds do.
    constants: Vec<(&'static str, f64)>,
    /// The builds made so far. Those of Enhanced's own pass are made with
    /// the world; another (a pass with a far distance, or with the
    /// back-face test off) when a pass first asks.
    made: Mutex<HashMap<Build, wgpu::RenderPipeline>>,
    pub corners: usize,
    pub triangles: usize,
}

/// What [`Held::new`] is built from.
pub(super) struct Parts<'a> {
    pub device: &'a wgpu::Device,
    pub queue: &'a wgpu::Queue,
    pub built: &'a Built,
    /// The meshes' module's text ([`shader`]).
    pub source: String,
    pub layout: wgpu::PipelineLayout,
    pub constants: Vec<(&'static str, f64)>,
    /// The kinds the faces' builds are split in (`1..=3`), or `[0]`.
    pub kinds: &'a [u32],
    pub unlit: bool,
    pub prepass: bool,
    pub casters: bool,
}

impl Held {
    pub(super) fn new(parts: Parts<'_>) -> Self {
        let Parts {
            device,
            queue,
            built,
            source,
            layout,
            constants,
            kinds,
            unlit,
            prepass,
            casters,
        } = parts;
        let [places, surfaces, indices] = built.bytes();
        let stream = |label, size: u64, usage, stride: usize, encode: fn(&Corner, &mut [u8])| {
            super::streamed_buffer(
                device,
                queue,
                &wgpu::BufferDescriptor {
                    label: Some(label),
                    size,
                    usage,
                    mapped_at_creation: false,
                },
                &built.corners,
                stride,
                encode,
            )
        };
        let places = stream(
            "world mesh places",
            places,
            wgpu::BufferUsages::VERTEX,
            PLACE_STRIDE as usize,
            Corner::encode_place,
        );
        let surfaces = stream(
            "world mesh surfaces",
            surfaces,
            wgpu::BufferUsages::VERTEX,
            SURFACE_STRIDE as usize,
            Corner::encode_surface,
        );
        let indices = super::streamed_buffer(
            device,
            queue,
            &wgpu::BufferDescriptor {
                label: Some("world mesh indices"),
                size: indices,
                usage: wgpu::BufferUsages::INDEX,
                mapped_at_creation: false,
            },
            &built.indices,
            4,
            |i, out| out.copy_from_slice(&i.to_le_bytes()),
        );
        super::module_out("world-mesh", &source);
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("world_mesh.wgsl"),
            source: wgpu::ShaderSource::Wgsl(source.into()),
        });
        let held = Self {
            places,
            surfaces,
            indices,
            module,
            layout,
            constants,
            made: Mutex::new(HashMap::new()),
            corners: built.corners.len(),
            triangles: built.indices.len() / 3,
        };
        // Enhanced's own pass's builds, made with the world as the faces'
        // are, so no flight waits on one.
        for &kind in kinds {
            for keyed in [false, true] {
                for lit in [true, false] {
                    if lit || unlit {
                        held.pipeline(
                            device,
                            Build::Shaded {
                                far: false,
                                cull: true,
                                kind,
                                keyed,
                                lit,
                            },
                        );
                    }
                }
            }
        }
        if prepass {
            held.pipeline(
                device,
                Build::Prepass {
                    far: false,
                    cull: true,
                },
            );
        }
        if casters {
            for keyed in [false, true] {
                held.pipeline(device, Build::Caster { keyed });
            }
        }
        held
    }

    /// The build asked for, made if no pass asked before.
    pub(super) fn pipeline(&self, device: &wgpu::Device, build: Build) -> wgpu::RenderPipeline {
        let mut made = self
            .made
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        made.entry(build)
            .or_insert_with(|| self.make(device, build))
            .clone()
    }

    fn make(&self, device: &wgpu::Device, build: Build) -> wgpu::RenderPipeline {
        // A load turns the window's loop between pipelines (ADR 0315).
        crate::flight_loading::breathe();
        let place = wgpu::VertexBufferLayout {
            array_stride: PLACE_STRIDE,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &PLACE,
        };
        let surface = wgpu::VertexBufferLayout {
            array_stride: SURFACE_STRIDE,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &SURFACE,
        };
        let both = [place.clone(), surface];
        let alone = [place];
        let flag = |on: bool| if on { 1.0 } else { 0.0 };
        // The frame's depth, as the faces' pipelines write and test it.
        let depth = wgpu::DepthStencilState {
            format: DEPTH_FORMAT,
            depth_write_enabled: true,
            depth_compare: wgpu::CompareFunction::LessEqual,
            stencil: wgpu::StencilState::default(),
            bias: wgpu::DepthBiasState::default(),
        };
        // **The back faces are the rasteriser's to leave out**: a mesh's
        // triangle faces the eye by its winding, which is the normal the
        // faces' vertex stage tested.
        let primitive = |cull: bool| wgpu::PrimitiveState {
            topology: wgpu::PrimitiveTopology::TriangleList,
            front_face: FRONT,
            cull_mode: cull.then_some(wgpu::Face::Back),
            ..wgpu::PrimitiveState::default()
        };
        match build {
            Build::Shaded {
                far,
                cull,
                kind,
                keyed,
                lit,
            } => {
                let mut constants = self.constants.clone();
                constants.extend([
                    ("POINT_LIGHTS", flag(lit)),
                    ("FACES", f64::from(kind)),
                    ("KEYED", flag(keyed)),
                    ("FAR_TEST", flag(far)),
                ]);
                let options = wgpu::PipelineCompilationOptions {
                    constants: &constants,
                    ..wgpu::PipelineCompilationOptions::default()
                };
                device.render_pipeline_cached(&wgpu::RenderPipelineDescriptor {
                    label: Some(&format!(
                        "world mesh keyed {keyed} faces {kind} lit {lit} far {far} cull {cull}"
                    )),
                    layout: Some(&self.layout),
                    vertex: wgpu::VertexState {
                        module: &self.module,
                        entry_point: Some("vs_mesh"),
                        compilation_options: options.clone(),
                        buffers: &both,
                    },
                    primitive: primitive(cull),
                    depth_stencil: Some(depth),
                    multisample: wgpu::MultisampleState::default(),
                    fragment: Some(wgpu::FragmentState {
                        module: &self.module,
                        entry_point: Some("fs_mesh"),
                        compilation_options: options,
                        targets: &[Some(wgpu::ColorTargetState {
                            format: FRAME_FORMAT,
                            blend: keyed.then_some(wgpu::BlendState::ALPHA_BLENDING),
                            write_mask: wgpu::ColorWrites::ALL,
                        })],
                    }),
                    multiview: None,
                    cache: None,
                })
            }
            Build::Prepass { far, cull } => {
                let constants = [("FAR_TEST", flag(far))];
                let options = wgpu::PipelineCompilationOptions {
                    constants: &constants,
                    ..wgpu::PipelineCompilationOptions::default()
                };
                device.render_pipeline_cached(&wgpu::RenderPipelineDescriptor {
                    label: Some(&format!("world mesh prepass far {far} cull {cull}")),
                    layout: Some(&self.layout),
                    vertex: wgpu::VertexState {
                        module: &self.module,
                        entry_point: Some("vs_mesh_depth"),
                        compilation_options: options.clone(),
                        buffers: &alone,
                    },
                    primitive: primitive(cull),
                    depth_stencil: Some(depth),
                    multisample: wgpu::MultisampleState::default(),
                    fragment: Some(wgpu::FragmentState {
                        module: &self.module,
                        entry_point: Some("fs_mesh_prepass"),
                        compilation_options: options,
                        targets: &[Some(wgpu::ColorTargetState {
                            format: FRAME_FORMAT,
                            blend: None,
                            write_mask: wgpu::ColorWrites::empty(),
                        })],
                    }),
                    multiview: None,
                    cache: None,
                })
            }
            Build::Caster { keyed } => {
                device.render_pipeline_cached(&wgpu::RenderPipelineDescriptor {
                    label: Some(if keyed {
                        "world mesh caster keyed"
                    } else {
                        "world mesh caster"
                    }),
                    layout: Some(&self.layout),
                    vertex: wgpu::VertexState {
                        module: &self.module,
                        entry_point: Some(if keyed { "vs_mesh" } else { "vs_mesh_shadow" }),
                        compilation_options: wgpu::PipelineCompilationOptions::default(),
                        buffers: if keyed { &both } else { &alone },
                    },
                    primitive: shadow_map::caster_primitive(),
                    depth_stencil: Some(shadow_map::caster_depth()),
                    multisample: wgpu::MultisampleState::default(),
                    fragment: keyed.then(|| wgpu::FragmentState {
                        module: &self.module,
                        entry_point: Some("fs_mesh_shadow_keyed"),
                        compilation_options: wgpu::PipelineCompilationOptions::default(),
                        targets: &[],
                    }),
                    multiview: None,
                    cache: None,
                })
            }
        }
    }

    /// The places' stream, the surfaces' and the indices, for a pass to
    /// bind: slots 0 and 1, and `Uint32`.
    pub(super) fn buffers(&self) -> [&wgpu::Buffer; 3] {
        [&self.places, &self.surfaces, &self.indices]
    }
}

/// The winding of a triangle whose front is seen, in the frame's clip
/// space: the one whose normal (`winding_normal`) faces the eye.
const FRONT: wgpu::FrontFace = wgpu::FrontFace::Ccw;

#[cfg(test)]
mod tests {
    use super::*;

    fn corner(x: f32, z: f32) -> Corner {
        Corner {
            position: [x, 0.0, z],
            uv: [x, z],
            target_position: [x, 0.0, z],
            target_uv: [x, z],
            ..Corner::default()
        }
    }

    /// Two triangles of a quad share its diagonal's corners; a new range
    /// shares none with the last; a blank face is three indices too.
    #[test]
    fn corners_are_shared_within_a_range_and_not_across() {
        let mut built = Built::for_faces(4);
        built.begin();
        built.triangle([corner(0.0, 0.0), corner(1.0, 0.0), corner(1.0, 1.0)]);
        built.triangle([corner(0.0, 0.0), corner(1.0, 1.0), corner(0.0, 1.0)]);
        assert_eq!(built.corners.len(), 4);
        assert_eq!(built.indices, [0, 1, 2, 0, 2, 3]);
        built.blank();
        assert_eq!(built.indices[6..], [3, 3, 3]);
        built.begin();
        built.triangle([corner(0.0, 0.0), corner(1.0, 0.0), corner(1.0, 1.0)]);
        assert_eq!(built.corners.len(), 7);
        assert_eq!(built.indices[9..], [4, 5, 6]);
        assert_eq!(built.bytes(), [7 * 24, 7 * 40, 12 * 4]);
    }

    /// A corner whose endpoint or texels differ is another corner: a texel
    /// seam, or two levels' morphs, are not welded away.
    #[test]
    fn a_corner_that_differs_anywhere_is_its_own() {
        let mut built = Built::for_faces(2);
        built.begin();
        let a = corner(0.0, 0.0);
        let mut seam = a;
        seam.uv = [0.5, 0.0];
        let mut morphs = a;
        morphs.target_position = [0.0, 1.0, 0.0];
        built.triangle([a, seam, morphs]);
        assert_eq!(built.corners.len(), 3);
    }

    /// The streams hold a corner's floats at their attributes' offsets.
    #[test]
    fn a_corner_is_encoded_into_its_two_streams() {
        let c = Corner {
            position: [1.0, 2.0, 3.0],
            uv: [4.0, 5.0],
            normal: [6.0, 7.0, 8.0],
            target_position: [9.0, 10.0, 11.0],
            target_uv: [12.0, 13.0],
            target_normal: [14.0, 15.0, 16.0],
        };
        let floats = |bytes: &[u8]| -> Vec<f32> {
            bytes
                .chunks_exact(4)
                .map(|b| f32::from_le_bytes(b.try_into().unwrap()))
                .collect()
        };
        let mut place = [0u8; PLACE_STRIDE as usize];
        c.encode_place(&mut place);
        assert_eq!(floats(&place), [1.0, 2.0, 3.0, 9.0, 10.0, 11.0]);
        let mut surface = [0u8; SURFACE_STRIDE as usize];
        c.encode_surface(&mut surface);
        assert_eq!(
            floats(&surface),
            [4.0, 5.0, 6.0, 7.0, 8.0, 12.0, 13.0, 14.0, 15.0, 16.0]
        );
        assert_eq!(PLACE[1].offset, 12);
        assert_eq!(SURFACE.map(|a| a.offset), [0, 8, 20, 28]);
    }

    /// A draw's word goes through its record's two floats whole.
    #[test]
    fn a_word_survives_its_two_floats() {
        for (word, smooth) in [
            (0x1F12_3456u32, true),
            (0xFFFF_FFFF, false),
            (0, true),
            (0x1000_0000, false),
        ] {
            let [low, high] = flags(word, smooth);
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let (low, high) = (low as u32, high as u32);
            assert_eq!(low | (high & 0xFF) << 24, word);
            assert_eq!(high & SMOOTH != 0, smooth);
        }
    }

    fn run(faces: Range<u32>, image: Option<u32>, mesh: Option<MeshRun>) -> Run {
        Run {
            faces,
            image,
            alpha: false,
            sky: false,
            offset: false,
            horizon: false,
            mesh,
        }
    }

    /// A range of faces is the mesh's indices, three a face from the run's
    /// first; a faces' run between is no piece of a mesh.
    #[test]
    fn a_range_of_faces_is_a_range_of_the_meshs_indices() {
        let mesh = |range, first| {
            Some(MeshRun {
                range,
                first,
                word: 7,
                smooth: true,
            })
        };
        let runs = [
            run(0..10, Some(1), None),
            run(10..30, Some(2), mesh(0, 0)),
            run(30..50, Some(3), mesh(0, 60)),
            run(50..55, None, None),
            run(55..60, Some(2), mesh(1, 120)),
        ];
        let found = pieces(&runs, 15..58, false);
        let got: Vec<_> = found
            .iter()
            .map(|f| (f.piece.image, f.piece.indices.clone(), f.faces.clone()))
            .collect();
        assert_eq!(
            got,
            [
                (Some(2), 15..60, 15..30),
                (Some(3), 60..120, 30..50),
                (Some(2), 120..129, 55..58),
            ]
        );
        assert!(found.iter().all(|f| f.piece.pipeline == SLOT && f.smooth));
        assert!(pieces(&runs, 0..10, false).is_empty());
        assert!(pieces(&runs, 50..55, false).is_empty());
    }

    /// The two functions are found and rebodied, and a text without them
    /// (a plain variant's) gives no module.
    #[test]
    fn the_module_is_the_enhanced_text_with_the_section() {
        let world = "fn planar_texels(in: Varyings) -> vec2<f32> {\n    let a = 1.0;\n    return in.uv + a;\n}\n\nfn fragment_at(in: Varyings) -> vec3<f32> {\n    return in.at * 2.0;\n}\nfn after() {\n}\n";
        let out = shader(world, true, true).expect("both found");
        assert!(out.starts_with(
            "fn planar_texels(in: Varyings) -> vec2<f32> {\n    return in.uv;\n}\n\nfn fragment_at(in: Varyings) -> vec3<f32> {\n    return in.at;\n}\nfn after() {\n}\n"
        ));
        assert!(out.contains("@invariant @builtin(position) clip"));
        assert!(!out.contains("{{") && !out.contains("[["));
        assert!(!shader(world, false, false).unwrap().contains("@invariant"));
        assert_eq!(shader("fn other() {\n}\n", true, false), None);
    }

    #[test]
    fn the_lever_reads_its_words() {
        assert!(from(None), "indexed by default (ADR 0223)");
        assert!(from(Some("indexed")) && from(Some(" On ")) && from(Some("1")) && from(Some("")));
        assert!(!from(Some(" Faces ")) && !from(Some("off")) && !from(Some("0")));
    }
}
