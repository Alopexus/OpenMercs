//! The eyes' swapchain: one OpenXR swapchain of two-layer images (layer 0
//! the left eye, layer 1 the right), each image wrapped as a wgpu texture.
//!
//! The runtime owns the images; wgpu is given them with an empty drop
//! callback so it never destroys one. Per the Vulkan binding of OpenXR, an
//! acquired image is in `COLOR_ATTACHMENT_OPTIMAL` once
//! `xrWaitSwapchainImage` returns and must be back in it at
//! `xrReleaseSwapchainImage`; a render pass leaves wgpu's colour target in
//! exactly that layout, so no explicit transition is needed. A host that
//! copies into the images (V3 copies its frame's rectangles) ends with a
//! render pass on each layer for the same reason.

use ash::vk::{self, Handle};
use wgpu::hal;
use wgpu::hal::api::Vulkan as HalVulkan;

use super::frame_loop::EyeImages;
use super::vulkan::SharedDevice;
use super::{Headset, Stage, XrError, xr};

/// The eyes, in the order OpenXR's primary stereo lists their views.
pub const EYES: usize = 2;

/// The swapchain and its images as wgpu textures.
pub struct EyeSwapchain {
    // Declared in drop order: wgpu's views and textures before the runtime's
    // swapchain that owns the images under them. Prefer [`Self::destroy`],
    // which also waits for the GPU.
    eye_views: Vec<[wgpu::TextureView; EYES]>,
    textures: Vec<wgpu::Texture>,
    pub handle: xr::Swapchain<xr::Vulkan>,
    pub format: wgpu::TextureFormat,
    pub width: u32,
    pub height: u32,
}

impl EyeSwapchain {
    /// Create the swapchain at the headset's recommended eye size.
    pub fn create(
        session: &xr::Session<xr::Vulkan>,
        headset: &Headset,
        shared: &SharedDevice,
    ) -> Result<Self, XrError> {
        let offered = session
            .enumerate_swapchain_formats()
            .map_err(|r| XrError::xr(Stage::Swapchain, "xrEnumerateSwapchainFormats", r))?;
        let (vk_format, format) = choose_format(&offered).ok_or_else(|| {
            XrError::new(
                Stage::Swapchain,
                format!("no 8-bit RGBA or BGRA format among the runtime's {offered:?}"),
            )
        })?;
        let (width, height) = headset.eye_extent();
        let handle = session
            .create_swapchain(&xr::SwapchainCreateInfo {
                create_flags: xr::SwapchainCreateFlags::EMPTY,
                usage_flags: xr::SwapchainUsageFlags::COLOR_ATTACHMENT
                    | xr::SwapchainUsageFlags::SAMPLED
                    | xr::SwapchainUsageFlags::TRANSFER_DST,
                format: vk_format,
                sample_count: 1,
                width,
                height,
                face_count: 1,
                array_size: EYES as u32,
                mip_count: 1,
            })
            .map_err(|r| XrError::xr(Stage::Swapchain, "xrCreateSwapchain", r))?;
        let images = handle
            .enumerate_images()
            .map_err(|r| XrError::xr(Stage::Swapchain, "xrEnumerateSwapchainImages", r))?;

        let images: Vec<vk::Image> = images.into_iter().map(vk::Image::from_raw).collect();
        // SAFETY: the runtime created the images with this size, format,
        // layer count and usage, and destroys them with the swapchain.
        let (textures, eye_views) = unsafe {
            wrap_images(
                shared,
                &images,
                format,
                (width, height),
                wgpu::TextureUsages::RENDER_ATTACHMENT
                    | wgpu::TextureUsages::TEXTURE_BINDING
                    | wgpu::TextureUsages::COPY_DST,
            )
        }?;
        Ok(Self {
            eye_views,
            textures,
            handle,
            format,
            width,
            height,
        })
    }

    /// How many images the runtime gave the swapchain.
    pub fn image_count(&self) -> usize {
        self.textures.len()
    }

    /// Acquire the next image, wait until the compositor is done with it,
    /// let `draw` record into the image (its two eyes' layers), submit, and
    /// release.
    pub fn draw(
        &mut self,
        shared: &SharedDevice,
        draw: impl FnOnce(&mut wgpu::CommandEncoder, &EyeImages<'_>),
    ) -> Result<(), XrError> {
        let index = self
            .handle
            .acquire_image()
            .map_err(|r| XrError::xr(Stage::Frame, "xrAcquireSwapchainImage", r))?;
        self.handle
            .wait_image(xr::Duration::INFINITE)
            .map_err(|r| XrError::xr(Stage::Frame, "xrWaitSwapchainImage", r))?;
        let (Some(views), Some(texture)) = (
            self.eye_views.get(index as usize),
            self.textures.get(index as usize),
        ) else {
            return Err(XrError::new(
                Stage::Frame,
                format!(
                    "the runtime acquired image {index} of {}",
                    self.eye_views.len()
                ),
            ));
        };
        let mut encoder = shared
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("xr eyes"),
            });
        draw(&mut encoder, &EyeImages { texture, views });
        // The work must be on the queue before the image is released.
        shared.queue.submit([encoder.finish()]);
        self.handle
            .release_image()
            .map_err(|r| XrError::xr(Stage::Frame, "xrReleaseSwapchainImage", r))
    }

    /// One eye's sub-image, for a projection layer's view.
    pub fn sub_image(&self, eye: usize) -> xr::SwapchainSubImage<'_, xr::Vulkan> {
        xr::SwapchainSubImage::new()
            .swapchain(&self.handle)
            .image_array_index(eye as u32)
            .image_rect(xr::Rect2Di {
                offset: xr::Offset2Di { x: 0, y: 0 },
                extent: xr::Extent2Di {
                    width: self.width as i32,
                    height: self.height as i32,
                },
            })
    }

    /// Drop wgpu's hold on the images, wait for the GPU, then destroy the
    /// runtime's swapchain.
    pub fn destroy(self, shared: &SharedDevice) {
        let Self {
            eye_views,
            textures,
            handle,
            ..
        } = self;
        drop(eye_views);
        drop(textures);
        let _ = crate::gpu_wait::poll_wait(&shared.device, "destroying the eyes' swapchain");
        drop(handle);
    }
}

/// Wrap two-layer Vulkan images owned by someone else as wgpu textures, with
/// a view per eye. wgpu is given an empty drop callback, so it never
/// destroys an image.
///
/// # Safety
/// Each image must be a 2D colour image of `format`, `extent`, [`EYES`]
/// layers, one mip and one sample, created on `shared`'s device with at
/// least the Vulkan usages `usage` maps to, and must outlive the textures.
unsafe fn wrap_images(
    shared: &SharedDevice,
    images: &[vk::Image],
    format: wgpu::TextureFormat,
    (width, height): (u32, u32),
    usage: wgpu::TextureUsages,
) -> Result<(Vec<wgpu::Texture>, Vec<[wgpu::TextureView; EYES]>), XrError> {
    let size = wgpu::Extent3d {
        width,
        height,
        depth_or_array_layers: EYES as u32,
    };
    let mut hal_usage = wgpu::TextureUses::empty();
    if usage.contains(wgpu::TextureUsages::RENDER_ATTACHMENT) {
        hal_usage |= wgpu::TextureUses::COLOR_TARGET;
    }
    if usage.contains(wgpu::TextureUsages::TEXTURE_BINDING) {
        hal_usage |= wgpu::TextureUses::RESOURCE;
    }
    if usage.contains(wgpu::TextureUsages::COPY_SRC) {
        hal_usage |= wgpu::TextureUses::COPY_SRC;
    }
    if usage.contains(wgpu::TextureUsages::COPY_DST) {
        hal_usage |= wgpu::TextureUses::COPY_DST;
    }
    let mut textures = Vec::with_capacity(images.len());
    for &image in images {
        let hal_texture = {
            // SAFETY: the device is wgpu 26's Vulkan backend's.
            let hal_device = unsafe { shared.device.as_hal::<HalVulkan>() }
                .ok_or_else(|| XrError::new(Stage::Swapchain, "the device is not Vulkan"))?;
            // SAFETY: the caller's contract; the empty drop callback leaves
            // the image's destruction to its owner.
            unsafe {
                hal_device.texture_from_raw(
                    image,
                    &hal::TextureDescriptor {
                        label: Some("xr eye image"),
                        size,
                        mip_level_count: 1,
                        sample_count: 1,
                        dimension: wgpu::TextureDimension::D2,
                        format,
                        usage: hal_usage,
                        memory_flags: hal::MemoryFlags::empty(),
                        view_formats: Vec::new(),
                    },
                    Some(Box::new(|| {})),
                )
            }
        };
        // SAFETY: the hal texture is this device's, described alike.
        let texture = unsafe {
            shared.device.create_texture_from_hal::<HalVulkan>(
                hal_texture,
                &wgpu::TextureDescriptor {
                    label: Some("xr eye image"),
                    size,
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format,
                    usage,
                    view_formats: &[],
                },
            )
        };
        textures.push(texture);
    }
    let eye_views = textures
        .iter()
        .map(|texture| {
            [0_u32, 1].map(|layer| {
                texture.create_view(&wgpu::TextureViewDescriptor {
                    label: Some("xr eye"),
                    dimension: Some(wgpu::TextureViewDimension::D2),
                    base_array_layer: layer,
                    array_layer_count: Some(1),
                    ..wgpu::TextureViewDescriptor::default()
                })
            })
        })
        .collect();
    Ok((textures, eye_views))
}

/// The stand-in for the runtime's swapchain, for a machine with no headset:
/// a two-layer Vulkan image created and owned outside wgpu, as the runtime's
/// are, wrapped by the same code as [`EyeSwapchain`]'s, cleared by the same
/// [`clear_eyes`], then read back. Returns each eye's first texel (RGBA8,
/// sRGB-encoded).
///
/// Run on a [`SharedDevice::create_direct`] device it proves wgpu's half of
/// the bridge (adopting a raw instance, device and images) without OpenXR;
/// what it cannot prove is the runtime's half.
pub fn stand_in_clear(
    shared: &SharedDevice,
    colours: [wgpu::Color; EYES],
) -> Result<[[u8; 4]; EYES], XrError> {
    const SIDE: u32 = 64;
    let format = wgpu::TextureFormat::Rgba8UnormSrgb;
    let (raw_device, memory_properties) = {
        // SAFETY: the device is wgpu 26's Vulkan backend's.
        let hal_device = unsafe { shared.device.as_hal::<HalVulkan>() }
            .ok_or_else(|| XrError::new(Stage::Swapchain, "the device is not Vulkan"))?;
        let instance = hal_device.shared_instance().raw_instance();
        // SAFETY: the physical device is this instance's.
        let memory_properties = unsafe {
            instance.get_physical_device_memory_properties(hal_device.raw_physical_device())
        };
        (hal_device.raw_device().clone(), memory_properties)
    };
    let image_info = vk::ImageCreateInfo::default()
        .image_type(vk::ImageType::TYPE_2D)
        .format(vk::Format::R8G8B8A8_SRGB)
        .extent(vk::Extent3D {
            width: SIDE,
            height: SIDE,
            depth: 1,
        })
        .mip_levels(1)
        .array_layers(EYES as u32)
        .samples(vk::SampleCountFlags::TYPE_1)
        .tiling(vk::ImageTiling::OPTIMAL)
        .usage(
            vk::ImageUsageFlags::COLOR_ATTACHMENT
                | vk::ImageUsageFlags::SAMPLED
                | vk::ImageUsageFlags::TRANSFER_SRC,
        )
        .sharing_mode(vk::SharingMode::EXCLUSIVE)
        .initial_layout(vk::ImageLayout::UNDEFINED);
    let swap_error = |call: &str, r: vk::Result| {
        XrError::new(Stage::Swapchain, format!("{call} returned {r:?}"))
    };
    // SAFETY: a valid create-info on a live device.
    let image = unsafe { raw_device.create_image(&image_info, None) }
        .map_err(|r| swap_error("vkCreateImage", r))?;
    // SAFETY: `image` is this device's.
    let requirements = unsafe { raw_device.get_image_memory_requirements(image) };
    let Some(memory_type) = (0..memory_properties.memory_type_count).find(|&i| {
        requirements.memory_type_bits & (1 << i) != 0
            && memory_properties.memory_types[i as usize]
                .property_flags
                .contains(vk::MemoryPropertyFlags::DEVICE_LOCAL)
    }) else {
        // SAFETY: nothing uses the image yet.
        unsafe { raw_device.destroy_image(image, None) };
        return Err(XrError::new(
            Stage::Swapchain,
            "no device-local memory for the stand-in image",
        ));
    };
    let allocate = vk::MemoryAllocateInfo::default()
        .allocation_size(requirements.size)
        .memory_type_index(memory_type);
    // SAFETY: a valid allocate-info on a live device.
    let memory = match unsafe { raw_device.allocate_memory(&allocate, None) } {
        Ok(memory) => memory,
        Err(r) => {
            // SAFETY: nothing uses the image yet.
            unsafe { raw_device.destroy_image(image, None) };
            return Err(swap_error("vkAllocateMemory", r));
        }
    };
    let destroy = |raw_device: &ash::Device| {
        // SAFETY: called once wgpu has dropped its hold and the GPU is idle.
        unsafe {
            raw_device.destroy_image(image, None);
            raw_device.free_memory(memory, None);
        }
    };
    // SAFETY: `memory` was allocated for `image`'s requirements.
    if let Err(r) = unsafe { raw_device.bind_image_memory(image, memory, 0) } {
        destroy(&raw_device);
        return Err(swap_error("vkBindImageMemory", r));
    }

    let result = (|| {
        // SAFETY: the image above matches the format, extent, layers and
        // usages, and is destroyed only after the textures are dropped.
        let (textures, eye_views) = unsafe {
            wrap_images(
                shared,
                &[image],
                format,
                (SIDE, SIDE),
                wgpu::TextureUsages::RENDER_ATTACHMENT
                    | wgpu::TextureUsages::TEXTURE_BINDING
                    | wgpu::TextureUsages::COPY_SRC,
            )
        }?;
        let row = SIDE * 4;
        let readback = shared.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("xr stand-in readback"),
            size: u64::from(row * SIDE) * EYES as u64,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = shared
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("xr stand-in"),
            });
        clear_eyes(&mut encoder, &eye_views[0], colours);
        encoder.copy_texture_to_buffer(
            textures[0].as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &readback,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(row),
                    rows_per_image: Some(SIDE),
                },
            },
            wgpu::Extent3d {
                width: SIDE,
                height: SIDE,
                depth_or_array_layers: EYES as u32,
            },
        );
        shared.queue.submit([encoder.finish()]);
        crate::gpu_wait::map_read(
            &shared.device,
            readback.slice(..),
            "reading the stand-in's clear back",
        )
        .map_err(|e| XrError::new(Stage::Frame, e))?;
        let texels = {
            let bytes = readback.slice(..).get_mapped_range();
            let layer = (row * SIDE) as usize;
            [0, 1].map(|eye| {
                let at = eye * layer;
                [bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]]
            })
        };
        readback.unmap();
        drop(eye_views);
        drop(textures);
        Ok(texels)
    })();
    let _ = crate::gpu_wait::poll_wait(&shared.device, "finishing the stand-in's clear");
    destroy(&raw_device);
    result
}

/// The texel a clear to `colour` leaves in an sRGB RGBA8 image: each linear
/// channel sRGB-encoded (alpha stored linear), rounded.
pub fn expected_srgb_texel(colour: wgpu::Color) -> [u8; 4] {
    let encode = |c: f64| {
        let c = c.clamp(0.0, 1.0);
        let s = if c <= 0.003_130_8 {
            12.92 * c
        } else {
            1.055 * c.powf(1.0 / 2.4) - 0.055
        };
        (s * 255.0).round() as u8
    };
    [
        encode(colour.r),
        encode(colour.g),
        encode(colour.b),
        (colour.a.clamp(0.0, 1.0) * 255.0).round() as u8,
    ]
}

/// Whether two texels agree within one step per channel (GPUs may round the
/// sRGB encoding either way).
pub fn texels_match(a: [u8; 4], b: [u8; 4]) -> bool {
    a.iter().zip(b).all(|(&x, y)| x.abs_diff(y) <= 1)
}

/// Clear each eye to its own colour: the spike's whole picture.
pub fn clear_eyes(
    encoder: &mut wgpu::CommandEncoder,
    views: &[wgpu::TextureView; EYES],
    colours: [wgpu::Color; EYES],
) {
    for (view, colour) in views.iter().zip(colours) {
        encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("xr eye clear"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(colour),
                    store: wgpu::StoreOp::Store,
                },
            })],
            ..wgpu::RenderPassDescriptor::default()
        });
    }
}

/// The swapchain format: **8-bit sRGB RGBA where the runtime offers it**,
/// the client's frame's own layout, so a frame's rectangle is copied into an
/// eye's image byte for byte (V3); else the runtime's first 8-bit sRGB RGBA
/// or BGRA format, so the compositor and wgpu agree that the stored values
/// are sRGB-encoded; failing that, its first 8-bit linear one.
pub fn choose_format(offered: &[u32]) -> Option<(u32, wgpu::TextureFormat)> {
    let rgba = offered
        .iter()
        .find_map(|&f| map_format(f).filter(|(_, t)| *t == wgpu::TextureFormat::Rgba8UnormSrgb));
    let srgb = || {
        offered
            .iter()
            .find_map(|&f| map_format(f).filter(|(_, t)| t.is_srgb()))
    };
    rgba.or_else(srgb)
        .or_else(|| offered.iter().find_map(|&f| map_format(f)))
}

fn map_format(vk_format: u32) -> Option<(u32, wgpu::TextureFormat)> {
    let format = match vk::Format::from_raw(vk_format as i32) {
        vk::Format::R8G8B8A8_SRGB => wgpu::TextureFormat::Rgba8UnormSrgb,
        vk::Format::B8G8R8A8_SRGB => wgpu::TextureFormat::Bgra8UnormSrgb,
        vk::Format::R8G8B8A8_UNORM => wgpu::TextureFormat::Rgba8Unorm,
        vk::Format::B8G8R8A8_UNORM => wgpu::TextureFormat::Bgra8Unorm,
        _ => return None,
    };
    Some((vk_format, format))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn raw(f: vk::Format) -> u32 {
        f.as_raw() as u32
    }

    #[test]
    fn format_prefers_srgb_rgba_then_srgb_in_the_runtimes_order() {
        let offered = [
            raw(vk::Format::R16G16B16A16_SFLOAT),
            raw(vk::Format::B8G8R8A8_UNORM),
            raw(vk::Format::B8G8R8A8_SRGB),
            raw(vk::Format::R8G8B8A8_SRGB),
        ];
        // The frame's own layout first, wherever the runtime lists it.
        assert_eq!(
            choose_format(&offered),
            Some((
                raw(vk::Format::R8G8B8A8_SRGB),
                wgpu::TextureFormat::Rgba8UnormSrgb
            ))
        );
        // Without it, the runtime's first sRGB format.
        assert_eq!(
            choose_format(&offered[..3]),
            Some((
                raw(vk::Format::B8G8R8A8_SRGB),
                wgpu::TextureFormat::Bgra8UnormSrgb
            ))
        );
    }

    #[test]
    fn srgb_texels_encode_the_clear() {
        let colour = wgpu::Color {
            r: 0.8,
            g: 0.1,
            b: 0.2,
            a: 1.0,
        };
        assert_eq!(expected_srgb_texel(colour), [231, 89, 124, 255]);
        assert!(texels_match([230, 90, 124, 255], [231, 89, 124, 255]));
        assert!(!texels_match([228, 89, 124, 255], [231, 89, 124, 255]));
    }

    /// The bridge's wgpu half on this machine's GPU, no OpenXR: a raw
    /// instance, device and two-layer image adopted by wgpu, each layer
    /// cleared and read back. Needs a Vulkan GPU, so it is ignored by
    /// default: `cargo test -p mercs-xr -- --ignored`.
    #[test]
    #[ignore = "needs a Vulkan GPU"]
    fn stand_in_bridge_clears_each_eye() {
        let shared = crate::session::vulkan::SharedDevice::create_direct(
            &crate::session::vulkan::DeviceRequest::default(),
        )
        .expect("a Vulkan device through the bridge");
        let colours = [
            wgpu::Color {
                r: 0.8,
                g: 0.1,
                b: 0.1,
                a: 1.0,
            },
            wgpu::Color {
                r: 0.1,
                g: 0.2,
                b: 0.9,
                a: 1.0,
            },
        ];
        let texels = stand_in_clear(&shared, colours).expect("the stand-in clear");
        for (eye, (texel, colour)) in texels.iter().zip(colours).enumerate() {
            let expected = expected_srgb_texel(colour);
            assert!(
                texels_match(*texel, expected),
                "eye {eye}: read {texel:?}, expected {expected:?}"
            );
        }
        // The control: the two eyes must differ, or a layer mix-up passes.
        assert!(!texels_match(texels[0], texels[1]));
    }

    #[test]
    fn format_falls_back_to_linear_then_none() {
        let linear = [raw(vk::Format::R8G8B8A8_UNORM)];
        assert_eq!(
            choose_format(&linear),
            Some((linear[0], wgpu::TextureFormat::Rgba8Unorm))
        );
        assert_eq!(choose_format(&[raw(vk::Format::R16G16B16A16_SFLOAT)]), None);
    }
}
