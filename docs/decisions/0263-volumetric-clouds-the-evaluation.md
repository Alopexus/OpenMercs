# ADR 0263: volumetric clouds, the evaluation (Enhanced, behind a lever, off)

Status: **Proposed (an evaluation; off by default)** (2026-12-09, lanes wr9-clouds and wr9-clouds2, branch
`fleet/wr9-clouds` from `af8ca8a6a`). Nothing he flies changes: with the lever unset, and under every value it
had before, the frames are build `wr8-1-a2e087d1`'s to the byte and the default sky's shader text is unchanged.
No `RULE`, nothing in the simulation. **He decides whether the look beats the sheets enough to carry the cost.**

## The plan's words

The go-live plan (design plan, section 1, "Volumetric clouds: evaluate"): "Port the
march at quarter resolution with reprojection behind `MERCS_SKY_CLOUDS=volume`, on two scenes with different
skies. Time it with the GPU's own timers on the 3090 at 5120x1440, the GTX 960, and the M2 Mac. Stills from
the seat beside today's sheets." Budgets: "0.5 ms on the 3090 at his resolution, 1.5 ms on the 960 at 1080p,
and off by default on the phone." He decides: "Whether the look beats the sheets enough to carry the cost,
after the stills."

## What was built

`MERCS_SKY_CLOUDS=volume` (`sky_modern.rs`: `CloudTechnique::Volume`) draws the modern sky's **low layer** as
a volume; the two upper layers stay sheets, as under `march`. The technique is outback-australia's quality 0
(`roadkit/life/clouds/`); the code is new WGSL for wgpu 26 (`hardware/sky_volume.wgsl`, `sky_volume.rs`,
`sky_volume_composite.wgsl`):

1. **The march** (compute, its own GPU timer row `world: the clouds' volume (march and resolve)`, ahead of the
   world's pass): one ray a 4 x 4 block of the view's pixels, jittered over the block from frame to frame (an
   R2 sequence), **32 steps** through the layer's slab (its base and thickness the modern sky's low layer's),
   and where a step finds cloud **2 steps towards the sun**, each 1.8 times the last, the first sized so the
   two reach 0.95 of the layer's thickness, their cover read in one tap (the pattern's first octave). Its
   result (the lit colour, its alpha and the cloud's mean distance) goes into a quarter-size RGBA16F image.
2. **The resolve** (the same compute pass): last frame's result taken where the same cloud stood then (the
   ray's point carried back by the eye's and the wind's movement since, and last frame's view), clamped to
   this frame's 3 x 3 neighbourhood, blended 0.88 to 0.12, into one of two quarter images (ping-pong).
3. **The composite**: the modern sky's own draw, at full resolution, where the world left the depth clear, with
   a pipeline of its own whose shader is `sky_modern.wgsl` with the march's one call replaced by the volume's
   (`composite_source`): the resolved image read by a **5-tap Catmull-Rom filter** (a bilinear tap left the
   blocks' stair along a cloud's edge), over the upper layers, under the sun's disc, the haze, the distant
   range, what falls and the fog, as the slab is.

**The shape**: the cover is the sheets' heaped layer's own pattern (two octaves of the modern sky's noise
image, at the same place), so the volume's clouds stand where the sheets' stand and the same mission reads
as the same weather; a 128-cubed Perlin-Worley shape volume carves it (taller where the cover is fuller, a
rounded profile up the cloud), a 32-cubed cell-noise detail volume erodes the edges. Both are baked on the
device by compute when the volume is first asked for: 135 to 152 ms on the 3090, 86 ms on the 960 (waited, in
the log). **The light** is the sky's: the key light (two Henyey-Greenstein lobes, three octaves of scattering
and a fourth, the **lift**, 0.3, for the key light scattered many times that reaches a thick cloud's base), the
clouds' ambient, a storm's grey and the lightning's flash, as `cloud_light` gives the sheets theirs.

**Nothing of it exists unless the lever asks**: the pipelines, volumes, images and buffers are made on the
first modern sky recorded with the volume; the default's shader text, its block and its pipeline are
untouched. **One view a pass** takes the volume (its history is one view's); a second view in the same pass
(a second eye, a mirror) draws the march. **Memory** at 5120 x 1440: 29.55 MB (the shape volume 8.00, the
detail 0.12, the noise image's copy 0.33, the quarter images 21.09); at 1920 x 1080 about 11.9 MB.

**Levers** (read once): `MERCS_SKY_VOLUME_STEPS` (32), `MERCS_SKY_VOLUME_LIGHT` (2),
`MERCS_SKY_VOLUME_BLOCK` (4; 2 to 8), `MERCS_SKY_VOLUME_LIFT` (0.3), `MERCS_SKY_VOLUME_HISTORY=cubic` (the
resolve's history read by the Catmull-Rom filter too), `MERCS_SKY_VOLUME_DETAIL=off`,
`MERCS_SKY_VOLUME_RESOLVE=off` (the march drawn as it is), `MERCS_SKY_VOLUME_BLEND` (0.12),
`MERCS_SKY_VOLUME_EXTINCTION` (4e-4 a world unit); and (lane wr9-clouds3, below) `MERCS_SKY_VOLUME_DECK` (1),
`MERCS_SKY_VOLUME_DECK_FALL` (0.15), `MERCS_SKY_VOLUME_BELLIES` (1), all three only where the weather has a
deck, and `MERCS_SKY_VOLUME_PROBE=on` (one ray read back and said once).

## The scenes

Picked from the weather table (`crates/mercs-texgen/data/sky-weather.csv`): **out1scn1**, day, clear air, low
cover 0.60, no deck (the bright broken-cloud day); **wol1scn1**, day, rain, low cover 0.90, deck 0.55, fog
complete at 0 m (the overcast). The dusk maps (gra1, gra3, gra4) carry no low layer (cover 0): the volume
would draw nothing there.

## The unset proof

Each build the stills and timings ran (`949822a19`, then the final code) against `wr8-1-a2e087d1`, the
launcher's environment from its dry run on each scene, both controller levers off, 5120 x 1440, the same
self-test (standing, the torso raised 2.5 s, a turn at 5.6 s): every frame a run writes (the stills at 3 s and
5 s, the seat's and the chase camera's end frames) compared whole in RGB. **Unset: out1scn1 and wol1scn1 4 of
4 frames equal each; `MERCS_SKY_CLOUDS=march`: out1scn1 and wol1scn1 4 of 4 equal each; the greatest
difference 0**, for `949822a19` and again for `cbc5cc8c0` (`march` against unset differs by up to 105: the
lever took). For the last commit `c891f608d` (the history read made a lever) only out1scn1 unset was taken
(4 of 4 equal); that change is inside the volume's own shader and block. The default sky's shader text is unchanged (the volume's test asserts it).

## The figures

GPU per-pass timers (`MERCS_SELFTEST_PROFILE_GPU=on`), the first 3 s left out. **The volume's cost** is its
own row plus the change of the sky's row (the composite replaces the low sheet's reads).

**The GTX 960 at 1920 x 1080** (the R2, `census960`'s `out1` and `wol1`: standing at the spawn, looking
ahead, 20 s; two repeats, the second in reverse order; each build against itself unset; the two repeats'
spread in brackets, ms):

| Build and setting | out1: volume row | out1: sky row | **out1 added** | wol1: volume row | wol1: sky row | **wol1 added** |
| --- | --- | --- | --- | --- | --- | --- |
| unset (each census) | none | 0.454 (0.002) | | none | 0.960 (0.002) | |
| `949822a19`: 48 steps, 4 light | 1.987 (0.001) | 0.382 (0.001) | +1.91 | 1.405 (0.001) | 0.848 (0.001) | +1.29 |
| b: 48, 4 (the light march's reach kept, one tap) | 1.868 (0.000) | 0.428 (0.001) | +1.84 | 1.375 (0.002) | 0.921 (0.001) | +1.34 |
| b, try 1: 32 steps, 2 light | 1.064 (0.000) | 0.428 (0.001) | **+1.04** | 0.695 (0.000) | 0.921 (0.000) | **+0.66** |
| b, try 2: 8 x 8 blocks | 0.652 (0.000) | 0.428 (0.001) | +0.63 | 0.487 (0.000) | 0.920 (0.001) | +0.45 |
| b, both | 0.349 (0.001) | 0.428 (0.001) | +0.32 | 0.249 (0.000) | 0.920 (0.001) | +0.21 |
| `cbc5cc8c0` (try 1, the history cubic) | 1.075 (0.001) | 0.428 (0.001) | +1.05 | 0.706 (0.000) | 0.921 (0.001) | +0.67 |
| `cbc5cc8c0`, 8 x 8 blocks | 0.350 (0.000) | 0.428 (0.001) | +0.32 | 0.251 (0.000) | 0.921 (0.001) | +0.21 |

**The default (try 1) is inside the 960's 1.5 ms on both scenes: +1.04 and +0.66 ms.** The history's cubic
read costs 0.011 ms there (the last row against try 1); the default reads it bilinear (below).

**The 3090 at 5120 x 1440** (the self-test on out1scn1, standing at the spawn looking ahead, 14 s; one run a
GPU lock; ms):

| Build and setting | Volume row | Sky row | Added |
| --- | --- | --- | --- |
| unset | none | 0.171 | |
| `949822a19`, two runs | 0.647 (0.626, 0.668) | 0.140, 0.149 | +0.62 |
| `949822a19`, steps 24 | 0.408 | 0.153 | |
| `949822a19`, light steps 2 (the old, shorter reach) | 0.493 | 0.139 | |
| `949822a19`, light steps 0 | 0.307 | 0.120 | |
| `949822a19`, resolve off | 0.552 | 0.129 | |
| `949822a19`, detail off | 0.568 | 0.146 | |
| b: 48, 4 | 0.598 | 0.157 | |
| **b, try 1: 32 steps, 2 light (the default)** | **0.379** | 0.167 | **+0.38** |
| b, try 2: 8 x 8 blocks | 0.291 | 0.171 | +0.29 |

The final code's default runs the same shader paths as b's try 1 (the history's cubic read is a lever, off), so
b's try 1 rows are its figures on both machines. The 3090's rows are one run each but the first build's two
(the 3090's pairs for the final code were stopped to give the GPU lock to the unset proof).

**Where the time went** (`949822a19`, 0.626 ms): the light march about half (light steps 0: -0.319), the
steps through the layer about a third (halved: -0.218), the resolve 12 % (-0.074), the detail volume 9 %
(-0.058). With the torso raised (more sky in the view, the stills' runs): `949822a19` 0.776, the default 0.378,
8 x 8 blocks 0.276. **The default is inside the 3090's 0.5 ms**, standing and raised. For comparison, today's
`march` costs the sky row 1.317 ms on the same raised view (against 0.193 unset): the volume is cheaper than
the lever it sits beside.

**Not measured**: the 3090's wol1 rows (its self-test there ends before the profile settles); the M2 Mac
(asleep with him); a flight's frame time (the rows are per pass, not the frame's total).

## What the stills and the pans show

Sheets on the share, `<imports-share>\remake\world\world-remake-9\clouds\`: `out1-seat.jpg`,
`out1-chase.jpg` (today's sheets, `march`, the volume; the same camera), `out1-overhead-1to1.png`,
`out1-horizon-1to1.png`, `out1-pan-35-1to1.png` (mid-turn: today's sheets, the bilinear history, the
cubic), `out1-pan-nextframe.png`, `wol1-seat.jpg`, `wol1-chase.jpg`, `wol1-overhead-1to1.png`.

- **out1scn1**: the volume draws heaped cumulus with white lit tops and shaded bases where the sheets draw
  thin streaks and `march` a grainy slab, in the same places; from the seat and the chase camera alike.
- **Faults, in order**: (1) **soft**: a quarter image, each ray jittered over its block and resolved into the
  same texel, so the block is box-filtered; the edges read a few pixels wide at 5120. (2) **Mid-turn smear**
  (the pan, about 45 degrees a second): the clouds smear along the turn with banded vertical edges, the
  bilinear history read again each frame; the cubic read (`MERCS_SKY_VOLUME_HISTORY=cubic`) smears less but
  lays a diamond lattice of grain over them, so it stays a lever. (3) **Near the horizon** the clouds flatten
  into smeared panels (32 steps along a long, grazing path). (4) A few short vertical streaks under the bases.
- **Mended tonight**: the stair (the composite's Catmull-Rom: the stair measure, the mean second difference of
  luma down the frame at each phase of the 4-pixel block, max over min, 1.07 before, 1.03 after, today's
  sheets 1.02); the **grey-lavender cast**: measured, the volume's bases took the scene's colours exactly as
  the sheets do (bases (83, 83, 161) against the sheets' darkest (85, 85, 167), the same chromaticity), but an
  opaque base lit by the sky-tinted ambient alone reads lavender; the lift brings the key light's colour into
  it (saturation of the bases 0.48 to 0.37, of the tops 0.27 to 0.15; lift 0.8 flattens the shading).
- **wol1scn1 (the overcast): the volume draws nothing he would see.** Its frames differ from today's sheets
  by at most 8 of 255 over the whole sky (the resolve off: 9), where `march` draws a visible grey deck and
  today's sheets nothing either. Seen: the sky stays the fog's flat olive. Inferred, not proven (the run with
  ten times the extinction was not taken): a 0.9 cover shades itself, so the key light hardly reaches the
  bases and they take the ambient, which on wol1 is mostly the fog's colour (the horizon term), the tone of
  the fogged sky behind; the slab reads brighter because its light sample is thin. An overcast needs the
  deck's underside lit some other way (the ground's bounce, a floor on the bases' light); not tried. (Lane
  wr9-clouds3 found and mended it: the next section.)

## The overcast mended (lane wr9-clouds3)

**Seen, not inferred.** The volume did draw on wol1scn1: an opaque deck, a little darker than what lies behind
it, at the tone of today's sheets' own 0.9 deck, and flat. The sky's box above the horizon from the seat
(5120 x 1440, `x 0..1900, y 120..420` of the still at 3 s, mean RGB and the spread of luma): today's sheets
(117, 117, 80), sd 2.0; the volume (120, 120, 86), sd 1.9, at most 8 from the sheets; the volume with the
extinction at 0 (so what lies behind it, the middle sheet and the sky) (129, 130, 93); `march` (132, 132, 97),
sd 5.0. The extinction moved it as self-shadowing would: a tenth (143, 144, 111), ten times (111, 111, 75), the
ambient's floor; the lift at 4 (182, 184, 152).

`MERCS_SKY_VOLUME_PROBE=on` (new) runs the march once more at 4.5 s and reads one ray back (the view's middle, a
sixth down). On wol1: **cover 1.0000** (the cover's step at 0.9 is whole everywhere), the column's optical depth
35.7, the optical depth towards the light at the first cloud 17.2, six steps to a transmittance of 0.018; the
key light's energy 0.204 (nearly all of it the lift), the ambient's 0.508; ambient (0.41, 0.38, 0.10), key
light (0.80, 0.86, 0.51), the weather's deck 0.55. The lit colour (0.191, 0.187, 0.117) after the storm's grey:
**three parts in four the ambient**. Two causes: (1) the single scattering of the key light is gone at an
optical depth of 17, so the base takes the ambient, the tone of the fogged sky; (2) the cover's step throws the
weather pattern away at 0.9, so nothing varies across the deck: one even slab. The fog on the composite is not
it (the fog's layer is 0.026 of the fog's distance high: under a tenth of the colour at the probe's elevation).

**The mend**, only where the weather has a deck (its `storm`, the weather table's deck: 0.55 on wol1, 0 on
out1), so a day of broken cloud draws as before:

- **The deck's light**: the key light and the sky's, let down through the deck by a two-stream transmission,
  `1 / (1 + k od)` with `od` the light march's optical depth, times `MERCS_SKY_VOLUME_DECK` (1) and the deck;
  `k` is `MERCS_SKY_VOLUME_DECK_FALL` (0.15). `DECK=0` gives the earlier build's frame on wol1 to the byte.
- **The bellies**: the pattern itself thins the deck where it is low and thickens it where it is high (0.25 to
  1.75 of the density, in the march and the light march alike), so thin patches light up and bellies darken;
  `MERCS_SKY_VOLUME_BELLIES` (1; 0 the even slab).

wol1 after: the box (143, 143, 109), **sd 7.4** (before 1.9; `march` 5.0), the probe's lit colour (0.311,
0.306, 0.198). Seen on the sheets (`wol1-seat-c3.jpg`, `wol1-overhead-1to1-c3.png`): a lit grey deck with soft,
broad bellies, brighter than the sky's tone; the bellies are the pattern's scale, larger and softer than
`march`'s ripples. **out1scn1 keeps its look and cost**: the volume of this build against the last (`c891f608d`), the same self-test, 3 of 4 frames equal to the byte, the fourth (the still at 3 s) 2 pixels by 1 of 255. Its volume row on the 3090 at 5120 x 1440, standing, two runs each way: this build 0.373 and 0.327 ms (spread 0.046), the last 0.384 and 0.375 (0.009); the sky row 0.163, 0.144 against 0.166, 0.163. The GTX 960 was not timed again (the march's text changed: a division a cloudy step, and branches taken only on a deck or under the probe). **The unset proof on this build** against `wr8-1-a2e087d1`: unset and `march`, out1scn1 and wol1scn1, 4 of 4 frames equal each, the greatest difference 0. Checks: the client suite 1758 passed, 0 failed; clippy release all targets and fmt exit 0.

**The horizon's flat panels (out1; inferred, not tried)**: the march's path is clamped to eight thicknesses,
so under about 7 degrees a ray's 32 steps are 15,000 units each and one step's opacity is about 0.95 (`1 -
exp(-0.5 x 4e-4 x 15000)`): the cloud is decided by one sample, on or off, and the clamp stops the ray in the
lower part of the layer, under the domes. Hence flat panels with hard, near-level edges. A mend would scale
the extinction a step down at grazing angles (a softer, filtered density) or spend the steps over a shorter,
unclamped stretch; not tried. The pan (part 2 of the lane's brief) was not reached.

## What is not built

- **VR's two eyes**: one view a pass takes the volume; a headset's second eye draws the march. Two eyes would
  need a history each (the quarter images twice) and two marches, about twice the row; reprojecting one eye's
  march into the other is the cheaper road and is not tried.
- **The phone**: nothing is built for Android. The march is a compute pass with RGBA16F storage images and 3D
  textures; a tile GPU would want 8 x 8 blocks and fewer steps, and the plan keeps it off there.
- **A full-resolution history** (the mend for the softness and the smear: each frame's ray writes its own
  pixel of the block and the rest are reprojected): about 60 MB at 5120 x 1440 and a full-resolution resolve.
- **Cloud shadows on the ground**, the **drop sequence through the layer** (the march is written for the case
  seen from below), and the upper layers as volumes.

## The question for him

Whether heaped cumulus over the sheets' streaks is worth about 0.4 ms of the 3090 at his resolution and
about 1 ms of the 960 at 1080p, soft as it is and smeared in a fast turn. If yes, the next session builds the
full-resolution history (the softness and the smear) and the horizon; if no, the lever stays off and costs
nothing.

## Amendment (2026-12-10, lane wr12-clouds4): his notes as candidate levers, the peaks in the cloud

**His words.** Checklist 8 (2026-12-09), the volume on `out1scn1`: "clouds could be a bit less flat along the
undersides"; with the cubic history, "Very nice. I would suggest reducing the cloud density on out1scn1 a bit
and perhaps we could have the clouds intersect the distant mountain peaks as well"; item 22, "Yes, however it
needs a bit more work, the expense on the GTX 960 is quite substantial as well so if we can take further
steps to reduce that further (perhaps fewer updates per second with tweening between ...)". Checklist 9's
addendum (2026-12-10), the far peaks: "the detail look is better, I think it needs to blend in a bit with the
clouds though". The clouds are ours to build on (the other project's cloud files are dated 2026-12-07, before
our port: what we compare against is what we ported from).

**The other project against our port** (`outback-australia/roadkit/life/clouds/`, read only): the same shape
and detail noise and the same reduced-resolution march, jitter and clamped reprojection. Where it differs:
(1) a 512-square weather map gives each cloud its own base (+-180 m), a regional base and a type (depth 150 m
to 2.7 km), and **an underside that follows the noise** (dense parts hang up to 140 m lower), where ours
stands every cloud on one base plane; (2) its march stores **where the cloud starts and where it turns mostly
opaque**, and its full-resolution composite keeps at each pixel the share of the cloud in front of that
pixel's own geometry, where ours draws only where the depth is clear and the spires drew over it; (3) an
adaptive march (a coarse search, fine steps after a hit, the step growing with distance, a march limit faded
over its last half), where ours takes 32 even steps over a path clamped at 8 thicknesses (the horizon's flat
panels); (4) the detail's erosion strongest at the very base. It has no "fewer updates" mode: it marches every
frame. Taken tonight: (1) in part, (2); left: (3), (4) and the weather map.

**Built** (all behind `MERCS_SKY_CLOUDS=volume`, still off by default; each off unless asked, and each one's
WGSL put into the march's text only when its lever asks, `march_source`, so the volume he flew compiles the
same text and draws the same frames):

- **`MERCS_SKY_VOLUME_PEAKS=on`, the spires in the cloud.** The march keeps where its cloud starts (alpha past
  0.03) and turns mostly opaque (transmittance under 0.25) in its distance image's green and blue; the resolve
  blends them as it blends the colour. The spires draw by a second pipeline (`sky_spires.rs`,
  `shader_in_cloud`: the look's text with one function and one call added before the world's fog) that reads
  the volume's resolved image and keeps the share of the cloud in front of the spire's own distance, ramped
  over at least a kilometre from where the cloud starts to where it is opaque, the four texels round the pixel
  blended bilinear (the other project takes the nearest by distance, which on a far peak left the quarter
  image's 4-pixel stair along a cloud's base), hazed and faded at the horizon as the composite does the sky.
  On `out1scn1` the low layer's base stands 1,129 m over the eye and is 600 m thick (the probe), so a ray to a
  spire 7 km out meets the base nearer than the spire above about 9 degrees: **the peaks' upper halves rise
  into the layer and are veiled by the cloud in front of them, their lower faces stand clear under it**, and
  where the cloud lies beyond a peak the peak stands before it (seen: the difference against the spires drawn
  over the cloud is nought on the lower faces and the cloud's colour above the base's line).
- **`MERCS_SKY_VOLUME_UNDERSIDE=<share>`** (`0..=0.5`; the candidate 0.25): each cloud's own base, below the
  layer's where the shape noise is dense and the cover whole, above it where thin (by up to 0.96 and 0.84 of
  the share of the thickness), the march starting that much lower: the bases hang in lobes.
- **`MERCS_SKY_VOLUME_COVER=<cover>`** (`0..=0.5`; the candidate 0.04): the low layer's cover less this **on every
  scene whose weather has no deck** (an overcast keeps its deck); a tune of the volume, not of the weather
  table, so the sheets and every other look are untouched. 0.08 on `out1scn1` (cover 0.60) left scattered
  puffs in a wide blue sky: more than "a bit".

**The GTX 960** (the R2, 1920 x 1080, `out1scn1` standing at the spawn with the peaks ahead, 20 s, the
original's world, two rounds, the second reversed; the rows' means of the two runs; spreads 0.004 ms or less):

| Build and levers | Volume row | Sky row (with the spires) | Added over the build unset |
| --- | --- | --- | --- |
| `wr11-1-2bfa78f4` unset | none | 0.450, 0.448 | |
| `wr11-1-2bfa78f4`, the volume as flown | 1.066, 1.070 | 0.420, 0.424 | **+1.04, +1.05** |
| this branch, the volume (the spires' detail look now the default) | 1.070, 1.066 | 0.521, 0.519 | about +1.05 |
| + the peaks in the cloud | 1.065, 1.069 | 0.554, 0.558 | +0.035 on the sky row |
| + the undersides 0.25 | 1.134, 1.133 | 0.520, 0.519 | +0.065 on the volume row |
| all three (peaks, undersides 0.25, cover 0.08) | 1.019, 1.020 | 0.552, 0.554 | about +1.03 |
| all three, a ray a 6 x 6 block | 0.560, 0.559 | 0.555, 0.552 | about +0.57 |
| all three, a ray an 8 x 8 block | 0.348, 0.351 | 0.551, 0.556 | about +0.36 |

This branch's sky row is about 0.07 ms above the flown build's because the spires' detail look is now the
default (ADR 0270's amendment). "Added" for this branch's rows is against its own unset sky row, **inferred**
at about 0.54 ms (the flown 0.45 and ADR 0270's 0.09 for the detail), not timed. The cover in those runs was
0.08 (the candidate was lowered to 0.04 after the stills); less cover is a little cheaper (the volume row 1.02
against 1.07). These runs were timed with the bilinear share's predecessor (the nearest texel): the spires'
fragment reads four texels either way.

**The cost, plainly**: the volume costs the 960 about 1 ms at 1080p, a sixth of its whole frame on `out1scn1`
standing (a 5.7 ms span unset); the candidates add under 0.1 ms. The one cheaper setting with the same march
is the block (`MERCS_SKY_VOLUME_BLOCK`): 6 x 6 halves it (+0.57), 8 x 8 takes two thirds off (+0.36), at the
price of softer clouds (a ray 36 or 64 pixels). The other project's reduced levels give nothing cheaper (its
lowest, quality 0, is a 4 x 4 block with 48 steps and 3 light steps, more than ours). His "fewer updates per
second with tweening" is not built: a march of half the blocks a frame (a checkerboard), the other half taken
from the reprojected history, would about halve the volume row at the same block (inferred, not tried), and
would smear a fast turn more, where the full-resolution history (above, not built) would mend the smear. **A
quality level by device class** is what makes it reasonable: the 960 at the 8 x 8 block (or the
checkerboard), the 3090 at the 4 x 4.

**Kept**: with the volume unset and `MERCS_SKY_SPIRES_LOOK=n17` this branch's frames are `wr11-1-2bfa78f4`'s to
the byte on `out1scn1`, `wol1scn1` and `gra1scn1` (5 frames each, the seat's three stills and its end frames);
with the volume and no candidate, the flown build's with the volume on `out1scn1` (5 of 5).

**Not mended**: the softness and the smear in a fast turn (the full-resolution history), the horizon's flat
panels (the adaptive march), the vertical streaks under the bases (the undersides show them more).

## Amendment (2026-12-11, lane wr12-clouds5): the cost on the GTX 960, and the turn's smear

**His words** (checklist 8): "the expense on the GTX 960 is quite substantial as well so if we can take
further steps to reduce that further (perhaps fewer updates per second with tweening ...)". The volume stays
off by default; nothing here changes a frame he flies.

**A trap in every earlier still of the volume.** A self-test composes the cockpit every frame only under
`MERCS_SELFTEST_PROFILE`; without it only the stills are drawn (`main.rs`, `profiling`), so each still's
history was the previous still's, a second or more before. Those stills show the march's own noise (a
block-sized grain and short vertical streaks) and, in a turn, a history from another view. Every still
below is taken with the profile on (a frame every 60th of a second, as a flight draws); seen side by side
(1:1, the turn's still at 4.0 s): the profile off draws the same grain as the history turned off.

**The split** (the R2's GTX 960, 1920 x 1080, `out1scn1` standing with the peaks ahead, 20 s, the original's
world, two rounds, the second reversed; the volume's row, ms, spreads 0.01 or less): the volume as flown 1.07;
the resolve 0.07 (off: 1.00); the two light steps 0.37 (none: 0.70; one: 0.91); the detail volume 0.25 (off:
0.82); the march's steps 32 to 24 save 0.19, to 16 save 0.39; the composite nets -0.03 on the sky's row (it
replaces the low sheet's reads). The rest, about 0.38, is the 32 steps' density (the cover's two taps and the
shape volume's).

**Built** (each off unless asked, its WGSL put into the march's text only when asked; tests: the volume's
own, rows for each):

- **`MERCS_SKY_VOLUME_EVERY=2|3`**, a share of the blocks marched a frame (his "fewer updates with
  tweening"): the march runs one block in two (a checkerboard) or one in three (diagonals) a frame, the
  dispatch compacted; the resolve clamps the reprojected history to the blocks marched this frame, a block
  not marched takes the history, and a marched block's share of the blend is `1 - (1 - 0.12)^n`, so its
  history fades over as many frames as before. With the resolve off every block is marched.
- **`MERCS_SKY_VOLUME_CLAMP=<share>`** (the history's clamp, 0.25 flown) and
  **`MERCS_SKY_VOLUME_REPROJECT=off`** (the history read where the same pixel stood): for the turn's smear.

**The GTX 960** (as above; "the pick" is lane clouds4's three levers, `PEAKS=on`, `UNDERSIDE=0.25`,
`COVER=0.04`; the volume's row r1/r2, ms; the sky's row moves by 0.01 or less across them):

| Setting | out1 volume row | wol1 volume row |
| --- | --- | --- |
| the volume as flown | 1.067, 1.076 | 0.852, 0.853 |
| the pick | 1.168, 1.173 | 0.895, 0.896 |
| the pick, `EVERY=2` | 0.804, 0.804 | 0.614, 0.615 |
| the pick, `EVERY=3` | 0.668, 0.664 | |
| the pick, `BLOCK=6` | 0.646, 0.644 | |
| the pick, `BLOCK=6`, `EVERY=2` | 0.419, 0.419 | 0.336, 0.336 |
| the pick, `BLOCK=6`, `EVERY=3` | 0.310, 0.309 | |
| the pick, `BLOCK=8` | 0.385, 0.384 | |
| **the 3090's setting** (the pick, `HISTORY=cubic`) | 1.172, 1.171 | 0.899, 0.899 |
| **the 960's setting** (the pick, `HISTORY=cubic`, `BLOCK=6`, `EVERY=2`) | **0.423, 0.423** | **0.338, 0.338** |

**A share marched a frame saves less than its share** (seen): half the blocks take 31 % off, a third 43 %,
where a 6 x 6 block (44 % of the rays) takes 45 % off. Not the resolve (reading every neighbour by a select
instead of inside a branch saved 0.026 ms); the march's cost a ray rises. Inferred, not proven: the cover's
image level is chosen for every block, so a share's rays, `n` blocks apart, read it finer than they sample.
Unset costs nothing: this branch with every lever unset and the spires' `n17` look, the sky's row 0.451,
0.447 against `wr11-1-2bfa78f4`'s 0.450, 0.447, and no volume row (unset, the spires' detail look, now the
default, adds 0.09 on `out1`, 0.18 on `wol1`: ADR 0270).

**The turn's smear, found** (seen, `out1scn1`, the turn at full rate, the still at 4.0 s, 1:1): with no
history (`BLEND=1`) no smear but the march's grain; with no reprojection a long smear along the turn (the
reprojection does its work); the history read bilinear (flown) vertical banded smear along the turn; read by
the Catmull-Rom filter (`HISTORY=cubic`) crisper, about half the smear, no lattice of grain seen at this rate.
**It is the history's resolution, read again every frame, not its rejection and not the motion.** The mend
within the cost: `HISTORY=cubic` in both settings (0.011 ms on the 960 in the first evaluation; here +0.001 at
the 4 x 4 block and +0.004 at the 6 x 6, within the spread). The full-resolution history would mend the rest; not built.

**The streaks under the bases** (seen): with no history they are the march's own, a block wide; the history
averages them, so in a flight they are faint, on the small far bases. Inferred cause, not tried: the step
jitter is interleaved gradient noise over the quarter image, whose weight down a column is a tenth of across,
so a column keeps one step offset over many rows. Not mended.

**The proposal** (sheets `<imports-share>\remake\world\world-remake-12\clouds5\`):

- **The 960's class**: the pick with `MERCS_SKY_VOLUME_HISTORY=cubic`, `MERCS_SKY_VOLUME_BLOCK=6`,
  `MERCS_SKY_VOLUME_EVERY=2`: about **+0.42 ms on `out1`, +0.35 on `wol1`** at 1080p (the volume as flown
  +1.04). Softer than the 4 x 4 block; a faint 6-pixel stair on a cloud's outline standing.
- **The 3090's class**: the pick with `MERCS_SKY_VOLUME_HISTORY=cubic` at the 4 x 4 block, every block a
  frame: about **+1.17 ms on the 960** (too dear there), and on the 3090 at 5120 x 1440 below.

**The 3090 at 5120 x 1440** (this machine, `out1scn1` standing, 20 s, two runs each, the second round
reversed; ms; the 3090's rows spread more than the 960's, up to 0.06): the volume's row: the pick 0.326,
0.366; **the 3090's setting 0.285, 0.337**; the 960's setting 0.112, 0.175. The sky's row unset 0.177,
0.194; with the volume 0.14 to 0.25 (within the spread of each other). Both settings are inside the plan's
0.5 ms on the 3090.

**Kept** (seen): with the volume unset and `MERCS_SKY_SPIRES_LOOK=n17` this branch's frames are
`wr11-1-2bfa78f4`'s to the byte on `out1scn1`, `wol1scn1` and `gra1scn1` (5 of 5 each); with the volume and
lane clouds4's three levers, lane clouds4's head's (5 of 5 on `out1scn1`). Checks: clippy on all targets and
fmt exit 0; the client suite 1701 passed, 0 failed; the replays 11 of 11 and the soak's fingerprint
`0x59a0704d2ca632d2` unchanged.

**Not done**: the share's extra cost a ray (above); the streaks' jitter; the horizon's flat panels (the
other project's adaptive march); the full-resolution history; the quality level by device; the M2 Mac.

**A quality level by device** would need: a setting in the graphics file (`graphics.json`'s, beside the
others he sets; not touched here), chosen by him in the options or by a first-run guess from the adapter's
name or a timed frame, which the client turns into these levers' values; the levers stay above it for a
flight. Not built.

## Amendment (2026-12-12, lane wr13-clouds6): four faults he flew on checklist 10

**His words** (checklist 10, block 8, the 3090 PC, build `wr12-1-f1420375`, the display at 144 Hz; runs
`<flight-runs>\fleet-e-out1scn1-20261211-212954`, `-213451`, `-213638` and
`fleet-e-wol1scn1-20261211-214013`, `-214203`): the pick, "when the camera is pivoting in any direction
there's an elastic shifting of the clouds that are displaying over the peaks" and "a shimmer to the edges of
the clouds as they pass over the mountain peaks"; the 960's setting, "visibly pauses it's scroll about twice
a second" and its shimmer "quite crude"; on `wol1scn1`, "a checkerboard pattern over the peaks for a moment
when returning to default zoom level after zooming in". The volume stays off by default. **Each mend is the
behaviour of the levers he flew; `MERCS_SKY_VOLUME_WR12=on` (or `span`, `jitter`, `zoom` by a comma) puts
last night's forms back.** Each mend's text goes into the march only with the lever it mends
(`march_source`), so the volume without the peaks and without a share compiles the flown text.

**1 and 2, the elastic shift and the shimmer over the peaks (`MERCS_SKY_VOLUME_PEAKS=on`).** Only the
spires read the span (where the cloud starts and turns opaque); the sky's composite reads the colour alone,
which is why both faults were seen over the peaks and nowhere else. *Cause (seen in the code, the
mechanism inferred):* the resolve read last frame's span from the nearest texel. A nearest read turns a
move of under half a texel into no move, so through a slow pivot the span stood still on the screen while
the colour, read bilinear, turned; with 0.88 of the history kept a frame, the span lagged by several frames'
movement and caught up after the pivot stopped. And where this frame's ray missed a thin edge (its jitter
moves it inside the block), the span was replaced by this frame's empty one while the colour kept last
frame's cloud: for that frame the spire behind showed through. *Mend:* the span read bilinear over the
four texels round the point it stood at, those that held a cloud; kept from the history where only the
history has a cloud. *Seen* (`out1scn1`, the 3090's setting, pivots left, right, up and down; the
cloud's base line across the peak, the lowest row in each column where the veil passes half its
greatest, the old form less the new): standing +1.0 rows on average (15 of 327 columns more than 2 rows
apart); in the left turn +4.6 and just after it +4.8 (110 and 123 of about 420 columns); in the right
turn -1.7 and -1.5 (81 and 80 of 360); half a second after each, +2.6 and -0.2; a tilt +3.1 just after it
stops. The old base sits to one side of the new in a turn one way and to the other in the turn back:
a lag that follows the pivot. 1:1 crops (`pivot-crops.png`): the old and the new differ along the cloud's
base across the lower peak and in a stair of blocks along the right peak's outline (the edge). Not
measured: the lag in frames (the veils' phase correlation is pinned by the peak's texture, and the
self-test's view keeps moving after an act stops). *The shimmer, seen* (`out1scn1` standing with the
peaks ahead, six consecutive frames; the pixels of the peaks' box changing by more than 24 from one frame
to the next): the 3090's setting as flown 162 to 213 a frame, mended 3 to 6; the 960's setting as flown
165 to 270, mended 5 to 50; the sky beside them changes the same either way. 1:1 (`shimmer-crops.png`): as
flown, bright flicker along the right peak's outline where the cloud's edge crosses it; mended, none there
(the 960's setting keeps the march's own fine grain over the whole cloud, both ways).

**3, the pause in the 960's setting (`MERCS_SKY_VOLUME_EVERY=2`).** *Cause (seen in the code; its effect
modelled, `jittermodel2.py`, and measured):* a block marched every second frame took every second term of
the frames' R2 sequence for the place of its ray in the block. Across, those terms alternate about half a
block apart and drift a fiftieth a march, so each class of the checkerboard crept up to half a block and
sprang back about every hundred frames (0.7 s at 144 Hz), the two classes up to a third of a block apart.
The block's own count of marches alone moves every block together and swings the whole image more
(modelled); its own count **plus an offset of its own** (`id.x * 37 + id.y * 61`) keeps the image's mean
place within 0.01 of a block and the two classes within 0.02 (modelled). *Seen* (`out1scn1` standing, the
960's setting, a still every 0.1 s over 4 s): the sky's mean change still to still, as flown, stepped
unevenly between 0.31 and 0.69; mended, evenly between 0.48 and 0.54. (Every block a frame, the 3090's
setting, steps 0.21 to 0.49 in a rhythm of about half a second: the frames' R2 wobble of the whole image;
not touched, not reported.) That the uneven steps are what he saw as a pause is inferred: nobody has seen
the mended setting move.

**4, the checkerboard after the zoom.** *Cause (seen):* a zoom changes the projection in one frame; the
reprojection keeps last frame's result where the old view saw it, but zooming out leaves the view's edges
with no history, and with a share of the blocks a frame the blocks not marched then showed their march of
the other zoom: in the span, which only the spires read, so over the peaks only. *Mend:* where the view's
scale across or up moves by more than a hundredth since last frame (`projection_jumped`), that frame marches
every block. *Seen* (`wol1scn1`, the 960's setting, the cockpit zoomed four times from 3 to 4 s by the
self-test's new `MERCS_SELFTEST_ZOOM=<from>,<to>`; `checker.py`, the image's mean over the volume's 6 x 6
blocks, the residual against its neighbours at the checkerboard's sign): as flown, 0.715 the frame after
the zoom returns, 0.54 at 4.08 s, 0.29 at 4.15, 0.06 at 4.3, nought by 4.6 (95 local patches over 4 at
first); mended, 0.000 to 0.010 at every still, as standing. 1:1 crops (`zoom-crops.png`): the checkerboard
over the big peak as flown, none mended.

**The cost** (the GTX 960, 1920 x 1080, standing, 20 s, two rounds, the second reversed; the volume's row,
ms; no pipeline refused in any run's log; the flown build against this branch's `690f16599`):

| Setting | `out1scn1` flown | mended | `wol1scn1` flown | mended |
| --- | --- | --- | --- | --- |
| the 3090's (the pick, `HISTORY=cubic`) | 1.177, 1.174 | 1.166, 1.167 | 0.898, 0.899 | 0.895, 0.894 |
| the 960's (+ `BLOCK=6`, `EVERY=2`) | 0.423, 0.423 | 0.420, 0.420 | 0.337, 0.338 | 0.333, 0.333 |

The sky's row 0.548 to 0.552 on `out1`, 1.149 to 1.153 on `wol1`, either way. The mends cost the 960
nothing measurable (0.003 to 0.011 under); a zoom's frame marches every block once (about +0.4 ms that
frame, inferred from the share's saving; not timed). **The 3090 at 5120 x 1440** (`out1scn1` standing, two
runs each, rounds reversed; the 3090's rows spread up to 0.03): the 3090's setting flown 0.393, 0.404,
mended 0.424, 0.420; the 960's setting flown 0.185, 0.187, mended 0.163, 0.177.

**Kept** (seen): with the volume unset this branch's frames are `wr12-1-f1420375`'s to the byte on
`out1scn1`, `wol1scn1` and `gra1scn1` (the three stills each); with `MERCS_SKY_VOLUME_WR12=on`, the pick and
the 960's setting, the flown build's with the same levers (3 of 3); the control, unset against the 960's
setting, 0 of 3. Checks: clippy on all targets and fmt exit 0; the client's whole suite 1704 passed, 0
failed; the replays 11 of 11 and the soak's fingerprint `0x59a0704d2ca632d2` unchanged.

Sheets (1:1): `<imports-share>\remake\world\world-remake-13\clouds6\`.

**Not done**: nobody has seen any of the four mends move (stills cannot show a shimmer or a pause); the
pivot's lag in frames; the chase view (the self-test's stills are the seat's); the shimmer of the
undersides' small far bases (the march's own streaks, lane clouds5); the frames' R2 wobble of the whole
image at every block a frame; a turn's leading edge under a share, whose new blocks not marched may show
the same stale span for a frame (not seen in the pivots' stills, not measured); the clouds' shape (the
next lane).

## Amendment (2026-12-12, lane wr13-clouds7): the clouds' form (`MERCS_SKY_VOLUME_FORM`)

**His words** (checklist 10, E10, the 3090 PC, build `wr12-1-f1420375`, the pick `MERCS_SKY_VOLUME_PEAKS=on`,
`UNDERSIDE=0.25`, `COVER=0.04`): "The clouds also still look like big marshmellows (very flat along their
undersides) and I would like to improve that too so that they look a bit more cloud like and varied in size."
Seen in lane wr13-clouds6's `pivot-crops.png`: with the peaks on, a pale flat-based slab of cloud lies across the
range and hides the peaks nearly to their tips.

**Why they read so** (seen in the march's text, flown and the undersides'): every cloud's profile starts on the
one plane of the layer's base (`density`: `h = (p.y - base) / thick`, the profile in over its bottom fifth); the
undersides lever moves that plane by the shape noise at the sample itself, a lump a point, not a base a cloud;
the cover is one step (`smoothstep(1 - cover, 1 - cover + 0.22, ...)`) of a pattern at one scale, so one size of
cloud with a hard rim; every full cloud reaches the layer's top under the same dome; and the light under a base is
the ambient at 0.45 for every base and a scattered key light (`0.3 exp(-0.03 od)`) nearly flat whatever lies
above, so a base is even and flat-lit. Seen edge-on toward the horizon the one plane's bases join into the band
across the peaks (the layer's base 1.13 km over the eye on `out1scn1`).

**What was built** (`sky_volume.rs`, the text only when the lever asks, `march_source`): `MERCS_SKY_VOLUME_FORM`,
`on` for the pick or `name=value` pairs over it (`big`, `scale`, `edge`, `erode`, `lift`, `ramp`, `glow`,
`fall`), every number a uniform's, so one build served every candidate. The cover's step swung from place to
place by the pattern sampled again at a broader scale (`big`, `scale`: wide clouds merged in one place, small
ones or none in another, gaps of every width) with a wider rim (`edge`); each cloud's base lifted where its cover
thins (`lift`: a small cloud, whose cover never comes whole, sits higher and shallower than a big one), its ramp
deeper (`ramp`) and the detail's erosion stronger at the base (`erode`: wisps and hollows); the sky's light let
under a thin base (`glow`) and the scattered key light falling faster with the cloud above (`fall`, a thick
belly darker than a thin rim). The undersides' share still applies under it. **A deck (an overcast) keeps the
flown form**, so `wol1scn1` reads as before. The uniform grew two rows (`PARAMS` 352); the flown text does not
declare them.

**Candidates** (`out1scn1`, the 3090's setting, the pivots of lane clouds6, stills toward the peaks, in the turns
and looking up, the seat and the chase view; sheets on the share):

| | big | scale | edge | erode | lift | ramp | glow | fall | seen |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| flown | 0 | - | 0.22 | 0 | 0 | 0.2 | 0 | 0.03 | even field of one size, the slab over the peaks |
| A | 1.2 | 0.3 | 0.32 | 0.35 | 0.6 | 0.35 | 0.25 | 0.15 | sizes and gaps; big clouds long flattened lenses, a striped underside |
| B | 2 | 0.25 | 0.42 | 0.6 | 0.9 | 0.5 | 0.4 | 0.3 | few clouds, pancakes; the peak most clear |
| C | 0 | 1 | 0.22 | A's | A's | A's | A's | A's | the flown count, ragged curved bases, the veil kept |
| D | A's | A's | A's | 0 | 0 | 0.2 | 0 | 0.03 | bigger merged clouds, flat bases |
| **E, the pick** | 1.2 | 0.3 | 0.3 | 0.5 | 0.3 | 0.35 | 0.25 | 0.15 | A's sizes and gaps, rounder domes, a softer lumpy base |

With E the peak's lower half stands clear in the seat and chase views and one wide cloud crosses its upper half
(the peaks stand inside the layer above about 9 degrees: lane clouds4's probe); the flown pick hides it behind a
packed field. On `bet1scn1` the even small puffs give way to clouds of several sizes; `wol1scn1`'s overcast reads
the same (its differences from the flown build, at most 27 a channel, include clouds6's mends).

**The cost** (the GTX 960, 1920 x 1080, `out1scn1` standing, 20 s, two rounds, the second reversed; the
volume's row, ms; the pick without the form against it, both from this branch's exe):

| Setting | without | A | E |
| --- | --- | --- | --- |
| the 3090's (`HISTORY=cubic`) | 1.171, 1.173 / 1.167, 1.168 | 1.067, 1.067 | 1.093, 1.089 |
| the 960's (+ `BLOCK=6`, `EVERY=2`) | 0.422, 0.423 / 0.420, 0.422 | 0.426, 0.426 | 0.429, 0.428 |

The 960's setting pays 0.004 to 0.009 ms for the form on `out1scn1` (under the 0.1 allowed); on `wol1scn1`
(the deck, whose form is the flown one whatever the pick) 0.334, 0.334 against 0.356, 0.357 (+0.022: the text's
extra sample), the 3090's setting 0.894, 0.895 against 0.929, 0.928. The sky's row unmoved (0.544 to 0.553 on
`out1`, 1.149 to 1.151 on `wol1`). Fewer clouds make the 3090's setting cheaper on `out1`. **This PC's 3090 at
5120 x 1440** (`out1scn1` standing, the 3090's setting, A): without the form 0.388 and 0.347, with it 0.409
and 0.415 ms (the rows' spread here is up to 0.04; E not timed here, on the 960 it sits within 0.003 of A).

**Kept** (seen): with the lever unset the march's text is the one before this amendment (the volume's test: the
flown text is `SOURCE` itself and every earlier lever's lines go in as before); the exe with `FORM=on` (the pick
E) draws the same frames to the byte as the exe before the pick moved with E's numbers by the lever's pairs (5 of
5 pivot stills). Checks: fmt and clippy on all targets exit 0; the client's whole suite 1705 passed, 0 failed;
the replays 11 of 11 and the soak's fingerprint `0x59a0704d2ca632d2` unchanged.

**Not done**: nobody has seen it move. The 0.5 s ripple of the whole image at every block a frame (lane
clouds6's open item) was not measured with the form, so whether the shape shows it more or less is not known.
The clouds' tops still reach the layer's one top under one dome (a height of each cloud's own would need the
layer's thickness to vary: not built). The streaks under a far base (the march's 32 steps at a grazing angle)
are softened, not gone. `wol1scn1`'s overcast takes none of the form by design. E's cost on this PC's 3090 was
not timed.

Sheets (1:1 crops beside): `<imports-share>\remake\world\world-remake-13\clouds7\`
(`out1-sheet.jpg`: the flown pick, tonight's without the form, A to E; `out1-form-3.jpg`: flown, A, E;
`chase-bet1.jpg`: the chase view on `out1scn1` and the seat on `bet1scn1`; `wol1-bet1-A.jpg`: the overcast).

## Amendment (2026-12-12, checklist 11): temporal edges on the 960 profile

The 3090 setting and form were approved in checklist 11 (8.1, 9.1 and E12). The
remaining request was less frame-to-frame edge noise on the 960 setting, with
and without the form. The owner's out1scn1 run logs at 11:34:59 and 11:44:11
show the 6-pixel, every-other-block march and cubic history, with the form
enabled in the second run.

In the flown shader the march moves its ray over the whole 6-pixel block.
The resolve projects a centered ray at the stored distance. At a cloud
boundary the next sample can cross from cloud to clear purely because the
ray moved within the block. In the checkerboard path, a skipped block with
no usable reprojection can also take old march data at the same screen
coordinate. Those paths are visible in the code. Their relative contributions
to the reported noise are an inference.

For the 6-pixel, every-other-block configuration, the march confines its
screen-space jitter to the central 1.5 pixels of the block. The step jitter
along the ray is unchanged. A skipped block outside the valid reprojection
uses current color and distances from its adjacent marched block. The first
frame, a different layer scale or viewport, and a detected zoom each march
all blocks and resolve without history. Zoom detection uses the existing
projection threshold. The neighborhood clamp and the cubic filter keep their
existing parameters.

Set `MERCS_SKY_VOLUME_STABLE_EDGES=off` to restore the checklist 11 version
of the 960 profile. The 3090 profile uses its existing shader and frame
schedule. The volume and form remain opt-in through
`MERCS_SKY_CLOUDS=volume` and `MERCS_SKY_VOLUME_FORM=on`. Promotion needs
a 960 flight through a turn, zoom return, and held view at 1080p, with GPU
timings for the pass. Local trials of the 960 settings on another GPU cannot
establish the GTX 960 cost or the owner's motion acceptance.

Local 1080p probes used the RTX 3090 with the 960 rendering settings and
both controller inputs disabled. Nine consecutive 60 Hz frames of
`out1scn1` with the form enabled gave mean absolute RGB change per
channel of 0.412 to 0.264 over the peak and 0.231 to 0.147 in nearby
sky. The most peak-region pixels changing by more than 24 summed RGB
levels in a pair fell from 131 to 23. One sky pair still had 103 such
pixels, against a flown maximum of 46. In the scripted turn, mean
first differences stayed near 4.25 over the peak and 2.88 in sky, as
expected when world motion dominates; mean absolute second differences
fell from 5.085 to 4.932 and from 3.624 to 3.554. In the `wol1scn1` zoom
return, checker-signed mean over eight frames stayed at or below 0.006
RGB levels in both builds. This test found no new checkerboard. The
reversal switch reproduced all nine held-view PNGs byte for byte.

The approved 3090 settings with the form enabled reproduced 3 of 3 PNGs
byte for byte on each of `out1scn1`, `wol1scn1`, and `bet1scn1`.
The local release client suite passed 1,711 tests with 221 ignored,
including validation of the specialized shaders. The release build,
format check, and workspace all-targets Clippy check passed.
