//! **A guided missile leads its target** (Enhanced, `RULE` version 100, ADR
//! 0199; round twenty-two's item 15, the owner's "Enhanced leads the
//! target").
//!
//! **What both original builds do.** The seeker (16-bit `0x10011A5E`, 8-bit
//! `0x1000C370`) is pure pursuit: each update it pulls the missile toward
//! where its target is now ([`crate::projectiles::seek`]: the unit vector to
//! the point less the unit vector along the flight). A 100-unit-a-tick LRM
//! turns by at most about a unit a tick, so it lags a target that moves
//! across its line and passes behind it. Measured per opportunity under both
//! presets' columns (`mercs-session`'s `locked_lrms`, ADR 0199): every locked
//! missile lands up to about 7 m/s across the line, half at 10, **none from
//! 14.5 m/s**, where a dumbfired salvo aimed ahead of the target lands 71 to
//! 100 per cent.
//!
//! **The departure, Enhanced only.** Under [`MissileLead::Lead`] the seeker
//! steers at **where its target will be when the missile gets there**: the
//! point it steers at today ([`crate::projectiles::MissileAim`]'s, the same
//! part of the target) plus the target's velocity times the missile's time
//! to go, its range over its closing speed, refreshed every update
//! ([`led`]). The pull itself is unchanged ([`crate::projectiles::seek`]), so
//! is the let-go ([`crate::missile_let_go`]), which tests the point steered
//! at; so a target standing still is aimed at exactly as before, and one
//! walking straight at the shooter or away nearly so.
//!
//! **Every shot that carries a target**: a guided launcher's (every LRM,
//! every Streak, both NARCs, `cTorpedo` and both Arrow IVs), the player's, an
//! AI's at him, another pilot's, whatever lock it took. **An actor is led**
//! (a pilot's or an AI actor's Mech, vehicle or craft, by its integration's
//! velocity, the triple the HUD's lead marker and the AI's own lead
//! `0x10005CAA` read); a static, a thrown part and a dead target are not.
//! [`MissileLead::Pursuit`] is both builds' (Classic, every recording made
//! before `RULE` version 100, `MERCS_MISSILE_LEAD=pursuit`).

use crate::movement::Vector3;
use crate::projectiles::Projectile;

/// Whether a guided shot steers at its target or at where it will meet it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MissileLead {
    /// **Both original builds'**: the seeker steers at the target where it
    /// is now.
    #[default]
    Pursuit,
    /// **Enhanced's**: the seeker steers at where the target will be when
    /// the missile arrives.
    Lead,
}

/// **The point a guided shot steers at under [`MissileLead::Lead`]**: `at`
/// (the point it would steer at, on a target moving `velocity` world units a
/// tick) moved on by that velocity times the shot's time to go.
///
/// The time to go is the range to `at` over the closing speed (the shot's
/// velocity less the target's, along the line to it), or over the shot's own
/// speed where it is not closing (turning onto a target abeam or behind),
/// and never more than the ticks the shot has left to live. A target
/// standing still is `at` itself.
#[must_use]
pub fn led(projectile: &Projectile, at: Vector3, velocity: Vector3) -> Vector3 {
    if velocity.x == 0.0 && velocity.y == 0.0 && velocity.z == 0.0 {
        return at;
    }
    let ticks = time_to_go(projectile, at, velocity);
    Vector3 {
        x: at.x + velocity.x * ticks,
        y: at.y + velocity.y * ticks,
        z: at.z + velocity.z * ticks,
    }
}

/// **A shot's ticks to go to `at`** on a target moving `velocity`: see
/// [`led`].
#[must_use]
pub fn time_to_go(projectile: &Projectile, at: Vector3, velocity: Vector3) -> f32 {
    let p = projectile.position;
    let v = projectile.velocity;
    let to = Vector3 {
        x: at.x - p.x,
        y: at.y - p.y,
        z: at.z - p.z,
    };
    let range = (to.x * to.x + to.y * to.y + to.z * to.z).sqrt();
    if range <= 0.0 {
        return 0.0;
    }
    let closing =
        ((v.x - velocity.x) * to.x + (v.y - velocity.y) * to.y + (v.z - velocity.z) * to.z) / range;
    let speed = (v.x * v.x + v.y * v.y + v.z * v.z).sqrt();
    let ticks = if closing > 0.0 {
        range / closing
    } else if speed > 0.0 {
        range / speed
    } else {
        0.0
    };
    #[allow(clippy::cast_precision_loss)]
    let life = projectile.remaining_ticks.max(0) as f32;
    ticks.min(life)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::projectiles::{SeekerLaw, guide};

    const fn v(x: f32, y: f32, z: f32) -> Vector3 {
        Vector3 { x, y, z }
    }

    fn missile(position: Vector3, velocity: Vector3) -> Projectile {
        Projectile {
            position,
            velocity,
            acceleration: Vector3::default(),
            remaining_ticks: 724,
            elapsed_ticks: 0,
            damage: 1.0,
            heat_payload: 0.0,
            source: 1,
            target: Some(9),
            impact_effect: 3,
            weapon_type: 4,
            streak: false,
            carries_light: false,
            moved: Vector3::default(),
            trail_ticks: 0,
            trail_start: position,
            ordnance_camera: false,
            arrived: None,
        }
    }

    /// **A target standing still is aimed at exactly**: the lead at zero
    /// velocity is today's aim, to the bit.
    #[test]
    fn a_still_target_is_its_own_point() {
        let shot = missile(v(10.0, 500.0, -3.0), v(1.0, 0.0, 100.0));
        let at = v(123.25, 640.5, 40_000.75);
        let led = led(&shot, at, Vector3::default());
        assert_eq!(
            (led.x.to_bits(), led.y.to_bits(), led.z.to_bits()),
            (at.x.to_bits(), at.y.to_bits(), at.z.to_bits())
        );
    }

    /// **A crossing target is led by its velocity times the range over the
    /// closing speed**; one walking away is led on along the line, met
    /// later; one closing, sooner.
    #[test]
    fn a_moving_target_is_led_by_the_time_to_go() {
        let shot = missile(v(0.0, 0.0, 0.0), v(0.0, 0.0, 100.0));
        let at = v(0.0, 0.0, 20_000.0);
        // Square across at 8 a tick: closing 100, 200 ticks to go.
        let led_across = led(&shot, at, v(8.0, 0.0, 0.0));
        assert_eq!((led_across.x, led_across.z), (1_600.0, 20_000.0));
        // Away at 8: closing 92, 217.4 ticks.
        let away = time_to_go(&shot, at, v(0.0, 0.0, 8.0));
        assert!((away - 20_000.0 / 92.0).abs() < 1e-3, "{away}");
        // Toward at 8: closing 108.
        let toward = time_to_go(&shot, at, v(0.0, 0.0, -8.0));
        assert!((toward - 20_000.0 / 108.0).abs() < 1e-3, "{toward}");
    }

    /// **A shot not closing takes its own speed; none goes past its life.**
    #[test]
    fn the_time_to_go_is_bounded() {
        // Flying abeam of its target: no closing speed, the range over the
        // shot's speed.
        let abeam = missile(v(0.0, 0.0, 0.0), v(100.0, 0.0, 0.0));
        let ticks = time_to_go(&abeam, v(0.0, 0.0, 10_000.0), v(0.0, 0.0, 0.0));
        assert!((ticks - 100.0).abs() < 1e-3, "{ticks}");
        // A target outrunning a slow shot: the range over the speed.
        let slow = missile(v(0.0, 0.0, 0.0), v(0.0, 0.0, 5.0));
        let ticks = time_to_go(&slow, v(0.0, 0.0, 1_000.0), v(0.0, 0.0, 8.0));
        assert!((ticks - 200.0).abs() < 1e-3, "{ticks}");
        // Never past the ticks it has left.
        let mut old = missile(v(0.0, 0.0, 0.0), v(0.0, 0.0, 100.0));
        old.remaining_ticks = 50;
        assert_eq!(
            time_to_go(&old, v(0.0, 0.0, 60_000.0), v(8.0, 0.0, 0.0)),
            50.0
        );
        old.remaining_ticks = -3;
        assert_eq!(
            time_to_go(&old, v(0.0, 0.0, 60_000.0), v(8.0, 0.0, 0.0)),
            0.0
        );
        // At the point: nothing to go.
        assert_eq!(time_to_go(&old, v(0.0, 0.0, 0.0), v(8.0, 0.0, 0.0)), 0.0);
    }

    /// **The pull is unchanged; only its point moves**: a 100-unit-a-tick
    /// missile launched at a target 200 m off crossing at 8 units a tick
    /// (14.5 m/s), steered each tick by the 16-bit seeker, passes behind it
    /// in pursuit and meets it led, a point mass against the target's
    /// point.
    #[test]
    fn a_led_missile_meets_a_crossing_target_that_pursuit_misses() {
        let closest = |lead: bool| {
            let mut shot = missile(v(0.0, 0.0, 0.0), v(0.0, 0.0, 100.0));
            let mut target = v(0.0, 0.0, 40_000.0);
            let walk = v(8.0, 0.0, 0.0);
            let mut best = f32::MAX;
            for _ in 0..700 {
                target = v(target.x + walk.x, target.y, target.z);
                let at = if lead {
                    led(&shot, target, walk)
                } else {
                    target
                };
                if !guide(
                    &mut shot,
                    at,
                    SeekerLaw::SixteenBit,
                    crate::missile_let_go::MissileLetGo::LetGo,
                ) {
                    break;
                }
                let a = shot.acceleration;
                shot.position = v(
                    shot.position.x + shot.velocity.x + 0.5 * a.x,
                    shot.position.y + shot.velocity.y + 0.5 * a.y,
                    shot.position.z + shot.velocity.z + 0.5 * a.z,
                );
                shot.velocity = v(
                    shot.velocity.x + a.x,
                    shot.velocity.y + a.y,
                    shot.velocity.z + a.z,
                );
                let d = v(
                    target.x - shot.position.x,
                    target.y - shot.position.y,
                    target.z - shot.position.z,
                );
                best = best.min((d.x * d.x + d.y * d.y + d.z * d.z).sqrt());
            }
            best
        };
        let (pursuit, lead) = (closest(false), closest(true));
        assert!(pursuit > 500.0, "pursuit passes behind: {pursuit}");
        assert!(lead < 100.0, "the lead meets it: {lead}");
    }
}
