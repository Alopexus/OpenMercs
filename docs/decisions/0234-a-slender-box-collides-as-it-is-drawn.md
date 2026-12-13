# ADR 0234: A slender box collides as it is drawn: mou1scn1's dish arms, both presets

- Status: **Built**, 2026-12-06 (branch `fleet/wr3-arms`; **amended** the same
  day on `fleet/wr3-arms2`: the mount the arms carry, *The second step*
  below). **Unflown.** `RULE` 113, both presets.
- The owner's words. His checklist, after flying `mou1scn1` (2026-12-06):
  "the collision volumes around the disk itself seem to be a bit janky. We
  might actually see if we can make some further adjustments to this one. It
  technically might go a bit beyond the bounds we had initially set for what
  should and shouldn't be touched for this mission, but I think a proper
  uplift may require that we go further with it." To the finding that the
  arms collide as one huge box each and the recommendation of a new rule so
  old replays keep their behaviour: "Also I agree with your recommendation
  for the dish fixes, We'll fix it for enhanced and classic."
- Related: [ADR 0203](0203-a-turned-box-collides-as-it-is-drawn-on-a-mercnet-map.md)
  (`RULE` 102: a turned box measured in its own frame, the form this rule's
  collider takes); [ADR 0079](0079-a-destroyed-static-is-gone-and-a-polygon-is-stood-on-from-above.md)
  (the support takes a polygon only from above; a destroyed static is gone);
  `docs/behavior/weapons-and-projectiles.md` (*The geometry: a slab test
  against an AABB*).

## Context

`mou1scn1`'s radio-telescope dish has a mount (`S_1FOCAL`) held over the bowl
by four arms (`S_1FOCLA` to `D`, `MOU1ARE1` keys 14, 16, 18 and 12). Each arm
is drawn as one thin sloped slab, 12 triangles, 3.3 to 4.7 m thick at about
50 degrees, from its foot on the dish's rim up to the mount.

**Both original builds box a node of kind 0 or 1 by its vertices' world
box** (the reads are in `mercs_app::turned_boxes`'s module note): the slab
test stops a shot and a Mech's swept movement anywhere inside that box, and
the support query holds a Mech up on its top. The arms are kind 0. Their
slope is in their vertices, not in their node's matrix (the census below:
none of the four is turned), so `RULE` 102's own frame leaves them as they
are, and each collides as the whole box round its slope: arm A 12 by 217 by
185 m, B and D 227 by 170 by 50 m, C 12 by 118 by 259 m. A wall in the open
air beside the drawn arm, a floor up to 215 m over its drawn top, a volume
every shot under the arm stops in.

**His flight hit one.** `<flight-runs>\fleet-e-mou1scn1-20261206-151021\remade\client.log`,
tick 9848: "contact: a static object at speed 17.07, normal y 0.00", the jolt
`(0, 0, 1)`: walking south at about `x` 128.65 m he was stopped 2 m short of
arm B's box face at `z` -447.59, the drawn arm 40 m south of him. From tick
19883 to past 20673 he met the same box's south face (normal `-z`) a dozen
times at about (99.8, -501.9) m.

## The census (before the predicate)

`mercs-session`'s `slender_boxes` (an ignored archive test; the table
`<lane-scratch>\world-remake-3\arms\census2\pieces.tsv` and the notes
`<lane-notes>\wr3-arms.md`) measures every kind-0
and kind-1 box collider of the 108 mission scenes (and, from the second run,
the MercNet maps), as a flight under Enhanced's column assembles its world:
the share of its box its drawn mesh's convex hull fills, whether the mesh is
closed, the largest free gap from each face of the box in to the mesh, and
the floor where a body walking on the ground under the box is stopped by it
though nothing is drawn there (the sweep's point over the ground outside
the hull; for a 14 m body and the Catapult's).

**The simulation's body**: a Mech's movement is swept as a segment at its
`MGEO` field 0 over its feet, lengthened by its radius: the Catapult 6.54 m
and 6.40 m, the Atlas 8.18 m and 8.10 m.

1,992 colliders in 54 of the 108 scenes. **460 of them in 47 scenes leave
some floor where a Catapult is stopped by the box and by nothing drawn**:
DropShips standing on their legs, crashed ships, launch gantries, boats, any
round thing in a square box. That is many, so the rule is built for the
arms alone and the rest is listed for the owner (below).

The hull's share of the box, the leanest closed pieces:

| Piece | Scene | Box, m | Hull share | Closed |
|---|---|---|---|---|
| `S_1FOCLB`, `S_1FOCLD` (arms B, D) | mou1scn1 | 227 x 170 x 50 | 0.005 | yes |
| `S_1FOCLA` (arm A) | mou1scn1 | 12 x 217 x 185 | 0.021 | yes |
| `S_1FOCLC` (arm C) | mou1scn1 | 12 x 118 x 259 | 0.028 | yes |
| `S_1GRLGA` to `D` | buz1scn1 | 3.3 x 18.4 x 3.2 | 0.054 | yes |
| `S_1BOATB`, `S_1BOATA` | gra1scn1 | 74 x 40 x 72, 72 x 75 x 31 | 0.14, 0.24 | yes |
| `S_1FOCAL` (the mount) | mou1scn1 | 62 x 75 x 65 | 0.41 | yes |

Open meshes under 0.05 (a one-sided sheet has no inside to wind out of):
`out1scn1`'s wind turbines `S_BWINDC`, `S_BWINDD` and flag `S_BFLAGB`, the
crash debris `V_ACRSHF` on `sig2`-`sig4scn1`, `lut2`/`lut5scn1`'s moving
`S_1LWING`. `sig1scn1`'s four `S_BAPGLS` are closed but flat (a pane drawn
both ways, no volume).

## The rule

A standing kind-0 or kind-1 piece (no path task moves it, and `RULE` 102's
own frame does not take it) is **slender** when its drawn mesh is closed
(every edge of its welded triangles met once each way), encloses a volume,
and its convex hull fills less than **0.04** of its box
(`mercs_app::slender_boxes::SLENDER_SHARE`). The threshold sits between the
arms' 0.028 and the next closed piece's 0.054 (a factor of 1.9; that piece
is a 3.3 m box no Mech fits beside). **It selects the four arms on
`mou1scn1` and nothing else** (the census asserts it).

A slender piece **collides as its drawn triangles**: they are its collider,
wound out of the mesh (all turned over when the mesh winds in), under its
world box as the root the descent starts from, the form `RULE` 102's own
frame and a kind-5 sheet take; its **upward** triangles hold a Mech up (the
same triangles, so a destroyed one's removal finds them). Its sphere, its
world box, its key, its category and its hit points are unchanged. Every
other piece is the collider it was, byte for byte.

**Both columns**, his word. Every recording made before `RULE` 113 and
`MERCS_SLENDER_BOXES=boxed` keep both builds' world box; the soak and the
harnesses assemble with the default, `Boxed`. A net game's server and
clients take it from the match's ruleset (`world_repair::options`), so
their worlds agree; the protocol is unchanged.

## Every reader of the box

The rule changes what the assembly hands the runtime (`Target::polygons`,
`contributes_support`, the support's polygons), not any reader. The readers
that dispatch on a polygon collider already met one on every kind-0 or
kind-1 piece `RULE` 102 turned, so the arms are read as a turned box is:

- **Changed by the data, no code**: a Mech's swept movement
  (`MissionRuntime::sweep_world`, `segment_hit_indexed`: the contact he hit),
  shots and beams (`projectiles`), the line of fire and the lock's sight
  (`line_of_fire_blocker`), the support (`SupportSurface`: what stands or
  lands on it), a destroyed piece's removal (`remove_scenery`), the spawn
  checks (`spawn_clear` now judges a start against the arm's faces;
  `spawn_beside` no longer lists it as a building's box), the relief AI's
  probe, the craft patrol's sight.
- **Changed in code**: the relief's masks (`relief_masks`) keep a slender
  box's world box footprint, as they keep a turned box's.
- **Left**: the review-only cost counter (`lock_sight_cost`), the client's
  draw (the faces drawn are the archive's either way), `sheet_collision`
  (it pairs kind-5 sheets only).

## The second step: the mount the arms carry (amended 2026-12-06)

**His words.** To the question "The mount stays a box. Its box top is up to
72 m above its drawn top, 230 m over the bowl, so only a jump-jetting Mech
could meet it. Change it too, or leave it?": "Change it too." To "460 other
pieces in 47 scenes have the same kind of fault ... they would be their own
task": "Alright, we'll set that up as a task for later." So the rule is
widened by one step, for the mount, and none of the 460.

**The reason, not the name.** The mount (`S_1FOCAL`, `MOU1ARE1` key 7, 64
triangles, closed, 70,919 m3, hull share 0.41) is not slender; what sets it
apart is that it **rests on nothing but slender pieces**: the arms' upper
corners lie inside its box and nothing else comes near it, 230 m over the
bowl. So a standing boxed piece of kind 0 or 1 (no path task moves it, not
`RULE` 102's) whose drawn mesh is closed and encloses a volume is
**carried** (`mercs_app::slender_boxes::rest` and `carried`) when:

- a selected slender piece's drawn corner comes within
  `CARRY_REACH` (1 m) of its box, and
- no other collider is under it: none that comes within 1 m of the box and
  reaches down to within 1 m over its floor (a box collider by its floor; a
  polygon collider, the terrain among them, by a triangle that meets the
  box so widened, by the separating axis test, with a corner that low), and
- its floor is more than 1 m over the ground plane (the support's floor
  where nothing else is).

A carried piece takes the arms' collider by the same mechanism: its own
triangles wound out, under its world box as the root, its upward triangles
holding a Mech up in place of its box's top; its sphere, box, key, category
and hit points unchanged. It is decided once the whole closure's colliders
are in, every candidate judged before any is changed (`world::assemble_with`,
after the resources' loop, before the support is built); a carried piece
joins `MissionWorld::slender_boxes`, so the client's readers (the dressing's
ground, the draw reach) treat it as they treat the arms.

**The census for the property, before it was settled** (`mercs-session`'s
`slender_boxes`, the 108 scenes and the 13 MercNet maps; tables
`<lane-scratch>\world-remake-3\arms2\census1\` before the wiring and
`census2\` after; notes `<lane-notes>\wr3-arms2.md`).
Every piece within 50 m of a slender piece's drawn corner:

| Piece | Box y, m | Reach, m | Under it | Carried |
|---|---|---|---|---|
| `S_1FOCAL` (the mount, key 7) | 539.7 to 615.0 | 0.00 | nothing; floor 539.7 m | **yes** |
| `S_1FOCLD` (arm D, 12) | 401.3 to 571.4 | 18.91 | `T_1MNDSH` (the dish, key 5) | slender itself |
| `S_1FOCLB` (arm B, 16) | 401.7 to 571.8 | 20.86 | `T_1MNDSH` | slender itself |
| `S_1HPGHQ` (the station, 9) | 465.3 to 567.5 | 21.99 | `SA1HPGHQ` (key 8) | no (open mesh) |
| `S_1FOCLC` (arm C, 18) | 458.1 to 576.4 | 27.63 | `T_1MNDSH` | slender itself |
| `S_1FOCLA` (arm A, 14) | 347.6 to 564.2 | 27.76 | `T_1MNDSH` | slender itself |

Of the 151 standing closed pieces with a volume that are not slender, 4
rest on neither the ground nor another collider: the mount, and three of
`buz1scn1`'s gear legs `S_1GRLGA`, `C`, `D` (floor 97.9 m; no slender piece
reaches them, so they are not carried). The first run counted 82 such
pieces: a piece standing on the flat ground plane (`y` 0) met no collider
there, so the ground plane and a floor coplanar with the terrain were added
to the test before it was settled. **The property selects the mount and
nothing else**; the census asserts it, and that the selection is the four
arms and the mount.

**What the mount does now** (`dish_arms`'s `the_mount_collides_as_it_is_drawn`
and `a_destroyed_mount_and_the_mount_without_its_arms`, both presets):

- over (330.7, -478.7) m, where the box's top stands highest over the drawn
  top, the box held a Mech at 614.96 m; the drawn top holds it at 569.72 m,
  and the Catapult let go 3 m over it rests there after a second;
- 224 of 576 cells of the box's footprint have nothing drawn over them: a
  shot dropped through each is stopped by the box (at 614.96 m) and passes
  under the rule; one dropped where the body landed meets the drawn top at
  569.72 m;
- a body rising at 55 m/s (as a jump jet lifts it) from 20 m under the box's
  floor at (348.8, -459.8) m, where the drawn underside is 590.55 m: the box
  stops its sweep point at 533.12 m (the floor, 539.66 m, less its reach), the
  drawn underside at 585.85 m;
- destroyed (it is a static), its top holds nothing up and its collider is
  gone, as an arm's; with the four arms destroyed it is not removed with
  them and hangs where it was (scenery does not fall), as its box did;
- the arms are what the first step gave them (12 triangles each; the
  figures above unchanged), and every other collider, the station's support
  and the paths' lifts are unchanged.

## What it leaves

- **The rest of the census** (for the owner, a later task by his word): the 460 pieces in 47 scenes
  with empty box floor a Mech walks into; the top of the table by that floor
  is the crashed DropShip `V_BCRSHD` (sig2-4, 8,181 m2), `S_BWOLBA`
  (wol2, wol4), the standing DropShips `V_BDROPC` (gra3-5, sig1, tra1-4),
  the turned `V_1DROPX` (dow2), `S_BWNDPR` (iva1), `gra1scn1`'s boats,
  `S_BCNTR` (out1), `V_BDROPA` (rog1), the launch gantries `S_BLPGTA`/`B`
  (iva2, iva4, mcc4, mcc7). Most are open meshes, which this rule's form
  (a closed collider) cannot take as they are.

## Tests

- `mercs_app::slender_boxes`'s unit tests: a solid box is not slender; arm A
  is (0.021); the census's edges (0.028 and 0.039 in, 0.041 and 0.054 out);
  a flat pane drawn both ways and an open sheet are not; a mesh wound in is
  turned out and its top holds a Mech up. The second step's: the separating
  axis test (a triangle through, beside, off a corner by its plane, at a
  corner); a mount on an arm is carried, and not with no slender piece, a
  box under it, the ground at its floor, or the arm 2 m short of it; a box
  on its top holds nothing up.
- `mercs-session`'s `slender_boxes` (archive): the census over the 108
  scenes and the 13 MercNet maps (2,136 colliders in 60 of 121 worlds);
  both presets select the same pieces; the property of the second step
  carries the mount alone; the selection is the four arms and the mount; the
  threshold lies between the slender selected's greatest share and the next
  closed piece's.
- `mercs-session`'s `dish_arms`: the second step's two tests (above, *What
  the mount does now*); the first step's figures below are unchanged by it.
- `mercs-session`'s `dish_arms` (archive, `mou1scn1` started as a flight
  starts it, the player in the Catapult):
  - **his walk**: stood on a floor at his ground (407.7 m, the remade
    dish's sheet, which the archive's world lacks) 20 m north of arm B's box
    face along `x` 128.65 m, walked south at full throttle for 6 s. Boxed:
    stopped at `z` -441.19 m, the face less the Catapult's radius, 801 world
    collisions. Enhanced and Classic: on under the arm to `z` -506.55 m, no
    collision;
  - **shots**: a level shot at his sweep height (414.24 m) through arm B's
    empty north part along his line is stopped by the box and passes under
    the rule; a shot dropped through each arm's middle meets its drawn top
    (511.03, 516.27, 547.55, 515.87 m, where the box's top is 564 to 576
    m), one fired up meets its underside, under both presets;
  - **standing**: over arm A's middle the box holds a Mech at 564.21 m, the
    drawn arm at 457.85 m; the Catapult let go 3 m over it rests at 457.85
    m after a second; every other collider but the mount, its polygons, the
    station's support and every path's lift are unchanged;
  - **destroyed**: each arm is a static (its `GT` record); destroyed under
    the rule, its drawn top holds nothing up and its collider is gone.
- The plan from above: `<lane-scratch>\world-remake-3\arms\grid\from-above.png`
  (drawn before the second step, the mount still boxed; on the archive's dish ground: a 14 m body stopped over 2,697 m2 boxed and
  119 m2 drawn; the Catapult 1,478 and 119 m2, the drawn arms' own feet).
- The plumbing's tests: `mercs-campaign` 271 (the save fixture re-pinned),
  `mercs-shell` 2, `mercs-session` 89, the client's campaign, preset
  restart, standard run, reach and dressing 254.

## Consequences

- `RULE` version 113, one byte after 112's: 0 boxed, 1 drawn.
- A selected piece costs its own triangles at the descent (12 for an arm),
  behind its sphere and box gates as before; a piece the rule does not
  select costs exactly what it did.
- The assembly measures each standing kind-0 or kind-1 piece once (its
  hull) when the rule is on. The second step costs nothing in a world with
  no slender piece; in `mou1scn1` each closed candidate is tested against
  the arms' corners, and only one they reach against the other colliders.
- The mount's collider is its 64 triangles, under its box and sphere.
