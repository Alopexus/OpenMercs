# ADR 0149: The cockpit interior cheaper, its look kept: the mottle baked, the lights per cell, the shadow tiles gathered

- Status: **Built**, 2026-11-04, by the fleet's `cockpit-paint` lane (round
  five). Drawing only: no `RULE` version, nothing the simulation reads, no
  wire change. The cells change no pixel; the bake and the gathers change
  some pixels by a level or two, and a few sliver edges on the Commando by
  up to 12 (below).
- Related: [ADR 0044](0044-the-pilot-sits-inside-the-remade-mech.md) (the interior),
  [ADR 0147](0147-point-lights-culled-per-tile-and-per-copy.md) (the same
  idea for the ground and the props), the census
  `docs/perf/GTX960_FRAME_CENSUS.md` (its item 4), and the memory notes
  `rooms-are-exact-blender-packages`, `rgba-diff-reads-alpha-only`.

## Context

The owner's floor for the GTX 960 (the R2): 30 fps at 1080p in a heavy
fight, 60 most of the time. The census put the cockpit's interior and
glass at 5.4 ms of the city's cockpit frame (3.8 with every light off) and
guessed the procedural paint was the bulk, "inferred from the code;
nothing isolated it".

**Measured first** (the 960, the city's cockpit self-test `bet1scn1` with
the Catapult, each variant twice in reversed order, busy spread under
0.03 ms). Each part was isolated by a diagnostic copy of `interior.wgsl`
handed to the client through `MERCS_INTERIOR_SHADER` (nothing in the
build), against the interior's 4.29 ms and the glass's 1.06:

| Left out | interior | glass |
| --- | --- | --- |
| everything but the paint (unlit) | -3.22 | |
| the interior's own lights (practicals) | -1.52 | -0.44 |
| the mission's point lights (`MERCS_LIGHTS_SKIP=cockpit`) | -1.22 | -0.35 |
| the shadow lookups (its tiles and the world's map) | -1.10 | -0.22 |
| the paint's noise, all of it | -0.84 | |
| of which the mottle (four octaves, every painted face) | -0.51 | |
| the scratches (two octaves) | -0.29 | |
| the chips (five octaves, chamfers only) | -0.14 | |
| what the faces mirror | -0.15 | |
| the glass drawn flat; its display covers unlit | | -0.96; -0.92 |

The parts add to more than the whole: the fragment shader is large, and
leaving any part out also lets more of it run at once. The lights, not the
paint, lead; the glass's cost is its display covers' lights.

## Decision

Three changes, each with a lever to draw it as before.

1. **The mottle baked once a cockpit** (`interior_paint.wgsl`,
   `interior.rs` `bake_paint`). The opaque parts' own triangles are drawn
   into the occlusion atlas's layout (UV 0, which `atlas.unwrap` lays out
   one to one: 169 of 1.35 million texels of the Catapult's are taken by
   two faces apart) at twice its texels (4096 for 2048, `R8Unorm`, 16 MB),
   each texel the noise at its rest position, then grown three texels past
   each island's edge so the bilinear read never takes an unwritten texel.
   The atlas's texel is 0.54 units of the cockpit, the mottle's finest
   octave a period of 1.04, so the bake holds four texels to it. The noise
   moves to `interior_noise.wgsl`, which the shader and the bake both take,
   so each lattice gradient is the one the procedural paint takes on the
   same device; only the reading between texels differs. The scratches and
   the chips stay per fragment: a scratch is 0.09 units across along its
   fine axis, a chip's finest octave 0.07, far below any atlas a 960 holds.
   `MERCS_COCKPIT_PAINT=procedural` takes the noise per fragment.
   The packages are untouched (memory `rooms-are-exact-blender-packages`).
2. **The lights per cell** (`interior.rs` `Cells`). Each part's corners are
   split at the median of the longest side into 54 cells for the interior,
   8 for the glass, one each for the throttle's lever and the stick's grip;
   each cell's box grows over every face any of its corners is a corner of,
   so whichever corner the device takes a face's flat cell from, the face
   lies in that box. Each frame the CPU marks, for each cell's box placed
   about the eye by its part's rows, the practicals within their reach and
   in front of their face somewhere, and the point lights whose box or
   sphere meets it (a slack of `1e-3` of the coordinates' size); the
   fragment's two loops go over the marked bits in ascending order, so the
   sums are the same sums. A cell's bits ride in the frame block
   (`cells: array<vec4<u32>, 64>`, before the world's shadow terms); the
   vertex takes its cell (stride 60 to 64, attribute 6).
   `MERCS_COCKPIT_CELL_CULL=off` marks every light everywhere.
3. **The shadow tiles gathered** (`interior.wgsl` `lit_by`). The nine
   bilinear comparing taps a texel apart read a 4 by 4 block of texels
   weighted (1 - f, 1, 1, f) a side; four `textureGatherCompare` calls read
   the same compares and the weights are taken in the shader, not by the
   sampler's own sub-texel steps. `MERCS_COCKPIT_SHADOW_TAPS=nine` draws the
   nine taps.

The levers are WGSL overrides (`PAINT_BAKED`, `TILE_GATHER`) given to the
opaque and glass pipelines; `SHADOW_GATHER` was taken by the world's
receivers.

## Evidence

**The 960** (busy ms, mean of two, reversed order; the base `ce830386`):

| Case | base | bake + cells (`65d08aae`) | + gathers (`0f6c9efa`) |
| --- | --- | --- | --- |
| City cockpit: busy | 13.35 | 12.87 | **12.44** (-0.91) |
| interior | 4.29 | 3.75 | 3.41 |
| glass | 1.06 | 1.11 | 1.02 |
| Heavy fight (`--probe debris-review bet1scn1`): busy | 34.76 | 34.50 | **34.15** (-0.61) |
| interior | 3.69 | 3.38 | 3.17 |
| glass | 2.73 | 2.75 | 2.60 |

By lever on the `65d08aae` build: the bake alone 0.50 ms of the city's
interior (`procedural` 4.26); the cells 0.08 ms of the city (`off` 12.95)
and 0.27 of the fight (`off` 34.77: interior 3.55, glass 2.85). The
gathers were timed as a diagnostic shader on that build (12.44, 34.15) and
then built in; the built shader draws the same pixels as that diagnostic
one on the 3090.

**The look** (this PC's 3090, `<lane-scratch>\cockpit-paint\`,
`scripts\stills.sh`, diffed in RGB by `scripts\rgbdiff.py` against the base
run twice): the Catapult, the Commando, the Timber Wolf and the IS Jenner
in `bet1scn1` (day), `bet2scn1` (night, the cockpit's lamps lit) and
`lut4scn1`, each with five explosions staged about the player
(`MERCS_SELFTEST_EXPLOSION`), the self-test's cockpit, pitched cockpit and
chase frames and its stills. The control: 0 pixels in every frame.

- The cells: 0 pixels against `MERCS_COCKPIT_CELL_CULL=off` (night
  cockpit, pitched and shadow frames).
- The gathers: at most one level (743 and 65 pixels of the night
  cockpit and pitched frames) against `nine`; `nine` 0 pixels against the
  build before.
- The bake: the Catapult at most 1 level in its cockpit frames (5 pixels
  of 2 million past 2 in the pitched one, 5 levels); the Commando at most 4
  levels in its cockpit frames and 12 on a few sliver edges in the
  pitched one (185 pixels past 2), where a thin face at an island's seam
  reads its neighbour's grown texels; the Timber Wolf nothing from the bake
  (the Clan's clean finish has no mottle) and at most a level from the
  gathers (10 to 261 pixels a frame); the IS Jenner 0 (it has no remade
  cockpit and keeps the archive's shell); every chase frame 0. The final
  set at `0f6c9efa`: `new2\` (186 frames), the diffs `diff-new2.txt`, the
  sheets `sheets-new2\` (base, new, difference x16).

## Consequences

- Loading a remade cockpit draws two passes once (the bake and its
  growth) and holds a 16 MB texture.
- The interior's light loops iterate set bits; a cell's box is placed by
  its part's rows each frame (64 boxes, 48 practicals and 32 lights: a few
  thousand tests on the CPU).
- What is left: the practicals' and the point lights' work where they do
  reach (each a GGX highlight), and the world's shadow map read where the
  key light lands. The scratches and the chips are still noise per
  fragment.
- **The R2's `census960\census960.ps1` is an old copy that ignores `-Exe`
  and a variant's `EXE=`** and always runs `fleet-bba1d5ce.exe`; this lane
  timed through the repo's copy installed beside it as `census960-cp.ps1`.
  The measurement of the parts above ran on that flight build, whose
  interior code is the base's (no change between them).
