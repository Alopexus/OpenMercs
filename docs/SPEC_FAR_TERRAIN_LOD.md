# Far terrain: a level for what lies past the fog

Written 2026-10-29 on the M2 MacBook (branch `mac-perf`). For the asset
pipeline (`tools/remake/world_sheet_lod.py` and its sidecar) and the
client's sheet levels (`crates/mercs-client/src/world_assets/sheet_lod.rs`,
`resident_world/sheet_level_cells.rs`).

## The problem, measured

- On `sig2scn1` the GPU's time follows the remade sheets' farthest level.
  - Lining `MERCS_GROUND_TALLY=<file>` up with the self-test's frames
    (`MERCS_SELFTEST_FRAMES_OUT=<file>`) at 1920x1200:
    - the lightest views draw no level-2 triangles and take about 15 ms of
      the GPU;
    - the heaviest draw 180,000-285,000 and take 19-22 ms.
  - Levels 0 and 1 barely change between the two.
- **All of it lies past the fog's end.**
  - Under Enhanced the fog ends at 1.25 km: `DEVICE_FOG_DISTANCE`
    (50,000 units, `reach.rs:1072`) times the Enhanced range, x2.5
    (`tuned_fog`, `reach.rs`). Other maps may take another gain; the log's
    `fog tuning:` line says which.
  - Past that distance the fog's fraction is exactly 1, so a face's colour
    is the fog's whatever its material, its light or its shadow.
  - Only its outline against the sky shows.
  - The level-1 morph band (1.4-2.2 km) and all of level 2 (past 2.2 km)
    are past it: about 340,000 of the heaviest views' 450,000 sheet
    triangles.
- **What the client can do alone is done.**
  - `MERCS_WORLD_FOG_EXIT=on` (Mac default, the same to the byte) no longer
    lights those faces: about 0.8 ms.
  - Leaving level 2 out altogether took about 2 ms more. That is the
    triangles' own cost (vertex fetch, morph, setup and rasterisation,
    unshared vertices at 312 bytes a face), and only fewer triangles remove
    it.

## Why the levels are not coarser now

- **Level 2 is about half of level 0.**
  - `sig2scn1`'s resident sheets: 1,380,800 / 933,018 / 714,888 faces for
    levels 0 / 1 / 2.
- **The builder's rules hold it there** (`sheet_lod_limits.py` says which
  rule stops each edge):
  - level 2's error bound is 1.25 m;
  - the morph cap is 6 m;
  - every UV-seam copy, open edge and crease is pinned;
  - **every vertex on an 8x8 cell border is pinned at every level**, so
    neighbouring cells at different levels never crack.
- **The runtime takes exactly three levels.**
  - `OMLOD001` is read with a fixed count of 3 (`sheet_lod.rs:177`, `:181`).
  - Each level is a triangle list over the full level's vertices, with
    per-vertex morph targets into the next.
  - The thresholds are fixed by distance alone (`selection`,
    `sheet_lod.rs:261`): 500-900 m morph to level 1, 1400-2200 m morph to
    level 2. Nothing considers the fog's end or a triangle's size on screen.
- **Remade structures have no levels at all.**

## The fix: a horizon level past the fog's end

### What the asset pipeline builds

1. **A fourth level per sheet, the horizon**, used only past the fog's end.
   - It needs to keep the silhouette and nothing else.
2. **Its error bound in screen terms**, not metres.
   - Take about one pixel at the fog's end: at 1.25 km and 1200 px over the
     view's vertical field, roughly 1-2 m. It grows with distance.
   - Builder parameter: the pixel tolerance and the view's field and height.
   - Rough budget: under 5% of level 0 (under about 70,000 triangles for all
     of `sig2scn1`'s sheets).
3. **No texture constraints.**
   - Past the fog the material does not show. Drop the UV-seam pins, the
     UV-flip checks and the material splits.
   - Weld by position (`sheet_lod_limits.py`'s `welded` mode is the ceiling
     to aim at), and keep only the true open borders and creases.
4. **No morph to the horizon.**
   - The switch happens where every pixel is already the fog colour, so a
     pop shows only as a slight change of outline.
   - The horizon mesh can be its own vertices and triangles, not an index
     list over level 0's. That also frees it from the 312-bytes-a-face full
     vertex set.
5. **Cracks: skirts, not pins.**
   - A horizon cell's border need not match its neighbour's.
   - Hang a skirt from each horizon cell's border (a strip dropped a few
     metres below the edge). A neighbour at another level is then never seen
     past: the gap shows skirt, which the fog colours like everything else.
   - Or switch whole sheets at once where their nearest point is past the
     fog.
6. **A new sidecar format**: `OMLOD002` with the level count in the header,
   or a separate `sheet-horizon.bin` beside `sheet-lod.bin` (its own
   fingerprint in `sheet-lod.json`).
   - A separate file keeps today's three levels and their morphs as they
     are.
7. **Structures**: the same horizon treatment for remade structures (none
   have levels now), where any sit past the fog.

### What the client changes

- **Read the horizon mesh** (`sheet_lod.rs::read`), upload it with the
  sheet, and give each cell its horizon range.
- **Select by the fog's end.**
  - A cell whose nearest point lies past the fog distance plus a margin
    (the cell's own size, say) draws the horizon.
  - The fog distance is the frame's (`frame.fog.x` in the shader, `fog` in
    `DrawReach`). Pass it to `LevelCells::draws` alongside the eye.
- **Shade it as the fog.**
  - With `MERCS_WORLD_FOG_EXIT` such faces already leave at once. A pipeline
    of its own that writes the fog colour and nothing else would do the same
    without the material bindings.
- **Count it**: a sixth `MERCS_GROUND_TALLY` bucket, `horizon`.

### How to check it

- `MERCS_GROUND_TALLY`: the heaviest views' level-2 triangles should fall
  from 180,000-285,000 to the horizon's few thousand.
- `tools/perf/mac/sweep.sh` with `MERCS_SELFTEST_SECONDS=30` and
  `MERCS_SELFTEST_FRAMES_OUT`: compare the GPU wait over 7-11 s and
  23-29 s (about 20 ms on the M2 now). Expect most of the 2 ms back.
- `tools/perf/mac/review.sh`: the shading review's 20 views of `sig2scn1`.
  - Inside the fog's end they must be the same to the byte.
  - Past it, only the outline against the sky may move. Compare the
    overview and the distance sweep by eye.

## A cheaper route, the runtime alone: the original sheets as the horizon

The owner's suggestion: draw the archive's own sheet geometry past the fog,
in place of the remade cells there.

- **Why it may work.**
  - The original faces are tiny in number: 2,467 of them stand where the
    1.59 million remade faces are drawn.
  - The loader substitutes the remade packages for them when it builds the
    GPU world, so they should still be in the mission's world data and need
    no asset work. That is not yet checked: the GPU world holds only the
    2,137 original faces nothing replaced.
- **How.**
  - Skip every remade cell whose nearest point is past the fog's end plus a
    margin.
  - Draw the original sheets with a pipeline of their own that writes the
    fog colour and discards any fragment nearer than the fog's end. They
    then cover only what the skipped cells left, never the near remade
    terrain.
  - Past the fog everything is the fog colour, so there are no cracks: the
    original surface fills behind every cell edge.
- **What it costs.**
  - **The outline is the original's.** Wherever the remade surface departs
    from the original's (ridges reshaped, detail added), the far skyline
    moves by that much. 20 m at 2 km is about a degree, roughly 10-15 px at
    1920x1200. Whether that shows depends on how far the remake strayed
    from the original; stills of the far views settle it.
  - The discard keeps the device from hiding those few large triangles
    before shading them. They are cheap (fog colour only), but they cover
    much of the screen.
- **If the outline holds, it is most of the fix at no asset cost.** If not,
  the horizon level above keeps the remake's own outline.

### Built as a lever (2026-10-29): `MERCS_SHEET_HORIZON=on`

The route above, in `resident_world.rs` (`Horizon`, `record_where_seen`)
and `hardware/world.rs` / `world.wgsl` (`HORIZON_WORD`, the `HORIZON`
pipeline).

- **The originals are reachable after all:** `MissionWorld::faces` keeps
  them, and they go up again after each sheet's levels (1,508 faces for
  `sig2scn1`'s 9 sheets).
- **Gain:** the heaviest views draw about 105,000 triangles rather than
  400,000, none at the far level, and take about 2.8 ms less of the GPU
  (20.7 to 17.85).
- **Picture:** of the shading review's 20 views, 17 are the same to the
  byte and two differ by a handful of pixels. One shows a far mesa's corner
  as the original's slope rather than the remake's cliff (373 pixels).
- **Status:** the Mac launcher's default (the owner's choice); off
  elsewhere. A horizon level built by the pipeline would keep the remake's
  own outline at about the same cost.
