//! **A hidden objective shown when it fails** (wave 5's G14; the owner,
//! 2026-10-22, of mcc7scn1's "Do not destroy POW Barracks": "If it's
//! authored as a hidden objective we'll keep it hidden until failed."; both
//! presets).
//!
//! **What both builds do.** A record's visibility byte (`+0x74` of the
//! runtime record) is written by the loader from the serialized `'V'`
//! marker (16-bit `0x1003FF2E`) and afterwards only by the visibility
//! control's arm (16-bit `0x10041D0C`/`0x10041D38`) and its networked
//! twin (`0x100426D3`); nothing writes it when a record fails. Every
//! reader leaves a hidden record out: the result announcer (16-bit
//! `0x10040FBE`, 8-bit `0x1002EDB0`) posts an empty line for it (its test
//! of `+0x74` at `0x10041097` / `0x1002EE6F`) and plays its sound, if it
//! carries one; the in-flight objective list (16-bit `0x1006842B`, its test
//! at `0x100685A5`) skips it; the result writer (`0x100424DD`) leaves it out
//! of the debrief. So a hidden record that fails is never seen.
//!
//! **mcc7scn1's record 15** ("Do not destroy POW Barracks", group 0,
//! protect, optional) is authored hidden, nothing in mcc7's table shows it,
//! and its tokens are empty: under both builds a barracks destroyed fails
//! it unseen and unheard. [`HiddenFailures::Shown`], both presets' (a
//! correction), shows each record [`REVEALS`] names on the pass it fails,
//! so the objective list and the debrief carry it, failed; while it holds
//! it stays hidden, as authored. [`HiddenFailures::Authored`] keeps it
//! hidden, as both builds (`MERCS_HIDDEN_FAILURES=authored`). A lever and
//! no `RULE` byte: visibility reaches no checkpoint (nothing the
//! simulation steps reads it), so no recording moves.

use crate::mission::{MissionState, Reference, kind};

/// **Whether a record [`REVEALS`] names is shown when it fails.**
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum HiddenFailures {
    /// Hidden for good, as authored: both builds.
    Authored,
    /// Shown, failed, on the pass it fails; hidden while it holds.
    #[default]
    Shown,
}

/// One record shown when it fails: the scene, the group and record, and its
/// kind, so a table that does not match is left alone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Reveal {
    pub scene: &'static str,
    pub group: u8,
    pub record: u8,
    pub kind_mask: u32,
}

/// **The records shown when they fail**: mcc7scn1's "Do not destroy POW
/// Barracks" (group 0, record 15, a protect of the camp's three barracks
/// since G13's rebinding, `crate::unbound_targets::REBINDS`).
pub const REVEALS: [Reveal; 1] = [Reveal {
    scene: "mcc7scn1",
    group: 0,
    record: 15,
    kind_mask: kind::PROTECT_TARGETS,
}];

/// **Name [`REVEALS`]' records of `scene` to the mission under `rule`**,
/// returning every record named. A record already shown, of another kind
/// or not in the table is left alone.
pub fn apply(mission: &mut MissionState, scene: &str, rule: HiddenFailures) -> Vec<Reference> {
    let mut named = Vec::new();
    if rule == HiddenFailures::Authored {
        return named;
    }
    for reveal in REVEALS
        .iter()
        .filter(|r| r.scene.eq_ignore_ascii_case(scene))
    {
        let Some(star) = mission
            .spec
            .stars
            .iter()
            .position(|s| s.group_index == i32::from(reveal.group))
        else {
            continue;
        };
        let Some(objective) = mission.spec.stars[star]
            .objectives
            .get(usize::from(reveal.record))
        else {
            continue;
        };
        if objective.kind_mask != reveal.kind_mask || objective.visible {
            continue;
        }
        let reference = Reference {
            group: reveal.group,
            record: reveal.record,
        };
        if !mission.shown_on_failure.contains(&reference) {
            mission.shown_on_failure.push(reference);
        }
        named.push(reference);
    }
    named
}

/// **A review hook: the first static `group.record` binds destroyed**
/// (`MissionRuntime::destroy_static_for_review`), so a frame can show a
/// protect failing (`MERCS_SELFTEST_DESTROY_BOUND=0.15` on mcc7scn1). Returns the
/// scenery piece destroyed, `None` where the record binds no static that a
/// hit can destroy. Nothing in a flight calls it.
pub fn destroy_one_for_review(
    runtime: &mut crate::mission_runtime::MissionRuntime,
    group: i32,
    record: usize,
) -> Option<usize> {
    let star = runtime
        .mission
        .spec
        .stars
        .iter()
        .position(|s| s.group_index == group)?;
    let handles = runtime.bound.get(star)?.get(record)?.handles().to_vec();
    let piece = (0..runtime.scenery_statics.len()).find(|&index| {
        runtime.scenery_statics[index].is_some_and(|link| handles.contains(&link.handle))
    })?;
    runtime.destroy_static_for_review(piece).then_some(piece)
}

/// `MERCS_SELFTEST_DESTROY_BOUND`'s value, `group.record`.
#[must_use]
pub fn parse_reference(text: &str) -> Option<(i32, usize)> {
    let (group, record) = text.trim().split_once('.')?;
    Some((group.trim().parse().ok()?, record.trim().parse().ok()?))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mission::{
        Dependency, DependencyMode, MissionSpec, ObjectiveSpec, Relation, Requirement, StarSpec,
        Status, TargetOutcome,
    };

    fn record(kind_mask: u32, requirement: Requirement, visible: bool) -> ObjectiveSpec {
        ObjectiveSpec {
            kind_mask,
            visible,
            dependency_mode: DependencyMode::Any,
            dependencies: vec![Dependency {
                relation: Relation::Complete,
                reference: Reference {
                    group: 0,
                    record: 0,
                },
            }],
            deadline_seconds: -1,
            requirement,
            control_target: None,
            actor_limit: 0,
            assignment_mode: 0,
        }
    }

    /// mcc7's shape around record 15: a bootstrap, fourteen shown records,
    /// and the hidden optional protect at 15.
    fn mcc7_like() -> MissionState {
        let mut objectives = vec![ObjectiveSpec {
            dependencies: Vec::new(),
            ..record(kind::BOOTSTRAP, Requirement::Mandatory, false)
        }];
        for _ in 1..15 {
            objectives.push(record(kind::ALL_TARGETS_PASS, Requirement::Mandatory, true));
        }
        objectives.push(record(kind::PROTECT_TARGETS, Requirement::Optional, false));
        MissionState::new(
            MissionSpec {
                stars: vec![StarSpec {
                    group_index: 0,
                    deadline_seconds: -1,
                    objectives,
                }],
            },
            0,
        )
        .for_player_group(0)
    }

    /// Hidden while it holds under both rules; shown, failed, the pass a
    /// barracks falls under `Shown`, and never under `Authored`.
    #[test]
    fn the_barracks_record_is_hidden_until_it_fails() {
        for rule in [HiddenFailures::Authored, HiddenFailures::Shown] {
            let mut mission = mcc7_like();
            let named = apply(&mut mission, "MCC7SCN1", rule);
            assert_eq!(named.len(), usize::from(rule == HiddenFailures::Shown));
            for tick in 1..=3 {
                mission.update(tick * 181, |_, _| TargetOutcome::Pending);
            }
            assert_eq!(mission.objectives[0][15].status, Status::Active);
            assert!(
                !mission.objectives[0][15].visible,
                "{rule:?}: hidden while it holds"
            );
            mission.update(4 * 181, |_, record| {
                if record == 15 {
                    TargetOutcome::Violated
                } else {
                    TargetOutcome::Pending
                }
            });
            assert_eq!(mission.objectives[0][15].status, Status::Failed);
            assert_eq!(
                mission.objectives[0][15].visible,
                rule == HiddenFailures::Shown,
                "{rule:?}"
            );
            // Optional: the mission runs on.
            assert!(!mission.complete());
        }
    }

    /// Another scene, a shown record or another kind is left alone.
    #[test]
    fn the_reveal_is_mcc7_s_record_alone() {
        let mut other = mcc7_like();
        assert!(apply(&mut other, "mcc4scn1", HiddenFailures::Shown).is_empty());
        let mut shown = mcc7_like();
        shown.spec.stars[0].objectives[15].visible = true;
        assert!(apply(&mut shown, "mcc7scn1", HiddenFailures::Shown).is_empty());
        let mut changed = mcc7_like();
        changed.spec.stars[0].objectives[15].kind_mask = kind::TARGET_STATUS;
        assert!(apply(&mut changed, "mcc7scn1", HiddenFailures::Shown).is_empty());
        assert_eq!(HiddenFailures::default(), HiddenFailures::Shown);
    }
}
