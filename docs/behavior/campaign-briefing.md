# The briefing screen, its two pages and its movie

Recovered 2026-09-23 from the local `MW2SHELL.DLL` (the same verified binary
as [deployment](campaign-deployment.md)). Decompiler output stayed local.
Addresses are preferred virtual addresses.

## What the original's screen holds

`ShellWindowProc` case `C012` builds the briefing with `0x10059A4A`, and its
callback `0x1005A59A` handles the buttons.

- **The text.** `0x100076EB` loads the briefing resource, the scene's first
  four characters plus `BRF1` (`bet1brf1`). It reads the `ORDR` chunk and
  hands it to `0x10007609`. That routine fills one text panel after another
  in the rectangle at (34, 29), 301 by 370, through `0x100765D9`, until the
  text runs out. A panel ends when it fills or at the page-break escape.
- **Two panels are kept.** The constructor keeps the first panel and the
  second, and discards the rest. Panel 0 is shown. The `lbas` button
  (`0x1005A59A` case 1) toggles between panel 0 and panel 1.
- **The movie plays in a window on the screen.** The `lbav` button (case 3)
  opens the briefing movie, presentation name 0, in a player at (377, 26).
  The text panels stay up. The constructor does not start the movie; the
  button does.
- The other buttons: `lbal` launches (case 4, `C011`, after the "You can
  assign only %d starmates" check), and `lbbe` returns to the dropship (case
  6, `C036`). Hotspot 7 posts `C02D`, and so does typing the five-letter code
  at `0x100B86F8`.
- Docked, or with no Mech assigned to the player, the text panel shows "You
  must choose a contract before proceeding…" or the screen prints "PLAYER
  MUST BE ASSIGNED A MECH" instead.

## The markup, and the second page

`0x100073F0` substitutes before the page is laid out:

| Escape | Meaning |
| --- | --- |
| `\p` | the player's name (`0x1004A254`) |
| `\m` | the company's name (career `+0x102`), as in "TO \m DROPSHIP" |
| `\q` | a caller's string; the briefing passes its own |
| `\r` | removed |
| anything else | kept as the two characters |

The page routine reads `\n` (line end), `\t` (indent; a run lines fields
up), `\c` (centre the line), `\l` (the large face) and `\s` (end the panel).
`iva3brf1` and `iva5brf1` use stray escapes such as `\.` and `\+` as their
corrupted-transmission effect, and those print as written.

**The second panel is the *MechWarrior's Campaign Journal*.** All 68
briefing resources carry one. 64 put `\s` directly before its heading, so the
toggle is orders then journal. The other four (`bet1brf1`, `gra2brf1`,
`out1brf1`, `wol1brf1`) have no `\s`, and there the split falls wherever the
first panel fills. The journal is dated entries in the pilot's voice: 127
datelines across the 68, with irregular forms the text keeps ("Later, April
3, 3049", "Februray 7, 3049", "tMay 3, 3045"). The orders carry 141 objective
lines, labelled `Target`, `Bonus`, `Bounty` or `Return`.

The text is Windows-1252; `0x92` is the apostrophe.

## What this project does

- `mercs_campaign::authored` decodes Windows-1252 and lays each line out as
  a title, heading, section, dossier field, objective, journal date,
  directive or paragraph. That classification is this project's reading of
  the authored layout; the original drew every line in one face.
- The briefing splits at `\s`. For the four briefings without one, it
  splits at the journal's heading rather than at a pixel overflow. The pane
  scrolls instead of paginating, so the heading is the split the original's
  author intended.
- ORDERS and JOURNAL tabs replace the single toggle. The orders show first
  each time, as panel 0 did.
- The movie plays in the briefing's transmission panel, not over the
  window ([ADR 0033](../decisions/0033-window-filling-fmv.md), amended). It
  starts on entry rather than on the `lbav` button. **The owner chose to keep
  that on 2026-09-23**; the original's button is the classic behaviour if a
  classic configuration ever offers it.
- MercNet and the contract text use the same layout; `NEWS` and `CTNT` share
  the markup.
- **The text is the scene's briefing** (`sig1brf1` for `sig1scn1`), as
  `0x100076EB` names it, and presentation name 0 only where the scene has
  none. Until 2026-12-17 the text was read by presentation name 0, the
  movie's name, which is `NODATA` on Sigurd's missions and on `MAS2`, `MASB`, `MASC`, `MASD` and
  `MASG`, and
  `IVA2BRF1` on `IVA4CAM1`, so those briefings were missing or wrong
  ([item 28](sigurd-contract-fields.md)).
- **The text writes itself in** (an addition the owner asked for on
  2026-12-20; presentation only, both presets, desktop, touch and the
  headset's panel): the ORDERS, the JOURNAL and an opened MercNet article
  draw in letter by letter at 600 letters a second, each letter appearing
  near white and cooling to its own colour over 0.3 s
  (`crate::write_in`). A page full of the desktop's pane, about 1,700
  letters, takes a little over three seconds. The page is laid out whole
  from the first frame and only the letters' colours change, so nothing
  moves while it draws and the
  finished page is the page as it was drawn before. A page writes in the
  first time it is shown in a visit to its screen; coming back shows it
  finished. Any click, key, pad button or scroll finishes it at once and
  still does what it does. **Less flashing takes away only the glow** (the
  owner, 2026-12-20): the text still writes in at the same speed, with the
  same sound, the same skip and once a visit, but each letter appears in
  its own colour, so nothing on the page is brighter than the finished
  page. The original's text-draw sound, item 50 of the shell's sound run
  ([shell-audio](shell-audio.md)), loops while the letters draw.

Tests: `authored::tests`, `deployment_tests::the_briefing_carries_its_orders_and_its_journal`,
`screens::the_briefing_movie_plays_in_its_panel_and_the_rest_fill_the_window`,
`write_in::tests`, `shell_touch::tests::orders_and_an_article_write_in_and_settle_on_todays_page`,
and the archive census `media::tests::every_briefing_lays_out_its_orders_and_its_journal`.
