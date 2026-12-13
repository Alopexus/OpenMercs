//! **The city's lamps lit at night** (stage 4 of `docs/PLAN_CITY_UPLIFT.md`,
//! Enhanced): each standing lamp's lens glows, a halo round it and a pool of
//! its light on the ground below, drawn as the ground's glows and the
//! arena beacons' halos are, so the GPU's 32 lights are untouched.
//!
//! **Diegetic** (the owner, 2026-10-28: "make sure that any baked lights
//! correctly go out when the lamp that is diegetically producing the light
//! is destroyed or knocked down. It can flicker briefly before going out
//! too on occasion, for effect"): nothing is baked; every frame asks each
//! lamp whether it stands. A knocked lamp goes out, [`FLICKER_SHARE`] of
//! them after a flicker of up to [`FLICKER_SECONDS`]' worth while they
//! fall, the halo and the pool following the head down ([`lit`]).
//!
//! **When**: under a night's authored light
//! (`resident_world::textures::authored_night`), or always under
//! [`LEVER`]`=day` for a review on a day map; `off` draws none.
//! Presentation only.

use super::breakage::{self, Break};
use super::{Built, Dressing, STEPS_PER_SECOND, URBAN, axes, mix, unit, urban};
use mercs_render::device::LampLight;
use mercs_render::halo::{Halo, Shape};
use mercs_render::math::Vec3;
use mercs_render::raster::GroundGlow;

/// `MERCS_STREET_LIGHTS=off|on|day`: none; at night (the default); or by
/// day too, a review's.
pub const LEVER: &str = "MERCS_STREET_LIGHTS";

/// The lamp's lens, world units in its model (`build_props.py`'s `lamp`:
/// 2.2 m out along its arm, its face 8.53 m up).
pub const LAMP_LENS: [f64; 3] = [220.0, 850.0, 0.0];

/// The share of knocked lamps that flicker before going out.
pub const FLICKER_SHARE: f64 = 0.5;

/// A flickering lamp's flicker, seconds, from the least to the most.
pub const FLICKER_SECONDS: [f64; 2] = [0.3, 1.2];

/// The flicker's step, seconds: the light is on or off for each.
pub const FLICKER_STEP: f64 = 0.06;

/// The share of a flicker's steps the light is on.
pub const FLICKER_ON: f64 = 0.55;

/// A pool's half side on the ground, world units: about 13 m across.
pub const POOL_SIZE: f32 = 650.0;

/// A pool's colour: a warm sodium light.
pub const POOL_COLOUR: [u8; 3] = [190, 130, 64];

/// The lens's halo: its reach (world units), colour, alpha and least
/// pixels; and the faint wide glow round it.
pub const HALO: (f32, [u8; 3], f32, f32) = (45.0, [255, 214, 150], 0.9, 1.5);
pub const GLOW: (f32, [u8; 3], f32, f32) = (220.0, [255, 170, 90], 0.22, 3.0);

/// **How far from the eye each part is drawn**, world units: a lens's
/// halo to 500 m, its wide glow to 150 m, a pool to 350 m. Every lamp's
/// to the fog cost bet2's night 9 ms of CPU a frame (1,100 lamps, all
/// three parts through the immediate path, each halo's triangle submitted
/// on its own); past these a pool is a smear and a halo a point under the
/// fog.
pub const HALO_REACH: f64 = 50_000.0;
pub const GLOW_REACH: f64 = 15_000.0;
pub const POOL_REACH: f64 = 35_000.0;

/// A lens's halo's sides: a few pixels wide, six read as round.
pub const LENS_SIDES: usize = 6;

/// **A lamp's light on what stands under it** (the owner, 2026-10-28: "own
/// list, nearest lamps"): how far it reaches from the lens, world units
/// (about 18 m: the ground under a lens 8.5 m up at six tenths, a car's
/// roof at seven), its colour the pool's.
pub const LIGHT_REACH: f32 = 1800.0;

/// The lamps lighting, the nearest the eye: no more than the passes take,
/// none past this, world units.
pub const LIGHT_CHOICE: f64 = 20_000.0;

/// The share of the chosen lamps' reach from the eye over which their light
/// fades out, so a lamp entering or leaving the handful is not seen to.
pub const LIGHT_FADE: f64 = 0.3;

/// **The lamps' light on what stands under them**, times the pool's colour
/// (the owner, 2026-10-28, from a sweep of 1, 2.5 and 4 on bet2's parked
/// cars: a car's top as bright as the pool round it; 4 blew out its roof).
pub const LIGHT_GAIN: f32 = 2.5;

/// `MERCS_STREET_LIGHT_GAIN`: [`LIGHT_GAIN`] unless it says otherwise, 0
/// none. A review's lever.
pub const GAIN_LEVER: &str = "MERCS_STREET_LIGHT_GAIN";

fn gain() -> f32 {
    std::env::var(GAIN_LEVER)
        .ok()
        .and_then(|v| v.trim().parse::<f32>().ok())
        .filter(|g| g.is_finite() && *g >= 0.0)
        .unwrap_or(LIGHT_GAIN)
}

/// `MERCS_STREET_LIGHT_PARTS=pools|halos|lights`, or a list of them
/// (`pools,halos`): an instrument, the parts named alone for the cost; all
/// unless it says otherwise.
pub const PARTS_LEVER: &str = "MERCS_STREET_LIGHT_PARTS";

/// Whether [`PARTS_LEVER`] keeps `part` (`pools`, `halos` or `lights`).
fn part(part: &str) -> bool {
    std::env::var(PARTS_LEVER)
        .ok()
        .map(|v| v.trim().to_ascii_lowercase())
        .is_none_or(|v| {
            v.is_empty() || v == "both" || v == "all" || v.split(',').any(|w| w.trim() == part)
        })
}

/// When the lamps are lit ([`LEVER`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Off,
    Night,
    Always,
}

impl Mode {
    /// The lever's word: `off`, `day` (or `always`), else at night.
    #[must_use]
    pub fn of(lever: Option<&str>) -> Mode {
        match lever.map(|v| v.trim().to_ascii_lowercase()).as_deref() {
            Some("off" | "0" | "no" | "false") => Mode::Off,
            Some("day" | "always") => Mode::Always,
            _ => Mode::Night,
        }
    }

    /// Whether the lamps are lit on a map whose light is `night`'s.
    #[must_use]
    pub fn lit(self, night: bool) -> bool {
        match self {
            Mode::Off => false,
            Mode::Night => night,
            Mode::Always => true,
        }
    }
}

/// The mode the environment asks for.
#[must_use]
pub fn chosen() -> Mode {
    Mode::of(std::env::var(LEVER).ok().as_deref())
}

/// **How long lamp `index`'s flicker lasts**, seconds: none for most, up to
/// [`FLICKER_SECONDS`] for [`FLICKER_SHARE`] of them, by the copy.
#[must_use]
pub fn flicker(index: u32) -> f64 {
    let h = mix(u64::from(index) ^ 0x666c_6963_6b65);
    if unit(h) < FLICKER_SHARE {
        FLICKER_SECONDS[0] + (FLICKER_SECONDS[1] - FLICKER_SECONDS[0]) * unit(mix(h))
    } else {
        0.0
    }
}

/// **Whether lamp `index` gives light** `seconds` after it was knocked
/// (`None`: standing): standing, yes; knocked, only during its flicker
/// ([`flicker`]), on for [`FLICKER_ON`] of its steps by the copy and the
/// step, never after.
#[must_use]
pub fn lit(index: u32, seconds: Option<f64>) -> bool {
    let Some(seconds) = seconds else {
        return true;
    };
    if seconds < 0.0 {
        return true;
    }
    if seconds >= flicker(index) {
        return false;
    }
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let step = (seconds / FLICKER_STEP).floor() as u64;
    // The first step stays on: the knock is seen, then the flicker.
    step == 0 || unit(mix(u64::from(index) ^ mix(step ^ 0x6f6e))) < FLICKER_ON
}

/// One lamp giving light: its lens and the ground under it, world units.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Light {
    pub lens: [f64; 3],
    pub ground: [f64; 3],
}

impl Dressing {
    /// **The lamps giving light** at the presented tick (`tick` without
    /// one): none unless the mode lights them on a map whose light is
    /// `night`'s, or before the props are made.
    #[must_use]
    pub fn street_lights(&self, mode: Mode, night: bool, tick: i32) -> Vec<Light> {
        if !mode.lit(night) {
            return Vec::new();
        }
        let Some(built) = self.built() else {
            return Vec::new();
        };
        let now = self.presented.get().unwrap_or(f64::from(tick));
        let breakage = self.breakage.borrow();
        self.lamps_of(&built)
            .iter()
            .filter_map(|&(index, lens)| {
                let broke = breakage.broken.get(&index);
                let since = broke.map(|b| (now - f64::from(b.tick)) / STEPS_PER_SECOND);
                lit(index, since).then(|| light(&built, index, lens, broke, now))
            })
            .collect()
    }

    /// The lamps among the copies, with their lenses: found once.
    fn lamps_of(&self, built: &Built) -> &[(u32, [f64; 3])] {
        self.lamps.get_or_init(|| {
            built
                .cells
                .iter()
                .filter(|cell| cell.layer == URBAN)
                .flat_map(|cell| cell.copies.clone())
                .filter_map(|index| {
                    let copy = &built.copies[index as usize];
                    let lens = built.street.props.get(&copy.prop)?.light?;
                    Some((index, lens))
                })
                .collect()
        })
    }
}

/// Lamp `index`'s light at presentation tick `now`: its lens where the
/// lamp stands, or where its head has fallen to.
fn light(built: &Built, index: u32, lens: [f64; 3], broke: Option<&Break>, now: f64) -> Light {
    let copy = &built.copies[index as usize];
    let s = f64::from(copy.turn[2]);
    let mut columns = axes(copy).map(|v| v.map(|v| v * s));
    if let Some(broke) = broke {
        let since = ((now - f64::from(broke.tick)) / STEPS_PER_SECOND).max(0.0);
        let height = built.props[copy.prop as usize].height * s;
        let fall = breakage::fall_seconds(height / 100.0) * broke.pace;
        columns = breakage::toppled(
            columns,
            broke.away,
            breakage::lean_to(since, fall, urban::FLAT),
        );
    }
    let at: [f64; 3] = std::array::from_fn(|axis| {
        copy.at[axis] + (0..3).map(|k| columns[k][axis] * lens[k]).sum::<f64>()
    });
    Light {
        lens: at,
        ground: [at[0], copy.at[1], at[2]],
    }
}

/// The square of `a`'s distance from `eye`.
fn apart(a: [f64; 3], eye: Vec3) -> f64 {
    let eye = [f64::from(eye.x), f64::from(eye.y), f64::from(eye.z)];
    (0..3).map(|k| (a[k] - eye[k]).powi(2)).sum()
}

/// **The pools the lights cast on the ground** within [`POOL_REACH`] of
/// `eye`, as the mark pool's glows.
#[must_use]
#[allow(clippy::cast_possible_truncation)]
pub fn pools(lights: &[Light], eye: Vec3) -> Vec<GroundGlow> {
    if !part("pools") {
        return Vec::new();
    }
    lights
        .iter()
        .filter(|l| apart(l.ground, eye) < POOL_REACH * POOL_REACH)
        .map(|l| GroundGlow {
            centre: Vec3::new(l.ground[0] as f32, l.ground[1] as f32, l.ground[2] as f32),
            size: POOL_SIZE,
            colour: POOL_COLOUR,
            rim_heights: None,
        })
        .collect()
}

/// **The lamps lighting what stands under them**: the `most` lit lamps
/// nearest `eye` within [`LIGHT_CHOICE`], each faded over the last
/// [`LIGHT_FADE`] of the distance to the first lamp left out (or to the
/// choice's edge), so the handful changes without a lamp popping. The pool's
/// colour at `gain`.
#[must_use]
#[allow(clippy::cast_possible_truncation)]
pub fn chosen_lights(lights: &[Light], eye: Vec3, most: usize, gain: f32) -> Vec<LampLight> {
    let reach = LIGHT_CHOICE * LIGHT_CHOICE;
    let mut near: Vec<(f64, &Light)> = lights
        .iter()
        .map(|l| (apart(l.lens, eye), l))
        .filter(|(d, _)| *d < reach)
        .collect();
    near.sort_by(|a, b| a.0.total_cmp(&b.0));
    let cut = near.get(most).map_or(LIGHT_CHOICE, |(d, _)| d.sqrt());
    let colour = POOL_COLOUR.map(|c| f32::from(c) / 255.0 * gain);
    near.iter()
        .take(most)
        .map(|(d, l)| LampLight {
            lens: l.lens,
            colour,
            reach: LIGHT_REACH,
            fade: ((cut - d.sqrt()) / (LIGHT_FADE * cut)).clamp(0.0, 1.0) as f32,
        })
        .filter(|lamp| lamp.fade > 0.0)
        .collect()
}

/// [`chosen_lights`] for the passes, at the environment's gain; none where
/// [`PARTS_LEVER`] keeps only the pools or the halos.
#[must_use]
pub fn lamp_lights(lights: &[Light], eye: Vec3) -> Vec<LampLight> {
    if !part("lights") {
        return Vec::new();
    }
    chosen_lights(lights, eye, crate::hardware::lamp_light::MOST, gain())
}

/// **The lenses' halos** within [`HALO_REACH`] of `eye`, drawn with
/// [`LENS_SIDES`] sides; and their faint wide glows within [`GLOW_REACH`],
/// drawn round: `(lenses, glows)`.
#[must_use]
#[allow(clippy::cast_possible_truncation)]
pub fn halos(lights: &[Light], eye: Vec3) -> (Vec<Halo>, Vec<Halo>) {
    let (mut lenses, mut glows) = (Vec::new(), Vec::new());
    if !part("halos") {
        return (lenses, glows);
    }
    let halo = |at: Vec3, (reach, colour, alpha, least_pixels): (f32, [u8; 3], f32, f32)| Halo {
        shape: Shape::Point { at },
        reach,
        colour,
        alpha,
        least_pixels,
    };
    for l in lights {
        let d = apart(l.lens, eye);
        if d >= HALO_REACH * HALO_REACH {
            continue;
        }
        let at = Vec3::new(l.lens[0] as f32, l.lens[1] as f32, l.lens[2] as f32);
        if d < GLOW_REACH * GLOW_REACH {
            glows.push(halo(at, GLOW));
        }
        lenses.push(halo(at, HALO));
    }
    (lenses, glows)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// **A standing lamp is lit; a knocked one goes out**, half of them
    /// after a flicker that starts lit and never outlasts its span.
    #[test]
    fn a_knocked_lamp_goes_out_some_after_a_flicker() {
        let mut flickering = 0;
        for index in 0..400 {
            assert!(lit(index, None));
            assert!(lit(index, Some(-0.1)), "not yet knocked at this frame");
            let span = flicker(index);
            // A flickering lamp is seen lit as it is knocked; another goes
            // out then and there.
            assert_eq!(lit(index, Some(0.0)), span > 0.0, "{index}");
            assert!(span == 0.0 || (FLICKER_SECONDS[0]..=FLICKER_SECONDS[1]).contains(&span));
            for k in 0..40 {
                let t = FLICKER_SECONDS[1] + 0.01 + f64::from(k) * 0.5;
                assert!(!lit(index, Some(t)), "{index} lit at {t} s");
            }
            if span > 0.0 {
                flickering += 1;
                // Off for some of the flicker, on for some after the knock.
                let steps: Vec<bool> = (1..)
                    .map(|k| f64::from(k) * FLICKER_STEP + 0.001)
                    .take_while(|t| *t < span)
                    .map(|t| lit(index, Some(t)))
                    .collect();
                assert!(steps.len() >= 4, "{index}: {span} s");
            } else {
                assert!(
                    !lit(index, Some(FLICKER_STEP * 0.5)),
                    "{index} goes at once"
                );
            }
        }
        // About half flicker.
        assert!((150..250).contains(&flickering), "{flickering} of 400");
    }

    /// **The lamps lighting are the nearest the eye**, no more than asked,
    /// and fade to nothing toward the first left out, so the handful
    /// changes without a lamp popping.
    #[test]
    fn the_nearest_lamps_light_faded_at_the_edge() {
        let lamp = |x: f64| Light {
            lens: [x, 850.0, 0.0],
            ground: [x, 0.0, 0.0],
        };
        // Every 10 m along a street, the eye at its start, given far first.
        let street: Vec<Light> = (0..40).rev().map(|k| lamp(f64::from(k) * 1000.0)).collect();
        let eye = Vec3::new(0.0, 850.0, 0.0);
        let chosen = chosen_lights(&street, eye, 16, 1.0);
        assert_eq!(chosen.len(), 16);
        let xs: Vec<f64> = chosen.iter().map(|l| l.lens[0]).collect();
        assert!(xs.windows(2).all(|w| w[0] < w[1]), "nearest first: {xs:?}");
        assert_eq!(chosen[0].fade, 1.0);
        assert!(chosen.windows(2).all(|w| w[0].fade >= w[1].fade));
        // The first left out stands at 160 m: the last in, at 150, gives
        // a fifth.
        assert!(chosen.last().unwrap().fade < 0.35);
        // Fewer than the handful: faded toward the choice's edge instead.
        let two = chosen_lights(&street[38..], eye, 16, 1.0);
        assert_eq!(two.len(), 2);
        assert!(two.iter().all(|l| l.fade == 1.0));
        // None past the choice; the gain scales the pool's colour.
        assert!(chosen_lights(&[lamp(LIGHT_CHOICE + 1.0)], eye, 16, 1.0).is_empty());
        let half = chosen_lights(&street[38..], eye, 16, 0.5);
        assert!((half[0].colour[0] - f32::from(POOL_COLOUR[0]) / 510.0).abs() < 1e-6);
    }

    /// **The lever's words.**
    #[test]
    fn the_lever_lights_at_night_by_default() {
        assert_eq!(Mode::of(None), Mode::Night);
        assert_eq!(Mode::of(Some("off")), Mode::Off);
        assert_eq!(Mode::of(Some(" Day")), Mode::Always);
        assert!(Mode::Night.lit(true) && !Mode::Night.lit(false));
        assert!(Mode::Always.lit(false) && !Mode::Off.lit(true));
    }
}
