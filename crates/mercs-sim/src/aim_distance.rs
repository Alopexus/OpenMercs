//! **How far along its aim an actor's second aim node elevates to**, and the
//! elevation itself.
//!
//! The shared family's physical update ends by posing two nodes, the chassis's
//! first two `THNG` registrations (`+0xD90`, `+0xD94`): the torso articulation
//! goes to the first and an elevation towards a point on the aim ray to the
//! second (`0x1003A1DF`–`0x1003A36B`). On every shipped Mech the second is the
//! bare node **both arms hang off**; on `TANKA` it is the barrel, `KA1BAREL`.
//! The point lies `actor+0xA0` along the aim ray, and `+0xA0` is the current
//! value of a ramp the reticle ray (`0x1006DC4A`) steps. See
//! `docs/behavior/non-mech-movement-classes.md`, *The two aim nodes*.

use crate::movement::Vector3;
use mercs_maths::Maths;

/// The distance both ramps open at, `0xC350` (`0x10015CDE`, `0x10015D00`):
/// five hundred metres.
pub const OPENING_DISTANCE: i32 = 50_000;

/// The nearest a hit puts the aim, `[0x10088418]` (`0x1006DCE4`–`0x1006DCFE`).
pub const NEAREST_DISTANCE: i32 = 2_000;

/// The following ramp's period, `ftol(0.2 × 181)` (`0x10015CD4`): the aim
/// closes on what the ray met in about a fifth of a second.
pub const FOLLOW_TICKS: i32 = 36;

/// The resting ramp's period, `ftol(20.0 × 181)` (`0x10015CF9`): with nothing
/// met, the aim drifts back out to [`OPENING_DISTANCE`] over twenty seconds.
pub const REST_TICKS: i32 = 3_620;

/// One of the original's integer ramps, `{+0 last tick, +4 target,
/// +8 current, +0xC period}`, built by `0x100252C0` and stepped by
/// `0x10025312`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AimRamp {
    pub last_tick: i32,
    pub target: i32,
    pub current: i32,
    pub period: i32,
}

impl AimRamp {
    /// `0x100252C0(record, target, current, seconds)`: the period is
    /// `ftol(seconds × 181)` and the last tick the clock.
    #[must_use]
    pub const fn new(value: i32, period: i32, tick: i32) -> Self {
        Self {
            last_tick: tick,
            target: value,
            current: value,
            period,
        }
    }

    /// `0x10025312`: move the current value `(target − current) × elapsed /
    /// period` toward the target, landing on it rather than passing it, and
    /// take the clock as the last tick whether anything moved or not.
    ///
    /// **A first-order lag, not a linear ramp**: each step covers the same
    /// share of what is left. The arithmetic is the original's 32-bit `imul`
    /// and `idiv`, so a product that overflows wraps as it did there — an
    /// actor that fires once in ten minutes steps its ramp across the whole
    /// gap in one multiplication.
    pub fn step(&mut self, tick: i32) -> i32 {
        let gap = self.target.wrapping_sub(self.current);
        if gap != 0 {
            let elapsed = tick.wrapping_sub(self.last_tick);
            let step = if self.period == 0 {
                gap
            } else {
                gap.wrapping_mul(elapsed).wrapping_div(self.period)
            };
            if (gap < 0 && step <= gap) || (gap > 0 && step >= gap) {
                self.current = self.target;
            } else {
                self.current = self.current.wrapping_add(step);
            }
        }
        self.last_tick = tick;
        self.current
    }
}

/// The two ramps an actor's record carries at `+0x98` and `+0xA8`
/// (`0x10015CD4`–`0x10015D14`).
///
/// `rest` (`+0xA8`) is where the aim settles: a hit on something that counts
/// writes its current value outright, and between hits it drifts back out to
/// [`OPENING_DISTANCE`] over [`REST_TICKS`]. `follow` (`+0x98`) chases `rest`
/// over [`FOLLOW_TICKS`], and **its current value, `+0xA0`, is the distance
/// the second aim node elevates to**.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AimDistance {
    pub follow: AimRamp,
    pub rest: AimRamp,
}

impl Default for AimDistance {
    fn default() -> Self {
        Self::new(0)
    }
}

impl AimDistance {
    /// Both ramps as the actor record's constructor builds them at `tick`.
    #[must_use]
    pub const fn new(tick: i32) -> Self {
        Self {
            follow: AimRamp::new(OPENING_DISTANCE, FOLLOW_TICKS, tick),
            rest: AimRamp::new(OPENING_DISTANCE, REST_TICKS, tick),
        }
    }

    /// The ramps' half of one reticle ray cast (`0x1006DC4A`) at `tick`.
    /// `met` is how far the ray ran to a node flagged `0x100` or `0x200` — an
    /// actor's part or a registered static — and `None` for anything else,
    /// which writes nothing:
    ///
    /// ```text
    /// ramp +0xA8 steps
    /// if the ray met a flagged node: +0xB0 = length > 2000 ? (int) length : 2000
    /// +0x9C = +0xB0;  ramp +0x98 steps
    /// ```
    pub fn cast(&mut self, tick: i32, met: Option<f32>) {
        self.rest.step(tick);
        if let Some(length) = met {
            // `_ftol` truncates toward zero, as `as` does.
            #[allow(clippy::cast_possible_truncation)]
            let length = if length > NEAREST_DISTANCE as f32 {
                length as i32
            } else {
                NEAREST_DISTANCE
            };
            self.rest.current = length;
        }
        self.follow.target = self.rest.current;
        self.follow.step(tick);
    }

    /// `+0xA0`, read as a float (`0x1006DD5F`): how far along the aim the
    /// second node elevates to.
    #[must_use]
    pub fn distance(&self) -> f32 {
        self.follow.current as f32
    }
}

/// `0x100461FE`: the approximate length the elevation divides by,
/// `max + (mid + min) / 4` over the three components' magnitudes.
#[must_use]
pub fn approximate_length(d: Vector3) -> f32 {
    let mut values = [d.x.abs(), d.y.abs(), d.z.abs()];
    values.sort_by(f32::total_cmp);
    let [min, mid, max] = values;
    (max * 4.0 + mid + min) / 4.0
}

/// **The second aim node's angle relative to the node it hangs off**, as a
/// pose channel takes it: degrees about `X`, positive pitching what is ahead
/// of the node **down**, the sign `mercs_assets::pose::torso_channels`
/// settles.
///
/// ```text
/// point = aim origin + aim direction × +0xA0            /* 0x10051A46 */
/// d     = point − world position of the node            /* 0x1005A74F */
/// angle = −asin(d.y / approx(d)) × 57.29578 − tilt / 2  /* 0x1003A316–0x1003A349 */
/// ```
///
/// The original's angle is in the node rotation's own sense, positive
/// nose-down: the torso node takes `+0x68 = tilt / 2` there (`0x1003A398`,
/// since the shared family's constructor sets `+0xE40 & 0x2000` at
/// `0x10038254`), and this project draws that torso raised by the same half
/// tilt. So `−asin(…) − tilt / 2` is `torso_up − elevation_up` in this
/// project's terms: the node points at the aim point in the world, which on
/// the torso's own line is the torso's pitch plus a small convergence.
///
/// `aim_origin` and `node` are world offsets from one point (the actor's
/// position does), `direction` a unit vector, and `torso_pitch_degrees` the
/// presentation pitch, positive up.
#[must_use]
pub fn elevation_channel_degrees(
    aim_origin: Vector3,
    direction: Vector3,
    distance: f32,
    node: Vector3,
    torso_pitch_degrees: f32,
) -> f32 {
    let d = Vector3 {
        x: aim_origin.x + direction.x * distance - node.x,
        y: aim_origin.y + direction.y * distance - node.y,
        z: aim_origin.z + direction.z * distance - node.z,
    };
    let length = approximate_length(d);
    if length <= 0.0 {
        return 0.0;
    }
    let elevation = (d.y / length).clamp(-1.0, 1.0).arcsine().to_degrees();
    torso_pitch_degrees - elevation
}

#[cfg(test)]
mod tests {
    use super::*;

    const fn v(x: f32, y: f32, z: f32) -> Vector3 {
        Vector3 { x, y, z }
    }

    /// **The opening**: both ramps at five hundred metres, and a cast that
    /// meets nothing moves neither.
    #[test]
    fn an_aim_that_meets_nothing_stays_at_five_hundred_metres() {
        let mut aim = AimDistance::new(0);
        aim.cast(100, None);
        aim.cast(5_000, None);
        assert_eq!(aim.distance(), 50_000.0);
    }

    /// **A hit snaps the resting ramp and the following one closes on it**:
    /// by the share of the gap its period gives the elapsed ticks, and all
    /// the way once a period has passed.
    #[test]
    fn a_hit_is_followed_over_a_fifth_of_a_second() {
        let mut aim = AimDistance::new(0);
        aim.cast(0, Some(10_000.0));
        assert_eq!(aim.rest.current, 10_000);
        assert_eq!(aim.follow.current, 50_000, "no time has passed");
        aim.cast(18, Some(10_000.0));
        // (10,000 − 50,000) × 18 / 36 = −20,000.
        assert_eq!(aim.follow.current, 30_000);
        aim.cast(18 + FOLLOW_TICKS, Some(10_000.0));
        assert_eq!(aim.follow.current, 10_000);
    }

    /// **A hit nearer than twenty metres is taken at twenty**, and the resting
    /// ramp drifts back out once nothing is met.
    #[test]
    fn a_near_hit_is_floored_and_the_rest_drifts_back_out() {
        let mut aim = AimDistance::new(0);
        aim.cast(0, Some(500.0));
        assert_eq!(aim.rest.current, NEAREST_DISTANCE);
        aim.cast(REST_TICKS / 2, None);
        // (50,000 − 2,000) × 1,810 / 3,620 = 24,000.
        assert_eq!(aim.rest.current, 26_000);
        aim.cast(REST_TICKS * 2, None);
        assert_eq!(aim.rest.current, OPENING_DISTANCE);
    }

    /// `0x100461FE`'s shape: the largest component and a quarter of the
    /// other two.
    #[test]
    fn the_approximate_length_is_the_largest_and_a_quarter_of_the_rest() {
        assert_eq!(approximate_length(v(-3.0, 4.0, 12.0)), 12.0 + 7.0 / 4.0);
    }

    /// **A node on the aim line takes the torso's pitch back off**, so it
    /// points where the torso does; a node below the line tips up to meet the
    /// point, and more the nearer the point is.
    #[test]
    fn a_node_below_the_aim_tips_up_to_meet_it() {
        let ahead = v(0.0, 0.0, 1.0);
        let on_line =
            elevation_channel_degrees(v(0.0, 0.0, 0.0), ahead, 50_000.0, v(0.0, 0.0, 0.0), 0.0);
        assert_eq!(on_line, 0.0);
        let far =
            elevation_channel_degrees(v(0.0, 0.0, 0.0), ahead, 50_000.0, v(0.0, -300.0, 0.0), 0.0);
        let near =
            elevation_channel_degrees(v(0.0, 0.0, 0.0), ahead, 2_000.0, v(0.0, -300.0, 0.0), 0.0);
        assert!(far < 0.0 && near < far, "{far} {near}");
        // Negative is up: `asin(300 / (2,000 + 300 / 4))`.
        assert!((near + (300.0f32 / 2_075.0).asin().to_degrees()).abs() < 1e-4);
    }

    /// **The torso's own pitch is taken off the node's**: a torso raised ten
    /// degrees aiming along its line leaves a node on that line level with it.
    #[test]
    fn a_raised_torso_leaves_a_node_on_its_line_level_with_it() {
        let (sin, cos) = 10.0f32.to_radians().sin_cos();
        let raised = elevation_channel_degrees(
            v(0.0, 0.0, 0.0),
            v(0.0, sin, cos),
            50_000.0,
            v(0.0, 0.0, 0.0),
            10.0,
        );
        // The approximate length is not a true one, so not exactly zero.
        assert!(raised.abs() < 1.5, "{raised}");
    }
}
