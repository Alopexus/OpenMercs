# MASC timing

Status: core timer arithmetic confirmed; some surrounding state flags unnamed;
**the timer itself is not MASC's own — it is shared with jump-jet fuel and is
now owned by [the shared boost timer](boost-timer.md)**

## Source identity

- Simulation module: `mercsw.dll`
- SHA-256:
  `0E3D7CCCB004EB7DC9FF8F6E9935AE1A9A71DEE3A69E52DBFD1CF42543662376`
- Main state update: preferred address `0x1003A449`
- Threshold-effect helper: preferred address `0x10032ADC`
- Evidence type: static analysis

The main update directly references the diagnostic text `MASC malfunction.`,
which supports assigning the surrounding timer to MASC rather than inferring
its role from field position alone.

## Timer behavior

**The timer is not MASC-specific.** It is the shared boost charge at object
offset `0xDF4`, and jump-jet fuel is the same field updated by the same
function. The full value of 1,810 ticks, the `delta / 4` recovery and the level
of 3 that this document reported are all properties of that shared mechanism
rather than of MASC. See [the shared boost timer](boost-timer.md), which owns
the field, the drain/recovery selector, the two sentinels and the diagnostic
paths.

Two corrections follow from that reconciliation and are recorded here rather
than left in place:

- The recovery was described as `min(1810, timer + delta/4)`. The original tests
  `timer < 1810` **before** adding, so the result can overshoot by up to
  `delta/4 - 1`. There is no `min`.
- The drain and the recovery are **mutually exclusive arms of one selector**
  keyed on a control byte and a mode field, not two independently enabled paths.

The original signed division is compiled as a bias plus arithmetic shift. For
normal positive deltas this is integer `delta / 4`.

What remains specific to MASC, and is unchanged, is the evidence that assigns
this subsystem its name: the main update directly references a MASC diagnostic
string, and the 452-tick crossing helper below is reached for the
player-controlled object.

At the confirmed 5,494-microsecond logical tick period:

```text
full active capacity = 1810 * 5494 us
                     = 9,944,140 us
                     = 9.94414 s

ideal empty-to-full recovery = 1810 * 4 * 5494 us
                             = 39,776,560 us
                             = 39.77656 s
```

The recovery duration is described as ideal because truncation occurs on each
simulation-loop update, not after accumulating fractional quarter-ticks. A
series of small deltas can therefore recover less timer value than one update
with the same total delta. Classic behavior must retain this update-boundary
effect; Enhanced behavior may use a remainder accumulator if explicitly
configured as a rules change.

## Threshold effect

For the player-controlled object, a helper detects the downward crossing of
452 ticks using the current value and the current frame delta. That boundary is:

```text
452 * 5494 us = 2,483,288 us = 2.483288 s
```

The helper emits an effect/sound call at the crossing. Its presentation meaning
has not yet been named.

## Additional rate

While MASC is active and the timer is positive, another integer field is
advanced through a floating-point expression:

```text
accumulator += level * (3 / 512) * frame_delta_ticks
```

The observed initialization level is 3, producing `9 / 512` accumulator units
per tick. The accumulator's gameplay meaning and its rounding boundary remain
open, so this formula is recorded without a stronger label.

## Reimplementation consequence

Classic mode should store the capacity as integer ticks and perform recovery
division once per legacy-style update. Tests should cover deltas 1, 3, 4, and a
multi-update sequence to ensure truncation is intentional. Enhanced mode can
offer frame-rate-independent recovery while preserving the same nominal rate.
