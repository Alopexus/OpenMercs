# The structures' detail pass (W3, first batch)

Stream W's third task (design plan, *W3*), for the
structures, wave 1. It covers buildings, walls and the like (node kinds 0 and
1) and their destroyed forms. Each gets bevels, trim, panel lines, windows and
vents with depth, and roof detail. **Every cut goes inward from the original
surface**, so the remake stays inside the original's collision box. The batch
is the five structures `sig2scn1` places, most-used first by W1's worklist.
Each comes with its destroyed form. Nothing here is drawn in flight yet: that
is W4. Built and measured on 2026-10-03 against the reference archive
(SHA-256 `1F4410C0…178985`).

```text
mercs-remake world-export <MW2.PRJ> <new dir> <block>... --scene sig2scn1
blender -b --factory-startup --python tools/remake/world_structure_detail.py -- \
    tools/remake/world_detail/recipes.json <exports dir> <families.csv> <new dir> [--only <poly>,...]
mercs-remake world-box-check <exports dir> <new dir>/packages [--tolerance 0.01] --csv <file>
python tools/remake/world_detail_sheet.py <new dir>
```

`families.csv` is stream T's table (`crates/mercs-texgen/data/families.csv`,
T2's branch). The exports must come from this branch's `world-export`. It
writes the geometry key the packages are filed under, and W2's runs on the
share do not have it.

## The box, read from both builds

The claim the detail pass rests on is that **a kind-0 or kind-1 placement is
stopped by one axis-aligned box measured from its node's own vertices**. A
shot, an AI's probe and an actor's own collision solver all reach the same
collider dispatch (`docs/reverse-engineering/collider-dispatch.md`). I read
it again for this task in both simulation builds:

- **16-bit (`mercsw.dll`).** The dispatch table at `0x1008FAF0` gives kinds 0
  and 1 the same swept test, `0x10017F60`. That test first calls
  `0x10019D1F`. Unless the node's flag word already carries `0x200`, that
  call fills the six-float box at node `+0x4C` through `0x10019E70` and sets
  the flag, so the box is measured once. `0x10019E70` walks the node's
  vertex array: the count is at `+0x04`, the records are `0x58` bytes from
  `+0x18`, and the position is at `+0x0C`. It keeps the least and the
  greatest of each axis, starting from ±`FLT_MAX`. The slab test then runs
  against that box.
- **8-bit (the Titanium fixed-point build).** The dispatch table is at
  `0x1006E9B0`, with the same shape: kinds 3 and 6 are empty and kind 7 has
  only a swept test. Kinds 0 and 1 share `0x10011010`, which calls
  `0x10012630`. That function is the same once-only refresh, guarded by the
  same `0x200` bit, through `0x10012700`. `0x10012700` walks the same array
  with integer extremes (`0x7FFFFFFF`, `0x80000001`).

**The consequence for W4 and W5.** The box is a measurement of whatever
vertices the node holds. If W4 hands the simulation the remade mesh, the box
grows and shrinks with the remake, and so does where a shot stops. The plan
keeps the original box in every case (W5). So the collider has to be measured
from the archive's geometry, as `mercs_app::world::placed_volume` does today,
and never from a remade package.

## The key

A remade package is filed under the `POLY` name and **the hash of the
resource's decoded geometry**, never an archive number (ADR 0043's
convention; plan, *W4*). The hash is `world_export::geometry_key`:

```text
SHA-256( "OpenMercs world geometry key v1\0"
         || blocks u32
         || per block, in the resource's order:
              chain (u8 0 | 1, then threshold f32 bits)
              linkage (u8 0 | 1, then x, y, z f32 bits)
              vertices u32, then per vertex x, y, z f32 bits, texel u, v i16
              faces u32, then per face surface word u16, corners u8, each index u32 )
```

Every value is little-endian, and the result is written as 64 lowercase hex
digits. The hash covers what the world draws from: positions in the
placement basis, texels, faces and their order, the surface words that bind
the images, the chain and the wreck linkage. It leaves out the block names.
A test pins its value on a synthetic resource. The same test shows that one
ulp on one vertex, one texel, one binding, the face order, a chain key or a
linkage each changes the key, and that renaming a block does not.

`world-export` writes the key into each file's root extras, and Blender
carries it to the remake's root. `world-box-check` pairs a remake with its
export by the key alone, and it refuses an export that has no key.

**Where it lives.** Since W4, in `mercs_assets::geometry_key`, which both
`mercs-remake` (re-exported as `world_export::geometry_key`) and the client
reach; the pinned test went with it and holds the same value.

## What the pass does

`tools/remake/world_structure_detail.py`, headless, one Blender process for
the batch. For each structure, and then for its destroyed form:

1. **Import the export.** The original's objects are kept as `orig.*` for
   the review. The drawn blocks are copied: the nearest alternative and
   every part. The far alternatives stay the original's.
2. **Back to archive faces.** Each face's fan triangles are rejoined by the
   `_FACE` attribute after a weld. A fan whose triangles face different ways
   stays as triangles and gets no detail. Two guards keep this honest:
   - **The weld must keep the area** (within 0.01%), or the run fails.
   - **The back of a two-sided face is set aside and restored.** The archive
     authors a two-sided face as the same corners in both windings (W2's
     `tl1wreka`). A weld keeps only one of them, which would leave a hole
     where the game culls the other side. No structure in this batch has
     one; a synthetic pair was checked in Blender.
3. **Materials by pixel key.** Each slot is named by its image's pixel key
   (stream T's), with the original image as a placeholder albedo. Each slot
   carries the image's name, its family, kind, material and measured colour
   from T2's table, and its surface words. A face with no image is
   `flat.<word>`. The review renders show such faces in the export's label
   colour, which is not the game's.
4. **The painted layout, cut in.** `recipes.json` lists, for each image by
   pixel key, what it paints, as rectangles in texel coordinates: windows,
   light bands, ledges, seams, grooves, panels between trim, and vents. A
   face carrying such an image works like this:
   - It is cut along those rectangles' edges, mapped through the face's own
     texture mapping and every tile it spans.
   - Each piece is recessed by its feature's depth, behind a flush frame
     where the feature has one.
   - Pieces within 0.3 m of the face's edge stay flush, so corners keep a
     pilaster rather than a knife edge.

   So the geometry follows what the original painted: a window recess sits
   where the image draws a window.
5. **A panel grid** of 4 × 3 m on large faces that the layout left plain.
   The seams are 0.1 m wide and the panels are sunk 0.06 m. The tank uses a
   2 m grid on its steel.
6. **Roofs** (S_BBASEZ): the roof gets a 0.6 m parapet and a deck sunk
   0.8 m, with plant boxes on the deck. Each box stands wholly on the deck,
   and its top stays below the roof line.
7. **Bevels.** The original's sharp edges (over 25°) get a 0.12 m bevel in
   two segments, and normals are smoothed under 35°.

**How deep a cut may go.** Every recess moves straight back along its face's
normal. It is limited by the box, and to half the distance to the nearest
face of the original behind it that looks the other way, including a face on
the same plane, as on a wreck's slab drawn from both sides. A feature with
less than a third of its depth to spare stays flush.

**After the detail, a coverage check.** Rays are cast from in front of every
original face, at its centre and toward each corner, 344 points on the tank.
Each ray must first meet a remade face that looks the same way. A face pushed
out, flipped, or lost is caught here, and the run fails. A face that is lost
can go unseen if another face looking the same way lies within 1.5 m behind
it.

## The package

On the share, never in git: `packages/<poly>-<first 16 key digits>/`.

| File | Holds |
| --- | --- |
| `model.glb` | The drawn blocks, remade. Y-up, archive units under a root scaled 0.01. The root's extras: `format` `openmercs-world-remake`, `poly`, `geometry_key`, `limit`. Normals and UVs. Materials named by pixel key. **No images**: the client binds the player's own image, or stream T's remake, by key. |
| `remake.json` | The key, the colliders and kinds, the limit box, the blocks, the triangle counts, every material slot with its family, the recipe as applied, the pass's statistics and the provenance (the script's, the recipes' and the table's SHA-256, and Blender's version). |

`blend/<structure>.blend` holds the original and the remake, intact and
destroyed, one collection each, with the placeholder images packed.

## The first batch

Run `detail-2026-10-03d` (exports in `export-2026-10-03a`, sig2scn1's
images), on the share under `imports/remake/world/w3/`. It was made by the
script at commit `50aa682`; its `summary.json` records the script's SHA-256,
`481cfebf…`. Excursion is the furthest any vertex reaches past the box. A wreck has no collider: it is a kind-4
placement hung under a kind-7 stub. So it is held to its own drawn extent.

| Structure | Rank | Triangles, archive → remade | Features cut | Largest excursion | Destroyed form | Triangles | Largest excursion (own extent) |
| --- | ---: | --- | --- | ---: | --- | --- | ---: |
| S_1BSTNK (tank) | 20 | 86 → 4,059 | 18 grooves, 43 panels, 2 m grid | 0 | SCDBSTNK | 76 → 5,350 | 2.4 mm |
| S_BMHGRC (hangar) | 43 | 34 → 19,103 | 15 windows, 28 seams | 0 | SCBMHGRC | 36 → 4,710 | 0 |
| S_1BSTWA (platform) | 110 | 33 → 2,974 | 8 grooves, 20 panels, 3 vents | 0 | SCBBSTWA | 40 → 6,144 | 4.9 mm |
| S_1BSWLB (wall, 339 m) | 115 | 10 → 9,642 | 7 seams, 2 panels | 0 | SCDBSWLB | 80 → 15,830 | 0 |
| S_BBASEZ (bunker) | 116 | 24 → 1,587 | 1 window, 2 light bands, 6 ledges, roof | 0 | SCDBASEZ | 56 → 4,794 | 0 |

`world-box-check`: 10 of 10 within 0.01 m. Every collision box is held to
0.0000 m. The two wrecks' few millimetres were not traced; they are inside the
tolerance and the wrecks collide with nothing. **The control:** the S_BBASEZ
remake grown 2% reaches 0.49 m past its box and is refused (exit 1). Exports
without a key match nothing, and the check fails.

**The review**, `sheets/<structure>.png`, has three views: the two wide ones
frame the intact box, and the close one frames each state's own box. The
columns are original intact, remade intact, original destroyed and remade
destroyed. The renders are Cycles on the CPU with a fixed seed, in RGB.
`sheets/checks.json` holds two checks:
- **The anchor:** the original intact, rendered a second time, matches its
  first render in all 15 views (0 pixels differing).
- **The remake differs from the original** in all 30 panels, by 3,114 to
  412,472 pixels.

### What the checks caught on the way

Each of these was found by an instrument, not by eye. The earlier runs
`detail-2026-10-03a` to `c` are kept on the share and are superseded.

- **Every face on slot 0.** Clearing a mesh's material list and appending
  the new slots sent every face to the first one. The first review showed
  windows on walls that paint none, and per-face material counts confirmed
  it.
- **0.2 m past the hangar's box.** `inset_region`'s own depth moves each
  vertex along its own normal, and at the hangar's open end walls that
  pointed outward. Recesses now move straight back along the face normal.
- **0.14 m past the box, from a window frame.** An even-offset inset at an
  acute corner of a sliver threw a vertex out. Frames and parapets now inset
  without even offset.
- **3 km past a wreck's extent.** Panel insets on slivers that a bisected
  triangle left. Panels narrower than three seam widths are now left flush.
- **97 m² of the hangar lost in the weld.** Dissolving the fan's inner edges
  also dissolved corners where only two edges meet, which on an open mesh
  are real corners. The weld's area guard found this, and the dissolve keeps
  vertices now.
- **A recess coming out through the other side of a wreck's slab.** Two
  faces on one plane look apart there. The coverage check found it, and the
  depth limit now sees a face on the same plane looking the other way.
- **Two runs disagreeing.** A run from the committed script put 203 of the
  wall wreck's 15,830 triangles differently from the run before it. Sets of
  mesh elements iterate by address, so the cuts and joins came in a
  different order each time. With mesh order, a second run of the final
  pass matches `detail-2026-10-03d` in every face of all 10 packages
  (`determinism-compare.log`). The JSON, positions, normals and indices are
  byte for byte the same. Only UVs differ, by at most 3.8e-6, in 19 to 302
  bytes per package.
- **The anchor differing** between two renders of the original. The anchor
  render had left the other collections visible. A real non-determinism
  would have shown the same symptom; the anchor caught the mistake.

## Open edges

- **The tolerance is 0.01 m**, one archive unit. The plan says "a small
  tolerance" and gives no figure. Every box here is held to zero, so a
  tighter figure would change nothing today.
- **Triangle budgets.** The hangar goes from 34 to 19,103 triangles and the
  long wall to 9,642. Most of that is the panel grid and the bevels on
  every cut edge. Nothing measures them in flight until W4 draws them
  through F. B3's baseline will say whether they need a budget.
- **The far levels of detail** are not remade. A remake is the near block
  and its parts. W4 decides whether the far alternatives draw the original
  or a reduced remake.
- **The stubs** (the kind-7 placements a wreck hangs under) are not remade.
  Their faces are their collider. They are small, 1 to 30 triangles.
- **S_BMHGRC is also placed as kind 7** in 5 of its 11 placements. Those
  placements collide on its faces, not on its box. Every cut is behind the
  original's faces, so a shot stops on the original plane in front of a
  recessed window, as it stopped on the painted one.
- **What an image paints is authored by hand** in `recipes.json`, one image
  at a time. Its rectangles are measured from the image's row and column
  profiles, but they are not derived. The batch covers 7 images. The next
  structures need their images added.
- **Where a wreck lies relative to its building.** The renders draw both in
  their own model space and on their own lowest point. In the world a wreck
  hangs under a stub and is placed there, and that placement was not
  traced.

## For W4

Built: [drawn.md](drawn.md).

- **Read the packages** from `packages/*/model.glb`. Pair each with the
  archive's `POLY` by name and `geometry_key`. A mismatch means the archive
  differs: draw the original.
- **Bind the images by the material's name**, the pixel key, or by stream
  T's remade texture for that key.
- **Keep the collider the archive's**: `placed_volume` must measure
  original vertices, never remade ones (*The box*, above).
- **The root is scaled 0.01** over archive-unit mesh data, in the
  placement basis. A placement's per-axis build scale applies to the remake
  as it does to the original. A remake inside the unit box is inside the
  scaled box too.

## The wrecked liner: a terrain sheet by this pass (2026-12-07)

gra3scn1 and gra5scn1 place the two halves of a wrecked liner, `TL1WREKA`
and `TL1WREKB`: two **terrain sheets** (kind 5, 101 and 104 triangles)
clad in building images, a 64 px tile laid over 100 to 140 m of hull. The
lane `hull` of the uplift's fifth session gave them this pass, behind a
lever; the survey is `notes/wr5-survey-hull.md` in the fleet's notes. The
silhouette, the 14.5 degree heel, the decks, the mouths and the gap are
the ship's and are held: this is not a new hull.

**How it collides.** The export's root says `role: terrain-sheet`, and the
pass copies it to `remake.json`, so the client takes the package as a
sheet: under the ground relief rule its own triangles replace the
original's 205 as support and scenery (`sheet collision: TL1WREKA collides
remade ... 90751 triangles`). A structure keeps the archive's box (*The
box*, above); a sheet does not. No lever keeps the original's triangles
as the collider under a remade drawing while the relief rule is on
(`MERCS_WORLD_ASSETS_SHEETS=always` still collides remade; `never` draws
the original). So a recessed wall is met at the recess: a shot and a
Mech's body stop up to the cut's depth farther in. The decks a Mech or a
crate stands on are not cut.

**Three options, off unless a recipe names them** (each with its test in
`tools/remake/test_world_structure_detail.py`, run under Blender):

- `"two_sided": "triangles"`. `tl1wreka` authors its two-sided face as one
  triangle (archive face 58) and its reverse as the first triangle of a quad
  (face 59). Paired by whole faces, nothing matched, and the weld lost
  409.2 m². With the option, such a triangle takes an archive id of its own
  before the pairing. The restored back also takes a corner wherever the
  detailed mesh has a vertex on its edges; restored on its three corners,
  its 47.8 m edge was a crack.
- `"floor_flush"` (metres). A face lying on the floor stays flush. The
  hull stands on strips 8 to 10 m wide lying on the sand. Recessed, their
  seams' walls made new floor border (`world-sheet-check`: "border moved
  41.6 m").
- `"coverage_plane"` (metres). This widens the coverage check's "slab
  drawn both ways" radius. `tl1wrekb`'s RUBBLE faces 17 and 18 look apart
  on one edge and cross by 4.1 mm, so the original itself failed the
  0.2 mm default.

S_1BSTNK and S_BBASEZ, with their destroyed forms, were built from
`recipes.json` by the script before and after. Positions, normals, indices
and JSON are the same in all four packages. Texcoords differ by up to
2.4e-7, the run-to-run spread recorded above.

**The recipe**, `world_detail/hull.json` (its own file, so `recipes.json`
and the structures built from it keep their bytes). What each image
paints, in texels of the 64 by 64 tile:

- `UTRWLD14`, the lower outer skin: seams on rows 1, 23, 33 and 55, cut
  1.0 m deep.
- `UTRWLD15`, the upper skin: seams on rows 5 and 59, and a bright
  rubbing band on rows 29 to 39, sunk 0.4 m behind a 0.3 m frame.
- Every strake between the seams of both skins is cut into plates 8
  texels wide (12.5 m at a 100 m tile). Each plate is sunk 0.6 m behind a
  0.4 m flush frame.
- `SLMETSPC`, the inner skin, the ceiling and the bulkheads: the eight
  rectangles its image outlines (stream T's reading of it), sunk 0.5 m
  behind a 0.3 m frame.
- The decks (`UTRWLD05`, `UTRWLD06`), the cut ends (`RUBBLE`) and the
  floor strips are not cut. There is no bevel: on a concave edge the bevel
  stood 0.24 m in front of the original, into the air a Mech walks in.
  There is no grid.

Every cut stays inside half the double skin's 6.8 m (the room limit) and
under 2 m.

**Measured** (`world-sheet-check --markers`, both scenes, exit 0, "2 of
2 placements meet the relief within 0.01 m"):

| | A | B |
| --- | --- | --- |
| Triangles | 101 → 90,861 | 104 → 76,398 |
| Border moved / lost | 0.2 / 0.3 mm | 2.3 / 0.1 mm |
| Deepest cut | 1.002 m | 1.001 m |
| Most in front of the original | 7.3 mm | 5.8 mm |
| Decks | 0.000 m | 0.000 m |

The few millimetres in front come from insets on archive quads that are
not quite planar. gra5's crates and every marker are moved 0.000 m. Built
twice from `hull.json`, `model.glb` is the same bytes. The packages are on
the share under `imports/remake/world/world-remake-5/hull/lods-1/packages`.

**In the client**, by the lever: flight build `wr4-1-4600bbff`,
`MERCS_WORLD_ASSETS=remade`, the hull's folder first in
`MERCS_WORLD_ASSETS_DIR`. The self-tests of gra3scn1 and gra5scn1 keep
today's fingerprints (`0x4ff854eaac04cc7b`, `0xcde8c5f9c129975f`).

- `sheet-jump` onto A's cargo-hold deck at (-300, 140) passes. The Mech
  lands at 102.87 m on the drawn surface, which is the original's plane,
  and stands 905 of 905 ticks.
- `sheet-stand` finds the drawn surface as the support at 1,780 points
  (0.00 cm). Its second check fails: it looks for a walkable spot that a
  carving lowered by a metre, and the decks are not cut.
- `sheet-shot` fails both checks. It measures a carving as the drop
  between the drawn and the original surface over a point, which on a
  hull of stacked decks, ceilings and floor reads 26 to 40 m. Its ray
  stops 39.93 m out against both the remake and the original. That reading
  is inferred: the probe was built for carved height fields.

**What it looks like** (stills on the share,
`imports/remake/world/world-remake-5/hull/review`). At 150 m the plates
read as dark seams round each plate, and SLMETSPC's sunk panels sit where
its image outlines them. The generated material's own riveted panels,
drawn ten times a building's size on a 100 m tile, still dominate.
`MERCS_SHEET_COVER=off` and `MERCS_MOUNTAIN_LOOK=off` each change 0 pixels
of the hull: neither acts on it.

Faults seen:

- A hairline darkens a few triangle diagonals (B's bow, `bow-b-150`). No
  crack causes it: every border edge lies on the original's border lines.
  The package does hold thousands of zero-area slivers, where n-gons with
  vertices on their edges were triangulated, and some hundreds of them
  have reversed normals. That they cause the hairline is inferred, not
  traced. The pass would need to triangulate before export and dissolve
  degenerate triangles, under an option.
- The deck's highlight shifts, although the decks are flush: the decks
  are now cut into 187 triangles where the original had 2.

No level-of-detail sidecar was built, so the client draws full
resolution. The GTX 960 was not measured.

## The iva bridge (2026-12-08, a look by a lever)

iva3scn1 and iva5scn1 place the same through-arch bridge between their two
mesas (the owner, checklist 4: "worth seeing if we can uplift the bridge
for both maps"). Four kind-0 structures, one placement each a scene and in
no other scene: `S_1IVABG` the deck (388.8 x 3.4 x 25.2 m, its top at
258.29 m), `S_1IVALS` and `S_1IVARS` the two arches (1.6 m plates, 48 m
above the deck and 48 m below it), `S_1IVATS` the bracing frame between
them. One image on all four, `SLMETSPC`, at 11 m a tile on the deck and
56 m on the arches. Each collides as its archive box: RULE 102 leaves
them, 113 does not select them, 120 and 122 do not take them and 123
leaves them boxed (`world-remake-6/boxes2/boxes.tsv`). The kind-7
`SA1IVABG`, `SA1IVALS`, `SA1IVARS` are the stubs their wrecks hang under,
hidden until a piece dies, and are not remade; nor are the wrecks.

**The recipe**, `world_detail/bridge.json`: no painted layout (the image
is stretched too far to cut by); a grid of sunk bays behind flush ribs,
6 x 6 m and 0.75 m deep on the arches (half the plate), 12 x 6 m and
0.15 m on the deck and its edge girders; the frame bevelled only (a grid
left its thin end legs uncovered); a 0.12 m bevel. The deck authors 23
two-sided faces as triangles (the weld lost 11.9 m2 without
`two_sided: triangles`). 98 to 9,430 and 9,318 triangles (the arches),
139 to 7,756 (the deck), 30 to 90 (the frame). `world-box-check`: 4 of 4
within 0.01 m (5.8 mm at most). The deck's drawn top lies 0 to 0.15 m
below the original plane, never above it.

**Collision is today's whatever the lever**: a structure package is drawn
only (`sheet_collision` reads a package only when its role is
`terrain-sheet`; these say `structure`), so the box rules' archive tests,
which read the archive alone, cannot see it. In the client (flown build
`wr6-1-b469ecce`, the packages first in `MERCS_WORLD_ASSETS_DIR`): a Mech
stood over the deck settles at 258.29 m, and one walking circles on the
canyon floor under it stays at the floor, with the same self-test
fingerprints lever off and on. A second build from the recipe draws the
same triangles; the deck's index order differs between two runs.

**What it looks like**: the deck's plates and the underside's ribs read;
the arches' bays hardly do, since the world lights each triangle flat and
a sunk bay keeps its face's shade (only its walls show). A dotted
hairline shows beside an underside member (a sliver, as the hull's; not
traced). The deck still wears the metal image where the road meets it:
swapping its material for the road's asphalt is past what this pass does.
The packages are on the share under
`imports/remake/world/world-remake-7/bridge/pk-t2/packages`.

## The iva bridge's deck gets a slab (2026-12-08, lane deck, wr8)

The owner, checklist 6 (D8): "The main issue is the material for the
bridge's Decking doesn't look at all like decking. I'd like that to be
replaced with a more sensible material that isn't mostly transparent,
otherwise the bridge is ok."

**What the deck was.** Not a material: the archive's deck `S_1IVABG` has no
slab. Its 139 triangles are two box girders (1.35 m wide, 3.44 m tall) and
a lattice of thin diagonal strips in the plane of the girders' tops
(258.29 m, 1.69 m local). Up-facing triangles cover 18 % of the strip
between the girders (lane d-deck: 19 %), so from the seat the canyon shows
through the deck and from below the sky does. `SLMETSPC` is opaque; the
lever's packages of lane bridge followed the archive's plan and had the
same gaps.

**The fill** (`world_structure_detail.py`, `fill_pass`; off unless a recipe
names `fill`). It reads the girders' four side walls from the mesh (outer,
inner, inner, outer), and puts a slab over the inner plan the whole length
of the lattice (-202.56 to 186.11 m): the **top at the lattice's own
plane** (route taken: the lattice's up-facing strips, and the up halves of
its twisted down strips (the original authors some as a bow tie: one
triangle up, one down), are left out of the remake, so nothing lies on the
road and nothing competes with it for the depth; the other route, a slab a
centimetre or two above the strips, was not needed), a 0.25 m thick slab,
its top an image named in the recipe by pixel key, its underside another.
Quads of 16 m along the deck. The lattice's down-facing faces stay, buried
in the slab; the girders and their 0.12 m bevel are as they were (the
girders' inner top edge stays a small chamfer beside the road). Guards in
the pass: the four walls in order, the strips in one plane, the top never
above the collision box's top by more than 2 cm (`lift`, 0 here), the
underside inside the box; the pass's own coverage check and the weld's
area check run as ever. `bridge.json`'s `S_1IVABG` entry takes it and drops
its panel grid; the other three entries are as they were.

**Two takes.** The default is **the mesas' asphalt**, `ASPHALTI`
(`2d565b59...ce17`) at the road's own 16 m a tile on top, `SLMETSPC` at
3 m a tile under: a road bridge between two asphalt roads. The orchestrator
picked it (a road between two roads), not the owner. The second, by a lever
and never a default, `world_detail/bridge_deck_plates.json`: steel deck
plates, `PLATEC5` (an olive framed plate with diagonal grooves, from the
scene's own images, `e41b8110...edfb6`) at 6 x 3 m a plate. No kerb and no
rail (not asked for). Classic refuses remade structures and keeps the
lattice, as before: a question for the owner ("Classic too?").

**What it measured.** The deck's plan between the girders is covered by up-facing surface:
18.1 % in the original, 100.0 % in both takes, all at 1.690 m, the asphalt
the top-most surface everywhere (`deckcheck.py`). 139 triangles become 430
(48 asphalt, 48 under, 4 slab ends, the rest the girders' bevels and
what was). `world-box-check`: within 0.01 m, largest excursion 0.0000 m
(a remake never leaves its box). The same recipe built twice gives the
same bytes (`canonical_order`, below). The tool's Python tests: 7 passed
(one new, for the fill and `canonical_order`).

**`canonical_order`** (a recipe's key, off unless named; the bridge's
defaults name it). Two builds of one recipe were not the same bytes: Blender's
bevel and inset leave the same triangles in another index order and a
texture coordinate a float ulp off. `canonical_glb` rewrites the glb with each
triangle from its smallest corner, the triangles sorted, vertices numbered by
first use, texture coordinates snapped to 1/1024 tile; positions and
normals are untouched.

**Collision is unchanged** (a structure package is drawn only). In the
client (flown build `wr7-1-785c7d49`, the package first in
`MERCS_WORLD_ASSETS_DIR`, both controller levers off): a Mech stood over
the deck's middle settles at 258.29 m, the box top, with or without the
package, and the self-test's fingerprint is `0xe652df50e534176e` both
ways. The log reads 13 packages, 3 placements matched against 12 and 2
without: the deck's one placement a scene.

**The joins.** The deck's top is 258.29 m and the road's 258.38 m, 9 cm
higher at both ends (x 125.5 and -263.17 m): the asphalt meets the road's
snow at a step the snow's own relief hides in the stills. The surface
underfoot is one continuous asphalt; the dark bars across it in the view
along the deck are the bracing frame's shadows (the same in the original's
lattice and in d-deck's trial).

The packages and sheets are on the share under
`imports/remake/world/world-remake-8/deck/` (`pk-asphalt`, `pk-plates`,
`sheets`, `levers.txt`).

### Amendment, 2026-12-10: a bit of snow on the deck (world-remake-10, lane decksnow)

The owner, checklist 8, of the asphalt deck: "we should probably have some
snow on top of the bridge's deck as well, but it's fine as is", and "The
asphalt looks good, but needs a bit of snow on top of it."

**Why geometry and not a picture.** A structure package binds the
mission's images by pixel key and carries none of its own (the client's
`world_assets.rs`, "Wearing the original's images"; under the remade
textures an image is stream T's recipe for its key), so snow cannot be
painted into the asphalt's image without a client change. The road's own
snow is a shader on a sheet's road piece and does not reach a structure.
So the snow is a third material of the deck's package, drawn by the client
as it draws every remade face: no client, shader or launcher code changed,
and nothing a frame but the triangles.

**The fill's `snow`** (`world_structure_detail.py`, `snow_pass`,
`snow_field`, `snow_polygons`; off unless a recipe names it). Faces in the
floor's snow, `IVA1GROU` (`ee889eb7...7c`), 8 m a tile, **1 cm over the
slab's top** (1.70 m local; the pass refuses more than 2 cm over the
collision box's top), traced on a 0.25 m grid by marching squares from a
field of the plan: a bank along each girder (0.25 m plus up to 1.3 m by an
11 m noise, its border pushed in and out 0.4 m by a 0.9 m noise), flecks
whose share falls from 16 % at the girder to 0.4 % in the middle over
1.3 m, a little more between each side's two wheel tracks (the road's own,
4.2 and 6.0 m from the edge) and a tenth as much in the tracks; all of it
bare for the first 2.3 to 4.3 m from each end and full only 15 to 29 m in
(the front wanders by a 13 m noise), so the deck meets the road, whose
snow fades to bare asphalt over its last 25 m, as asphalt. The noise is a
hash of lattice corners: the same bytes twice. It covers **7.4 % of the
deck's top** (88 % of the first half metre at a girder, 0.3 % more than
7 m from one): less than the road carries.

**The package.** `world_detail/bridge_deck_snow.json` (the deck alone,
`bridge.json`'s fill exactly, with the snow): 29,088 triangles (430 and
28,658 of snow), `model.glb` 1.07 MB, built twice to the same bytes;
`world-box-check` within 0.01 m (largest excursion 0.0100 m, the lift). The
tool's tests: 8 passed (one new, `test_fill_snow`). On the share as
`imports/remake/world/world-remake-10/decksnow/pk-snow` with `levers.txt`.

**The default** (his words), outside Classic, by the launcher's roots:
`pk-snow` first in place of `pk-asphalt`. **The way back** is the roots
with `pk-asphalt` first (checklist 8's). Classic keeps the lattice
("Keep classic as it was").

**Checked** (the session's client and the flown `wr9-1-ad7c5a1b`, both
controller levers off; iva3scn1 and iva5scn1; sheets in the share's
`sheets/`). Against `pk-asphalt` every view without the bridge equal to the
byte, the underside equal to the byte, and on the deck only the snow's
pixels moved. No line at either meeting of road and deck (the deck starts
bare); no z-fighting seen in the stills, the farthest 600 m off; a walk of
12 frames 0.3 m apart flips no more pixels than the asphalt deck (14,519
against 14,633 a frame, the falling snow's). A Mech stood over the deck's
middle settles at 258.29 m on both scenes, and on iva3scn1 the self-test's
fingerprint is the same with and without (`0x671fb99051c487cd`). The 3090, the deck in
view, two runs each way: the frame's GPU span 1.453 and 1.339 ms against
1.416 and 1.417, the faces' row 0.211 and 0.200 against 0.206 and 0.197,
the shadow map 0.114 and 0.109 against 0.106 and 0.103: within the runs'
spread but for the shadow map's 0.007 ms.

**Limits.** The snow is opaque: no thin snow, and the wheel tracks show
only as lanes the flecks leave alone. Close up (a few metres over the deck)
it is a flat white shape with 0.25 m facets. The GTX 960 was not timed (a
package, about 29,000 triangles more).

### Amendment, 2026-12-11: snowfall over the asphalt itself (world-remake-12, lane decksnow2)

**His words** (checklist 9, item 8): "S2 result looks pretty good to me,
though could use a bit more snow on top of the asphalt itself rather than
just on the edges (snowfall upon the bridge deck) to match the road." S2 is
the take above (`pk-snow`); he judged it from its sheet (`s2-look-a.jpg`, row
"S2"): none of his runs of 2026-12-10 put `pk-snow` in the roots, and there
is no iva5scn1 run that day.

**Two takes, packages only** (no tool, client or shader change; the fill's
`snow` with new numbers). `world_detail/bridge_deck_snowfall.json`: the
flecks made patches over the whole deck (`flecks` 0.5 at a girder, 0.32 in
the middle; cells 6 m along by 2 m across, elongated as the road's streaks
are; the finer octave 0.3; the wheel tracks 1 m wide keeping a fifth): 106,054
triangles (105,624 of snow, 31.5 % of the top), `model.glb` 2.67 MB.
`bridge_deck_snowfall_joint.json`: the same with the snow reaching the ends
(`ends` 0.3 and 6 m) beside the road's own lever `MERCS_ROAD_SNOW_TUNE=end=6`,
so both snows reach the joint: 110,366 triangles. Both within the collision
box (`world-box-check`, excursion 0.0100 m, the lift). On the share:
`imports/remake/world/world-remake-12/decksnow2/pk-snowfall` and
`pk-snowjoint`, with `levers.txt` (the launcher's lines). **Neither is a
default**: a look he has not seen flies by its folder first in the roots.

**What the geometry cannot do.** The road's snow near the bridge is mostly a
thin grey veil over the asphalt (at most 0.6 of a pixel, ADR 0252) with dark
wheel tracks and white only at its edges; the deck's snow is opaque white. So
the snowfall take reads as white patches on dark asphalt, the same snowfall
as the road only from a distance, and at the joint the two still meet as
asphalt (the road fades out over its last 25 m, the deck starts bare). The
joint take moves the meeting onto snow, and there the road's grey veil meets
the deck's bare asphalt between its patches in a line across the road: it
is shown, not picked. A deck that matched the road at the joint needs the
road's own baked snow over the deck by the client: its asphalt piece taking
the road's bits (a structure's word carries none of the cover's bits, so
`road_word` passes it by), its triangles in the bake, a chart the fragment
can read (the edge's line is the piece's `uv.y * 16`, and the deck's top is
charted from one girder, its triangles spanning girder to girder, so the
package's top would be split on its centre line and charted along and across
as the road is), and the bridge's two road ends left out of the fade. Not
built.

**Checked** (the flown build `wr11-1-2bfa78f4` itself, the launcher's dry-run
environment, both controller levers off). Shading review on iva3scn1 and
iva5scn1: against the deck as flown, 20 of 28 views equal to the byte on each
(overview, material wall, the 16 sweeps and two others), the 8 deck views
differing only where the snow lies; with the joint take the joint views also
show the road's lever. His iva3scn1 flight of 2026-12-10 18:53 (its eye
crosses the whole deck) replayed with `--replay-check` by the build he flew
it on: 140 of 140 checkpoints with the roots as flown, with `pk-snow`, with
each take first. A Mech stood at the joint settles at 258.38 m the same in
every run. The RTX 3090 from the seat at the joint looking along the deck
(900 frames, the GPU's own timers, two runs each; the machine shared): the
frame's span 1.507 and 1.290 ms as flown, 2.228 and 1.617 the snowfall take,
2.257 and 1.249 the joint take; the faces' row 0.298 and 0.273 against 0.401
and 0.332; the shadow map 0.085 and 0.080 against 0.097 and 0.099. The
spread between runs of one take is as large as the difference in the span;
the faces' row (joint take 0.418 and 0.316) and the shadow map (0.100 and
0.100) are above both runs as flown in every run of either take: about 0.03
to 0.1 ms and 0.015 ms.

A walk of 12 frames 0.3 m apart onto the deck's east end (iva3scn1): pixels
flipping back within two frames by more than 40 levels, a mean 11,752 a frame
with the snowfall take against 14,633 as flown (the falling snow's
particles): no shimmer added.

**Not measured.** The GTX 960 (about 106,000 triangles more, opaque, no
shader change).

### Amendment, 2026-12-11: the deck's snow dulled? Not by a package (world-remake-13, lane decksnow3)

**His words** (checklist 10, flown with `wr12-1-f1420375`): of the pick,
line 11.2, "I agree with the pick. It looks good and is ready to go."; item
E12, "Looks good, I'd suggest perhaps dulling the snow on the deck a bit to
match the dulled snow look on the asphalt of the road for consistency,
otherwise, excellent." Neither of his `iva3scn1` runs of 2026-12-11 (21:07,
21:08) has `pk-snowfall` in its roots, and there is no `iva5scn1` run that
day: he judged the pick from the sheets.

**The two snows as the client draws them** (the flown build, the launcher's
dry-run roots, both controller levers off; iva3scn1, two shading views
looking down and west at the same angle, one over the road 50 m east of the
joint, one over the deck's middle). The road's snow, the pixels that change
when it is turned off (`MERCS_ROAD_SNOW_TUNE=edge=0,surface=0`): median RGB
137, 148, 154 (luminance 146), the thin veil over asphalt of 56, 53, 53;
white only at its edges (the brightest quarter 211, 232, 239). The pick's
snow on the deck: median 214, 239, 252 (luminance 235), every patch as
white as the road's edges. So the deck reads about 90 levels brighter than
the road's surface.

**Why a package cannot dull it.** A package binds the mission's image by
pixel key and carries no colour or roughness of its own; the iva missions
bind five images (IVA1GROU, IVA1CLIF, ASPHALTI, SLMETSPC, SSMETSUC), and
the only snow among them is the floor's slope pair, shallow IVA1GROU and
steep IVA1CLIF. A face keyed to either takes the slope material and the
terrain variety (the client's log: "slope material: IVA1CLIF key ... ->
shallow IVA1GROU / steep IVA1CLIF"), and a flat deck is shallow. So the
take `world_detail/bridge_deck_snowfall_dull.json` (the pick with IVA1CLIF,
its geometry the pick's to the byte) draws every view equal to the pick to
the byte (42 of 42). The ice's sheen is not what whitens it either: the
pick with `MERCS_ICE_SHEEN=off` is equal to the byte too (30 of 30).

**The one other package take, a probe** (`bridge_deck_snowfall_grey.json`,
`pk-snowfall-grey`): the snow keyed to an image no iva mission binds
(WOU1GRO3), so the client binds no image and draws it flat in its fallback
grey (`world_assets.rs`, a keyed material with no image and no surface
words takes 128, 128, 128). It draws 116, 125, 126 (luminance 123): near the
road's tone, but flat, with no grain, and close up it reads as grey paint.
It relies on a fallback, so it is a look to judge by its folder, never a
default.

**What matching needs** (not built, a client change): the deck's snow
faces drawn with the road's own snow mix (its albedo over the asphalt by a
weight of at most 0.6), or a package material's tint honoured on a
structure, or a structure's face kept out of the slope pair so the steep
image draws. The pick stays as it is; `roots-default.txt` on the share
(`imports/remake/world/world-remake-13/decksnow3/`) gives the launcher's
roots with the pick first, the line of `Fly-Fleet.ps1` it goes before, and
the census: the deck (S_1IVABG) is placed in iva3scn1 and iva5scn1 alone.

**Checked.** Every take is the pick's geometry to the byte (the GLB's binary
chunk equal; `world-box-check` within 0.01 m). Shading review against the
deck as flown: the 20 views that do not show the deck equal to the byte,
with the pick and the grey probe on both scenes and the IVA1CLIF take on
iva3scn1 (its iva5scn1 frames not made: it draws as the pick). From the
seat at the joint the grey probe reads as dull grey patches, the pick as
white ones (`seat-iva3-iva5.jpg` on the share). A Mech at
the joint settles at 258.38 m in every run. A walk of 12 frames 0.3 m
apart: flip-backs over 40 levels a frame 14,529 as flown, 11,648 the pick,
12,058 the grey probe: no shimmer added. His iva3scn1 flight of
2026-12-10 18:53 (its eye crosses the whole deck), replayed with
`--replay-check` by the build he flew it on: 140 of 140 checkpoints with the
IVA1CLIF take first (the deck loaded from it) and 140 of 140 with the roots
as flown; the grey probe's geometry is the same bytes and was not replayed.

**The GTX 960** (the R2, the flown client, the seat at the joint looking
west along the deck, 1920 x 1080, 20 s, the GPU's own timers, the runs in
the order as flown, pick, IVA1CLIF, IVA1CLIF, pick, as flown; the scene's
13 packages loaded in each). The GPU's work in a frame (the frame's span
less the gaps between submissions): 6.664 and 6.655 ms as flown, 7.055 and
7.071 with the pick, 7.061 and 7.057 with the IVA1CLIF take. The snow costs
about 0.40 ms there (spread between runs 0.016 ms at most): the world's fans
3.11 to 3.27 ms, the shadow map 0.49 to 0.65, the faces' depth first 0.07
to 0.15.

### Amendment, 2026-12-12: the deck's snow dulled by a tint (world-remake-13, lane decksnow4)

**The client change** (of the three above, the smallest): a package
material's albedo tint (ADR 0049, amended 2026-12-12). A GLB material's
`extras.albedo_tint` makes the Enhanced client draw that material's faces
with a copy of their image whose remade texture is the image's own recipe,
its albedo multiplied by the tint in linear light, with no slope pair. No
shader changes; a package without the field draws as before. The detail
pass's snow takes it as `fill.snow.tint`.

**The takes** (`world_detail/bridge_deck_snowfall_dull2.json`, tint 0.62,
and `bridge_deck_snowfall_dull2_full.json`, tint 0.36): the pick's geometry
to the byte (the GLB's binary chunk equal), the snow's slot renamed
`<key>.tint`. On the share as `pk-snowfall-dull2` and
`pk-snowfall-dull2-full` (`imports/remake/world/world-remake-13/decksnow4/`).
The deck's snow in the frame (iva3scn1, the view over the deck's middle,
the pixels that differ from the deck as flown): the pick 214, 239, 252; the
copy untinted 215, 240, 252 (the slope pair's loss alone moves it by a
level); tint 0.62 174, 194, 204; tint 0.36 136, 153, 161, against the
road's 137, 148, 154. The full match keeps the snow's grain but reads as
grey-blue slush beside the white land round the bridge, so the half-way
take is the default proposed ("a bit" was his word), the full one a lever.

**Checked.** The client of this change with the roots as flown draws every
shading-review view equal to the flown build's to the byte: iva3scn1 30 of
30, iva5scn1 30 of 30, gra1scn1 20 of 20. With a tinted take the 20 views
that do not show the deck equal the pick's to the byte (iva3scn1). The GTX
960 (the seat at the joint looking west, 1920 x 1080, 20 s, the GPU's own
timers, two runs each): GPU work as flown 6.654 and 6.655 ms, this client
with no snow 6.649 and 6.670, the pick 7.080 and 7.057, a tinted take 7.052
and 7.073: the tint costs nothing, the snow about 0.40 ms. The tinted
albedo is made from the recipe once (7.7 s at the first load on the 960,
100 MB into the texture cache), read after.

**Not done.** The snow out of the shadow map and the depth pre-pass: the
mesh path draws a placement's pieces of one word as one depth and shadow
record, so leaving the snow out needs a record of its own; not built. The
seat and looking-down frames, the replay of his flight, the Mech at the
joint and the client's whole suite were not run for the takes (the GPU lock
was held by other lanes for most of the session).
