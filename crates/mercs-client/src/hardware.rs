//! The hardware device: `mercs_render::device::Device` over `wgpu`.
//!
//! **Milestones 2 and 3 of [the GPU plan](../../../docs/PLAN_GPU_PORT.md)**,
//! under [ADR 0015](../../../docs/decisions/0015-hardware-rendering.md). The
//! submission stage in `mercs_render::submit` hands this device the same
//! fans it hands the software rasteriser — screen-space vertices in one of
//! four modes with a depth policy — and this device draws them as a GPU
//! draws: batched by pipeline into one vertex buffer a pass, replayed in
//! submission order through one render pass per boundary, the four modes
//! as pipelines over one shader whose recovered constants are substituted
//! from `mercs_render`'s own definitions (`device.wgsl`). The software
//! device's three fill choices — the sprite run fill, the quarter-resolution
//! glow layer and the coarse pane — are its own and are not here; a sprite
//! is two triangles, a glow is eight blended ones at full resolution, and
//! the pane's step is ignored, as the plan's section 5 says.
//!
//! **The frame is a texture, and the tail is four passes over it**
//! (`tail.wgsl`). The world's passes draw into one of two frame textures;
//! the palette flash reads that one back through the read-back table's
//! cells into the other, or the analytic fade blends it towards one
//! constant there; the radar plan and the panes are viewports of a
//! second pass over the result; the HUD, drawn on the CPU into a
//! transparent layer, is uploaded and composited premultiplied as one
//! full-screen triangle; and `present` copies the finished frame to the
//! window's surface, or the harness reads it back. Each boundary and each
//! tail pass is its own submission, because a buffer written twice before
//! one submission holds only the second write.
//!
//! **The whole bring-up is the probe.** Instance, adapter, device, surface,
//! both shaders' compilation and every pipeline the stage's shapes and the
//! tail need are made inside one error scope; any failure is a rejection
//! with its reason and the client runs on the software rasteriser. The
//! probe runs with no window too — [`probe`] and [`Hardware::headless`].
//!
//! **What the vertex is.** `DeviceVertex` as bytes, 36 of them, in its
//! `repr(C)` order; the layout table below and the shader's unpacking are
//! pinned to `offset_of!` by a test, so the record cannot drift from the
//! struct.
//!
//! **The texture filter is chosen at bring-up** ([`TextureFilter`]): the
//! recovered nearest fetch over images uploaded as bytes, or, under
//! `MERCS_TEXTURE_FILTER=linear`, the same images uploaded filterable with a
//! sampler and the shader's other `fetch` — the Enhanced lever of the plan's
//! section 13, a second image set and a shader variant rather than a sampler
//! swap, because the modulation's integer shift needs the bytes.
//!
//! `wgpu` honours its own `WGPU_BACKEND` and `WGPU_POWER_PREF` variables
//! through [`wgpu::InstanceDescriptor::from_env_or_default`], which is kept
//! so a backend can be forced for diagnosis without a code change.

use crate::hardware::pipeline_cache::CachedPipelines as _;
use std::collections::HashMap;
use std::fmt;
use std::num::NonZeroU64;
use std::ops::Range;
use std::sync::Arc;

use mercs_render::device::{
    ClipRect, DepthPolicy, Device, DeviceVertex, Mode, QuadRun, Submission, TextureHandle,
    VertexShading, Viewport, fan,
};
use mercs_render::overlay::Rect;
use mercs_render::palette::{DisplayPalette, PaletteRemap, READ_BACK_BITS, Transition, Vignette};
use mercs_render::raster::{
    DEVICE_DEPTH_STEP, DrawStats, Framebuffer, GLOW_DEPTH_STEPS, SHADOW_DEPTH_STEPS,
};
use mercs_render::texture::Texture;
use winit::window::Window;

/// The recovered HUD drawn by the device; see `docs/PLAN_GPU_HUD.md`.
#[path = "hardware/hud.rs"]
pub mod hud;

/// Experimental world-space shell renderer; the recovered device path is unchanged.
#[path = "hardware/shell_world.rs"]
pub mod shell_world;

/// The title's live backdrop; see `crate::title_scene`.
#[path = "hardware/title_backdrop.rs"]
pub mod title_backdrop;

/// The remade Mechs' mission pipeline; see ADR 0043.
#[path = "hardware/remade.rs"]
pub mod remade;

/// A remade chassis's cockpit interior; see ADR 0044.
#[path = "hardware/interior.rs"]
pub mod interior;

/// The Enhanced HUD's instrument canvas; see `docs/PLAN_ENHANCED_HUD.md`.
#[path = "hardware/instrument.rs"]
pub mod instrument;

/// The dash's 3D model, the Enhanced HUD's E5.
#[path = "hardware/doll.rs"]
pub mod doll;

/// The profile's per-pass GPU timers, the Enhanced world plan's B1.
#[path = "hardware/gpu_timer.rs"]
pub mod gpu_timer;

/// The device's counts of a frame's work for the ground tally, L12c.
#[path = "hardware/gpu_counts.rs"]
pub mod gpu_counts;

/// Every wait on the GPU ends by a deadline; H1 of the Enhanced world's wave 2.
/// The module is `mercs_xr`'s, shared with the VR crate.
pub use mercs_xr::gpu_wait;

/// The mission world resident on the GPU, stream F's F1;
/// `MERCS_WORLD_RENDERER=gpu`.
#[path = "hardware/world.rs"]
pub mod world;

/// What a remade sheet's draw says of its own surface (ADR 0211).
#[path = "hardware/sheet_surface.rs"]
pub mod sheet_surface;

/// The mountains' materials and their foot, as candidates behind a lever
/// (lane mountain-materials; a look, off by default).
#[path = "hardware/mountain_look.rs"]
pub mod mountain_look;

/// A frame's views handed on, and multiview measured, stream F's F5.
#[path = "hardware/views.rs"]
pub mod views;

/// The images' Enhanced look, stream F's F4: mips and linear light,
/// `MERCS_TEXTURE_MIPS` and `MERCS_LIGHT_SPACE`.
#[path = "hardware/image_look.rs"]
pub mod image_look;

/// The GPU world's material slots, stream F's F4.
#[path = "hardware/world_materials.rs"]
pub mod world_materials;

/// The ground's noise baked (item 17), `MERCS_GROUND_NOISE`.
#[path = "hardware/ground_noise.rs"]
pub mod ground_noise;
/// The path the relief ground's variants take (ADR 0146),
/// `MERCS_TERRAIN_VARIETY_PATH`.
#[path = "hardware/variety_path.rs"]
pub mod variety_path;

/// The material maps block compressed (ADR 0047 decision 10),
/// `MERCS_TEXTURE_COMPRESSION`.
#[path = "hardware/compression.rs"]
pub mod compression;

/// The stage's actor images dressed with their remade albedo, stream T's T4a.
#[path = "hardware/stage_albedo.rs"]
pub mod stage_albedo;

/// sol1's billboard drawn from its strokes on the stage, wave 5's P12.
#[path = "hardware/stage_strokes.rs"]
pub mod stage_strokes;

/// The foliage's cells drawn from what the device holds (ADR 0209).
#[path = "hardware/foliage.rs"]
pub mod foliage;

/// The device's shaders written as SPIR-V for a vendor's offline compiler
/// (a test only, ignored).
#[cfg(all(test, feature = "instruments"))]
#[path = "hardware/shader_dump.rs"]
mod shader_dump;

/// Copies of one mesh drawn instanced, stream F's F6 (the dressing's hook).
#[path = "hardware/instanced.rs"]
pub mod instanced;

/// The street lamps lighting the dressing and the Mechs (the city uplift).
#[path = "hardware/lamp_light.rs"]
pub mod lamp_light;

/// The point lights culled per ground tile and per prop copy, exactly (ADR 0147).
#[path = "hardware/light_cull.rs"]
pub mod light_cull;

/// The craters' field baked about the eye for the relief ground (ADR 0125's cost).
#[path = "hardware/crater_bake.rs"]
pub mod crater_bake;
/// The craters' buffer the ground's look reads (ADR 0125).
#[path = "hardware/craters.rs"]
pub mod craters;
/// The building holes' buffer the world's faces read (ADR 0125).
#[path = "hardware/holes.rs"]
pub mod holes;
/// A terrain drawn by tiles, stream F's F6 (the ground relief's hook).
#[path = "hardware/terrain.rs"]
pub mod terrain;

/// The remade sky, stream T's T5.
#[path = "hardware/sky.rs"]
pub mod sky;

/// The Enhanced plumes of smoke and fire, item 9.
#[path = "hardware/plumes.rs"]
pub mod plumes;
/// The particles' resolution: Full, Half or Dynamic (ADR 0145).
#[path = "hardware/plumes_dynamic.rs"]
pub mod plumes_dynamic;
/// The river's water, item 11.
#[path = "hardware/water.rs"]
pub mod water;

/// The window as the headset's mirror, stream V's V3.
#[path = "hardware/mirror.rs"]
pub mod mirror;

/// The window's surface lent to the thread that draws the loading picture
/// (macOS).
#[path = "hardware/lent_surface.rs"]
pub(crate) mod lent_surface;
#[path = "hardware/vr_panel.rs"]
mod vr_panel;

/// Modern shadows under Enhanced, N18: one shadow map a frame.
#[path = "hardware/shadow_map.rs"]
pub mod shadow_map;

/// The thermal view through the cockpit's glass, wave 5's B12.
#[path = "hardware/thermal_glass.rs"]
pub mod thermal_glass;

/// The scene at a share of the frame's size, the render scale (ADR 0186);
/// `MERCS_RENDER_SCALE`.
#[path = "hardware/scale_dynamic.rs"]
pub mod scale_dynamic;
#[path = "hardware/scene_scale.rs"]
pub mod scene_scale;

/// The scene anti-aliased, SMAA 1x (ADR 0187); `MERCS_ANTI_ALIASING`.
#[path = "hardware/smaa.rs"]
pub mod smaa;

/// Bloom in flight (ADR 0230, Enhanced); `MERCS_BLOOM`.
#[path = "hardware/bloom.rs"]
pub mod bloom;

/// The bloom's lights reflected on wet ground and water (ADR 0262,
/// Enhanced); `MERCS_SHEEN=off` disables it.
#[path = "hardware/sheen.rs"]
pub mod sheen;

/// The remade Mechs' own light and the heat's shimmer (ADR 0233, Enhanced);
/// `MERCS_MECH_EYES`, `MERCS_HEAT_GLOW`, `MERCS_HEAT_SHIMMER`.
#[path = "hardware/mech_glow.rs"]
pub mod mech_glow;

/// A Mech's reactor going up, as a shockwave (ADR 0289, Enhanced):
/// `MERCS_SHOCKWAVE`.
#[path = "hardware/shockwave.rs"]
pub mod shockwave;

/// Lights on the remade Mechs (ADR 0261, Enhanced): `MERCS_MECH_LIGHTS`.
#[path = "hardware/mech_lights.rs"]
pub mod mech_lights;

/// The pipelines' compiled code kept on disk (`MERCS_PIPELINE_CACHE`).
#[path = "hardware/pipeline_cache.rs"]
pub mod pipeline_cache;

/// A frame's render passes counted (`MERCS_PASS_CENSUS`).
#[path = "hardware/pass_census.rs"]
pub mod pass_census;

/// `MERCS_RENDERER=software|hardware`.
pub const RENDERER_ENV: &str = "MERCS_RENDERER";
/// `MERCS_HARDWARE_PROBE=refuse` makes the probe fail, to exercise the
/// fallback.
pub const PROBE_ENV: &str = "MERCS_HARDWARE_PROBE";
/// `MERCS_HEADLESS_ADAPTER=fallback` asks `wgpu` for its fallback adapter,
/// the software one where the platform has one.
pub const ADAPTER_ENV: &str = "MERCS_HEADLESS_ADAPTER";
/// `MERCS_VSYNC=off` presents without waiting for the display, for a
/// frame-rate measurement; the default waits.
pub const VSYNC_ENV: &str = "MERCS_VSYNC";
/// `MERCS_TEXTURE_FILTER=linear` filters the images, the Enhanced lever of
/// the plan's section 13; the default is the nearest fetch both backends
/// draw. See [`TextureFilter`].
pub const TEXTURE_FILTER_ENV: &str = "MERCS_TEXTURE_FILTER";

/// **This machine's graphics settings** (the Options page's Graphics tab,
/// `graphics.json` beside the saves), which the client hands the device
/// before any window opens: the word each of [`RENDERER_ENV`],
/// [`TEXTURE_FILTER_ENV`] and [`VSYNC_ENV`] would give. A lever set in the
/// environment still wins. Kept here, not read from the settings file, because
/// the examples include this file by path.
static MACHINE: std::sync::Mutex<[Option<&'static str>; 3]> = std::sync::Mutex::new([None; 3]);

/// Set this machine's renderer, texture filter and vertical sync, as the
/// levers spell them (`hardware`/`software`, `linear`/`nearest`, `on`/`off`).
pub fn set_machine_defaults(renderer: &'static str, filter: &'static str, vsync: &'static str) {
    if let Ok(mut machine) = MACHINE.lock() {
        *machine = [Some(renderer), Some(filter), Some(vsync)];
    }
}

/// A lever's word, or this machine's where the lever is not set.
fn lever_or_machine(lever: &str, slot: usize) -> Option<String> {
    std::env::var(lever).ok().or_else(|| {
        MACHINE
            .lock()
            .ok()
            .and_then(|machine| machine[slot])
            .map(str::to_owned)
    })
}

/// The shaders, as templates with a `{{NAME}}` hole for each recovered
/// constant. See [`shader_source`] and [`tail_source`].
const SHADER_TEMPLATE: &str = include_str!("device.wgsl");
const TAIL_TEMPLATE: &str = include_str!("tail.wgsl");

/// The device vertex's stride: the 36 bytes of [`DeviceVertex`].
pub const VERTEX_STRIDE: usize = 36;

/// The bytes of the slot the shader reads: two `vec2<f32>` and two
/// `vec4<f32>`, then the stage's shadow terms (N18,
/// [`shadow_map::stage_floats`]): four `vec4<f32>` and a `ShadowTerms`.
const UNIFORM_SIZE: u64 = 48 + 64 + mercs_render::shadow::TERMS_BYTES;
/// Each viewport's uniforms take one slot of this many bytes: the size read,
/// at the dynamic-offset alignment every adapter allows (512 until the
/// terms carried a blast's cube, 2026-10-28).
const UNIFORM_SLOT: u64 = UNIFORM_SIZE.div_ceil(256) * 256;

/// The format every image is uploaded in under the nearest fetch: bytes, so
/// the modulation shift runs on the texel's own integers.
const IMAGE_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Uint;
/// The format the images take under the linear filter: the same bytes as a
/// filterable texture, so a sampler can blend them.
const FILTERED_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
/// The frame textures', the layer's and the lookup's format, which reads
/// back in the framebuffer's own byte order.
const FRAME_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
const DEPTH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;

/// Which renderer the client was asked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Renderer {
    /// The period option: `mercs_render::software`, presented through
    /// `softbuffer`.
    Software,
    /// The `wgpu` device, the default.
    Hardware,
}

impl Renderer {
    /// The lever. Hardware is the default, as the plan's section 6 has it;
    /// `software` names the period option.
    #[must_use]
    pub fn from_env() -> Self {
        Self::choose(lever_or_machine(RENDERER_ENV, 0).as_deref())
    }

    fn choose(value: Option<&str>) -> Self {
        match value {
            Some(v) if v.eq_ignore_ascii_case("software") => Self::Software,
            _ => Self::Hardware,
        }
    }
}

/// How the hardware device fetches a texel, fixed at bring-up.
///
/// **Nearest is the law both backends draw** — the original asks its
/// device for linear filtering and for mip-mapping, and what a device did
/// across a transparency key was never read, so the project draws nearest
/// and unreduced (the plan's section 5). **Linear is the Enhanced lever**
/// of section 13: the same images uploaded filterable, a sampler that wraps
/// and blends, and the shader's other `fetch`, with the modulation in
/// float. It is chosen once, because the image set and the shader differ,
/// not a sampler swap. The comparison harness's textured scenes all move
/// with it on, which is what the lever is for; the verdict is taken with it
/// off.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TextureFilter {
    /// The recovered fetch: the texel under the point, its bytes.
    Nearest,
    /// The four texels about the point, blended. Enhanced.
    #[default]
    Linear,
}

impl TextureFilter {
    /// **Linear is the default**, 2026-09-09, on the owner's flight: the plan's
    /// section 13 put the filter to him with *a yes makes it the hardware
    /// default* as the stated consequence, and the yes came back. The lever is
    /// `MERCS_TEXTURE_FILTER=nearest`, which restores the device this project
    /// flew before — the fetch on the texel's own bytes, with no blend across
    /// a colour key.
    ///
    /// It reaches the hardware device alone. The software rasteriser has no
    /// filtered path and does not read this.
    #[must_use]
    pub fn from_env() -> Self {
        Self::choose(lever_or_machine(TEXTURE_FILTER_ENV, 1).as_deref())
    }

    fn choose(value: Option<&str>) -> Self {
        match value {
            Some(v) if v.eq_ignore_ascii_case("nearest") => Self::Nearest,
            _ => Self::Linear,
        }
    }

    /// The shader variant's marker name, and the label the report prints.
    const fn name(self) -> &'static str {
        match self {
            Self::Nearest => "nearest",
            Self::Linear => "linear",
        }
    }

    /// The format the images go up in.
    const fn format(self) -> wgpu::TextureFormat {
        match self {
            Self::Nearest => IMAGE_FORMAT,
            Self::Linear => FILTERED_FORMAT,
        }
    }
}

/// What the probe found, for the start-up line and the self-test.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AdapterReport {
    pub name: String,
    pub backend: String,
    pub device_type: String,
    /// Whether the fallback adapter was asked for, and so whether this is
    /// the platform's software adapter.
    pub fallback: bool,
    /// The target's colour format: the surface's, or the headless texture's.
    pub surface_format: Option<String>,
    /// How many pipelines the probe built from the compiled shaders.
    pub pipelines: usize,
    /// The texture filter the device was brought up with.
    pub filter: TextureFilter,
}

impl fmt::Display for AdapterReport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{}, {} ({}{})",
            self.backend,
            self.name,
            self.device_type,
            if self.fallback {
                ", fallback adapter"
            } else {
                ""
            }
        )?;
        if let Some(format) = &self.surface_format {
            write!(f, ", surface {format}")?;
        }
        if self.pipelines > 0 {
            write!(f, ", {} pipelines", self.pipelines)?;
        }
        if self.filter == TextureFilter::Linear {
            write!(
                f,
                ", linear texture filter (Enhanced, {TEXTURE_FILTER_ENV}=linear)"
            )?;
        }
        Ok(())
    }
}

/// Drive a `wgpu` future to completion on this thread, giving up at the
/// deadline; see [`gpu_wait::block_on_within`].
/// **A lever with Android's default** (the owner, 2026-11-29: the phone's
/// measured levers on by default there, the desktop as before): unset or
/// empty, `android` (the build's platform); else whether the value is the
/// lever's word for on (`on`, `filtered`, `lean`), any other word off.
#[must_use]
pub fn lever_or_android(value: Option<&str>, word: &str, android: bool) -> bool {
    match value.map(str::trim) {
        None | Some("") => android,
        Some(value) => value.eq_ignore_ascii_case(word),
    }
}

/// Whether this build is Android's, for [`lever_or_android`].
pub const ANDROID: bool = cfg!(target_os = "android");

fn block_on<F: Future>(future: F) -> F::Output {
    gpu_wait::or_give_up(gpu_wait::block_on_within(
        "resolving a device request",
        future,
        gpu_wait::deadline(),
    ))
}

fn refused() -> Result<(), String> {
    match std::env::var(PROBE_ENV) {
        Ok(value) if value.eq_ignore_ascii_case("refuse") => Err(format!("{PROBE_ENV}=refuse")),
        _ => Ok(()),
    }
}

fn fallback_requested() -> bool {
    std::env::var(ADAPTER_ENV).is_ok_and(|value| value.eq_ignore_ascii_case("fallback"))
}

/// **`MERCS_LATE_ACQUIRE=on|off`** (the M2, 2026-11-30, the owner: "60 fps
/// is what we should be targeting on this mac"): the window's image asked
/// for at the frame's present, not at its start. The frame is drawn into the
/// device's own textures and only the last copy needs the image; asked for
/// at the start, the frame waited there for the display's refresh (about
/// 12 ms under vsync) before a command was recorded, so the CPU's 5 ms and
/// the GPU's 15.7 ms ran one after the other, missed the next refresh and
/// were shown at 33 ms: about 40 frames a second where the GPU alone gives
/// 63. Asked for at the present, the frame's work goes to the GPU at once and
/// overlaps the last frame's wait for its refresh. On by default on macOS;
/// elsewhere off, the image asked for at the start as before.
#[must_use]
pub fn late_acquire() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| {
        match std::env::var("MERCS_LATE_ACQUIRE")
            .ok()
            .as_deref()
            .map(str::trim)
        {
            Some(v) if v.eq_ignore_ascii_case("off") => false,
            Some(v) if v.eq_ignore_ascii_case("on") => true,
            _ => cfg!(target_os = "macos"),
        }
    })
}

/// **`MERCS_TAIL_LOAD=clear|load`** (the Mali lane's second session): a
/// tail pass that writes every pixel of its target (the blit to the window,
/// the flash's remap, the fade, the heat's edge) begins by clearing it
/// rather than loading what was there. The pixels are the same (the
/// desktop's 27 self-test stills to the byte); a tile-based GPU no longer
/// reads the whole target into its tiles first. Unset: loaded as ever, and
/// **cleared on Android**, where the blit's row fell from 0.38 ms to 0.31.
/// (A whole frame loaded or stored is about a tenth of a millisecond on the
/// owner's phone: the world's depth left unstored, tried beside this,
/// measured nothing and was taken out.)
pub const TAIL_LOAD_LEVER: &str = "MERCS_TAIL_LOAD";

fn tail_load_cleared() -> bool {
    static READ: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *READ.get_or_init(|| tail_load_cleared_of(std::env::var(TAIL_LOAD_LEVER).ok().as_deref()))
}

/// [`TAIL_LOAD_LEVER`]'s word: `clear` or `load`; unset or any other, the
/// platform's.
fn tail_load_cleared_of(word: Option<&str>) -> bool {
    match word.map(|w| w.trim().to_ascii_lowercase()).as_deref() {
        Some("clear") => true,
        Some("load") => false,
        _ => cfg!(target_os = "android"),
    }
}

/// Whether frames wait for the display ([`present_mode`]), for the
/// performance overlay.
#[must_use]
pub fn vsync_on() -> bool {
    present_mode() == wgpu::PresentMode::Fifo
}

/// `MERCS_VSYNC=off` asks for a present mode that does not wait for the
/// display; `wgpu`'s `AutoNoVsync` picks the one the surface has.
fn present_mode() -> wgpu::PresentMode {
    match lever_or_machine(VSYNC_ENV, 2) {
        Some(value) if value.eq_ignore_ascii_case("off") => wgpu::PresentMode::AutoNoVsync,
        _ => wgpu::PresentMode::Fifo,
    }
}

fn instance() -> wgpu::Instance {
    #[cfg(test)]
    test_gate::share();
    gpu_wait::bounded("starting the GPU", gpu_wait::bring_up_deadline(), || {
        wgpu::Instance::new(&wgpu::InstanceDescriptor::from_env_or_default())
    })
}

fn report_of(adapter: &wgpu::Adapter, fallback: bool, filter: TextureFilter) -> AdapterReport {
    let info = adapter.get_info();
    AdapterReport {
        name: info.name,
        backend: format!("{:?}", info.backend),
        device_type: format!("{:?}", info.device_type),
        fallback,
        surface_format: None,
        pipelines: 0,
        filter,
    }
}

fn request_adapter(
    instance: &wgpu::Instance,
    surface: Option<&wgpu::Surface<'_>>,
) -> Result<(wgpu::Adapter, bool), String> {
    let fallback = fallback_requested();
    // The desktop launcher's explicit pick. Preserve the headless
    // fallback lever and let unplugged adapters fall back to auto.
    if !fallback
        && let Ok(name) = std::env::var("MERCS_ADAPTER")
        && !name.is_empty()
    {
        let chosen = gpu_wait::bounded(
            "looking up the selected adapter",
            gpu_wait::bring_up_deadline(),
            || {
                instance
                    .enumerate_adapters(wgpu::Backends::all())
                    .into_iter()
                    .find(|a| {
                        a.get_info().name == name
                            && surface.is_none_or(|s| a.is_surface_supported(s))
                    })
            },
        );
        if let Some(adapter) = chosen {
            crate::reporting::note_adapter(&adapter.get_info());
            return Ok((adapter, false));
        }
        eprintln!("adapter {name:?} unavailable, selecting automatically");
    }
    // The request does its work in the call, before `block_on` polls it.
    gpu_wait::bounded("finding an adapter", gpu_wait::bring_up_deadline(), || {
        block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::from_env().unwrap_or_default(),
            force_fallback_adapter: fallback,
            compatible_surface: surface,
        }))
    })
    .map(|adapter| {
        // The log's line for it (ADR 0195), before anything is built on it.
        crate::reporting::note_adapter(&adapter.get_info());
        (adapter, fallback)
    })
    .map_err(|error| format!("no adapter: {error}"))
}

/// **A device made elsewhere, for the hardware device to draw on** (V3): a
/// VR session's, made through OpenXR (or the stand-in's), so the window and
/// the headset's eyes are drawn on one device. Its features should include
/// [`gpu_timer::wanted`]'s where the GPU has them, as [`request_device`]
/// asks.
pub struct Adopted {
    pub instance: wgpu::Instance,
    pub adapter: wgpu::Adapter,
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
}

/// How many sampled textures a stage the client asks its device for: what
/// the lit foot needs where the adapter has that many, else wgpu's default
/// (never fewer, never more than the look needs); one more for the road's
/// snow's bake beside it where the adapter has that (ADR 0252's third
/// amendment).
fn sampled_textures(adapter: u32) -> u32 {
    let default = wgpu::Limits::default().max_sampled_textures_per_shader_stage;
    if adapter >= sheet_surface::BAKE_TEXTURES {
        sheet_surface::BAKE_TEXTURES.max(default)
    } else if adapter >= mountain_look::LIT_TEXTURES {
        mountain_look::LIT_TEXTURES.max(default)
    } else {
        default
    }
}

fn request_device(adapter: &wgpu::Adapter) -> Result<(wgpu::Device, wgpu::Queue), String> {
    // **The adapter's own ceilings on a buffer's size**, past wgpu's
    // defaults (256 MB a buffer, 128 MB a storage binding): the world's
    // remade assets (W4) put a mission's vertices past them. Nothing else
    // changes; a world past even these is refused at upload.
    let adapter_limits = adapter.limits();
    // A dual-format device must request the format shipped for this platform.
    let textures = compression::texture_features(adapter.features(), cfg!(target_os = "android"));
    let made = block_on(adapter.request_device(&wgpu::DeviceDescriptor {
        label: Some("mercs-client"),
        // The timers' features, and where the GPU has them block
        // compression (`compression`) and early depth tests (the terrain's
        // `conservative`), each asked of the device before it is used.
        required_features: gpu_timer::wanted(adapter)
            | gpu_counts::wanted(adapter)
            | plumes::f16_features(adapter)
            | pipeline_cache::wanted(adapter)
            | textures
            | (adapter.features() & wgpu::Features::SHADER_EARLY_DEPTH_TEST),
        required_limits: wgpu::Limits {
            max_buffer_size: adapter_limits.max_buffer_size,
            max_storage_buffer_binding_size: adapter_limits.max_storage_buffer_binding_size,
            // **Room for the textures a mountain's foot is lit by**
            // (`mountain_look::LIT_TEXTURES`: the world's fragment stage
            // sampled wgpu's default of 16 already), where the adapter has
            // it; where it has not, the default, and the foot is lit flat.
            max_sampled_textures_per_shader_stage: sampled_textures(
                adapter_limits.max_sampled_textures_per_shader_stage,
            ),
            ..wgpu::Limits::default()
        },
        ..wgpu::DeviceDescriptor::default()
    }))
    .map_err(|error| format!("no device: {error}"))?;
    compression::note_device(made.0.features());
    Ok(made)
}

/// Keep one of a template's variant blocks. A block opens with a line
/// `//{{name}}` and runs to the next marker; `//{{end}}` closes the set and
/// what follows is common again. Lines outside any block are kept.
fn select_variant(template: &str, keep: &str) -> String {
    let mut out = String::with_capacity(template.len());
    let mut keeping = true;
    for line in template.lines() {
        if let Some(name) = line
            .trim()
            .strip_prefix("//{{")
            .and_then(|rest| rest.strip_suffix("}}"))
        {
            keeping = name == "end" || name == keep;
            continue;
        }
        if keeping {
            out.push_str(line);
            out.push('\n');
        }
    }
    out
}

/// The device shader for one texture filter, with every recovered constant
/// substituted from `mercs_render`'s definitions: the depth step from
/// [`DEVICE_DEPTH_STEP`], the modulation shift from [`DeviceVertex::FULL`].
/// The shadow's and the glow's alphas travel in the vertex the stage
/// builds, so the shader has no use for them. A constant that changes in
/// Rust changes here on the next build; the template has no literal that
/// names a recovered quantity.
#[must_use]
pub fn shader_source(filter: TextureFilter) -> String {
    let full = DeviceVertex::FULL;
    debug_assert!(full.is_power_of_two(), "the modulation is a shift");
    select_variant(SHADER_TEMPLATE, filter.name())
        .replace("{{DEVICE_DEPTH_STEP}}", &format!("{DEVICE_DEPTH_STEP:e}"))
        .replace(
            "{{MODULATION_SHIFT}}",
            &format!("{}u", full.trailing_zeros()),
        )
        + shadow_map::TERMS
}

/// The tail shader with the read-back cell's width substituted from
/// [`READ_BACK_BITS`], so the flash keys a pixel to the cell
/// `PaletteRemap::cell_of` keys it to.
#[must_use]
pub fn tail_source() -> String {
    TAIL_TEMPLATE.replace("{{READ_BACK_BITS}}", &format!("{READ_BACK_BITS}u"))
}

/// Append one vertex as the shader reads it: [`DeviceVertex`]'s `repr(C)`
/// bytes, the one padding byte zero. Laid out in one record and appended
/// once (2026-10-12): every submission's every corner comes through here,
/// a missile trail's particles by the ten thousand for each eye, and twelve
/// appends a vertex was most of their cost.
fn encode_vertex(v: &DeviceVertex, out: &mut Vec<u8>) {
    out.extend_from_slice(&vertex_record(v));
}

/// One vertex's record, as [`encode_vertex`] appends it.
fn vertex_record(v: &DeviceVertex) -> [u8; VERTEX_STRIDE] {
    let mut bytes = [0u8; VERTEX_STRIDE];
    bytes[0..4].copy_from_slice(&v.x.to_le_bytes());
    bytes[4..8].copy_from_slice(&v.y.to_le_bytes());
    bytes[8..12].copy_from_slice(&v.depth.to_le_bytes());
    bytes[12..16].copy_from_slice(&v.reciprocal_w.to_le_bytes());
    for (k, channel) in v.intensity.iter().enumerate() {
        bytes[16 + 2 * k..18 + 2 * k].copy_from_slice(&channel.to_le_bytes());
    }
    bytes[22..26].copy_from_slice(&v.colour);
    bytes[26] = v.fog;
    bytes[28..32].copy_from_slice(&v.u.to_le_bytes());
    bytes[32..36].copy_from_slice(&v.v.to_le_bytes());
    bytes
}

/// The vertex layout the pipelines read: the four floats, the three words
/// the shader unpacks, the texel pair.
const VERTEX_ATTRIBUTES: [wgpu::VertexAttribute; 3] = [
    wgpu::VertexAttribute {
        format: wgpu::VertexFormat::Float32x4,
        offset: 0,
        shader_location: 0,
    },
    wgpu::VertexAttribute {
        format: wgpu::VertexFormat::Uint32x3,
        offset: 16,
        shader_location: 1,
    },
    wgpu::VertexAttribute {
        format: wgpu::VertexFormat::Float32x2,
        offset: 28,
        shader_location: 2,
    },
];

/// What the fragment shader takes its colour from: the four modes the stage
/// issues, as the shader's `KIND`, and the two of them again with the light
/// interpolated.
///
/// The discriminants are the shader's own constants and the two files must
/// agree; `the_kinds_match_the_shaders_constants` is what holds them to it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u8)]
enum Kind {
    TexturedOpaque = 0,
    TexturedKeyed = 1,
    Flat = 2,
    FlatBlended = 3,
    /// [`Self::TexturedOpaque`] with the light interpolated across the
    /// primitive rather than taken from its provoking vertex.
    TexturedOpaqueSmooth = 4,
    /// [`Self::TexturedKeyed`], the same way.
    TexturedKeyedSmooth = 5,
}

impl Kind {
    /// The pipeline a submission wants: its mode, and whether its light is one
    /// value or one per vertex.
    ///
    /// **Only the two textured modes have a smooth form.** A flat submission
    /// carries its light already multiplied into its colour — the submission
    /// stage does that multiply — so there is nothing per vertex left for a
    /// pipeline to interpolate, and `faces_smooth` sends
    /// [`VertexShading::Flat`] for such a face rather than asking for one that
    /// does not exist. An untextured submission that arrived asking for
    /// Gouraud anyway would take the ordinary flat pipeline, which is what it
    /// would have drawn.
    fn of(mode: Mode, shading: VertexShading) -> Option<Self> {
        let smooth = shading == VertexShading::Gouraud;
        match (mode, smooth) {
            (Mode::TexturedOpaque, false) => Some(Self::TexturedOpaque),
            (Mode::TexturedOpaque, true) => Some(Self::TexturedOpaqueSmooth),
            (Mode::TexturedBlended, false) => Some(Self::TexturedKeyed),
            (Mode::TexturedBlended, true) => Some(Self::TexturedKeyedSmooth),
            (Mode::Flat, _) => Some(Self::Flat),
            (Mode::FlatBlended, _) => Some(Self::FlatBlended),
            _ => None,
        }
    }

    /// Whether the kind keys: draws nothing of a wholly clear texel, which
    /// is what a [`DepthPolicy::write_floor`] can raise (ADR 0150).
    fn keys(self) -> bool {
        matches!(self, Self::TexturedKeyed | Self::TexturedKeyedSmooth)
    }

    /// Whether an opaque textured mode reached this kind, which is what
    /// decides the pipeline's blend: such a mode covers and does not blend.
    fn covers(self) -> bool {
        matches!(self, Self::TexturedOpaque | Self::TexturedOpaqueSmooth)
    }
}

/// One pipeline: a kind, the depth policy, and whether it writes colour at
/// all (the depth clear does not).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct PipelineKey {
    kind: Kind,
    test: bool,
    write: bool,
    /// Whole device steps; every offset the stage sends is one.
    offset_steps: i16,
    colour: bool,
    /// **A keyed kind's least drawn texel alpha, out of 255** (ADR 0150):
    /// `0` draws every texel not wholly clear, as every pipeline but one
    /// does; the rotor disc's depth-only draw ([`Hardware::floor_pass_of`])
    /// writes the depth of its near-opaque blades alone.
    alpha_floor: u8,
}

impl PipelineKey {
    /// Clears the depth under a viewport: writes depth, compares nothing,
    /// touches no colour.
    const DEPTH_CLEAR: Self = Self {
        kind: Kind::Flat,
        test: false,
        write: true,
        offset_steps: 0,
        colour: false,
        alpha_floor: 0,
    };

    const fn face(kind: Kind, offset_steps: i16) -> Self {
        Self {
            kind,
            test: true,
            write: true,
            offset_steps,
            colour: true,
            alpha_floor: 0,
        }
    }

    const fn in_front(kind: Kind) -> Self {
        Self {
            kind,
            test: false,
            write: true,
            offset_steps: 0,
            colour: true,
            alpha_floor: 0,
        }
    }

    /// The pipelines the stage's seven submission shapes reach, built in the
    /// probe so that a shader fault is found at start-up: the faces in three
    /// kinds with and without the floor's step, the sprites in three kinds
    /// in front, the particle, the shadow, the glow in both its policies,
    /// the pane fill, the shell bay's two smooth kinds, the depth clear, and
    /// a rotor disc's two draws (ADR 0150).
    /// Any other key is built on first use.
    const ISSUED: [Self; 19] = [
        Self::face(Kind::TexturedOpaque, 0),
        Self::face(Kind::TexturedKeyed, 0),
        Self::face(Kind::Flat, 0),
        // The shell's authored Mech bay, which submits faces at no offset in
        // whichever of the two textured modes its images imply. Built in the
        // probe with the rest so that a fault in the smooth half of the
        // shader is found at start-up rather than on the first frame the
        // player reaches a campaign screen.
        Self::face(Kind::TexturedOpaqueSmooth, 0),
        Self::face(Kind::TexturedKeyedSmooth, 0),
        Self::face(Kind::TexturedOpaque, 1),
        Self::face(Kind::TexturedKeyed, 1),
        Self::face(Kind::Flat, 1),
        Self::in_front(Kind::TexturedOpaque),
        Self::in_front(Kind::TexturedKeyed),
        Self::in_front(Kind::Flat),
        Self::in_front(Kind::FlatBlended),
        // The shadow.
        Self {
            kind: Kind::FlatBlended,
            test: true,
            write: false,
            offset_steps: -(SHADOW_DEPTH_STEPS as i16),
            colour: true,
            alpha_floor: 0,
        },
        // The glow where it lies, and the glow in front under
        // `MERCS_EFFECT_DEPTH=classic`.
        Self {
            kind: Kind::FlatBlended,
            test: true,
            write: false,
            offset_steps: -(GLOW_DEPTH_STEPS as i16),
            colour: true,
            alpha_floor: 0,
        },
        Self {
            kind: Kind::FlatBlended,
            test: false,
            write: false,
            offset_steps: 0,
            colour: true,
            alpha_floor: 0,
        },
        Self {
            kind: Kind::Flat,
            test: false,
            write: false,
            offset_steps: 0,
            colour: true,
            alpha_floor: 0,
        },
        Self::DEPTH_CLEAR,
        // A rotor disc (ADR 0150): its colour, tested and leaving no depth,
        // then its blades' depth alone.
        Self {
            kind: Kind::TexturedKeyed,
            test: true,
            write: false,
            offset_steps: 0,
            colour: true,
            alpha_floor: 0,
        },
        Self {
            kind: Kind::TexturedKeyed,
            test: true,
            write: true,
            offset_steps: 0,
            colour: false,
            alpha_floor: mercs_render::submit::ROTOR_BLADE_FLOOR,
        },
    ];
}

/// The four full-screen passes of the tail.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Tail {
    /// The frame to the surface.
    Blit,
    /// The HUD's layer over the frame, premultiplied.
    Overlay,
    /// The palette flash through the read-back table.
    Remap,
    /// The analytic fade towards one constant, `MERCS_FADES=analytic`.
    Fade,
    /// A coloured edge, the heat's (`Vignette`).
    Vignette,
}

/// **A lost device, said and kept** (2026-12-15).
///
/// wgpu 26 drops a lost device's errors without a report, leaving them to
/// the device-lost callback: an acquire then fails as a generic surface
/// error, and every resource made after the loss is invalid, so the first
/// word in the log is a later `create_view` on one of them. A tester's GTX
/// 1070 showed exactly that: 120 surface failures with "no device error was
/// reported", then the office's `shell hard shadow` "invalid" and 502 more,
/// on a frozen screen. wgpu-core also loses a device on a hard out-of-memory,
/// which its message names. The callback prints the loss once, with that
/// message, records it as the device's last report for [`retry_surface`],
/// and keeps it for [`Hardware::lost`], by which the shell opens a new device.
#[derive(Clone, Default)]
struct DeviceLoss(std::sync::Arc<std::sync::Mutex<Option<String>>>);

impl DeviceLoss {
    fn watch(
        device: &wgpu::Device,
        last_error: &std::sync::Arc<std::sync::Mutex<Option<String>>>,
    ) -> Self {
        let loss = Self::default();
        let kept = loss.clone();
        let last = last_error.clone();
        device.set_device_lost_callback(move |reason, message| {
            // A device destroyed on purpose is not a loss; a test's is
            // marked before it destroys ([`Hardware::lose_for_test`]).
            let Some(said) = loss_message(reason, &message) else {
                return;
            };
            eprintln!("renderer: {said}");
            *last.lock().unwrap_or_else(|e| e.into_inner()) = Some(said.clone());
            kept.mark(said);
        });
        loss
    }

    fn mark(&self, said: String) {
        self.0
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get_or_insert(said);
    }

    fn get(&self) -> Option<String> {
        self.0.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }
}

/// What a device-lost callback says, or `None` for a device destroyed on
/// purpose.
fn loss_message(reason: wgpu::DeviceLostReason, message: &str) -> Option<String> {
    match reason {
        wgpu::DeviceLostReason::Destroyed => None,
        _ if message.trim().is_empty() => {
            Some("the graphics device was lost (the driver gave no reason)".into())
        }
        _ => Some(format!("the graphics device was lost: {}", message.trim())),
    }
}

/// Consecutive generic surface failures tolerated before a refusal: about
/// two seconds of frames.
const SURFACE_RETRIES: u32 = 120;

/// **A generic surface failure is retried, not final.** wgpu 26 reports it
/// when its own checks refuse the acquire: most often a surface a failed
/// reconfigure left unconfigured (Windows can refuse a swapchain around
/// sleep, lock or a display powering off), otherwise a lost device. The first
/// heals by configuring again, however long the display stays away, so every
/// failure configures. The second cannot heal, so once [`SURFACE_RETRIES`]
/// have failed in a row the caller is told, once, with the device's own last
/// report, which names which of the two it was.
fn retry_surface(
    faults: &mut u32,
    gpu: &Gpu,
    surface: &wgpu::Surface<'static>,
    config: &wgpu::SurfaceConfiguration,
) -> Result<bool, String> {
    *faults = faults.saturating_add(1);
    surface.configure(&gpu.device, config);
    if *faults == SURFACE_RETRIES + 1 {
        let cause = gpu
            .last_error
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
            .unwrap_or_else(|| "no device error was reported".into());
        return Err(format!(
            "the surface failed {SURFACE_RETRIES} times in a row and is still being retried;              the device last reported: {cause}"
        ));
    }
    Ok(false)
}

/// The device, its queue, and everything built once from the shaders.
struct Gpu {
    device: wgpu::Device,
    queue: wgpu::Queue,
    /// The surface's colour format, or the frame's when headless.
    format: wgpu::TextureFormat,
    pass_layout: wgpu::BindGroupLayout,
    image_layout: wgpu::BindGroupLayout,
    tail_layout: wgpu::BindGroupLayout,
    pipeline_layout: wgpu::PipelineLayout,
    shader: wgpu::ShaderModule,
    pipelines: HashMap<PipelineKey, wgpu::RenderPipeline>,
    tails: HashMap<Tail, wgpu::RenderPipeline>,
    /// The sampler the linear filter binds beside each image.
    sampler: Option<wgpu::Sampler>,
    /// How the images go up and are fetched: the texture filter, with the
    /// Enhanced look's levers, mips and linear light (`image_look`); today's
    /// while both are off.
    look: image_look::Look,
    /// A one-texel image for the untextured pipelines, which share the
    /// textured layout.
    blank: wgpu::BindGroup,
    /// A one-texel frame-format texture for a tail pass's unused binding.
    blank_frame: wgpu::TextureView,
    /// The last error the device reported outside an error scope, so a
    /// surface refusal can name its cause: wgpu's own "generic error" does not.
    last_error: std::sync::Arc<std::sync::Mutex<Option<String>>>,
    /// **Why the device was lost**, once it has been: see [`DeviceLoss`].
    lost: DeviceLoss,
    /// The profile's per-pass timers, off but on its headless device.
    timer: gpu_timer::GpuTimer,
    /// The modern shadows' map (N18), one texel where they are off.
    shadow: shadow_map::ShadowMap,
    /// The ground's noise baked (item 17), one texel under `live`.
    ground_noise: ground_noise::Maps,
    /// The pipeline cache's hold on this device (`MERCS_PIPELINE_CACHE`),
    /// written a last time when the device goes.
    pipeline_cache: pipeline_cache::Guard,
}

impl Gpu {
    /// Everything after the adapter, inside one error scope: the device,
    /// the layouts, both shaders and every pipeline. A validation error
    /// anywhere — a WGSL fault first among them — is the rejection.
    fn bring_up(
        adapter: &wgpu::Adapter,
        format: wgpu::TextureFormat,
        filter: TextureFilter,
    ) -> Result<Self, String> {
        let (device, queue) = request_device(adapter)?;
        let cache = pipeline_cache::open(&device, &adapter.get_info());
        let mut gpu = Self::bring_up_on(device, queue, format, filter)?;
        gpu.pipeline_cache = cache;
        Ok(gpu)
    }

    /// The same on a device made elsewhere ([`Adopted`]).
    fn bring_up_on(
        device: wgpu::Device,
        queue: wgpu::Queue,
        format: wgpu::TextureFormat,
        filter: TextureFilter,
    ) -> Result<Self, String> {
        // Whether the radar's map may go on as BC4 (`radar_map`'s
        // `MERCS_RADAR_MAP_FORMAT=bc4`; `r8` where not).
        mercs_render::device::InstrumentMapFormat::announce_bc(
            device
                .features()
                .contains(wgpu::Features::TEXTURE_COMPRESSION_BC),
        );
        // **An error after the probe is printed, not fatal.** `wgpu`'s
        // default handler panics; a validation fault mid-frame should lose
        // the frame and say so.
        let last_error = std::sync::Arc::new(std::sync::Mutex::new(None));
        let recorded = last_error.clone();
        device.on_uncaptured_error(Box::new(move |error| {
            eprintln!("renderer: the hardware device reported an error: {error}");
            *recorded.lock().unwrap_or_else(|e| e.into_inner()) = Some(error.to_string());
        }));
        let lost = DeviceLoss::watch(&device, &last_error);
        device.push_error_scope(wgpu::ErrorFilter::Validation);
        let [map_entry, compare_entry] = shadow_map::layout_entries();
        let pass_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("pass"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: true,
                        min_binding_size: NonZeroU64::new(UNIFORM_SIZE),
                    },
                    count: None,
                },
                map_entry,
                compare_entry,
            ],
        });
        let shadow = shadow_map::ShadowMap::new(&device);
        let texture_entry = |binding, sample_type| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture {
                sample_type,
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        };
        // The image's bindings follow the filter: the bytes alone, or a
        // filterable texture and the sampler that blends it.
        let sampler_entry = wgpu::BindGroupLayoutEntry {
            binding: 1,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
            count: None,
        };
        let image_entries: Vec<wgpu::BindGroupLayoutEntry> = match filter {
            TextureFilter::Nearest => vec![texture_entry(0, wgpu::TextureSampleType::Uint)],
            TextureFilter::Linear => vec![
                texture_entry(0, wgpu::TextureSampleType::Float { filterable: true }),
                sampler_entry,
            ],
        };
        let image_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("image"),
            entries: &image_entries,
        });
        let look = image_look::chosen(filter);
        let sampler = look.sampler(&device);
        let tail_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("tail"),
            entries: &[
                texture_entry(0, wgpu::TextureSampleType::Float { filterable: false }),
                texture_entry(1, wgpu::TextureSampleType::Float { filterable: false }),
            ],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("device"),
            bind_group_layouts: &[&pass_layout, &image_layout],
            push_constant_ranges: &[],
        });
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("device.wgsl"),
            source: wgpu::ShaderSource::Wgsl(look.device_shader().into()),
        });
        let tail_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("tail.wgsl"),
            source: wgpu::ShaderSource::Wgsl(tail_source().into()),
        });
        let blank = {
            let texture = Self::create_image(&device, &queue, look.format(), 1, 1, &[0, 0, 0, 0]);
            let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
            Self::bind_image(&device, &image_layout, sampler.as_ref(), &view)
        };
        let blank_frame = Self::create_image(&device, &queue, FRAME_FORMAT, 1, 1, &[0, 0, 0, 0])
            .create_view(&wgpu::TextureViewDescriptor::default());
        let ground_noise = ground_noise::Maps::new(&device);
        let mut gpu = Self {
            device,
            queue,
            format,
            pass_layout,
            image_layout,
            tail_layout,
            pipeline_layout,
            shader,
            pipelines: HashMap::new(),
            tails: HashMap::new(),
            sampler,
            look,
            blank,
            blank_frame,
            last_error,
            lost,
            timer: gpu_timer::GpuTimer::off(),
            shadow,
            ground_noise,
            pipeline_cache: pipeline_cache::Guard::none(),
        };
        for key in PipelineKey::ISSUED {
            gpu.build_pipeline(key);
        }
        for tail in [
            Tail::Blit,
            Tail::Overlay,
            Tail::Remap,
            Tail::Fade,
            Tail::Vignette,
        ] {
            let pipeline = gpu.build_tail(&tail_shader, tail);
            gpu.tails.insert(tail, pipeline);
        }
        if let Some(error) = block_on(gpu.device.pop_error_scope()) {
            return Err(format!("the shader or a pipeline was refused: {error}"));
        }
        Ok(gpu)
    }

    /// A texture uploaded once from bytes, `width * 4` a row.
    fn create_image(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        format: wgpu::TextureFormat,
        width: u32,
        height: u32,
        bytes: &[u8],
    ) -> wgpu::Texture {
        let size = wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        };
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("image"),
            size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        Self::write_image(queue, &texture, width, height, bytes);
        texture
    }

    fn write_image(
        queue: &wgpu::Queue,
        texture: &wgpu::Texture,
        width: u32,
        height: u32,
        bytes: &[u8],
    ) {
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            bytes,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(width * 4),
                rows_per_image: Some(height),
            },
            wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
        );
    }

    /// An image's bindings in the layout the filter set: the view, and the
    /// sampler beside it under the linear filter.
    fn bind_image(
        device: &wgpu::Device,
        layout: &wgpu::BindGroupLayout,
        sampler: Option<&wgpu::Sampler>,
        view: &wgpu::TextureView,
    ) -> wgpu::BindGroup {
        let mut entries = vec![wgpu::BindGroupEntry {
            binding: 0,
            resource: wgpu::BindingResource::TextureView(view),
        }];
        if let Some(sampler) = sampler {
            entries.push(wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::Sampler(sampler),
            });
        }
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("image"),
            layout,
            entries: &entries,
        })
    }

    /// Upload one of the mission's images in the filter's format, with the
    /// look's levels where it asks for them (`keyed`: its alpha means
    /// something), and bind it.
    fn image_bind_group(
        &self,
        width: u32,
        height: u32,
        bytes: &[u8],
        keyed: bool,
    ) -> wgpu::BindGroup {
        let texture = self
            .look
            .texture(&self.device, &self.queue, width, height, bytes, keyed);
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        Self::bind_image(
            &self.device,
            &self.image_layout,
            self.sampler.as_ref(),
            &view,
        )
    }

    /// A tail pass's bindings: the source, and the lookup where the pass
    /// has one.
    fn tail_bind_group(
        &self,
        source: &wgpu::TextureView,
        lookup: Option<&wgpu::TextureView>,
    ) -> wgpu::BindGroup {
        self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("tail"),
            layout: &self.tail_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(source),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(
                        lookup.unwrap_or(&self.blank_frame),
                    ),
                },
            ],
        })
    }

    /// One pipeline from the key: the kind and the offset as the shader's
    /// pipeline constants, the fragment entry with or without the depth
    /// write, the blend the mode implies, the compare the policy says.
    fn build_pipeline(&mut self, key: PipelineKey) {
        if self.pipelines.contains_key(&key) {
            return;
        }
        let pipeline = self.pipeline_with(key, &self.shader, &self.pipeline_layout);
        self.pipelines.insert(key, pipeline);
    }

    /// [`Self::build_pipeline`]'s pipeline from another module and layout
    /// (P12's strokes, `stage_strokes`).
    fn pipeline_with(
        &self,
        key: PipelineKey,
        shader: &wgpu::ShaderModule,
        layout: &wgpu::PipelineLayout,
    ) -> wgpu::RenderPipeline {
        let constants = [
            ("KIND", f64::from(key.kind as u8)),
            (
                "SLOPE_SCALED",
                if key.kind == Kind::FlatBlended {
                    0.0
                } else {
                    1.0
                },
            ),
            ("OFFSET_STEPS", f64::from(key.offset_steps)),
            ("ALPHA_FLOOR", f64::from(key.alpha_floor) / 255.0),
        ];
        let entry = if key.offset_steps == 0 {
            "fs_main"
        } else {
            "fs_offset"
        };
        let blend = if key.kind.covers() {
            None
        } else {
            Some(wgpu::BlendState::ALPHA_BLENDING)
        };
        self.device
            .render_pipeline_cached(&wgpu::RenderPipelineDescriptor {
                label: Some(&format!("{key:?}")),
                layout: Some(layout),
                vertex: wgpu::VertexState {
                    module: shader,
                    entry_point: Some("vs_main"),
                    compilation_options: wgpu::PipelineCompilationOptions {
                        constants: &constants,
                        ..wgpu::PipelineCompilationOptions::default()
                    },
                    buffers: &[wgpu::VertexBufferLayout {
                        array_stride: VERTEX_STRIDE as u64,
                        step_mode: wgpu::VertexStepMode::Vertex,
                        attributes: &VERTEX_ATTRIBUTES,
                    }],
                },
                primitive: wgpu::PrimitiveState {
                    topology: wgpu::PrimitiveTopology::TriangleList,
                    cull_mode: None,
                    ..wgpu::PrimitiveState::default()
                },
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: DEPTH_FORMAT,
                    depth_write_enabled: key.write,
                    // **Less or equal**, the original's own compare.
                    depth_compare: if key.test {
                        wgpu::CompareFunction::LessEqual
                    } else {
                        wgpu::CompareFunction::Always
                    },
                    stencil: wgpu::StencilState::default(),
                    bias: wgpu::DepthBiasState::default(),
                }),
                multisample: wgpu::MultisampleState::default(),
                fragment: Some(wgpu::FragmentState {
                    module: shader,
                    entry_point: Some(entry),
                    compilation_options: wgpu::PipelineCompilationOptions {
                        constants: &constants,
                        ..wgpu::PipelineCompilationOptions::default()
                    },
                    targets: &[Some(wgpu::ColorTargetState {
                        format: FRAME_FORMAT,
                        blend,
                        write_mask: if key.colour {
                            wgpu::ColorWrites::ALL
                        } else {
                            wgpu::ColorWrites::empty()
                        },
                    })],
                }),
                multiview: None,
                cache: None,
            })
    }

    /// A tail pass: a full-screen triangle, no depth, the blend the pass
    /// wants, to the surface's format for the blit and the frame's for the
    /// rest.
    fn build_tail(&self, module: &wgpu::ShaderModule, tail: Tail) -> wgpu::RenderPipeline {
        let (entry, format, blend) = match tail {
            Tail::Blit => ("fs_blit", self.format, None),
            Tail::Overlay => (
                "fs_overlay",
                FRAME_FORMAT,
                Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
            ),
            Tail::Remap => ("fs_remap", FRAME_FORMAT, None),
            Tail::Fade => ("fs_fade", FRAME_FORMAT, None),
            Tail::Vignette => ("fs_vignette", FRAME_FORMAT, None),
        };
        let layout = self
            .device
            .create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("tail"),
                bind_group_layouts: &[&self.tail_layout],
                push_constant_ranges: &[],
            });
        self.device
            .render_pipeline_cached(&wgpu::RenderPipelineDescriptor {
                label: Some(&format!("{tail:?}")),
                layout: Some(&layout),
                vertex: wgpu::VertexState {
                    module,
                    entry_point: Some("vs_fullscreen"),
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                    buffers: &[],
                },
                primitive: wgpu::PrimitiveState {
                    topology: wgpu::PrimitiveTopology::TriangleList,
                    cull_mode: None,
                    ..wgpu::PrimitiveState::default()
                },
                depth_stencil: None,
                multisample: wgpu::MultisampleState::default(),
                fragment: Some(wgpu::FragmentState {
                    module,
                    entry_point: Some(entry),
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format,
                        blend,
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                multiview: None,
                cache: None,
            })
    }

    fn create_depth(&self, width: u32, height: u32) -> wgpu::TextureView {
        self.device
            .create_texture(&wgpu::TextureDescriptor {
                label: Some("depth"),
                size: wgpu::Extent3d {
                    width: width.max(1),
                    height: height.max(1),
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: DEPTH_FORMAT,
                // Read by the thermal view through the glass (B12), which
                // tells the cockpit's pixels from the world's by it.
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                    | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            })
            .create_view(&wgpu::TextureViewDescriptor::default())
    }

    /// A frame texture: drawn into, read by a tail pass, copied out — or
    /// written whole, when the software rasteriser's frame is shown through
    /// this device's surface.
    fn create_frame(&self, width: u32, height: u32) -> wgpu::Texture {
        self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("frame"),
            size: wgpu::Extent3d {
                width: width.max(1),
                height: height.max(1),
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: FRAME_FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                | wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::COPY_SRC
                | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        })
    }

    /// A texture uploaded every frame: the HUD's layer, the flash's lookup.
    fn create_upload(&self, width: u32, height: u32) -> wgpu::Texture {
        self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("upload"),
            size: wgpu::Extent3d {
                width: width.max(1),
                height: height.max(1),
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: FRAME_FORMAT,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        })
    }

    /// One full-screen tail pass into `target`, loading what is there; or
    /// under [`tail_load_cleared`] clearing it, for a tail that writes every
    /// pixel without reading what was there (every one but the overlay).
    fn tail_pass(&self, tail: Tail, target: &wgpu::TextureView, bindings: &wgpu::BindGroup) {
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("tail"),
            });
        self.timer
            .open(&mut encoder, gpu_timer::Part::of_tail(tail));
        {
            let pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("tail"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: target,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: if tail != Tail::Overlay && tail_load_cleared() {
                            wgpu::LoadOp::Clear(wgpu::Color::BLACK)
                        } else {
                            wgpu::LoadOp::Load
                        },
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
            });
            let mut pass = pass_census::Pass::new(pass, "hardware tail_pass pass");
            pass.set_pipeline(&self.tails[&tail]);
            pass.set_bind_group(0, bindings, &[]);
            pass.draw(0..3, 0..1);
        }
        self.timer.close(&mut encoder);
        self.queue.submit([encoder.finish()]);
    }
}

/// The probe with no window: the whole bring-up over a small headless
/// target, shaders and pipelines included. What `--selftest` prints, and
/// the path the comparison harness takes.
pub fn probe() -> Result<AdapterReport, String> {
    Hardware::headless(8, 8).map(|hardware| {
        let report = hardware.report.clone();
        gpu_wait::release(hardware, "tearing the probe's device down");
        report
    })
}

/// Where a finished frame goes: the window's surface, or a buffer the
/// harness reads back. One exists per device, so the variants' sizes do
/// not matter.
#[allow(clippy::large_enum_variant)]
enum Target {
    Surface {
        surface: wgpu::Surface<'static>,
        config: wgpu::SurfaceConfiguration,
        /// The frame acquired by `begin_frame`, presented by `present`.
        current: Option<wgpu::SurfaceTexture>,
        /// What made the surface, kept so a new one can be made on the same
        /// device after the platform takes this one away
        /// ([`Hardware::suspend_surface`]).
        instance: wgpu::Instance,
        adapter: wgpu::Adapter,
    },
    /// **The window's surface let go while the app is off screen**
    /// (Android's `Suspended`: the native window is destroyed, and a surface
    /// on it must be dropped before the event returns). Every frame is
    /// skipped until [`Hardware::resume_surface`] makes a new one at
    /// `config`, which a resize meanwhile keeps current.
    Suspended {
        config: wgpu::SurfaceConfiguration,
        instance: wgpu::Instance,
        adapter: wgpu::Adapter,
    },
    Offscreen {
        /// The colour copied out on read-back, rows padded to
        /// [`wgpu::COPY_BYTES_PER_ROW_ALIGNMENT`].
        readback: wgpu::Buffer,
        padded_row: u32,
    },
}

/// One recorded step of a pass, replayed at the boundary.
enum Command {
    /// A viewport begins: its rectangle, its scissor within the target
    /// (`None` when nothing of it is on the target), and its uniform slot.
    Viewport {
        rect: [f32; 4],
        scissor: Option<[u32; 4]>,
        slot: u32,
    },
    /// The uniforms changed within a viewport: the fog colour.
    Uniform { slot: u32 },
    /// The clip rectangle narrowed the scissor.
    Scissor { scissor: Option<[u32; 4]> },
    /// A run of triangles in one pipeline with one image.
    Draw {
        key: PipelineKey,
        texture: Option<u32>,
        vertices: Range<u32>,
    },
    /// A remade Mech, drawn from what the device holds. See [`remade`].
    Resident(remade::Recorded),
    /// The cockpit's interior, drawn from what the device holds. See
    /// [`interior`].
    Interior(interior::Recorded),
    /// Runs of the mission world's faces, drawn from what the device holds.
    /// See [`world`].
    World(world::Recorded),
    /// Copies of meshes the device holds. See [`instanced`].
    Instanced(instanced::Recorded),
    /// Terrain tiles. See [`terrain`].
    Terrain(terrain::Recorded),
    /// The remade sky. See [`sky`].
    Sky(sky::Recorded),
    /// The plumes of smoke and fire. See [`plumes`].
    Plumes(plumes::Recorded),
    /// The river's water. See [`water`].
    Water(water::Recorded),
    /// A shadow map cascade's casters begin or end, or the stage's faces
    /// cast (N18). See [`shadow_map`].
    Shadow(shadow_map::Mark),
}

impl Command {
    /// **Its names in the split** (`MERCS_LIT_SPLIT`, item 17): the part
    /// its recording is charged to, and its count's.
    fn split_names(&self) -> (&'static str, &'static str) {
        match self {
            Self::Viewport { .. } | Self::Uniform { .. } | Self::Scissor { .. } => {
                ("rec: state", "n: state")
            }
            Self::Draw { .. } => ("rec: stage draws", "n: stage draws"),
            Self::Resident(_) => ("rec: remade", "n: remade"),
            Self::Interior(_) => ("rec: interior", "n: interior"),
            Self::World(_) => ("rec: world", "n: world"),
            Self::Instanced(_) => ("rec: instanced", "n: instanced"),
            Self::Terrain(_) => ("rec: terrain", "n: terrain"),
            Self::Sky(_) => ("rec: sky", "n: sky"),
            Self::Plumes(_) => ("rec: plumes", "n: plumes"),
            Self::Water(_) => ("rec: water", "n: water"),
            Self::Shadow(_) => ("rec: shadow marks", "n: shadow marks"),
        }
    }
}

/// Why a submission draws nothing: [`Hardware::state_of`]'s refusal.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Undrawn {
    /// No pipeline for its mode: counted as dropped and reported once.
    NoPipeline,
    /// A textured mode whose image did not resolve: a caller's error,
    /// silently nothing.
    NoImage,
}

/// What a pass accumulates between its first submission and the boundary.
#[derive(Default)]
struct Pass {
    vertices: Vec<u8>,
    uniforms: Vec<u8>,
    commands: Vec<Command>,
    /// The remade draws' uniform blocks. See [`remade`].
    resident: Vec<u8>,
    /// The interior's frame blocks. See [`interior`].
    interior: Vec<u8>,
    /// The shadow tiles the interior's draw asked for, drawn before the
    /// render pass.
    interior_shadows: Option<interior::Shadows>,
    /// The interior's own lights as the frame's block holds them, baked
    /// before the render pass where its map holds other ones
    /// ([`interior::LIGHTS`]).
    interior_lights: Option<interior::Lights>,
    /// The world's frame blocks and draw records. See [`world`].
    world: world::Pending,
    /// The instanced copies' and the terrain's blocks. See [`instanced`]
    /// and [`terrain`].
    instanced: instanced::Pending,
    /// The foliage's cells' terms. See [`foliage`].
    foliage: foliage::Pending,
    terrain: terrain::Pending,
    /// The remade sky's blocks. See [`sky`].
    sky: sky::Pending,
    /// The plumes' blocks and plumes. See [`plumes`].
    plumes: plumes::Pending,
    /// The water's blocks and corners. See [`water`].
    water: water::Pending,
    /// **The bloom's glow marks** (ADR 0230, [`bloom`]'s feed): where in
    /// [`Self::commands`] a run of draws begins to give the glow, and how.
    /// Empty unless the frame's bloom asks for its effects.
    glow: Vec<(usize, mercs_render::device::EffectGlow)>,
}

impl Pass {
    fn vertex_count(&self) -> u32 {
        (self.vertices.len() / VERTEX_STRIDE) as u32
    }

    /// **The pass emptied for the next, its vertex memory kept**
    /// (2026-10-12). A new buffer every pass grew from nothing each time,
    /// through a copy of all it held at every doubling and onto memory
    /// fresh from the system: under a missile trail's particles, megabytes
    /// a frame, and most of the particles phase. Only the vertices are
    /// kept; the rest of the pass starts as a new one.
    fn restart(&mut self) {
        let mut vertices = std::mem::take(&mut self.vertices);
        vertices.clear();
        *self = Self {
            vertices,
            ..Self::default()
        };
    }

    /// Record a run of triangles from a fan.
    fn push_fan(&mut self, key: PipelineKey, texture: Option<u32>, vertices: &[DeviceVertex]) {
        let first = self.vertex_count();
        self.vertices
            .reserve(vertices.len().saturating_sub(2) * 3 * VERTEX_STRIDE);
        for [a, b, c] in fan(vertices.len()) {
            encode_vertex(&vertices[a], &mut self.vertices);
            encode_vertex(&vertices[b], &mut self.vertices);
            encode_vertex(&vertices[c], &mut self.vertices);
        }
        self.join_draw(key, texture, first);
    }

    /// **Record quads, each as the fan of its four corners** (2026-10-12):
    /// the triangles [`Pass::push_fan`] records for each quad in turn, the
    /// same bytes and the same draw, with the reservation and the draw's
    /// joining done once for the run, and each corner encoded once for the
    /// two triangles that share it.
    fn push_quads(&mut self, key: PipelineKey, texture: Option<u32>, quads: &[[DeviceVertex; 4]]) {
        let first = self.vertex_count();
        self.vertices.reserve(quads.len() * 6 * VERTEX_STRIDE);
        for quad in quads {
            let corners = quad.each_ref().map(vertex_record);
            // `fan(4)`'s two triangles, (0, 1, 2) and (0, 2, 3).
            let mut triangles = [0u8; 6 * VERTEX_STRIDE];
            for (slot, corner) in triangles
                .chunks_exact_mut(VERTEX_STRIDE)
                .zip([0, 1, 2, 0, 2, 3])
            {
                slot.copy_from_slice(&corners[corner]);
            }
            self.vertices.extend_from_slice(&triangles);
        }
        self.join_draw(key, texture, first);
    }

    /// The vertices recorded from `first` on as a draw: **batched by
    /// pipeline**, joining the draw before it when that draw is in the same
    /// pipeline and image and ends where they begin.
    fn join_draw(&mut self, key: PipelineKey, texture: Option<u32>, first: u32) {
        let end = self.vertex_count();
        // Never across a glow mark (the bloom's feed).
        let unmarked = self
            .glow
            .last()
            .is_none_or(|(at, _)| *at < self.commands.len());
        if let Some(Command::Draw {
            key: last_key,
            texture: last_texture,
            vertices: range,
        }) = self.commands.last_mut()
            && unmarked
            && *last_key == key
            && *last_texture == texture
            && range.end == first
        {
            range.end = end;
            return;
        }
        self.commands.push(Command::Draw {
            key,
            texture,
            vertices: first..end,
        });
    }
}

/// The two frame textures the tail ping-pongs between, with their views
/// and their bindings as a tail pass's source.
struct Frames {
    views: [wgpu::TextureView; 2],
    sources: [wgpu::BindGroup; 2],
    textures: [wgpu::Texture; 2],
    /// Which holds the frame as it stands.
    current: usize,
}

/// The `wgpu` device: a target, two frame textures, a depth attachment,
/// the mission's images resident by handle, and the pass being recorded.
pub struct Hardware {
    gpu: Gpu,
    target: Target,
    width: u32,
    height: u32,
    depth: wgpu::TextureView,
    frames: Frames,
    /// The HUD's layer, uploaded when `overlay` is called.
    layer: wgpu::Texture,
    layer_source: wgpu::BindGroup,
    /// **The shell's screen, resident.** The same shape as `layer` and used
    /// the same way, but uploaded only when `screen` is handed a revision
    /// this device is not already holding; every frame composites what is
    /// there. `None` is a device that has never been given a screen, which
    /// is what a freshly opened one and a resized one both are.
    screen: wgpu::Texture,
    screen_source: wgpu::BindGroup,
    screen_held: Option<u64>,
    /// How many uploads of the screen this device has paid, and how many
    /// frames composited it: the instrument for the plan's Route A-prime.
    screen_uploads: u64,
    screen_composites: u64,
    /// The flash's lookup, uploaded when `remap` is called with a display
    /// that recolours.
    lookup: wgpu::Texture,
    lookup_view: wgpu::TextureView,
    /// The analytic fade's one texel: the constant and its weight.
    fade_texel: wgpu::Texture,
    fade_view: wgpu::TextureView,
    /// The vignette's one texel, its own so a fade and a vignette in one
    /// frame do not share the last write: the colour and the strength.
    vignette_texel: wgpu::Texture,
    vignette_view: wgpu::TextureView,
    /// By `TextureHandle` index: the image's bind group, or `None` for an
    /// image the archive left inconsistent.
    textures: Vec<Option<wgpu::BindGroup>>,
    /// The stage's own remade albedos over `textures`, by the same index
    /// (T4a, [`stage_albedo`]); the stage's draws alone read them.
    stage_albedo: stage_albedo::Held,
    vertex_buffer: wgpu::Buffer,
    uniform_buffer: wgpu::Buffer,
    pass_bind_group: wgpu::BindGroup,
    pass: Pass,
    /// Whether a frame is begun, and how many passes it has submitted: the
    /// first clears, the rest load.
    begun: bool,
    passes: u32,
    clear: [u8; 4],
    /// The viewport in force and its fog colour, which the uniform slot
    /// carries.
    viewport: Viewport,
    fog_colour: [u8; 3],
    /// The fog's depth law in force, which the shader evaluates per
    /// fragment. See `mercs_render::device::Device::set_fog_depth`.
    fog_depth: Option<mercs_render::device::FogDepth>,
    /// A read-back buffer for a windowed device's snapshot, made on the
    /// first ask.
    snapshot: Option<(wgpu::Buffer, u32)>,
    /// The first fault of the frame, reported by `present` or `wait`.
    failure: Option<String>,
    /// Consecutive acquires that failed with wgpu's generic surface error.
    surface_faults: u32,
    /// The last frame's wait for the window's image to draw into, seconds:
    /// where vsync, or a GPU two frames behind, holds the CPU (the frame
    /// log's `acquire_ms`, item 17).
    acquire_seconds: f64,
    /// **The window's images asked for, by what came back** (the M2,
    /// 2026-11-30: a flight after the shell ran at 100 frames a second under
    /// vsync, most frames' image wait nothing): `[got, timeout, outdated or
    /// lost]`, since [`Hardware::take_acquires`] last took them. A frame
    /// without its image is skipped and nothing else says so.
    acquires: [u64; 3],
    unsupported_reported: bool,
    dropped: usize,
    /// The HUD's pipeline, resident art and buffers, made on the first
    /// [`Hardware::upload_hud_art`].
    hud: Option<hud::HudGpu>,
    /// The instrument canvas's pipeline and glyph cache, made on the first
    /// [`Hardware::record_instruments`].
    instruments: Option<instrument::InstrumentGpu>,
    vr_panel: Option<vr_panel::Held>,
    /// Whether this device refused to draw the instruments, said once.
    instruments_refused_reported: bool,
    /// Whether this device refused to draw the HUD, which it then does not
    /// try again; the refusal is printed once.
    hud_refused_reported: bool,
    /// The remade Mechs' pipeline and what it holds, made by
    /// [`Hardware::upload_remade`].
    remade: Option<remade::Remade>,
    interior: Option<interior::Interior>,
    /// The mission world's meshes and pipeline, made by
    /// [`Hardware::upload_world`].
    world: Option<world::World>,
    /// The meshes drawn instanced and the terrain's tiles (F6), made by
    /// [`Hardware::upload_instanced`] and by the first terrain draw.
    instanced: Option<instanced::Instanced>,
    /// The foliage's pipelines, meshes and cells (ADR 0209), made by
    /// [`Hardware::upload_foliage`]; none unless its lever is on.
    foliage: Option<foliage::Foliage>,
    /// The street lamps the instanced and remade passes light by
    /// ([`Device::set_lamps`]), till set again.
    lamps: Vec<mercs_render::device::LampLight>,
    terrain: terrain::Held,
    /// The remade sky (T5), made by its first draw.
    sky: sky::Held,
    /// The plumes (item 9), made by their first draw.
    plumes: plumes::Held,
    /// The river's water (item 11), made by its first draw.
    water: water::Held,
    /// The dash's 3D models' pipeline, made on the first doll asked for,
    /// and whether this device refused it, said once.
    dolls: Option<doll::DollGpu>,
    dolls_refused_reported: bool,
    /// **The view captured for a screen** ([`Device::capture_feed`]), sized
    /// to what was captured, copied into the interior's screen atlas by
    /// [`Hardware::record_interior_screens`].
    feed: Option<wgpu::Texture>,
    /// The window's mirror of a frame of another size, made on the first
    /// one (V3).
    mirror: Option<mirror::Mirror>,
    /// The modern shadows' state between draws (N18): the receivers'
    /// terms, the cascade being recorded, the stage's caster faces.
    shadow: shadow_map::Frame,
    /// The thermal view through the glass (B12), made on its first frame.
    thermal_glass: thermal_glass::Held,
    /// The scene's own smaller frames under a render scale (ADR 0186),
    /// made by the first frame that asks for one.
    scene_scale: scene_scale::Held,
    scale_dynamic: scale_dynamic::Held,
    /// The scene's anti-aliasing (ADR 0187), made by the first frame that
    /// asks for it.
    smaa: smaa::Held,
    /// The scene's bloom (ADR 0230), made by the first frame that asks for
    /// it; the emissive feed's place.
    bloom: bloom::Held,
    /// The heat's shimmer this frame asked for (ADR 0233).
    haze: mech_glow::Held,
    /// The shockwaves this frame let and asked for (ADR 0289).
    shockwave: shockwave::Held,
    pub report: AdapterReport,
}

impl Hardware {
    /// The probe with a window: everything [`probe`] does with the surface
    /// in the adapter request and configured at the frame's size. Any
    /// failure is a rejection with its reason, and the caller runs on the
    /// software rasteriser.
    pub fn open(window: Arc<Window>, width: u32, height: u32) -> Result<Self, String> {
        Self::open_with(window, width, height, None)
    }

    /// **The same on a device made elsewhere**: a VR session's (V3), so the
    /// world drawn for the window is drawn for the headset on the one
    /// device, and its eyes copied into the session's images. The window's
    /// surface is made on that device's instance.
    pub fn open_on(
        window: Arc<Window>,
        width: u32,
        height: u32,
        adopted: Adopted,
    ) -> Result<Self, String> {
        Self::open_with(window, width, height, Some(adopted))
    }

    fn open_with(
        window: Arc<Window>,
        width: u32,
        height: u32,
        adopted: Option<Adopted>,
    ) -> Result<Self, String> {
        refused()?;
        // The display's rate, the particles' Dynamic budget's.
        let hertz = window
            .current_monitor()
            .and_then(|monitor| monitor.refresh_rate_millihertz())
            .map(|millihertz| f64::from(millihertz) / 1000.0);
        let instance = adopted
            .as_ref()
            .map_or_else(instance, |a| a.instance.clone());
        let surface = instance
            .create_surface(window)
            .map_err(|error| format!("no surface: {error}"))?;
        let (adapter, fallback) = match &adopted {
            Some(adopted) => (adopted.adapter.clone(), false),
            None => request_adapter(&instance, Some(&surface))?,
        };
        let capabilities = surface.get_capabilities(&adapter);
        // **A byte-exact format where the surface offers one.** The frame
        // is composed in bytes; an sRGB-encoded surface would have the blit
        // re-encode them. The first non-sRGB format is taken, else the first
        // of any.
        let format = capabilities
            .formats
            .iter()
            .copied()
            .find(|format| !format.is_srgb())
            .or_else(|| capabilities.formats.first().copied())
            .ok_or_else(|| "the surface offers no colour format".to_string())?;
        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format,
            width: width.max(1),
            height: height.max(1),
            present_mode: present_mode(),
            desired_maximum_frame_latency: 2,
            alpha_mode: capabilities
                .alpha_modes
                .first()
                .copied()
                .unwrap_or(wgpu::CompositeAlphaMode::Auto),
            view_formats: Vec::new(),
        };
        let filter = TextureFilter::from_env();
        let mut gpu = gpu_wait::bounded(
            "bringing the window's device up",
            gpu_wait::bring_up_deadline(),
            || match adopted {
                Some(Adopted { device, queue, .. }) => {
                    Gpu::bring_up_on(device, queue, format, filter)
                }
                None => Gpu::bring_up(&adapter, format, filter),
            },
        )?;
        gpu_wait::bounded(
            "configuring the window's surface",
            gpu_wait::bring_up_deadline(),
            || surface.configure(&gpu.device, &config),
        );
        gpu.timer = gpu_timer::GpuTimer::for_flight(&gpu.device, &gpu.queue);
        let mut report = report_of(&adapter, fallback, filter);
        report.surface_format = Some(format!("{format:?}"));
        report.pipelines = gpu.pipelines.len() + gpu.tails.len();
        let mut hardware = Self::assemble(
            gpu,
            Target::Surface {
                surface,
                config,
                current: None,
                instance,
                adapter,
            },
            width,
            height,
            report,
        )?;
        hardware.plumes.set_hertz(hertz);
        Ok(hardware)
    }

    /// The probe with no window: the same bring-up over frame textures of
    /// the given size, which [`Hardware::read_back`] returns as a
    /// framebuffer.
    pub fn headless(width: u32, height: u32) -> Result<Self, String> {
        Self::headless_filtered(width, height, TextureFilter::from_env())
    }

    /// The same, with the filter named rather than read from the environment.
    ///
    /// **The comparison harness asks for nearest**, whatever the lever says,
    /// and that is not a way of dodging a failure. `--compare` exists to hold
    /// the hardware device to the software rasteriser's recovered laws, and
    /// **the software rasteriser has no filtered path at all**; a filtered
    /// hardware frame against an unfiltered software one measures the filter
    /// and not the laws, which is why every textured scene moves with it on.
    /// Since 2026-09-09 linear is the default, so without this the harness
    /// would report fifteen failures that are the picture the owner asked for.
    pub fn headless_filtered(
        width: u32,
        height: u32,
        filter: TextureFilter,
    ) -> Result<Self, String> {
        Self::headless_with(width, height, filter, None)
    }

    /// The headless device on a device made elsewhere ([`Adopted`]): a VR
    /// stand-in's, for a test of the eyes on one device.
    #[cfg_attr(not(test), allow(dead_code))]
    pub fn headless_on(width: u32, height: u32, adopted: Adopted) -> Result<Self, String> {
        Self::headless_with(width, height, TextureFilter::from_env(), Some(adopted))
    }

    fn headless_with(
        width: u32,
        height: u32,
        filter: TextureFilter,
        adopted: Option<Adopted>,
    ) -> Result<Self, String> {
        refused()?;
        #[cfg(test)]
        test_gate::share();
        let (adapter, fallback, mut gpu) = match adopted {
            Some(Adopted {
                adapter,
                device,
                queue,
                ..
            }) => {
                let gpu = gpu_wait::bounded(
                    "bringing a headless device up",
                    gpu_wait::bring_up_deadline(),
                    || Gpu::bring_up_on(device, queue, FRAME_FORMAT, filter),
                )?;
                (adapter, false, gpu)
            }
            None => {
                let instance = instance();
                let (adapter, fallback) = request_adapter(&instance, None)?;
                let gpu = gpu_wait::bounded(
                    "bringing a headless device up",
                    gpu_wait::bring_up_deadline(),
                    || Gpu::bring_up(&adapter, FRAME_FORMAT, filter),
                )?;
                (adapter, fallback, gpu)
            }
        };
        gpu.timer = gpu_timer::GpuTimer::for_profile(&gpu.device, &gpu.queue);
        let target = Self::offscreen(&gpu, width, height);
        let mut report = report_of(&adapter, fallback, filter);
        report.surface_format = Some(format!("{FRAME_FORMAT:?}"));
        report.pipelines = gpu.pipelines.len() + gpu.tails.len();
        Self::assemble(gpu, target, width, height, report)
    }

    fn offscreen(gpu: &Gpu, width: u32, height: u32) -> Target {
        let (width, height) = (width.max(1), height.max(1));
        let padded_row = (width * 4).div_ceil(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT)
            * wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
        let readback = gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("readback"),
            size: u64::from(padded_row) * u64::from(height),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        Target::Offscreen {
            readback,
            padded_row,
        }
    }

    fn frames_of(gpu: &Gpu, width: u32, height: u32) -> Frames {
        let textures = [
            gpu.create_frame(width, height),
            gpu.create_frame(width, height),
        ];
        let views = [
            textures[0].create_view(&wgpu::TextureViewDescriptor::default()),
            textures[1].create_view(&wgpu::TextureViewDescriptor::default()),
        ];
        let sources = [
            gpu.tail_bind_group(&views[0], None),
            gpu.tail_bind_group(&views[1], None),
        ];
        Frames {
            views,
            sources,
            textures,
            current: 0,
        }
    }

    fn assemble(
        gpu: Gpu,
        target: Target,
        width: u32,
        height: u32,
        report: AdapterReport,
    ) -> Result<Self, String> {
        let (width, height) = (width.max(1), height.max(1));
        let depth = gpu.create_depth(width, height);
        let frames = Self::frames_of(&gpu, width, height);
        let layer = gpu.create_upload(width, height);
        let layer_source = gpu.tail_bind_group(
            &layer.create_view(&wgpu::TextureViewDescriptor::default()),
            None,
        );
        let screen = gpu.create_upload(width, height);
        let screen_source = gpu.tail_bind_group(
            &screen.create_view(&wgpu::TextureViewDescriptor::default()),
            None,
        );
        let lookup = gpu.create_upload(1 << READ_BACK_BITS, 1 << (READ_BACK_BITS * 2));
        let lookup_view = lookup.create_view(&wgpu::TextureViewDescriptor::default());
        let fade_texel = gpu.create_upload(1, 1);
        let fade_view = fade_texel.create_view(&wgpu::TextureViewDescriptor::default());
        let vignette_texel = gpu.create_upload(1, 1);
        let vignette_view = vignette_texel.create_view(&wgpu::TextureViewDescriptor::default());
        let vertex_buffer = Self::vertex_buffer_of(&gpu, 1 << 20);
        let uniform_buffer = Self::uniform_buffer_of(&gpu, 16 * UNIFORM_SLOT);
        let pass_bind_group = Self::pass_bind_group_of(&gpu, &uniform_buffer);
        Ok(Self {
            gpu,
            target,
            width,
            height,
            depth,
            frames,
            layer,
            layer_source,
            screen,
            screen_source,
            screen_held: None,
            screen_uploads: 0,
            screen_composites: 0,
            lookup,
            lookup_view,
            fade_texel,
            fade_view,
            vignette_texel,
            vignette_view,
            textures: Vec::new(),
            stage_albedo: stage_albedo::Held::default(),
            vertex_buffer,
            uniform_buffer,
            pass_bind_group,
            pass: Pass::default(),
            begun: false,
            passes: 0,
            clear: [0; 4],
            viewport: Viewport::frame(width, height),
            fog_colour: [0, 0, 0],
            fog_depth: None,
            snapshot: None,
            failure: None,
            surface_faults: 0,
            acquire_seconds: 0.0,
            acquires: [0; 3],
            unsupported_reported: false,
            dropped: 0,
            hud: None,
            instruments: None,
            vr_panel: None,
            instruments_refused_reported: false,
            hud_refused_reported: false,
            remade: None,
            interior: None,
            world: None,
            instanced: None,
            foliage: None,
            lamps: Vec::new(),
            terrain: terrain::Held::default(),
            sky: sky::Held::default(),
            plumes: plumes::Held::default(),
            water: water::Held::default(),
            dolls: None,
            dolls_refused_reported: false,
            feed: None,
            mirror: None,
            shadow: shadow_map::Frame::default(),
            thermal_glass: thermal_glass::Held::default(),
            scene_scale: scene_scale::Held::default(),
            scale_dynamic: scale_dynamic::Held::default(),
            smaa: smaa::Held::default(),
            bloom: bloom::Held::default(),
            haze: mech_glow::Held::default(),
            shockwave: shockwave::Held::default(),
            report,
        })
    }

    fn vertex_buffer_of(gpu: &Gpu, size: u64) -> wgpu::Buffer {
        gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("vertices"),
            size,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        })
    }

    fn uniform_buffer_of(gpu: &Gpu, size: u64) -> wgpu::Buffer {
        gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("passes"),
            size,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        })
    }

    fn pass_bind_group_of(gpu: &Gpu, buffer: &wgpu::Buffer) -> wgpu::BindGroup {
        let shadow = gpu.shadow.binding();
        let [map, compare] = shadow.entries();
        gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("pass"),
            layout: &gpu.pass_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                        buffer,
                        offset: 0,
                        size: NonZeroU64::new(UNIFORM_SIZE),
                    }),
                },
                map,
                compare,
            ],
        })
    }

    /// Upload every image once, in the order the stage's handles index
    /// them: `TextureHandle(n)` is `images[n]`. An inconsistent image gets
    /// no texture, and a submission naming it draws nothing, as on the
    /// software device.
    pub fn upload_images(&mut self, images: &[Texture]) {
        self.stage_albedo = stage_albedo::Held::default();
        self.textures = images
            .iter()
            .map(|image| {
                image.is_consistent().then(|| {
                    self.gpu.image_bind_group(
                        u32::from(image.width),
                        u32::from(image.height),
                        image.texels.as_flattened(),
                        image.carries_alpha(),
                    )
                })
            })
            .collect();
    }

    /// How many images are resident.
    #[must_use]
    pub fn resident_images(&self) -> usize {
        self.textures.iter().flatten().count()
    }

    /// **Why the device was lost**, once it has been ([`DeviceLoss`]).
    /// Nothing made or drawn on it reaches the window again, so its owner
    /// drops it and opens another.
    #[must_use]
    pub fn lost(&self) -> Option<String> {
        self.gpu.lost.get()
    }

    /// **A loss on purpose**, for testing the recovery
    /// (`MERCS_SHELL_LOSE_DEVICE`): the device is destroyed, which leaves it
    /// as a lost one is (every later resource invalid, every acquire a
    /// generic failure). wgpu reports a destroyed device as destroyed rather
    /// than lost, so the loss is marked here first.
    pub fn lose_for_test(&self, why: &str) {
        let said = format!("the graphics device was lost: {why}");
        eprintln!("renderer: {said}");
        *self
            .gpu
            .last_error
            .lock()
            .unwrap_or_else(|e| e.into_inner()) = Some(said.clone());
        self.gpu.lost.mark(said);
        self.gpu.device.destroy();
    }

    /// The screen layer's traffic: uploads paid, and frames it was
    /// composited on. The second over the first is how many frames a
    /// repaint bought, which is the whole claim of the resident layer.
    #[must_use]
    pub fn screen_traffic(&self) -> (u64, u64) {
        (self.screen_uploads, self.screen_composites)
    }

    /// Follow the window to a new size: the surface is reconfigured, the
    /// frame textures, the two layers and the depth attachment remade, and
    /// the next frame draws at it. **The screen it holds is forgotten**, so
    /// the next `screen` uploads whatever the caller repainted at the new
    /// size rather than compositing a texture of the old one.
    pub fn resize(&mut self, width: u32, height: u32) {
        self.resize_frame(width, height);
        self.resize_surface(width, height);
    }

    /// **The frame alone to a new size**, the window's surface kept as it
    /// is: the frame textures, the two layers and the depth attachment
    /// remade, as [`Self::resize`] does. A frame of another size than the
    /// window's is shown fitted to it ([`mirror`]); a VR session's two eyes
    /// side by side are drawn so (V3).
    pub fn resize_frame(&mut self, width: u32, height: u32) {
        // A scaled scene left open is put away first: the sizes below are
        // the frame's own (`scene_scale`).
        self.drop_scaled_scene();
        self.width = width.max(1);
        self.height = height.max(1);
        self.depth = self.gpu.create_depth(self.width, self.height);
        self.frames = Self::frames_of(&self.gpu, self.width, self.height);
        self.layer = self.gpu.create_upload(self.width, self.height);
        self.layer_source = self.gpu.tail_bind_group(
            &self
                .layer
                .create_view(&wgpu::TextureViewDescriptor::default()),
            None,
        );
        self.screen = self.gpu.create_upload(self.width, self.height);
        self.screen_source = self.gpu.tail_bind_group(
            &self
                .screen
                .create_view(&wgpu::TextureViewDescriptor::default()),
            None,
        );
        self.screen_held = None;
        if let Target::Offscreen { .. } = self.target {
            self.target = Self::offscreen(&self.gpu, self.width, self.height);
        }
    }

    /// **The window's surface alone to a new size**, the frame kept: what a
    /// resized window asks while the frame is a headset's (V3). Headless,
    /// nothing.
    pub fn resize_surface(&mut self, width: u32, height: u32) {
        if let Target::Surface {
            surface, config, ..
        } = &mut self.target
        {
            config.width = width.max(1);
            config.height = height.max(1);
            surface.configure(&self.gpu.device, config);
        } else if let Target::Suspended { config, .. } = &mut self.target {
            config.width = width.max(1);
            config.height = height.max(1);
        }
    }

    /// **The window's surface let go** (the android lane, 2026-11-27): what
    /// a handler's `suspended` calls. On Android the platform destroys the
    /// native window when the app leaves the screen, and a surface on it
    /// must be dropped before the event returns. The device, its pipelines
    /// and everything resident stay; frames are skipped (`begin_frame` and
    /// `show` answer `Ok(false)`) until [`Self::resume_surface`]. Headless,
    /// or already suspended, nothing. The desktop platforms never send
    /// `Suspended`, so nothing calls this there.
    pub fn suspend_surface(&mut self) {
        let Target::Surface {
            config,
            current,
            instance,
            adapter,
            ..
        } = &mut self.target
        else {
            return;
        };
        // An acquired frame goes before its surface.
        drop(current.take());
        let suspended = Target::Suspended {
            config: config.clone(),
            instance: instance.clone(),
            adapter: adapter.clone(),
        };
        self.target = suspended;
    }

    /// **A new surface on `window`** after [`Self::suspend_surface`], on the
    /// same device and in the same format, at the window's size now (a
    /// turned phone comes back at another). Not suspended, nothing. A
    /// surface that cannot be made, or no longer offers the format the
    /// pipelines were built for, is an error and the device stays suspended.
    pub fn resume_surface(&mut self, window: Arc<Window>) -> Result<(), String> {
        let Target::Suspended {
            config,
            instance,
            adapter,
        } = &mut self.target
        else {
            return Ok(());
        };
        let size = window.inner_size();
        if size.width > 0 && size.height > 0 {
            config.width = size.width;
            config.height = size.height;
        }
        let surface = instance
            .create_surface(window)
            .map_err(|error| format!("no surface: {error}"))?;
        let formats = surface.get_capabilities(adapter).formats;
        if !formats.contains(&config.format) {
            return Err(format!(
                "the new surface does not offer {:?} (it offers {formats:?})",
                config.format
            ));
        }
        surface.configure(&self.gpu.device, config);
        let resumed = Target::Surface {
            surface,
            config: config.clone(),
            current: None,
            instance: instance.clone(),
            adapter: adapter.clone(),
        };
        self.target = resumed;
        self.surface_faults = 0;
        Ok(())
    }

    /// Whether the window's surface is let go ([`Self::suspend_surface`]).
    #[must_use]
    pub fn surface_suspended(&self) -> bool {
        matches!(self.target, Target::Suspended { .. })
    }

    /// The target's size: the frame's, or the scene's while a scaled scene
    /// is open ([`scene_scale`]; [`Self::output_size`] is the frame's
    /// either way).
    #[must_use]
    pub fn size(&self) -> (u32, u32) {
        (self.width, self.height)
    }

    /// Start a frame: acquire the surface and record the clear. `Ok(false)`
    /// is a frame to skip — a lost or outdated surface has been
    /// reconfigured, and the next one presents; the original recovers only
    /// on window activation, and doing it on the device's own report is the
    /// departure ADR 0015 records.
    /// The last frame's wait for the window's image, seconds.
    #[must_use]
    pub fn acquire_seconds(&self) -> f64 {
        self.acquire_seconds
    }

    /// **The window's images asked for since the last call**, `[got,
    /// timeout, outdated or lost]`, and the count started again.
    pub fn take_acquires(&mut self) -> [u64; 3] {
        std::mem::take(&mut self.acquires)
    }

    pub fn begin_frame(&mut self, background: [u8; 4]) -> Result<bool, String> {
        pass_census::frame();
        self.failure = None;
        // A scaled scene the last frame left open (it ended without its
        // present) is put away: this frame starts in its own set, and asks
        // for a share itself if it wants one (`scene_scale`), for its
        // anti-aliasing (`smaa`) and for its bloom (`bloom`).
        self.drop_scaled_scene();
        self.forget_anti_aliasing();
        self.forget_bloom();
        self.forget_heat_haze();
        self.forget_shockwave();
        if self.surface_suspended() {
            return Ok(false);
        }
        // **The window's image at the frame's start**, as ever, unless it is
        // asked for at its present ([`late_acquire`]).
        if !late_acquire() && !self.acquire_image()? {
            return Ok(false);
        }
        self.begun = true;
        self.passes = 0;
        self.clear = background;
        self.dropped = 0;
        self.frames.current = 0;
        self.fog_colour = [0, 0, 0];
        self.pass.restart();
        self.shadow.next_frame();
        self.begin_viewport(Viewport::frame(self.width, self.height));
        self.gpu.timer.begin_frame(&self.gpu);
        Ok(true)
    }

    /// **The window's image for this frame**, into the surface's `current`:
    /// whether there is one to present into (a timed out, lost or out of
    /// date image skips the frame, the surface configured again where it is
    /// lost or out of date). Headless, or the image already in hand, there is
    /// nothing to ask for.
    fn acquire_image(&mut self) -> Result<bool, String> {
        let Target::Surface {
            surface,
            config,
            current,
            ..
        } = &mut self.target
        else {
            return Ok(true);
        };
        if current.is_some() {
            return Ok(true);
        }
        let acquiring = std::time::Instant::now();
        let acquired = surface.get_current_texture();
        self.acquire_seconds = acquiring.elapsed().as_secs_f64();
        match acquired {
            Ok(frame) => {
                self.acquires[0] += 1;
                self.surface_faults = 0;
                *current = Some(frame);
                Ok(true)
            }
            Err(wgpu::SurfaceError::Lost | wgpu::SurfaceError::Outdated) => {
                self.acquires[2] += 1;
                surface.configure(&self.gpu.device, config);
                Ok(false)
            }
            Err(wgpu::SurfaceError::Timeout) => {
                self.acquires[1] += 1;
                Ok(false)
            }
            Err(wgpu::SurfaceError::Other) => {
                current.take();
                retry_surface(&mut self.surface_faults, &self.gpu, surface, config)
            }
            Err(error) => Err(format!("the surface failed: {error}")),
        }
    }

    /// Append the current viewport's uniforms as a new slot.
    fn push_uniform(&mut self) -> u32 {
        let slot = (self.pass.uniforms.len() as u64 / UNIFORM_SLOT) as u32;
        let (w, h) = self.viewport.size();
        let (min, max) = self.viewport.depth_range;
        let fog = self.fog_colour.map(|c| f32::from(c) / 255.0);
        // The fog's ramp (N11) rides in the law's spare lane.
        let (far, scale, curve) = self.fog_depth.map_or((0.0, 1.0, 0.0), |law| {
            (law.distance, law.scale, law.curve.index())
        });
        let mut values: Vec<f32> = vec![
            w as f32, h as f32, min, max, fog[0], fog[1], fog[2], 1.0, far, scale, curve, 0.0,
        ];
        // The stage's shadow terms (N18), zero unless its faces receive.
        values.extend(shadow_map::stage_floats(&self.shadow));
        let start = self.pass.uniforms.len();
        self.pass.uniforms.resize(start + UNIFORM_SLOT as usize, 0);
        for (i, value) in values.iter().enumerate() {
            self.pass.uniforms[start + i * 4..start + i * 4 + 4]
                .copy_from_slice(&value.to_le_bytes());
        }
        slot
    }

    /// A rectangle in frame pixels as a scissor on the target, or `None`
    /// off it.
    fn scissor_of(&self, rect: Rect) -> Option<[u32; 4]> {
        let x0 = rect.x.max(0);
        let y0 = rect.y.max(0);
        let x1 = rect
            .x
            .saturating_add(rect.width.max(0))
            .min(self.width as i32);
        let y1 = rect
            .y
            .saturating_add(rect.height.max(0))
            .min(self.height as i32);
        (x1 > x0 && y1 > y0).then(|| [x0 as u32, y0 as u32, (x1 - x0) as u32, (y1 - y0) as u32])
    }

    /// Record a run of triangles from a fan.
    fn push_fan(&mut self, key: PipelineKey, texture: Option<u32>, vertices: &[DeviceVertex]) {
        self.pass.push_fan(key, texture, vertices);
    }

    /// The pipeline and image a submission in this state draws with, or why
    /// it draws nothing. Changes nothing, so a caller can ask once for a
    /// run and still fall back to [`Device::submit`] for each.
    fn state_of(
        &self,
        mode: Mode,
        shading: VertexShading,
        texture: Option<TextureHandle>,
        policy: DepthPolicy,
    ) -> Result<(PipelineKey, Option<u32>), Undrawn> {
        let kind = Kind::of(mode, shading).ok_or(Undrawn::NoPipeline)?;
        let texture = if mode.is_textured() {
            match texture {
                Some(handle)
                    if self
                        .textures
                        .get(handle.0 as usize)
                        .is_some_and(Option::is_some) =>
                {
                    Some(handle.0)
                }
                // An image that did not resolve: the stage sends a flat
                // face in that case, so this is a caller's error and draws
                // nothing, as on the software device.
                _ => return Err(Undrawn::NoImage),
            }
        } else {
            None
        };
        let key = PipelineKey {
            kind,
            test: policy.test,
            // A floored policy's colour leaves the depth to its own draw.
            write: policy.write && Self::floor_pass_of(kind, policy).is_none(),
            offset_steps: policy.offset_steps.round() as i16,
            colour: true,
            alpha_floor: 0,
        };
        Ok((key, texture))
    }

    /// **The depth-only draw a floored policy adds after its colour** (ADR
    /// 0150, [`DepthPolicy::write_floor`]): the same fan again, touching no
    /// colour, discarding every texel below the floor and writing the depth
    /// of the rest, so a rotor's blades hide what is drawn after them behind
    /// them and its faint disc hides nothing. `None` for every other policy,
    /// and for a kind that does not key (an opaque texel or a flat colour is
    /// whole, and writes as [`DepthPolicy::write`] says).
    fn floor_pass_of(kind: Kind, policy: DepthPolicy) -> Option<PipelineKey> {
        (policy.write && policy.write_floor > 0 && kind.keys()).then_some(PipelineKey {
            kind,
            test: policy.test,
            write: true,
            offset_steps: policy.offset_steps.round() as i16,
            colour: false,
            alpha_floor: policy.write_floor,
        })
    }

    /// Ensure the buffers hold the pass and upload it.
    fn upload_pass(&mut self) {
        let vertex_bytes = self.pass.vertices.len() as u64;
        if vertex_bytes > self.vertex_buffer.size() {
            self.vertex_buffer =
                Self::vertex_buffer_of(&self.gpu, vertex_bytes.next_power_of_two());
        }
        if vertex_bytes > 0 {
            self.gpu
                .queue
                .write_buffer(&self.vertex_buffer, 0, &self.pass.vertices);
        }
        let uniform_bytes = self.pass.uniforms.len() as u64;
        if uniform_bytes > self.uniform_buffer.size() {
            self.uniform_buffer =
                Self::uniform_buffer_of(&self.gpu, uniform_bytes.next_power_of_two());
            self.pass_bind_group = Self::pass_bind_group_of(&self.gpu, &self.uniform_buffer);
        }
        if uniform_bytes > 0 {
            self.gpu
                .queue
                .write_buffer(&self.uniform_buffer, 0, &self.pass.uniforms);
        }
    }

    /// Replay the recorded pass through one render pass into the current
    /// frame texture and submit it: the first pass of a frame clears, the
    /// rest load.
    fn encode_pass(&mut self) {
        let cpu = self.gpu.timer.cpu_start();
        // Every pipeline the pass reaches, built before the pass borrows
        // them; a key outside the issued set is built here, in its own
        // error scope, and a refusal loses the draw rather than the frame.
        let wanted: Vec<PipelineKey> = self
            .pass
            .commands
            .iter()
            .filter_map(|command| match command {
                Command::Draw { key, .. } if !self.gpu.pipelines.contains_key(key) => Some(*key),
                _ => None,
            })
            .collect();
        crate::lit_split::mark("device: before");
        for key in wanted {
            self.gpu
                .device
                .push_error_scope(wgpu::ErrorFilter::Validation);
            self.gpu.build_pipeline(key);
            if let Some(error) = block_on(self.gpu.device.pop_error_scope()) {
                self.gpu.pipelines.remove(&key);
                eprintln!("renderer: no pipeline for {key:?}: {error}");
            }
        }
        crate::lit_split::mark("device: pipelines");
        self.upload_pass();
        crate::lit_split::mark("device: up pass");
        self.upload_remade_pass();
        crate::lit_split::mark("device: up remade");
        self.upload_interior_pass();
        crate::lit_split::mark("device: up interior");
        self.upload_world_pass();
        crate::lit_split::mark("device: up world");
        self.dress_stage();
        crate::lit_split::mark("device: dress stage");
        self.upload_instanced_pass();
        self.upload_foliage_pass();
        crate::lit_split::mark("device: up instanced");
        self.upload_terrain_pass();
        crate::lit_split::mark("device: up terrain");
        self.upload_sky_pass();
        crate::lit_split::mark("device: up sky");
        self.upload_plumes_pass();
        crate::lit_split::mark("device: up plumes");
        self.upload_water_pass();
        crate::lit_split::mark("device: up water");
        self.upload_shadow_pass();
        crate::lit_split::mark("device: up shadow");
        let cpu = self.gpu.timer.cpu(gpu_timer::CpuPart::Uploads, cpu);
        let first = self.passes == 0;
        let clear = self.clear.map(|c| f64::from(c) / 255.0);
        let mut encoder = self
            .gpu
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("pass"),
            });
        self.gpu.timer.set_eye(self.stereo_eye());
        let scene = self.gpu.timer.scene();
        self.gpu.timer.open(&mut encoder, scene);
        // The craters' bake (ADR 0125's "Cost"), its own row: what changed
        // since it last drew.
        self.gpu
            .timer
            .mark(&mut encoder, gpu_timer::Part::WorldBake);
        self.encode_crater_bake(&mut encoder);
        // The water's marks stamped into their window (ADR 0218), charged
        // to the water's row.
        self.gpu
            .timer
            .mark(&mut encoder, gpu_timer::Part::WorldWater);
        self.encode_water_marks(&mut encoder);
        // **The clouds' volume** (ADR 0263, `MERCS_SKY_CLOUDS=volume`): the
        // pass's march and resolve, its own row; nothing unless the lever
        // asked and a view took it.
        if self.sky_volume_waiting() {
            self.gpu
                .timer
                .mark(&mut encoder, gpu_timer::Part::WorldSkyVolume);
            self.encode_sky_volume(&mut encoder);
        }
        self.gpu.timer.mark(&mut encoder, scene);
        crate::lit_split::mark("device: begin");
        self.encode_shadow_map(&mut encoder);
        crate::lit_split::mark("rec: shadow map");
        self.encode_interior_shadows(&mut encoder);
        self.encode_interior_lights(&mut encoder);
        crate::lit_split::mark("rec: interior shadows");
        self.gpu.timer.mark(&mut encoder, scene);
        self.encode_world_fans(&mut encoder);
        crate::lit_split::mark("rec: world fans");
        // **The half-resolution plumes** (`plumes_dynamic::resolution`): the
        // render pass is ended at a view's plumes, they are drawn and laid
        // over the frame, and the pass begun again where it left off; what
        // the replay holds in force is carried over the break.
        let half_plumes = self.plumes_at_half();
        // **Drawn after the pass** (`plumes_dynamic::FORM_LEVER`): the views'
        // plumes kept for when the pass has run to its end, unbroken.
        let half_after = plumes_dynamic::half_form() == plumes_dynamic::HalfForm::After;
        let mut plumes_after: Vec<(plumes::Recorded, [f32; 4], [u32; 4])> = Vec::new();
        let mut from = 0;
        let mut segment_first = true;
        let mut cockpit_depth = false;
        let mut visible = false;
        // The uniform slot in force.
        let mut slot_in_force = 0;
        // A cascade's casters (N18) were drawn into the shadow map above.
        let mut casting = false;
        // The viewport and scissor in force, for a pass begun again.
        let mut view_rect: Option<[f32; 4]> = None;
        let mut view_scissor: Option<[u32; 4]> = None;
        loop {
            let mut split: Option<(usize, plumes::Recorded, [f32; 4], [u32; 4])> = None;
            {
                let clearing = first && segment_first;
                let occlusion = gpu_counts::occlusion_set(&self.gpu.device);
                let pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("pass"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &self.frames.views[self.frames.current],
                        depth_slice: None,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: if clearing {
                                wgpu::LoadOp::Clear(wgpu::Color {
                                    r: clear[0],
                                    g: clear[1],
                                    b: clear[2],
                                    a: 1.0,
                                })
                            } else {
                                wgpu::LoadOp::Load
                            },
                            store: wgpu::StoreOp::Store,
                        },
                    })],
                    depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                        view: &self.depth,
                        depth_ops: Some(wgpu::Operations {
                            load: if clearing {
                                wgpu::LoadOp::Clear(1.0)
                            } else {
                                wgpu::LoadOp::Load
                            },
                            store: wgpu::StoreOp::Store,
                        }),
                        stencil_ops: None,
                    }),
                    timestamp_writes: None,
                    occlusion_query_set: occlusion.as_ref(),
                });
                let mut pass = pass_census::Pass::new(pass, "hardware encode_pass pass");
                if segment_first {
                    cockpit_depth = self.encode_cockpit_depth_first(&mut pass);
                    self.encode_world_depth_first(&mut pass);
                } else if let Some([x, y, w, h]) = view_rect {
                    pass.set_viewport(x, y, w, h, 0.0, 1.0);
                    if let Some([sx, sy, sw, sh]) = view_scissor {
                        pass.set_scissor_rect(sx, sy, sw, sh);
                    }
                    pass.set_bind_group(
                        0,
                        &self.pass_bind_group,
                        &[slot_in_force * UNIFORM_SLOT as u32],
                    );
                }
                pass.set_vertex_buffer(0, self.vertex_buffer.slice(..));
                // Whether a remade draw has taken the pass's vertex buffer and
                // first group since.
                let mut rebind = false;
                // The stage's pipeline in force (`world::DRAW_LEAN_LEVER`):
                // forgotten whenever another draw may have set its own.
                let lean = world::draw_lean();
                let mut stage_pipeline: Option<&wgpu::RenderPipeline> = None;
                // The split's charge for the command before (item 17).
                let mut recorded_kind: Option<&'static str> = None;
                let mut last_draw: Option<(PipelineKey, Option<u32>)> = None;
                for (index, command) in self.pass.commands.iter().enumerate().skip(from) {
                    if let Some(kind) = recorded_kind.take() {
                        crate::lit_split::mark(kind);
                    }
                    let (kind, count) = command.split_names();
                    recorded_kind = Some(kind);
                    crate::lit_split::tally(count, 1.0);
                    if let Command::Draw { key, texture, .. } = command {
                        if last_draw != Some((*key, *texture)) {
                            crate::lit_split::tally("n: stage draw state changes", 1.0);
                        }
                        last_draw = Some((*key, *texture));
                    }
                    if let Command::Shadow(mark) = command {
                        casting = matches!(mark, shadow_map::Mark::Begin(_))
                            || (casting && !matches!(mark, shadow_map::Mark::End));
                        continue;
                    }
                    if casting {
                        continue;
                    }
                    // A draw for the bloom's glow alone (`bloom::encode_glow`)
                    // never reaches the frame.
                    if !self.pass.glow.is_empty()
                        && matches!(command, Command::Draw { .. } | Command::Plumes(_))
                        && bloom::glow_at(&self.pass.glow, index)
                            == mercs_render::device::EffectGlow::Only
                    {
                        continue;
                    }
                    self.gpu
                        .timer
                        .command(&self.gpu.device, &mut pass, command, visible);
                    gpu_counts::command(&self.gpu.device, &mut pass, command, visible);
                    match command {
                        Command::Viewport {
                            rect,
                            scissor,
                            slot,
                        } => {
                            pass.set_viewport(rect[0], rect[1], rect[2], rect[3], 0.0, 1.0);
                            view_rect = Some(*rect);
                            view_scissor = *scissor;
                            visible = scissor.is_some();
                            if let Some([x, y, w, h]) = scissor {
                                pass.set_scissor_rect(*x, *y, *w, *h);
                            }
                            pass.set_bind_group(
                                0,
                                &self.pass_bind_group,
                                &[slot * UNIFORM_SLOT as u32],
                            );
                            slot_in_force = *slot;
                        }
                        Command::Uniform { slot } => {
                            pass.set_bind_group(
                                0,
                                &self.pass_bind_group,
                                &[slot * UNIFORM_SLOT as u32],
                            );
                            slot_in_force = *slot;
                        }
                        Command::Resident(recorded) => {
                            if visible {
                                self.encode_remade(&mut pass, recorded);
                                rebind = true;
                            }
                        }
                        Command::Interior(recorded) => {
                            if visible {
                                self.encode_interior(&mut pass, recorded, cockpit_depth);
                                rebind = true;
                            }
                        }
                        Command::World(recorded) => {
                            if visible {
                                self.encode_world(&mut pass, recorded);
                                rebind = true;
                            }
                        }
                        Command::Instanced(recorded) => {
                            if visible {
                                self.encode_instanced(&mut pass, recorded);
                                rebind = true;
                            }
                        }
                        Command::Terrain(recorded) => {
                            if visible {
                                self.encode_terrain(&mut pass, recorded);
                                rebind = true;
                            }
                        }
                        Command::Sky(recorded) => {
                            if visible {
                                self.encode_sky(&mut pass, recorded);
                                rebind = true;
                            }
                        }
                        Command::Plumes(recorded) => {
                            if visible {
                                if half_plumes
                                    && let (Some(rect), Some(scissor)) = (view_rect, view_scissor)
                                {
                                    if half_after {
                                        plumes_after.push((recorded.clone(), rect, scissor));
                                        continue;
                                    }
                                    split = Some((index, recorded.clone(), rect, scissor));
                                    break;
                                }
                                self.encode_plumes(&mut pass, recorded);
                                rebind = true;
                            }
                        }
                        Command::Water(recorded) => {
                            if visible {
                                self.encode_water(&mut pass, recorded);
                                rebind = true;
                            }
                        }
                        Command::Shadow(_) => {}
                        Command::Scissor { scissor } => {
                            view_scissor = *scissor;
                            visible = scissor.is_some();
                            if let Some([x, y, w, h]) = scissor {
                                pass.set_scissor_rect(*x, *y, *w, *h);
                            }
                        }
                        Command::Draw {
                            key,
                            texture,
                            vertices,
                        } => {
                            if !visible {
                                continue;
                            }
                            let Some(pipeline) = self.gpu.pipelines.get(key) else {
                                continue;
                            };
                            if rebind {
                                pass.set_vertex_buffer(0, self.vertex_buffer.slice(..));
                                pass.set_bind_group(
                                    0,
                                    &self.pass_bind_group,
                                    &[slot_in_force * UNIFORM_SLOT as u32],
                                );
                                rebind = false;
                                stage_pipeline = None;
                            }
                            let image = texture
                                .and_then(|index| {
                                    self.stage_albedo.group(index).or_else(|| {
                                        self.textures.get(index as usize).and_then(Option::as_ref)
                                    })
                                })
                                .unwrap_or(&self.gpu.blank);
                            // P12: a frame the stage draws from its strokes.
                            let (pipeline, image) = texture
                                .and_then(|index| self.stage_albedo.drawn(index, key))
                                .unwrap_or((pipeline, image));
                            if !lean || stage_pipeline != Some(pipeline) {
                                pass.set_pipeline(pipeline);
                                stage_pipeline = Some(pipeline);
                            }
                            pass.set_bind_group(1, image, &[]);
                            pass.draw(vertices.clone(), 0..1);
                        }
                    }
                }
                if let Some(kind) = recorded_kind.take() {
                    crate::lit_split::mark(kind);
                }
                gpu_counts::end(&self.gpu.device, &mut pass);
            }
            let Some((index, recorded, rect, scissor)) = split else {
                break;
            };
            // The half passes a row of their own (between the passes, so
            // a submission's edge): what Dynamic scales to full's cost.
            self.gpu
                .timer
                .mark(&mut encoder, gpu_timer::Part::WorldPlumes);
            self.encode_plumes_half(&mut encoder, &recorded, rect, scissor);
            self.gpu.timer.mark(&mut encoder, scene);
            from = index + 1;
            segment_first = false;
        }
        // The plumes kept for the pass's end, each view's laid over it.
        for (recorded, rect, scissor) in &plumes_after {
            self.gpu
                .timer
                .mark(&mut encoder, gpu_timer::Part::WorldPlumes);
            self.encode_plumes_half(&mut encoder, recorded, *rect, *scissor);
            self.gpu.timer.mark(&mut encoder, scene);
        }
        // **The bloom's effects' glow** (ADR 0230), drawn again against the
        // depth the pass leaves, its own row.
        if !self.pass.glow.is_empty() {
            self.gpu
                .timer
                .mark(&mut encoder, gpu_timer::Part::BloomFeed);
            self.encode_glow(&mut encoder);
        }
        self.gpu.timer.close(&mut encoder);
        crate::lit_split::mark("device: record");
        let cpu = self.gpu.timer.cpu(gpu_timer::CpuPart::Record, cpu);
        gpu_counts::resolve(&self.gpu.device, &mut encoder);
        self.gpu.queue.submit([encoder.finish()]);
        gpu_counts::read(&self.gpu.device);
        crate::lit_split::mark("device: submit");
        self.gpu.timer.cpu(gpu_timer::CpuPart::Submit, cpu);
        self.gpu.timer.scene_done();
        self.passes += 1;
        // The next pass starts from the viewport in force.
        self.pass.restart();
        self.clear_shadow_pass();
        let viewport = self.viewport;
        self.record_viewport(viewport);
        self.carry_glow();
    }

    /// **The world's opaque faces' depth, before the rest of the pass**
    /// (lane city-gpu, `world::PREPASS_LEVER`): each world call's opaque
    /// faces, depth alone, in its own viewport and scissor, after the
    /// cockpit's depth and before any command is replayed, so each pixel's
    /// nearest face is the only one shaded there. Charged to its own row of
    /// the GPU timer (`world_prepass`).
    fn encode_world_depth_first(&self, pass: &mut wgpu::RenderPass<'_>) {
        let pass = &mut pass_census::In::new(pass, "hardware encode_world_depth_first");
        if !self.world_prepasses() {
            return;
        }
        let mut rect = None;
        let mut scissor = None;
        let mut casting = false;
        let mut charged = false;
        for command in &self.pass.commands {
            match command {
                Command::Shadow(mark) => {
                    casting = matches!(mark, shadow_map::Mark::Begin(_))
                        || (casting && !matches!(mark, shadow_map::Mark::End));
                }
                _ if casting => {}
                Command::Viewport {
                    rect: r,
                    scissor: s,
                    ..
                } => {
                    rect = Some(*r);
                    scissor = *s;
                }
                Command::Scissor { scissor: s } => scissor = *s,
                Command::World(recorded) => {
                    let (Some([x, y, w, h]), Some([sx, sy, sw, sh])) = (rect, scissor) else {
                        continue;
                    };
                    if !charged {
                        self.gpu.timer.switch_in_pass(
                            &self.gpu.device,
                            pass,
                            gpu_timer::Part::WorldPrepass,
                        );
                        gpu_counts::stretch(&self.gpu.device, pass, "view_world_prepass");
                        charged = true;
                    }
                    pass.set_viewport(x, y, w, h, 0.0, 1.0);
                    pass.set_scissor_rect(sx, sy, sw, sh);
                    self.encode_world_prepass(pass, recorded);
                }
                _ => {}
            }
        }
    }

    /// **The cockpit interior's depth, before the world** (audit finding 2,
    /// 2026-10-11): each visible opaque interior draw's depth pass, in its
    /// own viewport and scissor, at the start of the render pass. The world
    /// is drawn first and the cockpit after it, so without this every world
    /// fragment behind the dash was shaded and then painted over. `true`
    /// when the pass's interior draws have their depth already. Charged to
    /// the interior's row of the GPU timer.
    fn encode_cockpit_depth_first(&self, pass: &mut wgpu::RenderPass<'_>) -> bool {
        let pass = &mut pass_census::In::new(pass, "hardware encode_cockpit_depth_first");
        if !self.interior_depth_first() {
            return false;
        }
        let mut rect = None;
        let mut scissor = None;
        let mut casting = false;
        for command in &self.pass.commands {
            // The viewport and scissor in force as the replay tracks them.
            match command {
                Command::Shadow(mark) => {
                    casting = matches!(mark, shadow_map::Mark::Begin(_))
                        || (casting && !matches!(mark, shadow_map::Mark::End));
                }
                _ if casting => {}
                Command::Viewport {
                    rect: r,
                    scissor: s,
                    ..
                } => {
                    rect = Some(*r);
                    scissor = *s;
                }
                Command::Scissor { scissor: s } => scissor = *s,
                Command::Interior(recorded) if !recorded.glass && !recorded.glow => {
                    let (Some([x, y, w, h]), Some([sx, sy, sw, sh])) = (rect, scissor) else {
                        continue;
                    };
                    self.gpu
                        .timer
                        .command(&self.gpu.device, pass, command, true);
                    pass.set_viewport(x, y, w, h, 0.0, 1.0);
                    pass.set_scissor_rect(sx, sy, sw, sh);
                    self.encode_interior_depth_first(pass, recorded);
                }
                _ => {}
            }
        }
        true
    }

    /// Record a viewport's own command, with no depth clear.
    fn record_viewport(&mut self, viewport: Viewport) {
        let rect = viewport.rect;
        let scissor = self.scissor_of(rect);
        let slot = self.push_uniform();
        self.pass.commands.push(Command::Viewport {
            rect: [
                rect.x as f32,
                rect.y as f32,
                rect.width.max(0) as f32,
                rect.height.max(0) as f32,
            ],
            scissor,
            slot,
        });
    }

    /// Present the finished frame: the blit to the surface, submitted and
    /// presented. Reports the frame's first fault if it had one. Headless,
    /// nothing is presented; [`Hardware::read_back`] copies the frame out.
    pub fn present(&mut self) -> Result<(), String> {
        // A scaled scene nobody ended (a frame with no tail) ends here.
        self.finish_scaled_scene();
        if self.begun
            && !self
                .pass
                .commands
                .iter()
                .any(|c| matches!(c, Command::Draw { .. }))
            && self.passes == 0
        {
            // A frame with nothing submitted still clears.
            self.encode_pass();
        }
        self.begun = false;
        // **The window's image asked for only now** ([`late_acquire`]): the
        // frame was drawn and submitted into the device's own textures
        // without it. A frame whose image did not come is drawn and not shown.
        if late_acquire() {
            match self.acquire_image() {
                Ok(true) => {}
                Ok(false) => return self.failure.take().map_or(Ok(()), Err),
                Err(reason) => return Err(reason),
            }
        }
        if let Target::Surface { current, .. } = &mut self.target
            && let Some(frame) = current.take()
        {
            let view = frame
                .texture
                .create_view(&wgpu::TextureViewDescriptor::default());
            self.blit_to_window(&view, frame.texture.format(), self.frames.current);
            frame.present();
        }
        self.failure.take().map_or(Ok(()), Err)
    }

    /// The finished frame `index` to the window's `view`: texel for texel
    /// when the frame is the window's size, as ever; fitted through the
    /// [`mirror`] when it is not (a headset's eyes, V3).
    fn blit_to_window(
        &mut self,
        view: &wgpu::TextureView,
        format: wgpu::TextureFormat,
        index: usize,
    ) {
        let Target::Surface { config, .. } = &self.target else {
            return;
        };
        let window = (config.width, config.height);
        if window == (self.width, self.height) {
            self.gpu
                .tail_pass(Tail::Blit, view, &self.frames.sources[index]);
            return;
        }
        if self.mirror.as_ref().is_none_or(|m| m.format() != format) {
            self.mirror = Some(mirror::Mirror::new(&self.gpu.device, format));
        }
        if let Some(mirror) = &self.mirror {
            mirror.draw(
                &self.gpu.device,
                &self.gpu.queue,
                &self.gpu.timer,
                view,
                window,
                &self.frames.views[index],
                (self.width, self.height),
            );
        }
    }

    /// The finished shell, before the desktop mirror fits it to the window.
    pub(crate) fn shell_view(&self) -> &wgpu::TextureView {
        &self.frames.views[self.frames.current]
    }

    /// Show a frame the software rasteriser composed, through this device's
    /// surface: the framebuffer uploaded whole into a frame texture and
    /// blitted, texel for texel, as `present` blits the device's own. How
    /// the window shows the period rasteriser's frame while it is the one
    /// flying with this device up, so the window has one presentation path
    /// whichever device drew. `Ok(false)` is a frame to skip, as for `begin_frame`.
    /// Headless, the frame becomes the one `read_back` returns.
    pub fn show(&mut self, frame: &Framebuffer) -> Result<bool, String> {
        self.drop_scaled_scene();
        if self.surface_suspended() {
            return Ok(false);
        }
        if frame.width != self.width || frame.height != self.height {
            return Err(format!(
                "the frame is {}x{} and the device {}x{}",
                frame.width, frame.height, self.width, self.height
            ));
        }
        self.failure = None;
        self.begun = false;
        self.frames.current = 0;
        Gpu::write_image(
            &self.gpu.queue,
            &self.frames.textures[0],
            self.width,
            self.height,
            frame.colour.as_flattened(),
        );
        if let Target::Surface {
            surface, config, ..
        } = &mut self.target
        {
            let current = match surface.get_current_texture() {
                Ok(current) => {
                    self.surface_faults = 0;
                    current
                }
                Err(wgpu::SurfaceError::Lost | wgpu::SurfaceError::Outdated) => {
                    surface.configure(&self.gpu.device, config);
                    return Ok(false);
                }
                Err(wgpu::SurfaceError::Timeout) => return Ok(false),
                Err(wgpu::SurfaceError::Other) => {
                    return retry_surface(&mut self.surface_faults, &self.gpu, surface, config);
                }
                Err(error) => return Err(format!("the surface failed: {error}")),
            };
            let view = current
                .texture
                .create_view(&wgpu::TextureViewDescriptor::default());
            self.blit_to_window(&view, current.texture.format(), 0);
            current.present();
        }
        self.failure.take().map_or(Ok(true), Err)
    }

    /// Wait for the device to finish everything submitted: what a
    /// measurement of the frame wants.
    pub fn wait(&mut self) -> Result<(), String> {
        gpu_wait::poll_wait(&self.gpu.device, "waiting for the frame")
            .map_err(|error| format!("the device did not finish: {error}"))?;
        self.failure.take().map_or(Ok(()), Err)
    }

    /// **The load's uploads carried and finished** ([`gpu_wait::settle`]):
    /// what a mission calls once its images, Mechs, world and HUD art are
    /// up, so their staging copies are let go behind the loading screen
    /// rather than held to the first frame and waited for there.
    pub fn settle(&mut self) -> Result<(), String> {
        gpu_wait::settle(
            &self.gpu.device,
            &self.gpu.queue,
            "finishing the load's uploads",
        )
        .map_err(|error| format!("the device did not finish: {error}"))?;
        self.failure.take().map_or(Ok(()), Err)
    }

    /// The pipeline cache written once the load's pipelines are made
    /// (`MERCS_PIPELINE_CACHE`; nothing without it).
    pub fn save_pipeline_cache(&self, why: &str) {
        pipeline_cache::save(&self.gpu.device, why);
    }

    /// **What the first frame would make, made at load**: the terrain's
    /// store and the ground's pipeline when the mission draws a relief
    /// ground, the horizon band's pipeline when it draws the band, and the
    /// instruments'. Each is the store its first draw would have made, made
    /// earlier, so no frame differs. With the driver's shader cache cold,
    /// as on a new build's first flight, they cost frame 0 about 230 ms.
    /// And the thermal view's glass pipes where the flight looks through
    /// the glass, which its first light-amplified frame would make.
    pub fn warm_up(&mut self, relief_ground: bool, horizon_band: bool, thermal_glass: bool) {
        // A load turns the window's loop between the pipelines (ADR 0315).
        if relief_ground {
            self.warm_terrain();
            crate::flight_loading::breathe();
        }
        if horizon_band {
            self.band_store();
            crate::flight_loading::breathe();
        }
        if thermal_glass {
            self.thermal_glass_pipes();
            crate::flight_loading::breathe();
        }
        if let Err(reason) = self.instruments_store() {
            println!("renderer: the instruments are not ready at load ({reason})");
        }
    }

    /// Compile the join's first effects between turns of the loading loop.
    /// Use the draw paths' stores, without recording a draw or deciding the
    /// dynamic particle resolution for a frame that has not started.
    #[cfg(target_os = "linux")]
    pub fn warm_join(&mut self, plumes: bool, modern: bool, spires: bool) {
        crate::flight_loading::breathe();
        if plumes && self.prepare_plumes() {
            crate::flight_loading::breathe();
            self.warm_half_plumes();
            crate::flight_loading::breathe();
        }
        if modern && self.prepare_modern_sky() {
            crate::flight_loading::breathe();
            if spires {
                self.prepare_spires();
                crate::flight_loading::breathe();
            }
        }
    }

    /// The headless frame as a framebuffer, colour only; the depth stays
    /// cleared. Copies the frame out and waits for the device.
    pub fn read_back(&mut self) -> Result<Framebuffer, String> {
        self.finish_scaled_scene();
        self.begun = false;
        let Target::Offscreen {
            readback,
            padded_row,
        } = &self.target
        else {
            return Err("only a headless device reads back".into());
        };
        Self::copy_out(
            &self.gpu,
            &self.frames,
            readback,
            *padded_row,
            self.width,
            self.height,
        )
        .and_then(|frame| self.failure.take().map_or(Ok(frame), Err))
    }

    /// What the window was just shown: the finished frame texture copied
    /// out, on any target. An instrument for a flight report that a
    /// headless frame cannot reproduce.
    pub fn snapshot(&mut self) -> Result<Framebuffer, String> {
        if let Target::Offscreen { .. } = &self.target {
            return self.read_back();
        }
        self.finish_scaled_scene();
        let (width, height) = (self.width, self.height);
        let padded_row = (width * 4).div_ceil(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT)
            * wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
        let size = u64::from(padded_row) * u64::from(height);
        if self
            .snapshot
            .as_ref()
            .is_none_or(|(buffer, _)| buffer.size() != size)
        {
            self.snapshot = Some((
                self.gpu.device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("snapshot"),
                    size,
                    usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
                    mapped_at_creation: false,
                }),
                padded_row,
            ));
        }
        let (buffer, padded_row) = self.snapshot.as_ref().expect("made above");
        Self::copy_out(&self.gpu, &self.frames, buffer, *padded_row, width, height)
    }

    /// Copy the current frame texture into `readback`, map it, and read it
    /// out as a framebuffer.
    fn copy_out(
        gpu: &Gpu,
        frames: &Frames,
        readback: &wgpu::Buffer,
        padded_row: u32,
        width: u32,
        height: u32,
    ) -> Result<Framebuffer, String> {
        let mut encoder = gpu
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("read-back"),
            });
        encoder.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture: &frames.textures[frames.current],
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: readback,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(padded_row),
                    rows_per_image: Some(height),
                },
            },
            wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
        );
        gpu.queue.submit([encoder.finish()]);
        gpu_wait::map_read(&gpu.device, readback.slice(..), "reading the frame back")?;
        let mut frame = Framebuffer::new(width, height);
        {
            let data = readback.slice(..).get_mapped_range();
            let row_bytes = width as usize * 4;
            for y in 0..height as usize {
                let row = &data[y * padded_row as usize..y * padded_row as usize + row_bytes];
                for (x, texel) in row.chunks_exact(4).enumerate() {
                    frame.colour[y * width as usize + x] = [texel[0], texel[1], texel[2], texel[3]];
                }
            }
        }
        readback.unmap();
        Ok(frame)
    }

    /// Submissions the frame dropped for want of a pipeline in their mode.
    #[must_use]
    pub fn dropped(&self) -> usize {
        self.dropped
    }
}

impl Device for Hardware {
    fn begin_viewport(&mut self, viewport: Viewport) {
        self.viewport = viewport;
        self.record_viewport(viewport);
        // **A pane's depth starts cleared**: a quad over the viewport at the
        // far end of the buffer, written through the clear pipeline. The
        // frame's own first pass is cleared by the pass instead.
        if viewport.clear_depth && (self.passes > 0 || self.pass.commands.len() > 1) {
            let (w, h) = viewport.size();
            let (min, max) = viewport.depth_range;
            let far = if (max - min).abs() > 0.0 {
                (1.0 - min) / (max - min)
            } else {
                1.0
            };
            let at = |x: f32, y: f32| DeviceVertex {
                x,
                y,
                depth: far,
                reciprocal_w: 1.0,
                intensity: [DeviceVertex::FULL; 3],
                colour: [0; 4],
                fog: 255,
                u: 0.0,
                v: 0.0,
            };
            let quad = [
                at(0.0, 0.0),
                at(0.0, h as f32),
                at(w as f32, h as f32),
                at(w as f32, 0.0),
            ];
            self.push_fan(PipelineKey::DEPTH_CLEAR, None, &quad);
        }
    }

    fn set_fog_depth(&mut self, law: Option<mercs_render::device::FogDepth>) {
        if self.fog_depth == law {
            return;
        }
        self.fog_depth = law;
        let slot = self.push_uniform();
        self.pass.commands.push(Command::Uniform { slot });
    }

    fn set_fog_colour(&mut self, colour: [u8; 3]) {
        if self.fog_colour == colour {
            return;
        }
        self.fog_colour = colour;
        let slot = self.push_uniform();
        self.pass.commands.push(Command::Uniform { slot });
    }

    fn set_clip(&mut self, clip: ClipRect) {
        let rect = self.viewport.rect;
        let within = Rect::new(
            rect.x + clip.x_min().max(0.0) as i32,
            rect.y + clip.y_min().max(0.0) as i32,
            (clip.x_max().min(rect.width as f32) - clip.x_min().max(0.0)).max(0.0) as i32,
            (clip.y_max().min(rect.height as f32) - clip.y_min().max(0.0)).max(0.0) as i32,
        );
        let scissor = self.scissor_of(within);
        self.pass.commands.push(Command::Scissor { scissor });
    }

    fn submit(&mut self, submission: Submission<'_>, stats: &mut DrawStats) {
        let vertices = submission.vertices;
        if vertices.len() < 3 || !self.begun {
            return;
        }
        let (key, texture) = match self.state_of(
            submission.mode,
            submission.shading,
            submission.texture,
            submission.depth,
        ) {
            Ok(state) => state,
            Err(Undrawn::NoPipeline) => {
                self.dropped += 1;
                if !self.unsupported_reported {
                    self.unsupported_reported = true;
                    eprintln!(
                        "renderer: the hardware device has no pipeline for mode {:?}; dropped",
                        submission.mode
                    );
                }
                return;
            }
            Err(Undrawn::NoImage) => return,
        };
        self.push_fan(key, texture, vertices);
        if let Some(depth) = Self::floor_pass_of(key.kind, submission.depth) {
            self.push_fan(depth, texture, vertices);
        }
        // A device that fills on the GPU knows nothing of its pixels; the
        // submission is counted as drawn.
        stats.rasterised += 1;
    }

    /// The run's state resolved once and its quads recorded together: the
    /// bytes and draws each quad's own [`Device::submit`] records. A run
    /// that would draw nothing goes through those submissions, so what it
    /// counts and reports is theirs.
    fn submit_quads(&mut self, run: QuadRun<'_>, stats: &mut DrawStats) {
        if run.quads.is_empty() || !self.begun {
            return;
        }
        let Ok((key, texture)) = self.state_of(run.mode, run.shading, run.texture, run.depth)
        else {
            for quad in run.quads {
                self.submit(
                    Submission {
                        mode: run.mode,
                        texture: run.texture,
                        depth: run.depth,
                        shading: run.shading,
                        vertices: quad,
                    },
                    stats,
                );
            }
            return;
        };
        self.pass.push_quads(key, texture, run.quads);
        if let Some(depth) = Self::floor_pass_of(key.kind, run.depth) {
            self.pass.push_quads(depth, texture, run.quads);
        }
        stats.rasterised += run.quads.len();
    }

    fn frame_boundary(&mut self) {
        if !self.begun {
            self.failure
                .get_or_insert("the frame boundary came with no frame begun".into());
            return;
        }
        self.encode_pass();
    }

    /// The scene ends: the heat's shimmer and the shockwaves where the
    /// frame asked ([`mech_glow`], [`shockwave`]), anti-aliased if it asked
    /// ([`smaa`]), bloomed if it asked ([`bloom`]), then scaled up if it was
    /// drawn smaller, the frame's own size following ([`scene_scale`]);
    /// `None` where the scene was the frame's size.
    fn finish_scene(&mut self) -> Option<(u32, u32)> {
        self.shimmer_finished_scene(mech_glow::COCKPIT_DEPTH);
        self.shockwave_finished_scene(mech_glow::COCKPIT_DEPTH);
        self.anti_alias_finished_scene();
        self.bloom_finished_scene();
        self.finish_scaled_scene()
    }

    /// The flash: the composed table uploaded, one pass from the current
    /// frame texture into the other, which becomes current. A display
    /// equal to the base recolours nothing and is skipped, as `apply` skips
    /// it.
    fn remap(&mut self, remap: &PaletteRemap, display: &DisplayPalette) {
        if !self.begun || !remap.recolours(display) {
            return;
        }
        let table = remap.composed(display);
        Gpu::write_image(
            &self.gpu.queue,
            &self.lookup,
            1 << READ_BACK_BITS,
            1 << (READ_BACK_BITS * 2),
            table.as_flattened(),
        );
        let from = self.frames.current;
        let to = 1 - from;
        let bindings = self
            .gpu
            .tail_bind_group(&self.frames.views[from], Some(&self.lookup_view));
        self.gpu
            .tail_pass(Tail::Remap, &self.frames.views[to], &bindings);
        self.frames.current = to;
        self.passes += 1;
    }

    /// The thermal view through the glass (B12, `thermal_glass`).
    fn remap_through_glass(
        &mut self,
        remap: &PaletteRemap,
        display: &DisplayPalette,
        glass: &mercs_render::palette::GlassRemap,
    ) {
        self.remap_glass(remap, display, glass);
    }

    fn remaps_through_glass(&self) -> bool {
        self.glass_remap_ready()
    }

    /// The analytic fade: the constant and its weight in one texel, one pass
    /// from the current frame texture into the other, as the flash goes.
    fn transition(&mut self, transition: &Transition) {
        if !self.begun || transition.weight == 0 {
            return;
        }
        let [r, g, b] = transition.constant;
        Gpu::write_image(
            &self.gpu.queue,
            &self.fade_texel,
            1,
            1,
            &[r, g, b, transition.weight],
        );
        let from = self.frames.current;
        let to = 1 - from;
        let bindings = self
            .gpu
            .tail_bind_group(&self.frames.views[from], Some(&self.fade_view));
        self.gpu
            .tail_pass(Tail::Fade, &self.frames.views[to], &bindings);
        self.frames.current = to;
        self.passes += 1;
    }

    /// The vignette: its colour and strength in one texel, one pass from
    /// the current frame texture into the other, as the fade goes.
    fn vignette(&mut self, vignette: &Vignette) {
        if !self.begun || vignette.strength <= 0.0 {
            return;
        }
        let [r, g, b] = vignette.colour;
        let strength = (vignette.strength.clamp(0.0, 1.0) * 255.0).round() as u8;
        Gpu::write_image(
            &self.gpu.queue,
            &self.vignette_texel,
            1,
            1,
            &[r, g, b, strength],
        );
        let from = self.frames.current;
        let to = 1 - from;
        let bindings = self
            .gpu
            .tail_bind_group(&self.frames.views[from], Some(&self.vignette_view));
        self.gpu
            .tail_pass(Tail::Vignette, &self.frames.views[to], &bindings);
        self.frames.current = to;
        self.passes += 1;
    }

    /// No surface in memory: the HUD goes through a layer.
    fn draw_hud(
        &mut self,
        art: &mercs_assets::hud_art::HudArt,
        colours: &[[u8; 3]; 256],
        record: &mut dyn FnMut(&mut dyn mercs_render::hud_canvas::HudCanvas),
    ) -> bool {
        // **A refusal is for the device's life.** What refuses — the pipeline,
        // a frame drawn out of order — does not recover by the next frame, and
        // trying again every frame would rebuild the atlas every frame.
        if self.hud_refused_reported {
            return false;
        }
        let mut attempt = |device: &mut Self| {
            device.upload_hud_art(art)?;
            device.record_hud(colours, &mut *record)
        };
        let drawn = attempt(self).or_else(|reason| {
            if !reason.contains(hud::MISSING_ART) {
                return Err(reason);
            }
            // A missing shape means the resident atlas is another art's that
            // shared this one's key; build it again and record once more.
            self.forget_hud_art();
            attempt(self)
        });
        match drawn {
            Ok(_) => true,
            Err(reason) => {
                eprintln!(
                    "hud: the device will not draw the HUD ({reason}); drawing the uploaded layer instead"
                );
                self.hud_refused_reported = true;
                false
            }
        }
    }

    fn holds_resident(&self) -> bool {
        self.holds_remade()
    }

    fn draw_resident(
        &mut self,
        frame: &mercs_render::device::ResidentFrame<'_>,
        draws: &[mercs_render::device::ResidentDraw<'_>],
    ) -> bool {
        self.record_remade(frame, draws)
    }

    fn holds_world(&self) -> bool {
        self.holds_world_meshes()
    }

    fn draw_world(
        &mut self,
        frame: &mercs_render::device::ResidentWorldFrame<'_>,
        draws: &[mercs_render::device::ResidentWorldDraw],
    ) -> bool {
        self.note_sheen_view(frame.view_projection);
        self.record_world(frame, draws)
    }

    fn draws_terrain(&self) -> bool {
        true
    }

    fn draw_terrain(
        &mut self,
        frame: &mercs_render::device::TerrainFrame<'_>,
        tiles: &[mercs_render::device::TerrainTile<'_>],
    ) -> bool {
        self.note_sheen_view(frame.frame.view_projection);
        self.record_terrain(frame, tiles)
    }

    fn set_world_craters(&mut self, craters: &[mercs_render::device::TerrainCrater]) {
        Hardware::set_world_craters(self, craters);
    }

    fn set_sole_masks(&mut self, masks: &[mercs_render::device::SoleMask]) {
        Hardware::set_sole_masks(self, masks);
    }

    fn set_plant_shade(&mut self, shade: &mercs_render::device::PlantShade) {
        Hardware::set_plant_shade(self, shade);
    }

    fn set_world_holes(&mut self, holes: &[mercs_render::device::WallHole]) {
        Hardware::set_world_holes(self, holes);
    }

    fn draw_sky(&mut self, frame: &mercs_render::device::SkyFrame<'_>) -> bool {
        self.record_sky(frame)
    }

    fn draw_plumes(
        &mut self,
        frame: &mercs_render::device::PlumeFrame,
        plumes: &[mercs_render::device::Plume],
    ) -> bool {
        self.record_plumes(frame, plumes)
    }

    fn glows_effects(&self) -> bool {
        self.bloom_feeds_effects()
    }

    fn glow_effects(&mut self, glow: mercs_render::device::EffectGlow) {
        self.mark_glow(glow);
    }

    fn heat_haze(
        &mut self,
        view_projection: mercs_render::math::Mat4,
        hazes: &[mercs_render::device::Haze],
    ) {
        self.ask_heat_haze(view_projection, hazes);
    }

    fn shockwave(
        &mut self,
        view_projection: mercs_render::math::Mat4,
        rings: &[mercs_render::device::Shockwave],
    ) {
        self.ask_shockwave(view_projection, rings);
    }

    fn draw_water(
        &mut self,
        frame: &mercs_render::device::WaterFrame,
        triangles: &[mercs_render::device::WaterVertex],
        marks: &[mercs_render::device::WaterMark],
    ) -> bool {
        self.record_water(frame, triangles, marks)
    }

    fn holds_instances(&self) -> bool {
        self.holds_instanced()
    }

    fn draw_instances(
        &mut self,
        frame: &mercs_render::device::ResidentWorldFrame<'_>,
        wind: mercs_render::device::Wind,
        batches: &[mercs_render::device::InstanceBatch<'_>],
    ) -> bool {
        self.record_instances(frame, wind, batches)
    }

    fn upload_foliage(&mut self, library: &mercs_render::device::FoliageLibrary<'_>) -> bool {
        Hardware::upload_foliage(self, library)
    }

    fn holds_foliage(&self) -> bool {
        self.foliage.is_some()
    }

    fn draw_foliage(
        &mut self,
        frame: &mercs_render::device::ResidentWorldFrame<'_>,
        wind: mercs_render::device::Wind,
        terms: &mercs_render::device::FoliageTerms,
        cells: &[mercs_render::device::FoliageCell<'_>],
    ) -> bool {
        self.record_foliage(frame, wind, terms, cells)
    }

    fn forget_foliage(&mut self, keys: &[u64]) {
        Hardware::forget_foliage(self, keys);
    }

    fn set_foliage_wear(&mut self, blocks: &[([u32; 2], Vec<u16>)]) {
        Hardware::write_foliage_wear(self, blocks);
    }

    fn set_lamps(&mut self, lamps: &[mercs_render::device::LampLight]) {
        self.lamps.clear();
        self.lamps.extend_from_slice(lamps);
    }

    fn holds_interior(&self) -> bool {
        self.holds_interior_model()
    }

    fn draw_interior(
        &mut self,
        frame: &mercs_render::device::ResidentFrame<'_>,
        parts: &[[[f32; 4]; 3]],
    ) -> bool {
        self.record_interior(frame, parts)
    }

    fn set_interior_instruments(
        &mut self,
        instruments: &mercs_render::device::InteriorInstruments<'_>,
    ) {
        self.write_interior_instruments(instruments);
        if instruments.drawn.is_empty() {
            return;
        }
        let draws: Vec<instrument::ScreenDraw<'_>> = instruments
            .drawn
            .iter()
            .map(|d| instrument::ScreenDraw {
                rect: [d.x, d.y, d.width, d.height],
                instances: d.instances,
                panels: d.panels,
                still: d.still,
            })
            .collect();
        if let Err(reason) = self.record_interior_screens(
            &draws,
            instruments.dolls,
            instruments.feeds,
            instruments.glyphs,
            instruments.glyph_revision,
            instruments.map.as_ref(),
        ) && !self.instruments_refused_reported
        {
            eprintln!("instruments: the device will not draw the cockpit's screens ({reason})");
            self.instruments_refused_reported = true;
        }
    }

    fn instrument_map_held(&self) -> Option<mercs_render::device::InstrumentMapHeld> {
        self.instrument_map_held_by_store()
    }

    fn draw_instruments(
        &mut self,
        instances: &[u8],
        panels: &[u8],
        atlas: &[u8],
        revision: u64,
    ) -> bool {
        // A refusal is for the device's life, as the HUD's is.
        if self.instruments_refused_reported {
            return false;
        }
        match self.record_instruments(instances, panels, atlas, revision) {
            Ok(_) => true,
            Err(reason) => {
                if !self.instruments_refused_reported {
                    eprintln!(
                        "instruments: the device will not draw them ({reason}); drawing the layer instead"
                    );
                    self.instruments_refused_reported = true;
                }
                false
            }
        }
    }

    fn capture_feed(&mut self, rect: Rect) -> bool {
        let (x, y) = (rect.x, rect.y);
        let (w, h) = (rect.width, rect.height);
        if x < 0 || y < 0 || w <= 0 || h <= 0 {
            return false;
        }
        let (x, y, w, h) = (x as u32, y as u32, w as u32, h as u32);
        if x + w > self.width || y + h > self.height {
            return false;
        }
        // What was drawn into the corner goes to the frame first.
        self.gpu.timer.feed(true);
        self.encode_pass();
        if self
            .feed
            .as_ref()
            .is_none_or(|t| t.width() != w || t.height() != h)
        {
            self.feed = Some(self.gpu.device.create_texture(&wgpu::TextureDescriptor {
                label: Some("feed"),
                size: wgpu::Extent3d {
                    width: w,
                    height: h,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: FRAME_FORMAT,
                usage: wgpu::TextureUsages::COPY_DST
                    | wgpu::TextureUsages::COPY_SRC
                    | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            }));
        }
        let mut encoder = self
            .gpu
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("feed"),
            });
        self.gpu.timer.open(&mut encoder, self.gpu.timer.scene());
        encoder.copy_texture_to_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &self.frames.textures[self.frames.current],
                mip_level: 0,
                origin: wgpu::Origin3d { x, y, z: 0 },
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyTextureInfo {
                texture: self.feed.as_ref().unwrap(),
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::Extent3d {
                width: w,
                height: h,
                depth_or_array_layers: 1,
            },
        );
        self.gpu.timer.close(&mut encoder);
        self.gpu.queue.submit([encoder.finish()]);
        self.gpu.timer.feed(false);
        // **The frame starts over**, as `begin_frame` starts it: its next
        // pass clears, as the first, in the whole frame's viewport (the
        // corner's in force would clip the frame's world to it).
        self.passes = 0;
        self.pass.restart();
        self.begin_viewport(Viewport::frame(self.width, self.height));
        true
    }

    fn interior_generation(&self) -> u64 {
        self.interior_generation_held()
    }

    fn hud_surface(&mut self) -> Option<&mut Framebuffer> {
        None
    }

    /// The layer uploaded whole and composited premultiplied over the
    /// current frame texture. Whether it should go up by element rectangle
    /// instead is the plan's section 4.8 question, and the profile's `hud`
    /// phase holds the upload.
    fn overlay(&mut self, layer: &Framebuffer) {
        if !self.begun || layer.width != self.width || layer.height != self.height {
            self.failure
                .get_or_insert("the overlay is not the frame's size".into());
            return;
        }
        Gpu::write_image(
            &self.gpu.queue,
            &self.layer,
            self.width,
            self.height,
            layer.colour.as_flattened(),
        );
        self.gpu.tail_pass(
            Tail::Overlay,
            &self.frames.views[self.frames.current],
            &self.layer_source,
        );
        self.passes += 1;
    }

    /// **The screen kept in device memory**: the same overlay pass, over a
    /// texture written only when the revision changes. A settled screen
    /// costs the pass and nothing else, which is the plan's Route A-prime
    /// and the reason the milestone scheduled this.
    fn screen(&mut self, layer: &Framebuffer, revision: u64) {
        if !self.begun || layer.width != self.width || layer.height != self.height {
            self.failure
                .get_or_insert("the screen layer is not the frame's size".into());
            return;
        }
        if self.screen_held != Some(revision) {
            Gpu::write_image(
                &self.gpu.queue,
                &self.screen,
                self.width,
                self.height,
                layer.colour.as_flattened(),
            );
            self.screen_held = Some(revision);
            self.screen_uploads += 1;
        }
        self.gpu.tail_pass(
            Tail::Overlay,
            &self.frames.views[self.frames.current],
            &self.screen_source,
        );
        self.passes += 1;
        self.screen_composites += 1;
    }

    fn shadow_settings(&self) -> Option<mercs_render::shadow::ShadowSettings> {
        self.shadow_map_settings()
    }

    fn begin_shadow_casters(&mut self, cascade: u32) -> bool {
        Hardware::begin_shadow_casters(self, cascade)
    }

    fn end_shadow_casters(&mut self) {
        Hardware::end_shadow_casters(self);
    }

    fn shadow_tile(&mut self, tile: u32) {
        Hardware::shadow_tile(self, tile);
    }

    fn held_shadow_layer(&self, cascade: u32) -> Option<mercs_render::shadow::HeldLayer> {
        Hardware::held_shadow_layer(self, cascade)
    }

    fn hold_shadow_layer(&mut self, cascade: u32, held: mercs_render::shadow::HeldLayer) {
        Hardware::hold_shadow_layer(self, cascade, held);
    }

    fn draw_shadow_faces(
        &mut self,
        view_projection: mercs_render::math::Mat4,
        eye: mercs_render::math::Vec3,
        faces: &[mercs_render::raster::Face],
    ) {
        Hardware::draw_shadow_faces(self, view_projection, eye, faces);
    }

    fn set_shadow_terms(&mut self, terms: Option<&mercs_render::shadow::ShadowTerms>) {
        Hardware::set_shadow_terms(self, terms);
    }

    fn set_stage_receives(&mut self, inverse: Option<[[f32; 4]; 3]>) {
        Hardware::set_stage_receives(self, inverse);
    }
}

/// The tests' two censuses over the device's shaders and blocks.
#[cfg(test)]
#[path = "hardware/census.rs"]
mod census;

/// The tests' GPU gate: a test that brings a device up holds it shared, the
/// timers' wait test holds it exclusive.
#[cfg(test)]
#[path = "hardware/test_gate.rs"]
pub(crate) mod test_gate;

#[cfg(test)]
mod tests {
    use super::*;

    /// The tails clear their target on Android unless the lever says load.
    #[test]
    fn the_tails_load_is_the_platforms_unless_the_lever_says() {
        assert!(tail_load_cleared_of(Some(" Clear ")));
        assert!(!tail_load_cleared_of(Some("load")));
        for word in [None, Some(""), Some("on")] {
            assert_eq!(
                tail_load_cleared_of(word),
                cfg!(target_os = "android"),
                "{word:?}"
            );
        }
    }

    /// A loss says wgpu's message, a silent one says so, and a device
    /// destroyed on purpose is not a loss.
    #[test]
    fn a_lost_device_is_named_and_a_destroyed_one_is_not() {
        assert_eq!(
            loss_message(wgpu::DeviceLostReason::Unknown, " Device is lost \n").as_deref(),
            Some("the graphics device was lost: Device is lost")
        );
        assert_eq!(
            loss_message(wgpu::DeviceLostReason::Unknown, "").as_deref(),
            Some("the graphics device was lost (the driver gave no reason)")
        );
        assert_eq!(
            loss_message(wgpu::DeviceLostReason::Destroyed, "anything"),
            None
        );
    }

    /// **A device lost on purpose stays lost** and names why: the shell's
    /// recovery reads [`Hardware::lost`], and wgpu's later "destroyed"
    /// callback must not clear it. The surface-refusal line reads the same
    /// report. Needs an adapter, so ignored by default.
    #[test]
    #[ignore = "needs a GPU or a fallback adapter"]
    fn a_device_lost_on_purpose_reports_it_and_keeps_it() {
        let device = Hardware::headless(8, 8).expect("an adapter");
        let (done, wait) = std::sync::mpsc::channel::<()>();
        std::thread::spawn(move || {
            if let Err(std::sync::mpsc::RecvTimeoutError::Timeout) =
                wait.recv_timeout(std::time::Duration::from_secs(120))
            {
                eprintln!("the device-loss GPU test: no result in 120 s; aborting");
                std::process::abort();
            }
        });
        assert_eq!(device.lost(), None);
        device.lose_for_test("by the test");
        // wgpu runs the destroyed callback once its queue is empty.
        let _ = device.gpu.device.poll(wgpu::PollType::Wait);
        let said = Some("the graphics device was lost: by the test".to_owned());
        assert_eq!(device.lost(), said);
        assert_eq!(
            *device
                .gpu
                .last_error
                .lock()
                .unwrap_or_else(|e| e.into_inner()),
            said
        );
        let _ = done.send(());
    }

    #[test]
    fn a_lever_with_androids_default_reads_unset_as_the_platform() {
        assert!(!lever_or_android(None, "on", false));
        assert!(lever_or_android(None, "on", true));
        assert!(lever_or_android(Some(" "), "lean", true));
        assert!(!lever_or_android(Some("off"), "on", true));
        assert!(lever_or_android(Some("ON"), "on", false));
        assert!(lever_or_android(Some("filtered"), "filtered", false));
        assert!(!lever_or_android(Some("on"), "filtered", true));
    }

    /// **The tail's and the glass's shaders parse and validate with no
    /// device** (naga): a WGSL error would refuse the flash's and the light
    /// view's pipelines and draw no read-back. Both read the smoothed table
    /// between its cells (ADR 0197).
    pub(super) fn the_read_back_shaders_validate() {
        for (what, source) in [
            ("tail.wgsl", tail_source()),
            ("thermal_glass.wgsl", thermal_glass::source()),
        ] {
            assert!(source.contains("between_cells"), "{what}");
            let module = wgpu::naga::front::wgsl::parse_str(&source)
                .unwrap_or_else(|e| panic!("{what} parses: {}", e.emit_to_string(&source)));
            wgpu::naga::valid::Validator::new(
                wgpu::naga::valid::ValidationFlags::all(),
                wgpu::naga::valid::Capabilities::all(),
            )
            .validate(&module)
            .unwrap_or_else(|e| panic!("{what} validates: {e:?}"));
        }
    }

    #[test]
    fn the_lever_defaults_to_hardware_and_names_the_period_option() {
        assert_eq!(Renderer::choose(None), Renderer::Hardware);
        assert_eq!(Renderer::choose(Some("software")), Renderer::Software);
        assert_eq!(Renderer::choose(Some("SOFTWARE")), Renderer::Software);
        assert_eq!(Renderer::choose(Some("hardware")), Renderer::Hardware);
        assert_eq!(Renderer::choose(Some("gpu")), Renderer::Hardware);
    }

    /// **Linear by default since 2026-09-09**, and `nearest` is the word that
    /// puts the unfiltered device back. Anything else is the default, so a
    /// typo lands on what the owner flew rather than silently on the other
    /// one.
    #[test]
    fn the_filter_lever_defaults_to_linear_and_names_nearest() {
        assert_eq!(TextureFilter::choose(None), TextureFilter::Linear);
        assert_eq!(
            TextureFilter::choose(Some("nearest")),
            TextureFilter::Nearest
        );
        assert_eq!(
            TextureFilter::choose(Some("NEAREST")),
            TextureFilter::Nearest
        );
        assert_eq!(TextureFilter::choose(Some("linear")), TextureFilter::Linear);
        assert_eq!(
            TextureFilter::choose(Some("bilinear")),
            TextureFilter::Linear
        );
        assert_eq!(TextureFilter::default(), TextureFilter::Linear);
    }

    #[test]
    fn block_on_returns_a_ready_futures_output() {
        assert_eq!(block_on(async { 7 }), 7);
    }

    /// **A rotor disc's depth on the device** (ADR 0150): a keyed disc whose
    /// left half is a blade (alpha 230) and right half the faint disc (44),
    /// then a red wall behind it drawn after it. Under the blades' floor the
    /// wall shows through the faint half alone; with the disc unwritten,
    /// through both; written, as before ADR 0150, through neither. Both
    /// filters, through the stage, read back.
    #[test]
    #[ignore = "needs a GPU or a fallback adapter"]
    fn a_rotor_disc_hides_what_is_behind_its_blades_alone() {
        use mercs_render::math::{Mat4, Vec3};
        use mercs_render::raster::{DrawStats, Face, Lighting, Reach};
        use mercs_render::submit::Stage;
        use mercs_render::texture::SkyAnimation;
        let (done, wait) = std::sync::mpsc::channel::<()>();
        std::thread::spawn(move || {
            if let Err(std::sync::mpsc::RecvTimeoutError::Timeout) =
                wait.recv_timeout(std::time::Duration::from_secs(120))
            {
                eprintln!("the rotor disc's GPU test: no result in 120 s; aborting");
                std::process::abort();
            }
        });
        let (width, height) = (64u32, 32u32);
        // Four texels of blade and four of faint disc: the quad overhangs
        // the view, so each sampled quarter must read texels of its own half
        // under the linear filter too (two texels blended there to about
        // 167, under the floor, as a blade's soft edge does).
        let images = vec![Texture {
            width: 8,
            height: 1,
            mode_word: 3,
            texels: [[40, 40, 40, 230]; 4]
                .into_iter()
                .chain([[110, 110, 110, 44]; 4])
                .collect(),
        }];
        // A quad across the view at `z`, in both windings so one faces the
        // eye whichever the stage keeps.
        let both = |z: f32, image: Option<usize>, albedo: [u8; 3]| -> Vec<Face> {
            let corners = [
                Vec3::new(-4_000.0, -4_000.0, z),
                Vec3::new(4_000.0, -4_000.0, z),
                Vec3::new(4_000.0, 4_000.0, z),
                Vec3::new(-4_000.0, 4_000.0, z),
            ];
            let texels = [[0.0, 1.0], [1.0, 1.0], [1.0, 0.0], [0.0, 0.0]];
            (0..2)
                .map(|turn| {
                    let mut face = Face::triangle([corners[0], corners[1], corners[2]], albedo);
                    face.positions[3] = corners[3];
                    face.texels[..4].copy_from_slice(&texels);
                    face.corners = 4;
                    if turn == 1 {
                        face.positions[..4].reverse();
                        face.texels[..4].reverse();
                    }
                    face.image = image;
                    face.texels_normalised = true;
                    face
                })
                .collect()
        };
        let disc = both(-1_000.0, Some(0), [255, 255, 255]);
        let wall = both(-3_000.0, None, [255, 0, 0]);
        let mvp = Mat4::perspective(1.2, 2.0, 10.0, 100_000.0).multiply(Mat4::look_along(
            Vec3::new(0.0, 0.0, 0.0),
            Vec3::new(0.0, 0.0, -1.0),
            Vec3::new(0.0, 1.0, 0.0),
        ));
        let reach = Reach {
            far: f32::INFINITY,
            fog: None,
            eye: None,
        };
        let lighting = Lighting {
            ambient: 1.0,
            ..Lighting::default()
        };
        for filter in [TextureFilter::Nearest, TextureFilter::Linear] {
            // (unwritten, floor, the wall seen through the blade, through
            // the faint disc)
            for (unwritten, floor, blade_shows, disc_shows) in [
                (
                    vec![0],
                    mercs_render::submit::ROTOR_BLADE_FLOOR,
                    false,
                    true,
                ),
                (vec![0], 0, true, true),
                (Vec::new(), 0, false, false),
            ] {
                let mut device =
                    Hardware::headless_filtered(width, height, filter).expect("an adapter");
                device.upload_images(&images);
                assert_eq!(device.begin_frame([0, 0, 0, 255]), Ok(true));
                {
                    let mut stats = DrawStats::default();
                    let mut stage = Stage::new(&mut device, (width, height));
                    stage.unwritten = unwritten.clone();
                    stage.unwritten_floor = floor;
                    for faces in [&disc, &wall] {
                        stage.faces(
                            &mut stats,
                            mvp,
                            faces,
                            lighting,
                            &images,
                            SkyAnimation::STILL,
                            reach,
                        );
                    }
                }
                device.frame_boundary();
                let back = device.read_back().expect("a read-back");
                let red = |x: u32| {
                    let c = back.colour[(height / 2 * width + x) as usize];
                    i32::from(c[0]) > i32::from(c[1]) + 100
                };
                let case = format!("{filter:?}, unwritten {unwritten:?}, floor {floor}");
                assert_eq!(red(width / 4), blade_shows, "the blade's half, {case}");
                assert_eq!(red(width * 3 / 4), disc_shows, "the faint half, {case}");
            }
        }
        let _ = done.send(());
    }

    /// A software frame shown through the device comes back texel for
    /// texel: the path the period rasteriser's picture is presented by
    /// while the device is up. Needs an adapter, so ignored by default.
    #[test]
    #[ignore = "needs a GPU or a fallback adapter"]
    fn a_shown_frame_reads_back_texel_for_texel() {
        let mut device = Hardware::headless(7, 5).expect("an adapter");
        let mut frame = Framebuffer::new(7, 5);
        for (i, texel) in frame.colour.iter_mut().enumerate() {
            *texel = [i as u8 * 7, 255 - i as u8 * 5, i as u8 * 3, 255];
        }
        assert_eq!(device.show(&frame), Ok(true));
        let back = device.read_back().expect("a read-back");
        assert_eq!(back.colour, frame.colour);
        let wrong = Framebuffer::new(3, 3);
        assert!(device.show(&wrong).is_err(), "a frame of another size");
    }

    #[test]
    fn a_report_prints_its_fallback_its_surface_and_its_pipelines() {
        let report = AdapterReport {
            name: "Microsoft Basic Render Driver".into(),
            backend: "Dx12".into(),
            device_type: "Cpu".into(),
            fallback: true,
            surface_format: Some("Bgra8Unorm".into()),
            pipelines: 17,
            filter: TextureFilter::Nearest,
        };
        assert_eq!(
            report.to_string(),
            "Dx12, Microsoft Basic Render Driver (Cpu, fallback adapter), surface Bgra8Unorm, 17 pipelines"
        );
        let filtered = AdapterReport {
            filter: TextureFilter::Linear,
            ..report
        };
        assert!(filtered.to_string().ends_with(
            "17 pipelines, linear texture filter (Enhanced, MERCS_TEXTURE_FILTER=linear)"
        ));
    }

    /// The vertex the shader reads is `DeviceVertex`'s own `repr(C)`
    /// layout: every field lands where `offset_of!` says, the stride is 36,
    /// and the three words unpack as the shader unpacks them.
    #[test]
    fn the_vertex_layout_is_the_device_vertex_as_bytes() {
        use std::mem::{offset_of, size_of};
        assert_eq!(size_of::<DeviceVertex>(), VERTEX_STRIDE);
        assert_eq!(offset_of!(DeviceVertex, x), 0);
        assert_eq!(offset_of!(DeviceVertex, y), 4);
        assert_eq!(offset_of!(DeviceVertex, depth), 8);
        assert_eq!(offset_of!(DeviceVertex, reciprocal_w), 12);
        assert_eq!(offset_of!(DeviceVertex, intensity), 16);
        assert_eq!(offset_of!(DeviceVertex, colour), 22);
        assert_eq!(offset_of!(DeviceVertex, fog), 26);
        assert_eq!(offset_of!(DeviceVertex, u), 28);
        assert_eq!(offset_of!(DeviceVertex, v), 32);
        assert_eq!(
            VERTEX_ATTRIBUTES[1].offset,
            offset_of!(DeviceVertex, intensity) as u64
        );
        assert_eq!(
            VERTEX_ATTRIBUTES[2].offset,
            offset_of!(DeviceVertex, u) as u64
        );

        let vertex = DeviceVertex {
            x: 1.5,
            y: -2.0,
            depth: 0.25,
            reciprocal_w: 0.5,
            intensity: [256, 128, 1],
            colour: [10, 20, 30, 40],
            fog: 200,
            u: 3.0,
            v: 4.0,
        };
        let mut bytes = Vec::new();
        encode_vertex(&vertex, &mut bytes);
        assert_eq!(bytes.len(), VERTEX_STRIDE);
        let word = |at: usize| {
            u32::from_le_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]])
        };
        // As `vs_main` unpacks them.
        assert_eq!(word(16) & 0xFFFF, 256);
        assert_eq!(word(16) >> 16, 128);
        assert_eq!(word(20) & 0xFFFF, 1);
        assert_eq!((word(20) >> 16) & 0xFF, 10);
        assert_eq!(word(20) >> 24, 20);
        assert_eq!(word(24) & 0xFF, 30);
        assert_eq!((word(24) >> 8) & 0xFF, 40);
        assert_eq!((word(24) >> 16) & 0xFF, 200);
        assert_eq!(word(24) >> 24, 0, "the padding byte is zero");
        assert_eq!(
            f32::from_le_bytes([bytes[28], bytes[29], bytes[30], bytes[31]]),
            3.0
        );
    }

    /// **The one-record encoding is the field-by-field one** (2026-10-12):
    /// the appends it replaced, kept here as the reference, over vertices
    /// with every field varied, negative and fractional values and the
    /// extremes of each type among them, appended after bytes already in
    /// the buffer.
    #[test]
    fn a_vertex_encodes_as_the_field_by_field_appends_did() {
        fn reference(v: &DeviceVertex, out: &mut Vec<u8>) {
            out.extend_from_slice(&v.x.to_le_bytes());
            out.extend_from_slice(&v.y.to_le_bytes());
            out.extend_from_slice(&v.depth.to_le_bytes());
            out.extend_from_slice(&v.reciprocal_w.to_le_bytes());
            for channel in v.intensity {
                out.extend_from_slice(&channel.to_le_bytes());
            }
            out.extend_from_slice(&v.colour);
            out.push(v.fog);
            out.push(0);
            out.extend_from_slice(&v.u.to_le_bytes());
            out.extend_from_slice(&v.v.to_le_bytes());
        }
        let (mut ours, mut theirs) = (vec![7u8; 5], vec![7u8; 5]);
        for k in 0..64u32 {
            let f = |n: u32| (k * 37 + n) as f32 * 0.731 - 19.5;
            let vertex = DeviceVertex {
                x: f(1),
                y: -f(2),
                depth: f(3) / 100.0,
                reciprocal_w: if k == 7 {
                    f32::MAX
                } else {
                    1.0 / (f(4).abs() + 1.0)
                },
                intensity: [(k * 1_021) as u16, u16::MAX - k as u16, (k * 7) as u16],
                colour: [k as u8, (k * 3) as u8, 255 - k as u8, (k * 11) as u8],
                fog: (k * 5) as u8,
                u: f(5),
                v: if k == 9 { f32::MIN_POSITIVE } else { -f(6) },
            };
            encode_vertex(&vertex, &mut ours);
            reference(&vertex, &mut theirs);
        }
        assert_eq!(ours, theirs);
        assert_eq!(ours.len(), 5 + 64 * VERTEX_STRIDE);
    }

    /// **A run of quads records what each quad's fan recorded** (2026-10-12):
    /// the same vertex bytes and the same draws, after a pass that is empty,
    /// that ends in a draw the run joins, in a draw of another pipeline, and
    /// in a draw a scissor change closed; the run handed over whole, in
    /// pieces, and in pieces with an empty one among them.
    #[test]
    fn a_run_of_quads_records_what_each_fan_did() {
        let blended = PipelineKey {
            kind: Kind::FlatBlended,
            test: true,
            write: false,
            offset_steps: 0,
            colour: true,
            alpha_floor: 0,
        };
        let quads: Vec<[DeviceVertex; 4]> = (0..300u32)
            .map(|k| {
                std::array::from_fn(|corner| {
                    let n = k * 4 + corner as u32;
                    DeviceVertex {
                        x: n as f32 * 1.25 - 40.0,
                        y: -(n as f32) * 0.5,
                        depth: n as f32 / 1_200.0,
                        reciprocal_w: 1.0 / (n as f32 + 1.0),
                        intensity: [n as u16, u16::MAX - n as u16, (n * 3) as u16],
                        colour: [k as u8, corner as u8, (n * 7) as u8, 0x32],
                        fog: (255 - corner * 9) as u8,
                        u: corner as f32 * 0.25,
                        v: -(k as f32),
                    }
                })
            })
            .collect();
        let before = |setup: u8| {
            let mut pass = Pass::default();
            let triangle = &quads[7][..3];
            match setup {
                1 => pass.push_fan(blended, None, triangle),
                2 => pass.push_fan(PipelineKey::DEPTH_CLEAR, None, triangle),
                3 => {
                    pass.push_fan(blended, None, triangle);
                    pass.commands.push(Command::Scissor { scissor: None });
                }
                _ => {}
            }
            pass
        };
        let draws = |pass: &Pass| -> Vec<String> {
            pass.commands
                .iter()
                .map(|command| match command {
                    Command::Draw {
                        key,
                        texture,
                        vertices,
                    } => format!("{key:?} {texture:?} {vertices:?}"),
                    Command::Scissor { .. } => "scissor".into(),
                    _ => "other".into(),
                })
                .collect()
        };
        for setup in 0..4 {
            let mut theirs = before(setup);
            for quad in &quads {
                theirs.push_fan(blended, None, quad);
            }
            for pieces in [&[0, 300][..], &[0, 1, 257, 300], &[0, 40, 40, 300]] {
                let mut ours = before(setup);
                for piece in pieces.windows(2) {
                    ours.push_quads(blended, None, &quads[piece[0]..piece[1]]);
                }
                assert!(
                    ours.vertices == theirs.vertices,
                    "setup {setup}, pieces {pieces:?}: the bytes differ"
                );
                assert_eq!(draws(&ours), draws(&theirs), "setup {setup}, {pieces:?}");
            }
            assert_eq!(
                theirs.vertex_count(),
                300 * 6 + if setup == 0 { 0 } else { 3 }
            );
        }
    }

    /// **A restarted pass is a new one that keeps its vertex memory**
    /// (2026-10-12): nothing recorded is left, a pass recorded after it
    /// is the bytes and draws a fresh pass records, and the buffer is not
    /// given back.
    #[test]
    fn a_restarted_pass_is_new_but_keeps_its_vertex_memory() {
        let quad = [DeviceVertex {
            x: 3.0,
            y: 4.0,
            depth: 0.5,
            reciprocal_w: 0.25,
            intensity: [DeviceVertex::FULL; 3],
            colour: [9, 8, 7, 0x32],
            fog: 255,
            u: 0.0,
            v: 0.0,
        }; 4];
        let mut pass = Pass::default();
        pass.uniforms.extend_from_slice(&[1; 64]);
        pass.resident.extend_from_slice(&[2; 64]);
        pass.commands.push(Command::Uniform { slot: 3 });
        for _ in 0..1_000 {
            pass.push_fan(PipelineKey::DEPTH_CLEAR, None, &quad);
        }
        let kept = pass.vertices.capacity();
        pass.restart();
        assert!(pass.vertices.is_empty() && pass.commands.is_empty());
        assert!(pass.uniforms.is_empty() && pass.resident.is_empty());
        assert_eq!(pass.vertices.capacity(), kept);
        let mut fresh = Pass::default();
        pass.push_fan(PipelineKey::DEPTH_CLEAR, None, &quad);
        fresh.push_fan(PipelineKey::DEPTH_CLEAR, None, &quad);
        assert_eq!(pass.vertices, fresh.vertices);
        assert!(matches!(
            pass.commands[..],
            [Command::Draw { ref vertices, .. }] if *vertices == (0..6)
        ));
    }

    /// The variant selector keeps the common lines, the block named, and
    /// nothing of the other.
    #[test]
    fn a_variant_block_is_kept_and_the_other_dropped() {
        let template = "a\n//{{one}}\nb\n//{{two}}\nc\n//{{end}}\nd\n";
        assert_eq!(select_variant(template, "one"), "a\nb\nd\n");
        assert_eq!(select_variant(template, "two"), "a\nc\nd\n");
        assert_eq!(select_variant(template, "none"), "a\nd\n");
    }

    /// Each filter's shader has its own fetch and its own image binding,
    /// and neither carries the other's.
    #[test]
    fn each_filter_selects_its_own_fetch() {
        let nearest = shader_source(TextureFilter::Nearest);
        assert!(nearest.contains("texture_2d<u32>"));
        assert!(nearest.contains("textureLoad(image"));
        assert!(!nearest.contains("var image_sampler"));
        assert!(!nearest.contains("textureSample"));
        let linear = shader_source(TextureFilter::Linear);
        assert!(linear.contains("texture_2d<f32>"));
        assert!(linear.contains("var image_sampler: sampler"));
        assert!(linear.contains("textureSampleLevel(image, image_sampler"));
        assert!(!linear.contains("textureLoad(image"));
        assert!(!linear.contains("texture_2d<u32>"));
        for source in [&nearest, &linear] {
            assert!(!source.contains("//{{"), "a marker survived");
            assert_eq!(source.matches("fn fetch(").count(), 1);
        }
    }

    /// Every hole in the templates is filled from `mercs_render`'s
    /// definitions, and the templates themselves name no recovered number.
    pub(super) fn the_shaders_take_their_constants_from_the_definitions() {
        let source = shader_source(TextureFilter::Nearest);
        assert!(!source.contains("{{"), "an unfilled hole");
        assert!(source.contains(&format!(
            "const DEVICE_DEPTH_STEP: f32 = {DEVICE_DEPTH_STEP:e};"
        )));
        assert!(source.contains("const MODULATION_SHIFT: u32 = 8u;"));
        assert!(!shader_source(TextureFilter::Linear).contains("{{"));
        assert!(
            !SHADER_TEMPLATE.contains("65535"),
            "the step is injected, not typed"
        );
        assert!(
            !SHADER_TEMPLATE.contains("= 8u"),
            "the shift is injected, not typed"
        );
        let tail = tail_source();
        assert!(!tail.contains("{{"), "an unfilled hole");
        assert!(tail.contains(&format!("const READ_BACK_BITS: u32 = {READ_BACK_BITS}u;")));
        assert!(
            !TAIL_TEMPLATE.contains("= 5u"),
            "the bits are injected, not typed"
        );
    }

    /// The lookup texture is laid out as the shader indexes it: the cell's
    /// low bits along a row of `1 << bits`, the rest down the rows, so
    /// `composed`'s cell order is the texture's texel order.
    #[test]
    fn the_lookup_texture_is_the_composed_table_in_cell_order() {
        let width = 1usize << READ_BACK_BITS;
        let height = 1usize << (READ_BACK_BITS * 2);
        assert_eq!(width * height, 1 << (READ_BACK_BITS * 3));
        let cell = PaletteRemap::cell_of([255, 0, 8]);
        assert_eq!(cell, (31 << (READ_BACK_BITS * 2)) | 1);
        assert_eq!((cell % width, cell / width), (1, 31 << READ_BACK_BITS));
    }

    /// The issued set covers every mode-and-policy pair the brief's table
    /// lists, and the depth clear is in it.
    #[test]
    fn the_issued_pipelines_cover_the_seven_shapes() {
        let has = |kind, test, write, offset_steps| {
            PipelineKey::ISSUED.contains(&PipelineKey {
                kind,
                test,
                write,
                offset_steps,
                colour: true,
                alpha_floor: 0,
            })
        };
        assert!(has(Kind::TexturedOpaque, true, true, 0));
        assert!(has(Kind::TexturedKeyed, true, true, 0));
        assert!(has(Kind::Flat, true, true, 0));
        assert!(has(Kind::TexturedOpaque, true, true, 1));
        assert!(has(Kind::TexturedKeyed, false, true, 0));
        assert!(has(Kind::FlatBlended, false, true, 0));
        assert!(has(Kind::FlatBlended, true, false, -1));
        assert!(has(Kind::FlatBlended, true, false, -2));
        assert!(has(Kind::FlatBlended, false, false, 0));
        assert!(has(Kind::Flat, false, false, 0));
        assert!(has(Kind::TexturedOpaqueSmooth, true, true, 0));
        assert!(has(Kind::TexturedKeyedSmooth, true, true, 0));
        assert!(PipelineKey::ISSUED.contains(&PipelineKey::DEPTH_CLEAR));
        assert_eq!(Kind::of(Mode::Line12, VertexShading::Flat), None);
    }

    /// **The smooth kinds are reached only by asking for them**, and asking
    /// for them over an untextured mode reaches the flat pipeline rather than
    /// a kind that does not exist.
    #[test]
    fn gouraud_selects_a_smooth_kind_only_where_there_is_a_texture_to_light() {
        use VertexShading::{Flat, Gouraud};
        assert_eq!(
            Kind::of(Mode::TexturedOpaque, Flat),
            Some(Kind::TexturedOpaque)
        );
        assert_eq!(
            Kind::of(Mode::TexturedOpaque, Gouraud),
            Some(Kind::TexturedOpaqueSmooth)
        );
        assert_eq!(
            Kind::of(Mode::TexturedBlended, Flat),
            Some(Kind::TexturedKeyed)
        );
        assert_eq!(
            Kind::of(Mode::TexturedBlended, Gouraud),
            Some(Kind::TexturedKeyedSmooth)
        );
        assert_eq!(Kind::of(Mode::Flat, Gouraud), Some(Kind::Flat));
        assert_eq!(
            Kind::of(Mode::FlatBlended, Gouraud),
            Some(Kind::FlatBlended)
        );
        // The blend is decided by whether the mode covers, which both opaque
        // kinds do and no other does.
        assert!(Kind::TexturedOpaque.covers());
        assert!(Kind::TexturedOpaqueSmooth.covers());
        assert!(!Kind::TexturedKeyed.covers());
        assert!(!Kind::TexturedKeyedSmooth.covers());
        assert!(!Kind::Flat.covers());
        assert!(!Kind::FlatBlended.covers());
    }

    /// **The shader's `KIND` constants are these discriminants**, read out of
    /// the shader source rather than restated here. The two files are one
    /// enumeration written twice and this is what notices when they part.
    pub(super) fn the_kinds_match_the_shaders_constants() {
        let source = include_str!("device.wgsl");
        let named = |name: &str| -> u8 {
            let needle = format!("const {name}: u32 = ");
            let at = source
                .find(&needle)
                .unwrap_or_else(|| panic!("the shader should define {name}"));
            let rest = &source[at + needle.len()..];
            let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
            digits.parse().expect("a kind constant should be a number")
        };
        assert_eq!(named("KIND_TEXTURED_OPAQUE"), Kind::TexturedOpaque as u8);
        assert_eq!(named("KIND_TEXTURED_KEYED"), Kind::TexturedKeyed as u8);
        assert_eq!(named("KIND_FLAT"), Kind::Flat as u8);
        assert_eq!(named("KIND_FLAT_BLENDED"), Kind::FlatBlended as u8);
        assert_eq!(
            named("KIND_TEXTURED_OPAQUE_SMOOTH"),
            Kind::TexturedOpaqueSmooth as u8
        );
        assert_eq!(
            named("KIND_TEXTURED_KEYED_SMOOTH"),
            Kind::TexturedKeyedSmooth as u8
        );
    }
}
