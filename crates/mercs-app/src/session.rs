//! Pause, restart, and the hand-off to a debrief.
//!
//! The loop in [`crate::runner`] advances a simulation and knows nothing about
//! a mission having a beginning and an end. This is that: a small state machine
//! around it that decides, per frame, whether the simulation advances at all.
//!
//! **Nothing here is recovered.** The original's pause is a shell behaviour and
//! its debrief is a separate process reached by restarting the campaign module;
//! neither has a rule this repository has traced. What is here instead is the
//! set of properties that must hold for pause and restart not to break the two
//! things that *are* established — the fixed step of
//! [ADR 0008](../../../docs/decisions/0008-fixed-simulation-step.md) and the
//! determinism the replay format rests on.

use crate::clock::StepAccumulator;
use crate::input::ActionState;
use crate::replay::Recorder;
use crate::runner::Simulation;
use mercs_sim::result::{MissionResult, OutcomeClass};

/// Where a mission session has got to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    Running,
    Paused,
    /// The mission has produced its result and the simulation has stopped.
    Debrief,
}

impl Phase {
    /// Whether the simulation advances in this phase.
    #[must_use]
    pub fn advances(self) -> bool {
        matches!(self, Phase::Running)
    }
}

/// What one frame did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Frame {
    /// The simulation advanced by this many steps.
    Stepped(u32),
    /// The frame was consumed without advancing, because the session is paused
    /// or in debrief.
    Held,
}

/// A mission session: the loop, plus whether it is running.
#[derive(Debug)]
pub struct Session {
    phase: Phase,
    clock: StepAccumulator,
    steps: u64,
    /// Real time that elapsed while not running, kept only for reporting.
    held_micros: u64,
}

impl Session {
    #[must_use]
    pub fn new(clock: StepAccumulator) -> Self {
        Self {
            phase: Phase::Running,
            clock,
            steps: 0,
            held_micros: 0,
        }
    }

    #[must_use]
    pub fn phase(&self) -> Phase {
        self.phase
    }

    #[must_use]
    pub fn steps(&self) -> u64 {
        self.steps
    }

    /// Real time that passed while the session was not advancing.
    #[must_use]
    pub fn held_micros(&self) -> u64 {
        self.held_micros
    }

    /// Presentation interpolation, which is frozen while held.
    #[must_use]
    pub fn interpolation_alpha(&self) -> f32 {
        self.clock.interpolation_alpha()
    }

    #[must_use]
    pub fn dropped_steps(&self) -> u64 {
        self.clock.dropped_steps()
    }

    /// Pause. A session already in debrief stays there: a finished mission
    /// cannot be paused back into running.
    pub fn pause(&mut self) {
        if self.phase == Phase::Running {
            self.phase = Phase::Paused;
        }
    }

    pub fn resume(&mut self) {
        if self.phase == Phase::Paused {
            self.phase = Phase::Running;
        }
    }

    pub fn toggle_pause(&mut self) {
        match self.phase {
            Phase::Running => self.phase = Phase::Paused,
            Phase::Paused => self.phase = Phase::Running,
            Phase::Debrief => {}
        }
    }

    /// End the mission and hand its result to a debrief.
    ///
    /// It is one-way. Everything after it holds, so a mission that has produced
    /// its result cannot keep simulating behind the debrief screen and hand the
    /// campaign a second, different one.
    pub fn finish(&mut self) {
        self.phase = Phase::Debrief;
    }

    /// Restart from the beginning.
    ///
    /// The clock is **rebuilt, not merely zeroed of steps**. A leftover
    /// fractional remainder would put the new run's first step boundary at a
    /// different point in real time than the old run's, so two restarts of the
    /// same input would not produce the same steps — and the replay format
    /// rests on exactly that not happening.
    pub fn restart(&mut self, clock: StepAccumulator) {
        self.phase = Phase::Running;
        self.clock = clock;
        self.steps = 0;
        self.held_micros = 0;
    }

    /// Advance one frame.
    ///
    /// While held, the elapsed time is **discarded rather than banked**. That
    /// is the property the whole type exists for: banking it means resuming
    /// releases a burst of catch-up steps proportional to how long the player
    /// was away, which the accumulator's bound then either drops — losing
    /// simulation time — or spends a stalled frame simulating. Neither is a
    /// pause.
    ///
    /// A held frame also records nothing, so a replay of a session that was
    /// paused is identical to a replay of one that was not.
    pub fn frame<S: Simulation>(
        &mut self,
        simulation: &mut S,
        recorder: &mut Recorder,
        elapsed_micros: u64,
        sampled: ActionState,
    ) -> Frame {
        if !self.phase.advances() {
            self.held_micros = self.held_micros.saturating_add(elapsed_micros);
            return Frame::Held;
        }

        let actions = sampled.sanitised();
        let due = self.clock.advance(elapsed_micros);
        for _ in 0..due {
            recorder.record_step(actions);
            simulation.step(&actions);
            self.steps += 1;
        }
        Frame::Stepped(due)
    }
}

/// What a finished session hands to the campaign shell.
///
/// The result block itself is [`MissionResult`]; this is the pair a debrief
/// needs — the block, and how the shell will classify it. Keeping the class
/// alongside rather than deriving it at the screen means the presentation and
/// the settlement cannot disagree about whether a mission was won.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Debrief {
    pub result: MissionResult,
    pub class: OutcomeClass,
}

impl Debrief {
    #[must_use]
    pub fn new(result: MissionResult) -> Self {
        let class = result.class();
        Self { result, class }
    }

    /// Objectives in the order the block carries them, which is the order a
    /// debrief lists them.
    #[must_use]
    pub fn objectives(&self) -> &[mercs_sim::result::ObjectiveResult] {
        &self.result.objectives
    }

    /// Mandatory objectives that succeeded, over mandatory objectives present.
    ///
    /// The optional ones are excluded because only mandatory objectives
    /// aggregate into a star's result; counting all of them would report a
    /// score the mission was never graded on.
    #[must_use]
    pub fn mandatory_tally(&self) -> (usize, usize) {
        let mandatory: Vec<_> = self
            .result
            .objectives
            .iter()
            .filter(|objective| objective.mandatory)
            .collect();
        let succeeded = mandatory
            .iter()
            .filter(|objective| objective.succeeded)
            .count();
        (succeeded, mandatory.len())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::SIMULATION_STEP_MICROSECONDS;
    use mercs_sim::result::{OUTCOME_SUCCESS, ObjectiveResult};

    /// A simulation that only counts, so a test can see exactly how many steps
    /// a frame produced.
    #[derive(Default)]
    struct Counter {
        steps: u64,
    }

    impl Simulation for Counter {
        fn step(&mut self, _actions: &ActionState) {
            self.steps += 1;
        }
        fn fingerprint(&self) -> u64 {
            self.steps
        }
    }

    fn clock() -> StepAccumulator {
        StepAccumulator::new(SIMULATION_STEP_MICROSECONDS, 8)
    }

    fn session() -> (Session, Counter, Recorder) {
        (Session::new(clock()), Counter::default(), Recorder::new(1))
    }

    #[test]
    fn a_running_frame_advances_and_a_paused_one_does_not() {
        let (mut session, mut simulation, mut recorder) = session();
        let step = SIMULATION_STEP_MICROSECONDS;

        assert_eq!(
            session.frame(
                &mut simulation,
                &mut recorder,
                step * 3,
                ActionState::default()
            ),
            Frame::Stepped(3)
        );
        assert_eq!(simulation.steps, 3);

        session.pause();
        assert_eq!(
            session.frame(
                &mut simulation,
                &mut recorder,
                step * 3,
                ActionState::default()
            ),
            Frame::Held
        );
        assert_eq!(simulation.steps, 3, "nothing advanced while paused");
        assert_eq!(session.held_micros(), step * 3);
    }

    /// The property the type exists for. Time spent paused is discarded, so
    /// resuming does not release a burst of catch-up steps.
    #[test]
    fn time_spent_paused_is_discarded_rather_than_banked() {
        let (mut session, mut simulation, mut recorder) = session();
        let step = SIMULATION_STEP_MICROSECONDS;

        session.pause();
        // A minute away from the keyboard.
        for _ in 0..600 {
            session.frame(
                &mut simulation,
                &mut recorder,
                step * 20,
                ActionState::default(),
            );
        }
        session.resume();

        let resumed = session.frame(&mut simulation, &mut recorder, step, ActionState::default());
        assert_eq!(resumed, Frame::Stepped(1), "one frame, one step");
        assert_eq!(simulation.steps, 1);
        assert_eq!(session.dropped_steps(), 0, "and nothing had to be dropped");
    }

    /// A paused session records nothing, so its replay is indistinguishable
    /// from one that was never paused.
    #[test]
    fn a_replay_cannot_tell_that_a_session_was_paused() {
        let step = SIMULATION_STEP_MICROSECONDS;

        let (mut plain, mut plain_sim, mut plain_recorder) = session();
        for _ in 0..5 {
            plain.frame(
                &mut plain_sim,
                &mut plain_recorder,
                step,
                ActionState::default(),
            );
        }

        let (mut interrupted, mut interrupted_sim, mut interrupted_recorder) = session();
        for index in 0..5 {
            if index == 2 {
                interrupted.pause();
                interrupted.frame(
                    &mut interrupted_sim,
                    &mut interrupted_recorder,
                    step * 100,
                    ActionState::default(),
                );
                interrupted.resume();
            }
            interrupted.frame(
                &mut interrupted_sim,
                &mut interrupted_recorder,
                step,
                ActionState::default(),
            );
        }

        assert_eq!(plain.steps(), interrupted.steps());
        assert_eq!(plain_sim.fingerprint(), interrupted_sim.fingerprint());
        assert_eq!(
            plain_recorder.clone().finish().steps(),
            interrupted_recorder.clone().finish().steps()
        );
    }

    #[test]
    fn a_finished_session_stops_and_cannot_be_restarted_by_pausing() {
        let (mut session, mut simulation, mut recorder) = session();
        let step = SIMULATION_STEP_MICROSECONDS;

        session.finish();
        assert_eq!(session.phase(), Phase::Debrief);
        assert_eq!(
            session.frame(
                &mut simulation,
                &mut recorder,
                step * 4,
                ActionState::default()
            ),
            Frame::Held
        );
        assert_eq!(simulation.steps, 0);

        // Neither control reopens it.
        session.resume();
        session.toggle_pause();
        assert_eq!(session.phase(), Phase::Debrief);
        session.pause();
        assert_eq!(session.phase(), Phase::Debrief);
    }

    /// Restarting rebuilds the clock. A leftover remainder would move the new
    /// run's first step boundary and break the property a replay rests on.
    #[test]
    fn restarting_clears_the_fractional_remainder_too() {
        let (mut session, mut simulation, mut recorder) = session();
        let step = SIMULATION_STEP_MICROSECONDS;

        // Leave a deliberate remainder mid-step.
        session.frame(
            &mut simulation,
            &mut recorder,
            step + step / 2,
            ActionState::default(),
        );
        assert!(session.interpolation_alpha() > 0.0);

        session.restart(clock());
        assert_eq!(session.phase(), Phase::Running);
        assert_eq!(session.steps(), 0);
        assert_eq!(session.held_micros(), 0);
        assert_eq!(session.interpolation_alpha(), 0.0);

        // And the restarted run steps exactly as a fresh one would.
        let mut fresh = Session::new(clock());
        let mut fresh_sim = Counter::default();
        let mut fresh_recorder = Recorder::new(1);
        assert_eq!(
            session.frame(&mut simulation, &mut recorder, step, ActionState::default()),
            fresh.frame(
                &mut fresh_sim,
                &mut fresh_recorder,
                step,
                ActionState::default()
            )
        );
    }

    #[test]
    fn toggling_moves_between_running_and_paused_only() {
        let (mut session, _, _) = session();
        assert_eq!(session.phase(), Phase::Running);
        session.toggle_pause();
        assert_eq!(session.phase(), Phase::Paused);
        session.toggle_pause();
        assert_eq!(session.phase(), Phase::Running);
    }

    fn objective(succeeded: bool, mandatory: bool) -> ObjectiveResult {
        ObjectiveResult {
            succeeded,
            kind: 2,
            unknown_08: -1,
            elapsed_seconds: 12,
            mandatory,
            description: "an objective".into(),
        }
    }

    #[test]
    fn a_debrief_tallies_only_the_mandatory_objectives() {
        let result = MissionResult {
            tag: *b"MRES",
            outcome_code: OUTCOME_SUCCESS,
            unknown_08: -1,
            unknown_0c: -1,
            objectives: vec![
                objective(true, true),
                objective(false, true),
                // An optional success must not flatter the tally: only
                // mandatory objectives aggregate into a star's result.
                objective(true, false),
            ],
        };
        let debrief = Debrief::new(result);
        assert_eq!(debrief.class, OutcomeClass::Success);
        assert_eq!(debrief.mandatory_tally(), (1, 2));
        assert_eq!(debrief.objectives().len(), 3, "but all three are listed");
    }

    /// The class is fixed when the debrief is built, so a screen and the
    /// campaign's settlement cannot disagree about whether a mission was won.
    #[test]
    fn a_debrief_carries_the_class_the_shell_will_use() {
        for (code, expected) in [
            (2, OutcomeClass::Success),
            (0, OutcomeClass::Failure),
            (3, OutcomeClass::Failure),
            (4, OutcomeClass::Failure),
            (9, OutcomeClass::Unrecognised),
        ] {
            let debrief = Debrief::new(MissionResult {
                tag: *b"MRES",
                outcome_code: code,
                unknown_08: -1,
                unknown_0c: -1,
                objectives: Vec::new(),
            });
            assert_eq!(debrief.class, expected, "code {code}");
            assert_eq!(
                debrief.result.outcome_code, code,
                "and the raw code survives"
            );
        }
    }
}
