# ADR 0088: Every mission record that decides on its first evaluation, censused; mcc7's POW Barracks shown when they fail

- Status: **Census measured; one correction built**, 2026-10-23, wave 5's
  stage 11, G14; unflown. The number is a placeholder until integration.
  **No `RULE` byte**: the correction changes only a record's visibility,
  which no checkpoint and nothing the simulation steps reads, so no
  recording moves; a lever, `MERCS_HIDDEN_FAILURES=authored`, keeps the
  rule before. Both presets.
- The owner (stage 10's answers, design review notes,
  "2026-10-22"): "for the POW barracks, lets not have it fail at the 1st
  tick then, if it's an objective that shows up only later when upon
  achiving a prior objective, it shouldn't fail early, irrespective of the
  original's rule (quite possibly another titanium bug, there were many of
  them). Same goes for any other objective tasks that fail or succeed on
  tick 1, find the reason, and we'll fix it." Then, told mcc7's "Do not
  destroy POW Barracks" is never shown in mcc7: "If it's authored as a
  hidden objective we'll keep it hidden until failed. I presume that the
  mission briefing explicitly states that destruction of the POW barracks is
  a lose condition?"
- Builds on [ADR 0084](0084-a-record-that-bound-nothing-is-answered-spa3-and-bet3-end.md)
  (G13's rule for a record that bound nothing, `RULE` 61, and mcc7's
  barracks bound from the 8-bit archive).

## The census, measured

**The instrument** (`mercs_app::objective_census`). A built mission is
flown idle, the player's Mech kept whole, and every step every record that
went from pending to a result inside that step (activated and decided on
the same pass: its **first evaluation**, as the evaluator stamps its start
on it) is named with what decided it, read from the state the evaluator
read: the default arm (a bootstrap, an effect), a control applying itself,
another record's control setting it, nothing bound (G13's rule), its bound
targets (each one's answer, with the asking group's anchor's distance and
the radius for a proximity question), or its clock. Beside it, after the
first step and at the last, every record still pending is asked what its
first evaluation would answer now, by the same arms and the reach gate
(`prospective`): a record that decides at once whenever it is released,
however late. A row per record (scene, group, record, kind, shown or
hidden, requirement, deadline, dependencies, key, targets bound,
description, success and failure tokens, the tick, the change, the decider,
every record that names it, its status and its star's at the end).

**Three runs.** (1) The client's census
(`every_record_that_decides_on_its_first_evaluation`): every campaign scene
(68, the `mis*` templates left out) built as the client builds a flight,
under `Ruleset::CLASSIC` and `Ruleset::ENHANCED` pinned as a replay pins
its recording's, 20,000 idle ticks each. (2) The archive harness's
(`mission_holds::the_first_decisions_of_the_archive`), the same scenes
assembled with the shipped stand-ins, once from the 16-bit archive and
once from the 8-bit build's own (`MERCS_PRJ` pointed at it), with a row for
every record's table, so the two archives' records stand side by side.
(3) 25 random contracts as generated (5 years x 5 seeds, as G13's binding
census), each under both presets'
(`every_random_contract_record_that_decides_on_its_first_evaluation`).

**Classic and Enhanced agree record for record** (the same rows, the same
ticks), and the archive harness agrees with the client on every row.

| What | Per preset |
| --- | --- |
| Bootstraps (`0x10`), the default arm, tick 1 | 393 (68 the player's) |
| Effects (`0x1000`, the scripted nukes), on activation | 2 |
| Controls applying themselves, on activation (none at tick 1) | 9 |
| Set by another record's control while pending | 2 (lut2 0.7, tra4 0.15) |
| **Bound nothing, succeeded at tick 1** | **20** (17 the player's, all hidden and optional; 3 other groups') |
| **Their targets answered at tick 1** | **3** (the player inside a reach's radius from the start) |
| Would decide at once if released (nothing bound) | 7 (5 never released: self-dependent labels a control grants) |
| Would decide at once if released (where the player stands) | 14 (returns to the start's marker, a Nav beside it) |
| Timers deciding on their first evaluation | none |
| Failing on their first evaluation | none (mcc7's two protects stand since G13's binding) |

**Random contracts**: no record but the bootstraps decides at its first
evaluation; the one record that would is each contract's hidden, mandatory
"Dustoff Site: Nav Omega", a reach of the start's own marker, which
succeeds the pass it is released if the pilot is still there (five idle
contracts of seed 65000 released it after failing, 30 to 82 s in).

**The 8-bit archive's same records.** Every census record's table row
(kind, key, shown or hidden, requirement, deadline, dependencies, control
target, description, tokens) and its bound count are the same in the
8-bit build's archive; the resources behind each unbound key are the same
there (`spa3ens2`, `bet3ens3`, `dou1ens2`, `dou1ens3`, `mcc4ens1`,
`mcc5ens2`, `mcc5ens3`, `rec1ens2`, `sol3ens4`, `sol3ens5`: `REV` and `DTBL`
alone in both). So **none of these is a Titanium fault**: they date from
the 1997 data, and both builds decide them alike. The one Titanium fault
of this kind is G13's mcc7 `mcc7are1` (the 16-bit scene includes mcc4's
areas). The archive harness cannot fly the 8-bit archive idle as a
comparison: it does not nominate the 8-bit scenes' player's group as the
16-bit ones' (every enemy's "destroy the player" reads as the player's), so
only its tables are compared.

## Read in both builds

What a record that decides at once does is G13's reading (ADR 0084: the
target flag opens at 1, no per-target loop runs on a zero bound count,
the default arm writes 5). Three things more, for what the pilot sees:

- **The result announcer** (16-bit `0x10040FBE`, 8-bit `0x1002EDB0`) runs
  for the player's group's records only, once each; it formats
  "%s successful" or "%s failed" (16-bit `0x1009C550`/`0x1009C560`, 8-bit
  `0x1006A980`/`0x1006A9A0`) with the record's description, and **posts an
  empty line when the record is hidden** (its test of `+0x74`, 16-bit
  `0x10041097`, 8-bit `0x1002EE6F`), but **commits its sound whatever the
  visibility** (16-bit `0x10010B21`, 8-bit `0x1000B880`). So a hidden
  record that decides at tick 1 is heard if its token names a sound:
  dom1scn1's 0.18 (`gene023S`) is the one in the census.
- **The in-flight objective list** (16-bit `0x1006842B`) lists the player's
  group's records whose `+0x74` is set (`0x100685A5`) and skips the rest.
- **Nothing shows a hidden record when it fails.** `+0x74` is written by
  the loader (`0x1003FF2E`), the visibility control's arm
  (`0x10041D0C`/`0x10041D38`) and its networked twin (`0x100426D3`), and
  by nothing else; the result writer (`0x100424DD`) leaves a hidden record
  out of the debrief ([campaign-mission-result.md](../behavior/campaign-mission-result.md)).

## The classes, for the owner

1. **An enemy the authors removed, still counted** (both builds; intent
   recoverable from the data: the resource keeps its name and its `DTBL`
   but lost its spawn chunk): spa3 0.2, bet3 0.5 and 7.3, dou1 0.3 and 0.4,
   mcc4 0.6, mcc5 0.5 and 0.6, rec1 0.2, sol3 0.4 and 0.5. Hidden and
   silent; where a control counts them (spa3 0.7, bet3 0.10, dou1 0.9, sol3
   0.6, mcc4 0.14) the mission's kill count is one or two short of what it
   names, which is the end the authors meant. **Proposed: keep** (as both
   builds; spa3 and bet3 are G13's fix).
2. **An order released at once** (both builds): an AI group's first order
   asks it to destroy an area whose buildings register as protect targets
   only (sig2 0.8 for groups 3 and 4, mcc1 4.1 and 5.1, mcc1 8.3 later), or
   an area nothing registers (bet3 6.1), or the player's group's hidden
   trigger the player starts inside (wol3 0.1 and wol5 0.1, a 5 km reach
   whose marker is 3.4 km from the start: group 1's five Elementals take
   their attack order at once). No recoverable intent beyond "now".
   **Proposed: keep** (the owner kept mcc1's and sig2's).
3. **A hidden record with nothing after it** (both builds; silent, unseen,
   nothing depends on it): mcc6 0.1 "Goto Nav Chi" (the start is 8.7 km
   from Nav Chi, inside its 10 km), iva5 0.12 (keyed `iva3gou6`, iva3's
   marker, not in iva5), mcc4 0.11 (`mcc4are2`, protect-only statics), mcc7
   0.11 (`mcc7are2`, not included) and 0.16 "Destroy any Draconis
   DropShips" (`mcc7are3`, in neither archive; mcc4's twin binds the
   DropShip mcc7 also places), tra3 0.14 (keyed `null`). **Proposed:
   keep**; mcc7 0.16 could be bound to the DropShip as mcc4 binds it, which
   nobody would see (it is hidden).
4. **Heard at the first second**: dom1 0.18, a hidden discover of the
   Leader (`dom1ens6`, the Timber Wolf at (59,000, 8,200)), whose
   registration carries no discover bit, so it binds nothing and succeeds
   at once, and both builds play its success line, `gene023S`, as the
   mission opens. The same key binds the Leader for "Destroy Leader" (0.9)
   and group 4's records, so the intent (inspect the Leader) is
   recoverable from the table. **Proposed: ask** (bind it to the Leader as
   a discover, so the line plays when he is inspected; or keep).
5. **Meant to decide at once**: 393 bootstraps, the 2 nukes, the controls,
   dow2's, mou1's and myb1's shown labels ("Destroy Supply Ship", "Destroy
   All Enemy Mechs", "Defend HPG", "Protect friendly mech"), which depend
   on themselves, are never released and are granted by controls, and the
   14 returns to a marker at or beside the start ("DropShip Wild-Ride",
   "Nav-Beta", "DropShip at Nav Delta", bet4's "Nav Beta" 7.1 km off inside
   its 10 km), which succeed at once only if the pilot is there when they
   are released.

## mcc7's POW Barracks: hidden until failed (a correction, both presets)

**The briefings.** mcc7brf1's orders say nothing of the camp, the
barracks or prisoners: "DCMS spies have told us that Tai-sa Michaels has
ordered his Amphigean Light Assault Regiment to destroy as much of
Proserpina Capitol as they can before they pull out. They must be stopped.
You will escort a depleted tank platoon into the city." Its summary line:
"DESTROY all ENEMY 'MECHS. IDENTIFY the RISING SUN HOTEL to ACTIVATE the
REBEL INFANTRY PLATOON." and its one objective "Target: DESTROY ALL ENEMY
'MECHS". mcc7brf2 holds no text (its chunks are `SDSC` and `SUPS`, the
briefing's environment). mcc4brf1's (the same camp, where record 15 is
shown and mandatory): "there is still a P.O.W. camp in the middle of the
city. We're sending in rescue trucks to get those men out, and you have to
protect them." and "ESCORT the RESCUE TRUCKS to the P.O.W. camp and back to
the COMMAND POST. Make certain that the trucks and the P.O.W.s in the
BARRACKS get away safely." So **mcc7's briefing names no lose condition for
the barracks**; mcc4's asks for the prisoners' safety, without saying
their loss ends the mission (its table makes it one). The briefing videos'
speech (`mcc7brf1`, 6.7 s; `mcc4brf1`, 10.0 s) was not transcribed: no
speech recogniser on this machine reads it (Windows' dictation returned
nonsense); `mcc7brf1`'s frames show a building and a Mech.

**Built.** `mercs_sim::hidden_failures`: `REVEALS` names mcc7scn1's group 0
record 15 (protect, as the table authors it; the rule checks the kind and
that it is hidden); `MissionState::shown_on_failure` carries it; the pass a
named record fails, it is shown, so the objective list (Classic's
objectives display and Enhanced's), the HUD rows and the debrief carry it,
"Failed". While it holds it stays hidden, as authored. Record 3, its twin,
has no description and stays hidden. The client names it as the mission is
built (`hidden failures: Shown, 1 record(s) here ...`);
`MERCS_HIDDEN_FAILURES=authored` keeps it hidden, as both builds. Its
tokens are empty, so it is still not spoken. Optional, so destroying a
barracks still does not fail the mission.

**Measured.** `mission_holds::mcc7s_barracks_record_is_hidden_until_it_fails`
(both rules): record 15 active and unlisted through 20,000 idle ticks; a
barracks destroyed, it fails on the next pass, listed "Do not destroy POW
Barracks (optional): Failed" under `Shown` and unlisted under `Authored`;
the star runs on. Self-test frames of mcc7 in both presets
(`MERCS_SELFTEST_DESTROY_BOUND=0.15` destroys the first barracks the record
binds, `MERCS_SELFTEST_OBJECTIVES=1` opens Classic's display): before,
after, and after under `authored`.

**Beside it, mcc4.** In the 16-bit archive mcc4scn1's own "Do not destroy
POW Barracks" (record 15, shown and mandatory) and its hidden twin (record
3) bind all 32 of `mcc4are1`'s buildings, which that archive authors
protect; the 8-bit archive's bind the 3 barracks (the harness's tables:
32 against 3). So in Titanium destroying any building of the camp fails
mcc4. Put to the owner; nothing built.

## Consequences

- Nothing in the census is changed: the classes and their proposed fixes
  wait for the owner (the brief: build nothing beyond the barracks until
  he has read the list).
- mcc7's record 15 is seen when a barracks falls; no recording moves (no
  mcc7 flight exists, and visibility is in no checkpoint).
- `MERCS_SELFTEST_DESTROY_BOUND` and `MERCS_SELFTEST_OBJECTIVES` are
  self-test levers only.

## The owner's answers, built (G14's follow-up, 2026-10-23)

His answers (design review notes): "1. tie it to
the leader. 2. Keep that. 3. That sounds good to me, yes. 4. It should be
narrowed to the 3 barracks, yes. 5. That all sounds fine, keep the
originals." So wol3's and wol5's triggers, mcc7's barracks as built and
every other class stay as they are; two bindings are corrected, both
presets, as `unbound_targets::CORRECTIONS`, applied by
`unbound_targets::correct` as the client builds the mission
(`binding corrections: Corrected, ...`), `MERCS_BINDING_CORRECTIONS=authored`
binding as both builds. `Rebind`, the table G13 began, gains two fields:
`any_mask` (bind whatever the registration's mask) and `narrows` (replace a
binding with the registrations its places name).

**dom1's Leader.** Why it bound nothing: the Leader's spawn record (`GPS`
in `dom1ens6`) authors the registration mask `0x6`, as every enemy of
dom1 does (`dom1ens1` to `dom1ens6`), in the 16-bit archive and the 8-bit
build's alike; the registrar binds only where the normalised masks meet
(`0x7` against the discover's `0x8`), so nothing a mission can author
binds a discover to him. The same key binds him for "Destroy Leader"
(record 9) and group 4's records. Inspection identifies any actor in range
whatever its mask (the sensor path's request arm), so record 18 bound to him
succeeds when he is inspected. Measured
(`mission_holds::dom1s_leader_record_succeeds_when_he_is_inspected`):
authored, it binds nothing, succeeds at tick 1 and its line (`gene023S`,
sound 120) is committed at tick 1; corrected, it binds the Leader, is
active after 2,000 idle ticks with no line, and on the step the player
inspects him (tick 2,002, `NewlyIdentified`) it succeeds and its line is
committed then. The census (both presets, the client's and the harness's)
moves dom1 0.18 from "first, tick 1, nothing bound" to active, bound 1.

**mcc4's barracks.** `CORRECTIONS` narrows mcc4scn1's records 3 and 15
from `mcc4are1`'s 32 buildings to the three at `MCC7_POW_BARRACKS`.
Measured (`mission_holds::mcc4s_barracks_record_fails_only_for_a_barracks`):
authored, a non-barracks building of the camp destroyed fails both records
and the mission; corrected, the same building leaves both active and the
mission running, and a barracks destroyed fails both and the mission. The
census: records 3 and 15 bound 32 authored, 3 corrected, both presets.

**No `RULE`.** The owner's three mcc4 flights
(`wave5-stage3-e-mcc4scn1-20261016-171018`, `-171547`,
`wave5-stage9-e-mcc4scn1-20261021-204732`) replay to every checkpoint
(80, 20, 93) with the narrowing as without it, and their mission traces
differ only in the records' target lists (no building of the camp fell);
no dom1 flight exists, and an objective's line is in no checkpoint. A
lever, as `hidden_failures` has.
