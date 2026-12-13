# ADR 0205: Weapons paced by their range, Enhanced (item 14 as he answered it)

- Status: **Built**, 2026-11-14 (round twenty-four's lane weapons-rows).
  **Unflown.** `RULE` 103, Enhanced only; Classic keeps the records as
  recovered.
- The owner's answers to `docs/BALANCE_PROPOSAL_RANGE.md`'s *Questions for
  the owner* (checklist 22, committed in `2f6f540f`): "L-B.", "S-A.",
  "P-B.", "R-B." (as its own item later), "G-A.", and of the LRM 5 "Keep
  it." His words that opened item 14, after checklist 20: "LRMs cycle too
  quickly now, effective weapon range of all weapons needs to be
  considered and factored in for damage values, cycle times, DPS, etc."
- Builds on [ADR 0176](0176-enhanced-weapons-rebalanced-record-by-record.md)
  (`RULE` 96, the balance pass) and [ADR 0204](0204-launchers-fired-together-add-up.md)
  (`RULE` 101, launchers fired together add up). The splash stays as it is
  (his answer to the first draft).

## In short

**Under Enhanced, the LRMs and SRMs fire on the original's cycles and the
PPCs hit with the original's bolt.** Every LRM fires a salvo every 15.22,
13.82, 12.49 or 9.24 s (LRM 20, 15, 10, 5) with the balance pass's heat
(6, 5, 4, 2 a salvo), and the LRM 15's and 10's missiles leave 11 ticks
apart, as the LRM 20's do, so each salvo goes by its launcher's size. Every
SRM and Streak fires on its original cycle (6.50 to 9.99 s) at tabletop's
heat a salvo (4, 3, 2). The PPC and ER PPC hit for 10 and the Clan ER PPC
for 15. The AC/20 and LB-X AC/10 stay as he approved them (G-A, built
under `RULE` 96: nothing to build). Reach is untouched: his fall-off rule
(R-B) is its own item. `MERCS_WEAPON_PACE=rebalanced` flies the weapons
before it, his control; a recording made before 103 replays as flown.

## The rule

`mercs_sim::weapons::WeaponPace::Ranged`, a fourth pace, is everything
`Rebalanced` does (the retiming, then ADR 0176's rows), then each record's
row of `mercs_sim::weapons::RANGED`, keyed by catalog index with its name
beside it, as the balance pass's table is. A row says which of the balance
pass's fields it drops (back to the retimed class, which for these records
is the record) and what it lays over: the heat of a whole salvo, spread
over its missiles, and the ripple (the ticks between a salvo's missiles,
the recycle taking the difference so the cycle, first missile to first
missile, stays). Classic and every other record are untouched; no record
in `weapon_catalog.rs` is edited.

| Family | Records | Cycle s (was) | Heat a salvo (was) | Ripple ticks (was) | Damage (was) |
| --- | --- | --- | --- | --- | --- |
| L-B | LRM 20, cLRM 20 | **15.22** (4.00) | 6 | 11 | 1 a missile |
| | LRM 15, cLRM 15 | **13.82** (4.00) | 5 | **11** (22) | 1 |
| | LRM 10, cLRM 10 | **12.49** (4.00) | 4 | **11** (45) | 1 |
| | LRM 5, cLRM 5 | **9.24** (4.00) | 2 | 45 | 1 |
| S-A | SRM 6, cSRM 6 | **9.99** (3.40) | **4** (6) | 60 | 2 |
| | SRM 4, cSRM 4 | **7.99** (3.40) | **3** (4) | 45 | 2 |
| | SRM 2, cSRM 2 | **6.50** (2.80) | **2** (4) | 45 | 2 |
| | Streak SRM 2, cStreak 2 | **8.50** (2.40) | **2** (4) | 45 | 2 |
| | Clan Streak 4 | **8.99** (3.40) | **3** (4) | 45 | 2 |
| | Clan Streak 6 | **7.49** (3.40) | **4** (6) | 45 | 2 |
| P-B | PPC, ER PPC | 2.62 | 5, 7.5 | - | **10** (15) |
| | Clan ER PPC | 2.62 | 7.5 | - | **15** (22.5) |

Twenty-one rows, every one changing its record (the census below). The
LRM 15's recycle is 2,337 ticks and the LRM 10's 2,150 (the proposal's);
a salvo leaves in 0.85 s and 0.55 s, first missile to last, where the
record's took 1.70 and 2.24.
The Clan SRMs' records are the Inner Sphere's field for field, so their
rows are the same rows ("the Clan SRMs on the Inner Sphere's figures, as
before"). Everything else a row's record carries (count, speed, life,
offered range, minimum range, the heat put into the target, the impact)
is the balance pass's.

**Where the proposal and the code meet.** Every figure the proposal gave
for the set was measured in the code before he chose, so nothing here
departs from it. Three readings to record:

- **The LRM 5 is kept on its original 9.24 s.** His "Keep it." answered
  question 6, whose figures (3.05 of the line, 127.9 a volley of five in a
  fight) are the LRM 5 on L-B's cycle with `RULE` 101; it is the eighth LRM
  row. Keeping it at today's 4.0 s would sit at 4.46.
- **G-A is built already**: the AC/20s at 28 every 4.80 s and the LB-X AC/10s
  at 15 every 3.00 s are ADR 0176's rows, and `Ranged` lays nothing over
  them (a test holds them to the balance pass's class).
- **The five short autocannons' rounds** (the proposal's R-A half of
  question 4) are left for the reach item with R-B (his answer makes reach its own
  item); no
  row touches a speed, a lifetime or an offered range (a test holds every
  row to it).

## Plumbing

`Rules::weapon_pace` (`mercs_campaign::ruleset::WeaponPace::Ranged`):
`Recovered` in Classic's column, `Ranged` in Enhanced's. **`RULE` 103
appends nothing**: 81's weapon pace byte takes 3, as 96's balance pass took
2 (`RULESET_VERSION` 103). A career saved before 103 that stored the
balance pass, Enhanced's column then and never Classic's, takes the range
pass in `take_corrections`, so its preset is unchanged; one saved before 96
on the retiming takes both corrections. A recording made before 103
replays as flown, rebalanced. None stored 3 before 103; it is read at any
version from 81. The save fixture's fingerprint `0x0d95_9fcc_836a_bfc5`;
`appended_since` 103 => 0; the version tests' cut-back stores 2 below 103.
`FlightRules::weapon_pace` maps it, and the session's line "weapon pace:
Ranged (...)" names the control. `MERCS_WEAPON_PACE=ranged|range|on`, and
`rebalanced` (no longer `on`) for the weapons before it; `retimed` and
`recovered` stay. The launcher's Classic block and `census960.ps1`'s
Classic set already carry `MERCS_WEAPON_PACE=classic`; `preset_restart`'s
votes and restart carry the field whatever its value. `WeaponPace::lays_the_balance_pass`
(`Rebalanced` and `Ranged`) keeps the Gauss bins inert under the range pass.

**No options row.** `RULE` 101 has one under Combat (a switch); the weapon
pace has four values and has never had one (`RULE` 81 and 96 added none).
A switch reading "on" for the range pass would read "off" under Classic,
whose LRMs and SRMs already fire on the original's cycles; the lever is
the control (asked in `notes\questions.md`, *weapons-rows*).

**The wire is unchanged** (protocol 24): the welcome's ruleset carries the
byte, and both sides pace their mounts from it; a net shot's damage and
type come from the client's own copy of the mount, and the server applies
the splash. The ripple changes how a salvo looks and nothing a message
carries.

## Before and after

**The proposal's own yardstick, re-run** (*The yardstick, kept*: a salvo's
damage in a fight over its cycle, per ton of weapon plus the single sinks
it needs to fire without stopping, times the seconds its target is in
range; the line, the approved weapons' median with no splash, 11.97 under
both, as no row touches them). Every input is measured under its own
pace: the cycle, heat and range from the census
(`balance_census::every_record_by_effective_range`, now under both paces),
the salvo from item 15's harness (`locked_lrms::salvo_totals_by_launcher`,
now flying `enhanced-rebalanced`, Enhanced's column with
`MERCS_WEAPON_PACE=rebalanced`, beside Enhanced and Classic; standing
against four weights, four facings, two lines and two saved random states,
192 salvos a launcher; in a fight the mean of a Jenner and a Timber Wolf
walking at 14.5 m/s closing, opening and crossing, locked with the lead).
`102` is `RULE` 102's Enhanced (the balance pass with `RULE` 101's
volleys), `103` today's. A salvo is a launcher's alone and, since `RULE`
101, as many of it fired together. The last column is the share the
proposal printed for that row (*The sets*: today's, then the recommended
set's).

| Weapon | Tons | | Cycle s | Heat a salvo | Salvo, fight (standing) | Dmg/s, fight | Dmg/s a ton | Heat/s | Share | Printed |
| --- | ---: | --- | ---: | ---: | --- | ---: | ---: | ---: | ---: | ---: |
| LRM 20 | 10 | 102 | 4.00 | 6 | 53.0 (42.2) | 13.24 | 1.32 | 1.50 | 2.49 | 2.49 |
| | | **103** | **15.22** | 6 | 53.0 (42.2) | **3.48** | **0.35** | 0.39 | **1.06** | 1.06 |
| LRM 15 | 7 | 102 | 4.00 | 5 | 59.4 (59.5) | 14.84 | 2.12 | 1.25 | 3.63 | 3.63 |
| | | **103** | **13.82** | 5 | **46.1 (37.2)** | **3.33** | **0.48** | 0.36 | **1.36** | 1.36 |
| LRM 10 | 5 | 102 | 4.00 | 4 | 51.0 (54.5) | 12.75 | 2.55 | 1.00 | 4.09 | 4.09 |
| | | **103** | **12.49** | 4 | **34.7 (32.2)** | **2.78** | **0.56** | 0.32 | **1.49** | 1.49 |
| LRM 5 | 2 | 102 | 4.00 | 2 | 25.6 (27.2) | 6.39 | 3.20 | 0.50 | 4.46 | 4.46 |
| | | **103** | **9.24** | 2 | 25.6 (27.2) | **2.77** | **1.38** | 0.22 | **3.05** | 3.05 |
| SRM 6 | 3 | 102 | 3.40 | 6 | 35.0 (41.6) | 10.28 | 3.43 | 1.76 | 1.58 | 1.58 |
| | | **103** | **9.99** | **4** | 35.1 (41.6) | **3.51** | **1.17** | 0.40 | **1.44** | 1.44 |
| SRM 4 | 2 | 102 | 3.40 | 4 | 24.1 (30.2) | 7.07 | 3.54 | 1.18 | 1.63 | 1.63 |
| | | **103** | **7.99** | **3** | 24.2 (30.2) | **3.03** | **1.52** | 0.38 | **1.56** | 1.54 |
| SRM 2 | 1 | 102 | 2.80 | 4 | 12.2 (18.8) | 4.35 | 4.35 | 1.43 | 0.93 | 0.93 |
| | | **103** | **6.50** | **2** | 12.0 (18.8) | **1.85** | **1.85** | 0.31 | **1.39** | 1.41 |
| Streak SRM 2 | 1.5 | 102 | 2.40 | 4 | 12.2 (18.8) | 5.10 | 3.40 | 1.67 | 0.91 | 0.91 |
| | | **103** | **8.50** | **2** | 12.2 (18.8) | **1.44** | **0.96** | 0.24 | **1.09** | 1.09 |
| Clan Streak 4 | 2 | 102 | 3.40 | 4 | 24.4 (30.2) | 7.18 | 3.59 | 1.18 | 1.91 | 1.91 |
| | | **103** | **8.99** | **3** | 24.4 (30.2) | **2.72** | **1.36** | 0.33 | **1.72** | 1.72 |
| Clan Streak 6 | 3 | 102 | 3.40 | 6 | 36.6 (34.2) | 10.76 | 3.59 | 1.76 | 1.91 | 1.91 |
| | | **103** | **7.49** | **4** | 36.6 (34.2) | **4.89** | **1.63** | 0.53 | **1.99** | 1.99 |
| PPC | 7 | 102 | 2.62 | 5 | 22.3 (32.0) | 8.51 | 1.22 | 1.91 | 1.45 | 1.45 |
| | | **103** | 2.62 | 5 | **17.3 (27.0)** | **6.60** | **0.94** | 1.91 | **1.12** | 1.12 |
| ER PPC | 7 | 102 | 2.62 | 7.5 | 22.4 (32.0) | 8.55 | 1.22 | 2.86 | 1.29 | 1.29 |
| | | **103** | 2.62 | 7.5 | **17.4 (27.0)** | **6.65** | **0.95** | 2.86 | **1.00** | 1.00 |
| Clan ER PPC | 6 | 102 | 2.62 | 7.5 | 29.8 (39.5) | 11.37 | 1.89 | 2.86 | 1.78 | 1.78 |
| | | **103** | 2.62 | 7.5 | **22.3 (32.0)** | **8.51** | **1.42** | 2.86 | **1.33** | 1.33 |
| AC/20 (G-A) | 14 | both | 4.80 | 3.5 | 28.0 (a round) | 5.83 | 0.42 | 0.73 | 0.73 | 0.73 |
| LB-X AC/10 (G-A) | 11 | both | 3.00 | 1 | 15.0 (a round) | 5.00 | 0.45 | 0.33 | 1.32 | 1.32 |

**Every share is the proposal's**, to the hundredth but the SRM 4's and
SRM 2's (1.56 and 1.39 against 1.54 and 1.41), whose fight figures moved by
a tenth of a point a salvo (below). The LRMs now go by their size a salvo
(53.0, 46.1, 34.7, 25.6) and nearly so a second (3.48, 3.33, 2.78, 2.77);
the LRM 15's and 10's ripple put each of their salvos down by a quarter
and a third, standing 37.2 and 32.2 where they did 59.5 and 54.5, as
`salvos_at_another_ripple` measured for the second draft (46.0 and 34.7 in
a fight). A PPC bolt does 27.0 on a standing Mech and 17.3 on a walking
one.

**The controls.** The `enhanced-rebalanced` column's 442 result lines are
identical, line for line, to Enhanced's in `RULE` 101's run (`f7bed130`,
`<lane-scratch>\weapons\rule101\salvo_totals_by_launcher.log`), and
Classic's 169 to Classic's there (with the same nine control misses,
Classic's own; none in either Enhanced column). The launchers the range
pass does not touch a salvo of (the LRM 20 and 5, the SRMs and Streaks:
their count, damage and ripple are the record's) are identical standing in
every line; walking, the LRM 20 is identical and the others are within a
few hundredths a cell (one SRM 6 cell a missile apart), because a walking
cell carries the mission's tick from the launchers flown before it in the
same range, whose salvos are now shorter. Log
`<lane-scratch>\weapons-rows\salvo_totals_by_launcher.log` (1,130 s in
release), the census `census.log` and the table `yardstick103.txt` beside
it, worked by `yardstick103.py` (the proposal's `draft2.py` with each
pace's inputs measured).

**The census** (`balance_census::every_record_under_the_range_pass`, no
archive): 21 records change from the balance pass, exactly the table's
rows, each by its row's fields alone (the cycles and heats in *The rule*;
an LRM's heat a second 0.39 to 0.22 where it was 1.50 to 0.50, an SRM 6's
0.40 where it was 1.77).

**The client** (`MERCS_SELFTEST_MISSILE_CLIP=open` on sig2scn1, the release
build at `66f38478`, the trigger tapped so slot 0 fires as soon as it is
ready; `<lane-scratch>\weapons-rows\clips\`): the Catapult's own LRM
15 at a held hostile 400 m off opens its cycles at the mission's ticks
549, 3051, 5554 and 8054 (2,500 to 2,503 apart, the frame's steps: 13.82
s), where `MERCS_WEAPON_PACE=rebalanced` opens them 722 to 728 apart (4.0
s); all fifteen missiles are in flight 60 frames after the trigger (1.0 s)
where they took 110 (1.8 s); the player's heat peaks at 3.2 a salvo (1.5
under the control, the same 5 heat put in over twice the time). An SRM 6
mounted on the Commando (it carries none of its own) at 200 m opens every 1,808 ticks (9.99 s) against 613 to
618 (3.4 s), its heat a shot 0.67 against 1, the peak 0.7 against 2.5. The
cockpit's weapon panel counts each recycle down: the LRM 15 shows 11.7,
9.2, 6.7, 4.2 and 1.7 s left at 2 to 12 s after the first trigger, by
when the control has fired its third salvo (`<lane-scratch>\weapons-rows\stills\weapon-panels-102-103.png`,
the four clips' panels side by side, each crop at twice its size).

**The single player** (`lane-sp-check.sh r103` at `66f38478`): the 11
standard replays matched every checkpoint, the soak fingerprint
`0x59a0704d2ca632d2` unchanged (both fly recordings made before 103, or no
flight rules).

## Consequences

- **LRM boats fire about a quarter as often as he flew them**, each salvo as
  hard; the LRM 15 and 10 now hit for less than the LRM 20 a salvo, and
  their missiles leave in a quick ripple. An LRM's heat a second falls to a
  quarter (an LRM 20 0.39 a second from 1.50).
- **SRM brawls slow and cool**: a salvo every 6.5 to 10 s, an SRM 6 at 4 heat
  (0.40 a second where it was 1.77).
- **PPCs**: 10 a bolt and its burst, 27 on a standing Mech, 17.3 on a
  walking one.
- **The AI** takes the same cycles and heat: its weapon preference reads the
  recycle, its heat projection a shot's heat, so the slower launchers move
  its choices; its volleys at him still add up (`RULE` 101).
- **The HEAT AND WEAPONS page** shows each mount's cycle as paced (the
  LRM 15's 13.8 s).
- **The debris classes, the shell fireball and the cook-offs** read a round's
  damage: a PPC bolt is 10 again, as it was before ADR 0176; no PPC has a bin.
