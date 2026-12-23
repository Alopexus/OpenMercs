//! **A metal prop's fall, heard** (the rooftops' last item; the owner,
//! 2026-10-29: "You can use MECDRLBZ-693 for the sound of a metal object
//! falling and then stop that sound when it hits the ground and play
//! MECBLDC1-217 on impact"; then his own, item 15).
//!
//! Every street or roof prop that topples whole is metal
//! ([`super::urban::Street::metal`]: the vents, antennas, dishes,
//! billboards and masts on the roofs, the lamps, signs, bollards, fences
//! and pipe racks in the street; not the city tree). As one goes over, one
//! of the owner's seven groans ([`GROAN_FILES`], the same prop always the
//! same) plays from its foot, stretched ([`TEMPO`]) and started late or
//! early so that its loudest moment is the tick the prop lands (the tick
//! [`super::breakage::fall_seconds`] and its pace give it, the drawing's
//! own), and cut there with a fade of [`FADE_SECONDS`]; at that tick his
//! two hits ([`HIT_FILES`]) play together from the same place.
//!
//! **How loud** (the owner, 2026-10-29: "massively reduce the volume of
//! the groans and the landing, they can be a little bit louder for very
//! large objects coming down, but should generally not be very loud in
//! gameplay"): [`QUIET`] up to [`SMALL_METRES`] tall, rising to [`LOUD`]
//! at [`LARGE_METRES`]; a street prop's at [`STREET_VOLUME`] of a roof's
//! (the owner: "perhaps with the sounds playing at a reduced volume for
//! anything that isn't a roof-top item"); then the fight's distance law.
//! [`VOLUME_LEVER`] scales it.
//!
//! **A crush**: a car or a van a foot blows up plays his
//! [`EXPLODE_FILE`]; every other wreck a foot comes down on (an AC unit,
//! a solar panel, a water tank, a car crushed or set alight, a kicked car
//! crushed where it came to rest) the archive's [`CRUSH_SOUND`] (the
//! owner: "for crushing of anything else, use MECSEXX2-262"). A car kicked
//! away whole is not crushed; a shot that burns a wreck is not a crush.
//! Both at [`CRUSH_VOLUME`] ("the crush sound can also be reduced in volume
//! a lot"), [`CRUSH_LEVER`] scaling it.
//!
//! **From the cockpit** (the owner chose the preview's "C", 2026-10-29)
//! his are heard through the hull ([`through_hull`]): low-passed, a copy
//! two octaves down under it, and the cockpit's ring. They are made once,
//! on a thread of their own as the mission loads ([`Own::spawn`]); until
//! they are ready, and where his files cannot be read, the archive's three
//! play ([`FALL_SOUND`], [`LAND_SOUND`], [`CRUSH_SOUND`]) at the same
//! levels.
//!
//! **A groan's stretch is made off the frame's thread** (item 17: made on
//! it, each new one took about 40 ms, and a flight's dips of 25 to 90 ms
//! were they): a fall whose stretch is not made yet asks a thread of its
//! own for it ([`ask`]) and waits; it is heard as soon as it is made, its
//! head cut by how late it is ([`from_seconds`]), so its loudest moment
//! still meets the landing; one that lands first goes unheard but for its
//! landing.
//!
//! - **On the project's own voices**, shared with the thunder, the trees
//!   and the rocks.
//! - **Presentation only**, as the breaks are.

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex, OnceLock};

use mercs_audio::own::OwnSound;

use super::breakage::MetalFall;
use super::fall_sound::{FallSound, stretched};

/// The archive's sound of a metal prop falling: `MECDRLBZ`.
pub const FALL_SOUND: i32 = 693;
/// The archive's sound of it hitting the ground: `MECBLDC1`.
pub const LAND_SOUND: i32 = 217;
/// The archive's sound of a street prop crushed: `MECSEXX2`.
pub const CRUSH_SOUND: i32 = 262;
/// The fall's sound fades out over this as the prop lands.
pub const FADE_SECONDS: f64 = 0.02;
/// A street prop's fall and landing, against a roof's.
pub const STREET_VOLUME: f32 = 0.5;

/// **The owner's own** (2026-10-29), in [`crate::bundled::SOUNDS`]'s
/// folder: seven groans of metal going over, two hits, and a car crushed
/// and blowing up.
pub const GROAN_FILES: [&str; 7] = [
    "metal_groan1.ogg",
    "metal_groan2.ogg",
    "metal_groan3.ogg",
    "metal_groan4.ogg",
    "metal_groan5.ogg",
    "metal_groan6.ogg",
    "metal_groan7.ogg",
];
pub const HIT_FILES: [&str; 2] = ["metal_hit1.ogg", "metal_hit2.ogg"];
pub const EXPLODE_FILE: &str = "crushed_explode1.ogg";

/// A fall's level by the prop's height: [`QUIET`] up to [`SMALL_METRES`],
/// rising to [`LOUD`] at [`LARGE_METRES`] and above.
pub const QUIET: f32 = 0.25;
pub const LOUD: f32 = 0.6;
pub const SMALL_METRES: f64 = 4.0;
pub const LARGE_METRES: f64 = 15.0;
/// A crush's level.
pub const CRUSH_VOLUME: f32 = 0.3;
/// `MERCS_METAL_FALL_VOLUME=<x>` and `MERCS_CRUSH_VOLUME=<x>` scale them.
pub const VOLUME_LEVER: &str = "MERCS_METAL_FALL_VOLUME";
pub const CRUSH_LEVER: &str = "MERCS_CRUSH_VOLUME";

/// The landing: the second hit under the first at this share, the pair at
/// [`LANDING_HEADROOM`] so it does not clip (together they reach 1.5 of
/// full scale).
pub const HIT2_SHARE: f32 = 0.8;
pub const LANDING_HEADROOM: f32 = 0.65;
/// The tempo a groan is stretched to (its pitch kept) to bring its loudest
/// moment to the landing, in steps of [`TEMPO_STEP`]; the rest by starting
/// it late, or early with a fade-in of [`FADE_IN_SECONDS`].
pub const TEMPO: [f64; 2] = [0.8, 1.6];
pub const TEMPO_STEP: f64 = 0.05;
pub const FADE_IN_SECONDS: f64 = 0.05;

/// **Through the hull**: the sound low-passed at [`HULL_HZ`], a copy two
/// octaves down at [`BODY`] under it (stretched to four times its length,
/// low-passed at [`BODY_STRETCH_HZ`], every fourth sample, then at
/// [`BODY_HZ`]), and [`RING_WET`] of the cockpit's ring: three damped
/// feedback combs ([`RING`], each delay in ms and its feedback, damped
/// above [`RING_DAMP_HZ`]) ringing on for [`RING_SECONDS`].
pub const HULL_HZ: f32 = 1_600.0;
pub const BODY: f32 = 1.0;
pub const BODY_STRETCH_HZ: f32 = 2_500.0;
pub const BODY_HZ: f32 = 1_200.0;
pub const RING_WET: f32 = 0.3;
pub const RING: [(f32, f32); 3] = [(13.1, 0.55), (19.7, 0.5), (27.3, 0.45)];
pub const RING_DAMP_HZ: f32 = 1_800.0;
pub const RING_SECONDS: f32 = 0.6;

/// The three sounds, from the archive.
#[derive(Clone)]
pub struct Sounds {
    pub fall: OwnSound,
    pub land: OwnSound,
    pub crush: OwnSound,
}

/// **The level a metal fall is heard at**, before the distance's: by its
/// height and whether it stood on a roof.
#[must_use]
pub fn level(fall: &MetalFall) -> f32 {
    #[allow(clippy::cast_possible_truncation)]
    let tall =
        ((fall.metres - SMALL_METRES) / (LARGE_METRES - SMALL_METRES)).clamp(0.0, 1.0) as f32;
    let by_height = QUIET + (LOUD - QUIET) * tall;
    by_height * if fall.roof { 1.0 } else { STREET_VOLUME }
}

/// The scale `word` asks for: 1 unset or unreadable, never below 0.
#[must_use]
pub fn scale(word: Option<&str>) -> f32 {
    word.and_then(|v| v.trim().parse::<f32>().ok())
        .filter(|v| v.is_finite())
        .map_or(1.0, |v| v.max(0.0))
}

/// [`VOLUME_LEVER`]'s and [`CRUSH_LEVER`]'s scales, read once.
static SCALES: std::sync::LazyLock<(f32, f32)> = std::sync::LazyLock::new(|| {
    let read = |lever| scale(std::env::var(lever).ok().as_deref());
    (read(VOLUME_LEVER), read(CRUSH_LEVER))
});

fn wide(samples: &[i16]) -> Vec<f32> {
    samples.iter().map(|s| f32::from(*s)).collect()
}

fn narrow(samples: &[f32]) -> Arc<[i16]> {
    #[allow(clippy::cast_possible_truncation)]
    samples
        .iter()
        .map(|s| s.clamp(-32_768.0, 32_767.0) as i16)
        .collect()
}

/// **`samples` two octaves down at their own length**: stretched to four
/// times as long at their pitch, low-passed so the quartering folds
/// little, then every fourth sample.
#[must_use]
pub fn two_octaves_down(samples: &[i16], rate: u32) -> Vec<f32> {
    let mut slow = wide(&stretched(samples, 0.25));
    crate::shell_sound::muffle(&mut slow, 1, rate, BODY_STRETCH_HZ);
    slow.into_iter().step_by(4).take(samples.len()).collect()
}

/// **The cockpit's ring** over `samples`: [`RING`]'s combs, their mean at
/// [`RING_WET`] against the dry, [`RING_SECONDS`] longer.
#[must_use]
pub fn ring(samples: &[f32], rate: u32) -> Vec<f32> {
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        clippy::cast_precision_loss
    )]
    let length = samples.len() + (RING_SECONDS * rate as f32) as usize;
    #[allow(clippy::cast_precision_loss)]
    let a = 1.0 - (-std::f32::consts::TAU * RING_DAMP_HZ / rate as f32).exp();
    let dry = |i: usize| samples.get(i).copied().unwrap_or(0.0);
    let mut out: Vec<f32> = (0..length).map(|i| dry(i) * (1.0 - RING_WET)).collect();
    #[allow(clippy::cast_precision_loss)]
    let share = RING_WET / RING.len() as f32;
    for (ms, feedback) in RING {
        #[allow(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            clippy::cast_precision_loss
        )]
        let delay = (ms * rate as f32 / 1_000.0) as usize;
        let mut comb = vec![0.0f32; length];
        let mut damped = 0.0f32;
        for i in 0..length {
            let back = if i >= delay { comb[i - delay] } else { 0.0 };
            damped += a * (back - damped);
            comb[i] = dry(i) + feedback * damped;
            out[i] += comb[i] * share;
        }
    }
    out
}

/// **`sound` heard through the hull** (the preview's "C"): low-passed at
/// [`HULL_HZ`], two octaves down at [`BODY`] under it, then the ring;
/// scaled down to full scale where the body takes it past (the owner's
/// crush, low already, reaches 1.4).
#[must_use]
pub fn through_hull(sound: &OwnSound) -> OwnSound {
    let mut clear = wide(&sound.samples);
    crate::shell_sound::muffle(&mut clear, 1, sound.rate, HULL_HZ);
    let mut body = two_octaves_down(&sound.samples, sound.rate);
    crate::shell_sound::muffle(&mut body, 1, sound.rate, BODY_HZ);
    for (c, b) in clear.iter_mut().zip(&body) {
        *c += BODY * b;
    }
    let mut rung = ring(&clear, sound.rate);
    let peak = rung.iter().fold(0.0f32, |p, s| p.max(s.abs()));
    if peak > 32_767.0 {
        for s in &mut rung {
            *s *= 32_767.0 / peak;
        }
    }
    OwnSound {
        samples: narrow(&rung),
        rate: sound.rate,
    }
}

/// **When `samples` are loudest**, seconds in: the middle of the loudest
/// 20 ms.
#[must_use]
pub fn loudest(samples: &[i16], rate: u32) -> f64 {
    let window = (rate as usize / 50).clamp(1, samples.len().max(1));
    let energy: Vec<f64> = samples.iter().map(|s| f64::from(*s).powi(2)).collect();
    let mut sum: f64 = energy.iter().take(window).sum();
    let (mut best, mut at) = (sum, 0usize);
    for i in window..energy.len() {
        sum += energy[i] - energy[i - window];
        if sum > best {
            (best, at) = (sum, i + 1 - window);
        }
    }
    #[allow(clippy::cast_precision_loss)]
    let seconds = (at + window / 2) as f64 / f64::from(rate);
    seconds
}

/// One of the owner's sounds, heard clear and through the hull.
pub struct Heard {
    pub clear: OwnSound,
    pub hull: OwnSound,
}

impl Heard {
    fn of(clear: OwnSound) -> Self {
        let hull = through_hull(&clear);
        Self { clear, hull }
    }

    /// Through the hull from the `cockpit`, clear from outside.
    #[must_use]
    pub fn from(&self, cockpit: bool) -> &OwnSound {
        if cockpit { &self.hull } else { &self.clear }
    }
}

/// A groan, and when it is loudest at its own rate.
pub struct Groan {
    pub heard: Heard,
    pub loudest: f64,
}

/// A groan's stretches by the groan, heard from the cockpit, and the tempo
/// in [`TEMPO_STEP`]s.
type Stretches = HashMap<StretchKey, Arc<[i16]>>;
/// A stretch's key: the groan, heard from the cockpit, and the tempo in
/// [`TEMPO_STEP`]s.
pub type StretchKey = (usize, bool, i64);
/// The cell the owner's sounds are made into ([`Own::spawn`]).
pub type OwnCell = Arc<OnceLock<Option<Own>>>;

/// **The owner's metal sounds**, each made clear and through the hull:
/// the groans that could be read, the landing (his two hits together, or
/// the one read), the crush that blows up; and the groans' stretches made
/// so far.
pub struct Own {
    pub groans: Vec<Groan>,
    pub landing: Option<Heard>,
    pub explode: Option<Heard>,
    stretches: Mutex<Stretches>,
    /// The stretches asked of a thread ([`ask`]), made or not.
    asked: Mutex<HashSet<StretchKey>>,
}

impl Own {
    /// **Made on a thread of its own**: the cell is empty until they are
    /// ready, then holds what [`Own::load`] read.
    #[must_use]
    pub fn spawn() -> Arc<OnceLock<Option<Self>>> {
        let cell = Arc::new(OnceLock::new());
        let filling = Arc::clone(&cell);
        if let Err(error) = std::thread::Builder::new()
            .name("metal sounds".to_owned())
            .spawn(move || {
                let _ = filling.set(Self::load());
            })
        {
            println!("dressing: no thread for the metal sounds ({error}); the archive's play");
            let _ = cell.set(None);
        }
        cell
    }

    /// From the bundle's folder, said in the log; `None` where none of
    /// them can be read.
    #[must_use]
    pub fn load() -> Option<Self> {
        let started = std::time::Instant::now();
        let own = Self::load_from(&crate::bundled::SOUNDS.root());
        match &own {
            Some(own) => println!(
                "dressing: the owner's metal sounds: {} groans, the landing {}, a blown-up crush {}; made in {:.2} s ({VOLUME_LEVER}={:.2}, {CRUSH_LEVER}={:.2})",
                own.groans.len(),
                if own.landing.is_some() {
                    "his"
                } else {
                    "the archive's"
                },
                if own.explode.is_some() {
                    "his"
                } else {
                    "the archive's"
                },
                started.elapsed().as_secs_f64(),
                SCALES.0,
                SCALES.1
            ),
            None => println!("dressing: none of the owner's metal sounds read; the archive's play"),
        }
        own
    }

    /// From the folder `root`.
    #[must_use]
    pub fn load_from(root: &std::path::Path) -> Option<Self> {
        let read = |file: &str| match FallSound::load_from(&root.join(file)) {
            Ok(sound) => Some(sound.sound),
            Err(reason) => {
                println!("dressing: {file} unread ({reason})");
                None
            }
        };
        let groans: Vec<Groan> = GROAN_FILES
            .iter()
            .filter_map(|file| read(file))
            .map(|clear| Groan {
                loudest: loudest(&clear.samples, clear.rate),
                heard: Heard::of(clear),
            })
            .collect();
        let hits: Vec<OwnSound> = HIT_FILES.iter().filter_map(|file| read(file)).collect();
        let landing = hits.first().map(|first| {
            let length = hits.iter().map(|h| h.samples.len()).max().unwrap_or(0);
            let mut sum = vec![0.0f32; length];
            for (k, hit) in hits.iter().enumerate() {
                let share = if k == 0 { 1.0 } else { HIT2_SHARE } * LANDING_HEADROOM;
                for (s, h) in sum.iter_mut().zip(hit.samples.iter()) {
                    *s += f32::from(*h) * share;
                }
            }
            Heard::of(OwnSound {
                samples: narrow(&sum),
                rate: first.rate,
            })
        });
        let explode = read(EXPLODE_FILE).map(Heard::of);
        if groans.is_empty() && landing.is_none() && explode.is_none() {
            return None;
        }
        Some(Self {
            groans,
            landing,
            explode,
            stretches: Mutex::default(),
            asked: Mutex::default(),
        })
    }

    /// **The groan of a prop falling at `at` for `seconds`**: the one its
    /// place picks ([`pick`]), stretched within [`TEMPO`] toward bringing
    /// its loudest moment to the landing, started late or early for the
    /// rest, and cut there ([`cut`]); through the hull from the `cockpit`.
    #[cfg(test)]
    #[must_use]
    pub fn fall(&self, at: [f64; 3], seconds: f64, cockpit: bool) -> Option<OwnSound> {
        self.fall_with(at, seconds, cockpit, true).ok()
    }

    /// [`Self::fall`], its stretch made here where `make` says; otherwise,
    /// where it is not made yet, the stretch it wants and its tempo
    /// (`Err(None)` where there are no groans).
    pub fn fall_with(
        &self,
        at: [f64; 3],
        seconds: f64,
        cockpit: bool,
        make: bool,
    ) -> Result<OwnSound, Option<(StretchKey, f64)>> {
        let pick = pick(at, self.groans.len()).ok_or(None)?;
        let groan = &self.groans[pick];
        let source = groan.heard.from(cockpit);
        #[allow(clippy::cast_possible_truncation)]
        let key = ((groan.loudest / seconds.max(0.05)).clamp(TEMPO[0], TEMPO[1]) / TEMPO_STEP)
            .round() as i64;
        #[allow(clippy::cast_precision_loss)]
        let tempo = key as f64 * TEMPO_STEP;
        #[allow(clippy::cast_possible_truncation)]
        let samples = if key == (1.0 / TEMPO_STEP).round() as i64 {
            source.samples.clone()
        } else {
            let mut made = self
                .stretches
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            match made.get(&(pick, cockpit, key)) {
                Some(samples) => samples.clone(),
                None if make => made
                    .entry((pick, cockpit, key))
                    .or_insert_with(|| stretched(&source.samples, tempo).into())
                    .clone(),
                None => return Err(Some(((pick, cockpit, key), tempo))),
            }
        };
        let rate = f64::from(source.rate);
        let early = groan.loudest / tempo - seconds;
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let lead = (early.abs() * rate) as usize;
        let aligned: Vec<i16> = if early > 0.0 {
            let mut late = samples[lead.min(samples.len())..].to_vec();
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let fade = ((FADE_IN_SECONDS * rate) as usize).clamp(1, late.len().max(1));
            #[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)]
            for (k, sample) in late.iter_mut().take(fade).enumerate() {
                *sample = (f32::from(*sample) * k as f32 / fade as f32) as i16;
            }
            late
        } else {
            let mut delayed = vec![0i16; lead];
            delayed.extend_from_slice(&samples);
            delayed
        };
        Ok(cut(
            &OwnSound {
                samples: aligned.into(),
                rate: source.rate,
            },
            seconds,
        ))
    }
}

/// **A stretch asked of a thread of its own**, once a key: made from the
/// owner's sounds in `cell` and kept with the rest, for a fall waiting on
/// it to be heard as soon as it is.
pub fn ask(cell: &OwnCell, key: StretchKey, tempo: f64) {
    let Some(Some(own)) = cell.get() else {
        return;
    };
    let first = own
        .asked
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .insert(key);
    if !first {
        return;
    }
    let worker = Arc::clone(cell);
    let made = std::thread::Builder::new()
        .name("metal stretch".to_owned())
        .spawn(move || {
            let Some(Some(own)) = worker.get() else {
                return;
            };
            let Some(groan) = own.groans.get(key.0) else {
                return;
            };
            let started = std::time::Instant::now();
            let samples: Arc<[i16]> = stretched(&groan.heard.from(key.1).samples, tempo).into();
            if *super::TRACE {
                println!(
                    "dressing: a groan's stretch to {tempo:.2} made on its thread in {:.0} ms",
                    started.elapsed().as_secs_f64() * 1e3
                );
            }
            own.stretches
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .insert(key, samples);
        });
    if made.is_err() {
        // No thread: asked again by the next fall that wants it.
        own.asked
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .remove(&key);
    }
}

/// **`sound` from `seconds` in**, faded in over [`FADE_IN_SECONDS`] where
/// it is cut: a waiting fall heard late, its loudest moment kept where it
/// was.
#[must_use]
pub fn from_seconds(sound: &OwnSound, seconds: f64) -> OwnSound {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let skip = ((seconds.max(0.0) * f64::from(sound.rate)) as usize).min(sound.samples.len());
    if skip == 0 {
        return sound.clone();
    }
    let mut samples = sound.samples[skip..].to_vec();
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let fade = ((FADE_IN_SECONDS * f64::from(sound.rate)) as usize).clamp(1, samples.len().max(1));
    #[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)]
    for (k, sample) in samples.iter_mut().take(fade).enumerate() {
        *sample = (f32::from(*sample) * k as f32 / fade as f32) as i16;
    }
    OwnSound {
        samples: samples.into(),
        rate: sound.rate,
    }
}

/// Which of `count` groans the prop at `at` falls to: the same prop always
/// the same.
#[must_use]
pub fn pick(at: [f64; 3], count: usize) -> Option<usize> {
    let count = i64::try_from(count).ok().filter(|c| *c > 0)?;
    #[allow(clippy::cast_possible_truncation)]
    let hash = (at[0].round() as i64).wrapping_mul(73_856_093)
        ^ (at[2].round() as i64).wrapping_mul(19_349_663);
    usize::try_from(hash.rem_euclid(count)).ok()
}

/// **`sound` cut at `seconds`**, fading out over [`FADE_SECONDS`] before
/// it; whole where it is shorter.
#[must_use]
pub fn cut(sound: &OwnSound, seconds: f64) -> OwnSound {
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        clippy::cast_precision_loss
    )]
    let (keep, fade) = (
        ((seconds.max(0.0) * f64::from(sound.rate)) as usize).min(sound.samples.len()),
        ((FADE_SECONDS * f64::from(sound.rate)) as usize).max(1),
    );
    if keep == sound.samples.len() {
        return sound.clone();
    }
    let mut samples = sound.samples[..keep].to_vec();
    let from = keep.saturating_sub(fade);
    #[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)]
    for (k, sample) in samples[from..].iter_mut().enumerate() {
        let left = 1.0 - (k + 1) as f32 / (keep - from) as f32;
        *sample = (f32::from(*sample) * left) as i16;
    }
    OwnSound {
        samples: samples.into(),
        rate: sound.rate,
    }
}

impl crate::Client {
    /// **The metal props' falls and the street's crushes this frame**:
    /// each toppled since the last pass starts its fall's sound, each landed
    /// by the simulation's tick its landing's, and each crushed its crush,
    /// heard from where it stood by `listener` (through the hull from the
    /// `cockpit`), held while `held`.
    pub(crate) fn hear_metal_falls(
        &mut self,
        listener: crate::sound_tasks::Listener,
        held: bool,
        cockpit: bool,
    ) {
        let Some(dressing) = self.dressing.as_ref() else {
            return;
        };
        let now = self.runtime.tick;
        let (started, landed) = dressing.metal_due(now);
        let crushes = dressing.crushes_due();
        if started.is_empty()
            && landed.is_empty()
            && crushes.is_empty()
            && dressing.metal_waiting.borrow().is_empty()
        {
            return;
        }
        let archive = dressing.metal_sounds.get_or_init(|| {
            let sounds = match (
                self.sound.archive_sound(FALL_SOUND),
                self.sound.archive_sound(LAND_SOUND),
                self.sound.archive_sound(CRUSH_SOUND),
            ) {
                (Some(fall), Some(land), Some(crush)) => Some(Sounds { fall, land, crush }),
                _ => None,
            };
            match &sounds {
                Some(s) => println!(
                    "dressing: the archive's metal fall {FALL_SOUND} ({:.2} s), landing {LAND_SOUND} ({:.2} s), crush {CRUSH_SOUND} ({:.2} s)",
                    s.fall.seconds(),
                    s.land.seconds(),
                    s.crush.seconds()
                ),
                None => println!("dressing: no metal fall or crush sounds in the archive"),
            }
            sounds
        });
        let archive = archive.clone();
        let own_cell = Arc::clone(&dressing.own_metal);
        let own = own_cell.get().and_then(Option::as_ref);
        if *super::TRACE {
            for fall in &started {
                println!(
                    "dressing: tick {now}: a metal {} prop {:.1} m tall falls at ({:.0}, {:.0}, {:.0}), landing at tick {}, level {:.2}",
                    if fall.roof { "roof" } else { "street" },
                    fall.metres,
                    fall.at[0],
                    fall.at[1],
                    fall.at[2],
                    fall.lands,
                    level(fall)
                );
            }
            for fall in &landed {
                println!(
                    "dressing: tick {now}: a metal prop lands at ({:.0}, {:.0}, {:.0}) (due {})",
                    fall.at[0], fall.at[1], fall.at[2], fall.lands
                );
            }
            for crush in &crushes {
                println!(
                    "dressing: tick {now}: a street prop crushed at ({:.0}, {:.0}, {:.0}){}",
                    crush.at[0],
                    crush.at[1],
                    crush.at[2],
                    if crush.explodes { ", blowing up" } else { "" }
                );
            }
        }
        let (fall_scale, crush_scale) = *SCALES;
        let mut plays: Vec<([f64; 3], OwnSound, f32)> = Vec::new();
        let mut waiting = dressing.metal_waiting.borrow_mut();
        for fall in &started {
            let seconds = f64::from(fall.lands - now) / super::STEPS_PER_SECOND;
            let sound = match own.map(|own| own.fall_with(fall.at, seconds, cockpit, false)) {
                Some(Ok(sound)) => Some(sound),
                Some(Err(Some((key, tempo)))) => {
                    ask(&own_cell, key, tempo);
                    waiting.push((*fall, now, seconds));
                    continue;
                }
                Some(Err(None)) | None => None,
            }
            .or_else(|| archive.as_ref().map(|a| cut(&a.fall, seconds)));
            if let Some(sound) = sound {
                plays.push((fall.at, sound, level(fall) * fall_scale));
            }
        }
        // The falls waiting on a stretch: heard once it is made, as late as
        // they are; gone unheard once landed.
        waiting.retain(|(fall, from, seconds)| {
            if now >= fall.lands {
                return false;
            }
            let Some(Ok(sound)) = own.map(|own| own.fall_with(fall.at, *seconds, cockpit, false))
            else {
                return true;
            };
            let late = f64::from(now - from) / super::STEPS_PER_SECOND;
            if *super::TRACE {
                println!(
                    "dressing: tick {now}: a metal prop's groan at ({:.0}, {:.0}, {:.0}) heard {late:.3} s late, its stretch made",
                    fall.at[0], fall.at[1], fall.at[2]
                );
            }
            plays.push((
                fall.at,
                from_seconds(&sound, late),
                level(fall) * fall_scale,
            ));
            false
        });
        drop(waiting);
        for fall in &landed {
            let sound = own
                .and_then(|own| own.landing.as_ref())
                .map(|landing| landing.from(cockpit).clone())
                .or_else(|| archive.as_ref().map(|a| a.land.clone()));
            if let Some(sound) = sound {
                plays.push((fall.at, sound, level(fall) * fall_scale));
            }
        }
        for crush in &crushes {
            let sound = own
                .filter(|_| crush.explodes)
                .and_then(|own| own.explode.as_ref())
                .map(|explode| explode.from(cockpit).clone())
                .or_else(|| archive.as_ref().map(|a| a.crush.clone()));
            if let Some(sound) = sound {
                plays.push((crush.at, sound, CRUSH_VOLUME * crush_scale));
            }
        }
        for (at, sound, level) in plays {
            #[allow(clippy::cast_possible_truncation)]
            let at = mercs_sim::movement::Vector3 {
                x: at[0] as f32,
                y: at[1] as f32,
                z: at[2] as f32,
            };
            let (dx, dy, dz) = (
                at.x - listener.position.x,
                at.y - listener.position.y,
                at.z - listener.position.z,
            );
            let Some(gain) = self.sound.falloff.map_or(Some(1.0), |law| {
                law.gain((dx * dx + dy * dy + dz * dz).sqrt())
            }) else {
                continue;
            };
            let pan = self
                .sound
                .pan_for(listener.position, listener.heading_degrees, at);
            self.sound
                .own_play(&sound, mercs_audio::Kind::Effects, gain * level, pan, held);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dressing::breakage::Breakage;

    #[test]
    fn a_fall_is_cut_where_it_lands_and_fades() {
        let sound = OwnSound {
            samples: vec![10_000i16; 11_025].into(),
            rate: 11_025,
        };
        let short = cut(&sound, 0.5);
        assert_eq!(short.samples.len(), 5_512);
        assert_eq!(short.samples[5_000], 10_000);
        assert_eq!(*short.samples.last().unwrap_or(&1), 0);
        assert!(short.samples[5_400] < 10_000 && short.samples[5_400] > 0);
        // Longer than the sound: heard whole.
        assert!(std::sync::Arc::ptr_eq(
            &cut(&sound, 3.0).samples,
            &sound.samples
        ));
    }

    #[test]
    fn a_fall_starts_once_and_lands_at_its_tick() {
        let mut breakage = Breakage::default();
        let fall = MetalFall {
            at: [1.0, 2.0, 3.0],
            lands: 300,
            roof: true,
            metres: 6.0,
        };
        breakage.toppled_metal(fall);
        assert_eq!(breakage.metal_due(100), (vec![fall], vec![]));
        assert_eq!(breakage.metal_due(299), (vec![], vec![]));
        assert_eq!(breakage.metal_due(300), (vec![], vec![fall]));
        assert_eq!(breakage.metal_due(400), (vec![], vec![]));
    }

    /// **Quiet, a little louder for a very large one** (the owner,
    /// 2026-10-29); a street prop at half a roof's.
    #[test]
    fn a_fall_is_quiet_and_louder_only_when_large() {
        let fall = |metres, roof| MetalFall {
            at: [0.0; 3],
            lands: 0,
            roof,
            metres,
        };
        assert!((level(&fall(1.0, true)) - QUIET).abs() < 1e-6);
        assert!((level(&fall(40.0, true)) - LOUD).abs() < 1e-6);
        assert!(level(&fall(8.7, true)) > QUIET && level(&fall(8.7, true)) < LOUD);
        assert!((level(&fall(8.7, false)) - level(&fall(8.7, true)) * STREET_VOLUME).abs() < 1e-6);
        assert_eq!(scale(None), 1.0);
        assert_eq!(scale(Some(" 0.5 ")), 0.5);
        assert_eq!(scale(Some("-2")), 0.0);
        assert_eq!(scale(Some("loud")), 1.0);
    }

    /// **The owner's metal sounds load, and from the cockpit are heard
    /// through the hull**: the treble of a groan mostly gone, its length
    /// the ring's longer; each fall's groan loudest where it lands.
    #[test]
    fn the_owners_metal_sounds_load_and_the_hull_dulls_them() {
        let own = Own::load_from(&crate::bundled::SOUNDS.root()).expect("assets/sounds");
        assert_eq!(own.groans.len(), GROAN_FILES.len());
        assert!(own.landing.is_some() && own.explode.is_some());
        let treble = |s: &OwnSound| {
            // Energy in the first difference against the whole: a high
            // tone's difference is large, a low one's small.
            let all: f64 = s.samples.iter().map(|v| f64::from(*v).powi(2)).sum();
            let diff: f64 = s
                .samples
                .windows(2)
                .map(|w| (f64::from(w[1]) - f64::from(w[0])).powi(2))
                .sum();
            diff / all.max(1.0)
        };
        for groan in &own.groans {
            let (clear, hull) = (&groan.heard.clear, &groan.heard.hull);
            assert!(
                treble(hull) < treble(clear) * 0.3,
                "{} {}",
                treble(hull),
                treble(clear)
            );
            #[allow(clippy::cast_precision_loss)]
            let longer = (hull.samples.len() - clear.samples.len()) as f32 / hull.rate as f32;
            assert!((longer - RING_SECONDS).abs() < 0.01, "{longer}");
        }
        for seconds in [0.8, 1.8, 3.5] {
            for x in 0..7 {
                let at = [f64::from(x) * 1_000.0, 0.0, 0.0];
                let fall = own.fall(at, seconds, false).expect("a groan");
                #[allow(clippy::cast_precision_loss)]
                let length = fall.samples.len() as f64 / f64::from(fall.rate);
                assert!((length - seconds).abs() < 0.001, "{length} {seconds}");
                // Near its loudest as it lands: the last 0.15 s reach half
                // its loudest 20 ms (a groan held loud has its loudest
                // anywhere along the hold).
                let window = |samples: &[i16]| -> f64 {
                    samples
                        .windows(fall.rate as usize / 50)
                        .step_by(64)
                        .map(|w| w.iter().map(|v| f64::from(*v).powi(2)).sum::<f64>())
                        .fold(0.0, f64::max)
                        .sqrt()
                };
                let tail = fall.samples.len() - fall.rate as usize * 15 / 100;
                let (end, whole) = (window(&fall.samples[tail..]), window(&fall.samples));
                assert!(
                    end > 0.5 * whole,
                    "groan {x} over {seconds} s: {end:.0} of {whole:.0}"
                );
            }
        }
    }

    /// **A stretch not made yet is asked of a thread, not made on the
    /// frame's** (item 17): the fall waits for it, and made there it is
    /// the stretch made here; heard late, its head is cut and faded in.
    #[test]
    fn a_stretch_is_made_off_the_frames_thread() {
        let cell: OwnCell = Arc::new(OnceLock::new());
        let _ = cell.set(Own::load_from(&crate::bundled::SOUNDS.root()));
        let own = cell.get().and_then(Option::as_ref).expect("assets/sounds");
        let (at, seconds) = ([3_000.0, 0.0, 0.0], 0.9);
        let Err(Some((key, tempo))) = own.fall_with(at, seconds, true, false) else {
            panic!("a stretch was wanted");
        };
        assert!(
            own.stretches.lock().unwrap().is_empty(),
            "nothing made here"
        );
        ask(&cell, key, tempo);
        ask(&cell, key, tempo);
        let made = (0..600).find_map(|_| {
            std::thread::sleep(std::time::Duration::from_millis(10));
            own.fall_with(at, seconds, true, false).ok()
        });
        let made = made.expect("made on its thread within 6 s");
        let here = own.fall(at, seconds, true).expect("a groan");
        assert_eq!(made.samples, here.samples);
        assert_eq!(own.asked.lock().unwrap().len(), 1, "asked once");
        let late = from_seconds(&made, 0.25);
        let cut_at = (0.25 * f64::from(made.rate)) as usize;
        assert_eq!(late.samples.len(), made.samples.len() - cut_at);
        assert_eq!(late.samples[0], 0);
        let past = (FADE_IN_SECONDS * f64::from(made.rate)) as usize + 10;
        assert_eq!(late.samples[past], made.samples[cut_at + past]);
    }

    #[test]
    fn a_prop_always_groans_the_same() {
        assert_eq!(pick([10.0, 0.0, 20.0], 7), pick([10.0, 5.0, 20.0], 7));
        assert_eq!(pick([1.0, 0.0, 2.0], 0), None);
        let picked: std::collections::HashSet<_> = (0..50)
            .filter_map(|x| pick([f64::from(x) * 137.0, 0.0, f64::from(x) * 91.0], 7))
            .collect();
        assert!(picked.len() >= 5, "{picked:?}");
    }
}
