# The geometric rollout: tra1, gra4, iva3, iva5, gra1 (L9a); iva1, sur1, mou1, gra2, spa3 (L9b)

The first half is L9a's, below; the second half, L9b's (iva1, sur1, mou1;
gra2 needed nothing more; spa3 surveyed, not built), is
[its own section](#the-second-half-iva1-sur1-mou1-gra2-spa3-surveyed-l9b) at
the end.

Wave 5's lane L9a (brief): L8's rebuild of lut4's
valley ([lut4-valley.md](lut4-valley.md)) rolled out to the next five maps
of T8's census, at L8's depth (the owner's Q19 and Q25 of stage 4: "The
result is good here and I think we can roll that out to the others
successfully", "All of them."). Collision follows the remade triangles under
the relief rule (Enhanced); Classic keeps the original's geometry (W10's
refusal). The decision is [ADR 0049](../decisions/0049-world-assets-remade.md),
section *L9a*. Built and measured on 2026-10-18 against the reference
archive (SHA-256 `1F4410C0…178985`). **Unflown.**

```text
mercs-remake world-export <MW2.PRJ> <new dir> <blocks> --scene <scene>
mercs-remake world-sheet-check <MW2.PRJ> <scene> <any packages of the blocks> --markers markers-<scene>.json
    (every scene that places a block: the markers, spawns and structures the carve keeps clear of)
blender -b --factory-startup --python tools/remake/world_sheet_detail.py -- \
    tools/remake/world_detail/<map>.json <exports> crates/mercs-texgen/data/families.csv <new dir> \
    --markers markers-<scene>.json,...
blender -b --factory-startup --python tools/remake/world_uv_unwrap.py -- <new dir>/packages <uv dir>
mercs-remake world-sheet-check <MW2.PRJ> <scene> <uv dir>/packages --markers <file> --csv <file>
blender -b --factory-startup --python tools/remake/world_ground_review.py -- <detail dir> <new review dir> [--build-scale 1,5,1]
python tools/remake/world_ground_review_sheet.py <review dir>
```

## What each map's ground is (the census)

From W1's census (`imports/remake/world/w1/census-2026-10-03d/census.json`),
each block exported and measured as placed (the build scale applied). T8's
census names each map's area resource (`TRA1ARE1` and so on); the ground in
it is these kind-5 sheet blocks:

| Map | Sheet blocks | Archive triangles | As placed | Placed in | Notes |
| --- | --- | ---: | --- | --- | --- |
| tra1 | `TLADUNA` to `TLADUNY`, 25 dunes | 1,438 (44 to 106 each) | 310-342 m squares, 10 ha each, 4.5 to 98.8 m high | **tra1scn1, tra2scn1, tra3scn1, tra4scn1**, once each, all at build scale **[1, 5, 1]** | authored five times flatter than they stand; six (C, E, J, N, Q, Y) dip 0.6 to 6.4 m under the floor |
| gra4 | `TL1GRAVB` | 239 | 4.0 by 1.9 km, 854 ha, crags to 279 m: 499 ha of tops under 10°, 335 ha of walls past 45° | **gra4scn1 and gra2scn1** | gra2scn1 places it **10 m lower** (its floor crosses the crags 10 m up their walls) |
| iva3, iva5 | `TL1IVAME`, `TL1IVAMF` | 318 and 257 | 3.2 by 2.9 km and 2.5 by 4.3 km, 850 and 921 ha, to 346 and 404 m | **iva3scn1 and iva5scn1** (the same ground) | a road painted on both (`ASPHALTI`, 11.6 and 9.1 ha) |
| gra1 | `TL1GRAVA` | 311 | 1.9 by 1.3 km, 139 ha, to 179 m, mostly 10-20° | gra1scn1 only | the town's buildings, the water tanks and the piers stand on it |

Each map's other kind-5 blocks lie flat and stay the original's: tra1's road
strips and lines (`TL1STRPQ`/`R`/`S`, `TL1LINEB`/`C`, shared with the
airport scenes and a random-contract area). No random-contract area places
any remade block. A shared block changes every scene that places it: the
dunes reach tra2 to tra4 and gra4's crags reach gra2 (a second-half map).

**Structures standing on the sheets** (`world-sheet-check --markers`, node
kinds 0, 1, 2 and 7 whose footprint lies over a sheet): gra1's ten
buildings (`S_BCHRCA` to `J`) and their destroyed forms on the plateau at
33.62 m, the eight water tanks of `gra1are2` and `gra1are3` (with forms),
the three piers; iva3's and iva5's ATV (`V_BAPRTA`, 258.38 m) and the
bridge pieces over the canyon (`S_1IVABG`, `S_1IVALS`, `S_1IVARS`, partly
over both sheets); tra1 to tra4's dropship wreck (`V_BDROPC`, `V_AFLAMC`,
`VA1DROPC`) set into `TLADUNM`. W11's rows for tra1 and tra2 (the hangar
`S_BAPBSE` and the power plant `S_BNUCBE`) stand on the floor, over no
dune. gra4 and gra2 have none over the crags.

## What the rollout added to L8's recipe

L8's recipe is copied unchanged per map (`world_detail/<map>.json`: seed,
sheets and the fields below the only differences). The ground style gained
five things, each absent from L8's recipe and markers files, so lut4's
packages come out as they did (checked, *Reproduce*):

- **Structures kept on the original ground** (`structure_clear`: 10 m
  round every footprint untouched, the carve in over 20 m, and within both
  the mesh refined to 4 m so no long triangle reaches under a footprint from
  outside). W11 settles structures against the original surface, so the
  ground under each must not move: `world-sheet-check` measures it at every
  footprint sample (2 m) and fails past 0.01 m.
- **A road kept as a road** (`keep_images`: `ASPHALTI` on the iva sheets
  stays the original's plane, the carve in over 20 m round it).
- **A build scale carved as placed** (`build_scale`): the dunes are scaled
  up five times before the carve, so slopes, lengths and the walkable limits
  are the world's, and back after (exact for the archive's integer
  corners); the UV pass charts them as placed and the clay review draws them
  so.
- **Floor levels** (`floor_levels`, and always the model's floor): where a
  placement's floor crosses the sheet along no edge, every triangle it
  crosses keeps the original's surface (pinned, as the border is) and
  nothing above the level is carved below it, so the line where the floor
  meets the sheet is the original's: the six dunes dug under the floor,
  and TL1GRAVB in gra2scn1 (`floor_levels: [10.0]`).
- **The check follows it**: `world-sheet-check` takes the line where the
  floor crosses a sheet as border the remake must keep, lets a sheet lie as
  low as its original, and where other masks hold the floor flat round a
  sheet as well (16 of tra1's and tra2's dune placements stand in the play
  area's clearings) a second control with no masks at all must find the
  gap.

## The packages

Run `2026-10-18d`, from the committed tools and recipes (`scratch-l9a/pipeline.sh`:
the detail pass twice per map, both runs writing every `model.glb` and
`remake.json` byte for byte the same, then the UV pass at the 16 m repeat).
**The flights' folder is
`\the network share\the network share\Projects\OpenMercs\imports\remake\world\l9a\uv-2026-10-18d\packages`**
(29 packages, 83.5 MB, each `remake.json` role `terrain-sheet`). 2,563
archive triangles become 1,378,580, as many as sig2's canyon:

| Sheet | Triangles, archive -> remade | Carve, largest / mean | Crest drop, largest | Walkable (< 40°) after, at most | 40-45° after, at most | Wall area past 45°, m² |
| --- | --- | --- | --- | --- | --- | --- |
| 25 dunes (tra1) | 1,438 -> 133,802 (1,996 to 10,808 each) | 6.4-14.4 / 0.30-4.31 m | 1.7-8.0 m | 39.99 (TLADUNS's own original 39.99) | 44.93 (TLADUNQ) | 25,708 -> 18,345 (seven dunes have any) |
| TL1GRAVB (gra4, gra2) | 239 -> 331,865 | 34.8 / 10.70 m | 8.0 m | 39.50 | 44.50 | 3,348,332 -> 2,983,729 |
| TL1IVAME (iva3, iva5) | 318 -> 435,963 | 37.4 / 8.32 m | 8.0 m | 39.90 (its original's own) | 44.45 | 2,546,376 -> 2,250,120 |
| TL1IVAMF (iva3, iva5) | 257 -> 369,142 | 36.9 / 8.45 m | 8.0 m | 39.51 | 44.64 | 3,120,510 -> 2,632,045 |
| TL1GRAVA (gra1) | 311 -> 107,808 | 14.8 / 1.42 m | 8.0 m | 39.43 | 44.46 | 103,909 -> 75,457 |

Held back by the new rules: 7,807 of gra1's vertices and 6,336 / 6,582 of
iva's round structures, 1,291 of `TLADUNM`'s round the dropship wreck;
7,376 / 3,690 vertices of iva's road faces; the floor lines hold 4,285 of
TL1GRAVB's vertices (gra2's 10 m line and the foot) and 19 to 142 of each
sunk dune's.

**The steep dunes stay nearly plain.** Eighteen dunes take a mean carve of
2.3 to 4.3 m; seven (`E`, `G`, `L`, `M`, `N`, `S`, `W`) take 0.3 to
1.5 m. Stretched five times, those dunes are mostly 30 to 45° faces with
creases between them, where L8's walkable rule (a face under 40° stays at or
under 39.5°, one under 45° at or under 44.5°) leaves almost no room: the
rule's last stages (the gradient bound tightened, then the carve halved round
what still breaks) take back most of what the noise carved. It is L8's
rule unchanged; L8 met the same on lut4's steepest pyramid faces, which the
owner accepted (stage 4's Q16). A question to him below.

**`world-sheet-check`**, on every placement in every scene that places a
remade block (`check-2026-10-18d`): **107 of 107 placements meet the relief
within 0.01 m** at strength 1 and at the cap (largest gap 0.0044 m, a
border vertex rounded through `f32`); border moved at most 0.0008 m and lost
at most 0.0044 m; nothing under its original's lowest point; nothing outside
the footprint. The control (no sheet or road masks) finds 6.3 to 125.6 m,
but at 16 dune placements in tra1 and tra2 it finds nothing, because those
dunes stand in the play area's clearings: there the control with no masks
finds at least 43.1 m (tra1) and 15.4 m (tra2). **Every marker and spawn
over a sheet (100, over the nine scenes) stands where it stood, dropped
0.000 m. Every structure over a sheet (81 rows: placements and their
destroyed forms) stands on ground that moved 0.000 m.** Under the relief
rule each sheet collides on its own triangles, positions' SHA-256 printed
per package in the logs.

An earlier run (`2026-10-18b`, superseded) carved round the structures
without the finer mesh: gra1's buildings and iva's ATV then stood on ground
moved by up to 4.7 cm, where a long triangle reached under a footprint from
outside the clear radius. That is what the 4 m mesh round structures fixes;
the check caught it.

**Reproduced from the edited tools**: the detail pass on lut4's recipe
with L8's markers writes L8's two `model.glb` byte for byte
(`detail-2026-10-16b`); the UV pass on L8's detail packages writes the
flown `uv-2026-10-16b` byte for byte; the cliff style on `TL1WHAMO` writes
W3s's package byte for byte (`regress-2026-10-18`).

**The clay review** (`review-2026-10-18d-<map>`, the dunes drawn at their
build scale): every sheet from three sides whole and close, original
beside remade; the anchor matches to the pixel on all 29; every remade view
differs (27,134 to 398,895 pixels of 518,400).

## In the client

No client code changes. `MERCS_WORLD_ASSETS=remade` with the folder in
`MERCS_WORLD_ASSETS_DIR` and the relief on draws and collides with them;
the self-test logs name them (`sheet collision: 25 placements: 1438
original triangles out ... 133802 remade in, in 51 targets` on tra1scn1,
331,865 in 128 targets on gra4scn1, 805,105 in 256 on iva3scn1 and
iva5scn1, 107,808 in 32 on gra1scn1). **M9's variety reaches every one**:
`sheet variety census` on each map lists the sheets' images (tra1's
`TRA1GROU` key on all 133,802 triangles; gra4's three images; iva's
`IVA1GROU` and the road's; gra1's two), every sheet run marked 1, no archive
face or remade structure wearing them.

Frames (`imports/remake/world/l9a/renders-1`, the owner's flight
environment from the launcher's dry run with the l9a folder added to the
roots, relief 20, scratch caches; compared in RGB; sheets in `sheets/`):

- **Fixed cameras at relief 20, Enhanced** (`--probe shading-review`, the
  T8 census's camera as row one, then its pair and the probe's own views):
  the base build `wave5-stage5-w10.exe` and this build agree to the pixel
  with the l9a folder out of the roots (0 px over 22, 23, 23, 21 and 23
  frames on tra1, gra4, iva3, iva5, gra1); with it, 19.6 M, 19.7 M, 24.9 M,
  22.7 M and 7.5 M px change. The flat albedo pass of the remade sheets is
  beside each. The other placing scenes, the probe's views: tra2 17.9 M,
  tra3 13.9 M, tra4 17.9 M, gra2 9.3 M px over 20 frames each.
- **Self-test**: gra1scn1 base against this build 0 px over 13 frames;
  with the remade sheets 0.30 M px (its camera looks mostly at the town);
  the nearest-filter control 11.8 M px. Self-tests with the remade sheets on
  all five maps logged no error.
- **Classic** (tra1scn1, iva3scn1): the base as flown against this build
  with the world-assets lever forced on and only the l9a folder in the
  roots: 0 px over 13 frames each (W10's refusal).
- **A scene that places none**: sig2scn1 with the l9a folder in the roots
  against the base: 0 px over 13 frames.
- `--probe all sig2scn1`: all passed under the GPU and CPU world renderers,
  relief off and 20. Every run's log names no error; every run that draws
  the player's Mech logs "catapult drawn from its package".
- **Sheet probes**: `sheet-stand` passes on tra1, gra4, iva3 and gra1 (the
  support is the drawn surface at every 16 m point, 0.00 to 0.06 cm; a Mech
  dropped where the carve took most lands and stands on the drawn surface).
  `sheet-climb` passes on iva3; on gra1 it fails as on lut4 (walked down at
  full throttle from the sheet to the relief the Mech leaves the ground
  once, steepest 4 m step 21.9°; L8's open finding, not measured against the
  original).

## What changes for a fight

L8's measurement (`l8_valley_tests`, now any sheets by name,
`MERCS_L8_POLYS`): Enhanced, relief 20, recipe 4, the original's sheets
against the remade, sight lines between fixed points and one fight per
scene (a sample, not a rule: one fight's stream is chaotic).

| Scene | Pairs | Clear, original -> remade | Opened / closed | Fight: AI shots | Updates against the world |
| --- | ---: | --- | --- | --- | --- |
| tra1scn1 | 43,869 | 10,502 -> 10,546 | 606 / 562 | 95 -> 96 | 0 -> 0 |
| tra2scn1 | 11,142 | 3,913 -> 3,952 | 187 / 148 | 78 -> 120 | 0 -> 0 |
| gra4scn1 | 10,173 | 4,923 -> 4,809 | 98 / 212 | 53 -> 63 | 0 -> 0 |
| gra2scn1 | 11,432 | 6,627 -> 6,551 | 40 / 116 | 13 -> 19 | player 248 -> 187 |
| iva3scn1 | 17,584 | 8,476 -> 8,453 | 178 / 201 | 56 -> 92 | 0 -> 0 |
| iva5scn1 | 25,086 | 12,339 -> 12,357 | 265 / 247 | 39 -> 39 | 0 -> 0 |
| gra1scn1 | 33,159 | 13,389 -> 13,210 | 140 / 319 | 70 -> 71 | AI 340 -> 4,831 |

About 2 to 3% of the lines change on each map, opening about as often as
closing on the dunes and iva, more closing on gra1, gra2 and gra4 (1 to 2%
fewer clear).

**gra1: an AI against a carved wall.** In gra1's remade fight AI 2 spent
4,706 updates (26 s) against the world at one place, (893, 26, 106) m, and
walked 122 m where it had walked 1,034 m over the original's sheets. The
original's face there is one 47.3° plane, past the 45° at which a Mech's
feet meet a wall; past 45° L8's recipe carves hollows, ledges and broken
rock with no walkable limit, and the remade triangles there stand at up to
86°. A walk measured from sixteen bearings at that spot (a Mech kept
whole, 20 s at full throttle, `l9a_a_mech_driven_at_one_spot_of_a_sheet`):
from the bearings facing the wall both surfaces stop it (the
original's 105 updates against it, the remade's 597), the longest run
against the remade wall 3 updates (no Mech wedged), and the original's
longest run, 1,066 updates, is on another bearing. So the remade wall stops
a Mech as the original's does, with more, shorter contacts; that the AI's
4,706 updates come from its avoidance meeting a broken wall where it slid
off a plane is a hypothesis this walk does not settle. No rule changes
(no RULE); a question to the owner below.

## Reproduce

`imports/remake/world/l9a/`: `export-2026-10-18` (the four exports),
`markers-2026-10-18` (each scene's markers, spawns and structures the pass
read), `detail-2026-10-18d-<map>` (packages, `blend/`, `summary.json` with
provenance), `uv-2026-10-18d` (**the flights' packages**),
`check-2026-10-18d`, `review-2026-10-18d-<map>` (clay, original beside
remade from three sides, `<poly>-sheet.png`, `contact.png`, `checks.json`),
`renders-1` (the client's frames), `scripts` (the pipeline, the checks and
the render drivers).

## The second half: iva1, sur1, mou1, gra2; spa3 surveyed (L9b)

Wave 5's lane L9b (brief): the rest of T8's sheet,
L9a's recipe per map (`world_detail/iva1.json`, `sur1.json`, `mou1.json`:
L8's fields, L9a's `structure_clear`, a seed and the sheets; sur1 adds a
floor level), the same commands, the same rules. Built and measured on
2026-10-18 against the reference archive. ADR 0049, section *L9b*.
**Unflown.**

### The census

From W1's census, each block exported and measured as placed:

| Map | Sheet blocks | Archive triangles | As placed | Placed in | Notes |
| --- | --- | ---: | --- | --- | --- |
| iva1 | `TL1IVAMA`, `TL1IVAMB`, `TL1IVAMC` (`IVA1CLIF`) | 113, 138, 138 | 0.8-3.8 km long ridges, 105, 364 and 478 ha, to 245, 352 and 269 m; 248 ha of faces past 45° | iva1scn1 only | on the floor; no structure over them; six markers and spawns on `TL1IVAMC` |
| sur1 | `TLBMTNXA`-`XD`, `TLBMTNYA`-`YD`, `TLBMTNZA`, `TLBMTNZB` (`SUR1GRO3`) | 40 to 158 each, 1,070 | 0.4-1.4 km hills to 378 m, 470 ha | sur1scn1 only | **the scene places all ten 0.28 m higher than authored**: the six X and Z hills stand 0.28 m over the floor on their open foot edges, the four Y hills (authored 0.30 m under it) dip 2 cm under it; no structure over them |
| mou1 | `T_1DSHLD` (the mountain, `MOU1GRO3`) | 118 | 1.3 by 1.6 km, to 503 m; a crater open to the floor, where the dish sits | mou1scn1 only | the HPG station, the dish's focal mount and its four arms stand on it |
| mou1, rec1 | `TLAMNTNB`, `TLAMNTND`, `TLBMNTNJ`, `TLBMNTNK`, `TMAMNTNA` | 150, 150, 126, 126, 74 | to 105, 410, 252, 40 and 45 m | **mou1scn1 and rec1scn1**, at the same heights | each scene binds its own images (`MOU1GRO*` and `REC1GRO*`); `TLAMNTNB` dips 0.21 m under the floor, `TMAMNTNA` lies 1 cm over it |
| gra2 | `TL1GRAVB` | 239 | L9a's | gra2scn1 and gra4scn1 | **nothing to build**: gra2's only sheet is L9a's, checked again (1 of 1, ten markers 0.000 m) |

Left the original's, each a sheet: **mou1's dish** `T_1MNDSH` (60 triangles,
506 by 494 m, 304-460 m up, `SSMESH`, a metal mesh), a structure and not
ground; rec1scn1's own `TLAMNTNC` and `TSBMNTNA` (not on T8's sheet, and
over no remade block); and spa3 (below).

### What the second half added

Nothing to the detail pass (L8's and L9a's packages stand, and every field
the pass reads from L9a's nine scenes' markers comes out the same). Three
things in `world-sheet-check`, each found by a check that failed:

- **A sheet left the original's stands on a remade one as a structure
  does** (its own triangles in plan, sampled every 2 m, as a structure's
  hull is). The dish fills the crater of the remade mountain; without this
  the carve would have reached under its rim. The markers file lists it in
  `structures_model`, L9a's `structure_clear` keeps 10 m round it uncarved,
  and the check holds its ground to 0.000 m. (A first version took the
  sheet's convex hull, which on lut4 laid the winding valley floor
  `TL1LUTRC` over 10,000 samples of the slopes beside it: a sheet is no
  box. The dish is a disc either way, and the final rule's markers rebuild
  mou1's six `model.glb` byte for byte.)
- **A sheet placed over the floor meets it at its lift.** sur1's six X and Z
  hills and `TMAMNTNA` had no edge in the floor band, so the check measured
  nothing and refused them as vacuous. A sheet whose original lies wholly
  over the band now meets the floor at its own lowest level, the seam its
  original keeps, measured against the relief raised by that much; a sheet
  touching the floor is measured as before. The Y hills' 2 cm dip is L9a's
  floor-line rule (`floor_levels` [-0.28]: the scene's floor in model
  metres).
- **A point on an open edge is on it.** One dish footprint sample lay on the
  crater rim's open edge: the original's triangle rounded it outside, the
  remake's (the same line, split at its midpoint) inside, and the check read
  456 m of moved ground where nothing moved. A point within 1e-4 archive
  units of a triangle's plan is on it; each structure row now says where its
  ground moved most.

### The packages

Run `2026-10-18a`: the detail pass twice per map (every `model.glb` and
`remake.json` the same), the UV pass at the 16 m repeat. **The flights'
folder is `<imports-share>\remake\world\l9b\uv-2026-10-18a\packages`**
(19 packages, 68 MB, each `remake.json` role `terrain-sheet`). 2,203
archive triangles become 1,132,967 (fewer than a trial without markers:
L8's mesh is finest near the play area and grows away from it).

| Sheet | Triangles, archive -> remade | Carve, largest / mean | Walkable (< 40°) after, at most | 40-45° after, at most | Wall area past 45°, m² |
| --- | --- | --- | --- | --- | --- |
| TL1IVAMA (iva1) | 113 -> 20,724 | 32.0 / 7.59 m | 39.51 | 44.49 | 592,394 -> 459,281 |
| TL1IVAMB (iva1) | 138 -> 193,697 | 30.1 / 7.55 m | 39.91 (its original's own) | 44.83 (its own) | 1,777,009 -> 1,287,509 |
| TL1IVAMC (iva1) | 138 -> 291,469 | 28.0 / 3.50 m | 39.98 (its own) | 44.91 (its own) | 112,424 -> 65,034 |
| TLBMTNXA-XD (sur1) | 473 -> 147,256 | 23.3-32.8 / 3.10-8.12 m | 39.97 (TLBMTNXC's own) | 44.80 | 456,450 -> 319,603 |
| TLBMTNYA-YD (sur1) | 310 -> 22,907 | 12.7-15.8 / 2.47-5.53 m | 39.49 | 44.92 (TLBMTNYA's own) | none |
| TLBMTNZA, ZB (sur1) | 287 -> 84,984 | 29.5, 32.6 / 4.20, 6.47 m | 39.60 (its own) | 44.88 | 614,552 -> 468,456 |
| T_1DSHLD (mou1) | 118 -> 229,672 | 35.4 / 9.89 m | 39.49 | 44.42 | 1,341,434 -> 1,119,347 |
| TLAMNTNB, ND, TLBMNTNJ, NK, TMAMNTNA (mou1, rec1) | 626 -> 142,258 | 10.2-35.8 / 1.29-6.87 m | 39.65 (TLAMNTNB's own) | 44.98 (TMAMNTNA's own) | 1,275,464 -> 1,011,008 |

Held back: 5,512 of the mountain's vertices round the dish, the station,
the mount and the arms; 487 of iva1's round its markers; 754 of sur1's Y
hills and 175 of `TLAMNTNB`'s on their floor lines.

**`world-sheet-check`** (`check-2026-10-18a`, every placing scene): **25 of
25 placements meet the relief within 0.01 m** (iva1 3, sur1 10, mou1 6,
rec1 5, gra2 1 with L9a's block), the control finding at least 4.24 m at
every one; border moved and lost at most 0.0008 m (gra2's, as L9a measured
it), 0.0000 m on L9b's sheets; nothing under its original's lowest point.
**The 19 markers and spawns over a sheet stand where they stood (0.000 m);
the 13 structure rows on mou1's mountain (the dish, the station and its
form, the mount and its four arms with their forms) stand on ground moved at
most 0.0004 m.** L9a's 107 placements, checked again with the edited check,
all meet, with the same structure rows, and the markers, spawns and
`structures_model` the pass reads are the same in all nine files.

**Found on the way, not this lane's to change: lut4's flown packages move
the ground under its structures.** L8 built lut4's valley (`uv-2026-10-16b`)
before L9a's structure rule. Checked now with it, `TL1LUTRA` and
`TL1LUTRB` meet the relief, but 110 of 112 structure rows stand on ground
the carve moved (the other two are the valley floor, 0.000 m): the town's buildings on the plateau at 97.24 m (`S_1LUTB*`,
`S_1BLD*`) by 0.6 to 7.1 m, the dead Mechs (`S_1DEAD*`) by 2.0 to 12.5 m,
the wrecked tanks by 1.1 to 2.9 m (`regress-2026-10-18/lut4`). Under the
remade valley those stand partly over carved ground; lut3 and lut6 place
the same sheets.

**The clay review** (`review-2026-10-18a-<map>`): every sheet from three
sides, original beside remade; the review's checks pass on all 19.

### In the client

No client code changes. The logs name the sheets: `sheet collision: 3
placements: 389 original triangles out ... 505890 remade in` on iva1scn1,
255,147 on sur1scn1, 371,930 on mou1scn1, 142,258 on rec1scn1. **M9's
variety reaches every one** (`sheet variety census`: iva1's `IVA1CLIF` on
all 505,890 triangles, sur1's `SUR1GRO3`, mou1's two images, rec1's two),
no archive face or remade structure wearing them; on rec1scn1 the five
shared blocks' materials bind rec1's own images by their surface words
(`5 materials bound by their surface words`), and rec1's own two sheets
stay unvaried archive faces.

Frames (`imports/remake/world/l9b/renders-1`, the owner's flight
environment from the launcher's dry run with the l9b folder added to the
roots, relief 20; compared in RGB; sheets in `sheets/`):

- **Fixed cameras at relief 20, Enhanced** (the T8 census's camera as row
  one, its pair, the probe's own views): the base build and this build agree
  to the pixel with the l9b folder out of the roots (0 px over 23, 22 and 23
  frames on iva1, sur1, mou1); with it, 11.4 M, 11.8 M and 15.0 M px change;
  rec1scn1 8.6 M px over 20 frames; **gra2scn1 with the l9b folder 0 px**
  over 22 frames. The flat albedo pass is beside each.
- **Self-test**: mou1scn1 base against this build 0 px over 13 frames; with
  the remade sheets 1.49 M px; the nearest-filter control 14.6 M px.
  Self-tests with the remade sheets on iva1, sur1, mou1 and rec1 logged no
  error.
- **Classic** (sur1scn1, mou1scn1): the base as flown against this build
  with the world-assets lever forced on and only the l9b folder in the
  roots: 0 px over 13 frames each ("Classic refuses remade sheets").
- **A scene that places none**: sig2scn1 with the l9b folder in the roots
  against the base: 0 px over 13 frames.
- **Sheet probes**: `sheet-stand` passes on iva1, sur1 and mou1 (the support
  is the drawn surface at every 16 m point, 0.00 cm). `sheet-climb` passes
  on sur1 and mou1 (walked up and down 55 m and 44 m between the relief and
  a sheet, never leaving the ground); on iva1 it fails: of the 12 greatest
  3 m climbs from the relief onto the ridges, all 12 stop short of the top
  (the ridges' feet are mostly `IVA1CLIF` walls; 3 of 185 bearings meet
  ground past 45° within 20 m of the border), while the share of the
  ridges' upward surface a Mech's feet meet as ground rises from 56, 59
  and 98% to 73, 75 and 99%. The probe takes remade sheets only, so the
  same climbs over the original's ridges are not measured (a run over
  them fails at its first check).
- `--probe all sig2scn1`: all passed under the GPU and CPU world renderers,
  relief off and 20. Every run's log names no error and every
  run that draws the player's Mech logs "catapult drawn from its package".

### What changes for a fight

L8's measurement by name (`MERCS_L8_POLYS`), Enhanced, relief 20:

| Scene | Pairs | Clear, original -> remade | Opened / closed | Fight | Updates against the world |
| --- | ---: | --- | --- | --- | --- |
| iva1scn1 | 51,145 | 41,132 -> 41,090 | 85 / 127 | no impact in 20,000 ticks either way (the AI never closes) | 0 -> 0 |
| sur1scn1 | 13,839 | 7,333 -> 7,344 | 119 / 108 | AI shots 6 -> 5, impacts 0 -> 4 | AI 4: 296 -> 296, at the same place on the floor, off every sheet |
| mou1scn1 | 12,866 | 9,264 -> 9,259 | 11 / 16 | 15 impacts each, all on the world | 0 -> 0 |
| rec1scn1 | 41,183 | 16,302 -> 16,302 | 5 / 5 | no impact either way | 0 -> 0 |

0.02 to 1.6% of the lines change per map. The measurement's own check that
"the fight fights" fails on iva1, sur1 (its original's fight) and rec1,
where no shot lands in 20,000 ticks; the sight lines and routes print
before it. **No AI met a carved wall** as gra1's did in L9a.

**The 16-bearing walk** (`l9a_a_mech_driven_at_one_spot_of_a_sheet`, at a
40-50° face nearest each map's markers): sur1's `TLBMTNXC` 43° face at
(1608, -787) m: 16 updates against the world on the original, 326 on the
remade, 314 of them walking up it from the west (one run of 303 updates,
1.7 s), which still walked 155 m against the original's 154; iva1's
`TL1IVAMB` 50° face at (218, 417) m: 17,341 -> 7,678; mou1's mountain 42°
face at (513, -68) m: 7,663 -> 4,611. No walk wedged: each moved at least
55 m.

### spa3: the survey

spa3scn1's ground is the station's own ice, `SPAICE1` (P9's ice family):

| Block | Triangles | As placed in spa3scn1 | Also in |
| --- | ---: | --- | --- |
| `T_1IBTRE` | 37 | a 1.9 by 1.2 km slab from 13 m under the floor plane to its top at 107.76 m, **the deck**: 270 ha of it under 10° | spa1scn1, spa2scn1 (deck 1,997.76 m up) |
| `T_1IBTRA`-`TRD` | 108-117 | ice crags standing on the deck, to 98 m over it | spa1scn1, spa2scn1 |
| `T_1YFBSC` | 4 | a flat plate on the deck | spa1scn1, spa2scn1 |
| `T_1IBNON`, `T_1ICEFL` | 168, 32 | a body under the deck from 1.4 m up, and its base | spa3scn1 only |

There is no floor of the station's own and no relief either way (the check
reads amplitude 0); spa1 and spa2 stand the same deck nearly 2 km up with
the station's buildings on it. A survey run (`survey-spa3-2026-10-18`,
scratch packages from L8's recipe with every marker, spawn and structure of
the three scenes kept clear; not shipped): the deck's flat ice carves to a
mean 1.2 m of shallow hollows with round plateaus where the markers keep it
clear, the crags to broken ice; every marker and spawn (11 over the deck in
spa3, 1 and 7 in spa1 and spa2) and every structure on the deck (13 rows in
spa1, 19 in spa2) on ground moved 0.000 m. What a build would still need:
the check proves nothing on a station (no relief to meet: "the control found
no gap" at every placement); spa3 places the slab 95 m under its authored
floor, which the floor-line rule assumes at the model's zero (the border
moved 29 m where the floor plane crosses the slab, a plane nothing draws
there); and the shared blocks change spa1 and spa2 too. In the client
(`renders-1/survey-sheets/`, T8's two cameras and the probe's views, the
survey packages in the roots): the remade ice draws and collides with no
relief under the station (344,712 triangles on spa3scn1, 14.1 M px over 22
frames; 20.1 M and 20.4 M px on spa1 and spa2), and it takes M9's variety,
so P9's darker ice shows on it, the first place it does; the markers'
clearings read as round rims in the flat deck, and the carved body under
the deck shows thin dark slivers past the deck's edge (it reaches up to
16 m past its footprint). The choice is the owner's (L9b's report).

### Reproduce

`imports/remake/world/l9b/`: `export-2026-10-18`, `markers-2026-10-18`
(the markers the pass read) and `markers-2026-10-18-final` (the final
check's, which rebuild mou1 byte for byte:
`regress-2026-10-18/detail-2026-10-18b-mou1-final-markers`),
`detail-2026-10-18a-<map>` (packages, `blend/`, `summary.json`),
`uv-2026-10-18a` (**the flights' packages**), `check-2026-10-18a-final`
(the final check; `check-2026-10-18a` is the same run one rule earlier,
with the same verdicts), `review-2026-10-18a-<map>`,
`survey-spa3-2026-10-18`, `renders-1` (with `sheets/` and
`survey-sheets/`), `ai-2026-10-18` (the fights, sight lines and walks),
`regress-2026-10-18` (L9a's nine scenes and lut4 with the edited check),
`scripts`.

## L10: the 45-50 degree faces smoothed, every map re-carved, lut4 rebuilt; Dead-Eye on tra3; the far ground

Wave 5's lane L10 (brief), built on 2026-10-19
against the reference archive. ADR 0049, section *L10*; ADR 0048, section
17 (the AI's probe). **Unflown.**

### The 45-50 degree band, smoothed

The owner's Q9 of stage 6 ("agreed, smooth them"): past the 45 degrees at
which a Mech's feet meet a wall, L8's recipe carved hollows, ledges and
broken rock with no slope limit, so a 47 degree face came back as facets up
to 86 degrees (gra1's, where an AI spent 26 s). **The rule**
(`world_sheet_detail.py`, the recipe's `walkable.smooth_limit` 50 and
`smooth_excess` 3): every triangle made from an original face of 45 to 50
degrees stays **within 3 degrees of that face's slope, steeper or
shallower, and never under 45**, so no facet stands proud of the wall, no
ledge or foothold opens on it, and the wall reads as the wall it is; on the
band's edges the carve's gradient bound is the band's own room, as a
walkable face's is (along the fall line `tan(3°) × 0.6`, across it what
tilts the face 3 degrees), and the same rounds that hold a walkable face
(drawn toward the triangle's mean, bounded tighter, halved) hold it. Faces
under 45 and past 50 are carved by L8's and L9a's rules unchanged. A recipe
without `smooth_limit` carves as before: every map's recipe as the owner
flew it, run through the edited tool, writes the flown lane's `model.glb`
byte for byte (gra1, gra4, iva3, tra1, iva1, sur1, mou1 and lut4: 50 of 50
packages), and that run's summary is the band's *before* below.

Every triangle from a 45-50 degree face, before (L8's, L9a's and L9b's
carve; lut4's is L8's, before the structure rule) and after (`band-final.txt`
on the share):

| Map | Sheets | Triangles from 45-50 degree faces | Their slopes before | after | Past 60 degrees, before -> after | Past 80 | Under 45 | Steeper than their face, at most |
| --- | ---: | ---: | --- | --- | --- | --- | --- | --- |
| gra1 | 1 | 4,474 | 0.2-90.0 | 45.0-51.3 | 809 -> 0 | 460 -> 0 | 1,323 -> 0 | 43.1 -> 2.8 |
| gra4 (gra2) | 1 | 10,830 | 25.4-90.0 | 45.1-52.3 | 1,069 -> 0 | 139 -> 0 | 1,936 -> 0 | 42.6 -> 3.0 |
| iva3 (iva5) | 2 | 22,879 | 0.3-90.0 | 45.0-52.1 | 2,418 -> 0 | 307 -> 0 | 4,901 -> 1 | 43.6 -> 2.9 |
| tra1 (tra2-tra4) | 25 | 2,132 | 2.6-89.8 | 45.0-52.8 | 518 -> 0 | 151 -> 0 | 596 -> 4 | 43.6 -> 3.0 |
| iva1 | 3 | 47,849 | 0.2-90.0 | 45.0-52.5 | 3,631 -> 0 | 1,060 -> 0 | 17,915 -> 11 | 44.8 -> 3.0 |
| sur1 | 10 | 27,555 | 0.4-90.0 | 45.0-52.3 | 4,832 -> 0 | 1,196 -> 0 | 9,241 -> 23 | 44.9 -> 2.9 |
| mou1 (rec1) | 6 | 17,088 | 0.0-89.9 | 45.0-52.6 | 1,923 -> 0 | 322 -> 0 | 5,488 -> 0 | 43.6 -> 2.8 |
| lut4 (lut3, lut6) | 2 | 24,880 | 2.5-90.0 | 45.0-52.2 | 4,336 -> 0 | 3,348 -> 0 | 7,543 -> 0 | 44.7 -> 3.0 |

Across the eight recipes the band's triangles came back between 0 and 90
degrees; now between 45.0 and 52.8 (a face of 49.9 degrees may reach its
own 52.9). The few under 45 after (39 triangles of 157,687) are triangles
the pass leaves at their own uncarved slope (on a pinned border, a floor
line or round a structure), which the floor allows. The wall area past 45
degrees, which the old carve cut by 11-29% (tra1's dunes 29%, gra1 27%),
now stays within 10-20% of the original's (tra1 10%, gra1 17%). Sheets with
no 45-50 degree face come out as flown to the pixel in the clay review (19
of tra1's 25 dunes, 4 of sur1's 10 hills); every remade sheet's walkable
limits are L8's (at most 39.5 degrees, or the original's own, and 44.5).

**gra1's face** at (893, 106) m, the 47.3 degree plane where L9a's fight
held an AI 26 s: `closeup-1/` renders it in clay from 60, 140 and 320 m,
the original, L9a's carve and L10's from one camera; the clay review's
close view from 30 degrees (`triplets-gra1`, row 4) shows the same face:
L9a's row of broken teeth, L10's plane with shallow, smooth gullies.

### Every remade ground re-carved, and lut4's valley rebuilt

All eight recipes run again with the band (`2026-10-19a`; lut4 `2026-10-19c`),
the seeds unchanged, each detail pass twice (every `model.glb` and
`remake.json` the same), then the UV pass. **One packages folder for the
whole set**, which a flight takes in place of L8's, L9a's and L9b's three:
`<imports-share>\remake\world\l10\uv-2026-10-19c\packages`
(50 packages, 243 MB; every `model.glb` compared with the local copy; SHA-256
in `uv-2026-10-19c-sha.txt`). The markers, spawns and structures each pass
keeps clear are this branch's `world-sheet-check --markers` over all sixteen
placing scenes (`markers-l10`); for L9a's and L9b's scenes every field the
pass reads is the same as theirs.

**lut4's valley under L9a's structure rule** (the owner's Q13 and Q22):
`lut4.json` takes L9a's `structure_clear` (10 m round every footprint
uncarved, the carve in over 20 m, a 4 m mesh there) for every structure and
wreck of lut3, lut4 and lut6: the town's 105 buildings on `TL1LUTRB`'s
plateau, the dead Mechs (the scrap) and their wrecks on `TL1LUTRA`.
`TL1LUTRC`, the valley floor, stays the original's. Three things the rebuild
met, each an option only `lut4.json` takes, so the other recipes carve as
before:

- **The valley floor beside the sheets** (`structure_clear.over_sheet_only`):
  `TL1LUTRC`, a sheet left the original's, is listed as a structure on both
  sheets (L9b's rule) with 56,827 footprint samples, nearly all beside them
  and the rest on their pinned floor border; counted, they refined a 4 m
  strip along the whole border (`TL1LUTRA` 313,458 -> 604,891 triangles in
  a trial). Only samples over the sheet off the floor count.
- **More rounds** (`refine.max_rounds` 24): the 4 m mesh round the town
  settles in 19.
- **The archive's T-junction cracks and the flaps** (`close_t_junctions`):
  the town's mesh opened `TL1LUTRB`'s border by 699 m along a 40 m line
  beside the town (world-sheet-check, `border_far.py`): sliver triangles
  A-M-B hanging on an edge two faces still share whole. The pass now joins
  the archive's zero-width T-junction cracks before refining (1 on
  `TL1LUTRA`, 3 on `TL1LUTRB`) and removes such flaps after (1,326): border
  moved 0.0000 m.

`TL1LUTRA` 384 archive triangles -> 448,263 (L8's 313,458), `TL1LUTRB` 444
-> 584,453 (L8's 331,205), the difference the 4 m mesh round the town and
the wrecks; carve up to 34.2 and 33.5 m. **Every structure row of lut3,
lut4 and lut6 stands on ground moved 0.000 m** (lut4's 112 rows, where L8's
packages moved the town's buildings 0.6-7.1 m and the dead Mechs up to
12.5 m), so the scrap and the dead Mechs stand on the remade surface as the
town does. The clay review (`review-2026-10-19c-lut4`) shows the slopes as
L8 carved them, untouched round the wrecks and the town.

**world-sheet-check, every placement of the sixteen scenes**
(`check-2026-10-19c-head`, the check at this branch's head): **137 of 137
placements meet the relief within 0.01 m**, the border kept, every marker
and spawn over a sheet 0.000 m, every structure row on ground moved 0.000 m:

| Scene | Placements meeting | Control, least gap (m) | Border moved / lost, at most (m) | Markers and spawns over a sheet, largest drop | Structure rows, largest ground change (m) |
| --- | --- | --- | --- | --- | --- |
| tra1scn1 | 25/25 | 0.00 (no masks 43.09) | 0.0000 / 0.0000 | 18, 0.000 m | 3, 0.0000 |
| tra2scn1 | 25/25 | 0.00 (no masks 15.42) | 0.0000 / 0.0000 | 7, 0.000 m | 3, 0.0000 |
| tra3scn1 | 25/25 | 6.32 | 0.0000 / 0.0000 | 6, 0.000 m | 3, 0.0000 |
| tra4scn1 | 25/25 | 15.70 | 0.0000 / 0.0000 | 6, 0.000 m | 3, 0.0000 |
| gra4scn1 | 1/1 | 125.59 | 0.0006 / 0.0044 | 7, 0.000 m | 0 |
| gra2scn1 | 1/1 | 89.50 | 0.0008 / 0.0008 | 10, 0.000 m | 0 |
| iva3scn1 | 2/2 | 66.31 | 0.0001 / 0.0001 | 15, 0.000 m | 14, 0.0000 |
| iva5scn1 | 2/2 | 66.47 | 0.0001 / 0.0001 | 17, 0.000 m | 14, 0.0000 |
| gra1scn1 | 1/1 | 89.85 | 0.0000 / 0.0000 | 14, 0.000 m | 41, 0.0000 |
| iva1scn1 | 3/3 | 46.52 | 0.0000 / 0.0000 | 6, 0.000 m | 0 |
| sur1scn1 | 10/10 | 20.10 | 0.0000 / 0.0000 | 0 | 0 |
| mou1scn1 | 6/6 | 4.24 | 0.0000 / 0.0000 | 3, 0.000 m | 13, 0.0000 |
| rec1scn1 | 5/5 | 27.47 | 0.0000 / 0.0000 | 0 | 0 |
| lut3scn1 | 2/2 | 183.66 | 0.0000 / 0.0000 | 19, 0.000 m | 10, 0.0000 |
| lut4scn1 | 2/2 | 145.37 | 0.0000 / 0.0000 | 5, 0.000 m | 112, 0.0000 |
| lut6scn1 | 2/2 | 145.28 | 0.0000 / 0.0000 | 18, 0.000 m | 10, 0.0000 |

The check gained two things on the way, both in `mercs-remake`: **a point
within half a millimetre of a triangle's plan is on it** (`ON_EDGE` 1e-4 ->
0.05 archive units), since a package's `f32` corners put a border split at
its midpoint up to 0.02 units off the original's line 300,000 units out,
and the valley floor's footprint samples on that line read as having no
remade ground (366 and 387; L8's flown packages: 230); and **the box test
takes the same tolerance**, which the new unit test (a split border far
out, the old tolerance its control) found refusing such points first.

### The far ground: what culled it, and the fix

The owner's note 5 of stage 6: the terrain on iva3, gra4 and other maps
"sometimes gets culled while it should still be visible on screen at long
distance". **The cause, measured** from fixed long-range cameras
(`renders-cull-1`; the base build, the owner's flown packages, without them,
and `MERCS_DRAW_DISTANCE=far` as the control that culls nothing): the
reach's far distance. The frame culls a body whose sphere lies past it and
a face whose every corner does (the original's own rules, `reach.rs`), and
the far distance is the mission's `VIEW` record, raised under Enhanced to
reach the tuned fog. gra4scn1 authors 80,000 units (800 m) and **no fog**,
so its crags vanish whole from about 1.2 km, archive sheet and remade alike,
with nothing to hide the edge: the probe's sweep from the crags' wall at
1,200 m draws no crag at all where the unculled control draws them
(1,302,992 px of 2,073,600 differ), and the same at 1,900 and 2,600 m.
iva3scn1's far reaches its fog at 1.25 km; past it the highlands' crests,
fully fogged, still stand against a sky of another colour, and the cull
takes them away. The remade sheets make it worse but are not the cause: an
archive face is kept whole while one corner is inside the far distance,
where a remade sheet's small triangles go one by one (gra4's sweep at
1,200 m: the archive's sheet leaves a sliver of crag, 47,907 px, the remade
none). Not the packages' bounds, the dunes' build scale,
a cell (the shipped gather is the whole list) or the relief's tiles (drawn
to 6.4 km round the camera).

**The fix** (`reach.rs`, `DrawReach::whole_sheets`; ADR 0049's L10
section): under Enhanced a **terrain sheet** (node kind 5, a scenery target
its own polygons refine, archive or remade) is culled by the frustum's
sides only and drawn in the far scenery's pass, with no far distance at its
faces and the fog as read; everything else keeps the reading, and so do the
radar's plan and the shadow cascades (their slabs) and the image
enhancement view. Classic keeps the reading; `MERCS_SHEET_REACH=view` keeps
it under Enhanced. With the head build the gra4 sweep at 1,200 m draws the
crags as the unculled control does (1,302,984 px from the base, the control
1,302,992), and with the lever the head is the base to the pixel on every
view (`renders-cull-1/head-*.png`). On iva3 the highlands past the fog draw
as their fogged silhouette (170,471 px on the spawn view).

**How many remade triangles a view looks at, and the levels of detail.** The
shading review now counts, per view, the remade sheet triangles whose centre
lies within a 90 degree field of its line, by range (`renders-2`, the head
with L10's folder; the largest of each map's fixed, sweep and far views):

| Map | Remade sheet triangles in the mission | In one view, at most | Of them past 1.25 km, at most |
| --- | ---: | ---: | ---: |
| lut3/lut4/lut6 | 1,032,716 | 988,683 | 988,683 |
| iva3, iva5 | 805,105 | 611,150 | 565,027 |
| iva1 | 505,890 | 336,835 | 309,947 |
| mou1 (rec1 142,258) | 371,930 | 371,930 | 371,930 |
| gra4 (gra2) | 331,865 | 326,863 | 326,863 |
| sur1 | 255,147 | 255,147 | 255,147 |
| tra1-tra4 | 133,802 | 133,802 | 133,802 |
| gra1 | 107,808 | 107,808 | 107,808 |

The sheets were already drawn whole whenever their body passed the cull (a
remade run is one draw), so whole sheets add no draw and no triangle the
device was not already handed: what changes is that the far ones' fragments
are now kept. The counts are under sig2's canyon (1.38 million, flown since
wave 3), but a view across lut4's valley hands the device a million
triangles, nearly all past 1.25 km where a triangle covers a pixel or less:
the levels of detail L8 left owed (`build_sheet_lods.py`, W5b's sidecars,
which the client already draws by distance) are what those counts call for.
**Not built here**: their driver needs 12 GiB of commit headroom and the
machine had 2 to 10 GiB free all session beside the two other lanes; a
later lane with the headroom builds them for the 50 packages unchanged.

### Dead-Eye on tra3

The owner's Q10 of stage 6: "Sgt Unther (Dead-Eye) gets stuck on some of
the geometry on tra3 along the way to Nav Alpha". **Found by replaying his
flight** (`wave5-stage6-e-tra3scn1-20261019-012454`, the new ignored
`l10_route_tests` with no window, as `--replay-check` replays it): over the
sheets it recorded (L9a's dunes) all 91 checkpoints match, so the replay is
his flight. Dead-Eye (AI 0, a Catapult) leaves at 22 s, heading 43 degrees
for Nav Alpha, climbs `TLADUNI` from 52 s and **from 64 s stands at
(-367, 27, -1401) m at full throttle for the rest of the flight**, 9 to 21
of every 181 updates ending against the world (413 in all, in runs of at
most 3), his turn input 0. Under him the archive's face is **47.3 degrees**
(a wall to a Mech's feet), and L9a's carve had broken it into triangles of
76, 77, 86, 87 and 90 degrees facing his path.

- **The carve (step 1)**: with L10's packages his route reaches the same
  face and he is held again, at (-358, 23, -1415) m, now against triangles
  of 45.3 to 50.3 degrees on the face's plane (the band), sliding 0.3 m a
  second along it. A Mech driven at that spot from sixteen bearings
  (`l9a_a_mech_driven_at_one_spot_of_a_sheet`, 45 m out, 20 s): the
  archive's face stops it from bearings 202.5 and 225 (85 updates against
  the world), L9a's carve from 157.5 to 270 (446), **L10's from 180 to 225
  (91)**: L10's face is the archive's wall again, and fair.
- **Over the archive's own sheets** the same controls take him on another
  line from 28 s (the player's Mech, walking over other ground, meets his
  avoidance differently) and he crosses `TLADUNI` 30 m further west, never
  touching the world. So the stop is the archive's 47.3 degree face lying
  across his line, and his routing.
- **Why he presses into it**: the avoidance probe runs level from his feet
  (`0x1006484C`); climbing the walkable 29 degree face below the wall it
  meets that face first, a hit the recovered dismissal accepts as ground to
  walk over (`0x10064806`), and the pass stops there (`steering.rs`), so the
  wall further up is never probed and nothing turns him.

**The routing (Enhanced, `RULE` version 37; it reaches the
simulation)**: ADR 0048's section 17. Where the recovered probe stops on
walkable ground, a second ray along the ground underfoot (two metres up,
tilted by the slope) looks for a face too steep to walk and the recovered
avoidance steers round it; anywhere else the recovered probe stands.
Classic, recordings made before it and `MERCS_AI_PROBE=level` keep the
recovered probe. **His flight's start, replayed over L10's dunes**
(`ai-6/`): with the level probe he is held from 56 s to the end (324 m
walked, 126 updates against the world); with Enhanced's he turns along the
wall at 60 s, is clear by 75 s and walks on toward Nav Alpha (510 m, 21);
over the archive's sheets his line misses the wall either way (697 m, 0).
What the rule changes on R8's eight maps is section 17's table: stalls and
contacts fall where an actor met a wall up a slope (out1's drive 93 s
stalled to 0, rog1's fights 51 and 21 s to 0) and are unchanged where none
stands; mcc1's drive lost a leg and lut1's held fight stalled 10 s more, one
sample each.

### In the client

Frames from the owner's stage 6 flight environment (the launcher's dry run,
relief 20, Enhanced; `renders-2`, compared in RGB): on ten scenes' fixed
cameras (T8's, a far view each, tra3's at Dead-Eye's wall, lut4's town and
dead Mechs) **the head with `MERCS_SHEET_REACH=view MERCS_AI_PROBE=level`
and the owner's flown packages is the base build to the pixel** (0 px on all
236 frames), so everything else the frames show is this lane's: L10's
packages change 0.1 to 10.4 million pixels per scene (`sheets/<scene>.png`:
before | after | flat albedo). lut4's dead Mechs, which stood a few metres
over L8's carve, stand on the ground again, each on the original's surface
kept 10 m round it (a low rise where the slope round it was carved). Every
run logs no error and "catapult drawn from its package".

The rest of the frames, all from the same build: **self-tests** on gra1,
lut4 and tra3 match the base to the pixel with the control levers (0 px on
16 frames each) and differ by 13,611, 311,721 and 168,930 px with L10's
packages. The nearest-filter control differs by 13,571,187 px, so the
comparison does see a change. **Classic** tra1 and lut4 with the world
assets forced on and L10's folder alone: 0 px on 16 frames each (Classic
draws the original sheets). **sig2**, which places no L10 block: 0 px with
the control levers, 2,815 px with the head's rules. **`--probe all
sig2scn1`** under both world renderers, relief off and 20: all 17 probes
pass in all four runs (94 checks on the GPU renderer, 93 on the CPU one, no
failures; `renders-2/probe-all-<renderer>-<relief>`).

### Reproduce

`imports/remake/world/l10/`: `markers-l10` (the sixteen scenes' markers,
spawns and structures), `before-2026-10-19a-<map>` (each recipe as flown,
through the edited tool: the reproduction control and the band's before),
`detail-2026-10-19a-<map>` and `detail-2026-10-19c-lut4` (packages, blend
files, `summary.json`; `detail-2026-10-19a-lut4` is the superseded run whose
border opened), **`uv-2026-10-19c` (the flights' packages)**,
`check-2026-10-19c-head`, `review-2026-10-19a-<map>` and
`review-2026-10-19c-lut4` (clay), `triplets-<map>` (original | the flown
carve | L10's), `closeup-1` (gra1's face), `renders-cull-1` and `renders-2`
(the client's frames), `ai-1` to `ai-6` (the replays, walks and the AI
instruments), `scripts`.

The scripts rebuild it from the committed tools (each waits for commit
headroom and runs one Blender or one GPU process at a time):
`pipeline.sh RUN [map...]` runs the eight recipes by default, each through
the before pass (the recipe as flown, every `model.glb` compared with the
flown lane's), the detail pass twice (compared byte for byte) and the UV
pass, into `uv-RUN/packages`. `checks.sh RUN [review]` runs world-sheet-check
over the sixteen placing scenes with their markers, spawns and structures,
then the clay review per map. `renders2.sh ROOT sr st classic sig2 probes`
renders the client's evidence with the head build named by `EXE`, against
`wave5-stage6-w12.exe` and the owner's flown packages, under the launcher's
dry-run environment. `renders.sh` renders the long-range cameras of
`renders-cull-1`. To replay Dead-Eye's flight, run the ignored
`l10_route_tests` alone (mercs-client) with `MERCS_PRJ`,
`MERCS_WORLD_ASSETS_DIR`, `MERCS_L10_FLIGHT` (the recording),
`MERCS_L10_SHEETS=packages` or `original`, `MERCS_L10_WATCH=0` and, for
Enhanced's probe, `MERCS_L10_PROBE=ground`. For R8's AI instruments, run
mercs-app's ignored `relief_ai` tests with `MERCS_RELIEF_AI_PROBE=ground` or
unset (the level probe).

## L11: the space station's ice remade (spa1, spa2, spa3), the survey's artefacts fixed first

Wave 5's lane L11 (brief), built on 2026-10-22
against the reference archive: the owner's Q11b of stage 6 ("(b)": the deck
remade as L9b surveyed it, spa1 and spa2 changing too, its artefacts fixed
first). ADR 0049, section *L11* (a placeholder). **Unflown.**

**The flights' folder** (since L11b, below, its two seams closed:
`l11\lods-2026-10-25b\packages`; before it:
`<imports-share>\remake\world\l11\lods-2026-10-22c\packages`)
(8 packages with their level-of-detail sidecars), named in a Fly script's
`-WorldRoots` beside L12b's two (`l12\lods-sig2-20261021\packages`,
`l12\lods-20261021\packages`), with `-Assets remade` on spa1scn1, spa2scn1
and spa3scn1. The same packages without sidecars:
`l11\uv-2026-10-22b\packages`. (`uv-2026-10-22a` and `lods-2026-10-22a` are
an earlier run whose deck kept the short clearings round its buildings and crags;
`lods-2026-10-22b` holds a deck sidecar the client refuses: both superseded.)

### The blocks, and what stands on what

| Block | Archive -> remade triangles | What it is | Placed in |
| --- | ---: | --- | --- |
| `T_1IBTRE` | 37 -> 392,397 | the slab whose top is **the deck** (107.76 m up in spa3scn1, 1,997.76 m in spa1/spa2), its underside 13 m under spa3's floor plane | spa1, spa2, spa3 |
| `T_1IBTRA`-`D` | 108-117 -> 3,414-13,824 | ice crags standing on the deck | spa1, spa2, spa3 |
| `T_1YFBSC` | 4 -> 600 | a flat plate 1 cm over the deck, the station's buildings on it | spa1, spa2, spa3 |
| `T_1IBNON` | 168 -> 25,490 | spa3's cave walls and roof, 163 of 168 faces facing down into the cave, from 1.37 m to 99.6 m (8 m under the deck) | spa3 only |
| `T_1ICEFL` | 32 -> 630 | spa3's cave floor (flat at 1.37 m) and its ramps to the spawn's ledge | spa3 only |

The blocks stack: spa3's cave lies inside the slab, under the deck and two
crags, and the plate stands over the cave's roof and floor in plan. Each
block has its own model frame; all three scenes place them alike (the
offsets taking each crag's and the plate's frame to the deck's, read from
one marker's model point in each, are the same in every scene). spa3's
relief has no amplitude, and nothing draws a floor there.

### The survey's artefacts, found and fixed (step 1)

Each measured on L9b's survey packages (`survey-spa3-2026-10-18/detail`,
L8's recipe as it stood), on a trial with L9b's recipe and L10's band
(`trial-a`), and on L11's packages:

- **The round rims at the markers' clearings.** spa3's markers and spawns
  stand in the cave, 106 m under the deck, but lie under it in plan, so the
  deck's carve kept a 25 m clearing round each with a 25 m falloff: flat
  plateaus with rims on the carved deck, the survey's round rims. Each
  sheet now keeps clear of the markers of its own scenes only
  (`marker_scenes`: the deck and crags spa1's and spa2's, the cave floor
  spa3's, the walls and roof none), and the deck's clearings (spa1's and
  spa2's markers, where the station's actors stand), and its clearings
  round the station's buildings and the crags' feet, fall off over 120 m
  (`structure_clear.refine` keeps the 4 m mesh to the first 30 m): the
  first run, with L9a's 20 m round the buildings, showed rings of slope
  material round each.
  The steepest ring-to-ring rise of the deck round a marker over the deck
  (`rims.py`): 3.1 to 14.8 degrees on the trial, 0.7 to 2.3 degrees now;
  spa3's cave markers clear nothing on the deck.
- **The thin dark slivers past the deck's edge.** The crags' feet are
  pinned on the deck, but the deck under and round them was carved, so
  every crag stood on stilts over a hollow (`foot_gap.py`: 1,601 of the
  survey's 1,643 crag-foot samples more than 2 cm over the carved deck, up
  to 7.28 m), the dark gaps along the crags' feet in the survey's renders.
  The deck now keeps clear under the crags as under a structure
  (`keep_under`, taken in space so the slab's underside under the crags is
  neither held nor refined): 0 of 1,643, every foot on the deck. And the
  cave's roof came up through the carved deck (`roof_gap.py`: 9 of the
  survey's roof vertices at or over the deck's top, up to 1.59 m); the two
  carves now bound each other's room (`room_with`): the deck's top lies at
  least 4.44 m over the remade roof. (L9b's note had the walls' carve
  reaching 16 m past its plan footprint; that is the walls carved back into
  the slab's solid rock, out of sight, 1.07 m now.)
- **world-sheet-check on a mission with no relief.** It refused every
  placement as vacuous (the control can find no gap where there is no
  relief); such a placement is now judged by its floor border against the
  plane, its border kept, its lowest point, its markers and structures, and
  a sheet lifted wholly off the plane with no edge at its lift (the slab in
  spa1 and spa2, its lowest point one corner) meets nothing.
- **The floor level of spa3's slab.** spa3 places the slab 95.11 m under
  its model's zero, so the floor-line rule held nothing and the line where
  the floor plane crosses the slab's underside moved 29 m. `floor_levels`
  [95.11] with `floor_line_touch` (the triangles reaching into the band
  held, and nothing under the level carved up across it) keep it; across
  the underside's shallow grade a hundredth of a unit of f32 rounding moved
  the line itself 1.2 cm, so the check keeps a floor line where it lies on
  the original's surface: 0.0000 m.

### Built (step 2)

`tools/remake/world_detail/spa3.json`: gra1.json's defaults (L8's depth,
L9a's `structure_clear`, L10's 45-50 degree band) and L11's per-sheet
fields (`world_sheet_detail.py`'s header). The cave floor keeps its flat
plane (`floor_levels` at its lift, 1.37 m), so only its ramps are carved;
the walls' foot, the crags' feet and the plate keep their levels; the plate
is refined, not carved. The markers, spawns and structures were read
against L9b's survey packages, which leave the plate the original's, so the
deck keeps clear under the plate as under a structure. The edited tool
writes L10's flown gra1 and mou1 detail packages byte for byte
(`model.glb`; `remake.json` but its provenance). Two detail runs wrote the
same `model.glb` and `remake.json` for all 8.

| Sheet | Carve, largest / mean (m) | Walkable after, at most | 40-45° after, at most |
| --- | --- | --- | --- |
| `T_1IBTRE` (deck) | 17.77 / 0.62 | 39.49 | 44.46 |
| `T_1IBTRA`-`D` (crags) | 13.2-22.1 / 1.22-3.41 | 39.60 (TRB's original's own) | 45.00 (TRA's original's own) |
| `T_1IBNON` (walls, roof) | 10.45 / 1.48 | 37.96 | - |
| `T_1ICEFL` (floor's ramps) | 5.55 / 0.69 | 37.99 | - |
| `T_1YFBSC` (plate) | 0 / 0 | - | - |

**world-sheet-check** (`check-final-b`): spa3scn1 8 of 8, spa1scn1 6 of 6,
spa2scn1 6 of 6 placements meet the floor's plane within 0.01 m; border
moved and lost 0.0000 m everywhere; every marker and spawn over the deck in
spa1 and spa2 dropped 0.000 m; every structure on the deck and on the plate
(spa1 12 and 6 rows, spa2 18 and 6) on ground moved 0.000 m. With the plate
left the original's (`check-final-b-noplate`), the deck under it: 0.000 m in
all three scenes. spa3's cave markers read a drop on the deck and on crag D
over them (6.78 m, 1.57 m): they stand on the cave floor, 106 m below.
**Sidecars** (`build_sheet_lods.py`, 23.2-24.4 GiB of commit headroom):
444,198 -> 257,068 -> 175,760 triangles (the deck 392,396 -> 215,816 ->
139,616: the deck holds one triangle with no area, three corners in a
line, which the client drops, so the builder and its audit now take the
client's `has_area` rule too, and the other seven sidecars come out byte
for byte as before); `check_lods` 8 packages, 0 failures on the build and the share;
the seams test finds 411 cells, 797 pairs and 0 open, stray or moving edges (W5b's
control 98,566 open); collision as the source's for all 8. The clay review
(`review-2026-10-22b`): the anchor 0 px, checks pass on all 8.

### W15's rules over the remade cave (step 3)

W15's RULE 55 stands an actor only on a face whose winding faces up and
meets a wall only from the side it faces. L8's carve unheld turns 6,151 of
the walls' triangles (60,000 m²) to face up: ground inside the rock.
`keep_facing` holds every remade face of the walls and roof on its original
face's side of the horizontal (25 rounds, 7,885 corners held back), and
the walls' carve leaves out the ledges and rock blocks, whose steps the
rule would hold back into teeth. The upward faces within 10 m over the
floor are the pieces of the original's own two (at 7.44 m). The cave's
floor keeps its flat plane, wound up as before.

W15's walks and jumps over the remade cave (the client's ignored
`l11_spa3s_remade_cave_holds_a_mech_walked_and_jumped_into_its_walls`, as a
flight collides with the packages, Enhanced rules, the relief on): under
RULE 55, **0 of 368 walks and 0 of 368 jump runs escaped** (out of the
cave, under the floor plane, or over 100 m), the highest point 74.2 m (the
deck 107.76 m), no Mech set on a wall face over 3 m up. The control, the
archive's cave in the same harness under the rules before RULE 55: 8 of 400
walks escaped. (The remade cave holds under the rules before too, 0 of 368:
its walls now lie carved back from where the old support met them.) Two of
the archive's 25 starts fall away over the remade floor: the support reads
137.0 there to f32 rounding, not exactly. W15's archive tests themselves:
walks 15 -> 0, jumps 37 -> 0 escaped, unchanged.

### In the client and for a fight (step 4)

See L11's report for the frames, counts and sequences (renders-1 on the
share: fixed cameras before | after | flat albedo on the three scenes, the
self-tests, Classic, sig2, a walk across the cave floor to its west wall).
The fights (`l8_valley_tests`, Enhanced, relief 20, recipe 4): spa3scn1
15,214 sight-line pairs, 8,383 -> 8,206 clear; the AI's updates against the
world 37 -> 147 (the cave's carved walls), the AI walking 590/695/461 m ->
664/987/697 m; spa1scn1 6,103 pairs, 3,662 -> 3,654; spa2scn1 6,091 pairs,
3,412 -> 3,390; world collisions 0 -> 0 on both station decks.

### Reproduce

`imports/remake/world/l11/` on the share: `uv-2026-10-22b` and
`lods-2026-10-22c` (the flights' packages), `scratch` (the scripts and
logs: `prep.sh` export and markers, `pipeline.sh` detail twice, UV and
publish, `checks.sh`, `renders.sh`, `tests.sh`, `archive_tests.sh`,
`regress.sh`, the measurement scripts in `py/`), `detail-2026-10-22b`,
`review-2026-10-22b`, `check-final-b`, `check-final-b-noplate`, `markers-a`,
`renders-3` (the final frames; `renders-1` the first run's, `renders-2` the probes).

### L11b: the seams inside a border (wave 5, stage 13)

The owner's Q11 of stage 10 ("one region not far from where the player
spawns with a narrow unfilled face that looks through the surface ... an
improperly closed seam between two geometry sections"). Found by a
world-space audit of every open edge of every spa block, placed as each
scene places it, against every other block (exact point-to-triangle
distance, every 0.25 m; an edge is closed where it lies within 2 cm of a
neighbour): the archive's blocks are closed everywhere they meet (widest
gap 1.4 cm, the cave floor's ramp sides lying 0.9 cm off the walls); L11's
packages left 24 edges open, 184 m, all in spa3's cave, on the ramps down
from the spawn's ledge 54 to 124 m from the start: the walls' foot across
the floor's ramp (8 edges, 112 m, up to 1.52 m) and the ramp's side against
the walls' face (16 edges, 72 m, up to 1.57 m). Neither lies on its
neighbour's border: each rests on the other's surface inside it, which L8's
carve moved while the resting border stayed pinned on its own sheet. In
the client the slits read from the start as light lines across the ramp
(the walls' lit faces seen through them); Classic, drawing the archive's
cave, shows none.

The ground style's `keep_seams` (a per-sheet field, absent from every other
recipe): a neighbour's open edge lying within 2 cm of the sheet's original
surface and off its own border is a seam; every refined triangle within
half a sample of it keeps the original's surface, and the carve comes in
over `border_falloff` from it, as from the border. spa3.json's walls and
floor name each other (offsets as spa3scn1 places them): 72 m of seam held
on the walls (72 vertices), 340 m on the floor (112 vertices; the walls'
foot rests on the floor's interior along its flat part too, where the floor
level already held it). After: 0 edges open on spa1-spa3 where the archive
is closed, widest cave seam 1.4 cm as the archive's; the floor's ramps carve
up to 3.57 m (5.55 before), the walls as before (10.45 m). From the start
one thin light line stays where the walls' foot crosses the ramp: rays cast
from the start's eye just over the foot meet the walls' own lit face, 52 to
72 m off, where over the archive's ramp they meet its crest 28 to 36 m off
(the remade crest is carved a little lower, so the foot comes into view);
nothing behind the walls shows through. Every other
package (the deck, the crags, the plate) is byte for byte L11's, sidecars
included; gra1 and mou1 rebuild byte for byte as flown.

The level-of-detail sidecars pin the held corners too (remake.json's
`stats.seam_held_positions`, read by `world_sheet_lod.py`): unpinned, the
two cave packages' levels collapsed 29 of the floor's 185 and 18 of the
walls' 126 held corners. No static level reopened a seam (the audit with
each neighbour drawn at level 0, 1 and 2: widest 1.4 cm, before and after
the pins, since those collapses stayed in one plane), but the client
morphs between levels, and the pins keep every corner under a seam where it
is at every level and in every morph.

Packages: `imports/remake/world/l11/lods-2026-10-25b/packages` (with
sidecars; `uv-2026-10-25b` without), L11's `lods-2026-10-22c` kept;
`lods-2026-10-25` is the same models with the unpinned sidecars
(superseded). The scripts, audits and renders:
`imports/remake/world/l11b/run-2026-10-25` (L11b's report).

## terrain-1: the out maps' craters and mountains (round twenty-four)

The owner, 2026-11-14: "redo the 3D geometry of any scenes that feature
bespoke 3D geometry originally (mountains, craters, etc) on maps such as
out1scn1, out2scn1, etc that have not yet had these assets improved." Lane
terrain-1 took the out maps, at L9a's depth: L8's recipe, L9a's and L9b's
rules, the same commands. Built and checked on 2026-11-14 against the
reference archive. ADR 0049, section *terrain-1*. **Unflown.**

### The census

out1scn1 to out4scn1 each place the same 381 terrain-sheet pieces (9,547
archive triangles) on a grass floor (`OUT1GROU`): 51 blocks of two kinds
(W1's census, each block exported and measured as placed).

| Blocks | What they are | Archive triangles | As placed | Placed in |
| --- | --- | ---: | --- | --- |
| `T_ACRTRA`-`Q` with `T_ACRTZA`-`Q` | **craters**, each a pair: a rim (`TR`, an octagonal ring rising from the floor to the crest) and its bowl (`TZ`, from the crest down to the floor: a ring with a floor-level hole, or a cone down to one corner on the floor) | 8 to 32 each | 9 to 398 m across, 0.4 to 17.2 m high; slopes mostly under 20 degrees, the bowls' inner walls to 89 | out1-out4 only, 3 to 20 pairs of each kind per map (182 pairs a map) |
| `TLAMTNBA` to `TLAMTNMB` (17) | **mountains**, rock (`OUT1CLIF` in the out maps) | 63 to 158 each | 182 to 461 m across, 51 to 126 m high, 0.4 to 5.4 ha each past 45 degrees | about once each in every out map, and in **dom1scn1, rog1scn1** (`BA`-`ED`, `MA`, `MB`) and **med1scn1, myb1scn1** (`HA`-`HD`, `JA`-`JC`, `KA`; `J*` and `KA` in dom1scn1 too); the random areas black1 to black7 place `BA`, `CA`, `DA`, `HA`-`HD`, `KA`, `MA`, `MB` |

The mountains are shared with terrain-2's first batch; one lane builds a
block, so terrain-1 built all 17, its carve clear of the markers, spawns
and structures of all eight placing scenes, and checked all eight
(`notes\terrain-2-from-terrain-1.md`). Six placements of three scenes are
lifted or sunk: rog1scn1, med1scn1 and myb1scn1 place the mountains 0.28 m
higher than authored (L9b's lift rule); out1scn1 and dom1scn1 place
`TLAMTNBA` 0.19 m and `TLAMTNCA` 0.27 m lower.

**Structures over the sheets** (`world-sheet-check --markers`): the
building `S_1MBLGA` on `TLAMTNMA` and `TLAMTNMB` in out1 to out3 (six
rows), and the dropship wreck (`V_BDROPC`, `VA1DROPC`,
`V_AFLAMC`) on a `T_ACRTRM` rim in out3. 16 markers and spawns stand over
the sheets (out1 4, out3 8, myb1 4).

### What this lane added

- **The small craters stay the original's.** A trial of all 51 blocks
  (no markers) carved the eight small pairs, `B`, `C`, `F`, `G`, `K`, `L`,
  `O` and `Q` (26 to 73 m across, under 4 m high), by at most 0.4 m: every
  point of them lies within the recipe's 30 m border falloff, so a remake
  would be the original refined. They are 242 of each map's 381 pieces.
  The other nine pairs (`A`, `D`, `E`, `H`, `I`, `J`, `M`, `N`, `P`) and
  the 17 mountains are remade: **35 blocks**.
- **Per-sheet floor levels** (L9a's `floor_levels`, as a sheet's own field):
  six sheets are authored over the floor (`T_ACRTRA` 0.54 m, `T_ACRTRE`
  and `T_ACRTZA` 1 cm, `TLAMTNJA` and `JC` 10 cm, `JB` 8 cm). Without a
  level the carve took points inside them down to 1 cm over the floor,
  into the floor band of their own lifted foot, and the check read new
  floor border 7 to 27 m inside them (`border moved`); with their foot as
  a level nothing above it is carved below it. `TLAMTNBA` and `TLAMTNCA`
  take the line out1scn1's and dom1scn1's floor crosses them (0.19 and
  0.27 m up the model), as gra2's `TL1GRAVB` takes its 10 m.
- **world-sheet-check: a sheet that meets the floor at points only.** Six
  of the bowls come down to a single corner on the floor (`T_ACRTZA`, `H`,
  `M` and the small `B`, `C`, `F`; `M` is a cone), with no floor edge, so the check had no
  floor border to measure and refused them ("the control found no gap",
  then "SEAM"). Where an original has no floor edge and no line where the
  floor crosses it, and the relief needs a floor border, each of its
  corners on the floor is now a floor border of no length: sampled, kept
  and measured against the relief like any other (a unit test, with a
  raised and a moved point caught). The flown packages of tra1, gra2,
  sur1, mou1, rec1, iva1, gra1 and spa1 check row for row as before
  (`regress-2`; a first version that ignored the line where the floor
  crosses a sheet added a point to gra2's sunk `TL1GRAVB`, two samples
  more and the same verdict, and was corrected).

### The packages

Run `2026-11-14a` (`out1.json`, seed `out1 craters and hills`): the detail
pass twice, every `model.glb` and `remake.json` the same, then the UV pass
(`uv-2026-11-14a`, 35 packages, 9.5 MB, each `remake.json` role
`terrain-sheet`; SHA-256 in `uv-2026-11-14a-sha.txt`). Then the
level-of-detail sidecars (ADR 0077, `build_sheet_lods.py`, 2026-11-14
23:40-23:47, once the machine had the 12 GiB of commit it needs): every
`model.glb` the UV pass's byte for byte, beside it `sheet-lod.json` and
`sheet-lod.bin`, the borders equal at every level, the audit passed;
139,897 triangles at the full level, 105,153 at the coarser. **The
flights' folder is
`<imports-share>\remake\world\terrain-1\lods-2026-11-14b\packages`**
(35 packages, 15 MB; SHA-256 of its 140 files in `lods-2026-11-14b-sha.txt`,
the share's copy checked against it).

| Blocks | Triangles, archive -> remade | Carve, largest / mean | Crest drop, largest | Walkable (< 40 degrees) after, at most | 40-45 after, at most | Wall area past 45, m² |
| --- | --- | --- | --- | --- | --- | --- |
| 9 rims `T_ACRTR*` | 288 -> 13,539 (240 to 4,223 each) | 6.1 / 0.15-1.98 m | 5.5 m | 39.51 | none | none |
| 9 bowls `T_ACRTZ*` | 122 -> 3,611 (51 to 888 each) | 3.7 / 0.13-1.24 m | 3.5 m | 39.47 | 44.62 | 5,957 -> 5,798 |
| 17 mountains `TLAMTN*` | 1,803 -> 122,747 (3,244 to 13,260 each) | 27.5 / 0.16-4.57 m | 8.0 m | 39.94 (`TLAMTNCA`'s original's own; six others their own) | 44.88 | 332,748 -> 274,568 |

`T_ACRTRM` carves least (mean 0.15 m): the dropship wreck stands on one of
its 20 placements, and the clearing round a structure is cut in the
block's own frame, so it holds every placement of the rim. Per map the
remade placements draw 4,537 archive triangles as 210,979 (out1 to out4,
139 placements each; the other 242 pieces keep their 5,010); dom1 99,123,
rog1 63,790, med1 and myb1 58,957.

**`world-sheet-check`**, every placement in every placing scene
(`check-2026-11-14a`, this branch's check): **455 of 455 placements meet
the relief within 0.01 m**, border moved and lost 0.0000 m, nothing under
its original's lowest point:

| Scene | Placements meeting | Control, least gap (m) | Border moved / lost, at most (m) | Markers and spawns over a sheet, largest drop | Structure rows, largest ground change (m) |
| --- | --- | --- | --- | --- | --- |
| out1scn1 | 139/139 | 0.96 | 0.0000 / 0.0000 | 4, 0.000 m | 2, 0.0000 |
| out2scn1 | 139/139 | 1.40 | 0.0000 / 0.0000 | 0 | 2, 0.0000 |
| out3scn1 | 139/139 | 0.23 | 0.0000 / 0.0000 | 8, 0.000 m | 5, 0.0000 |
| out4scn1 | 139/139 | 0.04 | 0.0000 / 0.0000 | 0 | 0 |
| dom1scn1 | 13/13 | 45.91 | 0.0000 / 0.0000 | 0 | 0 |
| rog1scn1 | 9/9 | 13.49 | 0.0000 / 0.0000 | 0 | 0 |
| med1scn1 | 8/8 | 33.02 | 0.0000 / 0.0000 | 0 | 0 |
| myb1scn1 | 8/8 | 0.39 | 0.0000 / 0.0000 | 4, 0.000 m | 0 |

The control is smallest inside the craters, where the bowls meet the floor
(out4's 0.04 m at a `T_ACRTZJ` bowl's 184 m floor edge, out3's 0.23 m at
a `T_ACRTZH` bowl's single point), and past the tolerance at every
placement. **Not checked: the random areas** black1 to black7, which place
ten of the mountains: the check
takes a mission scene, and a random contract draws the archive's world
unless the world assets lever is forced on.

### How to fly them

No client change: checklist 22's build draws them with the world assets
lever on and the folder first in the roots, the relief as flown:

```powershell
$roots = '<imports-share>\remake\world\terrain-1\lods-2026-11-14b\packages;' +
         '<imports-share>\remake\world\l12\lods-sig2-20261021\packages;' +
         '<imports-share>\remake\world\l12\lods-20261021\packages;' +
         '<imports-share>\remake\world\l11\lods-2026-10-25b\packages'
& '<worktrees>\Fly-Fleet.ps1' -Scene out1scn1 -Levers @{ MERCS_WORLD_ASSETS = 'remade'; MERCS_WORLD_ASSETS_DIR = $roots }
```

(`-Scene out2scn1`, `out3scn1`, `out4scn1` the same; dom1, rog1, med1 and
myb1 too, for the mountains.) Without `-Levers`, the archive's craters and
mountains as today: the control. The out maps are not in `REMADE_SCENES`.
`MERCS_RELIEF_UNDER_SHEETS = 'drawn'` added to the levers draws the same
picture for less of the CPU (*The GTX 960* below).

### In the client

Frames (`imports/remake/world/terrain-1/renders-1`, checklist 22's build,
the owner's flight environment from the launcher's dry run per scene, the
relief as flown, scratch caches; compared in RGB; the before is the remade
world with the flown roots alone, the after has the flights' folder
first). The out maps and the four mountain scenes are under T8's census
line, so their cameras follow its rule (`scripts/cameras.py`): `geo` 10 m
over the floor near a navigation marker, looking at the remade mountain
nearest 800 m from one, moved off the marker's own structure 150 to 500 m
along that line onto open ground (30 m up on rog1 and med1, where at 10 m
the eye stood under the relief or a relief hill hid the mountain), and
`geo-high` 60 m up; on the out maps `crater` and `crater-high` (20 m and
120 m up, 250 m outside the rim of `T_ACRTRD`, 398 m across); then the
probe's own views. The chase camera is the self-test's `Chase` frame.

| Scene | Fixed cameras: frames that change, pixels | Self-test: frames that change, pixels |
| --- | --- | --- |
| out1scn1 | 22 of 24, 8.10 M | 18 of 24, 0.17 M |
| out2scn1 | 22 of 24, 8.00 M | 5 of 24, 0.11 M |
| out3scn1 | 22 of 24, 5.37 M (a night map) | 6 of 24, 0.06 M |
| out4scn1 | 22 of 24, 4.31 M | 18 of 24, 2.69 M |
| dom1scn1 | 15 of 22, 8.27 M | 17 of 24, 0.55 M |
| rog1scn1 | 14 of 22, 2.18 M | 5 of 24, 0.04 M |
| med1scn1 | 10 of 22, 0.94 M | 4 of 24, 0.04 M |
| myb1scn1 | 3 of 22, 0.24 M | 5 of 24, 0.01 M |

The frames that do not change are the probe's two Mech's-eye views along
the heading at the spawn on every scene, and on med1 and myb1 the
overview and the material wall: no remade piece is in their sight. The
sheets for him (`renders-1/sheets/<scene>.png`, before | after, every row
labelled with its pixels; `checks.json`) have no blank frame and no
missing one. `sr-out1scn1-after-albedo` is the flat albedo pass.

- **Controls**: out1scn1 as he flies it today (the world assets lever off)
  against the before: 0 px over 24 frames. **Classic** on out1scn1 against
  Classic with the lever forced on and only terrain-1's folder in the
  roots: 0 px over 24 frames (W10's refusal). **A scene that places none**:
  sig2scn1 with the folder added against without: 0 px over 24 frames.
- Every run logs no error and no panic; every run with the folder logs
  `sheet collision: 139 placements: 4537 original triangles out ...
  210979 remade in` on the out maps (99,123 on dom1, 63,790 on rog1, 58,957
  on med1 and myb1), the remade sheets collide as drawn.
- **Sheet probes** (out1scn1, dom1scn1): `sheet-stand`'s support check
  passes (the drawn surface at every 16 m point, 12,283 and 3,542 points,
  0.03 and 0.06 cm; a Mech dropped where the carve took 42.3 m lands and
  stands on the drawn surface); `sheet-climb`'s walks pass (no climb of the
  12 greatest stops short, walked up 60.0 m and 45.5 m, never leaving the
  ground). Both probes fail one check: "139 remade sheets drawn, 123 of
  them in place of the original's collision" (dom1: 13, 12), which
  compares each sheet's original collision target with the scenery's by
  its polygon list. Every block's log line says it collides remade at all
  its placements (61 rims, 61 bowls, 17 mountains); on out1 the 16 are as
  many as `T_ACRTZA`'s and `T_ACRTZM`'s placements, the bowls that meet
  the floor at a point. Not investigated further.

### The clay review

`world_ground_review.py` over the detail run, every one of the 35 sheets
from three sides, whole and close, the original beside the remake in one
clay (`review-2026-11-14c`: `<poly>-sheet.png` each, `contact.png`; the
craters rendered in the first run, `review-2026-11-14a-partial`, the 17
mountains and `T_ACRTZP` in the second, after the reboot cut the first):
every anchor the same to the pixel, every remade view differs from its
original. The mountains keep their outline, crest lines and the original's
large facets; the carve cuts gullies and hollows down the faces and
softens the folds between them. The craters keep their octagonal outline
and crest (the owner's question on rounder craters is open).

### The GTX 960

The R2 (`census960.ps1` with two cases added: `out1`, the start under the
default held walk, and `out1-hill`, stood at the navigation marker 800 m
from `TLAMTNJB` turning slowly; cockpit, 1920x1080, 20 s, the variants
A B C then C B A in one invocation; checklist 22's client as
`t1-c6898e83.exe`; `r2\20261115-000205-t1-lods`), means of two:

| Case | Variant | GPU busy (ms) | CPU frame (ms) | Whole frame, median (ms) |
| --- | --- | ---: | ---: | ---: |
| out1 | the archive's craters and mountains | 9.43 | 13.18 | 16.30 |
| out1 | terrain-1's packages (the flights' folder) | 10.36 | 15.85 | 20.85 |
| out1 | the same, `MERCS_RELIEF_UNDER_SHEETS=drawn` | 10.43 | 13.30 | 18.40 |
| out1-hill | the archive's | 13.34 | 16.37 | 21.65 |
| out1-hill | terrain-1's packages | 13.63 | 19.88 | 25.65 |
| out1-hill | the same, `drawn` | 13.64 | 17.43 | 23.15 |

The GPU's share is small, all of it in the `world: fans` row: 0.48 -> 1.05
ms at the start, 2.52 -> 2.91 on the hill; without the sidecars (`t1-uv`, `t1-drawn`)
busy was 10.53 and 13.76 ms. **The CPU's is the larger**: the frame split
names `lit: relief ground` at 2.7 ms a frame only with the sheets: L12e's
per-view cull of the relief tiles under a sheet (`relief_under_sheets.rs`),
whose table of open borders grows with the 139 placements (each crater's
rim and bowl are separate sheets, so their shared crest is an open
border). On out1 it leaves out nothing the 960's GPU notices: with the
lever at `drawn` the GPU is unchanged and the CPU gives back 2.5 ms. No
client change here; the question is the owner's (`notes\questions.md`, terrain-1b Q2).

### Reproduce

`imports/remake/world/terrain-1/`: `export-2026-11-14` (the 51 blocks as
out1scn1 binds them), `markers-2026-11-14` (the eight scenes' markers,
spawns and structures, from the trial packages of the final 35),
`detail-2026-11-14a` (packages, `blend/`, `summary.json`),
`uv-2026-11-14a`, **`lods-2026-11-14b` (the flights' packages)**,
`check-2026-11-14a`, `review-2026-11-14c`, `renders-1` (with
`renders-1.log`, `redo-srb.log`, `redo2.log`), `cameras` (each scene's
views and what they look at), `r2` (the GTX 960's runs and the census
script with the out1 cases), `scripts` (`export.sh`, `detail.sh`,
`markers.sh`, `pipeline.sh`, the regression of the check `regress.sh`,
`review_c.sh`, `cameras.py`, the client's `renders_d.sh` and
`renders_driver2.sh`, `pairs.py`, `sheet.py`, `r2-run.sh`).

## The rest: the census (terrain-2)

Round twenty-four's lane terrain-2 (2026-11-14), for the owner's ask of that
evening: "redo the 3D geometry of any scenes that feature bespoke 3D
geometry originally (mountains, craters, etc) on maps such as out1scn1,
out2scn1, etc that have not yet had these assets improved." Every scene and
random area outside `REMADE_SCENES` that places a terrain sheet, grouped by
the blocks they share, with what each block is, what stands on it and the
order of the batches. ADR 0049, section *terrain-2*.

**How it was counted.** W1's census (`census.json`: 260 terrain-sheet
blocks, each with its scenes, random areas, extents and images) against the
packages the flights draw (`Fly-Fleet.ps1`'s roots: L12's
`lods-sig2-20261021` and `lods-20261021`, L11's `lods-2026-10-25b`; 67 sheet
blocks remade). A sheet whose placed height is under 5 cm lies on the floor
(roads, lines, city blocks: 11 blocks) and stays the original's, as
`TL1LUTRC` did. Two places are in one group when they share an unremade
block that is not flat; 65 places outside the remade scenes fall into 30
groups.

**What stands on each sheet** comes from `world-sheet-check --markers` run
on every one of those scenes with *identity packages*: each block exported
(`world-export --scene <scene>`) and its glb marked as a remade package
with nothing else changed (its far alternatives hidden from the check, as a
package leaves them the original's). The check then lists every marker,
spawn and structure over the original sheet, and it doubles as a control:
the original must meet the check wherever the check can judge it. It does at
every placement but those the table names (a sheet with no edge on the
floor, which the check refuses as vacuous, or buz1's mended caldera). The
random areas cannot be checked this way: `world-sheet-check` takes a
mission scene and refuses `random:<area>`, and the remake launches no random
contract without its source data (`mercs-campaign`'s
`random_contracts_without_source_data_are_named_and_not_launchable`). A
block they share with a scene is checked in that scene.

Files: `imports/remake/world/terrain-2/census-2026-11-14/`
(`rest-blocks.csv`, `rest-scenes.csv`, `rest-groups.txt`, and `stands-1/`
with each scene's check log, markers file and `stands-on.csv`); the scripts
beside them.

### The groups

Blocks are distinct `POLY`s with their archive triangles (the remake's unit
of work); a block placed many times is carved once.

| Group | Scenes | Unremade relief blocks | What they are | What stands on them | Check notes |
| --- | --- | --- | --- | --- | --- |
| **sig3, sig4** | sig3scn1, sig4scn1 | none | sig2's canyon `TL1SIGCA`-`CH` and the hill `TL1WHAMO`, all remade (L12's `lods-sig2-20261021`); sig4 adds the flat road `TL1SIGRD` | (sig2's packages) | only the checks and a flight |
| **bet, airport** | bet1scn1 to bet5scn1; random `airport` | none | city blocks `TL1CBLOK` (18 triangles, flat); the airport's road strips | | nothing to remake |
| **out** (terrain-1) | out1scn1 to out4scn1 | 34 craters `T_ACRTRA`-`Q`, `T_ACRTZA`-`Q` (out maps only) and 17 mountains `TLAMTN*` shared with the next group; 2,547 triangles | craters 8 to 398 m across, 0.8 to 17 m deep (OUT1GROU); mountains 182 to 461 m across, 51 to 126 m high | dropship wrecks on `T_ACRTRG` and `T_ACRTRM`; 7 markers on the craters | 69 crater placements (`T_ACRTZA`, `B`, `C`, `F`, `H`, `M`) and `TLAMTNKA` have no edge on the floor |
| **dom1, med1, myb1, rog1** | dom1scn1, med1scn1, myb1scn1, rog1scn1; random `black1`-`7` | 17 of their own (`TLAMTNAA`-`AD`, `FA`, `GA`-`GD`, `IA`-`ID`, `LA`-`LC`, `T_1SPIRA`; 1,987 triangles) and terrain-1's 17 | mountains 165 to 942 m across, 26 to 123 m high (DOM1GRO3, MED1GRO3, MYB1GRO2, ROG1GRO3); rog1's spire, 112 m; rog1's five ledges `T_1LDGA`-`E` (6 triangles, 10 m across, 35 to 76 m up) | an ATV and a mobile HQ (`V_BAPRTA`, `V_BMBHQA`, with forms) and 7 markers on `TLAMTNAB`; med1's flat road `TL1IVARD` runs under `TLAMTNAA`, `AD`, `GD`, `LA`, `LC` (0.1 to 96 m under their surface); `S_1MBLGA` on terrain-1's `TLAMTNMA`, `MB` | the ledges have no edge on the floor (15 of rog1's 34 placements): platforms, not ground, left the original's; terrain-1's `TLAMTNKA` has none either |
| **sig1** | sig1scn1; random `mesa1` | 9 mesas `TLBMESAM`-`S`, `TMBMESAT`, `U`; 806 triangles | mesas 0.5 to 1 km across, 296 to 502 m high (SIG1CLIF); `TLBMESAP` also in `mesa1` | 13 markers and spawns on `M`, `R`, `S`; no structure | 17 of 17 |
| **dou1, rec2, wou1** | dou1scn1, rec2scn1, wou1scn1 | 13 mountains `TLAMTNQA`-`WA`; 1,398 triangles | batch 1's and terrain-1's mountains authored again on grass (triangles and extents match: `Q*` as `I*`, `R*` as `A*` turned, `SA` as `FA`, `TA`-`VA` as `BA`-`DA`) | nothing | 13 of 13 in each |
| **iva2, iva4** | iva2scn1, iva4scn1 | 3 cliffs `TL1IVAIA`, `IC`, `MD`; 595 triangles | snow ridges to 147 m (IVA1CLIF), `MD` 1.8 by 1.2 km; roads `TL1IVARD`, `TL1TVAPD` flat | 2 markers on `MD` | 3 of 3 |
| **lut1, lut2, lut5** | lut1scn1, lut2scn1, lut5scn1 | 8 craters `TLALUTCA`-`CH`, `TL1CRNCH`, `S_1DBODY`; 652 triangles | shell craters 21 to 42 m across (to 2 m deep) and one 207 m (`CH`, 20 m); a 102 m scar 2 m deep; a wreck's body as a sheet (22 m long, plate and the Federated Commonwealth's crest) | lut's buildings `S_BLUTBA`-`BE` on `CA`, `CB`, `CD`; 9 markers on `CH` | `S_1DBODY` has no edge on the floor |
| **mcc1, mcc5** | mcc1scn1, mcc5scn1; random `dunes` | 3 dunes `T_ASDUNA`-`C`; 174 triangles | rock dunes 250 to 300 m, 26 to 45 m high (MCC1ROCK), placed 67 times | a fence `S_AFENCJ` on `C`; 6 markers | 30 of 30, 34 of 34 |
| **mcc2** | mcc2scn1 | `TL1MCCHA`, `TL1MCCIW`, `TL1MCCRA`, `RB`; 391 triangles | a 23 m hill; a 6 km wall of rock to 239 m; two rocks (7, 12 m) placed 7 times each | the base `S_ATFBS*` and the hangar `S_BMHGRC` on `TL1MCCHA`; 9 markers | 17 of 17 |
| **mcc3, mcc6** | mcc3scn1, mcc6scn1 | `TL1MCCHB`, `TL1MCRVA`, `RVB`; 149 triangles | a 47 m hill; a 3 km ravine's walls to 142 m | 5 markers on `TL1MCCHB` | 3 of 3 |
| **mcc4, mcc7** | mcc4scn1, mcc7scn1 | `TL1MCPAD`, `TL1MCRMP`; 164 triangles | an untextured pad 217 m across and its ramp, 62 m up | `S_1MCPAB` on the pad | a structure in sheet form: likely left the original's, as mou1's dish |
| **wol1, wol3, wol5** | wol1scn1, wol3scn1, wol5scn1 | 12 low hills `TL1WOLME`-`ML`, `TLAWOLMA`-`MD`; 176 triangles | mounds 7 m and 19 m high (WOL1GROU) | trees `S_BTREEA` and a dropship wreck `VA1DROPC` on `MA`, `MB`, `MD`; 34 markers | 12 of 12 (the fog lanes' maps) |
| **wol2, wol4** | wol2scn1, wol4scn1 | 12 low hills `TL1WOLMQ`-`MX`, `TLAWOLMM`-`MP`; 336 triangles | mounds 7 m and 31 m high | 3 markers | 12 of 12 |
| **dow2** | dow2scn1 | `T_1FRRWA`, `T_1JUNKA`; 80 triangles | a 500 m berm, 22 m high; a 0.5 m slab of junk | a dropship wreck `V_1DROPX` on the berm | the slab has no edge on the floor |
| **gra3, gra5** | gra3scn1, gra5scn1 | `TL1WREKA`, `B`; 205 triangles | a wrecked ship's hull, 1 km, 224 to 254 m high (RUBBLE, metal) | `S_1BLAMO` on `A`; 8 markers | 2 of 2; not ground: a survey first |
| **sol** | sol1scn1, sol2scn1, sol3scn1, sol5scn1, sol6scn1 | 21 blocks; 935 triangles | Solaris's arenas: walls and columns (`TL1ARENA`, `TL1COLMA`-`D`, `TL1SOLAA`, `AB`, `TL1SAREN`), sol3's skull (`TL1SKULL` and its eyes and nose), and four rock hills `TLAMTSKA`-`KD` (MCC1ROCK, 43 to 62 m) in sol5, sol6 | 13 markers | sol1 and sol2 have no floor class (the check needs `--class`), sol3 no relief; architecture, not ground, but for `TLAMTSK*` |
| **buz1** | buz1scn1 | `TL1CRCLA`-`E`; 667 triangles | a caldera's walls rising 1,859 m, each block 0.6 to 1.3 km | the town on `C` and `D`: the power plant `S_BNUCBE`, the Sting, the guard houses, the hangar `S_BAPBSE`, the road strips | 1 of 5: RULE 34's mended mesa (`mercs-app`'s `buz1_mesa`) changes what the mission draws from the authored faces; a survey first |
| **random only** | random `mesa2`-`9`, `aaterra`, `abterra` | `TLBMESAA`, `TMBMESAE`, `F`, `G`; `T_1ABTRA`, `B`; 530 triangles | mesas 171 to 444 m high; two plates (PLATEC5) | (not checkable) | no random contract launches |

**Batch 1's own blocks**: `TLAMTNAA`-`AD` (dom1, med1, myb1, rog1),
`TLAMTNFA`, `IA`-`ID` (med1, myb1), `TLAMTNGA`-`GD` (dom1, med1, myb1),
`TLAMTNLA`-`LC` (med1, myb1, rog1; random `black3`), `T_1SPIRA` (rog1).
**Terrain-1's 17** (`TLAMTNBA`, `CA`, `DA`, `EA`-`ED`, `HA`-`HD`,
`JA`-`JC`, `KA`, `MA`, `MB`) are placed in out1 to out4 and in dom1 (`BA`,
`CA`, `DA`, `E*`, `J*`, `KA`, `M*`), rog1 (`BA`, `CA`, `DA`, `E*`, `M*`),
med1 and myb1 (`H*`, `J*`, `KA`): terrain-1 builds them, carved clear of all
eight scenes' markers, spawns and structures (the two lanes' notes of 18:45
and 19:05), and batch 1 takes them into its checks and flights.

### The batches, cheapest first

Each about five maps' work, a block shared by two groups built once:

1. **sig3, sig4** (checks and a flight only), **sig1, dom1, med1, myb1,
   rog1** (17 blocks and sig1's 9 mesas, 2,793 archive triangles; terrain-2,
   this round), with terrain-1's mountains.
2. **dou1, rec2, wou1, iva2, iva4**: 16 blocks, 1,993 triangles; nothing
   stands on them; the 13 mountains repeat batch 1's shapes, so batch 1's
   recipe serves with a seed of their own.
3. **mcc1, mcc5, mcc2, mcc3, mcc6**: 10 blocks, 714 triangles; the base and
   hangar on mcc2's hill under L9a's structure rule; mcc4 and mcc7's pad
   surveyed (likely kept as a structure).
4. **wol1 to wol5, dow2**: 26 blocks, 592 triangles, low mounds under trees
   and wrecks; after the fog lanes' work on wol1 and wol2 lands.
5. **lut1, lut2, lut5, gra3, gra5**: the craters under lut's buildings and
   the body; gra's hull surveyed first (a wreck, not ground).
6. **Surveys before any build**: sol1 to sol6 (arena architecture; the
   rock hills `TLAMTSK*` are ground) and buz1 (the caldera RULE 34 mends).
   The random-only blocks wait for a random contract that launches.

### Batch 1: sig1, med1, dom1, myb1, rog1 (terrain-2)

Built on 2026-11-14 (lanes terrain-2 and terrain-2b, the second finishing
after the PC's 20:04 reboot) against the reference archive, at L9a's depth
with L9b's and L10's rules unchanged. **Unflown.** sig3 and sig4 turned out
not to be checks only (*What is left to him*, 1).

**The recipes**, one per map that owns the blocks, each mou1.json's fields
(L8's depth, L9a's `structure_clear`, L10's `walkable.smooth_limit` and
`smooth_excess`) but for the seed, the sheets and their floor levels:

- `world_detail/sig1.json`: the nine mesas `TLBMESAM`-`S`, `TMBMESAT`, `U`
  (`SIG1CLIF`, `SIG1GROU` on two tops), 17 placements in sig1scn1.
  `TMBMESAT` and `U` stand 1.63 m over the floor and meet it at their lift
  (L9b's rule); the rest stand on it.
- `world_detail/med1.json`: the 16 mountains no out map places
  (`TLAMTNAA`-`AD`, `FA`, `GA`-`GD`, `IA`-`ID`, `LA`-`LC`), placed in med1,
  myb1, dom1 and rog1 (each binding its own images: `MED1GRO3`, `MYB1GRO2`,
  `DOM1GRO3`, `ROG1GRO3`). `TLAMTNAA`-`AD` dip 0.6 m under the floor as
  authored in dom1 and stand 0.28 m higher in the other three, so the floor
  crosses them at a second level: `floor_levels` [-0.28], as sur1's.
  `TLAMTNGA`, `GB` and `IA` rest on a foot 0.15 m up their own model (a flat
  apron on `GA` and `GB`; on `IA` foot edges shared by two faces). The first
  run pinned only the model's zero and carved the foot 14 cm down: the check
  failed all three in med1, dom1 and myb1 (border moved 6.81 and 9.60 m,
  lost up to 33.09 m; `check-2026-11-14a-logs`). L10's
  `close_t_junctions` on them held `GA`'s border but not its apron, and
  `GB` and `IA` failed as before (`check-2026-11-14b-logs`). The rule that
  holds is L9a's: `floor_levels` [0.15] pins the foot as the floor and
  carves nothing below it.
- `world_detail/rog1.json`: the spire `T_1SPIRA` (`ROG1GRO3`, 88 by 69 m,
  112 m high), three placements, 0.28 m over the floor.

The 17 mountains the out maps share (`TLAMTNBA`, `CA`, `DA`, `E*`, `H*`,
`J*`, `KA`, `M*`) are terrain-1's (`world_detail/out1.json`, section
*terrain-1*), carved clear of all eight placing scenes, and are in every
check and render below. Left the original's: rog1's five ledges `T_1LDGA`-`E`
(platforms 35 to 76 m up the spire, no edge on the floor) and the flat
roads and lines (med1's `TL1IVARD`, sig1's `TL1STRPQ`-`S`, `TL1LINEB`, `C`).
Each sheet left the original's that stands over a remade one is a structure
to the carve (L9b's rule), so the ledges hold the spire and the road holds
five mountains (*What is left to him*, 2 and 3).

**The packages**: the detail pass twice per map (every `model.glb` and
`remake.json` the same), the UV pass at the 16 m repeat. med1's final run
(e, terrain-2b) rebuilt the packages from the recipe as committed; its
`model.glb` are byte for byte the earlier run c's, whose packages
(`uv-2026-11-14c`) are superseded. The UV pass's packages are
`uv-2026-11-14e` (26, 53 MB, each `remake.json` role `terrain-sheet`);
L12's `build_sheet_lods.py` then added each sheet's level-of-detail sidecar
(26 of 26 generated and audited, every `model.glb` unchanged). **The
flights' folder is
`<imports-share>\remake\world\terrain-2\lods-2026-11-14e\packages`**
(78 MB; SHA-256 in `lods-2026-11-14e-sha.txt` beside it, checked on the
share), flown with terrain-1's `lods-2026-11-14b`. 2,793 archive triangles
become 696,434.

| Sheet | Triangles, archive -> remade | Carve, largest / mean | Walkable (< 40°) after, at most | 40-45° after, at most | Wall area past 45°, m² | Held back |
| --- | --- | --- | --- | --- | --- | --- |
| TLBMESAM (sig1) | 183 -> 165,206 | 34.8 / 10.13 m | 39.69 (its own) | 44.50 | 929,881 -> 831,619 | 21 by markers |
| TLBMESAN | 77 -> 23,078 | 35.6 / 9.71 m | 38.91 | none | 488,147 -> 471,758 | |
| TLBMESAO | 75 -> 60,406 | 31.0 / 6.42 m | 39.68 (its own) | 44.02 | 240,447 -> 229,741 | 418 at the floor |
| TLBMESAP | 102 -> 17,540 | 32.5 / 8.43 m | 39.11 | 44.98 (its own) | 253,405 -> 247,858 | 30 at the floor, 53 by their room |
| TLBMESAQ | 75 -> 23,565 | 29.6 / 8.16 m | 39.40 | 44.49 | 217,555 -> 210,775 | 165 at the floor, 2 by their room |
| TLBMESAR | 75 -> 64,282 | 29.9 / 6.82 m | 39.80 (its own) | none | 241,446 -> 225,891 | 83 by markers, 331 at the floor |
| TLBMESAS | 75 -> 72,388 | 27.1 / 5.67 m | 39.49 | 44.63 (its own) | 293,851 -> 277,130 | 75 by markers, 543 at the floor |
| TMBMESAT | 75 -> 32,850 | 36.6 / 9.96 m | 37.46 | 44.78 (its own) | 499,643 -> 477,815 | |
| TMBMESAU | 69 -> 84,094 | 30.7 / 9.53 m | 39.37 | 44.48 | 491,701 -> 479,808 | |
| TLAMTNAA-AD (med1's four) | 473 -> 51,557 | 10.6-17.4 / 0.73-1.35 m | 39.96 (AC's own) | 44.80 (AA's own) | 114,114 -> 96,355 | 1,398 on floor lines; 4,345 by structures (the road, the ATV and HQ); 631 by markers |
| TLAMTNFA | 126 -> 14,232 | 11.3 / 1.57 m | 39.96 (its own) | 44.67 (its own) | 8,093 -> 7,201 | 362 at the floor |
| TLAMTNGA-GD | 444 -> 25,152 | 1.3-17.7 / 0.30-1.31 m | 39.96 (GB's own) | 44.97 (GD's own) | 46,672 -> 39,948 | 1,585 by the road on GD; 97 by markers; 310 at the floor |
| TLAMTNIA-ID | 480 -> 28,870 | 6.2-13.4 / 0.36-0.99 m | 39.98 (IA's own) | 44.93 (IC's own) | 43,564 -> 40,637 | 480 at the floor |
| TLAMTNLA-LC | 426 -> 27,354 | 10.9-14.9 / 0.47-0.97 m | 39.98 (LC's own) | 44.82 (LA's own) | 63,060 -> 53,126 | 1,000 on floor lines; 2,743 by the road |
| T_1SPIRA (rog1) | 38 -> 5,860 | 0.7 / 0.01 m | 37.99 | 44.71 (its own) | 7,166 -> 7,159 | 2,353 by the ledges |

The mesas carve deep (L9a's cliff faces, the crest held where the markers
stand on `TLBMESAM`, `R` and `S`); the mountains carve 1 m on the mean,
held by their floor lines and the road; the spire barely moves.

**`world-sheet-check`** (`check-2026-11-14e`, every placing scene, batch 1's
packages and terrain-1's together): **105 of 105 placements meet the
relief within 0.01 m** (sig1 17, rog1 19, med1 24, dom1 21, myb1 24), the
control finding at least 8.28 m at every one of batch 1's; border moved and
lost 0.0000 m; nothing under its original's lowest point. Batch 1's alone
(`check-2026-11-14e-alone`): rog1 10, med1 16, dom1 8, myb1 16, all meet.
**The 25 markers and spawns over a sheet stand where they stood (0.000 m)
on ground of the same slope** (sig1's 13 on `TLBMESAM`, `R`, `S`; dom1's 6
on `TLAMTNAB`; myb1's on `AB`, `GA` and terrain-1's `H*`); **the 22
structure rows over batch 1's sheets** (dom1's ATV `V_BAPRTA` and mobile HQ
`V_BMBHQA` with their forms on `TLAMTNAB`; med1's road `TL1IVARD` under
`AA`, `AD`, `GD`, `LA`, `LC`; rog1's 15 ledge placements on the spire)
**stand on ground moved 0.000 m**.

**The clay review** (`review-2026-11-14a-sig1`, `-a-rog1`,
`review-2026-11-14e-med1`): every sheet from three sides, original beside
remade; the review's checks pass on all 26.

**The GTX 960** (the R2, checklist 22's flight build, the self-test's start
under the default held walk, 20 s, each variant twice in A B C C B A;
`<test-pc>-2026-11-15`):

| Scene | GPU busy, original / UV packages / with sidecars | Whole frame median | CPU: the simulation's step | CPU: relief ground |
| --- | --- | --- | --- | --- |
| sig1scn1 | 12.09 / 16.94 / 15.85 ms | 20.6 / 27.0 / 26.5 ms | 1.25 / 2.58 / 2.78 ms | 0.21 / 1.00 / 1.06 ms |
| med1scn1 | 10.75 / 11.89 / 11.63 ms | 16.15 / 19.0 / 18.9 ms | 1.96 / 1.97 / 1.82 ms | 0.20 / 1.64 / 1.62 ms |

**sig1's mesas cost the 960 about 6 ms a frame** (48 to 38 frames a
second at the start): the world's fans 2.1 -> 4.2 ms and the shadows 0.6 ->
1.1 ms with the sidecars, which save 1.1 ms of the GPU (the mesas stand
within a kilometre of the start, so their finest level draws); the
simulation's step doubles (the variants differ only in the sheets, and under
the relief rule the step collides with 543,409 remade triangles in place of
the archive's 806; not split further); and L12e's cull of the relief under
the sheets costs 0.8 ms. med1's mountains cost 2.8 ms of the whole frame, most of it the
relief's cull (1.4 ms) on the CPU. Not measured: dom1, myb1 and rog1 (the
same mountains as med1, rog1 fewer).

### Batch 1 in the client

No client code changes. The logs name the sheets: `sheet collision: 17
placements: 1427 original triangles out ... 984083 remade in` on sig1scn1,
24 placements and 206,122 remade triangles on med1scn1 and myb1scn1, 21
and 175,832 on dom1scn1, 19 and 160,281 on rog1scn1 (batch 1's and
terrain-1's together). **M9's
variety reaches every one** (`sheet variety census`: sig1's two images on
all 984,083 triangles, med1's on all of its; no archive face or remade
structure wearing them).

Frames (`imports/remake/world/terrain-2/renders-2026-11-15`, checklist 22's
flight build in the owner's flight environment from the launcher's dry run,
the two lanes' level-of-detail folders added to the roots with the world
assets lever on; compared in RGB; one sheet per scene in `sheets/`, before
beside after, each row labelled with its changed pixels and the empty rows
named in `sheets/checks.json`):

- **Fixed cameras on the blocks** (the shading review's probe with a view
  of each placement from between the spawns, 4 to 8 per scene, then the
  probe's own views): sig1 9.07 M px change over 28 frames, med1 6.98 M,
  dom1 9.32 M over 24, myb1 9.37 M, rog1 3.29 M over 27 (the spire nearly as
  it was). Every block view changes but med1's `tlamtngb-12`, whose camera
  stands behind a fence (the same view in myb1 changes). The probe's
  along-the-heading views and its far sweep past 1.5 km (fog, nearly one
  colour) change nowhere. The flat albedo pass is beside each
  (`sr-albedo-<scene>`).
- **Self-test** (the start under the default held walk), base against
  remade: sig1 1.91 M px over 24 frames (the chase and cockpit frames 23 k
  and 16 k: the mesas in view), dom1 578 k, med1 114 k, myb1 104 k, rog1
  47 k: from med1's, myb1's and rog1's starts the remade mountains are not
  in the chase or cockpit frame (0 px there). Every run logged no error and
  `selftest: ok`.
- **Controls, 0 px**: sig1 with the lever on and only the flown roots
  against the base (28 frames: no other remade block is placed there);
  **Classic** on sig1scn1 and med1scn1 with the lever forced on and both
  folders in the roots against Classic as flown (22 frames each: Classic
  refuses remade sheets); **a scene that places none**, bet1scn1 with both
  folders in the roots against the base (24 frames).
- **sig3 and sig4 with sig2's flown packages** (the lever on): 8.27 M and
  7.90 M px over 20 frames, 9 placements and 1,380,800 remade triangles
  collide in each; the self-tests pass. Their spawns are question 1's.

### Batch 1: what is left to him

From `notes\questions.md` (terrain-2, 1 to 3); built meanwhile as the rules
say, nothing else changed:

1. **sig3 and sig4 are not checks only.** They place exactly sig2's canyon
   and hill, which W3s carved knowing only sig2's markers: in sig3 a spawn on
   the hill `TL1WHAMO` lands 3.0 m lower, on a 73° face where the
   original's is 50°; in sig3 and sig4 a spawn and a marker at the foot of
   `TL1SIGCB` land 2.0 m lower; a wreck (`V_BCRSHD`) on the hill stands over
   ground carved 19.7 m down, in sig2 as flown too. sig3 and sig4 are
   flyable with sig2's flown packages for a look (they are in the flown
   roots already; the world assets lever on draws them); the recommendation
   is a re-carve of sig2's canyon and hill with every sig scene kept clear,
   in a later batch.
2. **med1's road under five mountains** is kept uncarved with 10 m round it
   (L9b's rule for a sheet left the original's), in all four scenes; it is
   hidden under those mountains in the original.
3. **rog1's spire stays nearly as it was**: its ledges stand on it as
   structures and the rule's clearance in plan covers most of it.

### Batch 1: how to fly them

No client change: checklist 22's build draws them with the world assets
lever on and the two lanes' folders first in the roots, the relief as
flown (checked by a dry run, `scripts/howtofly-dry.ps1`):

```powershell
$roots = '<imports-share>\remake\world\terrain-2\lods-2026-11-14e\packages;' +
         '<imports-share>\remake\world\terrain-1\lods-2026-11-14b\packages;' +
         '<imports-share>\remake\world\l12\lods-sig2-20261021\packages;' +
         '<imports-share>\remake\world\l12\lods-20261021\packages;' +
         '<imports-share>\remake\world\l11\lods-2026-10-25b\packages'
& '<worktrees>\Fly-Fleet.ps1' -Scene sig1scn1 -Levers @{ MERCS_WORLD_ASSETS = 'remade'; MERCS_WORLD_ASSETS_DIR = $roots }
```

(`-Scene med1scn1`, `dom1scn1`, `myb1scn1`, `rog1scn1` the same.) Without
`-Levers`, the archive's mesas and mountains as today: the control. None of
the five is in `REMADE_SCENES`. sig3scn1 and sig4scn1 with sig2's canyon
take the same command (sig2's packages are in the flown roots).

### Batch 1: reproduce

`imports/remake/world/terrain-2/`: `export-2026-11-14` (the blocks as
med1scn1, rog1scn1 and sig1scn1 bind them), `markers-2026-11-14` (every
placing scene's markers, spawns and structures, which the carve kept
clear), `detail-2026-11-14a-sig1`, `-a-rog1`, `detail-2026-11-14e-med1`
(packages, `blend/`, `summary.json`), `uv-2026-11-14e`, **`lods-2026-11-14e`
(the flights' packages)**, `check-2026-11-14e` and `-alone` (the final
check), `check-2026-11-14a-logs` and `-b-logs` (the failing runs before
`floor_levels` [0.15]), `review-2026-11-14*`, `<test-pc>-2026-11-15`,
`renders-2026-11-15`, `logs-2026-11-14`, `scripts` (`pipeline.sh`,
`check.sh`, `review.sh`, `renders.sh` with `renders_r3.sh`, `r2-run.sh` and
its `census960-terrain-2.ps1` cases, `compare.py`, `sheet.py`).

### Batch 2: dou1, rec2, wou1; iva2, iva4 (terrain-3)

Built on 2026-11-15 (lane terrain-3) against the reference archive, at
batch 1's method and L8's depth, within a frame budget set from batch 1's
finding: about 2 ms a frame on the GTX 960 per scene, with the
level-of-detail sidecars. **Unflown.**

**What the blocks are.** dou1scn1, rec2scn1 and wou1scn1 each place the
same 13 mountains `TLAMTNQA`-`WA` once, at the same heights, each scene
binding its own grass (`GRASS00`, `REC1GRO1`, `WOU1GRO1`). Twelve are batch
1's and terrain-1's mountains authored again under new names, their full
levels' positions the same to the centimetre (`glbpos.py` on the exports):
`QA`-`QD` are med1's `IA`-`ID`, `RA`-`RD` its `AA`-`AD`, `SA` its `FA`,
`TA`-`VA` terrain-1's `BA`-`DA`. `WA` (460 by 307 m, 58 m high) has no
twin. iva2scn1 and iva4scn1 place the snow ridges `TL1IVAIA` and `IC` (to
107 and 111 m) and `TL1IVAMD` (1.8 by 1.2 km, 147 m high) once each, in the
same places; the roads `TL1IVARD` and `TL1TVAPD` are flat and stand on none
of them. No structure stands on any of the 16 blocks; one marker stands on
`MD` in each iva scene.

**The recipes**, mou1.json's and iva1.json's fields (L8's depth, L9a's
`structure_clear`, L10's `walkable.smooth_limit` and `smooth_excess`)
unchanged but for the seed, the sheets and their floor levels:

- `world_detail/dou1.json`: the 13 mountains. **`QA`-`QD` all rest on a
  foot 0.15 m up their own model**: batch 1 gave `IA` alone [0.15], and
  here the check failed `QD` at L8's density and `QC` at a coarser one
  (border moved 4.79 and 6.86 m, the foot carved to 1 cm), so all four take
  `floor_levels` [0.15]. `RA`-`RD` are placed as dom1 places `AA`-`AD`, the
  model's zero on the floor, so they need no level. `TA` and `UA` are placed
  0.19 and 0.27 m lower than authored, as dom1 places `BA` and `CA`
  (terrain-1's [0.19] and [0.27]).
- **`WA`'s apron needed a new field.** The scenes place it 1 cm up; its
  apron's low corners lie 1 cm under the model's zero, on the scenes'
  floor. The refinement split edges between the two heights at midpoints
  half a centimetre up, inside `world-sheet-check`'s floor band, and the
  check counted the pieces' edges as floor border up to 27 m from the
  original's (17 m with `floor_levels` [-0.01] alone). `world_sheet_detail.py`
  gains `floor_split_up`, absent from every earlier recipe: once the
  refinement has settled, a split corner between two floor levels is raised
  to the upper one, so the floor meets the remade apron where it met the
  original's; the surface moves under a centimetre (the check's border
  moved 0.0087 m there, 0.0000 m everywhere else). `WA` takes
  `floor_levels` [-0.01] with it. Controls: rog1.json and med1's `GA` and
  `AA` rebuilt with the edited tool, their `model.glb` byte for byte batch
  1's.
- `world_detail/iva2.json`: the three ridges, on the floor, no floor level.

**The density, against the budget.** L8's refinement (`refine.by_slope`
[[10, 18], [20, 12], [32, 9], [90.1, 7]] m, grown away from the markers) and
a trial with every edge 1.5 times as long were both built, checked (both
pass everywhere) and timed on the GTX 960 before the sidecars (the R2,
checklist 22's flight build, the self-test's start under the default held
walk, 20 s, A B C C B A; `<test-pc>-2026-11-15/20261115-014632-t3-uv`):

| Scene | Whole frame median: original / L8's density / edges 1.5x | GPU busy | CPU: the simulation's step | CPU: relief ground |
| --- | --- | --- | --- | --- |
| dou1scn1 | 16.50 / 18.25 / 17.60 ms | 10.47 / 11.14 / 10.81 ms | 2.23 / 2.55 / 2.46 ms | 0.20 / 0.73 / 0.57 ms |
| iva2scn1 | 16.75 / 18.00 / 17.60 ms | 10.49 / 11.42 / 11.02 ms | 0.78 / 0.87 / 0.88 ms | 0.21 / 0.45 / 0.37 ms |

L8's density (107,104 and 159,321 triangles) costs 1.75 and 1.25 ms there,
the coarser one (51,163 and 87,480) 1.10 and 0.85 ms. Both are inside the
budget, so L8's density, the standard (the owner's Q19 and Q25 of stage
4), is kept. Each repeat agreed with its pair within 0.1 ms.

**The packages**: the detail pass twice per recipe (every `model.glb` and
`remake.json` the same), the UV pass at the 16 m repeat; run e from the
recipes as committed (`84170977`), its `model.glb` byte for byte run b's,
the build timed above. L12's `build_sheet_lods.py` added each sheet's
level-of-detail sidecar (16 of 16 generated and audited, every `model.glb`
unchanged; the 45 files of an earlier partial build from run b the same
bytes). **The flights' folder is
`<imports-share>\remake\world\terrain-3\lods-2026-11-15e\packages`**
(26 MB; SHA-256 in `lods-2026-11-15e-sha.txt` beside it, checked on the
share). 1,993 archive triangles become 266,425: 107,104 in each of dou1,
rec2 and wou1, 159,321 in each of iva2 and iva4.

| Sheet | Triangles, archive -> remade | Carve, largest / mean | Walkable (< 40°) after, at most | 40-45° after, at most | Wall area past 45°, m² | Held back |
| --- | --- | --- | --- | --- | --- | --- |
| TLAMTNQA | 119 -> 5,998 | 7.6 / 0.39 m | 39.98 (its own) | 44.25 | 11,913 -> 11,559 | 328 at the floor |
| TLAMTNQB | 105 -> 5,118 | 9.7 / 0.48 m | 39.87 (its own) | 44.82 (its own) | 10,071 -> 9,102 | 24 at the floor |
| TLAMTNQC | 118 -> 9,155 | 14.5 / 1.01 m | 39.81 (its own) | 44.93 (its own) | 12,753 -> 11,124 | 372 at the floor |
| TLAMTNQD | 138 -> 10,388 | 11.6 / 0.71 m | 39.76 (its own) | 44.50 | 8,827 -> 8,196 | 102 at the floor |
| TLAMTNRA | 158 -> 14,022 | 21.1 / 2.21 m | 39.46 | 44.80 (its own) | 52,901 -> 43,761 | 367 on floor lines, 109 at the floor |
| TLAMTNRB | 124 -> 9,844 | 15.8 / 1.57 m | 39.66 (its own) | 44.42 | 22,480 -> 15,761 | 336 on floor lines, 26 by markers, 96 at the floor |
| TLAMTNRC | 151 -> 13,220 | 17.3 / 0.94 m | 39.96 (its own) | 44.45 (its own) | 23,554 -> 20,378 | 368 on floor lines, 73 at the floor |
| TLAMTNRD | 40 -> 3,110 | 23.2 / 2.95 m | 39.44 | 44.72 (its own) | 15,179 -> 12,080 | 190 on floor lines, 25 at the floor |
| TLAMTNSA | 126 -> 13,784 | 15.5 / 1.38 m | 39.96 (its own) | 44.67 (its own) | 8,093 -> 7,547 | 390 at the floor |
| TLAMTNTA | 63 -> 4,144 | 10.2 / 0.23 m | 39.34 | 44.37 | 7,664 -> 7,179 | 300 on floor lines, 253 at the floor |
| TLAMTNUA | 68 -> 3,244 | 14.2 / 1.20 m | 39.94 (its own) | 44.38 | 10,616 -> 7,869 | 254 on floor lines, 11 by markers, 127 at the floor |
| TLAMTNVA | 71 -> 7,900 | 21.1 / 1.87 m | 39.72 (its own) | 44.84 (its own) | 26,230 -> 20,676 | 7 by markers, 26 at the floor |
| TLAMTNWA | 117 -> 7,177 | 11.9 / 0.13 m | 39.49 | 44.46 | 5,608 -> 5,277 | 53 on floor lines, 343 at the floor |
| TL1IVAIA | 179 -> 20,183 | 15.8 / 3.22 m | 31.29 (a flat top before) | none | 128,979 -> 128,608 | 1,241 by their room |
| TL1IVAIC | 245 -> 29,307 | 13.3 / 2.75 m | 25.97 (a flat top before) | none | 158,147 -> 157,619 | 1,269 by their room |
| TL1IVAMD | 171 -> 109,831 | 35.2 / 9.54 m | 39.21 | 44.40 | 857,383 -> 745,130 | 176 by markers, 4 at the floor |

The mountains carve 1 m on the mean, as batch 1's did; the ridges' cliffs
(`IA` and `IC` are walls round a flat top, their walls held by the room
behind them) carve 3 m, `MD` 9.5 m on the mean, its crest held where the
marker stands.

**`world-sheet-check`** (`check-2026-11-15e`, every placing scene): **48 of
48 placements meet the relief within 0.01 m** (dou1, rec2, wou1 13 each;
iva2, iva4 3 each), the control finding at least 9.28 m at every one; border
moved and lost 0.0000 m but `WA`'s 0.0087 m (its raised apron, inside the
check's 1 cm); nothing under its original's lowest point. **The marker on
`TL1IVAMD` in iva2 and iva4 stands where it stood** (54.73 m up, dropped
0.000 m, on ground of the same 4.2° slope); no other marker, spawn or
structure stands over a batch 2 sheet. The failing runs are kept
(`check-2026-11-15a-logs`: `QD` and `WA` at L8's density before the fixes).

**The clay review** (`review-2026-11-15e-dou1`, `-e-iva2`): every sheet
from three sides, original beside remade; the review's checks pass on all
16. `MD`'s cliffs take L8's strata and its top the carve; on `RA`-`RD`, as
on batch 1's `AA`-`AD`, the original's triangles that cross the floor keep
their flat faces (L9a's floor lines), seen in the review as facets low on
the slopes, mostly under the relief in the client.

**Not yet run** (behind the GPU lock, which the orchestrator's archive suite
holds; `scripts/stage5.sh` runs both): the GTX 960 with the sidecars on all
five scenes (original against `lods-2026-11-15e`, A B B A), and the client's
before and after (the fixed cameras on the blocks, the self-test's chase and
cockpit frames, the flat albedo pass) with the controls (the lever with only
the flown roots on dou1, Classic forced on dou1 and iva2, bet1).

### Batch 2: how to fly them

No client change: checklist 22's build draws them with the world assets
lever on and the folder first in the roots, the relief as flown (checked by
a dry run, `scripts/howtofly-dry.ps1`):

```powershell
$roots = '<imports-share>\remake\world\terrain-3\lods-2026-11-15e\packages;' +
         '<imports-share>\remake\world\l12\lods-sig2-20261021\packages;' +
         '<imports-share>\remake\world\l12\lods-20261021\packages;' +
         '<imports-share>\remake\world\l11\lods-2026-10-25b\packages'
& '<worktrees>\Fly-Fleet.ps1' -Scene dou1scn1 -Levers @{ MERCS_WORLD_ASSETS = 'remade'; MERCS_WORLD_ASSETS_DIR = $roots }
```

(`-Scene rec2scn1`, `wou1scn1`, `iva2scn1`, `iva4scn1` the same.) Without
`-Levers`, the archive's mountains and ridges as today: the control. None of
the five is in `REMADE_SCENES`; no other lane's folder is needed (the five
scenes place no block of batch 1's or terrain-1's).

### Batch 2: reproduce

`imports/remake/world/terrain-3/`: `export-2026-11-15` (the blocks as
dou1scn1 and iva2scn1 bind them), `markers-2026-11-15` (the census's
`stands-1` markers files of the five scenes, which the carve kept clear),
`detail-2026-11-15e` (packages, `blend/`, `summary.json`), `uv-2026-11-15e`,
**`lods-2026-11-15e` (the flights' packages)**, `check-2026-11-15e`,
`check-2026-11-15a-logs`, `<test-pc>-2026-11-15`, `logs-2026-11-15`, `scripts`
(`pipeline.sh` with `RECIPE_DIR` for the trial, `check.sh`, `stage2.sh` to
`stage5.sh`, `review.sh`, `renders.sh` with `renders_r1.sh`, `r2-run.sh`,
`send-r2.sh`, `fetch-r2.sh`, `sum960.py` and the `census960-terrain-3.ps1`
cases, `glbpos.py`, `border_far.py` and `floor_len.py`, which found `WA`'s
floor border as the check counts it).
