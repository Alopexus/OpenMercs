//! **The river's water on the device** (item 11, `water.wgsl`): a view's
//! water as one triangle list about the eye, built by the client from
//! recipe 7's course ([`crate::river_water`]). One draw a view, after the
//! world's shadows and before the plumes, blended over the world, tested
//! against the world's depth and not written to it, so the banks hide its
//! edges.

use super::{DEPTH_FORMAT, FRAME_FORMAT, Hardware, block_on};
use crate::hardware::pipeline_cache::CachedPipelines as _;
use mercs_render::device::{WATER_MARKS, WaterFrame, WaterMark, WaterMarkKind, WaterVertex};
use std::num::NonZeroU64;

/// The shader.
pub const SHADER: &str = concat!(include_str!("water.wgsl"), include_str!("fog_layer.wgsl"));
/// The shader's `Frame`: one matrix and seven vec4s, the fog layer's rows,
/// the second look's scales and the sky's own, and the marks' two rows.
const BLOCK_SIZE: u64 = 64 + 7 * 16 + mercs_render::fog_layer::TERMS_BYTES + 4 * 16 + 2 * 16;

/// `MERCS_WATER_LOOK=1`: the first look, `water.wgsl`'s `fs_main`, the water
/// before ADR 0218; anything else the second, `fs_second`, the owner's pick
/// of 2026-11-24 ("reads as much more natural now and the sun's glints are
/// looking great").
pub const LOOK_LEVER: &str = "MERCS_WATER_LOOK";
/// `MERCS_WATER_LOOK_TUNE=waves=<n>,glitter=<n>,shore=<n>,clear=<n>`: the
/// second look's scales, each 1 unless named.
pub const LOOK_TUNE_LEVER: &str = "MERCS_WATER_LOOK_TUNE";

/// Whether the second look is drawn: unless [`LOOK_LEVER`] asks for the first.
#[must_use]
pub fn second_look() -> bool {
    !std::env::var(LOOK_LEVER).is_ok_and(|word| word.trim() == "1")
}

/// [`LOOK_TUNE_LEVER`]'s word as the shader's `look` row: waves, glitter,
/// shore, clear; a name it does not know is left out.
#[must_use]
pub fn look_tune(word: Option<&str>) -> [f32; 4] {
    let mut look = [1.0; 4];
    for entry in word.unwrap_or_default().split(',') {
        let Some((name, number)) = entry.split_once('=') else {
            continue;
        };
        let Some(number) = number
            .trim()
            .parse::<f32>()
            .ok()
            .filter(|n| n.is_finite() && *n >= 0.0)
        else {
            continue;
        };
        match name.trim() {
            "waves" => look[0] = number,
            "glitter" => look[1] = number,
            "shore" => look[2] = number,
            "clear" => look[3] = number,
            _ => {}
        }
    }
    look
}

/// The run's `look` row, read once.
fn look_row() -> [f32; 4] {
    static LOOK: std::sync::OnceLock<[f32; 4]> = std::sync::OnceLock::new();
    *LOOK.get_or_init(|| look_tune(std::env::var(LOOK_TUNE_LEVER).ok().as_deref()))
}
const BLOCK_SLOT: u64 = BLOCK_SIZE.div_ceil(256) * 256;
/// A corner's bytes: its place, its flow, its tangent and its depth.
pub const VERTEX_BYTES: u64 = 12 + 8 + 8 + 4;

/// What the device holds for the water.
pub(super) struct Water {
    pipeline: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    group: wgpu::BindGroup,
    blocks: wgpu::Buffer,
    vertices: wgpu::Buffer,
    /// The second look's slope map and how it is sampled.
    slopes: wgpu::TextureView,
    sampler: wgpu::Sampler,
    /// The marks' window, how it is sampled, and what stamps it.
    marks: wgpu::TextureView,
    marks_sampler: wgpu::Sampler,
    stamp: wgpu::RenderPipeline,
    stamps: wgpu::Buffer,
}

/// Made on the first draw; whether the device refused it.
#[derive(Default)]
pub(super) struct Held {
    store: Option<Water>,
    refused: bool,
}

/// A pass's water: the views' blocks and every view's corners, end to end.
#[derive(Default)]
pub(super) struct Pending {
    blocks: Vec<u8>,
    vertices: Vec<u8>,
    /// The frame's marks as stamps, the first view's; the window's centre
    /// in the world (that view's eye, to a texel); whether they are taken.
    stamps: Vec<u8>,
    centre: Option<[f64; 2]>,
    taken: bool,
}

/// One recorded draw: its block's offset and its run of corners.
pub(super) struct Recorded {
    block: u32,
    vertices: std::ops::Range<u32>,
}

/// **One view's block**, as the shader's `Frame` reads it: the frame's own
/// rows, then where the view's eye stands from the marks' window's centre
/// (`window`, world units) and whether the window holds any marks.
#[must_use]
pub fn block(
    frame: &WaterFrame,
    depth_range: (f32, f32),
    window: [f32; 2],
    marked: bool,
) -> Vec<f32> {
    let mut floats = Vec::with_capacity((BLOCK_SIZE / 4) as usize);
    floats.extend(super::remade::clip_matrix(
        frame.view_projection,
        depth_range,
    ));
    let d = frame.sun.normalised();
    let lit = frame.sun.dot(frame.sun) > 0.0;
    floats.extend([d.x, d.y, d.z, if lit { 1.0 } else { 0.0 }]);
    floats.extend(frame.sun_colour);
    floats.push(frame.seconds);
    floats.extend(frame.ambient);
    floats.push(0.0);
    match frame.fog {
        Some(fog) => {
            floats.extend([fog.distance, fog.scale, 1.0, fog.curve.index()]);
            floats.extend(fog.colour.map(|c| f32::from(c) / 255.0));
            floats.push(0.0);
        }
        None => floats.extend([0.0; 8]),
    }
    for colour in frame.sky {
        floats.extend(colour);
        floats.push(0.0);
    }
    // The mist's layer of fog (ADR 0207).
    floats.extend(mercs_render::raster::FogLayer::terms(
        frame.fog.and_then(|fog| fog.layer),
    ));
    // The second look's scales, then the marks (ADR 0218).
    floats.extend(look_row());
    // The sky's own: its clouds, its disc and its stars.
    match frame.sky_more {
        Some(more) => {
            floats.extend(more.cloud);
            floats.push(more.cover);
            let (way, colour) = more.disc.map_or(([0.0; 3], [0.0; 3]), |(way, colour)| {
                let way = way.normalised();
                ([way.x, way.y, way.z], colour)
            });
            floats.extend(way);
            floats.push(more.stars);
            floats.extend(colour);
            floats.push(if more.moon { 1.0 } else { 0.0 });
        }
        None => floats.extend([0.0; 12]),
    }
    // The marks' rows: whether the window holds any and their foam; where
    // the view's eye stands from the window's centre, and one over its side.
    floats.extend([if marked { 1.0 } else { 0.0 }, frame.foam, 0.0, 0.0]);
    floats.extend([window[0], window[1], 1.0 / WINDOW_SIDE, 0.0]);
    floats
}

/// **A corner as the vertex buffer holds it.**
pub fn vertex_bytes(vertex: &WaterVertex, out: &mut Vec<u8>) {
    for f in vertex
        .position
        .iter()
        .chain(&vertex.flow)
        .chain(&vertex.tangent)
        .chain(std::iter::once(&vertex.depth))
    {
        out.extend_from_slice(&f.to_le_bytes());
    }
}

/// The slope map's side, texels; what its slope and moment channels span
/// (the shader's `SLOPE_SPAN` and `MOMENT_SPAN`); its own root-mean-square
/// slope; and how many waves it sums.
pub const SLOPES_SIDE: u32 = 256;
pub const SLOPE_SPAN: f32 = 0.8;
pub const MOMENT_SPAN: f32 = 0.16;
pub const SLOPES_RMS: f32 = 0.11;
const SLOPE_WAVES: usize = 64;

/// **The second look's slope map** (ADR 0218): a tiling field of small
/// waves, each a whole number of cycles across the tile so its edges meet,
/// most running within 65 degrees of the tile's `u` (the flow, or a lake's
/// wind) and one in seven any way, from 3 to 40 cycles a tile with the most
/// slope at 8, their phases drawn from a fixed seed. Its levels, the finest
/// first, as RGBA8: the slope along `u` and `v` (0.5 none, [`SLOPE_SPAN`]
/// across the byte), the mean of the slope's square over the texel
/// ([`MOMENT_SPAN`] the byte), and the height (0.5 the mean). A coarser
/// level's slopes are its four texels' mean and its moment their moments'
/// mean, so it still knows how rough the water it averaged was.
#[must_use]
#[allow(
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss
)]
pub fn slope_map() -> Vec<Vec<u8>> {
    use std::f32::consts::TAU;
    let side = SLOPES_SIDE as usize;
    let mut state = 0x9e37_79b9_u32;
    let mut next = move || {
        state = state.wrapping_mul(747_796_405).wrapping_add(2_891_336_453);
        let word = ((state >> ((state >> 28) + 4)) ^ state).wrapping_mul(277_803_737);
        ((word >> 22) ^ word) as f32 / 4_294_967_296.0
    };
    // Each wave: its cycles along u and v, its slope's size, its phase.
    let mut waves: Vec<(f32, f32, f32, f32)> = Vec::with_capacity(SLOPE_WAVES);
    while waves.len() < SLOPE_WAVES {
        let cycles = 3.0 * (40.0_f32 / 3.0).powf(next());
        let way = if next() < 0.86 {
            (next() - 0.5) * 2.27
        } else {
            next() * TAU
        };
        let (kx, ky) = ((cycles * way.cos()).round(), (cycles * way.sin()).round());
        let k = kx.hypot(ky);
        if k < 2.5 {
            continue;
        }
        let size = if k < 8.0 {
            (k / 8.0).powf(1.5)
        } else {
            (k / 8.0).powf(-0.75)
        };
        waves.push((kx, ky, size, next() * TAU));
    }
    let count = side * side;
    let (mut sx, mut sy, mut high) = (
        vec![0.0_f32; count],
        vec![0.0_f32; count],
        vec![0.0_f32; count],
    );
    for y in 0..side {
        for x in 0..side {
            let (u, v) = (
                (x as f32 + 0.5) / side as f32,
                (y as f32 + 0.5) / side as f32,
            );
            let i = y * side + x;
            for &(kx, ky, size, phase) in &waves {
                let k = kx.hypot(ky);
                let (sin, cos) = (TAU * (kx * u + ky * v) + phase).sin_cos();
                sx[i] += size * kx / k * cos;
                sy[i] += size * ky / k * cos;
                high[i] += size / k * sin;
            }
        }
    }
    let rms = (sx.iter().zip(&sy).map(|(a, b)| a * a + b * b).sum::<f32>() / count as f32).sqrt();
    let tallest = high.iter().fold(0.0_f32, |most, h| most.max(h.abs()));
    for i in 0..count {
        sx[i] *= SLOPES_RMS / rms;
        sy[i] *= SLOPES_RMS / rms;
        high[i] *= 0.5 / tallest;
    }
    let mut moment: Vec<f32> = sx.iter().zip(&sy).map(|(a, b)| a * a + b * b).collect();
    let byte = |value: f32| (value * 255.0).round().clamp(0.0, 255.0) as u8;
    let mut levels = Vec::new();
    let mut side = side;
    loop {
        let mut bytes = Vec::with_capacity(side * side * 4);
        for i in 0..side * side {
            bytes.extend([
                byte(sx[i] / SLOPE_SPAN + 0.5),
                byte(sy[i] / SLOPE_SPAN + 0.5),
                byte(moment[i] / MOMENT_SPAN),
                byte(high[i] + 0.5),
            ]);
        }
        levels.push(bytes);
        if side == 1 {
            break;
        }
        let half = side / 2;
        let halve = |field: &[f32]| -> Vec<f32> {
            (0..half * half)
                .map(|i| {
                    let (x, y) = (2 * (i % half), 2 * (i / half));
                    (field[y * side + x]
                        + field[y * side + x + 1]
                        + field[(y + 1) * side + x]
                        + field[(y + 1) * side + x + 1])
                        / 4.0
                })
                .collect()
        };
        (sx, sy, high, moment) = (halve(&sx), halve(&sy), halve(&high), halve(&moment));
        side = half;
    }
    levels
}

/// The slope map on the device, every level, and its sampler: repeating,
/// between texels and between levels, and along a glancing view.
fn slopes_texture(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
) -> (wgpu::TextureView, wgpu::Sampler) {
    let levels = slope_map();
    #[allow(clippy::cast_possible_truncation)]
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("water slopes"),
        size: wgpu::Extent3d {
            width: SLOPES_SIDE,
            height: SLOPES_SIDE,
            depth_or_array_layers: 1,
        },
        mip_level_count: levels.len() as u32,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    for (level, bytes) in levels.iter().enumerate() {
        let side = SLOPES_SIDE >> level;
        #[allow(clippy::cast_possible_truncation)]
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &texture,
                mip_level: level as u32,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            bytes,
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
    let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
        label: Some("water slopes"),
        address_mode_u: wgpu::AddressMode::Repeat,
        address_mode_v: wgpu::AddressMode::Repeat,
        address_mode_w: wgpu::AddressMode::Repeat,
        mag_filter: wgpu::FilterMode::Linear,
        min_filter: wgpu::FilterMode::Linear,
        mipmap_filter: wgpu::FilterMode::Linear,
        anisotropy_clamp: 8,
        ..wgpu::SamplerDescriptor::default()
    });
    (
        texture.create_view(&wgpu::TextureViewDescriptor::default()),
        sampler,
    )
}

/// **The marks' window** (`water_marks.wgsl`): its side in texels and in
/// world units (256 m, a quarter of a metre a texel), and a stamp's bytes
/// (a mark's two rows).
pub const WINDOW_TEXELS: u32 = 1_024;
pub const WINDOW_SIDE: f32 = 25_600.0;
pub const STAMP_BYTES: u64 = 32;
/// The stamp's shader.
pub const STAMP_SHADER: &str = include_str!("water_marks.wgsl");
const WINDOW_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;

/// **A mark as the stamp's instance holds it**: its centre from the
/// window's (the view's eye `shift` from it), its age and height; its
/// length, speed, life and kind.
pub fn stamp_bytes(mark: &WaterMark, shift: [f32; 2], out: &mut Vec<u8>) {
    for f in [
        mark.at[0] + shift[0],
        mark.at[1] + shift[1],
        mark.age,
        mark.height,
        mark.length,
        mark.speed,
        mark.life,
        match mark.kind {
            WaterMarkKind::Ring => 0.0,
            WaterMarkKind::Churn => 1.0,
            WaterMarkKind::Foam => 2.0,
        },
    ] {
        out.extend_from_slice(&f.to_le_bytes());
    }
}

/// The window's target and how the water samples it: between texels,
/// nothing repeated.
fn marks_window(device: &wgpu::Device) -> (wgpu::TextureView, wgpu::Sampler) {
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("water marks"),
        size: wgpu::Extent3d {
            width: WINDOW_TEXELS,
            height: WINDOW_TEXELS,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: WINDOW_FORMAT,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
    });
    let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
        label: Some("water marks"),
        mag_filter: wgpu::FilterMode::Linear,
        min_filter: wgpu::FilterMode::Linear,
        ..wgpu::SamplerDescriptor::default()
    });
    (
        texture.create_view(&wgpu::TextureViewDescriptor::default()),
        sampler,
    )
}

/// The stamps' pipeline: a quad a mark from its instance, summed into the
/// window.
fn stamp_pipeline(device: &wgpu::Device) -> wgpu::RenderPipeline {
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("water_marks.wgsl"),
        source: wgpu::ShaderSource::Wgsl(STAMP_SHADER.into()),
    });
    let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("water marks"),
        bind_group_layouts: &[],
        push_constant_ranges: &[],
    });
    let attributes = wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x4];
    let sum = wgpu::BlendComponent {
        src_factor: wgpu::BlendFactor::One,
        dst_factor: wgpu::BlendFactor::One,
        operation: wgpu::BlendOperation::Add,
    };
    device.render_pipeline_cached(&wgpu::RenderPipelineDescriptor {
        label: Some("water marks"),
        layout: Some(&layout),
        vertex: wgpu::VertexState {
            module: &module,
            entry_point: Some("vs_main"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            buffers: &[wgpu::VertexBufferLayout {
                array_stride: STAMP_BYTES,
                step_mode: wgpu::VertexStepMode::Instance,
                attributes: &attributes,
            }],
        },
        primitive: wgpu::PrimitiveState {
            cull_mode: None,
            ..wgpu::PrimitiveState::default()
        },
        depth_stencil: None,
        multisample: wgpu::MultisampleState::default(),
        fragment: Some(wgpu::FragmentState {
            module: &module,
            entry_point: Some("fs_main"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format: WINDOW_FORMAT,
                blend: Some(wgpu::BlendState {
                    color: sum,
                    alpha: sum,
                }),
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        multiview: None,
        cache: None,
    })
}

fn stamps_buffer(device: &wgpu::Device, size: u64) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("water marks"),
        size,
        usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

fn make_group(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    blocks: &wgpu::Buffer,
    slopes: &wgpu::TextureView,
    sampler: &wgpu::Sampler,
    marks: &wgpu::TextureView,
    marks_sampler: &wgpu::Sampler,
) -> wgpu::BindGroup {
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("water"),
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
                resource: wgpu::BindingResource::TextureView(slopes),
            },
            wgpu::BindGroupEntry {
                binding: 2,
                resource: wgpu::BindingResource::Sampler(sampler),
            },
            wgpu::BindGroupEntry {
                binding: 3,
                resource: wgpu::BindingResource::TextureView(marks),
            },
            wgpu::BindGroupEntry {
                binding: 4,
                resource: wgpu::BindingResource::Sampler(marks_sampler),
            },
        ],
    })
}

fn blocks_buffer(device: &wgpu::Device, size: u64) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("water blocks"),
        size,
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

fn vertices_buffer(device: &wgpu::Device, size: u64) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("water"),
        size,
        usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

impl Water {
    fn new(device: &wgpu::Device, queue: &wgpu::Queue) -> Self {
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("water"),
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
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 3,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 4,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("water.wgsl"),
            source: wgpu::ShaderSource::Wgsl(SHADER.into()),
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("water"),
            bind_group_layouts: &[&layout],
            push_constant_ranges: &[],
        });
        let attributes = wgpu::vertex_attr_array![
            0 => Float32x3, 1 => Float32x2, 2 => Float32x2, 3 => Float32
        ];
        let over = wgpu::BlendComponent {
            src_factor: wgpu::BlendFactor::One,
            dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
            operation: wgpu::BlendOperation::Add,
        };
        let pipeline = device.render_pipeline_cached(&wgpu::RenderPipelineDescriptor {
            label: Some("water"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("vs_main"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                buffers: &[wgpu::VertexBufferLayout {
                    array_stride: VERTEX_BYTES,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &attributes,
                }],
            },
            primitive: wgpu::PrimitiveState {
                cull_mode: None,
                ..wgpu::PrimitiveState::default()
            },
            // Against the world's depth, and not written to it.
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
                entry_point: Some(if second_look() {
                    "fs_second"
                } else {
                    "fs_main"
                }),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: FRAME_FORMAT,
                    blend: Some(wgpu::BlendState {
                        color: over,
                        // RGB always uses the ordinary water cover. Alpha
                        // carries the separate surface tag until the sheen
                        // composite restores it to one (ADR 0262).
                        alpha: if super::sheen::marks_water() {
                            wgpu::BlendComponent {
                                src_factor: wgpu::BlendFactor::Constant,
                                dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
                                operation: wgpu::BlendOperation::Add,
                            }
                        } else {
                            over
                        },
                    }),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview: None,
            cache: None,
        });
        let blocks = blocks_buffer(device, 4 * BLOCK_SLOT);
        let (slopes, sampler) = slopes_texture(device, queue);
        let (marks, marks_sampler) = marks_window(device);
        let group = make_group(
            device,
            &layout,
            &blocks,
            &slopes,
            &sampler,
            &marks,
            &marks_sampler,
        );
        Self {
            pipeline,
            layout,
            group,
            blocks,
            vertices: vertices_buffer(device, 4_096 * VERTEX_BYTES),
            slopes,
            sampler,
            marks,
            marks_sampler,
            stamp: stamp_pipeline(device),
            stamps: stamps_buffer(device, WATER_MARKS as u64 * STAMP_BYTES),
        }
    }
}

impl Hardware {
    /// **Record one view's water**: the view's block, its corners after
    /// the pass's others, one command. `false` with none, or when the
    /// device refused the pipeline.
    pub(super) fn record_water(
        &mut self,
        frame: &WaterFrame,
        triangles: &[WaterVertex],
        marks: &[WaterMark],
    ) -> bool {
        if self.water.refused || triangles.is_empty() {
            return false;
        }
        if self.water.store.is_none() {
            let device = &self.gpu.device;
            device.push_error_scope(wgpu::ErrorFilter::Validation);
            let made = Water::new(device, &self.gpu.queue);
            if let Some(error) = block_on(device.pop_error_scope()) {
                eprintln!("water: the device will not draw the water ({error})");
                self.water.refused = true;
                return false;
            }
            self.water.store = Some(made);
        }
        let pending = &mut self.pass.water;
        // The marks' window is placed about the frame's first view, to a
        // texel, and stamped with that view's marks; every view finds its
        // own eye in it.
        let centre = *pending.centre.get_or_insert_with(|| {
            let texel = f64::from(WINDOW_SIDE) / f64::from(WINDOW_TEXELS);
            frame.eye.map(|at| (at / texel).round() * texel)
        });
        #[allow(clippy::cast_possible_truncation)]
        let shift = [
            (frame.eye[0] - centre[0]) as f32,
            (frame.eye[1] - centre[1]) as f32,
        ];
        if !pending.taken {
            pending.taken = true;
            for mark in marks.iter().take(WATER_MARKS) {
                stamp_bytes(mark, shift, &mut pending.stamps);
            }
        }
        let marked = !pending.stamps.is_empty();
        let floats = block(frame, self.viewport.depth_range, shift, marked);
        let at = pending.blocks.len().div_ceil(256) * 256;
        pending.blocks.resize(at, 0);
        for f in &floats {
            pending.blocks.extend_from_slice(&f.to_le_bytes());
        }
        pending.blocks.resize(at + BLOCK_SLOT as usize, 0);
        let first = (pending.vertices.len() as u64 / VERTEX_BYTES) as u32;
        for vertex in triangles {
            vertex_bytes(vertex, &mut pending.vertices);
        }
        self.pass.commands.push(super::Command::Water(Recorded {
            block: at as u32,
            vertices: first..first + triangles.len() as u32,
        }));
        true
    }

    /// Put the pass's blocks and corners in their buffers, growing them.
    pub(super) fn upload_water_pass(&mut self) {
        let Some(store) = &mut self.water.store else {
            return;
        };
        let pending = &self.pass.water;
        if pending.blocks.is_empty() {
            return;
        }
        let device = &self.gpu.device;
        let wanted = pending.blocks.len() as u64;
        if wanted > store.blocks.size() {
            store.blocks = blocks_buffer(device, wanted.next_power_of_two());
            store.group = make_group(
                device,
                &store.layout,
                &store.blocks,
                &store.slopes,
                &store.sampler,
                &store.marks,
                &store.marks_sampler,
            );
        }
        let wanted = pending.vertices.len() as u64;
        if wanted > store.vertices.size() {
            store.vertices = vertices_buffer(device, wanted.next_power_of_two());
        }
        self.gpu
            .queue
            .write_buffer(&store.blocks, 0, &pending.blocks);
        self.gpu
            .queue
            .write_buffer(&store.vertices, 0, &pending.vertices);
        if !pending.stamps.is_empty() {
            let wanted = pending.stamps.len() as u64;
            if wanted > store.stamps.size() {
                store.stamps = stamps_buffer(device, wanted.next_power_of_two());
            }
            self.gpu
                .queue
                .write_buffer(&store.stamps, 0, &pending.stamps);
        }
    }

    /// **Stamp the frame's marks into their window** (`water_marks.wgsl`),
    /// a pass of its own before the world's: the window cleared, a quad a
    /// mark, summed. Nothing where the frame has none.
    pub(super) fn encode_water_marks(&self, encoder: &mut wgpu::CommandEncoder) {
        let Some(store) = &self.water.store else {
            return;
        };
        let stamps = &self.pass.water.stamps;
        if stamps.is_empty() {
            return;
        }
        let pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("water marks"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &store.marks,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
        });
        let mut pass =
            crate::hardware::pass_census::Pass::new(pass, "water encode_water_marks pass");
        pass.set_pipeline(&store.stamp);
        pass.set_vertex_buffer(0, store.stamps.slice(..));
        #[allow(clippy::cast_possible_truncation)]
        pass.draw(0..6, 0..(stamps.len() as u64 / STAMP_BYTES) as u32);
    }

    /// Replay one recorded draw in the world's render pass. Leaves the
    /// pass's pipeline, first group and vertex buffer changed.
    pub(super) fn encode_water(&self, pass: &mut wgpu::RenderPass<'_>, recorded: &Recorded) {
        let pass = &mut crate::hardware::pass_census::In::new(pass, "water encode_water");
        let Some(store) = &self.water.store else {
            return;
        };
        pass.set_bind_group(0, &store.group, &[recorded.block]);
        // Packed alpha on the fitted path is 1 - cover/2. This
        // reserves zero for vegetation, including next to opaque water.
        let base = if self.mask_sheen_plants() { 0.5 } else { 0.0 };
        pass.set_blend_constant(wgpu::Color {
            a: base,
            ..wgpu::Color::TRANSPARENT
        });
        pass.set_pipeline(&store.pipeline);
        pass.set_vertex_buffer(0, store.vertices.slice(..));
        pass.draw(recorded.vertices.clone(), 0..1);
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    /// **The shader parses and validates**, with no device: a WGSL error
    /// refuses the pipeline on every device, and the draw is then silently
    /// skipped (item 11's spray once named a value `from`, a reserved word,
    /// and every plume, item 9's too, went undrawn).
    pub(crate) fn the_shader_parses_and_validates() {
        let module = wgpu::naga::front::wgsl::parse_str(SHADER).expect("the shader parses");
        wgpu::naga::valid::Validator::new(
            wgpu::naga::valid::ValidationFlags::all(),
            wgpu::naga::valid::Capabilities::all(),
        )
        .validate(&module)
        .expect("SHADER validates");
    }

    /// **The block is the shader's**: its size, and the struct's fields in
    /// the order `water.wgsl` declares them.
    pub(crate) fn the_block_is_the_shaders() {
        let start = SHADER.find("struct Frame {").unwrap();
        let body = &SHADER[start..start + SHADER[start..].find('}').unwrap()];
        let mut at = 0;
        for field in [
            "view_projection:",
            "sun:",
            "sun_colour:",
            "ambient:",
            "fog:",
            "fog_colour:",
            "zenith:",
            "horizon:",
            "fog_layer:",
            "look:",
            "cloud:",
            "disc:",
            "disc_colour:",
            "mark_count:",
            "window:",
        ] {
            let found = body[at..].find(field).unwrap_or_else(|| panic!("{field}"));
            at += found + field.len();
        }
        let frame = WaterFrame {
            view_projection: mercs_render::math::Mat4::IDENTITY,
            sun: mercs_render::math::Vec3::new(0.0, -1.0, 0.0),
            sun_colour: [1.0; 3],
            ambient: [0.2; 3],
            fog: None,
            sky: [[0.3, 0.4, 0.8], [0.7, 0.75, 0.8]],
            seconds: 3.5,
            eye: [0.0; 2],
            foam: 0.5,
            sky_more: None,
        };
        let floats = block(&frame, (0.0, 1.0), [150.0, -250.0], true);
        assert_eq!(floats.len() as u64 * 4, BLOCK_SIZE);
        // The clock rides in the sun's colour's `w`.
        assert_eq!(floats[16 + 4 + 3], 3.5);
        // The last two rows: the window holds marks, and their foam; where
        // the view's eye stands in it, and one over its side.
        let at = floats.len() - 8;
        assert_eq!(floats[at..at + 2], [1.0, 0.5]);
        assert_eq!(floats[at + 4..at + 6], [150.0, -250.0]);
        assert!((floats[at + 6] * WINDOW_SIDE - 1.0).abs() < 1e-6);
        // The second look's scales stand before them, each 1 unset, then
        // the sky's own: none here, its three rows zero.
        assert_eq!(floats[at - 16..at - 12], [1.0; 4]);
        assert_eq!(floats[at - 12..at], [0.0; 12]);
        let sky = mercs_render::device::WaterSky {
            cloud: [0.2, 0.3, 0.4],
            cover: 0.6,
            disc: Some((
                mercs_render::math::Vec3::new(0.0, 2.0, 0.0),
                [0.9, 0.8, 0.7],
            )),
            moon: true,
            stars: 0.5,
        };
        let with_sky = block(
            &WaterFrame {
                sky_more: Some(sky),
                ..frame
            },
            (0.0, 1.0),
            [0.0; 2],
            false,
        );
        assert_eq!(
            with_sky[at - 12..at],
            [0.2, 0.3, 0.4, 0.6, 0.0, 1.0, 0.0, 0.5, 0.9, 0.8, 0.7, 1.0]
        );
        assert_eq!(with_sky[at], 0.0);
        assert_eq!(
            look_tune(Some("waves=0.5, clear=2,what=3,shore=x")),
            [0.5, 1.0, 1.0, 2.0]
        );
    }

    /// **The stamp's shader parses and validates**, and its window is the
    /// block's: half its side in metres.
    pub(crate) fn the_stamps_shader_validates_and_its_window_is_the_blocks() {
        let module =
            wgpu::naga::front::wgsl::parse_str(STAMP_SHADER).expect("the stamp's shader parses");
        wgpu::naga::valid::Validator::new(
            wgpu::naga::valid::ValidationFlags::all(),
            wgpu::naga::valid::Capabilities::all(),
        )
        .validate(&module)
        .expect("STAMP_SHADER validates");
        assert!(STAMP_SHADER.contains(&format!("const HALF: f32 = {:.1};", WINDOW_SIDE / 200.0)));
    }

    /// **A stamp is a mark's two rows**, its centre moved from the view's
    /// eye to the window's centre.
    #[test]
    fn a_stamp_is_its_marks_two_rows_about_the_window() {
        let mut bytes = Vec::new();
        stamp_bytes(
            &WaterMark {
                at: [100.0, -200.0],
                age: 1.5,
                height: 0.2,
                length: 2.0,
                speed: 4.0,
                life: 6.0,
                kind: WaterMarkKind::Foam,
            },
            [10.0, 20.0],
            &mut bytes,
        );
        assert_eq!(bytes.len() as u64, STAMP_BYTES);
        let floats: Vec<f32> = bytes
            .chunks_exact(4)
            .map(|b| f32::from_le_bytes(b.try_into().unwrap()))
            .collect();
        assert_eq!(floats, [110.0, -180.0, 1.5, 0.2, 2.0, 4.0, 6.0, 2.0]);
    }

    /// **The slope map**: nine levels down to one texel; as rough as it
    /// says and level on the whole; its edges meet; and its coarsest level,
    /// whose slope has averaged to nothing, still holds the roughness in
    /// its moment. The shader reads its channels by the same spans.
    #[test]
    fn the_slope_map_tiles_and_keeps_its_roughness() {
        let levels = slope_map();
        assert_eq!(levels.len(), 9);
        let side = SLOPES_SIDE as usize;
        assert_eq!(levels[0].len(), side * side * 4);
        assert_eq!(levels[8].len(), 4);
        let slope = |x: usize, y: usize| {
            let at = (y * side + x) * 4;
            [
                (f32::from(levels[0][at]) / 255.0 - 0.5) * SLOPE_SPAN,
                (f32::from(levels[0][at + 1]) / 255.0 - 0.5) * SLOPE_SPAN,
            ]
        };
        let (mut square, mut mean) = (0.0_f32, [0.0_f32; 2]);
        for y in 0..side {
            for x in 0..side {
                let s = slope(x, y);
                square += s[0] * s[0] + s[1] * s[1];
                mean[0] += s[0];
                mean[1] += s[1];
            }
        }
        let count = (side * side) as f32;
        let rms = (square / count).sqrt();
        assert!((rms - SLOPES_RMS).abs() < 0.005, "rms slope {rms}");
        assert!(mean[0].abs() / count < 0.003 && mean[1].abs() / count < 0.003);
        // Across the tile's edge a texel's neighbour is as near as any.
        let step = |a: [f32; 2], b: [f32; 2]| (a[0] - b[0]).abs() + (a[1] - b[1]).abs();
        let (mut across, mut within) = (0.0_f32, 0.0_f32);
        for y in 0..side {
            across += step(slope(side - 1, y), slope(0, y)) + step(slope(y, side - 1), slope(y, 0));
            within += step(slope(100, y), slope(101, y)) + step(slope(y, 100), slope(y, 101));
        }
        assert!(
            across < 1.5 * within,
            "edge {across} against inside {within}"
        );
        // The coarsest level: no slope left, the moment the map's own.
        let last = &levels[8];
        assert!((i32::from(last[0]) - 128).abs() <= 1 && (i32::from(last[1]) - 128).abs() <= 1);
        let moment = f32::from(last[2]) / 255.0 * MOMENT_SPAN;
        assert!(
            (moment - SLOPES_RMS * SLOPES_RMS).abs() < 0.002,
            "moment {moment}"
        );
        assert!(SHADER.contains(&format!("const SLOPE_SPAN: f32 = {SLOPE_SPAN};")));
        assert!(SHADER.contains(&format!("const MOMENT_SPAN: f32 = {MOMENT_SPAN};")));
    }

    /// **A corner is 32 bytes** in the attributes' order.
    pub(crate) fn a_corner_is_its_attributes() {
        let mut bytes = Vec::new();
        vertex_bytes(
            &WaterVertex {
                position: [1.0, 2.0, 3.0],
                flow: [4.0, 5.0],
                tangent: [6.0, 7.0],
                depth: 8.0,
            },
            &mut bytes,
        );
        assert_eq!(bytes.len() as u64, VERTEX_BYTES);
        assert_eq!(f32::from_le_bytes(bytes[12..16].try_into().unwrap()), 4.0);
        assert_eq!(f32::from_le_bytes(bytes[28..32].try_into().unwrap()), 8.0);
    }
}
