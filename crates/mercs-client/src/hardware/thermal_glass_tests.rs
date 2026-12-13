//! **The thermal view through the glass, on a device** (B12): a frame whose
//! left half stands in the cockpit's slice of the depth and whose right half
//! is the world, read back through a palette that turns everything orange.

use super::*;
use crate::hardware::gpu_wait;
use mercs_render::device::Device;
use mercs_render::palette::DisplayPalette;
use std::time::Duration;

/// **A GPU test that hangs is aborted** after two minutes rather than left
/// holding the GPU.
struct Watchdog(std::sync::mpsc::Sender<()>);

fn watchdog(test: &'static str) -> Watchdog {
    const LIMIT: Duration = Duration::from_secs(120);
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

const WIDTH: u32 = 16;
const HEIGHT: u32 = 8;
const GREY: [u8; 3] = [51, 51, 51];
const ORANGE: [u8; 3] = [255, 128, 0];

/// The frame: every pixel [`GREY`], the left half's depth the cockpit's
/// (0.005, under its slice's 0.01) and the right half's the world's (1).
fn frame_with_a_cockpit_half() -> Hardware {
    let mut device = Hardware::headless(WIDTH, HEIGHT).expect("an adapter");
    assert_eq!(device.begin_frame([0, 0, 0, 255]), Ok(true));
    let bytes: Vec<u8> = (0..WIDTH * HEIGHT)
        .flat_map(|_| [GREY[0], GREY[1], GREY[2], 255])
        .collect();
    super::super::Gpu::write_image(
        &device.gpu.queue,
        &device.frames.textures[device.frames.current],
        WIDTH,
        HEIGHT,
        &bytes,
    );
    let gpu = &device.gpu;
    let module = gpu
        .device
        .create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("cockpit depth"),
            source: wgpu::ShaderSource::Wgsl(
                "@vertex fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
                let x = f32(i32(i & 1u) * 4 - 1);
                let y = f32(i32(i >> 1u) * 4 - 1);
                return vec4<f32>(x, y, 0.005, 1.0);
            }"
                .into(),
            ),
        });
    let pipeline = gpu
        .device
        .create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("cockpit depth"),
            layout: None,
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("vs"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                buffers: &[],
            },
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: Some(wgpu::DepthStencilState {
                format: super::super::DEPTH_FORMAT,
                depth_write_enabled: true,
                depth_compare: wgpu::CompareFunction::Always,
                stencil: wgpu::StencilState::default(),
                bias: wgpu::DepthBiasState::default(),
            }),
            multisample: wgpu::MultisampleState::default(),
            fragment: None,
            multiview: None,
            cache: None,
        });
    let mut encoder = gpu
        .device
        .create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("cockpit depth"),
        });
    {
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("cockpit depth"),
            color_attachments: &[],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: &device.depth,
                depth_ops: Some(wgpu::Operations {
                    load: wgpu::LoadOp::Clear(1.0),
                    store: wgpu::StoreOp::Store,
                }),
                stencil_ops: None,
            }),
            timestamp_writes: None,
            occlusion_query_set: None,
        });
        pass.set_pipeline(&pipeline);
        pass.set_scissor_rect(0, 0, WIDTH / 2, HEIGHT);
        pass.draw(0..3, 0..1);
    }
    gpu.queue.submit([encoder.finish()]);
    device
}

fn palettes() -> (PaletteRemap, DisplayPalette) {
    let mut base = [[0u8; 3]; 256];
    for (i, entry) in base.iter_mut().enumerate() {
        *entry = [i as u8; 3];
    }
    (PaletteRemap::new(base), [ORANGE; 256])
}

fn pixel(frame: &mercs_render::raster::Framebuffer, x: u32, y: u32) -> [u8; 3] {
    let [r, g, b, _] = frame.colour[(y * WIDTH + x) as usize];
    [r, g, b]
}

fn near(a: [u8; 3], b: [u8; 3]) -> bool {
    a.iter().zip(b).all(|(x, y)| x.abs_diff(y) <= 1)
}

/// **The world through the glass takes the thermal palette; the cockpit
/// keeps its own colour, lit by the glow** in proportion to the world's
/// share of the frame (half here) and its recoloured mean (orange); with no
/// glow it is untouched; the whole picture's read-back (the original's, the
/// control) recolours the cockpit too.
#[test]
#[ignore = "needs a GPU or a fallback adapter"]
fn the_thermal_view_falls_on_the_world_through_the_glass_alone() {
    let _watchdog = watchdog("the_thermal_view_falls_on_the_world_through_the_glass_alone");
    let (remap, display) = palettes();
    let glow = 0.5;
    // Lit: grey + glow * (orange * 1/2) * (floor + grey).
    let lit = |c: u8, o: u8| {
        let c = f32::from(c) / 255.0;
        let m = f32::from(o) / 255.0 * 0.5;
        ((c + glow * m * (GlassRemap::FLOOR + c)).min(1.0) * 255.0).round() as u8
    };
    let expected_cockpit = [
        lit(GREY[0], ORANGE[0]),
        lit(GREY[1], ORANGE[1]),
        lit(GREY[2], ORANGE[2]),
    ];
    let cases = [
        ("through the glass, glowing", Some(glow), expected_cockpit),
        ("through the glass, no glow", Some(0.0), GREY),
        ("the whole picture (the control)", None, ORANGE),
    ];
    for (name, glow, cockpit) in cases {
        let mut device = frame_with_a_cockpit_half();
        match glow {
            Some(glow) => device.remap_through_glass(
                &remap,
                &display,
                &GlassRemap {
                    cockpit_depth: 0.01,
                    glow,
                },
            ),
            None => device.remap(&remap, &display),
        }
        assert!(
            device.remaps_through_glass(),
            "the device draws through the glass"
        );
        let frame = device.read_back().expect("a read-back");
        for y in 0..HEIGHT {
            for x in 0..WIDTH {
                let want = if x < WIDTH / 2 { cockpit } else { ORANGE };
                let got = pixel(&frame, x, y);
                assert!(
                    near(got, want),
                    "{name}: ({x}, {y}) is {got:?}, not {want:?}"
                );
            }
        }
        println!(
            "b12 thermal glass: {name}: the cockpit's half {:?}, the world's {:?}",
            pixel(&frame, 0, 0),
            pixel(&frame, WIDTH - 1, 0)
        );
        gpu_wait::release(device, "the thermal glass test");
    }
}
