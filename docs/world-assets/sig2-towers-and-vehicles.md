# sig2scn1: the towers' rectangles and the vehicles' turrets (N02)

Wave 4 task N02, 2026-10-05. The owner's flight of wave 3
(review):

> The two vehicles that spawn either side of the player on sig2 have turrets
> and other top mounted details that are displaced from the main body of the
> vehicle and the two cooling towers at the base have a pair of flat
> rectangles emerging from the top of them, this is definitely a bug.

Both are faults in **what the world's assembly hands the renderers**
(`mercs_app::world`), upstream of both world renderers, the remade packages
and the ground relief. They have different causes. Corrected in
`mercs_app::world_repairs`; levers in `mercs-client`'s `world_repair`.
Archive units are centimetres.

## What they are, from the scene records

| What the owner saw | Placements (`sig2are2`, `sig2are1`) | Where |
| --- | --- | --- |
| the two cooling towers | `S_BNUCTR` #1 and #7 (each with a stub `SAANUCTR` #0, #6 and a wreck `SCFNUCTR` #5, #8 under it) | (18000, 104100) and (22038, 104100) |
| their two flat rectangles | `SMO1_3` #9, build scale 6, under #1; `SMO1_4` #10, build scale 4, under #7; both 36 m up | the towers' tops |
| the two vehicles | `V_BFLEEF` #50 and #62 (the hull), `V_BFLEEG`, `V_BFLEEH`, `V_BFLEEI` (two roof parts and a light mount, each its own destructible static), stubs `VA1FLEE*`, wrecks `VCHFLEEF` and `VCBFLEE*` | x 44650, z 88084 and 83754: either side of the player's spawn at (44900, 85500) |

The two Clan turrets (`TURRETB`, AI actors 5 and 7, at (16200, 101300) and
(22000, 101300)) stand between and beside the towers. Their models are
coherent at rest (base, body, guns stacked 0 to 5.3 m) and are not part of
either fault. The hover truck lancemate (`VEHICLEI`, AI 0) is 100 m ahead
of the player, not beside him.

## Reproduced on the frozen reviewed build

`head-wave3b-final.exe` (SHA-256 `D1A92CB8…6349`), the owner's launch levers
with `MERCS_DRESSING=off`, from two fixed cameras (`MERCS_INSPECT=@…`; the
vehicle from (43200, 900, 90000), the towers from (19800, 6500, 95500)).
Every combination of `MERCS_WORLD_ASSETS` original/remade,
`MERCS_WORLD_RENDERER` cpu/gpu and `MERCS_RELIEF` off/1 shows both faults,
in the hardware frame and in the software stage's frame alike: 16 runs,
`imports/remake/world/n02/matrix-1-frozen/`. Neither object has a remade
package, so the packages cannot reach them; the relief is zero under every
structure. **The stage is the world's assembly.**

## The rectangles: a smoke card whose image nothing binds

`SMO1_3` and `SMO1_4` are one quad each (4 vertices, 1 face), a node kind 4
decoration at category `0x10`, 58 m and 39 m across once scaled. Their one
face is textured class `0x7000`, channels `0xAD` and `0xAE`, biased to
registry identifiers `0x1AD` and `0x1AE`. **Nothing in `sig2scn1`'s closure
binds either identifier** (`face_images::Unbound::RegistryIdUnbound`).
(*Corrected in wave 5:* this said nothing in the archive binds them but
`mw2_xpl1`'s bind of `0xAE`, "not in this mission's closure". `MW2_XPL1`
is in the closure, and binds the unbiased `0xAD`/`0xAE`, explosion frames a
class-7 face cannot reach past the `+0x100` bias; `MW2_MAP1` and `MW2_MAP3`
bind the biased ones, and nothing includes either.)

What the original does with such a face, read in both builds:

- **16-bit (`mercsw.dll`).** The class dispatcher `0x10053040` sends classes
  5, 6 and 7 to the textured submitter `0x10001081`. That biases the channel
  by `0x100` and asks the registry accessor `0x1000219E`, which answers `-1`
  when the identifier's entry was never bound (its state word at `+6` is
  zero, or its frame state is negative), and the submitter then returns
  without submitting anything. There is no fallback colour. The entry's
  state word is written only by the `BMID` binder `0x10001EFC`, the mode
  setter `0x10002094` (which refuses an identifier still at the uninitialised
  state) and the load-time clear `0x10001F96`; the effect paths set modes
  and frames on identifiers that are already bound. This is the rule S1
  recovered for the backdrop (project notes).
- **8-bit (the Titanium fixed-point build).** The face draw `0x1003D000`
  sends class `0x7000` to `0x10001090`, which biases the channel by `0x100`,
  tests the registry entry at `0x101DD600 + id × 14` and returns zero, drawing
  nothing, when its state word at `+6` is zero or its frame state at `+8` is
  negative (`0x100010C4`–`0x100010E3`, exit at `0x10001272`). The binder at
  `0x10001467` and the mode setter at `0x1000151E` have the same shape as the
  16-bit build's.

So **Titanium's 16-bit build draws nothing there**, and neither would the
8-bit build over the 16-bit archive; this project drew the face in its class
colour, `[140, 104, 100]`, which is the tan sheet over each tower. (*Corrected
in wave 5:* N02 wrote "both originals draw nothing there". The 8-bit build
reads an archive of its own, which binds the two identifiers to a smoke
animation, so **the 8-bit original draws a smoke column over each tower**:
see *What the cards were for*, below.)

**The rule, corrected in both presets** (`world_repairs::missing_world_image`):
a world face of class 5, 6 or 7 whose identifier was never bound is left out
of the drawn faces. Only that reason: the accessor also refuses a missing
frame, image or a failed size gate, but the only world faces in the corpus
with those reasons are `wol4scn1`'s frame sets, whose images an install may
hold as loose files, and they are left as they were. The backdrop keeps S1's
own rule. Collision, support, bodies and the solid triangles the relief masks
read are built as before.

**Corpus census** (`world_repairs::the_corpus_leaves_out_nineteen_faces`,
Titanium's world): 19 world faces in 14 mission scenes are left out: smoke
and fire cards (`SMO1_3` on `sig2scn1`, `lut2scn1`, `lut5scn1`; `SMO1_4`;
`FIR2_2`, `FIR2_3` on `mcc1scn1` and `lut4scn1`), the road line `TL1LINEB`
(8 scenes) and `TL1ROADI` (`tra1scn1`, `tra2scn1`), and `S_1BILLB`'s two
faces on `sol1scn1`. Since wave 5 (E5) all 19 are bound as the 8-bit build
binds them, the cards under Classic only; the census of what each preset
draws is in [effect-cards.md](effect-cards.md).

`MERCS_WORLD_UNBOUND=flat` draws them in their class colour again.

### What the cards were for: a smoke plume in the 8-bit build's archive (A5)

The owner kept the omission in both presets (Q2) and asked whether the
faces "might be supposed to carry a rising smoke plume". Wave 5's research
read (lane A5, 2026-10-12; both builds, Python and capstone) answers it, and
**corrects the paragraph above in one place**: the 8-bit build's code was
read right, against the wrong archive.

- **No code binds or animates these channels at run time**, in either
  build. An identifier becomes drawable only through the `BMID` binder
  (16-bit `0x10001EFC`, 8-bit `0x10001420`), whose one caller is the world
  loader's `BMID` arm (16-bit `0x10071782` in `0x10070E92`; 8-bit
  `0x10064630`), run once at mission load. The entry's state word is written
  only by the binder and the reset. The effect spawner, the pool update and
  the flamer's projectile creator set modes and frames only on identifiers
  that are already bound (the flamers' `0x76..0x7D`). No effect is placed on
  a scene object by name or face class.
- **The data differs.** The 8-bit build reads its own `MW2.PRJ`
  (`Install/8bit`), and there 67 of the 68 `<map>MAP1` libraries,
  `SIG2MAP1` included, bind `0x1AD`/`0x1AE` to a 19-frame looping smoke
  animation, `A9SMO301..319`, periods 20 and 21 ticks, and `0x1A2`/`0x1A3`
  to a 19-frame fire, `A9FIR801..819`. **So the 8-bit original draws an
  animated smoke column over each `sig2scn1` cooling tower.** Titanium's
  16-bit archive's map libraries leave that block out; only `MW2_MAP1` and
  `MW2_MAP3` still carry it, and nothing includes them. The 16-bit
  `MW2_XPL1`, which is in the closure, binds the unbiased `0xAD`/`0xAE`
  (explosion frames), which a class-7 face cannot reach past the `+0x100`
  bias.
- **The card family is built for it**: `POLY` holds 30 cards,
  `FIR0_0..FIR2_4` and `SMO0_0..SMO2_4`, one class-7 face each on channels
  `0x96..0xAE` and `0xB4..0xB8`, one-to-one with `MW2_MAP1`'s 30-id animated
  block, each alias with its own period so neighbouring cards drift out of
  phase. `SMO1_3`'s quad is texelled 0..82 × 0..102, exactly the 8-bit
  83×103 smoke frame. `lut2are2`'s `SMO1_3` rides a path task named
  `smoke` beside a crashing aircraft; the fire cards carry a looping
  `mecfire1` sound, so in Titanium the fire is heard and not seen.

**Built in wave 5 (E5)**, on the owner's answer to Q2: the cards under
Classic, bound from a table generated from the 8-bit archive's own map
libraries (not `MW2_MAP1`'s, as first proposed here: the 8-bit library in
the closure is the binding the original makes, and it agrees with
`MW2_MAP1` on the cards), animated on the registry clock, their texels
mapped onto the 64×64 frame, culled from behind as both builds' emitters
cull; the road line, the road and the billboard in both presets, decoded
through the scene's palette. See [effect-cards.md](effect-cards.md).

## The turrets: the hull is authored off its own vehicle

The vehicle is five statics placed at one point: the hull `V_BFLEEF` and the
roof parts and light mount `V_BFLEEG`, `V_BFLEEH`, `V_BFLEEI` (all node kind
0, all in block space with no rotation), and the stub `VA1FLEEF` the wreck
`VCHFLEEF` hangs from. Four of them, and the wreck, are authored about one
frame. **The hull's own geometry is authored 723 units along its length,
44 lower and 108 to one side of that frame**: drawing it right takes
(−723, +44, +108) in authored axes. Measured from the archive's own data:

- the hull's six wheels (three pairs, decoded at authored x 256, 512, 1406,
  z −296 and 81, y −44 to 112) sit exactly 723 units in x, 44 in y and
  107.5 in z from the wreck's six wheel parts (linkage x −468, −211, 684,
  z ±189, y 0 to 157);
- the hull's roof is at y 373, and the two roof parts are placed at 417
  (373 + 44); its light-mount plinth (x 710–727, y 373–418, z −118 to −98)
  sits under the light mount placed at y 462 (418 + 44) and centred on x 0,
  z 0 once moved by the same offset;
- its wheels reach 44 units below the floor as authored, and rest on it once
  moved.

The same arrangement, with the same offset, is placed in `mcc4are1`
(`mcc4scn1`, `mcc7scn1`).

**Both originals draw the hull as authored**, so the original shows the same
picture:

- **16-bit.** The `POLY` block loader `0x10073D2F` stores each vertex as the
  authored integer times the build scale plus the build bias; the bias is
  only ever written by a `PLGO` chunk (`0x10073B96`), of which the archive
  holds none. The model's box and sphere (`0x10003EFA`) are measured, not
  applied. The model draw `0x10055950` transforms every vertex through
  `0x1005AB44` → `0x10004934` by the node's world matrix and nothing else.
- **8-bit.** The block loader's vertex loop (`0x10065E20`–`0x10065E5D`) is
  the same expression; its bias globals (`0x1008E904`–`0x1008E90C`) are
  written only by `0x10065A90`, from the `PLGO` handler and the load reset.

So this is an authored fault the original shares, and the owner's report is
the first notice of it.

**The correction** (`world_repairs::REALIGNMENTS`): `V_BFLEEF`, keyed by
its name and its geometry key
(`d5c13bc317c41ece23aa4dc5d1bde5265718b7b859e93fdcc1e91ce1c31ff79f`), is
moved by (−723, +44, +108) authored units, through its placement's build
scale and frame: (−723, 44, −108) in world axes at both `sig2scn1`
placements. Wave 4 (N02) moved the drawn faces alone, under a non-Classic
presentation. **Wave 5 (A5) makes it a correction in both presets and
moves the volumes with the drawing**, on the owner's answers of
2026-10-12: Q1, "they should follow the drawn hull"; Q3, "it should be
fixed for both versions", and on what the original shows, "They may have
been misaligned in titanium, if so, that was a bug. ... We don't need to go
digging to be sure, we know that we're right about this so we'll lock it in
and move on." The placement's vertices move before anything is built from
them, so its faces, collider, support box, body sphere and solid triangles
all stand on its wheels where its wreck lies; its frame and origin, the
wreck's already, stay. A shot along the drawn nose now stops on it, where
the authored box let it through (`mercs-app` `world_repairs`, and the
`hull-shot` probe in the client).

`MERCS_WORLD_REALIGN=off` puts the hull where the archive puts it, drawn and
simulated (the rule `HullAlignment::Authored`); `on` realigns whatever the
rules say. A flight recorded before `RULE` version 16 replays with the
volumes authored. The census of every standing model against its wreck
and the statics authored on it, over all 108 scenes, is
[vehicle-alignment-census.md](vehicle-alignment-census.md): of the vehicles
it flags, `V_BFLEEF` alone is authored off its frame. `V_BAPRTA` against
`VCEAPRTA` (about 17 m) is one of its wreck's six parts authored 37 m from
the other five, which hang inside the vehicle's footprint; the vehicle
stands on the floor.

## Evidence

- Tests at the stage: `mercs-app` `world_repairs` (archive-backed, ignored):
  the two cards are the only faces `sig2scn1` leaves out, they come back
  flat with the lever, the corpus census, the hull against its wreck (both
  vehicles, within 3 units on x and z, wheels on the floor), and what the
  simulation is built from identical under all options. Unit tests in
  `mercs_app::world_repairs` and `mercs-client`'s `world_repair`.
  `mission_world`'s path-task guard now names the one task whose object
  draws nothing: `lut2are2`'s moving `SMO1_3`.
- Frames: `imports/remake/world/n02/` on the share, one folder a run, the
  levers beside each (`levers.txt`): `matrix-1-frozen` (before, 16 runs),
  `matrix-2-head` (after, 16 runs), `before-after` (the pairs, hardware and
  software frames), `offbase-1-base` against `offbase-2-head-off` (both
  levers off: 117 frames, 0 pixels differ in RGB) with
  `offbase-3-control` (`MERCS_TEXTURE_FILTER=nearest`: 11 of 13 frames
  differ, the two atlases not).
- `--probe all sig2scn1 --mech catapult`, both world renderers, ground detail
  off and on: all passed (`probes-1-head`). The eleven committed
  standard-run flights replay 70 of 70 (`replays-1-head`); `mission_fight`
  passes; the soak's fingerprint is `0x34f2504efea29458`, unchanged.

### Wave 5 (A5): the volumes with the drawing, in both presets

- Tests at the stage (`mercs-app` `world_repairs`, archive-backed):
  `sig2s_vehicle_hull_is_shot_and_stood_on_where_it_is_drawn` (the hull's
  colliders and body sphere move by exactly its faces' shift, its frame
  and origin stay, nothing else moves; a segment across the drawn hull 1 m
  in from its nose stops on it under the correction and passes through as
  authored and as wave 4 left it) and `mcc4s_vehicle_hull_follows_too`
  (`mcc4are1`'s three, in `mcc4scn1` and `mcc7scn1`).
- **Frames against the launch base.** Under the owner's flight levers the
  hull was already drawn realigned (wave 4), so what changes is what the
  simulation does with it: in `sig2scn1`'s self-test the player's fire
  meets the corrected hull at another point, and the pixels that differ
  are one point light's reach over the hull and the ground beside it (with
  `MERCS_SHADOWS=off` and `MERCS_DRESSING=off` too, so neither the shadows
  nor the props). `mcc4scn1`'s frames, where the self-test's fire does not
  reach the hulls, match the launch base to the pixel under Enhanced and
  Classic levers; so do `bet1scn1`'s, which places no `V_BFLEEF` (13
  frames, 0 differ; the control, `MERCS_TEXTURE_FILTER=nearest`, 11 of 13
  differ). Under a pure Classic presentation (the archive's Mechs too) the
  hull itself now stands on its wheels, its roof parts and light mount on
  it, at both maps.
- **Shots in the client** (`--probe hull-shot sig2scn1`, the mission's own
  hover truck firing its SRMs across each hull from 15 m at 1 m in from
  each end and at the middle): corrected, no shot is seen past either
  drawn hull (SIG2ARE1#50's nose: 5 sightings on the hull, 0 past);
  `MERCS_WORLD_REALIGN=off`, the same point at #50's nose is open ground
  with the hull and its collider 7.23 m along, and 198 sightings pass it.
  Frames beside each run (`hullshot-5-sig2-on`, `-off` on the share).
- **The `RULE` version is load-bearing.** Each of the five committed
  `sig2scn1` flights replays 70 of 70 as recorded, with the hull's volumes
  authored; rewritten to the corrected hull, each drifts (at 19 s for the
  Classic-rules flight, 35 s for the others): `mercs-client`
  `standard_run::tests::a_recording_replays_with_the_hull_it_was_flown_with`.
- The soak (`lut4scn1`, which places no `V_BFLEEF`): 327,630 steps,
  fingerprint `0x34f2504efea29458`, unchanged. `mission_fight`: 5 passed.
- Censuses: [vehicle-alignment-census.md](vehicle-alignment-census.md)
  (every standing model against its wreck and companions) and
  [box-rules/](box-rules/) (the boxes of Q5, Q6 and Q7).
