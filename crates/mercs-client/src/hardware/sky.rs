//! **The remade sky on the device** (stream T, task T5 of
//! `docs/PLAN_ENHANCED_WORLD_AND_VR.md`; ADR 0047, section 6): one triangle
//! over the viewport at its far depth, behind everything the world drew,
//! writing no depth, its colour read from each fragment's direction alone
//! (`sky.wgsl`). The images (the ring, the cloud sheet with its reduced
//! levels, the panels in one array) are taken up when
//! [`SkyAssets::revision`] differs from the one held, as the shell's screen
//! is.
//!
//! **Never under Classic's look, nor the nearest fetch.** Under either the
//! device draws no remade sky, modern sky or horizon band
//! ([`Hardware::draw_sky`] answers `false`) and the caller draws the
//! original's backdrop: Classic is the original's whatever the lever says.
//! Classic's look is the flight's (`image_look::classic_images`), since
//! Classic samples with the linear filter too (wave 5, stage 2, K6); the
//! nearest fetch, the original's device fetch and the Enhanced control,
//! still declines it as it always has.
#![allow(dead_code)] // the examples include `hardware.rs` by path and draw no mission
use super::{Command, DEPTH_FORMAT, FRAME_FORMAT, Hardware, TextureFilter, block_on};
use crate::hardware::pipeline_cache::CachedPipelines as _;
use mercs_render::device::{SkyAssets, SkyFrame, SkyImage};
use mercs_render::math::Mat4;
use std::num::NonZeroU64;

#[path = "sky_modern.rs"]
pub mod modern;

#[path = "sky_band.rs"]
pub mod band;

#[path = "sky_spires.rs"]
pub mod spires;

#[path = "sky_stars.rs"]
pub mod stars;

#[path = "sky_bodies.rs"]
pub mod bodies;

#[path = "sky_volume.rs"]
pub mod volume;

/// The shader.
pub const SHADER: &str = include_str!("sky.wgsl");
/// The panels the shader reads at most.
pub const PANELS: usize = 8;
/// The shader's `Sky`: two matrices, twelve vec4s and the panels' five each.
const BLOCK_SIZE: u64 = 2 * 64 + 12 * 16 + PANELS as u64 * 5 * 16;
const BLOCK_SLOT: u64 = BLOCK_SIZE.div_ceil(256) * 256;

/// What the device holds for the sky.
pub(super) struct Sky {
    pipeline: wgpu::RenderPipeline,
    /// The shells over far world faces, drawn first (`fs_shells`).
    shells: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    group: wgpu::BindGroup,
    blocks: wgpu::Buffer,
    tiled: wgpu::Sampler,
    around: wgpu::Sampler,
    /// The images' revision taken up, `None` before any.
    held: Option<u64>,
    /// The images, kept so the group can be made again when the blocks'
    /// buffer grows.
    views: [wgpu::TextureView; 3],
}

/// The device's sky: made on the first draw; whether the device refused
/// it, which it then does not try again.
#[derive(Default)]
pub(super) struct Held {
    store: Option<Sky>,
    refused: bool,
    /// The modern sky's (N13), made apart.
    modern: modern::Held,
    /// The horizon's fog band (N17).
    band: band::Held,
    /// The distant spires (N17).
    spires: spires::Held,
    /// The space missions' stars (S10).
    stars: stars::Held,
    /// The space missions' remade bodies (S11).
    bodies: bodies::Held,
    /// The clouds' volume (ADR 0263), made only where the lever asks.
    volume: volume::Held,
}

/// What a pass accumulates: one block a draw.
#[derive(Default)]
pub(super) struct Pending {
    blocks: Vec<u8>,
    /// The modern sky's blocks (N13).
    modern: Vec<u8>,
    /// The horizon band's (N17).
    band: Vec<u8>,
    /// The distant spires' (N17).
    spires: Vec<u8>,
    /// The space missions' stars' (S10).
    stars: Vec<u8>,
    /// The space missions' remade bodies' (S11).
    bodies: Vec<u8>,
}

/// Which sky a recorded draw is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Kind {
    /// The remade sky (T5).
    Remade,
    /// The modern sky (N13).
    Modern,
    /// The modern sky with the clouds' volume (ADR 0263).
    ModernVolume,
    /// The modern sky in the twilight state (ADR 0307), its own pipeline.
    ModernTwilight,
    /// The horizon's fog band (N17).
    Band,
    /// The distant spires (N17).
    Spires,
    /// The distant spires in the clouds' volume (ADR 0263,
    /// `MERCS_SKY_VOLUME_PEAKS=on`): the share of the cloud in front of
    /// them kept.
    SpiresInCloud,
    /// The space missions' stars (S10).
    Stars,
    /// The space missions' remade bodies (S11).
    Bodies,
}

/// One recorded draw: its block's offset, and which sky's it is.
pub(super) struct Recorded {
    block: u32,
    kind: Kind,
}

/// The inverse of a 4×4 row-major matrix, in `f64`, or `None` when it has
/// none.
#[must_use]
pub fn inverse(m: Mat4) -> Option<[f64; 16]> {
    let mut a: [[f64; 8]; 4] = [[0.0; 8]; 4];
    for (row, line) in a.iter_mut().enumerate() {
        for (column, value) in line.iter_mut().take(4).enumerate() {
            *value = f64::from(m.0[row * 4 + column]);
        }
        line[4 + row] = 1.0;
    }
    for column in 0..4 {
        let pivot = (column..4).max_by(|&x, &y| {
            a[x][column]
                .abs()
                .partial_cmp(&a[y][column].abs())
                .unwrap_or(std::cmp::Ordering::Equal)
        })?;
        if a[pivot][column].abs() < 1e-300 {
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
                if factor != 0.0 {
                    let pivot_row = a[column];
                    for (value, pivot) in a[row].iter_mut().zip(pivot_row) {
                        *value -= factor * pivot;
                    }
                }
            }
        }
    }
    let mut out = [0.0; 16];
    for row in 0..4 {
        for column in 0..4 {
            out[row * 4 + column] = a[row][4 + column];
        }
    }
    Some(out)
}

/// One draw's block, as the shader's `Sky` reads it, for a viewport whose
/// depths run over `depth_range`.
#[must_use]
pub fn block(frame: &SkyFrame<'_>, depth_range: (f32, f32)) -> Vec<f32> {
    let mut floats = Vec::with_capacity((BLOCK_SIZE / 4) as usize);
    let inverse = inverse(frame.view_projection).unwrap_or([
        1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0,
    ]);
    // Column-major, as WGSL reads a matrix.
    for column in 0..4 {
        for row in 0..4 {
            floats.push(inverse[row * 4 + column] as f32);
        }
    }
    for column in 0..4 {
        for row in 0..4 {
            floats.push(frame.view_projection.0[row * 4 + column]);
        }
    }
    floats.extend(frame.fill);
    floats.push(frame.zenith);
    match frame.fog {
        Some((colour, _)) => {
            floats.extend(colour);
            floats.push(1.0);
        }
        None => floats.extend([0.0; 4]),
    }
    let haze = frame
        .fog
        .map_or(0.0, |(_, degrees)| degrees.to_radians().sin());
    let panels = frame.panels.len().min(PANELS);
    floats.extend([
        haze,
        frame.stars,
        if frame.ring.is_some() && frame.assets.ring.is_some() {
            1.0
        } else {
            0.0
        },
        if frame.assets.panels.is_empty() {
            0.0
        } else {
            panels as f32
        },
    ]);
    let ring = frame.ring.unwrap_or([1.0, 1.0, 0.0]);
    floats.extend([ring[0], ring[1], ring[2], 0.0]);
    match frame.clouds.filter(|_| frame.assets.clouds.is_some()) {
        Some(clouds) => {
            floats.extend([clouds.height, clouds.fade[0], clouds.fade[1], 1.0]);
            floats.extend(clouds.u);
            floats.push(clouds.light);
            floats.extend(clouds.v);
            floats.push(0.0);
        }
        None => {
            floats.extend([1.0, 1.0, 2.0, 0.0]);
            floats.extend([0.0; 8]);
        }
    }
    match frame.sun {
        Some(sun) => {
            let d = sun.direction.normalised();
            floats.extend([d.x, d.y, d.z, 1.0]);
            floats.extend(sun.colour);
            floats.push(sun.glow);
            floats.extend([
                1.0 - sun.glow_degrees.to_radians().cos(),
                sun.horizon_glow,
                0.0,
                0.0,
            ]);
        }
        None => floats.extend([0.0; 12]),
    }
    floats.extend([depth_range.1, depth_range.0, 0.0, 0.0]);
    for panel in frame.panels.iter().take(PANELS) {
        let [c0, c1, _, c3] = panel.corners;
        let e1 = c1.minus(c0);
        let e3 = c3.minus(c0);
        floats.extend([c0.x, c0.y, c0.z, panel.image as f32]);
        floats.extend([e1.x, e1.y, e1.z, panel.gain]);
        floats.extend([e3.x, e3.y, e3.z, panel.core]);
        let t = panel.texels;
        floats.extend([t[0][0], t[0][1], t[1][0], t[1][1]]);
        floats.extend([t[2][0], t[2][1], t[3][0], t[3][1]]);
    }
    floats.resize((BLOCK_SIZE / 4) as usize, 0.0);
    floats
}

fn texture(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    label: &str,
    width: u32,
    height: u32,
    layers: &[&[u8]],
    levels: u32,
) -> wgpu::Texture {
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: layers.len().max(1) as u32,
        },
        mip_level_count: levels,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8UnormSrgb,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    for (layer, bytes) in layers.iter().enumerate() {
        let (mut w, mut h, mut at) = (width, height, 0usize);
        for level in 0..levels {
            let n = (w * h * 4) as usize;
            if at + n > bytes.len() {
                break;
            }
            queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: &texture,
                    mip_level: level,
                    origin: wgpu::Origin3d {
                        x: 0,
                        y: 0,
                        z: layer as u32,
                    },
                    aspect: wgpu::TextureAspect::All,
                },
                &bytes[at..at + n],
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(w * 4),
                    rows_per_image: Some(h),
                },
                wgpu::Extent3d {
                    width: w,
                    height: h,
                    depth_or_array_layers: 1,
                },
            );
            at += n;
            w = (w / 2).max(1);
            h = (h / 2).max(1);
        }
    }
    texture
}

/// A one-texel clear image, for a layer the sky does not have.
const CLEAR: [u8; 4] = [0, 0, 0, 0];

fn single(image: Option<&SkyImage>) -> (u32, u32, &[u8]) {
    match image.filter(|i| i.width > 0 && i.rgba.len() == (i.width * i.height * 4) as usize) {
        Some(i) => (i.width, i.height, &i.rgba),
        None => (1, 1, &CLEAR),
    }
}

impl Sky {
    fn views(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        assets: &SkyAssets,
    ) -> [wgpu::TextureView; 3] {
        let view = |texture: wgpu::Texture, array: bool| {
            texture.create_view(&wgpu::TextureViewDescriptor {
                dimension: Some(if array {
                    wgpu::TextureViewDimension::D2Array
                } else {
                    wgpu::TextureViewDimension::D2
                }),
                ..wgpu::TextureViewDescriptor::default()
            })
        };
        let (w, h, bytes) = single(assets.ring.as_ref());
        let ring = texture(device, queue, "sky ring", w, h, &[bytes], 1);
        let (w, h, bytes) = single(assets.clouds.as_ref());
        let (levels, chain) = super::image_look::mip_chain(w, h, bytes, true, true);
        let clouds = texture(device, queue, "sky clouds", w, h, &[&chain], levels);
        let size = assets
            .panels
            .first()
            .filter(|p| p.width > 0 && p.height > 0)
            .map_or((1, 1), |p| (p.width, p.height));
        let layers: Vec<&[u8]> = assets
            .panels
            .iter()
            .filter(|p| {
                (p.width, p.height) == size && p.rgba.len() == (p.width * p.height * 4) as usize
            })
            .map(|p| p.rgba.as_slice())
            .collect();
        let layers = if layers.is_empty() {
            vec![&CLEAR[..]]
        } else {
            layers
        };
        let panels = texture(device, queue, "sky panels", size.0, size.1, &layers, 1);
        [view(ring, false), view(clouds, false), view(panels, true)]
    }

    fn bind(&mut self, device: &wgpu::Device) {
        self.group = Self::group(
            device,
            &self.layout,
            &self.blocks,
            &self.views,
            &self.tiled,
            &self.around,
        );
    }

    fn group(
        device: &wgpu::Device,
        layout: &wgpu::BindGroupLayout,
        blocks: &wgpu::Buffer,
        views: &[wgpu::TextureView; 3],
        tiled: &wgpu::Sampler,
        around: &wgpu::Sampler,
    ) -> wgpu::BindGroup {
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("sky"),
            layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                        buffer: blocks,
                        offset: 0,
                        size: NonZeroU64::new(BLOCK_SIZE),
                    }),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&views[0]),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(&views[1]),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::TextureView(&views[2]),
                },
                wgpu::BindGroupEntry {
                    binding: 4,
                    resource: wgpu::BindingResource::Sampler(tiled),
                },
                wgpu::BindGroupEntry {
                    binding: 5,
                    resource: wgpu::BindingResource::Sampler(around),
                },
            ],
        })
    }

    fn blocks(device: &wgpu::Device, size: u64) -> wgpu::Buffer {
        device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("sky blocks"),
            size,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        })
    }

    /// The pipeline, the samplers and empty images.
    fn new(device: &wgpu::Device, queue: &wgpu::Queue) -> Self {
        let fragment = wgpu::ShaderStages::FRAGMENT;
        let image = |binding: u32, dimension| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: fragment,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                view_dimension: dimension,
                multisampled: false,
            },
            count: None,
        };
        let sampler = |binding: u32| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: fragment,
            ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
            count: None,
        };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("sky"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: true,
                        min_binding_size: NonZeroU64::new(BLOCK_SIZE),
                    },
                    count: None,
                },
                image(1, wgpu::TextureViewDimension::D2),
                image(2, wgpu::TextureViewDimension::D2),
                image(3, wgpu::TextureViewDimension::D2Array),
                sampler(4),
                sampler(5),
            ],
        });
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("sky.wgsl"),
            source: wgpu::ShaderSource::Wgsl(SHADER.into()),
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("sky"),
            bind_group_layouts: &[&layout],
            push_constant_ranges: &[],
        });
        let pipeline = device.render_pipeline_cached(&wgpu::RenderPipelineDescriptor {
            label: Some("sky"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("vs_main"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                buffers: &[],
            },
            primitive: wgpu::PrimitiveState::default(),
            // Behind everything: drawn only where the world left the depth
            // clear, and writing none.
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
        // The shells: at their own depth, tested and not written, blended
        // over what is there by their cover (premultiplied).
        let shells = device.render_pipeline_cached(&wgpu::RenderPipelineDescriptor {
            label: Some("sky shells"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("vs_main"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                buffers: &[],
            },
            primitive: wgpu::PrimitiveState::default(),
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
                entry_point: Some("fs_shells"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: FRAME_FORMAT,
                    blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview: None,
            cache: None,
        });
        let tiled = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("sky tiled"),
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::FilterMode::Linear,
            anisotropy_clamp: 16,
            ..wgpu::SamplerDescriptor::default()
        });
        let around = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("sky ring"),
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..wgpu::SamplerDescriptor::default()
        });
        let blocks = Self::blocks(device, 4 * BLOCK_SLOT);
        let views = Self::views(device, queue, &SkyAssets::default());
        let group = Self::group(device, &layout, &blocks, &views, &tiled, &around);
        Self {
            pipeline,
            shells,
            layout,
            group,
            blocks,
            tiled,
            around,
            held: None,
            views,
        }
    }
}

impl Hardware {
    /// **Record one view's remade sky into the pass**: the images taken up
    /// when their revision is new, the view's block, and one command.
    /// `false` under Classic's look or the nearest fetch, or when the device
    /// could not make the pipeline, which it then does not try again.
    pub(super) fn record_sky(&mut self, frame: &SkyFrame<'_>) -> bool {
        // **The space missions' stars** (S10) are drawn under either
        // preset and either fetch: asked before Classic's look is.
        if let Some(stars) = frame.space {
            return self.record_stars(frame, &stars);
        }
        if super::image_look::classic_images() || self.gpu.look.filter == TextureFilter::Nearest {
            return false;
        }
        // **The space missions' remade bodies** (S11), Enhanced's only:
        // asked after Classic's look and the nearest fetch.
        if let Some(bodies) = frame.bodies {
            return self.record_bodies(frame, &bodies);
        }
        // **The horizon's fog band** (N17) is drawn alone, after the
        // backdrop.
        if let Some(band) = frame.band {
            return self.record_band(frame, &band);
        }
        // **The modern sky** (N13) draws in place of the dome's layers.
        if let Some(sky) = frame.modern {
            return self.record_modern_sky(frame, &sky);
        }
        if self.sky.refused {
            return false;
        }
        if self.sky.store.is_none() {
            let device = &self.gpu.device;
            device.push_error_scope(wgpu::ErrorFilter::Validation);
            let sky = Sky::new(device, &self.gpu.queue);
            if let Some(error) = block_on(device.pop_error_scope()) {
                eprintln!("sky: the device will not draw the remade sky ({error})");
                self.sky.refused = true;
                return false;
            }
            self.sky.store = Some(sky);
        }
        let Some(sky) = self.sky.store.as_mut() else {
            return false;
        };
        if sky.held != Some(frame.assets.revision) {
            sky.views = Sky::views(&self.gpu.device, &self.gpu.queue, frame.assets);
            sky.bind(&self.gpu.device);
            sky.held = Some(frame.assets.revision);
        }
        let floats = block(frame, self.viewport.depth_range);
        let pending = &mut self.pass.sky;
        let at = pending.blocks.len().div_ceil(256) * 256;
        pending.blocks.resize(at, 0);
        for f in &floats {
            pending.blocks.extend_from_slice(&f.to_le_bytes());
        }
        pending.blocks.resize(at + BLOCK_SLOT as usize, 0);
        self.pass.commands.push(Command::Sky(Recorded {
            block: at as u32,
            kind: Kind::Remade,
        }));
        true
    }

    /// Put the pass's blocks in their buffer, growing it and the group when
    /// the pass outgrew it.
    pub(super) fn upload_sky_pass(&mut self) {
        self.upload_modern_sky_pass();
        self.upload_band_pass();
        self.upload_spires_pass();
        self.upload_stars_pass();
        self.upload_bodies_pass();
        let Some(sky) = &mut self.sky.store else {
            return;
        };
        let pending = &self.pass.sky;
        if pending.blocks.is_empty() {
            return;
        }
        let wanted = pending.blocks.len() as u64;
        if wanted > sky.blocks.size() {
            sky.blocks = Sky::blocks(&self.gpu.device, wanted.next_power_of_two());
            sky.bind(&self.gpu.device);
        }
        self.gpu.queue.write_buffer(&sky.blocks, 0, &pending.blocks);
    }

    /// Replay one recorded draw in the world's render pass. Leaves the
    /// pass's pipeline and bind group changed.
    pub(super) fn encode_sky(&self, pass: &mut wgpu::RenderPass<'_>, recorded: &Recorded) {
        let pass = &mut crate::hardware::pass_census::In::new(pass, "sky encode_sky");
        match recorded.kind {
            Kind::Remade => {}
            Kind::Modern => return self.encode_modern_sky(pass, recorded.block),
            Kind::ModernVolume => return self.encode_modern_volume(pass, recorded.block),
            Kind::ModernTwilight => return self.encode_modern_twilight(pass, recorded.block),
            Kind::Band => return self.encode_band(pass, recorded.block),
            Kind::Spires => return self.encode_spires(pass, recorded.block),
            Kind::SpiresInCloud => return self.encode_spires_in_cloud(pass, recorded.block),
            Kind::Stars => return self.encode_stars(pass, recorded.block),
            Kind::Bodies => return self.encode_bodies(pass, recorded.block),
        }
        let Some(sky) = &self.sky.store else {
            return;
        };
        pass.set_bind_group(0, &sky.group, &[recorded.block]);
        pass.set_pipeline(&sky.shells);
        pass.draw(0..3, 0..1);
        pass.set_pipeline(&sky.pipeline);
        pass.draw(0..3, 0..1);
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use mercs_render::device::{SkyClouds, SkyPanel, SkySun};
    use mercs_render::math::Vec3;

    /// **The block is the shader's**: its size, and the struct's fields in
    /// the order `sky.wgsl` declares them.
    pub(crate) fn the_block_is_the_shaders() {
        assert_eq!(BLOCK_SIZE, 2 * 64 + 12 * 16 + 8 * 80);
        const { assert!(BLOCK_SLOT >= BLOCK_SIZE && BLOCK_SLOT % 256 == 0) };
        assert!(SHADER.contains("const PANELS: u32 = 8u;"));
        let fields = [
            "inverse:",
            "view_projection:",
            "fill:",
            "fog:",
            "terms:",
            "ring:",
            "cloud:",
            "cloud_u:",
            "cloud_v:",
            "sun:",
            "sun_colour:",
            "sun_terms:",
            "depth:",
            "panels:",
        ];
        let start = SHADER.find("struct Sky {").unwrap();
        let body = &SHADER[start..start + SHADER[start..].find('}').unwrap()];
        let mut at = 0;
        for field in fields {
            let found = body[at..].find(field).unwrap_or_else(|| panic!("{field}"));
            at += found + field.len();
        }
        let assets = SkyAssets::default();
        let panels = [SkyPanel {
            corners: [Vec3::new(0.0, 1.0, 0.0); 4],
            texels: [[0.0; 2]; 4],
            image: 0,
            gain: 1.0,
            core: 0.0,
        }; 9];
        let frame = SkyFrame {
            assets: &assets,
            view_projection: Mat4::IDENTITY,
            fill: [0.25, 0.25, 1.0],
            zenith: 0.8,
            ring: Some([184_518.0, 93_993.0, 2_000.0]),
            clouds: Some(SkyClouds {
                height: 100_000.0,
                fade: [1.0, 2.0],
                u: [1.0, 0.0, 0.5],
                v: [0.0, 1.0, 0.25],
                light: 1.0,
            }),
            panels: &panels,
            sun: Some(SkySun {
                direction: Vec3::new(0.0, 1.0, 0.0),
                colour: [1.0; 3],
                glow: 0.1,
                glow_degrees: 10.0,
                horizon_glow: 0.0,
            }),
            fog: Some(([0.5; 3], 5.0)),
            stars: 0.0,
            modern: None,
            band: None,
            space: None,
            bodies: None,
        };
        let floats = block(&frame, (0.0, 1.0));
        assert_eq!(floats.len() as u64 * 4, BLOCK_SIZE);
        // The identity's inverse is itself.
        assert_eq!(floats[0], 1.0);
        assert_eq!(floats[5], 1.0);
        // The fill, then the zenith.
        assert_eq!(&floats[32..36], &[0.25, 0.25, 1.0, 0.8]);
        // With no images held, no ring, no clouds and no panels are drawn.
        assert_eq!(floats[32 + 8 + 2], 0.0);
        assert_eq!(floats[32 + 8 + 3], 0.0);
        assert_eq!(floats[32 + 20 + 3], 0.0);
    }

    /// A GPU test that outlives two minutes ends the process, releasing the
    /// GPU for every other process on the machine (`hardware::world`'s
    /// tests, F2b).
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

    /// Images to draw: a ring of a jagged mountain under a haze, a cloud
    /// sheet of soft squares, a disc for a panel.
    fn assets() -> SkyAssets {
        let (w, h) = (256u32, 32u32);
        let mut ring = SkyImage {
            width: w,
            height: h,
            rgba: vec![0; (w * h * 4) as usize],
        };
        for y in 0..h {
            for x in 0..w {
                let mountain = 6 + (x * 37 % 11) + (x / 16 % 3) * 3;
                let i = ((y * w + x) * 4) as usize;
                let texel = if h - y <= mountain {
                    [80, 70, 60, 255]
                } else {
                    [180, 190, 220, (y * 255 / h) as u8]
                };
                ring.rgba[i..i + 4].copy_from_slice(&texel);
            }
        }
        let n = 64u32;
        let clouds = SkyImage {
            width: n,
            height: n,
            rgba: (0..n * n)
                .flat_map(|i| {
                    let (x, y) = (i % n / 8, i / n / 8);
                    [230, 230, 235, if (x + y) % 2 == 0 { 200 } else { 20 }]
                })
                .collect(),
        };
        let disc = SkyImage {
            width: 32,
            height: 32,
            rgba: (0..32 * 32)
                .flat_map(|i: u32| {
                    let (x, y) = (i % 32, i / 32);
                    let d = (x as i32 - 16).pow(2) + (y as i32 - 16).pow(2);
                    [255, 240, 200, if d < 100 { 255 } else { 0 }]
                })
                .collect(),
        };
        SkyAssets {
            revision: 7,
            ring: Some(ring),
            clouds: Some(clouds),
            panels: vec![disc],
            distant: None,
            spires: None,
        }
    }

    fn frame<'a>(
        assets: &'a SkyAssets,
        view_projection: Mat4,
        panels: &'a [SkyPanel],
    ) -> SkyFrame<'a> {
        SkyFrame {
            assets,
            view_projection,
            fill: [0.25, 0.25, 1.0],
            zenith: 0.8,
            ring: Some([184_518.0, 93_993.0, 2_000.0]),
            clouds: Some(SkyClouds {
                height: 110_000.0,
                fade: [700_000.0, 1_400_000.0],
                u: [1.0 / 150_000.0, 0.0, 0.3],
                v: [0.0, 1.0 / 150_000.0, 0.6],
                light: 1.0,
            }),
            panels,
            sun: Some(SkySun {
                direction: Vec3::new(0.3, 0.5, -0.8),
                colour: [1.0, 0.9, 0.7],
                glow: 0.2,
                glow_degrees: 12.0,
                horizon_glow: 0.3,
            }),
            fog: Some(([0.8, 0.8, 0.8], 5.0)),
            stars: 0.0,
            modern: None,
            band: None,
            space: None,
            bodies: None,
        }
    }

    /// **Two eyes a few centimetres apart see the same sky, to the pixel**
    /// (T5's "at infinity"): each eye's view drawn into its own half of
    /// one frame through the same lens and rotation, with nothing of the
    /// eye's place in the sky's terms; and the sky fills only what the
    /// world left clear: a face drawn first keeps every one of its pixels.
    #[test]
    #[ignore = "needs a GPU or a fallback adapter"]
    fn two_eyes_see_one_sky_and_the_world_stays_in_front() {
        // the_nearest_fetch_declines_the_remade_sky
        // **Classic's fetch draws no remade sky**: under the nearest filter the
        // device declines, and the caller draws the original's backdrop.
        {
            use mercs_render::device::Device;
            let _watchdog = watchdog("the_nearest_fetch_declines_the_remade_sky");
            let assets = assets();
            let mut device =
                Hardware::headless_filtered(64, 64, TextureFilter::Nearest).expect("an adapter");
            assert_eq!(
                device.begin_frame([255, 0, 0, 255]),
                Ok(true),
                "the_nearest_fetch_declines_the_remade_sky"
            );
            assert!(
                !device.draw_sky(&frame(&assets, Mat4::IDENTITY, &[])),
                "the_nearest_fetch_declines_the_remade_sky"
            );
            device.frame_boundary();
            let frame = device.read_back().expect("a read-back").colour;
            assert!(
                frame.iter().all(|&p| p == [255, 0, 0, 255]),
                "the_nearest_fetch_declines_the_remade_sky"
            );
        }
        // classic_s_look_declines_the_remade_sky_under_the_linear_filter
        // **Classic's look draws no remade sky under the linear filter either**
        // (K6): Classic samples linearly since 2026-10-14 and keeps the
        // original's sky, so the flight's look, not the filter, declines it;
        // the same device draws it once the look is not Classic's.
        {
            use mercs_render::device::Device;
            let _watchdog =
                watchdog("classic_s_look_declines_the_remade_sky_under_the_linear_filter");
            let assets = assets();
            let mut device =
                Hardware::headless_filtered(64, 64, TextureFilter::Linear).expect("an adapter");
            super::super::image_look::set_classic_images(true);
            assert_eq!(
                device.begin_frame([255, 0, 0, 255]),
                Ok(true),
                "classic_s_look_declines_the_remade_sky_under_the_linear_filter"
            );
            let declined = !device.draw_sky(&frame(&assets, Mat4::IDENTITY, &[]));
            device.frame_boundary();
            let classic = device.read_back().expect("a read-back").colour;
            super::super::image_look::set_classic_images(false);
            assert!(
                declined,
                "classic_s_look_declines_the_remade_sky_under_the_linear_filter: Classic's look declines the remade sky"
            );
            assert!(
                classic.iter().all(|&p| p == [255, 0, 0, 255]),
                "classic_s_look_declines_the_remade_sky_under_the_linear_filter"
            );
            assert_eq!(
                device.begin_frame([255, 0, 0, 255]),
                Ok(true),
                "classic_s_look_declines_the_remade_sky_under_the_linear_filter"
            );
            assert!(
                device.draw_sky(&frame(&assets, Mat4::IDENTITY, &[])),
                "classic_s_look_declines_the_remade_sky_under_the_linear_filter"
            );
            device.frame_boundary();
            let enhanced = device.read_back().expect("a read-back").colour;
            assert!(
                enhanced.iter().any(|&p| p != [255, 0, 0, 255]),
                "classic_s_look_declines_the_remade_sky_under_the_linear_filter"
            );
        }
        use mercs_render::device::{Device, Viewport};
        use mercs_render::overlay::Rect;
        let _watchdog = watchdog("two_eyes_see_one_sky_and_the_world_stays_in_front");
        let (eye_w, h) = (240u32, 200u32);
        let lens = Mat4::perspective(1.4, eye_w as f32 / h as f32, 100.0, 4_000_000.0);
        let rotation = Mat4::look_along(
            Vec3::new(0.0, 0.0, 0.0),
            Vec3::new(0.35, 0.25, -1.0),
            Vec3::new(0.0, 1.0, 0.0),
        );
        let view_projection = lens.multiply(rotation);
        let assets = assets();
        let sun_panel = [SkyPanel {
            corners: [
                Vec3::new(40_000.0, 90_000.0, -150_000.0),
                Vec3::new(80_000.0, 90_000.0, -150_000.0),
                Vec3::new(80_000.0, 130_000.0, -150_000.0),
                Vec3::new(40_000.0, 130_000.0, -150_000.0),
            ],
            texels: [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]],
            image: 0,
            gain: 1.0,
            core: 4.0,
        }];
        let mut device =
            Hardware::headless_filtered(eye_w * 2, h, TextureFilter::Linear).expect("an adapter");
        assert_eq!(device.begin_frame([255, 0, 0, 255]), Ok(true));
        for eye in 0..2 {
            device.begin_viewport(Viewport {
                rect: Rect::new((eye * eye_w) as i32, 0, eye_w as i32, h as i32),
                depth_range: (0.0, 1.0),
                clear_depth: false,
                coarse_step: 1,
            });
            assert!(device.draw_sky(&frame(&assets, view_projection, &sun_panel)));
        }
        device.frame_boundary();
        let both = device.read_back().expect("a read-back").colour;
        let at = |x: u32, y: u32| both[(y * eye_w * 2 + x) as usize];
        let mut differ = 0;
        let mut distinct = std::collections::HashSet::new();
        for y in 0..h {
            for x in 0..eye_w {
                if at(x, y) != at(x + eye_w, y) {
                    differ += 1;
                }
                distinct.insert(at(x, y));
                assert_ne!(at(x, y), [255, 0, 0, 255], "the fill shows at {x} {y}");
            }
        }
        println!(
            "two eyes: {differ} pixels differ; {} colours",
            distinct.len()
        );
        assert_eq!(differ, 0);
        assert!(distinct.len() > 200, "a sky of {} colours", distinct.len());

        // A face drawn first stays in front of the sky drawn after it.
        let mut face = mercs_render::raster::Face::triangle(
            [
                Vec3::new(-50.0, -50.0, -400.0),
                Vec3::new(50.0, -50.0, -400.0),
                Vec3::new(0.0, 60.0, -400.0),
            ],
            [10, 200, 30],
        );
        if face
            .normal()
            .expect("a face")
            .dot(face.positions[0])
            .is_sign_positive()
        {
            face.positions[..3].reverse();
        }
        let forward = Mat4::look_along(
            Vec3::new(0.0, 0.0, 0.0),
            Vec3::new(0.0, 0.0, -1.0),
            Vec3::new(0.0, 1.0, 0.0),
        );
        let draw = |with_sky: bool| {
            let mut device =
                Hardware::headless_filtered(eye_w, h, TextureFilter::Linear).expect("an adapter");
            assert_eq!(device.begin_frame([255, 0, 0, 255]), Ok(true));
            mercs_render::submit::Stage::new(&mut device, (eye_w, h)).faces(
                &mut mercs_render::raster::DrawStats::default(),
                lens.multiply(forward),
                &[face],
                mercs_render::raster::Lighting {
                    ambient: 1.0,
                    ..mercs_render::raster::Lighting::default()
                },
                &[],
                mercs_render::texture::SkyAnimation::STILL,
                mercs_render::raster::Reach::UNBOUNDED,
            );
            if with_sky {
                assert!(device.draw_sky(&frame(&assets, lens.multiply(forward), &[])));
            }
            device.frame_boundary();
            device.read_back().expect("a read-back").colour
        };
        let (alone, with_sky) = (draw(false), draw(true));
        let face_pixels: Vec<usize> = (0..alone.len())
            .filter(|&i| alone[i] != [255, 0, 0, 255])
            .collect();
        assert!(face_pixels.len() > 400, "{}", face_pixels.len());
        for &i in &face_pixels {
            assert_eq!(alone[i], with_sky[i], "pixel {i}");
        }
        let changed = (0..alone.len())
            .filter(|&i| alone[i] != with_sky[i])
            .count();
        assert!(
            changed > 30_000,
            "the sky drew {changed} pixels round the face"
        );
    }

    /// **What the remade sky costs the GPU**, at its most: the sky over a
    /// whole frame with nothing in front of it, at 4K and at a headset's
    /// eye (2016×2240, two side by side), drawn twenty times a frame against
    /// the same frame cleared and read back without it, alternated twenty
    /// rounds of ten frames so both see the machine's same load. The sky's images are `sig2scn1`'s
    /// sizes (an 8,192 × 1,024 ring, a 1,024 cloud repeat with its levels,
    /// two 512 panels). Prints the means; asserts only that both were drawn.
    #[cfg(feature = "instruments")]
    #[test]
    #[ignore = "needs a GPU or a fallback adapter"]
    fn what_the_remade_sky_costs() {
        const DRAWS: u32 = 20;
        use mercs_render::device::{Device, Viewport};
        use mercs_render::overlay::Rect;
        let _watchdog = watchdog("what_the_remade_sky_costs");
        let image = |width: u32, height: u32| SkyImage {
            width,
            height,
            rgba: (0..width * height)
                .flat_map(|i| [(i % 251) as u8, (i % 241) as u8, 200, (i % 256) as u8])
                .collect(),
        };
        let assets = SkyAssets {
            revision: 3,
            ring: Some(image(8_192, 1_024)),
            clouds: Some(image(1_024, 1_024)),
            panels: vec![image(512, 512), image(512, 512)],
            distant: None,
            spires: None,
        };
        let panels = [SkyPanel {
            corners: [
                Vec3::new(40_000.0, 90_000.0, -150_000.0),
                Vec3::new(80_000.0, 90_000.0, -150_000.0),
                Vec3::new(80_000.0, 130_000.0, -150_000.0),
                Vec3::new(40_000.0, 130_000.0, -150_000.0),
            ],
            texels: [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]],
            image: 0,
            gain: 1.0,
            core: 4.0,
        }; 2];
        for (label, eye, eyes) in [
            ("4K", (3840u32, 2160u32), 1u32),
            ("an eye pair", (2016, 2240), 2),
        ] {
            let lens = Mat4::perspective(1.2, eye.0 as f32 / eye.1 as f32, 100.0, 4_000_000.0);
            let rotation = Mat4::look_along(
                Vec3::new(0.0, 0.0, 0.0),
                Vec3::new(0.2, 0.35, -1.0),
                Vec3::new(0.0, 1.0, 0.0),
            );
            let view_projection = lens.multiply(rotation);
            let mut device =
                Hardware::headless_filtered(eye.0 * eyes, eye.1, TextureFilter::Linear)
                    .expect("an adapter");
            let frame_ms = |device: &mut Hardware, sky: bool| {
                let started = std::time::Instant::now();
                for _ in 0..10 {
                    assert_eq!(device.begin_frame([10, 20, 30, 255]), Ok(true));
                    for k in 0..eyes {
                        device.begin_viewport(Viewport {
                            rect: Rect::new((k * eye.0) as i32, 0, eye.0 as i32, eye.1 as i32),
                            depth_range: (0.0, 1.0),
                            clear_depth: false,
                            coarse_step: 1,
                        });
                        if sky {
                            for _ in 0..DRAWS {
                                assert!(device.draw_sky(&frame(&assets, view_projection, &panels)));
                            }
                        }
                    }
                    device.frame_boundary();
                    let _ = device.read_back().expect("a read-back");
                }
                started.elapsed().as_secs_f64() * 100.0
            };
            // Each frame read back once; the sky drawn `DRAWS` times over
            // in it, so the read-back's cost, alike either way, is divided
            // out with the difference.
            // Warm: the images go up on the first.
            frame_ms(&mut device, true);
            frame_ms(&mut device, false);
            let (mut with, mut without) = (Vec::new(), Vec::new());
            for _ in 0..20 {
                with.push(frame_ms(&mut device, true));
                without.push(frame_ms(&mut device, false));
            }
            let mean = |v: &[f64]| v.iter().sum::<f64>() / v.len() as f64;
            let median = |v: &mut Vec<f64>| {
                v.sort_by(f64::total_cmp);
                v[v.len() / 2]
            };
            let per = |a: f64, b: f64| (a - b) / f64::from(DRAWS);
            println!(
                "sky cost, {label} ({}x{} a view, {eyes} view(s)): a frame with the sky drawn {DRAWS} times over all of it {:.3} ms (median {:.3}), without {:.3} ms (median {:.3}): one sky over the whole frame {:.3} ms by the means, {:.3} by the medians",
                eye.0,
                eye.1,
                mean(&with),
                median(&mut with.clone()),
                mean(&without),
                median(&mut without.clone()),
                per(mean(&with), mean(&without)),
                per(median(&mut with), median(&mut without)),
            );
        }
    }

    /// **The ring stands where the original's does**: a ring whose upper
    /// half is one colour and lower half another, 184,518 units out and
    /// 93,993 high, seen level from an eye 2,000 units up; the boundary
    /// between the halves lies on the row the original's face's midline
    /// projects to, within a row.
    #[test]
    #[ignore = "needs a GPU or a fallback adapter"]
    fn the_ring_stands_where_the_originals_does() {
        use mercs_render::device::{Device, Viewport};
        let _watchdog = watchdog("the_ring_stands_where_the_originals_does");
        let (w, h) = (64u32, 64u32);
        let ring = SkyImage {
            width: w,
            height: h,
            rgba: (0..w * h)
                .flat_map(|i| {
                    if i / w < h / 2 {
                        [255, 0, 0, 255]
                    } else {
                        [0, 0, 255, 255]
                    }
                })
                .collect(),
        };
        let assets = SkyAssets {
            revision: 11,
            ring: Some(ring),
            clouds: None,
            panels: Vec::new(),
            distant: None,
            spires: None,
        };
        let (fw, fh) = (320u32, 480u32);
        let fov = 1.0f32;
        let lens = Mat4::perspective(fov, fw as f32 / fh as f32, 100.0, 4_000_000.0);
        let rotation = Mat4::look_along(
            Vec3::new(0.0, 0.0, 0.0),
            Vec3::new(0.0, 0.0, -1.0),
            Vec3::new(0.0, 1.0, 0.0),
        );
        let (radius, top, eye) = (184_518.0f32, 93_993.0f32, 2_000.0f32);
        let mut sky = frame(&assets, lens.multiply(rotation), &[]);
        sky.ring = Some([radius, top, eye]);
        sky.clouds = None;
        sky.sun = None;
        sky.fog = None;
        let mut device =
            Hardware::headless_filtered(fw, fh, TextureFilter::Linear).expect("an adapter");
        assert_eq!(device.begin_frame([0, 0, 0, 255]), Ok(true));
        device.begin_viewport(Viewport::frame(fw, fh));
        assert!(device.draw_sky(&sky));
        device.frame_boundary();
        let pixels = device.read_back().expect("a read-back").colour;
        let column = fw / 2;
        let row_of_boundary = (1..fh)
            .find(|&y| {
                let above = pixels[((y - 1) * fw + column) as usize];
                let here = pixels[(y * fw + column) as usize];
                above[0] > above[2] && here[2] > here[0]
            })
            .expect("a boundary");
        let elevation = ((top / 2.0 - eye) / radius).atan();
        let want = fh as f32 / 2.0 - elevation.tan() / (fov / 2.0).tan() * fh as f32 / 2.0;
        println!(
            "ring: the halves meet at row {row_of_boundary}, the original's midline at {want:.1}"
        );
        assert!((row_of_boundary as f32 - want).abs() <= 1.5);
    }

    /// **A world face beyond the ring is drawn over by it**, as the
    /// original's dome faces are at their own depths: a grey wall 500,000
    /// units out filling the view, then the sky with an opaque ring; below
    /// the ring's top the ring's colour shows over the wall, above it the
    /// wall stays as it was drawn (the sky's fill does not paint over it).
    #[test]
    #[ignore = "needs a GPU or a fallback adapter"]
    fn a_world_face_beyond_the_ring_is_drawn_over_by_it() {
        use mercs_render::device::{Device, Viewport};
        let _watchdog = watchdog("a_world_face_beyond_the_ring_is_drawn_over_by_it");
        let (w, h) = (64u32, 64u32);
        let ring = SkyImage {
            width: w,
            height: h,
            rgba: (0..w * h).flat_map(|_| [255, 0, 0, 255]).collect(),
        };
        let assets = SkyAssets {
            revision: 13,
            ring: Some(ring),
            clouds: None,
            panels: Vec::new(),
            distant: None,
            spires: None,
        };
        let (fw, fh) = (240u32, 320u32);
        let fov = 1.0f32;
        let lens = Mat4::perspective(fov, fw as f32 / fh as f32, 100.0, 4_000_000.0);
        let forward = Mat4::look_along(
            Vec3::new(0.0, 0.0, 0.0),
            Vec3::new(0.0, 0.0, -1.0),
            Vec3::new(0.0, 1.0, 0.0),
        );
        let mut wall = mercs_render::raster::Face::triangle(
            [
                Vec3::new(-2_000_000.0, -400_000.0, -500_000.0),
                Vec3::new(2_000_000.0, -400_000.0, -500_000.0),
                Vec3::new(2_000_000.0, 600_000.0, -500_000.0),
            ],
            [128, 128, 128],
        );
        wall.positions[3] = Vec3::new(-2_000_000.0, 600_000.0, -500_000.0);
        wall.corners = 4;
        if wall
            .normal()
            .expect("a face")
            .dot(wall.positions[0])
            .is_sign_positive()
        {
            wall.positions[..4].reverse();
        }
        let mut sky = frame(&assets, lens.multiply(forward), &[]);
        sky.ring = Some([184_518.0, 93_993.0, 0.0]);
        sky.clouds = None;
        sky.sun = None;
        sky.fog = None;
        let mut device =
            Hardware::headless_filtered(fw, fh, TextureFilter::Linear).expect("an adapter");
        assert_eq!(device.begin_frame([0, 0, 0, 255]), Ok(true));
        device.begin_viewport(Viewport::frame(fw, fh));
        mercs_render::submit::Stage::new(&mut device, (fw, fh)).faces(
            &mut mercs_render::raster::DrawStats::default(),
            lens.multiply(forward),
            &[wall],
            mercs_render::raster::Lighting {
                ambient: 1.0,
                ..mercs_render::raster::Lighting::default()
            },
            &[],
            mercs_render::texture::SkyAnimation::STILL,
            mercs_render::raster::Reach::UNBOUNDED,
        );
        assert!(device.draw_sky(&sky));
        device.frame_boundary();
        let pixels = device.read_back().expect("a read-back").colour;
        let at = |y: u32| pixels[(y * fw + fw / 2) as usize];
        // The ring's top at 27°: the row it projects to.
        let top_row =
            fh as f32 / 2.0 - (93_993.0f32 / 184_518.0) / (fov / 2.0).tan() * fh as f32 / 2.0;
        let above = at((top_row - 10.0) as u32);
        let below = at((top_row + 10.0) as u32);
        let level = at(fh / 2 - 2);
        println!("far wall: above the ring {above:?}, in it {below:?}, at the horizon {level:?}");
        assert_eq!(above, [128, 128, 128, 255], "the wall above the ring");
        assert!(
            below[0] > 200 && below[1] < 40,
            "the ring over the wall: {below:?}"
        );
        assert!(
            level[0] > 200 && level[1] < 40,
            "the ring at the horizon: {level:?}"
        );
    }

    /// **The inverse is one**: a projection times a rotation, inverted,
    /// gives the identity back to within rounding.
    #[test]
    fn the_inverse_undoes_the_matrix() {
        let projection = Mat4::perspective(1.2, 16.0 / 9.0, 100.0, 4_000_000.0);
        let view = Mat4::look_along(
            Vec3::new(0.0, 0.0, 0.0),
            Vec3::new(0.3, 0.2, -1.0),
            Vec3::new(0.0, 1.0, 0.0),
        );
        let m = projection.multiply(view);
        let inv = inverse(m).unwrap();
        for row in 0..4 {
            for column in 0..4 {
                let mut sum = 0.0f64;
                for k in 0..4 {
                    sum += f64::from(m.0[row * 4 + k]) * inv[k * 4 + column];
                }
                let want = if row == column { 1.0 } else { 0.0 };
                assert!((sum - want).abs() < 1e-6, "{row} {column}: {sum}");
            }
        }
    }
}
