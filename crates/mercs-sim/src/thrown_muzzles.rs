//! **A weapon whose muzzle hangs under a part shot off goes with the part**
//! (round nine's vehicle-muzzles; `RULE` version 95's second column, a
//! placeholder; ADR 0167; the owner's answer of 2026-11-06 to lane
//! vehicle-hits' finding, "destroyed with it, under both presets").
//!
//! **What both original builds do.** A weapon is disabled by a critical on
//! the section its code is assigned to, by that section's destruction (the
//! component sweep) or by the death, and by nothing else; the firing path
//! tests the slot's state and a non-null muzzle node (read 2026-11-06 in
//! `mercsw.dll`). The muzzle is a node of the model, and the section a
//! weapon is assigned to need not be the section whose part the muzzle
//! hangs under. bet3's and bet4's SRM Carrier (`tankc`, `srm00std`) assigns
//! its two SRM 6 to the arms and its machine gun to the head, and hangs all
//! four muzzles under its turret, the right arm's part: when the right arm
//! goes the turret is thrown and the right SRM 6 destroyed, and the left
//! SRM 6 and the machine gun fire on from where the turret was (the
//! original's thrown node keeps its last world matrix, so its shots leave a
//! fixed point; this project's leave the turret's place on the vehicle).
//!
//! [`ThrownMuzzles::FireOn`] is that rule, every recording made before
//! `RULE` version 95's second column. [`ThrownMuzzles::Destroyed`], both
//! presets' columns: when a section's own throw comes (the arms, the legs,
//! the centre torso and a head that kills), every weapon whose muzzle node
//! is in the throw, or hangs under a node in it, is destroyed as a weapon in
//! a destroyed section is: its slot's destroyed flag, its code off the
//! critical lists, silently. [`MuzzleCarriers`] says, per fire location,
//! which sections' throws carry that location's muzzle; the client and the
//! server fill it from the chassis at load.

/// Whether a weapon whose muzzle comes off with a thrown part fires on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ThrownMuzzles {
    /// **Both original builds'**: only the section a weapon is assigned to
    /// (or the death) disables it; a weapon whose muzzle another section
    /// throws fires on from where that part was. Every recording made
    /// before `RULE` version 95's second column, and the default, so every
    /// harness and the soak fly it.
    #[default]
    FireOn,
    /// The owner's rule in both presets: the weapon goes with the part.
    Destroyed,
}

/// **Per fire location, the sections whose throw carries its muzzle**: bit
/// `s` of entry `l` is set when section `s`'s throw takes location `l`'s
/// muzzle node or one of its ancestors. All clear (the default) for an
/// actor whose chassis gave none, so nothing is ever destroyed by a throw.
///
/// **And a ninth entry for the aim node**
/// ([`crate::missing_muzzles::AIM_NODE`], `RULE` version 97): the throws
/// that take it, read only for a weapon that borrows it
/// ([`crate::missing_muzzles::MissingMuzzles::Borrowed`]). [`carriers`]
/// builds the nine from a chassis's eight and its aim node's.
pub type MuzzleCarriers = [u8; crate::mech::SECTION_COUNT + 1];

/// The nine entries of [`MuzzleCarriers`]: the eight locations' carriers
/// and then the aim node's.
#[must_use]
pub fn carriers(locations: [u8; crate::mech::SECTION_COUNT], aim_node: u8) -> MuzzleCarriers {
    std::array::from_fn(|index| locations.get(index).copied().unwrap_or(aim_node))
}

/// Whether `carriers` say section `section`'s throw takes the muzzle of fire
/// location `location`.
#[must_use]
pub fn carried(carriers: &MuzzleCarriers, location: usize, section: usize) -> bool {
    section < 8
        && carriers
            .get(location)
            .is_some_and(|bits| bits & (1u8 << section) != 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_carrier_bit_names_its_section_and_nothing_else() {
        let mut carriers = MuzzleCarriers::default();
        // The carrier's left arm's muzzle under the right arm's turret.
        carriers[4] = 1 << 5;
        assert!(carried(&carriers, 4, 5));
        assert!(!carried(&carriers, 4, 4));
        assert!(!carried(&carriers, 5, 5));
        assert!(!carried(&carriers, 9, 5));
        assert!(!carried(&carriers, 4, 9));
    }

    #[test]
    fn the_aim_nodes_carriers_follow_the_eight() {
        let mut eight = [0u8; 8];
        eight[5] = 1 << 5;
        let nine = carriers(eight, 1 << 5);
        assert!(carried(&nine, 5, 5));
        assert!(carried(&nine, crate::missing_muzzles::AIM_NODE, 5));
        assert!(!carried(&nine, 4, 5));
    }
}
