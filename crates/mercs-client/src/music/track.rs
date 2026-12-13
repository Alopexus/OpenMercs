//! One track, decoded as the output needs it.
//!
//! A whole track as 48 kHz stereo floats is about 97 MB for the longest of
//! the eight, so nothing here decodes one up front. The compressed packets
//! stay in memory — 4 MB at most — and a few hundred milliseconds are decoded
//! at a time, on the caller's thread, never on the audio callback's.

use mercs_audio::ogg::{self, OpusStream};

use super::opus::Decoder;

/// One Opus file, open and playing.
pub struct Track {
    stream: OpusStream,
    decoder: Decoder,
    /// The next packet to decode.
    packet: usize,
    /// Interleaved samples decoded and not yet handed out.
    pending: Vec<f32>,
    /// How many frames of `pending` have been taken.
    taken: usize,
    /// Frames of encoder priming still to be discarded, from `OpusHead`.
    skip: u32,
    /// Frames this track plays, from the final granule position. Decoding
    /// the last packet produces more than this, and the excess is padding
    /// the encoder added; playing it back is an audible click on a loop.
    frames: u64,
    /// Frames handed out so far.
    emitted: u64,
    /// The gain the stream asks for, which is 1.0 unless it was encoded with
    /// one.
    gain: f32,
    /// Frames still to be decoded and dropped before anything is handed out
    /// ([`Self::start_at`]); they count as emitted.
    seek: u64,
}

impl Track {
    /// Demux and open a file. The bytes are consumed here and only the
    /// packets are kept.
    pub fn open(bytes: &[u8]) -> Result<Self, String> {
        let stream = ogg::read_opus(bytes).map_err(str::to_string)?;
        let channels = usize::from(stream.head.channels);
        let decoder = Decoder::new(channels)?;
        Ok(Self {
            skip: u32::from(stream.head.pre_skip),
            frames: stream.samples(),
            gain: stream.head.gain(),
            stream,
            decoder,
            packet: 0,
            pending: Vec::new(),
            taken: 0,
            emitted: 0,
            seek: 0,
        })
    }

    /// **Start `seconds` in** rather than at the beginning: the frames before
    /// the mark are decoded and dropped by the next [`Self::fill`] (decoded,
    /// so the decoder reaches the mark with the state the packets before it
    /// leave). A mark past the end is ignored. [`Self::rewind`] undoes it.
    pub fn start_at(&mut self, seconds: f32) {
        // Opus decodes at 48 kHz whatever the source was.
        let frames = (f64::from(seconds.max(0.0)) * 48_000.0) as u64;
        self.seek = if frames < self.frames { frames } else { 0 };
    }

    /// The playing length in seconds, from the container rather than from a
    /// decode.
    #[must_use]
    pub fn seconds(&self) -> f64 {
        self.stream.seconds()
    }

    /// True once every frame the container promised has been handed out.
    #[must_use]
    pub fn finished(&self) -> bool {
        self.emitted >= self.frames
    }

    /// Start again from the beginning, without re-reading the file.
    ///
    /// The decoder is rebuilt rather than reset: a decoder carries the state
    /// of the packets before it, and continuing with it would blend the end
    /// of the track into its own beginning.
    pub fn rewind(&mut self) -> Result<(), String> {
        self.decoder = Decoder::new(usize::from(self.stream.head.channels))?;
        self.packet = 0;
        self.pending.clear();
        self.taken = 0;
        self.skip = u32::from(self.stream.head.pre_skip);
        self.emitted = 0;
        self.seek = 0;
        Ok(())
    }

    /// Append up to `frames` stereo frames to `out`.
    ///
    /// Returns how many were appended, which is fewer than asked for only at
    /// the end of the track.
    pub fn fill(&mut self, out: &mut Vec<[f32; 2]>, frames: usize) -> Result<usize, String> {
        let channels = self.decoder.channels();
        let mut produced = 0usize;
        while produced < frames {
            if self.taken * channels >= self.pending.len() {
                self.pending.clear();
                self.taken = 0;
                let Some(packet) = self.stream.packets.get(self.packet) else {
                    break;
                };
                self.packet += 1;
                self.decoder.decode(packet, &mut self.pending)?;
                // A packet the encoder wrote but the granule position does
                // not reach is padding, and the loop below trims it.
            }
            let available = self.pending.len() / channels - self.taken;
            if available == 0 {
                continue;
            }
            // The encoder's priming is discarded before anything is heard.
            if self.skip > 0 {
                let dropped = available.min(self.skip as usize);
                self.taken += dropped;
                self.skip -= u32::try_from(dropped).expect("at most `available`");
                continue;
            }
            // Then a mark asked for (`start_at`): heard from there on.
            if self.seek > 0 {
                let dropped = available.min(usize::try_from(self.seek).unwrap_or(usize::MAX));
                self.taken += dropped;
                self.emitted += dropped as u64;
                self.seek -= dropped as u64;
                continue;
            }
            let left = self.frames.saturating_sub(self.emitted);
            if left == 0 {
                break;
            }
            let take = available
                .min(frames - produced)
                .min(usize::try_from(left).unwrap_or(usize::MAX));
            for frame in 0..take {
                let at = (self.taken + frame) * channels;
                let left_sample = self.pending[at] * self.gain;
                let right = if channels == 2 {
                    self.pending[at + 1] * self.gain
                } else {
                    left_sample
                };
                out.push([left_sample, right]);
            }
            self.taken += take;
            self.emitted += take as u64;
            produced += take;
        }
        Ok(produced)
    }
}
