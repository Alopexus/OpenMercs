# ADR 0077: The remade ground is drawn coarser with distance, cell by cell

- Status: **Built in the client and the builder (L12); the sidecars for
  L10's 50 packages and sig2's 9 built and checked (L12b, the amendment at
  the end)**, 2026-10-21, wave 5's L12 and L12b; unflown. The number is a
  placeholder until integration. **No `RULE` byte and no stored setting**:
  drawing only (which triangles of a remade terrain sheet the frame hands
  the device); nothing the simulation reads, no recording's replay, no
  collision (the levels are sidecars beside `model.glb`, which collision
  alone reads).
- The owner's words, his Q15 of stage 7 (design review notes,
  "2026-10-19, night"): "We'll certainly want to do this. I had noticed my
  3090 pulling about 250 Watts on that map in particular and thought it was
  a bit strange. Are we also culling any triangles and objects not visible
  within the frustum per-frame currently? if not, we should be." L13 answered
  the second half (ADR 0072 section 3: the sheets cut into cells, an unseen
  remade Mech left out); this is the first half, the levels of detail L8,
  L9a, L9b and L10 left owed for want of commit headroom.
- Builds on [ADR 0049](0049-world-assets-remade.md)'s W5b section (visual
  sheet levels: endpoint collapses, one morph between levels, borders and UV
  seams pinned) and [ADR 0072](0072-the-world-drawn-as-far-as-the-far-ground.md)
  section 3 (L13's cells). Details, reproduction and checks:
  [visual sheet levels](../world-assets/lods.md), *L12*.

## Context

W5b's sidecars give a remade sheet three levels (the full mesh, then two
endpoint-collapse reductions, each with a map onto the next so one draw
morphs continuously between them), chosen by the distance from the shared
gather eye to **the whole sheet's box**: 500-900 m morphs level 0 into 1,
1,400-2,200 m level 1 into 2. Only sig2's canyon carried them (W5b's batch);
L10's 50 packages, the ground the owner flies on lut3/4/6, tra1-4, gra1/2/4,
iva1/3/5, sur1, mou1 and rec1, carried none (`build_sheet_lods.py` refused
each lane for want of 12 GiB of commit headroom).

Two things kept them from paying even where they existed:

1. **A sheet's box is the whole sheet.** Standing on or beside it, the
   distance to its box is near zero, so the whole sheet stays at level 0
   however far most of it runs: lut4's valley sheets are 2-4 km long, and a
   view along the valley hands the device about a million full-resolution
   triangles, nearly all past 1.25 km (L10's count).
2. **L13's cells applied only to a sheet without levels**: a sheet with
   sidecars was drawn whole, frustum or not.

## Decision

### 1. The sidecars, with the cells' borders pinned

`tools/remake/build_sheet_lods.py` runs `world_sheet_lod.py` (headless
Blender, two threads, one package at a time, after 12 GiB of commit
headroom: it now waits, bounded, rather than refusing) over L10's 50
packages into a new folder; every `model.glb` is copied byte for byte.
W5b's reduction is unchanged (ratios 0.55 and 0.55, plane tolerances 0.35 m
and 1.25 m, borders, UV chart copies, material seams and 55-degree creases
pinned, the morph's signed area checked over the whole transition), with
one rule added: **every vertex two cells share is pinned too**. The cells
are an 8 by 8 grid over the block's ground plan in its own space, by each
triangle's middle (`model_cells`, the same `f64` arithmetic in the builder
and the client, `world_assets::sheet_lod::model_cells`); a triangle whose
middle lies within a millionth of a cell of a cell line has all its corners
pinned as well, so a rounding difference between the two cannot open a
crack. The builder checks, before it writes, that each cell's border is the
same edges at every level, and writes sidecar version 2 with a `cells`
record. An independent audit (`audit_sheet_lod.py`) runs on every sheet as
before (the one pilot built, sur1's TLBMTNZB: no morph or UV flip, no
collapsed chart).

### 2. Each cell at the level its own distance calls for

The client cuts each level of such a sheet into the same cells
(`resident_world::sheet_level_cells`): a coarser level's triangle keeps the
cell of the finer one it was collapsed from, so a cell's three levels cover
the same ground, and each level goes up to the device cell by cell. Each
cell is boxed over every level's corners and their morph targets. A frame
records, of the cells the view's frustum keeps (or a shadow cascade's slab,
as L13's cells), **each at the level and morph fraction W5b's rule gives for
the distance from the shared gather eye to that cell's box** (500-900 m and
1,400-2,200 m, smoothstep), neighbouring cells at one level and one
fraction merged into one draw. Both eyes of a headset take the same draws.

**No seams or cracks: shared border vertices.** Because no collapse moves a
vertex two cells share, a cell's border is the same edges between the same
vertices at every level, and those vertices' morph targets are themselves:
two neighbouring cells at any two levels and any two fractions meet edge for
edge, through the whole morph. Their normals meet too: a coarser level's
normal at a position on a cell's border is the full level's
(`sheet_lod::border_normals`), and a border vertex's normal endpoints are
equal. The client checks a version 2 sidecar at load (no border vertex has a
morph target other than itself) and refuses it otherwise (full resolution
drawn). Chosen over skirts (no extra geometry, no overdraw along the lines,
no skirt to show against the sky from a crest) at a cost of 2-3% of the
reduction on the large sheets (more on the small dunes).

**No popping**: within a cell the morph is continuous in the eye's
position, the end of one transition is exactly the next level, and a cell's
level never depends on a neighbour's. Everything within 500 m of the eye is
the full level, so the near ground is the full mesh.

**A sidecar built before L12** (W5b's sig2 canyon) did not pin the cells'
borders: it is cut into the same cells for the frustum, but every cell takes
the sheet's level and fraction, so its geometry is exactly W5b's.

### 3. Levers and presets

- `MERCS_WORLD_SHEET_LOD=off` (the launcher's `-SheetLod off`): no sidecar
  read, the full level everywhere, in L13's cells: the frames before L12.
- `MERCS_SHEET_PARTS=whole`: a sheet drawn whole, at the sheet's level (and
  a sheet without levels whole), the draw before L13.
- Both presets; Classic draws no remade sheet (W10), so Classic is
  unchanged.

## Consequences

The counts and frames are in [visual sheet levels](../world-assets/lods.md),
*L12*.

- **The packages folders the next flight build names** (the amendment):
  `<imports-share>\remake\world\l12\lods-20261021\packages`
  in place of L10's `...\world\l10\uv-2026-10-19c\packages` (the same 50
  `model.glb` byte for byte, each with `sheet-lod.bin` and
  `sheet-lod.json`), and
  `<imports-share>\remake\world\l12\lods-sig2-20261021\packages`
  in place of `<worktrees>\scratch-w5b\batch-01\packages`
  (W3u's 19 packages, sig2's nine sheets with version 2 sidecars). With
  L10's folder the client draws exactly as before. L12 could not build the
  sidecars (commit headroom 5.2-11.1 GiB against the 12 GiB guard for
  seven and a half hours); L12b did, after the owner's reboot.
- The device holds every level (resident memory, not time): over L10's 50
  sheets 2.29 times the full mesh's faces; the world's vertex and index
  bytes 2.03-2.50 times those without levels on the six scenes counted.
  The reduction is held back mostly by W5b's own pins (the UV pass's 16 m
  charts leave 56% of TLBMTNZB's vertices on a chart seam), not by the
  cells' (2-3% on the large sheets, more on the small dunes).
- sig2's canyon: W5b's version 1 sidecars (unpinned) take the sheet's level
  in every cell; L12b rebuilt them from W3u's packages, so its cells take
  their own levels too.

## Amendment (L12b, 2026-10-21): the sidecars built, checked and counted

A placeholder amendment to this ADR; no `RULE` byte, no stored setting, no
new lever. The owner's Q23 of stage 9: "I'll ensure that you (the agent
reading this) have got a fresh Windows start to work with". He rebooted,
and `build_sheet_lods.py` ran over L10's 50 packages at 25.2-31.8 GiB of
commit headroom, never near the 12 GiB guard, in 26 minutes.

**One correction to the builder's acceptance.** The first run stopped at
lut4's TL1LUTRA: its audit found one triangle whose UV map is collapsed.
That triangle (corners 114215-114217, a sliver of almost no area, its UVs
on one line) is in L10's `model.glb` itself, and every level keeps it
untouched; TL1LUTRB carries one too. The audit now records
`target_uv_new_collapsed`, a level's collapsed-UV triangles that are not
the full mesh's own, and the driver refuses those
(`tools/remake/audit_sheet_lod.py`, `build_sheet_lods.py`; a test whose
control must count one).

**What was built.** 50 sheets. Every `model.glb` is L10's by SHA-256, every
sidecar is version 2 with its cells' borders equal at every level, and no
audit finds a morph or UV flip or a new collapsed chart. Levels: 3,544,263
triangles, then 2,484,017 (0.70), then 2,094,673 (0.59). The largest sheets
reduce most (lut4's TL1LUTRB 584,453 -> 331,213 -> 261,637), the small
dunes least (0.9 and above). sig2's nine, rebuilt from W3u's packages:
1,380,800 -> 933,018 -> 714,888 (W5b's unpinned 919,956 and 692,544: the
cells' pins cost 1.4% and 3.2%). The client's ignored seams check over the
50: 2,908 cells, 5,889 neighbouring pairs, 53,001 pairs of levels, 91,252
shared border edges, **0 open, 0 stray, 0 moving**. Over sig2's nine: 298
cells, 0 open (W5b's own, the control, 98,566 open). Collision is the
source's for all 50 and all 19.

**What it saves and costs** (L13's census on its six scenes and cameras;
counts, not timing). The remade sheets' submitted triangles summed over
each scene's views, against L13's cells at the full level: lut4 0.61, gra4
0.87, iva3 0.76, mou1 0.78, iva1 0.78, sur1 0.74, and about the same share
in the frustum. One view falls by up to 57% (lut4's 2.6 km sweep, 947,190
-> 409,752). A view whose cells all lie within 500 m is unchanged. L13's
left-out control reads 0 on every view. Draws rise, one per run of
neighbouring cells at one level and morph fraction: at most 45 a view on
lut4 (14 in cells), 255 on mou1 and 256 on sur1, whose many small dunes
each take their own cells. Device memory: the world's vertex and index
bytes rise 2.03 (lut4) to 2.50 (gra4) times, 110-341 MiB a scene. sig2's
canyon, rebuilt against W5b's sidecars: 12-25% fewer triangles a view.

**Frames.** With the levels off (`MERCS_WORLD_SHEET_LOD=off`), the head
with the new packages matches the base to the pixel on all 135 census
frames of the six scenes and on the lut4, gra4, iva3 and bet1 self-tests
(sig2's differs, because the lever also turns off the W5b sidecars the base
draws there). Classic is unchanged. With
the levels on, frames differ only where cells lie past 500 m. Walking and
turning on lut4 and gra4 (24 frames each), the levels' frame-to-frame
change exceeds the full level's by at most 16 pixels: nothing pops.

**The dressing at the world's reach (the owner's Q13).** The census now
counts each layer's draws, copies and triangles by level. Trees become
cards (two triangles a copy) from about 300 m; a copy's own scale moves
that out to 440 m at most. So at distance a tree costs one card. On bet4
the world's reach draws at most 631 more tree cards a view than L13's old
reach (500 m there): 1,262 more triangles and 5 more draws. On gra4, also
without fog, at most 195 cards, 390 triangles and 3 draws more. On the maps
whose fog (1,250 m) bounds the dressing it adds nothing. Shrubs, tufts and
rocks keep their own reaches (200, 80 and 450 m), the same either way.
**The levels work as intended at distance.**

## Amendment (L12c, 2026-10-23): what the levels cost and save in his flights

The owner's Q2 of stage 10: about 147 W on gra4 against about 140 W at
stage 9, and about 306 MB of video memory above idle on both gra4 and sig2,
"so it's possible that our LODs on the terrain aren't making a difference
yet or perhaps it's not working as expected?" Nothing here changes a draw;
L12c built an instrument and measured.

**The instrument** (`crate::ground_tally`, `crate::hardware::gpu_counts`).
`MERCS_GROUND_TALLY=<file>` writes a line for every frame the hardware
device composes: the view's and each shadow cascade's resident world draws
and triangles, the remade sheets' apart, and a levelled sheet's cells at
each level, still or morphing, with what the same cells take at the full
level; once, the world's resident bytes by level.
`MERCS_GROUND_TALLY_GPU=1` adds the device's pipeline statistics per kind
of draw (vertex and fragment shader invocations, clipper primitives), with
the profile's GPU timers off, and under `WGPU_BACKEND=dx12` the allocator's
memory by label. Off by default; the self-tests with it off match
`wave5-stage10.exe` to the pixel.

**The levels draw in his flights.** His gra4, lut4 and sig2 flights ran
with `MERCS_WORLD_SHEET_LOD=on` and L12b's folders, and each log says
"visual sheet LoDs loaded (the cells' borders pinned ...)". Replayed in that
environment (his `launch.json`, every checkpoint matched), every frame
draws cells at each level. Per frame, the view's remade sheet triangles
with the levels against `-SheetLod off`: gra4 94,750 against 97,859
(-3%), lut4 335,479 against 429,892 (-22%), sig2 328,842 against 553,051
(-41%). The window's own loop gives the same picture: gra4 92,993 against
97,051, sig2 384,484 against 667,391. The control with the levels off reads
no levelled cell.

**What the GPU does, per frame, on his paths.** The device's counts for
gra4, levels on: 1.90 M vertex shader invocations and 6.03 M fragment
shader invocations (1920x1080 is 2.07 M pixels). The cockpit interior takes
3.80 M of the fragments (63%), the sky 0.67 M, the remade ground 0.64 M,
the stage's draws 0.54 M, the relief ground 0.26 M. The levels change only
the ground's vertex work: gra4 -0.6% of all vertex invocations, lut4 -9%,
sig2 -20%. Fragments are the same to 0.001% on every map. Draws rise by
17 (gra4), 35 (lut4) and 38 (sig2) a frame across the view and the
cascades, since each morphing cell is a draw of its own.

**Stage 9 against stage 10 on gra4** (his stage 9 flight, the one every
build replays, with stage 9's code and the same instrument): stage 9 and
stage 10 with `-SheetLod off` agree in every count, CPU and device. Stage 10
with the levels on does 1.2% fewer vertex invocations and the same
fragments. So no count rises from stage 9 to stage 10 on gra4: the levels
cannot account for 140 W against 147 W. Flights differ much more than that.
His 148 s stage 10 flight, with its fight, shades 6.03 M fragments a frame
against 5.60 M on his 29 s stage 9 flight, both on stage 10's code. The
timing of the same paths is the coordinator's (`tools/world-review/ground_cost_paths.py`).

**His video memory figure.** The process's GPU memory (Windows' counters),
in the window's own loop on gra4: 1,459 MB dedicated with the levels and
1,334 MB without, and about 320 MB shared in both. In the self-test replays
the shared figure is 306 MB on gra4, lut4 and sig2 alike, levels on or off.
The dedicated figure is 1,036-1,253 MB on gra4, 1,448-1,767 MB on lut4 and
1,818-2,323 MB on sig2. His 306-308 MB, the same on sig2 and gra4, matches
the shared figure, not the dedicated memory where the levels live. By
label (DX12's allocator, gra4, levels on): 869 MB allocated; the world's
geometry 270 MB (vertices 250, indices 10, steepness 10), images 277 MB,
the cockpit interior 90 MB, the relief ground 49 MB, the shadow map 50 MB,
the remade Mechs' maps 39 MB, the frame targets 35 MB. **The levels kept
resident cost 162 MB on gra4** (levels 1 and 2, 108 bytes a vertex, three
vertices a triangle: 19% of the allocation), 345 MB on lut4 and 534 MB on
sig2. In his flights every level was drawn on each of the three maps
(gra4's level 2 rarely: 168 cell draws in 8,883 frames), so loading only
the levels in reach saves nothing there without streaming them.

**Proposed, not built** (no clear win with no visible change; the
questions are the owner's): drop the levels on a sheet where they save
little (gra4's keep 0.81 and 0.69 of the triangles: 162 MB for 0.6% of the
vertex work); quantise the morph so morphing cells merge (back up to 17-38
draws a frame, no shading); cull the near cells finer (on gra4 80% of the
sheet triangles handed to the device fall outside the view, 45% on lut4,
51% on sig2).

## Amendment (L12d, 2026-10-23): the small saving is the culling's, not the levels'; the near ground culled in sub-cells

A placeholder amendment to this ADR; no `RULE` byte, no stored setting. The
owner, told that gra4's levels save 0.6% of its vertex work for 162 MB:
"Is that tiny saving actually representitive of some shortcoming of the
LOD/culling system that we have in place perhaps? I'd be skeptical of this
before we consider throwing it out." Of L12c's two levers: "Both sound like
sensible levers to test." His Q1, the blend: "I can't notice any difference
so by all appearances I'd say that it's working perfectly." Counts, not
timings: the paths to time are the coordinator's
(`tools/world-review/ground_cost_paths.py`, builds `head-off`, `head-steps`,
`head-subcells`, `head-both`, flights `gra4-s10`, `lut4-s10`, `sig2-s10`).

**The instrument, extended** (`crate::ground_tally`). Each line adds, by
bucket, the cells' triangles whole at the level drawn and, of what is
handed over, those whose own box (corners and morph targets) the view's
frustum or the cascade's slab keeps; and the relief ground's triangles in
the tiles the view keeps, with those whose every corner lies at least a
metre under a remade sheet's surface (the sheet sampled in plan on 4 m
squares). `tools/remake/sheet_lod_limits.py` reruns the builder's
reduction, as built and with one rule changed at a time, with a census of
what holds each edge left. Run under Blender's own Python it reproduces
every sidecar's counts (all 12 sheets checked); under the system Python it
lands 16 triangles off.

### 1. What limits the levels

Each map's levelled sheets: the share of the full mesh's triangles each
level keeps, as built and with one rule changed, at the same error bounds
(0.35 m of plane error for level 1, 1.25 m for level 2: 0.7 and 0.9 of a
pixel at 500 m and 1,400 m under the 60-degree view at 1080 rows):

| | built | onto pinned vertices | cells' pins left out | welded, no UV checks (ceiling) |
|---|---|---|---|---|
| gra4 (TL1GRAVB, 331,865) | 0.81 / 0.69 | 0.79 / 0.65 | 0.81 / 0.69 | 0.75 / 0.58 |
| lut4 (2 sheets, 1,032,716) | 0.58 / 0.45 | 0.57 / 0.42 | 0.58 / 0.44 | TL1LUTRB 0.55 / 0.36 (built 0.57 / 0.45) |
| sig2 (9 sheets, 1,380,800) | 0.68 / 0.52 | 0.64 / 0.46 | 0.67 / 0.50 | TL1SIGCF 0.56 / 0.31 (built 0.67 / 0.51) |

- **The error bound holds gra4's levels**, not the pins or the budget.
  Welded (the UV charts' copies one vertex, every pin but the true borders
  and creases gone), TL1GRAVB's bulk still stops at 0.73 and 0.53. Of its
  edges left, 71% (level 1) and 68% (level 2) are refused by the error
  bound: the sheet is bumpy at the scale of a third of a metre. The 0.55
  target never binds (under 1% of the edges left could still collapse).
- The cells' own pins cost 0.5-1.6 points of the share. A cell's own
  triangle count does not limit (2 of the bulk's 41 cells hold under 500).
- **The UV charts' seams hold lut4's and sig2's level 2.** Their split
  copies open the mesh along every 16 m chart, and the builder refuses any
  edge with a pinned end. Collapsing a free vertex onto a pinned one (which
  never moves) gains 2-6 points. A seam-aware collapse could approach the welded
  ceiling (lut4's level 2 from 0.45 to 0.36, sig2's from 0.51 to 0.31), past
  1,400 m only. That needs the sidecars rebuilt (headless Blender, the
  builder's acceptance checked again): a question for the owner, not built.
- The 6 m morph cap holds TL1GRAVB's third primitive (55,638 triangles,
  0.92 and 0.91; the cap is the first reason left).

### 2. Where the drawn triangles sit, and how much is off screen

Per frame on his three flights (self-test replays in his environment,
every checkpoint matched), the view's sheet triangles by the cell's
distance band, handed over / with their own box in view:

| | under 500 m | 500-900 m (full level, morphing) | past 900 m | cascades | relief under a sheet |
|---|---|---|---|---|---|
| gra4 | 42,038 / 17,202 | 27,702 / 20,969 | 25,011 / 19,824 | 151,543 / 94,582 | 37,096 of 138,155 |
| lut4 | 92,287 / 52,140 | 106,444 / 85,497 | 136,748 / 117,720 | 287,874 / 137,267 | 84,355 of 143,099 |
| sig2 | 18,150 / 10,073 | 21,681 / 19,228 | 289,012 / 260,475 | 79,817 / 51,817 | 16,301 of 146,186 |

- On gra4 **74% of the view's sheet triangles lie within 900 m**, where the
  levels draw the full mesh by design. **59% of those under 500 m are off
  screen**: the cells are 496 by 236 m and the eye stands in one. The
  cascades hand over 38% (gra4) and 52% (lut4) of their sheet triangles
  outside their own box. **This is the shortcoming** behind the small
  saving: a cull the size of a cell, not the levels.
- L12c's "80% outside the view" (the device's clipper, in against out)
  counts more than what is off screen. By each triangle's own box 39% of
  gra4's are off screen; the device drops the rest itself (hypothesis:
  back-facing, or covering no sample).
- The levels draw nothing near twice: a morphing cell is one range of one
  level, its targets taken in the vertex stage. **The relief ground is
  drawn under the sheets**: 27% (gra4), 59% (lut4) and 11% (sig2) of the
  relief triangles the view keeps lie a metre or more under a sheet. The
  relief costs 414-439 k vertex shader runs a frame in the view, more than
  gra4's sheet (285 k). Not built: it is the relief's own tiles and a hot
  file (a question for the owner).

### 3. Lever 2, the near ground in sub-cells: built, **on by default**

`MERCS_SHEET_SUBCELLS=<n>|off` (`resident_world::sheet_level_cells`): each
cell's full level is put in the list in `n` by `n` sub-cells (by each
triangle's middle over the cell's plan, stably), each boxed over its
corners and morph targets. A cell drawn at the full level (within 900 m)
hands over only the sub-cells the view or the cascade keeps, neighbours
merged. Coarser levels, and `off`, are L12's whole cells in L12's order.
**Default 4.** Per frame on his flights, off against 4:

| | vertex shader runs (all) | view sheet triangles | cascade sheet triangles | sheet draws (view + cascades) |
|---|---|---|---|---|
| gra4 | 1,900,692 → 1,730,311 (-9.0%) | 94,750 → 72,857 | 151,543 → 116,643 | 28.1 → 50.6 |
| lut4 | 3,060,708 → 2,583,112 (-15.6%) | 335,479 → 287,259 | 287,874 → 176,895 | 49.3 → 61.4 |
| sig2 | 2,863,009 → 2,811,360 (-1.8%) | 328,842 → 320,983 | 79,817 → 70,460 | 69.1 → 77.1 |

The device's clipper output is the same to the primitive in the view and
in the cascades (gra4 19,005.1 and 94,540.0 a frame either way): nothing
that reaches the screen or a shadow is left out. 2 by 2 saves 5.7% and
10.8% (gra4, lut4) for 5 and 4 more draws; 8 by 8 saves 1.9% and 2.1% more
than 4 for 38 and 17 more draws. **Frames:** the self-tests of gra4, lut4,
sig2, mou1 and sur1 with 4 are the base's to the pixel (RGB); the
must-differ control (`MERCS_TEXTURE_FILTER=nearest`, gra4) differs by
16,038,767 px. Fragment shader runs move by -0.1% to +0.1% (the order
within a cell).

### 4. Lever 1, the morph in steps: built, **off by default**

`MERCS_SHEET_MORPH_STEPS=<n>|smooth`: a cell's morph fraction rounded to
`n` steps (step 0 is the still level), so neighbouring morphing cells at
one level and step merge. Default `smooth` (W5b's). Sheet draws a frame:

| | smooth | 8 steps | 4 steps |
|---|---|---|---|
| gra4, his flight (view / cascades) | 11.0 / 17.1 | 10.0 / 16.2 | 9.3 / 15.7 |
| lut4, his flight | 30.6 / 18.7 | 24.4 / 17.5 | 20.9 / 16.9 |
| sig2, his flight | 52.1 / 17.0 | 44.4 / 15.3 | 42.5 / 14.9 |
| mou1, review views (view mean / most) | 66 / 255 | 42 / 140 | 36 / 110 |
| sur1, review views (view mean / most) | 104 / 256 | 64 / 185 | 50 / 144 |

No triangle or vertex fewer. **The picture changes.** On a 48-frame walk,
5 m a frame through the 500-900 m band, 8 steps differ from smooth by at
most 14,218 px a frame on gra4 (mean 6,811; about 10 a frame by more than
16 levels) and 204 on lut4. The levels themselves differ from the full
mesh by 34,341 and 822 there, which the owner cannot see. 4 steps: 20,887
and 318. The frame-to-frame excess over smooth stays within the walk's
noise (184 px of 1.2 M changing). Whether a step shows is his to fly; the
clips are on the share (`imports/remake/world/l12d/clips`).

### Levers and presets

`MERCS_SHEET_SUBCELLS` (default 4) and `MERCS_SHEET_MORPH_STEPS` (default
`smooth`): presentation only, both presets; Classic draws no remade sheet.
`MERCS_SHEET_SUBCELLS=off` gives the frames and draws from before L12d.

## Amendment (L12e, 2026-10-24): the relief left out under the sheets; the morph in eighths by default

A placeholder amendment to this ADR; no `RULE` byte, no stored setting,
presentation only. The owner's Q18 of stage 11 (the relief ground drawn
under the remade sheets; a lane to leave out what a sheet covers): "Yes,
certainly." His Q16, the morph steps explained: "The morph steps sound
fine to me. Also ok. I also just took another test flight on mou1 and
couldn't see any noticiable difference so it's presumably fine also."
Counts, not timings: the paths to time are the coordinator's
(`tools/world-review/ground_cost_paths.py`, builds `head-drawn` and
`head-left`, flights `gra4-s11`, `lut4-s11`, `mou1-s11`, `sig2-s10`).

### 1. What covers a relief tile

`crate::relief_under_sheets`, computed once a map at load, per remade
sheet, on the relief's own 4 m lattice, from every triangle the sheet can
draw: the full level, W5b's two coarser levels and the morph between them
(a morphing triangle lies within the box of its corners and their targets).
Per lattice cell: the lowest and highest height any of them draws; whether
a border edge touches it (welded by position across the sheet's
primitives, at every level, swept over its morph); whether the full
level's triangles wind round its sample point (none: outside the sheet or
in a hole); whether a keyed primitive reaches it. A relief tile is
**covered** when one sheet clears its drawn relief by a metre over every
cell: inside the tile a cell's own four corners, along an edge the edge's
two whole rows (the device snaps an edge's vertices onto a coarser
neighbour's). Decided once a tile, from its own drawn heights, the first
time a view keeps it.

**The border, sealed or open.** Each border edge is measured against the
relief drawn under it at every level the relief draws (0-5), exactly: at
its ends and wherever it crosses a lattice line or a cell's diagonal. On or
under it (within 1 cm, W3s's tolerance) it **seals**; above it, it is
**open**. lut4's valley rims stand up to 358 m above the relief, which runs
on under them; sig2's canyon walls' tops up to 198 m. A sheet-wide rule
("every border seals") would cover nothing on lut4.

**What a view leaves out.** From the view's eye: a covered tile with no
open border of any sheet nearer the eye, in plan, in the directions the
tile spans (a table of 4,096 directions, built for each view), unless the
eye stands under a sheet (in a cell some triangle reaches, below the
highest it draws: then the view leaves nothing out).

**Why that is exact.** Follow a ray from the eye to a point of a left-out
tile, a metre under a sheet. The first place it goes below anything is the
sheet's surface (drawn, opaque: the ray stops), the drawn relief (it stops
there), or a sheet's border, passing under it. Under a sealed border is
under the relief, which stopped it first; an open border is never nearer
the eye than the tile in the tile's directions. The views draw a sheet
whenever its box is in the frustum (L10, past the far distance under
Enhanced), and the crossing lies in the frustum whenever the point does.
So only the GPU world's views leave tiles out (the view cull,
`device.holds_world()`), and only with the sheets drawn whole
(`DrawReach::whole_sheets`). The panes and the image enhancement view
(the original's faces through the stage), the CPU stage, Classic,
`MERCS_SHEET_REACH=view` and **the shadow cascades** (which keep the far
distance's cull of a sheet: a tile there may cast where its sheet does not)
draw every tile as before. The simulation's support and collision read the
relief and the sheets, never the draw.

**The exception: the sheets' own pinholes.** The argument needs the sheet
drawn without a hole wherever it covers. Where the drawn sheet leaves a
pixel's centre uncovered, the base showed the relief through it (a dark
sparkle); now the ray runs on under the sheet and out to the fogged sky (a
dark red one). Measured on his whole flights by the device's own passing
samples, every label, frame by frame (section 2): gra4, mou1 and sig2 none
in 24,489 frames; lut4 one pixel in each of 4 frames of 4,683. Dumped,
frames 627 and 756: (41, 9, 4) to (40, 7, 2) in the far red fog, and
(19, 5, 3) to (40, 7, 2) on the valley floor about 1.4 km out, each a
one-pixel sparkle in both builds. Demonstrated, with controls: not the
morph (the same 4 frames with `MERCS_WORLD_SHEET_LOD=off`); not triangles
facing down (a build keeping every cell a down-facing triangle reaches
moved none, and cost lut4 5% of the saving, so it was not kept); 3 of the 4
come through borders the rule counts as sealed (a build counting every
border open removes them, and a quarter of lut4's saving with them), and
frame 756's through a hole that no border edge of the welded mesh marks.
Which drawn edge leaves those pixels open is not established (a
hypothesis: two triangles' shared edge rasterised from differently placed
copies). Every self-test, walk and headset eye below is 0 px.

Per map (each map's head self-test with
`MERCS_RELIEF_UNDER_SHEETS_CENSUS=1`; tiles counted over each sheet's box at
each level; **the controls** are the tiles kept only by a border or by a
hole or the sheet's outside, which would be covered with those flags
ignored, and fire on every map with a covered tile):

| map | sheets | border edges sealed / open | covered tiles by level 0-5 (of those in the sheets' boxes) | controls: kept by a border / by a hole or outside | kept by the clearance |
|---|---|---|---|---|---|
| sig2 | 9 | 6,226 / 8,990 | 158/20,062, 4/4,887, 0/1,140, 0/246, 0/44, 0/5 | 40 / 23,509 | 2,673 |
| lut4 | 2 | 2,494 / 1,198 | 4,768/4,900, 1,146/1,190, 248/272, 45/56, 7/12, 0/2 | 44 / 43 | 131 |
| lut3, lut6 | 2 | 2,524 / 1,168 | as lut4 | 44 / 43 | 131 |
| gra4 | 1 | 729 / 572 | 1,436/1,708, 335/390, 71/90, 12/14, 2/3, 0/0 | 0 / 110 | 239 |
| gra2 | 1 | 1,301 / 0 | 1,429/1,708, 334/390, 71/90, 12/14, 2/3, 0/0 | 0 / 110 | 247 |
| gra1 | 1 | 543 / 245 | 221/580, 41/126, 5/28, 0/3 | 0 / 255 | 215 |
| iva3, iva5 | 2 | 1,462 and 1,751 / 2,723 and 2,434 | 3,069/4,740, 716/1,136, 145/276, 23/58, 2/12, 0/2 | 186 / 1,413 | 670 |
| iva1 | 3 | 1,145 / 1,589 | 1,611/2,550, 360/583, 68/122, 9/25, 0/3 | 0 / 627 | 608 |
| tra1-tra4 | 25 | 787-943 / 2,985-3,141 | 144/416, 9/54, 0/1 | 9 / 13 | 296 |
| sur1 | 10 | 99 / 3,500 | 586/1,463, 102/308, 9/50, 0/6 | 12 / 628 | 490 |
| mou1 | 6 | 583 / 1,775 | 176/978, 22/224, 2/44, 0/6 | 0 / 241 | 811 |
| rec1 | 5 | 313 / 1,149 | 174/502, 27/109, 2/22, 0/2 | 0 / 160 | 272 |

A covered tile is left out only where the eye's sight allows: the dunes
(tra, sur1, mou1) and sig2's canyon walls are mostly open borders round a
few covered tiles; lut4's valley floor and gra4's and iva3's mountains
cover most of what lies under them. TL1WHAMO (sig2's hill) is closed (its
underside in the floor plane) and covers nothing.

The first frame's tiles drawn, his stage 11 environment: lut4 271 to 144,
lut3 and lut6 256 to 149, gra4 237 to 136, gra2 292 to 229, iva3 and iva5
213 to 170, rec1 289 to 278, gra1 284 to 278, tra1-4 284 to 283; sig2, iva1,
sur1 and mou1 none (the eye stands where the dunes' and canyon's open
borders face it, or the covered tiles are off screen); spa1-3 draw no
relief.

### 2. What it saves, on his flights

Self-test replays of his flights in their own launch.json (stage 11's for
gra4, lut4 and mou1; stage 10's sig2 flight), every checkpoint matched, the
ground tally and the device's counts on (`MERCS_GROUND_TALLY`,
`MERCS_GROUND_TALLY_GPU`), the relief drawn (`MERCS_RELIEF_UNDER_SHEETS=drawn`)
and left out. A frame:

| | gra4 (4,083 frames) | lut4 (4,683) | mou1 (15,123) | sig2 (5,283) |
|---|---|---|---|---|
| the view's relief triangles | 130,837 → 80,414 (-38.5%) | 143,318 → 83,924 (-41.4%) | 134,402 → 134,328 | 146,186 → 145,273 (-0.6%) |
| of them a metre under a sheet (L12d's census) | 56,374 → 5,951 | 83,866 → 24,472 | 21,358 → 21,283 | 16,301 → 15,389 |
| the view's relief vertex runs | 392,512 → 241,242 | 429,953 → 251,771 | 403,207 → 402,982 | 438,557 → 435,820 |
| its primitives through the clipper | 114,702 → 71,892 | 125,614 → 74,161 | 117,118 → 117,055 | 128,466 → 127,792 |
| its fragments | 39,468 → 35,465 | 45,303 → 29,622 | 564,909 → 564,909 | 344,092 → 344,022 |
| its passing samples | 18,070.6, equal | 1,829.4 (4 fewer in all) | 513,178.6, equal | 323,102.1, equal |
| the cascades' relief vertex runs | 45,939, equal | 417.5, equal | 194,780, equal | 372,091, equal |
| **the whole frame's vertex runs** | 1,878,087 → 1,726,816 (**-8.1%**) | 2,222,248 → 2,044,065 (**-8.0%**) | 1,794,192 → 1,793,968 | 2,849,603 → 2,846,866 (-0.1%) |
| the whole frame's passing samples, every label | equal, every frame | 4 frames differ by one sample | equal, every frame | equal, every frame |
| draws | 31.6, equal | 41.8, equal | 35.7, equal | 55.3, equal |

The relief is one instanced draw a view, so no draw is saved. The passing
samples (the device's occlusion count, every label: what reaches the
screen) are equal frame by frame on gra4, mou1 and sig2; on lut4, in frames
627, 756, 1,387 and 1,471, one sample moves from the relief to the sky (the
sky draws in two layers, so its count rises by 2): the sheets' pinholes,
section 1. mou1's dunes and sig2's canyon walls are mostly open borders
facing the eye, so little is left out there.

**Frames**, RGB against `wave5-stage11.exe` (the morph pinned `smooth`, as
the base draws it), his stage 11 flight environment (each map's
`Fly-Wave5Stage11.ps1 -DryRun`), `MERCS_MECHS=remade`, 1920x1080:
- the self-test on all 20 remade maps (sig2, lut3, lut4, lut6, tra1-4,
  gra1, gra2, gra4, iva1, iva3, iva5, sur1, mou1, rec1, spa1-3): 0 px,
  16 frames each; `MERCS_RELIEF_UNDER_SHEETS=drawn` on lut4: 0 px;
- the headset's eye (`--probe vr-box-review`, 2,364 px, the stand-in's
  lens) and the desktop at 100, 400 and 1,000 m on lut4 (tiles drawn 282
  to 144), gra4 (243 to 192) and sig2: 0 px;
- 48-frame walks (with the review's 20 views) on gra4 (260 to 163 tiles in
  the first), lut4 (279 to 169) and mou1: 0 px;
- the must-differ control `MERCS_TEXTURE_FILTER=nearest`: gra4 16,044,224
  px, lut4 12,347,109, the eyes 14.1-16.4 M.

### 3. The morph in eighths by default

`MERCS_SHEET_MORPH_STEPS` is 8 unless the lever says `smooth` (or a
count): his Q16 answer, as he flew mou1. L12d's counts stand (sheet draws a
frame: gra4 11.0 to 10.0, lut4 30.6 to 24.4, sig2 52.1 to 44.4; mou1's
busiest review view 255 to 140). The self-tests against the base
(`wave5-stage11.exe`, smooth): gra4 6,267 px over 16 frames, lut4 5,442,
sig2 800, mou1 24,911, where cells morph; the 48-frame walk on lut4 at
most 204 px a frame, and its frame-to-frame change exceeds the smooth
walk's by at most 8 px. Clips, smooth left and eighths right:
`imports/remake/world/l12e/clips/`.

### Levers and presets

`MERCS_RELIEF_UNDER_SHEETS=drawn` draws every relief tile again (the frames
and draws before L12e); `MERCS_RELIEF_UNDER_SHEETS_CENSUS=1` prints the
census at load. `MERCS_SHEET_MORPH_STEPS=smooth` gives W5b's continuous
morph back. Presentation only, both presets; Classic draws no remade sheet,
so neither reaches it.

## Amendment (L12g, 2026-10-24): the shadow cascades cull the sheets and the relief alike, and leave out the covered relief; there is none to leave out

A placeholder amendment to this ADR; no `RULE` byte, no stored setting,
presentation only. The owner's Q10 of stage 12, asked whether the relief
under the sheets should leave the shadow passes too: "Yes, leave it out
there too. We want to ensure that we're culling anything that won't be
seen. I don't want any unnecessary/unseen work hitting the GPU or CPU
wherever possible." Counts, not timings.

**The finding first.** Both steps are built and exact, and on every remade
map they leave out nothing: **a shadow cascade never draws a relief tile a
sheet covers.** The relief's mask (`mercs_terrain::mask`: "zero near
anything a mission put there") keeps the ground in the floor's plane under
the mission's terrain sheets, and N18's cascades never draw a tile wholly in
the floor's plane (`relief_ground`, "a tile wholly in the floor's plane
shadows nothing"). Every covered tile a cascade's box holds is such a tile;
every relief tile a cascade draws is uncovered. The relief work the
cascades do (sig2's 372,091 vertex runs a frame, L12e's figure) is relief
outside the sheets or in tiles that straddle a sheet's edge.

### 1. The cascades consistent: a remade sheet culled by its own box

L12e's "the cascades cull the sheets by the far distance but the relief by
its box", read in the code: a cascade's gather (`reach::DrawReach::visible`
through the cascade's slab, its depth the slab's) culls each placed body by
its sphere, and **a sheet's sphere is the archive's faces'**
(`reach::PlacedBody`), not the remade sheet's that stands for them; the
remade sheet's cells are then culled by their own boxes
(`ResidentWorld::record_where`), the relief by each tile's own box
(`modern_shadows::box_in`). Where a remade sheet reaches past the archive's
sphere, the sphere could turn away a sheet whose own box lies in the
cascade. Now (`modern_shadows::world_casters`) a remade sheet the sphere
turns away is gathered again where the cascade keeps its own box, and its
cells are culled by theirs as before: the sheets and the relief by the same
test, each by its own box. The ground tally counts, per cascade, the remade
sheets the sphere turned away and of them those whose box the cascade
keeps: up to 35 a frame turned away (tra1-4's self-tests), **none ever kept
by its box**, on all 17 relief maps' self-tests and every frame of his four
flights. So the shadow maps are unchanged, measured (section 3).

### 2. The covered relief left out of the cascades

`relief_under_sheets::Shade`, L12e's rule turned to the light. A cascade's
map keeps, for each texel, the depth nearest the light; a relief point
changes it only where nothing nearer the light covers the same texel. A
cascade leaves out a tile L12e's cover covers when (a) no border of any
sheet, **sealed or open**, nor any keyed primitive lies towards the light
within the strip the tile sweeps towards it in plan, low enough that a ray
from the tile's lowest point to the light could pass under it; (b) every
corner of the tile's box, moved towards the light until it rises to the
sheets' highest point, stays a metre inside the cascade's box on the light's
side; (c) the light rises at least 0.01 of its travel. Then a ray from any
point of the tile towards the light starts under the covering sheet and must
cross a drawn, opaque sheet before it rises above the sheets: at the same
texel (the map is orthographic along the light), nearer the light, inside
the cascade's box, so drawn there (section 1 keeps the crossing's sheet and
cell). Sealed borders are kept clear too, unlike L12e's view rule: the
relief under a sealed border stops a view's ray, but a cascade does not draw
a tile in the floor's plane, so it may not stop the light's. The known
exceptions are L12e's pinholes and the casters' slope-scaled depth bias
(1.5 a texel's slope, unclamped), which could in principle push a crossing
nearly edge-on to the light behind the relief under it. The borders are
laid out once a light (8 m bins across its way, each sorted along it), and
the verdicts are counted: uncovered, kept by the box, kept by a border, left
out.

**What it leaves out: nothing.** The census (each map's head self-test,
his stage 12b flight environment, `MERCS_GROUND_TALLY`; means a frame):

| map | view: tiles left out of drawn | cascades' tiles drawn (c0/c1/c2) | of them uncovered | left out | floor-plane tiles in the cascades' boxes / of them covered | sheets turned away by the sphere / kept by their box |
|---|---|---|---|---|---|---|
| gra1 | 9 of 263 | 7/48/407 | 463 | 0 | 31 / 23 | 0 / 0 |
| gra2 | 77 of 206 | 8/39/343 | 390 | 0 | 103 / 96 | 0 / 0 |
| gra4 | 124 of 133 | 0/0/90 | 90 | 0 | 328 / 327 | 0 / 0 |
| iva1 | 0 of 277 | 6/33/340 | 378 | 0 | 116 / 110 | 5 / 0 |
| iva3, iva5 | 73 of 175 | 0/0/1 | 1 | 0 | 401 / 386 | 0 / 0 |
| lut3, lut6 | 108 of 158 | 0/0/0 | 0 | 0 | 459 / 418 | 0 / 0 |
| lut4 | 124 of 151 | 0/0/0 | 0 | 0 | 454 / 414 | 0 / 0 |
| mou1 | 0 of 277 | 7/43/358 | 408 | 0 | 79 / 0 | 14 / 0 |
| rec1 | 7 of 279 | 6/43/386 | 435 | 0 | 70 / 42 | 10 / 0 |
| sig2 | 0 of 275 | 0/14/386 | 400 | 0 | 96 / 2 | 15 / 0 |
| sur1 | 0 of 280 | 5/40/405 | 451 | 0 | 53 / 38 | 21 / 0 |
| tra1-tra4 | 2 of 276 | 0/0/59-115 | 59-115 | 0 | 380-436 / 87 | 35 / 0 |

Every relief tile a cascade draws is uncovered (the verdict "uncovered" for
all of them, so no tile ever reaches the border or box tests on these
maps); the covered tiles in the cascades' boxes (gra4 327, lut4 414, iva3
386 a frame) are all in the floor's plane and were never drawn. The
view's own left-out tiles are L12e's, unchanged.

**On his flights** (self-test replays in each flight's own `launch.json`,
every checkpoint matched; the cascades' old passes, `views`, against the
head; a frame):

| | gra4 (stage 12b, 7,323 frames) | lut4 (stage 12b, 4,143) | mou1 (stage 11, 15,123) | sig2 (stage 10, 5,283) |
|---|---|---|---|---|
| relief tiles drawn, c0 / c1 / c2 | 0 / 0 / 24.3 | 0 / 0 / 0.3 | 2.1 / 11.9 / 112.8 | 4.9 / 34.2 / 203.1 |
| relief triangles, c0 / c1 / c2 | 0 / 0 / 12,435 | 0 / 0 / 163 | 1,063 / 6,092 / 57,772 | 2,528 / 17,509 / 103,994 |
| relief vertex runs (the device's), c0 / c1 / c2 | 0 / 0 / 37,305 | 0 / 0 / 490 | 3,190 / 18,275 / 173,315 | 7,585 / 52,526 / 311,981 |
| of the triangles, a metre or more under a sheet (L12d's census) | c2: 2,880 | c2: 158 | 9 / 243 / 5,520 | 0 / 262 / 12,429 |
| tiles left out | 0 | 0 | 0 | 0 |
| tiles drawn that a sheet covers | 0 | 0 | 0 | 0 |
| floor-plane tiles in the cascades' boxes / of them covered | 191.8 / 190.8 | 250.6 / 226.6 | 101.3 / 0.8 | 27.2 / 3.9 |
| sheets turned away by the sphere / kept by their box | 0 / 0 | 0 / 0 | 11.0 / 0 | 10.5 / 0 |

Every count is the same with the head and with `views`. The relief under a
sheet that the cascades still draw (sig2's 12,429 triangles a frame in c2,
12%) lies in tiles that straddle a sheet's edge, partly outside it: the
relief is one instanced draw of whole tiles, so a tile is drawn or not.
The headset's eye (the stand-in, `--probe vr-box-review`): section 3.

### 3. The shadow maps, measured

**The instrument** (`hardware::shadow_map::digest`):
`MERCS_SHADOW_DIGEST=<file>` copies out every layer a pass draws and writes
its 64-bit hash over the depth texels' bits, with the texels a caster wrote;
`MERCS_SHADOW_DIGEST_DUMP` and `MERCS_SHADOW_DIGEST_PASSES` write chosen
passes' layers whole. Two builds replaying one recording draw the same
passes in order, so their lines compare pass by pass. A unit test's control:
one texel's last bit moves the hash. The device's counts now label each
cascade's casters apart (`shadow_relief_c0` ...).

**The maps, every pass of his four flights** (the replays above, the
digest on), against the build before L12g with the same instrument
(`5135183b`'s and `1f1f1614`'s client, the passes before L12g):

| | passes | layers drawn | the head | `views` | section 1 alone (`d065d776`) | the control |
|---|---|---|---|---|---|---|
| gra4 | 7,324 | 18,311 | all equal | all equal | all equal | 3,663 differ (c2) |
| lut4 | 4,144 | 10,361 | all equal | all equal | not run | all equal (its cascades draw 0.3 relief tiles a frame: nothing to remove) |
| mou1 | 15,124 | 37,811 | all equal | all equal | not run | 17,866 differ |
| sig2 | 5,284 | 13,211 | all equal | all equal | all equal | 12,047 differ (c1: 1,287,221 texels written, 315,012 under the control) |

The last cascade is drawn every other frame (N19), hence its half count.
The control leaves the cascades' relief out (sig2's c2 from 311,981 vertex
runs a frame to none) and moves the maps wherever the cascades draw relief;
on lut4 they draw almost none, so even the control moves nothing there.

**Frames**, RGB against `wave5-stage12b.exe`, his stage 12b flight
environment (`Fly-Wave5Stage12b.ps1 -DryRun`), `MERCS_MECHS=remade`,
1920x1080, 16 frames a self-test: 0 px on gra4, lut4, sig2, mou1, iva1,
iva3, gra2, tra1, sur1 and rec1; the must-differ control
`MERCS_TEXTURE_FILTER=nearest` 16,044,224 px (gra4) and 19,469,610 px
(sig2). **The headset's eye** (`--probe vr-box-review`, the stand-in's
lens, 2,364 px, 6 frames each with the desktop at 100, 400 and 1,000 m):
0 px against the base on lut4 (a Timber Wolf), gra4 (a Cicada) and sig2 (a
Kit Fox), the nearest control 14.1-16.4 M px; the digests of `views` and
the head byte for byte equal on each; the cascades' relief a frame, the
same either way: lut4 0 / 0 / 18.0 tiles (9,216 triangles in c2), gra4
0.4 / 4.2 / 72.8 (205 / 2,150 / 37,274), sig2 7.8 / 35.0 / 442.2 (3,994 /
17,920 / 226,406), none covered, none left out; the covered tiles in the
cascades' boxes all in the floor's plane (gra4 c2 343 a frame, lut4 372).
mou1 (a Vindicator): 0 px, the nearest control 14,030,633 px, the digests
equal. The cascades' control in pictures is weak where the maps' is
strong: with `MERCS_RELIEF_UNDER_SHEETS=control` the self-test frames move
0 px on gra4 and 76 px on sig2 (the relief's own shadows barely reach those
frames), while the maps move in thousands of layers (above); so the maps'
digest, not a frame, is the instrument for this step.

**Checks.** `--probe all sig2scn1` under both world renderers, ground detail
off and 20: all passed (94 and 93 checks). The 11 standard replays: 70 of
70 checkpoints each. The client's archive suite (its GPU phase, the archive
environment): 234 passed, 4 failed, the same 4 as at stage 11 (the line of
fire, m6's pending salvage, n21's snag census, the composition reference
shader). mercs-client's tests: 972 passed, 0 failed. Pictures, digests and
logs: `imports/remake/world/l12g/` (`renders-1`, `boxes-1`, `evidence-1`).

### Levers and presets

`MERCS_RELIEF_UNDER_SHEETS=views` keeps L12e's views and the cascades'
passes before L12g (the sheets culled by the archive's sphere, every
non-flat tile drawn); `drawn` draws every tile everywhere, as before L12e.
`MERCS_RELIEF_UNDER_SHEETS=control` is the must-differ control, not exact:
the cascades leave out every tile the rule judges, covered or not.
`MERCS_SHADOW_DIGEST` (above) is an instrument. Presentation only, both
presets; Classic draws no remade sheet.

## Amendment (relief-cull, 2026-11-15): the views ask the open borders tile by tile, not a table a view

A placeholder amendment to this ADR; no `RULE` byte, no stored setting,
presentation only, Enhanced only as before (Classic draws no remade sheet).
Round twenty-four's lane relief-cull (`notes\relief-cull-brief.md`).

### Why

Remaking a scene's terrain sheets made the GTX 960's CPU frame slower, not
its GPU's: on out1 (terrain-1's 139 sheets, `geometric-rollout.md`'s
terrain-1 *The GTX 960*) the whole frame went 16.30 to 20.85 ms at the
start and 21.65 to 25.65 ms on the hill, the GPU +0.9 and +0.3 ms; the
frame split's `relief ground` 2.715 ms against 0.214 with
`MERCS_RELIEF_UNDER_SHEETS=drawn`, which drew the same picture with the
GPU unchanged. The cascades' L12g judge cost nothing there (`casters:
ground` 0.239 against 0.235 ms).

### 1. Where the time went

The frame split now times the cull's own share of its part (`in relief
ground: the cull`: the view's table or grid and every tile's judgement,
the clock read round each; `in casters: ground: the cull`, the cascades')
and counts the covered tiles a view judges against its eye. With L12e's
table kept behind `MERCS_RELIEF_UNDER_SHEETS=table` in the same build, the
R2 (section 3's runs) gave the table's share as the whole of the change:
out1 2.488 ms of its view's 2.708, out1's hill 2.494, med1 1.433, sig1
0.867, lut4 0.411 a frame. It is the **table itself, built for every view
whether or not a covered tile is in sight**: L12e filled 4,096 directions
from every open border of every sheet, five `atan2`, five `hypot` and a
`Vec` each (out1's 9,146 open borders: each crater's rim and bowl are
separate sheets, so their shared crest counts as an open border twice, at
every level; med1 5,318; sig1 2,961; lut4 1,198). The tiles it then judged
were few where it cost most: about 1 covered tile a frame on out1 (2 on the
hill, 2 on med1), none left out; 18.5 on sig1 (15.7 left out); lut4 160.6
(146.0 left out). The main view is the only one that judges (one view a
frame in these runs); the cascades' L12g judge, laid out once a light and
kept, cost 0.015 ms on out1 and 0.001 on lut4, so it was left as it is.
Not the cover's own test either: it is decided once a tile, the first time
a view keeps it.

### 2. The rule: the hull of the eye and the tile

A view leaves out a covered tile (section L12e's *What covers a relief
tile*, unchanged, decided once a tile) when **no open border of any sheet
meets, in plan, the hull of the view's eye and the tile's square**, unless
the eye stands under a sheet (unchanged: then it leaves nothing out).

**Why that is exact**: L12e's argument, with its last step put plainly. A
ray from the eye to a point of the tile runs, in plan, along the segment
from the eye to the point, which lies in the hull. It passes under a
border edge only where its plan crosses that edge's plan; an open border
that meets no part of the hull meets no ray to the tile. The rest stands
as L12e has it: under a sealed border is under the relief, which stopped
the ray first; the sheet's surface stops it otherwise; the sheets are drawn
whole whenever the crossing is in the frustum.

**It leaves out every tile the table did, and a few more** (short of an
open border passing within the centimetre its box is grown by). The table
asked, per direction the tile spans, for the open border nearest the eye,
and kept the tile when one lay nearer than the tile's farthest corner. A
border meeting the hull at a point lies in the tile's directions (the hull
lies in the wedge the tile spans from the eye) and no farther than the
farthest corner (the hull lies in the disc of that radius), so the table
kept every tile the hull keeps; it also kept tiles with a border in the
wedge's curved cap or across its quantised directions (4,096) that no ray
to the tile crosses. The unit test
(`the_grid_answers_as_every_box_and_the_hull_as_the_table_or_more`):
32,000 random squares from 4,000 random eyes over 12 rings of short edges
and 30 long ones in 4 km, 25,470 kept by both, 5,918 left out by both, 612
by the hull alone, none by the table alone.

**What a view asks.** The open borders' boxes (each over its morph, as
L12e's), every sheet's, are listed once a map in a grid of 32 m cells over
their extent (`Openings`; out1: 9,146 boxes, 167 by 173 cells, 12,053
listings; the cell doubles past 4 M cells), each box grown by a centimetre.
A covered tile's hull (the eye and the square's corners, at most five, by
Andrew's monotone chain; the square alone when the eye is over it) is
walked row by row of the grid, its edges clipped to each row (grown by the
centimetre), and each box listed in the cells it crosses is tested against
the hull exactly (no axis of the box's or of the hull's edges separates
them; touching keeps the tile). The first box met keeps the tile. The unit
test also checks the grid's answer against every box's for all 32,000
hulls. The view's own work is then the eye's under-a-sheet test; the
table, 4,096 directions filled from every open border with five `atan2`
and an allocation each, is gone unless the lever asks for it.

### 3. What it costs and saves on the GTX 960

The R2 (i7-6700T, GTX 960), `census960.ps1`'s self-test cases (terrain-2's
copy: `out1` the start under the default held walk, `out1-hill` stood at
the navigation marker turning slowly, `sig1`, `med1`, `base` = lut4scn1,
`city` = bet1scn1; cockpit, 1920x1080, 20 s), each with its remade
packages (out1 terrain-1's `lods-2026-11-14b`, sig1 and med1 terrain-2's
LOD folder, lut4 the flights' `l12\lods-20261021`; bet1 none), the
variants A B C D then D C B A in one invocation, means of two: the base
(`483ccf06`'s release client), this lane's with `table` (L12e's rule in the
same build), this lane's, and this lane's with `drawn`. Round one is this
section's first build (`35bbbc6f`, the hull alone); round two adds the
eye's clearance (`432cfaba`, below) against the first.

| Case | Variant | CPU frame (ms) | whole frame, median (ms) | GPU busy (ms) | `relief ground` (ms) | the cull's share (ms) |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| out1 | the base | 15.79 | 20.60 | 10.32 | 2.702 | |
| out1 | `table` | 15.79 | 20.65 | 10.24 | 2.708 | 2.488 |
| out1 | this lane's | 13.34 | 18.20 | 10.45 | 0.238 | 0.018 |
| out1 | `drawn` | 13.27 | 18.15 | 10.45 | 0.206 | |
| out1-hill | the base | 19.61 | 25.20 | 13.28 | 2.712 | |
| out1-hill | `table` | 19.59 | 25.20 | 13.28 | 2.711 | 2.494 |
| out1-hill | this lane's | 17.11 | 22.65 | 13.28 | 0.234 | 0.019 |
| out1-hill | `drawn` | 17.20 | 22.80 | 13.29 | 0.207 | |
| sig1 | the base | 12.73 | 26.85 | 16.31 | 1.065 | |
| sig1 | `table` | 12.88 | 26.95 | 16.31 | 1.097 | 0.867 |
| sig1 | this lane's | 11.98 | 26.15 | 16.35 | 0.270 | 0.040 |
| sig1 | `drawn` | 12.22 | 26.10 | 16.34 | 0.227 | |
| med1 | the base | 9.11 | 19.55 | 11.83 | 1.644 | |
| med1 | `table` | 9.16 | 19.60 | 11.81 | 1.652 | 1.433 |
| med1 | this lane's | 7.86 | 18.20 | 11.81 | 0.239 | 0.018 |
| med1 | `drawn` | 7.72 | 18.10 | 11.81 | 0.206 | |
| lut4 | the base | 7.94 | 21.70 | 14.34 | 0.573 | |
| lut4 | `table` | 7.82 | 21.75 | 14.37 | 0.587 | 0.411 |
| lut4 | round one's | 8.07 | 21.70 | 14.34 | 0.438 | 0.267 |
| lut4 | `drawn` | 7.58 | 21.70 | 14.59 | 0.238 | |
| lut4, round two | the base | 8.02 | 21.75 | 14.36 | 0.582 | |
| lut4, round two | round one's | 7.79 | 21.65 | 14.35 | 0.443 | 0.270 |
| lut4, round two | this lane's | 7.88 | 21.55 | 14.33 | 0.324 | 0.151 |
| lut4, round two | `drawn` | 7.62 | 21.75 | 14.57 | 0.238 | |
| sig1, round two | the base | 12.96 | 26.90 | 16.29 | 1.089 | |
| sig1, round two | round one's | 12.04 | 26.15 | 16.32 | 0.273 | 0.040 |
| sig1, round two | this lane's | 12.05 | 26.20 | 16.31 | 0.268 | 0.034 |
| sig1, round two | `drawn` | 12.09 | 26.15 | 16.34 | 0.231 | |
| out1, round two | the base | 15.69 | 20.60 | 10.50 | 2.705 | |
| out1, round two | round one's | 13.49 | 18.25 | 10.45 | 0.240 | 0.018 |
| out1, round two | this lane's | 13.58 | 18.25 | 10.27 | 0.239 | 0.018 |
| out1, round two | `drawn` | 13.23 | 18.20 | 10.47 | 0.205 | |
| bet1 | the base | 8.53 | 19.40 | 11.92 | 0.207 | |
| bet1 | this lane's | 8.47 | 19.40 | 11.91 | 0.208 | |

(The CPU frame is the profile's, the simulation's steps in it: lut4's
steps moved 1.35-1.69 ms between variants, run to run, which is the CPU
column's noise there.) The views' cull now costs **0.02 ms on out1, the
hill and med1** (about 1-2 covered tiles a frame, none left out: what it
leaves out on out1 is nothing, as terrain-1b found, and it no longer pays
2.5 ms to find that), **0.04 ms on sig1** (18.5 judged, 15.7 left out) and
**0.15 ms on lut4** (160.6 judged, 151.3 left out, 67.9 of them by the
eye's clearance alone). On out1 the CPU frame is `drawn`'s to within its
noise. The GPU busy moves 0.2 ms either way run to run at out1's start
(10.32 to 10.45 in round one, 10.50 to 10.27 in round two, `drawn` 10.45
and 10.47), never on the hill. bet1, with no remade sheet, is
unchanged.

**What the cull saves**: on lut4 the relief ground's GPU row 0.59 ms drawn
against 0.37 left out (busy 14.57 against 14.33), and the relief ground's
CPU, drawn whole, 0.238 ms against this lane's 0.324 with its cull (fewer
tiles handed over: the cull's net cost 0.09 ms of CPU for 0.24 ms of GPU,
where the 960 is the GPU's at lut4, 14.3 against 7.9 ms). On sig1 its 15.7
tiles are worth 0.02 ms of the ground's row; on out1 and med1 nothing. So
**the cull stays, and `drawn` is not proposed as the default**: it now
costs under 0.05 ms where it saves nothing and saves the GPU more than it
costs where it leaves out a valley's floor.

**The eye's clearance** (round two): before a covered tile's hull is
walked, the view finds once (when its first covered tile asks) how far from
its eye no open border reaches, by the grid's rings of cells round the
eye's cell out to the nearest box or 2 km (`Openings::clearance`; a cell in
the `r`th ring lies at least `r - 1` cells away), and leaves out at once a
covered tile whose farthest corner lies nearer than that: its hull lies in
the clear disc. The same tiles left out (the disc rule is the hull rule's
consequence; the unit test checks the clearance against every box, exact
within the cap and at least the cap past it, and that no square inside the
clear disc meets a box). The hull's rows are also stepped along each edge's
slope instead of a division a row.

### 4. The pictures

RGB, the self-test's frames on the R2 (`MERCS_SELFTEST_STILLS_AT=2,6,10,14,18`,
the cockpit through the device at those seconds, and the self-test's own
end frames, the chase, cockpit and pitched cockpit through the device and
the stage, the shell's and the cockpit's screens: 15 frames a case), the
base (`483ccf06`) against: the base again (the run-to-run control), round
one's build and `drawn`:

| Case | the base again | this lane's | `drawn` |
| --- | ---: | ---: | ---: |
| out1 | 0 px | 0 px | 0 px |
| lut4 | 0 px | 0 px | 0 px |
| sig1 | 0 px | 0 px | 0 px |
| med1 | 0 px | 0 px | 0 px |
| bet1 | 0 px | 0 px | |

The must-differ control, `MERCS_TEXTURE_FILTER=nearest` on out1: 17,485,058
px over the same 15 frames (0.78-2.06 M a frame). On lut4 this lane's build
leaves out 151.3 covered tiles a frame (5.3 more than the table), on sig1
15.7, and the frames are the same to the pixel; out1 and med1 leave out
none, so their identity says only that nothing else moved. Round two's
build leaves out exactly round one's tiles (the same means, lut4 151.272
and sig1 15.693 a frame); its five cockpit stills against the base: lut4
0 px, sig1 0 px.

Logs and frames: `<lane-scratch>\relief-cull\r2\results\` (each
run's `stdout.log`, `profile.csv`, `environment.txt`; the stills
compared), with the run scripts (`r2-run.sh`, `r2-stills.sh`,
`r2-all.sh`, `r2-round2b.sh`, `clean.ps1`), the comparison
(`compare_stills.py`) and the split's reader (`splits.py`); on the R2
`C:\OpenMercs\fleet-relief-cull` (both clients, terrain-2's
`census960.ps1`, lut4's packages). **A trap found on the way**: a census
run's self-test writes its ~30 end frames into the run's folder (the
script sets `MERCS_RENDER_OUT` there), about 175 MB a run; this lane's 70
runs filled the R2's C: at 03:13 and two runs hung at load. `clean.ps1`
now deletes them after each invocation.

### Levers

`MERCS_RELIEF_UNDER_SHEETS=table` judges by L12e's table again (the
cost's control: the picture the same, the CPU as before); `drawn`, `views`
and `control` as before. The frame split (`MERCS_LIT_SPLIT`) times the
cull's share of its part, `in relief ground: the cull` (a view's, all
views of a frame together) and `in casters: ground: the cull` (the
cascades'), with `n: relief cull judged` (the covered tiles a view judged
against its eye), `n: relief cull left out`, `n: relief cull left out
near` (by the eye's clearance alone), `n: relief cull open borders` and
`n: relief cull cascades left out`. A part named `in ...` is a share of
another part and is not added to the frame's sum again. Presentation
only: the simulation's support and collision read the relief and the
sheets, never what the views draw, and nothing here is on its path.

### Checks

`relief_under_sheets`' tests 11 of 11 (two new: the hull of an eye and a
square; the grid against every box, the hull against the table and the
clearance against every box over 4,000 random eyes and 32,000 squares;
the view test now asserts the table's and the hull's verdicts alike and
the judged counts). The client's whole suite: 1,583 passed, 0 failed, 276
ignored (archive). `cargo clippy --workspace --all-targets -- -D warnings`
and `cargo fmt --all -- --check` clean. Not run: the single-player check
(`lane-sp-check.sh`; nothing on the simulation's path) and the archive
suites (the orchestrator's round; no default the simulation reads).
