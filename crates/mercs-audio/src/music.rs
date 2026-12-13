//! The shell music's output queue: decoded frames waiting for the device,
//! and the gain ramp that fades between beds.
//!
//! The decoding lives in the client, because that is where the native
//! decoder is allowed to be. What is here is the part that needs no codec
//! and no device: a queue of stereo frames at one rate, a linear resample on
//! to whatever rate the card asked for, and a gain that moves toward a target
//! rather than jumping.
//!
//! **The ramp is applied here, on the render side, and not to the frames as
//! they are queued.** A fade written into queued samples cannot begin until
//! the samples already queued have played, so music would keep going at full
//! level for the length of the buffer after a briefing started talking. Doing
//! it in `render` means a duck takes effect on the next callback.

use std::collections::VecDeque;

/// Opus decodes at 48 kHz, so everything queued here is at 48 kHz.
pub const RATE: u32 = 48_000;

/// The queue refuses to grow past eight seconds. A feeder that stops being
/// called must not take memory with it, and nothing here needs a long buffer.
const MAX_FRAMES: usize = RATE as usize * 8;

/// Stereo frames waiting for the output device, and the level they play at.
pub struct MusicQueue {
    frames: VecDeque<[f32; 2]>,
    cursor: f64,
    gain: f32,
    target: f32,
    /// How much the gain may move in one second. A fade of `d` seconds is
    /// `1.0 / d`.
    slew: f32,
    /// Frames that were asked for and were not there. A bed that underruns
    /// is audible, so it is counted rather than guessed at.
    starved: u64,
    /// The rate the queued frames are at: [`RATE`] for Opus, a player's own
    /// rip's for the original soundtrack (44.1 kHz, usually).
    rate: u32,
    /// **Held** (the mission music's pause): the output ramps out over
    /// [`HOLD_SECONDS`] and then stops taking frames, so a release goes on
    /// from where it stopped, as the original's `MCI_PAUSE` and
    /// `MCI_RESUME` do. `hold` is the ramp, `1.0` playing.
    held: bool,
    hold: f32,
    /// Frames the output has moved past: what has been heard.
    played: u64,
    /// The output as rendered, interleaved, while capturing: an instrument
    /// (`MERCS_MUSIC_DUMP`).
    capture: Option<Vec<f32>>,
}

/// How long a hold takes to silence the output and a release to bring it
/// back: short enough to read as the CD's pause, long enough not to click.
pub const HOLD_SECONDS: f32 = 0.02;

impl Default for MusicQueue {
    fn default() -> Self {
        Self {
            frames: VecDeque::new(),
            cursor: 0.0,
            gain: 0.0,
            target: 0.0,
            slew: 1.0,
            starved: 0,
            rate: RATE,
            held: false,
            hold: 1.0,
            played: 0,
            capture: None,
        }
    }
}

impl MusicQueue {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Queue decoded frames. Returns how many were taken; a full queue takes
    /// none, which is the feeder's signal to stop decoding for now.
    pub fn push(&mut self, frames: &[[f32; 2]]) -> usize {
        let room = MAX_FRAMES.saturating_sub(self.frames.len());
        let taken = room.min(frames.len());
        self.frames.extend(&frames[..taken]);
        taken
    }

    #[must_use]
    pub fn queued(&self) -> usize {
        self.frames.len()
    }

    #[must_use]
    pub fn room(&self) -> usize {
        MAX_FRAMES.saturating_sub(self.frames.len())
    }

    #[must_use]
    pub fn starved(&self) -> u64 {
        self.starved
    }

    /// Fade toward `target` over `seconds`. Zero seconds sets it outright,
    /// which is what a hard stop wants.
    pub fn fade_to(&mut self, target: f32, seconds: f32) {
        self.target = target.clamp(0.0, 1.0);
        if seconds <= 0.0 {
            self.gain = self.target;
            self.slew = 1.0;
        } else {
            self.slew = 1.0 / seconds;
        }
    }

    #[must_use]
    pub fn gain(&self) -> f32 {
        self.gain
    }

    /// True once the gain has reached its target, which is how a caller
    /// knows a fade-out has finished and the next track may start.
    #[must_use]
    pub fn settled(&self) -> bool {
        (self.gain - self.target).abs() < 1e-4
    }

    /// Drop everything queued. The gain is left alone: a caller that wants
    /// silence fades first and clears afterwards.
    pub fn clear(&mut self) {
        self.frames.clear();
        self.cursor = 0.0;
    }

    /// The rate of the frames pushed from now on. A caller changing source
    /// clears the queue first, so no frame is played at another's rate.
    pub fn set_rate(&mut self, rate: u32) {
        self.rate = if rate == 0 { RATE } else { rate };
    }

    #[must_use]
    pub fn rate(&self) -> u32 {
        self.rate
    }

    /// Hold the output, or let it go on from where it was held.
    pub fn set_held(&mut self, held: bool) {
        self.held = held;
    }

    #[must_use]
    pub fn held(&self) -> bool {
        self.held
    }

    /// Frames the output has moved past since the queue was made.
    #[must_use]
    pub fn played(&self) -> u64 {
        self.played
    }

    /// Start keeping what is rendered, for [`Self::take_capture`].
    pub fn capture(&mut self) {
        self.capture.get_or_insert_with(Vec::new);
    }

    /// What has been rendered since the last take, while capturing.
    pub fn take_capture(&mut self) -> Vec<f32> {
        self.capture
            .as_mut()
            .map(std::mem::take)
            .unwrap_or_default()
    }

    /// Write into an interleaved device buffer, resampling from the queue's
    /// rate to `device_rate` and applying the ramp and the hold.
    ///
    /// The buffer is overwritten, never added to: this queue owns its own
    /// output stream rather than sharing one with the mission's voices.
    pub fn render(&mut self, out: &mut [f32], channels: usize, device_rate: u32) {
        out.fill(0.0);
        if channels == 0 || device_rate == 0 {
            return;
        }
        self.render_frames(out, channels, device_rate);
        if let Some(capture) = self.capture.as_mut() {
            capture.extend_from_slice(out);
        }
    }

    fn render_frames(&mut self, out: &mut [f32], channels: usize, device_rate: u32) {
        let step = f64::from(self.rate) / f64::from(device_rate);
        let per_frame = self.slew / device_rate as f32;
        let hold_step = 1.0 / (HOLD_SECONDS * device_rate as f32);
        for frame in out.chunks_mut(channels) {
            // The ramp moves first, so a gain of zero silences this frame
            // rather than the next one.
            if self.gain < self.target {
                self.gain = (self.gain + per_frame).min(self.target);
            } else if self.gain > self.target {
                self.gain = (self.gain - per_frame).max(self.target);
            }
            // The hold: ramped out, then nothing is taken, so a release
            // plays on from the frame it stopped at.
            if self.held {
                self.hold = (self.hold - hold_step).max(0.0);
                if self.hold <= 0.0 {
                    continue;
                }
            } else {
                self.hold = (self.hold + hold_step).min(1.0);
            }
            // Two frames are needed to interpolate between.
            while self.cursor >= 1.0 && self.frames.len() > 1 {
                self.frames.pop_front();
                self.cursor -= 1.0;
                self.played += 1;
            }
            let Some(&a) = self.frames.front() else {
                self.starved += 1;
                continue;
            };
            let b = self.frames.get(1).copied().unwrap_or(a);
            #[allow(clippy::cast_possible_truncation)]
            let blend = self.cursor as f32;
            for (channel, sample) in frame.iter_mut().enumerate() {
                let side = a[channel.min(1)] + (b[channel.min(1)] - a[channel.min(1)]) * blend;
                *sample = side * self.gain * self.hold;
            }
            self.cursor += step;
            // **The last frame held does not run the cursor on.** With one
            // frame left there is nothing to move to, and a cursor that kept
            // counting skipped that much of whatever was queued next: after
            // a disc loop's wait for its poll, the track came back that far
            // into itself.
            if self.frames.len() <= 1 {
                self.cursor = self.cursor.min(1.0);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tone(frames: usize) -> Vec<[f32; 2]> {
        (0..frames).map(|_| [1.0, -1.0]).collect()
    }

    /// Audit step: 3 tests folded into one; each block is one of them, named in its
    /// assertion messages.
    #[test]
    fn the_push_fixture_holds() {
        // a_full_queue_takes_no_more_and_says_so
        {
            let mut queue = MusicQueue::new();
            assert_eq!(
                queue.push(&tone(1000)),
                1000,
                "a_full_queue_takes_no_more_and_says_so"
            );
            assert_eq!(
                queue.queued(),
                1000,
                "a_full_queue_takes_no_more_and_says_so"
            );
            let overflow = tone(MAX_FRAMES);
            assert_eq!(
                queue.push(&overflow),
                MAX_FRAMES - 1000,
                "a_full_queue_takes_no_more_and_says_so"
            );
            assert_eq!(queue.room(), 0, "a_full_queue_takes_no_more_and_says_so");
            assert_eq!(
                queue.push(&tone(10)),
                0,
                "a_full_queue_takes_no_more_and_says_so"
            );
        }
        // a_capture_keeps_what_was_rendered
        {
            let mut queue = MusicQueue::new();
            queue.push(&tone(64));
            queue.fade_to(1.0, 0.0);
            queue.capture();
            let mut out = vec![0.0; 16];
            queue.render(&mut out, 2, RATE);
            assert_eq!(
                queue.take_capture(),
                out,
                "a_capture_keeps_what_was_rendered"
            );
            assert!(
                queue.take_capture().is_empty(),
                "a_capture_keeps_what_was_rendered"
            );
        }
        // a_mono_device_still_gets_the_left_side
        {
            let mut queue = MusicQueue::new();
            queue.push(&tone(128));
            queue.fade_to(1.0, 0.0);
            let mut out = vec![0.0; 16];
            queue.render(&mut out, 1, RATE);
            assert!(
                out.iter().all(|s| (*s - 1.0).abs() < 1e-6),
                "a_mono_device_still_gets_the_left_side"
            );
        }
    }

    #[test]
    fn a_fade_reaches_its_target_in_the_time_asked_for() {
        let mut queue = MusicQueue::new();
        queue.push(&tone(RATE as usize));
        queue.fade_to(1.0, 0.5);
        assert!(!queue.settled());
        // A quarter of a second in, a half-second fade is about half up.
        let mut out = vec![0.0; RATE as usize / 4 * 2];
        queue.render(&mut out, 2, RATE);
        assert!(
            (queue.gain() - 0.5).abs() < 0.01,
            "gain was {}",
            queue.gain()
        );
        queue.render(&mut out, 2, RATE);
        assert!(queue.settled());
        assert!((queue.gain() - 1.0).abs() < 1e-4);
    }

    /// The reason the ramp is on this side: a duck must be audible in the
    /// next callback, not after the queue drains.
    #[test]
    fn a_hard_stop_silences_frames_that_were_already_queued() {
        let mut queue = MusicQueue::new();
        queue.push(&tone(4096));
        queue.fade_to(1.0, 0.0);
        let mut out = vec![0.0; 64];
        queue.render(&mut out, 2, RATE);
        assert!(out.iter().any(|s| s.abs() > 0.5));

        queue.fade_to(0.0, 0.0);
        queue.render(&mut out, 2, RATE);
        assert!(queue.queued() > 0, "the frames are still queued");
        assert!(
            out.iter().all(|s| s.abs() < 1e-6),
            "silenced without draining"
        );
    }

    #[test]
    fn an_empty_queue_writes_silence_and_counts_the_starvation() {
        let mut queue = MusicQueue::new();
        queue.fade_to(1.0, 0.0);
        let mut out = vec![9.0; 32];
        queue.render(&mut out, 2, RATE);
        assert!(out.iter().all(|s| *s == 0.0));
        assert_eq!(queue.starved(), 16);
    }

    #[test]
    fn a_device_at_another_rate_is_resampled_rather_than_refused() {
        let mut queue = MusicQueue::new();
        queue.push(&tone(RATE as usize));
        queue.fade_to(1.0, 0.0);
        // 44.1 kHz for a tenth of a second consumes about 4,800 of the
        // 48 kHz frames queued.
        let mut out = vec![0.0; 4410 * 2];
        queue.render(&mut out, 2, 44_100);
        let consumed = RATE as usize - queue.queued();
        assert!(
            (4700..=4900).contains(&consumed),
            "consumed {consumed} frames"
        );
        assert_eq!(queue.starved(), 0);
    }

    /// **A hold silences the output and stops taking frames, and a release
    /// goes on from where it stopped**: the mission music's pause.
    #[test]
    fn a_held_queue_goes_quiet_keeps_its_place_and_resumes_there() {
        let mut queue = MusicQueue::new();
        queue.push(&tone(RATE as usize));
        queue.fade_to(1.0, 0.0);
        let mut out = vec![0.0; 960 * 2];
        queue.render(&mut out, 2, RATE);
        let before = queue.played();
        assert!(before > 900);
        queue.set_held(true);
        // The ramp out is 20 ms; a tenth of a second later it is silent.
        let mut out = vec![0.0; 4800 * 2];
        queue.render(&mut out, 2, RATE);
        let held_at = queue.played();
        assert!(held_at - before <= 961, "only the ramp was played");
        queue.render(&mut out, 2, RATE);
        assert!(out.iter().all(|s| *s == 0.0), "silent while held");
        assert_eq!(queue.played(), held_at, "nothing taken while held");
        assert_eq!(queue.starved(), 0, "a hold is not starvation");
        queue.set_held(false);
        queue.render(&mut out, 2, RATE);
        assert!(out.iter().skip(2000).all(|s| s.abs() > 0.99));
        assert!(queue.played() > held_at);
    }

    /// **A queue run down to its last frame picks up the next frames from
    /// their first**, however long it waited: the disc loop's wait.
    #[test]
    fn a_queue_that_waited_on_its_last_frame_starts_the_next_from_its_first() {
        let mut queue = MusicQueue::new();
        queue.push(&[[0.0, 0.0]]);
        queue.fade_to(1.0, 0.0);
        // A second of waiting on the one frame.
        let mut out = vec![0.0; RATE as usize * 2];
        queue.render(&mut out, 2, RATE);
        assert!(out.iter().all(|s| *s == 0.0));
        let ramp: Vec<[f32; 2]> = (1..=100).map(|i| [i as f32 / 100.0; 2]).collect();
        queue.push(&ramp);
        let mut out = vec![0.0; 4];
        queue.render(&mut out, 2, RATE);
        assert_eq!(
            out,
            [0.01, 0.01, 0.02, 0.02],
            "the next frames from their first"
        );
    }

    /// A rip at 44.1 kHz is played at its own rate on a 48 kHz device.
    #[test]
    fn a_queue_at_another_rate_plays_at_that_rate() {
        let mut queue = MusicQueue::new();
        queue.set_rate(44_100);
        queue.push(&tone(44_100));
        queue.fade_to(1.0, 0.0);
        let mut out = vec![0.0; 4800 * 2];
        queue.render(&mut out, 2, RATE);
        let consumed = 44_100 - queue.queued();
        assert!((4350..=4470).contains(&consumed), "consumed {consumed}");
    }
}
