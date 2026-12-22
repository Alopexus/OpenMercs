//! **A hovercraft seat's sideways drive** (`RULE` 143, ADR 0283; tester
//! feedback item 30, "strafing in the Pegasus"): a departure in Enhanced's
//! column, not a recovery. The original has no sideways drive for any actor:
//! its control block carries a throttle, a reverse, a leg yaw, a torso pan
//! and tilt and the jump jets' directions, and the drive moves an actor along
//! its heading alone (`0x1003AFF2`, [`crate::movement::classic_drive_acceleration`]).
//!
//! **Which seats.** A pilot seated in a hovercraft ([`is_hover_chassis`]:
//! `PEGASUS`, the seat `sig2scn1` authors and co-op copies, and the two
//! other hover hulls the archive authors, `SAVANNA` and `VEHICLEI`, should a
//! launch ever seat a pilot in one). No Mech, tank or aircraft, and no AI
//! actor: the runtime arms a pilot's Mech at seating
//! ([`crate::mech::MechState::hover_strafe`]) and nothing else reads
//! [`crate::mech::MechInput::strafe`].
//!
//! **The law** ([`crate::mech::MechState`]'s step, the drive):
//!
//! - The signed demand (`-1..=1`, left positive as the turn is) times the
//!   legs' impairment is the sideways command's target, in units a tick:
//!   `demand * side_share * full`, where `full` is the chassis's
//!   full-throttle forward command. The command moves to its target at
//!   `side_share * full / build_ticks` a tick, so it **builds** over
//!   `build_ticks` from rest to full and **decays** at the same rate when the
//!   demand is let go ([`step_command`]).
//! - The drive's target velocity is the forward command along the heading
//!   plus the sideways command along the pilot's left, **its length held to
//!   `total_share * full`** ([`drive_acceleration`]), and the velocity is
//!   carried to it over the same 90.5-tick response the forward drive uses.
//!   The directions come from the heading, never from positions.
//! - Only while the hull is on its support and not under thrust, and only
//!   while it is powered and piloted, as the forward drive. The sideways
//!   command takes the slope pull (`RULE` 99) along its own direction as
//!   the forward command does along the heading. The integration, the
//!   ground's support, the collision sweep and water act on the velocity
//!   the drive leaves, so a sideways step meets walls, slopes and water as a
//!   forward step does.
//! - **With the sideways command at zero the drive is the original's
//!   exactly** ([`crate::movement::classic_drive_acceleration`]): a seat
//!   that never strafes, every other seat, Classic and every recording made
//!   before `RULE` 143 step as before.
//!
//! **The numbers are a look, not a recovery** ([`StrafeTuning`]): the
//! owner flew the committed values on 2026-12-18 and kept them as they are.
//! They can still be set in flight by the session's levers
//! (`mercs_session::levers`: `MERCS_STRAFE_SPEED`, `MERCS_STRAFE_BUILD`,
//! `MERCS_STRAFE_TOTAL`).

use crate::movement::{
    ForwardBasis, HORIZONTAL_SPEED_DEAD_ZONE, SIGNED_SPEED_RAMP_TICKS, classic_commanded_speed,
};
use mercs_maths::Maths;

/// **Whether a hovercraft seat strafes** (`RULE` 143).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum HoverStrafe {
    /// No sideways drive: Classic's column and every recording made before
    /// `RULE` version 143.
    #[default]
    Off,
    /// A pilot seated in a hovercraft has the sideways drive: Enhanced's
    /// column.
    Strafe,
}

/// **The sideways drive's numbers**: a look the owner chooses in flight.
/// He flew the values committed here on 2026-12-18 and kept them ("That's
/// excellent. I'm happy with that as is"); `STAND_IN` keeps its first name.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StrafeTuning {
    /// The sideways top speed, as a share of the chassis's full-throttle
    /// forward speed. Stand-in `0.5`: as fast sideways as in reverse
    /// (14.9 m/s in the Pegasus).
    pub side_share: f32,
    /// Ticks for the sideways command to build from rest to full, and to
    /// decay from full to rest. Stand-in `45`, a quarter second: the
    /// throttle's own ramp ([`crate::movement::DRIVE_RESPONSE_TICKS`]).
    pub build_ticks: f32,
    /// The combined target speed's cap, as a share of the full-throttle
    /// forward speed. Stand-in `1.0`: forward and sideways together never
    /// ask for more than a straight run does.
    pub total_share: f32,
}

impl StrafeTuning {
    /// The committed numbers, the owner's since 2026-12-18.
    pub const STAND_IN: Self = Self {
        side_share: 0.5,
        build_ticks: crate::movement::DRIVE_RESPONSE_TICKS as f32,
        total_share: 1.0,
    };

    /// These numbers with every non-finite or out-of-range value replaced
    /// by the stand-in's: a share in `0..=4`, a build of at least one tick.
    #[must_use]
    pub fn sanitised(self) -> Self {
        let pick = |v: f32, ok: bool, stand_in: f32| if v.is_finite() && ok { v } else { stand_in };
        Self {
            side_share: pick(
                self.side_share,
                (0.0..=4.0).contains(&self.side_share),
                Self::STAND_IN.side_share,
            ),
            build_ticks: pick(
                self.build_ticks,
                self.build_ticks >= 1.0,
                Self::STAND_IN.build_ticks,
            ),
            total_share: pick(
                self.total_share,
                (0.0..=4.0).contains(&self.total_share),
                Self::STAND_IN.total_share,
            ),
        }
    }
}

impl Default for StrafeTuning {
    fn default() -> Self {
        Self::STAND_IN
    }
}

/// The chassis resources that are hovercraft, upper case: the archive's
/// three hover hulls (ADR 0275's `engine_hover` row).
pub const HOVER_CHASSIS: [&str; 3] = ["PEGASUS", "SAVANNA", "VEHICLEI"];

/// **Whether a chassis resource is a hovercraft** ([`HOVER_CHASSIS`]),
/// ignoring case. A name is the only thing that tells them: all three
/// author class 1, as every Mech does.
#[must_use]
pub fn is_hover_chassis(name: &str) -> bool {
    HOVER_CHASSIS
        .iter()
        .any(|hover| hover.eq_ignore_ascii_case(name.trim()))
}

/// The pilot's left: the heading turned a quarter the way a positive turn
/// goes (heading grows toward `+X`, so a pilot facing `+Z` has `+X` on his
/// left).
#[must_use]
pub fn left_of(forward: ForwardBasis) -> ForwardBasis {
    ForwardBasis {
        x: forward.z,
        z: -forward.x,
    }
}

/// The full-throttle forward command for a movement `capacity`, units a
/// tick: what the shares of [`StrafeTuning`] are shares of.
#[must_use]
pub fn full_speed(capacity: f32) -> f32 {
    classic_commanded_speed(1.0, capacity)
}

/// **One update of the sideways command**: `current` moved toward
/// `demand * side_share * full` by at most `side_share * full /
/// build_ticks` a tick, over `delta_ticks`. `demand` is clamped to `-1..=1`.
#[must_use]
pub fn step_command(
    current: f32,
    demand: f32,
    full: f32,
    tuning: StrafeTuning,
    delta_ticks: u32,
) -> f32 {
    let top = tuning.side_share * full.max(0.0);
    let demand = if demand.is_finite() {
        demand.clamp(-1.0, 1.0)
    } else {
        0.0
    };
    let target = demand * top;
    let rate = top / tuning.build_ticks.max(1.0) * delta_ticks as f32;
    let next = if target > current {
        (current + rate).min(target)
    } else {
        (current - rate).max(target)
    };
    // A command that has come to rest is exactly zero, so the drive goes
    // back to the original's law at once.
    if next.abs() < f32::EPSILON { 0.0 } else { next }
}

/// **The drive's acceleration with a sideways command**: the velocity
/// carried toward `forward_command` along `forward` plus `side_command`
/// along its left, that target's length held to `cap`, over the forward
/// drive's response ([`SIGNED_SPEED_RAMP_TICKS`]). The forward command takes
/// the forward drive's dead zone. With `side_command` zero this is
/// [`crate::movement::classic_drive_acceleration`]'s arithmetic, but a
/// caller wanting that exactly calls it.
#[must_use]
pub fn drive_acceleration(
    velocity: (f32, f32),
    forward_command: f32,
    side_command: f32,
    forward: ForwardBasis,
    cap: f32,
    delta_ticks: u32,
) -> (f32, f32) {
    let ahead = if forward_command < HORIZONTAL_SPEED_DEAD_ZONE
        && forward_command > -HORIZONTAL_SPEED_DEAD_ZONE
    {
        0.0
    } else {
        forward_command
    };
    let left = left_of(forward);
    let mut target_x = ahead * forward.x + side_command * left.x;
    let mut target_z = ahead * forward.z + side_command * left.z;
    let length = target_x.hypotenuse(target_z);
    if cap >= 0.0 && length > cap && length > 0.0 {
        let scale = cap / length;
        target_x *= scale;
        target_z *= scale;
    }
    let response_ticks = (delta_ticks as f32).max(SIGNED_SPEED_RAMP_TICKS);
    (
        (target_x - velocity.0) / response_ticks,
        (target_z - velocity.1) / response_ticks,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    const AHEAD: ForwardBasis = ForwardBasis { x: 0.0, z: 1.0 };

    #[test]
    fn the_hover_hulls_are_named_and_nothing_else() {
        assert!(is_hover_chassis("pegasus"));
        assert!(is_hover_chassis("PEGASUS"));
        assert!(is_hover_chassis("savanna"));
        assert!(is_hover_chassis("VehicleI"));
        for other in ["timbrwlf", "tanka", "vehiclea", "aircrfta", "", "pegasu"] {
            assert!(!is_hover_chassis(other), "{other}");
        }
    }

    /// The pilot facing `+Z` has `+X` on his left.
    #[test]
    fn the_left_is_the_heading_turned_the_way_a_positive_turn_goes() {
        let left = left_of(AHEAD);
        assert_eq!((left.x, left.z), (1.0, -0.0));
        let east = ForwardBasis { x: 1.0, z: 0.0 };
        assert_eq!(
            (left_of(east).x, left_of(east).z),
            (0.0, -1.0),
            "facing +X, the left is -Z"
        );
    }

    /// The command builds linearly to the share of full over the build,
    /// and decays at the same rate.
    #[test]
    fn the_command_builds_and_decays_over_the_build() {
        let tuning = StrafeTuning {
            side_share: 0.5,
            build_ticks: 10.0,
            total_share: 1.0,
        };
        let full = 20.0;
        let mut c = 0.0;
        for tick in 1..=10 {
            c = step_command(c, 1.0, full, tuning, 1);
            assert!((c - tick as f32).abs() < 1e-5, "tick {tick}: {c}");
        }
        c = step_command(c, 1.0, full, tuning, 1);
        assert_eq!(c, 10.0, "held at the top, half of full");
        for _ in 0..5 {
            c = step_command(c, 0.0, full, tuning, 1);
        }
        assert!((c - 5.0).abs() < 1e-5, "half decayed: {c}");
        for _ in 0..5 {
            c = step_command(c, 0.0, full, tuning, 1);
        }
        assert_eq!(c, 0.0, "at rest, exactly");
        c = step_command(c, -1.0, full, tuning, 3);
        assert!((c + 3.0).abs() < 1e-5, "signed, and by the delta: {c}");
        assert_eq!(step_command(0.0, f32::NAN, full, tuning, 1), 0.0);
        assert_eq!(step_command(0.0, 7.0, full, tuning, 100), 10.0, "clamped");
    }

    /// Sideways alone drives along the left; with forward the target's
    /// length is capped; at zero the classic drive's arithmetic.
    #[test]
    fn the_drive_combines_within_the_cap() {
        let (ax, az) = drive_acceleration((0.0, 0.0), 0.0, 9.05, AHEAD, 100.0, 1);
        assert!((ax - 0.1).abs() < 1e-6 && az.abs() < 1e-6, "{ax} {az}");
        // Forward 10 and left 10 asked, capped at 10: 7.07 each.
        let (ax, az) = drive_acceleration((0.0, 0.0), 10.0, 10.0, AHEAD, 10.0, 1);
        let target = (ax * SIGNED_SPEED_RAMP_TICKS, az * SIGNED_SPEED_RAMP_TICKS);
        assert!((target.0.hypot(target.1) - 10.0).abs() < 1e-3, "{target:?}");
        assert!((target.0 - target.1).abs() < 1e-3);
        let classic = crate::movement::classic_drive_acceleration(3.0, -2.0, 7.0, 0.6, 0.8, 1);
        let ours = drive_acceleration(
            (3.0, -2.0),
            7.0,
            0.0,
            ForwardBasis { x: 0.6, z: 0.8 },
            f32::INFINITY,
            1,
        );
        assert_eq!(classic, ours);
    }

    #[test]
    fn bad_tuning_takes_the_stand_ins() {
        let bad = StrafeTuning {
            side_share: f32::NAN,
            build_ticks: 0.0,
            total_share: -1.0,
        }
        .sanitised();
        assert_eq!(bad, StrafeTuning::STAND_IN);
        let good = StrafeTuning {
            side_share: 0.8,
            build_ticks: 90.0,
            total_share: 1.2,
        };
        assert_eq!(good.sanitised(), good);
    }
}
