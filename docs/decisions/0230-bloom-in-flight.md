# ADR 0230: Bloom in flight, behind a lever (Enhanced)

- Status: **Accepted** (2026-12-05, the owner's checklist 3: "Bloom on by default, but have it as
  a graphics menu toggle option"; see the last amendment). Proposed 2026-12-04 (lane `bloom`,
  branch `fleet/bloom` from `36b3e7c1`); amended 2026-12-05 by lanes `bloom-2` (the effects'
  glow, the luma threshold, `MERCS_BLOOM=auto`) and `bloom-3` (the quarter-size glow, the fires
  in). **On by default in a game played, as `auto`**, behind the Options row *Bloom*.
  Enhanced flights on the desktop only; Classic's look, the eight-bit look and a headset's eyes
  never ask. No `RULE`, nothing in the simulation changes.
- The plan: design notes, section 4, item 1, and the owner's answer
  under it ("a mild orange glow to the metal sections of a mech when it's overheating (along with
  a heat shimmer) that could also benefit from a mild bloom effect").

## Context

Bloom existed only in the shell's rooms (`hardware/shell_post.rs`): an HDR room (`Rgba16Float`),
a quarter-size bright pass and blur, and a display LUT. In flight there was none.

**What the flight frame renders into.** Two `Rgba8Unorm` frame textures (`FRAME_FORMAT`),
ping-ponged, holding display values (nothing above 1), and one `Depth32Float` depth. The world,
the remade Mechs and the effects draw first; the cockpit pass (its interior, its torso, the
cockpit's faces) draws after them in the depth range's near slice (`COCKPIT_DEPTH_RANGE`, 0.01),
its glass tested and not written; then the palette read-back, the fade and the heat vignette;
then `Device::finish_scene`: SMAA, then the render scale's scale-up; then the panes, the HUD and
the menus at the frame's size. A headset's frame returns after `finish_scene`.

## Decision

**Where.** In `finish_scene` after SMAA and before the scale-up (`hardware/bloom.rs`,
`bloom.wgsl`): at the scene's size (a share of the frame's under a render scale), before the
HUD, the reticle and the panes, which are never bloomed. The flight path is not made HDR.

**What it thresholds on.** The frame is LDR, so the bright pass weighs a texel by how far its
brightest channel stands over the threshold toward 1, squared (a soft knee). It cannot tell a
white wall in the sun from a muzzle flash, and a flash cannot be brighter than white; a high
threshold (0.8 by default) keeps the day's sky and pale walls mostly out. What is lost: the
"hotter than white" of a flash or a bolt. The emissive feed is the way back for what must glow.

**The passes**, one submission, four GPU timer rows (`bloom: bright pass`, `bloom: quarter's
blur`, `bloom: eighth's blur`, `bloom: composite`): the bright pass into a quarter of the scene
(four bilinear taps a texel, the four-by-four block under it), a nine-texel blur across and down
there (the shell's weights), the same into an eighth, and the composite over the scene at its
size: the two levels' mean times the strength, laid on by a **screen blend**
(`1 - (1 - scene)(1 - glow)`), which never passes white and keeps the frame's alpha. The levels
are `Rgba16Float`.

**The cockpit** is told from the world by depth, as the thermal glass does: a pixel nearer than
`COCKPIT_DEPTH_RANGE` is the cockpit's and gives no light by default; the glow still spreads over
the cockpit's frame round the window, as glare does. `MERCS_BLOOM_COCKPIT=on` lets the cockpit's
lamps, displays and glow cards give light too. No pass is split for it.

**The emissive feed** (the glow lane's place): `Hardware::feed_bloom_emissive(Some(view))` hands
the bloom a texture of the scene's shape holding linear light (a Mech's eyes, its metal near
critical heat, its lights, drawn there with the scene's depth), which the bright pass adds to
what it finds, unthresholded (`bloom.wgsl`'s `bright`, `terms.w`). Unfed, a texel of black is
bound and never read.

**Levers** (beside their reader, `hardware/bloom.rs`):
- `MERCS_BLOOM=<strength>`: `0`, `off` or unset is none (the default); `0.5`, `1`, `2` the
  stills' values; held to 8.
- `MERCS_BLOOM_THRESHOLD=<0..1>`: 0.8 by default.
- `MERCS_BLOOM_COCKPIT=on|off`: off by default.

**Off is today's frame.** Unasked, nothing is made or drawn and no other shader changes: the
device test `bloom_lights_only_what_passes_and_unasked_is_the_scene` reads an unasked frame back
to the byte, and an asked one under its threshold too.

## What it measures

**The GTX 960** (the R2, 1920x1080, render scale 100 %, the census's self-tests under
`MERCS_SELFTEST_PROFILE_GPU=on`, 20 s, two repeats in reversed order, `a8913b1d`; results
`<lane-scratch>\bloom\r2\20261204-223453-bloom-a`), ms a frame, `MERCS_BLOOM=1` (the cost
does not depend on the strength):

| case | bright pass | quarter's blur | eighth's blur | composite | bloom in all |
| --- | --- | --- | --- | --- | --- |
| city (bet1scn1, day) | 0.146 | 0.039 | 0.020 | 0.096 | 0.30 |
| city-night (bet2scn1) | 0.144 | 0.037 | 0.019 | 0.066 | 0.27 |
| fight (the staged heavy fight) | 0.138 | 0.038 | 0.019 | 0.091 | 0.29 |

With the lever unset the four rows are 0, and no other row moved by more than 0.05 ms between
the two but the hold-off gap; the frame spans moved by -0.17, +0.25 and -0.22 ms, inside the
runs' spread on these CPU-bound frames. The bright pass is the most of it: it reads the whole
scene (four bilinear taps and four depth loads a quarter texel); the composite writes the whole
scene once.

**Stills** (this PC, 1920x1080, the release client's self-test in the launcher's own
environment, the Catapult firing its medium lasers with two explosions staged ahead, at
`MERCS_BLOOM` unset, 0.5, 1, 2, and 1 with the cockpit on): `<lane-scratch>\bloom\stills\s1\`,
contact sheet `sheet-s1-whole.png` first, then 1:1 crops `sheet-s1-crop-laser.png` and
`sheet-s1-crop-lights.png`. The runs are deterministic, and bloom only ever raises a pixel (the
control less the bloomed frame is 0 everywhere). The lasers' beams carry a halo at 1 and 2, by
day and by night; the HUD's reticle, lines and text are sharp at every strength. By day the
brightest sand and the white walls lift (the day cockpit frame's mean by about 2 levels of 255
at 1); the blue sky does not. A lit window at night is one or two pixels, which the quarter's
average thins: the city's windows barely glow. The stills have no street lamp in view.

## Amendment: the effects glow, and the strength by the mission's light (bloom-2, 2026-12-05)

The owner on the first set and the orchestrator's sweep at 4 and 8: "a bit mild, we might need to
punch it up"; by day the sunlit sand bloomed with the beams; and of the strength, "2 during day
time, 8 at night time (similar to how eyes react to brighter objects when they've adjusted to
darkness, it makes sense that the scale would skew accordingly)". Branch `fleet/bloom-2`.

**The effects feed the glow** (`MERCS_BLOOM_EFFECTS=<gain>|off`, 0.5 by default: at the
night's 8 a gain of 0.25 already gave a medium laser's beam a halo like the orchestrator's sweep at
8, 0.5 a hand-wide glow round a white core and a street lamp's lens a halo, and 1 turned the beam
into a white bar and filled the view white round a Mech killed 30 m ahead; crops in
`<lane-scratch>\bloom\b2\stills\gain\`). Of the two ways
the brief named, a second colour target on the effects' passes would have changed their
pipelines (and their shaders' outputs) with the lever off, and every effect shares the world's
pass with the world; so the effects are **drawn again**: a frame that blooms marks runs of its
pass's commands (`Device::glow_effects`, `EffectGlow::Also` drawn into the frame and the glow,
`Only` into the glow alone; a new trait method, a no-op elsewhere), and at the end of the pass
that recorded them `bloom::encode_glow` replays just those draws, in their own pipelines, into a
target of the scene's size and the frame's format (`Rgba8Unorm`, so the same pipelines draw
there), with the scene's depth attached as the pass left it: the cockpit's depth (drawn first),
the world's and every later face's, so a wall or the cockpit's frame hides a beam as it does in
the frame, and the cockpit's glass (tested, not written) does not. What glows (`bloom::glows`):
the plumes that give light (a laser's beam and burn, a PPC's or a Gauss slug's bolt, a PPC's
ball, arcs and sear, a flamer's blob, a missile's exhaust flame, sparks from a Gauss strike or an
autocannon's muzzle, explosions, a nuke, fires), recorded a second time for the glow alone; and
the lamps' and the masts' beacons' halos and lenses and sol1's and sol4's beams and beacons
(`Also`). Smoke, dust, blast marks, shockwaves and water give none; the smoke inside an
explosion's or a fire's own plume darkens its glow as it darkens the frame. The bright pass reads
the feed at its four taps, never behind the cockpit's frame, times the gain, unthresholded. Its
cost is its own GPU row, `bloom: effects' glow`.

**The scene's own threshold** is now on the texel's **luma** (`MERCS_BLOOM_THRESHOLD`, 0.9):
on the first lane's brightest channel the sunlit orange sand (mean 0.98, 0.87, 0.64) passed any
threshold under 0.98; its luma is about 0.88. Over the day's chase frame 5.5 % of texels stood
over 0.9 on the brightest channel, 0.4 % on luma. A red beam's luma is 0.37: the effects reach
the glow through the feed, not the threshold.

**The strength by the mission's light** (`MERCS_BLOOM=auto`; `on` and `adaptive` say the same).
The light term is the mission's authored light on level ground (`bloom::light_of`): its ambient
and each of its two lights' colour times `|y|` of its direction (a point light as 1), as
`SceneLight::ground` weighs them without its hold at 1, as luma. The darkness is the stops it
stands under 1.0 (`DAY_LIGHT`) over the two stops down to 0.25 (`NIGHT_LIGHT`), held to 0..1,
and the strength moves from `MERCS_BLOOM_DAY` (2) to `MERCS_BLOOM_NIGHT` (8) with it. The
authored light, never a lightning flash's and never the frame's: deterministic, no auto-exposure.
Over the 79 records of `SKYGND.PAR` that author lights (`<lane-scratch>\bloom\b2\scripts\light_census.py`):

| scenes | light | darkness | strength |
| --- | --- | --- | --- |
| bet1 (day), and every other day record | 0.90 to 1.25 and more | 0 to 0.07 | 2 to 2.4 |
| lut3, lut4, lut6 (a red dusk, fog 40,5,0) | 0.62 | 0.35 | 4.1 |
| bet2 (night), bet4, tra3 | 0.22 | 1 | 8 |
| mcc2, sol3, gra2, gra5, out3 (night) | 0.15 to 0.24 | 1 | 8 |

A mission without authored lights (the bas, fal, kin, avo and fre maps) is a day's. A dark
valley on a day map is not darker by this term: the term is the mission's, not the view's.
`MERCS_BLOOM=<strength>` still forces one strength for comparisons; the threshold and the feed
are the same under both. Each flight says its term once (`bloom: <scene>: the mission's light
...`).

**Stills** (this PC, 1920x1080, the release client in the launcher's environment; set b in
`<lane-scratch>\bloom\b2\stills\b\`, contact sheet `sheet-b-whole.png` first, then the 1:1
crops `sheet-b-crop-night-lamps-laser.png`, `sheet-b-crop-day-laser.png`,
`sheet-b-crop-night-kill.png`). Day bet1scn1 and night bet2scn1: the Catapult firing its medium
lasers (at night stood 77 m short of a street lamp, the city's lamps in view), a Mech killed 30
m ahead (the debris review) at 0.25 s and 1 s, a PPC fired at a Mech at 0.1 s. Columns: off; the
first lane's build at `MERCS_BLOOM=2` (what the owner saw); `MERCS_BLOOM=auto`; auto with the
feed off. By day auto leaves the sand, the walls and the sky as the control (the first lane's 2
lifted the sand), and the beams, the PPC's flash and the fireballs glow mildly (2 x 0.5). By
night (8) the beam carries a wide green glow round its core, the street lamps' and the windows'
lenses throw halos, and a Mech killed 30 m ahead whites out the middle of the view at 0.25 s; with
the feed off the night's lamps and beam barely glow (a red or green beam's luma never passes the
threshold), which is what the feed adds.

**What glows, by its cost.** Redrawn whole, the burning fires (their flames with their smoke
columns) and the explosions' lingering smoke made the feed the most of the staged fight's cost on
the 960; so the burning fires stay out unless `MERCS_BLOOM_FIRES=on` (their flames still reach the
glow through the scene's threshold where bright enough), and an explosion gives the glow for its
first 3 s (`EXPLOSION_GLOW_SECONDS`: its flash and fireball; its tick is its seed), its smoke
afterwards none.

**The GTX 960** (the R2, 1920x1080, render scale 100 %, census960 self-tests and the staged heavy
fight under `MERCS_SELFTEST_PROFILE_GPU=on`, 20 s, two repeats in reversed order; results in
`<lane-scratch>\bloom\b2\r2\`), ms a frame, `MERCS_BLOOM=auto` against unset:

| case | build | effects' glow | bright pass | quarter's blur | eighth's blur | composite | bloom in all |
| --- | --- | --- | --- | --- | --- | --- | --- |
| city, day (bet1scn1) | `dc6be692` (b2c) | 0.020 | 0.157 | 0.037 | 0.018 | 0.068 | 0.30 |
| city-night (bet2scn1) | `dc6be692` (b2c) | 0.044 | 0.160 | 0.037 | 0.018 | 0.067 | 0.33 |
| the staged fight (bet1scn1) | `dc6be692` (b2c) | **3.635** | 0.173 | 0.039 | 0.020 | 0.099 | 3.97 |
| the staged fight, fires and whole explosions | `ed7e71ad` (b2a) | 7.350 | 0.185 | 0.040 | 0.021 | 0.109 | 7.71 |
| the staged fight, whole explosions | `d7a001f9` (b2b) | 4.959 | 0.181 | 0.040 | 0.021 | 0.104 | 5.33 |

With the feed off (`MERCS_BLOOM_EFFECTS=off`, b2a) the glow row is 0 and the rest is the first
lane's (city 0.28, city-night 0.28, fight 0.26). Unset, every bloom row is 0. The fight is the
960's worst case (the plumes alone 14.2 ms of its 46.6 ms): there the redrawn explosions,
missile flames and hits still cost 3.6 ms. The way down from there, not taken: draw the glow-only
plumes at half resolution through the plumes' own half pass (`plumes_dynamic`), or a lower gain
lever that skips them under a GPU budget.

**Off is still today's frame**: with `MERCS_BLOOM` unset no mark is made, nothing is drawn again,
and the shaders the frame draws with are unchanged (only `bloom.wgsl` changed, naga-validated by
`the_bloom_shader_validates`). The release client's stills with the lever unset are byte-equal to
the first lane's build (`a8913b1d`) in all eight frames compared (day and night, cockpit, chase and
two stills); one night run differed from both in a 90x32 corner, run to run.

**Set b was rendered** with the fires in the glow and explosions whole (`ed7e71ad`), except its
`MERCS_BLOOM=auto` column (`d7a001f9`, fires out); the 3 s explosion window (`dc6be692`) changes
nothing in its frames, all within 1 s of a blast.

## Amendment: the effects' glow at a quarter size, and the fires in it (bloom-3, 2026-12-05)

The owner, flight checklist 2: "`MERCS_BLOOM='auto'; MERCS_BLOOM_FIRES='on'` is excellent. If we
enable it, bloom fires should be enabled by default too", and "a cost of 4 ms in a heavy fight on
the GTX 960 is substantial ... Can we cheapen it?". Branch `fleet/bloom-3`.

**The split first** (the R2, bloom-2's build `dc6be692`, the staged fight, fires on, two repeats in
reversed order; `<lane-scratch>\bloom\b3\r2\20261205-041459-bloom-s1`): the glow row was 6.02
ms (3.63 with the fires out, so the fires 2.39). With `MERCS_PLUMES_PROBE` (which shapes both the
frame's plumes and their redraw): the vertex stage alone (`collapse`) 0.05 ms, every pixel covered
but unshaded (`flat`) 1.06, shaded without the noise's hashes (`quiet`) 4.18; without the
projectiles' volleys (`MERCS_DEBRIS_REVIEW_COST_FIRE=0`) 2.77. So the redraw was its pixels, not
its draws (about 1 ms of coverage and blending and 5 ms of shading), and the depth attachment and
the passes' setup were nothing to speak of (the city's whole row 0.02 ms). By kind (this PC,
`MERCS_PLUMES_CENSUS=on`, the fight with bloom against without: `b3\scripts\census_split.py`), the
glow's 11.3 billion fragments over the run were 40 % a burning fire's smoke column, 37 % an
explosion's smoke, 8.5 % explosions' fire, 7.3 % missiles' exhaust, 4.3 % fires' flames, 2 % hits
and 1 % streaks: three quarters of the redraw is smoke, which gives the glow little.

**The glow at a quarter of the scene's size** (`MERCS_BLOOM_EFFECTS_SIZE=quarter`, the default;
`full` keeps bloom-2's scene-size glow for comparing). The glow's target is now the bright pass's
own size (a sixteenth of the pixels), in the frame's format so the effects' own pipelines draw
there unchanged, with a depth of its own: at each pass's end that feeds it, `bloom.wgsl`'s
`farthest` writes the farthest of the scene's depths under each texel (its four-by-four block, the
blocks spread over the whole scene where its size is no multiple of four), so an effect is hidden
only where all the block stands before it: a near wall or the cockpit's frame still hides a beam,
and an edge lets a glow through rather than cutting it. The replayed viewports and scissors are
scaled to the glow (a scissor widened to every texel it touches). The bright pass reads the glow
as before, through its linear sampler at the scene's coordinates. The plumes' shader is untouched.
The farthest depth's sixteen texels are read by four `textureGather`s through an unfiltered sampler
(binding 5): on the 960 sixteen loads one at a time cost 0.24 ms a frame by themselves (city by
day, the glow row 0.279 against bloom-2's 0.032; four loads 0.098, one 0.056, none 0.038; the
fight 0.808, 0.637, 0.581, 0.578; scratch build `b3s`, `b3\r2\20261205-051330-bloom-t2`). A pass
whose marks hold no draw and no plumes draws no glow.

**The fires in the glow wherever the bloom is** (`MERCS_BLOOM_FIRES` on unless `off` or `0`).

**The look** (stills, this PC, 1920x1080; `<lane-scratch>\bloom\b3\stills\d\sheet-d-whole.png`
first, then the 1:1 crops `sheet-d-crop-night-beam.png`, `sheet-d-crop-night-lamps.png`,
`sheet-d-crop-night-kill.png`; set c in `b3\stills\c\` holds the `full` column too). Day bet1scn1
and night bet2scn1, as bloom-2's: lasers from the cockpit (by night by a street lamp), a Mech
killed 30 m ahead at 0.25, 1 and 6 s (its wreck burning), a PPC at 0.1 s. Columns: off;
bloom-2's build (`1c660066`) at auto with `MERCS_BLOOM_FIRES=on` (what the owner approved); this
lane's auto (quarter, fires in); auto with the fires out. `full` is bloom-2's frame to the byte
outside the dash's run-to-run band. The quarter's frames differ from full's by a mean of 0.00 to
0.44 levels a channel, where the bloom itself adds 0.1 (a day's beam) to 26 levels (a night kill):
the beam's glow, the lamps' halos, the fireballs and the burning wreck look the same at 1:1.

**The GTX 960** (the R2, 1920x1080, census960, 20 s, two repeats in reversed order; bloom-2's
build `dc6be692` (b2c) against this lane's `c872ba25` (b3c), one invocation;
`b3\r2\20261205-053351-bloom-t3`), ms a frame, each run's glow row in brackets:

| case | build and levers | effects' glow (each run) | bright pass | quarter's blur | eighth's blur | composite | bloom in all |
| --- | --- | --- | --- | --- | --- | --- | --- |
| city (day) | bloom-2, auto (fires out, its default) | 0.021 (0.021/0.020) | 0.157 | 0.037 | 0.018 | 0.068 | **0.30** |
| city (day) | bloom-2, auto, fires on | 0.032 (0.032/0.032) | 0.158 | 0.037 | 0.018 | 0.069 | **0.31** |
| city (day) | bloom-3, auto, `EFFECTS_SIZE=full` | 0.032 (0.032/0.032) | 0.158 | 0.037 | 0.018 | 0.069 | **0.31** |
| city (day) | **bloom-3, auto** (quarter, fires in) | 0.075 (0.075/0.075) | 0.158 | 0.037 | 0.018 | 0.069 | **0.36** |
| city (day) | bloom-3, auto, fires off | 0.021 (0.021/0.020) | 0.155 | 0.037 | 0.018 | 0.068 | **0.30** |
| city-night | bloom-2, auto (fires out, its default) | 0.043 (0.044/0.043) | 0.159 | 0.037 | 0.018 | 0.067 | **0.33** |
| city-night | bloom-2, auto, fires on | 0.057 (0.057/0.057) | 0.160 | 0.037 | 0.018 | 0.067 | **0.34** |
| city-night | bloom-3, auto, `EFFECTS_SIZE=full` | 0.058 (0.057/0.058) | 0.160 | 0.037 | 0.018 | 0.067 | **0.34** |
| city-night | **bloom-3, auto** (quarter, fires in) | 0.074 (0.074/0.075) | 0.157 | 0.038 | 0.019 | 0.067 | **0.36** |
| city-night | bloom-3, auto, fires off | 0.054 (0.055/0.054) | 0.156 | 0.038 | 0.018 | 0.067 | **0.33** |
| the staged fight | bloom-2, auto (fires out, its default) | 3.639 (3.636/3.641) | 0.173 | 0.040 | 0.020 | 0.100 | **3.97** |
| the staged fight | bloom-2, auto, fires on | 6.022 (6.016/6.029) | 0.181 | 0.040 | 0.021 | 0.105 | **6.37** |
| the staged fight | bloom-3, auto, `EFFECTS_SIZE=full` | 6.029 (6.028/6.030) | 0.181 | 0.040 | 0.021 | 0.105 | **6.38** |
| the staged fight | **bloom-3, auto** (quarter, fires in) | 0.607 (0.608/0.607) | 0.149 | 0.040 | 0.021 | 0.104 | **0.92** |
| the staged fight | bloom-3, auto, fires off | 0.414 (0.414/0.414) | 0.147 | 0.040 | 0.020 | 0.099 | **0.72** |

Unset, every bloom row is 0 in all three cases. **The staged fight with the fires in: 0.92 ms, from
6.37** (bloom-2's 3.97 with them out). The first build with sixteen loads (`c1a008a0`, t1) gave
1.12 there and 0.56 in the city. In ordinary flight the quarter's farthest depth is a fixed cost
of about 0.04 ms where anything glows, more than the few pixels it saves: the city by day 0.36
against bloom-2's 0.31 with the fires (0.30 without), by night 0.36 against 0.34 (0.33). A frame
with nothing to glow draws no glow pass at all (by day with the fires out, 0.021 as bloom-2's).
Choosing the scene's size for light frames would win those 0.04 back at the cost of a rule that
guesses a frame's glowing area from its counts; not done.

**Off is still today's frame**: unset, no mark is made and no bloom shader is built; the release
client's frames with the lever unset equal bloom-2's build (`1c660066`) in all 22 frames of the six
shots compared, apart from the dash's band in three debris frames, each equal in one of this lane's
two off runs and not the other (run to run).

## Not done

- No default; Android has none either (the lever works there). The phone is not timed (the first
  lane's nor bloom-2's: another lane holds it); the command for it is in each lane's report.
- VR untouched: a headset's eyes never ask.
- No HDR flight path. The remade Mechs' own emissive parts (eyes, heat glow, lights) are not fed
  yet: `Hardware::feed_bloom_emissive` stays for them, and a draw bracketed `EffectGlow::Also`
  is the other way in.
- (emissive) The eyes and the heat glow reach the glow by the `Also` bracket: ADR 0233.
- (bloom-2) A dark valley on a day map is not darker to the strength (the term is the mission's).
- (bloom-3) The smoke inside a fire's or an explosion's plume is still drawn into the glow (three
  quarters of its fragments): leaving it out would need a glow-only form of the plumes' shader, a
  hot shader on the 960 (memory `shader-shape-moves-the-960`). The phone is not timed.

## Amendment: on by default, the Options row *Bloom* (2026-12-05, the owner's checklist 3)

The owner flew bloom-3 (`p25-3-75cf3e4e`, `MERCS_BLOOM=auto` with the fires in) and answered:
"Bloom on by default, but have it as a graphics menu toggle option."

- **`graphics.json`'s `bloom`** (`graphics_settings::Graphics::bloom`): on by default, and a file
  from before the row takes it on. The Options page's Graphics tab, DISPLAY, *Bloom*: OFF / ON,
  from the next flight, greyed under Classic's look.
- **`MERCS_BLOOM` over it**, `off` included (`bloom::word_of`): set, the lever's word; unset, the
  row's ON is `auto` (2 by day, 8 by night, the fires in, the quarter-size glow).
- **A run under no settings** (a self-test, a review, a probe: `graphics_settings::played` is
  `None`) draws none unless its lever asks, so every pinned frame and archive test is unchanged.
- **Settled per flight** (`bloom::settle`, from `build_mission`): the row changed in flight
  applies from the next one, since the remade Mechs' glow pipeline is made as they are uploaded.
- **Not measured**: the phone with bloom on (a game played on Android now has it on). Classic,
  the eight-bit look and a headset's eyes still never ask.
- (checklist 4, 2026-12-05) The owner on the phone: "For Bloom and heat glow as the default on the
  phone, that's fine, but we will want to time them there as well." On by default on Android too;
  **the phone's timing is owed** (bloom auto, the fires in, the heat glow and shimmer, on the
  device's frame log).
