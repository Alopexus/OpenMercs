# ADR 0152: Smoke rises from the craters and the building holes

- Status: **Built**, 2026-11-05, by the fleet's `crater-smoke` lane (round
  six). Enhanced only, drawing only: no `RULE` version, nothing the
  simulation reads, no wire change.
- Related: [ADR 0125](0125-heavy-hits-press-craters-into-the-drawn-ground.md)
  (the craters and the building holes the columns rise from),
  [ADR 0122](0122-the-pieces-fires-go-out-and-the-skate-sparks.md) (round five's
  Mech smoulder, whose puffs these copy),
  [ADR 0145](0145-the-plume-pass-is-its-pixels.md) (the plume pass and the
  particles' resolution setting the columns go through), the memory notes
  `puffs-lead-the-plume-pass`, `shader-hash-integer` and
  `time-gpu-work-by-the-gpus-timers`.

## Context

The owner, 2026-11-05: "add a small column of rising smoke particle
effects to most craters left by impacts on ground surfaces or the sides
of buildings (in the case of buildings, smoke emanates from the hole of
the building and then rises up). These effects can last for up to a
minute after the crater/hole is made, randomly ending between 30 and 60
seconds after it is made."

He accepted this shape: a thin grey column, puffs like round five's Mech
smoulder, rising from the crater's bowl about 10 to 15 m before it thins
away; from a building's hole the puffs drift about a metre out along the
face's outward normal, then rise; every crater but the smallest class's
gets one, and every building hole; each column's end drawn at random
between 30 and 60 s after its crater or hole was made, thinning over its
last few seconds, not cut; at most about 32 at once, the oldest ending
first.

## Decision

**`crates/mercs-client/src/debris/columns.rs`**, drawn from
`Debris::observe` and `Debris::plumes`, Enhanced only (the debris's own
switch), `MERCS_CRATER_SMOKE=off` the control (said once on the console
with the column's settings).

- **What smokes.** Every crater but an LRM's (`columns::smokes`: the
  smallest class, ADR 0125's 1.2 m bowl) and every building hole, the
  moment the craters' and the holes' lists take them: `Craters` and
  `Holes` now keep the ones added since `take_fresh` last asked, and a
  `Crater` carries its hit's `class`. The craters' stress
  (`MERCS_CRATERS_STRESS`) smokes like any other. A new column within
  **2 m** (`NEAR`) of one still smoking is not made: a salvo's rounds on
  one spot rise as one column (the cost run's fight made 11 columns
  before it, 4 after).
- **The column.** A grey puff (the strike puff's grey, `PUFF_GREY`, as
  round five's Mech smoulder) left every **0.4 s** (`STEP`) at the bowl,
  covering **0.9** (`COVER`) at its thickest, each living **8 s**
  (`LIFE`): it gathers its rise of **1.5 m/s** (`RISE`) over its first
  0.6 s (`GATHER`), swells from 0.9 m across to 3.5 times that, and thins
  as `(1 - share)^1.5`, so the column stands about **11 m** and thins
  away over its top 3 m (12 to 13 m to the top of its last puffs). It
  wanders up to 0.6 m aside towards its top, turning with each puff's age
  and, slowly, with the moment it was left, so it sways rather than
  standing as one curve, and leans up to 3.2 m down the props' wind
  (`Debris::wind`, set from the client's `plumes.wind` each step beside
  the laser colours).
- **Out of a hole** the same puff starts at the hole on the face and
  drifts **1 m** (`OUT`) out along the face's outward normal (the hole's,
  turned to the shot's side) over the same 0.6 s it gathers its rise, then
  rises up the face. A building blown up takes its holes' columns with it,
  as it takes the holes.
- **Its end.** Each column's end falls **30 to 60 s** after it was made,
  `30 + 30 * h` with `h` the `lowbias32` hash of its crater's or hole's
  own seed (ADR 0125's seed: the tick, the impact's entry and its place in
  the step's list), never the simulation's random stream: nothing is drawn
  from the stream the AI shares, so the replays cannot move, and each
  client in a net game draws its own end from its own craters. The puffs
  left over its last **6 s** (`FADE`) thin to nothing, and the last of them
  rise away over the 8 s after: thinned, not cut.
- **At most 32** (`MOST`) smoking at once: a new one past them ends the
  oldest at once, its puffs thinning away over **2 s** (`CUT`); past 64 held
  (a stress's burst) the oldest is let go outright.
- **Nothing stepped.** A column is its place, its way out of a hole, its
  birth, its end and its seed; its puffs at a moment are worked out from
  them (`Column::puffs`), about 20 a column, 640 at the cap. Each is a
  one-billboard `PlumeKind::Puff` pushed among the debris's marks, the
  plume pass's leading run (memory `puffs-lead-the-plume-pass`: after a
  full plume a puff costs the vertex stage 48 times), and goes through the
  particles' resolution setting (ADR 0145) with the rest of the pass.

### The levers

| Lever | What |
| --- | --- |
| `MERCS_CRATER_SMOKE=off` | No columns (the control). |
| `MERCS_CRATER_SMOKE_STEP=<s>` | A puff every so many seconds (0.4). |
| `MERCS_CRATER_SMOKE_COVER=<share>` | Each puff's cover at its thickest (0.9, at most 1). |
| `MERCS_CRATER_SMOKE_ENDS=<s>` | Every column ends that long after it was made (the stills' instrument). |
| `MERCS_CRATER_SMOKE_AGED=<s>` | Every column made as though that long before (a cost run's columns grown at once). |
| `MERCS_CRATER_SMOKE_STRESS=<n>` | n columns at the first step on the ground ahead of the player, eight a row across 50 degrees from 20 m out, rows 10 m apart, no crater under them (the columns' cost alone). |
| `MERCS_CRATER_SMOKE_TRACE=1` | A line for every column made: its place, its hole's piece, its tick and its end. |

## How many puffs a column needs (measured first)

One AC/20 crater's column from the Catapult's cockpit (the debris
review, `bet1scn1`), 15 s after the shot, a puff every 0.1, 0.2, 0.4 and
0.8 s at cover 0.5 (`<lane-scratch>\crater-smoke\sheets\steps-15s.png`,
`steps-25m-crop.png`): every 0.1 s a dense dark column, every 0.2 s a
thin one that reads at 25 m and barely at 60 m, every 0.4 s a ghost, every
0.8 s nothing. What reads is the puffs' density times their cover, and
the cost is the puffs (the fragments of overlapping billboards): the same
column at fewer, thicker puffs costs less. Every 0.2 s at 0.5, every 0.3 s
at 0.7 and every 0.4 s at 0.9 (`sheets\density-15s.png`,
`density-25m-12s-crop.png`, 1:1) are one look to the eye at 25 m, the
thicker two a little plainer at 60 m; every 0.4 s at 0.9 was taken.

## Cost

**The GTX 960** (the R2, over SSH, `time960-crater-smoke.ps1` in
`C:\OpenMercs\package`, results
`results-fleet-crater-smoke-881d9613\20261105-020442` and
`results-fleet-crater-smoke-5695d8a2\20261105-022448`; the builds
`881d9613` (the levers) and `5695d8a2` (the default), the debris
review's cost run on `bet1scn1` with its volleys of real rounds (`MERCS_DEBRIS_REVIEW_COST=1`, `_COST_FIRE=1`), 1920x1080,
the GPU's own timers, each case on, off, off, on with `MERCS_CRATER_SMOKE=off`
as off; the particles at Full, `MERCS_PLUMES_HALF=off`, unless named):

| Case | Plume pass, mean ms | On less off |
| --- | --- | --- |
| 32 grown columns, a puff every 0.2 s at 0.5 | 14.513 12.931 12.945 14.527 | +1.58 |
| 32 grown columns, every 0.3 s at 0.7 | 14.030 12.971 12.974 14.047 | +1.07 |
| **32 grown columns, every 0.4 s at 0.9 (the default)** | 13.793 12.975 12.976 13.792 | **+0.82** |
| The same with the built default (`5695d8a2`, run again) | 13.739 12.948 12.960 13.777 | **+0.80** |
| 32 grown columns, 0.2 s at 0.5, the particles at Dynamic | 14.551 12.980 12.986 14.560 | +1.57 |
| The fight's own craters' columns, none stamped | 13.006 12.987 12.987 13.005 | +0.02 |
| The same with the built default (`5695d8a2`) | 12.986 12.968 12.978 12.985 | +0.01 |

The 32 columns are `MERCS_CRATER_SMOKE_STRESS=32` with
`MERCS_CRATER_SMOKE_AGED=20`: the cap, every one grown to its full height,
all of them 20 to 50 m ahead in the view, over a fight whose own plumes
already cost 13 ms of a 42 ms frame: the worst a fight can hold. No other
timed pass moved by more than 0.02 ms past the first run's warm-up. The fight's own columns cost
nothing measurable: its craters are a handful (four places, after the
2 m rule) and none older than six seconds when the run ends. Under
Dynamic the pass did not go to half: the per-pass timers the measurement
needs refuse the half path (ADR 0145), so Dynamic's saving is not in this
table; on the owner's flight it halves the pass, columns with it, while the
frame is over its budget.

**This PC's 3090** (`<lane-scratch>\crater-smoke\cost2`, `cost3`,
the same run at 1920x1080, `cost.sh`): the plume pass's "off" runs
wandered from 1.66 to 3.49 ms between cases an hour apart (the frame is the
CPU's here, memory `time-gpu-work-by-the-gpus-timers`), so only the
pairs within a case say anything: 32 grown columns at 0.2 s and 0.5 cost
about 0.3 to 0.4 ms (2.975 2.676 2.621 3.048; 2.981 2.709 2.717 3.057),
at 0.4 s and 0.5 about 0.15 (1.837 1.659 1.705 1.812), the fight's own columns
nothing that rises over the spread.

The cap's worst case, 0.8 ms of a 42 ms frame on the 960, is the price
taken; `MERCS_CRATER_SMOKE=off` is the remedy, and `MERCS_CRATER_SMOKE_STEP`
with `_COVER` thin it further (fewer puffs, each thicker) should the owner
want it cheaper still.

## Evidence

Release client `5695d8a2`, this PC, the flight's environment (the
launcher's dry run: Enhanced, `bet1scn1`, the Catapult, the original
world with the remade textures), 1920x1080, from the cockpit, the debris
review (`--probe debris-review bet1scn1`, one AC/20 round,
`MERCS_DEBRIS_REVIEW_WEAPON=AC20`), each column ending 30 s after it was
made (`MERCS_CRATER_SMOKE_ENDS=30`), frames 1, 3, 8, 18, 27, 31 and 34 s
after the shot: on the grass 25 and 60 m ahead, and into scenery 155's
façade at 25 and 60 m (`MERCS_DEBRIS_REVIEW_TARGET=wall`,
`_SCENERY=155`). Stills under `<lane-scratch>\crater-smoke\stills2\`,
sheets `sheets\final-ground-25.png`, `final-ground-60.png`,
`final-wall-25.png`, `final-wall-60.png`; the control twice with
`MERCS_CRATER_SMOKE=off` (`stills2-off`, `stills2-off2`, 0 pixels between
them). Pixels whose largest channel differs from the control by more
than 8:

| Frame | Ground 25 m | Ground 60 m | Wall 25 m | Wall 60 m |
| --- | --- | --- | --- | --- |
| 1 s (the blast) | 0 | 0 | 310 | 123 |
| 3 s (rising through the blast's smoke) | 6,333 | 602 | 12,078 | 124 |
| 8 s (grown) | 26,731 | 3,887 | 27,832 | 292 |
| 18 s (the middle) | 30,357 | 4,115 | 22,975 | 395 |
| 27 s (thinning, 3 s before its end) | 27,567 | 3,849 | 17,431 | 294 |
| 31 s (its last puffs rising away) | 15,462 | 2,460 | 4,642 | 1 |
| 34 s (gone but the top) | 3 | 61 | 0 | 0 |

On the grass a thin dark-grey column rises from the bowl past the
horizon line and sways; at 31 s its foot has cleared the bowl and its
upper half rises away; by 34 s it is gone. From the hole at 25 m the
puffs come out a metre from the façade and rise up it. **At 60 m the
hole's column hardly reads** on scenery 155's façade, which stands in the
scene light's shade (dark brick): 395 pixels at its middle. A hole on a
lit face would carry it further (not shown: the review's reach has no lit
face on `bet1scn1`).

A dark blot hangs some 6 m up beside the column in every frame from 3 s,
with the smoke off as on (`sheets\blob-check.png`): something of the
blast's own, not the columns'; not chased here.

The single player: `lane-sp-check.sh sp1` at `5695d8a2`, 11 of 11
replays matched and the soak's fingerprint unchanged (the columns read the
craters and holes `Debris::observe` already makes, from `Client::step`,
and write nothing back; their end comes from each crater's own seed, never
the simulation's random stream).

Checks: `debris::columns` tests (every class but an LRM's smokes; each end
between 30 and 60 s, spread across them and the same for the same seed; a
column's height, its thinning at its end and its last puffs rising away; a
hole's puffs out along the normal and then up; the cap and the cut; the 2 m
rule; a piece blown up taking its columns; the aged lever).

## Consequences

- The craters and holes now smoke for half a minute to a minute in
  Enhanced; Classic is untouched (the debris is Enhanced's).
- `Crater` gains `class`; `Craters` and `Holes` gain `take_fresh`;
  `Debris` gains `wind` (set each step by the client) and the columns.
- Not done: the columns do not light up at night or take the scene's
  fog beyond what the plume pass gives every puff; a column does not
  follow a hole's face as it is blown away (the column goes with the
  building).
