//! **The scene anti-aliased** (ADR 0187): SMAA 1x over a flight's finished
//! scene, before the render scale's scale-up and before the HUD.
//!
//! The flight draws one sample a pixel, so every edge that is not level or
//! upright is a staircase, and FSR (`scene_scale`) sharpens a staircase
//! with everything else. SMAA is a post-process: it finds the edges in the
//! scene's colour, works out from the shape of each staircase how much of
//! each pixel the line through it covers, and blends each pixel with its
//! neighbour across the edge by that much. It reads the colour alone, so
//! it smooths an alpha-keyed edge (a tree, a fence) as well as a face's,
//! where multisampling would smooth only the faces' and cost a card that
//! is bound by its pixels several times over.
//!
//! **Three passes** (`smaa.wgsl`, a port of the reference's): the edges
//! into a two-channel target, the blending weights into a four-channel one
//! (through the reference's area and search tables,
//! `third_party/smaa/AreaTex.bin` and `SearchTex.bin`), and the blend from
//! the scene's frame texture into its other, which becomes the frame as it
//! stands. The two targets are the scene's size: the frame's at a render
//! scale of 100 percent, the smaller scene's below it.
//!
//! **A frame asks** ([`Hardware::anti_alias_scene`]) after it begins, and
//! `Device::finish_scene` runs it where the scene ends, before the
//! scale-up. A frame that does not ask is the frame drawn before this
//! existed, to the byte: a self-test never reads the machine's settings,
//! and `MERCS_ANTI_ALIASING` is the lever.

use super::{FRAME_FORMAT, Hardware, gpu_timer};
use crate::hardware::pipeline_cache::CachedPipelines as _;

/// The shader: the three passes, ported from `SMAA.hlsl` under its licence
/// (the file's head; `third_party/smaa/LICENSE.txt`).
pub const SOURCE: &str = include_str!("smaa.wgsl");

/// **`MERCS_SMAA_PRESET=medium|high`** (the Mali lane's second session):
/// the reference's MEDIUM preset in place of its HIGH ([`medium`]): the
/// searches along an edge 8 steps long rather than 16, and neither the
/// diagonal patterns nor the corners looked for. Fewer reads for every edge
/// pixel of the weights' pass, which a fight's frame is full of; long
/// near-level edges are smoothed over a shorter run and a diagonal as the
/// staircase it is drawn as. Unset, HIGH, as ever.
pub const PRESET_LEVER: &str = "MERCS_SMAA_PRESET";

/// Whether [`PRESET_LEVER`] says `medium`, read once.
#[must_use]
pub fn preset_medium() -> bool {
    static READ: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *READ.get_or_init(|| {
        let medium = std::env::var(PRESET_LEVER)
            .is_ok_and(|v| v.trim().eq_ignore_ascii_case("medium"));
        if medium {
            println!(
                "anti-aliasing: SMAA at the reference's MEDIUM preset, 8 search steps, no diagonals or corners ({PRESET_LEVER}=medium)"
            );
        }
        medium
    })
}

/// **[`SOURCE`] at the reference's MEDIUM preset**: its constants
/// (`SMAA_PRESET_MEDIUM`: 8 search steps, no diagonal search, corner
/// rounding 100, which leaves a corner's weights as they are), and the
/// weights' pass taking no diagonal.
#[must_use]
pub fn medium(source: &str) -> String {
    let swaps = [
        (
            "const MAX_SEARCH_STEPS: i32 = 16;",
            "const MAX_SEARCH_STEPS: i32 = 8;",
        ),
        (
            "const CORNER_ROUNDING: f32 = 25.0;",
            "const CORNER_ROUNDING: f32 = 100.0;",
        ),
        (
            "let diagonal = diag_weights(texcoord, e);",
            "let diagonal = vec2<f32>(0.0);",
        ),
        // A rounding of 100 leaves the weights as they are: not read.
        (
            "horizontal = horizontal_corner(horizontal, coords.xyzy, d);",
            "",
        ),
        ("vertical = vertical_corner(vertical, coords.xyxz, d);", ""),
    ];
    let mut text = source.to_owned();
    for (from, to) in swaps {
        debug_assert_eq!(text.matches(from).count(), 1, "{from}");
        text = text.replacen(from, to, 1);
    }
    text
}

/// The reference's area table: 160 by 560 texels of two bytes.
pub const AREA: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../third_party/smaa/AreaTex.bin"
));
pub const AREA_SIZE: (u32, u32) = (160, 560);

/// The reference's search table: 64 by 16 texels of one byte.
pub const SEARCH: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../third_party/smaa/SearchTex.bin"
));
pub const SEARCH_SIZE: (u32, u32) = (64, 16);

/// The edges' target: two channels, an edge to the left and one above.
const EDGES_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rg8Unorm;
/// The weights' target: four channels.
const WEIGHTS_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

/// The bytes of `smaa.wgsl`'s `Smaa` block: one vector.
const BLOCK: u64 = 16;

/// What the device holds for it.
#[derive(Default)]
pub(super) struct Held {
    /// Whether the frame begun asked for its scene anti-aliased.
    asked: bool,
    /// The pipelines and the tables, made by the first scene that asks.
    passes: Option<Passes>,
    /// The edges' and the weights' targets, at the scene's size.
    targets: super::scene_scale::Kept<Targets>,
}

impl Held {
    /// The targets kept for scales not in use, let go.
    pub(super) fn forget_scales(&mut self) {
        self.targets.forget();
    }
}

struct Targets {
    size: (u32, u32),
    edges: wgpu::TextureView,
    weights: wgpu::TextureView,
}

struct Passes {
    layout: wgpu::BindGroupLayout,
    edges: wgpu::RenderPipeline,
    weights: wgpu::RenderPipeline,
    blend: wgpu::RenderPipeline,
    sampler: wgpu::Sampler,
    block: wgpu::Buffer,
    area: wgpu::TextureView,
    search: wgpu::TextureView,
}

/// A table as a texture, its bytes row by row.
fn table(
    gpu: &super::Gpu,
    label: &'static str,
    format: wgpu::TextureFormat,
    size: (u32, u32),
    bytes_a_texel: u32,
    bytes: &[u8],
) -> wgpu::TextureView {
    let extent = wgpu::Extent3d {
        width: size.0,
        height: size.1,
        depth_or_array_layers: 1,
    };
    let texture = gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: extent,
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    gpu.queue.write_texture(
        wgpu::TexelCopyTextureInfo {
            texture: &texture,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        bytes,
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(size.0 * bytes_a_texel),
            rows_per_image: Some(size.1),
        },
        extent,
    );
    texture.create_view(&wgpu::TextureViewDescriptor::default())
}

/// A target the scene's size, drawn into and then read.
fn target(
    device: &wgpu::Device,
    label: &'static str,
    format: wgpu::TextureFormat,
    size: (u32, u32),
) -> wgpu::TextureView {
    device
        .create_texture(&wgpu::TextureDescriptor {
            label: Some(label),
            size: wgpu::Extent3d {
                width: size.0.max(1),
                height: size.1.max(1),
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        })
        .create_view(&wgpu::TextureViewDescriptor::default())
}

impl Passes {
    fn new(gpu: &super::Gpu) -> Self {
        let device = &gpu.device;
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("smaa"),
            source: wgpu::ShaderSource::Wgsl(if preset_medium() {
                medium(SOURCE).into()
            } else {
                SOURCE.into()
            }),
        });
        let texture = |binding: u32| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("smaa"),
            entries: &[
                texture(0),
                texture(1),
                texture(2),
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
                        min_binding_size: std::num::NonZeroU64::new(BLOCK),
                    },
                    count: None,
                },
            ],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("smaa"),
            bind_group_layouts: &[&layout],
            push_constant_ranges: &[],
        });
        let pipeline = |entry: &'static str, format: wgpu::TextureFormat| {
            device.render_pipeline_cached(&wgpu::RenderPipelineDescriptor {
                label: Some(entry),
                layout: Some(&pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some("vs_fullscreen"),
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                    buffers: &[],
                },
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some(entry),
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format,
                        blend: None,
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                primitive: wgpu::PrimitiveState::default(),
                depth_stencil: None,
                multisample: wgpu::MultisampleState::default(),
                multiview: None,
                cache: None,
            })
        };
        let edges = pipeline("fs_edges", EDGES_FORMAT);
        let weights = pipeline("fs_weights", WEIGHTS_FORMAT);
        let blend = pipeline("fs_blend", FRAME_FORMAT);
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("smaa"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..wgpu::SamplerDescriptor::default()
        });
        let block = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("smaa"),
            size: BLOCK,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Self {
            layout,
            edges,
            weights,
            blend,
            sampler,
            block,
            area: table(
                gpu,
                "smaa area",
                wgpu::TextureFormat::Rg8Unorm,
                AREA_SIZE,
                2,
                AREA,
            ),
            search: table(
                gpu,
                "smaa search",
                wgpu::TextureFormat::R8Unorm,
                SEARCH_SIZE,
                1,
                SEARCH,
            ),
        }
    }

    /// A pass's three textures, the sampler and the block.
    fn group(&self, device: &wgpu::Device, textures: [&wgpu::TextureView; 3]) -> wgpu::BindGroup {
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("smaa"),
            layout: &self.layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(textures[0]),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(textures[1]),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(textures[2]),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::Sampler(&self.sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 4,
                    resource: self.block.as_entire_binding(),
                },
            ],
        })
    }

    /// `source`, a scene of `targets.size`, anti-aliased into `target`:
    /// the three passes in one submission, charged to the tail's row of
    /// the GPU timers.
    fn draw(
        &self,
        gpu: &super::Gpu,
        targets: &Targets,
        source: &wgpu::TextureView,
        target: &wgpu::TextureView,
    ) {
        let (w, h) = (targets.size.0.max(1) as f32, targets.size.1.max(1) as f32);
        let mut bytes = [0_u8; BLOCK as usize];
        for (chunk, value) in bytes.chunks_exact_mut(4).zip([1.0 / w, 1.0 / h, w, h]) {
            chunk.copy_from_slice(&value.to_le_bytes());
        }
        gpu.queue.write_buffer(&self.block, 0, &bytes);
        // A pass binds only what it reads; the rest of its three are the
        // scene's colour, which every pass may read.
        let passes: [(&wgpu::RenderPipeline, wgpu::BindGroup, &wgpu::TextureView); 3] = [
            (
                &self.edges,
                self.group(&gpu.device, [source, source, source]),
                &targets.edges,
            ),
            (
                &self.weights,
                self.group(&gpu.device, [&targets.edges, &self.area, &self.search]),
                &targets.weights,
            ),
            (
                &self.blend,
                self.group(&gpu.device, [source, &targets.weights, source]),
                target,
            ),
        ];
        let mut encoder = gpu
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("smaa"),
            });
        gpu.timer.open(&mut encoder, gpu_timer::Part::Post);
        for (pipeline, group, view) in &passes {
            let pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("smaa"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view,
                    depth_slice: None,
                    resolve_target: None,
                    // The edges' pass discards where there is none, and
                    // the weights' writes nothing useful there: both read
                    // as nothing where they were not written.
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
            });
            let mut pass = crate::hardware::pass_census::Pass::new(pass, "smaa draw pass");
            pass.set_pipeline(pipeline);
            pass.set_bind_group(0, group, &[]);
            pass.draw(0..3, 0..1);
        }
        gpu.timer.close(&mut encoder);
        gpu.queue.submit([encoder.finish()]);
    }
}

impl Hardware {
    /// **Ask for this frame's scene anti-aliased**, or not: after
    /// `begin_frame`, which forgets the asking, and before the scene ends
    /// (`Device::finish_scene`). Nothing where no frame is begun.
    pub fn anti_alias_scene(&mut self, on: bool) {
        self.smaa.asked = on && self.begun;
    }

    /// The frame about to begin has asked for nothing yet.
    pub(super) fn forget_anti_aliasing(&mut self) {
        self.smaa.asked = false;
    }

    /// **The scene anti-aliased where it ends**, if the frame asked: what
    /// is recorded goes to its frame, then the three passes take the scene
    /// from the frame texture it stands in to the other, which becomes the
    /// frame as it stands. At the scene's size, whichever set it was drawn
    /// in (`scene_scale`). Whether it ran.
    pub(super) fn anti_alias_finished_scene(&mut self) -> bool {
        if !std::mem::take(&mut self.smaa.asked) || !self.begun {
            return false;
        }
        // A pass holds its viewport's command alone until something is
        // drawn; a frame with nothing submitted still clears.
        if self.passes == 0 || self.pass.commands.len() > 1 {
            self.encode_pass();
        }
        let size = (self.width, self.height);
        if self.smaa.passes.is_none() {
            self.smaa.passes = Some(Passes::new(&self.gpu));
        }
        let device = &self.gpu.device;
        self.smaa.targets.take(
            "the SMAA's targets",
            size,
            &self.scale_dynamic.sizes,
            |size| Targets {
                size,
                edges: target(device, "smaa edges", EDGES_FORMAT, size),
                weights: target(device, "smaa weights", WEIGHTS_FORMAT, size),
            },
        );
        let (Some(passes), Some(targets)) = (&self.smaa.passes, &self.smaa.targets.now) else {
            return false;
        };
        let from = self.frames.current;
        let to = 1 - from;
        passes.draw(
            &self.gpu,
            targets,
            &self.frames.views[from],
            &self.frames.views[to],
        );
        self.frames.current = to;
        self.passes += 1;
        true
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::{AREA, AREA_SIZE, SEARCH, SEARCH_SIZE, SOURCE};

    /// The MEDIUM preset's text differs in its three places and validates.
    pub(crate) fn the_medium_preset_validates() {
        let text = super::medium(SOURCE);
        assert_ne!(text, SOURCE);
        assert!(text.contains("const MAX_SEARCH_STEPS: i32 = 8;"));
        assert!(text.contains("const CORNER_ROUNDING: f32 = 100.0;"));
        assert!(!text.contains("diag_weights(texcoord, e)"));
        let module = wgpu::naga::front::wgsl::parse_str(&text).expect("parses");
        wgpu::naga::valid::Validator::new(
            wgpu::naga::valid::ValidationFlags::all(),
            wgpu::naga::valid::Capabilities::all(),
        )
        .validate(&module)
        .expect("validates");
    }

    /// The shader is valid WGSL with the entries its pipelines name, with
    /// no device, and carries the reference's notice.
    pub(crate) fn the_smaa_shader_validates() {
        let module = wgpu::naga::front::wgsl::parse_str(SOURCE).expect("smaa.wgsl parses");
        wgpu::naga::valid::Validator::new(
            wgpu::naga::valid::ValidationFlags::all(),
            wgpu::naga::valid::Capabilities::all(),
        )
        .validate(&module)
        .expect("smaa.wgsl validates");
        let entries: Vec<&str> = module
            .entry_points
            .iter()
            .map(|e| e.name.as_str())
            .collect();
        for entry in ["vs_fullscreen", "fs_edges", "fs_weights", "fs_blend"] {
            assert!(entries.contains(&entry), "{entry} in {entries:?}");
        }
        assert!(SOURCE.contains("Copyright (C) 2013 Jorge Jimenez"));
    }

    /// The tables are the reference's sizes: 160 by 560 of two bytes and
    /// 64 by 16 of one. The area table's first row is nothing (no edge, no
    /// area), and neither table is empty of values.
    #[test]
    fn the_tables_are_the_references_sizes() {
        assert_eq!(AREA.len() as u32, AREA_SIZE.0 * AREA_SIZE.1 * 2);
        assert_eq!(SEARCH.len() as u32, SEARCH_SIZE.0 * SEARCH_SIZE.1);
        assert!(AREA.iter().any(|b| *b != 0));
        assert!(SEARCH.iter().any(|b| *b != 0));
    }

    /// **A GPU test that hangs is aborted** after two minutes rather than
    /// left holding the GPU (`hardware::world`'s tests).
    struct Watchdog(std::sync::mpsc::Sender<()>);

    impl Drop for Watchdog {
        fn drop(&mut self) {
            let _ = self.0.send(());
        }
    }

    fn watchdog(test: &'static str) -> Watchdog {
        const LIMIT: std::time::Duration = std::time::Duration::from_secs(120);
        let (done, wait) = std::sync::mpsc::channel::<()>();
        std::thread::spawn(move || {
            if let Err(std::sync::mpsc::RecvTimeoutError::Timeout) = wait.recv_timeout(LIMIT) {
                eprintln!("{test}: no result in 120 s; aborting");
                std::process::abort();
            }
        });
        Watchdog(done)
    }

    /// **SMAA on a device.** A picture laid over the frame, then the scene
    /// ended with and without the asking:
    /// - a staircase (white where x is at least y) comes back with
    ///   in-between values along the diagonal and nowhere else;
    /// - a flat frame and an upright edge come back as they went in, since
    ///   neither has a staircase to smooth;
    /// - a frame that does not ask comes back as it went in.
    ///
    /// Needs an adapter, so ignored by default.
    #[test]
    #[ignore = "needs a GPU or a fallback adapter"]
    fn smaa_smooths_a_staircase_and_leaves_flat_and_upright_alone() {
        use crate::hardware::Hardware;
        use mercs_render::device::Device;
        use mercs_render::raster::Framebuffer;
        let _watch = watchdog("SMAA's GPU test");
        const SIDE: u32 = 64;
        let mut device = Hardware::headless(SIDE, SIDE).expect("an adapter");
        let mut frame = |white: &dyn Fn(u32, u32) -> bool, ask: bool| -> Vec<u8> {
            assert_eq!(device.begin_frame([0, 0, 0, 255]), Ok(true));
            device.frame_boundary();
            let mut layer = Framebuffer::new(SIDE, SIDE);
            for (i, texel) in layer.colour.iter_mut().enumerate() {
                let (x, y) = (i as u32 % SIDE, i as u32 / SIDE);
                *texel = if white(x, y) {
                    [255, 255, 255, 255]
                } else {
                    [0, 0, 0, 255]
                };
            }
            device.overlay(&layer);
            device.anti_alias_scene(ask);
            assert_eq!(device.finish_scene(), None, "no render scale was asked");
            device.present().expect("presented");
            let back = device.read_back().expect("a read-back");
            assert_eq!((back.width, back.height), (SIDE, SIDE));
            back.colour.iter().map(|t| t[0]).collect()
        };
        let stairs = |x: u32, y: u32| x >= y;
        let upright = |x: u32, _y: u32| x >= SIDE / 2;
        let flat = |_x: u32, _y: u32| true;

        let plain = frame(&stairs, false);
        assert!(
            plain.iter().all(|v| *v == 0 || *v == 255),
            "unasked, as laid"
        );
        let smoothed = frame(&stairs, true);
        let mut between = 0;
        for (i, value) in smoothed.iter().enumerate() {
            let (x, y) = (i as i32 % SIDE as i32, i as i32 / SIDE as i32);
            if *value != 0 && *value != 255 {
                between += 1;
                assert!((x - y).abs() <= 2, "({x}, {y}) is {value}, off the edge");
            }
            if (x - y).abs() > 2 {
                assert_eq!(*value, plain[i], "({x}, {y}) away from the edge");
            }
        }
        // The staircase is 64 steps long; most of them take a blend.
        assert!(
            between >= 40,
            "{between} in-between texels along the diagonal"
        );

        assert_eq!(
            frame(&upright, true),
            frame(&upright, false),
            "an upright edge"
        );
        assert!(frame(&flat, true).iter().all(|v| *v == 255), "a flat frame");
    }
}
