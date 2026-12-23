# The GTX 960's frame census (fleet round five, lane frame960)

The owner's goal for the R2 (i7-6700T, 8 GB, GTX 960 4 GB, driver 560.94):
**30 fps at 1920x1080 in a heavy fight as the floor, 60 most of the time.**
This is a measurement. Nothing in the game changed. Everything was timed on
the flight build `bba1d5ce` (`C:\OpenMercs\package\fleet-bba1d5ce.exe`)
over SSH, at 1920x1080, under the launcher's Enhanced flight settings
(`Launch-WorldReview.ps1 -DryRun` at `a82db743`, the same set
`time960-fleet.ps1` uses, original world assets as the R2's package has
them), each case twice with the order reversed.

Tools: `tools/perf/census960/` (`census960.ps1` runs on the R2,
`r2census.sh` runs one locked invocation from this PC and copies the logs
back, `census960.py` summarises them, `levers.sh` and `more.sh` are the
invocations this census ran). The raw logs are in
`<lane-scratch>\frame960\results\` (one folder per invocation, one
subfolder per run: `stdout.log`, `environment.txt`).

## How to read the numbers

- **GPU busy** is the GPU's own timers (`MERCS_SELFTEST_PROFILE_GPU=on`, the
  hold off): the sum of the per-pass rows less the `between submissions`
  row. It is what the GPU spends on a frame. The repeats agreed to within
  0.03 ms everywhere.
- **CPU** is the self-test's steps plus its compose phases less the
  device's wait (memory `selftest-device-phase-is-the-gpu-wait`). The
  self-test waits for the GPU every frame, so its whole-frame time is CPU
  and GPU in series (the `whole` column). A flight overlaps the two, so a
  flight's frame is about the larger of CPU and GPU busy.
- **Every self-test frame is the cockpit view.** The profile composes
  `ViewMode::Cockpit` only (`main.rs` ~18620; the probes' timed paths do
  too).
- The self-test flies the default held input: full throttle, a quarter
  turn, the torso swung, firing, for 20 s.

## The census

GPU busy and the CPU's frame, ms, mean of two runs. Passes are the GPU
rows (`ground` = world: relief ground; `cockpit` = interior: opaque, the
lights per fragment; `glass` = interior: glass; `fans` = the world's faces;
`shadows` = world: shadow map, the map's own pass).

| Case (scene) | GPU busy | CPU | whole (series) | bound | top passes |
| --- | --- | --- | --- | --- | --- |
| City, cockpit (`bet1scn1`) | **17.4** | 8.8 | 24.9 | GPU | ground 8.69, cockpit 4.29, glass 1.06, shadows 0.93, props 0.53, sky 0.51, fans 0.44 |
| Desert (`gra3scn1`) | **15.8** | 7.2 | 21.0 | GPU | ground 7.97, cockpit 3.37, hud 1.13, shadows 0.87, glass 0.79 |
| Hills (`dou1scn1`) | **14.3** | 8.5 | 20.2 | GPU | ground 6.43, cockpit 3.14, hud 1.14, shadows 0.73, glass 0.72, fans 0.64 |
| Canyon (`sig2scn1`) | **14.6** | 8.0 | 20.8 | GPU | ground 4.07, cockpit 3.55, fans 3.13, hud 1.17, glass 0.84 |
| Dunes (`tra1scn1`) | **12.5** | 6.3 | 18.0 | GPU | fans 3.94, cockpit 3.86, shadows 1.03, glass 0.92, plumes 0.84, ground 0.66 |
| Base (`lut4scn1`) | **9.3** | 7.3 | 14.9 | GPU (barely) | cockpit 3.33, fans 1.79, hud 0.85, sky 0.84, glass 0.78, ground 0.56 |
| City under Classic | 1.2 | 2.0 | 3.2 | neither | fans 1.14 (flat floor, archive Mechs, no props) |
| Heavy fight (debris review cost run, `bet1scn1`) | **50.1** | under 16.5 | not taken | GPU | plumes 21.26, ground 14.31, shadows 4.56, cockpit 3.68, glass 2.74, fans 1.22, props 0.87, mechs 0.47 |

The CPU's split in the city (ms a frame): the world's recording (`lit`)
2.2, the cockpit's 2.5, the HUD 1.6, sprites 0.6, gather 0.4, the
simulation's steps 1.2. The fight's CPU figure is the probe's compose
median, 16.5 ms, an upper bound: it fell to 10.7 ms at 1280x720, so part
of it is waiting on the device (the fight's levers, below).

**What this says.** Every ordinary case is GPU-bound on the 960, and the
CPU has 8 ms or more of headroom under 16.7 ms. The ordinary cockpit
frames sit between 9 and 17.4 ms: the city is 0.7 ms over 60 fps, the
desert 0.9 under, the rest comfortably under. The relief ground is the
largest pass wherever there is relief, and the cockpit's interior and
glass cost 4 to 5.4 ms in every scene. The heavy fight is 50 ms of GPU
work, 17 over the 30 fps floor.

The brief's "40 ms with every plume off" was the frame span, which in a
probe includes the GPU idling while the CPU records. The fight's GPU busy
with the plumes left out is about 29 ms (50.1 less 21.3), which meets 30
fps on the GPU.

**The standard runs replayed** (`--selftest <scene> --replay`, the first
20 s) are no measure of today's Enhanced flight: their recordings pin the
relief rule off (it is a `Rules` field), so they fly the flat floor. The
city's replay came to 7.7 ms busy (fans 2.87 of it the floor, cockpit 3.01,
glass 0.69), `lut4scn1`'s to 9.5. They agree with the flat-floor lever
below. New recordings with the relief on would be needed to use them.

## The views not timed

- **The chase view** cannot be profiled from the self-test (it composes
  the cockpit), and the windowed client does not draw in an SSH session:
  run in session 0, `--scene` with `MERCS_GPU_TIMERS=parts` loaded the
  mission and then drew no frame for 200 s (no frame log rows). A chase
  timing needs the owner's desk (`tools/perf/census960/scene-*-chase.json`
  with `census960.ps1`'s `window` cases, below).
- **An estimate of the chase view from the levers**: with the remade
  interior off (`MERCS_COCKPIT_INTERIOR=off`, the archive's shell drawn
  instead) the city's ground grew from 8.69 to 15.99 ms while the
  interior's 5.5 ms went, busy 18.9 ms. The interior's depth-first pass
  hides about half of the ground's pixels. The chase view draws the ground
  across most of the screen and adds the player's Mech, so **expect about
  19 to 20 ms in the city's chase view** (50 fps), and the desert's about
  the same.
- **A net game's client** (FRE2) is the windowed client, so it was not
  timed either (`census960.ps1 -Cases net-fre2` runs it at the desk: a
  loopback server, three bots and the client flying a recorded flight). Its
  world is drawn by the same passes as a single-player flight.

## What moves them

The city's cockpit self-test, each lever against the control in the same
invocation, twice in reversed order (busy spread under 0.03 ms).

| Lever | GPU busy | change | where it went |
| --- | --- | --- | --- |
| control | 17.42 | | |
| `MERCS_RELIEF_GROUND=off` (flat floor) | 11.15 | -6.27 | ground 8.69 gone, the floor's fans +2.68 |
| `MERCS_TERRAIN_VARIETY=off` | 12.45 | -4.97 | ground 8.69 to 3.72 |
| `MERCS_TERRAIN_VARIANTS=off` | 14.09 | -3.33 | ground 8.69 to 5.35 |
| `MERCS_GROUND_DEPTH=bias` | 17.45 | 0 | (early depth already holds) |
| `MERCS_LIGHTS=off` | 14.02 | -3.41 | ground -1.22, cockpit -1.22, glass -0.35, shadows -0.23, props -0.15 |
| `MERCS_LIGHTS_SKIP=ground` | 16.22 | -1.20 | the ground's point-light loop |
| `MERCS_SHADOWS=off` | 15.02 | -2.40 | map -0.93, ground -1.12, props -0.13, cockpit -0.14; CPU -1.5 |
| `MERCS_SHADOWS_SKIP=ground` | 16.32 | -1.10 | the ground's shadow lookups |
| `MERCS_SHADOW_SIZE=1024` with `MERCS_SHADOW_CASCADES=2` | 16.87 | -0.56 | the map's pass 0.93 to 0.49 |
| `MERCS_COCKPIT_LIGHTS_MOST=4` | 16.54 | -0.89 | cockpit -0.69, glass -0.21 |
| `MERCS_COCKPIT_SUN_SHADOW=off` | 17.14 | -0.29 | cockpit -0.15, glass -0.09 |
| `MERCS_DRESSING=off` | 16.89 | -0.54 | props; CPU -1.3 |
| `MERCS_COCKPIT_INTERIOR=off` | 18.90 | +1.48 | interior -5.5, ground +7.3 (above) |
| `MERCS_RESOLUTION=1600x900` (0.69 of the pixels) | 13.13 | -4.29 | every pixel pass by about 0.73 |
| `MERCS_RESOLUTION=1280x720` (0.44 of the pixels) | 9.52 | -7.90 | ground 4.38, cockpit 2.08; the shadow map unchanged |

The desert (`gra3scn1`) gives the same answer for the ground: control
15.82, `MERCS_TERRAIN_VARIANTS=off` 12.63 (ground 7.98 to 4.79, -3.2),
`MERCS_TERRAIN_VARIETY=off` 10.92 (ground to 3.07, -4.9).

The frame is almost entirely fragment work: 0.44 of the pixels cost 0.55
of the time, and the only pass that did not shrink was the shadow map's.
There is no MSAA on the world (only the shell's rooms have it), and no
render scale for the world (`MERCS_SHELL_RENDER_SCALE` is the shell's).
The plume half path (`MERCS_PLUMES_HALF=on`) turns itself off while the
timers mark passes, so it cannot be timed this way; the plumes lane owns
it.

The heavy fight (the debris review's cost run on `bet1scn1`, plumes on),
the same way:

| Lever | GPU busy | change | where it went |
| --- | --- | --- | --- |
| control | 50.17 | | plumes 21.27, ground 14.32, shadows 4.56, cockpit 3.69, glass 2.74 |
| `MERCS_RESOLUTION=1280x720` | 26.63 | -23.5 | plumes 9.87, ground 6.73; the shadow map unchanged at 4.56 |
| `MERCS_SHADOWS=off` | 42.96 | -7.2 | map -4.56, ground -2.08, the rest -0.6; the probe's compose -4.3 |
| `MERCS_LIGHTS_MOST=8` | 45.34 | -4.8 | ground -2.68, cockpit -0.79, glass -0.71, props -0.26 |

The fight's shadow map costs 4.56 ms against 0.93 in the quiet city, and
does not shrink with the resolution: it is geometry or blast-cube work, not
pixels. The first frame's census lists the three remade Mechs' 76,299
triangles drawn into each of the three cascades; the blasts' cube tiles
(`shadow_map::BLAST_TILES`) are the other candidate. Which it is was not
split here. The fight's lights cost about 5 ms through the per-fragment
loops (the cap at 8 kept the 8 strongest of the blasts').

The probe's compose figure fell with the resolution (16.6 to 10.7 ms),
which a pure CPU cost would not do, so it holds some waiting on the device
and is not the fight's CPU time. Treat the fight's CPU bound as unknown
but below 16.6 ms.

## Why the ground costs what it does

From the code (`hardware/terrain_ground.wgsl`, `terrain_variety.wgsl`,
`slope_materials.wgsl`, `shadow_receive.wgsl`; read for this census, not
measured line by line):

- **The variants**: each 32 m cell is three samples (albedo, normal, ORM).
  A pixel within 14% of a join blends two cells, four at a corner. A warp
  pays for the most cells any of its pixels touches, so at a distance
  nearly every warp pays for four cells: 12 samples where one cell's 3
  would do. Measured: 3.3 ms of the city's 8.7.
- **The rest of the variety** (the B layer of patches, troughs and
  valleys, 2 samples a cell; height and shape materials): another 1.6 ms.
- **The point lights**: an unculled loop over up to 32 falloff lights per
  fragment, each in reach doing `blast_lit`'s 4 compare taps: 1.2 ms.
- **The shadow lookups**: 4 gathers, 8 in a cascade's outer fifth: 1.1 ms.
- **The ground noise**: 4 baked samples. **Emission**: one sample always,
  even where nothing emits. **The triplanar rock** (`slope_surface`, 9
  samples) on steep ground, computed twice where a riverbed meets it.
- Every material sample goes through a 16x anisotropic sampler
  (`image_look::ANISOTROPY`, hard-coded, no lever); on ground seen at
  grazing angles this is likely much of the bandwidth (an inference, not
  measured).
- The ground is drawn after the buildings and before the props, with no
  depth prepass; it writes `frag_depth` and has a `discard` outside the
  floor square. `MERCS_GROUND_DEPTH=bias` (no depth write) changed
  nothing, so early depth holds already.

The cockpit interior (`hardware/interior.wgsl`): one occlusion sample, a
procedural paint from 6 octaves of `fbm` always (about 144 `sin` a
fragment, 5 more octaves on chamfers), the sun tile's 9 taps, then up to 32
lights with GGX and cached shadow tiles and up to 48 practicals. With
every light off it is still 3.1 ms; the paint is the likely bulk of that.

## The ranked list

What stands between today's frames and the two goals, GPU busy (ms):

| Case | today | to 16.7 (60 fps) | to 33.3 (30 fps) |
| --- | --- | --- | --- |
| City, cockpit | 17.4 | -0.7 | met |
| City, chase (estimate) | 19-20 | about -3 | met |
| Desert, cockpit | 15.8 | met (0.9 spare) | met |
| Desert, chase (estimate) | about 19 | about -2.5 | met |
| Hills, canyon, dunes, base | 9.3-14.6 | met | met |
| Heavy fight, cockpit | 50.2 | -33.5 | **-16.9** |

The passes, largest saving first, with what would cheapen each:

1. **The relief ground's variety, above all its variants** (city cockpit
   3.3 ms of the ground's 8.7 for the variants, 5.0 for all the variety;
   about twice that in the chase view, where the ground fills the screen;
   in the fight's 14.3 ms likely the same share). The cost is warps paying
   for four 32 m cells where most pixels need one. Same look: keep one
   cell's three samples where the join weight is zero for the whole warp
   (a cheaper join test, or the joins' band drawn as its own pass); take
   the minor cells' albedo only and their normal and ORM from the major
   cell, near-identical; at the coarse tile levels, where a cell is a few
   pixels across, one cell, near-identical. **Medium.** Not covered by
   either running lane. **This alone brings the city cockpit under 60 and
   the chase view to about 60.**
   **Done** (ADR 0146, the `ground-variety` lane): not the cells but how
   M8's loop kept their taps; summed as taken, and no layer the blend
   hides, the look exact, the city's cockpit 17.3 to 13.6 ms, the desert
   15.8 to 12.3, the hills 14.3 to 11.7, the heavy fight 41.5 to 35.2.
2. **The point lights per fragment** (city 3.4 ms in all, 1.2 of it the
   ground's; fight about 5 ms at the cap of 8, more uncapped). The ground's
   loop runs over every falloff light up to 32 with no culling. Exact:
   cull the lights per tile on the CPU, as `light_gate.rs` does for meshes
   (a light out of reach adds nothing), and the same for props. **Medium.**
   **Done** (ADR 0147, lane light-cull): the city cockpit 17.30 to 16.95 ms
   busy (ground -0.30, props -0.05), the heavy fight 41.64 to 40.60 (ground
   -0.88, props -0.14), every pixel the same. The rest of the ground's
   lights is lights that reach its pixels.
3. **The plumes in a fight** (21.3 ms of the fight's 50.2; 9.9 at 720p,
   so almost all fill). The **plumes-cost lane** has it; the half-res path
   is its lever. Without it the fight cannot reach 30 fps on the GPU.
4. **The cockpit interior and its glass** (4.3 + 1.1 ms in the city, 3.1 +
   0.7 with every light off; 6.4 in the fight). Near exact: bake the
   procedural paint (6 octaves of `fbm` a fragment, from the rest pose
   only) into a texture. With a small loss: fewer lights in the cockpit
   (`MERCS_COCKPIT_LIGHTS_MOST=4` saved 0.9). The glass's 2.7 ms in the
   fight against 1.1 quiet wants a look. **Medium.** Not covered.
   **Done** (ADR 0149, lane cockpit-paint): measured first, the lights led,
   not the paint (unlit -3.2 ms of the interior's 4.3; its own lights 1.5,
   the point lights 1.2, the shadow lookups 1.1, the paint's noise 0.8, the
   glass's 1.1 its display covers' lights). The mottle baked once a
   cockpit, the lights culled per cell exactly, the shadow tiles read by
   four gathers: the city cockpit 13.35 to 12.44 ms, the heavy fight 34.76
   to 34.15; a level or two on most changed pixels.
5. **The fight's shadow map** (4.56 ms against 0.93 quiet, the same at
   720p; with the receivers, 7.2 ms in the fight). First split it (the
   Mechs' 76k triangles a cascade against the blast cubes); then cache the
   far cascade's Mechs or draw the Mechs' shadow LOD, or cap the blast
   cubes. **Medium,** needs one more measurement. Not covered.
   **Done** (ADR 0148, the `shadow-fight` lane): split, it was the
   remade Mechs (3.86 of 4.55 ms), 2.69 of it drawn into all six faces of
   the blast's cube where the clipper threw away 93% of their triangles,
   and every model a corner a triangle's corner. The cube now draws a Mech
   only into the faces its parts reach, and the Mechs cast from their
   corners welded by place and part; every map the same to the bit. The
   fight's map 4.56 to 1.03 ms, its GPU busy 34.77 to 31.31 (under the
   floor); the quiet city's map 0.93 to 0.66, busy 13.37 to 13.08.
6. **The craters** (about 0.9 ms of the fight's ground; 9 ms at the
   144-crater stress): the **craters-cost lane** has it.
7. **A world render scale** as the fight's floor: 1280x720 halved the
   fight (50.2 to 26.6) and 1600x900 took 25% off the city. There is no
   lever for it; it needs the world drawn into a smaller target and scaled
   up under a full-resolution HUD, taken only when the frame falls behind.
   Softer image when it engages. **Medium to hard.** A safety net, not
   the first step.
8. **Small exact fixes in the ground shader**: the emission sample taken
   where nothing emits; `slope_surface` computed twice where a riverbed
   meets rock; `light_of` computed and unused on the material path (the
   driver may already drop it). Each is likely well under a millisecond.
   **Easy.** The 16x anisotropic sampler on every ground sample has no
   lever; 8x on normal and ORM would be near-identical and is worth one
   timing. **Easy.**
9. **The shadows' size**: 1024 texels and two cascades saved 0.56 ms, with
   a loss of shadow detail. Only if the rest falls short.

Not worth chasing on the 960: the props' GPU pass (0.5 ms quiet, 0.9 in
the fight; their CPU is 1.3 ms), the sky (0.3-0.8), the HUD (0.2-1.2),
the ground's depth write (`MERCS_GROUND_DEPTH=bias`, 0 ms).

**The CPU** is not the bound in any ordinary case: 6 to 9 ms a frame on the
i7-6700T, with the world's and the cockpit's recording 2.2 and 2.5 ms, the
HUD 1.6 and the simulation 1-2.3. The shadows' casters add 1.5 ms of CPU
and the dressing 1.3. If the GPU work above is done, a fight at 60 would
meet the CPU next; that is not measured.

**The recommended order:** (1) the ground's variants and variety, then (2)
the per-tile light culling, while the plumes and craters lanes finish
theirs; that should leave every ordinary flight, cockpit and chase, at or
under 16.7 ms. Then (5) split the fight's shadow map, (4) bake the
cockpit's paint, and time the fight again against 33 ms with the plumes
lane's result in. Keep (7) the render scale for whatever is left of the
fight, and (8) for a quiet afternoon.

## The city's world faces (round eight, lane city960, ADR 0161)

The owner's relief flight over the city (`city-flight`, 62 s, the depth
prepass on, `MERCS_WORLD_TIMERS=kinds`, the 38-62 s stretch) spends
**6.65 ms** of the 960's GPU on the world's faces with remade materials
(`world_material`), busy 24.6 ms. The lane's probe (`MERCS_WORLD_PROBE`,
`68093cae`, off by default) left one part of the shading out at a time;
one run a variant (R2 run P1, `<lane-scratch>\city960\r2\20261106-012516-P1`,
and P3 for the craters and holes apart, two runs each):

| Part left out (probe bit) | world_material | saved |
| --- | --- | --- |
| nothing (the base) | 6.64-6.66 | |
| the point lights' loop (2) | 4.14 | **2.50** (1.3-3.5 as the flight's lights come and go) |
| the craters (1048576; P3) | 4.62 | **2.04** (grows with the shots) |
| the steep band's normal and M8's variety path (256) | 5.25 | **1.39** |
| the normal map's bump (512) | 5.95 | 0.69 |
| the shadow lookup (1) | 6.06 | 0.58 |
| the normal and ORM samples (32768) | 6.24 | 0.40 |
| the highlight (8) | 6.47 | 0.17 |
| the sRGB round trips (128) | 6.49 | 0.15 |
| the holes (2097152; P3) | 6.52 | 0.14 |
| lamps 0.09, authored lights 0.08, emission 0.05, fog 0.05, ice 0.03, windows 0.00 | | |
| all lighting after the samples (8192) | 2.75 | 3.89 |
| all shading (16384) | 0.08 | 6.56 |

The exact rewrites of the light loop that kept its code (the blast's cube
only where a light adds, the reach first, only the marked lights walked)
cost as much or more (P2: 6.66-6.87).

**What was cut** (ADR 0161, `00fc9289` and `83db04c4`): the steep band's
normal only on a paired material (its result is read nowhere else), and a
build of the world shader without the point lights' fragment loops for
every piece no light can reach (no light in the frame, or the draw's gate
marks none; under the falloff, none for the piece's own faces), with the
floor kept lit. Both exact: the stills below are the base's to the pixel.

**The 960 before and after** (R2 runs U2 and U3,
`<lane-scratch>\city960\r2\20261106-033213-U2` and
`...\20261106-040019-U3`; each variant twice, the order reversed; the base
`68093cae`, the cuts, the cuts with `MERCS_WORLD_UNLIT=off` (the steep cut
alone), and on U2 the probe's bit 2 on top as the ceiling of the light
loop), ms:

| Case, stretch | base `68093cae` | the cuts (`83db04c4`) | unlit builds off | ceiling (bit 2 on top, U2) |
| --- | --- | --- | --- | --- |
| City, 38-62 s: busy (median) | 24.58 / 24.58 | **23.77 / 23.77** | 23.76 / 23.77 | 21.05 / 21.09 |
| world_material | 6.66 / 6.65 | **5.82 / 5.82** | 5.83 / 5.83 | 3.34 / 3.34 |
| City, 5-30 s: busy | 12.33 / 12.33 | **12.05 / 12.04** | 12.12 / 12.09 | |
| world_material | 0.85 / 0.85 | **0.59 / 0.59** | 0.67 / 0.67 | |
| `sig2scn1` relief replay, 5-62 s: busy | 10.43 / 10.42 | **10.30 / 10.29** | 10.34 / 10.35 | |
| world_material | 2.27 / 2.27 | **2.13 / 2.13** | 2.18 / 2.18 | |

The two runs agree to 0.01 ms on the faces; no other row moved (the
relief ground 5.55-5.57 in every column). The steep cut saved 0.83 of the
probe's 1.39: the probe's bit 256 also took M8's variety path out of the
build, which only a paired material runs, so the rest is likely that
code's presence. The 960's own stills of every run (62 s, cockpit, pitched
and chase) are the base's to the pixel.

**Why the light loop kept its cost.** The gate's figures that read "no
light bit set" were the flight's first seconds. From about 30 s the
fires in the street are 10-14 point lights of radius 20000 (200 m) under
the falloff, and the gate sets 4-13 light bits a view: a fire's reach
covers most of the street the cockpit sees, so the city's material pixels
are lit by them, faintly (colours 0.03-0.3). The 2.5 ms (the ceiling run:
5.81 to 3.34) is those lights' work; leaving it out drops the fires' glow
on the walls and streets, a look change for the owner, not an exact cut.
The unlit builds save what is exact: 0.08 ms of the world's faces in the
flight's first 30 s, 0.05 on `sig2scn1`, nothing in the fires' stretch.

**Still open**: the craters on the faces that face up (2.04 ms and
growing; the relief ground's baked crater field would be near-exact), the
fires' reach on the world's faces (a look decision), the bump (0.69) and
the shadow lookup (0.58), no exact cut seen.

## The fires' glow on the city's faces (round nine, lane glow960)

The owner asked what the fires' light on the world's faces costs the 960
before he decides on the look. Measured only; nothing changed. Round
eight's flight build (`4c228106`, `C:\OpenMercs\fleet-4c228106\` on the
R2, its remade Mechs), the default against `MERCS_WORLD_PROBE=2` (the
point lights' loop left out of the world's material faces, so the
fires' light no longer reaches them), `MERCS_WORLD_TIMERS=kinds`, 1920x1080 over SSH,
each case twice in the order default, probe, probe, default (R2 run
`<lane-scratch>\glow960\r2\20261106-172914-glowB`; summaries by
`<lane-scratch>\glow960\glowstats.py`). GPU busy is the GPU's own
timers (`span` less `between`, one row a frame); fps is 1000 / busy, the
frame the GPU allows (the city is GPU-bound on the 960). The two runs of a
variant agree to 0.05 ms in every cell below.

| Case, stretch | busy median, default / no glow | busy p95 | fps at the median | world_material mean |
| --- | --- | --- | --- | --- |
| City flight, 5-30 s (before the street burns) | 12.07 / 12.06 | 20.20 / 20.17 | 83 / 83 | 0.59 / 0.59 |
| City flight, 30-97 s (the street burning, then out) | **17.75 / 17.29** | **29.51 / 26.08** | 56 / 58 (34 / 38 at p95) | **4.17 / 3.05** |
| City flight, 38-62 s (the fires' heaviest stretch) | **23.75 / 21.12** | **31.75 / 28.47** | 42 / 47 (31 / 35 at p95) | **5.82 / 3.34** |
| City flight, 75-97 s (the fires out) | 14.07 / 14.07 | 17.97 / 17.99 | 71 / 71 | 2.71 / 2.71 |
| City flight, whole 97 s | 15.75 / 15.62 | 27.71 / 24.53 | 63 / 64 | 3.05 / 2.28 |
| Staged heavy fight (cost run, 360 frames) | 33.99 / 33.98 | 36.60 / 36.60 | 29 / 29 | 0.48 / 0.48 |

The glow costs the faces 2.48 ms while the fires burn (round eight's
5.82 to 3.34 again, to the hundredth), and the frame moves with it: busy
mean over 30-97 s 18.68 to 17.56, over 38-62 s 24.19 to 21.71. Nothing
else moves: the first 30 s and the last 22 s are the same with or without
it, and the staged fight's world faces cost 0.48 ms either way (its fires
light no material face it sees), so its 34 ms frame is not the glow's.
The self-test's whole frames (CPU and GPU in series, not the flight's
loop) read median 23.6 / 23.4 ms, p95 40.1 / 35.2.

**What it looks like** (this PC's 3090, the same build and flight,
`<lane-scratch>\glow960\stills\`; pairs default left, no glow right).
At 45 s, in the burning street: 1.1-1.3 M pixels of each view differ (up
to 194 levels); the fires light the sun-shadowed walls and the plaza
orange, and without them those go near-black (mean luma chase 92.3 to
78.2, cockpit 65.8 to 50.0): `look\t45-Chase-crop-pair.png`,
`look\t45-Chase-pair-half.png`, `look\t45-Cockpit-pair-half.png`, with
the full-size pairs and difference maps beside them. A second default run
differs from the first in 0 pixels (the control). At 70 s the view has
left the fires: 0.09-0.26 M pixels differ by at most 4 levels, nothing
visible (`look\t70-Chase-pair-half.png`, `look\t70-Cockpit-pair-half.png`).
The 960's own stills at the flight's end (97 s, the fires out) are the
same to the pixel with and without.

**A middle option** (not built): a reach of its own for the fires' light
on the world's faces, shorter than the 200 m it has now (say 50 m),
would need the light gate to mark the world's pieces by that reach and
the world shader's falloff to end there, behind a lever; then this run
again and stills at 45 s, to see how much glow stays and what it costs.

## The world dressing on the 960 (round ten, lane dressing960)

The world dressing (trees, shrubs, grass, rocks and, since round nine, the
city's street and roof props, ADR 0173) draws under Enhanced only when
it is switched on. A fresh settings file leaves it off (`graphics_settings`,
`dressing: false`); the owner's launchers set `MERCS_DRESSING=on`. Before
deciding whether it should be on by default, the owner asked what it
costs the 960 and the Mac. This section is a measurement; nothing in the
game changed.

**How.** Round nine's flight build `c34754da` (`C:\OpenMercs\fleet-c34754da\`
on the R2, its packages as `remake\`, hashes checked), 1920x1080 over
SSH, under the census's Enhanced set with `MERCS_DRESSING=on` or `off`.
`MERCS_DRESSING_URBAN` and `MERCS_DRESSING_ROOFS` were unset, so the shipped
`city-props` and `city-roofs` were read from `remake\`; the log confirms
it. Each case ran twice, in the order on, off, off, on. The census
script was this lane's copy of `census960.ps1`
(`<lane-scratch>\dressing960\r2tools\census960.ps1`). It adds a `bet3`
case, each case's own length, and a `memory.txt` per run: peak commit and
working set from 0.25 s polls, the time to the load's end (the line
`renderer: the load's uploads finished`), and `nvidia-smi`'s memory in
use. The R2 runs are in `<lane-scratch>\dressing960\r2\`
(`20261107-043259-d960main`, the hills in `20261107-050041-d960hills`, the cold and warm runs beside them), and
`<lane-scratch>\dressing960\d960stats.py` and `passdiff.py`
summarise them. GPU busy is the GPU's own timers (span less between, one
row a frame, the first second left out). Every case here is GPU-bound on
the 960, so fps is 1000 / busy. CPU is the self-test's steps plus compose,
less the device's wait. The two runs of each variant agree to 0.03 ms in
every busy cell below.

| Case | busy median, off / on | busy p95, off / on | fps median (p95), off / on | CPU, off / on | props a view (on) |
| --- | --- | --- | --- | --- | --- |
| City flight, `bet1scn1`, whole 97 s | 13.32 / **15.77** (+2.45) | 23.44 / **26.61** (+3.17) | 75 (43) / 63 (38) | 7.13 / 9.49 (+2.36) | 345 |
| City flight, 35-97 s (in the streets) | 14.20 / **18.24** (+4.04) | 24.59 / **28.44** (+3.85) | 70 (41) / 55 (35) | | |
| City flight, 1-35 s (the approach) | 10.30 / 11.41 (+1.11) | 19.40 / 19.76 | 97 (52) / 88 (51) | | |
| bet3, held walk from the spawn toward the city, 40 s | 9.46 / **10.50** (+1.04) | 12.05 / **13.56** (+1.51) | 106 (83) / 95 (74) | 6.44 / 8.16 (+1.72) | 541 |
| sig2, the standard run replayed, 70 s (desert) | 10.30 / 10.30 (0) | 14.32 / 14.34 | 97 (70) / 97 (70) | 6.74 / 8.31 (+1.57) | 14 |
| Hills, `dou1scn1`, held walk, 40 s (grassland) | 10.12 / 10.17 (+0.05) | 11.61 / 11.66 | 99 (86) / 98 (86) | 6.92 / 7.48 (+0.56) | 45 |
| Staged heavy fight (cost run, 360 frames) | 33.02 / **33.68** (+0.66) | 35.07 / 35.66 (+0.59) | 30.3 (28.5) / 29.7 (28.0) | 9.33 / 10.61 (+1.28) (compose) | 192 |

**Where the GPU's time goes.** These are means of per-pass GPU rows, on
less off. In the city's streets (35-97 s) the passes add 3.34 ms: the
props' own pass 1.84 (0.03 to 1.87), the shadow map 1.09 (0.57 to 1.65,
the props cast into it), and 0.4 spread over the ground, the world's
faces, the cockpit and the plumes. On bet3 the props add 0.82 and the
shadow map 0.28. In the fight the props add 0.56 and the shadow map 0.04.
On the hills the props add 0.05 (45 props a view). On sig2 nothing moves: its standard run stays in the base, where the
dressing's masks keep the play area clear, and a view draws 14 props on
average. The CPU's 0.6 to 2.4 ms more a frame is the dressing's cells
gathered and copied each frame (`GTX960_CPU_FRAME.md`, the lit phase and
the selection). It costs that even on sig2, where little is drawn. The
CPU stays well under the GPU's frame in every case: about 9.5 ms against
16 to 18 in the city.

The self-test's whole frames (CPU and GPU in series, not a flight's
loop) read: city median 19.05 / 23.65 ms and p95 31.5 / 38.5; bet3 15.3 /
18.0 and 18.0 / 22.15; sig2 15.8 / 16.9 and 21.05 / 23.75.

**Start-up.** This is the time from the start to the load's end, with the
dressing made before the first frame (`MERCS_DRESSING_WAIT=1`, as the
launchers have it), and the libraries already in the player's cache:

| Case | load, off / on | the dressing's own lines (on) |
| --- | --- | --- |
| City | 9.6 / 13.7 s (+4.1) | the grassland library read in 1.25 s, 420,511 copies placed in 2.47 s (15,335 street and 5,503 roof props among them); the city packages read in 1.17 s; 395 meshes and 55 materials, 200 MiB of maps, on the device in 113 ms |
| bet3 | 8.95 / 13.1 s (+4.1) | the same library, 422,346 copies (15,191 street, 5,173 roof) placed in 2.38 s; 200 MiB of maps |
| sig2 | 7.5 / 8.9 s (+1.4) | the desert library read in 0.07 s, 308,889 copies placed in 1.13 s; 65 meshes, 40 MiB of maps |
| Hills | 10.4 / 12.9 s (+2.5) | the grassland library read in 0.08 s, 386,906 copies placed in 1.95 s (no city) |

The **first flight of a biome** on a machine builds its library into the
cache. With an empty cache of its own (`MERCS_DRESSING_CACHE`), the
grassland library took 11.2 to 11.8 s to build and the desert's 4.3 s.
The city's load then reads 24.1 s against 13.8 warm. bet3's 36.9 s,
the night's first run, also held the disk's cold start. In a flight
without `MERCS_DRESSING_WAIT`, the mission starts bare and the props
appear when the thread finishes (`dressing.rs`); that path was not
timed.

**Memory.** Peak commit (the process's private bytes), and the card's
memory in use as `nvidia-smi` reports it, with the desktop's 388 MiB
before the start included:

| Case | peak commit, off / on | peak working set, off / on | GPU memory in use, off / on |
| --- | --- | --- | --- |
| City | 2,304 / 3,024 MiB (+720) | 1,389 / 1,637 MiB | 1,771 / 2,091 MiB (+320) |
| bet3 | 2,244 / 2,978 MiB (+734) | 1,368 / 1,630 MiB | 1,707 / 2,027 MiB (+320) |
| sig2 | 2,067 / 2,217 MiB (+150) | 1,085 / 1,234 MiB | 1,579 / 1,643 MiB (+64) |
| Hills | 1,840 / 2,016 MiB (+176) | 1,011 / 1,097 MiB | 1,387 / 1,451 MiB (+64) |
| Fight | 2,256 / 3,190 MiB (+934) | 1,265 / 1,529 MiB | not sampled (the probe prints no load line) |

The R2 has 8 GB of RAM and 4 GB on the card. The heaviest run (the fight
with the dressing) peaks at 3.2 GB of commit and the city at 2.1 GB of
the card.

**What it looks like.** These stills are from this PC's 3090: the same
build and the same flights in the owner's Enhanced flight environment
(`Fly-Fleet.ps1 -DryRun` for each scene, the city packages' levers
dropped), dressing on left and off right, in
`<lane-scratch>\dressing960\stills\look\` (`*-pair-half.png` at half
size, `*-pair.png` full).

- City at 45 s (`city45-Chase-pair-half.png`, `city45-Cockpit-pair-half.png`):
  the plaza's trees, the planters, lamps, benches and a parked truck. Off,
  the plaza and the street are bare paving. 63-70% of the pixels differ,
  most of them by the ground's grass and shadows.
- City at 97 s, the flight's end (`city97-*`): the street's trees and lamps
  in the cockpit view; 10-12% of the pixels differ.
- bet3 at 40 s (`bet3-40-*`): the row of trees along the city's edge
  beside the building, and grass tufts. Off, a bare lawn and kerb; 7% of
  the chase view differs.
- Hills at 40 s (`dou1scn1`, `hills-40-*`): a few far trees and tufts;
  0.3% differs.
- sig2 at 70 s (`sig2o-70-*`, the original world assets as the 960 has
  them): inside the base, 16 pixels differ. The dressing is not in view.
- The fight at frames 60, 180 and 300 (`fight-060-pair-half.png` and on;
  `MERCS_DEBRIS_REVIEW_COST_STILLS`): grass under the blasts, about 1% of
  the pixels differ.

On the 3090 the fight's device wait is 8.12 ms off and 9.97 on (median),
and its compose 6.80 and 8.36.

**Seen on the way** (not this lane's to fix): on the 3090, the sig2
standard-run replay with the *remade* world assets (the owner's sig2
flight, `MERCS_WORLD_ASSETS=remade`) lost the device near 70 s, after
the cockpit still ("Parent device is lost", exit 101), with the dressing
on and off alike, twice. The held walk on the same scene and assets, and
the replay with the original assets, ran clean. Logs:
`<lane-scratch>\dressing960\stills\sig2-70-lost1\` and `-lost2\`.

**The Mac**: the same cases, on and off, as steps for the owner to run
on the M2 (Metal has no GPU timers, so whole frames and the device's
wait instead): `<worktrees>\MAC_DRESSING_STEPS.md`.
Its script and round nine's code as a git bundle are on the share
(`<share>\mac\`), and its results land in
`<share>\mac\dressing\`.

## The desert city on the 960 (round twelve, lane desert-city, ADR 0180)

mcc4scn1 and mcc7scn1 take the street props, the lots, the city's edge,
the roof props and the solid tiers from round twelve
([ADR 0180](../decisions/0180-the-desert-city-detailed.md)). The owner
asked for it measured on the 960 before it becomes a default; his goal is
30 fps at 1080p in a heavy fight and 60 most of the time.

**How.** As dressing960's section above: this lane's release client at
`066adc90` (`C:\OpenMercs\fleet-desert-city\mercs-client-desert.exe` on
the R2) with round eleven's packages (`-Fleet C:\OpenMercs\fleet-85e91a8f`,
whose `remake\` holds the city packages), 1920x1080 over SSH, the census's
Enhanced set. Three variants: `on` (`MERCS_DRESSING=on`, the city's levers
unset, so the shipped packages), `streetoff` (`MERCS_DRESSING_URBAN=off`:
the desert's own dressing alone) and `off` (`MERCS_DRESSING=off`). Each
case ran twice, the second pass in reverse order (the cases and the
variants), after a warm-up that built the desert library and the city
trees into the player's cache. The census script is this lane's copy
(`<lane-scratch>\desert-city\r2tools\census960.ps1`), with three
cases: **mcc4-flight**, the owner's mcc4 flight of 2026-11-08 replayed
under the profile (71 s; it walks from the spawn north of the city and
reaches its streets at about 60 s; recorded before layout 4, so it
replays with no tiers, the roof props on the no-tier path); **mcc4-fight**
and **mcc7-fight**, the staged heavy fight (the cost run, 360 frames)
stood in the x = 101 m street at z = 700 m facing south, down 1.1 km of
street lined with planted trees (`MERCS_DEBRIS_REVIEW_STAND=101,700,180`);
and **city-flight** (bet1, the control). The runs are in
`<lane-scratch>\desert-city\r2\20261108-204917-dc-main-dc1\`, the
summaries `r2\stats-dc1.txt` (`dcstats.py`) and the passes by `dcpass.py`.
GPU busy as above (span less between, one row a frame); every case is
GPU-bound, so fps is 1000 / busy. The two runs of each variant agree to
0.07 ms in every busy cell; the control's on and off are dressing960's to
0.01 ms (13.32 / 15.78 against 13.32 / 15.77).

| Case | busy median, off / streetoff / **on** | busy p95, off / on | fps median (p95), off / on | props a view (on) |
| --- | --- | --- | --- | --- |
| mcc4 flight, whole 71 s | 13.39 / 13.60 / **14.56** | 18.72 / 18.90 | 75 (53) / 69 (53) | 221 |
| mcc4 flight, 60-71 s (in the streets) | 10.31 / 10.32 / **13.76** (+3.45) | 12.34 / **16.06** | 97 (81) / **73 (62)** | |
| mcc4 flight, 1-58 s (the desert, the approach) | 14.13 / 14.33 / 14.87 | 19.12 / 19.26 | 71 (52) / 67 (52) | |
| **mcc4 staged fight, in the street** | 27.54 / 27.78 / **36.26** (+8.72) | 30.52 / **37.84** | 36.3 (32.8) / **27.6 (26.4)** | 463 |
| **mcc7 staged fight, in the street** | 34.30 / 34.52 / **41.54** (+7.24) | 37.85 / **43.51** | 29.2 (26.4) / **24.1 (23.0)** | 484 |
| bet1 city flight, 35-97 s (the control) | 14.20 / 14.54 / 18.25 | 24.57 / 28.47 | 70 (41) / 55 (35) | 345 |

**Where it goes** (per-pass GPU rows, on less off): in mcc4's streets the
passes add 3.42 ms: the props' own pass 2.06, the shadow map 0.68 (0.44
to 1.12), the world's faces 0.41, the cockpit 0.19. In the mcc4 fight
they add 7.11: the props 5.64 (0.17 to 5.81), the shadow map 1.07, the
plumes 0.29; in the mcc7 fight 5.83: the props 4.55, the shadow map 0.82.
The desert's own dressing costs nothing measurable here (streetoff is
off to 0.25 ms): its props are sparse (16 a view). The CPU's frame
(steps and compose less the device's wait), off to on, rises 1.7 ms in
the flight (8.2 to 9.9), 4.2 in the mcc4 fight (7.6 to 11.8) and 9.5 in
the mcc7 fight (9.9 to 19.4); every case stays GPU-bound.

**Start-up and memory** (on / off): mcc4's load 10.6 / 7.9 s; peak
commit 3,194 / 2,545 MiB in the flight, 2,974 / 1,984 in the mcc4 fight
and **3,590** / 2,654 in the mcc7 fight, the highest of these runs
(the R2 has 8 GB); the card's memory in use 2,421 / 2,102 MiB in the flight.

**Against the goal.** Flying mcc4's streets fits: 73 fps median and 62 at
p95, against bet1's 55 and 35 in its streets. **The staged heavy fight
in a street does not**: mcc4's falls from 36 fps to 28 (p95 26), under
30. mcc7's fight is at 29 fps with no dressing at all (its Mechs and its
fight cost more), so no density brings it to 30; the props take it to 24.
The view is the worst case the city holds, straight down a long street of
trees (463 props a view against 192 in bet1's fight). To bring mcc4's
fight back to 30 fps (33.3 ms) the street props must cost about 5.8 ms
there instead of 8.7, a third less. **Proposed** (not built, not
measured): on the two desert maps, a tree in every other planter along the
streets (the empty planters kept) and the lots' trees at half: the trees
are the street's tallest props and their foliage overlaps all the way
down a street, so they are the likely bulk of the pass (the pass is not
yet split by kind). A lever (`MERCS_DRESSING_URBAN_TREES=<share>`) would
measure it on the 960 against this run before a share is chosen.

## mcc7's staged fight against mcc4's (round thirteen, lane mcc7-fight)

Round twelve's run above put mcc7's staged fight at 34.30 ms of GPU with
no dressing (29 fps), against mcc4's 27.54 (36 fps). mcc7 is built from
mcc4's own areas, so the owner read it as "something else (not dressing)
causing poor performance on these maps on the 960". This section finds
what costs mcc7's fight the 7 ms, pass by pass. It also splits each map's
frame into the dressing and the map, against bet1's fight. Nothing drawn
changed.

**In short.** The 7 ms is not the map. mcc4's scene flies a Stalker,
which has no remade cockpit, and its fight kills three archive Mechs.
mcc7's scene flies the Timber Wolf with its remade cockpit, and its fight
kills the remade Commando, whose break-up adds smoke and fire. With no
dressing, mcc7's fight costs what bet1's costs (34.50 against 33.96 ms).
The desert maps' own extra is the street's dressing, 7.0 to 8.4 ms where
bet1's fight pays 0.45. In the frame a flight actually gets, where the
plumes drop to half resolution, mcc7's street fight with the dressing is
31.77 ms (31 fps).

**How.** The client is this lane's release build at `bccec25c`, which is
the flown build `de0fd6f5`'s code
(`C:\OpenMercs\fleet-mcc7-fight\mercs-client-mcc7.exe` on the R2). The
packages are round eleven's, as round twelve used
(`-Fleet C:\OpenMercs\fleet-85e91a8f`). 1920x1080 over SSH, the census's
Enhanced set, the cost run of 360 frames with the volleys on. mcc4 and
mcc7 stand where round twelve stood them
(`MERCS_DEBRIS_REVIEW_STAND=101,700,180`); bet1 stands where its scene
starts, as in round ten. The census script is this lane's copy,
`<lane-scratch>\mcc7-fight\r2tools\census960.ps1`. It adds cases that
fly another Mech in the same fight with `--mech timbrwlf` or `--mech
stalker` (the debris review is a picture probe, so it flies the Mech
`--mech` names), and mcc7's fight with the remade interior off
(`MERCS_COCKPIT_INTERIOR=off`, the archive's shell drawn instead). Each
case ran twice, the second pass in reverse order, with the dressing on
(`MERCS_DRESSING=on`, the shipped city packages) and off. GPU busy is the
GPU's own timers, span less between, one row a frame, the first frame
left out; fps is 1000 / busy. The runs are in
`<lane-scratch>\mcc7-fight\r2\` (`*-mf1`, `*-mf2a`, `*-mf2b`,
`*-mf3`, `*-mf3c`). `mfstats.py`, `doctable.py` and `pairdiff.py` beside
them summarise them into `r2\stats-*.txt`, `r2\table-*.md` and
`r2\pairs-*.txt`. **The controls.** mcc4's and mcc7's fights with their
own Mechs read 27.79 and 34.50, against round twelve's 27.54 and 34.30 on
another build. Every pair of runs agrees within 0.06 ms.

**What differs between the two fights.** It is not the place. mcc7scn1
builds the same four areas as mcc4scn1 (`mcc4are1`, `2`, `4` and `5`, the
same 281 bodies and 10,311 triangles) under the same sky, fog and two
lights, and the stand is the same street. Two things differ, as the
3090's stills show (`<lane-scratch>\mcc7-fight\stills\sheet-0-180.png`
and `sheet-60-300.png`).

- **The player's Mech.** mcc4's scene flies a Stalker (`stk00std`). It
  has no remade cockpit, so the view is the archive's 42-face shell with
  the world over the whole screen. mcc7's scene flies the Timber Wolf
  (`tbr00std`). Its remade cockpit (65,846 triangles, 41 lights inside)
  draws the dash over the bottom fifth of the view. bet1's scene also
  flies the Timber Wolf.
- **The fight.** The cost run kills the scene's first three AI Mechs.
  mcc7's three include the remade Commando, as bet1's do, and its body
  breaks into its parts. mcc4's three are all archive models. The run
  counts at most 83 chunks in 16 blowouts and 10,998 plumes on mcc4, 121
  in 28 and 13,076 on mcc7, 104 in 21 and 13,868 on bet1. Flying another
  Mech leaves these counts unchanged, so the fight goes with the scene.

**The fights, pass by pass** (R2 run mf1). The GPU timers mark every pass
here, which keeps the plumes at full resolution (see the flight's frame
below). Busy is in ms; the passes are means a frame. Cockpit is the
interior's opaque faces, shadow tiles and glow; faces are the world's;
relief is the relief ground; Mechs are the remade Mechs. The sky and the
world's other rows, each under 0.35, are left out.

| Fight, player's Mech | dressing | busy median (fps) | p95 | mean | cockpit | glass | faces | relief | plumes | props | shadow map | Mechs | HUD, dash |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| mcc4, Stalker (its own) | off | **27.79** (36) | 30.68 | 26.03 | 0 | 0 | 6.48 | 6.64 | 11.51 | 0.28 | 0.55 | 0 | 0.47 |
| mcc4, Stalker (its own) | on | **36.23** (28) | 37.82 | 32.91 | 0 | 0 | 6.54 | 6.68 | 11.80 | 5.81 | 1.51 | 0 | 0.47 |
| mcc4, Timber Wolf | off | **30.07** (33) | 32.55 | 28.24 | 3.48 | 2.58 | 5.02 | 4.39 | 11.33 | 0.27 | 0.63 | 0.01 | 0.43 |
| mcc4, Timber Wolf | on | **37.23** (27) | 38.76 | 34.29 | 3.50 | 2.58 | 5.06 | 4.41 | 11.53 | 5.06 | 1.61 | 0.01 | 0.43 |
| mcc7, Stalker | off | **32.88** (30) | 37.09 | 30.19 | 0 | 0 | 6.52 | 6.69 | 15.03 | 0.27 | 0.78 | 0.36 | 0.43 |
| mcc7, Stalker | on | **40.25** (25) | 43.21 | 36.32 | 0 | 0 | 6.61 | 6.75 | 15.29 | 5.25 | 1.52 | 0.36 | 0.43 |
| mcc7, Timber Wolf (its own) | off | **34.50** (29) | 37.98 | 31.91 | 3.54 | 2.61 | 5.05 | 4.43 | 14.24 | 0.26 | 0.94 | 0.37 | 0.37 |
| mcc7, Timber Wolf (its own) | on | **41.51** (24) | 43.49 | 37.57 | 3.58 | 2.65 | 5.12 | 4.46 | 14.53 | 4.72 | 1.66 | 0.37 | 0.37 |
| mcc7, Timber Wolf, interior off | off | **33.13** (30) | 34.95 | 29.68 | 0 | 0 | 6.31 | 6.04 | 15.09 | 0.28 | 0.94 | 0.48 | 0.44 |
| bet1, Stalker | off | **30.86** (32) | 32.91 | 26.98 | 0 | 0 | 0.59 | 9.89 | 14.24 | 0.36 | 0.82 | 0.41 | 0.43 |
| bet1, Stalker | on | **31.27** (32) | 33.34 | 27.39 | 0 | 0 | 0.59 | 9.89 | 14.24 | 0.73 | 0.86 | 0.41 | 0.43 |
| bet1, Timber Wolf (its own) | off | **33.96** (29) | 35.51 | 30.25 | 3.55 | 2.64 | 0.60 | 7.18 | 13.90 | 0.35 | 0.97 | 0.39 | 0.36 |
| bet1, Timber Wolf (its own) | on | **34.41** (29) | 35.98 | 30.67 | 3.56 | 2.64 | 0.60 | 7.17 | 13.90 | 0.73 | 1.01 | 0.39 | 0.36 |

**What costs mcc7 more.** Round twelve's gap, mcc7 with its Timber Wolf
less mcc4 with its Stalker, is 6.72 ms of the median here (5.88 of the
mean). Held one thing at a time:

- **The fight, with the Mech held.** mcc7 less mcc4 is +4.43 ms of the
  median (+3.67 of the mean) in the Timber Wolf and +5.10 (+4.16) in the
  Stalker. In the Timber Wolf the plumes add 2.91, the remade Mechs 0.37
  (the Commando), the shadow map 0.31 (its casters), and the world's
  faces and relief 0.07 between them. The plumes peak at 20.2 ms on mcc7
  against 16.3 on mcc4, in frames 150 to 210.
- **The cockpit, with the scene held.** The Timber Wolf less the Stalker
  is +2.29 ms on mcc4 (+2.21 mean), +1.62 on mcc7 and +3.10 on bet1. The
  remade interior costs 6.06 to 6.19 a frame in these fights: its opaque
  faces 3.1-3.2, its glass 2.6, its shadow tiles 0.3, its glow 0.03 and
  the dash's screens 0.1. Its dash hides part of what the Stalker sees,
  which takes 1.46 off the world's faces and 2.26 off the relief on mcc4,
  and 2.71 off the relief on bet1. mcc7 in the Timber Wolf with the
  interior off reads 33.13, 1.38 under the interior on.

So 4.4 of the 6.7 ms is the fight the scene stages and 2.3 is the
cockpit its Mech has (5.1 and 1.6 taken in the other order). **None of it
is the map, and none of it is the dressing.** The dressing is off in
every one of these rows, and with the same Mech the world's own passes
(faces 5.0-6.5, relief 4.4-6.7, sky 0.07) agree on the two maps to 0.1 ms.

**The dressing and the map, against bet1**, in the same run on the same
build. bet1's fight, round ten's control, reads 33.96 with no dressing.
Round ten's build read 33.02; since then the plumes cost 0.46 more and
the props' pass 0.18 (the roof tiers drawn whenever solid, round twelve).
With its own Mechs and no dressing, **mcc7's fight is bet1's to 0.55 ms**
(34.50 against 33.96; the mean 1.67 more). What differs is where they
stand. Down mcc7's street the buildings' faces cost 5.05 against bet1's
0.60, and the relief 4.43 against 7.18, so the world costs 1.5 more and
the plumes 0.3 more. mcc4's fight is the cheap one, with no remade
cockpit and three archive Mechs.

The dressing, on less off in the busy median, adds **7.01 ms on mcc7 and
8.44 on mcc4** (7.16 with mcc4's fight flown in the Timber Wolf, whose
dash hides some of the props). On bet1, at its own stand, it adds
**0.45**. A view there holds 192 props, against 463 and 484 in the desert
street. The props' own pass is 4.5-5.5 ms of it and the shadow map
0.7-1.0, where the props cast. Of mcc7's 41.51 ms with the dressing, then,
about 7.0 is the dressing, 4.4 is its fight being heavier than mcc4's,
and 1.6 is the remade cockpit over the shell. The rest is what every
fight here pays for the plumes, the cockpit and the world in view.

**The frame a flight gets: the plumes' Dynamic resolution.** The census
times each pass with timestamps inside the passes, and while it does,
the plumes stay at full resolution (`Hardware::plumes_at_half` refuses the
half path then, ADR 0145). A flight keeps timers only at its submissions'
edges, for Dynamic's own use, and Dynamic is the default: the plumes go
to half resolution while the GPU is over its budget and they are heavy.
The owner's launches leave it so (his mcc4 flight of 2026-11-08 set
`MERCS_GPU_TIMERS=off` and no `MERCS_PLUMES_HALF`). R2 run mf2a timed the
same fights with the timers at the submissions' edges only
(`MERCS_SELFTEST_PROFILE_GPU=submissions`, no pass rows), where Dynamic
engages as in a flight. In all 16 of its runs the plumes went to half by
the fight's 30th frame and stayed there.

| Fight, player's Mech | busy median, dressing off / **on** (fps) | p95, off / on | the half plumes' passes (mean) |
| --- | --- | --- | --- |
| mcc4, Stalker (its own) | 21.10 (47) / **27.81 (36)** | 22.27 / 30.55 | 5.28 |
| mcc4, Timber Wolf | 23.59 (42) / **29.20 (34)** | 24.56 / 32.17 | 5.30 |
| mcc7, Timber Wolf (its own) | 26.26 (38) / **31.77 (31)** | 27.43 / 34.43 | 6.69 |
| bet1, Timber Wolf (its own) | 24.96 (40) / **25.38 (39)** | 26.69 / 27.21 | 6.61 |

The timers' level did not move these numbers. The same fights timed at
the submissions' edges with the plumes held at full
(`MERCS_PLUMES_HALF=off`, R2 run mf3c) read 34.50 on mcc7 and 33.94 on
bet1, where the pass timers read 34.50 and 33.96. So the 8.2 ms off
mcc7's fight (34.50 to 26.26) and the 9.0 off bet1's are the half plumes.

**Against the goal** of 30 fps at 1080p in a heavy fight: in the frame a
flight gets, every one of these fights holds 30 fps at the median. mcc7's
street with the dressing comes closest, 31.5 fps at the median and 29 at
p95. Round twelve's 24 fps for mcc7 came from the census's
full-resolution plumes, which a flight on the 960 does not draw in a
fight this heavy.

**The cockpits with no fight** (R2 run mf2b, the city's held walk for 20 s,
no dressing). The Catapult's cockpit reads 11.10 ms (its opaque faces
3.42, its glass 1.01), the Timber Wolf's 10.67 (2.03 and 1.65, and 0.61
for its dash's screens), and the Stalker's shell 7.91. The Timber Wolf's
cockpit costs no more than the Catapult's. In the fight its opaque faces
cost 1.15 ms more and its glass 0.95. That run is another scene, so this
is most likely the fight's lights reaching into the cockpit.

**The cockpit's glass, split** (R2 run mf3, no dressing). The diagnostic
`MERCS_COCKPIT_GLASS=canopy|covers|none`, which this lane adds and which
is off by default, discards the other kind of glass in the glass pass.
Unset, mcc7's fight reads 34.51 against mf1's 34.50.

| Case | busy median: both (the look) / covers left out / all glass left out | glass row: both / canopy alone / covers alone |
| --- | --- | --- |
| mcc7's fight, Timber Wolf | 34.51 / **31.93 (-2.58)** / 31.88 | 2.61 / 0.15 / 2.51 |
| the city's held walk, Timber Wolf | 10.67 / **9.18 (-1.49)** / 9.09 | 1.65 / 0.15 / 1.54 |
| the city's held walk, Catapult | 11.04 / **10.20 (-0.84)** / 10.12 | 1.01 / 0.12 / 0.94 |

The canopy over the whole view costs about 0.1 ms. The rest is the
display covers, the glass within 2.5 units of a lit face
(`remake_cockpit::covers`). On the Timber Wolf they are the dash's whole
display panel, about 18% of the view by a ray count over the package's
glass (`<lane-scratch>\mcc7-fight\glasslayers.py`; 14% on the
Catapult). Each cover fragment runs the interior's whole lighting
(`light_at`, with the sun's tile, the world's shadow map, and each light
of its cell with its GGX and shadow tile). The display beneath it has
just run the same function for the same pixel. The covers add little to
the picture. In the 3090's still at frame 60, leaving them out changes
441k pixels, 21k of them by more than 8 levels and none by more than 13,
all on the dash (`<lane-scratch>\mcc7-fight\local\glass-both\cost-060.png`
against `glass-canopy\`).

**What the device counts.** This PC's 3090 under Vulkan counted the
fragment shader's invocations and the samples that passed their depth
test, by kind (`gpu_counts.rs`'s pipeline statistics, the timers off; a
count, not a time; `<lane-scratch>\mcc7-fight\counts\`, summarised by
`countstats.py`). These are means a frame of mcc7's fight in the Timber
Wolf with the dressing, against the view's 2.07 M pixels.

- The plumes shade 77.5 M fragments, **37 a pixel** at full resolution
  (mcc4's fight 62.0 M, 30 a pixel). Their cost is their overdraw, which is
  why half resolution saves so much.
- The cockpit's glass shades 2.03 M, 0.98 a pixel, so the whole view once.
- The cockpit's opaque faces shade 0.43 M, 0.21 a pixel, each pixel once
  because their depth pass goes first.
- The world's faces shade 1.55 M (0.75 a pixel), the relief ground 0.73 M
  (0.35).
- The props shade 1.08 M fragments for 0.35 M samples that pass, 3.1 to 1.
  Their shader discards a leaf's clear texels and the dithered fade's
  after its three map samples, so most of the other 0.73 M pay for those
  samples and not the lighting.

**Proposed, not built (ADR 0182 held): light the covers in their face's
own pass.** At load, mark each lit face that a cover lies over, by the
same 2.5-unit rule turned round. That face's `fs_main` then adds the
cover's reflection from the same walk over its cell's lights. Beside the
face's own highlight it takes the cover's, with the cover's roughness,
f0 and mirror term as `fs_glass` has them, sharing each light's reach and
shadow tile. It blends the result over the face as the glass pass blends
it, the same Fresnel and highlight making the alpha. The covers then
leave the glass pass. A face lies at most 2.5 units behind its cover, so
the light directions and shadow lookups move by that much and no more.
That makes it near exact; the fix lane holds it to today's stills (pixels
differing by more than 2 levels, on the dash only) with this lane's lever
as the control. **Expected saving on the 960**: most of the covers' 2.5
ms in mcc7's fight (1.5 in a quiet Timber Wolf flight, 0.9 in the
Catapult's), less a second GGX a light on the covered pixels, which is
likely a few tenths. That is about 2 ms in the fight. In a flight's frame
it would take mcc7's street fight with the dressing from 31.77 ms to
about 29.8 (34 fps), and its p95 from 34.43 to about 32.4 (31 fps). It
leaves the street dressing alone (5.5 ms of mcc7's flight frame, 6.7 of
mcc4's, which is lane desert-plant's planting), and the plumes' overdraw,
which the half path already handles.

**Built, and slower** (lane cockpit-covers, ADR 0182): the covers drawn in
their faces' own pass (`MERCS_COCKPIT_COVERS=pass` on the parked branch
`fleet/cockpit-covers`, each face cut at load
into the pieces each cover lies over as the eye sees it) keep the look (the
3090's stills of this fight: a few hundred edge pixels over 2 levels) and
take 2.0 ms out of the glass pass here, but the opaque pass grows 3.3:
mcc7's fight in the Timber Wolf 34.38 -> 35.70 ms, the Timber Wolf's quiet
walk 10.65 -> 11.32, the Catapult's 11.04 -> 11.02, and the flight's frame
of the fight with the dressing 31.65 -> 32.82 (R2 runs cc1 and cc1s,
`<lane-scratch>\cockpit-covers\r2\`). The glass layer stays the
default.

## The desert city planted hot on the 960 (round thirteen, lane desert-plant, ADR 0180)

Round thirteen plants mcc4 and mcc7 for their climate
([ADR 0180](../decisions/0180-the-desert-city-detailed.md), amended): a
city tree in half the planters (the rest the desert's scrub), the trees'
leaves mostly brown and orange, and the desert's dry snags as the edge's
trees. `MERCS_DRESSING_PLANTING=temperate` plants them as round twelve did.

**How.** As round twelve's section above, with that lane's census copy
repointed (`<lane-scratch>\desert-plant\r2tools\census960.ps1`), the
release client at `bf61e047` (`C:\OpenMercs\fleet-desert-plant\mercs-client-plant.exe`
on the R2), the same packages (`-Fleet C:\OpenMercs\fleet-85e91a8f`), the
same three cases and stands, and three variants: `on` (the city's levers
unset: planted hot, the new default), `temperate` (round twelve's planting,
the control) and `off` (`MERCS_DRESSING=off`); each twice, the second pass
reversed, after a warm-up. The runs are in
`<lane-scratch>\desert-plant\r2\20261109-110019-dp-main-dp1\`, the
summaries `r2\stats-dp1.txt` (`dcstats.py`). The two runs of each variant
agree to 0.03 ms in every busy cell, and the temperate runs repeat round
twelve's `on` to 0.01 ms (13.76, 36.27, 41.53 against 13.76, 36.26,
41.54).

| Case | busy median, off / temperate / **hot** | fps median, off / temperate / **hot** | fps p95, off / temperate / **hot** | props a view, temperate / hot |
| --- | --- | --- | --- | --- |
| mcc4 flight, 60-71 s (in the streets) | 10.32 / 13.76 / **12.21** | 97 / 73 / **82** | 81 / 62 / **67** | |
| mcc4 flight, whole 71 s | 13.40 / 14.57 / **14.17** | 75 / 69 / **71** | 53 / 53 / **53** | 221 / 190 |
| **mcc4 staged fight, in the street** | 27.75 / 36.27 / **33.50** | 36.0 / 27.6 / **29.9** | 32.5 / 26.4 / **27.7** | 463 / 388 |
| **mcc7 staged fight, in the street** | 34.48 / 41.53 / **40.80** | 29.0 / 24.1 / **24.5** | 26.3 / 23.0 / **23.3** | 484 / 410 |

**Where it goes** (per-pass rows, hot less temperate): in mcc4's streets
the passes save 1.43 ms (the props' pass 0.50, the world 0.41, the shadow
map 0.22); in mcc4's fight 1.64 (the props 1.08, the plumes 0.27, the
shadow map 0.24); in mcc7's fight 0.61 (the props 0.58). Against off, the
street props now cost 5.75 ms in mcc4's fight (8.52 planted temperate, a
third less), 6.32 in mcc7's (7.05) and 1.89 in mcc4's streets (3.44). The
edge's snags cost nothing measurable: the flight's approach from the
desert (1-58 s) is 14.87 temperate and 14.83 hot. Peak commit: mcc7's
fight 3,624 MiB hot, 3,631 temperate.

**Against the goal.** mcc4's streets now fly at 82 fps median (67 at
p95). The staged heavy fight in mcc4's street comes to **29.9 fps**
(33.50 ms against 30 fps's 33.33): at the owner's line, not over it. mcc7's
fight is 29 fps with no dressing at all (lane mcc7-fight measures why), so
its 24.5 is the map's cost more than the planting's. Both fights' views
lost about 75 props (463 to 388, 484 to 410), yet mcc7's props' pass
saved about half of mcc4's (0.58 ms against 1.08); not split further here.

**The flight's frame** (lane mcc7-fight's way, its run mf2a: the GPU
timed at the submissions' edges only, `MERCS_SELFTEST_PROFILE_GPU=submissions`,
so the plumes' Dynamic resolution engages as in a flight; run dp2,
`r2\20261109-112040-dp-main-dp2\`, `r2\stats-dp2.txt` by mcc7-fight's
`mfstats.py`; each twice, reversed). Busy median (p95), off / temperate /
**hot**: mcc4's street fight 21.08 (22.24) / 27.77 (30.56) / **26.61
(28.76) ms**, 47.4 / 36.0 / **37.6 fps**; mcc7's 26.21 (27.40) / 31.72
(34.40) / **31.15 (33.54) ms**, 38.2 / 31.5 / **32.1 fps**. The temperate
runs repeat mf2a's `on` (27.81 and 31.77) to 0.05 ms. Timed so, the
street props cost mcc4's fight 5.53 ms hot against 6.69 temperate, and
mcc7's 4.94 against 5.51; both fights stay over 30 fps at the median and
at p95.

**The succulents in the treeless planters** (lane desert-plant2, ADR 0180
as amended: 3,955 agaves, aloes and barrel cacti on mcc4 in place of 1,609
scrubs; run su1, `<lane-scratch>\desert-plant\succ\r2\20261109-122033-su-main-su1\`,
`succ\r2\stats-su1.txt` by the same `mfstats.py`; the scrub is
`e490fd3e`'s client, by the variant's `EXE=`; each twice, reversed; the
submissions' edges, a flight's frame). Busy median (p95), scrub /
**succulents**: mcc4's street fight 26.63 (28.81) / **26.65 (28.81) ms**,
37.5 fps both; mcc4's streets in the owner's flight 14.10 (18.83) /
**14.43 (18.82) ms**, 70.9 / 69.3 fps, the world's opaque pass 0.17 ms
of the difference and the shadows' 0.09. Each repeat within 0.02 ms of
its pair.

## The plants' corners and the remade rock (2026-12-23)

The recorded city and `lut4scn1` flights, 30 s, High, 1920x1080, the dynamic scale off. GPU time a frame, the idle
between submissions left out; two controls a set, the same to 0.02 ms.

**A quarter of the pixels** says what each costs: the city's plants and props 4.30 to 3.81 ms (their corners),
`lut4scn1`'s remade terrain 6.03 to 2.06 ms (its pixels).

| City flight | Plants and props | Whole frame |
| --- | ---: | ---: |
| As it was, twice | 3.46, 3.46 ms | 11.65, 11.67 ms |
| `MERCS_FOLIAGE_QUADS=on` | **2.54** | **10.74** |
| `MERCS_FOLIAGE_PADDING=skip` | 3.63 | 11.83 |
| `MERCS_FOLIAGE_EARLY=on` | 3.52 | 11.71 |
| All three, twice | 2.71, 2.72 | 10.91, 10.93 |

**The quads are on by default everywhere from here.** An M2's city flight gained too: the whole frame's median 13.7
and 13.9 ms without them, 12.3 and 12.7 with. The other two cost this card a little and stay off.

**The picture is the same**: of four runs with quads and four without, seven agree to the pixel in every view. The
eighth lacked a patch of plants. That is the cells made off the frame arriving late, not the quads: the triangles
alone, their process held to two processors, lose more of them in every run (22,000 to 40,000 pixels). A comparison of
stills with plants needs several runs a side.

| `lut4scn1` | Remade terrain | Whole frame |
| --- | ---: | ---: |
| As it is, twice | 5.79, 5.80 ms | 11.77, 11.79 ms |
| The desert maps' cheaper mountain look (`MERCS_MOUNTAIN_LEAN=baked,fewer,under,one,near:1000`), twice | 3.77, 3.77 | 9.71, 9.71 |
| No mountain look at all (`MERCS_MOUNTAIN_LOOK=off`) | 2.71 | 8.65 |
| `MERCS_MATERIAL_ANISOTROPY=4` | 4.59 | 10.55 |

The cheaper look shows on `lut4scn1`: a near mound's pale stones fade into it. **It is the default there since the
owner's word on 1:1 stills, the same day** (`mountain_look::LEAN_SCENES`); `MERCS_MOUNTAIN_LEAN=off` for the look as it was.

## Unfinished

- **The chase view and a net game's client were not timed** (above): the
  windowed client draws nothing in an SSH session. At the R2's desk, from
  `C:\OpenMercs\package\census960\`:
  `.\census960.ps1 -Cases bet1-cockpit,bet1-chase,net-fre2` (the window
  cases log every frame with `MERCS_FRAME_LOG`, the GPU's passes joined;
  `census960.py` reads the `frames.csv`). That run also gives the flight
  loop's own CPU frame, which the self-test can only approximate.
- **The fight's shadow map** was not split between the Mechs' casters and
  the blast cubes. (Since split and cheapened: ADR 0148,
  `MERCS_SHADOW_TIMERS`.)
- **The cockpit's procedural paint** is named as the likely bulk of the
  interior's unlit 3.1 ms from the code; no lever isolates it.
- Scenes with the remade world assets (`sig2scn1` as Fly-Fleet flies it)
  were timed with the original assets, which is what the R2's package
  holds.

## Running it again

`census960.ps1` lives in `C:\OpenMercs\package\census960\` on the R2,
with the scene files beside it and `flights\` holding copies of
`tools/perf/standard-run/*.flight.json` (the scenes name them as
`flights/<name>.flight.json`). From this PC, `r2census.sh -Cases city
-Variants "\"base|x:MERCS_SHADOWS=off\"" -Tag T` runs one invocation under
the R2's GPU lock and copies the logs (no images) to
`<lane-scratch>\frame960\results\`; `python -I census960.py <folder>`
prints each run and the mean per case and variant. A variant's levers are
`K=V;K=V`; with the default two repeats the second pass runs every case
and variant in reverse order. A 20 s self-test takes about 40 s a run.
