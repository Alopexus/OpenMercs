//! **A Mech's reactor going up, as a shockwave** (ADR 0289; Enhanced, the
//! desktop's flight): a ring round the blast's middle, seen on the screen,
//! the scene inside a thin band at its edge pushed outwards
//! (`shockwave.wgsl`). The client says where each ring stands, how far it
//! has grown and how strongly it pushes ([`Device::shockwave`], from
//! `crate::shockwave`); this draws them.
//!
//! **Where.** A flight's scene ends at `Device::finish_scene`: the heat's
//! shimmer (`mech_glow`), then this, then the SMAA, the bloom and the render
//! scale's scale-up, so it runs at the scene's size and the HUD, its panes
//! and the menus are never moved.
//!
//! **When.** Only a frame that let it ([`Hardware::shockwave_scene`]: the
//! desktop's Enhanced flight, not a headset's eyes, not Classic's look, not
//! under less flashing) and asked for a ring on the screen draws it: one
//! copy of the rings' rectangle and one draw of three corners, scissored to
//! it. A frame with none makes nothing and records nothing; before the first
//! ring the pipeline is not even made.
//!
//! [`Device::shockwave`]: mercs_render::device::Device::shockwave

use mercs_render::device::Shockwave;

/// The shader.
pub const SOURCE: &str = include_str!("shockwave.wgsl");

/// The most rings drawn at once; the nearest are kept.
pub const MAX_RINGS: usize = 4;

/// The uniform block: [`MAX_RINGS`] rings of three `vec4`s, the view's
/// unprojection (a `mat4x4`), the viewport and the frame's `vec4`.
const TERMS_BYTES: u64 = MAX_RINGS as u64 * 48 + 64 + 16 + 16;

/// The largest push, as a share of the viewport's height.
pub const MOST_PUSH: f32 = 0.03;

/// The smallest push worth a pass, in pixels.
const LEAST_PUSH: f32 = 0.25;

/// **A ring on the screen**: its middle and radii in the scene's pixels,
/// how far past its middle it moves anything, the depth of its front, its
/// band's half width and its push in pixels up the screen; and its sphere
/// about the eye in world units (middle, radius, band's half width), where
/// it meets the scene's surfaces.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Asked {
    pub middle: [f32; 2],
    pub radii: [f32; 2],
    pub reach: [f32; 2],
    pub front: f32,
    pub band: f32,
    pub push: f32,
    pub centre: [f32; 3],
    pub radius: f32,
    pub width: f32,
}

/// **A ring on the screen** through `clip` (column-major, depth in the
/// viewport's range) in a viewport at `rect` (`x, y, w, h`): `None` behind
/// the eye, once it has passed the eye, too thin or too weak to see, or
/// wholly off the viewport.
#[must_use]
pub fn on_screen(clip: &[f32; 16], rect: [f32; 4], ring: &Shockwave) -> Option<Asked> {
    let project = |p: [f32; 3]| -> [f32; 4] {
        std::array::from_fn(|r| {
            clip[r] * p[0] + clip[4 + r] * p[1] + clip[8 + r] * p[2] + clip[12 + r]
        })
    };
    let distance = ring.at.iter().map(|v| v * v).sum::<f32>().sqrt();
    let outer = ring.radius + ring.width;
    if ring.strength <= 0.0 || ring.radius < 0.0 || ring.width <= 0.0 || distance <= outer {
        return None;
    }
    let middle = project(ring.at);
    if middle[3] <= 0.0 {
        return None;
    }
    let [x, y, w, h] = rect;
    let middle_px = [
        x + (middle[0] / middle[3] * 0.5 + 0.5) * w,
        y + (0.5 - middle[1] / middle[3] * 0.5) * h,
    ];
    // World lengths across the view at the middle's distance, on the
    // screen: the length of the matrix's first two rows, which the view's
    // turn does not change (its entries alone carry the heading).
    let row = |r: usize| {
        (clip[r] * clip[r] + clip[4 + r] * clip[4 + r] + clip[8 + r] * clip[8 + r]).sqrt()
    };
    let across = row(0) / middle[3] * 0.5 * w;
    let up = row(1) / middle[3] * 0.5 * h;
    let radii = [ring.radius * across, ring.radius * up];
    let band = ring.width * up;
    let push = (ring.strength * band).min(MOST_PUSH * h);
    if band < 1.0 || push < LEAST_PUSH {
        return None;
    }
    // The sphere's outline is a little wider than its middle's circle
    // (`d / sqrt(d^2 - r^2)`), and the push reaches past it.
    let grow = distance / (distance * distance - outer * outer).sqrt();
    let reach = [
        outer * grow * across + push + 2.0,
        outer * grow * up + push + 2.0,
    ];
    // Its front: the nearest its band comes to the eye.
    let toward = ring.at.map(|v| v - v / distance * outer);
    let front = project(toward);
    if middle_px[0] + reach[0] < x
        || middle_px[0] - reach[0] > x + w
        || middle_px[1] + reach[1] < y
        || middle_px[1] - reach[1] > y + h
    {
        return None;
    }
    Some(Asked {
        middle: middle_px,
        radii,
        reach,
        front: (front[2] / front[3]).clamp(0.0, 1.0),
        band,
        push,
        centre: ring.at,
        radius: ring.radius,
        width: ring.width,
    })
}

/// **The rectangle the rings move**, `x0, y0, x1, y1` inside a frame
/// `width` by `height`: `None` where it is empty.
#[must_use]
pub fn rectangle(asked: &[Asked], width: u32, height: u32) -> Option<[u32; 4]> {
    #[allow(clippy::cast_precision_loss)]
    let (fw, fh) = (width as f32, height as f32);
    let (mut x0, mut y0, mut x1, mut y1) = (fw, fh, 0.0f32, 0.0f32);
    for a in asked {
        x0 = x0.min(a.middle[0] - a.reach[0]);
        y0 = y0.min(a.middle[1] - a.reach[1]);
        x1 = x1.max(a.middle[0] + a.reach[0]);
        y1 = y1.max(a.middle[1] + a.reach[1]);
    }
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let (x0, y0, x1, y1) = (
        x0.clamp(0.0, fw) as u32,
        y0.clamp(0.0, fh) as u32,
        x1.clamp(0.0, fw).ceil() as u32,
        y1.clamp(0.0, fh).ceil() as u32,
    );
    (x1 > x0 && y1 > y0).then_some([x0, y0, x1, y1])
}

/// **A 4 by 4 matrix's inverse** (column-major), worked in `f64`: `None`
/// where it has none.
#[must_use]
pub fn inverse(m: &[f32; 16]) -> Option<[f32; 16]> {
    // Rows of [m | I], m read row by row.
    let mut a = [[0.0f64; 8]; 4];
    for (r, row) in a.iter_mut().enumerate() {
        for c in 0..4 {
            row[c] = f64::from(m[c * 4 + r]);
        }
        row[4 + r] = 1.0;
    }
    for c in 0..4 {
        let pivot = (c..4).max_by(|&i, &j| a[i][c].abs().total_cmp(&a[j][c].abs()))?;
        if a[pivot][c].abs() < 1e-30 {
            return None;
        }
        a.swap(c, pivot);
        let p = a[c][c];
        for v in &mut a[c] {
            *v /= p;
        }
        for r in 0..4 {
            if r != c {
                let f = a[r][c];
                let pivot_row = a[c];
                for (v, q) in a[r].iter_mut().zip(pivot_row) {
                    *v -= f * q;
                }
            }
        }
    }
    #[allow(clippy::cast_possible_truncation)]
    Some(std::array::from_fn(|i| a[i % 4][4 + i / 4] as f32))
}

/// **The uniform block's floats** for these rings (at most [`MAX_RINGS`]),
/// seen through a view whose `clip` matrix takes the eye's space to the
/// viewport at `rect`.
#[must_use]
pub fn terms(
    asked: &[Asked],
    unproject: &[f32; 16],
    rect: [f32; 4],
    cockpit_depth: f32,
) -> Vec<f32> {
    let mut floats = Vec::with_capacity((TERMS_BYTES / 4) as usize);
    for a in asked.iter().take(MAX_RINGS) {
        floats.extend([a.middle[0], a.middle[1], a.radii[0], a.radii[1]]);
        floats.extend([a.front, a.band, a.push, a.width]);
        floats.extend([a.centre[0], a.centre[1], a.centre[2], a.radius]);
    }
    floats.resize(MAX_RINGS * 12, 0.0);
    floats.extend(unproject);
    floats.extend(rect);
    #[allow(clippy::cast_precision_loss)]
    floats.extend([asked.len().min(MAX_RINGS) as f32, cockpit_depth, 0.0, 0.0]);
    floats
}

/// **The device's shockwaves**: whether this frame lets them, what it
/// asked, and the pipeline, made on the first frame that draws one.
#[derive(Default)]
pub struct Held {
    allowed: bool,
    asked: Vec<Asked>,
    /// The view the rings were asked through: its unprojection and its
    /// viewport.
    view: Option<([f32; 16], [f32; 4])>,
    passes: Option<Passes>,
}

struct Passes {
    pipeline: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    block: wgpu::Buffer,
    sampler: wgpu::Sampler,
}

impl Passes {
    fn new(device: &wgpu::Device) -> Self {
        use crate::hardware::pipeline_cache::CachedPipelines as _;
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("shockwave.wgsl"),
            source: wgpu::ShaderSource::Wgsl(SOURCE.into()),
        });
        let texture = |binding, sample_type| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture {
                sample_type,
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("shockwave"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: std::num::NonZeroU64::new(TERMS_BYTES),
                    },
                    count: None,
                },
                texture(1, wgpu::TextureSampleType::Float { filterable: true }),
                texture(2, wgpu::TextureSampleType::Depth),
                wgpu::BindGroupLayoutEntry {
                    binding: 3,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("shockwave"),
            bind_group_layouts: &[&layout],
            push_constant_ranges: &[],
        });
        let pipeline = device.render_pipeline_cached(&wgpu::RenderPipelineDescriptor {
            label: Some("shockwave"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("vs_main"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                buffers: &[],
            },
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("fs_main"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: super::FRAME_FORMAT,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview: None,
            cache: None,
        });
        let block = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("shockwave"),
            size: TERMS_BYTES,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("shockwave"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..wgpu::SamplerDescriptor::default()
        });
        Self {
            pipeline,
            layout,
            block,
            sampler,
        }
    }
}

impl super::Hardware {
    /// **Whether this frame may draw shockwaves** (`compose_hardware`): the
    /// desktop's Enhanced flight only. Asked each frame; a frame that does
    /// not ask draws none.
    pub fn shockwave_scene(&mut self, allowed: bool) {
        self.shockwave.allowed = allowed && self.begun;
    }

    /// **The shockwaves asked for these rings** in the viewport in force
    /// (`Device::shockwave`); kept to the frame's end, the nearest
    /// [`MAX_RINGS`]. Ignored where the frame did not let them.
    pub(super) fn ask_shockwave(
        &mut self,
        view_projection: mercs_render::math::Mat4,
        rings: &[Shockwave],
    ) {
        // Not for a view of two side by side (a headset's eyes).
        if !self.begun || !self.shockwave.allowed || self.stereo_eye().is_some() {
            return;
        }
        let clip = super::remade::clip_matrix(view_projection, self.viewport.depth_range);
        let r = self.viewport.rect;
        #[allow(clippy::cast_precision_loss)]
        let rect = [r.x as f32, r.y as f32, r.width as f32, r.height as f32];
        let Some(unproject) = inverse(&clip) else {
            return;
        };
        self.shockwave.view = Some((unproject, rect));
        self.shockwave
            .asked
            .extend(rings.iter().filter_map(|ring| on_screen(&clip, rect, ring)));
        self.shockwave
            .asked
            .sort_by(|a, b| a.front.total_cmp(&b.front));
        self.shockwave.asked.truncate(MAX_RINGS);
    }

    /// The frame about to begin has asked for no shockwave, and lets none
    /// until it says so.
    pub(super) fn forget_shockwave(&mut self) {
        self.shockwave.allowed = false;
        self.shockwave.asked.clear();
        self.shockwave.view = None;
    }

    /// **The scene pushed where the frame's rings stand**: the rectangle
    /// they cover copied into the other frame texture, then drawn back over
    /// the current one from that copy, each pixel in a ring's band read from
    /// nearer its middle where the scene lies at or behind the ring's front
    /// and is not the cockpit's. Its GPU row is its own. Whether it ran.
    pub(super) fn shockwave_finished_scene(&mut self, cockpit_depth: f32) -> bool {
        if self.shockwave.asked.is_empty() || !self.begun {
            return false;
        }
        let asked = std::mem::take(&mut self.shockwave.asked);
        let Some((unproject, rect)) = self.shockwave.view.take() else {
            return false;
        };
        if self.passes == 0 || self.pass.commands.len() > 1 {
            self.encode_pass();
        }
        let Some([x0, y0, x1, y1]) = rectangle(&asked, self.width.max(1), self.height.max(1))
        else {
            return false;
        };
        if self.shockwave.passes.is_none() {
            self.shockwave.passes = Some(Passes::new(&self.gpu.device));
        }
        let Some(passes) = &self.shockwave.passes else {
            return false;
        };
        let bytes: Vec<u8> = terms(&asked, &unproject, rect, cockpit_depth)
            .iter()
            .flat_map(|f| f.to_le_bytes())
            .collect();
        self.gpu.queue.write_buffer(&passes.block, 0, &bytes);
        let (from, copy) = (self.frames.current, 1 - self.frames.current);
        let group = self
            .gpu
            .device
            .create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("shockwave"),
                layout: &passes.layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: passes.block.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::TextureView(&self.frames.views[copy]),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: wgpu::BindingResource::TextureView(&self.depth),
                    },
                    wgpu::BindGroupEntry {
                        binding: 3,
                        resource: wgpu::BindingResource::Sampler(&passes.sampler),
                    },
                ],
            });
        let mut encoder = self
            .gpu
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("shockwave"),
            });
        self.gpu
            .timer
            .open(&mut encoder, super::gpu_timer::Part::Shockwave);
        let origin = wgpu::Origin3d { x: x0, y: y0, z: 0 };
        encoder.copy_texture_to_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &self.frames.textures[from],
                mip_level: 0,
                origin,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyTextureInfo {
                texture: &self.frames.textures[copy],
                mip_level: 0,
                origin,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::Extent3d {
                width: x1 - x0,
                height: y1 - y0,
                depth_or_array_layers: 1,
            },
        );
        {
            let pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("shockwave"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &self.frames.views[from],
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Load,
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
            });
            let mut pass = super::pass_census::Pass::new(pass, "shockwave pass");
            pass.set_scissor_rect(x0, y0, x1 - x0, y1 - y0);
            pass.set_pipeline(&passes.pipeline);
            pass.set_bind_group(0, &group, &[]);
            pass.draw(0..3, 0..1);
        }
        self.gpu.timer.close(&mut encoder);
        self.gpu.queue.submit([encoder.finish()]);
        self.passes += 1;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// **The shader validates without a device** (a WGSL error refuses the
    /// whole pipeline with one log line and draws nothing).
    #[test]
    fn the_shockwave_shader_validates() {
        let module = wgpu::naga::front::wgsl::parse_str(SOURCE)
            .unwrap_or_else(|e| panic!("the shockwave parses: {}", e.emit_to_string(SOURCE)));
        wgpu::naga::valid::Validator::new(
            wgpu::naga::valid::ValidationFlags::all(),
            wgpu::naga::valid::Capabilities::all(),
        )
        .validate(&module)
        .unwrap_or_else(|e| panic!("the shockwave validates: {e:?}"));
        assert!(SOURCE.contains("array<Ring, 4>") && MAX_RINGS == 4);
    }

    /// A perspective of 60 degrees up a 1920 by 1080 viewport, looking
    /// down -z, depth 0 at 10 and 1 at infinity (column-major).
    fn clip() -> [f32; 16] {
        let f = 1.0 / (30.0f32).to_radians().tan();
        let aspect = 1920.0 / 1080.0;
        let near = 10.0;
        [
            f / aspect,
            0.0,
            0.0,
            0.0,
            0.0,
            f,
            0.0,
            0.0,
            0.0,
            0.0,
            -1.0,
            -1.0,
            0.0,
            0.0,
            -near,
            0.0,
        ]
    }

    const RECT: [f32; 4] = [0.0, 0.0, 1920.0, 1080.0];

    fn ring(at: [f32; 3], radius: f32, strength: f32) -> Shockwave {
        Shockwave {
            at,
            radius,
            width: 400.0,
            strength,
        }
    }

    /// **A ring ahead is round on the screen, grows with its radius and
    /// sits in front of the scene behind it**; behind the eye, past it, or
    /// with no strength there is none.
    #[test]
    fn a_ring_is_seen_ahead_and_not_behind_or_past_the_eye() {
        let ahead = on_screen(&clip(), RECT, &ring([0.0, 0.0, -10_000.0], 2_000.0, 1.0))
            .expect("a ring ahead");
        assert!((ahead.middle[0] - 960.0).abs() < 0.01 && (ahead.middle[1] - 540.0).abs() < 0.01);
        assert!((ahead.radii[0] - ahead.radii[1]).abs() < 0.01, "{ahead:?}");
        // 20 m at 100 m on a 60 degree view of 1080 lines: 187 pixels.
        assert!((ahead.radii[1] - 187.06).abs() < 0.1, "{ahead:?}");
        let wider = on_screen(&clip(), RECT, &ring([0.0, 0.0, -10_000.0], 4_000.0, 1.0))
            .expect("a wider ring");
        assert!(wider.radii[1] > ahead.radii[1] * 1.99);
        // Its front is the nearest its band comes, nearer than its middle.
        let middle = 1.0 - 10.0 / 10_000.0;
        assert!(ahead.front < middle && ahead.front > 0.0, "{ahead:?}");
        // The push is the strength's share of the band, and held at its
        // most (3% of 1080 lines; this band is 37 pixels).
        let half = on_screen(&clip(), RECT, &ring([0.0, 0.0, -10_000.0], 2_000.0, 0.5))
            .expect("a weaker ring");
        assert!((half.push - 0.5 * half.band).abs() < 0.01, "{half:?}");
        assert!((ahead.push - MOST_PUSH * 1080.0).abs() < 0.01, "{ahead:?}");
        let near = on_screen(&clip(), RECT, &ring([0.0, 0.0, -3_000.0], 1_000.0, 4.0))
            .expect("a near ring");
        assert!((near.push - MOST_PUSH * 1080.0).abs() < 0.01, "{near:?}");
        assert_eq!(
            on_screen(&clip(), RECT, &ring([0.0, 0.0, 10_000.0], 2_000.0, 1.0)),
            None,
            "behind the eye"
        );
        assert_eq!(
            on_screen(&clip(), RECT, &ring([0.0, 0.0, -2_000.0], 2_000.0, 1.0)),
            None,
            "past the eye"
        );
        assert_eq!(
            on_screen(&clip(), RECT, &ring([0.0, 0.0, -10_000.0], 2_000.0, 0.0)),
            None,
            "no strength"
        );
        assert_eq!(
            on_screen(
                &clip(),
                RECT,
                &ring([90_000.0, 0.0, -10_000.0], 2_000.0, 1.0)
            ),
            None,
            "off the viewport"
        );
    }

    /// **The view's turn does not change a ring's size**: the same ring
    /// seen through the same lens turned to any heading (the frame's matrix
    /// is the lens times the view's turn) has the same radii and band, as
    /// the frames of a view turned to 248 degrees showed it had not.
    #[test]
    fn a_ring_is_the_same_size_whichever_way_the_view_turns() {
        let lens = clip();
        let straight =
            on_screen(&lens, RECT, &ring([0.0, 0.0, -6_000.0], 2_100.0, 0.5)).expect("ahead");
        for degrees in [30.0f32, 90.0, 248.0] {
            let (s, c) = degrees.to_radians().sin_cos();
            // The turn about the up axis (column-major), and the ring
            // turned back by it, so it stands where it stood on the screen.
            let turn = [
                c, 0.0, -s, 0.0, 0.0, 1.0, 0.0, 0.0, s, 0.0, c, 0.0, 0.0, 0.0, 0.0, 1.0,
            ];
            let turned: [f32; 16] = std::array::from_fn(|i| {
                let (col, row) = (i / 4, i % 4);
                (0..4).map(|k| lens[k * 4 + row] * turn[col * 4 + k]).sum()
            });
            let at = [-s * -6_000.0, 0.0, c * -6_000.0];
            let seen = on_screen(&turned, RECT, &ring(at, 2_100.0, 0.5)).expect("turned");
            for (a, b) in [
                (seen.radii[0], straight.radii[0]),
                (seen.radii[1], straight.radii[1]),
                (seen.band, straight.band),
                (seen.middle[0], straight.middle[0]),
                (seen.middle[1], straight.middle[1]),
            ] {
                assert!(
                    (a - b).abs() < 0.05,
                    "{degrees}: {seen:?} against {straight:?}"
                );
            }
        }
    }

    /// **The unprojection takes a pixel and its depth back to the eye's
    /// space**, so the shader finds where the sphere's shell meets a surface.
    #[test]
    fn the_unprojection_finds_the_point_a_pixel_shows() {
        let lens = clip();
        let back = inverse(&lens).expect("an inverse");
        let p = [1_200.0f32, -300.0, -6_000.0];
        let q: [f32; 4] = std::array::from_fn(|r| {
            lens[r] * p[0] + lens[4 + r] * p[1] + lens[8 + r] * p[2] + lens[12 + r]
        });
        let ndc = [q[0] / q[3], q[1] / q[3], q[2] / q[3], 1.0];
        let h: [f32; 4] = std::array::from_fn(|r| (0..4).map(|k| back[k * 4 + r] * ndc[k]).sum());
        for (axis, want) in p.iter().enumerate() {
            assert!((h[axis] / h[3] - want).abs() < 1.0, "{h:?}");
        }
        assert_eq!(inverse(&[0.0; 16]), None);
    }

    /// **The rectangle covers every ring's band and push**, held inside
    /// the frame; the block holds at most [`MAX_RINGS`] rings, the view and
    /// the count, in the shader's layout.
    #[test]
    fn the_rectangle_and_the_block_hold_the_rings() {
        let a = on_screen(&clip(), RECT, &ring([0.0, 0.0, -10_000.0], 2_000.0, 1.0)).expect("a");
        let [x0, y0, x1, y1] = rectangle(&[a], 1920, 1080).expect("a rectangle");
        let reach = a.radii[1] + a.band + a.push;
        #[allow(clippy::cast_precision_loss)]
        let (x0, y1) = (x0 as f32, y1 as f32);
        assert!(x0 <= 960.0 - reach && y1 >= 540.0 + reach);
        assert!(x1 <= 1920 && y0 < 540);
        let back = inverse(&clip()).expect("an inverse");
        let floats = terms(&[a; 6], &back, RECT, 0.01);
        assert_eq!(floats.len() as u64 * 4, TERMS_BYTES);
        assert_eq!(&floats[8..12], &[0.0, 0.0, -10_000.0, 2_000.0]);
        assert_eq!(&floats[MAX_RINGS * 12..MAX_RINGS * 12 + 16], &back);
        assert_eq!(
            &floats[MAX_RINGS * 12 + 16..],
            &[0.0, 0.0, 1920.0, 1080.0, 4.0, 0.01, 0.0, 0.0]
        );
        assert_eq!(rectangle(&[], 1920, 1080), None);
    }
}
