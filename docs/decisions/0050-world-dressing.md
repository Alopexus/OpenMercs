# ADR 0050: World dressing is drawn only, a per-machine graphics option

- Status: **Proposed**, 2026-10-03, drafted with D1 (the prop library) in
  wave 1 of the Enhanced world and VR batch
  (the plan, stream D). **The library
  (D1), the scatter (D2, wave 2) and the drawing (D3, wave 3, with D4's
  neutrality checks) are built**, behind the graphics option, off by
  default; **not flown**. The owner's answer 11: dressing off under
  Enhanced until he has flown it, the Solaris arenas bare for now, tree
  heights as built.
- Departs from the original: it adds geometry to a mission that no archive
  record carries. Extends [ADR 0043](0043-remade-mechs.md)'s package
  convention to props, and amends [ADR 0022](0022-authored-geometry-for-the-shell.md)'s
  line a second time, for presentation only.
- Enhanced only, as all four of the owner's world requests are; Classic
  stays the original.

## Context

**The owner's item 4** (2026-10-02): shrubs, trees, rocks and other small
details that change nothing in play but add a great deal to the look. His
answer 11: generated **in Rust**, with the original's own textures and the
game's worlds as it draws them as loose references.

**Everything a mission draws today is an authored placement.** The floor
is one image on one quad (`crates/mercs-app/src/ground.rs`), the raised
ground is authored terrain sheets, and the structures are authored blocks.
There is nothing between them at a Mech's feet, which is what this adds.

**The simulation reads the world in many places** (the plan, *What the
game gives today*): support, collision, shots, the aim's reach, the AI's
avoidance probe and line of fire, effects landing. Anything those read
changes play, the replay checkpoints and the soak fingerprint. Ground relief
(G, ADR 0048) changes them on purpose and is therefore a rule; dressing must
not.

## Decision

### 1. Drawn only

A prop has **no collider and no presence in the simulation**: it is not in
the support list, the scenery, the AI's probes or its line of fire, and
shots, splash and effects pass through it. `mercs-dressing` depends on
nothing of the simulation's and nothing in `mercs-sim` or `mercs-app`
depends on it; the architecture test gains that line when D3 first links
it into the client. **D4's acceptance**: the soak fingerprint and
`mission_fight` identical with dressing on and off, and a probe that a shot
passes through a tree.

### 2. A per-machine graphics option, not a rule

Because it changes nothing in play, it belongs in `graphics.json`, not in
the ruleset's `Rules` (ADR 0019): two players with different settings fly
the same mission. **An on/off setting and a density** (a share of D2's
placements, thinned deterministically so a lower density is a subset of a
higher one), an Options row under Enhanced, and a lever for flights
(`MERCS_DRESSING=off|on|<density>`, named here, built in D3). The default is
the owner's to set once he has flown it (question 1 below).

### 3. The library: procedural, deterministic, cached

`crates/mercs-dressing` (D1, built):

- **Generators**: trees by space colonisation (broadleaf crowns, dead
  snags) and by whorls (conifers), skinned as tapered tubes with foliage
  cards at the twigs; rocks as an icosphere displaced by seeded noise,
  terraced, cut by planes for faces and edges, and flattened at the foot;
  shrubs and grass tufts as cut-out cards.
- **Maps in the remade Mechs' convention** (ADR 0043): albedo (sRGB; alpha
  is coverage on the foliage atlas, cut out at one half), a +Y tangent-space
  normal map, ORM (red occlusion, green roughness, blue metal, always 0).
  Bark and rock tile; the foliage atlas is four cells (leaves, needles,
  twigs, grass).
- **Deterministic**: a prop is a function of a library seed, its biome,
  its recipe's name, its variant and `GENERATOR_VERSION`; noise is hashed
  from integers, never from `sin`. Two builds of the same arguments are
  byte-identical (56 files, checked 2026-10-03), and the tests pin each
  biome's fingerprint.
- **Packages like the remade Mechs'**: per biome a folder of `props.glb`
  (one named, unmoved node per prop, level and material, which
  `remake::glb_meshes` reads, plus a `_SWAY` weight for D3's wind),
  nine maps and `dressing.json` (format `mercs-dressing-package/1`, the
  props, their levels' triangles and budgets, bounds, materials). Archive
  units (one unit a centimetre), `y` up, each prop's foot at the origin.
  **No archive numbers** and nothing derived from an archive image.
- **Generated, never committed**: the recipes and generators are the
  committed source; packages go to a local cache (or the share for review),
  as T's textures do. A biome builds in about 4 s (release, this machine);
  the five biomes are 28 MB of PNG on disk, and one biome's maps about
  38 MB on the GPU uncompressed with mips at the default sizes (bark 512²,
  rock and foliage 1024²).

### 4. Triangle budgets, per prop and level

| Kind | Level 0 | Level 1 | Level 2 |
| --- | ---: | ---: | ---: |
| Broadleaf tree | 4,000 | 1,200 | 300 |
| Conifer | 3,000 | 1,000 | 250 |
| Dead snag | 1,500 | 500 | 120 |
| Shrub | 160 | 48 | 16 |
| Grass tuft | 32 | 8 | 4 |
| Rock | 1,280 | 320 | 80 |
| Stone (under 1.5 m) | 320 | 80 | 20 |

A test holds every prop of every biome to these, and every level coarser
than the one before. Impostor billboards past level 2, the switch distances
and a per-frame budget are D3's (section 7): a tree's card is 2 triangles.

### 5. Five biomes, decided from the archive

Desert, ice, grassland, rock and burnt forest, each with five recipes of
three variants. **Which map is which** is the project's judgement, recorded
in `biome.rs` with how it was made: each map's floor image (the ground
quad's registry identifier `0x14A`, 26 distinct images over the 68 maps) and
a `--selftest` frame of every map. Every map sharing a floor image shares a
biome, and an ignored archive test asserts it. The **Solaris arenas take no
dressing** (question 2).

**The owner's biome calls** (his answer 9 to wave 2, from the lore read
below): `gra1`-`gra5` are a **dry seabed desert**, so they take the desert
set; `lut3`, `lut4` and `lut6` are a **burnt forest**: D1's charred snags,
burnt shrubs and ash grass with the rock set's boulder and scree in a
darker, ash-dusted stone, and no volcanic rock. D1's fifth biome,
*volcanic*, had no maps left and is gone; *burnt forest* (`burnt_forest`)
takes its place. `wol` stays grassland; a wetland set comes later.

### 6. Scatter and drawing (D2, D3)

D2 places props per map from the same seed as G2's relief, with G2's
exclusion masks (structures, roads, paths, markers, spawns), by ground
class and in clusters, standing on the relief when ground detail is on.
D3 draws them instanced through F6, with these levels, impostors past them
and a slow sway weighted by `_SWAY`.

**D2 is built** (`mercs_dressing::scatter`, wave 2), not yet drawn or
flown:

- **The seed.** It is G2's per-scene seed (`mercs_terrain::hash::seed` of
  the scene under the relief's `RULE_VERSION`), mixed with
  `SCATTER_VERSION` (1). Every draw is an integer hash of the seed and a
  cell's index. The arithmetic is `f64` `+ - * /`, `sqrt` and `floor`
  only, like G2's, and a test pins a scatter's fingerprint.
- **Clusters.** There are four layers: trees, shrubs, grass and rocks.
  Each lays cells of 100, 40, 20 and 50 m. A cell holds at most one
  cluster, with a probability of its class's clusters per hectare times a
  patch noise of a few hundred metres (groves and clearings). The cluster's
  members fall round its centre, three in four of one recipe. A placement
  belongs to its cell alone, so a square of ground holds the same props
  whatever area is asked for. A test checks the clustering by Clark and
  Evans' nearest-neighbour ratio.
- **Density by ground class.** The class is G1's floor class for the map
  (`ground-classes.csv`), taken **by name**, so G3's `dirt` needs only its
  row in `DENSITIES`. The starting table is the project's choice, to be
  tuned in flight like the relief's amplitudes. It runs from 100 grass
  tufts and 1.75 trees per hectare on grass, to 5 rocks per hectare on
  rock, to nothing on flat or water.
- **The masks.** These are G2's shapes and `MaskRules::V1`, **each
  clearance widened by the layer's reach**: the widest footprint of its
  props at the largest scale (1.2), measured from the library and held to it
  by a test. The whole footprint stays clear, not only the foot. A member
  is kept with the mask's value as its probability, so props thin through
  the falloff. Kind-5 sheets are masked like the rest, so a map whose play
  area is a sheet (`lut4scn1`'s valley) is dressed only on the floor round
  it. Dressing the sheets is W's question, once they are remade.
- **The ground's height** is a function argument: the relief's height
  with ground detail on, `0` with it off. Changing it moves `y` and
  nothing else.
- **Density and budget.** Every placement carries a rank in `[0, 1)`. The
  density setting keeps those ranked under it. The per-map budget (20,000
  trees, 60,000 shrubs, 400,000 tufts and 40,000 rocks over the dressing
  area) keeps the lowest-ranked. Either way, a lower setting is a subset of
  a higher one.
- **The preview.** `mercs-tool scatter-preview <MW2.PRJ> <scene> <new dir>
  [--density D] [--relief S]` draws the scatter over G2's mask, for the
  whole area, for 3 km and for 800 m. It measures every prop's distance to
  every masked shape independently of the mask, and fails if any prop is
  closer than G2's clearance plus its reach. The first run
  (`imports/remake/world/d2/scatter-2026-10-03-run1/`) covers `sig2scn1`
  with ground detail off and on, `wol1scn1`, `lut4scn1` and `iva1scn1`:
  none too close.

The biome calls for `lut3`, `lut4`, `lut6`, `wol` and `gra` are read
against the worlds' lore in
project notes. It recommends a burnt forest
without volcanic rock for the Kado-guchi Valley, and a dry seabed desert
for Gravenhague. The owner took both (section 5); `biome.rs` carries them
since D3.

### 7. Drawn (D3, wave 3)

`crates/mercs-client/src/dressing.rs`, through F6's instanced draw
(`hardware/instanced.rs`, ADR 0045 section 9, which D3 gave materials and
cards).

- **Where it draws.** Under the GPU world renderer, the Enhanced
  presentation and the option, in each view of a frame (F5: the desktop's,
  the stereo preview's two eyes, a headset's), after the opaque world and
  before the remade Mechs. **The CPU stage, the software renderer and the
  Classic presentation draw none**, and the log says which held it back.
  The image enhancement view draws none. The world probe sets it aside,
  since it holds the GPU world to the stage's frame.
- **The library at first use: start bare and fill in.** The mission's
  biome's package comes from a **per-user cache**
  (`mercs_dressing::cache`: `%LOCALAPPDATA%\OpenMercs\dressing-cache\
  p2-g1-s0-512-1024-1024\<biome>\`, `MERCS_DRESSING_CACHE` for another
  root), keyed by the package's format, `GENERATOR_VERSION`, the library
  seed and the maps' sizes, written whole into a temporary folder and
  renamed into place. A biome is built there the first time it is flown
  (3.2 to 4.5 s on the owner's machine under load) and read from then on
  (0.06 to 0.07 s); the five biomes take 28 MB. **A flight never waits on
  it**: the mission starts bare and a thread reads or builds the package,
  places the props (0.02 to 0.6 s; the relief's heights are the larger
  share) and makes the maps' levels (under 0.1 s); the first frame after
  puts them on the device (7 to 27 ms, once). Chosen over generating ahead
  because a build is a few seconds and only the flown biome is needed;
  `MERCS_DRESSING_WAIT=1` does it all before the first frame, which the
  self-tests and the standard run use so their frames hold the props.
- **Placement.** D2's scatter over the mission's area
  (`scatter::mission_area`, now shared with the preview), deterministic per
  map. With ground detail on, each prop stands on **the simulation's own
  surface**: the relief's tile cell split as the simulation splits it,
  every corner's height rounded to `f32` (`dressing::surface`, held to it
  by a test); with it off, on the floor at zero. A random contract's scene
  is no map and takes none.
- **Levels and cards.** Per layer, the distance (scaled by the copy's own
  size) past which level 1, level 2 and a tree's card take over, and the
  reach past which nothing is drawn: trees 50, 120 and 300 m, out to
  2.5 km; shrubs 30 and 80 m, out to 200 m; grass 18 and 40 m, out to
  80 m; rocks 40 and 120 m, out to 450 m; each reach cut to the world's
  far distance and fog. **A card** is each tree's level 1 drawn once on the
  CPU from the side into an atlas in the package (`impostor.rs`: albedo
  with coverage, the normal in the card's frame), one quad turned about
  `y` to face the eye, so a distant tree shades as the tree does. A
  cut-out map's levels keep its coverage (each level's alpha scaled so as
  many texels pass one half as at full size), so a crown does not thin
  away with distance.
- **Culled and budgeted per frame.** The props are held in cells of
  100 m a layer; a frame walks the cells within each layer's reach and
  inside the view's frustum, and the copies in them. **The budget**:
  2,000,000 triangles a view (`MERCS_DRESSING_BUDGET`); a frame over it
  draws every reach in by 15% until it fits, and the next frames ease back
  out by 5% a frame.
- **Measured** (2026-10-04, the RTX 3090, with eight other lanes
  loading the machine; the quiet figures are the coordinator's). Over the
  committed Enhanced standard runs at the default density a view draws a
  mean of 582 triangles on `sig2scn1` (at most 2,500), 6,250 on `bet1scn1`
  (at most 14,024) and none on `lut4scn1`, whose play area is a masked
  sheet; at the eye's 2016x2240 in two views, 280 and 3,421. That is under
  1% of the budget: the flights keep to the play area, which the masks
  keep clear. The instanced instrument puts the GPU's rate at about
  0.6 ms a million triangles at level 1 and 0.6 ms for 1.4 million at
  level 0 at 4K (`the_dressing_drawn_instanced_costs` on the grassland
  package), so the budget is about 1 to 1.5 ms and the flights' draws a
  few hundredths of a millisecond, under the loaded machine's noise (the
  standard run's GPU frame read 9.7 ms for the base build and 7.8 with the
  props). The CPU's cost is the selection: the standard run's lit phase
  0.13 to 0.27 ms at 4K and 0.23 to 0.45 ms for two eyes, about 0.12 ms a
  view.
- **The wind** is the frame's presentation time (the simulation's tick, or
  under presentation interpolation the frame's interpolated tick), never
  the simulation's state: a slow sway along one direction per map, trees at
  0.16 Hz and 0.35 m at the tips, shrubs and grass faster and less, rocks
  none, each copy at its own phase.
- **Lit as the world is**: the world's light and fog, each fragment by its
  vertex normal (`ambient + (1 − ambient)|n · l|`), the albedo modulated as
  a texel is, a copy's own small tint. With the remade textures
  (`MERCS_TEXTURES=remade`) the props' normal and ORM maps light each
  fragment by the world's material slots' law (the occlusion on the
  ambient, the sun's highlight). Linear light (F4's lever) does not reach
  them yet.
- **Neutral (D4).** `--probe dressing` builds the mission with the props on
  and again off, steps both 20 s through a start-up, a walk and volleys,
  and finds the state's hash the same at all 19 checkpoints; the
  simulation's colliders and support are the same; a volley fired at a
  tree's trunk from 40 m flies through its column and 470 m past it. No
  crate of the simulation or the app reads `mercs-dressing` (the
  architecture test). With the option off every frame is the base build's
  to the pixel; with it on under the CPU stage too.

## The plumbing, built (D3)

The ADR 0019-style list for a graphics option: `graphics.json`'s
`dressing` (off) and `dressing_density` (percent, 100); Options, Graphics,
Detail, *World dressing* (off, 25%, 50%, full); the lever
`MERCS_DRESSING=off|on|<density>` (a share or a percentage; `on` takes the
page's density) with `MERCS_DRESSING_WAIT`, `MERCS_DRESSING_BUDGET` and
`MERCS_DRESSING_CACHE`; the client's line in the architecture test; the
entry in [divergences-from-the-original.md](../divergences-from-the-original.md).
This ADR stays *Proposed* until the owner has flown it.

## Questions for the owner

1. **The default.** Off under Enhanced until you have flown it, then on?
   The plan made the same choice for ground detail.
2. **The Solaris arenas** (`sol1` to `sol6`) get no dressing as proposed.
   Should they get rubble and weeds of their own instead?
3. **Scale.** The trees are 6 to 21 m tall, and the Catapult is 11 m.
   Larger, smaller, or as they are?
4. **Two biome calls.** Answered (wave 2, answer 9): `gra` a dry seabed
   desert, `lut3`, `lut4` and `lut6` a burnt forest, `wol` grassland now and
   a wetland set later (section 5).
5. **Density** (D3). D2's starting densities read sparse from a cockpit
   9 m up: grass at 100 tufts a hectare on grass ground and 35 on dirt,
   which most maps' floors now are, is one tuft every 100 to 300 m², and
   the play area round the spawns and markers is kept clear by the masks.
   The option's density keeps a share of them and cannot go above. Denser
   (a new `SCATTER_VERSION`), or as they are until you have flown them?
6. **Ground detail without G4** (D3). With ground detail on, the props
   stand on the relief, which the floor does not draw until G4 lands (or
   `MERCS_RELIEF_VIEW=1`): until then a prop on a rise floats over the flat
   floor and one in a dip sinks into it.

## How to rebuild and review

```text
cargo run -p mercs-dressing --release -- build --out <folder>
python tools/dressing/review_all.py <folder> <new review folder> <worlds folder>
MERCS_PRJ=<MW2.PRJ> cargo test -p mercs-dressing --release --test biome_census -- --ignored --nocapture
```

The review renders each biome's props headless in Blender
(`tools/dressing/review_render.py`) and composes them beside two
`--selftest` frames of that biome's maps (`review_sheet.py`).

D3's drawing and D4's neutrality:

```text
MERCS_PRJ=<MW2.PRJ> mercs-client --probe dressing sig2scn1 --mech catapult
MERCS_RENDER_OUT=<new folder> cargo test -p mercs-client --release dressing::tests::the_biomes_drawn_for_review -- --ignored
MERCS_DRESSING=on MERCS_DRESSING_WAIT=1 MERCS_WORLD_RENDERER=gpu mercs-client --selftest <scene> --mech catapult
```

## D3b: raised support, denser grassland and continuous prop coverage (review candidate)

The owner approved the existing prop models and requested denser grassy
plains, unchanged desert density, raised-ground placement and less obvious
LoD changes (D14, 2026-10-04). The assets and simulation remain unchanged.
This section supersedes the earlier blanket kind-5 exclusion and abrupt LoD
selection described above. ADR status remains **Proposed**.

- The original scatter seed/version-1 stream stays intact. Additional grass
  cluster passes use the independent `grass-clusters-v2` seed and twice the
  cluster radius. Grassland defaults to **x4 candidate grass clusters**, a
  review candidate; desert, ice, rock and burnt forest remain x1. Other prop
  layers retain their densities. `MERCS_DRESSING_GRASS_GRASSLAND`, `_DESERT`,
  `_ICE`, `_ROCK` and `_BURNT_FOREST` accept multipliers from 0 to 8. A value
  of 1 restores the original candidate stream. Extra-pass candidates are
  nested before the placement cap; the cap can replace older higher-ranked
  candidates. Ordinary density thinning remains nested at a fixed multiplier.
  Existing per-layer budgets and the two-million-triangle view ceiling hold.
- Dressing reads only kind-5 terrain polygons and the exact full placed
  `model.glb` triangles of sheets selected for drawing. Visual LoD sidecars
  never affect support. The blanket sheet mask is removed for dressing only;
  relief masks and simulation geometry are untouched. Structure, road, route,
  marker and spawn exclusions keep their clearances. Remade structure bounds
  also exclude their actual detail. Building boxes and non-terrain polygon
  roofs are never support candidates.
- Support takes the highest visible terrain plane over the floor/relief,
  rejects slopes over 30 degrees, and checks a 3-by-3 footprint against steep
  faces, sheet edges and height discontinuities. These are presentation
  choices, not a recovered gameplay rule. Trees remain upright; low vegetation
  and rocks follow geometric support normals. Original and remade material
  shading normals do not alter placement. If resident upload falls back from
  required remade sheets to archive drawing, dressing is explicitly disabled
  for that resident world rather than left at mismatched heights.
- Each LoD boundary has a 30-percent overlap band, offset deterministically
  per instance by up to ten percent. Signed `colour.a` selects complementary
  coverage intervals using an integer spatial hash in a shared centre-eye
  projection. Wind does not animate the hash. Impostors face the centre eye;
  both eyes receive identical level weights and projection basis. The existing
  wind phase provides the stable instance seed; no asset regeneration occurs.
  `MERCS_DRESSING_TRANSITIONS=off` restores hard distance thresholds.
- The last 15 percent of a prop's reach fades its coverage. A terminal fog
  limit crossing a mesh overlap keeps that overlap complementary until the
  limit. Different mesh/impostor silhouettes and their wind weights are not
  identical: coverage smooths their replacement but is not a geometric morph.
  No blend sorting or transparent double-density layer is introduced.
- Budget selection counts both levels' submitted triangles over the complete
  centre-eye distance set, before either eye's frustum, and updates its reach
  once per presentation instant and centre camera. Each eye draws a subset.
  The instance stride grows from 72 to 80 bytes for `lod_right: [f32; 2]`;
  upload allocation uses the actual stride. No other resource layout grows.

Evidence and remaining owner checks are recorded in
earlier test records. Performance timings require the coordinator's
separate quiet-run grant and are not part of D3b's current claims.

## N10: nested levels that morph, and larger tufts and shrubs (Proposed)

The owner (wave 3 review, B3 and the flight notes): "The grass amount
should suffice, I think we might want to increase the scale of the grass
tufts and bushes a bit. Trees are fine", and "the branches still sort of
pop in, it's just dithered on arrival now, still not good enough". Density
and tree scale stay. ADR status remains **Proposed**. The original game has
no props, so nothing here is read from the binary; it is all an Enhanced
presentation choice.

**What the levels were** (`mercs-dressing lod-census`, every prop of the
five biomes drawn as a silhouette from eight azimuths, cut out by its
foliage map; the share of the covered area that changes, over 8-pixel
squares). The legacy library builds each level on its own:

| Kind | Level 0 to 1 | Level 1 to 2 | Why |
| --- | ---: | ---: | --- |
| Broadleaf | 23-25% | 39-41% | coarser cards drawn afresh, thinner branches dropped at once |
| Conifer | 2-4% | 34-54% | level 1 keeps level 0's cards; level 2 draws its own and skips rings |
| Snag | 18-48% | 15-48% | twig branches dropped at once |
| Shrub | 27-54% | 40-65% | nested cards, but each coarser card is 1.24 to 1.6 times larger |
| Grass tuft | 16-28% | 12-28% | each level a fresh fan of blades |
| Rock, stone | 2-8% | 5-25% | an icosphere a subdivision coarser |

D3b's transition draws both levels across a band, each in complementary
blocks of a 20 cm hash. That spreads the switch over the band but every
block still changes at once from one level's content to the other's: at
the 50 m boundary a block is about five pixels of a 2364-pixel eye, which
is the "dithered on arrival" the owner saw. The levels' silhouettes do not
agree, so no blend of them can look continuous.

**The choice: nested levels that geomorph.** Considered and set aside:
a **crossfade** (alpha or dither) cannot hide two silhouettes that differ by
a quarter to two thirds, and alpha needs sorting; **impostors** nearer than
the existing 300 m card lose the parallax a headset shows; **compatible
levels alone** remove the card shuffle but still drop branches at once.
Geomorphing needs levels where every coarser level is the finer level
simplified, so `props::Form::Nested` builds them that way:

- Level 0 is the legacy level 0 (a grass tuft's lean directions aside:
  they alternate within each subset, so a coarser tuft still leans both
  ways). A tree's wood is the legacy wood at every level; its coarser cards
  are level 0's cards, a subset spread evenly (radical-inverse order) and
  grown as the legacy levels grew theirs. Shrubs and rocks keep their
  legacy levels to the vertex.
- Every level but the last carries **morph targets** (`Mesh::morph`,
  `_MORPH_POSITION`, `_MORPH_NORMAL`, `_MORPH_UV`, `_MORPH_SWAY` in the
  package): where each vertex lies on the next coarser level. A tube ring
  the coarser level keeps lands on its polygon, one finer vertex snapped to
  each coarser corner and the rest along the edges in order; a ring between
  two coarser rings lands on the face between them; a ring past the
  coarser tip goes to the tip; a branch the coarser level drops collapses,
  with everything hanging from it, to the point on the coarser wood it
  hangs from. A card the coarser level keeps grows to its size there; one
  it drops shrinks to its foot. A rock vertex the coarser sphere lacks goes
  to its edge's midpoint, its normal to the edge's mean and its texture
  coordinates to the coarser face's own projection.
- Fully morphed, a level draws the next level's surface: the census's
  residual is **0.00%** for every tree, shrub and rock in all five biomes
  (pixel and block). A grass blade straightens onto the coarser blade
  exactly, but its tapered quad's texture is spread over two triangles
  differently, so 5-10% of a tuft's cut-out pattern moves at its first
  change (and nothing at its second).
- The client (`Transitions::Morph`, the default) draws **one level a
  copy**: over the last 30% of a level's distance (the width of D3b's
  band) the copy's morph runs from 0 to 1, and at the distance the next
  level takes over at 0. The vertex shader slides each vertex by the
  copy's morph (an instance attribute); at 0 it is untouched. Both eyes
  take the centre eye's distance, so both draw the same morph. The largest
  share one sixteenth of a morph moves is 0.2-22% (block), against the
  whole switch at once without it.
- A tree's card (past its last mesh level, 300 m) is not a mesh anything
  morphs onto: it still meets the last level by D3b's complementary blocks,
  which at that distance are about a pixel. Grass and shrubs **shrink to
  nothing** over the last 15% of their reach instead of thinning out in
  blocks; trees and rocks keep D3b's terminal fade.

**Larger tufts and shrubs.** `MERCS_DRESSING_SCALE` multiplies the drawn
size of grass tufts and shrubs (one factor, or `<grass>,<shrubs>`); their
placement, density, footprint and support are the scatter's, unchanged.
The candidates are **1.15, 1.3 and 1.5**; **1.5 is the default**, the
owner's choice after flying 1.3 and 1.5 on bet1scn1 (Q27, 2026-10-13: "I
think I preferred case L"; 1.3 was the default until then), and 1 is the
reviewed wave 3 size. A copy's level distances
scale with its size, as before, so a larger tuft keeps its finer levels
proportionally farther.

**Levers.** `MERCS_DRESSING_TRANSITIONS=morph|dither|off` (`on`, and any
other word, means `morph`); `dither` is D3b's transition over the legacy
library, `off` the hard switch. `MERCS_DRESSING_SCALE=<factor>[,<factor>]`.
The launchers take `-PropTransitions` and `-PropScale`. With
`MERCS_DRESSING_TRANSITIONS=dither` and `MERCS_DRESSING_SCALE=1` every
frame is the launch base's.

**Costs (counts).** The nested library is the same 179,595 vertices over
the five biomes as the legacy one; one biome on the device (grassland,
46,877 vertices) takes 3.4 MB of vertices instead of 1.7 MB, as the stride
grows from 36 to 72 bytes. The instance record grows from 80 to 84 bytes.
The packages grow from 7.8 to 14.0 MB on disk, in a folder of their own in
the cache (`p2-g1-s0-512-1024-1024-nested1`), built the first time a biome
is flown in the nested form. A copy in a morph band draws one level, where
D3b's band drew two.

**A larger copy keeps its ground.** A tuft or shrub whose larger footprint
fails the scatter's own support check (the same 3-by-3 test its library
footprint passed) keeps its library size: on lut4scn1 at 1.3, 107 to 361
copies a run (of about 43,000 low props) do, and the worst floating rim at
1.3 and 1.5 is then the reviewed size's own (52 cm on lut4's raised sheets,
60 cm on sig2's), where without it a shrub at a sheet's edge hung 293 m
over the drop. Rims floating over 25 cm: lut4 shrubs 6, 13 and 20 of 4,136
at 1, 1.3 and 1.5; sig2 shrubs at strength 20, 2, 14 and 24 of 30,855.

**Evidence** (N10's report has the commands and the share folders): with
`dither` and size 1, 130 self-test frames over three maps match the
launch base in RGB (the GPU world renderer with ground detail off and 1,
the CPU renderer at 1; 39 of them after the footprint check), and
D3b's stereo sweep on the frozen reviewed build matches `dither` to the
pixel over 30 frames; the nearest-filter control differs in 14.0 million.
In the stand-in eyes at 2364 pixels, with the view held and only the
level's distance moving, the broadleaf's 50 m change makes 2,435 pixels
of detached arrivals (prop pixels with none within two pixels the frame
before) in one frame under `off`, 853 over the band under `dither` and
78 under `morph`; at its 120 m change 575, 96 and 20. Under `morph` no
mesh band draws two levels, where `dither` drew two in 24 of 49 frames.
Engineering A/B on the stand-in (bet1scn1, ground detail 1, 2364-pixel
eyes, three interleaved rounds, background load recorded): GPU busy p50
3.29 ms under `dither` at size 1 and 3.30-3.33 under `morph` at 1.3, p95
3.64-3.68 and 3.62-3.68; prop triangles 6,025-6,033 and 6,063-6,121 a
view. No cost is measurable at these loads; the quiet and headset figures
are the coordinator's.

**Questions for the owner (N10).** Which tuft and shrub size, 1.15, 1.3 or
1.5, and the same for both? Is the morph's growing and shrinking of leaves
across the band acceptable in the headset, or should the band be wider? A
grass blade's cut-out pattern still moves a little at its first change
(5-10% of a tuft): acceptable at 18 m? The card at 300 m keeps D3b's
blocks (about a pixel there): acceptable, or should it get a crossfade of
its own?

## N21: dead snags keep their branches at every distance (Proposed)

The owner, after flying N10's morph: "the branches on the dead trees still
just emerge when the player gets close, easier to just use the higher LOD
trees at all distances, or redo the LODs so the low LOD versions of the
trees keep their small branches. rocks are fine, bushes are fine." Only the
snags change; the other props stay N10's. Status **Proposed**. The original
has no props, so there is nothing to read from the binary.

**The cause.** N10's nested library thins a snag's wood by radius at each
level, as the legacy library did: the burnt forest's snags skin all 19 to
27 of their branches at level 0 and drop the thinner ones to fit 416-488
and 66-120 triangles at levels 1 and 2. N10's morph
then collapses each dropped branch onto its parent, so across each band the
branch grows out of its parent instead of popping in. The detached-arrivals
count does not see a branch that grows. Measured in the stand-in's
2364-pixel eyes on lut4scn1 (`snag_burnt_0`), with the view held and only
the distance the level is picked from moving: the 50 m change adds
1,465 pixels to a snag of about 4,600 under N10's morph, and the 120 m
change adds 191. Under the hard switch, 875 and 85 of those arrive
detached in one frame; under the morph, 32 and 11. On sig2scn1
(`snag_dry_0`) the 50 m change adds 879. `lod-census` agrees: N10's
level 1 loses 17-48% of level 0's silhouette and level 2 51-59%.

**The two options, measured.**
- **Level 0 at every level** (`props::Form::NestedFull`): every level is
  level 0, and its morph targets leave every vertex where it is.
- **Coarser levels that keep every branch** (`props::Form::NestedKept`):
  levels 1 and 2 skin every branch level 0 skins and keep every twig card,
  as five-sided tubes over every second and every fourth node
  (`KEPT_SNAG_DETAIL`). Five sides, not four: a square trunk seen across
  its corners is up to 29% narrower, a pentagon 5%. Level 2's stride is a
  multiple of level 1's, so the morph lands exactly (census residual
  0.00%; strides 2 and 3 left 4-5%). Its budget is 1,500, 500 and 300
  (`KEPT_SNAG_BUDGET`, in place of 1,500, 500 and 120); the snags take
  294-422 and 176-272 at levels 1 and 2.

| | N10 | kept | full |
| --- | ---: | ---: | ---: |
| Triangles a snag, level 1 | 206-488 | 294-422 | 806-1,180 |
| Triangles a snag, level 2 | 66-120 | 176-272 | 806-1,180 |
| Level 0's silhouette lost at level 1 / 2 (census) | 17-48% / 51-59% | 13-17% / 22-27% | 0 / 0 |
| lut4 50 m change: pixels added, of which detached | 1,465, 32 | 842, 0 | 0 |
| lut4 120 m change: pixels added, of which detached | 191, 11 | 159, 0 | 0 |
| sig2 50 m change: pixels added | 879 | 251 | 0 |

The cost, from the archive census `dressing::review::n21_snag_instances_and_triangles`
on eight snag maps (lut3, lut4, lut6, sig1, sig2, gra1, mcc1, buz1; ground
detail off and 1 alike), with eyes 9 m over each 200 m square's snag and
over each spawn, counting all directions round the eye (no frustum, so an
upper bound on one view): the snags in reach of an eye cost a mean of
2,046-6,307 triangles under N10, 2,301-8,044 kept and 4,069-18,604 full,
and at worst 13,528, 16,074 and 41,504. The worst eye holds 4 snags at
level 0, 5 at level 1, 40 at level 2 and 515 cards (sig2scn1). There
every prop of the flight costs 23,348 triangles with the kept form, so
51,636 with the full one. The frame's budget is 2,000,000 a view, so even
the full form's worst snags are 2% of it. At the instanced draw's measured
rate (section 7: about 0.6 ms a million triangles at 4K), that is about
0.025 ms a view.

**The choice: level 0 at every level**, the owner's first option, by
default. It removes the change entirely: from 300 m in, the snag never
changes shape. It costs about 2.5 times the kept form's triangles, which is
still under 2% of the budget. The kept form removes every branch's arrival
(no detached pixels), but each morph still reshapes the branches it
straightens: its 50 m change adds 842 attached pixels on lut4. The card
from 300 m is drawn from level 1, so under both new forms it carries every
branch; it still meets the mesh by D3b's blocks, as before (40-67 pixels
over that band in every form).

**Lever.** `MERCS_DRESSING_SNAGS=full|kept|n10` acts under the morph only;
`kept` is the default since the owner's Q83 to the wave 4 review ("The
Kept form is good so we will use that"; `full` was the default until then). `n10` is N10's library (its cache folder
`...-nested1`, unchanged). The new forms have their own folders,
`...-nested2-full` and `...-nested2`, and their own pinned fingerprints.
Every other prop in both is N10's to the byte, and a biome with no snags is
N10's library to the fingerprint (`tests/kept.rs`). The launcher takes
`-PropSnags`. With `MERCS_DRESSING_SNAGS=n10` every frame is the launch
base's. `MERCS_DRESSING_TRANSITIONS=dither` or `off` draws the legacy
library, whose snags are unchanged.

**Questions for the owner (N21).** Is level 0 at every level right in the
headset, or is the kept form's slight reshaping across the bands
acceptable for its lower cost? Should the thinnest twigs, which are under
a pixel past about 100 m in either form, shimmer less, for example as part
of a crossfade to the card?

## P5: the placement in about a second, every prop where it stood (Accepted, pure loading)

The owner, 2026-10-13: "it's taking a rather long time to load up each
test. (sometimes a couple of minutes) why is this?" His logs put it on the
dressing's placement: 160-172 s on `bet1scn1` (411,920 props) and 115-133 s
on `sig2scn1` (311,883) at relief 20 since 2026-10-11. On 2026-10-05, at
relief 1 under recipe 1, the same `sig2scn1` placement took 11 s.

**The cause, measured** (`MERCS_DRESSING_PROFILE=1`, `dressing/placing.rs`;
one run each, a loaded machine, so read the shares, not the seconds). A
support query (`support::Ground::support`) asks [`surface`](../../crates/mercs-client/src/dressing.rs)
for the ground at the footprint's centre and its 3x3 ring, five samples a
point for the slope, and each sample reads three of the relief's heights:
up to 150 relief heights a query. The grown tufts and shrubs ask again at
their larger footprint, and every copy but a tree once more for its lean.

| `bet1scn1`, relief 20 | time | ground samples | relief heights | triangles tested |
| --- | ---: | ---: | ---: | ---: |
| scatter | 0.22 s | 0 | 0 | 0 |
| support (411,920) | 95.3 s | 20.6 M (50 each), 94.3 s of it | 61.8 M | 0.04 a query |
| grow and pack | 95.2 s | 20.4 M, 93.7 s | 61.2 M | 0.04 a query |
| lean (409,022) | 9.6 s | 2.0 M, 9.5 s | 6.1 M | 0.04 a query |

On `sig2scn1` the samples are 150.2 of 156.3 s; its 1,380,800 remade sheet
triangles add 100 tested a query (the fullest 100 m cell holds 5,608), about
6 s in all. **The relief's heights are the placement**: 129 million of them
on `bet1scn1`, recipe 3's regions, broad field and hills at each, about
1.5 µs apiece. They fall on the relief's 4 m vertex grid, and almost all of
them on the few vertices under each prop: 490,000 distinct ones on
`bet1scn1`, 502,000 on `sig2scn1`.

**What changed** (nothing moves):

- **Each vertex's height read once** (`placing::Corners`): a grid over the
  dressing area and 40 m past it, filled as it is asked, holding each
  vertex's height as the surface rounds it, to `f32`; a vertex off the grid
  is read every time as before, and an area over 12 M vertices keeps none.
  The surface reads its corners by vertex index (`surface_by`): vertex
  `(i, j)` stands at `i * 400`, the same `f64` as the cell's corner plus a
  step, so every sample is the old one to the bit.
- **The queries on the machine's threads**, over disjoint runs of the
  placements, merged back in their order; the grid's growth factors are
  computed beside them and handed to `grid` by index. Only when the load
  waits for the props (`MERCS_DRESSING_WAIT`); a flight that starts bare
  places them on the dressing's own thread alone, as before, so its frames
  never share the machine with more. `MERCS_DRESSING_THREADS=<n>` sets it.
- **No placement cache on disk.** With the two above the placement is under
  a second on both maps at load, so a cache keyed by everything that
  decides it would save less than its key's risk.

| | base (`3dfcb626`) | P5, 16 threads | P5, one thread |
| --- | ---: | ---: | ---: |
| `bet1scn1` placed in | 195-200 s | 0.70-0.97 s | 2.19-4.26 s |
| `sig2scn1` placed in | 156 s | 1.05-1.09 s | 6.39 s |
| relief heights read (`bet1scn1`) | 129 M | 490,000 | 490,000 |

The one-thread figures include the profile's own clock (one reading a
sample) when it was on.

**Held to the base.** The digest of every copy and cell
(`placing::digest`, logged as `dressing: <scene>: placement digest ...`) is
the base's on `bet1scn1` at relief 20 (default and one thread), `sig2scn1`
at 20, with ground detail off and at 10, the control that must differ from
20 (`dressing::placing::tests::the_placements_are_the_launch_bases`, an
archive test). The self-test frames are the base's in RGB.

**Levers**, instruments all: `MERCS_DRESSING_PROFILE=1` (the phases),
`MERCS_DRESSING_THREADS=<n>`, `MERCS_DRESSING_CORNERS=off` (every height
read afresh, the base's cost, for the profile).

## The training maps' take, R4 by default (lane wr4-defaults, 2026-12-06; Accepted, the owner's pick)

`tra1scn1` to `tra4scn1` are dressed with take R at level 4 where `MERCS_DRESSING_TRAINING` is unset
(`mercs_dressing::training::DEFAULT`): the rock biome's boulders, scree and outcrops leaning to boulders, the
desert's dead snag, dry brush and dry tufts, rocks four times, dead trees three times and brush twice the clusters
a hectare the rock biome placed (lane wr3-dress's take, unchanged), with each body lying level on the floor
masked by its own triangles in place of its sphere (`TL1ROADI`, tra1's and tra2's road). His words on the world
uplift's second checklist, after flying build `wr3-1-e3056296` ("Your pick: set R or D, the level, or more than
level 4"): **"R4."**

- `off` scatters the four maps as the rock biome always has, to the placement digest (the test
  `every_map_scatters_as_before_with_the_lever_off` holds the eight scenes' pins of `c6739905`); `R1` to `D4`
  are as before; a word the lever does not know is said in the log and scatters as `off`. No other map reads it.
- The default pinned (`the_default_take_is_r4_as_pinned`, 1.2 km square, no masks): tra1 6,817 placements
  `f46d286cb482bb59`, tra2 6,856 `bb189ea35039d066`, tra3 7,358 `b78160a81d21c084`, tra4 7,867
  `d98f8bedbcecbc12`.
- The Graphics page's dressing density thins the take as it thins every map's scatter: each placement's rank
  against the density, after the level's multipliers, so a lower density is a subset of a higher one
  (`the_density_thins_the_default_take`: tra1 6,817 / 3,323 / 1,678 at 1 / 0.5 / 0.25).
