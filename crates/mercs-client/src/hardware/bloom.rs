//! **Bloom in flight** (ADR 0230, plan item 4; Enhanced, behind
//! [`LEVER`], off by default): the scene's bright parts glow over it,
//! before the HUD.
//!
//! **Where.** A flight's scene ends at `Device::finish_scene`: SMAA
//! (`smaa`), then this, then the render scale's scale-up (`scene_scale`),
//! so it runs at the scene's size, a share of the frame's under a render
//! scale. The panes, the HUD, the reticle and the menus draw after it and
//! are never bloomed. A headset's eyes and Classic's look never ask
//! (`main.rs`, `compose_hardware_views`).
//!
//! **What it reads.** The flight's frame is `Rgba8Unorm` (`FRAME_FORMAT`):
//! display values, nothing above 1. So the bright pass weighs each texel by
//! how far its brightest channel stands over [`THRESHOLD_LEVER`]'s value
//! toward 1 (squared, a soft knee): a muzzle flash, a bolt, an explosion's
//! core, a lamp's lens and a beacon pass it; so would a white wall in the
//! sun, which a high threshold keeps out. Nothing tells "white" from
//! "brighter than white" in this frame; that is the emissive feed's job.
//!
//! **The cockpit** is told from the world by depth, as the thermal glass
//! tells it: the cockpit pass draws in the depth range's near slice
//! (`COCKPIT_DEPTH_RANGE`), its glass tested and not written. By default
//! only the world gives light (the glow still spreads over the cockpit's
//! frame round the window, as glare does); [`COCKPIT_LEVER`]`=on` lets the
//! cockpit's lamps and displays give light too.
//!
//! **The passes** (`bloom.wgsl`), in one submission with GPU timer rows of
//! their own: the bright pass into a quarter of the scene's size (four
//! bilinear taps over each four-by-four block), a nine-texel blur across
//! and down there, the same again into an eighth, and the composite: the
//! two levels, half each, times [`LEVER`]'s strength, laid over the scene
//! by a screen blend (`1 - (1 - scene)(1 - glow)`), which never passes
//! white and keeps the frame's alpha.
//!
//! **The emissive feed** (for the lane that gives the remade Mechs their
//! eyes' glow, their heat glow and their lights; the owner's glow plan):
//! [`Held::emissive`], a texture of the scene's shape holding linear light,
//! which the bright pass adds to what it finds, unthresholded. Unset, the
//! pass binds a texel of black and never reads it (`terms.w` 0). See
//! [`Hardware::feed_bloom_emissive`].
//!
//! **Off** ([`LEVER`] unset, `0` or `off`): nothing is made and nothing is
//! drawn; the frame is the one drawn before this existed, to the byte, and
//! no other shader is touched.

use super::{Command, Hardware, UNIFORM_SLOT, gpu_timer, pass_census};
use crate::hardware::pipeline_cache::CachedPipelines as _;
use mercs_render::device::EffectGlow;

/// **`MERCS_BLOOM=auto|<strength>`**: the bloom, off (`0` or `off`). Unset,
/// the Options row's (*Bloom*): **on by default in a game played** (the
/// owner, checklist 3, 2026-12-05: "Bloom on by default, but have it as a
/// graphics menu toggle option"), as `auto`; a run under no settings (a
/// self-test, a review, a probe) none. **`auto`** (or `on`, `adaptive`)
/// turns on the adaptive bloom: its strength follows the mission's own light
/// ([`darkness`]) between [`DAY_LEVER`] and [`NIGHT_LEVER`]. A number forces
/// one fixed strength, for comparisons: `1` lays the two blurred levels'
/// mean over the scene at full weight, `2` twice. Enhanced flights only.
pub const LEVER: &str = "MERCS_BLOOM";

/// **`MERCS_BLOOM_DAY=<strength>`**: the adaptive bloom's strength under a
/// full day's light, [`DEFAULT_DAY`] (the owner's 2) by default; `0` none.
pub const DAY_LEVER: &str = "MERCS_BLOOM_DAY";

/// **`MERCS_BLOOM_NIGHT=<strength>`**: the adaptive bloom's strength at
/// night, [`DEFAULT_NIGHT`] (the owner's 8: "similar to how eyes react to
/// brighter objects when they've adjusted to darkness") by default.
pub const NIGHT_LEVER: &str = "MERCS_BLOOM_NIGHT";

/// **`MERCS_BLOOM_THRESHOLD=<0..1>`**: the luma a scene texel must pass to
/// give light of its own, [`DEFAULT_THRESHOLD`] by default (the first
/// lane's 0.8 was on the brightest channel, which sunlit sand passes). Lower
/// lets more of a bright day glow; `0.99` leaves the scene's own light to
/// clipped white alone.
pub const THRESHOLD_LEVER: &str = "MERCS_BLOOM_THRESHOLD";

/// **`MERCS_BLOOM_COCKPIT=on|off`**: whether the cockpit's own pixels (its
/// lamps, displays, glow cards) give light too. Off by default: only the
/// world, the Mechs and the effects.
pub const COCKPIT_LEVER: &str = "MERCS_BLOOM_COCKPIT";

/// **`MERCS_BLOOM_EFFECTS=<gain>|off`**: the effects' feed (bloom-2):
/// beams, bolts, muzzle sparks, explosions, flames, missile exhaust and the
/// lamps' and beacons' lenses drawn again into the glow against the scene's
/// depth and added to the bright pass times this gain, [`DEFAULT_EFFECTS`]
/// by default; `0` or `off` draws nothing again.
pub const EFFECTS_LEVER: &str = "MERCS_BLOOM_EFFECTS";

/// The luma threshold where [`THRESHOLD_LEVER`] is unset.
pub const DEFAULT_THRESHOLD: f32 = 0.9;

/// The adaptive strength under a full day's light (the owner, 2026-12-04).
pub const DEFAULT_DAY: f32 = 2.0;

/// The adaptive strength at night (the owner, 2026-12-04).
pub const DEFAULT_NIGHT: f32 = 8.0;

/// The effects' gain where [`EFFECTS_LEVER`] is unset: at the night's 8 a medium
/// laser's beam glows a hand wide round a white core and a street lamp's lens
/// throws a halo; at 1 a near explosion fills the view white (the gain
/// sweep, ADR 0230's amendment).
pub const DEFAULT_EFFECTS: f32 = 0.5;

/// The strongest strength (and gain) the levers take.
pub const MOST: f32 = 8.0;

/// **A full day's light** on level ground ([`light_of`]): white ground lit
/// to white. Every shipped day record gives 0.9 or more (bet1 1.25).
pub const DAY_LIGHT: f32 = 1.0;

/// **A full night's light**, two stops under the day's: the shipped night
/// records give 0.15 to 0.24 (bet2 0.22); lut3's red dusk 0.62 falls
/// between.
pub const NIGHT_LIGHT: f32 = 0.25;

/// The shader.
pub const SOURCE: &str = include_str!("bloom.wgsl");

/// The blurred levels' format: room above 1 for the emissive feed, and no
/// banding in a dark sky's faint glow.
const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;

/// The uniform block: two `vec4`s.
const BLOCK: u64 = 32;

/// How strong the glow is.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Strength {
    /// One strength whatever the light (`MERCS_BLOOM=<strength>`).
    Fixed(f32),
    /// The mission's light picks it, between the day's and the night's
    /// (`MERCS_BLOOM=auto`).
    Adaptive { day: f32, night: f32 },
}

/// What the levers ask for.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Settings {
    /// [`LEVER`]'s strength.
    pub strength: Strength,
    /// [`THRESHOLD_LEVER`]'s luma threshold, 0 to just under 1.
    pub threshold: f32,
    /// [`COCKPIT_LEVER`]: the cockpit gives light too.
    pub cockpit: bool,
    /// [`EFFECTS_LEVER`]'s gain, 0 for no feed.
    pub effects: f32,
}

impl Settings {
    /// **The strength under a mission `darkness`** ([`darkness`], 0 a full
    /// day to 1 a full night): the fixed one, or the day's moving to the
    /// night's in step with the darkness's stops.
    #[must_use]
    pub fn strength_at(self, darkness: f32) -> f32 {
        match self.strength {
            Strength::Fixed(strength) => strength,
            Strength::Adaptive { day, night } => {
                let d = darkness.clamp(0.0, 1.0);
                day + (night - day) * d
            }
        }
    }
}

/// A lever's number: finite and not below 0, held to [`MOST`].
fn amount(word: Option<&str>) -> Option<f32> {
    let value: f32 = word?.trim().parse().ok()?;
    (value.is_finite() && value >= 0.0).then_some(value.min(MOST))
}

/// **The levers' words read**: `None` where [`LEVER`] is unset, `0`, `off`,
/// not a number or not above 0 (bloom off); `auto`, `on` or `adaptive` the
/// adaptive strength, from the day's and the night's words (unset or
/// unread: [`DEFAULT_DAY`], [`DEFAULT_NIGHT`]); a number that one strength
/// (held to [`MOST`]). Then the threshold (unset or unread:
/// [`DEFAULT_THRESHOLD`]; held to 0..0.99), the cockpit (`on` or `1`) and
/// the effects' gain (unset or unread: [`DEFAULT_EFFECTS`]; `off` 0).
#[must_use]
pub fn settings_of(
    strength: Option<&str>,
    threshold: Option<&str>,
    cockpit: Option<&str>,
    [day, night, effects]: [Option<&str>; 3],
) -> Option<Settings> {
    let word = strength?.trim().to_ascii_lowercase();
    let strength = if matches!(word.as_str(), "auto" | "on" | "adaptive") {
        Strength::Adaptive {
            day: amount(day).unwrap_or(DEFAULT_DAY),
            night: amount(night).unwrap_or(DEFAULT_NIGHT),
        }
    } else {
        let strength: f32 = word.parse().ok()?;
        if !strength.is_finite() || strength <= 0.0 {
            return None;
        }
        Strength::Fixed(strength.min(MOST))
    };
    let threshold = threshold
        .and_then(|t| t.trim().parse::<f32>().ok())
        .filter(|t| t.is_finite())
        .unwrap_or(DEFAULT_THRESHOLD)
        .clamp(0.0, 0.99);
    let cockpit = matches!(
        cockpit.map(|c| c.trim().to_ascii_lowercase()).as_deref(),
        Some("on" | "1")
    );
    let effects = match effects.map(|e| e.trim().to_ascii_lowercase()).as_deref() {
        Some("off") => 0.0,
        word => amount(word).unwrap_or(DEFAULT_EFFECTS),
    };
    Some(Settings {
        strength,
        threshold,
        cockpit,
        effects,
    })
}

/// **The strength's word**: [`LEVER`]'s where it is set (`off` included),
/// else `auto` where the Options row is on (`page`; `None` for a run under
/// no settings, which draws none).
#[must_use]
pub fn word_of(lever: Option<String>, page: Option<bool>) -> Option<String> {
    lever.or_else(|| page.unwrap_or(false).then(|| "auto".to_owned()))
}

/// [`settings_of`] the environment's words over the Options row (`page`).
fn read(page: Option<bool>) -> Option<Settings> {
    let word = |name| std::env::var(name).ok();
    settings_of(
        word_of(word(LEVER), page).as_deref(),
        word(THRESHOLD_LEVER).as_deref(),
        word(COCKPIT_LEVER).as_deref(),
        [
            word(DAY_LEVER).as_deref(),
            word(NIGHT_LEVER).as_deref(),
            word(EFFECTS_LEVER).as_deref(),
        ],
    )
}

/// A flight's bloom, settled as it is built ([`settle`]).
static SETTLED: std::sync::Mutex<Option<Option<Settings>>> = std::sync::Mutex::new(None);

/// The bloom in force: the flight's ([`settle`]), or before any flight the
/// environment's alone.
#[must_use]
pub fn settings() -> Option<Settings> {
    SETTLED
        .lock()
        .ok()
        .and_then(|settled| *settled)
        .unwrap_or_else(|| read(None))
}

/// **A flight's bloom, settled as it is built** (`build_mission`, with the
/// Options row the run plays under, `page`) and said: the row changed in
/// flight applies from the next one, since the remade Mechs' glow pipeline
/// is built (or not) as they are uploaded.
pub fn settle(page: Option<bool>) -> Option<Settings> {
    let settings = read(page);
    if let Ok(mut settled) = SETTLED.lock() {
        *settled = Some(settings);
    }
    if let Some(s) = settings {
        let strength = match s.strength {
            Strength::Fixed(strength) => format!("strength {strength} fixed"),
            Strength::Adaptive { day, night } => {
                format!("strength by the mission's light, {day} by day to {night} by night")
            }
        };
        println!(
            "bloom: {strength}, luma threshold {}, the cockpit {}, the effects' feed {} \
             ({LEVER}, Enhanced flights)",
            s.threshold,
            if s.cockpit {
                "gives light"
            } else {
                "gives none"
            },
            if s.effects > 0.0 {
                format!(
                    "at {}, the fires {}, at {} ({FIRES_LEVER}, {EFFECTS_SIZE_LEVER})",
                    s.effects,
                    if fires() { "in" } else { "out" },
                    if effects_by() == 1 {
                        "the scene's size"
                    } else {
                        "a quarter of the scene's size"
                    }
                )
            } else {
                "off".to_string()
            },
        );
    }
    settings
}

/// **The mission's own light** on level ground, as luma: its ambient and
/// each of its two authored lights' colour times how square it falls on the
/// ground (`|y|` of a direction, a point light as 1), as
/// `SceneLight::ground` weighs them, without its hold at 1. `None` without
/// authored lights.
#[must_use]
pub fn light_of(scene: Option<mercs_render::scene_light::SceneLight>) -> Option<f32> {
    let scene = scene?;
    let mut sum = scene.ambient;
    for light in scene.lights {
        let cosine = if light.point {
            1.0
        } else {
            light.vector.y.abs()
        };
        for (channel, colour) in sum.iter_mut().zip(light.colour) {
            *channel += colour * cosine;
        }
    }
    Some(0.2126 * sum[0] + 0.7152 * sum[1] + 0.0722 * sum[2])
}

/// **How dark the mission is**, 0 a full day to 1 a full night: the stops
/// its [`light_of`] stands under [`DAY_LIGHT`], over the two stops down to
/// [`NIGHT_LIGHT`], so a dusk falls between. Deterministic: the authored
/// light alone, never the frame's. A mission without authored light is a
/// day's.
#[must_use]
pub fn darkness(light: Option<f32>) -> f32 {
    match light {
        None => 0.0,
        Some(light) if light <= 0.0 => 1.0,
        Some(light) => {
            ((DAY_LIGHT / light).log2() / (DAY_LIGHT / NIGHT_LIGHT).log2()).clamp(0.0, 1.0)
        }
    }
}

/// **`MERCS_BLOOM_FIRES=on|off`**: whether the burning fires (a tree's, a
/// wreck's, a building's: their flames and the smoke column each draws
/// with them) are drawn again into the effects' glow. **On wherever the
/// bloom is** (bloom-3, the owner: "If we enable it, bloom fires should be
/// enabled by default too"); `off` or `0` leaves them out, their flames then
/// giving light only through the scene's own threshold where they are
/// bright enough. Bloom-2 had them off by default for their cost on the
/// GTX 960 (7.35 ms a frame in the staged heavy fight, drawn at the scene's
/// size), which the glow's quarter size ([`EFFECTS_SIZE_LEVER`]) takes away.
pub const FIRES_LEVER: &str = "MERCS_BLOOM_FIRES";

/// [`FIRES_LEVER`]'s word read: on unless `off` or `0`.
#[must_use]
pub fn fires_of(word: Option<&str>) -> bool {
    !matches!(
        word.map(|w| w.trim().to_ascii_lowercase()).as_deref(),
        Some("off" | "0")
    )
}

/// **`MERCS_BLOOM_EFFECTS_SIZE=quarter|full`** (bloom-3): the size the
/// effects' glow is drawn at. `quarter` (the default): a quarter of the
/// scene's width and height, the bright pass's own size, against the
/// farthest of the scene's depths under each texel (`bloom.wgsl`,
/// `farthest`), a sixteenth of the pixels; `full`: the scene's size
/// against its depth, as bloom-2 drew it (for comparing the look and the
/// cost).
pub const EFFECTS_SIZE_LEVER: &str = "MERCS_BLOOM_EFFECTS_SIZE";

/// [`EFFECTS_SIZE_LEVER`]'s word read: the scene's size divided by this, 1
/// for `full`, otherwise 4.
#[must_use]
pub fn effects_by_of(word: Option<&str>) -> u32 {
    match word.map(|w| w.trim().to_ascii_lowercase()).as_deref() {
        Some("full" | "1") => 1,
        _ => 4,
    }
}

/// [`effects_by_of`] the environment's word, read once.
#[must_use]
pub fn effects_by() -> u32 {
    static BY: std::sync::OnceLock<u32> = std::sync::OnceLock::new();
    *BY.get_or_init(|| effects_by_of(std::env::var(EFFECTS_SIZE_LEVER).ok().as_deref()))
}

/// [`fires_of`] the environment's word, read once.
#[must_use]
pub fn fires() -> bool {
    static FIRES: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *FIRES.get_or_init(|| fires_of(std::env::var(FIRES_LEVER).ok().as_deref()))
}

/// **Whether a plume gives light** to the effects' glow: a laser's beam, a
/// PPC's or a Gauss slug's bolt, a PPC's ball, its arcs and its sear, a
/// flamer's blob, a missile's exhaust flame or a brand's ([`Streak`]),
/// sparks (a Gauss strike's, an autocannon's muzzle), a laser's burn (not a
/// round's dust kick), an explosion (its own smoke darkens what its fire
/// lit, as in the frame) and a nuke; a burning fire only with `fires`
/// ([`FIRES_LEVER`]). Smoke, puffs, dust, shockwaves, blast marks and water
/// give none.
///
/// [`Streak`]: mercs_render::device::PlumeKind::Streak
#[must_use]
pub fn glows(plume: &mercs_render::device::Plume, fires: bool) -> bool {
    use mercs_render::device::PlumeKind as K;
    match plume.kind {
        K::Beam(_)
        | K::Bolt { .. }
        | K::Globe
        | K::Arc
        | K::Sear
        | K::Jet
        | K::Streak { .. }
        | K::Gauss { .. }
        | K::Explosion { .. }
        | K::Nuke { .. } => true,
        K::Fire | K::FireOut(_) => fires,
        K::Hit(_) => plume.height > 0.0,
        K::Smoke
        | K::Spray
        | K::Splash
        | K::Plunge(_)
        | K::Dust(..)
        | K::Mark(_)
        | K::Puff(_)
        | K::Shock(_) => false,
    }
}

/// **How long an explosion gives the glow**, seconds from its tick: its
/// flash and its fireball (`plumes.wgsl`: the fire lives 0.45 to 0.9 s, a
/// wide one up to three times that); its smoke rises on for 3.5 to 6.5 s
/// more and would only cost the glow (on the GTX 960 the staged heavy
/// fight's explosions cost it 4.96 ms a frame drawn whole).
pub const EXPLOSION_GLOW_SECONDS: f32 = 3.0;

/// **An explosion's tick in its seed**: the low 24 bits where a shot's
/// impact keeps the struck surface's normal in the seed's top byte
/// (`plumes::impact_normal_on`, ADR 0239), else the seed whole. A tick is
/// under 2^24 for a day of flight.
fn explosion_tick(seed: u32) -> u32 {
    if super::plumes::impact_normal_on() {
        seed & 0x00FF_FFFF
    } else {
        seed
    }
}

/// Whether an explosion born at tick `seed` still burns at `tick`: within
/// [`EXPLOSION_GLOW_SECONDS`] of it, and not before it.
fn burning(seed: u32, tick: i32, ticks_per_second: f32) -> bool {
    let age = i64::from(tick) - i64::from(seed);
    #[allow(clippy::cast_precision_loss)]
    let seconds = age as f32 / ticks_per_second;
    (0.0..=EXPLOSION_GLOW_SECONDS).contains(&seconds)
}

/// **The plumes of `drawn` that give light** at `tick` (of
/// `ticks_per_second`) ([`glows`], the
/// fires with `fires`; an explosion while it burns, its tick in its seed,
/// a shell's or a PPC's further sparks whatever their seed), in their
/// order, the sears (drawn one billboard each, `plumes::single_run`) first.
#[must_use]
pub fn glowing_plumes(
    drawn: &[mercs_render::device::Plume],
    fires: bool,
    tick: i32,
    ticks_per_second: f32,
) -> Vec<mercs_render::device::Plume> {
    use mercs_render::device::PlumeKind as K;
    let (mut glowing, rest): (Vec<_>, Vec<_>) = drawn
        .iter()
        .filter(|p| glows(p, fires))
        .filter(|p| match p.kind {
            K::Explosion {
                sparks_only: false, ..
            } => burning(explosion_tick(p.seed), tick, ticks_per_second),
            _ => true,
        })
        .partition(|p| matches!(p.kind, mercs_render::device::PlumeKind::Sear));
    glowing.extend(rest);
    glowing
}

/// What a frame asked for: the settings and the depth nearer than which a
/// pixel is the cockpit's.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Ask {
    settings: Settings,
    /// The strength under the mission's light ([`Settings::strength_at`]).
    strength: f32,
    cockpit_depth: f32,
}

/// The device's bloom: what this frame asked, the pipelines and targets,
/// made on the first frame that asks, and the emissive feed.
#[derive(Default)]
pub struct Held {
    asked: Option<Ask>,
    passes: Option<Passes>,
    targets: super::scene_scale::Kept<Targets>,
    /// **The emissive feed**: a texture of the scene's shape (any size; it
    /// is read through a linear sampler by the scene's coordinates), linear
    /// light added to the bright pass. `None` until a lane feeds it.
    pub emissive: Option<wgpu::TextureView>,
    /// **The effects' glow in force** while the frame records
    /// ([`Hardware::mark_glow`]).
    pub(super) mode: EffectGlow,
    /// **The effects' glow target** (bloom-2): the frame's format (so the
    /// effects' own pipelines draw into it), a quarter of the scene's size
    /// with a depth of its own (bloom-3, [`EFFECTS_SIZE_LEVER`]), made on the
    /// first frame that feeds it.
    glow: super::scene_scale::Kept<Glow>,
    /// Whether this frame drew into [`Self::glow`] (cleared at the first).
    glow_drawn: bool,
    /// **The sheen's view this frame** (ADR 0262, `sheen.rs`): noted from
    /// the first world draw while the sheen and the bloom are asked.
    pub(super) sheen_view: Option<super::sheen::View>,
    /// The sheen's pipelines, made on the first frame that draws it.
    pub(super) sheen: Option<super::sheen::Passes>,
}

impl Held {
    /// The targets kept for scales not in use, let go.
    pub(super) fn forget_scales(&mut self) {
        self.targets.forget();
        self.glow.forget();
    }

    /// Whether this frame asked for the bloom.
    pub(super) fn asked_any(&self) -> bool {
        self.asked.is_some()
    }
}

/// The effects' glow target.
struct Glow {
    /// The scene's size it was made for.
    size: (u32, u32),
    /// The scene's size divided by this ([`effects_by`]).
    by: u32,
    /// Its own size: [`part`] of the scene's.
    drawn: (u32, u32),
    view: wgpu::TextureView,
    /// At a quarter: the farthest of the scene's depths under each texel
    /// (`farthest`), what the effects are tested against; at the scene's
    /// size, `None` (the scene's own depth).
    depth: Option<wgpu::TextureView>,
}

impl Glow {
    fn new(device: &wgpu::Device, size: (u32, u32), by: u32) -> Self {
        let drawn = part(size, by);
        let texture = |label, format, usage| {
            device
                .create_texture(&wgpu::TextureDescriptor {
                    label: Some(label),
                    size: wgpu::Extent3d {
                        width: drawn.0,
                        height: drawn.1,
                        depth_or_array_layers: 1,
                    },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format,
                    usage,
                    view_formats: &[],
                })
                .create_view(&wgpu::TextureViewDescriptor::default())
        };
        let view = texture(
            "bloom effects' glow",
            super::FRAME_FORMAT,
            wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
        );
        let depth = (by > 1).then(|| {
            texture(
                "bloom effects' glow, the farthest depth",
                super::DEPTH_FORMAT,
                wgpu::TextureUsages::RENDER_ATTACHMENT,
            )
        });
        Self {
            size,
            by,
            drawn,
            view,
            depth,
        }
    }
}

/// **A viewport's rectangle at the glow's size**: the scene's `rect`
/// scaled by `drawn` over `size`, so the glow covers the scene's shape
/// exactly whatever its size's remainder; held inside the glow (a
/// rounding never takes it a hair past the edge, which the device
/// refuses).
#[allow(clippy::cast_precision_loss)]
fn glow_rect(rect: [f32; 4], size: (u32, u32), drawn: (u32, u32)) -> [f32; 4] {
    let (dw, dh) = (drawn.0 as f32, drawn.1 as f32);
    let (sx, sy) = (dw / size.0.max(1) as f32, dh / size.1.max(1) as f32);
    let (x, y) = ((rect[0] * sx).min(dw), (rect[1] * sy).min(dh));
    [x, y, (rect[2] * sx).min(dw - x), (rect[3] * sy).min(dh - y)]
}

/// **A scissor at the glow's size**: every glow texel the scene's
/// `scissor` touches, `None` where it holds none.
fn glow_scissor(scissor: [u32; 4], size: (u32, u32), drawn: (u32, u32)) -> Option<[u32; 4]> {
    let [x, y, w, h] = scissor.map(u64::from);
    if w == 0 || h == 0 {
        return None;
    }
    let (sw, sh, dw, dh) = (
        u64::from(size.0.max(1)),
        u64::from(size.1.max(1)),
        u64::from(drawn.0),
        u64::from(drawn.1),
    );
    let (x0, y0) = ((x * dw / sw).min(dw), (y * dh / sh).min(dh));
    let (x1, y1) = (
        ((x + w) * dw).div_ceil(sw).min(dw),
        ((y + h) * dh).div_ceil(sh).min(dh),
    );
    (x1 > x0 && y1 > y0)
        .then(|| [x0, y0, x1 - x0, y1 - y0].map(|v| u32::try_from(v).unwrap_or(u32::MAX)))
}

/// **The glow in force at command `index`**: the last mark at or before it.
pub(super) fn glow_at(marks: &[(usize, EffectGlow)], index: usize) -> EffectGlow {
    marks
        .iter()
        .rev()
        .find(|(at, _)| *at <= index)
        .map_or(EffectGlow::Off, |(_, glow)| *glow)
}

/// The quarter's and the eighth's two textures each: `[0]` holds a level
/// as it stands, `[1]` the blur's half-way.
struct Targets {
    quarter: [wgpu::TextureView; 2],
    eighth: [wgpu::TextureView; 2],
}

/// The scene's size divided by `by`, never nothing.
fn part(size: (u32, u32), by: u32) -> (u32, u32) {
    ((size.0 / by).max(1), (size.1 / by).max(1))
}

fn target(device: &wgpu::Device, label: &str, size: (u32, u32)) -> wgpu::TextureView {
    device
        .create_texture(&wgpu::TextureDescriptor {
            label: Some(label),
            size: wgpu::Extent3d {
                width: size.0,
                height: size.1,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        })
        .create_view(&wgpu::TextureViewDescriptor::default())
}

impl Targets {
    fn new(device: &wgpu::Device, size: (u32, u32)) -> Self {
        let quarter = part(size, 4);
        let eighth = part(size, 8);
        Self {
            quarter: [
                target(device, "bloom quarter", quarter),
                target(device, "bloom quarter, across", quarter),
            ],
            eighth: [
                target(device, "bloom eighth", eighth),
                target(device, "bloom eighth, across", eighth),
            ],
        }
    }
}

/// The pipelines, the sampler, the block and the unfed emissive texel.
struct Passes {
    layout: wgpu::BindGroupLayout,
    bright: wgpu::RenderPipeline,
    across: wgpu::RenderPipeline,
    down: wgpu::RenderPipeline,
    composite: wgpu::RenderPipeline,
    /// The glow's quarter-size depth (`farthest`), depth alone.
    farthest: wgpu::RenderPipeline,
    sampler: wgpu::Sampler,
    /// The depth's gathers (`farthest`): unfiltered.
    point: wgpu::Sampler,
    block: wgpu::Buffer,
    black: wgpu::TextureView,
}

impl Passes {
    fn new(device: &wgpu::Device) -> Self {
        let texture = |binding, sample_type| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture {
                sample_type,
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        };
        let float = wgpu::TextureSampleType::Float { filterable: true };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("bloom"),
            entries: &[
                texture(0, float),
                texture(1, float),
                texture(2, wgpu::TextureSampleType::Depth),
                wgpu::BindGroupLayoutEntry {
                    binding: 3,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 4,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: std::num::NonZeroU64::new(BLOCK),
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 5,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::NonFiltering),
                    count: None,
                },
            ],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("bloom"),
            bind_group_layouts: &[&layout],
            push_constant_ranges: &[],
        });
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("bloom"),
            source: wgpu::ShaderSource::Wgsl(SOURCE.into()),
        });
        let pipeline = |entry: &'static str, format, blend| {
            device.render_pipeline_cached(&wgpu::RenderPipelineDescriptor {
                label: Some(entry),
                layout: Some(&pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some("fullscreen"),
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                    buffers: &[],
                },
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some(entry),
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format,
                        blend,
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                primitive: wgpu::PrimitiveState::default(),
                depth_stencil: None,
                multisample: wgpu::MultisampleState::default(),
                multiview: None,
                cache: None,
            })
        };
        // The screen blend: the glow times what the scene leaves of white,
        // added; the scene's alpha kept.
        let screen = wgpu::BlendState {
            color: wgpu::BlendComponent {
                src_factor: wgpu::BlendFactor::OneMinusDst,
                dst_factor: wgpu::BlendFactor::One,
                operation: wgpu::BlendOperation::Add,
            },
            alpha: wgpu::BlendComponent {
                src_factor: wgpu::BlendFactor::Zero,
                dst_factor: wgpu::BlendFactor::One,
                operation: wgpu::BlendOperation::Add,
            },
        };
        let bright = pipeline("bright", FORMAT, None);
        let across = pipeline("across", FORMAT, None);
        let down = pipeline("down", FORMAT, None);
        let composite = pipeline("composite", super::FRAME_FORMAT, Some(screen));
        let farthest = device.render_pipeline_cached(&wgpu::RenderPipelineDescriptor {
            label: Some("farthest"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("fullscreen"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                buffers: &[],
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("farthest"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                targets: &[],
            }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: Some(wgpu::DepthStencilState {
                format: super::DEPTH_FORMAT,
                depth_write_enabled: true,
                depth_compare: wgpu::CompareFunction::Always,
                stencil: wgpu::StencilState::default(),
                bias: wgpu::DepthBiasState::default(),
            }),
            multisample: wgpu::MultisampleState::default(),
            multiview: None,
            cache: None,
        });
        let point = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("bloom, the depth's gathers"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            ..wgpu::SamplerDescriptor::default()
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("bloom"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..wgpu::SamplerDescriptor::default()
        });
        let block = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("bloom"),
            size: BLOCK,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let black = target(device, "bloom emissive, unfed", (1, 1));
        Self {
            layout,
            bright,
            across,
            down,
            composite,
            farthest,
            sampler,
            point,
            block,
            black,
        }
    }

    fn group(
        &self,
        device: &wgpu::Device,
        source: &wgpu::TextureView,
        second: &wgpu::TextureView,
        depth: &wgpu::TextureView,
    ) -> wgpu::BindGroup {
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("bloom"),
            layout: &self.layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(source),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(second),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(depth),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::Sampler(&self.sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 4,
                    resource: self.block.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 5,
                    resource: wgpu::BindingResource::Sampler(&self.point),
                },
            ],
        })
    }

    /// The scene in `frame` (with its `depth`) bloomed in place: the six
    /// passes in one submission, each level's under its own timer row. With
    /// the `sheen` (ADR 0262) its layer is drawn before the composite into
    /// the quarter's second texture, and the composite is the sheen's.
    #[allow(clippy::too_many_arguments)]
    fn draw(
        &self,
        gpu: &super::Gpu,
        targets: &Targets,
        ask: Ask,
        frame: &wgpu::TextureView,
        spare: &wgpu::TextureView,
        depth: &wgpu::TextureView,
        emissive: Option<(&wgpu::TextureView, f32)>,
        sheen: Option<(
            &super::sheen::Passes,
            &super::sheen::View,
            super::sheen::Rows,
        )>,
    ) {
        let s = ask.settings;
        let terms = [
            ask.strength,
            s.threshold,
            if s.cockpit { 0.0 } else { ask.cockpit_depth },
            emissive.map_or(0.0, |(_, gain)| gain),
            ask.cockpit_depth,
            0.0,
            0.0,
            0.0,
        ];
        let mut bytes = [0_u8; BLOCK as usize];
        for (chunk, value) in bytes.chunks_exact_mut(4).zip(terms) {
            chunk.copy_from_slice(&value.to_le_bytes());
        }
        gpu.queue.write_buffer(&self.block, 0, &bytes);
        let d = &gpu.device;
        let [quarter, quarter_across] = &targets.quarter;
        let [eighth, eighth_across] = &targets.eighth;
        let fed = emissive.map_or(&self.black, |(view, _)| view);
        // Both horizontal blurs sample the same view. The intervening vertical
        // pass changes its texels, not the bindings. Keep the group frame-local.
        let across_group = self.group(d, quarter, &self.black, depth);
        let mut passes: Vec<(
            gpu_timer::Part,
            &wgpu::RenderPipeline,
            wgpu::BindGroup,
            &wgpu::TextureView,
            bool,
        )> = vec![
            (
                gpu_timer::Part::BloomBright,
                &self.bright,
                self.group(d, frame, fed, depth),
                quarter,
                false,
            ),
            (
                gpu_timer::Part::BloomQuarter,
                &self.across,
                across_group.clone(),
                quarter_across,
                false,
            ),
            (
                gpu_timer::Part::BloomQuarter,
                &self.down,
                self.group(d, quarter_across, &self.black, depth),
                quarter,
                false,
            ),
            (
                gpu_timer::Part::BloomEighth,
                &self.across,
                across_group,
                eighth_across,
                false,
            ),
            (
                gpu_timer::Part::BloomEighth,
                &self.down,
                self.group(d, eighth_across, &self.black, depth),
                eighth,
                false,
            ),
        ];
        if let Some((sheen, view, rows)) = sheen {
            // The layer and the composite kept to the ground where the fit
            // is 3 (sheen4), its rows then saying fit 1.
            let (layer_pipeline, composite_pipeline, rows) = sheen.pipelines_for(rows);
            let masked = rows[1][0] > 1.5;
            sheen.write(&gpu.queue, view, rows);
            // The layer at the quarter's size, in its second texture; or at
            // the scene's whole size where asked (`full`, a diagnostic).
            let layer = sheen
                .full
                .as_ref()
                .filter(|_| rows[4][2] > 0.5)
                .map_or(quarter_across, |(_, v)| v);
            passes.push((
                super::sheen::ROW,
                layer_pipeline,
                sheen.group(d, quarter, eighth, depth, frame, frame),
                layer,
                false,
            ));
            passes.push((
                gpu_timer::Part::BloomComposite,
                composite_pipeline,
                // The masked composite reads the scene's exact coverage, so
                // write to the other existing frame instead of sampling the target.
                sheen.group(
                    d,
                    quarter,
                    eighth,
                    depth,
                    layer,
                    if masked { frame } else { layer },
                ),
                if masked { spare } else { frame },
                !masked,
            ));
        } else {
            passes.push((
                gpu_timer::Part::BloomComposite,
                &self.composite,
                self.group(d, quarter, eighth, depth),
                frame,
                true,
            ));
        }
        let mut encoder = d.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("bloom"),
        });
        gpu.timer.open(&mut encoder, gpu_timer::Part::BloomBright);
        for (row, pipeline, group, view, keep) in &passes {
            gpu.timer.mark(&mut encoder, *row);
            let pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("bloom"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view,
                    depth_slice: None,
                    resolve_target: None,
                    // The composite blends over the scene; the levels are
                    // written whole.
                    ops: wgpu::Operations {
                        load: if *keep {
                            wgpu::LoadOp::Load
                        } else {
                            wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT)
                        },
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
            });
            let mut pass = crate::hardware::pass_census::Pass::new(pass, "bloom draw pass");
            pass.set_pipeline(pipeline);
            pass.set_bind_group(0, group, &[]);
            pass.draw(0..3, 0..1);
        }
        gpu.timer.close(&mut encoder);
        gpu.queue.submit([encoder.finish()]);
    }
}

impl Hardware {
    /// **Ask for this frame's scene bloomed** by `settings` (`None`: not),
    /// at its strength under the mission's `darkness` ([`darkness`]), a
    /// pixel nearer than `cockpit_depth` being the cockpit's: after
    /// `begin_frame`, which forgets the asking, and before the scene ends
    /// (`Device::finish_scene`) and before anything the effects' feed
    /// should catch is recorded. Nothing where no frame is begun.
    pub fn bloom_scene(&mut self, settings: Option<Settings>, darkness: f32, cockpit_depth: f32) {
        self.bloom.asked = settings.filter(|_| self.begun).map(|settings| Ask {
            settings,
            strength: settings.strength_at(darkness),
            cockpit_depth,
        });
    }

    /// **The emissive feed** (the glow lane's): `view` added to the bright
    /// pass from the next frame that blooms and draws no effects' glow,
    /// `None` to stop. Nothing feeds it yet: the glow lane's entry.
    #[allow(dead_code)]
    pub fn feed_bloom_emissive(&mut self, view: Option<wgpu::TextureView>) {
        self.bloom.emissive = view;
    }

    /// The frame about to begin has asked for nothing yet, and drawn no
    /// glow.
    pub(super) fn forget_bloom(&mut self) {
        self.bloom.asked = None;
        self.bloom.mode = EffectGlow::Off;
        self.bloom.glow_drawn = false;
        self.bloom.sheen_view = None;
    }

    /// **Whether this frame's effects feed the glow**: a begun frame that
    /// asked for bloom with the effects' gain above 0.
    pub(super) fn bloom_feeds_effects(&self) -> bool {
        self.begun
            && self
                .bloom
                .asked
                .is_some_and(|ask| ask.settings.effects > 0.0)
    }

    /// **What the draws recorded from here on give the glow**: a mark on
    /// the pass where it changes. Nothing unless the frame feeds it.
    pub(super) fn mark_glow(&mut self, glow: EffectGlow) {
        if !self.bloom_feeds_effects() || self.bloom.mode == glow {
            return;
        }
        self.bloom.mode = glow;
        self.pass.glow.push((self.pass.commands.len(), glow));
    }

    /// A pass begun again carries the glow in force over.
    pub(super) fn carry_glow(&mut self) {
        if self.bloom.mode != EffectGlow::Off {
            self.pass.glow.push((0, self.bloom.mode));
        }
    }

    /// **The pass's glowing draws drawn again into the glow** (bloom-2), at
    /// the end of the pass that recorded them, in `encoder`: the frame's
    /// first clears it. Tested against the scene's depth as it stands at
    /// the pass's end, the cockpit's and every later face's included, so a
    /// wall or the cockpit's frame hides a beam as it does in the frame:
    /// at a quarter of the scene's size (bloom-3, [`EFFECTS_SIZE_LEVER`]),
    /// the farthest of each texel's block of it (`farthest`), made here
    /// first; at the scene's size, the scene's own, nothing written there
    /// but what the effects themselves wrote. Each draw in its own pipeline
    /// (the glow is the frame's format), its viewport and scissor as the
    /// replay holds them, scaled to the glow's size, and its uniforms; the
    /// world and the rest are skipped. Nothing without a draw or plumes
    /// under a mark (bloom-3: a pass carries a run's mark over from the one
    /// before it; such a pass makes no quarter-size depth for nothing).
    pub(super) fn encode_glow(&mut self, encoder: &mut wgpu::CommandEncoder) {
        let marks = &self.pass.glow;
        if marks.is_empty()
            || !self
                .pass
                .commands
                .iter()
                .enumerate()
                .any(|(index, command)| {
                    matches!(
                        command,
                        Command::Draw { .. } | Command::Plumes(_) | Command::Resident(_)
                    ) && glow_at(marks, index) != EffectGlow::Off
                })
        {
            return;
        }
        let size = (self.width, self.height);
        let by = effects_by();
        if self.bloom.glow.now.as_ref().is_some_and(|g| g.by != by) {
            self.bloom.glow.clear();
        }
        let device = &self.gpu.device;
        if self.bloom.glow.take(
            "the effects' glow",
            size,
            &self.scale_dynamic.sizes,
            |size| Glow::new(device, size, by),
        ) {
            self.bloom.glow_drawn = false;
        }
        if self.bloom.passes.is_none() {
            self.bloom.passes = Some(Passes::new(&self.gpu.device));
        }
        let first = !self.bloom.glow_drawn;
        self.bloom.glow_drawn = true;
        let (Some(glow), Some(passes)) = (&self.bloom.glow.now, &self.bloom.passes) else {
            return;
        };
        if let Some(farthest) = &glow.depth {
            let group = passes.group(&self.gpu.device, &passes.black, &passes.black, &self.depth);
            let pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("bloom effects' glow, the farthest depth"),
                color_attachments: &[],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: farthest,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.0),
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
            });
            let mut pass = pass_census::Pass::new(pass, "bloom farthest pass");
            pass.set_pipeline(&passes.farthest);
            pass.set_bind_group(0, &group, &[]);
            pass.draw(0..3, 0..1);
        }
        let (drawn, depth) = (glow.drawn, glow.depth.as_ref().unwrap_or(&self.depth));
        let pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("bloom effects' glow"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &glow.view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: if first {
                        wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT)
                    } else {
                        wgpu::LoadOp::Load
                    },
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: depth,
                depth_ops: Some(wgpu::Operations {
                    load: wgpu::LoadOp::Load,
                    store: wgpu::StoreOp::Store,
                }),
                stencil_ops: None,
            }),
            timestamp_writes: None,
            occlusion_query_set: None,
        });
        let mut pass = pass_census::Pass::new(pass, "bloom encode_glow pass");
        let scissored = |scissor: &Option<[u32; 4]>| {
            scissor.and_then(|scissor| glow_scissor(scissor, size, drawn))
        };
        pass.set_vertex_buffer(0, self.vertex_buffer.slice(..));
        let marks = &self.pass.glow;
        let mut slot_in_force = 0;
        let mut visible = false;
        let mut casting = false;
        // Whether a plumes' draw has taken the vertex buffer and first group.
        let mut rebind = false;
        for (index, command) in self.pass.commands.iter().enumerate() {
            match command {
                Command::Shadow(mark) => {
                    casting = matches!(mark, super::shadow_map::Mark::Begin(_))
                        || (casting && !matches!(mark, super::shadow_map::Mark::End));
                }
                _ if casting => {}
                Command::Viewport {
                    rect,
                    scissor,
                    slot,
                } => {
                    let [x, y, w, h] = glow_rect(*rect, size, drawn);
                    pass.set_viewport(x, y, w, h, 0.0, 1.0);
                    let scissor = scissored(scissor);
                    visible = scissor.is_some();
                    if let Some([x, y, w, h]) = scissor {
                        pass.set_scissor_rect(x, y, w, h);
                    }
                    pass.set_bind_group(0, &self.pass_bind_group, &[slot * UNIFORM_SLOT as u32]);
                    slot_in_force = *slot;
                }
                Command::Uniform { slot } => {
                    pass.set_bind_group(0, &self.pass_bind_group, &[slot * UNIFORM_SLOT as u32]);
                    slot_in_force = *slot;
                }
                Command::Scissor { scissor } => {
                    let scissor = scissored(scissor);
                    visible = scissor.is_some();
                    if let Some([x, y, w, h]) = scissor {
                        pass.set_scissor_rect(x, y, w, h);
                    }
                }
                Command::Plumes(recorded)
                    if visible && glow_at(marks, index) != EffectGlow::Off =>
                {
                    self.encode_plumes(&mut pass, recorded);
                    rebind = true;
                }
                // **A remade Mech's own light** (ADR 0233,
                // `mech_glow`): its glass, or the whole of a hot Mech, by
                // the glow-only fragment.
                Command::Resident(recorded)
                    if visible && glow_at(marks, index) != EffectGlow::Off =>
                {
                    rebind |= self.encode_remade_glow(&mut pass, recorded);
                }
                Command::Draw {
                    key,
                    texture,
                    vertices,
                } => {
                    if !visible || glow_at(marks, index) == EffectGlow::Off {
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
                    }
                    let image = texture
                        .and_then(|index| {
                            self.stage_albedo.group(index).or_else(|| {
                                self.textures.get(index as usize).and_then(Option::as_ref)
                            })
                        })
                        .unwrap_or(&self.gpu.blank);
                    let (pipeline, image) = texture
                        .and_then(|index| self.stage_albedo.drawn(index, key))
                        .unwrap_or((pipeline, image));
                    pass.set_pipeline(pipeline);
                    pass.set_bind_group(1, image, &[]);
                    pass.draw(vertices.clone(), 0..1);
                }
                _ => {}
            }
        }
    }

    /// **The scene bloomed where it ends**, if the frame asked: what is
    /// recorded goes to its frame (and its glow), then the passes bloom the
    /// frame texture it stands in, in place, the effects' glow added where
    /// this frame drew it. At the scene's size, whichever set it was drawn
    /// in (`scene_scale`). Whether it ran.
    pub(super) fn bloom_finished_scene(&mut self) -> bool {
        let Some(ask) = self.bloom.asked.take() else {
            return false;
        };
        if !self.begun {
            return false;
        }
        // A pass holds its viewport's command alone until something is
        // drawn; a frame with nothing submitted still clears.
        if self.passes == 0 || self.pass.commands.len() > 1 {
            self.encode_pass();
        }
        let size = (self.width, self.height);
        if self.bloom.passes.is_none() {
            self.bloom.passes = Some(Passes::new(&self.gpu.device));
        }
        let device = &self.gpu.device;
        self.bloom.targets.take(
            "the bloom's targets",
            size,
            &self.scale_dynamic.sizes,
            |size| Targets::new(device, size),
        );
        let masked = self.mask_sheen_plants();
        let sheen = self.sheen_for_frame().map(|(settings, rains, view)| {
            let mut rows = super::sheen::rows(settings, rains, ask.cockpit_depth, ask.strength);
            if masked {
                rows[1][0] = 2.0;
            }
            (view, rows)
        });
        let (Some(passes), Some(targets)) = (&self.bloom.passes, &self.bloom.targets.now) else {
            return false;
        };
        let glow = self
            .bloom
            .glow
            .now
            .as_ref()
            .filter(|g| self.bloom.glow_drawn && g.size == size)
            .map(|g| (&g.view, ask.settings.effects));
        passes.draw(
            &self.gpu,
            targets,
            ask,
            &self.frames.views[self.frames.current],
            &self.frames.views[1 - self.frames.current],
            &self.depth,
            glow.or(self.bloom.emissive.as_ref().map(|view| (view, 1.0))),
            sheen
                .as_ref()
                .and_then(|(view, rows)| Some((self.bloom.sheen.as_ref()?, view, *rows))),
        );
        if masked {
            self.frames.current = 1 - self.frames.current;
        }
        self.passes += 1;
        true
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::{
        DEFAULT_DAY, DEFAULT_EFFECTS, DEFAULT_NIGHT, DEFAULT_THRESHOLD, MOST, SOURCE, Settings,
        Strength, darkness, effects_by_of, fires_of, glow_at, glow_rect, glow_scissor,
        glowing_plumes, glows, light_of, part, settings_of, word_of,
    };
    use mercs_render::device::{EffectGlow, Plume, PlumeKind};
    use mercs_render::math::Vec3;
    use mercs_render::scene_light::{FixedLight, SceneLight};

    const UNSET: [Option<&str>; 3] = [None, None, None];

    /// The simulation's ticks a second.
    const TPS: f32 = crate::scene::TICKS_PER_SECOND;

    /// Off unless a strength above 0 or `auto` is given; the threshold, the
    /// cockpit, the day's and night's strengths and the effects' gain as
    /// said, or their defaults.
    #[test]
    fn the_levers_read_off_unless_a_strength_is_given() {
        // **The Options row** (the owner, checklist 3): on gives `auto`
        // where the lever is unset; the lever wins, `off` included; a run
        // under no settings draws none.
        assert_eq!(word_of(None, Some(true)).as_deref(), Some("auto"));
        assert_eq!(word_of(None, Some(false)), None);
        assert_eq!(word_of(None, None), None);
        assert_eq!(
            word_of(Some("off".into()), Some(true)).as_deref(),
            Some("off")
        );
        assert_eq!(word_of(Some("3".into()), Some(false)).as_deref(), Some("3"));
        for off in [
            None,
            Some(""),
            Some("0"),
            Some("off"),
            Some("-1"),
            Some("NaN"),
            Some("x"),
        ] {
            assert_eq!(
                settings_of(
                    off,
                    Some("0.5"),
                    Some("on"),
                    [Some("3"), Some("4"), Some("1")]
                ),
                None,
                "{off:?}"
            );
        }
        assert_eq!(
            settings_of(Some(" 1 "), None, None, UNSET),
            Some(Settings {
                strength: Strength::Fixed(1.0),
                threshold: DEFAULT_THRESHOLD,
                cockpit: false,
                effects: DEFAULT_EFFECTS,
            })
        );
        let s = settings_of(Some("0.5"), Some("0.6"), Some("ON"), UNSET).expect("on");
        assert_eq!(
            (s.strength, s.threshold, s.cockpit),
            (Strength::Fixed(0.5), 0.6, true)
        );
        let s = settings_of(Some("100"), Some("3"), Some("off"), UNSET).expect("on");
        assert_eq!(
            (s.strength, s.threshold, s.cockpit),
            (Strength::Fixed(MOST), 0.99, false)
        );
        let s = settings_of(Some("2"), Some("bright"), Some("maybe"), UNSET).expect("on");
        assert_eq!((s.threshold, s.cockpit), (DEFAULT_THRESHOLD, false));
        for auto in ["auto", " AUTO ", "on", "adaptive"] {
            let s = settings_of(Some(auto), None, None, UNSET).expect("auto");
            assert_eq!(
                s.strength,
                Strength::Adaptive {
                    day: DEFAULT_DAY,
                    night: DEFAULT_NIGHT
                },
                "{auto}"
            );
        }
        let s = settings_of(
            Some("auto"),
            None,
            None,
            [Some("1.5"), Some("20"), Some("off")],
        )
        .expect("auto");
        assert_eq!(
            (s.strength, s.effects),
            (
                Strength::Adaptive {
                    day: 1.5,
                    night: MOST
                },
                0.0
            )
        );
        let s = settings_of(
            Some("auto"),
            None,
            None,
            [Some("-1"), Some("x"), Some("0.5")],
        )
        .expect("auto");
        assert_eq!(
            (s.strength, s.effects),
            (
                Strength::Adaptive {
                    day: DEFAULT_DAY,
                    night: DEFAULT_NIGHT
                },
                0.5
            )
        );
        let s = settings_of(Some("4"), None, None, [None, None, Some("0")]).expect("on");
        assert!(s.effects == 0.0);
    }

    /// A shipped record's light, as `environment::lighting_for` makes it:
    /// colours out of 255, the two lights' directions.
    fn record(ambient: [f32; 3], key: [f32; 3], fill: [f32; 3]) -> SceneLight {
        let s = std::f32::consts::FRAC_1_SQRT_2;
        let light = |colour: [f32; 3], y: f32| FixedLight {
            colour: colour.map(|c| c / 255.0),
            vector: Vec3::new(-s, y * s, 0.0),
            point: false,
        };
        SceneLight {
            ambient: ambient.map(|c| c / 255.0),
            lights: [light(key, -1.0), light(fill, 1.0)],
        }
    }

    /// **The light term per scene**: bet1 (day) a full day's, the strength
    /// the day's; bet2 (night) a full night's, the night's; lut3's red dusk
    /// between; no authored light a day's. The fixed strength whatever the
    /// light.
    #[test]
    fn the_strength_follows_the_missions_light() {
        let bet1 = record([30.0, 30.0, 35.0], [255.0, 255.0, 200.0], [155.0; 3]);
        let bet2 = record([0.0, 0.0, 10.0], [20.0, 20.0, 55.0], [55.0; 3]);
        // lut3: amb=15,10,5 wa=200,200,200,D,-1,-1,0 wb=40,0,0,D,1,1,0
        // (its fog 40,5,0: a red dusk).
        let lut3 = record([15.0, 10.0, 5.0], [200.0; 3], [40.0, 0.0, 0.0]);
        let light = |scene| light_of(Some(scene)).expect("lit");
        assert!((light(bet1) - 1.245).abs() < 0.01, "{}", light(bet1));
        assert!((light(bet2) - 0.218).abs() < 0.01, "{}", light(bet2));
        let auto = settings_of(Some("auto"), None, None, UNSET).expect("auto");
        let at = |scene| auto.strength_at(darkness(Some(light(scene))));
        assert_eq!(darkness(Some(light(bet1))), 0.0);
        assert_eq!(at(bet1), DEFAULT_DAY);
        assert_eq!(darkness(Some(light(bet2))), 1.0);
        assert_eq!(at(bet2), DEFAULT_NIGHT);
        let dusk = darkness(Some(light(lut3)));
        assert!(dusk > 0.2 && dusk < 0.8, "{dusk}");
        assert!(at(lut3) > DEFAULT_DAY && at(lut3) < DEFAULT_NIGHT);
        assert_eq!(darkness(None), 0.0);
        assert_eq!(darkness(Some(0.0)), 1.0);
        assert_eq!(light_of(None), None);
        let fixed = settings_of(Some("3"), None, None, UNSET).expect("on");
        assert_eq!(fixed.strength_at(0.0), 3.0);
        assert_eq!(fixed.strength_at(1.0), 3.0);
    }

    /// What gives light: the beams, bolts, sparks, flames and explosions;
    /// not smoke, dust, marks or water, nor a round's dust kick. The sears
    /// lead.
    #[test]
    fn the_plumes_that_give_light() {
        let plume = |kind, height| Plume {
            base: [0.0; 3],
            width: 1.0,
            height,
            kind,
            seed: 0,
        };
        for kind in [
            PlumeKind::Beam([255, 0, 0]),
            PlumeKind::Bolt { ppc: true },
            PlumeKind::Globe,
            PlumeKind::Streak {
                bearing: 0,
                climb: 0,
            },
            PlumeKind::Explosion {
                electric: false,
                sparks_only: false,
                again: 0,
            },
        ] {
            assert!(glows(&plume(kind, 1.0), false), "{kind:?}");
        }
        assert!(
            !glows(&plume(PlumeKind::Fire, 1.0), false),
            "a fire, unasked"
        );
        assert!(glows(&plume(PlumeKind::Fire, 1.0), true), "a fire, asked");
        // On wherever the bloom is unless turned off (bloom-3).
        assert!(fires_of(None) && fires_of(Some(" ON ")) && fires_of(Some("1")));
        assert!(fires_of(Some("x")));
        assert!(!fires_of(Some(" OFF ")) && !fires_of(Some("0")));
        for kind in [
            PlumeKind::Smoke,
            PlumeKind::Puff([1, 2, 3]),
            PlumeKind::Dust([1, 2, 3], 0),
            PlumeKind::Mark([0, 0]),
            PlumeKind::Splash,
        ] {
            assert!(!glows(&plume(kind, 1.0), true), "{kind:?}");
        }
        assert!(
            glows(&plume(PlumeKind::Hit([255, 0, 0]), 10.0), false),
            "a burn"
        );
        assert!(
            !glows(&plume(PlumeKind::Hit([90, 80, 70]), 0.0), true),
            "a round's dust"
        );
        let drawn = [
            plume(PlumeKind::Puff([1, 2, 3]), 1.0),
            plume(PlumeKind::Beam([255, 0, 0]), 1.0),
            plume(PlumeKind::Sear, 1.0),
            plume(PlumeKind::Fire, 1.0),
        ];
        assert_eq!(glowing_plumes(&drawn, false, 0, TPS).len(), 2);
        // An explosion from its tick to three seconds on; its sparks always.
        let blast = |electric, sparks_only| Plume {
            seed: 1000,
            ..plume(
                PlumeKind::Explosion {
                    electric,
                    sparks_only,
                    again: 0,
                },
                1.0,
            )
        };
        let three = 1000 + (3.0 * TPS) as i32;
        for (tick, burns) in [
            (999, false),
            (1000, true),
            (three, true),
            (three + 1, false),
        ] {
            assert_eq!(
                glowing_plumes(&[blast(false, false)], false, tick, TPS).len(),
                usize::from(burns),
                "{tick}"
            );
            assert_eq!(
                glowing_plumes(&[blast(true, true)], false, tick, TPS).len(),
                1
            );
            // The same explosion with a struck surface's normal in its seed's
            // top byte (ADR 0239) burns over the same ticks.
            if crate::hardware::plumes::impact_normal_on() {
                let turned = Plume {
                    seed: 1000 | 0xA5 << 24,
                    ..blast(false, false)
                };
                assert_eq!(
                    glowing_plumes(&[turned], false, tick, TPS).len(),
                    usize::from(burns),
                    "turned, {tick}"
                );
            }
        }
        let kinds: Vec<PlumeKind> = glowing_plumes(&drawn, true, 0, TPS)
            .iter()
            .map(|p| p.kind)
            .collect();
        assert_eq!(
            kinds,
            [
                PlumeKind::Sear,
                PlumeKind::Beam([255, 0, 0]),
                PlumeKind::Fire
            ]
        );
    }

    /// The glow in force at a command: none before the first mark, the last
    /// mark at or before it after.
    #[test]
    fn the_glow_in_force_is_the_last_mark() {
        let marks = [
            (2, EffectGlow::Only),
            (2, EffectGlow::Also),
            (5, EffectGlow::Off),
        ];
        let at: Vec<EffectGlow> = (0..7).map(|i| glow_at(&marks, i)).collect();
        assert_eq!(
            at,
            [
                EffectGlow::Off,
                EffectGlow::Off,
                EffectGlow::Also,
                EffectGlow::Also,
                EffectGlow::Also,
                EffectGlow::Off,
                EffectGlow::Off
            ]
        );
        assert_eq!(glow_at(&[], 3), EffectGlow::Off);
    }

    /// **The glow's size** (bloom-3): a quarter unless `full`; a viewport
    /// and a scissor at the scene's size laid on the glow's, the whole
    /// scene onto the whole glow whatever its size's remainder, a scissor
    /// widened to every texel it touches, and at the scene's size as they
    /// are.
    #[test]
    fn the_glow_is_drawn_at_a_quarter_unless_full() {
        assert_eq!(effects_by_of(None), 4);
        assert_eq!(effects_by_of(Some("quarter")), 4);
        assert_eq!(effects_by_of(Some(" FULL ")), 1);
        assert_eq!(effects_by_of(Some("1")), 1);
        let size = (1918, 1081);
        let drawn = part(size, 4);
        assert_eq!(drawn, (479, 270));
        let [x, y, w, h] = glow_rect([0.0, 0.0, 1918.0, 1081.0], size, drawn);
        assert_eq!((x, y), (0.0, 0.0));
        assert!((w - 479.0).abs() < 1e-3 && w <= 479.0, "{w}");
        assert!((h - 270.0).abs() < 1e-3 && h <= 270.0, "{h}");
        assert_eq!(
            glow_scissor([0, 0, 1918, 1081], size, drawn),
            Some([0, 0, 479, 270])
        );
        assert_eq!(
            glow_scissor([5, 9, 2, 1], (1920, 1080), (480, 270)),
            Some([1, 2, 1, 1])
        );
        assert_eq!(glow_scissor([5, 9, 0, 4], (1920, 1080), (480, 270)), None);
        assert_eq!(
            glow_rect([10.0, 20.0, 300.0, 200.0], (1920, 1080), (1920, 1080)),
            [10.0, 20.0, 300.0, 200.0]
        );
        assert_eq!(
            glow_scissor([10, 20, 300, 200], (1920, 1080), (1920, 1080)),
            Some([10, 20, 300, 200])
        );
    }

    /// **A GPU test that hangs is aborted** after two minutes rather than
    /// left holding the GPU (`hardware::world`'s tests).
    struct Watchdog(std::sync::mpsc::Sender<()>);

    impl Drop for Watchdog {
        fn drop(&mut self) {
            let _ = self.0.send(());
        }
    }

    fn watchdog(test: &'static str) -> Watchdog {
        const LIMIT: std::time::Duration = std::time::Duration::from_secs(120);
        let (done, wait) = std::sync::mpsc::channel::<()>();
        std::thread::spawn(move || {
            if let Err(std::sync::mpsc::RecvTimeoutError::Timeout) = wait.recv_timeout(LIMIT) {
                eprintln!("{test}: no result in 120 s; aborting");
                std::process::abort();
            }
        });
        Watchdog(done)
    }

    /// **On a device**: a frame that does not ask is its scene to the byte;
    /// one that asks with the scene under the threshold is too (the screen
    /// blend of nothing); one over it is brighter everywhere, its alpha
    /// kept; one whose every pixel is the cockpit's gives no light unless
    /// the cockpit is let give it, and then the same as the world's. Needs
    /// an adapter, so ignored by default.
    #[test]
    #[ignore = "needs a GPU or a fallback adapter"]
    fn bloom_lights_only_what_passes_and_unasked_is_the_scene() {
        use crate::hardware::Hardware;
        use mercs_render::device::Device;
        let _watch = watchdog("the bloom's GPU test");
        let grey = [160, 160, 160, 255];
        let mut device = Hardware::headless(64, 32).expect("an adapter");
        let mut frame = |ask: Option<Settings>, cockpit_depth: f32| {
            assert_eq!(device.begin_frame(grey), Ok(true));
            device.bloom_scene(ask, 0.0, cockpit_depth);
            // A run marked for the effects' glow with nothing in it (where
            // the frame feeds it): the glow's quarter-size depth made and
            // the glow drawn, empty.
            device.glow_effects(EffectGlow::Only);
            device.glow_effects(EffectGlow::Off);
            assert_eq!(device.finish_scene(), None);
            device.present().expect("presented");
            device.read_back().expect("a read-back").colour
        };
        let on = |threshold| Settings {
            strength: Strength::Fixed(1.0),
            threshold,
            cockpit: false,
            effects: 0.0,
        };
        assert!(frame(None, 0.01).iter().all(|t| *t == grey), "unasked");
        assert!(
            frame(Some(on(0.9)), 0.01).iter().all(|t| *t == grey),
            "under the threshold"
        );
        let lit = frame(Some(on(0.3)), 0.01);
        assert!(
            lit.iter().all(|t| t[0] > grey[0] && t[3] == 255),
            "over it: {:?}",
            lit[0]
        );
        // The depth cleared to 1, nearer than 2: every pixel the cockpit's.
        assert!(
            frame(Some(on(0.3)), 2.0).iter().all(|t| *t == grey),
            "the cockpit gives none"
        );
        let cockpit = Settings {
            cockpit: true,
            ..on(0.3)
        };
        assert_eq!(frame(Some(cockpit), 2.0), lit, "the cockpit let give light");
        // The effects fed (bloom-3: a quarter-size glow and its farthest
        // depth): an empty glow adds nothing.
        let fed = |threshold| Settings {
            effects: 1.0,
            ..on(threshold)
        };
        assert!(
            frame(Some(fed(0.9)), 0.01).iter().all(|t| *t == grey),
            "an empty glow"
        );
        assert_eq!(frame(Some(fed(0.3)), 0.01), lit, "an empty glow over it");
    }

    /// The shader is valid WGSL, with no device, and has the entries its
    /// pipelines name.
    pub(crate) fn the_bloom_shader_validates() {
        let module = wgpu::naga::front::wgsl::parse_str(SOURCE).expect("bloom.wgsl parses");
        wgpu::naga::valid::Validator::new(
            wgpu::naga::valid::ValidationFlags::all(),
            wgpu::naga::valid::Capabilities::all(),
        )
        .validate(&module)
        .expect("bloom.wgsl validates");
        let entries: Vec<&str> = module
            .entry_points
            .iter()
            .map(|e| e.name.as_str())
            .collect();
        for entry in [
            "fullscreen",
            "bright",
            "across",
            "down",
            "composite",
            "farthest",
        ] {
            assert!(entries.contains(&entry), "{entry} missing");
        }
    }
}
