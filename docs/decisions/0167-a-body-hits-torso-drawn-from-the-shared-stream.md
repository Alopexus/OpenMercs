# ADR 0167: A body hit's torso is drawn from the shared stream

- Status: **Built**, 2026-11-06, unflown; `RULE` version 95 (one byte after
  93's; 94 is another lane's number), a placeholder. **A correction in both
  presets**: the original's rule where this project had a stand-in.
- **Amended** 2026-11-06 (round nine's vehicle-muzzles): `RULE` version
  95's **second byte**, the owner's answer to the carrier's weapons, **a
  departure in both presets**: a weapon whose muzzle hangs under a thrown
  part is destroyed with it. See *A thrown part takes the weapons whose
  muzzles hang under it*, below. 95 was released nowhere, so the answer
  took no number of its own.
- Found by round nine's vehicle-hits lane, on the owner's report: "SRM
  carriers on bet4scn1 ... are able to keep firing weapons that have been
  destroyed it seems. Also, the amount of damage that they can take before
  being destroyed seems inconsistent, perhaps not all hits are properly
  registering damage on vehicles?" (`FLIGHT_CHECKLIST_8.md`, item 8.)

## Context

A shot's location word is the struck part's section tag. Code 3, the
centre torso's, is the body: both builds' general damage dispatcher
(16-bit `0x10037B59`) resolves it over the three torsos with
`0x1005169C(3)` (`0x10037C61`-`0x10037CA6`, `0` left, `1` centre, `2`
right), one draw off the shared 127-entry table, after its opening
refusals (the damage master flag `[0x100AD36C]`, damage at or below zero,
a code outside `1..8`). Read 2026-11-06; `0x1005169C` is the table random
`mercs_sim::random::ClassicRandom::modulo` carries.

This project rolled it from a salt of the tick, written when the table's
contents were untraced (`MissionRuntime::resolve_impact`, *The location is
a labelled stand-in*). As written the roll is `(tick + ordinal) % 3` for a
direct hit and `(tick + effect + ordinal) % 3` for a splash: 31 and
1,000,003 are both 1 modulo 3. So **every shot landing on a tick of the
same residue modulo 3 goes to the same torso**. Every laser's and
autocannon's recycle is a multiple of three ticks (a medium laser's 90, a
large laser's 108, an AC/10's 45), and so is every SRM's and Streak's
spacing within a volley (45 or 60). Two of the sim's own tests had already
stepped round it (`a_shot_through_the_centre_torso_lights_one_wreck` fires
every seven ticks "so the torso cluster's roll ... visits the centre torso
instead of repeating one side").

On a vehicle it is the whole of the owner's second report. bet4's SRM
Carrier (`tankc`, `srm00std`) tags its body to the centre torso, its turret
to the right arm and its treads to the legs, and nothing to either side
torso; its Armored Scout (`tankb`, `lbt00std`) the same body. A body hit
the salt sends to a side torso empties it (13 points) and then lands on
nothing that can kill: a side torso's arm clears its own mark and takes
its arm, never the centre torso. The census
(`mercs-app` `vehicle_hits::a_fight_against_each_vehicle`; each vehicle of
bet4scn1 alone, shot from 15 m every 24 ticks from each of eight bearings,
the damage gate open; shots to kill per bearing, the same in both presets'
damage rules):

| Target, weapon | Salted roll (before 95) | Drawn (95) |
| --- | --- | --- |
| SRM Carrier, medium laser (5) | never in 400 at 7 bearings, 57 at one | 11 to 13 |
| SRM Carrier, SRM 6 missile (2, and its splash) | 1 to 3 at five, 67 at one, never in 400 at two | 7 to 19 |
| Armored Scout, medium laser | 65 to 76 at 7 bearings, 4 at one | 6 to 13 |
| Armored Scout, SRM 6 missile | 4 to 53 | 8 to 26 |

The carrier's 131 points of armour and structure took up to 400 shots
(2,000 points) without dying; the control at a cadence of 25 ticks, not a
multiple of three, killed it in 11 or 12 under the salted roll and 10
under the draw. A third scout, spawned inside a building, takes most
shots on the building in both (49 of its first shots end on the world).

## Decision

`Rules::torso_draw` (`TorsoDraw::{Salted, Drawn}`), **Drawn in both
columns**; `mercs_sim::torso_draw`, `MissionRuntime::torso_draw`:

- a direct hit's location word comes from `MissionRuntime::impact_code`
  (the struck part's code and the rear flag, as before); for code 3
  `MissionRuntime::body_roll` draws `random.modulo(3)` where the dispatcher
  draws it: after the beacon, before the damage, only with damage live and
  above zero;
- a splash's third call draws the same way, between the second call's
  dispatch and its own;
- `Salted` is the roll before, bit for bit (`torso_draw::salted_roll`),
  for every recording made before `RULE` version 95 and under
  `MERCS_TORSO_DRAW=salted`; it is `MissionRuntime`'s default, so every
  harness that sets no rule (the soak among them) flies as before.

One of the dispatcher's opening refusals is not read and has no
counterpart here: `0x10037B9D` asks `0x1002A7C1` (the friendly-actor test
the difficulty reads) of the struck object and refuses when it is not
friendly and the object's first word is 2 (`0x10037BB6`). Where that
refuses, the original draws nothing and this project draws.

The draw takes one more value off the shared stream for every body hit,
so every AI decision after the first body hit moves: a flight under 95 is
not comparable tick for tick with one before it. Nothing else changes: the
location codes, the facing, the shares and the cascade are as they were.

## What the torso draw does not change: the carrier's weapons

The owner's first report is the original's rule, not a fault, and was
asked of him (`notes/questions.md`, vehicle-hits; answered below). The
carrier's two SRM 6 are assigned to its left and right arm and its machine
gun to its head; only the right arm has a part (the turret), and **all
four of its authored fire origins (LT, RT, LA, RA) hang under the
turret**; it authors none for the head. When the right arm goes, the
turret is thrown and the right SRM 6 destroyed by the component sweep; the
left SRM 6 lives on, firing from where the turret was. Both builds do the
same: a thrown muzzle node is unlinked with its world matrix kept
(`0x1005AFF2`), so the original's shots leave from the point in the world
where the turret came off, not following the vehicle (read 2026-11-06).
This project's leave from the turret's place on the moving vehicle. A
weapon whose section no part is tagged to is reached by a splash and the
death alone.

**The machine gun never fires in the original** (read 2026-11-06 by
round nine's vehicle-muzzles, correcting the paragraph above as first
written, which had it firing on). A weapon's muzzle is its body location's
entry in the movement object's eight-entry array at `+0xD98`, written only
by the chassis's `POFO` arm (`0x100723EC`) and otherwise left at the
constructors' null; nothing copies another location's node, the mount, the
eye or the root into an empty entry. The weapon update loads the entry
before every fire call (`0x1006C1F5`-`0x1006C20A`), and the fire slot
(`0x1006C554` for every weapon record but the two AMS) returns 0 on a null
muzzle (`0x1006C573`) before the ammunition, the projectile, the sounds
and the heat; the update then ends the cycle (`0x1006C4DC`) and the weapon
recycles. TANKC authors no head origin, so its machine gun only ever
recycles. **This project fires it**, from the stand-in muzzle height on
the centre line (`muzzle_origin`'s fallback): 14 cycles in the first
2,000 ticks of `vehicle_hits::a_carrier_fights_on_after_its_turret` on
bet4's carrier and 186 in the 10,000 after its turret goes. That is a
divergence of its own, not the thrown muzzles' rule, and is asked of the
owner (`notes/questions.md`, vehicle-muzzles); nothing about it is built.
It is not the carrier's alone: over the 90 distinct AI loadouts
(`vehicle_hits::every_spawned_weapon_against_the_parts_that_carry_it`), 20
weapons on 9 loadouts sit in a location with no muzzle on a chassis that
authors some (bet1's and mcc4's scouts' small laser and SRM 4, three
helicopters' guns and launchers, two turrets' SRMs, tra2's Timber Wolf
turret's four lasers and gun, the carrier's gun), and 19 more on chassis
for which this project decodes no origin at all (the chassis census finds
eight, Centurion, Highlander, Trebuchet, Vindicator and Whitworth among
them, Mechs that surely fire in the original). That is a decoding gap, so
the first 20's "no muzzle" wants the archive's `POFO` records read
directly, and the binary's own read of the carrier confirmed, before
anything is built on it.

**Read 2026-11-07 (round ten's muzzle-census): not a decoding gap.** The
archive's 709 `POFO` records in 115 resources, read raw, agree with the
decode record by record, and the 8-bit archive's are the same. Five of
the eight were the census looking up the catalogue's full stem
(`centurion`) where the resource is `CENTURIO` (the game truncates to
eight and decodes all eight origins); `riever` is the aerospace row,
resource `REIVER`; `DUMBFUCK` and `VEHICLEI` really author none, and the
19 weapons are theirs. The first 20 are confirmed, and both builds' fire
slot refuses a null muzzle the same way. The census, the table and a
recommendation: [weapons without a muzzle](../behavior/weapons-without-a-muzzle.md).

## A thrown part takes the weapons whose muzzles hang under it

**The owner's answer** (2026-11-06, in the session, to the question
above): "weapons mounted under a part that's been shot off are destroyed
with it, under both presets". `RULE` version 95's second byte,
`Rules::thrown_muzzles` (`ThrownMuzzles::{FireOn, Destroyed}`),
**Destroyed in both columns**; `mercs_sim::thrown_muzzles`,
`MissionRuntime::thrown_muzzles`:

- when a section's own throw comes (the handler throws for the arms, the
  legs, the centre torso and a head that kills; a side torso throws through
  its arm), every live weapon whose fire location's muzzle node is in that
  throw, or hangs under a node in it, is destroyed **as a weapon in a
  destroyed section is**: its slot's destroyed flag (the firing path's one
  test, and the Enhanced target card's lost flag), counted in
  `weapons_destroyed`, its code taken off every critical list (an empty
  assignment's zero kept), and nothing said (the component sweep's forced
  path names nothing). A section lost at launch takes them too;
- which throws carry which muzzle is `ChassisModel::muzzle_carriers`, per
  fire location a bit for each section whose `section_part_throws` lists
  the muzzle node or one of its ancestors; mercs-session's `configure`
  gives it to every placed actor (`MissionRuntime::muzzle_carriers`) and
  every pilot (`Pilot::muzzle_carriers`);
- a weapon whose location authors no muzzle (the carrier's machine gun)
  has nothing to carry and is untouched; **under `RULE` 97 (ADR 0177,
  2026-11-07) it borrows its side pair's muzzle or the aim node, and goes
  when that muzzle's part is thrown**, so the carrier's machine gun (on the
  turret's aim node) now goes with the turret;
- `FireOn` is both builds' rule, for every recording made before 95 and
  under `MERCS_THROWN_MUZZLES=fire`; it is `MissionRuntime`'s default, so
  every harness that sets no rule (the soak among them) flies as before. A
  career saved before 95 takes the destruction (it parts nothing).

95 was released nowhere (it rides only the round's candidate
`fleet/cand-r10`), so the answer is a second byte of it rather than a new
number; 96 is the ballistics pass's. A recording made on the candidate at
95 with one byte no longer decodes; none is kept.

### Evidence

**Who it touches** (`mercs-app` `vehicle_hits::every_chassis_muzzle_against_the_throws_that_carry_it`
and `::every_spawned_weapon_against_the_parts_that_carry_it`, archive-backed).
Over the shell catalogue's 70 chassis stems and every chassis the 108
scenes spawn, 87 chassis author 613 fire origins (88 and 621 once the
catalogue's stems are truncated as the game truncates them, 2026-11-07:
the Highlander, which no scene spawns); **3 are carried by an
arm's or a leg's throw that is not their own location's, all three the
carrier's** (LT, RT and LA under the right arm's turret). No Mech's muzzle
hangs under another section's arm or leg, so no Mech, whatever a player
mounts, changes. Over the 90 distinct AI loadouts (414 weapons) the one
weapon so mounted is the carrier's left SRM 6 (bet3's and bet4's
`srm00std`); its LT and RT muzzles carry no weapon in that loadout. The
loadout census checks `muzzle_carriers` against its own walk of each
muzzle's ancestry and agrees on every weapon.

**What changes for the carrier**: the left SRM 6 goes with the turret,
alongside the right; the machine gun (no muzzle) stays until the death.

**A carrier fights on after its turret**
(`vehicle_hits::a_carrier_fights_on_after_its_turret`; the player 50 m off
and unharmed so the carrier wakes and fires; after 2,000 ticks the turret
alone shot off from above, a medium laser every 25 ticks, 3 shots; then
10,000 ticks with no shot). Cycles a weapon opened after the throw, by
column, the left SRM 6's (whose muzzle went with the turret):

| Scene, carrier | Classic, fire on | Enhanced, fire on | Classic, destroyed | Enhanced, destroyed |
| --- | --- | --- | --- | --- |
| bet4, AI 3 | 4 | 4 | **0** | **0** |
| bet3, AI 1 (dies at 5,187-7,695) | 1 | 1 | **0** | **0** |
| bet3, AI 2 (dies at 3,540-3,646) | 0 | 0 | 0 | 0 |
| bet3, AI 3 | 3 | 1 | **0** | **0** |

bet3's first two carriers die after the throw to fire that is not the
player's (he fires nothing after it); the fight after the throw is not the
same fight in the two rules, and they die earlier under the destruction
(AI 1 at 6,590 in Classic and 5,187 in Enhanced against 7,695; AI 2 at
3,540 against 3,646). Under the destruction every carrier ends with both
SRM 6 destroyed at the throw; under firing on, the left one's lives until the death. The machine
gun fires in every column (14 cycles before the throw on bet4, 186 after),
which is the divergence above.

**Shots to kill unchanged** (`vehicle_hits::a_fight_against_each_vehicle`,
`VEHICLE_HITS_CHASSIS=tankc`; 15 m, a shot every 24 ticks, eight
bearings, the torso drawn in every column): on bet4's carrier, medium
laser 11 to 13 and SRM 6 7 to 19, the same at every bearing with the
muzzles firing on and destroyed, in both presets' damage rules; with the
player on the bearing (`VEHICLE_HITS_ENGAGE=1`) bet4's 2 to 9 (laser) and
7 to 33 (SRM), bet3's three carriers 6 to 18 and 4 to 32, again the same
in all four columns. The rule moves a weapon's state, not the damage: the
code it takes off the left arm's list is one the death, a splash or the
arm's own loss would have swept. One weapon changes when it goes: at
bet4's 180-degree bearing (engaged, laser) the left SRM 6 is destroyed
after shot 6 with the turret rather than after shot 7 with the death. No
destroyed weapon changed state after its destruction in any trial.

**Single player does not move**: `lane-sp-check.sh` at `5774443f`, 11 of
11 replays matched every checkpoint and the soak's fingerprint
`0x59a0704d2ca632d2` unchanged (recorded before 95, or no rule set).

## Consequences

- Body hits spread over the three torsos at every cadence, as the
  original's do; a vehicle (or a Mech) under steady fire from one range is
  no longer held on one side torso.
- The 11 standard replays and the soak are unmoved (recorded before 95, or
  no rule set).
- A career saved before 95 takes the draw (it parts nothing).
- The carrier loses its left SRM 6 with its turret in both presets; no Mech
  and no other spawned loadout changes. A career saved before 95 takes the
  destruction; a recording from before it fires on.
