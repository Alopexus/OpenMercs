//! The Vulkan instance and device, created through OpenXR
//! (`XR_KHR_vulkan_enable2`) and adopted by wgpu 26 through its hal interop.
//!
//! The order follows the extension's rules: the runtime's Vulkan version
//! range first, then the instance (`xrCreateVulkanInstanceKHR`), the physical
//! device the runtime names (`xrGetVulkanGraphicsDevice2KHR`), and the device
//! (`xrCreateVulkanDeviceKHR`). Each create-info carries what wgpu-hal itself
//! would have asked for, so the adopted device behaves as the desktop one
//! does; the runtime adds its own extensions inside the calls.
//!
//! wgpu owns both handles once adopted (no drop callbacks), and destroys them
//! when the last wgpu object referring to them is dropped: the OpenXR
//! session must be gone by then.

use std::ffi::c_char;

use ash::vk::{self, Handle};
use wgpu::hal;
use wgpu::hal::api::Vulkan as HalVulkan;

use super::{Headset, Runtime, Stage, XrError, xr};

/// What the caller asks of the shared device.
#[derive(Clone, Debug)]
pub struct DeviceRequest<'a> {
    pub label: &'a str,
    pub features: wgpu::Features,
    /// Features enabled where the GPU offers them, and left off where it
    /// does not (the client's GPU timers, which only a profile reads).
    pub optional_features: wgpu::Features,
    pub limits: wgpu::Limits,
    /// **The adapter's own ceilings on a buffer's size and a storage
    /// binding's** in place of `limits`' (wave 3, H2), as the client's
    /// desktop device has asked since W4: `wgpu`'s defaults (256 MB a
    /// buffer, 128 MB a storage binding) refuse the remade world assets'
    /// 456 MB of vertices, so under VR they fell back to the originals.
    pub adapter_buffer_limits: bool,
}

impl Default for DeviceRequest<'_> {
    /// What the client's desktop device asks for today
    /// (`hardware.rs`, `request_device`): no optional features, the default
    /// limits but for the adapter's own buffer ceilings.
    fn default() -> Self {
        Self {
            label: "mercs-xr",
            features: wgpu::Features::empty(),
            optional_features: wgpu::Features::empty(),
            limits: wgpu::Limits::default(),
            adapter_buffer_limits: true,
        }
    }
}

/// The limits a device asks for: `request`'s, with the adapter's ceilings
/// on a buffer's size and a storage binding's where it asks for them.
#[must_use]
pub fn requested_limits(request: &DeviceRequest<'_>, adapter: &wgpu::Limits) -> wgpu::Limits {
    let mut limits = request.limits.clone();
    if request.adapter_buffer_limits {
        limits.max_buffer_size = adapter.max_buffer_size;
        limits.max_storage_buffer_binding_size = adapter.max_storage_buffer_binding_size;
    }
    limits
}

/// The raw Vulkan handles the OpenXR session is bound to.
#[derive(Clone, Copy, Debug)]
pub struct RawHandles {
    pub instance: vk::Instance,
    pub physical_device: vk::PhysicalDevice,
    pub device: vk::Device,
    pub queue_family_index: u32,
    pub queue_index: u32,
}

/// wgpu's instance, adapter, device and queue, on the Vulkan instance and
/// device OpenXR created for the headset.
pub struct SharedDevice {
    // Declared in drop order: the device before the adapter and instance.
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
    pub adapter: wgpu::Adapter,
    pub instance: wgpu::Instance,
    /// The `VkApplicationInfo::apiVersion` the instance was created with.
    pub api_version: u32,
    raw: RawHandles,
}

impl SharedDevice {
    /// Create the Vulkan instance and device through OpenXR and hand them to
    /// wgpu. Fails at [`Stage::VulkanRequirements`], [`Stage::Vulkan`] or
    /// [`Stage::Wgpu`].
    pub fn create(
        runtime: &Runtime,
        headset: &Headset,
        request: &DeviceRequest<'_>,
    ) -> Result<Self, XrError> {
        Self::create_with(
            &ThroughOpenXr {
                instance: &runtime.instance,
                system: headset.system,
            },
            request,
        )
    }

    /// The same bridge with plain Vulkan in OpenXR's place
    /// (`vkCreateInstance` and `vkCreateDevice` on the first discrete GPU):
    /// no runtime or headset needed. A stand-in that proves wgpu's half of the
    /// bridge on any Vulkan machine; never a session's device.
    pub fn create_direct(request: &DeviceRequest<'_>) -> Result<Self, XrError> {
        Self::create_with(&Direct, request)
    }

    fn create_with(creator: &dyn Creator, request: &DeviceRequest<'_>) -> Result<Self, XrError> {
        // The runtime's Vulkan range, and the version wgpu would ask for.
        let (min_version, max_version) = creator.version_range()?;
        // SAFETY: opens the system's Vulkan loader, as wgpu-hal itself does.
        let entry = unsafe { ash::Entry::load() }.map_err(|error| {
            XrError::new(
                Stage::VulkanRequirements,
                format!("no Vulkan loader: {error}"),
            )
        })?;
        // SAFETY: a global command on a loaded entry.
        let loader_version = unsafe { entry.try_enumerate_instance_version() }
            .map_err(|r| {
                XrError::new(
                    Stage::VulkanRequirements,
                    format!("vkEnumerateInstanceVersion returned {r:?}"),
                )
            })?
            .unwrap_or(vk::API_VERSION_1_0);
        let api_version = choose_api_version(loader_version, min_version, max_version)
            .map_err(|detail| XrError::new(Stage::VulkanRequirements, detail))?;

        // The instance, through the creator, with the desktop's flags
        // (`hardware.rs` creates its instance from the environment or the
        // build's defaults). `VALIDATION` enables no Vulkan layer here: only
        // wgpu-hal's own `Instance::init` adds the layer, so a validated run
        // would have to add it to this create-info.
        let flags = wgpu::InstanceFlags::from_env_or_default();
        let extensions =
            hal::vulkan::Instance::desired_extensions(&entry, loader_version, flags)
                .map_err(|e| XrError::new(Stage::Vulkan, format!("instance extensions: {e}")))?;
        let extension_names: Vec<*const c_char> = extensions.iter().map(|e| e.as_ptr()).collect();
        // The engine name and version wgpu-hal sends, so driver profiles
        // treat this instance as they treat the desktop one.
        let app_info = vk::ApplicationInfo::default()
            .application_name(c"OpenMercs")
            .application_version(0)
            .engine_name(c"wgpu-hal")
            .engine_version(2)
            .api_version(api_version);
        let instance_info = vk::InstanceCreateInfo::default()
            .application_info(&app_info)
            .enabled_extension_names(&extension_names);
        // SAFETY: `instance_info` and everything it points to live until the
        // call returns.
        let vk_instance = unsafe { creator.create_instance(&entry, &instance_info) }?;
        // SAFETY: the handle was just created from this entry.
        let ash_instance = unsafe { ash::Instance::load(entry.static_fn(), vk_instance) };
        let has_nv_optimus = has_layer(&entry, c"VK_LAYER_NV_optimus");

        // wgpu-hal owns the instance from here on, and destroys it when the
        // last wgpu object using it is dropped.
        // SAFETY: created from `entry` with `extensions` (a superset of
        // `desired_extensions` for the same entry, version and flags);
        // `android_sdk_version` matters only on Android, where a standalone
        // build must read it as wgpu-hal does.
        let hal_instance = unsafe {
            hal::vulkan::Instance::from_raw(
                entry.clone(),
                ash_instance.clone(),
                loader_version,
                0,
                None,
                extensions,
                flags,
                wgpu::MemoryBudgetThresholds::default(),
                has_nv_optimus,
                None,
            )
        }
        .map_err(|e| XrError::new(Stage::Wgpu, format!("wgpu-hal Instance::from_raw: {e}")))?;

        // The GPU the headset is driven from.
        // SAFETY: the instance came from `creator.create_instance`.
        let physical_device = unsafe { creator.physical_device(&ash_instance) }?;
        let exposed = hal_instance
            .expose_adapter(physical_device)
            .ok_or_else(|| {
                XrError::new(
                    Stage::Wgpu,
                    "wgpu cannot use the GPU the runtime names (expose_adapter refused it)",
                )
            })?;
        if !exposed.features.contains(request.features) {
            return Err(XrError::new(
                Stage::Wgpu,
                format!(
                    "the headset's GPU ({}) lacks {:?}",
                    exposed.info.name,
                    request.features - exposed.features
                ),
            ));
        }

        // The device, through the runtime, with wgpu's extensions and
        // features for the request: what it needs, and what it would like
        // that this GPU has.
        let features = request.features | (request.optional_features & exposed.features);
        // SAFETY: `physical_device` belongs to `ash_instance`.
        let families =
            unsafe { ash_instance.get_physical_device_queue_family_properties(physical_device) };
        let queue_family_index = choose_queue_family(&families).ok_or_else(|| {
            XrError::new(Stage::Vulkan, "the headset's GPU has no graphics queue")
        })?;
        let queue_index = 0;
        let device_extensions = exposed.adapter.required_device_extensions(features);
        let mut device_features = exposed
            .adapter
            .physical_device_features(&device_extensions, features);
        let priorities = [1.0_f32];
        let queue_infos = [vk::DeviceQueueCreateInfo::default()
            .queue_family_index(queue_family_index)
            .queue_priorities(&priorities)];
        let device_extension_names: Vec<*const c_char> =
            device_extensions.iter().map(|e| e.as_ptr()).collect();
        let device_info = device_features.add_to_device_create(
            vk::DeviceCreateInfo::default()
                .queue_create_infos(&queue_infos)
                .enabled_extension_names(&device_extension_names),
        );
        // SAFETY: as for the instance; the physical device is the creator's.
        let vk_device =
            unsafe { creator.create_device(&entry, &ash_instance, physical_device, &device_info) }?;
        // SAFETY: the handle was just created on this instance.
        let ash_device = unsafe { ash::Device::load(ash_instance.fp_v1_0(), vk_device) };

        // SAFETY: created from this adapter with `queue_family_index`,
        // `device_extensions` and `physical_device_features()`; wgpu-hal
        // owns it from here on.
        let open = unsafe {
            exposed.adapter.device_from_raw(
                ash_device.clone(),
                None,
                &device_extensions,
                features,
                &wgpu::MemoryHints::default(),
                queue_family_index,
                queue_index,
            )
        };
        let open = match open {
            Ok(open) => open,
            Err(e) => {
                // SAFETY: nothing else holds the device yet.
                unsafe { ash_device.destroy_device(None) };
                return Err(XrError::new(
                    Stage::Wgpu,
                    format!("wgpu-hal device_from_raw: {e}"),
                ));
            }
        };

        // SAFETY: the hal objects are wgpu 26's own Vulkan backend's.
        let instance = unsafe { wgpu::Instance::from_hal::<HalVulkan>(hal_instance) };
        let adapter = unsafe { instance.create_adapter_from_hal(exposed) };
        let required_limits = requested_limits(request, &adapter.limits());
        let (device, queue) = unsafe {
            adapter.create_device_from_hal(
                open,
                &wgpu::DeviceDescriptor {
                    label: Some(request.label),
                    required_features: features,
                    required_limits,
                    ..wgpu::DeviceDescriptor::default()
                },
            )
        }
        .map_err(|e| XrError::new(Stage::Wgpu, format!("create_device_from_hal: {e}")))?;

        Ok(Self {
            device,
            queue,
            adapter,
            instance,
            api_version,
            raw: RawHandles {
                instance: vk_instance,
                physical_device,
                device: vk_device,
                queue_family_index,
                queue_index,
            },
        })
    }

    /// The raw handles, for the OpenXR session's graphics binding.
    pub fn raw(&self) -> RawHandles {
        self.raw
    }
}

/// Who creates the Vulkan instance and device, and names the GPU, for
/// [`SharedDevice`]: OpenXR ([`ThroughOpenXr`]), or plain Vulkan as a
/// stand-in ([`Direct`]). Everything else in the bridge is shared, so the
/// stand-in exercises the same wgpu adoption the session's device goes
/// through.
trait Creator {
    /// The Vulkan versions the runtime accepts, oldest and newest.
    fn version_range(&self) -> Result<(xr::Version, xr::Version), XrError>;

    /// # Safety
    /// `info` and everything it points to must be valid for the call.
    unsafe fn create_instance(
        &self,
        entry: &ash::Entry,
        info: &vk::InstanceCreateInfo<'_>,
    ) -> Result<vk::Instance, XrError>;

    /// # Safety
    /// `instance` must be the one [`Creator::create_instance`] made.
    unsafe fn physical_device(
        &self,
        instance: &ash::Instance,
    ) -> Result<vk::PhysicalDevice, XrError>;

    /// # Safety
    /// `info` and everything it points to must be valid for the call, and
    /// `physical` must come from [`Creator::physical_device`] on `instance`.
    unsafe fn create_device(
        &self,
        entry: &ash::Entry,
        instance: &ash::Instance,
        physical: vk::PhysicalDevice,
        info: &vk::DeviceCreateInfo<'_>,
    ) -> Result<vk::Device, XrError>;
}

/// `XR_KHR_vulkan_enable2`: the runtime creates both, adding what it needs.
struct ThroughOpenXr<'a> {
    instance: &'a xr::Instance,
    system: xr::SystemId,
}

impl Creator for ThroughOpenXr<'_> {
    fn version_range(&self) -> Result<(xr::Version, xr::Version), XrError> {
        let requirements = self
            .instance
            .graphics_requirements::<xr::Vulkan>(self.system)
            .map_err(|r| {
                XrError::xr(
                    Stage::VulkanRequirements,
                    "xrGetVulkanGraphicsRequirements2KHR",
                    r,
                )
            })?;
        Ok((
            requirements.min_api_version_supported,
            requirements.max_api_version_supported,
        ))
    }

    unsafe fn create_instance(
        &self,
        entry: &ash::Entry,
        info: &vk::InstanceCreateInfo<'_>,
    ) -> Result<vk::Instance, XrError> {
        // SAFETY: the caller keeps `info` valid; the proc-addr function is
        // the loader's own.
        let raw = unsafe {
            self.instance.create_vulkan_instance(
                self.system,
                xr_get_instance_proc_addr(entry),
                std::ptr::from_ref(info).cast(),
            )
        }
        .map_err(|r| XrError::xr(Stage::Vulkan, "xrCreateVulkanInstanceKHR", r))?
        .map_err(|r| vk_error("vkCreateInstance (through OpenXR)", r))?;
        Ok(vk::Instance::from_raw(raw as usize as u64))
    }

    unsafe fn physical_device(
        &self,
        instance: &ash::Instance,
    ) -> Result<vk::PhysicalDevice, XrError> {
        let handle = instance.handle().as_raw() as usize as xr::sys::platform::VkInstance;
        // SAFETY: the instance came from `create_vulkan_instance`.
        let raw = unsafe { self.instance.vulkan_graphics_device(self.system, handle) }
            .map_err(|r| XrError::xr(Stage::Vulkan, "xrGetVulkanGraphicsDevice2KHR", r))?;
        Ok(vk::PhysicalDevice::from_raw(raw as usize as u64))
    }

    unsafe fn create_device(
        &self,
        entry: &ash::Entry,
        _instance: &ash::Instance,
        physical: vk::PhysicalDevice,
        info: &vk::DeviceCreateInfo<'_>,
    ) -> Result<vk::Device, XrError> {
        // SAFETY: the caller keeps `info` valid; `physical` is the runtime's.
        let raw = unsafe {
            self.instance.create_vulkan_device(
                self.system,
                xr_get_instance_proc_addr(entry),
                physical.as_raw() as usize as xr::sys::platform::VkPhysicalDevice,
                std::ptr::from_ref(info).cast(),
            )
        }
        .map_err(|r| XrError::xr(Stage::Vulkan, "xrCreateVulkanDeviceKHR", r))?
        .map_err(|r| vk_error("vkCreateDevice (through OpenXR)", r))?;
        Ok(vk::Device::from_raw(raw as usize as u64))
    }
}

/// The stand-in: plain `vkCreateInstance` and `vkCreateDevice`, on the
/// first discrete GPU (or the first GPU).
struct Direct;

impl Creator for Direct {
    fn version_range(&self) -> Result<(xr::Version, xr::Version), XrError> {
        Ok((xr::Version::new(1, 0, 0), xr::Version::new(1, 3, 0)))
    }

    unsafe fn create_instance(
        &self,
        entry: &ash::Entry,
        info: &vk::InstanceCreateInfo<'_>,
    ) -> Result<vk::Instance, XrError> {
        // SAFETY: the caller keeps `info` valid.
        unsafe { entry.create_instance(info, None) }
            .map(|instance| instance.handle())
            .map_err(|r| vk_error("vkCreateInstance", r.as_raw()))
    }

    unsafe fn physical_device(
        &self,
        instance: &ash::Instance,
    ) -> Result<vk::PhysicalDevice, XrError> {
        // SAFETY: a valid instance.
        let devices = unsafe { instance.enumerate_physical_devices() }
            .map_err(|r| vk_error("vkEnumeratePhysicalDevices", r.as_raw()))?;
        let discrete = devices.iter().copied().find(|&device| {
            // SAFETY: `device` was enumerated from `instance`.
            let properties = unsafe { instance.get_physical_device_properties(device) };
            properties.device_type == vk::PhysicalDeviceType::DISCRETE_GPU
        });
        discrete
            .or_else(|| devices.first().copied())
            .ok_or_else(|| XrError::new(Stage::Vulkan, "no Vulkan GPU"))
    }

    unsafe fn create_device(
        &self,
        _entry: &ash::Entry,
        instance: &ash::Instance,
        physical: vk::PhysicalDevice,
        info: &vk::DeviceCreateInfo<'_>,
    ) -> Result<vk::Device, XrError> {
        // SAFETY: the caller keeps `info` valid; `physical` is `instance`'s.
        unsafe { instance.create_device(physical, info, None) }
            .map(|device| device.handle())
            .map_err(|r| vk_error("vkCreateDevice", r.as_raw()))
    }
}

fn vk_error(call: &str, result: i32) -> XrError {
    XrError::new(
        Stage::Vulkan,
        format!("{call} returned {:?}", vk::Result::from_raw(result)),
    )
}

/// The loader's `vkGetInstanceProcAddr`, typed as OpenXR declares it.
fn xr_get_instance_proc_addr(entry: &ash::Entry) -> xr::sys::platform::VkGetInstanceProcAddr {
    // SAFETY: two declarations of the same C function pointer type,
    // `PFN_vkGetInstanceProcAddr`: (VkInstance, const char*) -> PFN_vkVoidFunction,
    // the same ABI. ash types the instance as a u64-sized handle and OpenXR as
    // a pointer; on every target this crate builds for they are one register.
    unsafe {
        std::mem::transmute::<vk::PFN_vkGetInstanceProcAddr, xr::sys::platform::VkGetInstanceProcAddr>(
            entry.static_fn().get_instance_proc_addr,
        )
    }
}

fn has_layer(entry: &ash::Entry, name: &std::ffi::CStr) -> bool {
    // SAFETY: a global command on a loaded entry.
    unsafe { entry.enumerate_instance_layer_properties() }
        .map(|layers| {
            layers
                .iter()
                .any(|layer| layer.layer_name_as_c_str() == Ok(name))
        })
        .unwrap_or(false)
}

/// The `VkApplicationInfo::apiVersion` to create the instance with: the one
/// wgpu-hal 26 asks for itself (1.0 on a 1.0 loader, otherwise 1.3, the
/// highest it is audited for), refused if the runtime's range excludes it.
///
/// Only the major version is held to the runtime's maximum, as the OpenXR
/// spec allows: the maximum is the newest version the runtime was tested
/// with, not a ceiling.
pub fn choose_api_version(
    loader_version: u32,
    min: xr::Version,
    max: xr::Version,
) -> Result<u32, String> {
    let wanted = if loader_version < vk::API_VERSION_1_1 {
        vk::API_VERSION_1_0
    } else {
        vk::API_VERSION_1_3
    };
    let major = vk::api_version_major(wanted);
    let minor = vk::api_version_minor(wanted);
    let as_xr = xr::Version::new(major as u16, minor as u16, 0);
    if as_xr < min {
        return Err(format!(
            "the runtime needs Vulkan {min} or newer; this machine's loader gives {major}.{minor}"
        ));
    }
    if u32::from(max.major()) < major {
        return Err(format!(
            "the runtime supports Vulkan up to {max}; wgpu asks for {major}.{minor}"
        ));
    }
    Ok(wanted)
}

/// The queue family wgpu-hal itself uses (family 0, `open_with_callback`) if
/// it can draw, otherwise the first that can.
fn choose_queue_family(families: &[vk::QueueFamilyProperties]) -> Option<u32> {
    let draws = |f: &vk::QueueFamilyProperties| {
        f.queue_flags
            .contains(vk::QueueFlags::GRAPHICS | vk::QueueFlags::COMPUTE)
            && f.queue_count > 0
    };
    if families.first().is_some_and(draws) {
        return Some(0);
    }
    families.iter().position(draws).map(|i| i as u32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn api_version_follows_wgpu() {
        let min = xr::Version::new(1, 0, 0);
        let max = xr::Version::new(1, 2, 0);
        assert_eq!(
            choose_api_version(vk::API_VERSION_1_0, min, max),
            Ok(vk::API_VERSION_1_0)
        );
        // Above the runtime's tested maximum in the minor: allowed.
        assert_eq!(
            choose_api_version(vk::API_VERSION_1_3, min, max),
            Ok(vk::API_VERSION_1_3)
        );
    }

    #[test]
    fn api_version_refused_outside_the_runtime_range() {
        let needs_1_1 = xr::Version::new(1, 1, 0);
        assert!(
            choose_api_version(vk::API_VERSION_1_0, needs_1_1, xr::Version::new(1, 3, 0)).is_err()
        );
        let only_0 = xr::Version::new(0, 9, 0);
        assert!(
            choose_api_version(vk::API_VERSION_1_3, xr::Version::new(0, 1, 0), only_0).is_err()
        );
    }

    fn family(flags: vk::QueueFlags) -> vk::QueueFamilyProperties {
        vk::QueueFamilyProperties {
            queue_flags: flags,
            queue_count: 1,
            ..Default::default()
        }
    }

    #[test]
    fn queue_family_prefers_wgpus_own() {
        let gfx = vk::QueueFlags::GRAPHICS | vk::QueueFlags::COMPUTE | vk::QueueFlags::TRANSFER;
        assert_eq!(choose_queue_family(&[family(gfx), family(gfx)]), Some(0));
        assert_eq!(
            choose_queue_family(&[family(vk::QueueFlags::TRANSFER), family(gfx)]),
            Some(1)
        );
        assert_eq!(
            choose_queue_family(&[family(vk::QueueFlags::TRANSFER)]),
            None
        );
    }

    /// **The session's device asks for the adapter's buffer ceilings** by
    /// default, as the desktop's does (H2): the remade world's 456 MB of
    /// vertices fit; asked not to, it keeps `wgpu`'s defaults.
    #[test]
    fn the_device_asks_for_the_adapters_buffer_ceilings() {
        let adapter = wgpu::Limits {
            max_buffer_size: 1 << 40,
            max_storage_buffer_binding_size: u32::MAX,
            ..wgpu::Limits::default()
        };
        let asked = requested_limits(&DeviceRequest::default(), &adapter);
        assert_eq!(asked.max_buffer_size, 1 << 40);
        assert_eq!(asked.max_storage_buffer_binding_size, u32::MAX);
        assert_eq!(
            asked.max_texture_dimension_2d,
            wgpu::Limits::default().max_texture_dimension_2d,
            "nothing else moves"
        );
        let defaults = DeviceRequest {
            adapter_buffer_limits: false,
            ..DeviceRequest::default()
        };
        assert_eq!(
            requested_limits(&defaults, &adapter),
            wgpu::Limits::default()
        );
    }
}
