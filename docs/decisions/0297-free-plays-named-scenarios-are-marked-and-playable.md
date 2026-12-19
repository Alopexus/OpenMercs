# ADR 0297: Free play's named scenarios are marked as the original's debrief marks them, and the thirteen it cannot load are offered as the contracts that fly their scenes

Status: built, unflown (2026-12-20). **A departure in both rulesets**, Classic and Enhanced, on the owner's
decision of 20 December 2026. No `RULE` version: the board and the debrief are the career's, not the simulation's.
No save, protocol or recording change. In co-op the commander's career settles, so the host's build decides.

## What was found

The career holds 23 completion flags, one for each entry of the named-scenario table at `0x100AB918`
(`docs/formats/campaign-definition.md`), saved since the first save format. Three things did not hold together:

1. **The original's board never offers a named scenario.** Its builder `0x1000A530` copies up to three unmarked
   entries (made definition names by replacing `SCN` with `cam`) into the offer slots, then resets its counter
   (`0x1000A676`) and writes `RAN1cam1` into slots 0, 1 and 2 (`0x1000A766`): every named offer is written over,
   and a free-play board is always three random contracts. Ours keeps the named offers ahead of the random ones.
   That is this project's departure, older than this record; it is now a decided one.
2. **Ours never marked an entry.** Nothing wrote `named_scenario_completion`, so a free-play board always offered
   `mcc1cam1`, `bet1cam1` and `spa1cam1`, for good.
3. **Thirteen entries name definitions the Titanium archive does not hold** (`big1cam1` to `mou1cam1`, entries 10
   to 22), nor does the install tree. Ours refused each at the departure ("the campaign definition big1cam1 is
   not on file"). The original has no fallback: its fetch `0x10007EB6` returns nothing, the offer reader shows a
   "no contract on file" card and the loader opens a "Shell crash imminent!" box. Each of those thirteen scenes is
   flown by exactly one shipped contract, a one-mission `MAS*` story contract with selector 2.

The owner, shown that the original never offers a named scenario and that ours offers three but can neither
complete one nor load thirteen of them, chose: "Keep named scenarios as a departure and make them work: mark them
complete as the original's debrief does, and offer the 13 as the MAS* contracts that fly their scenes." Earlier,
19 December: "We'll want to make sure that free play is properly supported."

## The rule

1. **The mark is the original's** (`mercs_campaign::named_scenarios::mark`, called from the shell's settlement).
   The debrief constructor `0x1001EDE1`, in the Commander's mode and on a definition whose selector is 2, 3 or 4,
   overwrites characters 3 to 7 of the flown scene with `1scn1` and finds the result in the table without regard
   to case (the branch at `0x1001F61D`); a hit sets that entry's flag (`0x1001F700`). The outcome test comes after
   (`0x1001F734`), so **a lost last mission marks its entry as a won one does**. **A Commander's death marks
   nothing**: the original leaves the constructor before the branch, and ours ends the session before the
   debrief. An ejected Commander's mission is settled after the film and marks (that the original's debrief is
   entered again after the film is inferred). The linear mode never marks. A story contract that ends on the
   board (selector 2 or 3) or the story's end (selector 4) marks its entry: `BET3` marks `bet1`, `LUT4` marks
   `lut1`, `MAS1` marks `big1`. A contract's earlier missions (selector 0 or 1) do not.
2. **Entry 14 is one named exception** (`named_scenarios::MARK_EXCEPTIONS`). The rule turns `dow2scn1` into
   `dow1scn1`, which the table does not hold, so under the original's rule entry 14 is never marked and, once
   offered, would stay on the board for good. Here a settled mission flying `dow2scn1`, under the same gates,
   marks entry 14. Only `MASGCAM1` flies that scene in the Commander's mode. **A proposed default, the owner's
   to reverse.**
3. **The thirteen are offered as the contracts that fly their scenes** (`named_scenarios::STAND_INS`, applied by
   `named_scenarios::offered_name` in the board builder). The table:

   | Entry | Scene | The builder makes | Offered as |
   | ---: | --- | --- | --- |
   | 10 | `big1scn1` | `big1cam1` | `MAS1CAM1` |
   | 11 | `buz1scn1` | `buz1cam1` | `MAS8CAM1` |
   | 12 | `dom1scn1` | `dom1cam1` | `MAS6CAM1` |
   | 13 | `dou1scn1` | `dou1cam1` | `MASBCAM1` |
   | 14 | `dow2scn1` | `dow2cam1` | `MASGCAM1` |
   | 15 | `myb1scn1` | `myb1cam1` | `MASCCAM1` |
   | 16 | `rec1scn1` | `rec1cam1` | `MAS3CAM1` |
   | 17 | `rev1scn1` | `rev1cam1` | `MAS5CAM1` |
   | 18 | `rog1scn1` | `rog1cam1` | `MAS4CAM1` |
   | 19 | `sur1scn1` | `sur1cam1` | `MAS2CAM1` |
   | 20 | `wou1scn1` | `wou1cam1` | `MAS7CAM1` |
   | 21 | `med1scn1` | `med1cam1` | `MASDCAM1` |
   | 22 | `mou1scn1` | `mou1cam1` | `MASECAM1` |

   The archive test holds each row to the Titanium files: the built name is absent from the archive, the offered
   definition exists, its header names the entry's scene, it is the only story contract that flies the scene, and
   its selector is 2. **A row applies only where the archive lacks the built name and the row's contract flies the
   entry's scene**, so another edition's archive that holds `big1cam1` plays its own. Nothing is guessed from a
   name at run time. The offer line, the departure review, the briefing (text, clip, journal), the pay, the
   salvage answer and the audited terms tables are then the `MAS*` contract's own, as on a story board.
4. **The loop.** A company that flew some `MAS*` contracts in the story starts free play with those entries
   marked. The board offers up to three unmarked entries, in table order, beside the three random contracts. A
   named scenario's contract, flown to its end, marks its entry and the entry leaves the board. With all 23
   marked the board is the three random contracts.

## What does not change

- **The save.** The 23 flags were always written and read (`save.rs`, after the roster limit and before
  `free_play_unlocked`); setting them needs no new field and no new version. A career saved before this change
  loads with the entries it has (none marked, since nothing set them) and its first free-play board offers
  `mcc1cam1`, `bet1cam1` and `spa1cam1` beside the random contracts. The save does not record which contracts the
  company settled: its records keep counts, and a dispatch for each contract loaded that carries news or body
  text, which a contract cancelled before its end keeps too and a contract with no text never gets. Marking its
  past story contracts on load from them would be a guess, and is not done. Each contract ended from then on
  marks its entry, and the first ten leave the board as their contracts are flown to their ends.
- **A recording.** Nothing here runs in the simulation: the mark is written at the debrief, after the mission's
  result is back, and the offer is a name on the board. A mission flown as `MAS1CAM1` from the free-play board is
  the same launch as `MAS1CAM1` from a story board.
- **The ruleset and the protocol**: no byte. Both presets share the board and the debrief.
- **The story's boards**, the random contracts' generator, and every salvage and terms table.

## Tests

- `named_scenario_tests` (`mercs-shell`, no archive): a Commander's contract end marks its entry for selectors
  2, 3 and 4 and outcomes 0, 2, 3 and 4, and the autosave reads it back; an ejected Commander marks; selectors 0,
  1, 5 and -1, the linear mode, a scene the rule does not reach and a Commander's death mark nothing; entry 14
  is marked by `dow2scn1` alone, under the same gates; the thirteen are offered as their contracts on a board
  built like the Titanium archive's; a row does not apply where the built name is held or its contract flies
  another scene.
- `named_scenarios` (`mercs-campaign`): the rule's character reading; entry 14 reached only by its exception;
  the stand-in table's shape.
- `free_play_named` (`mercs-shell`, the archive): the census of the 23; every stand-in row held to the archive;
  each entry walked through offer, departure, briefing, launch and settlement, and its contract followed to its
  end, the entry marked; a career taken through free play from a company that flew some `MAS*` contracts in the
  story until the board is the three random contracts.

## To put the original's behaviour back

The original offers no named scenario at all; that is the older departure, kept. To drop this record's parts:
empty `MARK_EXCEPTIONS` (entry 14 is never marked, as in the original); empty `STAND_INS` (the thirteen are offered
by their built names and refused at the departure); remove the call to `named_scenarios::mark` from the shell's
settlement (no entry is ever marked, as before this record).
