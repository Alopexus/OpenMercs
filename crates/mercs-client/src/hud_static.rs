//! **The HUD's panels under a PPC** (the owner, after the PPC's plasma
//! ball: "the hud panels do need to have some reactivity to the PPC
//! effects. It doesn't have to be as severe as what we see on the MFDs, but
//! some static and glitchy response to being hit by a PPC and a lesser
//! version if a PPC ball passes by would be excellent").
//!
//! A PPC's hit ([`crate::cockpit_instruments::ppc_loss`]) or a PPC's ball
//! passing the player's Mech ([`crate::bolts::passing`]) sets how hard the
//! HUD glitches (the owner: "very mild if the PPC ball is just in range to
//! effect, more severe if it's close and momentarily extreme if hit by the
//! PPC, then settling down on a curve briefly afterwards"), which settles
//! over [`SECONDS`], quickly at first; the canvas draws it
//! ([`crate::instrument::Canvas::glitch`]). Stepped with the simulation, so
//! a review's frames show it as a flight's do. Presentation only.

/// How long the glitch takes to settle, seconds.
pub const SECONDS: f32 = 0.8;
/// A full PPC hit's strength, and a ball passing at the body's, which falls
/// with the square of how far off it passes: faint at the reach's edge.
const HIT: f32 = 1.0;
const PASS: f32 = 0.6;

/// **The glitch** now: its strength when last struck, and how much of
/// [`SECONDS`] is left of it.
#[derive(Debug, Default, Clone, Copy)]
pub struct HudStatic {
    strength: f32,
    left: f32,
}

impl HudStatic {
    /// **One step**: a PPC's hit of `hit` (`0` to `1`) or a ball passing at
    /// `pass` (`0` to `1`) restarts it when stronger than what is left;
    /// otherwise it dies away by `seconds`. Halved under less flashing.
    pub fn step(&mut self, hit: f32, pass: f32, seconds: f32, less_flashing: bool) {
        let mut struck = (hit * HIT).max(pass * pass * PASS);
        if less_flashing {
            struck *= 0.5;
        }
        if struck > 0.0 && struck >= self.now() {
            self.strength = struck;
            self.left = SECONDS;
        } else {
            self.left = (self.left - seconds).max(0.0);
        }
    }

    /// **How hard the HUD glitches now**, `0` to `1`.
    #[must_use]
    pub fn now(&self) -> f32 {
        if self.left <= 0.0 {
            0.0
        } else {
            let left = self.left / SECONDS;
            self.strength * left * left
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_hit_glitches_harder_than_a_pass_and_both_die_away() {
        let mut hit = HudStatic::default();
        hit.step(1.0, 0.0, 0.0, false);
        let mut pass = HudStatic::default();
        pass.step(0.0, 1.0, 0.0, false);
        assert!(hit.now() > pass.now() && pass.now() > 0.0);
        for _ in 0..100 {
            hit.step(0.0, 0.0, 0.01, false);
        }
        assert_eq!(hit.now(), 0.0);
    }
}
