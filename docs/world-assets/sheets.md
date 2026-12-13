# The terrain sheets' detail pass (W3s, first batch)

Stream W's third task (design plan, *W3*), for the
terrain sheets, wave 2. Every hand-built terrain sheet (node kind 5) is to get
more geometry where it suits it (ridges, rock faces, erosion), and **its
border must meet the floor's relief** (stream G, ADR 0048) with no seam. The
batch is the nine sheets `sig2scn1` places: its eight canyon walls,
`TL1SIGCA` to `TL1SIGCH`, and the hill `TL1WHAMO`. Each is placed once in
each of `sig2scn1`, `sig3scn1` and `sig4scn1`, so W1's worklist ranks them
251 to 259, equal in use. The decision is [ADR 0049](../decisions/0049-world-assets-remade.md).
Nothing here is drawn in flight yet: that is W4. Built and measured on
2026-10-03 against the reference archive (SHA-256 `1F4410C0…178985`).

```text
mercs-remake world-export <MW2.PRJ> <new dir> <block>... --scene sig2scn1
blender -b --factory-startup --python tools/remake/world_sheet_detail.py -- \
    tools/remake/world_detail/sheets.json <exports dir> crates/mercs-texgen/data/families.csv <new dir> [--only <poly>,...]
mercs-remake world-sheet-check <MW2.PRJ> sig2scn1 <new dir>/packages \
    [--class <ground class>] [--step 0.25] [--tolerance 0.01] --csv <file> --views <new dir>/views
blender -b --factory-startup --python tools/remake/world_sheet_review.py -- <new dir> <new dir>/views <new review dir>
python tools/remake/world_sheet_review_sheet.py <new review dir>
```

## What the sheets are

Measured in the export (`export-2026-10-03a`) with the pass's own weld:

| Sheet | Archive triangles | Area | Border | On the floor | Shape |
| --- | ---: | ---: | ---: | ---: | --- |
| TL1SIGCA | 336 | 2.65 km² | 27.6 km | 13.4 km | a canyon wall: one open ribbon, foot at the floor, rim 188.33 m up |
| TL1SIGCB | 210 | 2.95 km² | 26.4 km | 13.7 km | the same |
| TL1SIGCC | 78 | 0.58 km² | 5.8 km | 3.1 km | the same, a closed ring |
| TL1SIGCD | 126 | 1.42 km² | 13.7 km | 7.1 km | the same |
| TL1SIGCE | 150 | 1.76 km² | 15.8 km | 8.4 km | the same |
| TL1SIGCF | 222 | 2.91 km² | 29.3 km | 14.1 km | the same, the largest sheet in the archive (6.3 km) |
| TL1SIGCG | 174 | 1.30 km² | 13.4 km | 6.4 km | the same |
| TL1SIGCH | 168 | 1.89 km² | 17.6 km | 8.4 km | the same |
| TL1WHAMO | 92 | 0.17 km² | 3.0 km | 3.0 km | a closed hill 26 m high, with an underside on the floor |

Every wall's border is at 0 or 188.33 m, and some ribbon ends at 62.78,
125.55 or 135.60 m. Every sheet binds one image, `SIG1CLIF` ("orange
sandstone cliff", T2's family `ground/rock`), and G1 classes `sig2scn1`'s
floor (`SIG1GROU`) as grass. No sheet has a two-sided face. Every placement is
rigid (a rotation and a translation, build scale 1).

## The border, and why it meets the relief

G2's mask holds the floor flat under every kind-5 sheet with **no clearance**
(`MaskRules::V1`, `sheet_clearance` 0): over a sheet's footprint, edges
included, the relief is exactly zero, whatever the strength or the class. So
a sheet meets the floor round it when its border lies where the original's
lies. That is also **the only height a shared block can meet**: the same
`TL1SIG*` resources are placed in three scenes whose reliefs have different
seeds, and one package serves all three.

So the pass **pins the border**: every open edge, and every edge on the
floor. A pinned vertex never moves, and a border edge is only ever split at
its midpoint, so the remade border is the original's polyline. A test
(`the_relief_is_zero_on_a_sheet_footprint_at_every_strength`) pins G2's rule
this rests on; if G ever gives the sheets a clearance or lets the relief run
under them, the check below fails instead of a seam appearing in flight.

## What the pass does

`tools/remake/world_sheet_detail.py`, headless, one Blender process for the
batch. Per sheet:

1. **Import the export**; keep the original as `orig.*` for the review.
2. **Back to archive faces**, with W3's helpers (`world_structure_detail.py`):
   the weld and join by `_FACE`, its area guard (0.01%), and the two-sided
   faces set aside (none here).
3. **Materials by pixel key**, the original image as placeholder albedo
   (W3's `remade_material`, with T2's family table).
4. **Refine** to a conforming triangle mesh: every edge longer than 10 m, or
   rising more than 3.5 m, is split at its midpoint, both limits growing by
   one more of themselves per 80 m above 40 m (the foot is seen close, the rim
   from far off); the hill takes 6 m and 2.5 m throughout. An edge only on
   the floor's underside is never split for itself.
5. **Carve**, each vertex straight back along the original surface's normal,
   by `w × (strata + gullies + bulk + rough)`:
   - **strata**: horizontal beds 8 to 18 m thick, tilted by 0.0035 and
     0.0015, of which 45% are soft and recessed by up to 3.5 m, blended over
     2 m at each bed's boundary. The canyon's walls share one seed, so their
     beds line up from wall to wall;
   - **gullies**: near-vertical erosion channels about 45 m apart, up to
     12 m deep, deeper toward the rim;
   - **bulk**: broad recesses about 90 m across, up to 7 m;
   - **rough**: up to 1.5 m of fine unevenness;
   - `w` rises from zero at the border over 16 m (10 m on the hill), and a
     carve is held to under half the room behind the face (a ray back into
     the original). The hill's figures are smaller (the recipes).

   The noise is an integer hash (the SplitMix64 finaliser) with quintic value
   noise, in NumPy's wrapping `uint64` and `float64`, seeded from the recipe's
   `seed` text. The recipes are `tools/remake/world_detail/sheets.json`.
6. **The guards**, each of which fails the run: a pinned vertex moved; a
   vertex came out of the original surface; an original border corner is no
   longer on the border; the weld lost area; a face left untriangulated.
7. **Package**: `packages/<poly>-<first 16 key digits>/model.glb` and
   `remake.json`, as W3's ([detail.md](detail.md), *The package*), plus a
   `collision` record: with the relief rule off, the original's triangles;
   under it (W5), the remade sheet's own triangles.
8. Save `blend/<poly>.blend`: the original and the remake, one collection
   each, images packed.

## The check: `world-sheet-check`

`crates/mercs-remake/src/world_sheet_check.rs`. It assembles the mission as
the client does, builds the relief's masks from it
(`mercs_app::relief_masks::mask_inputs`, the runtime's markers and spawns
included) and **`mercs_terrain`'s own function**, at strength 1 and at the
slope cap, with the scene's floor class from G1's table. Then for each
package, paired with its `POLY` by the geometry key, and each placement of
that `POLY` in the scene:

- **the gap**: the remake's border edges lying on the floor (both ends
  within 0.5 cm of the floor plane in the world, and used by a triangle
  rising off it) are sampled every 0.25 m, ends included, and each sample's
  height is compared with the relief's at the same point;
- **the border kept**: every sample of the remake's border against the
  original's border, and every sample of the original's against the
  remake's, so a remake that lost part of its border cannot pass;
- **under the floor**: the lowest remade vertex;
- **outside the footprint**: how far, seen from above, the furthest remade
  vertex lies beyond the original's footprint (reported only).

**The control**: the same gap against a relief built without the sheets'
and the roads' masks, which must find a gap past the tolerance at every
placement, or the run fails as vacuous there. The tolerance is 0.01 m, one
archive unit.

## The first batch

Run `detail-2026-10-03a`, on the share under `imports/remake/world/w3s/`,
from the exports in `export-2026-10-03a` (sig2scn1's images). The script
is this branch's (`summary.json` records its SHA-256, `700d5b8f…`). The
recipes' recorded SHA-256, `d5f17d2f…`, is of the working copy with CRLF
line endings; the committed file, the same JSON with LF, is `d6c413d1…`.

| Sheet | Triangles, archive → remade | Carve, largest / mean | Gap at strength 1 / at the cap | Control | Border moved / lost | Outside footprint |
| --- | --- | --- | --- | ---: | --- | ---: |
| TL1SIGCA | 336 → 216,414 | 21.4 / 6.3 m | 0 / 0 | 11.66 m | 0.0001 / 0.0001 m | 14.34 m |
| TL1SIGCB | 210 → 275,420 | 21.5 / 6.4 m | 0 / 0 | 9.96 m | 0.0002 / 0.0002 m | 6.63 m |
| TL1SIGCC | 78 → 51,368 | 20.6 / 6.6 m | 0 / 0 | 9.28 m | 0 / 0 | 13.01 m |
| TL1SIGCD | 126 → 115,188 | 21.2 / 7.0 m | 0 / 0 | 11.72 m | 0 / 0 | 12.68 m |
| TL1SIGCE | 150 → 154,276 | 21.2 / 6.3 m | 0 / 0 | 10.44 m | 0 / 0 | 8.08 m |
| TL1SIGCF | 222 → 272,742 | 21.6 / 6.3 m | 0 / 0 | 11.36 m | 0.0001 / 0.0001 m | 18.82 m |
| TL1SIGCG | 174 → 96,094 | 21.5 / 6.1 m | 0 / 0 | 13.50 m | 0 / 0 | 9.39 m |
| TL1SIGCH | 168 → 151,348 | 21.7 / 6.8 m | 0 / 0 | 12.53 m | 0 / 0 | 8.23 m |
| TL1WHAMO | 92 → 47,950 | 4.3 / 1.5 m | 0 / 0 | 4.19 m | 0 / 0 | 0 |

`world-sheet-check`: **9 of 9 placements meet the relief within 0.01 m**,
at strength 1 (4.0 m of amplitude, grass) and at the cap (19.3 m); 0.0000 m
is the largest gap at either. Nothing goes under the floor. 1,556 archive
triangles become 1,380,800. The border moved and lost figures are `f32`
rounding through Blender's export, at coordinates up to 3.5 km from the
origin.

**The control** finds 9.3 to 13.5 m on the canyon walls and 4.2 m on the
hill (`border-check-b.log`). A first control left only the sheets out and
found nothing round the hill: G2's road shape is every drawn triangle lying
in the floor plane, and that takes in the hill's own underside, so the
floor was held flat round the hill by its own underside as a road
(5 m clearance, then the falloff). With the roads left out of the control
too, the hill reads 4.19 m. The first run's log is kept as
`border-check.log`; its meeting figures are the same.

**Determinism**: a second run of the pass wrote all nine `model.glb` and
`remake.json` byte for byte the same (`determinism-compare.log`).

**W5's triangles**: `border-check.log` prints each remake's triangle count
and its positions' SHA-256; with the rule on, those are what the sheet would
collide on.

### The review

`review-2026-10-03a/sheets/<poly>.png`, one per sheet: four rows, two
cameras each textured and in clay (one grey material on everything, because
the original's stretched 128² image hides the geometry), and four columns
from the same camera: the original over the flat floor (the game today), the
original over the relief at the cap, the remake over the relief at the cap,
and the remake over the relief at strength 1. The cameras look at the
sheet's floor border nearest the play area (the mean of its markers and
spawns), from 250 m at a cockpit's 11 m and from 900 m at 80 m, with a
raking sun from the left. Each camera stands on a patch of the floor's real
relief, written by `world-sheet-check --views` from `mercs_terrain`, with
the map's floor image repeating as the game anchors it. Cycles on the CPU,
fixed seed.

`sheets/checks.json`, in RGB: **the anchor** (the original over the flat
floor, rendered twice) matches to the pixel on all nine; **the remake differs
from the original** over the same floor in all 36 panels, by 10,065 to
433,375 pixels of 576,000; **the relief shows** against the flat floor in
all 36, by 57,268 to 290,257. The review run used the views written by the
first check run (`detail-2026-10-03a/views`); the control's change does not
touch them.

What the sheets show: in clay, horizontal beds stepping back, gullies
running down the walls and a notched rim line between pinned ends, over a
foot that meets the floor where the original's did. Textured, the carving
is muted: the original 128² image stretched over 200 m faces is busy enough
to hide most of it, which stream T's remade material replaces. A few sharp
spikes stand where a gully meets the pinned rim inside the 16 m falloff.

### What the checks caught on the way

- **A refinement that never ended.** Blender's triangulator joined the two
  ends of a split edge across its own midpoint, leaving a degenerate
  triangle on the line and the long edge back where it was: 38 edges, split
  every round for ever. The pass now triangulates the split pieces itself,
  never across a midpoint.
- **A border that included the hill's underside.** The check first called
  every edge on the floor border, so the hill's underside diagonals, which
  the refinement redraws, read as a border moved by 28 m. A floor edge is
  border only where a triangle rises off the floor.
- **A control that read zero on the hill**, from G2's road shape (above).
- **A carve too faint to see.** The first recipes (up to 6 m) did not show
  in a render at 250 m against the busy original image; the clay renders
  were added to judge the geometry apart from it.

## Open edges

- **With the rule off, the carving is drawn behind where a shot stops**, by
  up to 21.7 m (ADR 0049, *Open questions*).
- **Overhangs.** On walls leaning back, the carve takes vertices up to
  18.8 m past the footprint seen from above, high on the wall. The floor's
  mask is the original's, so no height changes.
- **The budget.** 1.38 million triangles for sig2scn1's sheets. The
  refinement's limits are recipe values; nothing measures them in flight
  until W4.
- **The large flat sheets** the plan names are not in this batch: sig2scn1
  has none. The pass takes them as they are (a flat sheet is carved down
  from its top face, pinned at its border); a flat sheet that should rise
  above its original surface would need an outward rule the plan does not
  give. *L8*: the ground sheets a Mech walks on (lut4scn1's valley) take
  their own style, still inward only: [lut4-valley.md](lut4-valley.md).
- **G2's road mask takes in a closed sheet's underside** (above): the floor
  round `TL1WHAMO` is held flat by its own underside read as a road. For
  G3 to judge; it keeps the floor flatter round any closed sheet, which
  harms nothing here.
- **The rim** at 188 m is an open edge and so pinned: it stays the
  original's straight line.

## For W4 and W5

W4 is built: [drawn.md](drawn.md), with the sheets' two questions as a
lever.

- **Read the packages** from `packages/*/model.glb`, paired with the
  archive's `POLY` by name and `geometry_key`, as W3's. Materials are named
  by pixel key; bind the player's image or stream T's remake.
- **Keep the masks the original's.** Build `relief_masks` from the archive's
  sheet polygons, never the remake's: the border's meeting rests on it.
- **Under the rule (W5)**, a sheet's support and scenery polygons become the
  remake's own triangles (`remake.json`, `collision`); run
  `world-sheet-check` on every package before it is used.
- **W5 is built**: [collision.md](collision.md). Under the rule, with the
  world assets lever on, the remade sheets collide in the original's place,
  in chunks, and a recorded flight names them; the sheets draw only where
  they collide by default.
