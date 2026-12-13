//! The OpenXR session and the wgpu device it shares (V1, the spike).
//!
//! # The choice: OpenXR creates the Vulkan instance and device
//!
//! There are two ways to put an OpenXR session and wgpu 26 on one Vulkan
//! device. This crate takes the first:
//!
//! 1. **OpenXR creates them, wgpu adopts them** (`XR_KHR_vulkan_enable2`).
//!    The runtime's `xrCreateVulkanInstanceKHR` and `xrCreateVulkanDeviceKHR`
//!    build the instance and device from create-infos we fill with the
//!    extensions and features wgpu-hal asks for; `xrGetVulkanGraphicsDevice2KHR`
//!    names the physical device the headset is driven from. The raw handles
//!    then go to wgpu through its hal interop
//!    (`wgpu_hal::vulkan::Instance::from_raw`, `Adapter::device_from_raw`,
//!    `wgpu::Instance::from_hal`, `Adapter::create_device_from_hal`).
//! 2. *wgpu creates them, OpenXR is told* (`XR_KHR_vulkan_enable`, the first
//!    version): ask the runtime for its extension strings, inject them
//!    through wgpu-hal's create callbacks, and pick the adapter the runtime
//!    names.
//!
//! Why the first:
//!
//! - **The runtime adds what it needs itself.** With `enable2` the runtime
//!   appends its own instance and device extensions (and may chain structures)
//!   inside the create calls. With `enable` the application must parse a
//!   space-separated string and enable each name, and a runtime that needs a
//!   feature rather than an extension has no way to say so.
//! - **The runtime picks the GPU.** The physical device comes from
//!   `xrGetVulkanGraphicsDevice2KHR`; wgpu's own adapter choice could land on
//!   a different GPU than the one the headset is attached to.
//! - **It is the standalone path.** `XR_KHR_vulkan_enable2` is the extension
//!   the Android runtimes (Meta's, Pico's, the Khronos loader's conformance
//!   path) offer and recommend; `enable` is kept only for older desktop
//!   runtimes. Nothing in this module is Windows- or SteamVR-specific; the
//!   Android-only lines are `cfg`'d and marked.
//! - wgpu 26 supports it without patches: every call above is public.
//!
//! The cost is that this module repeats a little of what wgpu-hal does when
//! it creates its own instance and device (the API version it asks for, the
//! extension and feature lists, the queue family), so a wgpu upgrade must
//! re-read `wgpu-hal/src/vulkan/instance.rs` (`Instance::init`) and
//! `adapter.rs` (`Adapter::open_with_callback`) and keep [`vulkan`] in step.
//!
//! # The loader: found at run time
//!
//! The `openxr` crate is built with its `loaded` feature (and none of
//! `static` or `linked`): the Khronos OpenXR loader is a shared library found
//! when the program starts. Why:
//!
//! - **No C++ build in the workspace.** `static` compiles the loader from
//!   source with CMake and a C++ compiler on every clean build of every
//!   workspace member that depends on this crate; CMake is not on this
//!   machine's `PATH` and a missing tool would break `cargo build --workspace`.
//! - **Android takes the same code.** A standalone build ships the Khronos
//!   loader (`libopenxr_loader.so`, the loader Meta and Pico now require) in
//!   the APK and opens it at run time: exactly [`xr::Entry::load`], plus
//!   `initialize_android_loader`. `linked` would need an import library at
//!   link time on every platform.
//! - A missing loader is a clean, reportable error at stage 1 instead of a
//!   process that will not start.
//!
//! On Windows the loader is `openxr_loader.dll`, searched for beside the
//! executable and on `PATH`, or named outright by [`LOADER_ENV`]. The loader
//! then finds the *active runtime* (SteamVR, Virtual Desktop, Meta's) through
//! the standard OpenXR mechanisms: the registered active runtime, or the
//! `XR_RUNTIME_JSON` environment variable for one process.
//!
//! # The frame loop (V2)
//!
//! [`frame_loop`] holds the loop V1's example held inline (events, wait,
//! begin, the views located late, end) as a [`frame_loop::Pacer`] a host
//! drives a frame at a time, with [`frame_loop::StandIn`] for a machine
//! with no headset; [`horizon`] draws a world-locked test pattern per eye
//! until the world is drawn in stereo (V3).
//!
//! # The controllers (V6b)
//!
//! [`controllers`] creates the controllers' action set on the instance,
//! suggests every binding table the instance knows and reads the set each
//! frame while the session is focused, as the [`crate::input`] mapper's
//! action reader.

pub mod controllers;
pub mod frame_loop;
pub mod horizon;
pub mod swapchain;
pub mod vulkan;

use std::fmt;
use std::path::{Path, PathBuf};

use ash::vk::Handle;
pub use openxr as xr;

/// The view configuration every session here uses: one view per eye.
pub const VIEW_TYPE: xr::ViewConfigurationType = xr::ViewConfigurationType::PRIMARY_STEREO;

/// Names the OpenXR loader library to open, overriding the platform's search
/// (beside the executable, then `PATH`).
pub const LOADER_ENV: &str = "MERCS_OPENXR_LOADER";

/// How far a start-up got. Each stage needs the ones before it; an error
/// names the stage it stopped at, so a run without a headset can say exactly
/// how far it went.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    /// Opening the OpenXR loader library.
    Loader,
    /// Creating the OpenXR instance on the active runtime.
    Instance,
    /// Finding a head-mounted display (`xrGetSystem`): fails with no headset.
    System,
    /// The runtime's Vulkan version range and the API version we ask for.
    VulkanRequirements,
    /// The Vulkan instance and device, created through OpenXR.
    Vulkan,
    /// wgpu adopting that instance and device.
    Wgpu,
    /// The OpenXR session bound to the device.
    Session,
    /// The eyes' swapchain, wrapped as wgpu textures.
    Swapchain,
    /// The frame loop: wait, begin, clear, end.
    Frame,
}

impl Stage {
    /// All stages, in the order a start-up reaches them.
    pub const ALL: [Stage; 9] = [
        Stage::Loader,
        Stage::Instance,
        Stage::System,
        Stage::VulkanRequirements,
        Stage::Vulkan,
        Stage::Wgpu,
        Stage::Session,
        Stage::Swapchain,
        Stage::Frame,
    ];

    /// The stage's position, from 1.
    pub fn number(self) -> usize {
        Stage::ALL.iter().position(|&s| s == self).unwrap_or(0) + 1
    }

    /// A short name for reports.
    pub fn name(self) -> &'static str {
        match self {
            Stage::Loader => "loader",
            Stage::Instance => "instance",
            Stage::System => "system",
            Stage::VulkanRequirements => "vulkan requirements",
            Stage::Vulkan => "vulkan instance and device",
            Stage::Wgpu => "wgpu adoption",
            Stage::Session => "session",
            Stage::Swapchain => "swapchain",
            Stage::Frame => "frame",
        }
    }
}

impl fmt::Display for Stage {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "stage {}/{} ({})",
            self.number(),
            Stage::ALL.len(),
            self.name()
        )
    }
}

/// A start-up or frame error, with the stage it stopped at.
#[derive(Clone, Debug)]
pub struct XrError {
    pub stage: Stage,
    pub detail: String,
}

impl XrError {
    pub fn new(stage: Stage, detail: impl Into<String>) -> Self {
        Self {
            stage,
            detail: detail.into(),
        }
    }

    /// An error from an OpenXR call, keeping the runtime's result code.
    pub fn xr(stage: Stage, call: &str, result: xr::sys::Result) -> Self {
        Self::new(stage, format!("{call} returned {result:?}"))
    }
}

impl fmt::Display for XrError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.stage, self.detail)
    }
}

impl std::error::Error for XrError {}

/// The loader path [`LOADER_ENV`] names, if it is set and not empty.
pub fn loader_path_from_env() -> Option<PathBuf> {
    std::env::var_os(LOADER_ENV)
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
}

/// Open the OpenXR loader: `path` if given, otherwise the platform's search
/// for `openxr_loader.dll` / `libopenxr_loader.so`.
pub fn load_entry(path: Option<&Path>) -> Result<xr::Entry, XrError> {
    // SAFETY: the library opened is the Khronos OpenXR loader (or a path the
    // user named as one); its exported entry points follow the OpenXR spec.
    let entry = unsafe {
        match path {
            Some(path) => xr::Entry::load_from(path),
            None => xr::Entry::load(),
        }
    }
    .map_err(|error| {
        let which = path.map_or_else(
            || "openxr_loader (platform search)".to_owned(),
            |p| p.display().to_string(),
        );
        XrError::new(
            Stage::Loader,
            format!("could not open the OpenXR loader {which}: {error}"),
        )
    })?;
    // Android: the Khronos loader must be handed the JavaVM and activity
    // before any other call.
    #[cfg(target_os = "android")]
    entry
        .initialize_android_loader()
        .map_err(|r| XrError::xr(Stage::Loader, "xrInitializeLoaderKHR", r))?;
    Ok(entry)
}

/// The OpenXR version the instance is created for. 1.0, which every runtime
/// the owner flies offers; the 1.1-only controller profiles have a 1.0 table
/// or extension beside them.
pub const API_VERSION: xr::Version = xr::Version::new(1, 0, 0);

/// The OpenXR instance on the active runtime.
pub struct Runtime {
    pub instance: xr::Instance,
    /// The runtime's own name, as it reports it ("SteamVR/OpenXR", ...).
    pub name: String,
    pub version: xr::Version,
    /// The minor of [`API_VERSION`], which decides the core profiles.
    pub api_minor: u16,
    /// The controller extensions the runtime offered and the instance
    /// enabled, of [`crate::input::EXTENSIONS`].
    pub controller_extensions: Vec<&'static str>,
}

impl Runtime {
    /// Create the instance with `XR_KHR_vulkan_enable2`, which this crate
    /// needs (see the module docs), and every controller extension the
    /// runtime offers that a binding table needs.
    pub fn create(entry: &xr::Entry, application_name: &str) -> Result<Self, XrError> {
        let available = entry.enumerate_extensions().map_err(|r| {
            XrError::xr(Stage::Instance, "xrEnumerateInstanceExtensionProperties", r)
        })?;
        if !available.khr_vulkan_enable2 {
            return Err(XrError::new(
                Stage::Instance,
                "the active runtime does not offer XR_KHR_vulkan_enable2",
            ));
        }
        let mut enabled = xr::ExtensionSet::default();
        enabled.khr_vulkan_enable2 = true;
        let controller_extensions = controllers::offered(&available);
        controllers::enable(&mut enabled, &controller_extensions);
        #[cfg(target_os = "android")]
        {
            enabled.khr_android_create_instance = true;
        }
        let instance = entry
            .create_instance(
                &xr::ApplicationInfo {
                    application_name,
                    application_version: 0,
                    engine_name: "OpenMercs",
                    engine_version: 0,
                    api_version: API_VERSION,
                },
                &enabled,
                &[],
            )
            .map_err(|r| XrError::xr(Stage::Instance, "xrCreateInstance", r))?;
        let properties = instance
            .properties()
            .map_err(|r| XrError::xr(Stage::Instance, "xrGetInstanceProperties", r))?;
        Ok(Self {
            instance,
            name: properties.runtime_name,
            version: properties.runtime_version,
            api_minor: API_VERSION.minor(),
            controller_extensions,
        })
    }

    /// Find the head-mounted display. Without a headset the runtime answers
    /// `ERROR_FORM_FACTOR_UNAVAILABLE` here.
    pub fn headset(&self) -> Result<Headset, XrError> {
        let instance = &self.instance;
        let system = instance
            .system(xr::FormFactor::HEAD_MOUNTED_DISPLAY)
            .map_err(|r| XrError::xr(Stage::System, "xrGetSystem", r))?;
        let properties = instance
            .system_properties(system)
            .map_err(|r| XrError::xr(Stage::System, "xrGetSystemProperties", r))?;
        let views = instance
            .enumerate_view_configuration_views(system, VIEW_TYPE)
            .map_err(|r| XrError::xr(Stage::System, "xrEnumerateViewConfigurationViews", r))?;
        if views.len() != 2 {
            return Err(XrError::new(
                Stage::System,
                format!("primary stereo reports {} views, not 2", views.len()),
            ));
        }
        let blend_modes = instance
            .enumerate_environment_blend_modes(system, VIEW_TYPE)
            .map_err(|r| XrError::xr(Stage::System, "xrEnumerateEnvironmentBlendModes", r))?;
        let blend_mode = choose_blend_mode(&blend_modes).ok_or_else(|| {
            XrError::new(Stage::System, "the runtime lists no environment blend mode")
        })?;
        Ok(Headset {
            system,
            name: properties.system_name,
            views,
            blend_mode,
        })
    }
}

/// The headset the runtime found.
pub struct Headset {
    pub system: xr::SystemId,
    pub name: String,
    /// One per eye, left first.
    pub views: Vec<xr::ViewConfigurationView>,
    pub blend_mode: xr::EnvironmentBlendMode,
}

impl Headset {
    /// The size one eye's image is drawn at: the runtime's recommended size,
    /// the larger of the two eyes' if they differ, so one array swapchain
    /// serves both.
    pub fn eye_extent(&self) -> (u32, u32) {
        eye_extent(&self.views)
    }
}

fn eye_extent(views: &[xr::ViewConfigurationView]) -> (u32, u32) {
    views.iter().fold((0, 0), |(w, h), v| {
        (
            w.max(v.recommended_image_rect_width),
            h.max(v.recommended_image_rect_height),
        )
    })
}

/// Opaque if the runtime offers it (every VR headset does); otherwise the
/// runtime's first, which is its preferred.
fn choose_blend_mode(modes: &[xr::EnvironmentBlendMode]) -> Option<xr::EnvironmentBlendMode> {
    if modes.contains(&xr::EnvironmentBlendMode::OPAQUE) {
        Some(xr::EnvironmentBlendMode::OPAQUE)
    } else {
        modes.first().copied()
    }
}

/// The OpenXR session on the shared device, with the space its views are
/// located in. Drop it before [`vulkan::SharedDevice`]: the runtime may touch
/// the device until the session is destroyed.
pub struct Session {
    pub session: xr::Session<xr::Vulkan>,
    pub frame_waiter: xr::FrameWaiter,
    pub frame_stream: xr::FrameStream<xr::Vulkan>,
    /// The `LOCAL` space: seated, its origin at the head's position when the
    /// session began (or was last recentred).
    pub space: xr::Space,
}

impl Session {
    /// Bind a session to the device [`vulkan::SharedDevice::create`] made.
    pub fn create(
        runtime: &Runtime,
        headset: &Headset,
        device: &vulkan::SharedDevice,
    ) -> Result<Self, XrError> {
        let raw = device.raw();
        // SAFETY: the handles are the instance, physical device and device
        // OpenXR itself created for this system (`vulkan::SharedDevice`), and
        // they outlive the session as long as the caller drops this first.
        let (session, frame_waiter, frame_stream) = unsafe {
            runtime.instance.create_session::<xr::Vulkan>(
                headset.system,
                &xr::vulkan::SessionCreateInfo {
                    instance: raw.instance.as_raw() as usize as _,
                    physical_device: raw.physical_device.as_raw() as usize as _,
                    device: raw.device.as_raw() as usize as _,
                    queue_family_index: raw.queue_family_index,
                    queue_index: raw.queue_index,
                },
            )
        }
        .map_err(|r| XrError::xr(Stage::Session, "xrCreateSession", r))?;
        let space = session
            .create_reference_space(xr::ReferenceSpaceType::LOCAL, xr::Posef::IDENTITY)
            .map_err(|r| XrError::xr(Stage::Session, "xrCreateReferenceSpace", r))?;
        Ok(Self {
            session,
            frame_waiter,
            frame_stream,
            space,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn view(w: u32, h: u32) -> xr::ViewConfigurationView {
        xr::ViewConfigurationView {
            recommended_image_rect_width: w,
            max_image_rect_width: w * 2,
            recommended_image_rect_height: h,
            max_image_rect_height: h * 2,
            recommended_swapchain_sample_count: 1,
            max_swapchain_sample_count: 4,
        }
    }

    #[test]
    fn stages_number_in_order() {
        for (i, stage) in Stage::ALL.iter().enumerate() {
            assert_eq!(stage.number(), i + 1);
        }
        assert_eq!(Stage::System.to_string(), "stage 3/9 (system)");
    }

    #[test]
    fn a_missing_loader_stops_at_stage_one() {
        let path = Path::new("no-such-dir/openxr_loader_missing.dll");
        let error = load_entry(Some(path))
            .err()
            .expect("a missing file must fail");
        assert_eq!(error.stage, Stage::Loader);
        assert!(error.detail.contains("openxr_loader_missing"), "{error}");
    }

    #[test]
    fn eye_extent_takes_the_larger_eye() {
        assert_eq!(
            eye_extent(&[view(2016, 2240), view(2016, 2240)]),
            (2016, 2240)
        );
        assert_eq!(
            eye_extent(&[view(1000, 1200), view(1100, 1150)]),
            (1100, 1200)
        );
    }

    #[test]
    fn blend_mode_prefers_opaque() {
        use xr::EnvironmentBlendMode as B;
        assert_eq!(
            choose_blend_mode(&[B::ADDITIVE, B::OPAQUE]),
            Some(B::OPAQUE)
        );
        assert_eq!(choose_blend_mode(&[B::ALPHA_BLEND]), Some(B::ALPHA_BLEND));
        assert_eq!(choose_blend_mode(&[]), None);
    }
}
