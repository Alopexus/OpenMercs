# Weapons without a muzzle

Status: **confirmed from the archive and both simulation builds** (round
ten's muzzle-census, 2026-11-07). **The recommendation is built** (round
eleven's muzzle-rule, the owner's "Yes."): `RULE` version 97, both presets,
ADR 0177, `mercs_sim::missing_muzzles`; see *The rule as built*, below.

## The answer first

- **39 weapons on 14 AI loadouts never fire in the original**, in either
  build: 20 sit in a body location whose chassis authors muzzles elsewhere
  but not there, and 19 sit on two chassis (`VEHICLEI`, `DUMBFUCK`) that
  author no muzzle at all. This project fired all 39 from the stand-in
  muzzle (800 units above the actor's position, on its centre line), in
  both presets, until `RULE` 97 gave each its side pair's muzzle or the aim
  node.
- **This project's decode is complete.** Read raw, the archive's 2,568
  `BWD` resources hold 709 `POFO` records in 115 resources, and the decode
  (`ChassisModel::fire_origin_nodes`) agrees with every one. The 8-bit
  archive's records are identical, resource by resource.
- **The "eight chassis with no decoded origins" were the census's own
  lookup, not the decode.** Five (Centurion, Trebuchet, Vindicator,
  Whitworth, Highlander) were looked up by the shell catalogue's full stem
  (`centurion`) where the archive's resource names are eight characters
  (`CENTURIO`); the game truncates the stem (`mercs_session::launch::chassis_of`)
  and decodes all eight origins of each. Four of the five were already in
  the census a second time under their eight-character names. One
  (`riever`) is the catalogue row of the aerospace loadout `aro`, which no
  player buys and whose resource is spelt `REIVER` (six origins). The last
  two, `DUMBFUCK` and `VEHICLEI`, really author no `POFO`.
- **The pattern is the vehicles' models, not the builds.** Every one of the
  20 sits on a vehicle, helicopter or turret whose model authors muzzles
  only for its guns (the arms, or on `TURRETI` the side torsos), carrying a
  loadout that puts weapons in the head, the centre torso or the other pair.
  No location is mapped differently by either build for these weapons, no
  slot index runs past the eight entries, and no shipped `POFO` names a key
  that fails to resolve.

## What both builds do with an empty muzzle

Read in the 16-bit `mercsw.dll` and the unpacked 8-bit `MERCSW.DLL`
(research agent, then the load-bearing instructions re-read by hand). Every
step is the same in both builds.

| Step | 16-bit | 8-bit | What it does |
| --- | --- | --- | --- |
| `POFO` arm | `0x10072341` | `0x10064CA9` | reads the `i16` key at `+0x08`, rebases it by the namespace in force, resolves it (the resolver keeps the last match and returns -1 when none), fetches the node (null for an index out of range), and skips the store on -1 or a null node |
| store | `0x100723EC` | `0x10064CFA` | `array[location] = node` on the movement object's eight entries at `+0xD98`; the location is the `i16` at `+0x0A`, unchecked; a later record for the same location overwrites |
| constructors | `0x1001D830`, `0x1003BC50`, `0x10058EE4` | `0x10014C05`, `0x1002B3CA`, `0x10042705` | null all eight entries |
| a weapon's location | `0x10030A0C`-`0x10030A48` | `0x10022D91`-`0x10022DAD` | the `MEK` join: every location's twelve codes scanned with no break, so the **last** location holding the code wins; a weapon found in the left leg is stored as the left torso (6 to 1), the right leg as the right torso (7 to 3) |
| weapon update | `0x1006C1F8`-`0x1006C20A` | `0x1006097D`-`0x1006098B` | `muzzle = array[slot location]`, unchecked, onto the actor, then the record's fire method |
| fire method | `0x1006C554`, null test `0x1006C56D`, returns 0 at `0x1006C573` | `0x10060BD0`, null test `0x10060BED`, returns 0 at `0x10061006` | returns before anything else when the muzzle is null |
| AMS fire | `0x1000CE3F`, returns 0 at `0x1000CE72` | `0x10008D90`, returns 0 at `0x10008F05` | the same test |

**What a null muzzle costs.** The volley's start has already run when the
fire method refuses: the slot is in its firing state with the record's shot
count loaded, the target's dodge roll (`0x10064F91`) has run, and a guided
weapon has copied its lock. Nothing else happens: no ammunition, no
projectile, neither fire sound, no heat, no shot counted, no weapon flash.
The update then clears the trigger latch and the shot count
(`0x1006C4DC`, 8-bit `0x10060B27`); next tick the weapon goes to recycling
(`0x1006C518`, 8-bit `0x10060B70`), waits its full recycle, comes ready and
fails the same way on the next pull. A held trigger re-enters the trigger
handler while the weapon recycles and plays sound `0x15D` once
(`0x1006C00A`); whether that is heard from an AI actor was not checked.

**No fallback, searched three ways in each build**: every memory operand
with a displacement in `0xD98`-`0xDB7` over a resyncing index of the whole
of `.text`, every immediate in that range, and the code between the array
read and the fire call. Nothing copies the mount, the aim node (`+0x44`),
the root or another location's node into an empty entry. The only other
reader of the array is the jump-jet helper (`0x10032ADC`), which reads
entries 6 and 7 for effect `0x19`.

## The archive's muzzle records

The 50 resources with a `POFO` that do not author all eight (every
Mech-shaped chassis authors all eight; `+` authored):

| Resources | HD | LT | CT | RT | LA | RA | LL | RL |
| --- | :-: | :-: | :-: | :-: | :-: | :-: | :-: | :-: |
| `AEROMESA`, `AIRCRFTB`/`C`/`Q`/`X`/`Y`/`Z`, `BUILDING`, `CHIPPEWA`/`B`, `REIVER`, `SHILONE`/`A`, `SHOLAGAR`, `SLAYER`, `SPACCFT1`, `STINGRAY`/`B`, `STUKA`, `THRUSH` | + | + | + | + | + | + | | |
| `AIRCRF1D`, `AIRCRFTA`/`D`/`E`/`F`/`G`/`H`, `DUMBTURT`, `TANKA`, `TANKB`, `TURRETA`/`B`/`D`/`F`/`J`, `VEHICLEG` | | | | | + | + | | |
| `TANKC`, `TANKE`, `TURRETG` | | + | | + | + | + | | |
| `TURRETE` | | + | + | + | + | + | | |
| `SAMSITE`, `SUBA`/`B`/`D`, `TANKG`, `TURRETI` | | + | | + | | | | |
| `TURRETC`, `TURRETH` | | | | | + | | | |
| `SAVANNA` | | | | + | | | | |
| `PEGASUS` | | + | | + | + | | + | + |

`VEHICLEA` to `F`, `H` and `I` and `DUMBFUCK` author none. Every authored
`POFO` names a `DUMMY` placement of its own resource, which the model
authors once per detail level (five, four or one times).

## The 39 weapons

Over the 108 mission scenes, 90 distinct AI loadouts
(`mercs-app` `vehicle_hits::every_weapon_without_a_muzzle_and_its_nearest`).
"Per minute" is the weapon's sustained damage with every cycle fired,
ammunition and heat aside: projectiles per cycle times damage per
projectile, over the recycle plus the cadence per projectile, at 181 ticks
a second. "Proposed" is the recommendation below.

| Loadout (actors, scenes) | Weapon @ location | Authored muzzles | Nearest authored | Proposed | Per minute |
| --- | --- | --- | --- | --- | ---: |
| `TANKC` `srm00std` SRM Carrier (8: bet3, bet4, bet5, mcc7) | MG @ HD | LT RT LA RA, all under the turret | RT, 319 from the aim node | aim node (`KC1TURRT`) | 494 |
| `TANKB` `lbt00std` Armored Scout (8: bet1, bet2, bet4) | small laser @ RT | LA RA | LA, 784 from the aim node | RA | 247 |
| | SRM 4 @ LT | | | LA | 60 |
| `TANKA` `lbt00std` (3: mcc4, mcc5, mcc7) | small laser @ RT | LA RA | RA, 203 | RA | 247 |
| | SRM 4 @ LT | | | LA | 60 |
| `AIRCRFTA` `chp00std` helicopter (5: bet1, bet2, bet5) | MG @ CT, twice | LA RA | LA, 1,481 from the body's centre | aim node | 494 each |
| `AIRCRFTA` `cen00std` (4: iva2, iva4) | LRM 10 @ RT | LA RA | LA, 168 from the aim node | RA | 48 |
| | medium laser @ CT, twice | | LA, 1,481 | aim node | 362 each |
| `AIRCRFTA` `aro00std` (2: sur1) | medium laser @ HD | LA RA | LA, 168 | aim node | 362 |
| | LRM 10 @ LT | | | LA | 48 |
| | LRM 10 @ RT | | | RA | 48 |
| `TURRETB` `cmd00std` (6: mcc2) | SRM 6 @ CT | LA RA | RA, 1,006 from the base's centre | aim node | 72 |
| `TURRETB` `pnt00std` (2: iva1) | SRM 4 @ CT | LA RA | RA, 1,006 | aim node | 60 |
| `TURRETI` `tbr00std` Timber Wolf turret (1: tra2) | ER large laser @ LA | LT RT | LT, 600 from the aim node | LT | 646 |
| | ER large laser @ RA | | LT, 600 | RT | 646 |
| | ER medium laser @ LA | | | LT | 507 |
| | ER medium laser @ RA | | | RT | 507 |
| | MG @ CT | | RT, 504 from the body's centre | aim node (`TI1MOUNT`) | 494 |
| `DUMBFUCK` `tur00drp` (16: lut1, med1, sig2, spa3, wol1) | ER PPC @ LA and @ RA; two pulse lasers @ LA and two @ RA; LRM 20 @ LA and @ RA | none | none | aim node (`DF1_MAIN`) | 6,111 together |
| `VEHICLEI` `urb00std` (4: iva2, iva4) | AC/10 @ LA; small laser @ RA | none | none | aim node (`VI1WINSH`) | 2,186 together |
| `VEHICLEI` `lbt00std` (2: mcc4) | small laser @ RT; medium laser @ LA; SRM 4 @ LT | none | none | aim node | 669 together |
| `VEHICLEI` `peg00std` (1: sig2) | SRM 6 @ LT and @ RT; medium laser @ LA | none | none | aim node | 506 together |
| `VEHICLEI` `asa00std` (1: mcc1) | medium laser @ LA; SRM 2 @ RT; LRM 5 @ LT | none | none | aim node | 431 together |

"Nearest" is measured from the centre of the parts the location's `OBJL`
tags name, or from the aim node (`EYEO`) when the location tags no part,
and it is a poor guide on the centre line: a vehicle's two gun muzzles sit
either side of it at the same distance, and which one is "nearest" is a
rounding. Every one of the 14 loadouts' eight chassis authors an aim node.

None of the 39 sits in a leg, so the leg remap above moves none of them;
across the spawned loadouts no weapon sits in a leg at all.

## Recommendation

**Give each weapon a muzzle, in both presets** (the owner's reading: an
unassigned muzzle is a bug in the original), by one rule over the authored
nodes, in this order:

1. **its own location's `POFO`**, as now;
2. **the side pair by the record's order**: left torso and left arm for each
   other (1 and 4), right torso and right arm (3 and 5), the same pairing
   the original's own `MEK` join makes when it fires a leg weapon from its
   side torso. This covers the scouts' SRM 4 and small laser, the
   helicopter's side LRM 10s and the Timber Wolf turret's four lasers. It
   is a convention, not a measurement of which side a node is on: on 20 of
   63 Mechs the two side torsos' origins sit the other way round
   (`bwd-model-states.md`), and none of these locations tags a part that
   would say;
3. **the aim node** (`EYEO`) for the head and the centre torso, and for a
   chassis that authors no `POFO`: it is on the centre line, it is the node
   every shot's direction already comes from, and all eight chassis of the
   14 loadouts author one;
4. the stand-in, only if none of these exists (no shipped AI loadout).

Against the alternatives: the **nearest authored muzzle** is a coin toss on
the centre line and sends `TANKA`'s left-torso SRM 4 out of the right
gun; the **location's own part's centre** fails for 13 of the 20, whose
location tags no part (the carrier's head, the scouts' side torsos, the
helicopter's head and side torsos, the Timber Wolf turret's arms), and puts
the rest inside the hull; the **location's parent node** is not defined for
a location, only for a node. A correction is a projectile origin, so it is
on the simulation's path and wants a `RULE` of its own (not taken here).

**What it changes in play.** Against this project today, **no loadout
gains or loses damage**: all 39 already fire, from the stand-in. What moves
is where their shots leave from, so what a low vehicle's shot clears and
where it strikes: the stand-in is 800 units above the actor's position, well
above a tank's hull (the scouts' aim nodes are 300 and 550 up in the
chassis's frame)
and on the centre line, so today these guns fire over cover the vehicle's
own barrels would hit. Against the original, every one of these loadouts
gains the weapons listed, per actor: `DUMBFUCK`'s eight guns 6,111 a minute
(16 actors in five scenes), the `VEHICLEI` loadouts 431 to 2,186, the Timber
Wolf turret 2,800, the helicopters 458 to 987, the carrier 494, the scouts
307, the two `TURRETB` loadouts 60 and 72.

**Interaction with `RULE` 95's second byte** (a weapon whose muzzle hangs
under a thrown part goes with it): reassigned muzzles inherit their node's
carriers. The carrier's machine gun on the turret's aim node would go with
the turret, as its two SRM 6 now do; the scouts' side-torso weapons would go
with the gun on the same side. The throw census
(`vehicle_hits::every_chassis_muzzle_against_the_throws_that_carry_it`) is
the check to rerun with the rule.

## The rule as built

`RULE` version 97 (ADR 0177), `MissingMuzzles::Borrowed` in both presets'
columns, the recommendation's four steps exactly: `FireOrigins::muzzle_source`
names the muzzle (`Own`, `SidePair`, `AimNode`, `StandIn`) from the weapon's
location and what the chassis authors, and `FireOrigins::source_offset`
composes it. One resolver serves the firing site and a net game's copy
(`posed_muzzle`). A weapon that borrows a muzzle goes with that muzzle's
part under `RULE` 95's second column, the aim node's carriers kept as a
ninth entry of `MuzzleCarriers`. `StandIn` is the rule before 97, every
recording before it and `MERCS_MISSING_MUZZLES=stand-in`.

The census with the rule
(`vehicle_hits::every_weapon_without_a_muzzle_and_the_muzzle_the_rule_gives_it`):
**39 weapons on 14 of the 90 distinct AI loadouts; 11 take their side
pair's muzzle, 28 the aim node; none is left to the stand-in, and under the
control every one is the stand-in's.** Where each muzzle sits, in the
chassis's frame at rest off the actor's position (the stand-in is
`(0, 800, 0)`), and the throws that take it under `RULE` 95's second
column:

| Loadout | Weapon @ location: muzzle, where | Goes with the throw of |
| --- | --- | --- |
| `TANKC` `srm00std` | MG @ HD: aim node, (-38, 420, -280) | CT, RA (the turret) |
| `TANKB` `lbt00std` | small laser @ RT: RA, (-160, 600, 75); SRM 4 @ LT: LA, (-390, 600, 75) | CT and its own arm |
| `TANKA` `lbt00std` | small laser @ RT: RA, (-45, 496, -100); SRM 4 @ LT: LA, (0, 343, 1299) | HD, CT; the SRM 4's LA too |
| `AIRCRFTA` `chp00std` | MG @ CT, twice: aim node, (0, 9980, 758) | CT |
| `AIRCRFTA` `cen00std` | LRM 10 @ RT: RA, (169, 9980, 790); medium laser @ CT, twice: aim node | CT |
| `AIRCRFTA` `aro00std` | medium laser @ HD: aim node; LRM 10 @ LT: LA, (-165, 9980, 790); @ RT: RA | CT |
| `TURRETB` `cmd00std`, `pnt00std` | SRM 6 / SRM 4 @ CT: aim node, (0, 333, -140) | HD, CT |
| `TURRETI` `tbr00std` | ER large and ER medium lasers @ LA: LT, (-72, 339, 518); @ RA: RT, (75, 339, 518); MG @ CT: aim node, (-1, 245, -70) | CT |
| `VEHICLEI` (four loadouts, 11 weapons) | every one: aim node, (0, 383, 246) | HD, CT |
| `DUMBFUCK` `tur00drp` | eight weapons: aim node, (0, 0, 0) | CT |

The helicopter's muzzles are 9,980 up because its model's frame is (its own
two guns' are too). **`DUMBFUCK`'s aim node is its model's origin**, the one
flat triangle at height 0: it is the "Boom", the invisible anchor of a
scripted nuke, found powered down (`docs/behavior/actor-collision.md`), so
its weapons are not likely to be seen firing under either rule; under the
rule they would leave its base. Not checked further.

## Corrections this read makes elsewhere

- `docs/formats/mek.md`, *A weapon's body location is the join*: the scan has
  no break in either build, so the **last** location holding the code wins,
  not the first; for the three ambiguous weapons (two on the Naga Prime, one
  on the `CPLT-C3`) that is the arm, not the torso. And a leg weapon fires
  from its side torso. Both noted there. The game follows both under
  `RULE` 98 (round eleven's mek-join, ADR 0178): five weapons move, the
  Naga Prime's two Arrow IVs and the `CPLT-C3`'s one to the arm, the
  ASN-101 Assassin's two leg lasers to the side torsos; none of them is one
  of the 39 above.
- `docs/formats/bwd-model-states.md`: the eight-entry array has a second
  reader, the jump-jet helper's entries 6 and 7.
- ADR 0167's amendment and `non-mech-movement-classes.md`, *Where this
  project stands*: the 19 weapons are on chassis that author none, not a
  decoding gap, and the chassis census is 88 chassis and 621 origins once
  the catalogue's stems are truncated as the game truncates them.

## Evidence

- `mercs-app` `vehicle_hits::every_authored_muzzle_record_against_the_decode`:
  the raw `POFO` pass against the decode, 115 resources, 709 records, no
  disagreement.
- `vehicle_hits::every_weapon_without_a_muzzle_and_its_nearest`: the table
  above.
- `vehicle_hits::every_chassis_muzzle_against_the_throws_that_carry_it`: 88
  chassis, 621 origins, the carrier's three stranded origins as before.
- A scratch Python walk of both archives (PRJ directory, `BWD` chunks,
  `POFO`/`EYEO`/`OBJL`, sharing no code with the crates) and the instruction
  reads above; listings and scripts stay local, per the research protocol.
