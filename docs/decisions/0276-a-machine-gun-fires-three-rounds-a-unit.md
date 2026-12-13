# ADR 0276: A machine gun fires three rounds for each unit of its ammunition, Enhanced (RULE 138)

## Checklist 12, items 2 and 3, RULE 140 (2026-12-12)

Classic again uses one round per recovered cycle and shows the bin's
remaining units. Enhanced keeps the three-round behavior below. Unlimited
bins have no finite readout. `MERCS_MG_ROUNDS=classic` and `one` select
the single round. Use `cycle` to review the version 139 behavior. Explicit
triples on a short cycle still use cycle spacing.

Version 140 changes no field widths. Its version distinguishes an explicit
`Cycle` saved today from the previous Classic default. A version 139 career
with value 2 moves to 0 only when all other preset rules match Classic.
As usual, difficulty, cosmetic draws and presentation are independent.
An explicit choice identical to the old preset cannot be distinguished.
Custom rules keep their stored values. Recordings bypass this migration.

The synthetic career and recording fixtures use the encoder at `0239cac14`.
The first round leaves at tick 10. A release at tick 23 lets the active
cycle finish. The 139 stream ends at tick 46, fresh Classic at tick 32
and Enhanced at tick 50. The network protocol is unchanged.
For rollback, restore the earlier build with its pre-upgrade save backup.
The 139 reader rejects 140 files.

Status at version 138: built, unflown (2026-12-11, lane wr13-mgtracer). `RULE` version 138, Enhanced's column: one byte appended
after 136's (137 appended none), `Rules::machine_gun_rounds`, `MachineGunRounds::{One, Three}`. Classic keeps one
round (**he has not been asked "Classic too?"**). **A departure**, the owner's ask, Enhanced's only.

## Checklist 11 E2 and RULE 139 (2026-12-12)

The owner approved the tracers in Enhanced and requested the same in Classic,
with each round deducted from the displayed total as it leaves. Enhanced retains
the 60-tick cycle and 20-tick spacing described below. Classic cycles in 22 ticks.
With two 20-tick gaps, the next unit would replace the third round before it
could leave. Classic now uses the integer third of the mounted cycle, giving
offsets 0, 7 and 14 ticks. One unit still reserves the same damage and uses the
same critical gate. No moving tracer lights were added.

The HUD counts the shared bin three times plus the rounds still pending on every
live mount drawing from that bin. The last unit can therefore count down to zero
even when the bin itself is empty. `MERCS_MG_COUNTER=units` restores the old readout.
The count is a display conversion. It never writes ammunition or changes capacity.
Unlimited bins display no finite count. The online pilot reads both the bin and
pending rounds from the reconciled prediction. Spectators receive only whole units
and may see the counter step by three.

The new Classic value is stored in the existing byte as 2. An otherwise Classic
career from 138 upgrades its old 0. An older recording keeps its original behaviour,
including custom 138 recordings that selected fixed spacing. A current explicit
`MERCS_MG_ROUNDS=one` restores a single round and `classic` now selects cycle spacing.
When a new override pairs a short cycle with three rounds, the cycle spacing wins.
The earlier account below describes the original 138 decision.

## His words

Checklist 10, line 7.2, flown 2026-12-11 on `bet1scn1` in the Executioner (`exe00std`, two Clan machine guns),
Enhanced, the build `wr12-1-f1420375`: "This is good, could we perhaps have three tracers leave the MG barrel for
each unit of ammo spent to align with the audio of the weapon fire for clan MGs and regular MGs? The damage value
should remain the same, perhaps spread across all three rounds (and crit chance should remain the same also,
meaning that it may need to scale)." And E16 (the held loop's tail, 0.45 s on the paced gun): "Seems good as is."

## What a machine gun's shot is today (seen)

- **The records** (`weapon_catalog.rs`, `MGun` 43 and `cMGun` 10, the same to the field but the sound): one
  projectile a cycle, recycle 11 and cadence 11 ticks, 1.0 damage, no heat either way, ballistic (`weapon_type`
  5), impact effect 5, muzzle effects 23 and 24, 300 units a tick for 57 ticks (171 m), falling under gravity,
  repeating on a held trigger, 200 rounds a ton, the sound once a cycle.
- **Enhanced's pace** (`WeaponPace::Ranged` over the balance pass, ADR 0176's `machine_gun` rows): 0.5 a round,
  the recycle 49, so **a 60-tick cycle (0.331 s), first round to first round**; nothing else changed.
- **A unit of ammunition is a round**: the cadence loop (`weapons::update_slot`) spends one from the class's bin
  for each projectile, and an empty bin cancels the cycle. A held gun opens a cycle every 60 ticks: one trigger
  event, one round, one projectile.
- **The critical hit** (`MissionRuntime::deliver`, recovered): a blow that lands on a section whose armour is gone,
  leaving structure, runs the breach-critical attempts once (`breach_criticals`, `0x10037E7A`): while the attempt
  count is below a fresh draw of `0..5`, draw `0..100`; below 20 with an assignment in the section is a critical
  (12 destroys the section). Every draw is the 127-entry table random's. Ideal draws give one blow **at least one
  critical with `P1 = 103636/390625 = 0.2653`, and 0.302 criticals on average** (no depletion).
- **What the client draws** (`bolts.rs`): each ballistic projectile as a hot tracer streak sized by its damage, a
  machine gun's the smallest (450 units long, a 1.5-unit core, no light; anything under 1.5 damage takes it, so a
  third of a unit draws exactly as the whole round did), and the two muzzle effects at the hardpoint for each.
- **The loops** (ADR 0275; `Lmg loop HQ` the Inner Sphere gun's, `HMG Loop HQ` the Clan gun's): measured from the
  WAVs after their loop starts (`shots2.py`, the envelope's spectrum and its onsets in the lane's scratch): **a
  shot every 120 ms in both**, 8.35 and 8.32 a second (the envelope's strongest line; the Inner Sphere loop's
  onsets 404 in 48.4 s, gaps 100 to 140 ms; the Clan loop's shots are bursts of several transients each, its
  strongest line 8.32 Hz too).

## The rule

`mercs_sim::machine_gun_rounds`, Enhanced's column from 138. **Above the recovery**: the records, the pace and the
cadence loop are untouched, so a machine gun opens, fires and recycles as before (one trigger event, one unit of
ammunition, one recycle a cycle) and that cycle's one projectile is the unit's first round.

- **Three rounds leave the barrel**: the slot then owes two more (`WeaponSlot::rounds_owed`), which leave **20 and
  40 ticks after the first**, each aimed and placed on its own tick as the first is (the Mech's aim and the aim
  point of that tick), from the same mount.
- **The spacing**: 20 ticks (110.5 ms) is the 60-tick unit over three, an even stream of 9.05 rounds a second
  against the loops' 8.35. The loops' own gap, 21.7 ticks, would break the unit's cycle (22, 22 and 16 ticks); a
  stream at the loops' rate would need a 65-tick unit, which changes the gun's damage a second. The even stream is
  the nearest the tick allows with the unit unchanged.
- **Damage**: each round carries a third of the unit's (`round_damage`), the last what the first two leave: 0.5 is
  0.16666667, 0.16666667 and 0.16666666 in `f32`, which add to 0.5 exactly. Applied to a section in three blows,
  the structure's `f32` arithmetic rounds three times where it rounded once (4.8e-7 at most in the census
  below, against none for the one blow).
- **The critical**: each round's attempts are first gated with `q = (1 - (1 - P1)^(1/3)) / P1 = 0.36811`, so a
  round has a critical with `p = q P1 = 0.0977` and a unit's three rounds at least one with `1 - (1 - p)^3 = P1`,
  today's. **The expected number of criticals a unit rises 10.4 %** (three gated rounds give `3 q = 1.104` times
  one blow's). The gate is a SplitMix64 of the impact's salt (its tick and ordinal), below `q` of `2^32`: it
  draws nothing from the table random. A round is known at its impact as a ballistic round with the machine
  guns' impact and damage (`is_machine_gun_round`; the two guns are every such record).
- **Unchanged**: the heat (none), the bin's count (one a unit), the weapon list's readout, the firing sound and the
  muzzle light (once a unit: only the first round is the cycle's first), the AI's choice of the gun (it reads the
  class). The muzzle effects flash for each round.

## The measure

One behaviour test, `mission_runtime::tests::a_machine_guns_unit_fires_three_rounds_holding_its_damage_and_critical_chance`
(`mercs-sim`, no archive), and the arithmetic's own (`machine_gun_rounds::tests`).

**The burst**: each gun paced as Enhanced paces it, ten units in the bin, the trigger held 900 ticks.

| rule | rounds | ticks of the rounds | units spent | damage a unit | cycle's first |
| --- | --- | --- | --- | --- | --- |
| One (as flown) | 10 | 10, 70, 130, ... 550 | 10 | 0.5 | every round |
| Three | 30 | 10, 30, 50, 70, 90, 110, ... | 10 | 0.16666667 + 0.16666667 + 0.16666666 = 0.5 | the unit's first |

The same for `MGun` and `cMGun`; the heat to the bit.

**The critical census**: 20,000 units, each on a left arm whose armour is gone with four equipment assignments,
eight of structure; one blow of 0.5 under One, three shares under Three, each gated with the salt of its round's
tick; the table random as the runtime draws it.

| rule | units with a critical | criticals a unit | the arm's structure against 0.5 a unit |
| --- | --- | --- | --- |
| One | 0.2727 | 0.3030 | exact |
| Three | 0.2642 | 0.3358 (1.108 times) | within 4.8e-7 |

The share with a critical stays within 0.009 of one round's (the ideal arithmetic says equal; the table random's
127 entries are not independent draws, which is why One's 0.2727 is not the ideal 0.2653); the expected number
rises by about a tenth, as the arithmetic says it must when the chance of at least one is held.

**His own flights** (an instrument kept out of the tree, `mgtracer_replay.rs` in the lane's scratch: a recording
replayed headless into the mission under Enhanced's column with `One` and then `Three`). His five runs of the
evening on `bet1scn1` with `--mech exe00std` all flew configuration `tbr00std` (the client's own log: "player Mech
timbrwlf from configuration tbr00std"), its machine guns in slots 6 and 7, group 1. In
`fleet-e-bet1scn1-20261211-212416` the guns opened 5 cycles each from tick 13,335: 10 rounds under One, 30 under
Three (13,335, 13,355, 13,375, then 13,633...), the bin 400 to 390 under both. In
`fleet-e-bet1scn1-20261211-214552`: 5 cycles, 5 rounds against 15, the bin 400 to 395 under both. (In
`212042` he fired only his lasers.) A recording at 137 replays One as flown; these replays set the rule by hand.

## Recordings, careers, the lever

- One byte after 136's (`save.rs`, `RULESET_VERSION` 138): 0 one round, 1 three (Classic's column 0, Enhanced's
  1). A save that predates it takes its column's and keeps its preset. **A recording made at 137 or older replays
  as flown**: one round a unit. The save fixture's fingerprint moves with the byte (the fixture is Enhanced):
  `0x720f_4c7b_7b03_3451` to `0xcefd_435e_eb81_5c46`.
- **`MERCS_MG_ROUNDS=one` is the lever back** (or `single`, `off`, `before`, `classic`, `original`): one round a
  unit, a Custom flight under Enhanced. `three` (or `tracers`, `triple`, `on`) gives three under Classic, a Custom
  flight. preset_restart's Classic list and the review launcher's Classic block set it to `classic`.

## A net game

The rule lives in the simulation the server runs, so **a served Enhanced match fires three rounds a unit**: each
round is a fired shot of the server's simulation, sent as its own fire event (`FireEvent`, a projectile a tick, as
a pulse laser's second pulse already is), which every client draws. **The wire needs nothing**: no message
changes; a machine gun's fire events are three times as many. The damage and the critical gate are the server's.
A Classic match fires one.

## Not built

- Classic: nothing (a question for him: "Classic too?").
- The recoil (the client's `recoil.rs` runs the cadence loop for its kick): one kick a unit.
- **No still of the three tracers.** Every client self-test with `exe00std` (on `bet1scn1` and on `out1scn1`, 6
  to 13 s, the trigger on slot 0, 3 or 6, group 1 in group fire or not) reported "shots 0 fired by the player",
  under the flown build and this one alike, so its frames are equal; the Catapult on `sol5scn1` and `out1scn1`
  fired 6. Why the Executioner fires nothing in a self-test was not found. The burst above and his replayed
  flights are the evidence; the look is his to fly.
- **The lever back's frames equal the flown build's to the byte** (the dry run's environment, `MERCS_MG_ROUNDS=one`,
  the self-test's stills): `sol5scn1` and `out1scn1` (the Catapult, 6 shots fired, 4 and 6 s) and `bet1scn1` (4,
  4.05 and 4.1 s, nothing fired).
- Not flown.
