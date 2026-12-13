# ADR 0210: A shot in a relief basin meets the relief, Enhanced

- Status: **Built**, 2026-11-15 (round twenty-five). **Unflown.** `RULE`
  104, Enhanced only; Classic keeps the original's plane.
- The owner's words (2026-11-15, to the LRM reports' Q1, his wol1scn1
  flights' "LRMs detonating at the tubes"): "Enhanced only, RULE 104".

## In short

**Under Enhanced, a shot under the floor plane with no surface within the
support's band takes the relief's own height under it, not the plane.** A
Mech standing in a relief basin more than 10 m deep fires from tubes under
`y = 0` and more than 10 m over the ground; both builds' ground test then
finds nothing in band, answers the plane, and the shot strikes it a tick
or a few after launch, a metre or two over the pods. With the rule it
flies on, as over any other ground. Where a surface lies within 10 m of
the shot, nothing changes; Classic has no relief, so nothing changes
there; every recording made before `RULE` 104 and `MERCS_SHOT_GROUND=plane`
keep the plane.

## What the original does

Both builds' projectile update tests a shot whose new height is under the
test height (`GROUND_TEST_BELOW`, `y = 0`; 16-bit `0x100116F5`) against the
support query under it (`0x100186B1`), and one more than
`GROUND_PENETRATION_UNITS` (25) below the answer has struck the ground: the
death routine is called with its spawn flag set, and the terminal effect
goes up at the ground. The support query is banded: the highest candidate
under the point within `SUPPORT_BAND` (1000 units, 10 m) of the shot's
height and, with none, the compiled floor plane, `GROUND_PLANE` (`0.0`)
(`mercs_sim::support`). In the original the floor is that plane, so a shot
under it is under the ground.

## Why it fails under the relief

Enhanced's relief (ADR 0048) is a support candidate under every point
(`SupportSurface::relief`), and it digs basins below the plane. The LRM
reports' Report 1 (`MERCS_MISSILE_TRACE=1` under `--replay-check`, commit
`5133fb80`) found every ground end in the owner's three wol1scn1 flights
to be this case:

- `fleet-e-wol1scn1-20261115-145037`, t9262 to t9533, his walk east
  through the basin at about (45600..47300, -24450..-23750): 29 of the
  burst's 30 LRMs ended at `y = 0`, 1 to 12 ticks after launch; his feet
  at `y` -1052 to -1136, the tubes about 9.7 m up at -90 to -236, the
  relief under the shots 1000 to 1235 units below them.
- `-145322`: one LRM of each three-missile ripple, in the step it
  launched. `-145828`: three medium laser bolts, his feet at -901 to -971.

## Decision

**Where no candidate lies within the band, the shot's ground test takes
the relief's height under it** (`mercs_sim::shot_ground`,
`SupportSurface::shot_ground_at`): the plane still where the relief's
cell is flat (every corner at 0, the original's own floor, so an authored
pit keeps its banded answer) and wherever no relief is laid (Classic,
always). With a candidate in band the answer is the banded query's, as
ever. A shot over a deep basin then flies on until the relief (or anything
else) is in band under it, or its tile's polygons stop it
(`MissionRuntime::scenery_polygons`), as over any other ground.

**The narrowest place.** Only the shot's ground test changes
(`ProjectilePool::update_led`), which is where every shot, the player's,
an AI's or another pilot's, meets the ground. The banded query's other
callers (a Mech's support, the jump landing, a thrown part's and a
splash's ground, the contact-as-ground test, the spawn checks) ask from
something standing on the ground or falling onto it, which enters the band
before it reaches the ground; whether a Mech jumping more than 10 m over a
basin floor meets the plane is not measured here (Report 1's open item).

**Why the relief and not the highest surface under the shot**
(`height_below`): the relief is what dug below the plane; anything else
out of band (a structure's top, an authored sheet) is the original's
geometry and keeps the original's answer.

**Plumbing**, after RULE 102's field and RULE 101's runtime hand-off:
`Rules::shot_ground` (`ShotGround::{Plane, Relief}`), Plane in Classic's
column and Relief in Enhanced's; one byte at version 104 after 102's (103
appended none), 0 the plane and 1 the relief: a career saved before it
takes its column's and keeps its preset, a recording before it replays the
plane (`decode_ruleset`). `FlightRules::shot_ground` onto
`MissionRuntime::shot_ground` in the session's configure (its line "shot
ground: ..."), handed to the pool before each update
(`ProjectilePool::shot_ground`); both default to the plane, so the soak
and every harness fly the original's. `MERCS_SHOT_GROUND=plane|original|classic|off`
or `relief|on`; the shell's overrides, preset_restart's votes and restart,
the review launcher's Classic block. No options row (no collision rule has
one). The net game carries the byte in the welcome's ruleset, so the
protocol stays 24.

## Before and after

The missile clip self-test (`MERCS_SELFTEST_MISSILE_CLIP=open`, the
Catapult's own LRM 15, `MERCS_MISSILE_TRACE=1`, relief recipe 9 as his
flight), on wol1scn1, the rule's control `MERCS_SHOT_GROUND=plane`:

| Where | Before (the plane) | After (`RULE` 104) |
|---|---|---|
| His basin: (46100, -24240), feet at `y` -1079, the Kit Fox 160 m off at heading 108 | 15 of 15 LRMs struck the ground at `y = 0` 0 to 10 ticks after launch, within 9.2 m of it, the relief 1076 to 1181 units under them | 15 of 15 struck the Kit Fox, 151 to 152 ticks after launch, 150 m off |
| A shallow basin: (51520, -26420), feet at -849, the Kit Fox 120 m off at heading 180 | 15 of 15 struck it | the same, every line of the trace alike (the shots never went under the plane) |
| The same, an SRM 6 fired 12 degrees down into the basin floor | 6 of 6 ended on a relief tile | the same, every line alike |

The still (top two rows the chase view as the salvo leaves, bottom two the
side view as it arrives; before on the left):
`<lane-scratch>\rule104\stills\rule104-wol1-basin-before-after.png`.
No run met the ground test in band (a shot over the relief meets its
tile's polygons first), nor did any of his six flights; that case's
answer is unchanged by construction and held by
`shot_ground::tests::a_basin_within_the_band_is_unchanged`.

**A recording keeps its answer.** His flight
`fleet-e-wol1scn1-20261115-145037` replayed (`--replay-check`) under its
own ruleset and again with `MERCS_SHOT_GROUND=relief`: both said "shot
ground: Plane", matched all 140 checkpoints and ended the same 31 LRMs at
the plane. The 11 standard replays matched every checkpoint and the soak
kept `0x59a0704d2ca632d2` (`lane-sp-check`, `50d15705`).

## Not measured

- A Mech's own support on a jump more than 10 m over a basin floor (the
  same banded query, unchanged here).
- A thrown part or a splash over a basin (the same).
- Any cost: the relief is read only for a shot under the plane with
  nothing in band, one height from its tile (built on the spot if no
  query has reached it, `ReliefField::height_at`).
