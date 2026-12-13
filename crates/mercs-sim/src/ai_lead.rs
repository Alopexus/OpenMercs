//! **An AI pilot of the leading kind leads its target** (both presets, `RULE`
//! version 118, ADR 0240; the owner's checklist 3, "Yes", to "the AI does
//! not lead its guns at all"): a recovery.
//!
//! **Who.** The original's firing dispatcher `0x10005370` reads the actor's
//! `+0x1C0`, which the spawn path copies from its pilot record's `+0x18`
//! ([`crate::pilot::PilotRecord::leads`], `0x10008309`), and runs one of two
//! aim routines: the **leading** one, `0x100053AF`, where it is set, the
//! plain one, `0x10005633`, where it is not. Records 6 and 8 carry it; EASY
//! puts every actor on record 0 (`0x100733A7`), so on EASY no actor leads.
//!
//! **What the leading routine does differently** (16-bit `0x100053AF`, read
//! to its end; 8-bit `0x10003120`):
//!
//! - it first calls the lead `0x10005CAA` ([`crate::lead::predict`], the port
//!   the HUD's marker shares) with the **seated** slot's class (`mech+0xDE0`,
//!   before this tick's selection): where it writes a point, the bearing the
//!   routine was handed and the pitch it tests become the point's; where it
//!   writes none (a target standing still, a flight time past the class's
//!   lifetime or within a frame), both stay the target's;
//! - the torso's pan command is built from that bearing (`0x1000A35D`), so
//!   the torso swings ahead of a crossing target;
//! - the window it fires in is **one degree** in bearing (`[0x10087050]`,
//!   `[0x10087054]`) and ten in pitch (`[0x10087058]`, `[0x1008705C]`); the
//!   plain routine's is ten and ten;
//! - the tilt command: the 16-bit build builds it from the actor's own
//!   `+0xD8`, the **unled** pitch, so the led pitch reaches only the window's
//!   test ([`AiLead::Bearing`], Classic's column); the 8-bit build builds it
//!   from the led pitch ([`AiLead::BearingAndPitch`], Enhanced's column);
//! - it does not call `0x1000A168`, which the plain routine calls to point
//!   `+0xDC` at its target before the selection. Every arm that reaches the
//!   dispatcher in this port has resolved its target before it aims, and the
//!   one reader of `+0xDC` downstream, a guided cycle's latch, takes the
//!   handle aimed at here, so the skip changes nothing this port carries.
//!
//! Everything else is shared: the decision draw and its cadence, the
//! selection, the fire and the missile lock's roll. (Both routines also
//! draw `random_mod(3)` against a target that is not the player and fire
//! only on a zero; this port carries that in neither, and it is not this
//! rule's.)
//!
//! Every recording made before 118 and `MERCS_AI_LEAD=off` aim every pilot at
//! its target ([`AiLead::Unled`], the runtime's default).

use crate::movement::Vector3;
use crate::pilot::PilotRecord;
use crate::weapons::WeaponClass;

/// The leading routine's window in bearing, degrees each way
/// (`[0x10087050]` 1.0, `[0x10087054]` -1.0).
pub const LEAD_WINDOW_DEGREES: f32 = 1.0;

/// The frame the lead's "more than a frame" test is taken against here: one
/// tick, this simulation's update (the original's `[0x100A6644]` was the
/// frame's ticks, about 2.5 on the owner's captures).
pub const FRAME_TICKS: i32 = 1;

/// Whether an AI pilot of the leading kind leads its target (`RULE` version
/// 118).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AiLead {
    /// Every pilot aims at its target, ten degrees each way: every
    /// recording made before `RULE` version 118, and the runtime's default
    /// (harnesses, the soak).
    #[default]
    Unled,
    /// The 16-bit build's leading routine: the torso's pan and the bearing's
    /// one-degree window by the led point, the tilt by the target's own
    /// pitch. Classic's column.
    Bearing,
    /// The 8-bit build's: the tilt by the led pitch too. Enhanced's column.
    BearingAndPitch,
}

impl AiLead {
    /// Whether a pilot on `record` runs the leading routine under this rule.
    #[must_use]
    pub fn leads(self, record: &PilotRecord) -> bool {
        self != Self::Unled && record.leads
    }

    /// The window in bearing a pilot on `record` fires in, degrees each way:
    /// one for the leading routine, ten for the plain one.
    #[must_use]
    pub fn bearing_window(self, record: &PilotRecord) -> f32 {
        if self.leads(record) {
            LEAD_WINDOW_DEGREES
        } else {
            crate::mission_runtime::AI_AIM_WINDOW_DEGREES
        }
    }

    /// Whether the tilt is built from the led pitch (the 8-bit build's).
    #[must_use]
    pub fn tilts_led(self) -> bool {
        self == Self::BearingAndPitch
    }
}

/// **How far the lead moves the aim**: the point [`crate::lead::predict`]
/// writes for `class`, less the target's position, or `None` where it writes
/// none. The shooter's and the target's positions are their origins
/// (`+0x50`), as the original's; the caller adds the offset to whatever point
/// on the target it aims at.
#[must_use]
pub fn offset(
    shooter: Vector3,
    target: Vector3,
    velocity: Vector3,
    class: &WeaponClass,
) -> Option<Vector3> {
    let point = crate::lead::predict(
        shooter,
        target,
        velocity,
        class.projectile_speed,
        class.lifetime_ticks,
        FRAME_TICKS,
    )?;
    Some(Vector3 {
        x: point.x - target.x,
        y: point.y - target.y,
        z: point.z - target.z,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pilot::record;
    use crate::weapon_catalog;

    fn v(x: f32, y: f32, z: f32) -> Vector3 {
        Vector3 { x, y, z }
    }

    fn class(name: &str) -> WeaponClass {
        let index = (0..weapon_catalog::CATALOG_LEN as u32)
            .find(|i| weapon_catalog::entry_at(*i).is_some_and(|e| e.name == name))
            .unwrap_or_else(|| panic!("{name} is in the catalog"));
        weapon_catalog::class(index).expect("a class")
    }

    /// **A Mech crossing at 6 a tick at 400 m** is led by the class's
    /// flight time, the original's `t = R / (c - s)` truncated: a laser
    /// (280 a tick) by 6 x 145 = 870 units, 8.7 m; a PPC (88) by
    /// 6 x 487 = 2,922, 29.2 m; an autocannon (240) by 6 x 170 = 1,020.
    /// Crossing, `d . v` is zero and `s` is the whole speed.
    #[test]
    fn a_crossing_mech_is_led_by_the_class_flight_time() {
        let shooter = v(0.0, 0.0, 0.0);
        let target = v(0.0, 0.0, 40_000.0);
        let crossing = v(6.0, 0.0, 0.0);
        for (name, lead) in [
            ("MLAS", 870.0),
            ("LLAS", 870.0),
            ("PPC", 2_922.0),
            ("AC10", 1_020.0),
        ] {
            let o = offset(shooter, target, crossing, &class(name)).expect(name);
            assert_eq!((o.x, o.y, o.z), (lead, 0.0, 0.0), "{name}");
        }
        // At 200 m: 6 x 72 = 432 for a laser, 6 x 243 = 1,458 for a PPC.
        let near = v(0.0, 0.0, 20_000.0);
        assert_eq!(
            offset(shooter, near, crossing, &class("MLAS")).unwrap().x,
            432.0
        );
        assert_eq!(
            offset(shooter, near, crossing, &class("PPC")).unwrap().x,
            1_458.0
        );
    }

    /// **A class whose flight time passes its lifetime gets none**: a small
    /// laser (90 ticks) at 400 m needs 145.98; a medium pulse laser (144) too.
    /// So does a target standing still, and one so near the flight time is
    /// within the frame.
    #[test]
    fn no_point_past_the_lifetime_for_a_still_target_or_within_a_frame() {
        let shooter = v(0.0, 0.0, 0.0);
        let target = v(0.0, 0.0, 40_000.0);
        let crossing = v(6.0, 0.0, 0.0);
        assert_eq!(offset(shooter, target, crossing, &class("SLAS")), None);
        assert_eq!(offset(shooter, target, crossing, &class("MPLAS")), None);
        assert_eq!(
            offset(shooter, target, v(0.0, 0.0, 0.0), &class("PPC")),
            None
        );
        // 200 units at 280 a tick: t = 0.73, not more than the frame's tick.
        assert_eq!(
            offset(shooter, v(0.0, 0.0, 200.0), crossing, &class("MLAS")),
            None
        );
    }

    /// **A closing target is met sooner**: `s` is negative, `t = 40000 /
    /// 286 = 139.9`, truncated to 139, so the point is 834 units nearer.
    /// A receding one as a crossing one: `s` is the whole speed either way,
    /// `t = 40000 / 274 = 145.99`, 145.
    #[test]
    fn a_closing_target_is_met_sooner_and_a_receding_one_later() {
        let shooter = v(0.0, 0.0, 0.0);
        let target = v(0.0, 0.0, 40_000.0);
        let laser = class("MLAS");
        let closing = offset(shooter, target, v(0.0, 0.0, -6.0), &laser).unwrap();
        assert_eq!((closing.x, closing.z), (0.0, -834.0));
        let receding = offset(shooter, target, v(0.0, 0.0, 6.0), &laser).unwrap();
        assert_eq!(receding.z, 870.0);
    }

    /// **Who leads, and the window**: records 6 and 8 under either leading
    /// value, one degree; every other record, and every record under
    /// [`AiLead::Unled`] (a recording before 118, `MERCS_AI_LEAD=off`), ten.
    /// EASY's record 0 leads under nothing.
    #[test]
    fn records_six_and_eight_lead_and_fire_in_one_degree() {
        for rule in [AiLead::Bearing, AiLead::BearingAndPitch] {
            for index in 0..9u8 {
                let leads = matches!(index, 6 | 8);
                assert_eq!(rule.leads(record(index)), leads, "record {index}");
                assert_eq!(
                    rule.bearing_window(record(index)),
                    if leads { 1.0 } else { 10.0 },
                    "record {index}"
                );
            }
        }
        for index in 0..9u8 {
            assert!(!AiLead::Unled.leads(record(index)));
            assert_eq!(AiLead::Unled.bearing_window(record(index)), 10.0);
        }
        assert!(AiLead::BearingAndPitch.tilts_led());
        assert!(!AiLead::Bearing.tilts_led());
        assert!(!AiLead::Unled.tilts_led());
    }
}
