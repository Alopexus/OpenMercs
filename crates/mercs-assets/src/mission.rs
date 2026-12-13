//! Building a runtime mission from archive `MTBL` tables.
//!
//! The same boundary `chassis` protects: **archive decoding happens here, and
//! `mercs-sim` receives plain data.** The mission kernel never learns what an
//! `MTBL` record is.
//!
//! One table is one star. A mission is the set of tables a scene loads, and
//! stitching them together is a caller's job because which tables load is a
//! property of the scene rather than of any one table.

use mercs_formats::bwd;
use mercs_formats::mtbl::{
    self, DependencyMode as StoredMode, DependencyRelation, MissionObjective, MissionTable,
    ObjectiveRequirement, ObjectiveVisibility,
};
use mercs_formats::star;
use mercs_sim::forces::{Allegiance, GroupIdentity};
use mercs_sim::mission::{
    Dependency, DependencyMode, MissionSpec, ObjectiveSpec, Reference, Relation, Requirement,
    StarSpec,
};
use mercs_sim::targets::{BoundTargets, Family, Handle, masks_are_compatible};
use std::collections::BTreeMap;

/// Sentinel a record uses for an absent control target.
const NO_TARGET: i16 = -1;

/// What was not carried across, so a caller can report rather than guess.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct MissionReport {
    /// Records whose visibility byte was neither of the two known values.
    pub unknown_visibility: Vec<usize>,
    /// Records whose dependency mode byte was neither of the two known values.
    pub unknown_dependency_mode: Vec<usize>,
    /// Records whose requirement byte was none of the three known values.
    pub unknown_requirement: Vec<usize>,
    /// Dependency entries whose relation code was not recognised, and which
    /// were therefore dropped from the expression.
    pub unknown_relations: Vec<usize>,
    /// Control records that carry no target to act on.
    pub controls_without_a_target: Vec<usize>,
    /// Records whose target group or record is neither "none" nor a value a
    /// reference can hold, and whose target was therefore dropped.
    pub target_out_of_range: Vec<usize>,
}

impl MissionReport {
    #[must_use]
    pub fn is_clean(&self) -> bool {
        self.unknown_visibility.is_empty()
            && self.unknown_dependency_mode.is_empty()
            && self.unknown_requirement.is_empty()
            && self.unknown_relations.is_empty()
            && self.controls_without_a_target.is_empty()
            && self.target_out_of_range.is_empty()
    }
}

/// Convert one `MTBL` table into a star.
///
/// **Unknown enumerant values are reported and given the conservative reading
/// rather than refused.** A single unrecognised byte should not stop a mission
/// loading, but it must not vanish either: an unknown requirement that silently
/// became mandatory would change the mission's outcome.
pub fn star_from_mtbl(table: &MissionTable) -> (StarSpec, MissionReport) {
    let mut report = MissionReport::default();
    let objectives = table
        .records
        .iter()
        .enumerate()
        .map(|(index, record)| objective(index, record, &mut report))
        .collect();
    (
        StarSpec {
            group_index: table.group_index,
            deadline_seconds: table.group_deadline_seconds,
            objectives,
        },
        report,
    )
}

/// Convert several tables into one mission, merging their reports.
pub fn mission_from_tables(tables: &[MissionTable]) -> (MissionSpec, MissionReport) {
    let mut merged = MissionReport::default();
    let mut stars = Vec::with_capacity(tables.len());
    for table in tables {
        let (star, report) = star_from_mtbl(table);
        merged.unknown_visibility.extend(report.unknown_visibility);
        merged
            .unknown_dependency_mode
            .extend(report.unknown_dependency_mode);
        merged
            .unknown_requirement
            .extend(report.unknown_requirement);
        merged.unknown_relations.extend(report.unknown_relations);
        merged
            .controls_without_a_target
            .extend(report.controls_without_a_target);
        merged
            .target_out_of_range
            .extend(report.target_out_of_range);
        stars.push(star);
    }
    (MissionSpec { stars }, merged)
}

fn objective(index: usize, record: &MissionObjective, report: &mut MissionReport) -> ObjectiveSpec {
    let visible = match record.visibility {
        ObjectiveVisibility::Visible => true,
        ObjectiveVisibility::Hidden => false,
        ObjectiveVisibility::Unknown(_) => {
            report.unknown_visibility.push(index);
            false
        }
    };
    let dependency_mode = match record.dependency_mode {
        StoredMode::Any => DependencyMode::Any,
        StoredMode::All => DependencyMode::All,
        StoredMode::Unknown(_) => {
            report.unknown_dependency_mode.push(index);
            // `All` is the stricter reading: it activates no earlier than the
            // authored expression could have.
            DependencyMode::All
        }
    };
    let requirement = match record.requirement {
        ObjectiveRequirement::Mandatory => Requirement::Mandatory,
        ObjectiveRequirement::Optional => Requirement::Optional,
        ObjectiveRequirement::Neither => Requirement::Neither,
        ObjectiveRequirement::Unknown(_) => {
            report.unknown_requirement.push(index);
            // `Neither` keeps an unrecognised record out of the star result.
            // Guessing mandatory would let one unknown byte fail a mission.
            Requirement::Neither
        }
    };

    // Evaluation stops at the first unused entry, so the tail is dropped here
    // rather than carried and re-checked by the kernel every update.
    let mut dependencies = Vec::new();
    for entry in &record.dependencies {
        match entry.relation {
            DependencyRelation::Unused => break,
            DependencyRelation::Complete => Relation::Complete,
            DependencyRelation::Succeeded => Relation::Succeeded,
            DependencyRelation::Failed => Relation::Failed,
            DependencyRelation::Unknown(_) => {
                report.unknown_relations.push(index);
                continue;
            }
        };
        let relation = match entry.relation {
            DependencyRelation::Complete => Relation::Complete,
            DependencyRelation::Succeeded => Relation::Succeeded,
            DependencyRelation::Failed => Relation::Failed,
            _ => continue,
        };
        dependencies.push(Dependency {
            relation,
            reference: Reference {
                group: entry.group,
                record: entry.record,
            },
        });
    }

    // The fields are `i16` and a reference holds `u8`s. A value that does not
    // fit is reported and the target dropped: truncating would point the
    // control at some other objective (256 would become group 0).
    let control_target = if record.target_group != NO_TARGET && record.target_record != NO_TARGET {
        match (
            u8::try_from(record.target_group),
            u8::try_from(record.target_record),
        ) {
            (Ok(group), Ok(record)) => Some(Reference { group, record }),
            _ => {
                report.target_out_of_range.push(index);
                None
            }
        }
    } else {
        None
    };

    let spec = ObjectiveSpec {
        kind_mask: record.kind_mask,
        visible,
        dependency_mode,
        dependencies,
        deadline_seconds: record.deadline_seconds,
        requirement,
        control_target,
        // Carried verbatim, zero included: zero means *every available actor* to
        // the AI's assignment path, so substituting a count here would be
        // answering a question the record answers itself.
        actor_limit: record.actor_limit,
        assignment_mode: record.assignment_mode,
    };
    if spec.is_control() && spec.control_target.is_none() {
        report.controls_without_a_target.push(index);
    }
    spec
}

/// Parse one `MTBL` resource and convert it in one step.
pub fn star_from_bytes(bytes: &[u8]) -> Result<(StarSpec, MissionReport), mtbl::MissionTableError> {
    Ok(star_from_mtbl(&mtbl::parse(bytes)?))
}

/// One group's identity and the formation template it uses.
///
/// The formation name is carried as a string because it selects a **compiled**
/// template rather than authored data — the archive names it and the module
/// holds it, so there is nothing here to decode into.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GroupForce {
    pub identity: GroupIdentity,
    /// Case-insensitive; the loader compares it that way.
    pub formation: String,
}

/// What converting a `STAR` table dropped.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct ForceReport {
    /// Records whose allegiance code was none of the three known values.
    pub unknown_allegiance: Vec<usize>,
    /// Records whose team identity falls outside the camouflage table.
    pub team_out_of_range: Vec<usize>,
}

impl ForceReport {
    #[must_use]
    pub fn is_clean(&self) -> bool {
        self.unknown_allegiance.is_empty() && self.team_out_of_range.is_empty()
    }
}

/// Convert a `STAR` table into per-group identities.
///
/// **Record position is the runtime group index**, so the result is positional
/// and a dropped record would renumber every group after it. An unknown
/// allegiance is therefore reported and given `Neutral` — which the hostile
/// selector always rejects, so an unreadable group is left out of combat rather
/// than joining an arbitrary side.
#[must_use]
pub fn forces_from_star(table: &star::StarTable) -> (Vec<GroupForce>, ForceReport) {
    let mut report = ForceReport::default();
    let forces = table
        .records
        .iter()
        .enumerate()
        .map(|(index, record)| {
            let allegiance = match record.allegiance {
                star::StarAllegiance::PlayerAligned => Allegiance::PlayerAligned,
                star::StarAllegiance::Opposing => Allegiance::Opposing,
                star::StarAllegiance::Neutral => Allegiance::Neutral,
                star::StarAllegiance::Unknown(_) => {
                    report.unknown_allegiance.push(index);
                    Allegiance::Neutral
                }
            };
            let identity = GroupIdentity {
                // Truncating here is safe only because the range is checked
                // immediately below and reported; without that check a team
                // identity of 256 would silently become 0.
                team: record.team_identity as u8,
                allegiance,
            };
            if !identity.team_is_in_range() || record.team_identity > u8::MAX as u32 {
                report.team_out_of_range.push(index);
            }
            GroupForce {
                identity,
                formation: record.formation_name.clone(),
            }
        })
        .collect();
    (forces, report)
}

/// A key an objective binds world objects with, as authored in `MTBL` `+0x4A`.
///
/// Kept beside the star rather than inside it because it is an **archive**
/// concept: the simulation binds handles, not names. Positionally aligned with
/// the star's objectives.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ObjectiveKeys {
    pub keys: Vec<String>,
}

/// Whether a key can bind anything at all.
///
/// Empty and the literal `Null` are both authored and both mean *no binding*.
/// Treating `Null` as an ordinary key would send it looking for a resource of
/// that name, which is how a no-op becomes a failed lookup.
#[must_use]
pub fn key_binds(key: &str) -> bool {
    !key.is_empty() && !key.eq_ignore_ascii_case("Null")
}

/// Read the keys out of a table, positionally aligned with its objectives.
#[must_use]
pub fn keys_from_mtbl(table: &MissionTable) -> ObjectiveKeys {
    ObjectiveKeys {
        keys: table.records.iter().map(|r| r.key.clone()).collect(),
    }
}

/// One world object a key registered, before mission instantiation assigns it a
/// slot.
///
/// The **family** is knowable from the archive and the **slot is not** — it
/// depends on include and creation order. So this is what a parser may
/// legitimately produce, and turning it into a `mercs_sim::targets::Handle` is
/// the instantiating layer's job.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Registration {
    pub family: Family,
    /// Where in the resource the producing chunk sits, which is what orders
    /// registrations within one resource.
    pub chunk_offset: u64,
    /// The normalised kind mask the registrar matched with.
    pub normalized_kind_mask: u32,
}

/// Every registration a `BWD` resource produces, under the key it binds them
/// with.
///
/// A resource's registrations do **not** all share one key: after an `MTBL`
/// chunk is seen, the dispatcher switches the current key to the reserved `$`,
/// so records later in the same stream bind that instead of the resource name.
/// Collapsing the two would bind a resource's own post-table objects to its own
/// name and complete objectives that should never have seen them.
#[must_use]
pub fn registrations_from_bwd(bytes: &[u8], resource_name: &str) -> Vec<(String, Registration)> {
    let Ok(file) = bwd::parse(bytes) else {
        return Vec::new();
    };
    let Ok(records) = bwd::target_registrations(bytes, &file) else {
        return Vec::new();
    };
    records
        .into_iter()
        .map(|record| {
            let key = match record.key_source {
                bwd::TargetKeySource::EnclosingResource => resource_name.to_ascii_uppercase(),
                bwd::TargetKeySource::ReservedDollar => "$".to_string(),
            };
            let family = match record.family {
                bwd::TargetFamily::Navigation => Family::NavigationMarker,
                bwd::TargetFamily::Actor => Family::Actor,
                bwd::TargetFamily::StaticObject => Family::StaticWorldObject,
            };
            (
                key,
                Registration {
                    family,
                    chunk_offset: record.chunk_offset,
                    normalized_kind_mask: record.normalized_kind_mask,
                },
            )
        })
        .collect()
}

/// What binding one star's objectives produced.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BindingReport {
    /// Objectives whose key was empty or `Null`, so they bind nothing by
    /// design.
    pub unkeyed: Vec<usize>,
    /// Objectives whose key matched no resource in the supplied set.
    pub unresolved_keys: Vec<usize>,
    /// Objectives whose key resolved but where no registration's mask
    /// intersected the objective's.
    pub incompatible_masks: Vec<usize>,
    /// Registrations refused because the objective was already at its
    /// forty-handle limit.
    pub refused_handles: usize,
}

/// Bind a star's objectives to the registrations their keys name.
///
/// `registrations` maps an upper-cased key to everything registered under it.
/// The caller assembles it from the resources a mission loads, which is why it
/// is a parameter: which resources load is a property of the scene.
///
/// Matching is **case-insensitive on the key and a nonzero intersection on the
/// mask**, both of which are the registrar's own rules. The result is
/// positionally aligned with the star's objectives.
pub fn bind_star_targets(
    star: &StarSpec,
    keys: &ObjectiveKeys,
    registrations: &BTreeMap<String, Vec<Registration>>,
) -> (Vec<BoundTargets>, BindingReport) {
    let mut report = BindingReport::default();
    let mut bound = Vec::with_capacity(star.objectives.len());

    for (index, objective) in star.objectives.iter().enumerate() {
        let mut targets = BoundTargets::new();
        let key = keys.keys.get(index).map(String::as_str).unwrap_or_default();
        if !key_binds(key) {
            report.unkeyed.push(index);
            bound.push(targets);
            continue;
        }
        let Some(candidates) = registrations.get(&key.to_ascii_uppercase()) else {
            report.unresolved_keys.push(index);
            bound.push(targets);
            continue;
        };
        let mut compatible = 0usize;
        for registration in candidates {
            if !masks_are_compatible(objective.kind_mask, registration.normalized_kind_mask) {
                continue;
            }
            compatible += 1;
            // The slot is not knowable here. A placeholder keeps the family and
            // the count, which is what a pre-instantiation binding can honestly
            // carry; the instantiating layer replaces these once slots exist.
            if !targets.append(Handle::new(registration.family, 0)) {
                report.refused_handles += 1;
            }
        }
        if compatible == 0 {
            report.incompatible_masks.push(index);
        }
        bound.push(targets);
    }
    (bound, report)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Runs every row of a table whatever the rows before it did, and fails
    /// once, naming every row that failed (each failing row's own assertion
    /// message is printed above that line).
    fn run_rows(rows: &[(&str, fn())]) {
        let mut failed = Vec::new();
        for &(name, row) in rows {
            if std::panic::catch_unwind(row).is_err() {
                failed.push(name);
            }
        }
        assert!(failed.is_empty(), "rows failed: {failed:?}");
    }

    use mercs_formats::mtbl::ObjectiveDependency;
    use mercs_sim::mission::kind;

    fn record(kind_mask: u32) -> MissionObjective {
        MissionObjective {
            kind_mask,
            visibility: ObjectiveVisibility::Visible,
            unknown_05: 0,
            dependency_mode: StoredMode::All,
            unknown_07_09: [0; 3],
            dependencies: vec![
                ObjectiveDependency {
                    relation: DependencyRelation::Unused,
                    record: 0,
                    group: 0,
                    unknown_03: 0,
                };
                mtbl::DEPENDENCY_COUNT
            ],
            deadline_seconds: 0,
            result_kind: 0,
            requirement: ObjectiveRequirement::Mandatory,
            actor_limit: 0,
            assignment_mode: 0,
            success_metadata: -1,
            success_token: String::new(),
            failure_metadata: -1,
            failure_token: String::new(),
            key_metadata: -1,
            key: String::new(),
            target_group: NO_TARGET,
            target_record: NO_TARGET,
            description: String::new(),
        }
    }

    fn table(records: Vec<MissionObjective>) -> MissionTable {
        MissionTable {
            group_index: 3,
            group_deadline_seconds: 600,
            success_metadata: -1,
            success_token: String::new(),
            failure_metadata: -1,
            failure_token: String::new(),
            records,
        }
    }

    fn a_table_becomes_a_star_with_its_group_and_deadline() {
        let (star, report) = star_from_mtbl(&table(vec![record(kind::BOOTSTRAP)]));
        assert_eq!(star.group_index, 3);
        assert_eq!(star.deadline_seconds, 600);
        assert_eq!(star.objectives.len(), 1);
        assert!(report.is_clean());
    }

    /// Dependency evaluation stops at the first unused entry, so the tail must
    /// be dropped on the way in. Carrying it would make every record depend on
    /// record 0 of group 0.
    fn the_dependency_list_stops_at_the_first_unused_entry() {
        let mut source = record(kind::ALL_TARGETS_PASS);
        source.dependencies[0] = ObjectiveDependency {
            relation: DependencyRelation::Succeeded,
            record: 1,
            group: 2,
            unknown_03: 0,
        };
        source.dependencies[1] = ObjectiveDependency {
            relation: DependencyRelation::Unused,
            record: 0,
            group: 0,
            unknown_03: 0,
        };
        // Live again after the terminator, which must not be reached.
        source.dependencies[2] = ObjectiveDependency {
            relation: DependencyRelation::Failed,
            record: 5,
            group: 6,
            unknown_03: 0,
        };
        let (star, _) = star_from_mtbl(&table(vec![source]));
        assert_eq!(star.objectives[0].dependencies.len(), 1);
        assert_eq!(
            star.objectives[0].dependencies[0],
            Dependency {
                relation: Relation::Succeeded,
                reference: Reference {
                    group: 2,
                    record: 1
                }
            }
        );
    }

    /// An unknown requirement must not become mandatory. One unrecognised byte
    /// would otherwise be able to fail a mission.
    fn an_unknown_requirement_is_reported_and_kept_out_of_the_star_result() {
        let mut source = record(kind::ALL_TARGETS_PASS);
        source.requirement = ObjectiveRequirement::Unknown(9);
        let (star, report) = star_from_mtbl(&table(vec![source]));
        assert_eq!(star.objectives[0].requirement, Requirement::Neither);
        assert_eq!(report.unknown_requirement, vec![0]);
        assert!(!report.is_clean());
    }

    /// An unknown dependency mode takes the stricter reading, so a record
    /// cannot activate earlier than its authored expression allowed.
    fn an_unknown_dependency_mode_takes_the_stricter_reading() {
        let mut source = record(kind::ALL_TARGETS_PASS);
        source.dependency_mode = StoredMode::Unknown(7);
        let (star, report) = star_from_mtbl(&table(vec![source]));
        assert_eq!(star.objectives[0].dependency_mode, DependencyMode::All);
        assert_eq!(report.unknown_dependency_mode, vec![0]);
    }

    fn a_control_record_carries_the_target_it_acts_on() {
        let mut source = record(kind::CONTROL_OBJECTIVE_SUCCEEDS);
        source.target_group = 4;
        source.target_record = 2;
        let (star, report) = star_from_mtbl(&table(vec![source]));
        assert_eq!(
            star.objectives[0].control_target,
            Some(Reference {
                group: 4,
                record: 2
            })
        );
        assert!(report.is_clean());
    }

    /// A control record with the absent sentinel has nothing to act on, which
    /// is reported rather than turned into a reference to group zero.
    fn a_control_record_without_a_target_is_reported() {
        let (star, report) = star_from_mtbl(&table(vec![record(kind::CONTROL_GROUP_FAILS)]));
        assert_eq!(star.objectives[0].control_target, None);
        assert_eq!(report.controls_without_a_target, vec![0]);
    }

    /// A target that does not fit a reference is dropped and reported, not
    /// truncated into a reference to some other objective.
    fn a_target_that_does_not_fit_a_reference_is_reported() {
        let mut source = record(kind::CONTROL_OBJECTIVE_SUCCEEDS);
        source.target_group = 256;
        source.target_record = 2;
        let (star, report) = star_from_mtbl(&table(vec![source]));
        assert_eq!(star.objectives[0].control_target, None);
        assert_eq!(report.target_out_of_range, vec![0]);
    }

    /// A non-control record with no target is not a problem and must not be
    /// reported as one.
    fn an_ordinary_record_without_a_target_is_not_reported() {
        let (_, report) = star_from_mtbl(&table(vec![record(kind::ALL_TARGETS_PASS)]));
        assert!(report.is_clean());
    }

    fn several_tables_merge_into_one_mission_with_one_report() {
        let mut broken = record(kind::ALL_TARGETS_PASS);
        broken.requirement = ObjectiveRequirement::Unknown(9);
        let (mission, report) = mission_from_tables(&[
            table(vec![record(kind::BOOTSTRAP)]),
            MissionTable {
                group_index: 4,
                ..table(vec![broken])
            },
        ]);
        assert_eq!(mission.stars.len(), 2);
        assert_eq!(mission.stars[1].group_index, 4);
        assert_eq!(report.unknown_requirement, vec![0]);
    }

    /// **The tests' audit, 2026-12-09: 9 tests folded into one table** of
    /// independent rows (the facts of `star_from_mtbl` and `mission_from_tables` over a record). Every row runs whatever an earlier row did, and a
    /// failure names each failing row (its own assertion's message is printed
    /// above).
    #[test]
    fn mission_tables_become_stars_as_these_rows_say() {
        run_rows(&[
            (
                "a_table_becomes_a_star_with_its_group_and_deadline",
                a_table_becomes_a_star_with_its_group_and_deadline,
            ),
            (
                "the_dependency_list_stops_at_the_first_unused_entry",
                the_dependency_list_stops_at_the_first_unused_entry,
            ),
            (
                "an_unknown_requirement_is_reported_and_kept_out_of_the_star_result",
                an_unknown_requirement_is_reported_and_kept_out_of_the_star_result,
            ),
            (
                "an_unknown_dependency_mode_takes_the_stricter_reading",
                an_unknown_dependency_mode_takes_the_stricter_reading,
            ),
            (
                "a_control_record_carries_the_target_it_acts_on",
                a_control_record_carries_the_target_it_acts_on,
            ),
            (
                "a_control_record_without_a_target_is_reported",
                a_control_record_without_a_target_is_reported,
            ),
            (
                "a_target_that_does_not_fit_a_reference_is_reported",
                a_target_that_does_not_fit_a_reference_is_reported,
            ),
            (
                "an_ordinary_record_without_a_target_is_not_reported",
                an_ordinary_record_without_a_target_is_not_reported,
            ),
            (
                "several_tables_merge_into_one_mission_with_one_report",
                several_tables_merge_into_one_mission_with_one_report,
            ),
        ]);
    }
}
