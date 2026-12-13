# The phone's frame census (android lane, phase B, 2026-11-27)

The owner's phone: a OnePlus Ace 6 Ultra (PMB110, Dimensity 9500, Mali-G1-Ultra MC12, Vulkan, driver
r54p1), his LineageOS 23.2, the screen 2772x1272 at up to 165 Hz. **His active cooler was on for every
run** (his choice: stable, repeatable temperatures and fast cooling between runs); a passive suite comes
later. This is a measurement: nothing in the game changed for it. The model is
[the GTX 960's census](GTX960_FRAME_CENSUS.md).

- **Build**: the APK of `fleet/android` at `4786102c` (sha256 `ead1d252...`), release, built on the Android build PC.
- **Content**: what the phone has today, the archive's install tree alone. So the archive's cockpit (no
  remade interior or glass), the original textures, the archive's Catapult, no city props. Drawn: the
  relief ground, the foliage, the modern sky, the Enhanced HUD. The remade data comes with phase C and
  the textures with phase D (ASTC); the High rows are to be run again then (the owner's word).
- **Runs**: `tools/perf/census-phone/census_phone.py`, 132 runs, every one `selftest: ok` (or the fight's
  360 frames), none raising Android's "isn't responding". Raw logs: `<lane-scratch>\android\census\`,
  one folder per block (`20261127-141628-A-levels`, `-151444-B-scales`, `-154002-C-fight`,
  `-154948-D-split`, `-160659-E-classic`, `-160924-F-post`, `-162237-F-hud`, `-162728-F-foliage`).

## Read this first: the self-test runs at clocks a flight never sees (found the same evening)

**The off-screen self-test is the wrong instrument on this phone, for the CPU and for comparing
levels.** MediaTek's frame governor (`fpsgo`, running) sets the CPU's and the GPU's clocks from the
frames an app presents; the self-test presents none, so it ran on low clocks, and clocks that followed
its load. Two consequences:

- **The CPU figures below are the phone's slowest.** The census's 12 to 14 ms of CPU were on a 3.5 GHz
  core at about 1.3 GHz, the 4.21 GHz prime core idle. Neither Android's performance hint nor pinning the
  thread raised them (`MERCS_ANDROID_HINT`, `MERCS_ANDROID_CORES`: block `-171534-G-cpu1`; pinned to the
  prime core, it ran at 0.6 to 0.75 GHz and the frame took 19.9 ms).
- **Busy time does not compare levels.** A lighter level gets a slower GPU and takes nearly as long:
  the self-test had Low at 10.8 ms of GPU against High's 13.3, the window has 5.9 against 11.2. *Low saves
  little* and *the render scale buys little* below are artefacts of this, not the phone's.

**The window case** (`city-win`: the owner's bet1 relief flight replayed 60 s in the real window, every
frame logged; block `-173302-H-win`, two runs each):

| City, in the window | fps | interval median / p95, ms | GPU busy | CPU work | SoC mean / peak, C | thermal status | current, mA |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| High | 78 | 11.9 / 22.9 | 11.2 | 7.6 | 95 / 107 | 1 | 1381 |
| High, capped at 60 | 58 | 16.8 / 22.7 | 12.0 | 9.3 | 75 / 104 | 0 | 585 |
| Low | 134 | 6.2 / 13.5 | 5.9 | 4.7 | 99 / 108 | 2 | 1260 |
| Max | 75 | 12.2 / 23.8 | 11.7 | 8.3 | 97 / 107 | 1 | 1340 |

- In a flight **the GPU bounds the frame**: the CPU's work is 7.6 ms at High and it waits about 4 ms a
  frame on the GPU. The main thread runs 57 to 74% of the time on the prime core at about 2.6 to 3.2 GHz.
- **Uncapped, the governor runs the SoC near its limit at every level**, chasing the 165 Hz panel: Low
  was the hottest of all (status 2, light throttling at least). **A cap of 60 is the large heat lever**:
  20 C cooler on the SoC, less than half the current, status 0, 58 frames a second held.
- From here, a lever is measured in the window: **uncapped frames a second** (its cost at full clocks)
  and **the current and temperature at a cap of 60** (what a player's phone feels). The self-test stays
  for what a pass costs against its control in one run, read with care.

**The GPU's levers in the window** (the city at High, uncapped, at full clocks; block `-181601-I-gpu`,
two runs each, the repeats within 0.1 ms):

| Lever | GPU busy, ms | change | fps |
| --- | ---: | ---: | ---: |
| control (High) | 11.23 | | 78 |
| `MERCS_DRESSING=off` (plants and props) | 7.84 | **-3.4** | 106 |
| render scale 67%, `MERCS_UPSCALING=linear` | 8.13 | **-3.1** | 98 |
| `MERCS_SHADOWS=off` | 9.09 | -2.1 | 95 |
| render scale 67%, FSR (High's upscaling) | 9.30 | -1.9 | 92 |
| `MERCS_RELIEF_GROUND=off` (its drawing and its casting) | 9.34 | -1.9 | 92 |
| `MERCS_ANTI_ALIASING=off` (SMAA) | 10.19 | -1.0 | 86 |
| `MERCS_FOLIAGE_DISTANCE=100` (High's 150) | 10.24 | -1.0 | 85 |

In a flight the render scale pays after all, and FSR's own pass costs about 1.2 ms of what it saves on
Mali. The dressing is the largest single cost; the shadow map the next.

## With the remade data (phase C, 2026-11-29): the High rows again

The owner's word was to run the High rows again once the remade data is on the phone. Phase C put it there
(`files/bundled`, about 2.4 GB). The APK is `fleet/android` at `710c8743` with Android's defaults (the five
levers, one-pass FSR, the pipeline cache). These are window runs (`city-win`), one pass each, his cooler on.
The control points the remade Mechs and world at nothing (`MERCS_REMAKE=/none`,
`MERCS_WORLD_ASSETS_DIR=/none`), which is what the phone had before. bet1scn1 is not a remade-world scene,
so the difference is the remade Mechs and the player's remade cockpit: the Catapult's, with 69,096 triangles
and 32 lights inside. Blocks `census\20261129-164930-AR-remade` and `-165959-AR2-remade`.

| High, city-win | fps | interval median / p95, ms | GPU busy | CPU work | SoC mean, C | status |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| the archive's Mechs, capped at 60 (two runs) | 60.0 / 59.9 | 16.6 / 20.0 | 10.94 / 10.89 | 8.78 / 8.72 | 72 / 71 | 0 |
| **remade, capped at 60** | **50.3** | 18.5 / 31.1 | **17.23** | 10.81 | 90 | 1 |
| remade, uncapped | 51.8 | 19.1 / 30.6 | 17.28 | 10.42 | 84 | 0 |

**The remade data costs about 6.3 ms of GPU a frame here, and High no longer holds 60.** The control
matches session 6's (60.0 fps, GPU 10.85 ms). The frame log's means, control against remade at a cap of 60
(`s7\pass_means.py`), in ms:

- the GPU's world pass: 7.18 against 11.89 (+4.7; the cockpit's interior is drawn in it);
- the shadow map: 1.32 against 2.69 (+1.4);
- the interior's shadows: 0 against 0.87;
- the dash's canvas and levels: 0 against 0.37.

On the CPU, the gather phase is 0.89 against 6.74 (+5.9) and the cockpit phase 2.03 against 4.54 (+2.5).
The frame stays GPU-bound.

## With ASTC (phase D, session 8, 2026-11-29)

**The rows above hold no remade world textures**: `Auto` found no shipped BC7 folder on the phone. D1 puts
the ASTC folder in `files/bundled` (ADR 0047, decision 27). These are window runs (`city-win`, bet1, High),
one pass each, his cooler on. APKs `d2db4b7c` / `5dc89969` (`fleet/android` `f7511292`), the traced maps at
1024. The blocks are `census\20261129-180511-D1` onward.

| High, city-win | fps | GPU busy, ms | world pass, ms | SoC mean, C |
| --- | ---: | ---: | ---: | ---: |
| the original world textures, capped at 60 | 50.5 | 16.99 | 11.75 | 83 |
| **remade, ASTC, capped at 60** | **41.8** | **21.73** | 16.03 | 89 |
| remade, uncompressed, capped at 60 | 39.8 | 23.11 | 17.25 | 92 |
| remade, ASTC, uncapped | 42.2 | 21.74 | | 93 |
| Medium, remade, ASTC, capped at 60 | 55.4 | 15.10 | | 87 |

**ASTC takes about 1.4 ms of GPU** against the forced uncompressed maps: the bandwidth. **The remade world
still costs about 4.3 ms over the originals** in the world pass, and no single part holds it:

- **Map size**: maps at 1024 cost 21.49 ms, at 512 20.96 (2048: 21.73).
- **Shader parts** (`MERCS_WORLD_PROBE`): the point lights 0.8 ms; the lamps, highlight, sRGB, bump, and
  normal and ORM samples 0 to 0.4 each; all of them off 19.57 (-2.2). The albedo alone (8192) is 19.66.
- **Windows and emission** (`MERCS_WINDOWS`, `MERCS_EMISSION`): 0. Ground detail (the variety and slope
  materials) off: -1.0.
- **Draws**: the same 1126 against 1120 a frame (`MERCS_PASS_CENSUS`). The CPU's +5 ms gather is
  waiting (`acquire` +4.8).
- **Mali's counters, per frame**: main-phase cycles +32%, external reads x1.8, writes x2.1. The texture
  unit is about 10% busy and arithmetic 26-28%, with the execution core about 90% busy: the fragments wait
  on memory. Session 5's 16-bit maths bought the plumes nothing, and this points the same way.
- **The material build spills** (malioc on the shader as built: `MERCS_WORLD_SHADER_OUT`, `shader_dump`'s
  `MERCS_SHADER_EXTRA`): 64 registers at 50% occupancy, 1030 bytes of spill, load/store bound. Builds
  specialised by the material's flags spill 256 to 558. **But the spill is not the time**: probe 256
  (spill 324) saved 0.3 ms on the phone.
- **Anisotropy** (`MERCS_MATERIAL_ANISOTROPY`): 16x 21.48, 4x 20.95, 1x 20.47. **4x is Android's default
  (his word)**; the maps stay 2048.

**The shell rooms (D3)**: the starport, held 45 s after a rest (`s8\room_run.sh`; no frame log runs in the
shell, so presented frames come from SurfaceFlinger):

| Starport, full size (2772x1272) | fps | median interval, ms | SoC mean / peak, C | graphics memory |
| --- | ---: | ---: | ---: | ---: |
| ASTC (D3) | 40.1 | 24.1 | 82 / 84 | 1.23 GB |
| uncompressed | 39.4 | 24.1 | 93 / 97 | 1.94 GB |
| ASTC, the room at 0.67 (1857x852) | 70.4 | 12.1 | 85 / 87 | 1.18 GB |

**The rooms are bound by their pixels**, not their maps. D3 saves 0.7 GB and some heat. His proposal
(2026-11-29): 0.67 with one-pass FSR and a locked 30 fps in the shell.

**The shell at its cap** (`5a80beb3`; the starport, 45 s after a rest):

| Starport | fps | median / p95 interval, ms | SoC mean / peak, C | graphics memory |
| --- | ---: | ---: | ---: | ---: |
| 30 cap, full size | 29.9 | 36.1 / 42.4 | 67 / 68 | 1.16 GB |
| **30 cap, 0.67 with FSR** (Android's default since `032aafd6`) | 29.9 | 36.1 / 48.2 | **52 / 57** | 1.09 GB |
| 30 cap, 0.67 bilinear | 29.9 | 36.1 / 48.2 | 52 / 54 | 1.09 GB |
| 33 cap, 0.67 with FSR | 32.9 | 30.2 / 42.2 | 55 / 58 | 1.10 GB |

FSR's cost does not show in the heat. **The pacing is uneven**: at 30 a frame takes 4 to 7 of the 165 Hz
panel's refreshes (only 35% take 6 and 33% take 5); at 33, 56% take 5. The shell's timer cannot line up with
the refreshes; telling Android the rate is next.

## How to read the numbers

- **The case** is census960's self-test: `--selftest <scene> --mech catapult` under
  `MERCS_SELFTEST_PROFILE` with the GPU's timers one row a pass, 20 s of the default held input (full
  throttle, a quarter turn, the torso swung, firing), 1,200 cockpit frames drawn off screen. The fight is
  the debris review's cost run (`--probe debris-review bet1scn1`, 360 frames). Each case twice, the second
  pass in reverse order; the spreads of GPU busy were 0.01 to 0.25 ms.
- **A level** is `MERCS_QUALITY=<level>`: the client's own rows for it, as a phone player would get them,
  on a fresh install's settings. At 2772x1272 unless a row says otherwise.
- **GPU busy** is the GPU's own timers, the frame's span less the GPU's idle gaps. **CPU** is the
  self-test's steps and compose less its wait for the device. The self-test waits for the GPU every frame,
  so its **whole** frame is the two in series; **a flight overlaps them**, so its frame is about the
  larger of the two. His flight of bet1scn1 at High on this phone ran at 66 frames a second (median of
  5 s windows), against about 13 ms of each here.
- **Mali times whole render passes, and even those blur.** A tiler runs a pass tile by tile, so the
  timers' marks inside a pass all fall on its edges: the world's pass is one row (`world`: the ground,
  the plants, the sky, the Mechs, the cockpit), where the 960 split it into ground, props, cockpit, glass
  and the rest. The rows of consecutive passes also trade time: with the foliage cut in the hills the
  world's row fell 2.3 ms and the HUD's rose 1.4. **Only the total is to be trusted**, so every
  comparison below is of GPU busy, and the world's parts were found by turning each off (as the 960's
  *What moves them* did).
- **Temperatures** are the thermal HAL's (one SoC sensor reported as CPU, GPU and SoC; skin; battery),
  sampled every 2 s. *SoC, frames* is the mean over the timed frames. Every run's load, about 10 s with
  the prime core at 4.21 GHz, peaked the SoC at **103 to 106 C**; the thermal status stayed 0 (none) in
  all 132 runs, the skin under 35.6 C, the battery under 32.0 C. The phone gives the shell no power
  rails or GPU clock; the battery's current is a value the system renews every 20 to 40 s, kept in the
  raw logs only.

## The census

GPU busy, ms, mean of two runs. 16.7 ms is 60 frames a second, 33.3 ms is 30.

| Case (scene) | Low | Medium | High | Max | CPU at High | SoC at High, C |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| City, cockpit (`bet1scn1`) | 10.8 | 11.8 | **13.3** | 15.5 | 12.9 | 57 |
| Desert (`gra3scn1`) | 11.6 | 12.0 | **12.0** | 12.0 | 13.0 | 52 |
| Hills (`dou1scn1`) | 11.8 | 12.5 | **12.5** | 14.8 | 13.6 | 61 |
| Canyon (`sig2scn1`) | 11.8 | 12.1 | **11.9** | 11.9 | 13.5 | 49 |
| Dunes (`tra1scn1`) | 9.8 | 10.5 | **10.5** | 10.6 | 10.6 | 50 |
| Base (`lut4scn1`) | 11.2 | 11.7 | **11.2** | 11.2 | 11.7 | 50 |
| Heavy fight (`bet1scn1`, the cost run) | 12.8 | 17.6 | **25.1** | 26.6 | 7.4 (compose) | |
| City under Classic, High | | | 8.4 | | 8.0 | 47 |

**What it says.**
- **Every quiet frame holds 60 at every level, Max included** (9.8 to 15.5 ms of GPU), and the heavy
  fight holds the 30 floor at every level (25.1 ms at High, 40 frames a second).
- **The CPU is as large as the GPU.** About 11 to 14 ms of the self-test's frame, against 8.5 on the
  960's i7-6700T. The city at High: device recording 2.6, props 2.3, the simulation's steps 1.7,
  sprites 1.1, the world's recording 1.0, shadow casters 0.8, gaits 0.8. A flight on the phone is bound
  by both at once; each has 3 to 4 ms to spare under 16.7.
  **This CPU figure is not the CPU's best.** Over the timed frames the clusters' clocks averaged about
  2.0 GHz on cores 0 to 3 (2.7 at most), 1.1 to 1.7 GHz on cores 4 to 6 (3.5 at most) and **0.47 to
  0.57 GHz on the prime core 7 (4.21 at most)**, which ran at 4.21 only during the loads. Android does
  not know the client is a game, and a self-test that waits on the GPU every frame looks half idle to
  its governor. Where the main thread ran, and at what clock, is the first thing the optimisation work
  measures.
- **The lower levels save little in a quiet scene.** In the desert, the canyon and the base, Low,
  Medium and High are within 0.6 ms. Only the city and the fight gain from them.

## What moves them

The city at High (13.2 to 13.3 ms), each change against a control in the same block.

| Change | GPU busy | change | what it says |
| --- | ---: | ---: | --- |
| `MERCS_DRESSING=off` (plants and props) | 10.5 | **-2.7** | the largest single item |
| `MERCS_FOLIAGE_DISTANCE=100` (High's is 150) | 11.2 | **-2.1** | most of the dressing's cost is the far ring |
| `MERCS_FOLIAGE_DISTANCE=75` | 11.2 | -2.1 | nothing more below 100 |
| `MERCS_FOLIAGE_DISTANCE=30` | 11.1 | -2.2 | |
| Max (foliage 200) | 15.5 | +2.2 | |
| `MERCS_RELIEF_GROUND=off` | 11.9 | -1.3 | the shadow map's -1.0 is most of it; the ground's drawing about 0.3 |
| `MERCS_SHADOWS=off` | 12.2 | -1.0 | the shadow map's own pass |
| `MERCS_ANTI_ALIASING=off` (SMAA) | 12.2 | -1.0 | |
| `MERCS_LIGHTS=off` | 12.9 | -0.3 | |
| `MERCS_TERRAIN_VARIETY=off` | 13.3 | 0 | inert on the phone's original textures (likely) |
| render scale 80% | 13.3 | 0 | FSR's scale-up costs what the pixels save |
| render scale 67% | 12.6 | -0.6 | |
| render scale 50% | 11.7 | -1.5 | a quarter of the pixels |
| 1920x1080 (the 960's pixels, 0.59 of the phone's) | 11.6 | -1.6 | |

Elsewhere:
- **The hills**: foliage 150 to 30 moves only 12.6 to 12.1; there the plants are not what costs.
- **The Enhanced HUD in the open** (the desert at High): 12.0 against 10.8 with the original HUD,
  `MERCS_ENHANCED_HUD=0`: **1.2 ms**. In the city it is cheap (its row 0.6 ms against 3.4 in the desert;
  the 960 showed the same pattern, 0.2 against 1.1).
- **Low's scale-up**: FSR from 67% costs about 2.6 ms of post on the phone; linear instead saves 0.7 ms of
  the whole (10.9 to 10.2). Without SMAA, Low saves 0.2.
- **The desert at every scale** is 11.1 to 12.4 ms: nothing there scales with the pixels.

**The phone's world is geometry-bound, the 960's was pixel-bound.** On the 960, 0.44 of the pixels cost
0.55 of the time. On the phone a quarter of the pixels saves 1.5 ms of 13.3, and the plants' reach is
worth 2 ms. On a tiler every triangle is shaded and binned before any pixel. So on the phone the
render scale is the wrong lever and the foliage's reach the right one.

## Beside the GTX 960

The 960's figures are from its own census at 1920x1080, on the builds of their day: its levels were
timed on 2026-11-11 (ADR 0189, `<lane-scratch>\frame960\results\20261111-003230-levels1\`, the city
and the fight), the scenes in round five (2026-11-04, the flight build `bba1d5ce`). They drew the remade
textures, the remade Mechs and the remade cockpit, which the phone does not yet.

| Case | 960, GPU busy | phone, GPU busy | phone at 1920x1080 |
| --- | ---: | ---: | ---: |
| City at High (960 2026-11-11) | 12.9 | 13.3 | 11.6 |
| City at Low | 5.4 | 10.8 | |
| City at Medium | 9.9 | 11.8 | |
| Heavy fight at High | 31.7 | 25.1 | |
| Heavy fight at Low | 13.6 | 12.8 | |
| Desert (960 round five, every row on) | 15.8 | 12.0 (High) | 11.1 |
| Hills (round five) | 14.3 | 12.5 | |
| Canyon (round five) | 14.6 | 11.9 | |
| Dunes (round five) | 12.5 | 10.5 | |
| Base (round five) | 9.3 | 11.2 | |
| City under Classic | 1.2 | 8.4 | |

The top passes, the city at High:

| | the 960 (2026-11-11) | the phone |
| --- | --- | --- |
| The world | ground 4.62, props 0.46, sky 0.50, fans 0.30 (5.9) | one pass: 10.0, of which the plants about 2.7 and their reach beyond 100% 2.1 |
| The cockpit | interior 3.42, glass 1.01 (remade) | the archive's, inside the world's pass |
| The shadow map | 0.66 | 1.24 |
| Post (SMAA, the fade) | (in other rows) | 1.37 |
| HUD | 0.19 | 0.58 |

**What it says.** At the 960's own pixels the phone draws the quiet city in 11.6 ms against the 960's
12.9, with less to draw: no remade cockpit (4.4 ms of the 960's frame) and no remade textures. In the
heavy fight the phone is faster outright (25.1 against 31.7 at High). Where the 960 was cheap the phone
is not: Classic's flat city costs 8.4 ms against 1.2, and Low saves the 960 7.4 ms in the city but the
phone 2.5. **What costs the 960 (the ground's texture samples, pixels) is cheap on the phone, and what
was cheap on the 960 (triangles, fixed passes) is the phone's cost.** The remade cockpit's 3 to 5 ms and
the remade textures still have to come; with today's 13.3 ms at High the city would then stand at
about 16 to 18 ms unless something is taken out (an estimate, to be measured after phase C).

## The phone's quality defaults: provisional

**Not to be adopted yet** (the owner, 2026-11-27): this is the baseline before any work for this device
(the Dimensity 9500's CPU, the Mali GPU). That work comes first: what costs a frame on each side and
why, the levers found, and each tested; the defaults are chosen after it. What follows is what today's
numbers alone would suggest, kept for comparison.

Nothing is changed. The aim is 60 frames a second in the quiet scenes and the 30 floor in a
heavy fight, with headroom kept for the remade cockpit and the passive (cooler-off) case.

1. **High's rows, at the whole frame (100%), as the phone's default.** Render scale is the wrong lever on
   this GPU: 80% gains nothing, and FSR costs what it saves.
2. **The foliage's distance at 100% on the phone, not High's 150.** In the city, 2.1 ms (13.3 to 11.2),
   the largest saving found, and nothing more is gained below 100. The reason for 150 on the desktop
   (plants seen growing in at their edge) is the thing to look at on the phone's screen.
3. **Anti-aliasing (SMAA) off on the phone**: 1.0 ms, on a screen of about 450 pixels an inch where the
   edges are a quarter of the size of a 27-inch 1440p monitor's or smaller. A look for the owner to judge.
4. **A frame cap of 60 by default on the phone** (the row exists since session 2, OFF by default): the
   GPU and CPU then idle about a quarter of each frame in a quiet scene, for heat and battery. The
   uncapped flight ran 66 to 88 on the 165 Hz panel.
5. **Keep Low and Medium for the fight**: there they still count (12.8, 17.6 against 25.1 at High). On
   the phone a Medium of High's rows, near shadows, foliage 75% and the whole frame would suit better
   than the scale-down; that is a phone-specific level, a design question for later.

With 1 to 3, the city's quiet frame would be about 10 ms of GPU (13.3 less 2.1, less 1.0) and the CPU's
about 13 ms: the CPU then bounds a flight, and the next work for 60 with the remade cockpit on is the
CPU's frame (device recording, props, the simulation) and the cockpit's cost on Mali.

## What is open

- **The High rows again with the remade data** (phase C: the cockpits, the Mechs; phase D: ASTC
  textures), the owner's word.
- **The passive suite**, the cooler off: sustained performance and throttling.
- **The windowed frame**: the self-test draws off screen, so neither presenting at 165 Hz nor the
  compositor is in these numbers. A flight replayed in the window with `MERCS_FRAME_LOG` would give it.
- **The CPU's frame on the phone**, now as large as the GPU's: its split by part is in each run's
  `lit split:` lines (`census960.py --split`).
- **Why the hills keep their cost with the foliage cut** (the plants are not it there).
- A load peaks the SoC at 103 to 106 C even cooled; plan item 7 (the loading screen) touches the load.

## Running it again

From Git Bash on this PC, with the phone on USB and every pad switched off (a connected pad's motion
events, with no focused window to take them, raise "isn't responding" during a self-test):

```sh
cd tools/perf/census-phone
python -I census_phone.py plan --cases city,fight --variants low,high       # what would run
python -I census_phone.py run --cases city --variants high,xdressing --tag T  # into <lane-scratch>\android\census
python -I census_phone.py table <results folder>...                            # the means as Markdown
```

A run takes about 70 s with its rest (the phone back under 40 C first, 20 s at least). The variants are
in the script's head (`low` .. `max`, `s50` .. `s80`, `r1080`, `x<part>` for a part off) or
`label:K=V;K=V`.
