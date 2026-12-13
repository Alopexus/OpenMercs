# The face tasks: spa2's black cages, the twinkling stars, the blinkers

Status: **read in both Titanium simulation builds and built** (G8, wave 5
stage 7, 2026-10-19): the handler's create and tick arms, what the words it
writes draw, and the census. The owner's aside under stage 6's Q11: "The
mercenary carrier moves to several visible large cubes that float directly
up when it reaches them, I believe they are supposed to be invisible
(recovery might be needed)". Unflown.

Addresses are the 16-bit `mercsw.dll`'s (SHA-256 `0E3D7CCC...2376`) unless
marked; the unpacked 8-bit `MERCSW.DLL` (`ref_env/analysis/mercsw8/`) was
read beside it and has the same shape. The parser is
`mercs_formats::face_task`, the resource walk and the binding
`mercs_app::face_tasks`, the client's drawing `face_tasks`.

## What runs them

A `TSK\0` chunk of **type 1**: the dispatch table `0x100A1130`'s entry 1,
`0x1000DF2A`. The 8-bit table starts at **`0x10083190`** (entry 0
`0x100099E0`, the spin; entry 1 `0x10009850`, this; entry 2 `0x10009BE0`;
entry 3 `0x100090B0`, the animation; entry 4 `0x10009E30`, the sound; entry
5 `0x10009FC0`, the path). The address `0x100831A0` other documents give as
"the 8-bit table" is its entry 4's slot, not its start. The world loader
attaches the task to the object its text names, and the runner calls it
with `(message, text, clock, interval)` whenever the mission clock reaches
its due time, as it calls every task
([path tasks](../formats/bwd-path-tasks.md), *Who ticks it, and on what
clock*).

- **Create** (message 0) allocates `0x50` bytes. The text is split at `;`
  (`push 0x3B`, `strchr`); after it, `strtok` on the delimiter at
  `0x1008B834` reads **at most sixteen frames** (`cmp [edx + 0xC], 0x10` at
  `0x1000E00A`), each stored as `strtol(frame, NULL, 0) << 4` (`shl eax, 4`
  at `0x1000E021`; 8-bit `0x1000997F`). `atoi` of the text before the `;`,
  rebased by the namespace (`0x1007076A`), is the node (`0x1005E7FB`,
  `0x1005E8D2`); none, and the task is not kept. An interval of 0 is taken
  as 1 (`0x1000DF36`).
- **Tick** (message 1, `0x1000E099`-`0x1000E165`). On the first tick it
  reads the node's model's face count (`0x1000445E`, the geometry's `+6`)
  into the record. Then `k = (clock / interval) mod frames` (`idiv` twice,
  `0x1000E113`-`0x1000E11A`; 8-bit `0x100098C4`-`0x100098C9`), and for
  **every face `i`** of the node's own model it calls `0x10004631(model, i,
  frames[(k + i) mod frames])` (8-bit `0x10002D20`), which writes the
  face's **whole surface word** (`mov word ptr [edx + eax], cx` at
  `0x10004665`, stride `0x24`).

So a face task with one frame sets every face of its node to that word from
the first tick; one with several steps each face through them, each face
offset by its index, one step every `interval` ticks.

## What the words draw

Every frame a shipped task authors is under 256, so every word it writes is
**class 0** (`word & 0xF000` is 0). The primary surface filter `0x1001AFB0`
rebuilds a class 0 word as `((word & 0x0F00) >> 4) | ((word & 0x00FF) >> 4)`
(`0x1001B33C`-`0x1001B37A`; the alternative, which forces `0xF0`, is gated
on `[0x1009E950]`, which nothing writes, `docs/behavior/cockpit.md`). The
dispatcher's class 0 arm (`0x10053153`) colours every corner from the device
palette `0x102880C0` at the result's low byte, alpha `0xFF`, mode `0x0F`. So
**frame `n` draws palette entry `n`**, flat:

- **frame 0 draws entry 0**, black in 120 of the 122 archived palettes
  (`docs/formats/palette.md`);
- the stars' `88,92,93,94,95` step through entries 88 and 92 to 95;
- the blinkers' `8,9,10` and `8,10` through entries 8 to 10;
- `0,...,0,63,...,63` (sixteen frames) holds a face at entry 0 for eight
  steps and at 63 for eight.

The research's earlier reading, "palette index `word & 0xFF`", holds for
frame 0 alone: it skipped the filter, which folds the stored `<< 4` back.

## The census

`mercs_app` test `face_task_census` (both archives read the same in the
stage 7 research, `type1-census-16.txt` and `-8.txt`):

- **346 type 1 tasks in 21 resources.**
- **324** are `"88,92,93,94,95"`, 54 each on the six star clusters
  `BET2STAR`, `BET4STAR`, `MCC2STAR`, `OUT1STAR`, `OUT4STAR` and `TRA3STAR`
  (the research's list named wol1 among them; `WOL1ARE3` and `WOL1ARE4`
  carry one task each, among the sixteen below).
- **6** are `"N;0"`, **all `SPA2ARE5`'s**, on its six `BOXY` placements
  (#3 to #8, the three cages' plates and their boxes), interval 10.
- **7** are the sixteen-frame `0,...,63,...`; **5** are `"8,9,10"` and **4**
  `"8,10"`, the blinkers: these sixteen are `MCC1ARE6`'s one, `MCC2ARE2`'s
  and `MCC2ARE4`'s two each, `MCC4ARE4`'s, `MCC7ARE4`'s, `SOL1ARE1` to `4`'s,
  `SOL4ARE2` to `4`'s and `WOL1ARE3`'s and `WOL1ARE4`'s one each.

**What binds, per mission scene** (the test's output, this client's
world):

| Scene | Bound | Faces | Frames (palette entries), interval |
| --- | ---: | ---: | --- |
| `spa2scn1` | `SPA2ARE5` #3 to #8 | 36 | 0, every 10 ticks |
| `mcc1scn1` | `MCC1ARE6` #3 | 9 | 8, 9, 10, every tick |
| `mcc4scn1`, `mcc7scn1` | `MCC4ARE4` #3 | 9 | 8, 9, 10, every tick |
| `wol1scn1` | `WOL1ARE3` #3, `WOL1ARE4` #3 | 18 | 8, 9, 10, every tick |
| `sol1scn1` | `SOL1ARE1` #6, `ARE2` #1, `ARE3` #2, `ARE4` #0 | 4 | eight of 0, eight of 63, every 3 ticks |
| `sol4scn1` | `SOL4ARE2` #1, `ARE3` #2, `ARE4` #0 | 3 | the same |

**Unbound**: every star task of `bet2scn1`, `bet4scn1`, `mcc2scn1`,
`out1scn1`, `out4scn1` and `tra3scn1` (54 each), and `mcc2scn1`'s
`MCC2ARE2` and `MCC2ARE4` #13 and #14 (`"8,10"`): their nodes draw no face
in this client's world. A `STAR` placement is POLY 8890, **one vertex and
one one-corner face** (word `0x0100`), which the world assembler drops as
incomplete; whether the original lights a pixel for it is unsettled (the
stage 7 research, section 4: the simulation was never seen issuing the point
mode `0x14`). So **the twinkles are read and reach nothing here**; they need
a point path (the space-sky lane's starfield could carry it). `MCC7ARE4`'s
task is in no scene's closure.

## spa2's cages

`spa2scn1`'s three cages are each a `BOXY` (POLY 8661, a 100-unit cube;
class 4 `0x47F0` in the 16-bit archive, class 1 `0x1EC0` in the 8-bit) as a
5 m plate, kind 0, with a 25 by 23 by 16 m box hung off it, drawn only. Their
two face tasks set all six faces of both to word 0 every 10 ticks from the
first tick: **palette entry 0, black**, against spa2's black sky with its
fog off. In both builds the cages are therefore unseen against space, though
each still hides what lies behind it (a star, the carrier). They hold the
three Merc Mechs 52 m over the ice until the carrier arrives over each and
then rise to y 600,000; see [spa2's cages](../formats/bwd-path-tasks.md#spa2s-cages)
for the drop.

**Unseen here, and the Mechs in them** (wave 5's G9, drawing only, both
presets; the owner after his stage 7 flight: "the cubes containing them are
still visible"). This client draws S10's stars and Titanium's nebula panels
behind the cages, so a black box hid them and was seen, a starless square in
front of the nebula from the player's start. A face its task paints palette
entry 0 on every frame is not drawn (over the archive exactly these 36), and
an actor standing on a cage that still holds it is not drawn
(`mercs_sim::spa2_repairs::CageDrops::caged`), as the black box hid it: each
Merc Mech is first seen as it falls from under the carrier. The colliders
and the support are untouched. `MERCS_CAGES=black` draws them as G8 did. The
client's `cages` module; ADR 0065.

## What this client does

This project read type 0, 2, 3, 4 and 5 tasks and **no type 1**, so it drew
the cages in their class colour as grey boxes and the stars and blinkers
never changed. **A recovery, both presets** (G8): `mercs_app::face_tasks`
binds each task to the faces its node drew (`MissionWorld::face_tasks`), and
the client draws face `i` of the node flat in palette entry
`class0_palette_index(frames[(tick / interval + i) mod n])` from the
mission's base palette, at the mission clock. The original's dispatcher
reads the float palette, which its fades and flashes darken; this client
draws those over the whole frame, so the base palette keeps them from
darkening these faces twice. **A probe cannot show a blink**: until the
palette's day clock reaches its first stage the base slot is the neutral
table, whose entries 0 and 63 are both black, and a
probe's frames never step the palette's frame tail (*inferred*: sol1's
beacon drew one constant near-black in all sixteen frames of G8's clip, and
its authored colour with `MERCS_FACE_TASKS=off`). A flight steps it in its
first frames. Drawing only: nothing in the
simulation reads a face's word, so no rule and no recording sees it. The
device's copy of the world leaves these faces to the stage, as it does an
animated restored card (`resident_world`), so both world renderers draw
them. `MERCS_FACE_TASKS=off` draws the faces as authored, the control.

**Not reproduced**: the per-object walk skips a destroyed object's tasks,
so the original's face task stops with its object; here the destroyed
object's faces are not drawn, which is the same picture. A node whose model
had a face dropped at load (an incomplete face, an omitted image) would
shift the face index by one from there; no shipped task's node has one.

## At full intensity under Classic, glowing under Enhanced (E6)

The dispatcher's class 0 arm writes **intensity `0xFF`** into every corner
(16-bit `0x10053224`) over whatever the light pass put there, so a word a
face task writes is drawn at its entry whatever the light; G8 lit it as any
flat face. Since wave 5's E6 (ADR 0076, a placeholder), **Classic draws it
so**: the face carries the task's word
(`mercs_render::raster::Face::palette_word`, set by the client's
`face_tasks` while `palette_world::tasks_held`) and the stage draws the entry
from the mission's palette at full intensity, fogged. sol1's beacons blink
black and full (184, 36, 24); spa2's cages are black either way. **Under
Enhanced** a face task's face is lit as before, except sol1's and sol4's
beacons (`S_1LIGHT`), which glow: drawn at their entry, a soft halo round
each lit one whose face is towards the eye, and a red point light at it
while it is lit (`crate::arena_glow`). `MERCS_ARENA_GLOW=off` is that
control; `MERCS_PALETTE_FACES=standin` draws every class 0 and 1 face as
before E6.

The beacons stand at the arena's corners, 61.6 m up at the walls' tops, all
four turned one way, so the two at this client's `+z` corners face the arena
and the other two face out, as the read found; seen from the floor the walls
hide most of them, and the two facing in are seen from a height or from
across the arena (E6's review frames). A halo is drawn only where its face
is, so the two facing out glow only from outside the arena; their light is
cast either way.

**Since wave 5's E7** (ADR 0081, a placeholder; the owner's Q1 and Q2 of
stage 9), under Enhanced: all four placements are unrotated, so the one
face of each has the normal (0.40, -0.38, -0.83) and the back-face test
alone decides which two are seen from inside (no face task and no winding
at load does). E7's renders found more: every beacon stands behind its
wall's inner edge at the arena's grating roof, so from anywhere under the
roof none is seen, facing in or out; E6's "from a height" was its 80 m view,
above the roof. Now a beacon's face and halo are drawn from either side (a
face seen from behind is drawn with its winding reversed where the stage
draws it), its halo is drawn 40 m nearer the eye so all four glow over the
corners' tops from the floor, and halo and light are 6 times E6's
(`MERCS_ARENA_BEACON`), still switching with the blink. Classic keeps the
original's two. `MERCS_ARENA_BEACON_SIDES=one` and `MERCS_ARENA_BEACON=e6`
are the controls.

**Since wave 5's E8** (ADR 0089, a placeholder; the owner's Q6 of stage
10, "I would prefer if the beacons were out of sync and that some blink
slower than the others"), under Enhanced: sol1's four beacon tasks (one in
each of `SOL1ARE1` to `4`, the same text at the same interval of 3) are
retimed at load, so the four no longer read one frame on one clock. In face
order they step every 3, 5, 4 and 7 ticks (3.8, 2.3, 2.8 and 1.6 blinks a
second), each with a phase of 0, 29, 13 and 47 ticks added to the mission
clock it reads (`mercs_app::face_tasks::FaceTasks::retime`, called from
`arena_glow::Arena::retime_beacons`). Each is still lit half the time; the
face, its halo and its light follow the task's word. Classic keeps the
original's blink; `MERCS_ARENA_BEACON_BLINK=together` is the control.

**Since E8b** (the owner: "Probably yes"), sol4's three beacons are
retimed too. Their tasks, in `SOL4ARE2` to `SOL4ARE4` (nodes 1, 2 and 0),
are the very tasks of `SOL1ARE2` to `SOL1ARE4` in both archives; in face
order they take the first three of sol1's paces and phases (every 3, 5 and
4 ticks, from +0, +29 and +13). `MERCS_ARENA_BEACON_APART=sol1` leaves them
in step.
