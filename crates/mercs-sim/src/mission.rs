//! Mission objectives: the clock they run on, when they activate, when they
//! expire, and how a star's result is aggregated from them.
//!
//! This is the spine of M4. It owns **timing, dependency and aggregation** and
//! nothing else — in particular it does not own the *predicates*. Whether a
//! bound target has been destroyed, reached or discovered is world knowledge,
//! and a caller supplies it per update as a [`TargetOutcome`]. That keeps the
//! kernel free of world queries and, more usefully, makes every rule here
//! testable without a world.
//!
//! Nothing here knows what an `MTBL` record is. A caller decodes one into a
//! [`MissionSpec`]; `mercs-assets::mission` is that caller.
//!
//! ## Two deadline comparisons, deliberately different
//!
//! The star deadline is `>=` and the objective deadline is strict. They are not
//! the same rule spelled two ways, and collapsing them shifts every
//! per-objective deadline by one mission second:
//!
//! ```text
//! star:      elapsed >= duration
//! objective: duration < elapsed
//! ```
//!
//! See `docs/behavior/mission-objective-timing.md`.

/// Ticks in one legacy mission second.
///
/// The mission clock is a **separate integer clock** derived from the absolute
/// tick counter, not a wall-clock second: at the 5,494-microsecond tick it runs
/// 0.562 percent fast. Displayed countdowns and completion timestamps use it,
/// so a reimplementation that used wall seconds would drift visibly over a
/// mission.
pub const MISSION_SECOND_TICKS: i32 = 181;

/// The whole-second mission clock.
///
/// Integer division, so activation and expiration are both quantised to it and
/// **no sub-second objective progress is retained**. That is the original's
/// behaviour and not a simplification.
#[must_use]
pub fn mission_seconds(absolute_ticks: i32) -> i32 {
    absolute_ticks / MISSION_SECOND_TICKS
}

/// Objective-kind mask bits, as recovered. Named for the operation each was
/// traced to perform, not for the original editor's labels, which are unknown.
pub mod kind {
    /// Target-status predicate, the same family as [`ALL_TARGETS_PASS`].
    pub const TARGET_STATUS: u32 = 0x00_0001;
    /// All bound targets pass the destruction/status test.
    pub const ALL_TARGETS_PASS: u32 = 0x00_0002;
    /// Preserve or protect bound targets.
    ///
    /// **The deadline means the opposite here.** For every other kind, running
    /// out of time is failure; for this one, surviving to the deadline is what
    /// success *is*. Treating expiry uniformly inverts 158 authored objectives.
    pub const PROTECT_TARGETS: u32 = 0x00_0004;
    /// All bound targets have been discovered by the group.
    pub const TARGETS_DISCOVERED: u32 = 0x00_0008;
    /// Bootstrap record. Its dependency expression is **always** eligible, and
    /// every observed group has one as its first record. 533 shipped records.
    ///
    /// **It completes with success the first time it is evaluated.** The evaluator
    /// has no arm for this kind, so it falls through the whole switch to the
    /// default tail — and the tail's success flag is initialised `true` and is only
    /// cleared by a per-target loop that no arm ran. A bootstrap therefore succeeds
    /// immediately, which is what starts every dependency chain in a mission.
    ///
    /// This is a property of the **default** rather than of the kind: any kind the
    /// switch does not name behaves the same way, which is also why
    /// [`ACTOR_POSITION_EFFECT`] completes immediately.
    pub const BOOTSTRAP: u32 = 0x00_0010;
    /// Group-wide discovery variant the runtime supports and no shipped record
    /// uses.
    pub const GROUP_DISCOVERY: u32 = 0x00_0020;
    /// The group's formation anchor reaches **every** bound target's proximity
    /// radius.
    ///
    /// The published description — "the player or a group actor reaches *a*
    /// bound target's proximity radius" — quantifies the observer rather than
    /// the target, and its arm loops every bound handle. See
    /// `docs/behavior/mission-objective-predicates.md`.
    ///
    /// It is also the one kind that asks something of the group as well as of
    /// the world: for a group that is **not the player's**, the arm requires the
    /// group's current objective index to be this record's. See
    /// [`MissionState::current_objective`].
    pub const REACH_TARGET: u32 = 0x00_0100;

    /// Timed order: **expiry is success**. 219 shipped records.
    ///
    /// One of four kinds — with [`TIMED_ORDER_B`], [`TIMED_ORDER_C`] and kind
    /// zero — that share a single arm of the evaluator and complete when their
    /// deadline expires. They ask no question of any bound target, so nothing a
    /// world can answer moves them; only the clock does.
    ///
    /// They also share the one condition that *blocks* completion: while the
    /// group's formation anchor carries destruction bit `0x02` and a module-scope
    /// flag is set, the arm returns without completing.
    pub const TIMED_ORDER_A: u32 = 0x00_0200;
    /// Timed order, as [`TIMED_ORDER_A`]. 190 shipped records.
    pub const TIMED_ORDER_B: u32 = 0x00_0400;
    /// Timed order, as [`TIMED_ORDER_A`]. 48 shipped records.
    pub const TIMED_ORDER_C: u32 = 0x00_0800;
    /// Actor-position effect or order, 8 shipped records. The evaluator has **no
    /// arm** for it, so it takes the default: see [`BOOTSTRAP`].
    pub const ACTOR_POSITION_EFFECT: u32 = 0x00_1000;

    /// Every kind that completes on its deadline rather than on a target.
    pub const TIMED_ORDER_MASK: u32 = TIMED_ORDER_A | TIMED_ORDER_B | TIMED_ORDER_C;

    /// The leave-area order: it **succeeds** once the group's anchor is outside
    /// every bound target's radius.
    ///
    /// Being inside one is not a violation, only an order not yet carried out.
    /// It has no arm of its own and reaches the tail like the target-driven
    /// kinds; what differs is that its per-target answer is negated.
    pub const LEAVE_AREA: u32 = 0x00_2000;

    /// Mark a target group successful.
    pub const CONTROL_GROUP_SUCCEEDS: u32 = 0x01_0000;
    /// Mark a target group failed.
    pub const CONTROL_GROUP_FAILS: u32 = 0x02_0000;
    /// Toggle a target objective's visibility.
    pub const CONTROL_TOGGLE_VISIBILITY: u32 = 0x04_0000;
    /// Mark a target objective failed.
    pub const CONTROL_OBJECTIVE_FAILS: u32 = 0x08_0000;
    /// Mark a target objective successful.
    pub const CONTROL_OBJECTIVE_SUCCEEDS: u32 = 0x10_0000;
    /// Reset a target group. Supported by the runtime, authored nowhere.
    pub const CONTROL_GROUP_RESETS: u32 = 0x20_0000;
    /// Reset a target objective. Supported by the runtime, authored nowhere.
    pub const CONTROL_OBJECTIVE_RESETS: u32 = 0x40_0000;

    /// Every control bit, for testing whether a record acts on another.
    pub const CONTROL_MASK: u32 = CONTROL_GROUP_SUCCEEDS
        | CONTROL_GROUP_FAILS
        | CONTROL_TOGGLE_VISIBILITY
        | CONTROL_OBJECTIVE_FAILS
        | CONTROL_OBJECTIVE_SUCCEEDS
        | CONTROL_GROUP_RESETS
        | CONTROL_OBJECTIVE_RESETS;

    /// The whole upper halfword of a kind mask.
    ///
    /// The scan that picks a group's current objective skips a record carrying
    /// **any** bit here, which is broader than the seven defined bits of
    /// [`CONTROL_MASK`]. The two agree on every shipped record — nothing else in
    /// the upper halfword is authored — but the recovered test is the halfword,
    /// so that is what is written. See [`MissionState::current_objective`].
    pub const CONTROL_HALF: u32 = 0xffff_0000;
}

/// What a dependency waits for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Relation {
    /// Complete, whether successful or failed.
    Complete,
    Succeeded,
    Failed,
}

/// How a record's dependencies combine.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DependencyMode {
    /// Mode zero: any listed dependency being true activates the record.
    Any,
    /// Mode one: all of them must be.
    All,
}

/// Whether an objective counts toward its star's result.
///
/// Only [`Requirement::Mandatory`] does. The other two are serialized, are
/// carried here, and are deliberately **not** aggregated — dropping them would
/// lose information a debrief needs, and aggregating them would change every
/// mission's outcome.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Requirement {
    Mandatory,
    Optional,
    Neither,
}

/// A reference to another record, by group and index.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Reference {
    pub group: u8,
    pub record: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Dependency {
    pub relation: Relation,
    pub reference: Reference,
}

/// One objective, as plain data.
#[derive(Debug, Clone, PartialEq)]
pub struct ObjectiveSpec {
    pub kind_mask: u32,
    pub visible: bool,
    pub dependency_mode: DependencyMode,
    /// Evaluation stops at the first unused entry, so a caller must truncate
    /// there rather than passing the whole eight-slot array.
    pub dependencies: Vec<Dependency>,
    /// Zero or negative means no deadline.
    pub deadline_seconds: i32,
    pub requirement: Requirement,
    /// The record a control objective acts on, if it is one.
    pub control_target: Option<Reference>,
    /// How many of a group's available actors this record may assign to one of its
    /// bound targets.
    ///
    /// **Zero means the complete available count**, which is the record's own rule
    /// rather than a default chosen here. Read by the AI's work-assignment path and
    /// by nothing in the objective evaluator, which is why it sat unread until the
    /// state machine was wired.
    pub actor_limit: u8,
    /// The record's assignment mode, `MTBL` `+0x31` (0, 1 or 2), which the
    /// materialiser `0x1003FCA0` copies to the runtime record's `+0xB7`.
    ///
    /// **It is what keeps an actor on its errand.** Both order paths turn it
    /// into the actor's order flags through `0x1000BD7E` — 1 sets `0x2`, 2
    /// sets `0x1` — and either bit switches the reactive search off
    /// (`0x10009B73`). See [`crate::ai::classic_record_order_flags`].
    pub assignment_mode: u8,
}

impl ObjectiveSpec {
    #[must_use]
    pub fn is_control(&self) -> bool {
        self.kind_mask & kind::CONTROL_MASK != 0
    }

    /// Whether running out of time is success rather than failure.
    ///
    /// True only for the protect kind, where surviving the deadline is the
    /// objective. Recovered as "deadline and destruction select success or
    /// failure" for that mask; the direction is the only reading that makes a
    /// protect objective completable.
    #[must_use]
    pub fn expiry_succeeds(&self) -> bool {
        self.kind_mask & (kind::PROTECT_TARGETS | kind::TIMED_ORDER_MASK) != 0
            || self.kind_mask == 0
    }

    /// Whether this objective completes with success the first time it is
    /// evaluated, without asking anything of a target or of the clock.
    ///
    /// This is the evaluator's **default** arm, and it is load-bearing rather than
    /// defensive. The switch has no case for the bootstrap kind or for
    /// [`kind::ACTOR_POSITION_EFFECT`], so both fall through to a tail whose
    /// success flag was initialised `true` and is only cleared by a per-target loop
    /// no arm ran. Every group's first record is a bootstrap, so leaving an
    /// unhandled kind pending deadlocks all 533 of them and no mission in the
    /// archive can start.
    ///
    /// A control record is excluded because it has its own arms — seven of them,
    /// one per control bit, each of which completes the record itself as part of
    /// applying the operation; see [`MissionState::apply_control`]. A kind
    /// carrying any target-driven, protect or timed-order bit is excluded because
    /// those arms run. What is left is exactly the kinds the switch does not name.
    #[must_use]
    pub fn resolves_on_first_evaluation(&self) -> bool {
        const ANSWERED_BY_AN_ARM: u32 = kind::TARGET_STATUS
            | kind::ALL_TARGETS_PASS
            | kind::PROTECT_TARGETS
            | kind::TARGETS_DISCOVERED
            | kind::GROUP_DISCOVERY
            | kind::REACH_TARGET
            | kind::LEAVE_AREA
            | kind::TIMED_ORDER_MASK
            | kind::CONTROL_MASK;
        self.kind_mask != 0 && self.kind_mask & ANSWERED_BY_AN_ARM == 0
    }
}

/// One star: a group of objectives with its own deadline.
#[derive(Debug, Clone, PartialEq)]
pub struct StarSpec {
    pub group_index: i32,
    /// Zero or negative means no deadline.
    pub deadline_seconds: i32,
    pub objectives: Vec<ObjectiveSpec>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MissionSpec {
    pub stars: Vec<StarSpec>,
}

/// Where an objective or star has got to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    /// Its dependency expression has not yet been satisfied.
    Pending,
    /// Activated, and running.
    Active,
    Succeeded,
    Failed,
    /// Ran out of time. Kept apart from [`Status::Failed`] because a star
    /// records a timeout distinctly, and because a debrief that could not tell
    /// the two apart would be reporting less than the engine knows.
    TimedOut,
}

impl Status {
    #[must_use]
    pub fn is_terminal(self) -> bool {
        matches!(self, Status::Succeeded | Status::Failed | Status::TimedOut)
    }

    /// Whether a dependency with [`Relation::Succeeded`] is satisfied by it.
    #[must_use]
    pub fn is_success(self) -> bool {
        self == Status::Succeeded
    }

    /// A timeout counts as failure for dependency purposes: the objective did
    /// not achieve what it named, and a `F` dependency waiting on it would
    /// otherwise hang for the rest of the mission.
    #[must_use]
    pub fn is_failure(self) -> bool {
        matches!(self, Status::Failed | Status::TimedOut)
    }
}

/// What the world says about an objective's bound targets this update.
///
/// Supplied per objective by a caller, because it is world knowledge. The
/// kernel decides *when* the answer matters; the world decides what it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TargetOutcome {
    /// Nothing decisive yet.
    #[default]
    Pending,
    /// The objective's predicate is satisfied — targets destroyed, reached or
    /// discovered, as its kind requires.
    Satisfied,
    /// The predicate can no longer be satisfied — a protected target destroyed,
    /// a leave-area order violated.
    Violated,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ObjectiveState {
    pub status: Status,
    pub visible: bool,
    /// Mission second the objective activated on, once it has.
    pub activated_seconds: Option<i32>,
    /// Mission second it became terminal on.
    pub completed_seconds: Option<i32>,
}

impl ObjectiveState {
    fn new(visible: bool) -> Self {
        Self {
            status: Status::Pending,
            visible,
            activated_seconds: None,
            completed_seconds: None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StarState {
    pub status: Status,
    pub started_seconds: i32,
    pub completed_seconds: Option<i32>,
}

/// A control operation one objective performed on another.
///
/// Reported rather than only applied, so a caller can present it and a test can
/// assert the chain rather than only its result.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ControlEvent {
    pub source: Reference,
    pub target: Reference,
    pub kind_mask: u32,
}

/// What one update changed.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct MissionUpdate {
    pub activated: Vec<Reference>,
    pub completed: Vec<Reference>,
    pub controls: Vec<ControlEvent>,
    /// Stars that became terminal this update.
    pub stars_completed: Vec<i32>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MissionState {
    pub spec: MissionSpec,
    pub stars: Vec<StarState>,
    /// Per star, per objective.
    pub objectives: Vec<Vec<ObjectiveState>>,
    /// The mission second the last update ran at.
    pub seconds: i32,
    /// Which group is the player's, if the caller knows.
    ///
    /// **The mission ends when this group resolves**, not when every group does.
    /// The other groups hold the AI's orders, and most of them cannot finish: a
    /// shipped enemy group's mandatory objective is typically "destroy the
    /// player's star", which stays active for as long as the player is alive. A
    /// mission that waited for all of them would never end even after it was won.
    ///
    /// `None` falls back to "every star", which is what a table examined outside
    /// a mission has to mean.
    pub player_group: Option<i32>,
    /// Per star: the record the group is currently carrying out, if any.
    ///
    /// Recomputed at the end of **every** group's pass as the first record whose
    /// dependency expression passes and whose kind carries no bit in
    /// [`kind::CONTROL_HALF`] — the first non-control record that is eligible,
    /// which is not the same as the first one that is *active*. A group with no
    /// such record holds `None`, which the original spells `-1`.
    ///
    /// Only one thing reads it: the reach kind's sequencing gate, which is why a
    /// non-player group cannot satisfy a reach objective out of turn. Because it
    /// is recomputed *after* the pass, a pass reads the value the previous pass
    /// left — and the **first** pass reads what mission load left, which is
    /// index `0` rather than `None`. That is the loader's store, not an
    /// initialiser's default, and it is why record 0 being a bootstrap in every
    /// shipped group makes the difference unobservable on the archive.
    pub current_objective: Vec<Option<usize>>,
    /// Records shown on the pass they fail, hidden while they hold: a
    /// correction above both builds, which never show a hidden record that
    /// fails (wave 5's G14, [`crate::hidden_failures`]). Empty unless a
    /// caller names one.
    pub shown_on_failure: Vec<Reference>,
}

impl MissionState {
    #[must_use]
    pub fn new(spec: MissionSpec, start_seconds: i32) -> Self {
        let stars = spec
            .stars
            .iter()
            .map(|_| StarState {
                status: Status::Active,
                started_seconds: start_seconds,
                completed_seconds: None,
            })
            .collect();
        let objectives = spec
            .stars
            .iter()
            .map(|star| {
                star.objectives
                    .iter()
                    .map(|objective| ObjectiveState::new(objective.visible))
                    .collect()
            })
            .collect();
        // Index `0`, not `None`: the `MTBL` loader stores zero into the group's
        // current-objective slot as the last thing it does, and the first pass
        // reads that before recomputing anything. See
        // [`Self::current_objective`].
        let current_objective = spec.stars.iter().map(|_| Some(0)).collect();
        Self {
            spec,
            stars,
            objectives,
            seconds: start_seconds,
            player_group: None,
            current_objective,
            shown_on_failure: Vec::new(),
        }
    }

    /// Name the player's group, which is what decides when the mission is over.
    #[must_use]
    pub fn for_player_group(mut self, group: i32) -> Self {
        self.player_group = Some(group);
        self
    }

    /// The index of the player's star, if one was named and is present.
    #[must_use]
    pub fn player_star(&self) -> Option<usize> {
        let group = self.player_group?;
        self.spec.stars.iter().position(|s| s.group_index == group)
    }

    fn find(&self, reference: Reference) -> Option<(usize, usize)> {
        let star = self
            .spec
            .stars
            .iter()
            .position(|s| s.group_index == reference.group as i32)?;
        let objective = (reference.record as usize)
            .lt(&self.spec.stars[star].objectives.len())
            .then_some(reference.record as usize)?;
        Some((star, objective))
    }

    fn status_of(&self, reference: Reference) -> Option<Status> {
        let (star, objective) = self.find(reference)?;
        Some(self.objectives[star][objective].status)
    }

    /// Whether an objective's dependency expression is currently satisfied.
    ///
    /// The bootstrap kind bypasses the expression entirely, which is why every
    /// observed group has one: without it nothing in a group could ever
    /// activate, since every dependency refers to another record.
    ///
    /// An unresolvable reference is treated as **not satisfied** rather than as
    /// an error. A mission whose table names a group that did not load should
    /// stall that branch, not refuse to run.
    #[must_use]
    pub fn dependencies_satisfied(&self, spec: &ObjectiveSpec) -> bool {
        if spec.kind_mask & kind::BOOTSTRAP != 0 {
            return true;
        }
        if spec.dependencies.is_empty() {
            // No expression and no bootstrap bit. Mode `All` over an empty set
            // is vacuously true, which would activate the record immediately;
            // mode `Any` over an empty set is false. Both readings are
            // defensible and the corpus does not exercise it, so the
            // conservative one is taken and the record stays pending.
            return false;
        }
        let satisfied = |dependency: &Dependency| match self.status_of(dependency.reference) {
            Some(status) => match dependency.relation {
                Relation::Complete => status.is_terminal(),
                Relation::Succeeded => status.is_success(),
                Relation::Failed => status.is_failure(),
            },
            None => false,
        };
        match spec.dependency_mode {
            DependencyMode::Any => spec.dependencies.iter().any(satisfied),
            DependencyMode::All => spec.dependencies.iter().all(satisfied),
        }
    }

    /// Advance the mission to `absolute_ticks`.
    ///
    /// `outcome` answers, for a given star and objective index, what the world
    /// says about that objective's bound targets. It is called only for
    /// objectives that are active, so a caller need not evaluate predicates for
    /// records that have not started.
    ///
    /// The pass follows the recovered ordering, which is **per star**: evaluate
    /// every one of that star's objectives in record order, then aggregate that
    /// star's result, then move to the next star. A control record therefore
    /// takes effect the instant its own record is visited, and a record visited
    /// later in the same pass sees it.
    ///
    /// **Every record is evaluated, including those of a star that has already
    /// resolved.** The original gates only the aggregation on the group still
    /// running, so a control record in a finished group still acts on the group
    /// or objective it names.
    pub fn update<F>(&mut self, absolute_ticks: i32, mut outcome: F) -> MissionUpdate
    where
        F: FnMut(usize, usize) -> TargetOutcome,
    {
        let mut result = MissionUpdate::default();
        self.seconds = mission_seconds(absolute_ticks);
        let now = self.seconds;

        for star in 0..self.spec.stars.len() {
            for index in 0..self.spec.stars[star].objectives.len() {
                self.update_objective(star, index, now, &mut outcome, &mut result);
            }
            if !self.stars[star].status.is_terminal() {
                if let Some(status) = self.star_result(star, now) {
                    self.stars[star].status = status;
                    self.stars[star].completed_seconds = Some(now);
                    result
                        .stars_completed
                        .push(self.spec.stars[star].group_index);
                }
            }
            // Last, and for every group whether it resolved or not: the group's
            // current objective. It is recomputed after the pass, so the value a
            // pass reads is the one the previous pass left.
            self.current_objective[star] = self.eligible_objective(star);
        }
        // **A record named to be shown when it fails**, on the pass it does
        // (G14's correction; both builds keep it hidden).
        for reference in self.shown_on_failure.clone() {
            if let Some((star, index)) = self.find(reference) {
                let state = &mut self.objectives[star][index];
                if state.status.is_failure() {
                    state.visible = true;
                }
            }
        }
        result
    }

    /// The first record of a star that the group could be carrying out.
    ///
    /// Three tests, and **the first of them is the one a summary drops**:
    ///
    /// 1. the record is not already terminal;
    /// 2. its dependency expression passes, which a bootstrap bypasses; and
    /// 3. its kind carries no bit in [`kind::CONTROL_HALF`].
    ///
    /// The recovered eligibility test answers *no* for a record at status `5` or
    /// `6` before it looks at anything else, and leaving that out is not a
    /// rounding error: every group's record 0 is a bootstrap, and a bootstrap's
    /// expression passes unconditionally and forever. A scan without the terminal
    /// test therefore answers `0` for the whole mission, which pins the reach
    /// gate shut and makes all 483 shipped reach objectives of every non-player
    /// group permanently unsatisfiable. It is the succeeded bootstrap dropping
    /// out that lets the index advance at all.
    ///
    /// Note it is still not "the first *active* record": a pending record whose
    /// expression has come true answers here on the same pass it activates.
    #[must_use]
    fn eligible_objective(&self, star: usize) -> Option<usize> {
        (0..self.spec.stars[star].objectives.len()).find(|index| {
            let spec = &self.spec.stars[star].objectives[*index];
            !self.objectives[star][*index].status.is_terminal()
                && self.dependencies_satisfied(spec)
                && spec.kind_mask & kind::CONTROL_HALF == 0
        })
    }

    /// Whether the reach kind's sequencing gate holds this record back.
    ///
    /// A reach objective of a group that is **not the player's** additionally
    /// requires the group's current objective index to be this record's, so a
    /// lance cannot satisfy a waypoint it has not been ordered to yet even by
    /// standing on it. The player's own group is exempt, which is why a player
    /// reaching a marker early still completes the objective.
    ///
    /// The gate is ANDed into the target flag **before** the per-target loop, and
    /// the original's `&&` is short-circuiting, so a gated record does not call
    /// the proximity predicate at all. That is the reason to answer this question
    /// before asking the world rather than after: the predicate's marker arm is
    /// the only writer of a discovery bit, and a gated reach objective must not
    /// discover its markers.
    ///
    /// **One divergence, stated, and it is unreachable.** The recovered condition
    /// compares against a global that always holds a group, so every group is
    /// either the player's or gated. [`Self::player_group`] can be `None` — a
    /// table examined outside a mission — and there the gate applies to nothing,
    /// because a gate defined relative to the player's group cannot be evaluated
    /// without one. Naming the group with [`Self::for_player_group`] is what
    /// reproduces the original. No shipped reach objective is in a scene that
    /// nominates no player group, so the choice costs nothing on the archive;
    /// `the_reach_sequencing_gate_governs_shipped_objectives` is the count.
    ///
    /// That count is also what says the gate is worth having: of 483 shipped
    /// reach objectives, **137 across 35 scenes** are sequenced by it and 346 are
    /// the player's own and exempt.
    ///
    /// The recovered arm carries a second condition, `DAT_100a6c3c == 0`, which
    /// selects the single-player proximity predicate over the networked one. The
    /// networked path is not traced anywhere in this kernel, so it is not a
    /// condition here.
    #[must_use]
    fn reach_sequencing_blocks(&self, star: usize, index: usize, spec: &ObjectiveSpec) -> bool {
        if spec.kind_mask & kind::REACH_TARGET == 0 {
            return false;
        }
        let Some(player) = self.player_group else {
            return false;
        };
        if self.spec.stars[star].group_index == player {
            return false;
        }
        self.current_objective[star] != Some(index)
    }

    fn update_objective<F>(
        &mut self,
        star: usize,
        index: usize,
        now: i32,
        outcome: &mut F,
        result: &mut MissionUpdate,
    ) where
        F: FnMut(usize, usize) -> TargetOutcome,
    {
        let spec = self.spec.stars[star].objectives[index].clone();
        let reference = Reference {
            group: self.spec.stars[star].group_index as u8,
            record: index as u8,
        };

        if self.objectives[star][index].status == Status::Pending {
            // Activation is not a property of existing in the mission data. On
            // the **first** update for which the expression is satisfied, the
            // current mission second is stored.
            if !self.dependencies_satisfied(&spec) {
                return;
            }
            self.objectives[star][index].status = Status::Active;
            self.objectives[star][index].activated_seconds = Some(now);
            result.activated.push(reference);
        }

        if self.objectives[star][index].status != Status::Active {
            return;
        }

        // The evaluator's default arm, before anything else asks a question. A kind
        // its switch does not name completes with success on this, its first
        // evaluation, and the bootstrap record every group begins with is one.
        if spec.resolves_on_first_evaluation() {
            self.objectives[star][index].status = Status::Succeeded;
            self.objectives[star][index].completed_seconds = Some(now);
            result.completed.push(reference);
            return;
        }

        // The control arm, and it is a **second** way an objective completes
        // without a target or a clock. A control record asks nothing of any
        // bound target and carries no deadline it could expire on: each of the
        // seven control bits has its own arm, and every one of them performs the
        // operation and then marks the control record itself successful in the
        // same step.
        //
        // The one thing that stops it is the operation not applying — an
        // unresolvable reference, or a target objective that has already
        // finished. Then the record stays **active** and is retried on the next
        // pass, which is what the original does rather than failing it.
        if spec.is_control() {
            let Some(target) = spec.control_target else {
                return;
            };
            let event = ControlEvent {
                source: reference,
                target,
                kind_mask: spec.kind_mask,
            };
            if self.apply_control(event, now, result) {
                self.objectives[star][index].status = Status::Succeeded;
                self.objectives[star][index].completed_seconds = Some(now);
                result.completed.push(reference);
                result.controls.push(event);
            }
            return;
        }

        // The reach kind's sequencing gate, which is part of the target flag
        // rather than a separate status: a gated record is not asked of the world
        // at all, and it still expires on its deadline like any other.
        let world = if self.reach_sequencing_blocks(star, index, &spec) {
            TargetOutcome::Pending
        } else {
            outcome(star, index)
        };

        // The predicate first, then the deadline. A target destroyed on the
        // same update the deadline elapses resolves as the predicate says: it
        // happened, and the deadline is what happens when nothing did.
        let terminal = match world {
            TargetOutcome::Satisfied => Some(Status::Succeeded),
            TargetOutcome::Violated => Some(Status::Failed),
            TargetOutcome::Pending => {
                let activated = self.objectives[star][index]
                    .activated_seconds
                    .unwrap_or(now);
                if expired(spec.deadline_seconds, now - activated) {
                    Some(if spec.expiry_succeeds() {
                        Status::Succeeded
                    } else {
                        Status::TimedOut
                    })
                } else {
                    None
                }
            }
        };

        let Some(status) = terminal else { return };
        self.objectives[star][index].status = status;
        self.objectives[star][index].completed_seconds = Some(now);
        result.completed.push(reference);
    }

    /// Perform one control operation, reporting whether it applied.
    ///
    /// The return value is what completes the control record that issued it:
    /// each arm of the original performs its operation and marks its own record
    /// successful **inside the same guard**, so an operation that does not apply
    /// leaves the record running. There are only two ways it does not apply, and
    /// they differ by arm:
    ///
    /// - the reference does not resolve, for every arm; and
    /// - the target objective is already terminal, for the two arms that set an
    ///   objective's status. Those two refuse to overwrite a finished record and
    ///   so never complete themselves — a control record whose target beat it to
    ///   a result is retried for the rest of the mission.
    ///
    /// The two **group**-status arms carry no such test and overwrite a group
    /// that has already resolved.
    /// **Reset group `group`'s star**: active again from `now`, every
    /// objective as at the start. The control kind's arm
    /// ([`kind::CONTROL_GROUP_RESETS`]) and a net game's respawn
    /// ([`Self::reset_group`]). `false` when no star is the group's.
    fn reset_star(&mut self, group: i32, now: i32) -> bool {
        let Some(star) = self.spec.stars.iter().position(|s| s.group_index == group) else {
            return false;
        };
        self.stars[star] = StarState {
            status: Status::Active,
            started_seconds: now,
            completed_seconds: None,
        };
        for index in 0..self.objectives[star].len() {
            let visible = self.spec.stars[star].objectives[index].visible;
            self.objectives[star][index] = ObjectiveState::new(visible);
        }
        true
    }

    /// **A net game's respawn resets its group's objectives** (`0x1005200A`,
    /// `docs/behavior/netmech.md`): group `group`'s star active again from
    /// the mission's current second, every objective as at the start, as
    /// the control kind's group reset does. `false` when no star is the
    /// group's.
    pub fn reset_group(&mut self, group: i32) -> bool {
        self.reset_star(group, self.seconds)
    }

    fn apply_control(&mut self, event: ControlEvent, now: i32, result: &mut MissionUpdate) -> bool {
        let mask = event.kind_mask;
        if mask & (kind::CONTROL_GROUP_SUCCEEDS | kind::CONTROL_GROUP_FAILS) != 0 {
            let status = if mask & kind::CONTROL_GROUP_SUCCEEDS != 0 {
                Status::Succeeded
            } else {
                Status::Failed
            };
            let Some(star) = self
                .spec
                .stars
                .iter()
                .position(|s| s.group_index == event.target.group as i32)
            else {
                return false;
            };
            let was_terminal = self.stars[star].status.is_terminal();
            self.stars[star].status = status;
            self.stars[star].completed_seconds = Some(now);
            if !was_terminal {
                result
                    .stars_completed
                    .push(self.spec.stars[star].group_index);
            }
            return true;
        }
        if mask & kind::CONTROL_GROUP_RESETS != 0 {
            return self.reset_star(event.target.group as i32, now);
        }

        let Some((star, index)) = self.find(event.target) else {
            return false;
        };
        if mask & kind::CONTROL_TOGGLE_VISIBILITY != 0 {
            self.objectives[star][index].visible = !self.objectives[star][index].visible;
            return true;
        }
        if mask & kind::CONTROL_OBJECTIVE_RESETS != 0 {
            let visible = self.spec.stars[star].objectives[index].visible;
            self.objectives[star][index] = ObjectiveState::new(visible);
            return true;
        }
        let status = if mask & kind::CONTROL_OBJECTIVE_SUCCEEDS != 0 {
            Status::Succeeded
        } else if mask & kind::CONTROL_OBJECTIVE_FAILS != 0 {
            Status::Failed
        } else {
            return false;
        };
        if self.objectives[star][index].status.is_terminal() {
            return false;
        }
        self.objectives[star][index].status = status;
        self.objectives[star][index].completed_seconds = Some(now);
        result.completed.push(event.target);
        true
    }

    /// A star's result, or `None` if it is still running.
    ///
    /// Aggregated from objectives serialized **mandatory** and from those
    /// alone. Optional and neither are carried and reported but take no part:
    /// aggregating them would change the outcome of every mission that has one.
    fn star_result(&self, star: usize, now: i32) -> Option<Status> {
        let spec = &self.spec.stars[star];
        let states = &self.objectives[star];
        let mandatory: Vec<usize> = spec
            .objectives
            .iter()
            .enumerate()
            .filter(|(_, objective)| objective.requirement == Requirement::Mandatory)
            .map(|(index, _)| index)
            .collect();

        if mandatory
            .iter()
            .any(|index| states[*index].status.is_failure())
        {
            return Some(Status::Failed);
        }
        if !mandatory.is_empty()
            && mandatory
                .iter()
                .all(|index| states[*index].status == Status::Succeeded)
        {
            return Some(Status::Succeeded);
        }
        // The star deadline is `>=`, unlike the objective's. One second of
        // difference, on every star in the game.
        let elapsed = now - self.stars[star].started_seconds;
        if spec.deadline_seconds > 0 && elapsed >= spec.deadline_seconds {
            return Some(Status::TimedOut);
        }
        None
    }

    /// Whether the mission is over.
    ///
    /// **The player's star decides it** when [`Self::player_group`] names one:
    /// the recovered group loop latches the end-of-mission handoff on the pass
    /// where the player's group is no longer running, and takes no interest in
    /// any other group's status. Without a named player group this falls back to
    /// "every star has finished".
    #[must_use]
    pub fn complete(&self) -> bool {
        match self.player_star() {
            Some(star) => self.stars[star].status.is_terminal(),
            None => self.stars.iter().all(|star| star.status.is_terminal()),
        }
    }

    /// The mission result.
    ///
    /// The player's star's own status, when one is named — a star that timed out
    /// is reported as having timed out rather than being flattened into failure,
    /// because a debrief distinguishes them. Otherwise the conservative
    /// all-stars reading: successful only if none of them failed.
    ///
    /// `None` while the mission is still running.
    #[must_use]
    pub fn outcome(&self) -> Option<Status> {
        if !self.complete() {
            return None;
        }
        if let Some(star) = self.player_star() {
            return Some(self.stars[star].status);
        }
        if self.stars.iter().any(|star| star.status.is_failure()) {
            Some(Status::Failed)
        } else {
            Some(Status::Succeeded)
        }
    }
}

/// Whether a star can reach a terminal state on its own.
///
/// A star resolves by aggregating its **mandatory** objectives or by running
/// out of time. One with neither holds only optional and control records and
/// runs until something outside it acts — which may be correct authoring, since
/// a control group can be resolved by another group's control record, but is
/// also what an unfinishable mission looks like.
///
/// Structural, so it can be checked against an authored table without running
/// it. That is the point: a mission that cannot be completed should be
/// detectable before a 30-minute soak discovers it.
#[must_use]
pub fn can_resolve(star: &StarSpec) -> bool {
    star.deadline_seconds > 0
        || star
            .objectives
            .iter()
            .any(|objective| objective.requirement == Requirement::Mandatory)
}

/// The per-objective expiration predicate, spelled the way it was recovered.
///
/// ```text
/// configured_duration_seconds < mission_seconds - activation_seconds
/// ```
///
/// **Strict.** An objective with duration `D` is not expired at elapsed `D`; it
/// first expires at `D + 1`. The star-level comparison is `>=` and expires at
/// `D`. Writing them as one shared helper is how the difference gets lost.
#[must_use]
pub fn expired(duration_seconds: i32, elapsed_seconds: i32) -> bool {
    duration_seconds > 0 && duration_seconds < elapsed_seconds
}

#[cfg(test)]
mod tests {
    use super::*;

    fn objective(kind_mask: u32, requirement: Requirement) -> ObjectiveSpec {
        ObjectiveSpec {
            kind_mask,
            visible: true,
            dependency_mode: DependencyMode::All,
            dependencies: Vec::new(),
            deadline_seconds: 0,
            requirement,
            control_target: None,
            actor_limit: 0,
            assignment_mode: 0,
        }
    }

    fn bootstrap() -> ObjectiveSpec {
        objective(kind::BOOTSTRAP, Requirement::Neither)
    }

    fn star(group: i32, objectives: Vec<ObjectiveSpec>) -> StarSpec {
        StarSpec {
            group_index: group,
            deadline_seconds: 0,
            objectives,
        }
    }

    fn mission(stars: Vec<StarSpec>) -> MissionState {
        MissionState::new(MissionSpec { stars }, 0)
    }

    /// The clock is integer division by 181, and the whole point is that it is
    /// quantised: no sub-second progress is retained anywhere.
    #[test]
    fn the_mission_clock_is_whole_seconds_of_one_hundred_and_eighty_one_ticks() {
        assert_eq!(mission_seconds(0), 0);
        assert_eq!(mission_seconds(180), 0);
        assert_eq!(mission_seconds(181), 1);
        assert_eq!(mission_seconds(361), 1);
        assert_eq!(mission_seconds(362), 2);
    }

    /// The two deadline comparisons differ by exactly one second, and that is
    /// the assertion. A shared helper is how the difference gets lost.
    #[test]
    fn an_objective_deadline_is_strict_where_a_star_deadline_is_not() {
        // Objective: duration 10 is not expired at elapsed 10.
        assert!(!expired(10, 9));
        assert!(!expired(10, 10), "the objective comparison is strict");
        assert!(expired(10, 11));
        // No deadline configured.
        assert!(!expired(0, 1_000));
        assert!(!expired(-1, 1_000));

        // Star: the same duration times out a second earlier. Driven through
        // the real update rather than a second helper, so the two rules are
        // compared as they are actually used.
        let mut m = mission(vec![StarSpec {
            deadline_seconds: 10,
            ..star(
                0,
                vec![objective(kind::ALL_TARGETS_PASS, Requirement::Mandatory)],
            )
        }]);
        m.update(10 * MISSION_SECOND_TICKS - 1, |_, _| TargetOutcome::Pending);
        assert_eq!(m.stars[0].status, Status::Active, "not yet at elapsed 9");
        m.update(10 * MISSION_SECOND_TICKS, |_, _| TargetOutcome::Pending);
        assert_eq!(
            m.stars[0].status,
            Status::TimedOut,
            "the star comparison is >=, so it expires at elapsed 10"
        );
    }

    /// An objective's clock starts when it activates, not when the mission
    /// does. An objective that activates late must get its whole duration.
    #[test]
    fn an_objective_deadline_runs_from_activation_and_not_from_mission_start() {
        // The gate has to be a record that can be *held*, which a bootstrap cannot:
        // it succeeds the instant it is evaluated. So the bootstrap starts the chain
        // and a drivable source is the gate.
        let mut waiting = objective(kind::ALL_TARGETS_PASS, Requirement::Mandatory);
        waiting.deadline_seconds = 5;
        waiting.dependencies = vec![Dependency {
            relation: Relation::Succeeded,
            reference: Reference {
                group: 0,
                record: 1,
            },
        }];
        let mut m = mission(vec![star(
            0,
            vec![bootstrap(), drivable_source(0), waiting],
        )]);

        // Hold the gate open for 20 seconds, then let it succeed.
        for second in 0..20 {
            m.update(second * MISSION_SECOND_TICKS, |_, _| TargetOutcome::Pending);
        }
        assert_eq!(m.objectives[0][2].status, Status::Pending);
        m.update(20 * MISSION_SECOND_TICKS, |_, index| {
            if index == 1 {
                TargetOutcome::Satisfied
            } else {
                TargetOutcome::Pending
            }
        });
        assert_eq!(m.objectives[0][2].activated_seconds, Some(20));

        // Its five seconds start now, not at mission start.
        m.update(25 * MISSION_SECOND_TICKS, |_, _| TargetOutcome::Pending);
        assert_eq!(m.objectives[0][2].status, Status::Active, "elapsed 5");
        m.update(26 * MISSION_SECOND_TICKS, |_, _| TargetOutcome::Pending);
        assert_eq!(m.objectives[0][2].status, Status::TimedOut);
    }

    /// A dependency source a test can drive: it activates on the bootstrap at
    /// record 0 and resolves on its own predicate.
    ///
    /// A `bootstrap()` cannot serve as one any more, and that is the recovered
    /// behaviour rather than an inconvenience: a bootstrap succeeds the instant it
    /// is evaluated, so two of them cannot be made to differ.
    fn drivable_source(record: u8) -> ObjectiveSpec {
        let mut source = objective(kind::ALL_TARGETS_PASS, Requirement::Neither);
        source.dependencies = vec![Dependency {
            relation: Relation::Succeeded,
            reference: Reference { group: 0, record },
        }];
        source
    }

    #[test]
    fn the_bootstrap_kind_activates_without_a_dependency_expression() {
        let mut m = mission(vec![star(0, vec![bootstrap()])]);
        m.update(0, |_, _| TargetOutcome::Pending);
        assert_eq!(m.objectives[0][0].activated_seconds, Some(0));
        // It activates *and* succeeds on the same update. The evaluator has no arm
        // for this kind, so it takes the default, whose success flag was never
        // cleared. This test previously asserted `Active`, which is what the kernel
        // did before the default arm was recovered — and it is why nothing in a
        // mission could ever start.
        assert_eq!(m.objectives[0][0].status, Status::Succeeded);
        assert_eq!(m.objectives[0][0].completed_seconds, Some(0));
    }

    /// The default arm is the one every mission depends on, and it must not be
    /// mistaken for a defensive fallback.
    ///
    /// A bootstrap asks nothing of a target and has no deadline, so under any
    /// reading that leaves an unhandled kind pending it never resolves — and since
    /// every one of the archive's 533 groups begins with one, nothing dependent on
    /// it ever activates. The star below has a mandatory objective gated on the
    /// bootstrap succeeding, and it can only resolve because the bootstrap does.
    #[test]
    fn a_bootstrap_lets_the_objective_depending_on_it_activate() {
        let mut gated = objective(kind::ALL_TARGETS_PASS, Requirement::Mandatory);
        gated.dependencies = vec![Dependency {
            relation: Relation::Succeeded,
            reference: Reference {
                group: 0,
                record: 0,
            },
        }];
        let mut m = mission(vec![star(0, vec![bootstrap(), gated])]);

        m.update(0, |_, _| TargetOutcome::Pending);
        assert_eq!(m.objectives[0][0].status, Status::Succeeded);

        m.update(181, |_, _| TargetOutcome::Pending);
        assert_eq!(
            m.objectives[0][1].status,
            Status::Active,
            "the gated objective should have activated once the bootstrap succeeded"
        );

        m.update(362, |_, _| TargetOutcome::Satisfied);
        assert_eq!(m.objectives[0][1].status, Status::Succeeded);
        assert!(
            m.stars[0].status.is_success(),
            "the star should resolve; status {:?}",
            m.stars[0].status
        );
    }

    /// A timed order succeeds when its deadline expires, sharing that arm with
    /// kind zero. Nothing about a target moves it.
    #[test]
    fn a_timed_order_succeeds_on_expiry() {
        for kind_mask in [
            kind::TIMED_ORDER_A,
            kind::TIMED_ORDER_B,
            kind::TIMED_ORDER_C,
            0,
        ] {
            let mut timed = objective(kind_mask, Requirement::Mandatory);
            timed.kind_mask = kind_mask;
            timed.deadline_seconds = 5;
            timed.dependencies = vec![Dependency {
                relation: Relation::Succeeded,
                reference: Reference {
                    group: 0,
                    record: 0,
                },
            }];
            let mut m = mission(vec![star(0, vec![bootstrap(), timed])]);
            m.update(0, |_, _| TargetOutcome::Pending);
            m.update(181, |_, _| TargetOutcome::Pending);
            assert_eq!(
                m.objectives[0][1].status,
                Status::Active,
                "kind {kind_mask:#06x} should still be running before its deadline"
            );
            m.update(181 * 20, |_, _| TargetOutcome::Pending);
            assert_eq!(
                m.objectives[0][1].status,
                Status::Succeeded,
                "kind {kind_mask:#06x} should succeed on expiry, not time out"
            );
        }
    }

    /// A record with no bootstrap bit and no dependencies stays pending. Mode
    /// `All` over an empty set is vacuously true and would activate it, which
    /// is the reading this deliberately does not take.
    #[test]
    fn a_record_with_neither_bootstrap_nor_dependencies_stays_pending() {
        let mut m = mission(vec![star(
            0,
            vec![objective(kind::ALL_TARGETS_PASS, Requirement::Mandatory)],
        )]);
        m.update(0, |_, _| TargetOutcome::Satisfied);
        assert_eq!(m.objectives[0][0].status, Status::Pending);
    }

    #[test]
    fn any_and_all_dependency_modes_differ() {
        let build = |mode: DependencyMode| {
            let mut waiting = objective(kind::ALL_TARGETS_PASS, Requirement::Mandatory);
            waiting.dependency_mode = mode;
            waiting.dependencies = vec![
                Dependency {
                    relation: Relation::Succeeded,
                    reference: Reference {
                        group: 0,
                        record: 1,
                    },
                },
                Dependency {
                    relation: Relation::Succeeded,
                    reference: Reference {
                        group: 0,
                        record: 2,
                    },
                },
            ];
            let mut m = mission(vec![star(
                0,
                vec![bootstrap(), drivable_source(0), drivable_source(0), waiting],
            )]);
            // The bootstrap succeeds, which activates both sources.
            m.update(0, |_, _| TargetOutcome::Pending);
            m.update(MISSION_SECOND_TICKS, |_, _| TargetOutcome::Pending);
            // Record 1 succeeds; record 2 does not.
            m.update(MISSION_SECOND_TICKS * 2, |_, index| {
                if index == 1 {
                    TargetOutcome::Satisfied
                } else {
                    TargetOutcome::Pending
                }
            });
            m.update(MISSION_SECOND_TICKS * 3, |_, _| TargetOutcome::Pending);
            m.objectives[0][3].status
        };
        assert_eq!(build(DependencyMode::Any), Status::Active);
        assert_eq!(build(DependencyMode::All), Status::Pending);
    }

    /// The three relations are distinct. `Complete` is satisfied by either
    /// outcome, which is what makes it useful for sequencing.
    #[test]
    fn the_three_dependency_relations_select_different_outcomes() {
        let build = |relation: Relation, succeed: bool| {
            let mut waiting = objective(kind::ALL_TARGETS_PASS, Requirement::Neither);
            waiting.dependencies = vec![Dependency {
                relation,
                reference: Reference {
                    group: 0,
                    record: 1,
                },
            }];
            // The source is a drivable record rather than a bootstrap, because a
            // bootstrap always succeeds and so cannot be made to fail.
            let mut m = mission(vec![star(
                0,
                vec![bootstrap(), drivable_source(0), waiting],
            )]);
            m.update(0, |_, _| TargetOutcome::Pending);
            m.update(MISSION_SECOND_TICKS, |_, index| match (index, succeed) {
                (1, true) => TargetOutcome::Satisfied,
                (1, false) => TargetOutcome::Violated,
                _ => TargetOutcome::Pending,
            });
            m.update(MISSION_SECOND_TICKS * 2, |_, _| TargetOutcome::Pending);
            m.objectives[0][2].status
        };
        assert_eq!(build(Relation::Succeeded, true), Status::Active);
        assert_eq!(build(Relation::Succeeded, false), Status::Pending);
        assert_eq!(build(Relation::Failed, false), Status::Active);
        assert_eq!(build(Relation::Failed, true), Status::Pending);
        assert_eq!(build(Relation::Complete, true), Status::Active);
        assert_eq!(build(Relation::Complete, false), Status::Active);
    }

    /// A timeout satisfies a `Failed` dependency. Anything else leaves a branch
    /// waiting for the rest of the mission on an objective that will never
    /// resolve any further.
    #[test]
    fn a_timed_out_objective_satisfies_a_failure_dependency() {
        assert!(Status::TimedOut.is_failure());
        assert!(!Status::TimedOut.is_success());
        assert!(Status::TimedOut.is_terminal());
    }

    /// The star result comes from mandatory objectives and from those alone.
    /// Aggregating the other two changes the outcome of every mission with one.
    #[test]
    fn only_mandatory_objectives_aggregate_into_the_star_result() {
        for requirement in [Requirement::Optional, Requirement::Neither] {
            let mut m = mission(vec![star(
                0,
                vec![
                    ObjectiveSpec {
                        kind_mask: kind::BOOTSTRAP | kind::ALL_TARGETS_PASS,
                        requirement: Requirement::Mandatory,
                        ..objective(0, Requirement::Mandatory)
                    },
                    ObjectiveSpec {
                        kind_mask: kind::BOOTSTRAP | kind::ALL_TARGETS_PASS,
                        requirement,
                        ..objective(0, requirement)
                    },
                ],
            )]);
            // The non-mandatory one fails; the mandatory one succeeds.
            m.update(0, |_, index| {
                if index == 0 {
                    TargetOutcome::Satisfied
                } else {
                    TargetOutcome::Violated
                }
            });
            assert_eq!(
                m.stars[0].status,
                Status::Succeeded,
                "a failed {requirement:?} objective must not fail the star"
            );
        }
    }

    /// A star of one objective, updated once at tick 0: (the row, the
    /// objective's requirement, what the world says of it, the star's status,
    /// when it completed; `None` where the row does not say).
    ///
    /// A star with no mandatory objectives cannot succeed by aggregation, and
    /// must not succeed vacuously either: it runs until its deadline or until
    /// a control acts on it.
    #[test]
    fn a_stars_one_objective_fails_it_only_when_mandatory_and_never_succeeds_it_vacuously() {
        for (row, requirement, outcome, status, completed) in [
            (
                "one_failed_mandatory_objective_fails_the_star",
                Requirement::Mandatory,
                TargetOutcome::Violated,
                Status::Failed,
                Some(Some(0)),
            ),
            (
                "a_star_with_no_mandatory_objectives_does_not_succeed_vacuously",
                Requirement::Optional,
                TargetOutcome::Satisfied,
                Status::Active,
                None,
            ),
        ] {
            let mut m = mission(vec![star(
                0,
                vec![ObjectiveSpec {
                    kind_mask: kind::BOOTSTRAP | kind::ALL_TARGETS_PASS,
                    ..objective(0, requirement)
                }],
            )]);
            m.update(0, |_, _| outcome);
            assert_eq!(m.stars[0].status, status, "{row}");
            if let Some(completed) = completed {
                assert_eq!(m.stars[0].completed_seconds, completed, "{row}");
            }
        }
    }

    /// The protect kind inverts the deadline: surviving it is the objective.
    /// Treating expiry uniformly would invert 158 authored objectives.
    #[test]
    fn a_protect_objective_succeeds_by_surviving_its_deadline() {
        let build = |kind_mask: u32| {
            let mut spec = objective(kind::BOOTSTRAP | kind_mask, Requirement::Mandatory);
            spec.deadline_seconds = 3;
            let mut m = mission(vec![star(0, vec![spec])]);
            for second in 0..=5 {
                m.update(second * MISSION_SECOND_TICKS, |_, _| TargetOutcome::Pending);
            }
            m.objectives[0][0].status
        };
        assert_eq!(build(kind::PROTECT_TARGETS), Status::Succeeded);
        assert_eq!(build(kind::ALL_TARGETS_PASS), Status::TimedOut);
    }

    /// A protected target destroyed before the deadline still fails.
    #[test]
    fn a_protect_objective_fails_if_its_target_is_lost() {
        let mut spec = objective(
            kind::BOOTSTRAP | kind::PROTECT_TARGETS,
            Requirement::Mandatory,
        );
        spec.deadline_seconds = 10;
        let mut m = mission(vec![star(0, vec![spec])]);
        m.update(0, |_, _| TargetOutcome::Violated);
        assert_eq!(m.objectives[0][0].status, Status::Failed);
        assert_eq!(m.stars[0].status, Status::Failed);
    }

    /// A control record, as authored: one control bit, its own dependency
    /// expression, and nothing a world could answer.
    fn control(mask: u32, target: Reference, dependency: u8) -> ObjectiveSpec {
        ObjectiveSpec {
            kind_mask: mask,
            control_target: Some(target),
            dependencies: vec![Dependency {
                relation: Relation::Complete,
                reference: Reference {
                    group: 0,
                    record: dependency,
                },
            }],
            ..objective(mask, Requirement::Neither)
        }
    }

    /// A control objective acts on another record. This is the chain the
    /// mission scripting is built out of, and **the control completes itself**
    /// as it applies — no target answers it and no deadline expires it.
    #[test]
    fn a_control_objective_marks_another_objective_successful() {
        let trigger = control(
            kind::CONTROL_OBJECTIVE_SUCCEEDS,
            Reference {
                group: 1,
                record: 0,
            },
            0,
        );
        let mut m = mission(vec![
            star(0, vec![bootstrap(), trigger]),
            star(
                1,
                vec![objective(kind::ALL_TARGETS_PASS, Requirement::Mandatory)],
            ),
        ]);
        // Nothing is injected. The bootstrap succeeds on its own evaluation, the
        // control activates on it and applies in the same pass.
        let update = m.update(0, |_, _| TargetOutcome::Pending);
        assert_eq!(update.controls.len(), 1);
        assert_eq!(
            m.objectives[0][1].status,
            Status::Succeeded,
            "the control record completes itself"
        );
        assert_eq!(m.objectives[1][0].status, Status::Succeeded);
        assert_eq!(m.stars[1].status, Status::Succeeded);
    }

    /// A control whose target has already finished **does not apply and does not
    /// complete**. It stays active and is retried for the rest of the mission,
    /// which is the original's behaviour rather than a failure.
    #[test]
    fn a_control_whose_target_already_finished_keeps_running() {
        let trigger = control(
            kind::CONTROL_OBJECTIVE_FAILS,
            Reference {
                group: 0,
                record: 2,
            },
            0,
        );
        // Record 2 is visited before the control only because the control sits
        // at index 1 and acts forwards; it resolves from the world on the first
        // pass, so by the time the control retries the target is terminal.
        let mut m = mission(vec![star(
            0,
            vec![
                bootstrap(),
                trigger,
                ObjectiveSpec {
                    dependencies: vec![Dependency {
                        relation: Relation::Complete,
                        reference: Reference {
                            group: 0,
                            record: 0,
                        },
                    }],
                    ..objective(kind::ALL_TARGETS_PASS, Requirement::Optional)
                },
            ],
        )]);
        // First pass: the control applies before record 2 has any status.
        m.update(0, |_, _| TargetOutcome::Pending);
        assert_eq!(m.objectives[0][2].status, Status::Failed);
        assert_eq!(m.objectives[0][1].status, Status::Succeeded);

        // Now the same shape with the target already terminal before the control
        // is ever evaluated.
        let mut m = mission(vec![star(
            0,
            vec![
                bootstrap(),
                ObjectiveSpec {
                    dependencies: vec![Dependency {
                        relation: Relation::Complete,
                        reference: Reference {
                            group: 0,
                            record: 0,
                        },
                    }],
                    ..objective(kind::ALL_TARGETS_PASS, Requirement::Optional)
                },
                control(
                    kind::CONTROL_OBJECTIVE_FAILS,
                    Reference {
                        group: 0,
                        record: 1,
                    },
                    0,
                ),
            ],
        )]);
        m.update(0, |_, index| {
            if index == 1 {
                TargetOutcome::Satisfied
            } else {
                TargetOutcome::Pending
            }
        });
        assert_eq!(m.objectives[0][1].status, Status::Succeeded);
        assert_eq!(
            m.objectives[0][2].status,
            Status::Active,
            "the control could not apply, so it did not complete"
        );
        for second in 1..5 {
            m.update(second * MISSION_SECOND_TICKS, |_, _| TargetOutcome::Pending);
        }
        assert_eq!(
            m.objectives[0][2].status,
            Status::Active,
            "and it keeps retrying rather than timing out"
        );
    }

    #[test]
    fn a_control_objective_can_fail_a_whole_group() {
        let trigger = control(
            kind::CONTROL_GROUP_FAILS,
            Reference {
                group: 1,
                record: 0,
            },
            0,
        );
        let mut m = mission(vec![
            star(0, vec![bootstrap(), trigger]),
            star(
                1,
                vec![objective(kind::ALL_TARGETS_PASS, Requirement::Mandatory)],
            ),
        ]);
        m.update(0, |_, _| TargetOutcome::Pending);
        assert_eq!(m.stars[1].status, Status::Failed);

        // The mission is **not** over, and that is the correct answer rather
        // than a gap. Star 0 holds a bootstrap and a control record, both
        // `Neither`, so it has nothing mandatory to aggregate and no deadline —
        // it runs until something else resolves it. A mission whose every star
        // can reach a terminal state is a property of the authored table, not of
        // this kernel, and inventing a vacuous success here would hide a
        // mission that cannot actually be finished.
        assert!(!m.complete());
        assert_eq!(m.outcome(), None);
        assert_eq!(m.stars[0].status, Status::Active);
    }

    /// A star that can never resolve is a real possibility and worth being able
    /// to detect, because it is a mission that cannot be completed. The
    /// condition is structural — nothing mandatory and no deadline — so it can
    /// be checked against an authored table without running it.
    #[test]
    fn a_star_that_can_never_resolve_is_detectable_from_its_table_alone() {
        let unresolvable = star(
            0,
            vec![ObjectiveSpec {
                kind_mask: kind::BOOTSTRAP | kind::CONTROL_OBJECTIVE_SUCCEEDS,
                ..objective(0, Requirement::Neither)
            }],
        );
        assert!(
            !can_resolve(&unresolvable),
            "no mandatory record, no deadline"
        );

        let by_deadline = StarSpec {
            deadline_seconds: 60,
            ..unresolvable.clone()
        };
        assert!(can_resolve(&by_deadline), "a deadline always resolves it");

        let by_aggregation = star(
            0,
            vec![ObjectiveSpec {
                kind_mask: kind::BOOTSTRAP | kind::ALL_TARGETS_PASS,
                ..objective(0, Requirement::Mandatory)
            }],
        );
        assert!(can_resolve(&by_aggregation));
    }

    #[test]
    fn a_control_objective_can_toggle_visibility() {
        let trigger = control(
            kind::CONTROL_TOGGLE_VISIBILITY,
            Reference {
                group: 0,
                record: 2,
            },
            0,
        );
        let hidden = ObjectiveSpec {
            visible: false,
            ..objective(kind::ALL_TARGETS_PASS, Requirement::Mandatory)
        };
        let mut m = mission(vec![star(0, vec![bootstrap(), trigger, hidden])]);
        assert!(!m.objectives[0][2].visible);
        m.update(0, |_, _| TargetOutcome::Pending);
        assert!(
            m.objectives[0][2].visible,
            "the control should have shown it"
        );
    }

    /// **A control applies inside the pass**, so a record visited later in the
    /// same star sees it. The whole point of the recovered ordering is that a
    /// chain several records deep resolves in one update rather than one record
    /// per update.
    #[test]
    fn a_chain_of_controls_resolves_in_a_single_pass() {
        let mut m = mission(vec![star(
            0,
            vec![
                bootstrap(),
                control(
                    kind::CONTROL_OBJECTIVE_SUCCEEDS,
                    Reference {
                        group: 0,
                        record: 3,
                    },
                    0,
                ),
                control(
                    kind::CONTROL_OBJECTIVE_SUCCEEDS,
                    Reference {
                        group: 0,
                        record: 4,
                    },
                    1,
                ),
                objective(kind::ALL_TARGETS_PASS, Requirement::Mandatory),
                objective(kind::PROTECT_TARGETS, Requirement::Mandatory),
            ],
        )]);
        let update = m.update(0, |_, _| TargetOutcome::Pending);
        assert_eq!(update.controls.len(), 2, "both controls fired in one pass");
        assert!(m.objectives[0][3].status.is_success());
        assert!(m.objectives[0][4].status.is_success());
        assert_eq!(
            m.stars[0].status,
            Status::Succeeded,
            "and the star aggregated in the same pass, after its records"
        );
    }

    /// A record of a star that has already resolved is **still evaluated**. Only
    /// the aggregation is gated on the star running, so a control record in a
    /// finished star still acts on what it names.
    #[test]
    fn a_resolved_stars_records_keep_being_evaluated() {
        // The control sits at index 1 and waits on index 2, so it cannot fire in
        // the pass that resolves the star: its dependency is only satisfied
        // after it has been visited.
        let waits_on = |record: u8, relation: Relation| Dependency {
            relation,
            reference: Reference { group: 0, record },
        };
        let mut m = mission(vec![
            star(
                0,
                vec![
                    bootstrap(),
                    ObjectiveSpec {
                        dependencies: vec![waits_on(2, Relation::Succeeded)],
                        ..control(
                            kind::CONTROL_GROUP_FAILS,
                            Reference {
                                group: 1,
                                record: 0,
                            },
                            0,
                        )
                    },
                    ObjectiveSpec {
                        dependencies: vec![waits_on(0, Relation::Complete)],
                        ..objective(kind::ALL_TARGETS_PASS, Requirement::Mandatory)
                    },
                ],
            ),
            star(
                1,
                vec![objective(kind::ALL_TARGETS_PASS, Requirement::Mandatory)],
            ),
        ]);

        // Pass one: the star's only mandatory record succeeds and the star
        // resolves with it. The control was visited first and declined.
        m.update(0, |star, index| {
            if star == 0 && index == 2 {
                TargetOutcome::Satisfied
            } else {
                TargetOutcome::Pending
            }
        });
        assert_eq!(m.stars[0].status, Status::Succeeded);
        assert_eq!(m.objectives[0][1].status, Status::Pending);
        assert_eq!(m.stars[1].status, Status::Active);

        // Pass two: star 0 is terminal, and its control record runs anyway.
        m.update(MISSION_SECOND_TICKS, |_, _| TargetOutcome::Pending);
        assert_eq!(m.objectives[0][1].status, Status::Succeeded);
        assert_eq!(
            m.stars[1].status,
            Status::Failed,
            "the control in the resolved star still ran"
        );
    }

    /// A reference to a group that did not load stalls that branch rather than
    /// stopping the mission.
    #[test]
    fn an_unresolvable_reference_stalls_rather_than_panicking() {
        let mut waiting = objective(kind::ALL_TARGETS_PASS, Requirement::Optional);
        waiting.dependencies = vec![Dependency {
            relation: Relation::Succeeded,
            reference: Reference {
                group: 99,
                record: 40,
            },
        }];
        let mut m = mission(vec![star(0, vec![bootstrap(), waiting])]);
        for second in 0..10 {
            m.update(second * MISSION_SECOND_TICKS, |_, _| TargetOutcome::Pending);
        }
        assert_eq!(m.objectives[0][1].status, Status::Pending);
    }

    /// The mission is over when every star is, and it succeeds only if none
    /// failed or timed out.
    #[test]
    fn the_mission_outcome_needs_every_star_to_have_finished() {
        let quick = || {
            star(
                0,
                vec![ObjectiveSpec {
                    kind_mask: kind::BOOTSTRAP | kind::ALL_TARGETS_PASS,
                    ..objective(0, Requirement::Mandatory)
                }],
            )
        };
        let mut m = mission(vec![
            quick(),
            StarSpec {
                group_index: 1,
                ..quick()
            },
        ]);
        assert_eq!(m.outcome(), None);
        m.update(0, |star, _| {
            if star == 0 {
                TargetOutcome::Satisfied
            } else {
                TargetOutcome::Pending
            }
        });
        assert_eq!(m.outcome(), None, "one star is still running");
        m.update(MISSION_SECOND_TICKS, |_, _| TargetOutcome::Satisfied);
        assert_eq!(m.outcome(), Some(Status::Succeeded));
        assert!(m.complete());
    }

    /// **Naming the player's group ends the mission with that group**, and it has
    /// to: a shipped enemy group's mandatory objective is "destroy the player's
    /// star", which stays active for as long as the player is alive. Waiting for
    /// every star means a won mission that never ends.
    #[test]
    fn a_named_player_group_is_what_ends_the_mission() {
        let players = star(
            0,
            vec![ObjectiveSpec {
                kind_mask: kind::BOOTSTRAP | kind::ALL_TARGETS_PASS,
                ..objective(0, Requirement::Mandatory)
            }],
        );
        // An enemy group whose one mandatory record nothing here will satisfy.
        let enemies = StarSpec {
            group_index: 1,
            objectives: vec![ObjectiveSpec {
                kind_mask: kind::BOOTSTRAP | kind::ALL_TARGETS_PASS,
                ..objective(0, Requirement::Mandatory)
            }],
            deadline_seconds: 0,
        };

        let mut m = mission(vec![players.clone(), enemies.clone()]).for_player_group(0);
        m.update(0, |star, _| {
            if star == 0 {
                TargetOutcome::Satisfied
            } else {
                TargetOutcome::Pending
            }
        });
        assert_eq!(m.stars[1].status, Status::Active, "the enemy star runs on");
        assert!(
            m.complete(),
            "the player's star finished, so the mission did"
        );
        assert_eq!(m.outcome(), Some(Status::Succeeded));

        // And the same tables without a named group wait for both, which is the
        // right answer for a table being examined outside a mission.
        let mut anonymous = mission(vec![players, enemies]);
        anonymous.update(0, |star, _| {
            if star == 0 {
                TargetOutcome::Satisfied
            } else {
                TargetOutcome::Pending
            }
        });
        assert!(!anonymous.complete());
        assert_eq!(anonymous.outcome(), None);
    }

    /// A lance with a bootstrap and two reach orders in sequence.
    ///
    /// Group `group`, records: bootstrap, reach A on the bootstrap, reach B on
    /// reach A. This is the shape the sequencing gate exists for.
    fn reach_sequence(group: i32) -> StarSpec {
        let after = |record: u8| {
            vec![Dependency {
                relation: Relation::Succeeded,
                reference: Reference {
                    group: group as u8,
                    record,
                },
            }]
        };
        StarSpec {
            group_index: group,
            deadline_seconds: 0,
            objectives: vec![
                bootstrap(),
                ObjectiveSpec {
                    dependencies: after(0),
                    ..objective(kind::REACH_TARGET, Requirement::Mandatory)
                },
                ObjectiveSpec {
                    dependencies: after(1),
                    ..objective(kind::REACH_TARGET, Requirement::Mandatory)
                },
            ],
        }
    }

    /// **A non-player group carries out its reach orders in sequence.** Standing
    /// on a later waypoint's marker does not complete it while the group's
    /// current objective is an earlier record — the gate is ANDed into the target
    /// flag, so the world's answer never gets asked.
    ///
    /// The world says "yes, everywhere" throughout, so the only thing that can
    /// stagger these completions is the gate.
    #[test]
    fn a_non_player_group_cannot_reach_a_waypoint_out_of_turn() {
        // Group 0 is the player's; group 1 is the lance under orders.
        let mut m =
            mission(vec![star(0, vec![bootstrap()]), reach_sequence(1)]).for_player_group(0);
        let everywhere = |_: usize, _: usize| TargetOutcome::Satisfied;

        // Pass one. The loader left the index at record 0, so neither reach
        // record is the current objective and neither can complete — even though
        // record 1 activates on this very pass and the world is saying yes.
        m.update(0, everywhere);
        assert_eq!(m.objectives[1][1].status, Status::Active);
        assert_eq!(m.objectives[1][2].status, Status::Pending);
        assert_eq!(
            m.current_objective[1],
            Some(1),
            "the bootstrap succeeded and dropped out, so the index advanced"
        );

        // Pass two: record 1 is the current objective and completes. Record 2
        // activates on the same pass and is still gated, so this is the assertion
        // that the gate is per record and not per group.
        m.update(MISSION_SECOND_TICKS, everywhere);
        assert_eq!(m.objectives[1][1].status, Status::Succeeded);
        assert_eq!(
            m.objectives[1][2].status,
            Status::Active,
            "activated but not its turn"
        );
        assert_eq!(m.current_objective[1], Some(2));

        // Pass three: its turn.
        m.update(2 * MISSION_SECOND_TICKS, everywhere);
        assert_eq!(m.objectives[1][2].status, Status::Succeeded);
        assert_eq!(
            m.current_objective[1], None,
            "nothing left that is eligible"
        );
    }

    /// **The player's own group is exempt**, and that is the whole difference:
    /// the identical table under the player's group resolves both reach records
    /// in one pass.
    #[test]
    fn the_players_own_group_reaches_a_waypoint_out_of_turn() {
        let mut m = mission(vec![reach_sequence(0)]).for_player_group(0);
        m.update(0, |_, _| TargetOutcome::Satisfied);
        assert_eq!(m.objectives[0][1].status, Status::Succeeded);
        assert_eq!(
            m.objectives[0][2].status,
            Status::Succeeded,
            "the player's group is not sequenced, so the chain resolves in one pass"
        );

        // The same table as a non-player group takes three passes, which is the
        // comparison that says the exemption is what did it.
        let mut gated =
            mission(vec![star(9, vec![bootstrap()]), reach_sequence(0)]).for_player_group(9);
        gated.update(0, |_, _| TargetOutcome::Satisfied);
        assert_eq!(gated.objectives[1][2].status, Status::Pending);
    }

    /// The gate is part of the **target flag**, not a status of its own, so a
    /// gated reach objective still runs out of time like any other record. A
    /// reading that made it "skip this record entirely" would leave it running
    /// past its deadline.
    #[test]
    fn a_gated_reach_objective_still_expires_on_its_deadline() {
        let after_bootstrap = || {
            vec![Dependency {
                relation: Relation::Succeeded,
                reference: Reference {
                    group: 1,
                    record: 0,
                },
            }]
        };
        // Record 1 never resolves, so it is the eligible record for the whole
        // mission and record 2 is gated for the whole mission. Both hang off the
        // bootstrap, so record 2 activates at second zero regardless.
        let lance = StarSpec {
            group_index: 1,
            deadline_seconds: 0,
            objectives: vec![
                bootstrap(),
                ObjectiveSpec {
                    dependencies: after_bootstrap(),
                    ..objective(kind::ALL_TARGETS_PASS, Requirement::Optional)
                },
                ObjectiveSpec {
                    dependencies: after_bootstrap(),
                    deadline_seconds: 3,
                    ..objective(kind::REACH_TARGET, Requirement::Mandatory)
                },
            ],
        };
        let mut m = mission(vec![star(0, vec![bootstrap()]), lance]).for_player_group(0);

        // The world says the waypoint is reached from the very first pass, and
        // the gate is the only reason it is not. Record 1 is held pending, which
        // is what keeps it eligible and record 2 gated.
        let held = |star: usize, index: usize| {
            if star == 1 && index == 1 {
                TargetOutcome::Pending
            } else {
                TargetOutcome::Satisfied
            }
        };
        m.update(0, held);
        assert_eq!(m.objectives[1][2].status, Status::Active);
        assert_eq!(m.current_objective[1], Some(1), "and it stays there");

        for second in 1..8 {
            m.update(second * MISSION_SECOND_TICKS, held);
        }
        assert_eq!(m.current_objective[1], Some(1));
        assert_eq!(
            m.objectives[1][2].status,
            Status::TimedOut,
            "a record the gate is holding is still on the clock"
        );
    }

    /// The current-objective scan skips **terminal** records, and that is what
    /// makes it move at all.
    ///
    /// Without it a bootstrap — whose expression passes unconditionally and
    /// forever — would answer for the whole mission and hold the index at zero.
    /// The scan also skips control records, whose kind carries an upper-halfword
    /// bit, and answers `None` when a group has nothing eligible left.
    #[test]
    fn the_current_objective_skips_finished_and_control_records() {
        let mut m = mission(vec![star(
            0,
            vec![
                bootstrap(),
                control(
                    kind::CONTROL_OBJECTIVE_SUCCEEDS,
                    Reference {
                        group: 0,
                        record: 2,
                    },
                    0,
                ),
                objective(kind::ALL_TARGETS_PASS, Requirement::Mandatory),
            ],
        )]);
        assert_eq!(
            m.current_objective[0],
            Some(0),
            "before the first pass, the index is the loader's zero"
        );

        m.update(0, |_, _| TargetOutcome::Pending);
        assert_eq!(
            m.current_objective[0], None,
            "the bootstrap and the control's target both finished, and a control \
             record is never the current objective itself"
        );
        assert_eq!(m.objectives[0][1].status, Status::Succeeded);
        assert_eq!(m.objectives[0][2].status, Status::Succeeded);
    }

    /// Without a named player group the gate does not apply to anything. The
    /// recovered condition compares against a global that always holds a group,
    /// so this case has no original to reproduce; it is the stated divergence in
    /// [`MissionState::reach_sequencing_blocks`].
    #[test]
    fn an_unnamed_player_group_gates_nothing() {
        let mut m = mission(vec![reach_sequence(1)]);
        m.update(0, |_, _| TargetOutcome::Satisfied);
        assert_eq!(m.objectives[0][2].status, Status::Succeeded);
    }

    /// The player's star's own status is the mission's, so a timeout is reported
    /// as a timeout rather than flattened into failure.
    #[test]
    fn the_players_star_timing_out_is_reported_as_a_timeout() {
        let mut m = mission(vec![StarSpec {
            group_index: 0,
            deadline_seconds: 2,
            objectives: vec![ObjectiveSpec {
                kind_mask: kind::BOOTSTRAP | kind::ALL_TARGETS_PASS,
                ..objective(0, Requirement::Mandatory)
            }],
        }])
        .for_player_group(0);
        for second in 0..4 {
            m.update(second * MISSION_SECOND_TICKS, |_, _| TargetOutcome::Pending);
        }
        assert_eq!(m.outcome(), Some(Status::TimedOut));
    }

    /// Stepping the same mission twice must produce identical state, since the
    /// replay contract covers mission progress too.
    #[test]
    fn stepping_the_same_mission_twice_produces_identical_state() {
        let run = || {
            let mut m = mission(vec![star(
                0,
                vec![
                    bootstrap(),
                    ObjectiveSpec {
                        kind_mask: kind::ALL_TARGETS_PASS,
                        deadline_seconds: 4,
                        dependencies: vec![Dependency {
                            relation: Relation::Complete,
                            reference: Reference {
                                group: 0,
                                record: 0,
                            },
                        }],
                        ..objective(0, Requirement::Mandatory)
                    },
                ],
            )]);
            for second in 0..30 {
                m.update(second * MISSION_SECOND_TICKS, |_, index| {
                    if index == 0 && second > 2 {
                        TargetOutcome::Satisfied
                    } else {
                        TargetOutcome::Pending
                    }
                });
            }
            m
        };
        assert_eq!(run(), run());
    }
}
