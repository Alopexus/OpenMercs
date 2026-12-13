# Which chassis to remake next: the census

Item 7 of project notes, its first half. Written
2026-11-12 on `fleet/census` at `b53aaf52`, from the archive's own records read
with the repo's own readers. **A recommendation, not a decision**: the models
are the owner's to make or approve, so he chooses the order. This document is
the evidence.

**The order, decided** (the owner, checklist 18, 2026-11-13: "Solid list. I
agree with handling the Panther next. Then we'll address the next several mechs
that you've listed, in order. We'll document this as our order to follow
next."): **1. Panther, 2. Kit Fox, 3. Crab, 4. Centurion, 5. Atlas**, the order
recommended below. The census's notes on the Atlas (the weakest case, the
Javelin or the Warhawk its alternatives) stand as notes; the list is his.

## The short answer

- **Four chassis are remade** (`assets/remake/`): Catapult, Commando, IS Jenner
  and Timber Wolf. **Three have cockpits** (`cockpit.glb`): Catapult, Commando,
  Timber Wolf. The IS Jenner has none.
- **The Timber Wolf's "114 placements" was mostly not opponents.**
  the earlier project notes chose it because missions
  "place it 114 times, more than the next eight chassis together". Of those 114,
  **104 are the placeholder Mech in the player's own slot** (63 in campaign
  scenes, 41 in the 40 random-mission templates `mis0scn1` to `mis9scn4` and
  `iva5scn1`), which the campaign replaces
  with the Mech from the player's hangar. Only **10** are enemies. The choice
  stands (it is remade, and the owner approved it), but the count is not a
  measure of what a player meets, and no later choice should lean on it.
- **The Timber Wolf cannot be bought.** No contract sells it; it appears only in
  one contract's starting list (`mas6cam1`, an optional mission). A player
  reaches its cockpit by way of that loan, a salvage or MercNet.
- **Of the 310 Mechs the campaign's scenes place for anyone but the player,
  the four remade chassis are 43 (13.9 %)** (23 of 177 on the main path).
  The rest of what a player meets is the original's model.
- **Recommended next five**: Panther, Kit Fox, Crab, Centurion, Atlas. Reasons
  below.

## The table

Every chassis that a campaign scene places for someone other than the player, or
that a random contract can draw. Sorted by placements. "Chassis" is the
archive's chassis resource, which is what a remade package is keyed by
(`assets/remake/<resource>`), so it is the unit.

**Columns.** *Missions / placed*: campaign scenes (of 77) that place the chassis
and the total placements, for anyone but the player. *Foe / ally*: placed by the
scene's own `STAR` allegiance, opposing against player-aligned or neutral.
*Main path*: the same, over the 36 scenes reached on success edges alone.
*Random*: expected opposing Mechs per 100 random contracts, from the generator's
chassis pools (see *How each count was made*). *Sold*: the number of the 110
campaign definitions whose store lists it, and the first story definition that
does; *loan only* is a chassis that only a definition's starting list carries.
*Remade / cockpit* are the repo's own.

| Chassis | t | Missions / placed | Foe / ally | Main path | Random | Sold (of 110) | Remade | Cockpit |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Kit Fox | 30 | 12 / 17 | 17 / 0 | 7 / 10 | 3.9 | no | no | no |
| Panther | 35 | 15 / 16 | 14 / 2 | 7 / 7 | 9.5 | 56 (camp) | no | no |
| **IS Jenner** | 35 | 11 / 13 | 12 / 1 | 5 / 6 | 9.5 | 63 (camp) | yes | no |
| Crab | 50 | 11 / 11 | 7 / 4 | 7 / 7 | 8.3 | 24 (camp) | no | no |
| **Catapult** | 65 | 10 / 11 | 6 / 5 | 7 / 8 | 8.3 | 88 (bet1cam1) | yes | yes |
| Centurion | 50 | 10 / 10 | 10 / 0 | 5 / 5 | 8.3 | 66 (bet1cam1) | no | no |
| **Timber Wolf** | 75 | 10 / 10 | 10 / 0 | 5 / 5 | 3.9 | loan only | yes | yes |
| Atlas (see the note) | 100 | 9 / 10 | 7 / 3 | 6 / 7 | 13.6 | 59 (tra1cam1) | no | no |
| Warhawk | 85 | 9 / 10 | 10 / 0 | 6 / 7 | 3.9 | loan only | no | no |
| Nova | 50 | 9 / 10 | 10 / 0 | 6 / 7 | 3.9 | loan only | no | no |
| Javelin | 30 | 8 / 10 | 10 / 0 | 4 / 5 | 9.5 | 49 (bet1cam1) | no | no |
| Fire Moth | 20 | 7 / 10 | 10 / 0 | 5 / 8 | 3.9 | 1 (ranqcam1) | no | no |
| **Commando** | 25 | 9 / 9 | 9 / 0 | 4 / 4 | 9.5 | 55 (camp) | yes | yes |
| Summoner | 70 | 9 / 9 | 9 / 0 | 6 / 6 | 3.9 | no | no | no |
| Flashman | 75 | 9 / 9 | 7 / 2 | 5 / 5 | 8.3 | 24 (camp) | no | no |
| Assassin | 40 | 9 / 9 | 8 / 1 | 4 / 4 | 9.5 | 54 (bet1cam1) | no | no |
| Linebacker | 65 | 8 / 8 | 8 / 0 | 6 / 6 | 3.9 | no | no | no |
| Thug | 80 | 8 / 8 | 6 / 2 | 5 / 5 | 13.6 | 10 (camp) | no | no |
| Sentinel | 40 | 8 / 8 | 5 / 3 | 6 / 6 | 9.5 | 13 (camp) | no | no |
| Dragon | 60 | 7 / 7 | 4 / 3 | 2 / 2 | 8.3 | 51 (tra1cam1) | no | no |
| Stormcrow | 55 | 7 / 7 | 7 / 0 | 4 / 4 | 3.9 | no | no | no |
| UrbanMech | 30 | 6 / 7 | 7 / 0 | 1 / 2 | 9.5 | 58 (camp) | no | no |
| Clint | 40 | 6 / 6 | 6 / 0 | 1 / 1 | 9.5 | 55 (bet1cam1) | no | no |
| Mad Dog | 60 | 6 / 6 | 6 / 0 | 4 / 4 | 3.9 | no | no | no |
| Executioner | 95 | 6 / 6 | 6 / 0 | 4 / 4 | 3.9 | no | no | no |
| Kodiak | 100 | 3 / 6 | 6 / 0 | 3 / 6 | 0.0 | loan only | no | no |
| Vindicator | 45 | 5 / 5 | 4 / 1 | 1 / 1 | 8.3 | 51 (bet1cam1) | no | no |
| Trebuchet | 50 | 4 / 5 | 4 / 1 | 1 / 1 | 8.3 | 46 (bet1cam1) | no | no |
| Whitworth | 40 | 4 / 5 | 5 / 0 | 0 / 0 | 9.5 | 41 (bet1cam1) | no | no |
| Mongoose | 25 | 4 / 4 | 4 / 0 | 2 / 2 | 0.0 | no | no | no |
| Hunchback | 50 | 4 / 4 | 2 / 2 | 3 / 3 | 8.3 | 78 (bet1cam1) | no | no |
| Awesome | 80 | 4 / 4 | 4 / 0 | 3 / 3 | 13.6 | 67 (bet1cam1) | no | no |
| Naga | 80 | 4 / 4 | 4 / 0 | 2 / 2 | 3.9 | no | no | no |
| Phantom | 40 | 3 / 4 | 4 / 0 | 1 / 1 | 3.9 | no | no | no |
| Cauldron-Born | 65 | 3 / 4 | 4 / 0 | 2 / 3 | 0.0 | no | no | no |
| Hellbringer | 65 | 3 / 4 | 4 / 0 | 3 / 4 | 3.9 | no | no | no |
| Grizzly | 70 | 3 / 3 | 3 / 0 | 3 / 3 | 0.0 | no | no | no |
| Stalker | 85 | 3 / 3 | 3 / 0 | 3 / 3 | 13.6 | 73 (camp) | no | no |
| Gargoyle | 80 | 3 / 3 | 3 / 0 | 2 / 2 | 3.9 | no | no | no |
| Orion | 75 | 3 / 3 | 3 / 0 | 2 / 2 | 13.6 | 44 (tra1cam1) | no | no |
| Quickdraw | 60 | 2 / 2 | 1 / 1 | 0 / 0 | 9.5 | 51 (bet1cam1) | no | no |
| Cicada | 40 | 2 / 2 | 2 / 0 | 0 / 0 | 9.5 | 71 (camp) | no | no |
| Victor | 80 | 2 / 2 | 2 / 0 | 2 / 2 | 13.6 | 57 (bet1cam1) | no | no |
| Bombardier | 65 | 2 / 2 | 1 / 1 | 2 / 2 | 8.3 | 18 (camp) | no | no |
| Zeus | 80 | 2 / 2 | 2 / 0 | 1 / 1 | 13.6 | 53 (tra1cam1) | no | no |
| Mauler | 90 | 1 / 1 | 0 / 1 | 1 / 1 | 0.0 | 7 (wol3cam1) | no | no |
| JagerMech | 65 | 1 / 1 | 1 / 0 | 0 / 0 | 8.3 | 57 (tra1cam1) | no | no |
| Cyclops | 90 | 0 / 0 | 0 / 0 | 0 / 0 | 13.6 | 43 (tra1cam1) | no | no |
| Dire Wolf | 100 | 0 / 0 | 0 / 0 | 0 / 0 | 3.9 | no | no | no |
| Stuka | | 0 / 0 | 0 / 0 | 0 / 0 | 3.9 | no | no | no |
| Jenner (the second, Clan-era model) | 35 | 0 / 0 | 0 / 0 | 0 / 0 | 3.9 | no | no | no |
| Elemental (the pool's `elementl`) | | 0 / 0 | 0 / 0 | 0 / 0 | 3.9 | no | no | no |

**The Atlas's 10 placements are not all Atlases.** Five carry the Atlas
configuration (`mcc3`, `mcc6`, `out3`, `sol2`, `sol3`); the other five put the
Atlas *model* under another configuration: a Centurion (`big1`), a Light Tank
(`mcc4`), an UrbanMech (`mcc7`) and two allied "Primary Config" Commandos
(`lut1`). The Orion model does the same twice (a Light Tank, an UrbanMech), and
one `isjenner` carries the Clan-era `jnr00std` (`dom1`). The geometry follows the
resource, so a remade Atlas would be drawn on those, but the number of Atlases
a player is told they face is 5 in 5 missions.

Placed by the campaign's scenes but not Mechs a pilot would sit in: the
Elemental as **`bodyarmr`** (17 placed in 4 missions, 12 on the main path, all
foes, in the `lut1`, `lut4`, `wol3` and `wol5` scenes), a **turret chassis**
(16 in 5 missions), a **vehicle chassis** (8 in 5 missions) and the Savanna
(4 in 1). The Elemental is the second most placed model in the campaign after
the Kit Fox and is a different kind of remake (battle armour, a small rig).
Sold but never placed and not in a random pool: Hornet (4 definitions), Wolf
Trap (4) and Hatamoto-Chi (2).

**The player's own, from the table.**

- **Where a player's Mech comes from.** The Commander career starts with one
  Mech, **the COM-7X Commando** (`CAMP`'s starting list: it moves into the
  hangar and the player sits in it), and a million to spend. After that the
  player buys from each definition's store. In the linear Mercenary mode
  (`NOVICE`, 37 definitions) each contract hands over its own offered Mechs.
- **The first board** (`CAMP`) sells 11 chassis: Commando, Cicada, Crab,
  Flashman, IS Jenner, Panther, Sentinel, Stalker, Thug, UrbanMech, Bombardier.
  `bet1cam1` adds 12 (Assassin, Awesome, Catapult, Centurion, Clint,
  Hunchback, Javelin, Quickdraw, Trebuchet, Victor, Vindicator, Whitworth) and
  `tra1cam1` 6 (Atlas, Cyclops, Dragon, JagerMech, Orion, Zeus); **by the
  second contract 29 chassis are on sale**, and the stores stay that wide. So "from when" is almost always
  "from the first or second board", and the table's *Sold* count (out of 110)
  separates the chassis a store always carries (Catapult 88, Hunchback 78,
  Stalker 73, Cicada 71, Awesome 67, Centurion 66) from the ones a few carry
  (Thug 10, Sentinel 13, Bombardier 18, Crab and Flashman 24).
- **Never sold, only loaned or won.** Timber Wolf, Nova, Warhawk and Kodiak
  appear only in later definitions' starting lists (loans, as read; see *What is
  uncertain*), and the Kodiak is also awarded outright by `out3`
  (`salvage::awards_kodiak`). The Fire Moth is loaned in `wol2` and `wol4` and
  sold by one random-contract board alone. Mauler (7 definitions), Wolf Trap (4)
  and Hornet (4) are sold by a handful of late ones, the first `wol3cam1`.
- **Never offered at all**: Kit Fox, Summoner, Linebacker, Stormcrow, Mad Dog,
  Executioner, Naga, Phantom, Hellbringer, Gargoyle, Grizzly, Cauldron-Born,
  Mongoose, Dire Wolf, Stuka. These are the Clan and late chassis that exist as
  opponents only. A player can still take some by salvage after a contract
  whose prefix the debrief's table allows (`salvage::allowed`); that table is
  by definition, not by chassis, and I did not follow it further.

**MercNet and instant action.**

- **MercNet's thirteen maps** (`Missions\*.MWM`: BAS1-4, FAL1, FRE1-3, 5, 7, 8, A,
  B) hold starts, navigation points, areas, the map and briefings, and **no
  Mech spawn records**; I listed each tar's members and found only
  `st`/`nav`/`are`/`brf`/`lim`/`wld`/`scn`/`plt`/`map` files, as
  [behavior/netmech.md](behavior/netmech.md) says (no computer opponents, at
  most eight players). **Every Mech in a MercNet game is a player's choice.**
  The original lets a player pick "a chassis and one of its standard
  variants" (netmech.md; I did not unpack `netshell.dll` for its list, so the
  original's roster is not counted here).
- **This repo's MercNet page** (`net_shell.rs`, `offered`) lists **every Mech the
  archive's spawns fly**: up to 55 configurations on 52 chassis resources
  (what `spawnable_mechs` finds; those with no weapons drop out), lightest
  first, plus "The server's choice". **The server's default Mech is the
  Catapult** (`--mech`'s default `cat00std`, `launch.rs`); a bot asks for no
  Mech (the server's choice) unless given `--mech`; the server window's toggles
  start at `cat00std`, and the tests pair it with `tbr00std`. So by default a
  MercNet game flies **Catapults**, and by choice anything. A host can also run
  a campaign scene (`--scene bet1scn1`), which seats the pilots in the scene's
  own starts.
- **Instant action** in the original is the `CAMP` start with the scene forced
  to **`ran0scn1`**, i.e. one random contract (campaign-definition.md), flown in
  the starting Commando. The opposition then comes from the random generator's
  pools below. **This repo's title button is different**: it builds
  `build_mission(archive, &path, ...)` with no scene named, which per its own
  comment takes "the first that assembles" (`main.rs` near line 16608); I did
  not run it to see which scene that is.

## How each count was made

**1. Placed Mechs per scene.** `crates/mercs-app/tests/census_probe.rs`
(`#[ignore]`, committed with this document) walks every scene of the archive's
`BWD` group that carries a `STAR` chunk (`mission_runtime::mission_scenes`, 108
scenes), takes its resource closure (`closure_of`), assembles the groups the way
the mission loader does (`mercs_assets::groups::assemble`) and prints one line
for each spawn record whose chassis has actor class 1
(`chassis_actor_data`), with its configuration, tonnage, the group's `STAR`
allegiance and whether the record's `role` byte is zero. Zero is the record that
"selected this actor's group as the player's" (`AssembledMember::role`), which is
the player's own slot. 471 lines in all. Cross-check: the probe's Timber Wolf
total is **114** (63 + 41 + 10), the figure the handover quotes from
`spawnable_mechs`, so the two readers agree.

**2. Which scenes are the campaign, and which are on the main path.**
`crates/mercs-campaign/tests/census_campaign.rs` (`#[ignore]`) opens the archive
as `campaign_walk.rs` does, walks the definition graph from `CAMP` over both
successor edges (110 definitions, as `campaign_walk` pins; 37 from `NOVICE`) and
prints each definition's scene, selector, successors, year, store and starting
list. I classified a definition by its name and its edges:

- **random**: name contains `RAN` (31 definitions; their scenes `ran0scn1` to
  `ran9scn1` are templates that place no Mech: the enemies are generated);
- **optional**: `mas*cam1`, the "master" contracts the board offers beside the
  story's next one (14 definitions, 14 scenes);
- **main path**: every other definition reached from `CAMP` by **success edges
  only** over story successors (44 definitions, 36 scenes);
- **failure branch**: the other story definitions, reached only after losing a
  mission (21 definitions, 17 scenes: `bet4`, `bet5`, `mcc5` to `mcc7`, `sol4`
  to `sol6`, `wol3`, `wol4`, `lut5`, `lut6`, ...).

Scenes are counted once however many definitions name them (`tra1cam1` and
`trawcam1` both fly `tra1scn1`). The main path is **not one career**: the first
board offers `tra1cam1` or `bet1cam1`, and a player flies roughly one of the two
lines before they join, so 36 scenes is the set of main-path scenes a player
*may* meet, not the number they meet.

Scene tallies: 77 campaign scenes (36 main path, 17 failure branch, 14
optional, 10 `ran*scn1` shells that place nothing); 41 further scenes in the
archive (`mis0scn1` to `mis9scn4`, 40, and `iva5scn1`) are named by no
definition reachable from `CAMP` or `NOVICE` and are not counted (the `mis*`
templates place only the player's placeholder Mech; `iva5scn1` has an ordinary
roster, one IS Jenner among it). `NOVICE`'s scenes are all among the
campaign's 77.

**3. The player's own.** The same probe reads each definition's offered Mechs
(`contract_from_definition`, the store) and starting Mechs. Each Mech's
three-letter chassis key (`cmd`, `pnt`, ...) is turned into a chassis resource by
`mercs_campaign::catalog::CHASSIS` (key to stem, first eight characters, since
the archive truncates: `centurio`, `trebuche`, `whitwort`, `vindicat`). "First
board" is the minimum number of story hops from `CAMP`.

**4. Random contracts' opposition.** The generator
(`random_contract.rs`, read for how it draws; `behavior/campaign-random-contracts.md`)
takes opponents from four era pools of chassis (11, 10, 8 and 18 entries) read
from `MW2SHELL.DLL`'s tables by `Catalog::from_shell`
(`the_random_contracts_chassis_pools` in the second probe prints them). By the
contract's year: 3044-45 pool 0, 3046-47 pool 1, 3048-49 pool 2, 3050 and after
pool 3; before 3050 each opponent takes the current pool with probability 0.75
and otherwise any pool up to it; then a chassis from the pool uniformly. The 31
random definitions carry years 3044 to 3051 (3049 has seven, 3044 three), so I
weighted each equally. The generator draws 1 to 3 groups of 1 to 3 opposing
Mechs (1 to 2 on a defend mission), a mean I took as **3.67 opponents a
mission**. The *Random* column is the expected count of that chassis among 100
random missions' opponents (so the column sums to 367). **I did not run the
generator**; this is its distribution worked by hand from its code.

**5. Remade and cockpit** are the files in `assets/remake/<chassis>/`:
`remake.json` for a remade model, `cockpit.glb` for a cockpit.

## Recommended order for the next five remakes

Judged on, in turn: how often the chassis is on the field for someone other than
the player (placements and missions, the main path weighted more); whether a
player can sit in it, and how early (the cockpit's value); the random
contracts, which are the endless part of the game; and the cost, since a chassis
a player cannot field needs no cockpit.

1. **Panther** (35 t). The most widespread chassis not yet remade: **15
   missions, 16 placed** (7 of them on the main path, from `tra1` to `sig1`),
   second only to the Kit Fox by count and first by missions. On the first
   board, sold in 56 of 110 stores, the loan Mech of `mcc4`, `mcc7` and `sol6`,
   and 9.5 opponents in 100 random missions (the same as the remade
   Commando and Jenner). Its cockpit would be sat in, early. Light class,
   so it extends the remade set's strongest tier.
2. **Kit Fox** (30 t). **The most placed Mech in the campaign that is not
   remade: 17 placements in 12 missions**, 10 of them on the main path, all
   opposing. Never offered to the player, so **a model only, no cockpit**: the
   cheapest step on the list. It is one of the Clan cohort that fills the last
   chapters (`sig`, `wol`, `lut`: Kit Fox 17, Nova 10, Warhawk 10, Summoner 9,
   Linebacker 8, Stormcrow 7, Mad Dog 6, Executioner 6), so a later Nova and
   Warhawk would finish a coherent endgame.
3. **Crab** (50 t). **11 missions of 11 placed**, 7 on the main path, spread
   over the opening and middle chapters (`bet1`, `bet3` to `bet5`, `gra1`,
   `gra3`, `gra5`, `iva3`, `mcc5`, `spa2`, `spa3`), as foe (7) and ally (4). Sold
   from the first board (24 of 110 stores), and the loan Mech of `gra3` and
   `gra5`. The player's likely first step up from the Commando, so a cockpit
   pays.
4. **Centurion** (50 t). **10 missions of 10 placed**, all foes, 5 on the main
   path, and a loan Mech in four late contracts (`gra2`, `gra3`, `gra5`,
   `sol4`). In 66 of 110 stores from `bet1`, and the linear mode's own issue in
   32 of its 37 definitions. Fills the medium class around the Crab.
5. **Atlas** (100 t). **The top of the random pool: 13.6 opponents in 100
   random contracts**, level with Thug, Awesome, Orion, Stalker, Victor, Zeus and
   Cyclops (pool 2, years 3048-49; about one random opponent in 27). Sold in 59
   stores from `tra1`, a loan in `sol2` and `sol3`, the assault a player is most
   likely to want and the first remade chassis above 75 t. **Its placement
   count is the weakest case on this list**: 10 by model, 5 by configuration
   (see the note under the table). If the owner prefers the count, **Javelin**
   (10 placed, 8 missions, sold from `bet1`, a loan in three contracts, 9.5
   random) or **Warhawk** (10 placed, 9 missions, Clan, no cockpit needed)
   takes its place.

**Runners up**, in the order the counts give: **Warhawk** and **Nova** (10
placed each, 9 missions, Clan), **Javelin** (10 placed, 8 missions, sold
from `bet1`, a loan in three contracts), **Fire Moth** (10 placed, 7 missions),
**Flashman** and **Assassin** (9 each, 9 missions), **Summoner**. **The
Elemental** (`bodyarmr`) is a separate decision: 17 placed in 4 missions, all
foes, in the final chapters, but a battle-armour model is a different rig. Of
the cockpits, the likeliest to be sat in (a first-board store, a loan Mech) are
Crab and Panther; of the foes, Kit Fox, Warhawk and Nova.

**The IS Jenner has no cockpit** and is the most placed remade chassis (13), is
sold in 63 stores from the first board, and is the starting Mech of `bet3` and
four other contracts (`bet5`, `betx`, `betz`, `gra2`). If the owner wants one cockpit among the remade ones, it
is this one's.

## What is uncertain

- **Authored placements are not Mechs met.** A spawn record is a placement: a
  reserve group waits for a trigger (the `parked_actors` test), a scene's
  placements include reinforcements, and the player may never fly a mission.
  The counts are what a scene authors; how often a player meets a chassis
  depends on their path and their play.
- **The player's slot is read from `role == 0`.** It matches the 114 the
  handover found, and one record per scene carries it (67 of the 77 campaign
  scenes with a Mech; the ten `ran*scn1` shells are the rest), but I did not
  check the campaign launch to see that every such record is replaced by the
  hangar Mech. In 4 of those scenes the placeholder is not a Timber Wolf
  (Kodiak, Victor, Stalker, Pegasus); these are left out of the *placed*
  columns as the player's.
- **Allegiance is `STAR`'s**: opposing, player-aligned or neutral. The campaign
  also seats the player's lance from the hangar (crew-assigned Mechs), which the
  scenes do not show; allies in the table are only the authored ones (23 in all).
- **Starting lists after the first.** The initialiser moves `CAMP`'s list into
  the hangar (`campaign-contract-progression.md`); I found nothing that moves
  another definition's list in for a Commander career, so "loan only" for the
  Timber Wolf, Nova, Warhawk, Kodiak and Fire Moth is a reading, not a
  measurement. If those lists are given to the player, the Timber Wolf's
  cockpit is flown in `mas6cam1` only.
- **Salvage is not counted.** The debrief's table (`salvage::allowed`) lets the
  player take Mechs after most contracts, so an enemy chassis can become the
  player's; I did not work out which. It strengthens the foe counts for the
  cockpit's sake (the Kit Fox could become a player's).
- **The "first that assembles" scene of this repo's instant action** is
  unverified, as is the original's MercNet roster (the shell is packed).
- **Random contracts are a distribution, not a count.** The 3.67 mean is from
  reading the generator, the year weights treat each of the 31 definitions as
  equally likely to be taken, and the pool entries `whitworth`, `centurion`,
  `trebuchet` and `vindicator` resolve to the archive's eight-character names
  only if the loader folds them (the generator fetches them by the long name;
  the probe finds the short ones). A pool-3 draw of `jenner` fetches a model
  the placed scenes never use (every placed Jenner is `isjenner`); whether that
  is a distinct, un-remade model I have not looked at.
- **Chassis resource against configuration.** A scene can place one chassis
  resource with another Mech's configuration: the Atlas and Orion models under
  a Centurion, a Light Tank, an UrbanMech and a Commando, `vehiclei` under four
  different ones, and one `isjenner` with the Clan-era `jnr00std` (the note under
  the table). The remade package follows the resource, so I counted by resource;
  the tonnage printed is the commonest configuration's. Eight placements on
  Mech-class resources are affected, six of them the Atlas's and Orion's; only
  the Atlas's rank moves, which is why it is the fifth on the list and the
  least certain.
- **Non-Mechs.** Four actor-class-1 chassis (the Elemental, a turret, a
  vehicle, the Savanna) are in the archive's Mech spawns; they are listed
  apart and left out of the 310.

## Reproducing

The two probes print and assert nothing, and the archive suites run every
`#[ignore]`d test, so they are not on `fleet/main`. They are in commit
`f60ba93e` on `fleet/census`; check that commit out (a detached worktree) to
run them:

```text
MERCS_PRJ="C:/.../MW2.PRJ" cargo test -p mercs-app --test census_probe -- --ignored --nocapture
MERCS_PRJ="C:/.../MW2.PRJ" cargo test -p mercs-campaign --test census_campaign -- --ignored --nocapture
```

The first prints `PLACED` lines (scene, chassis, configuration, name, tonnage,
allegiance, player's slot); the second prints `DEF`, `SELL`, `START` and `POOL`
lines. The classification and the tallies above were made from their output
by a scratch script, not committed; the rules are those in *How each count was
made*.
