//! **The instrument canvas drawn by the device** (`docs/PLAN_ENHANCED_HUD.md`,
//! steps E1 and E2): the packed instances `crate::instrument` records, one
//! quad each, drawn in one call into the frame after the boundary, as the
//! recovered HUD's are (`super::hud`), or into the cockpit interior's screen
//! atlas, each screen a viewport of it, its finer levels made again after.
//!
//! **Self-contained**, as [`super::interior`] is (the examples include
//! `hardware.rs` by path): it takes bytes, a stride of [`STRIDE`] an
//! instance, the panels' inverse homographies, three rows of four a panel
//! (at most [`MAX_PANELS`]), and the glyph cache's texels, [`ATLAS_SIDE`] a
//! side, uploaded only when their revision changes. The shader
//! (`instrument.wgsl`) covers each pixel by `instrument::coverage`'s own
//! functions; the headless test at the foot of `crate::instrument` holds
//! the two backends to each other.
#![allow(dead_code)] // the examples include `hardware.rs` by path and draw no instruments
use crate::hardware::pipeline_cache::CachedPipelines as _;
use std::num::NonZeroU64;

use mercs_render::device::InstrumentMapFormat;

use super::gpu_timer::Part;
use super::{FRAME_FORMAT, Gpu, Hardware, block_on};

const SHADER: &str = include_str!("instrument.wgsl");
/// An instance's bytes: its quad, eight numbers, its shape, colour and
/// panel.
pub const STRIDE: usize = 60;
/// The most panels a drawing may use, the flat one among them.
pub const MAX_PANELS: usize = 64;
/// A drawing's block: its target's size and where it stands in the
/// texture drawn into, then each panel's three rows; and the slot a
/// drawing's block takes, a draw choosing its own by offset.
const FRAME_SIZE: u64 = 16 + MAX_PANELS as u64 * 48;
const FRAME_SLOT: u64 = FRAME_SIZE.div_ceil(256) * 256;

/// **One screen of the cockpit drawn by the canvas**: where in the screen
/// atlas (`[x, y, width, height]`, texels of its finest level), and its
/// instances and panels, packed, in the screen's own pixels.
pub struct ScreenDraw<'a> {
    pub rect: [u32; 4],
    pub instances: &'a [u8],
    pub panels: &'a [u8],
    /// **How many of `instances` are the screen's still ground** (K8, the
    /// dash radar's page black and field, [`STILL`]): drawn into the still
    /// canvas when their bytes change, copied from it under the rest every
    /// frame. 0 for none.
    pub still: usize,
}

/// **The still grounds** (K8, `crate::radar_map::canvas`'s `still`): a
/// screen's leading instances that stand from frame to frame are drawn
/// into a canvas of their own only when their bytes (and the panels they
/// stand on, and the glyphs or the map where they read them) change, and
/// copied from it into the screen atlas each frame in place of being drawn;
/// the rest is drawn over them as before. The same pixels: the ground's
/// first instance fills the whole screen opaque
/// (`crate::instrument::Canvas::hold_still`), so what is kept never depends
/// on what lay under it. The device's counts take the still canvas's
/// drawing as `interior_screens_still` and the rest of such a screen as
/// `interior_screens_radar`.
const STILL: &str = "interior_screens_still";
const STILL_REST: &str = "interior_screens_radar";

/// Both cache keys start with the rectangle. Reserve the full instance and
/// panel payload and up to four u64s (length, glyph revision and map pair).
/// A still ground only appends the panels and revisions it actually uses.
fn key_prefix(d: &ScreenDraw<'_>, instance_bytes: usize) -> Vec<u8> {
    let mut key = Vec::with_capacity(
        size_of::<[u32; 4]>() + size_of::<[u64; 4]>() + instance_bytes + d.panels.len(),
    );
    for word in d.rect {
        key.extend_from_slice(&word.to_le_bytes());
    }
    key
}

/// **What a still ground is drawn from** ([`ScreenDraw::still`]): its
/// rectangle, its `n` instances' bytes, the panels they stand on, and the
/// glyphs' and the map's revisions where it reads them (the map's with its
/// glyph cache's id, `[atlas, revision]`).
fn still_key(d: &ScreenDraw<'_>, n: usize, glyphs: u64, map: [u64; 2]) -> Vec<u8> {
    let bytes = &d.instances[..n * STRIDE];
    let mut key = key_prefix(d, bytes.len());
    key.extend_from_slice(&(n as u64).to_le_bytes());
    key.extend_from_slice(bytes);
    let word = |i: &[u8], at: usize| u32::from_le_bytes([i[at], i[at + 1], i[at + 2], i[at + 3]]);
    let mut panels: Vec<u32> = bytes.chunks_exact(STRIDE).map(|i| word(i, 56)).collect();
    panels.sort_unstable();
    panels.dedup();
    for p in panels {
        let at = p as usize * 48;
        key.extend_from_slice(d.panels.get(at..at + 48).unwrap_or(&[]));
    }
    let kinds: Vec<u32> = bytes.chunks_exact(STRIDE).map(|i| word(i, 48)).collect();
    if kinds.contains(&5) {
        key.extend_from_slice(&glyphs.to_le_bytes());
    }
    if kinds.contains(&6) {
        for word in map {
            key.extend_from_slice(&word.to_le_bytes());
        }
    }
    key
}

/// A drawing's block: its target's size, where it stands in the texture
/// drawn into, and its panels' packed bytes.
type Block<'a> = ((u32, u32), (u32, u32), &'a [u8]);

/// The pipeline, the glyph cache as the device holds it, and the buffers.
pub(super) struct InstrumentGpu {
    pipeline: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    frame: wgpu::Buffer,
    atlas: wgpu::Texture,
    atlas_view: wgpu::TextureView,
    atlas_revision: u64,
    /// **The map layer** (`instrument::MAP`): two channels a texel, made
    /// at the layer's size, 1 by 1 until one comes; one channel, or BC4
    /// blocks of one, as `map_format` says.
    map: wgpu::Texture,
    map_view: wgpu::TextureView,
    /// The glyph cache and revision the map was uploaded from (both 0
    /// for none), and this store's own id, unique in the process
    /// (`Device::instrument_map_held`: the client frees its texels once
    /// the store holds them).
    map_atlas: u64,
    map_revision: u64,
    map_store: u64,
    map_format: InstrumentMapFormat,
    instances: wgpu::Buffer,
    bindings: wgpu::BindGroup,
    /// **Each screen's canvas as last drawn** (K7, [`CANVAS_CACHE`]): a copy
    /// of the screen atlas's finest level taken after the canvas and before
    /// the dash's models, and what each rectangle there was drawn from.
    canvas_cache: Option<wgpu::Texture>,
    canvas_keys: Vec<([u32; 4], Vec<u8>)>,
    /// **Each screen's still ground as last drawn** (K8, [`STILL`]): a
    /// texture holding the screens' rectangles, drawn into, and what each
    /// rectangle there was drawn from.
    still_canvas: Option<(wgpu::Texture, wgpu::TextureView)>,
    still_keys: Vec<([u32; 4], Vec<u8>)>,
}

/// **`MERCS_COCKPIT_CANVAS_CACHE=off|on`** (K7): a screen handed to the
/// device again with the same canvas (its instances, panels, rectangle,
/// glyphs and map layer to the byte), redrawn only because a turning model
/// or a camera's picture stands on it, has its canvas copied back from the
/// copy taken when it was last drawn, in place of drawing it again. On by
/// default; `off` draws every canvas handed over, as before.
pub const CANVAS_CACHE: &str = "MERCS_COCKPIT_CANVAS_CACHE";

fn canvas_cache_on() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| {
        !std::env::var(CANVAS_CACHE).is_ok_and(|v| v.trim().eq_ignore_ascii_case("off"))
    })
}

/// A rectangle of one texture copied to the same place in another.
fn copy_rect(
    encoder: &mut wgpu::CommandEncoder,
    from: &wgpu::Texture,
    to: &wgpu::Texture,
    [x, y, w, h]: [u32; 4],
) {
    fn at(texture: &wgpu::Texture, x: u32, y: u32) -> wgpu::TexelCopyTextureInfo<'_> {
        wgpu::TexelCopyTextureInfo {
            texture,
            mip_level: 0,
            origin: wgpu::Origin3d { x, y, z: 0 },
            aspect: wgpu::TextureAspect::All,
        }
    }
    encoder.copy_texture_to_texture(
        at(from, x, y),
        at(to, x, y),
        wgpu::Extent3d {
            width: w,
            height: h,
            depth_or_array_layers: 1,
        },
    );
}

/// The map layer's texture, `size` texels of two channels, or of one for
/// `r8` and `bc4` (`radar_map`'s `MERCS_RADAR_MAP_FORMAT`; `size` already
/// whole blocks for BC4).
fn map_texture(gpu: &Gpu, size: [u32; 2], format: InstrumentMapFormat) -> wgpu::Texture {
    gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("instruments map"),
        size: wgpu::Extent3d {
            width: size[0].max(1),
            height: size[1].max(1),
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: match format {
            InstrumentMapFormat::Rg8 => wgpu::TextureFormat::Rg8Unorm,
            InstrumentMapFormat::R8 => wgpu::TextureFormat::R8Unorm,
            InstrumentMapFormat::Bc4 => wgpu::TextureFormat::Bc4RUnorm,
        },
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    })
}

impl InstrumentGpu {
    fn new(gpu: &Gpu) -> Result<Self, String> {
        let device = &gpu.device;
        device.push_error_scope(wgpu::ErrorFilter::Validation);
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("instruments"),
            source: wgpu::ShaderSource::Wgsl(SHADER.into()),
        });
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("instruments"),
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
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: false },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: false },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
            ],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("instruments"),
            bind_group_layouts: &[&layout],
            push_constant_ranges: &[],
        });
        let attributes = wgpu::vertex_attr_array![
            0 => Float32x4,
            1 => Float32x4,
            2 => Float32x4,
            3 => Uint32,
            4 => Uint32,
            5 => Uint32,
        ];
        // Premultiplied, source over, in the target's bytes: the frame and
        // the screen atlas's finest level are both `Rgba8Unorm`.
        let over = wgpu::BlendComponent {
            src_factor: wgpu::BlendFactor::One,
            dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
            operation: wgpu::BlendOperation::Add,
        };
        let pipeline = device.render_pipeline_cached(&wgpu::RenderPipelineDescriptor {
            label: Some("instruments"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("vs_instrument"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                buffers: &[wgpu::VertexBufferLayout {
                    array_stride: STRIDE as u64,
                    step_mode: wgpu::VertexStepMode::Instance,
                    attributes: &attributes,
                }],
            },
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                cull_mode: None,
                ..wgpu::PrimitiveState::default()
            },
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("fs_instrument"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: FRAME_FORMAT,
                    blend: Some(wgpu::BlendState {
                        color: over,
                        alpha: over,
                    }),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview: None,
            cache: None,
        });
        let frame = Self::frame_buffer(gpu, 16);
        let atlas = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("instruments glyphs"),
            size: wgpu::Extent3d {
                width: ATLAS_SIDE,
                height: ATLAS_SIDE,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::R8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let atlas_view = atlas.create_view(&wgpu::TextureViewDescriptor::default());
        let map = map_texture(gpu, [1, 1], InstrumentMapFormat::Rg8);
        let map_view = map.create_view(&wgpu::TextureViewDescriptor::default());
        let instances = Self::instance_buffer(gpu, 4096);
        let bindings = Self::bind(gpu, &layout, &frame, &atlas_view, &map_view);
        if let Some(error) = block_on(device.pop_error_scope()) {
            return Err(format!("the instruments' pipeline was refused: {error}"));
        }
        Ok(Self {
            pipeline,
            layout,
            frame,
            atlas,
            atlas_view,
            atlas_revision: 0,
            map,
            map_view,
            map_atlas: 0,
            map_revision: 0,
            map_store: {
                static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
                NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
            },
            map_format: InstrumentMapFormat::Rg8,
            instances,
            bindings,
            canvas_cache: None,
            canvas_keys: Vec::new(),
            still_canvas: None,
            still_keys: Vec::new(),
        })
    }

    fn frame_buffer(gpu: &Gpu, slots: u64) -> wgpu::Buffer {
        gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("instruments frame"),
            size: slots * FRAME_SLOT,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        })
    }

    fn bind(
        gpu: &Gpu,
        layout: &wgpu::BindGroupLayout,
        frame: &wgpu::Buffer,
        atlas: &wgpu::TextureView,
        map: &wgpu::TextureView,
    ) -> wgpu::BindGroup {
        gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("instruments"),
            layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                        buffer: frame,
                        offset: 0,
                        size: NonZeroU64::new(FRAME_SIZE),
                    }),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(atlas),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(map),
                },
            ],
        })
    }

    fn instance_buffer(gpu: &Gpu, instances: usize) -> wgpu::Buffer {
        gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("instruments instances"),
            size: (instances * STRIDE) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        })
    }

    /// Make ready for `drawings` drawings of `instances` bytes in all: the
    /// glyphs uploaded where their revision moved, and the map layer where
    /// its did, the buffers grown, and each drawing's block written into its
    /// slot (`size`, `origin`, its panels' bytes).
    fn prepare(
        &mut self,
        gpu: &Gpu,
        atlas: &[u8],
        revision: u64,
        map: Option<&mercs_render::device::InstrumentMap<'_>>,
        instances: &[u8],
        blocks: &[Block<'_>],
    ) {
        if let Some(map) = map.filter(|m| {
            (m.atlas, m.revision) != (self.map_atlas, self.map_revision)
                && m.width > 0
                && m.height > 0
                && m.texels.len() == m.format.bytes([m.width, m.height])
                // BC4 only where the device takes it (the bake falls back
                // to `r8` where not, `radar_map`).
                && (m.format != InstrumentMapFormat::Bc4
                    || gpu
                        .device
                        .features()
                        .contains(wgpu::Features::TEXTURE_COMPRESSION_BC))
        }) {
            let held = self.map.size();
            let [width, height] = map.format.padded([map.width, map.height]);
            if held.width != width || held.height != height || self.map_format != map.format {
                self.map = map_texture(gpu, [width, height], map.format);
                self.map_format = map.format;
                self.map_view = self
                    .map
                    .create_view(&wgpu::TextureViewDescriptor::default());
                self.bindings = Self::bind(
                    gpu,
                    &self.layout,
                    &self.frame,
                    &self.atlas_view,
                    &self.map_view,
                );
            }
            gpu.queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: &self.map,
                    mip_level: 0,
                    origin: wgpu::Origin3d::ZERO,
                    aspect: wgpu::TextureAspect::All,
                },
                map.texels,
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(map.format.rows([map.width, map.height]).0),
                    rows_per_image: Some(map.format.rows([map.width, map.height]).1),
                },
                wgpu::Extent3d {
                    width,
                    height,
                    depth_or_array_layers: 1,
                },
            );
            // `write_texture` has copied the texels by its return: the
            // caller may free its own.
            self.map_atlas = map.atlas;
            self.map_revision = map.revision;
        }
        if self.atlas_revision != revision {
            gpu.queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: &self.atlas,
                    mip_level: 0,
                    origin: wgpu::Origin3d::ZERO,
                    aspect: wgpu::TextureAspect::All,
                },
                atlas,
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(ATLAS_SIDE),
                    rows_per_image: Some(ATLAS_SIDE),
                },
                wgpu::Extent3d {
                    width: ATLAS_SIDE,
                    height: ATLAS_SIDE,
                    depth_or_array_layers: 1,
                },
            );
            self.atlas_revision = revision;
        }
        let slots = blocks.len() as u64;
        if self.frame.size() < slots * FRAME_SLOT {
            self.frame = Self::frame_buffer(gpu, slots.next_power_of_two());
            self.bindings = Self::bind(
                gpu,
                &self.layout,
                &self.frame,
                &self.atlas_view,
                &self.map_view,
            );
        }
        let mut uniform = Vec::with_capacity((slots * FRAME_SLOT) as usize);
        for (size, origin, panels) in blocks {
            let at = uniform.len();
            for f in [
                size.0 as f32,
                size.1 as f32,
                origin.0 as f32,
                origin.1 as f32,
            ] {
                uniform.extend_from_slice(&f.to_le_bytes());
            }
            uniform.extend_from_slice(panels);
            uniform.resize(at + FRAME_SLOT as usize, 0);
        }
        gpu.queue.write_buffer(&self.frame, 0, &uniform);
        if self.instances.size() < instances.len() as u64 {
            self.instances =
                Self::instance_buffer(gpu, (instances.len() / STRIDE).next_power_of_two());
        }
        if !instances.is_empty() {
            gpu.queue.write_buffer(&self.instances, 0, instances);
        }
    }
}

/// Whether packed bytes are the canvas's.
fn valid(instances: &[u8], panels: &[u8]) -> bool {
    instances.len() % STRIDE == 0 && panels.len() % 48 == 0 && panels.len() <= MAX_PANELS * 48
}

impl Hardware {
    /// **The instruments' pipeline and atlas made**, once; at load by
    /// [`Hardware::warm_up`], or by the first frame that draws them.
    pub(super) fn instruments_store(&mut self) -> Result<(), String> {
        if self.instruments.is_none() {
            self.instruments = Some(InstrumentGpu::new(&self.gpu)?);
        }
        Ok(())
    }

    /// **The map layer the instruments' store holds**
    /// (`Device::instrument_map_held`); before the store is made, none
    /// (store, atlas and revision 0: no store's id is 0). **Not `None`**
    /// (R1, 2026-11-01): the client asks before it draws the screens, and
    /// a device that has drawn none yet (the VR tests' eye drawn alone on
    /// a device of its own) must say it lacks a freed map then, or
    /// its first frame draws the radar without its contours.
    pub(super) fn instrument_map_held_by_store(
        &self,
    ) -> Option<mercs_render::device::InstrumentMapHeld> {
        Some(self.instruments.as_ref().map_or(
            mercs_render::device::InstrumentMapHeld {
                store: 0,
                atlas: 0,
                revision: 0,
            },
            |held| mercs_render::device::InstrumentMapHeld {
                store: held.map_store,
                atlas: held.map_atlas,
                revision: held.map_revision,
            },
        ))
    }

    /// **The instruments drawn straight into the frame**, after the
    /// boundary: `instances` packed as `crate::instrument::pack` packs them,
    /// on the `panels` `crate::instrument::pack_panels` packs, over the
    /// frame as it stands, the glyph cache's `atlas` uploaded when
    /// `revision` is not the one the device holds. Returns how many were
    /// drawn.
    pub fn record_instruments(
        &mut self,
        instances: &[u8],
        panels: &[u8],
        atlas: &[u8],
        revision: u64,
    ) -> Result<usize, String> {
        if !self.begun {
            return Err("the instruments came with no frame begun".into());
        }
        if !valid(instances, panels) || atlas.len() != (ATLAS_SIDE * ATLAS_SIDE) as usize {
            return Err("the instruments' bytes are not the device's".into());
        }
        self.instruments_store()?;
        let size = (self.width, self.height);
        let gpu = &self.gpu;
        let held = self.instruments.as_mut().unwrap();
        held.prepare(
            gpu,
            atlas,
            revision,
            None,
            instances,
            &[(size, (0, 0), panels)],
        );
        let count = instances.len() / STRIDE;
        if count == 0 {
            return Ok(0);
        }
        let mut encoder = gpu
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("instruments"),
            });
        gpu.timer.open(&mut encoder, Part::Hud);
        {
            let pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("instruments"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &self.frames.views[self.frames.current],
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Load,
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
            });
            let mut pass =
                crate::hardware::pass_census::Pass::new(pass, "instrument record_instruments pass");
            pass.set_pipeline(&held.pipeline);
            pass.set_bind_group(0, &held.bindings, &[0]);
            pass.set_vertex_buffer(0, held.instances.slice(..instances.len() as u64));
            pass.draw(0..6, 0..count as u32);
        }
        gpu.timer.close(&mut encoder);
        gpu.queue.submit([encoder.finish()]);
        self.passes += 1;
        Ok(count)
    }

    /// **The cockpit's screens drawn by the canvas** (step E2): each draw's
    /// instances over its rectangle of the interior's screen atlas, a
    /// viewport of it, in one pass; then the finer levels under every
    /// rectangle made again. A draw whose rectangle leaves the atlas, or
    /// whose bytes are not the canvas's, is skipped. **The dash's 3D
    /// models** (`dolls`, E5) are drawn after the canvas, each over its
    /// rectangle, before the levels; none without the remade models.
    /// Returns how many screens were drawn; none without an interior.
    pub fn record_interior_screens(
        &mut self,
        draws: &[ScreenDraw<'_>],
        dolls: &[mercs_render::device::InteriorDoll],
        feeds: &[mercs_render::device::InteriorFeed],
        atlas: &[u8],
        revision: u64,
        map: Option<&mercs_render::device::InstrumentMap<'_>>,
    ) -> Result<usize, String> {
        let Some(interior) = &self.interior else {
            return Ok(0);
        };
        if atlas.len() != (ATLAS_SIDE * ATLAS_SIDE) as usize {
            return Err("the instruments' glyphs are not the device's".into());
        }
        let (target, (tw, th)) = interior.screen_target();
        let draws: Vec<&ScreenDraw<'_>> = draws
            .iter()
            .filter(|d| {
                let [x, y, w, h] = d.rect;
                w > 0 && h > 0 && x + w <= tw && y + h <= th && valid(d.instances, d.panels)
            })
            .collect();
        if draws.is_empty() {
            return Ok(0);
        }
        // The interior's borrow is still held: the store by its fields.
        if self.instruments.is_none() {
            self.instruments = Some(InstrumentGpu::new(&self.gpu)?);
        }
        let gpu = &self.gpu;
        let held = self.instruments.as_mut().unwrap();
        let mut bytes = Vec::with_capacity(draws.iter().map(|d| d.instances.len()).sum());
        let mut ranges = Vec::with_capacity(draws.len());
        for d in &draws {
            let first = (bytes.len() / STRIDE) as u32;
            bytes.extend_from_slice(d.instances);
            ranges.push(first..(bytes.len() / STRIDE) as u32);
        }
        let blocks: Vec<Block<'_>> = draws
            .iter()
            .map(|d| ((d.rect[2], d.rect[3]), (d.rect[0], d.rect[1]), d.panels))
            .collect();
        held.prepare(gpu, atlas, revision, map, &bytes, &blocks);
        // **What each canvas is drawn from** (K7, [`CANVAS_CACHE`]): its
        // rectangle, instances and panels, and the glyphs and map layer it
        // reads; a screen with no instances is left as it is, as ever, and
        // never kept.
        let reuse = canvas_cache_on();
        // The copies cover the screens' rectangles alone (on the Catapult
        // the atlas's lower part); a rectangle past them makes them again,
        // larger, and their keys go.
        let extent = draws.iter().fold((1, 1), |(w, h), d| {
            (w.max(d.rect[0] + d.rect[2]), h.max(d.rect[1] + d.rect[3]))
        });
        if held
            .canvas_cache
            .as_ref()
            .is_some_and(|c| c.width() < extent.0 || c.height() < extent.1)
        {
            held.canvas_cache = None;
            held.canvas_keys.clear();
        }
        let keys: Vec<Option<Vec<u8>>> = draws
            .iter()
            .zip(&ranges)
            .map(|(d, range)| {
                (reuse && !range.is_empty()).then(|| {
                    let mut key = key_prefix(d, d.instances.len());
                    key.extend_from_slice(&held.atlas_revision.to_le_bytes());
                    key.extend_from_slice(&held.map_atlas.to_le_bytes());
                    key.extend_from_slice(&held.map_revision.to_le_bytes());
                    key.extend_from_slice(&(d.instances.len() as u64).to_le_bytes());
                    key.extend_from_slice(d.instances);
                    key.extend_from_slice(d.panels);
                    key
                })
            })
            .collect();
        let kept: Vec<bool> = draws
            .iter()
            .zip(&keys)
            .map(|(d, key)| {
                key.as_ref().is_some_and(|key| {
                    held.canvas_keys
                        .iter()
                        .any(|(rect, held_key)| *rect == d.rect && held_key == key)
                })
            })
            .collect();
        // **The still grounds** (K8, [`STILL`]): each screen drawn whose
        // leading instances are its still ground, keyed by them; kept where
        // the key is the one its rectangle was last drawn from.
        let still: Vec<u32> = draws
            .iter()
            .zip(&ranges)
            .zip(&kept)
            .map(|((d, range), kept)| {
                if *kept {
                    0
                } else {
                    (d.still as u32).min(range.end - range.start)
                }
            })
            .collect();
        let still_keys: Vec<Option<Vec<u8>>> = draws
            .iter()
            .zip(&still)
            .map(|(d, &n)| {
                (n > 0).then(|| {
                    still_key(
                        d,
                        n as usize,
                        held.atlas_revision,
                        [held.map_atlas, held.map_revision],
                    )
                })
            })
            .collect();
        if held
            .still_canvas
            .as_ref()
            .is_some_and(|(c, _)| c.width() < extent.0 || c.height() < extent.1)
        {
            held.still_canvas = None;
            held.still_keys.clear();
        }
        let still_kept: Vec<bool> = draws
            .iter()
            .zip(&still_keys)
            .map(|(d, key)| {
                key.as_ref().is_some_and(|key| {
                    held.still_keys
                        .iter()
                        .any(|(rect, held_key)| *rect == d.rect && held_key == key)
                })
            })
            .collect();
        let mut encoder = gpu
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("interior screens"),
            });
        gpu.timer.open(&mut encoder, Part::DashCanvas);
        if still_keys.iter().any(Option::is_some) {
            let screens = interior.screen_texture();
            let (canvas, view) = held.still_canvas.get_or_insert_with(|| {
                let texture = gpu.device.create_texture(&wgpu::TextureDescriptor {
                    label: Some("interior screens' still grounds"),
                    size: wgpu::Extent3d {
                        width: extent.0,
                        height: extent.1,
                        depth_or_array_layers: 1,
                    },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format: screens.format(),
                    usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                        | wgpu::TextureUsages::COPY_SRC
                        | wgpu::TextureUsages::COPY_DST,
                    view_formats: &[],
                });
                let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
                (texture, view)
            });
            // The grounds whose key moved, drawn into the still canvas at
            // their rectangles, as they would be into the atlas.
            if still_keys
                .iter()
                .zip(&still_kept)
                .any(|(key, kept)| key.is_some() && !kept)
            {
                let pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("interior screens' still grounds"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view,
                        depth_slice: None,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Load,
                            store: wgpu::StoreOp::Store,
                        },
                    })],
                    depth_stencil_attachment: None,
                    timestamp_writes: None,
                    occlusion_query_set: None,
                });
                let mut pass = crate::hardware::pass_census::Pass::new(
                    pass,
                    "instrument record_interior_screens pass",
                );
                super::gpu_counts::stretch(&gpu.device, &mut pass, STILL);
                pass.set_pipeline(&held.pipeline);
                pass.set_vertex_buffer(0, held.instances.slice(..bytes.len() as u64));
                for (k, (d, range)) in draws.iter().zip(&ranges).enumerate() {
                    if still_keys[k].is_none() || still_kept[k] {
                        continue;
                    }
                    let [x, y, w, h] = d.rect;
                    pass.set_viewport(x as f32, y as f32, w as f32, h as f32, 0.0, 1.0);
                    pass.set_scissor_rect(x, y, w, h);
                    pass.set_bind_group(0, &held.bindings, &[k as u32 * FRAME_SLOT as u32]);
                    pass.draw(0..6, range.start..range.start + still[k]);
                }
                super::gpu_counts::end(&gpu.device, &mut pass);
            }
            // Every ground copied under the rest of its screen.
            for (d, key) in draws.iter().zip(&still_keys) {
                if key.is_some() {
                    copy_rect(&mut encoder, canvas, screens, d.rect);
                }
            }
            for ((d, key), kept) in draws.iter().zip(still_keys).zip(&still_kept) {
                if let (Some(key), false) = (key, kept) {
                    held.still_keys.retain(|(rect, _)| *rect != d.rect);
                    held.still_keys.push((d.rect, key));
                }
            }
        }
        {
            let pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("interior screens"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: target,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Load,
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
            });
            let mut pass = crate::hardware::pass_census::Pass::new(
                pass,
                "instrument record_interior_screens pass",
            );
            // The device's counts (K7): the displays' canvas.
            super::gpu_counts::stretch(&gpu.device, &mut pass, "interior_screens");
            pass.set_pipeline(&held.pipeline);
            if !bytes.is_empty() {
                pass.set_vertex_buffer(0, held.instances.slice(..bytes.len() as u64));
            }
            for (k, (d, range)) in draws.iter().zip(&ranges).enumerate() {
                if range.is_empty() || kept[k] {
                    continue;
                }
                // A screen with a still ground draws the rest over its copy.
                let from = range.start + still[k];
                if from >= range.end {
                    continue;
                }
                let label = if still[k] > 0 {
                    STILL_REST
                } else {
                    "interior_screens"
                };
                super::gpu_counts::stretch(&gpu.device, &mut pass, label);
                let [x, y, w, h] = d.rect;
                pass.set_viewport(x as f32, y as f32, w as f32, h as f32, 0.0, 1.0);
                pass.set_scissor_rect(x, y, w, h);
                pass.set_bind_group(0, &held.bindings, &[k as u32 * FRAME_SLOT as u32]);
                pass.draw(0..6, from..range.end);
            }
            super::gpu_counts::end(&gpu.device, &mut pass);
        }
        // **The canvases kept** (K7): each copied back from its copy, and
        // each drawn copied there, before the dash's models stand on them.
        if reuse && keys.iter().any(Option::is_some) {
            let screens = interior.screen_texture();
            let cache = held.canvas_cache.get_or_insert_with(|| {
                gpu.device.create_texture(&wgpu::TextureDescriptor {
                    label: Some("interior screens' canvases"),
                    size: wgpu::Extent3d {
                        width: extent.0,
                        height: extent.1,
                        depth_or_array_layers: 1,
                    },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format: screens.format(),
                    usage: wgpu::TextureUsages::COPY_SRC | wgpu::TextureUsages::COPY_DST,
                    view_formats: &[],
                })
            });
            for ((d, key), kept) in draws.iter().zip(keys).zip(&kept) {
                let Some(key) = key else {
                    continue;
                };
                if *kept {
                    copy_rect(&mut encoder, cache, screens, d.rect);
                } else {
                    copy_rect(&mut encoder, screens, cache, d.rect);
                    held.canvas_keys.retain(|(rect, _)| *rect != d.rect);
                    held.canvas_keys.push((d.rect, key));
                }
            }
        }
        if !dolls.is_empty() && !self.dolls_refused_reported {
            if self.dolls.is_none() {
                match super::doll::DollGpu::new(gpu) {
                    Ok(held) => self.dolls = Some(held),
                    Err(reason) => {
                        eprintln!(
                            "instruments: the device will not draw the dash's models ({reason})"
                        );
                        self.dolls_refused_reported = true;
                    }
                }
            }
            if let Some(held) = &mut self.dolls {
                gpu.timer.mark(&mut encoder, Part::DashDolls);
                held.encode(gpu, &mut encoder, interior.screen_texture(), target, dolls);
            }
        }
        // **The captured view into its screen** (the ORDNANCE page), after
        // the canvas and the dolls, as much of it as was captured and fits.
        if let Some(feed) = &self.feed {
            gpu.timer.mark(&mut encoder, Part::DashFeed);
            for f in feeds {
                let (w, h) = (f.width.min(feed.width()), f.height.min(feed.height()));
                if w == 0 || h == 0 || f.x + w > tw || f.y + h > th {
                    continue;
                }
                encoder.copy_texture_to_texture(
                    wgpu::TexelCopyTextureInfo {
                        texture: feed,
                        mip_level: 0,
                        origin: wgpu::Origin3d::ZERO,
                        aspect: wgpu::TextureAspect::All,
                    },
                    wgpu::TexelCopyTextureInfo {
                        texture: interior.screen_texture(),
                        mip_level: 0,
                        origin: wgpu::Origin3d {
                            x: f.x,
                            y: f.y,
                            z: 0,
                        },
                        aspect: wgpu::TextureAspect::All,
                    },
                    wgpu::Extent3d {
                        width: w,
                        height: h,
                        depth_or_array_layers: 1,
                    },
                );
            }
        }
        let rects: Vec<[u32; 4]> = draws.iter().map(|d| d.rect).collect();
        gpu.timer.mark(&mut encoder, Part::DashLevels);
        interior.encode_screen_mips(&gpu.queue, &mut encoder, &rects);
        gpu.timer.close(&mut encoder);
        super::gpu_counts::resolve(&gpu.device, &mut encoder);
        gpu.queue.submit([encoder.finish()]);
        super::gpu_counts::read(&gpu.device);
        Ok(draws.len())
    }
}

/// The glyph cache's side, texels.
pub const ATLAS_SIDE: u32 = 2048;

#[cfg(test)]
pub(super) mod tests {
    #[test]
    fn still_key_keeps_the_order_and_only_the_panels_and_revisions_used() {
        use super::{STRIDE, ScreenDraw, still_key};

        let mut instances = [0_u8; STRIDE * 3];
        // Glyph and map share panel 1. Panel 0 belongs only to the live tail.
        for (instance, kind) in instances.chunks_exact_mut(STRIDE).zip([5_u32, 6]) {
            instance[48..52].copy_from_slice(&kind.to_le_bytes());
            instance[56..60].copy_from_slice(&1_u32.to_le_bytes());
        }
        let mut panels = [0_u8; 96];
        panels[48..].fill(37);
        let draw = ScreenDraw {
            rect: [7, 11, 120, 40],
            instances: &instances,
            panels: &panels,
            still: 2,
        };
        let mut expected = vec![7, 0, 0, 0, 11, 0, 0, 0, 120, 0, 0, 0, 40, 0, 0, 0];
        expected.extend(2_u64.to_le_bytes());
        expected.extend_from_slice(&instances[..2 * STRIDE]);
        expected.extend_from_slice(&panels[48..]);
        expected.extend(13_u64.to_le_bytes());
        let mut glyph = expected[..16].to_vec();
        glyph.extend(1_u64.to_le_bytes());
        glyph.extend_from_slice(&instances[..STRIDE]);
        glyph.extend_from_slice(&panels[48..]);
        glyph.extend(13_u64.to_le_bytes());
        assert_eq!(still_key(&draw, 1, 13, [17, 19]), glyph);
        expected.extend(17_u64.to_le_bytes());
        expected.extend(19_u64.to_le_bytes());
        assert_eq!(still_key(&draw, 2, 13, [17, 19]), expected);
    }

    /// **The instruments' shader parses and validates** (a WGSL fault draws
    /// nothing at all): with the radar map's one-channel branch
    /// (`radar_map`'s `MERCS_RADAR_MAP_FORMAT`).
    pub(crate) fn the_instruments_shader_validates() {
        let module = wgpu::naga::front::wgsl::parse_str(super::SHADER)
            .unwrap_or_else(|e| panic!("parses: {}", e.emit_to_string(super::SHADER)));
        wgpu::naga::valid::Validator::new(
            wgpu::naga::valid::ValidationFlags::all(),
            wgpu::naga::valid::Capabilities::all(),
        )
        .validate(&module)
        .unwrap_or_else(|e| panic!("validates: {e:?}"));
        assert!(super::SHADER.contains("fn map_strength("));
    }

    /// **Two devices on one atlas, its map's CPU copy freed** (the owner,
    /// 2026-11-01): the first device takes the map up and its texels go; it
    /// draws the map after, and after a resize. A device made after holds
    /// nothing and is handed none, so the atlas's map is lost and drawn
    /// again (here, a new map taken up as `radar_map`'s bake lands one);
    /// both devices draw that one, and its texels stay for both.
    #[test]
    #[ignore = "needs a GPU adapter"]
    fn a_device_made_after_the_free_draws_the_map_drawn_again() {
        use crate::hardware::Hardware;
        use crate::instrument::{
            Canvas, GlyphAtlas, MapFormat, MapHeld, MapLayer, pack, pack_panels,
        };
        use mercs_render::device::{Device, InstrumentMap};
        const KEY: [u8; 4] = [0, 0, 0, 255];
        let side = 32u32;
        let full = || MapLayer {
            // The minor lines over every texel.
            texels: [255u8, 0].repeat((side * side) as usize),
            size: [side, side],
            key: 7,
            format: MapFormat::Rg8,
            ..MapLayer::default()
        };
        let mut atlas = GlyphAtlas::new();
        atlas.map.taken_up(full());
        let (instances, panels) = {
            let mut c = Canvas::new((side, side), &mut atlas);
            // A texel a pixel on the flat plane, the minor channel, no
            // pulse, white at rest.
            let s = side as f32;
            c.map([s, s], [0.0, 0.0, -1.0, 1.0, 0.0, 1.0, s, s], [255; 4]);
            (pack(&c.instances), pack_panels(&c.panels))
        };
        // What `set_interior_instruments` does with the map, and the
        // client after it; then the map drawn into the frame, its middle
        // pixel's red.
        let hand = |device: &mut Hardware, atlas: &mut GlyphAtlas| {
            device.instruments_store().expect("the instruments' store");
            let map = (!atlas.map.texels.is_empty()).then(|| InstrumentMap {
                texels: &atlas.map.texels,
                width: atlas.map.size[0],
                height: atlas.map.size[1],
                revision: atlas.map.revision,
                atlas: atlas.id,
                format: atlas.map.format,
            });
            let size = device.size();
            let gpu = &device.gpu;
            device.instruments.as_mut().unwrap().prepare(
                gpu,
                &atlas.texels,
                atlas.revision,
                map.as_ref(),
                &[],
                &[(size, (0, 0), &panels)],
            );
            let id = atlas.id;
            atlas.map.device_holds(id, device.instrument_map_held());
        };
        let drawn = |device: &mut Hardware, atlas: &GlyphAtlas| -> u8 {
            assert_eq!(device.begin_frame(KEY), Ok(true));
            device.frame_boundary();
            device
                .record_instruments(&instances, &panels, &atlas.texels, atlas.revision)
                .expect("the device draws the map");
            let frame = device.read_back().expect("a read-back");
            let w = frame.width as usize;
            frame.colour[(side as usize / 2) * w + side as usize / 2][0]
        };
        let Ok(mut first) = Hardware::headless(side, side) else {
            eprintln!("no hardware device; skipped");
            return;
        };
        hand(&mut first, &mut atlas);
        assert!(atlas.map.freed && atlas.map.texels.is_empty() && !atlas.map.lost);
        assert!(
            drawn(&mut first, &atlas) > 250,
            "the first draws its own copy"
        );
        // A resize keeps the store and the map in it.
        first.resize(2 * side, 2 * side);
        hand(&mut first, &mut atlas);
        assert!(!atlas.map.lost, "a resize keeps the map");
        assert!(drawn(&mut first, &atlas) > 250, "and draws it after");
        // A device made after the free: handed no texels, it holds nothing.
        let mut later = Hardware::headless(side, side).expect("a second device");
        // **Before its store is made** (R1): it says it holds none, not
        // nothing at all, so the client asking before it draws the screens
        // finds the map lost in that device's first frame.
        assert!(later.instruments.is_none(), "no store made yet");
        let none = MapHeld {
            store: 0,
            atlas: 0,
            revision: 0,
        };
        assert_eq!(later.instrument_map_held(), Some(none));
        let mut asked_first = atlas.map.clone();
        asked_first.device_holds(atlas.id, later.instrument_map_held());
        assert!(asked_first.lost, "lost before the screens are drawn");
        hand(&mut later, &mut atlas);
        assert!(
            atlas.map.lost && atlas.map.keep,
            "lost for the later device"
        );
        assert_eq!(drawn(&mut later, &atlas), 0, "the control: no map held");
        // Drawn again: the new map taken up, and handed to both.
        let before = atlas.map.revision;
        atlas.map.taken_up(full());
        assert_eq!(atlas.map.revision, before + 1);
        assert!(!atlas.map.lost && atlas.map.keep);
        hand(&mut later, &mut atlas);
        assert!(drawn(&mut later, &atlas) > 250, "the later device draws it");
        assert!(!atlas.map.texels.is_empty(), "kept: two devices read it");
        hand(&mut first, &mut atlas);
        assert!(drawn(&mut first, &atlas) > 250, "and so does the first");
        assert!(!atlas.map.texels.is_empty() && !atlas.map.lost);
        assert_eq!(atlas.map.stores.len(), 2);
    }
}
