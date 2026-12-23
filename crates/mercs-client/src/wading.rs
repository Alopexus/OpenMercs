//! **A Mech wading** (item 11; the owner's answer of 2026-10-26: "Heat bar
//! cue + splashes"): where a Mech walks through recipe 7's river or lake,
//! spray churns up round its feet, and each footstep in the water is
//! heard as a splash. Presentation only: nothing here reaches the
//! simulation, whose own part is the water's cooling
//! (`mercs_sim::water_cooling`).
//!
//! - **The spray**: a plume of [`PlumeKind::Spray`] at the water's surface
//!   over the Mech's feet, while it is at least [`WADING_DEPTH`] in and
//!   moving at [`MOVING_KPH`] or more; its droplets thrown higher the
//!   faster it wades (`hardware/plumes.wgsl`).
//! - **The sound**: the owner's [`STEP_FILE`] for the footsteps (his
//!   swap of 2026-10-29, "specifically for mech footsteps in water applying
//!   the same depth rules as before"), his [`FILE`] still for a shot's, a
//!   landing's and a fall's splash, both in the bundle's sounds
//!   (`assets/sounds`; his words, 2026-10-26: "Whole play on entry, then
//!   reduce the volume for wading and start playback 0.2 seconds after the
//!   starting position for wading at any depth greater than two meters,
//!   scaling up to that ... shift the playback speed a bit in accordance
//!   with the mech's movement speed, and the pitch can play +/- 8% ... fade
//!   it out sooner on playbacks"). A Mech's first footstep in the water
//!   plays it whole; each footstep after, while its feet stay
//!   [`WADING_DEPTH`] in, plays [`WADE_LENGTH`] of it at [`WADE_GAIN`],
//!   from [`WADE_START`] in at 2 m or deeper and proportionally sooner when
//!   shallower, faded out over its last [`WADE_FADE`], its tempo by the
//!   Mech's speed ([`TEMPO`], the pitch kept) and its pitch ±[`PITCH`] a
//!   step. Where his file cannot be read, the project's placeholder
//!   [`FALLBACK`] plays the same way (seeded noise; its maker is recorded
//!   in `assets/sounds/README.md`).

use mercs_render::device::{Plume, PlumeKind};
use mercs_sim::movement::Vector3;

use crate::dressing::fall_sound::FallSound;

/// The owner's splash, in the bundle's sounds: a shot's, a landing's and a
/// fall's into the water, and the footsteps' where [`STEP_FILE`] cannot be
/// read.
pub const FILE: &str = "water_splash.ogg";
/// The owner's footstep in water (2026-10-29): a Mech's every step in it,
/// by the same rules as the splash's were.
pub const STEP_FILE: &str = "water_step.ogg";
/// The project's placeholder, where his cannot be read.
pub const FALLBACK: &str = "wade.wav";
/// **The footsteps' level** over what the rules below give (the owner,
/// 2026-10-29: "the sound of the mech stepping in the water can probably
/// be at about half it's current volume and perhaps a bit more muffled
/// from the cockpit"): half, the entry's whole play and each step's cut
/// alike. The splashes keep theirs.
pub const STEP_VOLUME: f32 = 0.5;
/// **Heard from the cockpit**, a footstep in water is muffled: a low-pass
/// at this cutoff (the shell's `muffle`, run twice), Hz; less than the
/// takeoff heard through the roof (700 Hz). `MERCS_WADE_MUFFLE=<Hz>` sets
/// it, `off` (or `0`) plays them clear. **2500 Hz since 2026-10-30** (the
/// owner: 1200 "a bit too muffled"; of previews at 1200, 1800, 2500, 3500
/// and clear, "3-2500hz.wav gets my choice").
pub const COCKPIT_MUFFLE_HZ: f32 = 2_500.0;
pub const MUFFLE_LEVER: &str = "MERCS_WADE_MUFFLE";

/// The cutoff [`MUFFLE_LEVER`] asks for, [`COCKPIT_MUFFLE_HZ`] unset;
/// `None` for `off` or `0`.
#[must_use]
pub fn cockpit_muffle_hz(word: Option<&str>) -> Option<f32> {
    let word = word.map(str::trim).unwrap_or_default();
    if word.eq_ignore_ascii_case("off") {
        return None;
    }
    match word.parse::<f32>() {
        Ok(0.0) => None,
        Ok(hz) if hz.is_finite() && hz > 0.0 => Some(hz),
        _ => Some(COCKPIT_MUFFLE_HZ),
    }
}

/// `samples` at `rate` through the low-pass at `hz`.
#[must_use]
pub fn muffled(samples: &[i16], rate: u32, hz: f32) -> std::sync::Arc<[i16]> {
    let mut wide: Vec<f32> = samples.iter().map(|s| f32::from(*s)).collect();
    crate::shell_sound::muffle(&mut wide, 1, rate, hz);
    #[allow(clippy::cast_possible_truncation)]
    wide.iter()
        .map(|s| s.clamp(-32_768.0, 32_767.0) as i16)
        .collect()
}
/// A wading step's cut: up to 1.2 s of the sound, faded over its last
/// 0.4 s, at 55% of the entry's level.
pub const WADE_LENGTH: f64 = 1.2;
pub const WADE_FADE: f64 = 0.4;
pub const WADE_GAIN: f32 = 0.55;
/// How far into the sound a wading step starts at 2 m or deeper: 0.2 s.
pub const WADE_START: f64 = 0.2;
/// The tempo from a walk to a run (pitch kept), in steps of
/// [`TEMPO_STEP`].
pub const TEMPO: [f64; 2] = [0.85, 1.25];
pub const TEMPO_STEP: f64 = 0.05;
/// The start's steps: [`WADE_START`] in five.
const START_STEPS: f64 = 4.0;
/// Each play's pitch, either way: 8%.
pub const PITCH: f64 = 0.08;
/// The feet must be this far under the water to wade: 30 cm.
pub const WADING_DEPTH: f32 = 30.0;
/// Spray needs this much speed: 3 km/h.
pub const MOVING_KPH: f32 = 3.0;
/// The spray's spread round the feet and its height, world units: 5 m
/// across, thrown 1.2 m at a walk and up to 4 m at a run (60 km/h and
/// more).
const SPRAY_WIDTH: f32 = 500.0;
const SPRAY_LOW: f32 = 120.0;
const SPRAY_HIGH: f32 = 400.0;
const RUN_KPH: f32 = 60.0;
/// A Mech standing in the water only stirs it: low spray, 4.5 m across.
const STIR_WIDTH: f32 = 450.0;
const STIR_HEIGHT: f32 = 30.0;
/// How long a splash is kept for its draw: 2.5 s, past its longest droplet.
const BURST_TICKS: i32 = 453;

/// **`MERCS_WADE_SPRAY`**: how a wading Mech's spray is drawn (ADR 0253; the
/// owner, 2026-12-07: "bursts when a foot lands and when a Mech lands in
/// water, not a constant plume"). `bursts` (unset): no constant plume, the
/// foot's burst at each footfall in the water and the landing's; `wake`:
/// the same and a low wake at the shins while the Mech moves at speed;
/// `plume`: the constant plume as it was drawn before, a standing Mech's
/// stir and all.
pub const SPRAY_LEVER: &str = "MERCS_WADE_SPRAY";
/// `MERCS_WADE_SPRAY_TRACE=1`: print, once a second of the mission, the
/// plumes this frame's spray made and the foot bursts thrown so far.
pub const SPRAY_TRACE: &str = "MERCS_WADE_SPRAY_TRACE";

/// What [`SPRAY_LEVER`] says.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SprayMode {
    Bursts,
    Wake,
    Plume,
}

impl SprayMode {
    /// From the lever's word: `bursts` (and unset), `wake`, `plume` (or
    /// `constant`). An unknown word is `None`.
    #[must_use]
    pub fn parse(word: Option<&str>) -> Option<Self> {
        match word.map(str::trim).unwrap_or_default() {
            "" => Some(Self::Bursts),
            w if w.eq_ignore_ascii_case("bursts") => Some(Self::Bursts),
            w if w.eq_ignore_ascii_case("wake") => Some(Self::Wake),
            w if w.eq_ignore_ascii_case("plume") || w.eq_ignore_ascii_case("constant") => {
                Some(Self::Plume)
            }
            _ => None,
        }
    }
}

/// The lever's mode, read once and said once.
#[must_use]
pub fn spray_mode() -> SprayMode {
    static MODE: std::sync::OnceLock<SprayMode> = std::sync::OnceLock::new();
    *MODE.get_or_init(|| {
        let word = std::env::var(SPRAY_LEVER).ok();
        let mode = SprayMode::parse(word.as_deref()).unwrap_or_else(|| {
            println!("wading: {SPRAY_LEVER}={word:?} is not understood; bursts");
            SprayMode::Bursts
        });
        println!(
            "wading: spray {mode:?} ({SPRAY_LEVER}=bursts|wake|plume: bursts at each footfall and landing; with a low wake at speed; the constant plume as before)"
        );
        mode
    })
}

/// A wake begins at this speed, km/h, and is whole at [`WAKE_FULL_KPH`].
const WAKE_KPH: f32 = 12.0;
const WAKE_FULL_KPH: f32 = 30.0;
/// The wake's width against the plume's, and its height at full.
const WAKE_WIDTH: f32 = 0.6;
const WAKE_HEIGHT: f32 = 0.3;
/// How much wider and higher a walking Mech's foot burst is thrown under
/// `bursts` and `wake` (1.5 and 2.2 times; none at a run).
const WALK_LIFT: (f32, f32) = (0.5, 1.2);
/// The foot bursts thrown so far, for [`SPRAY_TRACE`].
static FOOT_BURSTS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
/// The footsteps in water so far, and the foot bursts [`Wading::throw_unplanted`]
/// threw for them (the rest came from planted footholds).
static STEPS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
static UNPLANTED: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// **The constant plume's width and height for a Mech at `kph`** under
/// `mode`, or none. `feet`: it walks on feet that throw bursts of their
/// own (a vehicle does not, and keeps the wake where `bursts` takes the
/// plume away). `Plume` is the plume as it was drawn: a standing Mech's
/// stir under [`MOVING_KPH`], then the spray by speed.
#[must_use]
pub fn constant_spray(mode: SprayMode, kph: f32, feet: bool) -> Option<(f32, f32)> {
    let moving = |kph: f32| {
        let pace = (kph / RUN_KPH).min(1.0);
        (SPRAY_WIDTH, SPRAY_LOW + (SPRAY_HIGH - SPRAY_LOW) * pace)
    };
    match mode {
        SprayMode::Plume => Some(if kph < MOVING_KPH {
            (STIR_WIDTH, STIR_HEIGHT)
        } else {
            moving(kph)
        }),
        SprayMode::Bursts if feet => None,
        SprayMode::Bursts | SprayMode::Wake => {
            if kph < WAKE_KPH {
                return None;
            }
            let share = ((kph - WAKE_KPH) / (WAKE_FULL_KPH - WAKE_KPH)).clamp(0.0, 1.0);
            let (width, height) = moving(kph);
            Some((width * WAKE_WIDTH, height * WAKE_HEIGHT * share))
        }
    }
}
/// A shot's splash is heard by its hit: 0.45 s of the sound, faded over
/// its last 0.15 s.
pub const HIT_LENGTH: f64 = 0.45;
pub const HIT_FADE: f64 = 0.15;
/// A Mech this far over the ground under it is in the air: 1.5 m.
const AIRBORNE: f32 = 150.0;
/// A jump's landing in the water and a Mech falling into it: their
/// splashes' width and height, world units.
const LANDING: (f32, f32) = (900.0, 450.0);
const FALLING: (f32, f32) = (800.0, 650.0);

/// **A shot's splash by its weapon** (the owner, 2026-10-26: "Splash by
/// weapon, lasers too"): its width and height, world units, and its sound's
/// pitch and level. A machine gun's round the smallest; the lasers and the
/// flamer more; the autocannons, the PPCs and the gauss rifles more again;
/// the missiles more; the torpedo and the Arrow IV the most. The weapon's
/// type as item 10's breakage reads it (`dressing::breakage::Weapon`).
#[must_use]
pub fn shot_splash(weapon_type: i32, falls: bool) -> (f32, f32, f64, f32) {
    match weapon_type {
        5 if falls => (150.0, 250.0, 1.35, 0.35),
        2 => (180.0, 300.0, 1.3, 0.4),
        0 | 1 | 8 => (240.0, 420.0, 1.2, 0.5),
        5..=7 => (320.0, 650.0, 1.05, 0.6),
        3 | 4 => (450.0, 900.0, 0.92, 0.75),
        9 | 10 => (700.0, 1_400.0, 0.8, 0.9),
        _ => (150.0, 250.0, 1.35, 0.3),
    }
}

/// What the client keeps for wading: the sound and its wading cuts made so
/// far, the footsteps in water since they were last heard, and who was in
/// the water at their last footstep.
#[derive(Default)]
pub struct Wading {
    sound: Option<FallSound>,
    /// The footsteps' own ([`STEP_FILE`]); the splash where it is unread.
    step_sound: Option<FallSound>,
    steps: Vec<Step>,
    wet: std::collections::HashMap<usize, bool>,
    cuts: std::cell::RefCell<Cuts>,
    /// The splashes thrown and not yet spent, and the ones not yet heard.
    bursts: Vec<Burst>,
    heard: Vec<Heard>,
    /// The splashes thrown since [`Wading::take_fresh`] last took them
    /// (the water's marks, ADR 0218).
    fresh: Vec<Burst>,
    /// Who was in the air, and who was down, at the last step; and how
    /// fast each was coming down when last in the air, metres a second.
    airborne: std::collections::HashMap<usize, bool>,
    sinking: std::collections::HashMap<usize, f32>,
    down: std::collections::HashMap<usize, bool>,
    /// Which foot threw a walker's last burst of its own (see
    /// [`Wading::throw_unplanted`]).
    side: std::collections::HashMap<usize, bool>,
    hit: std::cell::OnceCell<std::sync::Arc<[i16]>>,
}

/// A splash thrown once: where on the water, how wide and how high, and the
/// tick it was thrown on.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Burst {
    at: [f64; 3],
    width: f32,
    height: f32,
    tick: i32,
    by: Thrower,
    /// How long it is kept for its draw, ticks.
    lasts: i32,
}

/// A heavy body's entry is kept this long, past its surge: 12 s.
const PLUNGE_TICKS: i32 = 2_172;

/// **A Mech's entry as its crown is thrown** (ADR 0218): how far across
/// it falls back and how high it is thrown, world units, by the Mech's
/// tons (`mass`, 0 at 20 tons to 1 at 100) and how fast it came down
/// (metres a second): 10 m across and 5 m high for a light Mech stepping
/// in, 30 m across and 26 m high for an Atlas dropped from 20 m.
#[must_use]
pub fn plunge_size(mass: f32, speed: f32, scale: f32) -> (f32, f32) {
    let hard = (speed / 12.0).clamp(0.5, 1.6);
    (
        (1_000.0 + 1_400.0 * mass) * hard.sqrt() * scale.sqrt(),
        (500.0 + 1_100.0 * mass) * hard * scale,
    )
}

/// **What threw a splash** (the water's marks, ADR 0218): a shot, or a
/// Mech of `tons` coming down at `speed` metres a second (a landing; a
/// fall's is taken as [`FALL_SPEED`]).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Thrower {
    Shot,
    Mech {
        tons: f32,
        speed: f32,
    },
    /// A wading Mech's footfall in the water (its ring is the footfall's).
    Foot,
}

/// A Mech going down in the water (a topple's crash, a wreck) strikes it
/// at about this speed, metres a second.
pub const FALL_SPEED: f32 = 7.0;

/// **A splash as the water's marks take it** ([`Wading::take_fresh`]):
/// where on the water, how wide its spray, when, and what threw it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Splashed {
    pub at: [f64; 3],
    pub width: f32,
    pub tick: i32,
    pub by: Thrower,
}

/// A splash to hear: where, at what pitch and level, and whether the
/// sound plays whole or only its hit.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Heard {
    at: Vector3,
    pitch: f64,
    gain: f32,
    whole: bool,
}

/// **What a step threw into the water** ([`thrown`]), for
/// [`Wading::take`].
#[derive(Debug, Default)]
pub struct Thrown {
    bursts: Vec<Burst>,
    heard: Vec<Heard>,
    airborne: Vec<(usize, bool)>,
    down: Vec<(usize, bool)>,
    /// Each Mech in the air and how fast it is coming down, metres a second.
    sinking: Vec<(usize, f32)>,
}

/// The wading cuts made so far, by their start's and their tempo's steps.
type Cuts = std::collections::HashMap<(i64, i64), std::sync::Arc<[i16]>>;

/// A walker's weight and gait for its foot bursts: its mass for the water
/// (0 to 1), its run share and its speed, km/h.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Feet {
    pub mass: f32,
    pub run: f32,
    pub kph: f32,
}

/// How far to a foot's side of the Mech's root a burst of an unplanted walk
/// is thrown: 1 m.
const FOOT_SIDE: f32 = 100.0;

/// One footstep in the water.
#[derive(Debug, Clone, Copy)]
struct Step {
    who: usize,
    /// Whether a foot burst has been thrown for it (or none is owed).
    burst: bool,
    at: Vector3,
    depth: f32,
    kph: f32,
    entry: bool,
    seed: u32,
}

impl Wading {
    /// The sound from the bundle, said once in the log; none where it
    /// cannot be read.
    #[must_use]
    pub fn load() -> Self {
        let root = crate::bundled::SOUNDS.root();
        let mut sound = None;
        for file in [FILE, FALLBACK] {
            let path = root.join(file);
            match FallSound::load_from(&path) {
                Ok(loaded) => {
                    println!(
                        "wading: splashes sound {} ({:.2} s)",
                        path.display(),
                        loaded.sound.seconds()
                    );
                    sound = Some(loaded);
                    break;
                }
                Err(reason) => println!("wading: {file} unread ({reason})"),
            }
        }
        let path = root.join(STEP_FILE);
        let step_sound = match FallSound::load_from(&path) {
            Ok(loaded) => {
                println!(
                    "wading: footsteps in water sound {} ({:.2} s); splashes {FILE}",
                    path.display(),
                    loaded.sound.seconds()
                );
                Some(loaded)
            }
            Err(reason) => {
                println!("wading: {STEP_FILE} unread ({reason}); footsteps sound the splash");
                None
            }
        };
        Self {
            sound,
            step_sound,
            ..Self::default()
        }
    }

    /// **A footstep by actor `who` at `at`**, its feet `depth` under the
    /// water (or out of it), moving at `kph`; `seed` varies its pitch. The
    /// first in the water since one out of it is an entry.
    pub fn step(&mut self, who: usize, at: Vector3, depth: Option<f32>, kph: f32, seed: u32) {
        let wading = depth.is_some_and(|d| d >= WADING_DEPTH);
        let was = self.wet.insert(who, wading).unwrap_or(false);
        if let Some(depth) = depth.filter(|_| wading) {
            STEPS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            self.steps.push(Step {
                who,
                burst: false,
                at,
                depth,
                kph,
                entry: !was,
                seed,
            });
        }
    }

    /// **A splash thrown by a review** (`--probe river-review`): at `at`
    /// on the water, `width` and `height`, on `tick`.
    pub fn throw(&mut self, at: [f64; 3], width: f32, height: f32, tick: i32) {
        let burst = Burst {
            at,
            width,
            height,
            tick,
            by: Thrower::Shot,
            lasts: BURST_TICKS,
        };
        self.bursts.push(burst);
        self.fresh.push(burst);
    }

    /// **A wading Mech's footfall in the water** (ADR 0218): a burst at the
    /// foot, by its tons and its gait.
    pub fn throw_foot(&mut self, at: [f64; 3], mass: f32, run: f32, tick: i32) {
        FOOT_BURSTS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        self.bursts.push(Burst {
            at,
            width: (220.0 + 380.0 * mass) * (1.0 + 0.4 * run),
            height: (180.0 + 420.0 * mass) * (1.0 + 0.6 * run),
            tick,
            by: Thrower::Foot,
            lasts: BURST_TICKS,
        });
    }

    /// **A footfall's burst under `bursts` and `wake`**: [`Self::throw_foot`]'s
    /// size, by the Mech's speed too (0.7 of it at a stand to 1.3 at 60 km/h)
    /// and by `scale` (the marks' `spray` lever).
    pub fn throw_foot_tuned(&mut self, at: [f64; 3], feet: Feet, scale: f32, tick: i32) {
        let pace = 0.7 + 0.6 * (feet.kph / RUN_KPH).clamp(0.0, 1.0);
        // A burst alone must read: at a walk the plume's constant mist is
        // gone and the plain foot burst is faint, so it is thrown wider and
        // higher by [`WALK_LIFT`], that lift going as the run's own burst
        // (already big) takes over.
        let lift = 1.0 - feet.run.clamp(0.0, 1.0);
        self.throw_foot(at, feet.mass, feet.run, tick);
        if let Some(burst) = self.bursts.last_mut() {
            burst.width *= pace * scale.sqrt() * (1.0 + WALK_LIFT.0 * lift);
            burst.height *= pace * scale * (1.0 + WALK_LIFT.1 * lift);
        }
    }

    /// **The footfalls in water that no planted foothold answered**: a Mech
    /// on the archive's walk cycle plants no foothold, but it takes its
    /// footsteps (the wading sound's own, `Self::step`) all the same. Each
    /// of those not yet answered, whose walker is not in `planted` (who
    /// threw its bursts at its footholds this pass), throws one burst at a
    /// foot's side of the Mech, the feet alternating, on `tick`. Returns
    /// how many were thrown.
    pub fn throw_unplanted(
        &mut self,
        planted: &[usize],
        walkers: &[(usize, Feet, f32)],
        scale: f32,
        tick: i32,
    ) -> usize {
        let mut thrown = 0;
        for k in 0..self.steps.len() {
            let step = self.steps[k];
            if step.burst {
                continue;
            }
            self.steps[k].burst = true;
            let Some(&(_, feet, heading)) = walkers.iter().find(|w| w.0 == step.who) else {
                continue;
            };
            if planted.contains(&step.who) {
                continue;
            }
            let left = self.side.entry(step.who).or_insert(false);
            *left = !*left;
            let side = if *left { -FOOT_SIDE } else { FOOT_SIDE };
            let (sin, cos) = heading.to_radians().sin_cos();
            let at = [
                f64::from(step.at.x + side * cos),
                f64::from(step.at.y + step.depth),
                f64::from(step.at.z - side * sin),
            ];
            self.throw_foot_tuned(at, feet, scale, tick);
            UNPLANTED.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            thrown += 1;
        }
        thrown
    }

    /// **The splashes thrown since this was last called**, for the water's
    /// marks.
    pub fn take_fresh(&mut self) -> Vec<Splashed> {
        self.fresh
            .drain(..)
            .map(|burst| Splashed {
                at: burst.at,
                width: burst.width,
                tick: burst.tick,
                by: burst.by,
            })
            .collect()
    }

    /// **What a step threw, kept**: its splashes to draw and to hear, and
    /// who is in the air and who is down now; the splashes older than
    /// [`BURST_TICKS`] at `tick` let go.
    pub fn take(&mut self, thrown: Thrown, tick: i32) {
        self.bursts.retain(|b| tick - b.tick < b.lasts);
        self.fresh.extend(thrown.bursts.iter().copied());
        self.bursts.extend(thrown.bursts);
        self.sinking.extend(thrown.sinking);
        self.heard.extend(thrown.heard);
        self.airborne.extend(thrown.airborne);
        self.down.extend(thrown.down);
    }

    /// The sound's hit: its first [`HIT_LENGTH`], faded over [`HIT_FADE`];
    /// made once.
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        clippy::cast_precision_loss
    )]
    fn hit(&self, sound: &FallSound) -> std::sync::Arc<[i16]> {
        self.hit
            .get_or_init(|| {
                let rate = f64::from(sound.sound.rate);
                let (length, fade) = ((HIT_LENGTH * rate) as usize, (HIT_FADE * rate) as usize);
                let samples = &sound.sound.samples;
                let n = length.min(samples.len());
                samples[..n]
                    .iter()
                    .enumerate()
                    .map(|(i, s)| {
                        let left = n - i;
                        if left < fade {
                            (f32::from(*s) * left as f32 / fade as f32) as i16
                        } else {
                            *s
                        }
                    })
                    .collect::<Vec<i16>>()
                    .into()
            })
            .clone()
    }

    /// **A wading step's cut** of the sound: from `start` steps of
    /// [`WADE_START`] in, [`WADE_LENGTH`] long, faded over [`WADE_FADE`],
    /// stretched to `tempo` steps of [`TEMPO_STEP`] at its own pitch; made
    /// once and kept.
    fn cut(&self, sound: &FallSound, start: i64, tempo: i64) -> std::sync::Arc<[i16]> {
        self.cuts
            .borrow_mut()
            .entry((start, tempo))
            .or_insert_with(|| {
                let rate = f64::from(sound.sound.rate);
                let samples = &sound.sound.samples;
                #[allow(
                    clippy::cast_possible_truncation,
                    clippy::cast_sign_loss,
                    clippy::cast_precision_loss
                )]
                let (from, length, fade) = (
                    ((start as f64 / START_STEPS * WADE_START * rate) as usize).min(samples.len()),
                    (WADE_LENGTH * rate) as usize,
                    (WADE_FADE * rate) as usize,
                );
                let end = (from + length).min(samples.len());
                let mut cut: Vec<i16> = samples[from..end].to_vec();
                let n = cut.len();
                for (i, sample) in cut.iter_mut().enumerate() {
                    let left = n - i;
                    if left < fade {
                        #[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)]
                        {
                            *sample = (f32::from(*sample) * left as f32 / fade as f32) as i16;
                        }
                    }
                }
                #[allow(clippy::cast_precision_loss)]
                crate::dressing::fall_sound::stretched(&cut, tempo as f64 * TEMPO_STEP).into()
            })
            .clone()
    }
}

/// A step's tempo from its Mech's speed, in [`TEMPO_STEP`]s: [`TEMPO`]'s
/// first at a standstill to its second at a run.
#[must_use]
pub fn tempo_steps(kph: f32) -> i64 {
    let pace = f64::from((kph / RUN_KPH).clamp(0.0, 1.0));
    #[allow(clippy::cast_possible_truncation)]
    {
        ((TEMPO[0] + (TEMPO[1] - TEMPO[0]) * pace) / TEMPO_STEP).round() as i64
    }
}

/// A step's start into the sound from its depth, in fifths of
/// [`WADE_START`]: none at the surface, all of it at 2 m or deeper.
#[must_use]
pub fn start_steps(depth: f32) -> i64 {
    let deep = f64::from((depth / mercs_sim::water_cooling::FULL_DEPTH).clamp(0.0, 1.0));
    #[allow(clippy::cast_possible_truncation)]
    {
        (deep * START_STEPS).round() as i64
    }
}

/// **What the step just run threw into the water**: a splash where each
/// shot landed in it (`runtime.step_impacts`, at or under the water's
/// surface; `flying`, the shots before the step, says which fell under
/// gravity), and one where a Mech came down from the air into it or fell
/// into it (a topple's crash, a wreck going down), each heard. Who is in
/// the air and who is down now, for the next step's comparison.
#[must_use]
pub fn thrown(client: &crate::Client, flying: &[(usize, [f64; 3], i32, i32, bool)]) -> Thrown {
    let mut thrown = Thrown::default();
    let Some(rivers) = client
        .relief_ground
        .as_ref()
        .and_then(|g| g.terrain().relief.rivers())
    else {
        return thrown;
    };
    let runtime = &client.runtime;
    let tick = runtime.tick;
    let surface = |x: f32, z: f32| {
        #[allow(clippy::cast_possible_truncation)]
        rivers
            .water(f64::from(x), f64::from(z))
            .map(|level| level as f32)
    };
    let at_level = |p: Vector3, level: f32| [f64::from(p.x), f64::from(level), f64::from(p.z)];
    for impact in &runtime.step_impacts {
        let p = impact.position;
        let Some(level) = surface(p.x, p.z) else {
            continue;
        };
        if p.y > level + 50.0 {
            continue;
        }
        let falls = flying
            .iter()
            .find(|shot| shot.0 == impact.entry)
            .is_some_and(|shot| shot.4);
        let (width, height, pitch, gain) = shot_splash(impact.weapon_type, falls);
        thrown.bursts.push(Burst {
            at: at_level(p, level),
            width,
            height,
            tick,
            by: Thrower::Shot,
            lasts: BURST_TICKS,
        });
        thrown.heard.push(Heard {
            at: Vector3 { y: level, ..p },
            pitch,
            gain,
            whole: false,
        });
    }
    let mechs = std::iter::once((usize::MAX, &runtime.pilots[0].mech)).chain(
        runtime
            .ai
            .iter()
            .filter(|actor| actor.mech.spec.actor_class == 1)
            .map(|actor| (actor.actor_index, &actor.mech)),
    );
    for (who, mech) in mechs {
        let p = mech.position;
        let ground = runtime.support.height_below(p.x, p.z, p.y + 10.0);
        let airborne = p.y - ground > AIRBORNE;
        let down = mech.destroyed || mech.fall.is_some_and(|fall| fall.down);
        let was_airborne = client.wading.airborne.get(&who).copied().unwrap_or(false);
        let was_down = client.wading.down.get(&who).copied().unwrap_or(down);
        thrown.airborne.push((who, airborne));
        thrown.down.push((who, down));
        if airborne {
            let falling = -mech.motion_y.velocity * crate::scene::TICKS_PER_SECOND / 100.0;
            thrown.sinking.push((who, falling.max(0.0)));
        }
        let Some(level) = surface(p.x, p.z) else {
            continue;
        };
        if level - p.y < WADING_DEPTH {
            continue;
        }
        #[allow(clippy::cast_precision_loss)]
        let tons = mech.spec.tonnage as f32;
        let splash = if was_airborne && !airborne {
            let speed = client.wading.sinking.get(&who).copied().unwrap_or(0.0);
            Some((LANDING, speed))
        } else if down && !was_down {
            Some((FALLING, FALL_SPEED))
        } else {
            None
        };
        if let Some(((width, height), speed)) = splash {
            thrown.bursts.push(Burst {
                at: at_level(p, level),
                width,
                height,
                tick,
                by: Thrower::Mech { tons, speed },
                lasts: PLUNGE_TICKS,
            });
            thrown.heard.push(Heard {
                at: Vector3 { y: level, ..p },
                pitch: 1.0,
                gain: 1.0,
                whole: true,
            });
        }
    }
    thrown
}

/// A Mech's speed as its HUD reads it, km/h.
#[must_use]
pub fn kph(mech: &mercs_sim::mech::MechState) -> f32 {
    #[allow(clippy::cast_precision_loss)]
    {
        mercs_sim::movement::classic_displayed_speed(Vector3 {
            x: mech.motion_x.velocity,
            y: mech.motion_y.velocity,
            z: mech.motion_z.velocity,
        }) as f32
    }
}

/// The water's depth over the feet at `at`, or `None` out of the water.
#[must_use]
pub fn depth(client: &crate::Client, at: Vector3) -> Option<f32> {
    let rivers = client.relief_ground.as_ref()?.terrain().relief.rivers()?;
    #[allow(clippy::cast_possible_truncation)]
    let level = rivers.water(f64::from(at.x), f64::from(at.z))? as f32;
    let depth = level - at.y;
    (depth > 0.0).then_some(depth)
}

/// **The spray this frame**: one plume over each Mech's feet wading
/// through water, about `eye`.
#[must_use]
pub fn sprays(client: &crate::Client, eye: [f64; 3]) -> Vec<Plume> {
    let mechs = std::iter::once((0usize, &client.runtime.pilots[0].mech)).chain(
        client
            .runtime
            .ai
            .iter()
            .filter(|actor| !actor.mech.destroyed)
            .map(|actor| (actor.actor_index + 1, &actor.mech)),
    );
    let mut out = Vec::new();
    let heavy = client.water_marks.on();
    let tune = crate::water_marks::tune();
    // The marks off leave the water as it was: the plume too.
    let mode = if heavy {
        spray_mode()
    } else {
        SprayMode::Plume
    };
    for (index, mech) in mechs {
        let at = mech.position;
        let Some(depth) = depth(client, at) else {
            continue;
        };
        if depth < WADING_DEPTH {
            continue;
        }
        let kph = kph(mech);
        // Moving, it throws spray; standing, it only stirs the water (under
        // `bursts` and `wake`, only a wake at speed).
        let Some((mut width, mut height)) = constant_spray(mode, kph, mech.spec.actor_class == 1)
        else {
            continue;
        };
        // By the Mech's tons where the water answers it (ADR 0218): a
        // light Mech's as before, an Atlas's twice as wide and as high.
        if heavy && tune.spray > 0.0 {
            #[allow(clippy::cast_precision_loss)]
            let mass = crate::water_marks::mass(mech.spec.tonnage as f32, &tune);
            width *= (0.8 + 1.2 * mass) * tune.spray.sqrt();
            height *= (0.8 + 1.3 * mass) * tune.spray;
        }
        let surface = at.y + depth;
        #[allow(clippy::cast_possible_truncation)]
        out.push(Plume {
            base: [
                (f64::from(at.x) - eye[0]) as f32,
                (f64::from(surface) - eye[1]) as f32,
                (f64::from(at.z) - eye[2]) as f32,
            ],
            width,
            height,
            kind: PlumeKind::Spray,
            #[allow(clippy::cast_possible_truncation)]
            seed: 0x5a1a_5000 ^ index as u32,
        });
    }
    let constant = out.len();
    // The splashes thrown and not yet spent.
    for burst in &client.wading.bursts {
        // A Mech's entry where the water answers it (ADR 0218): its crown,
        // the column behind it and the mist, by its tons and its fall.
        if let Thrower::Mech { tons, speed } = burst.by
            && heavy
            && tune.splash > 0.0
        {
            let (width, height) =
                plunge_size(crate::water_marks::mass(tons, &tune), speed, tune.splash);
            // Three crowns' worth of drops, the column, the mist, the surge.
            for part in [0_u8, 1 << 2, 2 << 2, 1, 2, 3] {
                #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                out.push(Plume {
                    base: std::array::from_fn(|i| (burst.at[i] - eye[i]) as f32),
                    width,
                    height,
                    kind: PlumeKind::Plunge(part),
                    seed: burst.tick as u32,
                });
            }
            continue;
        }
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        out.push(Plume {
            base: std::array::from_fn(|i| (burst.at[i] - eye[i]) as f32),
            width: burst.width,
            height: burst.height,
            kind: PlumeKind::Splash,
            seed: burst.tick as u32,
        });
    }
    trace_spray(client, constant, out.len() - constant);
    out
}

/// [`SPRAY_TRACE`]'s line, once a second of the mission.
fn trace_spray(client: &crate::Client, constant: usize, bursts: usize) {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    static LAST: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(i32::MIN / 2);
    let on = *ON.get_or_init(|| std::env::var(SPRAY_TRACE).is_ok_and(|w| w.trim() == "1"));
    let tick = client.runtime.tick;
    if !on || tick.wrapping_sub(LAST.load(std::sync::atomic::Ordering::Relaxed)) < 181 {
        return;
    }
    LAST.store(tick, std::sync::atomic::Ordering::Relaxed);
    println!(
        "wading spray: t{tick} {:?}: {constant} constant plumes, {bursts} plumes of {} bursts alive; {} footsteps in water, {} foot bursts thrown ({} of them for walks with no foothold)",
        spray_mode(),
        client.wading.bursts.len(),
        STEPS.load(std::sync::atomic::Ordering::Relaxed),
        FOOT_BURSTS.load(std::sync::atomic::Ordering::Relaxed),
        UNPLANTED.load(std::sync::atomic::Ordering::Relaxed)
    );
}

impl crate::Client {
    /// **The footsteps in water since the last pass**, heard from
    /// `listener`, held while `held`, muffled when it is in the `cockpit`.
    pub(crate) fn hear_wading(
        &mut self,
        listener: crate::sound_tasks::Listener,
        held: bool,
        cockpit: bool,
    ) {
        let steps = std::mem::take(&mut self.wading.steps);
        let heard = std::mem::take(&mut self.wading.heard);
        let Some(sound) = self.wading.sound.as_ref() else {
            return;
        };
        // The footsteps' own sound, the splash where it is unread.
        let step_sound = self.wading.step_sound.as_ref().unwrap_or(sound);
        static MUFFLE: std::sync::OnceLock<Option<f32>> = std::sync::OnceLock::new();
        let muffle = *MUFFLE.get_or_init(|| {
            let hz = cockpit_muffle_hz(std::env::var(MUFFLE_LEVER).ok().as_deref());
            println!(
                "wading: footsteps at {STEP_VOLUME}, {} from the cockpit ({MUFFLE_LEVER}=<Hz>|off)",
                hz.map_or_else(|| "clear".to_owned(), |hz| format!("muffled at {hz} Hz"))
            );
            hz
        });
        // The splashes: a shot's by the sound's hit, a landing's or a fall's
        // whole, each by its own pitch.
        for Heard {
            at,
            pitch,
            gain: level,
            whole,
        } in heard
        {
            let (dx, dy, dz) = (
                at.x - listener.position.x,
                at.y - listener.position.y,
                at.z - listener.position.z,
            );
            let distance = (dx * dx + dy * dy + dz * dz).sqrt();
            let Some(gain) = self
                .sound
                .falloff
                .map_or(Some(1.0), |law| law.gain(distance))
            else {
                continue;
            };
            let pan = self
                .sound
                .pan_for(listener.position, listener.heading_degrees, at);
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let rate = (f64::from(sound.sound.rate) * pitch).round() as u32;
            let samples = if whole {
                sound.sound.samples.clone()
            } else {
                self.wading.hit(sound)
            };
            let splash = mercs_audio::own::OwnSound { samples, rate };
            self.sound
                .own_play(&splash, mercs_audio::Kind::Effects, gain * level, pan, held);
        }
        for Step {
            at,
            depth,
            kph,
            entry,
            seed,
            ..
        } in steps
        {
            let (dx, dy, dz) = (
                at.x - listener.position.x,
                at.y - listener.position.y,
                at.z - listener.position.z,
            );
            let distance = (dx * dx + dy * dy + dz * dz).sqrt();
            let Some(gain) = self
                .sound
                .falloff
                .map_or(Some(1.0), |law| law.gain(distance))
            else {
                continue;
            };
            let pan = self
                .sound
                .pan_for(listener.position, listener.heading_degrees, at);
            // Its pitch, either way by up to PITCH, by the step.
            let pitch = 1.0 - PITCH
                + 2.0 * PITCH * f64::from(seed.wrapping_mul(2_654_435_761) >> 24) / 255.0;
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let rate = (f64::from(step_sound.sound.rate) * pitch).round() as u32;
            // The whole of it on entry, at its own level; a cut after.
            let (samples, level) = if entry {
                (step_sound.sound.samples.clone(), 1.0)
            } else {
                let cut = self
                    .wading
                    .cut(step_sound, start_steps(depth), tempo_steps(kph));
                (cut, WADE_GAIN)
            };
            let samples = match muffle.filter(|_| cockpit) {
                Some(hz) => muffled(&samples, step_sound.sound.rate, hz),
                None => samples,
            };
            let step = mercs_audio::own::OwnSound { samples, rate };
            self.sound.own_play(
                &step,
                mercs_audio::Kind::Effects,
                gain * level * STEP_VOLUME,
                pan,
                held,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_cockpit_muffle_is_its_lever_or_the_default() {
        assert_eq!(cockpit_muffle_hz(None), Some(COCKPIT_MUFFLE_HZ));
        assert_eq!(cockpit_muffle_hz(Some(" ")), Some(COCKPIT_MUFFLE_HZ));
        assert_eq!(cockpit_muffle_hz(Some("800")), Some(800.0));
        assert_eq!(cockpit_muffle_hz(Some("OFF")), None);
        assert_eq!(cockpit_muffle_hz(Some("0")), None);
        assert_eq!(cockpit_muffle_hz(Some("loud")), Some(COCKPIT_MUFFLE_HZ));
    }

    /// **Muffled from the cockpit**: a 200 Hz tone keeps most of itself, one
    /// at four times the cutoff loses most.
    #[test]
    fn the_muffle_keeps_the_low_and_takes_the_high() {
        let rate = 44_100;
        #[allow(clippy::cast_possible_truncation)]
        let tone = |hz: f64| -> Vec<i16> {
            (0..rate)
                .map(|i| {
                    (10_000.0 * (std::f64::consts::TAU * hz * f64::from(i) / f64::from(rate)).sin())
                        as i16
                })
                .collect()
        };
        let peak = |s: &[i16]| {
            s[4_410..]
                .iter()
                .map(|v| v.unsigned_abs())
                .max()
                .unwrap_or(0)
        };
        let low = muffled(&tone(200.0), rate, COCKPIT_MUFFLE_HZ);
        let high = muffled(
            &tone(4.0 * f64::from(COCKPIT_MUFFLE_HZ)),
            rate,
            COCKPIT_MUFFLE_HZ,
        );
        assert!(peak(&low) > 9_000, "{}", peak(&low));
        assert!(peak(&high) < 1_000, "{}", peak(&high));
    }

    #[test]
    fn the_owners_splash_and_the_placeholder_load_whole() {
        let root = crate::bundled::SOUNDS.root();
        let his = FallSound::load_from(&root.join(FILE)).expect("water_splash.ogg loads");
        assert_eq!(his.sound.rate, 44_100);
        assert!(
            (his.sound.seconds() - 4.39).abs() < 0.02,
            "{}",
            his.sound.seconds()
        );
        let ours = FallSound::load_from(&root.join(FALLBACK)).expect("wade.wav loads");
        assert!((ours.sound.seconds() - 0.55).abs() < 0.01);
        // His footstep in water, for the steps.
        let step = FallSound::load_from(&root.join(STEP_FILE)).expect("water_step.ogg loads");
        println!(
            "water_step.ogg: {:.2} s at {} Hz",
            step.sound.seconds(),
            step.sound.rate
        );
        assert!(
            f64::from(step.sound.seconds()) > WADE_START,
            "{}",
            step.sound.seconds()
        );
        assert!(Wading::load().step_sound.is_some());
    }

    #[test]
    fn the_first_step_in_is_an_entry_and_a_shallow_one_is_not_a_wade() {
        let mut wading = Wading::default();
        let at = Vector3 {
            x: 0.0,
            y: 0.0,
            z: 0.0,
        };
        wading.step(1, at, None, 20.0, 1);
        wading.step(1, at, Some(WADING_DEPTH - 1.0), 20.0, 2);
        wading.step(1, at, Some(150.0), 20.0, 3);
        wading.step(1, at, Some(150.0), 20.0, 4);
        wading.step(2, at, Some(150.0), 20.0, 5);
        wading.step(1, at, None, 20.0, 6);
        wading.step(1, at, Some(150.0), 20.0, 7);
        let entries: Vec<bool> = wading.steps.iter().map(|s| s.entry).collect();
        assert_eq!(entries, [true, false, true, true]);
    }

    /// **What it sounds like**, for the owner: into `MERCS_RENDER_OUT`, the
    /// entry whole, and wading steps at 0.5, 1 and 2 m at a walk and at a
    /// run, each at its lowest, middle and highest pitch, as WAVs at the
    /// rate the mixer plays them.
    #[cfg(feature = "instruments")]
    #[test]
    #[ignore = "writes WAVs; set MERCS_RENDER_OUT"]
    fn preview() {
        let out =
            std::path::PathBuf::from(std::env::var("MERCS_RENDER_OUT").expect("MERCS_RENDER_OUT"));
        let sound = FallSound::load_from(&crate::bundled::SOUNDS.root().join(FILE)).unwrap();
        let wav = |name: &str, samples: &[i16], rate: u32| {
            let mut bytes = Vec::new();
            let data = u32::try_from(samples.len() * 2).unwrap();
            bytes.extend_from_slice(b"RIFF");
            bytes.extend_from_slice(&(36 + data).to_le_bytes());
            bytes.extend_from_slice(b"WAVEfmt ");
            bytes.extend_from_slice(&16u32.to_le_bytes());
            bytes.extend_from_slice(&1u16.to_le_bytes());
            bytes.extend_from_slice(&1u16.to_le_bytes());
            bytes.extend_from_slice(&rate.to_le_bytes());
            bytes.extend_from_slice(&(rate * 2).to_le_bytes());
            bytes.extend_from_slice(&2u16.to_le_bytes());
            bytes.extend_from_slice(&16u16.to_le_bytes());
            bytes.extend_from_slice(b"data");
            bytes.extend_from_slice(&data.to_le_bytes());
            for sample in samples {
                bytes.extend_from_slice(&sample.to_le_bytes());
            }
            std::fs::write(out.join(name), bytes).unwrap();
        };
        let base = sound.sound.rate;
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let at = |pitch: f64| (f64::from(base) * pitch).round() as u32;
        wav("entry.wav", &sound.sound.samples, base);
        let wading = Wading::default();
        for (depth, metres) in [(50.0, "0.5"), (100.0, "1"), (200.0, "2")] {
            for (kph, pace) in [(25.0, "walk"), (60.0, "run")] {
                let cut = wading.cut(&sound, start_steps(depth), tempo_steps(kph));
                // Three steps, low, middle and high, 0.7 s apart.
                let gap = (0.7 * f64::from(base)) as usize;
                let mut steps = vec![0i16; 2 * gap + cut.len() * 2];
                for (k, pitch) in [1.0 - PITCH, 1.0, 1.0 + PITCH].iter().enumerate() {
                    // As the mixer plays it at `pitch`: resampled to the base rate.
                    let n = (cut.len() as f64 / pitch) as usize;
                    for i in 0..n {
                        let j = ((i as f64 * pitch) as usize).min(cut.len() - 1);
                        let at = k * gap + i;
                        if at < steps.len() {
                            let mixed =
                                i32::from(steps[at]) + (f32::from(cut[j]) * WADE_GAIN) as i32;
                            steps[at] = mixed.clamp(-32_768, 32_767) as i16;
                        }
                    }
                }
                wav(&format!("wade-{metres}m-{pace}.wav"), &steps, at(1.0));
            }
        }
    }

    /// **The spray by `MERCS_WADE_SPRAY`** (ADR 0253): `plume` is the
    /// constant plume as it was drawn; under `bursts` a standing Mech in the
    /// water sends up nothing and a walking one only a vehicle's wake; and a
    /// footfall in water throws one burst for every walker, on a planted
    /// walk's footholds (thrown elsewhere) or on the archive cycle's, which
    /// has none, each once.
    #[test]
    fn the_spray_is_bursts_at_footfalls_unless_the_lever_says_plume() {
        assert_eq!(SprayMode::parse(None), Some(SprayMode::Bursts));
        assert_eq!(SprayMode::parse(Some("wake")), Some(SprayMode::Wake));
        assert_eq!(SprayMode::parse(Some("Constant")), Some(SprayMode::Plume));
        assert_eq!(SprayMode::parse(Some("loud")), None);
        // Today's plume: the stir at a stand, then 1.2 m to 4 m by speed.
        let plume = |kph| constant_spray(SprayMode::Plume, kph, true);
        assert_eq!(plume(0.0), Some((STIR_WIDTH, STIR_HEIGHT)));
        assert_eq!(plume(2.9), Some((STIR_WIDTH, STIR_HEIGHT)));
        assert_eq!(plume(30.0), Some((500.0, 260.0)));
        assert_eq!(plume(90.0), Some((500.0, 400.0)));
        // Bursts: nothing from a Mech on its feet, a stand or a run; a
        // vehicle and `wake` have the low wake, none at a stand, small.
        for kph in [0.0, 2.9, 20.0, 60.0] {
            assert_eq!(constant_spray(SprayMode::Bursts, kph, true), None);
        }
        assert_eq!(constant_spray(SprayMode::Wake, 0.0, true), None);
        assert_eq!(constant_spray(SprayMode::Wake, 11.0, true), None);
        assert_eq!(constant_spray(SprayMode::Bursts, 5.0, false), None);
        let (wake_width, wake_height) = constant_spray(SprayMode::Wake, 60.0, true).unwrap();
        assert!(wake_width < SPRAY_WIDTH && wake_height < 0.35 * SPRAY_HIGH);
        assert_eq!(
            constant_spray(SprayMode::Bursts, 60.0, false),
            constant_spray(SprayMode::Wake, 60.0, true)
        );
        // The footfalls: the player (usize::MAX), an AI Mech on the cycle
        // (1) and one on the planted walk (2), each in the water; one is out
        // of it.
        let mut wading = Wading::default();
        let at = Vector3 {
            x: 100.0,
            y: 0.0,
            z: 200.0,
        };
        let feet = Feet {
            mass: 0.5,
            run: 0.0,
            kph: 30.0,
        };
        let walkers = [
            (usize::MAX, feet, 90.0),
            (1, feet, 0.0),
            (2, feet, 0.0),
            (3, feet, 0.0),
        ];
        for who in [usize::MAX, 1, 2, 3] {
            let depth = if who == 3 { None } else { Some(150.0) };
            wading.step(who, at, depth, 30.0, 1);
        }
        assert_eq!(wading.throw_unplanted(&[2], &walkers, 1.0, 10), 2);
        assert_eq!(wading.bursts.len(), 2, "the player and the cycle's Mech");
        for burst in &wading.bursts {
            assert_eq!(burst.by, Thrower::Foot);
            assert!((burst.at[1] - 150.0).abs() < 1e-6, "at the water's level");
        }
        // Once each: asked again, the same footfalls throw nothing, and the
        // next of a walker is on its other foot.
        assert_eq!(wading.throw_unplanted(&[2], &walkers, 1.0, 11), 0);
        wading.step(1, at, Some(150.0), 30.0, 2);
        assert_eq!(wading.throw_unplanted(&[2], &walkers, 1.0, 12), 1);
        // The cycle's Mech faces +z: its feet are either side of it in x.
        assert_eq!(wading.bursts.len(), 3);
        assert!(
            (wading.bursts[1].at[0] - wading.bursts[2].at[0]).abs() > 1.0,
            "the feet alternate"
        );
        // A faster Mech's burst is bigger; the planted foot burst is as it was.
        let mut quick = Wading::default();
        quick.throw_foot_tuned([0.0; 3], Feet { kph: 60.0, ..feet }, 1.0, 0);
        let mut slow = Wading::default();
        slow.throw_foot_tuned([0.0; 3], Feet { kph: 0.0, ..feet }, 1.0, 0);
        assert!(quick.bursts[0].height > slow.bursts[0].height);
        let mut old = Wading::default();
        old.throw_foot([0.0; 3], 0.5, 0.0, 0);
        assert_eq!((old.bursts[0].width, old.bursts[0].height), (410.0, 390.0));
    }

    #[test]
    fn a_bigger_weapon_throws_a_bigger_splash_lower() {
        let mg = shot_splash(5, true);
        let laser = shot_splash(1, false);
        let ac = shot_splash(5, false);
        let lrm = shot_splash(4, false);
        let arrow = shot_splash(10, false);
        for (small, big) in [(mg, laser), (laser, ac), (ac, lrm), (lrm, arrow)] {
            assert!(big.0 > small.0 && big.1 > small.1, "{small:?} {big:?}");
            assert!(big.2 < small.2, "the bigger lower: {small:?} {big:?}");
        }
    }

    #[test]
    fn a_splash_is_let_go_once_spent() {
        let mut wading = Wading::default();
        let burst = |tick| Burst {
            at: [0.0; 3],
            width: 100.0,
            height: 100.0,
            tick,
            by: Thrower::Shot,
            lasts: BURST_TICKS,
        };
        wading.take(
            Thrown {
                bursts: vec![burst(0), burst(400)],
                ..Thrown::default()
            },
            400,
        );
        wading.take(Thrown::default(), BURST_TICKS);
        assert_eq!(wading.bursts, vec![burst(400)]);
    }

    #[test]
    fn a_wade_starts_later_the_deeper_and_plays_faster_the_quicker() {
        assert_eq!(start_steps(0.0), 0);
        assert_eq!(start_steps(100.0), 2);
        assert_eq!(start_steps(200.0), 4);
        assert_eq!(start_steps(400.0), 4);
        assert_eq!(tempo_steps(0.0), 17);
        assert_eq!(tempo_steps(60.0), 25);
        assert_eq!(tempo_steps(120.0), 25);
        // The cut: 1.2 s from 0.2 s in at 2 m, faded to nothing.
        let sound = FallSound::load_from(&crate::bundled::SOUNDS.root().join(FILE)).unwrap();
        let wading = Wading::default();
        let cut = wading.cut(&sound, 4, 20);
        assert_eq!(cut.len(), 52_920);
        assert_eq!(cut[0], sound.sound.samples[8_820]);
        assert!(cut[cut.len() - 1].abs() <= 1);
    }
}
