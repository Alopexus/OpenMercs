//! **A flying craft climbs and descends at its climb rate, not in jumps**
//! (wave 5, R13; the owner's Q5 of stage 10: "the aerotech fighters
//! sometimes zip up or down vertically 50+ meters in a single frame, which
//! is a bug from the original game that we should look to resolve for
//! enhanced and classic modes").
//!
//! **What both builds do.** Raw class 8 passes its candidate height through
//! the vertical controller once a physical update (16-bit `0x100090A7`,
//! called at `0x1003983A`; 8-bit `0x10005C80`, called at `0x10029D3B`): the
//! height it aims at is the candidate less `throttle × candidate / 2` over
//! full throttle, where the throttle is the input object's raw axis (`+8`,
//! read at `0x100090C7` and `0x10005C9E`), and the step toward it is
//! clamped at **300 units an update** (`[0x100870B4]`; the 8-bit build's
//! `cmp eax, 0x12C` at `0x10005CB9`), with no delta in it. An AI craft's
//! throttle is its pursuit's command, which drops from full (`1/64`) to
//! under half the moment its yaw passes 45 (`0.015625 − |yaw| / 1.5 /
//! 65,536`) and back when it straightens, so the height it aims at jumps by
//! a quarter of its `MGEO` field 0 and more at once: `AIRCRFTC`'s 10,000
//! puts its cruise between 5,000 (full) and 10,000 (idle), 26.7 m between a
//! full and a turning throttle. The clamp lets it there at 300 an update,
//! about 3 m a frame at the original's measured 2.3 to 2.7 ticks a frame:
//! nine frames for the 26.7 m.
//!
//! **This project steps one tick an update**, so the same clamp is 300 a
//! tick, 2.5 times the original's rate in time (the memory note *a threshold
//! is per update*): 26.7 m in nine ticks, 50 ms, which reads as a jump.
//! Measured in the owner's big1 flight (`wave5-stage10-e-big1scn1-20261022-
//! 165548`, replayed with the actor trace): every one of the three
//! `AIRCRFTC` fighters climbs 26.7 m in 9 ticks each time its throttle
//! drops from 1.0 to 0.467, 22 climbs in 73 s, and each rose 54 m in 19
//! ticks at its spawn.
//!
//! **The correction, both presets** (the owner's words; `RULE` version 63,
//! a placeholder): under [`CraftClimb::AtItsRate`] a class 8 craft's height
//! moves toward what the controller aims at no faster than its climb rate,
//! [`climb_rate`]: its own full-throttle speed (its authored movement on
//! this map's gravity) carried at the controller's own climb attitude, the
//! ten degrees of pitch it slews to while its height is moving
//! (`[0x100870A0]`; the 8-bit build's `10 << 16`). The controller, its
//! aim, its pitch and the order of its arithmetic are untouched
//! ([`crate::movement::classic_class8_vertical_step`]); this limits only
//! the step it hands back. [`CraftClimb::PerUpdate`] is both builds' clamp
//! applied per tick, this project's rule before, under which every recording
//! made before version 63 replays.

use crate::movement::{
    CLASS8_PITCH_LIMIT, CLASSIC_THROTTLE_FULL_SCALE, ClassicGravity, classic_movement_capacity,
};
use mercs_maths::Maths;

/// **How fast a flying craft's height may move.**
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CraftClimb {
    /// Both builds' controller as this project ran it before `RULE` version
    /// 63: up to 300 units a tick.
    #[default]
    PerUpdate,
    /// The correction: no faster than [`climb_rate`] a tick.
    AtItsRate,
}

impl CraftClimb {
    /// The lever's word: `update` or `rate`.
    #[must_use]
    pub fn from_lever(word: &str) -> Option<Self> {
        match word.trim().to_ascii_lowercase().as_str() {
            "update" | "classic" | "original" => Some(Self::PerUpdate),
            "rate" => Some(Self::AtItsRate),
            _ => None,
        }
    }

    /// The word a log line uses.
    #[must_use]
    pub fn describe(self) -> &'static str {
        match self {
            Self::PerUpdate => "300 units a tick (as both builds' controller, per tick)",
            Self::AtItsRate => "at its climb rate",
        }
    }
}

/// **A craft's climb rate, in units a tick**: its full-throttle speed on
/// this map (`movement` through the map's `gravity`, at full throttle)
/// times the sine of the controller's climb attitude,
/// [`CLASS8_PITCH_LIMIT`] degrees. `AIRCRFTC` (movement 10) at 0.8 g: about
/// 3.6 units a tick, 6.5 m a second; `DROPZ` (movement 20): about 7.1.
#[must_use]
pub fn climb_rate(movement: i32, gravity: ClassicGravity) -> f32 {
    let speed = classic_movement_capacity(movement, gravity) * CLASSIC_THROTTLE_FULL_SCALE;
    speed.abs() * CLASS8_PITCH_LIMIT.to_radians().sine()
}

/// **The height a craft stands at after the controller stepped it from
/// `current_y` to `stepped_y`**, under `rule` at `rate` units a tick.
#[must_use]
pub fn limit(rule: CraftClimb, current_y: f32, stepped_y: f32, rate: f32) -> f32 {
    match rule {
        CraftClimb::PerUpdate => stepped_y,
        CraftClimb::AtItsRate => {
            let rate = rate.max(0.0);
            stepped_y.clamp(current_y - rate, current_y + rate)
        }
    }
}

/// Each AI actor's height before the collision pass, for
/// [`hold_pushes`].
#[must_use]
pub fn heights(ai: &[crate::mission_runtime::AiActor]) -> Vec<f32> {
    ai.iter().map(|actor| actor.mech.position.y).collect()
}

/// **A collision's push lifts or drops a class 8 craft no more than its
/// controller's 300 units a tick** under [`CraftClimb::AtItsRate`]: what the
/// collision pass moved a living class 8 craft's height by, from `before`
/// (its [`heights`]), held to
/// [`crate::movement::CLASS8_MAX_VERTICAL_STEP`]; its push across is the
/// pass's. Measured before: an actor collision threw a fighter pressing on
/// the owner's Mech 50 m up in one tick (his big1 flight under the rate),
/// and two wingmen 24 m (out2, Classic's steering). Nothing under
/// [`CraftClimb::PerUpdate`].
pub fn hold_pushes(rule: CraftClimb, before: &[f32], ai: &mut [crate::mission_runtime::AiActor]) {
    if rule == CraftClimb::PerUpdate {
        return;
    }
    let step = crate::movement::CLASS8_MAX_VERTICAL_STEP;
    for (actor, before) in ai.iter_mut().zip(before) {
        let mech = &mut actor.mech;
        if mech.spec.actor_class != 8 || mech.destroyed || mech.wreck_falls {
            continue;
        }
        let moved = mech.position.y - before;
        if moved.abs() > step {
            mech.position.y = before + step.copysign(moved);
            mech.motion_y.position = mech.position.y;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// **`AIRCRFTC` at big1's 0.8 g climbs about 3.6 units a tick**: its
    /// full speed (about 20.6 units a tick, the owner's flight's trace)
    /// at ten degrees.
    #[test]
    fn a_fighter_climbs_at_its_speed_at_ten_degrees() {
        let big1 = ClassicGravity::from_authored(52_429);
        let speed = classic_movement_capacity(10, big1) * CLASSIC_THROTTLE_FULL_SCALE;
        assert!((speed - 20.6).abs() < 0.3, "{speed}");
        let rate = climb_rate(10, big1);
        assert!((rate - speed * 0.173_648_18).abs() < 1e-3, "{rate}");
        assert!((3.4..3.8).contains(&rate), "{rate}");
    }

    /// The step the controller hands back is kept under the old rule and
    /// held to the rate under the correction, either way, and a step inside
    /// the rate is kept by both.
    #[test]
    fn the_rate_holds_the_controller_s_step_and_nothing_else() {
        assert_eq!(limit(CraftClimb::PerUpdate, 5_000.0, 5_300.0, 3.6), 5_300.0);
        assert_eq!(limit(CraftClimb::AtItsRate, 5_000.0, 5_300.0, 3.6), 5_003.6);
        assert_eq!(limit(CraftClimb::AtItsRate, 5_000.0, 4_700.0, 3.6), 4_996.4);
        assert_eq!(limit(CraftClimb::AtItsRate, 5_000.0, 5_002.0, 3.6), 5_002.0);
        assert_eq!(CraftClimb::from_lever("rate"), Some(CraftClimb::AtItsRate));
        assert_eq!(
            CraftClimb::from_lever("update"),
            Some(CraftClimb::PerUpdate)
        );
        assert_eq!(CraftClimb::from_lever("sideways"), None);
    }
}
