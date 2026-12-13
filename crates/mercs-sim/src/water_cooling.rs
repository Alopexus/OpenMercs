//! **Water cools a Mech** (item 11; the owner's answers of 2026-10-25 and
//! 2026-10-26, the design review, "item 11's cooling rule";
//! ADR 0103): standing in recipe 7's river or lake raises a Mech's heat
//! dissipation, from nothing at the shore to [`MOST`] more at [`FULL_DEPTH`]
//! of water and above it, stacked with shutdown's doubling. In the air
//! (jumping, falling) the feet stand over the water, not in it, and nothing
//! changes.
//!
//! **A departure from both builds**, which vary cooling by nothing but the
//! shutdown state (`docs/behavior/heat.md`, *Cooling is not
//! environment-dependent*). It lives above the recovery: `heat::update` is
//! untouched, and the extra cooling goes in as a negative heat input on the
//! same update ([`crate::mech::MechState::water_cooling`]).
//!
//! **No `RULE` version.** The water exists only on ground recipe 7 cuts
//! (`mercs_terrain::rivers`), on a scene with a course, under ground
//! detail; Classic has none, and every recording pins its recipe, so every
//! flight recorded before replays without it. A change to these numbers is
//! a new recipe, as a change to the ground's own shape is.

/// The share of a Mech's dissipation the water adds at its most: 60%.
pub const MOST: f32 = 0.6;
/// The water's depth at which it adds [`MOST`], world units: 2 m.
pub const FULL_DEPTH: f32 = 200.0;

/// **The share of its dissipation a Mech's feet `depth` under the water
/// add**: none at or above the surface, rising straight to [`MOST`] at
/// [`FULL_DEPTH`], and held there.
#[must_use]
pub fn share(depth: f32) -> f32 {
    if depth.is_nan() || depth <= 0.0 {
        return 0.0;
    }
    MOST * (depth / FULL_DEPTH).min(1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_share_rises_with_depth_to_its_most() {
        assert_eq!(share(-50.0), 0.0);
        assert_eq!(share(0.0), 0.0);
        assert_eq!(share(f32::NAN), 0.0);
        assert!((share(100.0) - 0.3).abs() < 1e-6);
        assert_eq!(share(200.0), MOST);
        assert_eq!(share(400.0), MOST);
    }
}
