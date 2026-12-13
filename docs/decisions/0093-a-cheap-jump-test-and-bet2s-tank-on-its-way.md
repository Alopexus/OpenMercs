# ADR 0093: A cheap test keeps an AI jump out of a narrow gap; bet2's friendly tank on its way, its armour doubled

- Status: **Built**, 2026-10-23, wave 5's stage 12 lane R15; unflown. The
  number is a placeholder until integration, as is **`RULE` version 66**
  (a third value of 62's byte, and two bytes appended after D10's 65, its
  one byte after R14's 64). **Both presets**
  for all three rules. Section 8 (R15t, stage 13) adds bet2's three LBTs
  never fleeing, **`RULE` version 72** (a placeholder; one byte after
  R19's 71), both presets. Section 9 (R15u, stage 13) mends the tank's
  silent turret: **`RULE` version 75** (a placeholder; a fourth value of
  66's drive byte, nothing appended), both presets.
- The owner's answers to stage 11 (design review notes,
  "2026-10-23, night"): Q7, the jump rule, "A cheaper version is
  preferable. The math can be crude, as long as it gets the job done, we
  don't need a complex predicition for this."; Q6c, bet2's tank, "on bet2
  I'm unable to get to that friendly tank in time before it's destroyed by
  the 3 hostile vehicles around it. It might need to be either made a bit
  tougher (double armour?) or it needs to get moving towards Nav Alpha
  (which is a real nav point in that mission, at least from the player's
  perspective and so the tank should be able to use it too)", and asked
  "drive it to Nav Alpha, or double its armour?": "Both."
- Amends [ADR 0086](0086-a-start-inside-any-geometry-begins-clear-of-it-out-in-the-road.md)
  section 8 (R12's forecast stays, for recordings at 62 to 65 and
  `MERCS_AI_JUMP=exact`). Reads [command computer](../behavior/command-computer.md)
  ("Go-direct at a marker the mission authors unused") and
  [articulated controls and jump jets](../behavior/articulated-controls-and-jump-jets.md)
  ("An AI jump kept out of a narrow gap").

## 1. The jump rule's cost, and a cheap test

R12's rule forecast each directional jet write by stepping the actor's own
movement update up to 543 ticks, under the asked jet, no jet and the
opposite one, to read where it comes down; R12r counted about 0.3 ms per
jumping AI per tick in a city. **The cheap test** (`JumpLanding::Probed`,
`mercs_sim::jump_landing::steer_probed`) steps nothing. Each jet's landing
is read off one straight line: the body's velocity in plan plus the jet's
top speed (where its drag meets its thrust: the movement capacity on the
planet's gravity `x 0.015625 x 2.5`, the recovered drag's balance) on the
jet's heading, carried two seconds (`PROBE_TICKS`); one ray along it at
the body's height finds the first building face, where it comes down at
the face's foot (half its radius short, as the forecast drops it), else at
the line's end. The gap there is read by the forecast's own probes
(`narrow`: four axes at its centre and a radius each side, against its turn
width), against only the boxes within reach (`near_boxes`), and the same
fall-backs follow: straight up, then the opposite jet, else the jet asked.

**Measured against the forecast**, every write asked both ways (the probe
latched, the forecast asked of the same write and counted, never
latched; `stats::set_shadow`):

| | writes | forecasts / landings | movement steps | rays | ray-box tests | verdicts differing |
|---|---:|---:|---:|---:|---:|---:|
| corpus, forecast | 15,146 | 6,630 | 3,395,392 | 175,293 | 16,326,216 | - |
| corpus, probe | 15,146 | 5,930 | 0 | 135,745 | 388,100 | **0 of 15,146** |
| his stage 10 bet3, forecast | 871 | 1,273 | 405,225 | 28,700 | 4,218,900 | - |
| his stage 10 bet3, probe | 1,885 | 2,423 | 0 | 59,246 | 287,748 | 139 of 1,885 |
| his three stage 11 bet3, forecast | 1,753 | 1,753 | 636,360 | 58,409 | 8,586,123 | - |
| his three stage 11 bet3, probe | 1,753 | 1,753 | 0 | 54,375 | 346,621 | **0 of 1,753** |

The corpus is `start_inside::every_ai_jump_s_landing` (108 scenes idle
three minutes; 15 scenes jump; 62 jumps landed, none in a corridor
narrower than its turn width, under either): the per-scene verdict hashes
are equal. His three stage 11 bet3 flights (recorded at 64, under the
forecast) replay under the probe with **every checkpoint matched** (129,
149, 137) and the same verdict hashes. His stage 10 flight (recorded at 57,
before any rule) parts from its recording at the rule's first refusal
(tick 15,747) under either; there the two differ on 139 writes, every one
from tick 16,051, where R12 found the forecast reading a landing at #30's
corner as clear and letting the Panther jet into the alley: the probe holds
it straight up. **The Panther on its feet in a gap narrower than it turns
in** (the rule's own test where it stands, R10's instrument watching it):
1,076 ticks as flown, 1,267 under the forecast, **217 under the probe**.
A probed write costs no movement step and about 150 to 200 ray-box tests where
the forecast took 365 to 465 steps and about 4,900; the scan for near boxes reads
every scenery entry's distance once a write (3.66 M over the stage 10
flight, as the forecast's box list read them).

**Decision**: the probe in both columns (`RULE` 66, 62's byte's value 2).
1, R12's forecast, stays for every recording made at 62 to 65 (they replay
exact) and `MERCS_AI_JUMP=exact` (or `forecast`, `open`); `anywhere` stays
both builds' push. A career saved before 66 that stored the forecast,
both columns' then, takes the probe; one that stored the push anywhere
keeps it.

## 2. bet2's friendly tank: what both builds do

bet2scn1's group 4 is one `tanka`, the player-aligned *Draconis MBT* at
(985, 0) m, with the three opposing LBTs of group 2 115 to 200 m round
it; the player starts at (0, 1000) m and his group 0 record 2 (kind `0x4`)
binds the tank to protect. The tank's own table: record 1, kind `0x2`
(mode 1, 30 s) against the three LBTs; **record 2, kind `0x100` (mode 2),
direct to marker 9**, in use, at (27, 1063) m, by the player's start; then
record 3 the LBTs again (60 s) and records 4 and 5 direct to markers 10
and 11 further north. (Marker 0, "Nav Alpha" at (0, 1000) m, has its slot
word authored zero in Titanium's archive and the 8-bit one, so both
builds' validator rejects it (`-3`, `0x10066F5D`; 8-bit `0x1004C2E4`)
before it reads its position; the player's nav keys reach marker 6, also
"Nav Alpha", in use, at (-90, -300) m (8-bit (60, -300) m). S11V's "the
tank in go-direct at marker 0" is the selector `0x2100` its table's rule
leaves it after a won fight, read as marker 0 by the resolver's family
mask, not an order to Nav Alpha.)

**Why it never moves.** The tank turns on whichever LBT last hit it,
saving the excursion it was on (its rules at 31 s: attack, a saved attack
on the other LBT). Both builds' record change (`0x1000BA52`) goes through
`0x1000AE8F`, which moves no actor holding a saved excursion, so when
record 1 times out at 31 s and record 2 sends it toward the player's start,
it fights on. In his stage 11 flight (`wave5-stage11-e-bet2scn1-20261023-204447`,
replayed per tick: all 100 checkpoints matched) it fought from the first
tick, lost its weapons and fled at 34.8 s, and was destroyed at 50.1 s at
(1,036, -120) m; he was at (395, 314) m, 770 m off, and reached that ground
at about 100 s, killing the three LBTs at 79 to 98 s. His second bet2
flight (`-204734`) ends at 9.7 s. Neither build drives the tank anywhere
before it is out of the fight.

## 3. Decision: both, as he asked

- **`TankDrive::Ordered`** (`Rules::tank_drive`): a record change of a
  go-direct kind (`0x20`, `0x100`, `0x200`, `0x400`) for bet2's tank's
  group clears its saved excursion first, so it takes the order as it
  comes: at 31 s, idle, then go-direct to marker 9, toward the player's
  start and Nav Alpha (`mercs_sim::bet2_tank::breaks_off`, the one hot
  line in `apply_record_change`). `TankDrive::Held` is both builds'.
- **`TankArmour::Doubled`** (`Rules::tank_armour`): its front and rear
  armour doubled at the mission's start in every section, live, built and
  undamaged alike (`difficulty::scale_armour`, on top of the difficulty's
  friendly multiplier), never its structure. `TankArmour::AsAuthored` is
  both builds'. **Amended in section 6**: `TankArmour::Times(k)`, twenty
  times in both columns.
- Scoped to bet2scn1's group 4 (`bet2_tank::TANKS`): the owner named this
  tank. Built in both columns; **the armour's Classic column is asked**.

**What it does at his pace** (his flight replayed with the player's inputs
as flown, the two rules as trials, R10's instrument watching the tank):

| | leaves the fight | destroyed | where |
|---|---|---|---|
| as flown | (flees 34.8 s) | 50.1 s | (1,036, -120) m |
| armour doubled | (flees 35.6 s) | 66.0 s | (1,111, -166) m |
| on its way | 31.0 s, go-direct | 51.9 s | (915, -30) m |
| **both** | 31.0 s, go-direct | **61.4 s** | (881, 12) m |

With the player idle at his start (difficulty MEDIUM, as his flights):
50 s as authored, 64 s doubled, 63 s on its way, **93 s with both**, at
(774, 144) m, 260 m along its way. **So both rules keep it alive 11 to 43 s
longer and bring it 130 to 260 m toward him; on the route he flew (toward
the LBTs, east of its way) he is still about 450 m from it when it dies.**
The LBTs follow it and keep firing. Whether that is enough, or the armour
should go further, is asked.

## 4. Census

Every record of a go-direct kind over the 108 scenes
(`go_direct::every_go_direct_record_at_a_marker_not_in_use`): 127 bind a
marker not in use, in 50 scenes, 118 of them with no AI actor (the
player's own group's
reach objectives); nine have one: mcc2's DC Vindicator, sig2's
Hover Truck (the player's group), sig3's Pirate Flashman, sig4's Pirate
Mech (three records), wol2's SJ Vulture and two SJ Fighters (kind
`0x400`), wol4's SJ Masakari (`0x400`). None of them is bet2's tank (its
records bind markers in use). Over five idle minutes of every scene
(`every_go_direct_to_a_marker_not_in_use`) the only actor in go-direct at a
marker not in use is bet2's tank, at the `0x2100` selector after its won
fight. Nothing here changes for them: they are listed for the owner.

## 5. Plumbing

`RULE` version 66 (a placeholder). **62's byte takes a third value**, 2,
`JumpLanding::Probed`, both columns'. **Two bytes appended** after R14's
64: `Rules::tank_drive` (`TankDrive::{Held, Ordered}`) and
`Rules::tank_armour` (`TankArmour::{AsAuthored, Doubled}`), Ordered and
Doubled in both columns. A career saved before takes the columns and keeps
its preset (a stored forecast becomes the probe, `take_corrections`); a
recording made before replays with its stored jump rule, the tank held and
on its own armour. Levers: `MERCS_AI_JUMP=anywhere|exact|probe` (`open`
is exact, `on` the probe), `MERCS_TANK_DRIVE=held|ordered`,
`MERCS_TANK_ARMOUR=authored|doubled`. The places version 66 touches:
`mercs-campaign` `ruleset.rs` (`JumpLanding::Probed`, the two enums, the
fields, both columns, two tests) and `save.rs` (the import,
`RULESET_VERSION` and its doc after 65's paragraph, `write_ruleset`'s value
2 and two bytes last, after 65's, `decode_ruleset`'s `version < 66`,
`read_ruleset_as_stored`'s value 2, defaults, read and both `Rules` builds,
`take_corrections`' jump correction, the legacy pop's two first pops (before
65's) and 62's value 2, `appended_since`'s `66 => 2` after 65's `65 => 1`,
the footing's `66.. => 33`, `65 => 31`, `64 => 30`, the 36 rest-as-recorded
restores (after 65's `flamer_heat_cap`), the two as-flown closures, R14's
version test's restore and offset `- appended_since(64)`, R12's version test
(the probe, no fourth value), D10's version test's restore of the tank's two,
the two new tests, `FIXTURE_FINGERPRINT` `0xf663_1745_ae6a_c9ae`);
`mercs-shell` `ruleset.rs` (`Overrides`); the client's `campaign.rs`
(`FlightRules`, the three levers' words, `flight_rules_over`, 33 strip
counts and 6 mesa offsets +2 over 65's, "and 65's one and 66's two", D10's
lever test's cut of 3, two tests), `preset_restart.rs`, `standard_run.rs` (two
literals), `main.rs` (the jump line, `bet2_tank::apply` and its line);
`mercs-sim` `jump_landing.rs` (`Probed`, the probe, the counters),
`bet2_tank.rs`, `mission_runtime.rs` (`tank_drive_group`, the record
change's clear).

## Consequences

- An AI jump's landing is read off a line, not a stepped flight: the same
  verdicts over the corpus and his stage 11 bet3 flights, a better one at
  #30's corner in his stage 10 flight, no movement steps at all.
- bet2's friendly tank leaves its fight for the player's start when its
  order comes at 31 s and carries twice its armour: it lives 11 to 43 s
  longer and closes 130 to 260 m. Nobody else's play changes.
- The soak's fingerprint does not move: its scene, lut4, has no jump in
  the runtime's default (both builds' push) and no bet2 tank.

## Verification

`mercs_sim` (`an_ai_jump_is_not_pushed_into_a_gap_it_cannot_turn_in`: the
probe as the forecast, its landing at the face's foot;
`bet2_s_tank_alone_has_its_armour_multiplied_and_its_drive_named`);
`mercs_campaign`'s preset and version tests; the client's lever tests; the
archive instruments `start_inside::every_ai_jump_s_landing`
(`MERCS_R12_JUMP_LANDING=probe`, `MERCS_R15_JUMP_SHADOW=1`),
`go_direct::*` and R10's replay instrument (`MERCS_R10_JUMP=probe`,
`MERCS_R10_JUMP_SHADOW=1`, `MERCS_R10_TANK=doubled`,
`MERCS_R10_TANK_DRIVE=ordered`); logs on the share
(`imports/remake/world/r15/`).

## 6. Amendment (R15r, 2026-10-24): twenty times its armour

The owner, after section 3: its armour "three times" (both presets,
Classic included), then "I'd say we'll iterate on bet2's tank until it
survives long enough to meet up with the player for help. It's marked as a
secondary objective so lets ensure that it's possible to complete it.",
its route staying its own order (marker 9, toward his start).

**The objective.** The player's group 0 record 2 is the secondary one: kind
`0x4` (protect), optional, visible, bound to the tank (`0x0206`), no
deadline. A protect with no deadline never succeeds by itself; it fails
when the tank dies. Record 10 (a control, `0x100000`) marks it succeeded
when record 5 succeeds, and record 5 (`0x2`, optional, hidden) is the
destruction of the three LBTs (`0x0202` to `0x0204`). **So it is
completed by destroying all three LBTs while the tank lives.**

**Why three times is not enough.** The tank's rear armour is authored 0 on
five of its eight sections (6, 9 and 6 on the other three), and its
internal structure is 3 to 10 a section. Multiplying its armour leaves the
back bare. Once its order turns it toward the player at 31 s, the LBTs
follow and shoot its back. Even held in its fight, they circle it and the
damage lands on the rear (`#tank` rows: the front armour mostly intact at
death).

**Measured** (`r15_tank_tests::r15_bet2_s_tank_against_a_player`, the
client's own mission build, no window, its drive ordered, its armour the
trial's factor). The scripted pilot walks at the owner's pace (throttle
1.0, 11.9 m/s, his flight's walking speed; his 25 m/s was jump jets)
straight for the tank. It fights any LBT within 450 m (legs on it, torso
pitched at it, group 0 rippled) and hunts the LBTs left once it has met
the tank:

| armour | Enhanced: the tank | Classic: the tank | the pilot within 150 m | the objective |
|---|---|---|---|---|
| x3 | dies 56.2 s (pilot 812 m off) | dies 73.0 s (585 m) | never | failed |
| x5 | 74.5 s | 67.7 s | never | failed |
| x8 | 80.9 s | 77.9 s | never | failed |
| x10 | 83.4 s | 92.4 s | never | failed |
| x15 | 102.9 s | 106.4 s | 106.3 s (Classic, as it dies) | failed |
| x17 | 106.7 s, as the pilot reaches it (106.2 s) | lives | 106.2 / 106.3 s | failed (Enhanced) |
| **x18** | lives | lives | 106.2 / 106.3 s | **succeeded 248.5 / 243.9 s** |
| **x20** | lives | lives | 106.2 / 106.3 s | **succeeded 268.9 / 235.5 s** |

The objective's time is the pilot's: it kills two LBTs at 152 to 183 s and
hunts the third, which drives off about 1.5 km. His replayed flight (his
inputs, both rules as trials) agrees on the threshold: x15 dies at 107.1 s,
x17 at 169.8 s, x18 and x20 live, within 150 m of him at 80.2 s. His
recorded fire cannot finish it there, because it aims where the LBTs were
when he flew.

**A player who leaves it** (idle at the start, or walking to Nav Alpha and
Nav Beta, firing at nothing) never completes it: at x20 the three LBTs
outlive 600 s. On Classic the tank dies at 389.0 s either way. On Enhanced
it lives through 600 s, its own fire killing two LBTs at 325 to 329 s
when he walks his nav route.

**The drive, tried** (its route kept, marker 9): leaving its fight at once
(record 1's 30 s cut to 1) gets it killed at 24.1 s, its back turned the
whole way. Its top speed x1.25 or x1.5 changes nothing (54.2 s). x2 makes
it kill two LBTs itself by 18 s, a change in how it fights that is not
understood, so not adopted. Held in its fight (both builds' drive): armour
x2 66.0 s, x3 70.8 s, x4 60.3 s; x50 lives, and his replay then completes
the objective at 94.4 s.

**Decision.** `TankArmour::Times(k)` (`mercs_sim::bet2_tank`,
`Rules::tank_armour`), **twenty times in both columns**
(`TANK_ARMOUR_FACTOR`, one step above the measured threshold of 18), the
drive and route unchanged. `RULE` 66's armour byte keeps its place and
gains values: 0 its own, 1 doubled (R15's first build, kept so its
recordings replay), 3 to 255 the factor, 2 no value. No new byte, no new
version. `MERCS_TANK_ARMOUR=authored|doubled|on|<2..255>`. **Superseded
by section 7.**

## 7. Amendment (R15s, 2026-10-24): it fights on its way, its rear as its front, four times

The owner on section 6: "x20 is a bit absurd, so I think giving it's rear
the same armour as it's front at a smaller factor makes more sense", the
third LBT "would usually stay nearby", an ignored tank "should still die",
and "It has a turret, so it should be aiming that at the hostiles and
fighting back while moving in the player's direction. ... a simple
solution would be a welcome solution."

**It held fire on its way, as both builds hold it.** The generic handler's
jump table (16-bit `0x10009EF2`) sends states 6, 7 and 8 (recon, patrol,
go-direct) to one arm, `0x10009DB2`. That arm runs the sweep, steering and
drive and never writes the fire controls (`+0x25`, `+0x27`), which entering
any state clears (`0x1000A44F`). Only state 2's arm calls the trigger
writer (`0x10005370`, writing at `0x1000554C`). The 8-bit build's shared
arm (`0x10006A10`) likewise calls only the sweep, steering and drive. So
an actor in go-direct holds fire in both builds. Measured: in its fight
(state 3) it fires 0.35 shots a second; on its way under R15's drive, 0
in 20 to 43 s.

**`TankDrive::Fighting`** (both presets; `RULE` 66's drive byte value 2):
as R15's order, and on its way its turret aims and fires through the
attack state's own aim and fire gate. It aims at the attacker it is on
(kept while that one stands, otherwise the last unit whose damage reached
it). The turret turns all the way round (180 degrees either way): the
chassis' torso limit is 90, and the LBTs chase it from behind, so at 90 it
tracked them and never fired. Driving with an LBT after it, it fires 1.73
shots a second on Enhanced in its first 4.6 s on its way, and 0.34 a
second over 41.6 s on Classic.

**`TankArmour::RearAsFront(k)`**: every section's rear armour set to its
front's, then both k times (`RULE` 66's armour byte 128 + k). The scripted
pilot walks at his pace (11.9 m/s), straight for the tank, fighting
on its way:

| rear as front | Enhanced | Classic |
|---|---|---|
| x1 | dies 35.6 s | dies 72.6 s |
| x2 | lives, objective 192.7 s | dies 85.3 s (pilot 363 m off) |
| x3 | lives, objective 192.7 s | lives, objective 206.1 s |
| **x4** | **lives, objective 192.7 s** | **lives, objective 206.1 s** |

The pilot reaches it (150 m) at 105.6 s in both presets. His replayed
flight: x3 and x4 live, within 150 m of him at 80.2 s. **Four is built**,
one step above the threshold of 3, in both columns.

**Ignored** (idle at the start, or walking his nav route), over 600 s.
Classic kills it at 155.2 s (x3) and 369.0 s (x4). Enhanced does not at x2
to x4: its turret kills LBT 3 at 34.9 s, LBT 1 flees, and LBT 2 stays in
its target state about a kilometre behind it. No whole factor separates
the two on Enhanced (x1 dies at 35.6 s whoever comes); asked.

**The third LBT.** LBT 1 enters flee (state 4) at 13.6 s, when its armour
falls to 168 of 240 (70%), under every drive, held included. It runs the
recovered flee arm (16-bit `0x10009E6F`, the reversed bearing) and falls
idle out of range. The archive's own transition table sends it there, the
same for both builds, so it is left as it is.

`MERCS_TANK_DRIVE=held|ordered|fighting` (`on` is fighting) and
`MERCS_TANK_ARMOUR=authored|doubled|on|rear:<1..127>|<2..127>`. The armour
byte's values: 0 its own, 1 doubled, 3 to 127 that many times, 128 + k its
rear as its front k times, 2 and 128 no value. R15's and R15r's recordings
keep doubled and twenty times.

## 8. Amendment (R15t, 2026-10-24): bet2's three LBTs never flee

The owner on stage 12 (design review notes, "2026-10-24", Q3 and
3b): "The one severely damaged and retreating enemy tank still runs off to
the hills ... Could we perhaps have that one be a bit braver in this
instance? after all, it's a three on one scenario there before the player
arrives", and "Under classic, the hostile tank that flees moves beyond the
mission area and so trying to chase it down terminates the mission ... We
need these three hostiles to not flee under any cirumstances, else they
botch the mission." `RULE` version 72, a placeholder (one byte after R19's
71). **Corrects section 7's "the archive's own transition table sends it
there"**: no table does.

**His Classic flight** (`wave5-stage12b-c-bet2scn1-20261024-182248`,
replayed per tick at the base: all 115 checkpoints matched; traced with
`r15_tank_tests`, `MERCS_R15_TRACE=1`). LBT 1 (AI 1) entered `flee` at
13.6 s with 168 of its 240 armour and **all three of its weapons destroyed**
by the friendly tank's fire, ran north-east, and went idle at 104.4 s at
(1,148, -673) m, a kilometre from the tank (`DEFLT`'s rule in `flee`). The
tank killed the other two at 16.4 and 18.5 s. **What failed record 1 was
neither the area's edge nor the car arriving without him: group 1's Mech
destroyed the governor's car.** Group 1 (AI 0, a Mech from Nav Beta) has
two orders, destroy the static `0x0400` (at (-90, 212) m; done at 68.2 s)
and then the car, `0x0402`, the very object the player's record 1 protects.
The car drives north along x = -90 m from (-21, -364) m; at 110 s it stood
at (-90, 762) m with 20 of its 150 hit points, and at 113.8 s (tick 20,596)
it was destroyed, AI 0 at (-89, 646) m beside it. The player was at
(962, -280) m, about 1.5 km from the car and 440 m from the idle LBT at
(1,150, -677) m. The mission's area is the player's records 11 and 12 (kind
`0x2000`, leave area, markers 12 and 13 at (0, 0) m, radius 3,500 and
3,700 m; record 13 fails his group when 12 completes); he was about 1 km
from their centre and neither completed. *Exiting Mission Area...* is the
line both builds' sequencer posts at **every** mission's end
(`0x10026391`; [mission end](../behavior/mission-end.md), *The
sequencer*), which Classic's HUD shows with the verdict.

**The flee, read in both builds** (Python and capstone; nothing committed;
[AI transition rules](../behavior/ai-transition-rules.md), *No table enters
`flee`*). No rule of the nine `AIT` tables, byte-identical in both
archives, has state 4 as its destination; the one caller of the state
change (16-bit `0x1000AF67`, 8-bit `0x100076C0`) that passes 4 is the
withdrawal (16-bit `0x10062B0C`, 8-bit `0x10049310`), which also writes
the order flags to 1 (16-bit `0x10062B17`, 8-bit `0x10049318`). It is
drawn on the manoeuvre dispatch's tail (16-bit `0x1006263C`-`0x10062733`,
8-bit `0x10048E8F`-`0x10048F3A`) once the actor has weapons and none can
fire (16-bit `0x10064C70` over `0x10006032`, 8-bit `0x1004AA10` over
`0x10003B20`). A vehicle is never elite (the bit asks class 1) and the
LBTs cannot jump, so the draw always withdraws. The 70% is a coincidence
of where the tank's fire happened to destroy the third weapon.

**Decision** (both presets, `Rules::lbt_flee`, `LbtFlee::Never` in both
columns): bet2scn1's group 2 (`mercs_sim::bet2_lbts::LBTS`) never draws
its last resort, so a disarmed LBT stays in the state it is in, still
pursuing; nothing else of theirs changes (the hook is one early return in
`step_last_resort`, after the out-of-ammunition guard, counted in
`MissionRuntime::lbt_stay`). The work assignment's `0x2000` is the only
other way into `flee` in both builds; this project assigns nobody under it,
and group 2 carries none. `MERCS_LBT_FLEE=authored` and every recording
made before 72 keep the withdrawal.

**Measured** (`r15_tank_tests`, the client's own mission build; the tank
under both columns' rules, fighting on its way and its rear as its front
four times; in every run of this table LBT 1 alone was refused, from tick
2,461, on 466 updates, until the tank destroyed it):

| pilot (preset) | LBTs never flee | authored (the control) |
|---|---|---|
| seek, his pace (Enhanced) | tank lives, met 89.9 s; LBT 1 destroyed by the tank 16.2 s, LBTs 2 and 3 by him 136.2 and 139.8 s; secondary objective 139.8 s; he walks 1,162 m | tank lives, met 88.9 s; LBT 1 flees 13.6 s and he hunts it down at 229.4 s (2,800 m walked); objective 229.4 s |
| seek (Classic) | tank lives, met 89.9 s; LBT 1 16.2 s (the tank); LBT 2 120.5 s (LBT 3's fire), LBT 3 128.2 s (beside LBT 2's wreck, no damager); objective 128.2 s | tank lives, met 99.6 s; LBTs 2 and 3 by the tank 16.4 and 18.5 s, LBT 1 flees and he hunts it to 206.0 s (2,958 m) |
| ignored: idle, or his nav route (Enhanced, 600 s) | tank lives; LBTs 2 and 3 alive at 600 s | tank lives; no LBT dies |
| ignored (Classic, 600 s) | tank lives; LBTs 2 and 3 die at 120.8 and 128.4 s as above, so the objective completes at 128.4 s without him | tank lives; LBT 1 fled, alive |
| win: group 1's Mech first, then the LBTs, then group 3 (Enhanced, 420 s) | **won at 264.9 s**, the car safe, the tank alive | won at 268.2 s, LBT 1 fled and alive |
| win (Classic) | the car destroyed by group 1's Mech at 114.9 s: failed | the same at 112.6 s |

The scripted pilot cannot stop group 1's Mech before it reaches the car on
Classic under either rule; that race is the mission's, untouched here. **On
its way the tank's turret fired no shot in any run, either rule** (state 8:
0 shots in 268 to 569 s; its turret pans onto its attacker and the fire
gate refuses; not diagnosed, R15s measured 1.73 a second in the fight its
build saw).

**The ignored tank, measured again**: at four times it outlives 600 s in
both presets. The tank's rear-as-front factor, the LBTs never fleeing
(seek 300 s, idle 600 s):

| factor | Enhanced, he comes | Enhanced, ignored | Classic, he comes | Classic, ignored |
|---|---|---|---|---|
| x1 | dies 65.1 s | dies 65.1 s | dies 59.0 s | dies 59.0 s |
| x2 | dies 82.8 s (he 271 m off) | dies 82.8 s | dies 79.2 s | dies 79.2 s |
| x3 | lives, objective 152.1 s | dies 157.1 s | dies 88.3 s, before he arrives | dies 86.5 s |
| **x4** (built) | lives | lives | lives | lives |

So **x4 stays the least that lives in both presets with the LBTs staying**
(x3 now dies on Classic before he arrives). No lever is built for the
ignored tank (asked): fewer turret shots cannot change it (it fires none),
and only Enhanced at three times separates the two cases, by 5 s.

Places version 72 touches: `mercs-sim` `bet2_lbts.rs` (new), `lib.rs`,
`mission_runtime.rs` (`lbt_stay`, the hook, the test
`a_group_that_never_flees_stays_in_its_fight_disarmed`); `mercs-campaign`
`ruleset.rs` (`LbtFlee`, `Rules::lbt_flee`, both columns `Never`,
`both_presets_keep_bet2_s_lbts_in_their_fight`, since 2026-12-08 a row of
`every_rule_has_its_column_values_and_moving_one_makes_custom`) and `save.rs` (the import,
`RULESET_VERSION` and its 72 paragraph, `write_ruleset`'s byte last,
`decode_ruleset`'s `version < 72`, `read_ruleset_as_stored`'s default, read
and both `Rules` builds; tests: the legacy pop's first pop, `appended_since`
`72 => 1`, the footing `72.. => 40`, `71 => 39`, 43 rest-as-recorded
restores and both as-flown closures, R19's no-value byte
`- appended_since(71)`, the pop notes of the 65 to 71 tests,
`the_lbt_flee_loads_from_its_own_version` (since 2026-12-08 a row of
`every_rule_loads_from_its_own_version`), `FIXTURE_FINGERPRINT`
`0xf405_549f_904b_8d71`); `mercs-shell` `ruleset.rs` (`Overrides`); the
client's `campaign.rs` (`FlightRules::lbt_flee`, `LBT_FLEE_LEVER`,
`overrides_from`, `flight_rules_over`, 44 whole-encoding cuts and mesa
offsets +1 "and 72's one", R19's lever cut 2, the lever test),
`preset_restart.rs`, `standard_run.rs` (two literals), `main.rs` (the
`bet2 lbts:` line).

## 9. Amendment (R15u, 2026-10-25): its turret fires on its way again

R15s's turret (section 7) fired on its way at R15s's pick (`5d9b2561`)
and fires nothing at the stage 12b flight build (`28be4269`) and at stage
13's head, in either preset (section 8: "0 shots in 268 to 569 s"). A
feature the owner asked for ("It has a turret, so it should be aiming
that at the hostiles and fighting back while moving in the player's
direction"), so a regression to mend. `RULE` version 75, a placeholder
(after R18b's 73 and R17b's 74, which append nothing here).

**Bisected** by worktree (`r15_tank_tests`, the scripted pilot at his
pace, Enhanced, the tank fighting and its rear as its front four times,
the LBTs' withdrawal as authored, 120 s; the tank's shots in go-direct):

| commit | shots on its way |
|---|---|
| `5d9b2561` (R15s's pick) | 26 in 89 s |
| `039b2572` | 26 |
| `72be9088` (R19r's trace) | 26 |
| **`9c459046`** (R19r: a fleeing actor's order flags written to 1) | **0** |
| `28be4269` (stage 12b) | 0 |
| `07b3842d` (stage 13's head, the LBTs never fleeing) | 0 |

**The cause, demonstrated.** The aim and fire gate does not refuse.
Counted per fire decision on its way at the head (a diagnostic in the
gate, not committed): of 285 decisions in 29 s, 132 passed the draw, the
window and the line of fire, and on all 132 the weapon choice found
nothing. The tank carries an AC10 (20 rounds, 450 m) and a small laser
(90 m). Its fight spends every AC10 round by about 18 s (20 shots, 0.65 a
second over its 31 s fight); on its way the LBTs trail it at 120 to 200 m,
beyond the laser. At R15s's pick it fired 11 shots in its fight and kept 9
rounds for its way, because LBT 1, disarmed at 13.6 s, flipped between
`flee` and `attack` every tick (the reactive acquisition turned it back
each time), and the tank's working target flipped between LBT 1 and LBT 2
each second from 14 s. `9c459046` made the flee hold, as both builds hold
it (ADR 0099 section 5), and from then the tank settles on one LBT and
empties its AC10. That correction stands.

**Decision** (both presets, `TankDrive::Armed`, 66's drive byte's value
3): as the fighting drive, and each time its go-direct order breaks it off
(`mercs_sim::bet2_tank::rearm`, from the record change) its bins are
filled back to the rounds it was built with. Its fight is untouched. Tried
and not taken: its rounds doubled from the start, which made its fight kill
all three LBTs by 25 s (35 shots in its fight, 0 on its way). The
fighting drive (2) stays for every recording made at 66 to 74, which
replay exact; a career saved before 75 that stored it takes the armed one.
`MERCS_TANK_DRIVE=armed` (or `on`); `fighting` is R15s's turret on the
rounds its fight leaves it. Control: the same build, the same pilot, both
presets: the fighting drive fires 0 shots on its way, the armed one 19
(Enhanced) and 20 (Classic) in 269 s; the sim test
`bet2_s_armed_tank_goes_with_the_rounds_it_was_built_with` fills the bin
under the armed drive and leaves it dry under the fighting one.

**Measured again** (the LBTs never fleeing, the tank armed, its rear as
its front at the factor; his pace, 300 s; ignored, idle at his start and
walking his nav route, 600 s). Met is the pilot within 150 m of the tank;
the objective is the player's record 2.

| factor | Enhanced, he comes | Enhanced, ignored | Classic, he comes | Classic, ignored |
|---|---|---|---|---|
| x2 | lives; the tank kills LBTs 1, 3, 2 at 16.2, 48.9, 55.9 s; objective 55.9 s, met 89.8 s | lives; the same, objective 55.9 s | lives; the tank kills LBTs 1 and 3 at 16.2, 48.0 s, he LBT 2 at 136.2 s; objective 136.2 s, met 89.9 s | dies at 363.0 s, LBT 2 alive; objective failed |
| x3 | as x2 | as x2 | as x2, LBT 2 133.3 s | dies at 386.9 s; objective failed |
| x4 (built) | as x2 | as x2 | as x3 | lives; LBT 2 dies at 332.8 s, objective 332.8 s |

On Enhanced its turret kills both LBTs left within 56 s of the start at
every factor, so no factor separates a tank he helps from one he leaves:
it lives and completes its objective either way. On Classic two and three
times do separate them (it lives when he comes and dies at 363 or 387 s
when ignored); four times lives either way. The control (the fighting
drive, x4) reproduces section 8's table. No lever is built: which factor,
or whether the turret should fire less on Enhanced, is the owner's choice.

**Whether an LBT's shot can hurt its partner** (read only, Python and
capstone; nothing committed). In both builds yes. A shot's sweep over the
actor nodes (16-bit `0x10018AD5`, 8-bit `0x10011930`) skips only the
nodes of its own firer (node `+0x14` against the firer, or every actor
node for a firer below 0), never by side or group; the hit (16-bit
`0x100114AA` onward, 8-bit `0x1000BF70`) adds the shot's heat and calls the
damage dispatcher (16-bit `0x10037B59`, 8-bit `0x10028890`) whatever the
two actors' sides, outside a network game (`[0x100A6C88]`, 8-bit
`[0x10083C00]`). The dispatcher uses the attacker only for kill
attribution (`0x100365B8`, `0x10036AA9`). One difference between the
builds, outside bet2: the 16-bit dispatcher's first test
(`0x10037B9D`-`0x10037BC1`) refuses every blow to an actor of class 2 (an
aircraft) whose relation to the player (`0x1002A7C1`) is 0, friendly; the
8-bit dispatcher has no such test. This project's pool excludes a shot's
own source alone (`projectiles.rs`), so R15t's Classic runs (LBT 3's fire
destroying LBT 2 at about 120 s) are both builds' behaviour; the 16-bit's
friendly-aircraft refusal is not modelled here (reported, not built).

### 9b. The armour in quarters, and the sweet spot (R15u's follow-up, 2026-10-25)

The owner: "I think we need to test it at 1.5x armour perhaps, and if it
still lives when left unaided in that situation, even lower, but I do want
it using it's turret properly", and "It also needs to live long enough to
be saved by the player. It's about finding that sweet spot." Rebased onto
R17b's `RULE` 74; version 75 follows it and still appends nothing.

**The encoding** (66's armour byte, from version 75): `128 + k` stays its
rear as its front, then k whole times, for k 1 to 31, at every version (so
R15s's 132, four times, and every recording before 75 read as they did);
`160` to `255`, whole factors 32 to 127 before 75, are `159 + q` from it,
q quarters (x0.25 to x24). `TankArmour::RearAsFront` holds quarters (16 is
four times). `MERCS_TANK_ARMOUR=rear:<x>` takes the nearest quarter. 66's
drive byte's 4 to 6 are a **rationed refill** (`TankDrive::Rationed`, a
quarter, half or three quarters of the rounds it was built with, never
below what it has), a lever value only: `MERCS_TANK_DRIVE=armed:<f>`.

**The sweep**, armed, the LBTs never fleeing, his pace (300 s; he reaches
it, within 150 m, at 89.8 to 89.9 s) and ignored (idle and his nav route,
600 s; the same outcome in each). With its whole load refilled (the
column) its turret wins its own fight at every factor in both presets:

| armed (column) | Enhanced, he comes | Enhanced, ignored | Classic, he comes | Classic, ignored |
|---|---|---|---|---|
| x1.0 to x2.0 | lives (armour at 89.9 s: 452 of 534 at x1, 986 of 1,068 at x2); the tank kills all three LBTs (16.2, 48.9, 55.9 s), objective 55.9 s | lives, objective 55.9 s | lives; the tank kills LBTs 1 and 3 (16.2, 48.0 s), he LBT 2 at 136.1 s | lives; its turret kills LBT 2 at 331.1 s, objective then |

**No factor meets the sweet spot** (alive when he arrives with 20 s or
more to spare, living once helped, dying ignored) in either preset, so no
column is set: both stay armed, four times. **A rationed refill does**
(the built lever, the sim's own refill at the break-off; deaths in s,
"lives" over the run; he arrives at 89.9 s):

| factor, ration | Enhanced, he comes (armour at arrival) | Enhanced, ignored | Classic, he comes | Classic, ignored |
|---|---|---|---|---|
| x1.0, half | dies 89.4 | dies 88.3 | dies 77.1 | dies 77.1 |
| x1.0, quarter | dies 81.4 | dies 81.4 | dies 74.3 | dies 74.3 |
| x1.25, half | lives (514 of 668), objective 140.2 | dies 154.7 | dies 83.1 | dies 83.1 |
| x1.25, quarter | lives (501), 166.7 | dies 154.1 | dies 86.4 | dies 133.5 |
| x1.5, half | lives (607 of 801), 141.1 | dies 152.0 | dies 87.8 | dies 90.1 |
| **x1.5, quarter** | **lives (621), 141.9** | **dies 158.8** | **lives (576), 142.8** | **dies 420.0** |
| **x1.75, half** | **lives (733 of 934), 142.9** | **dies 155.5** | **lives (693), 141.2** | **dies 160.7** |
| **x1.75, quarter** | **lives (743), 142.4** | **dies 158.5** | **lives (705), 143.7** | **dies 150.3** |
| x2.0, half | lives (835 of 1,068), 142.3 | dies 161.5 | lives (825), 144.1 | dies 398.2 |
| x2.0, quarter | lives (860), 139.8 | lives (idle) / dies 496.0 (his route) | lives (806), 143.3 | dies 428.1 |

Rationed, it fires 10 (half) or 5 (a quarter) AC10 rounds on its way and
kills no LBT; he kills LBTs 2 and 3 at about 136 to 145 s. The three bold
rows meet the sweet spot in both presets; x2 with half does too, with
Classic's ignored tank living to 398 s. The outcome is not monotonic in
the factor (Classic x1.5 half dies at 87.8 s where a quarter lives), a
sign of how close the fight runs; the margins of x1.75 with half its
rounds are the widest on both sides (65 and 71 s ignored, 733 and 693 of
934 armour on arrival). **Nothing is set**: the ration is the owner's
choice (`MERCS_TANK_DRIVE=armed:0.5` with `MERCS_TANK_ARMOUR=rear:1.75`).

Places version 75 touches: `mercs-sim` `bet2_tank.rs` (`TankDrive::Armed`,
`TankDrive::Rationed`, `fights`, `rearm_quarters`, `rearm`, `TankArmour`'s
quarters and `ARMOUR_QUARTERS`, the module doc), `mission_runtime.rs`
(`tank_rearms` as quarters, `tank_rearmed`, the call in
`apply_record_change`), its tests in `spawn_clear_tests.rs`;
`mercs-campaign` `ruleset.rs` (`TankDrive::Armed` and `Rationed`,
`TankArmour::RearAsFront(u16)` in quarters, `TANK_ARMOUR_QUARTERS`, both
columns, the preset test) and `save.rs` (`RULESET_VERSION` and its 75
paragraph after 74's, `write_ruleset`'s drive 3 to 6 and armour quarters,
`read_ruleset_as_stored`'s drive 3 to 6, armour 129 to 159 and 160 to 255
by version, the Classic check's `Fighting if version < 75`,
`take_corrections`, `appended_since` `75 => 0` after `74 => 1`, the legacy
pop's 3, the tank test's no-value 7 and its quarter values, the preset
test, `the_armed_tank_takes_the_fighting_careers_and_keeps_its_recordings`
(since 2026-12-08 a row of `every_older_career_keeps_its_recordings`),
`FIXTURE_FINGERPRINT` `0x033c_d62b_865a_29c2`); the client's `campaign.rs`
(`TANK_DRIVE_LEVER`'s `armed` and `armed:<f>`, `tank_ration`,
`TANK_ARMOUR_LEVER`'s `rear:<x>` in quarters, `flight_rules_over`, the
lever test). No byte is appended, so no cut or footing moves.

## 10. Amendment (RULE 79, 2026-10-25): the owner's tuning, and the split

The owner's tuning session, with the agent running R15's instrument:
"find the sweet spot where it's armour multiplier is low enough that it
it does die in the fight against the three hostile vehicles that are
fighting it if left unaided by the player, but stays alive for long
enough for the player to get to it and lend a hand within a reasonable
length of time. It should also not be too combat effective on it's own".
Told that its AC10 always kills the first LBT at 16.2 s: "That's fine ...
We could perhaps have it change target to dispense half of it's AC10
payload into one of the LBT's and the other half into a second, drawing
the fight out a bit more and giving the player more to contribute to the
fight". The window: dead at about 150 to 160 s when ignored ("that
timeline sounds good to me"). Classic too.

**Measured** (a per-shot line added to the instrument, `#shot`): the
first LBT takes 16 of the 20 rounds (7.7 to 15.9 s), the last 4 go into
a second. So ten and ten kill neither in the fight, all three chase it,
and it needs far more armour. With the rounds it gets back on its way
the first LBT still dies at about 35 s; with none back (the fighting
drive), Enhanced's three LBTs all live until the player comes.

| Split, no rounds back | Enhanced ignored | Enhanced helped | Classic ignored | Classic helped |
| --- | --- | --- | --- | --- |
| x4.5 | dies 87.2 | dies 89.2 | dies 401.6, kills 2 | lives |
| x4.75 | dies 153.3 | dies 89.2 | dies 409.5, kills 2 | lives |
| **x5** | dies 147.6, kills 0 | lives (2063 of 2670) | dies 149.2, kills 1 | lives |
| **x5.25** | **dies 154.5, kills 0** | **lives (2188 of 2804)** | lives, kills 3 | lives |
| x5.5 | lives 600 s | lives | dies 424.6, kills 2 | lives |

At three quarters of his pace (arriving at 104.5 s) x5 and x5.25 live in
both presets. Classic's laser kills LBTs alone at about 102 to 112 s at
every factor and swings from 149 s to winning between neighbours, so the
owner kept Classic unsplit.

**Decision** (the owner's choices): Enhanced `TankDrive::Split` at x5.25
(`rear:5.25`, 21 quarters): ignored it dies at 154.5 s with all three
LBTs alive, helped it lives and the objective succeeds at 169.5 s.
Classic `TankDrive::Rationed(2)` at x1.75 (`armed:0.5`, `rear:1.75`, 7
quarters): ignored it dies at 160.7 s, the first LBT dead at 16.2 s;
helped it lives (693 of 934 on arrival) and the objective succeeds at
141.2 s. Both confirmed at the head through the drive itself, not the
trial switch.

**The split** (`bet2_tank::split_fire`, from the attack state's handler):
when its rounds first fall to half those it was built with
(`MissionRuntime::tank_split_at`, set by `apply`), it turns on the
nearest other standing actor of its target's group and holds it (working
and persistent targets, and a navigating manoeuvre's saved enemy) while
it stands, against the rule that turns it on its last attacker; it lets
go when that one falls and never turns again. A latch, so the same at any
updates a frame.

Places version 79 touches: `mercs-sim` `bet2_tank.rs` (`TankDrive::Split`,
`breaks_off`, `fights`, `splits`, `apply`'s mark, `split_fire`, `hold`,
the module doc), `mission_runtime.rs` (`tank_split_at`,
`tank_split_held`, `tank_split_done`, the call in `run_state_handler`'s
attack arm), `spawn_clear_tests.rs`
(`bet2_s_split_tank_turns_on_a_second_lbt_at_half_its_rounds`);
`mercs-campaign` `ruleset.rs` (`TankDrive::Split`,
`CLASSIC_TANK_ARMOUR_QUARTERS`, `ENHANCED_TANK_ARMOUR_QUARTERS`, both
columns, the preset test) and `save.rs` (`RULESET_VERSION` 79 and its
paragraph, `write_ruleset`'s drive 7, `read_ruleset_as_stored`'s 7 and a
save before 66 taking its column's tank, the Classic check's
`tank_as_column` and its forecast-to-probe before 66, `take_corrections`
with `both_columns_tank_before_79`, `appended_since` `79 => 0`,
`ruleset_at` writing either column's tank as 66 to 78 stored it, the
legacy pop's 7 and 180, the tank test's no-value 8, the armed tank's
test on the fighting drive at four times, seven "rest as recorded" tests
taking the column's armour, which reads whole before 75,
`the_tuned_tank_takes_both_columns_careers_and_keeps_their_recordings`
(since 2026-12-08 a row of `every_older_career_keeps_its_recordings`),
`FIXTURE_FINGERPRINT` `0x9a32_019e_6191_ef93`); the client's `campaign.rs`
(`TANK_DRIVE_LEVER`'s `split`, `flight_rules_over`, the lever test;
`on` stays the armed drive at four times, both columns' at 75 to 78) and
the instrument (`#shot`, `MERCS_R15_SPLIT`, `MERCS_R15_DRIVE=split`). No
byte is appended, so no cut or footing moves. A recording made before 79
replays as flown: the armed drive at four times.
