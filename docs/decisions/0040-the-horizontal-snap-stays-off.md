# ADR 0040: The horizontal velocity snap stays off

- Status: **Accepted**, 2026-09-24. The decision is the owner's, on the
  measurement below. It applies [ADR 0007](0007-classic-numerical-behaviour.md)
  and holds in Classic as well as Enhanced: there is no lever.
- Closes the long-open item "whether to turn the post-integration horizontal
  snap on" (`REMAINING_WORK.md`, design notes, project notes).

## Context

The physical update zeroes an `X` or `Z` velocity strictly inside `±1/16`
after integrating (`0x10038EFA`, `0x10038F21`) and writes the snapped values
back to the working velocity (`0x100398BC`). Its purpose is to stop a Mech
that has been told to halt from creeping on a decaying residual.

This project recovered it and left it off, because turning it on welds actors
to buildings. A collision leaves a velocity under a sixteenth, the snap makes
it zero, the step becomes zero, and the solver's step-of-nothing arm
(`0x1003464B`) re-counts the contact for ever. On `sol1scn1` sustained contacts
went from 20 to 37,440. For weeks the reading was that some unstick rule was
missing. None was found.

## What the measurement showed

**The original does run the snap.** The three reference captures that log
velocity (runs 0005, 2 and 3, 32,011 records) never hold a written-back
horizontal velocity strictly inside `±1/16`. Every axis that starts from zero
starts just above the threshold (0.0629, 0.0638, 0.0640, …). In run 0005 the
Mech drove on `Z` alone for all 8,145 records, the axis lock the snap implies.

**The weld comes from the step size.** The drive moves an axis toward its
target by `(target − v) × dt / 90.5` per update, so its first gain from rest
is `target × dt / 90.5`. The original ran the update once a frame, with
`[0x100A6644]` ticks in it: six to twelve on period hardware, one to four in the
VM captures. This project runs it once a tick, `dt = 1`. The smallest target
component that can start an axis from rest is therefore:

| Ticks per update | Smallest target that starts an axis |
| --- | --- |
| 1 (this project) | 5.66 units a tick, above a Mech's top speed of about 2–3 |
| 6 | 0.94 |
| 12 | 0.47 |

On the hardware it was written for, the snap only did what its constant says.
At one tick an update it traps any Mech a wall has stopped. Traced on
`sol1scn1`: the welded actor stands for 12,000+ ticks at full throttle with its
`X` velocity exactly zero. This is ADR 0007's class, a quantity computed by a
nonlinear function of the frame delta.

**Two rate-independent versions were tried and reverted.**

- Carrying the snapped remainder into the next update ended `sol1scn1`'s weld
  (20 against 14 sustained contacts), but over all 108 scenes contacts still
  rose from 20,079 to 102,682. A collision replaces the velocity every tick
  and drops the carry, so a sideways component never builds.
- Snapping only the step and not the velocity was worse, at 141,950.

The census also over-counts: any snap produces zero-length steps, and the
solver re-counts contact on each.

## Decision

**The snap stays off.** It is not reproduced, in Classic or Enhanced, because
what it does at this project's step size is not what it did in the original.
The recovered rule stays in `MechState::horizontal_velocity_snap` as a
documented reproducer, and `mission_collision::the_snap_still_welds` stays as
the record of why.

The alternative is to emulate the original's frame by applying the snap every
N ticks. It is not taken, because it needs a reference frame rate the project
would have to invent.

## Consequences

- **What a pilot could notice is a few centimetres.** With the snap off, a Mech
  told to stop creeps on its residual after the velocity falls under `1/16`,
  at most `0.0625 × 90.5 ≈ 5.7` units in all. A walk from rest is not
  axis-locked for its first ticks. Recorded in
  [the divergences register](../divergences-from-the-original.md).
- The soak does not move: the snap was already off.
- When a recovered per-update threshold misbehaves, work out the quantity at
  the original's delta first. The captures carry the frame delta at `+0x0C`.
