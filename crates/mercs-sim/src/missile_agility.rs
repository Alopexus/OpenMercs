//! **A guided missile turns less sharply** (Enhanced, `RULE` version 111,
//! ADR 0226; the missiles lane, the owner's "reducing missile maneuverability
//! just enough that a mech using it's jump jets can successfully juke an
//! incoming stream of LRMs or an ARROW IV warhead", 2026-12-04).
//!
//! **What both original builds do.** The seeker (16-bit `0x10011A5E`, 8-bit
//! `0x1000C370`) writes the shot's acceleration each update: the unit vector
//! to the point it steers at (scaled by 0.95 inside 3,000 units in the
//! 16-bit build) less the unit vector along its flight
//! ([`crate::projectiles::seek`]). Across the flight that is about 0.95 times
//! the angle between the two a tick squared, so an LRM at 100 units a tick
//! swings its heading onto the line of sight with a lag of about 105 ticks
//! (0.6 s), whatever the target does, and under Enhanced's lead (`RULE`
//! 100, [`crate::missile_lead`]) onto where the target will be.
//!
//! **The departure, Enhanced only.** Under [`MissileAgility::Sluggish`] the
//! acceleration the seeker has just written is scaled by a gain below one
//! ([`SLUGGISH_GAIN`]) for every guided shot **but a Streak's**: the same
//! pull, toward the same point, only weaker, so the shot's heading lags the
//! line of sight by `1 / gain` times as long and a target that changes its
//! velocity late (a jump jet's push across the line) leaves it behind. The
//! braking term along the flight is scaled with it. The seeker itself
//! ([`crate::projectiles::guide`], [`crate::projectiles::seek`]) is not
//! touched: the scale is applied after it, where [`crate::projectiles`]'s
//! `steer` returns, and a net game's client applies it to the drawn copies
//! of others' missiles the same way.
//!
//! **Which shots.** A shot carries a target only from a guided launcher
//! (`record+0x28`, nineteen records): the LRMs, the Streaks, both NARCs,
//! `cTorpedo` and both Arrow IVs. The plain SRMs are unguided and carry
//! none. **The Streaks share the LRMs' weapon type** (4; the infantry
//! Streaks' is 3), so the type cannot part them: a shot carries whether a
//! Streak fired it ([`crate::projectiles::Projectile::streak`], from its
//! mount's record, [`crate::weapon_catalog::is_streak`]), and the owner's
//! "All except for Streak SRMs, which should remain nimble" is every guided
//! shot that is not a Streak's. A player's, an AI's, another pilot's.
//!
//! [`MissileAgility::Recovered`] is both builds' (Classic, every recording
//! made before `RULE` version 111, `MERCS_MISSILE_AGILITY=recovered`).

use crate::movement::Vector3;
use crate::projectiles::Projectile;

/// How sharply a guided shot turns.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MissileAgility {
    /// **Both original builds'**: the seeker's acceleration as written.
    #[default]
    Recovered,
    /// **Enhanced's**: the seeker's acceleration scaled by the pool's gain
    /// ([`SLUGGISH_GAIN`]) for every guided shot but a Streak's.
    Sluggish,
}

/// **The gain [`MissileAgility::Sluggish`] steers at**: about a third of
/// the recovered pull, so a shot's heading lags its line of sight about
/// three times as long (1.7 s where it was 0.6). Tuned with
/// `mercs-session`'s `missile_juke` (ADR 0226, the recommendation the
/// owner is shown).
pub const SLUGGISH_GAIN: f32 = 0.35;

/// **How near its arrival a shot must be for the gain to act**, in ticks
/// of its own flight: its range to the point it steers at over its own
/// speed. Farther out the seeker steers as recovered, so a shot launched
/// along the crosshair still swings onto a target walking straight (or
/// onto `RULE` 100's lead); inside, a late change of the target's course
/// is followed sluggishly. One second; `f32::INFINITY` would be the gain
/// over the whole flight.
pub const SLUGGISH_WITHIN_TICKS: f32 = 181.0;

/// **The sluggish rule's two numbers**: the gain, and the time to go
/// inside which it acts.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sluggish {
    pub gain: f32,
    pub within_ticks: f32,
}

/// The rule's own numbers, [`SLUGGISH_GAIN`] within
/// [`SLUGGISH_WITHIN_TICKS`].
pub const SLUGGISH: Sluggish = Sluggish {
    gain: SLUGGISH_GAIN,
    within_ticks: SLUGGISH_WITHIN_TICKS,
};

/// **One update's damping**, after the seeker has written the shot's
/// acceleration toward `at`: under [`MissileAgility::Sluggish`], for a shot
/// that still carries a target, is not a Streak and is within
/// `sluggish.within_ticks` of `at` at its own speed, the acceleration scaled
/// by `sluggish.gain`. Anything else is left as the seeker wrote it.
pub fn damp(projectile: &mut Projectile, at: Vector3, rule: MissileAgility, sluggish: Sluggish) {
    if rule != MissileAgility::Sluggish || projectile.target.is_none() || projectile.streak {
        return;
    }
    let v = projectile.velocity;
    let speed = (v.x * v.x + v.y * v.y + v.z * v.z).sqrt();
    let to = Vector3 {
        x: at.x - projectile.position.x,
        y: at.y - projectile.position.y,
        z: at.z - projectile.position.z,
    };
    let range = (to.x * to.x + to.y * to.y + to.z * to.z).sqrt();
    if range > sluggish.within_ticks * speed {
        return;
    }
    projectile.acceleration.x *= sluggish.gain;
    projectile.acceleration.y *= sluggish.gain;
    projectile.acceleration.z *= sluggish.gain;
}

#[cfg(test)]
mod tests {
    use super::*;

    const HALF: Sluggish = Sluggish {
        gain: 0.5,
        within_ticks: f32::INFINITY,
    };
    const AT: Vector3 = Vector3 {
        x: 0.0,
        y: 0.0,
        z: 30_000.0,
    };

    fn shot(streak: bool, target: Option<u32>) -> Projectile {
        Projectile {
            position: Vector3::default(),
            velocity: Vector3 {
                x: 0.0,
                y: 0.0,
                z: 100.0,
            },
            acceleration: Vector3 {
                x: 0.8,
                y: -0.2,
                z: -0.4,
            },
            remaining_ticks: 724,
            elapsed_ticks: 0,
            damage: 1.0,
            heat_payload: 0.0,
            source: 1,
            target,
            impact_effect: 3,
            weapon_type: 4,
            streak,
            carries_light: false,
            moved: Vector3::default(),
            trail_ticks: 0,
            trail_start: Vector3::default(),
            ordnance_camera: false,
            arrived: None,
        }
    }

    /// **Sluggish scales a guided LRM's, NARC's, torpedo's and Arrow IV's
    /// pull and leaves a Streak's**; Recovered leaves every one; a shot
    /// with no target is not touched.
    #[test]
    fn only_a_guided_shot_but_a_streak_is_damped() {
        for weapon_type in [4, 9, 10, 12] {
            let shot = |streak, target| Projectile {
                weapon_type,
                ..shot(streak, target)
            };
            let mut s = shot(false, Some(7));
            damp(&mut s, AT, MissileAgility::Sluggish, HALF);
            assert_eq!(
                s.acceleration,
                Vector3 {
                    x: 0.4,
                    y: -0.1,
                    z: -0.2
                },
                "type {weapon_type}"
            );
            let mut s = shot(false, Some(7));
            damp(&mut s, AT, MissileAgility::Recovered, HALF);
            assert_eq!(s.acceleration, shot(false, Some(7)).acceleration);
        }
        let mut streak = shot(true, Some(7));
        damp(&mut streak, AT, MissileAgility::Sluggish, HALF);
        assert_eq!(streak.acceleration, shot(true, Some(7)).acceleration);
        let mut loose = shot(false, None);
        damp(&mut loose, AT, MissileAgility::Sluggish, HALF);
        assert_eq!(loose.acceleration, shot(false, None).acceleration);
    }

    /// **The gain acts only within its time to go**: a shot 300 ticks out
    /// at 100 units a tick is left as recovered under a 200-tick window and
    /// damped under a 400-tick one.
    #[test]
    fn the_gain_acts_only_within_its_time_to_go() {
        let window = |within_ticks| Sluggish {
            gain: 0.5,
            within_ticks,
        };
        let mut far = shot(false, Some(7));
        damp(&mut far, AT, MissileAgility::Sluggish, window(200.0));
        assert_eq!(far.acceleration, shot(false, Some(7)).acceleration);
        let mut near = shot(false, Some(7));
        damp(&mut near, AT, MissileAgility::Sluggish, window(400.0));
        assert_eq!(near.acceleration.x, 0.4);
    }

    /// **The Streaks are six of the nineteen guided records** (the type
    /// cannot part them: they share the LRMs' 4, the infantry's 3), and
    /// every other guided record is damped.
    #[test]
    fn the_streaks_are_six_of_the_guided_records() {
        let mut streaks = Vec::new();
        let mut others = Vec::new();
        for record in &crate::weapon_catalog::CATALOG {
            let (name, class) = (record.name, record.class);
            if !class.guided {
                continue;
            }
            let index = crate::weapon_catalog::index_of(name).expect("a record");
            if !crate::weapon_catalog::is_streak(index) {
                others.push(name);
            } else {
                streaks.push(name);
            }
        }
        assert_eq!(
            streaks,
            ["cSSRM6", "cSSRM4", "cSSRM2", "cInfSSRM", "SSRM2", "InfSSRM"]
        );
        assert_eq!(
            others,
            [
                "cLRM20", "cLRM15", "cLRM10", "cLRM5", "cNARC", "cTorpedo", "cArrowIV", "LRM20",
                "LRM15", "LRM10", "LRM5", "NARC", "ArrowIV"
            ]
        );
    }
}
