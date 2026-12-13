# ADR 0190: Two more quality rows, a blast's own shadows and the cockpit's own lights' reach

- Status: **Built**, 2026-11-11, item 2 of the next ten,
  step 5. Drawing only: no `RULE` version, nothing the simulation reads, no
  wire change. A run with no settings file and no level named draws what it
  drew before. Unflown.
- Related: [the quality proposal](../QUALITY_PRESETS_PROPOSAL.md), whose
  last two rows these are; [ADR 0189](0189-quality-levels.md) (the levels
  and how a row reaches its lever);
  [ADR 0148](0148-the-fights-shadow-map-casts-only-what-it-draws.md) (the
  blast's cube); [ADR 0149](0149-the-cockpit-interior-cheaper-with-its-look-kept.md)
  (the interior's lights by cell).

## Context

The proposal listed two rows as "to build", and the owner took its levels
"as proposed" (2026-11-10):

| Row | Low | Medium | High | Max |
| --- | --- | --- | --- | --- |
| Blast shadows | off | fewer taps | full | full |
| Cockpit's own lights' reach | shortest | shorter | as now | as now |

**The blast's shadows.** The strongest explosion or fire near the eye casts
shadows from its centre into a cube, six tiles of one layer of the sun's
shadow map, and every lit fragment near it reads that cube by four
comparisons half a texel apart. `MERCS_BLAST_SHADOWS=off` already turned
it off. Measured again before building, on the GTX 960's heavy fight at
1920x1080: off saves 0.75 ms of GPU (0.57 of it the ground's reads, 0.12
the cube's own drawing) and 0.37 ms of CPU.

**The cockpit's own lights.** The remade cockpit's lit faces and lamps
light the interior around them (`hardware::interior::Practical`, up to 48
of them). Each reaches out to where it adds one level of the dark paint,
and a fragment pays for every light whose reach it lies in.

## Decision

**A blast's own shadows**: `graphics_settings::BlastShadows`, `Off`,
`Simple` or `Full`. Low is off, Medium simple, High and Max full.

- `Simple` reads the cube by one comparison at the point, through the
  sampler's own two by two filter, where `Full` reads four. The frame says
  which in the fourth lane of the shadow terms' fill colour, which nothing
  read, so the terms keep their size and every shader its layout.
- `MERCS_BLAST_SHADOWS=off|simple|on` over the row. The lever's old words
  (`off`, `0`, `no`, `false`) still turn it off.
- Read once a mission, where the mission is built, so the row takes effect
  from the next flight. It was read once a process before.
- There is no cube without the sun's shadow map, so Classic's look and
  Shadows OFF have none whatever the row says.

**The cockpit's own lights' reach**: `graphics_settings::CockpitLights`,
`Shortest`, `Shorter` or `Full`. Low is shortest, Medium shorter, High and
Max full.

- `Shorter` keeps seven tenths of each light's reach and `Shortest` half.
  `MERCS_COCKPIT_LIGHT_REACH=shortest|shorter|full` over the row, or the
  share as a number from 0.25 to 1 for a look at another value.
- A light cut at its whole reach stops where it adds a level of the paint.
  A shortened one would stop above that and leave an edge, so the shader
  fades it to nothing over the last four tenths of its squared reach. The
  frame marks a shortened light by a negative reach. At the whole reach
  nothing is marked and every pixel is as it was.
- Read at the interior's upload, so from the next flight. The interior is
  built into the examples too, which have no settings, so it reads its word
  through the look-up `main` installs for the shadow map
  (`shadow_map::word`).
- **Classic too** (the owner, 2026-11-11: "Classic too, as the displays'
  cap"): the row applies wherever the remade cockpit is drawn, and is
  greyed with the displays' refresh where the career draws the archive's
  Mechs.

**The page.** "A blast's own shadows (Enhanced)" under Detail, OFF, SIMPLE
or FULL. "The cockpit's own lights reach" under Cockpit and HUD, SHORTEST,
SHORTER or FULL. A level now sets seven rows.

## Measured on the GTX 960

The R2 over SSH, 1920x1080, Enhanced, the census's cases `city` (the
cockpit self-test, which fires and takes an explosion) and `fight` (the
staged heavy fight), two repeats with the second in reverse order, within
0.04 ms (`<lane-scratch>\frame960\results\20261111-010215-step5a\`).
Each row alone against the census as it has always run. GPU busy, ms:

| Row | City, cockpit | Saves | Heavy fight | Saves |
| --- | ---: | ---: | ---: | ---: |
| Everything on | 11.85 | | 30.59 | |
| A blast's shadows simple | 11.83 | 0.02 | 30.50 | 0.09 |
| A blast's shadows off | 11.58 | 0.27 | 29.79 | 0.80 |
| The cockpit's lights at seven tenths | 11.69 | 0.16 | 30.24 | 0.35 |
| The cockpit's lights at half | 11.52 | 0.33 | 29.97 | 0.62 |

**The simple cube saves next to nothing**: 0.09 ms in the heavy fight, all
of it on the ground (7.15 to 7.06). The proposal guessed that the four
comparisons were what the receivers paid for. They are not. Turning the
cube off takes 0.62 ms off the ground and 0.12 off the shadow map's own
row, so the cost is in finding the cube's face and its tile for every lit
fragment, and in drawing the cube, and one read or four makes little
difference after that. Off also saves about 0.4 ms of CPU in the fight
(10.71 to 10.23), the cube's casters.

**The cockpit's lights** save on the interior's two rows and nowhere else:
in the fight the opaque pass goes from 3.21 ms to 3.02 and 2.87, the glass
from 2.60 to 2.44 and 2.31. The CPU does not move.

So Low gets 1.4 ms of GPU from these two rows in a heavy fight, and Medium
0.44, of which 0.35 is the cockpit's lights.

**Open with the owner**: whether Medium's "fewer taps" stands now that it
is measured. As built it looks the same as the whole and saves a tenth of
a millisecond. The choices are in the plan.

**The levels as they stand after these rows and the textures' size**
(the same cases, each level named row by row with FSR and SMAA as a player
has them, the build `83281057`;
`<lane-scratch>\frame960\results\20261111-025915-levels2\`), ms a
frame:

| Case | | Before item 2 | Low | Medium | High | Max |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| City, cockpit | GPU busy | 11.86 | 5.27 | 9.72 | 12.83 | 12.82 |
| | CPU | 8.27 | 6.53 | 7.90 | 8.55 | 8.55 |
| Heavy fight | GPU busy | 30.60 | 13.25 | 22.18 | 31.69 | 31.69 |
| | CPU | 10.52 | 7.39 | 9.11 | 10.88 | 10.69 |

Against [ADR 0189](0189-quality-levels.md)'s table of five rows a level,
the two new rows took the heavy fight from 13.61 ms to 13.25 at Low and
from 22.51 to 22.18 at Medium. Less than the rows save alone, because Low
already has no sun's shadow map for a blast's cube to live in, and both
levels draw the cockpit at a smaller scale.

## What it looks like

**The blast's shadows**, the staged heavy fight (`--probe debris-review`
with the cost run's stills), 1920x1080, six frames through the fight
(`<lane-scratch>\quality\s2\stills\fight-fulla`, `fight-simplea`,
`fight-offa`; the sheet `<lane-scratch>\quality\compare\blast-fight-070.png`):

- Simple against full: 5 to 9 pixels of 2,073,600 differ in a frame, by at
  most 2 levels. The blast's shadows are soft and brief, and the one
  comparison still goes through the sampler's filter.
- Off against full, the control: 7 to 12 percent of a frame's pixels
  differ, by up to 60 levels. The dark shapes the blast throws behind the
  wrecks and the debris are gone.

The debris review's single burst could not judge this: its frames show no
cube shadow on the ground at all, only the dash lit differently.

**The cockpit's lights**, the cockpit stills of a self-test
(`<lane-scratch>\quality\s2\stills\`; the night sheet
`<lane-scratch>\quality\compare\reach-night.png`, whole reach, seven
tenths and half from the top):

| Scene | Reach | Pixels that differ from the whole | Largest difference |
| --- | --- | ---: | ---: |
| `bet1scn1`, day | seven tenths | 3.9 to 4.5% | 4 levels |
| | half | 6.5 to 11.4% | 6 levels |
| `bet2scn1`, night | seven tenths | 5.0 to 5.1% | 5 levels |
| | half | 9.1 to 12.5% | 9 levels |

The differences are smooth and I could find no edge in the stills at
either share. At night, where these lights are most of the cockpit's
light, half the reach is hard to tell from the whole side by side.

## Checked

- **A run with no file and no level is unmoved**: `bet1scn1`'s 16
  self-test stills identical in RGB to the flight build `4d1788ae`'s.
- **Tests**: `a_blasts_shadows_are_whole_unless_the_word_says`,
  `the_interiors_lights_keep_their_reach_unless_the_word_says`, the two
  rows in `a_level_sets_its_rows_and_a_fresh_install_is_high` and
  `the_rows_give_their_levers_words`, the file's round trip, and the
  simple cube's lane in `the_terms_are_laid_out_as_the_shader_reads_them`
  (`mercs-render`). Client 1,493 passed, none failed, 267 ignored. Clippy
  over the workspace and fmt clean.

## Consequences

- `mercs_render::shadow::BlastShadow` gains `simple`, and `ShadowTerms`
  `blast_simple`.
- Low's cockpit is a little darker between its lamps than High's. Nobody
  has flown it.

## After the owner's flight (2026-11-11)

The owner flew the rows with checklist 16 and answered the open question.

**A blast's shadows are OFF or ON.** Asked whether Medium's "fewer taps"
stands, he took the recommendation ("Agree with your recommendation"): a
choice that changes nothing is clutter. So `BlastShadows` is `Off` or `On`,
Low off and Medium, High and Max on, and the simple cube is gone with its
branch in `shadow_receive.wgsl`, `BlastShadow::simple` and
`ShadowTerms::blast_simple`. The fill colour's fourth lane is unread again
and stays zero. A settings file written while the row had three choices
reads `simple` and `full` as on, and `MERCS_BLAST_SHADOWS=simple` is on
like any word but `off`. Medium's heavy fight on the GTX 960 gives back
the 0.09 ms the simple cube saved.

**Does the half reach save any time?** His question beside the cockpit's
lights, where neither of us could tell the three reaches apart. Yes, a
little, from the table above: on the 960 the lights at half their reach
save 0.62 ms of the heavy fight's 30.59 and 0.33 ms of the city's 11.85,
all of it in the interior's two passes, and seven tenths saves 0.35 and
0.16. Nothing on the CPU. The levels stay as they are: Low takes the half,
Medium the seven tenths, and High and Max the whole reach, which is the
picture he approved the cockpit at.

**His note on the blast's sheet**: "The screenshot won't show them as
there's nothing in the shot to throw a useful shadow. A useful scene for
checking this would be an explosion near some trees in the city setting at
night." The sheet of the staged fight on open ground stands as the cost's
evidence only.

**Classic at Low** (the checklist's second question): Classic keeps the
original's shadows at every level ("Keep them").

## The night city: off at Medium (2026-11-13)

His note above asked for a blast near trees in a city at night. Round
nineteen staged it in bet2scn1's tree plaza
(`MERCS_DEBRIS_REVIEW_STAND=543,-78,90`, `MERCS_DEBRIS_REVIEW_RANGE=60`)
from checklist 17's build on the GTX 960: with the row on, the trees', lamp
posts' and street trees' shadows fall across the paving; off, the blast's
light passes through them (`<lane-scratch>\blast-night\`). There the
row costs **2.84 ms of the 960's GPU (26.28 against 23.44 ms) and about
2.7 ms of CPU**, where the staged fight on open ground cost 0.80 ms,
because the blast's cube draws the trees and the dressing too.

Asked whether Medium keeps them (checklist 18, question 1, recommending
off at Medium and on at High and Max), he answered "Agreed." So Medium sets
the row OFF (`Quality::rows`), and only High and Max draw a blast's own
shadows. The row stays for a player to set by hand at any level. A file
saved at Medium before keeps its rows, the blast's shadows on among them,
and since a level is read from the rows (`Graphics::quality`) the page then
lights no level until Medium is chosen again. Classic keeps the original's
shadows as before.
