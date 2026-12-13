//! **A weapon in a location its chassis authors no muzzle for fires from a
//! borrowed one** (round eleven's muzzle-rule; `RULE` version 97; ADR 0177;
//! the owner's answer of 2026-11-07, "Yes", both presets).
//!
//! **What both original builds do.** The movement object keeps eight muzzle
//! nodes, one per body location, filled from the chassis's `POFO` records;
//! a weapon's update reads the entry for its slot's location and the fire
//! method returns before anything else when it is null (16-bit
//! `0x1006C56D`, 8-bit `0x10060BED`). No code copies another node into an
//! empty entry. So a weapon in a location the chassis authors no muzzle for
//! never fires: 39 weapons on 14 AI loadouts, 20 in a location whose
//! chassis authors muzzles elsewhere and 19 on the two chassis that author
//! none (`DUMBFUCK`, `VEHICLEI`). See
//! `docs/behavior/weapons-without-a-muzzle.md`.
//!
//! [`MissingMuzzles::StandIn`] is this project's rule before `RULE` version
//! 97, and every recording made before it: such a weapon fires from the
//! stand-in, the caller's height on the actor's centre line
//! (`StandIns::muzzle_height`). [`MissingMuzzles::Borrowed`], both presets'
//! columns, gives it a muzzle by one rule over the chassis's own nodes:
//!
//! 1. **its own location's**, as ever;
//! 2. else **its side pair's**: the left torso and the left arm for each
//!    other, the right torso and the right arm ([`side_pair`]), the same
//!    pairing the original's own `MEK` join makes when it fires a leg weapon
//!    from its side torso;
//! 3. else **the aim node** (`EYEO`), the node every shot's direction is
//!    already read off;
//! 4. else the stand-in, which no shipped AI loadout reaches.
//!
//! **A function of the location alone**, so a join that changes a weapon's
//! location (the `MEK` last-match join, lane mek-join) changes its muzzle
//! under the same rule. **And of what the chassis authors, never of what is
//! left of it**: a weapon whose own muzzle was thrown keeps that muzzle (and
//! goes with it under `RULE` 95's second column), and a weapon that borrows
//! a muzzle goes when that muzzle's part is thrown, by the same rule
//! ([`MuzzleSource::carrier_index`], `crate::thrown_muzzles`).

/// Whether a weapon whose location has no muzzle borrows one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MissingMuzzles {
    /// **This project's rule before `RULE` version 97**: the stand-in
    /// height on the centre line. Every recording made before it, and the
    /// default, so every harness and the soak fly it.
    #[default]
    StandIn,
    /// The owner's rule in both presets: its own location's, else its side
    /// pair's, else the aim node.
    Borrowed,
}

/// **Where a weapon's shots leave its actor**, by [`source`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MuzzleSource {
    /// Its own location's authored muzzle.
    Own(u8),
    /// Its side pair's authored muzzle ([`side_pair`]): the location named.
    SidePair(u8),
    /// The chassis's aim node.
    AimNode,
    /// The stand-in height on the centre line: a mount whose location did
    /// not resolve, a chassis that gave nothing, or the rule before 97.
    StandIn,
}

/// The pseudo-location the aim node's carriers are kept at in
/// `crate::thrown_muzzles::MuzzleCarriers`, after the eight body locations.
pub const AIM_NODE: usize = crate::mech::SECTION_COUNT;

impl MuzzleSource {
    /// The entry of `crate::thrown_muzzles::MuzzleCarriers` that says which
    /// throws take this muzzle: the location's own for an authored one, the
    /// side pair's for a borrowed one, [`AIM_NODE`] for the aim node, and
    /// none for the stand-in, which nothing carries.
    #[must_use]
    pub fn carrier_index(self) -> Option<usize> {
        match self {
            MuzzleSource::Own(location) | MuzzleSource::SidePair(location) => {
                Some(usize::from(location))
            }
            MuzzleSource::AimNode => Some(AIM_NODE),
            MuzzleSource::StandIn => None,
        }
    }
}

/// **A location's side pair**: the left torso (1) and the left arm (4) for
/// each other, the right torso (3) and the right arm (5). The head, the
/// centre torso and the legs have none.
///
/// A convention, not a measurement of which side a node is on: on 20 of 63
/// Mechs the two side torsos' origins sit the other way round
/// (`docs/formats/bwd-model-states.md`), and none of the locations it
/// serves tags a part that would say.
#[must_use]
pub fn side_pair(location: u8) -> Option<u8> {
    match location {
        1 => Some(4),
        4 => Some(1),
        3 => Some(5),
        5 => Some(3),
        _ => None,
    }
}

/// **The muzzle a weapon in `location` fires from under `rule`**, given
/// which locations the chassis authors a muzzle for and whether it authors
/// an aim node. `None` (a mount whose location did not resolve) is the
/// stand-in under either rule.
#[must_use]
pub fn source(
    rule: MissingMuzzles,
    location: Option<u8>,
    authored: impl Fn(u8) -> bool,
    aim_node: bool,
) -> MuzzleSource {
    let Some(location) = location else {
        return MuzzleSource::StandIn;
    };
    if authored(location) {
        return MuzzleSource::Own(location);
    }
    if rule == MissingMuzzles::StandIn {
        return MuzzleSource::StandIn;
    }
    if let Some(pair) = side_pair(location).filter(|pair| authored(*pair)) {
        return MuzzleSource::SidePair(pair);
    }
    if aim_node {
        return MuzzleSource::AimNode;
    }
    MuzzleSource::StandIn
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The Armored Scout's chassis (`TANKB`): the two arms alone.
    fn arms(location: u8) -> bool {
        matches!(location, 4 | 5)
    }

    #[test]
    fn the_pairs_are_the_two_sides_and_nothing_else() {
        assert_eq!(side_pair(1), Some(4));
        assert_eq!(side_pair(4), Some(1));
        assert_eq!(side_pair(3), Some(5));
        assert_eq!(side_pair(5), Some(3));
        for none in [0, 2, 6, 7, 8, 200] {
            assert_eq!(side_pair(none), None, "location {none}");
        }
    }

    #[test]
    fn an_authored_muzzle_is_its_own_under_either_rule() {
        for rule in [MissingMuzzles::StandIn, MissingMuzzles::Borrowed] {
            assert_eq!(source(rule, Some(5), arms, true), MuzzleSource::Own(5));
        }
    }

    #[test]
    fn the_rule_before_97_leaves_every_hole_to_the_stand_in() {
        for location in [0, 1, 2, 3] {
            assert_eq!(
                source(MissingMuzzles::StandIn, Some(location), arms, true),
                MuzzleSource::StandIn
            );
        }
    }

    #[test]
    fn a_hole_borrows_its_side_pair_then_the_aim_node() {
        let rule = MissingMuzzles::Borrowed;
        // The scout's SRM 4 in the left torso and small laser in the right.
        assert_eq!(source(rule, Some(1), arms, true), MuzzleSource::SidePair(4));
        assert_eq!(source(rule, Some(3), arms, true), MuzzleSource::SidePair(5));
        // The carrier's machine gun in the head; a centre torso; a leg.
        assert_eq!(source(rule, Some(0), arms, true), MuzzleSource::AimNode);
        assert_eq!(source(rule, Some(2), arms, true), MuzzleSource::AimNode);
        assert_eq!(source(rule, Some(6), arms, true), MuzzleSource::AimNode);
        // A chassis that authors none (`VEHICLEI`): every location the aim
        // node's, the arms' too.
        assert_eq!(
            source(rule, Some(4), |_| false, true),
            MuzzleSource::AimNode
        );
        // And with no aim node either, the stand-in.
        assert_eq!(
            source(rule, Some(4), |_| false, false),
            MuzzleSource::StandIn
        );
        // A pair that is itself a hole is no pair.
        assert_eq!(
            source(rule, Some(1), |l| l == 5, true),
            MuzzleSource::AimNode
        );
    }

    #[test]
    fn a_mount_with_no_location_keeps_the_stand_in() {
        assert_eq!(
            source(MissingMuzzles::Borrowed, None, arms, true),
            MuzzleSource::StandIn
        );
    }

    #[test]
    fn each_source_names_the_carriers_that_take_it() {
        assert_eq!(MuzzleSource::Own(2).carrier_index(), Some(2));
        assert_eq!(MuzzleSource::SidePair(4).carrier_index(), Some(4));
        assert_eq!(MuzzleSource::AimNode.carrier_index(), Some(AIM_NODE));
        assert_eq!(MuzzleSource::StandIn.carrier_index(), None);
    }
}
