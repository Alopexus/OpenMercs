//! **The dash's 3D model drawn by the device** (`docs/PLAN_ENHANCED_HUD.md`,
//! step E5): a Mech's own archive model (the owner, 2026-09-30: the game's
//! own faces, for their in-universe charm, and so every chassis has one),
//! each face in its section's armour colour, drawn into a small target of
//! its own with its own depth, then copied into its rectangle of the
//! cockpit interior's screen atlas (`super::interior`), after that screen's
//! canvas and before its finer levels are made again. Each chassis's faces
//! are uploaded the first time one is asked for, and held by its key.
//!
//! **A model drawn over its page** (`InteriorDoll::over`, the Clan band's
//! MFD, the owner, 2026-11-01) goes straight into the atlas instead, with
//! an atlas-sized depth, so the page's map shows round it. The Inner
//! Sphere's pages keep the copy: their pixels stay exactly as they were
//! (a viewport moved into the atlas could snap an edge differently).
//!
//! **Self-contained**, as its siblings are (the examples include
//! `hardware.rs` by path): the caller hands it the atlas.
#![allow(dead_code)] // the examples include `hardware.rs` by path and draw no dolls
use crate::hardware::pipeline_cache::CachedPipelines as _;
use std::collections::HashMap;
use std::num::NonZeroU64;

use mercs_render::device::{DollVertex, InteriorDoll};
use wgpu::util::DeviceExt;

use super::{Gpu, block_on};

const SHADER: &str = include_str!("doll.wgsl");
/// The shader's `Doll`, in bytes, and the slot a draw's takes.
const DOLL_SIZE: u64 = 2 * 64 + 12 * 16 + 16;
const DOLL_SLOT: u64 = DOLL_SIZE.div_ceil(256) * 256;
/// The most dolls one frame draws: the dash's two side displays, and room.
pub const MAX_DOLLS: usize = 4;
const COLOUR: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
const DEPTH: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;

/// A corner's bytes: its place, its normal and its section.
const STRIDE: u64 = 36;
const ATTRIBUTES: [wgpu::VertexAttribute; 5] = wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Uint32, 3 => Float32, 4 => Uint32];

/// The pipeline, the draws' uniforms and the target, grown to the largest
/// doll asked for.
pub(super) struct DollGpu {
    pipeline: wgpu::RenderPipeline,
    buffer: wgpu::Buffer,
    group: wgpu::BindGroup,
    /// Each chassis's faces as held, by its key, and their corners.
    models: HashMap<u64, (wgpu::Buffer, u32)>,
    target: Option<(
        wgpu::Texture,
        wgpu::TextureView,
        wgpu::TextureView,
        (u32, u32),
    )>,
    /// The depth the dolls drawn over their pages take, the atlas's size.
    over_depth: Option<(wgpu::TextureView, (u32, u32))>,
}

impl DollGpu {
    pub(super) fn new(gpu: &Gpu) -> Result<Self, String> {
        let device = &gpu.device;
        device.push_error_scope(wgpu::ErrorFilter::Validation);
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("dash dolls"),
            source: wgpu::ShaderSource::Wgsl(SHADER.into()),
        });
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("dash dolls"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: true,
                    min_binding_size: NonZeroU64::new(DOLL_SIZE),
                },
                count: None,
            }],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("dash dolls"),
            bind_group_layouts: &[&layout],
            push_constant_ranges: &[],
        });
        let pipeline = device.render_pipeline_cached(&wgpu::RenderPipelineDescriptor {
            label: Some("dash dolls"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("vs_doll"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                buffers: &[wgpu::VertexBufferLayout {
                    array_stride: STRIDE,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &ATTRIBUTES,
                }],
            },
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("fs_doll"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: COLOUR,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                cull_mode: None,
                ..wgpu::PrimitiveState::default()
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: DEPTH,
                depth_write_enabled: true,
                depth_compare: wgpu::CompareFunction::Less,
                stencil: wgpu::StencilState::default(),
                bias: wgpu::DepthBiasState::default(),
            }),
            multisample: wgpu::MultisampleState::default(),
            multiview: None,
            cache: None,
        });
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("dash dolls"),
            size: DOLL_SLOT * MAX_DOLLS as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("dash dolls"),
            layout: &layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                    buffer: &buffer,
                    offset: 0,
                    size: NonZeroU64::new(DOLL_SIZE),
                }),
            }],
        });
        if let Some(error) = block_on(device.pop_error_scope()) {
            return Err(format!("the dash dolls' pipeline was refused: {error}"));
        }
        Ok(Self {
            pipeline,
            buffer,
            group,
            models: HashMap::new(),
            target: None,
            over_depth: None,
        })
    }

    /// Grow the target to at least `size`.
    fn grow(&mut self, gpu: &Gpu, size: (u32, u32)) {
        let fits = self
            .target
            .as_ref()
            .is_some_and(|(_, _, _, (w, h))| *w >= size.0 && *h >= size.1);
        if !fits {
            let grown = (
                size.0.max(self.target.as_ref().map_or(0, |t| t.3.0)),
                size.1.max(self.target.as_ref().map_or(0, |t| t.3.1)),
            );
            let extent = wgpu::Extent3d {
                width: grown.0,
                height: grown.1,
                depth_or_array_layers: 1,
            };
            let colour = gpu.device.create_texture(&wgpu::TextureDescriptor {
                label: Some("dash doll"),
                size: extent,
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: COLOUR,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
                view_formats: &[],
            });
            let depth = gpu.device.create_texture(&wgpu::TextureDescriptor {
                label: Some("dash doll depth"),
                size: extent,
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: DEPTH,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                view_formats: &[],
            });
            let colour_view = colour.create_view(&wgpu::TextureViewDescriptor::default());
            let depth_view = depth.create_view(&wgpu::TextureViewDescriptor::default());
            self.target = Some((colour, colour_view, depth_view, grown));
        }
    }

    /// Grow the atlas-sized depth to `size`, for the dolls drawn over their
    /// pages ([`InteriorDoll::over`]): a depth attachment is its colour
    /// attachment's size.
    fn grow_over(&mut self, gpu: &Gpu, size: (u32, u32)) {
        if self.over_depth.as_ref().is_some_and(|(_, s)| *s == size) {
            return;
        }
        let depth = gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("dash doll depth over its page"),
            size: wgpu::Extent3d {
                width: size.0,
                height: size.1,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: DEPTH,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        });
        let view = depth.create_view(&wgpu::TextureViewDescriptor::default());
        self.over_depth = Some((view, size));
    }

    /// **Draw each doll into `atlas`**, in `encoder`, a chassis's faces
    /// uploaded the first time. A doll drawn [`InteriorDoll::over`] its
    /// page goes straight into `target` (the atlas's finest level, its
    /// bytes), scissored to the rows of its rectangle that have scanned in,
    /// so only the model's own pixels cover the page; every other one into
    /// its own target, its rectangle cleared to black, then copied to its
    /// place, as ever. Returns how many were drawn.
    pub(super) fn encode(
        &mut self,
        gpu: &Gpu,
        encoder: &mut wgpu::CommandEncoder,
        atlas: &wgpu::Texture,
        target: &wgpu::TextureView,
        dolls: &[InteriorDoll<'_>],
    ) -> usize {
        let size = atlas.size();
        let dolls: Vec<&InteriorDoll<'_>> = dolls
            .iter()
            .filter(|d| {
                d.width > 0
                    && d.height > 0
                    && d.x + d.width <= size.width
                    && d.y + d.height <= size.height
                    && !d.vertices.is_empty()
            })
            .take(MAX_DOLLS)
            .collect();
        for d in &dolls {
            self.models.entry(d.key).or_insert_with(|| {
                let mut bytes = Vec::with_capacity(d.vertices.len() * STRIDE as usize);
                for v in d.vertices {
                    let DollVertex {
                        position,
                        normal,
                        section,
                        across,
                        back,
                    } = *v;
                    for f in position.into_iter().chain(normal) {
                        bytes.extend_from_slice(&f.to_le_bytes());
                    }
                    bytes.extend_from_slice(&section.to_le_bytes());
                    bytes.extend_from_slice(&across.to_le_bytes());
                    bytes.extend_from_slice(&u32::from(back).to_le_bytes());
                }
                let buffer = gpu
                    .device
                    .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                        label: Some("dash doll faces"),
                        contents: &bytes,
                        usage: wgpu::BufferUsages::VERTEX,
                    });
                (buffer, d.vertices.len() as u32)
            });
        }
        // **Only what this frame draws is kept**: a posed doll's key moves
        // with its pose (`cockpit_instruments::pose_key`), and an old pose
        // would otherwise stay on the device for the mission's life.
        self.models
            .retain(|key, _| dolls.iter().any(|d| d.key == *key));
        if dolls.is_empty() {
            return 0;
        }
        let mut bytes = vec![0u8; DOLL_SLOT as usize * dolls.len()];
        for (k, d) in dolls.iter().enumerate() {
            let mut floats: Vec<f32> = Vec::with_capacity((DOLL_SIZE / 4) as usize);
            floats.extend(d.clip);
            floats.extend(d.turn);
            floats.extend(d.colours.iter().flatten());
            floats.extend(d.split);
            let at = k * DOLL_SLOT as usize;
            for (i, f) in floats.iter().enumerate() {
                bytes[at + i * 4..at + i * 4 + 4].copy_from_slice(&f.to_le_bytes());
            }
        }
        gpu.queue.write_buffer(&self.buffer, 0, &bytes);
        // Only the rows up from its foot that have scanned in are drawn; the
        // page's own pixels stand above them.
        let top_of = |d: &InteriorDoll<'_>| {
            ((1.0 - d.shown.clamp(0.0, 1.0)) * d.height as f32).round() as u32
        };
        if dolls.iter().any(|d| d.over) {
            self.grow_over(gpu, (size.width, size.height));
            if let Some((depth, _)) = &self.over_depth {
                // One pass for them all: their rectangles do not overlap, so
                // one cleared depth serves each.
                let pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("dash dolls over their pages"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: target,
                        depth_slice: None,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Load,
                            store: wgpu::StoreOp::Store,
                        },
                    })],
                    depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                        view: depth,
                        depth_ops: Some(wgpu::Operations {
                            load: wgpu::LoadOp::Clear(1.0),
                            store: wgpu::StoreOp::Discard,
                        }),
                        stencil_ops: None,
                    }),
                    timestamp_writes: None,
                    occlusion_query_set: None,
                });
                let mut pass = crate::hardware::pass_census::Pass::new(pass, "doll encode pass");
                pass.set_pipeline(&self.pipeline);
                for (k, d) in dolls.iter().enumerate().filter(|(_, d)| d.over) {
                    let Some((faces, corners)) = self.models.get(&d.key) else {
                        continue;
                    };
                    let top = top_of(d);
                    if top >= d.height {
                        continue;
                    }
                    pass.set_viewport(
                        d.x as f32,
                        d.y as f32,
                        d.width as f32,
                        d.height as f32,
                        0.0,
                        1.0,
                    );
                    pass.set_scissor_rect(d.x, d.y + top, d.width, d.height - top);
                    pass.set_bind_group(0, &self.group, &[k as u32 * DOLL_SLOT as u32]);
                    pass.set_vertex_buffer(0, faces.slice(..));
                    pass.draw(0..*corners, 0..1);
                }
            }
        }
        if !dolls.iter().any(|d| !d.over) {
            return dolls.len();
        }
        let largest = dolls
            .iter()
            .filter(|d| !d.over)
            .fold((1, 1), |(w, h), d| (w.max(d.width), h.max(d.height)));
        self.grow(gpu, largest);
        let Some((texture, colour, depth, _)) = &self.target else {
            return 0;
        };
        for (k, d) in dolls.iter().enumerate() {
            if d.over {
                continue;
            }
            let Some((faces, corners)) = self.models.get(&d.key) else {
                continue;
            };
            let top = top_of(d);
            if top >= d.height {
                continue;
            }
            {
                let pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("dash doll"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: colour,
                        depth_slice: None,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                            store: wgpu::StoreOp::Store,
                        },
                    })],
                    depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                        view: depth,
                        depth_ops: Some(wgpu::Operations {
                            load: wgpu::LoadOp::Clear(1.0),
                            store: wgpu::StoreOp::Discard,
                        }),
                        stencil_ops: None,
                    }),
                    timestamp_writes: None,
                    occlusion_query_set: None,
                });
                let mut pass = crate::hardware::pass_census::Pass::new(pass, "doll encode pass");
                pass.set_viewport(0.0, 0.0, d.width as f32, d.height as f32, 0.0, 1.0);
                pass.set_scissor_rect(0, 0, d.width, d.height);
                pass.set_pipeline(&self.pipeline);
                pass.set_bind_group(0, &self.group, &[k as u32 * DOLL_SLOT as u32]);
                pass.set_vertex_buffer(0, faces.slice(..));
                pass.draw(0..*corners, 0..1);
            }
            encoder.copy_texture_to_texture(
                wgpu::TexelCopyTextureInfo {
                    texture,
                    mip_level: 0,
                    origin: wgpu::Origin3d { x: 0, y: top, z: 0 },
                    aspect: wgpu::TextureAspect::All,
                },
                wgpu::TexelCopyTextureInfo {
                    texture: atlas,
                    mip_level: 0,
                    origin: wgpu::Origin3d {
                        x: d.x,
                        y: d.y + top,
                        z: 0,
                    },
                    aspect: wgpu::TextureAspect::All,
                },
                wgpu::Extent3d {
                    width: d.width,
                    height: d.height - top,
                    depth_or_array_layers: 1,
                },
            );
        }
        dolls.len()
    }
}
