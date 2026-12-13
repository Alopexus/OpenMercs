# ADR 0048: Ground relief, one fixed function over the original's flat floor

- Status: **Proposed; the function is built (G2), it is a rule in the
  simulation (G3), and it is drawn (G4, 2026-10-04, section 9)**,
  2026-10-03, tasks G2 to G4 of
  the Enhanced world and VR plan.
  `crates/mercs-terrain` holds the height function, its masks and the slope
  cap; `mercs_app::relief_masks` builds the masks from a mission;
  `mercs_sim::relief` puts the relief in the support and the scenery as
  kind-5 polygons; `mercs_app::relief_install` joins the two; and
  `mercs-tool relief-preview` draws it; `crates/mercs-client/src/relief_ground.rs`
  draws it in flight in place of the floor. **Off under both presets** until
  the owner has tuned it in flight. Unflown.
- **Departs from** *The engine has no heightfield*
  ([environment parameters](../formats/environment-parameters.md)): the
  original's elevation comes only from placed objects, and this adds a
  generated one.
- Answers the owner's item 3 (ground relief), his answers 10 and 12 of
  2026-10-02, and his answers 5 and 7 to wave 1 (2026-10-03: dirt a class of
  its own; the strength carried in the `Rules` beside the switch). Adds the
  `ground_relief` field to the rules group of
  [ADR 0019](0019-the-ruleset-switch.md).

## Context

**The original's floor is flat.** It is one quad at `y = 0`, ±640,000 units,
re-centred on the camera every frame, with one repeating image per map. The
support query returns the compiled constant `0.0` where no placed surface is
under a point. Every raised piece of ground is an authored kind-5 terrain
sheet (2,297 placements in the archive), and the roads are triangles lying
exactly in the floor's plane (574 of them on `bet1scn1`).

**The owner asked for more ground** (2026-10-02): the broad flat floor given
rolling ground and rocky unevenness where it can take it, flattened near
structures and under roads; starting gentle, tuned by feel in flight
(`MERCS_RELIEF`), and the same for every player of a future multiplayer game.

**The AI's walkable limit is 40°, in both builds.** The avoidance pass
dismisses a hit on a surface that contributes support when the collision
normal's `Y` reaches `cos(40°)`
(`mercs_sim::steering::WALKABLE_NORMAL_Y`). Read 2026-10-03 in both
simulations:

| build | dismissal | normal `Y` global | constant |
| --- | --- | --- | --- |
| 16-bit `mercsw.dll` | `0x10064806`: kind test `0x10018972`, then `fld [0x100A6700]; fcomp [0x10088360]` | `0x100A6700` | `f32` at `0x10088360` = `0.766` |
| 8-bit (unpacked) | `0x1004A680`: kind test `0x100117F0`, then `cmp [0x10083768], 0xC41B; jl` | `0x10083768` | `0xC41B` = `0.76604` in 16.16 |

Ground steeper than that is something an AI Mech steers round, so the relief
must stay well under it.

## Decision

### 1. One function

```text
height(x, z) = (amplitude × mask(x, z)) × noise(x, z)
```

in world units (centimetres) above the floor plane. Where the mask is zero
the noise is not evaluated and the height is exactly `+0.0`.

**Bit-identical on every machine.** Integer hashing; `f64` with only the
operations IEEE 754 defines exactly or correctly rounded (`+ - * /`, `sqrt`,
`floor`); a fixed order of operations; no `sin`, `exp`, `pow` or `powi` (a
platform's maths library or an LLVM intrinsic). Rust never contracts a
multiply and an add, so the order written is the order run. Coordinates are
carried in `f64` throughout, so a point at ±640,000 keeps its position to a
nanometre and no large world points are subtracted in `f32`.

**The hash** (`mercs_terrain::hash`):

- `fnv1a64`: 64-bit FNV-1a, offset basis `0xcbf29ce484222325`, prime
  `0x100000001b3`;
- `mix64`: the SplitMix64 finaliser,
  `z = (z ^ z>>30) * 0xbf58476d1ce4e5b9; z = (z ^ z>>27) * 0x94d049bb133111eb; z ^ z>>31`;
- the seed: `mix64(fnv1a64(ascii_lowercase(scene)) ^ mix64(RULE_VERSION + 0x9e3779b97f4a7c15))`;
- a lattice point `(ix, iz)` of octave `k`:
  `h = mix64(seed ^ (k + 1) * 0x9e3779b97f4a7c15); h = mix64(h ^ ix * 0xd6e8feb86659fd93); h = mix64(h ^ iz * 0xa0761d6478bd642f)`,
  indices as two's-complement 64-bit, every multiplication wrapping;
- its value: `(h >> 11) / 2^53 × 2 − 1`, in `[-1, 1)`.

`std`'s `DefaultHasher` is not used: its algorithm is unspecified.

**The noise** (`mercs_terrain::noise`): value noise with the quintic fade
`6t⁵ − 15t⁴ + 10t³`, bilinear in the faded fractions, in six octaves summed
in order and divided by their total weight, so it lies in `[-1, 1]`:

| octave | 0 | 1 | 2 | 3 | 4 | 5 |
| --- | --- | --- | --- | --- | --- | --- |
| wavelength | 1,024 m | 512 m | 256 m | 128 m | 64 m | 32 m |
| weight | 1 | ½ | ¼ | ⅛ | 1/16 | 1/32 |

Weight and wavelength halve together, so every octave takes the same share
of the slope budget. Detail finer than 32 m is left to the materials (T, G4)
and the dressing (D).

**The seed** comes from the scene's name and `RULE_VERSION` (1) only, never
from the client, the time or the player. Any change that moves a height (the
hash, the octaves, the masks' rules, the cap) is a new version, so a replay
recorded under the old one keeps its ground.

### 2. The masks

`mask = min over shapes of fade(clamp((distance − clearance) / falloff, 0, 1))`,
with horizontal distance in `x` and `z`, zero inside a shape. The shapes are
a neutral struct (`mercs_terrain::MaskInputs`), filled from world assembly
by `mercs_app::relief_masks`:

| shape | from | clearance |
| --- | --- | --- |
| boxes | every scenery collider's box except kind-5 sheets (kinds 0, 1, and the face sets 2 and 7) | 10 m |
| spheres | the bounding sphere of every other placement that reaches within 10 m of the floor plane, backdrop excluded | 10 m |
| roads | every drawn triangle with all three corners at exactly `y = 0` | 5 m |
| routes | every path task's points, in the world, as a polyline | 15 m |
| markers | every navigation marker in use | 30 m |
| spawns | every actor's placement | 30 m |
| sheets | every kind-5 sheet's polygons | 0 |

**Falloff: 100 m** for every kind, because the cap takes the steepest mask
slope. Anything a path task moves is left to its route. Under a kind-5 sheet
the floor is held flat, and the sheets meet the relief at their borders
(stream W).

### 3. The slope cap: 30°

The amplitude in force is `min(class amplitude × strength, amplitude limit)`,
with the limit set so that a **proven** bound on the slope is `tan(30°)`:

- one octave's gradient is at most `3.75 / wavelength` per unit of lattice
  value. The gradient is linear in the four corner values, so its length is
  greatest at one of sixteen sign patterns, and the greatest over all of them
  on a 4,001² grid of cell positions is exactly `3.75`, on a cell edge where
  the other component vanishes (a test repeats the search);
- the noise's bound is the weighted sum of its octaves', `1.116 × 10⁻⁴` per
  unit of amplitude;
- the mask's gradient is at most `1.875 / falloff` (distance is 1-Lipschitz
  and `min` keeps that), and `|noise| ≤ 1`, which adds `1.875 × 10⁻⁴`;
- so the slope is at most `amplitude × 2.991 × 10⁻⁴`, and the limit is
  **1,930 units (19.3 m)**.

**The bound is conservative.** Measured at the cap: 5.7° to 6.1° over 10 km ×
10 km of open ground every 2 m (three seeds), 8.3° through a made-up
mission's masks every 25 cm, and 14.0° between 8 m pixels over `sig2scn1`'s
play area, where the mask falloffs meet large noise. The cap holds
everywhere, and the strength lever stops adding steepness well before the
measured slope reaches 30°. See *Open questions*.

### 4. Ground classes and the gentle start

The amplitude comes from the floor's ground class. G1 classifies the images
(`crates/mercs-terrain/data/ground-classes.csv`, G1's); this decision gives
each class a starting amplitude (`ClassTable::STARTING`):

| class | flat | grass | dirt | rock | sand | snow | lava | water |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| amplitude | 0 | 4 m | 4 m | 6 m | 5 m | 4 m | 3 m | 0 |
| slope bound | 0° | 6.8° | 6.8° | 10.2° | 8.5° | 6.8° | 5.1° | 0° |
| strength at the cap | — | 4.8 | 4.8 | 3.2 | 3.9 | 4.8 | 6.4 | — |

A few metres, and every slope bound under 20°: the plan's gentle start.

**Dirt is a class of its own** (the owner's answer 5 to wave 1,
2026-10-03): T2's `ground/dirt`, which G1 had looked at image by image and
filed under grass (soil) or rock (gravel and scree). All 58 dirt rows of the
table are dirt now, settled by their family; 27 of the 64 floors are dirt
(`big1`, `dom1`, `dow2`, `lut1`–`6`, `med1`, `mou1`, `myb1`, `rec1`, `rec2`,
`sig1`–`4`, `tra1`–`4` and `wol1`–`5`), 14 grass, 8 rock (`buz1`, `gra1`–`5`,
`sol5`, `sol6`), 7 sand, 6 snow and 2 flat. **Dirt starts at grass's 4 m**, the gentler of the
two it was split from, so the 21 soil floors keep the ground G1's table gave
them and the 6 gravel ones lose a third of theirs; it is a class so the
owner can tune it apart from both. **The `gra` maps stay rock** (T2's
`ground/rock`) until the owner has looked at them.

A scene's class is its floor row's (`mercs_terrain::floor_class`). A
random contract's generated scene (`ran<n>scn1`) has none: it takes the
floor row of the one planet its world includes, `random:<env>plt1`, which
G1b classified (`mercs_terrain::world_floor`, given the mission's closure).
Its seed and strength factor still come from its own scene name. A scene
with neither draws no floor, and gets no relief: the four that suppress it
and the campaign's mission slots.

### 5. The strength

`MERCS_RELIEF=<strength>` multiplies the class's amplitude, up to the cap;
`0` is flat. Since G3 it is the override of the `Rules` strength (*6*), for
a local flight.

### 6. A rule, carried in the mission (G3)

The relief changes what a Mech stands on, so it is a rule, not a graphics
setting: two `Rules` fields, **`ground_relief`** (`Flat` or `Detailed`) and
**`ground_relief_strength`** beside it (the owner's answer 7 to wave 1: the
strength travels in the mission's rules with the switch, so every player of
a mission stands on the same ground), with the whole ADR 0019 list:

- `mercs_campaign::ruleset`: `Flat` at strength 1 in **both** columns (the
  owner's answer 12: off by default until he has tuned it in flight; the
  Enhanced column is decided then);
- the `RULE` chunk, **version 12**: a byte and an `f32` appended; an older
  save reads the relief off at strength 1 whatever its column, so no save
  changes preset; a strength that is not finite and at least zero is
  refused;
- `mercs_shell::ruleset::Overrides` and `resolve`, `Shell::set_ground_relief`
  and `set_ground_relief_strength`;
- `campaign::overrides_from`: `MERCS_RELIEF=<number>` on at that strength,
  `on` at the career's, `off`, `flat` or `classic` off; `FlightRules`
  carries the strength while it is on;
- `StandIns::ground_relief`, **off in every harness** (28 of them);
- the Options row: Gameplay, *The ground*, a switch and, while it is on, a
  strength stepper from 0 to 6.5 in quarters (0 to 40 in halves since N09, *10*);
- ADR 0019's table, and the divergences register.

A recorded flight's header carries the ruleset, so a replay rebuilds the
same ground; the seed carries `RULE_VERSION`.

**A seam for a strength per scene.** Campaign missions will probably get a
strength each, tuned to taste (answer 7).
`crates/mercs-terrain/data/scene-strengths.csv` (`scene,strength,note`) is
read by `mercs_terrain::scene_strength` and multiplies the `Rules` strength;
**it holds no rows**, since no strength has been flown, and a test keeps it
so until one is. Tuning a row changes that scene's ground, and a recording
made before it no longer matches on that scene.

### 7. Tiles

The function offers tiles of 64 m with vertices every 4 m at integer world
coordinates fixed by the tile's index alone (`Relief::tile`, `TILE_SIZE`,
`TILE_STEP`), so neighbouring tiles share their edge vertices to the bit and
no tile depends on which were built before it. **G3 takes them as they are**
(`mercs_sim::relief::TILE_SIZE`; a test holds the two crates' constants
equal). Each 4 m cell is two triangles split along the diagonal from its
`+x` corner to its `+z` corner, the split the cap test measures; **G4's
finest level must use the same split**.

### 8. In the simulation (G3)

`mercs-sim` never computes a height: the world's assembly hands the runtime a
`mercs_sim::relief::ReliefSource` that gives a tile's heights, and no
dependency between the two crates is added. Two parts:

- **The support** (`SupportSurface`) holds a `ReliefField`, and every support
  query considers the relief's surface under the point as one more kind-5
  candidate, with the same ±10 m band and the same "greatest wins". The
  field builds a missing tile on the spot (a cache shared by every copy), so
  **no support answer depends on what was built before it**. Within a tile
  the point is interpolated on the one triangle it lies in, so there is no
  crack between triangles for a foot to fall through.
- **The scenery** gets one target per tile: a kind-5 candidate (its triangles
  in `scenery_polygons`, wound to face up, `contributes_support`), its box
  the tile's triangles with a unit's slack above and below, its sphere the
  box's. So a shot, the reticle ray, the convergence ray, the AI's two
  line-of-fire casts, the avoidance probes and the world sweep all meet
  rising ground through the same `segment_hit` they meet a terrain sheet
  with, and the walkable dismissal (`cos 40°`) lets an AI walk over it. No
  static stands behind a relief target: it takes no damage, a splash skips
  it, and the reticle names nothing on it. Targets are built **as things
  come near**: at the start of each tick, every tile within one tile plus the
  reach of its avoidance probe of every Mech and placed actor, and within
  one tile of every live shot; before each long ray is cast, every tile within
  one of the part of the ray that runs within the relief's amplitude of the
  floor plane. A tile no query reaches cannot change an answer, so building
  more than needed changes nothing (*Verification*).
- **A flat cell is left out of both**: where a cell's four corners are all
  exactly zero (masked flat), there is no relief candidate, and the ground is
  the original's own: the floor plane, or a pit an authored sheet makes
  below it, untouched.
- **What stays the original's**: the shots' own ground test (a shot below
  the floor's height asks the support, which now answers the relief); the
  convergence ray still meets the floor plane at `y = 0`, so in a dip it
  converges a little short of the ground it would have met (a few metres at
  a shallow angle; the hills are among its candidates as polygons).

`mercs_app::relief_install::install` puts it under a mission (the class, the
strength times the scene's factor, the masks from the mission's own world
and spawns), called by the client's `build_mission` when the rule is on and
by the archive suites that fly it. The client's log line names the class,
the amplitude in force and whether the cap held it, the slope bound, the
seed and the mask's shapes.

### 9. Drawn (G4)

**With the rule on, the floor quad is replaced by the relief's terrain**
(`crates/mercs-client/src/relief_ground.rs`), drawn through F6's terrain
hook (ADR 0045, *9*); with it off nothing is made and the floor is drawn as
the original's. No new claim about the original: the floor's quad, its
texels (`world x / repeat span`), its depth offset and the stage's face
light are the recovered rules already in `mercs_app::ground` and
`mercs_render`.

- **The tiles** (`crate::terrain_tiles`), chosen round the camera's eye
  moved to the middle of the 16 m square it stands in (so they are chosen
  again a few times a second, and level 0 reaches at least 501 m from the
  eye): **level 0 within 512 m is the simulation's own tile**
  (*7*: every vertex's height the function's rounded to `f32` as
  `mercs_sim::relief::ReliefTile` rounds it, each cell split along the same
  diagonal), and each coarser level (1 to 5, 8 to 128 m between vertices)
  out to twice the last's distance, the same function sampled more
  sparsely, stitched to its finer neighbour with no crack. Only tiles that
  reach into the floor's square (its half extent about the camera, 6.4 km
  on the archive's maps) are drawn, and the shader draws nothing outside
  it, as nothing of the floor was. A cell whose four corners are all
  exactly zero is drawn at the floor's height.
- **The original look**: the floor's own image at the floor's own texel
  scale, anchored to the world as the quad's texels are (the anchor's
  texels taken in `f64`, the rest added in `f32` from a whole-unit anchor
  near the eye, so a texel far out is no less precise than near), under the
  image filter's fetch (the nearest fetch, the linear filter, the Enhanced
  look's mips and linear light). **A triangle in the floor's plane takes
  the floor quad's own light**, computed as the stage computes it
  (`mercs_render::submit::face_light`, held to the stage's to the bit by a
  test), so a flat cell draws as the floor did; **a raised one takes the
  stage's flat term from its own plane** (`ambient + (1 − ambient) |n·l|`),
  as the world's faces are lit, plus the point lights' share of the floor's
  light. The fog is the world pass's, the mission's own; the depth offset
  is the floor's one step, so a road in the floor's plane stays in front.
- **Under the remade textures** (`MERCS_TEXTURES=remade`, the GPU world,
  T4): the floor image's material through F4's slots at the floor's repeat
  (the scale the ground recipes are made for, ADR 0047 *4*), lit by the
  relief's smooth normal (central differences of the function at every
  vertex, the tile's edges from one step outside it, so two tiles agree
  where they meet), and **the map's rock on the steep**: the first image
  G1's table files under the scene's row as rock, other than the floor's,
  blended in by `1 − n_y` from 5° to 12° (`MERCS_RELIEF_STEEP`). A map
  whose table has no rock image (`bet1scn1`, `lut4scn1`) blends nothing.
  A material arriving later than the world (T4's thread) is drawn from the
  frame it is bound; until then the image is.
- **Which renderers**: any hardware device, under the GPU world and the
  CPU stage alike (the hook is the device's). The materials are the GPU
  world's alone, so the CPU stage draws the original look over the relief.
  The software rasteriser draws no terrain and keeps the floor. The panes
  (`render_view`: the target and outside views, the ordnance feed) draw it
  too.
- **Per view** (F5): chosen from the camera's eye and drawn from each
  view's, so a stereo frame's two eyes see the same levels.
- **Built as the eye moves**: a tile's heights and slopes are made the
  first frame it is drawn, and kept; the tiles the eye will reach next (the
  selections at 0.8 and 1.25 times the reach) are made ahead within a
  millisecond a frame, so walking makes no tile in the frame that draws it.
  The mission's first frame makes about a thousand (130-140 ms on
  `sig2scn1`); a frame that makes more than 4 ms of them says so on the log.
- **Levers**: `MERCS_RELIEF_GROUND=off` keeps the flat floor drawn with the
  rule on (a comparison); `MERCS_RELIEF_STEEP=<from>,<to>` the steep blend;
  the debug view `MERCS_RELIEF_VIEW=1` draws in the ground's place when
  asked for. `--probe relief-feet` and `--probe ground-review` are G4's
  probes (*Verification*).

### 10. N09: past the cap, broader forms (Proposed)

**The owner's ask** (wave 3 review, 2026-10-05): "Ground-relief value can be
increased massively. make it 20 or 30", clarified as 20-30 **on the existing
strength control**, not metres, tuned per map.

**What the reviewed build did with it.** The amplitude in force was
`min(class × strength, cap)`, and the cap (*3*) is reached at strength 3.2
to 6.4 by class. So 5, 20 and 30 drew the same ground. Shown on the frozen
build `head-wave3b-final.exe`: its log says "amplitude 1930 of 8000 asked
(held to the 30° cap)" at 20 and "of 12000" at 30. Its 13 self-test frames
at 20 and at 30 are identical in RGB (0 pixels). The control, 1 against 20,
differs by 14,053 pixels. `relief-preview` gives the same picture on four
maps (a 6 km square round the play area, sampled every 4 m): `sig2scn1`
reaches -13.9 to 14.5 m and at most 14.1° at 5, 20 and 30 alike.

**Recipe 2.** `mercs_terrain::Recipe` names how a strength becomes a shape.
Recipe 1 is the one above. Under recipe 2, an amplitude past the cap is
given as asked. The octaves' wavelengths and the masks' falloff are both
multiplied by the breadth `asked / cap`. The clearances are not.

- The hills grow as wide as they grow tall, and the proven bound stays
  exactly at the cap's 30°: `A (g/k + 1.875/(F k)) = cap (g + 1.875/F)`.
- What a mask holds flat stays flat; only the rise round it widens, from
  100 m to 414 m at 20 and to 622 m at 30 on a 4 m class.
- **Within the cap the two recipes are one function, to the bit.** That is
  the same seed (`RULE_VERSION` stays 1, so the dressing's scatter seed does
  not move), the same mask and the same heights. Every strength up to the
  cap, the starting 1 included, keeps its ground, and the committed ground-on
  recordings replay unchanged.
- The breadth stops at 16 (`BREADTH_CEILING`, 309 m of amplitude), a safety
  bound on a typed number. The Options row's stepper now runs 0 to 40 in
  halves (it was 0 to 6.5).

**Realised, not only asked** (`mercs-tool relief-preview`, now with
`--recipe` and a census of heights and slopes; 4 m sampling over a 6 km
square; heights are the lowest and highest sampled):

| map (class) | strength, recipe | amplitude | breadth | heights | steepest | rise |
| --- | --- | --- | --- | --- | --- | --- |
| `sig2scn1` (dirt) | 1 | 4 m | 1 | -2.9 to 3.0 m | 3.0° | 100 m |
| | 20, recipe 1 | 19.3 m (held) | 1 | -13.9 to 14.5 m | 14.1° | 100 m |
| | 20 | 80 m | 4.14 | -30.3 to 42.3 m | 13.3° | 414 m |
| | 30 | 120 m | 6.22 | -27.7 to 61.4 m | 10.6° | 622 m |
| `bet1scn1` (grass) | 20 | 80 m | 4.14 | -26.7 to 37.2 m | 8.5° | 414 m |
| | 30 | 120 m | 6.22 | -41.9 to 48.9 m | 10.4° | 622 m |
| `mcc1scn1` (sand) | 20 | 100 m | 5.18 | -50.9 to 11.1 m | 14.8° | 518 m |
| | 30 | 150 m | 7.77 | -80.3 to 0.0 m | 13.8° | 777 m |
| `lut4scn1` (dirt) | 20 | 80 m | 4.14 | -30.7 to 49.3 m | 12.3° | 414 m |
| | 30 | 120 m | 6.22 | -23.4 to 63.6 m | 11.0° | 622 m |

- The steepest realised slope stays under 15° everywhere, as at the cap,
  and well under the AI's 40°. The 95th percentile is 5-9°. So the stronger
  ground is taller and broader, not steeper.
- At 30 the longest octave is 6.4-8 km, so a 6 km window can sit on one
  lobe: `mcc1scn1`'s square at 30 is all at or below the floor, a plateau of
  pads in an 80 m basin.
- The wider rise takes ground from free to the falloff. `sig2scn1`'s free
  share falls from 59% to 20% at 20 and 13% at 30. Inside its play area
  (the box round its markers and spawns) the relief still spans -16 to 27 m
  at 20 and -2 to 28 m at 30 (1st to 99th percentile).
- **`lut4scn1`'s play area stays flat at every strength**: its masks hold
  54% of the square flat, and every marker and spawn is inside them.
- **Two looks the broader forms bring out**, both in the shaded previews
  (height exaggerated 8 times), neither steeper than the rest:
  - The mask's distance field has straight creases where two shapes are
    equally near. Round a dense base (`mcc1scn1`'s pads) the 500-800 m rise
    turns the mission area into shallow bowls parted by straight ridges.
    A smooth minimum would round them; it is not built.
  - The value noise's lattice is axis-aligned. At 4-8 times the breadth,
    its shortest octave is 130-250 m, and blocky, square-cornered swells
    show in open ground. Rotating each octave's lattice would hide them;
    that is a new noise, so a new rule version.

**The recipe is part of the rule, and a replay keeps it.**

- A recording names the recipe its relief was built by
  (`flight_record::Header::relief_recipe`). A recording past the first
  recipe takes format 3 (`RELIEF_VERSION`), which a client older than N09
  refuses instead of rebuilding a strength past the cap as recipe 1 and
  drifting.
- A recording with no field (every one before N09) replays under recipe 1.
  One naming a recipe this client does not know is refused, with its reason
  ("built by recipe 3, which this client does not know").
- `MERCS_RELIEF_RECIPE=1|2` chooses a live flight's recipe: 1 is the
  reviewed build's ground, the lever back. The launcher's `-ReliefRecipe`
  pins it.
- The log line names the cap, the breadth, the rise, the longest wave and
  the recipe, for example: "amplitude 8000 of 8000 asked, cap 1930 (forms
  4.14x broader: masks' rise 414 m, longest wave 4.2 km), slopes at most
  30.0°, ..., version 1, recipe 2".
- No on-disk cache keys on the relief: the dressing's cache holds the prop
  library, and the relief's tiles are made per mission in memory. So no cache
  key changes.

**Per map.** The scene table (*6*) still holds no row; the owner tunes them
in flight. The steep material's band is now per material pair
(`slope_materials::BANDS`, `MERCS_RELIEF_STEEP=map`, the launcher's
default): Luthien's three ground images take 15-30°, and every other pair
keeps 5-12. See [the material review](../world-assets/slope-materials.md).

**The relief probes stay on the cap's ground.** `--probe relief-landing`,
`relief-slope`, `relief-wall` and the sheet probes fly at strength 8 so as
to meet the steepest ground the rule gives. Under recipe 2, strength 8 is
past the cap and broader, and near `sig2scn1`'s spawn there is then no dip
2 m deep within the probes' 1.2 km, so `relief-landing` failed. They now pin
recipe 1 (`RELIEF_PROBE_RECIPE`), which at 8 is the cap's ground, as before.

**Checked** (N09, 2026-10-05):

- With the rule off, and at strength 1, nothing moves. The soak's
  fingerprint is still `0x34f2504efea29458`. All 11 committed standard-run
  flights replay 70 of 70, the two ground-on ones included. 13 self-test
  frames of `sig2scn1` match the base build in RGB (0 pixels) under both
  world renderers, both presets, and the rule off and at 1. At strength 20,
  `MERCS_RELIEF_RECIPE=1` matches the base build at 20, also 0 pixels.
- `relief_recipe::tests::a_flight_past_the_cap_replays_over_its_own_recipe`
  records the standard script at strength 20 under each recipe, and each
  replays 70 of 70. The two recipes fly different flights (73 and 57
  impacts). The control is a recipe-2 recording with its field struck: it
  drifts at 5.0 s. A recording naming recipe 3 is refused.
- D3b's prop support check (`actual_raised_ground_support_matches_drawn_geometry`)
  passes on `sig2scn1`, `bet1scn1`, `lut4scn1` and `mcc1scn1` at 1, 20 and
  30. Every prop stands within 0.0032 units of the drawn plane, upright to
  30°.
- `--probe all sig2scn1 --mech catapult` passes under both world renderers
  with the rule off and at 1, 20 and 30. The sheet probes are among them:
  the remade canyon walls still stand and stop shots.
- `mission_fight` (5 tests) and `mercs-remake`'s tests pass.
- SIG2's steep coverage under the shading review's mask channel is 28-34%
  full (the walls) at strength 30, against 29-35% at 1, with 0.3-0.7% in the
  blend. The normal turned to the eye stays at 0.02% of the pixels or less,
  so N04's flip still fires only at silhouettes.

### 11. N16: recipe 3, regions of plains, rolling ground and hills (Proposed)

**The owner's ask** (2026-10-05, on N09's questions): "broadly speaking I
want to see more variety in the terrain, so steeper hills in some spaces,
flatter plains elsewhere, but overall just a good bit of variety and
effectively, almost a sort of biome-like separation (perhaps not that extreme
a divide, but more diversity is certainly desired)". He approved steeper
hills in their regions, which N09 had said needs a measured-slope cap in
place of the proven bound.

**What recipe 2 does with it.** One character everywhere: the same broad
forms over the whole map, measured under 15° with a 95th percentile of
5-9°. N09's two looks, reproduced on the base build `f705c2ef` with
`relief-preview` (`imports/remake/world/n16/preview-base-1`): round
`mcc1scn1`'s pads at strength 20 the masks' falloffs meet in a net of
straight creases, and the open ground shows the value noise's square
lattice.

**Recipe 3** (`mercs_terrain::Recipe::V3`, the current recipe):

```text
[plains, rolling, hills] = region::weights(x, z)
[long, short] = the turned broad field's two longest and four shorter octaves
shape = (0.5 plains + rolling + hills) × long
      + (0.15 plains + rolling + hills) × short
      + hills × share × detail
height = (amplitude × mask) × shape
```

- **The regions** (`mercs_terrain::region`). The ground is cut into cells
  1.6 km square, each with one site jittered within its middle 70%. Each
  block of three by three cells deals its nine three plains, three rolling
  and three hills, shuffled by Fisher-Yates from the block's hash, so every
  4.8 km holds all three and neighbouring cells of one landform merge. A
  landform's weight at a point is the sum of the bump `(1 - r²)³` round its
  sites within 1.4 cells, over the sum for all three, squared twice and
  normalised again: smooth everywhere, all one landform in a region's
  middle, a border a few hundred metres wide. The point is first moved by a
  warp of 300 m over 2.4 km waves, so no border runs straight. Over 24
  scenes the dominant landform's shares are 32%, 33% and 35%.
- **Plains** keep half the two longest waves and 15% of the four shorter,
  so they follow the land's long swell and are flat underfoot. **Rolling**
  ground is recipe 2's broad forms. **Hills** add a second field
  (`HILLS_FIRST_OCTAVE`, octaves hashed 8 to 13) of the broad forms' own
  height, up to 120 m (`HILLS_CEILING`), narrower.
- **The measured-slope cap**, in place of the proven bound in the hills.
  The hills' breadth is the least at which their own field's measured
  steepest slope is 35° (`HILL_SLOPE_TAN`): `detail × 0.60 × g / tan 35°`,
  at least one. 0.60 (`NOISE_MEASURED_SHARE`) is the turned noise's
  steepest 4 m triangle over the whole floor (12.8 km square) of 24 scenes,
  as a share of its proven gradient bound `g`; the greatest was 0.596
  (`dom1scn1`), the least 0.494. The ceiling keeps the hills' field from
  growing past 120 m, because where a hill region begins their height comes
  in over a few hundred metres, and that border, not the hills, set the
  steepest slopes past it (39.7° at rock 40 without it).
- **The whole ground is held to a measured 35°** (`MEASURED_CAP_DEGREES`),
  five under the AI's walkable 40°. No region is meant to block: a Mech,
  the player's or an AI's, walks over every hill; the blocking walls stay
  the authored sheets. Measured (`measure_recipe_3_by_landform`, 24
  scenes, 6.4 km of open ground each, 4 m triangles):

  | class, strength | plains p50 / p95 / max | rolling p50 / p95 / max | hills p50 / p95 / p99 / max |
  | --- | --- | --- | --- |
  | dirt 1 | 0.1 / 0.3 / 1.2° | 0.3 / 0.6 / 1.4° | 0.4 / 0.8 / 1.0 / 2.0° |
  | dirt 20 | 0.7 / 3.6 / 16.5° | 1.5 / 3.9 / 16.2° | 5.1 / 11.1 / 14.0 / 24.7° |
  | dirt 30 | 0.7 / 4.9 / 23.0° | 1.7 / 4.9 / 21.1° | 6.6 / 14.3 / 18.0 / 31.2° |
  | rock 40 | 0.8 / 6.1 / 26.1° | 1.7 / 5.5 / 20.1° | 6.7 / 14.5 / 18.2 / 30.7° |

  Plains' and rolling ground's maxima are their borders with the hills. The
  hills are 2-3 times as steep as the rolling ground at the 95th
  percentile, and 4-8 times at the median.
- **The octaves are turned**: each of the six lattices is rotated by an
  angle from a Pythagorean triple (36.9°, 81.2°, 22.6°, 67.4°, 8.8°,
  53.1°: 13.8° to 17.6° apart modulo a quarter turn) and offset by a
  different fraction of a cell. A rotation keeps a gradient's length, so
  the proven bound per octave is unchanged. No `sin` or `cos` is called.
- **The creases are rounded**: the mask takes the two nearest *things*' `u =
  (distance − clearance) / falloff` and meets them in the quadratic smooth
  minimum `s = a − h²k/4`, `h = max(k − (b − a), 0)/k`, `k = 0.5`
  (`Mask::smoothed`). `s ≤ a`, so nothing a recipe 2 mask holds flat is
  lifted; its gradient is a convex combination of the two, so the mask's
  bound `1.875/falloff` holds; the two least of a set are order-free. A
  thing is each box, sphere, marker and spawn, each route, all road
  triangles together and all sheet triangles together. The first build
  rounded between a sheet's own triangles too, which are many shapes at
  once nearly equally near: it lowered the ground in wedges out of shared
  vertices and left faint lines in `sig2scn1`'s wall falloffs. Parts of one
  thing now meet sharply, as before. **Two creases remain**: a sheet
  outline's own reflex corners (recipe 2's, unchanged), and a fainter kink
  where a third thing comes within the rounding of the nearest two (the
  runner-up changes there). Round `mcc1scn1`'s pads the net of creases is
  mostly gone (preview-head-2 against preview-base-1). The mask's shapes and
  clearances are recipe 2's.
- **What stays**: the seed (`RULE_VERSION` 1), the dressing's scatter seed,
  the strength control as the overall scale (the class amplitude times the
  strength, the broad forms broadened past the cap by recipe 2's breadth),
  and no per-map strength row. Recipes 1 and 2 are unchanged to the bit.
- **The simulation's band** (`ReliefSource::bound`) is now the peak,
  `amplitude + detail` (160 m at strength 20 on a 4 m class), not the
  amplitude, so rays are tested against the hills on top.
- The flight's log line names the regions, the hills' height and breadth,
  the peak and the measured cap, and gives the proven bound with the regions
  held still (61° at 20: the bound is no longer the cap).

**Recordings and the lever.** A flight records `relief_recipe: 3` (format
3). A client from N09 reads the format and refuses the recipe ("built by
recipe 3, which this client does not know"); one older refuses the format.
A recording with no field still replays under recipe 1, one naming 2 under
recipe 2, and one naming a recipe this build lacks (4) is refused.
`MERCS_RELIEF_RECIPE=1|2|3` is the lever; the launcher's `-ReliefRecipe`
defaults to 3. **Recipe 3 is the default for new flights** because it is the
owner's ask, the hills stay under the AI's walkable limit by measurement,
and every earlier recording keeps its own recipe.

**Cost, counted.** One height under recipe 3 takes 64 lattice hashes where
no hill site is within reach and 88 where one is: the warp's 2 octaves (8),
16 region sites (a jitter hash and a block hash each, 32, and a nine-entry
shuffle), the broad field's 6 octaves (24) and the hills' 6 (24). Recipe 2
takes 24. The rounded mask's grid reach grows from one falloff to 1.5, so
each shape sits in about 2.25 times as many grid cells. No pass, draw or
copy is added; timings are for the coordinator's quiet window.

**The steep material in the hills.** The steep band stays per material pair
(*10*), so on most maps rock fades in from 5° to 12°, and recipe 3's hills
(median 5-7°) cross it. Under N04's mask channel over N16's review cameras
(Mech's-eye views at borders, inside hill regions and on a walk into them;
`imports/remake/world/n16/mask-1/mask-census.json`), the world pixels with
the steep material full or blended at strength 20 go from 0% to 15% on
`bet1scn1`, 0% to 24% on `out1scn1`, 1.5% to 45% on `mcc1scn1` and 15% to
30% on `sig2scn1` (47% blended at 30). `lut4scn1`'s 15-30° band and its
masked play area keep it at 0.5%. Whether the hills want a steeper band of
their own is the owner's call.

**Checked** (N16, 2026-10-05):

- With the rule off nothing moves: 13 self-test frames of `sig2scn1`
  against the base build `f705c2ef`, 0 pixels in RGB under both world
  renderers and both presets; the soak's fingerprint is still
  `0x34f2504efea29458`; all 11 committed standard-run flights replay 70 of
  70. Recipes 1 and 2 at strength 20 match the base build at 20, 0 pixels
  each. The nearest-filter control differs (15.2 M pixels), and recipe 3
  differs from recipe 2 at 20 (26,589) and at 20 from 30 (24,905).
- `relief_recipe::tests::a_flight_past_the_cap_replays_over_its_own_recipe`
  now records recipes 1, 2 and 3 at strength 20: each replays 70 of 70, the
  three fly different flights (73, 57 and 62 impacts), recipe 2's and 3's
  recordings with the field struck drift at 5.0 s, and one naming recipe 4
  is refused.
- `--probe all sig2scn1 --mech catapult` passes under both world renderers
  with the rule off, at 1 and at 20 (the relief probes pin recipe 1).
- `mission_fight` (5) passes; `the_relief_built_ahead_changes_nothing_in_a_fight`
  now names its recipes: recipe 2 at 5 as before (46 shots on the relief),
  and recipe 3 at 20, held by differing from the flat floor, since that
  fight's shots come down on ground recipe 3 leaves level.
- `mission_collision` passes, with a new case over recipe 3 at strength 20
  on its three scenes.
- D3b's prop support check passes on `sig2scn1`, `bet1scn1`, `lut4scn1`,
  `mcc1scn1` and `out1scn1` at 20 and 30: every prop within 0.008 units of
  the drawn plane. Props refuse ground steeper than their 30°, as before.
- `mercs-terrain`'s tests: goldens for recipe 3's heights and weights, the
  regions' balance and smoothness, the turned noise's bound and measured
  share, the rounded mask (never higher than the sharp, order-free, one
  thing's parts sharp, the crease's bend cut a thousandfold), the measured
  cap over the made-up mission at strengths 1, 20 and 40 on rock (26.5° and
  27.9° at most) with a control that breaks it (50.1°).

### 12. T5: recipe 4, a rise of one width and no relief in the arenas; two steep bands (Proposed)

**The owner's decisions** on the terrain census (2026-10-13,
design review notes, "The terrain census"; "I'm happy to go with
your recommendations for these ones"): (3) no relief in the Solaris arenas
(sol5 and sol6 had 6 m of rock relief inside their walls) or on the space
stations; (4) "the rise from a mask's edge keeps a fixed width at every
strength, so the play area stays the same size and only the land beyond it
grows" (Q58); (5) two steep bands, one for the relief ground, one for the
archive's faces and authored sheets, Q25's variants then varying the relief
ground's only.

**Recipe 4** (`mercs_terrain::Recipe::V4`, now the current recipe) is recipe
3 with two changes; the broad forms, the hills, the regions, the turned
octaves, the rounded creases, the clearances and the seed are recipe 3's,
and in ground no mask reaches it is recipe 3 to the bit.

- **The masks' rise is 500 m at every strength** (`FIXED_RISE`), where
  recipe 3's is 100 m times the breadth (100 m at strength 1, 414 m at 20,
  622 m at 30 on a 4 m class).
- **No relief on the scenes `relief::held_flat` names**: every scene whose
  name starts `sol` (the six Solaris VII arenas) or `spa` (the three space
  stations). Of the nine, `sol5scn1`, `sol6scn1` (rock, 6 m a strength unit)
  and `spa1scn1` (snow) took relief before; `sol1`, `sol2`, `spa2` and
  `spa3` draw no floor and `sol3`, `sol4` are asphalt, class flat. The
  install refuses them (`NoRelief::HeldFlat`) and the flight's log says
  `relief: none under sol5scn1: recipe 4 holds it flat by rule: a Solaris VII
  arena: ...`; `Relief::new` itself is flat there under recipe 4, so the
  preview and any other builder agree. The flight still records `recipe 4`,
  so a replay holds the scene flat too; recipes 1 to 3 hold nothing flat.

**Why 500 m and not the starting 100 m.** At one width the rise's slope
grows with the height it climbs to. Measured with `relief-preview`'s new
`rise_census` (the slopes of the pixels with the mask strictly between 0
and 1, over the 6 km window round each mission, 4 m apart; `--rise` builds
recipe 4 at a candidate width), on `tra1scn1`, `lut4scn1`, `sig2scn1`,
`mcc1scn1`, `gra2scn1` and `bet1scn1`, then on all 59 maps with a floor and
relief:

| rise width | strength 30: the rise's p95 / max, worst map | share past the AI's walkable 40° at 30 |
| --- | --- | --- |
| recipe 3 (622 m at 30) | 10.4 / 25.8° (mcc1) | 0 |
| 100 m | 47.9 / 66.3° (sig2) | 0.7-11.4% on five of six maps |
| 200 m | 28.9 / 49.9° (sig2) | 0.7-0.9% (sig2, gra2) |
| 300 m | 19.3 / 39.1° (sig2) | 0 |
| 350 m | | 0; past 35° on sig2, gra2, buz1 at 30-40 |
| 400 m | 35.7° max (med1) | 0; 41.5° on med1 at 40 |
| 450 m | | 0; 38.1° on med1 at 40 |
| **500 m** | **34.3° max over all 59 maps at 30 and 40** (med1 at 40) | **0** |

So 500 m is the narrowest width tried that keeps every rise under recipe
3's measured cap of 35° (`MEASURED_CAP_DEGREES`, five under the AI's
walkable 40°) at every strength the Options row offers, on every map; the
whole ground is still held to that cap. The rise's slopes at 500 m, before
(recipe 3) and after, p95 / max:

| map | strength 5 | 20 | 30 |
| --- | --- | --- | --- |
| tra1scn1 | 7.9 / 14.0° → 3.0 / 6.5° | 7.5 / 18.0° → 7.1 / 16.4° | 9.0 / 23.4° → 9.7 / 25.0° |
| lut4scn1 | 5.4 / 12.0° → 1.8 / 4.8° | 6.2 / 19.5° → 5.0 / 17.3° | 9.3 / 22.8° → 11.5 / 24.0° |
| sig2scn1 | 8.4 / 18.1° → 2.1 / 5.7° | 9.3 / 21.4° → 7.6 / 18.6° | 8.7 / 21.6° → 11.3 / 25.7° |
| mcc1scn1 | 9.0 / 16.0° → 3.3 / 8.4° | 10.6 / 23.1° → 10.8 / 23.1° | 10.4 / 25.8° → 12.1 / 24.2° |

What this costs: below about strength 24 on a 4 m class (19 on sand, 16 on
rock) the
rise is wider than recipe 3's, so at the gentle start a mission's play area
is held lower for 500 m instead of 100 m; above it the rise is narrower than
recipe 3's and the land beyond grows taller nearer the play area, which is
the owner's ask. The play area is the same size at every strength.

**Recordings and the lever.** A flight records `relief_recipe: 4` (format 3,
as recipe 2 and 3). A client from N16 refuses the recipe ("knows 1 to 3"); a
recording naming 1 to 3 replays under its own; one naming 5 is refused.
`MERCS_RELIEF_RECIPE=1|2|3|4`; the launcher's `-ReliefRecipe` defaults to 4.
With ground detail off (the default in both presets) nothing moves; under
Classic, whose ground detail is off by default, nothing changes.

**Two steep bands** (`slope_materials::Surface`). The relief ground drawn in
the floor's place takes `RELIEF_BANDS` and `MERCS_RELIEF_STEEP`; the
archive's faces and the authored and remade sheets take `SHEET_BANDS` and
`MERCS_SHEET_STEEP` (the launcher's `-SlopeBand` and `-SheetBand`). Each
lever takes `map` (each pair's own row) or `<from>,<to>`. Both tables are
N09's per-pair `BANDS` today (Luthien's three at 15-30°, every other pair at
5-12°), so at the default every frame is as before. A material carries both:
`slope_band` in its block's third vector, as every shader reads it, and
`relief_band` in a sixth (the block grows from 80 to 96 bytes), which only
`terrain_ground.wgsl` declares and reads (`relief_weight`). Before T5
`MERCS_RELIEF_STEEP` moved both; the review tools that pinned it to `5,12`
now pin `MERCS_SHEET_STEEP=5,12` beside it, and `Review-SlopeMaterials.ps1`
passes its band to both.

**Checked** (T5, 2026-10-13; evidence under
`imports/remake/world/t5/w5-*`):

- At the default, every frame is the launch base's: 13 self-test frames of
  `sig2scn1` against `mercs-client-int-stage1b.exe`, 0 pixels in RGB with
  ground detail off under both world renderers and both presets, and 0 at
  strength 20 under recipe 3 on `sig2scn1` and `lut4scn1` (the two bands
  split, the relief ground's Luthien 15-30° included); the nearest-filter
  control differs by 15.5 M. The approved changes: recipe 4 at 20 on
  `sig2scn1`, 24,824 pixels (the rise); `sol5scn1` at 20, 318,341 (no
  relief).
- The bands, over N16's 16 cameras (`w5-eyes-1`): with the relief off,
  moving the relief ground's band moves 0 pixels on both maps, and moving
  both moves 52 on `sig2scn1` (its walls are steeper than 30°) and 17.7 M
  on `lut4scn1` (its valley faces); at strength 20 the relief ground's
  band alone moves 3.9 M and 2.5 M pixels, all on the relief ground.
- `--probe all sig2scn1 --mech catapult` passes under both renderers with
  the relief off and at 20. The soak's fingerprint is `0x34f2504efea29458`,
  unchanged (it runs the relief off); `mission_fight` (5) and
  `mission_collision` (4) pass under recipe 4; all 11 committed standard-run
  flights replay 70 of 70. `a_flight_past_the_cap_replays_over_its_own_recipe`
  records recipes 1 to 4 at 20: each replays 70 of 70, they fly different
  flights (73, 57, 62 and 61 impacts), recipes 2 to 4 struck of their field
  drift at 5.0 s, and recipe 5 is refused. D3b's prop support check passes on
  `sig2scn1`, `lut4scn1`, `mcc1scn1` and `bet1scn1` at 20 and 30 (0.0078
  units at most).
- `mission_collision` at strength 1 on `bet3scn1` counts 30,142 sustained
  contacts under recipe 4 against 3,160 under recipe 3, measured at the same
  head with only the recipe moved: one actor ends welded to a structure for
  29,121 updates, standing at `y = 0` on ground the masks hold flat, 7 m
  from where it ends under recipe 3. The original scene welds an actor the
  same way (`the_snap_still_welds`); the relief's change reached it through
  a different fight, not through the ground it stands on.

### 13. T6: every strength textured as strength 5, and no hard seam where the steep material changes (Proposed)

**The owner's words.** 2026-10-14, evening, on `sig2scn1` under recipe 4:
"the ground in sig2scn1 enhanced (strength 5, recipe 4: rise 500m) looks
better to me than the higher strengths thanks to the clear transition
between the terrain textures. I'd like to see more of that." Asked whether
strength 20 should copy strength 5's texturing: "yes, strength 20 can copy
strength 5's terrain texturing." And his Q25 of stage 1: "I did notice some
very harsh transitions in the terrain textures on lut4scn1 though as a
result of a sudden incline, so I'd say even at those harsh edges and sudden
inclines on the geometry, we should smooth the transition from one floor
material to the other so that it's not a sudden ugly swap at the seam
line." Per-scene band rows for `MCC1GROU` and `GRASS00`: "Yes", their
values after his terrain session.

**What differed between strength 5 and 20** (T6's diagnosis on
`wave5-stage2.exe`, N16's 16 cameras retargeted to each strength's own
ground plus the shading review's 20 views, 36 frames a run;
`imports/remake/world/t6/diag-1`). Only the relief ground's steep band.
Moving it out of reach (`MERCS_RELIEF_STEEP=89,90`) changes 0 pixels at
strength 5 on `sig2scn1` and 3,884,981 at 20: the map's rock
(`SIG1CLIF`, triplanar) laid in patches over the hills and up the rise.
Moving the faces' and sheets' band changes the same 10.7 M pixels at both
strengths, so the canyon walls take the same rock at 5 and 20. Why at 20:
`sig2scn1`'s class climbs 4 m a strength, and recipe 4's rise (one width)
and the hills (breadth 1 up to about strength 26) carry four times strength
5's slope at 20. `relief-preview`'s census over the 6 km window: past 5°,
0.01% at strength 5 (the steepest 6.3°) and 13.5% at 20 (the steepest
18.6°). Over all 59 maps with a floor and relief, the ground past 5° is
0.35% of the window at strength 5 on average and 16.6% at 20. On
`lut4scn1`, whose relief band is Luthien's 15-30°, the relief band moves 0
pixels at 5 and 121 at 20: its harsh transitions are the archive's faces
(below). The control: with the relief off there is no relief ground, and
the sheets' band moves the same pixels again.

**The rule** (`resident_world::terrain_texturing`). The relief ground's
steep weight is read from the slope the ground would have at strength 5's
height: its slope's horizontal part times `min(1, 5 / strength)`, in the
material block's `relief.z`, applied in `terrain_ground.wgsl`
(`texturing_normal`) to the pair's relief band, the legacy steep image's
band and N12's gate alike. The geometry, the light and the normal maps
keep the strength's own slope. Recipe 4's rise has one width and the hills
keep their breadth to about strength 26 on a 4 m class, so at strength 20
those read exactly as strength 5's; the broad forms, broadened with the
strength, read gentler. **It holds at every strength on every map**
(`relief-preview`'s new `texturing_census`, 59 maps at strengths 1, 5,
10, 20, 30 and 40, `t6/texcensus-1`): past strength 5 no map's texturing
slope is steeper, or past 5°, 12°, 15° or 30° in a larger share, than at
5; the steepest is 11.1° at 5 (`buz1scn1`), 9.2° at 20 and 5.1° at 40, and
the share past 5° is 0.35% of the window on average at 5, 0.04% at 20 and
none at 40. So past strength 5 the ground takes strength 5's texturing or a
little less of the rock; at or under 5 the rule is today's.
`MERCS_RELIEF_TEXTURING=<strength>` reads another reference; `relief` is
today's rule (the launcher's `-ReliefTexturing`).

**The seam** (`hardware/slope_seams.rs`, `world.wgsl`'s
`face_steepness`). On `lut4scn1` an archive face takes the steep band by
its own flat normal, so its weight is one value over the face: under the
mask channel a valley face at 0.7 of the stone sits edge to edge against
faces at 0.25 and 0, and its foot against the floor's 0. Now each corner of
a world face (not the floor's, not the sky's) carries the area-weighted
`|n_y|` of the faces of its chunk that meet at its position, averaged with
the floor's 1 where it lies on the floor's plane; an edge's steepness is
the mean of its two corners', the same from either side. A fragment keeps
its face's own `|n_y|` and, within **25 m** of an edge of its polygon,
takes a share of the edge's growing linearly to all of it at the edge (the
edges in reach averaged near a corner). So the stone fades over 25 m either
side of an edge instead of swapping at it, and a face wider than 50 m keeps
its own in its middle. T6 built 5 m; the owner flew it (2026-10-15): "it's
better, but not nearly enough, lets make the blend about 5x more gradual
than it currently is", so 25 m, and `MERCS_SLOPE_SEAM_WIDTH=<metres>`
(launcher `-SlopeSeamWidth`, held to 0.5-200) sets another for a flight. A vertical cliff's foot on the floor reads 0.5, 60°,
past every band, so a cliff still meets the floor in a line (the clear
transition the owner liked on `sig2scn1`); a face at 25° meets it at 18°.
Steepness rather than the normal is averaged, so a ridge's two faces keep
their slope over it. The remade sheets already took their weight from
smooth corner normals and the relief ground from its corners' slopes, so
neither changes; where the relief ground meets an archive face the masks
hold the ground flat, which is the floor's plane the face's foot is
averaged with. `MERCS_SLOPE_SEAM=hard` keeps each face's own weight (the
launcher's `-SlopeSeam`).

**Q25's rows** (`slope_materials::SCENE_RELIEF_BANDS`): the relief
ground's band per scene over its pair's row, for `MCC1GROU` on `mcc1`,
`mcc3`, `mcc5`, `mcc6` (sand desert), `mcc4` and `mcc7` (city) and
`GRASS00` on `bet1`-`bet5` (city) and `dou1` (stony), every row today's
5-12 band until the owner's terrain session picks. `MERCS_RELIEF_STEEP`
naming a band still overrides them; the faces and sheets keep
`SHEET_BANDS`. The flight's scene reaches the materials through
`terrain_texturing::for_flight`, called in `build_mission` beside N12's.

**Cost, counted.** No pass, draw, copy, bind group or map is added, and
no sample on the relief ground (one multiply and a normalise). A world face
in a paired material reads its corners' positions and steepness, four
storage words a corner, three to seven corners, and runs one point-to-edge
distance a corner, in the fragment stage; a face in an unpaired material,
the floor and the sky read nothing. The steepness buffer is 4 bytes a
world vertex (about 38 MB for a remade world's 9.6 M vertices), built
once a flight on the CPU from a hash of the corners' positions; one word
when the lever is `hard` or the world draws no materials. Under Classic
nothing is drawn with materials, so nothing changes. No BC7 map, recipe
or bake key changes, so the shipped cache (P6) needs no re-bake.

### 14. M8: the relief ground's material by height, shape and patch, without visible tiling (Proposed; the number a placeholder)

**The owner's words.** 2026-10-16, evening (Q1): "The current strength
looks fantastic on most of the green maps, we just need a bit more texture
variety in the terrain on those maps." That night, asked what should vary
the material (T5): "All three": height (valley floors against ridge
tops), shape (rock on ridgelines, dirt or darker ground in troughs) and
broad patches across flat ground; where the materials come from (T6):
"(b)", generated by the project as the remade textures are, no library;
how (T9): levers he flies live. And: "we occasionally have some repetition
in the tiled terrain textures currently so a bit more variety in the
textures used on the terrain in pseudo-random placement may help with
this also ... Buildings are exempt."

**What the ground draws today**, by surface (wave 5 at `7bc11c46`):

| surface | shader | its material | its repeat on screen |
| --- | --- | --- | --- |
| the relief ground (ground detail on) | `terrain_ground.wgsl` | the floor's pair: the shallow material planar in world `x`, `z`; the pair's rock triplanar by the relief band, read at strength 5's slope (*13*); N12's blend where its lever asks | 16 m (`MERCS_SLOPE_REPEAT`), both materials |
| the floor quad (ground detail off) | `world.wgsl` | the same pair's shallow material, planar | 16 m |
| the archive's terrain faces | `world.wgsl` | a paired image: shallow planar and rock triplanar by the sheets' band, blended over 25 m at a face's edges (*13*); an unpaired image: its own UVs | 16 m paired; the archive's UV repeat otherwise |
| the remade sheets (`sig2`'s canyon) | `world.wgsl` | as a paired face, from smooth corner normals | 16 m |

So every paired ground surface repeats one image every 16 m in a grid
aligned with the world's axes. How strongly a material shows it depends
on the blotches its image carries: of the six review maps' floors, the
contrast of the albedo's features larger than about 4 m (blurred at 2 m,
the standard deviation over the mean) is 0.026 for `SIG1GROU` (`sig2`),
0.016 `TRA1GROU` (`tra1`), 0.015 `MCC1GROU` (`mcc1`), 0.013 `OUT1GROU`
(`out1`), 0.012 `GRASS00` (`bet1`) and 0.003 `LUT1GRO1` (`lut1`)
(`imports/remake/world/m8/`, the tiling census and its contact sheet; the
other 35 ground recipes were not made). `sig2`'s laterite is the worst, as N12
found; the grass maps' repeat shows as stripes along the grid rather than
blotches.

**What it draws now** (`resident_world::terrain_variety`,
`hardware/terrain_variety.wgsl`), on the relief ground's paired shallow
layer only, each part on its own lever, a strength from 0 (off) to 2 with
1 the recommendation:

- **Height** (`MERCS_TERRAIN_HEIGHT_MATERIALS`). The relief is sampled
  once a flight into a field of 512 x 512 texels over 12.8 km about the
  start (25 m a texel, N12's mask's frame and storage binding): the
  ground's height less its mean over about 200 m (two box passes of 8
  texels), normalised by its 90th percentile over open ground with a floor
  of 4 m, so gentle ground stays plain. Valley floors take the family's
  variant (below); high ground a tone 10% paler. Not rock: the first
  iteration laid a little rock on the highest ground, and it covered the
  crests in broad sheets.
- **Shape** (`MERCS_TERRAIN_SHAPE_MATERIALS`). The field's curvature, the
  ground's bulge over its four neighbours 25 m away, normalised by its 95th
  percentile (floor 0.25 m): the pair's rock on the sharpest ridgelines,
  broken into outcrops by a 13 m noise and never all of the ground (75% at
  most), through the relief band's own triplanar rock; the variant and a
  tone 12% darker in troughs. A 50 m stencil (the first iteration) read the
  broad crests of strength 20's hills as ridges.
- **Patches** (`MERCS_TERRAIN_PATCHES`). The variant across flat ground in
  broad patches, a value noise of 230 m and 90 m about its middle, so
  about half the open ground lies in it.
- **Variants per patch** (`MERCS_TERRAIN_VARIANTS=<metres>|off`, 32 m).
  The ground is cut into cells on a lattice turned 36.9° and warped by a
  noise of 2.3 cells, so no join runs straight; each cell draws its
  material (and the variant) turned by its own angle, mirrored or not, and
  offset, from an integer hash of the cell (the same for every player and
  every frame; `shader-hash-integer`). The joins blend over 14% of a cell
  either side, the four cells' shares a product of each axis's, continuous
  everywhere and 1 inside a cell; each share is weighted by its layer's
  height (occlusion and brightness) to the power `8 x edge`
  (`MERCS_TERRAIN_EDGE`, 0.5), so a join reads as one material lying over
  the other rather than a cross-fade. A tangent normal read through a
  cell's turn `R` and mirror `M` bumps the ground by `M R n` (the
  derivation is in the module's account). This replaces N12's turned
  layer, which drew the material a second time in 90 m patches. **A
  rippled ground keeps its wind**: a recipe with a layer of wind ripples
  (the `mcc` maps' sand, `MCC1GROU` and `MCC2GROU`, and the `iva` maps'
  sastrugi, `IVA1GROU`;
  `mercs_texgen::variants::wind_aligned`) has its cells offset and turned
  by at most 4°, never mirrored. Turned freely, `mcc1scn1`'s ripples
  crossed from cell to cell (M8's review, `review-2`).
- **Macro variation** (`MERCS_TERRAIN_MACRO`). Brightness drifts by up to
  18% over 110 m and 420 m and saturation by 25% over 260 m, the roughness
  with the brightness.

Height and shape fade where the relief's masks hold the ground flat (the
field's alpha), so the ground round structures, roads and spawns keeps the
plain material.

**The family's variant** (`mercs_texgen::variants`). The pair's shallow
recipe made again under a new seed (an integer hash of its own), its broad
colour 210/256 of the recipe's (about 18% darker, the same hue: damper
earth, lusher grass, wetter sand) and its tonal range 10% wider. Its
generator, layers and colour ramps are the recipe's, so the variety keeps
the map's palette and never takes another family's look (T6). It is
derived in code, not committed: it names its original by the same key, so
the cache keeps it beside the recipe's maps under its own digest, and the
families table and the committed recipes are unchanged. Every tiling
ground recipe has one; a traced or keyed recipe has none, and a paired
material whose variant cannot be made draws its own maps in its place. It
rides in the slot N12's second material uses (bindings 9 and 10, its
albedo and a surface map of normal, roughness and occlusion); with M8 on,
N12's blend yields to it on the relief ground.

**Its tone per map family** (P8, wave 5 stage 5; the owner's Q14 of stage
4, 2026-10-18: "a drier or paler one per map family sounds fine to me").
The variant's broad colour no longer takes M8's 18% darker of the same hue
on every map; it takes its map family's tone (`mercs_texgen::variants`,
`Tone` and `Ground`), in integer arithmetic as the generator's sources:

| family (the recipe's own `kind`, T2's census) | ground recipes | paired floors (a variant drawn) | tone |
| --- | ---: | ---: | --- |
| grass (`grass`: turf, meadow, moss, foliage) | 9 | 9 | **drier**: half way to a straw grey of its own luma, then 10% lighter |
| soil (`dirt`: earth, loam, clay, gravel, scree, rubble) | 16 | 15 | **drier** |
| sand (`sand`: the `mcc` dunes) | 2 | 2 | **paler**: 15% of the way to its own grey, then 18% lighter, never more than half way to white |
| snow (`snow-ice`: `IVA1GROU`) | 1 | 1 | **paler** |
| ice (`snow-ice`: `SPAICE1`; P9) | 1 | 1 | **darker**, M8's (P9, the owner's Q11 of stage 5) |
| rock (`rock`: rock faces, crusts, the airless worlds' stone) | 12 | 1 (`GRA1GRO1`) | **paler** |

The families are the kinds the families table already gives every ground
recipe; no new grouping was invented. The first sheet (P8's
`sheets-runs-1`, `family`) took drier as 40% of the way to straw and 4%
lighter, and paler as a fixed 16% of the way to white: the dark soils'
patches (`tra1`, `sig2`) were all but unseen, and `gra1`'s dark red rock
turned a beige that read as another material, so drier was lifted and
paler made a lift relative to the colour (`family-2`). **Snow is the
exception the sheet shows**: a paler variant of a ground that is near white
already (`IVA1GROU`, `SPAICE1`) differs by about 2% and its patches hardly
show, where M8's darker variant read as shaded snow; it stays paler, as the
owner's words have it, and the choice is put back to him (P8's report).
`MERCS_TERRAIN_VARIANT_TONE=family` is the default; `darker` is M8's
variant to the byte (its recipe, digest and maps unchanged: the control);
`drier` and `paler` put every family in one tone (the launcher's
`-TerrainVariantTone`). The variety's strengths (the height's, the shape's
and the patches' parts) are M8's, unchanged. A tone is the variant's
recipe, so its maps are made once under their own digest, and their blocks
ship in the re-baked set (ADR 0047 decision 10, *Keyed by recipe*). Enhanced
only, as M8; Classic draws no materials.

**Ice its own family, and its slight sheen** (P9, wave 5 stage 6; the
owner's Q11 of stage 5, 2026-10-18: "snow should remain as it is currently,
I wouldn't alter it. Ice on the other hand can take on a darker shade and
we'll see how that looks. if you'd also like to give the ice a slight
reflective property, that would be welcome too"; the section a placeholder
for the coordinator to fold).

- **The census.** The families table's `snow-ice` kind holds two ground
  recipes. `SPAICE1` is **ice**: its original is a glazed, streaked pale cyan
  (`#daf2f8`, the table's "pale blue ice with lighter patches"), its recipe
  smooth sheets with fracture lines and trapped bubbles at a roughness of
  0.12, and it is the floor of `spa1scn1` and the terrain sheets of
  `spa2scn1` and `spa3scn1`, the three space stations under their black
  dome. `IVA1GROU` is **snow**: a soft near-white mottle (`#eaf3ff`, "near-white
  with faint blue flecks"), wind-packed drifts and sastrugi at 0.75, the
  floors and sheets of `iva1scn1` to `iva5scn1` and their random missions.
  No other recipe in the census reads as ice (`IVA1CLIF` and `MOU1GRO3` are
  rock with snow, `rock`).
- **The split** (`mercs_texgen::variants::Ground::Ice`, `ICE`): ice is told
  from snow by its original's key, named in a list of one, so the kind, the
  recipes, their digests and the relief's ground classes (`snow` for both)
  are unchanged; a test fails on any new `snow-ice` recipe until it is named
  one or the other. Ice's variant takes M8's darker tone: the same recipe,
  words and digest as M8's darker variant of `SPAICE1`. Snow keeps the paler
  tone, its variant's digest and blocks as P8 baked them; every other family
  is unchanged.
- **What the darker tone reaches today: nothing on screen.** A variant is
  drawn only by the relief ground and the remade sheets (M8, M9). All three
  stations are held flat (recipe 4's `held_flat`), so their floor is the
  flat floor quad, and `spa2scn1`'s and `spa3scn1`'s ice sheets are the
  archive's own faces; none of them draws a variant. Measured on the base
  build: `MERCS_TERRAIN_VARIANT_TONE=darker` against `family` changes 0
  pixels over the 13 self-test frames of each station. The variant is still
  planned, made and baked (two maps, keyed by its new digest), and would
  show if a station were ever given relief or remade sheets.
- **The sheen** (`resident_world::textures::ice_sheen`,
  `slope_materials.wgsl`'s `ice_sheen`, called by `world.wgsl`'s and
  `terrain_ground.wgsl`'s `with_material`): Enhanced only, presentation only,
  on an ice material's shallow layer (what the steep rock leaves of it),
  never on snow or another family. Toward grazing angles the ice takes a
  share of the sky's colour at the horizon (the mission's background, taken
  to the horizon as the remade Mechs' glass takes it), by Schlick's Fresnel
  from ice's index (f0 0.02) times the texel's smoothness, at most a quarter
  at strength 1; and the sun's highlight is added again as a soft lobe about
  its reflection (roughness 0.22, 0.35 of a highlight). On the stations the
  sky is black, so the ice darkens a little toward the horizon, as a polished
  surface under a black sky does, and brightens about the key light's
  reflection. `MERCS_ICE_SHEEN=off|<0-2>`, 1 by default (the launcher's
  `-IceSheen`); off is the look before to the pixel. It rides in the material
  block's two spare floats (`flags.w` the strength, `relief.w` the sky as
  24-bit display bytes): no binding, pass, draw, map or texture sample is
  added, and no recipe or shipped block changes. A sheen fragment adds one
  Fresnel and one more highlight evaluation; every other fragment one
  multiply and a branch.
- **Checked** (`imports/remake/world/p9/`, base `wave5-stage5-w10.exe`, head
  P9's build; the launcher's Enhanced and Classic dry-run environments, RGB,
  13 self-test frames a scene): `sig2scn1`, `iva1scn1` (the snow) and
  `bet1scn1` 0 pixels against the base; the three stations with the sheen
  off 0 pixels; with it on 2,227,051 / 2,203,863 / 683,821 pixels change
  (`spa1` / `spa2` / `spa3`; at most 22, 23 and 11 levels), all on the ice;
  Classic on `sig2scn1` and `spa1scn1` 0 pixels; the nearest filter, the
  must-differ control, 15,586,966 pixels. Sequences of 24 frames (a tilt from
  80 to 2 degrees below the horizon and a full turn at a Mech's eye) on each
  station, off and on side by side, are the share's `p9/sheen-1/*.mp4`.

**What reaches what.** The relief ground only. The archive's faces and the
remade sheets are not reached: their pairing is by image, so the same
rule would reach any structure dressed in a ground image ("Buildings are
exempt"), the height and shape fields are the relief's and not their own
geometry's, and `world.wgsl` is shared by every face. Their material block
is unchanged (`world.wgsl` declares five vectors of the eight), so they
draw as before; the floor quad with ground detail off is unchanged too.
Classic draws no materials: unchanged. **Since M9** (wave 5 stage 5, the
owner's Q15 of stage 4) the remade terrain sheets take it too, selected by
the sheet's draw rather than its image and with height and shape from their
own surface; the archive's faces and every structure stay as above. See
ADR 0049's M9 section.

**The shipped set (P7) and a first flight.** No recipe, key or bake entry
changes, so the shipped blocks stay valid. The variants are new maps: a
first flight with M8 on makes one variant per paired floor material (at
2048 three maps, as a recipe's), keeps it in the player's texture cache,
and encodes its BC7 blocks into the player's block cache, since the
shipped set does not hold them. A later bake (P7's `--probe bc7-bake`) of
the flown maps would add the variants' blocks; Q18's recipe-keyed blocks
would key them by the variant's digest. **Since P8 they do**: the re-baked
set holds every paired floor's variant (its albedo and its surface map,
keyed by the variant's recipe), so a first flight makes none of them.

**Cost, counted** (`MERCS_TERRAIN_VARIETY_DEBUG=samples` over the relief
ground's pixels of the review frames, the ground found by the `ground`
view). No pass, draw, copy, bind group or binding is added; the material
block grows from 96 to 128 bytes (two vectors only the ground's shader
declares). A relief-ground fragment samples, today, 4 maps (the paired
layer's albedo, normal, ORM and emission), plus 9 where the steep rock
shows. N12's landform blend took a mean of 6.4 on `sig2scn1` (p50 7, p95
9; its turned layer 3 more in its patches, its partner 2). M8 at the
recommendation takes a mean of 7.9 on `sig2scn1` and 8.4 on `bet1scn1`
(p50 6, p95 13 and 16, at most 30 at a cell's corner under the rock):
three maps a cell (one cell inside it, two on a join, four at a corner;
with joins of 14% a side, 1.6 cells on average), two more a cell where the
variant lies, the emission once, and the rock's 9 where the ridgelines
take it. With the variants off (`MERCS_TERRAIN_VARIANTS=off`) a fragment
takes the paired layer's 4 and the variant's 2 where it lies, 6 at most
outside the rock (N12's 9). Four storage words a fragment for the field, about 32 integer hashes
for the noises and one per cell and layer. The field is 1 MiB a paired
material, made in about 0.1 s on the texture thread (262,144 relief
samples on all cores); the variant's two maps are one material's more per
paired floor material, inside the budget on the six review maps (the
largest, `bet1scn1`, held 1,728 MiB of 3,072 before).

**Checked** (`imports/remake/world/m8/`, base `wave5-stage3.exe`, head
M8's build; RGB, alpha ignored). Lever off against the base: 0 pixels on
all six maps' review frames (133 frames: T6's cameras at a Mech's eye and
from 300 m, and the shading review's standard views) and in all 13
self-test frames of `sig2scn1` at relief 20. With M8 on, every pixel that
changes on the review frames lies on the relief ground (the `ground`
view's mask): 0 elsewhere on all six maps, so structures, roads, props,
the archive's faces and the sheets are unchanged. Classic, the CPU world,
and the GPU world with ground detail off: 0 pixels against the base. A
32-frame dolly at 1 m a frame (`sig2scn1`, `bet1scn1`) changes as smoothly
as the base's: the largest change between frames is 1.08 and 1.05 times
the median (the base's 1.03 and 1.02); nothing swims or pops.

**Levers** (the review launcher's `-TerrainVariety on|off`,
`-TerrainHeight`, `-TerrainShape`, `-TerrainPatches`, `-TerrainVariants`,
`-TerrainMacro`, `-TerrainEdge`, `-TerrainVarietyDebug`):
`MERCS_TERRAIN_VARIETY=off` is the look before M8, to the pixel;
`MERCS_TERRAIN_VARIETY_DEBUG=weights|ground|samples` draws the relief
ground as the parts' weights, in one colour (a mask for comparisons) or as
the texture samples it takes; `MERCS_TERRAIN_VARIETY_FIELD=<png>` writes
the flight's field.

### 15. R8: recipe 5, ridges, troughs and hills inside the play area; Enhanced on at 20; the AI over it (Proposed; section number a placeholder)

**The owner's words** (2026-10-16, night, the terrain follow-up questions,
terrain design review): T1, Enhanced on at
strength 20 by default, "Yes."; T3, where the new shapes go, "(b) and it
might require some improvements to the AI so that it knows how to navigate
those changes also. We'll keep this as an enhanced-only change."; T4, "(a)
and (c)": faces up to the 30° cap everywhere, and real cliffs inside the
play area (a successor's, R9; *Where a cliff goes*, below); T9, the shapes
"chosen live", as levers. And his Q1 of the same evening: "more ridges,
troughs, hills, cliffs ... I would say that generally strength 20 is the
right fit."

**Recipe 4 holds the play area flat.** Every marker and spawn keeps a 30 m
clearing and then a 500 m rise, so on every map but `sig2scn1` (whose canyon
floor is all sheets) the ground the missions are fought on is the floor's
plane, and the broad forms and the hills begin past it (the census: `lut4`,
`bet1`, `mcc1`, `out1` play areas within a few metres at 20).

#### Recipe 5 (`mercs_terrain::Recipe::V5`, the current recipe)

```text
height = recipe 4's height + limit(H × features(x, z), E(x, z))
features = P × (σ × ridges + ½ hills) / 1.5
```

Recipe 4's ground is kept to the bit (the arenas and stations held flat as
recipe 4 holds them), and a second field is added **everywhere, the play
area included** (`mercs_terrain::features`):

- **Ridges and troughs**: three octaves of a turned gradient noise (480, 240
  and 120 m times the breadth, each on its own lattice turn), each folded to
  `p(1 − |g|)`, which peaks along the long winding line where the noise
  crosses zero: three scales and three orientations of ridge line crossing.
  `p(u) = u ((1 − s) + s u)`, `s` the sharpness lever. A slow sign field
  `σ` (1.2 km) stands the lines up as ridges where it is positive and sinks
  them as troughs where it is negative, through level ground between.
  `noise::turned_gradient_noise` is new: eight unit directions (the
  diagonals' legs the literal `1/√2`), the quintic fade, `√2` to `[-1, 1]`,
  bit-identical as the rest; its gradient measured at most 2.784 per
  wavelength over three seeds (`GRADIENT_NOISE_BOUND` 3.0).
- **Hills**: round swells where a 400 m value noise is positive, half the
  ridges' share.
- **Presence** `P` (1.6 km): patches of featured and plain ground, its
  threshold the density lever.
- **The height** `H`: a quarter of the amplitude the strength asks, up to
  30 m (`FEATURE_SHARE`, `FEATURE_CEILING`), times the size lever: **20 m
  at strength 20 on a 4 m class**, 25 m on sand, 30 m on rock, 5 m at
  strength 5.
- **The breadth** stretches every wavelength so the field's *measured*
  steepest slope is the 30° cap (the owner's T4 (a)): its proven gradient
  bound per unit of height (`features::unit_gradient_bound`) times its
  measured share (0.355 over 6.4 km of 24 scenes at the levers' corners,
  `MEASURED_SHARE` 0.36), never under a third (the shortest ridge 40 m, ten
  of the simulation's 4 m steps), so a low strength makes low features
  rather than fine ones. 0.47 at strength 20 on a 4 m class.
- **The clearings and the envelope** (the brief's "their clearances
  stated"): what a mission placed is held flat for a clearing round it,
  **structures, pads and every placed collider 10 m, roads 5 m either side,
  vehicle routes 15 m either side, nav markers in use and every actor's
  spawn 30 m, authored sheets to their edge** (`features::CLEARANCES`, the
  same shapes recipe 1's masks take from `mercs_app::relief_masks`), no
  longer the whole play area; past a clearing the features may rise or fall
  no faster than **25°** (`ENVELOPE_TAN`, a smoothed distance with an 8 m
  bend), out to the reach where the envelope passes `2H` (90 m at 20 m).
  `limit(f, e)` is `f` while `|f| ≤ e/2` and bends to `±e` beyond
  (`e − e²/4|f|`); its gradient is `a² ∇f + (1 − a) ∇e` with the weights
  summing to at most one, so the features are never steeper than the
  steeper of the field and the envelope. Within a clearing a height is
  exactly `+0.0`, so the simulation's flat cells and the drawn floor are as
  before there.

**Past the rise the features stand at half their height**
(`FEATURES_BEYOND`): where recipe 4's ground stands at its own full height
(the mask's one) the broad forms and the hills are measured to 35°
together, and the features' 30° faces on top of them stacked past it
(`relief-preview` put 35.5° between 4 m samples on `mcc1scn1` at 20 before
it); through the rise they fade by the mask, and in the play area recipe 4
holds flat they keep their full height.

**Measured caps** (`relief::tests::recipe_5_holds_its_measured_caps`, 4 m
triangles over the made-up mission's 4.8 km, dirt and rock at strengths 5,
20 and 40 and the levers' corners): the steepest anywhere 30.2° (rock at 40,
size 4), under the ground's 35° (`MEASURED_CAP_DEGREES`, the AI's 40° less
five); in the play area recipe 4 holds flat, 26.7° at most. At the defaults
on dirt at 20: 21.7° anywhere and in the play area. Over the 59 maps that
take relief at strength 20 (`relief-preview`, 4 m samples over the 6 km
window): the steepest 35.0° (`buz1scn1`, rock, 35.04° between two samples
in its play area's box), then `gra1scn1` 33.1°, `gra3scn1` 31.1°,
`mcc1scn1` 30.2°; the 95th percentile 10.3° on average. Recipe 4's at 20 on
the review maps: 18.6° to 26.6°.

**The levers** (the owner's T9 (b)): `MERCS_RELIEF_FEATURES=<size>,
<sharpness>,<density>` (defaults `1,0.5,0.6`; size 0.25-4 scales height and
breadth together, so the slope stays at the cap; sharpness 0-1 the crests;
density 0-1 the share of featured ground), the launcher's `-ReliefFeatures`;
`MERCS_RELIEF_RECIPE=4` back to T5's ground (`-ReliefRecipe 4`).

**Recordings.** A flight records `relief_recipe: 5` (format 3, as 2 to 4)
and its levers (`relief_features`, `size,sharpness,density`); a replay pins
both. A recording of recipe 5 with no levers replays at the defaults; one
naming recipe 6 is refused ("knows 1 to 5"); a client before R8 refuses
recipe 5 by the same rule. `relief_recipe::tests::
a_flight_past_the_cap_replays_over_its_own_recipe` records recipe 5 at the
defaults and at size 2: each replays every checkpoint, the two fly
different flights, and the size-2 recording with its levers struck drifts.

**The simulation's band** (`ReliefSource::bound`) is the peak, now recipe
4's plus `H` (180 m at 20 on a 4 m class), so rays are tested against the
features on top.

#### Enhanced on at 20 (`RULE` version 29, a placeholder)

`Rules::ENHANCED` takes `ground_relief: Detailed` at strength 20; Classic
keeps the flat floor. The full ADR 0019 plumbing: the RULE chunk (version 29
appends the AI's byte, below; the relief's switch and strength are version
12's), a career saved before it taking its column (`save::take_corrections`:
the relief on at 20 where it stored the old off at 1 and its rules are not
Classic's; one that set the relief keeps it), a recording replaying as
flown (the relief as stored), `Overrides` and `resolve`, the client's
`FlightRules`, `MERCS_RELIEF=off` back to the flat floor (Custom), the
launcher's `-Relief` now `''` by default (the rules' column; its Classic
block sets `MERCS_RELIEF=off`). **`StandIns::ground_relief` stays off in
every harness.**

#### The AI over the relief (`Rules::relief_ai`, the same `RULE` version)

**Measured before it was built** (`mercs-app`'s `relief_ai` instruments:
eight maps, the flat floor, recipe 4 and recipe 5 at strength 20, the
Enhanced stand-ins, the player held still or advancing at 0.6 and firing,
two minutes; the AI's decisions counted, the outcomes one sample each).

- **Walking.** Every AI Mech sent on a forced `go-direct` leg to its
  group's farthest marker within 1.5 km walked the same path to the metre
  on recipe 5 as on the flat floor, arrived at the same tick, stalled and
  touched the world as often (`mcc1`, `tra1`, `out1`, `rog1`: 2/2, 3/4,
  3/6, 1/1 legs arrived on every ground); it only climbed more (`mcc1` 64 m
  flat, 114 m on recipe 5). The relief is under the walkable 40°
  everywhere and the drive takes no slope term, so the recovered steering
  needs nothing. The level avoidance probe does stop on rising relief
  (the recovered dismissal's "a walkable hit stops the pass": 9 to 116
  hits a run), with no measured consequence; it is counted and left.
- **Line of fire.** Enhanced holds an AI's fire while the world is in the
  way (ADR 0035), and a ridge is the world. With the player advancing,
  the relief held **51.9% of the AI's granted shots on `sig2scn1`** (492 of
  948; 0% on recipe 4), 19.7% on `lut1scn1`, 5.7% on `out1scn1`, 9.6% on
  `rog1scn1` (5.1% on recipe 4), in runs of 13.9 s ended and one still
  held at 64 s when the run stopped: an actor in `attack` standing off
  behind a crest for as long as its manoeuvre lasts.

**The rule** (`mercs_sim::mission_runtime::relief_ai`, a child module above
the recovered steering; no `classic_*` function edited): under
`ReliefAi::Aware`, an actor in `attack` whose granted shots the relief has
held for two seconds in a row (`REGAIN_TICKS`, 362) has its manoeuvre torn
down as a deadline would and the recovered selector's own close arm (2,
close to 55 m) requested, as manoeuvre 9's queued jump is. The trigger's
order and draws are the recovered `fire_decision(..) &&
!line_of_fire_blocked(..)`'s. `ReliefAi::Recovered`, Classic's and every
harness's, counts and changes nothing.

| map, player advancing | relief-held shots, recovered | Enhanced's rule | longest held run, recovered | Enhanced's rule | closes |
| --- | --- | --- | --- | --- | --- |
| `sig2scn1` | 51.9% | 25.9% | 13.9 s (one still open at 64 s) | 2.5 s | 8 |
| `lut1scn1` | 19.7% | 15.8% | 4.3 s | 2.3 s | 2 |
| `out1scn1` | 5.7% | 5.7% | 8.1 s | 4.8 s | 1 |
| `rog1scn1` | 9.6% | 9.6% | (runs in `target`) | the same | 0 |

`rog1scn1`'s runs are in `target`, which already drives at its target; an
actor held there was standing against the world (the same 400 world
contacts on the flat floor). Guarded by `relief_ai::
an_aware_ai_closes_on_a_crest_that_holds_its_fire`. `MERCS_RELIEF_AI=
recovered` (or `aware`) against the column is Custom; the launcher's
`-ReliefAi`.

#### The reachability census

`mercs-tool relief-reach` walks every mission scene on foot over a 4 m grid
round its play area, from the player's spawn and from each AI group's
first, to every spawn and every marker in use, on the flat floor and on the
relief a flight builds (recipe 5 at 20 by default): a step reads the
support as a walker at its height does and is refused past the AI's 40° or
where a structure stands across a Mech's body. The Solaris arenas and the
space stations are left out (T5's rule). **Over the 59 scenes that take
relief (the 40 campaign slots draw no floor), 6,490 pairs: 5,766 reached on
the flat floor and the same 5,766 on recipe 5 at 20; none walled in.** The
724 the flat floor does not reach either are the archive's own (markers on
mesas and roofs, groups inside walled compounds: `rec1scn1` 141, `sig1scn1`
97, `lut3`/`lut6`/`mcc2scn1` 51-53). **The control**: the same walk refused
every step past 5° walls in 341 pairs on five of the six review maps
(`tra1scn1`'s play area is all authored sheets, flat-held), so a census
that reads none at 40° has measured something.

#### Where a cliff goes (T4 (c), R9's)

A cliff is a riser past the AI's 40°, so it cannot be a term of the
features' field, which its breadth holds to the cap. It is a step added
after the envelope's limit: `height += cliff(x, z) × reach`, where `reach`
is the clearings' `Mask::reach` (zero in every clearing, one past the
envelope), so no spawn, marker or structure is walled in by construction;
its own field can be a terrace of the features' sign field (a riser where
`σ` crosses a threshold, a presence of its own), and recipe 6 is the new
number. The probe's stop on walkable relief does not reach a cliff (its
normal is past the dismissal), so the AI steers round it as round a wall;
`relief-reach` proves every pair still reached, and `relief_ai`'s drive
measures the detours.

**Checked** (R8, 2026-10-17; evidence under `imports/remake/world/r8/`):

- **Classic and every default but the ground are the base's**: 13 self-test
  frames of `sig2scn1` against `wave5-stage4.exe` (this branch's base
  code), 0 pixels in RGB under Enhanced at strength 20 on recipe 4, under
  Enhanced with ground detail off, and under Classic (the launcher's
  Classic block); the approved change, Enhanced's default (strength 20,
  recipe 5), is recipe 5 at 20 to the pixel and differs from recipe 4 at 20
  by 82,094 pixels; the nearest filter's control differs by 15,583,222.
- `--probe all sig2scn1 --mech catapult` passes under both world renderers
  with ground detail off and at 20 (the relief probes pin recipe 1).
- All 11 committed standard-run flights replay every one of their 70
  checkpoints. `relief_recipe::tests::a_flight_past_the_cap_replays_over_
  its_own_recipe` records recipes 1 to 5 and recipe 5 at size 2: each
  replays 70 of 70, recipes 2 to 4 struck of their field drift at 5.0 s,
  recipe 6 is refused. The soak's fingerprint is `0x34f2504efea29458`,
  unchanged (its harness flies the relief off and the recovered AI, and the
  fire gate asks the recovered decision and line in the same order with the
  same draws). `mission_fight` (5), `mission_collision` (4, the strength-20
  case now over recipe 5) and `relief_ai`'s guard pass.
- Review frames (`r8/evidence-1`): six maps from R8's play-area cameras and
  T6's, recipe 4 at 20 as row one and recipe 5 at 20 below, each camera on
  its own run's ground; top-downs of both; the reachability census and its
  control; the slope census over 59 maps.

### 16. R9: recipe 6, real cliffs in the play area; no AI rule needed (Proposed; section number a placeholder)

**The owner's words** (2026-10-16, night, terrain design review):
T4, "(a) and (c)": faces up to the 30° cap everywhere (R8's recipe 5) and
**real cliffs inside the play area**, past the AI's 40°, that block Mechs
and that the AI steers round, no spawn, nav point or objective walled in;
Enhanced only (T3). Stage 4 (2026-10-18): recipe 5's levers stay as they
are (Q20), half height past the rise (Q21), no slope rule for the ridges'
rock (Q22), the AI's 2 s close as built (Q23); no cliffs on lut4's remade
sheets (Q16: cliffs belong to the relief); R9 beside P8 (Q26).

#### Recipe 6 (`mercs_terrain::Recipe::V6`, the current recipe)

```text
height = recipe 5's height + C × P × S(d / W + ½) × q
```

Recipe 5's ground to the bit (`relief::tests::recipe_6_is_recipe_5_with_the_cliffs`;
with the cliffs' height at 0 it is recipe 5 everywhere), and a terrace on
top (`mercs_terrain::cliffs`):

- **The riser's line**: where a gradient noise of its own (`LINE_WAVE`,
  1.6 km at the features' breadth, 750 m at strength 20 on a 4 m class)
  crosses zero, the long winding lines recipe 5's ridges are drawn along;
  its positive side stands up. R8's suggestion, a threshold of the
  features' sign field `σ`, was built first: `σ` is value noise, and its
  zero lines drew rounded squares that read as the lattice from above.
  `d` is the signed distance from the line, the noise over its own
  gradient (`noise::turned_gradient_noise_gradient`, the formula's exact
  derivative, its value the noise's to the bit), never over less than half
  a unit per wavelength, so where the noise crosses zero slowly the riser
  widens and lies down.
- **S**, the quintic fade over the riser's width `W`: 8 m at the default
  steepness (12 m to 4 m by the lever); its steepest is `1.875 C / W`, 74°
  for 15 m over 8 m.
- **P**, the cliffs' presence: a 1.5 km value noise past a threshold (the
  frequency lever), so a riser comes in from nothing over a few hundred
  metres, stands at its height and goes again: broken bands and scarps.
- **C**, the cliffs' height: three quarters of the height recipe 5's
  features take from the strength, times the height lever: **15 m at
  strength 20 on a 4 m class**, 18.75 m on sand, 22.5 m on rock. A Mech's
  swept world query runs at its clearance over its feet (the `ATLAS`'s
  8.18 m, the tallest), so a riser lower than that is a ledge it steps up;
  15 m is past every chassis.
- **q, the clearings' ramp**: **0 within every clearing and the features'
  envelope round it** (structures 10 m, roads 5 m, vehicle routes 15 m,
  markers in use and spawns 30 m, then the envelope's reach, 90 m at 20),
  rising straight to 1 over 150 m past it (`CLIFF_RAMP`), a second smoothed
  mask of the same clearances. Nothing a mission placed stands under, on or
  against a cliff. **The first build multiplied the cliffs by the
  envelope's own reach** (R8's handoff): a spawn on the terrace's high side
  then sat in a pit whose walls took the envelope's 25° and the terrace's
  rise together, past 40° all round, and `relief-reach` found
  `dow2scn1`'s spawn and marker 4 walled in (its walk drawn,
  `walk-dow2scn1.png`). With the ramp past the envelope, none.
- **Full height past recipe 4's rise.** Halving the cliffs there as the
  features are (Q21's rule) was built and measured: the half factor's own
  gradient through the rise added 1.4° on `buz1scn1`'s steepest rise. The
  terrace adds no slope where it is level.

**Levers** (T9 (b)): `MERCS_RELIEF_CLIFFS=<height>,<frequency>,<steepness>`
(defaults `1,0.5,0.5`; height 0 to 2, 0 none), the launcher's
`-ReliefCliffs`; `MERCS_RELIEF_RECIPE=5` (`-ReliefRecipe 5`) is the ground
before. **The levers' top corner can wall pairs in**: at `2,1,0.5`
`relief-reach` walls in 8 pairs on `bet1scn1` and `buz1scn1` (of 8 maps
walked); the defaults none.

**Recordings.** The cliffs' levers ride in `Features`; a recording of
recipe 6 carries `size,sharpness,density,height,frequency,steepness` in
`relief_features` (recipe 5's carry the three shapes, as R8's), and a
replay pins them. A client before R9 refuses recipe 6 ("knows 1 to 5"); one
naming recipe 7 is refused by R9's. **No RULE version**: the recipe is not
part of the rules. RULE 29 carried the relief at 20 and the AI's rule; the
recipe is `Recipe::CURRENT`, recorded per flight, as R8's recipe 5 was.
Classic flies the flat floor, so it never meets a recipe.

**What a cliff does in the simulation.** Its riser is past the swept
query's ground contact (`0.7071`, 45°), so a Mech walking into it is met as
at any wall: reflected, slid along it by a quarter of its remaining travel
(`relief_cliffs::a_mech_walking_into_a_cliff_stops_and_slides`: on
`bet1scn1` the player's Mech driven at full throttle at the nearest cliff
stops 2.8 m short of the riser's line square on and 4.0 m short at 30° off,
in contact 108 and 176 ticks, sliding 15.5 m along the face on the oblique
walk; on recipe 5 the same walks cross the line by 182 m and 154 m). It
rose 7.9 m on the way in, up the low ground and the riser's foot, where
the fade is still under 45°. A Mech walking off a cliff's top falls, as off
any edge. The AI's
avoidance probe meets the riser past the walkable dismissal (`cos 40°`) and
steers round it as round a wall.

**Measured** (`relief-preview` on the simulation's lattice, 4 m samples
over the 6 km window round each play area, both halves of each cell, 59
maps at 20): risers to 72-79°; **0.49% of the window past 45° on average,
0.15% of the play areas**; 20 of the 59 maps hold no cliff in the play
area (cities and sheet-floored valleys whose clearings and their ramps
cover it: `tra1scn1`, `out1scn1`, the `lut` valleys, `gra1`/`gra3`...).
**Off the risers** the ground stays recipe 5's but where the terrace's own
presence and ramp slope it: at most 3.3° more anywhere, and past 35° only
at one cell of `buz1scn1` (below). On the review maps: `bet1scn1` 26.0°,
`sig2scn1` 29.2°, `mcc1scn1` 30.1°, `out1scn1` 26.5°, `lut1scn1` 26.9°.

**The reachability census** (`mercs-tool relief-reach --recipe 6`): **59
scenes, 6,490 pairs, 5,766 reached on the flat floor and the same 5,766 on
recipe 6 at 20: none walled in.** The controls: the 5° walk walls in 353
pairs on five of the six review maps (`tra1scn1`'s play area is all
sheets); the levers' top corner (`--cliffs 2,1,0.5`) walls in 8, so the walk
meets the cliffs as walls. The census proves the 59 scenes at the defaults,
not every placement: a random contract's mission is not walked, and a line
can close round a clearing far enough out.

#### `buz1scn1`'s 35.04°: found and measured

R8's census read 35.04° between two 4 m samples on `buz1scn1` at 20 (rock),
over the measured cap. **The cause: `relief-preview` sampled its window off
the simulation's lattice**, its pixels' centres 2 m from the vertices the
simulation's triangles join, where the function is smooth between points
no triangle joins; and it measured one half of each cell. **On the
simulation's own triangles recipe 5's steepest is 34.93°**, in recipe 4's
rise on rock (recipe 4 alone 31.8° there, the features' term 6.8° more).
`relief-preview` now moves its window onto the lattice when a pixel is a
whole number of steps (`Region::on_lattice`) and measures both halves, and
`relief_cliffs::buz1_s_steepest_ground_stays_under_the_measured_cap` holds
recipe 5 under 35° on the simulation's triangles. **On recipe 6 the same
cell reads 35.06°**: the terrace stands 13 m tall there with its presence
coming in (0.88), and its own slope adds 0.13°. It is the only ground off
the risers past 35° on the 59 maps (the next `gra1scn1`, 32.95°); the test
holds recipe 6 within a quarter of a degree of recipe 5 there and under the
AI's 40°. Bringing it under needs the terrace level where recipe 4's rise
is steepest, a question for the owner.

#### The AI over recipe 6: measured, nothing to change

`relief_ai`'s two instruments on recipe 6 beside recipe 5 (eight maps, the
Enhanced stand-ins, two minutes, the player held still and advancing),
counting contacts within 12 m of a riser and drops of more than 6 m:

| map, player advancing | world contacts, recipe 5 / 6 | of them at a cliff | relief-held shots | nav legs | drive legs arrived (mean) |
| --- | --- | --- | --- | --- | --- |
| `sig2scn1` | 4 / 4 | 4 | 25.9% / 25.9% | - | - |
| `mcc1scn1` | 306 / 330 | 173 | 0% / 0% | - | 2 of 2 (72 s) / 2 of 2 (72 s) |
| `lut1scn1` | 7 / 7 | 0 | 15.8% / 15.8% | - | - |
| `rog1scn1` | 400 / 400 | 0 | 9.6% / 9.6% | - | 1 of 1 (109 s) / 1 of 1 (109 s) |
| `tra1scn1`, `out1scn1`, `dou1scn1`, `bet1scn1` | the same on both | 0 | the same | `tra1` 7 / 4 / 0 both | the same |

Every count but `mcc1scn1`'s contacts is recipe 5's to the unit: the play
areas' clearings and ramps keep the cliffs off the AI's paths, and where an
actor meets one (`mcc1scn1`, one actor sliding along a riser about a second
in all) it slides as at a wall, its stalled seconds unchanged (31). The
drive's forced legs arrive on the same tick, rog1's rogue's included (109
s, its timed legs reached in time). **No rule is added**: `ReliefAi`
(RULE 29) is unchanged and no RULE version is taken.

#### How a cliff looks: the cliffs' own slope chooses their material

T6's rule textures the relief ground by the slope it would have at
strength 5 (`× 5 / strength`), so at 20 a riser read a quarter of its
slope: on Luthien's 15-30° band (`lut1scn1`) the face took the floor's
gravel, not the map's rock (`r9/evidence-*/d`, `cliff-texturing.png`).
Each relief vertex now carries the cliffs' share of its slope beside the
ground's (`terrain_tiles::heights_and_slopes_parted`, from
`Relief::height_parts`), and `terrain_ground.wgsl`'s `texturing_normal`
takes the cliffs' share whole and the rest at the reference strength's, so
**a riser takes each map's steep rock at any strength, and recipe 5's
ridges keep T6's rule** (Q22). Where no cliff stands the share is zero and
the normal is T6's to the bit: recipe 6 with no cliffs draws recipe 5 to
the pixel. `MERCS_RELIEF_CLIFF_TEXTURING=relief` textures the cliffs by T6's
rule (a comparison lever). **Cost, counted:** the slope buffer grows from 8
to 16 bytes a vertex (4,096 slots of 289 vertices: 9.5 MB more), one more
varying, two multiplies and two subtractions a fragment; no pass, draw,
copy or binding is added. A height under recipe 6 takes up to eight more
lattice hashes and, where a terrace stands, one more mask query.

**Props** (D3b's support check refuses ground past 30° and a footprint
across a step): on the review maps recipe 6 places 0.2% to 1.4% fewer props
than recipe 5 (`bet1scn1` 406,009 of 411,920 candidates against 411,906;
`sig2scn1` 309,510 against 311,880; `mcc1scn1` 26,446 against 26,614;
`tra1scn1` 20,049 against 20,278; `out1scn1` 402,439 against 403,127;
`lut1scn1` 59,703 against 60,268): the risers and a footprint either side
of them are bare.

**Checked** (R9, 2026-10-18; evidence under `imports/remake/world/r9/`):

- **Every default but the ground is the base's**: 13 self-test frames of
  `sig2scn1` against `wave5-stage4-r8.exe` (code `b702d357`), 0 pixels in
  RGB under Enhanced on recipe 5 at 20, with ground detail off, and under
  Classic (the launcher's Classic block); recipe 6 with no cliffs is
  recipe 5 to the pixel; Enhanced's default is recipe 6 at 20 to the pixel
  and differs from recipe 5 by 503 pixels (a distant cliff); the nearest
  filter's control differs by 15,591,174.
- `--probe all sig2scn1 --mech catapult` passes under both world renderers
  with ground detail off and at 20.
- All 11 committed standard-run flights replay every one of their 70
  checkpoints; the soak's fingerprint is `0x34f2504efea29458`, unchanged
  (its harness flies the relief off); `mission_fight` (5) and
  `mission_collision` (4, the strength-20 case now over recipe 6) pass,
  with `relief_ai`'s guard.
- Review frames: six maps from R8's play-area cameras, T6's and two cliffs'
  each, recipe 5 at 20 as row one and recipe 6 below; top-downs with the
  risers in red; the cliffs' texturing before and after on three maps.

### 17. L10: under Enhanced a walkable rise no longer hides a wall from the AI's probe (Proposed; section number and `RULE` version placeholders)

**The owner's words** (stage 6's Q10): "Sgt Unther (Dead-Eye) gets stuck on
some of the geometry on tra3 along the way to Nav Alpha, so we'll likely
either want to correct his routing there or smooth that edge."

**Measured before it was built** (his flight replayed with no window,
`l10_route_tests`; [geometric-rollout.md](../world-assets/geometric-rollout.md),
*Dead-Eye on tra3*): Dead-Eye climbs `TLADUNI` and presses at full throttle
into its 47.3 degree face (the archive's, past the 45 degrees a Mech's feet
hold) for the rest of the flight. L10's carve (ADR 0049's L10 section) makes
the remade face the archive's wall again (a Mech driven at it from sixteen
bearings: archive 85 updates against it, L9a's carve 446, L10's 91) and he
is still held there. **The cause is the recovered probe**: it runs level from
the actor's feet (`0x1006484C`), so climbing the 29 degree face below the
wall it meets that face first, and a hit on ground the actor may walk over
ends the pass (the dismissal at `0x10064806`, `steering::classic_avoidance_pass`):
the wall further up is never probed and nothing turns him. R8 counted those
stops on the relief and found them costless; here one is not.

**The rule** (`Rules::ai_probe`, `RULE` version 37;
`mercs_sim::mission_runtime::relief_ai::AiProbe`; no `classic_*` function
edited): under `AiProbe::Ground`, Enhanced's, the recovered probe runs as
it is, and **only where its nearest hit is ground the actor may walk over**
(where the recovered pass would stop) a second ray is cast along the ground
underfoot, two metres over the actor's feet and tilted by the grade across
five metres about it (held to the walkable 40 degrees; read under a walkable
rise's height, so no roof or wall top tilts it), against the scenery; its
nearest face the recovered dismissal does not accept is the hit the pass
steers by, with the recovered sides, crawl and refresh. Anywhere else the
recovered probe's answer stands, so on level ground and wherever no wall
stands up a slope nothing changes. `AiProbe::Level` is Classic's and every
recording's made before the version; `MERCS_AI_PROBE=level` (or `ground`)
against the column is Custom.

**What it changes** (`relief_ai`'s instruments, recipe 6 at strength 20 with
`ReliefAi::Aware`, the probe the only thing moved; a fight is one sample,
the drive the controlled leg; stalled = commanded half throttle a whole
second and moved under 3 m):

| map | drive: legs arrived of legs, level / ground | stalled s, level / ground | world contacts, level / ground |
| --- | --- | --- | --- |
| `mcc1scn1` | 2 of 2 / 1 of 2 | 0 / 0 | 0 / 13 |
| `tra1scn1` | 3 of 4 / 3 of 4 | 0 / 0 | 70 / 58 |
| `out1scn1` | 5 of 6 / 6 of 6 | 93 / 0 | 1,503 / 6 |
| `rog1scn1` | 1 of 1 / 1 of 1 | 0 / 0 | 0 / 0 |

| map, fight | stalled s of commanded, level / ground | world contacts, level / ground |
| --- | --- | --- |
| `sig2scn1`, the player advancing | 14 of 90 / 14 of 89 | 5 / 0 |
| `mcc1scn1`, advancing | 18 of 113 / 6 of 88 | 71 / 28 |
| `rog1scn1`, advancing | 51 of 189 / 0 of 178 | 320 / 80 |
| `rog1scn1`, held still | 21 of 180 / 0 of 190 | 258 / 24 |
| `lut1scn1`, held still | 1 of 90 / 11 of 126 | 35 / 190 |
| `tra1`, `out1`, `bet1`, `dou1`, the rest | the same | the same |

Stalls and contacts against the world fall where an actor met a wall up a
slope (out1's drive, rog1's fights) and are unchanged where none stands;
mcc1's drive lost one leg (not arrived in the two minutes; the other in
92 s, the level probe's two in 72 s mean; why is not measured) and lut1's
held fight stalled 10 s more: one sample each. **Dead-Eye's flight, replayed over
L10's dunes**: with the level probe he is held from 56 s to the end (324 m
walked, 126 updates against the world); with Enhanced's he turns along the
wall at 60 s, is clear by 75 s and walks on (510 m, 21); over the archive's
own sheets his line misses the wall either way (697 m, 0). Over L9a's carve
he still struggles (387 m, 76): the facets, which L10's carve removes.

### 18. Recipe 8: the held-flat scenes held flat again (item 6 of the next ten, 2026-11-13; Built)

**What was wrong.** T5's `held_flat` (section 12's recipe 4, the owner's
terrain census decision 3: "No relief in the Solaris arenas ... or on the
space stations") names the recipes it applies to, `V4 | V5 | V6`. Recipe 7
(item 11, `bb982c0e`, 2026-10-25, ADR 0103) taught every other predicate of
the enum its new member (`regional`, `shape`, the masks' rise) and missed
this one, so under recipe 7, the current recipe since then, nothing was
held flat: the three held-flat scenes with a floor, `sol5scn1`, `sol6scn1`
and `spa1scn1`, flew with relief again under Enhanced (the comment over the
river's cut, "none where the scene is held flat", assumed otherwise). Found
by the brief for item 6, whose step 3 said to check which recipes
`held_flat` applies to before adding the MercNet arenas to it.

**Recipe 8** (`mercs_terrain::Recipe::V8`, the current and the newest) is
recipe 7 to the bit on every scene `held_flat` does not name, and flat on
those it does: recipes 4 to 6 and 8 hold them flat. Recipe 7 keeps its
ground, nothing held flat, for the flights recorded under it, as every
recipe keeps its own (a recording names its recipe and its replay pins
it). `HELD_FLAT` also names the MercNet arenas and maze `fal1`, `fre7`,
`fre8` and `frea` (the owner's answer to checklist 20; ADR 0198), which
recipes 4 to 6 and 8 hold flat too; no recording names a MercNet map (a net
game records no flight), and before ADR 0198 they had no floor row.

`MERCS_RELIEF_RECIPE=7` flies recipe 7 for a comparison; a recording naming
a recipe past 8 is refused ("knows 1 to 8").

**Checked**: `recipe_8_holds_the_arenas_flat_and_is_recipe_7_elsewhere`
(the seven held-flat scenes with a floor or a prefix, flat under recipe 8
and raised under recipe 7, no river; recipe 8 equal to recipe 7 in the bits
of every sampled height on `sig2scn1`, `bet1scn1` and three open MercNet
scenes, rivers alike); the round-trip and lever tests know 8.

**Recipe 9: the Solaris arenas raised again** (the owner on checklist 21,
2026-11-13, after flying recipe 8: "Apologies, to clarify, sol5scn1 SHOULD
have terrain relief, and so should sol6scn1. I just flew spa1scn1 and the way
that it is currently is how I would like it to stay."). So the census's
decision 3 holds for the space stations and no longer for the arenas, which
he had flown with relief under recipe 7. **Recipe 9** (`Recipe::V9`, the
current and the newest) holds flat the space stations and the MercNet
arenas, not the Solaris arenas: `sol5scn1` and `sol6scn1` take recipe 7's
ground to the bit, every other scene recipe 8's. Recipe 8 keeps its ground
(he flew `sol5scn1` and `sol6scn1` under it that evening, and both flights
were recorded). `MERCS_RELIEF_RECIPE=8` flies it for a comparison; the
review launcher and the GTX 960's census take 9.

**The order, so a recipe cannot be missed again**: `Recipe` is ordered
(`PartialOrd`, `Ord`, oldest first), and the features every recipe keeps from
the one before read as "this recipe or any later one" (`regional` is `>= V3`,
`shapes_the_play_area` `>= V5`, `cuts_cliffs` `>= V6`, `cuts_rivers` `>= V7`;
`shape`, the masks' rise and the relief's report the same), where each was a
list that a new recipe had to join by hand. What a recipe holds flat is not
monotonic, so `held_flat` names every recipe in an exhaustive `match`: a new
one does not compile until it says.

**Checked**: `recipe_9_raises_the_solaris_arenas_and_keeps_the_rest_flat`
(`sol5scn1` and `sol6scn1` under recipe 9 equal to recipe 7 in the bits of
every sampled height and raised; `spa1scn1` and the four MercNet arenas flat;
`sig2scn1`, `bet1scn1`, `bas1scn1` and `fre1scn1` equal to recipe 8 to the
bit, rivers alike); the round-trip test checks the order and the versions
together; the lever and recording tests know 9 ("knows 1 to 9").

**Recipe 10: the rivers' broads** (the owner, 2026-11-25; ADR 0103, *Recipe
10*). `Recipe::V10` is recipe 9's ground to the bit on every scene with no
river and away from a river; on a coursed scene the river's bed opens at
the places `rivers::BROADS` commits, its course, level, valley and lakes
unchanged. It joins the order (`broadens_rivers` is `>= V10`) and
`held_flat`'s match (as recipe 9). It was built as the newest and not the
current (`0ec0703a`: `Recipe::CURRENT` stayed 9, the first time the two
differed, and `MERCS_RELIEF_RECIPE=10` flew it) until he had seen it built;
**on his yes (2026-11-25) it is the current recipe**, and a recording made
under it names 10. Recipes 7 to 9 build their river to the bit (a pinned
fingerprint per coursed scene); `MERCS_RELIEF_RECIPE=9` flies the ground
before the broads, and the review launcher and the GTX 960's census take
10.

**Checked**: `recipe_10_is_recipe_9_but_for_the_rivers_broads`; the
round-trip test (`NEWEST` and `CURRENT` 10); the lever and recording tests
know 10 ("knows 1 to 10").

**Recipe 11: the rivers mended** (the owner, 2026-11-25, on checklist 32;
ADR 0103, *Recipe 11*). `Recipe::V11` is recipe 10's ground to the bit on
every scene with no river and away from a river; on a coursed scene the
course is eased to an 80 m radius (wol4scn1's two spurs cut), nudged off any
clearing whose ramp still reaches its bed, and held off the clearings over
25 m instead of 100 (`RiverField::mended`). It joins the order
(`mends_rivers` is `>= V11`) and `held_flat`'s match (as recipes 9 and 10).
It was built as the newest and not the current (`c4155abf`) until he had
seen it built; **on his yes (2026-11-25, "Make it the default") it is the
current recipe**, and a recording made under it names 11.
`MERCS_RELIEF_RECIPE=10` flies the rivers before, and the review launcher and
the GTX 960's census take 11.

**Checked**: `recipe_11_is_recipe_10_but_for_the_rivers_mended`; the
round-trip test (`NEWEST` and `CURRENT` 11); the lever and recording tests
know 11 ("knows 1 to 11").

## Consequences

- With the rule off, nothing changes: the soak fingerprint is
  `0x34f2504efea29458` before and after G3, and the committed standard-run
  flights replay.
- With it on, the relief reaches the support height, the shots, the AI's
  probes and casts and the effects that land as ordinary kind-5 polygons, and
  it moves the replay checkpoints. A recording made with it on replays with
  it on.
- **Drawn since G4** (*9*): a Mech is drawn on the ground it stands on
  within 512 m of the eye; beyond, the coarser levels lie within a few
  centimetres of it (6 cm at 1.3 km on `sig2scn1` at the cap). The HUD's
  topography, built from the support at load, still does not show it.
- Cities hold flat: over the preview's square (the markers and spawns, with
  600 m round them), `bet1scn1`'s masks hold 17% flat and leave 75% free;
  `sig2scn1`'s canyon walls, as sheets, hold 8% flat and 20% in their
  falloff.
- `mercs-tool relief-preview <file.prj> <scene> <new-directory>` draws the
  height, the mask and a shaded picture of any scene, with a JSON summary.

## Verification

`cargo test -p mercs-terrain`: golden values to the bit (the seed, the noise
at six points out to the floor's corners, heights in open ground and in three
masks' falloffs); the cap under dense sampling at a strength far past it, and
on every triangle of 420 tiles' meshes; a control with the cap taken off that
must exceed 30° and does; the mask exactly zero over and round every kind of
shape; tiles built from two instances in a scrambled order equal to the bit;
the documented figures above. `mercs_app::relief_masks` has a unit test of
the shapes a world gives.

**The specification is enough to reproduce it.** On 2026-10-03 a Python
implementation written from *1. One function* alone (another language,
another runtime, the same IEEE doubles) reproduced the seed and all twelve
golden noise and height values to the bit.

**G3, 2026-10-03.** No new claim about the original is made here: the flat
floor, the support's `0.0`, the shots' ground test and the walkable and
ground-contact limits are the recovered rules already in `support`,
`projectiles`, `steering` and `collision`. What was checked:

- **The rule off moves nothing**: the soak's fingerprint is
  `0x34f2504efea29458` at the base commit and with G3; the committed
  standard-run flights replay every checkpoint; the self-test frames match
  the base build's to the pixel.
- **The order tiles are built in changes nothing**:
  `mission_fight::the_relief_built_ahead_changes_nothing_in_a_fight` flies
  `med1scn1` for 20,000 ticks at the cap with the tiles built as things come
  near (172) and with every tile within a kilometre of every actor built
  before the first tick (2,755): all ten checkpoints agree, 43 shots land on
  the relief, and the flat floor's control differs.
- **With it on**: `--probe all` passes on `sig2scn1`; `mission_fight` passes
  over the relief at strength 1, with the guard that no shot starts below
  its muzzle measured from the relief under it; `mission_collision`'s three
  scenes (the AI's paths) pass over it; three new probes, judged by the
  flight log's relief ledger at the cap: **relief-landing** (dropped on a
  13.4 m rise and into a 4.6 m dip, it lands and stands on the relief),
  **relief-slope** (the steepest 120 m climb near the spawn, 12.8 m, walked
  up and down at full throttle without leaving the ground, a wall or a
  landing) and **relief-wall** (run at the steepest relief near the player,
  14.0°, with no contact, armour lost or jolt; fired level at a rise 12 m
  over its feet, 16 shots land on the relief).
- **A replay of a flight over the relief matches every checkpoint**: the
  standard run recorded with ground detail on
  (`tools/perf/standard-run/*-ground-on.flight.json`, which part from the
  flat floor's flights at their fifth checkpoint) replays all 70.
- Unit tests: the tile's interpolation has no crack over a dense sweep of
  cell edges and diagonals, its triangles face up, a flat cell gives
  nothing, a ray above the band builds nothing, the two crates' tiles are
  the same, and the support stands on the function.

**G4, 2026-10-04** (the renders and logs under `imports/remake/world/g4/`):

- **The rule off draws as before**: 13 self-test frames of `sig2scn1`
  against the frozen base build, 0 pixels in RGB under each world renderer
  and each preset (the nearest filter's control differs at 4.26 M); with
  the rule on and `MERCS_RELIEF_GROUND=off`, 0 pixels against the base with
  the rule on.
- **A flat cell draws as the floor did**: with the rule on at strength 0
  (every cell flat), against the base's floor, 95,546 pixels of 13 frames
  differ on the GPU world and 130,609 on the CPU stage, almost all by one
  or two levels (the cockpit frames at most 2; the chase frame's 25 and 15
  pixels past 8 lie along the two laser beams drawn down into the ground,
  where a line's depth test meets the ground's). A GPU test draws the
  floor quad through the stage and level tiles through the ground on a
  white-noise image 1.8 km from the origin: 0.9% of the pixels differ under
  the nearest fetch, 1.1% by more than 8 levels under the linear filter, and
  every pixel with the image's repeat 0.3% longer (the control).
- **Every Mech's feet on the drawn ground**: `--probe relief-feet` drops
  the 12 Mechs of `sig2scn1` on open relief, rises of 12-13 m and dips of
  3.5-3.9 m, at the cap; after ten seconds the ground the device draws
  under each equals the simulation's relief to the bit, each stands on it
  to 0.000 units, and the levels a frame draws them at lie up to 5.9 units
  (6 cm) off at 1.2-1.3 km. A unit test sweeps 16,000 points over cells,
  edges and diagonals: the drawn height is the simulation's to the bit, and
  zero over a flat cell.
- `--probe all sig2scn1` passes (66 of 66) under both world renderers with
  ground detail off, 1 and 3; `mission_fight` and the soak pass, the soak's
  fingerprint unchanged with the rule off.
- Levels meet with no crack (F6's test, unchanged), every variant of the
  ground's shader compiles on a device, and the stereo preview and the VR
  stand-in draw the ground in both eyes.

## Open questions

1. **How strong at most.** The proven cap leaves the measured slope at about
   6° in open ground and 14° at worst near the masks, at 19.3 m of
   amplitude. If the owner wants steeper ground in flight, a later version
   could cap on a tighter bound (a measured one over the play area, or a
   wider falloff), at the cost of the guarantee holding by construction.
   **Taken up in the hills by recipe 3 (*11*)**, with the owner's approval:
   a measured 35° there, the proven bound kept by recipes 1 and 2.
2. **The strength in a shared game.** Answered (answer 7): it travels in
   the `Rules` beside the switch (*6*).
3. **A view of the relief before G4.** Built with F6 (wave 2) as a tool, not
   a look: `MERCS_RELIEF_VIEW=1` in a flight with ground detail on draws the
   simulation's own tiles in place of the floor, one plain colour with a
   contour every metre and the flat cells grey (`relief_view.rs`). Off by
   default. G4 draws the relief itself (*9*); the view stays a tool, drawn in
   the ground's place when asked for.
4. **The convergence ray in a dip** meets the floor plane, not the relief
   below it (*8*). A few metres short at a shallow angle; G5's measured
   fights say whether it matters.
5. **Random contracts.** Answered by G1b's planet rows: a contract takes
   its planet's floor class (*4*). Its seed is its scene name's, so every
   contract flown as `ran1scn1` rolls the same noise under different masks;
   seeding by the planet instead is the owner's call, and would move every
   ground-on recording of a contract.
6. **The drawn ground's look** (G4, *9*). The remade rock fades in from 5°
   to 12° of slope: at the first flights' strengths it shows on the
   steepest rises and the masks' shoulders. Is that the band, and on a map
   whose table names no rock image (`bet1scn1`, `lut4scn1`, every grass
   city), should the steep take a rock of the planet's, or nothing as now?
7. **The levels of detail.** The simulation's own tiles are drawn within
   512 m of the eye; beyond, a coarser level can sit a few centimetres off
   the simulation's ground (6 cm at 1.3 km), and a road or a structure's
   foot 1 km off can be hidden by a coarse triangle by as much. A wider
   level 0 costs tiles; the owner's flights say whether it shows.

### G4b: explicit steep materials and initial tile preparation

Owner D13 requests a different steep surface on authored/remade sheets and
relief, including maps with no bound rock image. The explicit recipe pairs,
provenance, levers and candidate scale are in
[the material review](../world-assets/slope-materials.md). Unknown identities
receive no universal fallback. The 5-12 degree band remains a review candidate.
Fixed-scale triplanar sampling changes shading only; owner D5's walls and
collision remain intact. Initial ground and prefetch tiles are prepared during
mission loading; later camera travel still uses the bounded cache. This ADR
remains Proposed; owner appearance approval is outstanding.
