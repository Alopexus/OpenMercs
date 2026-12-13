# ADR 0247: Arm 0 stands off by the pilot's record (both presets)

- Status: **Accepted**, 2026-12-07, **built, unflown**; `RULE` version 125 (one
  byte after 124's). **A recovery in both presets**: both builds close an
  actor's manoeuvre 0 to its pilot record's distance, and ours closed every
  actor to 15,000 units. The orchestrator's decision after lane r-standoff's
  read, with ADR 0246; the owner is told and can say no.
- After the owner's `sig2scn1` flight on checklist 4 (ADR 0246's words).

## Context

**Read in the original** (lane r-standoff, `wr6-r-standoff.md`, both builds):

```text
16-bit 0x100082AD   actor+0x1FE = pilot table 0x1008B2F8 [slot 6 * 0x1C + 4]   (8-bit 0x1000530B, table 0x1006A4A0)
       0x10062A9A   if actor+0x1FE == 0: actor+0x1FE = 15000                    (8-bit 0x10049142)
       0x10063664, 0x100636B9, 0x100636C8   arm 0 reads it: the throttle helper's standoff, the unstick request's min
```

No other reader. By record, 0 to 6: 150 (0, then 15,000), 200, 200, 150,
150, 250 and 150 m. Of the 511 placed actors (slot 6: 182 on record 0, 3 on
1, 30 on 3, 224 on 4, 34 on 5, 38 on 6), **37 differ** from this project's
15,000 for all: the 3 on record 1 (200 m) and the 34 on record 5 (250 m).
`pilot::PILOTS` carries the same distances (checked against the read's
table). **EASY** zeroes every AI actor's slot 6 at load
(`Difficulty::clears_ai_pilot_records`, `0x10073393`), so under EASY every
arm 0 closes to 15,000, in both builds and here.

## Decision

`Rules::ai_standoff` (`AiStandoff::{Flat, Record}`), **Record in both
columns**; byte 0 flat, 1 the record. `mercs_sim::ai_standoff`;
`MissionRuntime::ai_standoff` (default `Flat`, so every harness and the soak
are unchanged).

`AiStandoff::object_standoff(arm, record)`: under the rule, for arm 0, the
record's distance when it is not 0; 15,000 otherwise. The other arms this
project hands the per-object standoff (4, 5, 8, 9, 10 and 11,
`manoeuvre::standoff`) keep 15,000: the original's bodies for them do not
read `+0x1FE`, and the stand-ins are this project's. Arm 0's unstick request
stays at `min(standoff, 4,500)`, which every record leaves at 4,500.

`MERCS_AI_STANDOFF=flat` (or `off`, `default`) puts 15,000 back for every
actor and makes a flight Custom. A recording made before 125 decodes flat
and replays as flown.

## What it does

A pilot of record 5 stops closing in arm 0 at 250 m, one of record 1 at
200 m; every other pilot as before. By itself it only holds those 37
actors further out (inferred from the code, not measured apart: arm 0
asks for the unstick inside 45 m whatever the record).

In `sig2scn1` both AI Mechs fly 150 m records, so it changes nothing there
(his recordings moved on with RULE 124 alone and with both give the same
fight). ADR 0246's tables over the 108 scenes are both rules together; the
share of each was not separated.

## The tests

`mission_runtime::tests::arm_0_stands_off_by_the_pilot_record_under_the_rule`:
220 m out, record 5 holds under the rule and closes under the rule before,
records 0 and 1 close, arm 2's own standoff is untouched.
