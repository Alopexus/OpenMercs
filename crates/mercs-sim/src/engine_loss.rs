//! **A fighter or a helicopter whose engines are shot out comes down** (`RULE`
//! 153, ADR 0325; a player's report: "Pirate Aerotech on SIG1CAM1 can have
//! its engines destroyed and then it just hovers in place. Engine
//! destruction on an aerotech fighter in atmosphere should cause them to
//! crash into the ground shortly after and be destroyed").
//!
//! **What both builds do.** An aircraft's sections are a Mech's, and its
//! engine parts are tagged as its legs. The first leg lost throws the part
//! and writes the drive multiplier `+0xDE4` as `0.0` (16-bit `0x1003674F`);
//! the topple that follows is class 1's alone. So a fighter that has lost an
//! engine has no throttle, and its class's vertical rule, class 2's absolute
//! height (`0x1003980F`) or class 8's controller (`0x100090A7`), holds it
//! where it stopped, alive, until somebody shoots it again. A helicopter
//! (raw class 5) has no vertical rule of its own: it hovers because it rests
//! its frame `MGEO` field 0 under it on the ground, and hangs the same way.
//!
//! **The rule** ([`EngineLoss::Crashes`], Enhanced's column): a fighter
//! (raw class 2 or 8, smaller than a DropShip) that has no drive left is
//! let go, as a wreck killed in the air is ([`crate::flyer_wrecks`]): it
//! keeps the speed it had, falls by the map's gravity, its nose dropping
//! along its path, and steers and fires no more. Where it meets the ground,
//! a building or another craft it is destroyed and comes apart, and the
//! kill is that of whoever shot the engine out. Killed on the way down it is
//! its killer's, as ever.
//!
//! **A helicopter comes down the same way, more steeply and turning**: it
//! has no wings to carry its speed, which halves every second
//! ([`HELICOPTER_DRAG`]), and with no tail rotor its body turns, faster the
//! faster it falls, one way for the left engine and the other for the right
//! ([`helicopter_turn`]). Its nose stays level.
//!
//! **In an atmosphere alone.** A craft in space has nothing to fall to: on
//! a map of less than half a g ([`VACUUM_GRAVITY_BELOW`]: the three
//! stations, 0.30, and no other of the archive's 68 planets) it is left as
//! it was. A DropShip is left as it was too, everywhere.
//!
//! [`EngineLoss::Hovers`] is both builds': Classic's column and every
//! recording made before version 153. `MERCS_ENGINE_LOSS=hovers|crashes`.

use crate::damage::BodyLocation;
use crate::mech::MechState;
use mercs_maths::Maths;

/// **What a fighter or a helicopter without its engines does.**
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum EngineLoss {
    /// Both builds': it hangs where it lost them. Classic's column, and
    /// every recording made before `RULE` version 153.
    #[default]
    Hovers,
    /// It falls and is destroyed where it lands: Enhanced's column.
    Crashes,
}

impl EngineLoss {
    /// The words a log line uses.
    #[must_use]
    pub fn describe(self) -> &'static str {
        match self {
            Self::Hovers => "a craft without its engines hovers",
            Self::Crashes => "a craft without its engines falls and is destroyed",
        }
    }
}

/// A map of a lower gravity than this multiplier is in space. The archive's
/// three stations author 0.30; every other planet 0.7 or more.
pub const VACUUM_GRAVITY_BELOW: f32 = 0.5;

/// The steepest a falling fighter's nose drops, degrees, and how fast,
/// degrees a tick (about 45 a second).
pub const DIVE_PITCH: f32 = 60.0;
pub const DIVE_PITCH_STEP: f32 = 0.25;

/// What a falling helicopter keeps of its level speed each tick: half after
/// a second.
pub const HELICOPTER_DRAG: f32 = 0.996_178;

/// The fastest a falling helicopter turns, degrees a tick (about 220 a
/// second), and the fall that gives it, units a tick (about 45 m/s: 100 m
/// at one g).
pub const HELICOPTER_TURN: f32 = 1.2;
pub const HELICOPTER_TURN_FALL: f32 = 25.0;

/// **Whether this actor is a helicopter**: a raw class 5 craft drawn clear
/// of its support. `AIRCRFTA` is the only one a scene places (eleven, on six
/// maps); the class's submarines are drawn on their support.
#[must_use]
pub fn is_helicopter(mech: &MechState) -> bool {
    mech.spec.actor_class == 5 && mech.flies()
}

/// **Whether this craft has lost an engine**, by its sections: what takes
/// its drive, told to a co-op guest's copy too.
#[must_use]
pub fn engine_gone(mech: &MechState) -> bool {
    [BodyLocation::LeftLeg, BodyLocation::RightLeg]
        .map(BodyLocation::section_index)
        .into_iter()
        .any(|leg| mech.undamaged[leg].internal > 0.0 && mech.sections[leg].internal <= 0.0)
}

/// **The degrees a falling helicopter turns this tick**, falling `down`
/// units a tick.
#[must_use]
pub fn helicopter_turn(mech: &MechState, down: f32) -> f32 {
    let left = mech.sections[BodyLocation::LeftLeg.section_index()].internal <= 0.0;
    let side = if left { -1.0 } else { 1.0 };
    side * HELICOPTER_TURN * (down / HELICOPTER_TURN_FALL).clamp(0.0, 1.0)
}

/// **Whether the rule lets this craft go now**: a living fighter or
/// helicopter in an atmosphere, its drive gone, not falling yet.
#[must_use]
pub fn lost_its_engines(mech: &MechState) -> bool {
    !mech.destroyed
        && !mech.wreck_falls
        && mech.impairment <= 0.0
        && mech.flies()
        && (crate::craft_patrol::is_fighter(mech.spec.actor_class, mech.spec.collision_radius)
            || is_helicopter(mech))
        && mech.gravity.multiplier() >= VACUUM_GRAVITY_BELOW
}

/// **Whether this craft is on its way down**: let go by the rule and alive.
/// A wreck killed in the air falls by the same flag.
#[must_use]
pub fn is_coming_down(mech: &MechState) -> bool {
    mech.wreck_falls && !mech.destroyed
}

/// The pitch a falling fighter's nose is at after one tick from `pitch`,
/// positive down: toward the angle its path makes with the level, no steeper
/// than [`DIVE_PITCH`].
#[must_use]
pub fn dive_pitch(pitch: f32, along: f32, down: f32) -> f32 {
    let path = down
        .max(0.0)
        .arctangent2(along.max(1.0))
        .to_degrees()
        .min(DIVE_PITCH);
    pitch + (path - pitch).clamp(-DIVE_PITCH_STEP, DIVE_PITCH_STEP)
}
