# ADR 0223: The remade world's meshes are drawn from shared corners

- Status: **On by default under Enhanced, on the branch** (2026-12-03; the owner's words of
  2026-12-02: "The rounding-level difference is acceptable" and "Enhanced everywhere once the
  archive suites pass"; they passed on the branch on 2026-12-03, *The archive suites* below, and
  the merge into `main` waits for his word). Built 2026-12-02 (branch
  `fleet/mesh-path`, from `fleet/android` at `9c4f7753`, `main` taken in at `bafd623c`).
  `MERCS_WORLD_MESH=faces` (or `off`) draws the remade sheets and structures by the faces' path,
  as before, and the faces' shader text is unchanged either way. **The world's depth prepass is
  off by default on Android** from the same day (his word; *What it measures*, the phone).
  **Unflown. Timed on the phone, the GTX 960 and the desktop.** No `RULE`, nothing in the
  simulation changes.
- The owner's words (2026-12-02): "This brief comes as a result of realizing that the world
  renderer as written is very inefficient and not following modern best-practice. This is what I
  would like to fix. If this same logic also applies to how the mechs are drawn, or any other part
  of the renderer, you are welcome to also include refactoring of those parts of the engine within
  your scope of work as well. I want to ensure that our renderer is as efficient as it can be
  before we move ahead with the next phase of work on the remade world sheets."
- The brief: project notes.

## Context

The world renderer (`hardware/world.rs`, `world.wgsl`) was built for the original's polygons. A
face's data lives in each of its corners: its flat light, its centre, its word, its texel map,
100 bytes a corner. No two triangles share a corner, and a remade sheet's morph reads its
triangle's other corners from the vertex buffer bound a second time as storage.

For the archive's faces that costs nothing (sig2scn1's own world is 1.5 MB). The remade sheets and
structures went through the same path, a triangle a face. On sig2scn1 that is 9.7 million corners,
974 MB resident, the vertex stage run three times a triangle with fifteen flat varyings out. The
phone's frame there is 39.5 ms against 14.5 with the original's world, and scaling the pixels
down does not help (`docs/perf/MALI_REMADE_WORLD.md`, *Flown after the merge*).

## Decision

A second path for the remade meshes, in `hardware/world_mesh.rs` and `world_mesh.wgsl`. The
original's faces keep theirs.

### What the device holds

For each range of faces the upload names (`Upload::meshes`: a remade run, or one of a sheet's
levels), the same triangles in the same order, indexed, from corners held once.

- **Two streams.** A corner's place and its level's morph endpoint, two `vec3<f32>`, 24 bytes.
  The depth prepass and the shadow casters read nothing else. Its texels and normal with their
  endpoints, 40 bytes, in a second buffer that only the shaded pass binds. Arm's guidance for
  tile-based GPUs is to keep position apart from the rest, since the binning pass reads position
  alone.
- **Indices.** Three `u32` a face. A face of a mesh is a triangle at the same place in the list,
  so a range of faces is a range of indices (`mesh::pieces`) and the client's lists of levels,
  cells and sub-cells did not change.
- **Sharing by value.** Two triangles of a range share a corner when its sixteen words are the
  same to the bit (`mesh::Built::triangle`). A corner's values are the ones the faces' path gave
  it: the same placing in `f64` about the same origin, the same texels, the same smooth normals
  from the same closures. So the corners land where they did and the rasteriser covers the same
  pixels at the same depth. A texel seam, or two levels' morphs, stay two corners.
- **A level's corners are its own**, in the order its triangles first name them. A coarser level
  holds only the corners it keeps.

### What was a face's

- **The draw's.** The albedo, the damage level and what the texels take are one word. A mesh
  piece's record holds it in `flags.y` and `flags.z`, where a face draw's record holds its fan's
  slots. A textured face's word leaves its albedo out (its colour is its texels'), so a
  placement's pieces in several images say the same and share one record, written after the
  call's draws' records. The depth prepass and the casters, which read no image, then draw them
  as one where their indices run on, as they do a face draw's.
- **The fragment's.** The triangle's own plane is the cross of its place's screen derivatives,
  turned by `front_facing`. That is the normal the faces' path computed from the same three
  corners. The texel gradients for a material's normal map come from the same derivatives. The
  face's centre, which a point source of the authored lights and the box law read, is the
  fragment's own place.
- **The rasteriser's.** The back-face test is the pipeline's cull by winding. A remade face's
  normal is its winding's (`winding_normal`), so the two agree.
- **Interpolated.** A fragment's place and texels are ordinary varyings. The faces' path meets
  the pixel's ray with the face's plane instead, which a backdrop face a million units across
  needs and a sheet's triangle does not.

### The look's laws are the same text

The meshes' module is the Enhanced variant's text as the faces' module is handed it (after the
sheets' band, the cover and the mountains' look are patched in), with two function bodies replaced
(`fragment_at` returns the interpolated place, `planar_texels` the interpolated texels) and the
mesh section after it (`mesh::shader`). `fs_mesh` fills the `Varyings` a face's vertex stage would
have handed over and calls `shade_enhanced`. A change to the look's laws reaches both paths.

Nothing of the section is in the faces' modules. With the lever off no mesh module is made.

### A pass with a far distance, or without the back-face test

Enhanced's world pass has neither. Its builds are made with the world, so no flight waits on one.
A pass with a far distance (Classic's reach, the image enhancement view) takes builds with
`FAR_TEST`, which discard a triangle whose every corner lies past it, as the faces' vertex stage
drops such a face. A varying is 1 at a corner within the distance and 0 past it, so it is zero
across a triangle only where all three are past. Those builds, and the ones without the cull, are
made when a pass first asks.

### Only under the Enhanced variant

The plain variants (the nearest fetch, or the linear filter with no material and neither lever of
the look) have no normal in their varyings. Under them the ranges' faces go by their own corners,
as before.

## The brief's gate, "exact first"

The brief asked that the full-precision form draw the same frames to the byte. It cannot, and I
did not find a form that both shares corners and does.

The faces' fragment stage reads flat varyings: the triangle's plane, its first corner, its texel
map, its centre. A flat varying comes from one corner of the triangle, so that corner has to carry
the triangle's data, and a corner two triangles share cannot carry both. Giving every triangle a
corner of its own to carry it leaves about one corner a triangle (where a sheet needs half of
one), each as fat as before, and the morph would still need the other two corners. I judged that
not worth building: it is the old layout with a third of the copies.

What is exact is the geometry. In the GPU tests both paths cover the same pixels in every case,
none differing at an edge. What differs is the shading's inputs by rounding: an interpolated place
and texel pair against a ray met with a plane.

Measured on sig2scn1, three 1920x1080 stills of a self-test, the faces' path against the indexed
(two runs of the faces' path differ in no pixel):

| still | differ at all | by more than 3 levels | more than 8 | more than 24 | the most |
| --- | ---: | ---: | ---: | ---: | ---: |
| 6 s | 0.39 % | 9 pixels | 4 | 0 | 13 |
| 12 s | 1.07 % | 2,583 (0.12 %) | 1,013 | 52 | 35 |
| 18 s | 0.90 % | 404 (0.02 %) | 137 | 0 | 19 |

Nearly all of it is one level. The larger differences lie in rows along a structure's wall in the
12 s still. A wall seen level has a texel row's edge run along a pixel row, and the windows' mask
takes `floor(uv)`, so a rounding in `v` moves a whole row of pixels across the edge. The 1:1 crops
show the same wall.

So this is put to the owner as a look change with stills, as the brief asks of the compression
step.

## What it measures

All on sig2scn1's self-test (`--selftest sig2scn1 --mech catapult`, 20 s, 1920x1080, the cockpit),
the launcher's Enhanced environment with the remade world.

**What the device holds:**

| | the faces' path | indexed |
| --- | ---: | ---: |
| corners held | 9,735,301 | 2,576,214 |
| faces held (every level) | 3,244,714 | 3,242,577 in meshes, 2,137 as faces |
| vertex bytes | 973.5 MB | 61.8 MB of places, 103.0 MB of surfaces |
| index bytes | 39.0 MB | 38.9 MB |
| the world's buffers in all | 1,012 MB | 205 MB |

**The GTX 960** (the R2 over SSH, two runs of each, the two within 0.2 ms of each other; means):

| GTX 960 | the original's world | remade, the faces' path | remade, indexed |
| --- | ---: | ---: | ---: |
| whole frame, median | 17.8 ms | 23.2 ms | 19.3 ms |
| whole frame, p95 | 20.3 | 29.8 | 21.7 |
| GPU, frame span | 16.6 | 21.9 | 17.6 |
| row `world: fans` | 2.57 | 5.57 | 3.28 |
| row `world: faces' depth first` | 0.02 | 1.34 | 0.23 |
| row `world: shadow map` | 0.41 | 0.78 | 0.54 |

The remade world cost the 960 5.3 ms of GPU over the original's. Indexed it costs 1.2 ms.

**The desktop** (RTX 3090, a quiet machine): `world: fans` 0.53 ms to 0.41, `world: faces' depth
first` 0.084 to 0.044, the shadow map 0.123 to 0.120. The world built and uploaded in 5.0 s by the
faces' path and 3.8 s indexed: the weld costs less than the 800 MB it no longer sends.

**The phone** (the owner's, a Mali GPU; `sig2-win`, the standard run recorded on sig2scn1 in the
window, 70 s, High, the render scale held at 100 %; the GPU's busy time, quiet seconds 3 to 30 and
weapons seconds 30 to 60). One APK flew every row: the tree the phone's `client-32` was built
from with this lane's files alone.

| the phone, sig2-win | quiet | weapons |
| --- | ---: | ---: |
| the faces' path (two runs) | 38.2 ms | 32.6 ms |
| indexed (four runs) | 33.6 | 27.6 |
| indexed, the world's depth prepass off | 32.0 | 24.6 |
| the faces' path, the prepass off | 45.3 | 35.8 |
| indexed, the sheets' variety off | 34.2 | 27.9 |
| indexed, the sheet horizon on | 32.9 | 27.2 |

Runs of one kind lie within 0.8 ms of each other. Indexed, the frame is 4.6 ms shorter in the
quiet seconds and 5 ms under fire. That is real and it is a quarter of what the brief expected:
the remade world is still about 19 ms over the original's 14.5 on this scene. The unshared
corners were not most of the phone's cost.

Under Android's default, the render scale following the GPU, the faces' path flew at 100 % and
40 ms a frame until the weapons' seconds (25 frames a second), and the indexed path reached 67 %
by 6.6 s and flew at 24.2 ms quiet and 19.4 under fire (41 and 52 frames a second). Part of that
is a fault in the scale, below, and not this path's doing.

bet1's `city-win` did not move: 13.4 ms quiet and 18.2 under fire by either path, two runs of
each. With the Mechs welded 13.1 and 18.0, which is inside the runs' spread.

What the diagnostic rows say of the rest:

- **It follows the pixels.** At 67 % of each side (0.45 of the pixels) the indexed frame falls
  from 33.6 ms to 22.5, so about 20 ms of it is fragment work. The brief read the faces' path's
  frame as geometry because it stayed long at 67 %. Both are true: the faces' path had a large
  geometry cost that hid the fragment cost under it.
- **Not the sheets' variety**, which changes nothing off, and not the far cells, which the
  horizon leaves out for about half a millisecond.
- **The depth prepass costs the indexed path 1.6 to 3 ms on Mali** and saved the faces' path 3 to
  7. A tile-based GPU removes hidden surfaces itself, so the second trip through the tiler is
  the price. A default for Android to put to the owner once the indexed path is on.
- What the fragments of a remade sheet spend their time on is the next thing to measure: the
  shading's probe (`MERCS_WORLD_PROBE`, `world.wgsl`) leaves its parts out one at a time.

**What a frame draws** (the brief's first question; `MERCS_PASS_CENSUS`, the second 600 frames of
the self-test). Of the 3.24 million triangles resident, the view draws about 281,000 (844,475
corners handed to the device by the faces' path), the depth prepass the same again, and the
cascades about 167,000. So the levels and the cells already cut a frame to under a tenth of what
is held. The cost was in how each drawn triangle reached the GPU.

**How much the packages share.** 0.79 corners a triangle overall, where a welded closed sheet has
about 0.5.

| model | triangles | corners a triangle as stored | why |
| --- | ---: | ---: | --- |
| the sheet `tl1sigca` | 216,414 | 0.68 (0.51 by place alone) | its texel charts' seams |
| the structure `scbbstwa` | 6,144 | 2.70 | every face has texels of its own |

A sheet in a paired material is mapped by its place in the world, so its stored texels are read
only for the windows' mask and a face with no material. A sheet written without them would hold a
quarter fewer corners. That is the owner's next pass on the sheets, not this path's.

## Tests

- `hardware::world::mesh::tests` (CPU): corners shared within a range and not across, a corner
  that differs anywhere kept apart, the streams' encoding, the word through its two floats, a
  range of faces as a range of indices, the module's text.
- `hardware::world::mesh_tests` (CPU): a range's faces built into the mesh alone, each corner the
  faces' path's vertex there. The module validates under both light laws, with the position
  invariant and not, and after the sheets' band is patched in. The faces' text holds nothing of
  the section.
- `hardware::world::mesh_tests` (GPU, ignored by default): a 1,152-triangle sheet drawn by both
  paths in ten cases (an ordinary draw and a sheet's morph at both ends and between, its image or
  a material, a point light under each law), seen from behind with the back-face test on and off,
  and with a far distance. The same pixels covered in every case, and at most 7 of 147,611 over 3
  levels apart.

## The remade Mechs' corners, welded

The owner offered the Mechs if the same logic held. It does, in a milder form. The Mechs' models
are indexed and their vertex is 36 bytes with nothing of a face in it, but the packages are
exported flat-shaded, a normal a triangle's corner, so a model stores nearly three corners a
triangle: the Catapult 118,885 for 40,012 triangles, the Atlas 130,884 for 49,808. Of the
Catapult's triangles 98.6 % carry one normal at their three corners, and it is their own plane's.

`MERCS_REMADE_WELD=on` (off by default) welds a model as it goes up (`remade::welded`). A flat
triangle's corners give their normal up and are shared by place and texels. The fragment stage
takes such a triangle's normal from the screen derivatives of its place, turned by its facing
(`remade::weld_patched`, two lines of the shader's text, and only with the lever on). A triangle
that is not flat keeps its corners' normals. Where a flat triangle's winding ran against its
normal, two of its corners change places, so the winding says which way it faces.

The Catapult goes from 118,885 corners to 30,153. In sig2scn1's self-test the chase view's still,
which shows it, differs in 222 pixels of 2 million, each by one level, and no other still differs.

What this does not have yet: a timing (the self-test's `remade Mechs` row reads 0.000 ms on the
3090, so it wants a staged fight on the phone or the 960), any chassis but the Catapult looked
at, and a GPU test of its own. The casters were already welded by ADR 0148.

## The cockpit's shadow tiles, from a stream of their own (2026-12-03)

The owner asked whether the remade cockpit's renderer can be improved, and then for its
geometry's case before the archive suites ran.

The census of a frame (sig2scn1's self-test, the Catapult, `MERCS_PASS_CENSUS`): the interior's
depth pass hands the device 22,000 corners after its chunks are culled and the shaded pass
24,000, but the shadow tiles 526,000 of the frame's 4.1 million. They draw the whole opaque part
once a tile from the interior's own buffer, which holds a corner for each of a place's normals
and texels: 88,246 of 64 bytes for the Catapult.

`MERCS_COCKPIT_CASTER` (`interior::caster_mesh`, `vs_caster`) gives the tiles corners of their
own: a place and a part, 16 bytes, those that share both held once (the Catapult 36,007, the
Atlas 34,772 for 104,027), the opaque indices mapped one for one. The same triangles in the same
order at the same places, as ADR 0148 gave the Mechs' casters. The depth pass is left alone: it
is small, and it must match the shaded pass to the bit.

- **The picture**: the desktop's 27 stills of sig2scn1 are the same to the byte with it on and
  off.
- **The GTX 960** (two runs of each, the same to 0.001 ms): the row `interior: shadow tiles`
  0.351 ms to 0.274 on sig2scn1, 0.335 to 0.260 on bet1scn1.
- **The phone** (`client-mesh-6.apk`, bet1's `city-win`, flown off, on, off, on): 13.1 and 12.7
  ms of GPU in the quiet seconds off, 12.7 and 12.75 on; 18.25 and 17.4 under fire off, 17.7
  and 17.2 on. Nothing that can be told from the runs' spread.

So the cockpit's geometry is a small matter: a twelfth of a millisecond on the 960. **Welded by
default** (the owner's word, 2026-12-03, asked with these figures); `full` draws the tiles as
before. Not tried: a coarser mesh for the tiles, which is asset work and has 0.27 ms of the
960's row to win at most.

Where the cockpit's time is, is its lighting: on the same day the owner put the Mali lane's
set (the lamps baked, the covers without them, the mission's lights merged at 2, the tiles held
to 2 degrees; `docs/perf/MALI_REMADE_WORLD.md`) **on everywhere**, on the desktop's stills
(`desk\s10\sheet\cockpit-set-against-base.png` in the scratch folder). The GTX 960, the remade
world indexed, two runs of each: the interior's rows 3.64 ms to 1.99 on sig2scn1 (opaque 2.46 to
1.41, glass 0.77 to 0.30, shadow tiles 0.36 to 0.23) and the frame's median 19.3 ms to 17.6;
4.28 to 2.17 and 21.9 to 19.9 on bet1scn1. About 1 % of a still's pixels move by more than 3
levels: a dimmer sheen across a display's face and thin lines on chamfered edges.

After the set the cockpit is about 2.3 ms of the 960's frame in a quiet self-test (opaque 1.40 to
1.54, glass 0.30 to 0.34, the dash's screens 0.24 to 0.33, shadow tiles 0.19, glow 0.06) and
1.75 ms of the staged heavy fight's 42, where the smoke is 14.3 ms and the relief ground 8.2
(`r2\*mesh-h`, `*mesh-i`: each part's lever off in turn).

**A display cover's lights by their glints** (`MERCS_COCKPIT_COVER_LIGHTS`, the shader's
`cover_glints`; the Mali lane's sixth open item, built on the owner's word). A cover shows a
light's highlight and nothing else of it, yet took the interior's whole light: the sun's shadow
tile and the world's shadow map wherever the sun lands on it, and each point light's tile. Now a
light's highlight is reckoned first and its shadow read only where the glint reaches a sixth of a
level of the frame. The GTX 960, two runs of each, the same to 0.001 ms: the row `interior:
glass` 0.300 ms to 0.225 on sig2scn1, 0.336 to 0.255 on bet1scn1, 0.297 to 0.233 in the owner's
bet1 flight, 0.556 to 0.403 in the staged fight. Of the desktop's 54 stills 49 are the same to
the byte; in the others under half a percent of the pixels differ, nearly all by one level, a
faint band of sheen on a display's cover left out (`desk\s15`, `desk\s16`). Not flown on the
phone. **On by default** (the owner's word, 2026-12-03); `walk` for the whole light.

## The HUD's long lines, cut to their tiles (2026-12-03)

Found by the cockpit's split, and not the cockpit's: the 960's row `HUD: draws` was 1.15 ms on
sig2scn1 and dou1scn1 and 0.19 on bet1scn1, on an exact twelve-frame cycle. The owner named what
differs: the target lock's rotating elements, long red lines that play as a target is locked.
They are momentary in a flight and run throughout those two self-tests, whose frames therefore
carried about a millisecond of them on the 960 in every figure above taken before this.

A HUD line's instance is its segment's bounding box, every pixel of it run through the HUD's
fragment stage to find the few the line covers. The canvas could already cut a long line's, an
arc's and a stroked rectangle's quad into 8-pixel tiles and leave out those the shape cannot
reach (`Canvas::trim`, the cockpit's radar map's since K8); `MERCS_HUD_TRIM` turns that on for
the Enhanced HUD's flat panel. The desktop's 27 stills of sig2scn1 are the same to the byte. The
960: 1.15 ms to 0.22 on sig2scn1, 1.14 to 0.19 on dou1scn1 (its frame's median 17.2 ms to
16.0), bet1scn1 unmoved. Not flown on the phone. **On by default** (the owner's word,
2026-12-03); `off` draws each shape's whole quad.

## What it leaves

- **Compression** (the brief's step 5): octahedral normals, half-precision texels and morph
  deltas would take the surfaces' stream from 40 bytes to about 16. It changes bits again, so it
  is its own step with its own stills.
- **16-bit indices.** A cell's corners would fit, at the price of a draw a cell. Not tried.
- **The load.** The faces are still built as `Face`s on the CPU while the world goes up, and
  welded on the way. A package's own index buffer and the
  sidecar's levels could go to the device as they are. The owner's LoD system should write this
  layout: a level's triangles, and for each of its corners the place, texels and normal it
  morphs to.
- **A structure's steep band.** A structure's face in a paired material blended its steepness
  toward its edges' over 25 m (`slope_seams`). An indexed structure's triangle keeps its own. I
  have not looked at a scene where a structure binds a paired material, so I do not know whether
  it shows. If it does, a corner's steepness can ride with it as a varying.
- **Defaults** (2026-12-03, the owner's word on each): the indexed path on (`mesh::from` reads no
  word as indexed); the world's depth prepass off on Android (`world::prepass_from`: with the
  lean rock of ADR 0225 it was 0.8 ms of the phone's sig2scn1 frame, 1.6 to 3 without, nothing on
  bet1scn1, and its stills there showed no anomaly); the relief's grid on (ADR 0224); the lean
  steep rock on (ADR 0225). The indexed path acts only on the remade world's assets under the
  Enhanced variant, which Classic does not draw. The full archive suites run on the branch with
  these in, and it merges when they pass.

## The archive suites (2026-12-03)

Run on the branch with every default of this record, of ADR 0224 and of ADR 0225 in, on the
owner's word ("Start them now, unattended"): the CPU half 602 passed and none failed, the
workspace's tests 5,383 and none, the 11 replays matched every checkpoint, the soak's
fingerprint is unchanged, the server's suite 136 and none, and the GPU half 295 with one
failure. That one is `vr_frames::eye_tests::the_stand_ins_eyes_are_each_eye_drawn_alone`: it
compares an eye of the stereo frame with the same camera in a frame of its own, and the
cockpit's shadow tiles held to 2 degrees carry each render's own history into it (21 pixels over
two levels where 20 are allowed, and only with the hold on). The test now pins the hold off, as
its neighbour pins the far cascade's refresh, and its module's 12 tests pass (`0b60358d`). The
GPU half was not run whole again after that test-only change. Classic's frames did not move.
