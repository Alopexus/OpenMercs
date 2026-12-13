# W3u: UV-only world packages

The stage-B pass changes the texture coordinates of the existing W3 batch:
`sig2scn1`'s nine carved sheets and ten structures/wrecks. It adds no asset
for an unseen map. Owner D5 retains the steep walls: no vertex moves, no
smoothing, no border adjustment, no collision simplification. Owner asset
approval remains pending.

## Reproduce

From the W3u worktree in PowerShell:

```powershell
& tools/remake/Build-WorldUV.ps1 -Output <worktrees>/scratch-w3u/NEW-RUN
```

The default sources are the retained W3 and W3s package directories on
`<imports-share>/remake/world/`. Override
`-SheetSource` and `-StructureSource` to use other copies of those packages.
The output must not exist. It contains `packages/` (the combined loader
root), `manifest.json`, per-package generator reports and logs. This does
not install or overwrite packages. Publishing to the share remains a
coordinator action; this worker writes local evidence only.

The driver uses a fresh, headless Blender 5.2 process per package, two CPU
threads, a 1,200-second process timeout and at least 12 GiB of commit
headroom before every launch. It does not connect to the user's Blender.
Run no overlapping W3u batch/review processes. The generator and review
script are committed before use; no Cargo build is needed for this pass.

## Unwrap policy

Sheets get angle-based charts in Blender. Existing topological boundaries,
55-degree creases and 64-metre spatial cells provide seams. Each chart's
vertical direction follows elevation (horizontal charts follow a planar
axis); its UV area is scaled to a 16-metre texture repeat. The CLI exposes
`--tile-metres` for visual review. Tileable rock intentionally repeats
outside 0..1; atlas occupancy is not the right coverage measure here.

The initial pilot used unbounded charts and reduced angular distortion but
still stretched local texture density. Its real-material render caught the
failure. Spatial bounds fixed it: the corrected TL1SIGCC pilot reduces
95th-percentile anisotropy from 16.76 to 1.026 and median local repeat from
140.2 m to 16.0 m. The original 64-pixel cliff image visibly repeats at the
new scale; that material limitation is not an approved final appearance.

Structures preserve existing facade/window/door mappings. Only collapsed
UVs, or triangles smaller than one square metre with anisotropy above 20,
receive a local metric chart. This targets the new reveals, trims and
bevels without re-laying a meaningful facade. Their chart centres retain
the prior material region. The generator reports how many faces changed.

## Geometry and replay contract

Blender computes UVs on a temporary mesh. It never exports the delivery
mesh. The writer copies the original GLB attributes and creates a vertex
only when a UV seam needs distinct corner coordinates. Node transforms,
material bindings, primitive order, triangle order, winding and every
triangle position's float32 bits remain unchanged. The writer compares
those ordered bytes before writing and reloads the result to check again.

The collision digest is W5's `OpenMercs sheet collision v1` SHA-256 over
ordered triangle corner positions per block, with the loader's float64
zero-area filter. It excludes UVs and vertex-array numbering. Therefore
UV seam duplication changes the GLB file hash, but does not change the
collision digest or invalidate a sheet recording. Old packages remain
available for old visual comparisons. `manifest.json` records both file
hashes, both collision digests, exact source/output paths, density and
anisotropy quantiles, collapsed UV counts and UV area per primitive.

The five Python tests exercise a real seam split, round-trip GLB load,
winding/position-bit tampering, preserved facade coordinates, collapsed
reveal repair and a known analytical stretch. They require NumPy:

```powershell
python tools/remake/test_world_uv_unwrap.py
```

## Loaded-package visual review

```powershell
& 'C:/Program Files/Git/usr/bin/timeout.exe' 1200 `
  'C:/Program Files/Blender Foundation/Blender 5.2/blender.exe' `
  -b --factory-startup -t 2 --python tools/remake/world_uv_review.py -- `
  OLD-PACKAGE NEW-PACKAGE ORIGINAL-EXPORT.glb NEW-REVIEW-DIRECTORY
```

The review imports the actual old/new delivery GLBs, binds the player's
original images from the original export by pixel key, and renders paired
material/checker images at identical overview/close cameras and exposure.
CPU Cycles uses 32 samples and two threads. The original images are local
review evidence only; packages carry no images. Review folders preserve
camera/provenance JSON and eight PNGs. Coordinate and geometry assertions
are acceptance checks; final in-flight appearance remains for the owner.

The runtime lever is the existing `MERCS_WORLD_ASSETS_DIR` pointed at the
new combined `packages` root, with `MERCS_WORLD_ASSETS=remade`. Ground
relief must be on to draw carved sheets under the existing default policy.
Use the coordinator's validated `Launch-WorldReview.ps1`, pin all other
levers and prove package activation. The explicit CPU renderer diagnostic
still draws archive world geometry. This task changes no Rust/runtime,
Classic function, dependency or Cargo lock file.

## Stage-B acceptance evidence (2026-10-04)

Final local packages: `<worktrees>/scratch-w3u/batch-02/packages`.
The sibling `manifest.json` names all 19 packages, source/delivery SHA-256,
unchanged W5 digests, exact paths and UV metrics. Generator code is 13e97469;
the later audit/review helpers do not change the meshes. There are 1,454,993
triangles before and after. File storage grows from 40.32 to 89.22 MiB because
the conservative GLB writer retains old unreferenced buffers; this is not a
frame-time measurement. Later repacking can drop those buffers separately.

- All 19 reload audits pass: ordered triangle positions, normals, material
  bindings, transforms and collision digests unchanged.
- 50,480 unaffected structure triangles retain their UV bits exactly.
  23,477 triangles receive repairs. Collapsed UV triangles fall from 18,758
  to 6, retained on tiny slivers when a float32 repair would worsen them
  (S_1BSTWA: 1; SCBMHGRC: 1; SCDBASEZ: 3; SCDBSWLB: 1).
- All nine sheets have 95th-percentile anisotropy 1.026–1.051, no collapsed
  UVs, and local repeat quantiles approximately 15.3–17.5m around the 16m target.
- `world-sheet-check`: 9/9 placements meet relief, zero floor gap at strength 1
  and the cap, borders within 0.0002 m; the no-mask control finds at least 4.19 m.
- `world-box-check`: 10/10 structures/wrecks within 0.01 m, zero unmatched.
- Five focused Python tests pass. No Rust/runtime/dependency changes.
- Sixteen actual-client selftests pass using frozen `head-wave3b-batch1.exe`
  (code e383916b): old/new × CPU/GPU × Classic/Enhanced × relief off/on,
  13 frames each, explicit package roots and Catapult activation. Enhanced
  GPU loads all requested remade 1024 world materials, zero actor albedos.
  Classic/CPU retain original materials by their existing diagnostic policy.
- Every CPU pair is RGB-identical (52 paired frames). GPU pairs differ as
  required: Enhanced off 3,595/on 1,019,689 pixels; Classic off 2,733/on 1,035,989.
  Material/checker PNGs and actual-client chase frames were visually inspected.

Evidence folders under `scratch-w3u`: `checks-02` (CSV, logs, independent
package audit), `pilot-review-02` (corrected cliff material/checker pairs),
`structure-review-02` (loaded S_1BSTWA before/after), `client-review-02`
(all launches, logs, frames and `rgb-comparison.json`). Earlier pilots and
source packages remain intact. Minimum batch launch headroom 15.47 GiB;
observed facade-review Blender peak working set 0.78 GiB, two CPU threads.
No live Blender, share writes, Cargo builds or performance captures were used.

Full workspace/clippy/archive/standard replay/fight/soak acceptance remains
the coordinator's stage-B gate, using final integrated code. This worker's
checks are asset-focused and do not claim those suites ran on this branch.

Final follow-up: all four actual-client probe combinations (CPU/GPU,
relief off/on) passed. The original W5 standard-run sheet recording replays
all 70 checkpoints using the final UV packages, proving runtime digest
compatibility. See `scratch-w3u/probes-02` and
`checks-02/w5-old-recording-replay.log`. GPU slot released to V5; no worker
process remains. Full structured handoff: earlier test records.
