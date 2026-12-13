use super::{DEPTH, Panel};
use mercs_xr::session::frame_loop::{EyeImages, EyeView, rotate};

pub struct Renderer {
    pipeline: wgpu::RenderPipeline,
    sampler: wgpu::Sampler,
    buffers: [wgpu::Buffer; 2],
}
impl Renderer {
    pub fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Self {
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("XR shell"),
            source: wgpu::ShaderSource::Wgsl(include_str!("panel.wgsl").into()),
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("XR shell"),
            layout: None,
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("vs"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("fs"),
                compilation_options: Default::default(),
                targets: &[Some(format.into())],
            }),
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            multiview: None,
            cache: None,
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let buffers = [0, 1].map(|_| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("XR panel eye"),
                size: 9 * 16,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        });
        Self {
            pipeline,
            sampler,
            buffers,
        }
    }

    pub fn draw(
        &self,
        (device, queue): (&wgpu::Device, &wgpu::Queue),
        encoder: &mut wgpu::CommandEncoder,
        images: &EyeImages<'_>,
        eyes: &[EyeView; 2],
        source: &wgpu::TextureView,
        panel: Panel,
    ) {
        for (i, eye) in eyes.iter().enumerate() {
            let [w, h] = panel.half;
            let f = eye.fov;
            let axis = |v| panel.direction(rotate(eye.orientation, v));
            let four = |[x, y, z]: [f32; 3], a: f32| [x, y, z, a];
            let mut rows = [
                four(panel.position(eye.position), DEPTH),
                four(axis([1., 0., 0.]), w),
                four(axis([0., 1., 0.]), h),
                four(
                    axis([0., 0., -1.]),
                    f32::from(images.texture.format().is_srgb()),
                ),
                [f.left.tan(), f.right.tan(), f.up.tan(), f.down.tan()],
                [0.; 4],
                [0.; 4],
                [0.; 4],
                [0.; 4],
            ];
            for (index, ray) in panel.rays.iter().enumerate() {
                if let Some(ray) = ray {
                    rows[5 + index * 2] = four(ray.origin, 1.);
                    rows[6 + index * 2] = four(ray.direction, 0.);
                }
            }
            let mut bytes = [0; 144];
            for (chunk, value) in bytes.chunks_exact_mut(4).zip(rows.into_iter().flatten()) {
                chunk.copy_from_slice(&value.to_le_bytes());
            }
            queue.write_buffer(&self.buffers[i], 0, &bytes);
            let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("XR panel"),
                layout: &self.pipeline.get_bind_group_layout(0),
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: self.buffers[i].as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::TextureView(source),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: wgpu::BindingResource::Sampler(&self.sampler),
                    },
                ],
            });
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("XR panel"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &images[i],
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, &group, &[]);
            pass.draw(0..3, 0..1);
        }
    }
}
