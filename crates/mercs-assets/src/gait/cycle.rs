//! **What each loop of the seed does with its feet**, measured from its own
//! poses: when each foot comes down and lifts, how far it sweeps, how high it
//! steps, the stride that sweep makes, and how the original carries the hips.
//! The clock and the planner take every timing from here, so no chassis needs
//! a tuning table.
//!
//! A foot is *down* while it stands within a small band of the lowest foot,
//! the one the original's contact lift stands on: its longest such run round
//! the loop is its stance, so the stance share (the duty), the touch-down
//! phase and the sweep fall out of the loop's own geometry; the footstep keys
//! (`0x800`) are kept beside them for the census to compare.

use crate::chassis_animation::ChassisAnimation;
use crate::chassis_model::ChassisModel;
use crate::pose::{self, Pose};

use super::LegRig;
use super::seed::{self, SeedLoop, Segment};

/// Poses sampled round a loop to measure it.
pub const SAMPLES: usize = 64;

/// One foot through one loop.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FootTiming {
    /// Loop phase the foot comes down at.
    pub touch_down: f32,
    /// Loop phase it lifts at.
    pub lift_off: f32,
    /// How far it sweeps along the travel while down, model units.
    pub sweep: f32,
    /// Its highest over its lowest, model units: the step's height.
    pub lift: f32,
    /// The middle of its stance along the model's forward, from where the
    /// shin ends at rest: where the seed plants it, so the planner's
    /// footholds stay within the leg's reach as the seed's do.
    pub centre: f32,
}

impl FootTiming {
    /// The share of the loop the foot is down.
    #[must_use]
    pub fn duty(&self) -> f32 {
        seed::wrap(self.lift_off - self.touch_down)
    }
}

/// One loop, measured.
#[derive(Debug, Clone, PartialEq)]
pub struct LoopTiming {
    pub segment: Segment,
    /// Left first.
    pub feet: [FootTiming; 2],
    /// The two feet's mean duty.
    pub duty: f32,
    /// The ground one loop covers with no foot sliding: the sweep over the
    /// duty, model units.
    pub stride: f32,
    /// The hips' mean height off their rest place over the loop as the
    /// original draws them, its lowest foot on the ground (negative is a
    /// crouch), model units.
    pub hips_mean: f32,
    /// The hips' rise and fall about that mean, half its range: the
    /// original's bob.
    pub hips_bob: f32,
    /// Loop phase the hips are lowest at.
    pub hips_low: f32,
    /// The hips' mean pitch over the loop, degrees (positive leans the nose
    /// down).
    pub hips_pitch: f32,
}

impl LoopTiming {
    /// Loop phase of the canonical phase `canonical`: the canonical clock
    /// puts the left foot's touch-down at zero in every loop, so the walk and
    /// the run can be mixed at one phase.
    #[must_use]
    pub fn loop_phase(&self, canonical: f32) -> f32 {
        seed::wrap(canonical + self.feet[0].touch_down)
    }

    /// The right foot's touch-down on the canonical clock.
    #[must_use]
    pub fn right_touch_down(&self) -> f32 {
        seed::wrap(self.feet[1].touch_down - self.feet[0].touch_down)
    }
}

/// The seed pose at loop `phase`, every track.
#[must_use]
pub fn pose_at(
    model: &ChassisModel,
    animation: &ChassisAnimation,
    seed_loop: &SeedLoop,
    phase: f32,
) -> Pose {
    let mut raw = Vec::new();
    seed_loop.raw_at(phase, &mut raw);
    pose::compose(model, &seed::channels(animation, &raw, |_| true))
}

/// The hips' place and pitch under `pose`: the mean of the two hip joints,
/// and the hips part's pitch.
fn hips_reading(model: &ChassisModel, legs: &[LegRig; 2], pose: &Pose) -> ([f32; 3], f32) {
    let left = super::posed(pose, legs[0].joints[0].part, legs[0].joints[0].rest);
    let right = super::posed(pose, legs[1].joints[0].part, legs[1].joints[0].rest);
    let at = [
        (left[0] + right[0]) * 0.5,
        (left[1] + right[1]) * 0.5,
        (left[2] + right[2]) * 0.5,
    ];
    let hips_key = model.node_namespace_base + 1;
    let pitch = model
        .part_nodes
        .iter()
        .position(|node| node.node_key == hips_key)
        .map_or(0.0, |part| {
            let origin = super::posed(pose, part, [0.0, 0.0, 0.0]);
            let ahead = super::posed(pose, part, [0.0, 0.0, 1.0]);
            let (dy, dz) = (ahead[1] - origin[1], ahead[2] - origin[2]);
            (-dy).atan2(dz).to_degrees()
        });
    (at, pitch)
}

/// **Measure one loop.**
#[must_use]
pub fn measure(
    model: &ChassisModel,
    legs: &[LegRig; 2],
    animation: &ChassisAnimation,
    seed_loop: &SeedLoop,
) -> LoopTiming {
    let rest = Pose::rest(model);
    let (rest_hips, _) = hips_reading(model, legs, &rest);
    let mut ends: [Vec<[f32; 3]>; 2] = [Vec::new(), Vec::new()];
    let mut hips_y = Vec::with_capacity(SAMPLES);
    let mut pitch_sum = 0.0_f32;
    for i in 0..SAMPLES {
        #[allow(clippy::cast_precision_loss)]
        let phase = i as f32 / SAMPLES as f32;
        let pose = pose_at(model, animation, seed_loop, phase);
        // The original stands its lowest foot on the ground (the contact
        // lift), so the hips it draws sit that far above the seed's.
        let mut lowest = f32::MAX;
        for (leg, out) in legs.iter().zip(ends.iter_mut()) {
            let points = leg.posed_points(&pose);
            let end = points[points.len() - 1];
            lowest = lowest.min(end[1] - leg.rest_end()[1]);
            out.push(end);
        }
        let (hips, pitch) = hips_reading(model, legs, &pose);
        hips_y.push(hips[1] - rest_hips[1] - lowest);
        pitch_sum += pitch;
    }
    // A foot is down while it stands within a band of the lowest foot (the
    // one the original's contact lift stands on): the longest such run round
    // the loop is its stance, and the sweep is how far it travels through it.
    let rests = [legs[0].rest_end()[1], legs[1].rest_end()[1]];
    let lowest: Vec<f32> = (0..SAMPLES)
        .map(|i| (ends[0][i][1] - rests[0]).min(ends[1][i][1] - rests[1]))
        .collect();
    let foot = |leg: usize| -> FootTiming {
        let points = &ends[leg];
        let above: Vec<f32> = (0..SAMPLES)
            .map(|i| points[i][1] - rests[leg] - lowest[i])
            .collect();
        let lift = above.iter().fold(0.0_f32, |a, &b| a.max(b));
        let band = (lift * 0.06).max(legs[leg].chain_length() * 0.02);
        let down: Vec<bool> = above.iter().map(|&a| a <= band).collect();
        // The longest circular run of down samples.
        let (mut best_start, mut best_len) = (0, 0);
        for start in 0..SAMPLES {
            if !down[start] || down[(start + SAMPLES - 1) % SAMPLES] {
                continue;
            }
            let mut n = 0;
            while n < SAMPLES && down[(start + n) % SAMPLES] {
                n += 1;
            }
            if n > best_len {
                best_start = start;
                best_len = n;
            }
        }
        if best_len == 0 {
            // Never lifted, or always down: the whole loop is its stance.
            best_len = SAMPLES;
        }
        let last = (best_start + best_len - 1) % SAMPLES;
        #[allow(clippy::cast_precision_loss)]
        FootTiming {
            touch_down: best_start as f32 / SAMPLES as f32,
            lift_off: ((best_start + best_len) % SAMPLES) as f32 / SAMPLES as f32,
            sweep: (points[best_start][2] - points[last][2]).abs(),
            lift,
            centre: (points[best_start][2] + points[last][2]) * 0.5 - legs[leg].rest_end()[2],
        }
    };
    let feet = [foot(0), foot(1)];
    let duty = ((feet[0].duty() + feet[1].duty()) * 0.5).clamp(0.3, 0.9);
    let sweep = (feet[0].sweep + feet[1].sweep) * 0.5;
    let stride = (sweep / duty).max(1.0);
    #[allow(clippy::cast_precision_loss)]
    let hips_mean = hips_y.iter().sum::<f32>() / SAMPLES as f32;
    let (mut low_i, mut high) = (0, f32::MIN);
    for (i, &y) in hips_y.iter().enumerate() {
        if y < hips_y[low_i] {
            low_i = i;
        }
        high = high.max(y);
    }
    #[allow(clippy::cast_precision_loss)]
    LoopTiming {
        segment: seed_loop.segment,
        feet,
        duty,
        stride,
        hips_mean,
        hips_bob: (high - hips_y[low_i]) * 0.5,
        hips_low: low_i as f32 / SAMPLES as f32,
        hips_pitch: pitch_sum / SAMPLES as f32,
    }
}
