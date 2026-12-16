//! **An AI actor in `target` turns its torso onto its target** (both
//! presets, `RULE` version 141, ADR 0281; item 27 of the tester batch, "the
//! artillery pieces often delay engaging the assault lance after the player
//! has found it, or fire at a thin rate"): a recovery.
//!
//! **What the original does.** The generic handler `0x10009CD7` runs state 2
//! (`target`) as: clear the two fire controls, avoidance, throttle, the yaw
//! helper `0x1000A3B9` (which writes the leg yaw and answers the bearing to
//! the target from the legs' heading, `+0xD4 - +0x60` wrapped), then the
//! firing dispatcher `0x10005370` with that bearing. Both aim routines it
//! picks between end the same way, **whether or not a shot was taken**:
//!
//! - the window in bearing is the handed bearing **less the torso's pan**
//!   `+0x6C` (`0x1000564A`, `fsub [eax+0x6c]`), so it is taken against the
//!   torso, as the attack state's;
//! - the torso's pan command, drive `+0x04`, is `0x1000A35D(ai, bearing, 0)`
//!   times 4096 (`0x10005806` to `0x10005825`): the bearing from the legs,
//!   scaled by `[0x100870D8]` (1/11,520) and held to 1/64 by `0x1000B97F`,
//!   that is the bearing itself up to 180 degrees.
//!
//! For a Mech walking at its target the legs face it and the pan is small.
//! **For an emplacement it is everything**: its legs never turn, so the only
//! thing that can bring its guns onto a target in `target` is that pan.
//!
//! **What this project did before** ([`TargetAim::Legs`]): the target
//! state's firing branch wrote the pan for a leading pilot alone (`RULE`
//! 118, whose ADR read the plain routine as leaving the torso alone) and took
//! every other pilot's window against the legs. An emplacement in `target`
//! kept whatever pan it had and fired only when its target walked into ten
//! degrees of its hull's heading. On `mcc3scn1`, with the player put at the
//! assault lance (`artillery_diagnostic`, the tester batch's item 27), the
//! first artillery cycle came 31 to 49 s after the find under both presets,
//! and under Enhanced a piece a raider held never fired at the lance.
//!
//! [`TargetAim::Torso`], both columns: every AI actor in `target`, leading or
//! not, is asked for the pan its legs are short by, clamped to its torso's
//! limit (as the attack state asks), and its window is taken against its
//! torso. Every recording made before 141 replays [`TargetAim::Legs`], the
//! runtime's default, so every harness aims as before.

/// How an AI actor in `target` aims its torso (`RULE` version 141).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TargetAim {
    /// This project before `RULE` 141: a plain pilot's torso is not asked
    /// for a pan in `target`, and its window is taken against its legs.
    /// Every recording made before 141, and every harness.
    #[default]
    Legs,
    /// The original's (`0x10005633`, `0x100053AF`): every pilot's torso is
    /// asked for the pan its legs are short by, and its window is taken
    /// against the torso. Both columns.
    Torso,
}

impl TargetAim {
    /// Whether an actor in `target` turns its torso onto its target and
    /// fires by the torso's bearing: every pilot under [`TargetAim::Torso`],
    /// a leading one (`leading`, `RULE` 118) under either.
    #[must_use]
    pub fn turns_torso(self, leading: bool) -> bool {
        leading || self == Self::Torso
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_rule_turns_every_pilots_torso_and_the_rule_before_only_a_leading_ones() {
        assert!(TargetAim::Torso.turns_torso(false));
        assert!(TargetAim::Torso.turns_torso(true));
        assert!(!TargetAim::Legs.turns_torso(false));
        assert!(TargetAim::Legs.turns_torso(true));
        assert_eq!(TargetAim::default(), TargetAim::Legs);
    }
}
