# W5b: visual levels for carved sheets

The W3u `model.glb` remains byte for byte unchanged. Collision, recorded
sheet digests, steep walls, the floor masks and all structure geometry still
come from that file. Optional `sheet-lod.bin` and `sheet-lod.json` only affect
the GPU drawing of the nine existing remade sheets. The ten W3u structures
are copied unchanged into the same complete output package root.

## Rebuild

```powershell
python tools/remake/build_sheet_lods.py `
  <worktrees>/scratch-w3u/batch-02/packages `
  <worktrees>/scratch-w5b/NEW-RUN
```

The destination must be new. Each sheet runs in one fresh headless Blender
process, with two threads, a 1,200 second bound and at least 12 GiB commit
headroom at launch. Every sheet gets an independent boundary, UV and surface
audit before entering `packages/`. Nothing is written to the source packages
or share. The manifest records source/model and sidecar SHA-256, collision
digest, triangle counts and audit results. Runtime FNV checksums catch stale
or accidentally mixed model/UV/material and sidecar files; they are integrity
checks, not signatures. A refused sidecar leaves full-resolution drawing.

## Reduction and transitions

Endpoint quadric collapses keep existing positions and UVs. Open boundaries,
UV chart copies, material boundaries and creases of at least 55 degrees are
pinned. A collapse must preserve topology, geometry orientation and UV
orientation. Its simultaneous geomorph has a quadratic signed area; the
minimum over the entire transition is checked analytically, not just at its
endpoints. This guard was added after the first pilot exposed mid-transition
folds despite valid final triangles. Independent sampled audits remain as a
separate check. The decimator may keep more triangles than the requested
ratio when the constraints prevent further reduction.

Three levels use two transitions measured from the shared gather eye to the
sheet's conservative box: 500-900 m and 1,400-2,200 m. The fraction follows
smoothstep. Both eyes receive the same face range and fraction, then their
normal view transform. There is one draw level at a time, no crossfade
coverage mask and no double-draw transition. At an endpoint, collapsed faces
have zero area and disappear; the remaining positions and UVs are exactly
the next level's. Border vertices never move, including between adjacent
sheets at different levels. Camera motion does not change simulation state.

The upload reuses the plane/UV-gradient fields of triangle-only sheet
vertices for endpoint position/UV data. The vertex stride remains 100 bytes.
It computes each target face on the stack, avoiding another full-size Face
vector. Coarse levels still consume resident memory; the final report gives
counts and storage separately from quiet performance measurements.

W5b's baseline ignored GLB smooth NORMAL attributes and retained flat shading.
G4b extends this seam: sheet primitives read authored source normals, coarse
levels cache area-weighted normals welded across exact position/UV seams, and
the upload carries both source and next-level endpoint normals in spare vertex
fields. All levels interpolate the same shading data, copying exact values at
transition endpoints. The geometric plane still controls culling and geometry.
Full-resolution packages without sidecars use identity morphs for the same
smooth shading path. `MERCS_SHEET_NORMALS=flat` restores W5b's approximation;
nearest Classic and original sheets retain their flat path. No vertex stride,
position or collision changes. See [material review](slope-materials.md).

## Controls and acceptance

`MERCS_WORLD_SHEET_LOD=off` skips the sidecars entirely and draws W3u's full
mesh through the prior shader arithmetic. `on` (default when sidecars exist)
selects by distance. World assets remain opt-in, and sheets still follow the
existing relief policy. Classic/CPU diagnostics continue drawing the archive
world; LoD changes no Classic collision or recovered function.

The pilot's accepted geometry/UV audit is `scratch-w5b/pilot-04-audit.json`:
TL1SIGCC reduces 51,368 -> 35,312 -> 26,862 triangles; all 17,498 chart/border
vertices stay fixed. UV anisotropy p95 is 1.0261 -> 1.0323 -> 1.0368, with no
collapsed charts. Sampled bidirectional surface errors are 0.1803/0.1458 m
and 0.5715/0.4381 m between adjacent levels. These are **sampled errors**, not
a certified Hausdorff bound. The distance choices need actual desktop/stereo
review at the intended resolution; owner headset acceptance remains pending.

Focused generator tests:

```powershell
python tools/remake/test_sheet_lod.py
```

The actual-client ignored review explicitly pins Detailed or Flat rules,
asserts nine or zero installed sheet collision records, and asserts LoD
activation. Environment names alone do not prove relief installation. It
captures a stereo distance sweep, plus exact same-camera endpoint comparisons
under the scene's authored day light and a labelled authored night-light
fixture. No timing measurements run inside the review. Full integrated
archive/replay/fight/soak acceptance is the coordinator's final stage-B gate.
## Final worker acceptance (2026-10-04)

Delivery root: `<worktrees>/scratch-w5b/batch-01/packages`.
There are nineteen packages: nine sheets with visual sidecars and ten W3u
structures copied unchanged. Every model.glb is byte-identical to W3u, and
the collision digests are unchanged. Sheet triangle totals are 1,380,800,
919,956 and 692,544. All boundary and transition audits passed. Maximum
sampled adjacent-level surface error is 0.6954 m; maximum p95 UV anisotropy
is 1.1339, with zero collapsed charts. The pilot and batch TL1SIGCC sidecars
are byte-identical. Minimum batch launch commit headroom was 12.147 GiB.

The final distance box comes from placed remade vertices, computed once.
Coordinator review caught that the archive box is not conservative: CA,
CG and CH exceed it by 1.207, 3.814 and 1.545 m, and WHAMO rises 0.337 m.
The fix has a focused translated/scaled raised-vertex assertion and a
refreshed actual-client distance/endpoint review. Endpoints are copied
explicitly at fractions zero and one; generic interpolation left a one-level
RGB rounding difference in one pixel, now removed.

Both presets passed at 4032x2240 stereo resolution: sixty PNGs across
actual relief-on/off cases, with nine/zero collision and visual sheets
asserted. Eight same-camera level-switch pairs under authored day and a
labelled authored-night fixture have zero RGB differences. The final bounds
follow-up repeats the Enhanced sweep and its four exact endpoint pairs.
Authored-fog references are retained; a labelled no-fog diagnostic exposes
the distant geometry that the current fog otherwise hides. No production
fog setting changed. The near and far geometry was visually inspected.

All 104 paired option-off frames match the integrated L1 launch executable
exactly across both presets, both renderers and both relief states. Nearest
filtering changes 4,777,530 pixels, proving the RGB instrument is not vacuous.
All four probe configurations pass, including stand, shot and climb. The
archive winding and thirty-checkpoint sheet replay pass; the no-sheet and
tampered-digest controls reject as expected. Final default-on material smoke
passes with all nineteen world materials ready and zero actor albedos.

Resident world buffers on sig2scn1: 962,909,100 vertex bytes and 38,525,652
index bytes with all levels, versus 479,159,100 and 19,175,652 with levels
off. These are byte counts, not timing figures or total driver-memory peaks.
Only one visual level is drawn during a transition. A limit-refused upload
allocates no partial LoD buffers and retries the full remade geometry before
falling back to the archive. The prior world handle is cleared by the
existing upload path; device lifetime remains under wgpu's normal ownership.

Worker checks: 519 ordinary client tests passed, three Python regressions,
client all-target clippy, workspace formatting, final focused bounds test,
final release build and diff checks. Full workspace/archive acceptance,
standard flights, mission fights, soak and quiet performance are deferred
to the coordinator on the final integrated branch. No performance claims
are made from these shared-machine functional runs. See the structured
worker report for exact provenance and exceptions.

## L12: the levels in L13's cells (2026-10-21)

[ADR 0077](../decisions/0077-the-remade-ground-drawn-coarser-with-distance-cell-by-cell.md)
(a placeholder). Each level of a sheet is cut into the same 8 by 8 cells
over the block's ground plan in model space (`model_cells`, the same `f64`
arithmetic in `tools/remake/world_sheet_lod.py` and
`world_assets::sheet_lod`); each cell the frustum keeps takes the level and
morph its own box's distance calls for (the same 500-900 m and
1,400-2,200 m), and neighbouring cells meet edge for edge because the
builder pins every vertex two cells share (and every corner of a triangle
within a millionth of a cell of a cell line). Version 2 sidecars say so
(`cells` in `sheet-lod.json`); the client checks no border vertex moves
and gives the border the full level's normals at every level. A version 1
sidecar (sig2's, W5b) is cut into the same cells for the frustum but takes
the sheet's level in every cell, as before.

### Rebuild (built by L12b, below)

```sh
python -I tools/remake/build_sheet_lods.py \
  <imports-share>/remake/world/l10/uv-2026-10-19c/packages \
  <build-targets>/<fresh folder> --wait-minutes 300
```

then copy `<fresh folder>/packages` (50 packages) to a new folder under
`imports/remake/world/l12/` with Python (not robocopy from a session), and
check:

- every `model.glb` is L10's byte for byte (SHA-256 per package, against
  `scratch-l10`'s `uv-2026-10-19c-sha.txt`);
- `manifest.json`: each sheet's audit without a morph or UV flip or a
  new collapsed chart (`target_uv_new_collapsed` 0; L12b),
  `cells.blocks[*].borders_equal_at_every_level`;
- the client's ignored checks, with `MERCS_WORLD_ASSETS_DIR=<new folder>`:
  `resident_world::sheet_level_cells::seams::every_sheets_cells_meet_at_every_pair_of_levels`
  (with `MERCS_L12_SEAM_CONTROL_DIR=<scratch-w5b>/batch-01/packages`, the
  must-fail control) and
  `...::the_levels_leave_the_collision_as_it_was` (with
  `MERCS_L12_SOURCE_DIR=<L10's folder>`);
- the census (`--probe shading-review <scene>` with
  `MERCS_REVIEW_CENSUS=1`) three ways: `MERCS_SHEET_PARTS=whole
  MERCS_WORLD_SHEET_LOD=off` (L10 whole), `MERCS_WORLD_SHEET_LOD=off` (L13
  cells), the default (L12); the census adds a `remade sheet level N` line
  per level where a sheet's levels are in cells.

The driver waits, a minute at a time and bounded, for 12 GiB of commit
headroom before each package and logs it to `headroom.log`. L12's two runs
(`scratch-l12/lods-a`, 240 minutes to its bound; `lods-b`, stopped after
216 of its 300) found 5.2-11.1 GiB throughout, 456 readings a minute apart
from 05:03 to 12:41, and built nothing (`imports/remake/world/l12/logs`).

### What was checked without the 50 packages

One pilot, sur1's TLBMTNZB (43,867 triangles; built by `world_sheet_lod.py`
directly, before the driver, at about 10.8 GiB of headroom): levels 43,867,
37,461 and 34,773 triangles; 2,219 vertices pinned for the cells (17,139 in
all, most of them the UV pass's chart seams); 53 cells; the audit finds no
morph or UV flip and no collapsed chart. Placed among L10's other 49
packages (their `model.glb` all L10's):

- **Seams**: 109 neighbouring cell pairs, 2,146 shared border edges, every
  pair at all nine pairs of levels: 0 open edges, 0 stray border edges, 0
  border vertices moved by a morph. The control, W5b's nine unpinned sig2
  sidecars cut the same way: 98,566 open edges, 9,498 border vertices that
  move.
- **Collision**: 50 packages, `model.glb` and collision triangles and
  digest the source's, with the levels read or not.
- **Census on sur1scn1** (35 views: the review's own, its sweep through
  both transitions, and an approach on the hill from 4 km to 1 km): the
  in-frustum count falls only where a cell of TLBMTNZB is past 500 m (up to
  6,406 triangles, its level 1 and 2 taking 37,461 and 34,773 in place of
  43,867); the near views are all level 0. Draws rise with the cells at
  different levels (73 against L13's 23 on the same view at most). L13's
  left-out control 0 on every view.
- **Frames** (RGB, L12 against `MERCS_WORLD_SHEET_LOD=off`, the same
  build): 14 of 35 differ, 574,840 pixels, at most 35 levels in a channel,
  mostly along the hill's creases where its cells morph (650-1,300 m), and
  none past 1.6 km, where sur1's fog takes the hill. Two views whose drawn
  cells the census counts all at level 0 differ too (the overview 5,333 px,
  the sweep at 300 m 1,115 px, at most 17 and 2 levels): the census counts
  a triangle at the level it is drawn from, and those cells lie 500-900 m
  out, already morphing toward level 1. Not the shadows: with
  `MERCS_SHADOWS=off` both differ the same (5,709 and 1,115 px). And not
  the level-0 path itself: drawn whole at level 0 (`MERCS_SHEET_PARTS=whole`
  with the levels) the overview and that sweep frame are the full mesh's to
  the pixel. `MERCS_WORLD_SHEET_LOD=off` against the base build: 0 px on
  every view.

## L12b: the 50 sidecars built and counted (2026-10-21)

ADR 0077's amendment (a placeholder). After the owner's reboot the driver
ran over L10's 50 packages at 25.2-31.8 GiB of commit headroom, in 26
minutes, into `<build-targets>/l12b-lods-20261021b`. It was published
with Python to
`imports/remake/world/l12/lods-20261021/packages` (all 200 files identical
by SHA-256 to the build), **the folder the next flight names in place of
L10's**. sig2's nine sheets were rebuilt from W3u's packages
(`scratch-w3u/batch-02/packages`) into
`imports/remake/world/l12/lods-sig2-20261021/packages`, which takes the
place of `scratch-w5b/batch-01/packages`. The scripts and logs are in
`<build-targets>/scratch-l12/l12b-1`, the client runs in
`imports/remake/world/l12/l12b-runs-1` to `-3`, and contact sheets and
motion clips in `imports/remake/world/l12/l12b-sheets`.

**The audit's correction.** L10's TL1LUTRA and TL1LUTRB each carry one
sliver whose UV map is already collapsed in `model.glb`; every level keeps
it untouched. The driver used to refuse any collapsed chart in a level; it
now refuses only one the full mesh lacks (`target_uv_new_collapsed`).

**Levels**, over the 50 sheets: 3,544,263 -> 2,484,017 -> 2,094,673
triangles (0.70, 0.59), so 2.29 times the full mesh's faces are resident.
The largest reduce most: lut4's TL1LUTRB 584,453 -> 331,213 -> 261,637,
TL1LUTRA 448,263 -> 271,275 -> 199,145, gra4's TL1GRAVB 331,865 -> 269,163
-> 230,163. The small dunes keep 0.9 and more. sig2: 1,380,800 -> 933,018
-> 714,888.

**Checks.** Every `model.glb` is L10's (or W3u's) by SHA-256. Every sidecar
is version 2, its borders equal at every level, and no audit finds a flip
or a new collapsed chart. The seams check over the 50 finds 2,908 cells,
5,889 pairs, 53,001 level pairs and 91,252 shared edges, with 0 open, 0
stray and 0 moving; over sig2's nine, 298 cells and 0 open, against
98,566 open for W5b's control. Collision is the source's for all 50 and all
19.

**Census** (L13's six scenes and cameras, the remade sheets' submitted
triangles summed over each scene's views):

| scene | views | L10 whole | L13 cells | L12 levels | levels / cells | most draws a view (cells) | world bytes, levels / none |
|---|---|---|---|---|---|---|---|
| lut4scn1 | 22 | 20,926,700 | 9,122,253 | 5,536,591 | 0.61 | 45 (14) | 2.03 |
| gra4scn1 | 29 | 9,624,085 | 5,403,928 | 4,687,904 | 0.87 | 42 (9) | 2.50 |
| iva3scn1 | 24 | 18,584,236 | 7,592,287 | 5,770,921 | 0.76 | 49 (13) | 2.42 |
| mou1scn1 | 20 | 6,704,712 | 4,590,764 | 3,590,424 | 0.78 | 255 (20) | 2.40 |
| iva1scn1 | 20 | 6,247,140 | 3,244,055 | 2,525,706 | 0.78 | 42 (12) | 2.29 |
| sur1scn1 | 20 | 3,460,064 | 2,500,598 | 1,860,940 | 0.74 | 256 (30) | 2.44 |

In the frustum the shares are about the same, and the left-out control
reads 0 on every view. The world bytes are the renderer's vertex and index
bytes: lut4 323,083,368 -> 654,823,608, sur1 79,806,312 -> 194,841,960.
On sig2, against W5b's sidecars, 12-25% fewer triangles a view.

**Frames.** With `MERCS_WORLD_SHEET_LOD=off` and the new packages, the
head matches the base to the pixel on all 135 census frames. With the
levels, 8 to 19 frames a scene differ, all where cells lie past 500 m. The
largest channel differences are single pixels along thin far features
that both frames hold. Walking and turning (24 frames each on lut4 and
gra4), the levels' frame-to-frame change exceeds the full level's by at
most 16 pixels.

**The dressing at the world's reach** (Q13; `reach census: <view>: dressing
<layer>: ...` lines). On bet4, the world's reach against
`MERCS_WORLD_REACH=view` (500 m) adds at most 631 tree cards, 1,262
triangles and 5 draws a view. On gra4 it adds 195, 390 and 3. On the
fogged maps (1,250 m) it adds nothing. Past about 300 m (440 m for the
largest copies) every tree is a card, two triangles a copy.