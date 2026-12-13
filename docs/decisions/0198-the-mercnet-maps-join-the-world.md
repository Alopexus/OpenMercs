# ADR 0198: The MercNet maps join the world: ground relief under an Enhanced server, a biome each, the arenas held flat

- Status: **Built**, 2026-11-13; flown (checklist 21). Item 6 of the next ten
  (design plan), its steps 1 to 4. Changes the ground a net game
  is played on under Enhanced's rules, so **protocol 23**; no `RULE`
  version (a net game records no flight, and no campaign scene moves).
- Related: [ADR 0048](0048-ground-relief.md) (the ground relief; its section
  18, recipe 8, holds the arenas flat); [ADR 0050](0050-world-dressing.md)
  (the dressing and its biomes); [ADR 0112](0112-the-network-layer.md) (the
  server simulates, the client predicts); `docs/CITY_DETAILING_CENSUS.md`
  (step 3, "The MercNet maps join the world"); the biome review
  `<lane-scratch>\mercnet-biomes\` (a still of each map in a net game).

## Context

The census for the city detailing found that no MercNet map is in the
world's tables: no floor row in the ground classes, no row in the biome
table. So under Enhanced the 13 maps took no ground relief and no dressing
at all, the barest maps in the game (the client said "not one of the 68
maps"; the relief said "the scene draws no floor", which was misleading:
the floor is drawn, it had no row).

The owner, checklist 18: "I'm also looking forward to putting the Mercnet
scenes through our uplift process (revised world geometry, ground relief,
added rivers, cliffs and other details where sensible, and detail items)."
Checklist 19 gave a still of each map and a recommended biome; his answer:
"All suggestions look good to me, happy to proceed accordingly." Checklist
20, on FRE3: "Agreed, we'll go with grassland and see how that looks." And
on the plan: "I would still like to add relief on the mercnet maps (relief
present for enhanced servers, flat for classic rules servers). Any bespoke
3D terrain in the MercNet maps should also go through our uplift process."

## Decision

### 1. The ground-class tool walks the MercNet maps

`mercs-tool ground-classes` (G1's check of the table against the archive)
walked only `MW2.PRJ`'s mission scenes. It now also walks each
`Missions\<id>.MWM` beside the archive (`ground_classes::maps`), the map's
members laid beneath the archive's as a net game lays them
(`MercNetMap::layer_under`; the archive wins a name both hold), and files
each map's floor and sheet images under its scene `<id>scn1`. They stay out
of the mission scenes' totals, which reconcile image by image with T1's
census of `MW2.PRJ` alone; a figure (`MERCNET_MAPS`, 13) fails the check if
the directory is missing or short. So a hand-written row that matched
nothing would fail the table's own check, not pass silently.

### 2. The floor rows: campaign images, classes by their family

Every MercNet map floors in an image the campaign already draws, so every
class is the one that image already has (one key, one class), settled by
T2's family as the rest are:

| Maps | Floor image | Class | Sheets |
| --- | --- | --- | --- |
| BAS1, BAS2, BAS3, BAS4, FREA, FREB | `SIG1GROU` (the `sig` maps') | dirt | `SIG1CLIF` rock walls (and `SIG1GROU` on BAS4, FREA, FREB) |
| FAL1, FRE2 | `MCC1GROU` | sand | `MCC1GROU` (and FRE2's `FORTWALL`, flat) |
| FRE1 | `GRASS00` (bet1's) | grass | none: its relief is its 44 buildings |
| FRE3 | `REV1GRO1` | grass | `REV1GRO1` |
| FRE5 | `IVA1GROU` | snow | `IVA1GROU` |
| FRE8 | `ASPHALT0` (the Solaris arenas') | flat | `UTRWLD*` metal panels |
| FRE7 | none: its `PLNT` suppresses the floor | | `UTRWLD*` metal panels |

34 rows (12 floors, 22 sheets); the table has 561 and covers the walk
exactly.

### 3. A biome each, the owner's

`mercs_dressing::biome::SCENES` gains the 13 (68 maps become 81), as he
chose them: Rock for BAS1, BAS2 and FREB; Desert for BAS3, BAS4 and FRE2;
Grassland for FRE1 and FRE3; Ice for FRE5; none for FAL1, FRE7, FRE8 and
FREA (arenas and a maze).

**They are not held to the campaign's floor rule.** The campaign's table was
built by "every map sharing a floor image shares a biome", and its census
asserts it. Six MercNet maps floor in `SIG1GROU`, whose `sig` maps are
Desert; he chose Rock for three of them (the canyons, by their rock walls)
and Desert for two, and FAL1 and FREA (none) floor in Desert images too. His
choices were made by the map, from its still, so the census keeps the floor
rule to the campaign's 68 and holds the 13 to his table
(`biome::MERCNET`). The biome picks the props (Rock's boulders and scree,
Desert's scrub); the floor's class (dirt here) picks their densities.

### 4. Relief under an Enhanced server, flat under a Classic one

Nothing new decides this. A net game's simulation runs on the match's
ruleset, the server's and the client's prediction alike
(`ServerWelcome::ruleset`, the client's `net_play::rules`: "A client's own
ruleset and levers do not reach a net game's simulation"), and a ruleset's
relief comes with it: Enhanced's `GroundRelief::Detailed` at 20, Classic's
`Flat` (`mercs_session::rules::FlightRules::ground_relief`). With the floor
rows, `mercs-server --rules enhanced` (the default) raises the nine open
maps and `--rules classic` keeps all thirteen on the original's flat floor;
a Custom ruleset takes its own relief row. That is his split exactly.

### 5. The arenas held flat

FAL1, FRE7, FRE8 and FREA join `HELD_FLAT` (`fal1`, `fre7`, `fre8`, `frea`),
as the Solaris arenas are: walled floors, and a maze whose lanes relief
would block. That needed a recipe that holds anything flat at all: recipe
7, the current one, did not (ADR 0048 section 18), so recipe 8 does. FRE7
has no floor to raise and FRE8 floors in asphalt, which takes no relief;
they are held flat for the record. **Amended after checklist 21**: recipe 9
(ADR 0048 section 18) keeps the MercNet arenas and the space stations flat
and raises the Solaris arenas again, as the owner asked ("sol5scn1 SHOULD
have terrain relief, and so should sol6scn1").

### 6. Protocol 23

No message changes. The ground does: an Enhanced server now simulates
relief on these maps, and each side builds the ground by its own recipe, so
a client before 23 would predict over flat ground beside a server on
relief. 23 refuses it at the hello.

## Not yet: the uplift

His "Any bespoke 3D terrain in the MercNet maps should also go through our
uplift process" names the next steps, map by map, after a net flight of
these: the maps' terrain sheets (the `SIG1CLIF` canyon walls of six maps,
the dunes of FAL1 and FRE2, FRE3's hills, FRE5's snow, the arenas' metal
walls; 80 to 1,579 sheet faces a map) through the remade world's pipeline
as the campaign's twenty scenes went (ADR 0049), with rivers and cliffs
where they fit, and FRE1's city (the census's step 3 and its questions 4
and 6). A remade sheet's collision is simulation, so on a MercNet map the
server must load the same packages as its clients; that is the uplift's
first question.

**Amended 2026-12-08** ([ADR 0251](0251-a-net-game-collides-with-the-remade-sheets-its-server-names.md),
the owner's D15 of checklist 4): a server started with `--packages <folder>`
collides with the remade sheets of that folder that pair with the map's,
and the welcome names them (protocol 27); with no folder named the map's
sheets are the archive's, as here. BAS1 to BAS3 take sig2's packages; the
client's side waits for its lane.

## Checked

At `7907ca4b`: fmt, clippy, the workspace tests (4,998), the 11 replays and
the soak (`0x59a0704d2ca632d2`, unchanged), the full archive suites (CPU
561/4, GPU 269/5: the known nine; the one more pass is `mercnet_relief`), the
server's archive tests alone (62/62); loopback net games on BAS1, FRE1, FREB
and FREA with the client's prediction agreeing with the server on every
state compared (0 corrections). The flight build `a661e8f8` (the review
launcher's recipe default, no code) smoke-tested and flown.

## After the owner's flight (checklist 21, 2026-11-13)

He flew BAS1 and FRE1 under Enhanced, the others he liked, BAS1 under
Classic rules and FREA, and ticked every line. His notes:

- **FRE1**: "Good start on this one, the relief is good and the terrain
  dressing is good." Its city is grass round the buildings in the archive,
  "by design from the archive, but I don't think it matches the intention
  and was moreso a design oversight on the part of the original developers,
  so for the enhanced version of FRE1, we'll properly overhaul it with city
  streets and detail object placements too." (The uplift's first map.)
- **FREB**: "some invisible platforms that block weapon fire and can be
  stood upon by players along the sides of the bridges between the
  plateaus. That may need to be looked into." (Lane `freb`, round
  twenty-two.) And the bespoke terrain geometry's rework, as planned.
- **The Solaris arenas**: "sol5scn1 SHOULD have terrain relief, and so
  should sol6scn1. I just flew spa1scn1 and the way that it is currently is
  how I would like it to stay." Recipe 9 (section 5's amendment).
- The canyon maps' biome: "Fine as it is for now." Strength 20: "Seems good
  for now."

## Consequences

- An Enhanced net game on BAS1 to BAS4, FRE1 to FRE3, FRE5 or FREB stands
  on relief and is dressed; on FAL1, FRE7, FRE8 and FREA it is flat and
  bare as before. A Classic-rules game is unchanged on every map.
- The campaign does not move: no campaign scene's row changed, the 11
  replays and the soak are the evidence.
- The server's tests on FRE2 under Enhanced (lag compensation, hit
  sections, fires, the loopback flights) now play over FRE2's dunes.
