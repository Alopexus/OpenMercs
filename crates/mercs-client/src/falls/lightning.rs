//! **Lightning on the rain maps** (Enhanced, W7; the owner's Q64:
//! "Absolutely. bright light and illuminated scene and cockpit, loud crack
//! sound and all. Lets do it right.").
//!
//! No record carries lightning (`docs/reverse-engineering/weather.md`), so
//! this is the modern pass's expression of the rain the `WOL` records
//! author, an Enhanced departure (ADR 0047 decision 24). Under the modern
//! falls, on a mission whose weather table row rains (`wol1`, `wol2`,
//! `wol4`), strokes come at intervals, each one to three pulses of light
//! at least 0.35 s apart, and each lights four things together:
//!
//! - **the sky's clouds**, through `ModernSky::flash`, which already lit
//!   them for the review lever's storm ([`Weather::sky_flash`]);
//! - **the scene**: the mission's ambient light lifted towards a cool
//!   white for the flash's length ([`lit`]), which every world pass, the
//!   remade Mechs, the ground and the dressing take from the scene light;
//! - **the cockpit**: the interior takes the same scene light, so its
//!   faces flash with the world;
//! - **the air**: the world's fog colour is drawn towards a cool white
//!   ([`fogged`]), so the rain's haze lights up as the clouds do.
//!
//! **No more than about three flashes a second** ([`LEAST_GAP`]): one to
//! three pulses a stroke, at least 0.35 s apart.
//!
//! **Deterministic, and never in the simulation.** A stroke is a function
//! of the mission's tick and the scene's seed: windows of
//! [`WINDOW_SECONDS`], a stroke in about three of five at a time drawn in
//! its window. A replay's checkpoints are untouched, and it sees the same
//! strokes. The flashes have a comfort switch, an Options row (the owner's
//! Q11, W8), which `MERCS_LIGHTNING=off` overrides ([`wanted`]): it turns
//! the flashes off and leaves the rain and the thunder.
//! `MERCS_LIGHTNING_AT=<seconds>` adds a stroke at a chosen time, for a
//! review.
//!
//! **The thunder.** The archives carry no thunder sound (W7's census, in
//! the reverse-engineering document); the owner supplied three (Q9, W8).
//! Each stroke's clap comes due after its sound's travel from the stroke's
//! distance and is handed to [`thunder`], which logs it; the weather keeps
//! it for `falls::thunder` to play, the one of the three the stroke names
//! ([`Stroke::variant`]), from the stroke's bearing ([`Stroke::bearing`]).
//!
//! [`Weather::sky_flash`]: super::Weather::sky_flash
use mercs_render::scene_light::SceneLight;

/// The comfort switch: `off` for no lightning.
pub const LEVER: &str = "MERCS_LIGHTNING";
/// A review lever: a stroke at this many seconds into the mission.
pub const AT_LEVER: &str = "MERCS_LIGHTNING_AT";
/// How long a window is: at most one stroke in each.
pub const WINDOW_SECONDS: f32 = 12.0;
/// The share of windows that hold a stroke.
const STROKE_SHARE: f32 = 0.6;
/// **The least time between two pulses, seconds**: no more than about three
/// flashes a second, the guidance for full-field flashing a photosensitive
/// viewer can bear (a real stroke flickers faster). A headset's flash fills
/// the view.
pub const LEAST_GAP: f32 = 0.35;
/// How long a flash's light lasts after its last pulse, seconds.
const PULSE_SECONDS: f32 = 0.45;
/// How fast a pulse dies away, per second.
const PULSE_DECAY: f32 = 14.0;
/// **What a flash at full adds to the scene's ambient light**: a cool
/// white. Measured on `wol1scn1` at a pulse's peak: the Catapult half as
/// bright again (52 to 83 in display levels), the cockpit interior four
/// tenths (30 to 42), the sky near white (109 to 252).
pub const FLASH_AMBIENT: [f32; 3] = [0.5, 0.55, 0.7];
/// The speed of sound, metres a second, for the thunder's delay.
const SOUND_SPEED: f32 = 343.0;
/// The ticks in a second.
const TICKS: f32 = 181.0;

/// **Whether the flashes are wanted**: the Options row (on by default,
/// saved in `graphics.json`), unless `MERCS_LIGHTNING` is set, which
/// decides (`off`, `0`, `none` or `false` for none). The rain and the
/// thunder do not ask.
#[must_use]
pub fn wanted() -> bool {
    crate::graphics_settings::lightning_flashes()
}

/// One stroke: when it starts, its pulses (each an offset in seconds and a
/// strength), how far off it struck, from where, and which of the thunder
/// sounds its clap is.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Stroke {
    pub start: f32,
    pub pulses: [(f32, f32); 3],
    pub count: usize,
    /// Metres from the pilot.
    pub distance: f32,
    /// **Where it struck**, degrees on the heading convention the sounds'
    /// pan reads (`atan2(x, z)` in the simulation's axes), drawn from the
    /// scene's seed: the thunder is heard from there.
    pub bearing: f32,
    /// **Which thunder** its clap plays, `0..3`, drawn from the scene's seed
    /// (never the simulation's random stream).
    pub variant: usize,
}

impl Stroke {
    /// The light this stroke gives at a time, `0..=1`.
    #[must_use]
    pub fn light(&self, seconds: f32) -> f32 {
        let age = seconds - self.start;
        let last = self.pulses[self.count - 1].0;
        if age < 0.0 || age > last + PULSE_SECONDS {
            return 0.0;
        }
        self.pulses[..self.count]
            .iter()
            .filter(|(at, _)| age >= *at)
            .map(|(at, strength)| strength * (-(age - at) * PULSE_DECAY).exp())
            .fold(0.0, f32::max)
    }

    /// When the thunder arrives, seconds into the mission.
    #[must_use]
    pub fn thunder_at(&self) -> f32 {
        self.start + self.distance / SOUND_SPEED
    }
}

/// A clap of thunder come due: its stroke and how loud it should be.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Clap {
    pub tick: u32,
    pub stroke: Stroke,
    /// `0..=1`: louder the nearer the stroke.
    pub loudness: f32,
}

/// **A rain map's strokes.**
#[derive(Debug, Clone, PartialEq)]
pub struct Storm {
    seed: u32,
    /// The review lever's stroke, seconds.
    at: Option<f32>,
}

impl Storm {
    #[must_use]
    pub fn new(seed: u32) -> Self {
        Self {
            seed,
            at: std::env::var(AT_LEVER)
                .ok()
                .and_then(|v| v.trim().parse::<f32>().ok())
                .filter(|v| v.is_finite() && *v >= 0.0),
        }
    }

    /// A number in `0..1` for a window's `k`th draw.
    fn unit(&self, window: u32, k: u32) -> f32 {
        let mut h = self.seed ^ window.wrapping_mul(0x9e37_79b9) ^ k.wrapping_mul(0xc2b2_ae35);
        h ^= h >> 16;
        h = h.wrapping_mul(0x7feb_352d);
        h ^= h >> 15;
        h = h.wrapping_mul(0x846c_a68b);
        h ^= h >> 16;
        (h >> 8) as f32 / (1u32 << 24) as f32
    }

    /// **The stroke a window holds**, if any. The first window holds none,
    /// so a mission opens without one.
    #[must_use]
    pub fn stroke_in(&self, window: u32) -> Option<Stroke> {
        if window == 0 || self.unit(window, 0) >= STROKE_SHARE {
            return None;
        }
        Some(self.stroke_at(
            window as f32 * WINDOW_SECONDS + self.unit(window, 1) * (WINDOW_SECONDS - 1.0),
            window,
        ))
    }

    /// A stroke starting at `start`, its pulses and distance drawn from
    /// `key`.
    fn stroke_at(&self, start: f32, key: u32) -> Stroke {
        let count = 1 + (self.unit(key, 2) * 3.0) as usize;
        let count = count.min(3);
        let mut pulses = [(0.0, 0.0); 3];
        let mut at = 0.0;
        for (p, pulse) in pulses.iter_mut().enumerate().take(count) {
            let strength = if p == 0 {
                1.0
            } else {
                0.5 + 0.5 * self.unit(key, 10 + p as u32)
            };
            *pulse = (at, strength);
            at += LEAST_GAP + 0.25 * self.unit(key, 20 + p as u32);
        }
        Stroke {
            start,
            pulses,
            count,
            distance: 600.0 + 5_400.0 * self.unit(key, 3),
            bearing: 360.0 * self.unit(key, 4),
            variant: ((self.unit(key, 5) * 3.0) as usize).min(2),
        }
    }

    /// Every stroke whose light or thunder can touch `seconds`: this
    /// window's, the two before (a thunder comes up to 18 s late), and the
    /// review lever's.
    fn strokes_near(&self, seconds: f32) -> impl Iterator<Item = Stroke> + '_ {
        let window = (seconds / WINDOW_SECONDS).floor().max(0.0) as u32;
        (window.saturating_sub(2)..=window)
            .filter_map(|w| self.stroke_in(w))
            .chain(self.at.map(|at| self.stroke_at(at, u32::MAX)))
    }

    /// **The flash at a tick**, `0..=1`.
    #[must_use]
    pub fn flash(&self, tick: u32) -> f32 {
        let seconds = tick as f32 / TICKS;
        self.strokes_near(seconds)
            .map(|s| s.light(seconds))
            .fold(0.0, f32::max)
    }

    /// The claps that come due at exactly this tick.
    pub fn claps_due(&self, tick: u32) -> Vec<Clap> {
        let seconds = tick as f32 / TICKS;
        self.strokes_near(seconds)
            .filter(|s| (s.thunder_at() * TICKS).floor() as u32 == tick)
            .map(|stroke| Clap {
                tick,
                stroke,
                loudness: (1.0 - (stroke.distance - 600.0) / 6_000.0).clamp(0.2, 1.0),
            })
            .collect()
    }

    /// The strokes of the first `seconds`, for the log and the review.
    #[must_use]
    pub fn strokes_until(&self, seconds: f32) -> Vec<Stroke> {
        let last = (seconds / WINDOW_SECONDS).ceil() as u32;
        let mut strokes: Vec<Stroke> = (0..=last)
            .filter_map(|w| self.stroke_in(w))
            .chain(self.at.map(|at| self.stroke_at(at, u32::MAX)))
            .filter(|s| s.start <= seconds)
            .collect();
        strokes.sort_by(|a, b| a.start.total_cmp(&b.start));
        strokes
    }

    /// One line for the log.
    #[must_use]
    pub fn describe(&self) -> String {
        let strokes = self.strokes_until(300.0);
        format!(
            "lightning: {} strokes in the first five minutes, the first at {:.1} s ({}); flashes {} (the Options row, or {LEVER}=off), {AT_LEVER}=<seconds> for one more",
            strokes.len(),
            strokes.first().map_or(-1.0, |s| s.start),
            strokes
                .iter()
                .take(6)
                .map(|s| format!("{:.1}", s.start))
                .collect::<Vec<_>>()
                .join(", "),
            if wanted() { "on" } else { "off" },
        )
    }
}

/// **The scene's light under a flash**: the ambient lifted towards
/// [`FLASH_AMBIENT`] by the flash, the authored lights as they are (the
/// shadows keep their direction and strength).
#[must_use]
pub fn lit(light: SceneLight, flash: f32) -> SceneLight {
    if flash <= 0.0 {
        return light;
    }
    let mut lit = light;
    for (channel, lift) in lit.ambient.iter_mut().zip(FLASH_AMBIENT) {
        *channel += lift * flash.clamp(0.0, 1.0);
    }
    lit
}

/// **What a flash at full draws the fog's colour towards**, and how far.
pub const FLASH_FOG: ([u8; 3], f32) = ([232, 238, 255], 0.55);

/// **The world's fog under a flash**: its colour drawn towards
/// [`FLASH_FOG`], its distance as authored.
#[must_use]
pub fn fogged(fog: Option<(f32, [u8; 3])>, flash: f32) -> Option<(f32, [u8; 3])> {
    let share = FLASH_FOG.1 * flash.clamp(0.0, 1.0);
    fog.map(|(distance, colour)| {
        (
            distance,
            std::array::from_fn(|k| {
                let c = f32::from(colour[k]);
                (c + (f32::from(FLASH_FOG.0[k]) - c) * share).round() as u8
            }),
        )
    })
}

/// **The thunder hook**: a clap that comes due is written to the log; the
/// weather keeps it for `falls::thunder`, which plays the owner's sound the
/// stroke names (W8).
pub fn thunder(clap: &Clap) {
    println!(
        "thunder: a clap due at tick {} from a stroke {:.0} m off at {:.1} s, bearing {:.0}, loudness {:.2}, thunder{}",
        clap.tick,
        clap.stroke.distance,
        clap.stroke.start,
        clap.stroke.bearing,
        clap.loudness,
        clap.stroke.variant + 1
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    /// **The strokes are the scene's**: the same seed gives the same
    /// strokes, another seed others; the first window holds none; about
    /// three windows in five hold one.
    #[test]
    fn the_strokes_are_a_function_of_the_scene_and_the_time() {
        let storm = Storm { seed: 42, at: None };
        assert_eq!(storm.stroke_in(0), None);
        assert_eq!(
            storm.strokes_until(600.0),
            Storm { seed: 42, at: None }.strokes_until(600.0)
        );
        assert_ne!(
            storm.strokes_until(600.0),
            Storm { seed: 43, at: None }.strokes_until(600.0)
        );
        let held = (1..1_001).filter(|w| storm.stroke_in(*w).is_some()).count();
        assert!((500..700).contains(&held), "{held} of 1000");
    }

    /// **A flash is bright and short**: full at a stroke's first pulse,
    /// gone within two seconds, and nothing between strokes.
    #[test]
    fn a_flash_is_full_at_its_first_pulse_and_gone_within_two_seconds() {
        let storm = Storm { seed: 7, at: None };
        let stroke = storm.strokes_until(600.0)[0];
        let tick = (stroke.start * TICKS).ceil() as u32;
        assert!(storm.flash(tick) > 0.9, "{}", storm.flash(tick));
        let after = ((stroke.start + 2.0) * TICKS) as u32;
        assert_eq!(storm.flash(after), 0.0);
        assert_eq!(storm.flash(0), 0.0);
    }

    /// **No more than about three flashes a second**: every stroke's pulses
    /// stand at least [`LEAST_GAP`] apart, one to three of them.
    #[test]
    fn the_pulses_stand_apart() {
        let storm = Storm { seed: 3, at: None };
        for stroke in storm.strokes_until(3_000.0) {
            assert!((1..=3).contains(&stroke.count));
            for pair in stroke.pulses[..stroke.count].windows(2) {
                assert!(pair[1].0 - pair[0].0 >= LEAST_GAP - 1e-6, "{stroke:?}");
            }
        }
        assert_eq!(fogged(Some((5.0, [100; 3])), 0.0), Some((5.0, [100; 3])));
        assert_eq!(fogged(None, 1.0), None);
        let lit = fogged(Some((5.0, [100; 3])), 1.0).unwrap().1;
        assert!(lit[2] > 180 && lit[0] > 170, "{lit:?}");
    }

    /// **Each stroke names one of the three thunders and a bearing**, from
    /// the scene's seed: the same scene the same, every thunder used, the
    /// bearings round the compass.
    #[test]
    fn each_stroke_names_a_thunder_and_a_bearing() {
        let storm = Storm { seed: 11, at: None };
        let strokes = storm.strokes_until(3_000.0);
        assert_eq!(strokes, Storm { seed: 11, at: None }.strokes_until(3_000.0));
        for variant in 0..3 {
            assert!(
                strokes.iter().any(|s| s.variant == variant),
                "thunder{}",
                variant + 1
            );
        }
        assert!(
            strokes
                .iter()
                .all(|s| s.variant < 3 && (0.0..360.0).contains(&s.bearing))
        );
        assert!(strokes.iter().any(|s| s.bearing < 90.0));
        assert!(strokes.iter().any(|s| s.bearing > 270.0));
    }

    /// The review lever's stroke flashes where it is asked for.
    #[test]
    fn a_stroke_asked_for_flashes_at_its_time() {
        let storm = Storm {
            seed: 7,
            at: Some(2.0),
        };
        assert!(storm.flash(362) > 0.9);
    }

    /// **Each stroke's thunder comes due once**, after its distance's
    /// travel at the speed of sound.
    #[test]
    fn each_stroke_s_thunder_comes_due_once_after_its_travel() {
        let storm = Storm { seed: 9, at: None };
        let strokes = storm.strokes_until(120.0);
        let claps: Vec<Clap> = (0..(140 * 181)).flat_map(|t| storm.claps_due(t)).collect();
        for stroke in &strokes {
            let due: Vec<&Clap> = claps.iter().filter(|c| c.stroke == *stroke).collect();
            assert_eq!(due.len(), 1, "{stroke:?}");
            let late = due[0].tick as f32 / TICKS - stroke.start;
            assert!((late - stroke.distance / SOUND_SPEED).abs() < 0.01);
        }
    }

    /// A flash lifts the ambient alone, and none leaves the light as it
    /// was.
    #[test]
    fn a_flash_lifts_the_ambient_alone() {
        let light = SceneLight::default();
        assert_eq!(lit(light, 0.0), light);
        let flashed = lit(light, 1.0);
        assert_eq!(flashed.lights, light.lights);
        assert!((flashed.ambient[2] - (light.ambient[2] + FLASH_AMBIENT[2])).abs() < 1e-6);
    }
}
