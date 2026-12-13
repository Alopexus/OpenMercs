# ADR 0262: the sheen, the bloom's lights reflected on wet ground and water (Enhanced, behind a lever, off)

Status: **Proposed** (2026-12-08, lane wr8-sheen, branch `fleet/wr8-sheen` from `e221a2752`; amended 2026-12-10, lane wr10 sheen2, 2026-12-11, lane wr12 sheen3, and 2026-12-12, lane wr13 sheen4, below). Off by default:
nothing he flies changes. No `RULE`, nothing in the simulation. He decides what counts as wet, the strength,
and whether the cockpit's glass takes it.

## The plan's words

The go-live plan (design plan, item 8, "Screen-space reflections, done cheap"): "Port
the sheen, not the march. For us that means wet ground in rain scenes and water picking up streaks from
weapon fire, explosions, lamps, the new lights of items 4 and 5, and the sun's glint. It reuses the bloom
texture we already make. One session, behind a lever, with a wetness input so dry ground gets none."
Budget: "0.3 ms on the 960 at 1080p." He decides: "Which surfaces count as wet. Whether the cockpit's glass
takes it too."

## What the sheen is, and is not

Phaethon's `src/render/postfx/ssrPass.ts` has two paths: a 24-step march (more than ten times the rest of
that game; it ships off) and the cheap path it ships, the sheen: one projected sample of the selective
bloom along the reflected ray, streaked in four decaying taps up the screen, weighed by Fresnel. This is a
port of that idea, not of its code, and **there is no march**: nothing searches the depth for a hit. The
sheen reflects only what the bloom holds (ADR 0230: lights over the luma threshold, the effects' glow:
beams, bolts, explosions, fires, the lamps' lenses and halos, the sun's glint), never the world's own
colours. A pixel's reflection is the bloom where its mirror ray, carried a fixed reach out (40 m, and a quarter of it, the brighter taken), lands on
the screen; what is off the screen's top or sides has nothing to mirror and fades out over the last few per
cent of the screen. A screen-space reflection cannot show what the screen does not: a light behind the
camera or above the top edge gives none.

## Where it sits in the frame

Inside the bloom's own submission (`hardware/bloom.rs`, `Passes::draw`), in `Device::finish_scene` after
the SMAA and before the scale-up, the HUD and the panes:

1. the bloom's bright pass and its blurs as ever;
2. **`layer`** (`hardware/sheen.wgsl`), at a quarter of the scene's size, into the quarter level's second
   texture (it only holds the blur's half-way and is free by then): **no new render target**. Its own GPU
   timer row, `bloom: sheen`;
3. **the bloom's composite drawn by the sheen's `composite`**: the same two levels, half each, by the
   bloom's strength, under the same screen blend, plus the layer where the pixel's own surface faces up
   (its normal from three texels of the depth at the scene's size) or lies under water and is not steep,
   and is not the cockpit's (the depth's near slice, `COCKPIT_DEPTH_RANGE`). It sets the frame's alpha
   back to one. Its row stays `bloom: composite`.

So the reflection is added before the bloom's screen blend: it is lights and glows only, it never passes
white, and it rises and falls with the bloom's own strength (2 by day, 8 by night under `auto`). **No
bloom, no sheen.** The cockpit and the HUD never take it: the HUD is drawn after it, and the cockpit's
pixels are refused by depth. A wall or a Mech is refused by its normal.

**The view it reflects in** is the frame's first world or terrain draw with the whole depth range, a
perspective projection, inside the scene and covering most of it (`sheen::view_of`): the shadow map's
cascades draw the world first, orthographically into their own square, and the first build took theirs
(it drew nothing, then garbage; caught by `MERCS_SHEEN_TUNE=debug=1`).

## How wet is known

- **Water**: the water's pipeline (`hardware/water.rs`), **under the sheen alone**, blends its alpha as
  `dst.a * (1 - cover)`: the frame's alpha, one everywhere else, is left at one less the water's cover. The
  layer reads it back (the frame is bound to it), and the composite sets it to one again. Without the lever
  the water's pipeline is today's. The frame's alpha was the spare channel: the frame is cleared at one,
  the world's shaders write one, SMAA carries it, and nothing after the bloom read it.
- **Rain**: the scene's own fall in the weather table (`mercs_texgen::weather`, `fall == rain`), settled
  with the flight (`sheen::settle` in `build_mission`). Only wol1scn1, wol2scn1 and wol4scn1 rain, all by
  day: **no city map rains, and no night map rains**. `MERCS_SHEEN_RAIN=on` counts any flight as raining,
  for a review.
- **Shores**: the water's share a few metres (3) either way along the ground from the pixel, read at four
  points projected round it.

## The levers

- `MERCS_SHEEN=off|water|rain|wet` (unset: off, the default):
  - `water`: the open water alone;
  - `rain`: the water, and every face that faces up while the scene rains;
  - `wet`: as `rain`, and the ground within the shore's reach of water (shores and river banks).
- `MERCS_SHEEN_TUNE=strength=<x>,reach=<m>,streak=<x>,far=<m>,shore=<m>,debug=<0|1|2>` (the form of
  `MERCS_ENGINE_FX_TUNE`): `strength` 1 by default, **the second step 2**; reach 40 m; a streak tap's step
  0.02 of the screen; faded out by 400 m; shores 3 m; `debug=1` the layer red, the gate green, the water
  blue; `debug=2` the layer's weights.
- `MERCS_SHEEN_RAIN=on`: the flight counts as raining.

**The cockpit's glass is not built.** The glass is drawn in the cockpit pass, before `finish_scene` makes
this frame's bloom, so it cannot read it; it would need the previous frame's bloom bound into the
interior's pipeline (a new binding, so a pipeline variant, one frame late), and its pixels are unknown to
the composite (the glass is tested, not written, so the depth there is the world's: the world seen through
the glass already takes the sheen where it faces up). Not a few lines over the glass's own term.

## Off is today's frame

With `MERCS_SHEEN` unset nothing is made or drawn, the water's pipeline and the bloom's composite are
today's (`bloom.wgsl` is unchanged), and no other shader changes. Proven by whole frames: the release
client with the lever unset against the flown build `wr7-1-785c7d49` (`<flight-builds>\wr7-1-785c7d49`),
the same environment (his bet1scn1 flight's launch, both controller levers off), four frames a run (two
stills, the cockpit, the chase): eight frames in all, **equal to the byte** on both scenes (bet1scn1 stood in the river at the ford by day,
firing its medium lasers; bet2scn1 by night 77 m short of a street lamp, firing). Under `water` the night
scene, with no water in view, is also equal to the byte: dry ground is untouched.

## The look (stills, this PC, 1920 x 1080)

The release client's self-test in the environment of his bet1scn1 flight (`wr7-1`), both controller
levers off, a copy of the graphics file, `MERCS_BLOOM=auto`; sheets and 1:1 crops in
`<imports-share>\remake\world\world-remake-8\sheen\` (`sheet-night-seat.jpg`,
`sheet-night-chase.jpg`, `sheet-river-day-seat.jpg`, `crop-night-street-1to1.png`, `crop-night-lamp-1to1.png`,
`crop-river-beam-1to1.png`). Faults first:

- At strength 2 the street lamp's column shows the layer's jitter as a coarse grain (the quarter size's
  texels); at 1 it reads as a soft streak.
- A car's roof under a lamp takes the lamp's streak (it faces up, so it counts as wet ground).
- The chase camera in bet2scn1 stands behind a tree: that frame shows little.
- By day the sheen is a few levels (at most 12 to 18 of 255 on the river, the beam's glow on the water):
  the day's bloom is weak (strength 2, luma threshold 0.9), and the sun was not in view, so the sun's
  glint on the water was not seen.
- Not seen: a reflection on a wall or a Mech, a streak over the cockpit's frame (the cockpit's pixels are
  refused by depth, the HUD is drawn after). Not looked at: frames of a slow turn for shimmer.

By night (rain forced, strength 1) a street lamp throws an orange streak down the wet street toward the
eye, up to 89 levels over the frame without the sheen; strength 2 doubles it.

The first working build reflected one fixed reach (40 m) only: the lamps 77 m off reflected onto the
ground about 60 m off and nothing nearer, and the beam over the river not at all. The brighter of two
reaches (40 m and 10 m) and a longer streak step (0.02) are what the sheets show.

## The cost

The GPU's own timer rows (`MERCS_SELFTEST_PROFILE_GPU=on`), ms a frame. The sheen's cost is its layer's
row plus what its composite adds over the bloom's own.

**RTX 3090, 1920 x 1080** (this PC, the 4 s self-tests of the stills, 240 frames each, one run each; the
3090's rows at this size wander by 0.01 to 0.03 between runs):

| scene | choice | `bloom: sheen` | `bloom: composite` | sheen in all |
| --- | --- | --- | --- | --- |
| bet2scn1 night | off | 0 | 0.022 | 0 |
| bet2scn1 night | water | 0.025 | 0.053 | about 0.056 |
| bet2scn1 night | rain (forced) | 0.031 | 0.054 | about 0.063 |
| bet2scn1 night | wet (forced), strength 2 | 0.041 | 0.051 | about 0.070 |
| bet1scn1 river, day | off | 0 | 0.028 | 0 |
| bet1scn1 river, day | water | 0.030 | 0.052 | about 0.054 |
| bet1scn1 river, day | wet | 0.041 | 0.051 | about 0.064 |

**RTX 3090, 5120 x 1440** (bet2scn1 night, one run each): off composite 0.071; wet (rain forced) layer
0.074, composite 0.089: **about 0.09 ms**.

**GTX 960, 1920 x 1080**: the R2, the census self-tests (`census960-wr8.ps1` with two cases
added: `river`, bet1scn1 stood at the ford, and `night`, bet2scn1 by the street lamp, both turning slowly
and firing), 20 s, two repeats in reversed order (runs within 0.001 ms of each other), this lane's build
4 (the commit's code but for the enum's name), `MERCS_BLOOM=auto` against the same with the sheen:

| case | choice | `bloom: sheen` | `bloom: composite` (off 0.070 river, 0.075 night) | sheen in all | against 0.3 ms |
| --- | --- | --- | --- | --- | --- |
| river (day) | water | 0.083 | 0.131 | **0.14** | inside |
| river (day) | wet | 0.135 | 0.141 | **0.21** | inside |
| night | water | 0.071 | 0.106 | **0.10** | inside |
| night | wet, rain forced | 0.148 | 0.167 | **0.24** | inside |

Rain makes every face that faces up a candidate, so the layer's early exit is rarer and its taps run on
most ground pixels; `wet` adds the shore's four projections and taps. The worst case seen, night rain,
is 0.24 ms, inside the plan's 0.3. (An earlier build that took the normal from screen derivatives at the
scene's size cost the composite 0.17 ms more on its own: the gate is now three depth loads, only where
the layer holds light.) The bloom's own rows did not move.

## Checks

`cargo clippy --release --workspace --all-targets -- -D warnings` exit 0; the client's whole suite in
release exit 0 (1750 passed; the two timing tests alone, exit 0), its one new test
(`hardware::sheen::tests::the_sheen_reads_its_levers_and_its_shader_validates`: the levers, the block's
rows, the matrix's inverse, the view refused for the shadow map's projection, `sheen.wgsl` validated by
naga with both entries); `fleet-checks2.sh wr8-sheen sp`: 11 of 11 replays, the soak's fingerprint
`0x59a0704d2ca632d2` unchanged.

## What he picks

1. Which surfaces count as wet: `water`, `rain` or `wet` (or none: the default).
2. The strength: 1 or 2.
3. The cockpit's glass: not built (see above); say if he wants it as its own item.

## Not measured

The M2, the phone, VR's two eyes (a headset's eyes never ask for the bloom, so never for the sheen), a rain map's own fall with lights in view (wol1, wol2, wol4 are day
maps), the new lights of plan items 4 and 5 (not merged here).

## Amendment (2026-12-10, lane wr10 sheen2): smooth in motion, and the rain falling

Branch `fleet/wr10-sheen2` from `e3f3cd299`. Still behind `MERCS_SHEEN`, off by default; no `RULE`.

### What he saw

Checklist 8, bet2scn1 at night, `MERCS_SHEEN='rain'` and `MERCS_SHEEN_RAIN='on'` (his run
`fleet-e-bet2scn1-20261209-164256`): "a bit distracting in motion, probably needs to have smoothing applied
to the reflections as it currently presents some jagged level step changes that don't look great in
motion. Also we probably need to have the rainfall effect active to sell this visually."

### The cause, found before the mend (seen)

A self-test in his flight's environment (his `launch.json`, both controller levers off), bet2scn1 stood
77 m short of a street lamp: a slow walk (throttle 0.3, 18 kph) and a slow turn (turn 0.12), 60 stills a
frame apart of each, no fall drawn. A new review lever, `MERCS_SHEEN_STILLS=<name>:<word>[/<tune>];...`,
draws each still once a variant, so every candidate is turned off and on at the same moment. The sheen's
share is the variant's frame less the frame without it; its steps in time are the mean of the share's
second difference over three frames, over the region where it reflects (61,000 pixels):

| variant (walk; turn) | second difference | pixels jumping over 6 levels |
| --- | --- | --- |
| as flown | 4.14; 2.50 | 20.2 %; 8.9 % |
| no jitter | 4.17; 2.53 | 20.1 %; 9.0 % |
| eight taps, no jitter | 4.09; 2.51 | 20.0 %; 8.9 % |
| streak from the wide level | 4.04; 2.52 | 20.1 %; 9.0 % |
| tent read of the layer | 4.05; 2.45 | 20.0 %; 8.9 % |
| one reach (40 m alone) | 0.43; 0.48, but an eighth of the light | |
| **the gate off** | **1.31; 0.85** | **4.8 %; 3.0 %** |

**The steps are the composite's gate.** It took each pixel's normal from three of the depth's texels and
kept the reflection where it faced up (0.75 to 0.92): on grass, plants, leaves and the relief's small
faces the normal turns from pixel to pixel, so the reflection was cut into a jagged mask, and in motion the
mask changed every frame. With the gate off the steps fall by two thirds (but the trees take the
reflection: not a mend). The view reflected in was traced each frame (`MERCS_SHEEN_TRACE=on`): one view a
frame, no jumps. The jitter's grain at the layer's quarter size shows on the street as a honeycomb, still in
time; with no jitter and eight taps it is gone. Strips: `cause-walk-share-x5.png`, `cause-turn-share-x5.png`
(the share times five, as flown, the gate off, and eight taps with the tent, six frames in a row).

### The mend (the default under the lever)

- **The gate in the layer, softly** (`facing`, `gate=2`): at the layer's quarter size, the normal from the
  depth two texels either way on each axis, each axis taking the nearer side (an edge in front or behind
  does not bend it), kept from n.y 0.6 to 0.95 (water from 0.3 to 0.6, as before); the layer's bilinear
  read smooths what is left. The composite refuses only the cockpit and the sky, by one load of the depth.
- **The streak**: eight taps at half the step, no jitter (`taps=8`, `jitter=0`), the same length and light.
- **The layer read in a tent** of four reads (`up=1`), only where the one read holds light.

Walk 4.14 to 2.10 (20.2 % to 9.9 % of pixels jumping), turn 4.34 to 1.80 over its first 25 frames; at
strength 2 8.19 to 4.09; the roughness across the screen 2.14 to 0.61 (these with the tent on every pixel;
the tent only where the layer holds light, the default, gives back a little: with the rain falling, bet2
night, 7 frames a strip, walk 6.00 to 2.40, turn 6.92 to 2.86, where the tent everywhere gave 2.32 and
2.74). Strip `d2-walk-share-x5.png`: the share times five, as flown, the gate in the layer alone, with no
jitter and the tent, and with eight taps too. The flown form is a tune:
`MERCS_SHEEN_TUNE=flown` (or the keys `jitter`, `taps`, `up`, `gate`, `reaches`, `wide`).

### The rain falling where it is forced

`MERCS_SHEEN_RAIN=on` now also draws the rain maps' fall (wol1scn1's kind and rate, 4,200 drops in
28 x 16 x 28 m about the eye at 9 m/s) over a scene with no rain of its own (`falls::forced_rain`), with
or without the sheen. **No storm comes with it** (the lightning would light the scene he judges), so no
thunder; the wol maps' rain loops are their scene script's, not the fall's, so no rain sound comes either.
**With the lever unset no scene's weather changes.** Which night maps should rain is his, later.

### Off is still today's frame

With the lever unset, the release client against the flown build `wr9-1-ad7c5a1b` in the same
environment, four frames a run, bet2scn1 and wol1scn1: one pixel on bet2scn1 (4 levels) and a few on
wol1scn1 differ; the flown build twice is equal to the byte on both; with `MERCS_GROUND_EARLY_REJECT=off`
(ADR 0264, the session's default merged before this branch) **all 8 frames are equal to the byte**. The
difference is ADR 0264's, not the sheen's.

### The cost on the GTX 960 (1920 x 1080, by the GPU's timers)

The census self-test's night case (bet2scn1 by the street lamp, turning slowly), 20 s, two repeats in
reversed order, no refused pipeline, `MERCS_BLOOM=auto`, rain forced and no fall drawn for the sheen's rows:

| choice (night, rain forced) | `bloom: sheen` | `bloom: composite` (bloom alone 0.074, 0.075) | sheen in all | against 0.3 ms |
| --- | --- | --- | --- | --- |
| as flown (`MERCS_SHEEN_TUNE=flown`) | 0.081, 0.081 | 0.174, 0.174 | **0.18** | inside |
| mended, the tent on every pixel (first try) | 0.134, 0.135 | 0.281, 0.282 | **0.34** | over |
| **mended** (the tent only where the layer holds light) | 0.135, 0.134 | 0.170, 0.171 | **0.23** | inside |

Each figure is one of the two repeats (they agree within 0.001 ms). The eight taps and the gate in the
layer cost the layer 0.054 ms; the composite gives back what the three depth loads cost, so the mended
sheen is 0.05 ms dearer than the flown one.

**The rain's fall alone** (no sheen): the busy time (the rows' sum less the waits between submissions)
16.57 and 16.57 ms against the bloom alone's 16.54 and 16.56: **about 0.01 to 0.03 ms** (its quads sit in
the `world: fans` row, +0.008 ms, and the interior's, +0.01 ms).

### The look (stills, this PC, 1920 x 1080, from the seat)

`<imports-share>\remake\world\world-remake-10\sheen2\`: `sheet-bet2-2.5s-seat.jpg` and
`sheet-bet2-5.0s-seat.jpg` (rows: as it flies, the lever unset; rain falling and no sheen; the sheen as
flown with the fall; mended at strength 1; mended at strength 2), `strip-bet2-walk-lamp-1to1.png` and
`strip-bet2-turn-lamp-1to1.png` (1:1, seven frames in a row), `sheet-wol1-5.0s-seat.jpg` and
`strip-wol1-turn-1to1.png`. Faults first:

- The reflection is still cut where plants and trees stand in front of the wet ground; the cut is soft now
  and moves with the plants, but a grass field still shows a mottle in motion (about half the flown steps).
- At night the rain's fall is faint: thin grey lines, hard to see in the stills at the sheet's scale.
- On wol1scn1 by day the sheen drew nothing at all (no pixel differs in any variant): the day's bloom holds
  no light in that view, so shimmer by day was not seen; the sun was not in view.
- A car's roof still takes a lamp's streak (it faces up).

### Not measured

The M2 and the phone; VR; a flight; the replay of his flight (the stills fly the same street in his
flight's environment instead); `wet` and `water` after the mend on the 960 (the gate's change touches every
choice; `rain` with rain forced is the dearest case measured).

## Amendment (2026-12-11, lane wr12 sheen3): the sheen fitted to the screen's pixels under a tree

Branch `fleet/wr12-sheen3` from `fe56f47c6`. Still behind `MERCS_SHEEN`, off by default; no `RULE`. **The
cause is found; the mend is a tune he can look at (`MERCS_SHEEN_TUNE=fit=1`), not the default**: after two
tries it ends the reflection at the leaves' edges but leaves a flicker of its own inside the canopy.

### What he saw

Checklist 9, block 12, bet2scn1 at night, `MERCS_SHEEN='rain'; MERCS_SHEEN_RAIN='on'` (his runs
`fleet-e-bet2scn1-20261210-203913`, strength 1, and `-204243`, strength 2): "if a tree is present over an
area that sheen would otherwise be displaying upon, it seems to be a bit muddied up, I suspect that the mask
is at a lower resolution than it perhaps needs to be for native resolution or something similar to this.
adds an odd pixelated shimmer to the sheen-lit screen regions."

### The cause, found before the mend (seen)

Self-tests in his flight's environment (his `launch.json`, the roots of `wr11-1` as the launcher's dry run
sets them, both controller levers off, 1920 x 1080), bet2scn1 stood 77 m short of a street lamp with a
tree's canopy between the eye and the lit street: a slow walk, a slow turn and a stand, twelve stills a
frame apart of each, every variant drawn at the same moment (`MERCS_SHEEN_STILLS`).

- **The sizes** (`MERCS_SHEEN_TRACE=on` now says them once): the frame and its depth 1920 x 1080; the glow
  (the bloom's quarter) 480 x 270; the wide glow (its eighth) 240 x 135; **the layer 480 x 270**.
- **The layer at a quarter is the fault.** Each of its texels is drawn from one pixel of the depth (the
  middle of its four by four), and sheen2's gate by the surface's normal is drawn into it. Behind a canopy
  a texel whose pixel is a leaf is dark and one whose pixel is the street is lit, so the composite's
  bilinear read cut the reflection into blocks of four by four pixels, laid the street's light over the
  leaves beside it, and, as the leaves crossed the texels' pixels in motion, the blocks changed every
  frame. Share of the sheen times five, the right lamp's tree, six frames of the turn:
  `cause-turn-tree-share-x5-flown-fitted-fit2-full.png` (rows: as flown; fitted, build 3; fitted over three
  by three; the layer at the whole size). **Drawn at the screen's whole size** (`full=1`, a target made for it, a diagnostic)
  the blocks are gone and the reflection ends at the leaves' edges: his guess was right.
- **The depth is not at fault**: the flown composite gate at the screen's size (`gate=1`) cuts the
  reflection at every leaf's edge, so the leaves write the depth.
- **Standing**, the share of the sheen hardly changes from frame to frame with any variant (its steps in
  time 0.08 to 0.13 levels by the middle lamp's tree): the shimmer is the motion's.

In a box over the right lamp's tree (the street there: the pixels the full-size gate lights; the leaves:
those it refuses that the ungated layer lights), the turn, twelve frames, the sheen's share in levels:

| variant | on the street | on the leaves | its steps in time on the street |
| --- | --- | --- | --- |
| as flown (`fit=0`) | 14.86 | 2.87 | 2.10 |
| fitted (`fit=1`) | 16.22 | 1.86 | 1.59 |
| the layer at the whole size (`fit=0,full=1`) | 15.69 | 1.01 | 1.91 |
| the flown gate at the screen's size (`gate=1`), for scale | 17.18 | 0.00 | 1.51 |

### The mend tried (a tune, not the default)

- **The composite fits the layer to its pixels** (`fit=1`): it takes the layer's two by two texels about
  the pixel, each as far as the surface it was drawn from lies at the pixel's own height about the eye
  (within half a metre, nothing past a metre and a half, more past 50 m: `tol`), and their mean. The
  layer's alpha carries that height (the water's share there was read only by the flown gate). A leaf in
  front of the street takes none of the street's texels; the street takes the street's alone.
- **A texel is drawn from the farthest of four of its pixels** (`pick=1`), two apart, the sky and the
  cockpit left out: the ground behind the leaves wherever they leave a gap, so the layer does not blink as
  the leaves cross its one pixel.
- The default stays the flown form (`fit=0`); `fit=1` is the mend; `fit=2` takes three by three texels in a
  tent (softer, dearer); `full=1` draws the layer at the whole size (the right version, too dear: below).

A second try, refusing a texel whose pixel has another surface far behind it at its side, changed nothing
seen and moved the flown form's frames by a level on a few pixels (the shader's shape); it was taken out.

### What is left (faults first)

- **Soft speckles of light inside the canopy**, a few pixels across, along the brightest column of the
  lamp's streak, changing from frame to frame as the Mech turns (`zoom-canopy-4x.png`, `strip-turn-tree-1to1.png`):
  where the flown sheen laid a haze over the leaves, the fitted one lights a few leaves. Inferred, not
  separated: leaves within the height's reach of the street's texels, or leaf texels the coarse gate reads
  as facing up. Two tries; not mended.
- **Over the whole screen the sheen's steps in time rise** (the mean second difference of its share over
  three frames, where it reflects: the turn 2.65 as flown, 4.49 fitted, 4.30 at the whole size; the walk
  2.53, 3.73, 2.84). Part is right: a lamp post's hole in the streak is now its own width and moves with it
  (`cause-lamp-post-share-x5.png`), where the flown one was a blurred band that blinked. Most of the rise is
  in the canopies before the lamps (`steps-in-time-walk-flown-fitted.png`): the speckles above. So the
  fitted form is not the default: he judges it from the seat.

### Off is still today's frame; the flown form is the flown frame

- `MERCS_SHEEN` unset: the release client against the flown build `wr11-1-2bfa78f4` in the same
  environment, four frames a run (two stills, the cockpit, the chase): **bet2scn1 (the last build), wol1scn1
  and bet1scn1 (build 3, the same code with the lever unset), 12 of 12 frames equal to the byte**.
- `MERCS_SHEEN=rain`, `MERCS_SHEEN_RAIN=on`, the tune at the flown form (`fit=0`, the default), against the
  flown build's sheen: **24 of 24 stills of the walk and the turn equal to the byte** on bet2scn1 (and the
  24 without the sheen). The second try, in the shader, had moved a level on three or four pixels a frame:
  taken out for that too. (The cockpit and chase frames at the end of these long runs of stills are a frame
  apart between any two runs, the flown build's with itself not tried: not a proof either way.)

### The cost

The GPU's own timer rows, ms a frame; the sheen's cost is its layer's row plus what its composite adds over
the bloom's own (0.075 on the 960).

**GTX 960, 1920 x 1080** (the R2, the census's night case: bet2scn1 by the street lamp, turning slowly; 20 s,
two repeats in reversed order; rain forced, no fall; `MERCS_BLOOM=auto`):

| choice | `bloom: sheen` | `bloom: composite` | sheen in all | against 0.3 ms |
| --- | --- | --- | --- | --- |
| as flown (`fit=0`, the default) | 0.134, 0.134 | 0.171, 0.170 | **0.23** | inside |
| fitted (`fit=1`) | 0.175, 0.175 | 0.212, 0.211 | **0.31** | 0.01 over |
| fitted over three by three (`fit=2`, build 3) | 0.181, 0.182 | 0.345, 0.345 | 0.45 | over |
| the layer at the whole size (`fit=0,full=1`, build 3) | 0.881, 0.882 | 0.191, 0.192 | 1.00 | over |
| the lever unset, this client (build 3) / the flown build | none | 0.075 / 0.075 | busy 16.58, 16.58 / 16.56, 16.57 | |

**RTX 3090, 5120 x 1440** (this PC, the same act as the stills, 6 s, two runs each way, order reversed):
the flown form (the default) layer 0.049, 0.058 and composite 0.071, 0.084: **0.04, 0.06**; fitted
(`fit=1`) layer 0.074, 0.073 and composite 0.096, 0.100: **0.09, 0.09** (the bloom's own composite 0.080,
one run of build 3; the 3090's rows here wander by about 0.02 between runs).

### Not measured

The M2 and the phone; VR; a flight; the replay of his flight (the stills stand where sheen2's did, in
his flight's environment); `wet` and `water` on the 960; the speckles' cause.

## Amendment (2026-12-12, lane wr13 sheen4): the layer kept to the ground

Branch `fleet/wr13-sheen4` from `7caa5b8ba`. Still behind `MERCS_SHEEN`, off by default; no `RULE`. **A new
tune, `MERCS_SHEEN_TUNE=fit=3`, for him to fly beside `fit=1`**; the default stays the flown form (`fit=0`).

### What he saw

Checklist 10, line 10.1, bet2scn1 at night, `MERCS_SHEEN='rain'; MERCS_SHEEN_RAIN='on';
MERCS_SHEEN_TUNE='fit=1'` (his run `fleet-e-bet2scn1-20261211-215125`, the build `wr12-1-f1420375`, 1920 x
1080 by its own log, not 5120 x 1440): "this is better, but we still seem to get odd illuminated squares on
the screen that shift around over trees when a light is in the scene, worse when the light is in front, but
still present to some degree when the light is behind". His screenshot: soft squares of the lamp's light a
few pixels across on the canopy of the tree before the lamp, and a dark band with stepped edges on the lit
street at the foot of the van beside it.

### The cause, found before the mend (seen)

Self-tests of the flown build in his flight's environment (his `launch.json`, equal to the launcher's dry run
for `wr12-1-f1420375` but for the run folder; both controller levers off), stood where his flight's log puts
him (the eye at (203.3, 677.5) m, 7.2 m up, looking down the street at the lamp): his picture again, the
squares and the van's band (`MERCS_SHEEN_STILLS`, every variant at the same moment). In 1:1 crops of the
canopy (`<imports-share>\remake\world\world-remake-13\sheen4\`):

- the sheen off: no squares (not the bloom's glow, not the lamp's);
- `fit=0` (the flown form): the 4 x 4 haze of checklist 9;
- `fit=1` (his): the squares, as in his screenshot;
- the layer at the whole size (`full=1`), and the flown gate a pixel at a time (`gate=1`): **leaf pixels
  lit one by one**. So the leaves themselves pass every gate by the surface's normal: seen from the cockpit,
  7 m up, a canopy's top is a field of leaves that face up. At the layer's quarter size each texel drawn from
  such a leaf holds the lamp's streak, and the fitted composite lays it on the leaf pixels at its height:
  squares of a texel's size that move with the leaves. Turned away (the lamp behind, the next lamp ahead) the
  same, under that lamp: his "still present when the light is behind".
- The van's band is the fitted gather's too: texels drawn from the van's side (refused by the gate, so black)
  lie within the height's reach of the street at its foot and darken the street pixels beside it, a texel at
  a time.

### The mend (`fit=3`, `sheen_kept.wgsl`)

- **The layer kept to the ground** (`layer_kept`): `fit=1`'s layer, its gate times a test of whether the
  surface goes on. Eight probes along the surface (75 cm out across the view and along it, 30 cm on the
  diagonals) are projected and read from the depth; where one that nothing hides sees a point below the
  surface by more than 10 cm (gone by 30; more past 50 m), or the sky, the surface is not wet ground. A leaf,
  a car's roof, a sign's top face up as the street does, but the eye sees the ground below them past their
  edge. A texel refused is marked as drawn from no surface.
- **The composite kept** (`composite_kept`): `fit=1`'s two by two gather by height, its sum over at least
  half a texel's weight (a lone texel gives its light in proportion), and the pixel refused where its own
  surface faces sideways (the depth a pixel either way, the nearer side on each axis; n.y 0.2 to 0.5): a
  van's side at the street's height takes none of the street's light.
- **Its own module**: `sheen_kept.wgsl` is compiled after `sheen.wgsl` into a second module with two new
  entries; the flown entries are built from `sheen.wgsl` alone, unchanged. The pipelines are made on the
  first frame that asks for `fit=3`.

A first try (four probes, the height tolerance of 50 cm as the depth below, the gather's plain mean) left hard
squares on the canopy: from 7 m up a canopy's probes land on other leaves a little below; the depth's
threshold went to 10 cm and the gather took its floor.

### The look (seen; the flown build's stills and this lane's build 2, his place, 1920 x 1080)

Over the canopy before the lamp (box 520,370 460 x 200, the leaves' mask: the green pixels of the frame
without the sheen, 16,348 pixels), lit pixels (over the frame without the sheen by 6 levels; by 20):

| variant | lit | bright |
| --- | --- | --- |
| as flown (`fit=0`) | 4507 | 1500 |
| his (`fit=1`) | 3212 | 1319 |
| **kept (`fit=3`)** | **462** | **138** |

The van's dark band and its steps are gone: the street is lit to the van's edge (`mend-van-zoom3-off-f1-f3.png`;
the canopy `mend-canopy-zoom3-off-f1-f3.png`, 1:1 `canopy-1to1-off-fl-f1-f3.png`). Faults first:

- **The pavement beside a kerb loses its sheen**: in the 1:1 crop the pavement left of the tree takes almost
  none under `fit=3`, where `fit=1` lit it. Inferred, not instrumented: a probe past the kerb's edge sees the
  road below by more than the 10 cm, so a band about 75 cm wide along the kerb's top is refused. Not mended.
- Single pixels of light remain on a few leaves.
- Over the whole reflecting region the sheen's mean share in the turn is 14.9 levels against `fit=1`'s 16.8.
- A car's roof is refused (no streak on it).

**Steps in time** (the mean second difference of the sheen's share over three frames where the flown form
reflects, 12 frames a frame apart): the turn 3.13 as flown, 5.12 `fit=1`, **3.63 `fit=3`** (pixels jumping
over 6 levels 14.6, 15.9, **10.6 %**); standing 0.28, 0.26, **0.12**. Strip of the turn:
`d2-strip-turn-canopy-1to1.png`. Nobody has seen it move in a flight.

**His lamp behind** (turned to 047, the next lamp ahead with a tree under it; box 800,370 260 x 140, a
dark canopy, its mask 1827 pixels): lit pixels as flown 130, `fit=1` 110, **`fit=3` 1**; the street through
the canopy's gaps lit in the leaves' own shapes, three specks left (`mend-behind-zoom2-off-fl-f1-f3.png`).

### The cost (the GPU's timer rows)

**GTX 960, 1920 x 1080** (the R2, the census's night case, bet2scn1 by the street lamp turning slowly, 20 s,
two repeats in reversed order, rain forced, no fall; the bloom's own composite 0.074, 0.074):

| choice | `bloom: sheen` | `bloom: composite` | sheen in all |
| --- | --- | --- | --- |
| as flown (`fit=0`, the default) | 0.134, 0.134 | 0.170, 0.170 | **0.23** |
| `fit=1` | 0.177, 0.177 | 0.211, 0.211 | **0.31** |
| **`fit=3`** | 0.217, 0.216 | 0.249, 0.249 | **0.39** |

Inside the brief's 0.45. The first try cost 0.33.

### Off is still today's frame; the flown forms are the flown frames

- `MERCS_SHEEN=rain`, `MERCS_SHEEN_RAIN=on`, the flown build against this lane's build 2 (the commit's code),
  the same act and environment, 24 stills each (12 standing, 12 turning) of the sheen off, the default
  (`fit=0`) and `fit=1`: **72 of 72 equal to the byte**. The flown entries are compiled from `sheen.wgsl`
  alone, which this amendment does not touch.
- `MERCS_SHEEN` unset: not proven by a run on three scenes (the GPU's queue tonight); nothing of the sheen
  is made or drawn without it, and `bloom.rs` changes only inside the sheen's branch.

### Checks

`cargo clippy --release --workspace --all-targets -- -D warnings` exit 0; `cargo fmt --all --check` exit 0;
the client's whole suite in release (sixteen threads) exit 0, 1704 passed, its one sheen test gaining rows
(`fit=3` read, the kept rows told fit 1, every other fit's rows as they are, the kept module validated with
both new entries); `fleet-checks2.sh wr13-sheen4 sp` on `41792a185`: 11 of 11 replays, the soak's
fingerprint `0x59a0704d2ca632d2` unchanged.

### Not measured

The 3090 at 5120 x 1440 (he flew at 1920 x 1080); a walk past the tree (only the stand and the turn); the
M2 and the phone; VR; `wet` and `water` under `fit=3`; a flight.

## Flight default after checklist 11 (2026-12-12)

Checklist 11 E5 approves the ground filter tested twice on bet2scn1. Enhanced now uses the
`rain` choice with `fit=3` when no choice is given. This reflects bloom on water and on wet ground
during rain. The review override that made it rain on bet2scn1 stays off. Classic has no default
sheen. Explicit choices retain their existing tuning, including `MERCS_SHEEN=off` for the
previous default. Reflections can still drop out at a kerb.

## Foliage during a destruction pulse · 13 December 2026

A low leaf can face upward and sit inside the height tolerance of the reflected
ground. A strong destruction pulse then produces broken pieces of a vertical
streak on the visible plants. The depth probes alone do not establish what
material the camera sees.

Enhanced wet ground with fit 3 now carries a plant marker from the visible
fragment. Alpha-tested gaps keep the soil behind them. The foliage pass and
the instanced low cover and cutouts write zero, exposed opaque surfaces write
one, and water over opaque surfaces uses one minus half its coverage. The
water RGB blend is unchanged. SMAA keeps the centre sample's surface tag at
mixed edges. The layer skips plant candidates and scales the reflected light
by the square of the open fraction of its four taps. At full resolution the
composite reads the scene and rejects reflection on a visible plant. It
screen-blends ordinary bloom everywhere into the other existing frame texture
and restores opaque alpha. No extra scene-sized allocation or draw is needed.

The old filter remains available with `MERCS_SHEEN_FOLIAGE=off`. Dry scenes
and the water-only mode keep the earlier encoding and in-place composite.
The flash envelope, light radius, ordinary bloom, grass density, shadows and
simulation did not change.

For a repeatable GPU comparison use the Enhanced client self-test on
`wol1scn1` with the real texture cache, dressing, the GPU world and bloom.
Use `MERCS_SELFTEST_DEATH_CARD=60,32,33,9,24` and
`MERCS_SELFTEST_DEATH_PULSE=on`. This stages a visual destruction flash
six metres above the base of the death card, twelve ticks into the first
pulse. The existing pulse tune can pin seed and tonnage. Capture both
foliage settings and the same views with sheen off. Compare the reflection
below the flash independently from the halo. The coverage regression uses
a synthetic plane and checks both full leaves and one-pixel blades, gaps,
water, dry ground and preserved bloom. No archive is needed for that test.
