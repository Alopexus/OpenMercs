//! The missile lock: the cone, the dwell and the three bits the HUD draws.
//!
//! Recovered from `0x1006D794`, the update the original runs once per Mech
//! update right after the target handle is settled (`0x1003A8AC`,
//! `0x10058BB1`). The whole reading is in
//! `docs/behavior/weapons-and-projectiles.md`, *The lock's lifecycle*; this
//! module is the state machine and nothing else, so a caller supplies the
//! geometry and this decides.
//!
//! **The three bits are three different quantities**, which is the thing to
//! keep hold of: [`TargetLock::in_cone`] is where the aim is *this instant*,
//! [`TargetLock::acquiring`] is the dwell running, and [`TargetLock::locked`]
//! is the lock itself. The HUD's `RCLPLOC` is the first, not a weaker form of
//! the third.

/// The half-angle of the lock cone, on each axis independently.
///
/// `[0x10088410]` is the `16.0` both `fabs` comparisons are made against
/// (`0x1006DB0B`, `0x1006DB2D`), and the value the update writes for an
/// out-of-band target is `17.0` — one degree outside, so the sentinel denies
/// the lock through the same comparison rather than through a second branch.
/// That the two constants sit one apart is what makes the reading legible.
pub const LOCK_CONE_DEGREES: f32 = 16.0;

/// How long the aim must be held in the cone, in ticks: `0x16A`.
///
/// **Exactly two seconds** at the simulation's 181 ticks a second, and it
/// passes the `trunc(181 x s)` tick-family check this project applies to every
/// recovered duration.
pub const LOCK_DWELL_TICKS: i32 = 362;

/// What the lock needs to know about the world this tick.
///
/// Gathered by the caller because this module reads no runtime. Every angle is
/// in degrees and every angle is an **error**: zero when the pilot is aiming
/// exactly at the target.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct LockConditions {
    /// Whether a guided weapon is selected — the class's `+0x28`.
    pub guided: bool,
    /// Whether a target is held at all, and whether it is one that may be
    /// locked.
    ///
    /// The update refuses a handle that is zero, that carries the invalid bit
    /// `0x1000`, or whose family is `0x0100` — **the navigation markers**. A
    /// nav point cannot be locked, which is what that rejected family bit is.
    pub target: bool,
    /// Whether the target lies in the selected weapon's own range band; see
    /// [`crate::weapons::WeaponClass::locks_at`].
    pub in_band: bool,
    /// Where the aim is against the target, left and right.
    pub yaw_error_degrees: f32,
    /// The same up and down.
    pub pitch_error_degrees: f32,
    /// Whether the target carries a beacon, which locks it at once.
    pub beacon: bool,
}

/// The lock's own state, one per Mech.
///
/// The original keeps it in the Mech's `+0xE40` flags word and its dwell
/// counter at `+0xDBC`. Kept apart here because those bits share the word with
/// much else that is nothing to do with locking.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct TargetLock {
    /// `+0xDBC`: the dwell, counting **down** to zero while the aim holds and
    /// back up while it does not.
    pub dwell_ticks: i32,
    /// `+0xE40 & 0x0040`: the dwell is live — acquiring, or holding a lock.
    pub acquiring: bool,
    /// `+0xE40 & 0x0080`: **the lock is made.** This is the bit the firing
    /// path samples when it latches a target onto a weapon slot, and the bit
    /// the HUD's `RCLGLOC` draws.
    pub locked: bool,
    /// `+0xE40 & 0x8000`: the aim is inside the cone **this instant**. The
    /// HUD's `RCLPLOC`.
    pub in_cone: bool,
}

impl TargetLock {
    /// Run one update.
    ///
    /// The order is the original's and it matters: the lock is **dropped at
    /// the head of every update and re-earned**, so a lock is never held by
    /// inertia. (The original has one exception, a gate on the target
    /// object's `+0x10` and `+0x1B4` that lets an established lock survive an
    /// update without re-earning it; what those two fields are was not
    /// recovered, and without them the exception cannot be reproduced. It
    /// costs nothing visible: a lock that would survive by the exception is
    /// re-earned the same tick by the path below, because nothing about the
    /// aim has changed.)
    pub fn update(&mut self, conditions: &LockConditions, delta_ticks: i32) {
        self.locked = false;

        // Nothing to lock with, or nothing that may be locked.
        if !conditions.guided || !conditions.target {
            self.in_cone = false;
            self.acquiring = false;
            return;
        }

        // **A beacon skips the band, the cone and the dwell together.** See
        // `docs/behavior/weapons-and-projectiles.md`: the bit is set at
        // impact by a projectile whose class authored it, and the two `NARC`
        // records are the only ones that do.
        if conditions.beacon {
            self.dwell_ticks = 0;
            self.acquiring = true;
            self.locked = true;
            self.in_cone = true;
            return;
        }

        // Out of band the update writes one degree outside the cone rather
        // than branching, so the cone test below is the only place a lock is
        // refused for aim.
        let (yaw, pitch) = if conditions.in_band {
            (conditions.yaw_error_degrees, conditions.pitch_error_degrees)
        } else {
            self.in_cone = false;
            (LOCK_CONE_DEGREES + 1.0, LOCK_CONE_DEGREES + 1.0)
        };

        if conditions.in_band && yaw.abs() < LOCK_CONE_DEGREES && pitch.abs() < LOCK_CONE_DEGREES {
            self.in_cone = true;
            if self.acquiring {
                if self.dwell_ticks <= 0 {
                    self.dwell_ticks = 0;
                    self.locked = true;
                } else {
                    self.dwell_ticks -= delta_ticks;
                }
            } else {
                self.acquiring = true;
                self.dwell_ticks = LOCK_DWELL_TICKS;
            }
        } else {
            self.in_cone = false;
            // **The dwell decays rather than resetting.** A glance away does
            // not cost the pilot the whole two seconds again, and the lock is
            // only given up once the counter has climbed the whole way back.
            if self.acquiring {
                self.dwell_ticks += delta_ticks;
                if self.dwell_ticks >= LOCK_DWELL_TICKS {
                    self.acquiring = false;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A lock made by holding `conditions` until it is, so no test has to
    /// encode the dwell's length a second time.
    fn locked_on(conditions: &LockConditions) -> TargetLock {
        let mut lock = TargetLock::default();
        for _ in 0..LOCK_DWELL_TICKS + 8 {
            lock.update(conditions, 1);
            if lock.locked {
                return lock;
            }
        }
        panic!("the aim held and no lock was made");
    }

    fn holding() -> LockConditions {
        LockConditions {
            guided: true,
            target: true,
            in_band: true,
            yaw_error_degrees: 0.0,
            pitch_error_degrees: 0.0,
            beacon: false,
        }
    }

    /// The dwell is two seconds and the lock arrives on the tick after it
    /// reaches zero, not on the tick it does.
    #[test]
    fn a_held_aim_locks_after_the_dwell() {
        let mut lock = TargetLock::default();
        let conditions = holding();
        lock.update(&conditions, 1);
        assert!(lock.acquiring && lock.in_cone && !lock.locked);
        assert_eq!(lock.dwell_ticks, LOCK_DWELL_TICKS);
        for _ in 0..LOCK_DWELL_TICKS {
            assert!(!lock.locked, "locked early at {}", lock.dwell_ticks);
            lock.update(&conditions, 1);
        }
        assert_eq!(lock.dwell_ticks, 0);
        lock.update(&conditions, 1);
        assert!(lock.locked, "the lock is made once the dwell is spent");
    }

    /// Outside the cone the dwell climbs back, and the lock is given up only
    /// when it has climbed the whole way.
    #[test]
    fn the_dwell_decays_rather_than_resetting() {
        let holding = holding();
        let mut lock = locked_on(&holding);

        let away = LockConditions {
            yaw_error_degrees: LOCK_CONE_DEGREES + 5.0,
            ..holding
        };
        lock.update(&away, 1);
        assert!(!lock.in_cone, "the aim is off the target");
        assert!(!lock.locked, "the lock goes with it");
        assert!(lock.acquiring, "but the dwell is still live");
        assert_eq!(lock.dwell_ticks, 1);

        // Back on target before it has climbed the whole way: what is left is
        // one tick, not the full two seconds.
        lock.update(&holding, 1);
        assert!(lock.in_cone && lock.acquiring);
        lock.update(&holding, 1);
        assert!(lock.locked, "the lock comes back at once");
    }

    #[test]
    fn a_long_look_away_gives_the_lock_up() {
        let holding = holding();
        let mut lock = locked_on(&holding);
        let away = LockConditions {
            in_band: false,
            ..holding
        };
        for _ in 0..LOCK_DWELL_TICKS {
            lock.update(&away, 1);
        }
        assert!(!lock.acquiring, "the dwell climbed the whole way back");
        lock.update(&holding, 1);
        assert_eq!(
            lock.dwell_ticks, LOCK_DWELL_TICKS,
            "and the next acquisition starts from the top"
        );
    }

    /// A beacon is the whole of the test: no band, no cone, no dwell.
    #[test]
    fn a_beacon_locks_at_once() {
        let mut lock = TargetLock::default();
        let beaconed = LockConditions {
            in_band: false,
            yaw_error_degrees: 180.0,
            pitch_error_degrees: 90.0,
            beacon: true,
            ..holding()
        };
        lock.update(&beaconed, 1);
        assert!(lock.locked && lock.in_cone && lock.acquiring);
        assert_eq!(lock.dwell_ticks, 0);
    }

    /// A direct-fire weapon never locks, however good the aim.
    #[test]
    fn an_unguided_weapon_never_locks() {
        let mut lock = TargetLock::default();
        let unguided = LockConditions {
            guided: false,
            ..holding()
        };
        for _ in 0..LOCK_DWELL_TICKS * 2 {
            lock.update(&unguided, 1);
        }
        assert!(!lock.locked && !lock.acquiring && !lock.in_cone);
    }

    /// Losing the target drops everything, which is what the update's early
    /// arm does when the handle is absent, invalid, or a navigation marker.
    #[test]
    fn losing_the_target_drops_the_lock() {
        let holding = holding();
        let mut lock = locked_on(&holding);
        lock.update(
            &LockConditions {
                target: false,
                ..holding
            },
            1,
        );
        assert!(!lock.locked && !lock.acquiring && !lock.in_cone);
    }
}
