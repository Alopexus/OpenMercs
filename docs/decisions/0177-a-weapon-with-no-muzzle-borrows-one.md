# ADR 0177: A weapon with no muzzle borrows one

- Status: **Built**, 2026-11-07, unflown; `RULE` version 97 (after the
  balance pass's 96), **a correction in both presets**: the owner reads an
  unassigned muzzle as a bug in the original.
- Round eleven's lane muzzle-rule, on round ten's census
  (`docs/behavior/weapons-without-a-muzzle.md`, lane muzzle-census) and the
  owner's answers: "lack of assignment is more than likely a bug in the
  original if they weren't firing and should be resolved", and to "give
  each a muzzle by one rule (its own location's, else its side pair's,
  else the aim node), both presets, under a RULE of its own (97)?",
  **"Yes."**

## Context

Both original builds keep eight muzzle nodes per actor, one per body
location, filled from the chassis's `POFO` records; a weapon reads the entry
for its slot's location and the fire method returns before anything else
when it is null (16-bit `0x1006C56D`, 8-bit `0x10060BED`). Nothing copies
another node into an empty entry. So **39 weapons on 14 AI loadouts never
fire in the original**: 20 in a location whose chassis authors muzzles
elsewhere (the vehicles', helicopters' and turrets' models author them for
their guns only) and 19 on the two chassis that author none (`DUMBFUCK`,
`VEHICLEI`). The census found no decoding gap.

This project has fired all 39 from a stand-in: `StandIns::muzzle_height`
(800 units) over the actor's position, on its centre line, well above a
tank's hull, so these guns fired over cover their own barrels would hit.

## Decision

**One rule over the chassis's own nodes, in both presets**
(`mercs_sim::missing_muzzles`, `MissingMuzzles::{StandIn, Borrowed}`,
`MissionRuntime::missing_muzzles`). A weapon fires from:

1. **its own location's** authored muzzle, as ever;
2. else **its side pair's**: the left torso and the left arm for each other,
   the right torso and the right arm (`missing_muzzles::side_pair`), the
   pairing the original's own `MEK` join makes when it fires a leg weapon
   from its side torso. A convention: on 20 of 63 Mechs the side torsos'
   origins sit the other way round, and none of the locations it serves
   tags a part that would say;
3. else **the aim node** (`EYEO`), on the centre line, the node every
   shot's direction is already read off; all eight chassis of the 14
   loadouts author one;
4. else the stand-in, which no shipped AI loadout reaches. A mount whose
   location did not resolve keeps the stand-in too.

`FireOrigins::muzzle_source` names the source (`MuzzleSource::{Own,
SidePair, AimNode, StandIn}`) and `FireOrigins::source_offset` composes it:
a borrowed location's muzzle with that location's skeleton (its torso or
mount pan and tilt, its elevation), the aim node as `FireOrigins::aim_offset`
does. Then the body's own pitch, as every muzzle takes it.

**A function of the weapon's location and of what the chassis authors,
never of what is left of it.** Lane mek-join (the original's last-match
`MEK` join, leg weapons from the side torso) changes a weapon's location
after this lands, and the rule follows the location it is given.

**`StandIn`** is the rule before 97: every recording made before it, the
runtime's default (so every harness and the soak fly it), and the control
lever `MERCS_MISSING_MUZZLES=stand-in`. **`Borrowed`** is both presets'
column.

### With `RULE` 95's second column (ADR 0167)

A weapon goes with a thrown part when the muzzle **it fires from** hangs
under the throw:

- a weapon whose own muzzle is thrown keeps that muzzle as its source, so
  the fallback never brings it back: it is destroyed with the part under
  95's second column, and fires on from where the part was under both
  builds' rule, as before;
- a weapon that borrows its side pair's muzzle goes when that location's
  muzzle is thrown, and one that borrows the aim node goes when the aim
  node is: `ChassisModel::aim_node_carriers` reads the aim node's carriers
  as `muzzle_carriers` reads a location's, and
  `mercs_sim::thrown_muzzles::MuzzleCarriers` holds them as a ninth entry
  (`missing_muzzles::AIM_NODE`); mercs-session's `assembly::carriers_of`
  fills the nine for every placed actor and pilot;
- under the stand-in nothing carries the muzzle, as before.

So the SRM Carrier's machine gun, on the turret's aim node, now goes with
the turret as its two SRM 6 do (ADR 0167 said it was untouched: it had no
muzzle to carry).

### The net game

The server fires these shots in its own `MissionRuntime` (`muzzle_origin`);
the client's prediction fires the player's own the same way; the client's
copy draws and hears another's shot from `MissionRuntime::posed_muzzle`.
`posed_muzzle` had its own copy of the composition; it now calls the same
`muzzle_offset` as the firing site, so the three take one muzzle by one
rule. The rule reaches each through the match's ruleset
(`mercs_session::net_game::MatchSettings::rules`, from the launch the
server hands every player; a lever does not reach a net game), so **the
wire's shape is unchanged and the protocol stays 22**: the ruleset's bytes
are versioned by `RULESET_VERSION`, and a client and server of one build
agree, as they must already for every rule.

### `RULE` 97

`Rules::missing_muzzles` (`ruleset::MissingMuzzles::{StandIn, Borrowed}`),
**Borrowed in both columns**; one byte at version 97, after 95's two (96
appends none): 0 the stand-in, 1 borrowed. A career saved before 97 takes
the rule (it parts nothing); a recording before 97 replays the stand-in.
`FlightRules::missing_muzzles`, set on the runtime by mercs-session's
assembly; the shell's overrides; the lever `MERCS_MISSING_MUZZLES=stand-in`
(or `standin`, `original`, `classic`, `off`; `borrowed`, `borrow`, `on` the
rule), which makes a flight Custom; `preset_restart`; the standard run's
old-rule sets take the stand-in. The save fixture's fingerprint moves to
`0x86f3_32d8_37df_f22e`; the client's recording fixtures truncate one byte
more and the mesa and pace positions read one further from the end;
`appended_since` 97 => 1; the footing's distance 53 from 97.

## Evidence

- `mercs-sim`: `missing_muzzles`' unit tests (the pairs, the order, the
  rule before 97 leaving every hole to the stand-in, a mount with no
  location); `mission_runtime`'s
  `a_weapon_with_no_muzzle_borrows_its_side_pairs` and
  `a_weapon_with_no_side_pair_borrows_the_aim_node` (the shot's height in
  flight, the stand-in's as the control),
  `the_posed_muzzle_borrows_as_the_firing_site_does` (the copy's muzzle
  under both rules), and `a_borrowed_muzzle_takes_its_weapon_with_the_part`
  (95's second column against 97, all four columns);
  `thrown_muzzles::the_aim_nodes_carriers_follow_the_eight`.
- `mercs-app` `vehicle_hits::every_weapon_without_a_muzzle_and_the_muzzle_the_rule_gives_it`
  (archive-backed, over the 108 mission scenes): **39 weapons on 14 of the
  90 distinct AI loadouts, 11 take their side pair's muzzle and 28 the aim
  node, none the stand-in; under the control every one the stand-in's.**
  Each with where its muzzle sits and the throws that take it:
  `docs/behavior/weapons-without-a-muzzle.md`, *The rule as built*. The
  chassis throw census (`every_chassis_muzzle_against_the_throws_that_carry_it`)
  is unchanged at 88 chassis, 621 origins and the carrier's 3 (it reads
  authored muzzles).

## Consequences

- The 39 weapons fire from their side pair's muzzle or the aim node in both
  presets, so a low vehicle's shot leaves its own guns' height rather than
  800 units up; what they clear and where they strike moves. No loadout
  gains or loses damage against this project before (all 39 fired already).
- The SRM Carrier's machine gun goes with the turret; the scouts' side-torso
  weapons go with the gun on their side; the Timber Wolf turret's arm lasers
  with its side torsos' guns.
- The 11 standard replays and the soak are unmoved (recorded before 97, or
  no rule set).
