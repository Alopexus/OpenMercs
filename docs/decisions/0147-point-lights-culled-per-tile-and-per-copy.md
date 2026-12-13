# ADR 0147: The point lights culled per ground tile and per prop copy, exactly

- Status: **Built**, 2026-11-04, by the fleet's `light-cull` lane (round
  five). Drawing only: no `RULE` version, nothing the simulation reads, no
  wire change. Every pixel is lit by the same lights as before: the stills
  below differ from the base build's in no pixel.
- Related: [ADR 0045](0045-the-resident-world-renderer.md)'s light
  gate (task N04) (`hardware/light_gate.rs`, the same idea for the world's meshes),
  [ADR 0052](0052-point-lights-fall-off.md) (the falloff), [ADR 0125](0125-heavy-hits-press-craters-into-the-drawn-ground.md)
  (the craters' parallax), the census `docs/perf/GTX960_FRAME_CENSUS.md`
  (its item 2), and the memory notes `point-light-is-a-box` and
  `a-struct-handed-per-light`.

## Context

The owner's floor for the GTX 960 (the R2): 30 fps at 1080p in a heavy
fight, 60 most of the time. The census put the relief ground's point-light
loop at 1.2 ms of the quiet city's 17.4 ms (`MERCS_LIGHTS_SKIP=ground`),
the lights at 3.4 ms in all, and `MERCS_LIGHTS_MOST=8` saved 4.8 ms of the
heavy fight's 50, 2.7 of it on the ground. The ground
(`terrain_ground.wgsl`'s `ground_point_lights`) and the props
(`instanced.wgsl`'s `point_lights`, and `lamp_light` for the street lamps)
ran their loops over every light at every fragment: up to 32 point lights,
and 16 lamps on the props, each iteration a difference, a division and a
branch before the light could be found out of reach. The world's own faces
are already gated per mesh (ADR 0045); these two passes were not.

## Decision

**The CPU marks, for each ground tile and each prop copy, the lights whose
reach meets what it can draw; the shaders run their loop's own body over
the marked lights alone, in the same order** (`hardware/light_cull.rs`).

- A light left out is one whose term the loop skipped at every fragment of
  that tile or copy (the falloff's `q = d²/r² >= 1`, the box's `|d| > r`
  along an axis, a lamp's `q >= 1`). The marked ones are taken in ascending
  order, so the sum is the same sum, added in the same order.
- **What a tile can draw**: its 16 cells from its origin at its spacing,
  its heights from the lowest to the highest (kept with the slot when its
  heights are taken up), about the eye as the shader takes it
  (`from_anchor - frame.eye`). Where the craters are drawn their parallax
  moves a fragment along the ground by at most six times the pressed
  height; the box is widened by `LIGHT_CULL_ALONG` (six times
  `craters::DEEPEST`, 3 m), and a fragment moved farther (a stack of rims
  can raise the ground past `DEEPEST`) takes every light (`cratered`).
- **What a copy can draw**: a ball about its origin of its mesh's reach
  (the farthest vertex or morph target) times its rows' Frobenius norm (no
  turn and scale of a vertex exceeds it; a card's turn to the eye by its
  basis's length besides), plus the most the wind and the blasts move a
  vertex of its largest sway weight (`|wind| + Σ |push|` times its sway).
  The copies find their lights through a 32 x 32 grid along the ground of
  the lights' squares, then the exact ball test.
- **Every test takes a slack**: 16 units and `1e-4` of the coordinates'
  size (the device's `f32` interpolation and differences are a few steps
  of `1.2e-7`), so a doubt marks the light: a light marked that reaches no
  fragment costs only its own test, never a pixel.
- The marks travel as exact numbers: a tile's as two 16-bit halves in its
  draw record's spare `colour.zw` (a storage load of a float may flush a
  subnormal), handed to the fragment as a flat varying; a copy's as a new
  `Uint32x2` instance attribute at location 15 (the 16th vertex
  attribute; the instance record 100 to 108 bytes).
- **Levers**: `MERCS_LIGHT_CULL=off` marks every light everywhere (the
  loops as they were, the control); `MERCS_LIGHT_CULL_STATS=1` prints the
  cull's figures every 180 calls (tiles or copies a call, lights, marks a
  tile or copy, its CPU time).
- Classic draws no relief ground and no props; its frames are the base's.

## Evidence

**Exact.** Stills on this PC's 3090 (`<lane-scratch>\light-cull\`,
`scripts\stills.sh`, diffed in RGB by `scripts\rgbdiff.py` against the
base `726d1187` run twice): the self-test's cockpit, pitched cockpit and
chase frames with five explosions staged on the ground about the player
(`MERCS_SELFTEST_EXPLOSION`) on `bet1scn1` (the city), `bet2scn1` (the city
at night, its street lamps lit), `lut4scn1` (the base), `gra3scn1` (the
desert) and `bet1scn1` under the Classic preset; and the heavy fight (the
debris review's cost run, `MERCS_DEBRIS_REVIEW_COST=1`, `_COST_FIRE=1`,
blasts, fires and craters) on `bet1scn1` and `bet2scn1` at frames 40, 120
and 240. 84 frames: the control 0 pixels, the change **0 pixels** in every
one.

The cull's figures in the fight (`MERCS_LIGHT_CULL_STATS=1`, this PC's
3090, `bet1scn1` and `bet2scn1`): the ground's call held 281 and 290 tiles
and the 32 lights the frame hands, 1.57 and 1.47 lights marked a tile, the
cull 0.07 ms of CPU a call; the props' call 313 and 503 copies of 20.4
lights and lamps, 8.0 and 7.6 marked a copy.

**The GTX 960** (`tools/perf/census960/census960.ps1 -Exe ... -Variants
"base|nocull:MERCS_LIGHT_CULL=off|old:EXE=<base>"`, GPU busy by the GPU's
own timers, each case twice in reversed order):

GPU busy, ms (rows: the base `726d1187`; the cull with
`MERCS_LIGHT_CULL=off`; the cull, `66e85ec1`), run `lc1`
(`<lane-scratch>\light-cull
261104-144823-lc1`):

| Case | base | cull off | cull | change |
| --- | --- | --- | --- | --- |
| City, cockpit (`bet1scn1` self-test): busy | 17.30 | 17.40 | **16.95** | -0.35 |
| ground | 8.61 | 8.68 | 8.31 | -0.30 |
| props | 0.53 | 0.56 | 0.48 | -0.05 |
| Heavy fight (debris review cost run): busy | 41.64 | 41.51 | **40.60** | -1.04 |
| ground | 13.97 | 13.77 | 13.09 | -0.88 |
| props | 0.86 | 0.96 | 0.72 | -0.14 |

The repeats agreed within 0.08 ms. The CPU's frame did not move beyond
its noise (city 9.14 / 9.06 / 8.93 ms). The fight's plumes now cost 13.1
ms, not the census's 21.3: the plumes lane's work is in the base.

**Less than the census's 1.2 ms quiet and about 3 in the fight.** The
census's `MERCS_LIGHTS_SKIP=ground` sets the light count to none, which
skips the lights that do reach pixels too. What the cull leaves is those:
the player's own bolts and the fight's blasts light the ground about the
player, which fills the cockpit's view.

**A finer cull was tried and taken back.** The finest tile is 64 m across
and a blast's light 15 m, so a light marked for a near tile runs over all
of it. Cutting each tile into 4 by 4 parts (16 m at the finest), the
fragment reading its part's word from its draw record (the record 32 to
96 bytes), was exact too (the same 84 stills, 0 pixels) but slower on the
960, run `lc2` (`...
261104-151143-lc2`):

| Case | base | per tile | per part |
| --- | --- | --- | --- |
| City, cockpit: busy | 17.30 | **16.96** | 17.07 |
| ground | 8.61 | 8.32 | 8.43 |
| Heavy fight: busy | 41.62 | **40.58** | 40.85 |
| ground | 13.97 | 13.07 | 13.34 |

The read costs more than the lights it leaves out (`e7bbb70a`, reverted
by `f21f1889`).

## Consequences

- The ground's and the props' per-fragment cost now follows the lights
  near each tile or copy, not the frame's count: a fight's 32 lights cost
  the ground what the one or two near each tile cost.
- The CPU pays a box test a tile per light and a grid lookup a copy:
  about 0.07 ms a call on the ground in the fight on the 3090, and the
  props' whole recording, the cull with it, 0.08 ms a call.
- A new loop over a light list on another pass can take the same masks:
  `light_cull::box_mask` for a box, `light_cull::Field` for balls.
- Not done here: the cockpit interior's 32 lights (`interior.wgsl`, 1.2 ms
  of the quiet city's lights) loop unculled still; the cockpit's lights
  are a different set (each lights the whole interior's box).
