//! **The space missions' starfield on the device** (wave 5, S10;
//! `sky_stars.wgsl`; `crate::sky_space` chooses it): one triangle over the
//! viewport at its far depth, added to what the frame left clear, writing
//! no depth. One draw a view; no texture.
//!
//! **Under either preset.** The owner's "both. It's a bug in the original
//! so we'll fix it there too." So, unlike the remade and modern skies and
//! the horizon band, the stars are recorded before Classic's look or the
//! nearest fetch is asked about ([`Hardware::record_sky`]).
use super::super::{DEPTH_FORMAT, FRAME_FORMAT, Hardware, block_on};
use crate::hardware::pipeline_cache::CachedPipelines as _;
use mercs_render::device::{SkyFrame, SpaceStars};
use std::num::NonZeroU64;

/// The shader.
pub const SHADER: &str = include_str!("sky_stars.wgsl");
/// The shader's `Stars`: one matrix and one vec4.
const BLOCK_SIZE: u64 = 64 + 16;
const BLOCK_SLOT: u64 = BLOCK_SIZE.div_ceil(256) * 256;

/// What the device holds for the stars.
pub(in crate::hardware) struct Stars {
    pipeline: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    group: wgpu::BindGroup,
    blocks: wgpu::Buffer,
}

/// Made on the first draw; whether the device refused it.
#[derive(Default)]
pub(in crate::hardware) struct Held {
    store: Option<Stars>,
    refused: bool,
}

/// **One draw's block**, as the shader's `Stars` reads it, for a viewport
/// whose depths run over `depth_range`.
#[must_use]
pub fn block(frame: &SkyFrame<'_>, stars: &SpaceStars, depth_range: (f32, f32)) -> Vec<f32> {
    let mut floats = Vec::with_capacity((BLOCK_SIZE / 4) as usize);
    let inverse = super::inverse(frame.view_projection).unwrap_or([
        1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0,
    ]);
    for column in 0..4 {
        for row in 0..4 {
            floats.push(inverse[row * 4 + column] as f32);
        }
    }
    floats.extend([
        stars.density.max(0.0),
        stars.brightness.max(0.0),
        stars.colour.clamp(0.0, 1.0),
        depth_range.1,
    ]);
    floats.resize((BLOCK_SIZE / 4) as usize, 0.0);
    floats
}

fn make_group(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    blocks: &wgpu::Buffer,
) -> wgpu::BindGroup {
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("space stars"),
        layout,
        entries: &[wgpu::BindGroupEntry {
            binding: 0,
            resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                buffer: blocks,
                offset: 0,
                size: NonZeroU64::new(BLOCK_SIZE),
            }),
        }],
    })
}

impl Stars {
    fn new(device: &wgpu::Device) -> Self {
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("space stars"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: true,
                    min_binding_size: NonZeroU64::new(BLOCK_SIZE),
                },
                count: None,
            }],
        });
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("sky_stars.wgsl"),
            source: wgpu::ShaderSource::Wgsl(SHADER.into()),
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("space stars"),
            bind_group_layouts: &[&layout],
            push_constant_ranges: &[],
        });
        let pipeline = device.render_pipeline_cached(&wgpu::RenderPipelineDescriptor {
            label: Some("space stars"),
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
                    // The stars' light added to the fill; the frame's alpha
                    // kept.
                    blend: Some(wgpu::BlendState {
                        color: wgpu::BlendComponent {
                            src_factor: wgpu::BlendFactor::One,
                            dst_factor: wgpu::BlendFactor::One,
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
        let blocks = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("space stars blocks"),
            size: 4 * BLOCK_SLOT,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let group = make_group(device, &layout, &blocks);
        Self {
            pipeline,
            layout,
            group,
            blocks,
        }
    }
}

impl Hardware {
    /// **Record one view's stars**: the pipeline made on the first, its
    /// block and one command; `false` when the device could not make the
    /// pipeline, which it then does not try again.
    pub(super) fn record_stars(&mut self, frame: &SkyFrame<'_>, stars: &SpaceStars) -> bool {
        if self.sky.stars.refused {
            return false;
        }
        if self.sky.stars.store.is_none() {
            let device = &self.gpu.device;
            device.push_error_scope(wgpu::ErrorFilter::Validation);
            let made = Stars::new(device);
            if let Some(error) = block_on(device.pop_error_scope()) {
                eprintln!("sky: the device will not draw the space stars ({error})");
                self.sky.stars.refused = true;
                return false;
            }
            self.sky.stars.store = Some(made);
        }
        let floats = block(frame, stars, self.viewport.depth_range);
        let pending = &mut self.pass.sky.stars;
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
                kind: super::Kind::Stars,
            }));
        true
    }

    /// Put the pass's star blocks in their buffer, growing it when the pass
    /// outgrew it.
    pub(super) fn upload_stars_pass(&mut self) {
        let Some(store) = &mut self.sky.stars.store else {
            return;
        };
        let pending = &self.pass.sky.stars;
        if pending.is_empty() {
            return;
        }
        let wanted = pending.len() as u64;
        if wanted > store.blocks.size() {
            store.blocks = self.gpu.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("space stars blocks"),
                size: wanted.next_power_of_two(),
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            store.group = make_group(&self.gpu.device, &store.layout, &store.blocks);
        }
        self.gpu.queue.write_buffer(&store.blocks, 0, pending);
    }

    /// Replay one recorded draw of stars in the world's render pass.
    pub(super) fn encode_stars(&self, pass: &mut wgpu::RenderPass<'_>, block: u32) {
        let pass = &mut crate::hardware::pass_census::In::new(pass, "sky_stars encode_stars");
        let Some(store) = &self.sky.stars.store else {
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

    /// **The block is the shader's**: its size, and the struct's fields in
    /// the order `sky_stars.wgsl` declares them.
    pub(crate) fn the_block_is_the_shaders() {
        assert_eq!(BLOCK_SIZE, 80);
        let start = SHADER.find("struct Stars {").unwrap();
        let body = &SHADER[start..start + SHADER[start..].find('}').unwrap()];
        let mut at = 0;
        for field in ["inverse:", "terms:"] {
            let found = body[at..].find(field).unwrap_or_else(|| panic!("{field}"));
            at += found + field.len();
        }
        let assets = mercs_render::device::SkyAssets::default();
        let frame = frame(&assets, mercs_render::math::Mat4::IDENTITY);
        let floats = block(&frame, &STARS, (0.25, 0.75));
        assert_eq!(floats.len() * 4, BLOCK_SIZE as usize);
        assert_eq!(floats[16..20], [1.0, 1.0, 0.6, 0.75]);
    }

    /// **The hash is integer arithmetic** (memory note
    /// `shader-hash-integer.md`): no `sin` or `fract` picks a star.
    #[test]
    fn the_stars_are_chosen_by_bits() {
        assert!(SHADER.contains("fn mix32("));
        assert!(!SHADER.contains("sin("));
        assert!(!SHADER.contains("fract("));
    }

    const STARS: SpaceStars = SpaceStars {
        density: 1.0,
        brightness: 1.0,
        colour: 0.6,
    };

    fn frame(
        assets: &mercs_render::device::SkyAssets,
        view_projection: mercs_render::math::Mat4,
    ) -> SkyFrame<'_> {
        SkyFrame {
            assets,
            view_projection,
            fill: [0.0; 3],
            zenith: 1.0,
            ring: None,
            clouds: None,
            panels: &[],
            sun: None,
            fog: None,
            stars: 0.0,
            modern: None,
            band: None,
            space: Some(STARS),
            bodies: None,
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

    /// **The stars fill the clear sky, below the horizon as above, leave the
    /// world, hold still and keep their light as the view turns; under the
    /// nearest fetch (a Classic flight's control) too.** Over a black fill
    /// with a wall across the left half: no wall pixel changes; the clear
    /// half takes stars looking up, level and down; the same view drawn
    /// twice is the same to the byte; and a view turned by a fifth of a
    /// pixel at a time keeps the frame's summed light within a few per cent
    /// (a star crossing pixel centres neither flickers nor drops out).
    #[test]
    #[ignore = "needs a GPU or a fallback adapter"]
    fn the_stars_fill_the_void_and_hold_still() {
        use super::super::super::TextureFilter;
        use mercs_render::device::{Device, SkyAssets, Viewport};
        use mercs_render::math::{Mat4, Vec3};
        let _watchdog = watchdog("the_stars_fill_the_void_and_hold_still");
        let (w, h) = (256u32, 256u32);
        let lens = Mat4::perspective(1.2, 1.0, 100.0, 4_000_000.0);
        let look = |forward: Vec3| {
            lens.multiply(Mat4::look_along(
                Vec3::new(0.0, 0.0, 0.0),
                forward,
                Vec3::new(0.0, 1.0, 0.0),
            ))
        };
        // A wall 30,000 out straight ahead, over the left half of a level
        // view (built about the eye looking down -z).
        let mut wall = mercs_render::raster::Face::triangle(
            [
                Vec3::new(-900_000.0, -900_000.0, -30_000.0),
                Vec3::new(0.0, -900_000.0, -30_000.0),
                Vec3::new(0.0, 900_000.0, -30_000.0),
            ],
            [128, 128, 128],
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
        let assets = SkyAssets::default();
        let draw = |filter: TextureFilter, view: Mat4, with_wall: bool| {
            let mut device = Hardware::headless_filtered(w, h, filter).expect("an adapter");
            assert_eq!(device.begin_frame([0, 0, 0, 255]), Ok(true));
            device.begin_viewport(Viewport::frame(w, h));
            if with_wall {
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
            }
            let drawn = device.draw_sky(&frame(&assets, view));
            device.frame_boundary();
            (drawn, device.read_back().expect("a read-back").colour)
        };
        let lit = |image: &[[u8; 4]], x0: u32, x1: u32| {
            let mut count = 0usize;
            for y in 0..h {
                for x in x0..x1 {
                    let p = image[(y * w + x) as usize];
                    count += usize::from(p[0].max(p[1]).max(p[2]) > 8);
                }
            }
            count
        };
        // Linear light summed over the frame.
        let light = |image: &[[u8; 4]]| {
            image
                .iter()
                .map(|p| {
                    (0..3)
                        .map(|c| {
                            let v = f64::from(p[c]) / 255.0;
                            if v <= 0.04045 {
                                v / 12.92
                            } else {
                                ((v + 0.055) / 1.055).powf(2.4)
                            }
                        })
                        .sum::<f64>()
                })
                .sum::<f64>()
        };
        let level = look(Vec3::new(0.0, 0.0, -1.0));
        let (drawn, with_wall) = draw(TextureFilter::Linear, level, true);
        assert!(drawn, "the device draws the stars");
        let wall_changed = (0..h)
            .flat_map(|y| (0..w / 2 - 2).map(move |x| (x, y)))
            .filter(|&(x, y)| with_wall[(y * w + x) as usize] != [128, 128, 128, 255])
            .count();
        let clear = lit(&with_wall, w / 2 + 2, w);
        println!("stars: wall pixels changed {wall_changed}, clear half lit {clear}");
        assert_eq!(wall_changed, 0, "the world is left to the pixel");
        assert!(clear > 40, "the clear half takes stars: {clear}");
        let (_, again) = draw(TextureFilter::Linear, level, true);
        assert_eq!(with_wall, again, "the same view draws the same stars");
        for (name, forward) in [
            ("up", Vec3::new(0.0, 1.0, -0.2)),
            ("down", Vec3::new(0.0, -1.0, -0.2)),
            ("behind", Vec3::new(0.3, -0.4, 1.0)),
        ] {
            let (_, image) = draw(TextureFilter::Linear, look(forward), false);
            let count = lit(&image, 0, w);
            println!("stars: {name} lit {count}");
            assert!(count > 80, "{name}: {count}");
        }
        let (declined, nearest) = draw(TextureFilter::Nearest, level, false);
        assert!(declined, "the nearest fetch draws the stars too");
        assert!(lit(&nearest, 0, w) > 80);
        // A fifth of a pixel at a time: the lens's 1.2 rad over 256 pixels.
        let step = 1.2 / 256.0 / 5.0;
        let sums: Vec<f64> = (0..10)
            .map(|i| {
                let a = 0.3 + step * i as f64;
                let view = look(Vec3::new(a.sin() as f32, 0.05, -(a.cos() as f32)));
                light(&draw(TextureFilter::Linear, view, false).1)
            })
            .collect();
        let mean = sums.iter().sum::<f64>() / sums.len() as f64;
        let worst = sums
            .iter()
            .map(|s| (s - mean).abs() / mean)
            .fold(0.0, f64::max);
        println!("stars: summed light over a turn {sums:?}, worst {worst:.4} of the mean");
        assert!(worst < 0.03, "the light holds as the view turns: {worst}");
    }
}
