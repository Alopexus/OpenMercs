//! **This machine's graphics settings**: the Options page's Graphics tab,
//! kept in `graphics.json` beside the saves as `controls.json` is
//! (`pad_bindings`), not in a career, because they describe the machine and
//! not the campaign.
//!
//! **A lever wins.** Each setting has the `MERCS_` lever it replaces, which
//! still overrides it for as long as it is set, and the page names it on the
//! row: `MERCS_RENDERER`, `MERCS_WORLD_RENDERER`, `MERCS_RESOLUTION`,
//! `MERCS_FULLSCREEN`, `MERCS_VSYNC`, `MERCS_TEXTURE_FILTER`,
//! `MERCS_TEXTURE_MIPS`, `MERCS_REMAKE_TEXTURES`; and the
//! cockpit's and the Enhanced HUD's (E8, the owner's choice of home,
//! 2026-09-30): `MERCS_DASH_MODEL`, `MERCS_COCKPIT_BOB`,
//! `MERCS_COCKPIT_MODE`, `MERCS_REDUCE_FLASHING`; and the headset's status
//! HUD's (N06, `vr_hud_place`): `MERCS_VR_HUD_DISTANCE`, `MERCS_VR_HUD_SIZE`,
//! and its hiding on a glance at the dash (N15), `MERCS_VR_HUD_DASH`, and its
//! layout (N20), `MERCS_VR_HUD_LAYOUT`, and Classic's HUD in a headset (B9),
//! `MERCS_VR_CLASSIC_HUD`; and the horizon's fog band (N17,
//! `sky_remade::band`): `MERCS_HORIZON_FOG`; and the particles'
//! resolution (ADR 0145, `hardware::plumes_dynamic`): `MERCS_PLUMES_HALF`;
//! and the field of view (ADR 0153): `MERCS_FIELD_OF_VIEW`; and the render
//! scale and its scale-up's filter (ADR 0186, `hardware::scene_scale`):
//! `MERCS_RENDER_SCALE`, `MERCS_UPSCALING`; and a flight's anti-aliasing
//! (ADR 0187, `hardware::smaa`): `MERCS_ANTI_ALIASING`; and the cockpit
//! displays' refresh (ADR 0188, `cockpit_instruments::Refresh`):
//! `MERCS_DISPLAY_REFRESH`; and the motion telemetry (ADR 0202,
//! `telemetry`), a machine's output kept here beside them:
//! `MERCS_TELEMETRY`.
//! The HUD's elements have no lever.
//!
//! **When each takes effect.** The resolution and the window at once, through
//! a change the shell's loop takes ([`take_window_change`]); the Mech textures
//! and the world renderer from the next flight; the renderer, the texture
//! filter, the mips and vertical sync
//! when the game next starts, since they are fixed when the device is brought
//! up.
//!
//! **Only an interactive start reads the file** ([`activate`]): a self-test
//! or a review draws what its levers say, whatever the player's machine is
//! set to.

use std::path::PathBuf;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};

/// The frame sizes the page steps through, smallest first.
pub const RESOLUTIONS: [(u32, u32); 10] = [
    (960, 600),
    (1280, 720),
    (1280, 800),
    (1600, 900),
    (1600, 1000),
    (1920, 1080),
    (1920, 1200),
    (2560, 1440),
    (2560, 1600),
    (3840, 2160),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Renderer {
    Hardware,
    Software,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Filter {
    Linear,
    Nearest,
}

/// **What draws the mission world** under the hardware device (ADR 0045):
/// the recovered stage on the CPU, every face transformed, clipped and
/// fanned each frame, or the world held on the GPU and drawn about the eye
/// (`crate::resident_world`), which reproduces the stage's look under both
/// presets. The software renderer always draws through the stage.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum WorldRenderer {
    Cpu,
    Gpu,
}

/// **Whether the images carry reduced levels** under the linear filter
/// (`hardware::image_look`, ADR 0045 section 8): on by default (the owner's
/// answer 1 of wave 2), the lever `MERCS_TEXTURE_MIPS` over it. The nearest
/// fetch, Classic's, takes none whatever this says.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TextureMips {
    On,
    Off,
}

impl TextureMips {
    /// The lever's word for it.
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::On => "on",
            Self::Off => "off",
        }
    }
}

/// The remade Mechs' maps in a mission: 1024² or the package's own 2048²
/// (ADR 0043, section 12).
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MechTextures {
    Standard,
    Full,
}

/// What the dash's side displays turn: each Mech's archive model (E5), or
/// its silhouettes, the front over the rear (the owner: both look good
/// there, the player's choice).
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DashModel {
    Model,
    Silhouettes,
}

/// **The particles' resolution** (ADR 0145, `hardware::plumes_dynamic`):
/// the plumes of smoke and fire drawn at full resolution, at half, or at
/// half only while the GPU cannot hold the display's rate and the plumes
/// are heavy. Dynamic by default (the owner, 2026-11-04); a file from before
/// the row takes it. `MERCS_PLUMES_HALF` (`off`, `on`, `dynamic`) over it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ParticleResolution {
    Full,
    Half,
    #[default]
    Dynamic,
}

impl ParticleResolution {
    /// The device's word for it.
    #[must_use]
    pub const fn resolution(self) -> crate::hardware::plumes_dynamic::Resolution {
        use crate::hardware::plumes_dynamic::Resolution;
        match self {
            Self::Full => Resolution::Full,
            Self::Half => Resolution::Half,
            Self::Dynamic => Resolution::Dynamic,
        }
    }
}

/// **How a scene drawn below the window's size is scaled up to it** (ADR
/// 0186, `hardware::scene_scale::Filter`): the linear filter, or FSR,
/// AMD's FidelityFX Super Resolution 1.0, which wins back edges and fine
/// detail the linear filter blurs. FSR by default (the owner, 2026-11-10,
/// from the stills). `MERCS_UPSCALING` (`linear`, `fsr`) over it. Nothing
/// at 100 percent, where no scene is scaled.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Upscaling {
    Linear,
    #[default]
    Fsr,
}

impl Upscaling {
    /// The device's word for it.
    #[must_use]
    pub const fn filter(self) -> crate::hardware::scene_scale::Filter {
        use crate::hardware::scene_scale::Filter;
        match self {
            Self::Linear => Filter::Linear,
            Self::Fsr => Filter::Fsr,
        }
    }
}

/// **A flight's anti-aliasing** (ADR 0187, `hardware::smaa`): none, or
/// SMAA, which smooths the staircases along the scene's edges after it is
/// drawn and before it is scaled up. SMAA by default for a game played
/// (the owner, 2026-11-10: "Yes, lets have it on by default"), under
/// either look and in a headset. `MERCS_ANTI_ALIASING` (`off`, `smaa`)
/// over it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AntiAliasing {
    Off,
    #[default]
    Smaa,
}

/// **How often the cockpit's displays are drawn again** (ADR 0188,
/// `cockpit_instruments::Refresh`): the dash's radar, its pages and its
/// models, on the simulation's clock. 60 Hz by default, which a display
/// that refreshes at 60 would not better; a faster flight then draws them
/// on every second or third frame. Not the HUD, the lamps or the gauges.
/// `MERCS_DISPLAY_REFRESH` (`20`, `30`, `60`, `frame`) over it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DisplayRefresh {
    Hz20,
    Hz30,
    #[default]
    Hz60,
    /// Every frame, as before the row: what a self-test draws.
    Frame,
}

impl DisplayRefresh {
    /// **The ticks between two refreshes** on a clock of `ticks_a_second`,
    /// rounded: 3, 6 and 9 at the simulation's 181; nothing for every
    /// frame.
    #[must_use]
    pub fn ticks(self, ticks_a_second: f32) -> i32 {
        let hz = match self {
            Self::Hz20 => 20.0,
            Self::Hz30 => 30.0,
            Self::Hz60 => 60.0,
            Self::Frame => return 0,
        };
        (ticks_a_second / hz).round().max(1.0) as i32
    }
}

/// **The world's textures** (ADR 0189): the archive's own, or the remade
/// maps (ADR 0047). `Auto`, the default, is the remade ones where the
/// shipped maps are beside the executable (a package's
/// `texture-cache-bc7`) and the originals otherwise, so nobody waits
/// through a bake they did not ask for (the owner, 2026-11-11). `Remade`
/// by name bakes them where there are none. `MERCS_TEXTURES` over it. From
/// the next flight.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum WorldTextures {
    #[default]
    Auto,
    Original,
    Remade,
}

impl WorldTextures {
    /// **Whether the remade maps are drawn**, `shipped` saying whether the
    /// shipped maps were found.
    #[must_use]
    pub const fn remade(self, shipped: bool) -> bool {
        match self {
            Self::Auto => shipped,
            Self::Original => false,
            Self::Remade => true,
        }
    }
}

/// **The sun's shadows under Enhanced** (ADR 0189): none, the map kept to
/// the near ground ([`NEAR_SHADOW_CASCADES`] cascades out to
/// [`NEAR_SHADOW_METRES`]), or the whole of it. `MERCS_SHADOWS=off` and
/// the map's own levers over it. Off from the next flight; near and full
/// when the game next starts, since the map's layers are made with the
/// device. Classic's look keeps the original's draped shadows whatever
/// this says.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Shadows {
    Off,
    Near,
    #[default]
    Full,
}

/// The near shadows' cascades (the whole map's are three).
pub const NEAR_SHADOW_CASCADES: u32 = 2;
/// How far the near shadows reach, metres (the whole map's reach 800).
pub const NEAR_SHADOW_METRES: u32 = 400;

/// **A blast's own shadows under Enhanced** (ADR 0190): the strongest
/// explosion or fire near the eye casts shadows from its centre, into a
/// cube beside the sun's map. Off or on (the owner, 2026-11-11: the cube
/// read by one comparison, the row's SIMPLE, looked the same as the whole
/// and saved 0.09 ms of the 0.80 the cube costs the GTX 960's heavy fight,
/// so it went; a file naming `simple` or `full` reads as on).
/// `MERCS_BLAST_SHADOWS` over it. From the next flight. There is no cube
/// without the sun's map, so Classic's look and [`Shadows::Off`] have none
/// whatever this says.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum BlastShadows {
    Off,
    #[default]
    #[serde(alias = "full", alias = "simple")]
    On,
}

impl BlastShadows {
    /// The row's word for its lever, none where it leaves the lever's own
    /// default (on).
    #[must_use]
    pub const fn word(self) -> Option<&'static str> {
        match self {
            Self::Off => Some("off"),
            Self::On => None,
        }
    }

    /// What a lever's word asks for: `off` (and `0`, `no`, `false`), and on
    /// for anything else or nothing.
    #[must_use]
    pub fn of(word: Option<&str>) -> Self {
        match word.map(|w| w.trim().to_ascii_lowercase()).as_deref() {
            Some("off" | "0" | "no" | "false") => Self::Off,
            _ => Self::On,
        }
    }
}

/// The blast's shadows' lever: `off` or `on`.
pub const BLAST_SHADOWS_LEVER: &str = "MERCS_BLAST_SHADOWS";

/// **The blast's shadows a flight draws**: the lever's word where it is
/// set, else the row's for a run that plays under settings, else on.
/// Read once a mission, where it is built.
#[must_use]
pub fn blast_shadows() -> BlastShadows {
    BlastShadows::of(word(BLAST_SHADOWS_LEVER).as_deref())
}

/// **How far the remade cockpit's own lights reach** (ADR 0190): each lit
/// face and lamp of the dash lights the interior out to where it adds a
/// level of the dark paint, and every fragment inside that reach pays for
/// it. A shorter reach fades each light out sooner: seven tenths of the
/// whole, or half (`hardware::interior::reach_share_of`, which reads the
/// lever's word). `MERCS_COCKPIT_LIGHT_REACH` over it. From the next
/// flight.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CockpitLights {
    Shortest,
    Shorter,
    #[default]
    Full,
}

impl CockpitLights {
    /// The row's word for its lever, none where it leaves the lever's own
    /// default (the whole).
    #[must_use]
    pub const fn word(self) -> Option<&'static str> {
        match self {
            Self::Shortest => Some("shortest"),
            Self::Shorter => Some("shorter"),
            Self::Full => None,
        }
    }
}

/// The cockpit lights' reach's lever: `shortest`, `shorter`, `full`, or the
/// share of the whole reach as a number from 0.25 to 1.
pub const COCKPIT_LIGHT_REACH_LEVER: &str = "MERCS_COCKPIT_LIGHT_REACH";

/// **The remade world textures' size** (ADR 0191): each map's side, 2048,
/// 1024 or 512. Memory and not speed: a map at 1024 takes a quarter of the
/// video memory and one at 512 a sixteenth, and both read from a lower
/// level of the 2048 map the game ships, so nothing is baked for them.
/// Outside the quality levels, as the render scale is: a level suggests
/// one ([`Quality::texture_size`]). `MERCS_TEXTURES_SIZE` over it. From
/// the next flight.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub enum TextureSize {
    #[serde(rename = "512")]
    S512,
    #[serde(rename = "1024")]
    S1024,
    #[default]
    #[serde(rename = "2048")]
    S2048,
}

impl TextureSize {
    /// A map's side, texels.
    #[must_use]
    pub const fn side(self) -> u32 {
        match self {
            Self::S512 => 512,
            Self::S1024 => 1024,
            Self::S2048 => 2048,
        }
    }

    /// The row's word for its lever, none where it leaves the lever's own
    /// default (2048).
    #[must_use]
    pub const fn word(self) -> Option<&'static str> {
        match self {
            Self::S512 => Some("512"),
            Self::S1024 => Some("1024"),
            Self::S2048 => None,
        }
    }
}

/// The remade world textures' size's lever (`resident_world::textures`).
pub const TEXTURE_SIZE_LEVER: &str = "MERCS_TEXTURES_SIZE";

/// **A quality level** (ADR 0189, `docs/QUALITY_PRESETS_PROPOSAL.md`): one
/// choice that sets the rows a slower machine trades for its frames. High
/// is a fresh install's. The render scale and the remade textures' size
/// stand outside the levels; a level only suggests one of each
/// ([`Quality::render_scale`], [`Quality::texture_size`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Quality {
    Low,
    Medium,
    High,
    Max,
}

impl Quality {
    /// Every level, least first.
    pub const ALL: [Self; 4] = [Self::Low, Self::Medium, Self::High, Self::Max];

    /// The level a word names, as the lever and the launcher write it.
    #[must_use]
    pub fn from_word(word: &str) -> Option<Self> {
        match word.trim().to_ascii_lowercase().as_str() {
            "low" => Some(Self::Low),
            "medium" | "med" => Some(Self::Medium),
            "high" => Some(Self::High),
            "max" | "maximum" => Some(Self::Max),
            _ => None,
        }
    }

    /// The render scale the level suggests, percent: what choosing it sets
    /// the slider to, which the player may then move. **On macOS a step
    /// lower** (the owner, 2026-11-30: the Mac's defaults "mostly high
    /// settings, with the render scale at 1920x1200, FSR enabled"): High's
    /// 75 is 1920x1200 of the M2's 2560x1600 panel (the frame kept to the
    /// panel's pixels, `crate::panel`), and Low's and Medium's stand below
    /// it; Max draws the whole frame everywhere.
    #[must_use]
    pub const fn render_scale(self) -> u8 {
        if cfg!(target_os = "macos") {
            match self {
                Self::Low => 60,
                Self::Medium => 67,
                Self::High => 75,
                Self::Max => 100,
            }
        } else {
            match self {
                Self::Low => 67,
                Self::Medium => 80,
                Self::High | Self::Max => 100,
            }
        }
    }

    /// **The remade textures' size the level suggests**: what choosing it
    /// sets the row to, which the player may then move. Low's is 512 (the
    /// owner, 2026-11-11, at the GTX 960's desk: "trying low with our
    /// remade textures at 512 by default maybe? That would still look a
    /// lot better than the original textures"): 42 MiB of maps at the
    /// most where 2048 takes 672, read from the shipped maps' third level.
    #[must_use]
    pub const fn texture_size(self) -> TextureSize {
        match self {
            Self::Low => TextureSize::S512,
            Self::Medium | Self::High | Self::Max => TextureSize::S2048,
        }
    }

    /// **The foliage's distance the level suggests**, percent of the reach
    /// it was first built with (ADR 0209, section 2): what choosing the
    /// level sets the row to, which the player may then move. Low and
    /// Medium keep the reach they had, 30 and 75. High and Max stand the
    /// plants farther, so that one enters too small to be seen growing
    /// (the owner, checklist 29: "Foliage visibly 'grows/expands' as the
    /// player gets close to it"; and of its cost on the GTX 960, 2.4 ms a
    /// frame at 150 and 4.8 at 200 on out1scn1: "we'll keep the existing
    /// setting for low and medium quality presets and the farther reach
    /// can be a high & max preset default, perhaps with a slider"). High
    /// takes the nearer of the two steps because it is a fresh install's
    /// level.
    #[must_use]
    pub const fn foliage_distance(self) -> u16 {
        match self {
            Self::Low => 30,
            Self::Medium => 75,
            Self::High => 150,
            Self::Max => 200,
        }
    }

    /// The level's rows. **Low keeps the remade textures** where their
    /// shipped maps are found, as every level does (the owner's suggestion
    /// above; the proposal had the original's): on the GTX 960 at Low they
    /// cost 0.81 ms of the city's cockpit frame and 1.32 ms of the heavy
    /// fight's, which stays at 14.6 ms, and their size costs no time.
    /// **And so Low keeps the window glass**: a facade without it is
    /// another texture, which the shipped maps do not hold, so with the
    /// glass off a city's sixteen facades were made at its first load; the
    /// glass itself costs the 960 0.15 ms at the whole window. **A blast's
    /// own shadows from High up** (the owner, 2026-11-13, checklist 18):
    /// in bet2's tree-filled night city the blast's cube draws the trees
    /// too and costs the 960 2.84 ms of GPU and about 2.7 of CPU, against
    /// 0.80 ms on open ground.
    #[must_use]
    pub const fn rows(self) -> QualityRows {
        match self {
            Self::Low => QualityRows {
                display_refresh: DisplayRefresh::Hz20,
                world_textures: LEVEL_TEXTURES,
                ground_detail: false,
                shadows: Shadows::Off,
                window_glass: true,
                blast_shadows: BlastShadows::Off,
                cockpit_lights: CockpitLights::Shortest,
            },
            Self::Medium => QualityRows {
                display_refresh: DisplayRefresh::Hz30,
                world_textures: LEVEL_TEXTURES,
                ground_detail: true,
                shadows: Shadows::Near,
                window_glass: true,
                blast_shadows: BlastShadows::Off,
                cockpit_lights: CockpitLights::Shorter,
            },
            Self::High => QualityRows {
                display_refresh: DisplayRefresh::Hz60,
                world_textures: LEVEL_TEXTURES,
                ground_detail: true,
                shadows: Shadows::Full,
                window_glass: true,
                blast_shadows: BlastShadows::On,
                cockpit_lights: CockpitLights::Full,
            },
            Self::Max => QualityRows {
                display_refresh: DisplayRefresh::Frame,
                world_textures: LEVEL_TEXTURES,
                ground_detail: true,
                shadows: Shadows::Full,
                window_glass: true,
                blast_shadows: BlastShadows::On,
                cockpit_lights: CockpitLights::Full,
            },
        }
    }
}

/// **The world's textures every level asks for**: the remade ones where
/// their shipped maps are found ([`WorldTextures::Auto`]); on macOS the
/// remade ones by name, baked where there are none (the owner, 2026-11-30:
/// the Mac's defaults with "the remade textures enabled"). The page counts
/// either as a level's ([`Graphics::quality`]).
pub const LEVEL_TEXTURES: WorldTextures = if cfg!(target_os = "macos") {
    WorldTextures::Remade
} else {
    WorldTextures::Auto
};

/// **The rows a quality level sets**: the cockpit displays' refresh, the
/// world's textures, the ground's variety and slope materials, the sun's
/// shadows, the facades' window glass, a blast's own shadows and the
/// cockpit's own lights' reach.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct QualityRows {
    pub display_refresh: DisplayRefresh,
    pub world_textures: WorldTextures,
    pub ground_detail: bool,
    pub shadows: Shadows,
    pub window_glass: bool,
    pub blast_shadows: BlastShadows,
    pub cockpit_lights: CockpitLights,
}

/// The cockpit's mode (`cockpit_modes::Mode`), as the file keeps the last
/// one flown.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CockpitMode {
    Active,
    Quiet,
}

/// **Which of the Enhanced HUD's elements are drawn** where the cockpit's
/// placement puts them on the HUD (`cockpit_modes::Element`), in both
/// modes; one switched off leaves the HUD and nothing else (a dash display
/// still shows its page). All on by default.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct HudElements {
    pub compass: bool,
    pub lance: bool,
    pub centre: bool,
    pub weapons: bool,
    pub target: bool,
    pub own: bool,
    pub console: bool,
    /// **The lead marker** (E7; `mercs_sim::lead`), on by default: not a
    /// placed element, so no mode moves it.
    pub lead: bool,
}

impl Default for HudElements {
    fn default() -> Self {
        Self {
            compass: true,
            lance: true,
            centre: true,
            weapons: true,
            target: true,
            own: true,
            console: true,
            lead: true,
        }
    }
}

impl HudElements {
    /// Whether `element` is drawn.
    #[must_use]
    pub fn on(&self, element: crate::cockpit_modes::Element) -> bool {
        use crate::cockpit_modes::Element;
        match element {
            Element::Compass => self.compass,
            Element::Lance => self.lance,
            Element::Centre => self.centre,
            Element::Weapons => self.weapons,
            Element::Target => self.target,
            Element::Own => self.own,
            Element::Console => self.console,
        }
    }

    /// The switch for `element`.
    pub fn switch(&mut self, element: crate::cockpit_modes::Element) -> &mut bool {
        use crate::cockpit_modes::Element;
        match element {
            Element::Compass => &mut self.compass,
            Element::Lance => &mut self.lance,
            Element::Centre => &mut self.centre,
            Element::Weapons => &mut self.weapons,
            Element::Target => &mut self.target,
            Element::Own => &mut self.own,
            Element::Console => &mut self.console,
        }
    }
}

/// **The world renderer with no file and no lever**: the GPU world, under
/// both presets (the owner's answer 12 of wave 2, 2026-10-03; F3b, ADR 0045
/// section 2). Wave 1 kept the stage while the GPU path cost the GPU 4.6 to
/// 4.9 ms a frame at 4K; F2b cut the fan once a face a frame, and at the end
/// of wave 2 the GPU world cost 0.03 to 0.08 ms of GPU more than the stage
/// for 0.17 to 0.20 ms less CPU compose, the owner's condition. A self-test
/// draws with it too, so its frames are the ones a flight draws;
/// `MERCS_WORLD_RENDERER=cpu` draws the stage, which stays the reference.
/// A file written while the stage was the default may name it without the
/// player having chosen it: see [`SETTINGS_VERSION`].
pub const DEFAULT_WORLD_RENDERER: WorldRenderer = WorldRenderer::Gpu;

/// **The file's version.** `graphics.json` is written whole, every field,
/// whenever any setting changes (the last cockpit mode flown among them), so
/// a file written while the stage was the default names `"cpu"` whether or
/// not the player chose it. Version 2 (F3b) is the first written with the
/// GPU world the default; a file without a version is 1. **A version-1 file
/// naming `"cpu"` is the stage inherited, not known to be chosen**
/// ([`Graphics::inherits_the_stage`]): it keeps its version through every
/// later save until the World renderer row is chosen, which writes 2. What
/// is done with it is [`MIGRATE_INHERITED_STAGE`].
pub const SETTINGS_VERSION: u32 = 2;

/// **Whether a version-1 file's `"cpu"` turns to the GPU world** when it is
/// read. Off, so no choice is overridden silently: the stage is kept and an
/// interactive start's log says that the default has moved and where to
/// choose. The owner's call (F3b's question); a yes flips this one constant,
/// and the file is written at version 2 with the GPU world on its next save.
pub const MIGRATE_INHERITED_STAGE: bool = false;

/// A file's version where it names none.
const fn version_1() -> u32 {
    1
}

/// The cockpit's bob, the percentages the page steps through: none, the
/// owner's pick (2) and either side of it, up to the 12 flown against it.
pub const COCKPIT_BOBS: [u8; 6] = [0, 1, 2, 4, 8, 12];

/// Volumetric clouds are independent of the simulation and Classic sky.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Clouds {
    Low,
    Medium,
    High,
}

/// The file's shape, and the settings.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Graphics {
    /// The file's version ([`SETTINGS_VERSION`]); 1 where it has none.
    #[serde(default = "version_1")]
    pub version: u32,
    pub renderer: Renderer,
    /// The hardware device's world renderer, from the next flight.
    pub world_renderer: WorldRenderer,
    pub resolution: (u32, u32),
    pub fullscreen: bool,
    pub vsync: bool,
    /// **The frame rate cap**, frames a second, one of [`FRAME_CAPS`]; 0 is
    /// none, the frames paced by the display alone (the owner, 2026-11-27:
    /// "an option to cap in the settings with a sensible list of frame rate
    /// options starting at 30"). A file from before the row reads 0.
    pub frame_cap: u16,
    pub texture_filter: Filter,
    /// The images' reduced levels under the linear filter, when the game
    /// next starts; a file from before the row takes the default, on.
    pub texture_mips: TextureMips,
    pub mech_textures: MechTextures,
    pub dash_model: DashModel,
    /// **How much of the walk's bounce the cockpit takes**, in percent: 2,
    /// the owner's pick (2026-09-30).
    pub cockpit_bob: u8,
    /// The mode the last flight was in, which the next starts in.
    pub cockpit_mode: CockpitMode,
    /// **Less flashing** (photosensitivity; the owner, 2026-09-30): the
    /// Enhanced HUD's and the cockpit screens' blinking warnings shown
    /// steadily, and a nuke's flash eased in rather than struck.
    pub reduce_flashing: bool,
    /// None follows the chosen quality level for pre-existing settings.
    pub clouds: Option<Clouds>,
    pub hud_elements: HudElements,
    /// **Every mission's flight recorded** for scripted scenes
    /// (`flight_record`; the owner, 2026-10-02: a switch in Options), into
    /// [`flights_folder`].
    pub record_flights: bool,
    /// **The world's dressing** (D3, ADR 0050): trees, rocks, shrubs and
    /// grass, drawn only, under Enhanced and the GPU world. **On by
    /// default** (item 1 of the next ten; the owner's answer of 2026-11-11
    /// to the census's first question, "Yes."), for a run that plays under
    /// settings: one that reads none (a self-test, a review) draws none
    /// unless its lever asks (`crate::dressing::chosen`). `MERCS_DRESSING`
    /// over it. The file names it `world_dressing`. Until 2026-11-12 it
    /// was `dressing`, off "until the owner has flown it" and so `false`
    /// in every file whether or not anyone had chosen that; that name is
    /// read no more, so a file from before takes the default.
    #[serde(rename = "world_dressing")]
    pub dressing: bool,
    /// The share of the scatter drawn, in percent.
    pub dressing_density: u8,
    /// **Where the floating status HUD sits in a headset** (N06,
    /// `vr_hud_place`): its distance and width, held inside their bounds,
    /// whether it hides on a glance at the dash (N15), and its layout
    /// (N20). A file without a field takes its default: 10 m, 55 degrees,
    /// hidden, the layout fixed in the cockpit (B9), Classic's HUD fixed in
    /// the cockpit (B9); one from before B5's stamp naming V5's untouched
    /// 2 m and 80 degrees moves once, and one from before B9's moves to the
    /// cockpit-fixed layout once (`Placement::settled`).
    pub vr_hud: crate::vr_hud_place::Placement,
    /// **The horizon's fog band** (N17, `sky_remade::band`): under
    /// Enhanced, the original's and the remade sky meet the world's fog as
    /// the modern sky does. On by default (the owner: "a recommended
    /// addition"); a file from before the row takes it on.
    pub horizon_fog: bool,
    /// **Lightning's flashes on the rain maps** (W7's comfort switch, an
    /// Options row since W8; the owner's Q11): on by default, and a file
    /// from before the row takes it on. Off turns the flashes off, not the
    /// rain or the thunder. `MERCS_LIGHTNING` over it.
    pub lightning: bool,
    /// **The particles' resolution** ([`ParticleResolution`]): at once.
    pub particle_resolution: ParticleResolution,
    /// **The field of view** (ADR 0153): the cockpit's and the chase
    /// camera's vertical angle, whole degrees inside [`FIELD_OF_VIEW_RANGE`],
    /// [`FIELD_OF_VIEW_DEFAULT`] by default; at once. A file from before the
    /// row takes the default, and one naming an angle outside the range is
    /// held inside it where it is read ([`field_of_view_degrees`]).
    pub field_of_view: u8,
    /// **The render scale** (ADR 0186, `hardware::scene_scale`): the share
    /// of the window's width and of its height a flight's world, effects
    /// and cockpit are drawn at, percent, inside [`RENDER_SCALE_RANGE`];
    /// the HUD, its panes and the menus stay at the window's size. 100 by
    /// default, which draws as before; at once. A file from before the row
    /// takes 100.
    pub render_scale: u8,
    /// **The render scale that follows the GPU** (the Display tab's
    /// *Dynamic scale*, `hardware::scale_dynamic`; the Mali lane's third
    /// session): its floor, percent, one of [`DYNAMIC_SCALE_FLOORS`], or 0
    /// for OFF; at once. The platform's by default ([`dynamic_scale_default`]:
    /// 67, and OFF on macOS), which a file from before the row takes.
    /// `MERCS_RENDER_SCALE_DYNAMIC` over it.
    pub dynamic_scale: u8,
    /// **Whether the file was written with *Dynamic scale* on by default.**
    /// Windows' and Linux's default was OFF until 2026-12-23 and every file
    /// is written whole, so an OFF in one written before says nothing of the
    /// player: it takes the default once ([`Self::settled`]), and an OFF
    /// chosen after that stays.
    #[serde(default)]
    pub dynamic_scale_offered: bool,
    /// **The scale-up's filter** ([`Upscaling`]): FSR by default; at once.
    /// A file from before the row takes FSR.
    pub upscaling: Upscaling,
    /// **A flight's anti-aliasing** ([`AntiAliasing`]): SMAA by default; at
    /// once. A file from before the row takes SMAA.
    pub anti_aliasing: AntiAliasing,
    /// **The cockpit displays' refresh** ([`DisplayRefresh`]): 60 Hz by
    /// default; at once. A file from before the row takes 60 Hz.
    pub display_refresh: DisplayRefresh,
    /// **The world's textures** ([`WorldTextures`]): the remade ones where
    /// their shipped maps are found, by default. From the next flight.
    pub world_textures: WorldTextures,
    /// **The ground's variety and slope materials** (ADR 0189; M8 and D13,
    /// `MERCS_TERRAIN_VARIETY` and `MERCS_SLOPE_MATERIALS`): on by default.
    /// From the next flight.
    pub ground_detail: bool,
    /// **The sun's shadows under Enhanced** ([`Shadows`]): the whole map by
    /// default.
    pub shadows: Shadows,
    /// **The facades' window glass** (ADR 0189; `MERCS_WINDOWS`): on by
    /// default. From the next flight.
    pub window_glass: bool,
    /// **A blast's own shadows** ([`BlastShadows`]): on by default.
    /// A file from before the row takes it. From the next flight.
    pub blast_shadows: BlastShadows,
    /// **The cockpit's own lights' reach** ([`CockpitLights`]): the whole
    /// by default. A file from before the row takes it. From the next
    /// flight.
    pub cockpit_lights: CockpitLights,
    /// **The remade world textures' size** ([`TextureSize`]): 2048 by
    /// default. A file from before the row takes it. From the next flight.
    pub texture_size: TextureSize,
    /// **How far the foliage stands** (ADR 0209, section 2;
    /// [`Quality::foliage_distance`]): percent of the reach it was first
    /// built with, inside [`FOLIAGE_DISTANCE_RANGE`]. 0, which a fresh
    /// install and a file from before the row have, is the suggestion of
    /// the level the other rows make
    /// ([`Graphics::foliage_distance_in_effect`]), so a file kept at Low
    /// keeps Low's reach. At once.
    pub foliage_distance: u16,
    /// **The motion telemetry** ([`TelemetryOutput`], ADR 0202): off by
    /// default, and a file from before the row takes it off. From the next
    /// flight; `MERCS_TELEMETRY` over it.
    pub telemetry: TelemetryOutput,
    /// **The performance overlay** ([`performance_overlay`]): the frame
    /// rate and the frame's figures in the top left corner of a flight
    /// (the owner, 2026-11-30). Off by default, and a file from before the
    /// row takes it off. At once; `MERCS_PERF_OVERLAY` over it.
    pub performance_overlay: bool,
    /// **The cockpit's recoil in a headset** ([`vr_recoil`], `recoil`, ADR
    /// 0228): off by default (a moving horizon in a headset is the classic
    /// cause of sickness), and a file from before the row takes it off. On,
    /// a big gun's kick throws the cockpit round the head as a hit's jolt
    /// does. At once; `MERCS_VR_RECOIL` over it. The desktop's recoil is
    /// `MERCS_RECOIL`'s alone.
    pub vr_recoil: bool,
    /// **The bloom in flight** (ADR 0230, `hardware::bloom`, Enhanced, the
    /// desktop's flight): on by default (the owner, checklist 3,
    /// 2026-12-05: "Bloom on by default, but have it as a graphics menu
    /// toggle option"), its strength by the mission's light (`auto`), and a
    /// file from before the row takes it on. A run under no settings (a
    /// self-test, a review) draws none. From the next flight;
    /// `MERCS_BLOOM` over it.
    pub bloom: bool,
    /// **The remade Mechs' heat glow and shimmer** (ADR 0233,
    /// `hardware::mech_glow`, Enhanced): on by default (the owner,
    /// checklist 3: the glow at 0.2, one row for both; the shimmer at 0.5,
    /// checklist 6),
    /// and a file from before the row takes it on. A run under no settings
    /// draws neither. From the next flight; `MERCS_HEAT_GLOW` and
    /// `MERCS_HEAT_SHIMMER` over it, each for its own.
    pub heat_glow: bool,
    /// **A Mech's reactor going up, as a shockwave** (ADR 0289,
    /// `crate::shockwave`, Enhanced): on by default, and a file from before
    /// the row takes it on. A run under no settings draws none; less
    /// flashing and a headset draw none. From the next flight;
    /// `MERCS_SHOCKWAVE` over it.
    pub shockwave: bool,
}

/// **The motion telemetry's row** (ADR 0202, `crate::telemetry`): a UDP
/// packet a frame to this PC's port 47160 for a motion rig, as SimHub's
/// external sim feed or as this project's own packet; off by default.
/// `MERCS_TELEMETRY` (and `MERCS_TELEMETRY_FORMAT`) over it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TelemetryOutput {
    #[default]
    Off,
    SimHub,
    OpenMercs,
}

impl Default for Graphics {
    /// What the game draws with no levers: the hardware device, the world
    /// [`DEFAULT_WORLD_RENDERER`]'s, 960 by 600, windowed, waiting for the
    /// display, filtered and mip-mapped, the Mech maps at 1024².
    fn default() -> Self {
        Self {
            version: SETTINGS_VERSION,
            renderer: Renderer::Hardware,
            world_renderer: DEFAULT_WORLD_RENDERER,
            resolution: RESOLUTIONS[0],
            fullscreen: false,
            vsync: true,
            frame_cap: DEFAULT_FRAME_CAP,
            texture_filter: Filter::Linear,
            texture_mips: TextureMips::On,
            mech_textures: MechTextures::Standard,
            dash_model: DashModel::Model,
            cockpit_bob: 2,
            cockpit_mode: CockpitMode::Active,
            reduce_flashing: false,
            clouds: None,
            hud_elements: HudElements::default(),
            record_flights: false,
            dressing: true,
            dressing_density: 100,
            vr_hud: crate::vr_hud_place::Placement::default(),
            horizon_fog: true,
            lightning: true,
            particle_resolution: ParticleResolution::Dynamic,
            field_of_view: FIELD_OF_VIEW_DEFAULT,
            render_scale: RENDER_SCALE_DEFAULT,
            dynamic_scale: dynamic_scale_default(),
            dynamic_scale_offered: true,
            upscaling: Upscaling::Fsr,
            anti_aliasing: AntiAliasing::Smaa,
            display_refresh: DisplayRefresh::Hz60,
            world_textures: WorldTextures::Auto,
            ground_detail: true,
            shadows: Shadows::Full,
            window_glass: true,
            blast_shadows: BlastShadows::On,
            cockpit_lights: CockpitLights::Full,
            texture_size: TextureSize::S2048,
            foliage_distance: 0,
            telemetry: TelemetryOutput::Off,
            performance_overlay: false,
            vr_recoil: false,
            bloom: true,
            heat_glow: true,
            shockwave: true,
        }
    }
}

/// **What the page's choices take of the video memory** (ADR 0191), in
/// bytes: the parts the rows change and nothing else. The Mechs, the
/// cockpit, the world dressing and the archive's own images come on top.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VideoMemory {
    /// The remade world textures, in the mission that draws the most.
    pub textures: u64,
    /// The sun's shadow map: its cascades' layers and the blast's.
    pub shadows: u64,
    /// The frame's two colour textures and its depth, and the smaller set
    /// a render scale under 100 percent draws the scene into.
    pub frame: u64,
}

impl VideoMemory {
    /// The whole, in MiB, rounded.
    #[must_use]
    pub const fn total_mib(&self) -> u64 {
        mib(self.textures + self.shadows + self.frame)
    }
}

/// Bytes as MiB, rounded.
#[must_use]
pub const fn mib(bytes: u64) -> u64 {
    (bytes + (1 << 19)) >> 20
}

impl Graphics {
    /// **The video memory these settings take** ([`VideoMemory`]): the
    /// remade textures where they are drawn (`shipped` as
    /// [`WorldTextures::remade`] takes it) at their size, as BC7 blocks
    /// where `compressed`; the shadow map's layers (none with the shadows
    /// off, since the map is then not made); and the frame at the window's
    /// resolution and the render scale.
    #[must_use]
    pub fn video_memory(&self, shipped: bool, compressed: bool) -> VideoMemory {
        let textures = if self.world_textures.remade(shipped) {
            crate::resident_world::textures::most_device_bytes(self.texture_size.side(), compressed)
        } else {
            0
        };
        let map = mercs_render::shadow::ShadowSettings::default();
        let cascades = match self.shadows {
            Shadows::Off => None,
            Shadows::Near => Some(u64::from(NEAR_SHADOW_CASCADES)),
            Shadows::Full => Some(map.cascades as u64),
        };
        // A layer a cascade and one for the blast's cube, 32-bit depth.
        let shadows = cascades.map_or(0, |c| (c + 1) * u64::from(map.size).pow(2) * 4);
        // Two 8-bit RGBA textures and a 32-bit depth: 12 bytes a pixel.
        let pixels = u64::from(self.resolution.0) * u64::from(self.resolution.1);
        let scale = u64::from(
            self.render_scale
                .clamp(RENDER_SCALE_RANGE.0, RENDER_SCALE_RANGE.1),
        );
        let scaled = if scale < 100 {
            pixels * scale * scale / 10_000
        } else {
            0
        };
        VideoMemory {
            textures,
            shadows,
            frame: 12 * (pixels + scaled),
        }
    }

    /// The quality rows as they stand.
    #[must_use]
    pub const fn quality_rows(&self) -> QualityRows {
        QualityRows {
            display_refresh: self.display_refresh,
            world_textures: self.world_textures,
            ground_detail: self.ground_detail,
            shadows: self.shadows,
            window_glass: self.window_glass,
            blast_shadows: self.blast_shadows,
            cockpit_lights: self.cockpit_lights,
        }
    }

    /// **The level the rows make**, or `None` where a row differs from
    /// every level's (the page's Custom). The remade textures chosen by
    /// name count as a level's `Auto`: both ask for them.
    #[must_use]
    pub fn quality(&self) -> Option<Quality> {
        let asked = |mut rows: QualityRows| {
            if rows.world_textures == WorldTextures::Remade {
                rows.world_textures = WorldTextures::Auto;
            }
            rows
        };
        let rows = asked(self.quality_rows());
        Quality::ALL
            .into_iter()
            .find(|level| asked(level.rows()) == rows)
    }

    #[must_use]
    pub fn cloud_level(&self) -> Clouds {
        self.clouds.unwrap_or_else(|| match self.quality() {
            Some(Quality::Medium) => Clouds::Medium,
            Some(Quality::High | Quality::Max) if !cfg!(target_os = "android") => Clouds::High,
            _ => Clouds::Low,
        })
    }

    /// **A level chosen**: its rows, and the render scale and the remade
    /// textures' size it suggests.
    pub fn set_quality(&mut self, level: Quality) {
        let rows = level.rows();
        self.clouds = None;
        self.display_refresh = rows.display_refresh;
        self.world_textures = rows.world_textures;
        self.ground_detail = rows.ground_detail;
        self.shadows = rows.shadows;
        self.window_glass = rows.window_glass;
        self.blast_shadows = rows.blast_shadows;
        self.cockpit_lights = rows.cockpit_lights;
        self.render_scale = level.render_scale();
        self.texture_size = level.texture_size();
        self.foliage_distance = level.foliage_distance();
    }

    /// **The foliage's distance in effect**, percent: the row's where it
    /// is set, held inside [`FOLIAGE_DISTANCE_RANGE`]; where it is not (0),
    /// the suggestion of the level the rows make, and High's for a set
    /// that makes none (High is a fresh install's).
    #[must_use]
    pub fn foliage_distance_in_effect(&self) -> u16 {
        if self.foliage_distance == 0 {
            self.quality().unwrap_or(Quality::High).foliage_distance()
        } else {
            self.foliage_distance
                .clamp(FOLIAGE_DISTANCE_RANGE.0, FOLIAGE_DISTANCE_RANGE.1)
        }
    }

    /// **A lever's word from the rows**, where the rows have one to give
    /// and the lever itself is not set ([`word`]): a level is a set of
    /// lever words beneath the environment's. `shipped` says whether the
    /// shipped texture maps were found; `classic` that the flight's look
    /// is Classic's, which keeps the original's shadows.
    #[must_use]
    pub fn lever_word(&self, name: &str, shipped: bool, classic: bool) -> Option<String> {
        let word = |w: &str| Some(w.to_owned());
        match name {
            "MERCS_TEXTURES" => word(if self.world_textures.remade(shipped) {
                "remade"
            } else {
                "original"
            }),
            "MERCS_TERRAIN_VARIETY" | "MERCS_SLOPE_MATERIALS" if !self.ground_detail => word("off"),
            "MERCS_WINDOWS" if !self.window_glass => word("off"),
            "MERCS_SHADOWS" if self.shadows == Shadows::Off && !classic => word("off"),
            "MERCS_SHADOW_CASCADES" if self.shadows == Shadows::Near => {
                Some(NEAR_SHADOW_CASCADES.to_string())
            }
            "MERCS_SHADOW_DISTANCE" if self.shadows == Shadows::Near => {
                Some(NEAR_SHADOW_METRES.to_string())
            }
            BLAST_SHADOWS_LEVER => self.blast_shadows.word().map(str::to_owned),
            COCKPIT_LIGHT_REACH_LEVER => self.cockpit_lights.word().map(str::to_owned),
            TEXTURE_SIZE_LEVER => self.texture_size.word().map(str::to_owned),
            _ => None,
        }
    }
}

impl Graphics {
    /// **A fresh install's settings**: the defaults, opening borderless at
    /// the desktop's own resolution (item 1 of the next ten; the owner's
    /// answer of 2026-11-11 to the census's second question, "Agree with
    /// recommendation."), except where the window's size is asked for by
    /// `MERCS_RESOLUTION`, which names a window (`resolution_asked`).
    /// [`Default`] stays windowed at 960 by 600: it is what a run that
    /// reads no file opens (a self-test, a review). **On macOS, High as the
    /// Mac takes it** (the owner, 2026-11-30): the render scale High
    /// suggests there ([`Quality::render_scale`], 75: 1920x1200 of the
    /// M2's panel), FSR (every platform's), and the remade textures by
    /// name ([`LEVEL_TEXTURES`]).
    #[must_use]
    pub fn fresh(resolution_asked: bool) -> Self {
        let mut fresh = Self {
            fullscreen: !resolution_asked,
            ..Self::default()
        };
        if cfg!(target_os = "macos") {
            fresh.render_scale = Quality::High.render_scale();
            fresh.world_textures = LEVEL_TEXTURES;
        }
        fresh
    }

    /// **The stage inherited, not known to be chosen**: a version-1 file
    /// naming the CPU stage. See [`SETTINGS_VERSION`].
    #[must_use]
    pub fn inherits_the_stage(&self) -> bool {
        self.version < SETTINGS_VERSION && self.world_renderer == WorldRenderer::Cpu
    }

    /// **The World renderer row's choice**: the renderer, and the file's
    /// version, since a choice made now is known to be one.
    pub fn choose_world_renderer(&mut self, choice: WorldRenderer) {
        self.world_renderer = choice;
        self.version = SETTINGS_VERSION;
    }

    /// **The file as read, settled**: a version-1 file naming the GPU world
    /// chose it (it was never the default before version 2), so it reads at
    /// version 2; one inheriting the stage turns to the GPU world only where
    /// `migrate` says so, and otherwise keeps both its stage and its version.
    #[must_use]
    pub fn settled(mut self, migrate: bool) -> Self {
        if !self.dynamic_scale_offered {
            self.dynamic_scale_offered = true;
            if self.dynamic_scale == 0 {
                self.dynamic_scale = dynamic_scale_default();
            }
        }
        if self.version >= SETTINGS_VERSION {
            return self;
        }
        if !self.inherits_the_stage() {
            self.version = SETTINGS_VERSION;
        } else if migrate {
            self.choose_world_renderer(WorldRenderer::Gpu);
        }
        self
    }
}

/// A change the window is to make now: a size to ask for, a fullscreen to
/// enter or leave.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct WindowChange {
    pub size: Option<(u32, u32)>,
    pub fullscreen: Option<bool>,
}

static ACTIVE: AtomicBool = AtomicBool::new(false);
static CURRENT: Mutex<Option<Graphics>> = Mutex::new(None);
static PENDING: Mutex<Option<WindowChange>> = Mutex::new(None);

/// Where the settings are kept: `MERCS_GRAPHICS`, or beside the saves.
#[must_use]
pub fn path() -> Option<PathBuf> {
    if let Some(path) = crate::campaign::env_path("MERCS_GRAPHICS") {
        return Some(path);
    }
    crate::campaign::data_dir().map(|dir| dir.join("Mercs").join("graphics.json"))
}

/// **Read the file for an interactive start**, and hand the device the
/// settings it takes at bring-up. Until this is called every setting is its
/// lever's or the default.
pub fn activate() {
    ACTIVE.store(true, Ordering::Relaxed);
    let graphics = load();
    if path().is_some_and(|file| !file.exists()) {
        println!(
            "graphics: no graphics.json yet, so these are a fresh install's settings: {} (Options, Graphics, Display chooses; the file is written when a row is first changed)",
            if graphics.fullscreen {
                "the window borderless at the desktop's size"
            } else {
                "the window MERCS_RESOLUTION asks for"
            }
        );
    }
    if graphics.inherits_the_stage() && lever(WORLD_RENDERER_LEVER).is_none() {
        println!(
            "graphics: graphics.json was written while the CPU stage was the default and still names it, so the stage draws the world; the GPU world is the default now (Options, Graphics, Display, World renderer chooses; {WORLD_RENDERER_LEVER}=gpu for a flight)"
        );
    }
    let sky = played_of(lever(QUALITY_LEVER).as_deref(), Some(graphics)).unwrap_or(graphics);
    crate::hardware::sky::volume::set_profile(match sky.cloud_level() {
        Clouds::Low => 0,
        Clouds::Medium => 1,
        Clouds::High => 2,
    });
    crate::hardware::image_look::set_machine_mips(graphics.texture_mips.word());
    crate::hardware::plumes_dynamic::set_machine(graphics.particle_resolution.resolution());
    crate::hardware::scale_dynamic::set_machine(graphics.dynamic_scale_floor());
    crate::hardware::set_machine_defaults(
        match graphics.renderer {
            Renderer::Hardware => "hardware",
            Renderer::Software => "software",
        },
        match graphics.texture_filter {
            Filter::Linear => "linear",
            Filter::Nearest => "nearest",
        },
        if graphics.vsync { "on" } else { "off" },
    );
}

fn load() -> Graphics {
    let loaded = read_at(path().as_deref());
    if let Ok(mut current) = CURRENT.lock() {
        *current = Some(loaded);
    }
    loaded
}

/// **The file at `path` read and settled**: a fresh install's settings
/// where there is no file ([`Graphics::fresh`]), the defaults where there
/// is nowhere to keep one or it does not read; written back at once where
/// the head HUD's setting moved (B5).
fn read_at(path: Option<&std::path::Path>) -> Graphics {
    read_at_asked(path, lever("MERCS_RESOLUTION").is_some())
}

/// [`read_at`], told whether the window's size is asked for by its lever.
fn read_at_asked(path: Option<&std::path::Path>, resolution_asked: bool) -> Graphics {
    let loaded = match path {
        None => Graphics::default(),
        Some(path) => match std::fs::read_to_string(path) {
            Err(_) => Graphics::fresh(resolution_asked),
            Ok(text) => match serde_json::from_str::<Graphics>(&text) {
                Ok(graphics) => graphics,
                Err(error) => {
                    eprintln!(
                        "graphics: {} does not read ({error}); using the defaults",
                        path.display()
                    );
                    Graphics::default()
                }
            },
        },
    }
    .settled(MIGRATE_INHERITED_STAGE);
    // **The head HUD's setting settled** (B5, Q51): V5's untouched pair
    // moved once to the current defaults and the file written at once, so
    // the stamp keeps it from moving again.
    let (vr_hud, moved) = loaded.vr_hud.settled();
    let before = loaded.vr_hud;
    let loaded = Graphics { vr_hud, ..loaded };
    if moved {
        println!(
            "graphics: graphics.json named {}; moved once (Options steps them)",
            vr_hud.moved_words(before)
        );
        if let Some(path) = path
            && let Err(error) = save_to(path, &loaded)
        {
            eprintln!("graphics: {error}");
        }
    }
    loaded
}

/// Whether an interactive start read the file, so a change may be kept.
/// A self-test or a review never writes it.
#[must_use]
pub fn is_active() -> bool {
    ACTIVE.load(Ordering::Relaxed)
}

/// The settings as the page shows them: the file's once [`activate`]d,
/// the defaults before.
#[must_use]
pub fn current() -> Graphics {
    if !ACTIVE.load(Ordering::Relaxed) {
        return Graphics::default();
    }
    CURRENT
        .lock()
        .ok()
        .and_then(|current| *current)
        .unwrap_or_else(load)
}

/// **Change a setting from the page**: saved at once, whole or not at all,
/// and the window told what it is to do now.
pub fn change(edit: impl FnOnce(&mut Graphics)) -> Result<(), String> {
    let before = current();
    let mut after = before;
    edit(&mut after);
    if after == before {
        return Ok(());
    }
    if let Ok(mut current) = CURRENT.lock() {
        *current = Some(after);
    }
    crate::hardware::plumes_dynamic::set_machine(after.particle_resolution.resolution());
    crate::hardware::scale_dynamic::set_machine(after.dynamic_scale_floor());
    let window = WindowChange {
        size: (after.resolution != before.resolution && lever("MERCS_RESOLUTION").is_none())
            .then_some(after.resolution),
        fullscreen: (after.fullscreen != before.fullscreen && lever("MERCS_FULLSCREEN").is_none())
            .then_some(after.fullscreen),
    };
    if window != WindowChange::default()
        && let Ok(mut pending) = PENDING.lock()
    {
        let mut merged = pending.unwrap_or_default();
        merged.size = window.size.or(merged.size);
        merged.fullscreen = window.fullscreen.or(merged.fullscreen);
        *pending = Some(merged);
    }
    save(&after)
}

/// What the window is to do now, once.
pub fn take_window_change() -> Option<WindowChange> {
    PENDING.lock().ok().and_then(|mut pending| pending.take())
}

fn save(graphics: &Graphics) -> Result<(), String> {
    let Some(path) = path() else {
        return Err("no data directory to keep graphics.json in".into());
    };
    save_to(&path, graphics)
}

/// The file written at `path`, whole or not at all.
fn save_to(path: &std::path::Path, graphics: &Graphics) -> Result<(), String> {
    let write = || -> std::io::Result<()> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let text = serde_json::to_string_pretty(graphics).map_err(std::io::Error::other)?;
        let temporary = path.with_extension(format!("pending-{}", std::process::id()));
        let result = (|| {
            use std::io::Write;
            let mut output = std::fs::File::create(&temporary)?;
            output.write_all(text.as_bytes())?;
            output.sync_all()?;
            drop(output);
            std::fs::rename(&temporary, path)
        })();
        if result.is_err() {
            let _ = std::fs::remove_file(&temporary);
        }
        result
    };
    write().map_err(|error| format!("graphics.json: {error}"))
}

/// A lever's value where it is set, for the page to name.
#[must_use]
pub fn lever(name: &str) -> Option<String> {
    std::env::var(name).ok().filter(|v| !v.trim().is_empty())
}

/// The frame size the window opens at when `MERCS_RESOLUTION` is not set.
#[must_use]
pub fn resolution() -> (u32, u32) {
    current().resolution
}

/// Whether the window opens fullscreen when `MERCS_FULLSCREEN` is not set.
#[must_use]
pub fn fullscreen() -> bool {
    current().fullscreen
}

/// Whether a mission draws the remade Mechs' maps at full size:
/// `MERCS_REMAKE_TEXTURES=full` or `=standard` where it is set, else the page's.
#[must_use]
pub fn full_mech_textures() -> bool {
    match lever("MERCS_REMAKE_TEXTURES") {
        Some(v) => v.eq_ignore_ascii_case("full"),
        None => current().mech_textures == MechTextures::Full,
    }
}

/// **What the player chose to draw the mission world** under the hardware
/// device: `MERCS_WORLD_RENDERER=gpu` the resident world, any other word the
/// stage, where it is set; else the page's. Read when the device is brought
/// up for a flight, so a change on the page applies from the next flight.
/// The remade textures draw on the GPU world whatever this says
/// (`resident_world::requested`, the owner's answer 3 of wave 2).
#[must_use]
pub fn world_renderer() -> WorldRenderer {
    world_renderer_of(lever(WORLD_RENDERER_LEVER).as_deref(), current())
}

/// The world renderer's lever.
pub const WORLD_RENDERER_LEVER: &str = "MERCS_WORLD_RENDERER";

fn world_renderer_of(lever: Option<&str>, page: Graphics) -> WorldRenderer {
    match lever {
        Some(v) if v.trim().eq_ignore_ascii_case("gpu") => WorldRenderer::Gpu,
        Some(_) => WorldRenderer::Cpu,
        None => page.world_renderer,
    }
}

/// **Whether the dash's side displays turn the 3D models** (E5), not the
/// silhouettes: `MERCS_DASH_MODEL=silhouettes` (or anything else, the
/// models) where it is set, else the page's.
#[must_use]
pub fn dash_models() -> bool {
    match lever("MERCS_DASH_MODEL") {
        Some(v) => !v.trim().eq_ignore_ascii_case("silhouettes"),
        None => current().dash_model == DashModel::Model,
    }
}

/// **The share of the walk's bounce the cockpit takes**:
/// `MERCS_COCKPIT_BOB` (a share, `0.02`, or `off`) where it is set, else
/// the page's percentage.
#[must_use]
pub fn cockpit_bob_share() -> f32 {
    let page = f32::from(current().cockpit_bob) / 100.0;
    match lever("MERCS_COCKPIT_BOB") {
        Some(v) if v.trim().eq_ignore_ascii_case("off") => 0.0,
        Some(v) => v.trim().parse::<f32>().map_or(page, |s| s.clamp(0.0, 2.0)),
        None => page,
    }
}

/// **The mode a flight starts in**: `MERCS_COCKPIT_MODE` where it is set,
/// else the last one flown.
#[must_use]
pub fn cockpit_mode_at_start() -> crate::cockpit_modes::Mode {
    use crate::cockpit_modes::Mode;
    match lever("MERCS_COCKPIT_MODE").map(|v| v.trim().to_ascii_lowercase()) {
        Some(v) if v == "quiet" => Mode::Quiet,
        Some(_) => Mode::Active,
        None => match current().cockpit_mode {
            CockpitMode::Active => Mode::Active,
            CockpitMode::Quiet => Mode::Quiet,
        },
    }
}

/// **Keep the mode the pilot has switched to** for the next flight, where
/// an interactive start read the file (a self-test never writes it).
pub fn remember_cockpit_mode(mode: crate::cockpit_modes::Mode) {
    if !is_active() {
        return;
    }
    let kept = match mode {
        crate::cockpit_modes::Mode::Active => CockpitMode::Active,
        crate::cockpit_modes::Mode::Quiet => CockpitMode::Quiet,
    };
    if let Err(error) = change(|g| g.cockpit_mode = kept) {
        eprintln!("graphics: {error}");
    }
}

/// **Where flights are recorded**, if they are: `MERCS_RECORD_FLIGHTS`'s
/// folder, or, with the Graphics tab's switch on, `flights` beside
/// `graphics.json`.
#[must_use]
pub fn flights_folder() -> Option<PathBuf> {
    if let Some(folder) = lever("MERCS_RECORD_FLIGHTS") {
        let folder = folder.trim();
        return (!folder.is_empty()).then(|| PathBuf::from(folder));
    }
    if !current().record_flights {
        return None;
    }
    path()?.parent().map(|dir| dir.join("flights"))
}

/// **Less flashing**: `MERCS_REDUCE_FLASHING` (`1`, `on`) where it is set,
/// else the page's.
#[must_use]
pub fn reduce_flashing() -> bool {
    match lever("MERCS_REDUCE_FLASHING") {
        Some(v) => v.trim() == "1" || v.trim().eq_ignore_ascii_case("on"),
        None => current().reduce_flashing,
    }
}

/// **The horizon's fog band** (N17): `MERCS_HORIZON_FOG` (`off` or `0`
/// declines it) where it is set, else the page's, on by default.
#[must_use]
pub fn horizon_fog() -> bool {
    horizon_fog_of(lever(HORIZON_FOG_LEVER).as_deref(), current())
}

fn horizon_fog_of(lever: Option<&str>, page: Graphics) -> bool {
    match lever {
        Some(v) => !matches!(
            v.trim().to_ascii_lowercase().as_str(),
            "off" | "0" | "no" | "false"
        ),
        None => page.horizon_fog,
    }
}

/// The horizon band's lever.
pub const HORIZON_FOG_LEVER: &str = "MERCS_HORIZON_FOG";

/// The performance overlay's lever: `on` (`1`) or `off` (`0`).
pub const PERF_OVERLAY_LEVER: &str = "MERCS_PERF_OVERLAY";

/// **The performance overlay** (`perf_overlay`): `MERCS_PERF_OVERLAY` where
/// it is set (`on`, `1`, `yes`, `true` show it), else the page's, off by
/// default. Read every frame, so the row applies at once.
#[must_use]
pub fn performance_overlay() -> bool {
    performance_overlay_of(lever(PERF_OVERLAY_LEVER).as_deref(), current())
}

fn performance_overlay_of(lever: Option<&str>, page: Graphics) -> bool {
    match lever {
        Some(v) => matches!(
            v.trim().to_ascii_lowercase().as_str(),
            "on" | "1" | "yes" | "true"
        ),
        None => page.performance_overlay,
    }
}

/// The headset's recoil lever: `on` (`1`) or `off` (`0`).
pub const VR_RECOIL_LEVER: &str = "MERCS_VR_RECOIL";

/// **The cockpit's recoil in a headset** (`recoil`): `MERCS_VR_RECOIL`
/// where it is set (`on`, `1`, `yes`, `true` take it), else the page's,
/// off by default. Read every step, so the row applies at once.
#[must_use]
pub fn vr_recoil() -> bool {
    vr_recoil_of(lever(VR_RECOIL_LEVER).as_deref(), current())
}

fn vr_recoil_of(lever: Option<&str>, page: Graphics) -> bool {
    match lever {
        Some(v) => matches!(
            v.trim().to_ascii_lowercase().as_str(),
            "on" | "1" | "yes" | "true"
        ),
        None => page.vr_recoil,
    }
}

/// **Lightning's flashes** (W7, W8): `MERCS_LIGHTNING` (`off`, `0`, `none`
/// or `false` declines them) where it is set, else the page's, on by
/// default.
#[must_use]
pub fn lightning_flashes() -> bool {
    lightning_of(lever(LIGHTNING_LEVER).as_deref(), current())
}

fn lightning_of(lever: Option<&str>, page: Graphics) -> bool {
    match lever {
        Some(v) => !matches!(
            v.trim().to_ascii_lowercase().as_str(),
            "off" | "0" | "none" | "false"
        ),
        None => page.lightning,
    }
}

/// The lightning's comfort lever.
pub const LIGHTNING_LEVER: &str = "MERCS_LIGHTNING";

/// **The field of view's default**, degrees vertical: the 60 this client
/// has drawn since its first textured frame (`FOV_Y_RADIANS` in the
/// client), so nothing changes until a player moves the row. About 91
/// degrees across at 16:9, near the original's view block's 90 across.
pub const FIELD_OF_VIEW_DEFAULT: u8 = 60;

/// **The angles the row steps through**, degrees vertical, inclusive: the
/// owner's 45 to 80 (2026-11-05). A wider window gets its width from the
/// vertical angle by itself, so an ultrawide takes no extra range.
pub const FIELD_OF_VIEW_RANGE: (u8, u8) = (45, 80);

/// The field of view's lever: degrees vertical, held inside the range.
pub const FIELD_OF_VIEW_LEVER: &str = "MERCS_FIELD_OF_VIEW";

/// **The field of view**, degrees vertical (ADR 0153):
/// `MERCS_FIELD_OF_VIEW` where it is set and reads as a number, else the
/// page's (or, in a run that never read the file, the mission menu's for
/// this run), held inside [`FIELD_OF_VIEW_RANGE`]. Read every frame, so a
/// change on the page or in the mission menu's Options applies at once.
#[must_use]
pub fn field_of_view_degrees() -> f32 {
    field_of_view_of(lever(FIELD_OF_VIEW_LEVER).as_deref(), field_of_view_page())
}

/// **The mission menu's angle for a run that never read the file** (a
/// command-line flight, a self-test): held for the run and never written,
/// as the headset HUD's placement is (`vr_hud_place`). Zero: none.
static SESSION_FIELD_OF_VIEW: AtomicU8 = AtomicU8::new(0);

/// The settings with the run's field of view where the mission menu set
/// one and the file was never read.
fn field_of_view_page() -> Graphics {
    let mut page = current();
    let held = SESSION_FIELD_OF_VIEW.load(Ordering::Relaxed);
    if !is_active() && held != 0 {
        page.field_of_view = held;
    }
    page
}

/// **The field of view as set**, whole degrees, without the lever: what the
/// mission menu steps from.
#[must_use]
pub fn field_of_view_setting() -> u8 {
    field_of_view_page()
        .field_of_view
        .clamp(FIELD_OF_VIEW_RANGE.0, FIELD_OF_VIEW_RANGE.1)
}

/// **Set the field of view** from the mission menu: kept in graphics.json
/// where an interactive start read it, else held for the run; held inside
/// the range.
pub fn set_field_of_view(degrees: u8) {
    let degrees = degrees.clamp(FIELD_OF_VIEW_RANGE.0, FIELD_OF_VIEW_RANGE.1);
    if is_active() {
        if let Err(error) = change(|g| g.field_of_view = degrees) {
            eprintln!("graphics: {error}");
        }
    } else {
        SESSION_FIELD_OF_VIEW.store(degrees, Ordering::Relaxed);
    }
    println!(
        "graphics: the field of view is now {degrees} degrees vertical{}",
        if lever(FIELD_OF_VIEW_LEVER).is_some() {
            format!("; {FIELD_OF_VIEW_LEVER} decides this flight")
        } else {
            String::new()
        }
    );
}

/// **The mission menu's Enter on the field of view**: the next multiple of
/// five above `degrees`, and past the top of the range its bottom.
#[must_use]
pub fn next_field_of_view(degrees: u8) -> u8 {
    let up = (degrees / 5 + 1) * 5;
    if up > FIELD_OF_VIEW_RANGE.1 {
        FIELD_OF_VIEW_RANGE.0
    } else {
        up.max(FIELD_OF_VIEW_RANGE.0)
    }
}

/// **The field of view in words** for a frame `aspect` wide: the vertical
/// angle and the angle across, "60° (91° across)".
#[must_use]
pub fn field_of_view_words(degrees: u8, aspect: f32) -> String {
    let across = degrees_across(f32::from(degrees), aspect);
    format!("{degrees}\u{00b0} ({across:.0}\u{00b0} across)")
}

fn field_of_view_of(lever: Option<&str>, page: Graphics) -> f32 {
    let (low, high) = (
        f32::from(FIELD_OF_VIEW_RANGE.0),
        f32::from(FIELD_OF_VIEW_RANGE.1),
    );
    lever
        .and_then(|v| v.trim().parse::<f32>().ok())
        .filter(|v| v.is_finite())
        .unwrap_or_else(|| f32::from(page.field_of_view))
        .clamp(low, high)
}

/// **The render scale's default**, percent: the whole frame, which draws
/// what the client drew before the row.
pub const RENDER_SCALE_DEFAULT: u8 = 100;

/// **The shares the row and the lever hold to**, percent of each side,
/// inclusive: the device's own range (`hardware::scene_scale::RANGE`).
pub const RENDER_SCALE_RANGE: (u8, u8) = crate::hardware::scene_scale::RANGE;

/// The render scale's lever: percent of each side, held inside the range.
pub const RENDER_SCALE_LEVER: &str = "MERCS_RENDER_SCALE";

/// **The *Dynamic scale* row's choices**, the floor in percent, 0 for OFF.
pub const DYNAMIC_SCALE_FLOORS: [u8; 5] = [0, 90, 80, 67, 50];

/// The *Dynamic scale* row's default: the platform's floor
/// (`hardware::scale_dynamic::DEFAULT_FLOOR`), OFF on macOS.
#[must_use]
pub fn dynamic_scale_default() -> u8 {
    crate::hardware::scale_dynamic::floor_of(None).unwrap_or(0)
}

impl Graphics {
    /// The *Dynamic scale* row's floor, `None` for OFF.
    #[must_use]
    pub const fn dynamic_scale_floor(&self) -> Option<u8> {
        if self.dynamic_scale == 0 {
            None
        } else {
            Some(self.dynamic_scale)
        }
    }
}

/// **The render scale**, percent (ADR 0186): `MERCS_RENDER_SCALE` where it
/// is set and reads as a number (a trailing `%` allowed), else the page's,
/// held inside [`RENDER_SCALE_RANGE`]. Read every frame, so a change on the
/// page applies at once. A self-test never reads the page's, so it draws
/// the whole frame unless the lever says otherwise.
#[must_use]
pub fn render_scale() -> u8 {
    render_scale_of(
        lever(RENDER_SCALE_LEVER).as_deref(),
        played().map_or(RENDER_SCALE_DEFAULT, |g| g.render_scale),
    )
}

fn render_scale_of(lever: Option<&str>, page: u8) -> u8 {
    lever
        .and_then(|v| v.trim().trim_end_matches('%').trim().parse::<f32>().ok())
        .filter(|v| v.is_finite())
        .map_or(page, |v| {
            v.round().clamp(
                f32::from(RENDER_SCALE_RANGE.0),
                f32::from(RENDER_SCALE_RANGE.1),
            ) as u8
        })
        .clamp(RENDER_SCALE_RANGE.0, RENDER_SCALE_RANGE.1)
}

/// The foliage's distance, percent of the reach it was first built with:
/// from Low's suggestion to four times the built reach.
pub const FOLIAGE_DISTANCE_RANGE: (u16, u16) = (30, 400);

/// The row's step, percent.
pub const FOLIAGE_DISTANCE_STEP: u16 = 5;

/// The reach the foliage was first built with (ADR 0209), percent: what a
/// run under no settings draws, as before the row.
pub const FOLIAGE_DISTANCE_BUILT: u16 = 100;

/// The foliage distance's lever: percent, held inside the range.
pub const FOLIAGE_DISTANCE_LEVER: &str = "MERCS_FOLIAGE_DISTANCE";

/// **The foliage's distance**, percent (ADR 0209, section 2):
/// `MERCS_FOLIAGE_DISTANCE` where it is set and reads as a number (a
/// trailing `%` allowed), else the page's in effect, else, for a run that
/// plays under no settings (a self-test, a review, the GTX 960's census),
/// the reach as first built. Read every frame, so a change on the page
/// applies at once.
#[must_use]
pub fn foliage_distance() -> u16 {
    foliage_distance_of(
        lever(FOLIAGE_DISTANCE_LEVER).as_deref(),
        played().map(|g| g.foliage_distance_in_effect()),
    )
}

fn foliage_distance_of(lever: Option<&str>, page: Option<u16>) -> u16 {
    lever
        .and_then(|v| v.trim().trim_end_matches('%').trim().parse::<f32>().ok())
        .filter(|v| v.is_finite())
        .map_or(page.unwrap_or(FOLIAGE_DISTANCE_BUILT), |v| {
            v.round().clamp(
                f32::from(FOLIAGE_DISTANCE_RANGE.0),
                f32::from(FOLIAGE_DISTANCE_RANGE.1),
            ) as u16
        })
        .clamp(FOLIAGE_DISTANCE_RANGE.0, FOLIAGE_DISTANCE_RANGE.1)
}

/// **The foliage's distance in words**: the percent and how far a tuft
/// half a metre tall then stands, "150% (a 50 cm tuft to 234 m)".
#[must_use]
pub fn foliage_distance_words(percent: u16) -> String {
    let metres = crate::dressing::foliage::tuft_stands_to(percent, 0.5);
    format!("{percent}% (a 50 cm tuft to {metres:.0} m)")
}

/// The quality level's lever: `low`, `medium`, `high` or `max`.
pub const QUALITY_LEVER: &str = "MERCS_QUALITY";

/// **The settings a run plays under**, where it has any (ADR 0189): the
/// file's for a game played, with [`QUALITY_LEVER`]'s level laid over it
/// where the lever names one; a fresh install's with that level for a run
/// that never read the file but names one (a self-test, the census: a
/// level flown without a file); and `None` for a run with neither, which
/// draws what it drew before any of these rows existed.
#[must_use]
pub fn played() -> Option<Graphics> {
    played_of(lever(QUALITY_LEVER).as_deref(), is_active().then(current))
}

fn played_of(lever: Option<&str>, file: Option<Graphics>) -> Option<Graphics> {
    match lever.and_then(Quality::from_word) {
        Some(level) => {
            let mut graphics = file.unwrap_or_default();
            graphics.set_quality(level);
            Some(graphics)
        }
        None => file,
    }
}

/// **A lever's word** (ADR 0189): the environment's where it is set, else
/// the word the settings a run plays under give it ([`played`],
/// [`Graphics::lever_word`]), else none. What the rows a quality level
/// sets are read through, so a lever still wins and a run with no
/// settings reads what it always read.
#[must_use]
pub fn word(name: &str) -> Option<String> {
    lever(name).or_else(|| {
        played()?.lever_word(
            name,
            crate::hardware::compression::shipped_root().is_some(),
            crate::hardware::image_look::classic_images(),
        )
    })
}

/// The scale-up filter's lever: `linear` or `fsr`.
pub const UPSCALING_LEVER: &str = "MERCS_UPSCALING";

/// **The scale-up's filter** (ADR 0186): `MERCS_UPSCALING` where it names
/// one, else the page's. Read every frame, so a change applies at once.
#[must_use]
pub fn upscaling() -> Upscaling {
    upscaling_of(
        lever(UPSCALING_LEVER).as_deref(),
        played().unwrap_or_default().upscaling,
    )
}

fn upscaling_of(lever: Option<&str>, page: Upscaling) -> Upscaling {
    match lever.map(|v| v.trim().to_ascii_lowercase()).as_deref() {
        Some("fsr") => Upscaling::Fsr,
        Some("linear") => Upscaling::Linear,
        _ => page,
    }
}

/// The anti-aliasing's lever: `off` or `smaa`.
pub const ANTI_ALIASING_LEVER: &str = "MERCS_ANTI_ALIASING";

/// **A flight's anti-aliasing** (ADR 0187): `MERCS_ANTI_ALIASING` where it
/// names one; else the page's for a game played, and **none for a run
/// that never read the file** (a self-test, a review, a probe; a flight
/// started by a launcher does read it), so the frame-exact checks draw
/// the frames they always have.
/// Read every frame, so a change applies at once.
#[must_use]
pub fn anti_aliasing() -> AntiAliasing {
    anti_aliasing_of(
        lever(ANTI_ALIASING_LEVER).as_deref(),
        played().map(|g| g.anti_aliasing),
    )
}

fn anti_aliasing_of(lever: Option<&str>, page: Option<AntiAliasing>) -> AntiAliasing {
    match lever.map(|v| v.trim().to_ascii_lowercase()).as_deref() {
        Some("smaa") => AntiAliasing::Smaa,
        Some("off") => AntiAliasing::Off,
        _ => page.unwrap_or(AntiAliasing::Off),
    }
}

/// The frame rate cap's choices, frames a second; 0 is none.
pub const FRAME_CAPS: [u16; 9] = [0, 30, 40, 45, 60, 72, 90, 120, 144];

/// The frame rate cap's lever: a number of frames a second, or `off`.
pub const FRAME_CAP_LEVER: &str = "MERCS_FRAME_CAP";

/// **The frame rate cap a fresh install and a run without a settings file
/// take**: 60 on Android (the owner, 2026-11-29: uncapped, his phone's SoC
/// ran at 90 to 100 C chasing the 165 Hz panel, at 60 about 71 C with High
/// holding 60), none elsewhere.
pub const DEFAULT_FRAME_CAP: u16 = if cfg!(target_os = "android") { 60 } else { 0 };

/// **The frame rate cap** (`frame_limit`): `MERCS_FRAME_CAP` where it names
/// one; else the page's for a game played, and **none for a run that never
/// read the file** (a self-test, a review, a replay), so the frame-exact
/// checks are never paced. Read every frame.
#[must_use]
pub fn frame_cap() -> Option<u16> {
    frame_cap_of(
        lever(FRAME_CAP_LEVER).as_deref(),
        played().map(|g| g.frame_cap),
        DEFAULT_FRAME_CAP,
    )
}

fn frame_cap_of(lever: Option<&str>, page: Option<u16>, default: u16) -> Option<u16> {
    let cap = match lever.map(str::trim) {
        Some(value) if value.eq_ignore_ascii_case("off") => 0,
        Some(value) => value.parse().unwrap_or_else(|_| page.unwrap_or(default)),
        None => page.unwrap_or(default),
    };
    (cap > 0).then_some(cap)
}

/// The displays' refresh's lever: `20`, `30`, `60`, or `frame` for every
/// frame.
pub const DISPLAY_REFRESH_LEVER: &str = "MERCS_DISPLAY_REFRESH";

/// **The cockpit displays' refresh** (ADR 0188): `MERCS_DISPLAY_REFRESH`
/// where it names one; else the page's for a game played, and **every
/// frame for a run that never read the file** (a self-test, a review, a
/// probe; a flight started by a launcher does read it), so the frame-exact
/// checks draw every display every frame as they always have. Read every
/// frame.
#[must_use]
pub fn display_refresh() -> DisplayRefresh {
    display_refresh_of(
        lever(DISPLAY_REFRESH_LEVER).as_deref(),
        played().map(|g| g.display_refresh),
    )
}

fn display_refresh_of(lever: Option<&str>, page: Option<DisplayRefresh>) -> DisplayRefresh {
    match lever.map(|v| v.trim().to_ascii_lowercase()).as_deref() {
        Some("20") => DisplayRefresh::Hz20,
        Some("30") => DisplayRefresh::Hz30,
        Some("60") => DisplayRefresh::Hz60,
        Some("frame" | "every" | "off") => DisplayRefresh::Frame,
        _ => page.unwrap_or(DisplayRefresh::Frame),
    }
}

/// **The render scale in words** for a window of `frame`: the share and
/// the size the scene is drawn at, "67% (1286 x 724)"; the whole frame is
/// "100% (off)".
#[must_use]
pub fn render_scale_words(percent: u8, frame: (u32, u32)) -> String {
    if percent >= RENDER_SCALE_RANGE.1 {
        return "100% (off)".to_owned();
    }
    let (w, h) = crate::hardware::scene_scale::scaled(frame, percent);
    format!("{percent}% ({w} x {h})")
}

/// **The angle across** a vertical field of `vertical_degrees` gives a
/// frame `aspect` wide (its width over its height), in degrees: what the
/// row shows beside the vertical angle.
#[must_use]
pub fn degrees_across(vertical_degrees: f32, aspect: f32) -> f32 {
    2.0 * ((vertical_degrees.to_radians() / 2.0).tan() * aspect)
        .atan()
        .to_degrees()
}

/// **The field at or below which the Field of view rows suggest the Quiet
/// cockpit**, degrees vertical (the owner, 2026-11-05: "perhaps suggest
/// setting the full (quiet mode) HUD on at 45 degrees or below"): there the
/// dash's three displays are cut by the frame's bottom, the side ones
/// mostly off it. See ADR 0153, *The hint at the narrow end*.
pub const DASH_HINT_FIELD: u8 = 45;

/// **Whether the Field of view rows show the hint** that the dash's
/// displays leave the view and the Quiet cockpit puts every instrument on
/// the HUD: a field of `degrees` at or below [`DASH_HINT_FIELD`], under the
/// Enhanced HUD (`enhanced`), in the Active mode, with the displays in view
/// (`displays_in_view`: not the chase camera, not a chassis without an
/// interior). Only a suggestion: nothing switches the mode for the player.
#[must_use]
pub fn dash_hint(
    degrees: f32,
    enhanced: bool,
    mode: crate::cockpit_modes::Mode,
    displays_in_view: bool,
) -> bool {
    enhanced
        && mode == crate::cockpit_modes::Mode::Active
        && displays_in_view
        && degrees <= f32::from(DASH_HINT_FIELD) + 0.001
}

/// Whether the Enhanced HUD draws `element` where it is placed on the HUD.
#[must_use]
pub fn hud_element_on(element: crate::cockpit_modes::Element) -> bool {
    current().hud_elements.on(element)
}

/// Whether the Enhanced HUD draws the lead marker.
#[must_use]
pub fn lead_marker_on() -> bool {
    current().hud_elements.lead
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Audit step: 8 tests folded into one; each block is one of them, named in its
    /// assertion messages.
    #[test]
    fn the_rows_default_and_a_file_from_before_reads_as_the_default() {
        // the_frame_cap_is_the_levers_then_the_pages
        // **The frame rate cap**: the platform's default ([`DEFAULT_FRAME_CAP`]:
        // none on the desktop, 60 on Android) for a fresh install and a run that
        // read no file; the page's otherwise; the lever over both, `off` for
        // none. A settings file from before the row reads the default.
        {
            assert_eq!(
                Graphics::default().frame_cap,
                DEFAULT_FRAME_CAP,
                "the_frame_cap_is_the_levers_then_the_pages"
            );
            assert_eq!(
                DEFAULT_FRAME_CAP,
                if cfg!(target_os = "android") { 60 } else { 0 },
                "the_frame_cap_is_the_levers_then_the_pages"
            );
            for default in [0, 60] {
                assert_eq!(
                    frame_cap_of(None, None, default),
                    (default > 0).then_some(60),
                    "the_frame_cap_is_the_levers_then_the_pages"
                );
                assert_eq!(
                    frame_cap_of(None, Some(0), default),
                    None,
                    "the_frame_cap_is_the_levers_then_the_pages"
                );
                assert_eq!(
                    frame_cap_of(None, Some(60), default),
                    Some(60),
                    "the_frame_cap_is_the_levers_then_the_pages"
                );
                assert_eq!(
                    frame_cap_of(Some("30"), Some(60), default),
                    Some(30),
                    "the_frame_cap_is_the_levers_then_the_pages"
                );
                assert_eq!(
                    frame_cap_of(Some("off"), Some(60), default),
                    None,
                    "the_frame_cap_is_the_levers_then_the_pages"
                );
                assert_eq!(
                    frame_cap_of(Some("off"), None, default),
                    None,
                    "the_frame_cap_is_the_levers_then_the_pages"
                );
            }
            assert_eq!(
                FRAME_CAPS[0], 0,
                "the_frame_cap_is_the_levers_then_the_pages"
            );
            assert_eq!(
                FRAME_CAPS[1], 30,
                "the_frame_cap_is_the_levers_then_the_pages"
            );
            let before: Graphics = serde_json::from_str(r#"{"vsync":true}"#).unwrap();
            assert_eq!(
                before.frame_cap, DEFAULT_FRAME_CAP,
                "the_frame_cap_is_the_levers_then_the_pages"
            );
        }
        // the_performance_overlay_is_the_levers_then_the_pages
        // **The performance overlay**: off by default and for a file from
        // before the row; the page's; the lever over it.
        {
            assert!(
                !Graphics::default().performance_overlay,
                "the_performance_overlay_is_the_levers_then_the_pages"
            );
            let before: Graphics = serde_json::from_str(r#"{"vsync":true}"#).unwrap();
            assert!(
                !before.performance_overlay,
                "the_performance_overlay_is_the_levers_then_the_pages"
            );
            let on = Graphics {
                performance_overlay: true,
                ..Graphics::default()
            };
            assert!(
                performance_overlay_of(None, on),
                "the_performance_overlay_is_the_levers_then_the_pages"
            );
            assert!(
                !performance_overlay_of(Some("off"), on),
                "the_performance_overlay_is_the_levers_then_the_pages"
            );
            assert!(
                performance_overlay_of(Some(" ON "), Graphics::default()),
                "the_performance_overlay_is_the_levers_then_the_pages"
            );
            let text = serde_json::to_string(&on).unwrap();
            assert!(
                text.contains("\"performance_overlay\":true"),
                "the_performance_overlay_is_the_levers_then_the_pages: {text}"
            );
        }
        // the_headsets_recoil_is_off_unless_asked
        // **The headset's recoil**: off by default and for a file from before
        // the row; the page's; the lever over it.
        {
            assert!(
                !Graphics::default().vr_recoil,
                "the_headsets_recoil_is_off_unless_asked"
            );
            let before: Graphics = serde_json::from_str(r#"{"vsync":true}"#).unwrap();
            assert!(!before.vr_recoil, "the_headsets_recoil_is_off_unless_asked");
            let on = Graphics {
                vr_recoil: true,
                ..Graphics::default()
            };
            assert!(
                vr_recoil_of(None, on),
                "the_headsets_recoil_is_off_unless_asked"
            );
            assert!(
                !vr_recoil_of(Some("off"), on),
                "the_headsets_recoil_is_off_unless_asked"
            );
            assert!(
                vr_recoil_of(Some(" ON "), Graphics::default()),
                "the_headsets_recoil_is_off_unless_asked"
            );
            assert!(
                !vr_recoil_of(None, Graphics::default()),
                "the_headsets_recoil_is_off_unless_asked"
            );
            let text = serde_json::to_string(&on).unwrap();
            assert!(
                text.contains("\"vr_recoil\":true"),
                "the_headsets_recoil_is_off_unless_asked: {text}"
            );
        }
        // the_bloom_and_the_heat_glow_are_on_unless_turned_off
        // **The bloom and the heat glow**: on by default and for a file from
        // before their rows (the owner, checklist 3); off kept.
        {
            let fresh = Graphics::default();
            assert!(
                fresh.bloom && fresh.heat_glow,
                "the_bloom_and_the_heat_glow_are_on_unless_turned_off"
            );
            let before: Graphics = serde_json::from_str(r#"{"vsync":true}"#).unwrap();
            assert!(
                before.bloom && before.heat_glow,
                "the_bloom_and_the_heat_glow_are_on_unless_turned_off"
            );
            let off = Graphics {
                bloom: false,
                heat_glow: false,
                ..Graphics::default()
            };
            let text = serde_json::to_string(&off).unwrap();
            assert!(
                text.contains("\"bloom\":false"),
                "the_bloom_and_the_heat_glow_are_on_unless_turned_off: {text}"
            );
            assert!(
                text.contains("\"heat_glow\":false"),
                "the_bloom_and_the_heat_glow_are_on_unless_turned_off: {text}"
            );
            let back: Graphics = serde_json::from_str(&text).unwrap();
            assert_eq!(
                back, off,
                "the_bloom_and_the_heat_glow_are_on_unless_turned_off"
            );
        }
        // a_fresh_install_is_high
        // **A fresh install's rows make High** (the owner, 2026-11-29: the
        // phone starts at High, as the desktop does).
        {
            assert_eq!(
                Graphics::default().quality(),
                Some(Quality::High),
                "a_fresh_install_is_high"
            );
        }
        // the_dressing_is_on_unless_the_new_row_says
        // **The world dressing is on by default, under a new name** (item 1
        // of the next ten): a file from before, which named `dressing` false
        // whether or not anyone had chosen it, takes the default; the new
        // name is kept as written.
        {
            assert!(
                Graphics::default().dressing,
                "the_dressing_is_on_unless_the_new_row_says"
            );
            let before: Graphics =
                serde_json::from_str(r#"{"dressing":false,"dressing_density":50}"#).unwrap();
            assert!(
                before.dressing,
                "the_dressing_is_on_unless_the_new_row_says: the old name is read no more"
            );
            assert_eq!(
                before.dressing_density, 50,
                "the_dressing_is_on_unless_the_new_row_says"
            );
            let off: Graphics = serde_json::from_str(r#"{"world_dressing":false}"#).unwrap();
            assert!(!off.dressing, "the_dressing_is_on_unless_the_new_row_says");
            let text = serde_json::to_string(&off).unwrap();
            assert!(
                text.contains("\"world_dressing\":false") && !text.contains("\"dressing\":"),
                "the_dressing_is_on_unless_the_new_row_says: {text}"
            );
        }
        // a_blasts_shadows_are_on_unless_the_word_says
        // **A blast's shadows by the lever's word** (ADR 0190): off by the
        // words the lever always took, and on for anything else or nothing,
        // as before the row; the simple cube's word, which the row had until
        // the owner's flight of 2026-11-11, among them.
        {
            use BlastShadows::{Off, On};
            assert_eq!(
                BlastShadows::of(None),
                On,
                "a_blasts_shadows_are_on_unless_the_word_says"
            );
            for word in ["off", " OFF ", "0", "no", "false"] {
                assert_eq!(
                    BlastShadows::of(Some(word)),
                    Off,
                    "a_blasts_shadows_are_on_unless_the_word_says: {word}"
                );
            }
            for word in ["on", "full", "simple", "Simple", "", "1"] {
                assert_eq!(
                    BlastShadows::of(Some(word)),
                    On,
                    "a_blasts_shadows_are_on_unless_the_word_says: {word}"
                );
            }
            // Each row's word reads back as the row.
            for row in [Off, On] {
                assert_eq!(
                    BlastShadows::of(row.word()),
                    row,
                    "a_blasts_shadows_are_on_unless_the_word_says"
                );
            }
            // A file from before the rows takes the whole of both, and one
            // written while the row had three choices reads its two as on.
            let before: Graphics = serde_json::from_str(r#"{"render_scale":100}"#).unwrap();
            assert_eq!(
                before.blast_shadows, On,
                "a_blasts_shadows_are_on_unless_the_word_says"
            );
            assert_eq!(
                before.cockpit_lights,
                CockpitLights::Full,
                "a_blasts_shadows_are_on_unless_the_word_says"
            );
            for word in ["simple", "full", "on"] {
                let file: Graphics =
                    serde_json::from_str(&format!(r#"{{"blast_shadows":"{word}"}}"#)).unwrap();
                assert_eq!(
                    file.blast_shadows, On,
                    "a_blasts_shadows_are_on_unless_the_word_says: {word}"
                );
            }
            let off: Graphics = serde_json::from_str(r#"{"blast_shadows":"off"}"#).unwrap();
            assert_eq!(
                off.blast_shadows, Off,
                "a_blasts_shadows_are_on_unless_the_word_says"
            );
        }
        // a_run_plays_under_its_file_its_levers_level_or_nothing
        // **The settings a run plays under** (ADR 0189): the file's for a game
        // played; the level the lever names laid over it, or over a fresh
        // install's for a run with no file; none for a run with neither, and
        // a lever that names no level changes nothing.
        {
            assert_eq!(
                played_of(None, None),
                None,
                "a_run_plays_under_its_file_its_levers_level_or_nothing"
            );
            assert_eq!(
                played_of(Some("ultra"), None),
                None,
                "a_run_plays_under_its_file_its_levers_level_or_nothing"
            );
            let file = Graphics {
                field_of_view: 70,
                render_scale: 90,
                ..Graphics::default()
            };
            assert_eq!(
                played_of(None, Some(file)),
                Some(file),
                "a_run_plays_under_its_file_its_levers_level_or_nothing"
            );
            assert_eq!(
                played_of(Some("ultra"), Some(file)),
                Some(file),
                "a_run_plays_under_its_file_its_levers_level_or_nothing"
            );
            let low = played_of(Some("low"), None).expect("a level flown without a file");
            assert_eq!(
                low.quality(),
                Some(Quality::Low),
                "a_run_plays_under_its_file_its_levers_level_or_nothing"
            );
            assert_eq!(
                low.render_scale,
                Quality::Low.render_scale(),
                "a_run_plays_under_its_file_its_levers_level_or_nothing"
            );
            assert_eq!(
                low.texture_size,
                TextureSize::S512,
                "a_run_plays_under_its_file_its_levers_level_or_nothing"
            );
            assert_eq!(
                low.anti_aliasing,
                AntiAliasing::Smaa,
                "a_run_plays_under_its_file_its_levers_level_or_nothing: a fresh install's"
            );
            let over = played_of(Some("medium"), Some(file)).expect("a level over the file");
            assert_eq!(
                over.quality(),
                Some(Quality::Medium),
                "a_run_plays_under_its_file_its_levers_level_or_nothing"
            );
            assert_eq!(
                over.render_scale,
                Quality::Medium.render_scale(),
                "a_run_plays_under_its_file_its_levers_level_or_nothing"
            );
            assert_eq!(
                over.field_of_view, 70,
                "a_run_plays_under_its_file_its_levers_level_or_nothing: the file's other rows"
            );
        }
    }

    /// The file reads what it writes, spells its choices as the levers do,
    /// and a file missing a setting takes that setting's default.
    #[test]
    fn the_file_round_trips_and_a_missing_setting_takes_its_default() {
        let graphics = Graphics {
            version: SETTINGS_VERSION,
            renderer: Renderer::Software,
            world_renderer: WorldRenderer::Cpu,
            resolution: (1920, 1080),
            fullscreen: true,
            vsync: false,
            frame_cap: 60,
            texture_filter: Filter::Nearest,
            texture_mips: TextureMips::Off,
            mech_textures: MechTextures::Full,
            dash_model: DashModel::Silhouettes,
            cockpit_bob: 8,
            cockpit_mode: CockpitMode::Quiet,
            reduce_flashing: true,
            clouds: Some(Clouds::Medium),
            hud_elements: HudElements {
                compass: false,
                ..HudElements::default()
            },
            record_flights: true,
            dressing: true,
            dressing_density: 50,
            vr_hud: crate::vr_hud_place::Placement {
                distance_cm: 150,
                size_degrees: 60,
                dash_hide: true,
                layout: crate::vr_hud_place::layout::Layout::Horizon,
                stamp: crate::vr_hud_place::STAMP,
                compass_pitch: 22,
                classic: crate::vr_hud_place::classic::Lock::Horizon,
                centre_drop: Some(7),
            },
            horizon_fog: false,
            lightning: false,
            particle_resolution: ParticleResolution::Half,
            field_of_view: 72,
            render_scale: 80,
            dynamic_scale: 50,
            dynamic_scale_offered: true,
            upscaling: Upscaling::Linear,
            anti_aliasing: AntiAliasing::Off,
            display_refresh: DisplayRefresh::Hz30,
            world_textures: WorldTextures::Remade,
            ground_detail: false,
            shadows: Shadows::Near,
            window_glass: false,
            blast_shadows: BlastShadows::Off,
            cockpit_lights: CockpitLights::Shortest,
            texture_size: TextureSize::S1024,
            foliage_distance: 250,
            telemetry: TelemetryOutput::SimHub,
            performance_overlay: true,
            vr_recoil: true,
            bloom: false,
            heat_glow: false,
            shockwave: false,
        };
        let text = serde_json::to_string(&graphics).unwrap();
        assert!(
            text.contains("\"software\"")
                && text.contains("\"nearest\"")
                && text.contains("\"full\"")
                && text.contains("\"world_renderer\":\"cpu\"")
                && text.contains("\"texture_mips\":\"off\"")
                && text.contains("\"particle_resolution\":\"half\"")
                && text.contains("\"field_of_view\":72")
                && text.contains("\"render_scale\":80")
                && text.contains("\"dynamic_scale\":50")
                && text.contains("\"upscaling\":\"linear\"")
                && text.contains("\"anti_aliasing\":\"off\"")
                && text.contains("\"display_refresh\":\"hz30\"")
                && text.contains("\"world_textures\":\"remade\"")
                && text.contains("\"ground_detail\":false")
                && text.contains("\"shadows\":\"near\"")
                && text.contains("\"window_glass\":false")
                && text.contains("\"blast_shadows\":\"off\"")
                && text.contains("\"cockpit_lights\":\"shortest\"")
                && text.contains("\"texture_size\":\"1024\"")
                && text.contains("\"telemetry\":\"simhub\"")
                && text.contains("\"performance_overlay\":true")
                && text.contains("\"version\":2")
        );
        assert_eq!(serde_json::from_str::<Graphics>(&text).unwrap(), graphics);
        assert!(text.contains("\"silhouettes\"") && text.contains("\"quiet\""));
        // The version alone does not take the default: a file without one
        // is version 1 (`SETTINGS_VERSION`).
        let partial: Graphics = serde_json::from_str(r#"{"resolution":[1280,720]}"#).unwrap();
        assert_eq!(
            partial,
            Graphics {
                version: 1,
                dynamic_scale_offered: false,
                resolution: (1280, 720),
                ..Graphics::default()
            }
        );
    }

    /// **The owner's wave 2 defaults** (F3b, answers 1 and 12): a fresh
    /// profile draws the GPU world with mips, a file from before the mips
    /// row takes them on, and the row's choice is the lever's word.
    #[test]
    fn a_fresh_profile_draws_the_gpu_world_with_mips() {
        let fresh = Graphics::default();
        assert_eq!(fresh.world_renderer, WorldRenderer::Gpu);
        assert_eq!(fresh.texture_mips, TextureMips::On);
        assert_eq!(fresh.version, SETTINGS_VERSION);
        assert_eq!(world_renderer_of(None, fresh), WorldRenderer::Gpu);
        let before: Graphics = serde_json::from_str(r#"{"texture_filter":"linear"}"#).unwrap();
        assert_eq!(before.texture_mips, TextureMips::On);
        assert_eq!(
            TextureMips::On.word(),
            crate::hardware::image_look::DEFAULT_MIPS
        );
        assert_eq!(TextureMips::Off.word(), "off");
        let off: Graphics = serde_json::from_str(r#"{"texture_mips":"off"}"#).unwrap();
        assert_eq!(off.texture_mips, TextureMips::Off);
    }

    /// **A saved `"cpu"` is not overridden** (F3b): a version-1 file naming
    /// the stage keeps it and its version, through a save of any other
    /// setting, until the row is chosen; one naming the GPU world chose it
    /// and reads at version 2; the migration, where the owner turns it on,
    /// turns only the inherited stage. A version-2 file's `"cpu"` is a choice.
    #[test]
    fn a_saved_cpu_is_kept_until_the_row_is_chosen() {
        let inherited: Graphics =
            serde_json::from_str(r#"{"world_renderer":"cpu","vsync":false}"#).unwrap();
        assert_eq!(inherited.version, 1);
        assert!(inherited.inherits_the_stage());
        let kept = inherited.settled(false);
        let offered = Graphics {
            dynamic_scale_offered: true,
            ..inherited
        };
        assert_eq!(kept, offered, "kept, version and all");
        assert_eq!(world_renderer_of(None, kept), WorldRenderer::Cpu);
        let mut saved = kept;
        saved.cockpit_mode = CockpitMode::Quiet;
        let again: Graphics =
            serde_json::from_str(&serde_json::to_string(&saved).unwrap()).unwrap();
        assert!(
            again.settled(false).inherits_the_stage(),
            "another setting's save keeps it"
        );
        let mut chosen = again;
        chosen.choose_world_renderer(WorldRenderer::Cpu);
        assert!(!chosen.inherits_the_stage(), "the row's CPU is a choice");
        assert_eq!(chosen.version, SETTINGS_VERSION);
        assert_ne!(chosen, again, "so the row's click is saved");
        let migrated = inherited.settled(true);
        assert_eq!(migrated.world_renderer, WorldRenderer::Gpu);
        assert_eq!(migrated.version, SETTINGS_VERSION);
        assert_eq!(migrated.vsync, inherited.vsync);
        let gpu: Graphics = serde_json::from_str(r#"{"world_renderer":"gpu"}"#).unwrap();
        assert_eq!(gpu.settled(false).world_renderer, WorldRenderer::Gpu);
        assert_eq!(gpu.settled(false).version, SETTINGS_VERSION);
        let none: Graphics = serde_json::from_str(r#"{"vsync":false}"#).unwrap();
        assert!(
            !none.inherits_the_stage(),
            "a file from before the row takes the default"
        );
        assert_eq!(none.settled(false).world_renderer, WorldRenderer::Gpu);
        let chose: Graphics =
            serde_json::from_str(r#"{"version":2,"world_renderer":"cpu"}"#).unwrap();
        assert!(!chose.inherits_the_stage());
        for migrate in [false, true] {
            let offered = Graphics {
                dynamic_scale_offered: true,
                ..chose
            };
            assert_eq!(chose.settled(migrate), offered);
        }
        // The owner's call (F3b's question): until he says yes, kept.
        const { assert!(!MIGRATE_INHERITED_STAGE) };
    }

    /// Audit step: 4 tests folded into one; each block is one of them, named in its
    /// assertion messages.
    #[test]
    fn a_setting_round_trips_through_its_file_and_is_held_in_its_range() {
        // the_world_renderer_round_trips_and_its_lever_wins
        // **The world renderer**: a file from before it takes the default, the
        // file's choice stands with no lever, and a lever set over it wins,
        // `gpu` the resident world and any other word the stage, as the lever
        // read before it was an option.
        {
            let before: Graphics = serde_json::from_str(r#"{"vsync":false}"#).unwrap();
            assert_eq!(
                before.world_renderer, DEFAULT_WORLD_RENDERER,
                "the_world_renderer_round_trips_and_its_lever_wins"
            );
            for choice in [WorldRenderer::Cpu, WorldRenderer::Gpu] {
                let page = Graphics {
                    world_renderer: choice,
                    ..Graphics::default()
                };
                let text = serde_json::to_string(&page).unwrap();
                let read: Graphics = serde_json::from_str(&text).unwrap();
                assert_eq!(
                    read.world_renderer, choice,
                    "the_world_renderer_round_trips_and_its_lever_wins"
                );
                assert_eq!(
                    world_renderer_of(None, read),
                    choice,
                    "the_world_renderer_round_trips_and_its_lever_wins"
                );
                assert_eq!(
                    world_renderer_of(Some(" GPU "), read),
                    WorldRenderer::Gpu,
                    "the_world_renderer_round_trips_and_its_lever_wins"
                );
                assert_eq!(
                    world_renderer_of(Some("cpu"), read),
                    WorldRenderer::Cpu,
                    "the_world_renderer_round_trips_and_its_lever_wins"
                );
                assert_eq!(
                    world_renderer_of(Some("stage"), read),
                    WorldRenderer::Cpu,
                    "the_world_renderer_round_trips_and_its_lever_wins"
                );
            }
            let named: Graphics = serde_json::from_str(r#"{"world_renderer":"gpu"}"#).unwrap();
            assert_eq!(
                named.world_renderer,
                WorldRenderer::Gpu,
                "the_world_renderer_round_trips_and_its_lever_wins"
            );
            let named: Graphics = serde_json::from_str(r#"{"world_renderer":"cpu"}"#).unwrap();
            assert_eq!(
                named.world_renderer,
                WorldRenderer::Cpu,
                "the_world_renderer_round_trips_and_its_lever_wins"
            );
        }
        // the_particles_resolution_round_trips_through_the_file
        // **The particles' resolution** (ADR 0145): each of the three written
        // and read back through the file on disk, spelt as the lever spells
        // it; Dynamic for a fresh profile and for a file from before the row.
        {
            use crate::hardware::plumes_dynamic::Resolution;
            assert_eq!(
                Graphics::default().particle_resolution,
                ParticleResolution::Dynamic,
                "the_particles_resolution_round_trips_through_the_file"
            );
            let before: Graphics = serde_json::from_str(r#"{"horizon_fog":true}"#).unwrap();
            assert_eq!(
                before.particle_resolution,
                ParticleResolution::Dynamic,
                "the_particles_resolution_round_trips_through_the_file"
            );
            let folder = std::env::temp_dir().join(format!(
                "mercs-particles-{}-{:?}",
                std::process::id(),
                std::thread::current().id()
            ));
            let path = folder.join("graphics.json");
            for (choice, word, device) in [
                (ParticleResolution::Full, "full", Resolution::Full),
                (ParticleResolution::Half, "half", Resolution::Half),
                (ParticleResolution::Dynamic, "dynamic", Resolution::Dynamic),
            ] {
                let graphics = Graphics {
                    particle_resolution: choice,
                    ..Graphics::default()
                };
                save_to(&path, &graphics).unwrap();
                let text = std::fs::read_to_string(&path).unwrap();
                assert!(
                    text.contains(&format!("\"particle_resolution\": \"{word}\"")),
                    "the_particles_resolution_round_trips_through_the_file: {text}"
                );
                assert_eq!(
                    read_at(Some(&path)),
                    graphics,
                    "the_particles_resolution_round_trips_through_the_file"
                );
                assert_eq!(
                    choice.resolution(),
                    device,
                    "the_particles_resolution_round_trips_through_the_file"
                );
                assert_eq!(
                    device.word(),
                    word,
                    "the_particles_resolution_round_trips_through_the_file"
                );
            }
            let _ = std::fs::remove_dir_all(&folder);
        }
        // the_field_of_view_round_trips_and_is_held_in_its_range
        // **The field of view** (ADR 0153): 60 for a fresh profile and for a
        // file from before the row, an angle written and read back through the
        // file on disk, the lever over the page, and both held inside 45 to 80;
        // 60 vertical is about 91 across at 16:9.
        {
            assert_eq!(
                Graphics::default().field_of_view,
                60,
                "the_field_of_view_round_trips_and_is_held_in_its_range"
            );
            let before: Graphics = serde_json::from_str(r#"{"horizon_fog":true}"#).unwrap();
            assert_eq!(
                before.field_of_view, FIELD_OF_VIEW_DEFAULT,
                "the_field_of_view_round_trips_and_is_held_in_its_range"
            );
            assert_eq!(
                field_of_view_of(None, before),
                60.0,
                "the_field_of_view_round_trips_and_is_held_in_its_range"
            );
            let folder = std::env::temp_dir().join(format!(
                "mercs-field-{}-{:?}",
                std::process::id(),
                std::thread::current().id()
            ));
            let path = folder.join("graphics.json");
            let graphics = Graphics {
                field_of_view: 75,
                ..Graphics::default()
            };
            save_to(&path, &graphics).unwrap();
            let text = std::fs::read_to_string(&path).unwrap();
            assert!(
                text.contains("\"field_of_view\": 75"),
                "the_field_of_view_round_trips_and_is_held_in_its_range: {text}"
            );
            let read = read_at(Some(&path));
            assert_eq!(
                read, graphics,
                "the_field_of_view_round_trips_and_is_held_in_its_range"
            );
            assert_eq!(
                field_of_view_of(None, read),
                75.0,
                "the_field_of_view_round_trips_and_is_held_in_its_range"
            );
            let _ = std::fs::remove_dir_all(&folder);
            for (field, want) in [(10u8, 45.0), (45, 45.0), (80, 80.0), (200, 80.0)] {
                let page = Graphics {
                    field_of_view: field,
                    ..Graphics::default()
                };
                assert_eq!(
                    field_of_view_of(None, page),
                    want,
                    "the_field_of_view_round_trips_and_is_held_in_its_range"
                );
            }
            let page = Graphics::default();
            assert_eq!(
                field_of_view_of(Some(" 70 "), page),
                70.0,
                "the_field_of_view_round_trips_and_is_held_in_its_range"
            );
            assert_eq!(
                field_of_view_of(Some("100"), page),
                80.0,
                "the_field_of_view_round_trips_and_is_held_in_its_range"
            );
            assert_eq!(
                field_of_view_of(Some("wide"), page),
                60.0,
                "the_field_of_view_round_trips_and_is_held_in_its_range"
            );
            assert_eq!(
                field_of_view_of(Some("NaN"), page),
                60.0,
                "the_field_of_view_round_trips_and_is_held_in_its_range"
            );
            assert_eq!(
                degrees_across(60.0, 16.0 / 9.0).round(),
                91.0,
                "the_field_of_view_round_trips_and_is_held_in_its_range"
            );
            assert!(
                (degrees_across(60.0, 1.0) - 60.0).abs() < 1e-3,
                "the_field_of_view_round_trips_and_is_held_in_its_range"
            );
            assert_eq!(
                degrees_across(80.0, 32.0 / 9.0).round(),
                143.0,
                "the_field_of_view_round_trips_and_is_held_in_its_range"
            );
            assert_eq!(
                field_of_view_words(60, 16.0 / 9.0),
                "60\u{00b0} (91\u{00b0} across)",
                "the_field_of_view_round_trips_and_is_held_in_its_range"
            );
            let steps: Vec<u8> =
                std::iter::successors(Some(60u8), |d| Some(next_field_of_view(*d)))
                    .take(9)
                    .collect();
            assert_eq!(
                steps,
                [60, 65, 70, 75, 80, 45, 50, 55, 60],
                "the_field_of_view_round_trips_and_is_held_in_its_range"
            );
            assert_eq!(
                next_field_of_view(63),
                65,
                "the_field_of_view_round_trips_and_is_held_in_its_range"
            );
            assert_eq!(
                next_field_of_view(79),
                80,
                "the_field_of_view_round_trips_and_is_held_in_its_range"
            );
        }
        // the_render_scale_round_trips_and_is_held_in_its_range
        {
            assert_eq!(
                Graphics::default().render_scale,
                100,
                "the_render_scale_round_trips_and_is_held_in_its_range"
            );
            let before: Graphics = serde_json::from_str(r#"{"field_of_view":70}"#).unwrap();
            assert_eq!(
                before.render_scale, RENDER_SCALE_DEFAULT,
                "the_render_scale_round_trips_and_is_held_in_its_range"
            );
            let folder = std::env::temp_dir().join(format!(
                "mercs-scale-{}-{:?}",
                std::process::id(),
                std::thread::current().id()
            ));
            let path = folder.join("graphics.json");
            let graphics = Graphics {
                render_scale: 67,
                ..Graphics::default()
            };
            save_to(&path, &graphics).unwrap();
            let text = std::fs::read_to_string(&path).unwrap();
            assert!(
                text.contains("\"render_scale\": 67"),
                "the_render_scale_round_trips_and_is_held_in_its_range: {text}"
            );
            let read = read_at(Some(&path));
            assert_eq!(
                read, graphics,
                "the_render_scale_round_trips_and_is_held_in_its_range"
            );
            assert_eq!(
                render_scale_of(None, read.render_scale),
                67,
                "the_render_scale_round_trips_and_is_held_in_its_range"
            );
            let _ = std::fs::remove_dir_all(&folder);
            for (page, want) in [(0u8, 50), (50, 50), (80, 80), (100, 100), (200, 100)] {
                assert_eq!(
                    render_scale_of(None, page),
                    want,
                    "the_render_scale_round_trips_and_is_held_in_its_range"
                );
            }
            assert_eq!(
                render_scale_of(Some(" 75 "), 100),
                75,
                "the_render_scale_round_trips_and_is_held_in_its_range"
            );
            assert_eq!(
                render_scale_of(Some("66.6%"), 100),
                67,
                "the_render_scale_round_trips_and_is_held_in_its_range"
            );
            assert_eq!(
                render_scale_of(Some("10"), 100),
                50,
                "the_render_scale_round_trips_and_is_held_in_its_range"
            );
            assert_eq!(
                render_scale_of(Some("150"), 80),
                100,
                "the_render_scale_round_trips_and_is_held_in_its_range"
            );
            assert_eq!(
                render_scale_of(Some("half"), 80),
                80,
                "the_render_scale_round_trips_and_is_held_in_its_range"
            );
            assert_eq!(
                render_scale_of(Some("NaN"), 80),
                80,
                "the_render_scale_round_trips_and_is_held_in_its_range"
            );
            assert_eq!(
                render_scale_words(100, (1920, 1080)),
                "100% (off)",
                "the_render_scale_round_trips_and_is_held_in_its_range"
            );
            assert_eq!(
                render_scale_words(67, (1920, 1080)),
                "67% (1286 x 724)",
                "the_render_scale_round_trips_and_is_held_in_its_range"
            );
            assert_eq!(
                render_scale_words(50, (5120, 1440)),
                "50% (2560 x 720)",
                "the_render_scale_round_trips_and_is_held_in_its_range"
            );
        }
    }

    /// Audit step: 2 tests folded into one; each block is one of them, named in its
    /// assertion messages.
    #[test]
    fn the_saved_head_hud_moves_once_by_its_stamp() {
        // an_unstamped_v5_head_hud_moves_once_and_is_stamped
        // **V5's untouched head HUD moves once** (B5, the coordinator's call on
        // Q51): a file from before the stamp naming exactly 2 m and 80 degrees
        // reads at the current defaults, its other choices kept, and is
        // written back stamped at once; the same pair chosen after the stamp
        // stays; any other unstamped pair stays and the file is not written.
        {
            use crate::vr_hud_place::{DEFAULT_DISTANCE_CM, DEFAULT_SIZE_DEGREES, STAMP};
            let dir = std::env::temp_dir().join(format!("mercs-q51-{}", std::process::id()));
            std::fs::create_dir_all(&dir).unwrap();
            let path = dir.join("graphics.json");
            // N15's build wrote every field, V5's pair among them.
            let n15 = r#"{"version":2,"vr_hud":{"distance_cm":200,"size_degrees":80,"dash_hide":false,"layout":"horizon"}}"#;
            std::fs::write(&path, n15).unwrap();
            let read = read_at(Some(&path));
            assert_eq!(
                (
                    read.vr_hud.distance_cm,
                    read.vr_hud.size_degrees,
                    read.vr_hud.stamp
                ),
                (DEFAULT_DISTANCE_CM, DEFAULT_SIZE_DEGREES, STAMP),
                "an_unstamped_v5_head_hud_moves_once_and_is_stamped"
            );
            assert!(
                !read.vr_hud.dash_hide,
                "an_unstamped_v5_head_hud_moves_once_and_is_stamped"
            );
            // B9: a layout saved before its stamp moves to the cockpit-fixed one.
            assert_eq!(
                read.vr_hud.layout,
                crate::vr_hud_place::layout::Layout::Cockpit,
                "an_unstamped_v5_head_hud_moves_once_and_is_stamped"
            );
            let written = std::fs::read_to_string(&path).unwrap();
            assert!(
                written.contains(&format!("\"stamp\": {STAMP}")),
                "an_unstamped_v5_head_hud_moves_once_and_is_stamped: {written}"
            );
            assert_eq!(
                serde_json::from_str::<Graphics>(&written).unwrap(),
                read,
                "an_unstamped_v5_head_hud_moves_once_and_is_stamped"
            );
            // Chosen again once stamped: kept, and nothing written.
            let chosen = written
                .replace("\"distance_cm\": 1000", "\"distance_cm\": 200")
                .replace("\"size_degrees\": 55", "\"size_degrees\": 80");
            std::fs::write(&path, &chosen).unwrap();
            let again = read_at(Some(&path));
            assert_eq!(
                (again.vr_hud.distance_cm, again.vr_hud.size_degrees),
                (200, 80),
                "an_unstamped_v5_head_hud_moves_once_and_is_stamped"
            );
            assert_eq!(
                std::fs::read_to_string(&path).unwrap(),
                chosen,
                "an_unstamped_v5_head_hud_moves_once_and_is_stamped"
            );
            // Any other pair from before the stamp is a choice: it stays (the
            // layout already the default, so B9's move writes nothing either).
            for (distance, size) in [(200, 55), (1000, 80), (150, 60)] {
                let text = format!(
                    r#"{{"version":2,"vr_hud":{{"distance_cm":{distance},"size_degrees":{size},"dash_hide":true,"layout":"cockpit"}}}}"#
                );
                std::fs::write(&path, &text).unwrap();
                let kept = read_at(Some(&path));
                assert_eq!(
                    (
                        kept.vr_hud.distance_cm,
                        kept.vr_hud.size_degrees,
                        kept.vr_hud.stamp
                    ),
                    (distance, size, STAMP),
                    "an_unstamped_v5_head_hud_moves_once_and_is_stamped"
                );
                assert_eq!(
                    std::fs::read_to_string(&path).unwrap(),
                    text,
                    "an_unstamped_v5_head_hud_moves_once_and_is_stamped"
                );
            }
            // No file: a fresh install's, stamped: the defaults opening
            // borderless at the desktop's size, or in the window the
            // resolution's lever asks for; nothing written.
            std::fs::remove_file(&path).unwrap();
            let fresh = read_at_asked(Some(&path), false);
            assert_eq!(
                fresh,
                Graphics::fresh(false),
                "an_unstamped_v5_head_hud_moves_once_and_is_stamped"
            );
            assert!(
                fresh.fullscreen && fresh.dressing,
                "an_unstamped_v5_head_hud_moves_once_and_is_stamped"
            );
            assert_eq!(
                Graphics {
                    fullscreen: false,
                    ..fresh
                },
                if cfg!(target_os = "macos") {
                    Graphics {
                        render_scale: 75,
                        world_textures: WorldTextures::Remade,
                        ..Graphics::default()
                    }
                } else {
                    Graphics::default()
                },
                "an_unstamped_v5_head_hud_moves_once_and_is_stamped: a fresh install differs from the defaults in its window alone, \
             and on macOS in High's render scale and the remade textures by name"
            );
            assert_eq!(
                fresh.quality(),
                Some(Quality::High),
                "an_unstamped_v5_head_hud_moves_once_and_is_stamped"
            );
            assert_eq!(
                read_at_asked(Some(&path), true),
                Graphics::fresh(true),
                "an_unstamped_v5_head_hud_moves_once_and_is_stamped"
            );
            assert!(
                !Graphics::fresh(true).fullscreen,
                "an_unstamped_v5_head_hud_moves_once_and_is_stamped"
            );
            assert_eq!(
                read_at_asked(None, false),
                Graphics::default(),
                "an_unstamped_v5_head_hud_moves_once_and_is_stamped"
            );
            assert!(
                !path.exists(),
                "an_unstamped_v5_head_hud_moves_once_and_is_stamped"
            );
            std::fs::remove_dir_all(&dir).ok();
        }
        // the_owners_saved_layout_moves_once_to_the_cockpit
        // **The owner's file moves once to the cockpit-fixed layout** (B9, his
        // answer of 2026-10-18: "yes, the saved layout can be fixed up to
        // correctly set the cockpit default"): a copy of his `graphics.json` as
        // it stands (B8's stamp 3, `horizon` since 2026-10-17 23:45, Quiet)
        // reads at `cockpit`, stamped 4, every other choice of his kept, and is
        // written back at once; read again, nothing moves or is written; a
        // layout chosen after the stamp stays.
        {
            use crate::vr_hud_place::layout::Layout;
            let dir = std::env::temp_dir().join(format!("mercs-b9-{}", std::process::id()));
            std::fs::create_dir_all(&dir).unwrap();
            let path = dir.join("graphics.json");
            let his = r#"{"version":2,"renderer":"hardware","world_renderer":"gpu","resolution":[960,600],"fullscreen":false,"vsync":true,"texture_filter":"linear","texture_mips":"on","mech_textures":"full","dash_model":"model","cockpit_bob":2,"cockpit_mode":"quiet","reduce_flashing":false,"hud_elements":{"compass":true,"lance":true,"centre":true,"weapons":true,"target":true,"own":true,"console":true,"lead":true},"record_flights":false,"dressing":false,"dressing_density":100,"vr_hud":{"distance_cm":1000,"size_degrees":55,"dash_hide":true,"layout":"horizon","stamp":3,"compass_pitch":20},"horizon_fog":true,"lightning":true}"#;
            std::fs::write(&path, his).unwrap();
            let before: Graphics = serde_json::from_str(his).unwrap();
            let read = read_at(Some(&path));
            assert_eq!(
                read.vr_hud.layout,
                Layout::Cockpit,
                "the_owners_saved_layout_moves_once_to_the_cockpit"
            );
            assert_eq!(
                read.vr_hud.stamp,
                crate::vr_hud_place::CHOICE_STAMP,
                "the_owners_saved_layout_moves_once_to_the_cockpit"
            );
            assert_eq!(
                Graphics {
                    vr_hud: crate::vr_hud_place::Placement {
                        layout: Layout::Horizon,
                        stamp: 3,
                        ..read.vr_hud
                    },
                    // From before *Dynamic scale* was on by default.
                    dynamic_scale_offered: false,
                    ..read
                },
                before,
                "the_owners_saved_layout_moves_once_to_the_cockpit: nothing else of his moved"
            );
            let written = std::fs::read_to_string(&path).unwrap();
            assert!(
                written.contains("\"layout\": \"cockpit\""),
                "the_owners_saved_layout_moves_once_to_the_cockpit: {written}"
            );
            assert!(
                written.contains("\"stamp\": 4"),
                "the_owners_saved_layout_moves_once_to_the_cockpit: {written}"
            );
            assert_eq!(
                read_at(Some(&path)),
                read,
                "the_owners_saved_layout_moves_once_to_the_cockpit"
            );
            assert_eq!(
                std::fs::read_to_string(&path).unwrap(),
                written,
                "the_owners_saved_layout_moves_once_to_the_cockpit"
            );
            let chosen = written.replace("\"layout\": \"cockpit\"", "\"layout\": \"horizon\"");
            std::fs::write(&path, &chosen).unwrap();
            assert_eq!(
                read_at(Some(&path)).vr_hud.layout,
                Layout::Horizon,
                "the_owners_saved_layout_moves_once_to_the_cockpit"
            );
            assert_eq!(
                std::fs::read_to_string(&path).unwrap(),
                chosen,
                "the_owners_saved_layout_moves_once_to_the_cockpit"
            );
            std::fs::remove_dir_all(&dir).ok();
        }
    }

    /// Before an interactive start reads the file, every setting is the
    /// default, so a self-test draws what its levers say.
    #[test]
    fn a_self_test_never_reads_the_file() {
        assert_eq!(current(), Graphics::default());
    }

    /// **The cockpit's and the HUD's defaults are what flew before E8**:
    /// the models on the dash, 2% of the bounce, Active, flashing as it
    /// was, every element on; and a file from before them reads so.
    #[test]
    fn the_cockpit_defaults_are_what_flew_before() {
        let before: Graphics = serde_json::from_str(r#"{"vsync":false}"#).unwrap();
        assert_eq!(before.dash_model, DashModel::Model);
        assert_eq!(before.cockpit_bob, 2);
        assert_eq!(before.cockpit_mode, CockpitMode::Active);
        assert!(!before.reduce_flashing);
        assert_eq!(before.hud_elements, HudElements::default());
        // The horizon's fog band (N17) is on for a file from before its row,
        // the page's choice stands with no lever, and a lever set over it
        // wins: `off` or `0` declines it, any other word asks for it.
        assert!(before.horizon_fog);
        let off = Graphics {
            horizon_fog: false,
            ..Graphics::default()
        };
        assert!(!horizon_fog_of(None, off));
        assert!(horizon_fog_of(None, Graphics::default()));
        assert!(horizon_fog_of(Some("on"), off));
        assert!(!horizon_fog_of(Some(" OFF "), Graphics::default()));
        assert!(!horizon_fog_of(Some("0"), Graphics::default()));
        // Lightning's flashes (W8): on for a file from before the row, the
        // page's choice with no lever, and the lever over it.
        assert!(before.lightning);
        let dark = Graphics {
            lightning: false,
            ..Graphics::default()
        };
        assert!(!lightning_of(None, dark));
        assert!(lightning_of(None, Graphics::default()));
        assert!(lightning_of(Some("on"), dark));
        assert!(!lightning_of(Some(" OFF "), Graphics::default()));
        assert!(!lightning_of(Some("none"), Graphics::default()));
        let elements: HudElements = serde_json::from_str(r#"{"lance":false}"#).unwrap();
        assert!(!elements.on(crate::cockpit_modes::Element::Lance));
        assert!(elements.on(crate::cockpit_modes::Element::Compass));
    }

    /// **The *Dynamic scale* row** (the Mali lane's third session): a file
    /// from before it takes the platform's floor (67, OFF on macOS); OFF is
    /// 0 and is written and read back as it is. A file whose OFF was only the
    /// old default takes the new one, once.
    #[test]
    fn dynamic_scale_takes_the_platforms_floor() {
        let before: Graphics = serde_json::from_str(r#"{"render_scale":100}"#).unwrap();
        assert_eq!(before.dynamic_scale, dynamic_scale_default());
        assert_eq!(
            before.dynamic_scale_floor(),
            crate::hardware::scale_dynamic::floor_of(None)
        );
        let off = Graphics {
            dynamic_scale: 0,
            ..Graphics::default()
        };
        assert_eq!(off.dynamic_scale_floor(), None);
        let back: Graphics = serde_json::from_str(&serde_json::to_string(&off).unwrap()).unwrap();
        assert_eq!(back.dynamic_scale, 0);
        assert!(DYNAMIC_SCALE_FLOORS.contains(&dynamic_scale_default()));
        // Written while OFF was the default, and chosen since.
        let old: Graphics = serde_json::from_str(r#"{"dynamic_scale":0}"#).unwrap();
        let old = old.settled(false);
        assert_eq!(old.dynamic_scale, dynamic_scale_default());
        assert!(old.dynamic_scale_offered);
        assert_eq!(back.settled(false).dynamic_scale, 0, "an OFF chosen stays");
        let chosen: Graphics = serde_json::from_str(r#"{"dynamic_scale":80}"#).unwrap();
        assert_eq!(chosen.settled(false).dynamic_scale, 80);
    }

    /// **The render scale** (ADR 0186): the whole frame for a fresh profile
    /// and for a file from before the row, a share written and read back
    /// through the file on disk, the lever over the page (a `%` allowed),
    /// and both held inside 50 to 100; the row's words name the size.
    /// The foliage's distance: a fresh install's and a custom set's are
    /// High's, a row set by hand is held in its range, the lever wins, and
    /// a run under no settings draws the reach as first built.
    #[test]
    fn the_foliage_distance_is_the_rows_the_levels_or_the_levers() {
        let fresh: Graphics = serde_json::from_str("{}").unwrap();
        assert_eq!(fresh.foliage_distance, 0);
        assert_eq!(fresh.quality(), Some(Quality::High));
        assert_eq!(fresh.foliage_distance_in_effect(), 150);
        let custom = Graphics {
            window_glass: false,
            ..Graphics::default()
        };
        assert_eq!(custom.quality(), None);
        assert_eq!(custom.foliage_distance_in_effect(), 150);
        let wild = Graphics {
            foliage_distance: 9_000,
            ..Graphics::default()
        };
        assert_eq!(wild.foliage_distance_in_effect(), 400);
        let text = serde_json::to_string(&Graphics {
            foliage_distance: 200,
            ..Graphics::default()
        })
        .unwrap();
        assert!(text.contains("\"foliage_distance\":200"), "{text}");
        assert_eq!(foliage_distance_of(None, None), FOLIAGE_DISTANCE_BUILT);
        assert_eq!(foliage_distance_of(None, Some(75)), 75);
        assert_eq!(foliage_distance_of(Some(" 200% "), Some(75)), 200);
        assert_eq!(foliage_distance_of(Some("5"), Some(75)), 30);
        assert_eq!(foliage_distance_of(Some("far"), Some(75)), 75);
        assert_eq!(foliage_distance_words(100), "100% (a 50 cm tuft to 101 m)");
        assert_eq!(foliage_distance_words(150), "150% (a 50 cm tuft to 234 m)");
        assert_eq!(foliage_distance_words(200), "200% (a 50 cm tuft to 312 m)");
        assert_eq!(foliage_distance_words(30), "30% (a 50 cm tuft to 30 m)");
        // The lever's level sets the row as the page's does.
        let low = played_of(Some("low"), None).unwrap();
        assert_eq!(low.foliage_distance_in_effect(), 30);
        let max = played_of(Some("max"), Some(fresh)).unwrap();
        assert_eq!(max.foliage_distance_in_effect(), 200);
    }

    /// **The scale-up's filter** (ADR 0186): FSR for a fresh profile and
    /// for a file from before the row (the owner's default), the lever
    /// over the page, and a lever that names neither leaves the page's.
    #[test]
    fn the_upscaling_is_fsr_until_chosen_and_the_lever_wins() {
        assert_eq!(Graphics::default().upscaling, Upscaling::Fsr);
        let before: Graphics = serde_json::from_str(r#"{"render_scale":67}"#).unwrap();
        assert_eq!(before.upscaling, Upscaling::Fsr);
        let chosen: Graphics = serde_json::from_str(r#"{"upscaling":"linear"}"#).unwrap();
        assert_eq!(chosen.upscaling, Upscaling::Linear);
        assert_eq!(upscaling_of(None, Upscaling::Fsr), Upscaling::Fsr);
        assert_eq!(
            upscaling_of(Some(" FSR "), Upscaling::Linear),
            Upscaling::Fsr
        );
        assert_eq!(
            upscaling_of(Some("linear"), Upscaling::Fsr),
            Upscaling::Linear
        );
        assert_eq!(
            upscaling_of(Some("bicubic"), Upscaling::Fsr),
            Upscaling::Fsr
        );
        use crate::hardware::scene_scale::Filter;
        assert_eq!(Upscaling::Fsr.filter(), Filter::Fsr);
        assert_eq!(Upscaling::Linear.filter(), Filter::Linear);
    }

    /// **A flight's anti-aliasing** (ADR 0187): SMAA for a fresh profile
    /// and for a file from before the row (the owner's default); none for
    /// a run that never read the file; the lever over both, and a lever
    /// that names neither leaves what stood.
    #[test]
    fn the_anti_aliasing_is_smaa_for_a_game_and_none_for_a_self_test() {
        use AntiAliasing::{Off, Smaa};
        assert_eq!(Graphics::default().anti_aliasing, Smaa);
        let before: Graphics = serde_json::from_str(r#"{"render_scale":67}"#).unwrap();
        assert_eq!(before.anti_aliasing, Smaa);
        let chosen: Graphics = serde_json::from_str(r#"{"anti_aliasing":"off"}"#).unwrap();
        assert_eq!(chosen.anti_aliasing, Off);
        let of = anti_aliasing_of;
        // A game played takes the page's; a run that never read the file
        // draws none.
        assert_eq!(of(None, Some(Smaa)), Smaa);
        assert_eq!(of(None, Some(Off)), Off);
        assert_eq!(of(None, None), Off);
        // The lever over both.
        assert_eq!(of(Some(" SMAA "), None), Smaa);
        assert_eq!(of(Some("smaa"), Some(Off)), Smaa);
        assert_eq!(of(Some("off"), Some(Smaa)), Off);
        assert_eq!(of(Some("fxaa"), Some(Smaa)), Smaa);
        assert_eq!(of(Some("fxaa"), None), Off);
    }

    /// **The cockpit displays' refresh** (ADR 0188): 60 Hz for a fresh
    /// profile and for a file from before the row; every frame for a run
    /// that never read the file; the lever over both; 3, 6 and 9 ticks at
    /// the simulation's 181 a second, and nothing for every frame.
    #[test]
    fn the_display_refresh_is_sixty_for_a_game_and_every_frame_for_a_self_test() {
        use DisplayRefresh::{Frame, Hz20, Hz30, Hz60};
        assert_eq!(Graphics::default().display_refresh, Hz60);
        let before: Graphics = serde_json::from_str(r#"{"render_scale":67}"#).unwrap();
        assert_eq!(before.display_refresh, Hz60);
        let chosen: Graphics = serde_json::from_str(r#"{"display_refresh":"frame"}"#).unwrap();
        assert_eq!(chosen.display_refresh, Frame);
        let of = display_refresh_of;
        // A game played takes the page's; a run that never read the file
        // draws every frame.
        assert_eq!(of(None, Some(Hz60)), Hz60);
        assert_eq!(of(None, Some(Hz20)), Hz20);
        assert_eq!(of(None, None), Frame);
        // The lever over both.
        assert_eq!(of(Some("30"), None), Hz30);
        assert_eq!(of(Some(" 20 "), Some(Hz60)), Hz20);
        assert_eq!(of(Some("60"), Some(Frame)), Hz60);
        assert_eq!(of(Some("FRAME"), Some(Hz30)), Frame);
        assert_eq!(of(Some("every"), Some(Hz30)), Frame);
        assert_eq!(of(Some("144"), Some(Hz30)), Hz30);
        assert_eq!(of(Some("144"), None), Frame);
        assert_eq!(Hz60.ticks(181.0), 3);
        assert_eq!(Hz30.ticks(181.0), 6);
        assert_eq!(Hz20.ticks(181.0), 9);
        assert_eq!(Frame.ticks(181.0), 0);
    }

    /// **The quality levels** (ADR 0189): a fresh install is High; each
    /// level's rows are the proposal's; choosing one sets its rows and the
    /// render scale it suggests; a row moved off every level's makes none
    /// (the page's Custom), and the remade textures chosen by name still
    /// count as a level's.
    #[test]
    fn a_level_sets_its_rows_and_a_fresh_install_is_high() {
        use Quality::{High, Low, Max, Medium};
        let fresh = Graphics::default();
        assert_eq!(fresh.quality(), Some(High));
        // A fresh install's rows are High's to the row (on macOS the
        // remade textures by name, `LEVEL_TEXTURES`).
        assert_eq!(Graphics::fresh(false).quality_rows(), High.rows());
        // A file from before the rows is High's too.
        let before: Graphics = serde_json::from_str(r#"{"render_scale":100}"#).unwrap();
        assert_eq!(before.quality(), Some(High));

        let rows = |l: Quality| l.rows();
        assert_eq!(rows(Low).display_refresh, DisplayRefresh::Hz20);
        assert_eq!(rows(Medium).display_refresh, DisplayRefresh::Hz30);
        assert_eq!(rows(High).display_refresh, DisplayRefresh::Hz60);
        assert_eq!(rows(Max).display_refresh, DisplayRefresh::Frame);
        assert!(!rows(Low).ground_detail);
        assert_eq!(rows(Low).shadows, Shadows::Off);
        assert_eq!(rows(Medium).shadows, Shadows::Near);
        // Every level asks for the remade textures where their shipped
        // maps are found: Low too, at 512 (the owner, 2026-11-11).
        // And the window glass with them: a facade without it is a
        // texture the shipped maps do not hold.
        for level in Quality::ALL {
            assert_eq!(rows(level).world_textures, LEVEL_TEXTURES);
            assert!(rows(level).window_glass);
        }
        assert_eq!(
            Quality::ALL.map(Quality::texture_size),
            [
                TextureSize::S512,
                TextureSize::S2048,
                TextureSize::S2048,
                TextureSize::S2048
            ]
        );
        for level in [Medium, High, Max] {
            assert!(rows(level).ground_detail);
        }
        assert_eq!(rows(High).shadows, Shadows::Full);
        assert_eq!(rows(Max).shadows, Shadows::Full);
        // The two rows of ADR 0190: a blast's shadows off at Low and
        // Medium and on at High and Max (the owner, 2026-11-13, checklist
        // 18: off at Medium, since in bet2's tree-filled night city they
        // cost the GTX 960 2.84 ms); the cockpit's lights' reach shortest,
        // shorter, whole, whole.
        assert_eq!(
            Quality::ALL.map(|l| l.rows().blast_shadows),
            [
                BlastShadows::Off,
                BlastShadows::Off,
                BlastShadows::On,
                BlastShadows::On
            ]
        );
        assert_eq!(
            Quality::ALL.map(|l| l.rows().cockpit_lights),
            [
                CockpitLights::Shortest,
                CockpitLights::Shorter,
                CockpitLights::Full,
                CockpitLights::Full
            ]
        );
        assert_eq!(
            Quality::ALL.map(Quality::render_scale),
            if cfg!(target_os = "macos") {
                [60, 67, 75, 100]
            } else {
                [67, 80, 100, 100]
            }
        );
        assert_eq!(
            Quality::ALL.map(Quality::foliage_distance),
            [30, 75, 150, 200]
        );

        for level in Quality::ALL {
            let mut chosen = Graphics {
                field_of_view: 70,
                ..Graphics::default()
            };
            chosen.set_quality(level);
            assert_eq!(chosen.quality(), Some(level));
            assert_eq!(chosen.render_scale, level.render_scale());
            assert_eq!(chosen.texture_size, level.texture_size());
            assert_eq!(chosen.foliage_distance, level.foliage_distance());
            assert_eq!(chosen.field_of_view, 70, "a level leaves the other rows");
            // The render scale, the textures' size and the foliage's
            // distance stand outside the levels.
            chosen.render_scale = 90;
            chosen.texture_size = TextureSize::S1024;
            chosen.foliage_distance = 300;
            assert_eq!(chosen.quality(), Some(level));
            assert_eq!(chosen.foliage_distance_in_effect(), 300);
            // A file from before the row keeps its level's reach.
            chosen.foliage_distance = 0;
            assert_eq!(
                chosen.foliage_distance_in_effect(),
                level.foliage_distance()
            );
        }
        // A row moved by hand: Custom, or another level where it makes one.
        let custom = Graphics {
            window_glass: false,
            ..Graphics::default()
        };
        assert_eq!(custom.quality(), None);
        let max = Graphics {
            display_refresh: DisplayRefresh::Frame,
            ..Graphics::default()
        };
        assert_eq!(max.quality(), Some(Max));
        let named = Graphics {
            world_textures: WorldTextures::Remade,
            ..Graphics::default()
        };
        assert_eq!(named.quality(), Some(High));
        for (word, level) in [
            ("low", Low),
            (" Medium ", Medium),
            ("HIGH", High),
            ("max", Max),
        ] {
            assert_eq!(Quality::from_word(word), Some(level));
        }
        assert_eq!(Quality::from_word("ultra"), None);
    }

    /// **A level is a set of lever words beneath the environment's** (ADR
    /// 0189): the rows' words for the levers they stand under, none where a
    /// row leaves its lever's default alone; the textures by what was
    /// chosen and whether the shipped maps were found; Classic's look
    /// keeping its shadows.
    #[test]
    fn the_rows_give_their_levers_words() {
        let high = Graphics::default();
        let word = |g: &Graphics, name: &str| g.lever_word(name, true, false);
        // High with the shipped maps: the remade textures and nothing else
        // said, so every other lever keeps its own default.
        assert_eq!(word(&high, "MERCS_TEXTURES").as_deref(), Some("remade"));
        for name in [
            "MERCS_TERRAIN_VARIETY",
            "MERCS_SLOPE_MATERIALS",
            "MERCS_WINDOWS",
            "MERCS_SHADOWS",
            "MERCS_SHADOW_CASCADES",
            "MERCS_SHADOW_DISTANCE",
            BLAST_SHADOWS_LEVER,
            COCKPIT_LIGHT_REACH_LEVER,
            "MERCS_RESOLUTION",
        ] {
            assert_eq!(word(&high, name), None, "{name}");
        }
        // Without the shipped maps the default draws the originals, and
        // the remade ones chosen by name are still asked for.
        assert_eq!(
            high.lever_word("MERCS_TEXTURES", false, false).as_deref(),
            Some("original")
        );
        let named = Graphics {
            world_textures: WorldTextures::Remade,
            ..high
        };
        assert_eq!(
            named.lever_word("MERCS_TEXTURES", false, false).as_deref(),
            Some("remade")
        );

        let mut low = Graphics::default();
        low.set_quality(Quality::Low);
        // Low keeps the remade textures where the shipped maps are, at
        // 512, and draws the originals where they are not; on macOS it
        // asks for them by name, so bakes them there too.
        assert_eq!(word(&low, "MERCS_TEXTURES").as_deref(), Some("remade"));
        assert_eq!(word(&low, TEXTURE_SIZE_LEVER).as_deref(), Some("512"));
        assert_eq!(
            low.lever_word("MERCS_TEXTURES", false, false).as_deref(),
            Some(if cfg!(target_os = "macos") {
                "remade"
            } else {
                "original"
            })
        );
        assert_eq!(word(&low, "MERCS_WINDOWS"), None, "the glass stays");
        for name in [
            "MERCS_TERRAIN_VARIETY",
            "MERCS_SLOPE_MATERIALS",
            "MERCS_SHADOWS",
        ] {
            assert_eq!(word(&low, name).as_deref(), Some("off"), "{name}");
        }
        // Classic's look keeps the original's shadows.
        assert_eq!(low.lever_word("MERCS_SHADOWS", true, true), None);
        assert_eq!(word(&low, "MERCS_SHADOW_CASCADES"), None);
        assert_eq!(word(&low, BLAST_SHADOWS_LEVER).as_deref(), Some("off"));
        assert_eq!(
            word(&low, COCKPIT_LIGHT_REACH_LEVER).as_deref(),
            Some("shortest")
        );

        let mut medium = Graphics::default();
        medium.set_quality(Quality::Medium);
        assert_eq!(word(&medium, "MERCS_SHADOWS"), None);
        assert_eq!(word(&medium, "MERCS_SHADOW_CASCADES").as_deref(), Some("2"));
        assert_eq!(
            word(&medium, "MERCS_SHADOW_DISTANCE").as_deref(),
            Some("400")
        );
        assert_eq!(word(&medium, BLAST_SHADOWS_LEVER).as_deref(), Some("off"));
        assert_eq!(
            word(&medium, COCKPIT_LIGHT_REACH_LEVER).as_deref(),
            Some("shorter")
        );
    }

    /// **The video memory the choices take** (ADR 0191): the remade
    /// textures a quarter at 1024 and none where the originals are drawn,
    /// the shadow map by its layers, the frame by its pixels and the
    /// scaled scene's.
    #[test]
    fn the_estimate_follows_the_rows() {
        let high = Graphics {
            resolution: (1920, 1080),
            ..Graphics::default()
        };
        let at = |g: &Graphics| g.video_memory(true, true);
        let whole = at(&high);
        // Uncompressed, the maps are four times as large.
        assert_eq!(mib(high.video_memory(true, false).textures), 2688);
        // 42 materials of three 2048 maps as BC7: 16 MiB each.
        assert_eq!(mib(whole.textures), 672);
        // Three cascades and the blast's layer, 2048 a side, 32-bit depth.
        assert_eq!(mib(whole.shadows), 64);
        // 1920x1080 at 12 bytes a pixel.
        assert_eq!(mib(whole.frame), 24);
        assert_eq!(whole.total_mib(), 760);

        let small = at(&Graphics {
            texture_size: TextureSize::S1024,
            ..high
        });
        assert_eq!(mib(small.textures), 168);
        assert_eq!((small.shadows, small.frame), (whole.shadows, whole.frame));
        // The originals take none of it, by name or without the shipped maps.
        let original = Graphics {
            world_textures: WorldTextures::Original,
            ..high
        };
        assert_eq!(at(&original).textures, 0);
        assert_eq!(high.video_memory(false, true).textures, 0);

        let near = at(&Graphics {
            shadows: Shadows::Near,
            ..high
        });
        assert_eq!(mib(near.shadows), 48);
        let off = at(&Graphics {
            shadows: Shadows::Off,
            ..high
        });
        assert_eq!(off.shadows, 0);
        // A render scale adds the smaller set: 67 percent of each side.
        let scaled = at(&Graphics {
            render_scale: 67,
            ..high
        });
        assert_eq!(
            scaled.frame,
            12 * (1920 * 1080 + 1920 * 1080 * 67 * 67 / 10_000)
        );
        // And at 512 a sixteenth of the whole.
        let smallest = at(&Graphics {
            texture_size: TextureSize::S512,
            ..high
        });
        assert_eq!(mib(smallest.textures), 42);
        // Low on a 1080p window: the remade textures at 512, no shadow
        // map, two frames; the frames alone without the shipped maps.
        let mut low = high;
        low.set_quality(Quality::Low);
        assert_eq!(mib(at(&low).textures), 42);
        // Low's render scale is 60 on macOS, 67 elsewhere: a smaller
        // scaled scene.
        assert_eq!(
            at(&low).total_mib(),
            if cfg!(target_os = "macos") { 74 } else { 76 }
        );
        // Without the shipped maps: the frames alone, but on macOS the
        // remade textures asked for by name are baked and drawn anyway.
        assert_eq!(
            low.video_memory(false, true).total_mib(),
            if cfg!(target_os = "macos") { 74 } else { 34 }
        );
    }

    /// **The hint at the narrow end** (ADR 0153): at 45 under the Enhanced
    /// HUD in the Active cockpit with the displays in view, and nowhere
    /// else: not at 46, not under Classic, not in Quiet, not in the chase
    /// view.
    #[test]
    fn the_dash_hint_shows_only_at_the_narrow_end_of_an_active_enhanced_cockpit() {
        use crate::cockpit_modes::Mode;
        assert!(dash_hint(45.0, true, Mode::Active, true));
        assert!(!dash_hint(46.0, true, Mode::Active, true));
        assert!(!dash_hint(60.0, true, Mode::Active, true));
        assert!(!dash_hint(45.0, false, Mode::Active, true), "Classic");
        assert!(!dash_hint(45.0, true, Mode::Quiet, true), "Quiet");
        assert!(
            !dash_hint(45.0, true, Mode::Active, false),
            "the chase view"
        );
    }
}
