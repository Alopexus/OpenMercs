//! **A jump off a rising slope** (ADR 0124; a correction, both presets):
//! whether the ground snap keeps the climb a firing jet has built.
//!
//! **The law, in both original builds.** The physical update marks an actor
//! supported when its candidate's feet are at or below the support under the
//! candidate, and on `feet < 0` it snaps the actor onto the surface and zeroes
//! its vertical velocity, with no test of the velocity's sign or of the jets
//! (16-bit `0x100395A5`-`0x10039745`, 8-bit `0x10029B77`-`0x10029C86`); the
//! swept ground rule plants on any upward-facing contact the same way
//! (16-bit `0x1003933A`-`0x10039381`), and nothing between the integration
//! and the position write reads the jump byte, the charge or the thrust.
//! This project has the same law ([`crate::mech::MechState`]'s
//! `settle_on_ground`, `plant_on_ground` and their shared snap).
//!
//! **So a Mech walking up a slope cannot leave it on its jets.** From rest an
//! update raises it `a·N²/2` (thrust less gravity `a` a tick, `N` ticks an
//! update) while the ground under its step rises `r·N` (`r` the slope's rise
//! a tick at its speed); while the ground wins, the snap plants it and zeroes
//! the climb, and the next update starts from rest again. It leaves only for
//! `N ≥ 2r/a`: the original's frame of about 2.5 ticks lifts a walk off a
//! grade of a degree or two, the 8-bit build (whole-unit displacements) off
//! none, and this project's one-tick update off nothing at all — the
//! Catapult at a run up the IK lab's hill is held for the whole burn.
//!
//! **The correction**, [`JumpLift::Climb`]: while the jets push the Mech up
//! (thrusting, with a positive vertical acceleration: straight up, no
//! direction held), the snap still puts its feet on the surface but keeps
//! the climb it has built, a positive vertical velocity, instead of zeroing
//! it. The jets' climb then grows tick by tick as it does on flat ground, and
//! the Mech leaves the slope on the first update its climb outpaces the
//! ground's rise. Nothing else changes: a Mech walking uphill without jets
//! (its vertical velocity zero, or the snap's), a skate (jets with a
//! direction on the ground: no vertical acceleration, so no climb to keep), a
//! jump on flat ground, down a slope or across one (never snapped while
//! rising), and every landing (a descending Mech's velocity is negative, and
//! zeroed as before) are the recovered law's.
//!
//! The owner's call (2026-11-02): "a mech can leave the ground with its jump
//! jets even when walking up a slope", in Classic too.

/// Whether the ground snap keeps a lifting jet's climb.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum JumpLift {
    /// **Both original builds' snap**: the vertical velocity is zeroed on
    /// every snap, so a jump from a walk up a slope is held on the ground.
    Recovered,
    /// **The correction**: while the jets push the Mech up, a snap keeps its
    /// positive vertical velocity, so the jets' climb outpaces the slope.
    #[default]
    Climb,
}

/// **The vertical velocity a snap leaves**: zero, unless the rule is
/// [`JumpLift::Climb`], the jets are pushing the Mech up this update
/// (`lifting`) and it is climbing (`velocity > 0`), when the climb stands.
#[must_use]
pub fn velocity_after_snap(rule: JumpLift, lifting: bool, velocity: f32) -> f32 {
    if rule == JumpLift::Climb && lifting && velocity > 0.0 {
        velocity
    } else {
        0.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_lifting_jets_climb_survives_the_snap() {
        assert_eq!(velocity_after_snap(JumpLift::Climb, true, 0.5), 0.5);
        // Not climbing: a landing under thrust is a landing.
        assert_eq!(velocity_after_snap(JumpLift::Climb, true, -0.5), 0.0);
        assert_eq!(velocity_after_snap(JumpLift::Climb, true, 0.0), 0.0);
        // No lifting jet: a coast up into a hillside, a skate, a walk.
        assert_eq!(velocity_after_snap(JumpLift::Climb, false, 0.5), 0.0);
        // The recovered law zeroes everything.
        assert_eq!(velocity_after_snap(JumpLift::Recovered, true, 0.5), 0.0);
    }
}
