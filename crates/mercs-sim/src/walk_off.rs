//! **A Mech that walks off a cliff's top falls by the map's gravity, as
//! after a jump** (wave 5, V10; the owner's Q3 of stage 5: "the speed with
//! which the mech falls over the side should stem from standard gravity for
//! the map (matching falling speed as if the mech had used jumpjets and then
//! fell)").
//!
//! **What both original builds do.** The physical update forms `feet =
//! candidate_y - field 0 - support` and marks the object supported only for
//! `feet <= 0`, snapping it for `feet < 0` (16-bit `0x10039594`-`0x10039645`,
//! the snap `0x1003971B`-`0x10039745`; 8-bit `0x10029B62`-`0x10029BD9`, the
//! snap `0x10029C6E`-`0x10029C86`): there is no band. An actor whose ground
//! drops away under its step is unsupported at once, its vertical velocity
//! zero, and from the next update it falls by the map's gravity with its
//! horizontal velocity kept (the drive is gated off while unsupported,
//! `0x10038965`), exactly as a Mech whose jump has spent its fuel falls
//! (`0x10038940` seeds the vertical acceleration with gravity alone). So in
//! the original a walk-off and a jump's descent from the same height fall
//! the same.
//!
//! **What this project did.** It keeps a Mech supported while its feet are
//! within [`crate::movement::GROUND_FOLLOW_BAND`] (a metre) above the ground
//! under its step, a labelled divergence without which a Mech cannot walk
//! down a hill. On a cliff's face that band holds it to the face: measured
//! on `bet1scn1`'s recipe 6, a Mech walking off a 12.4 m top at 8 units a
//! tick was supported on every one of the 186 ticks of its descent, its
//! vertical velocity zero, dropping 5 to 12.6 units a tick from the first
//! tick (its walking speed times the face's slope), where a jump's descent
//! from the same height starts from rest and gains 0.0296 a tick
//! (`relief_cliffs::a_walk_off_against_a_jump_s_descent`).
//!
//! **The recovery, both presets.** Under [`WalkOff::Fall`] the band follows
//! the ground down only where that ground is ground by the swept query's own
//! measure: no steeper than its contact rule's 45 degrees
//! ([`crate::collision::GROUND_CONTACT_NORMAL_Y`], the original's constant,
//! past which this project already meets a face as a wall). A supported
//! actor whose ground drops more than its step's horizontal travel in one
//! update has walked off an edge: it is unsupported, as both builds have it,
//! and it stays off the band until it reaches the ground (`feet <= 0`, the
//! original's own landing), so the face it left cannot catch it on the way
//! down. A jump's landing is untouched. Flyers keep the band (they rest on
//! their support far above it). [`WalkOff::Follow`] is this project's rule
//! before `RULE` version 32 (a placeholder), and every recording made before
//! it replays under it.

/// Whether the ground-follow band follows a descent steeper than the swept
/// query's ground contact.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum WalkOff {
    /// This project before `RULE` version 32: the band follows any descent
    /// of up to a metre an update, a cliff's face included.
    Follow,
    /// **Both original builds' fall off an edge**, for any descent steeper
    /// than 45 degrees: the actor falls by the map's gravity.
    #[default]
    Fall,
}

/// The steepest descent the band follows under [`WalkOff::Fall`], as a
/// drop per unit of horizontal travel: the tangent of the angle whose cosine
/// is [`crate::collision::GROUND_CONTACT_NORMAL_Y`], 45 degrees.
#[must_use]
pub fn steepest_followed() -> f32 {
    let normal_y = crate::collision::GROUND_CONTACT_NORMAL_Y;
    (1.0 - normal_y * normal_y).sqrt() / normal_y
}

/// **Whether a supported actor has walked off an edge**: its feet are
/// `feet` above the ground under its step (positive) after `travel` units of
/// horizontal travel, a descent steeper than [`steepest_followed`].
#[must_use]
pub fn walked_off(feet: f32, travel: f32) -> bool {
    feet > 0.0 && feet > travel * steepest_followed()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_band_follows_ground_to_forty_five_degrees_and_no_steeper() {
        let slope = steepest_followed();
        assert!((slope - 1.0).abs() < 1e-4, "{slope}");
        // A Mech walking 8 units a tick.
        assert!(!walked_off(0.0, 8.0), "level");
        assert!(
            !walked_off(8.0 * 0.7, 8.0),
            "35 degrees, the relief's steepest"
        );
        assert!(!walked_off(7.9, 8.0), "just under 45");
        assert!(walked_off(8.6, 8.0), "the face bet1's walk met");
        assert!(walked_off(28.0, 8.0), "a riser's 74 degrees");
        assert!(
            walked_off(0.5, 0.0),
            "the ground gone from under a Mech at rest"
        );
        assert!(!walked_off(-3.0, 8.0), "uphill");
    }
}
