# ADR 0221: A height-pinned actor stands on the plane and an emplacement on its surface, Enhanced

- Status: **Built**, 2026-11-28 (branch `fleet/fixes-35`). **Unflown.** `RULE`
  110, Enhanced's column only.
- The owner's words (his checklist 35 notes, 2026-11-28): of `mcc5scn1`, "an
  hostile aircraft seems to destroy itself not long after mission start, I
  think this might be a bug, can investigate this?"; of `mcc3scn1`, "The
  Rebel Artilery units on top of the butte are each placed slightly above
  the ground on top of the butte currently, so we should probably settle
  them properly on the surface of the butte." Asked, with the findings
  below: the aircraft "RULE 110, Enhanced (Recommended)"; the artillery
  "Settle in the sim, Enhanced (Recommended)".

## In short

**mcc5's STUKA was killed by Enhanced's own ground.** Raw classes 2 and 8 set
their own height (`MGEO` field 0; the class 8 controller). Both builds ask the
ground under such an actor at that height, find nothing within the support's
10 m band, and stand it on the floor plane, so it is always supported
(`docs/behavior/non-mech-movement-classes.md`). `RULE` 105 (ADR 0212) made an
actor's ground the relief's own height where nothing is in band, so an actor
coming down over a relief basin lands in it. A height-pinned flyer over a
basin is then unsupported: its height stays pinned, but its fall's velocity
grows under gravity and its drive, gated on support, stops, so it coasts on
away from its quarry. When the relief under it rises back into the band, the
whole fall is charged as one landing. On `mcc5scn1`, idle, the STUKA took 360
damage at tick 5222 (29 s), "credited to nobody", 75 criticals in the step,
and the player's record 4 ("Enemy aircraft destroyed") succeeded; on the
archive's world and on the remade dunes alike. With the actor ground set
back to the plane it lived the 140 s and turned to attack.

**mcc3's artillery float as authored.** An emplacement (raw class 3) never
translates and the start's settle (`spawn_drop`, `RULE` 46) leaves it at its
marker's height, as both builds do. mcc3's three `turreti` stand at 48.00 m
over a butte top of 47.21 m, the remade butte's top within a centimetre of
the original's. The census (`spawn_ground::emplacement_census`): 27
emplacements in the 108 scenes; lut3scn1's three 6.08 m up, mcc3scn1's three
0.79 m, lut6scn1's 0.08 and 0.15 m up and one 0.77 m under, and tra2scn1's
turret-mounted Catapult 4 km up, parked out of play by its author.

## Decision

`mercs_sim::actor_rest::ActorRest`, `RULE` version 110, one byte after 109's:

- **`Before`**: both builds'. Classic's column and every recording made
  before 110; `MERCS_ACTOR_REST=before` (`original`, `classic`, `off`).
- **`Settled`**: Enhanced's column.
  - An actor whose class sets its height (2 and 8), not a flyer's wreck let
    go to fall (V10), asks the plane in place of the flight's ground
    (`ground_for`, in `MissionRuntime::integrate`), as both builds give it.
    Every other actor keeps `RULE` 105's relief ground.
  - On the first step, beside the spawns' settle, each emplacement whose
    feet stand more than a unit off the surface under it
    (`SupportSurface::settling_height`) and within 10 m over it or 1 m under
    it is set on it (`set_down`) and listed in `spawns_set_down`. tra2's
    turret stays where it was put.

Classic keeps both builds' rule: it has no relief, so its flyers are always
on the plane, and the original floats mcc3's artillery as well (the owner
chose Enhanced only).

## Consequences

- Flyers over relief basins under Enhanced fly and fight as the original's
  do; an objective that counts a flyer's death no longer succeeds by itself.
- lut3's, mcc3's and lut6's artillery stand on their ground; their hit
  volumes and muzzles move with them (the simulation, not only the draw).
- A save before 110 takes its column's value and keeps its preset; a
  recording before 110 replays as flown.
