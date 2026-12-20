# ADR 0304: The units that are not Clan read a true faction line on Enhanced's target page

Status: built, unflown (2026-12-20); **the wording awaits the owner's approval**. Enhanced only, presentation
only: no `RULE` version, no save, protocol or recording change. Classic's target page and every label are as
they were.

## What was found

Enhanced's target page writes a faction line under a unit's name (`factions::faction`): the side its label's
first words name (`DL Crab`, `Pirate Catapult`), else the side its pilot line's first words name, else its
group's painted team (`STAR +0x00`, which picks its camouflage). The paint is a colour scheme, not an
allegiance. Since the Clans were veiled before the campaign names them (the owner's decision of 19 December),
a Clan's line there reads `UNKNOWN`, and so did every unit painted as a Clan, whatever it was.

A census over the archive's 108 mission scenes (`factions::tests::census_of_the_lines_the_paint_gives`): of
572 placed units, 121 take their line from the paint. Before the campaign names the Clans, 22 of them read
`UNKNOWN` and 77 read another side; after it, 14 read a Clan and 8 another side. Of the 22, by the campaign's
own text:

- **Clan:** `sig1scn1`'s six Mechs and two DropShips (the debriefing is signed "Star Colonel Tyra Sleipness,
  Clan Wolf") and `dom1scn1`'s Jenner (the "unidentified invaders" of Woton, June 3049). They stay `UNKNOWN`.
- **Hidden:** `med1scn1`'s two `Boom` markers, the terrorists' scripted bomb (`MED1BRF1`, "Brothers of the
  Night"), carry the contact bit that hides an actor from the radar and the target keys: no card is ever drawn
  for them. Left as they are.
- **Not Clan, given a true line here:** the 11 below, and with them the 12 other Solaris champions and the 4
  other Dead-Eyes, whose paint gives a line too (a wrong side for the champions, the right one by chance for
  Dead-Eye).

## The rule

`factions::TRUE_LINES`, one table, is consulted before the paint: a unit matched by its scene, its authored
label and its authored pilot line reads the row's line. The wording is there and nowhere else.

| Units | Scenes | Matched by | Line | The archive's words |
| --- | --- | --- | --- | --- |
| 3 `Town MBT` | `gra1scn1` | label and pilot line `Gravenhague Militia` | GRAVENHAGUE MILITIA | the pilot line; `GRA1BRF1`: "The Drevenshire defense forces have agreed to remain neutral"; the journal: "a few tanks, probably local militia units" |
| 6 champions | `sol1scn1` to `sol6scn1` | pilot line `FedCom Champion` | FEDERATED COMMONWEALTH | the pilot line ("FedCom", as the game's texts abbreviate the Federated Commonwealth) |
| 6 champions | the same | pilot line `Widow Champion` | SOLARIS VII | the pilot line names no house; the only "Widow" in the archive is `SOL1DBFS`'s "Black Widow Company of Wolf's Dragoons", whose Owen Smith pilots `sol1`'s Awesome, a `FedCom Champion` |
| 6 champions | the same | pilot line `Champion` | SOLARIS VII | the pilot line; the briefings: "Solaris VII Tournament Games"; `SOL4BRF1`: "gladiators who have fought all their lives on Solaris VII" |
| 5 `Dead-Eye` | `tra1scn1` to `tra4scn1` | label | HANSON'S ROUGHRIDERS | `RANDCAM1` and others: 'Sergeant "Dead-Eye" Unther of Hanson's Roughriders'; the training debriefings are signed "Sergeant Unther, Hanson's Roughriders" |
| 1 `Wolf Dropship` | `rev1scn1` | label | PIRATE | `REV1BRF1`: "Hunt down the pirates and destroy them before they reach their DropShip"; expected resistance "Oberon Confederation Raiders"; its mission's other units read PIRATE |

`tra3scn1` places two `Dead-Eye` Catapults: Unther's own (`TRA3USR1`, neutral, painted Roughrider) and a copy
in the enemy's spawn file (`TRA3ENS1`, opposing, painted Clan Wolf). The copy stands at (5000, 0, -5000) m,
6.9 km from the player's start, and did not move in 120 s of an idle flight (`scene_census::where_the_actors_go`),
so a pilot seldom if ever locks it. It reads Unther's line by its label; who it fights is the simulation's and
unchanged. Locked, its page names it by its chassis, CATAPULT, in the hostile red, over HANSON'S ROUGHRIDERS:
the owner may prefer PIRATE there, the briefing's expected resistance.

`the_true_lines_hold_to_the_archive` holds each row to the units it was written for (3, 6, 6, 6, 5, 1) and
each to a unit whose line the paint gives; and requires that the units still reading `UNKNOWN` before the naming
are `sig1scn1`'s eight, `dom1scn1`'s Jenner and `med1scn1`'s two markers. A changed cast fails it.

## Left as they were

The census's other paint lines are not this decision's: `gra*`'s Dread Legion read PIRATE by their `DL` prefix
(not the paint); the paint names a side for `bet*`'s rebel tanks and `Free Militia` (PIRATE), `med1scn1`'s
terrorist Mechs and `dom1scn1`'s other four invaders (DRACONIS COMBINE, PIRATE, FREE RASALHAGUE REPUBLIC),
`myb1`, `rec2`, `rog1`, `sur1`, `mcc4`, `mcc6`, `mcc7`, `lut3` and `lut6`; after the naming, `sig2scn1`'s
`Clan Turret` reads Smoke Jaguar by its paint where the mission's Clan is Wolf. Each is listed in the census's
output for the owner.

## To put the earlier behaviour back

Empty `factions::TRUE_LINES`.
