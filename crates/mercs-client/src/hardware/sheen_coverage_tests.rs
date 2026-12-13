//! A wet floor with opaque plants, single-pixel blades and open water.
//! Force lateral light so every pixel is eligible by depth and angle.
//! Only real sample coverage can keep it off the grass.
use super::{Passes, View};
use crate::hardware::{block_on, instance, request_adapter};
use wgpu::{TextureFormat, TextureUsages};

#[test]
fn only_the_fitted_wet_ground_uses_the_plant_encoding() {
    for (choice, fit, rains, expected) in [
        ("rain", "fit=3", true, true),
        ("wet", "fit=3", true, true),
        ("water", "fit=3", true, false),
        ("rain", "fit=3", false, false),
        ("rain", "fit=1", true, false),
    ] {
        let settings = super::settings_of(Some(choice), Some(fit)).unwrap();
        assert_eq!(super::needs_plant_mask(settings, rains), expected);
    }
}

#[test]
fn grass_keeps_bloom_but_only_the_ground_and_water_reflect() {
    let Ok((adapter, _)) = request_adapter(&instance(), None) else {
        eprintln!("no adapter for the sheen coverage test");
        return;
    };
    println!("sheen coverage device: {:?}", adapter.get_info());
    let (d, q) =
        block_on(adapter.request_device(&wgpu::DeviceDescriptor::default())).expect("sheen device");
    let mut passes = Passes::new(&d);
    passes.ensure_kept(&d);
    let size = wgpu::Extent3d {
        width: 64,
        height: 64,
        depth_or_array_layers: 1,
    };
    let texture = |format| {
        d.create_texture(&wgpu::TextureDescriptor {
            label: None,
            size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: TextureUsages::RENDER_ATTACHMENT
                | TextureUsages::TEXTURE_BINDING
                | TextureUsages::COPY_SRC
                | TextureUsages::COPY_DST,
            view_formats: &[],
        })
    };
    let rgba = TextureFormat::Rgba8Unorm;
    let depth = texture(TextureFormat::Depth32Float);
    let floor = texture(rgba);
    let glow = texture(rgba);
    let layer = texture(TextureFormat::Rgba16Float);
    let output = texture(rgba);
    let view = |t: &wgpu::Texture| t.create_view(&wgpu::TextureViewDescriptor::default());
    let (z, f, g, l, o) = (
        view(&depth),
        view(&floor),
        view(&glow),
        view(&layer),
        view(&output),
    );
    let layout = wgpu::TexelCopyBufferLayout {
        offset: 0,
        bytes_per_row: Some(256),
        rows_per_image: Some(64),
    };
    let mut pixels = Vec::new();
    for _ in 0..64 {
        for x in 0..64 {
            let alpha = match x {
                0..=15 => 0,
                16..=31 => 255,
                32..=47 => 128,
                _ if x % 2 == 0 => 0,
                _ => 255,
            };
            pixels.extend([32u8, 60, 20, alpha]);
        }
    }
    q.write_texture(floor.as_image_copy(), &pixels, layout, size);
    q.write_texture(
        glow.as_image_copy(),
        &[64u8, 40, 10, 255].repeat(4096),
        layout,
        size,
    );
    // Looking straight down at a horizontal plane one metre below the eye.
    let camera = View {
        clip: [
            0.001, 0., 0., 0., 0., 0., 0.005, 0., 0., 0.001, 0., 0., 0., 0., 1., 1.,
        ],
        unclip: [
            1000., 0., 0., 0., 0., 0., 1000., 0., 0., 200., 0., 0., 0., -200., 0., 1.,
        ],
        rect: [0., 0., 1., 1.],
    };
    for rain in [false, true] {
        let settings = super::settings_of(Some("rain"), Some("fit=3,pick=0,strength=4")).unwrap();
        let mut rows = super::rows(settings, rain, 0.01, 1.);
        rows[1][0] = 2.;
        rows[0][1] = 5.;
        let (make, compose, rows) = passes.pipelines_for(rows);
        passes.write(&q, &camera, rows);
        let mut enc = d.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        drop(enc.begin_render_pass(&wgpu::RenderPassDescriptor {
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: &z,
                depth_ops: Some(wgpu::Operations {
                    load: wgpu::LoadOp::Clear(0.5),
                    store: wgpu::StoreOp::Store,
                }),
                stencil_ops: None,
            }),
            ..Default::default()
        }));
        for (pipe, extra, target) in [(make, &f, &l), (compose, &l, &o)] {
            let group = passes.group(&d, &g, &g, &z, extra, &f);
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: target,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
            pass.set_pipeline(pipe);
            pass.set_bind_group(0, &group, &[]);
            pass.draw(0..3, 0..1);
        }
        let out = d.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: 16384,
            usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        enc.copy_texture_to_buffer(
            output.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &out,
                layout,
            },
            size,
        );
        q.submit([enc.finish()]);
        out.slice(..).map_async(wgpu::MapMode::Read, |r| r.unwrap());
        d.poll(wgpu::PollType::Wait).expect("sheen readback");
        let bytes = out.slice(..).get_mapped_range();
        let red = |x: usize| bytes[32 * 256 + 4 * x];
        println!(
            "rain={rain} leaf={} ground={} water={} thin-leaf={} gap={}",
            red(8),
            red(24),
            red(40),
            red(50),
            red(51)
        );
        // 32 plus the ordinary screen blend of 64 gives 88.
        assert!(red(8).abs_diff(88) <= 1 && red(8) == red(50));
        assert!(red(40) > red(8) + 24);
        if rain {
            assert!(red(24) > red(8) + 24 && red(51) > red(50) + 24);
        } else {
            assert_eq!(red(24), red(8));
            assert_eq!(red(51), red(8));
        }
        assert!(bytes.chunks_exact(4).all(|pixel| pixel[3] == 255));
    }
}
