//! **Which body location a weapon is mounted in, by the original's `MEK`
//! join** (round eleven's mek-join; `RULE` version 98; the owner's answer
//! of 2026-11-07, "Yes", both presets).
//!
//! Nothing on a `MEK` weapon record says where it is mounted: its equipment
//! code appears again among the twelve critical-slot codes of the location
//! holding it, and that join is the location (`docs/formats/mek.md`, *A
//! weapon's body location is the join*). The location picks the muzzle a
//! shot leaves from (`crate::missing_muzzles`, `RULE` 97), and so the part
//! whose throw takes the weapon with its muzzle (`crate::thrown_muzzles`,
//! `RULE` 95's second column).
//!
//! **What both original builds do** (16-bit `0x10030A0C`-`0x10030A48`,
//! 8-bit `0x10022D91`-`0x10022DAD`): every location's twelve codes are
//! scanned with no break, so **the last location holding the code wins**;
//! and a weapon found in the left leg (6) is stored as the left torso (1),
//! one in the right leg (7) as the right torso (3), so it fires from the
//! torso's muzzle. [`MekJoin::FirstMatch`] is this project's join before
//! `RULE` version 98: the first location holding the code, a leg weapon in
//! its leg.
//!
//! **Five of the archive's 1,370 weapon records differ** (`mercs-assets`'
//! `corpus_chassis::every_weapon_the_original_join_moves`): the Naga
//! Prime's two Arrow IVs (`NGA00STD`, `cArrowIV`, each side torso to its
//! arm) and the `CPLT-C3`'s left one (`CAT01STD`, `ArrowIV`, left torso to
//! left arm), whose codes sit in a torso and the arm on the same side; and
//! the ASN-101 Assassin's two small lasers (`ASAFASTD`, `SLAS`, each leg to
//! its side torso). The Naga Prime is an AI in four missions.
//!
//! **What does not move with it.** A critical hit, a section's loss and its
//! component sweep find a weapon by its code in the struck location's
//! critical slots, never by this location, so a leg weapon is still lost
//! with its leg and a Naga's Arrow IV with either location that holds its code;
//! and the HUD's two weapon columns put each side's torso, arm and leg in
//! the same column, so no weapon changes column.

/// Which location a weapon whose code the `MEK` puts in two places, or in a
/// leg, is mounted in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MekJoin {
    /// **This project's join before `RULE` version 98**: the first location
    /// holding the code, a leg weapon in its leg. Every recording made
    /// before it, and the default, so every harness and the soak fly it.
    #[default]
    FirstMatch,
    /// **Both original builds' join**, both presets' columns: the last
    /// location holding the code, a leg weapon stored as its side torso.
    Original,
}

/// **The location both original builds store for a weapon found last in
/// `found`**: a leg is stored as the side torso above it (left leg 6 to
/// left torso 1, right leg 7 to right torso 3); every other location as
/// itself.
#[must_use]
pub fn stored_location(found: u8) -> u8 {
    match found {
        6 => 1,
        7 => 3,
        other => other,
    }
}

/// **Where a weapon is mounted under `join`**, from the locations whose
/// critical slots hold its code, in the record's order (head, left torso,
/// centre torso, right torso, left arm, right arm, left leg, right leg).
/// `None` when none holds it.
#[must_use]
pub fn location(join: MekJoin, holding: impl DoubleEndedIterator<Item = u8>) -> Option<u8> {
    let mut holding = holding;
    match join {
        MekJoin::FirstMatch => holding.next(),
        MekJoin::Original => holding.next_back().map(stored_location),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// **The last match wins** in the original, the first in this project's
    /// join before it: the Naga Prime's two Arrow IVs and the `CPLT-C3`'s
    /// one, in a torso and the arm on its side.
    #[test]
    fn a_code_in_two_locations_takes_the_last_under_the_original() {
        for (torso, arm) in [(1u8, 4u8), (3, 5)] {
            let holding = || [torso, arm].into_iter();
            assert_eq!(location(MekJoin::FirstMatch, holding()), Some(torso));
            assert_eq!(location(MekJoin::Original, holding()), Some(arm));
        }
    }

    /// **A leg weapon is stored as its side torso** in the original (the
    /// ASN-101 Assassin's two), and stays in its leg in the join before.
    #[test]
    fn a_leg_weapon_lands_on_its_side_torso_under_the_original() {
        for (leg, torso) in [(6u8, 1u8), (7, 3)] {
            assert_eq!(location(MekJoin::FirstMatch, [leg].into_iter()), Some(leg));
            assert_eq!(location(MekJoin::Original, [leg].into_iter()), Some(torso));
        }
        // The remap follows the last match: a code in an arm and the leg
        // below goes to the side torso, not the arm.
        assert_eq!(location(MekJoin::Original, [4u8, 6].into_iter()), Some(1));
        assert_eq!(location(MekJoin::FirstMatch, [4u8, 6].into_iter()), Some(4));
    }

    /// Every location that holds a code alone is itself under both joins,
    /// but for the legs; a code no location holds is `None` under both.
    #[test]
    fn one_location_is_itself_but_for_the_legs() {
        for found in 0..8u8 {
            assert_eq!(
                location(MekJoin::FirstMatch, [found].into_iter()),
                Some(found)
            );
            let expected = [0, 1, 2, 3, 4, 5, 1, 3][usize::from(found)];
            assert_eq!(
                location(MekJoin::Original, [found].into_iter()),
                Some(expected)
            );
        }
        for join in [MekJoin::FirstMatch, MekJoin::Original] {
            assert_eq!(location(join, std::iter::empty()), None);
        }
    }
}
