# ADR 0215: The terrain sheets a scene holds over its floor are set down, both presets

- Status: **Built**, 2026-11-23 (branch `fleet/fixes-28`). **Unflown.** `RULE`
  108, both presets.
- The owner's words (his checklist 27 notes, 2026-11-22): "A few of
  myb1scn1's mountains (especially g-marker) are raised a bit too high above
  the ground relief, so we will need to compensate for that (same likely
  goes for the originals in classic)." Checklist 28, question 5, to the rule
  described below ("groups of touching sheets down to 1 cm"; "It would also
  bring out1's range J down 8 to 10 cm in Classic and sur1's six hills
  0.28 m."): "Yes".

## In short

**The archive places some mountains with their feet in the air, and both
builds draw them and stand a Mech on them so.** Range G stands 0.43 m over
the floor on med1scn1 and myb1scn1, sur1scn1's six hills 0.28 m, range J 8
to 10 cm on the out maps themselves. From `RULE` 108 each such group of
sheets is moved down until its lowest corner lies a centimetre over the
floor, which is where the authors put the sheets they did seat. It is the
owner's correction and it is in Classic too.

`MERCS_SHEET_FLOATS=authored` and every recording made before `RULE` 108
keep the archive's placing.

## What was measured before anything was built

The census (`mercs-app`'s `tests/integration/sheet_floats.rs`, against the
archive) takes every kind-5 placement, the sheets a Mech stands on, whose
lowest drawn corner lies over the floor's plane: **286 sheets in 30 of the
108 mission scenes**, and for each the collision's own lowest corner beside
it (they agree everywhere). It showed that the rule could not be "what is
over the floor comes down":

| What | Where | Over the floor | Reads as |
|---|---|---|---|
| Mountains | dom1, dou1, med1, myb1, out1 to out4, rec2, rog1, sur1, wou1 | 6 to 43 cm | a mistake |
| Three spires, a junk pile, fourteen small craters, a hull | rog1, dow2, mcc2, lut2 and lut5 | 3 to 28 cm | a mistake |
| Aprons, and a few mountains | out1 to out4, dom1, dou1, mou1, rec1 | 1 cm | the authors' margin |
| A crater's ring | out1 to out4 | 54 cm | meant: it stands on its apron |
| A runway's painted lines | mcc4, mcc7, sig1 | 32 cm | meant: they lie over their strips |
| The training runway, sig1's mesas, spa3's ice floor | tra1 to tra4, sig1, spa3 | 1.29 to 1.63 m | meant |
| buz1's top, the stations, rog1's ledges, sol3's head, mou1's dish | | 34 m and more | meant |

Nothing lies between 43 cm and 1.29 m.

## The rule

Within one resource, kind-5 placements that **touch** are one group: a
corner of one, as placed, within a unit of a corner of the other on every
axis. A group's **lift** is its lowest placed corner over the floor's
plane. A group is moved down whole, by its lift less one centimetre, when

- its lift is more than 1 cm and no more than 1 m, and
- it hangs over the floor: not every one of its lowest corners lies, in
  plan, over a triangle of a sheet outside the group.

Everything else stays exactly where the archive puts it: a group that
reaches the floor (a ring with its apron), one at the margin already, one
past the metre, and one that hangs over another sheet (the runway's lines:
they share no corner with their strips, and the first cut of the rule laid
them a centimetre over the floor, in the strip's own plane).

Only the placement's height is changed (`translation[1]`), before the scene
is assembled, so the drawing, the support, the collision and the statics
come from the one moved placement. The world keeps what it moved
(`MissionWorld::set_down`), and the two places that resolve the closure
again to find a placement's matrix replay it
(`mercs_app::sheet_collision::place`, the client's `world_assets::pair`), so
a remade sheet is proved against the original where the world built it.

## What it moves

**98 sheets in 16 scenes** (the census under the rule, the same test file):

| Scene | Set down |
|---|---|
| med1scn1, myb1scn1 | sixteen each: F 32 cm, `GA` 42, the rest of G 27, I 42, J 35, K 27, L 25 |
| rog1scn1 | twelve: B 8 cm, D and E 27, L 25, three spires 27 |
| sur1scn1 | its six hills, 27 cm |
| dom1scn1 | `GA` 14 cm, J 7 |
| out1scn1 to out4scn1 | range J, 7 cm |
| dou1scn1, rec2scn1, wou1scn1 | Q 14 cm, `SA` 5 |
| mcc2scn1 | fourteen small craters, 2 cm |
| dow2scn1, lut2scn1, lut5scn1 | a junk pile 14 cm, a hull 6 |

Nothing is new over the floor, nothing moves up, and every sheet is drawn
and stood on at the same height before and after.

## What it cannot mend

**A range moves as one body, and the archive's own models are not level
with one another.** The sheets of a range join along whole flanks: each
pair shares 5 to 15 corners from the foot to the summit
(`sheet_floats::how_the_floating_sheets_touch`). Range G's `GB` and `GC`
are modelled 15 cm over `GD`, which they join, and range J's `JA` and `JC`
2 cm over `JB`. So:

- on med1scn1 and myb1scn1 `GD` comes down to the floor and `GB` and `GC`
  with it, to **16 cm** over it (from 43);
- on dom1scn1 `GD` lies on the floor as authored, so the three are a group
  that reaches the floor and none of them moves: `GB` and `GC` stay **15 cm**
  up;
- `JA` and `JC` end 3 cm up wherever range J is set down.

Moving each sheet to the floor on its own would tear a slit up the join.
The packages made anew are one mesh a range and have no such step, so this
is Classic's and an unremade scene's.

## Off by default in the assembly, on in a flight

`AssembleOptions::sheet_floats` is `Authored` by default, as `turned_boxes`
is `World`: the soak, the harnesses and every recording made before `RULE`
108 keep the world they were measured in. A flight's rules choose
(`mercs_session::world_repair::options`): `SetDown` in both presets'
columns, the archive's placing for an older recording and under the lever.
A net game's server and clients take it from the match's rules alike.

The fight suites of the archive fly the simulation's defaults, so their
passing says nothing of a fight on a mountain that moved.

## Checks

On `fleet/fixes-28` (2026-11-23; the commands are in the session's log,
`<lane-notes>\fixes-28.md`):

- **The census under the rule**, against the archive: 98 sheets set down in
  16 scenes, nothing new over the floor, nothing moved up, every sheet drawn
  and stood on at one height (`sheet_floats::`, three ignored tests).
- **sur1scn1** (Enhanced, its remade hills): 10 placements pair and 255,147
  triangles collide under the rule as under `MERCS_SHEET_FLOATS=authored`;
  six sheets set down 27 cm; the self-test passes either way.
- **myb1scn1 under Classic**: sixteen set down by 25 to 42 cm, the self-test
  passes.
- **The mountains made anew** on myb1scn1, med1scn1, dom1scn1, rog1scn1 and
  out1scn1: the seat lifts a package back where the rule lowered its
  original (to +0.42 m), every wall stays under the floor, and the stand and
  climb probes pass on all five.
- **The fleet's checks** on `90f4e894`: clippy and fmt clean, 5,173 tests
  passed and none failed, 11 of 11 replays, the soak's fingerprint unchanged
  (it flies the assembly's default, the archive's placing).
- **The archive suites, in full**: the CPU half 582 passed and 1 failed, a
  network timing test of `mercs-server`
  (`four_pilots_fly_through_a_150_ms_lossy_loopback`) run while the machine
  was loaded by other work; alone on the quiet machine the loopback tests
  pass, 11 of 11. The GPU half 283 passed, none failed.
- **Not checked**: a fight on a mountain that moved; a flight.
