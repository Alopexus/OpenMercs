# The sound tasks: the looping sounds a mission places

Status: **read in both Titanium simulation builds and built** (S8, wave 5
stage 2b, 2026-10-15): the handler, its update, the two motions that carry
a scripted block's emitters, the voice slots, the level, the pan, the
pitch, the pause; the census over the 108 mission scenes. Unflown.

Addresses are the 16-bit `mercsw.dll`'s (SHA-256 `0E3D7CCC...2376`) unless
marked; the 8-bit `MERCSW.DLL` (unpacked, `ref_env/analysis/mercsw8/`) was
read beside it and agrees in every rule below, in fixed point. The client's
runner is `mercs-client`'s `sound_tasks`, the rules `mercs_audio::emitter`,
the binding `mercs_app::sound_tasks`, the parsers
`mercs_formats::sound_task`; the decision is
[ADR 0055](../decisions/0055-the-sound-tasks.md) (number a placeholder).

## What starts one

A `TSK\0` chunk of type 4 in any resource a mission loads
([BWD audio selection records](../formats/bwd-audio-records.md), *`TSK\0`
kind 4*). The chunk handler (`0x10072EB4`) registers it on the object its
text names, and the task walk runs it once at load and then once a frame for
as long as the object is not hidden (the animation; the walk
is `0x1005F169`, from `SimMain` at `0x10047370`). Nothing else starts,
stops or changes one: no mission table, star or trigger reaches it.

The handler is the dispatch table `0x100A1130`'s entry 4, `0x1000E68F`
(8-bit `0x10009E30`), with three arms:

- **Create** (selector 0). A 30-byte record. `atoi` of the text before `;`
  is the node, rebased by the namespace in force (`0x1007076A`) and found as
  an object (`0x1005E7FB`); none, and the create fails and the task is
  unlinked. After `;`, `sscanf("%d,%[^,],%d")` (`0x1008B854`; 8-bit
  `0x1006AAB0`) reads the **range**, the **sound's name** and a
  **switch**. The range is multiplied by 100 (`0x1000E76A`; 8-bit `x·5·5·4`),
  so it is metres stored as world units. The name is looked up in the
  archive's `SNDS` group, case-insensitively (`0x10061C9E(10, name)`), and
  failing that in an overlay archive the command line can name
  (`[0x100B00C4]`, set by an option parsed at `0x10016519`; identifiers
  `+0xF000`), which a shipped launch does not pass. The first pass is marked
  to be skipped.
- **Update** (selector 1). No node, a switch of zero, or a node whose object
  has lost its model: the voice is let go (`0x1000759C`) and the task stays.
  Otherwise the update `0x100072D8` (8-bit `0x100047E0`) runs, below.
- **Destroy** (selector 2). The voice is let go.

## The update, once a frame

1. **Skip the first pass** (`+0x18`).
2. **Where**: the node's world translation (`0x1005A74F`, the node matrix's
   `+0x60..+0x68`) against the camera record's (`[0x1009E90C]`), through the
   decomposer `0x10067CFF`: the bearing and the full distance, in world
   units.
3. **The range**: past the stored range the voice is let go
   (`0x10007375`–`0x10007390`). A task out of range holds no voice.
4. **A voice**, when it has none: the first idle slot from **8 to 15**
   (`0x100073A2`–`0x100073B4`; 8-bit `0x10004893`–`0x100048A8`); none idle,
   it tries again next pass. The resource is loaded and handed to the
   middleware's **file-image** entry (`AIL_allocate_file_sample`,
   `0x10007428`), which parses a `WAVE`; the sample is set to mono 8-bit and
   **looped forever** (`AIL_set_sample_loop_count(h, 0)`, `0x100074C8`); the
   slot's options word is stamped `0x1000` with priority zero. A load that
   fails releases the resource and leaves the slot idle.
5. **The level**: `0x10007648` of the distance **in world units** (the
   one-shot's builder passes metres to the same law): zero past 50,000
   units, else `100 − ⌊(d/100)²⌋·100/250,000`, so `100 − m²/2,500` for `m`
   metres. Zero or less, the voice is let go. Then times the effects level
   (`[0x1008B89C]`, 16.16, the *Audio Ctrl* slider; 8-bit `[0x1006AAF4]`)
   and **quartered** (`sar 2`; 8-bit `0x10004991`).

   | Distance | 0 m | 100 m | 250 m | 400 m | 500 m |
   | --- | ---: | ---: | ---: | ---: | ---: |
   | Law | 100 | 96 | 75 | 36 | 0 |
   | Volume set | 25 | 24 | 18 | 9 | let go |

6. **The pan**: the one-shots' law `0x100071E9` of the bearing
   (the audio middleware interface,
   *The one-shot's placement*).
7. **The rate**: `0x10007243`, the pitch table's entry at a fresh draw of
   `rand(10)` from the simulation's shared table-random (`0x1005169C`) —
   **every pass**, not once a voice. The voice's pitch wanders between 0.90
   and 1.08 of the device rate frame by frame.
8. **Start** the sample if it was just allocated or is not playing.

So a sound task is heard at a quarter of a one-shot's level beside it,
falling to nothing at 500 m whatever its range says, and the range only
matters below that: `mecfire1`'s 400 m cuts it at a level of 9.

## The voice slots: eight and eight

The simulation's voice pool is opened at **eight** (`0x1000FBDA` passes 8
to `0x100060E0`, which caps at 16; 8-bit `0x1000ACF0` to `0x10003B70`), so
the one-shots' allocator scans slots 0 to 7 and the sound tasks have 8 to 15
to themselves. **This corrects the audio middleware interface's "maximum
concurrent voices 16"** for the one-shots: sixteen is the array, eight the
one-shot pool. This client still gives the one-shots sixteen (a question for
the owner; S8 did not change it).

## What carries an emitter's node

- **Nothing**: the fire cards' `mecfire1` (`lut4are2` node 6 `FIR2_2`,
  `mcc1smo1` node 1 `FIR2_3`) and `iva1are1`'s windmills stand where placed.
- **A path task** (type 5): the jets taxiing (`jettaxi`) and the DropShips'
  engines (`longship`) are on their movers' nodes; the sound rides the
  mover.
- **An actor**: `AIRCRFTA`'s own task `"0;150000,helicptr,1"`, on its root,
  in every mission that spawns one.
- **A scripted block** (`*scri`, on `sol1`–`sol4` and `wol1`–`wol5`): four
  emitter nodes hang off an anchor (`browscr1`, category `0x70`, placed 50 m
  up and taken out of the world at load) and two mechanisms carry them:
  - **Type 2 tasks turn each on a circle** (`0x1000E3D0`; 8-bit
    `0x10009D36`). Text `"<node>;%f,%f,%d,%d"` (`0x1008B848`): a radius in
    units, a period in seconds (negative the other way) and a switch. Each
    pass the node's local translation steps `2πr/period · dt` along its
    heading `θ` (`(cos θ, 0, −sin θ)`) and `θ` turns `360/period · dt`
    degrees, `dt` the ticks since the last pass over 181
    (`0x1000E589`–`0x1000E683`): a circle of radius `r` through where the
    node was placed, once a period. The scripts' four: 300 m every 30 s,
    500 m every 20 s the other way, 400 m every 70 s, 100 m every 10 s the
    other way.
  - **The `SCRG` chunk makes the anchor follow the listener**
    (`0x10071B10` reads its key; setup `0x1005A040`, 8-bit `0x10043100`;
    a pass each frame `0x1005A24C` from `0x1002330A`). The setup takes the
    anchor model's extent across `x` and `z`; with children, the tile is the
    larger rounded up to a multiple of 16,384 units, and once the camera
    strays more than nine sixteenths of a tile from the anchor's last place,
    the anchor is set to the nearest tile corner, at height zero; without
    children, a third of the extent and the camera's own tile at once.
    `browscr1`'s extent is 14,982 by 14,018 units, so **the tile is 16,384
    units (164 m)** and the anchor moves once the camera is 92 m off.

  So the rain, the jungle and the crowd circle the listener wherever he
  goes, each emitter within 0 to 1,000 m of a point never more than about
  130 m away.

## The pause

The frame loop's pause block calls `0x1000FD4B` on entering a pause
(`0x10047B62`, and `0x10049A8F`): `0x10007259(0)` **ends every playing
effects voice**, sound tasks' included, and the spoken line is paused. On
leaving it (`0x1000FD69`) the music and the line resume; the effects do
not. A sound task's next pass finds its slot not playing and starts its
sample **from the beginning**. (Read in the 16-bit build; the 8-bit build's
pause path was not traced.)

## The census, over the 108 mission scenes

`sound_task_census` (mercs-app, archive-backed). **62 type 4 tasks in the
archive; 23 scenes reach one; 56 placed in worlds, every one on a node its
resource places; 11 `AIRCRFTA` actors carry one.** `bet2smo1`'s `mecfire1`
is in no mission's closure.

| Scene | Tasks | Carried by | Plays |
| --- | --- | --- | --- |
| `lut4scn1` | `mecfire1` (229) at `lut4are2#6`, 400 m; `jettaxi` ×3, 500 m | static; path tasks | yes; the fire 152 m from the start |
| `mcc1scn1` | `mecfire1` at `mcc1smo1#1`, 400 m; `longship`, 50 km | static; a path task | yes |
| `wol1scn1` | `rain` (708) ×4; `longship` ×2; `jettaxi` | the scripted block; path tasks | yes |
| `wol2scn1`, `wol4scn1` | `rain` ×4 | the scripted block | yes |
| `wol3scn1`, `wol5scn1` | `jungle` (690) ×4 | the scripted block | yes |
| `sol1scn1`–`sol4scn1` | `crowd03` ×4 | the scripted block | **no**: no archive symbol, no loose file |
| `iva1scn1` | `windmill` (351) ×3, 50 km, switch 10 | static, on the turbines' own objects | **no** in the original: an `SFLX` the file entry cannot open; **here yes**, a correction (W8) |
| `bet4scn1` | `jettaxi` (689), 500 m | a path task | yes |
| `iva2scn1`, `iva4scn1` | `jettaxi`, 50 km; `helicptr` ×2 | a path task; actors | yes |
| `mcc4scn1`, `mcc7scn1` | `longship` (691), 50 km | a path task | yes |
| `sig1scn1` | `longship` ×2 | a path task; static | yes |
| `spa2scn1` | `longship`, 500 m | a path task | yes |
| `bet1scn1`, `bet2scn1`, `bet5scn1`, `sur1scn1` | `helicptr` (687) ×1, ×1, ×3, ×2 | actors | yes |

Every playable sound is a `RIFF`, 8-bit mono at 11,025 Hz. Nothing a sound
task names is a loose file in the install tree (checked by name over the
whole tree): `crowd03` resolves nowhere the shipped game looks, so the
Solaris arenas' crowd is silent in the original too, unless the overlay
archive the command line can name carries it.

## What this client does

The runner plays them as above, in both presets, heard from the camera (in
a headset the head), a pass a frame, on the sixteen one-shot voices' eight
more. `MERCS_SOUND_TASKS=off` plays none. Its departures, each in
[the divergences](../divergences-from-the-original.md):

- the pitch draws come from the runner's own generator, so the simulation's
  random stream, and every replay, is untouched;
- the circles are taken exactly; the original's per-frame steps land outside
  the circle and widen it by an amount that depends on the frame rate (a
  10 s circle about five times in ten minutes at 70 frames a second);
- a pause **holds** the voices where they are (the mission menu, `P` and a
  lost focus, as the music), where the original ends them and starts them
  again from their beginning;
- the pan is the host's (the owner's soft law, `MERCS_AUDIO_PAN=classic`
  for the original's); the host's falloff stand-in is not applied, the
  emitter's own law being recovered; and there is no effects slider, so the
  level is the slider's full.

Each mission logs a line naming every task it runs, what carries it and
whether it can play (`sound tasks: <scene>: ...`), and the flight's close
the passes each played.

## Since W8: the windmills, and a destroyed object's tasks

- **A destroyed object ends its tasks.** The removal (`0x1005F301`; 8-bit
  `0x10046630`) ends every task on the dying object's list (`0x1005F1F2`
  → `0x100681A0`, each sent the destroy selector, 2, and unlinked; 8-bit
  `0x10046550` → `0x1004D070`); the destroy arm lets the voice go. So a
  sound task on a static object is silent from that object's destruction
  for the rest of the mission. The runner reproduces it in both presets: a
  world task whose node is a static (found through the node's collider and
  the runtime's static behind it) is let go, and never runs again, once
  that static carries the removal's bit, its own or a removed parent's.
  18 of the 62 tasks stand on a static: the three windmills, and the
  `jettaxi` and `longship` engines of 15 craft (jets, two helicopters,
  DropShips) on
  `lut4`, `bet4`, `iva2`, `iva4`, `wol1`, `mcc1`, `mcc4`, `mcc7`, `sig1` and
  `spa2`, so a destroyed craft's engine now falls silent as in the original
  where before it went on at the wreck.
- **The windmills play, in both presets: a correction** (the owner's Q26,
  ADR 0055's W8 section). The host decodes an `SFLX` whole for a sound
  task's voice; the runner plays it by the same rules as every task. They
  stand on the turbines' "Wind Power" objects (`iva1are1` keys 4, 13 and
  22), so a turbine's sound stops when it is destroyed.
  `MERCS_SOUND_TASK_SFLX=silent` keeps the original's silence.
- The turbines' blades turn by another task type; see
  [the spin tasks](spin-tasks.md).
