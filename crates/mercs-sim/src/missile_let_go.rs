//! **A missile that misses lets go** (Enhanced, `RULE` version 94, ADR 0163;
//! round nine's missile-let-go, the owner's option (a) of missile-hang's
//! question: "a miss lets go").
//!
//! **What both original builds do.** The seeker (16-bit `0x10011A5E`, 8-bit
//! `0x1000C370`) only turns a missile: each update its acceleration is the
//! unit vector to the target less the unit vector along the flight
//! ([`crate::projectiles::seek`]), which is zero on the line and brakes the
//! shot everywhere off it. A missile that passes its target is braked while
//! it turns round and, once pointed back at it, is never sped up again: it
//! crawls at under a unit a tick until its life ends (a Streak's 543 ticks, an
//! LRM's 724). Nothing in either build's update removes a slow shot. A pilot
//! sees it as a missile that "sits still in space" after a miss (wave 5's
//! MC7; `docs/behavior/weapons-and-projectiles.md`). Against a target
//! crossing the line at 8 units a tick, 157 to 172 of 192 Streaks hang so
//! (`mercs-app`'s `missile_aim_comparison::streaks_at_a_crossing_target`).
//!
//! **The departure, Enhanced only.** Under [`MissileLetGo::LetGo`], a guided
//! shot whose target is more than 90 degrees off its flight (the velocity and
//! the vector to the point it steers at have a negative dot product: it has
//! passed the target) drops the lock as a dead target's missile does in both
//! builds: its acceleration zeroed and its target cleared, so from that update
//! it flies straight on at the velocity it had, unguided, and ends as any
//! unguided shot does (the swept test against every target and the scenery,
//! the ground, the expiry). It never takes the lock again. The test is made
//! where the seeker runs, before its pull is written, so the update that finds
//! the target behind is the first one flown straight.
//!
//! **Every shot that carries a target**: a guided launcher's (`record+0x28`:
//! every LRM, every Streak, both NARCs, `cTorpedo` and both Arrow IVs), a
//! player's, an AI's or another pilot's, whatever lock it took (the reticle's
//! or a beacon's). The plain SRMs carry none and are untouched; so is a shot
//! that arrives (the seeker's metre, [`crate::projectiles::Aim::Position`]),
//! which is taken before it can pass. [`MissileLetGo::Crawl`] is both builds'
//! crawl (Classic, every recording made before `RULE` version 94,
//! `MERCS_MISSILE_LET_GO=crawl`).

use crate::movement::Vector3;

/// Whether a guided shot that has passed its target lets go of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MissileLetGo {
    /// **Both original builds'**: the seeker steers on whatever the angle,
    /// and a missile that passes its target turns round and crawls.
    #[default]
    Crawl,
    /// **Enhanced's**: a shot whose target is more than 90 degrees off its
    /// flight drops the lock and flies on straight.
    LetGo,
}

/// **Whether a shot flying at `velocity` has passed the point `to` away**:
/// the angle between them is past 90 degrees (their dot product below
/// zero). A shot standing still, or one at the point, has passed nothing.
#[must_use]
pub fn passed(velocity: Vector3, to: Vector3) -> bool {
    velocity.x * to.x + velocity.y * to.y + velocity.z * to.z < 0.0
}

#[cfg(test)]
mod tests {
    use super::*;

    const fn v(x: f32, y: f32, z: f32) -> Vector3 {
        Vector3 { x, y, z }
    }

    /// **The test is the angle, past 90 degrees**: ahead and abeam are not
    /// passed, anything behind is; a still shot has passed nothing.
    #[test]
    fn a_target_is_passed_past_ninety_degrees() {
        let flight = v(0.0, 0.0, 40.0);
        assert!(!passed(flight, v(0.0, 0.0, 100.0)), "dead ahead");
        assert!(!passed(flight, v(500.0, 0.0, 1.0)), "just short of abeam");
        assert!(!passed(flight, v(500.0, 0.0, 0.0)), "abeam is not past");
        assert!(passed(flight, v(500.0, 0.0, -1.0)), "just past abeam");
        assert!(passed(flight, v(0.0, -30.0, -100.0)), "behind and below");
        assert!(
            !passed(v(0.0, 0.0, 0.0), v(0.0, 0.0, -100.0)),
            "a still shot"
        );
    }
}
