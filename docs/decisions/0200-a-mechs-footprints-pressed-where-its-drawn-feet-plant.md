# ADR 0200: A Mech's footprints, pressed where its drawn feet plant

- Status: **Built**, 2026-11-13, the fleet's `footprints` lane (round
  twenty-two, item 13 of design plan); for the owner's flight
  (the look on each floor, how long a print lasts). **An Enhanced
  departure** in the presentation group of
  [ADR 0019](0019-the-ruleset-switch.md); Classic keeps the original's bare
  ground (the owner's answer, 2026-11-13, "Classic too?": Enhanced only).
  No `RULE` version: nothing here reaches the simulation, collision, the
  walk or the wire; each client presses its own from what it draws.
  **Amended** the same evening (the second build: cheaper, more of them,
  a little more subtle; *The second build* below), and on 2026-11-14 after
  his flight of checklist 22 (96 a Mech over 180 s, snow deeper, the
  scuff where a snow map's ground turns to ice; *Snow and ice* below),
  and on 2026-11-15 after checklist 23 (the oldest fade out over 10 s; a
  skate leaves scrape marks; *The oldest fade out, and scrapes* below),
  and on 2026-12-06 after his flight of the world remake uplift's
  checklist (the prints on the remade terrain sheets; *On the remade
  sheets* below).
- The owner (2026-11-13): "Mech footprint decals left on the ground,
  correct decal for the shape of the mech's foot."
- Related: [ADR 0125](0125-heavy-hits-press-craters-into-the-drawn-ground.md)
  (the craters, whose buffer, grid, bake and look the prints ride),
  design plan (the planted walk whose plants press them).

## Context

Under Enhanced every walking Mech (the player's, the AI's, another pilot's
in a net game) walks the planted gait (`mech_gait`, `RULE` 83's Planted):
each foot is set down at a foothold and held there through its stance, and
the walk raises a *plant* the frame it comes down (`GaitFrame::plants`, the
footstep's sound, the dust). The pose the client draws carries the foot to
that place; that is where the player sees it.

The craters (ADR 0125) already press shapes into the drawn ground without
touching it: a record in one storage buffer, found through a grid of 4 m
cells about the eye, drawn by the relief ground's fragment shader as a
height field (sunk by a parallax, lit by its slope, darkened by a cavity),
baked into an 80 m window about the eye so the near ground reads three
texels instead of walking the records. A print is the same kind of thing,
smaller and shaped.

## Decision

1. **A print where a drawn foot plants** (`footprints.rs`): in
   `Client::step_mech_gaits`, for each walker whose solve this frame raised
   a plant, the planted foot's place and heading are read from the pose the
   client draws: the sole's middle (below) carried by its part's pose
   matrix, turned by the Mech's heading onto its drawn origin, and the way
   its length points (the part's `+z` carried the same way). Not under
   water (`wading::depth`). The player's and every AI Mech's.
2. **The shape is the foot's** (`footprints::make_sole`): once per chassis
   and leg, every triangle of the leg's parts below the knee
   (`LegRig::below_knee`), at rest, clipped to 30 cm over the lowest of
   them (`BAND`: a slab's sole, a bird foot's toes, not the ankle above)
   and seen from below, drawn into a 64 x 64 coverage mask (4 x 4
   subsamples a texel) with 15% of the mask left about the sole. A Mech
   drawn remade takes its package's foot parts
   (`remake_mission::Mission::foot_triangles`), the rest the archive
   model's. The mask's part is the one holding most of the sole; its pose
   carries the print.
3. **Drawn as a crater is** (`hardware/craters.rs`, `craters.wgsl`): a
   print is a record in the craters' buffer, flagged in its depth's sign
   bit (a crater's depth is never below zero, so the craters' words are as
   they were), its mask's slot in its seed word's high half, its way along
   the ground as two signed 16-bit shares in the scorch's word, its radius
   its corners' reach. The masks lie past the most lists the craters write
   (`MASKS`, 24 slots of 1,028 words), as a profile: the sole's share of
   the print's depth, falling to 0 at its edge, and a ridge of pushed-up
   soil about it (up to 0.3 of the depth over 3 texels). The field adds
   `-depth x share` to the height, its slope to the bent light, and
   `shade x share` to the cavity; no bowl, rim, scorch or dirt. So the
   bake, the walk past it, the parallax and both of the relief ground's
   looks take a print as they take a crater. The buffer holds 768 records
   now: the craters' 512 as before, then up to 256 prints
   (`PRINTS_MOST`), the craters handed first.
4. **By the floor's class** (`footprints::look_of`, G1's
   `ground-classes.csv`): see *The look*.
5. **How long**: see *How long, and why*.
6. **Levers** (read at mission start): `MERCS_FOOTPRINTS=off` (the
   control); `MERCS_FOOTPRINTS_KEEP=<n>` (prints a Mech),
   `MERCS_FOOTPRINTS_FADE=<s>`, `MERCS_FOOTPRINTS_DEPTH` and
   `MERCS_FOOTPRINTS_SHADE` (scales); `MERCS_FOOTPRINTS_TRACE=1` (a line a
   print), `MERCS_FOOTPRINTS_STRESS=<n>` (n prints of the player's sole on
   a grid ahead of it at its first print: the cost run's instrument). The
   log's `footprints:` line says what is in force. **No Options row**: the
   craters have none to stand beside (`settings_rows.rs`).

## What Classic does

Nothing: `footprints::chosen` is false under Classic's look whatever the
lever says, no print is pressed and no mask made, and the craters' words
are those of before.

## The look (by stills)

| Floor class (G1) | Depth where whole | Darkening (cavity) | Bend |
| --- | --- | --- | --- |
| snow | 10 cm | 0.20 | 1.0 |
| sand | 8 cm | 0.20 | 1.8 |
| dirt (and a floor with no row) | 7 cm | 0.28 | 2.5 |
| grass | 5 cm | 0.30 | 2.0 |
| rock | 1.5 cm (a scuff) | 0.12 | 1.5 |
| flat (a paved floor) | none | | |

The sole's edge is a slope: the coverage softened by a binomial of five
texels (about 10 cm on a Catapult's sole, whose mask is 64 texels over
6.2 m), then a ridge of pushed-up soil up to 0.3 of the depth over three
texels about it. A hard edge drew as a staircase of the mask's texels.
Where prints overlap (the Atlas's soles, 5.7 m long, overlap at a walk)
the deepest press holds, not their sum, and a sole pressed over another
flattens the other's ridge.

On snow a first look (14 cm, a bend of 3) leant the walls far enough for
the steep ground's material and the snow's sheen, and the soles read as
metal (`<lane-scratch>\footprints\stills\s3\iva1scn1-catapult`); the
bend is held low on snow and sand since.

## How long, and why

The owner left it open ("a count per Mech, or a fade by time"). Chosen:
**both**, the newest **24 prints a Mech** (twelve strides) and each fading
to nothing over **90 s** in six steps of 15 s.

- At a walk (throttle 0.5) the remade Catapult planted a print about every
  0.95 s, a stride of about 11.5 m a foot, so 24 prints are a trail of
  about 140 m and 23 s: long enough to see from the chase camera and to
  read a Mech's path, short enough that ten walking Mechs (240 prints) fit
  the buffer's 256 beside its 512 craters.
- The fade is for a Mech that stops or dies: its last prints stay a minute
  and a half and go, rather than for the mission.
- Steps, not a smooth fade: the craters' bake redraws a record's reach
  each time its words change, and a print fading every frame would redraw
  every print every frame (past 32 places a pass the whole window, about
  4.2 ms on the GTX 960, ADR 0125's "Cost"). Six steps redraw each print
  six times in its life.
- `MERCS_FOOTPRINTS_KEEP` and `MERCS_FOOTPRINTS_FADE` change both for his
  flight.

## Where it does not reach

- **The world's faces** (an archive terrain sheet, the city's slab and
  roads, a structure's roof): they are handed the craters alone, or the
  craters and the prints and read none of the prints. **The remade terrain
  sheets** do, since 2026-12-06 (*On the remade sheets* below, behind
  `MERCS_FOOTPRINTS_SHEETS`); before, a Mech walking on a sheet pressed its
  print at the sheet's surface (the walk's ground is the sheet's
  collision) and only the relief ground drew it, under the sheet and
  hidden. A paved floor (class `flat`) presses none.
- **The relief ground reads every print whatever its height** (as
  before): a print on a sheet is drawn on the relief under the sheet too,
  hidden there, or seen where the relief shows below a sheet's open border
  within the print's reach.
- **The floor without the relief** (`MERCS_RELIEF=off`,
  `MERCS_RELIEF_GROUND=off`), the software renderer, the image look's
  `nearest` and `linear` variants: none, as for the craters.
- **Under water** (`wading::depth` at the print): none.
- **The shadow map** casts the ground unpressed.
- **Past 512 m** from the eye (the craters' grid): none drawn.
- **A recovered gait** (`MERCS_MECH_GAIT=recovered`, `RULE` 83's
  Recovered): no plants, no prints.

## Evidence

**The soles, looked at before use**: `footprints::tests::the_soles_sheet`
(an archive test) drew each chassis's left and right soles, the archive
model's and the remade package's, at one scale (a pixel 2 cm):
`<lane-scratch>\footprints\soles-sheet2.png`, eleven chassis. The
shapes are each foot's and apart: the Catapult's and the Timber Wolf's
two toes forward and a heel (5.3 by 3.1 m), the Mad Dog's the same, the
Kit Fox's three toes, the Atlas's and the Awesome's slabs (5.7 by 2.2 m,
4.0 by 2.1 m), the Crab's wedge, the Commando's and the Panther's narrow
soles, the Stalker's toe and heel pads; the remade Catapult's toes join
its heel by a stem, the remade Commando's sole is two toes. The first
sheet (`soles-sheet.png`) showed a ridge across the Atlas's and the
archive Commando's soles where their parts meet with a sliver between;
seams up to two texels are closed since.

**Stills**: the release client's self-test, the fleet flight's
environment (`Fly-Fleet.ps1 -Case E -DryRun`), 1920x1080, the HUD off,
walking 8 s at throttle 0.5 with a slight turn, each against
`MERCS_FOOTPRINTS=off`, the remade Catapult and the archive's Atlas
(`--mech atl00std`) on `bet1scn1` (grass), `sig2scn1` (dirt) and
`iva1scn1` (snow); three views: the chase camera, the trail (the free
camera left at the start's eye, looking along the walk) and near
(`MERCS_INSPECT` 5 m over the ground, 7 m beside a print four steps
back). Sheets (rows on, off for each Mech; columns chase, trail, near):
`<lane-scratch>\footprints\stills\s4\sheet-bet1scn1.png`,
`sheet-sig2scn1.png`, `sheet-iva1scn1.png`. Pixels differing from the
control by more than 8:

| Scene, Mech | Prints pressed | Chase | Trail | Near |
| --- | --- | --- | --- | --- |
| bet1scn1, Catapult | 8 | 13,682 | 29,667 | 152,915 |
| bet1scn1, Atlas | 11 | 23,034 | 7,767 | 628,369 |
| sig2scn1, Catapult | 13 | 13,783 | 24,545 | 245,480 |
| sig2scn1, Atlas | 13 | 21,127 | 22,681 | 597,940 |
| iva1scn1, Catapult | 10 | 12,791 | 28,849 | 287,252 |
| iva1scn1, Atlas | 15 | 19,849 | 29,616 | 341,874 |

The Catapult's prints read as its bird foot, two toes toward where it
walked and the heel behind, alternating left and right; the Atlas's as
long slabs in two tracks, overlapping at a walk; an AI Mech that walked
pressed its own (sig2scn1's and iva1scn1's logs read three and four
soles). The near view of the iva1scn1 Atlas exits on the self-test's
pitched-cockpit assertion after its frames are written, with the prints
off as with them on (`MERCS_INSPECT` replaces the cockpit's view).
Earlier sets, kept for the look's history: `stills\s3` (the snow's first
look, and the Atlas's overlaps summed), `stills\s2` (the staircase edge).

Checks: the footprints tests (the soles of a slab, a bird foot and a
seam; a print's place and way under a posed foot; the cap and the steps of
the fade; the floors; off presses none), the craters' (a print's record,
the masks past the lists and their profile), the cratered ground, the bake
and the world validated by naga with the print branch;
`lane-sp-check.sh` at `81c55dd6` (11 of 11 replays matched every
checkpoint, the soak's fingerprint `0x59a0704d2ca632d2` unchanged); the
client's whole suite (`cargo test -p mercs-client --bin mercs-client`,
at `6f42c08f`: 1,544 passed, 273 ignored).

### Cost

The 3090 on this PC, 1920x1080, `bet1scn1`, the Catapult walking 20 s,
the self-test's profile with the GPU's timers
(`MERCS_SELFTEST_PROFILE_GPU=on`, the hold off), runs in the order on,
off, off, on, mean ms of the relief ground's row (no other row moved
beyond the runs' spread):

| Set | On | Off | Off | On |
| --- | --- | --- | --- | --- |
| **Stress**: 256 prints of its sole on a grid 6 to 83 m ahead of the cockpit (`MERCS_FOOTPRINTS_STRESS=256`) | 0.997 | 0.867 | 0.888 | 0.954 |
| A walk (its prints behind the cockpit) | 0.955 | 0.955 | 1.002 | 0.973 |

The buffer's whole share of prints in view costs the relief ground about
**0.1 ms** on the 3090; a walk costs nothing measurable from the cockpit.
Each print redraws its reach in the bake when pressed and at each of its
six fade steps (a few square metres). **The GTX 960 and the M2 are
owed** this measurement, as the craters' was (their stress cost the 960
9.3 ms of the relief ground against the 3090's half a millisecond).

## Consequences

- The owner judges in flight the look on each floor and how long a print
  lasts; the levers reach both without a build.
- The craters' buffer grew by 256 records, their lists and 24 masks
  (about 135 KB more a buffer, the terrain's and the world's); a
  crater's words are as before.
- A chassis whose legs cannot be read, or a 25th sole in a mission,
  presses none.

## The second build: cheaper, more, subtler (2026-11-13, evening)

The owner, after the first build's stills: "We may be able to cheapen
the prints further similar to the way that we did for craters and
building holes. We might also be able to have more of them as a result
too. The prints are also very pronounced at the moment, though they do
look great. I would say that they can probably be a little bit more
subtle."

### Where the cost went (before any change)

Two instruments first, neither changing a pixel: the craters' bake has
a GPU row of its own (`world: crater bake`; it was drawn ahead of the
timed rows, so its time was in none), and the self-test ends with a
census line (`selftest: crater bake drew ...`: the bake's passes,
places, texels and whole windows; the most records, prints, and prints
outside its window; the CPU's microseconds packing the words and in
the bake's keys).

The GTX 960 on the R2, 1920x1080, `bet1scn1`, the remade Catapult
walking 20 s at half throttle, the fleet flight's Enhanced environment,
the GPU's timers a row a pass (the hold off), runs on, off, off, on
(`MERCS_FOOTPRINTS=off` the off), mean ms; `5a52d03b` with the two
instruments (`exe-m1`):

| Case | Relief ground | Crater bake (mean; max) | Frame span |
| --- | --- | --- | --- |
| Stress, 256 prints on a grid 6 to 83 m ahead | 4.302 4.028 4.031 4.304 (**+0.27**, p95 +0.6) | 0.009 0.004 0.004 0.009; max 1.71 against 0.61 | 18.289 17.408 17.433 17.849 |
| A walk (its own 26 prints) | 4.032 4.032 4.031 4.040 (none) | 0.004 alike; max 0.61 alike | 17.442 17.342 17.418 17.352 |
| Stress, the bake off (`MERCS_CRATERS_BAKE=off`) | 5.430 4.063 4.062 5.435 (+1.37, p95 +5.1) | | 19.112 17.345 17.339 19.097 |

- **The bake already carries the prints near the eye.** Without it the
  stress's prints cost the 960 1.4 ms; with it 0.27.
- **The bake's own work is small.** A print redraws its reach (a few
  square metres) when pressed, at each fade step and when dropped: a
  walk's 26 prints drew 0.55 M texels more in 20 s, the window's moves
  12 M either way. Its max, 1.7 ms against 0.6, is a whole window
  redrawn with the stress's 282 prints in it: at the first bake, and
  when all of the stress's prints (born in one frame) stepped their fade
  in one frame, more than the 32 places a pass the bake redraws one by
  one. A walk's prints are born apart and step apart; that is the
  instrument's own case.
- **The rest was the walk past the bake's window** (32 to 48 m from the
  eye, where the relief ground walks the records four times a fragment:
  the parallax's first look, two steps, the look). Most of the stress's
  grid lies there (268 of its 282 prints outside the window at the
  most).
- **The CPU**: the words packed again every frame (90 us a frame on the
  R2 under the stress, 26 without prints) and the bake's diff of its
  keys, a search a key in the list (54 us, 2.4 without).
- The 3090 on this PC (the same runs): the stress +0.1 ms of the relief
  ground, a walk nothing measurable; its runs were noisy with other
  lanes' work on the machine, and the 960 is the measure here.

### Decision: cheaper

1. **The prints past the bake's window drawn flat**
   (`MERCS_FOOTPRINTS_FAR`, `craters.wgsl`'s `CRATER_FAR_PRINTS`): where
   the relief ground walks the records, a print is read at the look
   alone, not at the parallax's first look and two steps (those read
   whether one reaches, not its height). At 32 m and beyond the
   parallax of a few centimetres' press is a pixel or two; the print's
   shape, slope light and darkening are drawn as before. `walk` walks
   them as the first build did, `none` draws none past the window. The
   bake draws them whole, and the world's faces never read them.
2. **The words packed once while they hold** (`terrain.rs`'s `Packed`):
   a pass whose craters, prints and grid origin are those last packed
   takes the same words, shared (`Arc`), not copied or compared; the
   bake reads no keys from words it has already drawn about the same
   window (`Bake::holds`); and when it does, what came and went is found
   in sets, not by a search a key.
3. Not done: a fade the bake does not redraw for. The numbers say the
   fade's redraws are not where the cost is (a few square metres a
   print, six times in its life); a fade read at the ground would need
   the prints' share of the field baked apart from the craters' (a
   second 32 MB target). Nor coarser masks far off: the flat walk left
   0.15 ms of the stress, below what that would save.

### More of them

- **1,024 prints in the buffer** (`PRINTS_MOST`, from 256), beside the
  craters' 512: 1,536 records, about 576 KB a buffer (468 before).
- **48 prints a Mech** (`KEEP`, from 24): twenty-four strides, a trail
  of about 280 m and 46 s at a walk; 21 walking Mechs fit the buffer.
- **Faded over 120 s** (`FADE`, from 90), in six steps as before: the
  oldest print of a walking Mech's trail is at about two thirds when it
  is dropped, a stopped Mech's last ones last two minutes.
- `MERCS_FOOTPRINTS_KEEP` and `MERCS_FOOTPRINTS_FADE` stay; the stress
  lever takes up to 1,024.

### Subtler

The first look's table (*The look*, above) stays as the table; every
print is drawn at **0.7 of its depth, 0.65 of its darkening and 0.75
of its bend** (`footprints::SUBTLER`) unless `MERCS_FOOTPRINTS_DEPTH`,
`_SHADE` or the new `_BEND` say: so snow 7 cm, sand 5.6, dirt 4.9, grass
3.5, rock a 1 cm scuff; the darkening on grass 0.2, on dirt 0.18; the
bend on dirt 1.9. `MERCS_FOOTPRINTS_DEPTH=1 MERCS_FOOTPRINTS_SHADE=1
MERCS_FOOTPRINTS_BEND=1` draws the first look.

Chosen by stills (set `s5`, the first build's six cases and three
views, the near view from s4's camera): `subtle-a` (the defaults now)
and `subtle-b` (0.5, 0.5, 0.6). At 1:1 from the chase camera
`subtle-a`'s prints still read as the Catapult's toes and heel on dirt
and grass, softer at the walls and less dark; `subtle-b`'s are nearly
lost on dirt. Sheets: `<lane-scratch>\footprints\stills\s5\sheet-bet1scn1.png`,
`sheet-sig2scn1.png`, `sheet-iva1scn1.png` (rows: s4 as the before,
the first look, subtle-a, subtle-b, s4's prints off; columns chase,
trail, near); crops `compare-catapult-near.png` (the near view, three
floors), `compare-catapult-chase.png` and `crop-chase-dirt-grass.png`
(the chase view at 1:1 on dirt and grass).

### Evidence: the look kept by the cheaper build

The anchor: the new build with `MERCS_FOOTPRINTS_FAR=walk` drew
`bet1scn1`'s Catapult and `sig2scn1`'s Atlas, all three views, the same
as s4 to the byte. With the far prints flat (the first look's levers),
eleven of the eighteen frames are identical to s4; the others differ by
the parallax of prints past the bake's window, at most 3,154 pixels over
8 levels in a frame (`bet1scn1`'s Atlas from the chase camera, its
prints 30 m off: the grass's texels inside them shifted a pixel, the
prints the same by eye: `stills\s5\crop-bet1-atlas-chase-flat.png`).
The committed build's defaults (`exe-m3`, set `s6`: `bet1scn1`'s
Catapult, `sig2scn1`'s Atlas, `iva1scn1`'s Catapult, three views each)
draw `s5`'s `subtle-a` to the byte (nine frames); an 8 s walk presses
too few prints and steps no fade for the new keep and fade to show.

### Cost after (`661aef03`)

The same runs on the GTX 960, the second build (`exe-m3`: cheaper,
more and subtler together), mean ms:

| Case | Relief ground | Crater bake (mean; max) | Frame span |
| --- | --- | --- | --- |
| Stress, 256 prints | 4.171 4.021 4.018 4.179 (**+0.16**, from +0.27) | 0.007 0.004 0.004 0.007; max 1.58 against 0.61 | 17.921 17.245 17.321 17.516 |
| A walk | 4.023 4.031 4.023 4.029 (none) | 0.004 alike; max 0.61 alike | 17.463 17.274 17.284 17.351 |
| Stress, 1,024 prints (the new most) | 4.370 4.023 4.025 4.374 (**+0.35**) | 0.008 0.004 0.004 0.008; max 1.57 | 17.859 17.328 17.426 17.749 |

The far prints alone, the second build's middle step (`exe-m2`, the
first look): the stress 256 flat against walked 4.195 4.306 4.307 4.196
(flat saves 0.11 ms), none past the window +0.03 against off (the baked
prints cost nearly nothing); 1,024 flat against walked 4.384 4.643
4.649 4.385 (flat saves 0.26). The rest of the step from +0.18 (`exe-m2`,
flat, the first look) to +0.16 is the shallower presses. The bake's
whole windows: two in the stress's 20 s (the first, and one more), none
from the fade, which under 120 s steps first at 20 s.

The CPU (the census, the same runs): packing the words 5.6 us a frame
under the stress (from 90), 20 us with 1,024 prints; the bake's keys
3.3 us a frame (from 54), 9 us with 1,024; a walk 1.7 and 1.4 us; with
no prints 0.6 and 0.5 (the craters' own, from 26 and 2.4).

The 3090 on this PC (the same three cases): the relief ground's rows
moved within the runs' spread (the stress 0.766 0.735 0.653 0.701, a
walk 0.553 0.543 0.607 0.570, 1,024 prints 0.712 0.721 0.689 0.714);
other lanes' GPU work ran on the machine the while.

The M2 is still owed this measurement.

### What it means for the owner's choice

Each choice by the numbers above (the GTX 960 at 1080p, the worst case
a dense grid of prints filling the view ahead):

| Choice | Prints in the buffer at most | Trail at a walk | Cost |
| --- | --- | --- | --- |
| The first build: 24 a Mech, 90 s | 256 | 140 m, 23 s | +0.27 ms at 256 in view |
| **Now: 48 a Mech, 120 s** | 1,024 | 280 m, 46 s | +0.16 ms at 256 in view, +0.35 at 1,024 |
| 96 a Mech, 240 s (`MERCS_FOOTPRINTS_KEEP=96 MERCS_FOOTPRINTS_FADE=240`) | 1,024 (ten walking Mechs) | 560 m, 92 s | as above; a trail past the bake's window is drawn flat |

A real walk's trail costs nothing measurable whatever its length: its
prints lie behind the cockpit or in the bake, and a print's records are
read only where its cell is on screen.

## Snow and ice, and the longer trail (2026-11-14, round twenty-four)

The owner, flying checklist 22: "Results look excellent in all biomes.
Tempted to suggest that we add a bit more depth to the foot prints on
snow-textured surfaces (iva1scn1) though not on ice textured surfaces."
Then: "96 footprints kept per-mech is better, lets go with that. Also,
perhaps 180 seconds on the fade." Asked about ice, he chose snow 1.5 times
its depth and ice-textured ground a faint scuff like rock's.

### The trail

**96 prints a Mech** (`KEEP`, from 48), **faded over 180 s** (`FADE`, from
120) in the same six steps, now 30 s each: a trail of about 560 m and 92 s
at a walk; a walking Mech's prints are dropped by the count at about half
faded, a stopped Mech's last ones last three minutes.

The caps downstream, checked with twice the prints:

- **The buffer's prints** (`craters::PRINTS_MOST`, 1,024, the most the GTX
  960 was measured with, +0.35 ms all in view): unchanged. Ten walking
  Mechs' whole trails fit; MercNet's eight players (768) fit. A campaign
  scene with more than ten Mechs walking within 512 m of the eye passes it,
  and the words keep the first records listed, which were each Mech's
  prints in the map's order, so a whole Mech's trail could go while
  another's oldest stayed. **Past the cap the newest are listed first**
  (`Footprints::fade_to`): the oldest prints go, whoever's they are. Under
  the cap the order is as before. The count in the buffer never passes
  what was measured, so no new measurement on the 960.
- **The masks** (`MASK_SLOTS`, 24, two a chassis), **a cell's list**
  (`MOST_IN_CELL`, 255 in a 4 m cell) and **the bake's places a pass**
  (`MOST_PLACES`, 32): none counts prints kept. A print still redraws its
  reach six times in its life; prints are born about a second apart a
  Mech, so the bake's rate is the plants', whatever the keep.
- `MERCS_FOOTPRINTS_KEEP=48 MERCS_FOOTPRINTS_FADE=120` flies the trail
  before.

### Which ground is snow and which ice (the census)

- **Snow**: `IVA1GROU` ("wind-packed snow", P9's census), the floor of
  `iva1scn1` to `iva5scn1`, `fre5scn1` and the five Ivanovo planets of the
  random contracts (G1's table, eleven floor rows). The relief ground draws
  it everywhere but its steep band.
- **The Ivanovo floors' steep material**: `IVA1CLIF`, G1's `rock` ("snow
  over grey rock cliff"), the pair `slope_materials` gives `IVA1GROU`
  (`Ice: G1 snow/cliff pair`). The relief ground draws it over its steep
  band (5 to 12 degrees at the reference strength, T5, T6) and on the
  sharpest ridgelines (M8's shape), and on screen it is **the ice he saw**:
  a pale blue-grey glaze cracked by dark fracture lines, in bands along the
  ridges between the snow
  (`<lane-scratch>\fixes-24\stills\s1\crop-near-1to1.png`). It is
  also `iva1scn1`'s remade ridges (`TL1IVAMA` to `C`), the world's faces,
  where no print is drawn (*Where it does not reach*).
- **Ice by name**: `SPAICE1` (P9's `ICE`), the floor of `spa1scn1` and the
  terrain sheets of `spa1scn1` to `spa3scn1`. The stations have no relief
  (recipe 9 holds them flat by rule) and their decks are the archive's
  faces, so no print is drawn on them, before or after; `spa1scn1`'s floor
  now takes ice's look should one ever be.
- **Where it lies on `iva1scn1`**: the trace's census
  (`MERCS_FOOTPRINTS_TRACE=1`, every 4 m over 600 m about the first print,
  the start at (-608.5, 901.2) m): of 22,801 places 715 carry some of the
  steep material and 56 are mostly it; the nearest of those 194 m west.
  The other Ivanovo maps' starts, the same census: `iva2scn1` 305 and 235
  (the nearest 165 m east), `iva4scn1` 1,102 and 327 (230 m north),
  `iva3scn1` and `iva5scn1` none within 300 m. `fre5scn1` is a MercNet map
  (its floor is `IVA1GROU` too, so the same rule holds there), not in the
  campaign's archive, and was not run.

### Decision: a print's look where its foot lands

- **Snow 1.5 times as deep**: the table's row 15 cm (10 before), drawn at
  `SUBTLER`'s 0.7, 10.5 cm (7 before); its darkening and bend as before
  (0.13 and 0.75 drawn). At 10.5 cm and a bend of 0.75 the sole does not
  turn to metal as the first look's 14 cm and bend of 3 did; the stills
  show the deeper walls shaded, not shiny.
- **Ice and the steep material a scuff**: `look_of`'s `ice` is rock's
  (1.5 cm, 0.12, 1.5; 1.05 cm drawn). On a snow floor each print takes its
  look when pressed, **moved toward the scuff by the steep material's
  share where its foot lands** (`footprints::steep_share`): the slope's
  band over `1 - n_y` of the normal the material is chosen by (the relief's
  slope by central differences a level-0 vertex step either side, times
  `terrain_texturing::slope_scale`, a cliff's own share whole:
  `ReliefGround::material_slope`), or the variety's ridgeline rock where
  that is more (`terrain_variety::rock_at`: the shader's `out.rock` from
  the field and the 13 m breakup's noise). The print keeps its look as it
  fades; the shader is unchanged.
- **Every other floor unchanged**: no other floor's steep material is
  read, and its prints take the floor's look as before (a test pins every
  floor row of G1's table that is not snow to its look before).
  Whether rock's scuff should follow the steep rock on the other maps too
  is the owner's to say (`notes\questions.md`); not done.
- **The control**: `MERCS_FOOTPRINTS_SNOW=before` (snow's first depth, no
  scuff on the steep material).

### Evidence

`iva1scn1`, the remade Catapult stood at (-800.5, 915) m
(`MERCS_SELFTEST_STAND_AT`) and walked south-west at half throttle across
an ice band at about (-814, 872) m, the fleet flight's environment, the
HUD off; before the flight build `c6898e83`, after this build, and the
control (this build, `MERCS_FOOTPRINTS_SNOW=before`). The trace read the
band under three prints: shares 0.07, 0.87 and 0.19 (9.8, 2.3 and 8.7 cm
deep), the rest snow at 10.5 cm.

- **The control draws the before to the byte** in both views (chase at
  9 s, and near: an inspect camera 15 m off the band at 12 s).
- After against before: 8,325 pixels differ by more than 8 in the chase
  view, 27,414 in the near, all in the prints. Sheets (before over after):
  `<lane-scratch>\fixes-24\stills\s1\sheet-chase.png`,
  `sheet-near.png`, and `crop-near-1to1.png` (1:1): the snow's prints
  deeper and more shaded, the print on the ice a faint scuff, those on the
  band's edge between.
- **Every other map unchanged**: `bet1scn1` (grass) and `sig2scn1` (dirt),
  the chase view after the same 8 s walk as *Stills* above, before and
  after are the same to the byte
  (`<lane-scratch>\fixes-24\stills\other`). An 8 s walk steps no
  fade and passes no cap, so these show the looks alone; the tests pin
  the rest (`footprints::tests`: the table's rows, every floor of G1's
  table but snow at its look before, a snow print by the ground under it,
  past the buffer the oldest prints go; `terrain_variety::tests`: the
  ridgeline rock read back).

## The oldest fade out, and scrapes (2026-11-15, round twenty-five)

The owner, flying checklist 23: "This result looks great, though I have
two thoughts, firstly, could we have 10 oldest footsteps gradually fade
away (over 10 seconds) rather than disappearing abruptly? This could
potentially exceed the 96 limit per mech on occasion, but would keep the
average at the right level. Additionally, could we add scrape marks left
by the feet when a mech is jump-jet 'skating' along the ground as well?
this can be treated in the same way as footprints, buy would be
lengthened for the duration of the skate of course, same goes for a skate
after landing from using jump-jets before regular footsteps resume."

### Decision: the oldest fade out

- **A Mech's newest 86 prints are whole** (`KEEP` less `TAIL`, 10); as each
  new print lands, the oldest whole one **begins to fade out over 10 s**
  (`OUT`) **in five steps** (`OUT_STEPS`, one each 2 s), its look the age's
  fade times what is left of that, and goes when it has. At a walk a print
  lands about every 0.9 s, so about ten are fading at once and a walking
  Mech holds about 96: his "10 oldest footsteps" fading, "the average at the
  right level", and more than 96 only when the prints come faster (a run, a
  Mech stepping in place against a wall). Read as "the 97th starts the
  fade" instead, a walking Mech would hold about 106 all the time;
  `MERCS_FOOTPRINTS_TAIL=0` flies that reading.
- **Five steps, by the bake's cost**: each step redraws a print's reach.
  On the GTX 960 (below) the fade-out cost the bake nothing measurable
  against the old pop, and twenty steps little more (0.005 ms against
  0.004, p95 0.019); five keep each step a fifth of what the age's fade
  left (at a walk's 86th print two thirds of the look, so 0.13 of it a
  step) and the redraws a print five.
- **The control**: `MERCS_FOOTPRINTS_OUT=pop` (the newest 96 whole, the
  oldest gone at once: checklist 23's). `MERCS_FOOTPRINTS_OUT=<s>` and
  `MERCS_FOOTPRINTS_OUT_STEPS=<n>` change the fade-out.
- The trace (`MERCS_FOOTPRINTS_TRACE=1`) says at each print how many its
  Mech holds and how many are fading out; the self-test prints the
  player's prints held a frame from its trail's filling.

### Decision: a skate leaves scrapes

1. **Where**: while the walk holds a Mech's planted feet for a skate
   (`GaitFrame::skating`, the state that throws ADR 0122's sparks: the
   jets' skate along the ground, and the skate after a landing faster than
   the throttle asks until the walk resumes), each foot down
   (`GaitFrame::down`) is **dragged**: at each solve its sole's middle and
   way are read from the drawn pose as a print's are (`Footprints::drag`).
   A foot lifted or the skate over ends its scrape (`Footprints::lift`).
   Under water none. The player's and every AI Mech's.
2. **Pressed as a print is, lengthened along the drag**: a scrape is
   **pieces of up to 4 m** (`PIECE`), each a footprint's record of the
   sole's mask with a **drag** (`SolePrint::drag`): half the way the sole
   went each side of the record's middle, in the sole's axes, packed in
   the dirt's word (unread for a print; a print's is zero, its words as
   before). The piece being lengthened is moved and stretched every 50 cm
   the sole goes (`SCRAPE_STRIDE`) and drawn to its end when the scrape
   ends; past 4 m a new piece begins where the sole is. Each piece is one
   of its Mech's prints: it joins the count above and fades as they do
   (its age from when it began).
3. **The shape is the sole swept along the drag** (`craters.wgsl`'s
   `crater_print_at`): the sole read at 13 places along the drag over its
   length that way (`SCRAPE_STEPS`), each where the sole stood with the
   point under it, from the middle out: the deepest press, or where none
   presses the highest ridge, so the groove is the sole's whole width
   across the drag, the soil pushed aside stands along both its sides, and
   its ends keep the sole's shape. Its slope along the drag is gone where
   the sole slid past. A place off the mask is not read, and the reading
   stops at a whole press. The first build read the sole's middle across
   the drag alone, which left the sole's shape at every joint between
   pieces, 4 m apart (`<lane-scratch>\footprints-3\stills\s1\grass\crop-chase.png`);
   the whole sweep is seamless.
4. **By the floor as a print**: the piece takes the look a print would
   where it begins (`look_at`: the floor's class, snow's steep material
   toward the scuff), so a faint scuff on rock and ice and none on a paved
   floor (no prints there at all). Enhanced only, as the prints.
5. **The lever**: `MERCS_FOOTPRINTS_SCRAPES=off` (none: the before). The
   trace says where each foot's scrape began and how it ended (pieces,
   length, seconds, what its Mech holds); the self-test counts the pieces
   among the prints pressed.
6. **The bake draws a place inside another once**
   (`crater_bake::redraw`): a piece lengthened goes from a reach to a
   larger one holding it, and both were drawn.

### Evidence

- **Tests** (`footprints::tests`): `the_oldest_fade_out_and_the_count_holds`
  (a walk of 400 s, a print every 0.95 s, drawn at 60 frames a second:
  the oldest fade out; held 95 to 98 a frame, 9.5 to 11.5 of them fading,
  at most 97; no print goes from more than a fifth of what its age left;
  `pop` holds 96 and drops the oldest from half its look; twice as fast
  holds more than 100), `a_dragged_sole_leaves_a_scrape_in_pieces` (10 m
  of drag in pieces of 4, 4 and 2 m, each swept along the sole and
  reaching its corners and half its length; a new scrape after a lift;
  none with the lever off), `past_the_buffer_the_oldest_prints_go` as
  before; `craters::tests::a_footprint_is_flagged_in_its_depth` (a print's
  dirt word zero, a scrape's drag in two signed shares);
  `crater_bake::tests::only_what_changed_is_redrawn` (a grown reach drawn
  alone); both shaders validated by naga.
- **The count over a long walk** (the release client, `bet1scn1`, the
  Catapult circling at half throttle for 300 s, a print every 0.899 s;
  `<lane-scratch>\footprints-3\count\c1`): the player held **96.87
  prints a frame** over the 222 s from its trail's filling, 10.87 of them
  fading out, at most 99; the before (`pop`) 96.00, at most 96.
- **The eviction no longer pops** (the same walk at a near-straight
  heading, a camera stood off its first prints, a still a second from 80
  to 91 s; the 87th print, which starts the first one's fade-out, landed at
  80.0 s): `<lane-scratch>\footprints-3\stills\p1\strip-near.png`
  (halves `strip-near-a.png`, `strip-near-b.png`) and the wider
  `strip-wide.png`, before beside after: before, the first prints are
  whole until each goes in a frame; after, they pale step by step over
  10 s. (That walk met a wall at about 80 s and stepped in place, a print
  every 0.5 s: it held 101 a frame, at most 107, as the rule says it
  should when the prints come faster.)
- **Scrapes** (the release client, the fleet flight's environment, the
  HUD off; before with `MERCS_FOOTPRINTS_SCRAPES=off`): chase stills,
  before beside after, `<lane-scratch>\footprints-3\stills\s4\sheet-grass.png`
  (`bet1scn1`'s grass, a skate on the jets 3 to 6 s: each foot's scrape
  about 100 m in 5 s, 25 and 24 pieces, 49 of the 54 prints pressed),
  `sheet-landing.png` (a skate 2 to 4 s, a jump 4 to 5.5 s at a third
  throttle, and the skate after its landing: 21 and 22 m in 2.3 s, 6
  pieces a foot) and `sheet-snow.png` (`iva1scn1`'s snow from the fixes-24
  stand: 111 and 112 m, 27 pieces a foot; the ridges of pushed-aside snow
  catch the light along both grooves), all from this build;
  `<lane-scratch>\footprints-3\stills\s3\compare-s2-s3.png` (1:1,
  the build before the 50 cm stride: the sweep without and with the side
  ridge). The sparks' census is the same with the scrapes on and off.
- **Nothing reaches the simulation**: the scrapes read the drawn pose and
  the walk's frame and write the craters' buffer; the self-test's runs
  before and after skate the same way to the same places.

### Cost (the GTX 960)

The fleet flight's Enhanced environment of 2026-11-15, `bet1scn1`, the
Catapult walking 20 s at half throttle, 1920x1080, the GPU's timers, four
runs a case in the order new, old, old, new
(`<lane-scratch>\footprints-3\r2\console-*.txt`; the R2's
`C:\OpenMercs\fleet-footprints-3\results-fp3-*`). `MERCS_FOOTPRINTS_KEEP=16`
fills the trail in 7 s so its tail fades out at the walk's rate, as a
96's does once full.

| Case | Row | New | Old |
|---|---|---|---|
| The fade-out against `pop` (no skate) | crater bake | 0.004, 0.004 (p95 0.003) | 0.004, 0.004 (p95 0.003) |
| | relief ground | 3.941, 3.946 | 3.948, 3.949 |
| Five steps against twenty | crater bake | 0.004, 0.004 (p95 0.003) | 0.005, 0.005 (p95 0.019) |
| A skate 8 to 13 s, the first sweep (`f0a3e343`) | crater bake | 0.062, 0.062 (p95 0.26) | 0.004 |
| The whole sweep, every frame, both places drawn | crater bake | 0.318, 0.318 (p95 1.30) | 0.004 |
| The whole sweep, a contained place once | crater bake | 0.169, 0.168 (p95 0.64) | 0.004 |
| **This build** (`198581d2`: also redrawn every 50 cm) | crater bake | **0.099, 0.100 (p95 0.57)** | 0.004 |
| The same, the default trail (96, no fill) | crater bake | 0.096, 0.096 (p95 0.57) | 0.004 |
| This build's fade-out against `pop` | crater bake | 0.004, 0.004 (p95 0.003) | 0.004, 0.004 (p95 0.003) |

So a skating Mech costs the GTX 960's bake about 0.3 ms a frame while it
skates (0.096 ms over a 20 s run of which about 6 s skate; 42 M texels
drawn against 18 M), nothing once the skate is over; the fade-out costs
nothing measurable. The relief ground's row moved by no more than its
noise in any case: the baked window carries the scrapes, and past it a
scrape is read flat as a print is. Not measured: the M2 (Metal's timers
are blind), several Mechs skating at once (each adds its own reach a
frame, one place a foot; past 32 places a pass the bake draws its whole
window, about 1.7 ms on the 960, which sixteen Mechs skating in the same
frame would reach).

## On the remade sheets (2026-12-06, the world remake uplift, lane `prints`)

The owner, flying the uplift's checklist on the terrain made anew: on
gra2scn1, "Noticing that the mech footprints aren't appearing on the
ground surfaces of this map so we may want to fix that up before
merging"; on tra1scn1 the same; on sol5scn1's take H, "Lets just make
sure that mech footprints show up on the terrain (they currently don't)".

### What the trace found

`MERCS_FOOTPRINTS_TRACE=1` on tra1scn1 (the flight build `p25-11-b773fd79`,
the launcher's environment, the self-test walking 8 s from the start on
tile `M`), today's roots and with the new packages leading: every print's
ground is the remade sheet's surface (8.49 to 10.59 m today, 9.18 to
10.23 m with the new packages, where the survey reads the original's
9.2 m and the floor's plane is 0): the walk's ground
(`support.height_below` under half a leg over the feet) is the sheet's
collision ("TLADUNM collides remade"). So a print's record lay on the
sheet and the faces' height gate (its reach and a metre) would pass; the
sheets drew none because **the world's faces were handed the debris'
craters alone** (`main.rs`, `set_world_craters`), never the prints, the
world's craters' buffer held no sole's mask, and `cratered_face` read
`CRATER_PRINTS_NONE`. The same in both builds: one shader path.

### Decision

1. **Where**: the faces that face up (`cratered_face`'s rule, more than
   60 degrees from the wall) of a **remade terrain sheet's run**, the draws
   whose word's low byte is M9's 1 or 2 (`craters::is_terrain_sheet`),
   under Enhanced with the prints chosen. Not an archive sheet, the
   city's slab or roads, a structure's roof (their prints stay unread),
   nothing in Classic, nothing a net game simulates: drawing only.
2. **The height**: a print's record lies at the walk's ground where the
   foot landed, the sheet's surface on a sheet (the trace above); the
   faces' gate passes a record within its reach and a metre of the
   fragment's height, so a print on the floor shows on a sheet only where
   its own outline reaches the sheet's foot (a print across the seam),
   and a print on a top does not show on a sheet tens of metres below.
3. **The look**, the lever's two values: `floor`, the floor's look on a
   sheet as on the floor (ADR 0200's table by the scene floor's class);
   `material`, a print whose foot stands on a terrain sheet (the highest
   terrain polygon over its place within 50 cm of the walk's ground,
   `ON_SHEET`) moved toward rock's scuff by the rock the sheet draws there:
   the smoothstep of the face's slope (`1 - n_y` of `support.normal_at`)
   over the mountains' look's band before its wander, 20 to 36 degrees
   (`SHEET_ROCK_DEGREES`, `mountain_slope_weight`). Below 20 degrees a
   print on a sheet is the floor's whole; a 25 degree flank takes 0.16 of
   the way to the scuff, 30 degrees 0.6, 36 and steeper the scuff. On a
   snow floor a print on a sheet reads the sheet, not the relief ground's
   ice under it.
4. **The drawing**: as a crater is on a face, with no parallax for a
   print (`CRATER_PRINTS_NEAR`: the steps find whether one reaches, not its
   height; the look reads it whole): the sole's mask, the slope's light,
   the darkening; a scrape and the fades as on the floor (the same
   records).
5. **The lever**, `MERCS_FOOTPRINTS_SHEETS=off|floor|material`, read at
   mission start. **`material` by default** (`footprints::SHEETS`): the
   owner's choice, relayed by the round's orchestrator on 2026-12-06 ("a
   scuff is fine for sol's rock hills, as long as the sand has proper
   prints, we're good there"). `off` is the before: the world's text to
   the byte (`craters::tests::the_sheets_read_the_prints_only_by_the_lever`),
   the world's faces handed the craters alone and no mask written. Classic
   and `MERCS_FOOTPRINTS=off` are `off` whatever the lever says.
6. **No binding**: the world's faces read the craters' words already
   (binding 5) and the draws' words; the world is handed the craters and
   the prints (the list the relief ground draws), and the soles' masks are
   written past its words (`craters::MASKS`) as the terrain's are. The
   world's shader is patched at the upload, where the mission draws the
   prints on the sheets and the upload carries a terrain sheet's run
   (`craters::sheet_prints_patched`), one line of `cratered_face`.

### Where it still does not reach

- A remade sheet whose draw carries no M9 word (`MERCS_SHEET_VARIETY=off`,
  `MERCS_TERRAIN_VARIETY=off`): none on it, as before.
- The relief ground still reads every print whatever its height (above).

### Cost (the GTX 960)

The R2, 1920x1080, the cockpit, the self-test's GPU timers, one warm run
of 8 s a variant and two of 20 s (the second pass reversed), the census
script of the uplift's lanes (`census960-prints.ps1`), the lane's client
`mercs-prints-p1.exe` (this build, the lever named in every variant)
against the night's `mercs-look-c923816d.exe` (`C`); mean ms of the two
runs (`<lane-scratch>\world-remake-3\prints\r2\r2\*-pr-main-*`,
`summ-pr.py`). Every variant of a case kept the same fingerprint (nothing
reaches the simulation).

| Case | Row | C | off | floor | material |
| --- | --- | --- | --- | --- | --- |
| sig2scn1's corridor, stood, turning (no print on a sheet) | GPU busy | 9.96 | 9.96 | 10.03 | 10.02 |
| | `world: fans` | 4.70 | 4.70 | 4.76 | 4.76 |
| tra1scn1 between hills 1, 2 and 7, stood, turning | GPU busy | 9.49 | 9.50 | 9.46 | 9.46 |
| | `world: fans` | 5.88 | 5.89 | 5.85 | 5.86 |
| tra1scn1, a walk circling over its trail on the sheets | GPU busy | 8.72 | 8.72 | 8.73 | 8.75 |
| | `world: fans` | 5.18 | 5.18 | 5.19 | 5.19 |
| the same, `MERCS_FOOTPRINTS_STRESS=64` | GPU busy | | 8.74 | 8.76 | 8.74 |
| | `world: fans` | | 5.19 | 5.21 | 5.20 |

- **Off repeats the night's client**: 0.00 ms of GPU busy in the corridor
  and on the walk, +0.02 between the hills (the brief's bound 0.2).
- **With no print in view** the sheets' reading costs +0.07 ms in sig2's
  corridor (where every face that faces up walks the cells and the
  shader's shape is the change) and nothing measurable between tra's
  hills (-0.04); the brief's aim, 0.15 ms, is met. With the trail and the
  stress grid in the cockpit's view +0.00 to +0.03 ms. The frame's median
  moved by at most 0.10 ms (its 0.05 ms steps).
- The CPU: the world's words are packed with the prints too, as the
  relief ground's are (ADR 0200's *Cost*: a few microseconds).

### Evidence (stills)

The lane's release client (`mercs-prints-p1.exe` for the chase stills,
`p2` for the near ones and the later places: the same code, `p2` with the
default constant and `MERCS_FOOTPRINTS_FLOOR`), each scene's launcher
environment with its new packages leading (the checklist's lever lines),
the self-test walking 9 s at half throttle with a slight turn, the remade
Catapult, the HUD off; the lever `off`, `floor` and `material` in turn,
the chase still and a near still (`MERCS_INSPECT` 12 m over the trail,
looking along it to the Mech; `near.py`). Contact sheets, rows off (the
scene as its checklist line flies it), floor, material, with each frame's
pixels differing from off, and 1:1 crops about the prints:
`<imports-share>\remake\world\world-remake-3\prints\review\final\<place>\`.
The runs, their traces and launch files:
`<imports-share>\remake\world\world-remake-3\prints\runs\s1\`.

- **The path draws**: a top-down still over tra1scn1's start with the look
  4.7 times as dark (`runs\dbg\top-floor` against `top-off`) shows the
  Catapult's bird-foot soles along its trail on the sheet, and the stress
  grid draws on the indexed meshes and on the faces alike
  (`runs\dbg\mesh-floor`, `faces-floor`).
- **At the look as it is** a print on a sheet is a soft darkening of the
  sole's shape with a little slope light: plainly there at 1:1 from close
  by on tra's sand (dirt's look, 4.9 cm) and iva1's snow (10.5 cm), faint
  from the chase camera, and rock's scuff (1 cm, sol's and gra's floors)
  does not show at all. The faces have no parallax and no bake, so a print
  there reads flatter than the same print on the relief ground.
- **Material against floor**: the same on gentle ground (tra's start, 11
  to 15 degrees: rock share 0); on tra's hill 7 the trace reads 0.05 to
  0.13 at 22 to 24 degrees (4.4 to 4.7 cm of 4.9) and 0.40 to 0.67 at 28 to
  31 (3.4 to 2.3 cm), where the sheet draws the mountains' pale cracked
  rock; on iva1's skirt 0.33 at 27 degrees. The slope is the collision
  facet's under the foot, which jumps between neighbouring prints (6 and
  29 degrees on one flank).
- **Classes, not sheets**: sol5scn1's floor `MCC1ROCK` is filed `rock` in
  G1's table and drawn as rippled sand, so its prints, on the floor and on
  the hills' sandy feet alike, are rock's scuff; gra2scn1's and gra4scn1's
  floor `GRA1GRO1` is `rock` too; tra's `TRA1GROU` is `dirt` (4.9 cm), not
  `sand` (5.6 cm). `MERCS_FOOTPRINTS_FLOOR=sand` on sol5scn1 draws sand's
  print on the floor and the hill's foot (`review\final\sol5fs`).

Pixels differing from `off` by more than 8 levels (`diff-<place>.txt`;
the chase still's count is mostly the Mech's pose, which differs between
runs; snowfall adds to iva1's):

| Place (the floor's class, the print) | What the sheet draws under the foot | Chase floor / material | Near floor / material |
| --- | --- | --- | --- |
| `tra1`: the start, tile M, 11 to 15 deg (dirt, 4.9 cm) | the floor's sand-coloured ground | 2,790 / 2,790 | 66,000 / 66,000 |
| `tra1h`: hill 7's flank, 22 to 31 deg | sand-coloured soil and the look's pale cracked rock | 33,735 / 21,597 | 61,517 / 47,580 |
| `sol5`: hill B's flank, 25 to 48 deg (rock, 1 cm) | rock, sand at the foot | (chase only) | |
| `sol5f`: the arena floor onto B (rock) | rippled sand on floor and foot | 6,078 / 6,078 | 59,210 / 59,210 |
| `sol5fs`: the same, the prints' class sand (5.6 cm) | as above | 9,247 / 8,407 | 79,392 / 79,034 |
| `gra2m`: the ramp at (0, -950), night (rock, 1 cm) | dark red rock | 0 / 0 | 0 / 0 |
| `gra2md`: the same, the prints' class dirt | as above | 93 / 93 | 2,333 / 2,333 |
| `gra4`: the west top (rock) | red cracked rock | 118 / 118 | 2,528 / 2,528 |
| `iva1`: MC's skirt, 19 to 33 deg (snow, 10.5 cm) | snow and the grey ice rock in patches | 20,376 / 12,212 | 123,549 / 81,880 |
| `sig2`: CB's face, slid down 36 to 85 deg (dirt) | red cracked cliff | 0 / 0 | 0 / 0 |
| `sig2b`: CB's ledge at 75 m, 36 to 46 deg | red cracked cliff with patches of the floor's dirt | 0 / 0 | 11,190 / 7,928 |
| `lut3s`: lut3scn1's start on the east bank, 9 to 18 deg (dirt) | the valley's brown dirt | 13,149 / 13,149 | 50,862 / 50,862 |

The places the brief named that did not hold: lut3scn1's west ramp
(-279, -579) and gra4scn1's top marker (300, -500) stood the player on
an AI Mech's spawn there (10 to 12 m up, no walk); gra2scn1's spawn
(0, -1000) the same; the nearest free ground was taken instead. sig2's
"apron" at (800, -600) is a cliff face. Faults seen: on `sig2b` a print in
a patch of the floor's dirt drawn on CB's ledge is thinned by
`material`, because the collision facet under the foot is 36 to 46
degrees while the drawn face shows dirt there; the near cameras of `sol5f`
and `iva1` frame the trail poorly (the iva1 one close over the Mech).

## The prints on the sheets made to read (2026-12-06, lane `prints2`)

The owner on sol5scn1 take H: "make sure that mech footprints show up on
the terrain"; "a scuff is fine for sol's rock hills, as long as the sand
has proper prints". The orchestrator, looking at the section above's
sheets: on tra1scn1's sand hill a print was a soft dark smudge, not made
out from the chase camera. Three changes, nothing in the shader's text or
bindings (`off` is the before to the byte, as the test above holds):

1. **A print on a sheet takes the sheet's gains** (`footprints::SHEET_LOOK`,
   depth 2, shade 1, bend 2; `MERCS_FOOTPRINTS_SHEET_LOOK=d,s,b`, or one
   gain for all three, for a flight), under `floor` and `material` alike:
   the print's record carries its look, so the face's wall slope is four
   times the floor print's and its cavity the floor's. **The reference**:
   the same Catapult walking on tra1scn1's relief floor north of the dune
   block (the same class, dirt, and the same dusk light). There the floor's
   print is itself faint: a soft darkening with a thin lit line along the
   wall the parallax and the material's bent normal draw. The sheet's
   lacked that lit edge (the face has no parallax and lights a print by a
   ratio held to 0.5 to 1.5). **Tried**: the parallax on a face
   (`CRATER_PRINTS_FULL` in the patched line) moved a print by a pixel or
   two at 1:1 and was dropped; all three doubled read as a hole darker
   than any floor print; depth 1.5 and bend 3 softer; depth and bend
   doubled (taken) draw the sole crisp, lit on one wall and shaded on the
   other, made out from a camera 22 m behind the trail. On sol5scn1's sand
   (change 2) the sheet's prints on B's skirt and the floor's beside them,
   across the seam, read as the same kind of mark: the floor's softer and
   sunk, the sheet's crisper, with a near-black line on some shaded walls.
2. **A floor drawn as another class than filed takes that class's print**
   (`footprints::DRAWN_AS`, the prints alone; G1's table, the dressing and
   the debris unchanged): `MCC1ROCK`, sol5scn1's and sol6scn1's floor
   (filed `rock`, drawn as rippled sand), takes `sand`'s. The other floors
   filed `rock`: `GRA1GRO1` (gra1 to gra5 and their randoms: red rock) and
   `BUZ1GRO1` (buz1scn1 and its random: a still shows cracked hardpan), both
   left rock's scuff. The mcc scenes' floors are `MCC1GROU`/`MCC2GROU`,
   filed `sand` already. `MERCS_FOOTPRINTS_FLOOR` stays the flight's lever.
3. **A sand hill's flank keeps its print**: `SHEET_ROCK_DEGREES` 28 to 40
   (was 20 to 36), the slope read from the plane through the walk's ground
   2 m each side of the foot along x and z (`SHEET_SLOPE_REACH`,
   `slope_over`), not one collision facet. On tra1scn1's hill 7 the two
   agree within a degree (the sheet is smooth there; the 6 and 29 degrees
   read above as neighbours were an AI Mech's print elsewhere and the
   player's); the player's twelve prints at 22.8 to 31.1 degrees went from
   4.7 to 2.2 cm (of 4.9) to 9.8 to 9.0 cm (of 9.8, the gain). The drawn
   material does not follow the slope there: from above, the trail's
   earlier prints (22 to 28 degrees) cross a patch of the look's pale
   cracked rock and its last (29 to 31) lie on brown soil, so no slope band
   matches it; the new band leaves both whole, the old thinned the ones on
   soil. On iva1scn1's skirt the prints at 33 to 39 degrees go to the scuff
   (0.31 to 0.98) and the skirt's grey rock patches hide the rest: the
   floor's deep snow prints beside it read far plainer.

**Cost (the GTX 960)**, as above (`census960-prints.ps1`, one warm run and
two of 20 s a variant): `OFF` the lane's client `mercs-prints2-x2.exe`
(`cd42d223`) with the lever off, `BEF` the branch's client
(`mercs-prints-p2.exe`, the section above's), `NEW` the lane's with
`material`; GPU busy, mean ms (`<lane-scratch>\world-remake-3\prints2\r2\r2\`,
`summ-p2.py`). Every variant of a case kept the same fingerprint.

| Case | OFF | BEF | NEW | NEW less OFF | NEW less BEF |
| --- | --- | --- | --- | --- | --- |
| sig2scn1's corridor (no print on a sheet) | 9.94 | 10.03 | 10.04 | +0.10 | +0.01 |
| tra1scn1 between the hills (none) | 9.50 | 9.45 | 9.46 | -0.04 | +0.01 |
| tra1scn1, a walk over its trail | 8.74 | 8.71 | 8.76 | +0.02 | +0.04 |
| the same, `MERCS_FOOTPRINTS_STRESS=64` | 8.71 | 8.75 | 8.75 | +0.03 | -0.01 |

The shader is the section above's to the byte, so the cost is its cost:
within the 0.15 ms aim with no print in view, a few hundredths with the
trail in view.

Stills (the self-test walking 9 s at half throttle, the remade Catapult,
the launcher's environment with the new packages leading; a trail camera
22 m behind and 7 m over the trail's middle, a near one 12 m over it):
`<imports-share>\remake\world\world-remake-3\prints\review\p2\`;
the runs in `<lane-scratch>\world-remake-3\prints2\runs\`.

## More than a scuff on gra's ground (2026-12-06 evening, lane `wr4-defaults`)

The owner, on gra2scn1's ramp after flying build `wr3-1-e3056296` ("The tableland is red rock, so the print here
is the scuff. Say if that is too little on this map"): **"Might need to be a little bit more than just a scuff."**

`GRA1GRO1` (gra1scn1 to gra5scn1's floor, and the gra planets' random plates) is drawn as a class of its own for
the prints alone, `firm` (`footprints::FIRM`, in `DRAWN_AS` beside sol's sand; G1's table, the dressing and the
debris unchanged): depth 3.5 in the table (2.5 cm drawn; rock's 1.5, dirt's 7), shade 0.3, bend 3.5. On the
floor and on a sheet's gentle ground (by the sheet's gains: 4.9 cm there) it is that print; on a sheet's steep
rock it still goes to rock's scuff by `SHEET_ROCK_DEGREES`. `BUZ1GRO1` keeps the scuff. `MERCS_FOOTPRINTS_FLOOR=rock`
gives a flight the scuff as before; `firm` is also one of its words. Nothing in the shader changed: the look rides
in each print's record, so the cost is the sections above'.

**Chosen by stills** (the self-test walking 9 s at half throttle, the launcher's dry run of `wr3-1-e3056296`, the
lane's client; a trail camera 22 m back and a near one 12 m over the prints, from the scuff walk's trace):
gra2scn1's ramp 40 m north of the player's spawns (0, -950), at night, and gra4scn1's west top (-360, -440), by
day. The ground is a busy cracked red rock with a strong relief, and the prints are hard to make out on it:

| Look (table depth, shade, bend) | gra2, night: darkening in the prints, mean / 95th pct, levels (scene mean 9) | gra4, day (scene mean 36) |
| --- | --- | --- |
| rock's scuff (1.5, 0.12, 1.5), the before | the reference | the reference |
| the first try (3.5, 0.2, 2) | -2.0 / 3.9 | -3.3 / 11.7 |
| **firm (3.5, 0.3, 3.5), taken** | **-3.5 / 5.4** | **-5.9 / 16.1** |
| dirt's (7, 0.28, 2.5) | -4.1 / 5.8 | -6.3 / 17.9 |

(Near camera, inside the prints as dirt's still marks them against the scuff's; the trail camera's agree within
0.3.) The first try read to the eye as the scuff; the one taken outlines the Catapult's sole with a darker cavity
and lit and shaded walls at half dirt's depth: a shallow print pressed into hard ground, not a hole in soft dirt.
At night on gra2 every one of them is faint at 1:1 (the stills there are judged at five times the values).
Stills: `<imports-share>\remake\world\world-remake-4\defaults\p3s1\` (scuff, the first try, dirt;
`sheet-gra2-p3s1.png`, `sheet-gra4-p3s1.png`, signed difference maps) and `...\p3s2\` (the one taken, by the
print levers on the same client, which draw the same values; `win-gra4-near-4.png`, `win-gra2-near-4.png`).
