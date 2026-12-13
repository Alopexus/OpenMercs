# ADR 0084: A mission record that bound nothing is answered as both builds answer it; spa3 and bet3 end when their enemies are dead

- Status: **Built**, 2026-10-22, wave 5's stage 11, G13; unflown. The number
  is a placeholder until integration, as is `RULE` version 61 (G13 took 58
  at launch; D9's 59 and R12's 60 went in first, so it appends after
  them, and 58 appends nothing). **Both presets**, the owner's rule for these
  faults (stage 10's answers, earlier test records, recorded in
  design review notes, "2026-10-22"): Q8, "killing all three
  hostile mechs on spa3scn1 isn't ending the mission", and Q15, "the win
  condition for bet3scn1 doesn't trigger correctly. I destroyed the rebel
  leader and all of the other hostiles but the mission wouldn't end. Needs
  to be fixed. Win condition on bet5scn1 does correctly trigger."
- Amends [ADR 0078](0078-mcc1-ends-without-the-meeting-an-ammunition-explosion-credited-three-dropships-unseen.md)
  (G12's instrument, `MERCS_MISSION_TRACE`, gains the computer's lines and
  every AI actor that wakes) and the binding rule of
  [`bwd-objective-targets.md`](../formats/bwd-objective-targets.md).

## Context

His flights: `scratch-owner-review/wave5-stage10-e-spa3scn1-20261022-170926`,
`-171022`, `-171825`, `-172041` and `wave5-stage10-e-bet3scn1-20261022-173238`
(215 s) and `-180018` (22 s), all Enhanced, on `wave5-stage10.exe`; and
`wave5-stage10-e-bet5scn1-20261022-173743`, the one that ends.

## Measured

**Every flight replayed with no window and traced** (`--replay-check` in
each flight's own launch environment, `MERCS_MISSION_TRACE=1810`,
`MERCS_ACTOR_TRACE=905`), on the stage 10 build and on this lane's; every
checkpoint matches on both (36/36, 243/243, 36/36, 113/113, 215/215,
21/21, 109/109).

**spa3scn1.** The player's group 0 holds eight records. Mandatory are the
bootstrap and record 5, "Destroy all enemy Mechs", a **shown** reach of
`spa3gou1`, a marker at (400,000, 400,000, -400,000) no pilot reaches:
record 7, a control, grants it once records 1 to 4 have all succeeded.
Records 1, 3 and 4 destroy `spa3ens1`, `spa3ens3` and `spa3ens4` (the
Commando, the Crab and the Flashman). **Record 2 destroys `spa3ens2`, a
resource the scene includes that holds only `REV` and `DTBL` chunks**: its
spawn chunk (`GPS`) is gone, so it places no actor and nothing registers
under its name; the record binds nothing.
This project kept a record that bound nothing pending, so record 7 never
fired and record 5 held the end. In `-172041` he destroyed the three at
14 s, 69 s and 79 s (tick 14,386) and flew on to 114 s; in `-171022` the
third died at 116 s (tick 20,926), and at 241 s (43,622) group 5's timer
(record 3, 240 s) fired its scripted nuke (record 2, `0x1000`), which
destroyed group 5's invisible blast anchor (`DUMBFUCK`, "Enemy mech
destroyed"), and record 6 of the player's group, a control that fails group
0 once that nuke has gone off, **failed the mission**. The authors' design:
destroy the three in four minutes or the station is nuked.

**The "Enemy contact detected" at two minutes** is the computer's line 26,
*Enemy power-up detected*, and not a new contact: the Flashman (group 4)
restarting after a heat shutdown, already on the radar (contact flags
`0x2400`, nothing hiding it), at 84 s in `-171022` (2.4 km away) and at 62 s
in `-172041` (213 m). The instrument names each line and each AI actor whose
dormant bit clears. Group 5's two actors, the nuke's anchors (`DUMBFUCK`), carry `0x0800`
(off the radar and the target keys) from their spawn records, as the
original authors them.

**bet3scn1.** The same shape. Mandatory are record 1, a shown reach of
`bet3gou1` at (4,000,000, 400,000, -400,000), granted by record 9 once
records 2 and 3 (`bet3ens1`, `bet3ens2`) succeed, and record 4, the same,
granted by record 10 once records 5, 6 and 16 succeed. **Record 5 destroys
`bet3ens3`, again an included resource of `REV` and `DTBL` alone**: it
binds nothing. (The 8-bit build's own archive holds the same two records,
and nothing in either scene registers under either key there.)
In `-173238` record 1 was granted at 110 s (19,892) and record 6 succeeded
at 156 s (28,233), his last kill; record 4 held the end to the flight's
close at 215 s. bet5scn1 authors the same table, its record 5 bound to an
actor (`bet5ens3`), and ends: his flight at 108 s (19,543).

**Not a stage 10 change.** The rule dates from 2026-08-16 (the binding's
first build, `b10f7c9a`), and every variant holds the end the same way:
his `-172041` flight with R11's start authored (version 54's byte cleared)
matches all 113 checkpoints and runs on; with W15's walls as before (version
55's byte cleared) it drifts at 1 s (the walls change the first contacts)
and record 5 holds throughout; the archive's cave in place of L11's cannot
replay his recording (it collides with L11's sheets), so the archive
harness flies it: with the three Mechs destroyed at tick 400 the end holds
until the nuke fails the mission at 43,623 (`mission_holds`). bet3's
Panther (`bet3ens1`, group 1, opposing; the start R11 moves beside its
building) is bound by record 2, which succeeded when it died at 110 s
(19,892) in his flight; it holds nothing.

## Read in both builds

16-bit `mercsw.dll` and the 8-bit `MERCSW.DLL` (unpacked), Python and
capstone, nothing committed.

- **The bound count is the registrar's alone.** The loader `0x1003FCA0`
  zeroes each record's count byte `+0xEE` (`0x10040264`); the registrar
  `0x1004045B` raises it, for a record whose state is 7 (activated by its
  key), whose key matches, whose kind meets the registration's mask, below
  forty; nothing else writes it.
- **The evaluator** (16-bit `0x1004154A`, 8-bit `0x1002F230`) opens its
  target flag at 1 (16-bit `0x10041550`, 8-bit `0x1002F243`) and the
  protect arm's "every target destroyed" flag at 1 (`0x10041557`,
  `0x1002F248`). Each arm that asks the targets loops `i < count`: destroy
  (kinds 1 and 2, 16-bit `0x100416C8` through the table `0x100421D2`; 8-bit
  `0x1002F33D` through `0x1002FAB8`, its `test al, al; jbe` skipping the
  loop at zero), protect (`0x10041727`, `0x1002F388`), discover
  (`0x100417AD`, `0x1002F3F0`), group discovery (`0x10041810`), reach
  (`0x100418FB`, `0x1002F4D3`; its sequencing gate ANDed in before the
  loop) and leave (`0x100419E9`, `0x1002F45D`). **With nothing bound no loop
  runs and the flag stays 1**: the second switch's default
  (`0x10042164`, `0x1002F946`) writes status 5, success on the record's
  first evaluation; the protect arm, not expired, finds "every target
  destroyed" still 1 and writes status 6 (`0x10042158`, `0x1002F683`),
  failure on its first evaluation. The group loop evaluates every record
  whatever its state (`0x10042255`).

So both builds complete spa3's record 2 and bet3's record 5 on the first
pass, and each mission ends on the pass its last hostile dies.

## Decision

A **recovery in both presets**. `mercs_sim::unbound_targets::UnboundTargets`:
`Recovered` (both columns) answers a record that bound nothing on its first
evaluation as both builds do (success, protect a failure); the reach gate
still holds a gated record. `Pending` keeps it pending for good, this
project's rule before. The runtime asks it before the per-target answer
(`MissionRuntime::unbound_targets`), so `targets::evaluate`, which has no
answers to combine, is unchanged. `Rules::unbound_targets`, **`RULE`
version 61** (a placeholder), one byte; a career saved before it takes the
column and keeps its preset; a recording made before it replays with
`Pending`; `MERCS_UNBOUND_TARGETS=pending` is the control (the flight reads
Custom).

**After.** His flights brought to version 61 (the byte appended, all else
as recorded): `-172041` ends at 79 s (tick 14,386) as the Crab dies, the
star succeeded, and matches all 113 checkpoints (the recording ran on past
the end); `-171022` ends at 116 s (20,926) and drifts at 242 s, where the
nuke no longer fails it; bet3 `-173238` ends at 156 s (28,233), his last
kill, and drifts there. With the byte at 0 all three match every
checkpoint, as recorded. The archive harness (`mission_holds`, asserting):
spa3, bet3 and bet5 with their hostiles destroyed at tick 400 end at 401,
402 and 401 under `Recovered`; under `Pending` spa3 fails at the nuke
(43,623) and bet3 never ends, bet5 ends at 401.

## The census

`mission_holds::every_record_that_bound_nothing`: of the 108 mission
scenes' records whose kind asks its targets a question, **406 in 58 scenes
bind nothing**: 394 whose key no resource of the closure registers, 10
whose key's registrations carry no kind the record asks for (sig2are1's
statics register 0 and `0x4`, protect, never `0x3`), 2 keyed `Null`. **370
of them are in the 40 `mis*` templates**, whose keys a random contract's
generated resources supply; a random contract assembles `ran1scn1` with
them, and the client's `random_contracts_bind_their_records` (since 2026-12-08 a block of
`random_contract_missions_assemble_with_enemies_and_objectives`) counts what
is left there. **36 in 18 campaign scenes**, each flown idle for 20,000
ticks under both rules in lockstep
(`every_scene_that_bound_nothing_idle_under_both_rules`): **13 move**, none
ends sooner or later:

| Scene | Record(s) that bound nothing | What moves under the recovery |
| --- | --- | --- |
| spa3scn1 | 0.2 (`spa3ens2`, optional) | succeeds at once; the mission ends with the three Mechs |
| bet3scn1 | 0.5 (`bet3ens3`, optional); 6.1, 7.3 (other groups) | 0.5 succeeds at once, the mission ends with the hostiles; group 6's record 1 (`bet3are1`, which timed out at 201 s in his flight) succeeds at once and its record 2 activates |
| sig2scn1 | 0.8 (`sig2are1`, optional) | succeeds at once, and groups 3 and 4's record 2 (destroy the player's star, any of 0.2, 0.8, 0.10) activates at once; group 3 fields no actor, and group 4's Phantom stays held where it stands (state 10): his three stage 10 sig2 flights brought to 61 match every checkpoint (357, 87, 12) |
| mcc1scn1 | 4.1, 5.1 (`mcc1are6`); 8.3; 3.5 | groups 4 and 5's record 2 activates at once: the two raiders beside the start attack from the first tick (below) |
| mcc7scn1 | 0.3, 0.15 (protect, optional); 0.11, 0.16 | under both builds' rule 0.3 and 0.15 fail at once; corrected, both are bound to the POW camp and stand (below); 0.11 and 0.16 succeed, hidden, silent, revealed by nothing |
| dom1, dou1, iva5, mcc4, mcc5, rec1, sol3, tra3 | optional records of the player's | succeed at once; nothing the end waits on |
| dow2, mou1, myb1, tra4, wou1 | | nothing in 20,000 ticks (dow2's and mou1's are mandatory but depend on themselves and are granted by controls; wou1's three protects of `wou1are2`, a resource the archive lacks, wait on their groups' reach) |

None of the 13 is a mandatory record of the player's group except
spa3's and bet3's through their controls, which is the fix.

**A correction of this ADR's first table (the coordinator's check).** The
diagnostic first printed each AI actor's chassis by its AI slot; the
assembly's chassis list counts the player first, so every chassis it named
was its neighbour's. By the actor's own index: spa3's three are the
Commando, the Crab and the Flashman (as written above), bet3's Panther is
group 1 (`bet3ens1`); **sig2's Nav Gamma holds group 5's `kitfox`, the Kit
Fox, which the HUD names Uller** (record 0.9, "Clear the Dropship of
enemies", `sig2ens5`, at (-76,000, -185,000)), group 4 is a Phantom at
(-261,900, 95,000), group 2 a second Kit Fox and group 1 a Fire Moth, as the
owner saw it; mcc1's raiders are a Javelin (group 4) and a Commando (group
5), the rebel command (group 3) a vehicle, and the hunter of group 9 a
Jenner.

### mcc1 under the recovery (the coordinator's follow-up)

mcc1scn1's groups 4 and 5 are two raiders beside the player's start (a
Javelin 200 m off, a Commando 100 m off). Their record 1 orders them to
destroy `mcc1are6` within 35 s; `mcc1are6`'s statics register only the
protect kind (masks 0 and `0x4`), so the record binds nothing, and both
builds complete it on the first pass: record 2, destroy the player's star,
is their order from the first tick. This project held record 1 pending
until its 35 s ran out, and the raiders stood idle (state 0, no quarry)
until then or until shot. His two stage 10 flights
(`wave5-stage10-e-mcc1scn1-20261022-154558`, the meeting skipped, and
`-163521`, the meeting made) replay at version 57 to every checkpoint (203
and 235); brought to 61 they **part at the first checkpoint (1 s)**: at
tick 181 both raiders are already in state 3 with the player as their
quarry (the Javelin at manoeuvre 3, the Commando at 2), where the recording
has them at state 0 with none, and his opening, which shot the standing
Commando at 10 s and the Javelin at 26 s, no longer meets them. A recording
cannot say how he would have fought raiders that come at him, so **mcc1 was
flown by a script under each preset's whole ruleset** (the client's
`mcc1_is_won_both_ways_in_both_presets_under_the_recovery`, built as a
replay builds a mission): the raiders destroyed at 400 ticks, the two enemy
Mechs, the meeting made or skipped, and the Jenner that hunts the rebel
command (group 9, the player's optional record 21) destroyed as its hunt
begins, as he did each time (141 s, 199 s). **Every run wins** (Classic and
Enhanced, meeting skipped and made, every rule): skipped at 11,101, made at
11,041. Left alone, the Jenner decides a race between the command and Nav
Delta, and loses the command in two of the four runs under the rule before
and three of four under the recovery (Classic skipped 8,809 before;
Enhanced made 9,878 before; Classic made 9,929, Enhanced skipped 8,363,
Enhanced made 7,814 after): the race is the table's, left to the pilot
(record 10, "See Rebel Command safely to Nav Delta"). G12's archive test
`mcc1_ending` now flies the same defence and reads as before (primaries
11,062 and 11,101 skipped, 11,041 made).

### mcc7's POW Barracks: a protect that guards nothing (a correction, both presets)

The owner, told mcc7's two optional protects fail at the first second
under both builds' rule: "probably a safe bet that optional objectives
shouldn't be failing at tick 1", and after: "lets determine what mcc7's
first protect order is supposed to be assigned to, and match it up
accordingly (likely another titanium bug to fix) and for the POW barracks,
lets not have it fail at the 1st tick then, if it's an objective that shows
up only later [...] it shouldn't fail early, irrespective of the original's
rule".

**What they name.** mcc7scn1's table is mcc4scn1's, record for record, with
every `mcc4` key renamed `mcc7`: the scene includes `mcc7usr1`, `mcc7ens1`
to `5`, `mcc7nav1`, `mcc7gou1` to `6` and so on, but for its areas it
includes mcc4's own (`mcc4are1`, `2`, `4`, `5`): `mcc7are1` and `mcc7are2`
exist in the archive and no scene includes them, and `mcc7are3` exists
nowhere. `mcc7are1` is a near copy of `mcc4are1` (33 protected statics with
hit points against 32, two of 250 and the rest 25). The 16-bit mcc4scn1
binds the same two records, record 3 (optional, hidden) and record 15 ("Do
not destroy POW Barracks", mandatory and shown there), to all 32 of
`mcc4are1`'s buildings, which the 16-bit archive authors protect. **The
8-bit build's own archive settles it**: its mcc7scn1 includes `mcc7are1`
(and `mcc7are2`, `4`, `5`), and there `mcc7are1` and `mcc4are1` alike
author **three** buildings as protect targets (kind `0x6`) and the other 30
as discoverable (`0x8`); its mcc7's records 3 and 15 bind those three, at
(60,160, -87,774), (38,933, -56,902) and (51,150, -56,902). The 16-bit
`mcc4are1` that mcc7 places holds buildings at the same three places. So
**both records were meant for the camp's three barracks**; the 16-bit
mcc7scn1 includes mcc4's areas in place of its own (a Titanium data fault)
and binds nothing. The evidence is the 8-bit archive's own binding, the
table's one-for-one renaming and the positions: it is as sure as a data
reading gets. Record 15 is hidden in mcc7,
and nothing shows it: control 17 is `0x100000`, which grants it success
when group 1's record 4 succeeds, not a reveal; its tokens are empty, so
neither its failure nor its success is spoken or reaches the debrief.

**Built.** A third value of the same byte, `UnboundTargets::Corrected`,
the column in both presets: a protect that bound nothing is asked as a
protect with nothing lost (it waits for its deadline and then succeeds, as
a protect settles; with no deadline it stays pending, as every protect
without one does), every other kind answered as both builds; and
`unbound_targets::REBINDS` binds mcc7's records 3 and 15 to the three
barracks of `mcc4are1` the scene places (`MCC7_POW_BARRACKS`, by place; the
assembly report now carries every registration by key; the client binds
after setting the rule). `MERCS_UNBOUND_TARGETS=
recovered` keeps both builds' rule, `pending` this project's before.
`mission_holds::mcc7s_pow_barracks_fail_only_when_destroyed`: under
`Corrected` both records bind the three barracks, stand through 20,000
idle ticks, and fail on the step one barracks is destroyed; under `Recovered`
both fail at the first pass; under `Pending` both bind nothing and wait.
Recovered against Corrected over the 18 campaign scenes idle: only mcc7
moves. mcc7's record 16 ("Destroy any Draconis DropShips", `mcc7are3`,
nowhere, in either archive) and 11 (`mcc7are2`) are destroys: they keep
the recovery (succeed at once), hidden and silent; nothing reveals them (no
visibility control in the table). In the 8-bit archive 11 binds nothing
either and 16 names nothing; mcc4's record 16 binds the DropShip
(`mcc4are4`), which mcc7 also places; left as authored.

**Every protect that binds nothing** (the census): mcc7's 0.3 and 0.15
(bound to the barracks), wou1's groups 1, 2 and 3 record 2 (`wou1are2`, in no
archive: they stay pending once active instead of failing their groups),
and 94 in the `mis*` templates, which a random contract binds (none
unbound over 25 contracts).

## The records that decide on their first pass (for the census lane)

Under `Corrected`, the records known to succeed on their first evaluation
because they bind nothing (none fails): spa3 0.2; bet3 0.5, 6.1, 7.3; sig2
0.8; mcc1 4.1, 5.1, 8.3, 3.5; mcc7 0.11, 0.16; dom1 0.18, 3.1, 4.1, 5.1;
dou1 0.3, 0.4; iva5 0.12; mcc4 0.6, 0.11; mcc5 0.5, 0.6; rec1 0.2; sol3 0.4,
0.5; tra3 0.14; myb1 0.10 (`Null`); tra4 0.13 (leave); dow2 0.1, 0.2 and
mou1 0.9 bind nothing but depend on themselves, so never activate. Each
activates on its own dependency, so "first pass" is its activation's, and
another group's reach (dom1 3.1 to 5.1, mcc1 3.5) still waits for the
sequencing gate's turn.

## Consequences

- spa3 and bet3 end when their hostiles are dead, in both presets; bet5 is
  unchanged. mcc1 is won both ways in both presets; its two raiders attack
  from the start, as both builds send them. mcc7's POW Barracks protects
  stand until a barracks is destroyed.
- sig2scn1's groups 3 and 4 take their order at the first tick, as both
  builds give it, and nothing a pilot sees moves (his three sig2 flights
  match every checkpoint at 61). The standard run's recordings, all made
  before version 61, replay unchanged (every one of the 11 matches all 70
  checkpoints). The sheet tests that write their own sig2 recording pin
  `Pending`.
- The soak (lut4scn1) has no record that binds nothing.
- `MERCS_MISSION_TRACE` now also writes each computer line spoken and each
  AI actor whose dormant bit clears (its group, place, distance and
  whether its flags hide it from the radar).
- Not built: the group-discovery kind's (`0x20`) second condition, every
  other mandatory record of its group at status 5 (`0x1004186E`), is not
  modelled for any `0x20` record, bound or not; no shipped `0x20` record
  binds nothing.
