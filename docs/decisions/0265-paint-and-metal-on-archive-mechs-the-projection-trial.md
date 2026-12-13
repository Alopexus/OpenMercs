# ADR 0265: The paint and metal on archive Mechs: the projection trial

Status: **Proposed (a trial; off by default)** (2026-12-09, lane wr9-paint). Behind
`MERCS_ARCHIVE_PAINT=projection`; unset, nothing he flies changes. **Since the second amendment
(2026-12-10, at the end) the blend with the `surface` tune is Enhanced's default, its fields baked at load;
`MERCS_ARCHIVE_PAINT=archive` draws the archive's own paint as flown before.** The picture only: no rule, no ruleset
version, no shipped package touched. The go-live plan's item 15, way 1
(design plan, *15. The camo paint and armour material on archive Mechs*).

## His pick

"The paint and metal trial on two archive Mechs" for the night of 2026-12-09. The plan's words: shade
archive faces with the same paint and metal response, taking the camo pattern by a projection in the Mech's
own space and deciding paint against bare metal from each face's palette class; no authoring per chassis;
the risk is seams at joints and a flat look on low-polygon faces; trial it on two chassis and put stills
beside a remade Mech. A trial: it ends in stills he decides the approach from. Nothing becomes a default.

## What is built

**An archive chassis drawn as a remade one, from its own faces.** Under the lever, `Mission::load`
(`remake_mission.rs`) asks `crate::archive_paint::package` for every chassis with feet that has no remade
package. It returns a `remake::Package` made from the archive's faces as they stand at rest, turned from the
archive's model axes into the frame a remade package's parts are placed in: each part its archive part, each face its own corners with its flat
normal (no smoothing), fanned from corner 0. So the whole remade path carries it: the parts placed by the
pose, the walk, the battle wear, the tears, the sparks, the shadows' caster. No authoring per chassis.

**What a remade Mech reads from its maps** comes from three strip maps a texel a face (`uv.x` the texel):
its colour, its surface (`orm`) and its paint mask, with its plate value in `uv.y`.

- **The class of a face** (`archive_paint::class_of`). The original's camouflage remap
  (`mercs_formats::camo::remap`, *seen*: recovered from `mercsw.dll` `0x100745EB`, specified in
  `docs/reverse-engineering/camouflage-remap.md`) repaints exactly the faces whose surface word's low byte is
  `0x00, 0x02, 0x04, 0x06, 0x08` or `0x0A` (`REMAPPED_LOW_BYTES`): it moves them to the team's scheme's run.
  Those are the **paint**. Low byte `0x3F` is the team ramp (a decal's logo), and every other word is left
  alone. Of the faces left alone, a windscreen part's (`*WINSH`) are **glass**, a face darker than 0.035 in
  linear light is a **joint**, and the rest **bare metal**.
- **The surface a class** (`archive_paint::SURFACE`), the means of the Catapult's atlas over its texels of
  each kind (the Atlas's within 0.02 but the joints' roughness): paint occlusion 0.80, roughness 0.59, metal
  0.015; bare metal 0.71, 0.45, 0.78; joints 0.45, 0.74, 0.06. Glass is shaded by the glass's own law.
- **The colour.** A paint face is the remade paint's reference grey (`remake::PAINT`, 0.20 linear), each face
  up to a tenth lighter or darker by its plate value as `material.py`'s `PLATE_TINT` paints a remade plate;
  the scheme tints it as it tints a remade Mech's. Any other face keeps the colour the archive draws it with,
  its image's mean where it has one.
- **The camouflage's fields by projection in the Mech's own space.** `tools/remake/material.py` bakes a
  remade Mech's camouflage fields from noise of the rest pose's place, sized by the Mech's height: the
  stripes (a sine across `(0.35, 0.15, 1.0)` every 0.07 heights, wandered by noise at 5 a height and broken
  by noise at 9), and two blotch fields (noise at 1/0.11 a height, four octaves). The trial evaluates the
  same law per fragment at the fragment's place in the rest pose (`Varyings::hull`, the bay's axes, `z` up,
  in Mech heights): the projection is the identity of the rest pose, a solid field, so **the axes are the
  bay's own**, there is no blend between planes and no seam inside a part, and the pattern rides each part
  as it moves. The noise is a value noise on an integer hash (not Blender's Perlin), its spread brought to
  Blender's: the remade atlases' blotch fields hold a deviation of 0.076 about a half. The plate field is a
  face's own random value, as a remade plate's is its own.

**The shader** (`hardware/archive_paint.wgsl`, `fs_archive`) is appended to the remade shader's text only when
an upload names an archive model (`device::Upload::archive`), and a second pipeline is made only then. It
calls the remade shader's own functions, not copies: `livery` (the scheme's colours through `paint_of`, with
no number and no insignia), `intensity`, `highlight`, `glass`, `damage_at`, `insides`, `battle_worn`,
`embers`, `fogged`. A face's normal is turned to the eye (the archive's winding is not relied on). With the
lever unset the shader's text, the pipelines and every frame are the build's.

## The two chassis, and the remade Mech beside them

The **Assassin** (many small and slanted faces: 293 faces in 15 parts) is the archive chassis met in the most
of the scenes he flew on 2026-12-07 and 2026-12-08 (six, from the runs' logs: `draws the archive's model`);
the **Thug** (blocky, big flat plates: 268 faces in 12 parts) in three, and both stand in iva3scn1, a scene
of that checklist. The remade Mech is the **Catapult**, whose approved look he knows. The log's census of
classes: the Assassin 149 paint, 3 bare metal, 129 joints, 12 glass faces; the Thug 175, 25, 65, 3.

## What the stills show

The review (`--selftest-remake-mission`, with a ninth view from 60 m at a seat's height) on iva3scn1 by
day and gra2scn1 at night, today's look (the lever unset), the projection, and the Catapult remade, the
same camera, light and company scheme. Sheets: `<imports-share>\remake\world\world-remake-9\paint\`
(`together-day.png`, `together-night.png`, `<chassis>-day|night.png`, `walk-<chassis>.png`, `crops-day.png`).

- **The same fleet from the seat.** Beside the Catapult the projected Assassin and Thug wear the same
  scheme in the same tones (blue with tan tiger stripes by day; green and black at night), where today's
  archive Mechs wear the original's pale camouflage image and read as another game. At 60 m the three read
  as one lance.
- **Seams at the joints: small.** The fields are solid in the rest pose, so the stripes run unbroken across
  every face of a part, front to back, and do not swim on a limb as it moves (the walk sheets, eight frames
  five apart at the hip and the knee). Where two parts meet at a hinge the stripes step as the limb turns,
  as they do on the remade Catapult's knees. No seam inside a part.
- **The flat look on low-polygon faces: plain, and the trial's real cost.** Each archive face is one flat
  normal and one flat colour field: no panel lines, rivets, grime or wear (a remade Mech's albedo and normal
  maps carry those; today's archive camouflage image carries some texture). Up close (`crops-day.png`, 1:1) a
  projected Mech is a painted box model beside a detailed remade one: the same paint, another finish. Each
  face's plate tone (a tenth lighter or darker) reads as a patchwork where two faces of one flat panel meet.
- **Faults seen, kept in the trial as they are.** The insignia plate (the decal's channel, low byte `0x3F`)
  is drawn as its image's mean, a dull red-brown rectangle on the Assassin's shin; the trial draws no
  insignia and no number. The archive's dark faces are most of what is not paint (the Assassin's arms and
  joints), so a projected Mech shows less bare metal than a remade one. A first try held the faces in the
  archive's own axes: the Mech stood turned about its feet with its glass on its back, and walking its limbs
  came apart (mended, `8f82ff30f`; the first walk sheet is kept in the lane's scratch).
- **Night**: the projection and the Catapult take the night's light alike; the sheets are lifted three
  times for viewing, every frame alike.

## The cost

The GPU's own per-pass timers (`MERCS_SELFTEST_PROFILE=1`, 1200 frames a run, the hold on) on the 3090 at
5120 x 1440: iva3scn1, the player an Assassin held still (`MERCS_SELFTEST_HELD=0,0,0,0`), a fixed camera 15 m
off its nose at 7 m up (`MERCS_SELFTEST_CAMERA`), the Mech filling the frame's height (the lane's
`runs\C-view\still-5s.png`); two runs each way, in the order projection, unset, unset, projection.

| | frame span, ms | world: fans | remade Mechs |
|---|---|---|---|
| unset | 3.219, 3.207 (spread 0.01) | 2.667, 2.660 | (no row) |
| projection | 3.417, 3.309 (spread 0.11) | 2.697, 2.611 | 0.186, 0.178 |

About **0.15 ms more a frame** for one projected Mech that close (the remade pass's 0.18 ms, less what the
fans no longer draw), within the projection's own spread of 0.11. **Not measured as asked**: six archive
Mechs in view (the review and the profile stand the player alone, and no probe stands six live Mechs in
view without new code), and the GTX 960 (its lock was held by another lane's batch, and the census script
there has no fixed-camera case). The fields are value noise evaluated per fragment, fourteen octaves of
trilinear lookups across the four fields: on the 960 that is the term to watch, and a baked tileable field
texture sampled three times (a triplanar) would be the cheaper form if he picks this way.

## The three ways

1. **By projection** (this trial): every archive Mech at once, no authoring, the scheme shared with the
   remade Mechs; its limit is the flat look, which no projection mends, because the detail a remade Mech
   carries is in its maps and its geometry, and an archive face has neither.
2. **A generated atlas a chassis**: an unwrap by script and a bake of the classes into a mask. It would
   carry what this trial carries per face into texels, and could carry the archive image's texture (the
   panel lines today's camouflage image has) and the insignia on its plate; it would not add geometry or
   real normals, so the boxes stay boxes. Thirty-nine chassis of script output to check by eye.
3. **Remake more chassis**: the only way that mends the flat look; each costs a remake through the gates.

What the trial says: way 1 already does what way 2 would for the fleet's look from the seat (the same
scheme, the same paint and metal response), at no authoring cost; way 2 would add only texture detail and
the insignia, which way 1 could also take from the archive's own texel coordinates on the plate's faces.
Neither mends the close look; only way 3 does.

## The question for him

Does an archive Mech in the remade paint (the projection) read as one fleet with the remade ones from his
seat, enough to fly it as the stand-in until each chassis is remade? If yes, the next step is way 1 with the
insignia drawn from the archive's plate (and the dark faces given some bare metal), behind its lever for a
flight; if no, the answer is way 3, in the order he flies the chassis.

## Amendment, 2026-12-09 evening: the blend (`MERCS_ARCHIVE_PAINT=blend`)

Status of the amendment: **Proposed (a trial; off by default)**, lane wr10-paintblend. He flew the projection
on 2026-12-09 (checklist 8, block 10 and item 23) and asked for the remade paint blended with the archive
Mechs' own materials, "perhaps a multiplicative layer effect", to keep their material complexity. The
projection stays as he flew it; unset stays the flown build's.

**The census first** (`MERCS_ARCHIVE_PAINT_CENSUS=<folder>`, every one of the 49 archive chassis with feet
and no package, on iva3scn1's bindings; *seen*). **Every archive Mech face carries a 64 x 64 picture**: no
chassis has a flat-coloured face but where a binding fails (the 0.184 fallback, 2 to 10 faces on five
chassis). What the faces hold: the paint (the six channels the remap moves, 0x00 to 0x0A) is six panel
pictures, each its own tone (mean luminance 0.076 to 0.191) and hue (olive, rose, blue-grey), engraved with
panel lines and bevels lit from the upper left; the joints (0x1A) a dark grimy plate (0.028); bare metal
(0x1C, 0x16) mottled plate; a few parts' own pictures (0x27 a port, 0x28 a missile port, 0x2E six tubes);
the decal (0x3F) the team ramp's logo, keyed; the glass (0x8C) the canopy's keyed cloud sheet. Under a team
the remap moves the six paint channels to the scheme's own six pictures (today's camouflage); the blend
reads the plain binding's panels, so the original's camouflage pattern does not print under the remade one.
Sheets: `materials-<chassis>.png`, `archive-pictures.png`, `archive-material-census.txt`.

**What is built.** Under `blend` the archive package also carries each corner's archive texels, the face's
index (in its normal's length), the archive's pictures in an atlas, each face's place in it, its class's
mean colour and its own. Its own stages (`hardware/archive_blend.wgsl`, appended only under `blend`)
sample the picture bilinearly inside its own rectangle, wrapped as the archive tiles it, at a mip level its
footprint picks; then:

- **paint**: the picture's luminance over its class's mean, clamped to 0 to 2.5, multiplies the paint's
  albedo before the scheme tints it (the projection's livery, stripes and response unchanged);
- **every face that is not paint** (joints, bare metal, ports) draws its own picture with the class's
  surface;
- **the decal plate** draws the draw's insignia (the one the remade Mechs of the lance wear) or, with none,
  its own picture, laid over the paint by its key: where the projection drew a dull red-brown rectangle.

`MERCS_ARCHIVE_PAINT_TUNE`: `multiply` (default; his word), `fine` (relative to the face's own picture's
mean: the panel lines without the tone step between the six pictures), `surface` (the multiply, and the
same value into occlusion and roughness).

**What the stills show** (iva3scn1 day, gra2scn1 night; the Assassin, the Thug, and the Clint, the archive
chassis in 43 of his flights' logs; rows: today, projection, the three tunes, the remade Catapult). Faults
first: **the pictures' baked bevel light** (upper left) lays a second, fixed light on every panel, faint
beside the scene's; **close up the pictures are soft**, 64 texels over a plate, a texel about six pixels at
the thigh camera (bilinear: soft, not blocky); **the decal's face around the insignia is plain paint**, a
lighter rectangle round the shield; **at night** the three tunes read as the projection. What it gains: panel
lines, bevels, grime on the joints, the ports drawn, the insignia on its plate, the tone steps between the
plates the original authored. `fine` and `multiply` differ little on these three (most of their paint is
one channel); `surface` darkens the grooves a little more. Seams: none seen in the blend's walk (eight frames of the Assassin and the Thug; its projection column was not run again, last night's sheets have it).

**The cost** (one blended Assassin filling the frame, held, a fixed camera 15 m off its nose; GPU timers):
the **GTX 960 at 1920 x 1080**, two runs each way (unset, projection, blend, blend, projection, unset): GPU
busy unset 5.033 / 5.096, projection 5.995 / 6.003, blend 6.130 / 6.100 ms; the remade row projection
1.110 / 1.112, blend 1.219 / 1.213: **the blend +0.105 ms over the projection** (spread under 0.01), and the
projection +0.93 ms over the archive's draw (not measured before). On the 3090 at 5120 x 1440 tonight's
runs were noisy (the remade row 0.19 to 0.42 ms within one variant; last night's spread 0.01): the blend's
difference is below that noise. **Not measured**: three blended Mechs in view (no probe stands three).

**Unset and projection** against the flown build `wr9-1-ad7c5a1b`, the same review and environment: 90 of
90 frames byte-equal each.

## Second amendment, 2026-12-10 night: `surface` the default, its fields baked (lane wr12-paintsurf)

Status of the amendment: **Accepted for Enhanced on his word; the cost left above the session's rule of thumb
is his to weigh.** He flew the blend on 2026-12-10 (checklist 9, block 11 and item 9, on `iva3scn1` and
`gra2scn1`): "I think we'll go with blend surface." "Lets confirm that the frame time hit is reasonable, if
it's not we can bake the textures for each mech in a scene at mission start to keep it low." Enhanced only:
Classic draws the archive's models (`MERCS_MECHS=archive`), where no archive paint is made.

**The lever's words** (`MERCS_ARCHIVE_PAINT`, without case; `MERCS_ARCHIVE_PAINT_TUNE` read under the blend):

| word | draws | tune with none named |
|---|---|---|
| unset or blank (the default) | the blend, its fields baked | `surface` |
| `archive`, `off`, or any other word | the archive's own paint, as every build before this one | - |
| `projection` | the projection, as he flew it on checklist 8 | - |
| `blend` | the blend, as he flew it on checklist 9 (baked now, see below) | `multiply` |

A tune named (`multiply`, `fine`, `surface`) is taken under the default and under `blend` alike.

**The cost, measured first** (the GPU's own per-pass timers; the GTX 960 at 1920 x 1080 and the 3090 at
5120 x 1440; two runs each way, the second in reverse order). The staging: rec1scn1's debris review cost run
(`--probe debris-review rec1scn1`, `MERCS_DEBRIS_REVIEW_COST=1`, `_COST_KILLS=0`), from the seat of the
player's Timber Wolf, with one, three or six of the scene's archive Mechs (`MERCS_DEBRIS_REVIEW_COST_MECHS`,
and the new instrument `MERCS_DEBRIS_REVIEW_COST_ARCHIVE=1`: only Mechs with no remade package) stood alive
30 m ahead in rows of three, 15 m apart (the Cicada, the Clint, the Whitworth; then the UrbanMech, the
Assassin, the Javelin). The run's missile salvos fall among them, the same simulation each way. On the 960,
GPU busy (frame span less the time between submissions) over the archive's own paint, ms:

| Mechs in view | live blend `surface` (two batches) | baked (this default) | the remade Mechs' row, live / baked |
|---|---|---|---|
| 1 | +0.355, +0.304 | +0.123 | +0.270 / +0.117 |
| 3 | +1.155, +1.189 | +0.622 | +1.079 / +0.450 |
| 6 | +1.382, +1.334 | +0.627 | +1.176 / +0.476 |

Each variant's two runs agreed within 0.15 ms (most within 0.03); the baked batch was bracketed by two
batches of the live one the same hour. On the 3090 the live blend's row was +0.042, +0.110 and +0.118 ms
(its busy time moved 1 ms between repeats that night; the baked default not timed there).

**Where the live cost was** (the 960, six Mechs, the blend's text varied by a scratch lever, never
committed): the camouflage's fields (`ap_fields`, fourteen octaves of value noise a fragment) **0.75 ms** of
the remade row's 1.18; the archive's picture (four loads and the footprint) 0.065; the rest, about 0.39, is
the remade path's own light, highlight, shadow, wear and fog on the archive Mechs' pixels, what a remade Mech
pays for the same pixels. Beside the Mechs' row, **the ground's row grew 0.05, 0.17 and 0.21 ms**: the archive
draw lays its Mechs in the world's fans before the ground, which then skips their pixels; the remade pass
comes after the ground. Neither the remade light nor that order is a bake's to remove.

**Not reasonable live** by the session's rule of thumb (a tenth of a millisecond for a look on the 960; half
a millisecond with six Mechs is not), so **the fields are baked at load**: `archive_paint::bake` evaluates
the shader's fields (its hash ported to the bit, its noise and sums in the same `f32` order) once a chassis
when the mission loads, into a rectangle a face in the pictures' atlas below the pictures: each flat face
projected along its normal's largest axis in the rest pose's Mech heights (the `q` the shader took), a
texel 1/200 of the Mech's height (about 5 cm on a 10 m Mech; a face wider than 160 texels takes coarser
ones), a texel of margin round each. The `number` strip gains two bands (the rectangle's place and size;
its origin, scale and axis). `fs_archive_blend` reads the three fields with four loads, bilinearly
(`ab_baked`); the plate value stays the face's own. A paint a chassis, not a Mech: the fields depend only on
the chassis's rest pose and height, and the scheme is applied after them as before, so two Mechs of one
chassis in two schemes share one bake.

- **Its cost at load** (the R2's i7-6700T, eight threads): 26 to 40 ms a chassis, rec1scn1's six archive
  chassis about 180 ms in all, at the mission's load. **Its memory**: each chassis's atlas grew to 1024 x
  246 to 316 texels (with its mips about 1.3 to 1.7 MB a chassis; the pictures' own share not separated).
- **Its cost a frame**: the table's baked column. Six Mechs at 30 to 45 m still cost +0.63 ms, above the rule
  of thumb: 0.48 of it is the Mechs' own row (the remade path's light on their pixels, about 0.39, with
  the picture and the bake's reads), 0.21 the ground's order. Cutting
  those means drawing the remade pass before the ground (or a depth pre-pass), which touches every remade
  Mech and is not done here. One Mech: +0.12 ms.

**The baked picture against the live one** (the review, `--selftest-remake-mission` with the Assassin, 1920 x
1080, each scene's environment from `Fly-Fleet.ps1 -BuildId wr11-1-2bfa78f4 -DryRun`; the live one the flown
build `wr11-1-2bfa78f4` under `MERCS_ARCHIVE_PAINT=blend`, `MERCS_ARCHIVE_PAINT_TUNE=surface`, as he flew it).
Over the Assassin's own pixels (where the live frame differs from the archive paint's), iva3scn1 by day,
five views from 60 m at a seat's height to the thigh and the cockpit close: the mean RGB difference 0.19 to
0.27 levels, 0.8 to 1.1 % of the pixels more than 8 levels off and 0.3 to 0.6 % more than 24, all of them
one-pixel lines along the stripes' edges where the bilinear field crosses the scheme's cut a pixel early or
late (the difference picture, x4). Nothing outside the Mech differs. A first bake took the package's axes
where the vertex stage takes the archive's, and its stripes ran across the live ones (a fifth of the pixels
off): seen on the first sheet, mended before these. At night (gra2scn1, the same five views) the mean is
0.05 levels, 0.12 to 0.19 % over 8 and none over 24; there pixels outside the mask differ by up to 11
levels (dark pixels of the Mech under the mask's threshold, or the scene's other archive Mechs: not split).

Sheets: `<imports-share>\remake\world\world-remake-12\paintsurf\` (`iva3-day.png`,
`gra2-night.png` and their `-crops.png` at 1:1; row one the flown build, row two `surface` by the lever as he
flew it, row three this default; the seat at 60 m, the thigh and the cockpit close; night lifted three times
for viewing, every row alike; `diff-iva3-thigh-x4.png`, `bakediff-*.txt`).

**Proofs.** With `MERCS_ARCHIVE_PAINT=archive` the review equals `wr11-1-2bfa78f4` unset to the byte on
iva3scn1, gra2scn1 and rec1scn1 (90 of 90 frames each; the client of `894421b5b`, which differs from the
last commit only in the bake's corner axes, code the lever `archive` does not run). **Remade Mechs untouched**: the review with the remade Catapult on
gra2scn1 under the default equals the flown build's in 78 of 90 frames; the other 12 (the back and
sun-behind views) differ in 2 to 10 pixels at the horizon, at most 17 levels, pixels whose values moved
with the bake's mend, so (inferred, not seen to be one) a distant archive Mech in the paint. Replays and
the soak at `894421b5b`: 11 of 11, the soak's fingerprint `0x59a0704d2ca632d2` unchanged (the paint is the
picture only). The client's whole suite at the last code commit: 1,701 passed, 0 failed, 220 ignored.

**Not measured**: the baked default on the 3090; the archive Mechs farther than 45 m or in a moving fight;
the load time on the 3090 PC or the Mac; the bake's own memory apart from the pictures' (the atlas's whole
size is above). The `fine` and `multiply` tunes ride the same bake (the fields do not depend on the tune)
and were not looked at again.
