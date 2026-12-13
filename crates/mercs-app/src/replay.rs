//! Deterministic replay.
//!
//! Phase 3 requires replays that can be compared against reference captures,
//! and [ADR 0008](../../../docs/decisions/0008-fixed-simulation-step.md) makes
//! them possible by fixing the simulation step.
//!
//! **Input is recorded per simulation step, not per rendered frame.** That is
//! the whole reason a replay is frame-rate independent: the frame rate decides
//! when input is *sampled*, but only the per-step timeline is kept, so a replay
//! taken at 30 fps and one taken at 144 fps are the same object.
//!
//! Only changes are stored. A player holding a control for a thousand steps
//! produces one entry, not a thousand.

use crate::input::ActionState;

/// A recorded input timeline: the seed the run started from, and every point at
/// which the action state changed.
#[derive(Debug, Clone, PartialEq)]
pub struct Replay {
    seed: u64,
    /// `(step index, state from that step onward)`, strictly increasing.
    changes: Vec<(u64, ActionState)>,
    steps: u64,
}

impl Replay {
    pub fn seed(&self) -> u64 {
        self.seed
    }

    /// Total steps the recording covers.
    pub fn steps(&self) -> u64 {
        self.steps
    }

    /// Number of stored change points, which is what the format costs.
    pub fn change_count(&self) -> usize {
        self.changes.len()
    }

    /// The action state in force at a given step.
    pub fn action_at(&self, step: u64) -> ActionState {
        match self.changes.binary_search_by_key(&step, |(at, _)| *at) {
            Ok(index) => self.changes[index].1,
            Err(0) => ActionState::default(),
            Err(index) => self.changes[index - 1].1,
        }
    }

    /// Fold the timeline into a fingerprint, so two recordings can be compared
    /// without comparing simulation output.
    pub fn fingerprint(&self) -> u64 {
        let mut hash = crate::FNV_OFFSET;
        crate::fold_u64(&mut hash, self.seed);
        crate::fold_u64(&mut hash, self.steps);
        for (at, state) in &self.changes {
            crate::fold_u64(&mut hash, *at);
            state.fold_into(&mut hash);
        }
        hash
    }
}

/// Builds a [`Replay`] while a run proceeds.
#[derive(Debug, Clone)]
pub struct Recorder {
    seed: u64,
    changes: Vec<(u64, ActionState)>,
    current: ActionState,
    steps: u64,
}

impl Recorder {
    pub fn new(seed: u64) -> Self {
        Self {
            seed,
            changes: Vec::new(),
            current: ActionState::default(),
            steps: 0,
        }
    }

    /// Record the action state for the step about to run.
    ///
    /// Call exactly once per simulation step, with input already sanitised.
    pub fn record_step(&mut self, state: ActionState) {
        if state != self.current || self.changes.is_empty() && state != ActionState::default() {
            self.changes.push((self.steps, state));
            self.current = state;
        }
        self.steps += 1;
    }

    pub fn finish(self) -> Replay {
        Replay {
            seed: self.seed,
            changes: self.changes,
            steps: self.steps,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn throttle(value: f32) -> ActionState {
        ActionState {
            throttle: value,
            ..ActionState::default()
        }
    }

    #[test]
    fn a_held_control_costs_one_entry_not_one_per_step() {
        let mut recorder = Recorder::new(7);
        for _ in 0..1_000 {
            recorder.record_step(throttle(1.0));
        }
        let replay = recorder.finish();
        assert_eq!(replay.steps(), 1_000);
        assert_eq!(replay.change_count(), 1);
    }

    #[test]
    fn the_state_before_the_first_change_is_neutral() {
        let mut recorder = Recorder::new(0);
        recorder.record_step(ActionState::default());
        recorder.record_step(throttle(1.0));
        let replay = recorder.finish();
        assert_eq!(replay.action_at(0), ActionState::default());
        assert_eq!(replay.action_at(1), throttle(1.0));
    }

    #[test]
    fn a_state_persists_until_the_next_change() {
        let mut recorder = Recorder::new(0);
        recorder.record_step(throttle(0.5));
        for _ in 0..10 {
            recorder.record_step(throttle(0.5));
        }
        recorder.record_step(throttle(-0.5));
        let replay = recorder.finish();
        for step in 0..=10 {
            assert_eq!(replay.action_at(step), throttle(0.5), "step {step}");
        }
        assert_eq!(replay.action_at(11), throttle(-0.5));
        // Past the end, the last state stands rather than panicking.
        assert_eq!(replay.action_at(9_999), throttle(-0.5));
    }

    #[test]
    fn recording_the_same_timeline_twice_produces_identical_replays() {
        let build = || {
            let mut recorder = Recorder::new(42);
            for step in 0..500 {
                recorder.record_step(throttle(if step % 7 == 0 { 1.0 } else { 0.0 }));
            }
            recorder.finish()
        };
        let (first, second) = (build(), build());
        assert_eq!(first, second);
        assert_eq!(first.fingerprint(), second.fingerprint());
    }

    #[test]
    fn the_fingerprint_notices_a_one_step_difference() {
        let build = |flip: u64| {
            let mut recorder = Recorder::new(1);
            for step in 0..100 {
                recorder.record_step(throttle(if step == flip { 1.0 } else { 0.0 }));
            }
            recorder.finish()
        };
        assert_ne!(build(10).fingerprint(), build(11).fingerprint());
    }
}
