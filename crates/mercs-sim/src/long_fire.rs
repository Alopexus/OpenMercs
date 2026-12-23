//! **An AI pilot answers fire from past his weapons' listed range** (`RULE`
//! 161, ADR 0335; the report: an enemy shot at from beyond its range walks
//! up without a shot).
//!
//! **What both builds do.** The weapon choice (16-bit `0x10005864`, the
//! alpha strike `0x10005A23`) offers an AI pilot a weapon inside its listed
//! range alone (the band test `0x10005309`), while the player's trigger
//! never reads it.
//!
//! **The rule** ([`LongFire::Long`], Enhanced's column). Where the recovered
//! choice finds nothing, the pilot takes one long shot, if
//!
//! - his target has hit him or one of his group;
//! - none of his weapons that can still fire is inside its listed range;
//! - his heat is under half of what he puts up with (the pilot record's
//!   tolerance);
//! - the weapon is a laser, a PPC or a Gauss rifle ([`answers`]): no round
//!   or missile is thrown away on a distance it cannot cross;
//! - and the target stands no farther than [`reach`]: where the shot still
//!   does a quarter of its damage under `RULE` 160, or where it dies.
//!
//! His legs keep their orders, so he closes while he fires. It is the AI's
//! own trigger cadence and preference draw, and it is everybody's: an enemy,
//! a lancemate, a hired fighter, and a net game's bot.
//!
//! [`LongFire::Listed`] is both builds': Classic's column and every
//! recording made before version 161. `MERCS_LONG_FIRE=listed|long`.

use crate::weapons::WeaponClass;

/// **Whether an AI pilot fires past his weapons' listed range.**
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LongFire {
    /// Never, as both builds': Classic's column, and every recording made
    /// before `RULE` version 161.
    #[default]
    Listed,
    /// At who attacked him or his group, out to [`reach`]: Enhanced's
    /// column.
    Long,
}

/// How far past its listed range, as a share of it, a shot still does a
/// quarter of its damage ([`crate::range_falloff::damage_left`]).
pub const QUARTER_DAMAGE: f32 = 1.75;

/// The share of his heat tolerance a pilot's heat stays under to fire so.
pub const HEAT_SHARE: f32 = 0.5;

/// **Whether a weapon answers fire past its range**: the lasers (weapon
/// types 0 to 2), the PPCs (6) and the Gauss rifles (7).
#[must_use]
pub fn answers(class: &WeaponClass) -> bool {
    matches!(class.weapon_type, 0..=2 | 6 | 7)
}

/// **How far an AI pilot fires this weapon**, world units: to where a
/// quarter of its damage is left, and no farther than its shot flies.
#[must_use]
pub fn reach(class: &WeaponClass) -> f32 {
    (class.maximum_range_units * QUARTER_DAMAGE).min(class.range_units())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_quarter_of_the_damage_is_left_where_he_stops() {
        let left = crate::range_falloff::damage_left(QUARTER_DAMAGE, 1.0);
        assert!((left - 0.25).abs() < 1e-6);
    }

    #[test]
    fn energy_weapons_and_gauss_rifles_answer_and_nothing_else() {
        for (name, yes) in [
            ("erPPC", true),
            ("PPC", true),
            ("cerLLAS", true),
            ("MLAS", true),
            ("GAUSS", true),
            ("AC10", false),
            ("LRM20", false),
            ("SRM6", false),
            ("MGun", false),
            ("FLAMER", false),
        ] {
            let index = crate::weapon_catalog::index_of(name).expect(name);
            let class = crate::weapon_catalog::class(index).unwrap();
            assert_eq!(answers(&class), yes, "{name}");
        }
    }
}
