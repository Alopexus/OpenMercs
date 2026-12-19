# The campaign's exit gate: an audit

Written 2026-11-12 for item 3 of the next ten, on
`fleet/campaign` from `fleet/main` `b53aaf52`. Phase 4 ends when "a new
campaign can be played to completion without using the legacy executable"
(the project plan, Phase 4's exit gate). This page
lists every item the September handovers leave open or call a playthrough
gate, and says where each stands today, with the file, the test or the run
that shows it.

**States.** *Closed*: built, and a test or a flight shows it. *Partly*: built,
and some of what was asked is still unchecked. *Open*: not built, or built and
still waiting on the check that closes it. *Not a gate*: open, but nothing in
a career's path to its end depends on it.

**Sources read.** the earlier project notes
sections 3 A, 4, 5 and 7; project notes section 5;
the earlier project notes,
*Remaining campaign acceptance*; the 09-23, 09-24 and 09-25 handovers;
project notes, *Results so
far*; project notes sections 7 and 10 (grepped); the
review pages for M5, M6, M7 and combat persistence. Since 2026-09-26,
`mercs-campaign` and `mercs-shell` have changed for the ruleset's RULE
plumbing, presentation settings, the Mechs' paint and the debrief's own text
and table (`git log --since=2026-09-26` on the two crates); settlement,
progression, salvage, repair and the save's career chunks are as September
left them, so its findings still describe the code.

## The short answer

- **No engineering item stands between a new career and its end.** The one
  the brief named as known open, critical losses inside a surviving section,
  was built on 2026-09-14 and is tested. project notes section 4
  still reads as open because that section predates its own header's update
  ("Critical losses in surviving sections ... are implemented").
- **What is open is the owner's.** The M3 gate (a career played to completion
  in the client, saved and loaded across a restart) and the M6 gate (a second
  career using every screen) close only on his playthrough. The flights still
  unticked on checklist 2026-09-24 are listed below.
- **The chain is driven headless from the founding to the end** by the
  walks listed under *Evidence*. Before item 3 none of them carried damage,
  critical losses, losses of Mechs or salvage through a whole career: the
  whole-career walks return every Mech untouched, and the damage tests fly
  one return. Item 3's step 2 added a scripted career that does (*The
  scripted career*, below); it plays CAMP's story to its finale and found no
  fault. The one link no test can drive is the flight itself, which needs the
  client's window (*What no headless test drives*, below).

## The items

### From project notes sections 3 A and 4

| # | Item | State | Evidence |
| --- | --- | --- | --- |
| 1 | **Individual critical losses do not persist** into campaign state (debrief, save, relaunch) | **Closed** 2026-09-14 | Recovered from `mercsw.dll`'s MEK writer `0x10058F90` ([combat return](behavior/campaign-combat-return.md)). The export is `combat::returned_config` (`crates/mercs-campaign/src/combat.rs:5`); the client hands it for the player and each lance mate (`crates/mercs-client/src/campaign.rs:4783`, `:4807`); the shell takes it as the Mech's configuration and keeps the accepted layout as `repair_config` (`crates/mercs-shell/src/shell.rs:944-958`); the save writes it as MECH version 3 (`crates/mercs-campaign/src/save.rs:1009-1023`). Tests: `combat_live_section_losses_save_repair_atomically_and_relaunch` (`crates/mercs-client/src/combat_tests.rs:491`), `combat_return_normalizes_durability_and_reloads_only_surviving_bins` (`:400`), `combat_jettison_keeps_weapons_and_an_unarmed_owned_mech_still_builds` (`:652`), `combat_refit_reuses_a_lost_code_without_resurrecting_its_old_mount` (`:678`), `combat_duplicate_bin_codes_keep_each_surviving_record_on_return` (`:767`), and `save::tests::combat_reference_round_trips_and_truncation_is_refused` (`crates/mercs-campaign/src/save.rs:5594`). All pass at `b53aaf52` (*Evidence*). What the original does is settled by the recovery, so no binary read was needed: lost cells and spent bins persist; cooling and temporary drive impairment reset on relaunch, as the writer never stores them. |
| 2 | Hangar red rows show only destroyed-section losses | **Closed** with item 1 | Missing weapons and bins read `Lost … (repair)` in the MechLab and are counted apart in the hangar (combat persistence review); the client test above asserts the label. |
| 3 | `lab::store_repair`'s affordability: resolve the discrepancy, invent no gate | **Closed** 2026-09-14 | The gate is the original's: `CMP` at `0x10005058`, `JGE` at `0x1000505B` admits equality (`crates/mercs-campaign/src/lab.rs:892`); project notes, milestone 5, *Discrepancy resolved*. |
| 4 | Advanced-refit owner flight | **Closed** by flight | Checklist 2026-09-24, *Results so far*: the refit with an XL engine, endo steel, ferro-fibrous armour and double heat sinks passed (owner, 2026-09-24). |
| 5 | Customised launch and sale flight | **Closed** by flight, with unticked boxes | The salvage handover records "Flight 1 closed: the refit sale value passed, 2.01 M → 2.9 M" (*Done this session*); the checklist ticks the sale (lines 386, 393) but leaves the customised lance's own lines (282-290) unticked, and the lance he flew `Wol1Cam1` with in the end was granted (item 20). Headless: `a_customised_mech_leaves_the_lab_launches_saves_and_sells_at_its_live_value` (`crates/mercs-shell/tests/shell_walk.rs:251`) passes. |
| 6 | The plan's career playthrough gates | **Open**, the owner's | M3: "the owner plays a career to completion in the client, saving and loading across a restart" (project notes, milestone 3, *Closes when*). M6: "the owner plays a second career using every screen" (milestone 6). Neither has been reported. Checklist 2026-09-24 Flight 5 (the full career, lines 519-534) is unticked. |

### From `REMAINING_WORK.md` section 5 and the 09-22 acceptance list

| # | Item | State | Evidence |
| --- | --- | --- | --- |
| 7 | Random contracts | **Closed** as built; breadth flights **open** | Built 2026-09-22 (the earlier project notes). `random_contract_every_class_settles_and_reloads` passes at `b53aaf52`. The owner flew `RAN1CAM1`; checklist Flight 3's breadth lines (449-460) are unticked. Random offers read `MW2SHELL.DLL` beside the archive as data and never run it; without it they are not offered, and the story still plays (`shell_walk` opens the archive without it). |
| 8 | Personnel, support and lance screens (M6) | **Closed** by flight | Support hire passed on 2026-09-24; "Flight 2 signed off: flown end to end in an earlier session" (the earlier project notes, *Done this session*), though its checklist boxes (lines 400-427) are unticked. |
| 9 | Salvage screens (M6) | **Closed** by flight | Passed 2026-09-25 (`Wol1Cam1`, `Post_Salvage`; checklist lines 331-358). Pending salvage across a restart is accepted by test. |
| 10 | Movies and presentation (M7): the owner's listening and viewing | **Open**, the owner's | Checklist Flight 4 (lines 475-504) is unticked. The final movies and CONTINUE PLAYING passed on 2026-09-25; RETIRE and the second career were not reported (*Results so far*, Flight 3). |
| 11 | Legacy-save import | **Not a gate** | The gate's compatibility clause was dropped on 2026-09-09 (project notes, Phase 4); the importer is end-of-project work. |
| 12 | Full career with save and reload at several points, failure and retry | **Open** as a flight; **closed** headless | Checklist Flight 5 is unticked. `a_commander_career_plays_its_story_to_the_finale_forks_and_founds_a_second` and `a_linear_career_plays_from_novice_to_its_end` (`crates/mercs-client/src/career_tests.rs:237`, `:446`) pass at `b53aaf52`. |

### Smaller items the later handovers carry

| # | Item | State | Evidence |
| --- | --- | --- | --- |
| 13 | The M3 stand-ins: zero kill counts, the objective kind byte | **Closed** | Kills: `MissionRuntime::handoff_kills` (the handoff's every enemy destroyed). Kinds: `0f05d8e` reads the record's `+0x2E`, pinned by `mission_result_kinds_match_the_installed_result_file`. The lance stand-in was retired on 2026-09-12 and its placement on 2026-09-22. |
| 14 | `named_scenario_completion` is never set, so free play offers the same first three named scenarios | **Open**, the original's rule recorded, its outcome gate unread | 09-22 handover, item 1. Free play comes after the story's end, so it does not stop a career finishing. The original's debrief sets the flags (`campaign-mission-result.md`); building that brings thirteen undefined names onto the board, so it waits on the owner's correction: [free play's named scenarios](behavior/free-play-named-scenarios.md). |
| 15 | Linear mode's unread edges: a novice failure's retry, `C016`'s failure-list load, a novice cancellation, the Starport MechLab before the first departure | **Open**, unread | 09-23 handover, *Candidate next tasks*. A failed novice mission retries the same definition, as case 1 leaves it, so the career does not stick; whether the original does the same is unread. |
| 16 | `bulk_hire_novice` keeps the hire's eight-person gate | **Recorded divergence** | The Novice chain never holds more than five. |
| 17 | MercNet shows developer placeholder `NEWS` ("I'm a bug!!" on `mcc1cam1`, `lut4cam1`) | **Open**, cosmetic | 09-23 handover; where the original shows `NEWS` is unread. |
| 18 | Buying a Mech seats nobody | **As built**; not a gate | `seat_player_if_unseated` runs at founding only (`crates/mercs-shell/src/shell.rs:652`, `:2244`); the player seats a bought Mech on the roster, which `career_tests::seat_the_player` and the scripted career exercise. |
| 19 | The pad's route to LAUNCH (`23999a6`) | **Open** as a named check | the earlier project notes: the first fix failed in flight, the second is unflown there. A player on keyboard and mouse is not affected. |
| 20 | `Wol1Cam1` was won only with a granted lance | **Open**, the owner's playthrough | The owner's own lance could not finish it, and the market is closed aboard (the earlier project notes). Whether a career's own Mechs can get through is a question of play, which the walks cannot answer; the difficulty has changed since (MEDIUM by default). |
| 21 | Startup `MINTRO`, the instant-action setup, mid-mission saves, an Enhanced economy, pilot progression | **Not a gate** | Deferred in the 09-22 handover and PLAN_CAMPAIGN's *Later, and not in this plan*. |

The divergence register's October rows also record corrections to how some
campaign scenes end (spa3, bet3, mcc1, mcc4, gra3, wol1, lut4). Each row says
what was flown. They were not on September's lists and this audit did not
re-fly them; the owner's playthrough is their test.

## Evidence

Run at `b53aaf52` on 2026-11-12 with the archive suites' environment
(`tools/archive-one.sh`, release):

- `mercs-shell`, every archive test: 8 passed (`shell_walk` 5, `random_contracts` 2, `hangar_loadout` 1).
- `mercs-campaign`, every archive test: 7 passed (`campaign_walk` 6, among them `the_career_graph_walks_from_camp_to_death` and `a_career_follows_its_success_edges_to_the_last_contract`; the save census 1).
- `mercs-client`, the career and combat tests (filters `career_tests::a_`, `combat_tests::combat_`, `combat_tests::a_salvage_record`, `random_contract_every_class_settles_and_reloads`): 12 passed in 6.0 s, the two whole-career walks and the six combat-return tests among them.

Logs: `<lane-scratch>\campaign\arch-*-base.log`.

## The scripted career (step 2)

`career_tests::a_scripted_career_carries_its_damage_losses_and_salvage_to_the_end`
(`crates/mercs-client/src/career_tests.rs`, archive-backed, `#[ignore]`; run
it with `tools/archive-one.sh <out> mercs-client --bin mercs-client --
a_scripted_career`). A new Commander career, founded on CAMP, is played
through the shell's own actions to the story's last contract and retired.
For each mission:

1. **The launch** is the shell's `launch`, built into a mission by the
   client's own `build_mission`, the call its campaign loop makes. Every
   career Mech the runtime built is checked to return its own configuration
   untouched, so a damaged Mech, or one without a part it lost, relaunches as
   the career holds it.
2. **The outcome** is written into that mission's runtime as a flight would
   leave it: armour off three of the player's sections every mission; a
   weapon's cells lost in a section that survives every fourth; a bin spent
   every third; once, a lance mate's centre torso destroyed; once, the
   player's ejection through the simulation's own eject; an opposing Mech
   killed by the player wherever the contract allows salvage and the scene
   fields one; a failure every seventh, where failing does not end the story.
3. **The return** is read from the runtime by the client's own code:
   `returned_from`, the window-free half of `mission_return`, split out for
   this (`mission_return` calls it; nothing a flight returns changed). The
   objectives come from the scene's tables, as the whole-career walks take
   them.
4. **The debrief** is the shell's `mission_returned`: the pay and expenses
   checked against the balance, the lost lance mate's Mech and pilot gone,
   the ejected Mech gone, every surviving Mech holding what the return
   carried with its accepted layout kept to repair to, and a repeated return
   refused. The settled autosave is reloaded into a fresh shell and must
   equal it.
5. **Salvage**: every part taken, one wreck stored as a Mech, accepted.
6. **Between missions**: at a Starport, a Mech bought and a pilot hired when
   the lance has nobody, and the stock a lost part needs bought where the
   market sells it; aboard and at a Starport, REPAIR ALL (once left undone,
   so a Mech flies without the weapon it lost); the commander seated in
   whatever is left after the ejection. Then a save to a slot and a load
   through the save page into a fresh shell, which must stand where the old
   one stood: the career, the contract, the ruleset and the deployment.

**Result at `fleet/campaign`, 2026-11-12** (137 s, release): 35 missions from
`tra1cam1` to `lut4cam1` (4 failed and retried), 35 slot round trips and 35
autosave reloads, each equal; 38 launches relaunch-checked (the four scenes
with their own player roster fly no career Mech); 9 weapons lost in surviving
sections, 7 launches with a part still missing, 19 sections made whole by
repair, 6 parts bought for it, 11 bins spent; one lance mate lost with the
Mech, one ejection; 14 opposing Mechs killed for salvage, 135 parts taken,
one wreck stored as a Mech; 2 Mechs bought and 2 pilots hired; 1,258,750 in
repairs. The career retires at 25.65 M and reloads as ended. **Nothing
failed**: no fault was found to fix, so step 3 changed nothing.

## What no headless test drives

The flight. `mission_return` (`crates/mercs-client/src/campaign.rs`) reads
the runtime through the client's `App`, which owns the window. Its
window-free half, `returned_from`, takes the `Client` inside the `App`, and
the scripted career drives that. What remains undriven is what only a flight
produces: the objectives' own completion (taken from the scene's tables
instead), the kills' attribution and the handoff's kill counts (the kills here
are written into the runtime's record, and the counts stay zero), and the
player's input. The fight suites, the random-contract sweep and the owner's
playthrough cover those.
