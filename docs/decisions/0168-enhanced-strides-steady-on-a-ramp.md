# ADR 0168: Enhanced strides steady on a ramp

- Status: **Built**, 2026-11-06, unflown; no `RULE` (drawn only: the
  simulation's movement on a slope is as it was). **An Enhanced
  departure** in the planted walk of [ADR 0109](0109-enhanced-plants-a-mechs-feet.md);
  Classic draws the original's animations and never reads it.
- The owner's ask (round nine): "Ramps up and down: Currently mechs take
  lots of small steps that looks a bit off, might see if we can get mechs
  to lower themselves a bit and take longer more steady strides instead to
  maintain a more sensible cadence." **He judges the look**; the defaults
  below are the lane's recommendation until his numbers replace them.

## Context

**Why the steps were short and many** (measured in the IK lab under the
simulation's own drive, `tools/ik-lab/ramps.mjs`): the simulation keeps a
Mech's horizontal speed on a slope (the Commando's 1,783 u/s on the flat,
20 degrees up and 20 down alike; see *The original's slope term* below).
The planted walk shortened
the stride by the slope, over `1 + slope_step * tan(slope)` (1.5) and, going
down, over `1 + descent_shift * tan` (0.5) again, at that unchanged speed;
its cadence is the speed over the stride. So a ramp walked at 0.79, 0.65
and 0.54 of flat's stride going up 10, 20 and 30 degrees (0.73, 0.55 and
0.42 going down), at 1.3 to 2.6 times flat's steps a second. No clamp,
re-plant or reach limit added steps: the cadence times the stride was the
speed in every case.

**Why the stride was short**: with the stance under the hips, a slope's
downhill end runs out of reach first. Given flat's stride 30 degrees up,
the Commando's planted foot was carried back and down the slope until its
leg stood straight (reach 0.99), and the body sank 445 to 243 every step to
keep it (planted feet slid 19). The leg's reach is a sphere about the hip,
and the slope's plane cuts it in a circle centred where the hip's
perpendicular meets the plane, uphill of the hip; under the hip the stance
used the short side of it.

**The original's slope term** (read for this ADR in both builds, Python
and capstone; nothing committed; a finding, the simulation unchanged).
`mech-movement.md:751` records the 16-bit physical update's term
(`0x1003974B`-`0x100397FE`): on the ground, over a face whose normal has a
horizontal part, `s = heading_z * normal_z + normal_x` (the x part without
its heading factor, so on a slope falling along world x it acts the same
whichever way the Mech faces), and where `|s|` passes `[0x10099FEC]` (0.125
compiled, `sin` 7.2 degrees; `PLNT +0x34` replaces it only where positive,
one planet's 0.1) the forward speed's current takes `gravity * s / n`, `n`
the frame's whole ticks. Uphill it subtracts. The ramp helper pulls the
current back toward the commanded speed by `n / 90.5` a frame, so a steady
walk settles `gravity * s * (90.5 - n) / n^2` units a tick off it: going up
20 degrees, the Catapult's 594 u/s at half throttle lost 3.0% at three
ticks a frame, 6.9% at two, 27.8% at one (the same added going down;
arithmetic from the read, the face normal taken as unit length and the
ramp's 90.5 ticks from reference run 0005). **The
8-bit build's term** (`0x10029CA0`-`0x10029D15`, the full dot product,
the same 0.125) multiplies by the tick count as a 16.16 fixed-point value,
so it rounds to zero below 34 to 98 ticks a frame: none at any playable
rate. The simulation carries neither (no slope term in `mercs_sim`'s
drive; ADR 0048's relief notes the same). So the speed the walk is given
on a slope is the flat one, as the 8-bit build's and within a few per cent
of the 16-bit build's at its frame rates; this ADR changes only how it is
drawn.

## Decision

On a ramp, walking, the planted walk (`mercs_assets::gait::walk`):

1. **gives the stride back** toward flat's at the same speed, so the
   cadence comes back with it (`ramp_stride`, the share of the way from the
   slope's short stride to flat's);
2. **moves the stance uphill** toward the point on the slope nearest the
   hips, the hips' height over the ankles at rest times the slope's sine
   and cosine (`ramp_shift`), so a flat walk's stance keeps its reach at
   both ends, tilted onto the slope; going down, at half that
   (`ramp_shift_down` 0.5), since uphill is then behind the hip, where the
   walk's stance already sits, and the trailing leg swung up toward level
   (see *Measured*);
3. **stands the body over the ground under it as on the level**
   (`ramp_level`): the slope's own plane through the origin is taken out of
   each foot's ground before the body stands over its lower foot and a
   share toward the higher, so it reads only what departs from the plane.
   Read over its feet, a swinging foot's ground is its landing's, always
   ahead, and the body stood lower going down and higher going up (the
   Catapult's pelvis 620 and 786 against flat's 730, 30 degrees);
4. **lowers the body** by a share of the leg (`ramp_crouch`), up or down.

Each grows by the slope's steepness either way from `ramp_from` to its
full at `ramp_full` (a smoothstep of the stride's eased slope, so it comes
and goes with the lean), faded by the walk's motion and the stance's
middle as a stop fades them (a Mech standing on a slope stands as before).
**A ramp is a steady slope**: where the ground under the body and halfway
either side departs from the chord between the ground a leg's length ahead
and behind by `RAMP_BEND` (0.12) of the leg (a crest, a trough, a
staircase's risers, a ledge), the ramp is let go, eased as the slope is,
and the walk keeps the slope's short step there. Over the bench's hill's
crest a flat stride landed past a long-striding leg (the Thug's: the body
dropped 340 to reach it, the leg behind folded through its least and
buried its foot 131).

The defaults (the lane's): `ramp_stride` 1, `ramp_shift` 1, `ramp_level`
1, `ramp_crouch` 0.06, `ramp_from` 4, `ramp_full` 14 degrees,
`ramp_shift_down` 0.5. Each is a lab
slider (the *ramps* folder) and a client lever (`MERCS_MECH_GAIT_RAMP_*`,
`mech_gait::TUNING_LEVERS`); `ramp_stride`, `ramp_shift`, `ramp_level` and
`ramp_crouch` all 0 is the walk before, to the bit (`ramps.mjs` and
`check.mjs` reproduce the base module's output exactly).

## Measured

**The game's ramps** (`mech_gait::ramps::what_the_game_s_ramps_are`,
`--ignored`, the archive: the ground the simulation supports, the relief
included, about the player's start in all 108 scenes, out along 72 rays to
4 km a metre at a time; a ramp is a run rising or falling one way at 8 to
40 degrees over 4 m for 15 m or more; its bend is the guard's measure for a
6 m leg). 32,556 ramps, 1,496 km of them:

| mean slope | ramps | length median (90th) | metres bent past 0.03 / 0.06 / 0.12 |
| --- | ---: | --- | --- |
| 8-12 deg | 17,247 | 27 m (65) | 6.0 / 1.6 / 0.6% |
| 12-16 | 8,418 | 33 m (91) | 27.3 / 11.2 / 3.8% |
| 16-20 | 2,447 | 39 m (119) | 30.0 / 19.7 / 9.9% |
| 20-25 | 1,843 | 45 m (147) | 28.7 / 22.7 / 14.0% |
| 25-30 | 1,361 | 43 m (132) | 27.7 / 22.8 / 16.0% |
| 30-40 | 1,240 | 50 m (117) | 20.3 / 17.2 / 13.3% |

The bends fall in two groups. Most of a ramp's metres are straight (under
0.03: 94% of the gentle ramps' metres, 70 to 80% of the steeper ones'),
the long ones above all (iva1scn1's 734 m at 20.1 degrees, mou1scn1's
965 m at 23.4, gra4scn1's 768 m at 14.4: bends 0.002 to 0.010); and where
the relief bends it bends hard (crests, troughs and cliffs' flanks: each
ramp's most-bent metre at a median 0.12 to 0.46). **`RAMP_BEND` stays
0.12**: the straight metres keep at least nine tenths of the gain (a bend
of 0.03 is a quarter of the guard), and the guard lets go where the
ground really bends, on 0.6 to 16% of the metres by slope, where a flat
stride over a crest is what the bench's hill showed failing. Lowered to
0.05 to drop the bench's steps (their 80-unit risers bend 0.05 of the
Catapult's 815 leg), a 0.03 metre would keep a third of the gain and the
median 12 to 16 degree ramp (a mean bend of 0.039) under a tenth.

**No staircases to exclude.** The bench's steps still kick harder with the
ramp on (a 14 degree chord of 80-unit risers, a bend of only 0.05), so the
census looked for stepped ground too: a ramp's chord a 6 m leg either side
with two distinct risers or more inside it (a metre rising 0.3 m and 2.5
times the chord's), as a staircase has. On five of the scenes with the
most of it (bet5scn1, rec1scn1, tra4scn1, iva1scn1; none on mis9scn4) it
finds 29 to 262 m a scene against about 24 km of ramps a scene, and the
first in each, profiled every half metre, is a crease, not a stair: a
faceted slope's alternate flanks, a trough, a 45 degree slope's foot on
the flat, a 30 degree ridge, each bending 0.09 to 0.51 of the leg, where
the guard already lets go. The relief is built so (ADR 0048: smooth
features, and a cliff is one quintic riser of 15 m, past every chassis's
step). So the walk keeps no riser detector: the bench's steps are the
lab's case alone, and their residual kicks stay there.

**The walk on the game's ramp** (`mech_gait::ramps::what_the_walk_does_on_a_ramp`,
`--ignored`, the client's own step and planted walk under Enhanced, the
remade models: iva1scn1's 734 m ramp at 20.1 degrees, steepest 21.9, bend
0.002; the player set 15 m before its foot facing up, or past its top
facing down, and walked 40 s; plants on the ramp past 8 degrees; before =
the four effects at 0; after = the defaults above, `ramp_shift_down` 0.5,
with the walk at the whole shift going down in brackets):

| | stride on the ramp | a foot's plants every | pelvis, a share of the leg | clamped |
| --- | --- | --- | --- | --- |
| Catapult, half throttle, up | 722 to 1,126 | 0.97 to 1.50 s | 0.90 to 0.79 | 0 to 0% |
| Catapult, half throttle, down | 641 to 1,112 (1,108) | 0.86 to 1.50 s | 0.77 to 0.79 (0.80) | 0 to 0% |
| Catapult, full, up | 1,478 to 2,289 | 0.99 to 1.53 s | 0.83 to 0.77 | 0.2 to 2.3% |
| Catapult, full, down | 1,271 to 2,276 (2,272) | 0.85 to 1.53 s | 0.73 to 0.77 | 8.6 to 2.7% (2.4) |
| Commando, half throttle, up | 522 to 815 | 0.47 to 0.73 s | 0.86 to 0.94 | 20.4 to 17.9% |
| Commando, half throttle, down | 458 to 811 (810) | 0.41 to 0.73 s | 0.99 to 0.97 (0.89) | 0.1 to 6.3% (18.8) |
| Commando, full, up | 1,135 to 1,745 | 0.51 to 0.78 s | 0.94 to 0.99 | 24.9 to 22.7% |
| Commando, full, down | 962 to 1,741 (1,739) | 0.43 to 0.78 s | 1.03 to 0.93 (0.85) | 1.3 to 8.1% (15.1) |

Up and down alike now, at the flat walk's stride and pace (the lab's flat:
the Catapult 1,141 at half throttle, the Commando about 720 every 0.75 s).
The body stands about a tenth of the leg below its flat walk (the lab's
flat 0.90 and 1.04 of the leg); against before it is lower except the
Commando going up, which before sank to reach its short, clamped steps.
Going down at the whole shift the Commando's feet reached their limit on
15 to 19% of the frames; at half, 6 to 8% (before, nearly none; its own
level ground in this walk at full throttle 18%, its flat walk in the lab 12
to 13%), and its body stands nearly as high as before. Going up, nothing
moved. The contact sheets of these walks, from beside the Mech, are the
lane's (`ramp-walk-sheet.png` at the whole shift, `ramp-walk-sheet-2.png`
at half going down; not committed): at half, one frame in twelve of the
Commando's descent still shows its trailing foot tipped up behind it (the
leg lying past 60 degrees on 14% of the lab's frames, against 27), the
Catapult's legs stand under its body going down. A second ramp, mou1scn1's 965 m at
23.4 degrees, was no use: walked up, before and after were the same (the
ramp's share 0 throughout), and walked down from 15 m past its top the
Mech left the ground (not followed).

**The Kit Fox's knee flipped once** (`corpus_planted_walk::every_chassis_walks_planted`,
the archive, release: 378 cases, 1 failing with the ramp on, the Kit Fox's
run on the bench's hill, `flipped` 1, all else within its bounds; all 378
with the four effects at 0). One effect at a time (the native test and the
lab alike): `ramp_stride` alone flips it; the shift, level and crouch alone
do not. Traced (the lab's `check.mjs` drive, the knee's offset per frame):
at frame 455 the planted right knee stands 0.36 of the leg ahead of the line
from the hip to the foot for one frame, and behind it (-0.38, -0.35) either
side. The cause is older than the ramp: the Kit Fox has no hips part, so
its legs are solved in the thigh's own frame, which the seed swings with
the cycle, and the two-bone solve puts the knee on its side along that
frame's forward. Running, that forward turns to within 2 to 7 degrees of
the line from the hip to the foot on every step (the side there is a coin's
toss); the ramp's longer stride carried the line across it by a degree for
that frame. **The knee's side is now checked against the body's forward**
(the model's `+Z` laid into the bend plane, as the seed's knee side is read)
for a chassis without a hips part, and mirrored back across the line from
the hip to the joint below where it stands the wrong way; where it already
holds nothing moves (the native corpus moved only that case, 378 of 378;
`check.mjs`, `stress.mjs` and `jets.mjs` printed the same rows).

**The Commando going down** (the contact sheet's after-down row: its foot
pitches up sharply in two frames, 0.7 s apart, one per foot). In the lab
(the ramps' plane, the simulation's drive, the remade Commando at half
throttle) the descent's clamped frames and those frames are the same thing:
the trailing foot lifting. Going down, uphill is behind the hip, where the
walk's stance already sits (its loops' middle 80 behind the hip on the
level, its lift-off 210 behind). Moved the whole way uphill, the stance
lifted its trailing foot from 325 behind and 230 below the hip, and as the
body went on and down while the foot rose, the leg swung up to 75 degrees
from the vertical at its reach (46 on the level) before coming forward, its
foot tipped with it. The shift is the cause (at 0 the leg reaches 56
degrees and nothing clamps; the crouch and the level alone at 0 clamp
more, 16.6 and 15.6%), and going down the legs do not need it: the
downhill foot lands ahead and below, in reach. Going up they do (without
the shift the Commando clamps 23%). **Going down the shift is halved**
(`ramp_shift_down` 0.5):

| lab, 22 degrees down | clamped (was) | trailing leg at most (was) | past 60 degrees (was) |
| --- | --- | --- | --- |
| Commando (remade), half throttle | 0% (12.3) | 67 deg (75) | 14% (27) |
| Commando (remade), full | 0% (4.4) | 69 (71) | 32% (38) |
| Commando (archive), half | 0% (6.0) | 65 (73) | 12% (25) |
| Commando (archive), full | 8.9% (6.7; flat 8.3) | 59 (65) | 0% (34) |
| Catapult (remade), half / full | 0 / 0% | 29 / 67 (41 / 69) | 0 / 9% (0 / 15) |
| Timber Wolf, half / full | 0.1 / 0% | 44 / 75 (54 / 75) | 0 / 23% (0 / 28) |

The flat walk's trailing leg reaches 46 degrees (the remade Commando, half
throttle); a quarter of the shift would bring the Commando to 62 and the
heavies' clamps up (the Catapult 1%, the Timber Wolf 2.4% at half
throttle), and none of it to 56 at the cost of 5% clamped on both
heavies (their bodies dropping 40 to reach). The
"flat walk's 11 to 12%" set against the descent above was the lab's; the
client's own level ground (the iva1scn1 walk's frames under 3 degrees past
its first 3 s, at the ramp's ends, full throttle only) clamps 18.0 to 18.2%,
so going down at full throttle (15.1%) the Commando was already under its
own flat share.

## Consequences

- Flat ground, the stop, start and turn in place, the skate, leap,
  topple, landing, the planted lay and the toes: unchanged on flat ground
  (the lab's stress runs, flat and turning, identical; `jets.mjs`'s flat
  sections identical, archive and remade; `check.mjs`'s 192 flat rows
  identical).
- The simulation is untouched: no `RULE`, the replays and the soak as they
  were.
- On curved ground the guard keeps the old step, so the bench's hill and
  ramp (short, kinked or curved everywhere) walk much as before; the gain
  is on the steady slopes.
- A chassis without a hips part (the Kit Fox's kind) has its solved knee
  checked against the body's forward on every frame, flat ground included;
  where the solve already had it on its side, which is every frame the
  corpus and the lab's scripts drive but the one, nothing moves.
- Going down, the trailing leg still lies past 60 degrees from the vertical
  on part of its swing (14% of the remade Commando's frames at half
  throttle, 22 degrees), its foot tipped with it, since the swinging foot
  takes the leg's turn from the seed's as it lifts. Holding it nearer the
  ground there would touch every walk's swing, not the ramp's; left for the
  owner's eye.
