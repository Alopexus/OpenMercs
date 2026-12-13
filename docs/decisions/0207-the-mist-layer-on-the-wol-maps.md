# ADR 0207: The mist layer on the wol maps, and going under it

- Status: **Accepted**, 2026-11-14: option C (the owner, in session:
  "Option C sounds good to me and if that is what the lane recommends,
  I'm happy to go with that"). **Built** the same day on `fleet/fog-c`
  (lane fog-c, round twenty-four), Enhanced's default on the five wol
  scenes; see *Built* below. **Amended** the same day for its look (lane
  fog-d, from the owner's notes on the first stills): a pale mist lit by
  the scene, varied by a drifting field, thinner; see *The look revised*.
  Proposed by round twenty-four's lane *fog*,
  from the owner's note on checklist 22: "Going under the fog on wol1 or
  wol2, no fog display underneath, we may need to come up with a solution
  for this or decide how to better handle fog. Perhaps it needs to follow
  the relief of the terrain somewhat?"
- Related: [ADR 0048](0048-ground-relief.md) (the relief, strength 20
  under Enhanced); [ADR 0047](0047-remade-textures.md) decisions 18 and 19
  (N11's fog to 1.25 km, N17's horizon band);
  the frame's reach, *The
  fog* (the byte's law, the altitude term);
  the backdrop (`skydomf`'s shells);
  `crates/mercs-client/src/reach.rs` (`DrawReach::fog_at`, the altitude
  term off by the owner's rule).

## What the original draws on the wol maps

Two authored things, and both put a layer about two metres over the
original's flat floor (`y = 0`).

- **A level mist sheet.** The five `wol` scenes, and only they, load the
  dome `skydomf` (`tl1skydf`): the usual ring and cloud sheet, and a
  second textured level sheet **233 units (2.33 m) up**. The dome is
  re-centred on the camera
  with its height held (`0x10055758`), so the sheet stays at world height
  233 wherever the pilot goes. This client keeps it under both skies (the
  modern sky replaces 17 of the dome's 18 faces and keeps this one,
  `sky_modern.rs`, `MIST_BELOW`), drawn after the opaque world and
  depth-tested against it.
- **The map's own fog law.** The five `wol` records in `SKYGND.PAR` author
  `fog=126,136,78 density=-0.005,0.1,0`: the only records of 94 with a
  negative first field. With the third field zero the byte's depth term is
  skipped (`0x100565C2`), so the engine draws **no depth fog at all** on
  these maps; and the negative first field turns the altitude term
  upside down: visibility `clamp(0.005 × camera_y, 0.1, 1)`, clear with the
  camera above 200 units (2 m), 90% washed to the olive fog colour at zero
  depth below 20 units. That is a fog *layer*: inside it, everything is
  fog; above it, nothing is.

The two agree (the sheet at 2.33 m, the wash below 2 m): a ground mist
lying over the floor that a Mech's eye always stands above. In the
original no pilot goes under it: the floor is flat at 0 and the cockpit
eye stands 5 to 10 m over it.

## What this client draws there

- **Enhanced**: the device's fog range times 2.5, olive, to 1.25 km on the
  smooth ramp (N11), the horizon band (N17), the modern sky, the mist sheet
  as the original's, and **no altitude term** (`MERCS_FOG_ALTITUDE` unset:
  the owner's rule since `tra1`'s "brightening with height", both
  presets). Each self-test prints it: `fog: towards [126, 136, 78] to
  125000 units; the altitude term is off ... 0:90% 200:0%`.
- **Classic**: the same fog at 500 m on the line, the original's sky with
  the mist sheet, the flat floor, no altitude term.

**What the pilot sees** (stills below): from above, the sheet reads as a
pale flat layer lying over the low ground ahead, brightest near the
horizon; near the eye it does not show over the ground. Under it, nothing:
no sheet seen from below (with every face drawn both sides,
`MERCS_BACKFACE=off`, still nothing), no wash (the altitude term is off),
and the ordinary 1.25 km fog. With the fog and the horizon band off
(`MERCS_FOG=off`, `MERCS_HORIZON_FOG=off`) the pale layer stays, so it is
the sheet and not the fog. Why the sheet shows only far off and never
near the eye was not traced; the stills are the measured look.

## What lets a Mech go under it: Enhanced's relief

Under Enhanced the relief (strength 20, `amplitude 8000`, recipe 9) raises
and lowers the ground about the original's floor; the self-test's
topography line gives wol1's ground from -59 m to 78 m and wol2's from
-80 m to 82 m. A Catapult's
cockpit eye stands 791 units over its ground (the self-test's `eye
heights` line), so it is under the sheet wherever the ground lies below
-5.6 m.

**The census** (`mercs-tool relief-preview <prj> <scene> <dir> --scale 20`,
the relief alone over the play area's square, at the preview's 1.5 m
height step; `<lane-scratch>\fog\tools\relief_census.py`):

| | wol1 (4.35 km square) | wol2 (3.06 km square) |
| --- | ---: | ---: |
| the ground under the sheet (below 2.33 m) | 72% | 50% |
| a light Mech's eye (5 m) under it | 55% | 21% |
| a Catapult's eye (7.9 m) under it | **46%** | **15%** |
| a tall Mech's eye (11 m) under it | 36% | 10% |
| the deepest ground under the sheet | 62.7 m | 47.4 m |

On wol1 the south and west of the square are broad basins; a pilot who
leaves the start meets the layer within a few hundred metres (the stills'
"at" point is 299 m from wol1's start, the "under" point 463 m). Maps:
`<lane-scratch>\fog\look\census-wol1scn1.png` and
`census-wol2scn1.png` (green the ground over the sheet, pale the ground
under it with the eye over, orange a Catapult's eye under it, red a tall
Mech's too; spawns yellow, markers red).

**Classic never goes under**: stood at the same points
(`MERCS_SELFTEST_STAND_AT`), the flat floor holds the Mech at 0.00 m.

## Stills (the flight build `c6898e83`, self-test, 1920x1080)

- `<lane-scratch>\fog\look\wol1-layer.png`: wol1 under Enhanced from
  the start (eye 5.6 m over the sheet), at the layer (0.85 m over),
  under (5.1 m under), deep (15.9 m under), then Classic stood at the
  under point and at the start. Cockpit left, chase right.
- `<lane-scratch>\fog\look\wol2-layer.png`: the same on wol2.
- `<lane-scratch>\fog\look\options-under.png`: under and deep as
  flown, with option A (the original's law) and a preview of option B.
- `<lane-scratch>\fog\look\probe.png`: the pale layer with the fog
  off, with both faces drawn, under with both faces drawn, and under the
  original's sky.

The runs: `<lane-scratch>\fog\tools\stills.sh` (the launcher's dry-run
environment for `-Case E` and `-Case C`, `MERCS_SELFTEST_STAND_AT=<x>,<z>,<y>`
at frame 30, a slow turn held, 3 s).

## Options

For each: what the pilot sees, its cost on the GTX 960, what it changes in
Classic, and its risk. Every one is Enhanced's alone unless he says
otherwise; none changes the simulation except E.

### A. The original's law on the wol maps

The altitude term back for the five records that author a negative first
field: under the layer the world washes to 90% olive at every depth.

- **Sees** (`options-under.png`, rows 2 and 5): a flat olive wall, the
  Mech in the chase view nearly gone, while the sky and its distant range
  stay clear (the backdrop is not fogged). It switches from clear to 90%
  over 1.8 m of eye height, a stride or two down a slope, and two eyes a
  few metres apart differ wholly: on wol2 the cockpit eye is washed and
  the chase eye 1.2 m up is 38% (row 7).
- **Cost**: nothing; a per-frame scale. **Classic**: nothing (its eye is
  never under). **Risk**: low in code; it is the law he ruled out on
  `tra1`, and it looks like a fault rather than a fog.
- Flyable today: `-Levers @{ MERCS_FOG_ALTITUDE='classic' }` (every map).

### B. The fog closes in when the eye is under the layer

The world's fog distance shortened smoothly as the eye goes under the
sheet: for example 200 m at 5 m under, 80 m at 15 m under, the map's
1.25 km again above it.

- **Sees** (`options-under.png`, rows 3 and 6, previewed with
  `MERCS_FOG_DISTANCE`): fog round the pilot, thicker the deeper he goes.
  The sky's distant range still stands clear through it (the preview
  leaves the sky alone; the built option would close the horizon band in
  with it). It is a fog round the eye, not in a place: from above, the
  basin is still a flat pale lid until he enters it, and from inside a
  hill standing in clear air above the layer fogs too.
- **Cost**: nothing on the GPU (one number a frame). **Classic**: nothing.
  **Risk**: low (`reach.rs`, `fog_at`, and the band's range).

### C. The layer as a volume of fog (recommended)

The mist made a layer of fog with depth: its top where the original put
it (2.33 m over the original floor), its density rising with depth below
the top, and every surface fogged by the stretch of its sight line inside
the layer. For a level top that is closed form per fragment: with `H` the
top, the sight line from the eye to the fragment, `L` the length of it
below `H` and `d` the mean depth below `H` along that stretch, the optical
depth is `k × L × d` and the fog's share `1 - exp(-k L d)`. The pale
sheet is then left undrawn under Enhanced (it is the volume's top seen
edge-on). A starting density by eye: `k = 0.003` per square metre gives
about 200 m of sight 5 m under the top and 70 m at 15 m under, and from a
rim a basin floor 20 m down fogged 70% at 30 degrees below the horizon.

- **Sees**: from above, the relief's basins filled with fog that deepens
  with them: their floors fade, their rims and every rise stand clear, a
  Mech down in one fades with how deep it stands instead of being cut by
  a lid; the top has no hard line (the density is nil there). Walking
  down into one, the fog closes in round him and thickens the deeper he
  goes, while the sky straight up stays visible through the few metres
  over him and fogs toward the horizon; climbing out, it thins. It
  follows the relief the way a ground mist does: it lies in the low
  ground and leaves the high ground clear.
- **Cost**: a few operations a fragment in each of the dozen shaders that
  fog (`world`, `world_fan`, `remade`, `instanced`, `terrain`,
  `terrain_ground`, `slope_materials`, `water`, `plumes`, `holes` and the
  rest) and in the sky's haze, against today's depth fog, which the 960's census puts at
  about 0.05 ms in the world's faces (`docs/perf/GTX960_FRAME_CENSUS.md`);
  estimated at most 0.3 ms on the 960 over a frame, to be measured there
  before he flies it. **Classic**: nothing (it keeps the original's sheet,
  and its eye is never under). **Risk**: medium: a dozen shaders gain
  a term and their uniform blocks the layer's height and density
  (validated by the client's shader tests, memory
  `a-shader-error-draws-nothing`); the density is chosen by eye from
  stills. Only the five wol scenes author a layer, so nothing else moves.
- **A variant, "somewhat" more**: the top raised over high ground by a
  share of the ground's height smoothed over a few hundred metres, read
  from the topography grid the client already builds (25 m cells, 21 ms
  at load); the closed form then takes the top at each end of the sight
  line and a straight line between. Costs a texture read a fragment.

### D. The sheet draped over the relief

The original's sheet kept 2.33 m over whatever ground is drawn, as it
stands over the original's flat floor: every rise and fall carries it, and
a standing Mech's eye is never under it.

- **Sees**: the original's situation exactly; but the basins lose their
  mist (the layer is a uniform skin everywhere), and from a hill the low
  ground no longer reads as mist-filled.
- **Cost**: a second blended pass over the relief ground's triangles (the
  relief ground is the 960's largest pass, about 5.5 ms; a trivial second
  pass estimated 0.5 to 1.5 ms), or a texture read in the ground's own
  shader (about 0.1 ms) that leaves the Mechs' feet unmisted.
  **Classic**: nothing. **Risk**: medium.

### E. The relief held above the layer on the wol maps

The relief's troughs on the five wol scenes raised to the floor (the
basins filled flat), so no eye goes under.

- **Sees**: no basins on these maps; plains where he flew valleys.
- **Cost**: nothing on the GPU. **Classic**: nothing. **Risk**: high for
  what it buys: a change to the simulation's ground (a `RULE` version, the
  replays, the net protocol) and to the ground he approved at strength 20.

### F. The sheet left undrawn under Enhanced

- **Sees**: no pale layer, so nothing to go under; the wol maps lose their
  authored mist. **Cost**: nothing. **Classic**: nothing. **Risk**: low.

## Recommendation

**C**, behind a lever and off by default until he has seen its stills
beside these, Enhanced only, with **B** as the fallback if C's cost on the
960 is too high. C is the only option where the view from above and the
view from inside agree. The mist sits in the basins, so a pilot sees it
before he walks into it and is in it once he has. A and B fog the eye
and leave the place alone; D and F take the basins' mist away; E takes
the basins away. Classic keeps the original's sheet and its flat floor,
and nothing in it changes.

## The prototype: not built this round

The lane's target was cold and D: stood at 16 to 19 GB against the round's
15 GB floor; a cold build of the client takes several GB (the lanes' warm
targets are 12 GB), so a prototype build would have gone under the floor.
A and B are shown from the flight build's own levers instead; C and D need
a build and a lane with a warm target. Nothing in the code changed.

## Evidence kept

`<lane-scratch>\fog\`: `tools\` (the runner, the batches, the census,
the contact sheet), `relief20-wol1scn1\` and `relief20-wol2scn1\` (the
relief previews at strength 20), `base\`, `stills\`, `probe\`, `preview\`
(each run's two hardware views and its logs), `look\` (the sheets above).

## Built (round twenty-four, lane fog-c)

**The rule.** For a `SKYGND.PAR` record whose first `density` field is
negative, under Enhanced and with the fog on, a level layer of fog. Its
top is world height 233 (`reach::FOG_LAYER_TOP`, the sheet's height, held
however the relief moves the ground), and its density is `k` per square
metre times the depth below the top (`MERCS_FOG_LAYER_DENSITY`, 0.003 by
default). The archive census `sky_census::fog_layer_census` finds that
record on wol1 to wol5 alone, 5 of 94, and on none under Classic. A sight
line from the eye to a point is fogged toward the record's fog colour
(olive, 126,136,78) by `1 - exp(-k L d)`, `L` its stretch under the top
and `d` that stretch's mean depth. This share and the depth fog's combine
as two transmittances multiply. Where the layer takes nothing, the depth
fog's share is kept to the bit. A ray to the sky takes the stretch from
the eye up to the top, `k a^2 / 2 sin e` with the eye `a` under it. A ray
that runs level or down from under the top takes the whole layer. While
the layer is on, the mist sheet is left undrawn
(`RemadeSky::leave_mist_undrawn`; the self-test prints `fog layer:`). The
law is `mercs_render::raster::FogLayer` on the CPU and `fog_layer.wgsl` on
the GPU.

**His control**: `MERCS_FOG_LAYER=off` (the launcher's `-Levers`) flies
the sheet and no layer, as `c6898e83` drew. **Classic** is unchanged: no
layer, the sheet as the original's, and its eye never goes under.

**Where it is drawn**: every pass that fogs, found by grep, each with the
layer's row at the end of its block. The passes are the world's faces
(`world.wgsl`, whose depth varying now carries the fragment's place about
the eye too), the relief ground, the remade Mechs and structures and their
sparks, the instanced dressing, the water, the plumes (smoke, dust, the
night's banks), the modern sky's rays and the distant spires. On the CPU,
the falls (rain, snow, ash) and the debris trails take it too. The
original fogs no particle by depth, but inside the layer a dark trail
standing clear read as a hole in it. **Not reached**:
- the original's sprites (explosions, a picture of light, through the
  device's path);
- the relief's debug view;
- the original's sky and the horizon band, which draw only with the
  modern sky off: `MERCS_SKY=original` under Enhanced keeps the layer on
  the world and the sheet in the sky;
- the hangar's shell, which has no mission fog.

**What he sees**: the stills, from the self-test at the first lane's stand
points, cockpit left and chase right.
- `<lane-scratch>\fog-c\look\wol1-layer-c.png`: each point before and
  after. From the start, the low ground ahead fades into olive where the
  pale sheet lay. At the top, a light haze. Under, the fog closes in: the
  wall ahead fades, the hills over the top stay clear. Deep, the Mech in the
  chase view fades with its depth. The last two rows are Classic, the same
  as before.
- `<lane-scratch>\fog-c\look\wol2-layer-c.png`: the same on wol2.
  Under, the hill that rises over the top stands clear while the basin
  floor fogs.
- `<lane-scratch>\fog-c\look\hill-densities.png`: from a hill on wol1
  (ground 18.5 m, eye 26 m) across a basin whose floor lies about 45 m
  under the top. Before, the sheet lies as a pale band across the view.
  After, the basin is filled, its far slopes fading down into it and the
  ridge clear, at 0.0015, 0.003 and 0.006.
- `<lane-scratch>\fog-c\look\densities.png`: under and from the start
  at the three densities, **for him to choose by eye**.

**The checks**:
- the layer's gate and its law at this ADR's numbers (`reach` tests);
- the blocks' layouts, and every shader that takes it validated by the
  client's suite (1564 tests at `4aa6b133`);
- the census above;
- `MERCS_FOG_LAYER=off` and Classic at wol1's under point, which match
  `c6898e83`'s stills to the byte (`<lane-scratch>\fog-c\tools\diff.py`);
- **another map unchanged**: bet1 under Enhanced, this build against
  `c6898e83`, identical in RGB in both views. The first build differed by
  one level on 4 sky pixels, the two shares' product rounding where the
  layer took nothing; the combination now keeps the depth fog's share to
  the bit there. `c6898e83` against itself is identical too.

**Cost on the GTX 960** (the R2, `census960.ps1` with two wol1 cases,
1199 frames a run, each variant twice in A B and B A order, the GPU's busy
time a frame and its passes, ms):

| wol1 | busy, layer on | off | on less off | the passes that moved |
| --- | ---: | ---: | ---: | --- |
| the start, the held walk | 9.37 | 9.43 | -0.06 | the world's faces -0.06 (the sheet undrawn), the sky +0.01 |
| stood 4.7 m under the top | 13.09 | 13.06 | +0.03 | the sky +0.03 |

The per-fragment term costs nothing the timers can see, against the first
lane's estimate of at most 0.3 ms. Leaving the sheet undrawn saves about
what the sky's term costs.

## The look revised (round twenty-four, lane fog-d)

The owner, on the stills above: "The fog result is looking good, though
the hill densities fixed result has it looking a bit too thick to my eye,
I would also suggest that it looks a bit sickly, perhaps it needs to be
less dense, a bit more cloud-like (not an even density throughout, but
varied and moving?) and a bit brighter as well, perhaps." Four changes,
each behind its lever, Enhanced on the five wol scenes as before; Classic
and every other map are untouched.

**Its own colour, lit by the scene.** The layer took the record's olive
fog colour, unlit. Now the mist is a pale grey (sRGB 0.78, 0.79, 0.78)
times the light a level top takes from the scene: the ambient and each
directional light from above, as the ground's, at that light's brightness
and only 15% of its hue, so a green-gold sun does not turn it olive. On
wol1 it lights to about 173,175,159, the colour the original's sheet reads
over the ground there (a first try at 0.9 read as snow beside the olive
scene). Looking toward the sun it is brighter, by up to 0.35 (the cosine to
the sixth power). It is lit each frame, so a lightning flash lights it too.
The linear-light passes take it decoded, as they take the fog's colour. The
depth fog still fogs toward the record's colour; the mist comes after it,
nearer the eye: each pass mixes the depth fog's colour by its share, then
the mist's by the layer's, and where the layer takes nothing the depth
fog's result is kept to the bit. The plumes, which fog per corner, carry
the two fogs' colour together in a flat varying. Lever:
`MERCS_FOG_LAYER_COLOUR=<r,g,b>` (0 to 255, the mist before the light), or
`fog` for the fog's colour unlit.

**Varied and moving: a field over the ground.** Two octaves of value noise
on a lattice of 256 cells a side, hashed by arithmetic only (no `sin`,
memory `shader-hash-integer`), the larger cells 40 m, the finer 2.13 times
as fine and turned 37 degrees. Where the field is low the layer thins to a
tenth (a gap), where it is high it doubles (a bank), smoothly between; and
it lifts and lowers the top by up to 3 m. It drifts along the map's wind
(`dressing::scene_wind`, what the props sway in and the plumes drift with)
at 1.5 m/s, about the smoke's, its finer cells 1.6 times as fast so the
banks change as they move. The CPU hands each view where the two octaves
stand under its eye, wrapped over the lattice, so the shader's numbers stay
small however far the eye goes or the mission runs; the field drifts with
the mission's clock (it stops in a pause, as the clouds do).

**The approximation, said plainly.** The density along a sight line is not
integrated through the field. The closed form of the first build is kept,
the top at each end lifted or lowered by the field there (a straight line
between), and its optical depth multiplied by the field's thickness taken
at three places: at the eye (while it is under the top; one value a frame,
from the CPU), at the stretch's depth-weighted middle (twice) and at the
far end (while it is under the top). A line too thin for the field to show,
or so thick that its thinnest still hides everything, skips the middle's
sample; a line wholly above the highest the top reaches reads nothing of
the field. The sky's rays take the field at the eye and a third of the way
to the top. On the CPU (the falls and the debris trails) the same law, to
the shader's constants (`mercs_render::fog_layer`).

**Thinner, and no wall in a deep basin.** The density rose with depth for
ever: from the hill on wol1, across a basin 40 m under the top, every
sight line was opaque at any density the owner was shown, and the field
could not show through a flat white band. Now it stops rising 5 m under the
top (the closed form takes the mean of the depth held to 5 m, by its
antiderivative), and the default is a third of the first build's, 0.001 per
square metre: about 600 m of sight 5 m under the top or deeper, and from
the hill a basin half veiled in banks, the far floor and trees showing
through the gaps. Levers: `MERCS_FOG_LAYER_DENSITY` as before,
`MERCS_FOG_LAYER_DEEPEST=<metres>` or `none`.

**The levers** (the launcher's `-Levers`):

| Lever | Default | What it sets |
| --- | --- | --- |
| `MERCS_FOG_LAYER_DENSITY` | 0.001 | per square metre (the first build: 0.003) |
| `MERCS_FOG_LAYER_DEEPEST` | 5 | metres under the top the density stops rising at; `none` for no cap |
| `MERCS_FOG_LAYER_VARIATION` | 1 | the field's amount, 0 the even layer |
| `MERCS_FOG_LAYER_DRIFT` | 1.5 | metres a second along the wind, 0 still |
| `MERCS_FOG_LAYER_BANK` | 40 | the larger cells, metres |
| `MERCS_FOG_LAYER_COLOUR` | 199,201,199 | the mist before the light; `fog` the fog's colour unlit |
| `MERCS_FOG_LAYER_LOOK` | | `first`: the first build's look whole (each lever above still wins) |
| `MERCS_FOG_LAYER` | | `off`: the sheet and no layer, as `c6898e83` drew |

The self-test's `fog layer:` line prints every one of them and the lit
colour.

**What he sees** (`<lane-scratch>\fog-d\look\`, the self-test at the
fog lanes' stand points, cockpit left and chase right; each sheet's rows:
the first build (`b01ed36a`), then 0.0007, the new default 0.001, and
0.0015, all with the field and the pale mist):
- `wol1scn1-hill.png`: from the hill across the basin. Before, the basin
  lay under an olive haze; now a pale sea of cloud fills it, banked and
  streaked, the trees and the far floor showing through its gaps.
- `wol1scn1-start.png`, `wol1scn1-at.png`: the low ground ahead holds
  pale banks where the olive wash lay.
- `wol1scn1-under.png`, `wol1scn1-deep.png`: under the top a light pale
  haze instead of the olive one, thinner (the wall ahead stands clearer;
  at 0.0015 it closes in more), uneven across the view.
- `wol2scn1-start.png`, `wol2scn1-under.png`: the same on wol2.
- `drift.png` and `drift.gif` (the hill, the cockpit, at 1, 4, 7, 10 and
  13 s, the camera still; the 1 s frame is still in the opening fade),
  `drift-crop.png` (the basin 1:1): the banks move and change; against
  `drift-still.png`, the same with `MERCS_FOG_LAYER_DRIFT=0`.

**The checks**:
- the law's numbers, the field's statistics and wrap, the cap, the light
  and the levers (`fog_layer` and `reach` tests);
- every pass's block and shader validated by the client's suite;
- `MERCS_FOG_LAYER_LOOK=first` against `b01ed36a`'s stills at wol1's under
  point: within one level (the depth fog and the mist now mix in turn, not
  as one share);
- **unchanged**, identical in RGB to `c6898e83` in both views: Classic at
  wol1's under point and its start, bet1 under Enhanced, and
  `MERCS_FOG_LAYER=off` at wol1's under point (at `75c3d965` and again at
  `b87a8e8a`).

**Cost on the GTX 960: over the budget still.** `census960.ps1` on the
R2, wol1's start, stood under the top and the hill, 1199 frames a run,
three variants (the field, the default; the even layer,
`MERCS_FOG_LAYER_VARIATION=0`; no layer, `MERCS_FOG_LAYER=off`), the GPU's
busy time a frame, ms. The field less the even layer:

| build | the start | stood under | the hill | what moved |
| --- | ---: | ---: | ---: | --- |
| `75c3d965`: the field at the middle and the far end, and a sky sample (passes A and B where both ran) | +0.42 | +0.89 | +0.64 | the relief ground +0.42 to +0.62, the sky +0.21 under |
| `b87a8e8a`: one sample a fragment, none in the sky (passes A and B) | +0.22 | +0.37 | +0.35 | the relief ground +0.21 to +0.34, the sky +0.04 under |

Against no layer, `b87a8e8a` costs +0.26, +0.61 and +0.42 ms (its even
layer +0.05, +0.22 and +0.08: under the top that is more than the first
build's +0.03 there, from one pass, not yet read). The brief's budget is
about 0.3 ms; under the top and from the hill the field is still over it.
Passes B (the order reversed) of `75c3d965` lost six of nine runs to the
R2's full disk. **Not yet done**: the next cut, the field's finer octave
dropped (one noise lookup a fragment instead of two, about halving the
field's cost), timed A B B A; the even layer's own cost under the top
read again.
