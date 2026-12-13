//! **Every mission record that decides on its first evaluation, measured**
//! (wave 5's G14; the owner, 2026-10-22: "Same goes for any other objective
//! tasks that fail or succeed on tick 1, find the reason, and we'll fix
//! it.").
//!
//! A diagnostic, not a rule: nothing here changes a mission. It flies a
//! built mission idle and reads, step by step, every record that went from
//! pending to a result inside one step (the pass that activated it decided
//! it: its **first evaluation**), and names what decided it, by reading the
//! same state the evaluator read:
//!
//! - the evaluator's default arm (a bootstrap, an effect: `0x10`, `0x1000`);
//! - a control applying itself (its dependencies are its trigger);
//! - another record's control, which set it while it was still pending;
//! - nothing bound, answered by [`mercs_sim::unbound_targets`]' rule;
//! - its bound targets, each one's answer (destroyed, absent, discovered,
//!   inside or outside the asking group's radius);
//! - its clock.
//!
//! Beside it, [`prospective`] asks every record still pending what its first
//! evaluation would answer if it activated now (the same arms, the reach
//! gate included), which finds a record that decides at once whenever it is
//! released, however late that is.

use std::fmt::Write as _;

use mercs_formats::mtbl;
use mercs_sim::ai::{TargetFamily, TargetHandle};
use mercs_sim::mech::MechInput;
use mercs_sim::mission::{
    self, MissionState, ObjectiveSpec, Reference, Status, TargetOutcome, kind,
};
use mercs_sim::mission_runtime::MissionRuntime;
use mercs_sim::objectives::{self, Question};
use mercs_sim::targets;

/// What decided a record.
#[derive(Debug, Clone, PartialEq)]
pub enum Decider {
    /// The evaluator's default arm: a kind its switch does not name (the
    /// bootstrap `0x10`, the effect `0x1000`).
    DefaultArm,
    /// A control record, applying itself.
    Control,
    /// Another record's control set it, while it was pending or running.
    ByControl { source: Reference, kind_mask: u32 },
    /// It asks its targets a question and bound none.
    NothingBound,
    /// Its bound targets answered on the first evaluation: one line per
    /// target.
    Targets(String),
    /// Its deadline.
    Clock,
}

impl Decider {
    /// A short class name, for counting.
    #[must_use]
    pub fn class(&self) -> &'static str {
        match self {
            Self::DefaultArm => "default-arm",
            Self::Control => "control",
            Self::ByControl { .. } => "by-control",
            Self::NothingBound => "nothing-bound",
            Self::Targets(_) => "targets",
            Self::Clock => "clock",
        }
    }
}

/// One record decided on its first evaluation (or set by another's control).
#[derive(Debug, Clone, PartialEq)]
pub struct Decision {
    pub star: usize,
    pub record: usize,
    /// The runtime tick after the step that decided it.
    pub tick: i32,
    pub from: Status,
    pub to: Status,
    pub decider: Decider,
}

/// A kind's name, as the census prints it.
#[must_use]
pub fn kind_name(mask: u32) -> &'static str {
    if mask & kind::CONTROL_MASK != 0 {
        return match mask & kind::CONTROL_MASK {
            kind::CONTROL_GROUP_SUCCEEDS => "control: group succeeds",
            kind::CONTROL_GROUP_FAILS => "control: group fails",
            kind::CONTROL_TOGGLE_VISIBILITY => "control: toggle shown",
            kind::CONTROL_OBJECTIVE_FAILS => "control: record fails",
            kind::CONTROL_OBJECTIVE_SUCCEEDS => "control: record succeeds",
            kind::CONTROL_GROUP_RESETS => "control: group resets",
            kind::CONTROL_OBJECTIVE_RESETS => "control: record resets",
            _ => "control",
        };
    }
    if mask & (kind::TARGET_STATUS | kind::ALL_TARGETS_PASS) != 0 {
        return "destroy";
    }
    if mask & kind::PROTECT_TARGETS != 0 {
        return "protect";
    }
    if mask & kind::TARGETS_DISCOVERED != 0 {
        return "discover";
    }
    if mask & kind::GROUP_DISCOVERY != 0 {
        return "group discover";
    }
    if mask & kind::REACH_TARGET != 0 {
        return "reach";
    }
    if mask & kind::LEAVE_AREA != 0 {
        return "leave";
    }
    if mask & kind::TIMED_ORDER_MASK != 0 || mask == 0 {
        return "timer";
    }
    if mask & kind::BOOTSTRAP != 0 {
        return "bootstrap";
    }
    if mask & kind::ACTOR_POSITION_EFFECT != 0 {
        return "effect";
    }
    "other"
}

fn reference(state: &MissionState, star: usize, record: usize) -> Reference {
    Reference {
        group: u8::try_from(state.spec.stars[star].group_index).unwrap_or(u8::MAX),
        record: u8::try_from(record).unwrap_or(u8::MAX),
    }
}

fn family(handle: TargetHandle) -> &'static str {
    match handle.family() {
        Some(TargetFamily::NavigationMarker) => "marker",
        Some(TargetFamily::Actor) => "actor",
        Some(TargetFamily::StaticWorldObject) => "static",
        None => "?",
    }
}

/// Every bound target of a record and what its kind's question answers of
/// it now, with the anchor's distance for a proximity question.
#[must_use]
pub fn target_answers(runtime: &MissionRuntime, star: usize, record: usize) -> String {
    let mut text = String::new();
    let Some(bound) = runtime.bound.get(star).and_then(|b| b.get(record)) else {
        return "no binding".into();
    };
    let Some(kind_mask) = runtime.kinds.get(star).and_then(|k| k.get(record)).copied() else {
        return "no kind".into();
    };
    let Some(question) = objectives::question(kind_mask) else {
        return "asks nothing".into();
    };
    let observer = runtime.observers.get(star).copied().unwrap_or_default();
    for handle in bound.handles() {
        let world = &runtime.world;
        let answer = objectives::answer(world, question, *handle, observer);
        let place = world
            .position(*handle)
            .map(|p| format!("({:.0}, {:.0}, {:.0})", p.x, p.y, p.z));
        let detail = match question {
            Question::Destroyed => match world.flags(*handle) {
                None => "absent from the world".to_string(),
                Some(flags) => format!("flags {:#06x}", flags.0),
            },
            Question::Identified => format!(
                "flags {:#06x} discovered by {:#06x}",
                world.flags(*handle).map_or(0, |f| f.0),
                world.discovered_by(*handle).unwrap_or(0)
            ),
            Question::InsideProximity => {
                let anchor = observer.anchor.and_then(|a| world.position(a));
                let distance = anchor.zip(world.position(*handle)).map(|(a, b)| {
                    let (dx, dy, dz) = (a.x - b.x, a.y - b.y, a.z - b.z);
                    (dx * dx + dy * dy + dz * dz).sqrt()
                });
                let radius = world.marker_radius(*handle);
                format!(
                    "anchor {:?} at {} from it, radius {}",
                    observer.anchor.map(|a| a.0),
                    distance.map_or("?".into(), |d| format!("{d:.0}")),
                    radius.map_or("20000 (default)".into(), |r| format!("{r:.0}"))
                )
            }
        };
        let _ = write!(
            text,
            "{}{} {:#06x} at {}: {} ({detail})",
            if text.is_empty() { "" } else { "; " },
            family(*handle),
            handle.0,
            place.as_deref().unwrap_or("nowhere"),
            if answer { "yes" } else { "no" },
        );
    }
    text
}

/// What decided a record that became terminal inside one step, read from
/// the state after it.
fn decider_of(
    before: &MissionState,
    runtime: &MissionRuntime,
    star: usize,
    record: usize,
) -> Decider {
    let after = &runtime.mission;
    let me = reference(after, star, record);
    // A control that ran this step and names it.
    for (s, spec) in after.spec.stars.iter().enumerate() {
        for (r, other) in spec.objectives.iter().enumerate() {
            if other.is_control()
                && other.control_target == Some(me)
                && other.kind_mask
                    & (kind::CONTROL_OBJECTIVE_FAILS | kind::CONTROL_OBJECTIVE_SUCCEEDS)
                    != 0
                && !before.objectives[s][r].status.is_terminal()
                && after.objectives[s][r].status == Status::Succeeded
            {
                return Decider::ByControl {
                    source: reference(after, s, r),
                    kind_mask: other.kind_mask,
                };
            }
        }
    }
    let spec = &after.spec.stars[star].objectives[record];
    if spec.resolves_on_first_evaluation() {
        return Decider::DefaultArm;
    }
    if spec.is_control() {
        return Decider::Control;
    }
    if targets::quantifier(spec.kind_mask).is_some() {
        let empty = runtime
            .bound
            .get(star)
            .and_then(|b| b.get(record))
            .is_none_or(targets::BoundTargets::is_empty);
        if empty {
            return Decider::NothingBound;
        }
        return Decider::Targets(target_answers(runtime, star, record));
    }
    Decider::Clock
}

/// **Every record that left pending for a result inside the step from
/// `before` to `runtime`**: decided on the pass that activated it, or set by
/// a control while pending.
#[must_use]
pub fn decisions(before: &MissionState, runtime: &MissionRuntime) -> Vec<Decision> {
    let mut found = Vec::new();
    let after = &runtime.mission;
    for (star, states) in after.objectives.iter().enumerate() {
        for (record, state) in states.iter().enumerate() {
            let was = before.objectives[star][record].status;
            if was == Status::Pending && state.status.is_terminal() {
                found.push(Decision {
                    star,
                    record,
                    tick: runtime.tick,
                    from: was,
                    to: state.status,
                    decider: decider_of(before, runtime, star, record),
                });
            }
        }
    }
    found
}

/// **What each still-pending record's first evaluation would answer if it
/// activated now**, by the evaluator's own arms: a record whose answer is a
/// result decides at once whenever it is released. The reach kind's gate is
/// asked as the next pass would ask it.
#[must_use]
pub fn prospective(runtime: &MissionRuntime) -> Vec<Decision> {
    let mut found = Vec::new();
    let state = &runtime.mission;
    for (star, states) in state.objectives.iter().enumerate() {
        for (record, objective) in states.iter().enumerate() {
            if objective.status != Status::Pending {
                continue;
            }
            let spec = &state.spec.stars[star].objectives[record];
            let Some(answer) = first_answer(runtime, star, record, spec) else {
                continue;
            };
            let empty = runtime
                .bound
                .get(star)
                .and_then(|b| b.get(record))
                .is_none_or(targets::BoundTargets::is_empty);
            found.push(Decision {
                star,
                record,
                tick: runtime.tick,
                from: Status::Pending,
                to: answer,
                decider: if empty {
                    Decider::NothingBound
                } else {
                    Decider::Targets(target_answers(runtime, star, record))
                },
            });
        }
    }
    found
}

/// The result a target-asking record's first evaluation would write now,
/// `None` where it would keep running (or asks its targets nothing).
fn first_answer(
    runtime: &MissionRuntime,
    star: usize,
    record: usize,
    spec: &ObjectiveSpec,
) -> Option<Status> {
    targets::quantifier(spec.kind_mask)?;
    let state = &runtime.mission;
    let player = state.player_group;
    if spec.kind_mask & kind::REACH_TARGET != 0
        && player.is_some()
        && player != Some(state.spec.stars[star].group_index)
        && state.current_objective[star] != Some(record)
    {
        return None;
    }
    let bound = runtime.bound.get(star)?.get(record)?;
    let outcome = if bound.is_empty() {
        runtime.unbound_targets.outcome(spec.kind_mask)?
    } else {
        let observer = runtime.observers.get(star).copied()?;
        objectives::outcome(&runtime.world, spec.kind_mask, bound, observer)
    };
    match outcome {
        TargetOutcome::Satisfied => Some(Status::Succeeded),
        TargetOutcome::Violated => Some(Status::Failed),
        TargetOutcome::Pending => None,
    }
}

/// What one idle flight saw.
#[derive(Debug, Clone, Default)]
pub struct Idle {
    /// Every record decided on its first evaluation, in the order seen.
    pub decisions: Vec<Decision>,
    /// After the first step: every pending record whose first evaluation
    /// would decide now.
    pub prospective_first: Vec<Decision>,
    /// The same at the flight's last step.
    pub prospective_last: Vec<Decision>,
    /// The player's star's end, if it came.
    pub ended: Option<(i32, Status)>,
    /// The tick each record activated, by star and record.
    pub activated: Vec<Vec<Option<i32>>>,
}

/// **Fly a built mission idle for `ticks`**, the player's Mech kept whole
/// (as G13's lockstep keeps it), and census it.
pub fn fly_idle(runtime: &mut MissionRuntime, ticks: i32) -> Idle {
    let input = MechInput::default();
    let whole = runtime.pilots[0].mech.sections;
    let mut idle = Idle {
        activated: runtime
            .mission
            .objectives
            .iter()
            .map(|s| vec![None; s.len()])
            .collect(),
        ..Idle::default()
    };
    let player = runtime.mission.player_star();
    for step in 0..ticks {
        let before = runtime.mission.clone();
        runtime.step(&input);
        runtime.pilots[0].mech.sections = whole;
        for (star, states) in runtime.mission.objectives.iter().enumerate() {
            for (record, state) in states.iter().enumerate() {
                if before.objectives[star][record].status == Status::Pending
                    && state.status != Status::Pending
                    && idle.activated[star][record].is_none()
                {
                    idle.activated[star][record] = Some(runtime.tick);
                }
            }
        }
        idle.decisions.extend(decisions(&before, runtime));
        if step == 0 {
            idle.prospective_first = prospective(runtime);
        }
        if let Some(star) = player
            && idle.ended.is_none()
            && runtime.mission.stars[star].status.is_terminal()
        {
            idle.ended = Some((runtime.tick, runtime.mission.stars[star].status));
        }
    }
    idle.prospective_last = prospective(runtime);
    idle
}

/// Every record that names `(star, record)`: in its dependencies (with the
/// relation) or as its control's target (with the operation).
#[must_use]
pub fn dependents(state: &MissionState, star: usize, record: usize) -> Vec<String> {
    let me = reference(state, star, record);
    let mut found = Vec::new();
    for (s, spec) in state.spec.stars.iter().enumerate() {
        for (r, other) in spec.objectives.iter().enumerate() {
            for d in &other.dependencies {
                if d.reference == me {
                    found.push(format!(
                        "{}.{} ({} {:?}, {:?} of {})",
                        spec.group_index,
                        r,
                        kind_name(other.kind_mask),
                        d.relation,
                        other.dependency_mode,
                        other.dependencies.len()
                    ));
                }
            }
            if other.control_target == Some(me) {
                found.push(format!(
                    "{}.{} ({} names it)",
                    spec.group_index,
                    r,
                    kind_name(other.kind_mask)
                ));
            }
            let _ = s;
        }
    }
    found
}

fn requirement(r: mission::Requirement) -> &'static str {
    match r {
        mission::Requirement::Mandatory => "mandatory",
        mission::Requirement::Optional => "optional",
        mission::Requirement::Neither => "neither",
    }
}

fn clean(text: &str) -> String {
    text.replace(['\t', '\n', '\r'], " ").trim().to_string()
}

/// **One census row**, tab-separated after `census\t`: the run's label,
/// the scene, the group and record, whose group, the kind, shown or hidden
/// (as authored, and now), the requirement, the deadline, the dependencies,
/// the key, how many targets it bound, its description and tokens, when and
/// how it was decided and by what, every record that names it, and its and
/// its star's status at the end.
#[must_use]
pub fn row(
    label: &str,
    scene: &str,
    runtime: &MissionRuntime,
    tables: &[mtbl::MissionTable],
    decision: &Decision,
    phase: &str,
) -> String {
    let state = &runtime.mission;
    let star_spec = &state.spec.stars[decision.star];
    let spec = &star_spec.objectives[decision.record];
    let table = tables
        .iter()
        .find(|t| t.group_index == star_spec.group_index);
    let record = table.and_then(|t| t.records.get(decision.record));
    let deps: Vec<String> = spec
        .dependencies
        .iter()
        .map(|d| {
            format!(
                "{:?} {}.{}",
                d.relation, d.reference.group, d.reference.record
            )
        })
        .collect();
    let bound = runtime
        .bound
        .get(decision.star)
        .and_then(|b| b.get(decision.record))
        .map_or(0, targets::BoundTargets::len);
    let decider = match &decision.decider {
        Decider::ByControl { source, kind_mask } => format!(
            "by-control {}.{} ({})",
            source.group,
            source.record,
            kind_name(*kind_mask)
        ),
        Decider::Targets(text) => format!("targets: {text}"),
        other => other.class().to_string(),
    };
    let player = state.player_star() == Some(decision.star);
    let now = &state.objectives[decision.star][decision.record];
    let control_target = spec
        .control_target
        .map(|t| format!("{}.{}", t.group, t.record))
        .unwrap_or_default();
    [
        "census".to_string(),
        label.to_string(),
        scene.to_string(),
        phase.to_string(),
        star_spec.group_index.to_string(),
        decision.record.to_string(),
        if player { "player" } else { "other" }.to_string(),
        format!("{:#x}", spec.kind_mask),
        kind_name(spec.kind_mask).to_string(),
        if spec.visible { "shown" } else { "hidden" }.to_string(),
        if now.visible { "shown" } else { "hidden" }.to_string(),
        requirement(spec.requirement).to_string(),
        spec.deadline_seconds.to_string(),
        format!("{:?} [{}]", spec.dependency_mode, deps.join(", ")),
        control_target,
        record.map(|r| clean(&r.key)).unwrap_or_default(),
        bound.to_string(),
        record.map(|r| clean(&r.description)).unwrap_or_default(),
        record.map(|r| clean(&r.success_token)).unwrap_or_default(),
        record.map(|r| clean(&r.failure_token)).unwrap_or_default(),
        decision.tick.to_string(),
        format!("{:?} -> {:?}", decision.from, decision.to),
        clean(&decider),
        dependents(state, decision.star, decision.record).join("; "),
        format!("{:?}", now.status),
        format!("{:?}", state.stars[decision.star].status),
    ]
    .join("\t")
}

/// The header for [`row`].
pub const HEADER: &str = "census\tlabel\tscene\tphase\tgroup\trecord\twhose\tkind\tkind name\tauthored\tnow\trequirement\tdeadline\tdependencies\tcontrol target\tkey\tbound\tdescription\tsuccess token\tfailure token\ttick\tchange\tdecided by\tnamed by\tstatus at end\tstar at end";

/// Every row of one idle flight: the decisions (`first`), and the
/// prospective answers after the first step (`prospective`) that the run
/// did not decide.
#[must_use]
pub fn rows(
    label: &str,
    scene: &str,
    runtime: &MissionRuntime,
    tables: &[mtbl::MissionTable],
    idle: &Idle,
) -> Vec<String> {
    let mut lines: Vec<String> = idle
        .decisions
        .iter()
        .map(|d| row(label, scene, runtime, tables, d, "first"))
        .collect();
    for d in &idle.prospective_first {
        if idle
            .decisions
            .iter()
            .any(|seen| seen.star == d.star && seen.record == d.record)
        {
            continue;
        }
        let stable = idle
            .prospective_last
            .iter()
            .any(|last| last.star == d.star && last.record == d.record && last.to == d.to);
        let phase = if stable {
            "prospective"
        } else {
            "prospective-at-start"
        };
        lines.push(row(label, scene, runtime, tables, d, phase));
    }
    lines.push(format!(
        "census-end\t{label}\t{scene}\tended {:?}\tdecisions {}\tprospective {}",
        idle.ended,
        idle.decisions.len(),
        idle.prospective_first.len()
    ));
    lines
}

/// **One row a record, every record** (`table`): its table fields, what it
/// bound and what its targets answer at the flight's end, the tick it
/// activated (`-1` never) and its status then. For setting two archives'
/// tables side by side, where a census row alone would show only the
/// records that moved.
#[must_use]
pub fn table_rows(
    label: &str,
    scene: &str,
    runtime: &MissionRuntime,
    tables: &[mtbl::MissionTable],
    idle: &Idle,
) -> Vec<String> {
    let state = &runtime.mission;
    let mut lines = Vec::new();
    for (star, states) in state.objectives.iter().enumerate() {
        for (record, now) in states.iter().enumerate() {
            let spec = &state.spec.stars[star].objectives[record];
            let decider = if targets::quantifier(spec.kind_mask).is_some() {
                Decider::Targets(target_answers(runtime, star, record))
            } else if spec.resolves_on_first_evaluation() {
                Decider::DefaultArm
            } else if spec.is_control() {
                Decider::Control
            } else {
                Decider::Clock
            };
            let decision = Decision {
                star,
                record,
                tick: idle
                    .activated
                    .get(star)
                    .and_then(|s| s.get(record))
                    .copied()
                    .flatten()
                    .unwrap_or(-1),
                from: Status::Pending,
                to: now.status,
                decider,
            };
            lines.push(row(label, scene, runtime, tables, &decision, "table"));
        }
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_kinds_are_named_by_their_arm() {
        assert_eq!(kind_name(kind::BOOTSTRAP), "bootstrap");
        assert_eq!(kind_name(kind::PROTECT_TARGETS), "protect");
        assert_eq!(kind_name(kind::ALL_TARGETS_PASS), "destroy");
        assert_eq!(kind_name(kind::LEAVE_AREA), "leave");
        assert_eq!(kind_name(0), "timer");
        assert_eq!(kind_name(kind::TIMED_ORDER_B), "timer");
        assert_eq!(kind_name(kind::ACTOR_POSITION_EFFECT), "effect");
        assert_eq!(
            kind_name(kind::CONTROL_OBJECTIVE_SUCCEEDS),
            "control: record succeeds"
        );
    }
}
