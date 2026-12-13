//! **What a rule-taken state entry does** (`RULE` version 107, ADR 0214;
//! the owner's checklist 27: on `myb1scn1` the escort "can become 'stuck'
//! after the first engagement with the jagermech. The dragon stands still
//! and doesn't proceed to the next nav point, blocking progress on the
//! mission.").
//!
//! Two things the original's state entry (`0x1000AF67`, the 8-bit build's
//! `0x100076C0`) does that this simulation did not, both read again from
//! both builds on 2026-11-22 after the owner's flight, and both on the path
//! his Dragon took.
//!
//! **It clears the saved slot.** The rule evaluator calls the entry with a
//! fourth argument of 0 (`push 0` at `0x100086A2`, before the nested call
//! that expands the destination; the earlier reading counted the three
//! pushes that sit directly above the call at `0x100086DC` and took the
//! fourth for a slot nothing wrote). On 0 the entry sets the saved count to
//! 0; on anything else it saves. The callers that pass 1 are the reactive
//! acquisition, the sighting and a player's order other than patrol; the
//! evaluator, the resume gate, the order wrapper and the rest pass 0. So a
//! saved excursion lives only while the actor is still in `target` after
//! being attacked or sent: the rule that takes it on into `attack` clears
//! it, and the save gate's own save (`DEFLT`'s patrol rule, the only one in
//! the nine tables) is undone by the entry that follows it.
//!
//! Kept across those entries, as [`StateEntry::Held`] keeps it, the slot
//! outlived the fight it was saved for. The Dragon, attacked while it fought
//! its first JagerMech, carried `(attack, the first JagerMech)` through the
//! second one's death; the record change that should have sent it to its
//! next nav point was refused, because the order wrapper (`0x1000AE8F`)
//! moves no actor with something saved, and was never asked again.
//!
//! **It expands the selector `0x2100` to the group's home.** A destination
//! with a selector bit is resolved at the entry, and `0x2100` asks
//! `0x100427F3` with the actor's group: the first bound handle of the
//! group's first record of kind `0x20`, and, **where it has none, of its
//! record 0**. No shipped record is of kind `0x20`; record 0's first bound
//! target is the group's start marker in every group of the archive. The
//! entry keeps the handle only where it resolves for the actor, and
//! otherwise leaves both targets 0. `LRECON`'s attack rule ("target lost:
//! resume, else go direct to `0x2100`") therefore sends a recon leader that
//! has won a fight home, where it goes idle and the work assignment sends it
//! on. Read as marker slot 0, which is what [`StateEntry::Held`] leaves it,
//! the selector resolved to nothing and the actor stood for good: the
//! Dragon here, and `bet2scn1`'s tank before `RULE` 66 mended that one
//! scene (ADR 0093).
//!
//! Not built: the player's Disengage order, the selector's other user
//! (`0x1000B8BB`), and the entry's two further conditions on the home (the
//! group has a live record and a living member).

/// The selector that asks for the asking actor's group's home.
pub const GROUP_HOME_SELECTOR: u16 = 0x2100;

/// What a rule-taken state entry does to the saved slot and to the home
/// selector.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StateEntry {
    /// As this simulation ran before `RULE` version 107: the saved slot left
    /// as the gates left it, the selector `0x2100` read as a handle that
    /// names nothing. Every recording made before 107, the soak and the
    /// harnesses.
    Held,
    /// Both builds': the saved slot cleared, `0x2100` the group's home.
    Recovered,
}

impl StateEntry {
    /// What the evaluator's own entry does to the saved slot.
    #[must_use]
    pub const fn evaluator_entry(self) -> crate::ai_rules::OnEntry {
        match self {
            Self::Held => crate::ai_rules::OnEntry::Keep,
            Self::Recovered => crate::ai_rules::OnEntry::Clear,
        }
    }

    /// Whether an entry at [`GROUP_HOME_SELECTOR`] is expanded to the
    /// group's home.
    #[must_use]
    pub const fn expands_home(self) -> bool {
        matches!(self, Self::Recovered)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ai_rules::OnEntry;

    #[test]
    fn the_recovered_entry_clears_and_expands_and_the_held_one_does_neither() {
        assert_eq!(StateEntry::Held.evaluator_entry(), OnEntry::Keep);
        assert_eq!(StateEntry::Recovered.evaluator_entry(), OnEntry::Clear);
        assert!(!StateEntry::Held.expands_home());
        assert!(StateEntry::Recovered.expands_home());
    }
}
