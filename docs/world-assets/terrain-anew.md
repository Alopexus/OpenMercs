# The hand-built terrain made anew (out1-world)

The historical recipe names below describe authoring inputs kept separately from the checked runtime. See the [desktop asset instructions](../../tools/release/WORLD.md) for staging.

Lane out1-world, 2026-11-21, branch `fleet/out1-world`. The decision is ADR 0049's section
*out1-world*; this is the account. **Proposed: nothing here is a default until the owner has
flown it.**

## Why

The owner, on checklist 23 (out1scn1 to out4scn1, terrain-1's craters and mountains):

> Many of the craters and mountains are still much too angular and sharp at the moment, I
> think we need to diverge further from the original geometry for these ones, use it as
> inspiration, but create something new from the base assets rather than simply applying a
> modifier to the existing asset as that's not giving us the results that we need. [...] The
> intention of the assets matters more than accuracy of retaining the old geometry. The
> approximate shape and size should be loosely maintained, but the new assets can more
> detailed and generally better than their original counterparts.

The rollout's method (ADR 0049 section 5; `world_sheet_detail.py`) pins every border to the
original's polyline and moves every vertex back along the original face's normal. An octagon
stays an octagon and a facet 40 m wide stays a plane with a pattern cut into it, whatever the
recipe. So this lane does not refine the original: it reads the original as a set of measures
and grows a new surface from them.

What he agreed in session before the build (2026-11-21): every mountain and every crater of
out1scn1, the small craters too; the craters low grassy rings, round and soft, one or two
more pronounced for variety; the tolerances below, with freedom where it clearly improves the
result; the geometry first, the surface (the ground's cover on the sheets) as a second step
once he has approved the shapes.

## What the out maps hold

out1scn1 to out4scn1 place one set: 381 pieces of 51 sheets.

- **17 mountains** `TLAMTN*`, 182 to 461 m across, 51 to 126 m tall, 63 to 158 triangles
  each, each a single height over every point (no overhang). They stand as eight groups whose
  borders join: three alone (`BA`, `CA`, `DA`), `KA` alone, and the ranges `EA`-`ED`,
  `HA`-`HD`, `JA`-`JC` and `MA`-`MB`. dom1scn1, rog1scn1, med1scn1 and myb1scn1 place
  some of the groups too, always a group whole and its pieces standing as in the out maps.
- **9 large crater shapes** (`T_ACRTR<k>` the rim and `T_ACRTZ<k>` the bowl, for A, D, E, H,
  I, J, M, N, P): 127 to 377 m across, the crest 4 to 17 m up, 61 craters a map.
- **8 small crater shapes** (B, C, F, G, K, L, O, Q): 25 to 69 m across, under 4 m, 121
  craters a map. terrain-1 left these the original's.

A crater shape is placed 3 to 20 times a map, turned a different way each time.

## The method

`tools/remake/world_terrain_synth.py` (plain Python: numpy, scipy, numba; the parts are in
`tools/remake/terrain_synth/`), from the recipe `tools/remake/world_detail/out1-anew.json`.
A **group** is the sheets whose borders join. Each group is grown as one height field (a
node a metre; a quarter of a metre for a small crater) in its first sheet's model frame,
meshed once, and cut into its sheets, so two sheets share the very corners along their seam.
Every random choice is an integer hash of the recipe's seed and the group's name: a second
run writes the same bytes (checked on every package).

**A mountain or a range** (`terrain_synth/mountain.py`):

1. *The outline.* The original's footprint blurred and cut at half, then drawn in 8 m: every
   corner rounded, and the new outline never outside the original's footprint.
2. *The mass.* The original's heights blurred (14 m), with seven tenths of what a finer blur
   (6 m) keeps put back, so a range keeps its separate peaks and cols without its facets'
   edges; each peak lifted back to the original's height near it; the foot eased in from the
   outline over about 28 m (wandering), so it leaves the floor at no angle.
3. *Ridges and spurs* as a share of the height (two sizes of ridged noise, bent), so the foot
   stays down.
4. *Rain* (a drop runs downhill, cuts where it speeds up and drops its load where it slows):
   gullies, and fans at the foot. Then the summit back to its height and a little *scree*.
5. *Caps.* No slope steeper than the AI walks (it takes a face past 40 degrees for an
   obstacle; the cap leaves none past 39.5) where it could walk the original, nor than 64
   (68 on the crags) elsewhere. Ground is only taken away for this, so a gully stays a
   gully. The tops of a range (above 58% of the height of the peak nearest) are its crags
   and need not be walked.
6. *One way up kept.* The shortest way from the shoulder of the ground the AI could walk to
   on the original (85% of its height) down to the floor stays a spur under its 40 degrees,
   crags or no, about 20 m wide.
7. A breath of smoothing, so no crest or gully floor is a knife's edge.

Two styles: `standard`, and `crags` (sharper ridges, benches of rock on the steep ground,
steeper cliffs) on the two steepest ranges, `EA`-`ED` and `MA`-`MB`.

**A crater** (`terrain_synth/crater.py`). The original's rim and bowl are read round the
crater's middle as four curves of the bearing: where the apron meets the floor, where the
crest stands and how high, where the bowl meets the floor again. The new crater keeps two
harmonics of each (so an egg stays an egg) and lets them wander a few percent: a round
outline inside the original's, an apron rising evenly to a rounded crest, a wall inside at
least 2.2 crest heights wide (the original's is often a wall a Mech cannot walk), the
crest's height wandering by a seventh. Three styles: `standard`; `small` (under 90 m);
`pronounced` on the two largest, `D` and `P` (a fifth taller, a steeper terraced wall, a
breach in the rim, a little rain).

**What stands on a sheet.**

- Every structure over one of these sheets stands on the floor (its lowest corner at 0.00 m):
  the building `S_1MBLGA` wedged into `MA`/`MB`'s flank (out1 to out3) and the dropship
  wrecks over crater `M` (out3) and `G` (out2). A mountain is drawn back 6 m and more from a
  structure's footprint, so the building now stands free on flat ground. A crater's new
  surface passes under a wreck as the original's did.
- Within 12 m of a marker or a spawn over a sheet the ground is no steeper than 20 degrees.
  Their heights are not held: they stand on the new ground.

**The seat.** A sheet is placed at different heights in different scenes (the floor lies at
the model's -0.28 m in rog1scn1, med1scn1 and myb1scn1 and at 0 in the out maps; out1scn1
places `BA` and `CA` 0.19 and 0.27 m low). The new outline lies exactly on the reference
scene's floor (out1scn1's, which the four out maps share) and the surface rises from there
at no angle. Where another scene's floor lies lower, a wall goes straight down from the
outline to the lowest, so there the foot is closed and stands on the ground with a step of
at most 0.28 m (six of the originals stand 1 cm to 0.54 m over the floor, open underneath).

The first build put the whole border at the lowest floor instead, 0.28 m under the out maps'
ground, and that was wrong: a Mech's feet take a sheet wherever one lies under them, the
plane only where none does, so at every outline the support fell 0.28 m in one step and the
Mech was off the ground for a few ticks ("the player lands"). The climb probe found it. A
wall has no area in plan, so nothing ever stands on it, and in the out maps it is wholly
under the ground.

**The mesh** (`terrain_synth/mesh.py`): a Delaunay triangulation in plan. Its border is the
outline, sampled evenly; inside, points are added where a flat triangle would stand furthest
from the field, until none stands further than the tolerance (0.25 m on a mountain, 0.2 on a
crater) or the group's budget is spent. A triangle is the footprint's when its middle lies
inside the outline. Corners are whole centimetres, normals the field's own; an outline
corner's normal is the plane's, straight up, while the steepest face at it is under 15
degrees, the mean of its faces' own from 30 degrees and a blend between (`Mesh.outline_normals`;
see range `L` below for why); the wall under an outline shares the outline's corners. The package is written without Blender (`terrain_synth/package.py`) in the rollout's
layout; the rollout's UV pass and level-of-detail builder then run on it unchanged.

## The rules a package made anew keeps

ADR 0049 section 5's two rules (the border the original's, carved inward only) cannot hold
for a new mesh. In their place, checked by `mercs-remake world-sheet-check --outline new`
(the default `--outline original` is unchanged to the byte):

1. **Inside the footprints.** No border sample and no corner over the ground lies outside
   the union of the original sheets' footprints (within 5 cm). The floor's relief is exactly
   zero only inside them: 5 m outside it may already stand 0.7 m up.
2. **Seated or joined.** Every border sample is either joined to another sheet's border
   (within 1 cm in space) or seated: never over the ground by more than 1 cm, never under it
   by more than 0.6 m.
3. **Nothing sunk** deeper than 0.6 m.
4. **No structure buried deeper** than it was, by more than `--structure-rise` (default 1 cm).
5. As before: the geometry key, and a control that must find a gap when the masks are left
   out.

Collision is ADR 0049 section 7's, unchanged: under the relief rule the flight collides with
the package's own triangles and records each sheet by the digest of them. No `mercs-sim`
change, no `Rules` field, no RULE version, no client change. Classic draws and collides with
the original's.

## The out maps as built

`<imports-share>\remake\world\out1-world\lods-7\packages` (51 packages with
their level-of-detail sidecars; SHA-256 of the 204 files in `lods-7-sha.txt` beside it; a
second run of the synthesis wrote the same `model.glb` and `remake.json` for all 51). The
2,547 triangles of these sheets' drawn blocks in the archive become 161,557. out1scn1 draws 249,828 of
them at the full level over its 381 placements, and 4,064 more in the walls under the
mountains' outlines, which lie under the ground there (checklist 23's set drew 210,979 over
139 placements).

| group | style | summit, m (original) | footprint | faces under 40 degrees (the original's ground) | walked to from the floor, m (original) | triangles |
| --- | --- | --- | --- | --- | --- | --- |
| `EA-ED` | crags | 121 (125) | 89% | 78% (69%) | 116 (82) | 39,551 |
| `HA-HD` | standard | 119 (122) | 90% | 86% (75%) | 119 (122) | 28,577 |
| `JA-JC` | standard | 95 (99) | 91% | 88% (82%) | 95 (99) | 29,579 |
| `MA-MB` | crags | 118 (125) | 87% | 75% (64%) | 108 (125) | 19,701 |
| `BA` | standard | 59 (63) | 83% | 95% (82%) | 59 (63) | 4,424 |
| `CA` | standard | 56 (58) | 92% | 83% (69%) | 56 (58) | 4,000 |
| `DA` | standard | 74 (78) | 84% | 75% (57%) | 69 (78) | 7,245 |
| `KA` | standard | 58 (58) | 86% | 94% (92%) | 58 (58) | 8,163 |

"Walked to from the floor" is the highest ground joined to the floor through ground under
40 degrees, on the metre field: where the AI can get. Every summit is within 6% of the
original's; every range has more ground under 40 degrees than the original had; the AI
reaches the top of five of the eight, within 5 m of it on `EA-ED` and `DA` and within 10 m
on `MA-MB` (the original's `EA-ED` let it only two thirds of the way up).

| crater | a map | style | across, m (original) | crest, m (original mean, highest) | steepest face | triangles |
| --- | --- | --- | --- | --- | --- | --- |
| `A` | 11 | standard | 119 (127) | 4.5 (4.3, 4.4) | 19 deg | 449 |
| `B` | 11 | small | 29 (33) | 2.0 (1.8, 2.4) | 34 deg | 352 |
| `C` | 17 | small | 35 (39) | 1.0 (0.9, 1.2) | 19 deg | 343 |
| `D` | 3 | pronounced | 361 (377) | 17.3 (12.3, 15.2) | 64 deg | 3,172 |
| `E` | 4 | standard | 229 (240) | 7.4 (6.9, 10.8) | 35 deg | 1,506 |
| `F` | 14 | small | 65 (69) | 2.7 (2.5, 2.5) | 17 deg | 296 |
| `G` | 14 | small | 45 (50) | 0.8 (0.7, 0.8) | 11 deg | 326 |
| `H` | 11 | standard | 155 (164) | 6.0 (5.8, 7.2) | 20 deg | 620 |
| `I` | 9 | standard | 187 (203) | 8.5 (8.1, 11.0) | 35 deg | 1,166 |
| `J` | 5 | standard | 244 (272) | 8.7 (8.3, 8.3) | 27 deg | 1,386 |
| `K` | 13 | small | 22 (26) | 1.8 (1.7, 1.9) | 38 deg | 355 |
| `L` | 13 | small | 32 (36) | 3.4 (3.3, 3.9) | 45 deg | 331 |
| `M` | 5 | standard | 196 (206) | 5.8 (5.4, 5.5) | 21 deg | 870 |
| `N` | 10 | standard | 187 (204) | 13.9 (13.3, 15.0) | 36 deg | 1,471 |
| `O` | 19 | small | 21 (25) | 0.3 (0.2, 0.4) | 21 deg | 120 |
| `P` | 3 | pronounced | 270 (287) | 16.8 (12.6, 17.0) | 55 deg | 3,212 |
| `Q` | 20 | small | 25 (28) | 0.8 (0.7, 0.7) | 20 deg | 278 |

A crater is 4 to 16% narrower than the original: its round outline lies inside the
octagon's flats.

## Checked

`imports/remake/world/out1-world/` on the share: `check-7/` (the logs, CSVs, markers files
and a digest a scene, at the default structure allowance and at 2.5 m), `renders-7/`,
`sheets-7/`, `clay-7/`, `scripts/`.

- **The check, `--outline new`, on every scene that places one of the sheets**: 381 of 381
  placements on each of out1scn1 to out4scn1, 13 of 13 on dom1scn1, 9 of 9 on rog1scn1, 8 of
  8 on med1scn1 and myb1scn1. Nothing outside the footprints (0.000 m), every seam joined at
  0.000000 m, no border over the ground, the deepest corner 0.28 m (the walls' feet under the
  out maps' ground).
- **One structure fails the default allowance**: in out3scn1 the dropship wreck over crater
  `M` (`V_BDROPC`, with its flames `V_AFLAMC`) stands on the floor and the rim passes under
  it, as the original's did; the new rim is 2.4 m higher under it at one point (1.6 to
  4.1 m, at x -1988, z -2014). The check passes with `--structure-rise 2.5`. The building on
  `MA`/`MB` stands on flat ground now (every sample of its footprint on the floor).
- **Markers and spawns over the sheets** stand on the new ground (ADR 0067 sets a spawn on
  its support). out1scn1: the spawn 58 m up `JA` is 4.6 m lower (slope 27 to 20 degrees),
  the marker and spawn at its foot 2.5 m lower, the spawn on crater `D`'s apron 1.6 m lower.
  The largest elsewhere: three points on the `HA`-`HD` range in myb1scn1 stand 25 to 27 m
  lower (the new range's shoulder is lower there): to look at when myb1 is flown.
- **In the client** (checklist 24's build, `<flight-builds>\67e1d52f\`, by the levers;
  the packages read from the share): the self-test passes with the 51 packages loaded and
  381 placements colliding; Classic with the folder forced is identical in RGB to Classic
  (0 px in 24 stills); `--probe sheet-stand` passes (over 10,851 points of the drawn sheets
  the support is the drawn surface, largest difference 0.00 cm); `--probe sheet-climb`
  passes (all 381 remade sheets in place of the original's collision, 253,892 triangles in
  for 9,547 out; a walk up and down 51.7 m over 140 m never leaves the ground and meets no
  wall).
- **The climb probe's own test** was wrong and is mended on this branch (`b6039d81`): a walk
  stops 4 m short of the top by design, but the feet were held to the top's own height
  within 1.5 m, so any route whose last 4 m rise more than 1.5 m failed, and the check
  passed or failed by which route it tried first. The flight build's probe is the old one:
  on these packages it says 3 of the 12 greatest climbs stopped short and passes on the
  fourth. The mended probe (an instrumented client from `fleet/out1-climb`, on `lods-6`,
  which differs from `lods-7` in where each spur ends and in three hills' summits) walks
  all 12 with no tick off
  the ground, no landing and no wall, the support at each outline never falling more than
  1 mm in a tick; the first build's fell 0.22 to 0.28 m.
- **The synthesis' own tests**: `python tools/remake/test_terrain_synth.py` (6: scree and
  the cap, the seeds, a mountain inside its footprint and under its caps, a crater round
  inside the octagon, the mesh on the outline and facing up with a shared seam).
- **The clay review** of all 25 groups, the original beside the new, from a Mech's eye and
  from above: `clay-7/sheet-<first sheet>.png`.
- **Not checked**: a fight on the new ground (L8's valley tests by name); the random areas
  `black1` to `black7`, which place ten of the mountains; out2scn1 to out4scn1 and the four
  mountain scenes in the client (their packages are checked, not rendered).

## The GTX 960

out1scn1 on the R2, checklist 24's build, 20 s a run after a warm-up, each variant twice
(A B C C B A), at the start and stood at a marker 800 m from a mountain, turning ("the
hill"). Measured on `lods-4`, which has the same triangles within 2% and none of the walls
(`<lane-scratch>\out1-world\r2\`):

| ms, medians | the original | checklist 23's set | made anew |
| --- | --- | --- | --- |
| GPU busy, the start | 10.28 | 11.15 | 11.29 |
| CPU frame, the start | 7.78 | 8.81 | 9.66 |
| whole frame, the start | 16.85 | 19.10 | 19.90 |
| GPU busy, the hill | 12.75 | 13.73 | 13.67 |
| CPU frame, the hill | 9.49 | 11.17 | 11.30 |
| whole frame, the hill | 20.55 | 23.00 | 23.30 |

The GPU pays about what checklist 23's set cost it (the fans 0.48 / 1.06 / 1.19 ms at the
start). The rest is the CPU's: 381 placements are drawn remade against 139, each its own
draw (424 draws of the world against 360 and the original's 130; gathering the world's
lists 0.45 / 0.87 / 1.30 ms). The 242 sheets of the small craters are most of that
difference. The slope band lever costs nothing at the start and 0.1 ms of GPU at the hill.

Confirmed on `lods-7` as it is flown, with the band (A C E E C A beside the original and
`lods-4` again, which repeated the table to 0.1 ms): GPU busy 11.41 ms at the start and
13.81 at the hill, the CPU frame 9.66 and 11.52, the whole frame 20.05 and 23.65; that is
0.2 ms of whole frame over `lods-4`, all in the GPU's fans (253,892 faces against
239,385, and the band).

## How to fly them

No client change: checklist 24's build draws them with the world assets lever on, the
folder first in the roots, and the sheets' slope band widened (one line):

```powershell
& '<worktrees>\Fly-Fleet.ps1' -Scene out1scn1 -Levers @{ MERCS_WORLD_ASSETS='remade'; MERCS_SHEET_STEEP='18,32'; MERCS_WORLD_ASSETS_DIR='<imports-share>\remake\world\out1-world\lods-7\packages;<imports-share>\remake\world\l12\lods-sig2-20261021\packages;<imports-share>\remake\world\l12\lods-20261021\packages;<imports-share>\remake\world\l11\lods-2026-10-25b\packages' }
```

`-Scene out2scn1`, `out3scn1` and `out4scn1` the same. Without `-Levers`, the archive's
craters and mountains as today: the control. Without `MERCS_SHEET_STEEP`, the craters'
aprons are drawn as stone (below). The out maps are not in `REMADE_SCENES`.

## What the surface still wants (the second step)

The geometry is as far as a package alone can go; two things in the picture are the
client's:

- **The slope band.** On the out maps a sheet's material is chosen by slope with the band 5
  to 12 degrees (`slope_materials.rs`). A crater's apron leans 8 to 15 degrees, so at the
  default band a crater made anew is a stone disc. `MERCS_SHEET_STEEP=18,32` draws it as a
  grass ring with rock on its inner wall, but the lever moves every sheet of the scene. A
  package should carry its own band.
- **The ground's cover.** ADR 0209 draws the earth, the cover's colour and the plants on
  the relief ground alone; a sheet keeps its own plain grass. So every crater is a pale
  green mound on the sandy ground, and a mountain's brown foot ends in a line. The sheets'
  shader needs the ground's layer where a sheet's shallow material is the floor's own, and
  the foot eased into it.

Lane out1-surface built both the same night as a preview (branch `fleet/out1-surface`, from
this branch's `054e255a`; ADR 0211, *Proposed*; its own section of this account follows
this one): a package may name its own band (`remake.json`'s `slope_band_degrees`),
and behind `MERCS_SHEET_COVER=on` (off by default, Enhanced only) a sheet whose image is the
floor's draws the ground's layer on its shallow layer and any other remade sheet eases its
foot into the ground's colour over 2.5 m. With the lever off its frames are the base
build's. The synthesis writes the band when the recipe names one for a kind
(`"slope_band_degrees": [18, 32]` under `crater`). The recipe names it since the owner flew
the preview (checklist 25: "Looks great and resolves my concerns of the poor blending into
the relief terrain"; his next session's prompt: "I liked it as built"), so the next
candidate's crater packages carry it; for the preview the candidate's packages were copied
with the band on the 34 crater packages alone: `lods-7-band` beside `lods-7` (`scripts/add_band.py`; every
`model.glb` and sidecar the same bytes). Stills, this build's levers beside the preview:
`sheets-7-cover/out1-surface.jpg`.

```powershell
& '<lane-scratch>\out1-surface\Fly-Surface.ps1' -Packages '<lane-scratch>\out1-world\lods-7-band\packages'
```

(`-Cover off` added flies the same build with the lever unset.)

## The surface (lane out1-surface, a preview)

[ADR 0211](../decisions/0211-a-sheet-made-anew-sits-in-the-grounds-cover.md), **Proposed,
unflown**. The step he put second ("the surface once he has approved the shapes"), built as
an option beside the shapes. This part does change the client, under Enhanced only.

- **A package's own steep band.** A package's `remake.json` may carry
  `"slope_band_degrees": [18, 32]` (`[from, to]`, degrees); the client takes it for that
  package's sheets in place of the table's 5 to 12, so a crater's apron (8 to 15 degrees) is
  grass without `MERCS_SHEET_STEEP`. A package without the field draws as before. The
  synthesis writes the field when the recipe names a band for a kind.
- **`MERCS_SHEET_COVER=on`** (off unless set):
  - a sheet whose image is the floor's own (the craters, `OUT1GROU`) draws its shallow layer
    as the relief ground is drawn there: ADR 0209's earth and cover, from the same field at
    the same world position. The rock on the inner wall stays.
  - any other remade sheet (the mountains, `OUT1CLIF`) eases to the ground's colour over the
    first 2.5 m above the floor's plane (`MERCS_SHEET_COVER=<metres>` for another height),
    so no outline shows at its foot.
- **Plants.** The foliage's plants and tufts already stand on these sheets where the slope
  at their foot is under 30 degrees (the packages' triangles are in the dressing's support);
  under the lever the ground beneath them is the cover's, as beside the sheet.

With the lever unset and no package naming a band, the world's shader is the text it was.

## Carrying this to the other maps

The synthesis knows two kinds: a mountain or range (one height over each point) and a
crater. What each remaining group of maps needs, in the order it would be cheapest:

1. **out2scn1 to out4scn1**: the same packages; fly them, and look at out3's wreck.
2. **dom1scn1, rog1scn1, med1scn1, myb1scn1**: the 17 mountains are built and checked
   there; their own sheets (terrain-2's 26 blocks) want recipes. med1's road under five
   mountains wants its tunnel (the owner's Q12 of checklist 23): a new kind, a mountain with
   a way through it. myb1's markers on the `H` range want a look.
3. **sig1scn1's mesas** (6 ms on the GTX 960 as carved): a new kind, a flat top over a
   cliff, with a budget from the start.
4. **Ground a Mech fights on** (lut4's valley, tra1's dunes, the mcc maps): one height over
   each point, so the mountain's steps apply, but with roads painted on (`keep_images`) and
   every marker on it; the walkable caps become the whole of the work.
5. **Walls with overhangs** (sig2's canyon, the spa cave): not a height field; the
   rollout's carve stays the method until a kind is written for them.

Per map the steps are the same: `mercs-remake world-export`, a first build, `world-sheet-check
--outline new --markers` to learn what stands on the sheets, the recipe, the build twice,
UVs and sidecars, the check on every scene that places a sheet, the stand and climb probes,
the game's stills beside the original's, the GTX 960, a checklist line.

## The other four maps' ranges (lane ranges-2, 2026-11-22)

**Proposed, unflown; packages behind the levers, nothing a default.** dom1scn1, rog1scn1,
med1scn1 and myb1scn1 place five ranges the out maps do not: `A` (4 sheets, all four
scenes), `F` (1; med1, myb1), `G` (4; dom1, med1, myb1), `I` (4; med1, myb1) and `L` (3;
rog1, med1, myb1, and the random area `black3`). The recipe is
`tools/remake/world_detail/ranges-anew.json`: the out maps' styles, its own seed.

What the synthesis learned for them (`terrain_synth/build.py`):

- **The seat is the highest floor.** `A` and `G` stand at the model's 0 in dom1scn1 and
  0.28 m higher in the other scenes; `F` (floor at -0.33), `I` and `L` (-0.28) stand at one
  height wherever they are placed. A group the reference scene (dom1scn1) does not place is
  seated on the highest floor any scene gives it, and a build fails for a group whose seat
  lies under any scene's floor, since that is the buried foot of the out maps' first build.
- **A road under a mountain is not a structure to draw back from.** The check's markers file
  lists med1scn1's road `TL1IVARD` as a structure over `AA`, `AD`, `GD`, `LA` and `LC`.
  `structures.under` names it, so those ranges are built as plain mountains and the road
  ends in the mountainside at its six portals as in the original. The owner's choice (a
  bore, a portal piece, holding the ranges, a cutting) is a change of the recipe.
- **Crags by the same measure**: the out maps' two crag ranges were those whose original
  ground lay under 40 degrees on 69% and 64% of their area. `F` (94%) and `I` (82%) are
  `standard`.

**Built and checked: `F` and `I`** (`<imports-share>\remake\world\out1-world\ranges-2\lods-fi-1\packages`,
5 packages and their sidecars, 20 files, `lods-fi-1-sha.txt` beside it):

| group | style | summit, m (original) | footprint | faces under 40 degrees (the original's ground) | walked to from the floor, m (original) | triangles |
| --- | --- | --- | --- | --- | --- | --- |
| `FA` | standard, `summit` 1.05, 14,000 points | 72 (73) | 86% | 95% (94%) | 69 (73) | 19,263 |
| `IA-ID` | standard | 105 (112) | 92% | 93% (82%) | 105 (112) | 38,983 |

`I`'s lesser tops stand lower than the original's (`IA` 57.9 m for 67.2, `IB` 61.9 for
72.6, `ID` 94.0 for 112.3): to weigh when it is flown. Nothing stands on `F` or `I` in
either scene (no marker, spawn or structure).

- A second run wrote the same bytes; the UV pass and the sidecars as for the out maps.
- `world-sheet-check --outline new` on the finished packages: 5 of 5 placements on med1scn1
  and on myb1scn1; nothing outside the footprints (0.000 m); 9,883 m of border, 6,302 m
  seated and 3,581 m joined at 0.000000 m; nothing buried, nothing sunk.
- In the client (this branch's release build; the roots: this folder, the out maps'
  `lods-8`, the three flown folders; `MERCS_WORLD_ASSETS=remade`, `MERCS_SHEET_COVER=on`),
  on med1scn1 and on myb1scn1: the self-test ok with 13 placements remade (126,463 triangles
  in for 1,413 out); `--probe sheet-stand` passes (4,042 points, the support the drawn
  surface, 0.00 cm); `--probe sheet-climb` passes (the 12 greatest climbs walked, none
  short; 61.6 m up over 160 m, never off the ground, no wall); Classic with the folders
  forced 0 px in 24 stills (the same compare sees 135,702 and 93,578 px between the
  original and the new under Enhanced).
- Stills, the original over the new: `ranges-2\sheets\med1scn1-fi-1.png`,
  `myb1scn1-fi-1.png`; the clay review `ranges-2\clay-fi-1\`.

**Built and checked: `G`** (`ranges-2\lods-g-2\packages`, 4 packages, 16 files,
`lods-g-2-sha.txt`) **and `L`** (`ranges-2\lods-l-2\packages`, 3 packages, 12 files,
`lods-l-2-sha.txt`; `lods-l-1` is the first build, kept for the comparison below). `G` is three groups where dom1scn1 seats it (the `GB`-`GC` seam lies
under dom1's floor): the two small hills `GA` and `GB` take the out maps' small-hill
parameters (`CA`'s kind), `GC` with `GD` is a range. `L` (68% under 40 degrees) is `crags`.

| group | style | summit, m (original) | footprint | faces under 40 degrees (the original's ground) | walked to from the floor, m (original) | triangles |
| --- | --- | --- | --- | --- | --- | --- |
| `GA` | standard, small-hill parameters | 25.5 (25.3) | 92% | 89% (93%) | 26 (25) | 1,649 |
| `GB` | standard, small-hill parameters | 44.7 (45.4) | 91% | 92% (86%) | 39 (45) | 7,421 |
| `GC-GD` | standard, 8,000 points a sheet | 90.7 (92.8) | 89% | 90% (79%) | 84 (93) | 20,699 |
| `LA-LC` | crags, `summit` 1.05, 10,000 points a sheet | 114.6 (116.5) | 91% | 80% (68%) | 97 (117) | 37,365 |

- A second run wrote the same bytes; the UV pass and the sidecars as before.
- `world-sheet-check --outline new`: `G` 4 of 4 on dom1scn1, med1scn1 and myb1scn1 (5,069 m
  of border, 3,990 m seated, 1,078 m joined at 0.000000 m; the 0.28 m skirt lies under
  dom1's floor); `L` 3 of 3 on rog1scn1, med1scn1 and myb1scn1 (4,397 m, 2,106 m seated,
  2,291 m joined at 0.000000 m). Nothing outside the footprints, nothing failing.
- **med1scn1's road fails the check's structure rule at its default allowance** (0.01 m),
  as it must while the road is undecided: over the road the new `GD` stands at most 0.79 m
  higher than the original's rock (`--structure-rise 0.8` passes) and the new `LA` 2.89 m,
  `LC` 0.64 m (`--structure-rise 2.89` passes). Nothing was cut. The rock over the road
  along it (`scripts\portals.py`, `check-<tag>\portals-*.json`; the median across the road):
  under `GD` the original covers 131 m and stands up to 22.2 m over the road, the new up to
  17.3 m, and the new rock begins 18 m and 8 m further in at the two portals; under `LA`
  and `LC` the original stands up to 40.7 m over the road, the new up to 22.9 m, beginning
  14 m and 4 m further in. So each portal is a lower, later mouth than the original's.
- In the client (the roots: each range's folder, the earlier ranges', the out maps'
  `lods-8`, the three flown): the self-test ok on every placing scene of the four (`G`:
  27 packages read, 17 placements matched on each of three; `L`: 22 and 12 on rog1scn1, 30
  and 20 on med1scn1 and myb1scn1); `sheet-stand` passes (0.00 cm at every point);
  `sheet-climb` passes (12 walks, none short; the probe does not name the sheets its walks
  are on); Classic with the folders forced 0 px in 24 stills on every scene.
- myb1scn1's marker on `GA` stood on the original's ground 2.89 m up at 37.8 degrees; on
  the new it stands 0.86 m up at 21.6 degrees. Nothing else stands on `G` or `L`.
- Stills: `ranges-2\sheets\<scene>-g-2.png` (three scenes), `<scene>-l-2.png` (three);
  the clay `ranges-2\clay-g-2\`, `clay-l-2\`.

**`L`'s black triangle, and the outline's normals.** `L` as first built (`lods-l-1`) drew a
black triangle at `LA`'s west foot (the review's `l-eye2` on rog1scn1 and med1scn1). One
camera rendered seventeen times with one lever changed each time
(`ranges-2\renders\tri-1\`, `plans\tri-1-*.png`) gave: unchanged to the byte without the
level-of-detail sidecars, without the cover, without the dressing; gone with
`MERCS_SHADOWS=off`. It is triangle 2069 of `LA`'s `model.glb`, a face of 46.1 degrees on
the outline, which the sun (45 degrees up, due east, in every scene read) misses by one
degree. The synthesis had set every outline corner's normal straight up, so the foot was lit
as the floor is: the light term there was 0.60 without shadows, the brightest of the foot,
while the face's own plane was turned from the sun, and the shadow map darkens such a face
whole (0.11). The client does as it is asked; the fault was the package's. Now an outline
corner keeps the plane's normal only where its foot is gentle (the method, above). `L` was
rebuilt (`lods-l-2`: the same positions, package names and collision; 58 such triangles on
`LA` before, none after) and every check above was run again with the same numbers; the
foot there is now dark as a whole, as the original's wall is
(`plans\crop-l-eye2-l1-l2.png`).

**The packages built before this carry the same normals** and were not rebuilt: under this
sun `G` has 10 such triangles, `F` 17, `I` 12, and the out maps' flown `lods-8` 211 in 9 of
its 51 packages (`HA` 56, `HC` 34, `DA`, `EC` and `JB` 27 each, `ED` 25, `CA` 8, `MB` 4,
`MA` 3; `scripts\tri_shown.py`). A still of `HA` and `HC` on med1scn1 shows the black
teeth along their feet (`plans\tri-2-feet.png`, lower row). A rebuild changes their normals
alone.

**Built and checked: `A`** (`ranges-2\lods-a-1\packages`, 4 packages, 16 files,
`lods-a-1-sha.txt`; `sh scripts/range.sh <tag> <a sheet of each group> <letter> <folders>
<scenes>` takes a range through the whole chain). One group, 67% of the original's ground
under 40 degrees: `crags`, `summit` 1.045, 10,000 points a sheet, the count at which the
mesh stands within the 0.25 m tolerance of its field as every other range's does (7,000
points left it 1.20 m off for 13% fewer triangles).

| group | style | summit, m (original) | footprint | faces under 40 degrees (the original's ground) | walked to from the floor, m (original) | triangles |
| --- | --- | --- | --- | --- | --- | --- |
| `AA-AD` | crags, `summit` 1.045, 10,000 points a sheet | 122.8 (122.5) | 91% | 73% (67%) | 116 (123) | 65,138 with the skirt's 812 (`AA` 26,824, `AB` 12,177, `AC` 20,943, `AD` 5,194) |

- A second run wrote the same bytes; the UV pass and the sidecars as before; no outline
  triangle is lit by a lifted normal and turned from the sun.
- `world-sheet-check --outline new`: 4 of 4 on dom1scn1, rog1scn1, med1scn1 and myb1scn1
  (6,313 m of border, 2,821 m seated, 3,492 m joined at 0.000000 m; nothing outside the
  footprints; the 0.28 m skirt lies under dom1's floor). med1scn1 fails the structure rule
  at the default, as `G` and `L` do: over the road the new `AA` stands at most 14.44 m
  higher than the original's rock (95.2 m over the road where the original had 80.8 m) and
  `AD` 7.45 m; `--structure-rise 14.44` passes. Nothing was cut. The road runs 384 m under
  `AA` and `AD`: the original stands up to 95.6 m over it, the new up to 96.1 m; the new
  rock begins 8 m further in at the first portal (6 m in, 8.3 m of rock in the original,
  none in the new; 20 m in, 25.2 and 17.5 m) and 6 m further in at the far one (6 m in,
  9.6 and 1.8 m; 20 m in, 24.6 and 20.4 m) (`check-a-1\portals-TLAMTNAA-TLAMTNAD.json`).
- In the client on all four scenes: the self-test ok (dom1scn1 31 packages read and 21
  placements matched, 212,102 faces in place of 2,382; rog1scn1 26 and 16, 179,590;
  med1scn1 and myb1scn1 34 and 24, 259,881, where out1scn1 as flown draws 253,892);
  `sheet-stand` passes (5,248, 3,896, 6,932 and 6,932 points, 0.00 cm); `sheet-climb`
  passes (12 walks, none short); Classic with the folders forced 0 px in 24 stills on
  every scene (the controls 875,517, 115,691, 214,726 and 133,963 px).
- **dom1scn1's base on `AB` now stands in the open.** Its four structures (`VA1MBHQA`,
  `V_BMBHQA`, `VA1APRTA`, `V_BAPRTA`) have their lowest corners on the floor (0.00 and
  -0.02 m) and the original's rock stood 10.3 to 28.0 m up over their footprints: in the
  original's stills the long building and the pad are inside the mountain and not to be
  seen. The synthesis draws the mountain back 6 m from a structure, so the new `AB` has a
  bay there, reaching 62 m into the original's outline, every one of the 382 footprint
  samples on the floor, and both stand in plain view with two Mechs behind them
  (`plans\a-1-dom1-base.png`). Whether the original meant a base under the rock is the
  owner's to say; naming the four under `structures.under` builds the mountain over them
  as the original did.
- dom1scn1's markers and spawns on `AB`, the original's ground against the new: the pair
  at world 500, 259 m 45.65 m at 10.0 degrees, now 36.57 m at 20.5; the pair at 480, 269 m
  49.44 m at 10.0, now 44.47 m at 17.6; the marker at 600, 312 m 15.45 m at 20.0, now on
  the floor in the base's bay; the spawn at 505, 167 m 5.19 m at 35.5, now 7.98 m at 19.9
  (2.79 m higher). myb1scn1's spawn at `AB`'s foot stood on the floor and stands on the
  new foot, 0.74 m over it at 3.5 degrees. None is on ground a Mech cannot stand on.
- Stills: `ranges-2\sheets\<scene>-a-1.png` (four scenes); the clay `ranges-2\clay-a-1\`.
  From 213 m up the new `A` shows the plane in places where the original showed rock
  (`plans\a-1-dom1-high-markers.png`): by the field there is no hole in the new outline
  and no ground under 2.5 m further than 30 m inside it, so this is the plane in the
  footprint's bays seen over lower saddles (the new volume is 0.84 of the original's);
  not attributed pixel by pixel.

## The seat (2026-11-22, `fleet/fixes-27`)

The owner's checklist 27, on the four scenes that share out1's mountains: "a slight skirting
line around the base of the new mountains where they intersect with the terrain relief", and
"A few of myb1scn1's mountains (especially g-marker) are raised a bit too high above the
ground relief". His guess was the feet's height. On three of the four scenes he is right.

**Why.** The archive places one mountain at different heights against the floor in different
scenes. A package made anew has its outline at one height in its own frame, the floor of the
scene it was made on (*The rules a package made anew keeps*: the highest floor any scene
gives it), and a vertical skirt for the scenes whose floor lies lower. Placed exactly as the
original is, the outline stood on that skirt wherever the floor was lower:

| Scene | Placements moved | By |
|---|---|---|
| out1scn1 (to out4scn1) | none | the outlines lie on the floor |
| dom1scn1 | 1 (`TLAMTNKA`) | 0.01 m |
| rog1scn1 | 13 | 0.27 to 0.28 m |
| med1scn1 | 16 | 0.28 m |
| myb1scn1 | 16 | 0.28 m |

**What is built.** A package made anew already says where its outline lies: `remake.json`'s
`stats.floor_reference_m`, written by the synthesis (`world_assets::Package::seat`; a package
without it, every sheet not made anew, is placed as before). A flight moves each placement
in height alone until that seat lies on the floor plane
(`mercs_app::sheet_collision::seated`), for the collision and the drawing by the same
matrix. The original is still proved against the archive's own matrix, to the bit, before
anything is placed. Nothing is moved where the seat stands more than a metre from the floor
or the placement tilts the sheet. A recording carries the seat it flew with
(`RecordedSheet::seat`, the format's version 4), and `MERCS_SHEET_SEAT=off` places as the
original is.

**Checked.** The table above is the build's own lines, the collision's and the drawing's
alike. `sheet-stand` and `sheet-climb` pass on all five scenes seated. The still of the
marker on range G's `GA` before and after: `<lane-scratch>\fixes-27\sheets\myb1-feet-1.png`.

**The original's own sheets are another matter** (built since as `RULE` 108, both presets: see *The feet, the floats and the road* below and ADR 0215; this paragraph is the measurement it began from). The archive itself holds some
ranges over the floor: G and I 0.43 m on med1scn1 and myb1scn1, F 0.33 m, L 0.26 m (and on
rog1scn1), G 0.15 m on dom1scn1. He has said to set those down in Classic too. The census
for that rule is `mercs-app`'s `sheet_floats::` (ignored; 286 kind-5 sheets wholly over
their floor in 30 of 108 scenes), and it shows the rule cannot be "over the floor": a
crater's ring stands 0.54 m up on its own apron; aprons and several mountains lie 1 cm up,
which reads as the authors' own margin over the floor's plane (a sheet set exactly on the
plane would share it with the floor's quad); buz1's top and the stations' slabs stand a
hundred metres up on purpose. A rule would take a group of abutting sheets down together,
to that 1 cm, within a reach. It moves what a Mech stands on in both presets, so it is a
`RULE` of its own.

## The feet, the floats and the road (2026-11-23, `fleet/fixes-28`)

The owner flew checklist 28 and wrote: "We're still getting that faint black line around the
edges of the mountain bases where they meet the ground relief"; "the foot should blend
smoothly into the ground"; "Give them all Row 6"; and "Yes" to setting the original's
floating mountains down.

**The black line was the wall.** A package made anew closes its foot with a wall 0.28 m
straight down from its outline (*The seat*). Seated, the wall hangs from the floor's plane
down: its top edge shares the plane with the ground and took a row of pixels from it at a
low angle, drawn black because under the ground it is in the ground's shadow. Attributed by
a build that left the walls' triangles out at load: the line went at the same pixels. A
placement whose seat's plane is nowhere over the floor's is **buried**
(`world_assets::buried`), and a buried wall's lower corners are drawn at the corners over
them (`wall_tops`, `Substitute::drawn_at`), so its triangles have no area. It is not done at
load because the collision reads the same triangles (a recording carries their digest) and
the far levels must match the full list. The export gives most walls vertices of their own,
so a wall's lower corner is "a vertex no triangle with area in plan uses, exactly under
another corner of its own triangle". `MERCS_SHEET_SEAT=off` draws every wall. Ranges F, I
and L have no wall, and from myb1scn1's Nav Beta no wall was in sight: his "not near Nav
Beta".

**The step in tone was the light.** With the line gone the outline still showed, from above
too. By the shading channels on out1scn1 at range J's foot (`MERCS_SHADING_DEBUG`): albedo
118.9 against 113.2 of 255, light 213 against 173. The relief ground is lit through its
material's normal map and occlusion; the foot's ground was lit flat and unoccluded. The
foot now takes the floor's normal and ORM and its variant's surface (the world group's
bindings 11 to 13), blended by the albedo's own share, and where the ground's share is
whole the foot's normal and ORM are the ground's. The foot over the ground beside it, from
above: 1.125 before, 1.030 after. The world's fragment stage already sampled wgpu's default
of 16 textures, so the client asks its device for 19 where the adapter has them
(`mountain_look::LIT_TEXTURES`); a device without the room lights the foot flat, and
`MERCS_MOUNTAIN_LOOK=all,flat` is the foot before. On the GTX 960 the lit foot costs nothing
measurable (whole frame 19.85 ms against 19.80 at out1's start, 23.65 against 23.80 by a
mountain). **A measuring trap**: `MERCS_DRESSING=off` makes the relief ground on a grassland
draw another ground than the one flown; tone is measured with the foliage on.

**A mountain is one by its package.** The cover took a sheet whose every image is the
floor's own as ground. On med1scn1 the archive binds ranges H, J and K (eight sheets) to the
floor's image, so they wore the floor's sand all over. A package says what it was made as
(`remake.json`'s `recipe.kind`; `world_assets::mountain_of`), and a mountain eases its foot
and draws the look whatever its image (`resident_world::takes_ground`). myb1scn1 has none
bound so.

**The original's floating sheets are set down** (`RULE` 108, both presets; ADR 0215;
`mercs_app::sheet_floats`; `MERCS_SHEET_FLOATS=authored`): each group of touching kind-5
sheets wholly over its floor, within a metre, moved down to the authors' own centimetre; 98
sheets in 16 scenes. A sheet made anew is then seated from where the rule left its
original, so on the scenes that fly remade nothing is seen to move.

**med1scn1's road runs through G and L in the open.** His checklist 27: "a walkable tunnel
through range A [...] and open gaps through ranges G and L". The synthesis draws a mountain
back from a structure's footprint, and the road was exempted for every group by
`structures.under`. A group may now `open` such a structure, with its own `clear`
(`terrain_synth/build.py`: `under_samples`, `opened`); `ranges-anew.json` opens `TL1IVARD`
for the groups `TLAMTNGC` (`GC`, `GD`) and `TLAMTNLA` (`LA`, `LB`, `LC`). Built as
`lods-g-4` and `lods-l-3` beside the others on the share. In G the spur east of the road is
a hill of its own behind a pass about 62 m wide; L is drawn back from the road along its
south foot, about 56 m. The sheet checks pass at the default allowance where med1scn1's had
needed `--structure-rise`: every footprint sample of the road is on the floor.

**A's tunnel: the proof, and what the mesh must keep to.** Not built here; built in the
next section. The support takes the
highest candidate within 10 m of a Mech's feet, and from above (`RULE` 55) only a polygon
facing up, so a bore's roof holds nothing and the mountain's own surface over the bore
holds a Mech only within 10 m of its feet
(`mercs-sim`'s `support::tests::a_bore_holds_a_mech_on_its_floor_under_enough_rock`). The
bore needs no change to the simulation as long as the rock over the road is nowhere thinner
than the band less the bore's height: a portal is cut as a face, not left as rock thinning
to nothing, or a jump inside puts a Mech on top of the mountain. The synthesis is one
height over each point, so the bore is a new kind of mesh, and the stand and climb probes
must read a surface with a roof over it the same way.

## The bore, and a scene's own packages (2026-11-23, `fleet/fixes-29`)

The owner flew checklist 29 and wrote of range A's tunnel: "We'll build it [...] We might make
this map a multiplayer selection option for various gamemodes however, and for that purpose
I'd like to make the tunnel real." [ADR 0216](../decisions/0216-a-range-may-have-a-bore.md)
is the decision; this is how it is made and how to make another.

**A bore is cut, not grown.** A group's recipe may name a structure it follows
(`"bore": {"structure": "TL1IVARD"}`; the rest are `terrain_synth/bore.py`'s `DEFAULTS`). The
group is synthesised and meshed as always; then `build.py` closes the mesh underneath into a
solid (`bore.solid`), plans the bore from the field and the structure's footprint
(`bore.plan`), and has Blender's exact boolean take three solids out of it (`bore.cutters`,
`bore_blender.py`, run headless from the synthesis in about 5 s): an arch along the road and
a cutting with a headwall at each end. What comes back is cut off at the floor, welded on the
whole centimetre and sorted (`bore.tidy`), given a vertex for each side of a crease
(`bore.shaded`: the mountain's surface keeps the field's normals, each other part the mean of
its own faces') and a wall under every open edge on the floor (`bore.skirt`). From there the
chain is the one every range takes.

**What the shape keeps to**, each for a reason in how the game reads a sheet:

| The mesh | Why |
|---|---|
| the mountain's surface at least `rock` (8 m) over the roof and `band` (12 m) over the floor, across the bore's width and a metre more | the support stands an actor on the highest face looking up within 10 m of its feet; under 8 m of rock even battle armour at the roof is out of that band |
| the walls lean in (1.8 degrees), the headwall leans out over the cutting (1 degree) | a face that looks down holds nothing; one that looks up over the road would be a place an actor is put |
| nothing exactly upright | the client takes a vertex under another corner of its own triangle, used by no face with area in plan, for a buried skirt's foot (`world_assets::wall_tops`) and draws it collapsed |
| the bore's faces look into the bore | a shot and a Mech's sweep meet a face only from its front (`projectiles::segment_hit`) |

**The portals are found, not placed**: the longest run of the road with rock enough over it.
`bore.plan` refuses a road that is not straight under the group and a ridge too low to hold
a bore 40 m long.

**To check one**: `bore_check.py BUILD [OLD BUILD]` (the session's scratch) reads the packages
as the game does: every face looking up over a grid of floor points, the roof's facing, the
client's wall rule, and against an older build which triangles changed. `world-sheet-check`
knows a roof by counting the faces over a structure's footprint sample (an even number: the
lowest is a roof, and the ground is the floor). In the client, `--probe sheet-bore <scene>`
with `MERCS_SHEET_BORE=<x0>,<z0>,<x1>,<z1>,<half width>,<crown>` flies a Mech through it, at
its walls, under its roof and at its headwall.

**A scene's own packages.** One scene may want of a range what the others that place it do
not: med1scn1's road runs under ranges A, G and L, and dom1scn1, rog1scn1 and myb1scn1 have
no road there. The recipe holds such wishes as a variant (`variants.med1scn1`: its `scenes`
and the `groups` laid over the recipe's own), `build --variant med1scn1` builds those groups
alone, and each package says in its `remake.json` which scenes it is for (`only_scenes`). The
client reads a flight's scene's own packages first and leaves another scene's out
(`world_assets::for_scene`), so the variant and the shared package stand in the same roots.
Without `--variant` the recipe builds the ranges as every scene shares them.

**As built**: `lods-med1-1` (range A with its bore, G's `GC` and `GD` and L's three sheets
with the road in the open: nine packages for med1scn1 alone) beside `lods-a-1`, `lods-g-3`,
`lods-l-2` and `lods-fi-2` (the same ranges for every scene) under
`imports\remake\world\out1-world\ranges-2\` on the share. The folders `lods-a-2`, `lods-g-4`
and `lods-l-3` hold the same geometry without the scenes' names and are superseded.

## sur1scn1's hills (2026-11-23, `fleet/fixes-29`)

The owner, checklist 29: "We'll need to remake the mountains/hills for sur1scn1 just as we did
for med1scn1 and out1scn1". The first map after the four that share the out maps' mountains.

**What the map holds.** Ten sheets, placed by sur1scn1 alone: hill X (`TLBMTNXA` to `XD`,
247 m high), hill Y (`YA` to `YD`, 123 m) and hill Z (`ZA`, `ZB`, 378 m), 0.4 to 1.4 km
across. No marker, spawn or structure stands on any of them, so the recipe
(`tools/remake/world_detail/sur1-anew.json`) is the out maps' standard style with three things
of its own:

- **A tolerance of half a metre**, and points for the hills' area (30,000 a sheet for X,
  10,000 for Y, 45,000 for Z). They are several times the out maps' mountains; at the out
  maps' quarter metre the budget ran out with the mesh 2 to 5 m off the field. At half a metre
  every group reaches it: 219,987 triangles for the ten sheets, where the rollout's carved
  hills, flown until now, have 255,147.
- **`join`**: the scene places `ZA` and `ZB` a centimetre off each other's borders (24 corners
  touch within 1.4 cm, from the floor to 364 m). The borders' test wants both ends of a shared
  segment within 2 cm after rounding and saw two hills, each ending in a cliff along the seam.
  A recipe may name sheets as one group.
- **The summits brought back** (`summit` 1.026, 1.042, 1.044): 246.9 m against the original's
  246.5 for X, 117.9 against 122.7 for Y (its top is ground a Mech walked, which is held
  gentle, and does not answer to the number), 370.9 against 377.7 for Z.

**A seam's pinholes.** Joined, hill Z's rasterised footprint had ten single nodes on the seam's
line in neither sheet. A hole in a footprint is outline to the synthesis, which digs to the
floor there: ten pits along a ridge 360 m up, and a summit of 327 m. A hole of up to 9 m2
inside a mountain group's footprint is now closed with its neighbours' height before the
synthesis (`build.py`'s `SEAM_HOLE_M2`; a package's `stats.seam_nodes_closed`). A group with
no such seam is built as before: ranges G and L rebuilt with the change write `model.glb`
byte for byte as they were.

**Built and checked**: `sur1-anew\lods-1` on the share (the session's `chain.sh 1`): a second
run the same bytes, UVs, levels of detail, `world-sheet-check --outline new` exit 0 on
sur1scn1 with every border seated or joined. In the client, with that root before the flown
ones (the first package of a sheet is the one read, so they stand in for the carved hills):
ten sheets drawn and collided, `sheet-stand` and `sheet-climb` pass. X and Z are among the
sheets `RULE` 108 sets down 27 cm; the seat lifts a package back to the floor as it does on
the other maps.

**The hills' grass against the ground's** (the owner on the first stills: "the grassy
regions on the mountains don't seem to match the grass colour on the ground relief"). The
hills' own turf (`SUR1GRO3`) stood 15 degrees of hue toward yellow of the ground's green,
which is the foliage's layer over the floor's material, and it was all turf where the
ground is cover and sand in patches. Of seven rows he picked the ground itself on the
hills' gentle ground. Shown myb1scn1's moss and then the mountains of soil both ways, he
made it the rule for every mountain: "I think that should be the general rule for our
mountains in all scenes moving forward", and "ground on the soil mountains too" (ADR 0211,
*The ground itself on a mountain's gentle ground*, with the measurement, the three steps
and the GTX 960's numbers). So a map made anew after this one takes it without a word:
what the steep rock leaves of a mountain is the ground, and its own shallow material shows
only where the rock gives way to it.

## sig1scn1's mesas (2026-11-23, `fleet/fixes-29`)

The owner's order after sur1scn1: "sig1scn1's nine mesas, made anew: a new kind of shape for
the terrain tool. Start with what stands on each mesa and a first shape of one mesa to show
me before building all nine."

**What the map holds.** Nine sheets, `TLBMESAM` to `S`, `TMBMESAT` and `U`, in seventeen
placements, each mesa standing alone (no two abut), over 6 by 4.5 km. Five are tables (O, P,
Q, R, S: an apron of 9 to 34 degrees rising 60 to 100 m, a wall past 70 degrees some 200 m
tall, a top of 2 to 3 degrees) and four are buttes (M, N, T, U: wall from the floor at 65 to
82 degrees, with M's shelf 104 m up between its two peaks and N's terraces). The player's
spawn and two markers stand on M's shelf; two markers and three spawns on one placement's
top of R and of S; nothing on the others, and no structure on any. The runway's strips and
lines (`TL1STRPQ` to `S`, `TL1LINEB`, `C`) lie on the open floor south of M, over no mesa.
`T` and `U` are placed 1.63 m over the floor.

**The kind** (`terrain_synth/mesa.py`; a recipe's `kind`, or a group's). A mountain is one
mass that rain shapes. A mesa is read as kinds of ground, each made its own way:

- *Plateaus*: the original's gentle ground that a wall holds up off the floor (a top, a
  shelf, a terrace). Kept where they are and at their height; under a marker or a spawn
  the ground is the original's own.
- *Walls*: made from each plateau's rim outward: a sheer cap, then beds with level benches,
  the rim drawn into buttresses and alcoves and the face fluted, never in under a marker.
- *The apron*: the original's gentle ground joined to the floor, smoothed and run on under
  the wall (the wall's foot is where the two meet), cut by rain; a fringe of scree where a
  wall stands on the floor.
- *Crags*: the original's steep ground that stands higher than every plateau (M's two
  peaks, 400 m over its shelf). A wall only falls from a rim, so a first build lost them
  (the summit 443 m for 502, the volume 0.47 of the original's); they keep the original's
  mass, in the walls' own beds and ribs.

One height over each point still: a wall leans back a little and has no overhang.

**His words on the shape.** Shown a finer and a bolder first shape of R in clay:
"somewhere between A and B would be ideal, perhaps some of each would be the right choice
for variety. the 24,000 triangle budget for the mesa is acceptable." So the kind's defaults
are the middle, the recipe (`world_detail/sig1-anew.json`) names `fine`, `standard` and
`bold` and gives the nine one each, and `max_points` is 12,000. **The budget ends the
meshing before the tolerance does**: the mountains are held to half a metre, and a mesa's
worst node is 10 to 37 m off its field (a bench's edge moved), which is what 24,000
triangles give of a wall with beds.

| Sheet | Style | Triangles | Summit, m (original) | Volume | What is kept |
|---|---|---|---|---|---|
| `TLBMESAM` | bold | 23,627 | 492 (502) | 0.94 | five plateaus (its shelf), the two peaks as crags; three markers within 5 cm |
| `TLBMESAN` | fine | 23,795 | 463 (464) | 0.93 | four plateaus (its terraces) |
| `TLBMESAO` | fine | 23,660 | 308 (309) | 1.08 | its top |
| `TLBMESAP` | bold | 23,709 | 296 (296) | 1.42 | its top |
| `TLBMESAQ` | standard | 23,653 | 387 (391) | 1.29 | its top |
| `TLBMESAR` | standard | 23,680 | 308 (309) | 1.07 | its top; five markers and spawns within 5 cm |
| `TLBMESAS` | bold | 23,624 | 308 (309) | 1.08 | its top; five markers and spawns within 1 cm |
| `TMBMESAT` | standard | 23,763 | 385 (391) | 0.65 | two small plateaus; slimmer than the original |
| `TMBMESAU` | fine | 23,791 | 391 (392) | 0.99 | its wide top |

P and Q are fuller than the original (a wall at 74 degrees where the original's stands at
86, over a low apron) and T slimmer; neither was tuned.

**Two materials.** O and S carry `SIG1GROU` on their tops beside the walls' `SIG1CLIF`, and
the packager wrote one material a sheet. A recipe's `material: "most"` takes the one that
draws the most triangles. Nothing is lost by it: the client pairs `SIG1CLIF` as shallow
`SIG1GROU` over steep `SIG1CLIF`, so every mesa's gentle ground (top, shelf, apron) is drawn
in the floor's material, O's and S's tops as the original's were.

**Built and checked**: `sig1-anew\lods-1` on the share (`sig1-anew\scripts\chain.sh 1`):
213,302 triangles for the nine, a second run the same bytes, UVs, levels of detail,
`world-sheet-check --outline new` exit 0 on sig1scn1 (17 of 17 placements), 36 files
verified. In the client: seventeen placements drawn and collided remade, 402,936 triangles
in place of 1,408 (the carved mesas of the rollout were 984,083), `sheet-stand` and
`sheet-climb` pass. The builder's change leaves the other recipes alone: sur1scn1's hill Y
rebuilt writes its four `model.glb` byte for byte.

## dou1, rec2 and wou1's thirteen (2026-11-24, `fleet/fixes-31`)

**Proposed, unflown, behind the lever; nothing a default.** dou1scn1, rec2scn1 and wou1scn1
place one set of thirteen mountain sheets, `TLAMTNQA` to `WA`, each once and at the same
height in all three. The rollout carved them (terrain-3, `world_detail/dou1.json`); here they
are made anew by the out maps' kind. The recipe is `tools/remake/world_detail/dou1-anew.json`.

Twelve are mountains already made anew under other names, the original's positions the same
to the centimetre (`dou1.json`'s account): `QA`-`QD` are the range `IA`-`ID`, `RA`-`RD` the
range `AA`-`AD`, `SA` is `FA`, and `TA`, `UA`, `VA` are `BA`, `CA`, `DA`. Each takes its
twin's style, parameters and mesh; `WA` has no twin and is `standard` (92% of its original
ground under 40 degrees). They are new instances of the kind, not the twins' shapes: a
group's noise is hashed from the recipe's seed and its name.

Two things the three scenes brought:

- **A seam a centimetre open.** dou1scn1 places the halves of Q and of R a centimetre off
  each other's borders, as sur1scn1 does `ZA` and `ZB`. Built apart, each half draws its foot
  in along the seam and the range has a trench its twin has not. `join` names each range's
  four sheets as one group.
- **One range placed two ways.** dou1scn1 stands `QC` and `QD` 399.99 m and 449.99 m from
  `QA`; rec2scn1 and wou1scn1 stand them 400.00 m and 450.00 m. One making of Q cannot be
  exact in all three, and the builder refuses it ("placed differently"). A group's **`apart`**
  (`terrain_synth/build.py`) names the scenes that stand it differently: the build every
  scene shares is made of the other scenes alone, and a variant for such a scene of its own
  scenes alone. So Q is built twice: once for rec2scn1 and wou1scn1, and once more as
  `variants.dou1scn1`, four packages that say they are dou1scn1's and are read first there,
  as med1scn1's nine are. No recipe before this one has the word: sur1scn1's hill Y rebuilt
  with the changed builder writes its four `model.glb` byte for byte. (With the shared Q,
  dou1scn1 still passes the sheet check: a centimetre is inside its allowance.)

| group | style | summit, m (original) | faces under 40 degrees (the original's ground) | walked to from the floor, m (original) | triangles |
| --- | --- | --- | --- | --- | --- |
| `QA-QD` | standard | 105.5 (111.6) | 93% (82%) | 106 (112) | 38,535 |
| `QA-QD`, dou1scn1's own | standard | 107.6 (111.6) | 93% (82%) | 101 (112) | 38,699 |
| `RA-RD` | crags, `summit` 1.08, 10,000 points a sheet | 120.7 (122.5) | 73% (67%) | 117 (123) | 64,595 |
| `SA` | standard, `summit` 1.05, 14,000 points | 71.4 (73.2) | 95% (94%) | 71 (73) | 18,623 |
| `TA` | standard, `summit` 1.08 | 59.6 (62.6) | 93% (82%) | 60 (63) | 4,734 |
| `UA` | standard, small-hill parameters | 55.3 (57.6) | 81% (69%) | 49 (58) | 3,898 |
| `VA` | standard, `summit` 1.07 | 76.0 (77.9) | 66% (57%) | 68 (78) | 7,695 |
| `WA` | standard, `summit` 1.08 | 56.2 (57.6) | 97% (92%) | 56 (58) | 7,289 |

145,369 triangles a scene (145,533 on dou1scn1) for the original's 1,385. Every summit is
within 5.5% of the original's. Nothing stands on any of them in any of the three scenes: no
marker, spawn or structure.

**Checked.**

- A second run wrote the same `model.glb` and `remake.json` for the thirteen and for dou1's
  four; the UV pass checked all of them.
- `world-sheet-check --outline new`: 13 of 13 placements on rec2scn1 and on wou1scn1 with the
  shared folder, and on dou1scn1 with its own Q in place of the shared one.
- In the client (`efdcd818`'s release build, High quality, the roots: dou1's own Q, the
  shared thirteen, then the flown folders), on each of the three scenes: the self-test ok
  with 13 blocks remade; `sheet-stand` passes (3,958 to 3,961 points, the support the drawn
  surface, 0.00 cm); `sheet-climb` passes (the 12 greatest climbs walked, none short);
  Classic with the folders forced is the archive's world in 60 of 60 views. Flight build 30's
  client (`1bb98913`) reads the same folders from the share (dou1scn1's self-test ok).
- Stills, the original over the new from the same cameras:
  `<imports-share>\remake\world\dou1-anew\review\dou1-review.jpg`,
  `rec2-review.jpg`, `wou1-review.jpg`. dou1scn1 is a grassland as out1scn1 is. rec2scn1's
  ground is dry tan earth, and the ground on the gentle slopes makes its mountains mostly
  that colour where the original's were dark stone all over. wou1scn1's are pale rock under
  moss, as myb1scn1's are.

**The GTX 960** (original against made anew, the packages without their level-of-detail
sidecars, so an upper bound; one pass of two 20 s runs; the whole frame's median, ms):

| | the original's | made anew | |
| --- | --- | --- | --- |
| dou1scn1, the start | 18.45 | 20.10 | +1.65 |
| rec2scn1, the start | 14.10 | 15.80 | +1.70 |
| rec2scn1, at the R range's corner | 14.50 | 17.20 | +2.70 |
| wou1scn1, the start | 19.75 | 22.05 | +2.30 |
| wou1scn1, at the R range's corner | 16.70 | 22.05 | +5.35 |

(dou1scn1 at the range's corner read +1.70, but its turn there did not face the range: the
row `world: fans` moved 0.1 ms where rec2scn1's, of the same mountains from the same place,
moved 0.76. Not a measure of the range.) The rollout's budget was about 2 ms a scene. Where
a range fills the view the cost is the look on its pixels, as on sig1scn1's mesas (ADR 0219).

**Why they are not defaults.** The owner's rule for the night was: a default if every sheet
is of an approved kind, the probes pass, the stills exist and the 960 is within about 2 ms.
The kind is the out maps', the probes pass and the stills exist. The 960 is within the
budget at dou1scn1's and rec2scn1's starts and over it at wou1scn1's start and wherever a
range fills the view. And the packages are not finished: `build_sheet_lods.py` waited over
an hour for its 12 GiB of commit headroom and the machine stood at 11.8 at best, so the
folders on the share are the UV pass's (`dou1-anew\uv-1`, `dou1-anew\uv-dou1-1`), without
sidecars. So the three fly by the lever, with flight build 30 as well:

```powershell
& '<worktrees>\Fly-Fleet.ps1' -Scene dou1scn1 -BuildId 1bb98913 -Levers @{ MERCS_WORLD_ASSETS='remade'; MERCS_WORLD_ASSETS_DIR='<imports-share>\remake\world\dou1-anew\uv-dou1-1\packages;<imports-share>\remake\world\dou1-anew\uv-1\packages' }
```

(`-Scene rec2scn1` and `-Scene wou1scn1` the same.) To make one a default: its name in
`world_assets::REMADE_SCENES` and the count in that file's test, the two folders (with
sidecars: the last steps of `<lane-scratch>\dou1-anew\scripts\chain.sh`) among the flight build's and the
launcher's roots, and the scene among the smoke's cases.

**Flown, and what followed (the evening of 2026-11-24).** The owner flew the three by the
lever with flight build 30: "dou1's mountain geometry is good but it's materials/textures
are not correct yet. Yes, rec2 and wou1's can be defaults in build 31. dou1 needs
correction still", and of dou1scn1: "still needs to have it's mountains updated to use the
updated 'ground on mountains' technique that we've established with our other mountain
remakes". So:

- **The sidecars are built**: `<imports-share>\remake\world\dou1-anew\lods-1\packages`
  (the thirteen, 52 files) and `dou1-anew\lods-dou1-1\packages` (dou1scn1's own Q, 16 files),
  each package generated and audited, every `model.glb` the UV pass's own, 13 of 13 on
  rec2scn1 and wou1scn1 again. The machine still had 11.3 GiB of commit headroom where
  `build_sheet_lods.py` asked 12, so the builder gained `--min-headroom-gib` (12 by default,
  as it was) and these small sheets ran with 8. These two folders are the roots; `uv-1` and
  `uv-dou1-1` are superseded.
- **dou1scn1's mountains had no ground on them because its floor has no alpha.** Its floor
  image is `GRASS00`, a record of mode 0: every texel's alpha reads zero and the image is
  drawn opaque. The sheets' cover asks for the floor image's mean colour, the mean counted
  only texels with alpha, there was none, and the cover was not made at all: no cover, none
  of the mountains' look. `debris::mean_colour_drawn` takes the mean over every texel of an
  image that carries no alpha, and the cover reads it. rec2scn1 from the same packages is
  the same to the pixel in 60 of 60 views before and after (their floors always had a
  mean). The debris' soil and the low cover's ground on bet1scn1 to bet5scn1 and dou1scn1
  still read the old mean, whose absence there is the look approved on bet1. Before over
  after: `dou1-anew\review\dou1-mended.jpg`.
- **The three are defaults** (`world_assets::REMADE_SCENES`, 31 scenes, with rog1scn1 out:
  ADR 0216's amendment): rec2scn1 and wou1scn1 on his word, dou1scn1 with them once mended.
- Still open on dou1scn1: its dropship flies through the mountains (the original's path, or
  not: being read).

## iva2 and iva4's ice: surveyed, not made anew (2026-11-24, `fleet/fixes-31`)

iva2scn1 and iva4scn1 place three sheets, each once and at the same place in both scenes,
each binding two images (`IVA1CLIF` the ice, `IVA1GROU` the snow). The census called them
snow ridges. Looked at, they are two other things, and neither is a mountain:

- **`TL1IVAIA` (266 by 401 m, 107 m high) and `TL1IVAIC` (270 by 442 m, 112 m) are fields
  of ice pillars**: a dozen and more separate prisms standing on the snow. Their footprint
  is 0.9 and 1.1 ha of a box of 11.6 and 13.0 ha, and 91% and 94% of their faces' area is
  vertical or looks down. The mountain kind grows one height over each point from a blurred
  footprint, and of these it grows nothing (the outline it draws in is empty). They want a
  kind of their own, a standing rock, which rog1scn1's spire `T_1SPIRA` wants too.
- **`TL1IVAMD` (1.8 by 1.2 km, 148 m high) is a table of ice**: flat ground over a cliff, a
  marker on its top in each scene. It is the mesa kind's landform (sig1scn1's), in ice. The
  synthesis refuses it as it stands for its two materials ("the synthesis writes one"): the
  top is the snow's image and the wall the ice's.

So making these anew is a standing-rock kind to write, a second material for a mesa, and
the mountains' look on ice, which the owner has not seen: his to choose before it is built.

**What exists and flies**: the rollout's carve of the three (terrain-3,
`world_detail/iva2.json`, the method and the fields iva1scn1, iva3scn1 and iva5scn1 fly by
default), on the share with its level-of-detail sidecars:
`<imports-share>\remake\world\terrain-3\lods-2026-11-15e\packages`. Run in
the client on 2026-11-24 (`efdcd818`'s build, High quality) on both scenes: the self-test ok
with 3 blocks remade (159,321 faces for 415); `sheet-stand` passes (5,267 points, the support
the drawn surface, 0.00 cm); `sheet-climb` passes (12 climbs, none short; up and down 58 m
over 160 m); Classic with the folder forced is the archive's world in 39 of 39 views. Two
things the probes say that the owner should weigh: of the pillars' upward surface a Mech's
feet meet 26% and 30% as ground where the original's gave 56% and 60%, and the table's 85%
for 81%. On the GTX 960 terrain-3 measured iva2scn1's start at 16.75 to 18.00 ms a frame
(+1.25, before the sidecars); iva4scn1 was not timed. The original over the carved, from
the same cameras: `<imports-share>\remake\world\iva2-anew\review\iva2-carved-review.jpg`
and `iva4-carved-review.jpg`. Not a default: neither scene has been flown so.

```powershell
& '<worktrees>\Fly-Fleet.ps1' -Scene iva2scn1 -BuildId 1bb98913 -Levers @{ MERCS_WORLD_ASSETS='remade'; MERCS_WORLD_ASSETS_DIR='<imports-share>\remake\world\terrain-3\lods-2026-11-15e\packages' }
```

### First shapes made anew (the evening of 2026-11-24)

**A first look for the owner, nothing a default.** He flew the carved set and said: "I would be
curious to see what the pillars may look like made anew as I'm not completely happy with their
current appearance yet", and of the carved columns: "an interesting look, we'll keep them as
they are for the moment but I'm not yet certain about them." The recipe is
`tools/remake/world_detail/iva2-anew.json`.

- **The table `TL1IVAMD` by the mesa kind**, as sig1scn1's mesas (`"material": "most"` answers
  its two images, as there): summit 147.9 m for the original's 147.5, footprint 0.98, 79,274
  triangles; its walls fluted from a wandering rim where the carve laid beds on the
  original's facets.
- **The pillars by a new kind, `terrain_synth/pillar.py`** (a group's `"kind": "pillar"`). The
  mesa kind cannot make them: it leaves out any part of a footprint under 400 square metres,
  and a pillar is all there is. Each part of the footprint is one pillar: its outline the
  original's with the corners rounded, drawn in by a wander (bays a metre or two deep) and by
  flutes; its wall all but sheer (88.6 degrees) in beds with a narrow bench between, each
  pillar's beds at their own heights; its top the original's own heights, blurred, with a
  broken crown, the summit the original's. Still one height over each point. `TL1IVAIA`:
  summit 107.0 m for 107.0, footprint 0.73, volume 0.62, 24,436 triangles; `TL1IVAIC`: 111.5
  for 111.5, 0.75, 0.62, 31,331. The kind's first defaults (a wall of 87 degrees with wider
  benches) made spires of 0.28 of the volume; these are the second trial's.
- **What these first shapes lose, to mend before they are more than a look**: the tops. Of the
  original's pillars about half the plan area is ground a Mech's feet hold (their slanted
  tops, reached by jump jets); of these 8%, the taper and the crown having eaten the top's
  flat. A top held level over its middle is the next trial.
- A second run wrote the same bytes for the three; the UV pass checked them;
  `world-sheet-check --outline new` passes 3 of 3 placements on iva2scn1 and on iva4scn1. No
  sidecars, no probes, no timing yet. On the share:
  `<imports-share>\remake\world\iva2-anew\trial-1\packages`. Stills, the
  original over the carved over these: `iva2-anew\review\iva2-pillars-trial2.jpg` and
  `iva2-table-trial.jpg`.

```powershell
& '<worktrees>\Fly-Fleet.ps1' -Scene iva2scn1 -BuildId 1bb98913 -Levers @{ MERCS_WORLD_ASSETS='remade'; MERCS_WORLD_ASSETS_DIR='<imports-share>\remake\world\iva2-anew\trial-1\packages' }
```

## rog1scn1's three spires made anew (2026-11-25, `fleet/fixes-32`)

**Built, checked and seen in the client; unflown; rog1scn1 a default again** (`world_assets::REMADE_SCENES`,
32 scenes; ADR 0216's amendment of 2026-11-25). The owner, of the original near Nav Beta
(checklist 30): "large geometric tree-like structures"; his choice of three directions
(checklist 31, question 3): "(a)", natural rock pinnacles from the pillar kind, the five
ledges rebuilt as rock shelves at their heights; and, shown two first shapes in clay, "the s5
spires (not s5 slim)": benches about the ledges' own size. The recipe is
`tools/remake/world_detail/rog1-anew.json`.

- **What the original is**: `T_1SPIRA`, 38 triangles: a leaning four-sided trunk 112 m high and
  some 20 m through, a spike for a crown, on a root flare 88 by 69 m that reaches 28 m up
  it; and five ledges `T_1LDGA` to `E`, upside-down pyramids 9 to 13 m across with level tops
  of 49 to 77 square metres, 40, 49, 69, 76 and 76 m up. Placed three times, in rog1scn1
  alone.
- **The pillar kind makes a blurred copy of it** (first trial): it shapes a footprint's rim, and
  the spire's rim is its flare's.
- **A new kind, `terrain_synth/spire.py`** (a group's `"kind": "spire"`): the original over 30 m
  is the **trunk**, shaped as a pillar is (its outline drawn in by a wander and by flutes, its
  wall 89 degrees in beds, its top the original's heights with a broken crown, the summit the
  original's 111.3 m); under 30 m it is the **skirt**, the flare blurred, roughened and brought
  down to the floor at the footprint's edge, so the trunk stands out of broken footing.
- **A shelf is a bench of the trunk** (the group's `"shelves"`): the ledge's own footprint,
  widened by `shelf_grow` and joined to the trunk's outline, level at exactly the ledge's
  height, with the trunk's kind of wall under it. One height over each point, so a shelf is a
  buttress that reaches down to the skirt, a shoulder of the pinnacle, not a bracket.
- **`T_1LDGB` hangs under `T_1LDGD`** in the original (94% of its plan, 40 m under 76): one
  surface cannot hold both. The lower is stepped out from the trunk's axis until it stands
  clear, 11.5 m, a step at the foot of the higher one's buttress.
- **Two shapes were put to him** (`shelf_grow` 3.5 and 1.0), each beside the original from three
  sides: `<imports-share>\remake\world\rog1-spire\review\rog1-spire-first-shapes-20261125.png`.
  With benches about the ledges' own size the level tops are 48 to 81 square metres (the
  original's 49 to 77) and the rock is a stepped tower 1.24 times the original's volume;
  with slim benches it is a pinnacle of the original's volume whose benches are 3 to 21
  square metres, mostly too small to stand on. **He chose the first.**
- **Each ledge's own sheet is a cap.** The archive places each ledge by itself, so each wants a
  package or its pyramid is still drawn. The cap is a slab of its bench's level top, drawn in
  a metre from the rim, 0.8 m thick, its upper face at exactly the ledge's own height and its
  edge bevelled down into the rock (`build.py`, the recipe's `cap`). The spire's sheet is whole
  under it: `RULE` 108 sets a spire down 27 cm and leaves its ledges, so a cut-out of the one
  surface would open by that much, and a slab with sides does not. 31 to 50 triangles a cap.
- **The footprint is drawn in 0.6 m** (`skirt_inset`): the mesher's outline runs half a cell past
  the footprint's outermost nodes, and the first build stood 0.21 m outside the original's.
- **The checks.** A second run writes the same bytes for the six packages; the UV pass checks
  them; the sidecars are built and audited. `world-sheet-check --outline new` passes the spire's
  3 placements (seated along all 238 m of its border), run on the spire alone with
  `--structure-rise 80`: the check counts the ledges as structures standing on the spire and
  refuses ground that rises under one, and here that ground is the bench, risen on purpose.
  **The check has no rule for a sheet that rests on another sheet** (a cap's border is 40 to
  76 m up, neither in the ground nor on another sheet's border), so the caps are checked
  against the spire they lie in (`<lane-scratch>\rog1-anew\scripts\caps_check.py`): each
  cap's top is its ledge's top to the centimetre, every border corner lies 0.7 to 0.8 m under
  the spire's meshed surface, and no corner of its upper face is under it; 5 of 5. Teaching
  `world-sheet-check` that rule is owed.
- **In the client** (rog1scn1, Enhanced, `MERCS_QUALITY=high`): 34 drawn blocks remade (the 16 of
  build 30 and these 18), every one of the six sheets collides remade at its 3 placements; the
  stand probe passes (over 3,935 points the support is the drawn surface; dropped on it, the
  player lands and stands); the climb probe passes (12 of 12 climbs, a walk up and down
  61.8 m); the self-test passes; set down over ledge E's bench on the third spire, the highest
  surface under the player is 68.95 m, the ledge's own height.
- Stills, the original over build 30's carved spires over these, the same cameras:
  `<imports-share>\remake\world\rog1-spire\review\rog1-spires-20261125.jpg`.
  The packages: `<imports-share>\remake\world\rog1-anew\lods-3\packages` (24
  files, SHA-256 in `lods-3-sha.txt`), built from this recipe and these tools as committed.
  The client's runs above were of `lods-2`: the same six `model.glb` byte for byte, built
  before the recipe's note was reworded (a manifest records its recipe's hash).
- **On the GTX 960** (`<lane-scratch>\fixes-32\scripts\batch32d.sh`, the client code of `f70cecc2`; the
  spires and their caps from `lods-2`, the scene's mountains the original's in both, so the difference is the
  spires'; two runs of 20 s a case, every one exit 0; the table `fixes-32\logs\r2-summary-spires.txt`), made
  anew less the original's, GPU busy: **+0.19 ms** at the scene's start, **+1.48 ms** stood 60 m from the third
  spire turning slowly (`world: fans` 1.34 to 2.67 ms; the whole frame's median 16.4 to 18.4 ms). Under the
  2 ms the terrain batches were budgeted.
- **Not checked**: an AI Mech jumping onto a bench; a flight.

## iva2 and iva4's ice a default (2026-11-27, `fleet/fixes-34`)

**iva2scn1 and iva4scn1 draw the ice made anew by default** (`world_assets::REMADE_SCENES`, 34 scenes),
on the owner's answer to checklist 33, question 2: "(a) make it the default." The shapes are the first
shapes above as he approved them, the pillars' tops left as they are (checklist 31, "Leave them").

- **The packages**: `<imports-share>\remake\world\iva2-anew\lods-1\packages` (`TL1IVAIA`,
  `TL1IVAIC`, `TL1IVAMD`; 12 files, SHA-256 in `lods-1-sha.txt`): `trial-1`'s `model.glb` byte for byte,
  with sidecars built and audited; `world-sheet-check --outline new` passes 3 of 3 placements on each
  scene. No other scene places these three blocks (W1's census of every scene and random area,
  `geometric-rollout.md`, *The rest: the census*; iva1scn1 places `TL1IVAMA` to `MC`, iva3scn1 and
  iva5scn1 `TL1IVAME` and `MF`), and no other root of the flight package holds them.
- **In the client** (`fleet/fixes-32`, both scenes): 3 drawn blocks remade, the three sheets collide
  remade; the stand probe passes (the table's marker stands on the drawn surface), the climb probe
  passes (12 of 12), the self-tests pass.
- **On the GTX 960**, GPU busy over the original's: at iva2scn1's start +1.41 ms (iva4scn1's +1.42),
  the carved ice +0.90; **stood by the pillars +3.75 ms**, the carved +1.38 (`fixes-32\logs\r2-summary-ice.txt`).
  The mountains' look with its slow noises baked (ADR 0219) takes 0.55 ms off by the pillars, so about
  **3.2 ms** as built now. The rest is the cover's look on the ice's sheets (its scales' samples, the
  beds' profile, the sheet field), texture work, not triangles: halving them saved 0.5 to 0.85 ms
  (`iva2-anew\cheaper-report.md`), and with the cover off the pillars lose the rock look he approved.
- Classic keeps the archive's ice: a Classic flight draws the original world.

## The mcc maps' dunes (2026-11-27, `fleet/fixes-34`)

**A first shape behind the lever, not a default.** The owner's next item after the ice: "Ground maps, mcc
first". The mcc maps' terrain sheets (W1's census, `geometric-rollout.md`, *The rest: the census*):

| Sheets | Scenes | What they are | Made here |
| --- | --- | --- | --- |
| `T_ASDUNA`, `B`, `C` | mcc1scn1 (30 placements), mcc5scn1 (34); random `dunes` | rock dunes, 275, 250, 301 m across, 33.9, 26.3, 44.6 m high (MCC1ROCK) | **dunes, by the dune kind** |
| `TL1MCCHA` | mcc2scn1 | a gentle rise, 23 m, every face under 35 degrees; the base and hangar and 8 markers on its top | no: to be carved (his "Carve them") |
| `TL1MCCHB` | mcc3scn1, mcc6scn1 | a butte, 47 m, walls of 60 to 90 degrees but a ramp of 20 to 28 to its top; 5 markers on it | no: to be carved |
| `TL1MCCRA`, `RB` | mcc2scn1 | boulders, 7 and 12 m high, 7 placements each | no |
| `TL1MCCIW`; `TL1MCRVA`, `RVB` | mcc2scn1; mcc3scn1, mcc6scn1 | thin sheer walls: a 6 km ribbon 239 m high; a 3 km ravine's two sides, 142 m | no: canyon walls, his order puts them last |
| `TL1MCPAD`, `TL1MCRMP` | mcc4scn1, mcc7scn1 | an untextured pad 62 m up and its ramp, `S_1MCPAB` on it | no: a structure |

Neither existing kind could make the two flat tops: the mountain kind draws a mountain back from every
structure on its sheet, as if it stood on the floor (mcc2's base stands on `TL1MCCHA`'s top, 23 m up),
and the mesa kind wants a top held up by walls all round (`TL1MCCHB`'s top and the floor are one region of
gentle ground, 37,731 of 51,518 square metres).

**The dunes by the mountain kind** (sur1's `standard` and `crags` styles) came out as small hills,
footprints 0.80 to 0.84, volumes 0.51 to 0.73. The owner, shown them in clay: "A dune kind". The
originals are not crescents to trace: A is a slab with a steep rim all round, B a rimmed bowl, C a ridge
with a hollow, their steep ground a ring of fringes at the foot. So **the dune kind**
(`tools/remake/terrain_synth/dune.py`, a recipe's or group's `"kind": "dune"`) fits a barchan in each
footprint: the footprint's ellipse by its second moments; the wind along its short axis, towards the side
the original's summit lies on; a crest across the wind, bowed upwind and running downwind into horns, as
high as the original's summit in the middle and nothing at the tips; the back convex from the upwind edge
to the crest, rippled across the wind (0.35 m, 13 m apart, a gentle stoss and a steep lee); the slip face
from the crest at 33 degrees, dry sand's rest, to the floor, the crest moved upwind until it ends 6 m
inside the footprint. The recipe is `tools/remake/world_detail/mcc-anew.json`.

- Summits 33.7, 26.1 and 44.0 m (the originals' 33.9, 26.2, 44.0), footprints 0.94 to 0.96, volumes 0.96
  to 1.16, 1,204 to 1,667 triangles a dune (the originals' 58); faces under 40 degrees 99.8% and over.
- Clay, the original, the two hill styles and the dune, from a Mech 12 m up and from above:
  `<imports-share>\remake\world\mcc-anew\review\mcc-dunes-clay-t2.jpg`. The owner: "Take
  it into the game".
- In the game (Enhanced, `MERCS_QUALITY=high`): every placement seated (`world-sheet-check --outline new`
  30 of 30 on mcc1scn1, 34 of 34 on mcc5scn1); the stand and climb probes and the self-test pass on both.
  The cover lays the desert's own rippled sand over a dune's gentle ground and its rock only where it
  steepens. Dune C's fences stand on bare floor where the original buried their feet up to 3.3 m (the
  dune is drawn back from a structure, as a mountain is). Stills beside the original from the same
  cameras: `mcc-anew\review\mcc1-dunes-rows-1.jpg`, `mcc5-dunes-rows-1.jpg`. The packages:
  `mcc-anew\lods-1\packages`.

**The flat tops carved** (the owner: "Carve them"): `tools/world_sheet_detail.py` with
`tools/remake/world_detail/mcc-flat.json`, iva2scn1's carve with its depths a third. `TL1MCCHA` 82 archive
triangles to 14,568, carved at most 5.2 m (mean 0.6); `TL1MCCHB` 67 to 6,084, at most 9.1 m (mean 1.8);
every border on the floor. The base's 18 structures on `TL1MCCHA` keep their ground exactly (3,973
samples) and `TL1MCCHB`'s five markers do not move; the stand and climb probes and the self-test pass on
mcc2scn1, mcc3scn1 and mcc6scn1. Stills: `mcc-anew\review\mcc{2,3,6}-flat-rows-1.jpg` (mcc2scn1 is a night
scene: `mcc2-flat-crop-x4.png` brightens the rise). The packages: `mcc-anew\flat-lods-t1\packages`.
**Set aside**: the owner, of these: "They look a bit lazy and too similar to the original geometry. They
need to be a bit more organic still." A carve refines the original's facets, so it keeps their silhouette.

**The flat tops made anew** (`tools/remake/world_detail/mcc-flat-anew.json`):

- **`TL1MCCHA`** by the mountain kind, style `small` (its sizes for a 23 m rise), with the group's new
  `hold` (structures on its top: their ground held at the original's, nothing drawn back from them; the
  default draws a mountain back from every structure as if it stood on the floor), `hold_above` 0.9 (the
  top, the original's ground over nine tenths of its height, held whole: a flat top a base stands on is
  no summit for the mass's blur to round) and `hold_wander` 10 m (the held edge wanders, so the original's
  polygon does not read). Summit 23.0 m, footprint 0.96, volume 0.92, 6,285 triangles; of the top 0.0%
  lowered. Tried first as a mesa with a ramp: its gentle flanks became a cliff round a moat. The owner:
  "TL1MCCHA is ok".
- **`TL1MCCHB`** by **the butte kind** (`tools/remake/terrain_synth/butte.py`), written for this butte by
  a Fable 5.2 agent on the owner's ask ("perhaps task a Fable 5.2 agent with the specific task of reworking
  just that one piece"), after a mesa with a ramp, scaled down, read "still quite crude" (one wall profile
  all round, the original's plan blurred, a slab of a ramp with two trenches, rain pits at the foot). The
  kind: the rim drawn back 4 m and coved up to 22 m more, stepped on joint blocks, clear of the markers and
  of where the ramp arrives; cliffs in beds of unequal thickness with sloping ledges that pinch out; talus
  rising from the outline to the cliff, cut by rain, its closed hollows filled; the ramp the original's
  heights with its facets blurred out, a wandering edge and talus sides. Its parameters are
  `butte.DEFAULTS`, which the recipe takes unchanged. Summit 47.4 m, footprint 0.92, volume 0.79 (the coves
  take top ground away from the markers), the five markers at their 47.21 m, a Mech walks the ramp from the
  floor to the top (its faces 34.7 degrees at most), 23,850 triangles. The owner, shown it in clay beside
  the one he had called crude: "It's exactly what I was looking for and it is accepted as it currently
  is." Clay: `mcc-anew\review\mcchb-butte-clay-final.jpg`, `mcchb-butte-clay-final-6views.jpg`.
- build.py's `hold` options and the butte kind change no other recipe: iva2's, sur1's and sig1's made-anew
  sheets build the same `model.glb` byte for byte (only `remake.json`'s record of the tools' hashes moves).

## The mcc maps' dunes and flat tops defaults (2026-11-27, `fleet/fixes-35`)

**mcc1scn1, mcc2scn1, mcc3scn1, mcc5scn1 and mcc6scn1 draw the shapes above by default**
(`world_assets::REMADE_SCENES`, 39 scenes), on the owner's answer to checklist 34, question 2 ("The mcc
dunes and flat tops as defaults ... Or keep them behind the lever?"): "Yes." He had flown mcc1scn1's
dunes, mcc3scn1's butte and mcc2scn1's rise by the lever in flight build 34.

- **The packages**: the dunes `<imports-share>\remake\world\mcc-anew\lods-1\packages`
  (`T_ASDUNA`, `B`, `C`; SHA-256 in `lods-1-sha.txt`), the flat tops `mcc-anew\flatanew-lods-1\packages`
  (`TL1MCCHA`, `TL1MCCHB`; `flatanew-lods-1-sha.txt`). The dunes are placed on mcc1scn1, mcc5scn1 and
  the random area `dunes` (not a listed scene), `TL1MCCHA` on mcc2scn1 alone, `TL1MCCHB` on mcc3scn1 and
  mcc6scn1 (W1's census); no other root of the flight package holds packages by these names.
- **What else stays the archive's on these maps**: mcc2scn1's boulders (`TL1MCCRA`, `RB`) and canyon
  wall (`TL1MCCIW`), mcc3scn1 and mcc6scn1's ravine walls (`TL1MCRVA`, `RVB`): the remade world draws
  the archive's where it finds no package. mcc4scn1 and mcc7scn1 (their pad a structure) are not in the
  list.
- **mcc2scn1 plays differently**: the rise's flanks lie a few metres lower than the original's, so what
  crosses them moves differently (the self-test's fingerprint changes; the base's 18 structures keep
  their ground within 0.074 m). An AI Mech on the rise has not been flown.
- Classic keeps the archive's ground; a net game keeps the archive's.

## The mcc maps' boulders (2026-11-27, `fleet/fixes-35`)

The owner, of checklist 34, question 3 (mcc2scn1's boulders and the canyon walls next): "The remaining
items on the mcc maps are exactly what I was about suggest. Yes, lets handle those next please."
mcc2scn1's `TL1MCCRA` (13 m across, 7.0 m high, 30 triangles) and `TL1MCCRB` (9 m across, 11.7 m high,
22 triangles) are faceted lumps, placed 7 times each on the floor; nothing stands on them and no marker
is over them.

Neither kind at hand makes a rock this small. The mountain kind, its sizes scaled down by five, melts
them to mounds 1.4 and 1.7 m high (its blurs and its foot are made for tens of metres). The pillar kind,
scaled down, keeps `RA`'s height but thins `RB` to 9.5 m and a third of its volume, and drapes both: a
blurred field reads as cloth over a form. A boulder of rock reads as rock by its planes. So **the boulder
kind** (`tools/remake/terrain_synth/boulder.py`, a group's `"kind": "boulder"`) builds one of planes:

- **flanks**: planes round the footprint, one every so many degrees, each leaving the floor at the
  footprint's furthest reach in its own direction and leaning in at its own dip;
- **shoulders**: a second ring, turned half a step, set back and standing on a step part way up, at a
  gentler dip: they cut the upper corners into bevels, so faces of different slope meet at edges (a
  first try without them, its flanks' dips too alike, read as a dome under smooth shading);
- **the crown**: planes through the original's summit, each falling gently away from it;
- the planes joined by a smooth minimum (an edge's radius 0.15 m), the summit brought back to the
  original's, a near-vertical plane along the outline keeping it inside the footprint;
- two joints (straight cracks that widen and deepen towards the top), a slab's scar (a step on one
  flank), flake scallops and a little roughness, rubble at the foot inside the footprint.

The recipe is `tools/remake/world_detail/mcc-boulders.json` (style `standard` for `RA`, `tall`, steeper,
for `RB`): summits 7.0 and 11.7 m (the originals'), footprints 0.99 and 0.98, volumes 1.07 and 1.01, 810
and 517 triangles. The kind and build.py's branch for it change no other recipe (the flat tops' build is
the same bytes). Clay, the original, the pillar kind's and the boulder kind's, from a Mech 12 m up on both
sides and from above: `<imports-share>\remake\world\mcc-anew\review\mcc2-boulders-clay-b3-ra.jpg`,
`-rb.jpg`. The owner: "Boulder kind, into the game".

- **Into the game**: the clay's outline, drawn in 0.2 m on a 0.25 m grid, left `RA`'s border 0.24 m
  outside its footprint between the nodes (`world-sheet-check --outline new` allows 0.05 m), so the recipe
  draws it in 0.5 m: each boulder about 0.6 m slimmer across than the clay, footprints 0.82 and 0.77,
  volumes 0.90 and 0.78, summits 7.0 and 11.7 m, 1,124 triangles for the two. A second run the same bytes;
  UVs, sidecars built and audited; `world-sheet-check --outline new` 14 of 14 placements on mcc2scn1. The
  packages: `<imports-share>\remake\world\mcc-anew\boulders-lods-2\packages` (SHA-256 in
  `boulders-lods-2-sha.txt`). The owner, of them in mcc2scn1 beside the original: "Accept them".

## The mcc maps' canyon walls (2026-11-27, `fleet/fixes-35`)

The walls are one-sided ribbons, a face and nothing behind it, so from a high camera their back shows as
a black slab: `TL1MCCIW` on mcc2scn1 (two foot chains of 5 and 3 km, 239 m high, a cave with a spawn in
it), `TL1MCRVA` and `TL1MCRVB` on mcc3scn1 and mcc6scn1 (an X of a ravine, 3.9 and 3.8 km, 142 m). A
survey by a Fable 5.2 agent (`<lane-scratch>\fixes-35\walls\SURVEY.md`, `REPORT.md`): each face leans
back 4 to 28 degrees over a band 10 to 119 m deep where the relief is flat; play is in front of every
wall and nothing is placed behind; the relief behind rises and falls -58 to +51 m at strength 20 and
differs between mcc3scn1 and mcc6scn1 behind the same wall.

The owner's choices: what stands behind a face, **"A tableland"**; how, **"B: tableland, back dives
under"** (a top about 350 m deep, its back a plain cliff going down under the relief: the rule the check
keeps for it is ADR 0049's amendment of 2026-11-27, `beyond`); IW's cave, **"A roofed cave"**; the tops,
**"No props on top"** (`"dressing": "bare"`, `world_assets::bare_of`); who makes them, **"A Fable 5.2
agent"**.

**The canyon kind** (`tools/remake/terrain_synth/canyon.py`, written by that agent; build.py's branch, a
wider grid, every marker kept per sheet; `package.py`'s `more` for a kind's own `remake.json` fields): a
sheer blocky cliff on the original's foot line with a low talus, coves hanging part of the way up,
benches where the band is wide, a weathered rim, a level top, a plain back cliff at 80 degrees, ends of
one plane each. The face is meshed along rays, one from each toe point (grid nodes joined in plan drew
an 85-degree face's beds as slivers), and its lower cliff keeps a line of its own a few metres behind
the foot, the coves acting only higher up (before that, the wall stood 12 m behind the original's at a
Mech's eye). The recipe is `tools/remake/world_detail/mcc-walls.json`.

- **`TL1MCRVB`**: 27,891 triangles (13,401 of the face within 450 m of a marker or spawn, 297 of the
  back); top 141.66 m (the original's); the tableland 365 m behind the original's top line; the back's
  foot 175 m under the floor plane, 26 m under the lowest ground the check's cap gives. The face a median
  3.7 m behind the original's at a Mech's eye near the play (10th to 90th percentile 1.3 to 7.2 m, worst
  19.7 m), the rim a median 12 m behind the original's top line; nothing forward of the foot line; the
  19 markers and spawns unmoved. A second build the same bytes; the earlier made-anew recipes the same
  bytes with the changed tools. `world-sheet-check --outline new` at its default limits, exit 0 on
  mcc3scn1 and mcc6scn1: 3,907.8 m of border seated (bury 0.000 to 0.491 m), 4,197.8 m dived, 0.000 m
  outside the footprints. Clay (from the floor, the butte's top and above):
  `X:\...\mcc-anew\review\walls-rvb-floor.jpg`, `walls-rvb-above.jpg`. The owner: "Accept".
- **`TL1MCRVA`**: 29,549 triangles (14,444 of the face within 450 m of a marker or spawn, 294 of the
  back); top 141.66 m; the face a median 5.5 m behind the original's at a Mech's eye near the play (10th
  to 90th percentile 1.1 to 13.1 m, worst 22.4 m); the 19 markers and spawns unmoved. Its north end's own
  edge leans in over the wall and the band narrows to nothing at the tip, so the kind cuts that end square
  27 m in along the foot line (the wall is that much shorter at its north tip) and `beyond` follows the
  leaning edge; behind one corner the face's rays crossed, so its group eases their bearings
  (`"mesh": {"ray_uncross": true, "profile_tolerance": 0.75}`; both off for RVB, which builds the same
  bytes). `world-sheet-check --outline new` exit 0 on mcc3scn1 and mcc6scn1: 3,999.3 m seated (bury 0 to
  0.489 m), 4,236.2 m dived, 0.000 m outside the footprints. A second build the same bytes. Clay:
  `walls-rva-floor.jpg`, `walls-rva-above.jpg` (a few small dark fans on the top at the north end's back
  corner, a shading artefact).
- **The ravine walls in the game** (Enhanced, `MERCS_QUALITY=high`, mcc3scn1 and mcc6scn1): both collide
  remade, the stand and climb probes and the self-test pass; from high behind them the black slab is
  gone, the tableland under the desert's sand cover. Stills beside the original from the same cameras:
  `mcc{3,6}-walls-rows-rvb.jpg`, `-rva.jpg`. The owner: "Everything else is great". On the GTX 960, stood in
  the ravine 80 m before RVB turning slowly: +1.60 ms of GPU for the two walls, +1.88 ms over the archive's
  world with the butte; the self-test's fingerprint unchanged.
- **`TL1MCCIW`** (mcc2scn1): its foot in two lines joined over the cave's mouth (`join_foot`), its rays wider
  (6.5 m near the play, 14 m far: 239 m of face over 8 km) and ending the first time they are well on the
  top (`ray_end`). Top 239.32 m, the original's; 39,776 triangles. **The cave** (`cave`): chambers cut
  by Blender's exact boolean (`bore_blender.py`), the spawn under the highest. The first was a bore's portal,
  a round arch in a flat cutting; the owner: "the cave hole reads like it was carved out by human
  engineering rather than it being a natural geological formation". A second, chambers as boxes, still
  read built (a smooth slab of cliff over the mouth, a box seen from inside). As built: the rock it opens in
  is a **buttress of the cliff** (`CAVE['buttress']`: its face from the held hall's top edge, each 8 m strip
  set back its own way, its sides and top stepping on 9 m joint blocks, every step eased over 1.5 m), not a
  slab; the mouth's chambers share **one jagged arch** off the axis (`CAVE['arch']`: 12.6 m at the sides,
  19.8 m at its crown 2.5 m off the axis, broken by up to 1.4 m), their outlines wavering (28 corners,
  0.7 m), a shallow alcove across the mouth whose lintel meets the cliff behind the original's own; fallen
  blocks at the mouth and along the walls; the mouth's walls stand all but upright (0.03 to 0.04 a metre):
  leaning more, the cliff's own ground stands within the support's 10 m over the mouth's floor. A corner
  the cut leaves on a triangle exactly upright moves 1 cm (in every triangle using it, never on the patch's
  open edges), or the client folds it (`world_assets::wall_tops`). Checked: `world-sheet-check` exit 0 on
  mcc2scn1 (0.000 m outside the footprints); the roof 21.37 m over the spawn (the original's 18.85 m), the
  mouth open from it on the original's bearings and 90 degrees; rock over the hall 15.95 m at least; the
  lowest face looking up over the floor 19.94 m by the mouth and 31.07 m inside (a point under less than 4 m
  of rock is a leaning wall's foot, not floor, and is not counted); no corner the client would fold; a
  second build the same bytes; RVB and RVA unchanged. Clay: `walls-iw-cave-2.jpg` (the cave he saw, and
  this). The owner: "Accept".

## dow2scn1's berm (2026-11-28, `fleet/fixes-35`, the fixes-36 session)

**dow2scn1 draws its berm made anew by default** (`world_assets::REMADE_SCENES`, 40 scenes). The owner
asked for other world work to bundle into the night's archive run and chose dow2's berm, "stills for you";
of the stills, "Accept look, fix check" (a default once the ground under its wreck passed the sheet check,
which it then did). He had not flown it.

- **What it is**: `T_1FRRWA`, a berm 505 m long and 22.3 m high near the scene's middle, the dropship
  wreck `V_1DROPX` and its form `VA1DROPX` lying on its flank (the original's ground under them 0 to 14 m);
  no marker or spawn on it. The junk slab `T_1JUNKA` (0.5 m) stays the archive's.
- **The recipe** `tools/remake/world_detail/dow2-anew.json`: the mountain kind with mcc2scn1's rise's
  `small` settings, `summit` 1.4, `outline_inset` 1 and `foot` 6 for a narrow crest: summit 21.2 m (the
  original's 22.2), footprint 0.93 of the original's, walked to 21 m up (22); 17,529 triangles for the
  original's 66. The look: a natural rocky ridge, its crest in humps, the floor's ground on its gentle
  flanks and rock on its steep parts, where the original is a straight gravel wedge.
- **The wreck's ground**, held at the original's (`hold`). It failed the check at first: the ground under
  the wreck rose 0.146 m over the original's (allowed 0.01 m). The sheet's mesh tolerance (0.2 m) cut
  across the original's creases on the slope the wreck lies on; mcc2scn1's base had passed because it
  stands on a flat top. Two additions to the synthesis, used only by a group whose mesh names
  `hold_tolerance`:
  - the ground the group holds whole is meshed to `hold_tolerance` (0.005 m), its nodes
    `hold_separation` (0.5 m) apart (`mesh.triangulate`'s `fine`);
  - points on the original's own triangle edges, with the original's heights, go into that mesh
    (`extra`). Grid nodes alone could not do it: the 0.5 m grid's nodes matched the original to 5 mm,
    but a crease running between them left the facet across it up to 3 cm proud.
  The check then passes: the ground under the wreck rises 0.008 m at most. It still drops up to 0.87 m
  at the berm's foot, which the check allows: there the new outline runs inside the original's.
  Every recipe without the key builds the same bytes as before (mcc2scn1's rise, a `hold` group, the
  butte and a dune compared with the tool at the commit before; `remake.json` differs only in the
  tool's own scripts' hashes). The tool's tests: 19 pass, one of them the held crease.
- **Checked**: a second build the same bytes; the UV pass and the sidecars; `world-sheet-check --outline
  new --markers` on dow2scn1, exit 0. In the client (`a9646ecf`'s release build, High): `sheet-stand`
  passes (107 points, the support the drawn surface, 0.00 cm), `sheet-climb` passes (84% of the berm's
  upward surface is ground a Mech's feet meet, the original's 64%; the greatest climb walked), the
  self-test ok. Stills, the original beside the new from the same cameras:
  `<imports-share>\remake\world\dow2-anew\review\dow2-rows-3.jpg`.
- **The GTX 960**, stood 110 m off the berm's middle and turning: GPU busy 19.11 ms with the archive's
  world, 19.45 with the berm made anew (+0.34: the shadow map +0.15); the simulation step unchanged; the
  frame's 95th percentile about 61 ms in both (the scene's fires and smoke, 5.5 ms of plumes).
- **The package**: `<imports-share>\remake\world\dow2-anew\lods-3\packages` (SHA-256 in
  `lods-3-sha.txt`); no other root holds `T_1FRRWA`. Classic keeps the archive's ground; a net game keeps
  the archive's.

## wol1 to wol5's low hills (2026-11-29, `fleet/fixes-35`, the world-remake session)

**wol1scn1 to wol5scn1 draw their low hills made anew by default** (`world_assets::REMADE_SCENES`, 45
scenes), on the owner's word of 2026-11-29, shown the stills and the GTX 960's numbers below before he had
flown them: "Use the lighter mesh (if it looks about the same it's still the better choice), and make wol1
to wol5 defaults." **It changes play on wol1, wol3 and wol5**: a Mech now walks onto the slabs' tops.

The owner's "wol's low hills are next on the list". The 24
sheets are four different things, and he answered each from stills before anything was built
(`<imports-share>\remake\world\world-remake\review\wol-q2\`):

| Sheets | Scenes | What they are | His answer | Made as |
| --- | --- | --- | --- | --- |
| `TLAWOLMA`-`MD` | wol1, wol3, wol5 | slabs 259 to 304 m across: 96% a level top at 19.01 m, the rest a wall of 85 degrees all round, no way up; markers and spawns on three in wol1scn1 (the Clan groups' hills), on `MA` in wol3 and wol5; trees on `MA`, `MD` (and `MB` in wol5) | "a rock table with one made ramp, so a Mech can walk up and down" | the butte kind, style `table`, each with a made ramp |
| `TL1WOLME`-`ML` | wol1, wol3, wol5 | knolls 27 to 93 m across, 7.33 m, faces of 20 to 51 degrees, 8 triangles each | made anew "at full height" | the mountain kind, style `knoll` |
| `TLAWOLMM`-`MP` | wol2, wol4 | four hills of three steps to 31.0 m round the player's start, 37 to 58% of their faces over 40 degrees; nothing on them | "rounded hills with humped crests", the level tops gone | the mountain kind, style `hill` |
| `TL1WOLMQ`-`MX` | wol2, wol4 | swells 190 to 540 m across, 7.33 m, no face over 17 degrees; a spawn on `MU` | gentle rises under the ground's own cover | the mountain kind, style `swell` |

Before, a swell drew as a flat green polygon with a hard edge over the sand (the sheet's own tile, no cover,
no plants) and a knoll as a faceted tent. The trees the archive stands 1.76 m (wol1) and 11.76 m (wol3, wol5)
over the slabs' tops are no matter here: the game's own repair already sets them down
(`world repairs: ... settled on the ground`); `world-sheet-check`'s `lowest_m` reads the archive's placement.

**A way up made for a sheet that has none** (`tools/remake/terrain_synth/ramp.py`, a group's `"ramp"`). The
butte kind lays its ramp on the original's own gentle ground joined to the floor, and the slabs have none.
So a draw is cut into the original's heights before the kind reads them: from the outline along a bearing
into the slab, its floor rising at 15 degrees from the floor to the top over 74 m, 34 m wide at its head and
half as wide again at its mouth, its line bowed 9 m, its sides 72 degrees. It lies wholly inside the
footprint and turns its bearing 5 degrees at a time until it is 16 m clear of every marker, spawn and
structure. The kind then finds its ramp there and stands its cliffs and talus round it. Each ramp's mouth
faces wol1scn1's player start (`MA`'s turned 30 degrees aside by its markers). A group without `ramp`
builds the same bytes as before (mcc's flat tops and dow2's berm compared with the tool at the commit
before). Two traps on the way:

- the butte kind reads gentle ground on faces smoothed by 5 m (`class_sigma`), and the slabs' wall is 1.7 m
  wide in plan: the whole outline read as gentle ground joined to the floor, a "ramp" all round at 82
  degrees. The style sets `class_sigma` 0.8.
- the mountain kind with `small`'s sizes made a swell a slab with rounded edges (the original's polygon and
  level top kept). The style `swell` rounds the outline in 20 m, blurs the mass by 25 m and lets the foot
  rise over 45 m.

**The recipe** `tools/remake/world_detail/wol-anew.json`. Two takes were shown him in the game from fixed
cameras beside build 35 (`review\wol-t2\`): "Slabs 1, knolls 1, hills 2, swells 1."

- **The tables** (`table`: mcc3scn1's butte with what is measured up the cliff made smaller: beds of 3.5,
  2.2, 4.0, 1.8 and 3.0 m, ledges 2.2 m, talus to 0.42 of the height; the plan's coves and joint blocks the
  butte's own): summits 19.2 m, footprints 0.93 to 0.94, volumes 0.79 to 0.82; the level top about four
  fifths of the original's (`MA` 31,480 of 39,473 square metres: the coves and the draw take the rest);
  every marker and spawn at its 19.01 m, the ground under the trees within 0.002 m; a Mech walks from the
  floor to the top (the original: nowhere). 9,102 to 10,889 triangles each, 39,677 for the four.
- **The knolls** (`knoll`: `small`'s sizes about a third, the summit factor 1.12): 7.0 to 7.7 m, footprints
  0.87 to 0.93, volumes 0.59 to 0.75, no face over 41 degrees; 9,578 triangles for the eight.
- **The hills** (`hill`: `small` with ridges 0.55 of the height at 80 m, swells 0.3, strata 0.25): 30.3 to
  31.2 m, footprints 0.90 to 0.93, volumes 0.66 to 0.77, walked to their summits; 12,464 triangles for the
  four.
- **The swells**: 7.6 m, footprints 0.92 to 0.96, volumes 0.61 to 0.82, no face over 25 degrees; wol2scn1's
  spawn on `MU` stands 0.95 m lower, on 6.1 degrees (wol4scn1's 0.33 m lower); 12,183 triangles for the
  eight.
- **The mesh** is the lighter of two timed on the GTX 960 (below): the tables to 0.4 m of their field and
  6,000 points each, the swells to 0.25 m and 1,200; the knolls and hills as first built. 73,902 triangles
  for the 24 in place of the archive's 512.

**Checked** (packages `<imports-share>\remake\world\world-remake\wol-anew\lods-5\packages`,
SHA-256 in `lods-5-sha.txt`; no other root holds a package by these names. The shapes are the takes he
picked from: the recipe at `e902f244` built their very bytes, 24 of 24 `model.glb`, and the recipe as it
stands builds the bytes of the lighter mesh timed on the 960): a second build the same bytes; the UV pass
and the sidecars; `world-sheet-check --outline new --markers` exit 0 on wol1scn1 to wol5scn1 (12 of 12
placements each). In build 35's client with the packages leading the roots: `sheet-stand` passes on
wol1scn1 and wol2scn1 (793 and 1,992 points, the support the drawn surface). `sheet-climb` passes on both:
on wol1scn1 up and down 21.0 m between the relief and a slab's top by its ramp (steepest 4 m step 24.6
degrees), on wol2scn1 29.8 m (33.7 degrees), never off the ground, no wall, no hard landing. With the first
mesh the walker on the ramp of a slab the Clan holds was shot dead 37 m short of the route's end, so a
probe's walk now keeps the player whole (`046f51ed`): a Mech that walks onto a held slab is under the fire
of the group on it, which is the play his answer chose. A self-test of a game played with no world lever
draws them by default on wol1scn1 and wol2scn1.

**Not shown**: an AI Mech on a ramp or a hill. `sheet-ai` found an aircraft on wol1scn1 (no running enemy
Mech before the Clan groups wake), and on wol2scn1 its Mech stood 128 m off the hill for the minute and
never came onto it (its feet on its support throughout). The AI takes a face past 40 degrees for an obstacle
and has no way of seeking a ramp; what the Clan groups do at a slab's edge is to be flown.

**The GTX 960** (build 35's flight client, the grassland as the launcher flies it, two runs of 20 s each
way, turning slowly), the mesh as it stands: stood 70 m before `MA`'s ramp on wol1scn1, GPU busy 16.24 ms
with the archive's hills and 18.10 made anew (+1.87), the frame's median 25.40 and 28.70 ms (+3.30), the CPU
frame +1.10; at the player's start between the four hills on wol2scn1, GPU busy 12.05 and 13.15 (+1.10),
the frame 19.55 and 21.20 (+1.65), the CPU frame +0.01. `world: fans` +0.37 and +0.70, the shadow map +0.20
and +0.19. **The cost is not the triangle count**: the first mesh (113,604 triangles, the tables to 0.22 m
and the swells to 0.12 m, the same from every camera) cost +1.78 ms of GPU and +3.45 on the frame on
wol1scn1, +1.20 and +1.80 on wol2scn1. The owner took the lighter all the same. wol1scn1 is slow on the 960
before any of this (`<lane-notes>\wol1-<test-pc>-performance.md`, his to look into in
a session of its own).

Stills from the same cameras, build 35 beside the first mesh and the lighter: `review\wol-m1\` (the first
mesh alone: `review\wol-f1\`). Classic keeps the archive's ground; a net game keeps the archive's.

**Owed on his word**: the full archive suites (a default changed), and for his flights the launcher's
`$anewGround` and roots and the next flight build's roots, which must add `wol-anew\lods-5\packages`.

## lut1, lut2 and lut5's craters (2026-11-29, `fleet/fixes-35`, the world-remake session)

**Made anew behind the lever, not a default.** The brief's next group after wol. Ten sheets (texture
`LUT1GRO1`), in lut1scn1, lut2scn1 and lut5scn1 only (lut5 draws lut2's area resources: the same sheets at
the same places):

| Sheets | Where | What they are | His answer | Made as |
| --- | --- | --- | --- | --- |
| `TLALUTCH` | five on lut1, one each on lut2 and lut5 | an octagonal ring 207 by 174 m, rim 15.7 m, a gentle apron (12 degrees), an inner wall of 31 degrees (35 at most) running down to a point 4.04 m **under the floor**; on lut1 the player's start and three enemy groups stand in four of the five bowls, on lut2 a marker 4.79 m up the wall | "a natural crater", of two takes "Take 1"; the pit "Fill" | the crater kind, `standard` |
| `TLALUTCA`-`CG` | once each a scene | stone kerbs 21 to 42 m across, 0.8 to 2 m high, round flat sand; a ruin (`S_BLUTBA`, `BB`, `BC`, `BE`) a quarter to a third over the rim of `CA`, `CB` and `CD` | small natural craters, "Yes" | the crater kind, `small` |
| `TL1CRNCH` | lut2, lut5 | a skid scar: two straight ridges 2.2 m high in a hairpin 46 by 102 m, the aircraft's body at its point | natural low berms, "Yes", then "Bolder" | the mountain kind, `scar` |
| `S_1DBODY` | lut2, lut5 | the crashed aircraft's body, a structure in sheet form | kept | the archive's |

**The pit is not drawn, so it is filled.** I first offered him "keep it under the floor" and he took it; the
stills then showed what the bowl's "flat sand octagon" is: the floor itself, drawn across the bowl at floor
level (the relief ground, and the flat plane with `MERCS_RELIEF_GROUND=off` alike). The pit under it is the
simulation's alone, and a Mech standing in it is drawn sunk to its shins, in the archive's ring as in one made
anew with the pit kept (`review\lut-t2\lut-t2-e-pit.jpg`). Told so, he chose "Fill": the bowl's point lies on
the floor. The spawns and markers in lut1's bowls stand 2.8 to 3.95 m higher for it (the player's start at
1.87 m on 23.7 degrees for -0.93 on 29.6; the three groups' at 0.05 to 1.16 m for -3.9 to -1.8), still inside
a rim of 16 m. A pit kept is built too (the tool and the check below take it) and not used.

**What the tool and the check needed** (`993ec015`, `19d4dda5`):

- The builder took a group for a crater only by the out maps' names, a rim and its bowl in two sheets. A
  group's `"kind": "crater"` now makes one of a ring of one sheet, its middle the middle of its high ground.
- `crater.py`'s `pit`: a bowl that runs to a point goes under the floor as deep as the original's lowest
  ground and no deeper; `world-sheet-check --outline new` lets a remade corner lie as deep as the original's
  own deepest corner there (it failed the original ring itself as "sunk").
- A group's `under`: where a structure stands over the group, the new ground is the original's less 6 cm or
  lower, never over it (a structure is not buried deeper than it was). Holding the original's facets under a
  ruin (`hold` with `hold_tolerance`) took 5,000 to 6,000 triangles of a ring 25 m across; `under` takes 550
  to 900.
- `mountain.py`'s `foot_least`: the kind tapers everything within 8 m of an outline, which flattened a ridge
  2 m high (0.29 of its volume). The scar's style sets 0.8.
- `sheet-climb` climbs to a route's highest point: its routes walked over a ring's rim and on down the bowl,
  rose nothing, and no climb was found.
- The scar on his hint ("previously remade berms from a similar dropship crash site ... might be reusable
  here if simply rescaled"): dow2scn1's berm is the mountain kind's `small` with its own summit, inset and
  foot. Its mesh cannot be dropped in (a sheet made anew stays inside its own footprint, and the scar is a
  hairpin), so the scar is that kind with those settings scaled to a ridge 2 m high.
- The identity packages' check does not see `S_1DBODY` over the scar (the scar's export has no open border),
  so the synthesis did not know of it and the first scars raised the ground under it 1.7 cm. Its footprint
  samples come from a take's own check; the ridges run up under it by `under`.

**The recipe** `tools/remake/world_detail/lut-anew.json`:

- **The big ring**: crest 16.5 m (the original's mean 15.7), 170 m across (182), a round rim wandering in
  height, no face over 34.8 degrees (out1's `standard` screes to 34 and its mesh reached 39; here the scree
  is 31 and the wall 2.4 crest heights wide, for the Mechs that walk out of the bowls). 2,857 triangles (out1's
  craters are seen from outside at 850 points each; a Mech stands in these: 4,000 points at 0.12 m).
- **The small rings**: crests 0.8 to 2.1 m (the originals' 0.8 to 1.9), 18 to 36 m across (21 to 40); 476 to
  904 triangles each, 4,745 for the seven. The ground under the ruins drops up to 1.08 m and never rises.
- **The scar**: 3.4 m (the original 2.2), 0.88 of its volume, 4,782 triangles; the ground under the body
  drops up to 0.15 m and never rises. Of the two bolder scars built (2.6 m, `lut-anew\lods-7`'s, and this
  one; `review\lut-f1\lut-f1-c-scar.jpg`) the owner's pick of 2026-12-06: **"The scar at 3.4m"**. It still
  takes the floor's sand and reads fainter than the archive's ridges.
- 12,384 triangles for the nine in place of the archive's 568.

**The packages since his pick** are `<imports-share>\remake\world\world-remake\lut-anew\lods-6b\packages`
(36 files, SHA-256 in `lods-6b-sha.txt`, checked against the share on 2026-12-06): the eight rings are
`lods-7`'s `model.glb` byte for byte, the scar the 3.4 m one. The repository's recipe builds its nine
`model.glb` (the world-remake-2 session, `lut_scar_port.sh`); `world-sheet-check --outline new --markers` on
it exit 0 on lut1scn1 (12 of 12), lut2scn1 and lut5scn1 (9 of 9), run by the session that built it. **Not run
on the 3.4 m scar**: the probes and the GTX 960 below, which were run on `lods-7` (the scar 2.6 m).

**Checked** (packages `<imports-share>\remake\world\world-remake\lut-anew\lods-7\packages`,
SHA-256 in `lods-7-sha.txt`; the repository's recipe then built the bytes of that take, 9 of 9 `model.glb`): a
second build the same bytes; the UV pass and the sidecars; `world-sheet-check --outline new --markers` exit 0
on lut1scn1 (12 of 12 placements), lut2scn1 and lut5scn1 (9 of 9). In the client with the packages leading
the roots: `sheet-stand` passes on lut1scn1 and lut2scn1; `sheet-climb` passes on both (up and down 16.2 to
16.4 m over a rim, steepest 4 m step 33.0 degrees, never off the ground, no wall, no hard landing). The out
maps' craters, mcc's flat tops and wol's four kinds build the same bytes with the changed tool.

**The GTX 960** (build 35's flight client, two runs of 20 s each way, turning slowly): at the player's start
in a bowl on lut1scn1, GPU busy 12.77 ms with the archive's rings and 12.33 made anew (-0.44), the frame's
median 20.90 and 22.00 ms (+1.10), the CPU frame +0.13; at the start 190 m north of the ring on lut2scn1, GPU
busy 11.14 and 11.52 (+0.38), the frame 16.90 and 17.75 (+0.85), the CPU frame +0.09.

**Not a default, and what a default would change**: lut1scn1, lut2scn1 and lut5scn1 are not remade scenes at
all today. With the launcher's present roots the remade world draws nothing else there ("0 placements
matched"), so they would change by these sheets alone. Not shown: an AI Mech walking out of a bowl.

Stills, build 35 beside the sheets made anew, from the same cameras: `review\lut-f1\`. Classic keeps the
archive's ground; a net game keeps the archive's.

## sig2scn1's canyon (2026-12-06, `fleet/world-remake-2`, the world remake uplift's first session)

The first group of the uplift (design plan): the nine sheets sig2scn1,
sig3scn1 and sig4scn1 place the same way, drawn until now as the October carve (1,380,800 triangles) on
sig2scn1 and as the archive's on the other two. **Built and checked; the default on the owner's word of
2026-12-06** ("your new canyon is excellent and it shall be the new default"): sig3scn1 and sig4scn1 are
in `world_assets::REMADE_SCENES` since the uplift's night (47 scenes; ADR 0216's amendment of that day).
**The packages are not in any flight's roots yet**: until the launcher's and a flight build's roots hold
them ahead of the carve's, sig2scn1 draws the carve and the other two would draw it too. Those roots and
the archive suites wait for him.

**What the sheets are** (the survey: `<lane-notes>\world-remake-2-survey-sig.md`):

- The canyon is a **closed basin**. The four outer sheets `TL1SIGCH`, `CF`, `CA` and `CG` join end to end
  into one ring, 42.3 km of foot line facing inward; their "stepped ends" are the six seams between them.
- `TL1SIGCB`, `CC`, `CD` and `CE` are **free-standing mesas**: closed rings 3.1 to 13.7 km round with
  nothing over their tops, so from above each was a hollow with the floor's relief inside.
- Every top is 188.33 m; the rims stand a median 54 to 118 m behind the feet (58 to 74 degrees), far
  more than the mcc walls lean.
- `TL1WHAMO` is a **crash furrow**: a V of two ridges 40 to 60 m wide and about 700 m long meeting at a
  26 m apex, with the wreck `V_BCRSHD` in its crook. sig3scn1's player starts inside its east ridge.

**The owner's answers** (2026-12-06): the mesas' tops, "Yes close each over it's top as level rock, as the
trials have done"; a tableland behind the outer ring, its plain back diving under the relief as on mcc,
"Yes"; which looks, "Happy to follow your choice on this"; a way up to a top, "By jump only"; the furrow
or a natural ridge, "Furrow".

**The kind is sig1scn1's mesa kind** (the same rock, `SIG1CLIF`, accepted there), not the canyon kind:
it built the small mesa in 40 s where a mcc ravine wall takes 200, and it gives both sides of every
corridor one look. Three things in `build.py` let it read these sheets:

- **`lid`** (a group's): a ring of wall is read as closed, its inside level ground at the ring's own top
  (`lid_of`), and the package names that plan as `beyond` (`lid_manifest`). The four mesas.
- **`tableland`** (a group's): a ring of walls round a basin is read with level ground behind it at the
  walls' top (`tableland_of`), handed to the mesa kind as a plateau by name (`mesa.synthesise`'s
  `plateau`: one gentle patch of the walls that ran from the floor to the rim joined 6,000 ha of it to
  the floor). `dive` then ends it 365 m back in a plain cliff of 80 degrees whose foot lies 175 m under
  the floor (mcc's figures), and the plain mesh takes its border's depth from the field
  (`mesh.triangulate`'s `border_field`). The four ring sheets are one group by the recipe's `join` (the
  `CA`-`CG` seams' borders are a centimetre apart) and are cut by the nearest footprint; their seams
  join within 0.0000 m.
- **A border dives wherever it is off the walls' own footprint.** For 126 m on the east side of the
  north arm's tip the archive's wall is a sheet with no width in plan, so the kind's footprint ends
  behind it, on ground the relief moves (0.2 m there in sig3scn1). A border point is seated only on the
  walls' footprint; off it the border lies `foot_depth` (24 m) under the floor, and the package names
  every such point (`region_manifest`: the plan in strips, since the check reads `beyond` as a union).
- The furrow is the mountain kind `small` with dow2scn1's berm's settings (another crash site's berm,
  accepted there), its `summit` 1.08 for the original's 26 m. The wreck lies against faces of 85
  degrees, where a `hold` to a centimetre cannot be meshed (the first trial rose 9.9 m under it): the
  group uses `under` with a **`reach`** (the original's ground read as the lowest within 1.5 m), so the
  new ground is never over the original's.

**The recipe** `tools/remake/world_detail/sig2-anew.json`; the styles mixed as on sig1 (`CD` fine, `CE`
bold, the rest standard); every top bare (`"dressing": "bare"`); each mesh's budget in proportion to its
foot line; the ring on a 2 m grid (its box is 10 by 9.7 km: 24 M nodes).

| Sheet | Style | Triangles | Volume | Walked to from the floor |
| --- | --- | ---: | ---: | ---: |
| `TL1SIGCA`, `CF`, `CG`, `CH` (the ring) | standard | 77,158 + 115,474 + 45,614 + 78,442 = 316,688 | 0.96 | 1.4 m |
| `TL1SIGCB` | standard | 104,046 | 0.91 | 33.5 m |
| `TL1SIGCC` | standard | 23,559 | 0.92 | 24.8 m |
| `TL1SIGCD` | fine | 52,982 | 0.93 | 27.1 m |
| `TL1SIGCE` | bold | 62,808 | 0.87 | 28.4 m |
| `TL1WHAMO` | small | 13,162 | 0.79 | 26.8 m (its summit; the original 26.0) |

573,245 triangles for the nine. As on sig1, the budget ends the meshing before the tolerance does (the
worst node 15 to 25 m off its field).

**What moved** (each for the owner to know):

- sig3scn1 and sig4scn1's marker and spawn on `CB`'s foot (6.34 m up a 68 degree face in the archive)
  stand on the floor before the new foot, 6.34 m lower. The carve had them 2.0 m lower.
- sig3scn1's player start on the furrow stands 8.85 m lower, on 21 degrees (the archive's 50; the
  carve's 73).
- The ground under the wreck never rises and lies up to 21.8 m under the original's (the carve cut it
  19.7 m down).
- sig2scn1's marker 15 (unnamed, radius 10 m, group 1's) lies under `CB`'s top. No walker reached it
  before (the ring's faces stop one from outside); what group 1 does with it was not found out.

**Built and checked.** On the owner's PC the Android build PC (Python 3.10 with this PC's package versions; the
ring wants 24 M nodes of memory), each group twice the same bytes, and `TL1SIGCC` and `TL1WHAMO` this
PC's builds byte for byte. Here: the UV pass, the sidecars, `world-sheet-check --outline new --markers`
exit 0 on sig2scn1, sig3scn1 and sig4scn1 (9 of 9 placements). Packages
`<imports-share>\remake\world\world-remake-2\sig2-anew\lods-2\packages` (36 files, SHA-256 in
`lods-2-sha.txt`). mcc's two ravine walls, lut's nine packages and the trial mesa build the same bytes
with the changed tools; 27 tests.

**In the client** (the launcher's environment of build `p25-8-8080eb1f`, the packages leading the roots):
sig2scn1 draws 787,116 remade faces where the carve drew 1,594,671.

- `sheet-stand` passes on the three scenes.
- `sheet-climb` passes on sig3scn1 and sig4scn1 (the Timber Wolf: 26.4 and 25.7 m up and down an
  apron, steepest 32 degrees, no wall, no hard landing). **It fails on sig2scn1**, whose own player is
  a Pegasus: the twelve greatest climbs are aprons of 23 to 33 degrees and it stops at each one's foot
  (`MERCS_PROBE_TRACE=1` now says so); with the carve it climbed an 18 degree route after three
  stopped.
- `sheet-jump` (sig3scn1, the IS Jenner) lands, stands and stays 5 s on `CB`'s top, `CC`'s and the
  ring's tableland; on `CC` 30 of 905 ticks read as not standing (the open finding of
  `notes\world-remake-fable-brief.md`).
- `sheet-ai` fails on both scenes tried: it stands the player on the ring's top, where no AI can walk
  (with the carve an AI walked 19.5 m up `CB`'s 20 to 45 degree ground, which the mesas no longer
  have). sig3scn1's "feet on the support, worst 10.99 m" line is there with the carve too.
- The self-test passes on sig2scn1.

**The GTX 960** (the mesh lane's client `mesh-9.exe`, two runs of 20 s each way, turning slowly;
`<lane-scratch>\world-remake-2\r2\`): the uplift **costs more than the carve**, and all of it is the
mountains' look on walls that fill the view.

| Stood | GPU busy, carve to anew | Frame median | `world: fans` |
| --- | --- | --- | --- |
| In the corridor between `CB` and `CE` | 8.56 to 11.43 ms (+2.87) | 15.15 to 19.25 ms (+4.10) | +3.14 ms |
| 150 m before the outer wall north of the spawns | 9.35 to 10.77 ms (+1.42) | 18.00 to 20.10 ms (+2.10) | +1.66 ms |

In the corridor with `MERCS_MOUNTAIN_LOOK=off` the new canyon is 0.19 ms **under** the carve on the GPU
and 0.40 ms over on the frame (the simulation's step is 0.4 to 0.5 ms dearer); with `MERCS_SHEET_COVER=off`
0.30 under. So the geometry is the cheaper and the look costs 3.1 ms here. The same cameras with the look
off: `review\sig-1\sig-1-look-off.jpg`. The self-test's fingerprint is unchanged by the packages.

Stills beside the carve as flown (row one): `...\world-remake-2\review\sig-1\sig-1-walls.jpg`,
`-above.jpg`, `-furrow.jpg`, `-sig3-sig4.jpg`; the three styles on `CC`:
`review\sig-styles-1\sig-styles-cc.jpg`. **Not measured**: this PC's frame; the Mac; a flight; an AI
crossing the basin; the look of the tableland's back from behind. Classic keeps the archive's walls; a
net game keeps the archive's.

## tra1scn1 to tra4scn1's sand hills (2026-12-06, `fleet/wr3-tra`, the world remake uplift's unattended night)

The 25 sheets `TLADUNA` to `TLADUNY`, placed once each in tra1scn1 to tra4scn1, made anew as one field of sand
hills. **Built and checked, unattended; not a default, and nothing in this section is the owner's answer.** He
was asleep: no word of his exists for this group, so the look was chosen by the night's rules (below) and the
review asks him. The four scenes are in `world_assets::REMADE_SCENES` already, drawing the October carve
(133,802 triangles in 25 packages); the new packages would replace the carve's in any flight whose roots hold
them ahead of the carve's, and **no flight's roots hold them yet**. Branch `fleet/wr3-tra` `02c618f6` (the
builder and the recipe), merged into the round's branch `fleet/world-remake-3` as `4fd12735`; the chain, the
probes and the GTX 960 are other lanes' (their notes are named where used). Sources: the survey
`<lane-notes>\wr3-survey-tra.md`, the design `notes\wr3-tra-brief.md`, the build
lane's notes `notes\wr3-tra.md` and logs (`<lane-scratch>\world-remake-3\tra\logs\`), the evidence lane's
`notes\wr3-e-tra.md` and logs (`...\e-tra\logs\`), the 960 lane's `notes\wr3-r-tra.md` and
`...\r-tra\logs\summary-tra1-start.md` and `summary-tra1-hills.md`, and the orchestrator's
`notes\world-remake-3.md`.

**What the sheets are** (the survey; the plan had six things wrong):

- **They are not 25 dunes.** They are one joined block of rolling hills, 1,555 by 1,555 m (241.7 ha), cut into
  a 5 by 5 grid of tiles that cover the square with no gap and no overlap. The hills ignore the tiles: the
  survey's raster finds **29 hills** of 14 to 99 m, and a summit of 79.2 m stands on the corner where tiles A,
  B, F and G meet; the two highest (98.7 and 97.2 m) are 70 m apart on tile L. The plan's "each dune
  footprint" is a tile, not a hill.
- **They are not shaped like dunes.** Facing every compass direction the hills' mean slope is 18 to 23 degrees
  and the two halves of a hill along its short axis differ by 0 to 4 degrees: no windward and lee side, no
  crest line. They are low-poly humps on a 62 m grid, 160 to 630 m across, 44 to 106 triangles a tile (1,438
  in all).
- **The builder did not read the build scale.** All 25 are placed at [1, 5, 1]: the archive's heights are a
  fifth of what stands in the world (the survey checked the check's ground at 37 points, 5.00000 times the
  model's). They are the only terrain sheets in the archive census with a build scale. A dune or mountain
  built from the export as it was would have stood at authored height (4.5 to 20 m) and been drawn five times
  taller.
- **`find_groups` splits them differently in each scene** (17 and 8 sheets in tra1scn1, 22 and 2 with D alone
  in tra2scn1, 3 and 21 with B alone in tra3scn1, 20 and 5 in tra4scn1: the survey's own run), so a recipe
  `join` of all 25 is needed.
- **The sizes in the plan mixed authored and placed heights.** Placed, the tile tops run from 22.3 m (`O`) to
  98.8 m (`L`). As placed 33% of the plan area is under 10 degrees, 30% 10 to 20, 34% 20 to 40, 3.0% 40 to 55
  (7.2 ha) and 0.1% over 55 (0.3 ha); as authored 98% is under 10.
- **The wreck stands in a saddle, not on a dune.** `V_BDROPC` (83 by 82 m on the ground), `V_AFLAMC` (43 by 44
  m) and the stub `VA1DROPC` stand on tile `M` at (-677, -1655), 220 to 390 m from the nearest summits; the
  original's ground under the footprints is 0.0 to 12.2 m, and **all four scenes start on the same ground**
  (spawns 0 and 1 at (-600, -1650) and (-570, -1620), 8 to 9 m up on tile `M`).

Six tiles dip under the floor in the archive's placement (`C` 0.60 m, `E` and `J` 0.90 m on one corner, `N`
6.40 m with 9.2% of its area under the plane, `Q` 1.65 m, `Y` 1.55 m); the block's perimeter, 6.2 km, lies on
the floor. The survey found a gentle way up to every one of the 29 summits (96.9% of the block reached under
40 degrees from the start), and one 47.3 degree face on tile `I`, hill 3's south-west flank, at (-361, -1408):
the straight line from the start to tra3scn1's Nav Alpha, the route Dead-Eye walks, crosses it.

**The kind, and why: the mountain kind in wol's `hill` look, by the night's rule 2 (the nearest accepted
look).** The night's plan (design plan) chooses a look with no owner
to pick it by his decision for the same form (rule 1), then the nearest accepted look in the same world or on
the same rock (rule 2), and where two readings are both defensible says to build both (rule 3). The nearest
accepted look is wol2 and wol4's hills, "rounded hills with humped crests" in his answer to the stills (*wol1
to wol5's low hills*, above), and his word of 2026-11-29 on the mesh and the defaults: "Use the lighter mesh
(if it looks about the same it's still the better choice), and make wol1 to wol5 defaults." His standing
decision for dunes is the dune kind (mcc: "A dune kind", and the plan's table gives "Take it into the game").
**It was not built here**, by the orchestrator's brief (so rule 3's "build both" was set aside for this
group): these are joined hills with no slip face, and the survey's arithmetic is that the dune kind's slip
face of 33 degrees and its back's 37.3 degree cap need a width of about 2.85 times the height, which hill 2
(97.2 m, 277 m needed against 224 m) and hill 1 (98.7 m, 281 m against 276 m) do not have; its wind would be
invented hill by hill, and its footprint is the group's one ellipse. **The review asks him: this field, or
dunes.**

Three more choices follow his earlier decisions for the same form:

- **Ground under the floor is filled to it**: the plan's table for craters gives "a pit filled to the floor"
  (out1, lut1), and at lut1 he answered "Fill" (*lut1, lut2 and lut5's craters*, above); the method's rule 3
  allows 0.6 m under at most.
- **The wreck's ground never over the original's**: the plan's table for a crash site (dow2, sig2) gives "the
  wreck's ground never over the original's"; the group uses `under` with a `reach`, as sig2's furrow does.
- **No way up made or taken away**: every summit already had a gentle way up, so no ramp is built (wol's
  slabs, which had none, got one). The 47.3 degree face on tile `I` that stopped Dead-Eye goes with the kind's
  caps.

**What the builder learned** (`tools/remake/terrain_synth/build.py`, `mountain.py`; each off unless a recipe
names it, the quick regression building the trial mesa, mcc's two walls and lut's nine to the same bytes after
each change: 12 the same, 0 differ, 0 failed, three times):

- **`build_scale`** (a recipe's, `[1, 5, 1]`; `build_scale_of`, `scaled_up`, `scaled_down`; `b2fdb06a`). The
  export's heights are multiplied where they are read, so every rule (the caps, the markers' 20 degrees, the
  summits) works in world metres, and divided again before the corners are written, **rounded down** to the
  whole centimetre (the world's vertical step is then 5 cm), so ground held at or under an original's cannot
  round up over it. `build_scale` is in the package's `remake.json` record: the UV pass reads it there.
- **`under_tolerance`** (the mesh's; `under_fine_of`, `7fb1c602`). A group's `under` is meshed to this
  tolerance (1 cm here) instead of the sheet's 0.25 m: the wreck stands on ground a few centimetres over the
  floor, where the field can lie no lower, and the sheet's own tolerance left the drawn ground up to 0.16 m
  over the original's there.
- **`summits`** (a mountain group's; `summits_held`, `7fb1c602`). Each of the original's summits is put back
  at its own height by a smooth bump, as wide as the difference asks so no face steepens by more than 6
  degrees, then the caps again, four rounds. The blur, the ridges and the caps left the 14 tallest of 29 hills
  up to a sixth low, and `summit` answers only the highest.

The build lane's tests: 31 in its own log (`tra\logs\tests-commit2.log`) and the orchestrator's note, 33 in
the commit message of `7fb1c602`; the orchestrator's regression on the merge (`regress.sh m-tra quick`, then
`regress_groups.sh`) reads 12 the same and 25 the same, 0 differ, 0 failed.

**The recipe** `tools/remake/world_detail/tra-anew.json`: one group (`join` of all 25), the mountain kind,
style `hill`, wol's `hill` lengths times 2.5 (the blurs, the wavelengths, the foot, the spur); its ridges and
gullies read as rock where the original is smooth sand, so they were lowered: ridges 0.12 (wol 0.55), the
second set 0.04 (0.15), swells 0.06 (0.3), no strata (0.25), rain 0.5 drops a node (5), the mass blurred 15 m;
caps of 35 degrees everywhere ("sand's own slope"; nothing past 39.5 where a walker went); `summit` 1.03 and
`summits` for each top; markers and spawns the default 20 degrees within 12 m; the wreck by `under` (`clear`
4.0, `fall` 15.0, `drop` 0.3, `reach` 1.5). The mesh: a 1 m cell (2.46 M nodes), tolerance 0.25 m,
`per_sheet`, 2,600 points a sheet at most, spacing 6.0. Ten trial recipes were built before it was picked (c1
to c6 and f1 to f4, `tra\logs\trial-c1.txt` to `trial-f4.txt`): c1 on a 3 m cell put the wreck's ground 2.5 m
over the original's (the rain filled the saddle) and the volume at 0.62; the 1 m trials f1 and f2 passed all
four checks with the summits in; f1's tops read as cones and its mass blur left the original's 62 m facets,
and **f2 (mass blur 15 m, ridges 0.12 and 0.04, swells 0.06, no strata) was picked** and written as the
recipe. The recipe's bytes are f2's: built twice (`tra\build-1`, `tra\build-2`), 25 of 25 `model.glb` the same
by `cmp`, and the same as f2's (the build lane's log, the evidence lane's `cmp` at 09:24 and the
orchestrator's). A 1 m build takes 47 to 65 s.

| Sheets | Style | Triangles | Volume | Walked to from the floor |
| --- | --- | ---: | ---: | ---: |
| the 25 `TLADUN*` as one group | `hill` | 54,548 (the carve 133,802) | 1.00 (42.06 M m3 against 41.99) | 98 m up (the original 99) |

The triangles by tile (the new, the carve's in brackets; the tiles in the survey's grid, five to a row): `A`
2,181 (4,763), `B` 2,168 (4,929), `C` 1,532 (3,685), `D` 1,443 (3,232), `E` 2,316 (5,652); `F` 2,168 (4,474),
`G` 2,674 (5,895), `H` 2,062 (5,074), `I` 2,945 (8,636), `J` 2,016 (5,017); `K` 1,789 (5,112), `L` 2,937
(9,268), `M` 5,559 (10,808), `N` 1,604 (5,408), `O` 993 (1,996); `P` 2,059 (4,511), `Q` 1,917 (6,071), `R`
1,909 (4,124), `S` 2,719 (7,191), `T` 1,645 (3,557); `U` 1,818 (4,119), `V` 2,138 (5,290), `W` 2,465 (6,517),
`X` 1,629 (3,715), `Y` 1,862 (4,758) (the evidence lane's `sheet collision` lines, new and carve). The brief
asked for at or under the carve's 133,802: it is 40.8% of it.

**The measures against the original** (the build lane's trial f2 log, whose 25 `model.glb` are the final
packages' bytes):

- **The 14 tallest summits** are within 3%, all 14 of 14 (worst 0.979, `hill 2`: 97.2 to 95.1 m): hill 1 98.7
  to 97.9 m, 2 97.2 to 95.1, 3 85.7 to 84.3, 4 83.8 to 82.9, 6 81.2 to 80.3, 5 79.2 to 78.5, 7 71.4 to 71.0, 8
  67.9 to 67.0, 9 60.5 to 59.9, 10 57.5 to 56.5, 12 56.8 to 56.4, 13 56.4 to 56.0, 11 56.4 to 56.6 and 14 47.3
  to 46.8 m. The other 15 are within 2.3% (the lowest, hill 28, 16.6 to 16.2 m). **The top's place moves**:
  the new top in a hill's basin stands 3.2 to 45.3 m from the original's summit (hill 11 the most, 45.3 m;
  hills 3 and 10 32 m; hills 1 and 2 21 and 25 m).
- **The summit on each tile** (the check's `highest`, new against the original): `A` 74.60 (79.25), `B` 72.75
  (79.25), `C` 47.80 (53.70), `D` 43.00 (44.75), `E` 56.40 (57.00), `F` 78.55 (79.25), `G` 77.05 (79.25), `H`
  71.10 (71.60), `I` 84.35 (85.70), `J` 56.40 (57.00), `K` 71.15 (78.55), `L` 97.95 (98.80), `M` 71.10
  (71.60), `N` 79.55 (81.25), `O` 22.00 (22.30), `P` 52.75 (65.25), `Q` 72.25 (91.20), `R` 56.90 (64.25), `S`
  80.35 (81.25), `T` 46.90 (47.50), `U` 56.55 (57.55), `V` 74.70 (75.40), `W` 82.90 (83.90), `X` 32.45
  (32.90), `Y` 56.65 (56.45). Tiles `Q`, `P`, `R`, `K`, `A`, `B` and `C` stand 4.7 to 19 m under their
  original's highest point; those points are not among the 29 hills' tops (the survey's hills are tops of a 12
  m blurred field), and nothing in the notes says which feature each is.
- **Volume** 42.06 M m3 against the original's 41.99 (1.002; the brief asked 0.9 to 1.1). Footprint 0.99.
- **Area by slope band**, new against the original placed: under 10 degrees 37.5% (89.96 ha) against 33.0%
  (79.80); 10 to 20 32.2% (77.06) against 30.0% (72.52); 20 to 40 30.3% (72.57) against 33.9% (81.82); **40 to
  55 and over 55 none** against 3.0% (7.22 ha) and 0.1% (0.31); 239.6 ha of faces; the bare floor inside the
  block 2.21 ha. The steepest face is **39.1 degrees** in the lane's table and **39.2** in the builder's own
  line (two readings of the same field); no face past 39.5 degrees where the original is under 40, none past
  40 anywhere.
- **Ways up**: 100.0% of the block reached under 40 degrees from the start (the survey's flood on the new
  field; the original's 96.9%), **29 of 29 summits walked to**.
- **Dead-Eye's face** at (-361, -1408): the steepest new face within 20 m is 34.6 degrees (the original 47.3).

**What moved** (each for the owner to know; the markers' and spawns' figures are the build lane's, "original
ground to new", moved more than 0.5 m):

- **The 47.3 degree face** on tile `I` is gone (34.6 degrees at most there); the new field's faces stop at
  39.1 degrees.
- **Nav Beta** of tra1scn1 (and the group's marker) at (-282, -1282) on `I`, 68.37 m up hill 3's flank on 31.4
  degrees, stands **3.85 m lower on 20.9 degrees**: the markers' rule cut its shelf.
- **tra1scn1**: marker 1 at (-570, -1620) 8.16 to 7.23 m (-0.93); marker 2 at (-625, -1698) 17.13 to 15.83
  (-1.30), slope 17.6 to 11.8; "Return: DropShip" at (-637, -1704) 15.62 to 14.28 (-1.35); the marker at
  (-456, -1698) on 29.9 degrees 33.17 to 31.72 (-1.45) on 20.8; the spawn at (-540, -1613) **1.94 m higher**
  (3.28 to 5.21), slope 20.2 to 6.2; the marker at (-456, -2262) 0.71 m higher (0.00 to 0.71). 12 points over
  the sheets, the most any moved 3.85 m.
- **tra2scn1**: marker 1 and "Return: DropShip" as in tra1scn1 (-0.93 and -1.35); the marker at (153, -1644)
  on `O` 3.27 to 2.22 m (-1.06), slope 10.3 to 13.1. 5 points, the most 1.35 m.
- **tra3scn1**: marker 1 and "Return: DropShip" as above; **Nav Alpha** (-96, -1138) on `E` 15.37 to 14.20 m
  (-1.17), slope 19.3 unchanged. 4 points, the most 1.35 m.
- **tra4scn1**: marker 1 and "DropShip" as above. 3 points, the most 1.35 m.
- The survey counted more points over the sheets than the log does (18, 7, 6 and 6 in the four scenes against
  12, 5, 4 and 3); the two lanes count differently and the notes do not say how. The player's start (spawn 0,
  (-600, -1650), 9.22 m) is among those that moved 0.5 m or less; the 960 lane read its ground at 9.22 m in
  the carve and 9.53 m in the new field (+0.31). At the 960 lane's second stand point, (-760, -1560), the new
  ground is **2.98 m over** the carve's 0.00 m.
- **The wreck's ground is never over the original's and lies 0.02 to 1.28 m under it** in the lane's samples
  (1 m): `V_BDROPC` (1,461 samples, original 0.04 to 12.20 m, new 0.00 to 10.95) under it by at most 1.28 m
  and 0.63 m on the mean, never over it (the new over the original by at most -0.035 m); `V_AFLAMC` (433
  samples, original 0.02 to 8.37, new 0.00 to 7.18) under by at most 1.28 and 0.69 on the mean (-0.019 at the
  nearest); `VA1DROPC` (6 samples, 3.92 to 3.96 m, new 3.11 to 3.14) 0.81 m under throughout. The check reads
  the same footprints at 1.289 m (the most the ground under one drops) and 0.000 m (the most it rises). The
  brief's range, "0.04 to 1.29" m, reads as these rounded (the lane's least, 0.035 m on `V_BDROPC`, and the
  check's most, 1.289 m); the lane's own most is 1.28 m. Three structures stand over `TLADUNM` (1,900
  footprint samples, all on a remade sheet).
- **Ground under the floor**: all 25 tiles read "deepest 0.000 m under the ground" in the check. The notes
  hold no measure of tile `N`'s former hollow (-6.4 m, 8.8k m2); the check's pass is the evidence that it is
  filled.
- **Ways up**: none made, none taken away (the field is walked 100% under 40 degrees).
- **Tile tops** lower than the carve's: see the table above. **Seams**: the check reads every border sample
  within 0.01 m of another sheet's border or in the ground; the stills show no tile from above (the
  orchestrator's reading of the sheet).

**Built and checked.** The UV pass on the 25 (`world_uv_unwrap.py` honoured the build scale: metres per tile
15.9999 to 16.0009 at the median on every package, from 16.06 to 16.89 before the pass; 25 packages, all
checked), the sidecars (25 packages "generated and audited", two levels, a plane error of 0.57 m at most by
the lane's note), `world-sheet-check --outline new --markers` **exit 0 and 25 of 25 placements on tra1scn1,
tra2scn1, tra3scn1 and tra4scn1** (a border sample never more than 0.05 m outside the footprints, none more
than 0.6 m under the ground, 0.000 m deepest on every tile; on tra1scn1 and tra2scn1 "at 8 placements other
masks hold the floor flat round the sheet as well, so that control reads no gap", the control with no masks
finding at least 43.50 m and 27.42 m). Packages
`<imports-share>\remake\world\world-remake-3\tra\lods-1\packages` (25 folders, 100 files,
SHA-256 in `lods-1-sha.txt` and verified by the evidence lane and the orchestrator; scratch copy
`<lane-scratch>\world-remake-3\e-tra\lods-1\packages`; the packages before the UV pass
`<lane-scratch>\world-remake-3\tra\build-1\packages`). The mesh's worst node is 0.25 m off its field and
no border edge is off the outline.

**In the client** (build `p25-11-b773fd79`, the launcher's environment of the dry run, the new packages
leading the roots; the Catapult, `--mech catapult`, the evidence lane's choice: the scenes' own player Mech
was not found; this PC's RTX 3090):

- `sheet-stand` **passes** on all four scenes: over 9,535 points of the drawn sheets, every 16 m, the support
  is the drawn surface at all 9,535 (largest difference 0.00 cm, where the original's surface stood up to 18.2
  m above it); dropped on the drawn surface 11.1 m under the original's it lands and stands.
- `sheet-climb` **passes** on all four scenes: the 12 greatest climbs of three metres walked, 0 stopped short;
  up and down 61.7 m over 160 m between the relief and the sheet, steepest 4 m step 31.8 degrees; 0 walls, 0
  hard landings; the share of each sheet's upward surface a Mech's feet meet as ground is 100% on all 25 (the
  original's 95 to 100%: `N` 95, `L` 97, `E`, `Q`, `S` and `T` 98).
- **`sheet-ai` fails on tra1scn1 and tra3scn1 with the new packages** (the default sheet): "TLADUNK: open
  relief on both sides of it". The probe picks the sheet with the most ground and wants relief beside it; with
  the new field the pick is `K`, an interior tile of a joined block with no relief beside it. Pointed at
  `TLADUNE` (`MERCS_PROBE_SHEETS`): **on tra3scn1 it passes** (an enemy AI Mech set 126 m from the player, who
  stands on `E`'s top 56.2 m up: in 20.9 s it came within 60 m, never onto the sheet, its feet on the support
  at 0.00 m throughout, the support under it the drawn surface); **on tra1scn1 it fails** with "TLADUNE: open
  relief on both sides of it", **and it fails the same way with the carve** (the carve's own run on tra1scn1
  names `E` too; on tra3scn1 the carve passes with `E`: 113 m, 19.5 s, never onto the sheet). So the failure
  is the probe's precondition on this block, not a difference the new field makes; nothing yet explains why
  `E` has relief on both sides on tra3scn1 and not on tra1scn1. **No probe walked an AI Mech up a hill**, and
  Dead-Eye's own walk to tra3scn1's Nav Alpha was not tested by any probe.
- The **self-test passes** on tra1scn1 with both builds (182 steps, "selftest: ok"; fingerprints
  0x9a5670f51668844f with the new packages and 0xb002d14d110a2f2f with the carve). **The fingerprint differs**
  (sig2's section read it unchanged by its packages); the ground differs, and the notes say no more.
- A shading review from the fixed cameras ran on tra1scn1 and tra3scn1 (all passed, 25 remade sheets drawn
  with 54,548 faces in place of the archive's 1,415).

**The GTX 960** (the mesh lane's client `mesh-9.exe`, 1920 by 1080, a warm run of 8 s then two runs of 20 s a
variant, through the R2's lock, the runs within 0.03 ms of each other (the orchestrator's reading); the census
levers of `...\r-tra\batch-tra.sh`; `...\r-tra\logs\summary-tra1-start.md` and `summary-tra1-hills.md`). The
roots are the launcher's three, `02-l12` (which holds the carve's tladun packages) replaced by the new
packages for the new field. Two stand points: **start** at (-600, -1650), feet 10.0 m, the ground 9.22 m in
the carve and 9.53 m new; **hills** at (-760, -1560), feet 3.5 m, the ground 0.00 m in the carve and 2.98 m
new. **The new hills cost more than the carve with the look on and less with it off.** Variants: the carve;
the new field; the new field with `MERCS_MOUNTAIN_LOOK=off`; the new field with `MERCS_SHEET_COVER=off`; and
the control, the carve with the look off.

| Stood, the variant | GPU busy | Frame median | `world: fans` |
| --- | --- | --- | --- |
| start, the carve | 8.34 ms | 15.50 ms | 2.68 ms |
| start, the new | 10.08 (+1.74) | 16.55 (+1.05) | 6.64 (+3.96) |
| start, the new, look off | 5.70 (-2.64) | 11.55 (-3.95) | 2.27 (-0.41) |
| start, the new, cover off | 5.65 | 11.50 | 2.21 |
| start, the carve, look off | 8.34 (+0.00) | 15.55 | 2.68 |
| hills, the carve | 8.68 | 16.60 | 3.74 |
| hills, the new | 10.94 (+2.26) | 17.85 (+1.25) | 7.29 (+3.55) |
| hills, the new, look off | 6.85 (-1.82) | 13.80 (-2.80) | 3.22 (-0.52) |
| hills, the new, cover off | 6.78 | 13.70 | 3.14 |
| hills, the carve, look off | 8.68 (+0.01) | 16.55 | 3.74 |

The differences are against the carve. On the new field the look costs **4.38 ms of GPU at the start and 4.08
among the hills** (the frame 5.00 and 4.05); the cover's lever takes off 4.43 and 4.15; sig2's corridor was
3.1 ms. The control (the carve with the look off) equals the carve, as it should: the carve takes no look. The
geometry is cheaper: with the look off the new field is 2.64 and 1.82 ms of GPU under the carve. Other rows
that move by more than 0.1 ms all fall with the new field (`world: shadow map` 0.99 to 0.62 at the start,
`interior: shadow tiles` 0.64 to 0.08, `interior: opaque (lights per fragment)` 1.89 to 1.17, `world: relief
ground` 0.35 to 0.24, `world: plumes and trails` 0.38 to 0.07), and nothing in the notes says why. The brief
names "the cheaper look he asked for" as the answer to this cost; I found no run of it on these hills. The
runs' frame counts and fingerprints by variant are at the foot of each summary.

**Stills** (the shading review's eight cameras on tra1scn1, `start-east`, `wreck-west`, `hill1-L-foot`,
`hill3-I-foot`, `deadeye-wall`, `navbeta-tra1`, `high-block`, `high-south-west`; five on tra3scn1,
`start-east`, `wreck-west`, `deadeye-wall`, `navalpha-tra3`, `high-block`; each folder also holds a sweep and
the along and overview shots). Row one is what he flies now, the carve:
`<imports-share>\remake\world\world-remake-3\tra\renders\now\tra1scn1-now\` and
`...\tra3scn1-now\`; the new field from the same cameras: `...\tra\renders\tra-1\tra1scn1-take\` and
`...\tra3scn1-take\`; the build lane's contact sheets, today's above and the field below:
`...\tra\review\tra-f2-rows.jpg` and `tra-f2-above.jpg`; the evidence lane's sheets
`...\tra\review\e-tra-1\tra1-a.jpg`, `tra1-b.jpg`, `tra3.jpg` and `tra3-brightened.jpg`. The survey's plan
pictures (1 m a pixel, +z up): `<lane-scratch>\world-remake-3\s-tra\survey\plan-shade.png`,
`plan-height.png`, `plan-forms.png`, `plan-owner.png`. The orchestrator looked at the sheets at 09:22 and
09:36: smooth rolling sand hills with round crests where the carve is faceted tents on the 62 m grid, no tile
showing from above, **rock showing only on the 30 to 35 degree flanks** (the look's pale rock over the sand,
his to judge), no fault seen; the wreck's held ground, a flat rectangle from above.

**Not measured**: his flight client (the 960 ran `mesh-9.exe`, the probes build `p25-11-b773fd79`); the Mac; a
flight; an image on the 960 (the lane deleted its PNGs); more than two stand points; the look off or the cover
off in a still; the cheaper look on these hills; the scenes' own player Mech and whether it climbs; Dead-Eye's
walk to tra3scn1's Nav Alpha, and any AI walking a hill; sight lines from a Mech's eye on the hills (only the
cameras' own); the ground under tile `N`'s former hollow as a number; the wreck's burial depth per corner (the
survey's bound is 12.2 and 8.4 m); how the new field plays with the Clan groups; Classic and a net game (the
earlier sections say they keep the archive's ground for remade scenes; not tested for tra); the full archive
suites (they wait for his word). The survey's relief round the block was read from 8-bit pictures (1.5 and 3.8
m a grey level): under the 25 tiles the relief ground is zero in all four scenes, and outside it differs from
scene to scene (up to 204 m at the cap between tra3scn1 and tra4scn1).


## iva1scn1's three table mountains (2026-12-06, `fleet/wr3-iva1`, the world remake uplift's unattended night)

The three sheets `TL1IVAMA`, `TL1IVAMB` and `TL1IVAMC`, placed once each in iva1scn1 and in no other scene,
made anew by the mountain kind with each level top kept. **Built and checked, unattended; not a default, and
nothing in this section is the owner's answer.** He was asleep: no word of his exists for this group, so the
look was chosen by the night's rules (below) and the review asks him. iva1scn1 is in
`world_assets::REMADE_SCENES` already, drawing the October carve (505,890 triangles in three packages); the
new packages would replace the carve's in any flight whose roots hold them ahead of the carve's, and **no
flight's roots hold them yet**. Branch `fleet/wr3-iva1`: `580aa892` (two builder options), `1a1711dd` (the
recipe), merged into the round's branch `fleet/world-remake-3` as `a9dfa78c`; the chain, the probes and the
GTX 960 are other lanes' (their notes are named where used). Sources: the survey
`<lane-notes>\wr3-survey-iva.md` (its iva1 parts), the design
`notes\wr3-iva1-brief.md`, the build lane's notes `notes\wr3-iva1.md` and logs
(`<lane-scratch>\world-remake-3\iva1\logs\`; its report was sent to the orchestrator and is not among the
files, so its figures here are from those logs and from the orchestrator's note of 10:13), the evidence lane's
`notes\wr3-e-iva1.md` and logs (`...\e-iva1\logs\`, and the probes' folders under
`<imports-share>\remake\world\world-remake-3\iva1\renders\`), the 960 lane's
`notes\wr3-r-iva1.md` and `...\r-iva1\logs\summary-iva1-mb.md` and `summary-iva1-gap.md`, and the
orchestrator's `notes\world-remake-3.md`.

**What the sheets are** (the survey; what the plan had wrong or left out):

- **They are not ridges.** The plan (design plan) says "ridges of
  `IVA1CLIF`, 0.8 to 3.8 km long". They are three free-standing table mountains: a dead-level cap on a skirt
  that runs down to the floor all round, floor border all round, no edge in the air, no join with another
  sheet. The tops are 245.45 m (`MA`), 352.36 m (`MB`) and 269.19 m (`MC`), each level to 2 cm. The plan's
  "248 ha of faces past 45 degrees" checks (248.2 ha of surface: `MA` 59.2, `MB` 177.7, `MC` 11.2).
- **The caps are 7, 58 and 77 ha of ground a Mech walks today.** `MA`'s is four level parts (5.00, 1.13, 0.65
  and 0.56 ha, 7.3 ha in all, a 9 m neck on one), `MB`'s one part of 58.5 ha, `MC`'s one of 76.6 ha. The
  skirts are 62.1, 210.1 and 340.9 ha: `MA`'s 68% past 40 degrees (steepest 89.7), `MB`'s 72% (steepest 64.6),
  `MC`'s 81% at 20 to 40 degrees and nothing past 53.8. Each cap is reached under 40 degrees from the floor on
  the survey's raster, but the share of each foot ring (height under 2 m) under 40 degrees is 33%, 13% and
  90%: `MB`'s way up matters most.
- **"Six markers and spawns on `MC`" is three places, each a marker twice** (groups 2 and 3), all on the
  skirt: at (-1145, -1649) 0.54 m up on 19.6 degrees, at (21, -1144) 149.59 m up on 33.0 and at (655, -1840)
  198.73 m up on 36.6. Nothing stands on a top, no spawn is over any iva1 sheet, no structure is placed over
  them, and 20 of iva1scn1's 23 places are on the open floor, 12 to 823 m off the sheets.
- **The carve's counts check** (435,963 + 369,142 for iva3 and iva5 are another group's): 20,724 + 193,697 +
  291,469 = 505,890 triangles, from `l12\lods-20261021`, the folder the launcher lists. The scene's player
  Mech is the Timber Wolf by the survey's reading of `reference-scenes.md` (only mcc4, out3, sig2 and sig4
  state another); the launcher's dry run for iva1scn1 asks for the Catapult (`requestedMech`), and every probe
  below flew the Catapult.

**The kind, and why: the mountain kind, by the night's rules 1 and 2.** The night's plan
(design plan) chooses a look with no owner to pick it by his decision
for the same form (rule 1), then the nearest accepted look (rule 2). Its table records his standing decision
for mountains as "Mountains, ranges | the mountain kind, `crags` where the faces are steep | out1, the four
ranges". So `MA` and `MB`, whose faces are steep, are `crags`, and `MC`, 81% of it at 20 to 40 degrees, is
`standard`. The mesa kind was **not built**: these skirts are slopes, not walls. Each sheet is its own group.
Each level cap is kept a level top (`hold_above`, with `hold_wander` so the edge is no ruler line), by rule 2:
a top held level is what he accepted on mcc2scn1's rise ("TL1MCCHA is ok", *The mcc maps' dunes and flat tops
defaults*, above) and, for a table with a way up, on wol1, wol3 and wol5's slabs ("a rock table with one made
ramp, so a Mech can walk up and down"; the same section's table in *wol1 to wol5's low hills*). The survey
names iva2's ice table `TL1IVAMD`, a default, as the nearest accepted look in the same rock; **the ice rock on
a mountain rather than a table or a pillar is not one he has been shown** (the survey). No way up was made or
taken away, and the markers follow the recipe's default rule (20 degrees within 12 m).

**What the builder learned** (`tools/remake/terrain_synth/build.py` and `mountain.py`; two options, each off
unless a group names it):

- **`hold_inset`** (a group's, metres; `held_inset`, `580aa892`). The held top is drawn in, so the ground it
  eases into over `hold_fall` is its own level top and not the original's face beside the rim (40 to 89
  degrees on these sheets, which held whole a few metres past the edge stood a wall round each top). Parts
  narrower than twice the inset are let go.
- **`held_capped`** (a mountain parameter; `mountain.py`, `580aa892`). Once the held ground is put back,
  nothing stands over the held top (the kind's ground over it beside the rim is cut level with it) and the
  caps run again; ground is only taken away, so the rim rounds down into the skirt. The commit message: seven
  trials of parameters alone left a wall of 10 to 100 m round every top and no cap was walked to under 40
  degrees.
- Not an option but a setting: `crag_above` 1.0, since the ranges' 0.58 made the top 42% crag.

The build lane's tests: 29 in its own log (`iva1\logs\tests-commit1.log`), 33 on the merge with tra's tools
(the orchestrator's note); the quick regression on its commit reads 12 the same, 0 differ, 0 failed
(`regress-iva1-held1.log`), and on the merge 12 the same, then the finished groups 28 the same (tra's 25 and
iva1's 3), 0 differ, 0 failed.

**The recipe** `tools/remake/world_detail/iva1-anew.json` (trial f1): the ranges' styles with the ridges a
small share (a share of a 250 to 350 m height outweighs a level top: `ridge_amp` 0.1 and `ridge2_amp` 0.04 on
`standard`, 0.12 and 0.06 on `crags`), each summit lifted (`summit` 1.2, 1.2 and 1.15) so the kind meets the
top, the kept way up 12 m wide under 35 degrees, `hold_above` 0.998 with `hold_wander` 3 m (`MA`) and 5 m, and
`hold_fall` and `hold_inset` 8 and 10 m on `MA`, 12 and 18 m on `MB` and `MC`. The mesh: `MA` on a 1 m cell,
`MB` and `MC` on 1.5 m, tolerance 0.25 m, 15,000, 45,000 and 55,000 points at most a sheet. Eleven trials on a
3 m cell came first (c1 to c11: c1's check exited 0 but no cap was reached, nor in c2 to c7; c11, with the two
options and the summits lifted, reached every cap under 40 degrees with level tops of 5.3, 57.1 and 71.4 ha
and volumes of 1.00, 1.01 and 1.00), then f1 on the brief's cells and f2 with the ridges half way back to the
ranges'. **f2 ate the tops** (`MA` 2.1 ha, `MB` 40 ha in two parts, `MC` 72.5 ha; volumes 0.929, 0.949 and
0.980; `MC`'s markers 8.38 and 5.87 m lower) and **f1 was picked** and written as the recipe. The recipe's
bytes are f1's, built twice (`iva1\port-1`, `port-2`): 6 of 6 files the same, the three `model.glb` as trial
f1's (the build lane's log), and the evidence lane's own `cmp` of the three `model.glb` at 10:17 the same.
Trial f1's build took 305 s (34 s, 78 s and 192 s a sheet).

| Sheet | Style | Triangles (the carve) | Volume | Level top, ha (the original's) | Walked to from the floor |
| --- | --- | ---: | ---: | ---: | --- |
| `TL1IVAMA` | crags | 29,504 (20,724) | 1.005 | 9.05 in two parts (7.49) | 245 m up (the original 245) |
| `TL1IVAMB` | crags | 88,962 (193,697) | 1.004 | 63.12 in one (58.69) | 352 m up (352) |
| `TL1IVAMC` | standard | 108,650 (291,469) | 1.004 | 83.74 in one (76.99) | 269 m up (269) |

227,116 triangles for the three against the carve's 505,890: 44.9% of it. **`MA` has 42% more triangles than
its own carve** (the brief's budget was under half the carve for the three: about 30,000, 90,000 and 110,000).
The mesh's worst node is 4.10, 2.83 and 2.57 m off its field (the budget ends the meshing before the tolerance
does).

**The measures against the original** (the build lane's trial f1 log, `iva1\logs\measure-f1.txt`, whose
`model.glb` are the final packages' bytes; hectares in plan unless said):

- **The tops** stand at the originals' heights: 245.45, 352.36 and 269.19 m, and no ground stands over a cap
  (0.00 ha over it on all three). **The level tops are larger than the originals'**: 9.05 against 7.49 ha
  (+20.8%), 63.12 against 58.69 (+7.5%) and 83.74 against 76.99 (+8.8%), the lane's measure counting ground
  within 0.5 m of the cap's height. The orchestrator's note says "8 to 21%". **`MA`'s level parts**: the
  survey counts four (5.00, 1.13, 0.65 and 0.56 ha, 7.3 ha) and the lane's measure reads the original in two
  (5.64 and 1.85 ha, 7.49 ha); the new is two (5.27 and 3.78 ha). The orchestrator's note says "four now two";
  the two lanes count the original's parts differently and the notes do not say how.
- **Volume** 87.57 against 87.16 Mm3 (`MA`, 1.005), 568.08 against 565.93 (`MB`, 1.004), 634.67 against 632.21
  (`MC`, 1.004); the brief asked 0.9 to 1.1. **Footprint** 66.7 against 69.5 ha (0.959), 263.0 against 268.6
  (0.979), 410.2 against 417.5 (0.983).
- **Area of the skirt by slope band** (under 10, 10 to 20, 20 to 40, 40 to 55, over 55 degrees), the new
  against the original: `MA` 0.7, 1.8, 18.0, 18.0, 19.3 against 0.0, 5.8, 14.0, 29.3, 12.9; `MB` 0.5, 2.4,
  72.7, 72.3, 52.6 against 0.0, 4.6, 54.1, 139.0, 12.4; `MC` 1.0, 27.1, 274.9, 22.2, 2.1 against 0.0, 32.4,
  276.9, 31.7, 0.0. **The new faces are steeper than the original's where the kind made crags**: the steepest
  face is 70.9 degrees (the original's 89.7) on `MA`, **73.9 (64.6) on `MB` and 72.9 (53.8) on `MC`**, and
  `MB` has 52.6 ha over 55 degrees where the original had 12.4. The lane's line adds, of the original's
  walkable ground, 5.3%, 2.4% and 1.5% now past 40 degrees and 1.8%, 0.7% and 0.2% past 45.
- **Ways up** (the lane's raster walk, a face-and-step rule, not the simulation; the caps reached under 40
  degrees, `w40`): `MA` 9.03 of 9.05 ha of its cap, the way from the foot at (-2163, -645) up the east side,
  221 cells, steepest 40.0 degrees (the original's from (-2153, -611)); `MB` 63.09 of 63.12 ha from (1396,
  284), 262 cells, steepest 39.9 (the original's from (1384, 276)); `MC` 83.74 of 83.74 ha from (976, -1010),
  181 cells, steepest 40.0 (the original's from (796, -2090)). Under 45 degrees every cap is reached whole.
  The floor walk and the cap walk meet 0.0 m apart on all three (`gap-f1.txt`; `MA` at 242.2 m up on a 40
  degree slope). The share of each foot ring under 40 degrees, new against the original in the lane's measure:
  `MA` 65% (63%), `MB` 33% (51%), `MC` 92% (97%); the survey read the original's rings at 33%, 13% and 90% (a
  different height rule, the notes do not give the lane's), and `MB`'s way up is the narrowest of the three
  either way.

**What moved** (each for the owner to know):

- **`MC`'s three marker places** (the build lane's log, original ground to new, each place twice): (21, -1144)
  149.59 to 144.41 m, 5.17 m lower, on 18.7 degrees (the original's 33.0); (655, -1840) 198.73 to 197.60 m,
  1.13 m lower, on 20.9 degrees (36.6); **(-1145, -1649) 0.54 m up on 19.6 degrees, now no ground at all**:
  the log reads "new none". The orchestrator reads that marker as now on the floor off the sheet. The check
  counts all six markers over the sheet and "drops one by at most 5.171 m, the remade ground under one at most
  20.9 degrees"; **20.9 is over the recipe's 20 degree rule**, and the notes do not say why it is allowed.
- **The tops' extent**: the level tops are 8 to 21% larger (above), `MA`'s two parts as against the survey's
  four.
- **The skirts' steepness**: the faces are steeper on `MB` and `MC` (above).
- Nothing else is placed over the sheets: the check reads 0 structures over any of them, and 0 markers or
  spawns over `MA` and `MB`. **Ways up**: none made, none taken away. The survey's relief round the sheets was
  not re-read for this group.

**Built and checked.** The UV pass on the three (`world_uv_unwrap.py`: metres per tile at the median from
20.13, 20.13 and 17.43 to 16.001, 16.001 and 16.0; 3 packages, all checked), the sidecars (3 packages
"generated and audited"), `world-sheet-check --outline new --markers` **exit 0 and 3 of 3 placements on
iva1scn1**: border samples seated 3,446.8 of 3,447 m (`MA`), 7,234.1 m (`MB`) and 9,409.0 m (`MC`), none
joined or failing, none outside the sheets' footprints, deepest 0.000 m under the ground, the highest 245.45,
352.36 and 269.19 m (the originals'), the new covering 96.0%, 98.0% and 98.2% of each footprint; the control
(no masks) moves the ground under the border by at least 48.00, 46.95 and 67.30 m. Packages
`<imports-share>\remake\world\world-remake-3\iva1\lods-1\packages` (3 folders, 12 files, SHA-256
in `lods-1-sha.txt` and verified on the share by the evidence lane; the folders are named as the carve's are,
`tl1ivama-b7c018c1b6aebcb3`, `tl1ivamb-b8f831e9c5d8a2b3`, `tl1ivamc-6ef0b5f8309dc524`: the same geometry key;
scratch copy `<lane-scratch>\world-remake-3\e-iva1\lods-1\packages`; the packages before the UV pass
`<lane-scratch>\world-remake-3\iva1\port-1\packages`).

**In the client** (build `p25-11-b773fd79`, the launcher's environment of the dry run, the new packages
leading the roots, from the evidence lane's scratch copy; the Catapult, `--mech catapult`, the launcher's
request; this PC's RTX 3090): the client reads 13 packages and 5 placements, draws the 3 sheets remade and in
the self-test draws 236,523 remade faces where it drew 515,297 with the carve (the mountains 227,116 against
505,890); the carve's same-key packages in the second root are "not read".

- `sheet-stand` **passes**: over 28,896 points of the drawn sheets, every 16 m, the support is the drawn
  surface at all 28,896 (largest difference 0.00 cm, where the original's surface stood up to 50.0 m above
  it); dropped on the drawn surface 18.1 m under the original's it lands and stands.
- `sheet-climb` **passes**: of the 12 greatest climbs of three metres, 0 stopped short (26 of 104 bearings
  onto the sheets meet ground steeper than 45 degrees within 20 m of the border); walked up 83.0 m over 160 m
  (steepest 4 m step 34.3 degrees), 0 walls, 0 landings; the share of each sheet's upward surface a Mech's
  feet meet as ground is `MA` 52% (the original's 56%), `MB` 60% (59%), `MC` 97% (98%). **It walked 83 m up,
  not to a cap.**
- **`sheet-jump` fails on all three caps, and it fails the same way with the carve.** The Catapult's jets are
  spent at 10.0 s in every run. `MA`: at most 257.5 m up, the nearest 33.8 m off the top in the air, down on
  the sheet at 151.8 m, 46.9 m off the top (3 landings, 0 hard); today's carve 257.2 m, 41.7 m off, down at
  140.5 m, 41.6 m off. `MB`: 270.2 m up, 236.0 m off the top, down on the relief, 1 hard landing; the carve
  270.2 m, 266.0 m off. `MC`: 270.2 m up, 344.0 m off the top, down on the relief, 1 hard landing; the carve
  270.2 m, 338.0 m off. The evidence lane reads it as the jets topping out near 270 m, short of what the caps
  want; the orchestrator adds that the caps want 257 to 364 m of flight. **The probe is the Catapult's;
  whether the scene's Timber Wolf reaches a cap was not tested.**
- **`sheet-ai` fails, and it fails the same way with the carve.** The probe picks `MC` (938 samples of 4 m,
  the carve's 941): an enemy AI Mech set 650 m from the player, who stands on its top 269.2 m up, came within
  650 m in 60.0 s and never onto the sheet (0 ticks on it); with the carve it was set 1,273 m away and came
  within 1,273 m. Nothing in the logs says why the enemy never closed in, or why the probe set it 650 m away
  on one build and 1,273 m on the other.
- **No probe walked a Mech to a cap**: the ways up are the build lane's raster walk only.
- The **self-test passes** with both builds (182 steps, "selftest: ok"), **with the same fingerprint,
  0x4292fb9e1c90ea5a** (tra's section found its fingerprint changed by its packages; this group's does not).
  The 960's runs read one fingerprint at each stand point across all five variants too.
- A shading review from fixed cameras ran on the carve and the new (both runs passed: 26 pictures on the
  carve, 35 on the new).

**The GTX 960** (the mesh lane's client `mesh-9.exe`, 1920 by 1080, a warm run of 8 s and two runs of 20 s a
variant, 1,200 frames a run, through the R2's lock; `...\r-iva1\logs\summary-iva1-mb.md` and
`summary-iva1-gap.md`). **A caveat on the client.** The orchestrator's note of 10:44 (the look lane's finding)
is that `mesh-9.exe` is older than `main`: since it was built `MERCS_ROCK_FORM=one` and
`MERCS_PATCH_FORM=plain` became defaults, and in sig2's corridor the look costs 2.36 ms with the current
client against 3.13 ms with `mesh-9.exe`. So the look's share below is the older client's and **likely
overstated**; the new-against-carve comparison with the look off is not affected by that. The roots are the
launcher's three (`01-sig2`, `02-l12`, `03-l11`), `02-l12` replaced by a copy with the three new packages for
the new. Two stand points, the Catapult standing: **`iva1-mb`** at (850, 500) on the floor, 39 m south of
`MB`'s south border (the relief ground about 0 m, feet 3.0 m), and **`iva1-gap`** at (-1400, -900) between
`MA` and `MC` (the relief 7.7 to 9.2 m, feet 10.5 m), each turning slowly. Variants: the carve (O); the new
(N); the new with `MERCS_MOUNTAIN_LOOK=off` (NOFF); the new with `MERCS_SHEET_COVER=off` (NCOV); and the
control, the carve with the look off (OOFF).

| Stood, the variant | GPU busy | Frame median | `world: fans` |
| --- | --- | --- | --- |
| `iva1-mb`, the carve | 9.09 ms | 16.70 ms | 2.28 ms |
| `iva1-mb`, the new | 10.83 (+1.74) | 18.40 (+1.70) | 4.01 (+1.73) |
| `iva1-mb`, the new, look off | 8.74 (-0.36) | 16.90 (+0.20) | 1.95 (-0.33) |
| `iva1-mb`, the new, cover off | 8.71 | 16.90 | 1.90 |
| `iva1-mb`, the carve, look off | 9.10 (+0.01) | 16.70 | 2.28 |
| `iva1-gap`, the carve | 8.50 | 14.20 | 0.52 |
| `iva1-gap`, the new | 9.35 (+0.85) | 15.30 (+1.10) | 1.40 (+0.88) |
| `iva1-gap`, the new, look off | 8.46 (-0.04) | 14.30 (+0.10) | 0.52 (+0.00) |
| `iva1-gap`, the new, cover off | 8.48 | 14.30 | 0.50 |
| `iva1-gap`, the carve, look off | 8.50 (-0.00) | 14.30 | 0.52 |

The differences are against the carve. **The new costs more than the carve with the look on and about the same
with it off**: +1.74 and +0.85 ms of GPU with the look on, -0.36 and -0.04 ms with it off (the frame +0.20 and
+0.10), on 55% fewer triangles. The look costs 2.09 ms of GPU at `iva1-mb` and 0.89 at `iva1-gap` on the new
sheets (the frame 1.50 and 1.00; the cover's lever takes off 2.12 and 0.87); the control equals the carve, as
it should (the carve takes no look). The two runs of a variant lie within 0.06 ms of each other in the tables
(the orchestrator's note says 0.05). The summaries' other rows that move by more than 0.1 ms are `frame span`
and `sum of rows`, which follow the GPU busy time. The brief names the cheaper look as the answer to the
look's cost; no run of it on these mountains exists. **Not looked at: a frame**, whether the mountain fills
the view at either point, and nothing was looked at from a Mech's seat.

**Stills** (row one is what he flies now, the carve): the build lane's contact sheet, today's carve above and
the new below, nine cameras,
`<imports-share>\remake\world\world-remake-3\iva1\review\iva1-f1-rows.jpg`, with
`...\iva1\review\preview-f1.jpg` and the three plan views `above-f1-tl1ivama.png`, `above-f1-tl1ivamb.png` and
`above-f1-tl1ivamc.png`; the carve from the survey's cameras `...\iva1\renders\now\iva1scn1-now\` (the floor
views of `MA`, `MB`, `MC` and the gap, the two high views, `MB`'s cap, `MC`'s marker place, a material wall)
and the trial `...\iva1\renders\take-f1\iva1scn1-f1\`; the evidence lane's contact sheets
`...\iva1\review\e-iva1-1\iva1-a.jpg` (the floor views of `MB`, `MC`, `MA`), `iva1-b.jpg` (`MB` west, the gap,
`MC`'s marker place), `iva1-c.jpg` (`MB`'s cap from high up), `iva1-d.jpg` (`MC`'s cap along, `MA`'s neck
north and south) and `iva1-e.jpg` (the foot of each way up), from `...\iva1\renders\iva1-1\iva1scn1-now6\` and
`iva1scn1-take\`. The survey's plan pictures (2.5 m a pixel, +z up):
`<lane-scratch>\world-remake-3\s-iva\survey\iva1\plan-zones.png`, `plan-height.png`, `plan-slope.png` and
`plan-iva1scn1.png`. The orchestrator looked at the build lane's sheet at 10:13: ice rock with detail where
the carve is flat tiled facets, the rims rounding to level tops, **the skirts the original's massing
smoothed** (the lane: larger ridges ate the tops); and at the evidence lane's `iva1-e.jpg` at 10:26: no lip or
gap at any foot, and **`MA`'s foot drawn with tan stains and a white haze where rock meets snow**. I looked at
neither.

**Not measured**: his flight client (the 960 ran `mesh-9.exe`, the probes build `p25-11-b773fd79`); the Mac; a
flight; **a Mech walked to a cap** (the ways up are a raster walk; the jump probe's Catapult cannot reach 270
m on either version); the scene's own player Mech (the Timber Wolf, by the survey) on the climb or the jump;
an AI Mech on a skirt or a cap (the AI probe's enemy never closed); a frame on the 960, and more than two
stand points; the look off or the cover off in a still; the cheaper look on these mountains; the relief round
the sheets (the survey read it from 8-bit pictures, 1.5 m a grey level at strength 20 and 3.8 at the cap, and
found it zero under the sheets); what the tan stains and haze at `MA`'s foot are; why 20.9 degrees at (655,
-1840) passes the markers' rule; sight lines from a Mech's eye on a skirt; Classic and a net game (the earlier
sections say they keep the archive's ground for remade scenes; not tested for iva1); the full archive suites
(they wait for his word).

## lut3scn1, lut4scn1 and lut6scn1's valley (2026-12-06, `fleet/wr3-lut`, the world remake uplift's unattended night)

The valley's two sides, `TL1LUTRA` (west) and `TL1LUTRB` (east), placed the same way in lut3scn1, lut4scn1 and
lut6scn1 and in no other scene, made anew by the mountain kind. The floor strip `TL1LUTRC` stays the archive's.
**Built and checked, unattended; not a default, and nothing in this section is the owner's answer.** He was
asleep: no word of his exists for this group, so the look was chosen by the night's rules (below) and the review
asks him. The three scenes are in `world_assets::REMADE_SCENES` already, drawing the October carve (1,032,716
triangles each); the new packages would replace the carve's in any flight whose roots hold them ahead of the
carve's, and **no flight's roots hold them yet**. Branch `fleet/wr3-lut`: `3ea44e0f` and `b4d5508c` (a border in
the air, sheets grown alone), `e877dbcb` and `7a67f5d8` (the base, kept forms, the meander), `3bdec7ca` and
`ac66078f` (the east side's options), `de759e61` (the recipe); the tools merged into the round's branch
`fleet/world-remake-3` as `ecb4b611` and the recipe as `4173d121`. Four build lanes (`lutw`, `lutw2`, `lute`,
`lutf`) made it in trials and the evidence lane ran the chain and the client; the 960 lane's table is in its own
section below. Sources: the survey `<lane-notes>\world-remake-2-survey-lut-valley.md`,
the designs `notes\wr3-lutw-brief.md`, `wr3-lutw2-brief.md`, `wr3-lute-brief.md` and `wr3-lutf-brief.md`, the build
lanes' notes `notes\wr3-lutw.md` (one section a lane) and their logs and measures
(`<lane-scratch>\world-remake-3\lut\logs\` and `...\lut\final-1\measures.txt`; the last lane's report was
sent to the orchestrator and is not among the files, so its figures here are from those measures and logs and from
the orchestrator's notes), the evidence lane's `notes\wr3-e-lut.md` and logs
(`<lane-scratch>\world-remake-3\e-lut\logs\`), the 960 lane's `notes\wr3-r-lut.md`, and the orchestrator's
`notes\world-remake-3.md`.

**What the sheets are** (the survey; seven things differ from what the plan
design plan says or leaves out. Its dimensions hold: 1.1 by 4.5 km and 3.5 by
4.5 km, tops 354.74 and 340.01 m, the same placement in three scenes):

- **The valley is a cut block, open in the air on three sides.** 18.2 km of border ends in the air (6,745 m of
  `TL1LUTRA`'s, 11,462 m of `TL1LUTRB`'s, once the T-junction cracks inside the sheets are taken off; the
  orchestrator checked these and the feet of 4,534 and 4,535 m at 08:27): `TL1LUTRA`'s west border at 212 to 355
  m, through the west peak's summit, `TL1LUTRB`'s east border, 4.53 km dead straight at 97.24 m, and the north and
  south ends, cut from the floor up to 207 and 285 m. The relief is zero under the sheets and within 8 m of
  zero for 25 m outside, so the block stands 90 to 320 m over the ground round it with no faces on its outer
  sides. Only the two feet along the floor (4.53 km each) join anything.
- **The "plateau 50 to 100 m up" is one level sheet at 97.24 m and it is behind the ridge**: 841 ha, more than
  half of `TL1LUTRB`, 1.6 to 3.5 km east of the floor, with lut4scn1's town on it. Between it and the valley
  stand a ridge with two dead-level tops (206.68 m north, 200.64 m south, 34 and 41 ha) and one butte (340.01 m,
  a level cap of 0.96 ha, no way up at 40 or 45 degrees). West of the ridge the ground is benches (30 to 37 m, a
  ramp to 65 m, a step to 119 m, a bench at 119 to 141 m).
- **The west side has no plateau at 100 to 150 m and its pyramids are not on its slopes.** It is a staircase:
  bank to 30 m, terrace at 30 to 37 m, ramp to 66 m, step to 104 m, shoulder to 120 m, one bench at 120 to 128 m
  (124 ha), then a slope of 19 to 38 degrees to the border. Three pyramids stand on that bench and five more on
  the east side's; all eight are 23 to 37 m tall and end in a point. The two sides are one west-east section
  drawn along 4.5 km with forms set on it.
- **"61 buildings in lut4" is 61 structures, 48 of them buildings**, a town on the east plateau 1.8 to 2.1 km
  east of the floor. The rest: four dead Mechs (in all three scenes), six parts of two wrecked tanks, and three
  aircraft placed 199 m over the south ridge. lut3 and lut6 hold the four dead Mechs only.
- **The floor is 35 m wide, not 115.** `TL1LUTRC`'s box is 115 m across because the strip wanders; the strip is
  8 to 80 m wide, median 35 m, between banks 30 m high. On west-east lines from a Mech's eye on it the banks hide
  everything behind them but the butte's top.
- **Three ring walls on the west ramp that no document names**: 100 to 135 m across, walls 1 to 9 m high; lut3 and
  lut6 place two markers and a spawn in the middle of the north one. The middle one is closed all round by faces
  of 51 to 65 degrees: a walker cannot get in (0.88 ha).
- **The flown carve is L10's rebuild, not the one `lut4-valley.md` describes** (that is L8's, 644,663 triangles);
  `geometric-rollout.md` has L10's at 448,263 + 584,453 = 1,032,716, the plan's 1.03 M, and the client draws
  1,032,716 faces in each scene today (the evidence lane's log).

Where play is (the survey): lut3scn1 and lut6scn1 on the two sides, never on the floor (the west ramp and
terrace, the west step, the north ring's middle, a marker on the west bank at (-46, 135) 14.57 m up a face of 40.2
degrees, the east step); lut4scn1 in the trench (11 of 16 on the floor, a marker and spawn on the west bank at
(-70, -186), 20.05 m on 36 degrees, spawns on the east bank, terrace and step), none within 1.1 km of the town.
Every marker, spawn and structure of the three scenes is over one of the three sheets. The survey's own
unknowns: which spawn is the player's, whose lut4's 13 route segments are, whether an AI walks the banks, and
whether the player can reach or see an outer side.

**The kind, and why: the mountain kind, by the night's rules 1 and 2**
(design plan: a look with no owner to pick it is chosen by his decision for
the same form elsewhere, then by the nearest accepted look).

- **The floor `TL1LUTRC` stays the archive's** (flat, in the floor's plane, 11 of lut4's markers on it); each side
  is its own group seated on the floor. **Rule 2, the nearest accepted look** (a mountain on the floor).
- **Each side one group of the mountain kind, style `standard`. Rule 1, his standing decision** ("Mountains,
  ranges | the mountain kind, `crags` where the faces are steep | out1, the four ranges"). The ranges' own measure
  put `crags` on the two ranges whose ground lay under 40 degrees on 69% and 64% of their area and `standard`
  where it was 82% to 94% (*The other four maps' ranges*, above); the build's line reads this valley's original
  ground under 40 degrees on 0.962 (west) and 0.987 (east), so `standard`. The plan's likely kinds (mesa or butte
  for the plateaus, `crags` for the peaks) were not taken. The survey's table: a mesa's plateau is ground a wall
  holds up, and these benches are held by slopes of 8 to 21 degrees; for the ridge tops, mesa and butte make walls
  past 70 degrees where both tops are walked up faces of 25 to 35 degrees.
- **A border that ends in the air keeps its height and a plain back dives behind it under the relief. Rule 1, his
  standing decision for a wall with nothing behind it** (mcc, sig2: "a plain back that dives"). No tableland was
  added: the block's own ground runs to the border.
- **The benches made to wander (`meander`).** Chosen on his verdict on the carve's kept outlines, on checklist 23
  (the plan, *What "the full uplift" means*): "much too angular and sharp ... create something new from the base
  assets rather than simply applying a modifier". The benches ran straight for 4.5 km in the first trial, and the
  south half's nearly so in the second.
- **The three rings kept as rings, rounded.** The lut maps are a cratered world (lut1's ring was made a crater,
  "Fill", in *lut1, lut2 and lut5's craters*, above); the kept form is smoothed round its middle so an octagon's
  corners go and its wall stays a wall.
- **The town's ground held to the centimetre**, and no way up made or taken away on purpose (what the measures show
  changed is under *What moved*). The markers follow the recipe's rule (20 degrees within 12 m).
- His stage-3 word on the pyramids, from the plan (*2. lut3, lut4 and lut6's valley*): "the pyramids that
  currently exist there are much too simple to build upon reliably so we need to overhaul them". The eight
  pyramids here are not a kind of their own: they come out of the one field as the mountain kind reads them,
  rounded hills with spurs (the brief's choice for the night; nothing in the notes says he has seen it).

**What the builder learned** (`tools/remake/terrain_synth/build.py` and `mountain.py`; each new option is off
unless a group or the recipe names it):

- **`alone`** (the recipe's; `alone_groups`, `3ea44e0f`). Sheets named in it are each a group of their own whatever
  their borders say, so the two sides, which join one floor strip along their feet, are grown separately. **A
  wart left as it is**: the recipe must be built with `--only TL1LUTRA,TL1LUTRB`, since without it the floor in
  `alone` is built as a third group and the summary line divides by its zero volume.
- **`air`** (a group's; `air_of`, `air_cliff`, `air_marks`, `mountain.carried`, `3ea44e0f`; `others_of`,
  `b4d5508c`; `crease`, `7a67f5d8`). The border's stretches that stand more than 1 m over the floor are read from
  the rasterised footprint, so a crack inside a sheet is no border. The original's ground is carried 120 m past
  them for the kind to grow over, the edge keeps its height, and an 80 degree plain back dives to a foot under
  the floor, in strips the package names `beyond`. `others_of` keeps the band and the back off another sheet's
  footprint: the first trial's back stood over `TL1LUTRC` (the floor reaches 2.7 m past `TL1LUTRA`'s south end) and
  the check failed "ground under a structure rises 1.308 m". `crease` 1.5 m (west) and 2 m (east) puts points on
  the open edges, so the mesh holds the crease.
- **`base`** (a group's; `based`, `crags_on_base`, `summit_held`, `e877dbcb`, `7a67f5d8`). The original's heights are
  split into a base (blurred 150 m) and the relief over it; the ridges, spurs, swell and the crags' rule are sized
  by that relief, a quarter of it where the ground lies under its base. The first trial sized them by height over
  the floor, which on a bench at 120 m is noise, and the rain then filled its hollows level: ground under 10
  degrees fell from 265 to 130 ha (the orchestrator's note and the second brief). `rain_least` became a parameter at the
  value it always had (0.01); the recipe sets 0.003.
- **`keep_forms`** (a group's; `forms_kept`, `form_rounded`; `round` `3bdec7ca`). Discs where the original less its
  base is kept at full height, softened a few metres and eased out over 20 m. `round` 40 smooths the kept form
  round the disc's middle along the bearing (the first trials kept the rings' hexagon and octagon in outline).
- **`meander`** (a group's; `meander_of`, `meander_second`, `3bdec7ca`). The original's heights are read through
  a slow warp of the plan, 55 m at 800 m wavelength with a second wave of 20 m at 300 m, falling to nothing within
  12 m of every marker, spawn, structure, kept disc and the border and whole from 132 m out (`still` 12 m, `fall`
  120 m). A fall of 60 folded the map (least Jacobian -0.34); 120 gives 0.34 on the east and 0.47 on the west
  (`lute`'s note).
- **`hold_level`, `level_least`, `masked`** (the east's; `held_level`, `least_of`, `masked_blur`, `3bdec7ca`). The
  original's ground is held whole within 60 m of what stands on level ground, easing out over 20 m (the town).
  `level_least` 0.2 m is the plateau's breath of roughness where the original lies within 0.5 degrees of level.
  `masked` blurs the base over the footprint alone: the air's level border at 97 m read the floor past it, and 300
  m of the plateau were sized as relief.
- **`walk_blur`** (a parameter, 6 m as it always was; `ac66078f`). The walk map's 6 m blur read a bank lip 6 to 10 m
  across as walked and capped it at 35.5 degrees; at 2 m on the east the original's 325 m wall shut 230 m (105 m at
  6 m).

Tests: 31 at `3ea44e0f`'s end, 36 at `7a67f5d8`, 42 at `ac66078f`, 48 on the merged round (the orchestrator's note);
each commit's quick regression 12 the same, 0 differ, 0 failed; on the round's branch with all lanes' tools the
finished groups (tra's, iva1's, the valley's two) build the same bytes (11:33: "2 the same, 0 differ, 0 failed"
for the valley).

**The recipe** `tools/remake/world_detail/lutv-anew.json` (its `about` says it was built unattended and is not a
default): the ranges' `standard` style with the settings the trials found, each side as its own group.
`TL1LUTRA`: `air` depth 50 m (the lowest ground the check's cap gives within 150 m outside the open borders was
-28.3 m, lut6scn1's south-west corner, plus 20 m), `crease` 1.5, `hold` with `hold_fall` 8 m, `under` (never over the
original's, `reach` 0, `drop` 0.03), `base`, `meander` as above, `keep_forms` for the three rings (at (-333, 477)
r 60, (-275, -45) r 75 and (-228, -751) r 68, each `round` 40), gentle rain (0.3 drops a node, capacity 2), a narrow
foot (16 m), `walk_cap` and `spur_cap` 35.5 and `walk_slope` 34 where the original was walked; mesh on a 1.5 m
cell, tolerance 0.3 m, 110,000 corners at most. `TL1LUTRB`: `air` depth 71 m (-51.0 m at (3578, -2435), lut6scn1,
149 m out, plus 20), `crease` 2, `hold_level`, `base` with `masked`, `level_least` 0.2 and `form_soften` 0.5,
`walk_blur` 2, three `keep_forms` discs on the bank's 44 degree lip at x 70 (z -400, -296, -192, r 60), mesh on a
2 m cell, 140,000 corners. Both: `uv_tile_m` 16, `material` "most" (`TL1LUTRA` has two materials of one image,
`LUT3GRO1`), markers 12 m, fall 14, 20 degrees.

The lanes' trials, each the next lane's start, with what the orchestrator saw (from `notes\world-remake-3.md`):
`lutw` t15b (west, 1.5 m, 178,077 triangles) was a natural rocky hillside from a Mech's eye and from above a field of
round flat-floored pans, the benches straight, the rings gone, the bank walkable its whole length, the peak a dome
at 337 m, worst node 7.48 m off; `lutw2` b15c (218,075 triangles) brought back the benches' breath (228 ha under 10
degrees), the bank's gate (96% of rows past 40 north of z 399), the peak (-2.3%) and the dead Mechs' ground
(0.03 m under); `lute` e2b (east, 2 m, 277,308 triangles, built here in 187 s) a wandering staircase of benches, a
ragged ridge, the town on clean level ground; `lutf` made the pair from one file, the west with `round` 40 and the east's
meander (nothing it met before broke) and built both twice (350 s here, final-1: 161 s west, 186 s east; the second
build started at 11:20 and every `model.glb` and `remake.json` is the same bytes by `cmp`,
`lut\final-1\rerun-same.txt`).

| Sheet | Style | Triangles (the carve) | Cell, corners | The check's highest corner (the original) |
| --- | --- | ---: | --- | ---: |
| `TL1LUTRA` | standard | 218,075 (448,263) | 1.5 m, 110,000 | 349.88 m (354.74) |
| `TL1LUTRB` | standard | 277,308 (584,453) | 2 m, 140,000 | 344.08 m (340.01) |

495,383 triangles for the two against the carve's 1,032,716: 48.0% of it. With the level-of-detail sidecars:
`TL1LUTRA` 218,075 to 200,947 to 163,039 and `TL1LUTRB` 277,308 to 258,350 to 220,678.

**The measures against the original** (lutf's `final-1\measures.txt`, the packages' own bytes; hectares in plan
unless said; the walk is the survey's, 2.5 m cells, a face under the limit and a step no steeper, not the
simulation).

*West, `TL1LUTRA`.*

- **Slope bands** under 10, 10 to 20, 20 to 40, 40 to 55, over 55 degrees, the original against the new inside the
  original's footprint: 265.1, 87.6, 120.4, 9.5, 3.8 against 228.4, 113.9, 117.9, 17.6, 7.8. Under 10 degrees is
  86% of the original's (the brief asked three quarters); under 20 degrees 70.4% of the footprint against 72.5%.
  Outside the footprint the plain back adds 31.8 ha, all over 55 degrees.
- **Walk**: every landform reached on the original is reached on the new, at 40 and at 45 degrees. The west crest
  slope's reached ground falls from 95.1 to 78.4 ha at 40 degrees (82.8 at 45), the west peak's from 6.8 to 6.3 ha;
  the three pyramids and the benches are within 1 ha of the original.
- **The west bank, the gate.** Under 40 degrees the new is open on 1,845 m in 4 stretches against the original's 840
  m (2.20 times; open on both 810 m of the original's 840). North of z 399, where the original is 46 to 51 degrees
  for 1.8 km, 96% of the new rows are past 40 (the original 100%), the median steepest cell 54 degrees (51).
  **Under 45 degrees the new is open on 1,995 m against the original's 2,710 m** (0.74 times).
- **The three rings**: reached ground in the middle ring rises from 0.3 to 1.4 ha at 40 degrees, so its inside, closed
  to a walker in the original (the survey: 0.88 ha), is now reached; the north and south rings are 1.0 and 1.1 ha
  reached as before.
- **The west peak** is 346.68 m on the 2.5 m raster (-2.3% of 354.74; the original 354.17 on the same raster), the
  package's highest corner 349.88 m. The build's own summary line reads the summit as 370.6 m (the original 354.1)
  and the highest ground walked to as 323 m up (354); the notes do not say what ground that line counts (the back
  is in the field), and the check's 349.88 m is the package's.
- **Closed hollows** (deeper than 0.5 m): 5.3 ha in 17 hollows of 0.1 ha or more, the largest 0.91 ha, deepest
  3.6 m, 14 of them on the west upper bench (the original 2.5 ha in 3, the largest 1.75 ha, deepest 5.6 m).
- **The mesh against the field**: east of x -600 (where lut3 and lut6 play) worst 0.48 m, 99% under 0.25 m; west of it
  worst 7.71 m, on the back (on the original footprint 1.45 m). The budget ends the meshing before the tolerance does.
- Markers: below. Dead Mechs `S_1DEADA` to `C` and their stubs: the ground moves 0.029 to 0.031 m.

*East, `TL1LUTRB`.*

- **Slope bands** (same order): 1,269.6, 179.0, 107.7, 14.5, 4.7 against 1,210.7, 221.5, 124.8, 13.5, 4.2. Under 10
  degrees is 95.4% of the original's (the brief's floor 75%); under 20 degrees 91.0% against 91.9%. The back
  outside the footprint adds 35.4 ha, all over 55 degrees.
- **Walk**: every landform reached on the original is reached on the new and nothing is newly reached. Both passes
  are crossed from the middle bench to the back slope. The butte's cap (1.00 ha within 2 m of 340.01 m in the
  original) is reached on neither. The ridge tops, below.
- **The east bank.** Under 40 degrees the new is open on 4,290 m in 4 stretches against 4,195 m in 2; the
  original's wall at z -474 to -139 (325 m) is shut on the new along 230 m of those; the new has 280 m of rows shut
  in all (the original 325). Under 45 degrees the original is open everywhere and the new shuts 52 m.
- **The tops.** Butte 343.46 m (+1.0% of 340.01; the package's highest corner 344.08), ridge north 217.04 m (+5.0%
  of 206.68), ridge south 210.80 m (+5.1% of 200.64). **The ridge tops are no longer level**: ground within 2 m of the
  top is 0.04 and 0.05 ha, where the original had 35.45 and 42.48 ha within 2 m of its level tops. The ridges'
  reached ground is 80.8 to 79.7 ha (north) and 69.2 to 71.2 ha (south) at 40 degrees.
- **The passes**, saddle and the width of the gap 2 m and 10 m over it: north 162.6 m and 30 and 50 m wide in the
  original, 164.3 m at (1013, 170) and 53 and 81 m on the new; south 157.7 m, 30 and 49 m, new 158.5 m, 35 and 60
  m. The survey's own readings of the original are 27 and 42 m (north) and 28 and 46 m (south): the lanes' rule
  gives different widths and the notes do not reconcile them. Either way the new passes are wider.
- **The plateau** is not dead level: the zone (the survey's landform on the new footprint) stands 95.94 to 109.06 m
  where the original is 97.24 m, 22% of it within 1 cm of that; more than 200 m inside its edges 96.93 to 97.35 m,
  slope 99% under 0.38 degrees; the town's box 96.70 to 97.61 m, 82% within 1 cm. The notes do not say where the
  zone's 109 m and its slope of up to 66.6 degrees are. It took 19,995 of the 140,000 corners (23.8 a hectare).
- **Closed hollows**: 9.9 ha in 24 hollows of 0.1 ha or more, where the original has none. The log names the four
  largest: 1.12 ha on ridge S (3.5 m deep), 0.76 ha and 0.75 ha on the east plateau (1.0 and 1.2 m deep), 0.69 ha
  on ridge S (2.6 m deep). The orchestrator's note and the review brief say "on the east ridge"; the log puts two
  of the four on the plateau, and the full list of 24 was not written down. `lutf`'s one try by parameters alone
  (less rain and a smaller least load, on a 4 m build) made them worse (24 hollows, 11.0 ha, to 4.9 m deep,
  against 13 and 5.8 ha at 4 m without it), so e2b's rain was kept. A drain step in the tool is not built.
- **The mesh against the field**: where play is and a walker goes, worst 1.05 m (99.9% under 0.31 m); ridge and
  butte 2.20 m; back slope 0.66; plateau 0.33; the air's back 2.01 m.

**What moved** (each for the owner to know; the check's `--markers` file, original to remade):

- **The west bank marker at (-46, 135)** (lut3scn1 and lut6scn1): 14.57 to 6.76 m, **7.81 m lower**, the face 40.2
  degrees to 20.1. **lut4scn1's marker and spawn at (-70, -186)**: 20.05 to 15.61 m, **4.44 m lower**, 36.0 to 20.5
  degrees. Both slopes are 0.1 and 0.5 degrees over the recipe's 20 degree rule; the notes do not say why the check
  allows it (iva1's section has the same).
- Other points over 0.5 m: west (lut3, lut6) (-386, -713) marker and spawn 1.09 m lower; lut3's spawn at (-247, 559)
  0.88 m lower; (-279, -579) 0.64 m higher. East: the spawn at (533, -24) 1.70 m lower (lut3, lut6), (573, -179)
  2.32 m lower (lut4), (15, -271) 0.59 m lower on 20.6 degrees (17.8) (lut4), lut6's (551, -110) 2.06 m lower and
  (551, -210) 0.87 m higher on 17.6 degrees (11.6). The markers and spawns over the sheet are 14, 2 and 13 on the
  west and 5, 3 and 5 on the east (lut3, lut4, lut6).
- **The structures' ground**: the dead Mechs 0.031 m at most (west) and 0.009 m (`S_1DEADD`, east); the town's 90 rows
  rise 0.000 m and drop 0.010 m at most; the two tanks' parts rise 0.004 m and drop 0.015 m at most; the aircraft's
  ground drops 0.010 m (their lowest corners are 399.61 m over a ridge top now 10.2 m higher).
- **The banks' gates**: the west bank is open to a walker along 1,845 m where the original's was 840 m (and 715 m
  less open at the 45 degree limit); the east bank's 325 m wall is shut along 230 m.
- **The ridge tops** are 5% higher and ragged where they were level; the butte 1% higher and a twin peak from a
  Mech's eye (the orchestrator on e2b and the evidence lane on `town-to-butte`).
- **The rings** are round and the middle one is reached (above). The evidence lane's reading of the stills: rings
  N and M are "low flat scree mounds (a few metres high) where the carve had tall rounded hills".
- **The passes** are 53 and 35 m wide at 2 m over the saddle (30 before, by the lane's rule).
- Nothing placed was moved; no way up was made or taken away on purpose.

**Built and checked.** The UV pass on the two (`world_uv_unwrap.py`, Blender 5.2.1 headless, 19 s, both checked), the
sidecars (2 packages generated and audited), `world-sheet-check --outline new --markers` **exit 0 on lut3scn1,
lut4scn1 and lut6scn1, 3 of 3 placements each** (both sides and the survey's identity package of `TL1LUTRC`, which the
client refuses as a package, so the floor is the archive's there and the share's folder holds the two sides only).
The check reads, for each of the sheets: border seated 4,529.9 m (west, of 11,728 m) and 4,538.9 m (east, of
16,334 m), none failing and none outside the footprints, deepest 0.000 m under the ground, 7 and 19 `beyond` regions
(7,197.7 and 11,795.0 m of border dived under the relief), covering 99.8% and 99.9% of the footprints. Packages
`<imports-share>\remake\world\world-remake-3\lut\lods-1\packages` (`tl1lutra-ef34667a2c37e325`,
`tl1lutrb-2f701e7beed6ac0f`; 8 files, SHA-256 in `lods-1-sha.txt`, verified on the share by the evidence lane; the
checks beside it in `lut\check-1\`; the build lane's own `lut\final-1\packages` before the UV pass and the sidecars,
on scratch `<lane-scratch>\world-remake-3\lut\final-1\packages`).

**In the client** (build `p25-11-b773fd79`, the launcher's environment of the dry run, the new packages leading
the roots; the Catapult, the launcher's `requestedMech` for all three scenes; this PC): "2 drawn blocks remade";
the self-test and probes draw 495,383 faces on all three scenes where the carve draws 1,032,716 (537,333 fewer).
The client reads a second package of the same key from `l12\lods-20261021` and does not read it. The sheet
collision is 495,383 remade triangles in 192 targets of at most 3,408.

- `sheet-stand` **passes** on all three: 82,917 (lut3scn1), 82,913 (lut4scn1) and 82,945 (lut6scn1) points, the support
  the drawn surface, largest difference 0.00, 0.00 and 0.48 cm.
- `sheet-climb` **passes** on all three ("walked up 36.0 m over 160 m, steepest 4 m step 23.5 degrees", 0 walls, 0
  landings; 0 of the 12 greatest climbs stopped short). The share of upward surface a Mech's feet meet as ground is 90%
  on the west (the original's 98%) and 97% on the east (99%). **84 to 85 of 126 to 127 bearings onto the sheets now meet
  ground steeper than 45 degrees within 20 m of a border, where the carve has 2 of 126** (the evidence lane and the
  orchestrator: the plain backs). Today's carve passes on lut3scn1 and lut6scn1 and **fails on lut4scn1, "it never
  leaves the ground" on the walk down**; the new passes there.
- **`sheet-ai` fails on both scenes it was run on.** lut3scn1: "TL1LUTRB: an enemy AI Mech (actor 2) set 3239 m from
  the player, who stands on its top 341.6 m up, on its most ground: in 60.0 s it came within 3239 m, never onto the
  sheet"; the carve fails the same way (3,095 m), so it is the probe's doing, not the sheet's (the other three checks
  pass). **lut4scn1 fails on a line the carve does not reach**: the AI (actor 8) came within 2,928 m and was on the
  sheet 1,502 ticks, at most 0.0 m up it, its feet on the support (worst 0.00 m, passes), and then "over the sheet, the
  support under it is the drawn surface: worst 67.36 m; never under it (0 ticks more than 1 m under)". The carve fails
  there on "never onto the sheet" (2,564 m) and its surface check passes vacuously. **Nothing in the logs explains the
  67.36 m**: the probe prints no trace. The evidence lane's guess, untested, is that the AI walked where the sheet's
  drawn surface lies well under the floor (the plain back, "beyond" the footprints, which the check allows); the
  orchestrator reads it the same way (an AI on the relief over the back where it dives, to be checked in a flight).
  Neither tested it.
- The **self-test passes** on lut4scn1 with both builds, with a different fingerprint (the dressing's placement digest):
  `a524676d22928553` over 46,465 copies with the new, `d33c79ab3e54f79d` over 46,886 with the carve (the ground moved,
  so the scatter did).
- Stills (the evidence lane's reading; nobody else looked, and **I looked at none**): no hole, black sheet, seam or
  z-fighting at the banks' feet. The new banks are "much lower and rounder than the carve's wall": a dark-grey rock
  with pale flecks where the carve is a pale cracked slab, no stretch seen on the steep banks; the peak foot a rounded
  dark scree hill, not a pyramid; the east pyramids rougher and lower; the passes open; the town "identical to today's
  within what I can see", on flat ground with no mound, gap or buried foot. **A dark band** about 30 px tall at 1080p,
  mottled dark red-brown, along the whole width where the floor meets the east plateau's lip in `edge-east-on` (the
  carve has a pale grey scree band there): "textured ground, not sky, not the plain back; whether it is a lip, a step or a
  gap under the border is not settled by one still" (the orchestrator reads it as the back's top, unconfirmed). Also a
  hairline dark-red line along a pyramid's crest in `pyramid-w-foot` (one camera, unexplained), and in `butte-foot`
  a pale angular scree patch with sharp straight edges. The dead-tree trunks and a boulder in some frames are dressing.
  A shading review and the cheaper look were not run for this group.

**The GTX 960** (added by the orchestrator when lane `r-lut`'s table came in, after this section was
written; the current client `mercs-look-c923816d.exe`, its lever unset; two runs of 20 s a variant, within
0.1 ms; GPU busy ms, the carve to the new): lut3scn1's west ramp 9.10 to 12.22 (+3.12; the look off 8.86; the
cheaper look's candidates together 9.84); lut4scn1's trench 11.11 to 13.86 (+2.76; 11.18; 12.32); lut4scn1 by
the town 7.48 to 9.47 (+1.99; 6.57; 7.85). The new valley costs 2.0 to 3.1 ms more than the carve with the
look on, the dearest of the night, and no more than the carve with it off, on half the triangles. Not
attributed: `world: plumes and trails` rises from 0.52 to 1.59 ms in the trench. Table:
`<lane-notes>\wr3-r-lut.md`.

**Stills** (row one is what he flies now, the carve): the evidence lane's contact sheets, today's above the new
(brightened copies beside them, a diagnostic only), `...\world-remake-3\lut\review\e-lut-1\lut3scn1.jpg`, `lut4scn1.jpg`
and `lut6scn1.jpg` (with `lut3scn1-bright.jpg`, `lut4scn1-bright.jpg`, `lut6scn1-bright.jpg`), from
`<imports-share>\remake\world\world-remake-3\lut\renders\lut-1\` (`lut3scn1-take`, `lut4scn1-take`,
`lut6scn1-take`, `lut6scn1-now`) and the build lanes' stills of today's look (`...\lut\renders\lutw\lut3scn1-now`,
`...\lutw2\lut3scn1-now-high`, `...\lute\lut4scn1-now`). From above, the original's shape beside each trial at one
scale: `<imports-share>\remake\world\world-remake-3\lut\review\lutf-final-above.jpg` (the final),
`lute-e2b-above.jpg`, `lute-e2b-above-bank.jpg`, `lute-e2b-above-ridge.jpg`, `lute-e2b-above-butte-passes.jpg`,
`lutw2-b15c-above.jpg`, `lutw-t15b-above.jpg`, the rings with `round` `lute-rings-round.jpg` and the peak
`lutw2-peak-b15c-b15d.jpg`, all under that `review` folder. The survey's plan pictures (2.5 m a pixel, +z up) are
`<lane-scratch>\world-remake-2\lut-valley\survey\plan-zones.png`, `plan-height.png`, `plan-slope.png` and
`plan-lut3scn1.png`, `plan-lut4scn1.png`, `plan-lut6scn1.png`. The orchestrator looked at `lutw2-b15c-above.jpg`
(the pans gone, benches reading as benches, the bank a steep rocky slope, the pyramids softened hills, the crest
cragged) and at `lute-e2b-above.jpg` and `lute-e2b-lut4scn1.jpg` (a wandering staircase of benches, a ragged ridge,
the town on clean level ground); its notes carry no look at the final picture.

**Not measured**: his flight client (the probes ran build `p25-11-b773fd79`); a flight; the Mac; the scene's own
player Mech in each scene (the survey did not find which; every probe flew the Catapult); **a Mech or an AI walked
across the plain backs** (the `sheet-ai` line above); a walk of the east plateau's pans; whether the plain back shows
anywhere it should not (the open borders are judged from three or four stills); what the dark band at `edge-east-on`
is; the floor strip's join by a probe (`sheet-stand` says only the support is the drawn surface); the 89 degree
end wall over the north pass (the brief asked what stands there now: the notes do not say); the list of all 24 east
hollows; the relief round the block (the survey read it from 8-bit pictures, 1.5 m a grey level at strength 20 and
3.8 at the cap; the depths 50 and 71 m rest on a strip of 150 m outside the borders, where the survey's 100 to 500 m
strip reaches -232 m in lut6); sight lines along the valley; Classic and a net game (the earlier sections say they
keep the archive's ground for remade scenes; not tested for this valley); the full archive suites (they wait for
his word).

## mou1scn1 and rec1scn1's seven mountains (2026-12-06, `fleet/wr3-mnt`, the world remake uplift's unattended night)

Seven free-standing mountains: the five both scenes place, `TLAMNTNB`, `TLAMNTND`, `TLBMNTNJ`, `TLBMNTNK` and
`TMAMNTNA` (called `NB`, `ND`, `NJ`, `NK` and `NA` below), and rec1scn1's own `TLAMNTNC` and `TSBMNTNA` (`C` and
`TSB`), made anew by the mountain kind, one package a sheet, one package serving both scenes. **Built and checked,
unattended; not a default, and nothing in this section is the owner's answer.** He was asleep: no word of his
exists for this group, so the look was chosen by the night's rules (below) and the review asks him. **This is the
weakest group of the night** (the list is under *What moved*): `NJ` lost its stratified slab and its needles,
`NB`'s summit is 95.0 m against 105.0 and its north hollow reads nearly black, `NA` and `NB` are under 0.9 of
their volumes, `ND`'s seven small skirt hills are not found in the new, and the mesh's worst node is over 2 m off
its field on five of the seven. Both scenes are in `world_assets::REMADE_SCENES` already, drawing the October
carve for the five (142,258 triangles; `C` and `TSB` have no carve and draw the archive's 39 and 54 triangles);
the new packages would replace the carve's in any flight whose roots hold them ahead of the carve's, and **no
flight's roots hold them yet**. **`T_1DSHLD`, the dish's mountain, is not built** (its tilted table, its seam to a
dish that stays the archive's and the shaft under the station have no kind or check; no lane was launched): it
stays the carve in mou1scn1, and `notes\wr3-review-open.md` section 2 holds its open choices.

Branch `fleet/wr3-mnt`: `2670a637` (the recipe, the first take), `252716fd` (`NJ`'s mend), `2b78d7df` (the builder's
`notch` option and its tests), `5f27aae3` (`NB` names it); merged into the round's branch `fleet/world-remake-3` as
`dfa1e5b9`. Three build lanes made it (`mnt`, `mnt2`, `mnt3`), two evidence lanes ran the chain and the client
(`e-mnt` on the first take, `e-mnt2` on the final build). Sources: the survey
`<lane-notes>\wr3-survey-mou.md`, the designs `notes\wr3-mnt-brief.md`,
`wr3-mnt2-brief.md` and `wr3-mnt3-brief.md`, the build lanes' notes `notes\wr3-mnt.md` (`mnt`, `## mnt2`,
`## mnt3`) and their logs and measures (`<lane-scratch>\world-remake-3\mnt\logs\` and `...\mnt\sweep2\`; the
lanes' reports were sent to the orchestrator and are not among the files, so figures here are from those logs and
measures and from the orchestrator's notes), the evidence lanes' `notes\wr3-e-mnt.md` and `wr3-e-mnt2.md` (four
lines each) with their logs (`...\e-mnt\`, `...\e-mnt2\` and the probes' folders under
`<imports-share>\remake\world\world-remake-3\mnt\renders\`), and the orchestrator's
`notes\world-remake-3.md`.

**What the sheets are** (the survey; what the plan design plan had wrong or left
out; its figures hold: 1.3 by 1.6 km, 503, 410, 105, 252, 40 and 45 m, the carve's counts, except the sentence
about the crater):

- **`T_1DSHLD` is a closed shell with a tilted table, not a crater open to the floor.** 118 triangles, 15 of them a
  base cap at y 0; the table is one plane (12.75 degrees, 314 to 503 m) with the dish's 12-gon joined to the
  archive's dish and a 124 by 102 m hole under the station. It is not built; the survey's finding is the reason.
- **The five shared mountains stand in different places in the two scenes.** The same shape and height, no turn, but
  `NB`, `NJ` and `NA` are shifted by +561.96, +938.81 m between mou1 and rec1, `ND` by +1,355.3, +747.1 and `NK` by
  +1,064.4, +2,142.1; `C` (rec1 only) is turned 90 degrees. The floor's height under them is the same in both.
- **They are far steeper and taller than anything made anew.** Share of the faces over 45 degrees: `NJ` 72%, `NA`
  58%, `ND` 54%, `NB` 47%; under 40 degrees: 19, 23, 31 and 43%. The least under-40 share in an earlier group is
  57%. Only `NK` (98% under 40) and `C` (95%) are like the gentle hills. The tallest top made anew before was 122.8
  m; here 410, 252 m and the dish's 503.
- **Every mountain but `NJ` is walked up part way or wholly, and `NJ` not a metre.** From the floor, faces
  under 40 degrees, steps no steeper (the survey's 2.5 m raster): `ND` 28% to 206 m of 410, `NB` 64 of 103 m,
  `NA` 18 of 44 m, `NJ` **0 of 251 m** at either limit (its foot is 83 degrees all round), `NK`, `C` and `TSB`
  wholly. The build lane's own raster reads the original `ND` 207.6 m and `NB` 64.3 m.
- **Nothing stands on or near any of the five.** No marker, spawn or structure is over any of the seven in either
  scene; rec1scn1's nearest play is the compound beside `C` and `TSB` (markers and spawns 7 and 8, 61 and 62 m from
  `TSB`; 83 m from `C`) and Nav Beta and spawn 0, 297 m from `ND`.
- **Two borders are under the floor.** `TSB`'s whole border (337 m) lies 0.36 m under it and two of `NB`'s 20 edges
  (153 m) 0.21 m under it; `NA` lies 0.01 m over. Nothing in the group joins another sheet but `T_1DSHLD` to the
  dish.
- **Thin cliffs.** Faces of 70 degrees and over run 0.5 to 3.4 m in plan on `NB`, `NA`, `TSB` and one on `NK`
  (85 degrees, 34 m high, run 3.0 m); those need a cell of 1 m or less.
- **None of the nine has a twin** (a comparison of all 260 archive sheets), so no accepted look for the same
  sheet exists.

| Sheet | Scenes | Top | Footprint | Over 45 degrees |
| --- | --- | ---: | --- | ---: |
| `TLAMNTND` | both | 410.22 m | 1,530 by 1,079 m (84.1 ha) | 54% |
| `TLBMNTNJ` | both | 251.61 m | 670 by 336 m (14.2 ha) | 72% |
| `TLAMNTNB` | both | 105.32 m | 393 by 184 m (4.4 ha) | 47% |
| `TMAMNTNA` | both | 44.71 m | 148 by 90 m (0.7 ha) | 58% |
| `TLBMNTNK` | both | 39.64 m | 833 by 501 m (26.2 ha) | 1% |
| `TLAMNTNC` | rec1 | 81.69 m | 590 by 1,316 m (34.2 ha) | 5% |
| `TSBMNTNA` | rec1 | 20.32 m | 125 by 66 m (0.5 ha) | 10% |

**The kind, and why: the mountain kind, by the night's rules 1 and 2**
(design plan: a look with no owner to pick it is chosen by his decision for
the same form elsewhere, then by the nearest accepted look). Rule 1 chose all of it:

- **The mountain kind on all seven; `crags` on `ND`, `NJ`, `NB` and `NA`, `standard` on `C` and `NK`, the small
  style on `TSB`. Rule 1, his standing decision.** The plan's table records it as "Mountains, ranges | the
  mountain kind, `crags` where the faces are steep | out1, the four ranges" (it is also what rec2 and wou1's
  thirteen were made by: "Yes, rec2 and wou1's can be defaults in build 31", *dou1, rec2 and wou1's thirteen*,
  above). `crags` went where the original is steep (19 to 43% under 40 degrees), `standard` on `C` and `NK` (95
  and 98%), the small style on `TSB` (20 m: sig2scn1's and mcc's style for a small top, as the recipe's `about`
  says). The accepted recipes' settings were the start;
  a length was scaled only where a 250 to 410 m mountain plainly needs it (below).
- **No way up made where there was none (`NJ`). Rule 1, his decision**: "A way up to a top that had none | by jump
  only" (sig2, the same table). Where a walker reached (`ND`, `NB`, `NA`), the kind's caps and one kept way up keep
  it.
- **`NK`'s two level tops (1.37 and 0.65 ha) are not held, and one package a sheet serves both scenes.** These are
  the orchestrator's design (`notes\wr3-mnt-brief.md`), not a rule of the table: nothing stands on the tops, and
  the kind rounded every mountain accepted so far. The package is seated on mou1scn1's floor; rec1scn1's lies at
  the same height under every one, so there is no skirt.
- **Two causes the orchestrator's briefs gave were wrong, and the lanes found the right ones.** The first brief
  (to `mnt2`) said `NB`'s dead-straight dark cut down its north face was the kind's kept way up cut into the mass;
  with the way off the cut stands the same. It is the slope cap's cone from the original outline's notch on the
  north side. The second brief (to `mnt3`) called that a narrow notch; it is a wide bay with a sharp apex 33 m
  before the summit (apex at x 31.5, z 46 in the sheet's frame), which the option's first rule (a depth of
  width/4) missed until `mnt3` changed it to width/8. `NA`'s two dark slivers are neither: below.

**What the builder learned** (`tools/remake/terrain_synth/mountain.py`; one option, off unless a group names it, in
`2b78d7df`, 48 lines and 37 lines of tests):

- **`notch`** (a group's: `width`, `reach`, `wander`; `notch_ground`, `notch_eased`, one guarded call in
  `synthesise`). The outline's notch is the ground outside the footprint that a closing by `width`/2 fills and that
  reaches more than `width`/8 in. Within `reach` metres of it, easing out over the far half, the slope cap is the
  walk's, wandering by `wander` degrees, instead of the cliff's: the caps cut a flared hollow instead of a slot.
  Ground is only taken away and the outline is untouched. The test (`NotchTests`): a cone 150 m high with a 20 m
  notch has walls past 60 degrees without it and no face past 40 within the reach with it; a group that does not
  name it builds the same field. 49 tests on the merge; the quick regression 12 the same, 0 differ, 0 failed.
- Not an option but settings the three lanes found: the ridges at half the style's share and rain one drop a node
  on every mountain but `TSB` (the summit rescale followed the tallest ridge and the rain carried a tenth of the
  volume away: `NK` stood at 0.74 of its volume); `summit` lifting the mass back toward the original's volume;
  `summits` (tra's) putting each named top back at its own height, with `lift_slope` 15 to 60 where tops stand
  close (the bumps add and wide ones overshot). Trials at a coarse cell (3 m) misled: rain at 3 m ate half of `NK`.

**The recipe** the mou-rec authoring recipe (its `about` says it was built unattended and is not a
default; **its `about` was last written by `mnt2` and still says `NB`'s straight cut and `NA`'s slivers are
unchanged and that no tool change was needed; `5f27aae3` changed `NB`'s group and did not rewrite it**). Seven groups,
one per sheet, built with `--only` the seven (otherwise the builder makes `T_1DSHLD` and the dish as a mountain).
`ND` (410 m) has the out maps' lengths three and a half times (the mass's blurs, the peaks' and crags' radii, the
ridges' wavelengths 510 and 187 m, the warp 136 m, the swell 884 m) but the crags' own 24 m foot, since scaled it
became an apron 80 m wide; ridges at 0.3, rain one drop a node, `summits` at radius 250 m. `NJ`: ridge lengths
doubled only (315 and 115.5 m; lengths x2.1 everywhere crushed it), after `mnt2` an outline blur of 8 m and inset 4,
mass 5 m (fine 3), tops over half the nearest peak crag (0.5), cliffs steeper (scree limit 70, cap 74 degrees; at 60
the spires wore away), rain 0.5 a node, `summits` held where they stand 45 m apart and over 160 m (3 rounds).
`NB`, `NA` and `NK`: the out maps' small-hill outline and foot (`CA`'s, `GA`'s); `NB` also the `notch`
(`width` 40, `reach` 40, `wander` 3). Mesh: a 1 m cell (0.5 m on `NB`, `NA` and `TSB`), tolerance 0.25 m, point
budgets that keep each of the five under half its carve's triangles. Both scenes: `uv_tile_m` 16, structures clear
6 m, markers 12 m, fall 14, 20 degrees. Built from trial f2 and then mended, in three rounds:

- **`mnt` (take 1, `2670a637`)**: trials at the brief's cells; `NJ` with lengths x2.1 everywhere crushed it, with
  ridge lengths only it had no way up (4.5 m) and low peaks; the final take f2 was f1 with `ND`'s foot 24 m. Built
  twice (`build-p1`, `build-p2`) the same. 88,078 triangles.
- **`mnt2` (`252716fd`)**: `NB`'s cut traced to the notch (above; a cliff cap of 76 to 89 degrees wrecks the east
  half, volume 0.67, and no parameter closes it); `NA`'s slivers found to be the client's cover (below); `NJ`'s
  try (a), `njE`, kept. Try (b), the two western needles as the **spire kind**'s pinnacles on their own footprints,
  was not tonight's work.
- **`mnt3` (`2b78d7df`, `5f27aae3`)**: the `notch`. With `reach` 60 `NB`'s volume fell to 0.783 (under the brief's
  0.8) and the summit to 92.5 m, so `reach` 40 (volume 0.870, summit 95.0 m).

The final pair `build-r1` and `build-r2` is the same bytes: `cmp` of all seven `model.glb` by `mnt3`, by `e-mnt2` and
by the orchestrator (the six unmended are `build-q1`'s, which are `build-p1`'s; `NB` is trial `nbN4`'s). **`mnt3`'s
own script printed "NOT all the same"**: it held the six's `remake.json` to `build-q1`'s too, and those differ only
in provenance hashes (the recipe's, `build.py`'s, `mountain.py`'s: the round's merge and the option); the notes say
no other line differs.

**The sheets as built** (the build lanes' measures on the packages' own mesh: `mnt\logs\measure-q1.txt` for the six,
`mnt\sweep2\measure-nbN4.txt` for `NB`, `measure-njE.txt` for `NJ`; the carve's triangles in brackets). The
volume is of the original's (the brief asked 0.9 to 1.1):

| Sheet | Style | Triangles | Top, new (original) | Volume | Footprint | Worst node (tolerance 0.25) |
| --- | --- | ---: | --- | ---: | ---: | ---: |
| `TLAMNTND` | crags | 42,599 (86,685) | 408.6 (409.6) | 1.005 | 0.959 | 2.82 m |
| `TLBMNTNJ` | crags | 18,175 (36,978) | 256.4 (251.2) | 0.867 | 0.956 | 3.20 m |
| `TLAMNTNB` | crags | 3,977 (8,143) | 95.0 (105.0) | 0.870 | 0.916 | 2.03 m |
| `TMAMNTNA` | crags | 712 (1,536) | 43.3 (44.4) | 0.845 | 0.878 | 1.35 m |
| `TLBMNTNK` | standard | 4,383 (8,916) | 40.2 (39.6) | 0.900 | 0.974 | 2.35 m |
| `TLAMNTNC` | standard | 17,541 (none) | 83.7 (81.6) | 0.920 | 0.924 | 2.84 m |
| `TSBMNTNA` | small | 684 (none) | 19.0 (20.3) | 0.928 | 0.948 | 0.25 m |

88,071 triangles for the seven; 69,846 for the five against the carve's 142,258, which is 49.1% of it (each of the
five 0.46 to 0.49). Faces by slope, under 40 degrees (new, original): `ND` 47 and 31%, `NJ` 19 and 19%, `NB` 47 and
43%, `NA` 31 and 23%, `NK` 100 and 98%, `C` 94 and 95%, `TSB` 90 and 84%. Steepest face (new, original): `ND` 72.4
and 74.8 degrees, `NJ` 81.4 and 83.3, `NB` 78.0 and 81.3, `NA` 69.7 and 85.5, `NK` 58.7 and 85.0, `C` 63.3 and
55.1, `TSB` 58.9 and 86.9: the 85 to 87 degree clefts are gone. The check's own highest corner (original): `ND`
408.56 (410.22), `NJ` 256.38 (251.61), `NB` 94.91 (105.32), `NA` 43.34 (44.71), `NK` 40.21 (39.64), `C` 83.73
(81.69), `TSB` 18.98 (20.32); it reads each package to cover 87.8 to 97.4% of the original's footprint (`NA` 87.8,
`NB` 91.5, `C` 92.4, `TSB` 94.8, `NJ` 95.6, `ND` 95.9, `NK` 97.4).

**Named peaks** (the measure's: the new top within 30 m of the original's, against the original's height; "off"
means over 3%):

- `ND`: peak 1 0.997, peak 3 1.010, peak 4 0.992; **peak 2 0.953 within 30 m (0.988 within 60 m, its region's top
  1.114 and 158 m away)**. **Peaks 5 to 11, the seven skirt hills of 29.3 to 29.6 m, are all off**: the new tops
  within 30 m are 0.47 to 1.38 of theirs (1.303, 0.473, 1.381, 0.613, 0.935, 0.587, 0.558). The orchestrator's
  reading of the sheet: the hills merged into the foot. The recipe's `about` says the 24 m foot was kept so the
  skirt hills would not be smoothed away; the measure does not show them kept.
- `NJ`: peak 1 1.020, peak 2 0.993, **peak 3 0.885, peak 4 0.666 within 30 m (0.822 in its region, 0.951 in take
  1's)**: the west's needles are not back.
- `NB`: **peak 1 (the summit) 0.853 within 30 m, 0.904 within 60 m, 95.0 m against 105.0**; peak 2 0.993. Take 1
  stood at 104.4 m and traded the summit for the cut.
- `NA`: peak 1 0.977, **peak 2 1.191 and peak 3 1.061 within 30 m (regions 0.835 and 0.967)**. `NK`: peak 1 0.939
  within 30 m (0.997 within 60 m; its region's top is 141.8 m away), peak 2 0.998. `C`: 0.821 within 30 m
  (1.026 within 60 m). `TSB`: 0.936.

**Ways up**, walked from the floor at 40 (45) degrees on the build lane's raster, new against original: `ND` 39% to
183.5 m of 408.6 (45% to 195.0) against 29% to 207.6 m of 409.6 (41% to 255.2): **the kept way leads to 184 m, not
208 m**. `NJ` 3% to 4.7 m of 256.4 (6.0) against 0% to 0.0: **no way up made** (a walker reaches 5 m of 256). `NB` 45%
to 62.2 m of 94.9 (58% to 63.2) against 38% to 64.3 m of 105.0 (49% to 64.3). `NA` 27% to 23.7 m of 43.3 (36% to
30.3) against 17% to 19.0 m of 44.4 (40% to 31.9). `NK` 99% to 40.2 m of 40.2, `C` 94% to 83.1 m of 83.7, `TSB` 90%
to 18.9 m of 19.0: every top reached, as the original's. `mnt2`'s check of whether each kept way lies in a trench
deeper than 2 m (its `trench.py`): `ND`, `NK` and `C` none; `NJ` and `NA` have no way; `TSB` a shallow trench (the
way 2.3 and 2.1 m under the flank at its median, and turning the way off costs a tenth of its volume: left);
**`NB` still reads "TRENCH" after the notch**: the way's depth under the flank is 4.1 m at the median, 9.9 m at the
90th percentile, 11.3 m at most, 74% of its nodes over 2 m, though 0.3 m under the flank's lower quartile (a side
cut). With `reach` 60 it read no trench, at volume 0.783.

**What moved** (each for the owner to know):

- **Nothing placed was moved**: the check reads 11 markers and spawns in mou1scn1 and 21 in rec1scn1, none over any
  of the seven, no structure over any, and every seat 0.000 m under the ground. `TSB`'s border (0.36 m under) and
  `NB`'s two edges (0.21 m under) now lie on the floor; `NA`, placed 0.010 m over, is on it. The recipe's rules
  (markers gentle within 12 m, structures never buried deeper) had nothing to act on.
- **`NJ` lost its slab and its needles.** Today's carve is a stratified slab with needles to its west; the final
  build's crown is more broken than take 1's (the orchestrator, from `e-mnt2`'s sheet) but is one massif; volume
  0.867 (take 1 0.81), peaks 2, 3 and 4 by region 0.993, 0.885 and 0.822 (take 1: 0.957, 0.814 and 0.951). The needles
  would take the spire kind on their own footprints; **not built**.
- **`NB`'s summit is 10 m lower and its north face has a hollow.** What replaced the straight cut (the lane's
  numbers, rows z 6 to 42 of the cut, take 1 then final): depth under the lower shoulder mean 18.4 then 12.5 m;
  width at half height 22.9 then 23.9 m; walls median 69.0 then 50.4 degrees (90th percentile 69.9 then 54.6), the
  lower two thirds 38 to 42 degrees but **the top third still 64 to 69**; the cut's floor under the original by up to
  25.1 m (mean 14.7) then 62.1 m (mean 41.5). The orchestrator's reading of `mnt3-nb.jpg`: the straight cut is
  gone, a broad hollow between two tops, a twin-topped mountain, from the north-east a ridge with a hollow behind.
  `e-mnt2`'s, from the north: the hollow is nearly black (a cave mouth or a bowl more than a re-entrant) and a long
  straight crease runs from the summit down the right from the north-east. I looked at `e-mnt-2\rec1-final.jpg`
  (below) and it shows both.
- **`NA` and `NB` under 0.9 of their volumes** (0.845, 0.870); `NA`'s mesh has a wall of 37 faces of 60 to 69
  degrees at the outline along the bay between its lobes, and a wider foot costs a quarter of its volume (left).
- **`NA`'s two dark slivers at its east base in rec1scn1 are the client's sheet cover, not the mesh.** `mnt2`: the
  mesh has one border loop at y 0, no face down, no needle, nothing over the floor outside the outline; with
  `MERCS_SHEET_COVER=off` the slivers go (`mnt2-na-cover-crop.png`). Not in today's still, not seen in mou1scn1.
- **`ND`'s top is walked by no one.** The kept way leads to 184 m of 410. Today's carve lets an AI onto the sheet
  (`sheet-ai`, below) and fails its own support check by 2.81 m.
- **`NK` and `C` wear the ground's sand on their gentle slopes** where today they are rock all over (the
  orchestrator on `e-mnt`'s stills: the look's ground on gentle slopes; `NK`'s level tops are gone).
- **The cliffs are gentler**: the steepest face of `NA` falls from 85.5 to 69.7 degrees, `NK`'s from 85.0 to 58.7,
  `TSB`'s from 86.9 to 58.9, `NB`'s from 81.3 to 78.0.
- **Faces drawn**: rec1scn1 107,170 where today 161,357 (the other 19,099 are the Mech compound's `S_BMHGRC`);
  mou1scn1 299,518 where today 371,930 (the other 229,672 are `T_1DSHLD`, the carve). The five: 69,846 against
  142,258; `C` and `TSB` add 18,225 where the archive drew 93.

**Built and checked.** The UV pass (`world_uv_unwrap.py`, 7 packages, all checked), the sidecars (7 generated and
audited), `world-sheet-check --outline new --markers` **exit 0 on rec1scn1 (7 of 7 placements) and on mou1scn1 (5
of 5)**, the check's seat figures above (every border seated in full: 324 to 4,177 m, 0.0 m failing, none outside the
footprints, deepest 0.000 m under the ground). **How it was run on mou1scn1:** `T_1DSHLD` and the dish are left the
archive's (not packaged); with the survey's identity package of `T_1DSHLD` added, the check fails on `T_1DSHLD`'s own
hole, as that identity package does alone (`mnt\logs\probe-id-mou1.log`). Packages
`<imports-share>\remake\world\world-remake-3\mnt\lods-2\packages` (seven folders `tlamntnb-bc3ff23fee3a00be`,
`tlamntnc-d69a37c627a9576b`, `tlamntnd-ee37e60afcf63141`, `tlbmntnj-b6b85d36fceb991d`, `tlbmntnk-70428cecd6040bc1`,
`tmamntna-840cb8f01dde521e`, `tsbmntna-8137833f5b5db63f`; 28 files, SHA-256 in `lods-2-sha.txt`, verified on the
share by `e-mnt2`; the checks in `mnt\check-2\`); `mnt\lods-1` is the first take, marked superseded (`NB` and `NJ`
changed, the other five the same bytes); the build lane's packages before the UV pass are on scratch
`<lane-scratch>\world-remake-3\mnt\build-r1\packages`.

**In the client** (build `p25-11-b773fd79` for the stills, the stand probe, the self-test and the shading review; the
climb and `sheet-ai` ran on `<lane-scratch>\world-remake-2\exe\mercs-client-trace.exe`; this PC, an RTX 3090;
the launcher's roots of the dry run with the new packages (the scratch copy) leading; the probes ask for the
Catapult, though the log reads "player Mech timbrwlf from configuration tbr00std", which the notes do not reconcile). The client reads a second
package of the same key from `l12\lods-20261021` for `NB`, `ND`, `NJ`, `NK` and `NA` and does not read it.

- **`sheet-ai` fails on the first take, on the one run made (rec1scn1, the probe picks `ND`), and nobody re-ran it on
  the final build** (`ND`'s bytes are unchanged since; `NB` and `NJ` changed). The line:
  "TLAMNTND: an enemy AI Mech (actor 0) set 454 m from the player, who stands on its top 407.8 m up, on its most
  ground (264 samples of 4 m): in 60.0 s it came within 299 m, never onto the sheet (0 ticks on it)". The other two
  checks pass (feet on the support worst 0.52 m; the support the drawn surface, 0.00 m). **With the carve the line
  passes and a different one fails**: the enemy, set 609 m from a player standing 327.7 m up, came within 315 m and
  was on the sheet 2,488 ticks, at most 20.8 m up it, and "while it stands (10,389 ticks), its feet on the support
  under it: worst 2.81 m" fails. What explains the new failure: no walk reaches `ND`'s 408 m top, so the probe's
  starting spot is a place the enemy cannot walk to (the orchestrator's reading, and the survey's ways up); nothing in
  the logs says it was traced. `sheet-ai` was not run on mou1scn1.
- `sheet-stand` **passes** on both scenes (final build): 6,100 points (rec1scn1) and 9,617 (mou1scn1), the support the
  drawn surface, largest difference 0.00 cm; the player dropped onto it lands and stands on it (the original's surface
  stood up to 75.7 and 144.6 m above it).
- `sheet-climb` **passes** on both scenes: walked up 67.8 m over 160 m at (-411, -168) in rec1scn1 and 71.3 m at (565,
  422) in mou1scn1, 0 walls, 0 landings, and down again; 0 of the 12 greatest climbs stopped short. The log does not
  name the mountain. The share of each sheet's upward surface a Mech's feet meet as ground, new (original): `NB`
  60% (53), `C` 96 (95), `ND` 54 (46), `NJ` 24 (28), `NK` 100 (99), `NA` 43 (42), `TSB` 95 (90); take 1 had `NB`
  64% and `NJ` 20%. Bearings onto the sheets that meet ground over 45 degrees within 20 m of a border: 107 of 298
  (rec1scn1), 87 of 240 (mou1scn1); the notes give no figure for the carve.
- The **self-test passes** on rec1scn1 with the new and with the carve (182 steps) with **the same fingerprint**,
  `0x84b86592dec23a0b` (the lut valley's two differed, since its dressing's placement moved; here the notes do not
  say why they are equal). The shading review passes (rec1scn1, the final build's stills).
- Stills (the evidence lanes' and the orchestrator's readings, and one sheet I looked at): see *Stills*.

**The GTX 960** (added by the orchestrator: the 960 lane gave up waiting on the R2's lock, and its wrapper
was run once the lock was free; the current client `mercs-look-c923816d.exe`, its lever unset; two runs of
20 s a variant, within 0.06 ms): rec1scn1, stood on the plain between `TLAMNTND` and `TLBMNTNJ`, GPU busy: what
he flies 7.71 ms, the seven made anew 8.22 (+0.51), with the look off 7.59 (0.12 under), with the cheaper
look's candidates together 7.82. The mountains fill little of the view there (`world: fans` 0.64 to 1.20 ms):
it is not a figure for a mountain's foot. Table: `<lane-scratch>\world-remake-3\r-mnt\logs\summary-rec1-mountains.md`.

**Stills** (row one is what he flies now, the carve). Absolute paths under
`<imports-share>\remake\world\world-remake-3\mnt\`. Final build: `review\e-mnt-2\rec1-final.jpg` (three
columns, today, the first take, the final; rows `nb-north-100`, `nb-ne-150`, `nj-west-close`, `nj-sw-close`; the
cameras in `<lane-scratch>\world-remake-3\e-mnt2\views\views-final.txt`), from `renders\mnt-2\rec1scn1-final\`
(24 pictures, with the shading review's `shading-*.png`). The first take on both scenes: `review\e-mnt-1\rec1-a.jpg`
to `rec1-f.jpg` and `mou1-a.jpg` to `mou1-c.jpg`, from `renders\mnt-1\`; the build lanes' own: `review\mnt-f2-rows.jpg`
and `mnt-f2-above.jpg`, `review\mnt2-rows.jpg`, `mnt2-above.jpg`, `mnt2-nb-cap-trials.png`, `mnt2-na-cover-crop.png`,
and `review\mnt3-nb.jpg` (`renders\mnt3\rec1scn1-today`, `-take1`, `-r1`). The survey's plan pictures:
`<lane-scratch>\world-remake-3\s-mou\survey\plan-zones-rec1scn1.png`, `plan-zones-mou1scn1.png`,
`plan-height-rec1scn1.png`, `plan-height-mou1scn1.png`. What was read: the orchestrator on `mnt-f2-above.jpg`: each
new mountain the original's massing rounded and smoothed, `NJ` one smooth massif with a plain banded patch on its
north side, `NB` a straight band through its middle, `NK` and `C` gentle and whole; on `rec1-d.jpg`: `NB`'s
dead-straight dark trench, `NJ` a plain two-humped massif, `NA`'s slivers; on `mnt2-rows.jpg`: `NJ` with more crags
and a western spike, `NB`'s slot standing. **What I saw on `rec1-final.jpg`** (the only still I looked at): today's
`NB` is a pale olive faceted pyramid with a dark notch low on the right; the first take is dark grey rock cut by a
straight vertical black band from summit to foot; the final is a two-topped mountain with a near-black rounded
hollow right of the middle, and from the north-east a straight crease still runs from the summit down its right
side; `NJ` is a darker grey, jagged-crowned massif where today's is an olive-grey stratified slab with a needle at
its left, the needles absent in both new columns.

**Not measured**: his flight client (the probes ran build `p25-11-b773fd79` and a trace build); a flight; the Mac;
the scene's own player Mech in each scene (the survey did not find which; the probes' command line says the Catapult,
the client's log line the Timber Wolf); a Mech or an AI on `NB`'s hollow or the new `NJ`; `sheet-ai` on the final build
or on mou1scn1; `sheet-jump` on any of the seven; whether the dark of `NB`'s hollow is the ground's colour, its
shadow or the cover (it was not looked at with the look or the cover off); `NA`'s slivers with the cover off in a
still of the final build (`mnt2` did it for take 1); any look from the seat of a Mech at the compound; the relief
round the sheets (the survey read it from 8-bit pictures, 1.5 m a grey level at strength 20; in rec1scn1 the ground
100 to 500 m out from `NJ` falls to 118.9 m under zero at the cap); `T_1DSHLD` and its dish at all; whether the
seven skirt hills of `ND` are really merged (the measure shows only that their tops are not where they were); Classic
and a net game; the full archive suites (they wait for his word).

## sol5scn1 and sol6scn1's four rock hills, two takes (2026-12-06, `fleet/wr3-sol`, the world remake uplift's unattended night)

The four rock hills `TLAMTSKA`, `TLAMTSKB`, `TLAMTSKC` and `TLAMTSKD` (called `A`, `B`, `C` and `D` below) of
sol5scn1 and sol6scn1, **built twice, as two takes for the owner to pick between**: take D by the dune kind and take
H by the mountain kind as low rock hills. **Both built and checked, unattended; neither is a default, and nothing
in this section is the owner's answer.** He was asleep: no word of his exists for this group, so the night's rule 3
built both readings and the review asks him. **Neither scene is in `world_assets::REMADE_SCENES`** (the survey: not
remade, no recipe names the sheets): today both scenes draw the archive's four hills (63 to 112 triangles each),
and a take is drawn only when the packages are put ahead in the roots by a lever (below). A pick is step one;
joining the list is a second decision. The arena's wall `TL1SAREN` stays the archive's in both takes. **No flight's
roots hold either take.**

Branch `fleet/wr3-sol`, `fddeff0e` (the two recipes; no tool change), merged into the round's branch
`fleet/world-remake-3` as `930dd223`. One build lane made both takes (`sol`), one evidence lane ran the chain and the
client (`e-sol`). Sources: the survey `<lane-notes>\wr3-survey-buz.md` (the sol parts) and
the earlier `notes\fixes-37-survey-sol.md`; the design `notes\wr3-sol-brief.md`; the build lane's notes
`notes\wr3-sol.md` and its logs and measures (`<lane-scratch>\world-remake-3\sol\logs\`, `measure-final.txt` for
the figures below, `trench-rh1.txt`); the evidence lane's `notes\wr3-e-sol.md` with its logs
(`<lane-scratch>\world-remake-3\e-sol\`, `logs\chains.out`, `logs\client.out`, `check-d\`, `check-h\`) and the
probes' folders under `<imports-share>\remake\world\world-remake-3\sol\renders\e-sol-1\`; and the
orchestrator's `notes\world-remake-3.md`. The build lane's report was sent to the orchestrator and is not among the
files, so figures here are from its notes, logs and measures and from the orchestrator's notes.

**What the sheets are** (the survey; what the plan and the earlier survey had wrong is marked):

- Four free-standing hills of `MCC1ROCK`, the rock of mcc's mounds, in the arena's four corners, **the same
  placement in sol5scn1 and sol6scn1 to 0.0000 m and in no other scene** (108 scenes and 49 random areas). Tops 55.9
  (`A`), 62.1 (`B`), 43.2 (`C`) and 56.1 m (`D`); footprints 459 by 306, 181 by 242, 268 by 229 and 229 by 306 m;
  112, 68, 63 and 71 triangles. Their tops are points, not plateaus (the highest cell within 1 m of a top is 11 to
  52 square metres). `A` has three summits (the build lane's measure: 55.6 m at (187, 213), 42.4 at (263, 289), 29.8
  at (378, 365)) and a west tail; `B` is a ridge with two.
- **The arena's wall `TL1SAREN` roofs two of the hills; it does not touch them.** An upright face 138.49 m tall,
  then a roof leaning inward to a rim at 214.14 m. Hill `A` has 1.214 ha under the roof and `D` 0.260 ha, the roof
  164 to 214 m over ground of 0 to 29.7 m (`A`) and 0.15 to 18.7 m (`D`): clearance at least 164 m. The earlier
  survey's "needs a hold or draw the hill back 6 m" was wrong on this, and the new survey's "no check judges the
  wall as a structure, so no hold and no draw-back is needed" **held only with `TL1SAREN` in the packages' folder**:
  the build lane found that with the four hills alone the check takes the archive's wall for a structure standing
  over `A` and `D` (rule L9b), and so the ground under the roof must never rise over the original's (below).
- **`B`'s top is not reached on ground under 40 degrees today**: the survey's walk gets to 31.4 m of 61.8 (44% of
  its plan area is over 40 degrees; the earlier survey's "31% of `B` over 45 degrees" is 23.5% in plan). `A`, `C`
  and `D` are reached (`A` 8.16 of 8.83 ha, `C` 4.56 of 4.64, `D` 4.21 of 5.24).
- **Markers and spawns:** sol5scn1's marker and spawn 1 at (0, 215) stands **on `A`'s west tail**, 0.95 m up on 8.5
  degrees; sol6scn1's marker and spawn 3 at (0, 270) on the tail too, 0.00 m on 0 degrees. The other markers lie on
  the arena's four sides, 103 to 480 m from the hills. No structure and no road stands on any of the four.
- **The floor round them takes relief** (recipes 9 to 11 of the relief, `held_flat`): under the hills the ground is
  zero; the two scenes differ over the same ground by a median 6.9 m inside the arena at strength 20. The seat is the
  hill's outline on the floor.

**The kinds, and why: rule 3, two defensible readings, both built, his pick**
(design plan). No word of the owner's exists for these four hills.

- **Take D, the dune kind.** His standing decision for mcc's rock mounds of the same rock (`MCC1ROCK`): "A dune kind"
  and "Take it into the game" (*The mcc maps' dunes*, above). `mcc-anew.json`'s settings as they are. What it could
  not do (below): a dune of 56 to 62 m on a 181 to 459 m footprint needs room for its slip face, and `B` cannot hold
  its 62 m.
- **Take H, the mountain kind in wol's `hill` look.** The nearest accepted look for a rock hill that is not a dune:
  wol2 and wol4's "rounded hills with humped crests" and his "Use the lighter mesh (if it looks about the same it's
  still the better choice), and make wol1 to wol5 defaults" (*wol1 to wol5's low hills*, above), with `summits` (each
  original top back at its own height, as `tra-anew.json`).
- **In both: no way up made to `B`'s top.** His "By jump only" (*sig2scn1's canyon*, above, the plan's table: "A way up
  to a top that had none"). In take H no way is kept on `B` and its top is not reached. **In take D the kind cannot
  hold `B`'s 62 m: the hill is 46.8 m and is walked to its top. That is a change of play, not made on purpose.**
- **In both:** each hill its own group, a 1 m cell, one package for both scenes, the markers' rule (within 12 m of a
  marker no face over 20 degrees), structures cleared 6 m. **The ground under the wall's roof on `A` and `D` is never
  over the original's** (the `under` option: tra's wreck settings with a fall of 40 m so the clip is graded, meshed to
  0.1 m), because the check counts the archive's wall as a structure over them when it has no package.

**What the builder learned.** No tool changed; no option was added. Three things in the recipes:

- **`under` with a fall of 40 m** is the wall's answer: tra's wreck settings drew a straight scarp, and the fall grades
  the clip. The check's figure: the ground under the wall's footprint rises at most 0.001 m (take D) or 0.003 m
  (take H) and drops at most 15.885 m (take D, `A`) or 7.670 m (take H, `A`).
- **`A` in take D draws its outline in 3 m (`outline_inset` 3), not 2** (the recipe's `about`: to stay inside its
  notched footprint). Take H's `hill` style has 3 m already.
- **Take H's `B`** (no way up): `spur_width` 0, the mass blurred 3 m not 6 (`mass_sigma` 3, `soften` 0.4) and crags over
  half its height (`crag_above` 0.5), so the steep peak keeps its summit (62.0 m) and the walk reaches 46.1 m of it.
  The brief's trench check for take H (`trench-rh1.txt`, every hill): no kept way lies in a trench on `A`, `C` or
  `D` (the way at most 1.8, 1.6 and 0.6 m under the flank, 0% of its nodes over 2 m); `B` has the way off.

**The recipes** `tools/remake/world_detail/sol-dune-anew.json` (trial d5) and `sol-hill-anew.json` (trial h8); each
`about` says it is one of two takes built unattended for his pick and whose words it follows. Take D: `"kind":
"dune"`, mesh 1 m cell, spacing 4 m, tolerance 0.25 m, 8,000 points, `under_tolerance` 0.1. Take H: the mountain
kind, `hill` style as in `wol-anew.json` plus `summits` (blur 6, radius 30, rounds 4, as tra's), spacing 3 m,
2,900 points. Each was built twice (`build-rd1`, `build-rd2`; `build-rh1`, `build-rh2`) to the same bytes and its trial's
(the build lane, and the evidence lane's `cmp` of the four `model.glb` of each pair at 12:22: all the same; the
orchestrator's rebuild from the round's branch: 8 the same, 0 differ, 0 failed). Take D took five trials (7,533,
10,740, 13,960, 11,496 and 10,658 triangles), take H eight.

**The sheets as built** (the build lane's measure `measure-final.txt` on the packages' own mesh, `rd1` take D and
`rh1` take H; the original's in brackets; the volume and the footprint are of the original's):

| Sheet | Triangles D / H | Top D / H | Volume D / H | Footprint D / H | Faces past 40 degrees D / H |
| --- | --- | --- | --- | --- | --- |
| `A` | 5,014 / 5,324 (112) | 55.2 / 55.2 (55.9) | 1.62 / 0.84 | 0.95 / 0.95 | 5.9% / 1.7% (8.9%) |
| `B` | 1,362 / 5,553 (68) | **46.8** / 62.0 (62.1) | 1.04 / 0.96 | 0.95 / 0.93 | 1.1% / 49.3% (44.1%) |
| `C` | 1,642 / 5,008 (63) | 42.9 / 42.6 (43.2) | 1.59 / 0.72 | 0.96 / 0.94 | 0.5% / 0.2% (1.6%) |
| `D` | 2,640 / 5,491 (71) | 55.3 / 55.7 (56.1) | 1.03 / 0.94 | 0.97 / 0.95 | 2.0% / 17.4% (19.7%) |

| Sheet | Steepest face D / H (original) | Walked to from the floor D / H (builder's flood) | Worst node off the field D / H |
| --- | --- | --- | --- |
| `A` | 62.7 / 54.5 (90.0) degrees | 55.2 of 55.2 / 55.3 of 55.3 m | 0.25 / **3.39** m |
| `B` | 42.8 / 65.5 (60.5) | 46.8 of 46.8 / **46.1 of 62.0** | 0.25 / 1.09 |
| `C` | 40.7 / 42.9 (41.1) | 42.9 of 42.9 / 42.6 of 42.6 | 0.25 / 0.25 |
| `D` | 52.5 / 63.7 (53.9) | 55.3 of 55.3 / 55.7 of 55.7 | 0.25 / 1.59 |

Totals: take D 10,658 triangles, take H 21,376, for the archive's 308 drawn (the client's line: "4 drawn blocks remade,
10658 faces in place of 308", and 21376). The mesh against its field: take D |error| over 0.5 m at 0.01 to 0.03% of
nodes (p99 0.21 to 0.27 m); take H `A` 7.48% (p99 0.88 m), `B` 0.48%, `C` 0.00%, `D` 0.14%. The check's own highest
corner (original): take D 55.24, 46.79, 42.93 and 55.31 m (55.92, 62.12, 43.24, 56.08); take H 55.20, 61.96, 42.62 and
55.66 m. It reads each package to cover 92.5 to 96.5% of the original's footprint.

Plan area by slope, under 10 / 10 to 20 / 20 to 40 / 40 to 55 / over 55 degrees, in hectares (the original, then
take D, then take H):

- `A`: 2.58, 1.91, 3.74, 0.63, 0.00; D 1.24, 2.42, 4.51, 0.22, 0.04; H 2.03, 1.92, 4.30, 0.18, 0.00.
- `B`: 0.19, 0.46, 1.17, 1.05, 0.26; D 0.18, 0.03, 2.75, 0.01, 0.00; H 0.12, 0.15, 1.72, 0.88, 0.02.
- `C`: 1.13, 1.67, 1.79, 0.06, 0.00; D 0.32, 1.29, 2.85, 0.00, 0.00; H 1.19, 1.25, 1.92, 0.01, 0.00.
- `D`: 0.24, 0.70, 3.29, 1.01, 0.00; D 0.19, 0.37, 4.44, 0.06, 0.00; H 0.26, 0.46, 3.71, 0.47, 0.05.

**Named summits** (the measure: the new height where the original has a top, against the original's):

- `A`'s three: (187, 213) 55.6 m: D 54.0, H 55.3; (263, 289) 42.4: D 46.0, H 41.0; (378, 365) 29.8: D **18.1**, H 26.5.
  In take D the three summits become one crest, higher in the middle and low at the east; take H keeps all three.
- `B`'s second top, (-298, 312) 18.7 m: D 12.2, H 18.6; its summit (-209, 284) 62.1: D 44.5, H 62.0.
- `D`'s two: (305, -218) 56.0 m: D 54.3, **H 43.6**; (305, -331) 51.1: D 47.1, H 43.8. The orchestrator's reading of the
  build lane's report: in take H `D`'s top stands 30 m west of the original's (the notes do not say how it was
  measured); the measure shows the new height 12.4 m under the original's at the original's top.

**Budgets.** The design asked for take D about 1,200 to 1,700 triangles a dune (the mcc dunes') and under 6,000 a hill
for take H. **Take D exceeds its budget on `A` (5,014) and `D` (2,640)**; `B` and `C` (1,362 and 1,642) are within it.
Take H is within 6,000 on all four (5,553 at most). The recipe's `about` gives take H's mesh 2,900 points a hill.

**Where two figures disagree.**

- **`B`'s walk today:** the survey reads 31.4 m of 61.8 on a 1 m raster, under 40 degrees (the recipe's `about`:
  31 m). **The trench script's log reads "original walked to 62.1" for `B`** (its own measure of the highest ground
  walked to; the script's definition is not explained in the notes). The brief and the survey are the reading used.
- **Take D's cover:** the client's line "4 take the ground's layer on their shallow layer" (the desert's sand) against
  the evidence lane's and the orchestrator's reading of the stills that take D shows the rock tile all over and no
  sand. The notes do not reconcile them; take H's line reads "0 take the ground's layer, 4 ease their foot into the
  ground over 2.5 m".

**What moved.**

- **Hill `A`'s marker and spawn** (sol5scn1's 1 at (0, 215); sol6scn1's 3 at (0, 270)): the new outline is drawn in
  from the tail, so they stand on the floor. The check: in sol5scn1 the remake drops one of the two over `A` by at
  most 0.946 m (in both takes; the survey had it 0.95 m up on 8.5 degrees), in sol6scn1 by 0.000 m (the survey: 0.00
  m); the remade ground under one at most 0.0 degrees. No other marker or spawn is over a hill (0 of 7 over `B`, `C`
  and `D` in each run).
- **`B`:** take D, 15.3 m lower (46.8 against 62.1) and walked to its top, where the original's is reached by jump
  only; take H keeps 62.0 m, steeper (65.5 against 60.5 degrees, 49.3% of the faces over 40) and is walked to 46.1 m.
- **`A` in take D** carries 1.62 times the original's volume, and `C` 1.59 times; take H's `A` and `C` are 0.84 and
  0.72 times. In take D `A`'s three summits are one crest and its east end is 11.7 m lower (18.1 against 29.8).
- **The ground under the wall's roof**: never over the original's (rises at most 0.001 m in take D and 0.003 m in take
  H, over `A` and `D`); drops at most 15.885 m (D) and 7.670 m (H) on `A`, 7.024 m (D) and 3.647 m (H) on `D`.
- **Ways up:** none made. In take D every top is walked to; in take H all but `B`'s. The trench check on take H: `A`,
  `C` and `D`'s kept way is no trench (the way 0.6 to 1.8 m under the flank at most, 0% over 2 m; `B` has no way).
- **The look:** today's hills are faceted pyramids (a flat strip at `D`'s foot reads as a pale slab in today's
  stills). Take D is smooth rounded mounds in the rock tile; take H is rocky peaks rising out of sand (what I saw on
  the sheets, below).

**Built and checked.** The chain (evidence lane `e-sol`, `logs\chains.out`): the UV pass (`world_uv_unwrap.py`, 4
packages, all checked), the sidecars (4 generated and audited), `world-sheet-check --outline new --markers` **exit 0
on sol5scn1 and sol6scn1, 4 of 4 placements each, in both takes**, and the packages on the share, 16 files verified by
SHA-256 for each. How the check was run: the four hills with the markers files remade from the four hills' identity
packages (the archive's wall `TL1SAREN` is a structure in them); with the archive's wall as the only structure the
check counts it over `A` (3,306 footprint samples, ground 0 to 29.77 m) and `D` (737, 0.05 to 18.98 m) and reads the
ground under them as above. Packages (4 folders each, 16 files, SHA-256 in `dune-lods-1-sha.txt` and
`hill-lods-1-sha.txt`; the folder names are the same in the two takes, `tlamtska-edc90b6ca3737db4`,
`tlamtskb-2773fbefba8e9488`, `tlamtskc-80f61d7ae50c86b4`, `tlamtskd-3713dcb323cf130e`, the contents differ):

- take D `<imports-share>\remake\world\world-remake-3\sol\dune-lods-1\packages`;
- take H `<imports-share>\remake\world\world-remake-3\sol\hill-lods-1\packages`;
- before the UV pass, on scratch: `<lane-scratch>\world-remake-3\sol\build-rd1\packages` and `...\build-rh1\packages`.

**In the client** (build `p25-11-b773fd79`, this PC's RTX 3090; the climbs ran on `<lane-scratch>\world-remake-2\exe\
mercs-client-trace.exe`; the probes ask for the Catapult, which is the launcher's dry run's Mech). **Which levers made
the client draw the packages:** neither scene is in `REMADE_SCENES`, so the dry run's `MERCS_WORLD_ASSETS` reads
`original`; the runs set `MERCS_WORLD_ASSETS=remade` and put the take's `packages` folder first in
`MERCS_WORLD_ASSETS_DIR`, ahead of the dry run's three roots (`l12\lods-sig2-20261021`, `l12\lods-20261021` and
`l11\lods-2026-10-25b`, under `<imports-share>\remake\world`). Each run read "14 packages
read, 4 placements matched" and the take's triangles.

- **No probe failed.** 15 runs of the evidence lane's client batch, all exit 0 (`logs\client.out`).
- `sheet-stand` **passes** on both scenes in both takes: take D over 840 points of the drawn sheets every 16 m, the
  support the drawn surface (largest difference 0.00 cm), the player dropped onto the drawn surface (the log's point 1464)
  lands and stands on it, 13.4 m under the original's surface; take H over 835 points, the original's surface up to
  16.8 m above it (take D 19.8 m), the player (the log's point 2971) lands 16.4 m under the original's.
- `sheet-climb` **passes** on both scenes in both takes, 0 walls and 0 landings, and by its coordinates it climbs hill
  `D` only (the log does not name the hill): take D
  from (416, -177) to (299, -239) at 54.7 m (a rise of 54.7 m, steepest 0.68), walked 128.1 of 128.0 m, stands at 52.4
  m where the route is 52.4; take H from (221, -101) to (268, -254) at 51.5 m (steepest 0.69), walked 156.1 of 156.0 m,
  stands at 50.6 m (route 50.5). **No probe walked to `B`'s top, or onto `A`**, where the take D and take H differ
  most.
- The **self-test** (sol5scn1) **passes** in take D, take H and today's archive hills: 182 steps, "selftest: ok",
  **the same fingerprint 0x764c69399b12a0fd in all three** (the notes do not say why they are equal). The shading review
  passes (probes: all passed) on sol5scn1 (the build lane's stills, three ways) and on sol6scn1.
- `sheet-jump` and `sheet-ai` were not run.

**The GTX 960**: **not measured.** No run was made for this group.

**Stills** (row one is what he flies now, the archive's hills; the cameras: each hill from a Mech's eye in the arena,
hill `A`'s marker, one high view over the arena; `<lane-scratch>\world-remake-3\sol\views\views-sol6.txt`).
Absolute paths under `<imports-share>\remake\world\world-remake-3\sol\`: `review\sol5-hills-rows-1.jpg`
(sol5scn1, six cameras, three columns, today / take D / take H, no UV pass, from `renders\stills\`),
`review\e-sol-1\sol6-hills-rows-1.jpg` (sol6scn1, three cameras, after the UV pass and the sidecars, from
`renders\e-sol-1\`), `review\sol-hills-above-1.png` (the plan view). **What I saw on the two sheets:** In today's
column `A` is a faceted pyramid beside a second one of another texture, and `D` a dark faceted mass with a pale
vertical strip at its foot (in both scenes' `d-foot`; the evidence lane reads the dark straight edge at `D`'s foot as
the wall's cast shadow, by eye, in today's still too). Take D draws each hill as a smooth low
mound in one rock tile with a repeat visible from the high camera, no sand on it, `A` and `C` broad and low and `B` a
small cone. Take H draws rocky peaks with a ridged crest rising out of the sand, the sand reaching up the gentle
ground; `A` in the high view reads faceted and spiky, and `D`'s dark side is the roof's shadow. At the marker's
camera the pyramid beyond the Mech is a smooth long mound in take D and a sharp rocky peak in take H.

**Not measured**: a GTX 960 run; his flight client (the probes ran `p25-11-b773fd79` and a trace build); a flight; the Mac;
`sheet-jump` and `sheet-ai` on any hill; a Mech or an AI walked to `B`'s top in take D, or onto `A` in either take; the
scene's own player Mech (the probes fly the Catapult); a larger mesh budget for take H's `A` (3.39 m off the field at
worst; the brief says a larger budget would mend it, no trial of it is in the logs); a dune kind with more room for
`B`; the look with the cover or the look levers off; why take D's cover reads as it does; the relief round the hills
(the survey read it from 8-bit pictures); an arena fight beside a hill; Classic and a net game; the full archive suites
(they wait for his word).

## gra4scn1 and gra2scn1's tableland `TL1GRAVB` made anew (2026-12-06, `fleet/wr3-grab`, the world remake uplift's unattended night)

The one sheet `TL1GRAVB` of gra4scn1 and gra2scn1, **built and checked, unattended; not a default, and nothing
in this section is the owner's answer.** He was asleep: no word of his exists for this sheet, so the look was
chosen by the night's rules (the plan, design plan: his decision for the
same form, then the nearest accepted look) and the review asks him. Both scenes are in
`world_assets::REMADE_SCENES` as the October carve, and **no flight's roots hold the packages**: a flight draws
the carve until the roots are put ahead (below). The other sheet of the survey, `TL1GRAVA` (gra1scn1's plateau,
cone and pit), **is not built**: it was not this lane's and its choices (the pit, the plateau) are open; see
`notes\wr3-review-open.md`, section 3.

Branch `fleet/wr3-grab`, `9d175467` (the recipe; the options are `79230211` and `02b72ce3`), merged into the
round's branch `fleet/world-remake-3` as `5be1b8e0`. One build lane made it (`grab`, the longest lane of the
night), one evidence lane ran the chain and the client (`e-grab`, finished by `e-grab2`). Sources: the survey
`<lane-notes>\wr3-survey-gra.md` (the `TL1GRAVB` parts); the design
`notes\wr3-grab-brief.md`; the build lane's notes `notes\wr3-grab.md`, its measures on the share
(`<imports-share>\remake\world\world-remake-3\gra\review\final\measures-gra4scn1.txt` and
`measures-gra2scn1.txt`), and the check's logs (`...\gra\lods-1\check\check-gra4scn1.log`,
`check-gra2scn1.log`); the evidence lane's `notes\wr3-e-grab.md`; the orchestrator's `notes\world-remake-3.md`.
The build lane's report was sent to the orchestrator and is not among the files: figures are from its notes, the
measures and the logs and from the orchestrator's notes.

**What the sheet is** (the survey; what the plan had wrong is marked). The plan called it "gra4 and gra2's
crags"; the brief gave 499 ha under 10 degrees and 335 ha past 45. The 335 ha checks (334.8 ha of surface); the
rest does not:

- **It is not crags.** It is one **tableland of 467 ha, level at 279.2 m to 0.14 m**, in a west lobe (204 ha)
  and an east lobe (263 ha), ringed by **10.7 km of wall 279 m high** (62 to 80 degrees, median 70; the east
  side 46 to 50), and cut north to south by **one trench**, 300 to 500 m wide and 1.4 km long. The 499 ha is 467
  ha of tableland and 31 ha of the trench floor.
- **The trench is a ramp from the plain** (0 m at the north mouth, z about 100, 98 m of walkable ground there)
  **up to the tableland's level** (277 m at its head, z -1300), under 40 degrees all the way; the steepest face
  a walker must climb is 28.3 degrees (at the step near z -300). The lobes meet only through the trench head.
  The west wall of the trench is 44 degrees at its lowest stretch; the **east flank is 33 degrees from z -1300
  to -700**, a way from the floor to the east top 600 m long.
- **Every border lies on the floor** (10,735 m in 31 edges; the south side's 5,195 m at y -0.14, the rest at 0);
  nothing is in the air and nothing joins another sheet.
- **gra2scn1 places it exactly 10.0000 m lower**, so there the floor plane crosses the walls 10 m up: 3.10 ha of
  the sheet in plan lies under the plane (the walls' lowest 10 m, 2.06 ha, and the trench mouth, 1.04 ha).
- **The players.** gra4scn1 plays on the two tops (markers at (+/-300, -500), spawns at (-385, -415) and
  (+/-300, -500)) and has spawn 0 on the ramp at 240 m and **spawn 2 at (215, -415) on the east trench wall,
  51.5 degrees at 247 m**, which no walk under 45 degrees reaches. gra2scn1's player group (five markers, five
  spawns) stands on the ramp at 230 to 236 m, 300 m inside the head, with the enemy markers on the plain 920 to
  1,700 m north of the mouth. Both scenes' own player is a Timber Wolf (the survey, from `reference-scenes.md`).
  No structure stands over the sheet in either scene.
- **What draws today** is the October carve's L10 rebuild, 331,865 triangles
  (`<imports-share>\remake\world\l12\lods-20261021\packages\tl1gravb-9012039ec5162710`,
  the launcher's second root; `geometric-rollout.md` says 326,863, which the survey reads as the most one view
  looks at). The archive's own sheet is 239 triangles.

**The kind and why: rule 2, the nearest accepted look, and rule 1, his standing decision** (the plan's rules).
No word of the owner's exists for this sheet.

- **The mesa kind, one group, style `standard`: the two tops level plateaus, the walls made from their rim.**
  The nearest accepted look for a tableland held up by walls is sig1scn1's mesas ("somewhere between A and B
  would be ideal, perhaps some of each would be the right choice for variety. the 24,000 triangle budget for the
  mesa is acceptable", *sig1scn1's mesas*, above) and sig2scn1's canyon, which uses sig1's mesa kind: "your new
  canyon is excellent and it shall be the new default" (*sig2scn1's canyon*, above). The mountain kind and the
  butte kind were not built.
- **Every top bare** (`"dressing": "bare"`): his standing decision for tablelands and mesa tops, "No props on
  top" (*The mcc maps' canyon walls*, above).
- **The trench is kept as the way up**: the original's own; no new way up is made anywhere. (His "By jump only"
  in *sig2scn1's canyon* was for a top that had no walkable way; this one has the trench, so it is not his
  answer for this sheet.)
- **gra4scn1 the reference; gra2scn1, which places the sheet 10 m lower, its own variant cut at its floor.** The
  method's seat rule (a foot on the scene's floor, never a sheet under the plane: *The seat*, above) and ADR
  0216's precedent (*A package may be some scenes' own*: med1scn1's own package). The other reading of the seat
  rule, the highest floor any scene gives (gra2scn1's), would put a vertical skirt 10 m high along 10.8 km of
  foot in gra4scn1 and across the trench's mouth, shutting the way in from the plain there (the survey; the
  owner once objected to a skirting line of 0.28 m, *The seat*). **That reading was not built.**

**What the builder learned.** The mesa kind did not read this sheet as it stands (a tableland with a trench),
and the lane added four options to `build.py`, each off unless a group names it, each with a test
(`TrenchedTablelandTests`), and a fifth for a fault it found in the packager:

- **`plateau_above`** (metres over the floor): the original's gentle ground at or over it is handed to the kind
  as its plateau by name. The kind had found no plateau (trial t1): the tops and the ramp are one gentle apron
  joined to the floor through the mouth. Here 1.0 m, so the whole ramp is the tops' and no apron runs under the
  south rim.
- **`hold_floor`**: the original's trench floor (its faces under `slope` degrees and `below` metres, the pieces
  that touch the outline) held at the original's heights blurred `sigma` m, eased into the kind's ground over
  `fall` m and spilling on under the walls at `spill` degrees where the original lay as high, or no more than
  `spill_below` m under it. Without it the kind smoothed the ramp and left a wall of 4 to 27 m where it meets
  the tops.
- **`ledge`**: a level shelf at the original's ground under a point, the wall behind cut back `clear` m (an
  alcove) and the shelf running `radius` m round it. The kind's own rule for a spawn, a disc of gentle ground,
  dug the shelf out of a 75 degree wall and put the spawn 71 m lower, on 23.5 degrees.
- **`floor_cut`** (scenes): a variant cut at its scene's floor, the heights less the lift, the footprint where
  they stay over it (gra2scn1's 10 m).
- **`dressing_manifest`**: a group with no lid, tableland or canyon dropped its `"dressing": "bare"` before it
  reached `remake.json`; the trial's stills had 15,653 props on the tops. Found by the lane, mended in the
  packager.
- **Rain off for the group**: it cut a gully 18 m deep along the east trench wall's foot.

Seventeen trials (t1 to t17; the first on a 4 m cell, the last at 1.5 m). Two faults on the way: t12's bench 40
to 60 m wide at 240 to 249 m along the south rim by the head (the kind's apron fill run 200 m under the wall; a
softer apron, t13's `apron_sigma` 6, kept it), mended by t14 to t16 (`plateau_above` 1 m; `hold_floor` closed
over 6 m and spilling where the original lies up to 30 m under the floor: no bench, no cracks). t17 is t16 at
1.5 m and the recipe. Regressions on the lane's last commit (`grab3`): quick "12 the same, 0 differ, 0 failed",
exit 0; the groups "37 the same, 0 differ, 0 failed", exit 0 (the orchestrator's note: 54 tests). The
orchestrator's regression on the merge `5be1b8e0` (`orch\regress-m-final.out`) had its quick part at "12 the
same" and the groups still running when I read it.

**The recipe** `tools/remake/world_detail/gra-anew.json`: `"scenes": ["gra4scn1", "gra2scn1"]`,
`"reference_scene": "gra4scn1"`, the mesa kind, style `standard`, a 1.5 m cell, spacing 7 m, tolerance 0.5 m, at
most 80,000 points; the group `TL1GRAVB` with `plateau_above` 1.0, `hold_floor` (`below` 278, `slope` 30,
`sigma` 14, `fall` 12, `spill` 8, `spill_below` 30), `ledge` at (215, -415) (`radius` 22, `clear` 16),
`floor_cut` `["gra2scn1"]`; `variants.gra2scn1` the same group cut at its scene's floor, the package naming
`gra2scn1` in `only_scenes`. Each package built twice to the same bytes (`model.glb` the same as trial t17's;
the lane's `port_twice.sh`).

**The sheets as built** (the lane's `measures-*.txt` on the packages' mesh rasterised at 1.5 m; the original's
in brackets, for gra2scn1 the original cut at the model's 10 m):

| | gra4scn1, the shared package | gra2scn1, its variant |
| --- | --- | --- |
| Triangles (the carve 331,865) | 158,466 | 158,456 |
| West top, level within 1.5 m of the top and under 5 degrees | 199.7 ha (202.9) | 199.8 ha (202.9) |
| East top | 260.9 ha (262.6) | 261.0 ha (262.6) |
| Tops' height, least / median / most | 277.70 / 279.17 / 279.58 (278.89 / 279.20 / 279.20) | 267.70 / 269.17 / 269.58 (268.89 / 269.20 / 269.20) |
| Rim walls' slope, median, N / S / E / W | 78 / 77 / 77 / 77 (70 / 71 / 48 / 64) | 78 / 78 / 78 / 78 (70 / 71 / 48 / 64) |
| Trench walls, median | 77 (57) | 78 (57) |
| Rim behind the foot, 5% / median / 95% | 70 / 93 / 146 m (76 / 96 / 148) | 63 / 82 / 131 m (74 / 95 / 145) |
| Footprint | 625.4 ha (631.7) | 612.7 ha (628.6) |
| Volume | 1,515.3 M m3 (1,596.6) | 1,453.5 M m3 (1,533.6) |
| A walker from the mouth reaches both tops at a slope limit of | 22.3 degrees (24.6) | 22.1 degrees (24.6) |
| From the foot outside the trench | 70.0 degrees (68.8) | 70.0 degrees (68.8) |

The trench's widest walkable run under the tops (the shared package; the original's in brackets): at the mouth z
100 87 m (98); z 50 128 m (122); z 0 228 m (134); at the step z -250 308 m (183); z -650 350 m (388); z -1000
402 m (380); at the head z -1250 366 m (362). The mouth is wider than the 60 m the design asked for. The
variant's z 100 row reads 81 m (x 14 to 93) at 19 to 27 m, its lowest ground 0 m, where the original cut at 10 m
reads none; the notes do not say what the 81 m is. Its z 50 run is 114 m (the original cut: 122).

**The mesh against its field** (the measures' file; 95% / 99% / most, metres, at the field's nodes more than two
cells inside the outline): all 0.91 / 3.73 / **33.12** (the variant 0.81 / 3.47 / **49.20**); the trench floor
0.19 / 0.34 / 1.30 (0.18 / 0.33 / 0.78); the tops 0.09 / 0.14 / 6.85 (3.25); within 12 m of a marker or spawn
0.03 / 0.06 / 0.15 (0.04 / 0.08 / 0.92); **the walls 5.18 / 8.96 / 33.12** (5.05 / 9.09 / 49.20). **As on sig1's
mesas, the budget ends the meshing before the tolerance does**: the worst node is on the south wall by the head,
33 and 49 m off the field. Cracks: none (0 m2 of 37.5 ha, and of 36.8 ha, of the trench floor's ground over 40
degrees, in the field and in the mesh).

**What moved** (each for the owner to know):

- **Every wall about 77 degrees.** The original's east side stood at 46 to 50 degrees (median 48) and its west
  at 58 to 83 (median 64); the north and south at 70 and 71. The new walls are 77 to 78 on all four sides and on
  the trench's walls (the original's 57), and the 95th percentile is 84 to 85 degrees (the original's 79 to 83).
- **The east flank is now a wall.** The original's 33 degree flank, the second way to the east top (z -1300 to
  -700), is gone with the walls: the east top is reached through the trench's head only. From the foot outside
  the trench no top is reached under 70.0 degrees (the original's 68.8): no new way up. **A change of play**
  (decision 1 of the review).
- **The tops**: 199.7 and 260.9 ha within 1.5 m of the top and under 5 degrees (98.4% and 99.4% of the
  original's 202.9 and 262.6), the highest point 0.38 m over the original's 279.20 m (the check: 279.58 m).
- **The trench is wider** at its middle (228 m at z 0 against 134, 308 m at the step against 183) and about as
  wide at the mouth (87 against 98) and the head; the steepest face a walker climbs was not re-measured (the
  walk's limit is 22.3 degrees against the original's 24.6).
- **Markers and spawns.** The lane's notes: none moved more than 0.02 m. The check: gra4scn1 8 markers and
  spawns, 7 over the sheet, the remake drops one by at most 0.010 m; gra2scn1 18, 10 over the sheet, 0.003 m;
  the remade ground under one at most 6.8 and 6.9 degrees. **Spawn 2** (215, -415) stands on a level shelf at
  its own height, 246.97 m, with an alcove cut back 16 m behind it: the steepest face within 12 m is 51.5
  degrees in the original, 0.0 in the field and 5.1 in the mesh (the shelf is cut into the east wall: decision
  5). Whether anything walks to the shelf was not found out; the original's ground reached it by no walk under
  45 degrees either.
- **Structures: none** (0 in both scenes, the check). **Ways up:** the trench, kept; no other made.
- **The look** (the orchestrator's reading of `gra4-trench.jpg`, and mine of the build lane's three sheets and
  the evidence lane's two, below): the carve's walls are smooth faces banded in beds with a straight crest; the
  new walls are steep and cracked rock (very large tiles in the build lane's stills, which have no UV pass; a
  sensible scale after it, the evidence lane); the ramp reads as ground. **A dark band lies across the trench
  head** in the `trench-head` view (the lane's fault list; the evidence lane: a dark, nearly black band across
  the horizon at the floor where it meets the south rim, "thin at this distance but a hard line", today's still
  showing only ground there); its cause is not in the notes. The evidence lane also reads, in
  `trench-lower`, a darker seam across the new floor at mid distance: "not a hole or a gap; a change of
  floor look".

**Where two figures disagree.**

- **The outline inside the original's.** The measures' file reads the variant's farthest field node **4.50 m
  outside** the original cut at 10 m (the shared package 0.00 m); the check on gra2scn1 reads "outside the
  sheets' footprints 0.000 m" and covers 97.0% of its footprint (gra4scn1 99.0%). The notes do not reconcile
  them.
- **The carve's size**: 331,865 triangles (the packages' `remake.json`, the survey) against 326,863
  (`geometric-rollout.md`: the most one view looks at). The first is used.
- **The way up's figure**: the survey's steepest face a walker must climb, 28.3 degrees (faces), against the
  walks' least slope limit 24.6 degrees for the original (a face-and-step walk on a raster); the lane's note
  gives 24 on a 4 m raster. Different measures of the same ramp, not a conflict.

**Built and checked.** The lane's chain, each package twice to the same bytes, the UV pass
(`world_uv_unwrap.py`), the sidecars (`build_sheet_lods`: "generated and audited", "all packages complete", one
package each) and `world-sheet-check --outline new --markers` **on gra4scn1 with the shared package and on
gra2scn1 with its variant** (**the check does not read `only_scenes`**: a folder holding both packages fails
each scene; the client reads it). The check's own lines: gra4scn1 "1 of 1 placements keep a new outline", border
10,687 m all seated, deepest 0.000 m under the ground; gra2scn1 "1 of 1 placements keep a new outline", border
10,733 m (10,732.7 seated), deepest 0.000 m; the evidence lane's chain (`logs\chain.out`, run at 13:06:44 and
13:07:46) reads **exit 0 on both**, after the UV pass and the sidecars, and "chain done" at 13:07:49; its rerun
of the build matches the build lane's two ports (`build-1\rerun-same.txt`: 4 files, all the same by `cmp`).
Packages (one folder each, `tl1gravb-9012039ec5162710`, **the carve's own folder name**: 4 files, SHA-256 in
`lods-1\shared-sha.txt` and `gra2scn1-sha.txt`):

- shared (gra4scn1) `<imports-share>\remake\world\world-remake-3\gra\lods-1\shared\packages`;
- gra2scn1's own `<imports-share>\remake\world\world-remake-3\gra\lods-1\gra2scn1\packages`;
- before the UV pass `...\gra\packages-before-uv\shared\packages` and
  `...\gra\packages-before-uv\gra2scn1\packages` (`sha256.txt`, verified).

**In the client.** The roots: neither package is in any flight's roots. The launcher's dry runs for the two
scenes (`<lane-scratch>\world-remake-3\grab\dry\enhanced-gra4scn1.json` and `enhanced-gra2scn1.json`, build
`p25-11-b773fd79`, the Catapult) set `MERCS_WORLD_ASSETS=remade` and three roots, `l12\lods-sig2-20261021`,
`l12\lods-20261021` and `l11\lods-2026-10-25b` under `<imports-share>\remake\world`.
The three packages of one name (the carve's in `l12\lods-20261021`, the shared one and gra2scn1's own) are told
apart by the order of the roots and by `only_scenes`: **both new roots lead**, gra2scn1's own first.

**What the evidence lane ran** (`e-grab2` finished `e-grab`'s chain; the lane's notes `notes\wr3-e-grab.md`,
logs in `<lane-scratch>\world-remake-3\e-grab\logs\`; build `p25-11-b773fd79` on this PC's RTX 3090, the
climbs on the trace build `<lane-scratch>\world-remake-2\exe\mercs-client-trace.exe`; the Catapult, the
launcher's dry run's Mech; one `with-lock.sh gpu` hold, 13:08:00 to 13:10:06; the roots were scratch copies of
the two packages leading the dry run's three, each scene's own first; the share's copies it re-verified against
the SHA lists). The client read the packages as designed: gra4scn1 "1 drawn blocks remade, 158466 faces in place
of 168", gra2scn1 158,456; the carve's folder is named in both runs as "a second package of the same key ... not
read", so the carve is shadowed; in gra2scn1 the shared package is "not read" too and its own is. **No probe
failed**: every client run exit 0, every probe line PASS.

- `sheet-stand` **passes** on both scenes (the support is the drawn surface at every one of 24,427 points of
  gra4scn1 and 23,922 of gra2scn1, every 16 m, largest difference 0.00 cm; the player dropped on the drawn
  surface lands and stands on it, 183.6 m (gra4scn1) and 182.0 m (gra2scn1) under the original's surface at that
  point).
- `sheet-climb` **passes** on both: the share of the upward surface a Mech's feet meet as ground is 91% and 92%
  (the original's 82%); 0 of 8 (gra4scn1) and 0 of 12 (gra2scn1) climbs stopped short; walked up 34.7 m over 160
  m (steepest 4 m step 19.7 degrees) and 37.0 m (18.0 degrees), and down, never off the ground, no wall, no hard
  landing. **These climbs are the walks up the mouth's first 35 m, not to a top**: no probe walked a Mech up the
  trench to a top (the build lane's raster walk on the new mesh reaches both from the mouth at 22.3 degrees;
  that is not the simulation).
- The **self-test** (gra4scn1, the Catapult) passes with the new package and with today's: 182 steps, "selftest:
  ok" each; **the fingerprints differ**, 0x8fcbfbcd60de80ca new and 0x73f02555c3326358 today (the lane:
  different ground collision, 158,466 against 331,865 triangles, and a different dressing count). **The dressing
  placement digest and count differ too: 21,429 copies in 1,697 cells with the new sheet against 36,088 in 2,826
  with today's** (the lane: not looked into). That is 14,659 copies fewer, about the 15,653 props the trial's
  stills carried on the tops before `dressing_manifest` made them bare: my arithmetic, not a finding; whether
  today's carve carries props on its tops is not established.
- The shading review (the UV pass's runs, `renders\e-grab-1\uv\`, 25 and 23 pictures) passes on both scenes.
- `sheet-jump` and `sheet-ai` were not run.

**The GTX 960**: **not measured.** No run was made for this group (the R2 was the look lane's and the
mountains'). The nearest figure is sig2scn1's corridor (+2.87 ms of GPU over the carve with the mountains' look
on, walls filling the view); it is not a measure of this sheet, whose triangles are 48% of the carve's.

**Stills** (row one, the left column, is the October carve as the launcher flies it; the right column the new).
The evidence lane's two sheets have the UV pass and the sidecars:
`...\gra\review\e-grab-1\gra4scn1-today-vs-new.jpg` (five cameras: the mouth from the plain, the trench's lower
view, a west top's edge, the east rim's foot, the trench's head) and `gra2scn1-today-vs-new.jpg` (the mouth, the
south rim's foot, the player's ground on the ramp); the build lane's, which have neither, are under
`<imports-share>\remake\world\world-remake-3\gra\`: `review\final\gra4-trench.jpg` (gra4scn1: the
mouth from the plain, the trench's lower, middle and head views, the east wall),
`review\final\gra4-tops-walls.jpg` (a top's edge, the east and south rim's foot, a high view of the mouth and of
the south side), `review\final\gra2.jpg` (gra2scn1, a night scene: the mouth, the south rim's foot, the player's
ground on the ramp), `review\final\plan-above-gra4scn1.png` and `plan-above-gra2scn1.png`; earlier trials
`review\t12\`, `review\t17\`; the renders in `renders\now`, `take-t12`, `take-t17`, `take-port1`. **What I saw
on the build lane's three sheets and the evidence lane's gra4scn1 sheet:** from the plain the carve's mouth is
two smooth banded faces and the new one two steep cracked-rock faces with the gap between them (the mouth reads
as open); up the trench the floor reads as ground in both, the new in a different floor tile; at the head the
far end carries a dark band across the new floor and none in the carve; from the east foot the carve's side is a
smooth slope with a straight crest and the new a rocky ridge (the east side is no longer a gentle slope); the
south rim from far away is a vertical face with upright striations in place of the carve's horizontal bands.
gra2scn1 is too dark to read much in the sheet: the wall at the mouth and the south foot show as shapes, the new
variant's wall with a visible rock tile, and no gap or step shows at the mouth or the foot.

**Not measured**: a GTX 960 run; his flight client (the lane's stills and probes ran `p25-11-b773fd79`); a
flight; the Mac; a Mech walked up the trench to a top, in the simulation (the climb probe stops 35 m up); the
dressing difference on gra4scn1 (above); spawn 2's shelf (no camera showed it, and whether a Mech reaches it was
not found out); gra2scn1's foot along its floor (the night stills are too dark to read); the scene's own player
Mech (the Timber Wolf; the probes fly the Catapult); an AI walking the trench or the tops (`sheet-ai`); a jump
onto a top (`sheet-jump`); the cause of the dark band at the trench head; a larger mesh budget for the walls (33
and 49 m off the field; no trial of it is in the logs); the relief round the sheet (the survey read it from
8-bit pictures); why gra2scn1's variant lies 4.50 m outside the cut original in one measure and 0.000 m in the
check; Classic and a net game (they keep the archive's); the full archive suites (they wait for his word).

## mou1scn1's `T_1DSHLD`, the dish's mountain, made anew (2026-12-06, `fleet/wr3-dish` and `fleet/wr3-dish2`, the day after the unattended night)

`T_1DSHLD`, the one sheet the seven mountains' lane left the carve (*mou1scn1 and rec1scn1's seven mountains*,
above: "`T_1DSHLD`, the dish's mountain, is not built"; that sentence was true of the night only), made anew by the
mountain kind with a seam, a pit and a way up of its own. **Built, checked, flown by the owner and a default.** He
asked for it after flying the night's checklist; the lane built it in the afternoon (merged as `5af7fe24`), a second
lane mended its edge by the pit (`1d84adb2`), and he flew it in the day's build `wr3-1-e3056296`, on the default
line, and wrote: "This is great and ready to go, in my opinion." (checklist 2, *mou1scn1: the dish's hill, its arms
and its mount*). The sheet is in `mou1scn1`'s flight roots as `dish\lods-2` (the roots list of checklist 3
holds `world-remake-3\dish\lods-2\packages`; the launcher's entry puts the round's roots first, 18:27);
**Classic keeps the archive's hill** (it refuses remade sheets; lane smoke, 20:30), and a net game the archive's
terrain. The dish `T_1MNDSH`, the station, the mount and the arms are not part of this sheet and stay as they are.

Branches: `fleet/wr3-dish`, `d1cdacb4` (the builder's options, 9 `DishTests`), `8a141495` (the check's `filled`
region), `c45aa0ea` (the recipe), merged into the round's branch as `5af7fe24`; `fleet/wr3-dish2`, `4c967d30` (two
more options, 11 `DishTests`) and `3a0bf67f` (the recipe mended), merged as `1d84adb2`. Lanes: `dish` (Opus, the
build, 677k tokens), `e-dish` (Sonnet, the chain and the evidence), `dish2` (Opus, the mend, 303k), and `s-dish`
(Sonnet, a diagnosis of the collision round the dish: nothing edited). Sources: the survey
`<lane-notes>\wr3-survey-mou.md` and `wr3-review-open.md` section 2; the designs
`notes\wr3-dish-brief.md` and `wr3-dish2-brief.md`; the lanes' notes `wr3-dish.md`, `wr3-dish2.md`, `wr3-e-dish.md`
and `wr3-s-dish.md`; the lanes' measures files
(`<lane-scratch>\world-remake-3\dish\logs\measure-p3.txt` and `...\dish2\logs\port.txt`, which holds the final
measures); the checklist blocks `notes\wr3-e-dish-block.md` and `wr3-dish2-block.md`; the orchestrator's
`notes\world-remake-3.md` (15:30 to 18:24 and 21:30). The lanes' reports went to the orchestrator and are not among
the files: figures here are from the measures, the logs and the orchestrator's notes.

**What the sheet is** (the survey; what the plan had wrong is marked). The plan called it a
crater open to the floor. **It is a closed shell of 118 triangles, 1,319 by 1,590 m, 0 to 503 m**: a base cap at y 0
that looks down, a foot band up to a crease at 197.4 m, a wall band (to 77 degrees), and on top **one tilted plane,
the table**, 20.3 ha at 12.75 degrees, rising south from 314 to 503 m. In the table two openings: the dish's
12-sided seat (506 m across, 1,552 m of border **joined to the archive's dish within 2 cm**, y 348.8 to 460.5) and a
hole of 124 by 102 m under the HPG station, its border open in the air at 465.3 to 488.4 m, with only the base cap
below. The station stands in that hole (its lowest corner 465.31 m, its south edge up to 23.1 m below the table's
plane); each of the four arms' feet is buried 1.4 to 4.5 m in the table's rim (the arms' lowest corners 347.58,
401.73, 458.09 and 401.29 m); the mount stands over the dish only. The play is on the dish's southern ring
(marker and spawn at (311, -672)), not on this sheet. **The only way up under 40 degrees is one sector of the north
wall**: bearings 330 to 15 degrees from the dish's middle (337, -509), 700 to 900 m of foot at 34 to 39 degrees,
then 150 m of table to the dish's north rim; 42% of the sheet is reached from the floor under 40 degrees. Every
other bearing has 20 m past 45 degrees. No twin of it exists in the archive. The October carve draws 229,672
triangles. **The check could not pass the identity package** of this sheet alone, whatever was built: it read the
shell's base cap at 0 m as the ground under the station's shaft (lane `mnt`, 10:16).

**Why it was not in the night, and how it became a task.** The night's review held three open questions
(`wr3-review-open.md`, section 2): a held tilted table or a made plateau; the shaft plugged or kept; the sector's
width. After flying the seven mountains the owner wrote, of mou1scn1 (checklist 1, *5: mou1scn1 and rec1scn1's
seven mountains*): "This one is good, I'm not entirely a fan of the relatively flat sides of the hill leading up to
the dish and the collision volumes around the disk itself seem to be a bit janky. We might actually see if we can
make some further adjustments to this one. It technically might go a bit beyond the bounds we had initially set for
what should and shouldn't be touched for this mission, but I think a proper uplift may require that we go further
with it. The other mountains all look excellent otherwise, so no further work needs to go into those." The
orchestrator took the three questions by the plan's rules and that note (15:30); the collision was a separate
lane's (`s-dish`, then RULE 113, ADR 0234).

**The kind, and why** (the orchestrator's design, `notes\wr3-dish-brief.md`; the owner chose none of it for this
sheet, so each line says whose word it rests on):

- **The mountain kind, style `crags`, in the look of the seven**, sized from `TLAMNTND`'s lengths (410 m, three and a
  half times the out maps'): his "The other mountains all look excellent", and his word for rec2 and wou1's thirteen
  (*dou1, rec2 and wou1's thirteen*, above). `base` is on (the detail sized by the relief over a smooth base, not
  the 500 m over the floor). No strata, half the roughness.
- **The table stays a tilted plane**, held to the original's within 30 m of the dish's seat, the pit and each
  structure's footprint (less 2 cm), with a gentle made relief of 1.5 m further off. Rests on: "TL1MCCHA is ok"
  (the mcc maps' flat tops, *The mcc maps' dunes and flat tops defaults*, above), by likeness; a made plateau would
  have lost the dish's seat. **Applied by likeness, not his word for this form.**
- **The pit under the station: a pit with a floor** at 465.31 m, walls straight down from the rim. Rests on his
  "Fill" for lut1's crater pit (*lut1, lut2 and lut5's craters*, above), by likeness (that pit ran under the floor;
  this shaft is 465 to 488 m up under a structure).
- **The north sector keeps a way up across its width**, the original's heights held under 36.5 degrees, ribbed down
  the fall line; no other way is made. His "A way up to a top that had none: by jump only" (sig2) is not applied:
  this top has a way. The design asked at least 350 m of width at every height; **the original's own sector is
  narrower above 300 m (345 m wide at 300 m up, 255 m at 340), so the figure was met to about 280 m and the brief's
  350 was wrong for the upper part** (the lane's table, below; the orchestrator, 17:19).
- **The foot on the floor, inside the original's footprint**, as the seven were seated on mou1scn1's floor.

**What the builder learned** (`tools/remake/terrain_synth/build.py`, `mountain.py`, `mesh.py`; every option off unless
a recipe names it, each with a test in `DishTests`; the regression after each commit: the quick part 12 the same, the
groups 47 the same, 0 differ, 0 failed):

- **`seam`** (`sheet`): the group's border is held to a sheet that is **not remade** (the archive's dish): the
  dish's 12 corners and points about 7 m apart on its straight edges, each on whole centimetres within 0.2 cm of the
  edge, so the check reads it joined (the builder's `join` joins remade sheets only). Every point is an open-border
  corner and the package lists them as `seam_held_positions`, so the level-of-detail sidecars keep them (the lane's
  `lodcheck`: all 382 held positions pinned at both levels).
- **`pit`** (`at`, `floor`, `spacing`): the shaft becomes a pit floored at the station's lowest corner, its rim's
  points 3 m apart, walls of 222 triangles; it names its plan **`filled`** in the package.
- **`table`** (`edge_in`, `edge_out`, `roll`, `roll_way`, `ease`, `calm`, `edge_free`): the held tilted plane. Its
  edge rounds down into the walls (`roll` 40 m, 200 m in the way's sector, eased back over 30 m so a roll ends in a
  slope and not a step). **`edge_free` (10 m, from `dish2`, `4c967d30`)**: nothing is held hard within 10 m of the
  table's edge. Before it the table was held fixed to its very edge within 30 m of the pit, over walls that stood
  10 to 17 m lower: a step of 11.8 m in one 1 m cell at the pit's south-east corner (field 483.1 to 466.3 within
  4 m; the original 483.2 to 477.1, a rounded edge) and 11.1 m at the south-west; the mesh's 5 m point separation
  strung that step as **stepped ledges**, which he would have met on the table's south-east edge in `lods-1`.
  **The orchestrator's brief had blamed the mesh's points; the cause was the field** (`dish2`, 17:53).
- **`way`** (`centre`, `from` 330, `to` 15, `fall` 8, `slope` 36.5, `blur` 50, `ribs` 3, `cap` 37, `rough`,
  `rain`, `soften`): in the sector the original's heights blurred 50 m are held under 36.5 degrees from the
  outline with ribs 3 m high down the fall line; the mesh follows it to 0.3 m first (**`way_tolerance`**).
- **`ribs`** (`amp` 10, `depth` 25, `across` 70, `down` 400, `fade` 40, `above_original` 2): the cliffs' caps vary by
  10 degrees and gullies 25 m deep run in streaks down the fall line, so the walls are no single plane and never
  under the original's own face there by more than 2 degrees.
- **The mesh's `pit_reach` (60 m) and `pit_tolerance` (0.3 m)** (`dish2`): the mesh follows the ground round the pit
  first. Within 60 m of the pit the nodes over 1 m off the field fell from 351 (worst 7.72 m) to 4 (worst 1.30 m).
- **The check learned a `filled` region** (`world_sheet_check.rs`, `8a141495`, 2 tests, 41 pass; the client needs no
  change): a package may name a plan region as filled, where ground up to a structure's lowest corner buries
  nothing. Without it the station's shaft failed the structure rule whatever was built there.

**The recipe** the dish authoring recipe, built with `--only T_1DSHLD` (the dish stays the
archive's; `alone` keeps it out of the group its border would make): a 1 m cell, tolerance 0.25 m, 56,000 points,
`uv_tile_m` 16, structures clear 6 m, markers 12 m, fall 14, 20 degrees. Built from trial `t15m` (the first lane's
trials: `t0` at 4 m, `t1` to `t10` at 2 m, then `t9m` and `t11m` to `t15m` at 1 m) and then mended; **built twice to the same bytes** at each stage (`dish2`:
`build-p1` = `build-p2`, packages and fields, by SHA-256; 115 and 118 s). Its `about` is the fuller account and holds
both lanes' text. The package: `t_1dshld-3e8f6b5d1534e635`, 113,871 triangles, **0.496 of the carve's 229,672**.

**The sheet as built** (the final build's measures, `dish2`, mesh and field at 1 m; the original's in brackets):

| | New (original) |
| --- | --- |
| Triangles | 113,871 (229,672); levels 113,871 / 100,315 / 76,551 |
| Top | 501.37 m (503.12): 0.997 |
| Volume | 251.39 Mm3 (253.88): 0.990; without the pit, which the original has none of, 245.54: 0.967 |
| Footprint | 119.6 ha (122.2): 0.978; outside the original's 0 m2 |
| Plan area by slope band, ha (0-10 / 10-20 / 20-40 / 40-55 / 55+) | 1.4 / 16.5 / 39.4 / 22.6 / 39.6 (0.0 / 20.3 / 30.9 / 34.6 / 36.5) |
| Share under 40 degrees, over 45 | 0.480, 0.472 (0.418, 0.494) |
| Steepest face | 83.7 degrees, the pit's walls (90) left out (77.2) |
| Reached from the floor at 40 degrees | 0.450 of the sheet, highest 501.2 m (0.418, 502.8); at 45 degrees 0.470 (0.506) |
| The dish's north rim (337, -243) reached at 40 | yes (yes) |
| The way's least width in bearings 330 to 15 | **219 m at 340 m up (255 m at 340 m)** |
| The way's width at 10 / 100 / 200 / 280 / 300 m up | 696 / 622 / 493 / 365 / 333 m (693 / 588 / 461 / 368 / 345) |
| Mesh, worst node off the field (tolerance 0.25 m) | 4.41 m, 57,656 points; the field's census 4.73 m at (34, -1037), 99% of 1,182,955 nodes within 0.73 m |
| The seam | 228 held corners on the dish's rim, the farthest 0.132 cm off its edges; at every level of detail the border is within 0.11 cm of the rim |
| The pit | plan (344.18, -860.25) to (468.18, -758.16), floor 465.31 m, rim 23.10 m over the floor at most |

The way's width at each height the lane printed is in `dish2\logs\port.txt`; the figures above are from it. **The
first take's (`lods-1`, `build-p3`) read otherwise in these places**: top 500.87 m (0.996), reached at 40 degrees
0.447 of the sheet, the way's least width 210 m, worst node 7.72 m (at the pit's south-east), 100,553 and 76,959
triangles at the lower levels; `lods-2` replaces it. The two worst-node figures for the final (4.41 and 4.73 m) are two
censuses (the mesh's points, the field's nodes); the notes do not reconcile them.

**What moved** (each for the owner to know):

- **No marker, spawn or structure's ground moved but at the station.** The check (`dish2`): 11 markers and spawns,
  3 over the sheet, the remade ground drops one by at most 0.000 m, the steepest ground under one 0.0 degrees; 13
  structures stand over the sheet (63,410 footprint samples: 7,573 over a remade sheet, 55,837 on the floor), the
  ground under one **rises by at most 0.001 m** and drops by at most 454.227 m (the station's shaft: the original's
  ground there is the shell's base cap at 0 m, which the package's `filled` region declares). Each arm's foot: new
  less original at most 0.001 m (`S_1FOCLA` to `D`).
- **The table's edge is lower than the original's where it rounds down.** On the table (the original's faces under
  20 degrees; 20.3 ha), new less original within 12 m of the seam, the pit and the arms' and station's footprints:
  -8.375 to +0.001 m (4,105 cells, 99.49% within 0.3 m; the lowest at (478.8, -858.8), by the pit's south-east
  edge, which `edge_free` rounds); within 30 m: -9.054 to +0.191 m (9,797 cells, 99.30% within 0.3 m); further
  off -79.52 to +0.73 m. **3.60 ha of the table are more than 1.5 m under the original's plane, 2.18 ha more than 10
  m** (its corners rounded down where the way meets it, at most 80 m). The first take held the edge harder: -5.291
  m within 12 m, 99.83% within 0.3 m.
- **The way up is a smooth fan.** It is held at 36.5 degrees (the original's is 34 to 39) and "cannot carry more
  relief and stay under 40" (the lane): the way is rock-mottled by the look where the carve was one tile, but it is
  smoother than the walls beside it. It is 219 m wide at its narrowest against the original's 255.
- **The south and east walls still read as broad faces from afar** (the orchestrator on the sheets, 17:19); the
  ribs break them close up. The owner's word on that is below.
- **The table is sand, where the carve's is cracked rock.** This is the mountains' look, not the package: the look's
  ground layer (`ground:1`, `any`) draws the floor's ground on a mountain's gentle ground, **his own rule**
  (ADR 0211: "myb1's mountains should take the ground too. I think that should be the general rule for our mountains
  in all scenes moving forward." and "ground on the soil mountains too."). With `MERCS_SHEET_COVER=off` or
  `MERCS_MOUNTAIN_LOOK=off` the table reads as rock, as the carve's. `dish2` tried a package's own steep band
  (`slope_band_degrees` 8 to 12 and 11 to 14 in `remake.json`): **the client reads the band but the mountains' look
  ignores it on a mountain, and pixels were identical in all six cameras**, so the rock needs a client change, which
  was not made. His word: "Fine as it is now. Sand is good." (checklist 2, *For your word*).
- **The south face**: asked whether it was enough or wanted more relief, he wrote "It's good enough." (checklist 2).
- **A dark rocky blotch at arm A's foot** (about (336, -243), flush ground at 12.8 degrees, the same as the table):
  the sheet's rock showing where the ground layer thins. **Cause not attributed.** It goes with the cover off or the
  look off (`e-dish`).
- **The pit is an open shaft round the station**, as it is today: no wall draws from inside, the same in every
  variant (`e-dish`).
- **Faces drawn in mou1scn1** (with the seven mountains' `lods-2`): 183,717 where today's carve gives 299,518
  (`e-dish`; the carve's 229,672 are this sheet's, and 183,717 less 113,871 is the five's 69,846: my arithmetic).

**Built and checked.** The chain, twice (`e-dish` on `lods-1`, `dish2` on `lods-2`): the UV pass (1 package, all
checked), the level-of-detail sidecars ("generated and audited"), `world-sheet-check --outline new
--markers` **exit 0 on mou1scn1, 6 of 6 placements** (the seven mountains' `lods-2` and this package; the dish the
archive's; with the lane's check exe built with `8a141495`'s change), the border seated 4,767.6 m and joined 1,571.5 m (within 0.0013
m of `T_1MNDSH`), 0.0 m failing, deepest 0.000 m under the ground, the highest corner 501.37 m (503.12). The package
is on the share at `<imports-share>\remake\world\world-remake-3\dish\lods-2\packages` (4 files,
`lods-2\sha256.txt`, verified by SHA-256); `lods-1` is the first take and is superseded.

**In the client** (the lanes' stills and probes ran the day's trace and flight builds on this PC's RTX 3090; the
block's build is `p25-11-b773fd79`; the notes do not name the build of each probe):

- `sheet-stand` **passes** (the support is the drawn surface; the earlier diagnosis read 9,819 points at 0.00 cm on
  the carve). `sheet-climb` **passes its own 156.0 of 156.0 m** (from 0 m to 83.1 m, 0 walls, 0 landings, at the
  bearing 339 degrees, the way's west part), **but the stock probe walks at most 120 m past a border**, so it
  cannot say a Mech reaches the rim.
- **The lane's own mesh walk** (2.5 m raster, `e-dish`, on `lods-1`): the north rim (337, -239) is reached from the
  floor at a 37 degree step limit (the carve's: 36), 565 m long, steepest 10 m stretch 37.3 degrees at (336, -126);
  at 40 degrees the path starts at (336, 326) and rises 346.8 m. **No lane walked a Mech in the client to
  the rim.** The checklist asked him to walk all the way up; his answer is below, and the notes do not say he did.
- `sheet-jump` **fails by design** for a Catapult: the table is 338.6 m over the take-off (the Catapult went 270 m up
  and landed 530 m off); the summit's auto top fails the same way.
- The **self-test passes** with the new and with today's sheet, **the same fingerprint `0xe7bd43296a400b5f`**
  (`e-dish`). Not run: `sheet-ai`.

**The GTX 960**: **not measured** for this sheet. The nearest figure is the seven mountains' (+0.51 ms over the
carve on a plain between two of them, with the look on; *mou1scn1 and rec1scn1's seven mountains*), which holds
neither this sheet nor a view that fills with it.

**His words after flying it** (checklist 2, on the default line of mou1scn1 in build `wr3-1-e3056296`, the hill
made anew; the review's last section gives them with the rest): "This is great and ready to go, in my opinion. As an
aside, I have just realized as well that our Missile trackers don't properly compensate for targets that are
traversing up or down a slope and so the seeking behaviour either over or undershoots targets in this scenario, we
should fix this as a separate task." (RULE 115 followed; ADR 0236.) On the table: "Fine as it is now. Sand is good."
On the south face: "It's good enough."

**Stills** (row one is what he flew before, the carve). Under
`<imports-share>\remake\world\world-remake-3\dish\review\`: the first take `dish-p3-rows.jpg`,
`dish-p3-own-rows.jpg`, `dish-p3-above.png`, `dish-p3-slopes-walk.png`, the crops `dish-p3-crop-seam.png` and
`dish-p3-crop-pit.png`; the evidence lane's `e-dish\e-dish-survey-rows.jpg`, `e-dish-own-rows.jpg`,
`e-dish-mine-rows.jpg`, `e-dish-table-levers.jpg`, `e-dish-pit-inside.jpg`, `e-dish-crop-blotch-a.png`,
`e-dish-crop-seam-east.png`, `e-dish-crop-pit-ridge-b.png`; the mend's `dish2\dish2-rows.jpg`,
`dish2-crop-pit-se-40-b.png` (the ledges gone, a continuous crest sharper than today's rounded edge: the
orchestrator, 1:1), `dish2-field-mesh-before-p3.png` and `-after-p1.png`, `dish2-band-trial.jpg`. The survey's plan
pictures: `<lane-scratch>\world-remake-3\s-mou\survey\crater-mou1scn1.png`, `plan-zones-mou1scn1.png`,
`plan-height-mou1scn1.png`, `plan-slope-mou1scn1.png`. What the orchestrator read: the mountain from the plain is
`crags` with no repeated tile, the north way a smooth fan, the south walls still broad faces from afar, the table
sand, the pit's south-east edge a stepped, ragged crest in `lods-1` and a continuous one in `lods-2`.

**Not measured**: the GTX 960 and the M2; `sheet-ai` on the new sheet; any walk of a lane's Mech in the client up
the north way to the rim (his flight is the evidence); the coarser levels in a still; the blotch's cause; the
sim's real body size and the collision as drawn against this sheet (RULE 113 is the arms' and the mount's, ADR 0234);
Classic (the archive's hill) and a net game; the full archive suites (they wait for his word).

## gra1scn1's `TL1GRAVA` made anew (2026-12-06 evening, `fleet/wr4-gra1`, the world remake uplift's evening round)

The one sheet of gra1scn1's town: a crescent plateau held level behind a bedded wall, one ramp up from the north, an
apron to the floor, and a cone in the middle with a crater in its top. **Built and checked; behind a lever and not
a default. The orchestrator's reading, after the evidence lane's stills: "not ready to be a default; it goes into the
next flight by a lever, with these faults named" (23:37). No word of the owner's exists on the sheet as built**:
the third checklist's line 7 (build `wr4-1-4600bbff`) is where he is asked, and it is not flown as of this writing
(2026-12-07, in the early morning). His one word is on the design, below. The scene is in `world_assets::REMADE_SCENES`
drawing the October carve; **no flight's roots hold the package unless a lever puts its folder first.**

Branch `fleet/wr4-gra1`: `724a2053` (the builder's two options and their tests) and `038f7bd1` (the recipe),
merged into `fleet/world-remake-4` as `308250bc`. Lanes: `gra1` (Opus, the build, 602k tokens), `e-gra1` (Sonnet,
the chain, the stills and the probes, 326k; it overwrote the build lane's dry-run JSON in the build lane's scratch
with the same dry run at a later stamp, and says so). Sources: the survey
`<lane-notes>\wr3-survey-gra.md` (the `TL1GRAVA` parts) and `wr3-review-open.md` section 3;
the design `notes\wr4-gra1-brief.md`; the lanes' notes `wr4-gra1.md` and `wr4-e-gra1.md`; the build lane's measures
`<lane-scratch>\world-remake-4\gra1\logs\port.txt` (and `measure-t1.txt` to `measure-t14m.txt`, one a trial);
the evidence lane's `lod-diff.txt` and `cone-band.txt` on the share (below); the checklist block
`notes\wr4-e-gra1-block.md`; the orchestrator's `notes\world-remake-3.md` (21:40 to 23:37). The lanes' reports went
to the orchestrator and are not among the files: figures here are from the logs, the notes and the orchestrator's
entries.

**What the sheet is** (the survey; the plan's description was wrong). The plan said gra1's ground was "mostly 10 to
20 degrees". **It is a crescent 1.9 km long with a pyramid in it**: a plateau at 33.62 m in three pieces (21.3, 6.3
and 2.9 ha, exactly level, with 2.5 ha more of gentle ground); round it an edge wall 10.1 m high (5,040 m of rim,
3,430 m of it past 40 degrees); outside that an apron of 10 to 14 degrees to the floor; and in the crescent's middle
a five-faced pyramid 178.9 m high with a square pit in its top (floor 147.62 m, 54 by 54 m, 31 m deep, walls 44 to
67 degrees). **Ten churches and seven tanks stand on the plateau on exactly level ground**, 31 and 36 cm over it,
none buried. Three piers lie up the plateau's north ramp (pier B's seaward 40% is off the sheet). The plateau is
reached only by its north ramp (550 m, 20.4 degrees at worst); the south and east are wall. The cone's faces are
walked to the crater's rim at a 37.6 degree limit; the pit's floor is not walked. Spawn 3 at (787, 72) stands on
22.8 degrees with 70.5 degrees within 12 m (over the 20 degree rule already). The October carve draws 107,808
triangles. **Only gra1scn1 places the sheet** (the check on gra2scn1 to gra5scn1 with this package finds 0
placements; a load before the build showed gra1scn1 taking `TL1GRAVA` from the carve's root).

**The kind, and why.** The orchestrator showed the owner the sheet from above and told him what it is (a crescent
plateau 34 m up where the town stands behind a 10 m wall, reached by one ramp at the north; a cone 179 m high in its
middle; a square pit 54 m across and 31 m deep in the cone's top that no Mech walks into), and recommended: "keep
the pit as a crater, since a volcano-like cone reads better with one and nothing walks there, and make the plateau
a rock table with its wall, since the mission plays around that wall" (the brief, `notes\wr4-gra1-brief.md`). **His
word, at 21:43: "That all sounds good to me."** (at 21:40 he had written "I might need clarification on the pit
and plateau that you're referring to on gra1 before I can give that my go-ahead".) His standing decisions applied:

- **The plateau a rock table with its wall**: wol's slabs ("a rock table with one made ramp", *wol1 to wol5's low
  hills*, above), at this scale; the beds scaled from the kind's 14.5 m (for 19 m tables) to a 10 m wall.
- **The pit a crater**: lut1's craters' look (*lut1, lut2 and lut5's craters*); the owner's "Fill" for lut1's pit
  is **not** applied: that pit ran under the floor, and this one is in a cone's top.
- **The cone by the mountain kind** in the look of the mountains he accepted (the mou-rec authoring recipe's `standard`),
  its faces still walked to the crater's rim. "A way up to a top that had none: by jump only" is not applied: the
  ramp is a way up the original has.

**What the builder learned** (`tools/remake/terrain_synth/build.py`; no kind fitted the three forms, so two options,
each off unless a group names it, each with a test in `TerraceCraterTests`, 2 pass; the regression after them: 67
tests OK, the quick part 12 the same, the groups 47 the same, 0 differ, 0 failed):

- **`terrace`**: the kind reads the body (the original at or over 33.62 m) sunk 10 m near its walls; afterwards the
  table is held level (exactly within 12 m of every structure and marker), the rest of the body at least at it,
  and where the original's step is a wall, a bedded wall of 10 m (wol's table beds scaled, ledges of 0.6 m) from a rim
  drawn back about a metre and broken on joints, eased into the kind at the non-wall edges. With **`ramp`** the
  original's north ramp is held (blurred 6 m, the original's own at the table's edge, out to 2 m inside its edge,
  rising from the outline at no more than 20 degrees); **`points`** keep the original's ground round the markers
  and spawns off the plateau (a cone of 17 degrees round each; at a wall's very foot, spawn 3, the original's own
  within 6 m); **`foot`** puts the wall's foot on the original's apron.
- **`crater_top`**: the pit is filled to the summit (`fill` 178.91) and on out as a cone of 33 degrees for 60 m,
  held by the kind round the crest (`hold`, blurred 14 m); after the kind a crater is cut in it: a dished floor at
  147.62 m, a wall of 55 degrees up to the kind's own ground on a ring of 51 m, the floor reaching out to its foot
  where the crest is low, so nothing walks into it.
- **Faults found and mended in the trials** (`t1` to `t14m`; 2 m, then 1 m from `t11m`): `under`'s reach of 6 m
  dropped church H 7 m (reach 2 m now); the crater's lip ringed the cone with a cliff (removed: the crest is the
  kind's own ground); the kind's top eroded 15 to 30 m under the summit (`fill`, `fill_slope`, `fill_reach`,
  `hold`); bays for markers beside the walls made a way up the east horn at spawn 3 (removed: a point at a wall
  keeps the original's ground within 6 m); the ramp's blur left a step at the table's edge (the original's raw
  there); the kind's apron lay 2 to 7 m under the original at the wall's foot (`foot`); the kind's outline, 8 m in,
  stood the north ramp 3 to 7 m under the original (pier A 7 m in the air: the ramp's own ground now runs out to 2 m
  inside the original's edge); wol's scaled ledges of 1.5 m made a stair a 1 m walk climbed at 44 degrees (ledges
  0.6 m).

**The recipe** the gra1 authoring recipe (its `about` holds the options' values): the mountain kind,
`standard`, with `base`, `crags` off, ridges at 200 m, rain one drop a node, `held_capped`, `under` (2 cm, reach 2 m)
for the piers; a 1 m cell, tolerance 0.25 m, 26,000 points; `uv_tile_m` 16, structures clear 6 m, markers 12 m, fall 14,
20 degrees. Built from trial `t14m` (`fill_reach` 60, `fill_fall` 36) **twice to the same bytes** (`port-1` =
`port-2`, packages and fields; 112 and 107 s; the `model.glb` is `t14m`'s). The package: `tl1grava-05dbdeb7f321d318`
(its key `TL1GRAVA` is the carve's: the client reads the carve's as "a second package of the same key, not read"
where the new one leads).

**The sheet as built** (the build lane's measures; the original's in brackets):

| | New (original) |
| --- | --- |
| Triangles | 51,058 (107,808); levels 51,058 / 47,664 / 39,216 |
| Cone's top | 175.13 m at (513, -493) (178.91): 2.1% low; the crest 160.8 to 175.3 m, median 174.3 |
| Crater | floor 147.72 m (147.62); crest radius 51.0 m, floor radius 29.1 m |
| Plateau | median 33.620 m (5% 33.52); 0.930 of it within 0.05 m of level (1.000); 28.08 ha exactly level (30.05) |
| Volume | 40.84 M m3 (41.90): 0.975 |
| Footprint | 124.47 ha (129.30): 0.963; outside the original's 0 m2 |
| Plan area, ha (<10 / 10-20 / 20-40 / 40-55 / 55+) | 46.8 / 50.8 / 22.6 / 2.9 / 1.3 (50.4 / 54.6 / 17.7 / 4.7 / 1.8) |
| Share under 40 degrees | 0.966 (0.953) |
| The wall: drop within 9 m, 5% / median / 95% / least | 9.2 / 10.9 / 12.5 / 4.2 m (8.4 / 11.1 / 13.6 / 3.6) |
| The wall: steepest face within 6 m, 5% / median / least / most | 75 / 79 / 63 / 82 degrees (47 / 66 / 42 / 79) |
| Wall rim cells with no face past 45 degrees within 6 m | 0 m (5 m) |
| The table reached from the floor at a slope limit of | 19.5 degrees (19.9); the way arrives on 947 m of its edge (1,755) |
| The crest reached from the floor at a limit of | 33.8 degrees (34.3); at 37.6 degrees the highest ground 175.1 m (178.9), inside the crater 0 m2 (0) |
| Reached from the floor under 40 degrees | 119.4 of 120.0 ha (122.3 of 122.6) |
| Mesh, worst node off the field (tolerance 0.25 m) | 6.64 m (place not found by the build lane; the evidence lane puts it at (911, 174)) |

**The wall is a wall** (the build lane's walk on its raster). With the ramp's box and the cone's ground both shut, the
table is reached over the walls at none of the limits 35, 40, 44 and 50 degrees; the original's walls open at 50, five
places near (879, -270) to (886, 233) on the east. With the ramp's box shut alone the town's piece is still reached at
a limit of 30.4 degrees (the original's 29.7), the walk coming onto the piece near (138, -465), (110, -573) and
(2, -545): by the notes' wording a way through the cone's ground, as in the original.

**What moved** (each for the owner to know):

- **Markers and spawns** (the check, 15 of them, 14 over the sheet): the remade ground drops one by at most 0.023 m;
  the steepest ground under one is 22.9 degrees. The build lane's rows: the markers and spawns on the table (markers
  1, 3, 4, 5, 6; spawns 1, 4, 5, 6, 8) stand at 33.61 or 33.62 m, moved 0.00 to 0.01 m; marker and spawn 2 at (872,
  -13) 19.09 m (19.11, moved 0.02 m); spawn 7 at (-555, -264) 17.33 (17.31); spawn 3 at (787, 72) 22.81 (22.82).
  **Spawn 3** keeps the original's ground and its
  near-vertical face: the steepest face within 12 m is 76.4 degrees (the original's 70.5). A bay tried there
  opened a way up at 35 degrees and was removed.
- **Structures** (41 polygons in the check): **the ground under one rises by 0.000 m at most.** The ten churches and
  seven tanks (the plateau's) are 0.00 to 0.02 m under the original's ground, the lowest corner 33.93 or 33.98 m over
  a table of 33.62. **The piers' ground drops, never rises: pier A's `S_1PIERA` by up to 1.644 m and `SA1PIERA` 0.894 m,
  pier C's `S_1PIERC` 0.924 and `SA1PIERC` 0.927 m, pier B's under 0.52 m** (the check's own most lowered: 1.647 m).
- **The ramp is the one way up** (the build lane: 19.5 degrees to reach the table, the original's 19.9; the
  evidence lane's own mesh walk reaches the table up the north ramp from the bay at a 20 degree limit on a 2.5 m
  raster, 21 degrees wide). A Mech that jets into the crater leaves by jets only (the build lane).
- **The look** (the orchestrator on the nine cameras of `gra1-t14m-rows.jpg`, which has no UV pass): the wall reads
  as a bedded cliff; the crater as a round natural crater where the original is a square pit; **the cone is a
  rounded dome where the original is a sharp pyramid** (the brief asked for no five faces, but the silhouette's
  landmark apex is gone); huge cracked tiles before the UV pass; a darker band 70 to 100 m from the crater (the
  evidence lane's block says 60 to 110 m).

**What the evidence lane measured of the dome and its band** (`cone-band.txt`, rings round the crater's middle
(536.8, -449.3), new against original; the flank's slope):

- From 60 to 110 m out the new flank is a **steady 35.5 to 37.6 degrees** (median per 10 m ring) where the original's
  medians run 37.4 to 43.6 (a ring's 95th percentile 47.8 to 53.9): the share past 45 degrees is 0.0 to 0.4%
  against 13.6 to 47.0% in the original. The notes do not say what holds the new flank at that slope.
- The rings from 40 to 60 m are the crater's wall and the crest (past 45 degrees 83.6% against 54.4% at 40 to 50 m).
- The cone's top is 3.8 m under the original's, and 1,027 m2 lie within 2 m of the crest against the original's 738:
  a broad summit, no apex.
- **The look draws rock where the flank stands at 36 to 38 degrees and soil below about 35**: a rock cap over a soil
  skirt, which is the "dark band" and most of why it reads as a small dome where the original is a broad pyramid in
  one rock (`e-gra1`, 23:37). After the UV pass the cone still carries cracked plates 15 to 30 m across over its upper part.
- Streaked rock on the near-vertical wall at the east arm and beside spawn 3 (the worst node, 6.64 m, is at (911, 174)
  on that wall: a near-vertical face shifted sideways); **the plain at the wall's foot is the relief's sand where the
  carve drew its own tile.**
- The stills are the flight build's client of the afternoon, **with this evening's default look (his pick, one scale)
  the plates will differ**; the evening's checks and the third checklist are the later look.

**Built and checked.** The chain (`e-gra1`, 23:14): the UV pass (1 package, all checked), the level-of-detail sidecars
("generated and audited"; the `model.glb` unchanged by them), **`world-sheet-check --outline new --markers` exit 0 on
gra1scn1, 1 of 1 placements** (the border 6,561 m, 6,560.8 seated, none joined, 0.0 m failing, deepest 0.000 m under
the ground; no border sample and no corner over the ground more than 0.05 m; covers 96.3% of its footprint; the ground
under the 41 structure polygons rises 0.000 m at most), with the tableland's packages. The copy on the share (4 files,
`lods-1-sha.txt`, verified by SHA-256): `<imports-share>\remake\world\world-remake-4\gra1\lods-1\packages`;
before the UV pass `...\gra1\packages-before-uv\packages` (`sha256.txt`). The evidence lane wrote a rerun of the build to compare
with the share's packages by `cmp` (`rerun-same`); its result is not in the notes. **Level 1 against level 0** (1 m raster): worst 0.888 m (4 cells over
0.5 m, at (-584, -57)); the plateau wall worst 0.888 m, 99% 0.028; under the structures worst 0.135 m (`S_1PIERA`).
**Level 2**: worst 3.872 m at (-515, -104) (the ramp's west edge; 1,233 cells over 0.5 m), the plateau wall 99% 0.777 m,
under the structures worst 0.493 m (the piers; the churches and tanks under 0.01 m); no gaps at either level.

**In the client** (build `wr3-1-e3056296`'s dry-run environment for row one; the probes on this PC's RTX 3090; one GPU
lock hold; the Catapult):

- `sheet-stand` **passes**: the support is the drawn surface at 4,847 points, 0.00 cm (the original's surface stood
  up to 25.9 m above it).
- `sheet-climb` **passes its own 144 m, but not on the ramp**: the stock probe's 12 climbs are on the west side (from
  (-627, -447) at 0 m to (-486, -404) at 23.6 m, steepest 4 m step 24.2 degrees), and it walks at most 120 m past a
  border. **No probe walked a Mech up the ramp into the town.** The evidence lane's own mesh walk (2.5 m raster of
  level 0) reaches the table up the north ramp from the bay at a 20 degree limit: from (-201, -161) at 0.4 m to
  (-249, -329) at 33.6 m, 187 m long, rise 33.2 m, steepest 10 m stretch 22.6 degrees at (-201, -261). That is not the
  simulation.
- `sheet-jump`: a Catapult **jumps onto the table** (`MERCS_PROBE_TOP -200,-400`; pass: 45.6 m up, 11.7 s, stands at
  33.62 m) and **not onto the crest** (fails by design: its jets spent at 14.8 s, down at 102 m, 93.9 m off the top).
- The **self-test passes** with the new package and today's, **the same fingerprint `0x360bf669f29aef24`**; the
  dressing's placement digest differs (`7473102595b21657` new, `5033c147bbba5e73` today). Faces drawn in the scene's
  remade blocks: 116,907 (`TL1GRAVA` 51,058) against today's 173,657 (107,808).
- Not run: `sheet-ai`.

**The GTX 960**: **not measured** for this sheet (its triangles are 47% of the carve's: 51,058 of 107,808).

**Stills** (row one is today's flight, the carve). Under
`<imports-share>\remake\world\world-remake-4\gra1\review\`: the build lane's `gra1-t14m-rows.jpg` (nine
cameras, no UV pass), `plan-above-t14m.png` and the crops `crop-wall-at-church.png`, `crop-ramp-head.png`,
`crop-crater-rim.png`; the evidence lane's, with the UV pass and the sidecars, in `e-gra1\`:
`e-gra1-find-cone-today-vs-new.jpg` (the dome and its band), `e-gra1-find-node-today-vs-new.jpg` (the worst node),
`e-gra1-find-spawn3-today-vs-new.jpg`, `e-gra1-lane9-today-vs-new.jpg`, `e-gra1-own-plain-today-vs-new.jpg`,
`e-gra1-own-table-today-vs-new.jpg`, `e-gra1-extra-ramp-church-today-vs-new.jpg`,
`e-gra1-extra-wall-from-foot-today-vs-new.jpg`, and the 1:1 crops `e-gra1-crop-*.png`. The survey's plan pictures:
`<lane-scratch>\world-remake-3\s-gra\survey\plan-height-A.png`, `plan-zones-A.png`, `plan-slope-A.png`,
`plan-gra1scn1.png`, `crops\crop-A-peak.png`.

**How it flies, and what he is asked.** By a lever only: `-Levers @{ MERCS_WORLD_ASSETS='remade';
MERCS_WORLD_ASSETS_DIR='<imports-share>\remake\world\world-remake-4\gra1\lods-1\packages;...' }`, the new
folder first and the launcher's roots as its dry run prints them behind it (the full line is checklist 3's line 7,
`<worktrees>\FLIGHT_CHECKLIST_WORLD_UPLIFT_3.md`). The orchestrator's question to him there:
walk the north ramp up into the town (no probe walked all of it), along the wall's foot, and up the cone to the
crater's rim, and say what the cone should be: **as built, or the pyramid's peak and one rock surface.** A mend would be
a recipe change on the same kinds (`terrace`, `crater_top` and the mountain kind's options), not a new kind.

**Not measured**: his flight client with this evening's look (the stills are the afternoon's); a flight; the M2 and
the GTX 960; `sheet-ai` (an AI walking the ramp or the town); a Mech walked up the ramp in the client; the worst
node's place from the build lane's raster (the evidence lane's reading is its own); the cause of the sand at the wall's
foot (the relief's sand where the carve drew its own tile: read by eye); the dome's cap and band against a changed
look (a recipe or a look change is not tried); Classic and a net game (they keep the archive's); the full archive
suites (they wait for his word).

## gra1scn1's `TL1GRAVA`, a second take with the original's cone (2026-12-07, `fleet/wr5-cone`, the uplift's fourth session)

The take as built (above) drew the cone as **a small dome wearing a rock cap** where the original is a broad
truncated pyramid in one rock (the orchestrator's reading of `e-gra1-find-cone-today-vs-new.jpg`). This second take
keeps the plateau, the wall, the ramp, the apron and the round crater as built and gives the cone the original's
silhouette. **Built and checked; behind a lever and not a default; nothing merged.** Lane `cone` (Opus). Recipe
the gra1-cone authoring recipe; the gra1 authoring recipe is left as it is (the take as built, a row of the
regression). Notes and the checklist block: `<lane-notes>\wr5-cone.md`.

**What was wrong, and why (seen).** The as-built recipe rebuilt with the field recorded after every step
(`probe_steps.py`; its package the same bytes as `port-1`'s), along four profiles through the crater's middle
(536.8, -449.3) beside the original's (`steps-asbuilt.png`, `steps-asbuilt.txt` on the share, below):

- **The dome is `crater_top`'s fill.** `crater_top_input` (`build.py`) lays a cone of `fill_slope` 33 degrees from
  the crest's radius (51 m) out `fill_reach` 60 m, then falls at `fill_fall` 36 degrees, and keeps the higher of it
  and the original: over a pyramid whose faces stand at 40 to 47 degrees it stands **+7 m (north), +21 (east), +24
  (south) over the original 110 m out**, a shallow shoulder over a steep foot. The `hold` (blurred 14 m) keeps it
  round the crest; the kind's mass, rain and caps keep its shape.
- **The walk's caps hold the flank at 36 to 37.5 degrees.** The original's cone faces are under 40 degrees on most
  of the 60 to 110 m rings, so the kind reads them as walked ground (`mountain.py`, `walk0`, `walk_limit` 40): the
  scree's limit there is `walk_slope` 36 and the caps `walk_cap` 37.3 (no gradient past 39.5). After the kind's
  `summit_held` scaled the top down (its ridges had stood 11 m over the summit), the `hold`'s blend put the filled
  summit back and **`held_capped` capped it again at 37.3** from the ground below: the 60 to 110 m rings 36.9 to
  37.7 degrees with nothing past 45, the north face 11 to 16 m under the original, the top 3.8 m low.
- **The cap and the skirt are the mountain look's band** (`crates/mercs-client/src/hardware/mountain_look.rs`,
  `mountain_slope_weight`, lines 1464-1506, and `FOLD_WEIGHT`'s copy): on a mountain (`world_assets::mountain_of`,
  the recipe's kind) under `strata` or `field` (the default look) the steep rock's weight is
  `smoothstep(1 - cos(20 + push), 1 - cos(36 + push), 1 - |n.y|)`, `push` = the 29 m wander (+-7 degrees), the beds
  (+-6, and -10 eased in from 40 to 120 m over the floor: the summits bare), the field's ridges (-10) and troughs
  (+10). A package's own `slope_band_degrees` is not read under `strata` or `field`. So a flank held at 36 to 37.5
  draws rock high up and soil where a push lifts the band past it. `TL1GRAVB` is a mesa (`mountain_of` false: the
  sheet's own material band); the mou-rec authoring recipe's mountains are the mountain kind, the same band. **The geometry
  mends it**: on the cone above its break (the original's ground at or over 86 m, outside the crater) the share past
  36 degrees is 82% in the original, 66% as built, 75% in the mend (past 43: 52 / 20 / 39%; over 120 m past 26: 100
  / 98 / 100%). No client change and no package value were needed.

**What changed.** One option more in `build.py`, `crater_top`'s **`cone`** (`CRATER_CONE`, `crater_cone_of`; off
unless a group names it; test `test_a_crater_cone_puts_back_the_originals_flank_and_crest`). After the kind (and
`terrace_of`), before the crater is cut: within the cone (the original's ground at or over `above` 80 m, within
`reach` 200 m of the crater's middle, and the pit; eased into the kind's ground over `fall` 40 m outside it) the
ground is **the original's own form smoothed 10 m** (`blur`): the pit first filled by each bearing's flank run on
inward from the original's crest (the crest's radius, height and fall read on 720 bearings, smoothed 6 degrees round
them), so a plane stays a plane and the crest keeps its height, and never over the crest's own height; read through
a wander of 10 m at 120 m **along the contours alone** (the arêtes bend, the faces keep their heights); inside the
crest falling to the crater at `lip_slope` 55 degrees; with **the kind's own detail** on it (its ground less its blur
of 8 m, at most 3 m either way, none at the crest and all of it 15 m out, and none on faces gentler than 32 to 37
degrees, so the way up keeps its slope). The crater is then cut by `crater_top_of` as before, with the cut's own
`crest_radius` 40 m, `floor_radius` 25 m, `radius_wander` 0.05 (`cone.crater`; the kind read the group's own), so
its crest lies inside the original's. Everything else, the seed and the kind's ground with it, is the gra1 authoring recipe's.

Six trials (`<lane-scratch>\world-remake-5\cone\trials`): t1 (2 m, relief everywhere: the crest walked at 36.1
degrees), t2 (2 m, less relief on gentle faces: 36.5), t3 (2 m, none there: 33.1; the first sheet), t4 and t5 (1 m:
the detail's blur 20 -> 8 m, it had carried the dome's curvature; the wander along the contours, it had moved faces
in and out by 3 to 5 m), t6 (1 m, the lip at 55 degrees where 35 had left 1,048 m2 of walked ground within 2 m of the
crest). The recipe is t6, built **twice to the same bytes** (`port-1` = `port-2`, packages and fields; `model.glb`
the same as t6's). Regression after the tool edit: tests 68 OK; `regress.sh ... quick` "12 the same, 0 differ, 0
failed" exit 0; `regress_groups.sh` (see the lane's report).

**The measures** (the mesh rasterised at 1 m; "crest" the ground per degree of bearing 20 to 80 m out):

| | As built | The mend | The original |
| --- | --- | --- | --- |
| Cone's top | 175.13 m | 178.58 m | 178.91 m |
| Crest min / median / max | 160.6 / 174.2 / 175.1 m | 175.8 / 178.0 / 178.5 m | 178.4 / 178.5 / 178.8 m |
| Ground within 2 m of the crest (walked at 37.6, `measure.py`) | 1,027 m2 | 698 m2 | 738 m2 |
| Flank, ring medians 60-70 / 70-80 / 80-90 / 90-100 / 100-110 m | 37.5 / 37.6 / 37.6 / 36.4 / 35.5 deg | 36.1 / 39.5 / 40.8 / 41.7 / 41.5 | 37.4 / 37.9 / 39.3 / 43.6 / 43.6 |
| Share past 45 degrees on those rings | 0 to 0.4% | 4 to 31% | 14 to 47% |
| Rings 110-140 m, medians | 40.8 / 43.5 / 44.7 | 44.5 / 44.9 / 43.9 | 46.7 / 46.7 / 46.7 |
| Profiles r 50-180 m, N / E / S / W, against the original | -16.3..+0.8 / -4.2..+12.6 / -4.1..+22.0 / -6.1..-1.8 m | -4.0..+2.1 / -1.4..+1.6 / -1.5..+3.6 / -1.4..+0.2 | |
| Outline, orthographic, from the east / south: mean, most under | 8.5, -18.4 / 5.3, -8.2 m | 2.1, -4.5 / 1.5, -4.6 m | |
| Outline in the still from 600 m east / south, mean against the carve's | 8.5 / 4.5 px | 1.4 / 1.9 px | |
| Cone above its break past 36 / 43 degrees | 66 / 20% | 75 / 39% | 82 / 52% |
| The crest reached from the floor at a limit of | 33.8 deg | 32.0 deg | 34.3 deg |
| Inside the crater reached at 37.6 | 0 m2 | 0 m2 | 0 m2 |
| Crater floor | 147.72 m | 147.67 m | 147.62 m |
| The table reached from the floor at | 19.5 deg | 19.7 deg | 19.9 deg |
| Volume | 40.84 M m3 | 40.90 M m3 | 41.90 M m3 |
| Triangles | 51,058 | 51,058 | 107,808 |

**What moved.** Outside a 250 m circle round the crater's middle **the synthesis's field is the take as built's node
for node (largest difference 0.000 m; the footprints equal)**. The meshes differ there by the mesher's budget
(26,000 points, spent where the field needs them; the cone's new faces take some): 99% of nodes within 0.27 m, 99.9%
within 1.3 m, the largest 6.1 m on near-vertical wall faces (a vertex moved sideways), on ground under 45 degrees
the largest 5.6 m beside a 77 degree wall, 99.9% within 0.61 m. The check (`world-sheet-check --outline new
--markers`, gra1scn1, with the tableland's packages) **exit 0**, 1 of 1 placements: the markers and spawns dropped by
at most 0.023 m (as built), the ground under one at most 22.8 degrees; the 41 structures' ground rises 0.000 m at most
and drops at most 1.647 m (the piers, as built). `measure.py`: the markers and spawns moved -0.02 to +0.02 m (as
built); the churches and tanks 0.00 to 0.02 m under the original; the piers' ground lowered as built (pier A up to
1.644 m). The table, the wall (drop 9.2 / 10.9 / 12.5 m, faces 75 / 80 / 63 / 82 degrees), the ramp (19.7 degrees)
and the ways onto the table: as built.

**Built and checked.** The chain: UV pass (1 package, all checked), the sidecars generated and audited, `model.glb`
unchanged by them, the check exit 0, the copy on the share verified by SHA-256 (4 files):
`<imports-share>\remake\world\world-remake-5\cone\lods-2\packages`. (The stills and probes below
flew `lods-1`, the same recipe written with CRLF line ends before its commit: its `model.glb` and sidecars are
`lods-2`'s byte for byte; only `remake.json`'s recipe hash and the manifest differ.) In the client (build
`wr4-1-4600bbff`'s dry-run environment, the mend's folder first, `MERCS_JOYSTICKS=off` and `MERCS_PAD=off`, the
RTX 3090): `sheet-stand` passes; `sheet-climb` passes (its 12 climbs on the west side, 144 m); **the self-test
passes with the fingerprint `0x360bf669f29aef24`**, the same with the launcher's default the same hour (the dressing's
placement digest differs: `69e4250b5c65b5b9` against `5033c147bbba5e73`).

**Stills** (row one the launcher's default, the carve; row two the take as built): under
`<imports-share>\remake\world\world-remake-5\cone\review\`: `cone-mend-rows.jpg` (default, as built,
t3, t5, the mend; six cameras: the four of `e-gra1-find-cone-today-vs-new.jpg`, one from over the town's churches, one
from behind the player's spawn; t3's last two are from cameras later moved, one behind a church and one inside the
player's Mech), `cone-t3-rows.jpg`, `cone-t5-rows.jpg`; the 1:1 crops `crop-mend-east.png`, `crop-mend-highsouth.png`;
the outlines measured in the stills `outline-mend-cone-east-600.png`, `outline-mend-cone-south-600.png`; the plan,
profiles and outline `cmp-port-plan.png`, `cmp-port-profiles.png`, `cmp-port-skyline.png`; the steps
`steps-asbuilt.png`; the measures `port.txt`.

**What is still off.** The outline is the original's (above), but **from the high cameras and close up the cone
still reads rounder than the faceted carve**: its arêtes are smoothed 10 m and the look's rock plates (cells 15 to 30
m) round the eye's reading of the faces; the crest's corners in the outline from 600 m east stand up to 9 px (about
3 m) under the carve's. The crest's height wanders 175.8 to 178.5 m where the original's is level at 178.4 to 178.8
(the round crater's crest radius inside the original's square-ish crest line: a lip inside it). Not measured: the
GTX 960 and the M2 (the triangles are the take as built's 51,058); `sheet-ai`; a Mech walked up a face in the client;
his flight.

**How it flies.** By a lever only, the mend's folder first and the launcher's roots behind it (the full line is the
checklist block in the lane's notes): `-Levers @{ MERCS_WORLD_ASSETS='remade'; MERCS_WORLD_ASSETS_DIR='<imports-share>\remake\world\world-remake-5\cone\lods-2\packages;...' }`.

## buz1scn1's mesa made anew at the height the mission draws it (2026-12-07, `fleet/wr5-buz`, the uplift's fourth session)

**His words**: "buz1's changes are already pretty good and the lowered mesa is my doing, by choice. Just needs a remake
pass for the mesa". The lowered mesa stays (`RULE` 44's `Mesa::Mended`, 100 m; `MERCS_BUZ1_MESA=authored` and `w12`
the controls); nothing of the rule changed. **Built and checked; behind a lever and not a default** (buz1scn1 is not
in `world_assets::REMADE_SCENES`). Lane buz (Opus); notes `notes\wr5-buz.md`, brief `notes\wr5-buz-brief.md`, the
survey `notes\wr3-survey-buz.md`.

**The frame, and how it was settled** (`8c7ef3454`). The plan's reading was to make the package from the faces the
mission draws, so that "the proof passes". It does not, read in the code: neither proof reads the package. The
drawing (`world_assets::pair`, `block_runs`) and the collision (`mercs_app::sheet_collision::place`) both prove the
**archive's** `POLY`, placed by the placement's matrix, against the world's faces and triangles to the bit; a package
is found by the archive `POLY`'s key and cannot carry another original. `buz1_mesa::shape` reshapes all five sheets
(the walls drawn in, the top down 1,759.04 m, the seams closed, `clip_overlaps`, `clip_pits`), so no package of them
is ever placed. The least change:

- `mercs_app::buz1_mesa::lowered_frame`: a package of one of `SHEETS` whose own top lies under `TOP_REGION` (made in
  the lowered frame: the sheets turn about `y` alone, so a package's height says its frame) is placed **without the
  archive's proof where the world drew the mesa Mended**, and refused under `authored` and `w12`; every other package
  is proved as before. Called at the two proof sites. Identity packages (the mended faces themselves) were placed,
  drawn (901 faces for 755) and collided (`sheet-stand`: the support is the drawn surface at 3,203 points, 0.00 cm);
  under `MERCS_BUZ1_MESA=authored` both refused ("made in buz1scn1's lowered frame, and the world drew the mesa
  otherwise"). The flight build's client and this lane's draw today's buz1scn1 the same to the pixel (46 stills).
  The identity drawn remade differs from today's in the remade sheets' look (materials, normals), not in shape.
- `mercs-remake world-export --buz1-mended`: the five sheets as `shape` leaves them, by the game's own code (assembled
  and shaped as `world.rs` does, proved against `world::assemble`'s faces to the bit before a byte is written), taken
  into each sheet's own frame by the inverse of its placement (back within 0.004 units), under the archive `POLY`'s
  key. Without the flag the export is byte for byte as before (16 of 16 files against the survey's and the chain's tool).
- `world-sheet-check --buz1-mended`: the check judged the archive's 1,859 m originals too (an identity of the lowered
  mesa: "drops one by 1759.040 m", exit 1). With the option the originals are the mended drawn faces and buz1are1's
  top placements are lowered as `buz1_mesa::lowered` does: identity exit 0, 5 of 5, structures and markers 0.000 m.
  Seams join within 1.5 cm under the option: the five are turned 301 degrees and each package's corners lie on the
  whole centimetre of its own frame, two lattices that miss each other by up to 0.6 cm (1.11 cm seen on B to C).
- A scene not in `REMADE_SCENES` flies remade by `MERCS_WORLD_ASSETS=remade` (the lever wins over the default) with the
  packages' folder first in `MERCS_WORLD_ASSETS_DIR`.

**The builder** (`tools/remake/terrain_synth/build.py`, two options, each off unless a recipe names it, each a new
function with one guarded call; `TurnedMesaTests`, 2 pass; the regression: the quick part 12 the same, the groups the
same, 0 differ):

- **`offsets: 'turned'`** (`offsets_turned`): the five sheets' offsets in `TL1CRCLA`'s frame fall off the whole
  centimetre and `offsets_of` refuses them; measured and not rounded, each sheet's corners rounded in its own frame
  when written.
- **`hold_kept`** (`held_kept`): the mesa kind takes `keep` and never reads it (`mesa.py`), so `hold` and
  `hold_above` held nothing on a mesa: the original's ground is laid back over the kind's where `keep` holds it, by
  its weight, inside the new outline.

**The design, the rule behind each choice** (`world_detail/buz1-anew.json`, from the mended export and markers):

- One group of the five (`join`), a block 1,049 by 1,090 m, 100 m tall, the walls by sig1's mesa kind in its middle
  style (*his decision for the same form*: "somewhere between A and B would be ideal"; one style a group, so the
  middle and not a mix) scaled from a 200 m wall to this 100 m one 22 m wide in plan: a cap of 28 m at 85 degrees,
  beds of 14 m at 76 with benches 0.3 of a bed, rim wander 8 m at 70 m, flutes 2.5 m at 14 m, the foot 3 m, no apron
  (as sig2's free-standing mesas), `rim_inside` so the rim never stands out past the original's. Images: `most`.
- The top and its trenches held (`hold_above` 0.9 of the height: the top at 100 m and the trench floors at 90.21 m;
  `hold_inset` 3 m, `hold_fall` 3 m, so the rim may wander inside a 3 m band), laid back over the kind
  (`hold_kept`), the structures held (`hold`); *the trenches kept as they are* (no decision of his fits: a question
  for him), *the rim as it is* (no lip), *the runway's tiles the archive's* (shared with seven scenes).
- Trials (all `world-sheet-check --outline new --buz1-mended` exit 0 from t3 on): t1 walls only (2 m); t2 the top
  held by the mesh's `hold_tolerance` (1.2 M triangles, and the structures cleared to the floor: no `hold`); t3
  `hold` (the top 83% within 1 cm: the kind reads no keep); t4 `hold_kept` (2 m: top 100.000, trenches 90.210); t5,
  t6 the foot band by the scree fringe (a way up 29 and 13 m: refused); t7 the foot eased 10 m (no change); t8 = t4 on
  a 1 m cell, the recipe, built twice to the same bytes.

**Measures** (1 m raster in `TL1CRCLA`'s frame; new | the lowered original):

| Measure | New | Lowered original |
|---|---|---|
| The top's level area (within 1 cm of 100 m, under 1 degree) and height | 57.7 ha at 100.000 m | 59.5 ha at 100.000 m |
| The original's level top kept within 1 cm | 97.7% (the rest the 3 m rim band and the rim's alcoves) | |
| Trench floors (85 to 99.5 m, under 10 degrees) | 10.16 ha at 90.210 m | 10.28 ha at 90.210 m |
| Trench ground (85 to 99.5 m) within 5 cm of the original's | 83.4% (the rest where trenches meet the rim) | |
| The wall's lean by band, median: foot 0-29 m / wall 29-72 / cliff 72-89 | 67.8 / 77.8 / 85.2 degrees | 68.6 / 78.3 / 84.4 |
| The wall's plan by band | 3.38 / 3.16 / 0.43 ha | 3.80 / 2.84 / 0.51 ha |
| The wall's run in plan, rim to foot, median (10th to 90th percentile) | 21.3 m (17.7 to 24.8) | 22.4 m (18.4 to 25.0) |
| The wall's plan area past 55 degrees | 75% | 99.6% |
| Footprint, volume | 85.6 ha, 79.4 M m3 | 86.4 ha, 80.2 M m3 |
| Walked to from the floor | 4 m up | 0 |
| Triangles (with level-of-detail sidecars) | 58,823 | 667 (972 after `shape`'s cuts) |
| Structures' ground (28 rows on C and D, 35 in the check's count) | moved 0.000 m | |
| Markers and spawns over the mesa (player's start, Nav Alpha) | dropped 0.000 m | |

**What iva3's mesas taught, checked here**: the mesa kind's wall came out gentler than the original's there (33 to
50% of its plan past 55 degrees against 89 to 98%); here 75% against 99.6%, the beds' benches the gentle part.
A gap between two sheets read as outline: the seams' hairline (under 0.6 cm, the two cm lattices) is not dug (no
dip on the top along it; 0.3 to 0.4 ha of 1 m raster points fall in it, mm from the two sheets' edges).

**Built**: `<imports-share>\remake\world\world-remake-5\buz\lods-1\packages` (UV pass, sidecars,
`world-sheet-check --outline new --buz1-mended --markers` exit 0 on buz1scn1, 20 files verified by SHA-256).

**In the client** (this lane's client at `8c7ef3454`, the world remade, `MERCS_JOYSTICKS=off`, `MERCS_PAD=off`): 5
placements drawn remade, 58,823 faces in place of 755, collided remade (878 original triangles out, 58,823 in);
`sheet-stand` passes (the support the drawn surface at 3,198 points, 0.00 cm; dropped on it, the player lands);
the self-test passes with the fingerprint of today's flight, `0x5803a607e78c7cd6` (the self-test's 182 steps stand on
the held top, whose ground is the original's to the centimetre: inferred, not traced). Stills from the survey's 26
cameras, row one the scene as it flies today: `<imports-share>\remake\world\world-remake-5\buz\renders\sheets\rows-1-outside.jpg`
and `rows-2-top.jpg`. **Faults seen first**: thin dark slits down the walls (the flutes' deepest folds, seen from the
foot: `wall-up-ne`, `out-north-foot`); the cap's image streaked vertically at the rim (`rim-down-south`, `rim-east`:
the upper wall nearly sheer under a plan mapping); from the east the rim reads rounded and the beds barely show
(`out-east-foot`); the trench ramps and the rim band take the walls' paler image where the top's cracked floor was
(`top-nav-pit`, `top-start-hq`: `material: 'most'` and the slope pair). Not measured: the GTX 960; a Mech walked from
the player's start into Nav Alpha's trench and out; `sheet-climb`, `sheet-ai`.

**How it flies.** By a lever only: `MERCS_WORLD_ASSETS='remade'` and the take's folder first in
`MERCS_WORLD_ASSETS_DIR` (the full line is the checklist block in the lane's notes). `MERCS_BUZ1_MESA=authored` or
`w12` refuse the packages and draw the archive's.

## iva3scn1 and iva5scn1's two mesas `TL1IVAME` and `TL1IVAMF` at 1.5 m (2026-12-07, `fleet/wr5-iva-final`, the uplift's fourth session)

**What they are.** Two islands, each a dead-level plateau at 258.38 m (403 and 414 ha) walled 258 m down to the
floor all round, hills on it (15 on `ME`, 4 on `MF`: F hill 1 a crescent table with a level cap at 403.54 m, F hill 4
a block with a marker and a spawn on its cap), four ramps (two into the canyon, two carrying the road out), the road
part of each sheet's mesh (`ASPHALTI`), the bridge's two ends on the rims. The survey is
`<lane-notes>\wr3-survey-iva.md`; the design, the orchestrator's, is
`notes\wr5-iva-design.md` (each choice there names the rule behind it: the mesa kind in the ice table's look, iva2's
`TL1IVAMD`; the hills by the mountain kind, his "Mountains, ranges: the mountain kind" applied to iva1; the road kept a
road in a second material, the nearest he flies being the carve's kept road; the bridge's ends held, a structure never
buried deeper; the four ramps kept ways down). Lanes `iva-form` (`ME` and the builder's `seat`), `iva-f` (`MF`, a seated
hill's held top and way, `close`) and `iva-road` (the road) built them at a 3 m cell; lane `iva-final` (Opus) took them
to 1.5 m with the rim wall made anew. **Built and checked; behind a lever (with `MERCS_SHEET_COVER='off'`, below) and
not a default; nothing merged.** Recipe `tools/remake/world_detail/iva35-anew.json`; notes and the checklist block
`<lane-notes>\wr5-iva-final.md`.

**The rim wall: what made it gentle (seen).** The coarse trial rebuilt with the field recorded after every step of
the kind and the builder (the builder unchanged, the mesa kind's own source re-run with a snapshot after each step:
`steps.py`; its package the same bytes as the trial's), the wall's plan share past 55 degrees read at each step and in
profiles at four places a sheet beside the original's (`wallsteps.py`; `look\*-wallsteps.png` on the share):

- **Already at the kind's own wall step it was 0.498** (the mesh 0.497; the original's 0.889): nothing after the
  kind made it gentle, and the rim wander, the flutes and the beds' wander were not the cause (each off: 0.47 to 0.49).
- **A third of the wall's plan was not the wall** (0.32): the kind's wall has one slope (`wall_slope`), so it ran
  about 78 m from the rim wherever the original runs 75 to 130 m (`ME`) and 42 to 165 m (`MF`); in front of it the
  kind's talus (33 degrees, up to `talus_share` of the height, here up to 50 m) filled the rest to the outline.
- **In the wall itself a quarter was gentle** (0.25): the benches and the faces' shoulders and toes. A bed's face is
  a smootherstep, gentle over a third of its run; in one dimension (`fall1d.py`) a wall of such faces with no bench at
  all is 0.68 to 0.70 past 55, so no setting of the kind's beds reaches three quarters with a bench.
- The mesh's budget took a few points more (0.70 on the field, 0.66 on the mesh at 100,000 points): the hills took
  41,000 points to the 0.25 m tolerance and the wall's error stayed over 1 m on a sixth of it.

**The mend: two of the mesa kind's options, off unless a recipe names them** (`terrain_synth/mesa.py`; tests
`CliffTests`):

- `face_ease` (`eased_face`): a bed's face straight, eased at its shoulder and toe over that share of its run each
  (a quadratic, so the slope is continuous), in place of the smootherstep.
- `wall_fit` (`wall_fitted`, `wall_fit_reach`): the wall's slope fitted node by node to the run the original gives it
  there, from the rim to `wall_fit` metres short of the outline, or of a ramp's side where a ramp runs down the wall
  (`wall_fit_gentle`, 46 degrees: the original's ground under that joined to the outside; beside a ramp the run is its
  flank's, not the ramp's length), averaged over the wall's band by `wall_fit_sigma` (20 m), held within
  `wall_fit_range` (40 to 85 degrees). With `wall_fit_bench` (metres) the benches are that wide wherever the run is,
  and every face, the cap's too, has the one steepness the run leaves: over `MF`'s 165 m runs a sheer cap over fitted
  beds had left the beds' faces under 55 degrees (0.60 past 55; 0.70 with the cap fitted).

As built: a cap of 60 m and three beds of 66 m (four courses; the beds' wander 5 m), benches 4 m, `face_ease` 0.05,
`wall_fit` 2 m, the faces about 73 degrees at `ME`'s median run (92 m) and about 60 at `MF`'s longest (165 m), the rim
wandering 12 m and never out past the original's (`rim_inside`, `rim_bias` 2 m), the foot 6 m, the outline 3 m in.
The profiles beside the original's (`look\finalme-wallsteps.png`, `finalmf-wallsteps.png`): the new wall on the
original's line from rim to foot, four faces and three narrow benches, no talus.

**The other faults the coarse trials left, and what became of them.**

- *The ramps* (`hold_floor`'s `foot_slope` 34 as the trials had it): `E ramp 1` 34.0 degrees against 32.0, `E ramp 2`
  30.0 against 30.0, `F ramp 1` 34.0 against 26.0, `F ramp 2` 34.0 against 34.0. **Not mended**: the steep place is
  the toe at the outline (`neck_f.py`: the cells that shut the way at 31.5 stand 3 to 5 m up within metres of the
  outline), where the held floor's cone rises at `foot_slope`; a cone gentler than a ramp's own slope lowers the
  whole ramp to it and cuts its top (lane `iva-f`, `foot_slope` 26: the top of `F ramp 1` at 48 degrees). A cone limited
  to the foot's first metres would be a new option; not built.
- *The crags' fins* (E hill 10, E hill 15): gone with the point budget and the softening; the mesh's worst error on any
  hill 1.4 m (`ME`) and 6.9 m (`MF`), from about 30 m.
- *The hills' steepness*: softened by the styles' own `soften` (standard and hill 3 m, swell 4 m; the crags take the
  standard's). F hill 3 (a swell) is 19.5 degrees at its steepest (12.9); every hill but E 15 is walked to its top
  under 40 (E 15 48.5, its original 34; the survey: not walked to under 40 or 45). **The steepest faces of the standard
  and hill hills stay over 45** (51 to 71; F hill 2 70.5): slivers of one or two square metres where the field is 16 to
  37 degrees (`steepest.py`); a hill's plan past 45 is tens of square metres.
- *The seams*: F hill 1's held cap eased over 12 m and F hill 4's over 10 m (their caps held 97% and 98% within 0.5 m),
  E hill 9's spawn disc eased over 24 m (the spawn 0.06 m under the original's, 29.9 degrees within 12 m against 27.0).
- *The road* (lane `iva-road`'s option on both sheets): with the UV pass's own chart, as the carve's road (`road`'s new
  `uv` word: `pass`; `kept`, the default, keeps the original's road UVs, `uv_kept`), and on `MF` its added footprint
  3 m inside the original's edge (`road`'s new `inside`; from one cell in, the road's tail drew the outline's corner
  0.545 m past the original's edge at 1.5 m and the check failed). **Under the default levers the road draws as snow**
  (the client decides a sheet's cover once a run, `resident_world.rs`): these sheets fly with `MERCS_SHEET_COVER='off'`.

**The measures** (the coarse trial's in brackets; the original's ground; the carve's triangles):

| `TL1IVAME` | new | original | carve |
| --- | ---: | ---: | ---: |
| triangles (level 0, the road's 2nd primitive in) | 195,164 | | 435,963 |
| footprint | 663.8 ha | 667.5 ha | |
| the wall past 55 degrees (plan) | **0.717** (0.497) | 0.885 | |
| the wall past 40 | 0.842 | 1.000 | |
| the wall's run 5 / 50 / 95% | 71.6 / 92.8 / 250.0 m | 70.4 / 92.2 / 246.0 m | |
| level plateau | 404.0 ha | 396.6 ha | |
| `E ramp 1`, `E ramp 2` (least walk) | 34.0, 30.0 | 32.0, 30.0 | |
| hills' tops (share of their height) | 0.90 to 0.98 | | |
| markers and spawns moved | 0.00 m, E hill 9's spawn -0.06 m | | |
| structures | never raised (0.004 m); lowered to 12.7 m | | |

| `TL1IVAMF` | new | original | carve |
| --- | ---: | ---: | ---: |
| triangles | 189,382 | | 369,142 |
| footprint | 732.2 ha | 735.6 ha | |
| the wall past 55 degrees (plan) | **0.709** (0.334) | 0.981 | |
| the wall past 40 | 0.827 | 1.000 | |
| the wall's run 5 / 50 / 95% | 75.0 / 129.7 / 261.6 m | 71.6 / 127.8 / 252.7 m | |
| `F ramp 1`, `F ramp 2` | 34.0, 34.0 | 26.0, 34.0 | |
| F hill 1's cap held within 0.5 m | 0.969 | | |
| F hill 4's cap held | 0.978 | | |
| F hill 3 steepest | 19.5 | 12.9 | |
| markers and spawns moved | 0.00 m | | |
| structures | never raised (0.002 m); lowered to 8.1 m | | |

**What the kind cannot do here.** Three quarters past 55 with 4 m benches: the measure counts the benches and the
eased edges, and the mesh's budget (at most 200,000 triangles a sheet) leaves the wall's error over 1 m on a tenth of
it (0.743 on `ME`'s field, 0.717 on its mesh). From 450 m outside the courses do not read (4 m benches under the fog);
wider benches read but cost the measure. Where a ramp's flank meets the outline (`E ramp 2`'s north flank, `F ramp 2`'s
west), the field stands a cliff up to the outline and the mesh, which takes no point within 5.6 m of the border
(`spacing` 7), draws it as a slope (errors to 96 and 104 m over about 0.2 ha each).

**The builder's lessons across the four lanes.** A mesa's wall is the kind's beds' shape before anything else: read a
wall's share at each step before reaching for the mesh or the cell; one slope round a plateau whose run varies by a
factor of four leaves a talus or a cliff; the coarse cell flatters a stepped wall (0.727 at 3 m, 0.700 at 1.5 m on the
same recipe); a held floor's cone sets the ramps' least walk at their toe; a road held to the original's band can reach
the original's edge where the kind's outline stays a cell or more in.

**The chain and the client.** The UV pass (2 packages, all checked) and the level-of-detail sidecars (2 generated and
audited, model.glb unchanged by them), copied to
`<imports-share>\remake\world\world-remake-5\iva\lods-1\packages`, every file's SHA-256 the same.
`world-sheet-check --outline new --markers` exit 0 on iva3scn1 and iva5scn1 with each package alone and with both
together. In the flight build's client (`wr4-1-4600bbff`, the scene's own Catapult as the launcher's dry run asks,
both controller levers off, `MERCS_SHEET_COVER=off`): `sheet-stand` passed on both scenes (54,521 points every 16 m, the
support the drawn surface, 0.00 cm); `sheet-climb` passed on both (the seven greatest climbs walked, none short; up and
down 78.7 to 80.4 m over 160 m, steepest 4 m step 34.5 degrees; ground to a Mech's feet 89% of `ME`'s upward surface,
the original's 86%, and 85% of `MF`'s, 80%). The probe picks its own climbs: **it was not walked down and up each of
the four ramps.** The self-tests passed on both scenes; the fingerprint moved from `0xd63a900037b2a901` (the launcher's
default) to `0x35d42c12b8f69e03` on both, as the sheets collide remade (iva3scn1's dressing digest moves with the
ground, `8e53078d` to `50cbb8b5`).

**The stills** (the survey's thirty cameras on iva3scn1; row one the carve as the launcher flies it, row two the
final with the cover off as the lever line flies it, row three the final under the default levers):
`<imports-share>\remake\world\world-remake-5\iva\final\review\rows-final-1.jpg` to `-3.jpg`, 1:1 crops
`crop-final-*.jpg` (the wall from outside east and west, E hill 10's foot, F hill 2's foot, the bridge's two ends, the
road on both descents), the wall's first stills `rows-wall-t5b.jpg`. Seen: the road asphalt with the carve's mapping
with the cover off, snow with it on; E hill 10's fins gone; the wall one cliff, its courses faint from the west and
not seen from the east under the fog; the sheer faces' texture streaked beside the bridge. **What the cover's absence
costs**: with it off the hills, the ramps and the walls' feet draw as the sheet's bare ice; with it on they take the
snow on gentle ground and the mountain look's rock on the steep (row three), and the road turns to snow. A cover a
primitive (the road's own) is the client's to build; until then these sheets fly with the cover off.

**Not measured.** The GTX 960 and the M2 (the triangles are 44.8% and 51.3% of the carve's); `sheet-ai`; `sheet-jump`
onto F hill 4's cap; the ramps walked one by one in the client; his flight.

**How it flies.** By a lever only, the folder first and the launcher's roots behind it, with the cover off (the full
line is the checklist block in the lane's notes): `-Levers @{ MERCS_WORLD_ASSETS='remade';
MERCS_WORLD_ASSETS_DIR='<imports-share>\remake\world\world-remake-5\iva\lods-1\packages;...';
MERCS_SHEET_COVER='off' }`.

### The road's crack and the bridge ends: bad normals mended (2026-12-08, `fleet/wr6-iva-fix`)

He flew the two mesas (iva3scn1, iva5scn1; the cover on, the look he chose) and found a glitch on the road a little past the
bridge's far side, under where the Crab (iva3scn1) and the Clint (iva5scn1) spawn: across the asphalt a dark wedge of rock
reaching 30 m past each road edge.

**What was wrong** (lane d-iva-road proved it by turning it off; lane iva-fix mended it). At world x -418 m the original's
0.69 m crack between two road strips is a 1.5 m slot 246 m deep in the build's height field (12.60 m against 258.38 m on both
sides). The mesh's heights there are right, since the seat's `close` fills the crack; the **normals** were not:
`Mesh.normals` takes the gradient of the field, so the vertices on level faces beside the slot carried normals 70 to 87
degrees off upright (the road's primitive copies its vertices' normals from the same array). The same fault, weaker, sat at
the two bridge ends (ME's road end at model x 125.5, normals 69 degrees off; MF's at x -263, 52 degrees).

**The options** (each off unless a recipe names it; the other recipes build the same bytes: `regress.sh quick` and
`regress_groups.sh` below):
- the mesh's `flat_normals` `[parallel, off, flat]` (`Mesh.flat_normals`, one guarded call in `build.py` after
  `outline_normals`): a corner whose faces all lie within `parallel` degrees of their area-weighted mean, the mean within
  `flat` degrees of upright, takes that mean where the field's normal is more than `off` degrees from it (the outline's
  corners, heights at or under zero, keep `outline_normals`). The recipe names `[15, 20, 10]`.
- it reaches the road's own primitive (`package.road_primitive`, the `road_flat` word `build.py` passes when the mesh names
  `flat_normals`): a road vertex on level road faces takes the road faces' normal whatever the ground faces beside it do (the
  bridge ends: the rim's ground face steep beside the level road).
- the road's `fill` (metres; `Road.split`, `package.write(road_fill=...)`): a thin triangle no road triangle holds, every
  corner on a road triangle, with road on both sides of it (the probe the triangle's own height and 0.1 m off its middle
  across its longest edge), is the road's, so the filled crack is asphalt and the 0.69 m stripe of the floor's image no
  longer crosses it. TL1IVAMF names `fill` 1.0; TL1IVAME has no crack. The first version took nine more thin triangles at
  a road's end; the both-sides probe leaves exactly the 36 crack triangles.

**Figures.** Both sheets rebuilt from `iva35-anew.json` twice, the same bytes (TL1IVAME `model.glb` SHA-256
`53772d5e...`, TL1IVAMF `35ef677a...`). Against the flown packages (`world-remake-5\iva\lods-1`), primitive by primitive
after the UV pass: TL1IVAME's positions, indices and UVs are the same bytes in both primitives, only normals differ
(91 corners of the ground primitive, 24 of the road's, the largest change 69 degrees); TL1IVAMF's union of triangles by their
corner positions is the same 189,382, and 36 of them (the crack's, world x -418.28 to -417.59, z -845.47 to -819.92, 0.63 m
across) moved from the ground primitive to the road's (ground 185,576 and road 3,806 triangles, were 185,612 and 3,770), so
its two primitives' buffers differ by those; its collision's positions hash moves (`4b95814d` to `de0da4ee`: the same
triangles, ground then road). In the crack's window the flown packages had 52 (ground) and 50 (road) corners with a normal
over 20 degrees off upright (smallest ny 0.049) and the new have none (smallest ny 0.94). The bridge ends: the road
primitive's corners at ME's end 11 to 0 and MF's 15 to 0; the ground primitive's 11 corners at each rim keep the field's
normal, as the ground there meets the wall. `world-sheet-check --outline new --markers` on iva3scn1 and iva5scn1, ME alone,
MF alone and both, six runs, every exit 0 (the same figures as the flown: structures rise 0.004 m at most). `sheet-stand`
and `sheet-climb` on both scenes, cover off: all passed, the figures the flown ones (54,521 points to 0.00 cm; the ground
share 85% and 89%; seven greatest climbs, none short; up and down 80.4 and 78.7 m over 160 m).

**Seen** (wr5-1-1ecd2d34 client, the sidecars on, the cover on and off, ten cameras at the crack and the two bridge ends):
`<imports-share>\remake\world\world-remake-6\iva\sheets\sheet-iva3-cover.jpg`, `-coveroff`, `-ends`, and the
same for iva5. Row one the flown packages, row two the new. The wedge across the road at the crack is gone with the cover on
and off, on both scenes; the dark smear at the two bridge ends is gone; the stripe is gone.

**Census of the other packages** (`census_all.py`, 301 packages in the launcher's roots and the uplift sessions' folders):
the vertices on level faces whose stored normal is more than 20 degrees off upright, counted over the packages' own vertex
arrays (the UV pass's seam copies included, so a count overstates a mesh's). Most: sig2's canyon `TL1SIGCF` 5,870, `CA`
4,123, `CH` 3,705, `CG` 2,624; lut's `TL1LUTRB` 4,882; the hull's wrecks `TL1WREKA` 3,176 and `TL1WREKB` 3,031; buz1's four
`TL1CRCL*` 369 to 426 each; gra1's `TL1GRAVA` 1,254 (the cone take 1,234); gra2's `TL1GRAVB` 1,230 and 1,155; the walls
`TL1MCCIW` 1,202; iva2's `TL1IVAMD` 357; sig1's `TLBMESAM` 333; iva1's `TL1IVAMB` 115; the spa crags 6; the dish 3 to 4. The
October carve's own packages (`l11`, `l12`) count the original's normals. **Not rebuilt** (the orchestrator decides which
take `flat_normals`; a count is not a proven fault, only the iva crack's cause is proven).

**Not done.** `flat_normals` was not tried on another group; the 960 and the M2 were not timed (the triangles are the same
count); the ground primitive's lip corners at the bridge ends keep the field's normal.

**The regression** (`regress.sh ... quick`: 88 tests, the trial mesa, mcc's two walls, lut's nine: 12 the same, 0 differ, 0 failed,
exit 0; `regress_groups.sh`: fourteen rows, 58 packages the same, 2 differ, 0 failed, exit 1 for those two). Every row but
`iva35e` and `iva35f` is the same bytes as before. Those two are this recipe's own: `iva35e`'s `TL1IVAME` `model.glb` differs from the
flown build's in the normals of 71 ground and 24 road corners only (positions, indices and UVs the same bytes); `iva35f`'s
`TL1IVAMF` in 86 and 75 corners' normals and the 36 crack triangles' primitive (the union of its triangles by corner position the
same); each is the same bytes as the lane's own build. They are the recipe's two named options, not a change of another recipe.

### The road a bit curvier, and its UV the road's own measure (2026-12-08, `fleet/wr8-roadgeo`)

He flew iva3scn1 with the road's own surface (checklist 6, block 12): "The road reads as a bit too clean and clear in
the snow, and very sharp-edged. I know that's just how the original road was on this map, but perhaps we could make it
a bit curvier, make sure that trees aren't placed on the road, and add snow encrouching on the sides of the road and
some snow material on the road". And of the road's surface as the two mesas' default: "Once they've receieved the
improvements that I've ordered, yes." This lane is "a bit curvier" and the UV the road cover reads; the dressing kept
off the road and the snow are two other lanes' (`roadprops`, `roadsnow`).

**The option** (a group's `road` names `curve`; off unless it does; `terrain_synth/road_curve.py`, one guarded call in
`road.hold`, a guarded branch in `package.road_primitive`): the field is held from the original's band exactly as
before, so **no height moves**; what changes is the road's outline in plan where the ground round it is level, the lines
the mesh keeps and which faces are the road's.
- The original's road faces welded (0.75 m: TL1IVAMF's 1 cm join and 0.69 m crack) into pieces sharing an edge, one
  outline loop a piece. A piece with two caps (`open`: the bridge's end and the floor's end) is a ribbon; one without
  (ME's wedge, the original's second strip, a needle triangle) keeps its outline.
- Each bend's corners filleted (`bends`: inner radius at the reflex corner, outer at the convex): ME's bend 1 25 / 40 m
  (Nav Rho stands on the road 1.06 m in, 41 m west of the outer corner: a larger outer arc would have cut it off),
  ME's bend 2 and MF's bend 30 / 55 m (near concentric).
- The edges moved along their normal by two sines (170 and 260 m, the group's own phases), at most `amplitude`
  metres, faded to nothing within `hold` 40 m (and over `ease` 60 m more) of any ground off the road's level (the
  ramps, the bridge-end rims, hills 10 and 12's feet south of ME's leg 3, the crack's slot in MF's field, the floor),
  of a cap, and of a held point (`holds`: iva3scn1's marker 2, iva5scn1's, Nav Rho, the spawns at the crack). The two
  edges are not in step, so the width breathes a little. **Amplitude 2 m** (the lane's pick, not his: 1 m was built
  and drawn in plan too, and from the seat 2 m is already subtle; a winding road was not asked for).
- Lines the mesh keeps inside the road: the ridge (the points as far from both sides, found by halving along each
  side's normal), rows 1.5 and 4 m in from each side, every 8 m (3 m within 90 m of a bend); an island's bisectors a
  cell apart; the ramps' creases split where these cross them. The mesh takes no node of the field inside the road
  (`kept['clear']`; a node there, the crack's slot among them, cut an 8 m piece of a row). `mesh.kept_points` takes
  per-edge steps (off unless given).

**The UV contract** (with the road cover; `remake.json`'s `road` gains `"uv": "along-edge-16m"`, which
`world_assets::road_key_of` ignores, reading only `image`): on the road's primitive `TEXCOORD_0 = (s / 16, d / 16)`, s
the metres along the ridge (its corners cut by Chaikin, its ends run on, so no fan of one s streaks a bend's outer
side or a cap), d the metres to the nearest side the faces draw (a cap is no side; on the floor tails the sheet's own
outline stands about 2 m in from the original's edge and is the side). The asphalt's image samples at 16 m a tile as
before, mirrored about the ridge. The UV pass keeps the road's UV (`uv_kept`), checked per position: the same.

**Figures** (the final build of the committed recipe, twice the same bytes: TL1IVAME `model.glb` SHA-256 `dd8ec387...`,
TL1IVAMF `3c244400...`, before the UV pass; against the flown packages `world-remake-6\iva\lods-1`):
- triangles: TL1IVAME 195,164 to 201,766 (+3.4 %; road 6,722 to 13,113), TL1IVAMF 189,382 to 192,902 (+1.9 %; road
  3,806 to 7,319). Road plan area ME 113,056 to 112,332 m2 (4,290 m2 changed hands: 1,892 to the road, 2,399 to the
  ground), MF 85,314 to 84,907 m2 (3,969: 1,792 and 2,177).
- heights: the field is the flown build's, the same bytes; every vertex takes its height from it (a road line's points
  from the original's road planes, the same on level ground). Rasterised at 0.5 m within 40 m of either road, the cells
  level in both change by at most 0.010 m. Elsewhere (the hill feet, the ramps' walls, the rims at the bridge ends,
  where the outline did not move) the mesher picked other nodes on the slopes: both meshes lie off the field alike
  (p99 ME 0.197 m against the flown's 0.199, MF 0.311 against 0.284, the same worst).
- d: 20,000 points on the road's faces, `v * 16` against the true distance to the drawn sides: on the plateau worst ME
  0.35 m (by the bridge end), MF 0.22 m; p99 ME 0.04 m, MF 0.75 m; 0.4 % (ME) and 6.3 % (MF) of the points miss by over
  0.3 m, all at the ramps' feet (worst ME 2.3 m, MF 2.8 m) and on the floor tails (MF 0.8 m along its 600 m tail, both
  up to 5.7 m in the last metres before the floor's cap), where the sheet's own outline cuts the road and the ridge
  stands off the drawn sides' crest. **The aim of 0.3 m at worst is missed: by 0.05 m on the plateau (ME by the bridge end), by metres at the ramps' feet and on the floor tails.**
- u: the road's edges running along it step u by 0.74 to 1.33 times their length (p1 to p99; the inner side of a bend
  is squeezed, the outer stretched, as a texture laid along a centre line is); none under half (the first trial's
  streaks on a bend's outer side, 38 such edges, gone).
- markers and spawns within 30 m of the road (both scenes): each on the surface it stood on, its distance to the edge
  unchanged (the wander held off them): ME marker 2 / spawn (iva3 0.44 m off the road, iva5 8.0 m), Nav Rho (on the
  road 1.06 m in), MF marker 4 and the spawns at the crack (on the road 2.47 m in). No actor, marker or spawn moved.

**Checks.** `world-sheet-check --outline new --markers` on iva3scn1 and iva5scn1, ME alone, MF alone and both: the
flown packages (the control) six runs exit 0; the first trial (`roadgeo\trial-a3`) six runs exit 0, every figure the
control's but the triangle counts. **The final build fails it on TL1IVAMF** (ME alone exit 0; MF alone and both exit
1 on both scenes): under the bridge's MF end the ground under structure `SA1IVARS` (iva3are1#8) rises 0.379 m over the
original's on the wall face (world x -227.13, z -849.31, 165.2 m; allowed 0.01 m). The outline does not move there:
the mesher picks its nodes by rounds whose size counts every point, the road's own lines among them, so a change of
those lines moved the picks on the far wall (trial a3's lines left that wall as flown). Not mended in this session.
`regress.sh quick` (12 the same) and `regress_groups.sh` (60 the same, 0 differ, exit 0) on the tool with the recipe's
`curve` off: every row the same bytes, `iva35e` and `iva35f` among them. The client's runs are in the lane's notes
(`notes\wr8-roadgeo.md`).

### The curvier road's two faults found and mended (2026-12-08, `fleet/wr8-roadgeo2`)

**The sheet check's failure: the cause.** The mesher (`mesh.triangulate`) adds nodes in rounds, each a quarter of the
points it has, and the budget (92,000 a sheet plus the road's kept points) ends them; the ground held under the
structures (`under_tolerance` 0.02 m) is followed only if the budget lasts the round that ground needs. Seen in the
builds' own reports for TL1IVAMF: the flown build 13 rounds, that ground followed to 0.00999 m; trial a3 13 rounds,
0.0084 m; the final 12 rounds, 0.904 m; the 1 m amplitude build 12 rounds, 0.904 m (it has a3's 5,127 kept points:
not their count alone, the road's lines move the picks near the road and with them the round the budget runs out
on). Within 30 m of the failing point (world -227.13, -849.31) a3 holds five nodes the final lacks, one of them 2.5
m from it; the surface there is 165.159 m in the flown build and a3, 165.535 m in the final. Proved on and off: the
final's own code with the budget times 1.05 makes 13 rounds, the held ground 0.0084 m, and `world-sheet-check` on
iva3scn1 passes (SA1IVARS rises 0.002 m). The single pass had re-meshed both sheets whole: against the flown, 150,768
of TL1IVAMF's 189,382 triangles were gone, walls away from the road up to 47 m off the flown surface. The 0.379 m was
the one place the check reads.

**The mend** (only under a road's `curve`; option off, the regression's `quick` 12 the same and `groups` 60 the same,
`iva35e` and `iva35f` among them): the mesh is made first exactly as without the curve (the flown mesh: ME 98,348
points, 195,164 triangles, 15 rounds; MF 95,530, 189,382, 13), then again over that one's nodes (`base`): a node
stays wherever it may still stand, new ones are taken only within 12 m of the road's lines, old or new, and only
where the ground is further off than the first pass left it (by half a centimetre), with no budget; the first pass's
triangles are kept wherever no point changed (`mesh.stitched`: a fresh triangulation of the same grid nodes turns
squares' diagonals, 1.38 m in the test). Built at the first form of the mend (without the half-centimetre rule),
`world-sheet-check` passes all six runs with the flown control's figures (SA1IVARS 0.002 m), and only 6,802 (MF) and
11,103 (ME) of the flown triangles are replaced; level ground over 8 m from the road within 0.010 m on MF, but beside
the bridge ends the second pass had followed the ground closer than the flown mesh (walls up to 3.6 m from the flown
surface 9 to 12.5 m from the road, level ground 0.13 m by ME's bridge end): hence the half-centimetre rule.

**d at the floor's tails.** The ridge (d's crest, an edge of the mesh) lay on the original band's midline, and on the
floor the sheet's own outline stands in from the original's edge unevenly (TL1IVAMF's tail: 1.7 m on one side, 0.9 m
on the other): the ridge 0.42 m off the drawn crest, d 0.81 m off along 600 m. `road.hold` now hands
`road_curve.make` the sheet's outline as the mesh will draw it, and a ridge sample the outline stands nearer than the
sides is moved to the crest of the road as drawn (`_crest`; the outline along a cap is no side). At the first form
(the cap counted) the tail's miss was gone and the ramps' feet fell from 2.8 to 2.2 m (MF) and 2.3 to 1.9 m (ME);
the floor's end stays 4 to 5.7 m in the last metres before the cap (the outline is the end there, and no kept line
runs within 5.6 m of the outline: d is read to the nearest side, the end is not drawn as an edge).

The final build's figures, packages and client runs are in the lane's notes (`notes\wr8-roadgeo2.md`).

### The kept places kept: the bridge's ends and the ramps as flown (2026-12-08, `fleet/wr8-roadgeo3`)

**What kept them from being kept.** Build g3 (the two-pass mesh above) differed from the flown packages by 2.58 m on
ME's bridge-end wall and 0.95 m on MF's, and by up to 2.0 m on the road at the ramps' feet. Seen in the meshes: along an
unmoved edge the curve's own points (sampled along its loop, not along the original's edges as the first pass's are)
and the second pass's new nodes re-meshed the ground beside the road; and at each ramp's foot the sheet's outline cuts
the ramp's corner, so the flown road folds down from the ramp's plane to border points at the floor (ME 1.7 m outside
the edge, 5 m before the foot), where the new rows made triangles across that fold.

**The mend** (only under a road's `curve`): the places kept as flown (`road_curve.kept_places`: within 40 m of a cap's
middle and 30 m of a road face off level, 12 m clear of any point of the outline that moved; ME 52,382 m2, MF 47,594
m2). There the second pass takes no new node, the curve's outline and creases give way to the first pass's own points
along the original's lines (`road_curve.as_flown`), the rows and the ridge stay at the first pass's surface, and none
lies within 25 m of a dip (a first-pass border point within 3 m of a ramp's edge and over a centimetre off its
height; two a mesa). The road's end is no side for d (`drawn_sides`: an edge within 16 m of a cap running along it):
d is the distance to the side edges only (the snow shader was not seen on these packages: no client built from the
session's branch).

**Heights against the flown** (both meshes rasterised at 0.25 m in every 128 m tile holding a changed triangle):
within 40 m of each bridge end, the road elsewhere, the ground within 12 m of the road and further off: 0.0000 m on
both mesas; the road on the ramps and 20 m past their feet and tops: most 0.0116 m (ME, mid-ramp) and 0.0113 m (MF),
103 and 94 points over 1 cm, none over 5 cm: the new surface lies on the ramp's plane (61.448 m against the plane's
61.444 at ME x 1426.75), the flown 0.7 cm under it. Across the road at each ramp's foot and top and 1 m in from each
bridge end: 0.0000 m. `world-sheet-check` six runs exit 0 (SA1IVARS rises 0.002 to 0.004 m).

**d against the side edges** (40,000 samples): plateau worst 0.081 m (ME) and 0.048 m (MF); within 40 m of the bridge
ends 0.60 and 0.53 m (at the cap's corner); the floor's tails 0.04 and 0.00 m; the ramps' feet 1.92 and 1.96 m (no
row at the dips: the flown surface there costs the chart its rows) and the last 30 m before the floor's cap 2.32 and
0.89 m (few vertices across the end): not mended.

Triangles: ME 195,164 -> 201,540 (+3.3 %), MF 189,382 -> 192,890 (+1.9 %). The checks, packages and hashes are in the
lane's notes (`notes\wr8-roadgeo3.md`).

### The road's edge chart made right at the ramps' feet and the road's end, the surface not moved (2026-12-09, `fleet/wr9-roadedge`)

**Where the chart comes from** (seen): a per-vertex attribute. The road primitive's `TEXCOORD_0` is `(s / 16, d / 16)`
(`road_curve.chart`), written into `model.glb`; the client reads it as it is (`world_assets::road_edge_of` on
`remake.json`'s `road.uv` `along-edge-16m`; the shader takes the interpolated UV; `sheet_surface::road_ends_of` takes
u's least and greatest over the corners and the mean of the corners within a metre of each). Nothing is computed at
load and there is no texture.

**Why it was out** (seen): every corner's `v * 16` is the true distance (none over 1 cm off but the 19 at each bridge
cap's corner, where the check's sides and the chart's differ). The error is between the corners: 22 (ME) and 25 (MF)
road triangles up to 25 m long, which roadgeo3 left so the flown surface is kept, across which the distance bends.
So the corners' values alone cannot mend it (each is already exact).

**The mend** (`tools/remake/road_chart_refine.py`, run on roadgeo3's `final` packages, outside the recipe: no recipe
builds anything else). A road triangle whose chart is more than 0.1 m out (45 samples a triangle) has its longest
edge cut at the edge's exact middle, and both triangles of that edge (the road's, and the ground's across the road's
outline) become two; again on the halves while they are out. A middle is taken only where it is exact in the
package's float32 centimetres, so each new corner lies exactly on the edge it cuts: the surface is the same set of
points. Never the sheet's outline; never a road corner within 1.01 m of either end's `u * 16` (the ends the snow's
fade is placed by stay where they were); the bridge's ends (40 m round each cap's middle) left as they are. A new
road corner's `v` is the true distance; its `u`, normal and the ground's UV are the edge's own, interpolated, so the
streaks and the ground's image are drawn as before. Added: ME 1,447 road triangles and 1 ground, MF 2,322 road
(+0.7 % and +1.2 % of the sheet). Then the level-of-detail sidecars (`build_sheet_lods.py`); no UV pass.

**The price**: the new corners lie off the whole centimetre (a half to a thirty-second of one), which
`terrain_synth.package` refuses of the corners it writes. With `--whole-cm` every new corner is on the whole
centimetre (a whole point on the edge, or on a pair of level road triangles): that mends the road's end (the level
floor) but not the ramps' feet, whose triangles are tilted and have no whole-centimetre point on their edges (2.01 m
left there).

**The chart by place** (a fixed 0.25 m grid, the same nodes before and after, `gridd.py`): the ramps' feet ME 2.14 ->
0.10 m (p99 0.74 -> 0.02), MF 2.24 -> 0.13 m (p99 1.71 -> 0.08); the last 30 m before the floor's cap ME 3.07 -> 2.06 m
(p99 1.76 -> 0.05; over 0.3 m 22.6 % -> 0.16 % of the nodes, the corners kept within a metre of the end), MF 1.02 ->
0.49 m (p99 0.79 -> 0.09); the bridge's ends, the plateau and the floor's tail as before (the bridge's chart the same
on every node). roadgeo3's `derr2.py` (40,000 samples): feet 1.92 -> 0.08 and 1.96 -> 0.09 m, road end 2.32 -> 0.06
and 0.89 -> 0.14 m.

**The surface by place** against roadgeo3's `final` (`heights2.py`, 0.25 m in every tile with a changed triangle):
0.0000 m in every place but the road on the ramps and 20 m past their feet, where it reads 0.0089 m (ME) and 0.0070 m
(MF), none over 1 cm: `heights2.py` welds the corners it reads at the whole centimetre, so it moves the new corners
itself. The same script with its weld at 1/1024 cm reads 0.0000 m in every place, the stand lines too. The
`--whole-cm` build reads 0.0000 m in every place with the script unchanged. `world-sheet-check` six runs exit 0, the
figures roadgeo3's (structures rise 0.001 to 0.004 m, a marker drops 0.062 m on ME). Packages:
`<imports-share>\remake\world\world-remake-9\roadedge\packages`, flown by a lever only; the checks and
the client's runs are in the lane's notes (`notes\wr9-roadedge.md`).

**What it looks like** (client `wr8-1-a2e087d1`, `roads`, from the seat and from 30 m at both ramps' feet and both
road ends, both scenes; the sheets in `<imports-share>\remake\world\world-remake-9\roadedge\evidence`):
at the road's ends nothing to see (the snow fades there); at ME's foot the snow's patches in the road's middle change
shape; at MF's foot the blade's streak nearer the cut corner now bends with the road's side where the sheet's outline
cuts the ramp's corner (a dogleg seen from the seat), where before it ran straight across the wrong chart. That is the
chart as it is meant (the distance to the side as drawn), and it may not be the look wanted: the owner's to judge.
The `--whole-cm` build (the sheets' third row) draws thin dark slivers at MF's foot (its cuts far off an edge's
middle make long thin triangles): not shared, not to be flown.

## spa1scn1 to spa3scn1's four ice crags made anew, on the deck as it flies (2026-12-07, `fleet/wr5-spa`, the uplift's fourth session)

**His words**: "I'd like to see what you can do with the spa1-3 missions as well"; of spa1scn1 with the carved ice
drawn: "I just flew spa1scn1 and the way that it is currently is how I would like it to stay". So what flies today
(the October carve, `l11\lods-2026-10-25b`) stays the default, and the four crags made anew fly beside it by a lever.
Lane spa (Opus); notes `notes\wr5-spa.md`, brief `notes\wr5-spa-brief.md`, the survey `notes\wr3-survey-spa.md`.

**What the ice is.** The deck `T_1IBTRE` is a closed slab (a level top of 185.9 ha over a lens underside), not a height
field, with nothing under it in any scene; spa1scn1 and spa2scn1 place the whole deck group 1,890.000 m higher than
spa3scn1 and otherwise the same. The four crags are free-standing height fields on its top: `T_1IBTRA` and `T_1IBTRC`
twin spires 67 m over the deck, `T_1IBTRB` a rounded hill of 36 m, `T_1IBTRD` a 103 m massif with level benches at
59.0 and 70.5 m. The deck, its rim and underside, the plate and the cave are not touched here.

**What the tools did with a sheet that stands on another sheet** (measured first):

- `world-sheet-check --outline new --markers` on the four crags' **identity** packages, spa1scn1: exit 1, each
  "OUTLINE: border neither seated nor joined (the original placed 1997.760 m over the floor)", "no seated sample".
  The check judges a border against the plane y = 0 and has no rule for a border on another sheet's top. It also
  counts the deck as a structure standing over each crag (and, in spa3scn1, the cave's two sheets over D): for the
  identity "rises 0.000 m", for any reshaped crag metres. So **no new crag can pass the check**: its verdict on these
  four is read for the rules it can judge (inside the footprints, nothing sunk, the markers), and the seat on the deck
  is measured by the lane's own script against the deck the client draws.
- The mountain kind with `base`, as it was, on `B` at 2 m (trial t0): the kind reads the heights over spa3scn1's
  plane, so the crag became a 144 m mountain, its border seated on spa1's and spa2's plane by a skirt 1,890 m down
  (and "sunk 1890 m" in spa3scn1). `base` sizes the detail over a blurred base; it is no floor. lane iva-form's
  `seat` is for hills inside a mesa group's plateau, not a free-standing sheet whose whole border is at one level.
- **The carved deck under the crags** (`deck_under.py`: its top at 0.5 m along every crag's original outline and over
  its footprint): exactly at the archive's level, 202.87 m in the model frame (0.000 m either way); the carve's
  hollows begin 10 to 20 m outside the outlines (to -0.14 m at 20 m). So a foot at the deck's level meets what the
  client draws to the centimetre, and no skirt is needed.

**The builder** (`tools/remake/terrain_synth/build.py`; each option off unless a recipe names it, a new function with
one guarded call; `StandOnTests`, 3 pass; 81 tests in all; the regression: the quick part 12 the same, the groups 54 the same in eleven rows (iva35e and iva35f, the orchestrator's, not on this branch), 0 differ):

- **`stand_on`** (`stand_on_of`; a group's, metres in the model frame): the group's floor is that level, not a
  scene's plane. The heights are read over it, the outline is seated on it, and no skirt runs to a lower plane.
  Refused when the original's lowest corner is not on the level (5 cm) or a scene's plane lies over it.
- **`hold_benches`** (`benches_held`, `HOLD_BENCHES`): the original's ground within 1 m of each named level and under
  5 degrees, in pieces of 200 m2 or more, held as the original's, easing into the kind's over 8 m. `hold_above` would
  hold the whole top over the lower bench, the summit ridge with it (D's top 45 m as the archive's planes).

**The design, the rule behind each choice** (`world_detail/spa-crags-anew.json`; reference scene spa3scn1, one package
a crag for all three scenes):

- **The crags only, each its own group** (the survey's "crags apart"); the deck, rim, underside, plate and cave stay
  what flies (*his words*). **Seated on the deck by `stand_on` 202.87**, the level the carved deck stands at under
  every outline.
- `A` and `C`: the mountain kind, `crags` (iva1's look), not walked today and not after (*his sig2 decision*: "by
  jump only"): no spur (`spur_width` 0), the walk map read narrowly (`walk_blur` 1), crag over a third of the height,
  the rain a fifth (`drops_per_node` 1, `rain_capacity` 1.5), the summit lifted 1.5%; 1 m cell, 3,000 points each.
- `B`: the mountain kind, `hill` (wol's rounded hills), the ridges, gullies and roughness a third of wol's, the rim's
  40-55 degree faces read as not walked (`walk_blur` 1) and capped at 60, and **the rain a fifth**: with wol's rain
  (5 drops a node) it moved 0.42 to 0.47 M m3 of a 1.18 M m3 hill (the report's `rain_moved_m3`) and left a spine at
  0.57 of the volume (trials t1 to t3); 2 m cell, 6,000 points.
- `D`: the mountain kind, `crags`, its benches held (`hold_benches` 59.0 and 70.5), its way to the summit kept (the
  spur to the top, `spur_top` 1, 10 m wide, under 29 degrees), the cliffs capped at 63, the rain a fifth, the summit
  lifted 3.5%; 1.5 m cell, 8,000 points.
- Trials (each the check and the measures; plan pictures `look\<trial>\plan-<poly>.png` in the lane's scratch):
  t0 `base` as it was; t1 `stand_on`; t2, t2b, t3 B gentler (no volume back); t4 B's rain a fifth (the take);
  t4b less still; t5 A and C (the take, summit 1.015 in the recipe); t5b sharper (A's summit 3.7% low: refused);
  t6 D; t6b D's summit and way (the take). Built twice to the same bytes.

**Measures** (a 1 m raster in spa3scn1's plan, heights over the deck's archive top 202.87 m; walked: cells whose drawn face is no steeper than the limit, joined to the deck; the foot: the border sampled every 0.5 m against the carved deck's triangle under it; `measure.py` in the lane's scratch):

| Crag | Measure | New | The original | The carve (flies today) |
|---|---|---|---|---|
| `A` | Top over the deck (m) | 66.13 | 66.81 | 66.81 |
| `A` | Footprint (ha) | 1.22 | 1.31 | 1.31 |
| `A` | Volume over the deck (M m3) | 0.301 | 0.349 | 0.294 |
| `A` | Steepest face (deg) | 66.5 | 77.5 | 90.0 |
| `A` | Plan by slope band, ha (0-10 / 10-20 / 20-40 / 40-55 / 55-90) | 0.00 / 0.01 / 0.19 / 0.55 / 0.47 | 0.06 / 0.12 / 0.16 / 0.20 / 0.78 | 0.05 / 0.24 / 0.52 / 0.36 / 0.23 |
| `A` | Walked at 40 deg from the deck | 3% (to 3 m) | 3% (to 26 m) | 55% (to 67 m) |
| `A` | Least limit the summit is walked to at (deg) | 49.5 | 54.9 | 38.3 |
| `A` | Foot against the drawn deck along the border (m) | gap 0.00, overlap 0.00 (100% within 1 cm) | gap 0.00, overlap 0.00 (100% within 1 cm) | gap 0.00, overlap 0.00 (100% within 1 cm) |
| `A` | Faces looking down | 0 | 0 | 633 |
| `A` | Triangles | 5,795 | 108 | 3,414 |
| `B` | Top over the deck (m) | 35.91 | 36.23 | 33.04 |
| `B` | Footprint (ha) | 5.47 | 5.71 | 5.71 |
| `B` | Volume over the deck (M m3) | 1.000 | 1.184 | 1.075 |
| `B` | Steepest face (deg) | 60.1 | 65.9 | 88.7 |
| `B` | Plan by slope band, ha (0-10 / 10-20 / 20-40 / 40-55 / 55-90) | 1.06 / 1.27 / 2.62 / 0.49 / 0.02 | 1.76 / 1.32 / 1.51 / 1.07 / 0.05 | 1.64 / 1.29 / 1.97 / 0.78 / 0.04 |
| `B` | Walked at 40 deg from the deck | 91% (to 36 m) | 80% (to 36 m) | 85% (to 33 m) |
| `B` | Least limit the summit is walked to at (deg) | 29.6 | 20.2 | 20.2 |
| `B` | Foot against the drawn deck along the border (m) | gap 0.00, overlap 0.00 (100% within 1 cm) | gap 0.00, overlap 0.00 (100% within 1 cm) | gap 0.00, overlap 0.00 (100% within 1 cm) |
| `B` | Faces looking down | 0 | 0 | 19 |
| `B` | Triangles | 11,766 | 111 | 4,430 |
| `C` | Top over the deck (m) | 67.62 | 66.92 | 66.92 |
| `C` | Footprint (ha) | 1.22 | 1.32 | 1.32 |
| `C` | Volume over the deck (M m3) | 0.325 | 0.349 | 0.298 |
| `C` | Steepest face (deg) | 67.1 | 77.5 | 90.0 |
| `C` | Plan by slope band, ha (0-10 / 10-20 / 20-40 / 40-55 / 55-90) | 0.00 / 0.01 / 0.10 / 0.55 / 0.56 | 0.06 / 0.12 / 0.16 / 0.20 / 0.78 | 0.07 / 0.17 / 0.48 / 0.40 / 0.27 |
| `C` | Walked at 40 deg from the deck | 1% (to 3 m) | 8% (to 32 m) | 19% (to 33 m) |
| `C` | Least limit the summit is walked to at (deg) | 50.5 | 54.9 | 41.1 |
| `C` | Foot against the drawn deck along the border (m) | gap 0.00, overlap 0.00 (100% within 1 cm) | gap 0.00, overlap 0.00 (100% within 1 cm) | gap 0.00, overlap 0.00 (100% within 1 cm) |
| `C` | Faces looking down | 0 | 0 | 449 |
| `C` | Triangles | 5,855 | 108 | 3,414 |
| `D` | Top over the deck (m) | 103.25 | 102.82 | 102.70 |
| `D` | Footprint (ha) | 10.37 | 10.82 | 10.82 |
| `D` | Volume over the deck (M m3) | 4.763 | 4.963 | 4.593 |
| `D` | Steepest face (deg) | 79.0 | 63.5 | 90.0 |
| `D` | Plan by slope band, ha (0-10 / 10-20 / 20-40 / 40-55 / 55-90) | 0.93 / 1.10 / 4.26 / 2.29 / 1.79 | 1.02 / 2.41 / 2.23 / 3.70 / 1.47 | 1.22 / 2.52 / 3.29 / 3.07 / 0.81 |
| `D` | Walked at 40 deg from the deck | 59% (to 103 m) | 52% (to 103 m) | 63% (to 103 m) |
| `D` | Least limit the summit is walked to at (deg) | 31.7 | 30.1 | 28.7 |
| `D` | Benches' level area and height | 3348 m2 at 59.02; 837 m2 at 70.48 | 3632 m2 at 59.03; 860 m2 at 70.52 | 1302 m2 at 58.38; 96 m2 at 70.21 |
| `D` | Foot against the drawn deck along the border (m) | gap 0.00, overlap 0.00 (100% within 1 cm) | gap 0.00, overlap 0.01 (100% within 1 cm) | gap 0.00, overlap 0.01 (100% within 1 cm) |
| `D` | Faces looking down | 0 | 0 | 489 |
| `D` | Triangles | 15,691 | 117 | 13,824 |


The four crags: 39,107 triangles new (sidecars 32,563 and 22,143), the carve's 25,082 (of its 444,199 for the whole ice). The carve flies `A` walkable to its summit at 38.3 degrees (55% of it at 40) and `C` at 41.1: its 449 to 633 faces looking down are the carving's overhangs. The new `A` and `C` are reached at 49.5 and 50.5 degrees, past a Mech's 44.6: by jump only, as the archive's (54.9).

**Checked** (the flight build's client `wr4-1-4600bbff` by the launcher's dry runs, both controller levers off, the
take `world-remake-5\spa\lods-1\packages` first):

- `world-sheet-check --outline new --markers` on the take, spa1scn1, spa2scn1, spa3scn1: exit 1 each, the same eight
  failures as the identity's kinds: four "border neither seated nor joined" (the plane, not the deck) and four "the
  ground under a structure rises" (the deck, and in spa3scn1 the cave's two sheets, counted as structures over the
  crags). Outside the footprints 0.000 m, nothing sunk, every marker and spawn dropped 0.000 m (spa3scn1's three
  points under D's flank in plan lie in the cave; the check reads the crag's ground over them at 15.7 degrees).
- The seat, by the lane's own measure: the foot within 1 cm of the drawn deck at every 0.5 m sample of every crag's
  border (gap 0.00 m, overlap 0.00 m); the new outlines lie 4 to 7% inside the originals' (the kind's inset), on the
  carved deck's level.
- `sheet-stand` (spa1scn1, B and D): exit 0, the support is the drawn surface at 7,897 points within 1.00 cm, the drop
  lands on it. `sheet-climb` (D) and `sheet-jump` (A): exit 1, both start from the relief, the plane 2 km under the
  deck ("0 greatest climbs ... from the relief"; the jump's take-off 2,029 m under A's top): neither can judge a crag
  on a deck. The climb's ground shares: B 96% (the original's 93), A 29 (30), C 17 (29), D 68 (57).
- Self-tests, today and with the take: spa1scn1 `0x5465471028c5df9e`, spa2scn1 `0x51c3b43ee4b5775c`, spa3scn1
  `0xc3566bcfc97f1c84`, the same both ways, ok.
- Stills (`world-remake-5\spa\review\`): `rows-spa1-crags.jpg` (row one today, row two the take; each crag from 150 m
  and 500 m at a Mech's eye, one high view), `rows-spa1-feet.jpg` and `crops\crop-foot-*.png` (1:1 at each foot),
  `rows-spa2.jpg`. Seen first: **the new A and C read as smooth pale cones** (today's carve shows dark broken
  faces, its overhangs); the feet meet the deck cleanly; B reads as today's low rounded hill; D's benches are the
  archive's flat facets inside the new rock. The 500 m views of A and C stand inside D and B (the lane's cameras):
  they show those flanks close.

**How it flies.** By a lever only: `MERCS_WORLD_ASSETS='remade'` and `world-remake-5\spa\lods-1\packages` first in
`MERCS_WORLD_ASSETS_DIR` (the full line is the checklist block in the lane's notes). Classic draws the archive's.

### The crags' material (2026-12-08, `fleet/wr7-crags`, the overnight session after checklist 5)

**His words** (checklist 4): "The new crags are much better, however their texture work could use a bit more
attention still. Perhaps the feet of the crags could blend into the platform that they sit on a bit better and we
could add a bit more material diversity to the crags themselves as the repeating texture that the currently have
could be better." Of the spires: "Fine as flown today, just needs a bit of a material uplift and perhaps the feet
being blended in a bit better." Asked whether they become the default once improved: "yes". So the shapes stay as
flown; only the material changes. Lane crags (Opus); notes `notes\wr7-crags.md`, brief `notes\wr7-crags-brief.md`.

**What drew them** (the flown packages on build `wr6-1-b469ecce`, read from the client's log and the code): one
material slot, `SPAICE1` by pixel key, the deck's own ice; the slope pair `SPAICE1` shallow and `IVA1CLIF` steep
(`slope_materials.rs`), the table's band of 5 to 12 degrees, both in world projection at the 16 m repeat (the
packages' UVs are not read under the slope materials). spa has no relief ground and no floor, so no sheet cover and
no mountain look reach it; M9's sheet variety does. A crag's border leans 15 to 30 degrees and more, and the steep
material and the light both follow the corner's normal, so every crag was the cliff from its first centimetre over
the deck: a hard line and a colour step (the deck's pale cyan to the cliff's white and grey) round each foot, one even
16 m grain over every face, and the four crags alike (by face area under the old band, cliff on 100, 78, 100 and 92%
of `A`, `B`, `C`, `D`).

**The mend, no position moved** (every vertex position, index, the collision digest and the level-of-detail sidecars
byte for byte the flown packages'; only `model.glb`'s normals and `remake.json` differ):

- **The crags' own steep band, 25 to 40 degrees** (ADR 0211's `slope_band_degrees`, the recipe's
  `mountain.slope_band_degrees`; the client already reads it): the gentle ground, the benches, `D`'s way up and the
  ledges take the deck's own ice, in the same world projection as the deck beside them, the faces the cliff, the two
  blended between. By face area ice / blend / cliff: `A` 1 / 11 / 88%, `B` 47 / 41 / 12%, `C` 1 / 5 / 94%, `D` 20 /
  31 / 49%. The band alone (trials t1 to t3) left the foot of a steep face as hard as before. The lane first chose
  30 to 55 (FY: `A` 2 / 51 / 47%, `B` 58 / 41 / 0%, `C` 1 / 45 / 53%, `D` 28 / 48 / 25%); the orchestrator chose 25
  to 40 (FX) as the default from the sheets below: the feet are mended alike, but under 30 to 55 `B` is no longer a
  crag (a pale mound of the deck's ice, barely seen at 300 m) and `D` loses about half its rock, where under 25 to 40
  every crag stays rock, `B` keeps its rim and `D`'s way up is a narrower stripe. His words were "a bit of a material
  uplift and perhaps the feet being blended in a bit better" on crags "fine as flown today": 25 to 40 is the smaller
  change that does both. FY and F (the feet eased under the table's band of 5 to 12, the least change) stay as
  alternatives by a lever.
- **The foot's normals eased** (`terrain_synth/mesh.py` `foot_normals`, the recipe's mesh `foot_normals` 5 m; off
  unless a recipe names it): a corner under 5 m over the deck leans toward straight up by a smoothstep of its height,
  so the border is the deck's ice in the deck's light and the cliff rises out of it over 5 m (165, 451, 115 and 406
  corners eased). The coarse levels of detail derive their own normals, so past their distance the foot is the
  faces' again.

Built twice to the same bytes; through the UV pass and the sidecars; `world-sheet-check --outline new --markers` on
spa1scn1 to spa3scn1 exit 1 each, its logs byte for byte the flown packages' (the eight failures by design: the
border judged against the plane 2 km below, the deck counted as a structure over each crag). The terrain tools'
regression (tag `wr7crags`): the quick part 12 the same, 0 differ.

**Seen in the client** (build `wr6-1-b469ecce`, the launcher's dry run, both controller levers off; sheets
`<imports-share>\remake\world\world-remake-7\crags\review\rows-final.jpg`, `rows-far.jpg`, crops in
`crops-final\`; row one the packages as he flew them, row two FY, row three FX). Of FY, faults first: `B` under the band is nearly all the deck's ice,
a pale mound with little of its rock rim left; `D`'s way up is a broad pale stripe that splits its north face into
two rock lobes and draws the eye; at the foot the deck's cracked-ice pattern climbs a few metres onto the steeper
ground, a little stretched. Gained: the hard line round every foot is gone (1:1 at `A` and `D`: the cliff rises out
of the deck's ice); the spires carry snow on their gentler parts, and the four crags now differ (a snow mound, two
rock spires with snow skirts, a massif of rock and snow). FX: the same feet; `A` and `C` all cliff above their snow
skirts, `B` more rock than ice with its rim, `D`'s stripe narrower; still weak, the cliff's 16 m repeat on the faces
and the deck's cracks climbing the foot. At 300 m (the coarse levels) no foot line shows either way.
The repeat of the cliff's 16 m tile on the faces is unchanged (`MERCS_SLOPE_REPEAT` is the world's). `sheet-stand`
(B, D): exit 0, 7,897 points within 1.00 cm, the drop lands; `sheet-climb` (D): exit 1 by design, ground shares
B 96, A 29, C 17, D 68%, the flown packages' figures. The GPU's own timers on the 3090 (the self-test's
profile, the hold off, stood 30 m east of `D` turning slowly, a crag filling a third of the view; flown, FY, FY,
flown): busy 1.009, 1.012, 0.922, 0.943 ms, `world: fans` 0.304, 0.309, 0.278, 0.274 ms: no difference beyond the
runs' own spread. The GTX 960 was not timed.

**The default.** spa1scn1, spa2scn1 and spa3scn1 are on `world_assets::REMADE_SCENES` already and fly the October
carve's crags (`l11\lods-2026-10-25b`). The new crags (FX) fly by default when the launcher's roots hold
`<imports-share>\remake\world\world-remake-7\crags\lods-fx\packages` ahead of the carve's folder; the
carve comes back with that folder left out. FY is `...\world-remake-7\crags\lods-1\packages`, F
`...\world-remake-7\crags\take-F\packages`, each by the lever. `lods-fx` is the chain's `lods-rec1` (FY) with
`remake.json`'s band and recipe hash for 25 to 40: the band lives in `remake.json` alone, two runs of the chain on
the same `model.glb` gave the same `model.glb` and sidecars, and the recipe built twice gives FY's `model.glb`.
