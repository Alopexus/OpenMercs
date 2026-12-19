# A contract's terms: declared before the mission, settled after it

Written 2026-12-17 for tester feedback item 25. The Jandex contract (`MASBCAM1`, mission
`dou1scn1`) is a trap: it promises 5,000,000 C-Bills and pays nothing. The shell
gave the trap away before launch, because beside the contract's own text it printed two lines of
its own: a pay read from the definition's `contract_award_a` (0) and a salvage line from the
debrief's compiled gate (`salvage::allowed`, "none" while the gate was read with the definition's
name; it reads the scene, whose `dou` row allows salvage, since 2026-12-19:
[campaign salvage](campaign-salvage.md)). The original's screens show the contract's
text. Now the screens before a mission show what the contract **declares**, and the debrief
settles what it always did.

## What the archive declares

Audited read-only against the Titanium `MW2.PRJ` (`crates/mercs-shell/tests/terms_audit.rs`
prints every definition; `terms_table.rs` holds the tables to the archive both ways).

- **The contract evaluation.** 29 definitions carry a *ComStar contract evaluation* with
  `Maximum Pay:`, `Minimum Pay:` and, on 13 of them, `Salvage Rights:`, each a labelled field
  after the evaluation's heading. They are the same 29 the calendar dates
  ([the career calendar](campaign-calendar.md)), each the first definition of a contract. The
  table is `mercs_campaign::terms::AUDITED`.
- **The mission's briefing.** 47 briefing resources carry a `Mission Pay:` field beside the
  codename and the planet (`mercs_campaign::terms::AUDITED_MISSION_PAY`). The Mercenary contracts'
  briefings (`BIG1BRF1`, `DOU1BRF1` and the rest) carry none.
- Each value is kept as its own text ("5,000,000 C-Bills plus bounty and bonus.", "Bounty only.",
  "Excellent"). No figure is read out of it at run time; the audit reads figures only to compare.
  A field is read where it is a whole labelled field of its line, never from prose ("Job pays
  5,000,000 C-Bills" in Jandex's offer is prose).

## Where declared and settled differ

Of the 173 definitions, 46 differ somewhere between what they declare and what the debrief
settles (`award_a` on success, `award_b` on failure, the gate for salvage). The ones a career
reaches:

| Kind | Definitions |
| --- | --- |
| **Declared pay, settled nothing** (`award_a` 0): the evaluation's maximum is the contract's | `MASBCAM1` (Jandex, 5,000,000), `SIG1CAM1` (3,000,000), `IVA1CAM1`, `LUT1CAM1`, `MCC1CAM1`, `OUT1CAM1`, `TRA1CAM1`, `TRAWCAM1`, `WOL1CAM1` |
| The evaluation's maximum is the whole contract's, the award one mission's | `BET1CAM1`/`BETVCAM1` (1,500,000 against 250,000), `GRA1CAM1`, `SOL1CAM1`, `SPA1CAM1` |
| **Declared salvage rights, gate says no** | `SIG1CAM1` (Excellent), `MCC1CAM1`, `TRA1CAM1`, `TRAWCAM1` (Poor). `BETVCAM1` (Excellent) was here while the gate read the definition's name; it flies `BET1SCN1` and the gate allows it |
| No salvage rights declared, gate says yes | the Mercenary contracts whose scenes the table allows: `MAS1CAM1`, `MAS2CAM1`, `MAS4CAM1`, `MAS5CAM1`, `MASBCAM1`, `MASCCAM1`, `MASDCAM1`, `MASECAM1`, `MASGCAM1` (their evaluations have no salvage line). `BET1CAM1`, `BETVCAM1`, `GRA1CAM1`, `IVA1CAM1`, `LUT1CAM1`, `OUT1CAM1`, `SOL1CAM1`, `SPA1CAM1` and `WOL1CAM1` declare rights and the gate agrees |
| A briefing's mission pay is another figure than the award | `BET3`, `BET5`, `GRA3`, `IVA3`, `SPA3` (and their alias contracts); `GRA1BRF1` writes "500,00" |
| A briefing says "None." or "Bounty." and the award pays | `GRA5CAM1` (5,000,000), `SIG3CAM1`, `SIG4CAM1` (3,000,000), `MCC5CAM1` (250,000) |
| The declared minimum is not the failure award | `MASDCAM1` (declares 100,000, `award_b` 100), `SOL1CAM1` (200,000 against 0) |

The settlement is the original's and stays so: these are the archive's own facts, and a contract
like Jandex is written to surprise. The audit's full output is the record of the rest (the linear
campaign's `NOVICE*` copies and the unreachable `*CAM2`/`*CAM3` variants).

## What the screens show

Before the mission is flown (the board's offer line, the contract page with the board open and
closed, the departure review, the dropship's briefing), on the desktop and on touch, under both
presets and both career modes:

- **An authored contract** shows each field it declares, in its own words: *Maximum pay*,
  *Minimum pay*, *Mission pay* (its briefing's) and *Salvage rights*. A field it does not declare
  is left out. Nothing computed is printed: no "pays 0", no "Salvage none". The offer line names
  the declared maximum pay, else the mission pay, else no pay. Jandex reads "5,000,000 C-Bills plus
  bounty and bonus." and has no salvage line; SIG1 reads "Excellent".
- **A generated contract** (a random contract, an add-on's offer) keeps its lines as they were:
  its pay is its award and its salvage line the gate's answer. Its terms are generated, and they
  are what it settles.
- The departure review shows the same lines as the board, which it did not before.

After the mission nothing changes: the debrief, the settlement, the salvage gate and the calendar
pay and recover exactly as before, and the debrief says "Salvage: none on this contract." where the
gate says so. Jandex flown to either outcome pays no compensation and offers no salvage
(`contract_screen_tests::jandex_settles_as_before_and_a_save_before_launch_reads_the_same`).

## Decisions taken here

- **A line a contract does not declare is left out** (the plan's proposed default). Never a
  computed 0 or "none" before the mission.
- **Every contract, from the audited table** (the plan's proposed default): the screens read each
  contract's own labelled fields, as the calendar reads its dates, and `terms_table` holds every
  definition and briefing of the archive to the audited table both ways, so the table and the
  screens cannot drift. Another edition's or an add-on's text declares its own terms.
- The mission pay is read from the scene's briefing, the one the dropship shows ([item
  28](sigurd-contract-fields.md)).

## Save

Nothing new is saved. The evaluation is read from the contract's text, which the save already
keeps, and the mission pay from the archive's briefing, as the briefing page itself is. A save taken
before launch shows the same screens when loaded.
