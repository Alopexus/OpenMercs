//! **A record that asks its targets a question and bound none** (wave 5's
//! G13; the owner's stage 10 answers: Q8, "killing all three hostile mechs
//! on spa3scn1 isn't ending the mission", and Q15, "I destroyed the rebel
//! leader and all of the other hostiles but the mission wouldn't end" on
//! bet3scn1, both presets).
//!
//! **What both builds do.** The per-objective evaluator (16-bit
//! `0x1004154A`, 8-bit `0x1002F230`) opens its target flag at `1`
//! (16-bit `0x10041550`, 8-bit `0x1002F243`) and every arm that asks the
//! targets a question loops over the record's bound count, the byte at
//! `+0xEE`, clearing the flag on a target that does not pass (destroy,
//! 16-bit `0x100416C8`, 8-bit `0x1002F33D`; protect `0x10041727` /
//! `0x1002F388`; discover `0x100417AD` / `0x1002F3F0`; reach `0x100418FB` /
//! `0x1002F4D3`; leave `0x100419E9` / `0x1002F45D`). A count of zero runs no
//! loop, so the flag stays `1`: the second switch's default
//! (`0x10042164` / `0x1002F946`) writes status 5, **success on the record's
//! first evaluation**. The protect arm also opens its "every target
//! destroyed" flag at `1` (`0x10041557` / `0x1002F248`), and with nothing
//! bound that flag is what decides: status 6, **failure on the first
//! evaluation** (`0x10042158` / `0x1002F683`). The reach kind's sequencing
//! gate is ANDed in before the loop, so a gated record still waits for its
//! turn.
//!
//! **What this project did.** `targets::evaluate` kept an empty binding
//! pending (since 2026-08-16, "an objective that bound nothing has failed to
//! bind"), on the reading that shipped data reaches it only where a key
//! names a resource the archive does not hold. Shipped data does reach it:
//! spa3scn1's player's group authors "destroy" record 2 with a key nothing
//! in the scene registers, and record 7, which grants the shown objective
//! the end waits on, needs records 1 to 4 succeeded; bet3scn1's record 5
//! is the same, under record 10. Both builds complete those records at
//! once, so killing the scene's Mechs ends the mission; this project kept
//! them pending and the mission ran on (spa3 until its scripted nuke failed
//! it at four minutes).
//!
//! **The protect correction** (the owner, told mcc7's two optional protects
//! fail at the first second: "probably a safe bet that optional objectives
//! shouldn't be failing at tick 1"; both presets). A protect that guards
//! nothing has nothing to lose: under [`UnboundTargets::Corrected`] it is
//! asked as a protect whose targets all stand, so it waits for its deadline
//! and then succeeds (the protect's own settling), and with no deadline it
//! stays pending, as every protect without one does. Every other kind is
//! answered as both builds answer it. And where the scene does hold what
//! the record names under another key, [`REBINDS`] binds it there:
//! mcc7scn1's "Do not destroy POW Barracks" (group 0, records 3 and 15) is
//! keyed `mcc7are1`, which the 16-bit archive's scene never includes: it
//! places `mcc4are1`, the same camp, so the 16-bit build binds nothing. The
//! 8-bit build's own archive includes `mcc7are1` and binds both records to
//! the camp's three barracks, the statics it authors protect (`0x6`); they
//! stand at the same places in the 16-bit camp, and are bound there.
//!
//! [`UnboundTargets::Recovered`] answers an empty binding as both builds
//! do, protects failing (`MERCS_UNBOUND_TARGETS=recovered`);
//! [`UnboundTargets::Pending`] keeps it pending: every recording made before
//! `RULE` version 61 (a placeholder), and `MERCS_UNBOUND_TARGETS=pending`.

use std::collections::BTreeMap;

use crate::ai::TargetHandle;
use crate::mission::{Reference, TargetOutcome};
use crate::mission_runtime::MissionRuntime;

/// **How a record that bound no target is answered.**
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum UnboundTargets {
    /// Kept pending for good: this project before `RULE` version 61.
    Pending,
    /// As both builds: answered on its first evaluation, success for every
    /// kind but protect, which fails.
    Recovered,
    /// As both builds for every kind but protect, which is asked as a
    /// protect whose targets all stand; and [`REBINDS`] bound.
    #[default]
    Corrected,
}

impl UnboundTargets {
    /// The answer for a record of `kind_mask` with nothing bound, or `None`
    /// when the record is to be asked as before (a rule that keeps it
    /// pending, a protect under the correction, or a kind that asks its
    /// targets nothing).
    #[must_use]
    pub fn outcome(self, kind_mask: u32) -> Option<TargetOutcome> {
        if self == Self::Pending {
            return None;
        }
        let quantifier = crate::targets::quantifier(kind_mask)?;
        match quantifier {
            // Protect: the "every target destroyed" flag is still `1` in both
            // builds; the correction asks it as nothing lost.
            crate::targets::Quantifier::NoneMayPass => {
                (self == Self::Recovered).then_some(TargetOutcome::Violated)
            }
            // Destroy, discover, reach and leave: the target flag is `1`.
            _ => Some(TargetOutcome::Satisfied),
        }
    }
}

/// One record bound under another key than its own.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rebind {
    pub scene: &'static str,
    pub group: u8,
    pub record: u8,
    /// The record's kind, checked before it binds.
    pub kind_mask: u32,
    /// The key the scene registers what the record names under.
    pub key: &'static str,
    /// Where the targets stand, `(x, z)` in the scene's frame: only the
    /// registrations within a unit of one of these bind (empty: all).
    pub only_at: &'static [[f32; 2]],
    /// Whether a registration binds whatever its mask (G14's dom1 Leader,
    /// whose spawn authors the enemies' `0x6` where the record asks
    /// discovery, `0x8`), rather than by the registrar's own mask rule.
    pub any_mask: bool,
    /// Whether a record that bound something already is narrowed to the
    /// registrations [`Rebind::only_at`] names (G14's mcc4 barracks), rather
    /// than left alone as an empty record's rebinding leaves it.
    pub narrows: bool,
}

/// **mcc7's POW Barracks**: the three buildings the 8-bit build's own
/// archive authors as protect targets (kind `0x6`) in `mcc7are1` and
/// `mcc4are1` alike, where the rest of the camp is authored discoverable
/// (`0x8`). The 16-bit archive authors all 32 of the camp's buildings
/// protect, and its mcc4scn1 binds them all; these three stand in it at the
/// same places.
pub const MCC7_POW_BARRACKS: [[f32; 2]; 3] = [
    [60_160.0, -87_774.0],
    [38_933.0, -56_902.0],
    [51_150.0, -56_902.0],
];

/// **The records bound under another key**: mcc7scn1's group 0 records 3
/// and 15 (protect, "Do not destroy POW Barracks"), keyed `mcc7are1`, a
/// resource the 16-bit scene does not include (it places mcc4's copy of the
/// camp, `mcc4are1`; the 8-bit build's archive includes `mcc7are1`), bound
/// to the camp's three barracks ([`MCC7_POW_BARRACKS`]), as the 8-bit
/// archive binds them.
pub const REBINDS: [Rebind; 2] = [
    Rebind {
        scene: "mcc7scn1",
        group: 0,
        record: 3,
        kind_mask: crate::mission::kind::PROTECT_TARGETS,
        key: "MCC4ARE1",
        only_at: &MCC7_POW_BARRACKS,
        any_mask: false,
        narrows: false,
    },
    Rebind {
        scene: "mcc7scn1",
        group: 0,
        record: 15,
        kind_mask: crate::mission::kind::PROTECT_TARGETS,
        key: "MCC4ARE1",
        only_at: &MCC7_POW_BARRACKS,
        any_mask: false,
        narrows: false,
    },
];

/// **Whether [`CORRECTIONS`] bind** (wave 5's G14, both presets; the owner's
/// answers to G14's questions).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BindingCorrections {
    /// The tables' bindings as both builds make them
    /// (`MERCS_BINDING_CORRECTIONS=authored`).
    Authored,
    /// [`CORRECTIONS`] bound.
    #[default]
    Corrected,
}

/// **The bindings corrected at the owner's word** (G14), whatever the rule
/// for a record that bound nothing:
///
/// - **dom1scn1's group 0 record 18**, a hidden discover keyed `dom1ens6`,
///   the Leader (the Timber Wolf the same key's "Destroy Leader", record 9,
///   binds). The Leader's spawn record (`GPS`) authors the registration mask
///   `0x6`, as every enemy of dom1 does, in both builds' archives; the
///   registrar binds a record only where the two masks meet, so a discover
///   (`0x8`) binds nothing, both builds succeed it on its first evaluation
///   and play its success line, `gene023S`, as the mission opens. Bound to
///   the Leader whatever the mask ([`Rebind::any_mask`]), it succeeds when
///   the pilot inspects him (inspection identifies any actor in range).
///   The owner: "tie it to the leader."
/// - **mcc4scn1's group 0 records 3 and 15** ("Do not destroy POW
///   Barracks", 15 shown and mandatory, 3 its hidden twin), which the 16-bit
///   archive binds to all 32 of `mcc4are1`'s buildings (it authors them all
///   protect), so destroying any building of the camp fails mcc4. The 8-bit
///   archive authors three of them protect and binds the records to those
///   three, [`MCC7_POW_BARRACKS`]; narrowed to them ([`Rebind::narrows`]).
///   The owner: "It should be narrowed to the 3 barracks, yes."
pub const CORRECTIONS: [Rebind; 3] = [
    Rebind {
        scene: "dom1scn1",
        group: 0,
        record: 18,
        kind_mask: crate::mission::kind::TARGETS_DISCOVERED,
        key: "DOM1ENS6",
        // One registration under the key, the Leader's; an actor's start
        // moves with the spawn rules, so no place is named.
        only_at: &[],
        any_mask: true,
        narrows: false,
    },
    Rebind {
        scene: "mcc4scn1",
        group: 0,
        record: 3,
        kind_mask: crate::mission::kind::PROTECT_TARGETS,
        key: "MCC4ARE1",
        only_at: &MCC7_POW_BARRACKS,
        any_mask: false,
        narrows: true,
    },
    Rebind {
        scene: "mcc4scn1",
        group: 0,
        record: 15,
        kind_mask: crate::mission::kind::PROTECT_TARGETS,
        key: "MCC4ARE1",
        only_at: &MCC7_POW_BARRACKS,
        any_mask: false,
        narrows: true,
    },
];

/// **Bind [`CORRECTIONS`]' records of `scene` under `rule`**, as
/// [`rebind`] binds, a narrowing record keeping only the registrations its
/// places name. Returns every record bound.
pub fn correct(
    runtime: &mut MissionRuntime,
    scene: &str,
    registrations: &BTreeMap<String, Vec<(TargetHandle, u32)>>,
    rule: BindingCorrections,
) -> Vec<Reference> {
    if rule == BindingCorrections::Authored {
        return Vec::new();
    }
    bind_table(runtime, scene, registrations, &CORRECTIONS)
}

/// **Bind [`REBINDS`]' records of `scene` under the runtime's rule**
/// ([`UnboundTargets::Corrected`] alone), from the closure's registrations
/// by upper-cased key (`mercs_assets`' assembly report). A record that bound
/// something already, of another kind, or not in the table is left alone;
/// a handle joins only where its mask meets the record's kind, as the
/// registrar's own rule, up to the forty a record holds. Returns every
/// record bound.
pub fn rebind(
    runtime: &mut MissionRuntime,
    scene: &str,
    registrations: &BTreeMap<String, Vec<(TargetHandle, u32)>>,
) -> Vec<Reference> {
    if runtime.unbound_targets != UnboundTargets::Corrected {
        return Vec::new();
    }
    bind_table(runtime, scene, registrations, &REBINDS)
}

/// Bind every record of `table` that names `scene`.
fn bind_table(
    runtime: &mut MissionRuntime,
    scene: &str,
    registrations: &BTreeMap<String, Vec<(TargetHandle, u32)>>,
    table: &[Rebind],
) -> Vec<Reference> {
    let mut bound = Vec::new();
    for rebind in table.iter().filter(|r| r.scene.eq_ignore_ascii_case(scene)) {
        let Some(star) = runtime
            .mission
            .spec
            .stars
            .iter()
            .position(|s| s.group_index == i32::from(rebind.group))
        else {
            continue;
        };
        let record = usize::from(rebind.record);
        let Some(objective) = runtime.mission.spec.stars[star].objectives.get(record) else {
            continue;
        };
        if objective.kind_mask != rebind.kind_mask {
            continue;
        }
        let Some(targets) = runtime.bound.get_mut(star).and_then(|s| s.get_mut(record)) else {
            continue;
        };
        if !targets.is_empty() && !rebind.narrows {
            continue;
        }
        // A narrowing starts again from nothing; if no registration it names
        // stands in this scene, the record keeps what it had.
        let mut fresh = crate::targets::BoundTargets::new();
        for (handle, mask) in registrations.get(rebind.key).into_iter().flatten() {
            let placed = rebind.only_at.is_empty()
                || runtime.world.position(*handle).is_some_and(|p| {
                    rebind
                        .only_at
                        .iter()
                        .any(|[x, z]| (p.x - x).abs() <= 1.0 && (p.z - z).abs() <= 1.0)
                });
            let meets =
                rebind.any_mask || crate::targets::masks_are_compatible(rebind.kind_mask, *mask);
            if placed && meets && !fresh.append(*handle) {
                break;
            }
        }
        if !fresh.is_empty() {
            *targets = fresh;
            bound.push(Reference {
                group: rebind.group,
                record: rebind.record,
            });
        }
    }
    bound
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mission::kind;

    #[test]
    fn an_empty_binding_answers_as_both_builds_and_pending_keeps_it() {
        for kind_mask in [
            kind::TARGET_STATUS,
            kind::ALL_TARGETS_PASS,
            kind::TARGETS_DISCOVERED,
            kind::GROUP_DISCOVERY,
            kind::REACH_TARGET,
            kind::LEAVE_AREA,
        ] {
            for rule in [UnboundTargets::Recovered, UnboundTargets::Corrected] {
                assert_eq!(
                    rule.outcome(kind_mask),
                    Some(TargetOutcome::Satisfied),
                    "kind {kind_mask:#x} {rule:?}"
                );
            }
            assert_eq!(UnboundTargets::Pending.outcome(kind_mask), None);
        }
        assert_eq!(
            UnboundTargets::Recovered.outcome(kind::PROTECT_TARGETS),
            Some(TargetOutcome::Violated),
            "both builds fail a protect that guards nothing"
        );
        assert_eq!(
            UnboundTargets::Corrected.outcome(kind::PROTECT_TARGETS),
            None,
            "the correction asks it as a protect with nothing lost"
        );
        // A kind that asks its targets nothing is not this rule's.
        assert_eq!(UnboundTargets::Recovered.outcome(kind::BOOTSTRAP), None);
        assert_eq!(UnboundTargets::Corrected.outcome(0x400), None);
    }
}
