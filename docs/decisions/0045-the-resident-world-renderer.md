# ADR 0045: The resident world renderer, its own option under both presets

- Status: **Proposed**, 2026-10-03, drafted with task F3 of
  the Enhanced world and VR plan
  (stream F). F1 (the world resident), F2 (the look matched) and F3 (the
  option) are built. The default below departs from the plan's rule on a
  measurement, for the owner's review.
- **Flown** by the owner at wave 1's end (2026-10-03): the world under both
  renderers, no issue in either. His answers to this ADR's questions the
  same day: CPU stays the default until the GPU path runs quickly (1); under
  Enhanced the GPU path draws each face's own triangles, a departure (2,
  section 6); crash dumps approved (3).
- **Task F2b** (wave 2), built, **not yet flown**: the original's fan cut
  once a face a frame rather than once a fragment (section 5), and the
  Enhanced departure (section 6).
- **Task F5** (wave 2, stage B), built, **not yet flown**: a frame drawn
  for more than one view (section 7). Not a departure: one view draws the
  frame it drew before, to the bit.
- **Task F4** (wave 2), built, **not yet flown**: mips and linear light, two
  departures behind levers, off by default, and the GPU world's material
  slots, empty by default (section 8).

- **Task F6** (wave 2), built, **not yet flown**: an instanced draw and a
  terrain hook on the device, for D3 and G4 (section 9). Nothing draws
  through them by default.
- **Wave 2 flown and approved** by the owner (2026-10-03). His answers that
  move this ADR's defaults: the GPU world the default under both presets,
  the CPU stage kept as the row's other choice (12); mips on by default
  under Enhanced with a Graphics row beside the texture filter (1); the
  remade textures switch the GPU world on, the CPU stage staying the
  original's (3); linear light off, kept as a lever (2).
- **Task F3b** (wave 3, stage A), built, **not yet flown**: those three
  defaults (sections 2, 8 and 10). A `graphics.json` written while the CPU
  stage was the default and naming it keeps it, for the owner to decide
  (section 10's question).
- The direction is the owner's (*The owner's answers*, 2026-10-02, answer
  1): F is its own option, generally available, since it should help the
  Classic presentation too, provided it reproduces the Classic look as well
  as the Enhanced one; the CPU stage stays as the reference and for the
  software renderer.
- Sits beside [ADR 0019](0019-the-ruleset-switch.md)'s presentation group,
  not inside it. Builds on [ADR 0043](0043-remade-mechs.md)'s placement
  about the eye in `f64`.

## Context

**The mission world was drawn on the CPU every frame.** Sky, ground,
buildings and static objects all went through one stage,
`mercs_render::submit::Stage`: back-faced, transformed, clipped to the near
plane and the frame's sides, fanned, lit per face and divided by depth on
the CPU, then handed to the hardware device as screen-space fans. That is
the recovery's reproduction of the original's own render path
([render vertex](../formats/render-vertex.md), *Clipping* and *Primitive
assembly*), and it is what the software renderer draws through.

**Every later stream needs the world on the GPU.** VR would run that stage
twice a frame; PBR textures (T) need a shader to land in; ground relief (G)
and props (D) need resident, instanced, level-of-detail geometry. So the plan
puts a resident world renderer (F) first, and makes it reproduce both
presets' looks before anything builds on it.

**F1 and F2 built it** (`crates/mercs-client/src/resident_world.rs`,
`hardware/world.rs`, `hardware/world.wgsl`). The world's faces, the
backdrop and the floor are uploaded once per flight and drawn about the eye
in `f64`, through the same gather, node cull, destroyed-object bookkeeping
and carries as the stage's faces, in the same passes and at the same points
in the frame. Where the stage's look depends on how it cuts a polygon (the
27,671 world faces and 357 backdrop faces whose texels are not one affine
map of their corners), the fragment stage reruns the stage's clip and fan.
**F2's measurement**: on eight maps under both presets and three views, no
frame differs from the stage's in more than 0.106% of its pixels by more
than 8 levels in a channel (`sig2scn1` Classic, the pitched cockpit, at
worst); most frames under 0.05%.

## Decision

### 1. A world renderer option: *GPU* or *CPU*

A per-machine graphics setting, kept in `graphics.json` beside the saves
with the renderer, the resolution and vertical sync:

- **`world_renderer`**: `gpu` (the resident world) or `cpu` (the stage).
- **The Options page**: Graphics, Display, *World renderer* GPU | CPU. The
  row names the lever while it is set.
- **The lever**: `MERCS_WORLD_RENDERER=gpu|cpu`. It overrides the file for
  as long as it is set; any word but `gpu` is the stage, as the lever read
  before it was an option.
- **When it applies**: from the next flight. The world is uploaded when the
  hardware device comes up for a flight.
- **Under both presets.** It is not in ADR 0019's presentation group: that
  group chooses a look, and both renderers draw each preset's look. Which one
  draws it describes the machine, not the career.

The software renderer always draws the world through the stage, whatever is
chosen, and so does a device that refuses the upload (the client says so on
its log line).

### 2. CPU by default until wave 2, the GPU world since F3b

**Since F3b (wave 3) the default is *GPU***, under both presets: the owner's
answer 12 of wave 2, once the end-of-wave figures met his condition (wave
1's answer 1). At 4K on `sig2scn1` the GPU world cost 0.03 ms of GPU more
than the stage and on `lut4scn1` 0.08 ms, for 0.17 to 0.20 ms less CPU
compose (the handover's *Performance at the end of wave 2*). The text below
is the reasoning that kept *CPU* until then; section 10 has the switch.

**The plan's rule**: *GPU* becomes the default once F2's diffs pass. They
passed. **But the measurement says otherwise for now** (section 5). On
`lut4scn1` and `bet1scn1` the GPU path costs the GPU 2.3 to 4.9 ms more a
frame than the stage and saves the CPU about 0.1 ms. Nearly all of that is
the fragment stage's per-fragment rerun of the stage's clip and fan. So
`graphics_settings::DEFAULT_WORLD_RENDERER` is *CPU*, with the reason
beside it, and a `graphics.json` from before the option takes it. It turns
to *GPU* when the GPU path is the cheaper one; that is one constant. F2b
made the fan rerun cheap, and the GPU path is now near the stage's cost
but not below it (section 5), so it stays *CPU*.

A self-test, a review and a probe read no file, so they draw with the
default as well. Their frames are then the frames a flight draws, as with
every other graphics setting. `MERCS_WORLD_RENDERER=gpu` draws the resident
world, `MERCS_WORLD_RENDERER=cpu` the stage; since F3b the default draws
the resident world, so a run that means the stage says so.

### 3. The CPU stage stays, as the reference

The stage is what the recovery reproduces, so it stays as:

- **the reference** the GPU path is diffed against. `--probe world`
  (and `all`) draws the mission once each way through a headless device and
  holds the two frames to F2's tolerance (0.2% of pixels over 8 levels).
  F2's GPU tests in `hardware::world` hold a cut face and a non-affine face
  against an `f64` truth;
- **the software renderer's** world;
- **every view the resident world does not draw yet**: the cockpit panes,
  the radar's plan, the target pane and the image enhancement view. F5
  (section 7) draws the frame for several eyes; these views are drawn into
  the frame's tail and the dash, once a frame, and stay the stage's;
- **the faces the GPU path declines**: one with an outline or a depth
  offset. The census (`mercs-app`'s `resident_world_census`) finds none
  among the 108 scenes' 189,851 world faces and 1,254 backdrop faces;
- **the fallback** when the device cannot hold the world.

### 4. What does not match, and why it is not a divergence of play

The GPU path changes no rule and nothing the simulation reads. What remains
visible at all is single pixels, listed with their causes in
`resident_world.rs`'s module docs:

- texel choices where the floor is minified many times over toward the
  horizon (the stage's `f32` world positions at 300,000 to 940,000 units,
  where this path places about the eye in `f64`);
- pixels on triangle edges;
- the last bit of a turned face's 8.8 light;
- depth ties between coplanar faces.

The register entry is
[divergences-from-the-original.md](../divergences-from-the-original.md),
*The world drawn from the GPU*.

### 5. Measured

See [docs/perf/world-renderer.md](../perf/world-renderer.md): B3's standard
run on `lut4scn1` and `bet1scn1`, CPU path against GPU path, both presets,
at 4K and at a headset's per-eye size. The figures are preliminary, taken
on a working machine; the coordinator re-takes them in a quiet window.

| GPU time, ms, CPU path / GPU path | world | whole GPU frame |
| --- | ---: | ---: |
| 4K, both maps, both presets | 0.17–0.25 / 4.84–5.10 | 1.48–1.82 / 6.09–6.69 |
| 2016×2240 (per eye) | 0.11–0.14 / 2.37–2.48 | 0.93–1.19 / 3.19–3.46 |

The CPU's `lit` phase falls by 0.05 to 0.09 ms and its gather does not
move. Two experiments (not committed) put the GPU path's cost in
`fanned_texels`:

- with the floor's texels taken on its own plane, the world falls to
  2.1 ms at 4K;
- with no face through the fan at all, it falls to 0.30 ms, against the
  stage's 0.25.

**F2b, the fan cut once a face a frame** (wave 2; under load, ten workers
sharing the GPU, so compare within a row; the perf doc's *F2b* section has
the tables). `world_fan.wgsl`, a compute pass ahead of each render pass
that draws the world, clips each non-affine face of the call's draws once
and writes its fan to a storage buffer; a fragment finds its fan triangle
there with the stage's arithmetic. Its frames stay within F2's tolerance:
on the eight maps, at most 0.079% of a frame's pixels over 8 levels under
Classic and 0.003% under Enhanced through the original's fan, and within
0.004% of the GPU path before F2b.

| ms, each pair taken in one period | world, before F2b / F2b | world, stage / F2b | GPU frame, stage / F2b |
| --- | ---: | ---: | ---: |
| `lut4scn1` per eye, Classic | 2.48–2.82 / 0.25 | 0.31 / 0.56 | 2.19 / 1.77 |
| `lut4scn1` per eye, Enhanced | 2.49–2.50 / 0.17 | 0.28 / 0.33 | 1.71 / 2.77 |
| `bet1scn1` 4K, Classic | | 0.25 / 0.44 | 3.13 / 3.42 |
| `bet1scn1` 4K, Enhanced | | 0.33 / 0.43 | 3.56 / 3.66 |

The world row fell about tenfold and is now 1.2 to 1.8 times the stage's;
the whole GPU frame is still 3% to 12% dearer in most pairs and the whole
frame's median level within the load's noise. **So the default stays CPU**
(the owner's answer 1): the GPU path is near the stage, not below it.

### 6. Under Enhanced, each face's own triangles: a departure

**The original's fan.** The original clips each polygon to the near plane
and the frame's sides, then fans what is left from its first corner
([render vertex](../formats/render-vertex.md), *Primitive assembly* and
*Clipping*). A face whose texels are not one affine map of its corners
shows what its triangles make of it, so when the frame's edge or the near
plane crosses it the fan changes and the texture slides inside the face.
The stage reproduces it, and so does the GPU path under Classic.

**Under Enhanced the GPU path draws each face's own triangles** (the
owner's answer 2, 2026-10-03), `k, k + 1, 0` from its authored first
corner however the frame cuts it, so its texture stays put. Nothing is
marked non-affine and nothing goes through the fan pass. The floor, which
the original's fan path takes for its far texels' arithmetic, takes its
own plane too.

- **Where it lives**: the presentation group ([ADR 0019](0019-the-ruleset-switch.md)),
  `Presentation::world_fan` (`WorldFan::Original` for Classic, `Faces` for
  Enhanced), `RULE` version 13, after the ground relief's 12
  ([ADR 0048](0048-ground-relief.md)); an older save takes its preset's
  column. It is a look, which is what that group chooses; this ADR's option
  chooses which renderer draws it.
- **Only the GPU world renderer.** The stage always draws the original's
  fan: the CPU world renderer, the software renderer, the panes and the
  probe's reference.
- **The lever**: `MERCS_WORLD_FAN=original|faces` (`classic` and
  `enhanced` read the same), through `campaign::overrides_from` like the
  group's other levers, and read again by `resident_world::fan` over a
  replay's pinned ruleset, as `MERCS_MECHS` is. The Options page:
  Presentation, *The GPU world keeps each face's own triangles at the
  frame's edge*.
- **Measured**: `under_the_faces_a_cut_faces_texels_stay_put`
  (`hardware::world`'s GPU tests) draws a dome band cut by the frame's left
  edge, and the same rays in a frame twice as wide that leaves it uncut.
  Under the faces 0 of 31,136 pixels differ; under the original's fan
  8,654, as the stage's do. On the eight maps' self-test frames under
  Enhanced the faces differ from the stage in up to 132,869 pixels of a
  1920×1080 frame (`lut4scn1`'s chase view, the backdrop's spire band at the
  frame's top), but by more than 8 levels in at most 0.061%: the linear
  filter softens what moved.
- **The register**: [divergences-from-the-original.md](../divergences-from-the-original.md),
  *A cut face keeps its own triangles on the GPU world under Enhanced*.

### 7. A frame drawn for more than one view (F5)

**What V3 (stereo) needs**: the world, the remade Mechs, the cockpit
interior and its dash drawn for each eye, each through its own
view-projection into its own target, with nothing uploaded again.

- **A view** (`crates/mercs-client/src/views.rs`, `View`): a rectangle of
  the device's frame, a lens, which way it looks and its up, and its eye's
  **offset** from the frame's own eye, in the world's units and axes. The
  lens is the desktop's centred field (`Mat4::perspective`, as ever) or an
  off-axis one as OpenXR gives an eye's (`views::off_axis`, the four
  tangents). The offset is carried, never derived from two world points.
- **Made once, drawn per view** (`compose_world_views`, `main.rs`). The
  gather, the split into opaque and translucent and the translucent sort,
  the floor, the lights and the dash's instruments (its screens' redraws
  and uploads) are made once from the frame's own eye, the untracked
  cockpit eye, **which stays the simulation's effects viewer** (plan V4):
  views are presentation only. Each view then draws the world's passes from
  its own eye through its own projection: the device's runs, the remade
  Mechs and the interior placed about the view's eye (the runs' and parts'
  translations less the offset, the Mechs' in `f64`), the lights and the
  back-face test from it. The gather culls through a frustum that encloses
  every view (`views::enclosing_frustum`), its apex the frame's eye.
- **The views are viewports into one frame**, side by side for two eyes,
  and **each view ends its own pass**, so each pass carries its own
  interior shadow tiles and world fans. `Hardware::copy_view` hands a
  view's rectangle of the finished frame to a texture of the caller's on
  the same device (a swapchain image, in the frame's format or its sRGB
  twin).
- **One view over the whole frame from the frame's eye is the frame as it
  was** (`compose_world`, the desktop's): the same matrices from the same
  expressions, no viewport begun, one boundary. Self-test frames of
  `sig2scn1` under both world renderers and both presets are identical to
  the base build's in every pixel (`imports/remake/world/f5/frames-1`).
- **The CPU stage is drawn once per view.** Its faces (the whole world
  under the CPU renderer), the sprites, shadows, particles, glows and the
  archive's cockpit are transformed, clipped and submitted again for each
  view; the HUD's tail is not per view (V5's). **A second eye costs the CPU
  about 1.3 to 1.5 ms** at 2016×2240 on `sig2scn1`'s cockpit (1.4 times
  one eye's under Enhanced, 1.7 under Classic), measured interleaved
  under load; its GPU cost could not be measured on the shared GPU and
  wants a quiet window. See [docs/perf/world-renderer.md](../perf/world-renderer.md), *F5*.
- **N passes, not `wgpu`'s multiview.** Multiview draws one pipeline into
  the layers of an array target, with the view index choosing the
  projection; it can save only the vertex work, and only where every
  pipeline in the pass is multiview. This frame interleaves the device's
  resident draws with the stage's fans, which arrive projected into each
  view's pixels on the CPU, so the stage's passes could not share it
  without moving every one of them to the GPU. **Measured on the RTX 3090**
  (`hardware::views`'s `multiview_against_two_passes`): one mesh into two
  2016×2240 layers, 80,000 triangles 0.075 ms through multiview against
  0.076 ms as two passes, and 2,000,000 triangles 0.381 ms each way. The
  driver gives multiview nothing here, so N passes cost nothing against it.
- **Measured equal**: `views`'s `two_eyes_drawn_at_once_are_each_eye_drawn_alone`
  (archive, GPU) draws `sig2scn1`'s cockpit for two eyes at 2016×2240 each,
  off axis and 64 mm apart, under both presets and both world renderers,
  and each eye alone: **identical in every pixel** to the eye drawn alone in
  its own rectangle, and to the left eye drawn alone in a frame of its own.
  The right eye drawn alone at the origin differs in at most 1,179 of its
  4,515,840 pixels (0.026%, Enhanced, most of them on the dash's screens),
  all but four by one or two levels, those four on an edge or a glyph's
  edge. That is the viewport's offset (2,016 pixels added to every
  position before the rasteriser snaps it, so the varyings round a hair
  apart), not the views: the test holds it to 50 pixels in 100,000 and 8
  by more than two levels.
- **The desktop's stereo preview**: `MERCS_VIEWS=2` draws the window's
  frame for two eyes side by side, each half its width, off-axis fields
  leaning outward by a tenth (`PREVIEW_CANT`) 64 mm apart
  (`PREVIEW_IPD_METRES`), both labelled stand-ins. A preview and the
  standard run's measurement (`baseline.py --views 2`), not an option: the
  HUD still spans the frame.
- **For V3**: `views::eye_views` places a headset's located eyes
  (`mercs_xr`'s `EyeView`) in the cockpit against a head pose
  (`Pose::between` the eyes for an untracked head), with
  `views::side_by_side` rectangles; `compose_world_views` draws them; and
  `copy_view` hands each to its swapchain image. Hardware must be built on
  the session's device first (V2's handoff). **Built by V3**
  ([ADR 0046](0046-vr-through-openxr.md), section 9): the hardware device
  opened on the session's, the frame the two eyes side by side, each
  copied into its layer of the swapchain image.

### 8. The images' Enhanced look and their material slots (F4): two departures and a door

Task F4 of the plan, wave 2, built, **not yet flown**. Three things, each
off or empty by default, so a frame with nothing set is today's to the
pixel (measured below).

**What the original does, read again from the binary for this task.** It
draws **without mip-maps on every device it has**. Its Direct3D plugin
(`plugin/dx5draw.dll`) sets `TEXTUREMAG` and `TEXTUREMIN` to the nearest
filter at start-up and to the linear one when its bilinear bit is set, and
never to a mip filter (`D3DFILTER` values 3 to 6 do not occur); its Glide
plugin (`zglide.dll`) keeps nearest-mip filtering and the reduced levels it
would need behind a flag that only its state id 7 sets, and the simulation
issues none of the ids that would reach it
([render state](../behavior/render-state.md)); the 8-bit build has no
hardware device at all (its simulation carries no plugin interface). Its
**light is the 8.8 modulation of a texel's stored bytes**, which are sRGB,
so it lights, filters and fogs in gamma space. The project draws the same
(the nearest fetch, Classic's), and the linear filter, Enhanced's, filters
those bytes as they are.

**Decision.**

- **Mips, `MERCS_TEXTURE_MIPS=on|trilinear|off`.** `on` gives every image a
  chain of reduced levels and samples it trilinearly with up to 16
  anisotropic taps, which is what distant ground wants; `trilinear` is the
  same with no anisotropic taps; `off` is the single level the original
  draws. **`on` is the default since F3b** (section 10).
  The levels are made on the CPU at upload (`hardware/image_look.rs`,
  `mip_chain`): each reduced texel is the mean of the four under it **in
  linear light**. **A keyed image keeps its coverage at every level**: its
  colour is averaged weighted by each texel's alpha, so the clear texels'
  stored colour, never meant to be seen, does not darken its edge; its alpha
  is the four's mean, so the share of the image it covers is the same at
  every level; and a texel with any coverage under it keeps at least one
  step, so its drawn area never shrinks (the device discards a texel only
  where its alpha is zero). The sampler takes the level from each fragment's
  own texel gradient, which both world renderers have: the stage's fans
  carry their texels per fragment, and the GPU world finds them per fragment.
  So the lever reaches **both world renderers**, and everything else drawn
  through the device (the archive Mechs, effects, the panes).
- **Linear light, `MERCS_LIGHT_SPACE=linear|srgb`.** `linear` binds the
  images as sRGB, so the sampler decodes each texel before it filters and
  averages; the light multiplies the decoded texel, the fog blends in linear
  light, and the result is encoded. `srgb`, the default, is the original's
  modulation of the stored bytes. The light's terms themselves are
  unchanged, so a face at the ambient of 0.25 is lit to a quarter of its
  radiance rather than a quarter of its stored value: shadowed faces read
  lighter and the scene flatter (a mid-grey texel at the default light,
  0.59, draws at 100 rather than 75). It reaches:
  - **the GPU world** whole: textured and flat faces (a flat face's albedo
    is decoded before the light) and the fog;
  - **the stage's textured faces** through the device (the light arrives as
    the face's 8.8 intensity, and multiplies the decoded texel); **not the
    stage's flat faces**, whose colour the stage hands over already lit in
    gamma space, so under the CPU world renderer an untextured face keeps
    the original's light beside textured faces in linear light. Under the
    CPU world renderer the lever is therefore a partial look;
  - **the remade Mechs** (the frame's spare word, `remade.wgsl`): their
    albedo is lit in linear light and fogged there too, so they sit in the
    world's light;
  - not the cockpit interior (its own lighting, already linear), the HUD or
    the shell.
- **Both reach the linear filter alone.** The nearest fetch is Classic's
  integer modulation of a texel's own bytes, and takes neither: with
  `MERCS_TEXTURE_FILTER=nearest` they are read and ignored, and the start-up
  line says so. A device with either on prints its look at start-up
  (`renderer: images mip-mapped, ...`).
- **Off by default**, until the owner had flown them. **Since F3b mips are on
  by default and a Graphics row** beside the filter (the owner's answer 1 of
  wave 2; section 10); linear light stays off, a lever (answer 2). Both are
  read when the device is brought up, as the texture filter is.
- **How the shaders keep today's text.** The levers select a third variant
  of `device.wgsl` and `world.wgsl`, `enhanced`, beside `nearest` and
  `linear`; the other two are today's to the character (a test holds
  `Look::plain`'s shaders equal to `shader_source`'s, and the selected text
  of both templates was compared with `582c8d7`'s). The `enhanced` variant
  takes the texel gradient at the top of its own `shade_enhanced`, ahead of
  any branch or discard, and samples with it.

**The material slots** (`hardware/world_materials.rs`). Per image, the four
maps stream T fills, as [ADR 0047](0047-remade-textures.md) decision 3 has
them: an albedo (sRGB, its alpha the image's), a tangent-space normal (+Y
up the image), occlusion, roughness and metal in red, green and blue, and
an **emission**, which the owner has not decided on (ADR 0047, question 5):
the slot is there and binds nothing by default (**T3e, wave 3**: what glows
rides in the ORM's spare alpha instead, the level a texel is held at
whatever the light, read only where the material's block says so; the
block is two `vec4`s since; ADR 0047 decision 12). They are keyed by T1's
pixel key over each image's decoded pixels, as the census computes it,
before the device's alpha nibble is taken (`resident_world::image_keys`),
and found in a registry (`world_materials::set_registry`, T4's door) that
is **empty by default, so every image draws as today**. A material is drawn
by the GPU world's `enhanced` variant: the stage's light law at each
fragment with the material's normal (in the frame the face's texel map
gives) and its occlusion on the ambient; the albedo modulated as a texel
is; the sun's highlight from the roughness and metal and the emission added
in linear light, as the remade Mechs take theirs. The maps get their own
levels and an anisotropic sampler whatever the mips lever says.

- **Only the GPU world renderer draws materials.** The CPU stage lights each
  face once and hands the device an 8.8 intensity per vertex; its fragments
  carry neither the face's normal nor the light's direction, so a normal map
  or a roughness has nothing to act on. It could take an albedo and an
  emission, which are read per fragment, and nothing else. **So Enhanced
  textures with their normal and ORM maps need the GPU world renderer**, a
  question for the owner before T4.
- **`MERCS_MATERIAL_TEST=floor|<key digits>`** binds one material for a look
  in a flight, never committed: T3's maps from the committed recipe for that
  image's key where there is one (`MERCS_MATERIAL_TEST_SIZE`, 1024 by
  default), a synthetic field of domes otherwise. It is a test lever, not a
  setting.

**Measured.**

- `hardware::world_materials`'s GPU tests: a one-texel checker down a strip
  4 km long, seen from 10 units up, has 3,700 of its 4,108 far pixels more
  than 40 levels off the checker's mean on one level, and 0 with mips, on
  the stage and on the GPU world alike; a mid-grey texel at the default light
  draws at 75 in gamma space and at 100 in linear light on both renderers; a
  material that says nothing draws within 1 level of no material, one keyed
  by no image changes no pixel, a field of domes moves 8,842 of a face's
  12,100 pixels by more than 6 levels, and an emission adds to the light.
- `hardware::image_look`'s unit tests: the levels' colour and coverage, and
  the levers' words.
- Frames, the probes and the standard run's figures: see the perf doc's
  *F4* section and the task's evidence on the share
  (`imports/remake/world/f4/`).
- **The register**: [divergences-from-the-original.md](../divergences-from-the-original.md),
  *Images mip-mapped under Enhanced* and *Light in linear space under
  Enhanced*.

**Linear light's exposure** (wave 3, task T5; the owner's answer 2 to wave
2: linear light stays off by default, revisited beside the sky, where an
exposure term belongs). **Built 2026-10-04, not flown; a lever, off by
default.** `MERCS_LIGHT_EXPOSURE`, read only under
`MERCS_LIGHT_SPACE=linear` (and so only under the linear filter):

- `match` reads the light's term as the gamma-space value the original's
  8.8 modulation is, and decodes it (a 2.2 power) before it multiplies the
  decoded texel. A mid-grey texel at the default light (0.59) then draws at
  73 against gamma space's 75 and linear light's 100, on both world
  renderers; a fully lit texel is unchanged (so the original backdrop, lit
  at one, is too), and a dark texel deep in shadow draws darker than in
  gamma space, as sRGB's toe has it. The filter, the reduced levels, the
  fog and a material's highlight and emission stay in linear light: what
  linear light was for, without its flatter look.
- A number is a plain gain on the light (0.5 draws the mid-grey at the
  default light at 71, and darkens a fully lit texel with it).
- It reaches what linear light reaches through the light's term: the GPU
  world's textured, flat and material faces and the stage's textured faces
  through the device. Not the remade Mechs (their own light, already
  linear), the cockpit interior, the HUD or the remade sky (a picture of
  light, mapped down the same under both light spaces, ADR 0047 decision
  11).
- **How the shaders keep today's text**: a constant in the `enhanced`
  variants (`EXPOSURE`, filled by `image_look` beside `LINEAR_LIGHT`); with
  it 0, the branches that read it are compiled out, and every frame of the
  Enhanced variant with mips and linear light on is the base build's to the
  pixel (13 frames of `sig2scn1`, `imports/remake/world/t5/identity-1`).
- **Measured**: `world_materials`'
  `linear_lights_exposure_matches_gamma_on_both_renderers` (since 2026-12-08 a
  block of `linear_light_lifts_a_lit_mid_grey_on_both_renderers`; 73 matched, 71
  at a gain of 0.5, on the stage and on the GPU world). The three looks side
  by side with the remade sky: `imports/remake/world/t5/light-space-*/`.

### 9. F6: an instanced draw and a terrain hook

Two device draws the later streams land in, on the `Device` trait
(`draw_instances`, `draw_terrain`; the software renderer and the default
draw nothing) and on the hardware device (`hardware/instanced.rs`,
`hardware/terrain.rs`). No rule and no look changes: with nothing calling
them, every frame is the base build's to the pixel.

- **Instancing** (D3's props): meshes held once (position, normal, texture
  coordinates and D1's `_SWAY` weight); per copy, its transform about the
  eye (the translation taken off the eye in `f64`, `instanced::about_eye`),
  a colour and a sway amplitude and phase; per call, a wind. A batch of
  copies of one mesh is one instanced draw. **Measured**: 64 copies of two
  meshes far from the origin drawn as two instanced draws equal 64 separate
  draws pixel for pixel, and moving one copy three units changes 86 pixels
  (`n_copies_drawn_instanced_equal_n_separate_draws`). D1's grassland props
  at 4K cost the figures in [world-renderer.md](../perf/world-renderer.md),
  *F6*. **Materials (D3, [ADR 0050](0050-world-dressing.md) section 7)**:
  each mesh is held with one of the materials uploaded beside it (an albedo
  cut out at alpha one half where asked, a normal and an ORM map, each
  with its levels), or a white texel, which draws as before (the equality
  test above still differs in 0 pixels); a material may be a **card**,
  turned about `y` to face the eye in the vertex stage
  (`a_card_faces_the_eye_and_a_cutout_keeps_its_maps_coverage`).
- **The terrain hook** (G4's relief): tiles of 17² heights at a level's
  spacing, each cell split as the simulation splits it, a cell with four
  exactly-zero corners left out or drawn in a colour of its own, held on
  the device by key and drawn per frame by key. A tile's level of detail
  is its spacing; `terrain_tiles` chooses the tiles round the eye (level 0,
  the simulation's own tile, within a reach, each coarser level out to
  twice the last's distance) and the device stitches a finer edge to a
  coarser neighbour's vertices. Tiles are placed from an anchor at whole
  world units near the eye, so a vertex two tiles share is one point to the
  bit. **Measured**: a tile covers the simulation's own triangles for it
  pixel for pixel (`a_tile_covers_the_simulations_triangles`); six levels
  meet with no pixel of background between them, against 575 without the
  stitch (`levels_of_detail_meet_with_no_crack`); `sig2scn1`'s level-0
  tiles are the simulation's to the bit at strength 1 and 5
  (`sig2scn1s_relief_in_the_view_is_the_simulations`).
- **The relief's debug view**, `MERCS_RELIEF_VIEW=1`, draws the
  simulation's relief through the hook in place of the floor
  ([ADR 0048](0048-ground-relief.md), open question 3). A tool, not a
  look.
- **The ground's look** (G4, [ADR 0048](0048-ground-relief.md) *9*): a
  `TerrainFrame` may carry `TerrainGround`, the floor's image, texel origin
  and repeat, the floor quad's own light and square, and a steep material.
  The device then draws with a second pipeline (`terrain_ground.wgsl`, the
  image filter's variant as the world's shader takes it, and under the
  `enhanced` variant the GPU world's material slots for the floor's image
  and the steep material's, groups 2 and 3). A view's tiles are one
  instanced draw, unindexed, each record carrying its tile's index list's
  start and length and each corner reading its triangle's other corners
  from the index list bound as storage, so it lights its triangle by its
  own plane and knows whether it lies in the floor's plane; a tile's slopes
  go up beside its heights. Under either world renderer: the image is the
  device's own group. The debug view's pipeline is unchanged.

### 10. F3b: the owner's wave 2 defaults

Task F3b of wave 3, built, **not yet flown**. Three of the owner's answers
to wave 2, all decided; nothing here is a new rule.

**The GPU world is the default** (answer 12), under both presets:
`graphics_settings::DEFAULT_WORLD_RENDERER`. The CPU stage stays the row's
other choice, the reference (section 3) and the software renderer's.
Under Classic it draws the original's fan (section 6) and the nearest
fetch, so its frames are the stage's within F2's tolerance; measured on
`sig2scn1`'s self-test frames against the frozen base's stage (*Measured*
below).

**A saved `"cpu"` is kept, not overridden.** `graphics.json` is written
whole, every field, whenever any setting changes (the cockpit mode the last
flight ended in among them), so a file written while the stage was the
default names `"cpu"` whether or not the player chose it, and nothing in
the file told the two apart. F3b gives the file a version
(`graphics_settings::SETTINGS_VERSION`, 2; a file without one is 1):

- a version-1 file naming `"gpu"` chose it (it was never the default), and
  reads at version 2;
- a version-1 file with no world renderer (written before F3) takes the
  default, the GPU world;
- **a version-1 file naming `"cpu"` is the stage inherited, not known to be
  chosen** (`Graphics::inherits_the_stage`). It is kept, with its version,
  through every later save of another setting; an interactive start's log
  says the default has moved and where to choose, and the Graphics page says
  so under the row. Choosing either renderer on the row writes version 2;
- `graphics_settings::MIGRATE_INHERITED_STAGE` (off) would instead turn an
  inherited stage to the GPU world when the file is read. It is the owner's
  call (the question below); a yes flips that one constant.

The owner's own machine (`%APPDATA%\Mercs\graphics.json`, written
2026-10-03 11:22) names `"gpu"`, with no version and no mips: it reads as a
choice of the GPU world, mips on.

**Mips on by default under Enhanced, with a Graphics row** (answer 1):
Graphics, Detail, *Mip-maps* ON | OFF beside the texture filter
(`Graphics::texture_mips`, on for a file from before the row), handed to the
device at an interactive start (`image_look::set_machine_mips`) as the
filter is, from the next start; `MERCS_TEXTURE_MIPS` wins while it is set;
with neither, `image_look::DEFAULT_MIPS`, `on`. "Under Enhanced" is the
linear filter, the Enhanced fetch: **the nearest fetch, Classic's, still
takes none**, as F4 built. The filter is this machine's setting, not the
career's preset (`campaign::Overrides::presentation` notes why), so a
Classic career on a machine set to the linear filter draws mips as it draws
the linear filter.

**The remade textures switch the GPU world on** (answer 3):
`resident_world::requested` is the option or `MERCS_TEXTURES=remade`, so
with the remade textures asked for and the stage chosen (on the row or by
`MERCS_WORLD_RENDERER=cpu`) the world goes to the GPU, and the log says so
once (`renderer: MERCS_TEXTURES=remade switches the world to the GPU world
renderer ...`). The CPU stage stays the original's look. Under the nearest
fetch the GPU world draws and the remade textures still are not (the
log says so, as before), and the software renderer draws the stage.

**Every reader that meant the stage now says so**: the workspace's tests
pin what they draw (the Graphics row's child test removes the texture and
mips levers), `tools/perf/baseline.py`'s defaults name the build's new
defaults, and the coordinator's check script pins both levers.

**Measured** on `sig2scn1`'s `--selftest` (the Catapult, 1920x1080, the
remade Mechs, B1's preset levers), compared in RGB against the frozen base
(`base-wave3a.exe`, wave 2's code); the frames are on the share under
`imports/remake/world/f3b/frames-1/`.

- **With both levers pinned to the old defaults**
  (`MERCS_WORLD_RENDERER=cpu MERCS_TEXTURE_MIPS=off`) every frame is the
  base's to the pixel, under both presets; so are the GPU world pinned
  (`gpu`, `off`) under both presets. 13 frames each, 0 pixels.
- **The new defaults are the old levers**: Enhanced with nothing pinned
  equals the base with `MERCS_WORLD_RENDERER=gpu MERCS_TEXTURE_MIPS=on`, and
  Classic with nothing pinned equals the base's GPU world (the nearest fetch
  takes no mips), with ground detail off and on (`MERCS_RELIEF=1`): 0 pixels.
- **The remade textures' switch**: `MERCS_TEXTURES=remade` with
  `MERCS_WORLD_RENDERER=cpu` draws what the base drew with `gpu`, the same
  19 materials dressed, 0 pixels, and says so once.
- **The Classic default against the base's stage** (pixels that differ at
  all / by more than 8 levels in a channel, of 2,073,600; F2's tolerance is
  0.2% over 8):

  | frame | differ | over 8 | share over 8 |
  | --- | ---: | ---: | ---: |
  | Chase | 3,003 | 1,449 | 0.070% |
  | Cockpit | 1,519 | 432 | 0.021% |
  | CockpitPitched | 3,120 | 1,640 | 0.079% |
  | the shell's spike | 1,332 | 270 | 0.013% |

  The software frames, the cockpit screens and the menus do not move. The
  worst, 0.079%, is F2b's own figure for this map under Classic.
- **The Enhanced default against the base's stage** moves by the mips, as
  F4 measured them: 1.18%, 1.20%, 0.58% and 0.73% of the four hardware
  frames over 8 levels (24,485, 24,832, 11,989 and 15,167 pixels).
- The must-differ control, the base's Enhanced stage against
  `MERCS_TEXTURE_FILTER=nearest`: 4,260,026 pixels over the 13 frames.

### 11. N04: a point light reaches a remade sheet's whole mesh (Proposed)

**The fault the owner flew.** "Strange geometric shadows casting on the
sides of the slopes on sig2" (wave 3 review). From fixed cameras, holding
everything else still, the hard lit/unlit border on SIG2's remade canyon
walls stays with the sheets' smooth normals flat, with the steep materials
off, with the sheet levels off and with the original textures, and goes with
`MERCS_LIGHTS=off`. The debug channels (`MERCS_SHADING_DEBUG`) show a smooth
geometric normal across the border and a light term that steps along
triangle edges: the frame's dynamic point lights (impact lights, colour
`(0.6, 0.6, 0.2)`, a box of half side 200 m with no falloff) are tested
against each face's centre, as the stage tests them, so on a 216,000-triangle
sheet a box-shaped patch is lit and the rest is not. The project draws no
shadow map for the world (none of `world.wgsl`, `terrain_ground.wgsl`,
`slope_materials.wgsl` has a shadow term); the "shadow" is the unlit side of
a light's box.

**The original's rule** (dynamic lighting,
*The box gates a mesh, not a face*): the box is asked once per mesh whether
it holds any vertex, and a mesh it reaches is lit at every vertex by the
positive cosine, with no box of its own.

**Under the Enhanced variant, a remade sheet's draw is gated by its mesh.**
`hardware/light_gate.rs` keeps the box of every 64 consecutive faces as
uploaded (never across two coordinate origins) and of every 64 such boxes,
and `record_world` marks the lights whose box meets one of a draw's boxes,
placed by the draw's rows, in a mask on the draw's record (`Draw.gate`, one
more vec4: the record is 80 bytes). The shader lights such a draw by every
marked light by the positive cosine, with no box test: per fragment, at its
own place and normal turned to the eye, where the fragment lights itself (a
material, after its maps, or smooth sheet normals); at the face's centre and
plane where the face's flat light is drawn (flat sheet normals, no material). A draw is a remade sheet's when its morph is at
least one (a sheet with levels or smooth normals); every other draw, and
every draw under Classic's nearest variant, carries an empty gate and keeps
the stage's per-face box to the bit.

- **The lever**: `MERCS_LIGHT_GATE=mesh|face`, default `mesh`; `face`
  restores the launch base to the pixel. The review launcher pins it
  (`-LightGate`), with `-Lights` (`MERCS_LIGHTS`) and `-ShadingDebug`.
- **What it costs, counted**: no pass, no draw and no copy is added. Per
  frame and view, for each remade sheet draw and each light, at most one
  test per 4,096 faces of the draw's level and, where one meets the light,
  up to 64 more; a light far from the sheet is turned away by the first
  tests. The draw records grow by 16 bytes each.
- **The consequence the owner should judge**: one impact near a sheet lights
  all of it, kilometres of canyon wall at once, as the original's mesh rule
  would; with several lights the wall clamps at full light. A neighbouring
  sheet no box reaches stays unlit, so a seam can show at a sheet border.
- **Not changed**: Classic (its nearest variant never gates), the CPU stage,
  archive geometry including original sheets, whose large faces still switch
  whole (until wave 5: section 13), remade structures, props and Mechs, and the ground, which takes the
  floor's one dynamic term as before.
- **The register**: [divergences-from-the-original.md](../divergences-from-the-original.md),
  *N04: a point light's box gates a remade sheet's mesh, not each face*.

### 12. N18: modern shadows under Enhanced (Proposed; an owner-approved departure)

**The owner's decision** (wave 4, on N08's finding that the draped footprint
shadows cost 2.1 ms of the CPU's frame under the remade sheets): "I'm
actually happy for us to remove the original game's shadow placement system
and replace it with a proper modern efficient shadow system instead."
Classic keeps the original's draped shadows; he confirmed it.

**What the original does, and what this project did.** The 16-bit build's
shadow (recovery) is an actor's upward
faces flattened *straight down* onto the one height its light-pool mark
carries, filled black at alpha 128, whatever the light; static objects
register a mark too, cast onto `Y = 0`, which this project never built.
This project drapes each corner on the support (`raster::Shadow::heights`,
`DrapeField`), a labelled divergence of its own. Nothing here changes
either under Classic. No new claim about the original is made: what follows
is a departure.

**The departure, under Enhanced on the GPU world.** A shadow map cast along
the mission's **key light**, `hardware/shadow_map.rs`,
`mercs_render::shadow`, `modern_shadows.rs`:

- **Once a frame, for every view.** The map is fitted to the views'
  enclosing cone (`views::enclosing_frustum`, the frame's own gather's), so
  a headset's two eyes read one map; it is drawn before the frame's render
  pass, in the same submission.
- **Fitted from the world-steady camera** (N18B): the fit takes the eye of
  `Client::steady_placement` (the camera with the hit jolt left out) and
  `modern_shadows::steady_cone`, the views' cone about that camera's axis
  with the jolt turned back off every view that carries it
  (`View::carries_jolt`: the desktop's, and a headset's under
  `MERCS_VR_JOLT=view`). Fitted about the jolted camera, a jolt widened a
  headset's cone (its eyes stay still while the axis turned), took the
  first cascade's texels from 7.75 to 8.5 units and moved every box, so
  the player's own shadow and the shadows beside the structures moved with
  the cockpit (34,844 pixels of an eye by more than two levels, at most 104).
  The frame's gather takes the same axis (`views::world_axis`), since its
  faces are the archive actors' casters. On the desktop the world moves
  with the jolt as the original's does, and its shadows stay where the
  world puts them. With nothing jolting both cameras are the frame's own,
  to the bit.
- **Cascades of spheres** (`ShadowFit`): the cone is split between 1 m and
  the shadows' reach (800 m by default) by the practical split (0.85 of the
  logarithmic), and each slice's cascade is the sphere about it, its radius
  rounded up to a sixteenth of its power of two. A sphere does not change
  as the head turns and the rounding holds it while a headset rolls, so the
  texels keep their size.
- **About the eye, not ahead of it** (N19; `ShadowSettings::shape`,
  `FitShape::Eye`): each cascade is the sphere about the frame's eye that
  reaches its far split (48, 153 and 800 m), not the sphere about its
  slice of the cone. N18's sphere stood ahead of the eye along the cone's
  axis, so its centre swung round the eye as the head turned and a world
  point changed cascade with the view alone, 8 cm texels to 26 or 136 cm
  in a headset, with a filter and a lift off the surface as many times
  wider. A shadow thinner than the coarser cascade's lift went as the
  owner looked away and came back as he looked again: "some terrain
  shadows popping in and out of existence depending on the angle from
  which they were viewed". Demonstrated with the camera held still and only
  the fit's cone turned (a temporary instrument): a bunker's shadow on its
  neighbour at about 80 m went with the cone turned 180 degrees and came
  back at 0 (`n19/01-fitturn-standin`). About the eye a point's cascade is
  set by where it stands from the eye and never by where the eye looks
  (`a_turned_view_moves_no_world_points_shadow`, and on the GPU
  `a_turned_view_changes_no_shadow_on_the_ground`, each with N18's fit as
  the failing control), and the spheres are smaller than N18's for a
  headset's wide cone (texels 4.8, 15 and 80 cm against 8, 26 and 136), so
  the far cascade reaches fewer casters. What it gives up: N18's first
  cascade reached up to 127 m straight ahead at 8 cm; now 48 to 153 m is
  read at 15 cm, ahead or aside alike. `MERCS_SHADOW_FIT=view` keeps N18's
  fit, the control.
- **The far cascade every other frame, the default since the owner's Q74**
  (N19; `ShadowFit::keep_held`, `MERCS_SHADOW_REFRESH=2`, his "On please"
  on 2026-10-12; 1 draws it every frame, the default until then): the last
  cascade
  (153 to 800 m) is drawn on one frame and read again on the next from the
  layer its device still holds (`Device::held_shadow_layer`), its matrix
  the held cascade's so a world point reads where the layer put it. A layer
  is read again only on the device that drew it, along the same light, at
  the same radius, one frame old and with its centre within a 32nd of its
  radius of the fresh one's; otherwise it is drawn. The near two cascades,
  where a Mech's shadow is read closely, are drawn every frame. What it
  gives up: past 153 m a moving caster's shadow is a frame behind on every
  other frame, a running Mech's 28 cm at 90 Hz, under three pixels of a
  headset's eye at that distance. Measured on the stand-in (instrument
  `MERCS_SHADOW_SKIP_CASCADES`, not kept), the far cascade was half of the
  map's GPU time (0.25 of 0.48 ms) and the most of its ground tiles' CPU.
  Measured with it on: the map's row alternates 0.47 and 0.23 ms, a mean of
  0.35, and the CPU's ground tiles fall from 0.24 to 0.17 ms; but a frame
  that draws the cascade costs what it did, so the worst frames, which a
  held 90 Hz needs under budget, do not move. And a held layer carries the
  casters of the composition that drew it: the stand-in test
  `the_world_stays_put_as_the_head_turns`, which draws a pair of eyes and
  then one eye on the same device, differs in 8,303 pixels of an eye with
  it on and passes with it off. So it stays off by default, a lever for
  the owner to try.
- **Snapped to its texels**: each sphere's centre is moved across the light
  to a whole number of texels from the world's origin, in `f64` along the
  light's axes, so a world point keeps its texel from frame to frame and the
  edge does not crawl as the head moves (`the_map_does_not_swim_as_the_eye_moves`).
- **Long towards the light**: each box reaches 4 km past its sphere towards
  the light, so a tall caster outside the slice still shadows it.
- **Casters**, each path through its own vertex stage, depth alone, with a
  slope-scaled bias, both faces: the world's structures, remade world
  assets and sheets (`vs_shadow`; a keyed face through its cut-out,
  `fs_shadow_keyed`), gathered for each cascade from the gather's own
  bookkeeping (a destroyed object's form, a carried object's place) with
  every remade run outside the cascade left out; the ground relief, the
  tiles each cascade reaches; the remade Mechs, the player's whole body among
  them from the cockpit too; the stage's own faces (the archive's vehicles
  and Mechs), fanned on the CPU about the eye; and the props, through their
  coverage and cut-out (`fs_shadow`), into the first cascade only
  (`MERCS_SHADOW_PROPS`), a choice of cost; past that, in every cascade's
  box, the props' cheap far casters (G7, *Props cast further out*, below).
- **Receivers**: the resident world, the remade Mechs, the ground relief and
  the props read the map in their frame block's `ShadowTerms`
  (`shadow_receive.wgsl`, appended to each shader) at bindings 14 and 15 of
  their group 0; the stage's lit faces are found again in the world from
  their pixel and view depth by the view's inverse (`device.wgsl`,
  `stage_place`), their normal from its gradients. A fragment reads the
  first cascade that holds it, blended into the next over its outer fifth,
  by nine bilinear comparisons in a tent (a 4×4-texel footprint, radius
  `MERCS_SHADOW_SOFTNESS`), moved off its surface along its normal by more
  on a slope to the light; the shadows fade out over the last 15% of their
  reach. The fog is applied after, as to everything lit.
- **The tent by four gathers** (N19; `shadow_map::gathers`,
  `MERCS_SHADOW_FILTER=gather|taps`): the same tent, read as four gathered
  comparisons of its 4x4 texels (`textureGatherCompare`), each texel
  weighted as the nine taps weigh it, `(1 - f, 2 - f, 1 + f, f) / 4` along
  each axis. Attributed on the stand-in (background-load, a temporary
  instrument that changed only the taps): one bilinear comparison cost the
  receivers about 0.15 ms of a frame, two, four or nine cost 1.3 to 1.5 ms
  alike, and the four gathers 0.15 to 0.2, so the cost was in reading more
  than one bilinear comparison, not in the filter's width. The gathers are
  laid out for a tent of one texel's radius: `MERCS_SHADOW_SOFTNESS` other
  than 1, or `taps`, keeps the nine comparisons (the control).
- **Only the key light's share is taken away.** A fragment in shadow keeps
  its ambient, the fill (the second authored light), every point light and
  what glows. Where a shader lights a fragment itself, the key's term is
  taken out of the sum (`key_share`); where the light was summed at the
  vertices (a flat face, a texel lit by its face's intensity), the colour is
  scaled by what is left of that light (`shadow_ratio`).
- **Authored nights keep their moon's shadow** rather than switching
  shadows off: the shadow removes the key's own term, so a night's moon of
  0.08 casts one about a tenth as deep as a day's sun, by the mission's own
  numbers and with no threshold of this project's (`bet2scn1`'s key is
  `[0.078, 0.078, 0.216]` against `sig2scn1`'s `[1.0, 1.0, 0.784]`; the five
  scenes reviewed all light by the same direction, `(-1, -1, 0)`). A
  mission whose first authored light is a point light casts nothing; none
  of the 79 authored records has one (L1's census).
- **The drape does not run at all**: with modern shadows on no view builds a
  draped shadow, so the support is asked nothing for one.
- **Where it is not drawn, the flight keeps the draped shadows**: Classic
  (by default), the CPU world (the reference stays the stage's), the software
  renderer, and any look whose world is not the `enhanced` variant (the
  nearest fetch). The log says which, once.
- **The cockpit interior in the world's shadow** (G7; the owner's Q72 of
  wave 4, "Yes", and 2026-10-13: "If a player has their mech standing in
  the shadow of a building, their cockpit will still be illuminated by the
  environmental light source as if they were not standing in shadow
  currently"; `MERCS_COCKPIT_SHADOW=world|off`, `world` by default). Until
  G7 the interior's sun went by its own shadow tiles alone (ADR 0044: the
  struts and the frame round the canopy, tile 0), so a Mech in a building's
  shadow kept sunlit patches on its dash. Now the interior reads the
  world's map too, **per fragment**, and the key light's share of its light
  (the lambert term and the highlight, under the authored lights or the
  legacy law) is taken away by what the map hides, as every world receiver
  takes it: its ambient, its fill, the point lights, its own lamps, the
  lightning's flash (W7 lifts the ambient) and what it mirrors stay. **The
  interior must not shadow itself through the map**, and it sits inside
  the player's whole remade body, which casts into the map from the
  cockpit too. So each fragment reads the map at its place moved towards
  the light by a **lift** (`ShadowFit::cockpit_lift`, carried in the view's
  `ShadowTerms`, the ambient's fourth lane): a move along the light keeps
  the texel and changes only the depth compared, so the shadow's edge
  crosses the interior exactly where it crosses the world, and only what
  stands farther towards the light than the lift can hide the sun. The
  lift is the body's reach towards the light from the eye
  (`remake_mission::Mission::body_reach`, the package's vertices at rest
  about the chassis's authored eye, taken over every heading, so one
  number a mission that does not change as the Mech turns or walks: the
  Catapult's under `sig2scn1`'s and `bet1scn1`'s key light, 7.51 m) plus
  3.1 m (`COCKPIT_LIFT_MARGIN`: the interior's own reach about the eye,
  2.1 m, and a metre for the walk, the arms' and torso's turns and the
  head's lean): 10.61 m. What it gives up: a caster nearer the cockpit than
  that along the light (a wall a few metres away towards the sun, a Mech
  alongside) does not darken it. Why per fragment and not a few samples at
  the canopy: a sample at the canopy is inside the same body and needs the
  same lift, and a handful of them would switch the whole dash at once
  instead of letting the edge cross it; per fragment it costs one shadow
  read a shaded interior fragment (the four gathered comparisons of N19's
  tent; the interior's depth pass shades each pixel once), no pass, no
  draw, and 368 bytes more of its frame block. Both eyes read the one map
  at the same world points, so they agree; the map is snapped and its
  first cascade is drawn every frame, so the edge does not crawl or
  flicker. Under a hit jolt the interior is read about the eye it is drawn
  about (the jolted cockpit's), so the shadow rides the dash by the jolt's
  few centimetres. Classic's draped path is unchanged: no map, the
  interior's own tiles alone, the footprint shadows on the ground.
- **Props cast further out** (G7; the owner, 2026-10-13: "Shadows for
  detail props only show when they're close to the player, we have have
  less detailed shadows for those objects out to much further distances I
  think, and for other objects in general as well";
  `MERCS_SHADOW_FAR=on|off`, `on` by default; `dressing::far_casters`).
  The census (below) found the props the one class cut short: everything
  else already casts into every cascade its box reaches. Past the
  full-detail props (`MERCS_SHADOW_PROPS`, the first cascade's 48 m), every
  cascade's box takes a **cheap caster a copy**: a tree's card (its
  impostor, cut out by its alpha), turned about the vertical to face the
  light rather than the eye, so its shadow is the tree's side silhouette
  and never turns as the eye moves; any other prop's last mesh level; no
  wind and no morph, so a far shadow holds still. **Only what the
  cascade's texels resolve**: a copy whose drawn height spans at least
  four texels (`MIN_TEXELS`: 19 cm in the first cascade, 60 cm in the
  second, 3.2 m in the third at 4.8, 15 and 80 cm a texel), and never the
  grass (tufts a few texels at best, hundreds of thousands of them). A copy
  the full-detail props already drew into the cascade is left to them. The
  choice is by where a copy stands against the cascade's box and the eye,
  never by where a view looks (N19's rule; `a_turned_view_records_the_same_casters`
  holds the casters by cascade and path the same as one view turns about
  one eye, and its control, `MERCS_SHADOW_FIT=view`, fails it).
- **Not yet reached by the map**: the HUD's view panes, the radar's plan
  and the image enhancement view, which draw no shadows under modern
  shadows (the drape runs nowhere); and the stage's translucent faces,
  which neither cast nor receive.

**The lever**: `MERCS_SHADOWS=modern|draped|off`, unset (or the old `on`)
choosing by the preset: modern under Enhanced and Custom, draped under
Classic. `draped` under Enhanced is the control: the launch base's frame to
the pixel. `off` is the original's option off, as before. The map's shape:
`MERCS_SHADOW_CASCADES` (1 to 4, 3), `MERCS_SHADOW_SIZE` (texels a side,
2048), `MERCS_SHADOW_DISTANCE` (metres, 800), `MERCS_SHADOW_SPLIT` (0.85),
`MERCS_SHADOW_SOFTNESS` (texels, 1), `MERCS_SHADOW_PROPS` (cascades, 1);
`MERCS_SHADOW_PROFILE=1` prints the casters' CPU time. The review launcher
takes `-Shadows`. N19's: `MERCS_SHADOW_FIT=eye|view` (eye),
`MERCS_SHADOW_REFRESH` (frames between the far cascade's redraws, 1 to 4,
2) and `MERCS_SHADOW_FILTER=gather|taps` (gather). All three at N18's
(`view`, `1`, `taps`) draw N18's frame to the pixel. G7's:
`MERCS_COCKPIT_SHADOW=world|off` (world) and `MERCS_SHADOW_FAR=on|off`
(on), both `off` the launch base's frame to the pixel, and the launcher's
`-CockpitShadow` and `-ShadowFar`; `MERCS_SHADOW_CENSUS=1` says every
frame's casters by cascade and path, and the props' by layer.

**What it costs, and why three cascades of 2048.** One map a frame (a
depth-only render pass a cascade, in the frame's first submission),
whatever the views; the world's receivers add nine
comparisons a fragment. Interleaved A/B on the stand-in at 2364x2364 an
eye, sig2scn1, ground detail 1, three rounds each, labelled
background-load engineering figures (the machine's load 7 to 57%, recorded
per run): GPU busy p50 5.2-5.4 ms draped; 5.8-6.3 with one fitted map;
6.0 with two cascades; 6.4-6.7 with three; 6.4-6.8 with three of 4096;
6.5-7.2 with four. The map's own GPU row is 0.41, 0.61, 0.79-0.85, 0.96-1.00
and 0.96-1.01 ms. The texels the fit gives a headset's cone (each eye's
field about 50 degrees off its axis): one map 136 cm; two cascades 14 cm
and 136 cm; three 8, 26 and 136 cm. Three is the choice: a single map
blurs a Mech's shadow into a blob near the eye, two leave everything past
84 m at 1.4 m a texel, and four or 4096 cost a further 0.2 ms for no
visible gain at the fog's reach. The CPU's part (`MERCS_SHADOW_PROFILE`):
about 0.5 ms a frame recording every cascade's casters (the props' cell
walk 0.2, the ground's tiles 0.2, the rest under 0.1), against the drape's
0.5 ms of support queries it replaces (N08, after `SupportSurface::local`).
GPU busy p95 stays under 8.5 ms in every variant, inside the plan's 9 ms.
The counts and the full figures are in the N18 report.

**What it costs after N19.** Interleaved A/B on the stand-in at 2364x2364
an eye, sig2scn1, ground detail 20 (recipe 3), the sway head, three rounds
each, background-load engineering figures (the machine's load 4 to 16% at
each start, recorded per run; another worker's GPU runs interleaved
between ours, never during), means over the rounds, mean and p95 of each
run: GPU busy 5.05 / 5.58 ms draped, 7.28 / 7.85 with N18's shadows
(`MERCS_SHADOW_FIT=view`, `MERCS_SHADOW_FILTER=taps`), 5.67 / 6.25 with
N19's. So modern shadows' GPU cost on the stand-in falls from 2.2 ms to
0.6: the map's row 0.68 to 0.47 ms (the fit about the eye: the far cascade's
box 819 m rather than 1,393 m, the first frame's world triangles 1.92 to
1.33 million across the cascades) and the receivers, the world's row over
the draped one's, 1.5 to 0.14 ms (the gathers). On the CPU the shadows add
about 0.5 ms to the draped frame (the light and stage phase 0.83 to 1.18 ms,
the pass's recording 0.29 to 0.45), as under N18; the casters' recording
(`MERCS_SHADOW_PROFILE`) is about 0.5 ms, the ground's tiles 0.24 and the
props' cells 0.18 of it. The owner's headset rows were about 1.8 times the
stand-in's for the map (1.21 ms against 0.68), so his flight A should
expect about 1 ms of shadows rather than 2.7. The figures are in
`n19/12-final2/ab` on the share; the attribution runs in `n19/04-ab-attrib`
and `n19/07-ab-hold-filter`.

**G7's census, and what its casters add** (counts, `MERCS_SHADOW_CENSUS=1`;
self-test frames at relief 20 with the props on, every cascade drawn,
`g7/08-census-*` on the share; timings are the coordinator's). Which
cascades each class casts into: the world's structures, remade world
assets and sheets, every cascade whose box they reach (`box_in`); the
ground relief, the tiles each cascade reaches; the remade Mechs and the
stage's faces (the archive's vehicles, Mechs and wrecks), every cascade
within 25 and 10 m of its box; **the props alone stopped at the first
cascade** (48 m), each at the view's level, the trees and kept snags among
them. Triangles a frame by cascade (0, 1, 2), before (`MERCS_SHADOW_FAR=off`,
the base's) and after:

| Frame | World | Ground | Remade Mechs | Props before | Props after (far casters' copies) |
| --- | --- | --- | --- | --- | --- |
| `sig2scn1` start, the Mech's eye | 282,767 / 467,079 / 576,920 | 0 / 4,096 / 173,056 | 40,012 each | 0 / 0 / 0 | 0 / 2 / 234 (1 tree; 117 trees) |
| `sig2scn1`, 60 m up | 427,018 / 427,018 / 967,528 | 1,536 / 11,264 / 191,488 | 0 / 0 / 40,012 | 0 / 0 / 0 | 0 / 1,342 / 208 (7 trees, 38 shrubs, 9 rocks; 104 trees) |
| `bet1scn1` start, the Mech's eye | 0 / 0 / 1,380 | 3,584 / 16,384 / 186,880 | 40,012 each | 18 / 0 / 0 | 34 / 1,130 / 1,162 (37 trees, 51 shrubs, 3 rocks; 581 trees) |
| `bet1scn1`, a Mech's eye height by trees | 0 / 0 / 1,380 | 4,608 / 20,992 / 188,416 | 0 / 0 / 40,012 | 7,500 / 0 / 0 | 7,522 / 2,270 / 1,100 (11 trees; 31 trees, 83 shrubs, 11 rocks; 550 trees) |
| `bet1scn1`, 60 m up | 0 / 0 / 1,380 | 1,536 / 15,360 / 184,320 | 0 / 40,012 / 40,012 | 0 / 0 / 0 | 32 / 1,996 / 994 (2 shrubs; 30 trees, 66 shrubs, 11 rocks; 497 trees) |

So the far casters add 0.2 to 4.5 thousand triangles a frame against the
map's 0.3 to 2.1 million, and one to three instanced draws a cascade (a
call a mesh a layer: 1 to 6 calls a cascade before, 2 to 6 after); no
pass. A tree's card is 2 triangles, a shrub's last level 16, a rock's 80.
On the CPU they walk the dressing's cells each cascade draws (the grass's
skipped whole), as the first cascade's props already did.

**Questions for the owner**:
- Does the shadow's depth and softness read right in the headset (try
  `MERCS_SHADOW_SOFTNESS=2` for softer, `MERCS_SHADOW_DISTANCE=500` or
  `1200` for a shorter or longer reach)?
- Keep authored nights' faint moon shadows, or switch shadows off at
  night (a rule this project would have to invent)?
- Should the cockpit interior's sun also go dark in the world's shadow?
  Answered "Yes" (wave 4's Q72, again 2026-10-13); built by G7, above.
- Should modern shadows come to Classic too (the project's rule keeps the
  recovered draped shadows there)?

- **The register**: [divergences-from-the-original.md](../divergences-from-the-original.md),
  *N18: modern shadows under Enhanced, from the key light*.

### 13. D5: the archive's geometry gated by its mesh too, and every point light one-sided (Proposed; section number a placeholder)

**The owner's answers** (wave 4 review, 2026-10-12): Q9, "Should the same
mesh gate also apply to archive geometry under Enhanced?", "Yes it should";
Q10, "Move the stage to one-sided as well."

**Measured first** (wave 5, D5), because the falloff (ADR 0052) had since
taken a light to nothing at its radius. From N04's cameras with five lit
impacts staged at the wall (`MERCS_REVIEW_IMPACTS`), the Enhanced GPU world
with the ground detail off (the original sheets), `MERCS_SHADING_DEBUG=light`
against `MERCS_LIGHTS=off`:

- Under the box, the original sheets' faces (SIG2's canyon placements
  `SIG2ARE1#85` to `#97`, 1,592 archive faces over 50 m, the widest 714 m)
  switch whole at a box's edge, as N04 found.
- Under the falloff the textured faces with a material are lit per
  fragment and fall smoothly to nothing: no box edge shows on them. What
  still lit or went out whole was the faces the vertex stage lights (a flat
  face, or an image with no material): a long road strip lit along its whole
  length by a light near its centre. In that view the light stood behind the
  strip, so the stage's two-sided cosine lit it, and with Q10 it is unlit;
  but the vertex stage weighs a light once, at the face's centre, so a light
  in front of such a face lights it whole the same way (read from the
  shader, not staged).
- Under the owner's flight settings (`MERCS_WORLD_ASSETS_SHEETS=relief`,
  relief 20) the archive still draws 2,117 of SIG2's 4,584 world faces (the
  other 2,467 are drawn remade); their census and the gate's figures are in
  the D5 report.

**So both are built.** (1) **Every ordinary draw is gated** under the
Enhanced variant (`light_gate.rs`, the draw's word `z`): a draw never spans
two of the world's chunks (a placement, or a run no placement claims), so
its mesh is a placement's; the shader lights a face the vertex stage lit by
the marked lights **per fragment** (`ordinary_light` in `world.wgsl`), from
the face's fixed light carried in a flat varying, by the positive cosine to
its normal turned to the eye, under the falloff by the fragment's own
distance, under the box with no box of its own (the original's mesh rule);
a face with a material was already lit per fragment and now takes the mask
in place of the per-face box. The floor keeps the stage's own term (the
original's ground law takes no dynamic light). A run no placement claims
that spans several models is gated as one mesh: under the box it lights
all of it, under the falloff the sphere bounds it. (2) **One-sided**: every
point-light term, the stage's (`raster::PointLight::term`) and each shader
path's, takes the positive cosine, in both presets, as both builds do
(dynamic lighting, *One-sided
in both builds*); a correction, not a departure, so it has no lever.

- **The lever**: `MERCS_LIGHT_GATE=mesh` (the default: the remade sheets and
  every ordinary draw), `sheets` (N04's gate alone, the control for this
  section's), `face` (none). The review launcher's `-LightGate` takes all
  three.
- **What it costs, counted**: no pass, no draw, no copy. One flat `vec3`
  varying more. Per frame and view, for each ordinary draw and each light,
  the gate's block tests. The D5 shading review on `sig2scn1`, 13 lights
  (`MERCS_LIGHT_GATE_STATS=1`): with the ground detail off, 12 gated draws
  and 180 box tests a view, against 0 and 0 under `sheets`; under the
  owner's flight settings (relief 20), 13 gated draws and 450 box tests a
  view, against 2 and 254.
- **Not changed**: Classic (its nearest variant never gates), the CPU stage
  (per face, now one-sided), the floor, the remade Mechs and props, and the
  stand-in key light's `abs`, which the owner's answer did not cover (a
  question for him in the D5 report).
- **The register**: [divergences-from-the-original.md](../divergences-from-the-original.md),
  *D5: the archive's geometry gated by its mesh under Enhanced*.

## Consequences

- F4 (materials and mips), F5 (multi-view, for VR) and F6 (instancing and
  the terrain hook) build on the resident path; the stage is not extended.
  The fan is cut once a face a frame (F2b); under Enhanced no face takes it.
- **Any change to the stage's look needs the same change on the GPU path**,
  or the two drift apart. `--probe world` and F2's GPU tests catch it.
- DrawStats and the profile's face counts no longer count the faces the
  device draws.
- Rows of the GPU timers: the resident world is charged to *world: fans*,
  as the stage's fans were (B1).

## The plumbing, built

`graphics_settings::WorldRenderer` and the `world_renderer` field (a file
without it takes the default); `graphics_settings::world_renderer()`, the
lever over the page; `resident_world::requested()` reading it; the Options
row (`menu_pages.rs`) and its test (`campaign.rs`,
`graphics_row_tests`), which clicks CPU and GPU and reads the file back;
`--probe world`; `tools/perf/baseline.py --world-renderer`; this ADR; the
divergences entry.

F2b: `hardware/world_fan.wgsl` and `Hardware::encode_world_fans` (one
line in `hardware.rs`'s `encode_pass`, ahead of the render pass, inside the
GPU timers' *world: fans* row); `mercs_campaign::ruleset::WorldFan` and
`Presentation::world_fan`, `RULE` version 13 (`save.rs`, the fixture's
fingerprint repinned); `Overrides::world_fan`, `resolve` and
`Shell::set_world_fan` (`mercs-shell`); `campaign::overrides_from`'s
`MERCS_WORLD_FAN` and its test; `resident_world::{FAN_LEVER, lever_fan,
set_career_fan, fan}`, set where a mission is built (`main.rs`, beside
`remake::set_career_models`); the Presentation page's switch
(`menu_pages.rs`); `--probe world` holding the original's fan to F2's
tolerance and printing the faces'; `baseline.py --world-fan` and
`MERCS_WORLD_FAN=original` in `gpu_passes.PRESETS["classic"]`; ADR 0019's
table; the divergences entry.

F5: `crates/mercs-client/src/views.rs` (`View`, `Lens`, `off_axis`,
`frame_views` and the `MERCS_VIEWS` preview, `eye_views`, `Pose`,
`enclosing_frustum`, and the archive test); `compose_world_views`,
`compose_world_view`, `interior_parts` and `Client::world_through`
(`main.rs`), `compose_world` its desktop view and `compose_hardware` taking
`views::frame_views`; `hardware/views.rs` (`Hardware::copy_view`, the
device and queue for a caller's textures, and the multiview measurement),
registered in `hardware.rs`; `baseline.py --views`. No divergences entry:
nothing the original draws changes.

F4: `hardware/image_look.rs` (the look, its levers, `mip_chain`, the
`enhanced` shader variants) and `hardware/world_materials.rs` (the slots,
the registry, the test lever, F4's GPU tests); the `enhanced` blocks in
`device.wgsl` and `hardware/world.wgsl`; in `hardware.rs` the device's
`look` (in place of its `filter`), its sampler, shader and image uploads;
in `hardware/world.rs` `Upload::keys`, the shader and the third bind group;
`resident_world::image_keys`; the remade Mechs' frame word
(`remade.rs`, `remade.wgsl`); the client's `mercs-texgen` edge and the
architecture test; `baseline.py --texture-mips --light-space`; the two
divergences entries.

F3b: `graphics_settings`'s `DEFAULT_WORLD_RENDERER` (GPU), `TextureMips` and
the `texture_mips` field, `SETTINGS_VERSION` and the `version` field,
`Graphics::{inherits_the_stage, choose_world_renderer, settled}`,
`MIGRATE_INHERITED_STAGE`, and `activate` handing the mips over and saying
when a file inherits the stage; `image_look::{DEFAULT_MIPS,
set_machine_mips, mips_word}` under `Look::from_env`;
`resident_world::{requested, drawn_by_gpu}` (the remade textures' switch)
and `textures::stage_draws`'s guard; the Graphics page's *Mip-maps* row, the
World renderer row's choice and the inherited note (`menu_pages.rs`); the
row tests (`campaign.rs`, `graphics_row_tests`: the mips row clicked, an
inherited stage at an interactive start) and `--selftest-shell`'s
`shell-options-graphics-rows.png`; `baseline.py`'s defaults and its
resident check under the remade textures; the divergences entries
updated.

## Questions for the owner (F3b, open)

1. **A saved `"cpu"` from before the GPU default** (section 10): keep it
   (today: the stage stays, the log and the page say the default moved), or
   migrate it once to the GPU world (`MIGRATE_INHERITED_STAGE`, one
   constant)? Your own machine's file names `"gpu"`, so it is not affected.
2. **Mips and a Classic career**: the filter is this machine's, so a
   Classic career flown with the linear filter takes mips as it takes the
   filter. Should a Classic career fetch nearest (and so take no mips)
   whatever the machine says? That would make the filter follow the preset,
   which today it does not (`campaign::Overrides::presentation`).
3. **The remade textures over an explicit `MERCS_WORLD_RENDERER=cpu`**:
   they switch the GPU world on whether the stage was chosen on the row or
   by the lever. Right, or should the lever keep the stage (and the
   originals)?

## Questions for the owner (F4, answered at wave 2's review)

Answered 2026-10-03, kept for the record: 1, mips on by default under
Enhanced with a Graphics row (section 10); 2, linear light off, kept as a
lever; 3, the remade textures switch the GPU world on (section 10); 4,
emission yes (ADR 0047).

1. **Mips**: fly `MERCS_TEXTURE_MIPS=on` (and `trilinear`) against off, on
   distant ground and facades. If they are right, on by default under the
   linear filter? And should they become a Graphics row beside the texture
   filter (a machine setting) or a Presentation entry (ADR 0019)?
2. **Linear light**: fly `MERCS_LIGHT_SPACE=linear`. With the light's terms
   unchanged the scene reads lighter and flatter; is that a look to keep, to
   tune (an ambient or exposure term, which would be a further departure),
   or to drop? It is complete only on the GPU world renderer.
3. **Enhanced textures need the GPU world renderer** (T4): the CPU stage
   lights a face once and can take a material's albedo and emission but not
   its normal or ORM maps. Should the Enhanced textures option require the
   GPU world renderer (and switch it on), or draw albedo-only on the CPU
   stage?
4. **Emission** (ADR 0047, question 5, still open): the slot exists and
   binds nothing; T4 binds one if the answer is yes.

## Questions for the owner (wave 1)

Answered 2026-10-03 (see the status above); kept for the record.

1. **The default.** The plan said GPU once F2's diffs pass. It stays CPU,
   because the GPU path measures dearer (section 5). Agreed, until the fan
   rerun is made cheap (one per face a frame rather than one per fragment)?
   The alternative is GPU now, accepting about 5 ms of GPU time at 4K. That
   is within your 4K-at-60 and 90 Hz targets, but it is headroom VR will
   want.
2. **F2's question, still open**: under Enhanced, should the GPU path keep
   each face's own two triangles, so a non-affine face's texels stay put as
   the frame's edge crosses it? The original's plugin re-fans from the
   clipped polygon's first corner, and both paths reproduce that now. Keeping
   the triangles would be a departure of its own (an ADR, a lever and an
   entry).
3. **The sporadic crash at start** (F2's report: about 1 to 4% of self-test
   launches, with either renderer, and at F1's tip). It is not the GPU
   path's, but a crash dump would settle it. May a session set WER
   LocalDumps for `mercs-client.exe` on this machine?
