# ADR 0225: The steep rock's layer is read only where it is seen

- Status: **On by default under Enhanced, on the branch** (2026-12-03, the owner's word:
  "Enhanced everywhere"; branch `fleet/mesh-path`, not merged until he says: the archive suites
  passed with it on, ADR 0223's last section).
  `MERCS_SLOPE_LEAN=off` reads the layer whole, the shader's text as it was. The world's faces
  and the relief ground both read it lean. **Unflown by the owner. Timed on the phone, the GTX
  960 and the desktop** (2026-12-03): the phone's sig2scn1 frame 28.4 ms to 17.4. No `RULE`.
- The owner's words (2026-12-02), on the probe's figures: "Wow, the steep-slope rock layer is much
  heavier than I expected. can we simply bake it where it should be during the load of the flight
  or something similar? Happy to hear your recommendation for options to make this cheap and
  efficient."

## Context

With the remade world's corners shared (ADR 0223) the phone's sig2scn1 frame followed its pixels,
so the owner asked what a remade sheet's fragments spend their time on. The shading's probe
(`MERCS_WORLD_PROBE`) left its parts out one at a time on `sig2-win` (the indexed path, 100 % of
the render scale, the GPU's busy time in the quiet seconds and under fire):

| the phone, sig2-win, indexed | quiet | weapons |
| --- | ---: | ---: |
| as flown (two runs) | 33.5 ms | 27.8 ms |
| every world face a flat colour | 12.9 | 13.4 |
| a material's albedo alone | 16.2 | 15.9 |
| the steep band off (the rock's layer and the variety) | 16.2 | 16.0 |
| the base layer's normal and surface samples off | 19.7 | 19.1 |
| the slope materials off | 20.0 | 17.5 |
| the shadow map's visibility off | 28.6 | 23.7 |
| the highlight and the sRGB round trips off | 27.5 | 24.3 |
| the original's world | 15.3 | 14.4 |
| the remade structures alone | 16.2 | 15.0 |

The steep rock's layer is half the frame. With it off the remade world is within a millisecond of
the original's. The parts do not add up (two samples off save 13.5 ms, nine save 17), which is
what a GPU out of texture bandwidth looks like. I have not read Mali's counters to confirm it.

The layer (`slope_materials.wgsl`, `slope_surface`) is nine filtered samples a fragment: the
rock's albedo, surface and normal, each along all three axes, whatever way the wall faces. Under
it the base layer takes three and its emission one. A steep fragment takes thirteen.

## Why not a bake

The owner asked for one. The rock is mapped by its place in the world at a repeat of a few
metres, under a centimetre a texel, over geometry several kilometres across that is all its own.
A sheet's worth at that detail is about a trillion texels. A coarse one a sheet (3 m a texel)
matches the screen only past several kilometres, in the fog. A texture kept about the camera and
projected from above, the usual answer for layered ground, stretches on the faces this layer
covers.

## Decision

Read less, in the same law (`world::slope_lean_patched`):

- **An axis whose weight is under the least is not read** (0.01 with `on`; the lever takes a
  number). The weights are the normal's components to the fourth power, so a wall that faces one
  axis reads that axis alone: three samples for nine. The axes read are weighed among themselves,
  so nothing darkens. A texel moves by under a hundredth of the rock's own contrast.
- **The base layer is not read where the rock covers it whole**: its weight 1, on a face that
  neither keys nor carries windows. Its three samples and its emission were multiplied by nought
  there. Exact.

The other options, not built: the rock's samples at a lower anisotropy than the ground's (an axis
is read only where the wall faces it, so its samples are seldom at a grazing angle), the rock's
normal and surface dropped past a distance, and the two packed in one map.

## What it measures

In the GPU test a sheet in a material with a rock over it, its slopes from none of the rock to
the whole, drawn lean and whole: no pixel more than one level apart.

**The filter's taps are a third of it.** The phone's build flew its materials at 16 taps of
anisotropy: the 4x default the owner chose for Android (`af1170cf`) never reached the build PC's
copy. The same block, by `MERCS_MATERIAL_ANISOTROPY`:

| the phone, sig2-win, indexed | quiet | weapons |
| --- | ---: | ---: |
| 16 taps, as that build flies | 33.5 ms | 27.8 ms |
| 4 taps | 27.4 | 23.3 |
| 1 tap | 24.7 | 21.6 |
| 4 taps, the world's depth prepass off | 24.1 | 20.2 |

**The lean layer on the phone** (2026-12-03, `client-mesh-3.apk`: the tree the phone's
`client-32` was built from with this lane's files at `82d8e882`; the world indexed and the
materials at 4 taps in every run, the render scale held at 100 % but in the last row; block
`phone\20261203-005200-p9-lean-sig2`, flown in the order whole, lean, lean with the prepass off,
whole, lean, the last row):

| the phone, sig2-win, indexed, 4 taps | GPU busy, quiet | weapons | the frame's interval, quiet | weapons |
| --- | ---: | ---: | ---: | ---: |
| whole (two runs) | 28.9 and 28.0 ms | 24.2 and 24.3 | 30.8 and 29.1 ms | 25.7 and 25.7 |
| lean (two runs) | 17.2 and 17.6 | 17.0 and 17.1 | 18.5 and 18.9 | 18.2 and 18.3 |
| lean, the world's depth prepass off | 16.6 | 16.6 | 18.0 | 17.9 |
| that under the dynamic render scale | 15.1 | 12.6 | 16.9 | 14.6 |

Lean, the frame is 11 ms shorter in the quiet seconds and 7 ms under fire: 33 frames a second to
53, and 39 to 55. With the prepass off as well it is 16.6 ms, where the original's world flew at
15.3 and 14.4 (ADR 0223's block, another APK). Under Android's default, the scale following the
GPU, it stepped to 90 % at 9.6 s, 80 % at 17.3 s and 67 % by 33.5 s, and the frame's interval was
16.9 ms in the quiet seconds and 14.6 under fire (59 and 69 frames a second). Its quiet seconds
mix three scales.

This block's whole reads about a millisecond over the 27.4 and 23.3 ms that `client-mesh-2.apk`
flew at 4 taps an hour before. I did not trace that (another build, a later hour); the rows above
are compared within their own block.

bet1's `city-win` does not move (block `phone\20261203-010917-p10-lean-city`): whole 13.5 and
13.3 ms quiet, 18.4 and 17.8 under fire; lean 13.3 and 17.9; lean with the prepass off 13.3 and
17.8. bet1 has little steep rock in view.

**The picture.** On the desktop (sig2scn1's self-test, 1920x1080, three stills and the chase and
cockpit views; two whole runs differ in no pixel) lean against whole differs in 0.4 to 1.2 % of a
still's pixels, nearly all by one level: 10 to 30 pixels of 2 million are over 3 levels apart, the
most 15. On the phone (its off-screen self-test of sig2scn1 at 4 taps, 2772x1272, block
`phone\20261203-012214-p11-lean-stills`) 0.6 to 1.5 % differ, 75 to 530 pixels of 3.5 million
over 3 levels (0.002 to 0.015 %), the most 29. Those pixels lie singly in the rock's own
high-contrast texture, and at them the lean picture stands out from its neighbours no more than
the whole one does (`speck.py`: of 199 pixels over 8 levels apart in the cockpit view, 90 stand
out more lean and 98 more whole). So lean adds no specks. Why a pixel moves by more than a
hundredth of the contrast I have not traced; the rock's normal feeds the highlight, which is my
guess. The 1:1 sheets are `desk\s5\sheet\lean-against-whole.png` and
`phone\20261203-012214-p11-lean-stills\sheet\phone-lean-against-whole.png` in the scratch folder.

**The desktop** (RTX 3090): the row `world: fans` 0.48 and 0.52 ms whole, 0.36 lean.

**The GTX 960** (self-tests, the remade world indexed, two runs of each, the two within 0.01 ms
of each other on the row; `r2\20261203-013914-mesh-d`):

| GTX 960 | `world: fans`, whole | lean | whole frame, median |
| --- | ---: | ---: | ---: |
| sig2scn1 | 3.28 ms | 2.61 | 19.25 to 18.6 ms |
| dou1scn1 | 0.51 | 0.39 | 19.6 to 19.5 |
| bet1scn1 | 0.31 | 0.31 | 21.9 to 21.9 |

Lean, the remade sig2scn1's row is what the original's world's was whole (2.57 ms). The
original's world gains as much, its faces wearing the same paired materials: 2.57 ms to 1.87
(`r2\20261203-012906-mesh-c`, flown by mistake with the census's own default; a variant there
must say `MERCS_WORLD_ASSETS=remade`). On the R2 only sig2 holds remade meshes: dou1's and bet1's
runs log none.

## The relief ground's rock, the same way (2026-12-03, `30ff5512`)

The lever first reached the world's shader alone. `terrain_ground.wgsl` takes `slope_surface`
from the same file and read it whole, and again where a riverbed lies, so the rows above leave
the ground's row where it was (the largest of the world's on dou1scn1 and bet1scn1 on the 960).
The owner's word on being told (2026-12-03): build it before the archive suites.

The function's lean body is now one text (`world::slope_surface_lean`) that the ground's shader
takes too, where it has its materials. The base layer's skip under the whole rock stays the
world's faces' alone: of bet1scn1's 612,391 sampled ground vertices 26,310 are at the rock's full
weight, so I did not build it for the ground.

**The GTX 960** (the remade world indexed, two runs of each within 0.01 ms on the row,
`r2\20261203-020100-mesh-f`; `world: fans` reads as in the table above):

| GTX 960 | `world: relief ground`, whole | lean | whole frame, median |
| --- | ---: | ---: | ---: |
| sig2scn1 | 2.69 ms | 2.40 | 19.3 to 18.3 ms (both rows) |
| dou1scn1 | 4.85 | 4.16 | 19.6 to 18.8 |
| bet1scn1 | 6.09 | 5.26 | 22.0 to 21.05 |

**The desktop**: dou1scn1's ground row 0.68 ms to 0.54, bet1scn1's 0.60 to 0.56.

**The picture** (the desktop's self-tests, the lever on for the world and the ground against
off): on dou1scn1 0.2 to 0.8 % of a still's pixels differ, nearly all by one level, at most 129
of 2 million over 3 levels and the most 24; on bet1scn1 under 0.07 %, at most 45 over 3 levels,
the most 27. The pixels over 8 levels apart stand out from their neighbours about as much in
either picture (dou1scn1's 6 s still: 19 more lean, 18 more whole). The 1:1 sheet is
`desk\s6\sheet\dou1-ground-lean-against-whole.png` in the scratch folder.

**The phone loses by it** (`client-mesh-4.apk`: main `aaa83695` with the lane's files at
`30ff5512`, so the lever now reaches the ground as well; indexed, 4 taps, 100 %; blocks
`phone\20261203-020717-p12-ground-city` and `*p13-ground-sig2`):

| the phone, GPU busy | whole, quiet / weapons | lean (the world's and the ground's) |
| --- | ---: | ---: |
| bet1, `city-win` (flown whole, lean, whole, lean) | 12.6 and 13.2 / 17.7 and 17.8 ms | 14.1 and 14.2 / 18.7 and 18.9 |
| sig2, `sig2-win` (one run of each) | 27.2 / 23.3 | 20.2 / 19.4 |

bet1 is 1.2 ms longer lean in the quiet seconds and 1.0 under fire, where the world's lean alone
moved nothing an hour before (13.4 against 13.3, above). sig2's lean frame is 20.2 ms where the
world's lean alone flew 17.4 from the other APK: about 3 ms given back. So on Mali the ground's
shader is slower with the function's three branches than with its nine samples read
unconditionally, though the 960 and the desktop gain by it. I have not traced why. The ground's
fragment stage holds the function twice (the rock and the riverbed) and is already large; a
candidate is the function called once for both. Not isolated within one APK either: that wants
a build with `MERCS_SLOPE_LEAN_GROUND` and a block of lean with the ground's on and off.

So the ground's part has its own lever, **`MERCS_SLOPE_LEAN_GROUND`**, on by default and **off
by default on Android** (`terrain::lean_ground_from`).

## On by default (2026-12-03, the owner's word)

Asked with the phone's figures and the stills, the owner chose **Enhanced everywhere**. The lever
is on at 0.01 with no word, and `off` (or `0`) gives the text as it was. It acts only where a
paired material's steep rock is drawn, which is the Enhanced game's; the archive suites, which
hold Classic's frames, are the gate before it merges.

The ground's part on Android is the one place this is narrower than his word: it was measured
after he answered, as a loss on his phone, so it is off there by default and he is told.

**Not measured**: lean on the phone on any map but sig2 and bet1, at 16 taps, or in a flight the
owner has watched; the Mac.

## One projection, and the patches read once (2026-12-04, the owner's word)

**Why the ground's lean lost on Mali.** Asked to find out, three forms of the ground's rock were
flown on his phone against the whole one: lean, lean with the function called once for the rock
and the riverbed (`once`), and two projections with no branch (`biplanar`, six samples). All three
lost 0.5 to 1 ms. Kept but all but never skipping (`MERCS_SLOPE_LEAN=0.000001`, three of each on
bet1) the branches alone cost 0.8 ms quiet and 1.0 under fire; the skipping bought back 0.2 to 0.3,
the ground's rock lying on slopes that lean two ways. malioc's static totals (every branch summed)
pointed the wrong way twice, and the ground's text with its rock cut ran 1.5 to 4 ms *slower* on
the phone than the same text kept but never taken, though malioc saw it a little cheaper: on this
phone a change to the ground's shader is believed when flown, not before. `once` was taken out
(`cc53da6d`); `biplanar` stays behind `MERCS_SLOPE_LEAN_GROUND=biplanar`, off, a probe (its axis
helpers are the one-projection form's).

**What the rock costs.** The owner asked what not drawing it saves, and wanted it only if it could
be had under 0.3 ms on sig2. `MERCS_SLOPE_MATERIALS=off` took the terrain variety with it, so
`MERCS_ROCK_PROBE` (`19c84667`, `cut` and `zero`, either shader) measured the rock alone: the
world's about 4 ms of sig2's frame on the phone, the ground's about 0.9 on bet1. `MERCS_ROCK_FORM`
(`42dfab52`) then priced a read: with **one projection** (`one`, the axis the normal leans on most,
three samples for up to nine) the world's rock cost about what no rock did, and the samples a
projection or the sampler's anisotropy hardly mattered once it was one projection. The cost was the
two or three projections read on sculpted rock.

**The variety.** Its five parts off one at a time (sig2): the patches about 1 ms, the rest inside
the noise. Their noise is baked; their cost is layer B, the family's variant, read by the cells' sum
(two samples a cell, up to four cells) wherever a patch lies. `MERCS_PATCH_FORM` (`7f2d8173`):
`plain` reads layer B once at one orientation; `tint` (layer B from layer A) saved nothing on the
desktop and is a probe only.

**Measured, the two together** (`one` and `plain`):

| machine | defaults | one and plain |
| --- | ---: | ---: |
| phone, sig2 (GPU busy quiet / fight, three of each) | 16.22 / 15.62 ms | 12.40 / 13.02 |
| phone, bet1 | 12.66 / 17.75 | 11.62 / 16.28 |
| GTX 960, canyon / city / city-flight / fight (frame) | 13.50 / 16.86 / 18.50 / 42.39 | 12.74 / 16.08 / 17.61 / 41.16 |
| desktop, the ground's row (sig2 / out1 / dou1 / bet1) | 0.31 / 0.59 / 0.51 / 0.57 | 0.24 / 0.48 / 0.40 / 0.52 |

The pair gains more than its parts: on the phone `one` alone was -2.0 ms (sig2) and `plain` alone
-0.5, and on the GTX 960 `plain` alone was *slower* (bet1's flight +0.96 ms). So the default pairs
them: `plain` is the default only where the rock is in one projection.

**The look.** Desktop stills at 1:1 against the rock as it was: sig2's cliffs alike; out1's remade
ranges, crater walls and the h-range mountain (his flight's packages of 2026-11-27, the
shading-review cameras) alike, no seam where the axis turns; a faceted face takes one projection
and reads a touch crisper. The patches keep their places, tone and material; the grain inside them
lies one way (no repeat seen; no long low view across a wide patch was taken).

**Decision** (2026-12-04, by dialog, "Both, everywhere"): **`MERCS_ROCK_FORM` unset is `one`**
on the world's and the relief ground's shaders, everywhere; `whole` (or `off`, `0`) gives the rock
as it was, lean or whole as `MERCS_SLOPE_LEAN` and `MERCS_SLOPE_LEAN_GROUND` say. **`MERCS_PATCH_FORM`
unset is `plain`** wherever that shader's rock is in one projection; `cells` (or `off`, `0`) gives
the cells' sum. `9c9d1a37`. Enhanced only. With no lever the desktop draws the probe pair's picture
to the pixel, and with `whole` and `cells` the old default's.

**Not measured**: the Mac; a phone flight the owner has watched; the full archive suites on the
new defaults (asked before they run).
