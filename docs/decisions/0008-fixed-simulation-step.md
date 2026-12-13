# ADR 0008: Fixed simulation step

- Status: Accepted
- Date: 2026-08-16
- Closes the "fixed simulation step" item in
  [open decisions](0000-open-decisions.md).
- Depends on [ADR 0007](0007-classic-numerical-behaviour.md), whose reasoning
  this extends from per-frame truncation to per-frame integration.

## Context

Phase 3 requires deterministic replays compared against reference captures.
[ADR 0007](0007-classic-numerical-behaviour.md) removed per-frame truncation
artefacts by carrying remainders, but that does not by itself make a replay
reproducible: `f32` accumulation under a varying frame delta still depends on
how the elapsed time was divided into frames.

The original ran its physics on a **variable** frame delta — `current_ticks -
previous_ticks` against a 5,494 µs Miles timer — not on a fixed step. Adopting a
fixed step is therefore a departure from the original's structure and needs
justifying rather than assuming.

Before deciding, the cost was measured rather than asserted.

## Evidence

Two kernels were transcribed and evaluated in `f32` at step sizes from one tick
to the whole interval, at **identical total elapsed time**.

**The axis integrator is step-size invariant.** Over 180 ticks of free fall,
positions across step sizes of 1, 2, 3, 5, 6 and 180 ticks span

```text
min -383.61038   max -383.60995   spread 0.0001%
```

against an exact continuous value of `-383.61017`. For constant acceleration the
expression is algebraically exact at any step, and the residual is pure `f32`
rounding. **Physics integration therefore costs nothing.**

**The 180-tick walk is part of that figure, not incidental to it.** Because the
residual is rounding rather than method error, it grows with the number of
additions: the same sweep spreads 4.7e-7 over 180 ticks, 2.8e-5 over 5,400 and
1.4e-4 over 32,580, and vanishes entirely at an acceleration that rounds
cleanly. A longer walk showing a larger spread is therefore **not** a refutation
of this measurement, and the conformance suite asserts both figures so that the
basis cannot be lost. The claim — that the spread is accumulation and not step
size — is what survives at any length.

**The control ramps are step-size sensitive, and substantially.** The ramp
advances `step = elapsed * (target - current) / duration`, which is Euler
integration of an exponential approach with time constant `duration`. Larger
steps are simply coarser Euler:

| Elapsed | One whole step | 1-tick steps | Difference |
| ---: | ---: | ---: | ---: |
| 3 | 0.06666667 | 0.06519616 | −2.2% |
| 9 | 0.20000000 | 0.18311398 | −8.4% |
| 45 | 1.00000000 | 0.63624644 | **−36.4%** |
| 90 | 1.00000000 | 0.86768329 | −13.2% |

A single step covering the whole 45-tick time constant saturates straight to the
target; the same interval in one-tick steps reaches 0.636, which is the analytic
`1 − e⁻¹ = 0.632`.

**The decisive measurement is that the original already varied.** The same ramp
over 180 ticks, at the frame deltas the reference machine actually produced:

| Frame delta | Approximate rate | Ramp value |
| ---: | --- | ---: |
| 5 | ~35 fps, Glide | 0.98560 |
| 3 | ~60 fps, DirectDraw | 0.98407 |
| 2 | ~90 fps | 0.98329 |
| 1 | fixed step | 0.98249 |
| — | analytic limit | 0.98168 |

**There is no single faithful ramp curve.** The original's ramp behaviour was a
function of the machine's frame rate, and this project has measured two
different frame rates on one machine merely by changing renderer. Under
ADR 0007's discriminator — *does the value depend on how elapsed time was
divided into frames?* — the ramps are frame-rate-derived, and reproducing any
one of those curves would be reproducing an artefact.

## Decision

**Adopt a fixed simulation step of one logical tick — 5,494 µs, ~182.0167 Hz —
decoupled from the render rate.**

- The simulation advances in whole ticks. The main loop accumulates real time
  and runs however many whole steps have elapsed.
- **Rendering interpolates between the last two simulation states** for
  presentation. Interpolated values are presentation-only and never feed back
  into simulation.
- **Input is sampled per render frame and applied at the next simulation step**,
  as a normalized action set. Device input does not reach the compatibility
  rules directly, which the movement specification already requires.
- Replays record the input timeline and the seed. Replaying the same timeline
  must reproduce simulation state exactly.

### Why one tick rather than a coarser fixed step

It is the finest step the recovered clock permits, and finer is strictly closer
to the analytic solution the ramp expression approximates. Every coarser step
overshoots it. Choosing the tick also means the step is a recovered quantity
rather than an invented one — no rate that never existed appears in the engine.

## Consequences, including what it costs

**Classic ramp curves will not match any particular original frame rate
exactly.** They will sit at the fine-step end of the family the original spanned,
about 0.3 percent from the ~35 fps end and 0.08 percent from the ~90 fps end
after four time constants, and further apart during the early transient where
the 36 percent figure above applies.

This is the same trade ADR 0007 made, applied to integration instead of
truncation, and it is accepted for the same reason: the alternative is not
fidelity but arbitrariness, since it would mean picking one machine's frame rate
and calling it canonical.

**Control ramps are classified as frame-rate-derived** in the conformance suite.
They are asserted against the *rule* — Euler approach with the recovered time
constant — and not against a captured value. Physics integration, by contrast,
stays **rule-derived** and is compared against captured values directly, because
the measurement above shows it is step-invariant to 0.0001 percent.

**The documented minimum drive response is unaffected.** The 45-tick figure is a
minimum, and under a fixed step the ramp approaches its target over at least
that interval rather than snapping to it, which is if anything closer to the
specification's intent.

**Simulation cost is bounded and known.** At most 183 steps per wall second
regardless of render rate, and the kernels are small integer and `f32`
arithmetic.

## What must be tested

1. A recorded input timeline replayed twice produces **bit-identical**
   simulation state. This is the whole point and is tested in Stage 2, before
   anything is drawn.
2. Simulation state is independent of render rate: the same timeline at 30, 60
   and 144 fps produces identical state.
3. The accumulator never spirals — a long frame runs a bounded number of catch-up
   steps and the excess is dropped rather than queued.
4. Interpolated presentation values never write back into simulation state.

## Related

- [ADR 0007: What "Classic" means numerically](0007-classic-numerical-behaviour.md)
- [Primary Mech movement](../behavior/mech-movement.md) — the ramps and the
  integrator
- [Legacy simulation clock](../behavior/simulation-clock.md) — the 5,494 µs tick
- Phase 3 execution plan — Stage 0
