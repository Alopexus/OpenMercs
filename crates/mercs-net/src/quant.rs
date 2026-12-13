//! Quantisation per field, the plan's *Rates and sizes*.
//!
//! A snapshot carries integers, not floats: each field is quantised to the
//! precision drawing it needs and packed in exactly that many bits. The
//! server quantises, and the client draws the dequantised value; nothing the
//! client **predicts** with is quantised here (its own input crosses the
//! wire losslessly, `msg::InputState`), so a field's error is visual only.
//!
//! **Units.** A world unit is a centimetre (the client measurements,
//! "One world unit is a centimetre"), so a position quantised to one unit
//! is quantised to a centimetre, and 24 bits signed reach 83.9 km either
//! side of the origin (167 km across, the plan's figure). Velocity is in
//! world units a second. Angles are radians.

use std::f64::consts::TAU;

/// A uniform quantiser over a closed range: `min + step * code`, code in
/// `0..2^bits`. Values outside the range clamp to its ends; a `NaN` is
/// taken as zero (clamped), so a poisoned value cannot reach the wire as
/// garbage.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Linear {
    pub min: f64,
    pub step: f64,
    pub bits: u32,
}

impl Linear {
    pub const fn new(min: f64, step: f64, bits: u32) -> Self {
        Self { min, step, bits }
    }

    /// The largest code.
    pub fn max_code(&self) -> u32 {
        ((1u64 << self.bits) - 1) as u32
    }

    /// The largest value the field reaches.
    pub fn max(&self) -> f64 {
        self.min + self.step * f64::from(self.max_code())
    }

    /// The largest error for a value inside `[min, max]`: half a step.
    pub fn max_error(&self) -> f64 {
        self.step / 2.0
    }

    pub fn quantise(&self, value: f64) -> u32 {
        let value = if value.is_nan() { 0.0 } else { value };
        let code = ((value - self.min) / self.step).round();
        code.clamp(0.0, f64::from(self.max_code())) as u32
    }

    pub fn dequantise(&self, code: u32) -> f64 {
        self.min + self.step * f64::from(code.min(self.max_code()))
    }
}

/// A quantiser for a value that wraps (an angle, a cycle's phase): `period`
/// split into `2^bits` codes, and code `2^bits` is code 0 again.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Cyclic {
    pub period: f64,
    pub bits: u32,
}

impl Cyclic {
    pub const fn new(period: f64, bits: u32) -> Self {
        Self { period, bits }
    }

    fn codes(&self) -> f64 {
        (1u64 << self.bits) as f64
    }

    pub fn step(&self) -> f64 {
        self.period / self.codes()
    }

    /// Half a step, measured around the circle.
    pub fn max_error(&self) -> f64 {
        self.step() / 2.0
    }

    pub fn quantise(&self, value: f64) -> u32 {
        let value = if value.is_finite() { value } else { 0.0 };
        let turns = value.rem_euclid(self.period) / self.period;
        let code = (turns * self.codes()).round() as u64;
        (code % (1u64 << self.bits)) as u32
    }

    /// In `[0, period)`.
    pub fn dequantise(&self, code: u32) -> f64 {
        f64::from(code) * self.step()
    }

    /// The distance between two values around the circle, in `[0, period/2]`.
    pub fn distance(&self, a: f64, b: f64) -> f64 {
        let d = (a - b).rem_euclid(self.period);
        d.min(self.period - d)
    }
}

/// Position, per axis: a centimetre in 24 bits, signed about the origin.
pub const POSITION: Linear = Linear::new(-8_388_608.0, 1.0, 24);

/// Velocity, per axis, world units a second: 0.5 cm/s in 16 bits, so
/// ±163.8 m/s (the fastest Mech runs about 42 m/s). Drawn for extrapolation
/// only.
pub const VELOCITY: Linear = Linear::new(-16_384.0, 0.5, 16);

/// The legs' heading: 16 bits, 0.0055 degrees.
pub const HEADING: Cyclic = Cyclic::new(TAU, 16);

/// The torso's yaw against the legs, and its pitch: 12 bits, 0.088 degrees.
pub const TORSO_ANGLE: Cyclic = Cyclic::new(TAU, 12);

/// The animation (gait) phase as a fraction of its cycle: 8 bits.
pub const ANIMATION_PHASE: Cyclic = Cyclic::new(1.0, 8);

/// A world position, per axis.
pub fn quantise_position(p: [f32; 3]) -> [u32; 3] {
    p.map(|v| POSITION.quantise(f64::from(v)))
}

pub fn dequantise_position(q: [u32; 3]) -> [f32; 3] {
    q.map(|c| POSITION.dequantise(c) as f32)
}

pub fn quantise_velocity(v: [f32; 3]) -> [u32; 3] {
    v.map(|c| VELOCITY.quantise(f64::from(c)))
}

pub fn dequantise_velocity(q: [u32; 3]) -> [f32; 3] {
    q.map(|c| VELOCITY.dequantise(c) as f32)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_rng::Lcg;

    fn check_linear(q: Linear, rng: &mut Lcg) {
        let tolerance = q.max_error() * (1.0 + 1e-9);
        for _ in 0..100_000 {
            let v = rng.range(q.min, q.max());
            let back = q.dequantise(q.quantise(v));
            assert!(
                (back - v).abs() <= tolerance,
                "{v} came back {back}, beyond {}",
                q.max_error()
            );
        }
        // The ends are exact, and beyond them clamps.
        assert_eq!(q.dequantise(q.quantise(q.min)), q.min);
        assert_eq!(q.dequantise(q.quantise(q.max())), q.max());
        assert_eq!(q.quantise(q.min - 1e9), 0);
        assert_eq!(q.quantise(q.max() + 1e9), q.max_code());
        assert_eq!(q.quantise(f64::INFINITY), q.max_code());
        assert_eq!(q.quantise(f64::NEG_INFINITY), 0);
        assert_eq!(q.quantise(f64::NAN), q.quantise(0.0));
        assert!(q.max_code() < (1 << q.bits) || q.bits == 32);
    }

    #[test]
    fn position_is_a_centimetre_in_24_bits_over_167_km() {
        assert_eq!(POSITION.bits, 24);
        assert_eq!(POSITION.max_error(), 0.5, "half a centimetre");
        // 167.77 km across, in world units (centimetres).
        assert!(POSITION.max() - POSITION.min > 16_777_000.0);
        check_linear(POSITION, &mut Lcg(1));
        // A whole world unit survives exactly: the grid is the unit.
        for v in [0.0, 1.0, -1.0, 164_677.0, -8_388_608.0, 8_388_607.0] {
            assert_eq!(POSITION.dequantise(POSITION.quantise(v)), v);
        }
        // Through the f32 helpers, at the largest coordinate a mission uses.
        let p = [164_677.3f32, -2_048.75, 99_999.5];
        let back = dequantise_position(quantise_position(p));
        for (a, b) in p.iter().zip(back) {
            assert!((a - b).abs() <= 0.5 + 0.02, "{a} vs {b}");
        }
    }

    #[test]
    fn velocity_is_16_bits_at_half_a_unit_a_second() {
        assert_eq!(VELOCITY.bits, 16);
        assert_eq!(VELOCITY.max_error(), 0.25);
        assert!(VELOCITY.max() > 16_000.0, "160 m/s each way");
        check_linear(VELOCITY, &mut Lcg(2));
        let v = [4_166.0f32, 0.0, -1_200.25];
        let back = dequantise_velocity(quantise_velocity(v));
        for (a, b) in v.iter().zip(back) {
            assert!((a - b).abs() <= 0.25, "{a} vs {b}");
        }
    }

    fn check_cyclic(q: Cyclic, rng: &mut Lcg) {
        let tolerance = q.max_error() * (1.0 + 1e-9);
        for _ in 0..100_000 {
            // Values well outside one period wrap.
            let v = rng.range(-3.0 * q.period, 3.0 * q.period);
            let code = q.quantise(v);
            assert!(u64::from(code) < 1u64 << q.bits);
            let back = q.dequantise(code);
            assert!((0.0..q.period).contains(&back));
            let err = q.distance(back, v);
            assert!(err <= tolerance, "{v} came back {back}, {err} off");
        }
        // Just below a full turn rounds to code 0, not to an overflowed code.
        assert_eq!(q.quantise(q.period - q.step() * 0.1), 0);
        assert_eq!(q.quantise(-q.step() * 0.1), 0);
        assert_eq!(q.quantise(f64::NAN), 0);
    }

    #[test]
    fn angles_and_phase_wrap_within_half_a_step() {
        assert_eq!(HEADING.bits, 16);
        assert_eq!(TORSO_ANGLE.bits, 12);
        assert_eq!(ANIMATION_PHASE.bits, 8);
        // 16 bits is 0.0055 degrees; 12 bits 0.088 degrees.
        assert!(HEADING.max_error().to_degrees() < 0.003);
        assert!(TORSO_ANGLE.max_error().to_degrees() < 0.045);
        check_cyclic(HEADING, &mut Lcg(3));
        check_cyclic(TORSO_ANGLE, &mut Lcg(4));
        check_cyclic(ANIMATION_PHASE, &mut Lcg(5));
        // A small negative torso yaw is a code just under the top.
        let code = TORSO_ANGLE.quantise(-0.01);
        assert!(code > 4000, "{code}");
    }
}
