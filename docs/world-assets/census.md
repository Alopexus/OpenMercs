# The world's own assets: the census (W1)

Stream W's list (design plan, *W1*). It covers every
`POLY` block that a world placement draws, grouped by what the block is.
The list is in this folder as `worklist.csv`, ordered by how many mission
scenes place each block. The tool is `mercs-remake world-census`. Measured
2026-10-03 against the reference archive (SHA-256 `1F4410C0…178985`).

```text
mercs-remake world-census <MW2.PRJ> <new-output-directory> [--no-renders] [--panel <pixels>] [--only <scene-substring>]
```

The census takes about 2 seconds, and about 90 seconds with the renders
written to the share. The output folder must not exist yet. The last run is
on the share at `imports/remake/world/w1/census-2026-10-03d/`:

| File | What it holds |
| --- | --- |
| `census.json` | Everything, for an agent: one entry per block, the reconciliation, and the blocks nothing places. |
| `blocks.csv` | One row per block in worklist order, then the stubs, the backdrop and the empty blocks. |
| `worklist.csv` | Names and counts only; committed here unchanged. |
| `terrain-images.csv` | Every image a terrain sheet binds, listed once, with the blocks and scenes that use it. G1 starts here. |
| `scenes.csv` | Instances and triangles per group, per mission scene and per random area. |
| `blocks/<group>/<id>-<name>.png` | One contact render per block. |
| `contact/<group>-NN.png` | Those renders as thumbnails, 24 to a page, in worklist order. |
| `maps/<scene>.png`, `maps/random-<area>.png` | One plan-view overview per scene and per random area. |

## What counts as a block, and the groups

A block is one `POLY` resource, identified by the geometry ID an `OBJ\0`
placement names. The census counts the nearest LoD alternative, which is
what a mission assembles; `blocks.csv` gives the chain and the total for
all alternatives beside it. Each placement gets one role, and a block takes
the role most of its placements have. The full histogram is in the CSV. A
block with no triangles is `empty`. Every rule below is one this project
already carries; the census adds no new reading of the binary.

| Group | Rule | Blocks | Authored placements | Instances over scenes and areas | Triangles (nearest) |
| --- | --- | ---: | ---: | ---: | ---: |
| terrain-sheet | node kind 5 | 260 | 2,247 | 2,368 | 20,017 |
| structure | node kind 0 or 1 | 295 | 1,567 | 2,184 | 12,851 |
| face-set | node kind 2 or 7 | 57 | 101 | 105 | 1,821 |
| decoration | node kind 4 (authored `-1`, clamped) | 14 | 36 | 40 | 202 |
| destroyed | beneath a `GT\0\0` stub, at any depth | 196 | 783 | 824 | 16,155 |
| stub | a `GT\0\0` record's second placement | 201 | 812 | 857 | |
| hidden | collision category `0x70`, removed at load | 2 | 10 | 10 | |
| backdrop | `tl1skyd*` / `tl1star*` | 3 | 3 | 67 | |
| empty | no triangles (`dummy`, `star`) | 2 | 1,117 | 1,299 | 0 |

The worklist holds the first six groups, 824 blocks. Of those, 175 appear
only in random contracts, so their scene count is zero.

Collision follows the node kind (`mercs_app::world`, `COLLIDABLE_*`):

- kinds 0 and 1 stop a shot on their box;
- kind 5 on the sheet's own triangles;
- kinds 2 and 7 on their faces;
- kind 4 on nothing.

`blocks.csv` gives each block's collider, its placed boxes and its kinds.
Every terrain-sheet block is placed only as kind 5.

## The plan's 2,297, reconciled

The plan's figure counts every `OBJ\0` in the `BWD` group. The census
counts the same records and finds the same total: 18,903 placements in 390
resources, 2,297 of them kind 5. Every kind-5 placement falls into exactly
one of three places:

| Where | Kind-5 placements |
| --- | ---: |
| reached by at least one of the 108 mission scenes | 2,210 |
| reached only by a random-contract area (`mercs_campaign::random_contract::AREAS`, bound through `bet1plt1`) | 37 |
| in `lut5are1` (8), `lut5are2` (2), `mcc7are1` (33) and `mcc7are2` (7), which no scene, area or include reaches | 50 |
| **total** | **2,297** |

Instances differ from authored placements because a shared resource is drawn
in every scene that includes it: kind 5 has 2,368 instances. The 40
`misNscnK` templates assemble no world at all (`docs/reference-scenes.md`).
Random contracts draw their world from the 49 areas, so the census covers
each area as a random contract draws it. Another 106 blocks are placed only
by resources nothing includes. `census.json` lists them under
`unplaced_blocks`, and they are not on the worklist.

## Findings

- **No terrain sheet is near 100 km across.** The plan says so (*What the
  game gives today*). The largest sheet is `tl1sigcf` at 6.3 km. The median
  sheet is 325 m, 36 sheets exceed 1 km and 15 exceed 3 km. The skydome is
  28.5 km. The "spans 166 km" in `mercs_app::world`'s module note matches
  166,000 units, which is 1.66 km at 100 units per metre: `gra3are1`'s two
  sheets measure 1.0 km and 0.6 km.
- **A terrain sheet's images depend on the scene.** A face names a registry
  ID, and each mission's registry binds that ID. The `tlamtn*` mountains,
  for example, bind `dom1gro3` in one scene and `med1gro3` in another. 106
  blocks bind different images in different scenes, 60 of them terrain
  sheets. A remade sheet therefore takes its material per scene, not per
  block. `terrain-images.csv` lists the 54 images the terrain sheets bind.
- **Images do not change with the palette between scenes.** Each bound
  image's decoded pixels are keyed (see below). Over all 108 scenes and 49
  areas, no `CEL` decoded to more than one key. That matches T1's reading
  that the binder takes only records carrying their own colour table.
- **Flat faces are few.** 2,155 of 40,456 faces bind no image by class, and
  161 more have a registry ID that no image is bound to. Both are drawn in
  one grey in the renders (`FLAT_FACE`). The client's world pass draws them
  in an invented colour per class (`mercs_app::world::albedo_for`).
- Roads and strips (`tl1line*`, `tl1strp*`, `tl1cblok`, `tl1sigrd`) are
  kind-5 sheets of 2 to 18 triangles. They bind `street*`, `asphalt*` and
  `sidewal0`, which matters for G2's road mask.

## The pixel key

Each bound image carries stream T's texture key, which `mercs_texgen::key`
defines on T1's branch:

```text
SHA-256( "OpenMercs texture key v1\0" || width u16 LE || height u16 LE || rgba )
```

It is computed over `FaceImage::decoded.image` and written as 64 lowercase
hex digits. `world_census::pixel_key` restates the definition because this
branch does not yet have `mercs-texgen`'s key. A test pins it to the value
T1's crate pins. Once both branches have landed, it should call
`mercs_texgen::pixel_key` instead. The same key appears in this census's
`terrain-images.csv` and in T1's census.

## The renders

Every render uses **flat albedo**: each image at full intensity, with no
light. A block is drawn in its own axes at its first placement's build
scale, from one fixed camera:

- an orthographic three-quarter view on the left;
- a plan view on the right, with the model's −z at the top.

Silhouettes and creases are outlined. The label carries the block's name,
group, worklist rank, triangle count, size in metres, scene count, collider
and node kinds. It also names the scene whose registry bound the images.

Each overview shows three plan panels: the whole world as it stands at
load, the play area, and the play area coloured by group. Destroyed forms,
stubs, hidden placements and the backdrop are left out. A random area's
images come from `bet1plt1`; a real contract may choose another planet.
What each of the 55 planets binds onto the areas is in
the ground classes, *The random contracts
(G1b)*, and per area in `ground-classes`' `random-areas.csv`.

## For W2 and G1

- **W2 (export):** start from `census.json`. Each block carries its
  geometry ID, its `POLY` symbol, the format's blocks inside it, its chain
  and parts, its build scales, its collider, and the scene the render bound
  its images from (`render_scene`). Export in the block's own axes, as the
  renders draw it.
- **G1 (ground classes):** `terrain-images.csv` is the list to classify. It
  is short (54 images), and per scene it is a subset. `scenes.csv` gives
  the terrain-sheet instances per scene.
- `destructible` counts placements that a `GT\0\0` record names first. Like
  the project's static-contact join, it is keyed by the authored instance
  key.
