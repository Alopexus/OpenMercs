# ADR 0211: A sheet made anew sits in the ground's cover

- Status: **Proposed**, 2026-11-21, lane out1-surface (`fleet/out1-surface`, from
  `fleet/out1-world`). **A preview: unflown, off by default.** Enhanced's drawing only: no
  `mercs-sim` change, no `Rules` field, no `RULE`, no protocol change. Classic draws no
  remade sheet and none of this.
- The owner (2026-11-21, to the out1-world session): the geometry first, "the surface (the
  cover on sheets, rock to grass by slope) as step two" once he has approved the shapes. This
  is step two built as an option he can fly beside the shapes.
- Related: [ADR 0049](0049-world-assets-remade.md) sections 5 to 7 and *out1-world*;
  [ADR 0209](0209-the-ground-grows-its-cover.md), whose *Consequences* names this gap ("The
  relief ground alone takes the layer [...] if out1's remade mountains are sheets with cover
  on them, the sheets' shader needs the same read");
  [terrain-anew.md](../world-assets/terrain-anew.md), *The surface*;
  [slope-materials.md](../world-assets/slope-materials.md).

## In short

Three things, each small:

1. **A package may name its own steep band.** `remake.json`'s `slope_band_degrees`
   (`[from, to]`, degrees) is taken for that package's sheets in place of the table's row.
   Not behind the lever: a package without the field draws as before.
2. **The ground's layer on a sheet**, behind `MERCS_SHEET_COVER=on`. A sheet whose image is
   the floor's own (the out maps' craters, `OUT1GROU`) draws its shallow layer through ADR
   0209's ground layer: the bare earth, the cover's colour, the wear, read from the same
   field at the same world position by the relief ground's own lines. A crater reads as
   ground that rises. Its steep rock stays.
3. **The foot eased in**, behind the same lever. Any other remade sheet (the out maps'
   mountains, `OUT1CLIF`) eases, over the first 2.5 m above the floor's plane, to the
   floor's colour under that layer, so no outline shows at a mountain's foot.

With the lever unset and no package naming a band, the world's shader is the text it was to
the byte, its frame block and its group's layout with it.

## Context

What the out1-world stills show (`<lane-scratch>\out1-world\sheets-4\`):

- A sheet's material is chosen by slope through its image's band, 5 to 12 degrees on the out
  maps (`slope_materials::BANDS`). A crater's apron leans 8 to 15 degrees, so a crater made
  anew is a stone disc. `MERCS_SHEET_STEEP=18,32` draws it as a grass ring, but that is a
  lever, and one band for every sheet of the scene.
- The ground round a sheet is ADR 0209's: earth between cover. A sheet's own shallow
  material is the plain image, so every crater is a pale green disc on sandy ground and a
  mountain's foot a brown edge against it.

What the code says:

- **The band is the image's, not the sheet's.** It rides in the material's uniform
  (`material.slope.xy`), and one image dresses every sheet, structure and archive face that
  shows it. A package's band cannot ride there.
- **A remade sheet's draw already carries a word** (`Draw.gate.w`, M9's variety word, 0 to
  3), and a draw is one run of one placement.
- **The world's shader is built with each mission's world** (`upload_world_within`).
- **Both kinds of sheet are paired.** The craters' image is the floor's, `OUT1GROU` (steep
  `MOU1GRO3`). The mountains' image, `OUT1CLIF`, has no row of its own in
  `slope_materials::CHOICES` but is found by its pixels as `MED1GRO1` (steep `MCC1ROCK`;
  the run's log, `slope material:`), so a mountain takes rock by slope too, through the
  same 5 to 12 degrees.
- **The foliage's plants already stand on remade sheets** (task 4, below).

## Decision

### 1. What a sheet's draw says, and a shader that holds none of it unless asked

`hardware/sheet_surface.rs`. A sheet's word keeps M9's in its low byte; past it: bit 8, the
sheet's image is the floor's own; bit 9, any other remade sheet under the cover's lever;
bits 16 to 23, one past the place of its package's band among the flight's bands.

The lines that read those bits are **added to the shader's text at upload** (`patched`),
only when the upload carries a band or a cover, by replacing lines of `world.wgsl` that
must each be found exactly once (else nothing is patched and the words keep their low
byte). `world.wgsl` itself is not edited. So a flight with neither compiles the shader it
compiled before, which is what the GTX 960's driver is owed (memory
`shader-shape-moves-the-960`: a deletion of never-run lines once cost it 0.75 ms).

### 2. A package's own band

`world_assets::Package::slope_band`, from `remake.json`:

```json
"slope_band_degrees": [18, 32]
```

`[from, to]` in degrees, `0 <= from < to <= 90`, as `MERCS_SHEET_STEEP` names a band; read
for a `terrain-sheet` package only. A field that is not a band is said in the log and left
out. Order: `MERCS_SHEET_STEEP` naming a band, then the package's, then the table's row,
then the review band. The band is packed as a material's (`1 - cos`), so a package's
`[18, 32]` and the lever's `18,32` draw a paired sheet alike.

Not covered: a footprint on a sheet (`footprints.rs`) still reads the table's band.

### 3. The ground's layer on a sheet whose image is the floor's

`MERCS_SHEET_COVER=on` (off unless set; a number is the foot's height in metres, section
4). Read where the world is uploaded; taken only with Enhanced's materials, the foliage's
ground layer drawn (`MERCS_FOLIAGE`, `MERCS_FOLIAGE_GROUND`) and a floor with an image; and
drawn only on a map whose ground takes the layer (the grassland's).

- **The same lines.** `terrain::foliage_layer_block` cuts the layer out of the ground's own
  template (`foliage_moisture`, `foliage_cover`, `foliage_ground`, `foliage_char`, with
  their constants filled as the ground's are) and the world's shader takes that text, with
  the frame's two terms renamed. A change to the ground's look reaches the sheets.
- **The same field.** The window's blocks (the cover field, how bare, how charred) are
  written to a second texture as they are handed (`set_plant_shade`), which the world's
  group binds at 7 and 8. A copy, not the ground's own, because the ground's texture is
  made with the terrain's store, later than the world. About 8.7 MB with its levels.
- **The same place.** Two rows more in the world's frame block, in the 192 spare bytes of
  its 3072-byte slot: the eye's `x` and `z` modulo the window and modulo the moisture's
  wrap, as the ground's `plant_shade.xy` and `plant_keep.xy`; the eye's height above the
  floor's plane; and whether this frame's ground takes the layer.
- **Where.** At the end of `with_material`, on the lit colour, as the relief ground applies
  it to its own lit colour: `mix(lit, layer(lit), 1 - rock)`, `rock` the steep weight. So on
  a crater's apron the sheet is the ground's formula on the ground's own material, and on
  its inner wall the rock.

### 4. The foot of any other sheet

By **height above the floor's plane**, not by distance from the border:

- a sheet's border lies on the floor's plane in every scene (ADR 0049 section 5; the rule
  a mesh made anew keeps is "seated": never over the ground, at most 0.6 m under), so the
  height is zero exactly where the outline is;
- the height is the fragment's own (`p.y` and the eye's height), where a distance from the
  border would need a word a vertex does not have (25 words, all spoken for) or a field
  baked a sheet;
- a mountain made anew leaves the floor "at no angle" over about 28 m, so a height of
  2.5 m is a band some metres wide that follows the ground's shape, as cover creeping up a
  foot does.

From all of the ground's colour up to 0.2 m (8% of the foot) to none at 2.5 m
(`sheet_surface::FOOT_METRES`; `MERCS_SHEET_COVER=<metres>` names another). **A look, to
be shown him, not derived.**

**What the ground's colour is there.** The floor's own albedo is not bound in a sheet's
draw: its material group is its image's, and the materials arrive as they are made, so
binding the floor's there means rebinding as they come. So the ground at a foot is **the
floor image's mean colour, in the fragment's own light, with the sheet's own grain** (its
albedo's brightness over its image's mean, read from the coarsest level, held to 0.6 to
1.6), under the layer. It is not the relief ground's M8 variety (its patches and its
drift). On the out maps the layer decides most of the ground's colour, so the foot reads
as earth and cover; where it does not, this is the part to do properly (*Open*).

### 5. Plants on a sheet (task 4)

They stand there already. `dressing/support.rs` puts the remade packages' own triangles in
the support the foliage's cells read (`Carpet::contact`, `support::Ground::at`); no mask
keeps a plant off a sheet (`masks.sheets.clear()`); the only test is the slope at the
plant's foot, 30 degrees (`carpet.rs`). A plant on a slope stands at its own height, is lit
by the sheet's normal and lays its shadow on the plane through its foot. What was missing
is the ground under it: a plant's root fades into the earth's colour, and on a sheet the
earth was not drawn. Section 3 draws it. Nothing else was built for task 4.

## Consequences

- **Lever unset: nothing moves.** The shader's text, the frame block and the group's layout
  are those of the base build; no second texture is made.
- A crater's apron under the lever is the ground's colour and carries the ground's plants on
  it. Its outline can still show where M9's variety on the sheet and M8's on the ground
  differ (height and shape are out at the seam on both sides by design; the patches meet).
- The wear on a sheet's ground is drawn (cleared, charred) since it rides in the same
  texels. The craters' dirt and the footprints on a sheet are as before.
- A mountain's foot under the lever loses its own colour for the first metres, less where
  its rock shows. A mountain's shallow layer above the foot stays its own image (the pair
  its pixels find, `MED1GRO1`): grass on a mountain's shallow ground is a pair of its own in
  `slope_materials::CHOICES`, the owner's art choice, not made here. A mountain's package
  may name its band as a crater's does.
- One sample more a fragment on an eased foot (the image's mean), and one of the window on
  every covered fragment.
- The second texture is one more thing `set_plant_shade` writes under the lever.

## Measured

The build of `a82aafd3` against the base build (checklist 24's `67e1d52f`, whose client
sources are this branch's base's). The runs are in `notes\out1-surface.md`.

**The GTX 960** (the R2, out1scn1 at the start and at the hill, 20 s, two runs a variant,
the base build before and after; `<lane-scratch>\out1-surface\r2\summary.txt`):

| | GPU busy, start | GPU busy, hill | whole frame, start | whole frame, hill |
| --- | --- | --- | --- | --- |
| base build, before | 11.32 | 13.64 | 19.85 | 23.30 |
| this build, nothing set | 11.25 | 13.71 | 19.80 | 23.30 |
| the packages' band | 11.30 | 13.75 | 19.95 | 23.50 |
| the band and `MERCS_SHEET_COVER=on` | 11.33 | 13.72 | 19.90 | 23.50 |
| base build, after | 11.30 | 13.66 | 19.75 | 23.30 |

Milliseconds, the median of the two runs. Between the base build and this build with
nothing set no pass's row moved by 0.05 ms. With the cover on, `world: fans` rose 0.07 ms
at the start and 0.04 at the hill and the faces' depth 0.01; the CPU's `gather: world
lists` 0.06 to 0.08 with the band (four or five more world draws). The cover costs the
960 nothing that the two base runs do not differ by.

**The frames, in RGB** (`<lane-scratch>\out1-surface\renders-1\`):

- bet1scn1, Enhanced, a self-test's 24 frames, the base build against this build with
  nothing set: 0 px.
- out1scn1, Classic, a self-test's 24 frames, the base build against this build **with the
  lever on** and the banded packages named: 0 px.
- out1scn1, Enhanced, the shading review's 36 frames with the packages made anew
  (lods-5), `MERCS_FOLIAGE=off`: the base build against itself 0 px, and against this
  build with nothing set 0 px, twice.
- The same 36 frames with the foliage on: the base build does not repeat its own frames
  (33,840 and 26,331 px between three runs of it, in six or seven frames), so nothing can
  be read from a difference there; this build with nothing set differs from the base's
  runs by 5,524 and 10,027 px, and from itself by 6,555, inside that. Which part of the
  foliage varies from run to run was not looked for.

## Open

- The owner's look: the foot's height; whether the foot should read the ground's own
  material (binding the floor's albedo and its variety in a sheet's draw).
- Whether the cover becomes the default once the shapes are approved, and then whether the
  out1-world recipe writes `slope_band_degrees` into every crater's package.
- A pair of `OUT1CLIF`'s own (a grass or a soil under its rock), and the mountains' band.
- A package's band against the lever's, pixel for pixel: the two were drawn (the crater
  packages with `[18, 32]`, and `MERCS_SHEET_STEEP=18,32`) but the lever also moves the
  mountains' band and out1's frames do not repeat with the foliage on, so the comparison
  proves nothing either way; the shader's two paths are the same arithmetic.

## The owner's answers of checklist 27, and what was built on them (2026-11-22, `fleet/fixes-27`)

He flew the cover on out1scn1 and out4scn1 in checklist 27 and looked at six candidates for
the mountains' materials (lane mountain-materials, `hardware/mountain_look.rs`). His words:
of the candidates, "That Row 6 result is excellent. That's what we'll go with", and "lets try
the field at different strengths before locking in on a final decision"; of making out1 to
out4 with the remade terrain and the cover Enhanced's default, "Yes"; of the foot, "the foot
still needs to blend a bit better with the terrain relief", his guess being that the feet
stand a little over or under the ground; and in the session, of range G on myb1scn1, "there's
also a distinct tint difference between the G-marker mountain and the ground relief there,
we should look to match that too."

**The default.** `MERCS_SHEET_COVER` unset now covers the sheets made anew
(`sheet_surface::CoverScope::Anew`: a run whose package names its seat), and
`MERCS_MOUNTAIN_LOOK` unset draws his row 6, all four parts (`mountain_look::chosen`), where
the cover reaches a mountain. `on` reaches every remade sheet as the preview did; `off`
none. out1scn1 to out4scn1 join `world_assets::REMADE_SCENES`. The scope is what keeps his
earlier approvals: the twenty scenes he flew remade before have sheets carved from the
original, none made anew, and a world with no sheet made anew is uploaded with no cover at
all, its shader's text the one it was (measured: sur1scn1, tra1scn1 and mou1scn1, the
self-test's 24 stills against the build before, 0 px on each; Classic on out1scn1 0 px).
The sheets' copy of the foliage's window is made when a world that takes the cover is
uploaded and let go when one that takes none is.

**The dark line at a foot was two things**, by measurement, and neither was the height on
the out maps:

- *The cover's own band.* Where the cover eased a gentle foot into the ground it darkened
  it: over the pixels it changes at two feet on out1scn1, mean luminance 81 without the
  cover, 56 with it, 63 to 67 under row 6. Row 6's foot draws the ground's material there
  in its place, and is the default now.
- *A skirt, on rog1scn1, med1scn1 and myb1scn1.* There his guess holds: see *The seat* in
  `docs/world-assets/terrain-anew.md`.

**The foot's ground in the relief's tone.** The first open point above ("binding the floor's
albedo and its variety in a sheet's draw") is built for the albedo. Attributed by render
before it was changed: with the variety's patches and macro tone off, range G's apron and
the ground are one colour; with them on, the ground there is wholly a patch of the floor's
drier variant and the foot drew the floor's one tile. `mountain_ground` in the look's block
blends the floor's albedo with its family's variant by the variety's own weights
(`terrain_variety.wgsl`'s `variety_layers_with`, read from the relief's field and the same
noises), then its tones and its macro variation; the variant is bound at the world group's
binding 10. Not taken: the cells' turned taps, the normals, the roughness.
`MERCS_MOUNTAIN_LOOK=all,plain` is the foot before.

**Strengths.** A part of the look takes a number, `all,field:0.5` (1 as first built). The
sheet he asked for is `<lane-scratch>\mountain-materials\sheets\mountain-strengths-1.png`:
field 0, 0.5, 1, 1.5 and 2, and the scales eased to 0.6. His pick goes into
`mountain_look::chosen`.

**The ground itself on a mountain's gentle ground** (2026-11-23, sur1scn1's hills made anew; the owner:
"the grassy regions on the mountains don't seem to match the grass colour on the ground
relief"). Measured before anything was changed, from fixed cameras with the foliage on:

- The two greens are two things. The hills' gentle ground is their own material (`SUR1GRO3`,
  an olive turf: albedo 128, 129, 68). The ground's green is not the floor's material's
  colour (`SUR1GRO1`, a pale 176, 178, 138) but the foliage's layer over it: the cover's far
  colour where the cover field is covered, bare earth where it is bare. A mountain takes
  that layer at its foot alone.
- So the hills' grass stood at hue 64 to 68 degrees and the ground's at 79 to 81, at about
  the same brightness and saturation; and the hills were all turf where the ground is three
  fifths cover and two fifths sand.

Seven rows were shown him from the same cameras, what he had seen first: the turf taken to
the hue of the ground's cover (half way, which matched it to a degree, and all the way,
which went past it), the ground itself on the gentle ground (whole, and fading with height
into the turf, matched or not), and the foot four times as high. He picked the fourth: "I
agree, row 4 looks best. We'll go with that."

**The decision**: on a mountain, what the steep rock leaves is drawn as the foot is, at any
height: the floor's own albedo in the relief's tone (`mountain_ground`) under the foliage's
layer, bare patches and all, its bump laid about the slope's normal so a hillside keeps its
light. The plants already stood on the hills by the same cover field (section 5); now they
stand on the ground the field draws. In `mountain_look::chosen` it is the words `ground:1`
and `any` of `MERCS_MOUNTAIN_LOOK`; `MERCS_MOUNTAIN_LOOK=all` is the look before it. The
other words (`turf`, `fade`, `high`) are kept as levers and are in no default.

**Which mountains, in three steps, each on his word.** The scenes he had flown and
approved were not changed on a guess: each widening was shown him first.

1. *sur1scn1's hills* (his pick of the fourth row). The first gate, a mountain whose own
   gentle material is of the grass family (`Material::grass`, the recipe's ground family, in
   the material block's `slope.z`), also reached myb1scn1, whose ranges carry a moss
   (`MYB1GRO2`) over a floor of gravel: 25 of 30 views changed. It was narrowed to a grass
   mountain on a floor of grass until he had seen myb1 both ways.
2. *myb1scn1's moss*: "myb1's mountains should take the ground too. I think that should be
   the general rule for our mountains in all scenes moving forward." The gate went back to
   the mountain's own material.
3. *The mountains of soil* (the out maps' `MED1GRO1`, dom1scn1's `DOM1GRO1`, med1scn1's,
   rog1scn1's `ROG1GRO3`), shown as flown over the ground on them: "ground on the soil
   mountains too." The word `any` reaches every mountain whatever its material, and is in
   the default.

So the rule has no gate left in the default look: every mountain the cover reaches takes
the ground on its gentle ground. `MERCS_MOUNTAIN_LOOK=all,ground:1` is step 2's rule (a
grass mountain alone), kept as the control. The proofs, from fixed cameras, each default
against the pictures he was shown: the session's log, `notes\fixes-30.md`.

**Its cost on the GTX 960** (sur1scn1, 1080 lines, two passes of two 20 s runs, the same
client throughout): the pick over the look before it, +0.15 ms of GPU time at the start and
+0.31 ms standing by hill X (the frame 19.5 to 19.8 ms there). The hills made anew under
the look cost more than the pick does: against the carved hills, which take no cover and
none of the look, +0.93 and +1.47 ms before the pick (the frame 18.0 to 19.5 ms by the
hill), all of it in the world's own pass.

**Still open.** On med1scn1 and myb1scn1 eight mountains of the out maps' set are bound to
the floor's own image in the archive, so they take the ground's layer on their shallow
ground and none of the look, beside sixteen that take the look; whether that reads as two
kinds of mountain is his to say when those scenes are flown. The cost on the GTX 960 where
a mountain fills the frame. The Status line above still says Proposed for the surface step
as a whole; the default is his word, the look's strengths are not settled.
