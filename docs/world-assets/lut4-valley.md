# lut4scn1's valley rebuilt as detailed ground sheets (L8, the pilot)

Wave 5's terrain lane L8 (brief), from the owner's
Q2 of stage 3 ("the pyramids that currently exist there are much too simple
to build upon reliably so we need to overhaul them") and his T7 (a) of the
terrain follow-up: lut4's faces rebuilt in Blender as detailed sheets on the
same footprint, as sig2's canyon was, so paths, spawns and sight lines stay
roughly where they were; collision follows the new surface under the relief
rule (Enhanced); Classic keeps the original's geometry. The decision is
[ADR 0049](../decisions/0049-world-assets-remade.md), section *L8*. Built and
measured on 2026-10-16 against the reference archive (SHA-256
`1F4410C0…178985`). **Unflown.**

```text
mercs-remake world-export <MW2.PRJ> <new dir> TL1LUTRA TL1LUTRB TL1LUTRC --scene lut4scn1
mercs-remake world-sheet-check <MW2.PRJ> <scene> <any packages of the two> --markers markers-<scene>.json
    (lut4scn1, lut3scn1 and lut6scn1: the markers and spawns the carve keeps clear of)
blender -b --factory-startup --python tools/remake/world_sheet_detail.py -- \
    tools/remake/world_detail/lut4.json <exports> crates/mercs-texgen/data/families.csv <new dir> \
    --markers markers-lut4scn1.json,markers-lut3scn1.json,markers-lut6scn1.json
blender -b --factory-startup --python tools/remake/world_uv_unwrap.py -- <new dir>/packages <uv dir>/<poly> --only <poly>
mercs-remake world-sheet-check <MW2.PRJ> <scene> <uv dir>/packages --markers <file> --csv <file>
blender -b --factory-startup --python tools/remake/world_ground_review.py -- <detail dir> <new review dir>
python tools/remake/world_ground_review_sheet.py <review dir>
```

## What the valley is

lut4scn1 draws its ground from **three kind-5 terrain sheets** and nothing
else (no face sets; its 61 structures are buildings, its one decoration a
sign; the census's `scenes.csv`):

| Sheet | Archive triangles (faces) | Area | Rises to | Image | What it is |
| --- | ---: | ---: | ---: | --- | --- |
| `TL1LUTRA` | 384 (339) | 5.17 km² | 355 m | `LUT3GRO1` | the valley's west side: a strip 1.1 by 4.5 km, plateaus 100 to 150 m up, the "pyramids" on its slopes |
| `TL1LUTRB` | 444 (398) | 16.1 km² | 340 m | `LUT3GRO1` | the east side, 3.5 by 4.5 km: a plateau 50 to 100 m up, a mesa and peaks at the valley |
| `TL1LUTRC` | 22 (10) | 0.18 km² | 0 m | `LUT3GRO3` | the valley floor between them, 115 m wide, lying wholly on the floor |

Each is placed once, rigidly (build scale 1), in **`lut4scn1`
(`LUT4ARE1#126`, `#127`), `lut3scn1` (`LUT3ARE1#0`, `#1`) and `lut6scn1`
(`LUT6ARE1#0`, `#1`)**, the same resources with other scenes' markers on
them: lut4 plays in the valley (4 of its 16 markers and spawns stand on
TL1LUTRA's lower slope, one on TL1LUTRB's plateau), lut3 and lut6 up on
TL1LUTRA (14 and 13 of theirs). A package is keyed by the block, so **the
remake applies to all three scenes**, as sig2's did to sig3 and sig4.
`lut5are1` places other `TLALUT*` blocks and none of these.

**The pyramids** are RA's and RB's own faces: a few hundred triangles with
edges of 100 m to 2.6 km, by area (RA / RB) 2.7 / 12.7 km² under 10°, 0.9 /
1.8 km² at 10-20°, 1.4 / 1.2 km² at 20-40°, and 0.2 / 0.3 km² past 40°.
Their open borders are the valley's two 4.5 km feet on the floor and outer
edges that end in the air up to 355 m (pinned, as every border is).
`TL1LUTRC` lies on the floor plane, so every one of its edges is border:
carved inward only it cannot change without going under the floor, so it is
**not remade** and stays the original's.

**ADR 0049's path covers them** (packages keyed by geometry, the client's
pairing and drawing, `world-sheet-check`, `sheet_collision`'s swap in chunks,
`MERCS_WORLD_ASSETS_SHEETS=relief`), with these additions:

- **a ground style in the detail pass** (below): the cliff style's
  horizontal beds and vertical gullies are a canyon wall's;
- **`world-sheet-check --markers`**: every marker in use and every spawn of
  the scene in each package's own space, for the pass to keep its carve
  clear of, and for each one over a placement's footprint the original's and
  the remake's top surface there (how far it dropped, the slope under it);
- **zero-width cracks**: TL1LUTRA and TL1LUTRB carry T-junctions, a face's
  edge lying along two collinear edges of its neighbour's that the archive
  never joined (6 and 15 open edges). Blender's weld shuts them, so the check
  read the original's border there as lost (542 m). Such edges are now left
  out of the border a remake must keep (`crack_edges`, with a test); the
  remake's border is still measured against all of the original's;
- **the UV pass keeps a sliver's mapping** (`world_uv_unwrap.py`): a
  triangle under 0.01 m² that its new chart would collapse keeps its source
  mapping (2 on TL1LUTRB). No W3s sheet has one: rerun on `TL1WHAMO`, the
  pass writes the flown package's `model.glb` byte for byte.

`sheet_collision` needed nothing: under the rule the two sheets' 828
original triangles leave the support and the scenery and 644,663 remade ones
go in, in 256 targets of at most 2,588 triangles.

## The ground style

`tools/remake/world_sheet_detail.py`, `carve_ground`, recipes
`tools/remake/world_detail/lut4.json`. The cliff style's code is untouched:
rerun on `TL1WHAMO` it writes W3s's package byte for byte.

**Refined** by the original face's slope (edges at most 18 m under 10°,
12 m under 20°, 9 m under 32°, 7 m past), growing by one more of itself per
700 m past 500 m from the nearest marker or spawn (at most three times).

**Carved inward only**, every vertex back along the original surface, by:

- **gullies and ridges down the fall line**: each original face carries
  channels 90 m apart stretched four times along its own fall line, up to
  12 m deep, blended between the faces within 30 m of a vertex so the pattern
  runs on across creases; the ridges are what the channels leave. They fade
  in from 8° to 30° of slope;
- **ledges**: the cliff style's horizontal beds (6 to 15 m, 45% soft, up to
  4.5 m), and **broken rock**: cellular blocks 28 m across each set back by a
  random share of 7 m, with cracks between them; both only past 45°, where a
  Mech's feet already meet a wall;
- **bulk**: broad hollows 180 m across up to 14 m (45% of that on flat
  ground), so a plateau or a face is no longer one plane and crest lines are
  notched;
- **scree**: lumpy ground (30 m across, 1.6 m) on slopes of 12 to 30° below
  60 m; finer scree than the mesh's 7 to 18 m edges carry is the materials
  lane's (M8);
- **rough**: 1.2 m of unevenness 30 m across.

**Then the limits**, in order: the weight rises from zero over 30 m from the
border, and over 25 to 50 m from every marker and spawn of the three scenes
(53 points); no vertex goes under the floor; a crest (an original edge where
two faces meet convexly) drops at most 8 m, the bound opening by 0.3 m per
metre from it; each vertex moves along the vertex normals smoothed over the
mesh (12 rounds), so the small triangles by a crease are not sheared; the
carve's gradient is bounded (1 m per metre, and on a walkable face that
face's own room along and across its fall line); and **a triangle made from
an original face the AI walks (under 40°) stays at or under 39.5°, and one
from a face a Mech's feet still hold (40 to 45°, `GROUND_CONTACT_NORMAL_Y`)
at or under 44.5°** (or the original's own slope where that is steeper), and
no triangle turns over: the carve on a breaking triangle is drawn toward its
mean, then bounded tighter, then halved, round by round, until none breaks.
The guards fail the run: a pinned vertex moved, a vertex out of the original
surface, one under the floor, a border corner lost, a walkable face past its
limit.

The first trial kept only the 40° limit; in a fight over it an AI stood 6 s
against a 43.5° face of TL1LUTRB the rock had turned vertical, where the
original's face had been ground to its feet (1,185 updates against the
world). The 45° contact limit, and rock and ledges only past 45°, took the
fight's world contacts back to none.

## The packages

Run `2026-10-16b` (the same model files from the committed tools, run
`2026-10-16c`, see *Reproduce*), on the share under
`imports/remake/world/l8/`:

| Sheet | Triangles, archive → remade | Carve, largest / mean | Crest drop, largest / mean | Walkable (< 40°) after | 40-45° after | Wall area past 45°, m² |
| --- | --- | --- | --- | --- | --- | --- |
| TL1LUTRA | 384 → 313,458 | 34.2 / 3.4 m | 8.0 / 1.3 m | at most 39.69° (the original's own steepest) | at most 44.47° | 168,333 → 125,336 |
| TL1LUTRB | 444 → 331,205 | 33.5 / 3.1 m | 8.0 / 2.1 m | at most 39.62° | at most 44.43° | 203,256 → 153,979 |

The detail pass ran twice and wrote both `model.glb` and `remake.json` the
same. The UV pass charts both at a 16 m repeat (anisotropy p95 1.005 to
1.017); collision digests unchanged by it. **No level-of-detail sidecars**:
W5b's driver refuses to start under 12 GiB of commit headroom and the
machine had 8.1; the sheets draw at full resolution (the client takes a
package without sidecars as it is).

**`world-sheet-check`**, in each of the three scenes: **6 of 6 placements
meet the relief within 0.01 m** at strength 1 and at the cap (0.0000 m at
both); the control (no sheet or road masks) finds 151.5 to 162.3 m; border
moved and lost 0.0000 m; lowest vertex 0.000 m; nothing outside the
footprint. **Every marker and spawn over a sheet (lut4 5, lut3 19, lut6 18)
stands where it stood: dropped 0.000 m**, on ground no steeper than the
original's there (lut3's marker on a 40.2° face keeps its 40.2°).

**The clay review** (`review-2026-10-16b`, `world_ground_review.py`): each
sheet from three sides whole and close, original beside remake, one grey
material and a raking sun; the anchor (the original's first view twice)
matches to the pixel; every remade view differs (82,564 to 405,082 pixels of
518,400). `contact.png` is every remade block from three sides.

## In the client

`MERCS_WORLD_ASSETS=remade` with the packages' folder in
`MERCS_WORLD_ASSETS_DIR` and the relief on draws and collides with them on
lut3, lut4 and lut6. There is no client change: with the lever off the
build's frames are the base's (0 px). On lut4scn1 (relief probes' strength):

- `sheet-stand` passes: both sheets drawn in place of the original's
  collision; over 80,482 points every 16 m the support is the drawn surface
  (0.00 cm), where the original's stood up to 117.7 m above it; dropped on
  the drawn surface 56.7 m under the original's, the Mech lands and stands
  on it.
- `sheet-climb`: TL1LUTRA 99% and TL1LUTRB 100% of the upward surface is
  ground to a Mech's feet (the original's 98% and 99%); of the 12 greatest
  climbs from the relief onto the sheets none stopped short; up and down
  156 m with no wall and no hard landing, but **walked down at full throttle
  the Mech leaves the ground once** on the way (steepest 4 m step 27.7°): the
  check "it never leaves the ground" fails (*Open*).
- `sheet-shot`: a ray at TL1LUTRA's deepest carving, 33.2 m behind the
  original's surface, stops on the drawn surface; **its level shot fails**
  for want of a target: 25 sampled carvings face out level, none at a
  cockpit's height over the player's floor. The check was made for sig2's
  canyon walls; these sheets are ground.

**Frames** (`imports/remake/world/l8/renders-2026-10-16b`, compared in RGB;
sheets in its `sheets/`):

- T6's cameras on lut4scn1 at relief 20 (Enhanced, the seam run's
  environment, `--probe shading-review`): the base build `wave5-stage3.exe`
  reproduces the owner's last frames (`seams-1/lut4scn1-25`, made by
  `wave5-stage2b-o3.exe`) but for 7,492 px over 36 frames (small patches
  in the walk, aerial and 300-750 m sweep views, from stage 3's changes;
  not attributed further); this build with the original sheets is the base's,
  **0 px**; with the remade sheets 22.4 million px differ over the 36; the
  nearest-filter control 59.9 million. T6's cameras look mostly at the relief
  beyond the valley; nine more look into it (`valley/`, 27.0 million px over
  29 frames). Under lut4's smoke fog the carving reads as gullies and
  hollows on the lower slopes and notched crests; the clay review shows it
  plainly. The flat albedo pass of both is in `t6-*-albedo` and `valley/`.
- The self-test (the owner's flight environment, launcher dry run):
  lut4scn1 original 0 px against the base; remade 3.06 million px over 13
  frames (the world, the dash's topographic map, and the menus over the
  world). Classic (the launcher's Classic block, his Classic flight's
  `-Assets original`) 0 px against the base with these packages in the
  roots. sig2scn1 with the lut4 packages added to the roots 0 px against the
  base.
- lut3scn1 and lut6scn1, the probe's own views: 19.0 million px each over 20
  frames, the same blocks.

## What changes for a fight

`sheet_collision::tests::l8_valley_tests` (ignored; `MERCS_PRJ`,
`MERCS_WORLD_ASSETS_DIR`, `MERCS_L8_SCENE`): Enhanced, relief 20, recipe 4,
the original's sheets against the remade ones.

**Sight lines, per opportunity**: from every marker and spawn and points 150,
300 and 600 m round each on eight bearings, at a Mech's eye over each
side's own ground, every pair 10 m to 1.5 km apart in plan:

| Scene | Pairs | Clear over the original's | Clear over the remade | Opened | Closed |
| --- | ---: | ---: | ---: | ---: | ---: |
| lut4scn1 | 40,913 | 29,287 | 28,662 | 702 | 1,327 |
| lut3scn1 | 28,876 | 21,965 | 20,953 | 289 | 1,301 |
| lut6scn1 | 34,954 | 26,868 | 25,685 | 309 | 1,492 |

So 5.0 to 5.5% of the lines across the valley change, more closing than
opening (1.5 to 3.5% fewer clear in all): gullies and the notched crests
stand between points the plain faces left in view.

**One fight each** (the player at 0.6 throttle firing its first weapon,
20,000 ticks; one fight's stream is chaotic, so these are a sample, not a
rule): no update ends against the world in either. lut4: the AI fired 64
times over the original's sheets and 24 over the remade (impacts 64 and 24,
1 and 3 on the world), 2 and 1 AI destroyed; the three AI that walk part by
40 to 128 m. lut3: AI fired 55 and 46; lut6: 51 and 54. No RULE: the
simulation's rules are unchanged, and the surfaces it reads are recorded
with the flight (W5).

## Flying it

The owner's launcher finds packages through `-WorldRoots`; old beside new is
`-Assets original` against `-Assets remade` on the same scene:

```powershell
Launch-WorldReview.ps1 ... -Scene lut4scn1 -Mode Flight -Relief 20 -Assets remade `
    -WorldRoots @('<worktrees>\scratch-w5b\batch-01\packages',
                  '<imports-share>\remake\world\l8\uv-2026-10-16b\packages')
```

## Reproduce

`imports/remake/world/l8/`: `export-2026-10-16a` (the three blocks),
`markers-2026-10-16a` (the three scenes' markers files the pass read),
`detail-2026-10-16b` (packages, `blend/`, `summary.json`), `uv-2026-10-16b`
(**the flight's packages**), `check-2026-10-16b`, `review-2026-10-16b`,
`renders-2026-10-16b` (the client's frames). The `2026-10-16a` folders are
the first run, before the 45° contact limit, superseded. Rerun from the committed tools, `2026-10-16c`, the model files are the same
byte for byte (only `remake.json`'s provenance records the newer script).

## Open

- **The steepest walkable faces stay plain.** A face at 35 to 39° has almost
  no room under the AI's 40°, so it takes only shallow cross-slope gullies;
  the largest pyramid faces still read as planes. The owner's T4 (c) allows
  real cliffs inside the play area that the AI steers round; this pass keeps
  every walkable face walkable, as the brief asks (a question to him).
- **Carved inward only** (ADR 0049's rule), so nothing stands proud of the
  original surface: no outcrops above a crest, no ridges built out.
- **The valley floor** (`TL1LUTRC`) is left flat.
- **Walking down** the steepest climb at full throttle the Mech leaves the
  ground once (no hard landing); not measured against the original's faces.
- **No levels of detail** yet (the commit headroom).
- **Under a forced lever** (`MERCS_WORLD_ASSETS=remade` with the relief on
  under Classic's other levers) the remade sheets are drawn and collided, as
  sig2's are: W5's lever is a flight's over any presentation (ADR 0049 open
  question 5).
