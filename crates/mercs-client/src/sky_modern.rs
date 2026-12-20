//! **The modern sky** (N13 of `docs/PLAN_ENHANCED_WORLD_NEXT_PHASE.md`,
//! N17's weather and spires; ADR 0047): the mission's dome replaced by a sky
//! read from the mission's own light, fog and dome, drawn by the device
//! (`hardware::sky::modern`, `sky_modern.wgsl`). **Enhanced's sky since
//! wave 5's S7** (`Presentation::sky`; the owner, 2026-10-14: "Was the new
//! sky roled in as well?"); `MERCS_SKY=original|remade` sets another.
//!
//! **What it reads, and from where.** Nothing here is a day/night cycle:
//! every term is fixed by the mission's own records.
//!
//! - **The sky's colours**: the zenith from the mission's `sky` fill (the
//!   colour the original fills its frame with), the horizon from its `fog`
//!   colour where the world is fogged, so the sky meets the fogged ground,
//!   and otherwise a lighter mix of the fill and the key light.
//! - **The sun or the moon**: at the mission's key light (`wa`, the first of
//!   its two fixed lights, L1), against its direction of travel, in its
//!   colour, so the sky's sun and the world's shading agree. A night scene
//!   (the windows' rule, `authored_night`) draws a moon there, and stars.
//! - **The clouds**: three layers. The low one stands at the dome's own cloud
//!   sheet's height, its pattern the sheet's repeat, its cover the sheet's
//!   own mean cover, drifting the way the original's scroll moves the sheet
//!   (`SKYGND.PAR`'s `skyAnim`), slower (`MERCS_SKY_WIND`); a dome with no
//!   cloud sheet bound has no low layer, as the original draws none. Two
//!   higher layers (broken at 3.5 km, streaked at 8 km) are new.
//! - **The distant range**: the dome's ring of mountains, its skyline read
//!   column by column from the ring's own images (the silhouette T5's ring
//!   keeps), built into distant spires that stand beyond the world (N17),
//!   or, with `MERCS_SKY_SPIRES=off`, drawn at the ring's radius and height
//!   with a lit rock face and haze at its feet, in the painted colours and
//!   with no paler range behind (the owner's Q47; S7 took N13's out). Never
//!   both: the painted range gives way wherever the spires stand. A dome
//!   whose ring binds too little to read has neither.
//! - **The fog**: the world's own fog colour, seen through a layer whose
//!   height is a fixed share of the fog distance ([`HAZE_DEGREES`]), so the
//!   sky is the fog's colour at the horizon and clears with height; on the
//!   sandstorm's maps (`crate::reach::sandstorm`, mcc3 and mcc6) the layer
//!   is as high as the fog distance and the whole sky the fog's colour.
//!
//! **What it is not**: weather stays visual (no wind on a Mech, no rain on
//! the ground, no lightning in the world's light); a storm is a lever
//! (`MERCS_SKY_WEATHER=storm`), not a mission's; the dome's sun, moon and
//! cloud images are not drawn. A level sheet below the eye (`skydomf`'s
//! mist) is kept and drawn as the original's.
//!
//! **Classic is the original's**: Classic's column chooses the original's,
//! Classic's look builds no modern sky whatever is chosen
//! (`RemadeSky::requested_for`), the device declines it under Classic's look
//! and the nearest fetch, and the caller draws the original's backdrop
//! whenever the device declines.
use super::{
    MIST_BELOW, STRIP_HEIGHT, STRIP_WIDTH, Shell, about, normalised, originals, plane_map,
    shell_of, unrolled_ring,
};
use mercs_app::world::MissionWorld;
use mercs_render::device::{
    CloudLayer, CloudTechnique, ModernSky, SkyAssets, SkyImage, SpireFrame,
};
use mercs_render::math::Vec3;
use mercs_render::raster::Fog;
use mercs_texgen::weather::{Fall, Row as WeatherRow};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};

/// The biased channels of the ring's images: a dome with eight faces or
/// more on them, bound or not, is a planet's (the space domes have one at
/// most, and no ring).
const RING_CHANNELS: [u16; 4] = [0x15D, 0x16C, 0x16D, 0x18D];
/// The height above the horizon at which the fog's share of the sky is
/// one half, degrees: the fog layer's height is half its sine of the
/// world's fog distance.
pub const HAZE_DEGREES: f32 = 3.0;

/// **The twilight state** (ADR 0307), between the night rule's sky and the
/// day's, asked for by a mission's record (`twilight=<stars>,<glow>`,
/// `mercs_app::environment::TWILIGHT_KEY`): how far under the horizon the
/// sun stands when the twilight's sky has become the night's, degrees (the
/// end of nautical twilight). The zenith runs from the record's fill to the
/// night's, and the sun's light (its glow, its aureole, the clouds' and the
/// spires' light) fades to nothing, over these degrees.
pub const TWILIGHT_NIGHT_DEPTH: f32 = 12.0;
/// How far under the horizon the sun stands when the twilight's stars are
/// at their full strength, degrees (the end of civil twilight); none with
/// the sun at the horizon.
pub const TWILIGHT_STARS_OUT: f32 = 6.0;
/// The horizon's glow at a record's `glow` of 1, in multiples of the sun's
/// (faded) colour, where the band meets the horizon straight toward it.
pub const TWILIGHT_GLOW: f32 = 0.6;
/// The sine of the height at which the glow falls to 1/e (about 6 degrees).
pub const TWILIGHT_REACH: f32 = 0.1;
/// The night's zenith where a night authors no sky fill, and the zenith a
/// twilight runs to as its sun sinks.
const NIGHT_ZENITH: [f32; 3] = [0.002, 0.003, 0.006];

/// **The twilight state for a sun `elevation` degrees up** (ADR 0307):
/// every term a smooth function of the sun's depth, so a sun a little
/// higher or lower moves the sky a little and nothing pops.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TwilightState {
    /// How far the sky has gone toward the night's, 0 with the sun at the
    /// horizon or above, 1 at [`TWILIGHT_NIGHT_DEPTH`] and below: the
    /// zenith's share of the night's, and the sun's light's loss.
    pub night: f32,
    /// The stars' strength, the record's `stars` taken by the sun's depth.
    pub stars: f32,
    /// The glow, in multiples of the sun's faded colour.
    pub glow: f32,
}

/// [`TwilightState`] for a sun `elevation` degrees up, as `asked`.
#[must_use]
pub fn twilight_state(elevation: f32, asked: mercs_app::environment::TwilightSky) -> TwilightState {
    let depth = (-elevation).max(0.0);
    let ease = |x: f32| {
        let x = x.clamp(0.0, 1.0);
        x * x * (3.0 - 2.0 * x)
    };
    TwilightState {
        night: ease(depth / TWILIGHT_NIGHT_DEPTH),
        stars: asked.stars * ease(depth / TWILIGHT_STARS_OUT),
        glow: asked.glow * TWILIGHT_GLOW,
    }
}

/// **`MERCS_SKY_FOG_HEIGHT=<share>`: the sky's fog layer's height as a
/// share of the world's fog distance**, in place of the mission's (a
/// review instrument, made for the sandstorm's stills): 1 draws the whole
/// sky in the fog's colour, 0.5 half at the zenith, 0.15 half at about 17
/// degrees, [`HAZE_DEGREES`]'s 0.026 half at 3 degrees.
pub const SKY_FOG_HEIGHT_LEVER: &str = "MERCS_SKY_FOG_HEIGHT";

/// **The sky's fog layer's height as a share of the fog distance**: the
/// lever's `word` where it names a positive number; else the sandstorm's
/// whole sky on its maps (`storm`: [`crate::reach::sandstorm`], the owner's
/// "250 m, sky veiled" of checklist 35); else [`HAZE_DEGREES`]'s.
fn sky_fog_height_of(word: Option<&str>, storm: bool) -> f32 {
    word.and_then(|w| w.trim().parse::<f32>().ok())
        .filter(|h| h.is_finite() && *h > 0.0)
        .unwrap_or_else(|| {
            if storm {
                crate::reach::SANDSTORM_SKY_FOG_HEIGHT
            } else {
                0.5 * HAZE_DEGREES.to_radians().sin()
            }
        })
}

/// **Whether a scene's world is thin-aired** (ADR 0270's amendment of
/// 2026-12-12; the owner on `gra1scn1`, checklist 10: "this world implies
/// less atmosphere"): its world (the first three letters of its scenes'
/// names, `gra1scn1` to `gra5scn1` one world) has a row for every scene in the
/// weather table and none of them authors fog (`air` `clear`, the mission's
/// own fog record, R3) or binds a cloud sheet in its dome (`low` 0, R4). On
/// the shipped data that is `gra` (5 scenes), `spa`'s stations (3) and `buz`
/// (1, which draws no spires); `out` and `sol` bind a sheet on some of their
/// scenes, so they are not. The random-mission templates (`mis`) carry no
/// world of their own and are never thin.
#[must_use]
pub fn thin_air(scene: &str) -> bool {
    let Some(world) = scene.get(..3).map(str::to_ascii_lowercase) else {
        return false;
    };
    if world == "mis" {
        return false;
    }
    let rows: Vec<_> = mercs_texgen::weather::rows()
        .into_iter()
        .filter(|row| {
            row.scene
                .get(..3)
                .is_some_and(|w| w.eq_ignore_ascii_case(&world))
        })
        .collect();
    !rows.is_empty() && rows.iter().all(|row| row.air == "clear" && row.low <= 0.0)
}

/// A scene's mission key, as `SKYGND.PAR` names it: `mcc3scn1` is `mcc3`.
fn mission_of_scene(scene: &str) -> &str {
    scene
        .as_bytes()
        .windows(3)
        .position(|w| w.eq_ignore_ascii_case(b"scn"))
        .map_or(scene, |at| &scene[..at])
}
/// The low layer's pattern repeats over this many of the dome's cloud
/// sheet's repeats: the sheet's own (1.6 km) heaps clouds a few hundred
/// metres across, smaller than a cumulus field reads from the ground.
const LOW_SPAN_SHEETS: f32 = 3.0;
/// The ticks in a simulated second.
const TICKS_PER_SECOND: f32 = 181.0;
/// The layers' heights over the eye where the dome sets none, world units
/// (a hundred to the metre), and their thickness for the march; one repeat
/// of the dome's cloud sheet where none is bound (the shipped sheets'
/// 158,592 rounded); the two upper layers' heights and pattern spans.
const LOW_HEIGHT: f32 = 110_000.0;
const LOW_THICKNESS: f32 = 60_000.0;
const LOW_SPAN: f32 = 160_000.0;
const MIDDLE: (f32, f32) = (350_000.0, 420_000.0);
const HIGH: (f32, f32) = (800_000.0, 1_300_000.0);
/// How fast the layers drift against the low one: the higher are farther,
/// and move as slowly across the eye though their wind is faster.
const DRIFT: [f32; 3] = [1.0, 1.4, 2.2];
/// **The repeats a layer's place wraps over** (round fourteen, the owner's
/// "the clouds ... jump to a new position about 38 seconds into a mission"):
/// the fewest whole repeats over which everything `sky_modern.wgsl` samples
/// a layer by repeats too. The noise image and the slab's volume (`uv * 4.0`)
/// repeat over one; the heaped and broken layers' second octave
/// (`uv * 3.17`) over a hundred; the streaks' shear (`uv.x * 0.3 + uv.y *
/// 0.05`) over twenty. Wrapped at one repeat, as it was, every wrap moved
/// the second octave by 0.17 of its own repeat and the streaks by a share
/// of theirs, and the clouds changed shape in a frame: bet1's low layer,
/// the Mech standing at its start, wraps 41 s into the flight. Under a
/// hundred repeats an `f32` holds a layer's place to ten units (a tenth of
/// a metre) of the widest span's 1,300,000.
pub const PATTERN_REPEATS: f64 = 100.0;

/// A layer's `place` (whole repeats from the map's origin) as the shader is
/// handed it: wrapped over [`PATTERN_REPEATS`], where the pattern repeats.
#[must_use]
fn wrapped(place: f64) -> f32 {
    place.rem_euclid(PATTERN_REPEATS) as f32
}

/// Whether the flight draws the modern sky ([`super::chosen`]): Enhanced's
/// by default (S7), or `MERCS_SKY=modern`.
#[must_use]
pub fn requested() -> bool {
    super::chosen() == mercs_campaign::ruleset::SkyStyle::Modern
}

/// **The weather the sky draws**: `MERCS_SKY_WEATHER`. `Auto`, the default,
/// is the mission's own, from the committed table its records generate
/// (N17, [`mercs_texgen::weather`]); a scene the table does not hold takes
/// N13's reading of the dome, as `dome` does: clear where the dome binds no
/// cloud sheet, its sheet's cover otherwise. The rest are review values.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Weather {
    Auto,
    Dome,
    Clear,
    Fair,
    Cloudy,
    Overcast,
    Storm,
    Rain,
    Snow,
}

impl Weather {
    #[must_use]
    pub fn from_word(word: Option<&str>) -> Self {
        match word.map(|w| w.trim().to_ascii_lowercase()).as_deref() {
            Some("dome") => Self::Dome,
            Some("clear") => Self::Clear,
            Some("fair") => Self::Fair,
            Some("cloudy") => Self::Cloudy,
            Some("overcast") => Self::Overcast,
            Some("storm") => Self::Storm,
            Some("rain") => Self::Rain,
            Some("snow") => Self::Snow,
            _ => Self::Auto,
        }
    }

    /// **What falls, and the haze**, for this weather and the mission's
    /// row: the row's under `Auto`, a review value's own otherwise.
    #[must_use]
    pub fn air(self, row: Option<&WeatherRow>) -> (Fall, f32, f32) {
        match (self, row) {
            (Self::Auto, Some(row)) => (row.fall, row.fall_rate, row.haze),
            (Self::Rain, _) => (Fall::Rain, 0.7, 0.3),
            (Self::Snow, _) => (Fall::Snow, 0.7, 0.5),
            _ => (Fall::None, 0.0, 0.0),
        }
    }

    /// The covers and the deck for this weather: the row's under `Auto`.
    #[must_use]
    pub fn covers_for(self, authored: Option<f32>, row: Option<&WeatherRow>) -> ([f32; 3], f32) {
        match (self, row) {
            (Self::Auto, Some(row)) => ([row.low, row.middle, row.high], row.deck),
            (Self::Auto | Self::Dome, _) => Self::Auto.covers(authored),
            (Self::Rain, _) => ([0.92, 0.8, 0.1], 0.55),
            (Self::Snow, _) => ([0.88, 0.7, 0.15], 0.3),
            _ => self.covers(authored),
        }
    }

    /// The covers of the low, middle and high layers, and a storm's
    /// darkening; `authored` is the dome's sheet's cover, where it has one.
    #[must_use]
    pub fn covers(self, authored: Option<f32>) -> ([f32; 3], f32) {
        match self {
            Self::Auto => match authored {
                None => ([0.0, 0.18, 0.35], 0.0),
                Some(cover) => ([cover.clamp(0.1, 0.85), 0.3, 0.35], 0.0),
            },
            Self::Clear => ([0.0, 0.12, 0.3], 0.0),
            Self::Fair => ([0.35, 0.25, 0.35], 0.0),
            Self::Cloudy => ([0.58, 0.45, 0.3], 0.0),
            Self::Overcast => ([0.86, 0.7, 0.2], 0.25),
            Self::Storm => ([0.95, 0.85, 0.1], 0.8),
            Self::Dome | Self::Rain | Self::Snow => Self::Auto.covers(authored),
        }
    }

    /// The name the log gives the weather the covers make.
    #[must_use]
    pub fn name(self, authored: Option<f32>) -> &'static str {
        match self {
            Self::Auto => match authored {
                None => "clear (the dome binds no cloud sheet)",
                Some(c) if c < 0.3 => "fair (the dome's cloud sheet)",
                Some(c) if c < 0.6 => "cloudy (the dome's cloud sheet)",
                Some(_) => "overcast (the dome's cloud sheet)",
            },
            Self::Clear => "clear (MERCS_SKY_WEATHER)",
            Self::Fair => "fair (MERCS_SKY_WEATHER)",
            Self::Cloudy => "cloudy (MERCS_SKY_WEATHER)",
            Self::Overcast => "overcast (MERCS_SKY_WEATHER)",
            Self::Storm => "storm (MERCS_SKY_WEATHER)",
            Self::Dome => "the dome's sheet alone (MERCS_SKY_WEATHER=dome)",
            Self::Rain => "rain (MERCS_SKY_WEATHER)",
            Self::Snow => "snow (MERCS_SKY_WEATHER)",
        }
    }
}

/// The dome's cloud sheet, as the low layer reads it: its height over the
/// dome's base, its mean cover, and its coordinates `u = a x + b z + c`.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Sheet {
    height: f32,
    cover: f32,
    /// Its texels' mean linear luminance where they cover (N17): what the
    /// original shows of it, drawn unlit.
    light: f32,
    u: [f32; 3],
    v: [f32; 3],
}

/// **A mission's modern sky**: what the dome gave it and the levers.
#[derive(Debug, Clone)]
pub struct Plan {
    pub(super) replaced: Vec<bool>,
    pub(super) summary: String,
    /// The ring's radius and top, where its skyline was read.
    ring: Option<[f32; 2]>,
    sheet: Option<Sheet>,
    weather: Weather,
    /// **The mission's row of the weather table** (N17), where it holds one.
    row: Option<WeatherRow>,
    /// **The distant spires** (N17): the ring's centre on the map, where
    /// the mesh was built.
    spires: Option<SpirePlace>,
    /// **The spires' clearing** (S9, [`clearing_for`]).
    clearing: f32,
    /// **The sky's fog layer's height** as a share of the fog distance
    /// ([`sky_fog_height_of`]).
    fog_height: f32,
    technique: CloudTechnique,
    wind: f32,
    debug: u32,
    /// Whether the terms have been said in the log.
    said: Arc<AtomicBool>,
    /// The tick [`TRACE_LEVER`] last said (a second's first, a line a
    /// second), `-1` for none.
    traced: Arc<AtomicI32>,
    /// **The twilight state the mission's record asks for** (ADR 0307),
    /// set once the record is laid ([`Plan::set_twilight`]); `None` for
    /// every shipped record.
    twilight: Option<mercs_app::environment::TwilightSky>,
}

/// `MERCS_SKY_TRACE=1`: a line a simulated second, while the modern sky is
/// drawn, of where each cloud layer's pattern stands (the round-fourteen
/// jump's instrument): the eye, each layer's place in whole repeats before
/// the wrap, and the offset the shader is handed. `MERCS_SKY_TRACE=40-42`:
/// a line a tick between those seconds.
pub const TRACE_LEVER: &str = "MERCS_SKY_TRACE";

/// `None` for no trace; `Some(None)` for a line a second; `Some(Some((a,
/// b)))` for a line a tick between `a` and `b` seconds (`MERCS_SKY_TRACE=40-42`).
fn tracing() -> Option<Option<(f32, f32)>> {
    static ON: std::sync::OnceLock<Option<Option<(f32, f32)>>> = std::sync::OnceLock::new();
    *ON.get_or_init(|| {
        let value = std::env::var(TRACE_LEVER).ok()?;
        let value = value.trim();
        if value.is_empty() || value == "0" {
            return None;
        }
        Some(
            value
                .split_once('-')
                .and_then(|(a, b)| Some((a.trim().parse().ok()?, b.trim().parse().ok()?))),
        )
    })
}

/// Where the spires stand: the ring's centre (world units, `x` and `z`),
/// and whether they are fogged through the sky's layer or by distance.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpirePlace {
    pub centre: [f64; 2],
    pub layer: bool,
    /// The air's length before the mission's haze shortens it, world units:
    /// [`SPIRES_AIR`], or the look's (ADR 0270).
    pub air: f32,
}

fn decode(c: f32) -> f32 {
    if c <= 0.040_45 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

fn decode_bytes(c: [u8; 3]) -> [f32; 3] {
    c.map(|v| decode(f32::from(v) / 255.0))
}

fn luma(c: [f32; 3]) -> f32 {
    0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2]
}

/// **The skyline**: one texel a column of the unrolled ring, red the
/// mountain's height as a share of the strip's, the rest its mean colour.
#[must_use]
pub fn skyline(strip: &mercs_texgen::sky::Image) -> SkyImage {
    let heights = mercs_texgen::sky::silhouette(strip);
    let (w, h) = (strip.width as usize, strip.height as usize);
    let mut columns = vec![None; w];
    let mut total = [0u64; 3];
    let mut count = 0u64;
    for (x, height) in heights.iter().enumerate() {
        let rows = (*height as usize).min(h);
        let mut sum = [0u64; 3];
        for k in 0..rows {
            let at = ((h - 1 - k) * w + x) * 4;
            for (s, &v) in sum.iter_mut().zip(&strip.rgba[at..at + 3]) {
                *s += u64::from(v);
            }
        }
        if rows > 0 {
            for (t, s) in total.iter_mut().zip(sum) {
                *t += s;
            }
            count += rows as u64;
            columns[x] = Some(sum.map(|s| (s / rows as u64) as u8));
        }
    }
    let mean = if count > 0 {
        total.map(|s| (s / count) as u8)
    } else {
        [96, 96, 96]
    };
    let mut rgba = Vec::with_capacity(w * 4);
    for (x, height) in heights.iter().enumerate() {
        let colour = columns[x].unwrap_or(mean);
        let share = (height / h as f32 * 255.0).round().clamp(0.0, 255.0) as u8;
        rgba.extend([share, colour[0], colour[1], colour[2]]);
    }
    SkyImage {
        width: w as u32,
        height: 1,
        rgba,
    }
}

/// **Where the spires stand** (N17): beyond the world, their innermost row
/// this far past the farthest corner of any world face from the world's
/// middle, and never nearer than [`SPIRES_LEAST_INNER`]; world units.
pub const SPIRES_MARGIN: f32 = 50_000.0;
pub const SPIRES_LEAST_INNER: f32 = 300_000.0;
/// The slopes' half-width at the tallest crest, and the least a needle
/// keeps (`mercs_texgen::spires::Shape`).
pub const SPIRES_WIDTH: f32 = 120_000.0;
pub const SPIRES_LEAST_WIDTH: f32 = 20_000.0;
/// The air's length: the spires halve toward the sky's horizon colour
/// over this many world units of clear air (35 km).
pub const SPIRES_AIR: f32 = 3_500_000.0;
/// Columns round: one for each of the strip's.
pub const SPIRES_COLUMNS: usize = STRIP_WIDTH as usize;

/// `MERCS_SKY_SPIRES_CRESTS`: `texels` builds the spires' crests from the
/// skyline's whole texels, as N17 did (the stepped ridges of the owner's
/// Q13); anything else or none ramps them (`mercs_texgen::spires::untread`).
pub const CRESTS_LEVER: &str = "MERCS_SKY_SPIRES_CRESTS";
/// `MERCS_SKY_SPIRES_DRAPE`: `centre` maps the painted strip onto the
/// spires as the centre sees it, as N17 did (the dark notches at the risers
/// and the streaks under the ridge of the owner's Q13); `guard` the same
/// with each corner held inside its column's painted top (the notches
/// mended, the streaks kept: `mercs_texgen::spires::keep_inside_tops`);
/// `height` drapes the whole face by each corner's height
/// (`mercs_texgen::spires::drape_by_height`); anything else or none drapes
/// the top fifth by height and keeps `guard`'s mapping below it
/// (`mercs_texgen::spires::drape_top`).
pub const DRAPE_LEVER: &str = "MERCS_SKY_SPIRES_DRAPE";
/// `MERCS_SKY_SPIRES_SEAMS` (wave 5, W13, the owner's flight notes on the
/// spires' seams): which of the three mends to leave as before, a list of
/// `wrap` (the ring closed through its first corners, the streaks at due
/// north: `mercs_texgen::spires::close_seam`), `holes` (a column's mountain
/// ended at its first texel under the level, gra1's collapse at due west:
/// `mercs_texgen::sky::silhouette_through`) and `skirt` (nothing under the
/// innermost row, the sky under the spires' feet on gra4:
/// `mercs_texgen::spires::hang_skirt`), and W14's `feet` (the flat quads
/// under each spire left out down to the innermost row, the sky in a band
/// under a spire's foot where the relief ground stops short of it:
/// `mercs_texgen::spires::fill_feet`); `authored` (or `off`) all four, the
/// control. Anything else or none mends all four.
pub const SEAMS_LEVER: &str = "MERCS_SKY_SPIRES_SEAMS";
/// How many texels under the mountain level a column's mountain is read
/// through (`MERCS_SKY_SPIRES_SEAMS`'s `holes`): `SKYDOME`'s ring holds
/// holes of one and two.
pub const SPIRES_HOLES: usize = 2;

/// **Which of W13's mends the spires take** ([`SEAMS_LEVER`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Mends {
    pub wrap: bool,
    pub holes: bool,
    pub skirt: bool,
    /// W14's: each spire's feet filled down to the innermost row
    /// (`mercs_texgen::spires::fill_feet`).
    pub feet: bool,
}

impl Mends {
    /// The lever's `word`: every mend unless it names some.
    #[must_use]
    pub fn from_word(word: Option<&str>) -> Self {
        let words: Vec<String> = word
            .unwrap_or("")
            .split([',', ' '])
            .map(|w| w.trim().to_ascii_lowercase())
            .filter(|w| !w.is_empty())
            .collect();
        let all = words.iter().any(|w| w == "authored" || w == "off");
        let left = |name: &str| all || words.iter().any(|w| w == name);
        Self {
            wrap: !left("wrap"),
            holes: !left("holes"),
            skirt: !left("skirt"),
            feet: !left("feet"),
        }
    }
}

/// Whether `lever` names `word`.
fn lever_says(lever: &str, word: &str) -> bool {
    std::env::var(lever).is_ok_and(|v| v.trim().eq_ignore_ascii_case(word))
}

/// `MERCS_SKY_SPIRES_CLEARING`: the spires' clearing (S9) over the map's row
/// of the spire haze table (`mercs_texgen::weather::spire_haze`): `off` (or
/// `0`) draws every map's as N17 did, a number in `0..=1` that clearing on
/// every map (review), anything else or none the table's.
pub const CLEARING_LEVER: &str = "MERCS_SKY_SPIRES_CLEARING";

/// **The spires' clearing for a scene** (S9, the owner's Q6: the haze on the
/// distant spires lightened on the green maps), and the log's reason: the
/// lever's `word` where it names one, else the scene's row of the spire haze
/// table, else 0 (N17's paling, as drawn before).
#[must_use]
pub fn clearing_for(scene: &str, word: Option<&str>) -> (f32, String) {
    let number = word
        .and_then(|w| w.trim().parse::<f32>().ok())
        .filter(|v| (0.0..=1.0).contains(v));
    match (word.map(str::trim), number) {
        (Some(w), _) if w.eq_ignore_ascii_case("off") => {
            (0.0, format!("none ({CLEARING_LEVER}=off)"))
        }
        (_, Some(v)) => (v, format!("{v:.2} ({CLEARING_LEVER})")),
        _ => match mercs_texgen::weather::spire_haze(scene) {
            Some(row) => (
                row.clearing,
                format!(
                    "{:.2}, {scene}'s row of the spire haze table (S9: {}; {CLEARING_LEVER}=off \
                     draws N17's)",
                    row.clearing, row.reasons
                ),
            ),
            None => (
                0.0,
                format!("none (no row for {scene} in the spire haze table)"),
            ),
        },
    }
}

/// **The world's middle and reach on the map**: the middle of its faces'
/// box on `x` and `z`, and the farthest corner from it; `None` for a world
/// with no face.
#[must_use]
pub fn world_reach(world: &MissionWorld) -> Option<([f64; 2], f64)> {
    let (mut lo, mut hi) = ([f64::MAX; 2], [f64::MIN; 2]);
    for face in &world.faces {
        for p in &face.positions[..face.corners] {
            lo = [lo[0].min(f64::from(p.x)), lo[1].min(f64::from(p.z))];
            hi = [hi[0].max(f64::from(p.x)), hi[1].max(f64::from(p.z))];
        }
    }
    if lo[0] > hi[0] {
        return None;
    }
    let middle = [(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0];
    let mut far = 0.0f64;
    for face in &world.faces {
        for p in &face.positions[..face.corners] {
            far = far.max((f64::from(p.x) - middle[0]).hypot(f64::from(p.z) - middle[1]));
        }
    }
    Some((middle, far))
}

/// **The spires' shape for a world reaching `far` from its middle**.
#[must_use]
pub fn spire_shape(far: f64, ring_radius: f32, ring_top: f32) -> mercs_texgen::spires::Shape {
    let inner = (far as f32 + SPIRES_MARGIN).max(SPIRES_LEAST_INNER);
    let crest = inner - mercs_texgen::spires::ROWS[0] * SPIRES_WIDTH;
    mercs_texgen::spires::Shape {
        ring_radius,
        ring_top,
        crest,
        width: SPIRES_WIDTH,
        least_width: SPIRES_LEAST_WIDTH,
        columns: SPIRES_COLUMNS,
        seed: 0x5917_e500,
    }
}

/// **The spires' mesh for a mission** (N17): the ring's skyline built into
/// geometry by `mercs_texgen::spires`, standing about the world's middle;
/// the mesh, its centre, and a line for the log.
#[must_use]
pub fn spire_mesh(
    world: &MissionWorld,
    strip: &mercs_texgen::sky::Image,
    line: &SkyImage,
    ring_radius: f32,
    ring_top: f32,
) -> Option<(mercs_render::device::SpireMesh, [f64; 2], String)> {
    let (centre, far) = world_reach(world)?;
    let shape = spire_shape(far, ring_radius, ring_top);
    // W13 (the owner's flight notes): a column's mountain read through its
    // holes, the ring's wrap on corners of its own and a skirt under the
    // innermost row, unless the lever leaves any as it was.
    let mends = Mends::from_word(std::env::var(SEAMS_LEVER).ok().as_deref());
    let heights = if mends.holes {
        mercs_texgen::sky::silhouette_through(strip, SPIRES_HOLES)
    } else {
        mercs_texgen::sky::silhouette(strip)
    };
    let holed = if mends.holes {
        mercs_texgen::sky::silhouette(strip)
            .iter()
            .zip(&heights)
            .filter(|(a, b)| a != b)
            .count()
    } else {
        0
    };
    // W9 (the owner's Q13): the crests ramped over the skyline's whole
    // texels, and the strip's top draped by height, unless a lever asks for
    // N17's.
    let texel_crests = lever_says(CRESTS_LEVER, "texels");
    let centre_drape = lever_says(DRAPE_LEVER, "centre");
    let guard_drape = lever_says(DRAPE_LEVER, "guard");
    let height_drape = lever_says(DRAPE_LEVER, "height");
    let crest_heights = if texel_crests {
        heights.clone()
    } else {
        mercs_texgen::spires::untread(&heights)
    };
    let shares = mercs_texgen::spires::crests(&crest_heights, strip.height, shape.columns);
    let colours: Vec<[u8; 3]> = line
        .rgba
        .chunks_exact(4)
        .map(|t| [t[1], t[2], t[3]])
        .collect();
    let colours = mercs_texgen::spires::crests_colours(&colours, shape.columns);
    let mut mesh = mercs_texgen::spires::build(&shares, &colours, &shape);
    if mesh.indices.is_empty() {
        return None;
    }
    // Each column's painted top in whole texels, as the strip holds it.
    let tops = mercs_texgen::spires::crests(&heights, 1, shape.columns);
    if guard_drape {
        mercs_texgen::spires::keep_inside_tops(&mut mesh, &tops, strip.height);
    } else if height_drape {
        mercs_texgen::spires::drape_by_height(&mut mesh, &tops, strip.height);
    } else if !centre_drape {
        mercs_texgen::spires::drape_top(&mut mesh, &tops, strip.height);
    }
    // W14 (the owner's Q16 of stage 7): each spire's feet down to the
    // innermost row, after the drapes (which map every corner's strip row
    // again) and before the wrap's seam.
    let feet = if mends.feet {
        mercs_texgen::spires::fill_feet(&mut mesh, shape.columns)
    } else {
        0
    };
    if mends.wrap {
        mercs_texgen::spires::close_seam(&mut mesh, shape.columns);
    }
    if mends.skirt {
        let depth = mesh.inner;
        mercs_texgen::spires::hang_skirt(&mut mesh, shape.columns, depth, mends.wrap);
    }
    let mended = format!(
        "seams (W13, {SEAMS_LEVER}=authored for before): the wrap {}, {} columns read through \
         holes of up to {SPIRES_HOLES} texels{}, {}",
        if mends.wrap {
            "on corners of its own"
        } else {
            "through the first corners (as before)"
        },
        holed,
        if mends.holes {
            ""
        } else {
            " (holes end a column, as before)"
        },
        if mends.skirt {
            "a skirt under the innermost row"
        } else {
            "no skirt (as before)"
        }
    );
    let mended = format!(
        "{mended}; the feet (W14, {SEAMS_LEVER}=feet for before): {}",
        if mends.feet {
            format!("{feet} quads filled under the spires down to the innermost row")
        } else {
            "the flat quads under the spires left out (as before)".to_owned()
        }
    );
    let said = format!(
        "{} triangles, {} corners, about ({:.0}, {:.0}), the world reaching {:.0}; rows {:.0} \
         to {:.0} out, crest {:.0}, tallest {:.0} (painted ring {ring_radius:.0} out, \
         {ring_top:.0} high); crests {}; the strip {}; {mended}; fogged {}",
        mesh.triangles(),
        mesh.positions.len(),
        centre[0],
        centre[1],
        far,
        mesh.inner,
        mesh.outer,
        shape.crest,
        mesh.top,
        if texel_crests {
            format!("in the skyline's whole texels ({CRESTS_LEVER}=texels, N17's)")
        } else {
            format!(
                "ramped over the skyline's whole texels, {} of {} columns moved (W9; \
                 {CRESTS_LEVER}=texels for N17's steps)",
                crest_heights
                    .iter()
                    .zip(&heights)
                    .filter(|(a, b)| a != b)
                    .count(),
                heights.len()
            )
        },
        if centre_drape {
            format!("as the centre sees it ({DRAPE_LEVER}=centre, N17's)")
        } else if guard_drape {
            format!("as the centre sees it, held inside the painted tops ({DRAPE_LEVER}=guard)")
        } else if height_drape {
            format!("draped by height over the whole face ({DRAPE_LEVER}=height)")
        } else {
            format!(
                "draped by height over its top fifth, as the centre sees it below (W9;                  {DRAPE_LEVER}=centre for N17's)"
            )
        },
        if std::env::var("MERCS_SKY_SPIRES_FOG")
            .is_ok_and(|v| v.trim().eq_ignore_ascii_case("distance"))
        {
            "by distance (MERCS_SKY_SPIRES_FOG=distance)"
        } else {
            "through the sky's layer (MERCS_SKY_SPIRES_FOG=distance fogs as the world does)"
        },
    );
    let device = mercs_render::device::SpireMesh {
        vertices: mesh
            .positions
            .iter()
            .zip(&mesh.normals)
            .map(|(p, n)| [p[0], p[1], p[2], n[0], n[1], n[2]])
            .collect(),
        texels: mesh.texels,
        colours: mesh.colours,
        indices: mesh.indices,
        inner: mesh.inner,
        outer: mesh.outer,
        top: mesh.top,
    };
    Some((device, centre, said))
}

/// **The painted range's place, where it is drawn**: the ring's radius and
/// top and the eye's height over its base, only where the ring's skyline was
/// read and **no spires stand**, so the two are never both drawn (S7).
#[must_use]
pub fn painted_range(ring: Option<[f32; 2]>, spires_stand: bool, eye_y: f32) -> Option<[f32; 3]> {
    ring.filter(|_| !spires_stand)
        .map(|[radius, top]| [radius, top, eye_y])
}

impl Plan {
    /// **The modern sky for a mission's dome** and the images it takes up
    /// (the skyline, and the spires' mesh); `None` for a mission whose
    /// backdrop is not a planet's dome. `scene` names the mission's row of
    /// the weather table.
    #[must_use]
    pub fn build(world: &MissionWorld, scene: &str) -> Option<(Self, SkyAssets)> {
        let faces = &world.backdrop_faces;
        let ring_slots = faces
            .iter()
            .filter(|f| RING_CHANNELS.contains(&f.channel))
            .count()
            + world
                .backdrop_unbound
                .iter()
                .filter(|(channel, _)| RING_CHANNELS.contains(channel))
                .count();
        if ring_slots < 8 {
            return None;
        }
        let origin = world.backdrop_origin;
        let originals = originals(world);
        let mut replaced = vec![true; faces.len()];
        let mut ring_faces = Vec::new();
        let mut sheet_face = None;
        for (index, face) in faces.iter().enumerate() {
            if face.corners < 4 {
                continue;
            }
            let bound = face
                .image
                .is_some_and(|image| matches!(originals.get(image), Some(Some(_))));
            match shell_of(&about(face, origin)) {
                Some(Shell::Sheet { low }) if low <= MIST_BELOW => replaced[index] = false,
                Some(Shell::Sheet { .. }) if bound && sheet_face.is_none() => {
                    sheet_face = Some(index);
                }
                Some(Shell::Ring) if bound => ring_faces.push(index),
                _ => {}
            }
        }
        let distant_on = !matches!(
            std::env::var("MERCS_SKY_DISTANT")
                .ok()
                .as_deref()
                .map(str::trim),
            Some("off" | "0")
        );
        let spires_word = std::env::var("MERCS_SKY_SPIRES").ok();
        let spires_on = !matches!(
            spires_word.as_deref().map(str::trim),
            Some("off" | "0" | "painted")
        );
        let spires_layer = !std::env::var("MERCS_SKY_SPIRES_FOG")
            .is_ok_and(|v| v.trim().eq_ignore_ascii_case("distance"));
        // ADR 0270's look; the device reads the same lever for its shader.
        let look = crate::hardware::sky::spires::Look::from_env();
        let air_word = std::env::var(crate::hardware::sky::spires::AIR_LEVER).ok();
        let thin = thin_air(scene);
        let air = look.air(SPIRES_AIR, air_word.as_deref(), thin);
        let mut assets = SkyAssets::default();
        let mut ring = None;
        let mut spires = None;
        let mut spires_said = if spires_on {
            "none (the dome binds too little of its ring to read a skyline)".to_owned()
        } else {
            "off (MERCS_SKY_SPIRES=off draws the painted range)".to_owned()
        };
        if let Some((strip, radius, top)) = unrolled_ring(world, &originals, &ring_faces) {
            if let Ok(folder) = std::env::var("MERCS_SKY_STRIP") {
                super::write_strip(&folder, "ring-strip-modern.png", &strip);
            }
            if distant_on {
                let line = skyline(&strip);
                if spires_on {
                    match spire_mesh(world, &strip, &line, radius, top) {
                        Some((mesh, centre, said)) => {
                            spires = Some(SpirePlace {
                                centre,
                                layer: spires_layer,
                                air,
                            });
                            spires_said = if look == crate::hardware::sky::spires::Look::N17 {
                                said
                            } else {
                                format!(
                                    "{said}; the look {look:?} (ADR 0270, {}), the air {:.1} km \
                                     at the eye's height, thinning over 1.5 km up ({})",
                                    crate::hardware::sky::spires::LOOK_LEVER,
                                    air / 100_000.0,
                                    if thin {
                                        "a thin-aired world: none of its scenes authors fog or \
                                         binds a cloud sheet; MERCS_SKY_SPIRES_AIR=one gives 6 km"
                                    } else {
                                        "the air of every world but a thin-aired one"
                                    }
                                )
                            };
                            assets.spires = Some(mesh);
                        }
                        None => spires_said = "none (no world to stand them beyond)".to_owned(),
                    }
                }
                assets.distant = Some(line);
                assets.ring = Some(SkyImage {
                    width: strip.width,
                    height: strip.height,
                    rgba: strip.rgba,
                });
                ring = Some([radius, top]);
            }
        }
        let sheet = sheet_face.and_then(|index| {
            let face = &faces[index];
            let image = face.image?;
            let original = originals.get(image)?.as_ref()?;
            let corners = about(face, origin);
            let texels = normalised(face, &world.images[image]);
            let u = plane_map(&corners, [texels[0][0], texels[1][0], texels[2][0]])?;
            let v = plane_map(&corners, [texels[0][1], texels[1][1], texels[2][1]])?;
            let alpha: u64 = original.rgba.chunks_exact(4).map(|t| u64::from(t[3])).sum();
            let texels = (original.rgba.len() / 4).max(1) as f64;
            let lit: f64 = original
                .rgba
                .chunks_exact(4)
                .map(|t| f64::from(luma(decode_bytes([t[0], t[1], t[2]]))) * f64::from(t[3]))
                .sum();
            Some(Sheet {
                height: corners[0].y,
                cover: (alpha as f64 / texels / 255.0) as f32,
                light: if alpha > 0 {
                    (lit / alpha as f64) as f32
                } else {
                    0.0
                },
                u,
                v,
            })
        });
        let weather = Weather::from_word(std::env::var("MERCS_SKY_WEATHER").ok().as_deref());
        let row = mercs_texgen::weather::for_scene(scene);
        let (clearing, clearing_said) =
            clearing_for(scene, std::env::var(CLEARING_LEVER).ok().as_deref());
        let storm = crate::reach::sandstorm(
            Some(mission_of_scene(scene)),
            std::env::var(crate::reach::SANDSTORM_LEVER).ok().as_deref(),
        );
        let fog_height =
            sky_fog_height_of(std::env::var(SKY_FOG_HEIGHT_LEVER).ok().as_deref(), storm);
        let technique = match std::env::var("MERCS_SKY_CLOUDS")
            .ok()
            .map(|v| v.trim().to_ascii_lowercase())
            .as_deref()
        {
            Some("march") => CloudTechnique::March,
            Some("volume") => CloudTechnique::Volume,
            None if crate::hardware::sky::volume::profile() != 0 => CloudTechnique::Volume,
            _ => CloudTechnique::Layers,
        };
        let wind = std::env::var("MERCS_SKY_WIND")
            .ok()
            .and_then(|v| v.trim().parse::<f32>().ok())
            .filter(|w| w.is_finite() && *w >= 0.0)
            .unwrap_or(0.25);
        let debug = u32::from(std::env::var("MERCS_SKY_DEBUG").is_ok_and(|v| v.trim() == "taps"));
        let summary = format!(
            "sky: modern (Enhanced's sky, S7; MERCS_SKY=original draws the original's): \
             {} of the dome's {} faces replaced ({} ring faces {}, cloud sheet {}), \
             weather {}, clouds by {} (MERCS_SKY_CLOUDS), wind x{wind} of the authored \
             drift (MERCS_SKY_WIND){}; drawn under the linear filter only, the \
             original's under Classic's; weather table: {}; distant spires (N17, \
             MERCS_SKY_SPIRES): {spires_said}; the spires' haze cleared: {clearing_said}; \
             the fog through a layer {fog_height:.3} of its distance high{}",
            replaced.iter().filter(|&&r| r).count(),
            faces.len(),
            ring_faces.len(),
            match (ring, distant_on) {
                (Some([radius, top]), _) => format!(
                    "read into a skyline of {STRIP_WIDTH} columns, {radius:.0} out and \
                     {top:.0} high, {STRIP_HEIGHT} rows"
                ),
                (None, false) => "not drawn (MERCS_SKY_DISTANT=off)".to_owned(),
                (None, true) => "bound too few to read a skyline; no distant range".to_owned(),
            },
            match sheet {
                Some(s) => format!("{:.0} high, mean cover {:.2}", s.height, s.cover),
                None => "none bound, so no low layer".to_owned(),
            },
            if row.is_some() && weather == Weather::Auto {
                "the mission's (the weather table)"
            } else {
                weather.name(sheet.map(|s| s.cover))
            },
            match technique {
                CloudTechnique::Layers => "sheets",
                CloudTechnique::March => "a marched slab",
                CloudTechnique::Volume => {
                    "a marched volume at a quarter of the view, reprojected (ADR 0263, an \
                     evaluation)"
                }
            },
            if debug == 1 {
                "; MERCS_SKY_DEBUG=taps draws each pixel's texture samples"
            } else {
                ""
            },
            match (&row, weather) {
                (Some(row), Weather::Auto) => format!(
                    "{scene}: {} light, {} air, {} falls ({:.2}), covers {:.2} {:.2} {:.2}, \
                     deck {:.2}, haze {:.2} [{}]",
                    row.light,
                    row.air,
                    row.fall.word(),
                    row.fall_rate,
                    row.low,
                    row.middle,
                    row.high,
                    row.deck,
                    row.haze,
                    row.reasons
                ),
                (Some(_), _) => format!("{scene}'s row set aside by MERCS_SKY_WEATHER"),
                (None, _) => format!("no row for {scene}; the dome's sheet decides"),
            },
            if std::env::var(SKY_FOG_HEIGHT_LEVER).is_ok() {
                format!(" ({SKY_FOG_HEIGHT_LEVER})")
            } else if storm {
                format!(
                    " (the sandstorm's whole sky veiled; {}=off draws the haze's)",
                    crate::reach::SANDSTORM_LEVER
                )
            } else {
                format!(" (the haze's {HAZE_DEGREES} degrees)")
            },
        );
        Some((
            Self {
                replaced,
                summary,
                ring,
                sheet,
                weather,
                row,
                spires,
                clearing,
                fog_height,
                technique,
                wind,
                debug,
                said: Arc::new(AtomicBool::new(false)),
                traced: Arc::new(AtomicI32::new(-1)),
                twilight: None,
            },
            assets,
        ))
    }

    /// **Set the twilight state the mission's record asks for** (ADR 0307,
    /// `mercs_app::environment::twilight_sky_for`); `None` draws the day's
    /// or the night's sky.
    pub fn set_twilight(&mut self, asked: Option<mercs_app::environment::TwilightSky>) {
        self.twilight = asked;
    }

    /// The ring's radius and top, where its skyline was read.
    #[cfg(test)]
    #[must_use]
    pub fn ring(&self) -> Option<[f32; 2]> {
        self.ring
    }

    /// **What the census reads of the dome** (N17's weather table): the
    /// cloud sheet's mean cover and light, and the authored drift at the
    /// sheet, metres a second, for scroll `rates` (repeats a tick).
    #[cfg(test)]
    #[must_use]
    pub fn census(&self, rates: Option<[f32; 2]>) -> (Option<f32>, Option<f32>, Option<f32>) {
        let drift = rates.filter(|_| self.sheet.is_some()).map(|r| {
            let d = self.drift(r);
            let speed = d[0].hypot(d[1]) / f64::from(self.wind.max(1e-6));
            (speed / 100.0) as f32
        });
        (
            self.sheet.map(|s| s.cover),
            self.sheet.map(|s| s.light),
            drift,
        )
    }

    /// **The low layer's drift**, world units a second along `x` and `z`:
    /// the original's scroll (repeats a tick) carried through the sheet's
    /// coordinates. With no sheet, its repeat is taken as `u` along `x` and
    /// `v` along `z` over [`LOW_SPAN`].
    #[must_use]
    fn drift(&self, rates: [f32; 2]) -> [f64; 2] {
        let (u, v) = self.sheet.map_or(
            ([1.0 / LOW_SPAN, 0.0, 0.0], [0.0, 1.0 / LOW_SPAN, 0.0]),
            |s| (s.u, s.v),
        );
        // The texels at a fixed point move by the rates, so the pattern
        // moves the other way: [u_x u_z; v_x v_z] [vx vz] = -[ru rv].
        let (a, b, c, d) = (
            f64::from(u[0]),
            f64::from(u[1]),
            f64::from(v[0]),
            f64::from(v[1]),
        );
        let det = a * d - b * c;
        if det.abs() < 1e-18 {
            return [0.0; 2];
        }
        let (ru, rv) = (-f64::from(rates[0]), -f64::from(rates[1]));
        let per_tick = [(ru * d - b * rv) / det, (a * rv - c * ru) / det];
        per_tick.map(|p| p * f64::from(TICKS_PER_SECOND) * f64::from(self.wind))
    }

    /// **One frame's terms**, from the mission's light, fill and fog, the
    /// eye's place and the simulated time.
    #[must_use]
    pub fn terms(&self, client: &crate::Client, eye: Vec3, fog: Option<Fog>) -> ModernSky {
        // The mission's light as authored: a lightning flash (W7) lifts the
        // scene's, and lights the clouds through `flash` below instead.
        let light = client.weather.authored.or(client.scene_light);
        let night = crate::resident_world::textures::authored_night(light);
        let [r, g, b, _] = client.background;
        let fill = decode_bytes([r, g, b]);
        // The lights' values as the world's Lambert takes them (L1): a
        // night's moon of 35 is 0.14 of the sun, not its sRGB decoding.
        let key = light.and_then(|l| l.lights.iter().find(|x| !x.point).copied());
        let key_colour = key.map_or([0.6; 3], |k| k.colour.map(|c| c.clamp(0.0, 1.0)));
        let key_unit = {
            let top = key_colour[0]
                .max(key_colour[1])
                .max(key_colour[2])
                .max(1e-3);
            key_colour.map(|c| c / top)
        };
        let zenith = if luma(fill) > 1e-4 {
            fill.map(|c| c * 0.8)
        } else if night {
            NIGHT_ZENITH
        } else {
            key_unit.map(|c| c * 0.2)
        };
        // **The twilight state** (ADR 0307), where the record asks for it
        // and its light reads as no night's: every term by the sun's depth.
        let twilight = self.twilight.filter(|_| !night).zip(key).map(|(asked, k)| {
            let towards = Vec3::new(-k.vector.x, -k.vector.y, -k.vector.z).normalised();
            twilight_state(towards.y.clamp(-1.0, 1.0).asin().to_degrees(), asked)
        });
        let zenith = match twilight {
            Some(t) => [0, 1, 2].map(|c| zenith[c] + (NIGHT_ZENITH[c] - zenith[c]) * t.night),
            None => zenith,
        };
        let fog = fog.filter(|f| f.distance > 0.0);
        let horizon = match fog {
            Some(f) => decode_bytes(f.colour),
            None => {
                let l = luma(zenith);
                [0, 1, 2].map(|c| zenith[c] * 0.45 + key_unit[c] * l * 1.2)
            }
        };
        let sun = key.map(|k| {
            let towards = Vec3::new(-k.vector.x, -k.vector.y, -k.vector.z).normalised();
            let colour = match twilight {
                Some(t) => key_colour.map(|c| c * (1.0 - t.night)),
                None => key_colour,
            };
            (towards, colour, if night { 0.9 } else { 0.55 })
        });
        let ambient_light = light.map_or([0.05; 3], |l| l.ambient.map(|c| c.clamp(0.0, 1.0)));
        // A night's clouds are as bright as the original draws its dome's
        // sheet, unlit (N17, the table's R8), however dark the moonlight.
        let night_floor = self
            .row
            .as_ref()
            .filter(|_| self.weather == Weather::Auto)
            .map_or(0.0, |row| row.night_clouds);
        let ambient = [0, 1, 2]
            .map(|c| (ambient_light[c] + zenith[c] * 0.5 + horizon[c] * 0.15).max(night_floor));
        let seconds = client.runtime.tick.max(0) as f32 / TICKS_PER_SECOND;
        let (covers, storm) = self
            .weather
            .covers_for(self.sheet.map(|s| s.cover), self.row.as_ref());
        let (fall, fall_rate, haze) = self.weather.air(self.row.as_ref());
        let drift = self.drift(client.sky.rates());
        let low_height = self.sheet.map_or(LOW_HEIGHT, |s| s.height);
        let low_span = self.sheet.map_or(LOW_SPAN * LOW_SPAN_SHEETS, |s| {
            let gradient = f64::from(s.u[0]).hypot(f64::from(s.u[1]));
            if gradient > 0.0 {
                (1.0 / gradient) as f32 * LOW_SPAN_SHEETS
            } else {
                LOW_SPAN * LOW_SPAN_SHEETS
            }
        });
        let storm_low = if matches!(self.weather, Weather::Storm | Weather::Rain) {
            0.75
        } else {
            1.0
        };
        let shape = [
            (low_height * storm_low, LOW_THICKNESS, low_span, 0.95),
            (MIDDLE.0, LOW_THICKNESS, MIDDLE.1, 0.7),
            (HIGH.0, LOW_THICKNESS, HIGH.1, 0.45),
        ];
        // Where each layer's pattern stands under the eye, in whole repeats.
        let places: [[f64; 2]; 3] = std::array::from_fn(|i| {
            let span64 = f64::from(shape[i].2);
            let at = |e: f32, d: f64| {
                (f64::from(e) - d * f64::from(seconds) * f64::from(DRIFT[i])) / span64
            };
            [at(eye.x, drift[0]), at(eye.z, drift[1])]
        });
        let layers: [CloudLayer; 3] = std::array::from_fn(|i| {
            let (height, thickness, span, opacity) = shape[i];
            CloudLayer {
                height: (height - eye.y).max(1_000.0),
                thickness,
                cover: covers[i],
                opacity,
                span,
                offset: places[i].map(wrapped),
                kind: i as u32,
            }
        });
        if let Some(window) = tracing() {
            let tick = client.runtime.tick.max(0);
            let key = match window {
                Some((a, b)) if (a..b).contains(&seconds) => tick,
                _ => tick / 181 * 181,
            };
            if self.traced.swap(key, Ordering::Relaxed) != key {
                let said: Vec<String> = (0..3)
                    .map(|i| {
                        format!(
                            "{} place ({:.4}, {:.4}) offset ({:.4}, {:.4})",
                            ["low", "middle", "high"][i],
                            places[i][0],
                            places[i][1],
                            layers[i].offset[0],
                            layers[i].offset[1]
                        )
                    })
                    .collect();
                println!(
                    "sky trace: tick {} ({seconds:.2} s) eye ({:.0}, {:.0}, {:.0}) drift ({:.1}, {:.1}) \
                     spans ({:.0}, {:.0}, {:.0}) {}; {}; the original's scroll {:?}",
                    client.runtime.tick,
                    eye.x,
                    eye.y,
                    eye.z,
                    drift[0],
                    drift[1],
                    shape[0].2,
                    shape[1].2,
                    shape[2].2,
                    match self.technique {
                        CloudTechnique::Layers => "sheets",
                        CloudTechnique::March => "march",
                        CloudTechnique::Volume => "volume",
                    },
                    said.join("; "),
                    client.sky.offsets()
                );
            }
        }
        // A storm's lightning: a flash in about one of four windows of
        // 6.5 simulated seconds, from the tick, so a replay sees the same.
        let flash = if self.weather == Weather::Storm {
            let window = (seconds / 6.5).floor() as u32;
            let into = seconds / 6.5 - window as f32;
            let hash = window.wrapping_mul(0x9e37_79b9).rotate_left(13) ^ 0x68e3_1da4;
            if hash % 4 == 0 && into < 0.04 {
                1.0 - into / 0.04
            } else {
                0.0
            }
        } else {
            0.0
        };
        // **The rain maps' lightning** (W7): the same flash the scene and the
        // cockpit take, so the three light together.
        let flash = flash.max(
            client
                .weather
                .sky_flash(u32::try_from(client.runtime.tick.max(0)).unwrap_or(0)),
        );
        let share = self.fog_height;
        // **The distant spires** (N17): the ring's centre about the eye, the
        // key light, the sky's ambient and the world's fog.
        let spires = self.spires.map(|place| SpireFrame {
            offset: [
                (place.centre[0] - f64::from(eye.x)) as f32,
                -eye.y,
                (place.centre[1] - f64::from(eye.z)) as f32,
            ],
            light: sun.map(|(towards, colour, _)| (towards, colour)),
            ambient,
            fog: fog.map(|f| (decode_bytes(f.colour), f.distance, share)),
            curve: fog.map_or(mercs_render::raster::FogCurve::Linear, |f| f.curve),
            layer: place.layer,
            storm,
            // The range halves toward the horizon's colour over 35 km of
            // clear air, sooner as the mission's haze thickens.
            air: (horizon, place.air * (1.0 - 0.7 * haze)),
            clearing: self.clearing,
        });
        ModernSky {
            zenith,
            horizon,
            horizon_sine: 0.15,
            sun,
            moon: night,
            ambient,
            fog: fog.map(|f| (decode_bytes(f.colour), share)),
            fog_curve: fog.map_or(mercs_render::raster::FogCurve::Linear, |f| f.curve),
            fog_layer: fog.and_then(|f| f.layer),
            layers,
            technique: self.technique,
            stars: match twilight {
                Some(t) => t.stars,
                None if night => 1.0,
                None => 0.0,
            },
            storm,
            flash,
            distant: painted_range(self.ring, spires.is_some(), eye.y),
            seconds,
            debug: self.debug,
            haze,
            fall: (fall.index(), fall_rate),
            spires,
            twilight: twilight.map(|t| mercs_render::device::TwilightTerms {
                glow: t.glow,
                reach: TWILIGHT_REACH,
            }),
        }
    }

    /// **Say the terms in the log, once a mission**, when the device first
    /// drew them (not when it declined, under Classic's fetch).
    pub fn said_drawn(&self, terms: &ModernSky, fog: Option<Fog>, rates: [f32; 2]) {
        if self.said.swap(true, Ordering::Relaxed) {
            return;
        }
        let drift = self.drift(rates);
        let (elevation, azimuth) = terms.sun.map_or((0.0, 0.0), |(d, _, _)| {
            (d.y.asin().to_degrees(), d.x.atan2(d.z).to_degrees())
        });
        let covers = terms.layers.map(|l| l.cover);
        println!(
            "sky: modern terms: zenith {:.3?}, horizon {:.3?} ({}), {} at {elevation:.1} degrees \
             up, azimuth {azimuth:.1} (the key light's), night {}, covers {covers:.2?}, storm {}, \
             low layer {:.0} over the eye drifting {:.0} {:.0} units a second, fog {}",
            terms.zenith,
            terms.horizon,
            if terms.fog.is_some() {
                "the world's fog colour"
            } else {
                "no fog: the fill and the key light"
            },
            if terms.moon { "moon" } else { "sun" },
            terms.moon,
            terms.storm,
            terms.layers[0].height,
            drift[0],
            drift[1],
            match (fog.filter(|f| f.distance > 0.0), terms.fog) {
                (Some(f), Some((_, share))) => format!(
                    "{:?} to {:.0} units, its layer {share:.4} of that ({HAZE_DEGREES} degrees half), ramp {}",
                    f.colour,
                    f.distance,
                    terms.fog_curve.name()
                ),
                _ => "none".to_owned(),
            },
        );
        if let (Some(terms_twilight), Some(asked)) = (terms.twilight, self.twilight) {
            let state = twilight_state(elevation, asked);
            println!(
                "sky: twilight state (ADR 0307): the record asks stars {} and glow {}; the sun \
                 {:.1} degrees under, so the sky {:.3} of the way to the night's (zenith {:.4?}), \
                 the sun's light {:.3} of its colour {:.3?}, stars {:.3}, the glow {:.3} of it \
                 reaching {:.2} ({TWILIGHT_NIGHT_DEPTH} degrees to the night, stars out at \
                 {TWILIGHT_STARS_OUT}); no moon, and the windows keep the night rule",
                asked.stars,
                asked.glow,
                -elevation,
                state.night,
                terms.zenith,
                1.0 - state.night,
                terms.sun.map_or([0.0; 3], |(_, c, _)| c),
                terms.stars,
                terms_twilight.glow,
                terms_twilight.reach,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The sky's fog layer is the haze's 3 degrees unless the lever names a
    /// positive height.
    #[test]
    fn the_sky_fog_height_is_the_haze_unless_named() {
        let haze = 0.5 * HAZE_DEGREES.to_radians().sin();
        for storm in [false, true] {
            let own = if storm { 1.0 } else { haze };
            assert!((sky_fog_height_of(None, storm) - own).abs() < 1e-7);
            assert!((sky_fog_height_of(Some("junk"), storm) - own).abs() < 1e-7);
            assert!((sky_fog_height_of(Some("0"), storm) - own).abs() < 1e-7);
            assert!((sky_fog_height_of(Some(" 0.5 "), storm) - 0.5).abs() < 1e-7);
        }
        assert_eq!(mission_of_scene("mcc3scn1"), "mcc3");
        assert_eq!(mission_of_scene("MCC6SCN1"), "MCC6");
        assert_eq!(mission_of_scene("sol1"), "sol1");
    }

    /// **The drift carries the original's scroll through the sheet's
    /// coordinates**: a sheet whose `u` runs along `x` at one repeat in
    /// 1,000 units, scrolled 0.001 repeats a tick in `u`, drifts 1 unit a
    /// tick toward `-x` (a pattern sampled at `u + s` moves back).
    #[test]
    fn the_drift_follows_the_scroll() {
        let plan = Plan {
            replaced: Vec::new(),
            summary: String::new(),
            ring: None,
            sheet: Some(Sheet {
                height: 100_000.0,
                cover: 0.5,
                light: 0.5,
                u: [0.001, 0.0, 0.0],
                v: [0.0, 0.002, 0.0],
            }),
            weather: Weather::Auto,
            row: None,
            spires: None,
            clearing: 0.0,
            fog_height: 0.5 * HAZE_DEGREES.to_radians().sin(),
            technique: CloudTechnique::Layers,
            wind: 1.0,
            debug: 0,
            said: Arc::new(AtomicBool::new(false)),
            traced: Arc::new(AtomicI32::new(-1)),
            twilight: None,
        };
        let drift = plan.drift([0.001, 0.0]);
        assert!((drift[0] + 181.0).abs() < 1e-6, "{drift:?}");
        assert!(drift[1].abs() < 1e-9);
        let drift = plan.drift([0.0, 0.002]);
        assert!((drift[1] + 181.0).abs() < 1e-6, "{drift:?}");
    }

    /// **A wrap keeps the clouds in place** (round fourteen): the shape
    /// `sky_modern.wgsl`'s `sheet` reads at a grid of pixels, emulated from
    /// the noise image's top level, a frame either side of a layer's place
    /// crossing a whole repeat. Wrapped at one repeat (the old wrap), the
    /// heaped and broken layers' second octave and the streaks' shear moved
    /// at every crossing; wrapped over [`PATTERN_REPEATS`], a crossing moves
    /// them no more than a frame's drift does, the hundredth's too.
    #[test]
    fn a_wrap_keeps_the_clouds_in_place() {
        use crate::hardware::sky::modern::{NOISE_2D, SHADER, noise_2d};
        // The emulation is the shader's: its octave, its shear, the slab's
        // volume.
        for term in [
            "uv * 3.17 + vec2<f32>(0.31, 0.73) + warp",
            "uv = vec2<f32>(uv.x * 0.3 + uv.y * 0.05, uv.y);",
            "vec3<f32>(uv.x * 4.0,",
            "uv.y * 4.0)",
        ] {
            assert!(SHADER.contains(term), "the shader no longer reads {term}");
        }
        let (_, bytes) = noise_2d();
        let n = NOISE_2D as i64;
        // The tiled sampler at the top level: bilinear, wrapping.
        let sample = |uv: [f32; 2]| -> [f32; 4] {
            let x = uv[0] * n as f32 - 0.5;
            let y = uv[1] * n as f32 - 0.5;
            let (x0, y0) = (x.floor(), y.floor());
            let (fx, fy) = (x - x0, y - y0);
            let at = |dx: i64, dy: i64, c: usize| {
                let xx = (x0 as i64 + dx).rem_euclid(n) as usize;
                let yy = (y0 as i64 + dy).rem_euclid(n) as usize;
                f32::from(bytes[(yy * n as usize + xx) * 4 + c]) / 255.0
            };
            std::array::from_fn(|c| {
                let top = at(0, 0, c) + (at(1, 0, c) - at(0, 0, c)) * fx;
                let bottom = at(0, 1, c) + (at(1, 1, c) - at(0, 1, c)) * fx;
                top + (bottom - top) * fy
            })
        };
        let fbm = |s: [f32; 4]| s[0] * 0.5333 + s[1] * 0.2667 + s[2] * 0.1333 + s[3] * 0.0667;
        let shape = |uv: [f32; 2], streaked: bool| {
            if streaked {
                return fbm(sample([uv[0] * 0.3 + uv[1] * 0.05, uv[1]]));
            }
            let a = sample(uv);
            let warp = [(a[0] - 0.5) * 0.12, (a[1] - 0.5) * 0.12];
            let b = sample([uv[0] * 3.17 + 0.31 + warp[0], uv[1] * 3.17 + 0.73 + warp[1]]);
            fbm(a) * 0.7 + fbm(b) * 0.3
        };
        let old = |place: f64| (place - place.floor()) as f32;
        // The most any pixel's shape changes between the frame before
        // `place` and the frame after, along `axis`: bet1's low layer drifts
        // 0.0042 repeats a second, 7e-5 a frame.
        let frame = 7e-5;
        let change = |place: f64, axis: usize, streaked: bool, wrap: &dyn Fn(f64) -> f32| {
            let mut most = 0.0f32;
            for i in 0..32 {
                for j in 0..32 {
                    let pixel = [i as f32 / 37.0, j as f32 / 41.0];
                    let at = |p: f64| {
                        let mut uv = [pixel[0] + wrap(0.25), pixel[1] + wrap(0.25)];
                        uv[axis] = pixel[axis] + wrap(p);
                        shape(uv, streaked)
                    };
                    most = most.max((at(place - frame / 2.0) - at(place + frame / 2.0)).abs());
                }
            }
            most
        };
        for streaked in [false, true] {
            for axis in [0, 1] {
                // A frame's own drift, away from any crossing: the bound.
                let drift = change(0.5, axis, streaked, &wrapped);
                assert!(drift < 0.02, "a frame's drift {drift}");
                for crossing in [1.0, 2.0, 37.0, 100.0, 0.0, -100.0, 1300.0] {
                    let now = change(crossing, axis, streaked, &wrapped);
                    let before = change(crossing, axis, streaked, &old);
                    println!(
                        "streaked {streaked}, axis {axis}, crossing {crossing}: a frame's drift \
                         {drift:.4}, now {now:.4}, the old wrap {before:.4}"
                    );
                    assert!(
                        now < 0.02,
                        "streaked {streaked}, axis {axis}: the crossing at {crossing} moved a pixel {now}"
                    );
                    assert!(
                        before > 0.1,
                        "streaked {streaked}, axis {axis}: the old wrap at {crossing} moved a pixel only {before}"
                    );
                }
            }
        }
        // And the place the shader is handed stays under a hundred repeats.
        assert_eq!(wrapped(-0.25), 99.75);
        assert_eq!(wrapped(1300.5), 0.5);
    }

    /// **The weather's covers**: automatic is the dome's, clear without a
    /// sheet; the levers' are fixed and only a storm darkens much.
    #[test]
    fn the_weather_reads_the_dome() {
        assert_eq!(Weather::Auto.covers(None).0[0], 0.0);
        assert_eq!(Weather::Auto.covers(Some(0.42)).0[0], 0.42);
        assert_eq!(Weather::Auto.covers(Some(0.99)).0[0], 0.85);
        assert!(Weather::Storm.covers(None).1 > 0.5);
        assert_eq!(Weather::from_word(Some(" Storm ")), Weather::Storm);
        assert_eq!(Weather::from_word(Some("rain")), Weather::Rain);
        assert_eq!(Weather::from_word(Some("hail")), Weather::Auto);
        assert_eq!(Weather::from_word(None), Weather::Auto);
    }

    /// **The table's row decides the automatic weather** (N17): its covers,
    /// deck, haze and what falls; `dome` sets the row aside for N13's
    /// reading of the sheet, and a scene with no row takes that reading.
    #[test]
    fn the_table_decides_the_automatic_weather() {
        let row = mercs_texgen::weather::for_scene("wol1scn1").expect("wol1's row");
        assert_eq!(row.fall, Fall::Rain);
        let (covers, deck) = Weather::Auto.covers_for(Some(0.49), Some(&row));
        assert_eq!(covers, [row.low, row.middle, row.high]);
        assert_eq!(deck, row.deck);
        assert_eq!(
            Weather::Auto.air(Some(&row)),
            (Fall::Rain, row.fall_rate, row.haze)
        );
        let (dome, _) = Weather::Dome.covers_for(Some(0.49), Some(&row));
        assert_eq!(dome, Weather::Auto.covers(Some(0.49)).0);
        assert_eq!(Weather::Dome.air(Some(&row)).0, Fall::None);
        assert_eq!(
            Weather::Auto.covers_for(Some(0.49), None),
            Weather::Auto.covers(Some(0.49))
        );
        let ash = mercs_texgen::weather::for_scene("mcc3scn1").expect("mcc3's row");
        assert_eq!(ash.fall, Fall::Ash);
        let snow = mercs_texgen::weather::for_scene("iva1scn1").expect("iva1's row");
        assert_eq!(snow.fall, Fall::Snow);
    }

    /// **The painted range and the spires are never both drawn** (S7): the
    /// range stands only where the skyline was read and no spires stand.
    #[test]
    fn the_painted_range_gives_way_to_the_spires() {
        let ring = Some([184_518.0, 93_993.0]);
        assert_eq!(painted_range(ring, true, 2_000.0), None);
        assert_eq!(
            painted_range(ring, false, 2_000.0),
            Some([184_518.0, 93_993.0, 2_000.0])
        );
        assert_eq!(painted_range(None, false, 2_000.0), None);
        assert_eq!(painted_range(None, true, 2_000.0), None);
    }

    /// **The spires' clearing is the map's row** (S9), the lever over it:
    /// `off` draws N17's paling, a number in range sets every map's, and a
    /// scene with no row (a desert, an unknown) keeps N17's.
    #[test]
    fn the_spires_clearing_is_the_maps_row() {
        let row = mercs_texgen::weather::spire_haze_rows()
            .into_iter()
            .next()
            .expect("a row");
        assert_eq!(clearing_for(&row.scene, None).0, row.clearing);
        assert_eq!(clearing_for(&row.scene, Some("table")).0, row.clearing);
        assert_eq!(clearing_for(&row.scene, Some(" OFF ")).0, 0.0);
        assert_eq!(clearing_for(&row.scene, Some("0")).0, 0.0);
        assert_eq!(clearing_for("sig2scn1", Some("0.25")).0, 0.25);
        assert_eq!(clearing_for("sig2scn1", Some("1.5")).0, 0.0);
        assert_eq!(clearing_for("sig2scn1", None).0, 0.0);
        assert_eq!(clearing_for("nowhere", None).0, 0.0);
        assert!(
            clearing_for(&row.scene, None)
                .1
                .contains("spire haze table")
        );
    }

    /// **The thin-aired worlds are those whose scenes author no fog and bind
    /// no cloud sheet** (ADR 0270, 2026-12-12): on the weather table as
    /// committed, `gra`, `spa` and `buz`, every scene of each; `out1scn1` (his
    /// "Good.") and `wol1scn1` keep the air as flown; `out3scn1` binds no
    /// sheet but its world's others do; the random-mission templates never.
    #[test]
    fn a_thin_aired_world_authors_no_fog_and_no_cloud() {
        let mut thin: Vec<String> = mercs_texgen::weather::rows()
            .into_iter()
            .filter(|row| thin_air(&row.scene))
            .map(|row| row.scene)
            .collect();
        thin.sort();
        let worlds: std::collections::BTreeSet<&str> = thin.iter().map(|s| &s[..3]).collect();
        assert_eq!(
            worlds.into_iter().collect::<Vec<_>>(),
            ["buz", "gra", "spa"]
        );
        assert_eq!(thin.len(), 9, "{thin:?}");
        assert!(thin_air("GRA1SCN1"));
        for scene in [
            "out1scn1", "out3scn1", "wol1scn1", "sol3scn1", "mis0scn1", "", "x",
        ] {
            assert!(!thin_air(scene), "{scene}");
        }
    }

    /// **The spire haze table's rows are green maps** (S9): each a grassland
    /// map (`mercs_dressing::biome`, by its floor image), but for the two the
    /// owner's Q6 named or kinned (`mcc4`, and `mcc7` its twin); rog1, which
    /// he named, has one; and no desert, arena or station.
    #[test]
    fn the_spire_haze_rows_are_the_green_maps() {
        use mercs_dressing::biome::{Biome, for_scene};
        let rows = mercs_texgen::weather::spire_haze_rows();
        for row in &rows {
            let named = ["mcc4scn1", "mcc7scn1"].contains(&row.scene.as_str());
            assert!(
                named || for_scene(&row.scene) == Some(Biome::Grassland),
                "{} is not a green map",
                row.scene
            );
        }
        for scene in ["rog1scn1", "mcc4scn1"] {
            assert!(rows.iter().any(|r| r.scene == scene), "{scene}");
        }
        for scene in ["sig2scn1", "sol5scn1", "spa1scn1", "iva1scn1"] {
            assert!(!rows.iter().any(|r| r.scene == scene), "{scene}");
        }
    }

    /// **W13's three mends and W14's feet are on unless the lever names
    /// them**: `authored` or `off` leaves all four as before, a list leaves
    /// those it names, anything else mends all four.
    #[test]
    fn the_spires_mend_their_seams_unless_the_lever_says() {
        let all = Mends {
            wrap: true,
            holes: true,
            skirt: true,
            feet: true,
        };
        assert_eq!(Mends::from_word(None), all);
        assert_eq!(Mends::from_word(Some("nonsense")), all);
        for word in ["authored", "OFF"] {
            assert_eq!(
                Mends::from_word(Some(word)),
                Mends {
                    wrap: false,
                    holes: false,
                    skirt: false,
                    feet: false,
                }
            );
        }
        assert_eq!(
            Mends::from_word(Some("wrap, skirt")),
            Mends {
                wrap: false,
                holes: true,
                skirt: false,
                feet: true,
            }
        );
        assert_eq!(
            Mends::from_word(Some("holes")),
            Mends {
                holes: false,
                ..all
            }
        );
        // W14's feet alone, the control for its mend.
        assert_eq!(Mends::from_word(Some("feet")), Mends { feet: false, ..all });
    }

    /// **The skyline keeps each column's mountain** and its colour, and a
    /// column with none takes the mean.
    #[test]
    fn the_skyline_reads_the_strip() {
        let (w, h) = (4u32, 8u32);
        let mut strip = mercs_texgen::sky::Image::clear(w, h);
        for y in 0..h {
            for x in 0..w {
                let mountain = (h - y) <= x * 2;
                let at = ((y * w + x) * 4) as usize;
                strip.rgba[at..at + 4].copy_from_slice(&if mountain {
                    [100, 50, 20, 255]
                } else {
                    [200, 200, 255, 90]
                });
            }
        }
        let line = skyline(&strip);
        assert_eq!((line.width, line.height), (4, 1));
        let shares: Vec<u8> = line.rgba.chunks_exact(4).map(|t| t[0]).collect();
        assert_eq!(shares, [0, 64, 128, 191]);
        assert_eq!(&line.rgba[4..8], &[64, 100, 50, 20]);
        assert_eq!(&line.rgba[0..4], &[0, 100, 50, 20]);
    }

    /// **The twilight state follows the sun's depth** (ADR 0307): at the
    /// horizon and above no stars and no night in the sky; the stars full
    /// at 6 degrees under, the sky the night's at 12; the glow the record's
    /// times the state's; and from 2 degrees up to 16 under, a tenth of a
    /// degree never moves a term by more than the ease's steepest step
    /// (1.5 / 6 a degree for the stars): nothing pops.
    #[test]
    fn the_twilight_state_follows_the_suns_depth() {
        use mercs_app::environment::TwilightSky;
        let asked = TwilightSky {
            stars: 1.0,
            glow: 1.0,
        };
        let near = |a: f32, b: f32| (a - b).abs() < 1e-3;
        for up in [0.0, 6.0, 45.0] {
            let s = twilight_state(up, asked);
            assert_eq!((s.night, s.stars), (0.0, 0.0), "{up}");
            assert!(near(s.glow, TWILIGHT_GLOW));
        }
        // sig1's `predawn-stars`, 4 degrees under: a quarter of the way to
        // the night, three quarters of the stars.
        let s = twilight_state(-4.0, asked);
        assert!(near(s.night, 0.259) && near(s.stars, 0.741), "{s:?}");
        // `predawn-deep`, 8 under.
        let s = twilight_state(-8.0, asked);
        assert!(near(s.night, 0.741) && near(s.stars, 1.0), "{s:?}");
        for under in [12.0, 18.0, 90.0] {
            let s = twilight_state(-under, asked);
            assert_eq!((s.night, s.stars), (1.0, 1.0), "{under}");
        }
        // The record's numbers scale the stars and the glow, and nothing
        // else.
        let s = twilight_state(
            -4.0,
            TwilightSky {
                stars: 0.6,
                glow: 1.8,
            },
        );
        assert!(near(s.night, 0.259) && near(s.stars, 0.6 * 0.741), "{s:?}");
        assert!(near(s.glow, 1.8 * TWILIGHT_GLOW), "{s:?}");
        let mut last = twilight_state(2.0, asked);
        for tenth in 1..=180 {
            let s = twilight_state(2.0 - tenth as f32 / 10.0, asked);
            assert!(
                (s.night - last.night).abs() <= 0.026 && (s.stars - last.stars).abs() <= 0.026,
                "{last:?} to {s:?}"
            );
            assert!(s.night >= last.night && s.stars >= last.stars);
            last = s;
        }
    }
}
