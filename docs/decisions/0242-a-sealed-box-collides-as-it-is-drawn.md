# ADR 0242: a boxed piece whose drawn shells are sealed collides as it is drawn (RULE 120)

Status: built, unflown (2026-12-07, lane wr5-boxes). `RULE` version 120, both presets.

## His words

Of `mou1scn1`'s dish arms (RULE 113, ADR 0234): "the collision volumes around the disk itself seem to be a bit
janky", and to the fix: "We'll fix it for enhanced and classic". Of the 460 other pieces whose boxes hold floor a
Mech is stopped on with nothing drawn: "Alright, we'll set that up as a task for later." On checklist 3, "Yes" to
this session.

## The census it starts from

Lane d-boxes (`notes/wr5-d-boxes.md`; `imports/remake/world/world-remake-5/d-boxes/`): 455 pieces in 46 scenes
whose boxes stop a Catapult on 479 thousand m2 where the drawn faces stop it on 107 thousand; 67 closed, 126
more closed once the loops at the box's floor are capped, 167 once loops buried in another shell are ignored
too; 217 with a loop open to the air. The worst by what a player meets: `V_BDROPC`, a DropShip (a closed 80 m
dome on nine legs), eight standing in gra3, gra4, gra5, sig1 and tra1 to tra4.

## What the form does on an open mesh today (seen)

`mercs-session`'s `sealed_boxes::what_the_drawn_form_meets_at_a_dropship` (tra1scn1, `TRA1ARE2:1`):

- RULE 113's measure: closed false, enclosed volume 0, hull share 0.546; `selects` false. An open mesh is never
  RULE 113's, and its `collider` would keep the authored winding.
- Ten shells: the dome (164 triangles, closed, 283,207 m3, wound out) and nine legs (20 triangles each: a loop at
  the floor and one at the top, 481 m3 capped, wound out). The authored winding is out in every shell.
- **Every polygon is tested from its front alone** (`mercs_sim::projectiles`: a face whose winding normal does
  not oppose the segment is refused): a shot, a Mech's swept movement (`sweep_world`, the same `segment_hit`) and
  an AI's avoidance probe alike; the support takes an upward face only (W15). A shot from inside a leg outward
  passes; one at a leg from outside stops on it; one under the dome passes; one up into the dome's underside
  stops on it.
- **The legs' tops are not inside the dome**: they stand at 6.20 m, the dome's underside over them at 6.33 m. A
  Mech's movement is a level segment at its `MGEO` field 0 over its feet; the Cicada's (6.30 m), the Sentinel's
  and the Thug's (6.32 m) run in that 13 cm slit and would walk through a leg.

So the design needed one thing more than the sealed test and a winding a shell: the seat below.

## The rule

**A shell is sealed** (`mercs_app::sealed_boxes`) when its welded triangles (1 cm) are consistently wound (no
edge met twice the same way), it encloses at least a litre with every loop capped flat from its centroid, and
every boundary loop lies either at the piece's floor (every corner within 0.5 m of the box's floor) or is
buried in another sealed shell of the same piece: every corner and every edge's middle inside that shell
(capped) or within 0.5 m of its drawn faces. Its winding is out when that capped volume is positive. **A piece
is sealed** when every shell is. No cap is added to the collider.

**The seat**: a buried loop's corner that lies outside the shell burying it is moved, in the collider only, to
the nearest point of that shell and 10 cm on into it (`SEAT`). The DropShip's 45 leg-top corners go from 6.20 to
6.43 m; nothing is added, nothing visible moves. This departs from the brief's letter ("wholly inside"): the
DropShip's legs are not inside its dome, and without the seat the guarantee the form rests on (nothing reaches an
opening) does not hold for three chassis.

**The free floor** (`Seal::free_floor`), a measure of the piece alone: a 48-square raster on the box's
footprint; a cell is free when its centre is outside every shell (each capped) at five heights from the box's
floor up to the Catapult's sweep, 6.54 m (12.5, 37.5, 62.5, 87.5 and 99.9 per cent of the band). The plan
area of the free cells, in m2. It is exact arithmetic on the mesh alone, the same on every machine.

**RULE 120**: under `SealedBoxes::Drawn` (both columns), a standing kind-0 or kind-1 piece that RULE 102's own
frame leaves, RULE 113 does not select, and no path task moves, sealed, with a free floor of at least
`SEALED_FLOOR`, collides as its drawn triangles, each shell wound out and its buried loops seated, under its
world box as the root; its box leaves the support for its upward triangles. Its sphere, key, category and hit
points are as they were. RULE 113's carried pieces are decided first, seeing these pieces boxed, so RULE 113's
selection is unchanged (the census asserts it). Before 120 and under `MERCS_SEALED_BOXES=boxed`: the box.

**"RULE 113 does not select" is read off RULE 113's predicate, not off its switch** (mended 2026-12-07, after the
archive suites). As first built the test was "RULE 113 did not take it", so with RULE 113 switched off
(`MERCS_SLENDER_BOXES=boxed`) RULE 120 took two of `mou1scn1`'s four dish arms (`S_1FOCLB`, `S_1FOCLD`: "sealed
boxes: Drawn, 2 drawn") and they stayed drawn where the lever asks for the original's boxes. Three archive tests
whose control is RULE 113 off failed on it (`dish_arms`'s shot and walk, `slender_boxes`'s census); the lane's own
census ran with RULE 113 on and could not see it. Now a piece RULE 113's `selects` is true of is never RULE 120's:
under `SlenderBoxes::Boxed` it is the box. With both rules at their defaults nothing changes (the 12 pieces and
their colliders are the same; `sealed_boxes` and `dropships` pass as before).

## The threshold

`T` = **5,000 m2**: the largest whole thousand that still selects all eight standing `V_BDROPC`, each 5,273 m2.
The census (`sealed_boxes::the_campaigns_sealed_boxes`, 108 scenes and 13 MercNet maps): 2,136 kind-0/1 box
colliders; 678 sealed; 612 sealed, standing, unturned and not RULE 113's. Asserted piece by piece.

| at | adds | pieces |
|---|---|---|
| `T` = 5,000 | 12 | `V_BDROPC` gra3, gra4, gra5, sig1, tra1, tra2, tra3, tra4 (5,273 each); `S_BWOLBA` wol2, wol4 (5,283; a 21 m mound turned 45 degrees in its box); `S_1CRIER` rec1, sur1 (6,403; a DropShip hanging 30 m over the ground, its box y 62.26 to 85.64 m) |
| `T/2` = 2,500 | 3 | `S_BCNTR` out1 (4,941), `S_BWNDPR` iva1 (4,802), `S_1BOATB` gra1 (3,676) |
| `T/4` = 1,250 | 0 | none |

The next eligible piece under `T` is `S_BCNTR` at 4,941 m2 (59 m2 under it); the selected least is 5,273. Not this
rule's: four `V_BDROPC` a path task moves (mcc4, mcc7, wol1 twice), six `V_BDROPE`, two `S_1CRIER` (dom1, dou1),
spa2's `S_1TAIL` and `V_1MENG` (moved; they keep their world boxes); freb's `S_1RAMP` (turned: RULE 102's own
frame).

## What a Mech, a shot and an AI pilot meet (`mercs-session`'s `dropships`, ignored archive tests)

- **gra3scn1** (flat ground): the Catapult walks under the dome between the legs, west to east and east to west,
  under Classic and Enhanced, with no world collision; the box stopped it. The least clear height over its line
  is 7.09 m. A leg stops the Catapult and the Cicada (the seat). The Atlas (8.18 m) is stopped by the dome's
  underside. **The height of a Mech is tested against a face over it only by its sweep**: a level segment at
  `MGEO` field 0 over its feet; a face over the sweep is not met, one the sweep reaches stops it.
- **tra1scn1**: the scene's own ground under the ship's box rises from 0.02 to 14.34 m over its floor (in every
  ruleset; not the relief), so the dome meets the hill and no Mech walks under it there; it is stopped by the
  dome's underside where the hill reaches it.
- Both: a shot 3 m up under the dome passes; at a leg or the dome it stops on the drawn face. A Catapult let
  down on the dome's shoulder rests on its drawn top (72.59 m; the box's top 80.08 m). The ship's static is bound
  to an objective (tra1: star 0 record 22; gra3: star 0 record 15); a shot meets its drawn face by the same test
  the damage follows, and destroyed, its top no longer holds a Mech.
- **AI**: the avoidance probe is the same `segment_hit` (sphere, then box, then the polygons), so it reads the
  drawn faces; the bearing it turns by is the piece's box's middle. In gra3, wol2 and rec1, across the piece and
  at a corner, the rule adds no unstick and no world contact within 15 m of it (gra3: the AI walks under the dome,
  10.8 s inside the box's footprint). tra1's AI stands idle (no figure).
- `S_BWOLBA` (wol2): a Catapult walking 5 m inside the box's south face climbs the mound as drawn (to 19.97 m of
  20.74); the box stopped it. `S_1CRIER` (rec1): it hangs over the ground; the rule changes only shots at it and a
  Mech let down on it.

## The client's readers

The relief masks, the dressing's ground and the draw reach's sheets skip a sealed box as they skip RULE 113's
(each took a polygon target that holds a Mech up as terrain). The impact's normal (`debris::impact_normal`) takes
the drawn face a shot met, as for any polygon target. Craters: as for RULE 113, a heavy hit on the top of a
selected piece with no static behind it may mark it (tra1's and gra3's DropShips have statics and are not
marked; the others not checked).

## Not measured

The relief's effect where a remade terrain or the relief rises under a ship (tra1's is the scene's own); a flight
build; a still of the client's drawing (the plan pictures show the colliders); a net game (the rule reaches the
simulation and a net game's server and clients take it from the match's rules, as RULE 113's); the `T/2` pieces'
behaviour.

## What the next form must take

The 217 pieces with a loop open to the air (a hall's doorway, a roof slab's underside): their openings are
reachable, so their triangles alone do not stop a shot from every side. They need a cap or a second winding, a
form this rule does not have.
