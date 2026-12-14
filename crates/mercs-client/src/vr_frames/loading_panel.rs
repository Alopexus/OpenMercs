//! Keep the shell's loading card in LOCAL space while the mission is built.
//! The worker locates both eyes each frame. Only the progress strip changes.
use crate::{
    flight_loading::{self, Stage},
    views::Pose,
    vr_shell::{Panel, Renderer},
};
use mercs_render::raster::Framebuffer;
use mercs_xr::session::frame_loop::{EyeImages, EyeView};
use std::time::{Duration, Instant};

pub(super) struct LoadingPanel {
    panel: Panel,
    renderer: Renderer,
    art: Framebuffer,
    texture: wgpu::Texture,
    view: wgpu::TextureView,
    start: Instant,
    last: Option<(Stage, Duration)>,
}

impl LoadingPanel {
    pub(super) fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        format: wgpu::TextureFormat,
        mut art: Framebuffer,
        reference: Pose,
    ) -> Self {
        let size = (art.width, art.height);
        // The loading card is opaque. Retain no depth attachment or laser.
        art.depth = Vec::new();
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("XR mission loading card"),
            size: wgpu::Extent3d {
                width: size.0,
                height: size.1,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let view = texture.create_view(&Default::default());
        let card = Self {
            panel: Panel::new(reference, size, [None; 2]),
            renderer: Renderer::new(device, format),
            art,
            texture,
            view,
            start: Instant::now(),
            last: None,
        };
        card.upload(queue, 0..size.1 as usize);
        card
    }

    fn upload(&self, queue: &wgpu::Queue, rows: std::ops::Range<usize>) {
        let w = self.art.width as usize;
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &self.texture,
                mip_level: 0,
                origin: wgpu::Origin3d {
                    x: 0,
                    y: rows.start as u32,
                    z: 0,
                },
                aspect: wgpu::TextureAspect::All,
            },
            self.art.colour[rows.start * w..rows.end * w].as_flattened(),
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(self.art.width * 4),
                rows_per_image: None,
            },
            wgpu::Extent3d {
                width: self.art.width,
                height: rows.len() as u32,
                depth_or_array_layers: 1,
            },
        );
    }

    pub(super) fn update(&mut self, queue: &wgpu::Queue, stage: Stage) {
        let elapsed = self.start.elapsed();
        if let Some((last, at)) = self.last
            && last == stage
            && elapsed - at < Duration::from_millis(66)
        {
            return;
        }
        let rows = flight_loading::track(&mut self.art, stage, elapsed.as_secs_f32());
        self.upload(queue, rows);
        self.last = Some((stage, elapsed));
    }

    pub(super) fn draw(
        &self,
        gpu: (&wgpu::Device, &wgpu::Queue),
        encoder: &mut wgpu::CommandEncoder,
        images: &EyeImages<'_>,
        eyes: &[EyeView; 2],
    ) {
        self.renderer
            .draw(gpu, encoder, images, eyes, &self.view, self.panel);
    }
}
