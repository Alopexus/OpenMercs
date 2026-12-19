//! **A mission table's record the end no longer waits on** (wave 5's G12;
//! the owner's note on mcc1scn1 in stage 9: "If you don't complete the
//! optional objective of meeting with the rebel mech at nav alpha and then
//! proceed to complete the mission, it isn't ending upon completion of both
//! primary objectives", and in the session, "So classic needs the fix too.").
//!
//! **What both builds do.** The group loop (16-bit `0x100421E6`, 8-bit
//! `0x1002EA40`) aggregates a running group from its records' mandatory word
//! (`+0x75` of the runtime record, 16-bit `0x100422A9`, 8-bit `0x1002FB4C`):
//! the group succeeds only when **every** record whose word is set holds
//! status 5. The loader writes the word from the serialized requirement
//! byte (`MTBL` record `+0x2F`) as `== 'M'` (16-bit `0x1003FF49`, 8-bit
//! `0x1002E108`), apart from the visibility byte (`+0x2A == 'V'`, 16-bit
//! `0x1003FF13`, 8-bit `0x1002E0F5`), and nothing else in a single-player
//! game writes it (the 8-bit build's other writer, `0x1001748F`, is the
//! network replication handler). The mission ends on the pass the player's
//! group stops running (16-bit `0x100423EE`, 8-bit `0x1002FBE5`). So a
//! record authored mandatory and hidden holds the end until it succeeds,
//! whether or not the player was ever shown it.
//!
//! **mcc1scn1 authors exactly that.** Its player's group 0 holds "Rendezvous
//! with Rebel Mech at Nav Alpha" (record 4, a reach of `mcc1nav1`,
//! **optional and shown**) and "... at Nav Beta" (record 5, a reach of
//! `mcc1nav2`, **mandatory and hidden**); records 1 and 2 swap the two
//! records' visibility once any of 3 (a hidden reach of `mcc1gou1`), 4 or 5
//! completes. A player who never goes to Nav Alpha is never shown Nav Beta,
//! and after "See Rebel Command safely to Nav Delta" (10) and "Escape to Nav
//! Delta" (15) succeed, record 5 alone holds the end: the owner's flight of
//! stage 9 (`mcc1_ending`, the archive test, and his own flight traced by
//! `MERCS_MISSION_TRACE`). Both builds read the table the same way, so the
//! original does the same: **a correction in both presets** (his rule for
//! these bugs).
//!
//! [`ObjectiveRepairs::Corrected`] takes each record [`REPAIRS`] names as
//! optional: the end no longer waits on it, and everything else about it
//! (its activation, its predicate, its visibility, the records that depend
//! on it, its announcement) is the table's. [`ObjectiveRepairs::Authored`]
//! keeps the table as authored: every recording made before `RULE` version
//! 52 (a placeholder), and `MERCS_OBJECTIVE_REPAIRS=authored`.
//!
//! **A record that waits on other records** (wave 5's G15r; the owner of
//! gra3scn1, 2026-10-23: "if returning to the dropship at nav alpha without
//! destroying the two DC mechs doesn't successfully end the mission (with
//! an alternative outcome) that seems like either something we haven't
//! recovered properly, or an oversight on the developers part, in which
//! case we may need to author it anyway", then "Yes, fix the hole."): a
//! second kind of repair, beside [`REPAIRS`], under its own rule
//! ([`DependencyRepairs`], `RULE` version 68, a placeholder). [`REWIRES`]
//! names a record whose dependencies are taken otherwise, keyed to its
//! table, and the record whose success closes it again (a control appended
//! to the group, in the table's own vocabulary: an objective-fails control
//! written by the same arm as the authored ones). See [`REWIRES`] for gra3.

use crate::mission::{
    Dependency, DependencyMode, MissionState, ObjectiveSpec, ObjectiveState, Reference, Relation,
    Requirement, Status, kind,
};

/// **Whether the mission tables' repairs apply.**
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ObjectiveRepairs {
    /// The tables as authored: both builds, and this project before `RULE`
    /// version 52.
    Authored,
    /// Every record [`REPAIRS`] names is optional for the end.
    #[default]
    Corrected,
    /// [`Self::Corrected`], and every record [`CLOSERS`] names is closed by
    /// a control appended to its group (`RULE` version 144, Enhanced's
    /// column).
    Closed,
}

/// **A record nothing can succeed, closed** (`RULE` version 144; a tester
/// of gra5scn1: the mission "is broken and doesn't complete"). A protect
/// succeeds only when its deadline runs out, and both builds aggregate a
/// group as succeeded only when every mandatory record has (see the
/// module's head). A mandatory protect authored with no deadline, which no
/// control in the table marks successful, therefore holds the end for
/// ever once everything else is done: the original runs on as this one
/// does. The authors close such a protect themselves elsewhere, with a
/// control that marks it successful once the group's other work is done
/// (lut4scn1's record 6, bet2scn1's record 10); a closer is that control,
/// appended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Closer {
    pub scene: &'static str,
    pub group: u8,
    /// The record closed.
    pub record: u8,
    /// Its kind, checked before the closer is appended.
    pub kind_mask: u32,
    /// How many records the group carries as authored, checked: the
    /// appended control takes the next index.
    pub records: usize,
    /// What the appended control waits on.
    pub when: (DependencyMode, &'static [Dependency]),
}

/// **gra5scn1's protected building.** The player's group 0 authors three
/// mandatory records after its bootstrap: 1, identify static 0 (a
/// discovery, shown); 2, destroy group 1's three Mechs (shown); 3, protect
/// static 0 (hidden, no deadline). Record 4 fails record 2 when 3 fails,
/// and record 5 fails the group when 4 succeeds, so losing the building
/// loses the contract; but nothing marks record 3 successful, and with 1
/// and 2 done the flight runs on for ever (measured: 30,000 ticks past the
/// last kill, the star still running, in both presets). **The closer**
/// (Enhanced's): an objective-succeeds control on record 3, hidden and
/// optional, once records 1 and 2 have both succeeded. The building lost
/// before then fails the contract as authored.
pub const CLOSERS: [Closer; 1] = [Closer {
    scene: "gra5scn1",
    group: 0,
    record: 3,
    kind_mask: kind::PROTECT_TARGETS,
    records: 13,
    when: (DependencyMode::All, &[succeeded(0, 1), succeeded(0, 2)]),
}];

/// Append the closers [`CLOSERS`] names for `scene`, returning each record
/// closed. A record of another kind, not mandatory, with a deadline, or
/// already activated, or a group of another size, is left alone.
fn append_closers(mission: &mut MissionState, scene: &str) -> Vec<Reference> {
    let mut closed = Vec::new();
    for closer in CLOSERS
        .iter()
        .filter(|c| c.scene.eq_ignore_ascii_case(scene))
    {
        let Some(star) = mission
            .spec
            .stars
            .iter()
            .position(|s| s.group_index == i32::from(closer.group))
        else {
            continue;
        };
        let index = usize::from(closer.record);
        let objectives = &mission.spec.stars[star].objectives;
        let Some(objective) = objectives.get(index) else {
            continue;
        };
        if objectives.len() != closer.records
            || mission.objectives[star].len() != closer.records
            || objective.kind_mask != closer.kind_mask
            || objective.requirement != Requirement::Mandatory
            || objective.deadline_seconds > 0
            || mission.objectives[star][index].status != Status::Pending
        {
            continue;
        }
        let reference = Reference {
            group: closer.group,
            record: closer.record,
        };
        let (dependency_mode, when) = closer.when;
        mission.spec.stars[star].objectives.push(ObjectiveSpec {
            kind_mask: kind::CONTROL_OBJECTIVE_SUCCEEDS,
            visible: false,
            dependency_mode,
            dependencies: when.to_vec(),
            deadline_seconds: -1,
            requirement: Requirement::Optional,
            control_target: Some(reference),
            actor_limit: 0,
            assignment_mode: 0,
        });
        mission.objectives[star].push(ObjectiveState {
            status: Status::Pending,
            visible: false,
            activated_seconds: None,
            completed_seconds: None,
        });
        closed.push(reference);
    }
    closed
}

/// One repaired record: the scene, the group and record, and its key, so a
/// table that does not match is left alone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Repair {
    pub scene: &'static str,
    pub group: u8,
    pub record: u8,
    /// The record's kind, checked before the repair applies.
    pub kind_mask: u32,
}

/// **The records the end no longer waits on**: mcc1scn1's "Rendezvous with
/// Rebel Mech at Nav Beta", group 0's record 5, a reach shown only after
/// the optional meeting at Nav Alpha.
pub const REPAIRS: [Repair; 1] = [Repair {
    scene: "mcc1scn1",
    group: 0,
    record: 5,
    kind_mask: kind::REACH_TARGET,
}];

/// **Apply the repairs to `scene`'s mission under `rule`**, before its
/// first update, returning every record repaired: each [`REPAIRS`] row
/// made optional, and under [`ObjectiveRepairs::Closed`] each [`CLOSERS`]
/// row closed. A record already not mandatory, of another kind or not in
/// the table is left alone.
pub fn apply(mission: &mut MissionState, scene: &str, rule: ObjectiveRepairs) -> Vec<Reference> {
    let mut repaired = Vec::new();
    if rule == ObjectiveRepairs::Authored {
        return repaired;
    }
    if rule == ObjectiveRepairs::Closed {
        repaired.extend(append_closers(mission, scene));
    }
    for repair in REPAIRS
        .iter()
        .filter(|r| r.scene.eq_ignore_ascii_case(scene))
    {
        let Some(star) = mission
            .spec
            .stars
            .iter_mut()
            .find(|s| s.group_index == i32::from(repair.group))
        else {
            continue;
        };
        let Some(objective) = star.objectives.get_mut(usize::from(repair.record)) else {
            continue;
        };
        if objective.kind_mask != repair.kind_mask
            || objective.requirement != Requirement::Mandatory
        {
            continue;
        }
        objective.requirement = Requirement::Optional;
        repaired.push(Reference {
            group: repair.group,
            record: repair.record,
        });
    }
    repaired
}

/// **Whether the mission tables' dependency repairs apply** (G15r; `RULE`
/// version 68, a placeholder).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DependencyRepairs {
    /// The tables as authored: both builds, and this project before `RULE`
    /// version 68.
    Authored,
    /// Every record [`REWIRES`] names waits on its corrected dependencies,
    /// and is closed by its closer.
    #[default]
    Corrected,
}

/// One record whose dependencies are taken otherwise.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rewire {
    pub scene: &'static str,
    pub group: u8,
    pub record: u8,
    /// The record's kind, checked before the repair applies.
    pub kind_mask: u32,
    /// How many records the group carries as authored, checked: the
    /// appended closer takes the next index.
    pub records: usize,
    /// The dependencies as authored, checked: a table that differs is left
    /// alone.
    pub authored: (DependencyMode, &'static [Dependency]),
    /// The dependencies the record waits on instead.
    pub corrected: (DependencyMode, &'static [Dependency]),
    /// The record whose success **closes** the rewired one: an
    /// objective-fails control appended to the group, hidden and optional,
    /// fails it once this record succeeds (the arm both builds already carry:
    /// a record already over is left as it is).
    pub closed_by: Option<Reference>,
}

const fn succeeded(group: u8, record: u8) -> Dependency {
    Dependency {
        relation: Relation::Succeeded,
        reference: Reference { group, record },
    }
}

/// **gra3scn1's bribe taken at the DropShip.** Both builds read gra3's
/// table alike (byte-identical in both archives; ADR 0094): the player's
/// group 0 record 10, "Destroy Draconis Support", a reach of `gra3gou4`
/// (Nav Alpha's place and 100 m, the dust-off's), waits on records 8 and 9
/// (the Draconis Thug and Dragon destroyed), and record 11 fails the group
/// once it succeeds; but record 12 fails record 1 on the same two deaths and
/// ends the mission first, so the authors' "escape" never comes, and a
/// deserter (records 2, 3 and 4: near the hull, then back toward Nav Alpha,
/// the Dread Legion's offer, `gra3001S`) who reaches Nav Alpha with the
/// Draconis Mechs alive ends nothing: record 1, hidden by record 19, still
/// holds the end. The shell pays the bribe for any failed gra3 (`award_b`,
/// 4,000,000, twice `award_a`) and shows its debrief (`gra3dbff`).
///
/// **The correction** (the owner's, both presets): record 10 waits on
/// record 4 (the turn back) instead, so a deserter on Nav Alpha completes
/// it and record 11 fails the group on that pass: outcome code 3, the
/// bribe's debrief, award B and record 10's rate. Record 12 stays, so
/// destroying both Draconis Mechs ends it as before. **And record 1's
/// success closes record 10** (an appended record 20, "fail 10 once 1
/// succeeds"): a deserter who goes back and clears the ship has done his
/// contract, and Nav Alpha ends it a success as both builds do; without
/// the closer, record 10 (active since the turn) would succeed on Nav Alpha
/// beside record 5 and record 11 fail the group first.
pub const REWIRES: [Rewire; 1] = [Rewire {
    scene: "gra3scn1",
    group: 0,
    record: 10,
    kind_mask: kind::REACH_TARGET,
    records: 20,
    authored: (DependencyMode::All, &[succeeded(0, 8), succeeded(0, 9)]),
    corrected: (DependencyMode::Any, &[succeeded(0, 4)]),
    closed_by: Some(Reference {
        group: 0,
        record: 1,
    }),
}];

/// **Apply the dependency repairs to `scene`'s mission under `rule`**,
/// before its first update, returning every record touched: each rewired
/// record, and each closer appended after it. A record of another kind, a
/// group of another size, dependencies other than the authored ones, or a
/// record already activated are left alone.
pub fn apply_dependencies(
    mission: &mut MissionState,
    scene: &str,
    rule: DependencyRepairs,
) -> Vec<Reference> {
    let mut touched = Vec::new();
    if rule == DependencyRepairs::Authored {
        return touched;
    }
    for rewire in REWIRES
        .iter()
        .filter(|r| r.scene.eq_ignore_ascii_case(scene))
    {
        let Some(star) = mission
            .spec
            .stars
            .iter()
            .position(|s| s.group_index == i32::from(rewire.group))
        else {
            continue;
        };
        let index = usize::from(rewire.record);
        let objectives = &mission.spec.stars[star].objectives;
        let Some(objective) = objectives.get(index) else {
            continue;
        };
        let (mode, authored) = rewire.authored;
        if objectives.len() != rewire.records
            || mission.objectives[star].len() != rewire.records
            || objective.kind_mask != rewire.kind_mask
            || objective.dependency_mode != mode
            || objective.dependencies != authored
            || mission.objectives[star][index].status != Status::Pending
        {
            continue;
        }
        let (mode, corrected) = rewire.corrected;
        let objective = &mut mission.spec.stars[star].objectives[index];
        objective.dependency_mode = mode;
        objective.dependencies = corrected.to_vec();
        let reference = Reference {
            group: rewire.group,
            record: rewire.record,
        };
        touched.push(reference);
        let Some(closer) = rewire.closed_by else {
            continue;
        };
        let Ok(appended) = u8::try_from(rewire.records) else {
            continue;
        };
        mission.spec.stars[star].objectives.push(ObjectiveSpec {
            kind_mask: kind::CONTROL_OBJECTIVE_FAILS,
            visible: false,
            dependency_mode: DependencyMode::Any,
            dependencies: vec![Dependency {
                relation: Relation::Succeeded,
                reference: closer,
            }],
            deadline_seconds: -1,
            requirement: Requirement::Optional,
            control_target: Some(reference),
            actor_limit: 0,
            assignment_mode: 0,
        });
        mission.objectives[star].push(ObjectiveState {
            status: Status::Pending,
            visible: false,
            activated_seconds: None,
            completed_seconds: None,
        });
        touched.push(Reference {
            group: rewire.group,
            record: appended,
        });
    }
    touched
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mission::{MissionSpec, StarSpec, TargetOutcome};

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

    /// mcc1's shape: a bootstrap, two reach records the player must make
    /// (the primaries), and a hidden mandatory reach (Nav Beta) at record 5.
    fn mcc1_like() -> MissionState {
        let mut objectives = vec![
            ObjectiveSpec {
                dependencies: Vec::new(),
                ..record(kind::BOOTSTRAP, Requirement::Mandatory, false)
            },
            record(kind::REACH_TARGET, Requirement::Optional, false),
            record(kind::REACH_TARGET, Requirement::Optional, false),
            record(kind::REACH_TARGET, Requirement::Optional, false),
            record(kind::REACH_TARGET, Requirement::Optional, true),
            record(kind::REACH_TARGET, Requirement::Mandatory, false),
            record(kind::REACH_TARGET, Requirement::Mandatory, true),
        ];
        objectives.push(record(kind::REACH_TARGET, Requirement::Mandatory, true));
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

    /// Both primaries made, Nav Beta never: authored, the mission runs on;
    /// repaired, it is over and won.
    #[test]
    fn mcc1_ends_with_both_primaries_whether_or_not_nav_beta_was_made() {
        for (rule, ends) in [
            (ObjectiveRepairs::Authored, false),
            (ObjectiveRepairs::Corrected, true),
        ] {
            let mut mission = mcc1_like();
            let repaired = apply(&mut mission, "MCC1SCN1", rule);
            assert_eq!(repaired.len(), usize::from(ends), "{rule:?}");
            mission.update(181, |_, record| {
                if record >= 6 {
                    TargetOutcome::Satisfied
                } else {
                    TargetOutcome::Pending
                }
            });
            assert_eq!(mission.complete(), ends, "{rule:?}");
            if ends {
                assert_eq!(mission.outcome(), Some(Status::Succeeded));
            }
            // Record 5 is still evaluated and can still be made.
            assert_eq!(mission.objectives[0][5].status, Status::Active);
        }
    }

    /// The repair names one scene, one record and its kind: another scene,
    /// or a table whose record 5 is not a mandatory reach, is untouched.
    #[test]
    fn the_repair_is_mcc1_s_record_alone() {
        let mut other = mcc1_like();
        assert!(apply(&mut other, "sig3scn1", ObjectiveRepairs::Corrected).is_empty());
        let mut changed = mcc1_like();
        changed.spec.stars[0].objectives[5].kind_mask = kind::TARGET_STATUS;
        assert!(apply(&mut changed, "mcc1scn1", ObjectiveRepairs::Corrected).is_empty());
        assert_eq!(ObjectiveRepairs::default(), ObjectiveRepairs::Corrected);
    }

    /// gra3scn1's group 0 as both archives author it (ADR 0094's table):
    /// the records, kinds, requirements, dependencies and control targets.
    fn gra3_like() -> MissionState {
        let deps = |mode, list: &[(Relation, u8)]| -> (DependencyMode, Vec<Dependency>) {
            (
                mode,
                list.iter()
                    .map(|&(relation, record)| Dependency {
                        relation,
                        reference: Reference { group: 0, record },
                    })
                    .collect(),
            )
        };
        let (s, c) = (Relation::Succeeded, Relation::Complete);
        let any = DependencyMode::Any;
        let row = |kind_mask: u32,
                   requirement: Requirement,
                   visible: bool,
                   (dependency_mode, dependencies): (DependencyMode, Vec<Dependency>),
                   target: Option<u8>| ObjectiveSpec {
            kind_mask,
            visible,
            dependency_mode,
            dependencies,
            deadline_seconds: -1,
            requirement,
            control_target: target.map(|record| Reference { group: 0, record }),
            actor_limit: 0,
            assignment_mode: 0,
        };
        let (m, o) = (Requirement::Mandatory, Requirement::Optional);
        let objectives = vec![
            row(kind::BOOTSTRAP, m, false, deps(any, &[]), None),
            row(kind::ALL_TARGETS_PASS, m, true, deps(any, &[(c, 0)]), None),
            row(kind::REACH_TARGET, o, false, deps(any, &[(c, 0)]), None),
            row(kind::REACH_TARGET, o, false, deps(any, &[(s, 2)]), None),
            row(kind::REACH_TARGET, o, false, deps(any, &[(s, 3)]), None),
            row(
                kind::REACH_TARGET,
                m,
                true,
                deps(any, &[(s, 1), (s, 3), (s, 4)]),
                None,
            ),
            row(
                kind::CONTROL_OBJECTIVE_FAILS,
                o,
                false,
                deps(any, &[(s, 1)]),
                Some(3),
            ),
            row(
                kind::CONTROL_OBJECTIVE_FAILS,
                o,
                false,
                deps(any, &[(s, 1)]),
                Some(4),
            ),
            row(kind::ALL_TARGETS_PASS, o, false, deps(any, &[(c, 0)]), None),
            row(kind::ALL_TARGETS_PASS, o, false, deps(any, &[(c, 0)]), None),
            row(
                kind::REACH_TARGET,
                o,
                false,
                deps(DependencyMode::All, &[(s, 8), (s, 9)]),
                None,
            ),
            row(
                kind::CONTROL_GROUP_FAILS,
                o,
                false,
                deps(any, &[(s, 10)]),
                Some(0),
            ),
            row(
                kind::CONTROL_OBJECTIVE_FAILS,
                o,
                false,
                deps(DependencyMode::All, &[(s, 8), (s, 9)]),
                Some(1),
            ),
            row(kind::LEAVE_AREA, o, false, deps(any, &[(c, 0)]), None),
            row(kind::LEAVE_AREA, o, false, deps(any, &[(c, 13)]), None),
            row(kind::ALL_TARGETS_PASS, o, false, deps(any, &[(c, 0)]), None),
            row(
                kind::CONTROL_GROUP_FAILS,
                o,
                false,
                deps(any, &[(s, 14)]),
                Some(0),
            ),
            row(kind::REACH_TARGET, o, false, deps(any, &[(c, 0)]), None),
            row(
                kind::CONTROL_TOGGLE_VISIBILITY,
                o,
                false,
                deps(any, &[(s, 4)]),
                Some(10),
            ),
            row(
                kind::CONTROL_TOGGLE_VISIBILITY,
                o,
                false,
                deps(any, &[(s, 4)]),
                Some(1),
            ),
        ];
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

    /// One gra3 flight as a list of steps, each the target records the
    /// world satisfies on that pass (Nav Alpha satisfies 5 and 10 alike:
    /// `gra3nav1` and `gra3gou4` are one place and radius). Returns the
    /// mission's outcome and the records' statuses at the end.
    fn fly(rule: DependencyRepairs, steps: &[&[usize]]) -> (Option<Status>, Vec<Status>) {
        let mut mission = gra3_like();
        let touched = apply_dependencies(&mut mission, "GRA3SCN1", rule);
        assert_eq!(
            touched.len(),
            if rule == DependencyRepairs::Corrected {
                2
            } else {
                0
            }
        );
        for (pass, world) in steps.iter().enumerate() {
            mission.update(181 * (pass as i32 + 1), |_, record| {
                if world.contains(&record) {
                    TargetOutcome::Satisfied
                } else {
                    TargetOutcome::Pending
                }
            });
            if mission.complete() {
                break;
            }
        }
        let statuses = mission.objectives[0].iter().map(|o| o.status).collect();
        (mission.outcome(), statuses)
    }

    const TURN: [&[usize]; 3] = [&[2], &[3], &[4]];
    const ALPHA: &[usize] = &[3, 4, 5, 10];

    /// **The deserter on Nav Alpha**: authored, nothing ends (record 1
    /// holds it); corrected, record 10 succeeds and record 11 fails the
    /// group on that pass.
    #[test]
    fn a_deserter_on_nav_alpha_ends_the_mission_failed_once_corrected() {
        let steps = [TURN[0], TURN[1], TURN[2], ALPHA];
        let (outcome, records) = fly(DependencyRepairs::Authored, &steps);
        assert_eq!(outcome, None);
        assert_eq!(records[1], Status::Active, "record 1 holds the end");
        assert_eq!(records[5], Status::Succeeded);
        assert_eq!(records[10], Status::Pending);
        let (outcome, records) = fly(DependencyRepairs::Corrected, &steps);
        assert_eq!(outcome, Some(Status::Failed));
        assert_eq!(records[10], Status::Succeeded);
        assert_eq!(records[11], Status::Succeeded, "fails the group");
        assert_eq!(records[1], Status::Active, "record 1 itself never fails");
        assert_eq!(records[20], Status::Pending, "the closer never ran");
    }

    /// **The deserter who goes back and clears the ship, then Nav Alpha**:
    /// a success in both, the closer failing record 10 once corrected.
    #[test]
    fn a_deserter_who_clears_the_ship_still_wins() {
        let steps = [TURN[0], TURN[1], TURN[2], &[1], ALPHA];
        let (outcome, records) = fly(DependencyRepairs::Authored, &steps);
        assert_eq!(outcome, Some(Status::Succeeded));
        assert_eq!(records[10], Status::Pending);
        let (outcome, records) = fly(DependencyRepairs::Corrected, &steps);
        assert_eq!(outcome, Some(Status::Succeeded));
        assert_eq!(records[10], Status::Failed, "closed by the ship cleared");
        assert_eq!(records[11], Status::Pending);
        assert_eq!(records[20], Status::Succeeded);
    }

    /// **The deserter who destroys both Draconis Mechs, and the loyal
    /// pilot**: as authored under both rules.
    #[test]
    fn the_draconis_deaths_and_the_loyal_run_are_unmoved() {
        for rule in [DependencyRepairs::Authored, DependencyRepairs::Corrected] {
            let (outcome, records) = fly(rule, &[TURN[0], TURN[1], TURN[2], &[8, 9]]);
            assert_eq!(outcome, Some(Status::Failed), "{rule:?}");
            assert_eq!(records[12], Status::Succeeded, "{rule:?}");
            assert_eq!(records[1], Status::Failed, "{rule:?}");
            let (outcome, records) = fly(rule, &[TURN[0], &[1], ALPHA]);
            assert_eq!(outcome, Some(Status::Succeeded), "{rule:?}");
            assert_eq!(
                records[4],
                Status::Failed,
                "{rule:?}: record 7 closed the turn"
            );
            assert_ne!(records[10], Status::Succeeded, "{rule:?}");
        }
    }

    /// gra5scn1's group 0 as the archive authors it (the client's
    /// `gra5_ending_tests` prints it): the records, kinds, requirements,
    /// visibility, dependencies and control targets.
    fn gra5_like() -> MissionState {
        let (s, c, f) = (Relation::Succeeded, Relation::Complete, Relation::Failed);
        let row = |kind_mask: u32,
                   requirement: Requirement,
                   visible: bool,
                   dependency: Option<(Relation, u8)>,
                   target: Option<u8>| ObjectiveSpec {
            kind_mask,
            visible,
            dependency_mode: DependencyMode::Any,
            dependencies: dependency
                .map(|(relation, record)| Dependency {
                    relation,
                    reference: Reference { group: 0, record },
                })
                .into_iter()
                .collect(),
            deadline_seconds: -1,
            requirement,
            control_target: target.map(|record| Reference { group: 0, record }),
            actor_limit: 0,
            assignment_mode: 0,
        };
        let (m, o) = (Requirement::Mandatory, Requirement::Optional);
        let objectives = vec![
            row(kind::BOOTSTRAP, m, false, None, None),
            row(kind::TARGETS_DISCOVERED, m, true, Some((c, 0)), None),
            row(kind::ALL_TARGETS_PASS, m, true, Some((c, 0)), None),
            row(kind::PROTECT_TARGETS, m, false, Some((c, 0)), None),
            row(
                kind::CONTROL_OBJECTIVE_FAILS,
                o,
                false,
                Some((f, 3)),
                Some(2),
            ),
            row(kind::CONTROL_GROUP_FAILS, o, false, Some((s, 4)), Some(0)),
            row(kind::LEAVE_AREA, o, false, Some((c, 0)), None),
            row(kind::LEAVE_AREA, o, false, Some((c, 6)), None),
            row(kind::CONTROL_GROUP_FAILS, o, false, Some((c, 7)), Some(0)),
            row(kind::REACH_TARGET, o, false, Some((c, 0)), None),
            row(kind::ALL_TARGETS_PASS, o, false, Some((c, 0)), None),
            row(kind::CONTROL_GROUP_FAILS, o, false, Some((s, 10)), Some(0)),
            row(kind::REACH_TARGET, o, false, Some((c, 0)), None),
        ];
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

    /// One gra5 flight: each pass the records the world satisfies, and the
    /// records it violates (a protect's target destroyed). The outcome and
    /// the statuses after the last pass.
    fn fly_gra5(
        rule: ObjectiveRepairs,
        steps: &[(&[usize], &[usize])],
    ) -> (Option<Status>, Vec<Status>) {
        let mut mission = gra5_like();
        apply(&mut mission, "GRA5SCN1", rule);
        for (pass, (met, lost)) in steps.iter().enumerate() {
            mission.update(181 * (pass as i32 + 1), |_, record| {
                if lost.contains(&record) {
                    TargetOutcome::Violated
                } else if met.contains(&record) {
                    TargetOutcome::Satisfied
                } else {
                    TargetOutcome::Pending
                }
            });
            if mission.complete() {
                break;
            }
        }
        let statuses = mission.objectives[0].iter().map(|o| o.status).collect();
        (mission.outcome(), statuses)
    }

    /// **gra5's building identified and the three Mechs destroyed**: as
    /// authored and as corrected by the repairs before, the protect holds
    /// the end for ever; closed, the mission is won on the pass the second
    /// of the two succeeds, the protect marked successful.
    #[test]
    fn gra5_ends_won_once_its_protect_is_closed() {
        let mut steps: Vec<(&[usize], &[usize])> = vec![(&[1], &[]), (&[1, 2], &[])];
        steps.extend(std::iter::repeat_n((&[1usize, 2][..], &[][..]), 600));
        for rule in [ObjectiveRepairs::Authored, ObjectiveRepairs::Corrected] {
            let (outcome, records) = fly_gra5(rule, &steps);
            assert_eq!(outcome, None, "{rule:?}: the protect holds the end");
            assert_eq!(records[1], Status::Succeeded, "{rule:?}");
            assert_eq!(records[2], Status::Succeeded, "{rule:?}");
            assert_eq!(records[3], Status::Active, "{rule:?}");
            assert_eq!(records.len(), 13, "{rule:?}: nothing appended");
        }
        let (outcome, records) = fly_gra5(ObjectiveRepairs::Closed, &steps);
        assert_eq!(outcome, Some(Status::Succeeded));
        assert_eq!(records[3], Status::Succeeded, "closed");
        assert_eq!(records[13], Status::Succeeded, "the closer");
        // Either order: the Mechs first, then the building identified.
        let (outcome, _) = fly_gra5(ObjectiveRepairs::Closed, &[(&[2], &[]), (&[2, 1], &[])]);
        assert_eq!(outcome, Some(Status::Succeeded));
        // One of the two alone ends nothing.
        let alone: (&[usize], &[usize]) = (&[2], &[]);
        let (outcome, records) = fly_gra5(ObjectiveRepairs::Closed, &[alone; 20]);
        assert_eq!(outcome, None);
        assert_eq!(records[13], Status::Pending);
    }

    /// **The building lost** before the work is done fails the contract
    /// under every rule, as authored: record 4 fails record 2 and record 5
    /// the group on that pass; the closer never runs.
    #[test]
    fn gra5_is_lost_with_its_building_under_every_rule() {
        for rule in [
            ObjectiveRepairs::Authored,
            ObjectiveRepairs::Corrected,
            ObjectiveRepairs::Closed,
        ] {
            let (outcome, records) = fly_gra5(rule, &[(&[1], &[]), (&[1], &[3])]);
            assert_eq!(outcome, Some(Status::Failed), "{rule:?}");
            assert_eq!(records[2], Status::Failed, "{rule:?}");
            assert_eq!(records[3], Status::Failed, "{rule:?}");
            assert_eq!(records[5], Status::Succeeded, "{rule:?}");
            if rule == ObjectiveRepairs::Closed {
                assert_eq!(records[13], Status::Pending);
            }
            // And the building destroyed after the Mechs, before the
            // identification: still lost.
            let (outcome, _) = fly_gra5(rule, &[(&[2], &[]), (&[2], &[3])]);
            assert_eq!(outcome, Some(Status::Failed), "{rule:?}");
        }
    }

    /// The closer names gra5's table alone: another scene, a record 3 of
    /// another kind or with a deadline, or a group of another size is
    /// untouched; applied once only.
    #[test]
    fn the_closer_is_gra5_s_record_alone() {
        let mut other = gra5_like();
        assert!(apply(&mut other, "gra4scn1", ObjectiveRepairs::Closed).is_empty());
        let mut timed = gra5_like();
        timed.spec.stars[0].objectives[3].deadline_seconds = 300;
        assert!(apply(&mut timed, "gra5scn1", ObjectiveRepairs::Closed).is_empty());
        let mut changed = gra5_like();
        changed.spec.stars[0].objectives[3].kind_mask = kind::ALL_TARGETS_PASS;
        assert!(apply(&mut changed, "gra5scn1", ObjectiveRepairs::Closed).is_empty());
        let mut applied = gra5_like();
        assert_eq!(
            apply(&mut applied, "gra5scn1", ObjectiveRepairs::Closed),
            [Reference {
                group: 0,
                record: 3
            }]
        );
        assert_eq!(applied.spec.stars[0].objectives.len(), 14);
        assert!(apply(&mut applied, "gra5scn1", ObjectiveRepairs::Closed).is_empty());
        // mcc1's repair is still made under the closed rule.
        let mut mcc1 = mcc1_like();
        assert_eq!(
            apply(&mut mcc1, "mcc1scn1", ObjectiveRepairs::Closed).len(),
            1
        );
    }

    /// The row names gra3's table alone: another scene, a table whose record
    /// 10 waits on something else, or a group of another size is untouched.
    #[test]
    fn the_rewire_is_gra3_s_record_alone() {
        let mut other = gra3_like();
        assert!(
            apply_dependencies(&mut other, "gra4scn1", DependencyRepairs::Corrected).is_empty()
        );
        let mut changed = gra3_like();
        changed.spec.stars[0].objectives[10].dependencies.pop();
        assert!(
            apply_dependencies(&mut changed, "gra3scn1", DependencyRepairs::Corrected).is_empty()
        );
        let mut longer = gra3_like();
        let extra = longer.spec.stars[0].objectives[2].clone();
        longer.spec.stars[0].objectives.push(extra);
        assert!(
            apply_dependencies(&mut longer, "gra3scn1", DependencyRepairs::Corrected).is_empty()
        );
        let mut applied = gra3_like();
        let touched = apply_dependencies(&mut applied, "gra3scn1", DependencyRepairs::Corrected);
        assert_eq!(
            touched,
            [
                Reference {
                    group: 0,
                    record: 10
                },
                Reference {
                    group: 0,
                    record: 20
                }
            ]
        );
        // Applied once: a second call finds the group grown and leaves it.
        assert!(
            apply_dependencies(&mut applied, "gra3scn1", DependencyRepairs::Corrected).is_empty()
        );
        assert_eq!(DependencyRepairs::default(), DependencyRepairs::Corrected);
    }
}
