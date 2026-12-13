//! **Ice's slight sheen** (P9, the owner's Q11 of stage 5: "if you'd also
//! like to give the ice a slight reflective property, that would be welcome
//! too and may enhance the visuals of the scene a decent bit also").
//!
//! Enhanced only, presentation only: a term the world's and the relief
//! ground's shaders add to an **ice** material's shallow layer
//! (`mercs_texgen::variants::Ground::Ice`, the families table's ice,
//! `SPAICE1` today), never to snow or any other family. Toward grazing
//! angles the ice takes a share of the sky's colour at the horizon, by
//! Schlick's Fresnel from ice's index of refraction (f0 0.02) and the
//! texel's smoothness; and the sun's highlight is drawn again as a soft
//! lobe about its reflection (roughness 0.22; the glazed texel's own 0.08
//! draws it as sub-pixel sparkle only), at 0.35 of a highlight's strength
//! (`slope_materials.wgsl`'s `ice_sheen`). Both are restrained: at the
//! default strength the sky's share is at most a quarter at a grazing view
//! of a smooth texel, and a few percent looking down.
//!
//! - **The lever**: `MERCS_ICE_SHEEN=off|<strength>`, 1 by default, 0 or
//!   `off` none (the look before P9 to the pixel), up to 2. Read where a
//!   mission's materials are made.
//! - **The sky's colour**: the mission's own background, the colour the
//!   remade Mechs' glass reflects as the sky (`remake_mission`'s `Sky`),
//!   taken to the horizon as that glass takes it (0.6 of the colour and 0.4
//!   of its brightest channel, linear). `build_mission` hands it over
//!   ([`for_flight`]); on the space stations, the only maps with ice, it is
//!   black, so there the sheen darkens the ice toward the horizon as a
//!   polished surface under a black sky does, and the sun's glints show.
//! - **Against the stars** (wave 5, S10; the owner's Q12 of stage 6, "open
//!   for you to experiment with"): on a space mission
//!   (`crate::sky_remade::space`) the ice reflects the starfield's light
//!   rather than the black fill, [`SPACE_SKY`], at [`SPACE_DEFAULT`]'s
//!   strength, so the stations' ice reads as ice against the void.
//!   `MERCS_ICE_SHEEN_SKY=<RRGGBB>|horizon` ([`SKY_LEVER`]) sets the colour
//!   it reflects on any mission (`horizon` the mission's own, as P9 drew it),
//!   for review; `MERCS_ICE_SHEEN` still sets the strength.
//! - **Where it rides**: the material block's spare floats, `flags.w` the
//!   strength and `relief.w` the sky packed as 24-bit display bytes; no
//!   binding, pass, draw or map is added, and no recipe or texture changes,
//!   so the shipped blocks are untouched.

use mercs_texgen::recipe::Recipe;
use mercs_texgen::variants::{self, Ground};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

/// `MERCS_ICE_SHEEN=off|<strength>`: the sheen's strength on ice, 1 by
/// default; `off` (or 0) draws none.
pub const LEVER: &str = "MERCS_ICE_SHEEN";

/// The default strength, the recommendation.
pub const DEFAULT: f32 = 1.0;

/// The largest strength the lever takes.
pub const MOST: f32 = 2.0;

/// The flight's sky at the horizon, packed `0xRRGGBB` in display bytes.
static SKY: AtomicU32 = AtomicU32::new(0);

/// `MERCS_ICE_SHEEN_SKY=<RRGGBB>|horizon`: the colour the sheen reflects,
/// six hexadecimal digits in display bytes, or `horizon` for the mission's
/// own; unset, [`SPACE_SKY`] on a space mission and the mission's own
/// elsewhere.
pub const SKY_LEVER: &str = "MERCS_ICE_SHEEN_SKY";

/// **What the ice reflects on a space mission** (S10): the starfield's
/// light, a dim cool blue-grey, in display bytes, so the glaze toward the
/// horizon keeps ice's cool cast rather than a neutral grey. Picked from a
/// sheet of four colours (black, `141c2a`, `26334a`, `3a4a66`) at three
/// strengths on spa1 and spa2: the colour moves the ice by a level or less,
/// the strength by several.
pub const SPACE_SKY: u32 = 0x14_1c2a;

/// **The sheen's strength on a space mission** by default (S10): 1.5, where
/// the glaze toward the horizon reads as polished ice against the void (at
/// 1 it is faint, at 2 the far ice turns a dirty grey).
pub const SPACE_DEFAULT: f32 = 1.5;

/// Whether the flight is a space mission's, for the default strength.
static SPACE: AtomicBool = AtomicBool::new(false);

/// **The strength a lever's word asks for**: `off`, `0`, `no`, `false` and
/// `none` none; a number, clamped to 0..=[`MOST`]; anything else, or
/// nothing, [`DEFAULT`].
#[must_use]
pub fn strength_of(word: Option<&str>) -> f32 {
    strength_or(word, DEFAULT)
}

/// [`strength_of`] with `default` for an unset or unknown word.
#[must_use]
pub fn strength_or(word: Option<&str>, default: f32) -> f32 {
    match word.map(|w| w.trim().to_ascii_lowercase()).as_deref() {
        None | Some("" | "on" | "default") => default,
        Some("off" | "no" | "false" | "none") => 0.0,
        Some(number) => number
            .parse::<f32>()
            .ok()
            .filter(|v| v.is_finite())
            .map_or(default, |v| v.clamp(0.0, MOST)),
    }
}

/// The strength [`LEVER`] asks for: by default [`DEFAULT`], or
/// [`SPACE_DEFAULT`] on a space mission.
#[must_use]
pub fn strength() -> f32 {
    let word = std::env::var(LEVER).ok();
    if SPACE.load(Ordering::Relaxed) {
        strength_or(word.as_deref(), SPACE_DEFAULT)
    } else {
        strength_of(word.as_deref())
    }
}

/// **The sheen a material made from `recipe` takes**: the lever's strength
/// on ice, 0 on every other recipe.
#[must_use]
pub fn strength_for(recipe: &Recipe) -> f32 {
    if variants::ground_of(recipe) == Some(Ground::Ice) {
        strength()
    } else {
        0.0
    }
}

fn linear(byte: u8) -> f32 {
    let c = f32::from(byte) / 255.0;
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

fn display(c: f32) -> u8 {
    let c = c.clamp(0.0, 1.0);
    let v = if c <= 0.003_130_8 {
        c * 12.92
    } else {
        1.055 * c.powf(1.0 / 2.4) - 0.055
    };
    (v * 255.0).round().clamp(0.0, 255.0) as u8
}

/// **The sky at the horizon from a mission's background**, packed
/// `0xRRGGBB` in display bytes: 0.6 of its linear colour and 0.4 of its
/// brightest channel, as the remade Mechs' glass takes its horizon.
#[must_use]
pub fn horizon_of(background: [u8; 4]) -> u32 {
    let sky = [background[0], background[1], background[2]].map(linear);
    let brightest = sky.iter().copied().fold(0.0, f32::max);
    let [r, g, b] = sky.map(|c| display((0.6 * c + 0.4 * brightest).min(1.0)));
    (u32::from(r) << 16) | (u32::from(g) << 8) | u32::from(b)
}

/// **The colour the sheen reflects**: [`SKY_LEVER`]'s six digits where it
/// gives them, the mission's horizon where it says `horizon`; unset (or
/// unknown), [`SPACE_SKY`] on a space mission and the horizon elsewhere.
#[must_use]
pub fn sky_of(word: Option<&str>, background: [u8; 4], space: bool) -> u32 {
    let word = word.map(str::trim).unwrap_or("");
    if word.eq_ignore_ascii_case("horizon") {
        return horizon_of(background);
    }
    let hex = word.trim_start_matches('#');
    if hex.len() == 6
        && let Ok(value) = u32::from_str_radix(hex, 16)
    {
        return value;
    }
    if space {
        SPACE_SKY
    } else {
        horizon_of(background)
    }
}

/// **The flight's sky**, from its mission's background (`build_mission`),
/// or the starfield's on a space mission ([`sky_of`]).
pub fn for_flight(background: [u8; 4]) {
    let space = crate::sky_remade::space::current().is_some();
    SPACE.store(space, Ordering::Relaxed);
    let word = std::env::var(SKY_LEVER).ok();
    SKY.store(
        sky_of(word.as_deref(), background, space),
        Ordering::Relaxed,
    );
}

/// The flight's sky at the horizon, packed as [`horizon_of`] packs it; black
/// before any flight.
#[must_use]
pub fn sky() -> u32 {
    SKY.load(Ordering::Relaxed)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn recipe(name: &str) -> Recipe {
        mercs_texgen::recipes::committed()
            .unwrap()
            .into_iter()
            .find(|r| r.names.iter().any(|n| n == name))
            .unwrap()
    }

    /// The lever: on at 1 by default, off at 0, a number clamped.
    #[test]
    fn the_lever_names_a_strength_or_none() {
        assert_eq!(strength_of(None), 1.0);
        assert_eq!(strength_of(Some("")), 1.0);
        assert_eq!(strength_of(Some("on")), 1.0);
        assert_eq!(strength_of(Some("off")), 0.0);
        assert_eq!(strength_of(Some("0")), 0.0);
        assert_eq!(strength_of(Some("0.5")), 0.5);
        assert_eq!(strength_of(Some("9")), MOST);
        assert_eq!(strength_of(Some("-1")), 0.0);
        assert_eq!(strength_of(Some("nonsense")), DEFAULT);
    }

    /// **Ice alone takes it**: SPAICE1, never the snow (IVA1GROU) or any
    /// other ground or a facade.
    #[test]
    fn only_ice_takes_the_sheen() {
        let all = mercs_texgen::recipes::committed().unwrap();
        let shining: Vec<_> = all
            .iter()
            .filter(|r| variants::ground_of(r) == Some(Ground::Ice))
            .map(Recipe::name)
            .collect();
        assert_eq!(shining, ["SPAICE1"]);
        // The lever is not set under the tests, so the default.
        if std::env::var_os(LEVER).is_none() {
            assert_eq!(strength_for(&recipe("SPAICE1")), DEFAULT);
        }
        for name in [
            "IVA1GROU", "GRASS00", "SIG1GROU", "MCC1GROU", "GRA1GRO1", "IVA1CLIF",
        ] {
            assert_eq!(strength_for(&recipe(name)), 0.0, "{name}");
        }
    }

    /// **The colour reflected** (S10): the starfield's on a space mission,
    /// the horizon elsewhere, the lever's six digits or `horizon` over
    /// either; an unknown word is no word.
    #[test]
    fn the_sheen_reflects_the_stars_in_space() {
        let blue = [60, 110, 200, 255];
        assert_eq!(sky_of(None, [0, 0, 0, 255], true), SPACE_SKY);
        assert_eq!(sky_of(None, blue, false), horizon_of(blue));
        assert_eq!(sky_of(Some("horizon"), [0, 0, 0, 255], true), 0);
        assert_eq!(sky_of(Some("#203040"), blue, false), 0x20_3040);
        assert_eq!(sky_of(Some("a0b0c0"), blue, true), 0xa0_b0c0);
        assert_eq!(sky_of(Some("nonsense"), blue, true), SPACE_SKY);
        assert_eq!(strength_or(None, SPACE_DEFAULT), SPACE_DEFAULT);
        assert_eq!(strength_or(Some("0.5"), SPACE_DEFAULT), 0.5);
    }

    /// The horizon: black stays black (the space stations); a blue sky is
    /// lifted toward its brightest channel, as the glass takes it.
    #[test]
    fn the_horizon_is_the_glass_horizon() {
        assert_eq!(horizon_of([0, 0, 0, 255]), 0);
        assert_eq!(horizon_of([255, 255, 255, 255]), 0xff_ffff);
        let blue = horizon_of([60, 110, 200, 255]);
        let (r, g, b) = (blue >> 16, (blue >> 8) & 255, blue & 255);
        assert!(r > 60 && g > 110 && b >= 200, "{blue:06x}");
        assert!(r < g && g < b, "{blue:06x}");
        // Packed exactly in an f32 (the block's float).
        assert_eq!(0xff_ffff_u32 as f32 as u32, 0xff_ffff);
    }
}
