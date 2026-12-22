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
    /// The same pass made ahead, for a room that may yet be drawn smaller
    /// ([`Post::ready_fsr`]): not in use until [`Post::resize`] takes it.
    fsr_ready: Option<super::super::scene_scale::FsrPasses>,
    display: Option<wgpu::TextureView>,
    /// **A preview studio's display** ([`Post::studio`]): its picture laid
    /// into the frame at a lane, over the interface's underlay. `None` in
    /// a room, whose display is the frame's whole.
    studio: Option<StudioDisplay>,
}

/// The studio's placing pass (`shell_studio.wgsl`): the underlay's
/// pipeline and the Mech's, both premultiplied over the frame; their
/// bindings' layout, their settings (the post's and the lane), and an
/// underlay of nothing for a lane that has none.
struct StudioDisplay {
    underlay: wgpu::RenderPipeline,
    mech: wgpu::RenderPipeline,
    /// The Mech from a picture smaller than the lane (`place_mech_scaled`:
    /// the studio at the rooms' render scale), read bilinearly to fill it.
    mech_scaled: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    uniform: wgpu::Buffer,
    blank: wgpu::TextureView,
}

/// `MERCS_SHELL_FSR=on|off` (the android lane, the owner's proposal of
/// 2026-11-29): the room, rendered smaller than the frame
/// (`MERCS_SHELL_RENDER_SCALE`), brought to the frame by FSR's one pass
/// (`scene_scale`'s, the flight's) in place of the display pass's bilinear
/// read. **On by default**, off on macOS; it runs only where the room renders
/// smaller than the frame: always on Android, and on Windows and Linux where
/// the card is slow ([`super::render_scale`]).
pub const FSR_LEVER: &str = "MERCS_SHELL_FSR";

/// `MERCS_SHELL_GLOW=frame|room`: what the rooms' bloom is sized by
/// ([`Post::glow_size`]).
pub const GLOW_LEVER: &str = "MERCS_SHELL_GLOW";

/// Whether [`FSR_LEVER`] asks for FSR: `on` or `off`, else the default.
fn fsr_wanted() -> bool {
    fsr_wanted_of(std::env::var(FSR_LEVER).ok().as_deref())
}

fn fsr_wanted_of(lever: Option<&str>) -> bool {
    match lever.map(|v| v.trim().to_ascii_lowercase()).as_deref() {
        Some("on" | "1") => true,
        Some("off" | "0") => false,
        _ => !cfg!(target_os = "macos"),
    }
}

impl Post {
    /// FSR's one pass where a room of `size` is to be brought to a larger
    /// frame by it.
    fn fsr_for(
        h: &Hardware,
        size: (u32, u32),
        ready: Option<super::super::scene_scale::FsrPasses>,
    ) -> Option<super::super::scene_scale::FsrPasses> {
        let wanted = fsr_wanted() && size.0 < h.size().0;
        wanted.then(|| {
            println!("shell: the room brought to the frame by FSR's one pass ({FSR_LEVER})");
            ready.unwrap_or_else(|| super::super::scene_scale::FsrPasses::one(&h.gpu.device))
        })
    }
    /// **FSR's one pass made with the room**, for a room at the frame's size
    /// that a slow card may bring down later: its shader is then built behind
    /// the room's loading and not in the frame that changes size.
    pub fn ready_fsr(&mut self, h: &Hardware) {
        if fsr_wanted() && self.fsr.is_none() && self.fsr_ready.is_none() && self.studio.is_none() {
            self.fsr_ready = Some(super::super::scene_scale::FsrPasses::one(&h.gpu.device));
        }
    }
    /// Whether the pass is made and waiting ([`Post::ready_fsr`]).
    #[cfg(test)]
    pub fn fsr_is_ready(&self) -> bool {
        self.fsr_ready.is_some()
    }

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
    /// The room's own surfaces at `size`, and the bloom's three at a quarter of
    /// `glow` ([`Self::glow_size`]).
    fn targets(
        h: &Hardware,
        size: (u32, u32),
        glow: (u32, u32),
    ) -> (wgpu::TextureView, [wgpu::TextureView; 3]) {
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
            std::array::from_fn(|_| make((glow.0 / 4).max(1), (glow.1 / 4).max(1))),
        )
    }
    /// **What the bloom's size goes by**: the frame where FSR brings a
    /// smaller room to it, else the room's own size. The blur is so many of
    /// its texels wide, so a lamp's glow made from a smaller room spread
    /// wider over the frame and showed the blur's stripes. On every platform
    /// (Android's by the owner's word, 2026-12-23); [`GLOW_LEVER`] over it.
    fn glow_size(h: &Hardware, size: (u32, u32), fsr: bool) -> (u32, u32) {
        let by_frame = std::env::var(GLOW_LEVER).map_or(true, |v| v.trim() != "room");
        let frame = h.size();
        if fsr && by_frame && size.0 < frame.0 {
            frame
        } else {
            size
        }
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
        let fsr = Self::fsr_for(h, size, None);
        let (hdr, small) = Self::targets(h, size, Self::glow_size(h, size, fsr.is_some()));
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
            fsr_ready: None,
            display,
            studio: None,
        }
    }
    /// **A preview studio's post chain**: a room's, with its display laid
    /// into a lane of the frame by [`Self::encode_studio`] rather than over
    /// the whole frame. Never FSR: the lane is drawn at its own pixels.
    pub fn studio(h: &Hardware, size: (u32, u32)) -> Self {
        let mut post = Self::new(h, size);
        post.fsr = None;
        post.display = None;
        (post.hdr, post.small) = Self::targets(h, size, size);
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
            label: Some("studio place"),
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
                texture(5, wgpu::TextureViewDimension::D2),
            ],
        });
        let pl = d.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("studio place"),
            bind_group_layouts: &[&layout],
            push_constant_ranges: &[],
        });
        let shader = d.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("studio place"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shell_studio.wgsl").into()),
        });
        let pipe = |entry| {
            d.render_pipeline_cached(&wgpu::RenderPipelineDescriptor {
                label: Some("studio place"),
                layout: Some(&pl),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some("fullscreen"),
                    compilation_options: Default::default(),
                    buffers: &[],
                },
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some(entry),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: super::super::FRAME_FORMAT,
                        blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                primitive: Default::default(),
                depth_stencil: None,
                multisample: Default::default(),
                multiview: None,
                cache: None,
            })
        };
        let blank = d
            .create_texture_with_data(
                &h.gpu.queue,
                &wgpu::TextureDescriptor {
                    label: Some("studio no underlay"),
                    size: wgpu::Extent3d {
                        width: 1,
                        height: 1,
                        depth_or_array_layers: 1,
                    },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format: super::super::FRAME_FORMAT,
                    usage: wgpu::TextureUsages::TEXTURE_BINDING,
                    view_formats: &[],
                },
                wgpu::util::TextureDataOrder::LayerMajor,
                &[0, 0, 0, 0],
            )
            .create_view(&Default::default());
        post.studio = Some(StudioDisplay {
            underlay: pipe("place_underlay"),
            mech: pipe("place_mech"),
            mech_scaled: pipe("place_mech_scaled"),
            layout,
            uniform: d.create_buffer(&wgpu::BufferDescriptor {
                label: Some("studio place settings"),
                size: 48,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
            blank,
        });
        post
    }
    pub fn resize(&mut self, h: &Hardware, size: (u32, u32)) {
        if self.size != size {
            if self.fsr.is_none() && self.studio.is_none() {
                let ready = self.fsr_ready.take();
                self.fsr = Self::fsr_for(h, size, ready);
            }
            let glow = Self::glow_size(h, size, self.fsr.is_some());
            (self.hdr, self.small) = Self::targets(h, size, glow);
            if self.fsr.is_some() {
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
            let destination = if i == 3 {
                scaled.map_or(&h.frames.views[h.frames.current], |(_, display)| display)
            } else {
                &self.small[i]
            };
            self.pass(h, encoder, i, destination);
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
    /// **One pass of the chain**: `i` 0 the bright pass, 1 and 2 the blur's,
    /// 3 the display, into `destination`.
    fn pass(
        &self,
        h: &Hardware,
        encoder: &mut wgpu::CommandEncoder,
        i: usize,
        destination: &wgpu::TextureView,
    ) {
        {
            let source = if i == 0 || i == 3 {
                &self.hdr
            } else {
                &self.small[i - 1]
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
    }
    /// **A studio's chain**: the bloom's three passes as a room's, then one
    /// pass into the frame inside `lane` (`[x, y, width, height]`, frame
    /// pixels), loading what is there: `underlay` laid first where there is
    /// one, then the Mech by its coverage, both premultiplied.
    pub fn encode_studio(
        &self,
        h: &Hardware,
        encoder: &mut wgpu::CommandEncoder,
        lane: [u32; 4],
        underlay: Option<&wgpu::TextureView>,
        scaled: bool,
    ) {
        let Some(studio) = &self.studio else {
            return;
        };
        let values = self
            .effects
            .into_iter()
            .chain(self.lut_info)
            .flat_map(f32::to_le_bytes)
            .collect::<Vec<_>>();
        h.gpu.queue.write_buffer(&self.uniform, 0, &values);
        let place = self
            .effects
            .into_iter()
            .chain(self.lut_info)
            .chain(lane.map(|v| v as f32))
            .flat_map(f32::to_le_bytes)
            .collect::<Vec<_>>();
        h.gpu.queue.write_buffer(&studio.uniform, 0, &place);
        for i in 0..3 {
            self.pass(h, encoder, i, &self.small[i]);
        }
        let binding = h.gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("studio place"),
            layout: &studio.layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&self.hdr),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&self.small[2]),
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
                    resource: studio.uniform.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 5,
                    resource: wgpu::BindingResource::TextureView(underlay.unwrap_or(&studio.blank)),
                },
            ],
        });
        let pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("studio place"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &h.frames.views[h.frames.current],
                resolve_target: None,
                depth_slice: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Load,
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
        });
        let mut pass = crate::hardware::pass_census::Pass::new(pass, "shell_post studio pass");
        let [x, y, width, height] = lane;
        pass.set_viewport(x as f32, y as f32, width as f32, height as f32, 0., 1.);
        pass.set_scissor_rect(x, y, width, height);
        pass.set_bind_group(0, &binding, &[]);
        if underlay.is_some() {
            pass.set_pipeline(&studio.underlay);
            pass.draw(0..3, 0..1);
        }
        pass.set_pipeline(if scaled {
            &studio.mech_scaled
        } else {
            &studio.mech
        });
        pass.draw(0..3, 0..1);
    }
}

#[cfg(test)]
mod tests {
    use super::fsr_wanted_of;

    /// On and off as said; unset or unread, on but for macOS.
    #[test]
    fn the_shell_fsr_lever_reads_on_and_off() {
        assert!(fsr_wanted_of(Some("on")));
        assert!(fsr_wanted_of(Some(" ON ")));
        assert!(!fsr_wanted_of(Some("off")));
        assert!(!fsr_wanted_of(Some("0")));
        assert_eq!(fsr_wanted_of(None), !cfg!(target_os = "macos"));
        assert_eq!(fsr_wanted_of(Some("maybe")), !cfg!(target_os = "macos"));
    }
}
