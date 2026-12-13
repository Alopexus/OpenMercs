//! The fixed-step accumulator from
//! [ADR 0008](../../../docs/decisions/0008-fixed-simulation-step.md).
//!
//! Real elapsed time goes in; whole simulation steps come out. The render rate
//! is whatever the host manages and never influences how many steps run.

/// Accumulates real time and yields whole simulation steps.
///
/// The step is a recovered quantity — the 5,494 µs logical tick — not a chosen
/// one. See `docs/behavior/simulation-clock.md`.
#[derive(Debug, Clone)]
pub struct StepAccumulator {
    step_micros: u64,
    pending_micros: u64,
    max_steps_per_update: u32,
    dropped_steps: u64,
}

impl StepAccumulator {
    /// `max_steps_per_update` bounds catch-up after a stall. Without it a long
    /// pause queues a burst of steps, which takes longer to simulate than it
    /// took to accumulate, which queues more — the spiral of death.
    pub fn new(step_micros: u64, max_steps_per_update: u32) -> Self {
        assert!(step_micros > 0, "a zero-length step would never advance");
        assert!(
            max_steps_per_update > 0,
            "a bound of zero would never advance"
        );
        Self {
            step_micros,
            pending_micros: 0,
            max_steps_per_update,
            dropped_steps: 0,
        }
    }

    /// Feed elapsed real time; receive the number of steps to run now.
    ///
    /// Excess steps beyond the bound are **dropped, not queued**. The fractional
    /// remainder is always kept, because it is what the interpolation fraction
    /// is computed from and discarding it would make presentation stutter.
    pub fn advance(&mut self, elapsed_micros: u64) -> u32 {
        self.pending_micros = self.pending_micros.saturating_add(elapsed_micros);
        let whole = self.pending_micros / self.step_micros;
        self.pending_micros %= self.step_micros;

        let capped = u64::from(self.max_steps_per_update);
        if whole > capped {
            self.dropped_steps += whole - capped;
            return self.max_steps_per_update;
        }
        u32::try_from(whole).unwrap_or(self.max_steps_per_update)
    }

    /// How far the presentation sits between the last completed step and the
    /// next one, in `0..1`. Presentation only — never feeds back into
    /// simulation.
    pub fn interpolation_alpha(&self) -> f32 {
        self.pending_micros as f32 / self.step_micros as f32
    }

    /// Steps discarded to keep catch-up bounded, since construction.
    ///
    /// Exposed rather than hidden: a run that dropped steps has diverged from
    /// real time, and a replay comparison should be able to say so.
    pub fn dropped_steps(&self) -> u64 {
        self.dropped_steps
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const STEP: u64 = crate::SIMULATION_STEP_MICROSECONDS;

    fn accumulator() -> StepAccumulator {
        StepAccumulator::new(STEP, 8)
    }

    /// Audit step: 5 tests folded into one; each block is one of them, named in its
    /// assertion messages.
    #[test]
    fn the_accumulator_fixture_holds() {
        // less_than_one_step_of_elapsed_time_runs_nothing
        {
            let mut clock = accumulator();
            assert_eq!(
                clock.advance(STEP - 1),
                0,
                "less_than_one_step_of_elapsed_time_runs_nothing"
            );
            assert_eq!(
                clock.advance(0),
                0,
                "less_than_one_step_of_elapsed_time_runs_nothing"
            );
        }
        // the_remainder_carries_between_updates_rather_than_being_lost
        {
            let mut clock = accumulator();
            // Two thirds of a step twice is more than one step in total.
            assert_eq!(
                clock.advance(STEP * 2 / 3),
                0,
                "the_remainder_carries_between_updates_rather_than_being_lost"
            );
            assert_eq!(
                clock.advance(STEP * 2 / 3),
                1,
                "the_remainder_carries_between_updates_rather_than_being_lost"
            );
        }
        // a_long_frame_runs_several_steps
        {
            let mut clock = accumulator();
            assert_eq!(
                clock.advance(STEP * 5),
                5,
                "a_long_frame_runs_several_steps"
            );
        }
        // catch_up_is_bounded_and_the_excess_is_dropped_not_queued
        {
            let mut clock = accumulator();
            // A one-second stall is about 182 steps against a bound of eight.
            assert_eq!(
                clock.advance(1_000_000),
                8,
                "catch_up_is_bounded_and_the_excess_is_dropped_not_queued"
            );
            assert!(
                clock.dropped_steps() > 100,
                "catch_up_is_bounded_and_the_excess_is_dropped_not_queued: {}",
                clock.dropped_steps()
            );
            // The very next update must not still be paying off the stall.
            assert_eq!(
                clock.advance(STEP),
                1,
                "catch_up_is_bounded_and_the_excess_is_dropped_not_queued"
            );
        }
        // the_interpolation_fraction_tracks_the_partial_step
        {
            let mut clock = accumulator();
            assert_eq!(
                clock.advance(0),
                0,
                "the_interpolation_fraction_tracks_the_partial_step"
            );
            assert_eq!(
                clock.interpolation_alpha(),
                0.0,
                "the_interpolation_fraction_tracks_the_partial_step"
            );
            clock.advance(STEP / 2);
            let alpha = clock.interpolation_alpha();
            assert!(
                (0.49..=0.51).contains(&alpha),
                "the_interpolation_fraction_tracks_the_partial_step: {alpha}"
            );
            assert!(
                clock.interpolation_alpha() < 1.0,
                "the_interpolation_fraction_tracks_the_partial_step"
            );
        }
    }

    /// The number of steps over a fixed span of real time must not depend on
    /// how that span was divided into frames. This is the accumulator half of
    /// ADR 0008's render-rate independence claim.
    #[test]
    fn step_count_over_a_span_is_independent_of_frame_division() {
        let span = STEP * 600;
        let mut totals = Vec::new();
        for frame in [STEP / 3, STEP, STEP * 2, STEP * 7] {
            let mut clock = StepAccumulator::new(STEP, 1_000);
            let mut steps = 0u64;
            let mut elapsed = 0u64;
            while elapsed < span {
                let slice = frame.min(span - elapsed);
                steps += u64::from(clock.advance(slice));
                elapsed += slice;
            }
            totals.push(steps);
        }
        assert!(
            totals.windows(2).all(|w| w[0] == w[1]),
            "frame division changed the step count: {totals:?}"
        );
        assert_eq!(totals[0], 600);
    }

    #[test]
    #[should_panic(expected = "never advance")]
    fn a_zero_step_is_rejected_rather_than_hanging() {
        StepAccumulator::new(0, 8);
    }
}
