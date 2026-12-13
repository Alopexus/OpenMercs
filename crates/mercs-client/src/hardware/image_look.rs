//! **The images' Enhanced look** (task F4 of
//! `docs/PLAN_ENHANCED_WORLD_AND_VR.md`): mip-maps for every image, and
//! lighting in linear space, two levers read when the device is brought up,
//! beside the texture filter they refine.
//!
//! **What the original does.** It draws without mip-maps on every device it
//! has. Its Direct3D plugin sets `TEXTUREMAG` and `TEXTUREMIN` to the nearest
//! filter at start-up and to the linear one with the bilinear bit, never to
//! a mip filter; its Glide plugin keeps nearest-mip filtering behind a state
//! id the simulation never issues (`docs/behavior/render-state.md`, read
//! again for this task); the 8-bit build has no hardware device at all. Its
//! light is the 8.8 modulation of a texel's own bytes, which are sRGB, so it
//! lights in gamma space. Both levers are therefore departures (ADR 0045,
//! section 8). **Mips are on by default** under the linear filter (the
//! owner's answer 1 of wave 2, F3b), a Graphics row beside the filter
//! (`graphics_settings::Graphics::texture_mips`, handed here by
//! [`set_machine_mips`]) with the lever over it; linear light stays off.
//!
//! - **`MERCS_TEXTURE_MIPS=on`** gives every image a chain of reduced
//!   levels, made here on the CPU in linear light with each texel's colour
//!   weighted by its alpha, and samples them trilinearly with up to sixteen
//!   taps along a slanted surface; `trilinear` is the same without the
//!   anisotropic taps; `off` is the single level the original draws. With
//!   neither the lever nor the row, [`DEFAULT_MIPS`].
//! - **`MERCS_LIGHT_SPACE=linear`** decodes each texel to linear light
//!   before the light multiplies it (the images go up as sRGB, so the filter
//!   and the reduction average linear values too), fogs in linear light, and
//!   encodes the result; `srgb` (the default) is the original's modulation of
//!   the stored bytes.
//!
//! **Both reach only the linear filter**. The nearest fetch, the original's
//! integer modulation of a texel's own bytes, takes neither: with
//! `MERCS_TEXTURE_FILTER=nearest` the levers are read and ignored, and the
//! start-up line says so. It was Classic's until 2026-10-14; Classic now
//! samples with the linear filter too, and takes the machine's mips
//! (wave 5, stage 2, K6; [`classic_images`] for what Classic's look keeps).
//!
//! **With both off the shaders are today's, to the character.** The levers
//! select a third variant of `device.wgsl` and `world.wgsl`, `enhanced`,
//! beside `nearest` and `linear`; nothing in the other two moved. The GPU
//! world also takes that variant when an image has a material
//! (`world_materials`), whatever the levers say.
use super::{DEVICE_DEPTH_STEP, DeviceVertex, SHADER_TEMPLATE, TextureFilter, select_variant};
use std::cell::Cell;
use std::fmt;
use wgpu::util::DeviceExt;

/// `MERCS_TEXTURE_MIPS=on|trilinear|off`. See the module's account.
pub const MIPS_ENV: &str = "MERCS_TEXTURE_MIPS";
/// `MERCS_LIGHT_SPACE=linear|srgb`. See the module's account.
pub const LIGHT_ENV: &str = "MERCS_LIGHT_SPACE";
/// `MERCS_LIGHT_EXPOSURE=match|<gain>`: linear light's exposure (task T5,
/// ADR 0045 section 8). Read only under linear light; off by default.
pub const EXPOSURE_ENV: &str = "MERCS_LIGHT_EXPOSURE";
/// The anisotropic taps `on` allows: the most `wgpu` lets a sampler ask for.
pub const ANISOTROPY: u16 = 16;
/// **The mips' word with no lever and no Graphics row**: `on` (the owner's
/// answer 1 of wave 2, 2026-10-03; F3b). The nearest fetch ignores it.
pub const DEFAULT_MIPS: &str = "on";

/// **This machine's mips**, the Graphics row's word (`on`, `off`), handed
/// over by an interactive start before the device comes up, as
/// `hardware::set_machine_defaults` hands the filter. Kept here, not read
/// from the settings file, because the examples include this file by path.
static MACHINE_MIPS: std::sync::Mutex<Option<&'static str>> = std::sync::Mutex::new(None);

/// Set this machine's mips, as the lever spells them.
pub fn set_machine_mips(word: &'static str) {
    if let Ok(mut machine) = MACHINE_MIPS.lock() {
        *machine = Some(word);
    }
}

crate::flight_switch::flight_switch! {
    /// **The flight's look is Classic's** (wave 5, stage 2, K6), set when
    /// its mission is built from the flight's resolved presentation
    /// (`dressing::classic_look`). Off until one is, so a device test draws
    /// what its look says. A flight's switch (`flight_switch`): each test
    /// thread's own under test.
    static CLASSIC_IMAGES: bool = false;
}

/// Set whether the flight's look is Classic's.
pub fn set_classic_images(classic: bool) {
    CLASSIC_IMAGES.set(classic);
}

/// **Whether the flight draws the archive's images as they are and the
/// original's sky**: under Classic's look, whatever the filter. Until
/// 2026-10-14 the nearest fetch was Classic's and these gates read it; the
/// owner then asked Classic for the linear filter ("the bilinear texture
/// filtering is missing in classic mode, should be on too"), and the filter
/// became the sampling alone. So the gates that meant *Classic's images*
/// read this ([`super::Hardware::record_sky`], the ground's materials,
/// `resident_world::textures::prepare`, `world_assets::sheet_normals`), and
/// those that mean *the nearest fetch cannot sample it* (a material's maps,
/// the reduced levels, the stage's gradient fetch) still read the filter.
#[must_use]
pub fn classic_images() -> bool {
    CLASSIC_IMAGES.get()
}

/// **The mips' word a device takes**: the lever's where it is set (and not
/// empty), else this machine's row, else [`DEFAULT_MIPS`].
#[must_use]
pub fn mips_word(lever: Option<&str>, machine: Option<&str>) -> String {
    lever
        .filter(|v| !v.trim().is_empty())
        .or(machine)
        .unwrap_or(DEFAULT_MIPS)
        .to_owned()
}

/// Whether the images carry reduced levels, and how they are sampled.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Mips {
    /// One level, as the original draws: today's.
    #[default]
    Off,
    /// A full chain, blended between levels.
    Trilinear,
    /// A full chain, blended between levels, with up to [`ANISOTROPY`] taps
    /// along a slanted surface's long axis: what distant ground wants.
    Anisotropic,
}

/// The space the light multiplies a texel in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LightSpace {
    /// The stored bytes, as the original modulates them: today's.
    #[default]
    Srgb,
    /// The texel decoded to linear light, lit, fogged and encoded again.
    Linear,
}

/// The look the device was brought up with: its filter and the two levers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Look {
    pub filter: TextureFilter,
    pub mips: Mips,
    pub light: LightSpace,
    /// **The stage samples by the fragment's gradient** because some of its
    /// images will be a remade albedo with levels (T4a, `stage_albedo`): the
    /// device's `enhanced` shader with the gradient fetch, while the
    /// originals keep their one level and the device's sampler. The GPU
    /// world's shader does not read it.
    pub stage_levels: bool,
}

impl Look {
    /// The filter alone, as before this task.
    #[must_use]
    pub const fn plain(filter: TextureFilter) -> Self {
        Self {
            filter,
            mips: Mips::Off,
            light: LightSpace::Srgb,
            stage_levels: false,
        }
    }

    /// The levers' words over `filter`, a missing or unknown word the
    /// original's (one level, the stored bytes); [`Look::from_env`] supplies
    /// the default word. Under the nearest filter both are ignored:
    /// Classic's fetch takes neither.
    #[must_use]
    pub fn choose(filter: TextureFilter, mips: Option<&str>, light: Option<&str>) -> Self {
        if filter == TextureFilter::Nearest {
            return Self::plain(filter);
        }
        let word = |w: Option<&str>| w.map(|w| w.trim().to_ascii_lowercase());
        let mips = match word(mips).as_deref() {
            Some("on" | "1" | "anisotropic" | "enhanced") => Mips::Anisotropic,
            Some("trilinear") => Mips::Trilinear,
            _ => Mips::Off,
        };
        let light = match word(light).as_deref() {
            Some("linear" | "enhanced") => LightSpace::Linear,
            _ => LightSpace::Srgb,
        };
        Self {
            filter,
            mips,
            light,
            stage_levels: false,
        }
    }

    /// This look with the stage sampling by its gradient (`stage_levels`)
    /// when `on`; the nearest fetch takes no levels and stays as it is.
    #[must_use]
    pub fn with_stage_levels(self, on: bool) -> Self {
        Self {
            stage_levels: on && self.filter != TextureFilter::Nearest,
            ..self
        }
    }

    /// Whether the device's shader is the `enhanced` variant: either lever,
    /// or the stage's remade albedos.
    #[must_use]
    pub fn device_enhanced(self) -> bool {
        self.enhanced() || self.stage_levels
    }

    /// The levers as the environment sets them, the mips' over this
    /// machine's row and [`DEFAULT_MIPS`] ([`mips_word`]).
    #[must_use]
    pub fn from_env(filter: TextureFilter) -> Self {
        let machine = MACHINE_MIPS.lock().ok().and_then(|machine| *machine);
        Self::choose(
            filter,
            Some(mips_word(std::env::var(MIPS_ENV).ok().as_deref(), machine).as_str()),
            std::env::var(LIGHT_ENV).ok().as_deref(),
        )
    }

    /// Whether either lever is on: the shaders' `enhanced` variant.
    #[must_use]
    pub fn enhanced(self) -> bool {
        self.mips != Mips::Off || self.light == LightSpace::Linear
    }

    /// Whether the images carry reduced levels.
    #[must_use]
    pub fn mipmapped(self) -> bool {
        self.mips != Mips::Off
    }

    /// Whether the light multiplies linear values.
    #[must_use]
    pub fn linear_light(self) -> bool {
        self.light == LightSpace::Linear
    }

    /// The device shader's variant name.
    #[must_use]
    pub fn variant(self) -> &'static str {
        if self.device_enhanced() {
            "enhanced"
        } else {
            self.filter.name()
        }
    }

    /// The format a colour image goes up in: sRGB under linear light, so
    /// the sampler decodes before it filters; the filter's own otherwise.
    #[must_use]
    pub fn format(self) -> wgpu::TextureFormat {
        if self.linear_light() {
            wgpu::TextureFormat::Rgba8UnormSrgb
        } else {
            self.filter.format()
        }
    }

    /// The sampler the images are bound beside: today's under the linear
    /// filter with no mips, none under the nearest fetch.
    pub(super) fn sampler(self, device: &wgpu::Device) -> Option<wgpu::Sampler> {
        if self.filter == TextureFilter::Nearest {
            return None;
        }
        let (mipmap_filter, anisotropy_clamp) = match self.mips {
            Mips::Off => (wgpu::FilterMode::Nearest, 1),
            Mips::Trilinear => (wgpu::FilterMode::Linear, 1),
            Mips::Anisotropic => (wgpu::FilterMode::Linear, ANISOTROPY),
        };
        Some(device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("linear"),
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            address_mode_w: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter,
            anisotropy_clamp,
            ..wgpu::SamplerDescriptor::default()
        }))
    }

    /// The `enhanced` blocks' holes filled: the levels sampled by the
    /// gradient where `levels`, linear light, and linear light's exposure
    /// ([`exposure`]).
    fn fill(self, source: String, levels: bool) -> String {
        source
            .replace("{{MIPS}}", if levels { "true" } else { "false" })
            .replace(
                "{{LINEAR_LIGHT}}",
                if self.linear_light() { "true" } else { "false" },
            )
            .replace("{{EXPOSURE}}", &format!("{:?}", exposure()))
            .replace("{{SHADING_DEBUG}}", &format!("{}u", shading_debug()))
    }

    /// **The device's shader for this look**: `hardware::shader_source`'s
    /// own when both levers are off, so the text is today's; the `enhanced`
    /// variant otherwise, with the same recovered constants, its levels
    /// sampled by the gradient under the mips lever or for the stage's
    /// remade albedos (`stage_levels`).
    #[must_use]
    pub fn device_shader(self) -> String {
        if !self.device_enhanced() {
            return super::shader_source(self.filter);
        }
        self.fill(
            select_variant(SHADER_TEMPLATE, self.variant())
                .replace("{{DEVICE_DEPTH_STEP}}", &format!("{DEVICE_DEPTH_STEP:e}"))
                .replace(
                    "{{MODULATION_SHIFT}}",
                    &format!("{}u", DeviceVertex::FULL.trailing_zeros()),
                )
                + &super::shadow_map::receiving_at(true, "viewport.shadow"),
            self.mipmapped() || self.stage_levels,
        )
    }

    /// **The GPU world's shader for this look**: the filter's own unless a
    /// lever is on or an image carries a material, which only the
    /// `enhanced` variant reads.
    #[must_use]
    pub fn world_shader(self, materials: bool) -> String {
        if !self.world_variant_enhanced(materials) {
            return super::world::shader_source(self.filter.name());
        }
        self.fill(super::world::shader_source("enhanced"), self.mipmapped())
    }

    /// Whether [`Look::world_shader`] is the `enhanced` variant.
    #[must_use]
    pub fn world_variant_enhanced(self, materials: bool) -> bool {
        self.filter != TextureFilter::Nearest && (self.enhanced() || materials)
    }

    /// **One image on the device**, `width * 4` bytes a row: uploaded as
    /// before while both levers are off; otherwise in [`Look::format`], with
    /// its reduced levels under the mips lever, a `keyed` image's colour
    /// weighted by its alpha as it reduces.
    pub(super) fn texture(
        self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        width: u32,
        height: u32,
        bytes: &[u8],
        keyed: bool,
    ) -> wgpu::Texture {
        if !self.enhanced() {
            return super::Gpu::create_image(
                device,
                queue,
                self.filter.format(),
                width,
                height,
                bytes,
            );
        }
        let (levels, data) = if self.mipmapped() {
            mip_chain(width, height, bytes, true, keyed)
        } else {
            (1, bytes.to_vec())
        };
        upload(device, queue, width, height, levels, self.format(), &data)
    }

    /// The start-up line's words, or `None` when there is nothing to say.
    #[must_use]
    pub fn described(self, mips_set: bool, light_set: bool) -> Option<String> {
        if self.filter == TextureFilter::Nearest {
            return (mips_set || light_set).then(|| {
                format!(
                    "the nearest fetch takes no mips and lights the stored bytes; {MIPS_ENV} and {LIGHT_ENV} reach the linear filter alone"
                )
            });
        }
        if !self.enhanced() {
            return None;
        }
        Some(format!("{self}"))
    }
}

impl fmt::Display for Look {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mips = match self.mips {
            Mips::Off => "one level (the original's)",
            Mips::Trilinear => "mip-mapped, trilinear (Enhanced)",
            Mips::Anisotropic => "mip-mapped, trilinear with 16 anisotropic taps (Enhanced)",
        };
        let light = match self.light {
            LightSpace::Srgb => "lit on the stored bytes (the original's)",
            LightSpace::Linear => "lit, filtered and fogged in linear light (Enhanced)",
        };
        write!(
            f,
            "images {mips}, {light}; {MIPS_ENV}=on|trilinear|off, {LIGHT_ENV}=linear|srgb"
        )
    }
}

thread_local! {
    /// A test's look, which the device brought up on its thread takes
    /// instead of the environment's.
    static CHOSEN: Cell<Option<Look>> = const { Cell::new(None) };
    /// A test's exposure, likewise.
    static EXPOSURE: Cell<Option<f32>> = const { Cell::new(None) };
}

/// **Linear light's exposure, as a word gives it** (task T5): `match` (or
/// `gamma`) reads the light's term as the gamma-space value the original's
/// 8.8 modulation is, and decodes it (a 2.2 power) before it multiplies the
/// decoded texel, so a texel draws near where it does in gamma space under
/// any light (mid-grey at the default light 73.5 for 75, not linear light's
/// 100; a dark texel deep in shadow darker, as sRGB's toe has it), and the
/// filter, the mips and the fog stay in linear light: `-1` in the shader.
/// A positive number is a plain gain on the light. Anything else is none:
/// `0`, the default, the shaders' text unchanged in effect.
#[must_use]
pub fn exposure_of(word: Option<&str>) -> f32 {
    match word.map(|w| w.trim().to_ascii_lowercase()).as_deref() {
        Some("match" | "gamma") => -1.0,
        Some(number) => number
            .parse::<f32>()
            .ok()
            .filter(|g| g.is_finite() && *g > 0.0)
            .unwrap_or(0.0),
        None => 0.0,
    }
}

/// The exposure a device's shaders are filled with: a test's, or
/// [`EXPOSURE_ENV`]'s.
#[must_use]
pub fn exposure() -> f32 {
    EXPOSURE
        .with(Cell::get)
        .unwrap_or_else(|| exposure_of(std::env::var(EXPOSURE_ENV).ok().as_deref()))
}

/// **One shading channel drawn flat, as a word gives it** (task N04): the
/// world's and the ground's `enhanced` shaders draw a channel in place of the
/// scene, so a look fault can be located from one camera. `albedo`, `normal`
/// (the geometric normal a fragment is lit with), `bumped` (after the maps),
/// `mask` (steep weight, smooth sheet, turned to the eye), `light` (the light
/// term on white), `face` (the face's own plane) and `blend` (N12's
/// material blend: the second material's share, the variation, the turned
/// layer's share); anything else is `0`, the scene, the shaders' output unchanged. A
/// diagnostic, never a look.
#[must_use]
pub fn shading_debug_of(word: Option<&str>) -> u32 {
    match word.map(|w| w.trim().to_ascii_lowercase()).as_deref() {
        Some("albedo") => 1,
        Some("normal") => 2,
        Some("bumped") => 3,
        Some("mask") => 4,
        Some("light") => 5,
        Some("face") => 6,
        Some("blend") => 7,
        _ => 0,
    }
}

/// The shading channel `MERCS_SHADING_DEBUG` asks for ([`shading_debug_of`]).
#[must_use]
pub fn shading_debug() -> u32 {
    shading_debug_of(std::env::var("MERCS_SHADING_DEBUG").ok().as_deref())
}

/// Run `f` with `exposure` chosen for any shader filled on this thread.
#[cfg(test)]
pub(super) fn with_exposure<R>(exposure: f32, f: impl FnOnce() -> R) -> R {
    let before = EXPOSURE.with(|e| e.replace(Some(exposure)));
    let out = f();
    EXPOSURE.with(|e| e.set(before));
    out
}

/// **The look a device brought up now takes**: a test's, or the levers'
/// over `filter`. Says so on the log when it is not today's.
pub(super) fn chosen(filter: TextureFilter) -> Look {
    if let Some(look) = CHOSEN.with(Cell::get).filter(|look| look.filter == filter) {
        return look;
    }
    let look = Look::from_env(filter).with_stage_levels(super::stage_albedo::chosen());
    let set = |name: &str| std::env::var(name).is_ok_and(|v| !v.trim().is_empty());
    if let Some(words) = look.described(set(MIPS_ENV), set(LIGHT_ENV)) {
        println!("renderer: {words}");
    }
    if look.stage_levels {
        println!(
            "renderer: the stage samples its images by their levels, for the actors' remade albedo (T4a; {}=off keeps their originals)",
            super::stage_albedo::ACTORS_LEVER
        );
    }
    let exposure = exposure();
    if set(EXPOSURE_ENV) {
        println!(
            "renderer: {EXPOSURE_ENV} {}",
            match (look.linear_light(), exposure) {
                (false, _) => "is read only under linear light, and ignored".to_owned(),
                (true, e) if e < 0.0 =>
                    "match: the light's term decoded, so a texel draws as in gamma space".to_owned(),
                (true, e) if e > 0.0 => format!("a gain of {e} on the light"),
                (true, _) => "not a word it takes; none".to_owned(),
            }
        );
    }
    look
}

/// Run `f` with `look` chosen for any device brought up on this thread.
#[cfg(test)]
pub(super) fn with_look<R>(look: Look, f: impl FnOnce() -> R) -> R {
    struct Restore;
    impl Drop for Restore {
        fn drop(&mut self) {
            CHOSEN.with(|chosen| chosen.set(None));
        }
    }
    CHOSEN.with(|chosen| chosen.set(Some(look)));
    let _restore = Restore;
    f()
}

/// A texture made from its levels' bytes, level after level.
pub(super) fn upload(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    width: u32,
    height: u32,
    levels: u32,
    format: wgpu::TextureFormat,
    bytes: &[u8],
) -> wgpu::Texture {
    device.create_texture_with_data(
        queue,
        &wgpu::TextureDescriptor {
            label: Some("image"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: levels,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        },
        wgpu::util::TextureDataOrder::LayerMajor,
        bytes,
    )
}

/// sRGB to linear light, the standard's two pieces.
fn decode(byte: u8) -> f32 {
    let v = f32::from(byte) / 255.0;
    if v <= 0.040_45 {
        v / 12.92
    } else {
        ((v + 0.055) / 1.055).powf(2.4)
    }
}

/// Linear light to sRGB, rounded to the byte.
fn encode(v: f32) -> u8 {
    let v = v.clamp(0.0, 1.0);
    let v = if v <= 0.003_130_8 {
        12.92 * v
    } else {
        1.055 * v.powf(1.0 / 2.4) - 0.055
    };
    (v * 255.0).round().clamp(0.0, 255.0) as u8
}

/// **An image's levels**, the first its own bytes and each next one half
/// its size (a side of one stays one), as one run of bytes: how many levels
/// and the bytes.
///
/// Each reduced texel is the four under it (an odd side's last row or column
/// is taken again). A `colour` map's channels are averaged in linear light;
/// a `keyed` one's (an image whose alpha means something,
/// `Texture::carries_alpha`) each weighted by its texel's alpha, so its clear
/// texels, whose colour was never meant to be seen
/// (`a-keyed-texture-is-a-layer`), do not darken its edge as it shrinks;
/// where all four are clear their plain mean stands. An opaque image's alpha
/// is often unset (zero throughout) and weighs nothing. A non-colour map (a
/// normal, an occlusion-roughness-metal map) is averaged as stored. **The alpha is the four's mean, so the coverage a
/// keyed image draws is the same at every level**; and a texel with any
/// coverage under it keeps at least one step of it, so a cut-out's drawn
/// area never shrinks as it reduces (the device discards a texel only where
/// its alpha is zero).
#[must_use]
pub fn mip_chain(
    width: u32,
    height: u32,
    rgba: &[u8],
    colour: bool,
    keyed: bool,
) -> (u32, Vec<u8>) {
    let table: Vec<f32> = (0..=255u8).map(decode).collect();
    let mut bytes = rgba.to_vec();
    let mut previous = rgba.to_vec();
    let (mut w, mut h) = (width.max(1), height.max(1));
    let mut levels = 1;
    while w > 1 || h > 1 {
        let (nw, nh) = ((w / 2).max(1), (h / 2).max(1));
        let mut next = vec![0u8; (nw * nh * 4) as usize];
        for y in 0..nh {
            for x in 0..nw {
                let under: [usize; 4] = std::array::from_fn(|k| {
                    let (dx, dy) = ((k % 2) as u32, (k / 2) as u32);
                    let sx = (x * 2 + dx).min(w - 1);
                    let sy = (y * 2 + dy).min(h - 1);
                    ((sy * w + sx) * 4) as usize
                });
                let alphas = under.map(|i| f32::from(previous[i + 3]));
                let coverage: f32 = alphas.iter().sum();
                let out = ((y * nw + x) * 4) as usize;
                for c in 0..3 {
                    next[out + c] = if colour {
                        let value = |i: usize| table[previous[i + c] as usize];
                        let mean = if keyed && coverage > 0.0 {
                            under
                                .iter()
                                .zip(&alphas)
                                .map(|(&i, a)| value(i) * a)
                                .sum::<f32>()
                                / coverage
                        } else {
                            under.iter().map(|&i| value(i)).sum::<f32>() / 4.0
                        };
                        encode(mean)
                    } else {
                        let sum: u32 = under.iter().map(|&i| u32::from(previous[i + c])).sum();
                        ((sum + 2) / 4) as u8
                    };
                }
                let alpha = (coverage / 4.0).round() as u8;
                next[out + 3] = if coverage > 0.0 { alpha.max(1) } else { 0 };
            }
        }
        bytes.extend_from_slice(&next);
        previous = next;
        w = nw;
        h = nh;
        levels += 1;
    }
    (levels, bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The levers' words, and Classic's fetch taking neither.
    #[test]
    fn the_levers_reach_the_linear_filter_alone() {
        let linear = TextureFilter::Linear;
        assert_eq!(Look::choose(linear, None, None), Look::plain(linear));
        assert!(!Look::choose(linear, Some("off"), Some("srgb")).enhanced());
        let on = Look::choose(linear, Some("on"), None);
        assert_eq!(on.mips, Mips::Anisotropic);
        assert_eq!(
            Look::choose(linear, Some("Trilinear"), None).mips,
            Mips::Trilinear
        );
        assert_eq!(
            Look::choose(linear, None, Some("linear")).light,
            LightSpace::Linear
        );
        assert_eq!(on.variant(), "enhanced");
        assert_eq!(Look::plain(linear).variant(), "linear");
        let nearest = Look::choose(TextureFilter::Nearest, Some("on"), Some("linear"));
        assert_eq!(nearest, Look::plain(TextureFilter::Nearest));
        assert_eq!(nearest.variant(), "nearest");
        assert!(nearest.described(true, false).is_some());
        assert!(Look::plain(linear).described(false, false).is_none());
        // **Mips on by default** (F3b): the lever over the row over the
        // default, an empty lever unset.
        assert_eq!(mips_word(None, None), "on");
        assert_eq!(mips_word(None, Some("off")), "off");
        assert_eq!(mips_word(Some("off"), Some("on")), "off");
        assert_eq!(mips_word(Some(" "), Some("off")), "off");
        assert_eq!(mips_word(Some("trilinear"), None), "trilinear");
        let default = Look::choose(linear, Some(&mips_word(None, None)), None);
        assert_eq!(default.mips, Mips::Anisotropic);
        assert_eq!(default.light, LightSpace::Srgb);
        assert_eq!(
            Look::choose(TextureFilter::Nearest, Some(&mips_word(None, None)), None),
            Look::plain(TextureFilter::Nearest)
        );
        assert_eq!(
            Look::choose(linear, None, Some("linear")).format(),
            wgpu::TextureFormat::Rgba8UnormSrgb
        );
        assert_eq!(Look::plain(linear).format(), TextureFilter::Linear.format());
    }

    /// **With both levers off the shaders are today's**: the device's is
    /// `shader_source`'s and the world's is `world::shader_source`'s, and
    /// neither carries anything of the `enhanced` blocks.
    #[test]
    fn with_the_levers_off_the_shaders_are_todays() {
        for filter in [TextureFilter::Nearest, TextureFilter::Linear] {
            let look = Look::plain(filter);
            assert_eq!(look.device_shader(), super::super::shader_source(filter));
            assert_eq!(
                look.world_shader(false),
                super::super::world::shader_source(filter.name())
            );
            for source in [look.device_shader(), look.world_shader(false)] {
                assert!(!source.contains("LINEAR_LIGHT"));
                assert!(!source.contains("shade_enhanced"));
            }
        }
        // Under the nearest fetch a material changes nothing either.
        let nearest = Look::plain(TextureFilter::Nearest);
        assert_eq!(
            nearest.world_shader(true),
            super::super::world::shader_source("nearest")
        );
    }

    /// The `enhanced` variants have every hole filled, one `fetch`, and the
    /// levers' constants as set.
    #[test]
    fn the_enhanced_variants_are_whole() {
        let look = Look::choose(TextureFilter::Linear, Some("on"), Some("linear"));
        for source in [look.device_shader(), look.world_shader(false)] {
            assert!(!source.contains("{{"), "an unfilled hole");
            assert!(!source.contains("//{{"), "a marker survived");
            assert_eq!(source.matches("fn fetch(").count(), 1);
            assert_eq!(source.matches("fn shade_enhanced(").count(), 1);
            assert!(source.contains("const MIPS: bool = true;"));
            assert!(source.contains("const LINEAR_LIGHT: bool = true;"));
        }
        let materials = Look::plain(TextureFilter::Linear).world_shader(true);
        assert!(materials.contains("const MIPS: bool = false;"));
        assert!(materials.contains("var material_normal"));
    }

    /// **The shading debug channel** (N04): each word names its channel, and
    /// anything else, the default included, draws the scene; the world's
    /// `enhanced` variant is filled with it, and is the variant the lights'
    /// mesh gate is told about.
    #[test]
    fn a_shading_channel_is_named_and_the_scene_is_the_default() {
        assert_eq!(shading_debug_of(None), 0);
        assert_eq!(shading_debug_of(Some("off")), 0);
        assert_eq!(shading_debug_of(Some("NORMAL ")), 2);
        let names = ["albedo", "normal", "bumped", "mask", "light", "face"];
        for (i, name) in names.iter().enumerate() {
            assert_eq!(shading_debug_of(Some(name)), i as u32 + 1);
        }
        let look = Look::choose(TextureFilter::Linear, Some("on"), None);
        assert!(look.world_variant_enhanced(false));
        assert!(
            look.world_shader(false)
                .contains("const SHADING_DEBUG: u32 = ")
        );
        let plain = Look::plain(TextureFilter::Linear);
        assert!(!plain.world_variant_enhanced(false));
        assert!(plain.world_variant_enhanced(true));
        assert!(!Look::plain(TextureFilter::Nearest).world_variant_enhanced(true));
        assert!(!plain.world_shader(false).contains("SHADING_DEBUG"));
    }

    /// **The levels**: a 4 by 2 image has three; an opaque one averages in
    /// linear light; a keyed one keeps its colour where it covers and its
    /// coverage at every level.
    #[test]
    fn the_levels_keep_colour_and_coverage() {
        let (levels, bytes) = mip_chain(4, 2, &[255u8; 32], true, false);
        assert_eq!(levels, 3);
        assert_eq!(bytes.len(), 32 + 8 + 4);
        // White and black average to linear grey, 188 in sRGB.
        let mut grey = Vec::new();
        for _ in 0..2 {
            grey.extend_from_slice(&[255, 255, 255, 255, 0, 0, 0, 255]);
        }
        let (_, bytes) = mip_chain(2, 2, &grey, true, false);
        assert_eq!(&bytes[16..19], &[188, 188, 188]);
        // A non-colour map averages its bytes.
        let (_, bytes) = mip_chain(2, 2, &grey, false, false);
        assert_eq!(&bytes[16..19], &[128, 128, 128]);
        // A red texel and three clear black ones: red at a quarter coverage,
        // not a dark red.
        let mut keyed = vec![0u8; 16];
        keyed[..4].copy_from_slice(&[200, 30, 10, 255]);
        let (_, bytes) = mip_chain(2, 2, &keyed, true, true);
        assert_eq!(&bytes[16..20], &[200, 30, 10, 64]);
        // One faint texel keeps a step of coverage.
        let mut faint = vec![0u8; 16];
        faint[3] = 1;
        let (_, bytes) = mip_chain(2, 2, &faint, true, true);
        assert_eq!(bytes[19], 1);
    }

    /// **Coverage at every level**: a keyed checker of 64 by 64 with every
    /// other 8 by 8 block clear keeps its mean alpha within a step at each
    /// level, and no level draws less area than the one above it.
    #[test]
    fn a_keyed_image_keeps_its_coverage_at_every_level() {
        let side = 64u32;
        let mut rgba = Vec::new();
        for y in 0..side {
            for x in 0..side {
                let clear = ((x / 8) + (y / 8) + (x * y) % 3) % 2 == 0;
                rgba.extend_from_slice(&[90, 140, 60, if clear { 0 } else { 255 }]);
            }
        }
        let (levels, bytes) = mip_chain(side, side, &rgba, true, true);
        assert_eq!(levels, 7);
        let mut at = 0usize;
        let mut w = side as usize;
        let mean = |level: &[u8]| {
            level.chunks(4).map(|t| f64::from(t[3])).sum::<f64>() / (level.len() / 4) as f64
        };
        let drawn = |level: &[u8]| {
            level.chunks(4).filter(|t| t[3] > 0).count() as f64 / (level.len() / 4) as f64
        };
        let first = mean(&bytes[..w * w * 4]);
        let mut area = drawn(&bytes[..w * w * 4]);
        for _ in 0..levels {
            let level = &bytes[at..at + w * w * 4];
            assert!(
                (mean(level) - first).abs() <= 1.0,
                "{} against {first}",
                mean(level)
            );
            assert!(drawn(level) >= area);
            // Where it covers, the colour is the image's own.
            for t in level.chunks(4).filter(|t| t[3] > 0) {
                assert_eq!(&t[..3], &[90, 140, 60]);
            }
            area = drawn(level);
            at += w * w * 4;
            w = (w / 2).max(1);
        }
    }
}
