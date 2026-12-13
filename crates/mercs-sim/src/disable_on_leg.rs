//! **Under Enhanced, a disable objective is granted the moment its target
//! loses a leg** (wave 5, A8; the owner, 2026-10-16: "let's add an enhanced
//! rule to grant it as soon as the rogue loses a leg").
//!
//! **What the original does.** rog1scn1's "Disable Rogue Mech" (group 0
//! record 6) asks nothing of the world. It is a reach record whose
//! dependency expression names only itself, so it never activates; it is a
//! placeholder that controls resolve. Five `0x100000` controls (records 15
//! to 19) mark it succeeded, each on `failed(1, k)`, one of the rogue's five
//! waypoint legs having **run out of time** (the strict expiry, status 6;
//! the dependency test `0x100413BF` reads relation 3 as status 6); a
//! `0x80000` control (record 9) marks it failed on `complete(0, 1)`, the
//! destroy record bound to the rogue. So a legged rogue stops (its drive
//! multiplier `+0xDE4` is written `0.0`) and the objective is granted only
//! when the leg it was walking runs out, 90 to 120 s after that leg began;
//! nothing happens when the leg comes off. This project's evaluator
//! ([`crate::mission`]) follows that rule in every part that decides it,
//! and it stays
//! the rule under Classic: [`DisableOnLeg::Deadline`].
//!
//! **The rule, [`DisableOnLeg::LegLost`]**: before each mission pass, a
//! disable objective of exactly that shape ([`disable_objectives`]) whose
//! target is alive and has lost a leg is marked succeeded at once, with the
//! control arm's own guard (a record already succeeded or failed is left
//! alone) and its own stamp (the completion second). It sits above the
//! recovered evaluator, which is untouched: the pass that follows sees the
//! record succeeded exactly as if one of its controls had applied, so what
//! the mission does next is the original's. The controls that would have
//! granted it later find it resolved and stay running, as the original's
//! guard leaves a control whose target beat it; the failure control
//! likewise; and the rogue's later destruction still **fails the mission**
//! through record 3, whose group-fail arm overwrites a resolved group.
//!
//! **"Lost a leg" is the leg section's destruction that stuck**: the
//! section handler's mark ([`crate::mech::MechState::destroyed_marks`]) on
//! a leg, left set only by the leg arm's loss branch, the same step that
//! throws the leg, writes the drive multiplier `0.0` and seeds the topple.
//! A leg the handler holds (the module's one point on a draw below 95, or
//! this project's two-stage hold at half its structure, both at drive
//! `0.2`) clears the mark and **does not count**: the leg is still on and
//! the rogue still walks, slowly. Whether the hold should count is a
//! question for the owner.
//!
//! RULE version 28 (a placeholder), `Rules::disable_on_leg`, the lever
//! `MERCS_DISABLE_ON_LEG=deadline` for the original's rule.

use crate::ai::TargetFamily;
use crate::damage::BodyLocation;
use crate::mech::{MechState, SECTION_COUNT};
use crate::mission::{
    Dependency, MissionSpec, MissionState, ObjectiveSpec, Reference, Relation, Status, kind,
};
use crate::mission_runtime::MissionRuntime;

/// When a disable objective is granted.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DisableOnLeg {
    /// The original's, and Classic's: only through its controls, when the
    /// living target misses one of its waypoint legs' deadlines. Every
    /// recording made before `RULE` version 28.
    #[default]
    Deadline,
    /// Enhanced's: also the moment the living target loses a leg.
    LegLost,
}

/// **One disable objective**, the shape rog1scn1's record 6 has: a
/// placeholder that only controls resolve, granted by the target group's
/// failed waypoint legs and failed by the target's destruction.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DisableObjective {
    /// The placeholder record the controls resolve.
    pub disable: Reference,
    /// The group whose waypoint legs' failures grant it: the target's.
    pub route_group: u8,
    /// The `0x100000` controls that grant it, each on `failed(route_group, k)`.
    pub granted_by: Vec<Reference>,
    /// The route's legs those controls wait on: reach records with a
    /// deadline.
    pub legs: Vec<Reference>,
    /// The `0x80000` controls that fail it, each on a destroy record.
    pub failed_by: Vec<Reference>,
    /// The destroy records those controls wait on; their bound actors are
    /// the target.
    pub destroy: Vec<Reference>,
}

/// Where a reference sits in a specification: the star's index and the
/// record's, if both resolve.
#[must_use]
pub fn locate(spec: &MissionSpec, reference: Reference) -> Option<(usize, usize)> {
    let star = spec
        .stars
        .iter()
        .position(|s| s.group_index == i32::from(reference.group))?;
    let record = usize::from(reference.record);
    (record < spec.stars[star].objectives.len()).then_some((star, record))
}

fn record(spec: &MissionSpec, reference: Reference) -> Option<&ObjectiveSpec> {
    let (star, index) = locate(spec, reference)?;
    spec.stars[star].objectives.get(index)
}

/// Whether a record is a placeholder: no bootstrap bit, not a control, and a
/// dependency expression that names only the record itself, so it can never
/// activate on its own.
#[must_use]
pub fn is_placeholder(spec: &ObjectiveSpec, own: Reference) -> bool {
    spec.kind_mask & kind::BOOTSTRAP == 0
        && !spec.is_control()
        && !spec.dependencies.is_empty()
        && spec.dependencies.iter().all(|d| d.reference == own)
}

/// Whether a record is a waypoint leg: a reach record with a deadline, the
/// kind a `failed(group, k)` dependency waits on to run out.
fn is_leg(spec: &ObjectiveSpec) -> bool {
    spec.kind_mask & kind::REACH_TARGET != 0 && !spec.is_control() && spec.deadline_seconds > 0
}

/// Whether a record is a destroy record (kind `0x1` or `0x2`).
fn is_destroy(spec: &ObjectiveSpec) -> bool {
    spec.kind_mask & (kind::TARGET_STATUS | kind::ALL_TARGETS_PASS) != 0 && !spec.is_control()
}

/// Every control of the mission whose target is `target` and whose kind is
/// exactly `mask`.
fn controls_of(
    spec: &MissionSpec,
    target: Reference,
    mask: u32,
) -> Vec<(Reference, &ObjectiveSpec)> {
    let mut found = Vec::new();
    for star in &spec.stars {
        for (index, objective) in star.objectives.iter().enumerate() {
            if objective.kind_mask == mask && objective.control_target == Some(target) {
                let Ok(group) = u8::try_from(star.group_index) else {
                    continue;
                };
                let Ok(record) = u8::try_from(index) else {
                    continue;
                };
                found.push((Reference { group, record }, objective));
            }
        }
    }
    found
}

/// **Every disable objective of a mission, matched exactly**:
///
/// 1. a placeholder record ([`is_placeholder`]);
/// 2. granted by at least one `0x100000` control and by no other control
///    of that kind, each depending only on `failed(g, k)` of one other
///    group `g`, every `(g, k)` a waypoint leg (a reach record with a
///    deadline);
/// 3. failed by at least one `0x80000` control, each depending only on the
///    completion or success of destroy records of its own group.
///
/// Whether the destroy records' bound actors are the route group's is the
/// world's to say: [`targets`] takes only those, and the census in
/// `mercs-app`'s `disable_on_leg` tests asserts it for every shipped match.
#[must_use]
pub fn disable_objectives(spec: &MissionSpec) -> Vec<DisableObjective> {
    let mut found = Vec::new();
    for star in &spec.stars {
        let Ok(group) = u8::try_from(star.group_index) else {
            continue;
        };
        for (index, objective) in star.objectives.iter().enumerate() {
            let Ok(record) = u8::try_from(index) else {
                continue;
            };
            let own = Reference { group, record };
            if let Some(shape) = shape_of(spec, own, objective) {
                found.push(shape);
            }
        }
    }
    found
}

fn shape_of(
    spec: &MissionSpec,
    own: Reference,
    objective: &ObjectiveSpec,
) -> Option<DisableObjective> {
    if !is_placeholder(objective, own) {
        return None;
    }
    let grants = controls_of(spec, own, kind::CONTROL_OBJECTIVE_SUCCEEDS);
    let fails = controls_of(spec, own, kind::CONTROL_OBJECTIVE_FAILS);
    if grants.is_empty() || fails.is_empty() {
        return None;
    }
    let mut route_group = None;
    let mut legs = Vec::new();
    for (_, control) in &grants {
        if control.dependencies.is_empty() {
            return None;
        }
        for Dependency {
            relation,
            reference,
        } in &control.dependencies
        {
            if *relation != Relation::Failed || reference.group == own.group {
                return None;
            }
            if *route_group.get_or_insert(reference.group) != reference.group {
                return None;
            }
            if !record(spec, *reference).is_some_and(is_leg) {
                return None;
            }
            if !legs.contains(reference) {
                legs.push(*reference);
            }
        }
    }
    let mut destroy = Vec::new();
    for (source, control) in &fails {
        if control.dependencies.is_empty() {
            return None;
        }
        for Dependency {
            relation,
            reference,
        } in &control.dependencies
        {
            if *relation == Relation::Failed || reference.group != source.group {
                return None;
            }
            if !record(spec, *reference).is_some_and(is_destroy) {
                return None;
            }
            if !destroy.contains(reference) {
                destroy.push(*reference);
            }
        }
    }
    Some(DisableObjective {
        disable: own,
        route_group: route_group?,
        granted_by: grants.iter().map(|(r, _)| *r).collect(),
        legs,
        failed_by: fails.iter().map(|(r, _)| *r).collect(),
        destroy,
    })
}

/// **Whether a Mech has lost a leg and lives**: a leg section's destruction
/// that stuck (its handler's mark still set, which only the leg arm's loss
/// branch leaves), and no full-unit destruction. A held leg (drive `0.2`)
/// is not lost.
#[must_use]
pub fn lost_a_leg(mech: &MechState) -> bool {
    leg_lost(mech.destroyed, &mech.destroyed_marks)
}

/// [`lost_a_leg`] over the Mech's death mark and its sections' handler
/// marks.
fn leg_lost(destroyed: bool, marks: &[bool; SECTION_COUNT]) -> bool {
    let left = BodyLocation::LeftLeg as usize;
    let right = BodyLocation::RightLeg as usize;
    !destroyed && (marks[left] || marks[right])
}

/// **Grant a disable objective**, as its `0x100000` control would: succeeded
/// at `now`, unless it has already succeeded or failed, which the control
/// arm's guard leaves alone. Whether it applied.
pub fn grant(state: &mut MissionState, disable: Reference, now: i32) -> bool {
    let Some((star, index)) = locate(&state.spec, disable) else {
        return false;
    };
    let objective = &mut state.objectives[star][index];
    if objective.status.is_terminal() {
        return false;
    }
    objective.status = Status::Succeeded;
    objective.completed_seconds = Some(now);
    true
}

/// **The target's actors**: the AI actors a disable objective's destroy
/// records bind that fly in its route group, by index into
/// [`MissionRuntime::ai`]. rog1scn1's is the one rogue Thug.
#[must_use]
pub fn targets(runtime: &MissionRuntime, shape: &DisableObjective) -> Vec<usize> {
    let mut found = Vec::new();
    for destroy in &shape.destroy {
        let Some((star, index)) = locate(&runtime.mission.spec, *destroy) else {
            continue;
        };
        let Some(bound) = runtime.bound.get(star).and_then(|s| s.get(index)) else {
            continue;
        };
        for handle in bound.handles() {
            if handle.family() != Some(TargetFamily::Actor) {
                continue;
            }
            let actor = runtime.ai.iter().position(|ai| {
                ai.group == shape.route_group
                    && runtime
                        .actor_handles
                        .get(ai.actor_index)
                        .copied()
                        .flatten()
                        .is_some_and(|own| {
                            own.family() == Some(TargetFamily::Actor) && own.slot() == handle.slot()
                        })
            });
            if let Some(actor) = actor
                && !found.contains(&actor)
            {
                found.push(actor);
            }
        }
    }
    found
}

/// Whether an actor is alive by the world's word too: no destruction bit
/// ([`crate::objectives::DESTRUCTION_MASK`], what the destroy record asks).
fn alive_in_the_world(runtime: &MissionRuntime, actor: usize) -> bool {
    let Some(handle) = runtime
        .ai
        .get(actor)
        .and_then(|ai| runtime.actor_handles.get(ai.actor_index).copied().flatten())
    else {
        return true;
    };
    !runtime
        .world
        .flags(handle)
        .is_some_and(crate::objectives::is_destroyed)
}

impl MissionRuntime {
    /// **The rule, before the mission pass** ([`DisableOnLeg::LegLost`]):
    /// every disable objective whose target is alive and has lost a leg is
    /// granted at this tick's mission second. What was granted, for the
    /// pass's completion list (its announcement plays as a control's would).
    /// Under [`DisableOnLeg::Deadline`] nothing, and nothing is read.
    pub(crate) fn grant_disables_on_leg(&mut self) -> Vec<Reference> {
        if self.disable_on_leg != DisableOnLeg::LegLost {
            return Vec::new();
        }
        let now = crate::mission::mission_seconds(self.tick);
        let mut granted = Vec::new();
        for shape in disable_objectives(&self.mission.spec) {
            let legged = targets(self, &shape)
                .into_iter()
                .any(|actor| lost_a_leg(&self.ai[actor].mech) && alive_in_the_world(self, actor));
            if legged && grant(&mut self.mission, shape.disable, now) {
                granted.push(shape.disable);
            }
        }
        granted
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mission::{DependencyMode, Requirement, StarSpec, TargetOutcome};

    fn reference(group: u8, record: u8) -> Reference {
        Reference { group, record }
    }

    fn depends(relation: Relation, group: u8, record: u8) -> Dependency {
        Dependency {
            relation,
            reference: reference(group, record),
        }
    }

    fn record(kind_mask: u32, dependencies: Vec<Dependency>) -> ObjectiveSpec {
        ObjectiveSpec {
            kind_mask,
            visible: true,
            dependency_mode: DependencyMode::Any,
            dependencies,
            deadline_seconds: 0,
            requirement: Requirement::Neither,
            control_target: None,
            actor_limit: 0,
            assignment_mode: 0,
        }
    }

    fn control(kind_mask: u32, target: Reference, dependencies: Vec<Dependency>) -> ObjectiveSpec {
        ObjectiveSpec {
            control_target: Some(target),
            ..record(kind_mask, dependencies)
        }
    }

    /// rog1scn1 as its tables author it, the parts the rule reads: group 0
    /// the player's (0 bootstrap, 1 destroy the rogue, 3 the group fails on
    /// the rogue's death or last leg, 6 the placeholder, 7 a second
    /// mandatory record, 9 fails 6 on 1, 10-14 grant 6 on a failed leg, 15
    /// fails the last leg once 6 resolves), group 1 the rogue's route (0
    /// bootstrap, 1-5 legs of 90-120 s, each on the one before; 6 the 120 s
    /// timer that starts the first).
    fn rog1() -> MissionSpec {
        let disable = reference(0, 6);
        let mut player = vec![record(kind::BOOTSTRAP, vec![]); 16];
        player[1] = record(
            kind::ALL_TARGETS_PASS,
            vec![depends(Relation::Complete, 0, 0)],
        );
        player[1].requirement = Requirement::Optional;
        player[2] = record(kind::BOOTSTRAP, vec![]);
        player[3] = control(
            kind::CONTROL_GROUP_FAILS,
            reference(0, 0),
            vec![
                depends(Relation::Complete, 0, 1),
                depends(Relation::Succeeded, 1, 5),
            ],
        );
        player[4] = record(kind::BOOTSTRAP, vec![]);
        player[5] = record(kind::BOOTSTRAP, vec![]);
        player[6] = record(kind::REACH_TARGET, vec![depends(Relation::Complete, 0, 6)]);
        player[6].requirement = Requirement::Mandatory;
        player[7] = record(kind::REACH_TARGET, vec![depends(Relation::Complete, 0, 7)]);
        player[7].requirement = Requirement::Mandatory;
        player[8] = record(kind::BOOTSTRAP, vec![]);
        player[9] = control(
            kind::CONTROL_OBJECTIVE_FAILS,
            disable,
            vec![depends(Relation::Complete, 0, 1)],
        );
        for (slot, leg) in (10..15).zip(1u8..=5) {
            player[slot] = control(
                kind::CONTROL_OBJECTIVE_SUCCEEDS,
                disable,
                vec![depends(Relation::Failed, 1, leg)],
            );
        }
        player[15] = control(
            kind::CONTROL_OBJECTIVE_FAILS,
            reference(1, 5),
            vec![depends(Relation::Complete, 0, 6)],
        );
        let mut route = vec![record(kind::BOOTSTRAP, vec![])];
        for (leg, deadline) in (1u8..=5).zip([90, 100, 100, 100, 120]) {
            let before = if leg == 1 { 6 } else { leg - 1 };
            let mut spec = record(
                kind::REACH_TARGET,
                vec![depends(Relation::Complete, 1, before)],
            );
            spec.deadline_seconds = deadline;
            spec.requirement = Requirement::Mandatory;
            route.push(spec);
        }
        let mut timer = record(kind::TIMED_ORDER_B, vec![depends(Relation::Complete, 1, 0)]);
        timer.deadline_seconds = 120;
        route.push(timer);
        MissionSpec {
            stars: vec![
                StarSpec {
                    group_index: 0,
                    deadline_seconds: 0,
                    objectives: player,
                },
                StarSpec {
                    group_index: 1,
                    deadline_seconds: 0,
                    objectives: route,
                },
            ],
        }
    }

    #[test]
    fn rog1s_disable_objective_matches_the_shape() {
        let found = disable_objectives(&rog1());
        assert_eq!(found.len(), 1, "{found:?}");
        let shape = &found[0];
        assert_eq!(shape.disable, reference(0, 6));
        assert_eq!(shape.route_group, 1);
        assert_eq!(shape.granted_by.len(), 5);
        assert_eq!(
            shape.legs,
            (1..=5).map(|k| reference(1, k)).collect::<Vec<_>>()
        );
        assert_eq!(shape.failed_by, vec![reference(0, 9)]);
        assert_eq!(shape.destroy, vec![reference(0, 1)]);
    }

    /// Each part of the shape is required: a record that activates on its
    /// own, a grant on a leg that is not timed, a grant on another kind of
    /// relation, no failure control, a failure control on something that is
    /// not a destroy record.
    #[test]
    fn a_near_shape_is_not_a_disable_objective() {
        let mut spec = rog1();
        spec.stars[0].objectives[6].dependencies = vec![depends(Relation::Complete, 0, 0)];
        assert!(disable_objectives(&spec).is_empty(), "activates on its own");

        let mut spec = rog1();
        spec.stars[1].objectives[3].deadline_seconds = 0;
        assert!(disable_objectives(&spec).is_empty(), "an untimed leg");

        let mut spec = rog1();
        spec.stars[0].objectives[11].dependencies = vec![depends(Relation::Succeeded, 1, 2)];
        assert!(disable_objectives(&spec).is_empty(), "a leg reached");

        let mut spec = rog1();
        spec.stars[0].objectives[9].kind_mask = kind::BOOTSTRAP;
        spec.stars[0].objectives[9].control_target = None;
        assert!(disable_objectives(&spec).is_empty(), "nothing fails it");

        let mut spec = rog1();
        spec.stars[0].objectives[9].dependencies = vec![depends(Relation::Complete, 0, 7)];
        assert!(disable_objectives(&spec).is_empty(), "failed by a reach");
    }

    /// The grant is the control arm's: succeeded at `now`, once; a record
    /// already resolved is left as it is.
    #[test]
    fn a_grant_is_the_control_arms_with_its_guard() {
        let mut state = MissionState::new(rog1(), 0).for_player_group(0);
        assert!(grant(&mut state, reference(0, 6), 42));
        let granted = state.objectives[0][6];
        assert_eq!(granted.status, Status::Succeeded);
        assert_eq!(granted.completed_seconds, Some(42));
        assert!(!grant(&mut state, reference(0, 6), 50), "already succeeded");
        assert_eq!(state.objectives[0][6].completed_seconds, Some(42));

        let mut state = MissionState::new(rog1(), 0).for_player_group(0);
        state.objectives[0][6].status = Status::Failed;
        assert!(!grant(&mut state, reference(0, 6), 42), "already failed");
        assert_eq!(state.objectives[0][6].status, Status::Failed);
        assert!(!grant(&mut state, reference(3, 0), 42), "no such group");
    }

    /// **What follows a grant is the original's**: in the same pass the last
    /// leg is failed (record 15), the controls that would have granted it
    /// stay running when a leg later runs out, and the rogue's destruction
    /// fails the player's group through record 3 although Disable stays
    /// succeeded.
    #[test]
    fn after_a_grant_the_mission_runs_as_the_original() {
        let mut state = MissionState::new(rog1(), 0).for_player_group(0);
        let pending = |_: usize, _: usize| TargetOutcome::Pending;
        let tick = |seconds: i32| seconds * crate::mission::MISSION_SECOND_TICKS;
        state.update(tick(1), pending);
        assert!(grant(&mut state, reference(0, 6), 2));
        state.update(tick(2), pending);
        assert_eq!(state.objectives[1][5].status, Status::Failed, "record 15");
        assert_eq!(state.objectives[0][15].status, Status::Succeeded);
        // The 120 s timer starts the first leg; at 90 + 1 s it runs out, and
        // its grant finds Disable resolved and stays running.
        for second in 3..=250 {
            state.update(tick(second), pending);
        }
        assert_eq!(state.objectives[1][1].status, Status::TimedOut);
        assert_eq!(state.objectives[0][10].status, Status::Active, "guarded");
        assert_eq!(state.objectives[0][6].completed_seconds, Some(2));
        // The rogue destroyed: Disable stays succeeded (record 9 guarded),
        // and the group fails through record 3.
        state.update(tick(251), |star, index| {
            if (star, index) == (0, 1) {
                TargetOutcome::Satisfied
            } else {
                TargetOutcome::Pending
            }
        });
        assert_eq!(state.objectives[0][6].status, Status::Succeeded);
        assert_eq!(state.objectives[0][9].status, Status::Active, "guarded");
        assert_eq!(state.stars[0].status, Status::Failed, "record 3");
    }

    /// A leg whose loss stuck counts on either side; a dead Mech's does not
    /// (its destruction fails the objective instead); a held leg, whose mark
    /// the hold clears, does not; nor does any other section.
    #[test]
    fn a_leg_is_lost_when_its_mark_stuck_and_the_mech_lives() {
        let left = BodyLocation::LeftLeg as usize;
        let right = BodyLocation::RightLeg as usize;
        let mut marks = [false; SECTION_COUNT];
        assert!(!leg_lost(false, &marks), "whole");
        marks[right] = true;
        assert!(leg_lost(false, &marks));
        marks[right] = false;
        marks[left] = true;
        assert!(leg_lost(false, &marks));
        assert!(!leg_lost(true, &marks), "a dead Mech fails it instead");
        let mut arms = [false; SECTION_COUNT];
        arms[BodyLocation::LeftArm as usize] = true;
        arms[BodyLocation::RightTorso as usize] = true;
        assert!(!leg_lost(false, &arms), "an arm and a side torso");
    }
}
