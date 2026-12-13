//! **The window as a mirror** (V3 of
//! [the Enhanced world and VR plan](../../../../docs/PLAN_ENHANCED_WORLD_AND_VR.md)).
//!
//! A frame the size of the window reaches it texel for texel, through the
//! tail's blit, as ever. A frame of another size, the headset's two eyes
//! side by side while a VR session runs, is scaled to fit the window whole,
//! its aspect kept and the rest of the window black, by this pass:
//! [`crate::hardware::Hardware::present`] picks it when the sizes differ, so
//! a frame the window's size never reaches it.
//!
//! **One eye instead** (`MERCS_VR_MIRROR=left` or `right`, for a recorded
//! flight): that eye fills the window, cropped to the window's shape about
//! the point the eye looks straight ahead at, at the eye's own resolution.
//! The same pass draws it, the whole frame placed so that only the crop
//! lands in the window ([`placed`]); a headset's menu maps the pointer back
//! through the same placing.

use crate::hardware::pipeline_cache::CachedPipelines as _;
use std::cell::Cell;
use std::num::NonZeroU64;

use mercs_render::overlay::Rect;

/// Which of the headset's eyes the window shows: `left`, `right`, or
/// `both` (unset), the two side by side fitted, as ever.
pub const EYE_ENV: &str = "MERCS_VR_MIRROR";

/// **The eye the window mirrors**, by [`EYE_ENV`]: its index (0 the left),
/// or `None` for both. Read once; anything else is said and taken as both.
#[must_use]
pub fn mirrored_eye() -> Option<usize> {
    static EYE: std::sync::OnceLock<Option<usize>> = std::sync::OnceLock::new();
    *EYE.get_or_init(|| {
        let value = std::env::var(EYE_ENV).ok()?.trim().to_ascii_lowercase();
        let eye = match value.as_str() {
            "left" => Some(0),
            "right" => Some(1),
            "" | "both" => None,
            other => {
                eprintln!("{EYE_ENV} is {other:?}, not left, right or both; both eyes");
                None
            }
        };
        if let Some(eye) = eye {
            println!(
                "vr: the window mirrors the {} eye alone, cropped to the window ({EYE_ENV}={value})",
                ["left", "right"][eye]
            );
        }
        eye
    })
}

/// **One eye of a frame**, as the window shows it under [`EYE_ENV`]: the
/// frame's size, the eye's rectangle and, in the frame's pixels, the point
/// it looks straight ahead at.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Eye {
    pub frame: (u32, u32),
    pub rect: [f32; 4],
    pub ahead: [f32; 2],
}

impl Eye {
    /// The eye drawn into `rect` of a frame of `frame` size through a field
    /// of `tangents`, `[left, right, down, up]` as `views::Tangents` holds
    /// them (left and down negative): its straight-ahead point is where the
    /// tangents are 0. (Plain numbers: the shell examples take this module
    /// without `views`.)
    #[must_use]
    pub fn of(frame: (u32, u32), rect: Rect, tangents: [f32; 4]) -> Self {
        let [left, right, bottom, top] = tangents;
        let (x, y) = (rect.x as f32, rect.y as f32);
        let (w, h) = (rect.width as f32, rect.height as f32);
        // The image's rows run down from the field's top.
        let across = -left / (right - left);
        let down = top / (top - bottom);
        Self {
            frame,
            rect: [x, y, w, h],
            ahead: [
                x + w * if across.is_finite() { across } else { 0.5 },
                y + h * if down.is_finite() { down } else { 0.5 },
            ],
        }
    }
}

thread_local! {
    /// The eye the window shows this frame, or `None` for the whole frame.
    /// On the main thread, where the frame is drawn and the pointer read.
    static SHOWN: Cell<Option<Eye>> = const { Cell::new(None) };
}

/// **The eye the window shows from this frame on**, or `None` for the
/// whole frame fitted.
pub fn show_eye(eye: Option<Eye>) {
    SHOWN.with(|shown| shown.set(eye));
}

/// **Where a frame of `source` size sits in a window of `target` size**,
/// `[x, y, width, height]` in the window's pixels: [`fill`]ed with the
/// eye [`show_eye`] named when the frame is that eye's, [`fit`]ted
/// otherwise.
#[must_use]
pub fn placed(source: (u32, u32), target: (u32, u32)) -> [f32; 4] {
    match SHOWN.with(Cell::get) {
        Some(eye) if eye.frame == source => fill(source, &eye, target),
        _ => fit(source, target),
    }
}

/// **A frame of `source` size placed so that `eye` fills a window of
/// `target` size**: the largest rectangle of the window's shape inside the
/// eye, centred on its straight-ahead point and moved in where that would
/// leave the eye, scaled to the window. `[x, y, width, height]` of the
/// whole frame in the window's pixels, most of it outside the window.
#[must_use]
pub fn fill(source: (u32, u32), eye: &Eye, target: (u32, u32)) -> [f32; 4] {
    let (tw, th) = (target.0.max(1) as f32, target.1.max(1) as f32);
    let [ex, ey, ew, eh] = eye.rect;
    let (ew, eh) = (ew.max(1.0), eh.max(1.0));
    let width = ew.min(eh * tw / th);
    let height = width * th / tw;
    let left = (eye.ahead[0] - 0.5 * width).clamp(ex, ex + ew - width);
    let top = (eye.ahead[1] - 0.5 * height).clamp(ey, ey + eh - height);
    let scale = tw / width;
    [
        -left * scale,
        -top * scale,
        source.0.max(1) as f32 * scale,
        source.1.max(1) as f32 * scale,
    ]
}

/// The fit's uniform: the frame's corner and size in the window, pixels.
const FIT_BYTES: u64 = 16;

/// The mirror's pipeline for one surface format, its sampler and its fit.
pub struct Mirror {
    format: wgpu::TextureFormat,
    layout: wgpu::BindGroupLayout,
    pipeline: wgpu::RenderPipeline,
    sampler: wgpu::Sampler,
    fit: wgpu::Buffer,
}

impl Mirror {
    /// The pass for a surface of `format`.
    #[must_use]
    pub fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Self {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("mirror"),
            source: wgpu::ShaderSource::Wgsl(include_str!("mirror.wgsl").into()),
        });
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("mirror"),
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
                        min_binding_size: NonZeroU64::new(FIT_BYTES),
                    },
                    count: None,
                },
            ],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("mirror"),
            bind_group_layouts: &[&layout],
            push_constant_ranges: &[],
        });
        let pipeline = device.render_pipeline_cached(&wgpu::RenderPipelineDescriptor {
            label: Some("mirror"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_fullscreen"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                buffers: &[],
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_mirror"),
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
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("mirror"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..wgpu::SamplerDescriptor::default()
        });
        let fit = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("mirror fit"),
            size: FIT_BYTES,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Self {
            format,
            layout,
            pipeline,
            sampler,
            fit,
        }
    }

    /// The surface format it draws into.
    #[must_use]
    pub fn format(&self) -> wgpu::TextureFormat {
        self.format
    }

    /// Draw `source`, a frame of `source_size`, into `target`, a window of
    /// `target_size`, [`placed`]: recorded and submitted on `queue`.
    #[allow(clippy::too_many_arguments)] // the GPU timers' row (N08) made it eight
    pub fn draw(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        timer: &super::gpu_timer::GpuTimer,
        target: &wgpu::TextureView,
        target_size: (u32, u32),
        source: &wgpu::TextureView,
        source_size: (u32, u32),
    ) {
        let [x, y, w, h] = placed(source_size, target_size);
        let mut bytes = [0_u8; FIT_BYTES as usize];
        for (chunk, value) in bytes.chunks_exact_mut(4).zip([x, y, w, h]) {
            chunk.copy_from_slice(&value.to_le_bytes());
        }
        queue.write_buffer(&self.fit, 0, &bytes);
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("mirror"),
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
                    resource: self.fit.as_entire_binding(),
                },
            ],
        });
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("mirror"),
        });
        timer.open(&mut encoder, super::gpu_timer::Part::Window);
        {
            let pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("mirror"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: target,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                ..wgpu::RenderPassDescriptor::default()
            });
            let mut pass = crate::hardware::pass_census::Pass::new(pass, "mirror draw pass");
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, &group, &[]);
            pass.draw(0..3, 0..1);
        }
        timer.close(&mut encoder);
        queue.submit([encoder.finish()]);
    }
}

/// **Where a frame of `source` size sits in a window of `target` size**:
/// scaled to fit whole with its aspect kept, centred. `[x, y, width,
/// height]` in the window's pixels.
#[must_use]
pub fn fit(source: (u32, u32), target: (u32, u32)) -> [f32; 4] {
    let (sw, sh) = (source.0.max(1) as f32, source.1.max(1) as f32);
    let (tw, th) = (target.0.max(1) as f32, target.1.max(1) as f32);
    let scale = (tw / sw).min(th / sh);
    let (w, h) = (sw * scale, sh * scale);
    [0.5 * (tw - w), 0.5 * (th - h), w, h]
}

#[cfg(test)]
mod tests {
    use super::{Mirror, fit};

    /// **A GPU test that hangs is aborted** after two minutes rather than
    /// left holding the GPU (`hardware::world`'s tests).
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

    /// **The mirror draws a frame fitted into a window of another size**: a
    /// 4x2 frame, its left half red and its right blue, into an 8x8 window,
    /// is an 8x4 band across the middle with black above and below, red at
    /// its left end and blue at its right.
    #[test]
    fn a_frame_is_drawn_fitted_into_the_window() {
        let _watchdog = watchdog("a_frame_is_drawn_fitted_into_the_window");
        let Ok(hardware) = crate::hardware::Hardware::headless(8, 8) else {
            eprintln!("no hardware device; skipped");
            return;
        };
        let (device, queue) = (hardware.gpu_device(), hardware.gpu_queue());
        let format = wgpu::TextureFormat::Rgba8Unorm;
        let texture = |width, height, usage| {
            device.create_texture(&wgpu::TextureDescriptor {
                label: None,
                size: wgpu::Extent3d {
                    width,
                    height,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage,
                view_formats: &[],
            })
        };
        let source = texture(
            4,
            2,
            wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        );
        let (red, blue) = ([220_u8, 30, 20, 255], [20_u8, 40, 230, 255]);
        let texels: Vec<u8> = (0..2)
            .flat_map(|_| [red, red, blue, blue])
            .flatten()
            .collect();
        queue.write_texture(
            source.as_image_copy(),
            &texels,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(16),
                rows_per_image: Some(2),
            },
            wgpu::Extent3d {
                width: 4,
                height: 2,
                depth_or_array_layers: 1,
            },
        );
        let window = texture(
            8,
            8,
            wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        );
        let mirror = Mirror::new(device, format);
        let view = |t: &wgpu::Texture| t.create_view(&wgpu::TextureViewDescriptor::default());
        mirror.draw(
            device,
            queue,
            &super::super::gpu_timer::GpuTimer::off(),
            &view(&window),
            (8, 8),
            &view(&source),
            (4, 2),
        );
        let readback = device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: 256 * 8,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder =
            device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: None });
        encoder.copy_texture_to_buffer(
            window.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &readback,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(256),
                    rows_per_image: Some(8),
                },
            },
            wgpu::Extent3d {
                width: 8,
                height: 8,
                depth_or_array_layers: 1,
            },
        );
        queue.submit([encoder.finish()]);
        super::super::gpu_wait::map_read(device, readback.slice(..), "reading the mirror back")
            .expect("the read-back maps");
        let data = readback.slice(..).get_mapped_range();
        let at = |x: usize, y: usize| {
            let i = y * 256 + x * 4;
            [data[i], data[i + 1], data[i + 2]]
        };
        for x in 0..8 {
            for y in [0, 1, 6, 7] {
                assert_eq!(at(x, y), [0, 0, 0], "the bar at {x},{y}");
            }
        }
        for y in 2..6 {
            assert_eq!(at(0, y), [red[0], red[1], red[2]], "the left end, row {y}");
            assert_eq!(
                at(7, y),
                [blue[0], blue[1], blue[2]],
                "the right end, row {y}"
            );
        }
    }

    /// **One eye fills the window** (`MERCS_VR_MIRROR`): two 2016x2240 eyes
    /// in a 1920x1080 window. A symmetric left eye's whole width spans the
    /// window, cropped top and bottom about its centre; the right eye the
    /// same, the frame moved left by the left eye's width.
    #[test]
    fn one_eye_fills_the_window_about_its_centre() {
        use super::{Eye, fill};
        use mercs_render::overlay::Rect;
        let frame = (4032, 2240);
        let even = [-1.0, 1.0, -1.0, 1.0];
        let left = Eye::of(frame, Rect::new(0, 0, 2016, 2240), even);
        assert_eq!(left.ahead, [1008.0, 1120.0]);
        let [x, y, w, h] = fill(frame, &left, (1920, 1080));
        let scale = 1920.0 / 2016.0;
        assert!(x.abs() < 1e-3, "{x}");
        assert!((y + (1120.0 - 567.0) * scale).abs() < 1e-2, "{y}");
        assert!((w - 3840.0).abs() < 1e-2, "{w}");
        assert!((h - 2240.0 * scale).abs() < 1e-2, "{h}");
        // The window's far edge is the left eye's: the right eye stays out.
        assert!((x + 2016.0 * scale - 1920.0).abs() < 1e-2);
        let right = Eye::of(frame, Rect::new(2016, 0, 2016, 2240), even);
        let [x, ..] = fill(frame, &right, (1920, 1080));
        assert!((x + 1920.0).abs() < 1e-2, "{x}");
    }

    /// **An off-axis eye's crop centres where it looks ahead**, and stays
    /// inside the eye: a field reaching further left than right puts its
    /// straight-ahead point right of the rectangle's middle, so a narrow
    /// window's crop sits right of centre; a wide window's crop, the eye's
    /// whole width, cannot move and starts at the eye's edge.
    #[test]
    fn an_off_axis_eye_is_cropped_about_its_axis_inside_the_eye() {
        use super::{Eye, fill};
        use mercs_render::overlay::Rect;
        let frame = (4032, 2240);
        // Left, right, down, up.
        let tangents = [-1.2, 1.0, -1.1, 0.9];
        let eye = Eye::of(frame, Rect::new(0, 0, 2016, 2240), tangents);
        assert!((eye.ahead[0] - 2016.0 * 1.2 / 2.2).abs() < 1e-2);
        assert!((eye.ahead[1] - 2240.0 * 0.9 / 2.0).abs() < 1e-2);
        // A 1080x1920 window: a 1260x2240 crop, its left edge half a crop
        // left of the axis; the full height, so no room to move up or down.
        let [x, y, ..] = fill(frame, &eye, (1080, 1920));
        let scale = 1080.0 / 1260.0;
        assert!((x + (eye.ahead[0] - 630.0) * scale).abs() < 1e-2, "{x}");
        assert!(y.abs() < 1e-3, "{y}");
        // A 1920x1080 window: the eye's whole width, from its left edge.
        let [x, ..] = fill(frame, &eye, (1920, 1080));
        assert!(x.abs() < 1e-3, "{x}");
    }

    /// **The eye shown places only its own frame**: any other size is
    /// fitted as ever, and clearing it fits the frame again.
    #[test]
    fn the_shown_eye_places_only_its_own_frame() {
        use super::{Eye, fill, placed, show_eye};
        use mercs_render::overlay::Rect;
        let frame = (4032, 2240);
        let eye = Eye::of(frame, Rect::new(0, 0, 2016, 2240), [-1.0, 1.0, -1.0, 1.0]);
        show_eye(Some(eye));
        assert_eq!(placed(frame, (1920, 1080)), fill(frame, &eye, (1920, 1080)));
        assert_eq!(
            placed((960, 600), (1920, 1080)),
            fit((960, 600), (1920, 1080))
        );
        show_eye(None);
        assert_eq!(placed(frame, (1920, 1080)), fit(frame, (1920, 1080)));
    }

    #[test]
    fn a_wide_frame_fits_the_window_with_bars_above_and_below() {
        // Two 2016x2240 eyes side by side in a 1920x1080 window.
        let [x, y, w, h] = fit((4032, 2240), (1920, 1080));
        assert_eq!((x, w), (0.0, 1920.0));
        assert!((h - 1_066.666_7).abs() < 1e-3, "{h}");
        assert!((y - 6.666_65).abs() < 1e-3, "{y}");
        // A tall frame gets bars at the sides; the window's own size fills it.
        let [x, y, w, h] = fit((512, 1024), (1000, 1000));
        assert_eq!((x, y, w, h), (250.0, 0.0, 500.0, 1000.0));
        assert_eq!(fit((800, 600), (800, 600)), [0.0, 0.0, 800.0, 600.0]);
    }
}
