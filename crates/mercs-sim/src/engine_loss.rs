//! **An aerotech fighter whose engines are shot out comes down** (`RULE`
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
//! where it stopped, alive, until somebody shoots it again.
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
//! **In an atmosphere alone.** A craft in space has nothing to fall to: on
//! a map of less than half a g ([`VACUUM_GRAVITY_BELOW`]: the three
//! stations, 0.30, and no other of the archive's 68 planets) it is left as
//! it was. A DropShip is left as it was too.
//!
//! [`EngineLoss::Hovers`] is both builds': Classic's column and every
//! recording made before version 153. `MERCS_ENGINE_LOSS=hovers|crashes`.

use crate::mech::MechState;
use mercs_maths::Maths;

/// **What an aerotech fighter without its engines does.**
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
            Self::Hovers => "a fighter without its engines hovers",
            Self::Crashes => "a fighter without its engines falls and is destroyed",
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

/// **Whether the rule lets this craft go now**: a living fighter in an
/// atmosphere, its drive gone, not falling yet.
#[must_use]
pub fn lost_its_engines(mech: &MechState) -> bool {
    !mech.destroyed
        && !mech.wreck_falls
        && mech.impairment <= 0.0
        && mech.flies()
        && crate::craft_patrol::is_fighter(mech.spec.actor_class, mech.spec.collision_radius)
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
