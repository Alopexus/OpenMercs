//! **The project's own sounds, at full depth** (W8): sounds this project
//! ships, not the archive's — the owner's three thunder claps (supplied
//! 2026-10-15, `assets/sounds/`) are the first.
//!
//! **Host work, a departure labelled.** Every simulation voice is opened
//! mono, unsigned 8-bit (`AIL_set_sample_type(handle, 0, 0)`, `0x1000647D`),
//! and the archive's sounds are authored for it: every `SFLX` decodes to
//! unsigned bytes and every shipped `RIFF` is 8-bit mono at 11,025 Hz. A
//! nine-second roll of thunder recorded at 16 bits keeps its quiet tail and
//! its rumble only at its own depth, so the project's own sounds play on
//! voices of their own ([`OWN_VOICES`]) as signed 16-bit samples at the
//! file's rate, the way the mission music plays at full depth. **The
//! archive's sounds are untouched**: they keep the 8-bit voices, the
//! stream and the mixer's 8-bit path exactly as before (the archive-backed
//! `an_archive_sounds_samples_and_mix_are_unchanged` holds their samples
//! and mix to digests taken before this path existed).

use std::sync::Arc;

use mercs_formats::snds::{self, SndsResource};

/// **Voices for the project's own sounds**, after the one-shots' sixteen
/// and the sound tasks' eight, so neither a fight's sounds nor the loops
/// can take one, and none of these can take theirs. Three: thunder comes at
/// most one clap a stroke, a stroke at most one a twelve-second window, a
/// clap as late as eighteen seconds after its flash and nine seconds long,
/// so no more than three can sound at once; a fourth would take the one
/// with the least left to play.
pub const OWN_VOICES: usize = 3;

/// A sound of the project's own, decoded whole: signed 16-bit mono samples
/// at a rate.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OwnSound {
    pub samples: Arc<[i16]>,
    pub rate: u32,
}

impl OwnSound {
    /// **A `WAVE` file, at its own depth**: PCM at 8 or 16 bits in one or
    /// two channels (a pair averaged, an 8-bit sample widened), or `None`
    /// for any other.
    #[must_use]
    pub fn from_wav(bytes: &[u8]) -> Option<Self> {
        let SndsResource::Riff(sample) = snds::parse(bytes).ok()? else {
            return None;
        };
        if sample.format_tag != 1 || !matches!(sample.channels, 1 | 2) || sample.sample_rate == 0 {
            return None;
        }
        let data = bytes.get(sample.data_offset..sample.data_offset + sample.data_len)?;
        let channels = usize::from(sample.channels);
        let samples: Vec<i16> = match sample.bits_per_sample {
            16 => data
                .chunks_exact(2 * channels)
                .map(|frame| {
                    let sum: i32 = frame
                        .chunks_exact(2)
                        .map(|pair| i32::from(i16::from_le_bytes([pair[0], pair[1]])))
                        .sum();
                    (sum / channels as i32) as i16
                })
                .collect(),
            8 => data
                .chunks_exact(channels)
                .map(|frame| {
                    let sum: i32 = frame.iter().map(|b| (i32::from(*b) - 128) << 8).sum();
                    (sum / channels as i32) as i16
                })
                .collect(),
            _ => return None,
        };
        Some(Self {
            samples: samples.into(),
            rate: sample.sample_rate,
        })
    }

    /// Its length in seconds.
    #[must_use]
    pub fn seconds(&self) -> f32 {
        self.samples.len() as f32 / self.rate as f32
    }

    /// The largest sample's share of full scale, and the root mean square.
    #[must_use]
    pub fn levels(&self) -> (f32, f32) {
        let peak = self
            .samples
            .iter()
            .map(|s| i32::from(*s).unsigned_abs())
            .max()
            .unwrap_or(0);
        let sum: f64 = self.samples.iter().map(|s| f64::from(*s).powi(2)).sum();
        let rms = (sum / self.samples.len().max(1) as f64).sqrt();
        (peak as f32 / 32_768.0, (rms / 32_768.0) as f32)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wav(channels: u16, bits: u16, rate: u32, data: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend_from_slice(b"RIFF");
        out.extend_from_slice(&(36 + data.len() as u32).to_le_bytes());
        out.extend_from_slice(b"WAVEfmt ");
        out.extend_from_slice(&16u32.to_le_bytes());
        out.extend_from_slice(&1u16.to_le_bytes());
        out.extend_from_slice(&channels.to_le_bytes());
        out.extend_from_slice(&rate.to_le_bytes());
        let align = channels * bits / 8;
        out.extend_from_slice(&(rate * u32::from(align)).to_le_bytes());
        out.extend_from_slice(&align.to_le_bytes());
        out.extend_from_slice(&bits.to_le_bytes());
        out.extend_from_slice(b"data");
        out.extend_from_slice(&(data.len() as u32).to_le_bytes());
        out.extend_from_slice(data);
        out
    }

    /// **A 16-bit sample keeps every bit**, where the archive's path keeps
    /// its high byte: a sample of 1 stays 1.
    #[test]
    fn sixteen_bits_are_kept_whole() {
        let values = [0i16, 1, -1, 300, -32_768, 32_767];
        let data: Vec<u8> = values.iter().flat_map(|v| v.to_le_bytes()).collect();
        let sound = OwnSound::from_wav(&wav(1, 16, 44_100, &data)).expect("a sound");
        assert_eq!(&sound.samples[..], &values);
        assert_eq!(sound.rate, 44_100);
        let (peak, _) = sound.levels();
        assert_eq!(peak, 1.0);
    }

    #[test]
    fn a_pair_is_averaged_and_eight_bits_are_widened() {
        let data: Vec<u8> = [100i16, 300, -4, 4]
            .iter()
            .flat_map(|v| v.to_le_bytes())
            .collect();
        let sound = OwnSound::from_wav(&wav(2, 16, 22_050, &data)).expect("a sound");
        assert_eq!(&sound.samples[..], &[200, 0]);
        let sound = OwnSound::from_wav(&wav(1, 8, 11_025, &[128, 255, 0])).expect("a sound");
        assert_eq!(&sound.samples[..], &[0, 127 << 8, -128 << 8]);
        assert!(OwnSound::from_wav(&wav(1, 24, 11_025, &[0, 0, 0])).is_none());
        assert!(OwnSound::from_wav(b"SFLX....").is_none());
    }
}
