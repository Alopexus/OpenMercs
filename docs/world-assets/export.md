# The world's own assets: out to Blender and back (W2)

Stream W's way out of the archive (design plan,
*W2*). Any world block exports as one glTF file. Read back, it is the
archive's own mesh again, field for field and pixel for pixel. Through
Blender and back, every triangle returns where it was. The tools are three
`mercs-remake` commands and one headless Blender script. All of it was
measured on 2026-10-03 against the reference archive (SHA-256
`1F4410C0…178985`).

```text
mercs-remake world-export <MW2.PRJ> <new dir> (<block>... | --all) [--scene <scene>]
mercs-remake world-roundtrip <MW2.PRJ> <new dir> [--per-group 4] [--panel 384] [--only <scene>]
blender -b --factory-startup --python tools/remake/world_block_roundtrip.py -- <glb or folder> <new dir> [--blend]
mercs-remake world-compare <exported glb or folder> <returned glb or folder> [--csv <file>]
```

A block is one `POLY` resource, named by its symbol (any case) or its
geometry identifier, as the census counts it (`census.md`). Every output
folder must not exist yet.

## The file

```text
<POLY name>              root: scale 0.01, extras: what the census knows
├── b00.<block name>     one node per format block, in the resource's order
├── b01.<block name>     every chain alternative and every wreck part
├── collision.box        when any placement kind collides
└── collision.triangles  when a placement is kind 5 (a sheet) or 2/7 (a face set)
```

- **Axes.** The archive's own placement basis (`SCENE_BASIS`): `x` right,
  `y` up, and `z` the authored `z` negated. That basis is right-handed with
  `y` up, which is what glTF is, so nothing is mirrored or turned. In
  Blender the authored front is `+y` and up is `+z`.
- **Units.** The mesh data is in archive units, so every coordinate is the
  archive's own number. The root's scale of 0.01 gives a viewer, or
  Blender, metres. The geometry is the resource's own at build scale one;
  the root's `build_scales` lists the scales its placements use.
- **Faces.** Each archive face (a convex fan of up to seven corners) is
  written as its own fan, and each corner is its own vertex. Three custom
  attributes carry what glTF has no slot for:
  - `_VERTEX`: the vertex index;
  - `_FACE`: the face index, which keeps the face order that decides depth
    ties;
  - `_TEXEL`: the raw texel pair.

  A vertex no face uses goes in a `POINTS` primitive, because the box is
  measured over every vertex. `TEXCOORD_0` is for display. It is the
  game's own normalisation for the face's image (`normalise_face`,
  including the keyed images' per-polygon `v` rebasing), so a texture sits
  in Blender as it does in the game.
- **Materials.** There is one material per surface word, named
  `sw<word in 4 hex digits>.<CEL name>`, or `.flat` for a face that binds no
  image. The images are those of the scene in the root's `scene`: the first
  mission scene that places the block, or `--scene`. They are embedded as
  PNG with nearest sampling and repeat wrap. An image whose alpha means
  nothing (mode word 0) is written opaque. A flat face's colour labels its
  word only; the client colours flat faces by class.
- **Collision.** The node kind selects the collider (`mercs_app::world`):
  - kinds 0 and 1: the box;
  - kind 5: the sheet's triangles, under the box as its broad phase;
  - kinds 2 and 7: the face set's triangles;
  - kind 4: nothing.

  The box is the axis-aligned box over every vertex of the drawn blocks
  (the nearest alternative and every part). The triangles are the drawn
  blocks' triangles, each with its own three vertices. Both are in model
  space at build scale one.
- **Extras.**
  - Each block node carries its index, name, chain key, linkage, vertex
    count, and `drawn` (true for the alternative and the parts the world
    draws).
  - The root carries the role, the kinds, the colliders, the build scales,
    the drawn extent, the scene, the census's counts and the archive's hash.
  - Since W3 it also carries `geometry_key`, the hash of the resource's
    decoded geometry that a remade package is filed under
    (`world_export::geometry_key`; [detail.md](detail.md), *The key*).
    Files written before it (W2's runs on the share) have none, and
    `world-box-check` refuses them rather than match by name.

## The proofs

**The archive and back, every block.** `world-roundtrip` exports each of
the census's 1,030 blocks and reads the file back into the archive's mesh
form. Then it checks three things:

1. **The mesh, field by field.** That covers vertices, texels, faces, the
   face order, triangles, the loader's normal corners, chain keys and
   linkage. It also checks the images texel by texel, and the collision box
   and triangles against those measured from the archive.
2. **The drawing.** It draws both meshes through the mission's own CPU
   stage (`raster::draw_faces_reach`, which is `submit::Stage` over the
   software device) from four cameras, and counts the pixels whose RGB
   differs:
   - flat albedo, three-quarter and plan, as the census draws;
   - lit with back faces culled, in perspective from behind;
   - lit with back faces culled, orthographic from below.
3. **A control that must differ.** It draws the read-back mesh again,
   moved 2% of its size along `x`.

**Result: 1,030 of 1,030 exact in all three checks, and every control
differs.** The exceptions are `DUMMY` and `STAR`, which draw no triangle,
so their control has nothing to move. No face names a vertex its block
lacks, so the export drops nothing. The run takes 13 seconds.

**Blender and back.** `world_block_roundtrip.py` imports each file into an
empty scene and checks the axes and the scale against the file's own JSON:
the root's scale is 0.01, and the drawn blocks' box in metres has the
authored `z` on Blender's `-y`. A control file with `y` and `z` swapped in
its recorded extent is refused, with exit 1. The script then exports the
scene back: y-up, positions only, extras, custom attributes and loose
vertices kept. `world-compare` compares the two files per face: every
triangle by position and winding, bit for bit, and its material, never by
vertex count. It also tries to read the returned file back as the
archive's mesh.

**Result: all 1,030 blocks through Blender 5.2.1 and back are identical per
face (102,626 triangles).** All 1,030 also read back exactly as the
archive's mesh, including the images and the collision. A control
comparing one structure against another fails, as it must, with exit 1.

**One fault, found and fixed.** The archive makes some faces two-sided by
authoring the same three vertices in both windings (`tl1wreka`,
`tl1solaa`). Blender's importer keeps one face per vertex set. While
`collision.triangles` shared its vertices, one triangle of each such pair
was lost (1,028 of 1,030 files identical). The faces of the blocks
themselves were never affected, because their corners were already
unshared. A detail pass that welds vertices (*Merge by Distance*, or the
importer's *Merge Vertices*) will hit the same rule on the blocks.

## On the share

`imports/remake/world/w2/`:

| Folder | What it holds |
| --- | --- |
| `roundtrip-2026-10-03c/` | `roundtrip.csv` (one row per block: counts, the three checks, pixels differing per view, the control), `summary.json`, `run.log`. `glb/<group>/` holds 32 sample files: four per group spread through the worklist, plus the largest sheet, `tl1sigcf`. `sheets/<group>/` holds their comparison sheets: the archive, the round trip, the difference in magenta and the control in orange. |
| `blender-2026-10-03c/` | Those 32 through Blender: the returned `.glb`, the `.blend` a detail pass starts from, `compare.csv`, and the logs, `control.log` included. |
| `export-all-2026-10-03c/` | Every block, `<group>/<id>-<name>.glb`, and `export.json` (35 MB). |
| `blender-all-2026-10-03c/` | All of them through Blender, and `compare.csv`. |

## For W3

- **Start from** `export-all-2026-10-03c/<group>/<id>-<name>.glb`. Re-export
  with `--scene` for a block whose images follow the scene (60 terrain
  sheets: `census.md`, *Findings*).
- **Import** with `world_block_roundtrip.py --blend` for a `.blend`. Or
  import by hand with Blender's defaults: the root empty holds the 0.01, and
  the mesh is in archive units under it. Edit the `drawn` blocks; the other
  chain alternatives are the far levels of detail.
- **Collision is the limit for structures.** Keep a structure's detail
  inside `collision.box`. Leave `collision.box` and `collision.triangles`
  as they are: they are the original's, and stream W keeps them (W5).
- **To check a return**, run `mercs-remake world-compare` against the
  export, and review a Blender export against `blender-all-…`. A detail
  pass changes the triangles on purpose, so the per-face comparison is the
  instrument for what should *not* have moved: the collision nodes and any
  block left alone.
