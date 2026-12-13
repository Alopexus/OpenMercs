//! A plain `WAVE` image as the stream's [`BlockDecoder`].
//!
//! **Host work, and a departure from the recovered path, labelled.** The
//! streaming protocol was read on the `SFLX` side only, and the `RIFF` class
//! was recorded as the looping ambient emitter's, handed to the middleware's
//! file-image entry rather than streamed. The crash a toppling Mech makes
//! (`0xEE`) is a one-shot that names a `RIFF` resource, so a one-shot can
//! reach the class too; how the original plays it is not read. This plays
//! the wave's samples through the same double buffer as an `SFLX` stream, in
//! the voice's format — unsigned 8-bit mono — at the file's own rate, which
//! the mixer resamples like any other voice's. A 16-bit sample keeps its
//! high byte; a stereo pair is averaged; the last partial block is padded
//! with silence, a few milliseconds the original's file image would not have.

use mercs_formats::snds::RiffSample;

use crate::{BLOCK_UNIT_BYTES, BlockDecoder, SILENCE};

/// Unsigned 8-bit mono samples, emitted a block at a time.
#[derive(Debug, Clone)]
pub struct PcmBlocks {
    samples: Vec<u8>,
    offset: usize,
    rate: i32,
}

impl PcmBlocks {
    /// The wave's `data` chunk as the voice's format, or `None` for a format
    /// the census does not carry: anything but PCM at 8 or 16 bits in one or
    /// two channels.
    #[must_use]
    pub fn from_riff(content: &[u8], sample: &RiffSample) -> Option<Self> {
        if sample.format_tag != 1 || !matches!(sample.channels, 1 | 2) {
            return None;
        }
        let data = content.get(sample.data_offset..sample.data_offset + sample.data_len)?;
        let channels = usize::from(sample.channels);
        let samples: Vec<u8> = match sample.bits_per_sample {
            8 => data
                .chunks_exact(channels)
                .map(|frame| average(frame.iter().map(|b| i32::from(*b))))
                .collect(),
            16 => data
                .chunks_exact(2 * channels)
                .map(|frame| {
                    average(frame.chunks_exact(2).map(|pair| {
                        let value = i16::from_le_bytes([pair[0], pair[1]]);
                        i32::from((value >> 8) as i8) + 128
                    }))
                })
                .collect(),
            _ => return None,
        };
        Some(Self {
            samples,
            offset: 0,
            rate: i32::try_from(sample.sample_rate).ok()?,
        })
    }

    /// Straight from samples already in the voice's format, at a rate.
    #[must_use]
    pub fn from_samples(samples: Vec<u8>, rate: i32) -> Self {
        Self {
            samples,
            offset: 0,
            rate,
        }
    }

    /// The file's own rate, which the voice is opened at.
    #[must_use]
    pub fn rate(&self) -> i32 {
        self.rate
    }

    /// Samples not yet emitted.
    #[must_use]
    pub fn remaining(&self) -> usize {
        self.samples.len().saturating_sub(self.offset)
    }

    /// Every sample, whatever has been emitted: what a looping voice holds
    /// whole, as the middleware holds a file sample's image.
    #[must_use]
    pub fn samples(&self) -> &[u8] {
        &self.samples
    }
}

/// The mean of one frame's channels, as an unsigned byte.
fn average(values: impl Iterator<Item = i32>) -> u8 {
    let (sum, count) = values.fold((0i32, 0i32), |(s, n), v| (s + v, n + 1));
    if count == 0 {
        return SILENCE;
    }
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    {
        (sum / count).clamp(0, 255) as u8
    }
}

impl BlockDecoder for PcmBlocks {
    fn decode_block(&mut self, out: &mut [u8]) -> bool {
        debug_assert_eq!(out.len(), BLOCK_UNIT_BYTES);
        if self.offset >= self.samples.len() {
            return false;
        }
        let end = (self.offset + out.len()).min(self.samples.len());
        let taken = end - self.offset;
        out[..taken].copy_from_slice(&self.samples[self.offset..end]);
        out[taken..].fill(SILENCE);
        self.offset = end;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn riff(channels: u16, bits: u16, rate: u32, data: &[u8]) -> (Vec<u8>, RiffSample) {
        // Only the fields the conversion reads matter; the header is not
        // re-parsed here.
        let sample = RiffSample {
            declared_size: 0,
            format_tag: 1,
            channels,
            sample_rate: rate,
            byte_rate: 0,
            block_align: 0,
            bits_per_sample: bits,
            data_offset: 4,
            data_len: data.len(),
            data_chunk_count: 1,
            content_len: data.len() + 4,
            trailing_bytes: 0,
        };
        let mut content = vec![0u8; 4];
        content.extend_from_slice(data);
        (content, sample)
    }

    #[test]
    fn eight_bit_mono_passes_through_and_pads_the_last_block() {
        let data: Vec<u8> = (0..130).map(|i| i as u8).collect();
        let (content, sample) = riff(1, 8, 11_025, &data);
        let mut pcm = PcmBlocks::from_riff(&content, &sample).expect("PCM");
        assert_eq!(pcm.rate(), 11_025);
        let mut block = [0u8; BLOCK_UNIT_BYTES];
        assert!(pcm.decode_block(&mut block));
        assert_eq!(&block[..], &data[..128]);
        assert!(pcm.decode_block(&mut block));
        assert_eq!(&block[..2], &[128, 129]);
        assert!(
            block[2..].iter().all(|b| *b == SILENCE),
            "padded with silence"
        );
        assert!(!pcm.decode_block(&mut block), "then exhausted");
        assert_eq!(pcm.remaining(), 0);
    }

    #[test]
    fn sixteen_bit_keeps_the_high_byte_and_stereo_averages() {
        let sixteen: Vec<u8> = [0i16, 16_384, -16_384, 32_767]
            .iter()
            .flat_map(|v| v.to_le_bytes())
            .collect();
        let (content, sample) = riff(1, 16, 22_050, &sixteen);
        let mut pcm = PcmBlocks::from_riff(&content, &sample).expect("PCM");
        let mut block = [0u8; BLOCK_UNIT_BYTES];
        assert!(pcm.decode_block(&mut block));
        assert_eq!(&block[..4], &[128, 192, 64, 255]);
        assert_eq!(pcm.rate(), 22_050);

        let (content, sample) = riff(2, 8, 11_025, &[0, 255, 100, 100, 255, 255]);
        let mut pcm = PcmBlocks::from_riff(&content, &sample).expect("PCM");
        assert!(pcm.decode_block(&mut block));
        assert_eq!(&block[..3], &[127, 100, 255]);
    }

    #[test]
    fn an_unsupported_format_declines() {
        let (content, mut sample) = riff(1, 8, 11_025, &[1, 2, 3]);
        sample.format_tag = 2;
        assert!(PcmBlocks::from_riff(&content, &sample).is_none());
        let (content, sample) = riff(1, 24, 11_025, &[1, 2, 3]);
        assert!(PcmBlocks::from_riff(&content, &sample).is_none());
    }
}
