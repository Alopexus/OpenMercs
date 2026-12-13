# ADR 0252: A road's own surface inside a covered sheet (`MERCS_SHEET_COVER=roads`), Enhanced

- Status: **Built**, 2026-12-08 (branch `fleet/wr7-cover`). **Unflown. Off by default**: with the lever unset
  every sheet draws as before. The picture only: no rule, no ruleset field, no package field; every recording
  replays as before.
- The owner's words (flight checklist 4, D21, 2026-12-07): the iva mesas made anew carry their asphalt road as a
  second material of the sheet's own mesh; under the default look the road draws as snow, with
  `MERCS_SHEET_COVER=off` as asphalt (and the hills, ramps and the walls' feet as bare ice). He chose the cover
  on as iva3scn1's default ("This is what we want. Make this version (with sheet cover on) the new default for
  iva3scn1.") and, asked whether the cover should be taught to tell the road apart: "Sure, lets see this for next
  time." So: built behind a lever, off by default, for him to fly beside what he accepted.
- Related: ADR 0211 (the ground's layer on a remade sheet, `sheet_surface.rs`), ADR 0223 (the indexed mesh path),
  the mountains' look (`mountain_look.rs`), `docs/world-assets/terrain-anew.md` (the iva road, lanes wr5 iva-road
  and wr6 iva-fix).

## How the cover reached a sheet's pixels

- **Chosen per run, carried per draw record.** `resident_world.rs` decides it for each remade placement's run (all
  its primitives together): a run the cover reaches (by default a sheet made anew) takes `COVER_GROUND` (bit 8 of
  the draw's word: the ground's layer on its shallow layer) when every image it binds is the floor's own and it is
  not a mountain, else `COVER_FOOT` (bit 9: its foot eased in, and the mountains' look's gate). The bit goes into
  the word of every face range of the run and its levels (`sheet_marks`).
- The renderer writes the word into each draw record's `gate.w`. On the indexed mesh path (the default) every mesh
  piece (one image) gets its own record built from its draw's words; on the faces' path a piece shares its draw's.
- The shader reads only `draws[..].gate.w`: no image, material or vertex attribute takes part.
- **What a package carries for its road**: a second primitive of the same mesh with its own material (the
  `ASPHALTI` pixel key) and its own vertices, and `remake.json`'s `"road": {"image": "ASPHALTI", ...}` written by
  the terrain synthesis. The client read neither. On iva the second image made "every image the floor's" false, so
  the whole run took `COVER_FOOT`: the mountains' look and the foot's layer over the road too, the road as snow.

## What a primitive now says

`world_assets::Package::road_key`: the pixel key of the one `materials` entry whose `image` is the one
`remake.json`'s `road.image` names (`road_key_of`; none without the field, or where two keys share the name). No
new field: the package's own `road` names it, and the client holds no list of names. `Remade.roads` keeps the
images the run's road primitives bind (bindings are per primitive).

## The lever

`MERCS_SHEET_COVER=roads`: the default's cover (the sheets made anew, the foot over 2.5 m), and the covered runs'
road images handed to the renderer (`Upload::sheet_roads`). A mesh piece of a covered sheet whose image is one of
them gets its record's word without bits 8 and 9 (`sheet_surface::road_word`): it draws as the cover off draws it
(the run's band and M9's variety stay). The rest of the run keeps its word: on iva still `COVER_FOOT`, the look the
owner accepted. `on`, `off`, a number and unset are as they were.

**The shader's text is not touched**: `roads` draws with the same patched text as the default, and unset the
upload's list is empty and the one added test in the mesh pieces' loop is never true, so every record's bytes are
the ones they were.

Limits: on the faces' path (`MERCS_WORLD_MESH=faces`) a piece shares its draw's record, so there the lever changes
nothing. An image that were a road in one covered sheet and the ground of another in the same world would lose the
cover in both (no such package: the census below).

## Census

Every package on the launcher's 32 roots as flown (`MERCS_WORLD_ASSETS_DIR` of his 2026-12-08 iva3scn1 flight): 260
terrain-sheet packages, 6 with more than one material. Only two name a `road`, and so only they change under the
lever: `TL1IVAME` and `TL1IVAMF` (world-remake-6 `iva\lods-1`, iva3scn1 and iva5scn1). The others carry no road
and draw as before under every word of the lever: `TL1GRAVA` and `TL1GRAVB` (l12, gra1, not made anew, so the
default's cover does not reach them; two and three GRA images) and l12's older copies of the iva sheets, shadowed by
the first root. An old package (no `road`) with this client: as today. A new package (with `road`; every iva
package already has it) with the flown client: the field is ignored, as today.

## Checks and cost

- **The default unchanged**: the flown client (wr6-1-b469ecce) and this branch with the lever unset drew the shading
  review's frames of iva3scn1 (32), iva5scn1 (32) and gra1scn1 (21) **equal to the byte**, 85 of 85.
- **The lever**: under `roads` every pixel that moved from the default equals the `off` frame's (iva3 road-e-east-leg
  488,352 moved, all within 2 of `off`, 488,351 equal; the descents, the bridges' ends and the edges the same), and
  views without the road moved 0 pixels: the road draws exactly as the cover off draws it, the rest as the default.
  The edge at 1:1 is the triangles' own line between asphalt and the covered ground: no band of bare ice, no snow
  fringe on the asphalt. Sheets: `<imports-share>\remake\world\world-remake-7\cover\sheet\`.
- The client's whole suite in release (1907 passed, 300 ignored; the two GPU watchdog tests alone, each passed),
  clippy in release on all targets with `-D warnings`, the 11 replays (every checkpoint matched) and the soak
  (`0x59a0704d2ca632d2`, unchanged). No shader was edited; the cover's naga validation test passes as before.
- **Cost on the RTX 3090** (iva3scn1's self-test from a fixed camera on the east road looking along it, 1920x1080,
  the GPU's own timers a frame, frames 300 to 1700, the same simulation in every run): run means of GPU busy time
  moved by up to 0.6 ms between runs of one client and lever tonight (other lanes shared the GPU; the frames were
  bimodal), so nothing under that can be told: flown 2.045 / 1.514, unset 1.667 / 1.450, `roads` 1.698 / 1.705 ms in
  one interleaved batch. In the quietest pass the world row's median was unset 1.479, `roads` 1.422, `on` 1.462 ms.
  By construction the unset path hands the GPU the same shader and the same record bytes (the frames above); under
  `roads` the road's pixels take the cover-off branch (the layer and the mountains' look skipped), and its pieces
  carry records of their own, so the depth prepass and the casters join them less: a few more draw calls a frame.

## Not measured

- **The GTX 960, the owner's floor, was not timed** (another lane's tonight). The shader's text is unchanged, so its
  shape cannot move the 960 (memory `shader-shape-moves-the-960`); the few more draw calls under `roads` were not
  timed there.
- The faces' path (`MERCS_WORLD_MESH=faces`): the lever does nothing there; not run.
- The dressing still stands its props on the road (a rock and plants on the asphalt, `support.rs` takes every sheet
  triangle as ground): hidden under the snow look, seen under `roads`. Not mended here.
- Whether the rest of an iva sheet should take the ground's layer (`COVER_GROUND`, as the mesa without its road did)
  in place of the foot's (`COVER_FOOT`, today's): left as today, a question for the owner.

## Amendment, 2026-12-08: the dressing keeps off the road (world-remake-8, lane roadprops)

**The fault.** The last "Not measured" line above held: `Ground::from_world` (`dressing/support.rs`) took every
triangle of every primitive of a remade sheet as ground, and its one flag, `bare`, is per package, so rocks, shrubs,
tufts and conifers stood on the iva mesas' asphalt (seen by lane d-road, in the stills of his flight of 2026-12-08).
The owner, checklist 6 (block 12, iva3scn1): "make sure that trees aren't placed on the road". It is a fault, not a
look, so it is mended in both of the cover's states (unset: the road draws as snow and props on it were still on the
road) and by default.

**The flag.** `Ground` keeps a `road` flag per triangle, set from the primitive whose material is the package's
`road_key` (`Package::road_key`, above), and `Ground::support` refuses a prop whose spot is on a road triangle. A
shrub, a rock and a tuft are also refused where their footprint's 3 by 3 test touches one; **a tree is refused by its
centre alone**, because a tree's footprint reach is its crown's (8.5 to 9.5 m) and a crown may hang over a road (the
first build refused the footprint for trees too: 20 more trunks beside the road on iva3scn1). The grass carpet's
contact (`Carpet::contact`) refuses the road the same way. A package with no `road` field has no road triangle and
places exactly as before. The mask route was not taken: the road mask's falloff is 100 m, and a remade sheet's road is
not in it.

**The lever.** `MERCS_DRESSING_ROAD_PROPS=kept` (read once, as the ground is made) puts the old placement back.
The client logs one line, `dressing: road props: N of M would stand on a sheet's road (...)`, by layer, with the
props on the road and those only by its edge; `MERCS_DRESSING_LIST=<path>` writes the placement as a list, one line a
copy, to compare two placements by.

**The counts** (candidates the scatter offered that would stand but for the road; the same under `kept`, where they
do stand):

| scene | on the road | by its edge | trees | shrubs | grass tufts | rocks |
|---|---|---|---|---|---|---|
| iva3scn1 | 171 | 11 | 19 | 22 | 93 | 48 |
| iva5scn1 | 177 | 14 | 10 | 11 | 132 | 38 |

(182 and 191 props in all; of 85,748 and 80,942 placed.) Nothing else was placed on a road: the scatter draws its
candidates before the support is asked (`scatter.place` with a flat floor), every later per-prop draw is a hash of
the prop's own position, so refusing a prop moves no other. The placements' lists confirm it: iva3scn1 default against
`kept` differs by exactly the 182 removed lines and no other; iva5scn1 by 191 removed lines and **two props that
draw at the library's size instead of the larger size** (a tuft or shrub whose larger footprint now reaches the road
keeps its library size, the rule that already held for any surface's edge: 95 such props under `kept`, 97 default).
Under `kept` the placement digest is the flown build's (iva3scn1 `50cbb8b59258f419`, iva5scn1 `34b016c4f020fa02`)
and every still of the 8 views on each scene equals the flown build's to the byte. Digests of bet1scn1, sig2scn1,
mcc4scn1 and gra1scn1 (no road) equal the flown build's with the lever unset (`9232af0f3ddecdd8`,
`4b8bbaa5aa1680d9`, `c6f2e836b7d7feef`, `7473102595b21657`); spa1scn1 has no dressing at all.

**The other layers.** Only the scatter's props and the carpet read the ground (`Ground::support` and
`Ground::at`); wear, breakage and the urban layers do not. The carpet runs only on Grassland (`dressing.rs`: `carpeted
= biome == Grassland ...`); iva is ice, and its log has no foliage line, so none reaches the road.

**Not done.** The road's shape (a curvier road) and the snow along its edge are other lanes' and untouched here; the
simulation does not read the dressing: the 11 replays matched every checkpoint and the soak fingerprint (0x59a0704d2ca632d2) is unchanged.

## Amendment, 2026-12-08: snow on the road, at its edges and on its surface (world-remake-8, lane roadsnow)

**His words** (checklist 6, block 12, iva3scn1 flown with `MERCS_SHEET_COVER=roads`): "The road reads as a bit too
clean and clear in the snow, and very sharp-edged. ... add snow encrouching on the sides of the road and some snow
material on the road to give the impression that it was perhaps plowed recently, but it's not completely uncovered."
And of `roads` as the two mesas' default: "Once they've receieved the improvements that I've ordered, yes." Three
lanes answer the order: roadprops (the dressing keeps off the road, above), roadgeo (a curvier road whose UV carries its
own measure) and this one (the snow).

**The contract with roadgeo.** A rebuilt package lays its road primitive's `TEXCOORD_0` as `(s / 16, d / 16)`: `s`
metres along the road's centre line, `d` metres to the nearest edge of the road (0 on both edges, the most on the
centre line). `remake.json`'s `road` field then says `"uv": "along-edge-16m"`; the client reads it as
`Package::road_edge` (`world_assets::road_edge_of`). Nothing else of the package changes meaning, and the asphalt's
image samples at the same 16 m a tile as before. A package without the field (the packages flown on checklist 6) has
the old 16 m planar chart, and its UV says nothing of an edge.

**The bits.** Under `roads` a covered sheet's road piece takes, where `road_word` clears the cover's bits 8 and 9,
bit 10 (`ROAD_SNOW`) and, where every road that binds its image lays the edge's chart, bit 11 (`ROAD_EDGE`)
(`sheet_surface::road_images`). No vertex attribute, texture binding, uniform or layout is added: the snow reads the
draw record's word, the fragment's UV and world position, and bindings the cover and the mountains' look already hold.

**The shader** (`sheet_surface::road_patched`, applied over the cover's and the mountains' look's text only where a road
piece takes bit 10): where the steep rock has been laid, the road's surface (albedo, ORM, bumped normal) is mixed toward
the ground's snow by a weight; after the light, the ground's layer (`foliage_ground`, `foliage_char`) is laid over the
snow's share as the ground beside the road takes it. The snow is the floor's ground by the mountains' look's own
`mountain_ground` at the ground's world mapping (`frame.slope_origin`), lit by its ORM and bump laid about the face's
normal (a ramp keeps its light); without the mountains' foot bound, the floor's mean colour. The asphalt's share is lit
as it was. The weight's two parts:

1. **Encroachment at the edges** (bit 11 only): all snow at `d = 0`, falling to the road's own over a width a world
   noise wanders between 0.5 and 3.5 m (13 m and 3.7 m cells), the border ragged by a 0.9 m noise that pushes tongues
   of snow in and out; the plow's windrow, a band about a third of the width in, 12 % paler.
2. **Thin snow on the surface**: packed patches by world position (three octaves, 7, 2.3 and 0.7 m, the finer two
   turned so no lattice lines up) and, with bit 11, the blade's streaks (26 m along `s`, 1.3 m across `d`) and one
   lane's pair of wheel tracks a side (4.2 and 6.0 m from the edge, wandering 1.6 m, worn in and out along the road)
   where 70 % of the snow is gone. The thin snow is at most 0.6 of a pixel. Every noise fades to its mean where a
   pixel spans more than about a third of its cell, so the far road does not shimmer.

With the old planar chart (no `uv` field) only the patches are drawn: no encroachment, no streaks, no tracks. That is
not the look ordered; it is what an old package draws under `roads`.

**The levers.** `MERCS_SHEET_COVER=roads`: the road's own surface with the snow (what he ordered).
`MERCS_SHEET_COVER=roads-bare`: the road as he flew it on checklist 6, bare asphalt to the triangles' edge.
Unset, `on`, `off`, `anew` and a number are as they were. `MERCS_ROAD_SNOW_TUNE=edge=<x>,surface=<x>` (each 0 to 4,
1 the default): `edge` times the encroachment's width, `surface` the thin snow (0 none; above 1 more of the road
covered). The default strengths, 1 and 1, are the lane's pick from his words, not his; the sheets show `edge=1.8` and
`surface=1.5` beside them for him to pick.

**Where the scenes' default is set.** Not in the client: the launcher. When the three lanes are merged, `Fly-Fleet.ps1`
sets the lever for the two scenes before its `-Levers` loop, so `-Levers` still overrides it:
`if ($uplift8Build -and $Scene -in @('iva3scn1','iva5scn1') -and $Case -notin @('C','K')) { $levers['MERCS_SHEET_COVER'] = 'roads' }`
(with roadgeo's packages' folder leading the roots in the same build's list).

**What reads the cover's bits, and the road now.** `sheet_cover_lit` and the mountains' look (`mountain_look.rs`:
`mountain_rock`, `mountain_slope_weight`, the foot, `mountain_cover_lit`) test bits 8 and 9: the road piece carries
neither, so none of them runs on it; the snow's own lines stand in for the foot and the layer, once. The craters' dirt
and the footprints (`craters.rs`, `sheet_prints_patched`) read the word's low byte alone and draw over the road's
final colour as they did under `roads` before, snow or not: nothing doubles.

**What a world without the snow gets.** The patch is applied only where a road piece takes bit 10, so a world with no
road, and iva with the lever unset or `roads-bare`, keeps today's text to the byte.

**Checks.**
- Frames equal to the byte (the shading review, both controller levers off; the flown client `wr7-1-785c7d49` and this
  branch, run deterministic: the flown client twice, 32 of 32 equal): iva3scn1 unset with
  `MERCS_DRESSING_ROAD_PROPS=kept` (roadprops' placement as flown) 32 of 32; gra1scn1 (no road) under `roads` against
  the flown client unset 21 of 21; iva3scn1 under `roads-bare` with the props kept against the flown client under `roads`
  31 of 32, the one other a view moved between the runs. So a world without the snow draws today's text and records.
- The client's whole suite in release (1894 passed, 0 failed, 246 ignored; the two GPU watchdog tests alone, each
  passed), clippy in release on all targets with `-D warnings`, `cargo fmt --check`, the 11 replays (every checkpoint)
  and the soak (`0x59a0704d2ca632d2`, unchanged). The new test (`the_roads_snow_rides_its_own_bits_and_the_shader_validates`)
  checks the bits are taken only by a covered sheet's road piece under `roads`, never under `roads-bare` or unset, and
  that the patched text validates with naga over the cover's text with and without the mountains' foot (lit and flat)
  and with the footprints' patch after it.
- The look in three iterations, each kept on the share: the first drew the wheel tracks as eight hard dark stripes and
  the patches as square blobs; the second and third took the thin snow to at most 0.6, one lane's tracks a side worn in
  and out, the finer octaves turned and the thresholds widened. A numpy copy of the weight (`weightsim.py` in the lane's
  scratch) puts the asphalt showing on the centre (more than 4 m from an edge) at 0.62 of it by default, 0.54 under
  `surface=1.5`.

**Cost on the RTX 3090** (iva3scn1's self-test from a fixed camera 8 m over ME's east road looking along it, roadgeo's
trial-a3 packages, 1920x1080, the GPU's own timers, frames 300 to 1700, fingerprint `0xda11db30a00d41a7` in all six,
interleaved R B B R R B): the world row's mean `roads` 1.667, 2.089, 1.704 ms against `roads-bare` 1.384, 1.484,
1.509 ms; GPU busy `roads` 2.52, 3.01, 2.50 against 2.11, 2.24, 2.29. About 0.2 to 0.3 ms more on the world row with
the road filling much of the view (the middle run of `roads` was the noisiest; the machine was shared). By
construction nothing changes where there is no road piece with bit 10.

**Not measured.** The GTX 960 (the owner's floor) was not timed: owed, `roads` against `roads-bare` on the same
camera. The slow walk's four frames 0.5 m apart were rendered (`s-walk0..3`) but not compared for shimmer beyond a
look at full size. roadgeo's final packages were not seen: the stills and timings are on its first trial (trial-a3,
whose `d` its notes call 2 to 3 m off on the two floor tails). No 1:1 crops were cut.

## Amendment, 2026-12-08: the road's snow fades out before its ends (world-remake-8, lane roadend)

**The fault.** A look at the final packages (roadgeo3's, with the deck's `pk-asphalt` first, under `roads`; lane
roadlook) found one fault, where he walks: at both ends of the bridge the road's snow stopped dead at the deck, a
ruler-straight line across the whole road, pale snow-streaked road on one side and the deck's bare asphalt on the
other. The deck is a structure package, not a sheet, and takes no snow. Under `roads-bare` there was no line.

**The fade.** Over the last 25 m of `s` before either end of a road, the snow's weight (the edge's encroachment, the
windrow and the thin snow on the surface alike) falls to nothing by a smooth step, so the road meets the deck as bare
asphalt and the join is asphalt to asphalt. The distance to the end is scaled by the same 13 m noise that wanders the
edge's width (0.6 to 1.4 times) and jittered by the finer one, so the fade's front is not itself a line; at the end
itself it is exactly 0. At the road's far end on the canyon's floor the same fade leaves a dark cap of bare road.

**How the shader knows the ends**, with no new attribute, binding, uniform or layout and no package rebuilt. Each iva
road is one strip and one run of `s` (a census of the final packages: one connected component each, no triangle
spanning more than 25 m of `s`, no restart; the wedge on ME's east leg carries no run of its own): ME's from -7.3 to
3822.56 m, MF's from -5.7 to 3178.65 m, the greatest at the bridge. At load (`resident_world::road_ends`,
`sheet_surface::road_ends_of`) the client takes each road primitive's least and greatest `s` and the mean place of
the vertices within a metre of each (the end's cap), placed as drawing places them, less the run's chunk origin. The
two roads bind one image, so the draw record's word cannot tell them apart and takes no new bit: the patched text
carries the ends as constants, `[x, y, z, s]` each, and the fragment's place in its draw's chunk is `p` less its draw
record's translation (`rows[i].w`, the chunk's origin about the eye). An end is faded only within reach of its cap
(`end` plus 40 m), so ME's road is never faded at MF's greatest `s`, and a seam inside a road is not an end.

**The lever.** `MERCS_ROAD_SNOW_TUNE` gains `end=<metres>` (0 to 200, 25 the default). `end=0`, a world whose roads lay
no edge's chart, and a world without the snow (`roads-bare`, the lever unset, no road) keep the text roadsnow drew, to
the byte.

**Checks.** Frames equal to the byte against the session's client (`ed932fe64`, which has the snow and not the fade;
the shading review, both controller levers off, iva3scn1 with the deck and the final packages first): `roads-bare` 54
of 54, unset 54 of 54, gra1scn1 (no road) 54 of 54, and `end=0` against that client under `roads` 54 of 54. Under
`roads` the views that moved are the bridge's ends, the road's two far ends and the ramp feet's views that see an end
far off; three others by one level in one or two pixels. Both bridge ends on iva3scn1 and the east end on iva5scn1
looked at full size: no line. The validation test gains the ends: the fade's text validates with naga over the cover's
text and the mountains' look (lit and flat) with the footprints after it, and adds nothing without ends or at `end=0`.
The client's whole suite in release (1754 passed, 0 failed, 221 ignored; the two GPU watchdog tests alone, each
passed), clippy in release on all targets with `-D warnings`, `rustfmt --check`, the 11 replays (every checkpoint) and
the soak (`0x59a0704d2ca632d2`, unchanged).

**Cost.** On a road pixel, a loop over the ends (four on iva): a squared distance and a compare each, and for an end
within reach a smooth step and two multiplies. On the RTX 3090 (iva3scn1's self-test, 1920x1080, the GPU's own timers,
frames 300 to 1700, interleaved fade, `end=0`, `end=0`, fade): with lane roadsnow's camera over ME's east road (no
end near) the world row 1.409 and 1.453 ms against 1.160 and 1.477; 4 m over the west road at the bridge's end
looking along it 1.136 and 1.002 against 1.309 and 1.383. Within the runs' spread on a shared machine; where the
fade has taken the snow to nothing the snow's own sampling is skipped. The GTX 960 was not timed: owed.

## Amendment, 2026-12-09: the road's snow baked by place at the map's start (world-remake-10, lanes snowbake and snowbake2)

**His words** (checklist 8, iva3scn1 as it flies): "Looks great. ... could this be baked at the map start perhaps to
reduce frame time?" and "That cost on the GTX 960 vastly outweighs the value of the road, so if we can bake it to
reduce that, we should." The look is approved and is not to change; the cost is to fall.

**Where the time went** (lane snowbake; seen: the GTX 960 at 1920x1080, iva3scn1's self-test camera over ME's east
leg, the GPU's own timers, frames 300 to 1500, two runs each, every spread 0.04 ms or less; each part switched off by
a scratch text substitution, never committed). Busy time: today's snow 10.046 ms, `roads-bare` 8.583: **+1.462 ms**.
With the weight a constant (no noise, no ends' loop) -1.002 ms; inside it the patches -0.498, the streaks and wheel
tracks -0.453, the edge's reach and tongues -0.337, the ends' fade -0.220 (they overlap). The rest, about 0.46 ms, is
the snow's own material: the snow's ground (`mountain_ground`) 0.258 and the ground's layer over it 0.120 among it.

**Two forms that did not hold** (lane snowbake). A bake by the road's chart (metres along, metres to the edge), a
layer set a side: it saved 0.49 ms only, and **the chart is not one to one** (736,350 texels reached from two places
more than a metre apart along ME's east leg). A bake of the chart's own part with the ends' loop written out end by
end: wgpu refused the world pipeline ("Function 'road_ended' is invalid", a pipeline constant error raised in
`create_render_pipeline`, which naga's validation in the tests does not run). Both are gone from the code.

**What is built** (lane snowbake2, `sheet_surface::bake`, `bake_patched`). **A road is a surface over the plan**:
each point of it has one world `x` and `z`. At load, every covered run's road triangles (`resident_world::road_sheet`,
placed as drawn, with their chart) are laid flat in the blend's metres (`m = (world - corner) / 100`, the corner
`world_materials::blend_corner`, the same `m` the fragment works out). The plan is cut in tiles of 32 m and only the
tiles a road triangle reaches are kept, each with 4 m more on every side so filtering never reads a neighbour; they
sit in rows of one RGBA8 texture, and under them the grid's index (each grid cell's tile number). Each texel holds
what today's fragment worked out at its place: **the edge's reach** (two world noises), **the tongues' noise**, **the
surface's thin snow** (the patches' three world noises, the blade's streaks and the wheel tracks by the chart under
the texel, `surface`'s lift applied, the threshold taken) and **the metres to the nearer end** over `(end + 2) / 0.6`
(the ends tested from the run's chunk as the procedural text tests them). The chart at a texel is interpolated from
the triangle over it, and carried on from the nearest triangle two texels past a road's edge so filtering meets the
edge evenly. **Five levels, 0.25 m to 4 m a texel, each drawn anew** with the fade a pixel of half its texel gets
(the finest has every noise unfaded); past the last the fragment fades the edge's reach by its own step (exact) and
the thin snow toward its far value (near enough). 0.25 m: a third of the finest noise's cell; the edge's line itself
is **not** baked: the fragment still works it out from the road's own `d`, so it is as sharp as it was.

The fragment then finds its tile by the index (one `textureLoad`) and reads **one `textureSampleLevel`** at the level
its pixel asks, where it ran nine noises and the ends' loop. `edge`, `surface` and `end` still act: `edge` and the
surface's thinning by arithmetic on the sample, `surface`'s lift and `end` in the bake (both are read once, at load,
as the text always read them). On iva3scn1: 2 roads' 20,475 triangles in 448 tiles (3520 x 3376 texels, 5 levels,
**60.4 MB**), **1.7 to 2.3 s at load here and 4.2 s on the R2 drawn on one thread; the tiles are now drawn on
the machine's threads**; **0 texels reached from two heights** (the plan is one to one
where the chart was not). One texture and one sampler more in the world's group (bindings 16 and 17): the device asks
for 20 sampled textures a stage where the adapter has them (19 before); where it has fewer, or where a road lacks the
edge's chart, or no flight's blend is set, the log says so and the snow is today's procedural snow.

**The default** (a fix he ordered), under `MERCS_SHEET_COVER=roads`; **`MERCS_ROAD_SNOW_BAKE=off` puts today's
procedural snow back, its text and frames as flown.**

**Cost** (seen: the GTX 960 at 1080p, the same views and scripts, two runs each way, no refused pipeline and the
bake's line in every baked run's log). Busy time, the bake / today's snow / `roads-bare`: the east leg 9.024 (spread
0.014) / 10.065 (0.007) / 8.594 (0.004): **+0.429 ms over bare where today's is +1.471**, 1.04 ms saved; a bridge's
end 7.533 / 8.357 / 6.779: +0.754 against +1.578; the east leg with the edge chart's packages first 9.037 / 10.061 /
8.595: +0.442 against +1.466. The aim (+0.5 to 0.6) is reached. What is left is about the snow's own material (the
split's 0.46 ms: the ground's samples and its layer), which a bake of the weight does not touch.

**Look** (seen: the shading review's 54 views of iva3scn1 as the launcher flies it, from the seat and from above:
the east leg, both bends, both bridge ends, a ramp's foot and top, a road's far end, against the flown
`wr9-1-ad7c5a1b`). Not equal to the byte, equal to the eye at 1:1: in each view the 99th percentile of the moved
pixels is 7 to 14 levels, the greatest 58 to 78 at single pixels on the road's outer silhouette (where a pixel's
footprint straddles the edge), the mean change of the moved pixels -4 to +1 level. `MERCS_ROAD_SNOW_BAKE=off` against
the flown build: 54 of 54 views equal to the byte; `roads-bare`: 54 of 54. The lever unset against `=on`: 54 of 54. iva5scn1, and iva3scn1 with the edge chart's packages first, are the same to
the level. The slow walk of 60 frames on the east leg: the frame-to-frame change over the snow's pixels is a mean 8.57
levels (99th 52, 9.01 % over 20) with the bake and 8.72 (52, 9.27 %) today: no crawl or shimmer added.
The client's whole suite (1690 passed), clippy on all targets, the 11 replays and the soak (fingerprint
`0x59a0704d2ca632d2`) pass on the committed state.

**Not measured.** The 3090's world row at 5120 x 1440; the load time on the R2 with the tiles drawn on several
threads (here: see the lane's notes); a scene with no road (its text is untouched by construction: the bake runs only
where a road piece takes the snow's bit, and its log line is absent there; not rendered); a device that refuses the
twentieth texture (the fallback is in the code, not seen run). The memory, 60.4 MB, is mostly the tiles' empty
margins and the snow beside the road: 0.5 m texels would make it about 15 MB, at a cost to the near road not looked
at.
