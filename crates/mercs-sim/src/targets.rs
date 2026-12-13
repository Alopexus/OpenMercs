//! Objective targets: what an objective is bound to, and how the answers about
//! those bindings become one outcome.
//!
//! This is the other half of the seam [`crate::mission`] leaves open. The
//! mission kernel owns timing and aggregation and takes a [`TargetOutcome`] per
//! objective; this module is how that outcome is reached from what the world
//! knows about each individual bound target.
//!
//! **The quantifier differs by kind and it is not a detail.** "All bound
//! targets pass the destruction test" and "the player reaches *a* bound
//! target's proximity radius" aggregate the same per-target answers in opposite
//! ways, and each kind's quantifier below is the one its recovered description
//! states. See `docs/formats/bwd-mtbl.md`.

use crate::mission::{TargetOutcome, kind};

/// The handle and family types live in [`crate::ai`], which established them
/// and which `sensors` already builds on. Re-exported rather than restated.
///
/// That matters here beyond tidiness: `ai`'s masking is `0x0f00` and it knows
/// about the **invalid marker at bit 12**, which the resolver sets on a handle
/// it could not resolve. A second copy masking `0xff00` would report an
/// invalidated actor handle as belonging to no family at all.
pub use crate::ai::{TargetFamily as Family, TargetHandle as Handle};

/// Handles one live objective can hold.
///
/// A legacy limit, and a real one: the registrar appends and stops. An
/// objective bound to more world objects than this collects the first forty and
/// silently ignores the rest, which is reproduced rather than raised.
pub const HANDLES_PER_OBJECTIVE: usize = 40;
/// Objectives one group can hold.
pub const OBJECTIVES_PER_GROUP: usize = 48;
/// Groups a mission can hold.
pub const GROUPS: usize = 16;

/// The handles one objective collected, at its legacy limit.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct BoundTargets {
    handles: Vec<Handle>,
    /// Handles the registrar refused because the objective was full.
    pub refused: usize,
}

impl BoundTargets {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Append a handle, up to the legacy limit.
    ///
    /// Returns whether it was taken. A refusal is counted rather than ignored,
    /// because an objective quietly bound to fewer targets than its author
    /// intended is a mission that cannot be completed and looks like a bug
    /// somewhere else entirely.
    pub fn append(&mut self, handle: Handle) -> bool {
        if self.handles.len() >= HANDLES_PER_OBJECTIVE {
            self.refused += 1;
            return false;
        }
        self.handles.push(handle);
        true
    }

    #[must_use]
    pub fn handles(&self) -> &[Handle] {
        &self.handles
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.handles.is_empty()
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.handles.len()
    }
}

/// How a kind aggregates the per-target answers it gets.
///
/// Four shapes, and they are four because each is one arm of the recovered
/// evaluator. Three of the four are "combine and succeed"; only [protect] can
/// report bad news, and it is the only kind whose arm writes a failed status of
/// its own accord.
///
/// [protect]: Quantifier::NoneMayPass
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Quantifier {
    /// Every bound target must pass for the objective to be satisfied.
    All,
    /// Any one passing satisfies it. **No shipped kind uses it** — see
    /// [`quantifier`], where the reach kind that once did was corrected to
    /// [`Quantifier::All`]. Kept because the shape is a real one and a future
    /// reading may need it.
    Any,
    /// Every bound target must **fail** the question. The leave-area order: it
    /// asks whether the group is inside a marker and is satisfied when the answer
    /// is no for every one of them.
    ///
    /// Not the same as [`Quantifier::NoneMayPass`], and the difference is the
    /// whole point — this one produces a **success**, not a violation.
    AllFail,
    /// Any one passing **violates** it: the protect kind, where the per-target
    /// answer is the bad news rather than the good and the deadline supplies the
    /// good.
    NoneMayPass,
}

/// The quantifier a kind aggregates with, or `None` for a kind that binds no
/// targets — the bootstrap and control records.
///
/// Each is now the one its **arm of the evaluator** performs, which corrected two
/// readings taken from the specification's prose:
///
/// - the reach kind is `All`, not `Any`. Its description — "the player or a group
///   actor reaches **a** bound target's proximity radius" — quantifies the
///   *observer*, not the target, and the arm loops every bound handle and
///   requires each one. No shipped reach objective binds more than one target, so
///   the two readings agree on the archive and differ on any edited mission.
/// - the leave-area kind is `AllFail`, not `NoneMayPass`. Its arm negates the
///   proximity answer and requires all of them, so leaving the area is a
///   **success**; being inside one is simply not yet done. Under the previous
///   reading a group standing where it was placed violated the order on the first
///   evaluation, which failed a shipped mission at second zero.
#[must_use]
pub fn quantifier(kind_mask: u32) -> Option<Quantifier> {
    if kind_mask & (kind::TARGET_STATUS | kind::ALL_TARGETS_PASS) != 0 {
        return Some(Quantifier::All);
    }
    if kind_mask & (kind::TARGETS_DISCOVERED | kind::GROUP_DISCOVERY) != 0 {
        return Some(Quantifier::All);
    }
    if kind_mask & kind::REACH_TARGET != 0 {
        return Some(Quantifier::All);
    }
    // Protect: a target lost is the answer that matters, and surviving to the
    // deadline is what success is — so this predicate can only ever report bad
    // news, and the mission kernel's deadline handles the good.
    if kind_mask & kind::PROTECT_TARGETS != 0 {
        return Some(Quantifier::NoneMayPass);
    }
    // Leave-area: "actors remain outside bound-target proximity" is the success
    // condition, not a constraint being policed.
    if kind_mask & kind::LEAVE_AREA != 0 {
        return Some(Quantifier::AllFail);
    }
    None
}

/// Turn per-target answers into one objective outcome.
///
/// `passes` answers the question that objective's kind asks of one handle —
/// destroyed, discovered, reached, or inside the radius, depending. The kernel
/// does not know which question it is; it knows how to combine the answers.
///
/// **An objective with no bound targets stays [`TargetOutcome::Pending`]
/// here.** This combines answers and has none to combine. **Both builds do
/// not keep such a record pending**: their evaluator's target flag starts
/// true and no per-target loop clears it, so it succeeds on its first
/// evaluation (fails, for protect). This kernel kept it pending from
/// 2026-08-16 on the reading that shipped data reaches it only where a key
/// names a resource the archive does not hold; it does (spa3scn1's and
/// bet3scn1's endings, wave 5's G13), so the runtime answers it above this,
/// under `RULE` version 61: [`crate::unbound_targets`].
#[must_use]
pub fn evaluate<F>(kind_mask: u32, targets: &BoundTargets, mut passes: F) -> TargetOutcome
where
    F: FnMut(Handle) -> bool,
{
    let Some(quantifier) = quantifier(kind_mask) else {
        return TargetOutcome::Pending;
    };
    if targets.is_empty() {
        return TargetOutcome::Pending;
    }
    let handles = targets.handles();
    match quantifier {
        Quantifier::All => {
            if handles.iter().all(|handle| passes(*handle)) {
                TargetOutcome::Satisfied
            } else {
                TargetOutcome::Pending
            }
        }
        Quantifier::Any => {
            if handles.iter().any(|handle| passes(*handle)) {
                TargetOutcome::Satisfied
            } else {
                TargetOutcome::Pending
            }
        }
        Quantifier::AllFail => {
            if handles.iter().all(|handle| !passes(*handle)) {
                TargetOutcome::Satisfied
            } else {
                TargetOutcome::Pending
            }
        }
        Quantifier::NoneMayPass => {
            if handles.iter().any(|handle| passes(*handle)) {
                TargetOutcome::Violated
            } else {
                TargetOutcome::Pending
            }
        }
    }
}

/// Widen and normalise an authored objective-kind mask the way the registrar
/// does before matching.
///
/// Two families are made mutually compatible. Without this a `0x0100` proximity
/// record would not match a `0x0200` order record authored for the same key,
/// and 2,222 of the archive's key joins depend on it.
///
/// This is the same rule `mercs_formats::bwd::normalize_target_kind_mask`
/// applies on the producer side. It is restated here rather than shared because
/// the two sides are different layers and `mercs-sim` takes no formats
/// dependency; the test below pins the values so they cannot drift.
#[must_use]
pub fn normalize_kind_mask(mut mask: u32) -> u32 {
    if mask & 0x730 != 0 {
        mask |= 0x730;
    }
    if mask & 0x3 != 0 {
        mask |= 0x3;
    }
    mask
}

/// Whether a registration's kind mask and an objective's intersect.
///
/// The registrar requires a **nonzero intersection** of the two normalised
/// masks, not equality. Both sides are normalised first, because a record
/// authored `0x0002` registers as `0x0003` and an objective authored `0x0001`
/// would otherwise never see it.
#[must_use]
pub fn masks_are_compatible(objective_mask: u32, registration_mask: u32) -> bool {
    normalize_kind_mask(objective_mask) & normalize_kind_mask(registration_mask) != 0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn handles(count: usize) -> BoundTargets {
        let mut bound = BoundTargets::new();
        for slot in 0..count {
            bound.append(Handle::new(Family::StaticWorldObject, slot as u8));
        }
        bound
    }

    /// The three families are distinguished by the high byte, and a tag no
    /// registrar produces is unrecognised rather than defaulted — the question
    /// asked of a handle depends on which family it is.
    #[test]
    fn a_handle_carries_its_family_in_the_high_byte() {
        assert_eq!(Handle::new(Family::NavigationMarker, 7).0, 0x0107);
        assert_eq!(Handle::new(Family::Actor, 7).0, 0x0207);
        assert_eq!(Handle::new(Family::StaticWorldObject, 7).0, 0x0407);
        for family in [
            Family::NavigationMarker,
            Family::Actor,
            Family::StaticWorldObject,
        ] {
            let handle = Handle::new(family, 0xfd);
            assert_eq!(handle.family(), Some(family));
            assert_eq!(handle.slot(), 0xfd);
        }
        assert_eq!(Handle(0x0800).family(), None);
        assert_eq!(Handle(0x0000).family(), None);
    }

    /// The resolver marks a handle it could not resolve by setting bit 12, and
    /// the handle **keeps its family** while carrying that mark.
    ///
    /// This is why the handle type has one home. A second copy that masked the
    /// whole high byte instead of the family nibble would report an invalidated
    /// actor handle as belonging to no family at all — and an objective's
    /// predicate would then ask the wrong question about it, or none.
    #[test]
    fn an_invalidated_handle_keeps_the_family_it_had() {
        let live = Handle::new(Family::Actor, 12);
        assert!(!live.is_invalid());
        let marked = Handle(live.0 | Handle::INVALID_FLAG);
        assert!(marked.is_invalid());
        assert_eq!(
            marked.family(),
            Some(Family::Actor),
            "the invalid marker must not hide the family"
        );
        assert_eq!(marked.slot(), 12);
    }

    /// Forty handles is a legacy limit and the registrar stops there. A refusal
    /// is counted, because an objective quietly bound to fewer targets than its
    /// author intended cannot be completed and looks like a bug elsewhere.
    #[test]
    fn an_objective_collects_forty_handles_and_counts_what_it_refused() {
        let mut bound = BoundTargets::new();
        for slot in 0..50u16 {
            let taken = bound.append(Handle(0x0400 | slot));
            assert_eq!(taken, slot < HANDLES_PER_OBJECTIVE as u16);
        }
        assert_eq!(bound.len(), HANDLES_PER_OBJECTIVE);
        assert_eq!(bound.refused, 10);
        // The first forty are kept, not the last.
        assert_eq!(bound.handles()[0], Handle(0x0400));
        assert_eq!(bound.handles()[39], Handle(0x0427));
    }

    /// The quantifier differs by kind, and each is the one that kind's **arm of
    /// the evaluator** performs. Getting one wrong makes an objective complete on
    /// the first target instead of the last, or never.
    #[test]
    fn each_kind_aggregates_the_way_its_arm_does() {
        assert_eq!(quantifier(kind::ALL_TARGETS_PASS), Some(Quantifier::All));
        assert_eq!(quantifier(kind::TARGET_STATUS), Some(Quantifier::All));
        assert_eq!(quantifier(kind::TARGETS_DISCOVERED), Some(Quantifier::All));
        assert_eq!(
            quantifier(kind::REACH_TARGET),
            Some(Quantifier::All),
            "the reach arm loops every bound handle; the `a` in its description              quantifies the observer, not the target"
        );
        assert_eq!(
            quantifier(kind::PROTECT_TARGETS),
            Some(Quantifier::NoneMayPass)
        );
        assert_eq!(
            quantifier(kind::LEAVE_AREA),
            Some(Quantifier::AllFail),
            "leaving the area is a success, not the absence of a violation"
        );
        // Bootstrap and control records bind nothing.
        assert_eq!(quantifier(kind::BOOTSTRAP), None);
        assert_eq!(quantifier(kind::CONTROL_GROUP_FAILS), None);
    }

    /// A destroy-all objective is not satisfied by its first target.
    #[test]
    fn an_all_kind_waits_for_every_target() {
        let bound = handles(3);
        let outcome = |passing: usize| {
            evaluate(kind::ALL_TARGETS_PASS, &bound, |handle| {
                (handle.slot() as usize) < passing
            })
        };
        assert_eq!(outcome(0), TargetOutcome::Pending);
        assert_eq!(outcome(2), TargetOutcome::Pending);
        assert_eq!(outcome(3), TargetOutcome::Satisfied);
    }

    /// A reach objective waits for **every** target it bound, not the first.
    ///
    /// No shipped reach objective binds more than one, so this is the assertion
    /// that keeps the corrected reading from drifting back on an edited mission.
    #[test]
    fn a_reach_kind_waits_for_every_target() {
        let bound = handles(3);
        assert_eq!(
            evaluate(kind::REACH_TARGET, &bound, |handle| handle.slot() == 2),
            TargetOutcome::Pending
        );
        assert_eq!(
            evaluate(kind::REACH_TARGET, &bound, |_| true),
            TargetOutcome::Satisfied
        );
    }

    /// Leave-area is satisfied when **no** bound target answers, and it never
    /// reports a violation. Being inside one is simply not yet done.
    #[test]
    fn a_leave_area_kind_succeeds_by_being_outside_all_of_them() {
        let bound = handles(3);
        assert_eq!(
            evaluate(kind::LEAVE_AREA, &bound, |_| false),
            TargetOutcome::Satisfied
        );
        assert_eq!(
            evaluate(kind::LEAVE_AREA, &bound, |handle| handle.slot() == 1),
            TargetOutcome::Pending,
            "one still inside, and not a violation"
        );
        assert_eq!(
            evaluate(kind::LEAVE_AREA, &bound, |_| true),
            TargetOutcome::Pending
        );
    }

    /// **Protect is the only kind whose per-target answer is bad news.** One
    /// target lost violates the objective; none lost leaves it running, and the
    /// mission kernel's deadline is what turns that into success.
    #[test]
    fn a_protect_kind_reports_a_violation_rather_than_a_success() {
        let bound = handles(3);
        assert_eq!(
            evaluate(kind::PROTECT_TARGETS, &bound, |handle| handle.slot() == 1),
            TargetOutcome::Violated
        );
        assert_eq!(
            evaluate(kind::PROTECT_TARGETS, &bound, |_| false),
            TargetOutcome::Pending,
            "surviving is not success here; the deadline decides that"
        );
        assert!(
            !matches!(
                evaluate(kind::LEAVE_AREA, &bound, |_| true),
                TargetOutcome::Violated
            ),
            "leave-area shares the shape in prose only"
        );
    }

    /// An objective that bound nothing stays pending. A vacuous `All` over an
    /// empty set is true and would complete it the instant it activated, which
    /// would turn a failed binding into a mission that appears to work.
    #[test]
    fn an_objective_with_no_bound_targets_does_not_complete_vacuously() {
        let empty = BoundTargets::new();
        for kind_mask in [
            kind::ALL_TARGETS_PASS,
            kind::TARGETS_DISCOVERED,
            kind::REACH_TARGET,
            kind::PROTECT_TARGETS,
        ] {
            assert_eq!(
                evaluate(kind_mask, &empty, |_| true),
                TargetOutcome::Pending,
                "kind {kind_mask:#x} completed on an empty binding"
            );
        }
    }

    /// The registrar widens the authored mask before matching. These are the
    /// specification's own illustrative pairs, pinned so the two sides of the
    /// rule cannot drift apart.
    #[test]
    fn the_mask_normalisation_reproduces_the_published_examples() {
        assert_eq!(normalize_kind_mask(0x0002), 0x0003);
        assert_eq!(normalize_kind_mask(0x0006), 0x0007);
        assert_eq!(normalize_kind_mask(0x0100), 0x0730);
        assert_eq!(normalize_kind_mask(0x0102), 0x0733);
        assert_eq!(normalize_kind_mask(0x2000), 0x2000);
        // Protect, discover and leave-area stay independent unless authored
        // alongside a family bit.
        assert_eq!(normalize_kind_mask(0x0004), 0x0004);
        assert_eq!(normalize_kind_mask(0x0008), 0x0008);
    }

    /// The match is a nonzero intersection of the **normalised** masks, not
    /// equality of the authored ones. A record authored `0x0002` registers as
    /// `0x0003`, so an objective authored `0x0001` must see it.
    #[test]
    fn compatibility_is_an_intersection_after_normalisation() {
        assert!(masks_are_compatible(0x0001, 0x0002));
        assert!(masks_are_compatible(0x0100, 0x0200));
        assert!(masks_are_compatible(0x2000, 0x2000));
        assert!(!masks_are_compatible(0x0004, 0x0008));
        assert!(!masks_are_compatible(0x2000, 0x0002));
        // Equality would reject the first two, which is 2,222 archive joins.
        assert_ne!(0x0001, 0x0002);
    }
}
