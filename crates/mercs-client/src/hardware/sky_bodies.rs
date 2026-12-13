//! **The space missions' remade planets, nebulae and sun on the device**
//! (wave 5, S11; `sky_bodies.wgsl`; `crate::sky_remade::celestial` builds
//! them): one triangle over the viewport at its far depth, blended over what
//! the frame left clear by the bodies' cover (premultiplied), writing no
//! depth. One draw a view; the images in one array with their reduced
//! levels, taken up when [`SkyAssets::revision`] differs from the one held.
//!
//! **Enhanced only.** Asked after Classic's look and the nearest fetch
//! ([`Hardware::record_sky`]): under either the device declines and the
//! caller draws the original's dome faces, so Classic keeps the archive's.
use super::super::{DEPTH_FORMAT, FRAME_FORMAT, Hardware, block_on};
use crate::hardware::pipeline_cache::CachedPipelines as _;
use mercs_render::device::{SkyAssets, SkyFrame, SpaceBodies};
use std::num::NonZeroU64;

/// The shader.
pub const SHADER: &str = include_str!("sky_bodies.wgsl");
/// The bodies the shader reads at most.
pub const BODIES: usize = 8;
/// The shader's `Bodies`: one matrix, one vec4, and the bodies' three each.
const BLOCK_SIZE: u64 = 64 + 16 + BODIES as u64 * 3 * 16;
const BLOCK_SLOT: u64 = BLOCK_SIZE.div_ceil(256) * 256;

/// What the device holds for the bodies.
pub(in crate::hardware) struct Bodies {
    pipeline: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    group: wgpu::BindGroup,
    blocks: wgpu::Buffer,
    clamped: wgpu::Sampler,
    view: wgpu::TextureView,
    /// The images' revision taken up, `None` before any.
    held: Option<u64>,
}

/// Made on the first draw; whether the device refused it.
#[derive(Default)]
pub(in crate::hardware) struct Held {
    store: Option<Bodies>,
    refused: bool,
}

/// **One draw's block**, as the shader's `Bodies` reads it, for a viewport
/// whose depths run over `depth_range`.
#[must_use]
pub fn block(frame: &SkyFrame<'_>, bodies: &SpaceBodies, depth_range: (f32, f32)) -> Vec<f32> {
    let mut floats = Vec::with_capacity((BLOCK_SIZE / 4) as usize);
    let inverse = super::inverse(frame.view_projection).unwrap_or([
        1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0,
    ]);
    for column in 0..4 {
        for row in 0..4 {
            floats.push(inverse[row * 4 + column] as f32);
        }
    }
    let count = if frame.assets.panels.is_empty() {
        0
    } else {
        frame.panels.len().min(BODIES)
    };
    floats.extend([count as f32, bodies.light.max(0.0), 0.0, depth_range.1]);
    for panel in frame.panels.iter().take(BODIES) {
        let [c0, c1, _, c3] = panel.corners;
        let e1 = c1.minus(c0);
        let e3 = c3.minus(c0);
        floats.extend([c0.x, c0.y, c0.z, panel.image as f32]);
        floats.extend([e1.x, e1.y, e1.z, panel.gain]);
        floats.extend([e3.x, e3.y, e3.z, panel.core]);
    }
    floats.resize((BLOCK_SIZE / 4) as usize, 0.0);
    floats
}

/// The images as one array with their reduced levels (alpha-weighted, as
/// the world's keyed images are reduced); one clear texel where there are
/// none. Every layer is the first's size; another size is left out.
fn view(device: &wgpu::Device, queue: &wgpu::Queue, assets: &SkyAssets) -> wgpu::TextureView {
    let size = assets
        .panels
        .first()
        .filter(|p| p.width > 0 && p.height > 0)
        .map_or((1, 1), |p| (p.width, p.height));
    let chains: Vec<(u32, Vec<u8>)> = assets
        .panels
        .iter()
        .filter(|p| {
            (p.width, p.height) == size && p.rgba.len() == (p.width * p.height * 4) as usize
        })
        .map(|p| super::super::image_look::mip_chain(p.width, p.height, &p.rgba, true, true))
        .collect();
    let (levels, layers): (u32, Vec<&[u8]>) = if chains.is_empty() {
        (1, vec![&[0u8, 0, 0, 0][..]])
    } else {
        (
            chains[0].0,
            chains.iter().map(|(_, bytes)| bytes.as_slice()).collect(),
        )
    };
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("space bodies"),
        size: wgpu::Extent3d {
            width: size.0,
            height: size.1,
            depth_or_array_layers: layers.len() as u32,
        },
        mip_level_count: levels,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8UnormSrgb,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    for (layer, bytes) in layers.iter().enumerate() {
        let (mut w, mut h, mut at) = (size.0, size.1, 0usize);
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
    texture.create_view(&wgpu::TextureViewDescriptor {
        dimension: Some(wgpu::TextureViewDimension::D2Array),
        ..wgpu::TextureViewDescriptor::default()
    })
}

fn make_group(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    blocks: &wgpu::Buffer,
    view: &wgpu::TextureView,
    clamped: &wgpu::Sampler,
) -> wgpu::BindGroup {
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("space bodies"),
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
                resource: wgpu::BindingResource::TextureView(view),
            },
            wgpu::BindGroupEntry {
                binding: 2,
                resource: wgpu::BindingResource::Sampler(clamped),
            },
        ],
    })
}

impl Bodies {
    fn new(device: &wgpu::Device, queue: &wgpu::Queue) -> Self {
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("space bodies"),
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
                        view_dimension: wgpu::TextureViewDimension::D2Array,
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
            ],
        });
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("sky_bodies.wgsl"),
            source: wgpu::ShaderSource::Wgsl(SHADER.into()),
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("space bodies"),
            bind_group_layouts: &[&layout],
            push_constant_ranges: &[],
        });
        let pipeline = device.render_pipeline_cached(&wgpu::RenderPipelineDescriptor {
            label: Some("space bodies"),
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
                entry_point: Some("fs_main"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: FRAME_FORMAT,
                    // Over what the frame holds by the bodies' cover; the
                    // frame's alpha kept.
                    blend: Some(wgpu::BlendState {
                        color: wgpu::BlendComponent {
                            src_factor: wgpu::BlendFactor::One,
                            dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
                            operation: wgpu::BlendOperation::Add,
                        },
                        alpha: wgpu::BlendComponent {
                            src_factor: wgpu::BlendFactor::Zero,
                            dst_factor: wgpu::BlendFactor::One,
                            operation: wgpu::BlendOperation::Add,
                        },
                    }),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview: None,
            cache: None,
        });
        let clamped = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("space bodies"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::FilterMode::Linear,
            anisotropy_clamp: 16,
            ..wgpu::SamplerDescriptor::default()
        });
        let blocks = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("space bodies blocks"),
            size: 4 * BLOCK_SLOT,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let view = view(device, queue, &SkyAssets::default());
        let group = make_group(device, &layout, &blocks, &view, &clamped);
        Self {
            pipeline,
            layout,
            group,
            blocks,
            clamped,
            view,
            held: None,
        }
    }
}

impl Hardware {
    /// **Record one view's bodies**: the pipeline made on the first, the
    /// images taken up when their revision is new, the view's block and one
    /// command; `false` when the device could not make the pipeline, which
    /// it then does not try again.
    pub(super) fn record_bodies(&mut self, frame: &SkyFrame<'_>, bodies: &SpaceBodies) -> bool {
        if self.sky.bodies.refused {
            return false;
        }
        if self.sky.bodies.store.is_none() {
            let device = &self.gpu.device;
            device.push_error_scope(wgpu::ErrorFilter::Validation);
            let made = Bodies::new(device, &self.gpu.queue);
            if let Some(error) = block_on(device.pop_error_scope()) {
                eprintln!("sky: the device will not draw the space bodies ({error})");
                self.sky.bodies.refused = true;
                return false;
            }
            self.sky.bodies.store = Some(made);
        }
        let Some(store) = self.sky.bodies.store.as_mut() else {
            return false;
        };
        if store.held != Some(frame.assets.revision) {
            store.view = view(&self.gpu.device, &self.gpu.queue, frame.assets);
            store.group = make_group(
                &self.gpu.device,
                &store.layout,
                &store.blocks,
                &store.view,
                &store.clamped,
            );
            store.held = Some(frame.assets.revision);
        }
        let floats = block(frame, bodies, self.viewport.depth_range);
        let pending = &mut self.pass.sky.bodies;
        let at = pending.len().div_ceil(256) * 256;
        pending.resize(at, 0);
        for f in &floats {
            pending.extend_from_slice(&f.to_le_bytes());
        }
        pending.resize(at + BLOCK_SLOT as usize, 0);
        self.pass
            .commands
            .push(super::super::Command::Sky(super::Recorded {
                block: at as u32,
                kind: super::Kind::Bodies,
            }));
        true
    }

    /// Put the pass's body blocks in their buffer, growing it when the pass
    /// outgrew it.
    pub(super) fn upload_bodies_pass(&mut self) {
        let Some(store) = &mut self.sky.bodies.store else {
            return;
        };
        let pending = &self.pass.sky.bodies;
        if pending.is_empty() {
            return;
        }
        let wanted = pending.len() as u64;
        if wanted > store.blocks.size() {
            store.blocks = self.gpu.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("space bodies blocks"),
                size: wanted.next_power_of_two(),
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            store.group = make_group(
                &self.gpu.device,
                &store.layout,
                &store.blocks,
                &store.view,
                &store.clamped,
            );
        }
        self.gpu.queue.write_buffer(&store.blocks, 0, pending);
    }

    /// Replay one recorded draw of bodies in the world's render pass.
    pub(super) fn encode_bodies(&self, pass: &mut wgpu::RenderPass<'_>, block: u32) {
        let pass = &mut crate::hardware::pass_census::In::new(pass, "sky_bodies encode_bodies");
        let Some(store) = &self.sky.bodies.store else {
            return;
        };
        pass.set_bind_group(0, &store.group, &[block]);
        pass.set_pipeline(&store.pipeline);
        pass.draw(0..3, 0..1);
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use mercs_render::device::{SkyImage, SkyPanel};
    use mercs_render::math::{Mat4, Vec3};

    /// **The block is the shader's**: its size, and the struct's fields in
    /// the order `sky_bodies.wgsl` declares them.
    pub(crate) fn the_block_is_the_shaders() {
        assert_eq!(BLOCK_SIZE, 64 + 16 + 8 * 48);
        assert!(SHADER.contains("const BODIES: u32 = 8u;"));
        let start = SHADER.find("struct Bodies {").unwrap();
        let body = &SHADER[start..start + SHADER[start..].find('}').unwrap()];
        let mut at = 0;
        for field in ["inverse:", "terms:", "bodies:"] {
            let found = body[at..].find(field).unwrap_or_else(|| panic!("{field}"));
            at += found + field.len();
        }
        let assets = SkyAssets {
            panels: vec![SkyImage {
                width: 1,
                height: 1,
                rgba: vec![255; 4],
            }],
            ..SkyAssets::default()
        };
        let panels = [panel(Vec3::new(0.0, 0.0, -10.0), 4.0)];
        let frame = frame(&assets, Mat4::IDENTITY, &panels);
        let floats = block(&frame, &LIGHT, (0.25, 0.75));
        assert_eq!(floats.len() * 4, BLOCK_SIZE as usize);
        assert_eq!(floats[16..20], [1.0, 1.0, 0.0, 0.75]);
        assert_eq!(floats[20..24], [-2.0, -2.0, -10.0, 0.0]);
        assert_eq!(floats[24..28], [4.0, 0.0, 0.0, 1.0]);
        assert_eq!(floats[28..32], [0.0, 4.0, 0.0, 0.0]);
    }

    const LIGHT: SpaceBodies = SpaceBodies { light: 1.0 };

    /// A square panel `side` across centred on `centre`, facing the eye
    /// along -z: its first edge along +x, its last along +y.
    fn panel(centre: Vec3, side: f32) -> SkyPanel {
        let h = side / 2.0;
        SkyPanel {
            corners: [
                Vec3::new(centre.x - h, centre.y - h, centre.z),
                Vec3::new(centre.x + h, centre.y - h, centre.z),
                Vec3::new(centre.x + h, centre.y + h, centre.z),
                Vec3::new(centre.x - h, centre.y + h, centre.z),
            ],
            texels: [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]],
            image: 0,
            gain: 1.0,
            core: 0.0,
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
            fill: [0.0; 3],
            zenith: 1.0,
            ring: None,
            clouds: None,
            panels,
            sun: None,
            fog: None,
            stars: 0.0,
            modern: None,
            band: None,
            space: None,
            bodies: Some(LIGHT),
        }
    }

    /// A GPU test that outlives two minutes ends the process, releasing the
    /// GPU for every other process on the machine (as `sky.rs`'s tests).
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

    /// **A body is laid over the clear sky by its alpha, leaves the world,
    /// stands where its face does, and is declined under the nearest fetch
    /// (Classic's control).** A 64-texel image, red on its left half and
    /// clear on its right, on a panel straight ahead over a grey fill with
    /// a wall across the left third: no wall pixel changes; the panel's left
    /// half (clear of the wall) turns red, its right half keeps the fill;
    /// the same view drawn twice is the same to the byte; and the nearest
    /// fetch draws nothing.
    #[test]
    #[ignore = "needs a GPU or a fallback adapter"]
    fn a_body_lies_over_the_clear_sky_by_its_alpha() {
        use super::super::super::TextureFilter;
        use mercs_render::device::{Device, Viewport};
        let _watchdog = watchdog("a_body_lies_over_the_clear_sky_by_its_alpha");
        let (w, h) = (128u32, 128u32);
        let lens = Mat4::perspective(1.2, 1.0, 100.0, 4_000_000.0);
        let view = lens.multiply(Mat4::look_along(
            Vec3::new(0.0, 0.0, 0.0),
            Vec3::new(0.0, 0.0, -1.0),
            Vec3::new(0.0, 1.0, 0.0),
        ));
        let size = 64u32;
        let mut rgba = Vec::with_capacity((size * size * 4) as usize);
        for _y in 0..size {
            for x in 0..size {
                if x < size / 2 {
                    rgba.extend([255, 0, 0, 255]);
                } else {
                    rgba.extend([0, 0, 255, 0]);
                }
            }
        }
        let assets = SkyAssets {
            revision: 7,
            panels: vec![SkyImage {
                width: size,
                height: size,
                rgba,
            }],
            ..SkyAssets::default()
        };
        // A panel 2,000,000 out, about 0.9 rad across: most of the view.
        let panels = [panel(Vec3::new(0.0, 0.0, -2_000_000.0), 2_000_000.0)];
        // A wall 30,000 out over the left third.
        let mut wall = mercs_render::raster::Face::triangle(
            [
                Vec3::new(-900_000.0, -900_000.0, -30_000.0),
                Vec3::new(-6_000.0, -900_000.0, -30_000.0),
                Vec3::new(-6_000.0, 900_000.0, -30_000.0),
            ],
            [60, 60, 60],
        );
        wall.positions[3] = Vec3::new(-900_000.0, 900_000.0, -30_000.0);
        wall.corners = 4;
        if wall
            .normal()
            .expect("a face")
            .dot(wall.positions[0])
            .is_sign_positive()
        {
            wall.positions[..4].reverse();
        }
        let draw = |filter: TextureFilter| {
            let mut device = Hardware::headless_filtered(w, h, filter).expect("an adapter");
            assert_eq!(device.begin_frame([128, 128, 128, 255]), Ok(true));
            device.begin_viewport(Viewport::frame(w, h));
            mercs_render::submit::Stage::new(&mut device, (w, h)).faces(
                &mut mercs_render::raster::DrawStats::default(),
                view,
                &[wall],
                mercs_render::raster::Lighting {
                    ambient: 1.0,
                    ..mercs_render::raster::Lighting::default()
                },
                &[],
                mercs_render::texture::SkyAnimation::STILL,
                mercs_render::raster::Reach::UNBOUNDED,
            );
            let drawn = device.draw_sky(&frame(&assets, view, &panels));
            device.frame_boundary();
            (drawn, device.read_back().expect("a read-back").colour)
        };
        let (drawn, image) = draw(TextureFilter::Linear);
        assert!(drawn, "the device draws the bodies");
        let at = |x: u32, y: u32| image[(y * w + x) as usize];
        // The wall's third, the panel's red half right of it, its clear half.
        let wall_px = (0..h)
            .flat_map(|y| (0..w / 3 - 4).map(move |x| (x, y)))
            .filter(|&(x, y)| at(x, y) != [60, 60, 60, 255])
            .count();
        println!(
            "bodies: wall changed {wall_px}; left of centre {:?}, right of centre {:?}",
            at(w / 2 - 10, h / 2),
            at(w / 2 + 10, h / 2)
        );
        assert_eq!(wall_px, 0, "the world is left to the pixel");
        let red = at(w / 2 - 10, h / 2);
        assert!(red[0] > 240 && red[1] < 10 && red[2] < 10, "{red:?}");
        assert_eq!(
            at(w / 2 + 10, h / 2),
            [128, 128, 128, 255],
            "clear keeps the fill"
        );
        let (_, again) = draw(TextureFilter::Linear);
        assert_eq!(image, again, "the same view draws the same");
        let (declined, nearest) = draw(TextureFilter::Nearest);
        assert!(!declined, "the nearest fetch declines the bodies");
        assert_eq!(
            nearest[(h / 2 * w + w / 2 - 10) as usize],
            [128, 128, 128, 255]
        );
    }
}
