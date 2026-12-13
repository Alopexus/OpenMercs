//! **The smallest Android proof for OpenMercs** (the android lane, phase 3).
//!
//! winit 0.30's NativeActivity entry, a wgpu 26 surface, and frames: a clear
//! whose colour says whether a file pushed into the app's storage was read
//! (green read, red not), with a white triangle in the **top** half, so a
//! screenshot shows whether the device renders upside down (wgpu #10057,
//! Mali on Android 16). The client's own `shell_post.wgsl` is compiled on the
//! device and made into its four pipelines, which takes it through the
//! device's backend (naga's SPIR-V on Vulkan), not only naga's validator.
//! Everything goes to logcat under the tag `mercs-probe`.
//!
//! The adapter's limits and features are logged whole: the port's plan needs
//! the device's sampled textures a stage (the world asks 19), its texture
//! compression (ASTC, ETC2; no BC), and its buffer ceilings.
#![cfg(target_os = "android")]

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;

use winit::application::ApplicationHandler;
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::platform::android::EventLoopBuilderExtAndroid;
use winit::platform::android::activity::AndroidApp;
use winit::window::{Window, WindowId};

/// The client's bloom and display passes, as the client compiles them (no
/// template to expand).
const SHELL_POST: &str = include_str!("../../../../crates/mercs-client/src/hardware/shell_post.wgsl");

/// A triangle in the top half of the frame: NDC y up, so it is drawn near
/// the top of the screen unless the device flips the viewport.
const TRIANGLE: &str = r#"
@vertex fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    var p = array<vec2<f32>, 3>(vec2(-0.4, 0.25), vec2(0.4, 0.25), vec2(0.0, 0.9));
    return vec4(p[i], 0.0, 1.0);
}
@fragment fn fs() -> @location(0) vec4<f32> { return vec4(1.0, 1.0, 1.0, 1.0); }
"#;

/// How many frames to draw before idling: enough to time the present rate.
const FRAMES: u32 = 600;

struct Gpu {
    adapter: wgpu::Adapter,
    device: wgpu::Device,
    queue: wgpu::Queue,
    triangle: Option<wgpu::RenderPipeline>,
    format: wgpu::TextureFormat,
}

struct Probe {
    instance: wgpu::Instance,
    file_read: bool,
    window: Option<Arc<Window>>,
    surface: Option<wgpu::Surface<'static>>,
    config: Option<wgpu::SurfaceConfiguration>,
    gpu: Option<Gpu>,
    frames: u32,
    started: Option<Instant>,
}

#[unsafe(no_mangle)]
fn android_main(app: AndroidApp) {
    android_logger::init_once(
        android_logger::Config::default()
            .with_max_level(log::LevelFilter::Info)
            .with_tag("mercs-probe"),
    );
    log::info!("probe: start, {} {}", std::env::consts::OS, std::env::consts::ARCH);
    let file_read = files(&app);
    let backends = wgpu::Backends::from_env().unwrap_or(wgpu::Backends::VULKAN | wgpu::Backends::GL);
    log::info!("probe: backends {backends:?}");
    let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor {
        backends,
        ..wgpu::InstanceDescriptor::default()
    });
    let event_loop = match EventLoop::builder().with_android_app(app).build() {
        Ok(event_loop) => event_loop,
        Err(error) => {
            log::error!("probe: no event loop: {error}");
            return;
        }
    };
    event_loop.set_control_flow(ControlFlow::Wait);
    let mut probe = Probe {
        instance,
        file_read,
        window: None,
        surface: None,
        config: None,
        gpu: None,
        frames: 0,
        started: None,
    };
    if let Err(error) = event_loop.run_app(&mut probe) {
        log::error!("probe: event loop ended: {error}");
    }
    log::info!("probe: end");
}

/// Read `probe.txt` from the app's external files folder (where `adb push`
/// can write without root: `/sdcard/Android/data/<package>/files/`), and
/// write a file into its internal storage. True when the read worked.
fn files(app: &AndroidApp) -> bool {
    let internal = app.internal_data_path();
    let external = app.external_data_path();
    log::info!("probe: internal data path {internal:?}, external {external:?}");
    if let Some(dir) = &internal {
        let out = dir.join("probe-out.txt");
        match std::fs::write(&out, b"written by mercs-android-probe\n") {
            Ok(()) => log::info!("probe: wrote {}", out.display()),
            Err(error) => log::error!("probe: could not write {}: {error}", out.display()),
        }
    }
    let candidates: Vec<PathBuf> = [external, internal]
        .into_iter()
        .flatten()
        .map(|dir| dir.join("probe.txt"))
        .collect();
    for path in candidates {
        match std::fs::read_to_string(&path) {
            Ok(text) => {
                log::info!("probe: read {} ({} bytes): {:?}", path.display(), text.len(), text.trim());
                return true;
            }
            Err(error) => log::warn!("probe: could not read {}: {error}", path.display()),
        }
    }
    false
}

impl Probe {
    fn bring_up(&mut self, surface: &wgpu::Surface<'static>) -> Option<Gpu> {
        let adapter = match pollster::block_on(self.instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            force_fallback_adapter: false,
            compatible_surface: Some(surface),
        })) {
            Ok(adapter) => adapter,
            Err(error) => {
                log::error!("probe: no adapter: {error}");
                return None;
            }
        };
        let info = adapter.get_info();
        log::info!("probe: adapter {info:?}");
        let features = adapter.features();
        log::info!(
            "probe: compression BC {} ETC2 {} ASTC {} ASTC_HDR {}",
            features.contains(wgpu::Features::TEXTURE_COMPRESSION_BC),
            features.contains(wgpu::Features::TEXTURE_COMPRESSION_ETC2),
            features.contains(wgpu::Features::TEXTURE_COMPRESSION_ASTC),
            features.contains(wgpu::Features::TEXTURE_COMPRESSION_ASTC_HDR),
        );
        log::info!("probe: features {features:?}");
        let limits = adapter.limits();
        log::info!("probe: limits {limits:?}");
        log::info!("probe: downlevel {:?}", adapter.get_downlevel_capabilities());
        // What the client asks (hardware.rs `request_device`): the adapter's
        // buffer ceilings, and 19 sampled textures a stage where it has them.
        let sampled = if limits.max_sampled_textures_per_shader_stage >= 19 {
            19
        } else {
            wgpu::Limits::default().max_sampled_textures_per_shader_stage
        };
        let wanted = features
            & (wgpu::Features::TEXTURE_COMPRESSION_ETC2
                | wgpu::Features::TEXTURE_COMPRESSION_ASTC
                | wgpu::Features::TIMESTAMP_QUERY);
        let (device, queue) = match pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            label: Some("mercs-android-probe"),
            required_features: wanted,
            required_limits: wgpu::Limits {
                max_buffer_size: limits.max_buffer_size,
                max_storage_buffer_binding_size: limits.max_storage_buffer_binding_size,
                max_sampled_textures_per_shader_stage: sampled,
                ..wgpu::Limits::default()
            },
            ..wgpu::DeviceDescriptor::default()
        })) {
            Ok(pair) => pair,
            Err(error) => {
                log::error!("probe: no device with the client's limits: {error}");
                return None;
            }
        };
        log::info!("probe: device up, {sampled} sampled textures a stage, features {wanted:?}");
        let capabilities = surface.get_capabilities(&adapter);
        log::info!(
            "probe: surface formats {:?}, present modes {:?}, alpha {:?}",
            capabilities.formats,
            capabilities.present_modes,
            capabilities.alpha_modes
        );
        // The client's rule: the first non-sRGB format, else the first.
        let format = capabilities
            .formats
            .iter()
            .copied()
            .find(|format| !format.is_srgb())
            .or_else(|| capabilities.formats.first().copied())?;
        let triangle = pipelines(&device, format);
        Some(Gpu {
            adapter,
            device,
            queue,
            triangle,
            format,
        })
    }

    fn configure(&mut self) {
        let (Some(window), Some(surface), Some(gpu)) = (&self.window, &self.surface, &self.gpu) else {
            return;
        };
        let size = window.inner_size();
        let capabilities = surface.get_capabilities(&gpu.adapter);
        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format: gpu.format,
            width: size.width.max(1),
            height: size.height.max(1),
            present_mode: wgpu::PresentMode::Fifo,
            desired_maximum_frame_latency: 2,
            alpha_mode: capabilities
                .alpha_modes
                .first()
                .copied()
                .unwrap_or(wgpu::CompositeAlphaMode::Auto),
            view_formats: Vec::new(),
        };
        surface.configure(&gpu.device, &config);
        log::info!("probe: surface configured {}x{} {:?}", config.width, config.height, config.format);
        self.config = Some(config);
    }

    fn draw(&mut self) {
        let (Some(surface), Some(gpu)) = (&self.surface, &self.gpu) else {
            return;
        };
        let frame = match surface.get_current_texture() {
            Ok(frame) => frame,
            Err(wgpu::SurfaceError::Outdated | wgpu::SurfaceError::Lost) => {
                log::warn!("probe: surface outdated or lost; reconfiguring");
                self.configure();
                return;
            }
            Err(error) => {
                log::error!("probe: no frame: {error}");
                return;
            }
        };
        let view = frame.texture.create_view(&wgpu::TextureViewDescriptor::default());
        let mut encoder = gpu
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("probe frame") });
        let clear = if self.file_read {
            wgpu::Color { r: 0.05, g: 0.45, b: 0.15, a: 1.0 }
        } else {
            wgpu::Color { r: 0.55, g: 0.05, b: 0.05, a: 1.0 }
        };
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("probe pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(clear),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
            });
            if let Some(triangle) = &gpu.triangle {
                pass.set_pipeline(triangle);
                pass.draw(0..3, 0..1);
            }
        }
        gpu.queue.submit([encoder.finish()]);
        frame.present();
        self.frames += 1;
        let started = *self.started.get_or_insert_with(Instant::now);
        if self.frames == 1 || self.frames == 60 || self.frames == FRAMES {
            let seconds = started.elapsed().as_secs_f64();
            log::info!(
                "probe: frame {} at {:.3} s ({:.1} fps since the first)",
                self.frames,
                seconds,
                if seconds > 0.0 { f64::from(self.frames - 1) / seconds } else { 0.0 }
            );
        }
        if self.frames < FRAMES {
            if let Some(window) = &self.window {
                window.request_redraw();
            }
        }
    }
}

/// The triangle's pipeline, and the client's `shell_post.wgsl` compiled into
/// its four pipelines (automatic layouts): each logged ok or with its error.
fn pipelines(device: &wgpu::Device, format: wgpu::TextureFormat) -> Option<wgpu::RenderPipeline> {
    let module = |label: &str, source: &str| {
        device.push_error_scope(wgpu::ErrorFilter::Validation);
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some(label),
            source: wgpu::ShaderSource::Wgsl(source.into()),
        });
        match pollster::block_on(device.pop_error_scope()) {
            None => log::info!("probe: shader {label} compiled"),
            Some(error) => log::error!("probe: shader {label} failed: {error}"),
        }
        module
    };
    let pipeline = |label: &str, module: &wgpu::ShaderModule, vs: &str, fs: &str| {
        device.push_error_scope(wgpu::ErrorFilter::Validation);
        let started = Instant::now();
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some(label),
            layout: None,
            vertex: wgpu::VertexState {
                module,
                entry_point: Some(vs),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                buffers: &[],
            },
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState {
                module,
                entry_point: Some(fs),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview: None,
            cache: None,
        });
        let error = pollster::block_on(device.pop_error_scope());
        let ms = started.elapsed().as_secs_f64() * 1000.0;
        match error {
            None => {
                log::info!("probe: pipeline {label} built in {ms:.1} ms");
                Some(pipeline)
            }
            Some(error) => {
                log::error!("probe: pipeline {label} failed: {error}");
                None
            }
        }
    };
    let post = module("shell_post.wgsl", SHELL_POST);
    let mut built = 0;
    for fs in ["extract", "horizontal", "vertical", "display"] {
        if pipeline(&format!("shell_post {fs}"), &post, "fullscreen", fs).is_some() {
            built += 1;
        }
    }
    log::info!("probe: shell_post.wgsl: {built} of 4 pipelines built");
    let triangle = module("triangle", TRIANGLE);
    pipeline("triangle", &triangle, "vs", "fs")
}

impl ApplicationHandler for Probe {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        log::info!("probe: resumed");
        let window = match &self.window {
            Some(window) => window.clone(),
            None => match event_loop.create_window(Window::default_attributes().with_title("OpenMercs probe")) {
                Ok(window) => {
                    let window = Arc::new(window);
                    self.window = Some(window.clone());
                    window
                }
                Err(error) => {
                    log::error!("probe: no window: {error}");
                    event_loop.exit();
                    return;
                }
            },
        };
        let surface = match self.instance.create_surface(window.clone()) {
            Ok(surface) => surface,
            Err(error) => {
                log::error!("probe: no surface: {error}");
                return;
            }
        };
        if self.gpu.is_none() {
            self.gpu = self.bring_up(&surface);
        }
        self.surface = Some(surface);
        self.configure();
        window.request_redraw();
    }

    fn suspended(&mut self, _event_loop: &ActiveEventLoop) {
        // winit: every surface dropped before this returns (the SurfaceView
        // is going away).
        log::info!("probe: suspended after {} frames; surface dropped", self.frames);
        self.surface = None;
        self.config = None;
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        match event {
            WindowEvent::Resized(size) => {
                log::info!("probe: resized {}x{}", size.width, size.height);
                self.configure();
            }
            WindowEvent::RedrawRequested => self.draw(),
            WindowEvent::CloseRequested => event_loop.exit(),
            _ => {}
        }
    }
}
