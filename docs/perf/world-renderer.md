# The world renderer, CPU against GPU

Task F3 of the Enhanced world and VR plan,
measured with [the standard run](baseline.md) (B3) and B1's per-pass GPU
timers. [ADR 0045](../decisions/0045-the-resident-world-renderer.md) is the
decision these figures feed.

## T3e: what glows (wave 3, stage A)

A recipe's lights (ADR 0047, decision 12) cost **no memory**: they ride in
the ORM's alpha, which every map already had. They cost **no generation
time**: the sixteen recipes with lights, made at 2048 alternately with and
without them in one sitting, took 31.6 and 33.6 s against 32.4 and 32.0 s.
On the GPU, a material's fragment gains a `max`, a clamp, two multiplies
and a subtraction, and the fog a multiply, a subtraction, a `max` and an
add, beside four anisotropic samples and the highlight it already did; the
ORM was already sampled whole.

The standard run on `sig2scn1` (Enhanced, 4K, GPU world, mips off, remade
textures at 2048: 22 images dressed, two of them with lights), the frozen
base `base-wave3a.exe` and this build interleaved twice, **under the heavy
load of eight other lanes** (others' CPU 48-84%, the GPU frame span 19-25 ms
where a quiet one is 2.5): every replay matched its 70 checkpoints, no
error, "glyph atlas filled" three times in each as in the base. Ms:

| | frame span | world: fans | interior: opaque | world / interior |
| --- | ---: | ---: | ---: | ---: |
| base, round 1 | 21.77 | 2.049 | 1.764 | 1.16 |
| T3e, round 1 | 18.97 | 2.161 | 1.667 | 1.30 |
| base, round 2 | 24.74 | 2.314 | 1.850 | 1.25 |
| T3e, round 2 | 22.29 | 2.141 | 1.664 | 1.29 |

The load moves every row by more than the change could; the world row's
means (2.18 against 2.15 ms) agree, and the ratio to the interior rose a
little. A quiet rerun is the coordinator's, with the wave's figures.
Folders: `imports/remake/world/t3e/perf-2026-10-04/`.

## V4: a head turned 90 degrees, on the stand-in (wave 3, stage A)

V4 tracks the head in the cockpit ([ADR 0046](../decisions/0046-vr-through-openxr.md),
section 10), so an eye can look far off the cockpit's forward and the
gather's frustum (`views::enclosing_frustum`) widens to take it: at a right
angle, nearly a half-space. **Measured under load** (eight other stage-A
lanes building and rendering; the GPU read 100% busy from another lane's
test just after the run), interleaved in one process
(`vr_frames::eye_tests::a_turned_head_costs`): the VR frame at 2016×2240
an eye, the HUD off, the head ahead against the head turned 90 degrees
left, twelve rounds of twenty frames of each after ten to warm. Ms,
median; *composed* is the CPU composing, submitting and copying, *to idle*
until the device has finished; *kept* is the objects the gather drew
(`GatherStats::drawn`).

| | head ahead: composed, to idle | turned 90 left: composed, to idle | kept |
| --- | ---: | ---: | --- |
| Enhanced, CPU world | 7.80, 53.4 | 6.08 (0.78×), 53.3 (1.00×) | 57 → 86 |
| Enhanced, GPU world | 7.14, 43.8 | 5.57 (0.78×), 45.7 (1.04×) | 57 → 86 |
| Classic, CPU world | 5.47, 47.6 | 3.66 (0.67×), 44.5 (0.93×) | 57 → 86 |
| Classic, GPU world | 5.13, 50.4 | 3.43 (0.67×), 46.1 (0.92×) | 57 → 86 |

**What it says.** The turned head's CPU frame is *cheaper*, not dearer:
the gather keeps half as many objects again, but the dash's screens and
most of the world leave the eyes' fields. Both fit the 11.1 ms budget on
the CPU with 3.3 to 7.7 ms to spare. *To idle* here is the shared GPU's
queue, not this frame's work (V3 measured it within 0.3 ms of *composed*
on a quieter GPU), so the GPU's share wants a quiet window: this test, run
alone with `--nocapture`.

## G4: the ground relief drawn (wave 3, stage A)

The relief drawn in the floor's place (ADR 0048 *9*), Enhanced, the GPU
world, mips off, ground detail on (the standard run's ground-on flights,
strength 1). Runs under `imports/remake/world/g4/perf-02/` (before the one
draw a view) and `perf-03/`; **all taken under heavy load** (others' CPU
30-55%, peaks 60-87%), base (`base-wave3a.exe`, the flat floor drawn over
the relief) and G4 interleaved in one sitting, so read the rows, not the
totals (the GPU frame moved by -41% and +34% between the two rounds' pairs).

| ms, mean | world row: floor / ground | per-frame worst after the first |
| --- | ---: | ---: |
| 4K, round a | 0.72 / 4.46 | 59 / 22 (whole frame, hold off) |
| 4K, round b | 0.40 / 1.29 | 127 / 56 |
| 4K, G4 with the rule off | 0.51 | 48 |
| 2016×2240, two views, G4 rule off / on | 0.25 / 0.86 | 38 / 31 |

The ground is charged to the world's row (*world: fans*). Round a's figure
swung from frame to frame (its median 2.5 ms, p10 0.28, p90 12.7), round
b's held; **about 0.9 ms of GPU at 4K and 0.6 ms for two eyes is the
quieter reading**, against 0.05 ms for the debug view's in F6 (a single
pass over the same tiles, measured quiet). The CPU's compose was within the
load's noise of the flat floor's (lower in both rounds); before the ground
went into one draw a view (`perf-02`) it read 9 ms more, about a thousand
draws a view.

**No tile is made in the frame that draws it while flying**: the log line
for a frame that makes more than 4 ms of tiles never appeared in the
flights. **The mission's first frame** makes about a thousand (80-115 ms in
these runs, the client's log line), so frame 0, the worst of every run,
read 193-242 ms with the ground and 99-245 without: the load swings it
more than the tiles do.

**An instrument** (`relief_ground::tests::the_grounds_cost`, a GPU test):
a 4K frame of nothing but ground, 1,237 tiles of a rough relief seen from
12 m looking at the horizon, the median of 30 frames' wall time over
nothing drawn: the floor quad +0.1 to +0.4 ms, **the ground +0.7 to +1.5
ms**, the debug view's pipeline (two draws a tile) +3.6 to +11 ms, all under
the same load. With the ground's fragments made trivial the ground still
cost +0.7 to +1.0, and with its vertices all culled nothing: the cost is the
rasterising of about 630,000 triangles with a depth written per fragment.
Fewer tiles at the coarse levels is the lever (ADR 0048, open question 7).

## T5: the remade sky (wave 3, stage A)

`MERCS_SKY=remade` (ADR 0047, decision 13): one full-viewport pass behind
the world, its colour read per fragment from the direction. **Everything
here was taken under heavy load**: eight other workers' builds, Blender and
clients took 36% to 99% of the CPU, and the GPU frame span of one build and
setting moved between 4.8 and 18 ms. Build `ba4f7ba` for the isolated test
and a build of `1eaf6f6` for the standard run (the same sky); control the frozen
`base-wave3a.exe`. Folders under
`<imports-share>/remake/world/t5/`.

**The upper bound, isolated** (`hardware::sky`'s
`what_the_remade_sky_costs`, a GPU test): the sky over a whole frame with
nothing in front of it, drawn twenty times a frame against the same frame
without it, twenty alternated rounds. **About 0.7 ms at 3840×2160, and
about 0.8 ms for a pair of 2016×2240 eyes (0.4 an eye)** with the shells'
pass (`27829ec`; 0.5 at 4K before it), means and medians within 0.05 of
each other. In flight the world covers most of the frame and
the sky shades only what it leaves.

**The standard run** (`perf-ab-1/`, Enhanced, the GPU world, the original's
images, one repeat, base and remade alternated in two rounds; the sky's
pass is charged to *world: fans*; every replay matched its 70 checkpoints
and drew the Catapult from its package). Ms:

| | world: fans | interior: opaque | GPU frame |
| --- | ---: | ---: | ---: |
| 4K, base, round 1 | 0.324 | 1.220 | 4.77 |
| 4K, remade sky, round 1 | 0.412 | 1.390 | 16.43 |
| 4K, base, round 2 | 0.642 | 1.784 | 18.30 |
| 4K, remade sky, round 2 | 0.626 | 1.793 | 22.37 |
| 2016×2240, two views, base, round 1 | 0.268 | 1.052 | 26.73 |
| 2016×2240, two views, remade sky, round 1 | 0.271 | 1.086 | 26.47 |
| 2016×2240, two views, remade sky, round 2 | 0.372 | 1.337 | 17.50 |

The base's second eye-pair run crashed on the starved machine (exit
`0xC0000409`, an allocation the commit limit refused) and has no figures.
**What it says**: the world row moves with the load (it doubled between
the base's two rounds) more than with the lever; the remade sky's share of
it is within the noise, at most about 0.1 ms in the standard run's view,
which faces mostly down a canyon. The isolated bound above is the figure
to plan by; a quiet rerun belongs to the coordinator's end-of-wave figures.

## T4: the remade textures (wave 2, stage C)

`MERCS_TEXTURES=remade` (ADR 0047, decision 10) on the GPU world, the
standard run on `sig2scn1`, the Enhanced preset (the textures reach the
linear filter alone), the remade maps at 2048 made before the world went up
(`baseline.py --textures remade`, which sets `MERCS_TEXTURES_WAIT=1`): 22 of
the world's images dressed by 19 materials, 1,216 MiB of maps. Every replay
matched all 70 checkpoints, every log drew the Catapult from its package and
reported no error; the profile's "glyph atlas filled" lines came as many in
the base build's runs as in T4's. Build `15f0833`; control the frozen
`base-331aa26`. **All of it under heavy load**: other workers' builds and
clients took 13% to 91% of the CPU, and the GPU frame span moved between 1.9
and 6.8 ms for one build and setting. So the world row is read beside
*interior: opaque*, which the textures cannot reach. Folders under
`<imports-share>/remake/world/t4/perf-1/`, run in
the order base, off, on (two repeats, both resolutions), then on and off
again at 4K (one repeat). Ms:

| | world: fans | interior: opaque | world / interior |
| --- | ---: | ---: | ---: |
| 4K, base | 0.503 | 1.833 | 0.27 |
| 4K, T4 textures off | 0.747 | 2.452 | 0.30 |
| 4K, T4 textures on | 1.423 | 1.350 | 1.05 |
| 4K, T4 on, round 2 | 0.811 | 0.910 | 0.89 |
| 4K, T4 off, round 2 | 0.230 | 0.899 | 0.26 |
| 2016×2240, base | 0.240 | 0.992 | 0.24 |
| 2016×2240, T4 textures off | 0.214 | 0.877 | 0.24 |
| 2016×2240, T4 textures on | 0.440 | 0.597 | 0.74 |

**What it says, as far as load allows**: with the option off the world row
is the base build's (the frames are identical too). On, the world row rises
from about a quarter of the interior's to about the interior's own: in the
quieter round 2, 0.23 to 0.81 ms at 4K, so **about 0.6 ms of GPU at 4K and
about 0.25 ms per eye** at 2016×2240. That is the `enhanced` variant's work
per fragment on every world face (three 2048 maps sampled trilinearly with
16 anisotropic taps, the sun's highlight) plus a fourth, one-texel emission
map; it is well inside the 4K-at-60 and 90 Hz budgets, and block compression
would cut the maps' bandwidth by four. The CPU's phases and the whole frames
moved with the load, not the lever (the maps are made and uploaded before
the world goes up here; in a flight they are made on another thread and the
frame binds one a frame). It wants a quiet rerun before the owner's numbers
are quoted.

## F5: a frame drawn for two views (wave 2, stage B)

F5 draws the world's passes once per view (ADR 0045, section 7): the
gather, the sort, the lights and the dash's instruments once a frame, the
world, the remade Mechs, the interior and the stage's faces, sprites,
shadows, particles and glows once a view. **One view draws the frame it
drew before**: the same commands, and self-test frames identical to the
base build's in every pixel under both renderers and presets.

**All of these were taken under load**: other wave-2 workers shared the
machine and its GPU throughout (others' CPU 15% to 40% in every run, the
GPU at 93% to 100% busy). The GPU's per-pass rows swung by a factor of two
to ten between runs of the same build (the *world: uploads* and *HUD panes*
rows from 0.5 to 4 ms and more), so **no GPU figure here is a cost**; the
CPU's phases held better. Build `world/f5-multi-view` at 25e3f17 (the
measurement at c714175); control `base-582c8d7.exe`. Every run matched all
70 checkpoints, drew the remade Catapult from its package and had no
"reported an error"; "glyph atlas filled" as at base (15 a run under
Enhanced, per eye and at 4K alike, and 3 times in the preview's 4032×2240
frame, as the base build at 4032×2240 with one view). Folders under
`<imports-share>/remake/world/f5/`.

**One view against the base build** (`perf-1/base-n1`, `perf-1/f5-n1`,
`baseline.py compare`, one repeat each, run back to back): every row moved
by the load, in both directions (the GPU frame +34% to +183% at 4K, the
whole frame's median −51% to +120%), with the GPU's command stream the
same. Nothing to read from it but the load; the frames say the work is the
same.

**What a second eye costs, interleaved** (`views::tests::a_second_eye_costs`,
two runs a few minutes apart): `sig2scn1`'s cockpit at 2016×2240 an eye,
one eye in a frame of its own against two side by side, 240 frames of each
alternated in one process, so both see the same load. The world's passes
alone (no HUD; the flight stands still, so the dash redraws no page). Ms,
median; *composed* is the CPU composing and submitting the frame, *to idle*
until the device has finished it.

| | composed, one eye / two | to idle, one eye / two |
| --- | ---: | ---: |
| Enhanced, CPU world | 3.28, 3.80 / 4.59, 5.31 (1.40×) | 4.79, 5.16 / 6.91, 6.86 |
| Enhanced, GPU world | 2.96, 3.64 / 4.30, 4.98 (1.37× to 1.45×) | 4.52, 5.09 / 7.51, 6.71 |
| Classic, CPU world | 1.95, 2.31 / 3.33, 3.82 (1.65× to 1.71×) | 3.66, 9.71 / 6.05, 12.47 |
| Classic, GPU world | 1.76, 2.12 / 3.04, 3.62 (1.71× to 1.73×) | 3.74, 9.56 / 7.22, 12.49 |

**The standard run's CPU phases**, one eye at 2016×2240 against two
(`perf-1/f5-n1`, `f5-n1-gpu` against `f5-n2-cpu`, `f5-n2-gpu`, hold off,
ms a frame):

| | gather | lit | sprites | particles | shadows | cockpit | hud |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Classic, CPU world | 0.45 / 0.41 | 0.19 / 0.31 | 0.08 / 0.12 | 0.10 / 0.18 | 0.08 / 0.12 | 0.44 / 0.59 | 0.61 / 0.77 |
| Enhanced, CPU world | 0.40 / 0.45 | 0.15 / 0.32 | 0.06 / 0.12 | 0.09 / 0.19 | 0.06 / 0.12 | 1.69 / 2.08 | 1.29 / 1.39 |
| Classic, GPU world | 0.40 / 0.43 | 0.11 / 0.22 | 0.07 / 0.15 | 0.10 / 0.23 | 0.07 / 0.15 | 0.48 / 0.79 | 0.61 / 0.97 |
| Enhanced, GPU world | 0.44 / 0.43 | 0.11 / 0.21 | 0.08 / 0.14 | 0.11 / 0.21 | 0.08 / 0.14 | 2.18 / 2.37 | 1.57 / 1.56 |

The one GPU row that held its shape: *interior: shadow tiles*, 0.07–0.13
ms for one eye and 0.18–0.27 for two, since each eye's pass draws its own.

**What it says.**

- **A second eye costs the CPU about 1.3 to 1.5 ms**, interleaved, on top
  of 1.8 to 3.6 ms for one: 1.4 times one eye's under Enhanced, whose
  cockpit phase (the dash's instruments, made once) does not double, and
  1.7 times under Classic. The standard run's phases agree: what is drawn
  per view (the stage's lit faces, the sprites, particles and shadows, the
  interior's records) doubles, the gather does not move, the HUD is drawn
  once (the preview's frame is twice as wide, so its HUD costs a little
  more there).
- **The CPU stage at two views**: in the cockpit view of `sig2scn1` the
  world through the stage (`lit`) is 0.15 to 0.19 ms an eye, so the CPU
  world renderer's second eye is about 0.15 ms of it; the GPU world saves
  that and no more here. It matters more on a map with more world in
  view (`lut4scn1`'s standard run: 0.6 ms of gather, which is once a
  frame, and 0.3 of lit, which is per view, at 4K; F3 below).
- **The GPU's second eye is not measurable on a shared GPU.** The time to
  idle grew by 1.6 to 3.5 ms in one period and 1.6 to 2.9 in the other,
  with the one-eye figure itself moving from 3.7 to 9.7 ms between the two.
  The quiet per-eye GPU frame of one eye is 0.96 (Classic) to 1.22 ms
  (Enhanced) (`integration/quiet-perf-1/sig2-after-head`); a second eye
  repeats every per-view pass (world, Mechs, interior, its shadow tiles)
  and not the HUD's, the dash's uploads or the post passes. Measure it in a
  quiet window: `python tools/perf/baseline.py run --resolutions 2016x2240
  --views 2` against `--views 1`, and `a_second_eye_costs`.
- **N passes cost what multiview would here**: `multiview_against_two_passes`
  (`hardware::views`) drew one mesh into two 2016×2240 layers in 0.075 ms
  (80,000 triangles) and 0.381 ms (2,000,000) through `MULTIVIEW`, and
  0.076 and 0.381 ms as one pass a layer. The driver saves nothing by
  multiview on this card, so the frame's own structure (the stage's fans
  projected per view on the CPU) decides: N passes.

## F6: instanced copies and the terrain hook (wave 2)

Runs under `imports/remake/world/f6/perf-1/`; **all taken under load**
(other workers sharing the CPU and the GPU, 20-30% of the machine busy
outside the client), so compare within a row only.

**Nothing changes with the levers off.** Every self-test frame of both
renderers and both presets is the base build's to the pixel, so the
standard run's differences between the base (582c8d7) and F6 (100d066),
two rounds interleaved, are the load's: the GPU frame moved by -74% to +47%
between pairs in either direction, the world row by -38% to +3%.

**The relief's debug view** (`MERCS_RELIEF_VIEW=1`, Enhanced, ground detail
on, 1,245 tiles, round b, the quieter):

| ms | world: fans, view off / on | GPU frame, off / on |
| --- | ---: | ---: |
| 4K | 0.18 / 0.24 | 1.92 / 1.93 |
| 2016×2240 (per eye) | 0.11 / 0.16 | 1.29 / 1.29 |

About 0.05 ms of GPU for a frame of ground; round a, under heavier load,
read 0.42 and 0.15.

**D1's props drawn instanced** (`hardware::instanced`'s
`the_dressing_drawn_instanced_costs`, an instrument): the grassland
package's 15 props (trees of 2,200-3,400 triangles at level 0, rocks 1,280,
shrubs 160, grass 24), every prop in turn on a field 300 m wide and deep in
front of a cockpit's eye at 4K, one instanced draw a part (21 draws), the
wind on. Median of 24 frames; the GPU's share is the wait after the frame
is submitted, the rest the CPU's recording and upload of the copies'
records (72 bytes a copy, a frame).

| copies | level 0: Mtri, frame, GPU | level 1 | level 2 |
| ---: | --- | --- | --- |
| 1,000 | 1.4, 0.75, 0.58 | 0.5, 0.54, 0.42 | 0.1, 0.42, 0.30 |
| 4,000 | 5.5, 1.89, 1.48 | 2.0, 1.21, 0.95 | 0.5, 0.81, 0.56 |
| 16,000 | 22.1, 6.91, 5.19 | 7.8, 4.47, 3.05 | 1.9, 2.97, 1.61 |
| 64,000 | 88.2, 26.5, 19.8 | 31.4, 17.2, 11.4 | 7.7, 14.3, 5.7 |

So about 4,000 props at level 0 cost 1.5 ms of GPU at 4K, and 64,000 at
level 2 5.7 ms; at 64,000 copies the CPU's per-frame records are 6 to 9 ms
of the frame, which a draw holding its copies resident would not spend
(D3's choice).

## V3: the world in each eye, on the stand-in (wave 2, stage C)

V3 draws a VR flight's frame as the two eyes side by side on the session's
device, through F5, and copies each eye into the headset's image
([ADR 0046](../decisions/0046-vr-through-openxr.md), section 9). With VR
off nothing of it runs: self-test frames of `sig2scn1` under both world
renderers and both presets are the base build's (`base-331aa26.exe`) in
every pixel, and the window's own frame rate with the stereo preview
(`MERCS_VIEWS=2`, 4032×2240, vsync off) is the base build's within the
run-to-run spread (185–289 a second against 147–277, two runs each,
interleaved). **All of it under load**: other wave-2 workers shared the
machine and the GPU (the GPU 94% busy with none of this task's work
running at one sample). No headset was used; the owner's runs are the
headset's. Folders under
`<imports-share>/remake/world/v3/`.

**What a VR frame costs, interleaved**
(`vr_frames::eye_tests::a_stand_in_vr_frame_costs`, `cost-1/`): the
flight's frame for the headset (the two eyes composed side by side, the
HUD's tail over them, the copy into the stand-in's images) against one
eye's single view in a frame of its own (the desktop's frame at the eye's
size, the tail included), 240 frames of each alternated in one process.
The flight stands still, so the dash redraws no page; the simulation's
steps are not in it. Ms, median; *composed* is the CPU composing,
submitting and copying, *to idle* until the device has finished.

| | eye | one eye: composed, to idle | VR frame: composed, to idle |
| --- | --- | ---: | ---: |
| Enhanced, CPU world | 512² | 6.00, 6.13 | 8.20, 8.32 (1.37×) |
| Enhanced, GPU world | 512² | 5.73, 5.95 | 7.97, 8.16 (1.39×) |
| Classic, CPU world | 512² | 2.71, 2.80 | 4.93, 5.01 (1.82×) |
| Classic, GPU world | 512² | 2.36, 2.53 | 4.75, 4.85 (2.01×) |
| Enhanced, CPU world | 2016×2240 | 6.00, 6.14 | 8.91, 9.03 (1.49×) |
| Enhanced, GPU world | 2016×2240 | 5.67, 5.93 | 7.84, 8.06 (1.38×) |
| Classic, CPU world | 2016×2240 | 2.86, 3.40 | 5.81, 6.31 (2.03×) |
| Classic, GPU world | 2016×2240 | 2.61, 3.26 | 5.06, 5.66 (1.94×) |

**The stand-in's flights** (`standin-replay-1/`, `ab-2016-1/`): the
standard run's recordings replayed in the window with `MERCS_VR=stand-in`
at 90 Hz, every one of the 70 checkpoints matched (Enhanced, Classic and
Classic-rules at 512² an eye, Enhanced at 2016×2240, twice more in the
A/B). The client's own report, from the stand-in's wait returning to the
frame handed back (the steps, the world for both eyes, the HUD, the
window's mirror and the copy):

- 512² an eye: 4.5 to 7.3 ms a frame, 80 to 90 frames a second, at 90 but
  for the seconds this task's own probes ran beside it.
- 2016×2240 an eye, first run, beside this task's self-tests and probes and
  other workers: 10.7 to 17.3 ms, 47 to 76 frames a second.
- 2016×2240 an eye, the A/B's two runs, beside other workers only: 4.1 to
  6.8 ms, 86 to 90 frames a second, but for the five seconds holding frame
  900, whose eyes and frame were read back and written to the share as PNGs
  (`MERCS_VR_SHOT`; 64 and 65 a second).

**What it says.**

- **The VR frame fits the 11.1 ms budget** on the RTX 3090 at a headset's
  per-eye size: 7.8 to 9.0 ms under Enhanced and 5.1 to 6.3 under Classic
  in the interleaved measurement, 4 to 7 ms in a flight. It costs 1.4 times
  one eye's frame under Enhanced and 2 times under Classic, as F5's second
  eye did; the tail and the copy add little (the copy is two 2016×2240
  rectangles on the GPU).
- **Under Enhanced the CPU is the frame**: to idle is within 0.1 to 0.3 ms
  of composed, so the GPU finishes as the CPU does. The Enhanced headroom
  is 2 to 3 ms, before a busy dash's page redraws and a frame with three
  steps rather than two.
- **Load moves it past the budget**: with the machine's GPU shared with
  other renders the same flight fell to 47–76 frames a second. Measure the
  headset's run in a quiet window; the GPU's own share wants B1's timers
  (`baseline.py --views 2 --resolutions 2016x2240`), which a shared GPU
  cannot give.

## F2b: the fan cut once a face a frame (wave 2)

The GPU path's cost was `fanned_texels` rerunning the stage's clip and fan
for every fragment (below). F2b moves that work into a compute pass,
`hardware/world_fan.wgsl`, once per non-affine face per frame, and under
Enhanced no face takes the fan at all (ADR 0045, section 6). Classic goes
through the original's fan (`MERCS_WORLD_FAN=original`, which
`gpu_passes.PRESETS["classic"]` now sets), Enhanced through the faces' own
triangles.

**All of these were taken under load**: ten wave-2 workers shared the
machine and its GPU, and the *interior: opaque* row, which F2b does not
touch, ran from 0.53 to 3.7 ms against the quiet 0.52 to 0.88. Compare
within a table, never with the quiet figures above directly. Build:
`world/f2b-resident-fast` at 71e2e89; control 66e3720 built from a kept
worktree. Every run matched all 70 checkpoints and drew the remade Catapult
from its package. Folders under
`<imports-share>/remake/world/f2b/`.

**The GPU path against itself before F2b**, `lut4scn1` at 2016×2240,
alternated in one period (`ab-1/`, two rounds of each, one repeat each):

| | world: fans, before / F2b | GPU frame, before / F2b |
| --- | ---: | ---: |
| Classic (the original's fan) | 2.82, 2.48 / 0.25, 0.25 | 3.49, 3.28 / 1.08, 1.08 |
| Enhanced (the faces') | 2.49, 2.50 / 0.17, 0.17 | 3.67, 3.55 / 1.28, 1.24 |

**The GPU path against the CPU stage**, the same build, alternated in one
period (`perf-2-ab/`, one repeat each), ms:

| map | configuration | world: fans, CPU / GPU | GPU frame, CPU / GPU | whole frame median, CPU / GPU |
| --- | --- | ---: | ---: | ---: |
| lut4scn1 | Classic 4K | 0.41 / 0.71 | 3.55 / 3.96 | 5.8 / 5.5 |
| lut4scn1 | Enhanced 4K | 0.44 / 0.64 | 3.30 / 3.59 | 13.1 / 13.4 |
| lut4scn1 | Classic 2016×2240 | 0.31 / 0.56 | 2.19 / 1.77 | 4.4 / 4.0 |
| lut4scn1 | Enhanced 2016×2240 | 0.28 / 0.33 | 1.71 / 2.77 | 12.2 / 12.8 |
| bet1scn1 | Classic 4K | 0.25 / 0.44 | 3.13 / 3.42 | 5.4 / 6.1 |
| bet1scn1 | Enhanced 4K | 0.33 / 0.43 | 3.56 / 3.66 | 9.7 / 9.9 |
| bet1scn1 | Classic 2016×2240 | 0.15 / 0.26 | 1.96 / 2.20 | 4.0 / 4.1 |
| bet1scn1 | Enhanced 2016×2240 | 0.19 / 0.25 | 2.37 / 2.43 | 8.8 / 8.8 |

B3's standard run itself, two repeats, GPU path (`perf-1/`), against the
quiet runs `integration/quiet-perf-1/lut4-cpu` and `bet1-cpu` with
`baseline.py compare`: the load moved every row, so only the ratio of the
world row to the untouched interior row says anything. It is 0.27 to 0.53
for F2b against the stage's 0.20 to 0.28 and the GPU path's 4.5 to 6.1
before F2b. The quietest of them, `bet1scn1` at 4K (interior 1.14 and 0.98
against 0.90 and 0.85 quiet): world 0.42 Classic and 0.27 Enhanced, GPU
frame 2.14 and 2.11.

**What it says.**

- **The world row fell about tenfold**: from 2.5 to 2.8 ms per eye to 0.25
  through the original's fan and 0.17 through the faces'; at 4K from about
  5 ms to 0.4 to 0.7 under this load.
- **It is near the stage's but still above it**: 1.2 to 1.8 times the
  stage's world row in the same period, 0.05 to 0.30 ms more. The faces'
  own triangles cost least: Classic's world row, through the fan, is 0.08
  to 0.15 ms above Enhanced's in the same runs.
- **Not yet at or below the CPU stage's whole frame.** The GPU frame is
  dearer in seven of the eight pairs, by 3% to 12% in six of them
  (`lut4scn1` Enhanced per eye by 62%, and `lut4scn1` Classic per eye
  cheaper by 19%, both within this load's noise), and the whole frame's
  median, which the CPU decides, is level within that noise (−9% to +13%).
  So the default stays CPU (the owner's answer 1).
- **What remains** is per vertex and per fragment, not per face: each
  corner still projects every corner of its face for the far and cut
  tests, and each fragment casts its ray at its triangle's plane. Moving
  the per-face tests into the fan pass is the next step if the GPU path is
  to undercut the stage.

**Re-taken in a quiet window** by the coordinator at the end of wave 1, on
`enhanced-world` at 28848f7 (the F3 tip's code), with no build or worker
running; other processes used 5.3% to 9.9% of the machine
(`--quiet-threshold 10`). Every run matched all 70 checkpoints and drew the
remade Catapult from its package. The quiet figures agree with F3's below to
within 0.2 ms on every GPU frame and world row (the largest gap is
`bet1scn1`'s GPU path at Classic 4K, 6.09 under load and 6.25 quiet), so
F3's analysis stands.
Folders: `<imports-share>/remake/world/integration/quiet-perf-1/`
(`lut4-cpu`, `lut4-gpu`, `bet1-cpu`, `bet1-gpu`, `<map>-compare.md`).

| map | configuration | GPU frame CPU / GPU path | p95 | world: fans | CPU compose, hold off | whole frame median |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| lut4scn1 | Classic 4K | 1.538 / 6.351 | 1.976 / 8.311 | 0.242 / 5.079 | 3.74 / 8.15 | 3.6 / 8.2 |
| lut4scn1 | Enhanced 4K | 1.818 / 6.676 | 2.332 / 8.741 | 0.205 / 5.088 | 11.56 / 13.19 | 11.7 / 13.0 |
| lut4scn1 | Classic 2016×2240 | 0.962 / 3.181 | 1.278 / 4.402 | 0.137 / 2.372 | 3.18 / 5.04 | 3.2 / 5.0 |
| lut4scn1 | Enhanced 2016×2240 | 1.183 / 3.449 | 1.543 / 4.909 | 0.118 / 2.397 | 11.24 / 10.86 | 11.3 / 10.9 |
| bet1scn1 | Classic 4K | 1.479 / 6.246 | 1.700 / 7.008 | 0.205 / 5.012 | 2.97 / 7.60 | 3.0 / 7.7 |
| bet1scn1 | Enhanced 4K | 1.639 / 6.389 | 1.986 / 7.444 | 0.172 / 5.053 | 7.28 / 10.50 | 7.2 / 10.6 |
| bet1scn1 | Classic 2016×2240 | 0.927 / 3.245 | 1.059 / 3.618 | 0.118 / 2.448 | 2.47 / 4.64 | 2.4 / 4.6 |
| bet1scn1 | Enhanced 2016×2240 | 1.096 / 3.453 | 1.361 / 4.079 | 0.104 / 2.476 | 7.69 / 7.82 | 7.9 / 7.7 |

F3's own figures, taken under load (other sessions at 5.5% to 21%, builds
during two of `lut4scn1`'s CPU runs), follow.

## F4: the images' mips (wave 2)

`MERCS_TEXTURE_MIPS` (ADR 0045, section 8) on the GPU world, the standard
run on `lut4scn1`, the Enhanced preset (the levers reach the linear filter
alone, so Classic is not measured), every replay matching all 70
checkpoints and drawing the Catapult from its package. **All of it under
heavy load**: three other workers building and running clients on the same
CPU and GPU, others' CPU 15% to 62% on average and up to 99%, and the GPU
frame span itself moving between 3.4 and 11.9 ms for the same build and
settings. So the rows are given beside *interior: opaque*, which the lever
cannot reach (the cockpit binds no image through the device's image path),
as a measure of the GPU's contention in that run. Build `ed8abae`; control
the frozen `base-582c8d7`. Folders under
`<imports-share>/remake/world/f4/`.

**`perf-1/`**: base, mips off, mips on, alternated in one period, each two
repeats, ms:

| | world: fans | interior: opaque | world / interior |
| --- | ---: | ---: | ---: |
| 4K, base | 0.593 | 1.546 | 0.38 |
| 4K, F4 mips off | 0.516 | 1.373 | 0.38 |
| 4K, F4 mips on | 0.966 | 1.888 | 0.51 |
| 2016×2240, base | 0.429 | 1.381 | 0.31 |
| 2016×2240, F4 mips off | 0.481 | 1.646 | 0.29 |
| 2016×2240, F4 mips on | 0.785 | 2.159 | 0.36 |

**`perf-2-ab/`**: off, on (16 anisotropic taps) and `trilinear`, alternated
twice at 4K, one repeat each:

| round | off: world / interior | on | trilinear |
| --- | ---: | ---: | ---: |
| 1 | 1.160 / 2.468 (0.47) | 0.799 / 1.677 (0.48) | 0.747 / 1.536 (0.49) |
| 2 | 0.716 / 1.595 (0.45) | 0.870 / 1.691 (0.51) | 0.779 / 1.751 (0.44) |

**What it says, as far as load allows**: mips off is the base build's cost
(the same shaders and uploads; the frames are identical). Mips on costs the
world row between nothing and about a third more against the interior
(0.38 to 0.51 at 4K in `perf-1`, 0.47 to 0.48 and 0.45 to 0.51 in
`perf-2-ab`), so on the order of 0.05 to 0.2 ms at 4K on a world row of
about half a millisecond; `trilinear` sits with off. The 16 anisotropic
taps on the floor at a grazing angle are the likely cost. These want a
quiet rerun before a default is chosen; nothing here suggests a cost
against the 4K-at-60 or 90 Hz budgets. The CPU's phases do not move with
the lever (the levels are made once, at upload). In every run of both
builds the profile's log carried "glyph atlas filled" lines (5 to 10 a
configuration, the base build's as many as F4's); the self-test frames'
logs carry none.

## What was run

B3's scripted seventy-second Catapult flight, recorded on each map with
`baseline.py record --scene <map>` (`MERCS_STANDARD_RUN_SCENE`). The four
recordings are committed beside sig2scn1's in `tools/perf/standard-run/`:

| file | sha256 | checkpoints |
| --- | --- | ---: |
| `lut4scn1-classic.flight.json` | `bc4e192899c474b82b712de2ec8be6f02ca543703c49c03266c26b302b65e1f1` | 70 |
| `lut4scn1-enhanced.flight.json` | `737c1c66a0a9002e4b4910772caa23f097f290754eb0dea2124996e36e41c957` | 70 |
| `bet1scn1-classic.flight.json` | `ac5a8d5c9218a361ebe1dcbca56770b9db7f1fc32fe8e7f2f5380ab8741ecd18` | 70 |
| `bet1scn1-enhanced.flight.json` | `68bd518ebd9fbb80c0a6a74349f174dc80df154d193398ac2eca6a4d005be2d8` | 70 |

The Catapult is alive at the end on both maps. It fires 36 shots on each;
27 hit on `lut4scn1` and 1 on `bet1scn1`. Like sig2scn1's recordings, the
rules are Enhanced in both presets' recordings, and only the presentation
differs.

For each map and each world renderer:

    python tools/perf/baseline.py run --exe <build> --out <new folder> --scene <map> --world-renderer cpu|gpu
    python tools/perf/baseline.py compare <cpu>/summary.json <gpu>/summary.json

`--world-renderer` sets `MERCS_WORLD_RENDERER` for every run. The script
then checks the client's own line ("renderer: the world is resident") in
each run's log: present for `gpu`, absent for `cpu`. A run that disagrees
stops the script.

- **Build:** 5ba9c12, `mercs-client.exe` sha256 `25ad3f9ce64520eb…`. Its
  world renderer code is the same as at the F3 tip; only the default
  differs.
- **Machine:** as in [baseline.md](baseline.md): Ryzen 7 5800X, RTX 3090
  (driver 596.36), Windows 11.
- **Runs:** 2026-10-03, 06:10 to 07:25, 75 minutes for the four runs.
- **Results:** every run exited 0 with no retries, and every replay matched
  all 70 of its checkpoints. No log had "reported an error". "glyph atlas
  filled" appeared in the Enhanced runs with both renderers alike (15 a set
  on `lut4scn1`, 10 on `bet1scn1`); it predates F3 (B2 and B3 saw it).
- **Folders:** `<imports-share>/remake/world/f3/r2-perf-5ba9c12/`,
  holding `<map>-<cpu|gpu>/` and `<map>-compare.md`.

## The figures, milliseconds, CPU path / GPU path

| map | configuration | GPU frame | world: fans (GPU) | CPU compose, hold off | CPU gather | CPU lit | whole frame median | whole frame p95 |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| lut4scn1 | Classic 4K | 1.54 / 6.36 | 0.25 / 5.09 | 3.53 / 8.19 | 0.61 / 0.66 | 0.31 / 0.23 | 3.5 / 8.2 | 4.8 / 10.1 |
| lut4scn1 | Enhanced 4K | 1.82 / 6.69 | 0.20 / 5.10 | 11.22 / 13.17 | 0.68 / 0.67 | 0.30 / 0.22 | 11.5 / 13.0 | 14.4 / 16.8 |
| lut4scn1 | Classic 2016×2240 | 0.96 / 3.19 | 0.14 / 2.37 | 3.22 / 4.99 | 0.61 / 0.64 | 0.27 / 0.20 | 3.2 / 5.0 | 4.5 / 6.4 |
| lut4scn1 | Enhanced 2016×2240 | 1.19 / 3.46 | 0.12 / 2.40 | 11.15 / 11.07 | 0.70 / 0.69 | 0.27 / 0.20 | 11.3 / 11.3 | 15.3 / 14.5 |
| bet1scn1 | Classic 4K | 1.48 / 6.09 | 0.21 / 4.84 | 2.95 / 7.41 | 0.45 / 0.45 | 0.18 / 0.10 | 2.9 / 7.5 | 4.0 / 8.6 |
| bet1scn1 | Enhanced 4K | 1.64 / 6.31 | 0.17 / 4.86 | 7.20 / 10.52 | 0.49 / 0.47 | 0.18 / 0.10 | 7.2 / 10.6 | 9.6 / 13.4 |
| bet1scn1 | Classic 2016×2240 | 0.93 / 3.24 | 0.12 / 2.45 | 2.57 / 4.57 | 0.44 / 0.44 | 0.14 / 0.09 | 2.5 / 4.6 | 3.6 / 5.6 |
| bet1scn1 | Enhanced 2016×2240 | 1.10 / 3.46 | 0.11 / 2.48 | 7.59 / 7.68 | 0.46 / 0.45 | 0.13 / 0.09 | 7.9 / 7.7 | 9.7 / 9.6 |

How to read the columns:

- **GPU frame** is the `frame` runs' independent frame span.
- **world: fans** is B1's row that the stage's fans and the resident world's
  draws are both charged to.
- **CPU compose, hold off** includes the `device` phase, which is the
  CPU waiting for the GPU. So a heavier GPU frame shows here too.
- **gather** and **lit** are the CPU phases the world's faces go through.
  The resident world skips the stage's per-face work in `lit` but not the
  gather (the node cull and the destroyed-object bookkeeping stay).

## What it says

- **The GPU path saves almost no CPU.** The `lit` phase falls by 0.05 to
  0.09 ms and the gather does not move. In the cockpit view of these maps
  the stage was never the frame's cost: it is about 0.2 ms of `lit` against
  the cockpit's 0.8 ms (Classic) or 3.8 to 5.7 ms (Enhanced) and the HUD's
  0.4 to 1.0 ms.
- **The GPU path costs the GPU 2.3 to 4.9 ms more a frame.** The world goes
  from 0.11 to 0.25 ms to 2.4 to 5.1 ms. At Classic 4K the whole frame's
  median goes from 3.5 to 8.2 ms on `lut4scn1` and from 2.9 to 7.5 on
  `bet1scn1`.
- **The targets still hold either way:** 4K at 60 (16.7 ms) and 90 Hz per
  eye (11.1 ms). But the GPU path spends most of the headroom VR will need,
  for the same picture.

**Where the GPU path's cost is.** Two builds, measured with the same
script (`lut4scn1`, GPU path, 4K, one repeat; under load as above). Their
folder is `…/world/f3/r3-floor-planar/`.

| build | world: fans, Classic 4K | Enhanced 4K |
| --- | ---: | ---: |
| the GPU path as built (F2) | 5.09 | 5.10 |
| the floor's texels on its own plane (its `NON_AFFINE` flag cleared in `hardware::world::build`) | 2.14 | 2.05 |
| no face through the stage's fan at all (the shader's `texels` always planar) | 0.30 | — |
| the stage, for comparison | 0.25 | 0.20 |

So nearly all of the cost is the fragment stage rerunning the stage's clip
and fan per fragment (`world.wgsl`, `fanned_texels`):

- **the floor, about 3 ms at 4K.** The planes always cut it, and it covers
  the frame below the horizon;
- **the cut non-affine faces, about 1.8 ms.** These are the terrain sheets
  whose texels are not one affine map of their corners.

That function reruns, for every fragment, a five-plane clip of up to twelve
corners in private arrays, then a search of the fan. The work depends only
on the face and the frame, not on the fragment.

Neither experiment is committed: both trade F2's match for speed. F2
measured the floor on its own plane at 0.108% of `bet1scn1` Classic's
pitched frame over 8 levels, against 0.060% through the fan, both within
F2's 0.2% tolerance. Without the fan at all, the non-affine faces' texels
would move as the frame's edge crosses them, which is F2's question 1 for
the owner.

## Why the default stays CPU

The plan made *GPU* the default "once F2's diffs pass". They pass. But the
point of switching over was a cheaper frame, and on these maps the GPU path
is the dearer one by 2.3 to 4.9 ms of GPU time for 0.1 ms of CPU.
`graphics_settings::DEFAULT_WORLD_RENDERER` is therefore *CPU*, with the
reason beside it. *GPU* stays one row away on the Options page and one
lever away (`MERCS_WORLD_RENDERER=gpu`). It becomes the default once the fan
rerun is cheap. Two ways to get there:

- clip and fan each cut face once a frame, in a compute pass or the vertex
  stage, so a fragment only finds its fan triangle;
- or take the floor's plane path, with its measured cost in match.

F2b took the first (see *F2b* above); the GPU path is now near the stage
but not yet below it, so the default is still CPU.
