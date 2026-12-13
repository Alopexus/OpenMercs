# Store display props

Owner-supplied GLBs, completed 2026-09-14 from the original Store equipment-video
references. Keep these source exports intact; author materials or runtime conversions
as separate derivatives until reviewed.

| File | Display family | Triangles |
| --- | --- | ---: |
| `01-laser.glb` | Energy weapons | 29,958 |
| `02-ballistic.glb` | Ballistic weapons | 28,788 |
| `03-missile.glb` | Missile weapons | 29,834 |
| `04-ammunition.glb` | Ammunition display | 28,664 |
| `05-equipment.glb` | Equipment display | 28,870 |

Inspection: each GLB contains a single static mesh/node, triangle indices,
positions, normals and UV coordinates. No materials, textures or named component
groups are present. Source coordinates are consistently centred at approximately
unit scale; camera framing should use each prop's complete bounds, including the
energy display's thin upper details.

## Temporary dark finish and reference orientation

The owner deferred the section recolours for a proper authored material pass.
All five props now use a uniform dark satin finish with vertex-normal lighting.
No game texture is applied. `coloured/` contains separate dark GLB derivatives;
`runtime/` contains the native meshes and source-hash manifest. The source GLBs
above remain unchanged, including their original topology and UVs.

The native display follows the original Store references: ballistic magazine
upright above its barrel, ammunition rack upright, equipment cylinders vertical,
and energy leads above the barrel. The exported node rotation is honoured for
four families; energy requires its own X orientation correction. Opening sides
follow the principal clips. See `asset-cache/store-asset-references/START-HERE.png`.

Displays automatically turn around the vertical axis in 4.26 seconds, the original
principal clips' 60-frame duration. Drag temporarily holds rotation for 1.25 seconds;
PAUSE/ROTATE controls it explicitly. RESET VIEW restores the automatic opening pose.
The projection fits a complete turn, so scale and centre do not change with yaw.

These remain five family display props, independent of stock/repair transactions,
MechLab drafts and mission geometry. The model cache and resident preview texture
are reused while animation updates the image.

The owner will supply materials for reimport later. The temporary converter refuses
material-authored sources until that import path is updated; it must not overwrite
those materials with this placeholder. See [the pipeline](../../tools/store_props/README.md)
and review notes.
