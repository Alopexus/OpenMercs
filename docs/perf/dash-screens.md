# The dash's screens, drawn only when they change

Task B4 of the Enhanced world and VR plan,
measured with [the standard run](baseline.md) (B3). It answers the owner's
third question to wave 1: *cache a page until its readings change; redrawing
only the regions that changed may help a lot as well.*

Under Enhanced the CPU's `cockpit` phase was the frame: 4.3 to 4.4 ms at any
resolution in the quiet window, the dash's screens drawn on the instrument
canvas every frame. VR draws two views, so it matters most there.

## What the screens cost, measured first

`MERCS_COCKPIT_SCREEN_PROFILE=1` prints every 600 frames each screen's CPU
time (its canvas drawn and packed, or served from the cache), the share of
its frames whose instances were the last frame's to the byte, and the share
the cache served. That unchanged share is the most a cache keyed by the
readings can save.

The Enhanced standard run at 3840×2160, under load (ten other workers
building; times run about twice the quiet ones, so compare the columns with
each other). The logs and their README are on the share,
`imports/remake/world/b4/screens-profile-1/`.

| screen (its page) | before, ms a frame | unchanged | after, ms a frame | served from the cache |
| --- | ---: | ---: | ---: | ---: |
| dash centre (console) | 4.894 | 3.7% | 1.234 | 0% (drawn every frame) |
| dash right (damage) | 1.015 | 95.5% | 0.125 | 86.4% |
| dash left (target) | 0.370 | 81.8% | 0.093 | 74.0% |
| centre stack (lance) | 0.312 | 98.5% | 0.028 | 90.6% |
| keypad (scratchpad) | 0.209 | 81.8% | 0.048 | 74.0% |
| speed gauge | 0.135 | 86.4% | 0.032 | 78.5% |
| heat gauge | 0.069 | 98.5% | 0.012 | 90.6% |
| the 20 lamps' legends | 0.92 | 100% | 0.13 | 90.6% each |
| **all 27 screens** | **7.923** | | **1.701** | 96,893 served, 16,507 drawn |

"Before" is the canvas drawn and its instances packed; "after" is the same,
or the screen served from the cache, with its key built and compared.

A screen that never changes is served on 90.6% of the frames, not all of
them: for the first 9.3% the reactor is starting up, and then every screen
is drawn (below).

**The console page was mostly one function.** Timed inside, the ground's
contours under the radar took 4.57 ms of the 4.66 its drawing took:
sampling the ground 0.09, emitting the lines 0.53, and **tracing them
3.95**. The tracer,
`topography::contours`, allocated a crossing list for every cell at every
level, about 3,200 cells by 18 levels a frame. It now passes over a cell
whose corners all stand on one side of the level and keeps its crossings in
a fixed array: 0.31 ms. The segments are the same, in the same order, to the
bit (`topography::tests::the_faster_tracer_traces_the_same_segments` holds it
to the tracer it replaces).

## What is cached

**Each screen keeps its last drawing with what it was drawn from**, a
`PageKey` (`cockpit_instruments.rs`): which glyph atlas it was drawn into
and how many times that atlas had started over (another atlas, or a
restart, moves every glyph), and every reading the page draws, written as
the page reads it. A float goes in by its bits, a string with its length,
and a value with no simpler form by its `Debug` (which writes a float so
that it reads back to the same bits). A reading the page writes rounded goes in
rounded, by the same expression: the target's range in whole metres, the
heat as the gauge's number, band, colour and pips. So the page is drawn
again only when what it shows changes. A screen whose key holds hands the
device the bytes it drew last time; the device's upload still goes by those
bytes, as before.

Each page's key is written beside the page in `enhanced_hud.rs`
(`heat_gauge_key`, `target_page_key` and the rest), and `page_key` in
`cockpit_instruments.rs` follows `draw` arm for arm. The stand-ins' lines
(no Enhanced HUD) and the heat readout's ink come from helpers that the
drawing and the key share, so those two cannot drift apart.

**Drawn every frame, as before:**
- **the radar's console page.** Its ground, pulse and contacts move on 96%
  of the standard run's frames.
- **every screen while the reactor starts, and during a mode switch's
  wipe.** Their pages move every frame then.

**The regions that changed** (the owner's second half) were measured for
the one page drawn every frame. The contours are the console's bulk and
could be cached as a layer, but their inputs (where the Mech stands, its
heading, the torso's twist, the range) held still on 539 of the run's
4,200 frames, and only 167 of those fell between the radar's pulses. Caching
the traced geometry would save about 0.4 ms (under load) on 13% of frames,
and caching the whole layer about 0.8 ms on 4%: 0.03 to 0.05 ms a frame. Not
built. The other pages are unchanged on 82% to 100% of frames, so a
whole-page cache already takes what regions would.

**The radar's page on the device** (K8, 2026-10-24, ADR 0090's amendment):
it is still drawn every frame, but for less. In the owner's stage 10
flights the player stood still on 0.3% of frames or fewer, so its map is
not cached either; instead the two layers that never change (the page's
black, the field's ground) are kept in a still canvas and copied, and every
arc, outline, long line and the contours' map is drawn only over the tiles
it reaches (the same pixels), the map's two channels in one instance: 2.07 M
pixels shaded a frame to 0.43 M on sig2 (`MERCS_RADAR_CANVAS`,
`MERCS_RADAR_CENSUS`, `tools/world-review/radar_census_table.py`).

## How it is proved

Pixel-identical at every moment: a cached page must be the bytes a redraw
would make.

- **`cockpit_instruments::tests::every_reading_a_page_draws_is_in_its_key`.**
  Two sets of the Catapult's instruments, each with its own glyph atlas. One
  caches; the other draws every screen every frame. Both are handed the same
  readings while 94 changes are made in turn: the HUD's state field by
  field, the readings beside it, the cards, the pages and the mode. Each change is made alone on a populated base, on every
  arrangement of the dash's pages (Active and Quiet), and then at random,
  one on another, with the atlas filled to its restart between rounds.
  Every frame the screens handed to the device must be the same bytes. With
  the speed, the target's range or the log's clock taken out of its key, it
  failed and named the change.
- **`standard_run::tests::the_cached_screens_draw_what_a_redraw_draws_over_the_standard_run`**
  (ignored; needs `MERCS_PRJ`). Both recordings are replayed tick by tick,
  a frame composed as the self-test composes them, and the same two sets
  are handed each frame's own readings. Each shares its atlas with the
  Enhanced HUD drawn flat at 4K, which restarts the atlas 288 times over
  the run. All 4,200 frames of each recording matched; the cache served 79%
  of the screens under Enhanced and 99% under Classic. With the target's
  range taken out of its key it failed at tick 1701.
- **Renders** (`imports/remake/world/b4/renders-1`, `renders-2-12s`). The
  self-test's 13 frames from the base build and this one, compared in RGB:
  0 pixels differ, and 0 with the cache off. A control with the
  instruments off differs on 4 frames.
- **`MERCS_COCKPIT_SCREEN_CACHE=check`** draws every screen every frame and
  prints where the cache would have shown a stale page. It is the lever to
  run on a flight that does something the tests do not.

**Keeping it true.** A reading added to a page goes into its key, or the
page shows it late. The test above fails on the page that missed it,
provided its changes include that reading: add a change to `changes()` for a
new field of `HudState`, `Readings` or a card.

## The levers

- `MERCS_COCKPIT_SCREEN_CACHE=off` draws every screen every frame, as before
  B4; `=check` draws them and reports stale pages. On by default.
- `MERCS_COCKPIT_SCREEN_PROFILE=1` prints the per-screen table every 600
  frames.

## The standard run, before and after

`baseline.py run --presets enhanced` on the base (66e3720, the tip of
`enhanced-world` before B4, built in a kept worktree) and on B4 (be86a25),
one after the other on 2026-10-03, against the quiet window's
`sig2-after-head` (28848f7; [the baseline](baseline.md)). Every run matched
all 70 checkpoints and drew the Catapult from its package (10 of 10 logs
each). **Both were taken under load**, ten other workers building and
flying: the base's runs with others at 19% to 53% of the CPU and the GPU
shared (its GPU frame read 15.3 ms at 4K against 1.85 quiet), B4's with
others at 23% to 76%. The GPU rows and the device phase measure that load,
not this change, which draws nothing on the GPU differently. Folders:
`imports/remake/world/b4/perf-1/` (`base-66e3720`, `b4-be86a25`).

CPU, hold off, milliseconds a frame:

| configuration | figure | quiet baseline | base, under load | B4, under load |
| --- | --- | ---: | ---: | ---: |
| Enhanced 3840×2160 | cockpit phase | 4.33 | 6.04 | **2.08** |
| Enhanced 3840×2160 | HUD phase | 1.17 | 1.55 | 1.57 |
| Enhanced 3840×2160 | whole frame median / p95 | 8.1 / 10.5 | 13.7 / 29.2 | **7.7 / 10.9** |
| Enhanced 2016×2240 | cockpit phase | 4.38 | 6.13 | **2.78** |
| Enhanced 2016×2240 | HUD phase | 1.20 | 1.62 | 2.17 |
| Enhanced 2016×2240 | whole frame median / p95 | 8.4 / 11.4 | 13.3 / 23.1 | **7.1 / 10.6** |

Since the two runs saw different loads, the hold-off runs were taken again
interleaved, base and B4 alternately at each size, twice
(`imports/remake/world/b4/perf-2-interleaved/`, `summary.txt`; the same
levers as the script's hold-off run):

| configuration | cockpit phase, base | B4 | whole frame median, base | B4 |
| --- | ---: | ---: | ---: | ---: |
| Enhanced 3840×2160, first | 5.93 | 2.11 | 11.4 | 7.2 |
| Enhanced 3840×2160, second | 8.41 | 2.67 | 14.8 | 7.4 |
| Enhanced 2016×2240, first | 5.85 | 2.56 | 9.8 | 6.5 |
| Enhanced 2016×2240, second | 7.98 | 3.54 | 12.8 | 8.4 |

What it says:
- **The cockpit phase falls by 55% to 68%** against the same build taken
  beside it. Under load it is already about half the quiet baseline's 4.3
  to 4.4 ms. The quiet figure is the coordinator's to take.
- **The whole frame follows it**: a median of 7.1 to 8.4 ms under load,
  against 9.8 to 14.8 for the base beside it.
- **What is left of the dash** is the console page (1.2 ms under load,
  not measured quiet: the contours' lines and the radar's marks, drawn
  every frame) and the screens drawn while their readings move. The rest of the
  cockpit phase is the instruments' lamps, the dolls' poses and the
  interior's draw. Under Enhanced the HUD phase (the floating Enhanced HUD,
  about 1.2 ms quiet) is now nearly as large.
- **The glyph atlas starts over 5 times in a per-eye run and once at 4K**,
  in both builds alike. Each restart has every screen drawn again once.
