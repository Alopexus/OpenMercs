# What the shell shows for Sigurd's contract

Written 2026-12-17 for tester feedback item 28. A tester thought the data for `sig1scn1` was missing
from the shell ("the briefing, perhaps more"). It was: the briefing. The shell read a contract's
briefing text by the wrong name, and for Sigurd's four missions that name holds no text.

The table below is printed by `crates/mercs-shell/tests/sigurd_fields.rs`
(`sigurd_and_bet1_show_what_the_archive_holds`), which walks each mission through the shell's own
screens with the Titanium `MW2.PRJ`: the board's offer line, the contract page, the MercNet
dispatch, the departure review, the briefing (orders, objectives, journal) and the debrief won and
lost. `BET1CAM1` is the comparison, a contract known to be whole. The stills are the self-test's
`MERCS_SELFTEST_TERMS` round (`shell-terms-*.png`, desktop and touch).

## The cause: the briefing is the scene's, not presentation name 0's

The original's briefing screen (`0x100076EB`, [the briefing](campaign-briefing.md)) loads its text
from the resource named by **the scene's first four characters and `BRF1`** (`sig1scn1` gives
`sig1brf1`; the shell DLL carries the `BRF1` suffix beside the briefing's button names). It plays
**presentation name 0** as the briefing movie. This project read the text by presentation name 0 as
well. The two are the same name on most contracts (`BET1CAM1`: `bet1brf1` both), so the fault hid.

On the Titanium archive 126 definitions have a scene briefing, and 23 of them name something else
in presentation name 0:

| Presentation name 0 | Definitions | What the shell showed before |
| --- | --- | --- |
| `NODATA` (a movie, `SMK\NODATA.SMK`; no text) | `SIG1CAM1` to `SIG5CAM1`, `MAS2CAM1`, `MASBCAM1` (Jandex), `MASCCAM1`, `MASDCAM1`, `MASGCAM1`, `SPL1CAM1` | the contract's own text in place of the orders, no objectives, no JOURNAL tab |
| `IVA2BRF1` | `IVA4CAM1` | **another mission's briefing** (IVA2's orders and journal) |
| `DIZ2` (resolves nowhere) | `CAMP`, `NOVICE`, `DEMO`, and the unreachable `*CAM2`/`*CAM3` variants | the contract's text |

The shell now reads the scene's briefing first and presentation name 0 only where the scene has
none (`shell::briefing_orders`; the co-op briefing summary uses the same rule). The movie is still
presentation name 0, as in the original, so Sigurd's later briefings play `NODATA.SMK`; the first,
`SIG1CAM1`, plays its scene's own `SIG1BRF1.SMK` by the owner's correction of 19 December
([every contract's briefing](contract-briefing-fields.md)). The census is
`every_briefing_reads_its_scenes_orders`: every definition with a scene briefing now shows that
briefing's orders and journal.

## SIG1 beside BET1

"Read" is what the shell's view holds; "shown" is what the screen draws from it.

| Field | BET1CAM1 (`bet1scn1`) | SIG1CAM1 (`sig1scn1`) |
| --- | --- | --- |
| Board offer line | in archive, read, shown: `draconis`, 1 August to 15 December 3044, pays 250,000 | in archive, read, shown: `freerass`, 1 September 3049 to 15 February 3050; **pays 0** (item 25) |
| Contract page, body (`CTNT`) | 10 blocks, shown | 10 blocks, shown |
| Contract page, terms | "Salvage allowed" (the gate's answer) | **"Salvage none"** beside "Salvage Rights: Excellent" (item 25) |
| Dispatch news (`NEWS`) | 1,433 characters, shown | the developers' placeholder ("None, why are you reading this?!..."), dropped since item 15; **the pane was empty**. It now says "No news with this contract." |
| Dispatch body | 814 characters, shown | 849 characters, shown |
| Departure review | the contract and its dates | the contract and its dates |
| Briefing orders | `bet1brf1`, 1,108 characters, 4 objective lines | **was the contract's text (770 characters, 0 objectives)**; now `sig1brf1`, 1,002 characters, 2 objective lines (the airfield at Devil's Teeth, Nav Beta) |
| Briefing journal | 1,250 characters | **was missing (no JOURNAL tab)**; now 1,145 characters |
| Briefing movie (presentation 0) | `SMK\BET1BRF1.SMK` | names `NODATA`, which the original plays; **plays `SMK\SIG1BRF1.SMK`**, the scene's own clip, by the owner's correction of 19 December |
| Debrief won | `BET1DBFS`, report 546, news 858 | `SIG1DBFS`, report 524, news 34 |
| Debrief lost | `BET1DBFF`, report 311, news 1,725 | `SIG1DBFF`, report 362, news 34 |

The mission's own objective records (`sig1scn1`'s six `MTBL` lines) are read when the mission is
built and appear in flight and in the debrief's table from a flight's result. The walk flies
nothing, so it does not cover them.

## The other Sigurd missions

Sigurd is two deployments. `SIG1CAM1` runs through `SIG2CAM1` and `SIG3CAM1` (each won) and ends
on a board; `SIG4CAM1` is a board offer of its own, and the walk takes it from a staged board. All four had the same briefing fault, and all four now show
their scene's briefing:

| Mission | Board line | Dispatch | Briefing now | Debrief won / lost |
| --- | --- | --- | --- | --- |
| `SIG2CAM1` (`sig2scn1`, the player's own hovercraft) | none (inside the contract) | none: news and body are both placeholders, so nothing is delivered (item 15) | `sig2brf1`, 948 characters, 2 objectives, journal 1,419 | report 446 / 319 |
| `SIG3CAM1` (`sig3scn1`) | none | news shown (1,588 characters); body a placeholder | `sig3brf1`, 859 characters, 2 objectives, journal 744 | report 436 / 546 |
| `SIG4CAM1` (`sig4scn1`, the player's own Victor) | "Dates not on record", pays 3,000,000 | news and body shown | `sig4brf1`, 757 characters, 2 objectives, journal 742 | report 861 / 857; neither has a news page, as authored |

`SIG2CAM1` and `SIG4CAM1` author their own player seat. The shell's path through them is the same
as for any mission: the career's assigned Mech is not lost on an ejection there
(`remove_ejected_mech`), and co-op guests fly the scene's craft. Nothing in those paths reads text.

## The six presentation names

Resolved in `MW2.PRJ` (every group) and in the install tree beside it (every file, by stem), and
checked by string in `DATABASE.MW2`, `MW2SHELL.DLL`, `SHELLFIX.MW2` and `salvage.mw2`:

| Slot | SIG1CAM1 | Resolves to | BET1CAM1 |
| --- | --- | --- | --- |
| 0, the briefing movie | `nodata` | `SMK\NODATA.SMK` only (no `BWD` resource) | `bet1brf1`: `BWD` and `SMK\BET1BRF1.SMK` |
| 1 | `diz3` | **nowhere** | `diz3`, nowhere |
| 2 | `diz4` | **nowhere** | `diz4`, nowhere |
| 3 | `tkyd` | **nowhere** (the loader overwrites slot 3 from an empty global) | `tkyd`, nowhere |
| 4, the faction | `freerass` | `SMK\FREERASS.SHP` | `draconis`: `SMK\DRACONIS.SHP` |
| 5, the return | `death` | the career's end, by name; no resource | `bet5cam1`: `BWD` |

Slots 1 to 3 have no consumer in the original ([the definition format](../formats/campaign-definition.md))
and hold the same three names on BET1, so nothing is missing there.

## Decisions taken here

- **An empty news pane says "No news with this contract."**, muted, above the contract, on the
  desktop and on touch (`shell::NO_NEWS`). The plan's proposed default.
- The briefing's text follows the original's rule for every definition and both presets: this is
  a correction of a reading, not a departure. A random contract keeps its generated briefing.

## Item 25

"Pays 0" and "Salvage none" on SIG1's board line, contract page and dropship, beside a contract
that declares 3,000,000 C-Bills and excellent salvage rights, were the computed lines item 25
replaced with the declared terms ([contract terms](contract-terms.md)). The table above records
the screens as they were before it.
