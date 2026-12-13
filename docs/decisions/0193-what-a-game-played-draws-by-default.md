# ADR 0193: What a game played draws by default, the launcher's three levers that mattered

- Status: **Built**, 2026-11-12, item 1 of the next ten,
  the defaults. No `RULE` version and no wire change. The third default
  changes which ground a single-player flight collides with on twenty
  scenes, for a game played and not for a run that reads no settings.
  Unflown.
- Related: [the census of the launcher's levers](../LAUNCHER_LEVERS_CENSUS.md)
  and the owner's four answers in it; [ADR 0050](0050-world-dressing.md)
  (the world dressing); [ADR 0049](0049-world-assets-remade.md) (the remade
  world and its sheets' collision); [ADR 0189](0189-quality-levels.md) (the
  settings a run plays under).

## Context

Item 1 wants `mercs-client.exe` by itself to fly what the owner's launcher
flies. The census counted what stands between the two: of the 96 levers a
flight is handed, five change the picture when left out, one more could
not be shown by the test, and one stops the exe starting. The owner
answered its four questions on 2026-11-11:

1. The world dressing on by default under Enhanced? "Yes."
2. A fresh install opens at the desktop's own resolution, borderless, with
   the Resolution row there to change it? "Agree with recommendation."
3. The remade world on by default under Enhanced, on the maps that have
   packages? "Yes."
4. A fresh install keeps recording off and starts flights without waiting?
   "Yes." Nothing to build: both are already so.

One rule holds every check still and decides how each default is built:
**a run that reads no settings file draws what it drew.** A self-test, a
review, a probe and the archive suites read `Graphics::default()` or no
settings at all, so a default cannot simply move there. It moves for a run
that plays under settings (`graphics_settings::played`: the file's, or a
fresh install's), as the remade textures' did in ADR 0189.

## Decision

**The world dressing is on for a game played.**
`Graphics::dressing` is `true` by default, and `dressing::chosen` reads it
through `played()`: the file's row for a game played, on for a fresh
install, and off for a run that plays under no settings, which draws none
unless `MERCS_DRESSING` asks, as before.

- The file names the row `world_dressing`. Until now it was `dressing`,
  off "until the owner has flown it", so every file written so far says
  `false` whether or not anyone chose that. That name is read no more, and
  a file from before takes the default. The only such files are the
  owner's.
- Enhanced only, the GPU world only, drawn only: none of that moved.

**A fresh install opens borderless at the desktop's size.** Where there is
no `graphics.json` to read, the settings are `Graphics::fresh`: the
defaults with the window fullscreen, which is borderless at the monitor's
own resolution (`Fullscreen::Borderless`). The Window and Resolution rows
change it, and Alt+Enter switches it as ever.

- `MERCS_RESOLUTION` names a window, so a run with that lever and no file
  opens the window it asks for.
- `Graphics::default()` stays 960 by 600 in a window. It is what a run
  that reads no file opens, and what the tests compare against.
- Nothing is written until a row is changed, so a player who changes
  nothing gets the same on every start.

**The remade world is drawn on the twenty scenes it is flown on.** With
`MERCS_WORLD_ASSETS` unset, a single-player flight of a game played draws
the remade world's sheets and structures on `world_assets::REMADE_SCENES`
where its packages are found (beside the exe in `world-packages`, or where
`MERCS_WORLD_ASSETS_DIR` says):

    sig2scn1  lut3scn1  lut4scn1  lut6scn1  tra1scn1  tra2scn1  tra3scn1
    tra4scn1  gra1scn1  gra2scn1  gra4scn1  iva1scn1  iva3scn1  iva5scn1
    sur1scn1  mou1scn1  rec1scn1  spa1scn1  spa2scn1  spa3scn1

  **Eight have joined since** (28 scenes): out1scn1 to out4scn1 with their
  terrain made anew, on the owner's answer to checklist 27; and dom1scn1,
  rog1scn1, med1scn1 and myb1scn1, which share those mountains and five
  ranges of their own, on his answers to checklists 28 and 29, once
  med1scn1's tunnel was built
  ([ADR 0216](0216-a-range-may-have-a-bore.md)).

- They are the scenes the flight launcher has drawn remade since stage 13,
  so the default is the world the owner has flown, scene by scene. A scene
  joins the list when he has flown it. Packages found for any other scene
  are not drawn unless the lever asks.
- `world_assets::for_flight` sets the flight's default as its mission is
  assembled, before anything of the flight reads `world_assets::chosen`.
  The lever, where it is set and reads, still decides.
- **It is on the simulation's path.** Under the ground relief rule a
  flight collides with the remade sheets it draws
  ([ADR 0049](0049-world-assets-remade.md)). That is what the owner's
  flights of these scenes have done since stage 13. A recording names the
  sheets it collided with, so a replay is the same whatever the default.
- **A net game keeps the archive's ground**: its ground is the server's,
  which holds no packages.
- **Classic's look refuses the remade world** further on, as before.
- A run that plays under no settings draws the archive's world unless the
  lever asks, as before.

**Recording and the waits** stay as they are: off for a fresh install,
the launcher's for a review.

## Checked

From the release client with no launcher between, only the archive, the
output folder and the packages' roots in its environment
(`<lane-scratch>\menus\defaults-proof.sh` and `defaults-proof2.sh`,
the runs in `<lane-scratch>\menus\proof\`). A self-test reads no
settings file, so "a game played" is stood in for by `MERCS_QUALITY=high`,
which gives the run a fresh install's settings under that level.

| Run | The remade world | The dressing |
| --- | --- | --- |
| sig2scn1, no settings | the archive's | none |
| sig2scn1, played | "draws the remade world by default", seven sheets collided with remade | on, 309,580 props |
| bet1scn1, played | the archive's (not on the list) | on, at 100% |
| bet1scn1, no settings | the archive's | none |

- **A run with no settings is unmoved**: bet1's 13 flight stills are
  identical in RGB to the control from before item 2.
- **The defaults are the only difference**: sig2 played with both defaults
  declined by their levers, and the level's two at-once rows set as a
  plain run has them, draws the plain run's 8 flight stills exactly.
- Tests: `default_of` over the list, a scene off it, a net game, no
  settings and no packages; the dressing's row through `played`; a file
  naming the old `dressing` taking the default and the new name kept; a
  missing file read as a fresh install's, borderless unless the
  resolution's lever asks, and equal to the defaults in everything else.

## What is left of item 1

`MERCS_PRJ`: the exe still exits without it. The first-run setup (finding
the install, checking its files, remembering the path, a window that says
what is missing) is the next piece.

## Consequences

- With these and ADR 0189's textures, a packaged exe started with only
  `MERCS_PRJ` set draws what the owner's Enhanced flight draws, apart from
  the review's waits and recording.
- The owner's own `graphics.json` says `"fullscreen": false`, so his bare
  exe opens the 960 by 600 window it always did until he changes the
  Window row. His dressing row reads as on.
- A level could now carry the dressing's density as a row if the GTX 960
  needs it. Its levels were timed with the dressing on already, since the
  census on the R2 has always set it.
