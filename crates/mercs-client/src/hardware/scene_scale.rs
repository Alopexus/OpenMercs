//! **The scene at a share of the frame's size** (the render scale, ADR
//! 0186; `docs/QUALITY_PRESETS_PROPOSAL.md`, *Outside the levels*).
//!
//! A GPU that is bound by the pixels it shades (the GTX 960 at 1080p, an
//! integrated one) gets its frames back by shading fewer: the world, the
//! effects and the cockpit are drawn into a frame a share of the window's
//! size and scaled up to it, and what is read as text or line (the HUD, its
//! view panes, the menus) is drawn after, at the window's own size.
//!
//! **How.** The device draws into its two frame textures and its depth
//! attachment at its `width` and `height`. A flight's frame, once begun and
//! before it draws its scene, asks for a share
//! ([`Hardware::open_scaled_scene`]), which puts a second, smaller set in
//! their place, so every pass of the scene draws as it always does and into
//! the smaller one, [`Hardware::size`] answering the scene's size. The
//! ORDNANCE page's picture is captured before the asking, in the frame's own
//! set, so its size never depends on the share. Where the scene ends,
//! after the fade, the flash and the vignette (`Device::finish_scene`), the
//! frame's own set comes back, the scene is scaled up into it by one
//! full-screen pass that also clears its depth, and the rest of the frame
//! draws there.
//!
//! **At 100 percent nothing is swapped and nothing is drawn**: the frame is
//! the one this device drew before the scale existed, to the byte, which is
//! what the self-tests and the archive suites run at (a self-test never
//! reads the machine's settings, and `MERCS_RENDER_SCALE` is the lever).
//!
//! **Only a flight's desktop frame asks, and not under Classic's look.** A
//! headset's eyes are the runtime's size, the full-screen map is lines, the
//! shell's rooms have a scale of their own (`shell_world::render_scale`),
//! and Classic's world is cheap enough to draw whole (the owner,
//! 2026-11-10).

use super::{DEPTH_FORMAT, FRAME_FORMAT, Frames, Hardware, gpu_timer};
use crate::hardware::pipeline_cache::CachedPipelines as _;
use mercs_render::device::{Device, Viewport};

/// The shares a scene may be drawn at, percent of the frame's width and of
/// its height, inclusive. Half is a quarter of the pixels.
pub const RANGE: (u8, u8) = (50, 100);

/// **The scene's size** for a frame of `frame` at `percent`: each side's
/// share, rounded, never nothing. `percent` is held inside [`RANGE`].
#[must_use]
pub fn scaled(frame: (u32, u32), percent: u8) -> (u32, u32) {
    let percent = u32::from(percent.clamp(RANGE.0, RANGE.1));
    let of = |side: u32| ((side.saturating_mul(percent) + 50) / 100).max(1);
    (of(frame.0), of(frame.1))
}

/// **How the scene is scaled up to the frame**: through a linear sampler,
/// or by FSR (AMD's FidelityFX Super Resolution 1.0, `fsr.wgsl`: an
/// edge-adaptive scale-up and a sharpening after it, from the scene's
/// colour alone).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Filter {
    #[default]
    Linear,
    Fsr,
}

/// FSR's sharpening, in stops of reduction from the sharpest: AMD's scale
/// for `FsrRcasCon`, 0 the sharpest and each stop half of it. **0.6 on
/// every platform since 2026-11-30** (the owner's choice, ADR 0186): at 75%
/// on the M2, three frames of `bet1scn1` against the same frames at 100%,
/// 0.2 sharpened edges past the whole frame's (105 to 107% of its edge
/// contrast) and 0.6 matched it (100 to 101%), its mean error 0.92 to 1.00
/// where 0.2's was 1.28 to 1.40; on Android the 70 % view's stills at 0.2,
/// 0.6 and 1.0 (the Mali lane's second session).
pub const FSR_SHARPNESS_DEFAULT: f32 = 0.6;

/// The sharpening's lever: stops, 0 to 2.
pub const FSR_SHARPNESS_LEVER: &str = "MERCS_FSR_SHARPNESS";

/// **FSR's sharpening for this run**, stops: [`FSR_SHARPNESS_LEVER`] where
/// it reads as a number, held inside 0 to 2, else the default. Read once.
#[must_use]
pub fn fsr_sharpness() -> f32 {
    static STOPS: std::sync::OnceLock<f32> = std::sync::OnceLock::new();
    *STOPS.get_or_init(|| fsr_sharpness_of(std::env::var(FSR_SHARPNESS_LEVER).ok().as_deref()))
}

fn fsr_sharpness_of(lever: Option<&str>) -> f32 {
    lever
        .and_then(|v| v.trim().parse::<f32>().ok())
        .filter(|v| v.is_finite())
        .map_or(FSR_SHARPNESS_DEFAULT, |v| v.clamp(0.0, 2.0))
}

/// **FSR's constants** for a scene of `scene` scaled to a frame of `frame`
/// and sharpened by `stops`: `FsrEasuCon`'s four vectors (the scene fills
/// its texture, so the viewport and the image are one size) and
/// `FsrRcasCon`'s, in `fsr.wgsl`'s `Fsr` block's order.
#[must_use]
pub fn fsr_constants(scene: (u32, u32), frame: (u32, u32), stops: f32) -> [f32; 20] {
    let (iw, ih) = (scene.0.max(1) as f32, scene.1.max(1) as f32);
    let (ow, oh) = (frame.0.max(1) as f32, frame.1.max(1) as f32);
    [
        // con0: the frame's pixel to the scene's.
        iw / ow,
        ih / oh,
        0.5 * iw / ow - 0.5,
        0.5 * ih / oh - 0.5,
        // con1: the scene's texel size, and the first gather's centre from
        // the upper left of 'f'.
        1.0 / iw,
        1.0 / ih,
        1.0 / iw,
        -1.0 / ih,
        // con2: the second and third gathers' centres from the first.
        -1.0 / iw,
        2.0 / ih,
        1.0 / iw,
        2.0 / ih,
        // con3: the fourth's.
        0.0,
        4.0 / ih,
        0.0,
        0.0,
        // RCAS: the sharpness, linear.
        (-stops).exp2(),
        0.0,
        0.0,
        0.0,
    ]
}

/// What the device holds for it.
#[derive(Default)]
pub(super) struct Held {
    /// How the open scene is to be scaled up.
    filter: Filter,
    /// FSR's passes, made on the first scene it scales.
    fsr: Option<FsrPasses>,
    /// The other set: the scene's while none is open, the frame's own
    /// while one is.
    set: Kept<Set>,
    /// Whether the scene's set is in the device's place.
    open: bool,
    /// The scale-up's pass, made on the first scene scaled.
    pass: Option<Pass>,
    /// What the log was last told.
    said: Option<Said>,
}

/// A scaled scene as the log names it: its size, the frame's, the filter.
#[derive(Clone, Copy, PartialEq, Eq)]
struct Said {
    scene: (u32, u32),
    frame: (u32, u32),
    filter: Filter,
}

/// Two frame textures and a depth attachment at one size.
struct Set {
    width: u32,
    height: u32,
    depth: wgpu::TextureView,
    frames: Frames,
}

/// The scale-up: its pipeline and its sampler.
struct Pass {
    layout: wgpu::BindGroupLayout,
    pipeline: wgpu::RenderPipeline,
    sampler: wgpu::Sampler,
}

impl Pass {
    fn new(device: &wgpu::Device) -> Self {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("scene scale"),
            source: wgpu::ShaderSource::Wgsl(SOURCE.into()),
        });
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("scene scale"),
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
            ],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("scene scale"),
            bind_group_layouts: &[&layout],
            push_constant_ranges: &[],
        });
        let pipeline = device.render_pipeline_cached(&wgpu::RenderPipelineDescriptor {
            label: Some("scene scale"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_fullscreen"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                buffers: &[],
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_scale"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: FRAME_FORMAT,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: wgpu::PrimitiveState::default(),
            // The frame's depth is attached to be cleared; the triangle
            // neither tests nor writes it.
            depth_stencil: Some(wgpu::DepthStencilState {
                format: DEPTH_FORMAT,
                depth_write_enabled: false,
                depth_compare: wgpu::CompareFunction::Always,
                stencil: wgpu::StencilState::default(),
                bias: wgpu::DepthBiasState::default(),
            }),
            multisample: wgpu::MultisampleState::default(),
            multiview: None,
            cache: None,
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("scene scale"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..wgpu::SamplerDescriptor::default()
        });
        Self {
            layout,
            pipeline,
            sampler,
        }
    }

    /// `source` over the whole of `target`, `depth` cleared to the far
    /// end: recorded and submitted, charged to the tail's row of the GPU
    /// timers (the fade's, the flash's and the vignette's, full-screen
    /// passes as this is).
    fn draw(
        &self,
        gpu: &super::Gpu,
        target: &wgpu::TextureView,
        depth: &wgpu::TextureView,
        source: &wgpu::TextureView,
    ) {
        let group = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("scene scale"),
            layout: &self.layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(source),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&self.sampler),
                },
            ],
        });
        let mut encoder = gpu
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("scene scale"),
            });
        gpu.timer.open(&mut encoder, gpu_timer::Part::Post);
        {
            let pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("scene scale"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: target,
                    depth_slice: None,
                    resolve_target: None,
                    // Every pixel is written, so nothing of the frame
                    // before is loaded.
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: depth,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.0),
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
            });
            let mut pass = crate::hardware::pass_census::Pass::new(pass, "scene_scale draw pass");
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, &group, &[]);
            pass.draw(0..3, 0..1);
        }
        gpu.timer.close(&mut encoder);
        gpu.queue.submit([encoder.finish()]);
    }
}

/// The scale-up's shader.
pub const SOURCE: &str = include_str!("scene_scale.wgsl");

/// FSR's shader: EASU and RCAS, ported from AMD's `ffx_fsr1.h` under its
/// licence (the file's head; `third_party/fidelityfx-fsr/LICENSE.txt`).
pub const FSR_SOURCE: &str = include_str!("fsr.wgsl");

/// The bytes of `fsr.wgsl`'s `Fsr` block: five vectors.
const FSR_BLOCK: u64 = 80;

/// `MERCS_FSR_FORM=easu|sharp|one`: **FSR's scale-up in one pass** (the android
/// lane's Mali work, 2026-11-28). FSR's two passes write the whole frame
/// between them (EASU's output) and read it back (RCAS's five taps a pixel):
/// on a tiler that is a frame's worth stored and loaded, and on the owner's
/// phone the scale-up cost about 1.2 ms of the 3.1 a 67% scene saved. Under
/// the lever the FSR filter draws one pass straight into the frame:
/// - `easu`: EASU alone, the edge-adaptive scale-up with no sharpening;
/// - `sharp`: the scene sampled linearly at the frame's pixel and its cross,
///   sharpened by RCAS's own lobe and limit (`fs_sharp`): RCAS over the
///   linear scale-up, not over EASU's (on the phone 0.75 ms against FSR's
///   1.70, but clearly softer than FSR to the owner's eye);
/// - `one`: FSR fused into one pass for mobile GPUs ([`ONE_ENTRY`], atyuwen's
///   `FsrMobile`): EASU's taps where there is an edge, the sharpening from
///   the scene's cross.
///
/// None is FSR's picture to the bit. `two`, or any other word, FSR's two passes
/// as ever. **Unset, FSR's two passes on Windows and Linux, and `one` on
/// Android and macOS**: Android's by the owner, 2026-11-28, having watched it
/// on his phone ("we ship with one-pass FSR for mobile for now", until motion
/// vectors allow a temporal scale-up; on the phone at 67% it cost 0.87 ms
/// against FSR's 1.66); macOS's by the owner, 2026-11-30 ("make single-pass
/// FSR the Mac default"), the M2 being a tiler too: at 75% of 2560x1600 on
/// `sig2scn1` it cost 0.45 ms over the linear filter against FSR's 1.27, and
/// against the same frames drawn whole its mean error was FSR's (0.90 to
/// 1.01 against 0.92 to 1.00), its edges a little sharper (102 to 103% of
/// the whole frame's against 100 to 101) and a little further off (4.3
/// against 4.0).
pub const FORM_LEVER: &str = "MERCS_FSR_FORM";

/// The form with [`FORM_LEVER`] unset on this platform.
const UNSET_FORM: FsrForm = if cfg!(any(target_os = "android", target_os = "macos")) {
    FsrForm::One
} else {
    FsrForm::Two
};

/// The forms of [`FORM_LEVER`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FsrForm {
    /// EASU, then RCAS: FSR as it is.
    Two,
    /// EASU alone, into the frame.
    Easu,
    /// The linear scale-up sharpened by RCAS, one pass.
    Sharp,
    /// FSR fused into one pass for mobile GPUs (`fs_one`, [`ONE_ENTRY`]).
    One,
}

/// [`FORM_LEVER`]'s word.
#[must_use]
pub fn fsr_form_of(word: Option<&str>) -> FsrForm {
    match word.map(|w| w.trim().to_ascii_lowercase()).as_deref() {
        None => UNSET_FORM,
        Some("easu") => FsrForm::Easu,
        Some("sharp") => FsrForm::Sharp,
        Some("one") => FsrForm::One,
        _ => FsrForm::Two,
    }
}

/// [`FORM_LEVER`]'s form, said once.
#[must_use]
pub fn fsr_form() -> FsrForm {
    static FORM: std::sync::OnceLock<FsrForm> = std::sync::OnceLock::new();
    *FORM.get_or_init(|| {
        let form = fsr_form_of(std::env::var(FORM_LEVER).ok().as_deref());
        match form {
            FsrForm::Two => {}
            FsrForm::Easu => {
                println!("scene scale: FSR's EASU alone, one pass ({FORM_LEVER}=easu)")
            }
            FsrForm::Sharp => println!(
                "scene scale: the linear scale-up sharpened by RCAS, one pass ({FORM_LEVER}=sharp)"
            ),
            FsrForm::One if std::env::var(FORM_LEVER).is_err() => println!(
                "scene scale: FSR fused into one pass, this platform's default ({FORM_LEVER}=two for FSR's two passes)"
            ),
            FsrForm::One => {
                println!("scene scale: FSR fused into one pass for mobile GPUs ({FORM_LEVER}=one)")
            }
        }
        form
    })
}

/// **[`FsrForm::Sharp`]'s pass**, after `fsr.wgsl`: the frame's pixel and
/// its cross read from the scene through the linear sampler (EASU's `con0`
/// takes a frame's pixel to the scene's, `con1` is a scene's texel), then
/// `fs_rcas`'s lobe, limit and resolve, line for line.
pub const SHARP_ENTRY: &str = r"
fn sharp_tap(p: vec2<f32>) -> vec3<f32> {
    let pp = p * fsr.con0.xy + fsr.con0.zw;
    return textureSampleLevel(source, filtered, (pp + 0.5) * fsr.con1.xy, 0.0).rgb;
}

@fragment
fn fs_sharp(in: Fullscreen) -> @location(0) vec4<f32> {
    let sp = floor(in.clip.xy);
    let b = sharp_tap(sp + vec2<f32>(0.0, -1.0));
    let d = sharp_tap(sp + vec2<f32>(-1.0, 0.0));
    let e = sharp_tap(sp);
    let f = sharp_tap(sp + vec2<f32>(1.0, 0.0));
    let h = sharp_tap(sp + vec2<f32>(0.0, 1.0));
    let mn4 = min(min(b, d), min(f, h));
    let mx4 = max(max(b, d), max(f, h));
    let lobe_r = rcas_lobe(mn4.r, mx4.r, e.r);
    let lobe_g = rcas_lobe(mn4.g, mx4.g, e.g);
    let lobe_b = rcas_lobe(mn4.b, mx4.b, e.b);
    let lobe = max(-RCAS_LIMIT, min(max(lobe_r, max(lobe_g, lobe_b)), 0.0)) * fsr.rcas.x;
    let pix = (lobe * b + lobe * d + lobe * h + lobe * f + e) / (4.0 * lobe + 1.0);
    return vec4<f32>(pix, 1.0);
}
";

/// **[`FsrForm::One`]'s pass**, after `fsr.wgsl`: FSR fused into one pass for
/// mobile GPUs, a port of atyuwen's `FsrMobile` (MIT; the notice below) onto
/// `fsr.wgsl`'s own pieces. The pixel and its cross read linearly from the
/// scene; RCAS's lobe from that cross (the scene's texels, not EASU's
/// output); the edge's direction and length worked out once from the same
/// five reads; a flat pixel (no direction) returns there, the linear read
/// sharpened; any other is EASU's twelve taps, not deringed, resolved with
/// the sharpening in one sum. Departures from the gist: 32-bit, so every
/// device draws it; the sharpness is FSR's own (`fsr.rcas.x`) where the gist
/// scales by `con0.x`; RCAS's limiters guarded as `fs_rcas`'s are
/// (`rcas_lobe`).
pub const ONE_ENTRY: &str = r"
// `FsrMobile`, from https://gist.github.com/atyuwen/78d6e810e6d0f7fd4aa6207d416f2eeb
// (https://atyuwen.github.io/posts/optimizing-fsr/), under its licence:
// Distributed under the MIT License. Copyright (c) 2021 atyuwen.
// Permission is hereby granted, free of charge, to any person obtaining a copy
// of this software and associated documentation files (the 'Software'), to deal
// in the Software without restriction, including without limitation the rights
// to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
// copies of the Software, and to permit persons to whom the Software is
// furnished to do so, subject to the following conditions: The above copyright
// notice and this permission notice shall be included in all copies or
// substantial portions of the Software. THE SOFTWARE IS PROVIDED 'AS IS',
// WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED.

fn one_tap(tc: vec2<f32>) -> vec3<f32> {
    return textureSampleLevel(source, filtered, tc, 0.0).rgb;
}

@fragment
fn fs_one(in: Fullscreen) -> @location(0) vec4<f32> {
    let ip = floor(in.clip.xy);
    var pp = ip * fsr.con0.xy + fsr.con0.zw;
    let tc = (pp + 0.5) * fsr.con1.xy;
    //    A
    //  B C D
    //    E
    let s_c = one_tap(tc);
    let s_a = one_tap(tc - vec2<f32>(0.0, fsr.con1.y));
    let s_b = one_tap(tc - vec2<f32>(fsr.con1.x, 0.0));
    let s_d = one_tap(tc + vec2<f32>(fsr.con1.x, 0.0));
    let s_e = one_tap(tc + vec2<f32>(0.0, fsr.con1.y));
    // RCAS on the ring.
    let mn4 = min(min(s_a, s_b), min(s_d, s_e));
    let mx4 = max(max(s_a, s_b), max(s_d, s_e));
    let lobe_r = rcas_lobe(mn4.r, mx4.r, s_c.r);
    let lobe_g = rcas_lobe(mn4.g, mx4.g, s_c.g);
    let lobe_b = rcas_lobe(mn4.b, mx4.b, s_c.b);
    let lobe = max(-RCAS_LIMIT, min(max(lobe_r, max(lobe_g, lobe_b)), 0.0)) * fsr.rcas.x;
    let rcp_l = 1.0 / (4.0 * lobe + 1.0);
    let contrast = (lobe * s_a + lobe * s_b + lobe * s_d + lobe * s_e) * rcp_l;
    // The edge from the same five.
    let l_a = s_a.r * 0.5 + s_a.g;
    let l_b = s_b.r * 0.5 + s_b.g;
    let l_c = s_c.r * 0.5 + s_c.g;
    let l_d = s_d.r * 0.5 + s_d.g;
    let l_e = s_e.r * 0.5 + s_e.g;
    let dc = l_d - l_c;
    let cb = l_c - l_b;
    let dir_x = l_d - l_b;
    var len_x = clamp(abs(dir_x) * prx_lo_rcp(max(abs(dc), abs(cb))), 0.0, 1.0);
    len_x *= len_x;
    let ec = l_e - l_c;
    let ca = l_c - l_a;
    let dir_y = l_e - l_a;
    let len_y = clamp(abs(dir_y) * prx_lo_rcp(max(abs(ec), abs(ca))), 0.0, 1.0);
    var len = len_y * len_y + len_x;
    var dir = vec2<f32>(dir_x, dir_y);
    let dir2 = dir * dir;
    let dir_r = dir2.x + dir2.y;
    if dir_r < 1.0 / 64.0 {
        // Flat: the linear read, sharpened.
        return vec4<f32>(contrast + s_c * rcp_l, 1.0);
    }
    dir *= vec2<f32>(prx_lo_rsq(dir_r));
    len = len * 0.5;
    len *= len;
    let stretch = (dir.x * dir.x + dir.y * dir.y) * prx_lo_rcp(max(abs(dir.x), abs(dir.y)));
    let len2 = vec2<f32>(1.0 + (stretch - 1.0) * len, 1.0 - 0.5 * len);
    let lob = 0.5 + ((1.0 / 4.0 - 0.04) - 0.5) * len;
    let clp = prx_lo_rcp(lob);
    // EASU's twelve taps (`fs_easu`'s gathers), not deringed.
    let fp = floor(pp);
    pp -= fp;
    let p0 = fp * fsr.con1.xy + fsr.con1.zw;
    let p1 = p0 + fsr.con2.xy;
    let p2 = p0 + fsr.con2.zw;
    let p3 = p0 + fsr.con3.xy;
    let bczz_r = textureGather(0, source, filtered, p0);
    let bczz_g = textureGather(1, source, filtered, p0);
    let bczz_b = textureGather(2, source, filtered, p0);
    let ijfe_r = textureGather(0, source, filtered, p1);
    let ijfe_g = textureGather(1, source, filtered, p1);
    let ijfe_b = textureGather(2, source, filtered, p1);
    let klhg_r = textureGather(0, source, filtered, p2);
    let klhg_g = textureGather(1, source, filtered, p2);
    let klhg_b = textureGather(2, source, filtered, p2);
    let zzon_r = textureGather(0, source, filtered, p3);
    let zzon_g = textureGather(1, source, filtered, p3);
    let zzon_b = textureGather(2, source, filtered, p3);
    var sums = Taps(vec3<f32>(0.0), 0.0);
    sums = easu_tap(sums, vec2<f32>(0.0, -1.0) - pp, dir, len2, lob, clp, vec3<f32>(bczz_r.x, bczz_g.x, bczz_b.x));
    sums = easu_tap(sums, vec2<f32>(1.0, -1.0) - pp, dir, len2, lob, clp, vec3<f32>(bczz_r.y, bczz_g.y, bczz_b.y));
    sums = easu_tap(sums, vec2<f32>(-1.0, 1.0) - pp, dir, len2, lob, clp, vec3<f32>(ijfe_r.x, ijfe_g.x, ijfe_b.x));
    sums = easu_tap(sums, vec2<f32>(0.0, 1.0) - pp, dir, len2, lob, clp, vec3<f32>(ijfe_r.y, ijfe_g.y, ijfe_b.y));
    sums = easu_tap(sums, vec2<f32>(0.0, 0.0) - pp, dir, len2, lob, clp, vec3<f32>(ijfe_r.z, ijfe_g.z, ijfe_b.z));
    sums = easu_tap(sums, vec2<f32>(-1.0, 0.0) - pp, dir, len2, lob, clp, vec3<f32>(ijfe_r.w, ijfe_g.w, ijfe_b.w));
    sums = easu_tap(sums, vec2<f32>(1.0, 1.0) - pp, dir, len2, lob, clp, vec3<f32>(klhg_r.x, klhg_g.x, klhg_b.x));
    sums = easu_tap(sums, vec2<f32>(2.0, 1.0) - pp, dir, len2, lob, clp, vec3<f32>(klhg_r.y, klhg_g.y, klhg_b.y));
    sums = easu_tap(sums, vec2<f32>(2.0, 0.0) - pp, dir, len2, lob, clp, vec3<f32>(klhg_r.z, klhg_g.z, klhg_b.z));
    sums = easu_tap(sums, vec2<f32>(1.0, 0.0) - pp, dir, len2, lob, clp, vec3<f32>(klhg_r.w, klhg_g.w, klhg_b.w));
    sums = easu_tap(sums, vec2<f32>(1.0, 2.0) - pp, dir, len2, lob, clp, vec3<f32>(zzon_r.z, zzon_g.z, zzon_b.z));
    sums = easu_tap(sums, vec2<f32>(0.0, 2.0) - pp, dir, len2, lob, clp, vec3<f32>(zzon_r.w, zzon_g.w, zzon_b.w));
    return vec4<f32>(contrast + sums.colour * (rcp_l / sums.weight), 1.0);
}
";

/// FSR's two passes: EASU into a frame texture, RCAS from it into the
/// other with the frame's depth cleared; under [`FORM_LEVER`] one pass
/// instead, `one`, into the frame with its depth cleared.
pub(super) struct FsrPasses {
    layout: wgpu::BindGroupLayout,
    easu: wgpu::RenderPipeline,
    rcas: wgpu::RenderPipeline,
    one: Option<wgpu::RenderPipeline>,
    sampler: wgpu::Sampler,
    block: wgpu::Buffer,
}

impl FsrPasses {
    /// **The one pass recorded into the caller's encoder** (the shell's room
    /// on Android, the owner's proposal of 2026-11-29): `source`, a scene of
    /// `scene`, scaled up and sharpened into `target`, a frame of `frame`,
    /// `depth` cleared to the far end. `false`, and nothing recorded, where
    /// the form is not [`FsrForm::One`].
    #[allow(clippy::too_many_arguments)] // the pass's views and sizes
    pub(super) fn encode_one(
        &self,
        gpu: &super::Gpu,
        encoder: &mut wgpu::CommandEncoder,
        source: &wgpu::TextureView,
        scene: (u32, u32),
        target: &wgpu::TextureView,
        depth: &wgpu::TextureView,
        frame: (u32, u32),
    ) -> bool {
        let Some(one) = &self.one else {
            return false;
        };
        let constants = fsr_constants(scene, frame, fsr_sharpness());
        let mut bytes = [0_u8; FSR_BLOCK as usize];
        for (chunk, value) in bytes.chunks_exact_mut(4).zip(constants) {
            chunk.copy_from_slice(&value.to_le_bytes());
        }
        gpu.queue.write_buffer(&self.block, 0, &bytes);
        let group = self.group(&gpu.device, source);
        let pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("fsr one pass"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: target,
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
                    store: wgpu::StoreOp::Store,
                }),
                stencil_ops: None,
            }),
            timestamp_writes: None,
            occlusion_query_set: None,
        });
        let mut pass = crate::hardware::pass_census::Pass::new(pass, "shell fsr one pass");
        pass.set_pipeline(one);
        pass.set_bind_group(0, &group, &[]);
        pass.draw(0..3, 0..1);
        true
    }

    pub(super) fn new(device: &wgpu::Device) -> Self {
        Self::of_form(device, fsr_form())
    }

    /// The one pass whatever the flight's form: the shell's rooms
    /// ([`Self::encode_one`]).
    pub(super) fn one(device: &wgpu::Device) -> Self {
        Self::of_form(device, FsrForm::One)
    }

    fn of_form(device: &wgpu::Device, form: FsrForm) -> Self {
        let source = match form {
            FsrForm::Sharp => format!("{FSR_SOURCE}{SHARP_ENTRY}"),
            FsrForm::One => format!("{FSR_SOURCE}{ONE_ENTRY}"),
            _ => FSR_SOURCE.to_owned(),
        };
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("fsr"),
            source: wgpu::ShaderSource::Wgsl(source.into()),
        });
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("fsr"),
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
                        min_binding_size: std::num::NonZeroU64::new(FSR_BLOCK),
                    },
                    count: None,
                },
            ],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("fsr"),
            bind_group_layouts: &[&layout],
            push_constant_ranges: &[],
        });
        let pipeline = |entry: &'static str, depth: bool| {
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
                        format: FRAME_FORMAT,
                        blend: None,
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                primitive: wgpu::PrimitiveState::default(),
                // RCAS's pass attaches the frame's depth to clear it, as
                // the linear scale-up's does.
                depth_stencil: depth.then(|| wgpu::DepthStencilState {
                    format: DEPTH_FORMAT,
                    depth_write_enabled: false,
                    depth_compare: wgpu::CompareFunction::Always,
                    stencil: wgpu::StencilState::default(),
                    bias: wgpu::DepthBiasState::default(),
                }),
                multisample: wgpu::MultisampleState::default(),
                multiview: None,
                cache: None,
            })
        };
        let easu = pipeline("fs_easu", false);
        let rcas = pipeline("fs_rcas", true);
        let one = match form {
            FsrForm::Two => None,
            FsrForm::Easu => Some(pipeline("fs_easu", true)),
            FsrForm::Sharp => Some(pipeline("fs_sharp", true)),
            FsrForm::One => Some(pipeline("fs_one", true)),
        };
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("fsr"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..wgpu::SamplerDescriptor::default()
        });
        let block = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("fsr"),
            size: FSR_BLOCK,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Self {
            layout,
            easu,
            rcas,
            one,
            sampler,
            block,
        }
    }

    fn group(&self, device: &wgpu::Device, source: &wgpu::TextureView) -> wgpu::BindGroup {
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("fsr"),
            layout: &self.layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(source),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&self.sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: self.block.as_entire_binding(),
                },
            ],
        })
    }

    /// `source`, a scene of `scene`, scaled up into `between` and
    /// sharpened from it into `target`, both a frame of `frame`; `depth`
    /// cleared to the far end. One submission, charged to the tail's row
    /// of the GPU timers as the linear scale-up is.
    #[allow(clippy::too_many_arguments)] // the two passes' views and sizes
    fn draw(
        &self,
        gpu: &super::Gpu,
        source: &wgpu::TextureView,
        scene: (u32, u32),
        between: &wgpu::TextureView,
        target: &wgpu::TextureView,
        depth: &wgpu::TextureView,
        frame: (u32, u32),
    ) {
        let constants = fsr_constants(scene, frame, fsr_sharpness());
        let mut bytes = [0_u8; FSR_BLOCK as usize];
        for (chunk, value) in bytes.chunks_exact_mut(4).zip(constants) {
            chunk.copy_from_slice(&value.to_le_bytes());
        }
        gpu.queue.write_buffer(&self.block, 0, &bytes);
        let easu = self.group(&gpu.device, source);
        let rcas = self.group(&gpu.device, between);
        let mut encoder = gpu
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("fsr") });
        gpu.timer.open(&mut encoder, gpu_timer::Part::Post);
        if let Some(one) = &self.one {
            // `FORM_LEVER`: one pass, the scene into the frame.
            let pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("fsr one pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: target,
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
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
            });
            let mut pass = crate::hardware::pass_census::Pass::new(pass, "scene_scale draw pass");
            pass.set_pipeline(one);
            pass.set_bind_group(0, &easu, &[]);
            pass.draw(0..3, 0..1);
            drop(pass);
            gpu.timer.close(&mut encoder);
            gpu.queue.submit([encoder.finish()]);
            return;
        }
        {
            let pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("fsr easu"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: between,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
            });
            let mut pass = crate::hardware::pass_census::Pass::new(pass, "scene_scale draw pass");
            pass.set_pipeline(&self.easu);
            pass.set_bind_group(0, &easu, &[]);
            pass.draw(0..3, 0..1);
        }
        {
            let pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("fsr rcas"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: target,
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
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
            });
            let mut pass = crate::hardware::pass_census::Pass::new(pass, "scene_scale draw pass");
            pass.set_pipeline(&self.rcas);
            pass.set_bind_group(0, &rcas, &[]);
            pass.draw(0..3, 0..1);
        }
        gpu.timer.close(&mut encoder);
        gpu.queue.submit([encoder.finish()]);
    }
}

/// **What is drawn at the scene's size, kept for every scale it steps to.**
/// A step of the render scale that follows the GPU (`scale_dynamic`) made
/// the scene's surfaces, the bloom's, the SMAA's and the smoke's again inside
/// one flown frame: 25 to 80 ms on the owner's phone at each step. They are
/// made for every scale the rule can choose when the first is
/// ([`super::Hardware::scale_sizes`]), and a step takes the ones that are there.
pub(super) struct Kept<T> {
    /// The ones in use.
    pub now: Option<T>,
    others: Vec<((u32, u32), T)>,
    size: (u32, u32),
}

impl<T> Default for Kept<T> {
    fn default() -> Self {
        Self {
            now: None,
            others: Vec::new(),
            size: (0, 0),
        }
    }
}

impl<T> Kept<T> {
    /// The ones for `size` put in [`Self::now`], made where there are none,
    /// with those for each of `all` beside them; those for a size outside
    /// `all` are let go. `true` where the ones in use changed.
    pub fn take(
        &mut self,
        what: &str,
        size: (u32, u32),
        all: &[(u32, u32)],
        make: impl Fn((u32, u32)) -> T,
    ) -> bool {
        let have = |kept: &Self, wanted| {
            kept.size == wanted || kept.others.iter().any(|(other, _)| *other == wanted)
        };
        let same = self.now.is_some() && self.size == size;
        if same && all.iter().all(|other| have(self, *other)) {
            return false;
        }
        let started = std::time::Instant::now();
        if let Some(old) = self.now.take() {
            self.others.push((self.size, old));
        }
        self.others
            .retain(|(kept, _)| *kept == size || all.contains(kept));
        let found = self.others.iter().position(|(kept, _)| *kept == size);
        let mut made = usize::from(found.is_none());
        self.now = Some(match found {
            Some(at) => self.others.swap_remove(at).1,
            None => make(size),
        });
        self.size = size;
        for &other in all {
            if other != size && !self.others.iter().any(|(kept, _)| *kept == other) {
                self.others.push((other, make(other)));
                made += 1;
            }
        }
        if made > 0 && !all.is_empty() {
            println!(
                "renderer: {what} made for {made} scales in {:.1} ms ({}x{} in use)",
                started.elapsed().as_secs_f64() * 1000.0,
                size.0,
                size.1
            );
        }
        !same
    }

    /// The ones not in use let go.
    pub fn forget(&mut self) {
        self.others.clear();
    }

    /// Everything let go.
    pub fn clear(&mut self) {
        self.others.clear();
        self.now = None;
        self.size = (0, 0);
    }
}

impl Hardware {
    /// **The frame's own size**, whatever the scene's: what the HUD, its
    /// panes and the menus draw at. [`Hardware::size`] is the scene's while
    /// a scaled scene is open, and this one's otherwise. The frame's tail
    /// has it from `Device::finish_scene`; this is the tests'.
    #[cfg(test)]
    #[must_use]
    pub fn output_size(&self) -> (u32, u32) {
        match &self.scene_scale.set.now {
            Some(set) if self.scene_scale.open => (set.width, set.height),
            _ => (self.width, self.height),
        }
    }

    /// The two sets change places.
    fn swap_scene_set(&mut self) {
        let Some(set) = &mut self.scene_scale.set.now else {
            return;
        };
        std::mem::swap(&mut self.frames, &mut set.frames);
        std::mem::swap(&mut self.depth, &mut set.depth);
        std::mem::swap(&mut self.width, &mut set.width);
        std::mem::swap(&mut self.height, &mut set.height);
    }

    /// **A scene left open is put away, nothing drawn**: the frame's own
    /// set back in its place. What a resize and a frame begun over an
    /// unfinished one want.
    pub(super) fn drop_scaled_scene(&mut self) {
        if self.scene_scale.open {
            self.swap_scene_set();
            self.scene_scale.open = false;
        }
    }

    /// **The frame's scene at `percent`** of the frame's size (held inside
    /// [`RANGE`]): the scene's set put in the device's place, made, or made
    /// again when the frame's size or the share changed, and the frame
    /// started over in it as `begin_frame` starts one (its first pass
    /// clears, in the scene's whole viewport). Asked once a frame, after
    /// `begin_frame` and after anything captured from the frame's own set
    /// (`Device::capture_feed`), before the scene's first draw: what was
    /// recorded and not yet drawn is dropped. `true` where a smaller scene
    /// is now open; the whole asked for lets the set go and opens nothing,
    /// and a frame that never asks (the shell's, the title's, a headset's)
    /// draws at its own size. `filter` is how the scene is scaled up when
    /// it ends.
    pub fn open_scaled_scene(&mut self, percent: u8, filter: Filter) -> bool {
        if !self.begun || self.scene_scale.open {
            return false;
        }
        let percent = percent.clamp(RANGE.0, RANGE.1);
        let frame = (self.width, self.height);
        let scene = scaled(frame, percent);
        if scene == frame {
            // At the whole again: the rule's scales stay made, a page's go.
            if self.scale_dynamic.sizes.is_empty() {
                self.scene_scale.set.clear();
            }
            self.scene_scale.said = None;
            return false;
        }
        self.take_scene_set(scene, frame);
        let said = Said {
            scene,
            frame,
            filter,
        };
        if self.scene_scale.said != Some(said) {
            self.scene_scale.said = Some(said);
            println!(
                "renderer: the scene draws at {}x{} for a {}x{} frame (render scale {percent}%), scaled up by {}; the HUD, its panes and the menus at the frame's size",
                scene.0,
                scene.1,
                frame.0,
                frame.1,
                match filter {
                    Filter::Linear => "the linear filter".to_owned(),
                    Filter::Fsr => format!("FSR (sharpness {} stops)", fsr_sharpness()),
                }
            );
        }
        self.scene_scale.filter = filter;
        self.swap_scene_set();
        self.scene_scale.open = true;
        self.frames.current = 0;
        self.passes = 0;
        self.pass.restart();
        self.begin_viewport(Viewport::frame(self.width, self.height));
        true
    }

    /// The scene's set for `scene`, with one for every scale the rule can
    /// step to (never the frame's own size, which draws in its own).
    fn take_scene_set(&mut self, scene: (u32, u32), frame: (u32, u32)) {
        let all: Vec<_> = self
            .scale_dynamic
            .sizes
            .iter()
            .copied()
            .filter(|size| *size != frame)
            .collect();
        let gpu = &self.gpu;
        self.scene_scale
            .set
            .take("the scene's surfaces", scene, &all, |(width, height)| Set {
                width,
                height,
                depth: gpu.create_depth(width, height),
                frames: Self::frames_of(gpu, width, height),
            });
    }

    /// Whether surfaces are kept for the scales a flight could step to.
    pub(super) fn scales_kept(&self) -> bool {
        !self.scale_dynamic.sizes.is_empty()
    }

    /// **The sizes the rule can step to**, the frame's among them: made
    /// ready before the flight needs them. `percents` empty, the rule is
    /// off and what was kept for it goes.
    pub(super) fn keep_scales(&mut self, percents: &[u8]) {
        let frame = (self.width, self.height);
        self.scale_dynamic.sizes = percents.iter().map(|p| scaled(frame, *p)).collect();
        if percents.is_empty() {
            self.scene_scale.set.forget();
            self.bloom.forget_scales();
            self.smaa.forget_scales();
            return;
        }
        if let Some(least) = self.scale_dynamic.sizes.last().copied()
            && least != frame
        {
            self.take_scene_set(least, frame);
        }
    }

    /// **The scaled scene ends**: what is recorded goes to its frame, the
    /// frame's own set comes back, and the scene is scaled up into it, its
    /// depth cleared; the next pass loads it, in the whole frame's
    /// viewport. The frame's size, or `None` where no scaled scene was
    /// open.
    pub(super) fn finish_scaled_scene(&mut self) -> Option<(u32, u32)> {
        if !self.scene_scale.open {
            return None;
        }
        // A pass holds its viewport's command alone until something is
        // drawn; a frame with nothing submitted still clears.
        if self.begun && (self.passes == 0 || self.pass.commands.len() > 1) {
            self.encode_pass();
        }
        let from = self.frames.current;
        self.swap_scene_set();
        self.scene_scale.open = false;
        match self.scene_scale.filter {
            Filter::Linear => {
                if self.scene_scale.pass.is_none() {
                    self.scene_scale.pass = Some(Pass::new(&self.gpu.device));
                }
                if let (Some(set), Some(pass)) = (&self.scene_scale.set.now, &self.scene_scale.pass)
                {
                    pass.draw(
                        &self.gpu,
                        &self.frames.views[0],
                        &self.depth,
                        &set.frames.views[from],
                    );
                }
            }
            // EASU into the frame's second texture, RCAS from it into the
            // first, which is then the frame as it stands.
            Filter::Fsr => {
                if self.scene_scale.fsr.is_none() {
                    self.scene_scale.fsr = Some(FsrPasses::new(&self.gpu.device));
                }
                if let (Some(set), Some(fsr)) = (&self.scene_scale.set.now, &self.scene_scale.fsr) {
                    fsr.draw(
                        &self.gpu,
                        &set.frames.views[from],
                        (set.width, set.height),
                        &self.frames.views[1],
                        &self.frames.views[0],
                        &self.depth,
                        (self.width, self.height),
                    );
                }
            }
        }
        self.frames.current = 0;
        if self.begun {
            self.passes += 1;
            self.pass.restart();
            self.begin_viewport(Viewport::frame(self.width, self.height));
        }
        Some((self.width, self.height))
    }
}

#[cfg(test)]
pub(super) mod tests {
    /// **A step makes nothing**: what is drawn at each scale is made with
    /// the first, a step takes the ones there, and those for a frame no
    /// longer drawn go.
    #[test]
    fn a_step_takes_what_was_made_with_the_first() {
        use super::Kept;
        let made = std::cell::RefCell::new(Vec::new());
        let make = |size| {
            made.borrow_mut().push(size);
            size
        };
        let all = [(100, 50), (90, 45), (80, 40)];
        let mut kept = Kept::default();
        assert!(kept.take("test", (100, 50), &[], make));
        assert_eq!(made.borrow().len(), 1);
        // The rule comes on: the rest are made, the ones in use stay.
        assert!(!kept.take("test", (100, 50), &all, make));
        assert_eq!(made.borrow().len(), 3);
        for size in [(90, 45), (80, 40), (90, 45), (100, 50)] {
            assert!(kept.take("test", size, &all, make));
            assert_eq!(kept.now, Some(size));
        }
        assert!(!kept.take("test", (100, 50), &all, make));
        assert_eq!(made.borrow().len(), 3, "no step made any");
        // Another frame size: all of its own, none of the old.
        let next = [(200, 100), (180, 90)];
        assert!(kept.take("test", (180, 90), &next, make));
        assert_eq!((made.borrow().len(), kept.others.len()), (5, 1));
        kept.forget();
        assert_eq!((kept.now, kept.others.len()), (Some((180, 90)), 0));
    }

    use super::{
        FSR_SHARPNESS_DEFAULT, FSR_SOURCE, Filter, RANGE, SOURCE, fsr_constants, fsr_sharpness_of,
        scaled,
    };

    /// The share of each side, rounded; the whole is the frame; the range
    /// holds a share outside it.
    #[test]
    fn a_share_of_a_frame_is_each_sides_share_rounded() {
        assert_eq!(scaled((1920, 1080), 100), (1920, 1080));
        assert_eq!(scaled((1920, 1080), 50), (960, 540));
        assert_eq!(scaled((1920, 1080), 67), (1286, 724));
        assert_eq!(scaled((1920, 1080), 80), (1536, 864));
        assert_eq!(scaled((5120, 1440), 75), (3840, 1080));
        // Held inside the range, and never nothing.
        assert_eq!(scaled((1920, 1080), 10), scaled((1920, 1080), RANGE.0));
        assert_eq!(scaled((1920, 1080), 200), (1920, 1080));
        assert_eq!(scaled((1, 1), 50), (1, 1));
        assert_eq!(scaled((0, 0), 50), (1, 1));
    }

    /// The shader is valid WGSL with the two entries the pipeline names: a
    /// shader the device refuses draws nothing, and a test without a GPU
    /// would not see it.
    pub(crate) fn the_scale_up_shader_validates() {
        let module = wgpu::naga::front::wgsl::parse_str(SOURCE).expect("scene_scale.wgsl parses");
        wgpu::naga::valid::Validator::new(
            wgpu::naga::valid::ValidationFlags::all(),
            wgpu::naga::valid::Capabilities::all(),
        )
        .validate(&module)
        .expect("scene_scale.wgsl validates");
        let entries: Vec<&str> = module
            .entry_points
            .iter()
            .map(|e| e.name.as_str())
            .collect();
        assert!(entries.contains(&"vs_fullscreen"), "{entries:?}");
        assert!(entries.contains(&"fs_scale"), "{entries:?}");
    }

    /// FSR's shader is valid WGSL with the entries its pipelines name, with
    /// no device (a shader the device refuses draws nothing).
    pub(crate) fn the_fsr_shader_validates() {
        let module = wgpu::naga::front::wgsl::parse_str(FSR_SOURCE).expect("fsr.wgsl parses");
        wgpu::naga::valid::Validator::new(
            wgpu::naga::valid::ValidationFlags::all(),
            wgpu::naga::valid::Capabilities::all(),
        )
        .validate(&module)
        .expect("fsr.wgsl validates");
        let entries: Vec<&str> = module
            .entry_points
            .iter()
            .map(|e| e.name.as_str())
            .collect();
        for entry in ["vs_fullscreen", "fs_easu", "fs_rcas"] {
            assert!(entries.contains(&entry), "{entry} in {entries:?}");
        }
        // AMD's notice travels with the port.
        assert!(FSR_SOURCE.contains("Copyright (c) 2021 Advanced Micro Devices, Inc."));
    }

    /// **`MERCS_FSR_FORM`** reads its two words (anything else is FSR's two
    /// passes), and the sharp pass's text validates with `fs_sharp` in it.
    pub(crate) fn the_one_pass_forms_read_and_validate() {
        use super::{FsrForm, SHARP_ENTRY, fsr_form_of};
        // Unset: FSR's two passes on Windows and Linux, `one` on Android
        // and macOS.
        let unset = if cfg!(any(target_os = "android", target_os = "macos")) {
            FsrForm::One
        } else {
            FsrForm::Two
        };
        assert_eq!(fsr_form_of(None), unset);
        assert_eq!(fsr_form_of(Some("two")), FsrForm::Two);
        assert_eq!(fsr_form_of(Some(" EASU ")), FsrForm::Easu);
        assert_eq!(fsr_form_of(Some("sharp")), FsrForm::Sharp);
        assert_eq!(fsr_form_of(Some("fsr")), FsrForm::Two);
        let source = format!("{FSR_SOURCE}{SHARP_ENTRY}");
        let module = wgpu::naga::front::wgsl::parse_str(&source).expect("parses");
        wgpu::naga::valid::Validator::new(
            wgpu::naga::valid::ValidationFlags::all(),
            wgpu::naga::valid::Capabilities::all(),
        )
        .validate(&module)
        .expect("validates");
        assert!(module.entry_points.iter().any(|e| e.name == "fs_sharp"));
        assert_eq!(fsr_form_of(Some("one")), FsrForm::One);
        let source = format!("{FSR_SOURCE}{}", super::ONE_ENTRY);
        let module = wgpu::naga::front::wgsl::parse_str(&source).expect("parses");
        wgpu::naga::valid::Validator::new(
            wgpu::naga::valid::ValidationFlags::all(),
            wgpu::naga::valid::Capabilities::all(),
        )
        .validate(&module)
        .expect("validates");
        assert!(module.entry_points.iter().any(|e| e.name == "fs_one"));
        assert!(source.contains("Copyright (c) 2021 atyuwen."));
    }

    /// **FSR's constants are `FsrEasuCon`'s and `FsrRcasCon`'s**, for a
    /// 1286 by 724 scene in a 1920 by 1080 frame: the frame's pixel to the
    /// scene's, the scene's texel, the four gathers' centres, and the
    /// sharpness as a linear factor (0 stops is 1, one stop a half).
    #[test]
    fn the_fsr_constants_are_the_headers() {
        let c = fsr_constants((1286, 724), (1920, 1080), 1.0);
        let (iw, ih, ow, oh) = (1286.0_f32, 724.0_f32, 1920.0_f32, 1080.0_f32);
        let want = [
            iw / ow,
            ih / oh,
            0.5 * iw / ow - 0.5,
            0.5 * ih / oh - 0.5,
            1.0 / iw,
            1.0 / ih,
            1.0 / iw,
            -1.0 / ih,
            -1.0 / iw,
            2.0 / ih,
            1.0 / iw,
            2.0 / ih,
            0.0,
            4.0 / ih,
            0.0,
            0.0,
            0.5,
            0.0,
            0.0,
            0.0,
        ];
        assert_eq!(c, want);
        assert_eq!(fsr_constants((960, 540), (1920, 1080), 0.0)[16], 1.0);
        // The frame's first pixel's centre is a quarter of a texel into
        // the scene at half scale: 0.5 * 0.5 - 0.5.
        assert_eq!(fsr_constants((960, 540), (1920, 1080), 0.0)[2], -0.25);
        // Sizes of nothing divide by one.
        assert!(
            fsr_constants((0, 0), (0, 0), 0.0)
                .iter()
                .all(|v| v.is_finite())
        );
    }

    /// The sharpening's lever: stops, held inside 0 to 2; anything else is
    /// the default.
    #[test]
    fn the_fsr_sharpness_lever_is_stops_held_in_its_range() {
        assert_eq!(fsr_sharpness_of(None), FSR_SHARPNESS_DEFAULT);
        assert_eq!(fsr_sharpness_of(Some(" 0.5 ")), 0.5);
        assert_eq!(fsr_sharpness_of(Some("0")), 0.0);
        assert_eq!(fsr_sharpness_of(Some("9")), 2.0);
        assert_eq!(fsr_sharpness_of(Some("-1")), 0.0);
        assert_eq!(fsr_sharpness_of(Some("sharp")), FSR_SHARPNESS_DEFAULT);
        assert_eq!(fsr_sharpness_of(Some("NaN")), FSR_SHARPNESS_DEFAULT);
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

    /// **A scene asked for at half is drawn at half and reaches the frame
    /// whole**, on a device: the scene's size while it is open, the frame's
    /// after; the scene's clear over every pixel of the frame (the frame's
    /// own textures were never cleared, so only the scale-up put it there);
    /// a layer the frame's size laid after it, a texel of it outside the
    /// scene's size. Then the frames that leave the scale alone: one that
    /// asks for the whole, one that does not ask, and one that asks and
    /// never ends its scene, which `present` ends; a picture larger than
    /// the scene captured before the asking; a resize with a scene open.
    /// Needs an adapter, so ignored by default.
    #[test]
    #[ignore = "needs a GPU or a fallback adapter"]
    fn a_scaled_scene_is_drawn_smaller_and_reaches_the_frame_whole() {
        use crate::hardware::Hardware;
        use mercs_render::device::Device;
        use mercs_render::raster::Framebuffer;
        let _watch = watchdog("the scaled scene's GPU test");
        const FRAME: (u32, u32) = (64, 32);
        let scene_colour = [200, 100, 50, 255];
        let mut device = Hardware::headless(FRAME.0, FRAME.1).expect("an adapter");

        assert!(
            !device.open_scaled_scene(50, Filter::Linear),
            "no frame is begun"
        );
        assert_eq!(device.begin_frame(scene_colour), Ok(true));
        assert!(device.open_scaled_scene(50, Filter::Linear));
        assert!(
            !device.open_scaled_scene(75, Filter::Linear),
            "a frame's scene opens once"
        );
        assert_eq!(device.size(), (32, 16), "the scene's size while it is open");
        assert_eq!(device.output_size(), FRAME);
        assert_eq!(device.finish_scene(), Some(FRAME));
        assert_eq!(device.size(), FRAME, "the frame's size after the scene");
        assert_eq!(device.finish_scene(), None, "a scene ends once");
        // A layer the frame's size, one opaque texel in its last corner.
        let mut layer = Framebuffer::new(FRAME.0, FRAME.1);
        layer.colour.fill([0, 0, 0, 0]);
        let last = layer.colour.len() - 1;
        layer.colour[last] = [10, 250, 20, 255];
        device.overlay(&layer);
        device.present().expect("presented");
        let back = device.read_back().expect("a read-back");
        assert_eq!((back.width, back.height), FRAME);
        for (i, texel) in back.colour.iter().enumerate() {
            let want = if i == last {
                [10, 250, 20, 255]
            } else {
                scene_colour
            };
            assert_eq!(*texel, want, "texel {i}");
        }

        // The whole asked for: no scene apart, and the frame's own clear.
        assert_eq!(device.begin_frame([1, 2, 3, 255]), Ok(true));
        assert!(!device.open_scaled_scene(100, Filter::Linear));
        assert_eq!(device.size(), FRAME);
        assert_eq!(device.finish_scene(), None);
        device.present().expect("presented");
        let back = device.read_back().expect("a read-back");
        assert!(back.colour.iter().all(|t| *t == [1, 2, 3, 255]));

        // A frame that does not ask draws at the frame's size, though the
        // one before it did.
        assert_eq!(device.begin_frame([9, 9, 9, 255]), Ok(true));
        assert!(device.open_scaled_scene(50, Filter::Linear));
        device.present().expect("presented");
        assert_eq!(device.begin_frame([4, 5, 6, 255]), Ok(true));
        assert_eq!(device.size(), FRAME, "nobody asked for this frame");
        device.present().expect("presented");
        let back = device.read_back().expect("a read-back");
        assert!(back.colour.iter().all(|t| *t == [4, 5, 6, 255]));

        // A scene nobody ended is ended by the present.
        assert_eq!(device.begin_frame([70, 80, 90, 255]), Ok(true));
        assert!(device.open_scaled_scene(75, Filter::Linear));
        assert_eq!(device.size(), (48, 24));
        device.present().expect("presented");
        assert_eq!(device.size(), FRAME);
        let back = device.read_back().expect("a read-back");
        assert_eq!((back.width, back.height), FRAME);
        assert!(back.colour.iter().all(|t| *t == [70, 80, 90, 255]));

        // A picture larger than the scene, captured from the frame's own
        // size before the scene is asked for; the scene then starts over
        // and clears.
        assert_eq!(device.begin_frame([30, 40, 50, 255]), Ok(true));
        assert!(
            device.capture_feed(mercs_render::overlay::Rect::new(0, 0, 40, 20)),
            "40 by 20 fits the frame, not the scene's 32 by 16"
        );
        assert!(device.open_scaled_scene(50, Filter::Linear));
        assert_eq!(device.finish_scene(), Some(FRAME));
        device.present().expect("presented");
        let back = device.read_back().expect("a read-back");
        assert!(back.colour.iter().all(|t| *t == [30, 40, 50, 255]));

        // A resize with a scene open puts the scene away first.
        assert_eq!(device.begin_frame([0, 0, 0, 255]), Ok(true));
        assert!(device.open_scaled_scene(50, Filter::Linear));
        device.resize_frame(40, 20);
        assert_eq!(device.size(), (40, 20));
        assert_eq!(device.output_size(), (40, 20));
    }

    /// **FSR on a device**: a flat scene at half comes through flat, to
    /// within a level; and a hard edge, black beside white, comes through
    /// nearer to black and white than the linear filter leaves it, with
    /// the flat ground either side of it untouched. The edge is laid into
    /// the open scene as a layer the scene's size. Needs an adapter, so
    /// ignored by default.
    #[test]
    #[ignore = "needs a GPU or a fallback adapter"]
    fn fsr_keeps_a_flat_scene_flat_and_an_edge_tighter_than_linear() {
        use crate::hardware::Hardware;
        use mercs_render::device::Device;
        use mercs_render::raster::Framebuffer;
        let _watch = watchdog("FSR's GPU test");
        const FRAME: (u32, u32) = (64, 32);
        let mut device = Hardware::headless(FRAME.0, FRAME.1).expect("an adapter");

        let flat = [200, 100, 50, 255];
        assert_eq!(device.begin_frame(flat), Ok(true));
        assert!(device.open_scaled_scene(50, Filter::Fsr));
        assert_eq!(device.finish_scene(), Some(FRAME));
        device.present().expect("presented");
        let back = device.read_back().expect("a read-back");
        assert_eq!((back.width, back.height), FRAME);
        for (i, texel) in back.colour.iter().enumerate() {
            for (got, want) in texel.iter().zip(flat) {
                assert!(got.abs_diff(want) <= 1, "texel {i}: {texel:?}");
            }
        }

        // The scene's left half black, its right half white.
        let mut edge = |filter: Filter| -> Vec<u8> {
            assert_eq!(device.begin_frame([0, 0, 0, 255]), Ok(true));
            assert!(device.open_scaled_scene(50, filter));
            device.frame_boundary();
            let (w, h) = device.size();
            let mut layer = Framebuffer::new(w, h);
            for (i, texel) in layer.colour.iter_mut().enumerate() {
                let white = i as u32 % w >= w / 2;
                *texel = if white {
                    [255, 255, 255, 255]
                } else {
                    [0, 0, 0, 255]
                };
            }
            device.overlay(&layer);
            assert_eq!(device.finish_scene(), Some(FRAME));
            device.present().expect("presented");
            let back = device.read_back().expect("a read-back");
            // The middle row's red.
            let row = (FRAME.1 / 2 * FRAME.0) as usize;
            back.colour[row..row + FRAME.0 as usize]
                .iter()
                .map(|t| t[0])
                .collect()
        };
        let linear = edge(Filter::Linear);
        let fsr = edge(Filter::Fsr);
        // How far the row stands from black and white, summed.
        let off = |row: &[u8]| -> u32 { row.iter().map(|v| u32::from(*v.min(&(255 - v)))).sum() };
        assert_eq!(&linear[30..34], &[0, 64, 191, 255], "the linear edge");
        assert!(
            off(&fsr) < off(&linear),
            "FSR's edge {:?} against the linear {:?}",
            &fsr[28..36],
            &linear[28..36]
        );
        for row in [&linear, &fsr] {
            assert!(row[..28].iter().all(|v| *v == 0), "{row:?}");
            assert!(row[36..].iter().all(|v| *v == 255), "{row:?}");
        }
    }
}
