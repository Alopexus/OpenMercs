# ADR 0281: An AI actor in `target` turns its torso onto its target (both presets, a recovery)

- Status: **Accepted**, 2026-12-17, **built, unflown**; `RULE` version 141
  (one byte after 138's). **A recovery in both presets**, in its own module
  (`mercs_sim::target_aim`). No `classic_*` function is touched.
- The tester batch's item 27 (`docs/PLAN_TESTER_FEEDBACK_03_2026-12-17.md`):
  on Crystal Storm (`mcc3scn1`, and its alternative `mcc6scn1`) "the
  artillery pieces often delay engaging the assault lance after the player
  has found it, or fire at a thin rate. Some flights are fine."

## What was measured

`mercs-session`'s instrument `artillery_diagnostic` (feature `instruments`)
flies a scene headless through the session's own assembly, puts the player
at a named place at a named second and prints one line a second for each
emplacement: its state, its target and the range, its trigger counted by
what decided it (`FireGateTrace`: not due, draw refused, out of the bearing
window, out of the pitch window, granted, held by the world, the weapon
selection holding it), the cycles it opened and the rounds it has left.

On `mcc3scn1` the find is the player's objective 2 (reach within 400 m of
the lance's marker); it activates the artillery group's destroy order on the
lance's first pair. The three `turreti` stand at `(-8000..-500, 47.2 m,
-15500)`, the lance about 960 m south-east. Every gun's state was `target`
from the find on (`target` becomes `attack` inside 350 m), its bearing error
**-18.8 to -21.6 degrees and closing only as the lance walked west**, and
every decision that came due was refused by the bearing window
(`brg 3..13` a second, `granted 0`) until the lance's own walk brought it
inside ten degrees of the gun's hull. The first shell came **31 to 49 s**
after the find for the guns on the lance, at every one of four places the
player was put, under Enhanced, Classic, Enhanced with `RULE` 110 back to
both builds' height, and Enhanced with the line-of-fire rule off.

## What the binary says

Read in the 16-bit `mercsw.dll` (decompiled and disassembled; listings kept
local).

- The generic handler `0x10009CD7` runs state 2 (`target`): it clears the
  two fire controls (`+0x25`, `+0x27`), asks avoidance, and where avoidance
  does not hold the drive, the throttle helper and the yaw helper
  `0x1000A3B9`, which writes the leg yaw and **answers the bearing to the
  target from the legs' heading** (`0x1000AC7D`: `+0xD4 - +0x60`, wrapped);
  where avoidance holds it, `0x1000AC7D` itself. Then the firing dispatcher
  `0x10005370` with that bearing, every update.
- The dispatcher runs `0x100053AF` where `+0x1C0` is set (the leading
  routine, ADR 0240) and `0x10005633` where it is not. **The plain routine**:
  - subtracts the torso's pan `+0x6C` from the bearing it is handed
    (`0x1000564A`, `fsub dword ptr [eax+0x6c]`) and tests that against
    `[0x10087058]` 10.0 and `[0x1008705C]` -10.0: **the window is taken
    against the torso**;
  - **whatever the decision**, ends by writing the torso's pan command,
    drive `+0x04`: `0x1000A35D(ai, bearing, 0)` (the bearing as handed,
    `[ebp+0x0C]`, times `[0x100870D8]` = 1/11,520, held to 1/64 by
    `0x1000B97F`), times `[0x10087064]` 4096 (`0x10005806` to
    `0x10005825`); that is the bearing from the legs, up to 180 degrees.
    The tilt command follows, as ADR 0240 records.

So ADR 0240's reading that "the plain path leaves the torso alone" in
`target` was wrong: both routines ask the torso for the pan, and both take
the window against it. For a Mech walking at its target the legs face it and
the pan is small. For an emplacement (`docs/behavior/class-3-emplacements.md`)
it is everything: its legs never turn, and its control update takes the pan
command as its pan target.

## The rule

`Rules::target_aim` (`TargetAim::{Legs, Torso}`), the byte 0 and 1:
**`Torso` in both columns**. The runtime's `target_aim` (default `Legs`, so
every harness and the soak aim as before). In the target state's firing
branch, under `Torso` every pilot, and under `Legs` a leading pilot alone
(`RULE` 118), is asked for the pan its legs are short by, clamped to its
torso's limit, as the attack state asks it, and its window is the bearing
less the torso's heading plus the closing aim's residual. Under `Legs` a
plain pilot's torso is not asked and its window is the steering's bearing
from the legs, as before.

A recording made before 141 decodes `Legs`. A career saved before 141 takes
its column's, `Torso`. **No lever**: both columns hold the same value, and
the rule is a recovery.

**Departures of this port, stated.** The pan is asked in degrees, as the
attack state's port asks it; the original's command is the bearing in steps
of 4096/11,520 of a unit, truncated (2.8 degrees), which matters only inside
the ten-degree window.

## What it does

The same instrument, the same four places and four cases, under the rule:
the first cycle **1.4 to 4.5 s** after the find for every piece, both
presets. `lut6scn1`'s three pieces, the player standing, open at 7.2 to
7.8 s where they opened at 29.4 to 32.4 s; `iva1scn1`'s two turrets, the
player put 400 m off, open 2.2 to 2.7 s after he arrives where they did not
open in 100 s. `mcc6scn1`'s artillery is three tanks, not emplacements, and
opens within 2 s before and after.

**What it does not change**: under Enhanced, a piece on `mcc3scn1`'s butte
that takes one of the two raiders standing under the butte's rim has every
shot held by the line-of-fire rule (ADR 0035; the butte, collider 0) and
never returns to the lance. That is not this rule's.

**Decided by the owner, 2026-12-17**, on the measurement: the rule stands as
built, every AI pilot in `target` and both columns, and a piece holding its
fire on a raider under the rim is accepted as it is: the line-of-fire rule
is doing what it is for.

## Consequences

- An emplacement in `target` turns its guns onto its target, in every scene
  that places one (27 spawns in 13 scenes).
- Every AI Mech in `target` pans its torso by the bearing its legs are short
  by and fires by its torso's bearing, as in the original.
- Recordings replay as flown; the standard runs are unchanged.
