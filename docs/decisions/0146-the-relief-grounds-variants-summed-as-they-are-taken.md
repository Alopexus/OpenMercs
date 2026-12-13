# ADR 0146: The relief ground's variants summed as they are taken, and no layer the blend cannot show

- Status: **Built**, 2026-11-04, by the fleet's `ground-variety` lane
  (round five). Drawing only: no `RULE` version, nothing the simulation
  reads, no wire change. The look is kept: both changes are exact (the
  stills move by at most one level, the rounding of a sum taken in another
  order). Classic draws no relief ground and is untouched.
  **Amended** 2026-11-05 by round six's `ground-var2` lane: the variety
  measured part by part on the 960 and its noise layers packed, exact
  (the amendment at the end).
- Related: the GTX 960's frame census
  (`docs/perf/GTX960_FRAME_CENSUS.md`, its ranked list's first item), M8's
  variety (`resident_world/terrain_variety.rs`,
  `hardware/terrain_variety.wgsl`), M9's remade sheets (the same block in
  `world.wgsl`), the memory notes `time-gpu-work-by-the-gpus-timers`,
  `rgba-diff-reads-alpha-only` and `a-shader-error-draws-nothing`.

## Context

The owner's floor for the GTX 960 (the R2): 30 fps at 1080p in a heavy
fight, 60 most of the time. The census found every ordinary flight
GPU-bound and the relief ground the largest pass (the city's cockpit 8.69
of 17.4 ms). `MERCS_TERRAIN_VARIETY=off` saved 5.0 ms there and
`MERCS_TERRAIN_VARIANTS=off` 3.3. Its reading was that warps pay for four
32 m cells where most pixels need one, and its ways to keep the look were
a cheaper join test, the minor cells' albedo alone, and one cell at the
coarse levels.

## What was measured

Every figure is the 960's own timers (`MERCS_SELFTEST_PROFILE_GPU=on`)
over SSH at 1920x1080, the census's cockpit self-tests (`city` bet1scn1,
`desert` gra3scn1, `hills` dou1scn1) under the launcher's Enhanced flight
settings, each case twice with the order reversed (`census960.ps1` with
an `-Exe` parameter; the repeats agreed within 0.1 ms). The base is
`726d1187` built as `fleet-ground-variety-726d1187.exe`; the candidates
one build with a lever choosing the path (`MERCS_TERRAIN_VARIETY_PATH`,
during the measurement a set of bits).

GPU busy and the relief ground's pass, ms:

| Path | city busy | city ground | desert busy | desert ground | hills busy | hills ground |
| --- | --- | --- | --- | --- | --- | --- |
| base `726d1187` | 17.26 | 8.55 | 15.77 | 7.94 | 14.25 | 6.38 |
| `full` in the new build | 17.23 | 8.54 | 15.78 | 7.95 | 14.23 | 6.38 |
| summed (`sum`) | 14.68 | 6.01 | 13.30 | 5.51 | 12.48 | 4.67 |
| summed, no unseen layer (`layers`, the default) | **13.65** | **4.97** | **12.30** | **4.49** | **11.68** | **3.85** |
| `layers` + hard joins under 1-2 px (`far`) | 13.69 | 5.02 | 12.31 | 4.49 | 11.62 | 3.79 |
| `layers` + normal and ORM at 8x anisotropy | 14.18 | 5.51 | 12.66 | 4.87 | 11.99 | 4.12 |
| `layers` + `far` + every sample at 8x | 13.63 | 4.95 | 12.19 | 4.40 | 11.46 | 3.63 |
| `layers` with both layers in one walk (`fused`) | 14.07 | 5.40 | 12.63 | 4.84 | 11.91 | 4.08 |

The first round of candidates, each on the summed path (city ground):
`far` 6.03, the minor cells' albedo alone 6.25, normal and ORM at 8x 5.95,
every sample at 8x 5.86, only the cells a pixel needs walked in turn
(`compact`, a dynamic loop) 6.33, `far` + albedo + 8x + compact 6.18.

The built path (`2d92d89c`, `fleet-ground-variety-2d92d89c.exe`) against
its own control (`MERCS_TERRAIN_VARIETY_PATH=full`), the same way, with
the census's staged heavy fight (`--probe debris-review bet1scn1` under
the cost run's levers) added:

| Case | `full` busy | default busy | `full` ground | default ground |
| --- | --- | --- | --- | --- |
| City | 17.26 | **13.59** | 8.57 | **4.93** |
| Desert | 15.75 | **12.27** | 7.93 | **4.46** |
| Hills | 14.27 | **11.69** | 6.39 | **3.83** |
| Heavy fight | 41.51 | **35.17** | 13.86 | **7.54** |

The base build's fight, the same way: 41.51 busy, 13.84 ground (`full`
is the base to the pixel and to the timer).

Raw logs: `<lane-scratch>\ground-variety\r2\results\`
(`20261104-131943-gvbase`, `-133438-gvp1`, `-141223-gvp3`, `-gvfinal`,
`-gvbasefight`).

**What this says.** The census's reading was half right. The warps do pay
for every cell any of their pixels needs, but nothing that cut the cells
or the samples paid much: hard joins at a distance saved nothing (the far
strip is a thin band under the horizon), the minor cells' albedo alone
cost more than it saved, and capping the anisotropy of some samples cost
more than it saved (the samples no longer share one set of gradients).
The cost was in how M8's loop was written: each cell's taps were kept in
a private array of four structs (`var taps: array<VarietyTap, 4>`) and
weighed after, with the cells, anchors and shares in arrays too. Indexed
in a loop, the driver keeps such arrays in memory rather than registers;
2.5 ms of the city's 8.5 was that. The rest came from taking a layer the
blend then hid: inside a patch of the variant (troughs, valleys, the broad
patches) the paired layer was taken whole and multiplied by zero.

## Decision

1. **The taps are summed as they are taken** (`variety_sum`,
   `VarietyLattice`): the weights `variety_lead` gives (each cell's share
   times its height to the edge's power, over their total) summed as each
   cell is sampled and divided by the total at the end, the cell, its
   anchor and its share worked out from the lattice's base cell, its
   direction across each join and each axis's share, with no array. The
   same arithmetic in another order: the stills move by at most one level.
2. **No layer the blend cannot show.** `blend_edge` is 0 for any heights
   at `wb <= 0.2 edge` and 1 at `wb >= 1 - 0.2 edge` (the heights' lead
   is at most a quarter of the edge either way), and `mix` at 0 or 1 is
   the one layer to the bit. So where the variant's weight is 1 the paired
   layer is not taken, and where it is under `0.2 edge` the variant is not
   (a margin of 0.001 keeps it exact). Exact: the stills move by at most
   one level, all of it the sum's rounding.

Both are the default. `MERCS_TERRAIN_VARIETY_PATH=full` is M8's path to
the pixel (the control: the base's frames, 0 pixels apart in all 18
stills); `sum` is step 1 alone. The remade sheets' draw (`world.wgsl`)
reads the same block and takes the same path. Hard joins, the minor
cells' albedo alone, the anisotropy caps, the compact walk and the fused
walk were measured and left out (the table); their code is not kept (the
lane's patch `<lane-scratch>\ground-variety\p3-all-paths.patch`).

## Look

Stills on this PC's 3090, the self-test's frames (cockpit, cockpit pitched
down 30 degrees, chase) on the city, the desert and the hills, and a high
free-camera view over each, at the same frames as the base, differenced in
RGB (`rgbdiff.py`). The base twice (the control): 0 pixels apart in all 18
frames. `full`: 0 pixels. `sum`, `layers` and the default: at most 1 level
anywhere (the built default: 51 pixels of the 18 frames' 37 million
differ at all, each by one level). For the record: `far` at most 9 levels in under 300 pixels; the
8x normal and ORM at most 13; every sample at 8x at most 34; the minor
cells' albedo alone up to 225 on near grass (a different bump in the join
bands), rejected on look as well as cost. Frames:
`<lane-scratch>\ground-variety\stills\` (`base1`, `base2`, `p-<path>`,
the built path's `final`, `final-full`, `final-sum`; base, default and
the difference side by side in `..\sheets-final\`).

## Consequences

- The city's cockpit falls from 17.3 to 13.6 ms of GPU work on the 960,
  the desert from 15.8 to 12.3, the hills from 14.3 to 11.7: every
  ordinary cockpit flight timed is under 16.7 ms with 3 ms or more to
  spare. The heavy fight falls from 41.5 to 35.2 ms (the ground 13.9 to
  7.5), 1.9 ms over the 30 fps floor. The chase view, where the ground fills more of the screen, could
  not be timed over SSH (the census's note); the census estimated the
  city's at 19-20 ms, and the ground's share of it should fall by more than
  the cockpit's 3.6 ms.
- The relief ground with every variety on (4.93 ms in the city) now costs
  less than it did with the variants off (5.35) and is about 1.2 ms over
  the variety off (3.72, the census's figures).
- The fight's 41.5 ms is this round's candidate (`726d1187`, the plume
  and crater lanes' work in), not the census's 50.1.
- Single player is untouched: `lane-sp-check.sh` at `2d92d89c`, 11 of 11
  replays matched, soak fingerprint `0x59a0704d2ca632d2` unchanged.

## Amendment (2026-11-05): the variety's remaining cost, part by part

By round six's `ground-var2` lane (two agents). Drawing only, Enhanced
only: no `RULE`, nothing the simulation reads, no wire change. The look is
kept to the bit.

### Why

On the 960 the windowed cockpit's GPU frame sits at about 16.6 ms, on the
60 fps line. The variety still cost 1.3 to 1.5 ms of the ground pass on
the round-five flight build `8b2d6dc8` (busy / ground, ms):

| Case | base | variety off | variants off | macro 0 | no variant layer or rock |
| --- | --- | --- | --- | --- | --- |
| City | 12.15 / 4.73 | 10.71 / 3.27 | 11.74 / 4.32 | 12.10 / 4.67 | 12.27 / 4.85 |
| Desert | 11.02 / 4.18 | 9.53 / 2.68 | 10.63 / 3.79 | 10.95 / 4.12 | 11.07 / 4.24 |
| Hills | 10.56 / 3.55 | 9.28 / 2.25 | 10.18 / 3.16 | 10.52 / 3.49 | 10.61 / 3.58 |

So the cells (the variants) are only 0.4 ms of it.

### The instrument

`MERCS_TERRAIN_VARIETY_PROBE=<bits>` (`variety_path.rs`, `081e8266`; four
bits added since): each bit knocks one part out, the look changing with
it, and the part's cost is the pass's time against the control. The bits
are listed at `terrain_variety.wgsl`'s `VARIETY_PROBE`; the naga test
`every_variety_path_validates` parses and validates every bit alone and
all at once. Measured as above, the 960's own timers over SSH at
1920x1080, the census's cockpit self-tests (`city` bet1scn1, `desert`
gra3scn1, `hills` dou1scn1) and the staged heavy fight (`fight`,
`--probe debris-review bet1scn1` under the cost run's levers), each case
twice with the order reversed; the repeats agreed within 0.07 ms but for
one pair (0.10).

The city's ground, against 4.73-4.75 ms with nothing knocked out:

| Part knocked out | Ground |
| --- | --- |
| The noise but layer 0 (bit 64; the warp, the fine breakup and the macro variation, and the breakup's share of the rock and the patches) | -0.41 |
| The variant's surface map (2048) | -0.32 |
| The minor cells (only the point's own cell, 1) | -0.17 |
| The paired normal map (4) | -0.17 |
| The paired ORM map (2) | -0.15 |
| The variant layer and the variety's rock (128, 256) | -0.11 |
| The paired albedo (512) | -0.11 |
| The heights' lead and the cells' turn (8, 16) | -0.13 |
| The emission map (1024) | -0.08 to -0.10 |
| The field's nearest texel, not filtered (32) | -0.06 |
| The cells' warp fetch alone (16384, item 17's layout) | -0.04 |
| The macro variation's fetch alone (65536) | -0.03 |
| The fine breakup's fetch alone (32768) | -0.02 |
| The normal fetched, its value unused (4096) | +0.01 |
| The lead of 4 as two squares (8192) | 0.00 |

Most of bit 64's 0.41 was the look it changed (less rock, other patches):
the three fetches it removes cost 0.09 between them. Layer 0's fetch alone
(131072) cannot be timed this way: its patches at 0.5 put both layers on
every pixel (+0.92).

### What was built and what it gave

1. **The bake's layers packed for the variety**
   (`ground_noise::PACKED_LEVER`, `MERCS_GROUND_NOISE_PACKED`, on by
   default). Item 17's three layers held the variety's eight channels in
   all three (its patches in layer 0, its macro variation in layer 1, its
   cells' warp and the bake's mark in layer 2) beside N12's three. Now
   layer 0 is the warp and the patches, layer 1 the macro variation and
   the mark, layer 2 N12's variation and spots and the mark again; a
   varied fragment reads layers 0 and 1 (and the fine breakup) and N12
   layer 2 alone. The same noises on the same texel grid in the same
   bytes (a CPU test, `the_packed_layers_hold_the_same_noises`, holds the
   layouts to the same noises), so every pixel is as before. `off` is item
   17's layout, said on the bake's console line.

   The first form kept layer 1's texel from the mark's fetch at the top
   to the macro variation at the end, and cost **0.33 ms more** in the
   city (5.06-5.07 against 4.75): held across the cells' loops, its three
   values most likely took registers the loops wanted (not confirmed with a
   shader disassembly). Fetched again where it is used
   (the same texel, from the cache) it saves 0.11-0.18 ms against item
   17's layout. That is the default.
2. **No emission map where nothing emits** (path bit 4,
   `MERCS_TERRAIN_VARIETY_PATH=emission`; not the default). The glow
   reaches a pixel only as `emission * emits`, and `emits` is the
   material's `flags.z` mixed with the steep rock's, so where both are 0
   the pixel is the same without the sample. On item 17's layout it saved
   0.08-0.10 ms in every case; on the packed one it cost 0.01-0.04 ms more,
   and 0.11 in the fight. Kept as a word, not a default.
3. **The variant's maps as BC7** (the second candidate, measured only).
   They are BC7 already: the trace (`MERCS_TEXTURE_COMPRESSION_TRACE=1`)
   on the city lists 83 maps of 2048 with 12 levels, all `Bc7RgbaUnorm`
   and all found by their recipe, none encoded (their 1770 MiB
   uncompressed is the textures line's 1792 MiB of maps less a few small
   ones), and the variant's two maps come by that road
   (`resident_world::textures`'s `blend_pair`, blocks by the variant's
   recipe). There is no format cut to make; the surface map's 0.32 ms is
   a second set of 2048 maps sampled at up to four cells.

The ground, ms, on the 960 (one build, `fleet-ground-var2-c2.exe`, with
levers; `old` is item 17's layout and the round-five path, the base's
code to the pixel; the base's desert, hills and fight from the run before,
`gv2G1`, where `old` read 4.19, 3.59 and 7.37):

| Case | base `081e8266` | `old` | packed, layer 1 held | packed (default) | packed + no emission map |
| --- | --- | --- | --- | --- | --- |
| City | 4.73 | 4.75 | 5.07 | **4.61** | 4.65 |
| Desert | 4.18 | 4.20 | | **4.06** | 4.07 |
| Hills | 3.55 | 3.57 | | **3.46** | 3.47 |
| Fight | 7.34 | 7.38 | | **7.20** | 7.31 |

The built default (`667305cd`, `fleet-ground-var2-c4.exe`) against the
base and against itself with `MERCS_GROUND_NOISE_PACKED=off`, the same
way, busy / ground, ms, with this PC's 3090 beside (its own timers, the
same self-tests at 1920x1080, the default's path through the earlier build's
levers; the 3090 is shared with other lanes' GPU work and its busy figures
spread up to 0.6 ms, so read its ground only):

| Case | 960 base | 960 default | 960 `PACKED=off` | 3090 base ground | 3090 default ground |
| --- | --- | --- | --- | --- | --- |
| City | 12.17 / 4.74 | **12.04 / 4.62** | 12.17 / 4.74 | 0.85 | 0.79 |
| Desert | 11.01 / 4.18 | **10.90 / 4.07** | 11.02 / 4.19 | 0.62 | 0.62 |
| Hills | 10.58 / 3.56 | **10.48 / 3.46** | 10.59 / 3.56 | 0.65 | 0.65 |
| Heavy fight | 30.54 / 7.34 | **30.41 / 7.21** | 30.60 / 7.39 | 1.21 | 1.12 |

So the cut is 0.10-0.13 ms of the 960's frame: real, repeatable, and
small. What is left of the variety's 1.3-1.5 ms is its texture samples
(three paired maps and two variant maps at up to four cells, and the
cells' own arithmetic), none of which has an exact cut; the cuts round
five tried that change the look (hard joins far off, the minor cells'
albedo alone, capped anisotropy) saved nothing or cost more.

No exact cut was found for the paired maps (about 0.15 ms each), the
minor cells (0.17) or the lead's power (0). One not timed: where a
riverbed meets the rock, `slope_surface` is computed twice; computing it
once is exact.

### Look

Stills on this PC's 3090 as before (the self-test's cockpit, cockpit
pitched down and chase frames, and the high free camera's, on the city,
the desert and the hills: 18 frames), differenced in RGB (`rgbdiff.py`):
the base twice, 0 pixels apart (the control); the built default, its
`old` path, the first packed form with the emission skip and the default's
form with it each **0 pixels** from the base in all 18 frames, no channel
of any pixel by one level. That the stills
read the bake at all: `MERCS_GROUND_NOISE=live` moves every frame (up to
234 levels where the patches move). Frames:
`<lane-scratch>\ground-var2\stills\` (`base1`, `base2`, `final`
the default, `old`, `cut` the first form with the skip, `c3` the default's
form with it, `live`).

### Raw logs

`<lane-scratch>\ground-var2\r2\results\` (`20261105-023732-gv2B1`,
`-031657-gv2P1`, `-034835-gv2P2`, `-042518-gv2C1`, `-044759-gv2G1`,
`-050044-gv2C2`, `-052427-gv2C3`, `-054814-gv2F1`) and this PC's
`<lane-scratch>\ground-var2\pc\`; the runner `r2\r2gv2.sh` with the
census's script `census960-gv2.ps1`, summed by `census960.py`.
