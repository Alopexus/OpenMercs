//! **The foliage drawn** (ADR 0209; `foliage.wgsl`): a grassland's low
//! cover, a cell of plants at a time.
//!
//! A cell's plants are handed once ([`mercs_render::device::FoliageCell`],
//! by its key) and held as one vertex buffer of
//! [`FOLIAGE_PLANT_BYTES`] a plant; a frame's call names the cells in view
//! and each is one draw of the level's corners a plant, the vertex stage
//! reading the kind's mesh from the library's storage buffer
//! ([`Hardware::upload_foliage`]). Nothing here walks the plants.
//!
//! **It rides the dressing's pass** ([`super::instanced`]): its shader is
//! appended to the instanced module's source, so it reads that pass's frame
//! block (camera, light, fog, wind, blasts, the shadow map) and its
//! material group (the foliage atlas), and a call is recorded as an
//! instanced command with no pieces, so the GPU's timers charge it to the
//! props' row as they do the meadow's and the carpet's. Its own group holds
//! the cell's terms (a slot a cell, by dynamic offset) and the meshes.
//!
//! **Two pipelines**: the plants' shadows first (each corner laid on the
//! ground along the key light, multiplying the ground drawn before the
//! dressing), then the plants; under [`DEPTH_LEVER`] a third first, the
//! plants' depth alone, and the plants' colour then meets it Equal with no
//! `discard`. Made only when the library is handed, which
//! the client does on a grassland's map unless `MERCS_FOLIAGE=off`: without
//! it no module, pipeline or buffer of this file exists.
#![allow(dead_code)] // the examples include `hardware.rs` by path and draw no mission
use super::{Command, DEPTH_FORMAT, FRAME_FORMAT, Hardware, block_on, image_look, instanced};
use crate::hardware::pipeline_cache::CachedPipelines as _;
use mercs_render::device::{
    FOLIAGE_CORNER_FLOATS, FOLIAGE_PLANT_BYTES, FOLIAGE_WEAR_CLEARED, FOLIAGE_WEAR_SIDE,
    FOLIAGE_WEAR_STEP, FOLIAGE_WEAR_TEXEL, FoliageCell, FoliageLibrary, FoliageTerms,
    ResidentWorldFrame, Wind,
};
use std::collections::HashMap;
use std::num::NonZeroU64;

/// The shader, appended to the instanced pass's.
pub const SHADER: &str = include_str!("foliage.wgsl");

/// The shader's `FoliageCell`: seven rows.
const CELL_SIZE: u64 = 7 * 16;
const CELL_SLOT: u64 = 256;

const PLANT_ATTRIBUTES: [wgpu::VertexAttribute; 5] = wgpu::vertex_attr_array![
    0 => Float32x3, 1 => Float32, 2 => Uint8x4, 3 => Snorm8x4, 4 => Unorm8x4,
];

/// One cell's plants on the device.
struct Held {
    buffer: wgpu::Buffer,
    count: u32,
}

/// What the device holds for the foliage.
pub(super) struct Foliage {
    plants: wgpu::RenderPipeline,
    shadows: wgpu::RenderPipeline,
    /// The plants' depth alone, drawn before their shadows and their
    /// colour: only under [`DEPTH_LEVER`].
    depth: Option<wgpu::RenderPipeline>,
    /// The quads' index pattern ([`quad_pattern`]): only under
    /// [`QUADS_LEVER`], where a kind's stride is its cards' corners.
    quads: Option<wgpu::Buffer>,
    layout: wgpu::BindGroupLayout,
    group: wgpu::BindGroup,
    cells: wgpu::Buffer,
    mesh: wgpu::Buffer,
    /// **What the cover has been through** (ADR 0209 sections 10 to 12):
    /// the window of stamps the vertex stage reads at a plant's foot, two
    /// `u16` a texel, blank until written.
    wear: wgpu::Texture,
    wear_view: wgpu::TextureView,
    /// The dressing's material the plants are drawn in.
    material: usize,
    held: HashMap<u64, Held>,
}

/// A pass's cells' terms, a slot a drawn cell.
#[derive(Default)]
pub(super) struct Pending {
    cells: Vec<u8>,
}

/// The foliage's passes over a call's cells, in their order.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Pass {
    /// The plants' depth alone (under [`DEPTH_LEVER`]).
    Depth,
    /// The plants' shadows, laid on the ground.
    Shadows,
    /// The plants.
    Plants,
}

/// One cell of a recorded call: its plants' key, its slot's offset, the
/// corners a plant, how many of its plants, and whether its shadows are
/// drawn.
struct Draw {
    key: u64,
    slot: u32,
    corners: u32,
    count: u32,
    shadows: bool,
}

/// One recorded call's cells.
pub(super) struct Recorded {
    draws: Vec<Draw>,
}

fn group(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    cells: &wgpu::Buffer,
    mesh: &wgpu::Buffer,
    wear: &wgpu::TextureView,
) -> wgpu::BindGroup {
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("foliage"),
        layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                    buffer: cells,
                    offset: 0,
                    size: NonZeroU64::new(CELL_SIZE),
                }),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: mesh.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 2,
                resource: wgpu::BindingResource::TextureView(wear),
            },
        ],
    })
}

/// The plants' depth pass, appended under [`DEPTH_LEVER`].
pub const DEPTH_SHADER: &str = include_str!("foliage_depth.wgsl");

/// The whole module's source: the instanced pass's, then the foliage's.
#[must_use]
pub fn shader_source(linear_light: bool, exposure: f32) -> String {
    source_with(linear_light, exposure, depth_first(), skip_padding())
}

/// [`shader_source`] with [`DEPTH_LEVER`] and [`PADDING_LEVER`] given. Both
/// off, the foliage's text is as it was before the levers, to the byte: each
/// of their marks is replaced by nothing.
fn source_with(linear_light: bool, exposure: f32, depth_first: Depth, padding: bool) -> String {
    // A dry plant's colour over its own brightness (the moisture's look).
    let leaf = mercs_dressing::foliage::ground_look().leaf;
    let (invariant, colour_tests, depth_pass) = match depth_first {
        Depth::Off => ("", "", ""),
        Depth::On => ("@invariant ", "", DEPTH_SHADER),
        Depth::Bare => ("@invariant ", "!FOLIAGE_DEPTH_FIRST && ", DEPTH_SHADER),
    };
    instanced::shader_source(linear_light, exposure)
        + &SHADER
            .replace("{{FOLIAGE_INVARIANT}}", invariant)
            .replace("{{FOLIAGE_COLOUR_TESTS}}", colour_tests)
            .replace("{{FOLIAGE_DEPTH_PASS}}", depth_pass)
            .replace(
                "{{FOLIAGE_PADDING_FN}}",
                if padding { PADDING_FN } else { "" },
            )
            .replace(
                "{{FOLIAGE_PADDING_SKIP}}",
                if padding { PADDING_SKIP } else { "" },
            )
            .replace(
                "{{FOLIAGE_PADDING_SHADOW}}",
                if padding { PADDING_SHADOW } else { "" },
            )
            .replace(
                "{{FOLIAGE_LEAF_DRY}}",
                &format!("{:?}, {:?}, {:?}", leaf[0], leaf[1], leaf[2]),
            )
            .replace("{{FOLIAGE_WEAR_SIDE}}", &FOLIAGE_WEAR_SIDE.to_string())
            .replace("{{FOLIAGE_WEAR_TEXEL}}", &format!("{FOLIAGE_WEAR_TEXEL:?}"))
            .replace("{{FOLIAGE_WEAR_STEP}}", &format!("{FOLIAGE_WEAR_STEP:?}"))
            .replace(
                "{{FOLIAGE_WEAR_CLEARED}}",
                &format!("{FOLIAGE_WEAR_CLEARED}u"),
            )
            .replace(
                "{{FOLIAGE_TREAD_FLAT}}",
                &format!("{:?}", mercs_dressing::wear::look().flat as f32),
            )
            .replace(
                "{{FOLIAGE_EARLY}}",
                if early_out() { "true" } else { "false" },
            )
            .replace("{{FOLIAGE_PROBE}}", &format!("{}u", probe()))
}

/// `MERCS_FOLIAGE_PROBE=<bits>`: **a diagnostic, never a look** (the android
/// lane's Mali work, 2026-11-27): parts of a plant's work left out, to find
/// what the plants cost on a device. 1 the shadow comparison, 2 the fog, 4
/// the wind and the blasts, 8 the wear, 16 the lean (every corner's), 32 the
/// fragment's atlas and discard (drawn flat), 64 the discard alone (the atlas
/// still read). Unset, 0.
pub const PROBE_LEVER: &str = "MERCS_FOLIAGE_PROBE";

/// [`PROBE_LEVER`]'s bits, said once where any are set.
fn probe() -> u32 {
    static BITS: std::sync::OnceLock<u32> = std::sync::OnceLock::new();
    *BITS.get_or_init(|| {
        let bits = std::env::var(PROBE_LEVER)
            .ok()
            .and_then(|v| v.trim().parse::<u32>().ok())
            .unwrap_or(0)
            & 127;
        if bits != 0 {
            println!("foliage: PROBE {bits}: parts of the plants' work left out, a diagnostic ({PROBE_LEVER})");
        }
        bits
    })
}

/// `MERCS_FOLIAGE_EARLY=on`: **a plant gone is known before its corners are
/// placed** (the android lane's Mali work, 2026-11-27). A plant whose size
/// from its height on the screen and its distance is nothing collapses to
/// its foot and draws no pixel, and a shadow of no strength multiplies the
/// ground by one; both still ran every corner's placing, light, shadow
/// comparison and fog. With the lever their corners leave at once, off the
/// screen: the picture is the same, the vertex work less. Off by default
/// until it is measured.
pub const EARLY_LEVER: &str = "MERCS_FOLIAGE_EARLY";

/// Whether [`EARLY_LEVER`] is on, said once.
fn early_out() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| {
        let on = std::env::var(EARLY_LEVER).is_ok_and(|v| v.trim().eq_ignore_ascii_case("on"));
        if on {
            println!("foliage: a plant gone leaves before its corners are placed ({EARLY_LEVER})");
        }
        on
    })
}

/// `MERCS_FOLIAGE_DEPTH=on|bare`: **the plants' depth drawn first** (the
/// android lane's Mali work, 2026-11-28). The plants' alpha test (the atlas
/// read and its `discard`) cost 1.1 ms of GPU a frame on the owner's phone
/// (Mali), a `discard` with depth writes keeping a tiler from removing
/// hidden fragments before they are shaded. With the lever the plants are
/// drawn twice: their depth alone first, alpha-tested, with no colour; then
/// the plants' laid shadows as before; then the plants' colour with the
/// depth test Equal and no depth write, so only the fragment that won a
/// pixel is shaded (the shadows under a plant are painted over by it as
/// before). Both passes' positions are `@invariant`, as the world's and the
/// cockpit's depth passes are: that alone moves a few hundred single pixels
/// a still on the desktop (the far cover's edges, against the lever off).
/// - `on`: the colour pass keeps its alpha test, which no longer writes
///   depth. On the desktop the stills are the invariant positions' alone, to
///   the pixel (block `desk-2`).
/// - `bare`: the colour pass has no `discard` at all. A cut-away fragment at
///   exactly the depth of the plant that won its pixel (coplanar triangles)
///   then paints too: about as many pixels again move.
///
/// Its price is a second trip through the plants' corners. Off by default
/// until it is measured; any other word is off.
pub const DEPTH_LEVER: &str = "MERCS_FOLIAGE_DEPTH";

/// The forms of [`DEPTH_LEVER`].
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Depth {
    /// The plants drawn once, as before the lever.
    Off,
    /// Their depth first; their colour against it, still alpha-tested.
    On,
    /// Their depth first; their colour against it with no `discard`.
    Bare,
}

/// [`DEPTH_LEVER`]'s word.
fn depth_from(word: Option<&str>) -> Depth {
    match word.map(|v| v.trim().to_ascii_lowercase()).as_deref() {
        Some("on") => Depth::On,
        Some("bare") => Depth::Bare,
        _ => Depth::Off,
    }
}

/// [`DEPTH_LEVER`]'s form, said once.
fn depth_first() -> Depth {
    static FORM: std::sync::OnceLock<Depth> = std::sync::OnceLock::new();
    *FORM.get_or_init(|| {
        let form = depth_from(std::env::var(DEPTH_LEVER).ok().as_deref());
        match form {
            Depth::Off => {}
            Depth::On => println!(
                "foliage: the plants' depth drawn first, their colour against it, alpha-tested ({DEPTH_LEVER}=on)"
            ),
            Depth::Bare => println!(
                "foliage: the plants' depth drawn first, their colour against it with no discard ({DEPTH_LEVER}=bare)"
            ),
        }
        form
    })
}

/// `MERCS_FOLIAGE_QUADS=on`: **the plants' cards drawn as quads** (the
/// android lane's Mali work, 2026-11-28). A plant's mesh is cards, each two
/// triangles over four corners (`Mesh::quad`: `a b c`, then `a c d`), and
/// the library laid every triangle out corner by corner, so a card's shared
/// corners were placed, lit and fogged twice in each of the foliage's
/// passes. Under the lever the library holds four corners a card (a lone
/// triangle a card whose last corner is its third) and every pass draws
/// through one index pattern shared by every class ([`quad_pattern`]): a
/// tiler reuses a corner it has shaded within a draw, so a card's corners
/// are shaded four times, not six. Every triangle keeps its three corners,
/// in their order and in its place in the draw, so the picture is the same;
/// a lone triangle's card adds one triangle of no area.
/// **Unset: on**: on Android since 2026-11-29 (-0.6 ms of the phone's GPU,
/// exact), everywhere since 2026-12-23 (the city flight: a GTX 960's plants
/// 3.46 to 2.54 ms a frame, an M2's whole frame 13.8 to 12.5). `off` off
/// anywhere.
pub const QUADS_LEVER: &str = "MERCS_FOLIAGE_QUADS";

/// Whether [`QUADS_LEVER`] is on, said once.
#[must_use]
pub fn quads() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| {
        let on = super::lever_or_android(std::env::var(QUADS_LEVER).ok().as_deref(), "on", true);
        if on {
            println!(
                "foliage: the plants' cards drawn as quads, four corners a card ({QUADS_LEVER})"
            );
        }
        on
    })
}

/// **The quads' index pattern**: `cards` cards of four corners each, two
/// triangles a card, `0 1 2` and `0 2 3` (`Mesh::quad`'s order).
#[must_use]
pub fn quad_pattern(cards: u32) -> Vec<u32> {
    (0..cards)
        .flat_map(|c| {
            let b = c * 4;
            [b, b + 1, b + 2, b, b + 2, b + 3]
        })
        .collect()
}

/// `MERCS_FOLIAGE_PADDING=skip`: **a padded corner leaves at once** (the
/// android lane's Mali work, 2026-11-28). Every plant of a class is drawn
/// with its class's largest corner count, a smaller kind's mesh padded with
/// corners at its foot (a tuft of 8 triangles runs a class's 12), and a
/// padded corner was placed, lit and fogged as a real one, to make triangles
/// of no area. Under the lever the library marks a padded corner (its sway
/// weight [`PADDING_SWAY`]: a real one is never below 0) and each pass's
/// vertex stage sends it off the screen before placing it. No pixel was
/// ever drawn from one, so the picture is the same. Off by default until it
/// is measured.
pub const PADDING_LEVER: &str = "MERCS_FOLIAGE_PADDING";

/// The sway weight that marks a padded corner under [`PADDING_LEVER`].
pub const PADDING_SWAY: f32 = -1.0;

/// Whether [`PADDING_LEVER`] says `skip`, said once.
#[must_use]
pub fn skip_padding() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| {
        let on = std::env::var(PADDING_LEVER).is_ok_and(|v| v.trim().eq_ignore_ascii_case("skip"));
        if on {
            println!("foliage: a padded corner leaves before it is placed ({PADDING_LEVER}=skip)");
        }
        on
    })
}

/// Under [`PADDING_LEVER`]: whether a corner is padding, read where
/// `foliage_place` reads it.
const PADDING_FN: &str = "
// A padded corner (`MERCS_FOLIAGE_PADDING=skip`): its sway weight below 0.
fn foliage_padded(index: u32, plant: FoliagePlant) -> bool {
    let stride = u32(foliage_cell.size.w);
    let base = (u32(foliage_cell.shadow.y) + plant.pack.y * stride + index) * 3u;
    return foliage_mesh[base].w < 0.0;
}
";

/// Under [`PADDING_LEVER`], first in `vs_foliage` and `vs_foliage_depth`.
const PADDING_SKIP: &str = "if foliage_padded(index, plant) {
        out.clip = FOLIAGE_OFF_SCREEN;
        return out;
    }
    ";

/// Under [`PADDING_LEVER`], first in `vs_foliage_shadow`.
const PADDING_SHADOW: &str = "if foliage_padded(index, plant) {
        var padded: FoliageShadowVaryings;
        padded.clip = FOLIAGE_OFF_SCREEN;
        padded.left = 1.0;
        return padded;
    }
    ";

fn cells_buffer(device: &wgpu::Device, size: u64) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("foliage cells"),
        size,
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

impl Hardware {
    /// **Take the foliage's meshes** and make its pipelines, beside the
    /// dressing's meshes and materials already held. `false` (and nothing
    /// held) without them, with a library of no corners, or where the
    /// device refuses a pipeline.
    pub fn upload_foliage(&mut self, library: &FoliageLibrary<'_>) -> bool {
        self.foliage = None;
        let Some(dressing) = &self.instanced else {
            return false;
        };
        let per = FOLIAGE_CORNER_FLOATS;
        if library.corners.is_empty() || library.corners.len() % per != 0 {
            return false;
        }
        let device = &self.gpu.device;
        device.push_error_scope(wgpu::ErrorFilter::Validation);
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("foliage"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: true,
                        min_binding_size: NonZeroU64::new(CELL_SIZE),
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::VERTEX,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Storage { read_only: true },
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::VERTEX,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Uint,
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
            ],
        });
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("foliage.wgsl"),
            source: wgpu::ShaderSource::Wgsl(
                shader_source(self.gpu.look.linear_light(), image_look::exposure()).into(),
            ),
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("foliage"),
            bind_group_layouts: &[dressing.layout(), dressing.material_layout(), &layout],
            push_constant_ranges: &[],
        });
        let buffers = [wgpu::VertexBufferLayout {
            array_stride: FOLIAGE_PLANT_BYTES as u64,
            step_mode: wgpu::VertexStepMode::Instance,
            attributes: &PLANT_ATTRIBUTES,
        }];
        let primitive = wgpu::PrimitiveState {
            topology: wgpu::PrimitiveTopology::TriangleList,
            cull_mode: None,
            ..wgpu::PrimitiveState::default()
        };
        // Under `DEPTH_LEVER` the plants' depth is in the buffer before their
        // colour: their colour pass meets it Equal, writing nothing more.
        let depth_first = depth_first() != Depth::Off;
        let make = |label: &str, vertex: &str, fragment: &str, pass: Pass| {
            let shadow = pass == Pass::Shadows;
            let (depth_write_enabled, depth_compare) = match pass {
                Pass::Shadows => (false, wgpu::CompareFunction::LessEqual),
                Pass::Depth => (true, wgpu::CompareFunction::LessEqual),
                Pass::Plants if depth_first => (false, wgpu::CompareFunction::Equal),
                Pass::Plants => (true, wgpu::CompareFunction::LessEqual),
            };
            device.render_pipeline_cached(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(&pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &module,
                    entry_point: Some(vertex),
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                    buffers: &buffers,
                },
                primitive,
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: DEPTH_FORMAT,
                    depth_write_enabled,
                    depth_compare,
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
                        // A shadow multiplies the ground under it.
                        blend: shadow.then_some(wgpu::BlendState {
                            color: wgpu::BlendComponent {
                                src_factor: wgpu::BlendFactor::Dst,
                                dst_factor: wgpu::BlendFactor::Zero,
                                operation: wgpu::BlendOperation::Add,
                            },
                            alpha: wgpu::BlendComponent {
                                src_factor: wgpu::BlendFactor::Zero,
                                dst_factor: wgpu::BlendFactor::One,
                                operation: wgpu::BlendOperation::Add,
                            },
                        }),
                        write_mask: match pass {
                            Pass::Shadows => wgpu::ColorWrites::COLOR,
                            Pass::Depth => wgpu::ColorWrites::empty(),
                            Pass::Plants => wgpu::ColorWrites::ALL,
                        },
                    })],
                }),
                multiview: None,
                cache: None,
            })
        };
        let plants = make("foliage", "vs_foliage", "fs_foliage", Pass::Plants);
        let shadows = make(
            "foliage shadows",
            "vs_foliage_shadow",
            "fs_foliage_shadow",
            Pass::Shadows,
        );
        let depth = depth_first.then(|| {
            make(
                "foliage depth",
                "vs_foliage_depth",
                "fs_foliage_depth",
                Pass::Depth,
            )
        });
        let bytes: Vec<u8> = library
            .corners
            .iter()
            .flat_map(|f| f.to_le_bytes())
            .collect();
        let mesh = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("foliage meshes"),
            size: bytes.len() as u64,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        self.gpu.queue.write_buffer(&mesh, 0, &bytes);
        // Under `QUADS_LEVER`, the pattern for as many cards as the whole
        // library holds: no class's stride is longer.
        let quads = quads().then(|| {
            #[allow(clippy::cast_possible_truncation)]
            let pattern = quad_pattern((library.corners.len() / per / 4).max(1) as u32);
            let bytes: Vec<u8> = pattern.iter().flat_map(|i| i.to_le_bytes()).collect();
            let buffer = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("foliage quads"),
                size: bytes.len() as u64,
                usage: wgpu::BufferUsages::INDEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            self.gpu.queue.write_buffer(&buffer, 0, &bytes);
            buffer
        });
        let cells = cells_buffer(device, 64 * CELL_SLOT);
        // Blank: a texture is made zeroed, and a zero stamp is never.
        let wear = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("foliage wear"),
            size: wgpu::Extent3d {
                width: FOLIAGE_WEAR_SIDE,
                height: FOLIAGE_WEAR_SIDE,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rg16Uint,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let wear_view = wear.create_view(&wgpu::TextureViewDescriptor::default());
        let group = group(device, &layout, &cells, &mesh, &wear_view);
        let material = dressing.material_index(library.material);
        if let Some(error) = block_on(device.pop_error_scope()) {
            println!("foliage: the device refused its pipelines: {error}");
            return false;
        }
        self.foliage = Some(Foliage {
            plants,
            shadows,
            depth,
            quads,
            layout,
            group,
            cells,
            mesh,
            wear,
            wear_view,
            material,
            held: HashMap::new(),
        });
        true
    }

    /// Record one view's cells: the dressing's frame block for the view, a
    /// slot of terms a cell, and a cell's plants taken the first time its
    /// key is seen.
    pub(super) fn record_foliage(
        &mut self,
        frame: &ResidentWorldFrame<'_>,
        wind: Wind,
        terms: &FoliageTerms,
        cells: &[FoliageCell<'_>],
    ) -> bool {
        let mask = self.mask_sheen_plants();
        let (Some(dressing), Some(foliage)) = (&self.instanced, &mut self.foliage) else {
            return false;
        };
        if cells.is_empty() {
            return false;
        }
        let mut ground = *dressing.ground();
        ground[15] = f32::from(u8::from(mask));
        let floats = instanced::frame_floats(
            frame,
            wind,
            self.viewport.depth_range,
            &self.lamps,
            &self.shadow.floats_for("dressing"),
            &ground,
        );
        let at = self.pass.instanced.push_frame(&floats);
        #[allow(clippy::cast_precision_loss)]
        let half_height = self.viewport.size().1 as f32 * 0.5;
        let pending = &mut self.pass.foliage;
        let mut draws = Vec::with_capacity(cells.len());
        for cell in cells {
            let held = match foliage.held.entry(cell.key) {
                std::collections::hash_map::Entry::Occupied(held) => held.into_mut(),
                std::collections::hash_map::Entry::Vacant(vacant) => {
                    let count = cell.plants.len() / FOLIAGE_PLANT_BYTES;
                    if count == 0 {
                        continue;
                    }
                    let bytes = &cell.plants[..count * FOLIAGE_PLANT_BYTES];
                    let buffer = self.gpu.device.create_buffer(&wgpu::BufferDescriptor {
                        label: Some("foliage cell"),
                        size: bytes.len() as u64,
                        usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                        mapped_at_creation: false,
                    });
                    self.gpu.queue.write_buffer(&buffer, 0, bytes);
                    #[allow(clippy::cast_possible_truncation)]
                    vacant.insert(Held {
                        buffer,
                        count: count as u32,
                    })
                }
            };
            if held.count == 0 {
                continue;
            }
            let slot = pending.cells.len();
            #[allow(clippy::cast_precision_loss)]
            let floats: [f32; 28] = [
                cell.origin[0],
                cell.origin[1],
                cell.origin[2],
                f32::from(cell.level.min(1)),
                half_height,
                terms.pixels[0],
                terms.pixels[1],
                cell.stride as f32,
                terms.morph[0],
                terms.morph[1],
                cell.reach[0],
                cell.reach[1],
                terms.ground[0],
                terms.ground[1],
                terms.ground[2],
                terms.root,
                terms.shadow,
                cell.first as f32,
                terms.sway,
                cell.window[0],
                cell.per_height[0],
                cell.per_height[1],
                cell.grown,
                cell.window[1],
                terms.wear[0],
                terms.wear[1],
                terms.wear[2],
                terms.wear[3],
            ];
            for f in floats {
                pending.cells.extend_from_slice(&f.to_le_bytes());
            }
            pending.cells.resize(slot + CELL_SLOT as usize, 0);
            #[allow(clippy::cast_possible_truncation)]
            draws.push(Draw {
                key: cell.key,
                slot: slot as u32,
                corners: cell.stride,
                count: cell.count.min(held.count),
                shadows: cell.shadows && terms.shadow > 0.0,
            });
        }
        if draws.is_empty() {
            return false;
        }
        self.pass
            .commands
            .push(Command::Instanced(instanced::Recorded::foliage(
                at,
                Recorded { draws },
            )));
        true
    }

    /// Let the cells under `keys` go.
    pub fn forget_foliage(&mut self, keys: &[u64]) {
        if let Some(foliage) = &mut self.foliage {
            for key in keys {
                foliage.held.remove(key);
            }
        }
    }

    /// **Blocks of the wear's window written** (ADR 0209 sections 10 to
    /// 12): each its first texel and its texels, two `u16` each, row by
    /// row, a square. Nothing without the foliage.
    pub fn write_foliage_wear(&mut self, blocks: &[([u32; 2], Vec<u16>)]) {
        let Some(foliage) = &self.foliage else {
            return;
        };
        for (at, texels) in blocks {
            #[allow(
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss,
                clippy::cast_precision_loss
            )]
            let side = ((texels.len() / 2) as f64).sqrt() as u32;
            if side == 0
                || (side * side * 2) as usize != texels.len()
                || at[0] + side > FOLIAGE_WEAR_SIDE
                || at[1] + side > FOLIAGE_WEAR_SIDE
            {
                continue;
            }
            let bytes: Vec<u8> = texels.iter().flat_map(|t| t.to_le_bytes()).collect();
            self.gpu.queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: &foliage.wear,
                    mip_level: 0,
                    origin: wgpu::Origin3d {
                        x: at[0],
                        y: at[1],
                        z: 0,
                    },
                    aspect: wgpu::TextureAspect::All,
                },
                &bytes,
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(side * 4),
                    rows_per_image: Some(side),
                },
                wgpu::Extent3d {
                    width: side,
                    height: side,
                    depth_or_array_layers: 1,
                },
            );
        }
    }

    /// The cells the device holds (an instrument's count).
    #[must_use]
    pub fn foliage_cells_held(&self) -> usize {
        self.foliage.as_ref().map_or(0, |f| f.held.len())
    }

    /// Put the pass's cells' terms in their buffer, growing it and its
    /// group when the pass outgrew it.
    pub(super) fn upload_foliage_pass(&mut self) {
        let Some(foliage) = &mut self.foliage else {
            return;
        };
        let pending = &self.pass.foliage;
        if pending.cells.is_empty() {
            return;
        }
        let device = &self.gpu.device;
        if pending.cells.len() as u64 > foliage.cells.size() {
            foliage.cells = cells_buffer(device, (pending.cells.len() as u64).next_power_of_two());
            foliage.group = group(
                device,
                &foliage.layout,
                &foliage.cells,
                &foliage.mesh,
                &foliage.wear_view,
            );
        }
        self.gpu
            .queue
            .write_buffer(&foliage.cells, 0, &pending.cells);
    }

    /// Replay one recorded call's cells in the world's render pass, the
    /// dressing's frame block at `frame`: the shadows, then the plants.
    pub(super) fn encode_foliage(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        dressing: &instanced::Instanced,
        frame: u32,
        recorded: &Recorded,
    ) {
        let pass = &mut crate::hardware::pass_census::In::new(pass, "foliage encode_foliage");
        let Some(foliage) = &self.foliage else {
            return;
        };
        pass.set_bind_group(0, dressing.group(), &[frame]);
        pass.set_bind_group(1, dressing.material_group(foliage.material), &[]);
        if let Some(quads) = &foliage.quads {
            pass.set_index_buffer(quads.slice(..), wgpu::IndexFormat::Uint32);
        }
        let (mut drawn, mut plants) = (0u32, 0u64);
        for step in [Pass::Depth, Pass::Shadows, Pass::Plants] {
            let pipeline = match step {
                Pass::Depth => match &foliage.depth {
                    Some(depth) => depth,
                    None => continue,
                },
                Pass::Shadows => &foliage.shadows,
                Pass::Plants => &foliage.plants,
            };
            pass.set_pipeline(pipeline);
            let shadows = step == Pass::Shadows;
            for draw in &recorded.draws {
                if shadows && !draw.shadows {
                    continue;
                }
                let Some(held) = foliage.held.get(&draw.key) else {
                    continue;
                };
                pass.set_bind_group(2, &foliage.group, &[draw.slot]);
                pass.set_vertex_buffer(0, held.buffer.slice(..));
                let instances = 0..draw.count.min(held.count);
                if foliage.quads.is_some() {
                    // A kind's stride is its cards' corners, four a card,
                    // and the pattern draws six a card.
                    pass.draw_indexed(0..draw.corners / 4 * 6, 0, instances);
                } else {
                    pass.draw(0..draw.corners, instances);
                }
                drawn += 1;
                if step == Pass::Plants {
                    plants += u64::from(draw.count);
                }
            }
        }
        #[allow(clippy::cast_precision_loss)]
        {
            crate::lit_split::tally("n: draws foliage", f64::from(drawn));
            crate::lit_split::tally("n: foliage plants", plants as f64);
        }
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    /// A shader the device refuses draws nothing, without a word: the
    /// module is parsed and validated here, in each light space, and its
    /// cell block is the size the slots are written at.
    pub(crate) fn the_foliage_shader_validates_and_its_cell_is_the_slots_size() {
        for (linear, exposure, depth_first, padding) in [
            (false, 0.0, Depth::Off, false),
            (true, 0.0, Depth::Off, false),
            (true, -1.0, Depth::Off, false),
            (true, 1.25, Depth::Off, false),
            (false, 0.0, Depth::On, false),
            (true, 0.0, Depth::On, false),
            (false, 0.0, Depth::Bare, false),
            (true, 0.0, Depth::Bare, false),
            (true, 0.0, Depth::Off, true),
            (true, 0.0, Depth::On, true),
            (false, 0.0, Depth::Bare, true),
        ] {
            let source = source_with(linear, exposure, depth_first, padding);
            assert!(!source.contains("{{"), "a mark left ({linear}, {exposure})");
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
                    (Some(name), wgpu::naga::TypeInner::Struct { span, .. })
                        if name == "FoliageCell" =>
                    {
                        Some(*span)
                    }
                    _ => None,
                })
                .expect("a FoliageCell struct");
            assert_eq!(u64::from(span), CELL_SIZE);
            for entry in [
                "vs_foliage",
                "fs_foliage",
                "vs_foliage_shadow",
                "fs_foliage_shadow",
            ] {
                assert!(
                    module.entry_points.iter().any(|e| e.name == entry),
                    "no entry point {entry}"
                );
            }
            // The depth pass's entry points and the invariant positions only
            // under the lever: off, the foliage's text is as it was.
            let foliage = &source[source
                .find("struct FoliageCell")
                .expect("the foliage's text")..];
            let has_depth = module
                .entry_points
                .iter()
                .any(|e| e.name == "vs_foliage_depth" || e.name == "fs_foliage_depth");
            assert_eq!(has_depth, depth_first != Depth::Off);
            assert_eq!(
                foliage.matches("@invariant @builtin(position)").count(),
                if depth_first == Depth::Off { 0 } else { 2 }
            );
            // Each vertex entry's padding test only under its lever.
            let skips = if depth_first == Depth::Off { 2 } else { 3 };
            assert_eq!(
                foliage.matches("if foliage_padded(index, plant)").count(),
                if padding { skips } else { 0 }
            );
            // Only `bare` takes the colour pass's discard away.
            assert_eq!(
                foliage.contains("!FOLIAGE_DEPTH_FIRST"),
                depth_first == Depth::Bare
            );
        }
    }

    /// **The plants take the searchlight** (the trees and rocks do): the
    /// plants' vertex stage adds the searchlight's term to the light it
    /// hands the fragment, at the plant's middle by the ground's normal, as
    /// it reads the key light's shadow; and the module validates with it.
    #[test]
    fn searchlight_reaches_the_foliage() {
        let source = source_with(true, 0.0, Depth::Off, false);
        let vertex = &source[source
            .find("fn vs_foliage(")
            .expect("the plants' vertex stage")..];
        let vertex = &vertex[..vertex.find("\n}\n").expect("its end")];
        assert!(
            vertex.contains("fixed += searchlight(frame.shadow, middle, n);"),
            "the plants' light takes the searchlight"
        );
        let module = wgpu::naga::front::wgsl::parse_str(&source).expect("parses");
        wgpu::naga::valid::Validator::new(
            wgpu::naga::valid::ValidationFlags::all(),
            wgpu::naga::valid::Capabilities::all(),
        )
        .validate(&module)
        .expect("validates");
    }

    #[test]
    fn the_depth_levers_words() {
        assert_eq!(depth_from(None), Depth::Off);
        assert_eq!(depth_from(Some("on")), Depth::On);
        assert_eq!(depth_from(Some(" ON ")), Depth::On);
        assert_eq!(depth_from(Some("bare")), Depth::Bare);
        for word in ["off", "0", "1", "yes", ""] {
            assert_eq!(depth_from(Some(word)), Depth::Off, "{word}");
        }
    }

    #[test]
    fn a_plants_record_is_its_attributes() {
        let end = PLANT_ATTRIBUTES
            .iter()
            .map(|a| a.offset + a.format.size())
            .max()
            .unwrap_or(0);
        assert!(end <= FOLIAGE_PLANT_BYTES as u64, "{end}");
        assert_eq!(FOLIAGE_PLANT_BYTES % 4, 0);
    }
}
