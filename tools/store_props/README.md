# Store prop material pipeline

Run from the repository root with Python and NumPy:

```powershell
python tools/store_props/build.py
python tools/store_props/build.py --check
python tools/store_props/validate.py
cargo build --release -p mercs-client
```

Source: the five owner-authored GLBs directly under `assets/store-assets`.
Material palette: `assets/store-assets/materials.json`.
Current finish: one temporary dark satin material across every face.
The source exports are only read. They are never overwritten by this pipeline.

Outputs:

- `assets/store-assets/coloured/*.glb`: review/editable material derivatives.
- `assets/store-assets/runtime/*.spm`: the native Store's embedded meshes.
- `assets/store-assets/runtime/manifest.json`: source hashes, source/derived
  counts, material face counts and native hashes.

The build reads one static triangle primitive with float positions/normals/UVs,
unsigned indices and an embedded buffer. It honours the exported root quaternion;
other transforms, hierarchies, animation and unsupported extensions are refused.
This is an authoring converter for these five props, not a general scene importer.
The native viewer preserves the baked Y-up orientation for ballistic, missile,
ammunition and equipment. Energy alone undoes the exported X turn to keep its
leads upright, as in SLASER. See the local original reference pack at
`asset-cache/store-asset-references/START-HERE.png`.

The temporary finish retains the original vertex/triangle topology, bounds and UVs.
`validate.py` independently checks surface area, bounds, UV range, normal lengths,
indices and source hashes. No material-region splitting or texture baking remains.

The owner will supply a proper material pass later. This temporary converter does
not yet import authored multi-material/texture GLBs; update the importer for those
exports before regeneration. It refuses a source with authored materials rather
than replacing that work with the temporary finish. Original sources are never
written; the `coloured/` name is retained for the dark review derivatives.

SPM1 is little endian: magic `SPM1`, u32 vertex/triangle/material counts, RGBA8
palette, vertex records of eight f32 values (position, normal, UV), and triangle
records of four u32 values (three vertex indices, material index). The client
validates exact length, bounded counts, finite coordinates and all indices before
rendering. It uses the existing software device and Gouraud path into a cached
transparent UI texture, shared by hardware/software shell presentation. No renderer
or simulation crate knows this format. There is no runtime Python/Blender dependency.

GLB material factors follow the
[Khronos glTF 2.0 specification](https://registry.khronos.org/glTF/specs/2.0/glTF-2.0.html):
base colour is linear in the GLB. Palette/native display colours are sRGB. Metallic
and roughness values are supplied for GLB viewers; the native first pass uses colour
and authored vertex-normal lighting, not a new PBR renderer. No archive textures
are embedded in either derivative.
