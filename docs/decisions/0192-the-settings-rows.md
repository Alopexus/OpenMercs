# ADR 0192: The settings' rows, one table for the Graphics page and the mission menu's Options

- Status: **Built**, 2026-11-11, item 2 of the next ten,
  step 8, and the owner's flight of checklist 16. The menus only: no `RULE`
  version, nothing the simulation reads, no wire change, and no setting's
  default or meaning moved. Unflown.
- Amended 2026-11-12, the owner's word ("Remove option to change renderer
  between hardware and software mid-flight"): the Renderer row left the
  mission menu's GRAPHICS tab, and nothing else switches the renderer in a
  flight. It stays on the title's Graphics page (ADVANCED), from the next
  start. Unflown.
- Related: [the pause menu's design](../PAUSE_MENU_DESIGN.md) (layout A, the
  owner's choice); [ADR 0031](0031-the-mission-menu.md) (the mission menu);
  [ADR 0189](0189-quality-levels.md) (the levels and how a row reaches its
  lever); [ADR 0153](0153-a-field-of-view-setting.md) (the field of view's
  row and its hint).

## Context

The owner flew item 2 on 2026-11-11 and wrote two things under the Graphics
page's lines of checklist 16:

> This graphics page is a mess. There are far too many items in it, far too
> many walls of text and options that overlap their descriptions frequently.
> This needs to be redone properly, with tabbed categories and sensible
> arrangement.

> Additionally, the in-game (pause) settings menu needs to be cleaned-up too
> as it currently can't fit all items vertically on-screen in VR.

Both were true by count.

**The Graphics page** was one column of 44 rows under five headings, with
twelve paragraphs of explanation between the groups: 1,246 words, the
longest 300. A row's label shared its line with its choices, each choice a cell at least
116 points wide, so seven choices took 840 points of a row about 909 wide.
"The status HUD's distance ahead" beside seven distances, and "The
cockpit's bob, of the walk's bounce" beside six, ran under their own
choices. Under the launcher a row also carried its lever's whole name and
value before the choices.

**The mission menu's Options** was a list of rows 72 points apart, made for
five settings. A headset's menu is drawn on a canvas 1280 by 1080, which
lays out 720 points high, and its Options held ten rows: 720 points of rows
before the title and the keys. Item 2 then added ten more settings a player
wants within reach of `Esc`.

The design for the mission menu was already chosen (layout A: a tab for
each group, one-line rows with every choice shown, the chosen row's
explanation in a strip at the bottom, the rows that wait for the next
flight under their own heading). The Graphics page needed the same cure,
and the two had to agree about every row.

## Decision

**One table of rows** (`settings_rows.rs`). A row is an `Id`. The table
gives its label (22 characters at most), its explanation (one to three
sentences), when a change takes effect (at once, from the next flight, when
the game next starts), the lever set over it, why it has nothing to change
where it has not, what it shows now and the edit a change makes. What a row
shows is one of three controls: a few named choices, a number on a track
with its default marked, or one of a longer list between two arrows.
Nothing in the table draws. The Graphics page and the mission menu both
draw from it, so a row has one label, one set of choices and one setter
wherever it is shown.

**The Graphics page** is six tabs under the Options page's own:

| Tab | Rows |
| --- | --- |
| DISPLAY | Resolution, Window, Vertical sync, Render scale, Upscaling, Anti-aliasing, Field of view |
| QUALITY | Quality level; *the level sets* World textures, Ground variety, Shadows, Blast shadows, Window glass, Dash displays, Cockpit lights; *yours to set at any level* Texture size, World dressing, Smoke and fire, Mech textures, Horizon fog |
| COCKPIT | Side displays, Cockpit bob, Flights start, Less flashing |
| HUD | the seven elements and the lead marker |
| VR | HUD distance, HUD width, HUD layout, Compass height, Centre height, HUD on a dash glance, Classic's HUD |
| ADVANCED | Renderer, World renderer, Texture filtering, Mip-maps, Record flights |

- Every row the page had is on one tab and no other: 44 rows. The dash
  displays' refresh and the cockpit lights' reach moved from the cockpit's
  group to QUALITY, under the level that sets them, so a level's seven rows
  are all in sight when one is changed and the level goes out.
- A row is 40 points high. A choice's cell is as wide as its word needs
  and no less than 72 points, and where a row's choices still would not fit
  beside its label the row shows the one in effect between two arrows. No
  row can run under its choices.
- **One strip under the rows** holds the explanation of the row the pointer
  is over or the focus is in, ending with when a change applies. With no
  row pointed at it says what the tab is for, and on QUALITY what the
  choices take of the video memory (ADR 0191). It replaces the twelve
  paragraphs.
- A lever set over a row is tagged LEVER beside the label, and the strip
  names it with its value.
- OFF stands left of ON on every row.

**The mission menu's Options** is layout A as the owner chose it:

| Tab | At once | From the next flight |
| --- | --- | --- |
| GRAPHICS | Quality level, Render scale, Upscaling, Anti-aliasing, Field of view (not in a headset) | World textures, Ground variety, Shadows, Blast shadows, Window glass |
| COCKPIT AND HUD | Cockpit (this flight's mode, under the Enhanced HUD), Dash displays, Side displays, Cockpit bob, Less flashing | Cockpit lights |
| SOUND | Music | |
| VR, in a headset | HUD distance, HUD width, HUD layout (Classic's HUD under the original's), Compass height, Centre height, HUD on a dash glance | |

- The panel is 760 points wide. A row is 36 points high with 2 between
  rows, a heading 26, the explanation's strip four lines. With its tallest
  tab, ten rows and a heading, the panel is 649 points high (687 with the
  Renderer row, until 2026-11-12), inside the
  720 a headset's canvas and any frame of 720 lines or more lay out. On a
  960 by 600 window the rows take what is left and scroll to keep the
  chosen one in view.
- **Keys.** Up and down choose a row; the tab strip is the first, so a pad
  or a stick's hat reaches the tabs with no key of their own. Left and
  right change the tab on the strip and the value on a row, stopping at a
  row's ends. `Enter` steps a value forward and round; on a track it goes
  to the next stop (the render scale's 50, 67, 80 and 100; the field of
  view's next multiple of five). `Q` and `E` (and Page Up, Page Down, Tab)
  change the tab from any row. `Esc` steps back. The pad's left and right,
  which the menu ignored, now do what the arrows do.
- **The mouse** takes a choice by clicking it, sets a track by clicking or
  dragging along it, shows a tab by clicking its name, and has a BACK key
  at the panel's top right. Clicking a row's line chooses it and changes
  nothing.
- A row of this machine's settings changes `graphics.json` through
  `graphics_settings::change`, as the Graphics page does, so it takes
  effect when the page's row would. This flight's cockpit mode switches at
  once as before, and the music's level is kept as before.
- The field of view's separate "default" row is gone: its track carries the
  default's mark.
- A row with nothing to change here is greyed and the strip says why: a
  lever decides it; the flight draws the original's cockpit (the dash
  displays, the cockpit lights); the flight's look is Classic's (the render
  scale, upscaling, and the rows that change the world's textures and
  shadows; anti-aliasing stays, since Classic takes it); or the run read no
  settings file (a self-test or a review, which still holds the headset
  HUD's place and the field of view for itself, as before).

The first page (Resume, Options, Restart, Abort, Quit), its questions and
the wait keep their tall rows: they are the ones a player hits in a hurry.

## What went

- The mission menu's ten step outcomes (`StepVrHudDistance` and the rest)
  are one, `Outcome::Change(Setting, Change)`.
- The step-forward helpers the old rows called: `vr_hud_place`'s six
  `step_*` and `Placement::next_*`, its `*_words`, `Layout::next`,
  `Lock::next` and `Lock::title`, `vr_hud_classic::words`,
  `sound_settings::step_music` and `music_words`. A row now sets a value by
  name through `vr_hud_place::set` or the settings' edit.
- The Graphics page's `field_of_view_row` and `render_scale_row`.

## Checked

- `settings_rows`' tests: every row of the page on one tab and no other
  (44); labels of 22 characters at most and explanations of 260; each
  choice taken is the choice shown; left and right stop at a row's ends and
  `Enter` goes round; a row changed by hand lights no level and a level
  chosen sets its rows again; the strip's words.
- `mission_menu`'s tests: the tabs and what each holds, and no renderer row
  in any flight's tab (2026-11-12); the strip and `Q`,
  `E` turning the tabs; a row's keys and clicks; a greyed row changing
  nothing; **the panel inside a headset's canvas** and inside 1280 by 720
  and 3840 by 2160 with every tab whole, and scrolling on 960 by 600; every
  tab painted at a headset's canvas, at 1920 by 1080 and at 960 by 600 with
  each row chosen in turn.
- The row that writes the file a flight reads
  (`graphics_row_tests`) clicks World renderer and Mip-maps on the
  ADVANCED tab as it clicked them on the long page.
- Stills from the release client: the shell's self-test writes each tab of
  the Graphics page (`shell-options-graphics-display.png` and the other
  five), and a flight's self-test the mission menu's tabs over the cockpit
  (`mission-menu-options*.png`) and alone on a headset's canvas
  (`mission-menu-canvas-*.png`).

## Consequences

- A new setting is one `Id` with its label, explanation and choices, and an
  entry in a tab of each menu. The tests refuse a label that is too long
  for its line or a row left off the page.
- The mission menu's stills in a self-test draw the rows as a game played
  has them (`settings_rows::show_as_played`): a self-test reads no settings
  file, and would otherwise show every row greyed.
- No headset has flown the new Options. The row height in a headset is the
  desktop's 36 points, which is 54 of the canvas's pixels.
