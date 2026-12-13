//! **The seed at a continuous phase**: a chassis's walk, run and reverse
//! loops read once from its `ANIM` cycle, so a pose can be taken at any
//! fraction of a loop instead of at the key the mission tick has reached.
//!
//! The loops are read by playing the recovered [`ActorAnimation`] itself at
//! a steady throttle until it is inside the segment's loop, and recording
//! every track's value at each key boundary: the original's own entry chain
//! and transitions decide where the loop's values sit, so nothing here
//! re-derives them. Between two boundaries a key pays its delta out linearly
//! (`mercs_sim::animation::advance`), so the value at a fraction of a key is
//! the linear mix of the two boundaries, exactly as the original's payout
//! would leave it on that tick.
//!
//! A loop whose tracks do not sum to zero (it would creep a little further
//! every time round) is closed by taking its drift out linearly over the
//! loop; the census reports the drift.

use mercs_formats::anim;
use mercs_sim::animation as evaluator;
use mercs_sim::movement::{self, GaitRate};

use crate::chassis_animation::{ActorAnimation, ChassisAnimation};
use crate::pose::Channel;

/// The mission's ticks a second, which the recovered cycle runs on.
pub const TICKS_PER_SECOND: f32 = 181.0;

/// One of the cycle's three segments.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Segment {
    Walk,
    Run,
    Reverse,
}

impl Segment {
    pub const ALL: [Segment; 3] = [Segment::Walk, Segment::Run, Segment::Reverse];

    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Segment::Walk => "walk",
            Segment::Run => "run",
            Segment::Reverse => "reverse",
        }
    }

    /// The selector's inputs that hold the cycle in this segment: the
    /// forward speed on the original's scale and the reverse command
    /// (`corpus_foot_contact.rs` plays the same three).
    fn input(self) -> (f32, bool) {
        match self {
            Segment::Walk => (0.020, false),
            Segment::Run => (0.031_25, false),
            Segment::Reverse => (0.020, true),
        }
    }

    /// The tempo the original plays this segment at, for its period.
    fn rate(self) -> GaitRate {
        match self {
            Segment::Run => GaitRate::Fast,
            Segment::Walk | Segment::Reverse => GaitRate::Normal,
        }
    }
}

/// One segment's loop, read from the cycle.
#[derive(Debug, Clone, PartialEq)]
pub struct SeedLoop {
    pub segment: Segment,
    /// The primary track's keys round the loop, in playing order.
    pub keys: Vec<i32>,
    /// Every track's raw (unscaled) value at each key boundary: `values[i]`
    /// is the moment key `keys[i]` begins.
    pub values: Vec<Vec<f32>>,
    /// What one time round the loop adds to each track: zero on a closed
    /// loop.
    pub drift: Vec<f32>,
    /// The loop phases of the keys that carry the footstep flag (`0x800`).
    pub footsteps: Vec<f32>,
    /// One time round at the original's tempo for the segment, seconds.
    pub seconds: f32,
}

/// The longest the reader plays a segment before giving up, ticks.
const READ_TICKS: i32 = 6_000;
/// Ticks played before the loop is looked for, past any entry chain.
const WARM_TICKS: i32 = 1_500;

impl SeedLoop {
    /// Read `segment`'s loop from `animation`, or `None` when the cycle never
    /// settles into one (the census names such a chassis).
    #[must_use]
    pub fn read(animation: &ChassisAnimation, segment: Segment) -> Option<Self> {
        let (speed, reverse) = segment.input();
        let mut actor = ActorAnimation::new(animation);
        let mut last_key = evaluator::NO_KEY;
        let mut boundaries: Vec<(i32, Vec<f32>)> = Vec::new();
        for tick in 0..READ_TICKS {
            actor.advance(animation, tick, speed, reverse);
            let key = actor.primary_key();
            if key == last_key {
                continue;
            }
            last_key = key;
            if tick < WARM_TICKS || key == evaluator::NO_KEY {
                continue;
            }
            let values = actor.channel_values().to_vec();
            if let Some(first) = boundaries.first() {
                if first.0 == key {
                    let drift = values
                        .iter()
                        .zip(&first.1)
                        .map(|(now, then)| now - then)
                        .collect();
                    return Some(Self::finish(animation, segment, boundaries, drift));
                }
            }
            boundaries.push((key, values));
        }
        None
    }

    fn finish(
        animation: &ChassisAnimation,
        segment: Segment,
        boundaries: Vec<(i32, Vec<f32>)>,
        drift: Vec<f32>,
    ) -> Self {
        let n = boundaries.len();
        let (keys, values): (Vec<i32>, Vec<Vec<f32>>) = boundaries.into_iter().unzip();
        #[allow(clippy::cast_precision_loss)]
        let footsteps = keys
            .iter()
            .enumerate()
            .filter(|(_, key)| {
                usize::try_from(**key)
                    .ok()
                    .and_then(|k| animation.keys.get(k))
                    .is_some_and(|k| k.flags & evaluator::FOOTSTEP != 0)
            })
            .map(|(i, _)| i as f32 / n as f32)
            .collect();
        let key_ticks = movement::classic_keyframe_period(segment.rate(), animation.period);
        #[allow(clippy::cast_precision_loss)]
        let seconds = (n as f32 * key_ticks as f32 / TICKS_PER_SECOND).max(1.0 / TICKS_PER_SECOND);
        Self {
            segment,
            keys,
            values,
            drift,
            footsteps,
            seconds,
        }
    }

    /// The keys round the loop.
    #[must_use]
    pub fn len(&self) -> usize {
        self.keys.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.keys.is_empty()
    }

    /// The largest drift over the tracks, raw units.
    #[must_use]
    pub fn worst_drift(&self) -> f32 {
        self.drift
            .iter()
            .fold(0.0_f32, |worst, d| worst.max(d.abs()))
    }

    /// Every track's raw value at loop `phase` (wrapped into `0..1`), into
    /// `out`, which is resized to the track count.
    pub fn raw_at(&self, phase: f32, out: &mut Vec<f32>) {
        let tracks = self.drift.len();
        out.clear();
        out.resize(tracks, 0.0);
        let n = self.keys.len();
        if n == 0 {
            return;
        }
        let phase = wrap(phase);
        #[allow(clippy::cast_precision_loss)]
        let at = phase * n as f32;
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let i = (at.floor() as usize).min(n - 1);
        #[allow(clippy::cast_precision_loss)]
        let f = at - i as f32;
        let a = &self.values[i];
        let next = (i + 1) % n;
        let b = &self.values[next];
        for (track, value) in out.iter_mut().enumerate() {
            // Past the last boundary the loop comes back to its first, one
            // drift on.
            let wrap_add = if next == 0 { self.drift[track] } else { 0.0 };
            let raw = a[track] + f * (b[track] + wrap_add - a[track]);
            *value = raw - self.drift[track] * phase;
        }
    }
}

/// `phase` into `0..1`.
#[must_use]
pub fn wrap(phase: f32) -> f32 {
    let p = phase.rem_euclid(1.0);
    if p.is_finite() && p < 1.0 { p } else { 0.0 }
}

/// Raw track values as channels, scaled as
/// [`ActorAnimation::channels`] scales them, leaving out the tracks `keep`
/// refuses.
#[must_use]
pub fn channels(
    animation: &ChassisAnimation,
    raw: &[f32],
    keep: impl Fn(usize) -> bool,
) -> Vec<Channel> {
    animation
        .tracks
        .iter()
        .zip(raw)
        .enumerate()
        .filter(|(index, _)| keep(*index))
        .filter_map(|(_, (track, &value))| {
            let kind = track.kind?;
            let value = if kind.is_rotation() {
                value * anim::ROTATION_SCALE
            } else {
                value
            };
            Some(Channel {
                node_key: track.node_key,
                kind,
                value,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn looped() -> SeedLoop {
        SeedLoop {
            segment: Segment::Walk,
            keys: vec![4, 5, 6, 7],
            values: vec![vec![0.0], vec![10.0], vec![20.0], vec![10.0]],
            drift: vec![0.0],
            footsteps: vec![0.0, 0.5],
            seconds: 1.0,
        }
    }

    #[test]
    fn a_fraction_of_a_key_is_the_linear_mix_of_its_boundaries() {
        let seed = looped();
        let mut out = Vec::new();
        seed.raw_at(0.125, &mut out);
        assert!((out[0] - 5.0).abs() < 1e-4);
        seed.raw_at(0.875, &mut out);
        assert!((out[0] - 5.0).abs() < 1e-4, "{out:?}");
        seed.raw_at(1.25, &mut out);
        assert!((out[0] - 10.0).abs() < 1e-4);
    }

    #[test]
    fn a_drifting_loop_is_closed() {
        let mut seed = looped();
        seed.drift = vec![8.0];
        let mut a = Vec::new();
        let mut b = Vec::new();
        seed.raw_at(0.0, &mut a);
        seed.raw_at(0.999_99, &mut b);
        assert!((a[0] - b[0]).abs() < 0.01, "{a:?} {b:?}");
    }
}
