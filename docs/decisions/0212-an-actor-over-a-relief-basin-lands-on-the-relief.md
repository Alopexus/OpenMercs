# ADR 0212: An actor over a relief basin lands on the relief, Enhanced

- Status: **Built**, 2026-11-21 (lane basin-landing, branch
  `fleet/basin-landing`). **Unflown.** `RULE` 105, Enhanced only; Classic
  keeps the original's plane.
- The owner's words (2026-11-21, his checklist 25 notes, flying
  `out4scn1`): "skating with the jump jets on some terrain and then going
  airborne can result in the player's mech entering a strange vertical
  offset state where the external camera places the mech far beneath the
  bottom of the screen space and on the player's MFDs in the cockpit, their
  mech's 3D damage doll also appears vertically offset very low. It seems
  to resolve sometimes upon landing the mech and other times, the mech
  seems to land 'on the ground' but is vertically offset strangely above or
  below the actual terrain surface, we'll want to find the source of this
  bug and resolve it as a priority, as it is a high-impact issue." And his
  prompt for the session that built this: "A fix that changes what a
  flight's rules do is a new RULE and wants the archive suites."

## In short

**Under Enhanced, an actor with no surface within the support's band of it
stands over the relief's own height under it, not over the floor plane.**
A Mech in the air over a relief basin more than 9 m deep was told its
ground was the plane at `y = 0` and was caught standing on it, 9 to 15 m
over the drawn ground, while the client drew its body down on the relief:
the Mech far under the chase camera, the damage doll low. With the rule it
falls to the relief and lands there. Where a surface lies within 10 m of
the actor nothing changes; Classic has no relief, so nothing changes
there; every recording made before `RULE` 105 and
`MERCS_ACTOR_GROUND=plane` keep the plane.

This is ADR 0210's open item ("whether a Mech jumping more than 10 m over
a basin floor meets the plane is not measured here"), measured.

## What the original does

Both builds' physical update forms a candidate position and asks the
support query under it at the height the actor stands at (`0x100186B1`
from `0x10039200`). The query is banded: the highest candidate under the
point within `SUPPORT_BAND` (1000 units, 10 m) of that height and, with
none, the compiled floor plane, `GROUND_PLANE` (`0.0`)
(`mercs_sim::support`). The support test (`0x10039645`) then holds an actor
whose feet are at or under that height. In the original the floor is that
plane and nothing lies under it, so an actor coming down with nothing in
band lands on the ground.

## Why it fails under the relief

Enhanced's relief (ADR 0048) digs basins below the plane: on `out4scn1`
the lowest ground within 600 m of the start is 15.4 m under it. An actor
in the air over a basin is asked at its own height, and while it is more
than 10 m over the basin's floor nothing is in band and the answer is the
plane. This project's support test catches a falling actor within
`GROUND_FOLLOW_BAND` (a metre) of its ground, so the plane catches it
before the relief comes into band wherever the basin is deeper than 9 m:

- **9 to 10 m deep**: it stands on the plane for one update, the relief
  comes into band under it, and it falls again: two landings.
- **More than 10 m deep**: it stays on the plane, standing and walking 10
  to 15 m over the drawn ground, until the relief under it rises to within
  10 m; then it walks off an edge that is not there and falls.

**What is drawn.** The planted walk (`mech_gait`) is told the Mech stands
(`walk_supported` takes the simulation's `supported`) and asks the ground
under each foot with no band (`SupportSurface::height_below`), which
answers the relief. So the drawn body goes down to the relief while the
simulation's position, which the chase camera and the cockpit follow,
stays on the plane: his Mech "far beneath the bottom of the screen" and
the damage doll, which draws the same pose, "vertically offset very low".

**His flight's log** (`<flight-runs>\fleet-e-out4scn1-20261121-160757\original\client.log`,
the Catapult, the build `67e1d52f`) holds both cases: "the player lands at
0, on the floor plane" at ticks 10951, 14049 and 16092, where the ground
lines just before read -1004 to -1405; and at tick 12435 "the player lands
at 0, on the relief, -943 off the floor plane", then 284 ticks later "the
player lands at -930, on the relief". The same signature stands in older
flights: `fleet-e-bet1scn1-20261108-165157` (tick 15117, -942) and
`fleet-e-out2scn1-20261121-155134` (tick 16896, -988).

**Not the terrain made anew.** He flew it with the out1-world packages
loaded by the levers, and asked whether they cause it. They do not: the
fall needs only the relief, which every Enhanced flight has had since ADR
0048. `basin_landing` reproduces it on `out4scn1` with no package loaded,
and the bet1 flight above predates the packages by two weeks.

**How much ground.** On `out4scn1`, of the ground within 600 m of the
player's start (a 10 m grid, 14,641 samples), 12.8% lies deep enough to
catch a fall on the plane (under -900) and 8.0% deep enough to hold a Mech
there (under -1000).

**Why no check saw it.** `--probe relief-landing` drops the Mech from 4 m
over the relief's own surface, which is in band from the start; no probe
or test let one fall from over the plane.

## Decision

**Where no candidate lies within the band, an actor's ground is the
relief's height under it** (`mercs_sim::actor_ground`,
`SupportSurface::actor_ground_at`): the plane still where the relief's
cell is flat (the original's own floor, and every footprint the relief's
masks hold flat) and wherever no relief is laid (Classic, always). With a
candidate in band the answer is the banded query's, as ever. An actor over
a basin then falls until the relief, or anything else, is in band under
it, and lands there.

**Every actor's step, and nothing else.** `MissionRuntime::integrate`
hands the rule to the step of the player, of every AI actor and of a
flyer's wreck let go to fall (ADR 0057); the AI's jump forecast
(`jump_landing::landing_point`) steps the same update and takes
the same ground. The banded query's other callers keep it: the
contact-as-ground test (a contact is in band by construction), a thrown
part's and a splash's ground, the spawn checks (`settling_height` already
looks below the band).

**Why the relief and not the highest surface under the actor**
(`height_below`): as ADR 0210 has it for a shot. The relief is what dug
below the plane; anything else out of band (a structure's top under a
high jump, an authored sheet) is the original's geometry and keeps the
original's answer.

**The client reads the same ground** where it follows the Mech: the
flight log's ground line (`relief_log`), so the log says what the step was
told.

**Plumbing**, after RULE 104's at every site: `Rules::actor_ground`
(`ActorGround::{Plane, Relief}`), Plane in Classic's column and Relief in
Enhanced's; one byte at version 105 after 104's, 0 the plane and 1 the
relief: a career saved before it takes its column's and keeps its preset,
a recording before it replays the plane (`decode_ruleset`).
`FlightRules::actor_ground` onto `MissionRuntime::actor_ground` in the
session's configure (its line "actor ground: ..."); the runtime defaults
to the plane, so the soak and every harness fly the original's.
`MERCS_ACTOR_GROUND=plane|original|classic|off` or `relief|on`; the
shell's overrides, preset_restart's votes and restart, the review
launcher's Classic block and the GTX 960 census's Classic set. No options
row (no collision rule has one). The net game carries the byte in the
welcome's ruleset, so the protocol stays 24.

## Before and after

**The simulation** (`cargo test -p mercs-app --release --features instruments
--test integration basin_landing:: -- --ignored --nocapture`, the feature since
2026-12-08; `out4scn1` on Enhanced's relief
at strength 20, recipe 9, no package; the player's Mech let fall from 20 m
over the plane, from rest, its fuel spent):

| Where | Before (the plane) | After (`RULE` 105) |
|---|---|---|
| A basin 12.0 m deep, (-28700, 139800) | stands at `y = 0` at tick 427, 12.0 m over the ground, and stays | lands once at tick 546, on the relief at -1201 |
| A basin 9.5 m deep, (8300, 141800) | stands at `y = 0` at tick 427, 9.5 m over the ground; falls again; lands on the relief at tick 714 (287 ticks later; his flight's pair is 284 apart) | lands once at tick 523, on the relief at -948 |
| A basin 4.6 m deep, (8300, 153800): the control | lands once at tick 476, on the relief at -461 | the same tick, the same height |

`mercs_sim::actor_ground`'s unit tests hold the same three cases on a
level relief, and that a rise, the flat floor and no relief land the same
under both rules tick for tick.

**What the client draws** (`cargo test -p mercs-client --release --bin
mercs-client mech_gait::basin -- --ignored --nocapture`; the player's
Catapult on `out4scn1`, let fall from 20 m over the plane at (-34700,
128800), where the relief lies at -1537, the planted walk stepped every
third tick as a presented frame):

| Standing after the fall | Before (the plane) | After (`RULE` 105) |
|---|---|---|
| The simulation's origin (what the chase camera and the cockpit follow) | 0, 15.4 m over the relief | -1537, on the relief |
| The drawn pelvis against that origin | 7.0 m **under** it | 6.6 m over it |
| The lower drawn sole | 18 cm over the relief | 18 cm over the relief |

So under the plane rule the body was drawn 13.6 m lower than the camera
and the cockpit held it, its feet on the ground under the basin: the
chase view looked at empty air over the Mech and the damage doll, drawn
from the same pose, sat that far low. Under the rule the origin, the
camera and the drawn body are in one place.

## Checks

- `--probe relief-basin` (new): the client's own drop from 20 m over the
  plane over the deepest open relief near the player, on the flight's own
  relief (the column's strength, the recipe in force; the other relief
  probes pin the cap's ground, which has no basin this deep): one landing,
  on the relief. It fails under `MERCS_ACTOR_GROUND=plane`.
- The flight log's ground line reads the ground the step was told
  (`relief_log`).

## Not measured

- A thrown part or a splash over a basin (the banded query, unchanged; ADR
  0210's open item still).
- The chase camera's own ground clamp and the shadow's mark over a basin
  (`camera::Track`, `raster::shadow_height`: the banded query at the eye's
  and the actor's height): an eye or a Mech more than 10 m over a basin's
  floor still reads the plane there. Presentation only; not seen by the
  owner; left as it is until it is.
- Any cost: the relief is read only for an actor with nothing in band,
  one height from its tile.
