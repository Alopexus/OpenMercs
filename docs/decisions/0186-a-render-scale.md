# ADR 0186: A render scale, the scene at a share of the window's size

- Status: **Built**, 2026-11-10, item 2 of the next ten,
  step 2. Drawing only: no `RULE` version, nothing the simulation reads, no
  wire change. The hardware renderer, and not under Classic's look (the
  owner, 2026-11-10: "Render scale won't be required for Classic I think.
  The classic world is very cheap to render."). The default is 100
  percent, which draws what the client drew before, to the byte. Unflown.
- Related: [the quality proposal](../QUALITY_PRESETS_PROPOSAL.md) (*Outside
  the levels*: "the world drawn smaller and scaled up; the HUD and menus at
  full size"), [ADR 0145](0145-the-plume-pass-is-its-pixels.md) (the
  particles' resolution, the same idea for one pass),
  [ADR 0153](0153-a-field-of-view-setting.md) (the newest Graphics row
  before this one, the model for the setting and its row).

## Context

The GTX 960 is bound by the pixels it shades. When the proposal was
written it took 31 ms of GPU at 1920x1080 against 16 at 1280x720, and its
largest lever by far was to shade fewer. The window's resolution does that
and blurs everything with it, the HUD's text and the menus included. The
proposal asked for a render scale instead, a slider beside the quality
levels and outside them, and the owner chose to build it first
(2026-11-10).

## Decision

**What is scaled.** A flight's scene is drawn at a share of the window's
width and of its height, 50 to 100 percent, and scaled up to the window
through a linear sampler. The scene is the world, its effects, the remade
Mechs, the cockpit and its displays, and the fade, the flash and the
vignette over them. What is read as text or line is drawn after the
scale-up at the window's own size: the HUD of either preset, its view
panes, the mission menu and any shell screen over the flight.

**What is not.** A flight under Classic's look
(`hardware::image_look::classic_images`, the flight's resolved
presentation), whose city frame is 1.2 ms of GPU on the 960 at the whole;
a headset's eyes (the runtime sets their size), the
full-screen map (lines on a fill), the shell's rooms (they have
`MERCS_SHELL_RENDER_SCALE`, `shell_world::render_scale`), the title, and
the software renderer.

**The device** (`hardware/scene_scale.rs`). The device draws into two frame
textures and a depth attachment at its `width` and `height`. A flight's
frame, once begun and once the ORDNANCE page's picture is captured, asks
for a share (`Hardware::open_scaled_scene`). A second, smaller set then
takes the place of the frame's own, so every pass of the scene records and
draws as it always has and `Hardware::size` answers the scene's size.
`Device::finish_scene`, called by the frame's tail after the vignette,
brings the frame's own set back, scales the scene up into it with one
full-screen pass that also clears the frame's depth, and answers the
frame's size, which the panes and the HUD then draw at. A frame that never
reaches its tail is finished by `present`. A resize or a frame begun over
an unfinished one puts the scene away undrawn.

**At 100 percent nothing is swapped and no pass is added.** The frame is
the one the device drew before the scale existed. The self-tests and the
archive suites run there: a self-test never reads `graphics.json`, and
only the lever below moves it.

**The setting.** `graphics_settings::Graphics::render_scale`, whole
percent in `graphics.json`, `RENDER_SCALE_DEFAULT` 100,
`RENDER_SCALE_RANGE` (50, 100). A file from before the row takes 100.
`render_scale()` reads the lever `MERCS_RENDER_SCALE` (a number, a
trailing `%` allowed) where it is set, else the page's, and holds either
inside the range. It is read every frame, so a change applies at once.

**The row.** "Render scale" on the Graphics page under Display, after the
resolution, on the menu's slider with the default's mark and its DEFAULT
key. Its figure is the share and the size that makes of the present
window, "67% (1286 x 724)", and "100% (off)" for the whole.

**The marks the HUD places** (the reticle, the lead, the target's box)
come from the scene's projection as shares of the frame, so they land on
the same pixels at any share. The scene's size is each side's share
rounded, so its shape can differ from the window's by under a pixel in
either direction.

## Consequences

- The cockpit's dash displays are part of the scene, so their text softens
  with it. Under the Quiet cockpit the instruments are on the HUD and stay
  sharp.
- With the linear filter the dash's small text is hard to read at 50
  percent. FSR, below, is the answer to that.
- The device holds a second set of two frame textures and a depth
  attachment at the scene's size while a flight asks for a share: at 67
  percent of 1920x1080, about 11 MiB.
- The mission menu's Options have no row for it yet. Until they do, the
  share is set from the title's or the Bridge's Options, or by the lever.
  The owner expects the pause menu to need an overhaul to hold the new
  settings (2026-11-10), so the row waits for that.

## FSR as the scale-up's filter (built 2026-11-10)

The owner (2026-11-10): "Perhaps FSR support would be a good idea for
systems that need to run the game at a reduced render scale to regain some
of that visual detail inexpensively", then "Lets build FSR 1 (we'll label
it in the settings simply as "FSR")".

**What it is.** AMD's FidelityFX Super Resolution 1.0: EASU, an
edge-adaptive scale-up that reads twelve of the scene's texels a pixel and
turns its kernel along the edge it finds, then RCAS, a sharpening that
stops short of clipping. Both work from the scene's colour alone.

**The port** (`hardware/fsr.wgsl`). `FsrEasuF` and `FsrRcasF` from AMD's
`ffx_fsr1.h` (v1.20210629) in WGSL, their arithmetic kept line for line,
with `ffx_a.h`'s two low-precision approximations bit for bit; the
constants `FsrEasuCon` and `FsrRcasCon` make are `scene_scale::fsr_constants`.
MIT: AMD's notice is at the shader's head, the licence is
`third_party/fidelityfx-fsr/LICENSE.txt` with a provenance note beside it,
and `tools/package-client.ps1` copies it into a package's `licences/`.
None of AMD's files are in the repository. Three departures, listed at the
shader's head: RCAS's two limiters name the side that cannot clip where
the header leaves a division by zero to the target's `max`; RCAS's last
reciprocal is exact, so a flat colour comes through unchanged; no denoise
term and no alpha pass-through.

**The passes.** Where the linear filter is one pass, FSR is two in one
submission: EASU from the scene's frame into the frame's second texture,
RCAS from that into its first, which clears the frame's depth as the
linear pass does. No texture is added.

**The setting.** `Graphics::upscaling`, `linear` or `fsr`, **FSR by
default** (the owner, 2026-11-10, from the stills: "Yes"; a file from
before the row takes FSR, and so does a self-test run under
`MERCS_RENDER_SCALE` alone); the lever `MERCS_UPSCALING`
over it; the row "Upscaling (below 100% render scale)", LINEAR or FSR,
under the render scale. At once. Nothing at 100 percent, where no scene is
scaled: `MERCS_UPSCALING=fsr` at 100 percent is identical in RGB to the
flight build `4d1788ae` on all 16 stills.

**The sharpening** is AMD's scale, stops of reduction from the sharpest:
0.6 here (`FSR_SHARPNESS_DEFAULT`); `MERCS_FSR_SHARPNESS` (0 to 2) stays
as a lever, with no row. It was 0.2, kept by the owner (2026-11-10: "0.2
looks to be good. We'll keep it."), until the M2's measure (2026-11-30):
at 75% of 2560x1600, three `bet1scn1` frames against the same frames at
100% with SMAA, 0.2 sharpened edges past the whole frame's (105 to 107%
of its edge contrast; mean error 1.28 to 1.40, the linear filter's 0.80 to
0.88), 0.6 matched them (100 to 101%; 0.92 to 1.00) and 1.0 fell just
short (98%; 0.81 to 0.88). EASU alone, unsharpened, was nearer the whole
frame than the linear filter in every frame (0.71 to 0.78, edges 93 to
94% against linear's 87 to 89), so the excess was the sharpening's. The
owner chose 0.6 (2026-11-30: "We'll make 0.6 the default sharpness for
FSR").

**The form** (`MERCS_FSR_FORM`, `scene_scale::FORM_LEVER`): FSR's two
passes on Windows and Linux; FSR fused into one pass (`one`, atyuwen's
`FsrMobile`) on Android (the owner, 2026-11-28) and on macOS (the owner,
2026-11-30: "make single-pass FSR the Mac default"). On the M2 at 75% of
2560x1600 (`sig2scn1`, GPU time a frame, SMAA on): the linear filter 10.97
ms, FSR's two passes 12.24, one pass 11.42. Against the same frames drawn
whole one pass's mean error was the two passes' (0.90 to 1.01 against 0.92
to 1.00), its edges a little sharper and further off (102 to 103% of the
whole frame's edge contrast against 100 to 101; edge error 4.3 against
4.0), and at twice the size the two are hard to tell apart. The flight's anti-aliasing, which FSR wants
ahead of it, is [ADR 0187](0187-the-scene-anti-aliased.md).

**Amended 2026-11-30: 0.6 on every platform** (the owner's word in the
Mali lane's second session, on the 70 % view's stills at 0.2, 0.6 and 1.0,
`<lane-scratch>\mali-perf\look\s2-sharp-12s-*.png`: his Mac session
had found 0.6 "the sweet spot"). The same day Android took **a render
scale that follows the GPU** as its default, with a floor of 67 %
(`hardware/scale_dynamic.rs`, `MERCS_RENDER_SCALE_DYNAMIC=<floor>|off`):
the page's render scale is its ceiling, and it steps 10 % down while the
frame is over its budget and back up once a step up would fit
(`docs/perf/MALI_REMADE_WORLD.md`, *Mali session 2*). The desktop has none
unless the lever asks.

**Measured on the GTX 960**, the same runs as above with FSR beside the
linear filter (`<lane-scratch>\frame960\results\20261110-222007-fsr1\`,
GPU busy, ms, two repeats within 0.06):

| Case | Share | Linear | FSR | FSR's cost |
| --- | ---: | ---: | ---: | ---: |
| City, cockpit | 80% | 8.79 | 9.67 | 0.88 |
| | 67% | 7.01 | 7.90 | 0.89 |
| | 50% | 5.05 | 5.93 | 0.88 |
| Heavy fight | 80% | 21.33 | 22.22 | 0.89 |
| | 67% | 16.18 | 17.07 | 0.89 |
| | 50% | 10.66 | 11.54 | 0.88 |

FSR costs 0.88 ms a frame at a 1920x1080 window whatever the share, since
both passes shade the window's pixels. The heavy fight at 67 percent is
17.07 ms with it (59 frames a second) against 16.18 without (62), and
30.64 at the whole.

**What it looks like.** 1:1 crops of the cockpit still, 100 percent over
linear over FSR: `<lane-scratch>\quality\compare\crops-67.png` and
`crops-50.png`. At 67 percent FSR's buildings and dash text are close to
the whole frame's. At 50 percent they are plainly sharper than the linear
filter's and still short of the whole. The flight has no anti-aliasing, so
FSR keeps a stair-stepped edge stair-stepped.

**On a device** (`fsr_keeps_a_flat_scene_flat_and_an_edge_tighter_than_linear`,
ignored without an adapter): a flat scene at half comes through within a
level; a black and white edge laid into the scene comes through nearer
black and white than the linear filter's 64 and 191, the ground either
side untouched. Without a device: the shader validates and carries AMD's
notice, the constants are the header's, the sharpness lever holds its
range. Client 1,483 passed, none failed, 266 ignored.

## FSR 2, 3 and 4 (the owner's question, 2026-11-10)

Asked: whether FSR 3 or FSR 4 could be supported, and what the missing
motion vectors would cost. What the code says today, and what I know of
the SDKs (my knowledge of AMD's releases ends in mid-2026: check their
current terms before building on any of this).

**What a temporal upscaler needs that the renderer lacks.**

1. **A velocity target**: every pass of the scene writing each pixel's
   motion since the last frame beside its colour. Nothing in the flight
   keeps last frame's matrices today. The scene is drawn by 26 render
   pipelines over 21 fragment entries in ten shaders (the world's faces,
   the relief ground and its tiles, the instanced props, the remade Mechs,
   the cockpit, the two skies, the plumes, the water), plus the sky's
   band, bodies, spires and stars and the stage's fans. Each needs last
   frame's view and, for what moves on its own, last
   frame's pose: a Mech's parts, a vehicle, a thrown piece, a swaying tree,
   the cockpit's bob.
2. **The stage's fans** are the hard part. The archive's Mechs, vehicles
   and effects are transformed on the CPU and reach the device as screen
   positions, so their motion means transforming each vertex a second time
   through last frame's matrices, or moving those draws to the GPU.
3. **A jittered projection**, a different sub-pixel offset each frame,
   taken back out for the HUD's marks and the ORDNANCE picture.
4. **Masks for what has no single motion**: the plumes, the glass, the
   lasers and the half-resolution plume composite.

The shell already has a temporal pass of its own (`shell_taa.wgsl`:
jitter, a history, camera reprojection, no object motion), so the resolve
is not new ground. The velocity is.

**FSR 2 and FSR 3's upscaler.** MIT-licensed, any vendor's GPU. The SDK is
C++ with DirectX 12 and Vulkan backends; this renderer is `wgpu`, DirectX
12 on Windows and Metal on the Mac. Two ways in: reach under `wgpu` for
its raw DirectX 12 objects and link the SDK (Windows only, a C++ build
dependency, the Mac left on the fallback), or port the upscaler's compute
passes to WGSL (several thousand lines of shader, every platform). Either
comes after the velocity work. Its own cost on a GTX 960 is unmeasured and
is several times FSR 1's, so it may return less there than on a newer
card.

**FSR 3's frame generation** takes over the swapchain, which `wgpu` owns,
and AMD advises it only above about 60 frames a second before generation.
It does not help the machine the render scale is for.

**FSR 4** is a trained upscaler that, as far as I know, runs only on
Radeon RX 9000 series cards under DirectX 12 and is delivered through
AMD's driver behind the FSR 3.1 interface. None of the owner's machines
(the RTX 3090, the GTX 960, the M2) can run it, so it could not be tested
here. A game that has integrated FSR 3.1 through the SDK gets it where the
hardware allows.

**Sizes, roughly.** FSR 1: about a day, no new inputs. The velocity
target, the jitter and a temporal resolve of the project's own (which also
gives the flight the anti-aliasing it has never had, at 100 percent too):
one to two weeks of sessions, most of it the stage's fans and the
transparent passes. FSR 3's upscaler over that: another week either way
in. FSR 4: nothing further in code beyond the SDK route, and no way to
check it.

**Recommendation.** FSR 1 now. If temporal quality is wanted after he has
seen it, make the velocity target and the project's own temporal resolve a
plan item of its own, since every later upscaler (FSR 2 and 3, DLSS, XeSS)
needs exactly those inputs.

## Measured on the GTX 960

The R2 over SSH, 1920x1080, Enhanced, the census's runner
(`tools/perf/census960`, cases `city` and `fight`), two repeats with the
second in reverse order. GPU busy is the GPU's own timers, the sum of the
per-pass rows less the gaps between submissions; the repeats agreed within
0.06 ms in the city and 0.21 in the fight. The logs are in
`<lane-scratch>\frame960\results\20261110-212246-scale1\`.

| Case | Share | GPU busy, ms | Against 100% | CPU, ms | ground | cockpit | glass | plumes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| City, cockpit (`bet1scn1` self-test) | 100% | 11.89 | | 8.5 | 4.61 | 3.41 | 1.01 | 0.08 |
| | 80% | 8.79 | 74% | 8.5 | 3.25 | 2.29 | 0.66 | 0.06 |
| | 67% | 7.01 | 59% | 8.5 | 2.49 | 1.68 | 0.47 | 0.05 |
| | 50% | 5.05 | 42% | 8.4 | 1.63 | 1.02 | 0.27 | 0.04 |
| Heavy fight (the debris review's cost run) | 100% | 30.63 | | 10.7 | 7.16 | 3.19 | 2.64 | 13.87 |
| | 80% | 21.32 | 70% | 9.6 | 4.86 | 2.17 | 1.77 | 9.09 |
| | 67% | 16.19 | 53% | 9.8 | 3.62 | 1.61 | 1.26 | 6.54 |
| | 50% | 10.76 | 35% | 9.7 | 2.25 | 1.00 | 0.76 | 3.85 |

**What it says.** The heavy fight's GPU frame is 30.6 ms at the whole
(33 frames a second), 21.3 at 80 percent (47) and 16.2 at 67 percent (62):
at two thirds of each side the 960 holds 60 in the fight the owner's goal
names, on the GPU's side. The city's quiet frame at 67 percent is the
CPU's, 8.5 ms against 7.0 of GPU, so a share below that buys nothing
there. The rows that do not move are the ones that do not shade the
window's pixels: the shadow map (0.66 in the city, 1.01 in the fight), the
dash's own redraws and the HUD.

A flight overlaps the CPU and the GPU, so its frame is about the larger of
the two; the self-test's whole frame adds them and is not the figure to
read.

## Evidence

Stills and logs: `<lane-scratch>\quality\selftest\`, one folder a
run. The runner is `<lane-scratch>\quality\scale-selftest.ps1`; the
compare, in RGB, `diff_stills.py` beside it.

- **At 100 percent the frame is unchanged.** `bet1scn1`, Enhanced, the
  dressing on, 1920x1080, this build against the flight build `4d1788ae`:
  all 16 stills identical in RGB (the cockpit, the chase view and the
  pitched cockpit on both renderers, the dash's screen atlas, the cockpit's
  shadow atlas, six mission-menu pages, the shell screen over the flight).
- **At 67 percent** the log says "the scene draws at 1286x724 for a
  1920x1080 frame", the self-test passes, the three hardware stills differ
  from 100 percent in 45 to 55 percent of their pixels and the software
  renderer's stills in none. The HUD's compass, weapon list, gauges,
  brackets and reticle sit on the same pixels as at 100 percent, and the
  shell screen laid over the flight is as sharp as it was. The runs at 80
  and 50 percent pass the same way (1536x864 and 960x540).
- **Classic's look does not ask.** `bet1scn1` under Classic with
  `MERCS_RENDER_SCALE=67`: no scene is opened (the log has no line for
  it), and its stills are identical in RGB to Classic's at 100 percent.
- **On a device** (`a_scaled_scene_is_drawn_smaller_and_reaches_the_frame_whole`,
  ignored without an adapter): a scene opened at half answers half the
  frame's size while it is open and the frame's after; its clear reaches
  every pixel of the frame; a layer the frame's size lands a texel outside
  the scene's size; the whole asked for opens nothing; a scene nobody ended
  is ended by the present; a picture larger than the scene is captured
  before the scene opens; a resize puts an open scene away.
- **The checks**: fmt, clippy over the workspace with warnings denied, the
  client's suite 1,479 passed, none failed, 265 ignored (1,476 before, and
  three new), `mercs-render`'s 234.
