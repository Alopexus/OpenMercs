# ADR 0009: What owns a mission at runtime

- Status: Accepted
- Date: 2026-08-17
- Depends on [ADR 0006](0006-in-repository-rendering.md), whose crate boundaries
  this works within rather than revises.
- Depends on [ADR 0008](0008-fixed-simulation-step.md), which specifies the loop
  this aggregate is driven by.

## Context

The M4 gate is met and there is still **no playable client**. The reason is
narrow and specific: `mercs_app::runner::Simulation` is a trait, and its only
real implementation is `MissionSoak` — a struct in `crates/mercs-app/tests/integration/soak.rs`.
The loop, clock, input contract, replay format and session state machine are all
real, headless and tested. The thing in the middle is a test fixture.

That was deliberate. The Stage 7 handover records that what a mission-level
aggregate should own is a design question, and that a soak is the worst place to
answer it. This ADR answers it.

The binding constraint is that **`mercs-sim` depends on nothing at all**. That is
not an accident of the current graph; `crates/mercs-app/tests/integration/architecture.rs`
asserts the exact dependency set of every crate and fails the build if
`mercs-sim` acquires even one. Any answer that puts archive decoding next to the
kernels is therefore excluded before it is evaluated.

## Evidence

`MissionSoak`'s own fields sort into three groups, and the comments in the file
already say which is which.

**Genuine mission state**, none of which needs an archive: `mech`, `input`,
`gravity`, `projectiles`, `mission`, `world`, `actors`, `actor_handles`, `bound`,
`kinds`, `observers`, `tick`.

**Harness stand-ins, self-labelled as not recovered.** A single flat `damage`
threshold stands in for actor structure, because the soak does not build a
chassis for every spawn. And `aim` is a scripted target held on the Mech's own
firing line, which has to *follow* the Mech because it would otherwise be left
behind at 82 units a tick. The file states plainly that this is why the run's
1,150 of 1,150 impacts is a harness figure.

**Soak instrumentation**: `peak_projectiles`, `peak_heat`, `shutdowns`,
`was_shut_down`, `fired`, `refused_spawns`, `landed`.

And `step()` does not fly the Mech from input. It overrides `actions.throttle`
with a sine wave and synthesises turn, jump, torso pan and fire from `tick % N`.

**So "there is no pilot that flies" is not a separate gap from the aggregate
question. It is the same seam.** The aggregate never learned to take orders, and
a scripted pilot was hard-coded into the step in place of one.

## Decision

**A mission aggregate owns the state of one running mission and consumes intent.
It does not read archives, and it does not decide who supplies the intent.**

Three placements follow from the constraint, and each crate's dependency set is
unchanged:

- **The aggregate lives in `mercs-sim::mission_runtime`**, as `MissionRuntime`.
  Pure state plus a step that consumes intent. No I/O and no archive, so
  `mercs-sim` keeps its zero dependencies and the aggregate stays testable without
  `MERCS_PRJ`. It is a sibling of `mercs-sim::mission` rather than part of it,
  because that module is already two thousand lines of mission-table rules and the
  runtime is a different thing: `mission` is what an `MTBL` says, `mission_runtime`
  is one playing of it.
- **Assembly lives in `mercs-assets`.** Turning archive bytes into a populated
  aggregate is exactly what that crate already does in `chassis.rs` and
  `groups.rs`, and it is the crate that already depends on both `mercs-formats`
  and `mercs-sim`.
- **The `Simulation` implementation lives in `mercs-app`**, as a thin adapter,
  because that is where the trait and the loop are.

**Intent arrives through a controller seam.** The aggregate is stepped with a set
of per-actor intents; it does not know whether an intent came from a human's
`ActionState`, from an AI, or from a script. This is one seam, not three: the
playable client and the combat AI plug into the same place.

**Instrumentation is an observer, not aggregate state.** Peak heat, shutdown
counts and refused spawns are questions a soak asks. They do not belong to a
mission, and leaving them on the aggregate would make it a soak permanently.

## Consequences, including what it costs

**The stand-ins are promoted unchanged, and stay labelled.** Moving code and
changing behaviour at the same time would leave neither verifiable. The flat
damage threshold and the scripted following target are carried across exactly as
they are, still marked as harness choices rather than recovered rules. Retiring
them is separate work with a real prerequisite: per-actor damage needs a chassis
built for every spawn, and retiring the scripted target means something has to
actually aim, which is AI.

**The move must be provably behaviour-preserving.** The soak's fingerprint is the
instrument for that, and it is exact rather than approximate.

**A scripted pilot becomes a controller implementation** rather than an `if` in
the step. The soak keeps its sine waves; they simply arrive through the seam that
a human will later use. This is what keeps the fingerprint identical while still
opening the path for input.

**`mercs-sim` grows a larger module without growing a dependency.** That is the
trade: the kernels crate becomes less purely a collection of small transitions,
in exchange for the aggregate being reachable by tests that need no archive at
all. The architecture test continues to guard the boundary that matters.

## What must be tested

1. **The soak's fingerprint is bit-identical across the move.** The baseline is
   `327,630` steps and fingerprint `0x354a8f06502b7b3b`, with 1,150 impacts, peak
   heat 93.49 and 102 thermal shutdowns. A different fingerprint means the move
   changed behaviour, whatever else the tests say.
2. The architecture test still passes unmodified, proving no crate acquired a
   dependency to make this work.
3. The aggregate can be constructed and stepped **without an archive**, so that
   mission-level behaviour is testable in CI rather than only against `MW2.PRJ`.
4. A controller supplying constant intent produces the same result as the
   equivalent hard-coded step, which is what establishes the seam is transparent.

### How it came out

All four hold. The soak reports **`0x354a8f06502b7b3b` over 327,630 steps** after
the move, bit-identical to the baseline above, with the same 1,150 impacts, the
same 93.49 peak heat and the same 102 shutdowns. The architecture test passes
unmodified, so no crate acquired a dependency. Four new tests in
`mercs_sim::mission_runtime` construct and step a runtime with no archive at all,
including one that runs two runtimes side by side and compares position and heat
by bit pattern rather than by value.

## Related

- [ADR 0006: In-repository rendering](0006-in-repository-rendering.md) — the
  crate boundaries this works within
- [ADR 0008: Fixed simulation step](0008-fixed-simulation-step.md) — the loop
  that drives the aggregate
- the earlier project notes —
  why this was deferred and what the gate does not claim
- Phase 3 execution plan
