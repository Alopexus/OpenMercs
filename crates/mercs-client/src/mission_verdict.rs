//! **The mission's end and its verdict, written down and shown** (wave 5's
//! G15; the owner on gra3scn1, stage 11: "killing them terminates the
//! mission, is that case correctly handled? (I believe it is, but I can't
//! verify as I don't see the mission result screen)").
//!
//! **What a flight showed before.** The runtime latches the end the
//! original's way (`mercs_sim::mission_end`: the player's group no longer
//! running, or the player's Mech destroyed or ejected) and the window stops
//! stepping two seconds later. The flight's log (`MERCS_LOG`) wrote every
//! objective's change and nothing at the end; stdout said "mission: over at
//! tick ..." with the reason and no verdict. On screen, **Classic** showed
//! the original's message bar: *Exiting Mission Area...* at the latch and
//! *Press SPACEBAR to advance viewpoint, or CTRL-Q to exit.* two seconds
//! later, neither naming the result; **Enhanced** showed nothing at all,
//! since the Enhanced HUD leaves the message bar off the screen (the owner,
//! 2026-10-01). In the original the verdict is the shell's: the debrief the
//! result block feeds ([`crate::campaign::mission_result`]). A campaign
//! flight here hands the window back to the shell's debrief too; a direct
//! launch (the Fly scripts, instant action) has no shell, so it never
//! showed one.
//!
//! **What this adds**, both presets, a direct launch only:
//! - the log, once, at the latch ([`Watch::observe`]): the tick, the reason,
//!   the player's star's status and the verdict; the records that decided
//!   it (a failed mandatory record and the control that failed it, every
//!   mandatory record succeeded, a control that set the group, or the
//!   deadline); and the debrief's lines, every record the result block
//!   carries (shown) with its status. A campaign flight logs them too.
//! - on screen, from the latch for as long as the window stays: under the
//!   Enhanced HUD a box, MISSION SUCCESSFUL in its green or MISSION FAILED
//!   in its red, below CRITICAL DAMAGE's place ([`draw`]); under Classic's
//!   HUD the verdict follows *Exiting Mission Area...* on the message bar,
//!   in the bar's own font ([`annotate`]). Neither touches the simulation
//!   or the bar's slots: a replay matches as before.
//!
//! `MERCS_MISSION_VERDICT=off` ([`LEVER`]) shows nothing on screen, the
//! picture before; the log lines are written whatever it says. ADR 0094 (a
//! placeholder).

use mercs_formats::mtbl::MissionTable;
use mercs_render::hud::MessageLines;
use mercs_sim::mission::{MissionState, Reference, Requirement, Status, kind};
use mercs_sim::mission_end::{EXITING_BANNER, EndReason};
use mercs_sim::mission_runtime::MissionRuntime;

use crate::instrument::{Align, Canvas, Colour};

/// `MERCS_MISSION_VERDICT=off`: nothing shown on screen at a mission's end
/// (the picture before G15). Anything else, or unset, shows it.
pub const LEVER: &str = "MERCS_MISSION_VERDICT";

/// The simulation's ticks a second.
const TICKS_PER_SECOND: f32 = 181.0;

/// How long the box takes to come up, in seconds of the simulation.
const FADE_IN_SECONDS: f32 = 0.25;

/// **How the mission came out**, as the result block's outcome code has it
/// (`campaign::mission_result`): the player's star's own status, or not
/// completed at all (a player destroyed or ejected with the star still
/// running, which the shell reads as a failure: code 0).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    Succeeded,
    Failed,
    TimedOut,
    NotCompleted,
}

impl Outcome {
    /// The player's star's result, as `MissionState::outcome` answers it.
    #[must_use]
    pub fn of(mission: &MissionState) -> Self {
        match mission.outcome() {
            Some(Status::Succeeded) => Self::Succeeded,
            Some(Status::Failed) => Self::Failed,
            Some(Status::TimedOut) => Self::TimedOut,
            _ => Self::NotCompleted,
        }
    }
}

/// **The mission's end**: the tick the latch was set, why, and how it came
/// out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Verdict {
    pub tick: i32,
    pub reason: EndReason,
    pub outcome: Outcome,
}

impl Verdict {
    /// Whether the shell would pay it as a success (outcome code 2).
    #[must_use]
    pub fn succeeded(&self) -> bool {
        self.outcome == Outcome::Succeeded
    }

    /// The box's words.
    #[must_use]
    pub fn words(&self) -> &'static str {
        match self.outcome {
            Outcome::Succeeded => "MISSION SUCCESSFUL",
            Outcome::TimedOut => "MISSION FAILED: OUT OF TIME",
            Outcome::Failed | Outcome::NotCompleted => "MISSION FAILED",
        }
    }

    /// The message bar's words, after *Exiting Mission Area...*.
    #[must_use]
    pub fn sentence(&self) -> &'static str {
        match self.outcome {
            Outcome::Succeeded => "Mission successful.",
            Outcome::TimedOut => "Mission failed: out of time.",
            Outcome::Failed | Outcome::NotCompleted => "Mission failed.",
        }
    }

    /// How far the box has come up at `tick`, 0 to 1.
    #[must_use]
    pub fn shown_at(&self, tick: i32) -> f32 {
        ((tick - self.tick) as f32 / (FADE_IN_SECONDS * TICKS_PER_SECOND)).clamp(0.0, 1.0)
    }
}

/// **The end watched for**, once a step: the verdict once the latch is set,
/// and whether to show it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Watch {
    verdict: Option<Verdict>,
    /// A direct launch (no shell to show the debrief); a campaign flight
    /// clears it (`App::new`).
    pub direct: bool,
    /// [`LEVER`] is not `off`.
    pub on_screen: bool,
}

impl Default for Watch {
    fn default() -> Self {
        Self {
            verdict: None,
            direct: true,
            on_screen: true,
        }
    }
}

impl Watch {
    /// A watch as [`LEVER`] asks.
    #[must_use]
    pub fn from_env() -> Self {
        Self {
            on_screen: shown_by(std::env::var(LEVER).ok().as_deref()),
            ..Self::default()
        }
    }

    /// **On the step the end is latched**, the verdict and the lines that
    /// say it; nothing on every other step.
    pub fn observe(&mut self, runtime: &MissionRuntime, tables: &[MissionTable]) -> Vec<String> {
        if self.verdict.is_some() {
            return Vec::new();
        }
        let Some(reason) = runtime.mission_end.reason() else {
            return Vec::new();
        };
        let verdict = Verdict {
            tick: runtime.tick,
            reason,
            outcome: Outcome::of(&runtime.mission),
        };
        self.verdict = Some(verdict);
        lines(&runtime.mission, &verdict, tables)
    }

    /// The end to show on screen, if any: a direct launch's, with the lever
    /// not off.
    #[must_use]
    pub fn shown(&self) -> Option<&Verdict> {
        self.verdict
            .as_ref()
            .filter(|_| self.direct && self.on_screen)
    }
}

/// Whether [`LEVER`]'s value shows the verdict.
#[must_use]
pub fn shown_by(value: Option<&str>) -> bool {
    !value.is_some_and(|v| v.trim().eq_ignore_ascii_case("off"))
}

/// A status as the objectives display words it.
fn status_words(status: Status) -> &'static str {
    match status {
        Status::Pending => "not started",
        Status::Active => "in progress",
        Status::Succeeded => "complete",
        Status::Failed => "failed",
        Status::TimedOut => "out of time",
    }
}

/// The authored description of `group`'s record `record`, if the table
/// names one.
fn description(tables: &[MissionTable], group: i32, record: usize) -> String {
    tables
        .iter()
        .find(|t| t.group_index == group)
        .and_then(|t| t.records.get(record))
        .map(|r| r.description.trim().to_string())
        .unwrap_or_default()
}

/// **The verdict's lines**: the end, what decided it, and the debrief's.
#[must_use]
pub fn lines(mission: &MissionState, verdict: &Verdict, tables: &[MissionTable]) -> Vec<String> {
    let star = mission.player_star();
    let group = star.map_or(-1, |s| mission.spec.stars[s].group_index);
    let status = star.map_or_else(
        || "none".to_owned(),
        |s| format!("{:?}", mission.stars[s].status),
    );
    let why = match verdict.reason {
        EndReason::Objectives => "the player's group stopped running",
        EndReason::PlayerDestroyed => "the player's Mech destroyed",
        EndReason::PlayerEjected => "the player ejected",
        EndReason::Host => "the host ended the match",
    };
    let mut lines = vec![format!(
        "mission: ENDED at tick {} ({:.1} s), {why}; the player's star (group {group}) {status}: {}",
        verdict.tick,
        verdict.tick as f32 / TICKS_PER_SECOND,
        verdict.words()
    )];
    if let Some(star) = star {
        lines.extend(
            decided_by(mission, star, verdict.outcome, tables)
                .into_iter()
                .map(|line| {
                    if line.starts_with("still holding") {
                        format!("mission: {line}")
                    } else {
                        format!("mission: decided by {line}")
                    }
                }),
        );
        lines.extend(
            debrief(mission, star, tables)
                .into_iter()
                .map(|line| format!("mission: debrief: {line}")),
        );
    }
    lines
}

/// A record named as the lines name it: `group.record`, its kind, its
/// status and second, and its words.
fn named(mission: &MissionState, star: usize, record: usize, tables: &[MissionTable]) -> String {
    let spec = &mission.spec.stars[star];
    let state = &mission.objectives[star][record];
    let words = description(tables, spec.group_index, record);
    format!(
        "group {} record {record} (kind {:#x}, {}) {:?}{}{}",
        spec.group_index,
        spec.objectives[record].kind_mask,
        match spec.objectives[record].requirement {
            Requirement::Mandatory => "mandatory",
            Requirement::Optional => "optional",
            Requirement::Neither => "neither",
        },
        state.status,
        state
            .completed_seconds
            .map_or_else(String::new, |s| format!(" at {s} s")),
        if words.is_empty() {
            String::new()
        } else {
            format!(" \"{words}\"")
        }
    )
}

/// Every control record of any group, fired (succeeded), that acts on
/// `target` with one of `bits`.
fn controls_on(mission: &MissionState, target: Reference, bits: u32) -> Vec<(usize, usize)> {
    let mut found = Vec::new();
    for (star, spec) in mission.spec.stars.iter().enumerate() {
        for (record, objective) in spec.objectives.iter().enumerate() {
            if objective.kind_mask & bits != 0
                && mission.objectives[star][record].status == Status::Succeeded
            {
                let hits = match objective.control_target {
                    Some(t)
                        if bits & (kind::CONTROL_GROUP_SUCCEEDS | kind::CONTROL_GROUP_FAILS)
                            != 0 =>
                    {
                        t.group == target.group
                    }
                    Some(t) => t == target,
                    None => false,
                };
                if hits {
                    found.push((star, record));
                }
            }
        }
    }
    found
}

/// **What decided the player's star**, as the group loop aggregates it
/// (16-bit `0x100422A9`, 8-bit `0x1002FB4C`): a mandatory record failed
/// (and the control that failed it, where one did), every mandatory record
/// succeeded, a control that set the whole group, or the deadline.
#[must_use]
pub fn decided_by(
    mission: &MissionState,
    star: usize,
    outcome: Outcome,
    tables: &[MissionTable],
) -> Vec<String> {
    let spec = &mission.spec.stars[star];
    let states = &mission.objectives[star];
    let group = u8::try_from(spec.group_index).unwrap_or(u8::MAX);
    let mut lines = Vec::new();
    // A control that set the whole group, whichever way.
    let setters = controls_on(
        mission,
        Reference { group, record: 0 },
        kind::CONTROL_GROUP_SUCCEEDS | kind::CONTROL_GROUP_FAILS,
    );
    for (s, r) in &setters {
        lines.push(format!(
            "a control on the whole group: {}",
            named(mission, *s, *r, tables)
        ));
    }
    let mandatory: Vec<usize> = spec
        .objectives
        .iter()
        .enumerate()
        .filter(|(_, o)| o.requirement == Requirement::Mandatory)
        .map(|(r, _)| r)
        .collect();
    match outcome {
        Outcome::Failed | Outcome::TimedOut => {
            for &record in mandatory.iter().filter(|r| states[**r].status.is_failure()) {
                let reference = Reference {
                    group,
                    record: u8::try_from(record).unwrap_or(u8::MAX),
                };
                let by: Vec<String> =
                    controls_on(mission, reference, kind::CONTROL_OBJECTIVE_FAILS)
                        .iter()
                        .map(|(s, r)| format!("group {}.{r}", mission.spec.stars[*s].group_index))
                        .collect();
                lines.push(format!(
                    "a mandatory record failed: {}{}",
                    named(mission, star, record, tables),
                    if by.is_empty() {
                        String::new()
                    } else {
                        format!(", failed by the control {}", by.join(", "))
                    }
                ));
            }
            if outcome == Outcome::TimedOut && spec.deadline_seconds > 0 {
                lines.push(format!("the star's deadline, {} s", spec.deadline_seconds));
            }
        }
        Outcome::Succeeded if setters.is_empty() => {
            for &record in &mandatory {
                lines.push(format!(
                    "a mandatory record succeeded: {}",
                    named(mission, star, record, tables)
                ));
            }
        }
        Outcome::Succeeded => {}
        Outcome::NotCompleted => {
            lines.push(
                "nothing: the star still running, so the shell reads a failure (code 0)".into(),
            );
            for &record in mandatory
                .iter()
                .filter(|r| states[**r].status != Status::Succeeded)
            {
                lines.push(format!(
                    "still holding the end: {}",
                    named(mission, star, record, tables)
                ));
            }
        }
    }
    lines
}

/// **The debrief's lines**: every record the result block carries (the
/// shown ones, `MissionResult::from_star`), in record order, with its
/// status and whether the end waited on it.
#[must_use]
pub fn debrief(mission: &MissionState, star: usize, tables: &[MissionTable]) -> Vec<String> {
    let spec = &mission.spec.stars[star];
    let mut lines = Vec::new();
    for (record, state) in mission.objectives[star].iter().enumerate() {
        if !state.visible {
            continue;
        }
        let words = description(tables, spec.group_index, record);
        lines.push(format!(
            "record {record} \"{}\" {}: {}",
            if words.is_empty() {
                format!("Objective {}", record + 1)
            } else {
                words
            },
            if spec.objectives[record].requirement == Requirement::Mandatory {
                "mandatory"
            } else {
                "optional"
            },
            status_words(state.status)
        ));
    }
    if lines.is_empty() {
        lines.push("no record shown".into());
    }
    lines
}

/// The Enhanced HUD's green and red (`enhanced_hud::GREEN`, `RED`).
const GREEN: Colour = crate::enhanced_hud::GREEN;
const RED: Colour = crate::enhanced_hud::RED;
/// The rim the HUD's words are laid on.
const RIM: Colour = [0, 0, 0, 140];

/// The box about the frame's middle at 1080 lines: under CRITICAL DAMAGE's
/// (`-62..6`), so both read when a death ends the mission.
const BOX: [f32; 4] = [-260.0, 70.0, 260.0, 138.0];

/// **The verdict boxed on the Enhanced HUD's canvas**, at `tick`: a wash
/// and a frame in the verdict's colour, the words over them, coming up over
/// a quarter second from the latch and held while the window stays.
pub fn draw(canvas: &mut Canvas<'_>, verdict: &Verdict, tick: i32) {
    let k = verdict.shown_at(tick);
    if k <= 0.0 {
        return;
    }
    // On the frame itself, whatever plane the HUD left the canvas on.
    canvas.flat();
    let s = canvas.size.1 as f32 / 1080.0;
    let (cx, cy) = (canvas.size.0 as f32 / 2.0, canvas.size.1 as f32 / 2.0);
    let colour = if verdict.succeeded() { GREEN } else { RED };
    let [x0, y0, x1, y1] = BOX;
    let r = [cx + x0 * s, cy + y0 * s, cx + x1 * s, cy + y1 * s];
    let mark = canvas.mark();
    canvas.fill_rect(r, 0.0, [0, 0, 0, 120]);
    canvas.fill_rect(r, 0.0, [colour[0], colour[1], colour[2], 41]);
    canvas.stroke_rect([r[0] - s, r[1] - s, r[2] + s, r[3] + s], 5.0 * s, 0.0, RIM);
    canvas.stroke_rect(r, 3.0 * s, 0.0, colour);
    let size = if verdict.words().len() > 20 {
        30.0
    } else {
        38.0
    } * s;
    let rise = canvas.atlas.cap_height(size);
    canvas.text_rimmed(
        [cx, cy + (y0 + y1) / 2.0 * s + rise / 2.0],
        size,
        verdict.words(),
        colour,
        [0, 0, 0, 26],
        1.5 * s,
        Align::Centre,
    );
    if k < 1.0 {
        canvas.fade_since(mark, k);
    }
}

/// **The verdict on Classic's message bar**: the slot showing *Exiting
/// Mission Area...* reads it with the verdict after, in the bar's own font.
/// The bar itself is the runtime's and is not touched.
pub fn annotate(messages: &mut MessageLines, verdict: &Verdict) {
    for slot in 0..messages.shown.len() {
        let Some(line) = messages.line(slot) else {
            continue;
        };
        let end = line.iter().position(|b| *b == 0).unwrap_or(line.len());
        if &line[..end] == EXITING_BANNER.as_bytes() {
            let text = format!("{EXITING_BANNER} {}", verdict.sentence());
            messages.set(slot, &text);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mercs_sim::mission::{
        Dependency, DependencyMode, MissionSpec, ObjectiveSpec, Relation, StarSpec,
    };

    fn record(kind_mask: u32, requirement: Requirement, visible: bool) -> ObjectiveSpec {
        ObjectiveSpec {
            kind_mask,
            visible,
            dependency_mode: DependencyMode::Any,
            dependencies: Vec::new(),
            deadline_seconds: -1,
            requirement,
            control_target: None,
            actor_limit: 0,
            assignment_mode: 0,
        }
    }

    /// gra3scn1's shape: a mandatory destroy (1, hidden once the player
    /// turns back) and a mandatory reach (2), and a control (3) that fails
    /// record 1 once 4 (a DC Mech destroyed) succeeds.
    fn gra3_like() -> MissionState {
        let mut control = record(kind::CONTROL_OBJECTIVE_FAILS, Requirement::Optional, false);
        control.control_target = Some(Reference {
            group: 0,
            record: 1,
        });
        control.dependencies = vec![Dependency {
            relation: Relation::Succeeded,
            reference: Reference {
                group: 0,
                record: 4,
            },
        }];
        let spec = MissionSpec {
            stars: vec![StarSpec {
                group_index: 0,
                deadline_seconds: -1,
                objectives: vec![
                    record(kind::BOOTSTRAP, Requirement::Mandatory, false),
                    record(kind::ALL_TARGETS_PASS, Requirement::Mandatory, false),
                    record(kind::REACH_TARGET, Requirement::Mandatory, true),
                    control,
                    record(kind::ALL_TARGETS_PASS, Requirement::Optional, false),
                ],
            }],
        };
        let mut mission = MissionState::new(spec, 0);
        mission.player_group = Some(0);
        mission
    }

    /// No authored words: the lines name each record by its place.
    fn table() -> Vec<MissionTable> {
        Vec::new()
    }

    #[test]
    fn a_failure_names_the_record_and_the_control_that_failed_it() {
        let mut mission = gra3_like();
        mission.objectives[0][0].status = Status::Succeeded;
        mission.objectives[0][4].status = Status::Succeeded;
        mission.objectives[0][3].status = Status::Succeeded;
        mission.objectives[0][1].status = Status::Failed;
        mission.objectives[0][1].completed_seconds = Some(134);
        mission.stars[0].status = Status::Failed;
        let verdict = Verdict {
            tick: 24_264,
            reason: EndReason::Objectives,
            outcome: Outcome::of(&mission),
        };
        assert_eq!(verdict.outcome, Outcome::Failed);
        assert_eq!(verdict.words(), "MISSION FAILED");
        let lines = lines(&mission, &verdict, &table());
        assert!(lines[0].contains("ENDED at tick 24264"), "{lines:?}");
        assert!(lines[0].contains("Failed: MISSION FAILED"), "{lines:?}");
        assert!(
            lines.iter().any(
                |l| l.contains("a mandatory record failed: group 0 record 1")
                    && l.contains("failed by the control group 0.3")
            ),
            "{lines:?}"
        );
        // The debrief carries the shown record alone.
        let debrief: Vec<_> = lines.iter().filter(|l| l.contains("debrief")).collect();
        assert_eq!(debrief.len(), 1, "{lines:?}");
        assert!(debrief[0].contains("record 2"), "{lines:?}");
    }

    #[test]
    fn a_success_names_every_mandatory_record() {
        let mut mission = gra3_like();
        for r in [0, 1, 2] {
            mission.objectives[0][r].status = Status::Succeeded;
        }
        mission.stars[0].status = Status::Succeeded;
        let verdict = Verdict {
            tick: 30_000,
            reason: EndReason::Objectives,
            outcome: Outcome::of(&mission),
        };
        assert!(verdict.succeeded());
        let lines = lines(&mission, &verdict, &table());
        assert_eq!(
            lines
                .iter()
                .filter(|l| l.contains("a mandatory record succeeded"))
                .count(),
            3,
            "{lines:?}"
        );
    }

    #[test]
    fn a_dead_player_has_not_completed_it() {
        let mission = gra3_like();
        let verdict = Verdict {
            tick: 900,
            reason: EndReason::PlayerDestroyed,
            outcome: Outcome::of(&mission),
        };
        assert_eq!(verdict.outcome, Outcome::NotCompleted);
        assert_eq!(verdict.words(), "MISSION FAILED");
        let lines = lines(&mission, &verdict, &table());
        assert!(
            lines[0].contains("the player's Mech destroyed"),
            "{lines:?}"
        );
        assert!(
            lines
                .iter()
                .any(|l| l.contains("still holding the end: group 0 record 1"))
        );
    }

    #[test]
    fn the_lever_off_shows_nothing() {
        assert!(shown_by(None));
        assert!(shown_by(Some("on")));
        assert!(!shown_by(Some("off")));
        assert!(!shown_by(Some(" OFF ")));
        let mut watch = Watch {
            verdict: Some(Verdict {
                tick: 1,
                reason: EndReason::Objectives,
                outcome: Outcome::Succeeded,
            }),
            ..Watch::default()
        };
        assert!(watch.shown().is_some());
        watch.on_screen = false;
        assert!(watch.shown().is_none());
        watch.on_screen = true;
        watch.direct = false;
        assert!(watch.shown().is_none(), "a campaign's shell shows its own");
    }

    #[test]
    fn classic_bar_reads_the_verdict_after_the_exiting_banner() {
        let mut messages = MessageLines::default();
        messages.set(0, "Press SPACEBAR to advance viewpoint, or CTRL-Q to exit.");
        messages.set(1, EXITING_BANNER);
        let verdict = Verdict {
            tick: 1,
            reason: EndReason::Objectives,
            outcome: Outcome::Succeeded,
        };
        annotate(&mut messages, &verdict);
        let read = |slot: usize| {
            let line = messages.line(slot).unwrap();
            let end = line.iter().position(|b| *b == 0).unwrap_or(line.len());
            String::from_utf8_lossy(&line[..end]).into_owned()
        };
        assert_eq!(read(1), "Exiting Mission Area... Mission successful.");
        assert!(read(0).starts_with("Press SPACEBAR"));
    }

    #[test]
    fn the_box_comes_up_over_a_quarter_second() {
        let verdict = Verdict {
            tick: 1_000,
            reason: EndReason::Objectives,
            outcome: Outcome::Failed,
        };
        assert_eq!(verdict.shown_at(999), 0.0);
        assert!(verdict.shown_at(1_020) > 0.0 && verdict.shown_at(1_020) < 1.0);
        assert_eq!(verdict.shown_at(1_046), 1.0);
        assert_eq!(verdict.shown_at(100_000), 1.0);
    }

    /// One scripted gra3 flight: what it does.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum Gra3 {
        /// Clear the ship, then dust off at Nav Alpha.
        Loyal,
        /// Near the hull, then back toward Nav Alpha (inside 1 km of it,
        /// not on it), then the two Draconis Mechs destroyed.
        DeserterKills,
        /// The same turn, then onto Nav Alpha, the Draconis Mechs left be:
        /// the bribe taken at the DropShip.
        DeserterAtAlpha,
        /// The same turn, then the ship cleared after all (from inside 1 km
        /// of Nav Alpha), then onto Nav Alpha.
        DeserterClears,
        /// The same turn, onto Nav Alpha, then the ship cleared there (G15's
        /// fourth run: as authored the clear still wins it).
        DeserterAtAlphaClears,
    }

    /// What a gra3 flight would settle in a campaign: `gra3cam1`'s
    /// compensation (award A on a success, B otherwise), the objective
    /// rates, the kills the handoff carries, and the contract that follows.
    #[derive(Debug)]
    struct Gra3Settlement {
        outcome_code: i32,
        compensation: i32,
        objective_pay: i32,
        kills: u32,
        shown: Vec<(String, bool, u8)>,
        selector: i32,
        successors: Vec<String>,
    }

    /// What one scripted flight saw: the tick and status the player's star
    /// ended on, the verdict's lines, every record of the player's group at
    /// the end, and the settlement.
    type Gra3Seen = (
        Option<(i32, Status)>,
        Vec<String>,
        Vec<Status>,
        Gra3Settlement,
    );

    /// Fly `script` on gra3scn1 under `preset` for at most `ticks`.
    fn fly_gra3(
        bytes: &[u8],
        preset: mercs_campaign::ruleset::Ruleset,
        script: Gra3,
        ticks: i32,
    ) -> Gra3Seen {
        use mercs_sim::movement::Vector3;
        let header = crate::flight_record::Header {
            version: crate::flight_record::FORMAT_VERSION,
            archive_bytes: bytes.len() as u64,
            arguments: vec![
                "gra3scn1".to_owned(),
                "--mech".to_owned(),
                "catapult".to_owned(),
            ],
            requested_mech: Some("catapult".to_owned()),
            launch: None,
            ruleset: crate::flight_record::to_hex(&mercs_campaign::save::encode_ruleset(&preset)),
            speech: false,
            path_fly_on: Some(80_000.0),
            autopilot_throttles_up: true,
            remade_sheets: Vec::new(),
            relief_recipe: None,
            relief_features: None,
            follow_relief: false,
            roof_tiers: None,
            addons: None,
        };
        let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ");
        let flight = crate::flight_record::Flight::new(header);
        let sound = crate::audio::SoundHost::null(bytes);
        let mut built = crate::replay_mission(bytes, &path, flight, sound).expect("gra3 builds");
        built.client.flight_playback = None;
        let tables = built.client.objective_tables.clone();
        let runtime = &mut built.client.runtime;
        let star = runtime.mission.player_star().expect("a player's star");
        let target_of = |runtime: &MissionRuntime, record: usize| {
            let handle = *runtime.bound.get(star)?.get(record)?.handles().first()?;
            runtime.world.position(handle)
        };
        let owners = |runtime: &MissionRuntime, record: usize| -> Vec<usize> {
            let handles: Vec<_> = runtime.bound[star][record].handles().to_vec();
            (0..runtime.actor_handles.len())
                .filter(|&i| runtime.actor_handles[i].is_some_and(|h| handles.contains(&h)))
                .collect()
        };
        let legion = owners(runtime, 1);
        let draconis: Vec<usize> = owners(runtime, 8)
            .into_iter()
            .chain(owners(runtime, 9))
            .collect();
        assert_eq!(
            (legion.len(), draconis.len()),
            (3, 2),
            "gra3's table binds as authored"
        );
        let destroy = |runtime: &mut MissionRuntime, who: &[usize]| {
            let centre = mercs_sim::damage::BodyLocation::CenterTorso.section_index();
            for slot in 0..runtime.ai.len() {
                if who.contains(&runtime.ai[slot].actor_index) {
                    runtime.ai[slot].mech.sections[centre].internal = 0.0;
                }
            }
        };
        let state = |runtime: &MissionRuntime, record: usize| {
            runtime.mission.objectives[star][record].status
        };
        let whole = runtime.pilots[0].mech.sections;
        let input = mercs_sim::mech::MechInput::default();
        let mut watch = Watch::default();
        let mut lines = Vec::new();
        let mut ended = None;
        let (mut cleared, mut killed) = (false, false);
        for tick in 0..ticks {
            // Where the pilot stands, moved there each third of a second.
            let hold_back = match script {
                Gra3::DeserterKills => true,
                Gra3::DeserterClears => state(runtime, 1) != Status::Succeeded,
                _ => false,
            };
            let place: Option<Vector3> = if script == Gra3::Loyal {
                (cleared && state(runtime, 5) == Status::Active)
                    .then(|| target_of(runtime, 5))
                    .flatten()
            } else if state(runtime, 2) != Status::Succeeded {
                target_of(runtime, 2)
            } else if state(runtime, 4) != Status::Succeeded || hold_back {
                // Inside record 4's kilometre of Nav Alpha, outside its 100 m.
                target_of(runtime, 4).map(|a| Vector3 {
                    z: a.z - 85_000.0,
                    ..a
                })
            } else {
                target_of(runtime, 5)
            };
            if let Some(at) = place
                && tick % 60 == 0
            {
                let y = runtime.support.height_below(at.x, at.z, at.y + 100_000.0);
                runtime.pilots[0].mech.position = Vector3 {
                    x: at.x,
                    y,
                    z: at.z,
                };
                runtime.pilots[0].mech.integrated_position = runtime.pilots[0].mech.position;
                runtime.pilots[0].mech.motion_x.velocity = 0.0;
                runtime.pilots[0].mech.motion_z.velocity = 0.0;
            }
            let turned = state(runtime, 4) == Status::Succeeded;
            match script {
                Gra3::Loyal if tick > 400 && !cleared => {
                    destroy(runtime, &legion);
                    cleared = true;
                }
                Gra3::DeserterKills if turned && !killed => {
                    destroy(runtime, &draconis);
                    killed = true;
                }
                Gra3::DeserterClears if turned && !cleared => {
                    destroy(runtime, &legion);
                    cleared = true;
                }
                Gra3::DeserterAtAlphaClears
                    if state(runtime, 5) == Status::Succeeded && !cleared =>
                {
                    destroy(runtime, &legion);
                    cleared = true;
                }
                _ => {}
            }
            runtime.step(&input);
            runtime.pilots[0].mech.sections = whole;
            lines.extend(watch.observe(runtime, &tables));
            if ended.is_none() && runtime.mission.stars[star].status.is_terminal() {
                ended = Some((runtime.tick, runtime.mission.stars[star].status));
                break;
            }
        }
        let at_end: Vec<Status> = runtime.mission.objectives[star]
            .iter()
            .map(|o| o.status)
            .collect();
        // The settlement a campaign's debrief would make of it, as the
        // client's `campaign::mission_result` builds the result block.
        let outcome_code = match ended.map(|(_, status)| status) {
            Some(Status::Succeeded) => mercs_sim::result::OUTCOME_SUCCESS,
            Some(Status::Failed) => 3,
            Some(Status::TimedOut) => 4,
            _ => 0,
        };
        let table = tables.get(star);
        let result = mercs_sim::result::MissionResult::from_star(
            &runtime.mission,
            star,
            outcome_code,
            *b"MRES",
            |index| {
                let record = table.and_then(|t| t.records.get(index));
                (
                    record.map_or(0, |r| r.result_kind),
                    record.map_or_else(
                        || format!("Objective {}", index + 1),
                        |r| r.description.clone(),
                    ),
                )
            },
        );
        let (mechs, others) = runtime.handoff_kills();
        let handoff = mercs_sim::result::CareerHandoff {
            status: mercs_shell::shell::PILOT_ALIVE,
            kills_first: u16::try_from(mechs).unwrap_or(u16::MAX),
            kills_second: u16::try_from(others).unwrap_or(u16::MAX),
        };
        let archive = mercs_shell::archive::Archive::open(bytes.to_vec()).expect("the archive");
        let contract =
            mercs_campaign::progression::load_definition("gra3cam1", &archive).expect("gra3cam1");
        let mode = mercs_campaign::career::Mode::MercenaryCommander;
        let success = matches!(result.class(), mercs_sim::result::OutcomeClass::Success);
        let settlement = Gra3Settlement {
            outcome_code,
            compensation: mercs_campaign::settlement::compensation(&result, &contract, mode),
            objective_pay: mercs_campaign::settlement::payment(&result, handoff, &contract, mode)
                - i32::try_from(handoff.confirmed_kills()).unwrap_or(0)
                    * contract.objective_rates[2],
            kills: handoff.confirmed_kills(),
            shown: result
                .objectives
                .iter()
                .map(|o| (o.description.clone(), o.succeeded, o.kind))
                .collect(),
            selector: contract.campaign_type_selector,
            successors: if success {
                contract.success_successors.clone()
            } else {
                contract.failure_successors.clone()
            },
        };
        (ended, lines, at_end, settlement)
    }

    /// **gra3scn1's endings, flown by a script in both presets, the tables
    /// as authored and corrected** (G15, then G15r; the owner's Q5 of stage
    /// 11 and "Yes, fix the hole."). The table, both archives alike: clear
    /// the ship (group 0 record 1, mandatory) and dust off at Nav Alpha
    /// (record 5, mandatory) is the success; near the hull and then back
    /// past the start toward Nav Alpha before the ship is cleared (records
    /// 2, 3, 4: the Dread Legion's offer) shows "Destroy Draconis Support"
    /// (10), hides record 1 and turns the two Draconis Mechs on the pilot
    /// (groups 2 and 3, record 2), and with both of them destroyed record 12
    /// fails record 1, so the mission fails on that pass. **As authored** a
    /// deserter on Nav Alpha with them alive does not end it: record 1,
    /// hidden, still holds the end, and clearing the ship after all wins it.
    /// **Corrected** (`objective_repairs::REWIRES`, `RULE` version 68) he
    /// takes the bribe there: record 10 succeeds with record 5 and record 11
    /// fails the group, outcome 3, award B; a deserter who clears the ship
    /// first still wins (record 20 closed record 10). The settlement each
    /// run would make in a campaign is printed beside it.
    #[test]
    #[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
    fn gra3s_endings_in_both_presets() {
        use mercs_campaign::ruleset::{DependencyRepairs, Ruleset};
        let bytes = std::fs::read(std::env::var("MERCS_PRJ").expect("MERCS_PRJ")).expect("MW2.PRJ");
        for (name, preset) in [
            ("Classic", Ruleset::CLASSIC),
            ("Enhanced", Ruleset::ENHANCED),
        ] {
            for repairs in [DependencyRepairs::Authored, DependencyRepairs::Corrected] {
                let mut rules = preset;
                rules.rules.dependency_repairs = repairs;
                let corrected = repairs == DependencyRepairs::Corrected;
                for script in [
                    Gra3::Loyal,
                    Gra3::DeserterKills,
                    Gra3::DeserterAtAlpha,
                    Gra3::DeserterClears,
                    Gra3::DeserterAtAlphaClears,
                ] {
                    let (ended, lines, at_end, pay) = fly_gra3(&bytes, rules, script, 12_000);
                    let pick = [1, 5, 10, 11, 12, 20].map(|r| at_end.get(r).copied());
                    println!(
                        "gra3 {name} {repairs:?} {script:?}: ended {ended:?}, records 1, 5, 10, 11, 12, 20 {pick:?}"
                    );
                    println!("gra3 {name} {repairs:?} {script:?}:   settlement {pay:?}");
                    for line in &lines {
                        println!("gra3 {name} {repairs:?} {script:?}:   {line}");
                    }
                    let label = format!("{name} {repairs:?} {script:?}");
                    assert_eq!(at_end.len(), if corrected { 21 } else { 20 }, "{label}");
                    // gra3cam1 ends the contract either way (selector 2), its two lists alike.
                    assert_eq!(pay.selector, 2, "{label}");
                    assert_eq!(
                        pay.successors,
                        ["Sol1Cam1", "Mas5Cam1", "RanHCam1"],
                        "{label}"
                    );
                    let takes_bribe = corrected
                        && matches!(script, Gra3::DeserterAtAlpha | Gra3::DeserterAtAlphaClears);
                    match script {
                        _ if takes_bribe => {
                            assert!(matches!(ended, Some((_, Status::Failed))), "{label}");
                            assert_eq!(at_end[5], Status::Succeeded, "{label}: Nav Alpha");
                            assert_eq!(at_end[10], Status::Succeeded, "{label}");
                            assert_eq!(at_end[11], Status::Succeeded, "{label}: fails group 0");
                            assert_eq!(at_end[1], Status::Active, "{label}: never cleared");
                            assert!(lines[0].contains("MISSION FAILED"), "{lines:?}");
                            assert_eq!(pay.outcome_code, 3, "{label}");
                            assert_eq!(pay.compensation, 4_000_000, "{label}: award B");
                            assert_eq!(pay.objective_pay, 100_000, "{label}: record 10's rate");
                            assert!(
                                pay.shown
                                    .iter()
                                    .any(|(d, ok, _)| d == "Destroy Draconis Support" && *ok),
                                "{label}: {pay:?}"
                            );
                        }
                        Gra3::Loyal | Gra3::DeserterClears | Gra3::DeserterAtAlphaClears => {
                            assert!(matches!(ended, Some((_, Status::Succeeded))), "{label}");
                            assert!(lines[0].contains("MISSION SUCCESSFUL"), "{lines:?}");
                            assert_eq!(pay.compensation, 2_000_000, "{label}: award A");
                            assert_ne!(at_end[10], Status::Succeeded, "{label}");
                            if corrected && script == Gra3::DeserterClears {
                                assert_eq!(at_end[10], Status::Failed, "{label}: closed");
                                assert_eq!(at_end[20], Status::Succeeded, "{label}");
                            }
                        }
                        Gra3::DeserterKills => {
                            assert!(matches!(ended, Some((_, Status::Failed))), "{label}");
                            assert_eq!(at_end[1], Status::Failed);
                            assert_eq!(at_end[12], Status::Succeeded);
                            assert_eq!(pay.kills, 0, "{label}: the Draconis Mechs are no kill");
                            assert!(
                                lines
                                    .iter()
                                    .any(|l| l.contains("failed by the control group 0.12")),
                                "{lines:?}"
                            );
                            assert_eq!(pay.compensation, 4_000_000, "{label}: award B");
                        }
                        Gra3::DeserterAtAlpha => {
                            assert_eq!(ended, None, "{label}");
                            assert!(lines.is_empty(), "{lines:?}");
                            assert_eq!(at_end[1], Status::Active, "record 1 still holds the end");
                            assert_eq!(at_end[5], Status::Succeeded, "Nav Alpha reached");
                        }
                    }
                }
            }
        }
    }
}
