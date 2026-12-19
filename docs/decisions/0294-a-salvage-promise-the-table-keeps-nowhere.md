# ADR 0294: A contract's salvage promise the original's table keeps on none of its missions is kept on its first

Status: built, unflown (2026-12-19). **A departure in both rulesets**, Classic and Enhanced, on the owner's
decisions of 19 December 2026. No `RULE` version: the gate is the career's debrief, not the simulation. No save or
protocol change. In co-op the commander's career settles, so the host's build decides.

## What was found

Keying the debrief's salvage gate on the scene a contract flies (the original's own reading, career `+0x166`)
left four contracts whose own *ComStar contract evaluation* declares salvage rights while the table compiled
into the original's debrief constructor (`0x1001EDE1`, `docs/behavior/campaign-salvage.md`) refuses the scene
their first mission flies:

| Definition | Scene | Declares | The table's row |
| --- | --- | --- | --- |
| `SIG1CAM1` | `SIG1SCN1` | Salvage Rights: Excellent | `sig` is not in the table: never |
| `MCC1CAM1` | `MCC1SCN1` | Salvage Rights: Poor | `mcc`: missions 3, 4, 6 and 7 only |
| `TRA1CAM1` | `TRA1SCN1` | Salvage Rights: Poor | `tra`: mission 4 only |
| `TRAWCAM1` | `TRA1SCN1` | Salvage Rights: Poor | `tra`: mission 4 only |

The first version of this decision opened all four ("SIG1, MCC1, TRA1 and TRAW should offer the salvage that
their contracts promise in enhanced and in classic"). Reading the briefings afterwards showed the table is
deliberate, mission by mission: it refuses salvage where the unit leaves the field (an evacuation, a retreat, a
raid and run, an escape), works covertly or is in training, and it keeps the TRA contract's promise on `TRA4` and
the MCC contract's on `MCC3`, 4, 6 and 7. Only Sigurd's promise is kept on no mission. The owner's revised
decision: "Yes, follow the original's table and undo TRA1, TRAW and MCC1. The debrief line in classic as well as
enhanced." Sigurd's first mission keeps its salvage.

## The rule

1. **The first mission of a contract whose evaluation promises salvage, and whose missions the original's table
   allows none of, offers the salvage button and its pile.** Today that is `SIG1CAM1` alone. The table
   (`salvage::allowed`) is unchanged; the departure sits above it in `salvage::contract_allowed`, as
   `salvage::a_promise_the_table_keeps_nowhere`.
2. **It is driven from two audited tables.** `terms::promises_salvage` reads `terms::AUDITED`: the definition must
   be a row that declares `Salvage Rights:`, and the contract's own evaluation must declare the same text, so
   another edition's or an add-on's evaluation under the name keeps the table's answer.
   `terms::promise_kept_on_no_mission` reads `terms::AUDITED_SALVAGE_KEPT`: for each of the 13 promises, the
   contract's missions (every definition its success and failure successors reach from the first until the
   contract ends) and how many of them the table allows; the rule takes the rows with none. Nothing is read from
   prose, and no definition is named in the code.
3. **The career mode only**, as the gate is: the original's constructor skips the table outside it, and the
   linear mode's definitions offer no salvage at all.
4. **A generated contract is not touched.** Its evaluation is the generator's ("Salvage Rights: Poor") and its
   gate is the table's `ran` row, which refuses, as the original's does.
5. **Only the definition that carries the evaluation.** Sigurd's later missions (`SIG2` to `SIG4`, the escape
   from the Clan Wolf camp) keep the table's answer, as do the refused missions of every other contract.

| Contract | Missions | The table allows | Its first mission |
| --- | --- | --- | --- |
| `SIG1CAM1` | 5 | 0 | offers salvage (the departure) |
| `MCC1CAM1` | 7 | 4 (`MCC3`, 4, 6, 7) | the table's answer: none |
| `TRA1CAM1`, `TRAWCAM1` | 4 each | 1 (`TRA4`) | the table's answer: none |
| `BET1CAM1`, `BETVCAM1`, `GRA1CAM1`, `IVA1CAM1`, `LUT1CAM1`, `OUT1CAM1`, `SOL1CAM1`, `SPA1CAM1`, `WOL1CAM1` | 3 to 6 | 1 to 6 | the table already allows it |

## The debrief says why

In both presets, desktop and touch, where a won mission of a contract that declares salvage rights offers none,
the debrief's salvage line says why in place of "Salvage: none on this contract.". The reason is read from an
audited table keyed by the scene (`salvage::AUDITED_WITHHELD`), so a second run or a failure branch flying the
same scene carries it too; the five lines are one table (`salvage::WITHHELD_LINES`). The scenes and their reasons
are in `docs/behavior/campaign-salvage.md`. A lost mission, the other career mode, a generated contract and a
refused mission of a contract that declares nothing keep the plain line. The reason rides on the debrief record,
which is not saved.

## The declared quality

"Excellent", "Good" and "Poor" change nothing beyond the yes or no, here as in the original. The original's
modules hold no "Excellent" and no "Good" at all; "Salvage Rights" and "Poor" appear once each in
`MW2SHELL.DLL`, inside the random contract's evaluation template, where they are printed and never compared. The
gate reads the scene's prefix and digit; the pile is every Mech that died as a candidate; what survives a wreck
is its sections' condition and the roll block the simulation writes; whether it can be stored whole is the
candidate's own chance table (`docs/behavior/campaign-salvage.md`). None of them reads the contract.

## Tests

- `a_contract_whose_evaluation_promises_salvage_offers_it` (`mercs-shell`): `SIG1CAM1` with its evaluation
  offers the page's flag, the button and the wreck under Classic and Enhanced; another evaluation under the
  name, none, or the linear mode does not; `BETWCAM1` is unchanged; `MCC1CAM1`, `TRA1CAM1` and `TRAWCAM1` with
  their evaluations offer none.
- `a_won_mission_the_table_refuses_says_why` (`mercs-shell`): the debrief record's reason for the three, for a
  later mission and a failure branch by their scene, and none where salvage is offered, for a lost mission, in
  the other mode, or for a contract that declares nothing, in both rulesets.
- `a_promise_the_table_keeps_nowhere_offers_salvage_in_both_presets` (`mercs-shell`, the archive): each of the
  four, won with a wreck, in both presets: `SIG1CAM1` offers, the other three do not.
- `the_promise_opens_exactly_one_definition` (`mercs-shell`, the archive): every definition of the archive
  loaded as a contract; the gate differs from the table for `SIG1CAM1` alone, and the linear mode offers none.
- `where_the_table_keeps_each_salvage_promise` (`mercs-shell`, the archive): derives
  `terms::AUDITED_SALVAGE_KEPT`.
- `every_refused_mission_of_a_promising_contract_says_why` (`mercs-shell`, the archive): every mission of the 13
  contracts the gate refuses has a reason, the reasons table names exactly their scenes, no offered mission has
  one, and the other mode has none.
- `a_promised_salvage_settles_from_a_save_before_the_mission` (the client, the archive): a company deployed on
  each of the four, saved before launch and loaded, settles a win: Sigurd's with the salvage line and the
  wreck, the other three with their reason and no pile, desktop and touch, in both presets; `TRA1CAM1` lost
  shows the plain line.
- `a_debrief_says_why_there_is_no_salvage` (the client, touch), `the_table_keeps_one_promise_on_no_mission`
  and `promises_salvage_is_the_audited_declaration` (`mercs-campaign`).

Item 49's tests (`the_counter_insurgency_missions_offer_the_salvage_their_scene_allows`,
`the_definitions_whose_scene_the_gate_reads_otherwise`, `the_salvage_gate_reads_the_scene_in_the_career_mode`)
run unchanged.

## To put the original's behaviour back

Remove `a_promise_the_table_keeps_nowhere` from `salvage::contract_allowed` in
`crates/mercs-campaign/src/salvage.rs`. The debrief's reason line is presentation only; to drop it, set
`salvage_withheld` to `None` where `Shell::mission_returned` builds the debrief record.
