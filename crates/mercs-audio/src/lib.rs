//! The audio device boundary: voices, buffers, and the streaming protocol.
//!
//! Authorised by the same reasoning as
//! [ADR 0006](../../../docs/decisions/0006-in-repository-rendering.md), and
//! separated for the same reason `mercs-render` is. The **policy** above this
//! boundary — which request gets a voice, at what rate, and what it displaces —
//! is deterministic and lives in `mercs_sim::audio`. What lives here is the
//! part that talks to a device.
//!
//! There is still no device in this crate. A host supplies one through
//! [`Device`], and the streaming state machine is testable without it, which is
//! the whole point of the split: the five quantities the specification says a
//! reimplementation must reproduce exactly are all above the driver.
//!
//! See `docs/reverse-engineering/audio-middleware-interface.md`.

pub use mercs_sim::audio::{
    Allocation, DEFAULT_PLAYBACK_RATE, PITCH_TABLE, PITCH_TABLE_NATURAL_INDEX, PolicyTable,
    RequestRefused, SoundPolicy, VoiceSlot, classic_allocate, classic_playback_rate,
    classic_request_options,
};

pub mod emitter;
pub mod kind;
pub mod media;
mod mixer;
pub mod music;
pub mod ogg;
pub mod own;
mod pcm;
mod sflx;

pub use kind::{Kind, Levels};
pub use mixer::{
    FIRST_HELD_VOICE, FIRST_OWN_VOICE, HELD_VOICES, MIXER_VOICES, Mixer, WARNING_VOICE,
};
pub use pcm::PcmBlocks;

/// Concurrent voices the recovered mixer runs.
///
/// Whether this is a fixed pool or a cap on a dynamic one is not settled — the
/// slot scan bounds itself with a runtime count field rather than a compiled
/// sixteen — so it is the observed count and not a structural claim.
pub const MAX_VOICES: usize = 16;

/// Buffers per voice.
pub const BUFFERS_PER_VOICE: usize = 2;

/// Bytes per buffer.
pub const BUFFER_BYTES: usize = 8_192;

/// Bytes allocated per voice: **one allocation split in half**, not two.
pub const VOICE_ALLOCATION_BYTES: usize = BUFFER_BYTES * BUFFERS_PER_VOICE;

/// Output bytes one `SFLX` block emits, whatever its rate mode.
pub const BLOCK_UNIT_BYTES: usize = 128;

/// Blocks that fill one buffer.
///
/// A consequence of the container rather than an independent choice: a block
/// emits `BLOCK_UNIT_BYTES` and a buffer holds `BUFFER_BYTES`. Changing either
/// without the other loses the original's refill cadence exactly.
pub const BLOCKS_PER_BUFFER: usize = BUFFER_BYTES / BLOCK_UNIT_BYTES;

/// The sample type every simulation voice is opened with: mono, 8-bit,
/// unsigned.
///
/// Bit 0 selects sample width and bit 1 selects channel count, so zero is
/// unambiguous. The output device is opened in **stereo** at the same rate;
/// that mismatch is real and panning is a middleware service, not a property of
/// the content.
pub const SAMPLE_TYPE_MONO_8: u32 = 0;

/// Silence, for the unsigned 8-bit encoding the decoder produces.
pub const SILENCE: u8 = 0x80;

/// The device a host supplies.
///
/// Every method corresponds to one middleware call the recovered path makes,
/// in the order the protocol makes them. Nothing here decides anything.
pub trait Device {
    /// `AIL_set_sample_type(handle, 0, 0)` — always mono 8-bit unsigned.
    fn set_sample_type(&mut self, voice: usize, sample_type: u32);

    /// `AIL_set_sample_playback_rate(handle, rate)`.
    fn set_playback_rate(&mut self, voice: usize, rate: i32);

    /// Hand a filled buffer to the mixer.
    ///
    /// **A submission of zero length is the end-of-stream signal.** It is not a
    /// flag and not a return code: the voice is not stopped when the decoder
    /// runs out, it is fed an empty buffer. Stopping instead cuts the tail of
    /// the final buffer short, which is audible on every sound that ends.
    ///
    /// `samples` is the **filled prefix**, not the whole buffer: unsigned 8-bit
    /// mono at the rate set by [`Self::set_playback_rate`], and `samples.len()`
    /// is the length the original passes as the middleware call's byte count.
    ///
    /// **This used to take a byte count and not the bytes.** A host cannot be
    /// written against that: it is told which voice, which half and how many,
    /// and never what. The samples live inside [`VoiceStream`], and recovering
    /// the filled prefix from a length delivered by a separate call is not a
    /// boundary anyone can implement against. The count is still here, as the
    /// slice's length, so nothing about the recovered protocol moved.
    fn submit(&mut self, voice: usize, buffer: usize, samples: &[u8]);

    /// Begin playback once both buffers are primed.
    fn start(&mut self, voice: usize);
}

/// The decoder side of the stream.
///
/// Two properties come from the container and are easy to lose here. The
/// predictor **persists across blocks**, so a refill must not restart it — an
/// implementation that decodes each buffer from a fresh decoder produces a
/// click at every buffer boundary. And every block emits exactly
/// [`BLOCK_UNIT_BYTES`], whatever its rate mode, which is what makes
/// [`BLOCKS_PER_BUFFER`] a constant rather than a computation.
pub trait BlockDecoder {
    /// Decode the next block into `out`, which is exactly
    /// [`BLOCK_UNIT_BYTES`] long. Returns false when the stream is exhausted.
    fn decode_block(&mut self, out: &mut [u8]) -> bool;
}

/// Where a voice's stream has got to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StreamState {
    /// Neither buffer has been primed yet.
    Priming,
    /// Both buffers are in flight and the voice is playing.
    Running,
    /// The zero-length submission has been made; the mixer is draining the
    /// last real buffer.
    Ending,
    /// The mixer has drained everything.
    Finished,
}

/// One voice's double buffer.
///
/// The buffers are held as one allocation split in half, as the recovered path
/// allocates them, rather than as two independent ones. That is not a
/// micro-optimisation here — it is recorded because the split is the reason the
/// buffer size and the block unit are not independently choosable.
#[derive(Debug, Clone)]
pub struct VoiceStream {
    voice: usize,
    storage: Vec<u8>,
    state: StreamState,
    /// Which half is filled next.
    next_buffer: usize,
    /// Buffers submitted, including the final zero-length one.
    submissions: u64,
}

impl VoiceStream {
    /// Prepare a voice: one allocation, the sample type, and the rate.
    ///
    /// The rate comes from the caller because the two sources differ — a
    /// one-shot takes the single compiled scalar and the looping ambient
    /// emitter takes a pitch-table entry it chose at random. Deciding it here
    /// would force one of those two to be wrong.
    pub fn new<D: Device + ?Sized>(voice: usize, rate: i32, device: &mut D) -> Self {
        device.set_sample_type(voice, SAMPLE_TYPE_MONO_8);
        device.set_playback_rate(voice, rate);
        Self {
            voice,
            storage: vec![SILENCE; VOICE_ALLOCATION_BYTES],
            state: StreamState::Priming,
            next_buffer: 0,
            submissions: 0,
        }
    }

    #[must_use]
    pub fn state(&self) -> StreamState {
        self.state
    }

    #[must_use]
    pub fn submissions(&self) -> u64 {
        self.submissions
    }

    /// One buffer's worth of storage.
    #[must_use]
    pub fn buffer(&self, index: usize) -> &[u8] {
        let start = index * BUFFER_BYTES;
        &self.storage[start..start + BUFFER_BYTES]
    }

    /// Fill both buffers and start the voice.
    ///
    /// Priming is two fills and *then* the start, in that order. Starting first
    /// plays whatever the allocation happened to contain.
    pub fn prime<D: Device + ?Sized, B: BlockDecoder + ?Sized>(
        &mut self,
        decoder: &mut B,
        device: &mut D,
    ) {
        if self.state != StreamState::Priming {
            return;
        }
        for _ in 0..BUFFERS_PER_VOICE {
            self.fill_and_submit(decoder, device);
        }
        device.start(self.voice);
        if self.state == StreamState::Priming {
            self.state = StreamState::Running;
        }
    }

    /// Handle one buffer-completion callback.
    ///
    /// The buffer that just drained is refilled and resubmitted. When the
    /// decoder has nothing left, the submission is zero-length rather than
    /// absent.
    pub fn on_buffer_complete<D: Device + ?Sized, B: BlockDecoder + ?Sized>(
        &mut self,
        decoder: &mut B,
        device: &mut D,
    ) {
        match self.state {
            StreamState::Running => self.fill_and_submit(decoder, device),
            // The zero-length submission has already gone; this callback is the
            // mixer finishing the last real buffer.
            StreamState::Ending => self.state = StreamState::Finished,
            StreamState::Priming | StreamState::Finished => {}
        }
    }

    /// Decode up to a buffer's worth and submit whatever was produced.
    fn fill_and_submit<D: Device + ?Sized, B: BlockDecoder + ?Sized>(
        &mut self,
        decoder: &mut B,
        device: &mut D,
    ) {
        let buffer = self.next_buffer;
        let start = buffer * BUFFER_BYTES;
        let mut filled = 0usize;

        for block in 0..BLOCKS_PER_BUFFER {
            let at = start + block * BLOCK_UNIT_BYTES;
            let slice = &mut self.storage[at..at + BLOCK_UNIT_BYTES];
            if !decoder.decode_block(slice) {
                // A block that did not decode contributes nothing, and the
                // partial buffer is submitted at the length that did.
                break;
            }
            filled += BLOCK_UNIT_BYTES;
        }

        device.submit(self.voice, buffer, &self.storage[start..start + filled]);
        self.submissions += 1;
        self.next_buffer = (buffer + 1) % BUFFERS_PER_VOICE;

        if filled == 0 {
            self.state = StreamState::Ending;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug, Default, PartialEq, Eq)]
    struct Recorder {
        sample_types: Vec<(usize, u32)>,
        rates: Vec<(usize, i32)>,
        submissions: Vec<(usize, usize, usize)>,
        /// What was actually handed over, which the trait could not carry
        /// before and which no test could therefore assert.
        payloads: Vec<Vec<u8>>,
        starts: Vec<usize>,
    }

    impl Device for Recorder {
        fn set_sample_type(&mut self, voice: usize, sample_type: u32) {
            self.sample_types.push((voice, sample_type));
        }
        fn set_playback_rate(&mut self, voice: usize, rate: i32) {
            self.rates.push((voice, rate));
        }
        fn submit(&mut self, voice: usize, buffer: usize, samples: &[u8]) {
            self.submissions.push((voice, buffer, samples.len()));
            self.payloads.push(samples.to_vec());
        }
        fn start(&mut self, voice: usize) {
            self.starts.push(voice);
        }
    }

    /// The samples that cross the boundary are the decoder's own output.
    ///
    /// This is the assertion the old `submit(voice, buffer, bytes)` signature
    /// made impossible: it proved a call happened with a length, never that the
    /// right bytes went with it. `Blocks` emits a distinguishable constant per
    /// block, so a buffer whose blocks are `1,2,..,64` is a buffer that was
    /// filled in order, from a decoder that was not restarted.
    #[test]
    fn the_submitted_bytes_are_the_decoders_output() {
        let mut device = Recorder::default();
        let mut decoder = Blocks::new(BLOCKS_PER_BUFFER * 2);
        let mut stream = VoiceStream::new(0, DEFAULT_PLAYBACK_RATE, &mut device);
        stream.prime(&mut decoder, &mut device);

        assert_eq!(device.payloads.len(), 2, "two primed buffers");
        for (buffer, payload) in device.payloads.iter().enumerate() {
            assert_eq!(payload.len(), BUFFER_BYTES);
            for block in 0..BLOCKS_PER_BUFFER {
                let expected = (buffer * BLOCKS_PER_BUFFER + block + 1) as u8;
                let at = block * BLOCK_UNIT_BYTES;
                assert!(
                    payload[at..at + BLOCK_UNIT_BYTES]
                        .iter()
                        .all(|b| *b == expected),
                    "buffer {buffer} block {block} should be all {expected}"
                );
            }
        }
    }

    /// The end-of-stream submission carries an empty slice, not a short one.
    #[test]
    fn the_end_of_stream_submission_carries_no_samples() {
        let mut device = Recorder::default();
        // One block short of a full buffer, so the second buffer is partial and
        // the third submission is the zero-length one.
        let mut decoder = Blocks::new(BLOCKS_PER_BUFFER + 1);
        let mut stream = VoiceStream::new(0, DEFAULT_PLAYBACK_RATE, &mut device);
        stream.prime(&mut decoder, &mut device);
        stream.on_buffer_complete(&mut decoder, &mut device);

        let lengths: Vec<usize> = device.payloads.iter().map(Vec::len).collect();
        assert_eq!(
            lengths,
            vec![BUFFER_BYTES, BLOCK_UNIT_BYTES, 0],
            "full, then the partial at its filled length, then empty"
        );
        assert!(device.payloads.last().unwrap().is_empty());
    }

    /// Emits a fixed number of blocks, each a distinguishable constant, and
    /// keeps a counter across calls so a test can prove the decoder was not
    /// restarted between buffers.
    struct Blocks {
        remaining: usize,
        emitted: u8,
    }

    impl Blocks {
        fn new(count: usize) -> Self {
            Self {
                remaining: count,
                emitted: 0,
            }
        }
    }

    impl BlockDecoder for Blocks {
        fn decode_block(&mut self, out: &mut [u8]) -> bool {
            assert_eq!(out.len(), BLOCK_UNIT_BYTES, "a block is one unit");
            if self.remaining == 0 {
                return false;
            }
            self.remaining -= 1;
            self.emitted = self.emitted.wrapping_add(1);
            out.fill(self.emitted);
            true
        }
    }

    #[test]
    fn the_buffer_geometry_follows_from_the_container() {
        assert_eq!(BLOCKS_PER_BUFFER, 64);
        assert_eq!(VOICE_ALLOCATION_BYTES, 16_384);
        assert_eq!(BUFFER_BYTES * BUFFERS_PER_VOICE, VOICE_ALLOCATION_BYTES);
        assert_eq!(BLOCKS_PER_BUFFER * BLOCK_UNIT_BYTES, BUFFER_BYTES);
    }

    /// At the device rate a buffer is about three quarters of a second, so a
    /// voice runs roughly a second and a half ahead of the mixer.
    #[test]
    fn a_voice_runs_about_a_second_and_a_half_ahead() {
        let seconds = VOICE_ALLOCATION_BYTES as f64 / f64::from(DEFAULT_PLAYBACK_RATE);
        assert!((1.4..1.6).contains(&seconds), "{seconds}");
    }

    #[test]
    fn priming_sets_the_format_fills_both_buffers_and_then_starts() {
        let mut device = Recorder::default();
        let mut decoder = Blocks::new(BLOCKS_PER_BUFFER * 2);
        let mut stream = VoiceStream::new(3, DEFAULT_PLAYBACK_RATE, &mut device);

        assert_eq!(device.sample_types, vec![(3, SAMPLE_TYPE_MONO_8)]);
        assert_eq!(device.rates, vec![(3, DEFAULT_PLAYBACK_RATE)]);

        stream.prime(&mut decoder, &mut device);
        assert_eq!(
            device.submissions,
            vec![(3, 0, BUFFER_BYTES), (3, 1, BUFFER_BYTES)]
        );
        assert_eq!(
            device.starts,
            vec![3],
            "started after both fills, not before"
        );
        assert_eq!(stream.state(), StreamState::Running);
    }

    /// The predictor persists across blocks, so a refill must not restart the
    /// decoder. The counter proves the second buffer continued the first.
    #[test]
    fn a_refill_continues_the_decoder_rather_than_restarting_it() {
        let mut device = Recorder::default();
        let mut decoder = Blocks::new(BLOCKS_PER_BUFFER * 2);
        let mut stream = VoiceStream::new(0, DEFAULT_PLAYBACK_RATE, &mut device);
        stream.prime(&mut decoder, &mut device);

        assert_eq!(
            stream.buffer(0)[0],
            1,
            "the first block of the first buffer"
        );
        assert_eq!(
            stream.buffer(1)[0],
            (BLOCKS_PER_BUFFER as u8).wrapping_add(1),
            "the first block of the second buffer continues the count"
        );
    }

    /// End of stream is a **zero-length submission**, not a stop. A voice that
    /// stopped when the decoder ran out would cut the final buffer short.
    #[test]
    fn exhaustion_submits_zero_length_rather_than_stopping() {
        let mut device = Recorder::default();
        // One and a half buffers of content.
        let mut decoder = Blocks::new(BLOCKS_PER_BUFFER + BLOCKS_PER_BUFFER / 2);
        let mut stream = VoiceStream::new(0, DEFAULT_PLAYBACK_RATE, &mut device);
        stream.prime(&mut decoder, &mut device);

        assert_eq!(
            device.submissions,
            vec![(0, 0, BUFFER_BYTES), (0, 1, BUFFER_BYTES / 2)],
            "the partial buffer goes at the length it filled"
        );
        assert_eq!(stream.state(), StreamState::Running);

        // The next callback finds nothing left and submits zero.
        stream.on_buffer_complete(&mut decoder, &mut device);
        assert_eq!(device.submissions.last(), Some(&(0, 0, 0)));
        assert_eq!(stream.state(), StreamState::Ending);

        // And the voice is not finished until the mixer drains what it has.
        stream.on_buffer_complete(&mut decoder, &mut device);
        assert_eq!(stream.state(), StreamState::Finished);
        assert_eq!(
            device.submissions.len(),
            3,
            "nothing is submitted after the zero-length one"
        );
    }

    #[test]
    fn buffers_alternate() {
        let mut device = Recorder::default();
        let mut decoder = Blocks::new(BLOCKS_PER_BUFFER * 6);
        let mut stream = VoiceStream::new(0, DEFAULT_PLAYBACK_RATE, &mut device);
        stream.prime(&mut decoder, &mut device);
        for _ in 0..4 {
            stream.on_buffer_complete(&mut decoder, &mut device);
        }
        let order: Vec<usize> = device
            .submissions
            .iter()
            .map(|(_, buffer, _)| *buffer)
            .collect();
        assert_eq!(order, vec![0, 1, 0, 1, 0, 1]);
    }

    /// An emitter takes its rate from the pitch table; a one-shot takes the
    /// compiled scalar. The stream is told which, because deciding here would
    /// force one of the two to be wrong.
    #[test]
    fn an_emitter_can_be_opened_at_a_pitch_table_rate() {
        let mut device = Recorder::default();
        let stream = VoiceStream::new(1, PITCH_TABLE[0], &mut device);
        assert_eq!(device.rates, vec![(1, 9_922)]);
        assert_eq!(stream.state(), StreamState::Priming);
        assert_eq!(
            PITCH_TABLE[PITCH_TABLE_NATURAL_INDEX], DEFAULT_PLAYBACK_RATE,
            "and index five is the rate a one-shot uses"
        );
    }

    /// The allocation is silence-filled, so a voice started before its first
    /// fill plays nothing rather than whatever the heap held.
    #[test]
    fn the_allocation_starts_as_silence() {
        let mut device = Recorder::default();
        let stream = VoiceStream::new(0, DEFAULT_PLAYBACK_RATE, &mut device);
        assert!(stream.buffer(0).iter().all(|byte| *byte == SILENCE));
        assert!(stream.buffer(1).iter().all(|byte| *byte == SILENCE));
    }
}
