# The city maps' detailing: a census and an order (round nine)

The owner, 2026-11-06: "Properly detailing all of the other city maps in the
game (including MercNet maps) similar to our current detailing on the bet1,
bet2, etc maps." This document is the census that starts it: what bet1's
detailing is, which maps have city in them (found by what they contain, not
by name), and an order for the orchestrator to agree with the owner. No
detailing is built here. The detailing's own plan and history is
project notes.

## The table and the recommended order

Every number below comes from the census test (*How it was measured*, at
the end) over the 108 mission scenes of `MW2.PRJ` and the 13 MercNet maps
in `Missions\`, at `fleet/main` `0e75f11b`. "Streets" is the city slab: the
`STREET00`, `STREET01` and `SIDEWAL0` faces lying in the floor's plane,
which is what the street props are placed on. "Towers" are the placements
with a crown band (`mercs_app::tower_crowns`), the archive's city towers.
"Placers" is what the detailing's own code would stand on the map today,
unchanged: street props (`mercs_dressing::urban::place`), roof tiers and
roof clutter.

| Map | Flown in | City kind | Towers | Streets (km across, m² paved) | Buildings on the city, footprint | Placers today: street / tiers / roof clutter | Detailed today |
| --- | --- | --- | ---: | --- | --- | --- | --- |
| bet1scn1 | campaign, Galedon V, day | block grid on a slab | 117 | 1.52 x 1.52, 2.12 M | 145, 470,000 m² | 9,398 / 333 / 5,735 | **yes** |
| bet2scn1 | campaign, night | block grid on a slab | 114 | 1.52 x 1.52, 2.12 M | 149, 449,000 m² | 8,955 / 323 / 5,539 | **yes** |
| bet4scn1 | campaign, night | block grid (bet1's `bet1are2`) | 117 | 1.52 x 1.52, 2.12 M | 146, 470,000 m² | 9,426 / 327 / 5,629 | **yes** |
| bet3scn1 | campaign, day | **bet2's city** (`bet2are1`, `bet2are4`) | 114 | 1.52 x 1.52, 2.12 M | 147, 449,000 m² | 9,279 / 315 / 5,393 | no |
| bet5scn1 | campaign, day | **bet2's city** (`bet2are1`, `bet2are4`) | 114 | 1.52 x 1.52, 2.12 M | 147, 449,000 m² | 9,425 / 301 / 5,536 | no |
| mcc4scn1 | campaign, Proserpina, day, sand | block grid on a slab, a base in one block | 126 | 2.47 x 2.13, 2.99 M | 196, 614,000 m² | 14,724 / 352 / 6,787 | no |
| mcc7scn1 | campaign, day, sand | **mcc4's city** (four of `mcc4`'s areas) | 126 | 2.47 x 2.13, 2.99 M | 196, 614,000 m² | 14,211 / 342 / 6,673 | no |
| fre1scn1 | **MercNet FRE1 "Valor"**, Beta VII urban, free for all, Clan only | towers on open ground, no streets | 13 | none | 44, 348,000 m² | 0 / 138 / 3,099 | no |
| lut1scn1 | campaign, Luthien "Urban Wastes", day, dirt | scattered towers, no streets | 30 | none | 68, 150,000 m² | 0 / 87 / 1,604 | no |
| lut2scn1 | campaign, Luthien "Urban Wastes", day, dirt | scattered towers, no streets | 27 | none | 38, 101,000 m² | 0 / 71 / 1,314 | no |
| lut5scn1 | campaign, day, dirt | **lut2's city** (all three of `lut2`'s areas) | 27 | none | 38, 101,000 m² | 0 / 64 / 1,272 | no |
| dou1scn1 | campaign, Pitkin, day, grass | a small town of low buildings, no streets | 0 | none | 90, 65,000 m² | 0 / 24 / 704 | no |
| lut4scn1 | campaign, Kado-Guchi Valley, day | dou1's town (the same buildings) on a raised ground sheet | 0 | none | 90, 65,000 m² | 0 / 30 / 1,734 (the sheet read as one roof) | no |

Not cities, though a facade image or a street image turns up in them:
`out1scn1` (an outpost on an airless world: 203 window faces over a few
small buildings, 7,600 m²), `med1scn1` (`WINDOW9` on six buildings),
`big1scn1` and `rog1scn1` (one image each), `mcc5scn1` (images sharing a
`STREET` name in the families table on its mesas; no slab, no tower). The
other 89 campaign scenes and **12 of the 13 MercNet maps** carry no city
geometry at all. `buz1`, `sig1` and `tra1`-`tra4` bind `STREET00` in their
terrain sheets (`imports/remake/world/w1/census-2026-10-03d/terrain-images.csv`)
but none of those faces lies in the floor's plane: a runway or a road
strip, not a city.

What the tall faces (a corner 3 m up or more) wear, from the census's
`TALL` lines, says how alike the cities are. bet1's are the facade images
and `RUBBLE`; mcc4's the same facades among its base's metal panels
(`SSMETSUC`, `SLMETSPC`, `UTRWLD*`); lut1's are mostly `RUBBLE` (762 faces)
and `DOOR3`, ruined buildings among the towers, as "Urban Wastes" says;
dou1's `WINDOW1`, `WINDOW4`, `DOOR3` and `PLATEC1`, low houses. **FRE1's
44 buildings are mostly untextured**: of about 190 tall faces, 96 are flat
colour and the rest belong to its 13 textured towers, so FRE1 may want
facades as well as props, a different job from bet1's.

The random contracts' areas (`random:city1`, `city2`, `trancity`,
`urbnspcl`, `urbnruin`, `office`, `office1`) are small clusters of 1 to 23
structures, dou1's family of low buildings (`S_1BLD*`), placed on a planet
for a random contract (world census `scenes.csv`). They are short of a city
and are left for later.

### Recommended order

| # | Maps | Size | Why here |
| --- | --- | --- | --- |
| 1 | **bet3scn1, bet5scn1** | **Small** (one lane, under a day) | bet2's own city: the same areas, buildings, slab and roofs, with bet2's quirks already handled (the husks bare under 15 m; the roofs the support holds off their drawn height left bare, 72 on each by this census). Two scene lists and the tiers' version gate (below), a plan check, self-test stills, his flight. Finishes the bet1-bet5 chain. |
| 2 | **mcc4scn1, mcc7scn1** | **Medium** (one to two lanes) | The same kind of city as bet1 at 1.4 times the slab, the same nine tower models, and every placer already works on it (14,700 street props, 350 tiers). New: a desert world (Proserpina sand, the desert biome) for the city's edge and the planter trees; a base inside one block that the city's edge hedge runs round (seen in the plan); 55% more props than bet1 on the GTX 960 and the Mac. |
| 3 | **The MercNet maps join the world** (all 13), then **fre1scn1** | **Medium, then Large** | FRE1 is the only MercNet map with city: 44 buildings, 13 of them crowned towers, no streets. But no MercNet map is in the world's tables today: no floor row, no biome, so they take **no ground relief and no dressing at all** (the client logs "not one of the 68 maps"), and the street props are part of the dressing. Joining the 13 to the floor, biome and ground-class tables is the first step and lifts every MercNet map. FRE1's city then needs the street-less kind of detailing (4), and its untextured buildings may want facades. Roof tiers there are simulation (ADR 0108): the server and the clients must agree, which the shared session assembly gives them, but it wants a net game flown with them. |
| 4 | **lut1scn1, lut2scn1, lut5scn1** (and FRE1's ground level) | **Large** (a new placement kind) | Towers stand on open dirt with no slab, so the street placer has nothing to work from (it reads the kerbs from the street sheets' image coordinates). The roofs and tiers already place (lut1: 218 roofs, 87 tiers). The ground level needs a new placer round the towers' feet, and the briefing's "Urban Wastes" suggests a different set: rubble, wrecks, barricades rather than parked cars and benches. lut2 and lut5 are one city. |
| 5 | **dou1scn1, lut4scn1** | **Medium to Large** (a new kind, his call) | A town, not a city: about 90 low buildings (no tower is tall enough for a crown band). Street props at house scale and tiers on house roofs would read wrong; a town wants its own small set. lut4's town stands on a raised ground sheet that the roof finder reads as a 465,000 m² roof, so the roof placement needs a rule before it can run there. |

**Step 1 is built** (2026-11-06, lane city-bet35,
[ADR 0173](decisions/0173-bet3-and-bet5-detailed-and-the-city-packages-shipped.md)),
with decision 2: bet3 and bet5 take the street props, the lots, the edge,
the roof props and the solid tiers (305 and 317 tiers in the client), the
tiers by layout 3 (finding 1), none off the slab (finding 2); the street
and roof packages ship in `assets/remake/city-props` and `city-roofs`, on
under Enhanced with no lever. Unflown.

**Step 2 is built** (2026-11-08, lane desert-city,
[ADR 0180](decisions/0180-the-desert-city-detailed.md)), with decision 3
as the owner answered it (the city trees in planters, the edge from the
desert's shrubs, round the base's block too): mcc4 and mcc7 take the
street props, the lots, the edge, the roof props and the solid tiers, the
tiers by layout 4. The census at layout 4 first found 11 tiers on mcc4
and 12 on mcc7 off the slab's faces (on the base in its hole and on the
62 m structure west of the city), so **layout 4 keeps the tiers and the
roof props to roofs over the city's blocks** (a roof mostly off the slab
is bare): mcc4 328 tiers and 6,016 roof props, mcc7 354 and 6,091, none
off the slab's faces; bet1 to bet5 unchanged (331, 312, 305, 308 and 317
tiers, the same roof props). The desert has no broadleaf, so its edge is
the scrub hedge alone; the street trees in their 3,241 planters are the
city's own. Measured on the GTX 960 (`docs/perf/GTX960_FRAME_CENSUS.md`,
*The desert city on the 960*): flying mcc4's streets keeps 73 fps, but
the staged heavy fight down a street of trees falls from 36 to 28 fps, so
a density for the desert maps is proposed there. Flown by the owner
(round twelve's build). **Amended in round thirteen** (lane
desert-plant, the owner's answer): the desert city planted for its
climate, a city tree in half the planters (the rest sown with agaves,
aloes and barrel cacti, lane desert-plant2), the trees' leaves mostly brown and orange,
the desert's dry snag as the edge's trees; mcc4's staged fight 27.6 to
29.9 fps on the 960. Unflown.

**Sizes** are from what bet2 and bet4 took once bet1 was done: their
street props came by adding them to `urban::SCENES` (`c5a4274c`), their
roofs and tiers by `roof_tiers::SCENES`, and then each needed one or two
fixes found by looking (bet2's husks, `9632eb87`; bet2's off-height roofs
and bet4's helicopter pad, ADR 0108's census). The whole pipeline, bet1
first, was built in about two days of one session (2026-10-28 and 29,
`844804f6` to `9632eb87`, 24 commits to its code).

## What bet1's detailing is

Two kinds of work make bet1 look as it does. Only the second is per map.

### On every map already (no per-map work)

These apply by image or by scene table to every campaign map, the city maps
among them:

- **Remade textures** ([ADR 0047](decisions/0047-remade-textures.md)): the
  facades (`FLOORn`, `WINDOWn`), streets and sidewalks remade by recipe and
  found by each image's pixel key, so every map that binds them draws the
  remade look; lit windows at night. All 13 facade images bet1 uses are on
  every city map in the table (the census's `OWNERS` lines).
- **The crown bands** (`mercs_app::tower_crowns`, both presets): the 912
  tower placements of bet1-5, lut1, lut2, lut5, mcc4 and mcc7 (and FRE1's
  13) carry their window wall to the top.
- **The ground relief** ([ADR 0048](decisions/0048-ground-relief.md)), its
  variety ([ADR 0146](decisions/0146-the-relief-grounds-variants-summed-as-they-are-taken.md)),
  **the world dressing** ([ADR 0050](decisions/0050-world-dressing.md): grass,
  shrubs, trees, rocks by biome over the 68 maps in
  `mercs-dressing/src/biome.rs`), rivers, craters in the city streets
  ([ADR 0125](decisions/0125-heavy-hits-press-craters-into-the-drawn-ground.md)),
  the modern shadows. **None of these reaches a MercNet map**: the floor
  table (`mercs-terrain`'s `floor_classes`) and the biome table name only
  campaign scenes, so `relief_install` stops at `NoFloor` and the dressing
  at "not one of the 68 maps".

### Per map: the city uplift (Enhanced only)

project notes is the history and the owner's
decisions (mood "recently evacuated"; props "crushed underfoot", drawn only
and breakable; no traffic lights; MechWarrior 5's cities as the reference).
What stands on bet1, bet2 and bet4:

| Layer | What | Code | Assets |
| --- | --- | --- | --- |
| 1, 2: street and lots | lamps, cars (six designs), vans, trucks, bollards, benches, bins, hydrants, signs, fences, wheel stops, planters with the city's own trees; each block's open ground cut into lots (parking, plazas, fenced compounds, checkpoints) | `mercs_dressing::urban::{place, lots}` (placement, by scene seed); `crates/mercs-client/src/dressing/urban.rs` (the dressing's fifth layer: designs, paint, breaking, wrecks) | `imports/remake/world/city1/props-20261028` on the share, 9.6 MB, 27 props and 12 wrecks; `tools/blender_city/build_props.py`, `package_props.py` |
| 5: the city's edge | a hedge and trees along the slab's outline into the grass | `mercs_dressing::urban::edge` | the biome's own shrubs and broadleaves |
| 3: roofs | AC units, vents, ducts, solar rows, huts, skylights, tanks, antennas, dishes, billboards, landmark dishes and masts, in zones by roof area | `mercs_dressing::roofs` (finding roofs in the drawn triangles, the clutter), the same client layer | `imports/remake/world/city1/roofs-20261028`, 4.7 MB, 14 props and 6 wrecks; `build_roof_props.py` |
| 3: raised tiers | plinths, machine rooms, setback storeys on the roofs, **solid** under Enhanced's rule (`RULE` 82) | `mercs_terrain::roofs::place_tiers`, `mercs_app::roof_tiers` (support and scenery), `mercs-session`'s `install_roof_tiers` | `assets/remake/city-tiers`, 2.8 MB, in the repo |
| 4: night light | lamp halos and ground pools, the 16 nearest lamps lighting what stands under them, the masts' red beacons; out when a lamp falls | `dressing/street_light.rs`, `hardware/lamp_light.rs`, `dressing/beacons.rs` | none |

Also on these maps: the stomped cars (one in eight blows up, burns or is
kicked), the blast shadows, the roof copies a building hides left out of
the view.

**How a map is selected at run time.** Two hard-coded lists, nothing in the
data:

- `crates/mercs-client/src/dressing/urban.rs`, `SCENES` = bet1scn1,
  bet2scn1, bet4scn1: the street props, lots, edge and roof clutter. They
  load only when the lever `MERCS_DRESSING_URBAN` names the street package's
  folder (and `MERCS_DRESSING_ROOFS` the roof package's). The owner's
  `Fly-City.ps1` (`<worktrees>\scratch-owner-review\`)
  passes both, pointing at the share. **`tools/package-client.ps1` carries
  neither package, and nothing else sets the levers**, so a packaged client
  shows no street or roof props on any map.
- `crates/mercs-app/src/roof_tiers.rs`, `SCENES` (the same three): the
  solid tiers, under `FlightRules::roof_tiers` (Enhanced's column). The
  tiers' package ships in `assets/remake/city-tiers`, so they draw with no
  lever.

As measured; since ADR 0173 both lists add bet3 and bet5 (the tiers' by
their layout), and the street and roof packages ship beside `city-tiers`
(`assets/remake/city-props`, `city-roofs`), found with no lever.

## Findings that bear on the order

1. **Adding a map to `roof_tiers::SCENES` changes how an older Enhanced
   recording of that map replays.** A flight records its tier layout version
   (`roof_tiers` in the header, ADR 0108), but `roof_tiers::layout` checks
   the scene list without the version. An Enhanced flight of bet3 made
   today records layout 2 and raised nothing (bet3 is not listed); with bet3
   added, its replay would raise tiers. The fix is small: tie the scene list
   to the layout version (a new `TIER_VERSION` 3 that adds the new scenes,
   versions 1 and 2 keeping the three), as the layouts are already kept
   buildable by version. The standard replays and the soak fly no tiers, so
   they cannot show this. **Done** (ADR 0173): `TIER_VERSION` 3 adds
   bet3 and bet5 (`roof_tiers::scenes(version)`), layout 3 moving no tier
   of layout 2's.
2. **The tiers' region is the whole map's tall scenery**, not the city
   (`roof_tiers::region`): on a map with a base or a factory beside the
   city, those roofs would take tiers too. On mcc4 the base in the city's
   block and the large structure west of the city are inside that region. Check the plan
   before listing a map. The census test now prints a listed scene's
   tiers off the slab (`TIERS|`, `TIER_OFF|`): none on bet1-bet5.
3. **The roof clutter is searched over the slab's box only** (the client's
   `urban::request`); a city with no slab (lut, FRE1, the towns) gets none
   until that region comes from the towers instead (the census test does
   this to count them).
4. **The street placer needs `STREET00`'s image coordinates** to find the
   kerbs (`urban::KERB_V`); only the bet and mcc cities have them in the
   floor's plane.
5. **lut4's town stands on a raised ground sheet** that every roof rule
   reads as one roof 3 m or more up; a roof rule must exclude terrain
   sheets (node kind 5) before lut4 is listed.
6. **The census's counts match the client's on bet1** (9,398 street props,
   as design plan logged); the tier and clutter counts here are a
   few per cent off the plan's because the test passes no helicopter pads.

## What the owner must decide or supply

1. **The order** (the table above), and whether the towns (dou1, lut4) and
   the random contracts' clusters are in scope at all.
2. **Ship the city packages.** Today the street and roof props reach only
   his flights, by a lever pointing at the share. Before more maps matter
   to anyone else, the two packages (14 MB) want a place in the client
   package (as `city-tiers` has in `assets/remake`) and the street props on
   by default under Enhanced. Recommendation: yes, with step 1.
3. **A desert city** (mcc4, mcc7): the city trees in planters on a sand
   world, or palms, or none; the edge hedge from the desert biome's shrubs.
4. **Cities with no streets** (lut1, lut2, lut5 and FRE1): what stands at
   their feet. The briefing calls Luthien's "Urban Wastes": rubble, burnt
   wrecks, barricades and craters rather than the evacuated city's parked
   cars. Or should paved ground be laid round them (new drawn geometry on
   the floor, which his rule on exact rooms does not cover, but which
   changes the archive's look more than props do)?
5. **The MercNet maps' worlds**: floor class and biome for each of the 13
   (FRE1 is Beta VII, bet's grassland; the others by their planets in
   `docs/behavior/netmech.md`). This changes every MercNet map's look under
   Enhanced (relief and dressing), not only FRE1's.
6. **Tiers on MercNet**: the tiers are solid under Enhanced, so a net game
   on FRE1 under Enhanced gets cover on the roofs. The server assembles a match through
   the same session code (`net_game::assemble_pilots`, its rules from the
   launch's ruleset), so server and clients agree (read, not flown); is it wanted in multiplayer?
7. **The frame budget**: mcc4 and mcc7 carry 55% more street props than
   bet1; the GTX 960's city frames are already its slowest
   (`docs/perf/GTX960_FRAME_CENSUS.md`), and the Mac has seen none of the
   city work.

## Flat plans

Made by the existing `mercs-tool relief-preview` (`plan.png`: the slab grey,
the buildings pale, the lots and props as the placer stands them, the
city's edge green) and, for maps with no slab and the MercNet map, by the
census test's plan dump drawn flat (streets grey, the roofs found orange to
red by height, the buildings' boxes outlined). Copies on the share in
`imports/remake/world/city1/census-20261106/`:

- `plan-bet1-mcc4.png`: bet1 (2.6 km across) beside mcc4 (3.8 km across).
  The same block grid; on mcc4 every block takes lots and props but the
  base's block, round which the edge hedge runs.
- `plan-bet1-bet3-mcc4.png`: bet1, bet3 and mcc4 at one scale (2.6 km),
  centred on each mission's markers.
- `sheet-a.png`: bet1, mcc4, lut1 and FRE1 at one scale (3.6 km): lut1's
  and FRE1's towers stand on open ground.
- `sheet-b.png`: lut2, dou1, lut4 and out1 (3.6 km); lut4's orange square
  is the raised ground sheet read as a roof.
- `sheet-fre1.png`: FRE1 beside bet1 at 1.8 km.

## How it was measured

`crates/mercs-tool/tests/city_census.rs`, an ignored test:

```text
CITY_CENSUS_PLANS=<dir> <lane-tools>/archive-one.sh <out> mercs-tool --test city_census -- city_census --nocapture
```

It assembles every mission scene's world (`mission_runtime::mission_scenes`)
and every MercNet map's (`mwm::maps_beside_archive`, laid beneath the
archive), names each image by the families table, and prints a `CITY|` line
per scene with city in it (a `NONE|` line otherwise, with its floor row,
biome and box count), `TALL|` (the images on faces 3 m up or more) and
`OWNERS|` (which scenes use each facade image). With `CITY_CENSUS_PLANS` it
writes each city scene's streets, boxes and roofs as JSON for a flat plan.
The run takes about 7 s once built. The shared-models count (bet3 and bet5
on bet2's areas, lut5 on lut2's, mcc7 on mcc4's) is
`docs/reference-scenes.md`'s; the tower models shared with bet1, bet2 and
bet4 (all nine of mcc4's, nine of lut1's twelve) are from the world census's
`census.json` on the share.
