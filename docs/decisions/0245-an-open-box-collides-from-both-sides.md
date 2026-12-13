# ADR 0245: a boxed piece with an opening in the air collides as it is drawn, its open shells from both sides (RULE 123)

Status: built, unflown (2026-12-07, lane wr6-boxes2). `RULE` version 123, both presets.

## His words

The fourth checklist, section D, item 26: "... 217 pieces with an opening in the air need another form. Go on?"
"Go on."

## How the collider treats a triangle's two sides (read before building)

- **A shot, a Mech's sweep and an AI's probe** all go through `mercs_sim::projectiles::sweep_target`, which refuses
  a face whose winding normal does not oppose the segment (`0x10019109`'s cull, both builds): **one-sided**. Both
  sides cost one more copy of each triangle, turned over, in the collider: twice the triangles of the open shells
  (median 42 a piece), tested only inside the piece's box and sphere, as now.
- **The support** takes upward faces only, and the highest within 10 m (`SUPPORT_BAND`) of the feet, over them or
  under them. Turned over, an open shell's underside would face up: a Mech under it would be stood on it. So "both
  sides" is not built for the support: it takes the upward faces of each shell wound out by its capped volume (the
  side the original draws), a sealed shell's and an open one's alike.
- **A Mech's movement** is one level segment at its `MGEO` field 0 over its feet (6.30 m the Cicada to 8.18 m the
  Atlas), lengthened along the motion by its radius: a face over it is passed under, and one under it, met from the
  side, is climbed by the support as a box's top is. A drawn face low enough to be under every sweep and with no top
  over it would be walked through.

## Where the design cannot be built as written

"It holds a Mech up on whichever of its two faces is turned up": not built (above). A roof whose top a Mech under it
is within the support's band of is a fault the form cannot mend without changing the support itself; those pieces
are left boxed by measure instead. And a piece lower than the least sweep gains nothing but a walk-through.

## The rule

**RULE 123** (`mercs_app::open_boxes::select`, `sealed_boxes::open_form`): a standing kind-0 or kind-1 piece RULE
102's own frame leaves, RULE 113 does not select and RULE 120/122 does not take, no path task moves, and

1. with a shell that is not sealed, **every exposed loop in the air** (one with a corner at the box's floor is a
   doorway, whose inside the capped measure counts solid, or a foot on a slope, whose underside is the hill's:
   `mou1scn1`'s `S_1HPGHQ`);
2. its box taller than the least sweep, 6.30 m;
3. at least `OPEN_FLOOR`, **2,000 m2**, of free floor (RULE 120's measure, every shell capped);
4. over that floor no free cell under a roof (lowest face over 6.30 m) whose top that holds a Mech up stands within
   10 m of the floor (`lift_floor`: walking under it lifts a Mech), nor less than 3.70 m over its lowest face within
   30 m of the floor (`jump_floor`: a jump under it stands a Mech on it; the 20 m jump a labelled stand-in);

collides as its drawn triangles under its world box as the root: each sealed shell as RULE 120's (wound out, its
buried loops seated), **each triangle of an open shell twice, once each way**; its box leaves the support for the
upward faces of every shell wound out. Its sphere, key, hit points are as they were. Both columns. Before 123 and
under `MERCS_OPEN_BOXES=boxed`: the box.

## The census (`open_boxes::the_open_boxes_selected`, 108 scenes and 13 MercNet maps)

120 pieces with an opening and at least 250 m2 of free floor. **Selected at 2,000 m2: 10**, the two families of tank
on legs: `S_BLPGTA` (iva2, iva4: keys 2, 5, 8; free floor 4,570 m2, open underneath 21.8 m up) and `S_BLPGTB` (mcc4,
mcc7: keys 4, 7; 2,427 m2, 14.1 m up). 2,000 is the largest whole thousand that still takes both. **Classes left
boxed** at 2,000: an exposed loop at the floor 3 (`S_1HPGHQ`; iva3/iva5's `S_1IVATS`, a frame on a deck); no taller than the least sweep 4 (`S_1MCPAB`, a 0.8 m pad;
`S_1IVABG`, iva3/iva5's 3.4 m rails); lifts a Mech walking under 1 (`V_BDROPA`, rog1, 78 m2); stands a Mech jumping
under a thin roof 3 (`V_BCRSHD`, sig2/3/4: the crashed hull's edge). **A lower floor would add**: 1,000 m2 gra1's
piers `S_1PIERA`, `S_1PIERB`; 500 m2 iva3/iva5's 96 m walls `S_1IVALS`, `S_1IVARS`; 250 m2 41 fences and wall panels
(`S_AFENCJ`, `S_AFENCP`, `S_1FENCQ`, `S_1FENCR`). The table: `imports/remake/world/world-remake-6/boxes2/boxes.tsv`;
the sheets `sheet123a.png`, `sheet123b.png` there.

## The four checks (`open_boxes::what_a_mech_a_shot_and_an_ai_meet_at_a_tank_on_legs`; iva2, iva4, mcc4, mcc7)

1. **Not held, thrown or sunk.** Each tank's shells at the floor stand 1.2 m (a leg and its brace) and 11.9 m apart:
   the 11.9 m opening is narrower than the widest Mech (the Mauler, 16.6 m across) and wider than the narrowest
   (2.0 m). The Catapult, the Atlas and the Mauler walk under each tank along the line clear of the legs nearest its
   middle, both ways, through, with no world collision, never stood over the ground, never pushed aside; the box
   stopped all three. A leg stops the Catapult walking at it, not pushed aside nor lifted. (The sweep is one line:
   a Mech's width is not tested against an opening; it passes a gap its body does not fit, as under a DropShip.)
2. **Support.** Walking under: stood 0.00 m over the ground. Let down 3 m over the top: rests on the drawn top
   (95.44 m in iva2, 61.81 m in mcc4). No free cell lifts or stands a jump (the measure, above).
3. **A shot from inside.** Up from 3 m over the floor through the opening: stops on the tank's inner face (92.55 m
   in iva2, 58.81 m in mcc4); one-sided (RULE 120's form) it passes out of the top. Level from the tank's middle:
   stops on its wall's inner face (43.54 m, 31.73 m); one-sided it passes. Between the legs it passes; at a leg it
   stops.
4. **The AI**: **not measured.** In all four scenes the first enemy AI Mech, put 25 m west of the tank with the
   player 15 m east of it, stands where it is put for 40 s (0 m travelled), boxed and drawn, after two tries (as
   `tra1scn1`'s did for RULE 120). The avoidance probe is the same `segment_hit` the shots test.

## Not measured

A flight; stills; the AI (above); the relief under the tanks; a net game (the rule reaches the world's assembly
and a net game takes it from the match's rules, as RULE 120).
