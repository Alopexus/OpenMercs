//! Scene HDR, low-resolution bloom and an offline Blender display-transform LUT.
use super::super::Hardware;
use crate::hardware::pipeline_cache::CachedPipelines as _;
use wgpu::util::DeviceExt;

pub struct Post {
    pub hdr: wgpu::TextureView,
    small: [wgpu::TextureView; 3],
    layout: wgpu::BindGroupLayout,
    pipes: [wgpu::RenderPipeline; 4],
    sampler: wgpu::Sampler,
    lut: wgpu::TextureView,
    uniform: wgpu::Buffer,
    pub effects: [f32; 4],
    lut_info: [f32; 4],
    size: (u32, u32),
    /// **FSR to the frame** ([`fsr_wanted`]): its one pass, and the room's
    /// display drawn at the room's size for it to scale; `None` where the
    /// lever is off or the form is not one pass (the bilinear read).
    fsr: Option<super::super::scene_scale::FsrPasses>,
    display: Option<wgpu::TextureView>,
}

/// `MERCS_SHELL_FSR=on|off` (the android lane, the owner's proposal of
/// 2026-11-29): the room, rendered smaller than the frame
/// (`MERCS_SHELL_RENDER_SCALE`), brought to the frame by FSR's one pass
/// (`scene_scale`'s, the flight's) in place of the display pass's bilinear
/// read. **On by default on Android**, off elsewhere (as before).
pub const FSR_LEVER: &str = "MERCS_SHELL_FSR";

/// Whether [`FSR_LEVER`] asks for FSR: `on` or `off`, else the default.
fn fsr_wanted() -> bool {
    fsr_wanted_of(std::env::var(FSR_LEVER).ok().as_deref())
}

fn fsr_wanted_of(lever: Option<&str>) -> bool {
    match lever.map(|v| v.trim().to_ascii_lowercase()).as_deref() {
        Some("on" | "1") => true,
        Some("off" | "0") => false,
        _ => cfg!(target_os = "android"),
    }
}

impl Post {
    /// The room's display at its own size, for FSR to scale to the frame.
    fn display_target(h: &Hardware, size: (u32, u32)) -> wgpu::TextureView {
        h.gpu
            .device
            .create_texture(&wgpu::TextureDescriptor {
                label: Some("shell display for FSR"),
                size: wgpu::Extent3d {
                    width: size.0.max(1),
                    height: size.1.max(1),
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: super::super::FRAME_FORMAT,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                    | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            })
            .create_view(&Default::default())
    }
    fn targets(h: &Hardware, size: (u32, u32)) -> (wgpu::TextureView, [wgpu::TextureView; 3]) {
        let make = |w, hh| {
            h.gpu
                .device
                .create_texture(&wgpu::TextureDescriptor {
                    label: Some("shell HDR"),
                    size: wgpu::Extent3d {
                        width: w,
                        height: hh,
                        depth_or_array_layers: 1,
                    },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format: wgpu::TextureFormat::Rgba16Float,
                    usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                        | wgpu::TextureUsages::TEXTURE_BINDING,
                    view_formats: &[],
                })
                .create_view(&Default::default())
        };
        (
            make(size.0, size.1),
            std::array::from_fn(|_| make((size.0 / 4).max(1), (size.1 / 4).max(1))),
        )
    }
    /// `size` is the world's render size, which the display pass scales to
    /// the frame: see [`super::render_size`].
    pub fn new(h: &Hardware, size: (u32, u32)) -> Self {
        let d = &h.gpu.device;
        let texture = |binding, dimension| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                view_dimension: dimension,
                multisampled: false,
            },
            count: None,
        };
        let layout = d.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("shell post"),
            entries: &[
                texture(0, wgpu::TextureViewDimension::D2),
                texture(1, wgpu::TextureViewDimension::D2),
                texture(2, wgpu::TextureViewDimension::D3),
                wgpu::BindGroupLayoutEntry {
                    binding: 3,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 4,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
            ],
        });
        let pl = d.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("shell post"),
            bind_group_layouts: &[&layout],
            push_constant_ranges: &[],
        });
        let shader = d.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("shell post"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shell_post.wgsl").into()),
        });
        let pipes = std::array::from_fn(|i| {
            d.render_pipeline_cached(&wgpu::RenderPipelineDescriptor {
                label: Some("shell post"),
                layout: Some(&pl),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some("fullscreen"),
                    compilation_options: Default::default(),
                    buffers: &[],
                },
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some(["extract", "horizontal", "vertical", "display"][i]),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: if i == 3 {
                            super::super::FRAME_FORMAT
                        } else {
                            wgpu::TextureFormat::Rgba16Float
                        },
                        blend: None,
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                primitive: Default::default(),
                depth_stencil: None,
                multisample: Default::default(),
                multiview: None,
                cache: None,
            })
        });
        let sampler = d.create_sampler(&wgpu::SamplerDescriptor {
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let lut = d
            .create_texture_with_data(
                &h.gpu.queue,
                &wgpu::TextureDescriptor {
                    label: Some("empty display LUT"),
                    size: wgpu::Extent3d {
                        width: 1,
                        height: 1,
                        depth_or_array_layers: 1,
                    },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D3,
                    format: wgpu::TextureFormat::Rgba8Unorm,
                    usage: wgpu::TextureUsages::TEXTURE_BINDING,
                    view_formats: &[],
                },
                wgpu::util::TextureDataOrder::LayerMajor,
                &[0, 0, 0, 255],
            )
            .create_view(&Default::default());
        let uniform = d.create_buffer(&wgpu::BufferDescriptor {
            label: Some("shell post settings"),
            size: 32,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let (hdr, small) = Self::targets(h, size);
        let fsr = fsr_wanted()
            .then(|| super::super::scene_scale::FsrPasses::new(d))
            .filter(super::super::scene_scale::FsrPasses::is_one);
        if fsr_wanted() {
            println!(
                "shell: the room brought to the frame by {} ({FSR_LEVER})",
                if fsr.is_some() {
                    "FSR's one pass where it renders smaller"
                } else {
                    "the bilinear read: FSR's form here is not one pass"
                }
            );
        }
        let display = fsr.as_ref().map(|_| Self::display_target(h, size));
        Self {
            hdr,
            small,
            layout,
            pipes,
            sampler,
            lut,
            uniform,
            effects: [0., 0.9, 0.14, 0.],
            lut_info: [1., -12., 8., 0.],
            size,
            fsr,
            display,
        }
    }
    pub fn resize(&mut self, h: &Hardware, size: (u32, u32)) {
        if self.size != size {
            (self.hdr, self.small) = Self::targets(h, size);
            if self.display.is_some() {
                self.display = Some(Self::display_target(h, size));
            }
            self.size = size;
        }
    }
    pub fn set_lut(&mut self, h: &Hardware, image: &image::RgbaImage) -> Result<(), String> {
        if image.dimensions() != (512, 512) {
            return Err("Expected flattened 64-cubed display LUT".into());
        }
        let mut bytes = Vec::with_capacity(64 * 64 * 64 * 4);
        for row in (0..512).rev() {
            bytes.extend_from_slice(&image.as_raw()[row * 512 * 4..(row + 1) * 512 * 4]);
        }
        self.lut = h
            .gpu
            .device
            .create_texture_with_data(
                &h.gpu.queue,
                &wgpu::TextureDescriptor {
                    label: Some("Blender display LUT"),
                    size: wgpu::Extent3d {
                        width: 64,
                        height: 64,
                        depth_or_array_layers: 64,
                    },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D3,
                    format: wgpu::TextureFormat::Rgba8Unorm,
                    usage: wgpu::TextureUsages::TEXTURE_BINDING,
                    view_formats: &[],
                },
                wgpu::util::TextureDataOrder::LayerMajor,
                &bytes,
            )
            .create_view(&Default::default());
        self.lut_info = [64., -12., 8., 1.];
        Ok(())
    }
    pub fn encode(&self, h: &Hardware, encoder: &mut wgpu::CommandEncoder) {
        let values = self
            .effects
            .into_iter()
            .chain(self.lut_info)
            .flat_map(f32::to_le_bytes)
            .collect::<Vec<_>>();
        h.gpu.queue.write_buffer(&self.uniform, 0, &values);
        // FSR where the room renders smaller than the frame: the display at
        // the room's size, then the one pass into the frame.
        let frame = (h.width, h.height);
        let scaled = self
            .fsr
            .as_ref()
            .zip(self.display.as_ref())
            .filter(|_| self.size != frame);
        for i in 0..4 {
            let source = if i == 0 || i == 3 {
                &self.hdr
            } else {
                &self.small[i - 1]
            };
            let destination = if i == 3 {
                scaled.map_or(&h.frames.views[h.frames.current], |(_, display)| display)
            } else {
                &self.small[i]
            };
            // Bloom binding is unused outside display; avoid a read/write alias.
            let bloom = if i == 3 { &self.small[2] } else { &self.hdr };
            let binding = h.gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("shell post source"),
                layout: &self.layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::TextureView(source),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::TextureView(bloom),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: wgpu::BindingResource::TextureView(&self.lut),
                    },
                    wgpu::BindGroupEntry {
                        binding: 3,
                        resource: wgpu::BindingResource::Sampler(&self.sampler),
                    },
                    wgpu::BindGroupEntry {
                        binding: 4,
                        resource: self.uniform.as_entire_binding(),
                    },
                ],
            });
            let pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("shell post"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: destination,
                    resolve_target: None,
                    depth_slice: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
            });
            let mut pass = crate::hardware::pass_census::Pass::new(pass, "shell_post encode pass");
            pass.set_pipeline(&self.pipes[i]);
            pass.set_bind_group(0, &binding, &[]);
            pass.draw(0..3, 0..1);
        }
        if let Some((fsr, display)) = scaled {
            fsr.encode_one(
                &h.gpu,
                encoder,
                display,
                self.size,
                &h.frames.views[h.frames.current],
                &h.depth,
                frame,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::fsr_wanted_of;

    /// On and off as said; unset or unread, on Android alone.
    #[test]
    fn the_shell_fsr_lever_reads_on_and_off() {
        assert!(fsr_wanted_of(Some("on")));
        assert!(fsr_wanted_of(Some(" ON ")));
        assert!(!fsr_wanted_of(Some("off")));
        assert!(!fsr_wanted_of(Some("0")));
        assert_eq!(fsr_wanted_of(None), cfg!(target_os = "android"));
        assert_eq!(fsr_wanted_of(Some("maybe")), cfg!(target_os = "android"));
    }
}
