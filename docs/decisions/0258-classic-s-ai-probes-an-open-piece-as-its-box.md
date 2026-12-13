# ADR 0258: Classic's AI probes a piece drawn open as its old box (RULE 132)

Status: built, unflown (2026-12-08, lane wr7-piers). `RULE` version 132, Classic's column. A mend of `RULE` 123
(ADR 0245), which the owner flies in both presets; it goes to his checklist as a question, its lever's default
the mend.

## What was found

Lane tanks-ai (2026-12-08, `<lane-notes>/wr7-tanks-ai.md`): under Enhanced an enemy AI Mech walks under
`RULE` 123's tanks on legs and out in every run; **under Classic it sticks** head on at `S_BLPGTB`'s central
block (`mcc4scn1`, `mcc7scn1`): full throttle against the wall for the 93 s the run lasts. Proven on and off:
Classic's level probe runs at the actor's feet (`0x1006484C`'s endpoints `(x, 0, z)`), and a drawn wall whose
lowest edge is at the feet (0.00 m) is not met by it, where the box it replaced was; `RULE` 123 off, the AI went
round. Enhanced's steering and its raised ground probe together see the wall; either alone does not.

## The rule

**RULE 132** (`mercs_sim::open_probe::OpenProbe`, `ActorObstacles::probed`): under `Boxed`, **Classic's
column**, the AI's avoidance probe (the level cast, and the ground ray where a Custom ruleset asks for it) meets
a piece `RULE` 123 or 131 draws open (`MissionRuntime::open_pieces`, handed over by `MissionWorld::install`) as
its old world box: the box test both builds made. The player's sweep, a shot and the support meet the piece as
drawn. Under `Drawn` (Enhanced's column, every recording made before 132, `MERCS_OPEN_PROBE=drawn`) the probe
meets the drawn piece, as before. No `classic_*` recovery function changes: the probe is handed the box in the
runtime, above the recovery.

## The measure (lane tanks-ai's method, `crates/mercs-session/tests/tanks_ai.rs` with a `classic-drawnprobe`
mode; the player 300 m beyond, the AI 80 m before, lines clear, leg and block, both ways)

| | Classic (132) | Classic before 132 | Enhanced | Classic, `RULE` 123 off |
|---|---|---|---|---|
| `mcc4scn1` and `mcc7scn1` `S_BLPGTB`, Panther, Javelin, slot 9 (24 runs each) | 24 cross (8.0 to 16.1 s) | 12 never cross (91.9 s pushing) | 24 cross | 24 cross |
| `iva2scn1` `S_BLPGTA`, slot 4 (6 runs) | 6 cross | 6 cross | 6 cross | |
| `gra1scn1` `S_1PIERB` (`RULE` 131), slot 0 (6 runs) | 6 cross, round it | 6 cross, under it | 6 cross, under it | 6 cross (box) |

Classic's stalls with the mend are the `RULE` 123-off rows exactly. Enhanced is unchanged.

## Not measured

A flight; the player's autopilot (it probes through the same `ActorObstacles` and takes the column alike); a net
game (the rule is in the match's ruleset and the runtime's install, so server and clients agree).
