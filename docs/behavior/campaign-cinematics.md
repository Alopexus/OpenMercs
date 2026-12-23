# Campaign event movies

Recovered 2026-09-21 from the local Titanium `MW2SHELL.DLL` and `mercsw.dll`.
Local-only evidence: `out/fmv-callers.log`, `out/fmv-return.log`,
`out/fmv-status-refs.log`, `out/fmv-status-writer.log`. Decompiled code is not
part of the distributable project.

## Pilot status is independent of mission outcome

The simulation initializes `MW2CAR.CFG +0x1D` to **1** at `0x1004722D`.
The destruction handler `0x10035EF6` writes **2** for the local player with
lifecycle 5 (ejected), or **4** for death. Its hostile-atmosphere arm converts
ejection to death. It writes the byte once, on its first entry; a later
`5` from a wreck's bin going off does not change it (see
[mission-end.md](mission-end.md), *The pilot's status is written once*).
The shell reads this byte at `0x1001EDE1`, before loading
the mission result or computing payment. A successful objective result does
not mean ejection, and a failed/abandoned mission does not mean death.

| Event | Movie | Destination |
| --- | --- | --- |
| Pilot ejected, either mode | `MEJECT` | Debrief |
| Pilot dead, Commander mode | `MDEATH` | Main menu; no settlement |
| Pilot dead, linear Mercenary mode | `MDEATH` | Debrief, allowing the existing retry/progression rules |
| Ordinary success, failure, timeout or abort with pilot alive | None | Debrief |

`0x1001E5AE` selects ejection; `0x1001E60F` selects death. The latter's
Commander branch passes C02B as both completion and skip destination, while
the linear branch returns to C00A through a one-shot latch. C02B is the main
menu, not the retirement ending. This is confirmed behavior, not an inference
from movie filenames.

After ejection, Commander mode's `0x1001DD8D` removes the player's Mech and
unassigns the player, except in `SIG2SCN1`, `SIG4SCN1`, `OUT3SCN1`, and
`MCC4SCN1`. Linear mode does not perform that removal.

## Other recovered callers

- `0x100203DF`: Commander mode, pilot status other than 4, and signed
  wrapping `balance + gross payment - expenses < 0` plays `MPOORW` and
  returns to the main menu. Its check runs on leaving debrief, before story
  completion, landing and progression. This is inability to maintain the
  company, not the voluntary low-net-worth retirement threshold.
- `0x1002045F`: campaign selector 2 or 3 plays `MLAND` on leaving debrief
  in Commander mode (excluding a failed `DEATH` successor or a retirement
  destination), and only on success in linear mode. The legacy movie-enable
  global `100A4348` gates playback. The destination remains the already
  selected successor. This is not an every-mission landing.
- C034 plays `MLAND` after cancellation; C035 plays `MLAND2` when starting
  a Commander career. The earlier grouping of both as cancellation was wrong.
- `0x100205D0`: selector 4 plays `MEND`; linear mode requires success.
  Commander mode then offers continued play or retirement at C03A. Existing
  retirement uses `MRICH`/`MPOORW` at 15,000,000 net worth (`0x1001EC9A`).
- C037 and `0x1004ACF2`: inability to afford a replacement Mech also plays
  `MPOORW`. See the recovered economic predicate below.
- Startup uses `MINTRO`; takeoff uses `MTO`. Briefings retain their authored
  presentation references.

## Implemented in this session

Pilot death/ejection, the ejection Mech-removal exceptions, post-debrief
insolvency, selector-based and cancellation `MLAND`, new-Commander `MLAND2`,
replacement-Mech poverty and selector-4 `MEND` are connected to native playback.
Commander story completion offers continued play or retirement. Existing
takeoff, briefings and retirement playback remain connected.
All these videos fill the viewport under [ADR 0033](../decisions/0033-window-filling-fmv.md).
The exception, since 2026-09-23, is the briefing. It plays in the briefing
screen's transmission panel, as the original's `0x1005A59A` case 3 did.

Startup `MINTRO` is outside campaign-event routing. The caller inventory above
is retained so later work does not guess these conditions from filenames.

## Follow-up caller recovery, 2026-09-21

Evidence: `static`, confirmed against the same local Titanium shell. Local-only
logs: `out/fmv-followup-callers.log`, `out/fmv-followup-routes.log`,
`out/fmv-followup-economy.log`, `out/fmv-followup-confirm.log`, and
`out/fmv-replacement-predicate.log`.

- `0x10073DE5` starts mode 1 through `0x1006CBB4(1)` and posts C035.
  Mode 0 posts C01C directly. `MLAND2` therefore belongs to new Commander
  careers, not loading an existing save or aborting a mission.
- `0x10023F12` requires confirmation for contract cancellation. Either the
  sixth presentation name (`+0x1D6`) or first failure successor being `DEATH`
  forbids cancellation. It loads the sixth presentation name as a definition,
  clears the active-contract flag, sets failure and board-open state, invalidates
  offers, and posts C034 (`MLAND`) or C01C when movies are disabled. It does
  not settle a mission, charge a new fee or grant starting assets.
- `0x1004AC2C` permits continuation whenever any Mech is owned. Otherwise it
  compares signed wrapping company net worth (`0x1004A8F8` plus balance) with
  the minimum offered-Mech valuation (`0x10026DB4`), initially 100,000,000.
  The multiplier at `0x10093B68` is exactly 1.0, verified at instruction level.
  Equality passes; an empty offered list retains that sentinel. Commander
  Starport entry (`0x10072619`) and completed Mech/equipment sales call it.
- Selector 4 runs before normal progression. Commander plays `MEND` for either
  result and then chooses continued play or retirement. Linear mode plays it
  only on success, returning to the menu. C03A continued play docks, opens the
  board, invalidates offers/seeds and sets `free_play_unlocked`, preserving
  company assets and named-scenario completion. Retirement uses the existing
  net-worth ending. The existing free-play board can launch unfinished named
  contracts and three independent generated random offers; see
  [random contracts](campaign-random-contracts.md).
  **Corrected 2026-12-20**: the original's free-play board offers no named
  contract (its random contracts are written over them; see
  [free play's named scenarios](free-play-named-scenarios.md)). The named
  offers are this project's, a departure kept by
  [ADR 0297](../decisions/0297-free-plays-named-scenarios-are-marked-and-playable.md),
  which also makes all 23 launchable and marks them done as the original's
  debrief does.
  **Corrected 2026-12-20, the owner's "No ending in free play"** (ADR 0297,
  its amendment): selector 4 plays `MEND` and offers C03A only before free
  play. Free play's named scenario 9 (`lut1cam1`) leads to `LUT4CAM1`; there,
  won or lost, it settles like a contract that ends on the board: the debrief
  pays once, then the Landing (`MLAND`) and the board. BACK does not reopen
  C03A and retirement is not offered. The Commander's death and insolvency
  still end a free-play career, before this test.

## An abort and a defeat that would end the career (OpenMercs, Enhanced, 2026-12-23)

Where a contract's first failure successor is `DEATH`, the original ends the
career on an abort as on a defeat, and plays `MRICH` or `MPOORW` by worth. Under
Enhanced an abort (outcome code 0, the pilot alive) goes back to before the
mission with nothing settled, in co-op for every player, and a defeat (3, or 4
out of time) plays `MDEATH` or `MPOORW` by what the contract's own report says
became of the pilot, a lost `LUT4CAM1` in place of `MEND` among them. Classic is
the original's. The table is in [ADR 0327](../decisions/0327-an-abort-is-not-the-end-of-a-career.md).

## The credits after the story (OpenMercs, 2026-12-24)

The original shows none. Here a roll follows the film that ends the story, under both presets: `MRICH` or `MPOORW` after
`LUT4CAM1`, `MEND` in the linear mode, or the choice to play on. No other ending has it. It is one of the shell's
cinematics (`Cinematic::Credits`), with no film. The cases are in
[ADR 0339](../decisions/0339-the-credits-roll-after-the-storys-last-mission.md).

## What the films show

Looked at 2026-12-23, eight frames or more from each. No film that could end a
story speaks a line or names a contract, but `MEND`'s caption names its battle.

| Film | Seconds | What it shows |
| --- | --- | --- |
| `MDEATH` | 12.5 | Through a wounded pilot's eyes, on the ground by a burning wreck under a red sky: his bloody hand, his helmet out of reach, a man who walks up, aims a gun at him and fires. Red. |
| `MEJECT` | 17.3 | Night, a Mech burning on a dark plain, seen from the ejection seat as it comes down beside the wreck; the parachute falls over the view. |
| `MPOORW` | 12.0 | A dark, shabby room lit by a red sign: a hand with a can of beer, empty cans on the floor, Mechs fighting on an old screen. |
| `MRICH` | 16.7 | A yacht on a blue sea, and a ringed hand with a martini. |
| `MEND` | 83.9 | "Dinju Pass, Battle of Tukayyid": a long fight in a green valley, and at its end one assault Mech standing over it. A victory. |
| `MLAND`, `MLAND2` | 10, 14 | A DropShip lands at night; `MLAND2` captions it "Planet: Outreach, May 10, 3044" first. |
| `MTO` | 12.1 | A DropShip takes off. |
| `MLETTER` | 47.3 | No picture (8 by 8): Colonel Harris's letter, read aloud. |
| `NODATA` | 3.3 | Green lines of code and the words "No data available", spoken too. |
| `DROP`, `LSHIP`, `SHIP`, `SHIPS`, `MBAY`, `SOLARSYS`, `COMSTAR` | 2 to 21 | Small silent panels of the shell. |

## Integration contract

Pilot return movies precede settlement. Commander death discards only the
in-memory flight/career session and preserves existing saves, including the
pre-flight autosave. It must not manufacture a retirement or overwrite the
save with a settled fatal result. Linear death and ejection settle once after
completion/skip. A missing or corrupt movie must not trap the transition.

Movie transitions are transient shell state, not save-format additions. An
interrupted return can reload the last committed save. Landing follows a
successfully committed progression and cannot repeat payment on completion.
Cancellation saves its loaded return definition before landing. Story completion
keeps the settled result pending until the choice is saved; a failed save leaves
the choice open. Continued play preserves the company and unlocks the existing
free-play board. Arrival plays after the first career save and never on loading.
Replacement poverty discards only the current session, preserving prior saves;
completion, skip and missing media all end that session. The original C037
passes different return origins to the player; the unified completion rule is
the current client's event contract.
The original media files, palette, audio and frame timings remain authoritative.
Enhancement is deferred at the owner's request to a later optional setup task.
