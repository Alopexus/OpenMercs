# ADR 0235: A scripted ground vehicle rests on the relief, Enhanced

- Status: **Built**, 2026-12-06 (branch `fleet/wr4-cars`). **Unflown.** `RULE`
  114, Enhanced's column only.
- The owner's words (his checklist after flying build `wr3-1-e3056296`,
  2026-12-06): "bet2scn1 the armoured cars are under the terrain relief,
  similar to other scripted vehicle paths in other missions, we need to
  override this so that they always sit on top of the terrain relief, not
  on the original ground-plane layer."
- Related: [ADR 0220](0220-a-flying-path-clears-the-terrain.md) (`RULE` 109,
  a flying path held over the terrain; it measured the relief's route
  corridor laid mirrored in z, and the owner put that on the backburner);
  [ADR 0221](0221-each-actor-rests-on-its-own-ground.md) (`RULE` 110, each
  actor rests on its own ground); ADR 0048 and 0212 (the relief, and an
  actor's ground over it, `RULE` 105).

## In short

**bet2scn1's armoured cars are path tasks, not actors, and nothing asks the
ground under a path task.** The two cars (`V_BCOP`, `BET2ARE2` and
`BET2ARE3` key 1) are placements a type 5 path task moves: each tick the
task writes its authored point and heading to the node
(`mercs_sim::path_motion`), at `y = 0` on the original's flat plane. Under
Enhanced the relief stands over that plane, and the simulation's relief is
the one the client draws (level 0 of `terrain_tiles` is the simulation's
tile exactly). `RULE` 110 is asked only in an actor's step
(`MissionRuntime::integrate`), and `RULE` 109 only lifts a path that flies,
over terrain sheets and not the relief. The relief was meant to hold a
level corridor along every route (`relief_masks`, `routes`), but lays it
from the path's points without the z flip the placement makes (ADR 0220),
so bet2's corridor runs z -1,964 to 400 m while the cars drive z -400 to
1,962 m. Flown as a flight flies them, idle: on the plane and on flat
relief to z 605 m, then up to **19.35 m under the relief** (z 892 m, 131 s
in), through to z 1,500 m, and they end **10 m over a basin**.

From `RULE` 114, under Enhanced, a path task that drives rests on the
relief where it rides the open plane: raised to it and pitched and rolled
to its slope. Its course across the ground and its timing are the
authored path's.

## The census (before the rule)

`mercs-session`'s `scripted_ground` (`scripted_paths_against_the_relief`,
an ignored archive test; the table
`<lane-scratch>\world-remake-4\cars\census1b\paths.tsv`, after the
rule `census3\paths.tsv`): every path task of the 108 mission scenes, the
scene started as a flight under Enhanced starts it (the relief installed,
recipe 11), each task flown alone as authored through one cycle, its node
sampled every 5 ticks against the relief under it. 87 path tasks in 63
scenes with relief; **25 never rise 10 m over the plane** (`RULE` 109's
`OnTheGround`), every one solid, authored at exactly `y = 0` with its
model's floor at its node. No water stands over any of them. The worst,
on the plane in the open (no surface of the world's own in band or over
it):

| Scene | Task, model | Under the relief at worst | Over a basin at worst |
|---|---|---|---|
| med1scn1 | `MED1ARE6`, `V_BFLEEA` (truck) | 67.94 m | 0 |
| med1scn1 | `MED1ARE3`, `MED1ARE4` (trucks) | 60.86 m | 11.58 m |
| wol4scn1 | `WOL4ARE2`, `S_1SAVAN` (hovercraft) | 31.84 m | 1.26 m |
| wol2scn1 | `WOL2ARE2`, `S_1SAVAN` | 21.54 m | 20.17 m |
| **bet2scn1** | **`BET2ARE2`, `BET2ARE3`, `V_BCOP` (the cars)** | **19.35 m** | **10.09 m** |
| iva2scn1 | `IVA2ARE4` key 4, `S_1CLUDA` | 10.09 m | 0.14 m |
| iva4scn1 | `IVA4ARE4` key 4, `S_1CLUDA` | 6.50 m | 10.57 m |
| tra3scn1 | six `S_1CLUDA` | 4.10 m | 33.19 m |
| iva2scn1, iva4scn1 | key 1, `S_1CLUDA` | 1.06, 0.53 m | 11.61, 13.74 m |
| med1scn1 | `MED1ARE2`, `5`, `7` (trucks) | 0 | 11.58 m |
| iva2scn1, iva4scn1 | key 7 | 0 (never over relief) | 0 |
| tra2scn1 | three `S_1REIVR` | 0 (never over relief) | 0 |

med1's trucks drive through a tunnel under a mountain sheet (179 to 186
samples under cover); the relief under cover is flat on every row (the
masks hold it so). The MercNet maps hold no path task.

Not ground, and left: `lut2scn1` and `lut5scn1`'s shot-down hull
(`S_1MBODY`, a path that flies) comes to rest on the plane 57.3 and 61.4 m
under the relief, and its wing (`S_1LWING`) 43.5 and 57.0 m: craft, which
the owner's words do not reach (`RULE` 109 left them where they crash).

## Decision

`mercs_sim::path_ground::PathGround`, `RULE` version 114, one byte after
113's:

- **`Authored`**: both builds'. Classic's column (Classic lays no relief),
  every recording made before 114, the soak and the harnesses (the
  runtime's default); `MERCS_PATH_GROUND=authored` (`original`, `classic`,
  `off`).
- **`OnRelief`**: Enhanced's column.

**Which tasks drive** (`path_ground::drives`): a placement with a solid
collider and no grounded part (a carrier's shadow sheet), every point of
whose path stands under 10 m over the plane (`RULE` 109's
`FLYING_HEIGHT`). The census's 25, and no craft.

**Where it rests** (`path_ground::rest_at`), asked each tick its step
moves it, at its node as the path puts it:

- the node within 1 m of the plane (`PLANE_BAND`): a deck, a roof or a
  pit is not the plane;
- **no surface of the world's own under the node within that band or
  anywhere over it** (`SupportSurface::structure_over`: a static box's top
  or a static polygon of either facing, not removed; not the relief, not
  anything a path task moves, not the plane). **This is how the rule tells
  a bridge from the ground**: a car on a bridge's deck has the deck in
  band under it and keeps its height; one under a bridge, in a tunnel or
  under a roof has a surface over it and keeps its height (and the masks
  hold the relief flat there anyway: the census's `under_closed` is 0 on
  every row);
- the relief not flat round it: where all five samples stand on flat
  cells (a road, a clearing, the ground the masks hold under a structure)
  the transform is its step's, to the bit.

**To what**: the relief's height under the node, or the mean of the
relief 1 to 8 m away along `+x`, `-x`, `+z`, `-z` (the task's footprint,
its colliders' furthest reach about the node) where that is higher, added
to the node's authored height; and the whole placement turned about its
node by the least turn that takes straight up to the plane those four
samples make (`path_ground::rested`), so a wheeled or tracked hull pitches
and rolls with the slope it climbs. A vehicle comes down into a basin as it
climbs a hill: "always sit on top of the terrain relief".

The transform is changed where the step makes it
(`MissionRuntime::step_path_tasks`, after the task's step, before its carry),
so the colliders, the hit box, a static standing on it, its plumes and its
sounds, and the drawn model (the client draws `MovingPlacement::carried`)
all go with the hull. `MovingPlacement::rest` says what was done.

**A net game's server** rests them as its match's ruleset says and sends
the transform, which a client presents as it is (`present_path_task`); a
Classic match keeps the path. The protocol is unchanged.

## What it moves

The census under the rule (each task flown alone, `path_ground::settle`
after each step as the runtime does): **20 tasks in 7 scenes** are rested
(bet2scn1, med1scn1, wol2scn1, wol4scn1, iva2scn1, iva4scn1, tra3scn1);
the other 5 ground tasks never ride relief that is not flat; every other
path task is never touched (the census asserts both, and that a task the
rule did not rest stands where its path put it).

| Task | Under the relief, after | Over it at worst | Steepest tilt | Rise in a tick at worst |
|---|---|---|---|---|
| med1scn1 `MED1ARE6` | 0.00 m | 4.23 m | 55.3° | 0.39 m |
| med1scn1 `MED1ARE3`, `4` | 0.00 m | 2.34, 2.39 m | 40.6, 40.8° | 0.30, 0.29 m |
| wol4scn1, wol2scn1 hovercraft | 0.00 m | 1.50, 0.42 m | 36.8, 19.1° | 0.69, 0.15 m |
| **bet2scn1's cars** | **0.00 m** | **0.62 m** | **21.0°** | **0.03 m** |
| iva2, iva4 key 4 | 0.00 m | 1.13, 0.94 m | 20.1, 21.9° | 0.05, 0.06 m |
| tra3scn1's six | 0.00 m | 0.35 m | 13.5° | 0.01 m |

"Over" is the hollow's lift (the mean of the four samples over the centre
in a fold of the ground), greatest where med1's trucks meet the foot of
the relief's cliffs (recipe 11's risers up to 74°), which they climb as
the route takes them. The largest rise in a tick is the hovercraft's
climb at 97 m/s across the ground. No task's largest rise is a tick in
which the rule takes it or lets it go (the census reports it).

## Tests

- `mercs_sim::path_ground`'s unit tests: a ground path drives, a flying
  one, a bodiless one and a carrier with a grounded sheet do not; a node on
  the plane rests on a ramp at its height and takes its one-in-ten slope;
  the hollow at the ramp's foot; flat relief, no relief, a node 2 m off the
  plane leave it; a deck at its height or a roof over it leaves it, a pit's
  floor under the band does not; the turn is about the node and rigid;
  the runtime's settle rests a driving task and leaves a flyer.
- `mercs-session`'s `scripted_ground` (archive):
  `bet2_cars_rest_on_the_relief` flies bet2scn1's first 200 s as a flight
  flies it: the path as authored (a Custom ruleset, the control) runs each
  car 19.35 m under the relief; Enhanced rests it on the relief at every
  sample over it (0.00 m under, 0.62 m over at worst), its up the rule's
  normal, tilted up to 20.9°, its course across the ground the control's
  to the millimetre; under Classic, and Classic with the rule turned on,
  no relief and the same path. `scripted_paths_against_the_relief` is the
  census above, with its assertions.
- The plumbing's: `mercs-campaign` (the save fixture re-pinned), `mercs-shell`,
  the client's campaign, preset restart and standard run.

## Checks

On `fleet/wr4-cars` (2026-12-06; the commands and logs in
`<lane-notes>\wr4-cars.md`):

- **In the client on bet2scn1** (the shading review's clip at tick 23,710,
  131 s in, two fixed cameras over the drawn relief, the launcher's dry run
  of build `wr3-1-e3056296`, `MERCS_JOYSTICKS=off`): build `wr3-1-e3056296`
  and this branch with `MERCS_PATH_GROUND=authored` show no car (both inside
  the hill); this branch as Enhanced flies it shows both on the slope,
  tilted, the probe printing their nodes at 19.35 and 18.35 m.
  `<imports-share>\remake\world\world-remake-4\cars\s1\`
  (`bright-side.jpg`, `bright-high.jpg` four times brighter: bet2 flies at
  night; `sheet-bet2-cars-s1.jpg` as rendered).
- The touched crates' tests (sim, app, campaign, session, shell, client):
  3,813 passed, none failed. Clippy with warnings denied, clean; rustfmt
  clean.
- The fleet's `sp` phase on `a6828a88`: 11 of 11 replays matched every
  checkpoint, the soak's fingerprint `0x59a0704d2ca632d2` unchanged (a
  recording pins its ruleset, the soak the runtime's default).
- The `mercs-server` suite on `68b03320`, last and alone: 136 passed, none
  failed.
- **Not checked**: the archive suites (a simulation crate changed, so they
  are due before a flight build). No flight.

## Consequences

- `RULE` version 114, one byte after 113's: 0 authored, 1 on the relief.
- A save before 114 takes its column's value and keeps its preset; a
  recording before 114 replays as flown.
- The cost: per driving task per tick, one support walk at the node and
  five relief heights (from tiles the field caches).

## Not built

- **The corridor**: the relief still lays each route's level corridor
  mirrored in z. Mending it is a new relief recipe (every scene's ground
  changes, and a recording pins its recipe); with this rule the vehicles
  ride whatever relief their route crosses, cliffs included.
- A vehicle is rested on the relief, not on another vehicle or a Mech in
  its way.
- The crashed hull and wing of lut2scn1 and lut5scn1 stay under the relief
  (a craft's path; a question for the owner).
