# ADR 0188: The cockpit displays' refresh, drawn again at most 60 times a second

- Status: **Built**, 2026-11-10, item 2 of the next ten,
  step 3. Drawing only: no `RULE` version, nothing the simulation reads, no
  wire change. 60 Hz for a game played; every frame, as before, for a run
  that never reads the machine's settings, so the self-tests and the
  archive suites are unmoved. Unflown.
- Related: [the quality proposal](../QUALITY_PRESETS_PROPOSAL.md) (the row
  *Cockpit displays' refresh*: 20, 30, 60 Hz, every frame), the levels'
  contents agreed by the owner on 2026-11-10 ("As proposed");
  [the dash's screens' cache](../perf/dash-screens.md) (task B4, which
  draws a screen only when its readings change).

## Context

The remade cockpit's dash has displays the game draws itself: the radar,
the target and damage pages with their turning models, the lance, the
gauges. Since task B4 a page whose readings stand is served from a cache
and not drawn. What is left is the pages that are new every frame: the
radar's sweep, a turning model, the ORDNANCE picture, a start-up's scan.
At 144 frames a second those are drawn 144 times a second, on the CPU (the
canvas built and packed) and on the GPU (the screen redrawn into the
atlas, its model drawn, its finer levels made again). The proposal counted
about 0.5 ms of CPU a frame on the 3090 at 144 for a cap at 60 Hz, its
largest CPU item left in a quiet frame.

## Decision

**The cap.** The dash's screens are drawn again at most so often, counted
on the simulation's clock (181 ticks a second). The clock is cut into
slots of 3 ticks at 60 Hz, 6 at 30 and 9 at 20, and the first frame in
each slot draws them; every frame where there is no cap. Slots keep the
rate exact: counting 3 ticks from the last drawing gave 54 a second for 60
at 144 frames a second, since a frame lands a tick late now and then.
Between two refreshes a screen keeps the
picture it has: its canvas, its model and its feed wait for the next one.
A screen with nothing drawn yet (the first frame, a new upload of the
interior, a redraw something forced) is drawn at once, whatever the clock
says.

**What it does not hold back.** The lamps, the gauges' arcs, the stick and
throttle, and the screens' own noise, scanlines, tears and signal loss:
those are lights, parts and shader terms, not a screen's picture, and move
every frame. The HUD of either preset is not a dash display and is not
capped.

**Why the simulation's clock.** A count of ticks is the same on every
machine and in every recording, so a run that asks for a cap by the lever
draws the same screens at the same ticks each time. A wall clock would not.

**The setting.** `Graphics::display_refresh`: `hz20`, `hz30`, `hz60` or
`frame`. **60 Hz by default** for a game played, the proposal's High, and
a file from before the row takes it. `MERCS_DISPLAY_REFRESH` (`20`, `30`,
`60`, `frame`) over it. **A run that never read the file draws every
frame** (`display_refresh` answers `frame` unless the lever names another):
a self-test, a review and a probe draw every display every frame as they
always have, which is the proposal's rule that the checks run at Max. A
flight started by a launcher does read the file (`main` activates the
settings for every run but a self-test, a comparison, a probe and a
`--make`), so the owner's flights take 60 Hz without a lever. The row is "The dash's displays refresh at" under Cockpit and
HUD: 20 HZ, 30 HZ, 60 HZ, EVERY FRAME. At once.

**Where.** `cockpit_instruments::Refresh` holds the slot of the last
refresh; `CockpitInstruments::update` asks it once a frame and skips a
screen's page, models and feed where it is not due.

## Measured

**On the R2** (the GTX 960's PC, an i7-6700T) over SSH: the census's
`city` case, the cockpit self-test at 1920x1080, which steps 3.03 ticks a
frame as a 60 frames a second flight does; two repeats, the second in
reverse order
(`<lane-scratch>\frame960\results\20261110-234708-refresh1\`). The
CPU's two phases that draw the displays, from the frame's split, and the
GPU's `dash` row, ms a frame:

| Refresh | Instruments update | To the device | Both | GPU `dash` |
| --- | ---: | ---: | ---: | ---: |
| Every frame | 0.660 | 0.458 | 1.118 | 0.19 |
| 60 Hz | 0.655 | 0.448 | 1.103 | 0.19 |
| 30 Hz | 0.367 | 0.244 | 0.611 | 0.10 |
| 20 Hz | 0.257 | 0.170 | 0.427 | 0.07 |

At three ticks a frame every frame opens a new 60 Hz slot, so 60 Hz draws
what every frame draws, as it should. 30 Hz halves the displays' redraws
and saves 0.51 ms of CPU and 0.09 of GPU a frame there; 20 Hz saves 0.69
and 0.12. One redraw of the displays costs that CPU about a millisecond,
and about 0.1 ms a frame is spent whether they are drawn or not.

**What 60 Hz saves** shows only in a flight faster than 60 frames a second,
which a self-test is not. At 144 the displays are drawn in 60 of 144
frames, 42 percent, so the cap saves 58 percent of what a redraw costs
that machine. The proposal's figure for the 3090 at 144 was about 0.5 ms
of CPU a frame, from October's 0.84 ms of displays; it is derived, not
flown, and the flight build is where it gets checked.

**The frames.** With the lever unset `bet1scn1`'s 16 self-test stills are
identical in RGB to the flight build `4d1788ae`'s. Under
`MERCS_DISPLAY_REFRESH=20` the displays are whole and hold their last
picture: the stills composed after the first at the same tick show the
first's displays.

**Tests.** `the_displays_are_due_once_a_slot_of_the_simulations_clock`
(every frame with no cap; the first frame of each slot with one; a paused
clock not again; a clock gone back at once; 59 to 61 refreshes in 144
frames at 60 Hz, every frame at 50 frames a second, about every other at
30 Hz) and
`the_display_refresh_is_sixty_for_a_game_and_every_frame_for_a_self_test`.
Client 1,488 passed, none failed, 267 ignored. Clippy and fmt clean.

## Consequences

- A flight at 60 frames a second draws its displays every frame as before
  (three ticks pass each frame). At 144 it draws them on every second or
  third frame.
- At 30 and 20 Hz a turning model and the radar's sweep step visibly. Those
  are the Medium and Low levels' values, for a machine that needs the time.
- The ORDNANCE picture's view is still drawn and captured every frame; only
  its copy into the display waits. Capping the capture as well is a later
  saving.

## The owner's answers (2026-11-10)

1. **Classic.** "The remade cockpit won't appear in standard classic mode
   (only shows if the user toggles it on manually under classic mode) but
   if they do that then yes, we should have the displays' cap apply there
   too (perhaps grey out the option of remade cockpits are disabled
   however)." So the cap applies wherever the remade cockpit is drawn, as
   built, and the row is **greyed where the career's presentation draws
   the archive's Mechs** (`mech_models` not `Remade`), with a line under
   it saying why.
2. **Whether 60 Hz reads smooth at 144 frames a second**: "It should, but
   I can check that in the next test flight."
