# The remade world on Mali: what costs what, and where to look next

A handover for the sessions that diagnose and build the game's optimisations for Mali. It gathers what the
android lane measured on the owner's phone over sessions 3 to 8 (2026-11-27 to 11-29), and, **first, what
the Mali session found and built (2026-11-29 night to 11-30)**. The goal is to run
OpenMercs' Enhanced game with the remade world (remade Mechs and cockpit, remade world textures, the
dressing, the relief ground, the smoke, the shell rooms) well on this GPU. Every figure here was measured;
untested ideas are marked as such.

The detail behind every number is in [PHONE_FRAME_CENSUS.md](PHONE_FRAME_CENSUS.md) (*Read this first*,
*With the remade data*, *With ASTC*) and the log, `<lane-notes>\android.md`
(sessions 3 to 8). [PHONE_DRAW_CALLS.md](PHONE_DRAW_CALLS.md) holds the draw-call census and a batching
design.

## The device

- **"Demeter"**: the owner's phone (Dimensity 9500, his LineageOS 23.2 build), plugged into the main PC over
  adb, serial `<phone-serial>`. It has 11 GB of RAM and a 2772x1272 panel at 165 Hz.
- **GPU**: Mali-G1 Ultra MC12, a tile-based GPU, under Vulkan through wgpu 26. It has `SHADER_F16`, ASTC
  (LDR and HDR) and ETC2, and **no BC**. Arm's offline compiler calls it "Mali G1".
- **Clocks follow presented frames.** MediaTek's governor (fpsgo) sets the CPU and GPU clocks from the
  frames an app presents. An off-screen self-test presents none and runs on low clocks, so **measure in the
  window** (the census's `city-win` case), never by the self-test's GPU busy across levels.
- **Heat is the real limit.** Uncapped, the governor runs the SoC near its limit at every level (95 to
  107 C). A cap of 60 is the big heat lever: 20 C cooler, under half the current. Everything is measured
  with the owner's active cooler on.
- **The owner also flies this on an RTX 3090 PC and an M2 Mac** (memory *owner-flight-machines*). The phone is
  this work's floor; later targets are Quest Pro, Pico 4 and Steam Frame.

## Mali session 3 (2026-12-01 evening to 12-02): read this first

On `fleet/android` from `486c39c7`. The log's *Mali performance, session 3* holds every block; the
blocks are `<lane-scratch>\mali-perf\census\*-s3-*`, their scripts `mali-perf\block-s3*.sh`.

**The owner's answers at its start**: the 16-bit shadow map and FSR's sharpening at 0.6 "Both fine"; the
render scale that follows the GPU, the lights gathered to 4 and Dynamic smoke **not flown yet**.

### Where it stands

| High, uncapped, GPU busy (block `*-s3-K`, `client-31`) | quiet, ms | fps | fight, ms | fps |
| --- | ---: | ---: | ---: | ---: |
| his recorded flight, the session's three defaults off (as it began) | 13.56 | 66.2 | 14.03 | 62.8 |
| **the same with them (Android's defaults now)**, two runs | 12.7, 13.1 | 70.2, 68.2 | **13.39, 13.53** | **65.5, 64.2** |
| the same two held at 100 % (`MERCS_RENDER_SCALE_DYNAMIC=off`) | 13.47 / 13.43 | | 19.11 / **18.32** | 48.2 / 49.9 |
| the staged heavy fight, without / with them | 13.2 / 13.5 | | 15.53 / 15.53, 15.67 | 55.9 / 57.1, 56.8 |

- In his flight the fight's shadow map is 2.55 ms against 1.8 with them; **the render scale now steps back
  up**, to 80 % at 45.6 s in both runs (it stepped down to 90, 80, 70 at 9.6, 10.6, 11.7 s); no run of
  session 2 or this one had stepped up before a flight's last frame.
- The staged fight does not move: it stands in the grass, where the cube holds no props and the city's
  casters are not drawn.

### What the fight's listed items turned out to be (each taken apart; the fight at 100 %)

| Item (the order session 2 left) | What it is | Taken |
| --- | --- | --- |
| **The lights' "1.3 ms for any light"** | every light off -1.3 in the staged fight (gathered to 4), one light -0.9; by receiver the ground -0.6, the world -0.15 to -0.3, the props -0.2. malioc: the world's lit and unlit builds both 64 registers at half occupancy, the lit one spilling 1030 bytes against 730 (session 8: the spill is cheap). **No fixed tax**: the gate keeps the unlit build wherever no light reaches; a few 200 m lights cover most of the view and each receiver walks them | nothing; the ground's 0.6 is the largest piece left |
| **The dressing's maps (D4)** | at a quarter of their bytes (what ASTC 4x4 hands over) the fight +0.21, at a sixteenth -0.46: **their memory costs no frame**. The dressing whole is -3.1 of his fight, 1.1 of it in the shadow map | **D4 saves memory, not time** |
| **The smoke at a third** | with the render scale following the GPU: the staged fight's heaviest seconds -0.25 ms (56.5 to 58 fps), his flight nothing | set aside |
| **Enhanced's debris** | -4.4 in the staged fight with Dynamic smoke (-2.7 dying down), in seven parts of 0.5 to 1.25: the pieces (their meshes, not the streaks and sparks), the fires, the blasts, the chunks, the trails, dust and marks, the flames | nothing; a part's half millisecond is inside the staged fight's spread |
| **The blast's cube** | in his flight its props are 0.4 ms; within 30 m of the blast takes all of it | **Android's default (his word)** |
| **The shadow map's growth** (the one cost the render scale does not shrink) | **the city, not the fight**: in the grass cascades 0 and 1 are 0.15-0.2 ms each, in the city 0.45-0.65, where 55-70 thousand props triangles join each; the far casters (the farther props' cut-out cards) 0.6 ms of the city's frame; `fs_shadow` may discard, so every prop's fragments lose Mali's early depth | **two Android defaults** (below) |

**Two things to know for a flight**:
- **The render scale steps back up once the frame would fit a step up, not when the shooting stops.**
  Before this session's shadow work, after his fight (46 to 60 s) the frame at 70 % was still 12 to 15 ms
  of GPU (the wrecks burning, their smoke); a step to 80 % was estimated at 14 to 17, so the rule waited
  until about 61 s (`mali-perf\busy_by_second.py`). With the session's defaults it steps up to 80 % at
  45.6 s (block K).
- **The staged fight stands at the mission's start, in the grass** (100, 809, heading 145; its line now says
  so): its blast's cube holds no props, and the desktop's cost run stands there too. His own fight walks
  into the city: measure the props' shadows in his flight, and stand the cost run where his flight is
  (`MERCS_STAGE_FIGHT=<second>,1` on the desktop prints the place; 40 s is 10.46, 358.80, heading 190).

### What was built

| Lever | What | Phone | Look | Default |
| --- | --- | --- | --- | --- |
| *Dynamic scale* on the Display tab (`1f02580a`) | the render scale that follows the GPU: OFF, 90, 80, 67, 50 %, under *Render scale* (his wording); `MERCS_RENDER_SCALE_DYNAMIC` over it | | | 67 % on Android, OFF elsewhere |
| `MERCS_BLAST_CUBE_PROPS=<m>\|full\|off` (`a2f6dccb`, `9dd9263c`) | the props drawn into the blast's cube only within so many metres of the blast | his fight -0.4 ms (the map's row 2.38 to 2.03) | a prop 30 to 60 m from a blast loses its shadow (no difference seen in the phone's captures) | **30 m on Android (his word)** |
| `MERCS_CASTER_DEPTH_ONLY` (`83f0701e`, `d1f9842c`) | a solid material's whole copies cast into a cascade with no fragment stage | the city -0.1 to -0.2 (cascade 1 0.83 to 0.57) | the same to the byte | **Android** |
| `MERCS_SHADOW_HOLD_MIDDLE` (`72d26c70`, `ac7f4322`) | the middle cascade (48 to 153 m) held in turn with the last, each drawn every other frame (`ShadowFit::keep_held_middle`) | the fight and the city about -0.35 (cascade 1 0.56 to 0.33) | a moving caster's shadow there trails a frame | **Android (his word)** |
| `MERCS_LIGHTS_SKIP=props` (`c8b228d7`), `MERCS_DEBRIS_COST_OFF=shards\|streaks` (`c3a3861c`) | measuring levers | | | |

**Set aside**: the far casters off (`MERCS_SHADOW_FAR=off`, -0.6 in the city) loses a mid-distance tree's
whole shadow (`look\s3-far-060-1to1.png`).

## Mali session 2 (2026-11-30, evening)

On `fleet/android` from `39c6c054` (`fleet/main`'s `84283df6` taken in: the Jenner, Panther and Atlas
cockpits and the owner's Blender pass). The log's *Mali performance, session 2* holds every block; the
blocks are `<lane-scratch>\mali-perf\census\*-s2-*`, their scripts `mali-perf\block-s2*.sh`.

**The owner's answers at its start**: the cockpit's set and the lights' merge at a tenth "flew fine, keep
it".

### Two flights to measure by

| High, uncapped, GPU busy | quiet, ms | fps | fight, ms | fps |
| --- | ---: | ---: | ---: | ---: |
| his recorded flight, Android's defaults at the session's start (`client-10`) | 13.3 | 67.4 | 19.6 | 46.9 |
| the same with the 16-bit shadow map and Dynamic smoke (`client-20`) | 13.2 | 68.1 | 19.3 | 47.7 |
| **the same with the render scale following the GPU, floor 67 % (Android's default now)** | 13.0 | 68.7 | **14.1** | **62.7** |
| the same two at the cap of 60 | | 59.5, 59.2 | 19.2, 13.6 | 47.9, **58.7** |
| **the staged heavy fight in the window** (`MERCS_STAGE_FIGHT=8,3`), the plumes at full | 13.6 | 66 | 26.1 | 35.8 |
| the same with Dynamic smoke | 13.3 | 67.7 | 22.2 | 41.9 |
| **the same with the render scale following the GPU too (Android's defaults now)** | 13.4 | 67.1 | **15.9** | **55.0** |

- **`MERCS_STAGE_FIGHT=<second>[,<rounds>]`** (`probe/staged_fight.rs`, `3f7733a3`) stages the cost run's
  fight over a played scene: three Mechs stood 30 m ahead of where the player then stands and killed half
  a second apart, a volley of real rounds every quarter second for three and a missile salvo every third
  for two, each six-second round. It presents frames, so the phone runs at a flight's clocks. With `8,3`
  the fight is 9 to 27 s of the flight and dies down to 45 s; read it with
  `mali-perf\humps3.py --fight 9-27 [--by 3] <block>`. The cost run's own stills are the same to the byte
  with the staging moved onto its `Fight`.
- His recorded flight hands the GPU 3 to 9 thousand puffs a frame; the staged fight 25 to 108 thousand
  (`MERCS_PLUMES_DYNAMIC_TRACE=1`, `mali-perf\trace_puffs.py`).

### What the fight still costs (each lever alone, the fight's seconds)

| Lever | recorded flight, 19.6 ms | staged fight, 26.1 ms |
| --- | ---: | ---: |
| the original world textures (`MERCS_TEXTURES=original`) | **-4.8 to -5.4** (quiet -2.7) | -5.1 |
| every point light off | -2.5 | -3.0 |
| the world and ground take no lights / the cockpit takes none | -0.95 / -0.21 | |
| shadows off | -2.4 (quiet -0.9) | |
| the blast's shadows off | -0.5 | |
| the plumes' pixels gone (`MERCS_PLUMES_PROBE=collapse`) | -0.6 | **-5.0** |
| the plumes at half after the pass / Dynamic | | -2.9 to -3.5 / -2.9 to -3.8 |
| the Mac launcher's `MERCS_TRAIL_SPACING=0.75` | 0 | -0.6 (-0.3 on top of half) |
| `MERCS_LIGHTS_MOST=16` | +0.3 (nothing) | |

**The remade world's materials taken apart** (block `*-s2-E-materials`; 4.83 ms of the fight and 2.94
quiet against the original textures):

| What the world's fragment reads | fight, ms | quiet, ms |
| --- | ---: | ---: |
| everything after its three samples (the lighting: point lights, lamps, highlight, sRGB, glass) | 1.28 | 0.16 |
| the normal and ORM samples | 0.86 | 0.28 |
| the albedo's 4x anisotropy (all three maps at 1x: 0.98 / 0.56) | 0.67 | 0.77 |
| its 2048 maps against 512 (the texels' memory) | 0.36 | 0.08 |
| what stays with one 512 albedo sample at 1x and no lighting (about 1 ms of it the relief ground's own material, session 8) | 1.66 | 1.65 |

No part is half of it. **It is not the varyings**: Mali's memory counters (`mali-perf\gpu-counters-memory.pbtxt`,
`counters2.sh`) show the varying unit's slots and the front end's reads the same a frame with the remade
world and the originals; the load/store unit writes 1.6 times and reads 2.0 times as much and the texture
unit reads 2.5 times as much from external memory, which is session 8's doubled external traffic.

**The shadow map by layer** (`MERCS_SHADOW_TIMERS=layers`, each layer a pass, so Mali times it), quiet /
fight: cascade 0, 0.30 / 0.77; cascade 1, 0.43 / 0.88; cascade 2 (drawn every other frame), 0.46 / 0.53;
**the blast's cube 0 / 0.80**; the receivers reading no map -0.65; the last cascade every fourth frame,
nothing. A fight frame's casters: the blast's cube draws 331 thousand of the props' triangles and 120
thousand of the remade Mechs' over its six tiles.

**The tail**: SMAA is 1.10 ms quiet and **1.69 in the fight** (its weights' pass searches along every
edge, and a fight is full of them); the instruments' pass 0.41, the blit 0.4 to 0.5. **A whole frame
loaded or stored costs about 0.1 ms on this GPU** (the tails cleared rather than loaded, the world's depth
left unstored: each within noise), so merging the tail's passes would buy a tenth or two each and is not
worth its risk. A frame is 16.7 passes quiet (the desktop's census by label: `desk\s2-passes`).

### The smoke, measured whole (the owner's suggestion, and what is written about it)

**His words (2026-11-30)**: "a large reduction in total allowed puffs on Android would probably also
massively improve performance. Perhaps combining multiple nearby puffs into a single sheet". Flown in the
staged heavy fight at full resolution (`*-s2-K-puffs`, `*-s2-N-scale`; the controls 24.8 to 25.7 ms):

| The staged fight's seconds | ms against full |
| --- | ---: |
| no plumes recorded at all (`MERCS_PLUMES_PROBE=none`) | **-6.0** |
| their pixels gone, their corners still placed (`collapse`) | -4.9 to -5.4 |
| every pixel they cover unshaded (`flat`) | -1.5 |
| **a tenth of the puffs at the same total cover** (`MERCS_PLUMES_LAYERS=0.1,2.13,0.6`; Android's is `0.25,1.35,0.6`) | **+0.1** |
| a tenth at 1.7 times / at today's size / a twentieth at today's size | -1.6 / -2.4 / -2.7 |
| a twentieth at three times the size | -1.1 |
| the trails spaced at twice a puff's width (`MERCS_TRAIL_SPACING=2`) | -0.9 |
| **drawn at a half / a third / a quarter of the frame a side** (`MERCS_PLUMES_HALF_SCALE`) | **-3.7 / -4.7 / -5.0** |
| at a half, unshaded | -3.8 |
| `MERCS_DEBRIS=cards` (Enhanced's debris off whole: no pieces, fires or their lights either) | -7.4 |

- **The count is free and the cover is not.** Fewer, larger sheets at the same cover change nothing;
  fewer at the same size save in proportion to the screen they no longer cover, and thin the smoke
  (`look\s2-puffs-120.png`, `s2-puffs-120b.png`).
- **Of the smoke's 6.0 ms, covering and blending the pixels is 3.4, shading them 1.5, placing their
  corners 0.6.** So a cheaper smoke shader, or baked sprites, could take at most 1.5 at full resolution
  and 0.15 at half; and drawing only the kept puffs (the dropped three quarters still run the vertex
  stage) at most about 0.45.
- **A smaller target is what pays**, as the one measured reference says (GPU Gems 3, chapter 23: 25, 46
  and 61 frames a second at full, half and quarter on its card). A third takes 4.7 of the 4.9; a quarter
  only 0.3 more. Stills: `look\s2-smokescale-120.png` and `-right.png` (softer, and a thin streak through
  the smoke breaks up). **A third is not a default**: with the render scale following the GPU the scene
  is already at 70 % in a fight and the plumes' target is a share of that.
- **What the web search found** (one research agent, primary pages where it could fetch them): Arm
  publishes nothing on particle overdraw as such; on Mali blended layers never cull one another and the
  fragment prepass skips them; no figures anywhere for Mali on baked sprites against per-pixel noise;
  a compute-tiled renderer that stops at opacity exists on the desktop (AMD, 2014) and would be a
  rewrite; 16-bit maths, tighter hulls than octagons, weighted blended transparency and froxel fog are
  not worth pursuing here.
- **Enhanced's debris whole is 7.4 ms of the staged fight** and still 2.5 while it dies down: 1.4 more
  than its smoke, in its pieces, its fires and their lights.
- `MERCS_PLUMES=off` is no bound (it changes nothing here: it does not take the debris's smoke out), and
  `MERCS_PLUMES_PROBE=quiet` reads 2.8 ms *slower* under Android's filtered noise: neither is an
  instrument on the phone.

### The render scale that follows the GPU

`MERCS_RENDER_SCALE_DYNAMIC=<floor>|off` (`hardware/scale_dynamic.rs`): the particles' Dynamic rule put
to the whole scene. The frame's render scale (the page's, its ceiling) steps 10 % down, never under the
floor, while 75 % of half a second's timed frames are over the 16.67 ms budget, and a step back up once
90 % of three seconds' frames would fit a step up within 85 % of it; nothing in a flight's first three
seconds. `open_scaled_scene` already takes its share every frame, so a step only makes the scene's
targets again. **Android's default at a floor of 67 % (his word on the stills and both flights)**.

| Fight seconds, fps | defaults before it | floor 80 | floor 67 | fixed 90 / 80 |
| --- | ---: | ---: | ---: | ---: |
| his recorded flight | 47.7 | 54.4 | **62.7** (rests at 70 %) | 49.3 / 54.9 |
| the same at the cap of 60 | 47.9 | | **58.7** | |
| the staged heavy fight | 41.9 | 51.2 | **55.0** (reaches 67 %; 60.5 dying down) | |

- The quiet seconds stay at 100 % (68 fps, as before).
- **A third of the frame's GPU time follows its pixels on this GPU** (12.5 ms at 90 % against 13.3; 16.2
  at 80 % against 19.3): the first rule took 0.7 and never stepped back up in the quiet seconds, and the
  first second's long frames stepped it down at 1.3 s. The share is 0.45 now.
- **Not yet seen: a step back up.** Both flights stay heavy to their end.
- **Its steps do not hitch**: the longest frames of the seconds it steps in are 42, 39 and 33 ms in his
  recorded flight against 37, 37 and 35 without it (the fight's own first frames), and 40 against 43 in
  the staged fight.
- Its stills (the desktop at the phone's size, SMAA, FSR's one pass; 100, 80, 70, 67):
  `look\s2-scale-12s-city.png`, `-trees.png`, `-mech.png`, `-dash.png`, `s2-scale-fight-120.png`. The HUD
  and the instruments are drawn at the frame's size at every scale.
- **FSR's sharpening is 0.6 on every platform** (his word on `look\s2-sharp-12s-*.png`; his Mac session's
  sweet spot; 0.2 before): stops of reduction from the sharpest, so the softer.

### The lights, gathered to a few (the owner's)

**His words (2026-12-01)**, having watched the pass that records no plumes: "the framerate still suffered
when the lighting from the fire was all very busy and active on screen"; "if we can merge nearby light
sources in the world (multiple lights cast after a volley of LRMs for example could be combined into
just 1, 2 or 3 light sources) that may help a lot".

- **A staged fight's frame holds 68 to 85 lights (152 at most)**: 40 to 50 of an impact's or a fire's
  200 m, 25 to 30 thrown pieces' fires reaching 15 to 60 m by their width (`debris.rs`), a shot or two
  (`MERCS_LIGHTS_CENSUS=on`, the desktop's and the phone's alike). Session 1's merge at a tenth of the
  reach leaves 31 to 37 groups: the passes' 32, at every lit pixel, all fight long. His recorded flight
  holds 22 (16 after that merge).
- **With Dynamic smoke the lights are the larger of the two** (the staged fight at 100 %, 21.8 to 22.2
  ms): every light off -2.4 to -2.8 (and -1.1 to -1.5 dying down); the world and ground taking none
  -1.8; the blast's shadows nothing; no plumes recorded -2.2; **no plumes and no lights -5.1** (16.7 ms,
  54 fps): they add up.
- **`MERCS_LIGHTS_GROUPS=<most>[,<share>]`** (`light_pick::gathered`, `da258ceb`): while more than
  `most` lights are left, the two nearest of one law within the share (half) of the longer one's reach
  become one, at their middle by strength, their colours summed, reaching half their distance further
  than the longer did. Any reaches: a small fire goes into a large light beside it. (Two earlier rules,
  equal reach and then like reach, stalled above a dozen lights: their stills at 12, 8, 4 and 3 were one
  picture. Check a rule's stills differ before flying it.)

| The staged fight's seconds, the render scale held at 100 % | ms | fps |
| --- | ---: | ---: |
| today (the tenth's merge) | 22.2 | 41.9 |
| gathered to 12 / to 8 | 21.3 | 43.6 |
| **gathered to 4** | **20.8** | **44.7** |
| gathered to 3 | 21.0 | 44.1 |
| every light off | 19.4 | 47.8 |

- **Gathering to 4 takes half of the lights' 2.8 ms; the other half does not follow their number.**
  Dying down, with a handful of fires left, every light off still saves 1.5 ms and gathering 0.2 to
  0.5: having any point light costs the world's shading about 1.3 ms. Nobody has looked at why (the
  lit variant's own path: the fragment's place, the draw's gate read from the draws' buffer, the
  blast's cube's test).
- In his recorded flight gathering to 4 is 0.2 to 0.3 ms (19.27 to 19.06 at 100 %; 14.32 to 14.01 with
  every default).
- **His word on the look, from the phone's screen**: "the gathered 4 lights result ... might actually
  look better, as there are fewer lights overlapping and muddying up the scene overall". Stills:
  `look\s2-lights-120.png`, `-240.png`, `s2-lights-120-ground.png` (2 to 4 % of the pixels over 8 levels
  from today's; consecutive frames change no more than today's do).
- **Enhanced's default: 4 on Android and macOS, 30 on Windows** (his words; "the light number doesn't
  seem to impact the 960 all that heavily"), **and at night a laser's and a PPC's light stays its own**,
  neither gathered nor counted (`bolts::beam`, the scene's authored night). Classic's box lights are
  never gathered.

### What was built

| Lever | What | Phone | Look | Default |
| --- | --- | --- | --- | --- |
| `MERCS_LIGHTS_GROUPS` unset: **4 on Android and macOS, 30 on Windows** | a busy frame's lights gathered to a few (above); beams their own at night | the staged fight 44.7 fps against 41.9 at 100 % | fewer, stronger pools: `look\s2-lights-*.png` | **every platform under Enhanced (his word)** |
| `MERCS_RENDER_SCALE_DYNAMIC` unset: **a floor of 67 %** (`65706b99`, `9df9590f`, `efdb9da3`) | the render scale follows the GPU (above) | his recorded fight 62.7 fps against 47.7; the staged fight 55 against 42 | softer only while the frame is over its budget: `look\s2-scale-*.png` | **Android (his word)** |
| `MERCS_FSR_SHARPNESS` unset: **0.6** (`571c7041`) | FSR's sharpening, stops from the sharpest | | `look\s2-sharp-12s-*.png` | **every platform (his word)** |
| `MERCS_PLUMES_HALF` unset: **Dynamic** (`622189b6`) | half-resolution plumes after the pass while the GPU's frame is over 16.67 ms and 20,000 puffs or more are handed over | the staged fight 41 fps against 36, uncapped and at the cap of 60; one switch each way; his recorded flight stays at full | `look\s2-smoke-*.png`: a little softer, a thin streak through the smoke dashed | **Android (his word)**, as every platform |
| `MERCS_SHADOW_FORMAT=d16` | the shadow map in 16 bits, the casters' bias unchanged | **-0.4 quiet / -0.5 fight** (the map's row 1.18 to 0.70, 2.91 to 2.46) | under 0.05 % of the pixels of a city, a hill and a night scene, `look\s2-shadow16-chase.png` | **Android (his word)** |
| `MERCS_TAIL_LOAD=clear` | the blit, the remap, the fade and the heat's edge clear the target they overwrite | the blit's row 0.38 to 0.31 | the same to the byte | Android |
| `MERCS_PLUMES_HALF_SCALE=3` or `4` (`9f9586b8`) | the low-resolution plumes' target a third or a quarter a side | -4.7 / -5.0 of the staged fight against half's -3.7 | softer smoke: `look\s2-smokescale-120.png` | none (a look for him) |
| `MERCS_STAGE_FIGHT`, `MERCS_PLUMES_HEAVY`, `MERCS_PLUMES_PROBE=none` | the staged window fight; Dynamic's threshold by a lever; no plumes recorded | instruments | | |
| `MERCS_SMAA_PRESET=medium`, `MERCS_DRESSING_MAP_SKIP`, `MERCS_REMADE_CASTER=none` (`7169b83a`) | SMAA's MEDIUM preset; two probes | see *Where to look next* | | none |

**Dynamic's rule needed no new number.** Its 20,000 counts the billboards handed over, 48 a plume
whatever `MERCS_PLUMES_LAYERS` keeps (the shader drops the rest in its vertex stage), so the quarter of
the puffs never moved it. Second by second in the staged fight half saves 1.7 ms at 22 thousand, 0.8 at
18, 0.3 at 14 to 16 and costs 0.4 at 8: it starts to pay where the rule already stood. As a flight runs it
(no timers at full, the submissions' edges alone for Dynamic) the timers cost about a frame a second of 66.

**Tried and taken out** (patches kept in `mali-perf\`):
- **The half plumes laid over the frame by SMAA's last pass** (`s2-tail-form-dropped.patch`): every view
  ends its own pass at its frame boundary, so the anti-aliasing never directly follows the pass that holds
  the plumes; holding them over would need a flush at every reader of the frame, for one full-frame pass
  (0.1 to 0.3 ms).
- **A depth of its own for the half pass** (`s2-half-depth-tested-dropped.patch`: the scene's depth
  reduced into a tile-only attachment, the puffs tested by the device before they are shaded; the same
  frames to the byte): 22.77 ms against 22.59. The half pass's fragments are not what its four depth reads
  cost; its 2.4 ms for a quarter of the pixels is the puffs' own small quads and the pass's fixed 0.7.
- **The world's depth not stored**: nothing.

### The phone's battery is part of the method

This PC's USB port gives the phone 500 mA and a flight draws about 1.4 A: four hours of blocks took it
from 4.2 Ah to 0.5 (9 %). **Below about 20 % it throttles**: runs end with no frame log, the rest run
slow and unlike one another, and a long block's second control drifts up first. The owner's
puff-reduction block was lost to it once and flown again after he charged it (9 to 87 % in about 25
minutes on his charger). `mali-perf\battery.sh` now stands before every block (35 %); a block whose two
controls differ by more than about 0.3 ms is not read. **A queue stopped by its task goes on**: stopping
the chain's task ended its shell and left its children flying on the 9 % phone; check a stopped chain by
its children's command lines.

## The Mali session's findings (session 1, 2026-11-29 night to 11-30)

The sections after this one are sessions 3 to 8's, kept as they were. Their tables are minute means,
and **a minute's mean hides the fight**: the recorded flight is quiet for 7 s and a fight for the rest.
The log's *Mali performance, session 1* holds every block and number; the blocks are in
`<lane-scratch>\mali-perf\census`.

### Read the flight by its seconds

`<lane-scratch>\mali-perf\humps2.py <block>` reads a `city-win` block in the flight's quiet seconds
(1 to 6 s) and its fight seconds (9 to 20 s and 36 to 46 s). **The GPU's frame is the span** (busy plus
the gaps between submissions, the `between` row, which grows with the triangles handed over): the
frame's interval follows it.

| bet1, High, uncapped | quiet: busy / span, ms | fps | fight: busy / span, ms | fps |
| --- | ---: | ---: | ---: | ---: |
| the defaults before this session | 15.9 / 17.6 | 57 | 25.6 / 27.3 | 36.5 |
| the archive's Mechs and cockpit (`MERCS_REMAKE=/none`) | 14.8 / 15.9 | 63 | 17.8 / 19.0 | 53 |
| Android's defaults at `86c98782` (the cockpit's set, the plumes at full) | 13.6 / 15.0 | 65.7 | 21.1 / 22.6 | 43.7 |
| **Android's defaults now** (and the lights' merge at a tenth of their reach) | **13.8 / 15.3** | **64.6** | **20.2 / 21.6** | **45.6** |
| the same at 80% with FSR | 11.8 / 13.3 | 74 | 17.7 / 19.7 | 50 |
| the original world textures (old defaults otherwise) | 13.6 / 15.0 | 70 | 19.9 / 21.5 | 47 |

### What the fight costs (the old defaults, 25.6 ms; each lever alone)

**The owner's word (2026-11-30): "The major performance hits are coming from the smoke and fire effects
on-screen."** In the recorded flight it is their light more than their pixels:

| Lever, fight seconds | busy, ms | change |
| --- | ---: | ---: |
| every point light off (`MERCS_LIGHTS=off`) | 19.98 | **-5.6** |
| `MERCS_LIGHTS_MOST=4` / 8 / 16 | 22.97 / 23.78 / 24.83 | -2.6 / -1.6 / -0.6 |
| the cockpit takes no lights (`MERCS_LIGHTS_SKIP=cockpit`) | 23.50 | -2.1 |
| the world and ground take none (`MERCS_LIGHTS_SKIP=world,ground`) | 23.95 | -1.7 |
| the remade Mechs take none | 25.77 | 0 |
| the blast's shadows off (`MERCS_BLAST_SHADOWS=off`) | 24.92 | -0.7 |
| the plumes' own pixels not drawn (`MERCS_PLUMES_PROBE=collapse`) | 25.10 | -0.5 (2.0 to 2.8 in the worst three seconds) |
| shadows off / the map at 1024 / two cascades | 22.46 / 24.71 / 25.14 | -3.1 / -0.9 / -0.5 |
| the dressing off / the relief ground off | 22.54 / 22.44 | -3.1 / -3.2 |
| render scale 80% / 67% with FSR | 19.93 / 16.54 | -5.7 / -9.1 |
| the original world textures | 19.86 | -5.7 (-2.3 quiet) |

- **The lights**: late in the flight a frame holds 22 lights on average (35 at most), **20 of them the
  200 m lights of impacts and fires**, none a shot's (`MERCS_LIGHTS_CENSUS=on`). In the fight 15 of 16
  reach the cockpit, 11 from within 30 m (`MERCS_COCKPIT_LIGHT_CENSUS=on`). Every pass already walks only
  the lights whose reach meets it; with a 200 m reach that is most of them.
- **`MERCS_COCKPIT_POINT_LIGHTS=0` is not the cockpit's control**: it scales the lights' share and the
  loop still runs. `MERCS_LIGHTS_SKIP=cockpit` is.
- **The remade cockpit** costs 1.1 ms quiet and 5.0 in the fight; the remade Mechs 0.1 and 2.9 (the
  shadow map's row is 1.4 quiet and 3.2 in the fight; 0.9 and 1.0 with the archive's).
- **The cockpit's depth pass is worth 13 ms** (`MERCS_COCKPIT_PREPASS=0`: 35.7 ms a frame against 22.5),
  and drawing it ahead of the world 3.3 (`MERCS_COCKPIT_DEPTH_FIRST=0`). Both are on.
- **malioc on the shaders as built** (`MERCS_WORLD_SHADER_OUT` now also writes `interior.wgsl`,
  `remade.wgsl` and `instanced.wgsl`): the interior's `fs_main` is bound by load and store (LS 81,
  arithmetic 25, texture 7 cycles over every branch; all 256 uniform registers; spill 372 bytes); the
  Mechs' LS 28 / A 28; the dressing's LS 13 / A 12.
- **The triangles**: the fight hands the GPU **1.5 million triangles a frame** and 3 million
  position-shader invocations (Mali's counters; `MERCS_PASS_CENSUS` now counts each label's corners).
  About 950 thousand are shadow casters: the props' 433, the interior's shadow tiles 274 (four tiles of
  69), the remade Mechs' 176, the ground's 72. **But triangles alone do not price a pass**: the props
  out of the shadow map (`MERCS_SHADOW_PROPS=0`) saved 0.08 ms.
- **Tried and dropped**: the ground's depth by the pipeline's bias instead of written by its fragment
  (`MERCS_GROUND_DEPTH=bias`), -0.2 in the fight; the world's depth prepass, nothing (session 3).

### What was built

All on `fleet/android`. The desktop's defaults are what they were; each lever still chooses.

| Lever | What | Phone, quiet / fight, ms | Look against before | Default |
| --- | --- | ---: | --- | --- |
| `MERCS_COCKPIT_LIGHTS=baked` (`e23248fe`) | the interior's own 32 lamps read from a bake in the occlusion atlas's layout (their diffuse sum, and their highlight's light and way for the surface's own finish from the eye); a lamp changed since the bake is walked as its change; the maps drawn again once the same changes have stood 120 frames | -1.3 / -1.9 | thin lines on chamfered edges | Android |
| `MERCS_COCKPIT_COVER_LAMPS=off` (`ce7a3f2c`) | the display covers walk none of the lamps | -0.5 / -0.5 | at night a faint sheen across a display's face is dimmer | Android |
| `MERCS_COCKPIT_LIGHT_MERGE=2` (older) | the cockpit takes its two strongest lights and the rest as one a shadow tile | 0 / -1.2 | a warm patch on the dark cowl a little dimmer | Android |
| `MERCS_COCKPIT_SHADOW_HOLD=2` (`ce7a3f2c`) | a shadow tile kept while its light's way in the cockpit's own axes stays within 2 degrees of the way it was drawn from | -0.4 / -0.6 | 11 pixels over 8 levels in the self-test | Android |
| the four together (`86c98782`) | | **-2.4 / -4.5** | `mali-perf\look\set-*.png` | Android (his word) |
| `MERCS_PLUMES_HALF` unset | Full on Android, and the page's Dynamic read as Full there | | none | Android (his word) |
| `MERCS_LIGHTS_MERGE=<share>` (`e9ca6e50`) | lights of one reach within that share of it of each other taken as one at their middle, before any pass takes them | at 0.05: 0 / -0.2; at 0.1: 0 / -0.9 | `mali-perf\look\lightsmerge2-120.png`: a frame of more than 32 lights no longer drops any, so the staged fight is lit differently | 0.1 on Android (his word) |
| `MERCS_PLUMES_HALF_FORM=after` | the half-resolution plumes drawn once the world's pass has run to its end, the pass never broken | see *The smoke* | the canopy's faint tint no longer lies over the plumes | the form on Android; half itself is not a default |

### The smoke

- **In the recorded flight** the plumes' own pixels are 0.5 ms through the fight and 2.0 to 2.8 in its
  worst three seconds, with session 6's defaults (a quarter of the puffs, the filtered noise).
- **In the staged heavy fight** (the `fight` self-test: low clocks, so shares rather than milliseconds)
  they are 4.8 ms of 29.9, the lights 4.1. Its plume census: **about 45 million fragments a frame, 13
  screens; single trail puffs 26 to 29 million** (7,500 puffs drawn after the quarter kept), a fire's
  smoke 7 to 9, explosions 4 to 7.
- **Fewer cards buy little there**: `MERCS_PLUMES_LAYERS=0.15,1.5,0.6` -0.6 ms, the near fade at 0.4
  nothing. The lever is the pixels.
- **The half path as it was loses on Mali**: forced, 52.6 fps quiet and 35.2 in the fight against 56.7
  and 36.4 at full. It ends the world's pass and begins it again, a whole frame and its depth stored and
  loaded back. Dynamic stayed at full in the recorded flight.
- **The half path drawn after the pass** (`MERCS_PLUMES_HALF_FORM=after`, `5575dd78`, the form on
  Android): forced with the new defaults, the recorded flight runs 64.0 fps quiet and 44.1 in the fight
  (full 65 to 66 and 44; the split form 62.3 and 42.9), so nothing beats full there. **In the staged heavy
  fight it saves 2.8 ms of 25** (22.2 against 24.8 and 25.2; the plumes' passes 2.7). Half is not a
  default: Android draws at full unless `MERCS_PLUMES_HALF` or the page's Half asks. Whether Dynamic with
  this form becomes Android's default is his to choose from stills (`mali-perf\look\smoke-half-120.png`:
  full, half split, half after); its rule's 20,000 puffs was set before the quarter of the puffs was.

## Where a frame's GPU time went before session 1 (minute means)

`city-win`: the owner's recorded bet1scn1 relief flight replayed 60 s in the real window, every frame
logged, High, Android's defaults. GPU busy is the GPU's own timers. The frame is GPU-bound throughout: the
CPU's extra time in the remade rows is waiting (`acquire`).

| bet1, High, capped at 60 | fps | GPU busy, ms | world pass, ms | what it adds |
| --- | ---: | ---: | ---: | --- |
| archive Mechs and cockpit, original world textures (session 6, the five defaults) | 60.0 | 10.9 | 7.2 | |
| + remade Mechs and the remade cockpit (session 7) | 50.3 | 17.2 | 11.9 | +6.3 |
| + the remade world textures as ASTC (session 8, D1) | 41.8 | 21.7 | 16.0 | +4.5 |
| (the same, the world textures uncompressed) | 39.8 | 23.1 | 17.3 | (+5.9) |
| Medium (80% render scale) with all of the remade data | 55.4 | 15.1 | | |

**16.7 ms is 60 frames a second.** High with the full remade world needs about 5 ms of GPU back to hold
60; Medium needs about 1.5.

### 1. The remade cockpit and Mechs: +6.3 ms (session 7)

- **What is drawn**: the player's Catapult cockpit (69,096 triangles, **32 point lights inside**, 592 display
  covers' corners), drawn inside the world's pass; the remade Catapult and Commando outside.
- **Where it goes**: the world pass +4.7 ms, the shadow map +1.4, the interior's shadows +0.9, the dash's
  canvas and levels +0.4.
- **The CPU**: gather +5.9 and cockpit +2.5, mostly waiting on the GPU.
- **Not yet split**: how much is the cockpit's triangles, its lights, its shadows, or the Mechs. This is the
  largest single block and nobody has taken it apart on Mali yet.

### 2. The remade world textures: +4.5 ms (session 8)

The remade materials (`hardware/world.wgsl`'s `with_material`, `world_materials.rs`) sample albedo,
normal, ORM and emission (16x anisotropic, now 4x on Android), and on a slope up to nine more. They light
per fragment: point lights with a shadow test, street lamps, a highlight, the window glass, ice sheen, and
sRGB decode and encode. The archive's faces are mostly flat-lit. ASTC (D1) took **1.4 ms** of bandwidth.
What remains, every row bet1 at High, uncapped, one pass:

| Lever (instrument) | GPU busy, ms | change |
| --- | ---: | ---: |
| remade world, ASTC, 16x (the control; repeats 21.37 to 21.81) | 21.5 | |
| all maps at 1024 / 512 (`MERCS_TEXTURES_SIZE`) | 21.49 / 20.96 | -0.2 / -0.8 |
| material anisotropy 4x / 1x (`MERCS_MATERIAL_ANISOTROPY`) | 20.95 / 20.47 | -0.5 / -1.0 |
| point lights' loop off (`MERCS_WORLD_PROBE=2`) | 21.00 | -0.8 |
| lamps, highlight, sRGB, bump, normal and ORM samples (4, 8, 128, 512, 32768), each | 21.4 to 22.7 | 0 to -0.4 |
| **every lighting part off** (`MERCS_WORLD_PROBE=33422`) | **19.57** | **-2.2** |
| the albedo alone (`MERCS_WORLD_PROBE=8192`) | 19.66 | -2.1 |
| window glass off (`MERCS_WINDOWS=off`) / emission off (`MERCS_EMISSION=off`) | 21.85 / 21.72 | 0 |
| ground detail off (`MERCS_TERRAIN_VARIETY=off`, `MERCS_SLOPE_MATERIALS=off`) | 20.82 | -1.0 |
| the original world textures (`MERCS_TEXTURES=original`) | 17.56 | -4.3 |

So about 2.2 ms is the remade lighting and shading, spread over parts of 0.3 to 0.8 ms. About 2 ms stays
even with the albedo alone: the remade path itself (its sampling, and its build of the shader). About 1 ms
is the relief ground's remade material (its variety and slope layers).

**Mali's counters** (Perfetto through Android's `gpu_counter_producer`, per frame, the ASTC remade world
against the originals):
- main-phase (fragment) cycles **+32%**;
- external reads **x1.8**, external writes **x2.1**;
- the texture unit about **10%** busy, arithmetic **26 to 28%**, the execution core **about 90%**.

The fragments wait on memory; neither unit is the limit. **The doubled external writes are unexplained**:
the world pass has no second render target.

**The register spill is real but cheap.** The material build of the world fragment shader (`FACES=1`; malioc
on the WGSL as the client builds it) uses all 64 work registers at **50% occupancy**. It spills **1,030
bytes** a thread and is load/store bound (LS 208, A 52, T 12 cycles, summed over every branch). Builds
specialised by the material's flags spill 256 (a facade) to 558 (a remade sheet). Even the image build
without a material spills 332. But a build with a third of the spill (`MERCS_WORLD_PROBE=256`, 324 bytes)
saved only **0.3 ms** on the phone. **16-bit maths**: the shader uses none. Session 5 found 16-bit maths
bought the smoke nothing (18.72 vs 18.69 ms), and the arithmetic unit is not the limit here, so it is not
expected to pay. Untried here.

**Not the draws.** The remade world adds none (1,120 draws a frame either way; `MERCS_PASS_CENSUS`).

### 3. The rest of the frame at High (session 6, the archive's data, before the remade data)

GPU busy 11.23 ms at High, uncapped, each lever alone:

| Lever | change, ms |
| --- | ---: |
| the dressing off (plants and props, `MERCS_DRESSING=off`) | **-3.4** |
| render scale 67%, linear | -3.1 |
| shadows off (`MERCS_SHADOWS=off`) | -2.1 |
| render scale 67%, FSR | -1.9 |
| the relief ground off (its drawing and casting) | -1.9 |
| SMAA off | -1.0 |
| the foliage to 100 m (High's 150) | -1.0 |

These have not been measured again with the remade data drawn. The dressing and the relief ground have
remade materials of their own (D4, not begun, would put the dressing's maps in ASTC).

**The smoke** (sessions 4 and 5): a smoke frame cost 5.1 ms of shading. Android's defaults took most of it
back (`MERCS_PLUMES_NOISE=filtered`, `MERCS_PLUMES_WRAP`, a quarter of the layers): High holds 60 in the
smoke at a cap of 60. The heavy fight self-test is 25.1 ms at High. In that measurement it is a self-test
on low clocks, not a window figure.

**The CPU** (session 6): about 1,064 draws a frame. Recording passes is 24% of the main thread, and Mali's
driver copies on every draw. Batching is designed in PHONE_DRAW_CALLS.md and was set aside by the owner.
The frame is GPU-bound, so CPU work only shows in a DWARF profile's share of the main thread.

### 4. The shell rooms (session 8)

- **The rooms are bound by their pixels.** The starport at 2772x1272 ran 40 fps; at 0.67 it ran 70.
- **Their maps are now ASTC** (D3): 0.7 GB less graphics memory and the SoC about 11 C cooler, at the same
  frame rate.
- **Android's defaults now** (`5a80beb3`, `032aafd6`): at most 30 frames a second in the shell, the room
  at 0.67, FSR's one pass to the frame. The starport's SoC is 52 C, against 82 to 93 uncapped.
- **Open**: the frames land 4 to 7 of the 165 Hz panel's refreshes apart. Telling Android the rate
  (`ANativeWindow_setFrameRate`) is the android lane's next item, not this work's.

## Android's defaults today

| Default (Android only; the desktop unchanged) | Since |
| --- | --- |
| a fresh install at High, frame cap 60 (`graphics_settings::DEFAULT_FRAME_CAP`) | session 6 |
| the five levers: `MERCS_FOLIAGE_QUADS`, `MERCS_FOLIAGE_LIST=lean`, `MERCS_PLUMES_NOISE=filtered`, `MERCS_PLUMES_WRAP`, `MERCS_PLUMES_LAYERS` the quarter | session 6 |
| the pipeline cache (`MERCS_PIPELINE_CACHE`), FSR one pass (`MERCS_FSR_FORM=one`) | sessions 5 and 6 |
| the world's materials as ASTC from `files/bundled/texture-cache-astc`; the traced maps at 1024, uncompressed | session 8 (D1) |
| the world materials' sampler at 4x anisotropy (`MERCS_MATERIAL_ANISOTROPY`) | session 8 |
| the rooms' maps as ASTC; the shell at 30 fps, the rooms at 0.67 with FSR | session 8 (D3) |
| the cockpit's lamps baked (`MERCS_COCKPIT_LIGHTS`), its display covers without them (`MERCS_COCKPIT_COVER_LAMPS`), its lights merged at 2 (`MERCS_COCKPIT_LIGHT_MERGE`), its shadow tiles held to 2 degrees (`MERCS_COCKPIT_SHADOW_HOLD`) | Mali session 1 (`86c98782`, his word on the stills) |
| the half path's form after the pass (`MERCS_PLUMES_HALF_FORM`) | Mali session 1 |
| lights of one reach within a tenth of it of each other taken as one (`MERCS_LIGHTS_MERGE`) | Mali session 1 (his word, 2026-11-30 03:20; flown, "keep it") |
| the particles' resolution Dynamic, as every platform's (`MERCS_PLUMES_HALF`; Full from session 1 until then) | Mali session 2 (`622189b6`, his word on the stills, 2026-11-30 20:10) |
| the shadow map in 16 bits (`MERCS_SHADOW_FORMAT`) | Mali session 2 (his word on the stills, 2026-11-30 21:25) |
| the tails clear the target they overwrite (`MERCS_TAIL_LOAD`) | Mali session 2 (the same pixels) |
| the render scale follows the GPU, down to a floor of 67 % (`MERCS_RENDER_SCALE_DYNAMIC`; `off` for none) | Mali session 2 (`efdb9da3`, his word on the stills, 2026-11-30 23:35) |
| (every platform) FSR's sharpening 0.6 stops (`MERCS_FSR_SHARPNESS`; 0.2 before) | Mali session 2 (`571c7041`, his word, the same hour) |
| a busy frame's lights gathered to 4 (macOS too; 30 on Windows), a laser's and a PPC's left their own at night (`MERCS_LIGHTS_GROUPS`; `off` for none) | Mali session 2 (his word from the phone's screen, 2026-12-01 02:00) |
| the Display tab's *Dynamic scale* row: the render scale's floor, 67 % on Android, OFF elsewhere | Mali session 3 (`1f02580a`, his wording) |
| the props drawn into the blast's cube within 30 m of the blast (`MERCS_BLAST_CUBE_PROPS`; `full` the whole reach) | Mali session 3 (`9dd9263c`, his word, 2026-12-02 01:25) |
| a solid prop's whole copies cast with no fragment stage (`MERCS_CASTER_DEPTH_ONLY`; the same depth) | Mali session 3 (`d1f9842c`) |
| the middle shadow cascade held in turn with the last (`MERCS_SHADOW_HOLD_MIDDLE`) | Mali session 3 (`ac7f4322`, his word, 2026-12-02 03:00) |

**The page's render scale stays 100% at High on Android** (his word on the phone's stills,
`mali-perf\look\scale-12s-far.png` and `scale-12s-cockpit.png`, 2026-11-30, early): it is the ceiling of
the render scale that follows the GPU, which that evening became the default (the row above).

**The owner's phone has its own settings file with `frame_cap: 0`**: his client is uncapped until he picks
60 on the Display tab.

## Where to look next (after Mali session 3)

With every default his recorded flight is 12.7 to 13.1 ms quiet (68 to 70 fps) and **13.4 to 13.5 in the
fight (64 to 65.5 fps uncapped)**, the render scale resting at 70 % and stepping back to 80 % at 45.6 s;
the staged heavy fight 15.5 ms (57 fps). Held at 100 % his fight is 18.3 ms (49.9 fps).

**First, what the owner has not flown**: the render scale that follows the GPU (and its *Dynamic scale*
row), the lights gathered to 4 (at night too), Dynamic smoke (all three from session 2; he passed the
16-bit map and the sharpening), and this session's three: the cube's props within 30 m, the depth-only
casters (exact), the middle cascade held (a moving caster's shadow 48 to 153 m away trails a frame).
**Merged and checked**: `fleet/android` went into `main` on his word (2026-12-02, `aaa83695`, with the
Crab and his Mac push), and the full archive run there passed whole (the CPU half 602/0, the workspace
tests 5365/0, 11 replays, the soak, the GPU half 291/0, the server 136/0).

**Flown after the merge (2026-12-02 early, `client-32`, the merged state)**:
- **A heavy remade scene on the phone, sig2scn1** (the census's new `sig2-win` case: `standard_run.rs`'s
  script recorded on the desktop against the flight package's roots the phone holds, 93 remade blocks,
  1,594,671 faces, 70 s): **39.5 ms of GPU quiet and 33.5 under fire at 100 % (25 to 30 fps)**; the
  original's world 14.5 / 13.8; structures only (no remade sheets) 18.6 / 17.4; the sheet horizon on
  32.5 / 28.7. **The remade terrain sheets cost about 21 ms here** (4 to 5 on the M2): geometry (the
  world pass 31 ms at 100 %, about the same at 67 %), so the render scale cannot carry it: as a flight
  runs (`MERCS_GPU_TIMERS=off`) it steps to 67 % by 8 s and the frame is still 29.6 ms quiet, 25.7 under
  fire. **The owner plans another pass on sig2's geometry and a better geometry LoD system** (2026-12-02):
  measure it with `sig2-win` before and after.
- **`MERCS_LATE_ACQUIRE=on` (the Mac's): nothing on the phone** (at the cap of 60, 59.0 / 58.8 fps against
  59.1 / 59.1; with session 3's defaults the cap already holds 59.1).
- **The foliage's reach at 100 % or 75 %** (High's 150 %): his bet1 fight -0.45 ms at 100 % render scale,
  no fps with the scale following the GPU; far less than the M2's 3 ms. His look call.

**From the Mac's sessions (on `main` from the merge; project notes), the M2 being a
tiler too**, before the list below:
- **`MERCS_LATE_ACQUIRE=on`** (`cae5f4cd`, macOS's default only): the window's image asked for at the
  present rather than the frame's start, so the CPU's frame overlaps the last frame's wait for its
  refresh; on the M2 a held 60 where it was 40. **The phone shows the same shape: 58.7 fps at the cap of
  60 against 62 to 65 uncapped.** One block at the cap, no pixel changed. First.
- **The remade terrain sheets' geometry**, 3 to 6 ms on the M2's heavy scenes (sig2, lut4, iva5),
  vertices not pixels (100-byte unshared vertices). **Every phone measurement is bet1, which has no
  remade sheets**: census a heavy remade scene on the phone (the Mac's `tools/perf/mac/drive/tour.sh`
  method, the standard run recorded and replayed), then the Mac's proposals: a compact vertex (no
  picture change), `MERCS_SHEET_HORIZON=on`.
- **The foliage's reach at High (150 %)**: about 7 ms on the M2's wol1, 3.1 to 3.6 saved at 100 %; never
  measured alone on the phone (the dressing whole is 3.1 of bet1's fight). His look call.
- **The performance overlay** (`c1d6ac5d`) shows the size the frame is drawn at: the Dynamic scale's steps
  in his own flight.

The fight's listed items came apart in tenths (session 3's table). What is left, the largest first:

1. **The remade world's materials** (4.8 ms of the fight at 100 %, in parts of 0.4 to 1.3: session 2's
   table): the normal and ORM samples (0.9) as one map (a rebake of the ASTC set and a shader form). It is
   per pixel, so the render scale already takes a share of it; still the largest block nobody has built.
2. **The shadow map** (the one cost the render scale does not shrink): the far casters are still about
   0.6 ms of the city's frame (cut-out cards, their discard needed); untried: drawing them only into the
   texels the receivers can see (cascade 1's part outside the view's frustum), or their cards' alpha as
   a coarser cut. The blast's cube's Mechs (0.15) and tiles the view cannot see lit.
3. **The ground's point lights** (0.6 ms of the staged fight's 1.3 for its lights): `terrain_ground.wgsl`'s
   walk (`ground_point_lights`), each marked light with a cube test; a tighter form like the world's
   `GLOW_TIGHT`.
4. **The debris's pieces** (their meshes): 0.25 to 0.5 ms in the staged fight, inside its spread; read
   them with repeats (three controls) before building anything.
5. **The render scale's step back up** (his to judge in flight): with this session's defaults it steps to
   80 % at 45.6 s of his flight; a margin nearer the budget (`FIT_MARGIN` 0.85) would step up sooner and
   risk stepping straight back.

## Where to look next (after Mali session 2), the fight first

With the session's defaults his recorded flight is 13.2 ms quiet (68 fps) and **14.0 to 14.1 in the
fight (60 to 63 fps uncapped, 58.7 at the cap of 60)**, the render scale resting at 70 % there; the
staged heavy fight 15.9 ms (55 fps), reaching 67 %. Held at 100 % the fight is still 19 ms and the staged
one 21 to 22: every millisecond found below lets the scale rest higher.

**First, what the owner has not flown.** Everything this session made a default he approved from stills,
the phone's screen during a block, and numbers: ask how they flew (the render scale following the GPU:
its steps, and whether it comes back up after a fight, which no flight here has shown; the gathered
lights, at night too, where a laser's and a PPC's light stay their own; Dynamic smoke; the sharpening
at 0.6). **And the gathered lights and the sharpening changed the desktop's and the Mac's look**: the
archive suites are owed before this branch reaches `main` (ask before the full ones).

1. **The lights' other half: about 1.3 ms for having any point light at all.** Gathering took what
   follows their number; with a handful left, every light off still saves 1.5 ms. Start with the
   world's lit variant against its unlit one in the offline compiler (`mali-perf\malioc.sh`), then
   `MERCS_LIGHTS_MOST=1` on the phone: the fragment's place, the draw's gate read from the draws' buffer
   at every fragment, the blast's cube's test. The world and ground taking no lights is -1.8 of the
   staged fight.
2. **The dressing's maps (the plan's D4, which has his word)**: 55 materials, **249 MiB uncompressed**
   on the phone (the grassland's 2048 foliage atlas 64, the city props 76, the tiers 32, the roofs 29),
   where the world's 85 MiB in ASTC saved 1.4 ms. **Not flown: its block was held back for the lights**
   (`mali-perf\block-s2I-dressing.sh`: `MERCS_DRESSING_MAP_SKIP=1`, a quarter of the bytes as ASTC 4x4
   would be, says whether their memory costs a frame; it also re-measures the display covers). If it
   does, D4 as D3 was built: `.astcz` twins beside the shipped packages' PNGs keyed by the source's
   SHA-256 (`compression::read_loose`), a fourth kind for the cut-out chains (`cutout_chain`), the bake
   an ignored test beside `room_astc_bake`; the plant library is generated on the device and may differ
   from the PC's in the last bit (`mercs-dressing/src/rng.rs`), so push the PC's cache folder with its
   twins. The agent's map of it is in the log (2026-11-30 20:50).
3. **The smoke at a third** (`MERCS_PLUMES_HALF_SCALE=3`): 1.1 ms more than half in the staged fight at
   100 %. Measure it with the render scale following the GPU (the plumes' target is a share of a scene
   already at 70 %) and show him `look\s2-smokescale-120.png` before any default. Smaller wins there:
   only the kept puffs handed over (the dropped three quarters still run the vertex stage: at most
   0.45 ms, the same picture), the trails at twice a puff's width (0.9 ms, a look).
4. **Enhanced's debris beyond its smoke**: `MERCS_DEBRIS=cards` is 7.4 ms of the staged fight at full
   and still 2.5 dying down; 1.4 of it is neither smoke nor (now) most of the lights: the pieces, the
   wrecks' fires. Not taken apart.
5. **The blast's cube**: 0.74 ms of the fight's shadow map in his recorded flight for 450 thousand
   triangles over six tiles every frame (its shadows off measured nothing in the staged fight, 0.5 in
   his flight). Untried: its tiles drawn every other frame, or only those the view can see lit.
6. **The remade world's materials**: 4.8 ms in parts of 0.4 to 1.3 (the table above). The normal and
   ORM samples (0.9) could be one map (a rebake of the ASTC set and a shader form); the albedo's
   anisotropy (0.7) is his look choice of session 8.
7. **A row on the Display tab** for the render scale that follows the GPU (its floor, or off): it is a
   default with only a lever today.

**Measured and set aside this session**: SMAA's MEDIUM preset (0.26 ms of its row for a look change,
`look\s2-smaa-6s.png`); the remade Mechs' casters (0.1 to 0.2 ms) and the props' (0.2); the tail's
passes (a whole frame loaded or stored is 0.1 ms); a cheaper smoke shader or baked sprites (1.5 ms at
most at full, 0.15 at half); fewer, larger puffs at the same cover (nothing).

### The list after session 1 (kept; its items 2 to 7 were measured in session 2)

With session 1's defaults the fight was 20.2 ms of GPU busy (span 21.6, 45.6 fps).

1. **Render scale with FSR** is the one lever that gets near it: at 80% the fight is 17.7 ms (50 fps) and
   the quiet seconds 11.8 (74); at 67% (measured before the cockpit's set) the fight was 16.5. **He has
   seen the phone's stills and keeps 100% for now** (2026-11-30); it is his to pick on the Display tab.
2. **The lights on the ground and the world** (1.7 ms in the fight before the merge; up to 35 lights,
   most of them 200 m lights of impacts and fires, standing more than 10 m apart).
   - `MERCS_LIGHTS_MERGE` is Android's default at 0.1 (-0.9 ms in the fight; 0.05 only -0.2). **He has
     not flown it**: its stills differ a good deal in the staged fight, partly because a frame of more
     than 32 lights no longer drops any (`mali-perf\look\lightsmerge2-120.png`). Ask how it flew.
   - Untried: the fires' and impacts' light on the ground from a small top-down map drawn each frame
     (their sum and the way it comes from, as the cockpit's bake holds its lamps'), the blast's own light
     still walked for its shadows; `MERCS_LIGHTS_MOST=16` (-0.6) as a row of the quality levels, his call.
3. **The remade world's materials in the city's view**: 5.7 ms in the fight against the original
   textures (2.3 quiet). Session 8 found no part of the shader over 1 ms in the minute's mean; nobody has
   read it by the fight's seconds, where its point lights and the blast's cube are walked.
4. **The shadow map in the fight**: its row is 1.2 ms quiet and 3.0 in the fight (0.9 and 1.0 with the
   archive's Mechs). The blast's shadows are 0.7 of it; the props' casters cost nothing; what the remade
   Mechs' and wrecks' casters (176 thousand triangles a frame, 20 thousand a Mech a cascade) cost there
   has no control yet: give `MERCS_REMADE_CASTER` a `none` to measure it, then think of the far
   cascades (a Mech is 15 texels across in the third).
5. **The smoke's pixels in a heavy fight** (45 million fragments a frame in the staged one). **His word
   (2026-11-30): the next session recalibrates Dynamic for Android with the after form**, measures it in
   a heavy window flight (the recorded one is too light: record or stage one that presents frames), and
   brings him stills and numbers before any default. Its rule's 20,000 puffs predates the quarter of the
   puffs; the after form costs 0.5 ms with little smoke and saved 2.8 of 25 in the staged fight. Also: a
   cap on the trail puffs alive at once; never the split form on a tiler.
6. **The cockpit's display covers** still walk the mission's lights (the canopy alone was 1.2 ms quiet
   and 1.9 in the fight cheaper than canopy and covers, before the set; the set took part of it back).
   A cover's highlight is a lobe a degree wide: a test of the mirrored ray against each light's way
   before its GGX would leave most of the walk out.
7. **The tail's passes**: SMAA is 1.5 ms (three full-frame passes); the HUD, the instruments and the blit
   to the window are three more of their own (0.9 ms); the world's pass stores a depth nothing reads
   unless the plumes run at half. The agent's census of the frame's passes is in the log (00:14).
8. **Geometry**: 1.5 million triangles a frame in the fight; the interior's shadow tiles still 170
   thousand with the hold; the foliage 139 thousand on the phone. Triangles alone priced nothing where
   it was tested (the props' casters), so measure a diet before building one.

### The list before session 1 (kept; its first item is done)

1. **The remade cockpit (6.3 ms with the Mechs, the largest block).** Take it apart first:
   - its 32 lights against fewer: the cockpit's own light loop, `interior.rs`, `interior.wgsl`;
   - its shadows (the interior's 0.9 ms, and its share of the shadow map's 1.4);
   - its triangles in the world pass;
   - what is behind the glass. A remade cockpit fills a large part of the screen every frame.

   Candidates: lights clustered or limited per fragment; the static lighting baked into the interior;
   cheaper interior shadows; a depth or stencil test that keeps the world from being shaded behind the
   cockpit's opaque parts (check the depth-first and prepass levers, `MERCS_COCKPIT_DEPTH_FIRST` and
   `MERCS_COCKPIT_PREPASS`).
2. **The remade world materials' shading (about 4.3 ms).** No single lever is large.
   - Candidates for Mali: shade less per pixel past some distance (a far material that drops the normal,
     ORM, highlight and point lights where they cannot be seen; the fog takes much there already);
     fewer textures a fragment (normal and ORM packed in one map); the point lights tiled or clustered in
     place of a loop over 32; specialised pipelines per material kind (0.3 ms on its own, but it may free
     registers for the rest).
   - **Explain the doubled external writes first.** Arm Performance Studio is at
     `D:\Programs\Arm Performance Studio 2026.6`; its Streamline or Frame Advisor may need more than the
     shell offers without root, so check before planning on it. The cause may be a large win the levers
     cannot see.
3. **Render scale with FSR on Android at High.** Already -1.9 ms at 67% in session 6, before the remade
   data, and FSR is one pass now. With the remade shading the saving should be larger, since it is paid
   per pixel. Measure 80% and 67% with FSR against the look at 1:1.
4. **The dressing (-3.4 ms off; D4 not begun)**: its maps in ASTC (D4), then its own cost on Mali.
5. **Shadows (-2.1 ms)**, **the relief ground (-1.9)**, **SMAA (-1.0)**: each measured with the remade
   data, and a cheaper Mali form where one exists (FSR or TAA in place of SMAA; cascades or resolution for
   the shadow map).
6. **The CPU**: only once the GPU is under its budget. The batching design is in PHONE_DRAW_CALLS.md.

## How to measure

**Since 2026-12-23**, for the terrain as it is now:

- **The developer app only** (`com.openmercs.client`, `tools/android/build-apk.ps1`). A packaged app ignores
  `env.txt`, so no lever and no frame log reaches it. It installs beside a player's own.
- **The cases `bet1-r146-win`, `sig2-r146-win` and `lut4-r146-win`** of `census_phone.py` replay the standard run
  recorded under ruleset 146. `city-win` and `sig2-win` pin older ground.
- **Check that a recording names the remade sheets** (`remade_sheets` in its header) before timing remade terrain:
  a sheet is drawn only where the flight collides with it, and a recording made without the packages draws the
  original's terrain without saying so. The run's log says how many (`9 remade sheets` on sig2scn1).
- **`python -I tools/perf/flight_report.py <run folder>...`** reads a run's frame log: the rate, the slowest frames
  and each hitch with what it was spent on.
- **Give the first run `MERCS_TEXTURES_WAIT=1` and leave it out**: a new install builds textures from the
  player's files, which slowed the first city flight to 56 frames a second against 67.
- **Which core the main thread flies on decides its CPU time**, and the phone's frame governor decides that once a
  flight: it sets the thread's `uclamp.max` (`/proc/<pid>/task/<tid>/sched`) to 1024, or to about 440 to 490, and the
  scheduler then never gives it the fastest core: 12 ms of work a frame on sig2scn1 for 9. `core_trials.py` flies many
  short flights and prints the ceiling, the core and the rate. `MERCS_ANDROID_HINT` changes the ceiling once the
  flight's own loop reports to it: a target of 16.7 ms lowers it, 8 ms raises it.
- **On macOS time whole frames** (`MERCS_SELFTEST_PROFILE_GPU=off`): with the GPU's rows on, the M2 stopped
  answering and the client left with exit 3.

The scripts named below under `mali-perf` and `s8` are no longer kept.

- **Read every block by the flight's seconds first** (Mali session 1):
  `python -I <lane-scratch>\mali-perf\humps2.py <block>` (quiet 1 to 6 s, fight 9 to 20 s and 36 to
  46 s; busy, span and fps in each). `mali-perf\block.py <block>` gives the minute's means by pass with the
  SoC's temperature and the current. Blocks are run by `mali-perf\census.sh <tag> "<variants>"` (into
  `mali-perf\census`), `mali-perf\counters.sh` with Mali's counters beside them (the trace holds 600 s:
  four runs), and each `mali-perf\block-<letter>.sh` is a block as it was run.
- **The phone's battery first** (Mali session 2): `mali-perf\battery.sh` (its level and charge; it stops a
  block under 35 %). A flight draws about 1.4 A and this PC's port gives 500 mA: about four hours of blocks
  to a full battery, and under about 20 % the runs are worthless. A block whose two controls differ by
  more than about 0.3 ms is not read.
- **The staged heavy fight in the window** (Mali session 2): add `MERCS_STAGE_FIGHT=8,3` to a `city-win`
  variant; read it with `mali-perf\humps3.py --fight 9-27 [--by 3] <block>` (its dying down `--fight
  27-45`). `mali-perf\cols.py <block> <col,col>` gives any frame-log columns in the quiet and fight
  seconds (the shadow map's layers under `MERCS_SHADOW_TIMERS=layers`, `post`, `hud`, `window`);
  `mali-perf\trace_puffs.py <run> [seconds]` reads Dynamic's trace (`MERCS_PLUMES_DYNAMIC_TRACE=1`; with
  `MERCS_PLUMES_HALF=dynamic` and `MERCS_PLUMES_BUDGET_MS=1000` it stays at full and counts the puffs);
  `mali-perf\look-run.sh <tag> "<variant>"` flies one run with the screen captured every few seconds;
  `mali-perf\counters2.sh` records Mali's counters from a chosen list (`PBTXT=`).
- **The look**: `mali-perf\desk-selftest.sh <tag> <name>[:K=V;K=V] ...` (the bet1 cockpit self-test's
  stills; `SCENE=bet2scn1` for a night) and `mali-perf\desk-fight.sh <tag> 60,120,180,240 <name>[:...]`
  (the staged heavy fight, the Timber Wolf's cockpit); `still_diff.py` for the counts and
  `mali-perf\sheet.py <out> <x> <y> <w> <h> [--across] <label>=<png> ...` for 1:1 sheets.
- **An APK**: `mali-perf\build-apk.sh <n>` sends the worktree's changed files to the Android build PC, builds, and
  brings back `mali-perf\apk\client-<n>.apk` (under two minutes warm).
- **The gates**: `mali-perf\gates.sh <tag>` (fmt, clippy on the client, the client's whole suite). Edit
  nothing while it runs: it tests what is on disk when it compiles.
- **The census runner**: `tools/perf/census-phone/census_phone.py`, for example
  `python -I census_phone.py run --cases city-win --variants "a:K=V;K=V|b:K=V" --repeats 1 --tag <tag>`,
  then `python -I census_phone.py wtable <block>`.
  - A `label:K=V` variant is High and uncapped unless it names a level or a cap.
  - With a `:` in the list, separate the variants with `|`.
  - `MERCS_TEXTURES_WAIT=1` keeps texture making out of the timed minute.
- **Reading a block**:
  - `<lane-scratch>\android\s7\pass_means.py <run> <run> ...`: a frame log's means side by side (GPU
    busy, the world pass, the shadow map and the rest).
  - `tools/perf/census-phone/humps.py`: a block read in its smoke and quiet seconds.
  - Single pass unless a result is close. Runs warm in order (the later one is a little slower), so a gap
    under about 0.5 ms wants a second pass in reverse order.
- **Mali's counters**: `tools/perf/census-phone/counters-run.sh <tag> <runner args>`. For a block with
  several runs read it with `<lane-scratch>\android\s8\ctr_runs.py <block>`; `counters_read.py` expects
  one run a trace.
- **malioc on the world shader as the client builds it**:
  1. a desktop self-test with `MERCS_WORLD_SHADER_OUT=<dir>` writes `world-<n>.wgsl` and logs its overrides;
  2. `s8\fix_overrides.py` fixes the overrides as constants (`s8\specialise.py` fixes a material's flags);
  3. the ignored test `shader_dump` with `MERCS_SHADER_EXTRA=<a.wgsl;b.wgsl>` writes SPIR-V;
  4. `malioc -c "Mali G1" --fragment --spirv <file>`.
- **The shader's parts**: `MERCS_WORLD_PROBE=<bits>` (`hardware/world.wgsl` names each bit) leaves out a part
  of the Enhanced shading, an instrument for its cost.
- **The rooms**: `s8\room_run.sh` and `room_sample.sh` (SurfaceFlinger's presented frames, the thermal HAL's
  current block, `dumpsys meminfo`).
- **Building**: on the Android build PC (`ssh <android-build-pc>`, `tools/android/build-apk.ps1`; the README's *Building the
  client*), with the changed files sent by tar.
- **The look**: stills from the phone's self-test (`--keep-stills`, the `city` case,
  `MERCS_SELFTEST_STILLS_AT`), cropped at 1:1 where they differ most. Compare in RGB; the image viewer
  posterizes (memory *render-and-image-traps*).

## Rules for this work

- **Visual changes are allowed where the net gain is worth the trade**, shown to the owner as 1:1 stills
  before they become a default. One that looks better than today may go to every platform, on his word.
  Otherwise **the desktop must not change behaviour**: a Mali form is Android's default behind a lever.
- **Work to Mali's strengths, not by dialling the look back.** Tile memory, bandwidth, ASTC, FSR and
  half-rate shading are the tools; "turn it off" is a last resort and his to choose.
- **Measure in the window, with his cooler on**, temperatures and current beside each run. The off-screen
  self-test's GPU figures mislead (low clocks).
- **One lever at a time against its control**, and its look against the control's.

## Traps already met

- **A minute's mean is mostly the fight.** The recorded flight is quiet for 7 s; a lever's minute delta
  does not say which of the two it moved (Mali session 1 ranked by it for an hour, until the owner said
  where the hits were).
- **GPU busy leaves out the `between` row**, which grows with the triangles: the frame's interval follows
  the span.
- **A lever that scales a term is not that term's control**: `MERCS_COCKPIT_POINT_LIGHTS=0` leaves the
  loop running.
- **A frame with more lights than the 32 the passes take drops some** (`light_pick`), so a change that
  hands the passes fewer lights (`MERCS_LIGHTS_MERGE`) also draws light the control lost: its stills
  differ from the control's by more than the change itself.
- **A census window run under `MERCS_GPU_TIMERS=parts` keeps Dynamic plumes at full**; a flight's own
  timers are `MERCS_GPU_TIMERS=off` (then the frame log holds no GPU figures, only intervals).
- **The staged fight (`fight`) is a self-test**: low clocks. Read its variants as shares.
- **The plume census (`MERCS_PLUMES_CENSUS=on`) takes 95 ms a frame** on the phone: never timed.
- The self-test runs at clocks a flight never sees: a lighter level gets a slower GPU.
- Mali times whole render passes; marks inside a pass fall on its edges. Only the total GPU busy is
  trusted, and a pass's parts are found by turning each off.
- A `label:K=V` census variant once ran without the dressing (fixed: High unless named). Check each run's
  log for the levers it read (memory *a-misnamed-variable-runs-the-default*).
- The thermal dump's cached temperatures are stale; read its *Current temperatures from HAL* block.
- `SurfaceFlinger --list` prints `RequestedLayerState{<name>#<n> ...}`, and each launch numbers a new layer.
- A shader error draws nothing: validate WGSL with naga in a CPU test (memory *a-shader-error-draws-nothing*).
- The prepass, the foliage's quads and the lean list are already in; check each lever's default before
  measuring "a new idea" that exists.
- **The staged fight's controls can sit 0.5 to 1.3 ms apart** (Mali session 3: blocks B, C, F), through
  every second of the fight, with the pipeline cache warm; a part worth half a millisecond needs a block
  run twice in reverse order with a control in the middle (block B2: three controls 0.31 apart).
- **The staged fight and the desktop's cost run stand at the mission's start, in the grass**: their blast's
  cube holds no props. Measure the props' shadows in his recorded flight, and stand the cost run where his
  flight is (`MERCS_DEBRIS_REVIEW_STAND`; the staged fight's line prints the place).
- **Phone captures (`look-run.sh`) are no 1:1**: each lands at another moment of the replay. Exact stills
  come from the desktop's cost run; `look-run.sh` waits up to 300 s for the launch (the census rests up to
  150 s first).
- **A stopped gates task leaves its cargo running** (as a stopped chain leaves its runs): end it by its
  process tree, and edit nothing while gates run (they test what is on disk when they compile).
- **The census's per-pass timers starve the dynamic render scale at long frames**: on sig2 at 25 fps
  (`MERCS_GPU_TIMERS=parts`, four query sets) 54 of 77 timed frames a 5 s were lost and the scale first
  stepped at 44 s; as a flight runs (`MERCS_GPU_TIMERS=off`, the submissions' edges) it stepped at 5.9 s.
  Read the scale's steps from a run with the flight's timers.
- **A shadow layer's cost by second** (`MERCS_SHADOW_TIMERS=layers`, the frame log's `shadow_layer_*`),
  not by the fight's mean: the growth was the city's props, which the fight's seconds happened to hold.

## The pause three seconds into a city flight (2026-12-23)

A frame of 85 to 115 ms, 2.9 to 3.0 s into every `bet1scn1` flight and none of `sig2scn1`'s. The process's memory read
ten times a second shows 255 to 290 MB of the driver's mapped memory given back in one step there. It is the staging
of the city's props (248 MiB of maps and their meshes), staged whole and held to the load's end; the driver keeps
freed memory about three seconds and then unmaps all of it at once, and a frame that wants memory waits.

The props' uploads are now settled every 32 MiB (`instanced.rs`, `STAGED_LOT`), as the world's own already were. Six
flights in turn: the step and the pause in all three without it (worst frame 85, 90 and 100 ms), in none of three with
it (40, 45 and 49 ms), about 100 MB less memory at the peak.

**Tried and left out:** Android's game label (`android:appCategory="game"`), eight 70 s flights of `sig2scn1` at the 60
cap, each started cool: 55.8 frames a second without it, 55.6 with, the same heat. Short flights one after another
said otherwise in both directions: their share of late frames follows the phone's heat, not the build. And the shadow
map recorded on a second thread: encoding it is 0.20 to 0.28 ms of a frame's 8 to 11.

## The processor hint, on by default (2026-12-23)

`MERCS_ANDROID_HINT` unset is 8 ms on Android (`cpu_hint::DEFAULT_TARGET`), on the owner's word; `off` for none. Flights
of 70 s at the 60 cap, High, each started from the same temperature, the order turned. The share of frames over 20 ms:

| | Without | With 8 ms |
| --- | --- | --- |
| `sig2scn1`, four each | 14.1, 14.0, 16.2, 13.5 % | 8.0, 10.1, 12.6, 10.2 % |
| `bet1scn1`, two each | 8.0, 9.0 % | 7.1, 6.6 % |
| The staged fight, two each | 16.1, 12.3 % | 11.1, 10.5 % |

The mean rate hardly moves under a cap (`sig2scn1` 58.2 to 58.9): judge by the late frames. The processor's temperature
is the same to a degree. One phone (Dimensity 9500); on a second one, short uncapped flights had shown no gain. A target
of 16.67 ms is worse than none: the governor takes the slack for leave to slow down.
