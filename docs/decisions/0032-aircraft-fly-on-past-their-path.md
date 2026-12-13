# ADR 0032: An aircraft whose path ends out of sight flies on

- Status: **Accepted**, 2026-09-18, at the owner's request the same day,
  after they saw `lut4scn1`'s fighters stop dead in the sky. Built in
  `mercs_sim::path_motion` (`PathMotion::fly_on`, `flies_on`) and
  `MissionRuntime::path_fly_on`. **Flown 2026-09-18**: the owner reports
  it working as expected.
- Relates to the draw reach's own departure in
  `crates/mercs-client/src/reach.rs`, which is why this one is needed.

## Context

A type 5 path task set `oneshot` ends once its last point is reached, and
the original leaves the object where it is. That is read:
`0x1000EFB1`–`0x1000EFC6` returns before touching the node, and the runner's
removal `0x1006810A` frees the task without hiding or moving it.

Missions use this to fly fighters in and away, and dropships off, to last
points far from the fight. The original's node cull is read to drop anything
past the mission's `VIEW` far, 80,000 on most maps, so a pilot there saw them
fly off and vanish. *Inference*: it conflicts with the far mountains the
owner saw on `tra1scn1`, which is why the client's reach was widened to the
fog (256,000 on `lut4scn1`). Inside that wider reach, the same objects hang
in the sky where their paths end.

## Decision

**A one-shot that stops out of the original's sight, in flight, keeps
going.** When a one-shot ends, it flies on if all of these hold:
- it stops farther than the `VIEW` far from the player;
- it stops at least 2,000 units above the ground;
- its last segment moves and does not descend.

It then carries on along that segment, at its speed, for 1,000,000 units
more, and stops. The recovered tick is untouched unless it flies on.

Measured over every one-shot in the archive, this catches the fighters and
departing ships and nothing else. Everything on the ground stays, as does
everything landing, falling or docking, and `wol1scn1`'s helicopter, which
stops in plain view. The list is in the
[register](../divergences-from-the-original.md).

**Back to the original:** `MERCS_PATH_END=classic`. The runtime's own
default is the original's (`path_fly_on: None`); the client turns it on.

## Consequences

- An object that flies on can still be shot while in range. Past the draw
  reach it is out of sight and out of the fight, as it would be vanished in
  the original.
- The rule reads the player's position at the moment the path ends. A pilot
  who later walks towards where a fighter would have hung finds it gone,
  where the original would show it hanging if they came within 80,000.
