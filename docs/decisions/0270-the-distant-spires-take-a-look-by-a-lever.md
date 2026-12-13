# ADR 0270: The distant spires take a look by a lever (`MERCS_SKY_SPIRES_LOOK`)

Status: built (2026-12-10, lane wr11-peaks); flown on checklist 9's addendum and **`detail` made the default**
(2026-12-10, lane wr12-clouds4; see the amendment at the end). Enhanced only; no rule, no ruleset version.

## Why

The owner on `out1scn1`, checklist 8 (2026-12-09): "the distant mountain peaks could probably use a bit more of an
uplift in the next pass as well, they're ok, but currently look a bit low-detail compared to the rest of the scene
now, and stand out a bit too much in the distance for what should be a bit more distance fog-concealed."

## What draws them (seen)

Every peak he could see from `out1scn1`'s seat, the tall needle included, is **the distant spires** (N17,
`sky_spires.wgsl`): one mesh of 38,556 triangles in rows 3.7 to 11.8 km from the ring's centre (the world reaches
3.2 km), drawn after the modern sky at the frame's far depth. With `MERCS_SKY_SPIRES=off` every peak pixel changes
(224,517 of still 2, the sky's painted range in their place); with `MERCS_WORLD_ASSETS=original` no pixel above the
horizon changes, and with `MERCS_SHEET_REACH=view` no pixel at all. The flight logs of his runs say 51 of the 52
scenes he has flown draw them (`buz1scn1` alone does not).

**Why they stand out.** `out1scn1` authors no fog ("air clear", the world's fog none), so the ground before them
takes no haze at all. The spires take N17's air alone: toward the sky's horizon colour by `1 - 2^(-d / 35 km)`, 7 %
at their feet (3.7 km), 13 % at the crest ring (7.3 km), 21 % at the outermost row. So their feet sit at the horizon
nearly as clear as their summits, against a sky of about the same luminance (spires 91 to 98, the sky behind them 99
to 113, still 2 and 6): they read by their contrast and their crisp outline, not their brightness.

**Why they look low in detail.** Their rock is the painted ring's strip, 1,024 columns round and 128 rows high, from
the original's four 128-texel images: about 2.8 columns a degree, so at 1920 x 1080 and 60 degrees of view one texel
spans about 6 pixels across (16 at 5120 x 1440); the mesh has one column of quads a texel. The finer grain N17 laid
over it is at 90 m and 26 m. Seen in a 1:1 crop: smudged white streaks, smooth silhouettes, no relief a light picks
out. (Inferred from the strip's size and the view's angle; the texel's footprint was not measured on screen.)

## The decision

`MERCS_SKY_SPIRES_LOOK`:

- **unset** (or any other word): N17's look. The device builds its pipeline from `SHADER` itself (no lever code in
  the text, the 960's lesson of fixes-33) and the air is N17's 35 km.
- **`haze`**: the air thickened and made thicker low. Air length 6 km at the eye's height (`MERCS_SKY_SPIRES_AIR=<km>`
  sets it, `1..=100`), thinning with height over a scale of 1.5 km: a ray's air is its length times
  `H / h (1 - e^(-h/H))` for a point `h` above the eye. Feet 35 %, a summit 3.25 km up at 7.3 km 29 %, the
  outermost row 69 % (against N17's 7, 13 and 21 %). Still toward the sky's horizon colour, still spared by a map's
  clearing (S9's table: the green maps he asked to be less hazy keep their clearing).
- **`detail`**: the haze, and a detail layer: gullies (value noise stretched four times down the slope) and a finer
  grain, each faded where a pixel spans a quarter of its size, read as a height by the light (a bump from the
  screen's derivatives) and laid on the rock's tone; the painted snow brighter where a face looks up.

Classic is not touched (Classic's look keeps the original's sky and draws no spires).

## What was tried

Seat stills of the turn at 2, 3 and 6 s on three scenes of different light (lane notes `wr11-peaks.md`; sheets on the
share, `world-remake-11\peaks\`):

- **`out1scn1`** (day, clear air): `haze` sets the range back, its feet in the air and its summits clearer; the
  luminance spread inside the spires (8 x 8 blocks) falls from 7.2 to 5.4, their mean moves from (79, 89, 154) to
  (90, 94, 165) against the sky's (105, 107, 196). `detail` puts it back to 6.3 with gullies and lit ridges. On the
  nearest faces (the tall pair at 30 s of a walk) the detail reads as fine vertical streaks.
- **`gra1scn1`** (dusk, clear air): 6 km of air pales the range to a flat tan cut-out against dark ground with no
  haze before it; 12 km (`MERCS_SKY_SPIRES_AIR=12`) keeps their rock. The air length is his to set.
- **`lut2scn1`** (day, mist, the fog to 1.25 km toward a dark grey): the dark needles barely move under either
  look (a dark horizon colour paling dark rock).
- **The detail's first try** (gullies at 60 m, a bump of 40 m): no visible change (the spread 5.6 against the haze's
  5.4); the second (40 m, 100 m of bump, the tone's swing doubled) is the one kept.
- Walking 30 s on `out1scn1`, stills a second apart at 10 and 29 s: no popping and the same streaks in each, at 1:1.
  Shimmer from frame to frame was not measured (no consecutive frames were taken).

The brief asked the peaks to take "the distance's haze as the ground before them does". On the clear-air maps
(`out1scn1`, `gra1scn1`) the ground takes none: the haze here is the spires' own air made thicker, not the
ground's fog.

## Cost

GPU per-pass timers, `out1scn1` standing with the peaks ahead, 20 s, two runs each way, the second round reversed.

- **GTX 960** (the R2, 1920 x 1080, the original's world, the row "world: remade sky", which draws the spires):
  `wr10-1-3fcf18bc` 0.464 / 0.454 ms, the lever unset 0.451 / 0.446, `haze` 0.452 / 0.448, `detail` 0.543 / 0.544.
  Unset and `haze` cost nothing beyond the spread (0.01 ms); `detail` 0.09 ms.
- **This PC** (5120 x 1440, the launcher's environment of `wr10-1-3fcf18bc`, the same row): `wr10-1-3fcf18bc`
  0.154 / 0.162 ms, unset 0.153 / 0.154, `haze` 0.163 / 0.154, `detail` 0.199 / 0.193. Unset and `haze` within
  the spread (0.01); `detail` 0.04. The frame span 8.07 to 8.41 ms in every run.

Every timed run (and the walk) ended with the self-test's own end check refusing it ("the Mech has to have
actually turned"), after its profile and stills were written: a stand or a straight walk does not turn.

## Not done

- A finer silhouette (more columns, a crest noise in `mercs_texgen::spires`): the mesh is made on load from the
  1,024-column skyline, so doubling its columns doubles its 38,556 triangles and the vertex buffer (22,550 corners,
  36 bytes each: about 0.8 MB to 1.6 MB); within the renderer, but it changes the mesh's build and its tests, so it
  is a proposal here, not built.
- A sharper rock: the painted strip is the original's four 128-texel images; more texels a degree would need a new
  painted ring (an asset), outside this lane.
- The ground's own far haze on clear-air maps: the world's shaders (the ground's above all, the 960's hottest) are
  not touched by this lever.

## Amendment (2026-12-10, lane wr12-clouds4): `detail` is the default

The owner flew the three looks on checklist 9's addendum: "I agree, the detail look is better, I think it needs to
blend in a bit with the clouds though (see my previous notes regarding the volumetric clouds)", and his pick:
"Detail." So `MERCS_SKY_SPIRES_LOOK`:

- **unset** (or any word but the two below): **`detail`**, as described above (the haze's 6 km of air, or
  `MERCS_SKY_SPIRES_AIR`'s, and the detail layer).
- **`n17`**: the look flown to checklist 9, N17's shader text to the byte and N17's 35 km of air. With it the
  frames are `wr11-1-2bfa78f4`'s to the byte.
- **`haze`**: as before.

The cost is the `detail` row above (the GTX 960 0.09 ms, this PC 0.04 ms, in "world: remade sky"). Classic is not
touched. His second half, the peaks blending with the clouds, is the volumetric clouds' work (ADR 0263's amendment
of the same night), behind the clouds' own lever.

## Amendment (2026-12-12, lane wr13-clouds7): the air is the world's

The owner on `gra1scn1` at dusk, checklist 10 (line 6.2, flown with `wr12-1-f1420375`): "On this map I think the
far peaks may be a bit too dulled as I feel that this world implies less atmosphere that would necessarily result
in the current dull distance fog result. What do you think?" The answer given him: agreed; the air's length
becomes a value for each world, and this world gets a clearer air by default. On `out1scn1` the same look was
"Good." (line 6.1).

**What in the data says how much air a world has** (seen):

- The planet's record (`PLNT`, `docs/formats/bwd-environment-records.md`) carries no air: its fields are gravity,
  the day, the jump's ceiling, the radar's floor and five gates. Gravity does not stand in for it: `out1` to
  `out4` author 0.7 g, under `gra`'s, and `out1scn1` must not move.
- The mission's own fog record (the weather table's `air`, R3): `gra1scn1` and `out1scn1` both author none, so it
  does not tell them apart.
- **The dome's cloud sheet** (the weather table's `low`, R4: whether the original's sky binds a cloud sheet at
  all) does. A world is **thin-aired** when every one of its scenes (the first three letters of their names, `gra1`
  to `gra5` one world) authors no fog and binds no cloud sheet: on the shipped table `gra` (5 scenes), `spa`'s
  stations (3) and `buz` (1). `out` and `sol` bind a sheet on some of their scenes (`out3scn1` and `sol3scn1`
  alone do not), so they are not; the forty random-mission templates (`mis`) carry no world of their own and are
  never thin (`sky_modern::thin_air`). That the original's artists left a world's sky cloudless because they meant
  a thin air is **inferred**; that the rule picks the airless stations among them is what the reading predicts.
- **The length on a thin-aired world is a stand-in**: 12 km (`THIN_AIR`), the length this ADR's first trial saw
  keep `gra1`'s rock at dusk. The original carries no number for it. Every other world keeps the 6 km.

**Levers.** `MERCS_SKY_SPIRES_AIR=one` gives the single 6 km on every world (the air as flown to checklist 10); a
number in `1..=100` still sets every world's; `n17` still draws N17's 35 km.

**Which scenes moved** (seen in the logs): only `gra1scn1` to `gra5scn1` (five). `spa1scn1` draws the space sky
(no spires, so its air is never read; `spa2`, `spa3` inferred the same) and `buz1scn1` draws no spires.

**Kept** (seen, the stills at 2.5, 4 and 5 s held still, the launcher's environment): unset, this branch's frames
are `wr12-1-f1420375`'s to the byte on `out1scn1` and `wol1scn1`; with `MERCS_SKY_SPIRES_AIR=one` on `gra1scn1`
(3 of 3 each). Unset on `gra1scn1` 195,201 pixels change, all in the range's rows (greatest 32 a channel).

**The cost** (the GTX 960, 1920 x 1080, `gra1scn1` standing, 20 s, two rounds, the second reversed; the row
"world: remade sky"): the flown build 0.719, 0.718 ms, this branch 0.717, 0.718: unmoved (the length is a
uniform's value). `gra3scn1`'s self-test panics before its first still in the flown build and this branch alike
(`index out of bounds: the len is 20 but the index is 20`, `crates/mercs-app/src/hud.rs:1132`): an existing
fault, so `gra3` is not on the sheet.

Sheets: `<imports-share>\remake\world\world-remake-13\clouds7\` (`gra1-air.jpg`: as flown, 12 km,
20 km, and the lever back; `gra-moved.jpg`: four of the five moved scenes, `gra3` left out, as flown and now: `gra1` and `gra4` at dusk
show more rock; `gra2` and `gra5` at night move by at most 2 a channel).
