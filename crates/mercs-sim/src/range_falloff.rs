//! **A shot does less damage past its listed range** (`RULE` 160, ADR 0335;
//! the report: a player with several ER PPCs destroys Mechs from a kilometre
//! away and more).
//!
//! **What both builds do.** A shot's damage is copied onto it at the muzzle
//! (16-bit `0x1006C7FC`) and handed on whole wherever it strikes, to the end
//! of its life. The listed range (record `+0x50`) only says where the AI and
//! the missile lock are offered the weapon. An ER PPC, listed at 690 m,
//! flies 1,500.
//!
//! **The rule** ([`RangeFalloff::Falls`], Enhanced's column), for everybody's
//! shots: full damage to the listed range, then a straight line down to
//! nothing at twice it ([`damage_left`]), on whatever the shot strikes. The
//! distance is from the muzzle to where it struck, a steered missile's too.
//! What the shot carries of heat for its target fades with it.
//!
//! - **A PPC's splash fades by the same factor; a missile's does not.** The
//!   three PPC records alone spawn effect [`PPC_IMPACT`]. A missile's effect
//!   3, a torpedo's and an Arrow IV's keep their whole splash.
//! - **No round flies farther or less far.** One that dies before twice its
//!   range dies there still, and one listed past where it dies keeps its
//!   whole damage to the end.
//! - The hit is heard, seen, felt and credited as before. At nothing it does
//!   nothing: no critical is rolled for it.
//!
//! [`RangeFalloff::Whole`] is both builds': Classic's column and every
//! recording made before version 160. `MERCS_RANGE_FALLOFF=whole|falls`.

/// **Whether a shot does less damage past its listed range.**
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RangeFalloff {
    /// All of it to the end of its flight, as both builds': Classic's
    /// column, and every recording made before `RULE` version 160.
    #[default]
    Whole,
    /// [`damage_left`]: Enhanced's column.
    Falls,
}

/// The effect a PPC's bolt spawns where it strikes, whose splash fades with
/// the bolt: records `PPC`, `erPPC` and `cerPPC`, and no other.
pub const PPC_IMPACT: usize = 6;

/// **What is left of a shot's damage** `flown` from its muzzle, for a weapon
/// listed at `listed` (world units both): 1 to the listed range, 0 at twice
/// it and past it, a straight line between.
#[must_use]
pub fn damage_left(flown: f32, listed: f32) -> f32 {
    if listed <= 0.0 || flown <= listed {
        return 1.0;
    }
    (2.0 - flown / listed).max(0.0)
}

/// **Where nothing is left of the shot** of a weapon listed at `listed`.
#[must_use]
pub fn nothing_past(listed: f32) -> f32 {
    listed * 2.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn whole_to_the_listed_range_and_a_straight_line_to_nothing_at_twice_it() {
        for (flown, left) in [
            (0.0, 1.0),
            (69_000.0, 1.0),
            (86_250.0, 0.75),
            (103_500.0, 0.5),
            (120_750.0, 0.25),
            (138_000.0, 0.0),
            (150_000.0, 0.0),
        ] {
            assert!(
                (damage_left(flown, 69_000.0) - left).abs() < 1e-6,
                "{flown}"
            );
        }
        assert_eq!(damage_left(5_000.0, 0.0), 1.0, "a weapon with no range");
        assert_eq!(damage_left(5_000.0, f32::MAX), 1.0);
    }

    /// The three PPCs alone splash by the effect that fades, and it splashes.
    #[test]
    fn no_other_weapon_spawns_a_ppcs_impact() {
        let names: Vec<&str> = crate::weapon_catalog::CATALOG
            .iter()
            .filter(|r| usize::try_from(r.class.impact_effect) == Ok(PPC_IMPACT))
            .map(|r| r.name)
            .collect();
        assert_eq!(names, ["cerPPC", "erPPC", "PPC"]);
        assert!(crate::effects::TABLE[PPC_IMPACT].splashes());
    }

    /// **Most rounds die before twice their range**, under Enhanced's
    /// records, with something left of them: these alone come down to
    /// nothing. A medium laser's dies with an eighth left, an ER large
    /// laser's with a fifth, an AC/20's with a third, an SRM 6's with three
    /// fifths, an LRM's with more than four; a Gauss rifle's never loses any.
    #[test]
    fn the_rounds_that_live_to_twice_their_range() {
        use crate::weapons::{WeaponPace, paced};
        let ranged = |name: &str| {
            let index = crate::weapon_catalog::index_of(name).expect("a record");
            let class = crate::weapon_catalog::class(index).expect("its class");
            paced(class, Some(index), WeaponPace::Ranged)
        };
        let lives = |name: &&str| {
            let class = ranged(name);
            class.range_units() >= nothing_past(class.maximum_range_units)
        };
        let names = crate::weapon_catalog::CATALOG.iter().map(|r| r.name);
        let living: Vec<&str> = names.filter(lives).collect();
        assert_eq!(
            living,
            [
                "cSRM2", "cerPPC", "cNARC", "cAMS", "cNUKE", "SRM2", "erPPC", "PPC", "LLAS",
                "SLAS", "LPLAS", "MPLAS", "SPLAS", "NARC", "AMS"
            ]
        );
        for (name, left) in [
            ("MLAS", 0.12),
            ("erLLAS", 0.22),
            ("AC20", 0.35),
            ("SRM6", 0.59),
            ("LRM20", 0.85),
            ("GAUSS", 1.0),
        ] {
            let class = ranged(name);
            let end = damage_left(class.range_units(), class.maximum_range_units);
            assert!((end - left).abs() < 0.006, "{name}: {end}");
        }
    }
}
