# Mission and objective timing

Status: mission clock, activation timestamps, deadline comparisons, mandatory
aggregation, and serialized objective records confirmed

## Source identity

- Simulation module: `mercsw.dll`
- SHA-256:
  `0E3D7CCCB004EB7DC9FF8F6E9935AE1A9A71DEE3A69E52DBFD1CF42543662376`
- Mission/objective update: preferred address `0x100421E6`
- Per-objective update: preferred address `0x1004154A`
- Objective-data loader: preferred address `0x1003FCA0`
- Objective reset: preferred address `0x100426D3`
- Evidence type: `static`

## Whole-second mission clock

Mission logic derives a separate integer clock from the absolute simulation
tick counter:

```text
mission_seconds = absolute_ticks / 181
```

At the 5,494-microsecond logical tick period, one legacy mission second is:

```text
181 * 5494 us = 994,414 us = 0.994414 wall-clock seconds
```

The displayed mission countdowns and completion timestamps use this integer
clock. They are therefore quantized and run approximately 0.562 percent faster
than nominal wall-clock seconds under the requested timer period.

## Star-level deadline

Resetting a star stores the current mission second as its start time. While its
status is in progress, timeout occurs when:

```text
configured_duration_seconds > 0
and mission_seconds - start_seconds >= configured_duration_seconds
```

The completion second is stored when the star succeeds, fails, or times out.
The star result is aggregated from objectives serialized with requirement `M`.
The `O` and `N` classes do not participate in this mandatory-result check.

## Objective activation and deadline

An objective does not receive its start timestamp merely because it exists in
the mission data. On the first update for which its prerequisite expression is
active, the engine stores the current mission second and marks the objective as
active.

For objectives with nonnegative duration and start values, the recovered
per-objective expiration predicate is:

```text
configured_duration_seconds < mission_seconds - activation_seconds
```

This comparison is strict. An objective with duration `D` is not expired at
elapsed `D`; it first counts as expired when the quantized elapsed value reaches
`D + 1`. This differs from the star-level `>=` comparison and must be preserved
in Classic mode.

When an objective reaches a terminal state, its completion timestamp is set to
the current mission second. Control kinds can mark another group or objective
successful or failed, toggle objective visibility, or reset a group/objective.
Their numeric identifiers and serialized operands are documented in
[BWD containers and MTBL mission tables](../formats/bwd-mtbl.md).

**A control record has no deadline of its own and does not need one**: it
completes with success at the moment its operation applies, which is the first
pass on which its prerequisite expression is satisfied. See
[mission objective predicates](mission-objective-predicates.md).

## Update ordering

The main loop updates simulation time and gameplay systems before calling the
mission/objective update. The objective pass recomputes `mission_seconds` from
absolute ticks and then walks the stars **one at a time**, doing all of the
following for each before moving to the next:

1. updates every one of that star's objectives, in record order;
2. derives that star's success, failure, or timeout, and records a newly terminal
   star's timestamp; and
3. selects that star's next displayable objective — the first record whose
   prerequisite expression passes and whose kind carries no control bit.

Two properties of that ordering are load-bearing and are specified in
[mission objective predicates](mission-objective-predicates.md): a control record
applies **inside** the pass, so a record visited later in the same star sees it;
and every record is evaluated even when its star has already resolved, because
only step 2 is gated on the star still running.

Because activation and expiration use the same quantized mission clock, no
sub-second objective progress is retained.

## Reimplementation consequence

Classic mode should expose a dedicated `MissionSecond` integer derived with
division by 181. Tests should distinguish star `>=` deadlines from objective
`>` deadlines and cover activation immediately before and after a second
boundary.

Enhanced mode may use exact fixed-step durations, but mission imports should
state whether a duration is interpreted with Classic quantization or modern
elapsed time.
