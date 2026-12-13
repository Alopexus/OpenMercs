//! **The lattice masts' red beacons, blinking at night** (layer 3 of
//! `docs/PLAN_CITY_UPLIFT.md`; the owner, 2026-10-28: a mast carries "a
//! blinking red beacon at night").
//!
//! Each mast on a roof (`mercs_dressing::roofs::RoofKind::Mast`) has two:
//! one at the top of its whip and one at mid-height on a leg, where
//! `build_roof_props.py` puts its `beacon` cylinders. Under a night's
//! authored light (as the street lamps are lit, `street_light::Mode`, so
//! `MERCS_STREET_LIGHTS=day` shows them by day for a review), each blinks as
//! an aviation obstruction light does, [`ON`] seconds in every [`PERIOD`],
//! the masts out of step with each other by the copy. A toppled mast's
//! beacons are out. Drawn as halos, a small bright lens and a faint wide
//! glow, seen out to [`REACH`] and never smaller than a few pixels, so a
//! mast past the roof props' reach still shows its light in the dark.

use super::{Built, Dressing, STEPS_PER_SECOND, URBAN, axes, mix, unit};
use mercs_render::halo::{Halo, Shape};
use mercs_render::math::Vec3;

/// The beacons in the mast's model, archive units (`build_roof_props.py`'s
/// `mast`: the whip's top, 24.5 m + 3.2 m up; a leg's at mid-height, 12.7 m
/// up, 1.05 m out on each side, Blender's `+y` the archive's `-z`).
pub const BEACONS: [[f64; 3]; 2] = [[0.0, 2_770.0, 0.0], [105.0, 1_270.0, -105.0]];

/// A blink's cycle and the share of it lit, seconds.
pub const PERIOD: f64 = 2.0;
pub const ON: f64 = 0.5;

/// How far a beacon is drawn: 4 km.
pub const REACH: f64 = 400_000.0;

/// The lens and the glow: reach, colour, alpha, least pixels.
pub const LENS: (f32, [u8; 3], f32, f32) = (40.0, [255, 40, 24], 0.95, 2.0);
pub const GLOW: (f32, [u8; 3], f32, f32) = (260.0, [255, 30, 16], 0.25, 4.0);

/// The name a mast's prop carries in the roof package.
const MAST: &str = "mast";

/// **`MERCS_ROOF_BEACONS=steady|off`**: `steady` lights every beacon all
/// the time (a still for a review sees them all), `off` none; else they
/// blink.
pub const LEVER: &str = "MERCS_ROOF_BEACONS";

/// How the beacons show ([`LEVER`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Show {
    Blinking,
    Steady,
    Off,
}

/// What [`LEVER`] says, read once.
#[must_use]
pub fn chosen() -> Show {
    static CHOSEN: std::sync::OnceLock<Show> = std::sync::OnceLock::new();
    *CHOSEN.get_or_init(|| {
        match std::env::var(LEVER)
            .unwrap_or_default()
            .trim()
            .to_ascii_lowercase()
            .as_str()
        {
            "steady" => Show::Steady,
            "off" => Show::Off,
            _ => Show::Blinking,
        }
    })
}

/// **Whether mast copy `index` is lit** `seconds` into the flight: on for
/// [`ON`] of every [`PERIOD`], its phase by the copy.
#[must_use]
pub fn blinking(index: u32, seconds: f64) -> bool {
    let phase = unit(mix(u64::from(index) ^ 0x6265_6163)) * PERIOD;
    (seconds + phase).rem_euclid(PERIOD) < ON
}

impl Dressing {
    /// **The beacons lit** at the presented tick (`tick` without one): none
    /// unless the street lamps' mode lights them on a map whose light is
    /// `night`'s; none on a mast a foot or a shot has broken.
    #[must_use]
    pub fn beacons(
        &self,
        mode: super::street_light::Mode,
        night: bool,
        tick: i32,
    ) -> Vec<[f64; 3]> {
        let show = chosen();
        if !mode.lit(night) || show == Show::Off {
            return Vec::new();
        }
        let Some(built) = self.built() else {
            return Vec::new();
        };
        let now = self.presented.get().unwrap_or(f64::from(tick));
        let seconds = now / STEPS_PER_SECOND;
        let breakage = self.breakage.borrow();
        let mut out = Vec::new();
        for &index in self.masts_of(&built) {
            let lit = show == Show::Steady || blinking(index, seconds);
            if breakage.broken.contains_key(&index) || !lit {
                continue;
            }
            let copy = &built.copies[index as usize];
            let s = f64::from(copy.turn[2]);
            let columns = axes(copy).map(|v| v.map(|v| v * s));
            for beacon in BEACONS {
                out.push(std::array::from_fn(|axis| {
                    copy.at[axis] + (0..3).map(|k| columns[k][axis] * beacon[k]).sum::<f64>()
                }));
            }
        }
        out
    }

    /// The masts among the copies: found once.
    fn masts_of(&self, built: &Built) -> &[u32] {
        self.masts.get_or_init(|| {
            let masts: Vec<u32> = built
                .cells
                .iter()
                .filter(|cell| cell.layer == URBAN)
                .flat_map(|cell| cell.copies.clone())
                .filter(|&index| {
                    built.props[built.copies[index as usize].prop as usize].name == MAST
                })
                .collect();
            let places: Vec<String> = masts
                .iter()
                .map(|&i| {
                    let at = built.copies[i as usize].at;
                    format!(
                        "({:.0}, {:.0}, {:.0}) m",
                        at[0] / 100.0,
                        at[1] / 100.0,
                        at[2] / 100.0
                    )
                })
                .collect();
            println!(
                "roof beacons: {} masts, two beacons each, at {} ({LEVER}=steady|off)",
                masts.len(),
                places.join(", ")
            );
            masts
        })
    }
}

/// **The beacons' halos** within [`REACH`] of `eye`: the lenses, then the
/// glows.
#[must_use]
#[allow(clippy::cast_possible_truncation)]
pub fn halos(beacons: &[[f64; 3]], eye: Vec3) -> (Vec<Halo>, Vec<Halo>) {
    let eye = [f64::from(eye.x), f64::from(eye.y), f64::from(eye.z)];
    let halo = |at: Vec3, (reach, colour, alpha, least_pixels): (f32, [u8; 3], f32, f32)| Halo {
        shape: Shape::Point { at },
        reach,
        colour,
        alpha,
        least_pixels,
    };
    let (mut lenses, mut glows) = (Vec::new(), Vec::new());
    for b in beacons {
        let d: f64 = (0..3).map(|k| (b[k] - eye[k]).powi(2)).sum();
        if d >= REACH * REACH {
            continue;
        }
        let at = Vec3::new(b[0] as f32, b[1] as f32, b[2] as f32);
        lenses.push(halo(at, LENS));
        glows.push(halo(at, GLOW));
    }
    // Once, the first time any is lit: how many, how many in reach, and
    // the eye, for a review that cannot find them.
    static SAID: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    if !beacons.is_empty() && !SAID.swap(true, std::sync::atomic::Ordering::Relaxed) {
        println!(
            "roof beacons: {} lit, {} within {:.0} m of the eye at ({:.0}, {:.0}, {:.0}) m",
            beacons.len(),
            lenses.len(),
            REACH / 100.0,
            eye[0] / 100.0,
            eye[1] / 100.0,
            eye[2] / 100.0
        );
    }
    (lenses, glows)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// **A beacon blinks**: lit a quarter of the time, the masts out of
    /// step, each on for one stretch of [`ON`] in every [`PERIOD`].
    #[test]
    fn a_beacon_is_lit_a_quarter_of_the_time_out_of_step() {
        let steps = 2_000;
        let mut phases = std::collections::BTreeSet::new();
        for index in 0..20 {
            let lit: Vec<bool> = (0..steps)
                .map(|k| blinking(index, f64::from(k) * PERIOD / f64::from(steps)))
                .collect();
            let share = lit.iter().filter(|&&l| l).count() as f64 / f64::from(steps);
            assert!((share - ON / PERIOD).abs() < 0.01, "{index}: {share}");
            // One stretch lit in the cycle (the ends may join round it).
            let edges = lit.windows(2).filter(|w| w[0] != w[1]).count();
            assert!(edges <= 2, "{index}: {edges} edges");
            phases.insert(lit.iter().position(|&l| l).unwrap_or(0) / 100);
        }
        assert!(phases.len() > 5, "the masts in step: {phases:?}");
    }

    /// **The beacons sit on the model's**: the whip's top over the mid one.
    #[test]
    fn the_whips_beacon_is_over_the_legs() {
        assert!(BEACONS[0][1] > BEACONS[1][1]);
        assert!(BEACONS[0][1] > 2_700.0 && BEACONS[0][1] < 2_800.0);
    }
}
