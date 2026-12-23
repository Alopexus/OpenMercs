# The pause menu: a design to choose from

Written 2026-11-11 for the owner, as step 8 of item 2 in the plan of the next ten. You asked for the in-game pause menu to be overhauled so it can hold the new settings, with a design first. Nothing here is built. It ends with three questions.

## What the menu is today

`Esc` in a flight opens a glass panel 690 pixels wide with four or five tall rows: Resume, Options, Restart as Classic or Enhanced, Abort mission, Quit game ([ADR 0031](decisions/0031-the-mission-menu.md)). Options is a second page of the same tall rows, one setting each: the renderer, the cockpit's mode, the music's level, the field of view and a row that returns it to 60. A headset adds six rows for the status HUD's place.

Each row is 96 pixels high, so seven fill a 1080p screen. Enter steps a value forward and nothing steps it back, except on the field of view. That was fine for five settings.

## What it has to hold now

Item 2 added a quality level and nine rows under it. These are the settings I think a player wants within reach of `Esc`, by when each takes effect. The Graphics page in the title's Options already holds all of them.

| Group | Setting | Takes effect |
| --- | --- | --- |
| Graphics | Quality level (Low, Medium, High, Max) | its rows, each as below |
| | Frame rate cap (Off, 30 to 144) (added 2026-11-28, checklist 35) | at once |
| | Render scale (50 to 100%) | at once |
| | Upscaling (Linear, FSR) | at once |
| | Anti-aliasing (Off, SMAA) | at once |
| | Field of view | at once |
| | Renderer (hardware, software) | at once |
| | World textures, ground variety, window glass | the next flight |
| | Shadows, a blast's own shadows | the next flight |
| Cockpit and HUD | Cockpit mode (Active, Quiet) | at once |
| | The dash displays' refresh | at once |
| | The dash's side displays (model, silhouettes) | at once |
| | The cockpit's bob | at once |
| | Less flashing | at once |
| | The cockpit's own lights' reach | the next flight |
| Sound | Music | at once |
| VR, in a headset | The status HUD's distance, width, layout, heights, dash glance | at once |

That is about 20 rows on a desktop and 26 in a headset. At 96 pixels a row the list would be three screens long.

Left out on purpose: the resolution and the window (Alt+Enter covers the window, and a resolution change mid-flight rebuilds every target), texture filtering and mip-maps (they need a restart), and binding a stick, which you answered on 2026-11-10 with "Leave it".

## Layout A: tabs and one-line rows

Options becomes a wider panel with a tab for each group. A row is one line of 44 pixels with its label on the left and its choices on the right. Left and right change the value in either direction, Enter steps it forward as now. The chosen row's explanation shows in a strip at the bottom, so the rows stay short. A row that waits for the next flight says so on the row.

```
+------------------------------------------------------------------------+
|  OPTIONS                                                               |
|  [GRAPHICS]    COCKPIT AND HUD    SOUND    VR                          |
|  --------------------------------------------------------------------  |
|  Quality level                      LOW   MEDIUM  [HIGH]   MAX         |
|  Render scale                       <  100%  >                         |
|  Upscaling                          LINEAR  [FSR]                      |
|  Anti-aliasing                      OFF  [SMAA]                        |
|  Field of view                      <  60  >      ----|------          |
|  Renderer                           [HARDWARE]  SOFTWARE               |
|                                                                        |
|  FROM THE NEXT FLIGHT                                                  |
|  World textures                     ORIGINAL  [REMADE]                 |
|  Ground variety and slope materials OFF  [ON]                          |
|  Shadows                            OFF   NEAR  [FULL]                 |
|  A blast's own shadows              OFF   SIMPLE  [FULL]               |
|  Window glass                       OFF  [ON]                          |
|  --------------------------------------------------------------------  |
|  High sets the remade textures, full shadows and the dash's displays   |
|  at 60 Hz, and draws the whole window.                                 |
|                                                                        |
|  UP DOWN row    LEFT RIGHT change    Q E tab    ESC back               |
+------------------------------------------------------------------------+
```

The first page keeps its five tall rows. They are the ones a player hits in a hurry, and Abort and Quit should stay hard to take by accident.

What it costs to build: the panel, the tabs and a row drawn three ways (choices, a stepped number, a slider). Each row calls the setter the Graphics page already calls, so the two can't disagree about a value. Keys, the mouse and a stick's hat all drive it, as they drive the menu today. I'd size it at two sessions with its tests and stills.

## Layout B: the title's Options pages over the paused flight

Options in a flight opens the same Graphics, Sound and Controls pages the title has, drawn over the frozen frame.

```
+------------------------------------------------------------------------+
|  OPTIONS      GAME   GRAPHICS   SOUND   CONTROLS             [BACK]    |
|  --------------------------------------------------------------------  |
|  Quality                                                               |
|    Quality level          [LOW] [MEDIUM] [HIGH] [MAX]                  |
|    A level sets seven rows below and suggests a render scale: 67% at   |
|    Low, 80% at Medium, the whole window at High and Max. ...           |
|  Display                                                               |
|    Renderer               [GPU] [CPU]                                  |
|    World renderer         [GPU] [CPU]                                  |
|    Resolution             [1920x1080] ...                              |
|    Render scale           ----------|                                  |
|    ...                    (the page scrolls for four more screens)     |
+------------------------------------------------------------------------+
```

Nothing new to keep in step, and every setting the title has is there. Against it: those pages are long, they are written for a mouse at a desk, and their paragraphs of explanation are hard to read in a headset. They also hold rows that can't change in a flight (the career's ruleset, the resolution), which would each need greying. It is the cheapest to build, about one session.

## Layout C: today's list, grouped, scrolling

Keep the tall rows, add a heading before each group and let the page scroll.

```
+--------------------------------------+
|  OPTIONS                             |
|  GRAPHICS                            |
|  +--------------------------------+  |
|  | QUALITY: HIGH                  |  |
|  | Sets seven rows. Enter steps   |  |
|  +--------------------------------+  |
|  | RENDER SCALE: 100%             |  |
|  | Enter steps                    |  |
|  +--------------------------------+  |
|  | UPSCALING: FSR                 |  |
|  | ...           (17 more rows)   |  |
+--------------------------------------+
```

The least work, half a session. But a player scrolls through three screens to reach the music, and Enter still only steps forward.

## What I recommend

Layout A. It fits each group on one screen, shows every choice of a row at once so a player sees what the alternatives are, and reads in a headset because the long text is in one place at the bottom. B is tempting for its cost, but it puts the title's densest page in front of a player mid-fight.

In a headset I would keep A's rows at 56 pixels, not 44, and check them in a flight before calling it done. No headset has flown any of item 2 yet.

Classic and Enhanced share this menu today, and I would keep that. A row that only matters under Enhanced is greyed under Classic with a line saying why, as the Graphics page does. That changes nothing Classic draws in a flight.

## Questions

1. **Which layout?** A (my recommendation), B or C.
2. **Do the rows that wait for the next flight belong in the pause menu?** I recommend yes, under their own heading as drawn above. A player who sees a slow frame wants to drop the shadows now and have it hold from the next mission, without going back to the title. The other answer is to show only what takes effect at once and leave the rest to the title's Graphics page.
3. **Is it built before your flight of item 2, or after?** I recommend after. You asked for the design before the flight build, and you will judge the rows better once you have used them on the Graphics page. If you want it in the same flight, it adds about two sessions before the build.

## The owner's answers (2026-11-11)

1. Layout A, the tabs and one-line rows.
2. Yes, the rows that wait for the next flight are in the pause menu, under their own heading.
3. After the flight of item 2.

So the overhaul is the first thing built once he has flown item 2, from whatever that flight says about the rows.

## Built (2026-11-11)

He flew item 2 with checklist 16 and wrote that the pause menu "can't fit
all items vertically on-screen in VR", and that the title's Graphics page
was "a mess" that "needs to be redone properly, with tabbed categories".
Layout A is built for the pause menu, and the Graphics page is rebuilt the
same way from the same table of rows
([ADR 0192](decisions/0192-the-settings-rows.md)).

What differs from the drawing above:

- A row is 36 points high, not 44, with the same rows in a headset. The
  tallest tab then stands inside a headset's canvas with room over (687
  points of 720; 649 since the Renderer row left). On the canvas a row is
  54 pixels.
- The tab strip is the page's first item, so up reaches it and left and
  right change the tab from a pad or a stick's hat. `Q` and `E` change it
  from any row.
- `Enter` steps a value forward and round.
- The field of view's "default" row is gone. Its track carries the
  default's mark.
- A BACK key for the mouse stands at the panel's top right.
- A blast's own shadows are OFF or ON (his answer on the checklist).
- The Renderer row left the GRAPHICS tab on his word of 2026-11-12
  ("Remove option to change renderer between hardware and software
  mid-flight"). It stays on the title's Graphics page, from the next start.

Stills: a flight's self-test writes `mission-menu-options.png`,
`mission-menu-options-row.png`, `-cockpit.png`, `-sound.png` and `-vr.png`
over the cockpit, and `mission-menu-canvas-graphics.png` and the other
three tabs alone on a headset's canvas.

## The CONTROLS page (2026-12-24)

A third page, from a row of its own after OPTIONS
([ADR 0031](decisions/0031-the-mission-menu.md), *The controls at a
glance*). It has Layout A's title, BACK and tab strip on a wider panel,
1240 by 700 points at most, and nothing on it can be chosen but the tab.
Six rows fit the first page of a 960 by 600 window by lowering each from 64
points to as little as 48; on the touch frame six rows are 49 high.

Stills: a flight's self-test writes `mission-menu-controls-<tab>.png` over
the cockpit, and `mission-menu-controls-canvas-<tab>.png` on a headset's
canvas.
