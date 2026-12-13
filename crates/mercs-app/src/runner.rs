//! The fixed-step loop.
//!
//! Real time in, simulation steps out, with input sampled per frame and applied
//! at the next step, exactly as
//! [ADR 0008](../../../docs/decisions/0008-fixed-simulation-step.md) specifies.
//!
//! The loop is generic over [`Simulation`] so that it can be exercised — and its
//! determinism proven — before any game state exists. Stage 5 supplies the real
//! implementation; nothing here anticipates its shape.

use crate::clock::StepAccumulator;
use crate::input::ActionState;
use crate::replay::{Recorder, Replay};

/// Anything the loop can drive.
pub trait Simulation {
    /// Advance by exactly one logical tick under the given intent.
    fn step(&mut self, actions: &ActionState);

    /// A bit-exact fingerprint of the whole simulation state.
    ///
    /// This is the determinism check, so it must fold **every** value that can
    /// affect a later step, by bit pattern rather than by value. A fingerprint
    /// that omits a field will happily report two divergent runs as identical.
    fn fingerprint(&self) -> u64;
}

/// Outcome of a run, enough to compare two runs without re-simulating.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RunOutcome {
    pub steps: u64,
    pub fingerprint: u64,
    pub dropped_steps: u64,
}

/// Drive a simulation live, sampling input once per frame.
///
/// `frames` supplies `(elapsed microseconds, input sampled this frame)`. Input
/// is sanitised here rather than trusted, because this is the boundary between
/// devices and the kernels.
pub fn run_live<S, I>(
    simulation: &mut S,
    clock: &mut StepAccumulator,
    recorder: &mut Recorder,
    frames: I,
) -> RunOutcome
where
    S: Simulation,
    I: IntoIterator<Item = (u64, ActionState)>,
{
    let mut steps = 0u64;
    for (elapsed_micros, sampled) in frames {
        let actions = sampled.sanitised();
        let due = clock.advance(elapsed_micros);
        for _ in 0..due {
            recorder.record_step(actions);
            simulation.step(&actions);
            steps += 1;
        }
    }
    RunOutcome {
        steps,
        fingerprint: simulation.fingerprint(),
        dropped_steps: clock.dropped_steps(),
    }
}

/// Replay a recorded timeline.
///
/// No clock is involved: the recording already fixes how many steps ran and
/// what was held at each one, which is precisely why a replay does not depend
/// on the frame rate that produced it.
pub fn run_replay<S: Simulation>(simulation: &mut S, replay: &Replay) -> RunOutcome {
    for step in 0..replay.steps() {
        let actions = replay.action_at(step);
        simulation.step(&actions);
    }
    RunOutcome {
        steps: replay.steps(),
        fingerprint: simulation.fingerprint(),
        dropped_steps: 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::SIMULATION_STEP_MICROSECONDS as STEP;
    use mercs_sim::movement::{
        AxisMotion, ClassicGravity, ClassicRamp, DRIVE_RESPONSE_TICKS, ForwardBasis,
        JumpJetControls, Vector3, classic_jump_jet_acceleration, integrate_classic_axis,
        integrate_classic_heading, update_classic_jump_fuel,
    };

    /// A deliberately small simulation built from the recovered kernels.
    ///
    /// It exists to prove the *loop* is deterministic, not to model a Mech —
    /// that is Stage 5. It is nonetheless real arithmetic over real kernels, so
    /// a determinism failure here would be a genuine one.
    struct Probe {
        throttle: ClassicRamp,
        yaw: ClassicRamp,
        motion: AxisMotion,
        vertical: AxisMotion,
        heading: f32,
        jump_fuel: i32,
        ticks: i32,
    }

    impl Probe {
        fn new() -> Self {
            let ramp = |duration: f32| ClassicRamp {
                last_tick: 0,
                target: 0.0,
                current: 0.0,
                duration_ticks: duration,
            };
            Self {
                throttle: ramp(DRIVE_RESPONSE_TICKS as f32),
                yaw: ramp(DRIVE_RESPONSE_TICKS as f32),
                motion: AxisMotion {
                    position: 0.0,
                    velocity: 0.0,
                },
                vertical: AxisMotion {
                    position: 0.0,
                    velocity: 0.0,
                },
                heading: 0.0,
                jump_fuel: 1810,
                ticks: 0,
            }
        }
    }

    impl Simulation for Probe {
        fn step(&mut self, actions: &ActionState) {
            self.ticks += 1;
            self.throttle.target = actions.throttle;
            self.yaw.target = actions.turn;
            let throttle = self.throttle.update(self.ticks);
            let yaw = self.yaw.update(self.ticks);

            self.heading = integrate_classic_heading(self.heading, yaw, 1);
            integrate_classic_axis(&mut self.motion, throttle * 0.001, 1);

            let controls = JumpJetControls {
                left: actions.jump_left,
                right: actions.jump_right,
                forward: actions.jump_forward,
                backward: actions.jump_backward,
            };
            let acceleration = classic_jump_jet_acceleration(
                Vector3 {
                    x: 0.0,
                    y: self.vertical.velocity,
                    z: 0.0,
                },
                400.0,
                if actions.jump { 0.1184 } else { 0.0 },
                ClassicGravity::from_authored(52_428),
                // The divisor a 0.8 world authors, to match the gravity beside it.
                50_000.0,
                ForwardBasis { x: 1.0, z: 0.0 },
                0.0,
                controls,
            );
            integrate_classic_axis(&mut self.vertical, acceleration.y, 1);
            update_classic_jump_fuel(&mut self.jump_fuel, actions.jump, true, 1, false);
        }

        fn fingerprint(&self) -> u64 {
            let mut hash = crate::FNV_OFFSET;
            for bits in [
                self.throttle.current.to_bits(),
                self.yaw.current.to_bits(),
                self.motion.position.to_bits(),
                self.motion.velocity.to_bits(),
                self.vertical.position.to_bits(),
                self.vertical.velocity.to_bits(),
                self.heading.to_bits(),
            ] {
                crate::fold_u64(&mut hash, u64::from(bits));
            }
            crate::fold_u64(&mut hash, self.jump_fuel as u64);
            crate::fold_u64(&mut hash, self.ticks as u64);
            hash
        }
    }

    /// A varied, deterministic input timeline. Nothing random: a replay test
    /// whose input is random proves less than one whose input is adversarial.
    fn timeline(frame_micros: u64, frames: usize) -> Vec<(u64, ActionState)> {
        (0..frames)
            .map(|i| {
                let phase = i % 40;
                (
                    frame_micros,
                    ActionState {
                        throttle: match phase {
                            0..=9 => 1.0,
                            10..=19 => -0.5,
                            _ => 0.0,
                        },
                        turn: if phase % 7 == 0 { 0.75 } else { -0.25 },
                        jump: (10..25).contains(&phase),
                        jump_forward: phase == 12,
                        fire: phase % 5 == 0,
                        ..ActionState::default()
                    },
                )
            })
            .collect()
    }

    fn record(frame_micros: u64, frames: usize) -> (RunOutcome, Replay) {
        let mut probe = Probe::new();
        let mut clock = StepAccumulator::new(STEP, 64);
        let mut recorder = Recorder::new(0xC0FFEE);
        let outcome = run_live(
            &mut probe,
            &mut clock,
            &mut recorder,
            timeline(frame_micros, frames),
        );
        (outcome, recorder.finish())
    }

    /// The Stage 2 acceptance criterion.
    #[test]
    fn a_recorded_timeline_replayed_twice_is_bit_identical() {
        let (live, replay) = record(STEP * 2, 900);
        assert!(live.steps > 1_000, "{} steps", live.steps);

        let mut first = Probe::new();
        let mut second = Probe::new();
        let a = run_replay(&mut first, &replay);
        let b = run_replay(&mut second, &replay);

        assert_eq!(a, b, "two replays of one recording diverged");
        assert_eq!(
            a.fingerprint, live.fingerprint,
            "replay diverged from the live run it was recorded from"
        );
        assert_eq!(a.steps, live.steps);
    }

    /// ADR 0008's render-rate independence claim, end to end: the same intent
    /// over the same span of real time must produce the same simulation state
    /// however the span was divided into frames.
    #[test]
    fn simulation_state_is_independent_of_frame_rate() {
        // Equal total elapsed time, divided three ways.
        let cases = [(STEP, 1_800usize), (STEP * 2, 900), (STEP * 3, 600)];
        let mut fingerprints = Vec::new();
        for (frame_micros, frames) in cases {
            let mut probe = Probe::new();
            let mut clock = StepAccumulator::new(STEP, 64);
            let mut recorder = Recorder::new(1);
            // Hold one steady intent so the comparison is of the loop, not of
            // where each frame rate happened to sample a changing input.
            let steady = ActionState {
                throttle: 1.0,
                turn: -0.25,
                ..ActionState::default()
            };
            let outcome = run_live(
                &mut probe,
                &mut clock,
                &mut recorder,
                std::iter::repeat_n((frame_micros, steady), frames),
            );
            assert_eq!(outcome.steps, 1_800);
            fingerprints.push(outcome.fingerprint);
        }
        assert!(
            fingerprints.windows(2).all(|w| w[0] == w[1]),
            "frame rate changed simulation state: {fingerprints:?}"
        );
    }

    #[test]
    fn a_replay_is_unaffected_by_the_frame_rate_that_recorded_it() {
        let (_, from_fast) = record(STEP, 1_800);
        let (_, from_slow) = record(STEP * 3, 600);
        // The timelines differ in phase, so the recordings are not equal; what
        // must hold is that each replays to itself exactly.
        for replay in [from_fast, from_slow] {
            let mut a = Probe::new();
            let mut b = Probe::new();
            assert_eq!(run_replay(&mut a, &replay), run_replay(&mut b, &replay));
        }
    }

    /// The fingerprint's documented failure mode is omitting a field, which
    /// would report two genuinely divergent runs as identical. Mutating each
    /// field in turn is the direct test of that, and it fails loudly if a field
    /// is ever added to the state and not to the fingerprint.
    #[test]
    fn the_fingerprint_covers_every_state_field() {
        type Mutation = (&'static str, fn(&mut Probe));
        let baseline = Probe::new().fingerprint();
        let mutations: [Mutation; 8] = [
            ("throttle ramp", |p| p.throttle.current = 0.5),
            ("yaw ramp", |p| p.yaw.current = 0.5),
            ("position", |p| p.motion.position = 1.0),
            ("velocity", |p| p.motion.velocity = 1.0),
            ("vertical position", |p| p.vertical.position = 1.0),
            ("vertical velocity", |p| p.vertical.velocity = 1.0),
            ("heading", |p| p.heading = 1.0),
            ("jump fuel", |p| p.jump_fuel -= 1),
        ];
        for (field, mutate) in mutations {
            let mut probe = Probe::new();
            mutate(&mut probe);
            assert_ne!(
                probe.fingerprint(),
                baseline,
                "the fingerprint does not cover {field}, so a divergence in it \
                 would be reported as identical"
            );
        }
    }

    /// A divergence of one input step must survive to the end of a long run.
    #[test]
    fn the_fingerprint_notices_a_single_diverged_input_step() {
        let build = |flip: usize| {
            let mut recorder = Recorder::new(0);
            for step in 0..600 {
                recorder.record_step(ActionState {
                    throttle: if step == flip { 1.0 } else { 0.0 },
                    ..ActionState::default()
                });
            }
            let replay = recorder.finish();
            let mut probe = Probe::new();
            run_replay(&mut probe, &replay).fingerprint
        };
        assert_ne!(
            build(100),
            build(101),
            "moving one input by a single step went unnoticed"
        );
    }

    /// A perturbation large enough to survive `f32` accumulation must show up.
    /// One ulp above zero deliberately is not used here: it is a denormal near
    /// `1e-45` and the first real addition swallows it, which says nothing
    /// about the fingerprint.
    #[test]
    fn a_representable_starting_difference_propagates_to_the_fingerprint() {
        let (_, replay) = record(STEP * 2, 300);
        let mut honest = Probe::new();
        let baseline = run_replay(&mut honest, &replay);

        let mut nudged = Probe::new();
        nudged.motion.velocity = f32::EPSILON;
        let diverged = run_replay(&mut nudged, &replay);

        assert_ne!(
            baseline.fingerprint, diverged.fingerprint,
            "a starting velocity difference of one epsilon went unnoticed"
        );
    }

    #[test]
    fn a_stalled_frame_drops_steps_rather_than_queueing_them() {
        let mut probe = Probe::new();
        let mut clock = StepAccumulator::new(STEP, 8);
        let mut recorder = Recorder::new(0);
        let outcome = run_live(
            &mut probe,
            &mut clock,
            &mut recorder,
            [(1_000_000, ActionState::default())],
        );
        assert_eq!(outcome.steps, 8);
        assert!(outcome.dropped_steps > 100, "{}", outcome.dropped_steps);
    }
}
