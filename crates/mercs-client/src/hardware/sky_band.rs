//! **The fog band at the horizon on the device** (N17, `MERCS_HORIZON_FOG`;
//! `sky_band.wgsl`): one triangle over the viewport at the depth of the
//! world's fog distance, blended over what the frame holds at or beyond it,
//! writing no depth. One draw a view; no texture.
use super::super::{DEPTH_FORMAT, FRAME_FORMAT, Hardware, block_on};
use crate::hardware::pipeline_cache::CachedPipelines as _;
use mercs_render::device::{HorizonBand, SkyFrame};
use std::num::NonZeroU64;

/// The shader.
pub const SHADER: &str = include_str!("sky_band.wgsl");
/// The shader's `Band`: one matrix and two vec4s.
const BLOCK_SIZE: u64 = 64 + 2 * 16;
const BLOCK_SLOT: u64 = BLOCK_SIZE.div_ceil(256) * 256;

/// What the device holds for the band.
pub(in crate::hardware) struct Band {
    pipeline: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    group: wgpu::BindGroup,
    blocks: wgpu::Buffer,
}

/// Made on the first draw; whether the device refused it.
#[derive(Default)]
pub(in crate::hardware) struct Held {
    store: Option<Band>,
    refused: bool,
}

/// **One draw's block**, as the shader's `Band` reads it, for a viewport
/// whose depths run over `depth_range`.
#[must_use]
pub fn block(frame: &SkyFrame<'_>, band: &HorizonBand, depth_range: (f32, f32)) -> Vec<f32> {
    let mut floats = Vec::with_capacity((BLOCK_SIZE / 4) as usize);
    let inverse = super::inverse(frame.view_projection).unwrap_or([
        1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0,
    ]);
    for column in 0..4 {
        for row in 0..4 {
            floats.push(inverse[row * 4 + column] as f32);
        }
    }
    floats.extend(band.colour);
    floats.push(band.share.max(0.0));
    let depth = depth_range.0 + band.depth.clamp(0.0, 1.0) * (depth_range.1 - depth_range.0);
    floats.extend([depth, band.curve.index(), 0.0, 0.0]);
    floats.resize((BLOCK_SIZE / 4) as usize, 0.0);
    floats
}

fn make_group(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    blocks: &wgpu::Buffer,
) -> wgpu::BindGroup {
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("horizon band"),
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

impl Band {
    fn new(device: &wgpu::Device) -> Self {
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("horizon band"),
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
            label: Some("sky_band.wgsl"),
            source: wgpu::ShaderSource::Wgsl(SHADER.into()),
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("horizon band"),
            bind_group_layouts: &[&layout],
            push_constant_ranges: &[],
        });
        let pipeline = device.render_pipeline_cached(&wgpu::RenderPipelineDescriptor {
            label: Some("horizon band"),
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
                    // The fog's colour mixed in by its share; the frame's
                    // alpha kept.
                    blend: Some(wgpu::BlendState {
                        color: wgpu::BlendComponent {
                            src_factor: wgpu::BlendFactor::SrcAlpha,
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
        let blocks = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("horizon band blocks"),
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
    /// **The horizon band's pipeline made**, once; at load by
    /// [`Hardware::warm_up`], or by the first view that draws it. `false`
    /// when the device refused it, which it then does not try again.
    pub(in crate::hardware) fn band_store(&mut self) -> bool {
        if self.sky.band.refused {
            return false;
        }
        if self.sky.band.store.is_none() {
            let device = &self.gpu.device;
            device.push_error_scope(wgpu::ErrorFilter::Validation);
            let made = Band::new(device);
            if let Some(error) = block_on(device.pop_error_scope()) {
                eprintln!("sky: the device will not draw the horizon band ({error})");
                self.sky.band.refused = true;
                return false;
            }
            self.sky.band.store = Some(made);
        }
        true
    }

    /// **Record one view's horizon band**: its block and one command;
    /// `false` when the device could not make the pipeline, which it then
    /// does not try again.
    pub(super) fn record_band(&mut self, frame: &SkyFrame<'_>, band: &HorizonBand) -> bool {
        if !self.band_store() {
            return false;
        }
        let floats = block(frame, band, self.viewport.depth_range);
        let pending = &mut self.pass.sky.band;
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
                kind: super::Kind::Band,
            }));
        true
    }

    /// Put the pass's band blocks in their buffer, growing it when the pass
    /// outgrew it.
    pub(super) fn upload_band_pass(&mut self) {
        let Some(store) = &mut self.sky.band.store else {
            return;
        };
        let pending = &self.pass.sky.band;
        if pending.is_empty() {
            return;
        }
        let wanted = pending.len() as u64;
        if wanted > store.blocks.size() {
            store.blocks = self.gpu.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("horizon band blocks"),
                size: wanted.next_power_of_two(),
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            store.group = make_group(&self.gpu.device, &store.layout, &store.blocks);
        }
        self.gpu.queue.write_buffer(&store.blocks, 0, pending);
    }

    /// Replay one recorded band in the world's render pass.
    pub(super) fn encode_band(&self, pass: &mut wgpu::RenderPass<'_>, block: u32) {
        let pass = &mut crate::hardware::pass_census::In::new(pass, "sky_band encode_band");
        let Some(store) = &self.sky.band.store else {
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
    /// the order `sky_band.wgsl` declares them.
    pub(crate) fn the_block_is_the_shaders() {
        assert_eq!(BLOCK_SIZE, 96);
        let start = SHADER.find("struct Band {").unwrap();
        let body = &SHADER[start..start + SHADER[start..].find('}').unwrap()];
        let mut at = 0;
        for field in ["inverse:", "fog:", "terms:"] {
            let found = body[at..].find(field).unwrap_or_else(|| panic!("{field}"));
            at += found + field.len();
        }
    }

    /// **The band's law is the modern sky's**, letter for letter: the same
    /// `fogged()` body in both shaders, so the original's horizon and the
    /// modern sky's agree at every elevation.
    #[test]
    fn the_band_takes_the_modern_skys_law() {
        let body = |shader: &str| {
            let start = shader.find("fn fogged(").unwrap();
            let end = start + shader[start..].find("\n}\n").unwrap();
            shader[start..end]
                .lines()
                .map(|line| {
                    line.trim()
                        .replace("band.fog.w", "LAYER")
                        .replace("m.fog.w", "LAYER")
                        .replace("band.terms.y", "RAMP")
                        .replace("m.depth.z", "RAMP")
                })
                .collect::<Vec<_>>()
        };
        assert_eq!(body(SHADER), body(super::super::modern::SHADER));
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

    /// A wall `at` units out, square to the view, from `low` to `high`
    /// across the whole width, in `colour`.
    fn wall(at: f32, low: f32, high: f32, colour: [u8; 3]) -> mercs_render::raster::Face {
        use mercs_render::math::Vec3;
        let mut wall = mercs_render::raster::Face::triangle(
            [
                Vec3::new(-20.0 * at, low, -at),
                Vec3::new(20.0 * at, low, -at),
                Vec3::new(20.0 * at, high, -at),
            ],
            colour,
        );
        wall.positions[3] = Vec3::new(-20.0 * at, high, -at);
        wall.corners = 4;
        if wall
            .normal()
            .expect("a face")
            .dot(wall.positions[0])
            .is_sign_positive()
        {
            wall.positions[..4].reverse();
        }
        wall
    }

    /// **The band fogs the sky and leaves the world**: over a clear fill
    /// with a near wall (inside the fog's distance) on the left of the
    /// lower half and a far wall (beyond it) already the fog's colour on the
    /// right, the band takes the sky at the horizon to the fog's colour and
    /// leaves it high up, leaves the near wall to the pixel, and leaves the
    /// far wall the fog's colour; the nearest fetch (Classic's) declines.
    #[test]
    #[ignore = "needs a GPU or a fallback adapter"]
    fn the_band_fogs_the_sky_and_leaves_the_world() {
        use super::super::super::TextureFilter;
        use mercs_render::device::{Device, SkyAssets, Viewport};
        use mercs_render::math::{Mat4, Vec3};
        use mercs_render::raster::FogCurve;
        let _watchdog = watchdog("the_band_fogs_the_sky_and_leaves_the_world");
        let (w, h) = (200u32, 200u32);
        let lens = Mat4::perspective(1.0, 1.0, 100.0, 4_000_000.0);
        let view = lens.multiply(Mat4::look_along(
            Vec3::new(0.0, 0.0, 0.0),
            Vec3::new(0.0, 0.0, -1.0),
            Vec3::new(0.0, 1.0, 0.0),
        ));
        let fog = [200u8, 180, 160];
        let distance = 125_000.0f32;
        // The stage's depth of a point the fog's distance straight ahead
        // (as `sky_remade::band::depth_at` takes it).
        let clip = view.transform_point(Vec3::new(0.0, 0.0, -distance));
        let depth = 0.5 * clip[2] / clip[3] + 0.5;
        let band = HorizonBand {
            colour: fog.map(|c| f32::from(c) / 255.0),
            share: 0.5 * 3f32.to_radians().sin(),
            curve: FogCurve::Smooth,
            depth,
        };
        let assets = SkyAssets::default();
        let frame = SkyFrame {
            assets: &assets,
            view_projection: view,
            fill: [0.0; 3],
            zenith: 1.0,
            ring: None,
            clouds: None,
            panels: &[],
            sun: None,
            fog: None,
            stars: 0.0,
            modern: None,
            band: Some(band),
            space: None,
            bodies: None,
        };
        // Near: 30,000 out, the lower left; far: 300,000 out, the lower
        // right (each wall spans the frame's width, so split it by height:
        // the near wall's top at the horizon less a little, the far one's
        // from far below to just under the horizon).
        let near = wall(30_000.0, -60_000.0, -3_000.0, [128, 128, 128]);
        let far = wall(300_000.0, -9_000_000.0, -20_000.0, fog);
        let draw = |filter: TextureFilter, with_band: bool| {
            let mut device = Hardware::headless_filtered(w, h, filter).expect("an adapter");
            assert_eq!(device.begin_frame([64, 64, 255, 255]), Ok(true));
            device.begin_viewport(Viewport::frame(w, h));
            mercs_render::submit::Stage::new(&mut device, (w, h)).faces(
                &mut mercs_render::raster::DrawStats::default(),
                view,
                &[far, near],
                mercs_render::raster::Lighting {
                    ambient: 1.0,
                    ..mercs_render::raster::Lighting::default()
                },
                &[],
                mercs_render::texture::SkyAnimation::STILL,
                mercs_render::raster::Reach::UNBOUNDED,
            );
            let drawn = with_band && device.draw_sky(&frame);
            device.frame_boundary();
            (drawn, device.read_back().expect("a read-back").colour)
        };
        let (_, before) = draw(TextureFilter::Linear, false);
        let (drawn, after) = draw(TextureFilter::Linear, true);
        assert!(drawn, "the linear filter draws the band");
        let at = |image: &[[u8; 4]], x: u32, y: u32| image[(y * w + x) as usize];
        let mut near_changed = 0;
        let mut far_changed = 0;
        let mut sky_changed = 0;
        for y in 0..h {
            for x in 0..w {
                let (b, a) = (at(&before, x, y), at(&after, x, y));
                if b == [128, 128, 128, 255] {
                    near_changed += usize::from(a != b);
                } else if b == [fog[0], fog[1], fog[2], 255] {
                    far_changed += usize::from(a != b);
                } else {
                    sky_changed += usize::from(a != b);
                }
            }
        }
        let horizon = at(&after, w / 2, h / 2 - 2);
        let high = at(&after, w / 2, 4);
        println!(
            "band: near wall {near_changed} changed, far wall {far_changed}, sky {sky_changed}; \
             at the horizon {horizon:?}, high up {high:?}"
        );
        assert_eq!(near_changed, 0, "the near world is left to the pixel");
        assert_eq!(
            far_changed, 0,
            "a face beyond the fog stays the fog's colour"
        );
        assert!(sky_changed > 100, "the sky takes the band");
        for c in 0..3 {
            assert!(
                (i32::from(horizon[c]) - i32::from(fog[c])).abs() <= 24,
                "the horizon is near the fog's colour: {horizon:?}"
            );
        }
        // 28 degrees up the layer's share is under one per cent.
        for (c, want) in [64i32, 64, 255].into_iter().enumerate() {
            assert!(
                (i32::from(high[c]) - want).abs() <= 2,
                "high up the sky is all but left: {high:?}"
            );
        }
        let (declined, nearest) = draw(TextureFilter::Nearest, true);
        assert!(!declined, "Classic's fetch declines the band");
        let (_, nearest_before) = draw(TextureFilter::Nearest, false);
        assert_eq!(nearest, nearest_before);
    }
}
