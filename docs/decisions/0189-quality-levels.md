# ADR 0189: Quality levels, four choices over the rows a slower machine trades

- Status: **Built**, 2026-11-11, item 2 of the next ten,
  step 4. Drawing only: no `RULE` version, nothing the simulation reads, no
  wire change. A run with no settings file and no level named draws what it
  drew before. Unflown.
- Related: [the quality proposal](../QUALITY_PRESETS_PROPOSAL.md), whose
  levels the owner took "as proposed" (2026-11-10);
  [ADR 0186](0186-a-render-scale.md) (the render scale and FSR),
  [ADR 0187](0187-the-scene-anti-aliased.md) (SMAA),
  [ADR 0188](0188-the-cockpit-displays-refresh.md) (the displays' refresh).

## Context

The proposal asked for one Quality setting an install, four levels, each
setting a handful of rows; touching a row shows the level as Custom. Three
things had to be settled before it could be built.

**The rows were levers, and the launcher set them.** The remade textures,
the ground's variety, the slope materials and the window glass were read
straight from `MERCS_TEXTURES`, `MERCS_TERRAIN_VARIETY`,
`MERCS_SLOPE_MATERIALS` and `MERCS_WINDOWS`, and the review launcher
(`tools/world-review/Launch-WorldReview.ps1`, which the flight scripts
call) sets all four on every flight. A lever wins over a setting, so under
the launcher a level could have moved none of them.

**The bare exe draws the original textures.** Without `MERCS_TEXTURES=remade`
the game draws the archive's own. A fresh install's default of High, as
proposed, would have turned the remade textures on by itself, which is the
question the owner had kept for a talk of its own (stage 13, Q6).

**A run with no settings must not move.** The self-tests and the archive
suites compare frames, and read no settings file.

The owner accepted the shape below and chose the textures' default
(2026-11-11): "Your proposal is accepted. Option 1 (your recommendation)
is also accepted."

## Decision

**The levels.** `graphics_settings::Quality`: Low, Medium, High, Max. A
fresh install is High.

| Row | Low | Medium | High | Max |
| --- | --- | --- | --- | --- |
| The dash displays' refresh | 20 Hz | 30 Hz | 60 Hz | every frame |
| World textures | original | remade | remade | remade |
| Ground variety and slope materials | off | on | on | on |
| Shadows (Enhanced) | off | near | full | full |
| Window glass | off | on | on | on |
| Render scale suggested | 67% | 80% | 100% | 100% |

Choosing a level sets its five rows and the render scale it suggests. The
render scale stands outside the levels, so moving it afterwards leaves the
level as it is. A row moved to a value no level has makes the level
Custom: none of the four is lit, and the page says so.

Not in a level: the upscaling filter (FSR), the anti-aliasing (SMAA) and
the particles' resolution (Dynamic), which are each machine's own choice
and the same at every level. Not yet rows: the blast's shadow and the
cockpit lights' reach, the proposal's two rows still to build. (Built the
same day, [ADR 0190](0190-two-more-quality-rows.md): a level sets seven
rows from then on.)

**The rows are settings, with their levers over them.** `Graphics` gains
`world_textures`, `ground_detail`, `shadows` and `window_glass` beside the
displays' refresh. Each is read through one helper,
`graphics_settings::word(name)`: the environment's word where the lever is
set, else the word the settings in force give it
(`Graphics::lever_word`), else none. So a level is a set of lever words
beneath the environment's, and each place that read one of those levers
changed by one call.

**The textures' default is `Auto`**: the remade maps where the shipped
ones are beside the executable (`texture-cache-bc7`, a package's, or
`MERCS_TEXTURE_COMPRESSION_SHIPPED`), the originals otherwise, so a fresh
install never bakes textures nobody asked for. A player who picks REMADE
on the row gets them baked where there are none. The row shows what is
drawn.

**Near shadows** are the map with two cascades out to 400 m, where the
whole map is three out to 800. The map's layers are made with the device,
so switching between near and full takes effect when the game next starts;
off and on take effect from the next flight.

**Classic keeps the original's shadows.** `MERCS_SHADOWS=off` also turns
off the original's draped shadows, which are Classic's look and cost it
nothing worth saving. The shadows row gives no word where the flight's
look is Classic's.

**The settings in force** (`graphics_settings::played`):

- a game played: the file's (`graphics.json`);
- with `MERCS_QUALITY=low|medium|high|max` set: that level laid over the
  file's, or over a fresh install's for a run that reads no file. This is
  how a self-test, the census or a launcher flies a level;
- neither: none, and every row reads its lever or its old default.

The render scale, the upscaling, the anti-aliasing and the displays'
refresh take the settings in force the same way.

**The launcher** takes `-Quality <level>`. Named, it leaves
`MERCS_TEXTURES`, `MERCS_TERRAIN_VARIETY`, `MERCS_SLOPE_MATERIALS` and
`MERCS_WINDOWS` unset (it never sets `MERCS_SHADOWS`), hands the client
`MERCS_QUALITY`, and does not ask its own question about remade textures
being ready. `-Levers` still wins. Without it the launcher sets those
levers as it always has, and a flight is what it was.

**The page.** A Quality section at the top of Graphics: LOW, MEDIUM, HIGH,
MAX, with a line saying what a level sets. The four new rows are under
Detail; the displays' refresh stays under Cockpit and HUD.

## Measured on the GTX 960

The R2 over SSH, 1920x1080, Enhanced, the census's cases `city` (the
cockpit self-test) and `fight` (the staged heavy fight), two repeats with
the second in reverse order, within 0.08 ms
(`<lane-scratch>\frame960\results\20261111-003230-levels1\`). The
census sets the levels' levers itself, so each level was flown as its rows
named lever by lever, with FSR and SMAA as a player has them by default
(`<lane-scratch>\quality\r2-levels1.sh`). `Before` is the census as
it ran before item 2: every row on, the whole window, no anti-aliasing.
GPU busy and the CPU's frame, ms:

| Case | | Before | Low | Medium | High | Max |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| City, cockpit | GPU | 11.88 | 5.43 | 9.87 | 12.86 | 12.85 |
| | CPU | 8.46 | 6.38 | 7.81 | 8.44 | 8.51 |
| Heavy fight | GPU | 30.64 | 13.61 | 22.51 | 31.73 | 31.71 |
| | CPU | 10.64 | 7.37 | 9.09 | 10.70 | 10.63 |

**What it says.** In the heavy fight the 960's GPU frame is 31.7 ms at
High (31.5 frames a second), 22.5 at Medium (44) and 13.6 at Low (73).
High is a millisecond over the frame before item 2, which is SMAA's cost,
and still inside the owner's floor of 30 frames a second in a heavy fight,
with little to spare. In the city's quiet frame Medium is 9.9 ms of GPU
against 7.8 of CPU, and Low is bound by the CPU (6.4 ms against 5.4).
High and Max time the same there: their one difference, the displays every
frame against 60 Hz, does not show in a self-test of three ticks a frame.

Low's rows by pass, the city: the relief ground 4.61 to 0.55 ms (the
original textures, no variety or slope materials, and two thirds of each
side), the cockpit 3.41 to 1.64, the shadows' map 0.66 to nothing.

## Checked

- **A run with no file and no level is unmoved**: `bet1scn1`'s 16
  self-test stills identical in RGB to the flight build `4d1788ae`'s.
- **Each level through the launcher's `-Quality`** (`bet1scn1`, a
  self-test each, `<lane-scratch>\quality\selftest\bet1scn1-enhanced-<level>\`):
  Low logs the scene at 1286x724 scaled up by FSR, the terrain variety off
  and "shadows: none"; Medium the scene at 1536x864 and the map at 2
  cascades to 400 m; High and Max the whole window and 3 cascades to 800 m.
  Those runs had no shipped maps beside the exe, so all four drew the
  original textures, as `Auto` should there; the R2's runs above had them.
- **Tests**: `a_level_sets_its_rows_and_a_fresh_install_is_high`,
  `the_rows_give_their_levers_words`,
  `a_run_plays_under_its_file_its_levers_level_or_nothing`. Client 1,491
  passed, none failed, 267 ignored. Clippy over the workspace and fmt
  clean.

## Consequences

- Under the launcher without `-Quality`, the four rows it sets show their
  lever on the page and cannot be moved there, as any row under a lever.
  The flight scripts need `-Quality` passed through to fly a level.
- The shadow levers reach the shadow map through a look-up the client
  installs at its start (`shadow_map::install_words`), because that module
  is also built into the examples, which have no settings.
- The bare exe with a package beside it now draws the remade textures by
  default. Without one it draws what it drew.

## After the owner's flight (2026-11-11)

The owner flew the levels with checklist 16, on this PC and in windows at
the GTX 960's desk. Three things changed.

**Low keeps the remade textures**, at 512 (his suggestion at the 960's
desk; [ADR 0191](0191-the-remade-textures-size.md), *A third size*). Every
level's World textures row is now the remade ones where their shipped maps
are found. Low's heavy fight on the 960 goes from 13.26 ms of GPU to 14.59
and the city's cockpit from 5.22 to 6.01.

**Low keeps the window glass.** The row only ever mattered with the remade
facades, which Low did not draw. With them drawn, a facade without its
glass is another texture, which the shipped maps do not hold: bet1 at Low
made sixteen facades at its first load. The glass costs the 960 0.15 ms at
the whole window. So every level has it on and the row stays for a player
to set by hand.

**A blast's shadows are OFF or ON**, on at High and Max
([ADR 0190](0190-two-more-quality-rows.md), *After the owner's flight*;
on at Medium too until his checklist 18, 2026-11-13, *The night city*
there).

So a level's rows are now:

| Row | Low | Medium | High | Max |
| --- | --- | --- | --- | --- |
| World textures | remade | remade | remade | remade |
| Ground variety | off | on | on | on |
| Shadows | off | near | full | full |
| Blast shadows | off | off | on | on |
| Window glass | on | on | on | on |
| Dash displays | 20 Hz | 30 Hz | 60 Hz | every frame |
| Cockpit lights | shortest | shorter | full | full |
| *suggests* render scale | 67% | 80% | 100% | 100% |
| *suggests* texture size | 512 | 2048 | 2048 | 2048 |
| *suggests* foliage distance (2026-11-23) | 30% | 75% | 150% | 200% |

**The foliage's distance** ([ADR 0209](0209-the-ground-grows-its-cover.md),
section 2) was a share of the reach each level held inside the foliage
(0.3, 0.75, 1 and 1.25). It is now a row a level suggests, as the render
scale is: Low and Medium keep the reach they had, and High and Max stand
the plants farther so that one enters too small to be seen growing, on
the owner's word after its cost on the GTX 960 was measured (2.4 ms a
frame at 150 percent, 4.85 at 200, on out1scn1).

**What his windows at the 960's desk measured** (his recorded bet1 flight
from the cockpit in a real window, the flight build `b63b3772`, one run of
about 70 s each;
`<lane-scratch>\menus\desklevels\20261111-223453-desklevels\`):

| Window | Frames a second | GPU busy, ms | Frame interval, median and 95th, ms |
| --- | ---: | ---: | ---: |
| the picture before item 2 (no anti-aliasing, the whole window) | 61 | 14.93 | 14.1, 29.7 |
| Low, as flown | 124 | 6.58 | 7.4, 12.5 |
| Medium | 72 | 12.41 | 12.6, 23.4 |
| High | 55 | 16.62 | 16.0, 31.4 |

He found the HUD as sharp at Low as at High, the dash's small text
acceptable at 67 and 80 percent, and no edge crawl he could be sure of.

**Classic keeps the original's shadows at every level** (his answer:
"Keep them").
