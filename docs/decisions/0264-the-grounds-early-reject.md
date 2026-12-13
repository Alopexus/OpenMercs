# ADR 0264: the ground's early reject (Enhanced's relief ground, by default; `MERCS_GROUND_EARLY_REJECT=off` for before)

Status: **Accepted** (2026-12-09, lane wr10-reject, branch `fleet/wr10-reject` from `5938a1215`), on the owner's
word on checklist 8 (block 13): "It sounds like the visual difference is unnoticable and there is a genuine
performance benefit here to be gained, so we should include this change." and (item 26) "it sounds like we should
run with this on to me. The benefit is good and the obne pixel difference doesn't matter at all." A change of
the picture's cost only, with a far pixel's difference at a depth tie; no `RULE`, nothing in the simulation.

## What draws the relief ground at all

Only **Enhanced** (`GroundRelief::Detailed`, `MERCS_RELIEF`; Classic flies the original's flat floor and draws no
relief ground, ADR 0146 and 0147), and only on **the GPU device** (`hardware.rs`, wgpu: Vulkan on the PCs, Metal
on the Mac, each eye of a headset by the same path); the software rasteriser draws no terrain
(`Device::draws_terrain` is false there). So "the default" here is every Enhanced flight on the GPU device.
Metal has no `SHADER_EARLY_DEPTH_TEST`, so the Mac already drew the ground's offset at the vertex
(`GroundDepth::Bias`, the default there since 2026-10-27); on it this ADR adds only the tiles drawn with no
discard.

## The cause (lane wr9-occlusion, `<imports-share>\remake\world\world-remake-9\occlusion\ground-reject.md`)

In a city the relief ground lies in the plane of the city's paving, whose depth is drawn first (the world
prepass and the world's own faces come before `Command::Terrain`), and loses to it by the floor's depth offset,
by design (a road in the floor's plane stays in front of the ground). Every such fragment is hidden work. It
was shaded because the ground's fragment did two things that, on NVIDIA under Vulkan (the 3090 and the GTX 960
alike), leave the per-pixel depth test until after the shader, whatever `@early_depth_test(greater_equal)`
declares: it **discarded** outside the floor's square (`terrain_ground.wgsl`, `fs_main`), and it **wrote its
depth** (the offset, one step plus the slope, per fragment). Either alone was enough. Counts on the 3090, the
city bet1scn1 from its street (relief fragments shaded / samples passed, the median frame): as flown 313,035 /
2,465; the offset at the vertex alone 309,651 / 2,466; the discard out alone 313,035 / 2,465; **both gone 2,466 /
2,466**. The GTX 960 counted the same. The canyon (sig2scn1) shades little that is hidden: its hidden tiles lie
far behind the walls and are dropped whole by the coarse test, which the discard and the written depth do not
stop.

## What the mend does (`hardware/terrain.rs`)

- **The offset at the vertex**: `ground_depth` chooses `GroundDepth::Bias` (the floor's step at the vertex,
  `vs_offset` and `vs_grid_offset`, and its slope part the pipeline's slope-scaled bias, `GROUND_SLOPE_BIAS`;
  no depth written) unless `MERCS_GROUND_DEPTH` names another.
- **No discard where none could happen**: the grid's tiles that lie wholly inside the floor's square, by a
  margin of a metre and a thousandth of the half side (`inside_square`, measured as the fragment measures it:
  the tile's corners from the anchor, less the eye and the square's centre from the eye), are recorded first
  and drawn by a second grid pipeline whose text lacks the square's discard (`without_square_discard`; the
  text must hold the discard exactly once or no such pipeline is made). The tiles at the square's edge, and
  those with a turned cell, keep the ground's own path and its discard.
- **`MERCS_GROUND_EARLY_REJECT=off`** (`off` alone; any other word, or none, leaves it on): no second pipeline is
  made, no tile is recorded as inside, and the depth is as the device chose it before (`Shader` where it has the
  early test, `Bias` elsewhere): the flown build's path (`wr9-1-ad7c5a1b`). The client's log says which, in one
  line (`terrain: the ground's hidden fragments dropped before shading ...` or `terrain: the ground's early
  reject off ...`).

The mend was built by lane wr9-occlusion on the side branch `fleet/wr9-occlusion-mend` (`4bf51b538`, behind
`=on`) and brought here by cherry-pick with no conflict; this ADR makes it the default.

## The picture

The client built here (`1bcf6ea4b`'s code), the default against `MERCS_GROUND_EARLY_REJECT=off`, on the 3090:
case E, the launcher's environment for each scene from `Fly-Fleet.ps1 -Case E -Scene <scene> -BuildId
wr9-1-ad7c5a1b -DryRun`, both controller levers off, a copy of the owner's graphics file, the Catapult, the
self-test's held walk (bet1scn1 standing at (0, 420, 7.3) m first), whole frames at 1920 x 1080: the stills from
the seat at 10, 20 and 30 s and the end's chase, cockpit and pitched-cockpit frames, six a run. Pixels differing
in RGB, and the greatest channel difference:

| scene (kind) | frames equal | pixels differing (most in one frame) | greatest |
|---|---|---|---|
| bet1scn1 (city, from its street) | 6 of 6 | 0 | 0 |
| mcc4scn1 (city; its walk looks over open dunes) | 4 of 6 | 4 (3, at 20 s) | 62 |
| sig2scn1 (canyon) | 4 of 6 | 3 (2, the end's cockpit) | 42 |
| iva3scn1 (snow mesas, `roads`) | 6 of 6 | 0 | 0 |
| gra1scn1 (sea and piers; its walk looks inland at dusk) | 0 of 6 | 27 (12, at 30 s) | 36 |
| bet2scn1 (night) | 0 of 6 | 45 (13, at 20 s) | 32 |
| buz1scn1 (mesa) | 2 of 6 | 72 (24, at 20 s) | 62 |

Seven scenes, 42 frames, not the ten the lane was asked for: the 3090's gpu lock was shared with four other lanes
and the lane's two hours ended first. Not measured: a base (lut4scn1), out1scn1, wol1scn1,
and the lever off against the flown build directly (lane wr9-occlusion found them equal on the city and the
canyon, and the off path makes the same pipelines and records as before; inferred, not measured here).

Of 2,073,600 pixels a frame, no frame differs in more than 24 (buz1scn1, a band of far specks along its horizon). Most differing pixels are 15 to 40 levels; the
few nearer the eye (the chase frame's foreground under the radar in gra1scn1 and bet2scn1, the pitched seat's
ground in bet2scn1) are 1 to 4 levels in dark ground, below sight.

Every differing pixel was cropped 1:1 and at six times (`<lane-scratch>\world-remake-10\reject\sheets\`):
each is a single ground pixel, nearly all far off at the horizon line, one of the dark specks there changing
tone, where a depth tie between the ground and what lies flat on it is decided by the offset's form (written per
fragment, a step plus the slope by `dpdx`, against the vertex's step plus the rasterizer's slope bias, which are
not equal to the bit; inferred from where they lie, not traced pixel by pixel). None of any size lies near the
eye, on a road or at a structure's foot; one in bet2scn1 (1736, 544 at 20 s) is on the far ground line just
above a distant strip of water. This is the far pixel his word covers. sig2scn1's pixel at 30 s is the one lane wr9-occlusion found, (347, 547), 28 levels.

## The cost

By the GPU's own per-pass rows (`MERCS_SELFTEST_PROFILE_GPU=on`), frames 300 on, means in ms. "Relief" is the
row `world: relief ground`; "busy" is the frame's span less the gap between submissions.

**GTX 960 (the R2), 1920 x 1080**, this branch's client copied there, 40 s walks, two runs each way in reversed
order (r1 / r2):

| scene | relief, early reject | relief, off | busy, early reject | busy, off | difference (spread) |
|---|---|---|---|---|---|
| city bet1scn1 | 0.206 / 0.206 | 1.567 / 1.568 | 9.023 / 9.032 | 10.386 / 10.380 | relief -1.36, busy -1.36 (0.001, 0.009) |
| mcc4scn1 | 3.858 / 3.860 | 4.216 / 4.219 | 7.885 / 7.895 | 8.237 / 8.256 | relief -0.36, busy -0.36 (0.003, 0.019) |
| canyon sig2scn1 | 1.263 / 1.263 | 1.421 / 1.419 | 7.880 / 7.885 | 8.047 / 8.045 | relief -0.16, busy -0.16 (0.002, 0.005) |

The lever off measures as lane wr9-occlusion's flown build did (city 1.565 / 1.568, canyon 1.419 / 1.420).
mcc4scn1's walk from its spawn looks over open dunes rather than its streets, so its relief is mostly seen and
the saving is smaller.

**The 3090, 1920 x 1080**, one run each way (the stills' runs above, 32 s): bet1scn1 relief 0.029 against 0.138,
busy 1.343 against 1.472; mcc4scn1 0.362 against 0.424, busy 1.044 against 1.116; sig2scn1 0.110 against 0.121,
busy 1.017 against 1.033; iva3scn1 busy 1.213 both ways. The 3090's frame is set by the CPU, so the saving does
not show in its frame time. The 3090's rows at 5120 x 1440 were not run again here (lane wr9-occlusion's one
run with the same depth path: the city's relief 0.609 against 0.083, busy 3.085 against 2.649).

## Checks

Clippy over all targets in release, clean; the client's whole suite (`RUST_TEST_THREADS=8`): 1,690 passed, 0
failed, 219 ignored (a first whole run failed only `a_flights_timers_never_wait_on_a_busy_gpu`, the known
flaky timer test, which then passed alone and in a second whole run with the same binary); the 11 replays
matched every checkpoint and the soak's fingerprint is unchanged (`0x59a0704d2ca632d2`).

## The lever back

`MERCS_GROUND_EARLY_REJECT=off`. Not a setting. Its test row (`terrain_grid_tests.rs`,
`the_grids_module_validates`) asserts the default on, `off` (any case, trimmed) off, the inside text less its
discard alone and its module valid, and `inside_square` at the square's edges.
