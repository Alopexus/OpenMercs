//! **The owner's thunder** (W8; his Q9: "I have three good thunder sounds
//! ready to go"), played at W7's hook: each stroke's clap, when its sound's
//! travel has brought it ([`super::lightning::Stroke::thunder_at`]).
//!
//! **Enhanced only**, as the lightning is (his Q10): a storm strikes only
//! under the modern falls on a rain map. The comfort switch turns off the
//! flashes and leaves the thunder ([`super::lightning::wanted`]);
//! `MERCS_THUNDER=off` plays none, the control.
//!
//! - **Which of the three**: the one the stroke names
//!   ([`super::lightning::Stroke::variant`]), drawn from the scene's seed,
//!   never the simulation's random stream.
//! - **How loud**: the clap's loudness by the stroke's distance, `1` at
//!   600 m to `0.2` at 5.4 km and beyond (W7's
//!   [`super::lightning::Clap::loudness`]), as the voice's level.
//! - **From where**: the stroke's bearing at its distance from the
//!   listener, panned by the host's law as a placed sound is
//!   (`SoundHost::pan_for`, the law `request_heard_from` uses), heard from
//!   the camera, and in a headset from the head (`sound_tasks`' listener).
//!   The one-shots' distance stand-in (`MERCS_AUDIO_FALLOFF`) is not
//!   applied: it is fitted to a fight's tens of metres and would drop a
//!   clap kilometres off; the loudness is the clap's distance law.
//! - **Held** with the mission menu, the pause key and a lost focus, as the
//!   sound tasks and the music are.
//! - **On voices of its own** (`mercs_audio::own::OWN_VOICES`, three),
//!   after the one-shots' sixteen and the sound tasks' eight, at full
//!   16-bit depth: a clap never takes a weapon's voice, nor a weapon a
//!   clap's. Three claps can sound at once; a fourth takes the one nearest
//!   its end.
//!
//! The sounds are `assets/sounds/thunder{1,2,3}.wav`, 44.1 kHz mono 16-bit
//! PCM, the owner's own, supplied 2026-10-15 (the folder's README), in the
//! project's sounds folder since item 10 (`crate::bundled::SOUNDS`);
//! `MERCS_SOUNDS=<directory>` moves them.

use std::cell::RefCell;
use std::path::PathBuf;

use mercs_audio::own::OwnSound;
use mercs_sim::audio::UNITS_PER_METRE;
use mercs_sim::movement::Vector3;

use super::lightning::Clap;
use crate::sound_tasks::Listener;

/// The control: `off` plays no thunder.
pub const LEVER: &str = "MERCS_THUNDER";
/// Where the sounds are, over `assets/sounds`: the sounds folder's lever.
pub const DIRECTORY_LEVER: &str = "MERCS_SOUNDS";
/// The files, in the order a stroke's variant names them.
pub const FILES: [&str; 3] = ["thunder1.wav", "thunder2.wav", "thunder3.wav"];
/// Claps kept for the next pass at most; a clap is a few a minute, so this
/// only bounds a run whose sound pass never comes (a harness).
const KEPT: usize = 8;

/// Whether thunder is wanted: yes unless `MERCS_THUNDER=off`.
#[must_use]
pub fn wanted() -> bool {
    !std::env::var(LEVER).is_ok_and(|v| {
        matches!(
            v.trim().to_ascii_lowercase().as_str(),
            "off" | "0" | "none" | "false"
        )
    })
}

/// The directory the sounds are read from: [`DIRECTORY_LEVER`], else
/// `sounds` beside the exe, else the build tree's (`crate::bundled`, B15).
#[must_use]
pub fn directory() -> PathBuf {
    crate::bundled::SOUNDS.root()
}

/// **A storm's thunder**: the three sounds and the claps due to play.
pub struct Thunder {
    sounds: Vec<OwnSound>,
    pending: RefCell<Vec<Clap>>,
}

impl Thunder {
    /// **The sounds, loaded**: `None` where thunder is not wanted or any of
    /// the three cannot be read, which the log says.
    #[must_use]
    pub fn load() -> Option<Self> {
        if !wanted() {
            return None;
        }
        Self::load_from(&directory())
    }

    /// The three sounds from `directory`.
    #[must_use]
    pub fn load_from(directory: &std::path::Path) -> Option<Self> {
        let sounds: Option<Vec<OwnSound>> = FILES
            .iter()
            .map(|name| {
                let bytes = std::fs::read(directory.join(name)).ok()?;
                OwnSound::from_wav(&bytes)
            })
            .collect();
        Some(Self {
            sounds: sounds?,
            pending: RefCell::new(Vec::new()),
        })
    }

    /// One line for the log: what loaded, or why not.
    #[must_use]
    pub fn describe(thunder: Option<&Self>) -> String {
        match thunder {
            Some(thunder) => format!(
                "thunder: the owner's three ({}), on voices of their own at full depth; {LEVER}=off for none",
                thunder
                    .sounds
                    .iter()
                    .zip(FILES)
                    .map(|(sound, name)| {
                        let (peak, rms) = sound.levels();
                        format!(
                            "{name} {:.1} s at {} Hz, peak {peak:.2}, rms {rms:.3}",
                            sound.seconds(),
                            sound.rate
                        )
                    })
                    .collect::<Vec<_>>()
                    .join("; ")
            ),
            None if !wanted() => format!("thunder: none ({LEVER}=off)"),
            None => format!(
                "thunder: none: the sounds could not be read from {} ({DIRECTORY_LEVER}=<directory>)",
                directory().display()
            ),
        }
    }

    /// A clap come due, kept for the next sound pass.
    pub fn due(&self, clap: Clap) {
        let mut pending = self.pending.borrow_mut();
        pending.push(clap);
        let excess = pending.len().saturating_sub(KEPT);
        pending.drain(..excess);
    }
}

/// **Where a clap is heard from**: the stroke's bearing, at its distance,
/// from the listener, in the simulation's units and axes.
#[must_use]
pub fn heard_at(listener: Vector3, clap: &Clap) -> Vector3 {
    let (sin, cos) = clap.stroke.bearing.to_radians().sin_cos();
    let reach = clap.stroke.distance * UNITS_PER_METRE;
    Vector3 {
        x: listener.x + sin * reach,
        y: listener.y,
        z: listener.z + cos * reach,
    }
}

impl crate::Client {
    /// **The thunder's pass this frame**: every clap come due since the last
    /// pass, played from its bearing heard from `listener`, and the voices
    /// held while `held`.
    pub(crate) fn hear_thunder(&mut self, listener: Listener, held: bool) {
        self.sound.set_own_held(held);
        let Some(thunder) = self.weather.thunder.as_ref() else {
            return;
        };
        let claps: Vec<Clap> = thunder.pending.borrow_mut().drain(..).collect();
        for clap in claps {
            let Some(sound) = thunder.sounds.get(clap.stroke.variant) else {
                continue;
            };
            let at = heard_at(listener.position, &clap);
            let pan = self
                .sound
                .pan_for(listener.position, listener.heading_degrees, at);
            let voice =
                self.sound
                    .own_play(sound, mercs_audio::Kind::Effects, clap.loudness, pan, held);
            println!(
                "thunder: thunder{} played on voice {voice} at {:.2}, pan {pan}, from {:.0} degrees {:.0} m off",
                clap.stroke.variant + 1,
                clap.loudness,
                clap.stroke.bearing,
                clap.stroke.distance
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::falls::lightning::Stroke;

    fn clap(bearing: f32, distance: f32) -> Clap {
        Clap {
            tick: 0,
            stroke: Stroke {
                start: 0.0,
                pulses: [(0.0, 1.0); 3],
                count: 1,
                distance,
                bearing,
                variant: 0,
            },
            loudness: 1.0,
        }
    }

    /// **A clap is heard from its bearing at its distance**: due "north"
    /// (`+z`) at 0 degrees, `+x` at 90, in units.
    #[test]
    fn a_clap_is_heard_from_its_bearing() {
        let origin = Vector3 {
            x: 100.0,
            y: 50.0,
            z: -20.0,
        };
        let at = heard_at(origin, &clap(0.0, 1_000.0));
        assert!((at.z - (origin.z + 100_000.0)).abs() < 1.0 && (at.x - origin.x).abs() < 1e-3);
        let at = heard_at(origin, &clap(90.0, 600.0));
        assert!((at.x - (origin.x + 60_000.0)).abs() < 1.0 && (at.z - origin.z).abs() < 1.0);
        assert_eq!(at.y, origin.y);
    }

    /// **The owner's three load**, at their own depth and rate, 9.2, 5.5
    /// and 8.9 seconds; and a directory without them loads none.
    #[test]
    fn the_owners_three_load_at_full_depth() {
        let thunder = Thunder::load_from(&directory()).expect("assets/sounds' thunder loads");
        let seconds: Vec<f32> = thunder.sounds.iter().map(OwnSound::seconds).collect();
        assert!((seconds[0] - 9.25).abs() < 0.01, "{seconds:?}");
        assert!((seconds[1] - 5.47).abs() < 0.01, "{seconds:?}");
        assert!((seconds[2] - 8.90).abs() < 0.01, "{seconds:?}");
        assert!(thunder.sounds.iter().all(|s| s.rate == 44_100));
        // Full depth: samples that are not multiples of 256, which an 8-bit
        // voice could not carry.
        assert!(thunder.sounds[0].samples.iter().any(|s| s % 256 != 0));
        assert!(Thunder::load_from(std::path::Path::new("no such directory")).is_none());
        // Kept claps are bounded.
        for _ in 0..20 {
            thunder.due(clap(0.0, 600.0));
        }
        assert_eq!(thunder.pending.borrow().len(), KEPT);
    }
}
