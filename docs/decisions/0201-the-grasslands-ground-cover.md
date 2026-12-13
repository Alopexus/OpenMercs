# ADR 0201: The grassland's ground cover: ferns, weeds, flowers and dry grass in patches, and gusts across them

- Status: **Built**, 2026-11-13; not yet flown; seen drawn, its cost on
  the RTX 3090 and the GTX 960 and its motion measured (see *Evidence*).
  Item 11 of the next ten
  (design plan): the grassland (`d1e3d9f9`), then the other
  four biomes' set pieces and the desert's tumbleweeds (`8b7d3a92`,
  sections 6 and 7); then the owner's two answers to the evidence: the
  dense meadow by default (`3df67332`, section 8) and bolder set pieces
  (`39d65739` and its tuning `e44ecc7b`, section 9, generator version
  5); then the owner's word on the density sheet: the grassland's variety
  (`ea49fb8b`, section 10, generator version 6); then, after his flight
  of checklist 22, the desert's ribcage whole at every distance and half
  its size (round twenty-four, section 11, generator version 7; the
  grassland's ground cover itself is ADR 0206's next). Enhanced's
  dressing only, a per-machine graphics option as all of it is (ADR 0050):
  nothing the simulation reads, no `RULE`, no protocol change. Classic
  stays bare.
- Related: [ADR 0050](0050-world-dressing.md) (the dressing: the library,
  the scatter, the drawing, its levels and morphs); the lane's notes and
  stills, `<lane-scratch>\vegetation\`.

## Context

The owner, adding item 11: "I really like what they've achieved with the
grass tufts, bushes, shrubs and plants. Perhaps we can improve our current
vegetation detail system to produce something more like this on green
(grassy) maps and also perhaps a few more detail set pieces for other
biomes too to add a bit more detail to them also, to a lesser degree." His
reference (another team's remaster of another game, a style reference for
density, variety and clustering only) shows rolling grassland covered to
the horizon in low plants **in patches**: green grass tufts, dry tan and
orange clumps in their own patches, fern-like fronds and broad-leaved weeds,
bare earth between, colour varying by patch rather than plant by plant. And,
during the round: "the vegetation should move in the wind (in case that
wasn't being considered already)."

What the grassland drew (ADR 0050, D3b and N10): one grass tuft (32
triangles), a leafy shrub, a broadleaf, a conifer and a mossy rock; the grass
layer's clusters mixed at random over the ground at about 400 tufts a
hectare (the grassland's four passes), held to 400,000 a map by the
budget. From the cockpit the ground read as an even sprinkle of small tufts
(the "before" row of the stills).

## Decision

### 1. Four new plants, one generator

`cards::nested_fan` (`mercs-dressing`): a fan of cut-out cards round a foot,
each a strip of one atlas cell leaving the ground at its own angle and
arching down, its width across its bearing. One generator makes four kinds,
recipes of the grassland's set after D1's five (whose names and seeds stay):

| Recipe | Cell | Cards | Shape | Triangles (levels 0, 1, 2) |
| --- | --- | ---: | --- | --- |
| `grass_dry` | dry grass, seed heads | 8 | upright blades, crossed, 1.1 m | 32, 8, 4 |
| `fern` | a frond | 6 | ringed, rising at 57 degrees and arching, 1.2 m | 48, 12, 4 |
| `weed` | a broad leaf | 7 | ringed, low (31 degrees), 0.7 m | 28, 8, 4 |
| `flowers` | stems and heads | 6 | upright, crossed, 0.8 m | 24, 6, 4 |

A new kind, **`Kind::Cover`** (budget 48, 16 and 8; reach 1.4 m), scattered
in the grass layer, so it takes the grass layer's levels (18 and 40 m, out to
80 m, each scaled by the copy's size) and its drawn size (the tufts' 1.5).
The levels nest as N10's do: level 1 keeps every other card, level 2 two of
them, each finer level carrying its morph onto the next (the fern bends in
4, 2 and 1 pieces, each a multiple of the next, so its morph lands exactly:
`lod-census` residual under 0.2% for all but the dry clump, whose tapered
blades move as a tuft's do, 1.2%).

**Sway**: every vertex's sway weight is its share along its card (0 at the
foot, 1 at the tip), so a frond bends from its stalk along its length, a
blade sways at its tip and a leaf lifts at its end; the shader's wind and a
blast's push move them as they move the tufts.

### 2. The atlas: sixteen cells

The foliage atlas grows from 1024² (four cells of 512²) to **2048², sixteen
cells of 512²** (`maps::ATLAS_GRID`): D1's four cells keep their size and
are painted texel for texel as before, the ground cover's four follow (dry
blades with seed heads, a fern frond, a broad leaf with its veins, meadow
flowers in three colours a biome sets), and eight are left clear for the set
pieces. Every biome's look (`FoliageLook`) gains the four cells' colours.

- **The generator's version is 2** (3 with the set pieces, section 6, and
  4 with the tumbleweed redrawn, *Evidence*) and the cache's folder
  `p2-g4-s0-512-1024-2048-<form>`, so every biome is
  built afresh once. **The
  seeds keep version 1's streams** (`props::SEED_VERSION`), so no prop of
  D1's moves: only its foliage's texture coordinates moved with its cell.
  The library's fingerprints are re-pinned (`tests/library.rs`, `kept.rs`,
  `nested.rs`), in release and debug; the tests' small foliage map doubles
  (64 to 128) so their cells stay the size they were.
- **The cost**: a biome's foliage maps on the device grow from about 17 MB to
  about 67 MB (three uncompressed maps of 2048² with their levels,
  computed); a biome's first build paints four times the atlas.

### 3. The meadow: patches, bare earth, green and dry

`scatter::Meadow`, the grassland's `GRASSLAND_MEADOW`: three slow fields
over the ground (two octaves of value noise each, from the scene's seed,
under octaves clear of the layers'), read at each grass cluster's centre:

- **cover** (60 m): under its threshold a cluster's chance falls to nothing
  over the field's edge, so about a third of the ground is bare earth; on
  covered ground the chance is 1.6 times the class's, so the patches are
  denser and the layer's total about holds;
- **wet** (90 m): under its level the grass is the dry clump, over it the
  green tuft, the boundary ragged by a draw either way;
- **herbs** (35 m): past its level the cluster is of ferns on wet ground,
  weeds between and flowers on dry.

A cluster's members are its kind three in four, the rest the grass the wet
field gives at the member's own place. **The colour follows the field**
(`Scatter::tone`, the copy's paint): the green kinds yellow toward the dry
patches and the dry clumps pale into them, so colour changes by patch, not
plant by plant. Only a biome with a meadow draws its fields, so no other
biome's scatter moves; the grassland's does (the scatter's pinned
fingerprint, and the client's placement digests for the grassland scenes,
re-pinned). The masks that keep props off roads, structures, routes,
markers, starts and rivers hold the new plants off them too (the grass
layer's mask is widened by the layer's widest reach, now the fern's).

### 4. Gusts across the ground

`dressing::gust`: the grass and shrub layers' copies swing by their layer's
sway times a gust factor at their place, 0.5 between gusts and 2.2 under a
gust's crest (about 1.03 on average over the ground), the crests travelling
downwind at 7 m/s with a 45 m wavelength and their fronts bowed by a slow
wave across the wind (80 m). It is computed on the CPU per copy from its
world position and the presentation's time when the frame's instances are
made: **no shader change**, the instance's sway amplitude only, the same in
both eyes and in a shadow cascade. `MERCS_DRESSING_GUSTS=off` sways every
copy by its layer's sway alone, as before.

### 5. Classic

Classic's presentation draws no dressing (ADR 0050), so none of this. It
stays bare (the owner's answer, 2026-11-13: "Classic stays bare").

### 6. The set pieces of the other four biomes

The owner's answer (2026-11-13), all four of the proposal's: "Rock outcrops
and scree fans, Burnt stumps and fallen logs, Frosted ice shards, Desert
brush and bleached bones", to a lesser degree than the grassland's cover.

**In the library** (`props::Set::pieces`, built after each biome's recipes,
so D1's props keep their names, seeds and shapes; a new kind, **`Kind::Piece`**,
budget 1,280, 320 and 80, reach 6 m (the widest but the outcrop, a fallen log, 4.1 m), scattered with the rocks; the bedded outcrop's reach is its own, 9.5 m, section 9):

| Biome | Recipe | Generator | Triangles (levels 0, 1, 2) |
| --- | --- | --- | --- |
| rock | `rock_outcrop` | `pieces::beds` (generator version 5, section 9): three or four beds of the rock generator, 6 to 15 m along the scarp, each standing back from the one below at the scarp, the stack dipping 11 to 24 degrees, the scarp facing its `+x` (before it one tilted boulder 2.6 to 4 m) | 960 to 1,280, 240 to 320, 60 to 80 |
| burnt forest | `log_fallen` | `pieces::log`: a trunk 5 to 8 m lying sunk a fifth of its radius, flared and torn at its root end, snapped at its top, three branch stubs | 316, 116, 32 |
| burnt forest | `stump_burnt` | `pieces::stump`: 0.8 to 2.2 m, flared, its top splintered and capped, three roots into the ground | 244, 96, 20 |
| ice | `ice_shard` | the rock generator's, tall (3.4 times its width), faceted, leaning 5 to 29 degrees; since version 5 the strays round a cluster | 320, 80, 20 |
| ice | `ice_cluster` | `pieces::shards` (generator version 5, section 9): three to six faceted blades of the rock generator from one root, the tallest 3.8 to 6.5 m, splayed and leaning together | 720 to 960, 180 to 240, 60 to 80 |
| desert | `bones_ribcage` | `pieces::bones`: a spine 3.6 to 5.6 m half sunk, six pairs of ribs curving up and in over it (some broken short or gone), a skull at its head; since version 7 every rib at every level, half the size (section 11) | 456 to 600, 208 to 288, 54 to 78 (version 7: 712 to 984, 336 to 480, 190 to 270) |
| desert | `brush_desert` | `cards::nested_fan` of the twig cell, ten cards ringed (a shrub) | 60, 10, 4 |
| desert | `tumbleweed` | `pieces::tumbleweed`: twelve twig cards, each a twig whose stem is at the centre and whose branches reach out a radius along its own way, the ways spread over the sphere (generator version 4; rolled by the client, below) | 24, 12, 6 |

The log, the stump and the ribcage are **tubes** (`pieces::Tube`): rings laid
once at level 0's resolution, each coarser level keeping every second and
fourth ring and every other side, so it is a subset of level 0's vertices,
and each level but the last morphs its dropped vertices onto the coarser
level's edges and faces; a stub, a root or a rib a level leaves out collapses
onto its foot over the level before. Every piece is rigid (sway 0) but the
brush, whose cards sway along their length as the cover's do. Bones and
logs are on the bark map, outcrops and shards on the rock map.

**In the scatter** (`scatter::Piece`, per biome `scatter::pieces`): a set
piece takes a share of one layer's clusters, chosen by a hash of the
cluster's cell rather than a draw, so every other cluster keeps its stream
and its place (test `the_set_pieces_take_a_few_clusters_and_move_nothing_else`):
its centre's recipe at the cluster's centre (if it is masked or thinned
away its members go too) and its members round it, each drawing what an
ordinary member draws.

| Biome | Piece | Layer, share | Members | Tone |
| --- | --- | --- | --- | --- |
| rock | an outcrop and its scree | rock, 0.15 | 6 to 12 of the biome's `rock_scree` in a fan off the scarp, 3.5 to 14.5 m out and 34 degrees either side, larger farther out (5 to 10, 3 to 12 m, before version 5) | none |
| burnt forest | a fallen log | rock, 0.10 | 0 to 2 logs or stumps within 7 m | none |
| burnt forest | stumps | rock, 0.14 | 1 to 3 within 6 m | none |
| ice | a shard cluster | rock, 0.20 | an `ice_cluster` and 0 to 2 lone `ice_shard`s within 6 m (3 to 6 lone shards within 2.5 m before version 5) | paled and blued (1.35, 1.5, 1.75) |
| desert | brush | shrub, 0.35 | 2 to 4 within 5 m | none |
| desert | a ribcage | rock, 0.10 | none | bleached (1.6, 1.7, 1.9) |

The tone is the placement's colour over its prop's (`Scatter::tone`, the
copy's paint, as the meadow's): frosted ice from the ice's grey rock map
and bone from the desert's bark map, so no map is added. Every biome but
the grassland moves its scatter (the client's placement digests re-pinned:
see *Evidence*); the grassland's does not.

### 7. Tumbleweeds

The owner: "Perhaps occasional tumbleweeds for desert biomes as well."
`dressing::tumbleweeds` (client only, cosmetic as the dressing is): on a
desert map six roll, each along a **lane** 480 m straight downwind through a
place within 220 m of a spawn, its ground's height read once when the
dressing is made (every 2 m, the surface the props stand on), so a frame
only reads the lane back. Each rolls on at 3.2 m/s times (0.2 + 0.78 times
the gust at its place) (`dressing::gust`, the grass's), so it slows between
gusts and runs under a crest, turning about the axis square to the wind by
as far as it has rolled over its radius, hopping a little; at the lane's
end it fades out (the copy's coverage, the levels' dither) and comes in again
at its start. It moves only when the presentation's time does, so both eyes
and a shadow cascade see one place, and it is drawn with the rocks.

### 8. The dense meadow by default (round twenty-two, the owner's answer)

Shown the three densities (*Evidence*, the budget: 400,000 as built,
800,000, and 1,600,000 at eight passes), the owner chose "1.6M now, then
near-field cover": the dense meadow as the grassland's default now, and a
ground cover generated round the eye as he walks (dense near, thinning out)
as its own later step. So, in the client: `MERCS_DRESSING_GRASS_GRASSLAND`
unset is **eight** passes (four before), and `MERCS_DRESSING_GRASS_BUDGET`
unset keeps the grassland's grass layer to **1,600,000** copies a map
(`dressing::GRASSLAND_GRASS_BUDGET`). Every other biome keeps its one pass
and the scatter's 400,000, which none of their maps reached, so none of
them moves; the lever, set, still applies to every biome. The review
launcher flies eight passes (`-GrasslandMultiplier 8`) and leaves the
budget to the client unless `-GrassBudget` names one; the GTX 960's census
pins eight passes. With them bet1, bet2 and bet3 fill the 1,600,000 (bet1
1,611,920 copies of every layer, 411,920 before), bet4 and bet5, smaller,
stop short (1,436,341 and 1,022,669 with their cities' props). The
dressing's making now prints the process's committed memory and working
set before and after it, so its cost is measured, not estimated
(*Evidence*).

### 9. Bolder set pieces (round twenty-two, the owner's answer)

Shown the set pieces drawn, the owner chose "Bigger outcrops, shard
clusters": rock outcrops 6 to 15 m across with real ledges and a scarp (the
first build's was a boulder about 3 m across with its scree), and ice
shards in leaning clusters (the first build's a single blade); the logs,
stumps, brush and bones as they are. Generator version 5:

- **The rock generator's beds.** `rock::Shape::boxy`: a superellipsoid's
  squareness before the noise and the cuts (exponent `2 + 2·boxy`), so a
  bed is flat on top and steep at its edges; 0, every other rock, takes no
  arithmetic and moves none of them. `pieces::beds` lays three or four such
  beds (`boxy` 2, five cuts, light bumps) on one another, each 0.18 to 0.3
  of the outcrop's half-length thick, each standing back from the one below
  at the scarp by 0.12 to 0.25 of its half-breadth (the lower bed's top a
  ledge) and drawing in a little at its far end; the stack, 6 to 15 m along
  its scarp and 0.55 to 0.8 of that down its dip, is turned 0.2 to 0.42
  radians about its `z` (the scarp's side up) and sunk till the scarp's
  foot is in the ground, so its far end dips under it. Over 24 seeds a
  6 to 8 m outcrop's crest stands 1.6 to 2.3 m, a 13 to 14 m one's 3.7 to
  4.5 m (one of 12.7 m, 5.4 m). The beds are rounded boxes with no cuts
  (`boxy` 3): with the rock's random cuts (the first try) the thin beds
  were sliced into lenses that read as leaning slabs, not ledges. Each bed is a rock of subdivision 2, 1 and 0, so four beds are a
  piece's 1,280, 320 and 80 triangles, nested and morphing as a rock does.
  Its reach is its own (`scatter::recipe_reach`, `OUTCROP_REACH` 9.5 m;
  the widest of seed 0's three, 6.1 m), so only the rock biome's masks
  widen; the scree's fan moves out with it (the scatter's table above).
- **The ice's clusters.** `pieces::shards`: three to six faceted blades of
  the rock generator (as the lone shard's, 0.09 to 0.14 of their height
  wide) from one root, the tallest 3.8 to 6.5 m standing near the root and
  the others 0.4 to 0.85 of it, their feet up to 1 m out, each splayed 0.12
  to 0.4 radians from the cluster's axis toward its own side, and the
  whole cluster leaning 0.15 to 0.35 radians toward its `+x`. The two
  tallest are rocks of subdivision 2, 1 and 0 and the others of 1, 0 and
  0, so six keep within a piece's budget (960, 240 and 80); level 2 keeps
  the four tallest, the others collapsing onto the tallest's foot over
  level 1. The scatter lays a cluster at each of the ice's piece clusters
  with up to two lone shards within 6 m.

### 10. Variety: many kinds in their own patches (round twenty-two, the owner's word)

After the density sheet the owner asked for "a good bit more variety in our
grass tufts, bushes and plants compared to what we currently have ... to
produce something closer to what I presented in the screenshot earlier".
From the chase view the dense meadow read as one green tuft repeated: its
five kinds shared one size, one silhouette and nearly one colour, the dry
patches barely showed and no bush stood above the grass. Generator version
6, the grassland's alone (every other biome's library, atlas and scatter
are version 5's to the byte, their pins the control):

- **The atlas's last eight cells**, painted only where a biome's look has
  them (`FoliageLook::meadow`, the grassland's `MeadowLook`), so every other
  biome's atlas is painted as before: tall wispy blades going to straw (some
  plumed), grass stems with nodding seed heads, broad curling orange-brown
  blades, a dock's long leaf (a wavy margin, a red midrib), thistle and
  teasel stems with spiny leaves, a bracken frond (a triangle of pinnae of
  leaflets), flower spikes in purple, pink and white, and a dense mass of
  small leaves lit on top for a bush's cards.
- **Nine more ground-cover kinds** (`Kind::Cover`, the fan generator, within
  48, 16 and 8 triangles), at three heights before the copies' scale (the
  drawn size 1.5 and each copy's own, below): ankle, a short dense tuft
  (`grass_short`, twelve tapered blades, 0.45 m), a broad-leaved rosette
  (`rosette`, eight leaves nearly flat, 0.55 m) and the orange-brown clump
  (`grass_rust`, twelve blades splayed all round, 0.95 m); knee, the
  dock (`dock`, six arching leaves, 1.2 m), seed-headed grass (`grass_seed`,
  1.5 m), the thistle or teasel (`thistle`, 1.6 m) and flower spikes
  (`flowers_spike`, 1.3 m); waist, tall wispy grass (`grass_tall`, six
  arching cards of blades, 2 m) and bracken (`fern_large`, six fronds 2 m
  long and 1.1 m wide).
- **Each fan's variants their own** (`props::varied`, `cards::FAN_VARIETY`):
  every meadow fan, item 11's four with them, draws its length and width
  within 1/1.2 to 1.2 of its recipe's, its rise within 0.14 radians, its
  droop within 1/1.35 to 1.35, its lean (`Fan::lean`, the whole plant
  sheared along one bearing by a share of its height, feet unmoved) from
  0.3 to 1 of the recipe's, and one card in four fewer or not, so the three
  variants of a kind differ in proportion, lean and blade count. A fan of no
  lean draws no bearing, so the desert's brush is drawn as before.
- **Three bushes** (`Build::Bush`, the shrub's dome of cards in a shape of
  its own, on the leaf mass): round (`bush_round`, 1.8 to 3 m, about as
  wide), spreading (`bush_spread`, 1.2 to 2 m, 2.6 times as wide) and
  upright (`bush_upright`, 3 to 4.4 m, half as wide), each 56, 24 and 8
  cards with its stems within a shrub's 160, 48 and 16 triangles; their
  reach is their own (`scatter::recipe_reach`), so only the grassland's
  shrub layer widens its masks.
- **Sway by kind**: a fan's sway weight at a card's tip is `Fan::sway`
  (from 0 at its foot along its length): 0.4 a rosette's, 0.8 a short
  tuft's, 1 to 1.4 the knee-high kinds', 2 to 2.6 the tall grass's, the
  seed heads' and the bracken's, so a tall plant's tip travels further in
  the same wind and the same gusts (section 4) than a low one's. The mesh's
  weight may now pass 1, to at most `mesh::SWAY_MOST` (4); the shader
  multiplies it as before, so no shader change.
- **The meadow by zone** (`scatter::Meadow`, `GRASSLAND_KINDS`): a fourth
  slow field, the sort field (45 m), joins the cover, wet and herb fields.
  The wet field (now 150 m, so a dry patch covers a slope) puts a cluster's
  centre in one of four zones, parched, dry, green and wet; past the herb
  level in one of three herb zones. Each kind has a weight in each zone
  (orange-brown and tan clumps, seed heads and thistles on the parched and
  dry; short and lush tufts, tall and seed-headed grass, rosettes on the
  green; tall grass, docks, ferns and bracken in the wet; flowers drifting
  through the herb zones), and the sort field's value, run two and a half
  times through the zone's weights and ragged by a draw, picks the
  cluster's kind, so each kind lies in patches of its own a few tens of
  metres across within its zone. A mixed member (one in four) is the zone's
  grass at its own place, one of two. **Bushes gather at the patches'
  edges**: a shrub cluster's chance is 0.6 of the class's plus 2.4 times its
  nearness to the dry level (within 0.3 of it), and its kind is the sort
  field's pick among the leafy shrub and the three bushes, so they stand in
  loose groups where green meets dry.
- **Size**: a meadow copy's scale is drawn over its kind's range (from
  0.5 to 0.6 up to 1.15 to 1.6; the draw raised to 1.4, so more small than
  large) times its cluster's vigour (0.8 to 1.25, from a hash of its cell),
  so clumps of tall plants stand among short ones. The grass layer's masks
  are widened by its kinds' widest reach at their largest scale (bracken's).
- **Colour** (`Scatter::tone`): the patch's colour as before, stronger
  (green kinds deeper in the green and yellower in the dry, the dry clumps
  fuller in the dry), the bushes browning a little toward the dry; then each
  copy its own value (a 30% range) and warmth (up to 10% toward red or
  blue) from a hash of its place (`TONE_SPREAD`), a bush's wider (34% and
  16%), a flower's slight.
- **The city keeps its shrubs.** The bushes are the shrub layer's, and a
  city's hedge and its treeless planters take that layer's props
  (`mercs-client` `dressing.rs`, ADR 0180's edge), so a hedge would have
  drawn three bushes in four, an upright one up to about 6 m at the hedge's
  scale. The client leaves the `bush_` recipes out of the city's choices,
  so bet's hedges and planters are drawn as before (their shrub counts
  stand) and the bushes stand in the meadow alone.
- No lever of its own: generator version 5's meadow is not kept beside it
  (the build before `ea49fb8b` is the control).

### 11. The ribcage whole at every distance, and half its size (round twenty-four)

The owner, flying checklist 22: "The bones have an LOD pop-in issue where
several of the ribs don't appear at all until the player gets close to the
prop. Also, it's very large, maybe reduce it to half the size."

**The cause** was the generator, as built (section 6): `pieces::bones`
kept two pairs of ribs at level 2 (the second and the second-last) and
marked every other rib gone there, so over level 1's morph each of them
collapsed onto its foot on the spine. A set piece takes the rock layer's
levels (40 m and 120 m, times the copy's own scale of 0.8 to 1.2 and
jittered a tenth either way), so from about 85 m to 120 m eight of a
cage's ribs shrank into the spine, and past 120 m (out to the rock layer's
450 m) the cage was a spine, a skull and four ribs. The review's views of
sig2scn1's nearest ribcage (`dressing::review::set_piece_views`, 25, 60,
100 and 200 m from it) show it: whole at 25 and 60 m, thinning at 100 m,
two ribs a side at 200 m (*Evidence*).

**Generator version 7**, the desert's alone:

- **Every rib at every level.** No rib is marked gone; a rib is nine rings
  (five before), so level 1 keeps five and level 2 three, and its last
  level still bends up and over the spine rather than standing straight.
  Its four sides are kept at every level. The ribcage is 712 to 984, 336
  to 480 and 190 to 270 triangles (456 to 600, 208 to 288 and 54 to 78
  before), so the set pieces' budget is 1,280, 480 and 280 (`Kind::Piece`;
  1,280, 320 and 80 before; every other piece still keeps within the
  rock's).
- **Half the size**: the spine 1.8 to 2.8 m (3.6 to 5.6 m), the ribs
  curving 0.6 to 0.85 m (1.2 to 1.7 m), the ribs' and the spine's
  thickness with them. Its footprint in the scatter is the set pieces'
  6 m reach as before, so it stands where it stood.

## Levers

- The existing ones thin it: the Options' *World dressing* (off, 25%, 50%,
  full) and `MERCS_DRESSING=<density>` keep a share of every layer's
  placements, the ground cover's with them; `MERCS_DRESSING_GRASS_GRASSLAND`
  (8 since section 8, 4 before) the grass layer's passes;
  `MERCS_DRESSING_SCALE` the low plants' size; `MERCS_DRESSING_BUDGET` the
  triangles a view.
- `MERCS_DRESSING_GRASS_BUDGET=<copies>` (at most 4,000,000, on every
  biome's map; unset, 1,600,000 on the grassland's since section 8 and the
  scatter's 400,000 elsewhere): the grass layer's copies a map, with
  `MERCS_DRESSING_GRASS_GRASSLAND` the lever for the meadow's density (see
  *Evidence*, the budget). The meadow as it was before section 8:
  `MERCS_DRESSING_GRASS_GRASSLAND=4 MERCS_DRESSING_GRASS_BUDGET=400000`
  (the launcher's `-GrasslandMultiplier 4 -GrassBudget 400000`).
- `MERCS_DRESSING_GUSTS=off`: the steady sway.
- `MERCS_DRESSING_TUMBLEWEEDS=off` leaves the tumbleweeds out; `=<n>` rolls
  `n` (64 at most).
- The set pieces thin with the rest (the density); their shares and counts
  are the tables in `scatter.rs`.

## Evidence

**Checked** (at `d1e3d9f9`): `cargo test -p mercs-dressing` in release and
debug (every prop of every biome within its budget, levels coarsening, well
formed, standing within its kind's reach; the nested levels' morphs landing
on the next level, under 0.2% residual for the fern, the weed and the
flowers, the dry clump's tapered blades within the tufts' bound; the atlas's
eight painted cells holding shapes and holes and the eight others clear);
the client's dressing tests (`a_gust_travels_downwind_and_averages_about_one`:
the swing a second later 7 m downwind is the swing here, within 0.5 to 2.2,
mean 0.95 to 1.1 over a 350 m square, a place across the wind differs); the
archive placement digests alone (`archive-one.sh`): the grassland scenes'
re-pinned, **sig2scn1's three and the desert cities' unchanged**, the
control that no other biome's scatter moved.

**Checked, the set pieces** (at `8b7d3a92`): `cargo test -p mercs-dressing`
in release and debug: every piece within its budget and its kind's reach
(the widest an outcrop's 4.44 m), standing on the ground, coarsening, its
levels' vertices each a finer level's and its morphs landing (the nested
residual under 2e-3 for every piece; the brush's cards untapered for it, a
tapered twig card left 0.55 of its pixels off); the library's, kept's and
nested's fingerprints re-pinned for the four biomes with pieces and
**the grassland's unchanged** (`c2136a3436fb4fcc`, `f86265d57bd1992d`), the
control; `the_set_pieces_take_a_few_clusters_and_move_nothing_else`: in the
rock biome over 4 km², 12,172 of 12,591 placements stand where they stood
with no pieces and every other is an outcrop or its scree, 50 outcrops of
about 389 rock clusters (0.129 against the table's 0.15), at least three
stones in the fan off 80% of the scarps or more. The client's dressing tests
(78, the tumbleweeds' three: the lever, a roll downwind by as much as the
gust says and as far round as it rolled over its radius, the same time
again moving nothing, and the roll's rotation). The archive placement
digests alone, re-pinned for **sig2scn1** (the desert's: 311,883 copies to
307,946 at relief 20) and **mcc4 and mcc7** (58,842 to 58,627 and 56,488 to
56,283, their street, roof and tier counts unchanged), **bet1 to bet5
unchanged**, the control. Generator version 3: every biome's library is
built afresh once into the cache (the first map of each biome after the
update).

**The before row**: self-test stills of `<lane-scratch>\vegetation\stills\before\`
(the flight's Enhanced environment, the launcher's dry run of build
`9fe248a5`), the cockpit and the chase view at the start and the chase
view 107 m on (`MERCS_SELFTEST_FREE`), on bet1, out1 and rev1; sheet
`<lane-scratch>\vegetation\look\before.png`. bet1 drew 388,039 grass
tufts (the grass layer at its budget), a mean of 8,442 dressing triangles a
view.

**The after row** (`<lane-scratch>\vegetation\stills\a2\`, the
release build of `8b7d3a92`'s code; sheet `look\a2.png`, before row
first): from the same places the grassland reads **about as sparse as
before**. The free chase view on bet1 shows green tufts only (a wet patch);
on out1 a few flowers and weeds show among them. The cause is the budget,
not the plants (below).

**The plants drawn close** (`dressing::review::set_piece_views` with
`MERCS_REVIEW_PIECES`, bet1, sheet `look\c1-cover-bet1.png`): the dry clump
(tan, seed heads), the fern (fronds arching from the stalk), the weed
(broad leaves low on the ground) and the flowers (yellow heads on stems)
each read as itself, with its shadow. bet1's grass layer is 206,544 green
tufts, 122,407 dry clumps, 22,605 flowers, 20,729 ferns and 15,335 weeds
(`SET_PIECE_CENSUS`): the meadow lays out 47% of it in the new kinds.

**The budget** (the finding of the evidence pass): bet1, out1 and rev1 all
reach the grass layer's per-map budget of 400,000 copies at its four passes
(387,620, 381,825 and 393,152 placed), and the budget thins evenly, so the
meadow can lay the kinds out in patches and colour them, but it cannot add
cover: bet1's 1,900 ha keep about 200 copies a hectare, as before.
`MERCS_DRESSING_GRASS_BUDGET` (`486a0554`) lifts it. With 800,000 bet1
places 775,123 grass copies, with 1,600,000 and 8 passes ("dense")
1,550,584; the free chase view's clumps are about twice and four times as
many (sheet `look\density-bet1-out1.png`). The default is unchanged: the
density is the owner's to choose (a look, not a derivation), asked in the
lane's questions with the costs below.

**The set pieces drawn** (sheets `look\p1-set-pieces.png`,
`look\p2-desert.png`): the fallen log (branch stubs, torn root end) and the
burnt stump on lut4 read as themselves; the ice shard on iva1 stands as a
pale blue blade; the outcrop on big1 reads as a low bedded boulder about
3 m across with its scree fanned off one side (smaller than "outcrop" may
suggest); on sig2 (the desert's day map; gra2 is night and too dark to
judge) the ribcage reads as a spine with its ribs and skull (seen side on,
the ribs' curve over the spine is edge on, so they stand like a comb) and
the brush as dry twiggy shrubs. **The tumbleweed did not read**: six cards
through the centre showed one twig on a stalk, a sprig, not a ball. Its one
tuning pass (`f4ca0857`, generator version 4): twelve cards, each a twig radiating from
the centre along its own way over the sphere, now a round, open ball of
twigs (`look\tumbleweed-before-after.png`). The desert's library
fingerprints moved (`library.rs`, `kept.rs`, `nested.rs`, release and
debug), every other biome's stood, the control; the client's placement
digests stood (no placed copy changed; the two archive placement tests
alone, 2/2); the client's dressing tests (78), clippy, fmt.

**The GPU's cost.** On the RTX 3090 (`time.sh`, bet1's self-test, the
cockpit at 3840x2160 for 15 s, A B B A, before's build against after's):
the props pass 0.101 ms both, the frame's rows 8.53 against 8.80 ms, the
difference in the time between submissions (4.97 against 5.36 ms, runs
spread 4.7 to 5.7), not a pass. On the GTX 960 (the R2, `census960.ps1`,
1920x1080, two repeats a variant, the order reversed on the second; GPU
busy is a frame's span less the time between submissions):

| bet1 | before | after (400,000) | dense (1,600,000, 8 passes) |
| --- | ---: | ---: | ---: |
| the flight replayed (`city-flight`), GPU busy | 12.70 ms | 12.71 | 12.76 |
| its props row | 0.386 ms | 0.403 | 0.436 |
| the self-test (`city`), GPU busy | 11.86 ms | 11.88 | 11.93 |
| the map's placing (made before the first frame) | 2.47 s | 2.73 | 6.25 |

The grassland's library, built afresh once after the update, took 14 s on
the R2 (2048 atlas); this PC's placing went from 2.0 s to 3.4 s dense. A
copy is about 100 bytes, so dense holds about 115 MB more (estimated from
the copy's fields, not measured). The foliage maps' device memory is
computed, not measured: about 17 MB before and 67 MB after.

**The gusts' CPU cost** (the lit split's `props: gusts`, the gust loop
alone on a grassland map): on this PC (bet1's self-test profile, gusts off
against on, A B B A) 0.004 ms a frame in the view and 0.011 ms in the
shadow map's casters; on the R2's i7-6700T in the flight 0.005 and 0.004 ms
(dense 0.012 and 0.009). Far under the tenths of a millisecond that would
move it into the shader, so it stays on the CPU.

**The motion** (`MERCS_REVIEW_FRAMES`: one view through tenths of a second
of the presentation's time, the simulation still; GIFs in
`<lane-scratch>\vegetation\motion\`): a fern 6 m off and a dry patch
30 m off from 10 m up, two seconds each with the gusts on and off, and the
dry patch at the dense levers through 6.4 s (`dense-dry-gusts-on.gif`,
`-off.gif`). The pixels that move more than 24 levels between frames, a
measure of the sway: with the gusts off steady (80 to 172 a frame); with
them on 34 to 77 a frame for the first three seconds (between gusts) and
200 to 276 for the last two (a crest passing), the gust crossing the patch.
The before's sway is the gusts-off one (the same shader sway, before's
plants); a self-test cockpit sequence would have been the Mech walking, so
none was made.

### Round twenty-two's two answers (sections 8 and 9)

**The dense default, its cost on the GTX 960** (the R2, `census960.ps1`
at 1920x1080, bet1, two repeats a variant in reversed order, the release
build of `39d65739`'s code, whose grassland is this one's; "old" the meadow as it was,
`MERCS_DRESSING_GRASS_GRASSLAND=4 MERCS_DRESSING_GRASS_BUDGET=400000`,
"dense" the new default with no lever; results
`<lane-scratch>\vegetation\r2\20261113-194146-m4\`, table
`r2\m4-stats.txt`):

| bet1 | old (400,000) | dense (the default) |
| --- | ---: | ---: |
| grass copies placed | 387,620 | 1,550,584 |
| the map's placing (before the first frame) | 2.71 s | 6.13 s |
| the flight replayed (`city-flight`), GPU busy | 12.72 ms | 12.77 ms |
| its props row | 0.403 ms | 0.437 ms |
| its props' CPU selection (the lit split) | 0.365 ms | 0.399 ms |
| the self-test (`city`), GPU busy | 11.87 ms | 11.93 ms |
| the process's committed memory once the dressing is made | 726 MB | 948 MB |
| its working set then | 572 MB | 681 MB |

So the dense meadow holds **221 MB more committed and 108 MB more
working set**, measured (the first estimate was about 115 MB from the
copy's fields): the working set matches the estimate, and the commit's
further 113 MB is memory the placing reserved and holds but does not touch.
During the making itself the process grew by 474 MB (old) against 696 MB
(dense) of commit. The GPU's frame moves 0.05 to 0.06 ms; the cost is the
placing's 3.4 s more before the first frame (with `MERCS_DRESSING_WAIT`;
a game played starts bare and lets the dressing arrive). The warm-up run
built the grassland's version 5 library on the R2 in 14.1 s, once.

**The dense default, checked**: the archive placement digests alone
(`the_placements_are_the_launch_bases`, `the_city_props_are_where_they_were_shipped`)
with the five grassland cities and bet1's rows re-pinned at 1,611,920 and
1,611,929 copies (bet1, bet2 and bet3 at the 1,600,000 grass budget, bet4
at 1,436,341 and bet5 at 1,022,669 copies with their cities' props) and
**sig2scn1's five rows, mcc4's and mcc7's under both plantings
unchanged**, the control; the launcher's dry run (eight passes and no
budget lever by default; four and 400000 with `-GrasslandMultiplier 4
-GrassBudget 400000`). The free chase view at 1,600,000 is the density
sheet's bottom row (`look\density-bet1-out1.png`), drawn with the same
levers the default now sets.

**The bolder set pieces, seen** (`dressing::review::set_piece_views`, the
third agent's places: the nearest outcrop on big1 from 30 m back and 8 m
up, the nearest ice piece on iva1 from 18 m back and 5 m up; sheet
`<lane-scratch>\vegetation\look\p5-pieces.png`, before row first):
the boulder about 4 m across is now an outcrop of three stepped beds (the
library's three outcrops are 8 to 12 m long), its scarp's ledges reading
from 30 m and plainly from 16 m;
the lone pale blade is a cluster of four blades leaning together, the
tallest about twice the old shard's height. The first try (beds cut by the
rock's random planes) read as thin leaning slabs; with the cuts dropped
and the beds squarer (`boxy` 3) the ledges read. big1 places 73 outcrops
(1,149 scree stones), iva1 313 clusters and 285 lone shards. The
desert by day (sig2scn1, not gra2's night: `look\p4-desert-control.png`):
its ribcage, brush and tumbleweed as before, the same 404 ribcages and
7,788 brush at the same nearest places, the control.

**The bolder set pieces, checked**: `cargo test -p mercs-dressing` in
release and debug (the new `a_boxy_shape_fills_its_corners`,
`an_outcrop_is_long_dips_and_steps_up_its_scarp`,
`a_cluster_of_shards_leans_together`; the coarsening test takes both; the
nested library's morphs landing, the dropped shards' collapse drawing
nothing), the rock's and the ice's fingerprints re-pinned and **the
desert's, the grassland's and the burnt forest's unchanged** (and kept.rs's
two), the control; the client's dressing tests; the archive placement
digests (no pinned scene is the rock's or the ice's; every row as the
dense default pinned it).

### Round twenty-two's variety (section 10)

**Seen from the density sheet's places** (the self-test with the flight's
Enhanced levers at eight passes, the catapult, this PC's 3090; before: the
density sheet's 1,600,000 row, `stills\b1600`, the dense default's
grassland; after: the release build of `ea49fb8b`, `stills\v3`). Sheets in
`<lane-scratch>\vegetation\look\`, before on the left:

- `v3-variety-chase.png`, the free chase view on bet1, out1 and rev1. On
  bet1, where one green tuft stood repeated, the field along the river is
  orange-brown and tan clumps in patches of their own with tall grass, pink
  flower spikes and seed heads among them and bushes behind; on rev1 rust
  and tan clumps lie in patches across the green. out1's view changes
  little: its ground near the eye is its herb zone's ferns and flowers, as
  before.
- `v3-variety-start.png`, the cockpit and the chase view from each start.
  Little changes there: the masks keep a formation's ground clear, so the
  cockpit looks across bare ground to the middle distance. The cover round
  the eye is the next step (section 8's answer), not this one.
- `k1-kinds.png` and `k1-kinds-crops.png`, every kind close up on bet1
  (`dressing::review::set_piece_views` with `MERCS_REVIEW_PIECES`, each
  kind's nearest copy from its own distance and height; built at the
  committed code). On bet1 under the review's levers the meadow lays
  grass_lush 269,670, grass_dry 244,325, grass_tall 194,438, grass_seed
  163,187, grass_short 153,364, grass_rust 125,004, thistle 60,287, dock
  47,645, weed 47,110, fern_large 42,184, flowers_spike 37,037, rosette
  32,124, flowers 21,893 and fern 21,145; and 3,176 leafy shrubs, 4,031
  round, 3,403 spreading and 3,030 upright bushes.

**The meadow's census** (`the_meadow_lays_every_kind_in_patches_and_bushes_at_the_edges`,
a square kilometre of open grassland at eight passes): every one of the
meadow's kinds laid; the dry clumps 19.5% of the grass; a 10 m square's
commonest kind 58% of its copies against 19% over the whole, so each kind
lies in patches of its own; the shrubs and bushes 0.22 from the dry level
against the grass's 0.33, at the patches' edges; the grass's scales 0.40
to 2.00. On the maps' flights the grass layer holds its budget (bet1
1,550,584 copies before, 1,545,473 after; out1 1,525,766 and 1,514,672;
rev1 946,768 and 943,985) and the shrub layer gains the bushes (bet1 7,674
to 10,163; out1 9,902 to 12,618; rev1 4,796 to 6,379).

**The cost on the GTX 960** (the R2, `census960.ps1` at 1920x1080, bet1,
two repeats a variant in A B B A order; before: `exe-v0`, `be38479c`'s
dressing, the dense default; after: the release build of `ea49fb8b`; results
`<lane-scratch>\vegetation\r2\20261113-225901-m6\`, table
`r2\m6-stats.txt`):

| bet1 | before (`be38479c`) | the variety (`ea49fb8b`) |
| --- | ---: | ---: |
| grass copies placed | 1,550,584 | 1,545,473 |
| shrub copies placed | 7,674 | 10,163 |
| the map's placing (before the first frame) | 6.05 s | 6.38 s |
| the flight replayed (`city-flight`), GPU busy | 12.84 ms | 12.85 ms |
| its props row | 0.435 ms | 0.418 ms |
| its shadow map row | 0.654 ms | 0.675 ms |
| its props' CPU selection (the lit split) | 0.428 ms | 0.411 ms |
| a view's props and triangles (the flight's mean) | 349, 11,656 | 331, 11,494 |
| the self-test (`city`), GPU busy | 12.02 ms | 12.02 ms |
| the process's committed memory once the dressing is made | 950 MB | 947 MB |
| its working set then | 681 MB | 682 MB |

So the variety costs **nothing measurable of the GTX 960's frame** (12.84
to 12.85 ms on the flight, 12.02 both in the self-test): its props row
falls 0.02 ms (fewer, larger copies a view) and the shadow map rises
0.02 ms (the taller plants and bushes cast). The map places in 0.33 s
more (6.38 s), and **memory does not move** (947 against 950 MB committed,
682 against 681 MB working set; the dressing's own log line, "dressing:
bet1scn1: memory committed ..."). The warm-up built the grassland's
version 6 library on the R2 in 15.2 s, once (version 5's 14.1 s).

**Checked**: `cargo test -p mercs-dressing` in release and debug (the new
census above); the grassland's fingerprints re-pinned (the library
`f7c5b918d151fdee`, nested `d58de58d1bbd8f40`, the meadow's 5,818
placements `fcd027e49ee0b360`) and **the desert's, the ice's, the rock's
and the burnt forest's library and nested fingerprints and kept.rs's two
unchanged**, the control; the client's dressing tests (79); the archive
placement digests alone, bet1's three rows and the five grassland cities
re-pinned (their street, roof and tier counts and their hedges' shrubs
unchanged) and **sig2's five rows and mcc4's and mcc7's under both
plantings unchanged**, the control; clippy over the workspace; fmt.

### Round twenty-four: the ribcage (section 11)

**Seen from one camera at four distances**
(`<lane-scratch>\vegetation-2\look\bones-before-after.png`, the
before row first; `dressing::review::set_piece_views` on sig2scn1, its
nearest ribcage of 404 on the map, from 25, 60, 100 and 200 m off its
side and 6 to 25 m up, each crop of the 1920 by 1080 view scaled up to one
cell without smoothing): before, the cage whole at 25 and 60 m, its middle
ribs sinking into the spine at 100 m and two ribs a side left at 200 m;
after, half the size and every rib there at all four, at 200 m a few
pixels' cage (it is 1.8 to 2.8 m long and the ribs 9 to 13 cm thick, a
pixel or less at that range: it is all drawn, and no more legible than a
thing that size is). The views: `views\before\sig2scn1` and
`views\after-b1\sig2scn1` in the lane's scratch.

**Checked**: `cargo test -p mercs-dressing` in release and debug: only
the desert's fingerprints moved (the library `525c061ecf8d0d80`, nested
`3c09b5be3d65ca44`, kept.rs's `cc615f60600080c0` and `4224283eada26af9`),
**the ice's, the grassland's, the rock's and the burnt forest's
unchanged**, the control; every level within its budget (the ribcages'
712 to 984, 336 to 480 and 190 to 270 triangles). The archive placement
digests alone: sig2's five rows and mcc4's and mcc7's under both
plantings re-pinned over **the same counts** (no copy moved; a cell's
digest holds the tallest prop's top, and the ribcage is lower), **bet1's
three rows and the five grassland cities unchanged**, the control.
