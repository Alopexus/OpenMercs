# ADR 0308: A player salvages only Mechs

- Status: **built, unflown** (2026-12-20). Both presets. No `RULE` (the simulation is not touched), no protocol
  change (31), no save, design-file or recording change: which wrecks a won mission's recovery keeps for the
  debrief's pile.
- Related: [ADR 0298](0298-multiplayer-offers-mechs-alone.md) (the same test for multiplayer's lists),
  [ADR 0028](0028-salvage-session-and-recovery.md), `docs/behavior/campaign-salvage.md`, *Which Mechs are
  candidates* and *A player salvages only Mechs*.

## Context

The owner, 20 December: "We may need to ensure that elementals (and any other potentially 'salvagable' chassis
that are not mechs) should be excluded from what is able to be salvaged by a player."

The recovery (`mission_recovery` in the client, `recovery` in co-op) follows the original's candidate rule: an
own-side wreck, or an enemy of the Mech class (raw actor class 1) the player killed. The Mech class also holds the
Elementals' battle armour, the hovercraft, a Pegasus, the "Boom" turrets and some vehicles and stand-ins flown
through a Mech's records. The record was then built from the chassis table's row **for the chassis the actor
stands on**, so a wreck was kept wherever that chassis has a row, whatever its configuration.

**The census** (`salvage_census_tests::census_of_what_a_debrief_may_offer_as_salvage`, the client's own
`build_mission` and `mission_recovery`, every actor of every scene a definition with salvage rights flies,
destroyed in turn by the player): 47 scenes flown by 82 definitions, 456 actors, 352 offers. **19 were no Mech**,
on five scenes:

| Scene | Offered | As |
| --- | --- | --- |
| `lut1scn1` | four "SJ Elemental" (`elm00std` on `bodyarmr`) | `isb00`, the chassis table's battle-armour row |
| `lut4scn1` | three "SJ Elemental" | `isb00` |
| `wol3scn1` | five "SJ Elemental" | `isb00` |
| `wol5scn1` | five "SJ Elemental" | `isb00` |
| `mcc4scn1` | the "Crippled Atlas" and the "Damaged Orion" (`mbt00std`, a tank's configuration, on an Atlas and an Orion) | a stock Atlas and a stock Orion |

The other five of the seven configurations with no chassis row were never offered: the turrets' chassis
(`dumbfuck`), the Savannah Master's, the Pegasus's and the vehicles' have no row, and Luthien's "Dummy Mech"
(`com00std` on an Atlas) is neither the player's side nor an enemy. Every candidate record resolved on the screen.

**End to end** (`an_elemental_killed_by_the_player_is_no_salvage`, `lut1cam1` launched by a career): an SJ
Elemental killed by the player with its head shot off was offered on the pile as "SJ Elemental", 1 t, storable,
five parts; STORE MECH and ACCEPT put `isb01MER.MEK` in the hangar, chassis key `isb`, 1 t, era -1, two weapons.
The Mech bay listed it as "SJ Elemental", valued 2,564,400 C-bills in 3052, its repair priced at 506,225, **selling
for 1,538,640**; a launch in it built, on `bodyarmr` with two weapons. Nothing failed or read "cannot be read": the
career simply held a one-ton Elemental as a Mech.

**The original** (inferred from the code's records, not read for this item). Its candidate rule
(`0x10059A10`) is the class test alone, and the Elementals' records are class 1 (`mech-movement.md`); its
loader (`0x100675E8`) builds each record from the `MEK` its name names and skips only a name it cannot build.
Nothing recorded excludes an Elemental, a tank's configuration on a Mech's chassis, or a hovercraft. So the
original would most likely have offered them too, and this is a decided departure.

## Decision

1. **One predicate, in the campaign** (`mercs_campaign::catalog::a_players_mech`): a configuration is a Mech a
   player may own or fly when its three-letter key has a row in the chassis table **and that row weighs a
   Mech's tonnage** (`LIGHTEST_MECH_TONNAGE`, 10 t). The second half is new: the table carries two battle-armour
   rows (1 t: the Inner Sphere's on `bodyarmr`, the Clans' on `elementl`) and the aircraft rows (-1), which are no
   Mech; every Mech's row weighs 20 t or more. No spawn flies a configuration of those keys, so multiplayer's
   roster is unchanged (48). No list of names.
2. **Multiplayer asks it**: `mercs_server::a_player_may_fly` calls it and keeps no copy.
3. **Salvage asks it**: `salvage::candidate_allowed` takes the wreck's configuration (the spawn record's, from the
   assembly report) and keeps a wreck only where it is a player's Mech, in single player and in co-op. The
   original's side, class and killer tests are unchanged. In both presets.
4. **The "Crippled Atlas" and the "Damaged Orion"** fly `mbt00std` on a Mech's chassis and are not offered: what
   was on the field was a tank's loadout in a Mech's shell, and the recovery would have handed the player a stock
   Atlas or Orion, with weapons it never carried. The wreck is judged by what it was, its configuration.
5. **Careers already holding one are left as they are.** The career cannot be told an Elemental stored before
   this from its chassis key alone (`isb`) without this predicate, and with it nothing is broken: the load keeps
   the Mech, the bay lists, repairs, values and sells it, and it launches. Leaving it loses the player nothing.
   The other mend, removing it and crediting its sale value (1,538,640 in the measured case), is not built: it
   would take away a Mech a player may be flying, perhaps his only one. A pile saved before this and not yet
   accepted keeps its wreck too.

## Consequences

- On lut1, lut4, wol3 and wol5 an Elemental killed by the player is no longer on the pile; on mcc4 the two
  stand-ins are not. A mission whose only kills were these offers no pile.
- What a career buys, starts with and is awarded is authored by name in the definitions (the stores' Mechs, the
  start definitions' Mechs, the Kodiak on `out` mission 3) and all are Mechs (`salvage_gate`'s
  `every_mech_a_definition_puts_in_a_careers_hands_is_a_players_mech`).
- Not changed: a Mech's configuration flown on another Mech's chassis is still offered as that chassis's stock
  Mech (`big1scn1`'s Centurion configuration and `mcc7scn1`'s two UrbanMech configurations on an Atlas and an
  Orion, offered as an Atlas and an Orion), the pairing item 70 met in multiplayer.
- To put the earlier recovery back: drop the `a_players_mech` term from `candidate_allowed`.
