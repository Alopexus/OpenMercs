# ADR 0294: A contract offers the salvage its own evaluation promises, where the original's table refuses it

Status: built, unflown (2026-12-19). **A departure in both rulesets**, Classic and Enhanced, on the owner's
decision of 19 December 2026: "SIG1, MCC1, TRA1 and TRAW should offer the salvage that their contracts promise in
enhanced and in classic." No `RULE` version: the gate is the career's debrief, not the simulation. No save or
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

Won with a wreck on the field, each settled to no salvage button and an empty pile, in both presets. The
original's text promises one thing and its table does another.

## The rule

1. **A won mission whose definition's evaluation declares salvage rights offers the salvage button and its
   pile**, whatever the original's table answers for its scene. The table (`salvage::allowed`) is unchanged; the
   departure sits above it in `salvage::contract_allowed`, as `salvage::promised_by_its_evaluation`.
2. **It is driven from the audited terms table**, `mercs_campaign::terms::AUDITED`, through
   `terms::promises_salvage`: the definition must be a row that declares `Salvage Rights:`, and the contract's own
   evaluation must declare the same text. Another edition's or an add-on's evaluation under the same name keeps
   the table's answer. Nothing is read from prose, and no definition is named in the code.
3. **The career mode only**, as the gate is: the original's constructor skips the table outside it, and the
   linear mode's definitions offer no salvage at all.
4. **A generated contract is not touched.** Its evaluation is the generator's ("Salvage Rights: Poor") and its
   gate is the table's `ran` row, which refuses, as the original's does.
5. **Only the definition that carries the evaluation.** The evaluation is written on a contract's first
   definition; its later missions carry none, and they keep the table's answer (`sig` refuses every mission,
   `mcc` missions 1, 2 and 5, `tra` missions 1 to 3). Reading the promise as the whole contract's would also
   open the refused missions of contracts whose first mission the table already allows (the counter-insurgency
   contract's second mission, `bet2scn1`, among them), which the owner did not ask for.

Today the rule opens exactly the four definitions above; every other definition settles as it did. The 13
evaluations that declare salvage rights are BET1, BETV, GRA1, IVA1, LUT1, MCC1, OUT1 ("Unknown"), SIG1, SOL1,
SPA1, TRA1, TRAW and WOL1; the table already allows the other nine.

## The declared quality

"Excellent", "Good" and "Poor" change nothing beyond the yes or no, here as in the original. The original's
modules hold no "Excellent" and no "Good" at all; "Salvage Rights" and "Poor" appear once each in
`MW2SHELL.DLL`, inside the random contract's evaluation template, where they are printed and never compared. The
gate reads the scene's prefix and digit; the pile is every Mech that died as a candidate; what survives a wreck
is its sections' condition and the roll block the simulation writes; whether it can be stored whole is the
candidate's own chance table (`docs/behavior/campaign-salvage.md`). None of them reads the contract. So the four
get the same salvage as any contract the table allows, "Poor" or "Excellent", and no rule was invented for the
word.

## Tests

- `a_contract_whose_evaluation_promises_salvage_offers_it` (`mercs-shell`): `SIG1CAM1` with its evaluation
  offers the page's flag, the button and the wreck under Classic and Enhanced; another evaluation under the
  name, none, or the linear mode does not; `BETWCAM1` is unchanged.
- `the_contracts_whose_evaluation_promises_salvage_offer_it_in_both_presets` (`mercs-shell`, the archive): each
  of the four, won with a wreck, in both presets.
- `the_promise_opens_exactly_four_definitions` (`mercs-shell`, the archive): every definition of the archive
  loaded as a contract; the gate differs from the table for exactly these four, and the linear mode offers
  none. A fifth would be named.
- `a_promised_salvage_settles_from_a_save_before_the_mission` (the client, the archive): a company deployed on
  each of the four, saved before launch and loaded, settles a win with the salvage line and the wreck, in both
  presets.
- `promises_salvage_is_the_audited_declaration` (`mercs-campaign`).

Item 49's tests (`the_counter_insurgency_missions_offer_the_salvage_their_scene_allows`,
`the_definitions_whose_scene_the_gate_reads_otherwise`, `the_salvage_gate_reads_the_scene_in_the_career_mode`)
run unchanged.

## To put the original's behaviour back

Remove `promised_by_its_evaluation` from `salvage::contract_allowed` in
`crates/mercs-campaign/src/salvage.rs`.
