# ADR 0206: A carpet of low cover to the horizon, generated round the eye

- **Superseded by [ADR 0209](0209-the-ground-grows-its-cover.md) and
  removed from the code on 2026-11-16** (`fleet/foliage`), on the owner's
  word after he had flown the foliage ("On by default, carpet removed"):
  sections 1 to 5 and 7 (the cells by rank, the thinning, the levels, the
  baked far shadows) and the levers `MERCS_DRESSING_CARPET`,
  `MERCS_DRESSING_CARPET_TUNE` and `MERCS_DRESSING_PLANT_SHADOWS` are
  gone. Section 6's fanned recipes, the kinds and the mask are the
  foliage's. What follows is the record of the preview as it was.
- Status then: **Proposed**, 2026-11-14, the fleet's `vegetation-2` lane (round
  twenty-four); the design before the bulk of it is built. Item 11 of
  design plan, the step ADR 0201 section 8 left for later
  ("then near-field cover"). Enhanced's dressing only, a per-machine
  graphics option as all of it is (ADR 0050): nothing the simulation reads,
  no `RULE`, no protocol change. Classic stays bare. The grassland's maps
  only; the cities' hedges stay as they are (his answer 3 of checklist 22).
- Related: [ADR 0050](0050-world-dressing.md) (the dressing: the library,
  the scatter, its levels and morphs), [ADR 0201](0201-the-grasslands-ground-cover.md)
  (the meadow this replaces on the grassland: its kinds, its patches, its
  gusts); the lane's notes and stills, `<lane-scratch>\vegetation-2\`.

## Context

The owner, flying checklist 22 on bet1, out1 and rev1: "It's looking
alright but the pop-in is very obvious and crude at the moment. We'll need
to work on that. We might want to take another go at this and perhaps
build a better system for instancing these details at low-cost while
keeping them visible out to longer distances without a noticable LOD
change. larger ferns, plants and bushes can be low and spread out
(generally not taller than the top of a catapult's foot)." His reference
(`<downloads>\grass_mech4_example.png`, another team's game,
a chase view behind a Catapult) shows a low, even carpet of ferns and grass
tufts on bare sandy earth, dense at the Mech's feet and still there,
thinning gently, out to where the ground meets the haze, with no line
where it changes.

### What the meadow is and why it pops (measured)

The meadow (ADR 0201) is placed per map at load, like every other layer:
on bet1 1,545,473 grass-layer copies and 10,163 shrubs (8 passes, the
budget 1,600,000), placed in 3.2 s here and 6.4 s on the GTX 960, holding
about 221 MB more. How a copy is drawn (`mercs-client` `dressing.rs`,
`REACHES` and `select_with`):

| Layer | Levels change at | Drawn to | Its end |
| --- | --- | --- | --- |
| grass (every meadow kind) | 18 m, 40 m (times the copy's own scale, jittered 10% either way) | **80 m** | shrinks from full size to nothing over its last 15%, 68 to 80 m |
| shrubs (the leafy shrub, the three bushes) | 30 m, 80 m | **200 m** | the same, 170 to 200 m |

The reach is not the copy's: every grass copy at 80 m from the camera is
gone, whatever its size, and the frame's triangle budget (2,000,000) never
binds (bet1's views: a mean of 205 to 318 props and 3,767 to 10,805
triangles, at most 123,465), so the reaches stay at 100%. So the cover ends
in a **ring 80 m round the camera**: from the chase camera, a line across
the ground two thirds of the way to the horizon, inside which the plants
stand and outside which the ground is bare; and as the Mech walks (up to
18 m/s for a Catapult) the plants at the ring grow from nothing to full
size in under a second, all along it. The bushes do the same at 200 m.

And it is sparse: 1.55 million copies over bet1's dressing area is about
one plant to 25 m² of ground (0.04 a m²), a few hundred in a view; the
reference stands a plant to every 2 or 3 m² of covered ground. Making the
per-map placement denser costs memory and load time linearly (the 1.6M
default already costs 6.4 s and 221 MB on the GTX 960) for plants nobody
is near.

And it is tall: a meadow kind is drawn at its recipe's size times the low
plants' 1.5 (`MERCS_DRESSING_SCALE`) times its own 0.5 to 1.6 and its
cluster's vigour, so the tall grass and the bracken stand up to 4.8 m and
an upright bush 6 m, against the top of a Catapult's foot at 1.68 m (its
front toe's crest above its sole, `assets/remake/catapult/model.glb`,
`CP1LFTOE` 168 cm tall; the rear toe 1.17 m).

## Decision

### 1. The carpet: plants made from a hash of where they stand

On a grassland map the low cover is no longer placed at load. **The
carpet** (`mercs-dressing` `scatter::carpet`; the client's
`dressing::carpet`) makes it round the eye from a hash of the ground:

- The ground is cut into **cells 16 m square**, each with a fixed set of
  candidates: an 11 by 11 jittered grid (one to every 2.1 m², an even
  spread with no two plants on top of one another), every candidate's
  place, kind, size, turn, colour and **rank** drawn from a hash of its
  cell and its place in it, so a cell is the same every time it is made
  and costs no memory until the eye comes near it.
- Each candidate is kept or not by the meadow's own fields at its place
  (ADR 0201's, the same seed): the **cover** field leaves bare earth in
  patches (a candidate stands where a draw is under the field's gate), the
  **wet** and **herb** fields its zone, the **sort** field its kind within
  the zone, so the carpet keeps the meadow's patches of dry and green,
  herbs and flowers, and its colours (`Scatter::tone`'s meadow branch, the
  same function). A third of the candidates are the zone's grass (one of
  its two), the rest the zone's picked kind; a few (more along the dry
  level, as the meadow's shrubs) are bushes. The scatter's grass-layer
  mask keeps it off roads, sheets and structures, but not the spawns' and
  markers' 30 m: a Mech starts in it.
- A kept candidate stands on the support the props stand on (the relief
  and the authored sheets, `support::Ground`), its height read only when
  it is first to be drawn; a steep face (more than 30 degrees) takes none.

The scatter's grass layer and shrub layer are not placed on a grassland
map under the carpet (no passes; a shrub budget of none), so the 1.6
million copies, their 6.4 s and their memory go; the trees, rocks and the
city's props and hedges are placed as before.

### 2. Thinned by distance, one plant at a time

Every candidate has a rank in `[0, 1)` (a draw, times its kind's
**prominence**: 1 for the low tufts, about 0.7 for the knee-high kinds,
0.35 for the bushes, so the larger plants are the last to go). At a
distance `d` from the camera the carpet keeps the candidates whose rank is
under

`keep(d) = 1` within `D0` (30 m), `(D0 / d)^1.5` beyond it, and that
times a smooth step from 1 to 0 between `R1` (250 m) and `R` (400 m, or the
fog's limit if nearer); the plants left standing are grown by
`(d / D0)^(1.5 × 0.17)`, at most 1.5 times, so the thinned ground keeps its
cover (`scatter::carpet::Thinning`). The first build thinned as `D0 / d`
with nothing grown; it held twice the plants a view and cost the GTX 960's
machine 8 ms of CPU a frame (*Evidence*).

`D0 / d` is the thinning that holds the carpet's look: from a camera a few
metres up, a metre of ground farther away takes up less of the screen
roughly as `1 / d` faster than the plants on it shrink, so a constant
density would thicken into a solid band with distance and a steeper
thinning would empty it. A candidate does not appear or vanish at its
distance: **it grows from nothing to its size** as `keep(d)` passes its
rank by a quarter (from a quarter farther out to where `keep(d)` equals
its rank; at 200 m that is over the 50 m from 250 m in), so the ground
thins plant by plant, at every distance, with no ring and no cell edge:
neighbouring plants have unrelated ranks. Beyond `R` the ground's own
colour carries on: the grassland's ground texture is already green, and
the carpet's last plants there are a pixel or two.

At the Options' *World dressing* density the ranks are compared with
`keep(d)` times the density, so 25%, 50% and full thin the carpet evenly.

### 3. Low and spread out

Each kind's drawn height is its own range in metres, not the recipe's
size times a factor (`scatter::carpet::KINDS`): the rosettes 0.2 to 0.4 m,
the short and lush tufts 0.4 to 0.9 m, the dry and orange clumps and the
flowers 0.5 to 1.1 m, the knee-high kinds (docks, seed heads, thistles,
flower spikes, ferns) 0.65 to 1.4 m, the tall grass 0.9 to 1.5 m, the
bracken 1.1 to 1.6 m, the bushes 0.9 to 1.6 m and squashed (their width
kept 1.4 to 2.2 times their height): **nothing over 1.6 m**, under the
Catapult's foot. The heights are drawn small more often than large, and a
slow field makes patches of taller and shorter ones. (The first look,
with the heights about 0.6 of these, read as a sprinkle of specks from the
chase camera; these are the first look's 1.6 times.) Generator version
8 lowered the fanned kinds' heights with their meshes (section 6).

### 4. Its levels and its cost

A carpet plant is drawn with the grass layer's meshes and levels
(the nested library's fans and bushes, morphing between levels at 18 m and
40 m times its size), its sway and the gusts, into the grass layer's
instance batches: no new mesh, shader or pipeline. Its shadow is cast
within 25 m of the camera only.

The cost by estimate, to be measured: about 0.4 candidates a m² stand
(bare patches taken out), so a view of about 90 degrees holds about
`0.4 × 1.6 × (450 + 30 (R − 30))` ≈ 7,000 plants, most at level 2 (8
triangles a fan); the cells round the eye out to `R` hold about 250,000
candidates (a few MB), of which only those drawn have their heights read.
A cell is made (hashing only) when it first comes within `R`, and dropped
two cells beyond; a frame touches only the candidates under `keep` at its
cells' nearest point.

### 5. Levers and the control

- `MERCS_DRESSING_CARPET=on`: the carpet on the grassland's maps, **a
  preview, off by default** (the owner's choice in round twenty-four: in
  that round's flight as a preview, flown with
  `-Levers @{ MERCS_DRESSING_CARPET='on' }`, while its cost and look are
  worked on); unset or anything else, the meadow as it was (ADR 0201, the
  flight build of checklist 22), his control.
- `MERCS_DRESSING_CARPET_TUNE=near=30,far=250:400,power=1.5,size=1,grow=0.17`
  (any of them): the thinning and the plants' size over the built, for a
  look. The rest are constants of `scatter::carpet` (the grid, the kinds'
  heights and prominence), each a look to be shown him rather than a
  derivation.
- The review instruments (`dressing::review`) and the archive placement
  digests hold the carpet off unless a run asks for it: they review and
  pin the meadow placed over the map, which the lever keeps.
- `MERCS_SELFTEST_STILLS_VIEW=chase`: the self-test's timed stills
  (`MERCS_SELFTEST_STILLS_AT`) from the chase camera, the strip's
  instrument.

### 6. Fanned out and drawn into the ground (round twenty-four's look)

The owner, on the carpet's stills: "our grass tufts need to fan out a
lot more (they've very vertical currently) and all grass and bush detail
items don't appear to blend particularly well with the ground, standing
out quite prominantly at the moment. Perhaps it's a bit too sharp? It
currently has the appearance of lego scattered across the ground rather
than naturally occuring flora." The fleet's `vegetation-look` lane.
Enhanced's dressing only; Classic draws none.

**Fanned out** (`mercs-dressing`, generator version 8; the carpet's, the
meadow's and every biome's alike, since they share the library):

- The grassland's fans leave the ground lower and arch further: the grass
  kinds' rise from 72 to 81 degrees down to 46 to 64 (`grass_short` 1.25
  to 0.95 radians, `grass_dry` 1.3 to 1.0, `grass_tall` 1.36 to 1.08,
  `grass_seed` 1.42 to 1.12, `grass_rust` 0.95 to 0.8), their droop up
  (0.12 to 0.24 and so on), the flowers, thistles and spikes a little
  (1.4 to 1.5 radians down to 1.15 to 1.25), the ferns and the dock 0.2
  to 0.25 radians lower; `grass_dry` 10 cards for 8.
- Each card's rise strays from its fan's by up to 0.3 radians either way
  (`cards::FAN_RISE_JITTER`; 0.15 before), so a clump's blades leave
  its foot at their own angles, some low and arching, some steeper.
- Every biome's grass tufts (`Build::Grass`, the grassland's
  `grass_lush`, the desert's, ice's, rock's and burnt forest's grass)
  lean their tips out by 0.7 to 1.1 of their height (0.2 to 0.45
  before), and are as low as keeps them in the grass kind's 0.4 m reach
  (`props::TUFT_LEAN_REACH`, their lean times their height at most
  0.26 m), so their kind's reach holds.
- A fan's reach (`Fan::reach`, the farthest its cards may lie from its
  foot) grows with its lower cards, and the scatter widens a layer's
  mask by its recipes' largest reach: the meadow keeps a little farther
  from the roads, sheets and structures, and the desert's brush (a fan)
  widens its pieces' mask. The meadow's placement digests move (the
  client's `dressing::placing`, every row: bet1 to bet5 and sig2 over
  the same counts but bet4's, bet3's and bet5's, 785, 6 and 544 fewer
  of the scatter's copies; mcc4's and mcc7's under both plantings over
  the same counts); every street, roof and tier count stands.
- The carpet draws a kind at a height in metres, its mesh scaled to it
  (section 3), so a lower mesh would be drawn larger: the fanned kinds'
  heights in `scatter::carpet::KINDS` are version 7's times their mesh's
  new height over its old (from 0.87 for the thistle down to 0.48 for
  the lush tuft), each drawn at the scale it was, lower and wider.

**Drawn into the ground** (the client's `dressing::ground_blend`, the
instanced shader's `low_colour`): the meshes of the dressing's `grass`,
`cover` and `shrub` kinds (the tufts, the ground cover's fans, the
shrubs and bushes; not the trees, rocks, pieces or a planter's
succulents) carry one over their prop's height, so the shader knows each
fragment's share of the way up its plant; every other mesh carries 0 and
draws as before to the bit. On a low plant:

- its normal is its card's (toward the eye) bent three quarters of the
  way to its copy's up, so it is lit as the ground it stands on, and it
  takes no normal map and no highlight;
- its colour loses a fifth of its saturation and is drawn 0.12 of the
  way toward the ground's;
- its root, the lowest 45% of its height, turns from the ground's
  colour at 0.85 of its brightness at the foot to its own, so there is
  no line where it meets the ground;
- its cut edge (its albedo's alpha from one half to 0.9) takes up to
  0.35 of the ground's colour, softening its outline against the ground;
- from 25 m to 250 m it melts into the ground's colour, up to 0.4 of
  the way.

A stronger set (`grey=0.35,toward=0.25,dark=0.7,edge=0.5,melt=0.55`)
was the first built; from the chase camera it all but hid the carpet
and drew the dry kinds as dark smudges, so the milder one is built and
the stronger kept as a lever's look.

The ground's colour is the floor image's mean, as Enhanced's debris takes
it; a map whose floor has no image (bet1) takes `NO_FLOOR`, bet1's grass
as drawn in the flight build's still over its light. Each term is a look
chosen on the stills, not a derivation.

`MERCS_DRESSING_BLEND=off` draws the low cover as before (the shader's
control; the meshes stay fanned); `MERCS_DRESSING_BLEND=bend=,grey=,
toward=,root=,dark=,edge=,melt=,near=,far=` (metres) and `colour=r:g:b`
(0 to 255) tune it for a look.

### 7. Its shadows out to the distance, baked (round twenty-four's shadows)

The owner, on section 6's stills: "the shadows only seem to show for
tufts and plants that are quite close to the camera, I understand that
this is likely a cost concern, could we either cheaply bake the shadows
from the plants, or perhaps shadow cast at a much lower resolution for
these out to a further distance and then smooth the shadows perhaps?"
The fleet's `vegetation-shadows` lane. Enhanced's dressing only, under
modern shadows; Classic draws none.

**Where the plants' shadows stopped** (measured, bet1's first frame):
the shadow map is three cascades of 2048 texels about the eye, 1 to 48 m
(a sphere of 48.6 m, texels of 4.8 cm), 48 to 153 m (15 cm) and 153 to
800 m (80 cm). The props cast at full detail into the first alone
(`MERCS_SHADOW_PROPS=1`); the far casters (G7) draw the trees, rocks,
shrubs and street props into the other two in their coarsest form, but
never the grass layer, which the carpet's plants are drawn as. So the
carpet's plants cast within 25 m of the camera (`carpet::CAST_REACH`)
and none beyond; the meadow's grass within the first cascade's 48.6 m;
the meadow's shrubs, a shrub layer, out to 200 m.

**His two options, each tried** (`MERCS_DRESSING_PLANT_SHADOWS`, the
client's `dressing::plant_shade`):

- **A coarse cascade** (`cast=<metres>`, with `MERCS_SHADOW_PROPS=3`):
  the carpet's plants drawn into all three cascades out to 250 m, the
  second's 15 cm texels and the third's 80 cm read through the receivers'
  tent filter (four texels wide: 60 cm and 3.2 m), so past 153 m its
  shadows are soft patches. Built from levers alone, the trial of the
  idea before a cascade of the plants' own.
- **A bake** (`baked`): each carpet cell's plants lay a soft shadow on the
  ground once, when the cell first comes within a window about the eye,
  and the relief ground's shader takes it away from the key light's
  share as it does the map's.

**Their cost on the GTX 960** (the R2; bet1, the census's `city-flight`,
the owner's bet1 recording replayed, the carpet on; a variant's two runs,
A B B A; the GPU's frame span and rows, the CPU's whole-frame median):

| Variant | GPU frame | Shadow map | Relief ground | CPU frame |
| --- | --- | --- | --- | --- |
| no plant casters (`off`) | 24.51, 24.54 | 0.64, 0.64 | 5.61, 5.62 | 22.8, 22.9 |
| casters within 25 m (`near`, as flown) | 25.37, 25.17 | 0.76, 0.75 | 5.64, 5.62 | 23.6, 23.7 |
| **within 25 m, baked beyond (`baked`)** | 25.61, 25.61 | 0.75, 0.75 | 5.74, 5.75 | 23.9, 24.0 |
| the props in three cascades, the carpet within 25 m (`near`, `MERCS_SHADOW_PROPS=3`) | 26.14, 26.22 | 0.90, 0.90 | 5.62, 5.62 | 24.5, 24.6 |
| the props in three cascades, the carpet to 250 m (`cast=250`) | 34.95, 35.16 | 1.21, 1.23 | 5.65, 5.69 | 31.9, 32.0 |

The carpet's casters within 25 m cost the 960 about 0.8 ms of CPU and
0.1 ms of the shadow map today. Casting them to 250 m costs 7.4 ms more
CPU (the CPU's `lit` work 6.0 to 15.1 ms a frame: the carpet's cells all
round the eye walked for each cascade) and 0.3 ms more in the map: the
960's frame from 26 to 35 ms. A cascade of the plants' own could be drawn
less often (the sun does not move, and the eye's position alone changes
it), but each redraw would still walk the carpet all round the eye to
250 m, a frame's 7 ms spike. The bake costs 0.12 ms in the relief
ground's row (one filtered read a fragment) and about 0.3 ms of the CPU's
median, its cells baked as the window gains them: 1,824 cells over the
run, 314 to 331 ms of CPU in all (about 175 µs a cell on the R2), most of
it the window's first 1,300 cells at the mission's first frame.

**Built: the bake** (on with the carpet; its casters within 25 m kept):

- **The window**: 40 carpet cells square about the eye's cell (640 m),
  32 texels a cell's side (50 cm), held as a torus (a place's texel at
  the place modulo the window, the sampler wrapping), one texture of
  1280 by 1280 by four bytes and its mip levels down to a cell's one
  texel (6.6 MB, 8.7 MB with them). A window moved by a cell bakes only the
  cells it gained. Every cell the ground reads (within 260 m, the bake's
  reach) is baked when it is needed, nearest first; the window's last
  three rows, which a walk gains, while a frame's budget (1 ms) lasts.
- **A plant's shadow**: an ellipse from its foot along the light's way
  across the ground, as long as its height throws (held to four times
  its height) and half as wide as it spreads (`width=0.45` of its height
  times its kind's spread), soft from two fifths of the way out to its
  edge, a tuft's opacity 0.5 at its middle and a bush's 0.75. A plant
  thinner than a texel is spread over one with its opacity thinned, so a
  band of small tufts keeps its share. The plants of a cell and of its
  eight neighbours that reach it are baked into it, so no shadow ends at
  a cell's edge.
- **Thinned as the carpet is**: a texel's four bytes are four bands of
  the plants' ranks (0 to 0.06, to 0.17, to 0.45, to 1); the ground keeps
  a band's shadow by the share of its ranks the carpet keeps at the
  fragment's distance (`Thinning::keep` times the Options' density), so a
  shadow is drawn about as far out as its plant. A band's plants are
  baked at their band's growth where it thins away (1.4, 1.35, 1.2 and
  1.05: the carpet grows the plants it leaves standing).
- **Where the map's shadows end**: the bake fades in from 21 m to the
  casters' 25 m, and the ground takes the darker of the map's shadow and
  the bake's, so a plant there is not shadowed twice; it is eased out
  from 230 to 260 m, where the carpet's plants begin to go.
- **It does not sway**: the plants' casters within 25 m sway with them;
  past 25 m a 10 cm sway of a plant's tip moves its shadow by about two
  pixels from the chase camera, and past 40 m by under one. Its texels
  are 50 cm, so a baked shadow is a soft patch, never a blade's outline.

`MERCS_DRESSING_PLANT_SHADOWS=near` is the control (the carpet as it flew
before: its casters within 25 m alone); `off` draws no plant shadows (an
instrument); `cast=<metres>` the coarse cascade's trial (with
`MERCS_SHADOW_PROPS=3`). `MERCS_DRESSING_PLANT_SHADE_TUNE=strength=1,
opacity=0.5,bush=0.75,width=0.45,from=21` tunes the bake's look;
`rings=1` draws thin dark rings 25, 50, 100 and 200 m from the eye across
the ground, the stills' key to their distances.

**The meadow** (Enhanced's default this round) is not given the bake: its
grass casts within the first cascade's 48.6 m and ends at 80 m, so a bake
would fill only the ring between, and its shrubs already cast far. It
could take one (its grass-layer copies by cell into the same window) for
about the carpet's cost; the carpet is the grassland's way on.

## Consequences

- A grassland map loads in about the time its trees and rocks take; the
  copies kept for the whole map drop by about 1.5 million.
- Every frame on a grassland map does a little more CPU work (the cells
  round the eye, the ranks under `keep`, the instances) in place of a
  selection over 1.6 million copies in their cells; to be measured with
  the lit-split marks.
- No biome but the grassland moves, and no library or scatter pin moves:
  the carpet adds a generator beside the scatter and changes none of its
  streams. The client's placement digests of bet1 to bet5 change (the
  grass and shrub layers are not placed) and are re-pinned; the desert's
  and the cities' stand.

## Evidence

**Section 7, the shadows** (`<lane-scratch>\vegetation-shadows\`):
the GTX 960's runs (section 7's table) in `r2\20261114-185507-vsms2`
(near and baked) and `r2\20261114-185839-vsts2` (off, the trial and its
control), the exe of `e024f582`. The relief ground alone takes the bake
(the authored sheets' ground does not yet); bet1, out1 and rev1 stand on
the relief.

The chase stills (the vegetation-2 lane's cameras walking out: bet1 and
out1 at 10 s, rev1 at 6 s; the carpet on, the HUD off; one release exe
of `78859581`, `exe-s3`, by the lever): before (`near`, the casters
within 25 m, as flown), after (`baked`), the coarse cascade's trial
(`cast=250` with `MERCS_SHADOW_PROPS=3`) and the rings still (25, 50,
100 and 200 m), whole frames in `look\s3-whole.png`, the far field at
1:1 right of the Mech in `look\s3-far.png`, and each ring's band
enlarged half again in `look\s3-bands.png` (the rows found from the rings
still against the after, which differ only by the rings; a red tick at
each cell's left edge marks the ring). Every cell of every sheet is
drawn. The share of each band's ground the bake darkens by more than 8
levels in 255 (`look\s3-band-stats.txt`):

| Band | bet1 | out1 | rev1 |
| --- | --- | --- | --- |
| 50 m | 14.0% | 14.9% | 5.9% |
| 100 m | 6.2% | 6.5% | 5.8% |
| 200 m | 0.8% | 1.4% | 2.5% |

So from the chase camera the baked shadows read plainly at 50 m, as
fainter patches at 100 m, and at 200 m only under the larger bushes: the
plants there are a few pixels tall and the carpet has thinned them. The
trial's cascades darken less of each band than the bake (bet1 2.3%,
1.0% and 0.2%; `look\s3-band-stats-trial.txt`): they draw a plant's
outline, where the bake lays a soft patch as wide as the plant spreads
(`MERCS_DRESSING_PLANT_SHADE_TUNE` narrows or lightens it).

On this PC's RTX 3090 (bet1's flight replayed, the carpet on, near
baked baked near; `local\g1-*`, `local-g1-summary.txt`) the relief
ground's row was 1.13 and 1.50 ms near, 1.63 and 0.98 baked, the CPU's
median frame 17.8 and 15.0 ms near, 15.6 and 13.5 baked: the bake's cost
under the noise of a machine other lanes were building on. The GTX 960's
table above is the measure.

**Section 6, the look** (`<lane-scratch>\vegetation-look\`): the
vegetation-2 lane's chase cameras walking out (bet1 and out1 at 10 s,
rev1 at 6 s), the carpet on and the meadow, before (the carpet at
`07745158`, the meadow the flight build `c6898e83`) and after:
`look\v3-walk.png`, closer in `look\v3-close.png`, the two sets of
terms beside the before in `look\v2m-close.png`, out1 beside his
reference in `look\v3-vs-reference.png`. The carpet's triangles a view
fell 4 to 7% (bet1 39,706 to 38,202, out1 47,737 to 44,388, rev1 46,362
to 43,723; the plants a view the same); the meadow's within 3%. On this
PC's RTX 3090 (bet1's flight replayed, the carpet on, A B C C B A) the
props' GPU row was 0.21 and 0.30 ms before, 0.21 and 0.26 after, 0.16
and 0.26 with the blend off, the shadow map's 0.18 to 0.32 in all three:
no cost above the run's noise. The GTX 960 was not measured: its disk
was full (round twenty-four).

**Sections 1 to 5**, pending: the measurement stills of the meadow popping (chase camera, at a
walk), the carpet's stills on bet1, out1 and rev1 against the flight build
from the same cameras, a strip across the old 80 m ring, one still framed
like his reference, the GTX 960's GPU frame on bet1, the map's start-up
time and memory.
