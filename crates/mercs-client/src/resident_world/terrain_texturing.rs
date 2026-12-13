//! **The relief ground's texturing at any strength** (T6, wave 5; ADR 0048
//! section 13): the owner, 2026-10-14, on `sig2scn1` under recipe 4: "the
//! ground ... (strength 5 ...) looks better to me than the higher strengths
//! thanks to the clear transition between the terrain textures", and,
//! asked whether strength 20 should copy strength 5's texturing, "yes".
//!
//! **What differed** (T6's diagnosis, `imports/remake/world/t6/diag-1`): the
//! relief ground's steep band. At strength 5 the ground's slopes stay under
//! the band's start (5° on `sig2scn1`'s pair; its steepest relief vertex is
//! 6.3°, 0.01% of the window past 5°), so moving the relief ground's band
//! out of reach changes 0 pixels over 36 review frames; at 20 the hills and
//! the rise carry four times the slope (13.5% of the window past 5°), and
//! the same move changes 3.9 M pixels: the map's rock laid in patches over
//! the hills and the rise. The sheets' and faces' band moves the same
//! 10.7 M pixels at both strengths.
//!
//! **The rule**: the steep material's weight on the relief ground is read
//! from the slope the ground would have at [`REFERENCE`]'s height, its
//! slope's horizontal part times `min(1, reference / strength)`: the same
//! geometry, flattened for the choice of material only. Recipe 4's rise
//! has one width at every strength and the hills keep their breadth up to
//! about strength 26 on a 4 m class, so at strength 20 the rise and the
//! hills read exactly as strength 5's; the broad forms, broadened with the
//! strength, read gentler. Past the reference nothing reads steeper than
//! it does at the reference, so strength 20 to 40 take strength 5's
//! texturing or less of the rock; at or under it the rule is today's. The
//! light, the normal maps and the geometry keep the strength's own slope.
//!
//! `MERCS_RELIEF_TEXTURING=<strength>` reads at another reference;
//! `relief` (or `off`) is today's rule, the ground's own slope.

use std::sync::Mutex;

/// `MERCS_RELIEF_TEXTURING=<strength>|relief`: the strength whose slope the
/// relief ground's material is chosen by. See the module's account.
pub const LEVER: &str = "MERCS_RELIEF_TEXTURING";

/// **The strength whose texturing every stronger relief takes: 5** (the
/// owner, 2026-10-14).
pub const REFERENCE: f64 = 5.0;

/// How the relief ground's slope is read for its material.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Texturing {
    /// As the ground would slope at this strength's height, where the
    /// flight's is stronger.
    Reference(f64),
    /// The ground's own slope (before T6).
    Relief,
}

impl Texturing {
    /// The lever's word: `relief`, `off` or `0` for the ground's own slope;
    /// a positive number for a reference; [`REFERENCE`] otherwise.
    #[must_use]
    pub fn from_word(word: Option<&str>) -> Self {
        let Some(word) = word.map(str::trim) else {
            return Texturing::Reference(REFERENCE);
        };
        if word.eq_ignore_ascii_case("relief") || word.eq_ignore_ascii_case("off") || word == "0" {
            return Texturing::Relief;
        }
        match word.parse::<f64>() {
            Ok(r) if r.is_finite() && r > 0.0 => Texturing::Reference(r),
            _ => Texturing::Reference(REFERENCE),
        }
    }

    /// The lever as the environment sets it.
    #[must_use]
    pub fn in_force() -> Self {
        Self::from_word(std::env::var(LEVER).ok().as_deref())
    }

    /// **What the ground's slope is multiplied by** for its material at
    /// `strength` (the Options row's ground detail, before the scene's own
    /// factor, which the ratio cancels): `reference / strength` past the
    /// reference, 1 at or under it, under [`Texturing::Relief`] and with no
    /// relief.
    #[must_use]
    pub fn slope_scale(self, strength: Option<f64>) -> f32 {
        match (self, strength) {
            (Texturing::Reference(reference), Some(s)) if s.is_finite() && s > reference => {
                (reference / s) as f32
            }
            _ => 1.0,
        }
    }
}

/// The flight the materials are made for: its scene and its strength.
#[derive(Debug, Clone, PartialEq)]
struct Flight {
    scene: String,
    strength: Option<f64>,
}

static FLIGHT: Mutex<Option<Flight>> = Mutex::new(None);

/// **A flight begins** on `scene` with the relief at `strength` (none with
/// the rule off): what the materials made for it read ([`slope_scale`],
/// [`scene`]). Prints the rule in force.
pub fn for_flight(scene: &str, strength: Option<f64>) {
    let texturing = Texturing::in_force();
    let scale = texturing.slope_scale(strength);
    if let Some(s) = strength {
        match texturing {
            Texturing::Relief => println!(
                "relief texturing: the ground's own slope chooses its material ({LEVER}=relief)"
            ),
            Texturing::Reference(r) => println!(
                "relief texturing: the material is chosen by the slope at strength {r}'s height (T6, {LEVER}): strength {s} reads its slope x {scale:.3}"
            ),
        }
    }
    if let Ok(mut held) = FLIGHT.lock() {
        *held = Some(Flight {
            scene: scene.to_ascii_lowercase(),
            strength,
        });
    }
}

/// The slope scale for the flight's materials ([`Texturing::slope_scale`]).
#[must_use]
pub fn slope_scale() -> f32 {
    let strength = FLIGHT
        .lock()
        .ok()
        .and_then(|held| held.as_ref().and_then(|f| f.strength));
    Texturing::in_force().slope_scale(strength)
}

/// The flight's scene, lower case, once a flight has begun.
#[must_use]
pub fn scene() -> Option<String> {
    FLIGHT
        .lock()
        .ok()
        .and_then(|held| held.as_ref().map(|f| f.scene.clone()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_lever_reads_a_reference_or_the_ground_s_own_slope() {
        assert_eq!(Texturing::from_word(None), Texturing::Reference(5.0));
        assert_eq!(Texturing::from_word(Some("relief")), Texturing::Relief);
        assert_eq!(Texturing::from_word(Some(" OFF ")), Texturing::Relief);
        assert_eq!(Texturing::from_word(Some("0")), Texturing::Relief);
        assert_eq!(Texturing::from_word(Some("10")), Texturing::Reference(10.0));
        assert_eq!(Texturing::from_word(Some("-3")), Texturing::Reference(5.0));
        assert_eq!(Texturing::from_word(Some("x")), Texturing::Reference(5.0));
    }

    #[test]
    fn past_the_reference_the_slope_reads_at_the_reference_s_height() {
        let rule = Texturing::Reference(5.0);
        assert_eq!(rule.slope_scale(Some(20.0)), 0.25);
        assert_eq!(rule.slope_scale(Some(40.0)), 0.125);
        assert_eq!(rule.slope_scale(Some(5.0)), 1.0);
        assert_eq!(rule.slope_scale(Some(1.0)), 1.0);
        assert_eq!(rule.slope_scale(None), 1.0);
        assert_eq!(Texturing::Relief.slope_scale(Some(20.0)), 1.0);
    }
}
