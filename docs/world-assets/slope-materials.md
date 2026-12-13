# Steep materials: G4b review candidates

Owner D13 requests a distinct steep surface, including maps without a named
rock image. D5 preserves the steep walls and collision. These selections and
scales are presentation candidates, pending the owner's flight.

The explicit source/shallow/steep table is `crates/mercs-client/src/slope_materials.rs`.
It uses the G1 floor/sheet image identities in `mercs-terrain/data/ground-classes.csv`.
A texture without a table entry receives no guessed fallback. Each paired
material logs its source identity, both recipes and rationale at preparation;
ready messages confirm that both sets of maps were generated or read.

- SIG ground and cliff use SIG1GROU / SIG1CLIF.
- Luthien valley uses its own LUT3 soil with DOW1GRO2 as an explicit dark grey
  stone candidate. This is an art choice using an existing recipe, not a claim
  that Luthien carries the DOW image. The owner's non-volcanic burnt-forest
  direction and the valley reference are in `docs/design/world-lore.md`.
- GRASS00 cities use GRASS00 / MOU1GRO3, a neutral grey exposed-stone candidate.
  The shared image intentionally shares that candidate across the cities.
- Other rows use named local ground/rock pairs when available, or explicitly
  listed candidate stone recipes. The table records which is which. RUBBLE and
  paved surfaces do not inherit a universal rock choice.

`MERCS_SLOPE_MATERIALS=off` restores the pre-G4b texture material path, including
G4's existing bound-image ground blend. With it on (the default for remade
texture jobs), paired maps are budgeted together. Original textures, nearest
filtering and the CPU world diagnostic retain their existing material path.
Archive actors retain their original albedo under the accepted A3 policy.

`MERCS_RELIEF_STEEP=5,12` remains the old review candidate, not newly approved.

**Two bands** (T5, the owner's terrain census decision 5, 2026-10-13): the
relief ground drawn in the floor's place takes its own band
(`slope_materials::RELIEF_BANDS`, `MERCS_RELIEF_STEEP`), and the archive's faces
and the authored and remade sheets theirs (`slope_materials::SHEET_BANDS`,
`MERCS_SHEET_STEEP`), each `map` or `<from>,<to>`. Both tables are the per-pair
band below today, so at the default every frame draws as before; Q25's variants
move the relief ground's alone. Before T5 `MERCS_RELIEF_STEEP` moved both, and
the measurements below, which moved it on Luthien, moved the archive faces with
it: repeat them with `MERCS_SHEET_STEEP`.

**A pair's own band** (N09, the owner's B2: "on LUT it might be too aggressive,
looks about right on SIG2"). `slope_materials::BANDS` gives a pair its own band
by its shallow material. `MERCS_RELIEF_STEEP=map`, the launchers' default, takes
those rows; a band the lever names overrides every pair. Luthien's LUT1GRO1,
LUT3GRO1 and LUT3GRO3 take 15-30°; every other pair keeps 5-12, SIG2's included.
Measured with `--probe shading-review lut4scn1` and `MERCS_SHADING_DEBUG=mask`
(world pixels; the archive's geometry, relief 1; relief off gives the same
shares):

| band | full steep | blend | none |
| --- | --- | --- | --- |
| 5-12 (before) | 34-61% | 9-32% | 29-33% |
| 10-20 | 14-16% | 19-48% | 38-65% |
| **15-30** | **9-12%** | **5-9%** | **81-84%** |
| 20-35 | 5-9% | 4-7% | 86-89% |

(overview, along-left and along-right views; the review's close "material wall"
is archive faces leaning 20-30°, full steep under 5-12 and 10-20, in the blend under
15-30). The Luthien valley's archive faces lean more than 12° by design, so
under 5-12 most of the valley floor was drawn as the stone. Candidates, not
recovered: the owner chooses in flight.
The blend uses smoothstep over `1 - abs(normal.y)`, before the material's bump
normal. `MERCS_SLOPE_REPEAT=16` is metres per paired-material repeat, independently
reviewable between 1 and 256 metres. The world and ground share one triplanar
sampler: vertical walls retain finite texel density; projection blends do not
move vertices. The eye's phase is reduced in f64 before uploading, avoiding
camera-relative texture swimming. Shallow terrain uses the horizontal world
projection at that same repeat; steep faces use the triplanar projection.
W3u's UV asset data stays intact and is used by the option-off control. This does not
promise that a repeating material pattern is invisible.

The initial relief tile region, including the whole prefetch list, is prepared
at mission load. Later travel beyond it still fills the bounded cache. This
is not an attempt to prebuild an infinite camera-following floor. The new
numerical test requires the first selected view to generate no further CPU
tiles and compares its heights against the unchanged source function.

No simulation height, triangle position, cliff, collision digest or recording
rule changes. L1's SceneLight and distinct flat-ground light law remain.
No new original-binary behavior is claimed by these Enhanced material choices.

The launcher's `-SlopeMaterials`, `-SlopeBand`, `-SlopeRepeat`, `-SheetNormals`
and `-ProbeName ground-review` pin the controls in each launch manifest.
The ground review records camera positions and includes the steepest relief,
sheet border, road and structure views when that map has them. Actual checks,
render evidence and outstanding acceptance are listed in the G4b worker report.

Remade sheet shading reads GLB normals, including W3u packages without LoD
sidecars. Coarse levels derive welded area-weighted normals without moving any
vertices; source/endpoint normal arrays match at each LoD boundary.
`MERCS_SHEET_NORMALS=flat` restores flat shading. Nearest Classic and original
sheets retain flat normals. Shared backdrop material keys are explicitly
excluded from pairing, preserving the sky's separate material treatment.

## A second shallow material (N12 pilot, off by default)

`MERCS_MATERIAL_BLEND=landform|noise|mask` blends a second seamless material
into a pair's shallow layer where `crate::resident_world::material_blend::PAIRS`
has a row. The pilot has one: SIG1GROU (laterite) with ROG1GRO3 (red-brown
gravel), so it reaches the SIG maps' floor, relief ground and the sheets that
share the pair. The steep band, its rock and every other pair are unchanged;
the steep rock is blended over the result exactly as before. The weights are a
world-space mask (512 texels over 12.8 km about the flight's start), so the
floor, the relief ground's levels and a sheet's levels all read the same weight
at a point. ADR 0047's N12 decision gives the reasons and the levers.

## The relief ground at any strength, seams and per-scene rows (T6)

- **Strength 20 textured as strength 5.** The relief ground's steep weight
  reads its slope times `5 / strength` past strength 5
  (`resident_world::terrain_texturing`, `MERCS_RELIEF_TEXTURING=<strength>|relief`),
  so the hills and the rise take the rock only where they would at strength
  5; the light keeps the real slope.
- **No swap at a face's edge.** An archive face's steepness blends over 5 m
  at each edge toward the edge's, the mean of the faces that meet there
  (`hardware/slope_seams.rs`, `MERCS_SLOPE_SEAM=hard` for each face's own).
  Sheets and the relief ground already blended across their triangles.
- **Per-scene relief rows** (`SCENE_RELIEF_BANDS`): `MCC1GROU` per Proserpina
  scene and `GRASS00` per Galedon V and Pitkin scene, each today's 5-12
  until the owner's terrain session picks; checked before the pair's row,
  after `MERCS_RELIEF_STEEP`.

ADR 0048 section 13 has the diagnosis, the measured cost and the census over
all 59 maps.
