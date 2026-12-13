# The remade world assets drawn in flight (W4)

Stream W's fourth task (design plan, *W4*): the
remade world packages of W3 ([detail.md](detail.md)) and W3s
([sheets.md](sheets.md)) drawn through the GPU world renderer (stream F) at
every placement of their `POLY`, intact and destroyed, the original drawn
wherever no package is found, so the stream lands asset by asset. The
decision is [ADR 0049](../decisions/0049-world-assets-remade.md); this is
what W4 built and measured, on 2026-10-03, against the reference archive.
**Nothing here is flown.** Collision never changes in W4; W5 makes a
remade sheet the collision under the ground relief rule, and the sheets'
drawing follow it ([collision.md](collision.md)).

```text
MERCS_WORLD_RENDERER=gpu MERCS_WORLD_ASSETS=remade \
MERCS_WORLD_ASSETS_DIR="<W3's packages>;<W3s's packages>" mercs-client sig2scn1
```

## The levers

| Lever | Does |
| --- | --- |
| `MERCS_WORLD_ASSETS=remade` | draws the packages found; `original` (or unset) the archive's world, and then nothing of W4 runs. **Off by default.** |
| `MERCS_WORLD_ASSETS_DIR=<folder>[;<folder>...]` | where the packages are: folders holding `<poly>-<key>/model.glb` and `remake.json`, or a package folder itself. Unset, the repository's `imports/remake/world/packages`, where the share's would be copied. Never committed. |
| `MERCS_WORLD_ASSETS_SHEETS=always\|relief\|never` | when a remade terrain sheet is drawn. **Since W5 the default is `relief`** (the owner's answer 7 to wave 2): a sheet is drawn exactly where the flight collides with it, which is under the ground relief rule ([collision.md](collision.md)); `always` draws every one found whatever collides (W4's default, kept as a review lever); `never` draws structures alone. |
| `MERCS_WORLD_ASSETS_MARK=1` | a review lever: every remade face flat in one colour per package, so a frame shows what is drawn remade. |

**Only the GPU world draws them.** The CPU stage, the software renderer, the
radar's plan and the image enhancement view draw the archive's faces
whatever the lever says. With the lever on and the CPU stage chosen, the log
says `world assets: only the GPU world draws remade assets; the CPU stage
draws the archive's`. A device that cannot hold them (its buffer limits)
draws the archive's world, still resident, and says so.

The lever works under any presentation, as `MERCS_MECHS` does: it is a
flight's lever over the career. ADR 0049 has the *World assets* option as an
Enhanced one with Classic always drawing the original; that option (a
presentation field, which would move the ruleset's version) is not built,
and is the owner's question.

## Paired by name and geometry key

`crates/mercs-client/src/world_assets.rs`. Each package's `model.glb` is read
as W3 and W3s wrote it: a root node with `extras.format`
`openmercs-world-remake`, its `poly` and `geometry_key`, scaled to metres
over archive-unit mesh data in the export's basis; under it one node per
remade block (`extras.block_index`), each a mesh of triangle primitives on
materials named by pixel key or `flat.<word>`, with the surface words they
stand for in the material's extras. `remake.json`'s `role` says whether it
is a terrain sheet. A moved or parented block node is refused, and so is a
malformed accessor; an area-less triangle is dropped.

The archive's `POLY` of the package's name is decoded as the world decodes
it (`mercs_assets::mesh::build` in the scene basis) and keyed again with
**`mercs_assets::geometry_key`**, which W4 moved there from `mercs-remake`
(the client cannot depend on `mercs-remake`) with its pinned test: the
value pinned on the synthetic resource is unchanged, and `world-export`
re-exports it. Only a match is drawn; a package made against another
archive's geometry draws the original.

## In place of the original's faces, by the original's transforms

The world bakes every placement's faces into world space, the drawn blocks'
(every part and the nearest alternative; the world never selects a far
alternative, so neither does W4) in block order. For every placement of a
matched `POLY` that the world drew (`MissionWorld::placement_faces`), the
closure is resolved again (`mercs_assets::scene`), and each drawn block's run
of faces is found and **proved**: the block's own faces, placed by the
placement's world matrix and build scale exactly as `scene::assemble`
places them, must equal the world's corners to the bit, a face dropped
exactly where the world drops one, or the placement keeps the original
(`block_runs`, tested with a one-ulp nudge, another scale and a longer run
each refused). The remade block is placed by the same arithmetic.

The GPU world (`crate::resident_world`) then holds each remade block as a
chunk of its own after the floor, measured from the centre of the original
run it replaces, and claims the original run, which it no longer uploads
and the stage never draws. **Wherever the frame would have drawn the
original's run, it draws the remade run instead**, whole and once, through
the same carry: the reach's cull, the far scenery's pass, a path task's
carry, a destroyed object hidden and its form revealed and carried where the
object died, the wreck's parts hidden as they are thrown. A thrown piece
(`Client::world_seen`'s wreck pieces) is drawn from its remade run too,
turned about its pivot and carried as the stage turns the original's
(`resident_world::piece_carry`).

**What it wears.** A material named by a pixel key binds the mission's
image with that key (`resident_world::image_keys`, T1's key), so stream T's
material slot for that image (F4) reaches the remade faces with no more
work. Where the mission has no image of that key (a block shared with a
scene whose registry binds another image), the image the original's faces
of the material's surface words bind in this mission is bound, and the log
counts it; on sig2scn1 every key is found. A `flat.<word>` material takes the
colour the original's flat faces of that word have here. The texel pair is
the package's own UV, which W2's export wrote through the game's
normalisation, so a remade face where an original face lay shows the same
texels. **The light is the original's**: one flat term a triangle, from its
own normal, so the carving reads as facets; the package's smoothed normals
are not used (*Open edges*, below).

**Translucent images** on a remade face are drawn keyed in place, not merged
into the frame's far-to-near tail; no package of this batch binds one.

## The first batch, sig2scn1

Run with W3's `detail-2026-10-03d` and W3s's `detail-2026-10-03a` packages:
**19 of 19 packages matched, 41 placements, 93 drawn blocks; 2,467 of the
original's faces replaced by 1,594,671 remade triangles.** No placement was
refused; no material fell back to its words.

| Package | Placements | Drawn blocks | Remade faces |
| --- | ---: | ---: | ---: |
| S_1BSTNK (tank) | 3 | 3 | 12,177 |
| S_BMHGRC (hangar) | 2 | 2 | 38,198 |
| S_1BSTWA (platform) | 4 | 4 | 11,892 |
| S_1BSWLB (wall) | 3 | 3 | 28,923 |
| S_BBASEZ (bunker) | 4 | 4 | 6,340 |
| SCDBSTNK, SCBMHGRC, SCBBSTWA, SCDBSWLB, SCDBASEZ (their wrecks) | 3, 2, 4, 3, 4 | 15, 6, 12, 15, 20 | 116,341 together |
| The nine terrain sheets, TL1SIGCA to TL1WHAMO | 1 each | 1 each | 1,380,800 together |

The sheets are 87% of the faces. On the device each remade triangle is three
of the world's 100-byte corners, so the vertex buffer is about 456 MB with
the sheets and about 61 MB with the structures alone, against about 2 MB for
sig2scn1's whole original world. **wgpu's default limits (256 MB a buffer,
128 MB a storage binding) refuse that**: a buffer past them panicked at its
mapping. W4 asks the adapter for its own two buffer ceilings
(`hardware::request_device`; the RTX 3090 grants them), and `upload_world`
refuses a world past the device's limits with a reason instead of panicking.
The VR session's own device (`mercs-xr`) still asks for wgpu's defaults, so
under VR the sheets would not be held and the world would draw the archive's
(the log says so); not tried here, the owner runs the headset.

## Checks

- **Lever off, every frame the base's.** `--selftest sig2scn1 --mech
  catapult` (1920×1080, the remade Catapult) against the frozen base
  `base-331aa26.exe`, under the CPU and the GPU world and under both
  presets: 0 pixels differ in RGB in all 52 frames. The control
  (`MERCS_TEXTURE_FILTER=nearest`) differs in 4,260,019 pixels. Runs
  `imports/remake/world/w4/frames-2/` (`base-*`, `off-*`, `ctl-*`; the
  same in `frames-1`, from the build before the last two commits).
- **Lever on, the CPU stage**: 0 pixels differ from lever off, and the log
  says the stage draws the archive's (`on-cpu-enh`).
- **Lever on, the GPU world**: the chase and cockpit frames differ where the
  canyon walls and the structures are (`on-gpu-enh`, `on-gpu-cla`, about
  1.2 million pixels over the 13 frames); with `MERCS_WORLD_ASSETS_MARK=1`
  each remade package shows in its own colour (`mark-gpu-enh`).
- **The sheets' lever**: `MERCS_WORLD_ASSETS_SHEETS=relief` with the relief
  rule off draws the structures alone (84 runs, 213,871 faces; the log names
  each sheet left the original's), and with `MERCS_RELIEF=1` every package
  (`relief-off-gpu-enh`, `relief-on-gpu-enh`).
- **The probes**, `--probe all sig2scn1 --mech catapult`, pass under the
  CPU world, the GPU world, and the GPU world with every package; the world
  probe draws the flight's own upload apart and checks the remade assets
  show (6.0% of the frame by more than 8 levels; `probes-1`).
- **The review**, `world_assets::review::the_remade_world_assets_review`
  (ignored; runs only with `MERCS_WORLD_ASSETS_REVIEW_OUT` naming a new
  folder): sig2scn1 from the same cameras with the archive's world and with
  the remade one, each structure standing and then destroyed by a shot (the
  projectile pool, as `combat_tests` destroys a structure), each sheet from
  the player's start and from halfway to its nearest face. **The anchor**
  (the archive's world drawn twice) matches to the pixel; all five
  structures are destroyed by their shot; the remade differs from the
  archive's in every panel. `imports/remake/world/w4/review-2/` (with the
  thrown pieces drawn remade; `review-1` before them):
  `sheet-<poly>.png` (columns: archive standing, remade standing, archive
  destroyed, remade destroyed; one row a camera), the panels, and
  `cameras.txt` with each camera as a `MERCS_INSPECT` value, so any of them
  can be flown to.

## The sheets' two questions (ADR 0049, open questions 1 and 2)

Measured, not decided; the lever offers each answer.

1. **A carved sheet drawn with the relief rule off** sits up to 21.7 m
   behind the surface shots still stop on and Mechs stand against.
   `MERCS_WORLD_ASSETS_SHEETS=relief` draws a remade sheet only when the
   flight's ground relief rule is on (when W5 will also make it the
   collision), `never` draws the structures alone, `always` (today's
   default) draws them whatever the rule.
2. **Their 1.38 million triangles.** See *The cost*, below: the standard
   run with every package against the archive's world and against the
   structures alone.

## The cost

Measured on 2026-10-03 on the RTX 3090 **while other workers' builds and
GPU clients were running** (others' CPU 18-41% through every run). Read
the figures as the size of the effect, not as quiet-machine numbers.

**Loading.** Building and uploading the world with every package takes
1.2-1.4 s once at load (0.12 s with the structures alone), the client's
own line says (`the world built and uploaded in`). Reading the packages
from the share, pairing them and proving the placements is not timed
apart; the whole self-test takes 1-2 s longer with every package than
without. On the device the corners are about 456 MB (61 MB without the
sheets), and the CPU holds about as much again for the moment the upload
is built.

**Per frame, the standard run** (`tools/perf/baseline.py run
--world-renderer gpu --world-assets original|remade [--world-assets-sheets
never]`, Enhanced and Classic at 3840×2160, the three configurations
interleaved twice; `imports/remake/world/w4/perf-1/`). Every replay of
every configuration matched all 70 checkpoints, so the remade assets
change nothing the flight's simulation reads. The GPU figures did not
resolve the cost: the archive's world alone measured a 2.08 ms GPU frame in
the first round and 9.25 ms in the second (Enhanced), the other GPU work
moving each run by more than the remade world could.

**Per frame, alternated in one process**
(`world_assets::review::the_remade_world_assets_cost`, `MERCS_WORLD_ASSETS_COST=1`):
three devices holding the archive's world, the remade structures, and every
package, drawn in turn from the review's first camera on each of the 14
remade packages (so every frame looks at something remade), 240 frames
each, at 3840×2160 under Enhanced, with the profile's GPU timers and their
hold. All three see the same load, so their differences hold where their
levels do not. GPU frame span, mean, three runs:

| Run | The archive's world | The remade structures | Every package |
| --- | ---: | ---: | ---: |
| 1 | 1.80 ms | 1.78 ms | 3.94 ms |
| 2 | 0.76 ms | 0.63 ms | 1.36 ms |
| 3 | 1.90 ms | 1.50 ms | 4.30 ms |

- **The structures cost nothing measurable** (0.02 to 0.40 ms *less*, within
  the noise): 214 thousand triangles where the frame looks.
- **The sheets cost about 0.6 to 2.4 ms of GPU a 4K frame** where the
  canyon walls fill the view: 1.38 million triangles, three 100-byte
  corners each. Where that time goes inside the world's passes was not
  profiled.
- **The CPU's compose does not move** (2.8 to 3.0 ms in every
  configuration, within 0.2 ms of each other in each run): a remade run is
  one draw record in place of the original's.

So for the owner's two sheet questions: with the sheets drawn, a 4K frame
spends roughly one to two milliseconds more on the GPU in the canyon, and
the device holds 0.4 GB more; with `MERCS_WORLD_ASSETS_SHEETS=relief` that
is paid only under the relief rule, and with `never` not at all. A quiet
re-run of both measurements (the commands above) should give the figures
to quote; a second eye draws the sheets again.

## Open edges

- **The light.** A remade face takes the original's flat term from its own
  triangle; the package's normals (smoothed under 35°) are not read. Smooth
  shading, or T4's normal maps, would read the carving very differently.
- **No level of detail.** The world draws the nearest alternative at every
  distance, and the remade blocks the same. From the player's start the far
  canyon walls already draw at the fog's own colour (the self-test's chase
  frame), so their triangles buy nothing there.
- **VR's device** asks for wgpu's default limits (above).
- **The CPU stage** draws the archive's world: drawing 1.6 million faces
  through it would cost far more than the GPU path.
- **Memory.** The upload builds the faces and their corners on the CPU
  first (about 0.3 GB of faces and the 0.46 GB of corners, briefly).
