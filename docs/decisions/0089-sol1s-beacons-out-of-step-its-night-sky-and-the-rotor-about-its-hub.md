# ADR 0089: sol1's beacons blink out of step, its sky is night, and a rotor's blades turn about its hub

- Status: **Built**, 2026-10-23, wave 5's E8; unflown. **Amended** the same
  day by E8b (the owner's answers to E8's questions; see *Amendment: E8b*
  at the end): Classic's sol1 sky the 8-bit build's black, sol4's beacons
  out of step, and the night read by the windscreens and the cockpit. The
  number is a placeholder until integration. **No `RULE` byte**: every rule here is
  drawing (a face task's clock for four faces, the sky a view draws, a rotor
  face's texture coordinates); nothing the simulation reads, no recording's
  replay, no save. Amends [ADR 0081](0081-sol1s-beacons-stronger-and-all-four-shown-the-billboard-glowing.md)
  (E7's beacons, whose strength 6 and 40 m pull stand) and
  [ADR 0064](0064-the-rotor-spins-down-and-the-world-s-class-2-faces.md)
  (V12's rotors).
- The owner's words (stage 10's questions, design review notes,
  "2026-10-22"): Q6, "Looking about right. I would prefer if the beacons
  were out of sync and that some blink slower than the others. it's a bit
  much right now. Also, the day sky through the hole in the ceiling seems
  off to me, are we sure that it wasn't a night sky in the original? I
  suspect it might have been. Even if it wasn't I think a night sky would be
  better for this scene so we might change it anyway."; Q16, "I also noticed
  that the rescue helicopter's helicopter blades are not quite centrally
  aligned in classic and enhanced and so their rotations are a bit wonky, we
  may want to fix that."

## 1. The beacons out of step (Enhanced)

### What both builds do (read)

sol1's four beacons are four face tasks, one in each of `SOL1ARE1` to
`SOL1ARE4` (on nodes 6, 1, 2 and 0), each rewriting its node's one face. All
four carry the same text, `0` eight times then `63` eight times, at the same
interval, 3 ticks (both archives; sol4's three the same). Both builds tick a
type 1 task from the mission clock passed to it: `k = (clock / interval) mod
frames`, then face `i` takes frame `(k + i) mod frames` (16-bit
`0x1000E113`-`0x1000E11A`; 8-bit `0x100098BF`-`0x100098DC`, the clock at
`[esp + 0x1c]`). A beacon is face 0 of its node, so all four read the same
frame on every tick: **they blink together**, 24 ticks dark and 24 lit, 3.8
times a second, in both builds and in this client (E6's halo and light
follow the same word).

### Decision

Under Enhanced (where the arena glows, `crate::arena_glow::wanted`), sol1's
four beacon tasks are retimed at load (`Arena::retime_beacons`,
`mercs_app::face_tasks::FaceTasks::retime`): each its own interval and a
phase added to the clock it reads, so the face, its halo and its red light
all follow the new timing (they all read the task's word).

| Beacon (face order) | Interval (ticks a step) | Period | Blinks a second | Phase (ticks) |
| --- | ---: | ---: | ---: | ---: |
| `SOL1ARE1` #6 | 3 (the original's) | 48 | 3.8 | 0 |
| `SOL1ARE2` #1 | 5 | 80 | 2.3 | 29 |
| `SOL1ARE3` #2 | 4 | 64 | 2.8 | 13 |
| `SOL1ARE4` #0 | 7 | 112 | 1.6 | 47 |

So one keeps the original's pace and three are slower, none starts with
another, and the four drift through each other rather than flash together:
the arena's beacons change state 21 times a second between them against 30,
and never all at once on a tick unless their slow cycles happen to meet.
Each still spends half its time lit, at full strength, switching without
easing (E7's rule). sol4's three beacons keep the original's blink (the
owner spoke of sol1; asked).

`MERCS_ARENA_BEACON_BLINK=together` gives the original's blink back (the
control, E7's picture); a list of intervals (`3,5,4,7`) sets each beacon's
pace for a trial. Classic keeps the original's.

## 2. sol1's sky through the roof's opening

### What the two originals draw (read)

They differ:

- **The 16-bit build draws a day sky.** Its frame is filled first in the
  mission's `SKYGND.PAR` `sky` (`0x10004DBA`, called from `0x100473C5`); for
  `sol1` that is `64,64,255`. Its dome (`tl1skydm`) draws over the fill what
  sol1's registry binds: the cloud sheet `MCC1CLOU` on `0x18C`, scrolling at
  `skyAnim=.01,.05`, and the star flare `MCC1SUN` on `0x17D`; the ring
  (`0x15D`, `0x16C`, `0x16D`, `0x18D`) and the moon panel (`0x17C`) bind
  nothing (backdrop,
  missing sky images). Its
  key light is `255,255,200` from above, its ambient `30,30,35`. Nothing in
  `sol1`'s record or the 16-bit build reads a night flag (there is none,
  scene-authored lighting).
- **The 8-bit build draws black.** It has no dome. Its sky is a flat fill
  above a horizon line (`0x1003E1F0`, called from `0x100140EB`, `0x10024602`
  and `0x100381EF`) in the palette entry `[0x1006EA34]`
  (read at `0x1003E324`), which is `0x60` in the image as loaded; its only
  writer is the `SKYM` chunk's arm (`0x10064478`), and no resource of either
  archive carries a `SKYM` chunk. sol1's palette group (`S10NPAL1`) names
  `SOL10NDA` in all twelve of the day clock's slots (the day, dusk and night
  states), and `SOL10NDA`'s entries 96 to 111 are all `0,0,0`. So **the
  8-bit build's sky over sol1 is black at every hour**, as it is for sol3
  (`SOL20NDA`) and sol4 (`TRA30NNI`). Day maps' palettes put a sky blue
  there (`BROW0NDA`'s entry 96 is `0,28,188`, `CITY0NDA`'s `84,120,136`).
- **Period screenshots**: none of a Solaris arena in the galleries that
  serve images (abandonwaredos's seven, rawg's nine); no second source.

So the owner's memory of a night sky is the 8-bit build's, as with the
topple and the smoke plumes before
(`two-simulation-builds.md`). This client's backdrop follows the 16-bit
build's in both presets, so ours is the 16-bit build's day.

### Decision

**Enhanced draws a night sky over sol1** (a departure, the owner's "a night
sky would be better for this scene"; the 8-bit build's sky is black there
too): the original's dome is set aside and the device draws, where the frame
is left clear, the night fill sol3 authors (`0,0,15`) and S10's starfield
over it (`hardware::sky_stars`: stable stars, no shimmer, a faint band).
The cloud sheet and the sun are not drawn. Built as a remade sky with every
dome face replaced (`sky_remade::arena`, `RemadeSky::night`), so the device
declines it under Classic's look and the nearest fetch and the caller draws
the original's dome then.

**The arena's light is unchanged**: the mission's lights (`wa`, `wb`, the
ambient), the cockpit's daylight and the Mechs' windscreens (which take the
cloud sheet flattened on the mission's `sky`) still read the mission's own
record; only the sky seen through the opening is night. The night sky has no
light of its own in this build. Classic keeps the 16-bit build's day dome;
**whether Classic takes the 8-bit build's black is put to the owner**.

`MERCS_ARENA_SKY=day` draws the original's dome under Enhanced (the
control); `MERCS_ARENA_SKY_STARS=<density>|off` scales the stars or leaves
the fill alone. `MERCS_SKY_ARENAS=modern` (S9's control) still draws the
modern sky instead.

## 3. A rotor's blades about its hub (both presets)

### Which craft, and what is off (measured)

The rescue helicopter is `S_1AHUEY`, the tandem craft bet4 flies in on a
path task (`BET4ARE2` #1; wol1's `WOL1ARE5` #1 is the same craft); the
owner's Classic flight was bet4. `AIRCRFTA`, the actors' helicopter on bet1,
bet2, bet5, iva2, iva4 and sur1 (his Enhanced bet2 and bet5 flights), has
the same disc. Measured from both archives (identical):

- **The geometry is centred.** `AIRCRFTA`'s rotor part (`AA1BLADE` to
  `AA4BLADE`, one disc at every detail level, the same corners and texels)
  is a seven-sided disc of radius 2,451 about its part's origin (centroid
  `(0, 1, 0.2)`); `S_1AHUEY`'s two discs are the same heptagon about
  `(0, 913, 1853)` and `(0, 1086, -1130)`. The corners' mean, which both
  this client's spins take as the hub (`rotor::rotor_faces`,
  `class2_world::hub_and_axis`), is within 0.2 units of each centroid.
- **The texture is not.** A disc maps one 64-texel image across it, about
  76 units a texel. Fitted through its corners, `AA1BLADE`'s hub falls on
  texel `(31.14, 32.71)`. `S_1AHUEY`'s discs carry the very same texels
  moved by `(189, 189)`: three texels short of three whole repeats (192), so
  where the image wraps its hub falls on `(28.14, 29.71)`.
- **The blur's own centre** (`A9HELE01`-`09`, the same in both archives) is
  at `(31.6, 32.5)` on average (opacity centroids; each frame between 31.2
  and 31.8 across and 32.0 and 33.0 down).
- **Where the blur lands**: the 8-bit build hands its rasteriser the
  authored texels with the image's masks (`0x10001228`-`0x10001244`, `w - 1`
  and `h - 1`), so its blur wraps: on `S_1AHUEY` the blur's centre stands
  `(3.5, 2.8)` texels, about 3.4 m, off the hub. This client draws a keyed
  image through the 16-bit normaliser (`u / w`, `v` less the polygon's least
  `v` over `h`), which takes the `v` offset away: its Classic blur stands
  3.5 texels (2.65 m) off `S_1AHUEY`'s hub, and 0.5 texel off `AIRCRFTA`'s.
- **Enhanced's spun blades** are drawn centred in their image, at texel 32:
  on `S_1AHUEY` 3.9 texels (about 3 m) from the hub, on `AIRCRFTA` 1.1
  texels (0.85 m). The spin turns the face about the hub, so the blades'
  centre orbits the hub at that radius twice a second: the wonky turn.

So the cause is the model's own texture coordinates (and, on `S_1AHUEY`, an
offset that is no whole number of repeats), not the pivot: **a correction**,
in both presets by the owner's words.

### Decision

At load, each rotor disc's faces (an actor's, `rotor::Rotors::bind`; the
world's, `class2_world::WorldClass2::bind`) have their texels moved so the
hub falls on the centre of what the look draws there
(`rotor::centre_texels`): the blur's own centre, measured from the frames
the mission binds, for the flipbook and the remade blur; the image's middle
(32, 32) for the spun blades. The texels keep their pattern; only `v` is
scaled about the hub, by under 3 %, so that the polygon's least `v` stays 0
and the normaliser's rebase leaves the hub where it is put. The spin's pivot
is unchanged.

`MERCS_ROTOR_CENTRE=authored` keeps the authored texels (the control, the
picture before).

## Consequences

- sol1's beacons flash out of step, three of them slower; the arena reads
  less busy. sol4's do not change.
- From sol1's floor the opening shows a dark night sky with stars, under
  Enhanced; Classic's is the 16-bit build's day.
- The rescue helicopter's and the gunships' blurs sit on their masts in both
  presets, and Enhanced's blades turn about their hubs.
- Cost (counted): the night sky is one full-screen far-depth pass for the
  fill and one for the stars a view, in place of the dome's two faces; the
  beacons and the rotors change no draw count.
- No simulation change: the replays, the soak and the fights are untouched.

## Amendment: E8b, 2026-10-23

The owner's answers to E8's questions (design review notes, *E8's
questions*): "1. 8-bit build's black sky. 2. Fine as they are. 3. Looks good
in the gif. I'll confirm when I fly it. 4. Probably yes. 5. Yes, dim those
too." The stars and the paces stay (2, 3). No `RULE` byte: all drawing.

### 4. Classic's sol1 sky, the 8-bit build's (a correction)

**What the 8-bit build lights sol1 with (read first).** Its `SKYGND.PAR`
parser (`0x1003D768`, format at `0x1007D744`) reads `mission`,
`globalintensity`, `tile_ground`, `grounddelta`, `ground_max`,
`shadowtable` and `gclip`: no `amb`, `wa` or `wb`. The 8-bit build's own
`SKYGND.PAR` (beside its `MERCSW.DLL` on the install media) gives `sol1`
`globalintensity=40`, the value of its generic `day` record (`night` is 50,
`nightfog` 30), so the setting is not what makes a map night. The per-face
shade `0x10021F60` starts each face's level at 0 and adds the fixed
direction's signed cosine times that intensity over 128 (clamped to `0..128`
by `0x10021CA0` into `0x10076994`), where positive, then each dynamic light;
the level then reads the palette's shade ramps. Night comes from the
palette, and sol1's palette group `S10NPAL1` names `SOL10NDA`, a day
palette (the `..DA` family; night palettes are `..NI`, as sol4's
`TRA30NNI`), in all twelve slots of the day clock. **So the 8-bit build
lights sol1 as a day map.** Its light differs from the 16-bit build's only
in the law (a scalar per-face level through the palette's ramps, against
RGB `amb=30,30,35`, `wa=255,255,200`, `wb=155,155,155`), as on every map,
and D7 chose the 16-bit build's authored light for both presets
(scene-authored lighting).
**Classic keeps its light**; only the sky changes.

**Decision.** Under Classic's look, sol1 draws the 8-bit build's sky: black
above the horizon, no dome (no cloud sheet, no sun), no stars
(`sky_remade::arena::black_of`). No device draws it: the dome's faces are
set aside (`RemadeSky::night` with `black`, the black arm of
`sky_remade::drawn`, on the software and hardware devices alike) and the
frame's fill is black. A correction, the owner's words, so it is Classic's
default; `MERCS_ARENA_SKY=day` draws the 16-bit build's day dome again in
either preset (the control; Enhanced's day dome as before).

### 5. sol4's beacons out of step (Enhanced)

**Read.** sol4's three beacon tasks, in `SOL4ARE2` to `SOL4ARE4` (nodes 1, 2
and 0), are the very tasks of `SOL1ARE2` to `SOL1ARE4`: type 1, interval 3,
`0` eight times then `63` eight times, in both archives. So they blink
together at 3.8 a second, as sol1's did.

**Decision.** sol4's three are retimed as sol1's four
(`arena_glow::APART_RESOURCES` now names `SOL4ARE` too): in face order
(faces 517, 524 and 525 on the wave's world, `SOL4ARE2`, `SOL4ARE3`,
`SOL4ARE4`) every 3, 5 and 4 ticks a step from +0, +29 and +13, the first
three entries of sol1's tables, so one keeps the original's pace and two are
slower (2.3 and 2.8 a second), none starting with another.
`MERCS_ARENA_BEACON_APART=sol1` leaves sol4's in step (E8's, the control);
`MERCS_ARENA_BEACON_BLINK=together` puts both arenas back in step.

### 6. What reads the night (Enhanced's night and Classic's black)

**Where the day was read (found).** The night sky of section 2 changed only
the sky a view draws. Three other readers took the mission's authored
`background` (`64,64,255`), all at load in `main.rs`'s mission build:
the **windscreens** (every Mech's `WINSH` faces, repointed to the cloud
sheet flattened onto `background`, and the remade Mechs' glass, which
reflects that image and the sky colour from `remake_mission::Sources`);
the **remade cockpit's daylight** (`hardware::interior::outside_level`, the
brighter of the sky's luminance and the fog's against `tra1scn1`'s sheet,
read from the same `Sources`; and, under authored scene lights, the
interior's fixed light, which is the mission's `amb`, `wa` and `wb` and is
not scaled by the outside level at all); and the **frame's fill**
(`Client::background`, which a pane's view and the map mode clear to and
draw the dome over).

**Decision** (`sky_remade::arena::SkyLight`): under the night (Enhanced's
`0,0,15` with stars) or the 8-bit build's black (Classic):
- the frame's fill is the night's, and a pane's view (the target pane, the
  ordnance view) sets the dome aside too (`RemadeSky::sets_dome_aside`);
- every windscreen reflects the night's fill: the `WINSH` faces' image is
  the fill alone, at the sheet's size (the night has no clouds), and the
  remade Mechs' glass reads the fill as its sky and its sheet;
- the remade cockpit's daylight goes by the night sky alone, not the fog:
  sol1's fog is `255,0,0`, whose luminance alone held the level at its full
  1 (0.003 under Enhanced's fill, 0 under Classic's black);
- and the cockpit takes **the night arena's authored light** (sol3's
  `amb=0,0,0`, `wa=55,55,0`, `wb=10,10,10`, read from `SKYGND.PAR` at load)
  in place of sol1's day (`hardware::interior::Light::scene`). sol3 is the
  arena the game itself authors under this night fill; no number of this
  project's own is used.

The arena's own light, the Mechs' and the world's, is unchanged (sections 2
and 4). **The mission's point lights still reach the cockpit as before**,
the beacons' red light among them: the interior takes them by their boxes
and shadow tiles, unscaled by the outside level. Measured on the owner's
sol1 flight replayed to tick 3640, about 51 m from the lit `SOL1ARE1`
beacon: the beacons' light (default against `MERCS_ARENA_BEACON=0.001`)
moves 48,321 px of the cockpit below row 720 under E8b, against 46,917 at
the base, its red mean +2.30 against +2.13.

`MERCS_ARENA_SKY_LIGHT=day` leaves the windscreens, the cockpit, the fill
and a pane on the authored day sky (E8's, the control under Enhanced; under
Classic the black fill stays, it being the sky).

### Consequences (E8b)

- Classic's sol1 looks up into black, as the 8-bit build's did; the dome is
  no longer drawn there (two faces fewer a view).
- sol4's three beacons blink out of step under Enhanced.
- On sol1 the Mechs' windscreens show the night, and the remade cockpit is
  darker and lit by its own lamps, the instruments and the beacons' and
  beams' red light.
- No new pass and no new draw: a load-time image and two uniforms' values.
