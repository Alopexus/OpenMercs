//! **The lead**: where a shot should go to meet a moving target, the AI's
//! own routine `0x10005CAA` (shared with `0x100053AF`; `docs/behavior/hud.md`,
//! *The lead marker*). The original's HUD drew it only under a cheat code;
//! the Enhanced HUD draws it as its lead marker.
//!
//! With `c` the shot's speed and `v` the target's velocity (both world units
//! a tick) and `d` the target's origin less the shooter's: nothing for a
//! target standing still; `s` is the target's **whole** speed, negative where
//! it is closing (`d·v < 0`); the flight time is the slant range over
//! `c - s` (2.0 ticks where `|s| == c`); the point is the target's position
//! plus `v` times that time **truncated**, where the time is positive, within
//! the shot's lifetime and more than a frame. No gravity, no iteration, the
//! shooter's own motion ignored.

use crate::movement::Vector3;

/// Below this on every axis a target is standing still (`[0x10087070]`).
const STILL: f32 = 1e-7;

/// **The point to shoot at**, or `None` where the original writes none.
#[must_use]
pub fn predict(
    shooter: Vector3,
    target: Vector3,
    velocity: Vector3,
    speed: f32,
    lifetime_ticks: i32,
    frame_ticks: i32,
) -> Option<Vector3> {
    if velocity.x.abs() < STILL && velocity.y.abs() < STILL && velocity.z.abs() < STILL {
        return None;
    }
    let d = Vector3 {
        x: target.x - shooter.x,
        y: target.y - shooter.y,
        z: target.z - shooter.z,
    };
    let range = (d.x * d.x + d.y * d.y + d.z * d.z).sqrt();
    let mut s =
        (velocity.x * velocity.x + velocity.y * velocity.y + velocity.z * velocity.z).sqrt();
    if d.x * velocity.x + d.y * velocity.y + d.z * velocity.z < 0.0 {
        s = -s;
    }
    #[allow(clippy::float_cmp)]
    let t = if s.abs() == speed {
        2.0
    } else {
        range / (speed - s)
    };
    if t == 0.0 || t > lifetime_ticks as f32 || t <= frame_ticks as f32 {
        return None;
    }
    let t = t.trunc();
    Some(Vector3 {
        x: target.x + velocity.x * t,
        y: target.y + velocity.y * t,
        z: target.z + velocity.z * t,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(x: f32, y: f32, z: f32) -> Vector3 {
        Vector3 { x, y, z }
    }

    /// **A crossing target is led by its velocity times the flight time**,
    /// truncated; a still one, one the shot cannot reach in its lifetime and
    /// one within a frame have none; a closing target is met sooner.
    #[test]
    fn a_moving_target_is_led_by_the_flight_time() {
        let origin = v(0.0, 0.0, 0.0);
        let target = v(0.0, 0.0, 24_000.0);
        // Crossing at 10 a tick, perpendicular: s = 10 (d·v = 0, not
        // negative), t = 24000 / (240 - 10) = 104.3, truncated to 104.
        let led = predict(origin, target, v(10.0, 0.0, 0.0), 240.0, 200, 3).unwrap();
        assert_eq!((led.x, led.z), (1040.0, 24_000.0));
        assert_eq!(
            predict(origin, target, v(0.0, 0.0, 0.0), 240.0, 200, 3),
            None
        );
        assert_eq!(
            predict(origin, target, v(10.0, 0.0, 0.0), 240.0, 100, 3),
            None
        );
        assert_eq!(
            predict(origin, v(0.0, 0.0, 500.0), v(10.0, 0.0, 0.0), 240.0, 200, 3),
            None
        );
        // Closing at 10: t = 24000 / 250 = 96.
        let closing = predict(origin, target, v(0.0, 0.0, -10.0), 240.0, 200, 3).unwrap();
        assert_eq!(closing.z, 24_000.0 - 960.0);
    }
}
