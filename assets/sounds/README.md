# OpenMercs sounds (the owner's own)

The project's own sounds, beside the archive's: the thunder and the tree
fall. A copied build carries this folder as `sounds/` beside the exe
(`crate::bundled::SOUNDS`); `MERCS_SOUNDS=<directory>` reads it from
elsewhere. The thunder had a folder of its own, `assets/thunder`, until the
owner moved it here (2026-10-25, item 10).

## The thunder

Three claps of thunder, **the owner's own sounds, supplied 2026-10-15** for
the rain maps' lightning (wave 5, stage 2b's Q9: "I have three good thunder
sounds ready to go"; design review notes). Neither original
archive carries a thunder sound (W7's census of both archives' 715 `SNDS`
resources, `docs/reverse-engineering/weather.md`).

Committed as delivered, byte for byte: **44.1 kHz mono 16-bit PCM WAV**.

| File | Length | Peak | RMS | SHA-256 |
| --- | ---: | ---: | ---: | --- |
| `thunder1.wav` | 9.25 s | 0.91 | 0.189 | `55060c1f3e1760d9615b889d4bfc2c656977c080485c626ba065e46f6fae6887` |
| `thunder2.wav` | 5.47 s | 0.84 | 0.097 | `b1b7990ff48ae57a6822e13e82b20f44f66f6384d4016fe7e7f5ac54890d7c8e` |
| `thunder3.wav` | 8.90 s | 0.67 | 0.052 | `5e64e7b7dd04d5b4b71b76d762a7ba2cf9dc67a9b7c662333a9b8d69f8279cd6` |

Peak and RMS are shares of full scale.

## How they play

Under Enhanced, on a rain map's storm (`wol1`, `wol2`, `wol4`), each
stroke's clap plays one of the three, the one the stroke names from the
scene's seed, when its sound's travel from the stroke has brought it (2 to
18 s after the flash), as loud as the stroke is near, from the stroke's
bearing. They play at their own 16-bit depth on three voices of their own,
beside the archive's sounds and never in their place
(`mercs_audio::own`, the client's `falls::thunder`; ADR 0047 decision 24).
`MERCS_THUNDER=off` plays none.

## The tree fall

`tree_fall.ogg`, **the owner's own, supplied 2026-10-25** for the dressing's
trees coming down (item 10 of `docs/REMAINING_TASKS.md`): 2.9 s of 44.1 kHz
mono Vorbis, a crack at its start and the crash at about 2.3 s. SHA-256
`ac2d2ebe00502ea502fe2e5af2bd9513249f415720c609b506ddbad24f3b39fd`.

It plays from a tree's foot as the tree breaks, faster and higher for a
small tree and slower and lower for a big one (his words), by one rate: the
tree's default fall against the crash's time, so the crash lands with the
tree, held between 0.75 and 1.35 of its own rate. It fades with distance by
the fight's law and plays on the same three voices as the thunder
(`dressing::fall_sound` in the client).

## The wading splash

`water_splash.ogg`, **the owner's own, supplied 2026-10-26** for a Mech
wading through a river or a lake (item 11): 4.39 s of 44.1 kHz mono Vorbis,
peak 0.49, a hit at 0.1 to 0.2 s, the water churning to about 1.4 s and a
tail fading out by 3.4 s. SHA-256
`95ed43692aca05bdf727738480c6dbd7bb3453f6261fcda512b3e9faaa5a6bee`.

How it plays, his words ("Whole play on entry, then reduce the volume for
wading and start playback 0.2 seconds after the starting position for
wading at any depth greater than two meters, scaling up to that ... shift
the playback speed a bit in accordance with the mech's movement speed, and
the pitch can play +/- 8% ... fade it out sooner on playbacks"): a Mech's
first footstep into the water plays it whole; each footstep after, with its
feet 30 cm or more under, plays 1.2 s of it at 55% of the level, from 0.2 s
in at 2 m or deeper and proportionally sooner when shallower, faded over its
last 0.4 s, its tempo 0.85 at a standstill to 1.25 at a run (the pitch
kept), and its pitch 8% either way by the step (`wading` in the client). A
preview, made by the same code, is on the share,
`imports/remake/world/item11/splash-preview`.

**Since 2026-10-29 the footsteps play `water_step.ogg`**, the owner's own
footstep in water ("swap out water_splash.ogg for water_step.ogg
(specifically for mech footsteps in water) applying the same depth rules as
before"): 1.86 s of 44.1 kHz Vorbis, SHA-256
`f76eee7ab8050a7cf92f25c06a4553b8a349e81c6447be09e241bad192ecf31b`. Every
rule above holds for it: whole on the first step in, then 1.2 s cuts at 55%
from up to 0.2 s in by the depth, the tempo and the pitch as above.
`water_splash.ogg` still sounds a shot's splash (its first 0.45 s) and a
landing's or a fall's into the water (whole), and the footsteps where
`water_step.ogg` cannot be read.

`wade.wav`, **the project's own placeholder**, plays the same way only where
his cannot be read: 0.55 s of 44.1 kHz mono 16-bit PCM, made by
`tools/world-review/make_wade_placeholder.py` from seeded noise (a slosh of band-limited noise, the thump of a foot going
in, droplets falling back; peak 0.70, RMS 0.094). SHA-256
`86158477fe11d77f325439f712d8d3d2db8a70cad764ff4642a65810497f4083`.

## The metal props' falls, landings and crushes

**The owner's own, supplied 2026-10-29** for the city's metal props
coming down and the cars a foot blows up (item 15 of
`docs/REMAINING_TASKS.md`), in place of the archive's `MECDRLBZ`,
`MECBLDC1` and (where a car blows up) `MECSEXX2`. All 44.1 kHz mono
Vorbis, committed as delivered.

| File | Length | What | SHA-256 |
| --- | ---: | --- | --- |
| `metal_groan1.ogg` | 2.58 s | a groan, loudest at 1.24 s | `5aa94b632ba83466b595e81d18606629b99a3d92c63bbe8149ce2e4db93e9374` |
| `metal_groan2.ogg` | 3.95 s | a groan, loudest at 3.48 s | `50fefbe8a38316380e5767363e1955a9c9e7c1b4a4d7f9d933268c83ee379622` |
| `metal_groan3.ogg` | 3.29 s | a groan, loudest at 2.57 s | `02841467c8dd4057cd788a0e665cc65d0bd30c3a49b1282469597e16ee2fa4c1` |
| `metal_groan4.ogg` | 2.11 s | a groan, loudest at 1.18 s | `983ce72deddb6ee28fd25e3f62d27b87b1bba4534a2caef6c9d7f8e3d58b081a` |
| `metal_groan5.ogg` | 2.42 s | a groan, loudest at 1.98 s | `2d17457c87886ba5ba9f6a8593886355cf7ed83b9b0c790cd2b88c020a0854b3` |
| `metal_groan6.ogg` | 4.44 s | a groan, loudest at 1.60 s | `a749cc5c6a5d625425512c5f9131214708a9ea639350005e56c53e4b87e1591d` |
| `metal_groan7.ogg` | 2.16 s | a groan, loudest at 0.84 s | `aee542c81d1ac16de9463ef3f796139afe965cafaf21311e06a61e305086fb62` |
| `metal_hit1.ogg` | 1.18 s | a deep thump (83% under 120 Hz) | `4a33b9dcf51bf1eb88609bc5ceac8db7a3dab64ea43b595dae96e0ce1ee659a7` |
| `metal_hit2.ogg` | 0.43 s | a clank (half at 120 to 400 Hz) | `808c3e468e2b143a68a5cf2f1f2d32ba5fa61e5f221d9115fa9ed346a1dca1a1` |
| `crushed_explode1.ogg` | 2.70 s | a crush and a blast (83% under 120 Hz) | `4b27fccf627357677c7854f5a371327c1a36d9eebccb641cc0f85d399230a629` |

The groans are treble (their energy centred at 2.4 to 4.9 kHz, under 1%
below 400 Hz). How they play (`dressing::metal_fall` in the client): a
prop's fall plays one groan, the same prop always the same, stretched
0.8 to 1.6 at its pitch and started late or early so its loudest moment is
the tick the prop lands, cut there; then the two hits together (the second
at 0.8, the pair at 0.65 so it does not clip). A car or a van a foot blows
up plays `crushed_explode1.ogg`; every other crush keeps the archive's
`MECSEXX2`. Quiet (the owner: "should generally not be very loud in
gameplay"): a fall and landing at 0.25 up to 4 m tall, rising to 0.6 at
15 m, a street prop's at half a roof's; a crush at 0.3;
`MERCS_METAL_FALL_VOLUME` and `MERCS_CRUSH_VOLUME` scale them.

**From the cockpit** they are heard through the hull, the preview's "C"
the owner chose (previews in `<build-targets>\sounds-1029\preview-1`,
made by the session's `preview.py`): low-passed at 1.6 kHz (the shell's
one-pole, twice), a copy two octaves down under it (stretched to four
times at its pitch, every fourth sample, low-passed at 1.2 kHz), and a
ring of three damped combs (13.1, 19.7 and 27.3 ms) at 0.3 for 0.6 s,
scaled to full scale where the body takes it past (the crush). Made once as
a mission loads, on a thread of its own; the archive's three play until
then.

## The remade library: Kh0rnz's recordings (`remade/`)

**Provided by Kh0rnz for OpenMercs** (2026-11-14): 57 WAVs of autocannons
by size, Ultra and LB-X autocannons, a MechWarrior 2 set (Gauss, lasers,
PPC, missiles), five Mech explosions and the reactor's cold start, hot start
and shutdown, from a professional foley artist who made the sounds of
MechWarrior Living Legends. 44 of them are converted into `remade/` (mono
Ogg Vorbis, 44.1 kHz), in pools by weapon kind and size, with the manifest
`remade/library.json`; the rest are duplicates, 11,025 Hz copies of the
same takes, or waiting on the owner (ADR 0208 has the catalogue). His
checklist 23 kept one a pool. A second delivery (284 WAVs, 2026-12-09) gave
the weapons' pools of the owner's selections of 2026-12-10: 26 more files
(autocannons, Gauss, LRMs, SRMs, Arrow IV), cut where each shot goes quiet.

Under Enhanced with *Weapons, Mech deaths and the reactor* at REMADE (the
Options page's Presentation tab; `MERCS_AUDIO_LIBRARY=remade` for a run), a
weapon or event with a pool plays one of its samples, drawn so that none
repeats until the pool is spent, where the original's would have played,
placed and faded as the original's is. Classic plays the original's.
REMADE is Enhanced's default (checklist 23). See `remade/README.md`.
