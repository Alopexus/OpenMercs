# ADR 0293: gra5's protect is closed once its work is done (RULE 144)

Status: built, unflown (2026-12-19, tester feedback item 46; both columns the same day). `RULE` version 144,
**both columns**: no byte appended; version 52's byte (`Rules::objective_repairs`) gains the value 2, `Closed`.
**A departure** from the original in both presets. It was built for Enhanced alone (the plan's proposed default
for item 46: where the original itself is at fault, report it and propose an Enhanced correction); the owner then
decided "Yes, Classic too for GRA5", as Classic carries mcc1's repair (`RULE` 52). Neither 144 nor 145 had
shipped in a build, so Classic's column takes the value at 144 and no new version is taken.

## The report

A tester: GRA5CAM1 "is broken and doesn't complete". GRA5CAM1 launches `gra5scn1`.

## The table (the archive, as the client builds the flight)

The player's group 0, thirteen records after the bootstrap's:

| record | kind | requirement | shown | waits on | asks |
| --- | --- | --- | --- | --- | --- |
| 1 | `0x8` discovered | mandatory | shown | 0 complete | static 0 identified |
| 2 | `0x2` destroyed | mandatory | shown | 0 complete | group 1's three Mechs destroyed |
| 3 | `0x4` protect | mandatory | **hidden** | 0 complete | static 0 standing; **no deadline** |
| 4 | objective fails 2 | optional | hidden | 3 failed | |
| 5 | group 0 fails | optional | hidden | 4 succeeded | |
| 6, 7 | leave area | optional | hidden | 0, 6 complete | markers 4 and 5 |
| 8 | group 0 fails | optional | hidden | 7 complete | |
| 9 | reach | optional | hidden | 0 complete | marker 3; releases group 1's attack |
| 10 | destroyed | optional | hidden | 0 complete | static 2 |
| 11 | group 0 fails | optional | hidden | 10 succeeded | |
| 12 | reach | optional | hidden | 0 complete | marker 2 |

Group 1 (the three Mechs) waits on record 9 to hunt the player; its own star has a 235-second deadline, which
decides nothing for the player.

## What happens (measured)

The client's `gra5_ending_tests` builds the flight as a launch does and flies it by script: the building
identified as the inspection request marks it, the three Mechs destroyed, the player kept whole. In **both
presets** records 1 and 2 succeeded on tick 544 and the player's star was still running 30,000 ticks (166
seconds) later, record 3 alone holding it, active and hidden. The building destroyed instead failed record 3,
record 4 failed record 2, record 5 failed the group, and the mission was over on tick 907.

**Why.** A protect asks only the destruction question, so it can only fail; it succeeds when its deadline runs
out (`kind::PROTECT_TARGETS`). Record 3 has none, and no control in the table marks it successful. Both builds
aggregate a group as succeeded only when every mandatory record has (`objective_repairs`' head, `0x100422A9`),
so **the original runs on as this one did**: the recovered kernel is right, the table is at fault. (The table
read is the 16-bit archive's; the 8-bit build's copy of `gra5scn1` was not compared.)

**Alone in the campaign.** Of 68 campaign scenes, 18 author a mandatory protect with no deadline in the
player's group; 17 are closed by an authored control that marks the protect successful (or the group) once the
rest is done, as lut4scn1's record 6 and bet2scn1's record 10 do. gra5scn1's record 3 is the only one nothing
succeeds (`records_nothing_can_succeed_census`).

## The rule

`mercs_sim::objective_repairs::CLOSERS`: under `ObjectiveRepairs::Closed` a control is appended to group 0 as
record 13, in the table's own vocabulary: **objective succeeds record 3**, hidden and optional, once records 1
**and** 2 have both succeeded. On the pass the second of them succeeds, record 13 marks record 3 successful and
the group aggregates to success, the same pass. The row checks the scene, the record's kind, that it is
mandatory with no deadline and still pending, and that the group has its authored thirteen records; anything
else is left alone. `Closed` keeps `Corrected`'s repairs (mcc1's Nav Beta).

- **Won**: the building identified and the three Mechs destroyed, in either order; the protect counts as
  successful (its rate is paid as a kind 4 objective's).
- **Lost**: the building destroyed before both are done, as authored (records 4 and 5), under every rule.
- **Classic**: the same, by the owner's word. Under `Corrected` (the rule before 144, and every recording made
  before it) the flight runs on, as both builds do.

## Columns, saves and recordings

- Both columns `Closed` (2).
- A Classic or Enhanced career saved at 52 to 143, which stored `Corrected` (1) as its column, takes `Closed` and
  reads as its preset (`take_corrections`, `CLOSED_PROTECT_VERSION`); the other moves of those versions (the
  tilt and landing at 127 and 128, the group keys at 133 to 142) still apply, the protect taken as closed while
  the preset is judged. A Custom career keeps what it stored. A save from before 52 takes its preset's column.
- A Classic career saved at 144 or 145 before Classic's column moved (this PC's builds of the same day only)
  stored 1: it keeps it and reads Custom. An Enhanced career of 144 or 145 stored 2 and is unchanged.
- A recording that predates 144 replays as flown: gra5 runs on. So does a Classic recording made at 144 or 145
  before the move (1 stored).
- `MERCS_OBJECTIVE_REPAIRS=closed` (or `classic`, `enhanced`) gives 2, `corrected` 1, `authored` 0.
- Protocol 30 is unchanged; a net game reads the ruleset's byte as before.

## To put the original's behaviour back

`MERCS_OBJECTIVE_REPAIRS=corrected` (the table as both builds read it, with mcc1's repair), in either preset.
