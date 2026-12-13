# ADR 0257: an open box's floor lowered, measured from its highest foot (RULE 131)

Status: built, unflown (2026-12-08, lane wr7-piers). `RULE` version 131, both presets. It lowers ADR 0245's
floor and, under the lowered floor alone, measures that rule's lift and jump from the piece's highest foot; it
is a record of its own (as ADR 0244 is for ADR 0242's floor) because it has its own version, column and lever.

## His words

Checklist 5, D5, whether `RULE` 123's next families should be taken ("gra1's piers next by size; then the
families left boxed"): "Go on."

## Why the piers were boxed

`RULE` 123's census row for `gra1scn1`'s piers: `S_1PIERA` (`GRA1ARE1:2`) 1,490 m2 of free floor, `S_1PIERB`
(`GRA1ARE1:4`) 1,483 m2, every opening in the air, taller than the least sweep, lift 0, jump 0. **They missed
the predicate by its floor alone** (`OPEN_FLOOR`, 2,000 m2). Nothing else with an opening lies between 1,000 and
2,000 m2 in the 108 scenes and 13 MercNet maps (the next is `S_BNUCBA`, 717 m2).

## What the measure missed: a pier on a slope

Each pier is a deck 17 by 88 m, 1.1 m thick (underside 32.53 m, top 33.63 m), on two rows of six piles. The
predicate measures a roof's lift and jump over the box's floor, the lowest point of the piece. `S_1PIERA`
stands on the shore: its piles' feet climb from 3.12 m to 25.76 m, and the ground under its deck rises from
2.5 m at the sea end to 31.5 m at the land end; its top is 8.8 m over the ground at `z` -263 m, inside the
support's 10 m band, where the box's floor put it 30.5 m clear. A Mech walking under its land end would be
stood on its deck, the class `RULE` 123 leaves boxed.

## The rule

**RULE 131** (`mercs_app::open_boxes::OpenFloor`, `select_at`): under `Lowered` (both columns), `RULE` 123's
predicate with

1. the free floor at least `LOWERED_OPEN_FLOOR`, **1,000 m2** (the largest whole thousand that takes the piers);
2. **the lift and the jump measured from the piece's highest foot** (`open_boxes::highest_foot`: the highest of
   the lowest points of the shells that come down under its roof; never under the box's floor), in place of the
   box's floor (`sealed_boxes::overhead_from`). On level ground the foot is the floor.

`S_1PIERA`: highest foot 14.89 m, jump 1,483 m2: **left boxed**. `S_1PIERB`: foot 2.55 m, lift 0, jump 0:
**drawn**. Under `Wide` (every recording before 131, `MERCS_OPEN_BOXES=2000`) the predicate is `RULE` 123's
exactly. The piece is drawn as `RULE` 123 draws one (its open shells both ways; its box leaves the support for
its upward faces wound out).

## The census (`open_floor::the_lowered_open_floor_adds_the_piers_alone`)

10 pieces at 2,000 m2, 11 lowered: the lowered floor adds `gra1scn1:GRA1ARE1:4:S_1PIERB` alone, with every
earlier box rule's switch as its column has it and with `RULE` 102, 113 and 120 all off at once (each rule's
own predicate is read whatever its switch). Both presets select the same; `boxed` selects none; `RULE` 113's
and 120's selections are unchanged.

## What a Mech, a shot and a jump meet (`open_floor::what_a_mech_a_shot_and_a_jump_meet_at_the_piers`)

The figures are in the lane's notes (`<lane-notes>/wr7-piers.md`) and the test's lines. Under the deck of
`S_1PIERB` (ground 0 to 10.3 m, underside 22.2 to 32.5 m over it) the Catapult, the Atlas and the Mauler walk
across between two pile pairs both ways, through, with no world collision, never stood over the ground; along
under it they are never lifted. Let down onto it a Mech rests on its top; it walks along the deck and off its
sea end. A shot 3 m up across under it passes; at a pile it stops. A jump: no Mech's jump meets a roof (the
movement has no vertical sweep; a Catapult holding its jets 3 s peaks 81 to 86 m over the ground), and where it
comes down is in the test's lines. An enemy AI Mech (lane tanks-ai's method, `gra1scn1` slot 0, 50 t) walks
under it and out in 6 of 6 runs under Enhanced, lifted 0.00 m, no world contact; under Classic it steers round
it as round the box (`RULE` 132).

## Not measured

A flight; stills; `S_1PIERA` beyond its census row and ground profile (it stays boxed); a net game (the rule
reaches the world's assembly and a net game takes it from the match's rules).
