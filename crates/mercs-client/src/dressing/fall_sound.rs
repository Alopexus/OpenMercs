//! **A tree's fall, heard** (item 10; the owner, 2026-10-25: "you may use
//! this for the sound of a collapsing tree, pitched up and sped up a little
//! bit for smaller trees and pitched down a bit and slowed down for big
//! trees").
//!
//! The sound is his `tree_fall.ogg` (`assets/sounds`, beside his thunder,
//! the bundle [`crate::bundled::SOUNDS`]): 2.9 s of 44.1 kHz mono, a crack at its
//! start and the crash at [`CRASH_SECONDS`]. It starts when a tree breaks,
//! from the tree's foot.
//!
//! - **Its pitch by the tree's size**: played faster and higher, or slower
//!   and lower, by one rate, the default fall of a tree of its height
//!   ([`super::breakage::fall_seconds`]) against the crash's time, held
//!   between [`SLOWEST`] and [`FASTEST`]; a ten-metre tree plays at about
//!   its own rate.
//! - **Its tempo by the fall** (the owner, 2026-10-25: "speed up the sound
//!   when a fast mech knocks a tree over, but for larger trees, keep the
//!   pitch low, for smaller trees, the pitch can be higher"): stretched in
//!   time without changing its pitch ([`stretched`], overlap-add with each
//!   frame matched to the last) so the crash lands with the tree whatever
//!   its pace, the tempo held between [`TEMPO`]'s ends and kept in steps
//!   of [`TEMPO_STEP`], each made once.
//!
//! - **How loud**: the fight's distance law (`SoundHost::falloff`, full
//!   level to 30 m, none past 300 m), from the listener.
//! - **On the project's own voices** (`SoundHost::own_play`), shared with
//!   the thunder: three at once, a fourth taking the one nearest its end.
//! - **Presentation only**, as the breaks are.

use mercs_audio::own::OwnSound;

use super::breakage;
use crate::music::decode::Decode;

/// The file, in [`crate::bundled::SOUNDS`]'s folder.
pub const FILE: &str = "tree_fall.ogg";
/// When the sound's crash is, seconds from its start, at its own rate.
pub const CRASH_SECONDS: f64 = 2.3;
/// The slowest and fastest the sound is played, over its own rate.
pub const SLOWEST: f64 = 0.75;
pub const FASTEST: f64 = 1.35;

/// **The rate a tree `metres` tall is heard at**, over the sound's own: its
/// default fall against the crash, held between [`SLOWEST`] and
/// [`FASTEST`].
#[must_use]
pub fn rate_for(metres: f64) -> f64 {
    (CRASH_SECONDS / breakage::fall_seconds(metres)).clamp(SLOWEST, FASTEST)
}

/// The slowest and fastest tempo a fall stretches the sound to, over its
/// own.
pub const TEMPO: [f64; 2] = [0.7, 2.0];
/// The tempos made, in steps of this.
pub const TEMPO_STEP: f64 = 0.05;

/// **The tempo a fall is heard at**, over the sound's own, for a tree
/// `metres` tall falling at `pace` ([`super::breakage::Break::pace`]) and
/// heard at [`rate_for`]: so that the crash lands as the tree does, in
/// steps of [`TEMPO_STEP`] within [`TEMPO`].
#[must_use]
pub fn tempo_for(metres: f64, pace: f64) -> f64 {
    let fall = breakage::fall_seconds(metres) * pace;
    let tempo = (CRASH_SECONDS / (rate_for(metres) * fall)).clamp(TEMPO[0], TEMPO[1]);
    (tempo / TEMPO_STEP).round() * TEMPO_STEP
}

/// **`samples` played `tempo` times as fast at the same pitch**: frames of
/// 1,024 samples under a Hann window, laid down every 512, each read from
/// near its place in the source at that tempo and shifted (up to 256
/// either way) to match best what followed the last frame read (WSOLA).
#[must_use]
pub fn stretched(samples: &[i16], tempo: f64) -> Vec<i16> {
    const FRAME: usize = 1_024;
    const HOP: usize = FRAME / 2;
    const SEEK: isize = 256;
    if (tempo - 1.0).abs() < 1e-6 || samples.len() < FRAME * 2 {
        return samples.to_vec();
    }
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        clippy::cast_precision_loss
    )]
    let length = (samples.len() as f64 / tempo) as usize;
    let mut out = vec![0.0f32; length + FRAME];
    let mut weight = vec![0.0f32; length + FRAME];
    #[allow(clippy::cast_precision_loss)]
    let window: Vec<f32> = (0..FRAME)
        .map(|i| 0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / FRAME as f32).cos())
        .collect();
    // **The source once as floats** (item 17: read and widened at every
    // look, a groan's stretch took 60 to 140 ms), silent past its end as
    // it was: every place read is at or after its start, and none further
    // past its end than a frame, the search and a hop at the fastest tempo.
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        clippy::cast_precision_loss
    )]
    let past = (FRAME as f64 * tempo.max(1.0)) as usize + 4 * FRAME + 2 * SEEK as usize;
    let source: Vec<f32> = samples
        .iter()
        .map(|s| f32::from(*s))
        .chain(std::iter::repeat_n(0.0, past))
        .collect();
    let read = |i: isize| -> &[f32] {
        let i = usize::try_from(i).unwrap_or(0);
        &source[i.min(source.len())..]
    };
    let mut last: isize = 0;
    let mut k = 0usize;
    while k * HOP < length {
        #[allow(
            clippy::cast_possible_truncation,
            clippy::cast_possible_wrap,
            clippy::cast_precision_loss
        )]
        let nominal = (k as f64 * HOP as f64 * tempo) as isize;
        let start = if k == 0 {
            0
        } else {
            // What naturally followed the last frame, against each
            // candidate, every other sample; the last of the best, as
            // `max_by` took it.
            #[allow(clippy::cast_possible_wrap)]
            let follow = read(last + HOP as isize);
            let mut best: Option<(f32, isize)> = None;
            for c in (-SEEK..=SEEK).step_by(2).map(|d| nominal + d) {
                if c < 0 {
                    continue;
                }
                let candidate = read(c);
                let score: f32 = (0..HOP).step_by(2).map(|i| candidate[i] * follow[i]).sum();
                if best.is_none_or(|(top, _)| score.total_cmp(&top).is_ge()) {
                    best = Some((score, c));
                }
            }
            best.map_or(nominal.max(0), |(_, c)| c)
        };
        let at = k * HOP;
        let frame = read(start);
        for i in 0..FRAME {
            out[at + i] += frame[i] * window[i];
            weight[at + i] += window[i];
        }
        last = start;
        k += 1;
    }
    #[allow(clippy::cast_possible_truncation)]
    out.iter()
        .zip(&weight)
        .take(length)
        .map(|(v, w)| (v / w.max(0.5)).clamp(-32_768.0, 32_767.0) as i16)
        .collect()
}

/// The sound, decoded whole to mono, and its stretches made so far by
/// their tempo in [`TEMPO_STEP`]s.
pub struct FallSound {
    pub sound: OwnSound,
    stretches: std::cell::RefCell<std::collections::HashMap<i64, std::sync::Arc<[i16]>>>,
}

impl FallSound {
    /// From the bundle's folder; `None`, said once in the log, where it
    /// cannot be read.
    #[must_use]
    pub fn load() -> Option<Self> {
        let path = crate::bundled::SOUNDS.root().join(FILE);
        match Self::load_from(&path) {
            Ok(sound) => {
                println!(
                    "dressing: a tree's fall sounds {} ({:.1} s at {} Hz)",
                    path.display(),
                    sound.sound.seconds(),
                    sound.sound.rate
                );
                Some(sound)
            }
            Err(reason) => {
                println!("dressing: no tree fall sound ({reason})");
                None
            }
        }
    }

    /// From `path`, any format the music decodes.
    pub fn load_from(path: &std::path::Path) -> Result<Self, String> {
        let mut decoder = crate::music::originals::Symphonia::open(path)?;
        let mut frames = Vec::new();
        while !decoder.finished() {
            if decoder.fill(&mut frames, 65_536)? == 0 {
                break;
            }
        }
        #[allow(clippy::cast_possible_truncation)]
        let samples: Vec<i16> = frames
            .iter()
            .map(|[left, right]| {
                ((left + right) * 0.5 * 32_767.0).clamp(-32_768.0, 32_767.0) as i16
            })
            .collect();
        if samples.is_empty() {
            return Err(format!("{}: no samples", path.display()));
        }
        Ok(Self {
            sound: OwnSound {
                samples: samples.into(),
                rate: decoder.rate(),
            },
            stretches: std::cell::RefCell::default(),
        })
    }

    /// The sound at `rate` over its own: the same samples, played faster
    /// and higher, or slower and lower.
    #[cfg(test)]
    #[must_use]
    pub fn at_rate(&self, rate: f64) -> OwnSound {
        self.at(rate, 1.0)
    }

    /// **The sound at `rate` and `tempo`**: stretched to `tempo` at its own
    /// pitch ([`stretched`], made once a tempo step), then played at
    /// `rate`.
    #[must_use]
    pub fn at(&self, rate: f64, tempo: f64) -> OwnSound {
        #[allow(clippy::cast_possible_truncation)]
        let key = (tempo / TEMPO_STEP).round() as i64;
        let samples = if key == (1.0 / TEMPO_STEP).round() as i64 {
            self.sound.samples.clone()
        } else {
            self.stretches
                .borrow_mut()
                .entry(key)
                .or_insert_with(|| stretched(&self.sound.samples, tempo).into())
                .clone()
        };
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        OwnSound {
            samples,
            rate: (f64::from(self.sound.rate) * rate).round() as u32,
        }
    }
}

impl crate::Client {
    /// **The trees' falls this frame**: each tree broken since the last
    /// pass heard from its foot by `listener`, held while `held`.
    pub(crate) fn hear_tree_falls(&mut self, listener: crate::sound_tasks::Listener, held: bool) {
        let Some(dressing) = self.dressing.as_ref() else {
            return;
        };
        let falls = dressing.falls_due();
        let Some(sound) = dressing.fall_sound.as_ref() else {
            return;
        };
        for fall in falls {
            #[allow(clippy::cast_possible_truncation)]
            let at = mercs_sim::movement::Vector3 {
                x: fall.at[0] as f32,
                y: fall.at[1] as f32,
                z: fall.at[2] as f32,
            };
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
            let rate = rate_for(fall.metres);
            let tempo = tempo_for(fall.metres, fall.pace);
            self.sound.own_play(
                &sound.at(rate, tempo),
                mercs_audio::Kind::Effects,
                gain,
                pan,
                held,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The stretch as it was before item 17, for the one that replaced it
    /// to be held to, sample for sample.
    fn stretched_reference(samples: &[i16], tempo: f64) -> Vec<i16> {
        const FRAME: usize = 1_024;
        const HOP: usize = FRAME / 2;
        const SEEK: isize = 256;
        if (tempo - 1.0).abs() < 1e-6 || samples.len() < FRAME * 2 {
            return samples.to_vec();
        }
        #[allow(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            clippy::cast_precision_loss
        )]
        let length = (samples.len() as f64 / tempo) as usize;
        let mut out = vec![0.0f32; length + FRAME];
        let mut weight = vec![0.0f32; length + FRAME];
        #[allow(clippy::cast_precision_loss)]
        let window: Vec<f32> = (0..FRAME)
            .map(|i| 0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / FRAME as f32).cos())
            .collect();
        let source = |i: isize| -> f32 {
            usize::try_from(i)
                .ok()
                .and_then(|i| samples.get(i))
                .map_or(0.0, |s| f32::from(*s))
        };
        let mut last: isize = 0;
        let mut k = 0usize;
        while k * HOP < length {
            #[allow(
                clippy::cast_possible_truncation,
                clippy::cast_possible_wrap,
                clippy::cast_precision_loss
            )]
            let nominal = (k as f64 * HOP as f64 * tempo) as isize;
            let start = if k == 0 {
                0
            } else {
                // What naturally followed the last frame, against each
                // candidate, every other sample.
                let follow = last + HOP as isize;
                (-SEEK..=SEEK)
                    .step_by(2)
                    .map(|d| nominal + d)
                    .filter(|&c| c >= 0)
                    .max_by(|&a, &b| {
                        let score = |c: isize| -> f32 {
                            (0..HOP as isize)
                                .step_by(2)
                                .map(|i| source(c + i) * source(follow + i))
                                .sum()
                        };
                        score(a).total_cmp(&score(b))
                    })
                    .unwrap_or(nominal.max(0))
            };
            let at = k * HOP;
            for i in 0..FRAME {
                #[allow(clippy::cast_possible_wrap)]
                let sample = source(start + i as isize);
                out[at + i] += sample * window[i];
                weight[at + i] += window[i];
            }
            last = start;
            k += 1;
        }
        #[allow(clippy::cast_possible_truncation)]
        out.iter()
            .zip(&weight)
            .take(length)
            .map(|(v, w)| (v / w.max(0.5)).clamp(-32_768.0, 32_767.0) as i16)
            .collect()
    }

    /// **The faster stretch is the stretch it replaced**, to the sample:
    /// the owner's tree fall and a groan at every tempo they are played
    /// at, and the hull's two octaves down.
    #[test]
    fn the_faster_stretch_is_the_one_it_replaced() {
        let root = crate::bundled::SOUNDS.root();
        for file in [FILE, "metal_groan2.ogg"] {
            let sound = FallSound::load_from(&root.join(file)).expect("assets/sounds");
            for tempo in [0.25, 0.7, 0.8, 0.95, 1.3, 1.6, 2.0] {
                assert_eq!(
                    stretched(&sound.sound.samples, tempo),
                    stretched_reference(&sound.sound.samples, tempo),
                    "{file} at {tempo}"
                );
            }
        }
        let short = vec![7i16; 3_000];
        assert_eq!(stretched(&short, 1.4), stretched_reference(&short, 1.4));
        let silent = vec![0i16; 9_000];
        assert_eq!(stretched(&silent, 0.8), stretched_reference(&silent, 0.8));
    }

    #[test]
    fn a_small_tree_is_heard_faster_and_a_big_one_slower() {
        assert!(rate_for(5.0) > rate_for(10.0));
        assert!(rate_for(10.0) > rate_for(20.0));
        assert!((rate_for(10.0) - 1.0).abs() < 0.1, "{}", rate_for(10.0));
        assert_eq!(rate_for(1.0), FASTEST);
        assert_eq!(rate_for(60.0), SLOWEST);
    }

    #[test]
    fn the_owners_tree_fall_loads_whole() {
        let sound = FallSound::load_from(&crate::bundled::SOUNDS.root().join(FILE))
            .expect("assets/sounds/tree_fall.ogg loads");
        assert_eq!(sound.sound.rate, 44_100);
        assert!(
            (sound.sound.seconds() - 2.9).abs() < 0.05,
            "{}",
            sound.sound.seconds()
        );
        assert_eq!(sound.at_rate(1.25).rate, 55_125);
        // A fast push's tempo: shorter, made once.
        let quick = sound.at(1.0, 1.6);
        assert!((quick.samples.len() as f64 - sound.sound.samples.len() as f64 / 1.6).abs() < 2.0);
        assert!(std::sync::Arc::ptr_eq(
            &quick.samples,
            &sound.at(1.2, 1.6).samples
        ));
    }

    #[test]
    fn a_fall_at_any_pace_brings_the_crash_with_the_tree() {
        for metres in [6.0, 10.0, 16.0] {
            for pace in [0.6, 0.8, 1.0, 1.3] {
                let tempo = tempo_for(metres, pace);
                let crash = CRASH_SECONDS / (rate_for(metres) * tempo);
                let fall = breakage::fall_seconds(metres) * pace;
                assert!(
                    (crash - fall).abs() < 0.1,
                    "{metres} m at {pace}: {crash} against {fall}"
                );
            }
        }
        // The default pace keeps a ten-metre tree near its own tempo, and
        // a faster push only ever plays faster: the pitch is the size's.
        assert!((tempo_for(10.0, 1.0) - 1.0).abs() < 0.06);
        assert!(tempo_for(10.0, 0.6) > tempo_for(10.0, 1.0));
    }

    #[test]
    fn a_stretch_keeps_the_pitch_and_changes_the_length() {
        // A 440 Hz tone, one second: stretched to 1.5, its length is two
        // thirds and its zero crossings a second the same.
        #[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)]
        let tone: Vec<i16> = (0..44_100)
            .map(|i| {
                (10_000.0 * (std::f64::consts::TAU * 440.0 * f64::from(i) / 44_100.0).sin()) as i16
            })
            .collect();
        let quick = stretched(&tone, 1.5);
        assert_eq!(quick.len(), 29_400);
        let crossings = |s: &[i16]| {
            let middle = &s[2_048..s.len() - 2_048];
            #[allow(clippy::cast_precision_loss)]
            let per_second = middle
                .windows(2)
                .filter(|w| (w[0] < 0) != (w[1] < 0))
                .count() as f64
                / (middle.len() as f64 / 44_100.0);
            per_second
        };
        let (before, after) = (crossings(&tone), crossings(&quick));
        assert!(
            (after - before).abs() / before < 0.02,
            "{before} then {after}"
        );
    }
}
