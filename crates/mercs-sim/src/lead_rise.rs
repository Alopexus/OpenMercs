//! **A guided missile leads a target up and down a slope** (Enhanced, `RULE`
//! version 115, ADR 0236; the owner's checklist of 2026-12-06, of
//! `mou1scn1`: "our Missile trackers don't properly compensate for targets
//! that are traversing up or down a slope and so the seeking behaviour
//! either over or undershoots targets in this scenario").
//!
//! **The fault.** Enhanced's seeker leads an actor by its integration's
//! velocity (`RULE` 100, [`crate::missile_lead`]), and a Mech walking on the
//! ground has none upward: the physical update suppresses a supported
//! actor's vertical acceleration and the snap onto its surface writes its
//! vertical velocity back to zero each update
//! ([`crate::mech::MechState::plant_on_ground`]), so its height follows the
//! ground by position alone. Its lead covered `x` and `z`; the missile
//! steered at the height the target stood at, and met it a body's height
//! under (walking away uphill) or over (walking toward it downhill) at a
//! walker's pace from 400 m. `RULE` 111's damping
//! ([`crate::missile_agility`]) weakens the late correction, all of it pitch.
//!
//! **The departure, Enhanced only.** Under [`LeadRise::Ground`] an actor on
//! the ground ([`on_the_ground`]) is led by **the ground's rise under it**:
//! its horizontal velocity along the face it stands on
//! ([`crate::support::SupportSurface::normal_at`], the face the drive's
//! slope pull reads), `-(n.x * v.x + n.z * v.z) / n.y`, no steeper than the
//! steepest descent the ground-follow band follows
//! ([`crate::walk_off::steepest_followed`], 45 degrees). Not its position's
//! change over the last update: a step up a kerb would read as a climb as
//! fast as the kerb is tall and be led by it for the whole flight. An actor
//! in the air (jumping, falling, a lifting jet's climb the snap keeps under
//! ADR 0124, [`crate::jump_lift`]), a flyer and a height-pinned craft keep their integration's
//! vertical velocity. The HUD's lead marker reads the same velocity
//! ([`crate::mission_runtime::MissionRuntime::lead_velocity`]).
//!
//! **Classic keeps its pursuit**: the original's seeker steers at where the
//! target is ([`crate::missile_lead::MissileLead::Pursuit`]) and reads no
//! velocity, so this rule has nothing to change there. [`LeadRise::Level`]
//! is both builds' lead velocity (Classic's column, every recording made
//! before `RULE` version 115, `MERCS_LEAD_RISE=level`).

use crate::mech::MechState;
use crate::movement::Vector3;
use mercs_maths::Maths;

/// Whether a lead takes the ground's rise under an actor walking on it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LeadRise {
    /// **Both builds' velocity**: the integration's, no vertical part for
    /// an actor on the ground. Classic's column and every recording made
    /// before `RULE` version 115.
    #[default]
    Level,
    /// **Enhanced's**: an actor on the ground is led by the rise of the
    /// face it walks on.
    Ground,
}

impl LeadRise {
    /// Whether the ground's rise is taken.
    #[must_use]
    pub fn ground(self) -> bool {
        self == Self::Ground
    }
}

/// **The rise of a face under a horizontal velocity**, world units a tick:
/// the velocity `(vx, vz)` carried along the face whose upward unit normal is
/// `normal`, `-(n.x * vx + n.z * vz) / n.y`; held to the steepest descent the
/// ground-follow band follows ([`crate::walk_off::steepest_followed`]) times
/// the horizontal speed, either way. Nothing for a face that does not face
/// up.
#[must_use]
pub fn rise(normal: Vector3, vx: f32, vz: f32) -> f32 {
    if normal.y <= 0.0 {
        return 0.0;
    }
    let rise = -(normal.x * vx + normal.z * vz) / normal.y;
    let limit = crate::walk_off::steepest_followed() * vx.hypotenuse(vz);
    rise.clamp(-limit, limit)
}

/// **Whether `mech` walks on the ground**, as the rule takes it: supported,
/// its vertical velocity the snap's zero (not a lifting jet's climb the
/// snap keeps), not a flyer (which stands on the air over its ground, as
/// the slope pull takes it) and not a craft whose class sets its height
/// ([`crate::actor_rest::height_pinned`]). A Mech walking, standing or
/// skating after a landing; a tank or a crawler on the integrated rule.
#[must_use]
pub fn on_the_ground(mech: &MechState) -> bool {
    #[allow(clippy::float_cmp)]
    let snapped = mech.motion_y.velocity == 0.0;
    mech.supported && snapped && !mech.flies() && !crate::actor_rest::height_pinned(mech)
}

/// **The velocity `mech` is led by under `rule`**, world units a tick: its
/// integration's, with the ground's rise in place of its vertical part
/// under [`LeadRise::Ground`] where it walks on the ground. `normal` answers
/// the upward unit normal of the face under a point, `None` where that is
/// level ([`crate::support::SupportSurface::normal_at`]); it is asked once,
/// at [`MechState::support_query`], and only then.
#[must_use]
pub fn velocity<N>(rule: LeadRise, mech: &MechState, normal: N) -> Vector3
where
    N: FnOnce(Vector3) -> Option<Vector3>,
{
    let (x, z) = (mech.motion_x.velocity, mech.motion_z.velocity);
    let y = if rule.ground() && on_the_ground(mech) {
        normal(mech.support_query()).map_or(0.0, |n| rise(n, x, z))
    } else {
        mech.motion_y.velocity
    };
    Vector3 { x, y, z }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The upward unit normal of a plane rising `degrees` toward `+z`.
    fn up_z(degrees: f32) -> Vector3 {
        let (s, c) = degrees.to_radians().sin_cos();
        Vector3 {
            x: 0.0,
            y: c,
            z: -s,
        }
    }

    /// **The rise of a 35-degree face at 6 units a tick** is `6 tan 35`,
    /// 4.2, up the face and down it; nothing across it or on the level.
    #[test]
    fn a_face_rises_by_its_slope_along_the_velocity() {
        let n = up_z(35.0);
        let up = rise(n, 0.0, 6.0);
        assert!((up - 6.0 * 35f32.to_radians().tan()).abs() < 1e-4, "{up}");
        assert!((up - 4.2).abs() < 0.01, "{up}");
        assert!((rise(n, 0.0, -6.0) + up).abs() < 1e-6);
        assert!(rise(n, 6.0, 0.0).abs() < 1e-6, "across the face");
        let level = Vector3 {
            x: 0.0,
            y: 1.0,
            z: 0.0,
        };
        assert_eq!(rise(level, 3.0, 6.0), 0.0);
    }

    /// **No steeper than 45 degrees**: a 70-degree face at 6 a tick rises 6,
    /// not 16.5; a face that does not face up gives nothing.
    #[test]
    fn the_rise_is_held_to_the_steepest_the_band_follows() {
        let steep = rise(up_z(70.0), 0.0, 6.0);
        assert!((steep - 6.0).abs() < 1e-3, "{steep}");
        let down = rise(up_z(70.0), 0.0, -6.0);
        assert!((down + 6.0).abs() < 1e-3, "{down}");
        let wall = Vector3 {
            x: 0.0,
            y: 0.0,
            z: -1.0,
        };
        assert_eq!(rise(wall, 0.0, 6.0), 0.0);
    }
}
