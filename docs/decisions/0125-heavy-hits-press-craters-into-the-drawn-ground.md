# ADR 0125: Heavy hits press craters into the drawn ground

- Status: **Building**, 2026-11-02, the fleet's `craters` lane; flown
  2026-11-02 ("Not visible to me"), amended 2026-11-03 by the fleet's
  `craters-seen` lane (see **Round three** at the end): the hits his
  flight made pressed none, now they do, on the terrain sheets too, and
  the missiles' are twice the size; and the same day by the `holes` lane
  (see **Building holes** at the end): heavy hits on buildings blow holes
  in their drawn faces; flown 2026-11-04 (the city's streets showed
  none), amended that day by the fleet's `craters-city` lane (see
  **Round four** at the end): the streets' craters were pressed and drawn
  but could not be seen; now every crater's bowl shows churned dirt, on
  the relief and the streets alike. Since 2026-11-05 (round six, the
  `crater-smoke` lane) smoke rises from every crater but an LRM's and
  from every hole for 30 to 60 s:
  [ADR 0152](0152-smoke-rises-from-the-craters-and-the-holes.md).
  **An Enhanced departure** in the presentation group of
  [ADR 0019](0019-the-ruleset-switch.md), beside
  [ADR 0118](0118-a-wrecks-fire-goes-out.md)'s hit chunks (part two)
  under [ADR 0104](0104-enhanced-debris-the-thing-broken.md)'s debris.
  Classic draws nothing of it. No `RULE` version: nothing here reaches
  the simulation.
- The owner (2026-11-02), having approved the hit chunks: take it
  further, blow a piece out of the drawn geometry itself, a hole or a
  crater, entirely visual. Decided with him: **terrain craters first**
  (building holes later), **for the whole mission** (the oldest replaced
  past a cap per area), **shallow, about half a metre at most**, sized by
  the weapon's class, **Enhanced only**, `MERCS_CRATERS=off` the control.

## Context

Under Enhanced the ground a Mech walks on in most missions is the relief
(G4, `relief_ground.rs`): the floor quad replaced by the simulation's own
relief tiles within 512 m of the eye, a vertex every **4 m**, and coarser
levels of the same function beyond, every **8 to 128 m**, drawn by
`terrain_ground.wgsl` (its `enhanced` variant under Enhanced's look). Hills
are the original's terrain sheets (the world's faces, `world.wgsl`) or,
with the remade world (`MERCS_WORLD_ASSETS=remade`, the packaged flight's
lever), the remade sheets, which draw only where the relief rule makes
the flight collide with them (`MERCS_WORLD_ASSETS_SHEETS=relief`, the
default), with the relief left out under them.

A heavy hit's crater is 1 to 7 m across. **No drawn ground mesh can carry
it**: at the finest level a bowl 3 m across falls between vertices or
moves one, which would dent the whole 8 m square about it, not the bowl,
and differently at each level of detail as the eye moves. So the bowl is
drawn, not built.

## Decision

1. **A crater per heavy hit on the ground** (`debris/craters.rs`): each
   impact the simulation reports as striking the ground this step
   (`MissionRuntime::step_impacts`, presentation only, the same list the
   hit chunks read), that the chunks class (`Class::of`), not in water,
   leaves a `Crater` at its `x`, `z`, sized by its class (below). Kept for
   the whole mission: past **12 within 12 m** of a new one the oldest of
   those goes, and past **512** in all the oldest of all. A mission begun
   again keeps none. The debris holds them (`Debris::craters`), so they
   are made only where Enhanced's debris is on (not under Classic, nor
   under `MERCS_DEBRIS=cards`).
2. **Drawn in the relief ground's fragment shader** (`hardware/craters.wgsl`,
   `terrain_ground.wgsl`'s `cratered`, the `enhanced` variant only): a
   bowl `-depth (1 - r²)²` at `r` radii from the centre, with a rim of
   0.28 of the depth about `r = 1`, overlapping bowls adding and the
   ground never pressed deeper than **0.5 m**. At each fragment:
   - **a parallax**: the view's ray carried on below the drawn ground to
     where the bowl is (three steps of the fixed point), the fragment's
     texels and its place along the ground moved there (not its height:
     a point under the drawn ground is in the shadow map's own shadow);
   - **its light bent** by the bowl's slope, strengthened as a normal map
     is (`bend`, 2.5 by default: a half-metre bowl seen from a cockpit
     barely shades at its own slope); the material's light reads the bent
     normal, the image look's light is scaled by the bent normal's term
     over the ground's own;
   - **a cavity** darkening it towards the centre (0.3 at the centre) and
     **a scorch** (soot, at 0.5 at its darkest) whole in the bowl and
     reaching out in rays to 0.75 to 1.8 radii by the angle and the
     crater's seed, broken into lumps about a metre across (shaded only
     at the parallax's last step).
3. **Found through a grid** (`hardware/craters.rs`): one storage buffer
   (group 0, binding 5) of up to 512 records, then a 64 × 64 grid of 16 m
   cells about the pass's eye (512 m each way, where the relief's finest
   level ends), each cell listing the craters whose reach touches it. A
   fragment with none near reads one word. The words are packed once a
   pass about the first view's eye that hands craters, and written only
   when they change; the frame block's `craters` vec4 places the grid
   about each call's anchor (`TerrainFrame::craters`, `TerrainCraters`,
   `TerrainCrater` in `mercs-render`).
4. **Visual only.** The simulation, collision, the walk's ground and the
   flight records are untouched; a Mech's planted feet stand on the
   simulation's undented ground, which a bowl at most half a metre deep
   leaves looking right.
5. **Levers** (read at mission start): `MERCS_CRATERS=off` (the control);
   `MERCS_CRATERS_STRESS=<n>` stamps n Arrow IV craters about the player
   at the first step (a cost run's instrument);
   `MERCS_CRATERS_SIZE` and `MERCS_CRATERS_DEPTH` scale every radius and
   depth (the depth still held to 0.5 m); `MERCS_CRATERS_SCORCH` (0 to 1,
   0.5), `MERCS_CRATERS_BEND` (2.5) and `MERCS_CRATERS_CAVITY` (0 to 1,
   0.3) set the look. The log says which are in force.

### The sizes (by eye, for the owner's flight)

| Class (`Class::of`) | Radius | Depth at the centre |
| --- | --- | --- |
| LRM (one point) | 1.2 m (0.6 m before 2026-11-03) | 0.08 m (0.04 m) |
| SRM, Streak | 1.4 m (0.9 m) | 0.12 m (0.08 m) |
| AC/10 | 1.5 m | 0.18 m |
| PPC | 1.6 m | 0.20 m |
| Gauss | 1.4 m | 0.22 m |
| AC/20; a torpedo above water | 2.4 m | 0.38 m |
| Arrow IV | 3.4 m | 0.50 m |

The scorch reaches up to 1.8 radii, so an Arrow IV's mark is up to 12 m
across. A laser, a machine gun, an AC/2 or AC/5, a flamer and the rest
press none (they leave the scorches and pocks they always did).

## Where it does not reach

- **The terrain sheets**: before 2026-11-03 a hit on one pressed none
  (it struck the sheet, a scenery target). Now a hit on a sheet's top
  presses one and the world pass draws it on any face that faces up at
  its height (Round three); the remade sheets' draws included.
- **The floor without the relief** (`MERCS_RELIEF=off`,
  `MERCS_RELIEF_GROUND=off`), the CPU stage's and the software
  renderer's ground, the image look's `nearest` and `linear` variants:
  none.
- **The shadow map** casts the ground undented; the bowl takes the drawn
  ground's shadow.
- Past 512 m from the eye none are drawn (a crater there is a pixel or
  two).

## Evidence

Release client, `--probe debris-review` (one round of the named weapon
fired at the ground 20 m ahead from the player's arm, frames 0.25, 1, 5
and 20 s after), each run against `MERCS_CRATERS=off`, 1280x800, on two
scenes with different ground: **gra1scn1** (rock, `GRA1GRO1`, dusk) and
**mcc1scn1** (sand, `MCC1GROU`, day). Looked at 1:1.

Pixels differing on against off (any / by more than 8), the whole frame:

| Scene, weapon | 0.25 s | 1 s | 5 s | 20 s |
| --- | --- | --- | --- | --- |
| gra1scn1 LRM-20 (one missile) | 220 / 0 | 906 / 0 | 24,900 / 2,893 | 1,410 / 345 |
| gra1scn1 AC/20 | 20,993 / 4,533 | 22,982 / 2,685 | 50,193 / 15,078 | 27,417 / 12,407 |
| gra1scn1 Arrow IV | 40,516 / 2,791 | 47,228 / 8,563 | 58,278 / 21,315 | 55,274 / 24,600 |
| mcc1scn1 LRM-20 (one missile) | 437 / 0 | 1,242 / 0 | 30,407 / 4,391 | 1,632 / 614 |
| mcc1scn1 AC/20 | 24,309 / 8,269 | 28,485 / 9,477 | 59,969 / 22,340 | 31,615 / 18,488 |
| mcc1scn1 Arrow IV | 50,805 / 12,775 | 56,971 / 22,103 | 64,968 / 36,426 | 63,950 / 36,888 |

The frames before the hit are equal to the byte. On the sand in daylight
the AC/20's and Arrow IV's read as craters: a dark bowl, its far rim
raised and lit, the scorch's rays beyond, the chunks thrown out of it
mid-blast; an LRM's barely adds to the blast mark the control already
draws. **On gra1scn1's dusk** (an ambient-heavy light over a mottled
rock) they read as a dark scorched patch more than a bowl: the bend has
little directional light to work with.

Sheets (rows on, off for the AC/20, the Arrow IV and the LRM; columns
0.25, 1, 5, 20 s; 1:1 crops): `<lane-scratch>\craters\sheets\craters-gra1.png`,
`<lane-scratch>\craters\sheets\craters-mcc1.png`.

Checks: `hardware::craters` tests (the grid listing, its bounds, and the
ground's shader with the craters parsed and validated by naga in every
variant), `debris::craters` tests (shallow and graded by class, the
caps), the ground's layout and shader tests.

### Cost

The 3090 on this PC, 3840x2160, the debris review's cost run on
gra1scn1 (`MERCS_DEBRIS_REVIEW_COST=1`, `_COST_FIRE=1`: three Mechs
killed 30 m ahead under volleys of real rounds, LRM-20s, an AC/20, a PPC
and a Gauss slug among them, 360 frames), the GPU's own timers
(`MERCS_SELFTEST_PROFILE=1`), the relief ground's row, mean ms, runs in
the order on, off, off, on:

| Set | On | Off | Off | On |
| --- | --- | --- | --- | --- |
| The fight, first | 0.515 | 0.505 | 0.502 | 0.491 |
| The fight, again | 0.529 | 0.492 | 0.490 | 0.507 |
| **Stress**: 144 Arrow IV craters on an 8 m grid about the player (`MERCS_CRATERS_STRESS=144`) | 0.995 | 0.485 | 0.505 | 0.984 |
| Stress, the scorch shaded only at the parallax's last step | 1.106 | 0.579 | 0.572 | 1.024 |

In the fight the craters cost about 0.01 to 0.03 ms, at the edge of the
noise (the run does not log how many it pressed in view). Under the
stress, ground covered by craters from the cockpit's feet to the middle
distance, they cost about **0.5 ms** on the relief ground's pass; the
last set ran while another lane's GPU tests were queued, both its runs
slower alike. Shading the scorch only at the last step left the pictures
the same to the byte and saved nothing measurable. **The GTX 960 and the
M2 are owed** this measurement: the stress's half millisecond could be
several on the 960.

The single player: `lane-sp-check.sh` at `f9605f25`, 11 of 11 replays
matched every checkpoint, soak fingerprint unchanged
(`0x59a0704d2ca632d2`).

## Consequences

- The owner judges the sizes and the look in flight; the levers let him
  set them without a build, and the numbers he chooses become the
  defaults.
- Building holes (the scenery's faces) came after, in round three
  (**Building holes** below), as did craters on the terrain sheets.
- The GTX 960 and the M2 are owed a measurement (the floor's machines);
  only this PC's 3090 was timed.

## Round three: the craters he could not see (2026-11-03)

The owner flew round two's build (`0083b769`, `Fly-Fleet.ps1`'s default:
Enhanced, `bet1scn1`, the Catapult) and reported "Not visible to me..
Might need a closer look?". The craters were on in his runs (their logs
print the look's line).

### What his flight did

Two of his Catapult flights, replayed in this build's self-test with
`MERCS_CRATERS_TRACE=1` (a line per heavy hit: what it struck, whether a
crater was pressed, how far from the player); every checkpoint of both
matched:

| Flight | Heavy hits | Ground (the ground test) | Relief tiles | A terrain sheet's top | Kind-0 boxes' sides | Mechs | Craters pressed (round two) |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `fleet-e-bet1scn1-20261102-213652` (129 s) | 103 (99 LRM, 4 SRM) | 0 | 18 | 30 | 30 | 25 | **0** |
| `fleet-e-bet1scn1-20261102-204832` (230 s) | 124 (120 LRM, 4 SRM) | 0 | 0 | 0 | 0 | 124 | **0** |

Three causes, all at once:

1. **A hit on the relief never pressed one.** Under Enhanced's relief
   (ADR 0048) a shot that meets raised ground strikes the relief tile, a
   scenery target (`ReliefScenery`), not the simulation's ground test
   (`GROUND_TARGET`), which only a shot below `y = 0` reaches. Round two
   pressed craters for the ground test's hits alone; its evidence (a
   round fired 20 m ahead of the start, on the flat floor) never met a
   relief tile.
2. **A hit on a terrain sheet pressed none, and the sheets drew none.**
   Thirty of his hits fell on scenery 52, a flat 304 m sheet (polygons,
   holding a support, not a static object): the paved square of the
   base, 18 to 40 m from him.
3. **His own LRMs hit what they were locked on.** In the longer flight
   every one of his 120 missiles struck a Mech (125 to 400 m away); the
   ground hits of the other were the enemies' missiles round him.

And a fourth, of the look: at 25 m from the cockpit round two's LRM
crater (0.6 m) could not be told from the blast mark every hit leaves for
its first minute, and once the marks fade it is a speck
(`<lane-scratch>\craters-seen\sheets\probe-lrm25-sizes.png`).

### Decision

1. **What presses a crater** (`debris::craters::Struck`): a heavy hit on
   the ground test's ground, **a relief tile**, or **a terrain sheet's
   top** (a scenery target its polygons refine and that holds a support,
   not a static object, struck within a metre of the support there).
   Not a kind-0 box's side, a building, an actor or a thrown part.
2. **Each crater carries its ground's height** (`TerrainCrater::height`;
   the record is nine words).
3. **The world's faces draw them** (`world.wgsl`'s `cratered_face`, the
   Enhanced variant): on a face that faces up (normal `y` at least 0.5:
   a terrain sheet, a road, a remade sheet), where a crater whose ground
   lies within its reach of the fragment's height reaches (a roof over
   one is left alone): the face's light bent by the bowl's slope (the
   bent normal's term over the face's own, as the relief ground's image
   look takes it), then the scorch and the cavity, before the fog. No
   parallax there. The words are packed once a pass about the first
   call's eye, bound at the world group's binding 5, placed by the frame
   block's new `craters` vec4 (the grid's origin less the eye, the eye's
   height, on); handed each frame through `Device::set_world_craters`
   (a default no-op for the software device).
4. **The missiles' craters doubled**: an LRM's 1.2 m and 8 cm, an SRM's
   1.4 m and 12 cm. `MERCS_CRATERS_MISSILES` scales them alone (0.5 is
   round two's).
5. **Levers** added: `MERCS_CRATERS_TRACE=1` (the instrument above),
   `MERCS_CRATERS_MISSILES`. `Fly-Fleet.ps1` needs nothing: the craters
   are on by default and `-Levers @{ MERCS_CRATERS_MISSILES='0.5' }`
   reaches the new lever.

### Evidence

Release client, this PC, the flight's own environment (the launcher's
dry run of `Fly-Fleet.ps1`), 1920x1080, from the Catapult's cockpit.

- **His flight replayed** to 12 s and to 52 s, the self-test's cockpit
  frame, against `MERCS_CRATERS=off`: at 12 s 14 relief hits now press
  craters (17,729 pixels differ by more than 8), at 52 s 15 relief and
  15 sheet hits (35,151). At 12 s they lie under the blasts still
  burning; at 52 s the scorches lie on the paved square
  (`sheets\flight-s12-relief.png`, `sheets\flight-s52-paved.png`).
- **The debris review** (`--probe debris-review bet1scn1`, an LRM-20
  salvo of ten 25 m and 60 m ahead, an AC/20 and a PPC round 25 m ahead;
  frames 1, 5 and 70 s after): at 60 m every missile struck a relief
  tile, and round two's build left nothing once the blast marks faded;
  now ten scorched bowls (`sheets\defaults-lrm25.png`,
  `sheets\defaults-lrm60.png`, the sizes x1 to x3 in
  `sheets\probe-lrm25-sizes.png`, `sheets\probe-lrm60-sizes.png`; the
  AC/20's and PPC's read as craters, `sheets\probe-ac20-ppc-25.png`).
  All under `<lane-scratch>\craters-seen\`.

Checks: the world's Enhanced shader with the craters parsed and
validated by naga in both light spaces (`hardware::craters` tests), the
frame block's layout test, the missiles' lever test.

### Cost

The 3090, 3840x2160, the debris review's cost run on `bet1scn1` with the
volleys (`MERCS_DEBRIS_REVIEW_COST=1`, `_COST_FIRE=1`), 144 Arrow IV
craters stamped about the player (`MERCS_CRATERS_STRESS=144`) against
`MERCS_CRATERS=off`, the GPU's timers (`MERCS_GPU_TIMERS=parts`), mean
ms over 360 frames, runs in the order on, off, off, on:

| Row | On | Off | Off | On |
| --- | --- | --- | --- | --- |
| world: relief ground | 2.888 | 2.407 | 2.463 | 2.575 |
| world: fans (the world pass) | 0.430 | 0.386 | 0.393 | 0.370 |
| frame span | 13.481 | 12.366 | 12.365 | 11.714 |

The relief ground with the stress costs about 0.1 to 0.5 ms; the world
pass's change is within the runs' spread (other sessions share this
GPU). The GTX 960 and the M2 are still owed.

The single player is untouched: the change is in the drawn frame and in
what the debris reads of the simulation's impacts (`Debris::observe`).

## Building holes (2026-11-03)

The second half of the owner's proposal, decided with the craters
(building holes after the terrain's craters, for the whole mission, sized
by the weapon's class, Enhanced only, a lever to turn them off), built by
the fleet's `holes` lane in round three. The hit chunks (ADR 0118 part
two) already throw the debris out of the wall.

### What strikes a building

The craters' trace (`MERCS_CRATERS_TRACE=1`) of his two Catapult flights
on `bet1scn1` (round three's table above) counts the heavy hits on
buildings: **30 in `fleet-e-bet1scn1-20261102-213652`**, all LRMs, 25 on
scenery 155 (a kind-0 box 59 x 54 x 59 m, the brick block by the base's
paved square) 22 to 73 m from him, 5 on scenery 158 (90 x 120 x 90 m)
113 to 143 m away; **none** in `-204832` (every one of his missiles hit a
Mech). Every one struck a box's side at a constant `z`: the enemies'
missiles round him, landing on the walls behind.

### Decision

1. **A hole per heavy hit on a building** (`debris/holes.rs`): each impact
   the chunks class (`Class::of`) on a piece of scenery that the craters
   leave alone (`Struck::Else`: not the ground, a relief tile or a terrain
   sheet's top), not in water, leaves a `Hole`, **on the drawn face** the
   shot's line meets nearest the hit within 3 m either way (`Faces::meet`:
   a grid of 8 m cells over the world's faces, gridded at the first such
   hit, less a static's destroyed form, the parts its wreck throws and
   the faces a path task moves). The simulation's box and the drawn face
   need not coincide; on `bet1scn1` they do (his 30 hits replayed: every
   one met a drawn face 0 cm from the hit). Kept for the whole mission:
   past **10 within 4 m** of a new one the oldest of those goes, past
   **256** in all the oldest of all; a piece blown up
   (`scenery_removed`) takes its holes with it; a mission begun again
   keeps none. Made only where Enhanced's debris is on.
2. **Drawn on the world's faces** (`hardware/holes.wgsl`, `holed_face`,
   the world pass's Enhanced variant, after the craters, before the
   fog), on any face whose normal is within about 37 degrees of the
   hole's and whose plane passes within 30 cm of its centre (the face it
   was blown in: not a wall round the corner nor a Mech walking past):
   - **a ragged outline**: the radius 0.75 to 1.2 of the hole's, by
     noise round the circle (an integer hash, lobes and chips);
   - **the cavity, seen through the face**: the view's ray carried on
     from the fragment into an ellipsoid the outline across and the
     hole's depth deep, to the far wall it meets; that wall shaded as
     broken material (the face's colour a quarter greyed and lighter,
     lumpy), lit by the face's own light at the lip falling to near
     black at the back (what reaches round the opening), plus the key
     light where the opening lets it in (a line from the far wall towards
     the light crossing the face's plane within the outline), sooted
     deeper in; whatever the face glowed (a lit window) is dark inside;
   - **a broken rim**: chips of the lighter broken material out to 1.1
     to 1.4 of the outline, denser at the edge;
   - **cracks**: seven thin dark lines out from the outline, a few
     centimetres wide and narrowing, gone by two radii;
   - **a scorch**: soot in rays out to 1.4 to 2.2 radii, lighter over the
     rim's chips.
3. **Found through the craters' grid** (`hardware/holes.rs`): its own
   storage buffer (the world group's binding 6) of up to 256 records of
   ten words (the centre from the grid's origin and its world height, the
   face's normal, the radius, the depth, the seed, the scorch), then the
   64 x 64 cells of 16 m about the first call's eye, as the craters'. The
   frame block's new `holes` vec4 places it (`Device::set_world_holes`, a
   default no-op for the software device).
4. **Visual only.** The scenery's geometry, its collision, the simulation
   and the flight records are untouched (memory
   `rooms-are-exact-blender-packages`).
5. **Levers** (read at mission start): `MERCS_HOLES=off` (the control);
   `MERCS_HOLES_SIZE` and `MERCS_HOLES_DEPTH` scale every radius and depth;
   `MERCS_HOLES_SCORCH` (0 to 1, 0.5) the scorch's darkest;
   `MERCS_HOLES_TRACE=1` a line per heavy hit on a building (the piece,
   where, how far from the player, the face met or none);
   `MERCS_HOLES_STRESS=<n>` stamps n holes where a fan of lines from 8 m
   over the player's feet (40 degrees across, 16 down) meets the drawn
   faces within 300 m, of `MERCS_HOLES_STRESS_CLASS` (`lrm` to `arrow`,
   Arrow IV's by default), at the tick `MERCS_HOLES_STRESS_TICK` names
   (the instrument of the stills and the cost run). The debris review's
   cost run takes `MERCS_DEBRIS_REVIEW_COST_WALL=<scenery>` to stand
   facing a building, the Mechs 15 m short of it.

**Why this technique.** A decal of a hole painted on the face reads as a
dark blot from straight on and as a sticker at an angle; cutting the
face's geometry would reshape the scenery (refused, memory
`rooms-are-exact-blender-packages`) and would show what is behind the
wall, which the original's boxes do not have. The ray carried into an
ellipsoid behind the face costs a few dozen operations at the fragments a
hole covers, no texture and no geometry, and gives the parallax of a real
cavity: the near wall hidden, the far wall lit, both moving as the eye
moves. A fragment with no hole near reads one word, as for the craters.

### The sizes (by eye)

| Class (`Class::of`) | Radius | Depth into the face |
| --- | --- | --- |
| LRM (one point) | 0.7 m | 0.5 m |
| SRM, Streak | 0.8 m | 0.6 m |
| AC/10 | 0.9 m | 0.8 m |
| PPC | 1.0 m | 0.7 m |
| Gauss | 0.8 m | 1.4 m |
| AC/20; a torpedo | 1.4 m | 1.2 m |
| Arrow IV | 2.2 m | 1.8 m |

The outline reaches 1.2 radii and the scorch 2.2, so an AC/20's mark is
up to 6 m across.

### Evidence

Release client, this PC, the flight's own environment (the launcher's
dry run of `Fly-Fleet.ps1`: Enhanced, `bet1scn1`, the Catapult, the
original world with the remade textures), 1920x1080, from the cockpit.

- **His flight replayed** (`-213652`, `MERCS_HOLES_TRACE=1`, to 52 s):
  all 30 heavy hits on buildings blew a hole, each on the drawn face 0 cm
  from the hit (face 2123 of scenery 155, faces 2167 and 2157 of 158,
  normals along `+z`). At 52 s his cockpit looks away from the wall; the
  chase view shows the holes on 155's façade (17,052 pixels differ by more
  than 8 against `MERCS_HOLES=off`; the first cut's look).
- **The debris review's wall** (`--probe debris-review bet1scn1`,
  `MERCS_DEBRIS_REVIEW_TARGET=wall`, `_SCENERY=155`: the player 25 m from
  the brick block's façade, a round fired at it), frames 0.25, 1 and 30 s
  after: an AC/20, a Gauss slug, one LRM, and the AC/20 under
  `MERCS_HOLES=off` (`sheets\fired-25m-mid-blast-and-settled.png`).
  Mid-blast the hole lies under the burst and the chunks; at 1 s, the
  façade lit by the blast, a dark cavity in a ragged lighter rim with
  cracks; settled (30 s), the façade in the shade of the scene's light, a
  dark scorched cavity, the rim faint. Pixels differing by more than 8
  against off: 6,528 at 0.25 s, 9,996 at 30 s.
- **Sizes by class** (`MERCS_HOLES_STRESS=9` of each class on the same
  façade at 25 m, settled; and the levers: `MERCS_HOLES_SIZE=2`,
  `MERCS_HOLES_DEPTH=0.3`, `MERCS_HOLES_SCORCH=0`):
  `sheets\classes-25m.png`. They grade from the LRM's to Arrow IV's and
  read as holes from the cockpit.
- **At 60 and 150 m** (`sheets\range-60-150m.png`): at 60 m on 155's
  dark façade the AC/20's and the LRM's read as dark spots; **at 150 m,
  on scenery 158's near-black shaded face, they do not read** (480 pixels
  differ for eight AC/20 holes). A hole on a dark face in shade past about
  100 m is lost; on a lit face it would carry further (not shown: no lit
  face stood in the review's reach on `bet1scn1`).

All under `<lane-scratch>\holes\`. Checks: the world's Enhanced
shader with the holes parsed and validated by naga in both light spaces,
the plain variants without (`hardware::holes` tests); the grid's listing
and bounds; the classes' sizes, the caps and a piece's removal, the drawn
face met along the shot's line (a hidden face passed over), the stress's
fan (`debris::holes` tests); the frame block's layout tests.

### Cost

The 3090, 3840x2160, the debris review's cost run on `bet1scn1`
standing facing scenery 155 (`MERCS_DEBRIS_REVIEW_COST=1`, `_COST_FIRE=1`,
`_COST_WALL=155`: three Mechs killed 15 m short of the façade under the
volleys, the player 30 m behind them, 360 frames), **100 Arrow IV holes**
stamped on the façade and what stands before it
(`MERCS_HOLES_STRESS=100`, each reaching 4.8 m: the wall in the middle of
the view covered) against `MERCS_HOLES=off`, the GPU's timers
(`MERCS_SELFTEST_PROFILE=1`, `MERCS_GPU_TIMERS=parts`), the world pass's
row, mean ms, runs in the order on, off, off, on:

| Build | On | Off | Off | On |
| --- | --- | --- | --- | --- |
| `3edce4f9` with the first look | 3.961 | 2.542 | 2.397 | 3.753 |
| `2893f93a` (the outline's noise skipped past its reach) | 4.002 | 2.331 | 2.431 | 3.696 |

About **1.3 to 1.7 ms** on the world pass at 4K under that load, the
skipping saving nothing measurable; the frame span moved within its
spread (15.0 to 18.9 ms, other lanes' GPU work queued alike). A fight's
handful of holes covers a small share of the screen; the stress is the
worst case. **The GTX 960 and the M2 are owed** this measurement: under
the stress the 3090's 1.5 ms could be several there, and `MERCS_HOLES=off`
is the remedy until it is measured.

The single player: see the lane's `lane-sp-check.sh` line in its report
(the change reads the simulation's impacts in `Debris::observe`, reached
from `Client::step`, and writes nothing back).

## Round four: the city's streets, and dirt in the bowl (2026-11-04)

The owner flew round three's build (`6592c5df`, `Fly-Fleet.ps1`'s default:
Enhanced, `bet1scn1`, the Catapult): "Craters display correctly on the
relief but the roads and tiles of the city streets on bet1scn1 don't take
craters currently. Are we able to make them accept craters as well? Also
I'm going to suggest that any section that gets cratered should probably
use a dirt texture where the crater is formed rather than an indent of the
existing texture, also possible?" Built by the fleet's `craters-city`
lane.

### What his flight did

His longest flight of that build (`fleet-e-bet1scn1-20261104-003700`,
386 s; replayed in this build's self-test with `MERCS_CRATERS_TRACE=1`,
every one of its 386 checkpoints matched): 254 heavy hits, **30 on
scenery 58**, a flat sheet 304 m square at `y = 0` (polygons, holding a
support, not a static: **the city's slab**, the roads `STREET00`,
`STREET01` and the pavements `SIDEWAL0` of
`mercs_terrain::streets`), every one pressed (`Struck::Sheet`), 20 to
70 m from him; 30 on relief tiles, pressed; the rest on buildings' sides
(the holes) and on Mechs. So **the streets' craters were pressed and the
world pass drew them** (`cratered_face`); they could not be seen:

- **In the buildings' shadow**, where most of the slab lies under
  `bet1`'s low sun, the bowl's bent light has no key light to bend
  (`craters-seen`'s own finding on gra1scn1's dusk), and the soot darkens
  a road already dark: an AC/20's crater 15 m ahead on the shaded road,
  70 s after, differed from `MERCS_CRATERS=off` in **382 pixels** by more
  than 8 (`d1\ac20-crop.png`), on shaded tiles a smudge
  (`t1\slabB-crop.png`, the lower row).
- **No parallax** on the world's faces: the relief ground's bowl is seen
  into, a road's was only shaded.
- The urban dressing (`MERCS_DRESSING_URBAN`) draws props on the slab,
  not the slab: no other pass draws the streets.

### Decision

1. **Dirt in the bowl** (`craters.wgsl`, `crater_dirt`,
   `crater_dirt_over`), on every surface that takes craters: the relief
   ground (its image and material looks) and the world's faces that face
   up (the terrain sheets, the city's slab, the remade sheets). Churned
   earth, procedural: clumps of noise about 60, 20 and 7 cm across (the
   smallest faded where a pixel covers more than it), the hollows damp
   and shaded, the tops drier, a broad mottle, the odd stone; a tenth of
   the struck ground's own albedo in it (a quarter left it a road's grey:
   on `bet1`'s asphalt an AC/20's crater 20 m ahead then differed from
   the indent in two pixels). **Lifted off a grey ground**
   (`crater_dirt_lift`): the tint was not enough, the dirt's mean
   luminance (about 0.38) being the asphalt's own (a grey of 0.36), so
   where the struck ground is grey (chroma under 0.03 to 0.08) and no
   lighter than the dirt, the dirt is lifted to 1.8 times the ground's
   luminance in the sun and 2.4 in the shade (the lit colour over the
   albedo, 0.8 down to 0.3), and there it covers the scorch wholly
   (`crater_dirt_soot`): pale dust and sub-base on a dark road. A ground
   lighter than the dirt (the tiles) keeps it darker; a coloured one
   (grass, sand, rock) sets it apart by its hue, as before. **Lit by the struck surface's light**: the lit colour's
   luminance over its albedo's, so it takes the shadow, the scene's light
   and the exposure the ground took. Whole in the bowl, its edge ragged
   between 0.85 and 1.15 radii (noise round the circle and along the
   ground), clods thrown out beyond to 1.5 radii; the scorch over it at
   half its strength where it lies whole, the cavity as before. Drawn
   where the view's ray meets the bowl (the parallax's last step).
   **Why procedural**: a dirt image would need a second texture bound to
   the relief ground's and the world's pipelines (a new binding in both,
   and a remade map or an archive image for each scene); the archive's
   ground images are each a scene's whole floor, none a churned soil. A
   few noise lookups at the fragments a crater covers cost nothing
   elsewhere and draw the same on every scene and in both looks.
2. **The world's faces read the bowl through the parallax**
   (`crater_hit_at`, the relief ground's three steps with the height
   gate): the dirt, the slope and the scorch lie where the ray meets the
   pressed ground; the face's own texels stay where they are (the dirt
   covers the bowl).
3. **Each crater carries its dirt's share** (`TerrainCrater::dirt`, the
   record's tenth word).
4. **Lever**: `MERCS_CRATERS_DIRT=off` draws round three's indent of the
   ground's own texture (or a share from 0 to 1; `on` or unset 1). The
   log's craters line says which. `Fly-Fleet.ps1` reaches it with
   `-Levers @{ MERCS_CRATERS_DIRT='off' }`.
5. **The debris review's stand** (`MERCS_DEBRIS_REVIEW_STAND=<x>,<z>,<heading>`,
   world metres and degrees, the review and its cost run): the player
   stood there instead of the start, for a crater on the slab.

### Evidence

Release client, this PC, the flight's own environment (the launcher's
dry run of `Fly-Fleet.ps1` for `6592c5df`), 1920x1080, from the
Catapult's cockpit, `--probe debris-review`, frames 1 and 70 s after the
hit, all under `<lane-scratch>\craters-city\`.

- **The second look** (`5c9611d5`, a quarter of the ground's albedo):
  sheets `sheets-look2\craters-<surface>.png` (rows dirt on, dirt off,
  mid-blast; columns 10 m, an AC/20 at 20 m and 60 m, an LRM-20's ten at
  25 m) for grass (`bet1scn1`'s relief), sand (`mcc1scn1`), rock
  (`gra1scn1`), tiles in the sun and in the shade and a road (`bet1`'s
  slab, `MERCS_DEBRIS_REVIEW_STAND`). Pixels differing by more than 8,
  dirt on against off, 70 s after (10 m, 20 m, 60 m, LRMs at 25 m):
  grass 48,046 / 15,210 / 630 / 16,254; sand 57,091 / 54 (a building
  hides it at 20 m) / 558 / 21,244; rock 41,391 / 10,280 / 153 / 16,252;
  tiles in the sun 71,413 / 21,641 / 758 / 26,653; tiles in the shade
  42,849 / 5,568 / 754 / 10,264; **the road 343 / 2 / 70 / 11**: the
  dirt read as the asphalt (the shading channels: the road's normal
  faces up, its albedo a dark grey, `x\`), so the tint was cut to a
  tenth (`29f5ac9f`).
- **The first look** (a Voronoi of clods) read as cobbles:
  `t1\grass.png`.
- **The third look** (`29f5ac9f`, a tenth of the ground's albedo,
  browner and lighter; `chainA.sh`, sheets `sheets-look3\`): the road
  still hid it, 439 / 11 / 76 / 20 pixels (the bowl's mean luminance in
  the shade 10.5 against the indent's 11.1); the other surfaces as the
  second look.
- **The fourth look** (the lift at 1.8 in the sun and the shade alike,
  the grey gate 0.06 to 0.14; `sheets-look4\`): on the road in the sun
  (`MERCS_DEBRIS_REVIEW_STAND=611,93,0`, about his fight) it read, but in
  the shade the soot, the cavity and the clods' shade brought the bowl
  back to the road's own grey (luminance 13.6 against the untouched
  road's 13.7 with `MERCS_CRATERS=off`), and the wider gate lifted
  grass's grey texels.
- **The final look** (`b988626a`, stills `s5\`, sheets `sheets\`, the
  rows and columns as above, a sheet `craters-roadsun.png` added for the
  road in the sun). Pixels differing by more than 8 in RGB, dirt on
  against off, 70 s after (10 m, 20 m, 60 m, LRMs at 25 m), with the
  bowl's mean luminance change (sRGB 0 to 255): **the road in the shade**
  (611, 93, heading 180, his fight's street) 18,657 / 5,367 / 179 /
  7,296 (+7.0 / +7.7 / +8.4 / +8.2; at 20 m the bowl 17.0 against the
  untouched road's 13.7, so a lighter, browner patch where the third
  look drew nothing; at 60 m the crater lies on the buildings' shadow's
  edge and reads by its colour and clods only); **the road in the sun**
  48,869 / 15,526 / 505 / 18,225 (+12.2 / +32.8 / +21.2 / +31.9, tan dirt
  on grey at every range, `sheets\craters-roadsun.png`); grass 54,777 /
  16,224 / 634 / 17,354; sand 58,090 / 55 / 545 / 21,490; rock 46,077 /
  12,159 / 184 / 18,597; tiles in the sun 72,968 / 22,036 / 771 /
  27,086; tiles in the shade 47,585 / 7,084 / 767 / 12,446. Against the
  third look, dirt on: sand, the tiles and the lit tiles moved in at
  most 10 pixels, rock in 67, grass in 8,601 / 1,837 / 84 / 0 (its grey
  texels lifted a little: the bowl a shade more mottled,
  `sheets\craters-grass.png` against `sheets-look3\`). Dirt off is the
  same pixels in every build (the control). The diff is in RGB (memory
  `rgba-diff-reads-alpha-only`).
- **In the deep shade the crater stays dim**: `bet1`'s shaded streets
  draw at a luminance of about 14 of 255 and the bowl at 17; it reads as
  a patch on a monitor, not as a bright mark. A larger lift in the shade
  would clip the dirt to a pale grey (2.4 already takes its mean on the
  asphalt to about 0.86).

### Cost

The 3090, 3840x2160, the debris review's cost run on `bet1scn1`
(`MERCS_DEBRIS_REVIEW_COST=1`, `_COST_FIRE=1`), 144 Arrow IV craters
stamped about the player (`MERCS_CRATERS_STRESS=144`), the GPU's timers
(`MERCS_GPU_TIMERS=parts`), mean ms over 360 frames, the build `5c9611d5`
(the shader's cost is the same at `29f5ac9f`: only constants changed),
runs in the order dirt, indent (`MERCS_CRATERS_DIRT=off`), off
(`MERCS_CRATERS=off`), off, indent, dirt:

| Row | Dirt | Indent | Off | Off | Indent | Dirt |
| --- | --- | --- | --- | --- | --- | --- |
| world: relief ground | 2.697 | 2.535 | 2.301 | 2.284 | 2.539 | 2.637 |
| world: fans (the world pass) | 0.350 | 0.334 | 0.336 | 0.332 | 0.334 | 0.337 |
| frame span | 12.018 | 11.364 | 11.351 | 11.169 | 11.369 | 11.576 |

On the relief the dirt adds about **0.1 to 0.15 ms** to the indent's
0.25 ms under the stress. The slab's first runs (`cost\slab-*`) stamped
the stress at the start, not on the slab (the stress is made before the
review stands the player): they measure nothing of the slab, and
`MERCS_CRATERS_STRESS_AT` was added for the rerun.

**On the city's slab** (`cost2.sh`, `cost\slab2-*`, the final look
`b988626a`): the same run with the player stood on the tiles' slab
(scenery 38, `MERCS_DEBRIS_REVIEW_STAND=-66,-1,250`) and the 144 craters
stamped about him there (`MERCS_CRATERS_STRESS_AT=-66,-1`; the log:
"144 craters stamped about (-6600, -100)"), so the world pass's faces
take them:

| Row | Dirt | Indent | Off | Off | Indent | Dirt |
| --- | --- | --- | --- | --- | --- | --- |
| world: fans (the world pass, the slab) | 2.206 | 2.087 | 1.825 | 1.835 | 2.057 | 2.105 |
| world: relief ground | 1.750 | 1.725 | 1.565 | 1.540 | 1.711 | 1.721 |
| world: plumes and trails (the review's fires) | 6.675 | 6.481 | 6.464 | 6.449 | 6.313 | 6.361 |
| frame span | 14.754 | 14.279 | 13.815 | 13.794 | 14.006 | 14.118 |

On the slab the craters cost about **0.24 ms** in the world pass with
the indent and **0.33 ms** with the dirt (the dirt about 0.08 ms of it),
under a stress of 144 craters in view at 3840x2160; the relief beside
it about 0.17 ms more. The frame span's spread between runs (the fires'
plumes move with the run) is as large as the dirt's share. The GTX 960
and the M2 are owed this measurement.

## Cost: the craters on the GTX 960 (2026-11-04, round five)

The owner's floor for his weaker PC (the R2, a GTX 960): 30 fps at 1080p
in a heavy fight, 60 most of the time. Measured there this morning, the
craters' stress (144 Arrow IV craters about the player,
`MERCS_CRATERS_STRESS=144`, the debris review's cost run on `bet1scn1`)
cost the relief ground pass 9.3 ms (13.4 to 22.7 ms); the 3090 pays
about 0.5. Each ground fragment near a crater walked every crater listed
in its 16 m cell four times (the parallax's first look, two steps and
the look), and the last walk added the scorch's angle and waves and the
dirt's three noises a crater.

### Step one: the quick wins (`6d57a7bb`)

- **4 m cells for the craters** (`FINE_CELL`, `FINE_GRID` 256), inside
  the same 16 m-aligned origin the building holes keep: at 16 m an Arrow
  IV field listed twelve craters a cell where two reach a point.
- **The parallax's steps read the height alone** (`crater_height_at`,
  the field's sum in its order); the full field once, at the last step.
- **The dirt's three noises skipped past 1.5 radii**, where they add
  nothing; **the finest noise and the stones skipped** where the
  footprint has faded them out.
- *Not done:* no parallax past a distance. The parallax's shift is still
  several pixels at 60 m (half a metre deep, seen at a grazing angle), so
  no distance inside the craters' grid leaves it under a pixel.

The look: identical to `fleet/main` within 1 level in RGB in all 14
stills (below), the control 0.

### Step two: the bake (`93e86c48`)

`hardware/crater_bake.rs`, `crater_bake.wgsl`: the field
(`crater_field_at`, the scorch and the dirt included) drawn into three
textures over an 80 m window about the eye, 2048 texels a side (3.9 cm):
`a` the height, the bent slope and the cavity (RGBA16F), `b` the scorch
and the dirt (RG8), `c` the dirt's crater's seed and the texel's place
from its centre (RG32Uint, read by the texel), 84 MB in all, made at the
first bake (a texel each before). The window's base is the eye's 16 m
cell less two, so the eye is 32 to 48 m from each edge; it is held as a
torus, so a window moved a cell redraws only the 16 m strip it gained,
and a crater that comes or goes redraws its reach (past 32 places, the
whole window). The relief ground reads it where the fragment is 3 m
inside the window (the parallax's farthest): the first look and the two
steps a texel's height each, the look the three textures, the dirt's
place from its crater's centre from the nearest texel moved by the
fragment's place in it, so the dirt's own pattern (`crater_dirt`) is
drawn per fragment as before. Past the window, and on the world's faces
(the city's slab, a road), the walk of step one. `MERCS_CRATERS_BAKE=off`
is the control; `=every` redraws the whole window every pass, an
instrument for a full bake's cost.

The look, against `fleet/main`: roads and 60 m unchanged (the walk
there); at 10 m on relief 686 pixels differ by more than 8 levels (the
largest 56), on sand 493, at 20 m 33, the stress 782, every one on the
dirt's ragged edge and the clods' edges, which the texels' filtering
softens (a 3.6 cm edge across a 3.9 cm texel). The owner's sheet:
`<lane-scratch>\craters-cost\sheet-bake.png` (1:1 crops: fleet/main,
the bake, the difference eight times). Walking 25 m across the window's
cells among the stress (a 6 s self-test, bake against none at the last
frame): 13 pixels over 8 levels looking ahead, 6,227 pitched down at
the near ground (a speckle in the crumbs, no edge or seam:
`<lane-scratch>\craters-cost\walk-crop.png`).

### Evidence

Stills on this PC's 3090 (`<lane-scratch>\craters-cost\stills.sh`:
the debris review's probe, the Catapult's cockpit, frame 70 s), the
fleet/main exe twice (`base1`, `base2`) and each step once, diffed in RGB
by each pixel's largest channel (`rgbdiff.py`):

| Case | Control >8 | Step one >2 / >8 / max | The bake >2 / >8 / max |
| --- | --- | --- | --- |
| AC/20 10 m relief | 0 | 0 / 0 / 0 | 5,247 / 686 / 56 |
| AC/20 10 m sand | 0 | 0 / 0 / 1 | 2,789 / 493 / 25 |
| AC/20 10 m road, shade | 0 | 0 / 0 / 0 | 0 / 0 / 0 |
| AC/20 10 m road, sun | 0 | 0 / 0 / 0 | 0 / 0 / 0 |
| AC/20 20 m relief | 0 | 0 / 0 / 0 | 540 / 33 / 18 |
| AC/20 20 m sand | 0 | 0 / 0 / 0 | 0 / 0 / 2 |
| AC/20 20 m roads (both) | 0 | 0 / 0 / 0 | 0 / 0 / 0 |
| AC/20 60 m (all four) | 0 | 0 / 0 / 0 | 0 / 0 / 0 |
| Stress, relief | 0 | 0 / 0 / 1 | 9,865 / 782 / 86 |
| Stress, the slab | 0 | 0 / 0 / 1 | 0 / 0 / 1 |

### The GTX 960

Timed over SSH on the R2 (`time960-craters-cost.ps1`, 1920x1080, the
GPU's own timers, each case run on, off, off, on with
`MERCS_CRATERS_STRESS` set or not; mean ms a run). The baseline is
`fleet/main` with the mix lever (`0ac0863b`); results on the R2 under
`C:\OpenMercs\package\results-fleet-craters-cost-0ac0863b\20261104-100405-base`,
`...-qw\20261104-110348-qw`, `...-bake2\20261104-114033-bake` and
`...-bake2\20261104-114946-every`.

The relief ground pass:

| Case | Baseline | Step one | The bake |
| --- | --- | --- | --- |
| Stress, 144 Arrow IV | 22.664 13.389 13.368 22.685 (**+9.30**) | 18.660 13.148 13.146 18.661 (**+5.51**) | 15.455 13.078 13.080 15.430 (**+2.36**) |
| Mix, 60 of every size | 15.939 13.379 13.384 15.942 (**+2.56**) | 14.505 13.160 13.150 14.513 (**+1.35**) | 13.857 13.069 13.080 13.853 (**+0.78**) |
| The dirt's share (stress, dirt off as "off") | 22.698 20.067 20.090 22.706 (+2.62) | 18.658 16.444 16.403 18.644 (+2.23) | 15.443 14.223 14.191 15.437 (+1.23) |

The frame span (noisier: the baseline's two "on" runs differ by 3.5 ms):

| Case | Baseline | Step one | The bake |
| --- | --- | --- | --- |
| Stress | 76.866 62.978 62.555 73.334 (+12.33) | 73.812 62.758 62.575 69.879 (+9.18) | 66.090 62.548 62.494 65.739 (+3.39) |
| Mix | 65.877 62.726 62.805 66.023 (+3.18) | 64.725 62.841 62.473 64.696 (+2.05) | 63.975 62.417 62.244 63.530 (+1.42) |

No other timed pass moved by more than 0.02 ms. The stress's craters
now cost the relief ground **2.4 ms** (from 9.3) and the frame about 3.4
(from 12.3); the realistic mix **0.8 ms** (from 2.6) and the frame 1.4.

A full bake's own cost (`MERCS_CRATERS_BAKE=every`, the stress): relief
ground 15.451 13.080 13.080 15.449 (+2.37, as with the bake held), frame
span 69.948 62.310 62.455 70.068 (+7.63), so redrawing the whole 80 m
window every pass costs about **4.2 ms** of GPU more than the held bake
(7.63 less 3.39). It is paid in full at the first bake and when more than
32 places change in a pass; a crater landing redraws its reach, and a
move of the window by a 16 m cell redraws a fifth of it (by area, about
0.8 ms; not timed alone).

### Next: bake the dirt's pattern too (not built)

The stress is still a little over the 2 ms it was given. Half of what is
left is the dirt: `crater_dirt`'s pattern (its ragged edge, the clods
and the crumbs) is still drawn per fragment from the baked place, and
its share is 1.23 of the 2.36 ms; without it the stress costs the relief
ground about 1.1 ms. The next lever is to draw that pattern into the bake
as well (its coverage and shade into `b`, beside the scorch), leaving
the ground a texel read where it now runs the pattern. Its price is the
look: the pattern's 3.6 cm edges would be filtered at the texels' 3.9 cm,
which is where the bake already differs from `fleet/main` (the 10 m
relief still's 686 pixels); the stills and the walk above are the check.
The mix, at 0.8 ms, does not need it.
