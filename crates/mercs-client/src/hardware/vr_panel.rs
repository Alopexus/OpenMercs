//! Cached floating menu surface. No GPU readbacks or waits.
#![allow(dead_code)] // hardware.rs is also included by standalone examples.
use super::{FRAME_FORMAT, Gpu, Hardware};
use crate::hardware::pipeline_cache::CachedPipelines as _;
use mercs_render::{overlay::Rect, raster::Framebuffer};
use wgpu::util::DeviceExt;

pub(super) struct Held {
    pipeline: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    image: Option<(wgpu::Texture, wgpu::TextureView, u32, u32, u64)>,
}
impl Held {
    fn new(device: &wgpu::Device) -> Result<Self, String> {
        device.push_error_scope(wgpu::ErrorFilter::Validation);
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("VR panel"),
            source: wgpu::ShaderSource::Wgsl(include_str!("vr_panel.wgsl").into()),
        });
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("VR panel"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: std::num::NonZeroU64::new(64),
                    },
                    count: None,
                },
            ],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("VR panel"),
            bind_group_layouts: &[&layout],
            push_constant_ranges: &[],
        });
        let pipeline = device.render_pipeline_cached(&wgpu::RenderPipelineDescriptor {
            label: Some("VR panel"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: FRAME_FORMAT,
                    blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            multiview: None,
            cache: None,
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("VR panel"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        if let Some(error) = super::block_on(device.pop_error_scope()) {
            return Err(format!("VR panel pipeline: {error}"));
        }
        Ok(Self {
            pipeline,
            layout,
            sampler,
            image: None,
        })
    }
}
impl Hardware {
    /// Compose a premultiplied UI plane into one eye. `inverse` maps frame
    /// pixels to logical pixels with homogeneous depth in world units.
    pub fn vr_panel(
        &mut self,
        layer: &Framebuffer,
        revision: u64,
        inverse: &[f32; 9],
        rect: Rect,
    ) -> Result<(), String> {
        self.vr_surface(Some((layer, revision)), inverse, rect)
    }

    /// Composite the GPU camera capture without a CPU readback.
    pub fn vr_camera_panel(&mut self, inverse: &[f32; 9], rect: Rect) -> Result<(), String> {
        self.vr_surface(None, inverse, rect)
    }

    fn vr_surface(
        &mut self,
        layer: Option<(&Framebuffer, u64)>,
        inverse: &[f32; 9],
        rect: Rect,
    ) -> Result<(), String> {
        if !self.begun {
            return Err("VR panel without frame".into());
        }
        let gpu = &self.gpu;
        if self.vr_panel.is_none() {
            self.vr_panel = Some(Held::new(&gpu.device)?);
        }
        let held = self.vr_panel.as_mut().unwrap();
        let (view, width, height) = if let Some((layer, revision)) = layer {
            if held
                .image
                .as_ref()
                .is_none_or(|i| i.2 != layer.width || i.3 != layer.height)
            {
                let texture = Gpu::create_image(
                    &gpu.device,
                    &gpu.queue,
                    FRAME_FORMAT,
                    layer.width,
                    layer.height,
                    layer.colour.as_flattened(),
                );
                let view = texture.create_view(&Default::default());
                held.image = Some((texture, view, layer.width, layer.height, revision));
            }
            let (texture, view, _, _, old) = held.image.as_mut().unwrap();
            if *old != revision {
                Gpu::write_image(
                    &gpu.queue,
                    texture,
                    layer.width,
                    layer.height,
                    layer.colour.as_flattened(),
                );
                *old = revision;
            }
            (view.clone(), layer.width, layer.height)
        } else {
            let feed = self.feed.as_ref().ok_or("VR camera panel without feed")?;
            (
                feed.create_view(&Default::default()),
                feed.width(),
                feed.height(),
            )
        };
        let mut bytes = Vec::with_capacity(64);
        for row in inverse.chunks_exact(3) {
            for f in row.iter().chain(&[0.0]) {
                bytes.extend_from_slice(&f.to_le_bytes());
            }
        }
        for f in [width as f32, height as f32, 0.0, 0.0] {
            bytes.extend_from_slice(&f.to_le_bytes());
        }
        let uniform = gpu
            .device
            .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("VR panel eye"),
                contents: &bytes,
                usage: wgpu::BufferUsages::UNIFORM,
            });
        let group = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("VR panel"),
            layout: &held.layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&held.sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: uniform.as_entire_binding(),
                },
            ],
        });
        let mut encoder = gpu
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("VR panel"),
            });
        gpu.timer.open(&mut encoder, super::gpu_timer::Part::Panel);
        {
            let pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("VR panel"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &self.frames.views[self.frames.current],
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Load,
                        store: wgpu::StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
            let mut pass =
                crate::hardware::pass_census::Pass::new(pass, "vr_panel vr_surface pass");
            pass.set_pipeline(&held.pipeline);
            pass.set_bind_group(0, &group, &[]);
            pass.set_scissor_rect(
                rect.x.max(0) as u32,
                rect.y.max(0) as u32,
                rect.width as u32,
                rect.height as u32,
            );
            pass.draw(0..3, 0..1);
        }
        gpu.timer.close(&mut encoder);
        gpu.queue.submit([encoder.finish()]);
        self.passes += 1;
        Ok(())
    }
}
