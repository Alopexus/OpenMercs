# ADR 0244: a sealed box's floor lowered (RULE 122)

Status: built, unflown (2026-12-07, lane wr6-boxes2). `RULE` version 122, both presets.

## His words

The fourth checklist (`FLIGHT_CHECKLIST_WORLD_UPLIFT_4.md`, section D, item 26): "RULE 120 took the 12 widest pieces.
Halving its threshold adds three (`S_BCNTR` in out1, `S_BWNDPR` in iva1, `S_1BOATB` in gra1); 217 pieces with an
opening in the air need another form. Go on?" His answer: "Go on." He had flown RULE 120 (under gra3scn1's DropShip,
on wol2scn1's mound) and accepted it in both presets.

## The rule

**RULE 122**: RULE 120's predicate ([ADR 0242](0242-a-sealed-box-collides-as-it-is-drawn.md)) with the least free
floor lowered from `SEALED_FLOOR` (5,000 m2) to `LOWERED_FLOOR`, **1,000 m2** (`mercs_app::sealed_boxes`). Nothing
else changes: the sealed test, the seat, the free floor, the collider, the support, the readers. A piece a path
task moves stays boxed. Both columns. Before 122 (`Rules::sealed_floor`, `SealedFloor::Wide`) and under
`MERCS_SEALED_BOXES=5000` (or `wide`): RULE 120's 5,000 m2, drawn; `MERCS_SEALED_BOXES=boxed` is still the box.

## How the value was chosen (the census)

`mercs-session`'s `sealed_floor::the_lowered_floor_selects` (ignored archive test; 108 scenes and 13 MercNet maps).
For each sealed, standing, unturned piece RULE 113 does not take, with at least 600 m2 of free floor, the census
measures what lies over its free floor with the collider it would get (`sealed_boxes::overhead`):

- **lifted walking under a roof**: free cells whose lowest face of the collider stands over 6.30 m (the least
  sweep, the Cicada's: a Mech's movement meets the world as one level segment at its `MGEO` field 0, so a face over
  that is passed under) and whose lowest face that holds a Mech up stands within 10 m of the floor (the support
  takes the highest face within 10 m of the feet, over or under them): a Mech walking under it is stood on it;
- **stood on jumping under a thin roof**: such cells whose top is less than 3.70 m over the lowest face (the band
  less the least sweep), within 30 m of the floor (10 m and a jump, 20 m: a labelled stand-in, a jump peaks 14.7 m,
  ADR 0124).

| free floor at least | adds | |
|---|---|---|
| 5,000 (RULE 120) | 12 | the 8 `V_BDROPC`, 2 `S_BWOLBA`, 2 `S_1CRIER` |
| 2,500, 1,250, **1,000** | 3 | `out1scn1` `S_BCNTR` 4,941 m2 (a block whose overhang stands 10.29 m over the floor; walked under, nothing lifts); `iva1scn1` `S_BWNDPR` 4,802 (a 7.6 m slab with low arms; walked beside); `gra1scn1` `S_1BOATB` 3,676 (a boat; walked beside to its hull; 51 m2 under its boom a jump stands a Mech on) |
| 955 | 1 | `gra1scn1` `S_1BOATA`: **33 m2 lifted walking under** its hull's faces 6.3 to 10 m up, 92 m2 under a jump |
| 879 to 600 | 32 | 21 mounds `S_1BNVGD`/`S_ABNVGD` (879, clean), 3 windmills `S_BWNDML` (749, 28 m2 lifted under the wheel), 4 `S_BNUCBE` (717), 8 `S_1BNVGE`/`S_ABNVGE` (699), 2 `S_1MBLGA` (656) |

**1,000 m2 is the lowest round value at which every piece selected is one a Mech plainly passes under or beside**;
the next one down, `S_1BOATA`, lifts a Mech walking under its hull, so it stops there. `S_1BOATB`'s boom is the one
wart taken (a jump under it stands a Mech on it, as the box's top would). RULE 120's own pieces are unchanged
(`S_1CRIER`'s 31 m2 is measured from a box floor 30 m in the air, under which nothing walks).

## RULE 113's carried pieces stay RULE 113's

At 1,000 m2 the floor falls under `mou1scn1`'s dish mount `S_1FOCAL` (3,173 m2 of free floor), the piece RULE 113's
second step carries. With RULE 113 on, it is RULE 113's and this rule never sees it; with
`MERCS_SLENDER_BOXES=boxed` (RULE 113's control) RULE 122 drew it where the lever asks for both builds' boxes
(`dish_arms::the_mount_collides_as_it_is_drawn` failed on it, the class ADR 0242's last paragraph mended for the
arms). So **a closed piece (RULE 113's carriable test) whose box comes within `CARRY_REACH` (1 m) of a drawn corner
of a piece RULE 113's own predicate selects is left to RULE 113**, whatever its switch says. It changes no selection
with the rules at their defaults.

## RULE 102's turned pieces stay RULE 102's

Mended 2026-12-08, after the round's server suite. As first built, rules 120 and 122 skipped a piece "the own
frame had taken", so with RULE 102 switched off (`MERCS_TURNED_BOXES=world`, a recording made before 102, the
control of 102's own tests) the lowered floor took FREB's 26 turned bridge decks ("sealed boxes: Drawn, 26 drawn
as they are") and drew them where the lever asks for both builds' world box. Two server tests whose control is
RULE 102 off failed on it (`freb_bridges`: a Mech held up on the world box beside a deck fell). The lane's checks
ran no server test and, with RULE 102 on, nothing differs. Now **a standing piece turned off the world's axes,
RULE 102's own predicate whatever its switch says, is never RULE 120's, 122's or 123's**: under
`TurnedBoxes::World` it is the world box. With RULE 102 on the set is what these rules skipped already. Checked:
the seven box rules' archive tests alone, 20 passed; the server suite whole, 136 passed.

## What a Mech and a shot meet (`sealed_floor::a_mech_and_a_shot_pass_beside_the_pieces_it_adds`)

The Catapult walks west along a line 5 m inside each box's south side, 12 s at full throttle; a shot 3 m up runs
the same line to 20 m in. At RULE 120's floor (a Custom ruleset): `S_BCNTR` stops the Mech at its side (36
collisions), `S_1BOATB` too; `S_BWNDPR`'s 7.58 m box is climbed, the Mech stood on its top; every shot stops at the
box's side. Lowered (Enhanced and Classic alike): through `S_BCNTR` 178 m with no collision; past `S_BWNDPR` 152 m,
stood at most 5.00 m on its drawn arms; 45 m into `S_1BOATB`'s box to its hull, which stops it; every shot passes.

## Not measured

A flight; stills of the client; the AI at the three pieces; the relief under them (out1, iva1, gra1 fly the
original's ground in Classic and the relief in Enhanced: the walks above are on whatever each scene assembles).
