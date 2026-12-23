//! **The window's surface lent to another thread** while a mission loads
//! (macOS, ADR 0315's amendment): [`crate::flight_loading::moving`] draws the
//! loading picture on it, the window's thread goes on filling the device.
//!
//! On macOS the shell's device is the flight's (`crate::handover`), so it
//! cannot go to the thread that draws, as the shell's old device does on
//! Windows. Its surface alone goes, with a second hold on the device and its
//! queue, which `wgpu` shares between threads. The device meanwhile stands as
//! it does while an Android app is off the screen ([`Target::Suspended`]).
//! Nothing here asks the window anything: on macOS its size and its scale are
//! the window's thread's to read, and that thread is busy.

use super::{FRAME_FORMAT, Gpu, Hardware, SURFACE_RETRIES, Target, gpu_timer, mirror};
use mercs_render::raster::Framebuffer;
use std::ops::Range;

/// The surface, and all it takes to show a picture on it.
pub struct LentSurface {
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
    instance: wgpu::Instance,
    adapter: wgpu::Adapter,
    device: wgpu::Device,
    queue: wgpu::Queue,
    mirror: mirror::Mirror,
    timer: gpu_timer::GpuTimer,
    picture: wgpu::Texture,
    view: wgpu::TextureView,
    size: (u32, u32),
    /// Generic failures of the surface in a row.
    faults: u32,
}

impl LentSurface {
    /// **`frame` on the window**, its `rows` new since the last call (all
    /// of them the first time), fitted as a frame of the shell's is.
    /// `Ok(false)` is a picture not shown: the surface had no image to give.
    pub fn show(&mut self, frame: &Framebuffer, rows: Range<usize>) -> Result<bool, String> {
        let (width, height) = self.size;
        if (frame.width, frame.height) != self.size {
            return Err(format!(
                "the picture is {}x{} and its texture {width}x{height}",
                frame.width, frame.height
            ));
        }
        let rows = rows.start.min(height as usize)..rows.end.min(height as usize);
        if !rows.is_empty() {
            let across = width as usize;
            #[allow(clippy::cast_possible_truncation)]
            self.queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: &self.picture,
                    mip_level: 0,
                    origin: wgpu::Origin3d {
                        x: 0,
                        y: rows.start as u32,
                        z: 0,
                    },
                    aspect: wgpu::TextureAspect::All,
                },
                frame.colour[rows.start * across..rows.end * across].as_flattened(),
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(width * 4),
                    rows_per_image: None,
                },
                wgpu::Extent3d {
                    width,
                    height: rows.len() as u32,
                    depth_or_array_layers: 1,
                },
            );
        }
        let image = match self.surface.get_current_texture() {
            Ok(image) => image,
            Err(wgpu::SurfaceError::Timeout) => return Ok(false),
            Err(wgpu::SurfaceError::Lost | wgpu::SurfaceError::Outdated) => {
                self.surface.configure(&self.device, &self.config);
                return Ok(false);
            }
            Err(wgpu::SurfaceError::Other) if self.faults < SURFACE_RETRIES => {
                self.faults += 1;
                self.surface.configure(&self.device, &self.config);
                return Ok(false);
            }
            Err(error) => return Err(format!("the surface failed: {error}")),
        };
        self.faults = 0;
        let target = image
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());
        self.mirror.draw(
            &self.device,
            &self.queue,
            &self.timer,
            &target,
            (self.config.width, self.config.height),
            &self.view,
            self.size,
        );
        image.present();
        Ok(true)
    }
}

impl Hardware {
    /// **The window's surface, lent**, to show a picture of `size`; `None`
    /// without one (headless, or lent already). Until [`Self::take_back`]
    /// this device shows nothing: its frames are skipped, and what is
    /// uploaded to it and built on it is as ever.
    pub fn lend_surface(&mut self, size: (u32, u32)) -> Option<LentSurface> {
        let Target::Surface {
            config,
            instance,
            adapter,
            ..
        } = &self.target
        else {
            return None;
        };
        let without = Target::Suspended {
            config: config.clone(),
            instance: instance.clone(),
            adapter: adapter.clone(),
        };
        let Target::Surface {
            surface,
            config,
            current,
            instance,
            adapter,
        } = std::mem::replace(&mut self.target, without)
        else {
            unreachable!("the target was a surface");
        };
        // An acquired image goes before its surface is used again.
        drop(current);
        let Gpu { device, queue, .. } = &self.gpu;
        let picture = self.gpu.create_upload(size.0, size.1);
        debug_assert_eq!(picture.format(), FRAME_FORMAT);
        Some(LentSurface {
            mirror: mirror::Mirror::new(device, config.format),
            timer: gpu_timer::GpuTimer::off(),
            view: picture.create_view(&wgpu::TextureViewDescriptor::default()),
            picture,
            size,
            device: device.clone(),
            queue: queue.clone(),
            surface,
            config,
            instance,
            adapter,
            faults: 0,
        })
    }

    /// **The lent surface back**, at the size the window has taken
    /// meanwhile if it was told of one. On the window's thread.
    pub fn take_back(&mut self, lent: LentSurface) {
        let Target::Suspended { config: now, .. } = &self.target else {
            return;
        };
        let mut config = lent.config;
        if (now.width, now.height) != (config.width, config.height) {
            (config.width, config.height) = (now.width, now.height);
            lent.surface.configure(&self.gpu.device, &config);
        }
        self.target = Target::Surface {
            surface: lent.surface,
            config,
            current: None,
            instance: lent.instance,
            adapter: lent.adapter,
        };
        self.surface_faults = 0;
    }
}
