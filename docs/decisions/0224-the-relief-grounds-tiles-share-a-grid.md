# ADR 0224: The relief ground's tiles are drawn from a grid they share

- Status: **On by default, on the branch** (2026-12-03, the owner's word: the grid wherever the
  indexed world is, "Enhanced everywhere"; branch `fleet/mesh-path`, built at `1324e077`, not
  merged until the owner says: the archive suites passed with it on, ADR 0223's last section).
  `MERCS_RELIEF_MESH=own` (or `off`) draws every tile the
  way it went before, the ground's shader text unchanged. **Unflown by the owner.** No `RULE`.
- The owner's words (2026-12-02), after ADR 0223's phone figures: "does our geometry renderer for
  our detail props (trees, park benches, light poles, bushes, foliage, rocks, etc) need to be fixed
  as well? Same question regarding our terrain relief system." And then: "Do the relief ground as
  the next step, behind a lever and measured on the phone and the 960 before and after."

## Context

The props and the foliage did not need it. They are indexed and instanced, a draw a mesh batch,
and the generated meshes share their corners.

The relief ground did, in another form than the world's faces. It has no vertex buffer. A tile is
drawn as its index list's corners, unindexed: 1,536 corners for the 289 heights of its 17 by 17
grid, in one instanced draw for a call's tiles. Each corner reads its triangle's three corners
from the heights bound as storage, to know the triangle's plane, and a dozen values in all. On
sig2scn1 that is about 440,000 corner runs a frame in the view and 317,000 in the cascades.

## Decision

`hardware/terrain.rs` and `terrain_grid.wgsl`.

- **One index list for every tile** (`terrain::grid_indices`): the grid's 256 cells, two triangles
  each as the simulation cuts them, 1,536 16-bit indices. A call's tiles are still one instanced
  draw, now indexed. A vertex is run once and shared by the triangles round it, and reads its
  height and its slopes once.
- **No vertex buffer still.** A vertex is its place in the grid (`vertex_index`), and its draw's
  record says where its tile's heights start.
- **What was a triangle's is the fragment's.** Its plane is the cross of the screen derivatives of
  the fragment's place, turned up as the ground's own path turns it. Whether it is raised comes
  from a varying that is 1 at a corner off the floor's plane and 0 at one in it, which is zero
  across a triangle only where all three corners are in the plane.
- **A stitched edge is the vertex's.** Where the tile across an edge is coarser, a vertex of that
  edge stands at the neighbour's nearest vertex, by the rule the tile's own list was built with
  (`terrain::snapped`). The record carries the four edges' levels. The triangles that close up
  cover nothing.
- **A tile with a turned cell keeps the ground's own path.** A cliff's cells are cut along their
  other diagonal (`terrain::Cut`), and a list every tile shares cannot turn one tile's cell. A
  call's tiles are then two draws. On sig2scn1 about 6 tiles of 492 a frame keep their list.
- **The casters place a vertex and no more** (`vs_grid_shadow`), where the ground's own casters
  run its whole vertex stage.
- **The look's laws are the same text**: the grid's module is the ground's text with its fragment
  entry made a function the grid's entry calls, and the section after it. Off, nothing of it is
  made.

## What it measures

**The picture.** On sig2scn1's self-test (1920x1080, three stills and the chase and cockpit
views) the grid's frames are the own path's to the byte. In the GPU test, nine tiles with stitched
edges and a patch in the floor's plane cover the same pixels by both paths under each variant of
the shader, no pixel more than one level apart.

**The GTX 960** (self-tests, two runs of each, the two within 0.01 ms of each other on the
ground's row):

| GTX 960 | the ground's row, own path | the grid | whole frame, median |
| --- | ---: | ---: | ---: |
| sig2scn1 | 2.69 ms | 2.58 ms | 19.3 to 19.2 ms |
| dou1scn1 | 4.85 | 4.77 | 19.65 to 19.5 |
| bet1scn1 | 6.09 | 5.90 | 21.95 to 21.85 |

A tenth to two tenths of a millisecond. The ground's row on the 960 is its fragment work, as I
guessed before building it. The shadow map's row did not move by more than 0.01 ms.

**The desktop** (RTX 3090): the ground's row 0.32 ms to 0.28.

**The phone** (`client-mesh-2.apk`, the remade world indexed in every run, 100 % of the render
scale, the GPU's busy time in the quiet seconds and under fire, two runs of each):

| the phone | own path | the grid |
| --- | ---: | ---: |
| bet1, `city-win` | 13.6 / 18.6 ms | 12.9 / 17.9 ms |
| sig2, `sig2-win` | 33.7 / 27.8 | 33.3 / 27.8 |

bet1 is 0.7 ms shorter in the quiet seconds and under fire, the two runs of each within 0.2 ms.
On sig2 the quiet seconds read 0.4 ms shorter, which is inside its runs' spread, and the fight
does not move. The results are in `<lane-scratch>\mesh\phone\*p8-relief-city` and
`*p8-relief-sig2`.

## Why keep it

The gain is small where it is measured. It is kept because it is exact on a real map, it removes
the last unindexed geometry of any size from a frame, and a tile-based GPU is where vertex work
costs most: the phone's bet1 bore that out by 0.7 ms.

## On by default (2026-12-03)

The owner was asked with the phone's figures and chose it on wherever the indexed world is on.
`terrain::mesh_from` reads no word as the grid; `own`, `off` or `0` as the ground's own path.
