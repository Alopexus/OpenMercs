//! Who is hostile to whom.
//!
//! Small, and load-bearing for everything that picks a target. The rules are
//! two selectors with **different** conditions, and the difference is the
//! recovered part: acquiring a hostile target rejects neutrals outright, while
//! retaliating does not need to, because a candidate that is already attacking
//! the caller has settled the question by attacking.
//!
//! See `docs/formats/bwd-star.md`.
//!
//! The allegiance type and the hostile selector live in [`crate::ai`], which
//! established them and which `sensors` already builds on. They are re-exported
//! here rather than restated, because a rule with two homes is a rule that will
//! disagree with itself.

pub use crate::ai::{ActorAllegiance as Allegiance, classic_is_hostile_candidate};

/// Runtime camouflage table entries, and therefore the range of a team
/// identity.
///
/// The team identity is **also** the camouflage index — one field, two jobs.
/// The authored range is exactly this table's width, which is what makes the
/// join a dependency rather than a correlation.
pub const TEAM_IDENTITIES: usize = 8;

/// One group's identity, as plain data.
///
/// The team identity and the allegiance are different fields with different
/// jobs, and a reimplementation must not substitute one for the other: the
/// drawing path reads the team identity and never reads allegiance.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GroupIdentity {
    /// `0..=7`. Also the camouflage table index.
    pub team: u8,
    pub allegiance: Allegiance,
}

impl GroupIdentity {
    /// Whether the team identity is inside the camouflage table.
    ///
    /// Reported rather than clamped: a team identity outside the table would
    /// index past it, and silently folding it to zero would dress the group as
    /// someone else.
    #[must_use]
    pub fn team_is_in_range(self) -> bool {
        (self.team as usize) < TEAM_IDENTITIES
    }
}

/// Whether `caller` may retaliate against `candidate`.
///
/// **Weaker than acquisition, deliberately.** This path only requires a
/// different allegiance, because the candidate must already be attacking the
/// caller to reach it — being attacked settles the question that the neutral
/// rejection exists to answer. Sharing one predicate with
/// [`is_hostile_candidate`] would make a neutral that opened fire immune to
/// return fire.
#[must_use]
pub fn may_retaliate_against(caller: Allegiance, candidate: Allegiance) -> bool {
    candidate != caller
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: [Allegiance; 3] = [
        Allegiance::PlayerAligned,
        Allegiance::Opposing,
        Allegiance::Neutral,
    ];

    /// Both rejections, stated separately. The second is not implied by the
    /// first: a neutral caller is covered by "not my own", but a player-aligned
    /// caller needs the neutral rule to leave noncombatants alone.
    #[test]
    fn the_hostile_selector_rejects_its_own_allegiance_and_always_rejects_neutral() {
        for caller in ALL {
            assert!(
                !classic_is_hostile_candidate(caller, caller),
                "{caller:?} acquired its own allegiance"
            );
            assert!(
                !classic_is_hostile_candidate(caller, Allegiance::Neutral),
                "{caller:?} acquired a neutral"
            );
        }
        assert!(classic_is_hostile_candidate(
            Allegiance::PlayerAligned,
            Allegiance::Opposing
        ));
        assert!(classic_is_hostile_candidate(
            Allegiance::Opposing,
            Allegiance::PlayerAligned
        ));
        // The neutral rejection is about the **candidate**, not the caller. A
        // neutral caller is not stopped from acquiring non-neutral targets, and
        // this asserts that asymmetry rather than an assumed symmetry: writing
        // the test the other way round is what caught the difference.
        assert!(classic_is_hostile_candidate(
            Allegiance::Neutral,
            Allegiance::Opposing
        ));
        assert!(classic_is_hostile_candidate(
            Allegiance::Neutral,
            Allegiance::PlayerAligned
        ));
    }

    /// Retaliation is the weaker test. A neutral that opens fire must not be
    /// immune to return fire, which is what a shared predicate would make it.
    #[test]
    fn retaliation_needs_only_a_different_allegiance() {
        assert!(may_retaliate_against(
            Allegiance::PlayerAligned,
            Allegiance::Neutral
        ));
        assert!(!classic_is_hostile_candidate(
            Allegiance::PlayerAligned,
            Allegiance::Neutral
        ));
        for caller in ALL {
            assert!(!may_retaliate_against(caller, caller));
        }
    }

    /// Every pair where the two selectors disagree involves a neutral, and
    /// those are exactly the pairs the difference exists for.
    #[test]
    fn the_two_selectors_differ_only_on_neutrals() {
        for caller in ALL {
            for candidate in ALL {
                if classic_is_hostile_candidate(caller, candidate)
                    != may_retaliate_against(caller, candidate)
                {
                    assert_eq!(
                        candidate,
                        Allegiance::Neutral,
                        "{caller:?} against {candidate:?} should not differ"
                    );
                }
            }
        }
    }

    /// The team identity is the camouflage index, so a value outside the table
    /// is reported rather than folded — dressing a group as someone else is
    /// worse than refusing to dress it.
    #[test]
    fn a_team_identity_outside_the_camouflage_table_is_reported() {
        for team in 0..8u8 {
            assert!(
                GroupIdentity {
                    team,
                    allegiance: Allegiance::Opposing
                }
                .team_is_in_range()
            );
        }
        assert!(
            !GroupIdentity {
                team: 8,
                allegiance: Allegiance::Opposing
            }
            .team_is_in_range()
        );
    }
}
