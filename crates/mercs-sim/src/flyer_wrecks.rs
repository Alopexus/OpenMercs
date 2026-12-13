//! **A flying craft killed in the air falls whole, and comes apart where it
//! lands** (wave 5, V10; ADR 0057, a placeholder; the owner's Q14 of stage
//! 5).
//!
//! **What both original builds do.** A flyer rests on its support `MGEO`
//! field 0 up: the physical update forms `feet = candidate_y - field 0 -
//! support`, marks the object supported (`+0x78 = 1`) for `feet <= 0` and
//! snaps it for `feet < 0` (16-bit `0x10039594`-`0x10039745`, 8-bit
//! `0x10029B62`-`0x10029C86`), so a hovering helicopter is supported on every
//! tick. Class 2 then replaces its height with field 0 (16-bit `0x1003980F`,
//! 8-bit `0x10029D21`) and class 8 runs its throttle controller (16-bit
//! `0x10039828` to `0x100090A7`, 8-bit `0x10029D31` to `0x10005C80`); neither
//! tests the lifecycle. And the update returns at its entry for a wreck that
//! is supported (16-bit `0x1003884D`-`0x10038877`, 8-bit `0x1002908F`-
//! `0x1002909D`). So a flyer killed by anything but its centre torso (whose
//! arm throws the whole body as debris) dies supported and hangs where it
//! died, burning, for good.
//!
//! **The correction, in both presets** (the owner, 2026-10-18: "A dead
//! helicopter should not be left hanging in the air, this was almost
//! certainly an oversight on the part of the game's original developers, so
//! we'll treat it as a bug fix across the board", and of the two forms "We'll
//! go with option (a)"): under [`FlyerWrecks::Fall`] such a wreck is let go
//! once ([`release`]) and falls whole, burning, by the map's gravity. It
//! rests by its wreck model's lowest vertex
//! (`crate::mech::ChassisSpec::wreck_floor`, the second detail level the death
//! draws) rather than by its rest height, so it comes down until the drawn
//! wreck meets the ground, and the class rules no longer hold it up. Every
//! rule after that is the original's own for a wreck still in the air: it
//! integrates, it is a solver mover, it comes apart on whatever it meets
//! (`0x10039161`-`0x10039171`) or on a landing harder than
//! [`crate::audio::LANDING_SOUND_SPEED`] (`0x10039673`-`0x10039683`; 8-bit
//! `0x10029BE6`-`0x10029BFA`), through the scatter `0x1003551A` (8-bit
//! `0x10026F60`): the whole model thrown and `KICKCHNK` played. Its burn
//! follows it down, as both builds' burn does: the destroyed arm calls the
//! burn every update (16-bit `0x1003B6D3`, 8-bit `0x1002AFBE`) and the burn
//! reads the object's position as it is then (16-bit `0x1003292E` reads
//! `+0x50..+0x58`, 8-bit `0x100247B0` the same).
//!
//! [`FlyerWrecks::Hover`] is the original's and every recording made before
//! `RULE` version 32 (a placeholder) replays under it.

use crate::mech::MechState;

/// What becomes of a flyer killed in the air.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FlyerWrecks {
    /// **Both original builds**: the wreck stays supported where it died and
    /// runs no physical update. Every recording made before `RULE` version
    /// 32.
    Hover,
    /// **The correction, both presets**: it falls whole and comes apart
    /// where it lands or on anything it meets on the way.
    #[default]
    Fall,
}

/// **Let a flyer's wreck go**, once, under [`FlyerWrecks::Fall`]: a
/// destroyed flyer (`MechState::flies`, the drawn class) that is still whole
/// (not scattered, and its centre torso not destroyed, whose arm already
/// threw the body) and not yet falling starts to fall, resting by its wreck
/// floor from now on, with its supported flag cleared so the update that
/// follows integrates it. Returns whether it let one go.
pub fn release(rule: FlyerWrecks, mech: &mut MechState) -> bool {
    if rule != FlyerWrecks::Fall
        || !mech.destroyed
        || mech.scattered
        || mech.wreck_falls
        || !mech.flies()
        || mech.sections[crate::damage::BodyLocation::CenterTorso as usize].internal <= 0.0
    {
        return false;
    }
    mech.wreck_falls = true;
    mech.supported = false;
    true
}
