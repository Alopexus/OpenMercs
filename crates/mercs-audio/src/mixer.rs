//! A software mixer behind the [`Device`] boundary.
//!
//! **Host work, not a recovery.** The original hands its filled buffers to
//! Miles, and everything Miles does with them — summing sixteen voices,
//! resampling each to the device's rate, clipping — is on the far side of the
//! boundary `docs/reverse-engineering/audio-middleware-interface.md` draws.
//! This is the smallest thing that turns the recovered protocol into sound:
//! each voice's submitted buffers are queued in order, the output callback
//! reads every playing voice at its own rate, sums them, clips, and writes the
//! same sample to every channel. Nothing here is asserted to be what Miles did.
//!
//! The one contract that matters is the protocol's: a buffer that drains is a
//! completion the host answers by refilling, and a zero-length submission
//! ends the voice after the last real buffer has played out in full.

use std::collections::VecDeque;
use std::sync::Arc;

use crate::{
    Device, MAX_VOICES, SILENCE,
    emitter::EMITTER_SLOTS,
    kind::{Heard, Kind, Levels},
    own::OWN_VOICES,
};

/// Every voice the mixer holds: the [`MAX_VOICES`] the one-shot policy
/// allocates, then the [`EMITTER_SLOTS`] the sound tasks' runner holds, at
/// indices `MAX_VOICES..` (the original's slots 8 to 15; see
/// [`crate::emitter`]), the [`WARNING_VOICE`], then the [`OWN_VOICES`] the project's own sounds
/// play on, at [`FIRST_OWN_VOICE`]`..` (see [`crate::own`]), then the
/// [`HELD_VOICES`] a sound library's held loops play on, at
/// [`FIRST_HELD_VOICE`]`..`.
pub const MIXER_VOICES: usize = FIRST_HELD_VOICE + HELD_VOICES;

/// The local player's warning cannot be stolen by a one-shot or a library loop.
pub const WARNING_VOICE: usize = MAX_VOICES + EMITTER_SLOTS;

/// The index of the first voice for the project's own sounds.
pub const FIRST_OWN_VOICE: usize = WARNING_VOICE + 1;

/// **Voices for a sound library's held loops** (ADR 0275): a machine gun's
/// burst, the player's jump jets and their tail, a burning wreck's fire.
/// Their own, after the project's own sounds, so a loop takes no voice of
/// the recovered sixteen and none of theirs can take a loop's. Sixteen
/// (eight until lane sfxc, 2026-12-12): a few machine guns, the jets and
/// their tail, the nearest fires, and the nearest vehicles' engines and
/// placed sound tasks (at most six, `mercs-client`'s `PLACED_MOST`). An idle
/// voice costs the render one test a frame; a sounding one its sample.
pub const HELD_VOICES: usize = 16;

/// The index of the first voice for the held loops.
pub const FIRST_HELD_VOICE: usize = FIRST_OWN_VOICE + OWN_VOICES;

/// The most a sound library's sample may be lifted over full level, `+12`
/// dB ([`Mixer::play_library`]).
pub const LIBRARY_GAIN_MAX: f32 = 4.0;

/// One voice as the mixer plays it.
#[derive(Debug, Clone)]
struct MixerVoice {
    /// Samples a second, from [`Device::set_playback_rate`].
    rate: i32,
    /// Submitted buffers in order. An empty one is the end-of-stream marker.
    queue: VecDeque<Vec<u8>>,
    /// Set by [`Device::start`]; cleared when the stream ends or is stopped.
    playing: bool,
    /// Read position within the front buffer, in samples, fractional.
    cursor: f64,
    /// Real buffers drained since the host last took them.
    completed: u32,
    /// The voice's level, `0..=1`; what the slot's volume becomes.
    gain: f32,
    /// Where the voice sits between the left channel (`0`) and the right
    /// (`1`); what the slot's pan becomes.
    pan: f32,
    /// **Plays its front buffer over and over** rather than draining it:
    /// the sound task's file sample at a loop count of zero
    /// (`AIL_set_sample_loop_count(handle, 0)`, `0x100074C8`).
    looping: bool,
    /// **Held on its own**, as [`Mixer::set_paused`] holds them all: silent
    /// and keeping its place.
    held: bool,
    /// **A sound of the project's own, whole, at full depth**: signed
    /// 16-bit samples played once from the start at the voice's rate, in
    /// place of the queue (see [`crate::own`]). `None` on every voice the
    /// archive's sounds play on, whose 8-bit path is untouched.
    wide: Option<Arc<[i16]>>,
    /// **The right channel of a stereo sound**, beside [`Self::wide`]'s
    /// left, the same length: played unplaced, each channel to its own side
    /// at the voice's gain (ADR 0275: what the pilot hears from his own
    /// cockpit). `None` for a mono sound.
    right: Option<Arc<[i16]>>,
    /// **Where a held loop goes round from**, a sample of [`Self::wide`]:
    /// past its last sample the voice plays on from here rather than ending.
    loop_start: Option<usize>,
    /// How many times the voice has gone round from its loop start.
    wraps: u32,
    /// **A release in progress**: the seconds left of its fade and the
    /// fade's whole length. The voice falls idle at its end.
    release: Option<(f32, f32)>,
    /// What kind of sound it is, and the player's level for it.
    heard: Heard,
}

impl MixerVoice {
    fn idle() -> Self {
        Self {
            rate: crate::DEFAULT_PLAYBACK_RATE,
            queue: VecDeque::new(),
            playing: false,
            cursor: 0.0,
            completed: 0,
            gain: 1.0,
            pan: 0.5,
            looping: false,
            held: false,
            wide: None,
            right: None,
            loop_start: None,
            wraps: 0,
            release: None,
            heard: Heard::new(Kind::Effects),
        }
    }

    /// The left and right weights the pan gives: full on both at the centre,
    /// one channel fading to nothing at either end. **Host work**: the
    /// middleware's own pan curve is not read.
    fn weights(&self) -> (f32, f32) {
        let left = (2.0 * (1.0 - self.pan)).min(1.0);
        let right = (2.0 * self.pan).min(1.0);
        (self.gain * left, self.gain * right)
    }
}

/// Sixteen voices, and the sound tasks' eight, summed into an interleaved
/// stream.
#[derive(Debug, Clone)]
pub struct Mixer {
    voices: Vec<MixerVoice>,
    /// Frames rendered, and of those the frames whose sum left `-1..=1` on
    /// either channel and was clipped: an instrument for how saturated the
    /// mix is, host work like the mix itself.
    rendered_frames: u64,
    clipped_frames: u64,
    /// When set, every rendered sample is appended here for a host to
    /// drain: an instrument for listening to what reached the device.
    capture: Option<Vec<f32>>,
    /// **Held**: every voice keeps its place and the output is silence, so a
    /// clip playing when the mission holds resumes where it stopped when the
    /// hold ends. No buffer drains, so no completion is owed meanwhile.
    paused: bool,
    /// The player's level for each kind of sound.
    levels: Levels,
}

impl Default for Mixer {
    fn default() -> Self {
        Self::new()
    }
}

impl Mixer {
    #[must_use]
    pub fn new() -> Self {
        Self {
            voices: (0..MIXER_VOICES).map(|_| MixerVoice::idle()).collect(),
            rendered_frames: 0,
            clipped_frames: 0,
            capture: None,
            paused: false,
            levels: Levels::default(),
        }
    }

    /// The player's levels, heard at once in every voice sounding.
    pub fn set_levels(&mut self, levels: Levels) {
        self.levels = levels;
    }

    /// What kind of sound a voice fed through [`Device`] plays, named with
    /// its gain as it is opened. [`Self::play_wide`] and the others that
    /// start a whole sound take theirs.
    pub fn set_kind(&mut self, voice: usize, kind: Kind) {
        if let Some(v) = self.voices.get_mut(voice) {
            v.heard = Heard::new(kind);
        }
    }

    /// Hold every voice where it is, or let them go on.
    pub fn set_paused(&mut self, paused: bool) {
        self.paused = paused;
    }

    /// Whether the voices are held.
    #[must_use]
    pub fn paused(&self) -> bool {
        self.paused
    }

    /// Loop a voice's front buffer for as long as it plays, or let it
    /// drain as every other voice does.
    pub fn set_looping(&mut self, voice: usize, looping: bool) {
        if let Some(v) = self.voices.get_mut(voice) {
            v.looping = looping;
        }
    }

    /// Hold one voice where it is, silent, or let it go on: the sound
    /// tasks' hold, which follows the mission's and the window's focus
    /// rather than [`Self::set_paused`]'s.
    pub fn set_held(&mut self, voice: usize, held: bool) {
        if let Some(v) = self.voices.get_mut(voice) {
            v.held = held;
        }
    }

    /// **Play a sound of the project's own** on `voice`, once, from its
    /// start: signed 16-bit samples at `rate`, at a level (`0..=1`) and a
    /// pan (`0` left to `1` right). Whatever the voice held is dropped.
    pub fn play_wide(
        &mut self,
        voice: usize,
        kind: Kind,
        samples: Arc<[i16]>,
        rate: i32,
        gain: f32,
        pan: f32,
    ) {
        if let Some(v) = self.voices.get_mut(voice) {
            *v = MixerVoice::idle();
            v.heard = Heard::new(kind);
            v.rate = rate;
            v.gain = gain.clamp(0.0, 1.0);
            v.pan = pan.clamp(0.0, 1.0);
            v.playing = !samples.is_empty();
            v.wide = Some(samples);
        }
    }

    /// **Play a sound library's sample** on a one-shot voice (ADR 0208):
    /// as [`Self::play_wide`], at a gain that may lift it over full level
    /// up to [`LIBRARY_GAIN_MAX`], the pool's gain over the placement's.
    pub fn play_library(
        &mut self,
        voice: usize,
        kind: Kind,
        samples: Arc<[i16]>,
        rate: i32,
        gain: f32,
        pan: f32,
    ) {
        self.play_wide(voice, kind, samples, rate, 1.0, pan);
        if let Some(v) = self.voices.get_mut(voice) {
            v.gain = gain.clamp(0.0, LIBRARY_GAIN_MAX);
        }
    }

    /// **Play a sound library's held loop** on `voice` (ADR 0275): as
    /// [`Self::play_library`], and with `right` a stereo sound's right
    /// channel (`samples` its left), and with `loop_start` going round from
    /// that sample past the last rather than ending, until
    /// [`Self::release`].
    #[allow(clippy::too_many_arguments)]
    pub fn play_held(
        &mut self,
        voice: usize,
        kind: Kind,
        samples: Arc<[i16]>,
        right: Option<Arc<[i16]>>,
        rate: i32,
        gain: f32,
        pan: f32,
        loop_start: Option<usize>,
    ) {
        let length = samples.len();
        self.play_library(voice, kind, samples, rate, gain, pan);
        if let Some(v) = self.voices.get_mut(voice) {
            v.right = right.filter(|right| right.len() == length);
            v.loop_start = loop_start.filter(|start| *start < length);
        }
    }

    /// **Let a playing voice go over `seconds`**: its level falls to
    /// nothing along a raised cosine and the voice falls idle, so a loop
    /// stops without a click. A voice already releasing keeps its own fade.
    pub fn release(&mut self, voice: usize, seconds: f32) {
        if let Some(v) = self.voices.get_mut(voice)
            && v.playing
            && v.release.is_none()
        {
            let seconds = seconds.max(0.001);
            v.release = Some((seconds, seconds));
        }
    }

    /// Whether the voice is releasing.
    #[must_use]
    pub fn releasing(&self, voice: usize) -> bool {
        self.voices.get(voice).is_some_and(|v| v.release.is_some())
    }

    /// How many times a held loop has gone round from its loop start.
    #[must_use]
    pub fn wraps(&self, voice: usize) -> u32 {
        self.voices.get(voice).map_or(0, |v| v.wraps)
    }

    /// Set a library voice's level, `0..=`[`LIBRARY_GAIN_MAX`].
    pub fn set_library_gain(&mut self, voice: usize, gain: f32) {
        if let Some(v) = self.voices.get_mut(voice) {
            v.gain = gain.clamp(0.0, LIBRARY_GAIN_MAX);
        }
    }

    /// Start keeping every rendered sample until [`Self::take_capture`].
    pub fn capture(&mut self) {
        self.capture = Some(Vec::new());
    }

    /// The samples rendered since the last take, interleaved as rendered.
    #[must_use]
    pub fn take_capture(&mut self) -> Vec<f32> {
        self.capture
            .as_mut()
            .map(std::mem::take)
            .unwrap_or_default()
    }

    /// Frames rendered so far, and how many of them clipped.
    #[must_use]
    pub fn clipping(&self) -> (u64, u64) {
        (self.rendered_frames, self.clipped_frames)
    }

    /// Whether the voice has been started and not yet ended or stopped.
    #[must_use]
    pub fn is_playing(&self, voice: usize) -> bool {
        self.voices.get(voice).is_some_and(|v| v.playing)
    }

    /// Buffers the voice holds that have not drained, the end marker
    /// included.
    #[must_use]
    pub fn queued(&self, voice: usize) -> usize {
        self.voices.get(voice).map_or(0, |v| v.queue.len())
    }

    /// Samples the voice has left to play of what it holds: everything
    /// queued less the front buffer's cursor. What a voice stands to lose
    /// if it is taken now; the host's yield rule reads it.
    #[must_use]
    pub fn remaining_samples(&self, voice: usize) -> f64 {
        self.voices.get(voice).map_or(0.0, |v| {
            let queued: usize = match &v.wide {
                Some(wide) if v.playing => wide.len(),
                Some(_) => 0,
                None => v.queue.iter().map(Vec::len).sum(),
            };
            (queued as f64 - v.cursor).max(0.0)
        })
    }

    /// Silence a voice at once and drop everything it had queued: what a
    /// stolen slot does to its resident.
    pub fn stop(&mut self, voice: usize) {
        if let Some(v) = self.voices.get_mut(voice) {
            *v = MixerVoice::idle();
        }
    }

    /// How many real buffers each voice drained since the last call, which
    /// is how many completion callbacks the host owes its stream. The end
    /// marker is not a buffer and is not counted.
    #[must_use]
    pub fn take_completions(&mut self) -> [u32; MAX_VOICES] {
        let mut out = [0; MAX_VOICES];
        for (voice, slot) in self.voices.iter_mut().take(MAX_VOICES).enumerate() {
            out[voice] = std::mem::take(&mut slot.completed);
        }
        out
    }

    /// Set a voice's level, `0..=1`, as the slot's volume is set on the
    /// sample after each refill (`0x1000647D`).
    pub fn set_gain(&mut self, voice: usize, gain: f32) {
        if let Some(v) = self.voices.get_mut(voice) {
            v.gain = gain.clamp(0.0, 1.0);
        }
    }

    /// Set where a voice sits between the channels, `0` left to `1` right,
    /// as the slot's pan is set on the sample (`0x1000642F`).
    pub fn set_pan(&mut self, voice: usize, pan: f32) {
        if let Some(v) = self.voices.get_mut(voice) {
            v.pan = pan.clamp(0.0, 1.0);
        }
    }

    /// Sum every playing voice into `out`, interleaved over `channels`, at
    /// `output_rate` samples a second per channel. Each voice is read at its
    /// own rate with linear interpolation inside a buffer, the 8-bit
    /// unsigned samples centred on [`SILENCE`], weighted by its gain and its
    /// pan, and each channel's sum clipped to `-1..=1`. The first channel is
    /// the left, the second the right, and any further channel takes the
    /// two's mean.
    pub fn render(&mut self, out: &mut [f32], channels: usize, output_rate: u32) {
        if self.paused {
            out.fill(0.0);
            return;
        }
        let channels = channels.max(1);
        let output_rate = f64::from(output_rate.max(1));
        for frame in out.chunks_mut(channels) {
            let (mut left, mut right) = (0.0f32, 0.0f32);
            for voice in &mut self.voices {
                if let Some((l_sample, r_sample)) = voice_frame(voice, output_rate) {
                    let (l, r) = voice.weights();
                    let level = voice.heard.step(&self.levels, output_rate);
                    left += l_sample * l * level;
                    right += r_sample * r * level;
                }
            }
            self.rendered_frames += 1;
            if !(-1.0..=1.0).contains(&left) || !(-1.0..=1.0).contains(&right) {
                self.clipped_frames += 1;
            }
            let (left, right) = (left.clamp(-1.0, 1.0), right.clamp(-1.0, 1.0));
            for (index, channel) in frame.iter_mut().enumerate() {
                *channel = match (channels, index) {
                    (1, _) => (left + right) * 0.5,
                    (_, 0) => left,
                    (_, 1) => right,
                    _ => (left + right) * 0.5,
                };
            }
            if let Some(capture) = self.capture.as_mut() {
                capture.extend_from_slice(frame);
            }
        }
    }
}

/// One output frame of one voice, left and right before its weights,
/// advancing it, or `None` while it has nothing to play: a mono voice's one
/// sample on both sides, a stereo voice's two, under a release's fade.
fn voice_frame(voice: &mut MixerVoice, output_rate: f64) -> Option<(f32, f32)> {
    let fade = match voice.release {
        Some((left, total)) if voice.playing && !voice.held => {
            #[allow(clippy::cast_possible_truncation)]
            let step = (1.0 / output_rate) as f32;
            if left <= step * 0.5 {
                *voice = MixerVoice::idle();
                return None;
            }
            voice.release = Some((left - step, total));
            0.5 + 0.5 * (std::f32::consts::PI * (1.0 - left / total)).cos()
        }
        _ => 1.0,
    };
    if !voice.playing || voice.held {
        return None;
    }
    if voice.wide.is_some() {
        return wide_frame(voice, output_rate).map(|(l, r)| (l * fade, r * fade));
    }
    voice_sample(voice, output_rate).map(|sample| (sample * fade, sample * fade))
}

/// The sample at the fractional position `at` of a 16-bit sound: the next
/// sample after the last is the loop start's, or the last again. `None`
/// past its end.
fn interpolate(samples: &[i16], at: f64, loop_start: Option<usize>) -> Option<f32> {
    let index = at.floor();
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let i = index as usize;
    let here = f32::from(*samples.get(i)?) / 32_768.0;
    let next = samples
        .get(i + 1)
        .or_else(|| loop_start.and_then(|start| samples.get(start)))
        .map_or(here, |s| f32::from(*s) / 32_768.0);
    #[allow(clippy::cast_possible_truncation)]
    let fraction = (at - index) as f32;
    Some(here + (next - here) * fraction)
}

/// One output frame of one voice, advancing it, or `None` while it has
/// nothing to play.
fn voice_sample(voice: &mut MixerVoice, output_rate: f64) -> Option<f32> {
    if !voice.playing || voice.held {
        return None;
    }
    if voice.wide.is_some() {
        return wide_sample(voice, output_rate);
    }
    let front = voice.queue.front()?;
    if front.is_empty() {
        // The end marker at the front: the last real buffer has played out.
        voice.queue.pop_front();
        voice.playing = false;
        voice.cursor = 0.0;
        return None;
    }
    let index = voice.cursor.floor();
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let at = index as usize;
    let fraction = (voice.cursor - index) as f32;
    let here = centred(front[at.min(front.len() - 1)]);
    let next = match front.get(at + 1) {
        Some(b) => centred(*b),
        // A loop's last sample leads into its first.
        None if voice.looping => centred(front[0]),
        None => here,
    };
    let sample = here + (next - here) * fraction;

    voice.cursor += f64::from(voice.rate.max(1)) / output_rate;
    let length = front.len() as f64;
    if voice.looping && voice.cursor >= length {
        // Round again from the start, the fraction carried across.
        voice.cursor %= length;
    } else if voice.cursor >= length {
        voice.cursor -= length;
        voice.queue.pop_front();
        voice.completed += 1;
        // A queue that ran dry is silence until the refill arrives; the
        // cursor keeps whatever fraction it carried across.
        if voice.queue.is_empty() {
            voice.cursor = 0.0;
        }
    }
    Some(sample)
}

/// One output frame of a voice playing a sound of the project's own, at
/// full depth, advancing it; at its end the voice falls idle. Read with the
/// same linear interpolation as an 8-bit voice.
fn wide_sample(voice: &mut MixerVoice, output_rate: f64) -> Option<f32> {
    wide_frame(voice, output_rate).map(|(left, _)| left)
}

/// One output frame of a full-depth voice, left and right (a mono sound's
/// one sample on both), advancing it; a held loop goes round from its loop
/// start past its last sample, anything else falls idle at its end.
fn wide_frame(voice: &mut MixerVoice, output_rate: f64) -> Option<(f32, f32)> {
    let length = voice.wide.as_ref()?.len();
    if let Some(start) = voice.loop_start
        && voice.cursor >= length as f64
    {
        // **Round again from the loop start**, the fraction carried across:
        // the held loop's file ends where its loop start's sample follows.
        voice.cursor -= (length - start) as f64;
        voice.wraps += 1;
    }
    let at = voice.cursor;
    let wide = voice.wide.as_ref()?;
    let Some(left) = interpolate(wide, at, voice.loop_start) else {
        voice.playing = false;
        voice.wide = None;
        voice.right = None;
        voice.loop_start = None;
        voice.cursor = 0.0;
        return None;
    };
    let right = voice
        .right
        .as_ref()
        .and_then(|right| interpolate(right, at, voice.loop_start))
        .unwrap_or(left);
    voice.cursor += f64::from(voice.rate.max(1)) / output_rate;
    Some((left, right))
}

/// An 8-bit unsigned sample as a signed fraction.
fn centred(byte: u8) -> f32 {
    (f32::from(byte) - f32::from(SILENCE)) / 128.0
}

impl Device for Mixer {
    fn set_sample_type(&mut self, _voice: usize, sample_type: u32) {
        debug_assert_eq!(
            sample_type,
            crate::SAMPLE_TYPE_MONO_8,
            "every simulation voice is mono 8-bit unsigned"
        );
    }

    fn set_playback_rate(&mut self, voice: usize, rate: i32) {
        if let Some(v) = self.voices.get_mut(voice) {
            v.rate = rate;
        }
    }

    fn submit(&mut self, voice: usize, _buffer: usize, samples: &[u8]) {
        if let Some(v) = self.voices.get_mut(voice) {
            v.queue.push_back(samples.to_vec());
        }
    }

    fn start(&mut self, voice: usize) {
        if let Some(v) = self.voices.get_mut(voice) {
            v.playing = true;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::DEFAULT_PLAYBACK_RATE;

    const RATE: u32 = 11_025;

    fn voice(mixer: &mut Mixer, index: usize, buffers: &[&[u8]]) {
        mixer.set_sample_type(index, crate::SAMPLE_TYPE_MONO_8);
        mixer.set_playback_rate(index, DEFAULT_PLAYBACK_RATE);
        for (slot, buffer) in buffers.iter().enumerate() {
            mixer.submit(index, slot % 2, buffer);
        }
        mixer.start(index);
    }

    /// **A held mixer is silent and keeps every voice's place**: nothing
    /// drains while it is held, and on release the voice plays on from the
    /// sample it stopped at.
    #[test]
    fn a_held_mixer_is_silent_and_resumes_where_it_stopped() {
        let mut held = Mixer::new();
        voice(&mut held, 0, &[&[255, 0, 255, 0]]);
        let mut out = vec![0.0f32; 2];
        held.render(&mut out, 1, RATE);
        let before = held.remaining_samples(0);
        held.set_paused(true);
        let mut silent = vec![1.0f32; 8];
        held.render(&mut silent, 1, RATE);
        assert!(silent.iter().all(|s| *s == 0.0), "silence while held");
        assert_eq!(held.remaining_samples(0), before, "and nothing drained");
        held.set_paused(false);
        let mut rest = vec![0.0f32; 2];
        held.render(&mut rest, 1, RATE);

        let mut straight = Mixer::new();
        voice(&mut straight, 0, &[&[255, 0, 255, 0]]);
        let mut all = vec![0.0f32; 4];
        straight.render(&mut all, 1, RATE);
        assert_eq!([out, rest].concat(), all, "the same samples, only later");
    }

    /// Two voices of known bytes sum and clip as written: full scale on
    /// both clips to one, silence adds nothing, and opposite extremes
    /// cancel to the floor.
    #[test]
    fn two_voices_sum_and_clip() {
        let mut mixer = Mixer::new();
        voice(&mut mixer, 0, &[&[255, 128, 0, 100]]);
        voice(&mut mixer, 1, &[&[255, 128, 128, 100]]);
        let mut out = vec![0.0f32; 4 * 2];
        mixer.render(&mut out, 2, RATE);
        let left: Vec<f32> = out.iter().step_by(2).copied().collect();
        let right: Vec<f32> = out.iter().skip(1).step_by(2).copied().collect();
        assert_eq!(left, right, "both channels carry the same sum");
        assert_eq!(left[0], 1.0, "127/128 twice clips to one");
        assert_eq!(left[1], 0.0, "silence and silence");
        assert!(
            (left[2] + 1.0).abs() < 1e-6,
            "the floor and silence: {}",
            left[2]
        );
        assert!(
            (left[3] + 2.0 * 28.0 / 128.0).abs() < 1e-6,
            "two of the same below silence add unclipped: {}",
            left[3]
        );
    }

    /// A voice ends on its zero-length submission with its last buffer
    /// intact: every sample of the short final buffer is rendered before
    /// the voice goes quiet, the host is owed exactly one completion per
    /// real buffer, and nothing plays after.
    #[test]
    fn a_voice_ends_on_the_zero_length_submission_with_its_last_buffer_intact() {
        let mut mixer = Mixer::new();
        let first = [200u8; 64];
        let last = [60u8; 32];
        voice(&mut mixer, 3, &[&first, &last, &[]]);
        assert!(mixer.is_playing(3));

        let mut out = vec![0.0f32; 64 + 32];
        mixer.render(&mut out, 1, RATE);
        assert!(out[..64].iter().all(|s| (s - 72.0 / 128.0).abs() < 1e-6));
        assert!(
            out[64..].iter().all(|s| (s + 68.0 / 128.0).abs() < 1e-6),
            "the short buffer plays out in full: {:?}",
            &out[60..70]
        );
        assert_eq!(
            mixer.take_completions()[3],
            2,
            "one completion per real buffer"
        );

        let mut tail = vec![1.0f32; 8];
        mixer.render(&mut tail, 1, RATE);
        assert!(tail.iter().all(|s| *s == 0.0), "silence after the end");
        assert!(!mixer.is_playing(3), "the end marker stopped the voice");
        assert_eq!(mixer.queued(3), 0);
        assert_eq!(
            mixer.take_completions()[3],
            0,
            "the marker is not a completion"
        );
    }

    /// A voice at half the output rate takes twice as many frames to drain
    /// a buffer, and a stopped voice is silent at once and holds nothing.
    #[test]
    fn a_slower_voice_drains_over_more_frames_and_a_stop_is_immediate() {
        let mut mixer = Mixer::new();
        voice(&mut mixer, 0, &[&[255u8; 64], &[255u8; 64]]);
        let mut out = vec![0.0f32; 64];
        mixer.render(&mut out, 1, RATE * 2);
        assert_eq!(mixer.take_completions()[0], 0, "half a buffer in 64 frames");
        mixer.render(&mut out, 1, RATE * 2);
        assert_eq!(mixer.take_completions()[0], 1);
        assert!(out.iter().all(|s| *s > 0.99));

        mixer.stop(0);
        assert!(!mixer.is_playing(0));
        assert_eq!(mixer.queued(0), 0);
        mixer.render(&mut out, 1, RATE);
        assert!(out.iter().all(|s| *s == 0.0));
    }

    /// Silence until the host refills: a voice whose queue ran dry produces
    /// nothing rather than repeating or reading past its buffer, and plays
    /// again from the next submission.
    #[test]
    fn an_underrun_is_silence_until_the_next_submission() {
        let mut mixer = Mixer::new();
        voice(&mut mixer, 0, &[&[255u8; 16]]);
        let mut out = vec![0.0f32; 32];
        mixer.render(&mut out, 1, RATE);
        assert!(out[..16].iter().all(|s| *s > 0.99));
        assert!(out[16..].iter().all(|s| *s == 0.0));
        assert!(mixer.is_playing(0), "dry is not ended");
        mixer.submit(0, 1, &[0u8; 16]);
        mixer.render(&mut out[..16], 1, RATE);
        assert!(out[..16].iter().all(|s| *s < -0.99));
    }

    /// **A sound of the project's own plays at full depth, once**: a sample
    /// of 1 in 16 bits is heard as 1/32,768 (an 8-bit voice cannot carry
    /// it), the voice falls idle at its end owing the host nothing, a held
    /// one waits, and an archive voice beside it sums as before.
    #[test]
    fn an_own_sound_plays_once_at_full_depth() {
        let mut mixer = Mixer::new();
        let own = FIRST_OWN_VOICE;
        let samples: Arc<[i16]> = vec![1i16, -16_384, 32_767].into();
        mixer.play_wide(own, Kind::Effects, samples.clone(), RATE as i32, 1.0, 0.5);
        assert!(mixer.is_playing(own));
        assert_eq!(mixer.remaining_samples(own), 3.0);
        let mut out = vec![0.0f32; 4];
        mixer.render(&mut out, 1, RATE);
        assert_eq!(out, vec![1.0 / 32_768.0, -0.5, 32_767.0 / 32_768.0, 0.0]);
        assert!(!mixer.is_playing(own), "idle at its end");
        assert!(mixer.take_completions().iter().all(|c| *c == 0));

        mixer.play_wide(own, Kind::Effects, samples, RATE as i32, 0.5, 0.5);
        mixer.set_held(own, true);
        voice(&mut mixer, 0, &[&[255u8; 2]]);
        let mut out = vec![0.0f32; 1];
        mixer.render(&mut out, 1, RATE);
        assert!(
            (out[0] - 127.0 / 128.0).abs() < 1e-6,
            "only the archive voice: {out:?}"
        );
        mixer.set_held(own, false);
        mixer.render(&mut out, 1, RATE);
        assert!(
            (out[0] - (127.0 / 128.0 + 0.5 / 32_768.0)).abs() < 1e-6,
            "the two sum, the own sound from its first sample: {out:?}"
        );
    }

    /// **A held loop** (ADR 0275): plays from its first sample, goes round
    /// from its loop start past its last (counting each time), a stereo
    /// sound's channels each to its own side unpanned, and a release fades it
    /// along a raised cosine to nothing and leaves the voice idle.
    #[test]
    fn a_held_loop_goes_round_from_its_loop_start_and_a_release_ends_it() {
        let mut mixer = Mixer::new();
        let voice = FIRST_HELD_VOICE;
        let left: Arc<[i16]> = vec![1_000i16, 2_000, 3_000, 4_000].into();
        let right: Arc<[i16]> = vec![-1_000i16, -2_000, -3_000, -4_000].into();
        mixer.play_held(
            voice,
            Kind::Effects,
            left,
            Some(right),
            RATE as i32,
            1.0,
            0.5,
            Some(1),
        );
        let mut out = vec![0.0f32; 2 * 8];
        mixer.render(&mut out, 2, RATE);
        let lefts: Vec<i32> = out
            .iter()
            .step_by(2)
            .map(|s| (s * 32_768.0).round() as i32)
            .collect();
        let rights: Vec<i32> = out
            .iter()
            .skip(1)
            .step_by(2)
            .map(|s| (s * 32_768.0).round() as i32)
            .collect();
        assert_eq!(
            lefts,
            [1_000, 2_000, 3_000, 4_000, 2_000, 3_000, 4_000, 2_000]
        );
        assert_eq!(rights, lefts.iter().map(|l| -l).collect::<Vec<_>>());
        assert_eq!(mixer.wraps(voice), 2);
        assert!(mixer.is_playing(voice) && !mixer.releasing(voice));
        // Twenty-two frames of fade at 11,025 Hz (2 ms; a release is at
        // least 1 ms): falling, then idle.
        mixer.release(voice, 22.0 / RATE as f32);
        assert!(mixer.releasing(voice));
        let mut fade = vec![0.0f32; 2 * 24];
        mixer.render(&mut fade, 2, RATE);
        let levels: Vec<f32> = fade.iter().step_by(2).map(|s| s.abs()).collect();
        assert!(
            levels[0] > 0.0 && levels[21] < levels[0] * 0.1,
            "{levels:?}"
        );
        assert!(levels[22..].iter().all(|s| *s == 0.0), "{levels:?}");
        assert!(!mixer.is_playing(voice), "idle once released");
        assert_eq!(FIRST_HELD_VOICE + HELD_VOICES, MIXER_VOICES);
    }

    /// **A looping voice plays its sample round and round**, owing the host
    /// nothing, and a voice held on its own is silent and keeps its place
    /// while the others play on.
    #[test]
    fn a_looping_voice_repeats_and_a_held_one_waits_alone() {
        let mut mixer = Mixer::new();
        let emitter = MIXER_VOICES - 1;
        voice(&mut mixer, emitter, &[&[255, 0, 128]]);
        mixer.set_looping(emitter, true);
        let mut out = vec![0.0f32; 9];
        mixer.render(&mut out, 1, RATE);
        let expected = [127.0 / 128.0, -1.0, 0.0];
        for (index, sample) in out.iter().enumerate() {
            assert!(
                (sample - expected[index % 3]).abs() < 1e-6,
                "round three times: {out:?}"
            );
        }
        assert!(mixer.is_playing(emitter));
        assert_eq!(mixer.queued(emitter), 1, "nothing drained");
        assert!(
            mixer.take_completions().iter().all(|c| *c == 0),
            "and nothing owed"
        );

        voice(&mut mixer, 0, &[&[255u8; 4]]);
        mixer.set_held(emitter, true);
        let mut out = vec![0.0f32; 2];
        mixer.render(&mut out, 1, RATE);
        assert!(
            out.iter().all(|s| (s - 127.0 / 128.0).abs() < 1e-6),
            "only the one-shot sounds while the loop is held: {out:?}"
        );
        mixer.set_held(emitter, false);
        mixer.stop(0);
        let mut out = vec![0.0f32; 1];
        mixer.render(&mut out, 1, RATE);
        assert!(
            (out[0] - 127.0 / 128.0).abs() < 1e-6,
            "the loop goes on from where it was held"
        );
    }

    /// Every way a sound is started, at once: two archive voices (one a
    /// loop), a sound of the project's own, a library's one-shot over full
    /// level and a stereo held loop.
    fn everything_at_once(levels: Levels) -> Vec<f32> {
        let mut seed = 0x2F6E_2B1Du32;
        let mut noise = |count: usize| -> Vec<i16> {
            (0..count)
                .map(|_| {
                    seed ^= seed << 13;
                    seed ^= seed >> 17;
                    seed ^= seed << 5;
                    (seed >> 16) as u16 as i16 / 3
                })
                .collect()
        };
        let mut mixer = Mixer::new();
        mixer.set_levels(levels);
        let bytes: Vec<u8> = noise(900).iter().map(|s| (s >> 8) as u8 ^ 128).collect();
        voice(&mut mixer, 0, &[&bytes[..500], &bytes[500..], &[]]);
        mixer.set_kind(0, Kind::Speech);
        mixer.set_gain(0, 0.7);
        mixer.set_pan(0, 0.3);
        voice(&mut mixer, MAX_VOICES, &[&bytes[..333]]);
        mixer.set_looping(MAX_VOICES, true);
        mixer.set_gain(MAX_VOICES, 0.25);
        mixer.play_library(1, Kind::Effects, noise(3_000).into(), 44_100, 1.8, 0.6);
        mixer.play_wide(
            FIRST_OWN_VOICE,
            Kind::Effects,
            noise(2_000).into(),
            22_050,
            0.9,
            0.5,
        );
        let (left, right) = (noise(700).into(), noise(700).into());
        mixer.play_held(
            FIRST_HELD_VOICE,
            Kind::Effects,
            left,
            Some(right),
            44_100,
            0.8,
            0.5,
            Some(100),
        );
        let mut out = vec![0.0f32; 2 * 4_096];
        mixer.render(&mut out, 2, 48_000);
        out
    }

    /// **With every level at full the mix is what it was before there were
    /// levels**, sample for sample: the digest is of this scene rendered by
    /// the mixer as it stood then.
    #[test]
    fn at_full_levels_the_mix_is_what_it_was() {
        let digest = everything_at_once(Levels::default())
            .iter()
            .flat_map(|s| s.to_bits().to_le_bytes())
            .fold(0xCBF2_9CE4_8422_2325u64, |hash, byte| {
                (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01B3)
            });
        assert_eq!(digest, 0x950D_1C9E_51ED_1987, "{digest:#018X}");
    }

    /// **A level reaches its own kind**: at no speech the voice speaking is
    /// silent and the rest of the scene is as it was.
    #[test]
    fn a_kind_turned_down_leaves_the_others_as_they_were() {
        let alone = |spoken: f32, rest: f32| {
            let mut mixer = Mixer::new();
            mixer.set_levels(Levels {
                speech: spoken,
                effects: rest,
                ..Levels::default()
            });
            voice(&mut mixer, 0, &[&[192u8; 64]]);
            mixer.set_kind(0, Kind::Speech);
            let steady: Arc<[i16]> = vec![8_192i16; 64].into();
            mixer.play_library(1, Kind::Effects, steady, RATE as i32, 1.0, 0.5);
            let mut out = vec![0.0f32; 8];
            mixer.render(&mut out, 1, RATE);
            out[0]
        };
        assert_eq!(alone(1.0, 1.0), 0.75);
        assert_eq!(alone(0.0, 1.0), 0.25);
        assert_eq!(alone(1.0, 0.0), 0.5);
        assert_eq!(alone(0.5, 0.5), 0.375);
    }
}
