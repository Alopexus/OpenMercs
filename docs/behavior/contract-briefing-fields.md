# What every offered contract's briefing shows

Written 2026-12-19 after a tester found `MASCCAM1` with no JOURNAL tab and no briefing transmission.
The tables are printed by `crates/mercs-shell/tests/contract_fields.rs` from the Titanium `MW2.PRJ`
and the install tree beside it. The method is [Sigurd's contract fields](sigurd-contract-fields.md):
each field is in the archive or the install tree, read by the shell, and shown on a screen.

## The finding

- **The journal was fixed on 17 December, after the tester's build.** The shell used to read a
  briefing's text by presentation name 0, which is the briefing *movie*'s name. On ten offered
  missions that name is `NODATA`, which has no text, so the briefing showed the contract's own text
  with no objectives and no JOURNAL tab. Since then the shell reads the scene's briefing, as the
  original's `0x100076EB` does ([the briefing](campaign-briefing.md)). The tester's build predates that change. At the current
  code all 112 offered missions show their orders, their objectives and their journal.
- **The transmission is the original's.** `MASCCAM1` names `NODATA` as its briefing movie, and the
  shell plays `SMK\NODATA.SMK`: 50 frames at 15 a second (3.3 seconds), with sound, reading "NO DATA
  AVAILABLE". The original ships no clip for this scene. Nothing in the archive, the install tree
  or the shell DLL names a `MYB1` movie.

## MASCCAM1, field by field

Scene `Myb1scn1` (the free-play table's `myb1SCN1`). "Read" is what the shell's view holds, and
"shown" is what the screen draws from it.

| Field | In the original's files | Read and shown |
| --- | --- | --- |
| Board offer line | the definition `masccam1` (`BWD`) | `Fedcom`, 1 December 3046 to 15 January 3047, pays 750,000 |
| Contract page | the body, 589 characters | 9 blocks; pays 750,000; salvage allowed |
| Dispatch news | 1,793 characters | delivered, 1,735 characters shown |
| Dispatch body | 589 characters | 520 characters shown |
| Departure review | the definition's dates | "Runs 1 December 3046 to 15 January 3047." |
| Briefing orders | `myb1brf1` (`BWD`) | 874 characters, 3 objective lines |
| Briefing journal | `myb1brf1`'s second panel | 734 characters: the JOURNAL tab, on the desktop and on touch |
| Briefing transmission | presentation 0, `nodata`: `SMK\NODATA.SMK` only | plays the "NO DATA AVAILABLE" clip, as the original does |
| Debrief, won | `Myb1dbfs` (`BWD`) | on file; report 464 characters, news 515 |
| Debrief, lost | `Myb1dbff` (`BWD`) | on file; report 423 characters, news 614 |
| Presentation 1 to 3 | `diz3`, `diz4`, `tkyd`: nowhere | no consumer in the original, the same on every contract |
| Presentation 4, the faction | `Fedcom`: `SMK\FEDCOM.SHP` | the board line's faction |
| Presentation 5 | `masccam1`: the definition itself | — |

Before 17 December the briefing row read "the contract's text (520 characters), 0 objectives, no
journal". The test reproduces that reading when the shell is made to read presentation name 0 again.

## Every contract a board can offer

The contracts are those on the Commander's and the Mercenary's first boards, on every board those
contracts end on, and in the free play's named-scenario table. Random contracts are generated and
read no definition. There are 36 contracts with 112 missions.

**No mission lacks a journal.** Twelve name no transmission of their own. Eleven of them have none
anywhere in the original's files; the twelfth, `SIG1CAM1`, plays its scene's own clip by the owner's
correction (below):

| Mission | Scene | Journal | Transmission | Verdict |
| --- | --- | --- | --- | --- |
| `SIG1CAM1` | `sig1scn1` | 1,145 | `NODATA` | **plays `SMK\SIG1BRF1.SMK`**, the scene's own clip, by a correction (below) |
| `SIG2CAM1`, `SIG5CAM1` | `sig2scn1` | 1,419 | `NODATA` | the original has none |
| `SIG3CAM1` | `sig3scn1` | 744 | `NODATA` | the original has none |
| `SIG4CAM1` | `sig4scn1` | 742 | `NODATA` | the original has none |
| `MASBCAM1` | `dou1scn1` | 902 | `NODATA` | the original has none |
| `MASCCAM1` | `Myb1scn1` | 734 | `NODATA` | the original has none |
| `MASDCAM1` | `med1scn1` | 944 | `NODATA` | the original has none |
| `MASGCAM1` | `dow2scn1` | 657 | `NODATA` | the original has none |
| `MAS2CAM1` | `sur1scn1` | 697 | `NODATA` | the original has none |
| `NOVICE25` | `sig2scn1` | 1,419 | `sig2brf1`: no such file | the original has none; the panel says "No video for this briefing; read the mission orders" |
| `NOVICE26` | `sig3scn1` | 744 | `sig3brf1`: no such file | the original has none; the same line |

Before 17 December the first ten of these also showed no journal. The fix of that day
(`shell::briefing_orders`) mended them all.

## SIG1CAM1 plays its scene's clip, a correction (19 December)

`SMK\SIG1BRF1.SMK`, eight seconds of a mountain range with no sound, is the one clip shipped for
`sig1scn1`, and the Mercenary mode's `NOVICE24`, which flies that scene, plays it. The Commander's
`SIG1CAM1` names `NODATA` and the original plays the "NO DATA AVAILABLE" clip there. The owner's
decision of 19 December: "Yes play the mercenary mode's 8-second briefing clip on the commander's
first siguard mission as I suspect that the "NO DATA" for that in commander mode was an oversight by
the developers."

So the briefing's transmission of `SIG1CAM1` plays `SIG1BRF1`, on the desktop and on touch, in both
presets. It is a presentation correction: the definition is read as written (its presentation name
0 is still `NODATA`, and a save holds the definition and not the clip), no ruleset byte moves, and
the co-op briefing summary is unchanged. One table holds it, `shell::BRIEFING_CLIP_CORRECTIONS`:
each row names the definition, the name it must find in presentation name 0, the clip to play and
the definition that already plays that clip. A definition of another edition that names something
else is left alone. The briefing view's `video` and the client's player both ask
`shell::briefing_clip`, so the panel and the film cannot disagree. The clip has no sound track; the
player plays it silent, as it does for `NOVICE24`: all 120 frames (8 seconds at 15 a second), then
"Video complete". To see it in the window: `MERCS_SELFTEST_BRIEFING=sig1cam1` (or `sig1cam1,classic`)
with `mercs-client --selftest-m7-native`, and `MERCS_TOUCH_SHELL=on` for the touch screen.

The other nine missions that name `NODATA` keep it: no clip of their scene's own exists. The census
looks for any `.smk` file in the install tree whose name begins with the scene's four characters,
and any symbol named `<scene>brf*` in the archive outside the briefings' text, and finds none for
`sig2`, `sig3`, `sig4`, `dou1`, `myb1`, `med1`, `dow2` and `sur1`. The register entry is in
`docs/divergences-from-the-original.md`.

## A neighbouring finding, not changed

Thirteen of the free play's 23 named scenarios turn into definition names the archive lacks:
`big1cam1`, `buz1cam1`, `dom1cam1`, `dou1cam1`, `dow2cam1`, `myb1cam1`, `rec1cam1`, `rev1cam1`,
`rog1cam1`, `sur1cam1`, `wou1cam1`, `med1cam1` and `mou1cam1`. The builder at `0x1000A530`
replaces `SCN` with `cam`, and the shipped definitions for those scenes are the `MAS*` contracts.
A free-play board offers three uncompleted entries in table order, and the first ten are
defined. So a board reaches the undefined names only after ten named scenarios are completed. The
census lists them and does not open them. They are followed up in
[free play's named scenarios](free-play-named-scenarios.md).

Tests: `contract_fields::masccam1_shows_what_the_archive_holds` (the table above),
`masccam1_briefing_has_its_journal_and_the_originals_transmission`,
`sig1cam1_briefing_plays_its_scenes_own_clip`,
`every_briefing_clip_correction_is_held_to_the_archive` and
`every_offerable_mission_shows_its_journal_and_its_transmission` (the census, which pins the nine
that play `NODATA`, `SIG1CAM1`'s clip and the two with no file); the client's
`media::tests::sig1cam1s_briefing_asks_for_its_scenes_own_clip`.
