# ADR 0180: The desert city detailed (mcc4 and mcc7)

- Status: **Built and measured on the GTX 960**, 2026-11-08; unflown, and
  **not yet a default the owner has taken**: flying mcc4's streets keeps
  73 fps on the 960, but the staged heavy fight in a street falls to 28
  fps (36 without the street props), under his 30; a density is proposed
  (Evidence) for his word. Enhanced only: Classic draws no dressing, so
  none of the remade city. No `RULE`: the tiers' layout version
  (`TIER_VERSION` 4) carries the tiers, as layout 3 did
  ([ADR 0173](0173-bet3-and-bet5-detailed-and-the-city-packages-shipped.md)).
  **Flown** by the owner (round twelve's build, de0fd6f5) and **amended**
  2026-11-09 (round thirteen, below): the desert city planted for its
  climate (half the planters treed, the rest sown with succulents since
  lane desert-plant2, below; the trees' leaves mostly brown and orange;
  the desert's dry snag as the edge's trees); built and measured, unflown.
  Drawn only, Enhanced only; no `RULE`, no new layout version.
- Step 2 of [CITY_DETAILING_CENSUS.md](../CITY_DETAILING_CENSUS.md)'s
  order and its decision 3, which the owner answered on 2026-11-08
  (round eleven's question 2): **the street trees in planters and the
  city's edge from the desert biome's shrubs**, round the base's block
  too, **measured on the GTX 960 before it becomes a default**.

## Context

mcc4scn1 (Proserpina, day, sand) and mcc7scn1 (four of mcc4's areas) are
one city: bet1's block grid at 1.4 times the slab (2.47 by 2.13 km), the
same nine tower models, 126 towers, and a base in a hole of two blocks by
two (the base's buildings from about x 188 to 639 m, z -915 to -465 m).
The census counted what the placers stand there unchanged: mcc4 14,724
street props, 7,332 at the edge, 352 tiers and 6,787 roof props; mcc7
14,211, 7,324, 342 and 6,673; bet1 9,398, 3,852, 333 and 5,735. The owner
flew mcc4 on 2026-11-08 (`<flight-runs>\fleet-e-mcc4scn1-20261108-175413\`):
"no street props for mcc4scn1", 24,628 desert props.

The desert biome's library (`mercs_dressing::props`, `DESERT`) holds a dry
snag, a scrub shrub (0.6 to 1.2 m), dry grass and two rocks: no
broadleaf. The city's edge takes its hedge from the biome's shrubs and
its trees from the biome's broadleaves (`dressing::build`), so on the
desert the edge is the scrub hedge alone. The street trees are the city's
own (`mercs_dressing::props::CITY_TREES`), built with the grassland's
maps; off the grassland they bring their own maps (`dressing::build`,
material numbers 4 to 7), so they stand on the sand in their planters as
on bet1.

**What the census found at layout 4 as first built** (`city_census`'s
`TIERS` lines, which now count the tiers off every slab face): the
tiers' region is the whole map's tall scenery and 30 m round it
(`roof_tiers::region`), and on mcc4 that holds more than the city: the
base in its hole and a 62 m structure west of the city (`MCC4ARE2`),
inside the slab's box but off its faces. mcc4 took 339 tiers, **11 of
them off the slab's faces** (6 on the base's buildings, `MCC4ARE1#5`,
`#95`, `#38` and `#35`, roofs at 20.4 and 29.8 m; 5 on the west
structure, 61.8 m); mcc7 366, 12 off. bet1 to bet5 had none off. The
client's roof props on the tiered scenes come from the same layout
(`urban::roof_placements`), so they stood on the base's roofs too.

## Decision

1. **mcc4scn1 and mcc7scn1 listed** in the client's `urban::SCENES` (the
   street props, the lots, the city's edge and the roof props) and in
   `roof_tiers::SCENES` (the solid tiers), as bet1 to bet5 are. The
   client's test `every_street_city_takes_tiers_and_the_other_way_round`
   keeps the two lists one.
2. **`TIER_VERSION` 4** (`mercs_terrain::roofs`): the scenes whose roofs
   take tiers are the layout's (`roof_tiers::scenes(4)`, the seven), so an
   Enhanced flight of mcc4 or mcc7 recorded before (with no layout, or 2
   or 3) replays bare, as it was flown. Layout 4's draws and size are 2's
   (`draws_of(4)` 2, `tier_scale(4)` 2).
3. **From layout 4, the tiers and the roof props keep to the city's
   blocks** (the orchestrator's decision on the census's finding, round
   twelve): a roof mostly off the city's slab is bare, so it takes no tier
   and the dressing no clutter. `mercs_terrain::roofs::off_the_blocks`: a
   found roof with fewer than half its cells (every tenth, in order) over
   a face of the slab (`STREET00`, `STREET01`, `SIDEWAL0`, which lies under
   every block's buildings as well as the streets); `blocks_only(version)`
   is true from 4. The simulation finds the slab by the images' archived
   `CEL` names (`MissionWorld::image_names`, filled at assembly from the
   archive's image group, as the tower crowns name theirs;
   `roof_tiers::slab`), the client by their pixels' keys among the
   committed recipes; the census holds the two equal (207 faces on bet,
   295 on mcc). `roof_tiers::layout` adds the roofs off the blocks to its
   `bare`, which the client's clutter already skips. The client's roof
   props when no tiers are raised (`urban::roof_placements` with no
   layout: the tiers' rule off) keep to the same roofs.
4. **The desert edge as the biome gives it**: the hedge from the desert
   library's scrub shrubs, no edge trees (the desert has no broadleaf), and
   the hedge runs round every outline of the slab, the base's hole's
   among them. The street trees in their planters are the city's own trees
   with their own maps (decision 3's answer: "the city trees in planters").
   Nothing in the placers changed for the desert.

## Consequences

- An Enhanced flight of mcc4 or mcc7 made before this replays bare, as it
  was flown (the owner's of 2026-11-08 among them); one made now records
  layout 4 and replays with its tiers (`mercs-session`'s
  `an_older_enhanced_recording_of_bet3_replays_with_no_tiers`). bet1 to
  bet5 raise the same tiers at layout 4 as at 3, and their roof props
  stand where they stood (the census; placing.rs's `CITY` digests
  unchanged).
- The base's roofs and the west structure's stay as the archive draws
  them, with no tier and no clutter; the base itself is not detailed. Its
  block is ringed by the scrub hedge, a few metres in from the hole's
  edge.
- A net game on mcc4 or mcc7 under Enhanced raises the tiers on server and
  client alike (the shared assembly; the slab by name needs only the
  archive, so the dedicated server finds it as the client does).
- `MissionWorld` gains a public field (`image_names`); every struct
  literal of it in the tree goes through `Default`.

## Evidence

- **The census** (`city_census`, archive, at `ede916d7`; its `TIERS`
  lines now print layouts 3 and 4 with the roof props as the client
  places them, and assert): at layout 4 **no tier and no roof prop off
  the slab's faces on any tier scene**. mcc4 328 tiers (339 before the
  rule: the 11 off are gone, no other), 56 of its 182 roofs bare (the
  33 its support leaves bare among them), 6,016 roof props; mcc7 354
  (366), 56 bare, 6,091. bet1 to bet5 at layout 4 as at 3: tiers 331, 312,
  305, 308 and 317, roof props 5,503, 5,271, 5,173, 5,352 and 5,207, none
  of their roofs off the blocks. The slab by name and by pixels agree
  (207 faces on bet, 295 on mcc). The plan's roofs mostly off the faces on
  mcc4 (`<lane-scratch>\desert-city\offroofs.py`): 41 in the base's
  hole and 10 on the west structure, none on a city block.
- **Solid**: `mercs-app`'s `the_city_roofs_tiers_are_solid` over the
  seven: mcc4 328 tiers made solid and mcc7 354, every one on the building
  under it; 56 roofs off the blocks on each, every one bare.
- **The replay gate**: an Enhanced recording of mcc4 with no layout
  replays at layout 1, bare; at 3, bare; at 4, tiers; mcc7 at 3, bare;
  bet3 at 4, tiers.
- **The client's props** (`placing.rs`'s `CITY`, a flight's levers): mcc4
  55,755 copies (24,556 street props with the edge and the planted trees,
  6,016 roof props, 328 tiers), mcc7 53,366 (24,118, 6,091, 354); bet1 to
  bet5's digests unchanged. The desert library is sparse: the rest of
  mcc4's copies are 19,952 grass, 2,816 shrubs, 1,741 rocks and 119
  snags, against bet1's 433,098 in all.
- **Clear of the buildings and the roads**
  (`the_city_props_stand_clear_of_buildings_and_roads`, bet1 the control):
  on bet1, mcc4 and mcc7 no street prop or edge placement under a drawn
  surface 3 m over its ground, none on a road's side of its kerb or in a
  junction but its signs, lamps and bollards, no edge on the slab; the
  vehicles on the roads 1,092, 1,583 and 1,549, the edge placements 3,852,
  7,332 and 7,324.
- **On the ground** (`actual_raised_ground_support_matches_drawn_geometry`
  on mcc4 and mcc7): every prop within 0.004 units of the drawn ground or
  its roof; 3,241 planters on mcc4, a tree in every one.
- **Single player**: `lane-sp-check` at `066adc90`: 11 of 11 replays
  matched, the soak's fingerprint `0x59a0704d2ca632d2` unchanged.
- **The GTX 960** (`docs/perf/GTX960_FRAME_CENSUS.md`, *The desert city on
  the 960*; on, street props off, all off, each twice in reversed order):
  the owner's mcc4 flight in the streets (60-71 s) 10.31 / 10.32 / 13.76
  ms GPU busy, 97 / 73 fps median and 81 / 62 at p95 (off / on); the
  props' pass 2.06 ms and the shadow map 0.68 of the 3.42 added. The
  staged heavy fight in mcc4's street 27.54 / 27.78 / 36.26 ms, **36 / 28
  fps** (p95 33 / 26); in mcc7's 34.30 / 34.52 / 41.54, 29 / 24 fps. The
  desert's own dressing costs nothing measurable. Peak commit 3.6 GB in
  mcc7's fight. **Proposed** for the fight (not built): on the two desert
  maps a tree in every other planter and the lots' trees at half, behind a
  lever measured on the 960 first; mcc7's fight is under 30 fps with no
  dressing at all.
- **The stills** (this PC's 3090, the release client at `066adc90`, the
  owner's mcc4 launch environment, daylight; `debris-before.png` is the
  cockpit, `debris-before-chase.png` the chase view), in
  `<lane-scratch>\desert-city\s1\`: the planted trees down the x = 101 m
  street (`mcc4-planters`, its control with the street props off
  `mcc4-planters-urbanoff`, the pairs in `look\`), a cross street
  (`mcc4-cross`), mcc7's street (`mcc7-planters`), the north edge from
  outside and from the slab (`mcc4-north-edge`, `mcc4-north-edge-near`,
  `mcc4-north-out` and its control), and the base's hole from the street
  and from inside (`mcc4-base-west`, `mcc4-base-inside`). The city's trees
  stand green in their square planters on the desert as on bet1, with
  their own maps. **The edge reads as a sparse line of dry twigs**: the
  desert's scrub, barely seen past about 40 m, round the slab and the
  base's hole alike; a question for the owner (the fleet's
  `notes\questions.md`, desert-city).

## Amended, round thirteen (2026-11-09): the desert city planted for its climate

The owner flew round twelve's desert city and answered: "I was thinking
that there are a lot of trees in the city on this map at the moment,
however. I think less green trees, more of the brown/orange leaf trees
(it's a very hot climate) and perhaps even some succulent type plants in
the planters as well? Up to you." On the edge (keep the scrub, add the
desert's dry snag as the edge's trees, or larger or denser scrub): "We'll
try your recommendation, add the snag."

**What the dressing's library holds.** The city's street trees
(`mercs_dressing::props::CITY_TREES`) are six (round, narrow, spreading,
columnar, young, umbrella), three variants each, all built on the
grassland's maps: their leaves are one green map (its opaque texels' mean
sRGB 75, 103, 46), coloured per copy by `urban::LEAVES`, a multiply over
the leaves alone (as grown, a yellow-green, a deep green, a blue-green, a
golden cultivar, the owner's copper). The desert's library (`DESERT`) is a
dry snag (`snag_dry`, 4 to 7 m, twig cards), a scrub shrub of twigs (0.6
to 1.2 m), dry grass and two rocks: no leafy tree. The other biomes' leafy
trees and shrubs (the grassland's broadleaf, conifer and leafy shrub; the
ice's, the rock's, the burnt forest's) are green or burnt, and none is
loaded on the desert. The street package (`city-props`, 22 kinds) holds a
`planter` of lumpy green shrub balls and nothing fleshy. **No library, and
nothing on the share's imports, holds a succulent.**

### Decision

1. **A planting per city** (`urban::Planting`, chosen by the biome): the
   desert's city (mcc4, mcc7) is planted **hot**, every other city
   **temperate**, which is bet1 to bet5 as flown and approved.
   `MERCS_DRESSING_PLANTING=temperate|hot` overrides the choice;
   `temperate` plants the desert city exactly as round twelve did (the
   control: the archive test holds its digests to round twelve's). The
   placements (`mercs_dressing::urban`) are unchanged: only how the client
   stands them.
2. **Fewer trees** (round twelve's proposal): hot gives a tree to half the
   planters, street and lot alike, by a draw of each planter's own
   (`Planting::treed`); mcc4 keeps 1,632 trees of its 3,241 planters, mcc7
   1,641 of 3,321. The planters all stay.
3. **A hot climate's leaf colours, by a tint of the city trees' own map**
   (`HOT_LEAVES`): the library has no other leafy species for the desert,
   and the map's tint is the path the city's colours already take. About
   four in five brown or orange: as grown 12%, a dusty grey-green 10%, the
   owner's copper 16%, a rust 18%, a burnt orange 18%, an amber 12%, a dry
   brown 14%. Every warm colour keeps its red well over its green: a first
   palette with an ochre gold read as olive in the crowns' shade.
4. **Succulents: none made.** The planters that take no tree are planted
   with the desert's scrub on the planter's soil (`PLANTER_SHRUB_SCALE`
   0.9 to 1.25 of the library's), standing in. The proposal for the
   succulents is the fleet's `notes\questions.md`, desert-plant: (A) a
   rosette recipe in `mercs_dressing` (agave, aloe, a barrel cactus; solid
   leaves, three levels, built into the cache beside the city's trees),
   recommended, or (B) a planter of modelled succulents in headless
   Blender in the street package. Either drops into these planters through
   the one list of props the scrub comes from.
5. **The edge's trees are the desert's dry snags** where the biome has no
   broadleaf and the planting is hot (`EDGE_SNAG_SCALE` 1.1 to 1.6, so 4.4
   to 11 m, as tall as the grassland's edge trees at their largest), on
   the edge's tree placements round the slab and round the base's hole,
   with the scrub hedge kept beneath: 741 snags on mcc4, 738 on mcc7.
6. **Classic draws none of it**: Classic draws no dressing at all
   (`dressing::prepare` returns none under Classic's look), so none of the
   city's planting.

### Consequences

- bet1 to bet5 stand exactly as before (their `CITY` digests unchanged);
  mcc4's and mcc7's are re-pinned, and the copies' count rises by the
  snags alone (mcc4 56,496, mcc7 54,104).
- **The scrub barely reads in a planter**, as it barely reads in the
  edge's hedge: from the street those planters look nearly empty until a
  succulent is made.
- Under `MERCS_LIGHT_SPACE=linear` (not the default) the shader holds a
  tint's factor to 1, so the oranges come out dull browns there, as the
  copper already did.

### Evidence (round thirteen)

- **The archive** (`the_city_props_are_where_they_were_shipped`, at
  `4fde9427`): bet1 to bet5's digests unchanged; mcc4 `cd46c674eea3c1bd`
  over 56,496 copies (a city tree in 1,632 of its 3,241 planters, 741 edge
  snags), mcc7 `f72e5d67419400ac` over 54,104 (1,641 of 3,321, 738);
  **planted temperate, mcc4 and mcc7 give round twelve's digests exactly**
  (`d53a2511988ff574`, `3efc8ac0845b4458`). The clearance test passed on
  bet1, mcc4 and mcc7 (the placements are unchanged). The support test:
  every one of mcc4's 3,241 and mcc7's 3,321 planters planted (a tree or
  the scrub on its soil), every prop within 0.004 units of its ground.
- **The GTX 960** (`docs/perf/GTX960_FRAME_CENSUS.md`, *The desert city
  planted hot on the 960*; off / temperate, round twelve's planting / hot,
  the new default; each twice in reversed order): mcc4's streets in the
  owner's flight 10.32 / 13.76 / **12.21 ms**, 97 / 73 / **82 fps**; the
  staged heavy fight in mcc4's street 27.75 / 36.27 / **33.50 ms**, 36.0 /
  27.6 / **29.9 fps** (p95 27.7): the street props' cost there a third
  less (8.5 to 5.8 ms), the fight at the owner's 30 fps line but not over
  it; in mcc7's street 34.48 / 41.53 / 40.80 ms, 29.0 / 24.1 / 24.5 fps.
  Timed as a flight is (lane mcc7-fight's way: the submissions' edges,
  Dynamic plumes), the fights are mcc4 21.08 / 27.77 / **26.61 ms** (47.4
  / 36.0 / **37.6 fps**) and mcc7 26.21 / 31.72 / **31.15** (38.2 / 31.5
  / **32.1**), over 30 at p95 too. The planting takes back 2.77 ms of the
  street props' 8.52 in mcc4's fight (1.16 of 6.69 timed as a flight)
  and 0.73 of 7.05 in mcc7's (0.57 of 5.51).
  The temperate runs repeat round twelve's `on` to 0.01 ms. The snags at
  the edge cost nothing measurable in the flight's approach (14.87 to
  14.83 ms, 1 to 58 s).
- **The stills** (this PC's 3090, the release client at `bf61e047`, the
  owner's mcc4 launch environment, daylight; round twelve's from the same
  stands on the right of each pair), in
  `<lane-scratch>\desert-plant\s\look\`: the planters down the
  x = 101 m street (`mcc4-planters-vs-r12-*`, and against the temperate
  lever in the same build, `mcc4-planters-vs-mcc4-planters-temperate-*`,
  which matches round twelve's), a cross street (`mcc4-cross-vs-r12-*`),
  mcc7's street, the north edge from the slab and from the sand, the
  base's hole from the street and from inside; 1:1 crops
  `crop-mcc4-planters-trees-1to1-hot-over-r12.png`,
  `crop-mcc4-cross-1to1-hot-over-r12.png` and
  `crop-mcc4-base-inside-1to1-hot-over-r12.png`. The first palette's
  olive against this one's: `<lane-scratch>\desert-plant\b2\look\crop-trees-cockpit-b2-b1-r12.png`.
  The scrub in a planter, close: `<lane-scratch>\desert-plant\a\look\crop-shrub-planter-x4.png`
  (at round thirteen's first scale, 0.75 to 1.0).

### Amended again, round thirteen (2026-11-09, lane desert-plant2): the succulents

The orchestrator chose the proposal's (A) (`notes\questions.md`,
desert-plant): a rosette recipe in code. Decision 4 above ("Succulents:
none made") is replaced:

4. **The planters the hot planting gives no tree are sown with
   succulents** (`urban::sow`, `Planting::succulents`), in place of the
   desert's scrub. `mercs_dressing::succulent` builds them as solid,
   closed triangles (no cards, so they hold up from a cockpit across a
   street): **a rosette** of thick, tapered, keeled leaves, each a folded
   strip (its upper face flat between the margins and shaded as a channel,
   its lower face folded over a keel, closed at its foot, drawn to a point)
   on a golden-angle spiral, the outer leaves low and the inner ones
   upright; and **a ribbed barrel** (a crest and a groove per rib over
   seven rings, a dimpled crown, its foot sunk 3 cm into the soil). Four
   recipes (`props::CITY_SUCCULENTS`), three variants each: a blue-grey
   agave of 14 to 18 broad, stiff leaves; a sage aloe of 18 to 24 narrower
   ones that bow and redden at their tips; a golden barrel of 16 to 22 ribs
   (yellow spines along the crests, a woolly crown); a taller, red-spined
   ferocactus of 14 to 18. Their own `Kind::Succulent`, held to 600, 200
   and 64 triangles: 476 to 578, 192 to 200 and 48 to 64 a rosette, 364 to 572, 98 to 154
   and 35 to 55 a barrel. Each coarser level a subset of the finer
   (a rosette keeps fewer leaves and every other ring, its last level a
   leaf's foot and tip alone; a barrel its crests over four rings, then
   every other crest over three), with morph targets onto the next in the
   nested forms (the instrument's residual at most 0.0004). On their own
   map (`maps::succulent`, 512 texels, four columns: the agave, the aloe,
   the two barrels; opaque) in the package's rock slot.
   **A package of their own**, `city-succulents-1`, beside the city trees'
   `city-trees-2` in the dressing cache, built there the first time the
   desert city is flown; the client reads it only when the planting asks
   for succulents, appends its props after every other package's (so no
   other prop's index moves) and its one map after every other material.
   Without it (a build that fails, say), the planters take the scrub as
   before. Each treeless planter (by its own draw) takes a rosette alone
   (two in five), a smaller rosette with a barrel and a smaller one (one
   in three), or three barrels and a small rosette (the rest), turned a
   quarter at a time and nudged, all within the planter's rim: about
   2.4 plants a planter: 3,955 in mcc4's 1,609 treeless planters, 4,064
   in mcc7's 1,680. They stand in the shrubs' layer, as the scrub did
   (drawn to 200 m, their levels at 30 and 80 m by their size), and barely
   sway. Enhanced only, as all the dressing is.

### Consequences (the succulents)

- bet1 to bet5 and the temperate lever unchanged (their digests, and
  round twelve's for mcc4 and mcc7 planted temperate, held by the archive
  test); mcc4's and mcc7's re-pinned.
- The scrub stays the hedge's at the city's edge.
- A new prop kind in the library (`Kind::Succulent`); the biomes'
  libraries and their pinned fingerprints unchanged (no biome scatters
  one).

### Evidence (the succulents)

- **The archive** (`the_city_props_are_where_they_were_shipped` at
  `f45feab8`, 2 of 2 with the clearance test): bet1 to bet5's digests
  unchanged, and mcc4 and mcc7 planted temperate still round twelve's;
  mcc4 `82e546b25acd7420` over 58,842 copies (street 27,643: 3,955
  succulents in place of 1,609 scrubs), mcc7 `f7cbe18c5f30220d` over
  56,488 (27,240: 4,064 in place of 1,680). The support test: every one of
  mcc4's 3,241 and mcc7's 3,321 planters planted (a tree, or succulents on
  its soil), every prop within 0.004 units of its ground. The library's
  test (`tests/succulents.rs`): every level within its budget and coarser
  than the last, every leaf a closed solid (each edge met once the other
  way), a barrel open only round its sunk foot, every face looking along
  its normals, a rosette 0.45 to 0.7 m round and nothing under the soil,
  the morph's residual at most 0.0004, the map's look, the cache's folder.
- **The GTX 960** (`docs/perf/GTX960_FRAME_CENSUS.md`, *The desert city
  planted hot on the 960*; run su1, `<lane-scratch>\desert-plant\succ\r2\`,
  `stats-su1.txt`; the scrub is `e490fd3e`'s client, the same crates as
  desert-plant's kept `bf61e047`; each twice in reversed order, timed at
  the submissions' edges, a flight's frame): mcc4's staged street fight
  26.63 ms with the scrub, **26.65** with the succulents (37.5 fps both,
  p95 28.81 both); mcc4's streets in the owner's flight 14.10 against
  **14.43 ms** (70.9 against 69.3 fps; p95 18.83 and 18.82), the world's
  opaque pass 0.17 ms of it and the shadows' 0.09. Under the half a
  millisecond the lane was held to: no lighter level made.
- **The stills** (this PC's 3090, the release client of `f45feab8`'s
  crates, the owner's mcc4 launch environment, daylight; desert-plant's
  scrub from the same stands on the right of each pair), in
  `<lane-scratch>\desert-plant\succ3\look\`: the planters down
  the x = 101 m street, the cross street, mcc7's street and the base's
  block (`*-vs-dp-Cockpit-pair-half.png`, `*-vs-dp-Chase-pair-half.png`);
  a planter close, the same crop as desert-plant's
  (`crop-shrub-planter-x4.png`, the succulents above the scrub), and two
  of the cross street's (`crop-cross-left-x4.png`, three barrels and an
  aloe; `crop-cross-right-x4.png`). From the street the barrels read as
  barrels (green, ribbed, yellow-crowned); the rosettes as spiky agaves,
  small and darker than close to, at their level 1 there. Close, in a
  software preview of the package (lit as at 30 degrees down; level 0
  left, level 1 right): `preview-lod0-lod1-half.png`.
