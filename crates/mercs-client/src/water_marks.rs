//! **What disturbs the water's surface** (ADR 0218, the owner's ask of
//! 2026-11-23: "water that visibly responds to the mass of a mech splashing
//! down into it or wading through it (ripples and movement)"): the marks the
//! water's shader sums (`hardware/water.wgsl`, [`WaterMark`]).
//!
//! - **A footfall in the water** leaves a ring of waves spreading from the
//!   foot, larger and longer lived the heavier the Mech and the faster its
//!   gait.
//! - **A Mech wading** sheds a ring from where it stands every few metres
//!   of its way, each spreading as fast as water of that depth carries a
//!   wave (the square root of g times the depth: 3.8 m/s in 1.5 m, 6.3 in
//!   4 m), so a walking Mech pushes a broad wake and a running one trails
//!   a narrow one, as a hull does; white water lingers along its way; and
//!   the water round its legs is churned, with foam.
//! - **A splash** (a shot's, a landing's, a fall's: `wading::Splashed`)
//!   leaves rings by its size; a Mech's by its tons and how fast it came
//!   down, with two more behind the first as the water closes over it.
//!
//! Every mark is made from what the client already holds and stamped with
//! the simulation's tick, so a replay draws the same water. Presentation
//! only: nothing here reaches the simulation, and a Mech moves and heats in
//! the water as it did.
//!
//! `MERCS_WATER_MARKS=off` leaves the water as it was, answering nothing (they
//! are drawn unless it says so: the owner's pick of 2026-11-24). `MERCS_WATER_MARKS_TUNE=<name>=<number>,...` scales
//! what a row of candidates varies: `height` (every wave's), `length` (the
//! wavelengths and the churn's radius), `life`, `wake` (the wake rings'
//! height), `foam`, `churn` (the churn's height), `mass` (how much a Mech's
//! tons count: 0 makes every Mech a 60-tonner), `splash` (a Mech's entry:
//! its crown, column and mist, `wading.rs`; 0 the splash before), `spray`
//! (the spray round a wading Mech by its tons; 0 the spray before), `trail`
//! (the foam a wading Mech leaves behind it, and an entry's patch).
//!
//! `MERCS_WATER_MARKS_STRESS=<n>` (an instrument for timing the shader)
//! hands every view `n` rings round its eye in place of the flight's own,
//! each begun again as it ends, so a run's every frame pays for `n`.

use crate::mech_gait::Walker;
use mercs_render::device::{WATER_MARKS, WaterMark, WaterMarkKind};
use std::collections::HashMap;

/// `MERCS_WATER_MARKS=off`: the water answers nothing, as before ADR 0218.
pub const LEVER: &str = "MERCS_WATER_MARKS";
/// The candidates' scales: see the module's head.
pub const TUNE_LEVER: &str = "MERCS_WATER_MARKS_TUNE";
/// `MERCS_WATER_MARKS_TRACE=1`: print, once a second of the mission, the
/// Mechs seen in the water, the rings and churns kept and each splash.
pub const TRACE_LEVER: &str = "MERCS_WATER_MARKS_TRACE";
/// The timing instrument: that many rings round every view's eye.
pub const STRESS_LEVER: &str = "MERCS_WATER_MARKS_STRESS";

/// The simulation's ticks a second.
const TICKS: f32 = 181.0;
/// Marks farther than this from the eye are not handed on: 140 m, past the
/// edge of the window they are stamped into (`hardware/water.rs`).
const REACH: f64 = 14_000.0;
/// The most marks kept: the oldest go first.
const KEPT: usize = 256;
/// A wading Mech sheds a wake ring every this many metres of its way, and
/// no more than [`WAKE_A_SECOND`] a second.
const WAKE_SPACING: f64 = 2.2;
const WAKE_A_SECOND: f64 = 4.0;
/// Under this speed a Mech in the water only stirs it: 3 km/h.
const MOVING: f64 = 0.83;
/// A run's speed, for the churn's and the wake's pace: 60 km/h.
const RUN: f64 = 16.7;

/// The candidates' scales, each 1 unless [`TUNE_LEVER`] says otherwise.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tune {
    pub height: f32,
    pub length: f32,
    pub life: f32,
    pub wake: f32,
    pub foam: f32,
    pub churn: f32,
    pub mass: f32,
    pub splash: f32,
    pub spray: f32,
    pub trail: f32,
}

impl Default for Tune {
    fn default() -> Self {
        Self {
            height: 1.0,
            length: 1.0,
            life: 1.0,
            wake: 1.0,
            foam: 1.0,
            churn: 1.0,
            mass: 1.0,
            splash: 1.0,
            spray: 1.0,
            trail: 1.0,
        }
    }
}

impl Tune {
    /// From [`TUNE_LEVER`]'s word; a name it does not know or a number it
    /// cannot read is said and left at 1.
    #[must_use]
    pub fn parse(word: Option<&str>) -> Self {
        let mut tune = Self::default();
        for entry in word
            .unwrap_or_default()
            .split(',')
            .map(str::trim)
            .filter(|entry| !entry.is_empty())
        {
            let read = entry.split_once('=').and_then(|(name, number)| {
                let number = number.trim().parse::<f32>().ok()?;
                (number.is_finite() && number >= 0.0).then_some((name.trim(), number))
            });
            let slot = match read {
                Some(("height", _)) => &mut tune.height,
                Some(("length", _)) => &mut tune.length,
                Some(("life", _)) => &mut tune.life,
                Some(("wake", _)) => &mut tune.wake,
                Some(("foam", _)) => &mut tune.foam,
                Some(("churn", _)) => &mut tune.churn,
                Some(("mass", _)) => &mut tune.mass,
                Some(("splash", _)) => &mut tune.splash,
                Some(("spray", _)) => &mut tune.spray,
                Some(("trail", _)) => &mut tune.trail,
                _ => {
                    println!("water marks: {TUNE_LEVER}: {entry:?} is not understood");
                    continue;
                }
            };
            if let Some((_, number)) = read {
                *slot = number;
            }
        }
        tune
    }
}

/// The run's scales, read once.
pub fn tune() -> Tune {
    static TUNE: std::sync::OnceLock<Tune> = std::sync::OnceLock::new();
    *TUNE.get_or_init(|| Tune::parse(std::env::var(TUNE_LEVER).ok().as_deref()))
}

/// How much foam the marks lay, for the water's block.
#[must_use]
pub fn foam() -> f32 {
    tune().foam
}

/// **How heavy a Mech is, for the water**: 0 at 20 tons to 1 at 100, and
/// under [`Tune::mass`] 0 every Mech's is a 60-tonner's.
#[must_use]
pub fn mass(tons: f32, tune: &Tune) -> f32 {
    let share = ((tons - 20.0) / 80.0).clamp(0.0, 1.0);
    0.5 + (share - 0.5) * tune.mass
}

/// One Mech in the water this step.
#[derive(Debug, Clone, PartialEq)]
pub struct Wader {
    pub who: Walker,
    /// Where it stands, world `x` and `z`.
    pub at: [f64; 2],
    /// Whether its feet are deep enough to wade (`wading::WADING_DEPTH`).
    pub wading: bool,
    /// The water's depth over its feet, metres.
    pub depth: f32,
    /// How much it steams as it cools (`atmospherics::steam_share`), 0 to
    /// 1: the water round its legs seethes with it.
    pub steam: f32,
    pub tons: f32,
    /// How much of a run its gait is, 0 to 1.
    pub run: f32,
    /// Its speed over the ground, metres a second.
    pub speed: f64,
    /// Where its feet came down in the water since the last step.
    pub footfalls: Vec<[f64; 2]>,
}

/// One ring kept: where, when, and its waves (metres, seconds).
#[derive(Debug, Clone, Copy, PartialEq)]
struct Ring {
    at: [f64; 2],
    tick: i32,
    height: f32,
    length: f32,
    speed: f32,
    life: f32,
}

/// A patch of foam kept: where, when, how much it covers at first, the
/// radius it spreads to (metres) and its life (seconds).
#[derive(Debug, Clone, Copy, PartialEq)]
struct Patch {
    at: [f64; 2],
    tick: i32,
    cover: f32,
    radius: f32,
    life: f32,
}

/// The water stirred round a Mech, as last seen.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Churn {
    at: [f64; 2],
    height: f32,
    radius: f32,
    foam: f32,
}

/// **The marks of a flight.**
#[derive(Debug, Default)]
pub struct WaterMarks {
    on: bool,
    /// [`STRESS_LEVER`]'s rings, none unless it asks.
    stress: usize,
    /// [`TRACE_LEVER`]: say what is kept, once a second.
    trace: bool,
    rings: std::collections::VecDeque<Ring>,
    patches: std::collections::VecDeque<Patch>,
    churns: Vec<Churn>,
    /// Where each wading Mech last shed a wake ring, and when.
    shed: HashMap<Walker, ([f64; 2], i32)>,
}

impl WaterMarks {
    /// As [`LEVER`] says; on unless it says `off`.
    #[must_use]
    pub fn from_env() -> Self {
        let on = !std::env::var(LEVER).is_ok_and(|word| matches!(word.trim(), "off" | "0"));
        if on {
            println!(
                "water marks: the water answers what disturbs it ({LEVER}=off leaves it as it was; {TUNE_LEVER}: {:?})",
                tune()
            );
        }
        let stress = std::env::var(STRESS_LEVER)
            .ok()
            .and_then(|word| word.trim().parse::<usize>().ok())
            .filter(|_| on)
            .unwrap_or(0);
        if stress > 0 {
            println!(
                "water marks: {stress} rings round every view's eye in place of the flight's ({STRESS_LEVER})"
            );
        }
        Self {
            on,
            stress,
            trace: std::env::var(TRACE_LEVER).is_ok_and(|word| word.trim() == "1"),
            ..Self::default()
        }
    }

    /// Marks that answer, for a test.
    #[cfg(test)]
    fn answering() -> Self {
        Self {
            on: true,
            ..Self::default()
        }
    }

    #[must_use]
    pub fn on(&self) -> bool {
        self.on
    }

    fn push(&mut self, ring: Ring) {
        if self.rings.len() >= KEPT {
            self.rings.pop_front();
        }
        self.rings.push_back(ring);
    }

    fn foam(&mut self, patch: Patch) {
        if patch.cover <= 0.0 {
            return;
        }
        if self.patches.len() >= KEPT {
            self.patches.pop_front();
        }
        self.patches.push_back(patch);
    }

    /// **The step's Mechs in the water**: a ring at each footfall, a wake
    /// ring from each that has gone far enough since its last, and the
    /// churn round each.
    pub fn observe(&mut self, waders: &[Wader], tick: i32) {
        if !self.on {
            return;
        }
        let tune = tune();
        if self.trace && tick % 181 == 0 {
            println!(
                "water marks: tick {tick}: {} Mechs in the water ({} wading, {} footfalls this step), {} rings and {} churns kept",
                waders.len(),
                waders.iter().filter(|w| w.wading).count(),
                waders.iter().map(|w| w.footfalls.len()).sum::<usize>(),
                self.rings.len(),
                self.churns.len()
            );
        }
        self.churns.clear();
        self.shed
            .retain(|who, _| waders.iter().any(|w| w.who == *who && w.wading));
        for wader in waders {
            let m = mass(wader.tons, &tune);
            let run = wader.run.clamp(0.0, 1.0);
            for at in &wader.footfalls {
                self.push(Ring {
                    at: *at,
                    tick,
                    height: (0.05 + 0.10 * m) * (1.0 + 0.5 * run) * tune.height,
                    length: (1.0 + 0.9 * m) * tune.length,
                    speed: 2.6 + 0.8 * m,
                    life: (2.6 + 1.6 * m) * tune.life,
                });
            }
            if !wader.wading {
                continue;
            }
            #[allow(clippy::cast_possible_truncation)]
            let pace = (wader.speed / RUN).clamp(0.0, 1.0) as f32;
            let moving = wader.speed >= MOVING;
            self.churns.push(Churn {
                at: wader.at,
                height: (0.03 + 0.05 * m)
                    * (0.45 + 0.55 * pace)
                    * (1.0 + 2.5 * wader.steam)
                    * tune.churn,
                radius: (2.5 + 3.0 * m) * (1.0 + 0.35 * pace) * tune.length,
                foam: if moving { 0.3 + 0.45 * pace } else { 0.12 } + 0.45 * wader.steam,
            });
            if !moving {
                self.shed.remove(&wader.who);
                continue;
            }
            let spacing = WAKE_SPACING.max(wader.speed / WAKE_A_SECOND) * 100.0;
            let due = self.shed.get(&wader.who).is_none_or(|(last, _)| {
                (wader.at[0] - last[0]).hypot(wader.at[1] - last[1]) >= spacing
            });
            if due {
                self.shed.insert(wader.who, (wader.at, tick));
                #[allow(clippy::cast_possible_truncation)]
                let speed = (9.81 * wader.depth.clamp(0.5, 4.5)).sqrt();
                self.push(Ring {
                    at: wader.at,
                    tick,
                    height: (0.04 + 0.09 * m) * (0.5 + 0.5 * pace) * tune.wake * tune.height,
                    length: (1.4 + 1.2 * m) * tune.length,
                    speed,
                    life: (3.5 + 2.0 * m) * tune.life,
                });
                // And the white water it leaves behind it, which lingers.
                self.foam(Patch {
                    at: wader.at,
                    tick,
                    cover: (0.45 + 0.4 * pace) * tune.trail * tune.foam.min(1.0),
                    radius: (1.8 + 2.6 * m) * (1.0 + 0.3 * pace) * tune.length,
                    life: (3.0 + 3.5 * m) * tune.life,
                });
            }
        }
    }

    /// **A splash's rings** (`wading::Splashed`): a shot's by its splash's
    /// width; a Mech's by its tons and how fast it came down, two more
    /// behind the first as the water closes over where it went in.
    pub fn splash(&mut self, splash: &crate::wading::Splashed) {
        if !self.on {
            return;
        }
        let tune = tune();
        if self.trace {
            println!("water marks: a splash: {splash:?}");
        }
        let at = [splash.at[0], splash.at[2]];
        match splash.by {
            // A footfall's burst: its ring is the footfall's own.
            crate::wading::Thrower::Foot => {}
            crate::wading::Thrower::Shot => {
                let size = (splash.width / 900.0).clamp(0.1, 1.5);
                self.push(Ring {
                    at,
                    tick: splash.tick,
                    height: (0.05 + 0.2 * size) * tune.height,
                    length: (0.8 + 2.0 * size) * tune.length,
                    speed: 3.0 + 1.5 * size,
                    life: (2.5 + 3.5 * size) * tune.life,
                });
            }
            crate::wading::Thrower::Mech { tons, speed } => {
                let m = mass(tons, &tune);
                // By how fast it came down: half at a step off a bank, all
                // of it at 12 m/s, and more to 1.6 at 19.
                let hard = (speed / 12.0).clamp(0.5, 1.6);
                // The foam where it went in: wide, and long in going.
                self.foam(Patch {
                    at,
                    tick: splash.tick,
                    cover: 0.95 * tune.trail * tune.foam.min(1.0),
                    radius: (5.0 + 7.0 * m) * hard.sqrt() * tune.length,
                    life: (6.0 + 6.0 * m) * tune.life,
                });
                for (after, share) in [(0.0, 1.0), (0.55, 0.6), (1.2, 0.35)] {
                    #[allow(clippy::cast_possible_truncation)]
                    self.push(Ring {
                        at,
                        tick: splash.tick + (after * TICKS) as i32,
                        height: (0.14 + 0.3 * m) * hard * share * tune.height,
                        length: (2.0 + 2.4 * m) * (0.8 + 0.2 * hard) * tune.length,
                        speed: 4.0 + 1.5 * m,
                        life: (5.0 + 4.0 * m) * tune.life,
                    });
                }
            }
        }
    }

    /// **The marks a view's water answers**, about `eye`, at `tick`: the
    /// churns, then the rings still spreading, the nearest the eye first,
    /// [`WATER_MARKS`] at most.
    #[must_use]
    pub fn about(&self, eye: [f64; 3], tick: i32) -> Vec<WaterMark> {
        if !self.on {
            return Vec::new();
        }
        let off = |at: [f64; 2]| [at[0] - eye[0], at[1] - eye[2]];
        let near = |at: [f64; 2]| {
            let d = off(at);
            d[0].hypot(d[1])
        };
        #[allow(clippy::cast_precision_loss)]
        let seconds = tick as f32 / TICKS;
        if self.stress > 0 {
            return stress(self.stress, seconds);
        }
        #[allow(clippy::cast_possible_truncation)]
        let mut marks: Vec<WaterMark> = self
            .churns
            .iter()
            .filter(|churn| near(churn.at) < REACH)
            .map(|churn| WaterMark {
                at: off(churn.at).map(|v| v as f32),
                age: seconds,
                height: churn.height,
                length: churn.radius,
                speed: churn.foam,
                life: 0.0,
                kind: WaterMarkKind::Churn,
            })
            .collect();
        #[allow(clippy::cast_precision_loss)]
        let mut rings: Vec<(f64, WaterMark)> = self
            .rings
            .iter()
            .filter_map(|ring| {
                let age = (tick - ring.tick) as f32 / TICKS;
                let distance = near(ring.at);
                #[allow(clippy::cast_possible_truncation)]
                (age > 0.0 && age < ring.life && distance < REACH).then(|| {
                    (
                        distance,
                        WaterMark {
                            at: off(ring.at).map(|v| v as f32),
                            age,
                            height: ring.height,
                            length: ring.length,
                            speed: ring.speed,
                            life: ring.life,
                            kind: WaterMarkKind::Ring,
                        },
                    )
                })
            })
            .collect();
        #[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)]
        rings.extend(self.patches.iter().filter_map(|patch| {
            let age = (tick - patch.tick) as f32 / TICKS;
            let distance = near(patch.at);
            (age > 0.0 && age < patch.life && distance < REACH).then(|| {
                (
                    distance,
                    WaterMark {
                        at: off(patch.at).map(|v| v as f32),
                        age,
                        height: patch.cover,
                        length: patch.radius,
                        speed: 0.0,
                        life: patch.life,
                        kind: WaterMarkKind::Foam,
                    },
                )
            })
        }));
        rings.sort_by(|a, b| a.0.total_cmp(&b.0));
        marks.extend(rings.into_iter().map(|(_, mark)| mark));
        marks.truncate(WATER_MARKS);
        marks
    }
}

/// [`STRESS_LEVER`]'s rings: `count` on a spiral from 4 m to 60 m round the
/// eye, a Mech's splash each, begun again every 5 s at its own phase.
fn stress(count: usize, seconds: f32) -> Vec<WaterMark> {
    #[allow(clippy::cast_precision_loss)]
    (0..count.min(WATER_MARKS))
        .map(|i| {
            let turn = i as f32 * 2.399_963;
            let out = (4.0 + 56.0 * i as f32 / WATER_MARKS as f32) * 100.0;
            WaterMark {
                at: [out * turn.cos(), out * turn.sin()],
                age: (seconds + i as f32 * 0.37) % 5.0,
                height: 0.2,
                length: 2.5,
                speed: 4.0,
                life: 5.0,
                kind: WaterMarkKind::Ring,
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wader(tons: f32, at: [f64; 2], speed: f64, footfalls: Vec<[f64; 2]>) -> Wader {
        Wader {
            who: Walker::Player,
            at,
            wading: true,
            depth: 2.0,
            steam: 0.0,
            tons,
            run: 0.0,
            speed,
            footfalls,
        }
    }

    #[test]
    fn the_tune_reads_its_names_and_leaves_the_rest() {
        let tune = Tune::parse(Some("height=2, foam=0 ,wake=0.5,nonsense=3,life=x"));
        assert_eq!(tune.height, 2.0);
        assert_eq!(tune.foam, 0.0);
        assert_eq!(tune.wake, 0.5);
        assert_eq!(tune.life, 1.0);
        assert_eq!(Tune::parse(None), Tune::default());
    }

    #[test]
    fn off_it_keeps_and_hands_out_nothing() {
        let mut marks = WaterMarks::default();
        marks.observe(&[wader(100.0, [0.0, 0.0], 10.0, vec![[0.0, 0.0]])], 10);
        assert!(marks.about([0.0; 3], 100).is_empty());
    }

    /// **Mass reads**: an Atlas's footfall is higher, longer and longer
    /// lived than a Jenner's.
    #[test]
    fn a_heavier_mechs_footfall_is_a_larger_ring() {
        let ring = |tons: f32| {
            let mut marks = WaterMarks::answering();
            let mut w = wader(tons, [0.0, 0.0], 0.0, vec![[100.0, 200.0]]);
            w.wading = false;
            marks.observe(&[w], 0);
            let seen = marks.about([0.0; 3], 181);
            assert_eq!(seen.len(), 1, "a footfall alone leaves one ring");
            seen[0]
        };
        let (light, heavy) = (ring(35.0), ring(100.0));
        assert_eq!(light.kind, WaterMarkKind::Ring);
        assert_eq!(light.at, [100.0, 200.0]);
        assert!((light.age - 1.0).abs() < 1e-6);
        assert!(heavy.height > 1.5 * light.height, "{heavy:?} {light:?}");
        assert!(heavy.length > 1.3 * light.length);
        assert!(heavy.life > light.life);
    }

    /// **A wake**: a Mech wading 60 m sheds rings along its way, one every
    /// few metres and no more than four a second; standing, none.
    #[test]
    fn a_wading_mech_sheds_a_wake_and_a_standing_one_does_not() {
        let mut marks = WaterMarks::answering();
        // 15 m/s for four seconds, a step a tick.
        for tick in 0..724 {
            let x = f64::from(tick) / 181.0 * 1_500.0;
            marks.observe(&[wader(60.0, [x, 0.0], 15.0, Vec::new())], tick);
        }
        let rings = marks.rings.len();
        assert!((14..=17).contains(&rings), "{rings} rings in 4 s at 15 m/s");
        // Each spreads as 2 m of water carries a wave.
        assert!((marks.rings[0].speed - 4.43).abs() < 0.01);
        // The churn is the Mech's, where it is now.
        assert_eq!(marks.churns.len(), 1);
        let view = marks.about([0.0; 3], 724);
        assert_eq!(view[0].kind, WaterMarkKind::Churn);
        // A patch of foam is shed with every ring: its white wake.
        assert_eq!(marks.patches.len(), rings);
        assert!(view.iter().any(|mark| mark.kind == WaterMarkKind::Foam));
        let mut still = WaterMarks::answering();
        for tick in 0..724 {
            still.observe(&[wader(60.0, [0.0, 0.0], 0.0, Vec::new())], tick);
        }
        assert!(still.rings.is_empty());
        assert_eq!(still.churns.len(), 1);
        assert!(still.churns[0].foam < marks.churns[0].foam);
    }

    /// **A Mech's splash by its mass and its fall**: three rings, the
    /// later ones weaker; the Atlas's higher than the Jenner's, and a
    /// harder fall's higher than a step's.
    #[test]
    fn a_mechs_splash_is_by_its_tons_and_its_fall() {
        let first = |tons: f32, speed: f32| {
            let mut marks = WaterMarks::answering();
            marks.splash(&crate::wading::Splashed {
                at: [0.0, 0.0, 0.0],
                width: 900.0,
                tick: 0,
                by: crate::wading::Thrower::Mech { tons, speed },
            });
            assert_eq!(marks.rings.len(), 3);
            assert!(marks.rings[1].tick > 0 && marks.rings[2].tick > marks.rings[1].tick);
            assert!(marks.rings[1].height < marks.rings[0].height);
            // The later rings have not begun at the first's first second;
            // the patch of foam where it went in is there from the first.
            let rings_at = |tick: i32| {
                marks
                    .about([0.0; 3], tick)
                    .iter()
                    .filter(|mark| mark.kind == WaterMarkKind::Ring)
                    .count()
            };
            assert_eq!(rings_at(90), 1);
            assert_eq!(rings_at(300), 3);
            assert_eq!(marks.patches.len(), 1);
            marks.rings[0]
        };
        let (jenner, atlas) = (first(35.0, 12.0), first(100.0, 12.0));
        assert!(atlas.height > 1.8 * jenner.height, "{atlas:?} {jenner:?}");
        assert!(atlas.length > jenner.length && atlas.life > jenner.life);
        assert!(first(100.0, 18.0).height > atlas.height);
        assert!(first(100.0, 3.0).height < atlas.height);
    }

    /// **The view's marks**: the nearest the eye, no more than the shader
    /// holds, none past the reach or its life.
    #[test]
    fn a_view_takes_the_nearest_marks_and_no_more_than_the_shader_holds() {
        let mut marks = WaterMarks::answering();
        for k in 0..100 {
            marks.splash(&crate::wading::Splashed {
                at: [f64::from(k) * 1_000.0, 0.0, 0.0],
                width: 450.0,
                tick: 0,
                by: crate::wading::Thrower::Shot,
            });
        }
        let view = marks.about([0.0; 3], 181);
        assert_eq!(view.len(), 14, "100 rings 10 m apart, 140 m of reach");
        let mut more = WaterMarks::answering();
        for k in 0..300 {
            more.splash(&crate::wading::Splashed {
                at: [f64::from(k) * 25.0, 0.0, 0.0],
                width: 450.0,
                tick: 0,
                by: crate::wading::Thrower::Shot,
            });
        }
        let view = more.about([0.0; 3], 181);
        assert_eq!(view.len(), WATER_MARKS);
        assert!(view.windows(2).all(|pair| pair[0].at[0] <= pair[1].at[0]));
        // Past its life a ring is gone.
        assert!(more.about([0.0; 3], 181 * 60).is_empty());
    }
}
