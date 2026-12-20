# sig1's hour: what the original's files say

Read 2026-12-20 (item 88), both Titanium archives and both `SKYGND.PAR` files. The 16-bit build draws SIG1CAM1
(`sig1scn1`) by day; every other original file places it at dawn. Since 21 December (ADR 0306, its last
section) this project flies it before dawn in Enhanced, under `predawn-stars`: its sun 4 degrees under the
west horizon on sig1's own bearing, stars fading toward a glowing band in the twilight sky state (ADR 0307).
From 20 December until then it flew at `sunrise`, which stays selectable by name. Classic draws it by day, as
the 16-bit build does. `MERCS_SIG1_TWILIGHT=off` is the day in Enhanced too; the other proposals are drawn by
name (`mercs_app::environment::SIG1_TWILIGHTS`).

## The files

| Source | What it says |
| --- | --- |
| `sig1plt1`'s `INIT`, both archives | start phase 0, which the day clock turns into a 05:00 start (stage 0, palette slot 4; see [palette.md](palette.md), *The base slot and the day clock*, and its correction of 2026-12-20). The day is 1,000,000 seconds long, so the stage does not change during a mission |
| `sig1scn1`'s `PALG`, both archives | `br0npal1`, slots `4 4 4 4 5 5 5 5 6 6 6 6`: slot 0 `BROW0NDA` (day), slot 4 `BROW0NDU` (dusk and dawn), slot 8 `BROW0NNI` (night). rog1 and mcc2 use the same group |
| The 8-bit build's `SKYGND.PAR` (15 September 1996) | `sig1` has its `dawn` template's numbers word for word: `globalintensity=70 grounddelta=70 shadowtable=7 gclip=5000,40000,50000`. Its `day` template is `40, 40, 7, 2500,20000,50000`. It authors no light, fog or sky colour, and its parser reads none (ADR 0089, section 4) |
| The 16-bit build's `SKYGND.PAR` | the record that sig2 to sig5 share: `amb=50,50,20 wa=255,255,200,D,-1,-1,0 wb=100,100,50,D,1,1,0 fog=250,200,150 density=8000,0,128000 sky=64,64,255`. A day's light. The file has no twilight record |
| The briefing `SIG1BRF1` | "Terrain: Mesa Desert", "Time: Pre-Dawn", "Mean Temperature: 10 Celsius" |

In the 16-bit build the start hour changes nothing that is drawn. The world's faces are lit by the
`SKYGND.PAR` record and read a palette filled once from slot 0 (item 74's read; see palette.md). The 8-bit
build draws the whole frame through the base palette, so it would show sig1 through `BROW0NDU`.

## What the dusk palette holds

All three tables differ between the archives only in entries 128 to 191. The figures below are the 8-bit
archive's, the build that draws through them, at 6 bits a channel times 255/63.

- **The sky.** Entry 96, the 8-bit build's fill above the horizon (ADR 0089, section 4), is `0,28,190` by day,
  `20,49,81` at dusk and dawn, and `0,0,0` at night. Entries 96 to 127 form one ramp. By day it runs from deep
  blue to pale blue (`150,170,182`). At dusk it runs from slate through grey-violet to orange (`162,97,28` at
  entry 127). No 8-bit image draws from this ramp except the fog and flash cards (`A9FGWF*`, `A9FGJF*`).
- **The ramps against the day's**, mean RGB at dusk over day: entries 48 to 63 (the mountains in sig1's ring)
  `0.54, 0.58, 0.59`; 128 to 143 `0.67, 0.62, 0.47`; 160 to 175 `0.67, 0.60, 0.43`; 192 to 207 `0.59, 0.33,
  0.31`. Entries 0 to 47 and 240 to 255 (the HUD's and the effects') are the same in all three tables.
- **On sig1's own images.** The 8-bit archive names its images otherwise (`A9...`), and which of them it binds
  for sig1 was not read. So each texel of the 16-bit images was taken to its nearest `BROW0NDA` entry
  (this project's approximation; mean error 22 to 38 of 255, 97 on the cloud sheet) and read through
  `BROW0NDU`. The ground `SIG1GROU` keeps `0.689, 0.657, 0.609` of its colour, the cliff `SIG1CLIF`
  `0.668, 0.688, 0.627`, the ring `SIG1MNT*` `0.80 to 0.98` in red and green and `0.49 to 0.74` in blue,
  and the cloud sheet `SIG1CLOU` `0.600, 0.444, 0.258`. The dawn darkens the ground by about a third
  and warms it, takes the blue out of the distant range, and turns the clouds orange-brown.
- **The night table** keeps the world's ramps at their day colours and blackens the sky ramp. On this group
  the night is a black sky, not a dark ground.

The 8-bit `dawn` template raises the fixed light's intensity from the day's 40 to 70 out of 128. In that
build this is a per-face level through the palette's ramps (ADR 0089, section 4), not a colour, and it moves
no light. So the light's direction is the same at dawn as by day.

## What this project draws

Enhanced draws `predawn-stars` by default (ADR 0306, the owner's choice of 21 December; `sunrise` before it).
Classic draws the day under the 16-bit record, whatever the lever. The proposals and the source of each
number are listed at `SIG1_TWILIGHTS`, the default first:

| Lever word | What |
| --- | --- |
| unset, `on`, `twilight`, `predawn-stars` | the default since 21 December: `predawn` in the **twilight sky state** (ADR 0307, `twilight=1,1`): the sun 4 degrees under the horizon at sig1's own azimuth, in the **west** (270 on the HUD's compass); stars fading toward a glowing west horizon; cool blue light |
| `sunrise`, `sunrise-west` | the default from 20 to 21 December, item 88's `sunrise` word for word: the sun 6 degrees up at sig1's own azimuth, in the west, warm; sig1's own fill direction; the dusk palette's sky. `sunrise-west` is the name it had while an east sun was tried |
| `sunrise-east` | the default with its sun turned to the **east** (90 on the HUD's compass) and its fill turned with it; every colour the default's |
| `sunrise-east-lit` | `sunrise-east` with its ambient and fill doubled (`amb=80,80,110 wb=120,120,160`), so the shadowed ground and the player's Mech read |
| `palette` | the numbers closest to the dusk palette; the sun where sig1's own stands |
| `predawn` | the sun 4 degrees below the horizon at sig1's own azimuth (west), so only its glow shows; drawn by the day's sky, which has no stars and whose glow the horizon's fog covers |
| `predawn-glow` | the same with fewer stars and a stronger glow (`twilight=0.6,1.8`) |
| `predawn-deep` | `predawn-stars` with its sun 8 degrees under the west horizon: the state's rule takes the sky nearer the night |
| `predawn-stars-east` | `predawn-stars` with its key light and fill turned half a circle: the glow in the east, behind the player |
| `off`, `day` | the day under the 16-bit record, as flown before |

None of them is a night by the rule the windows, the stars and the moon read (`reads_night`). The four
`predawn-*` words carry the record key `twilight=<stars>,<glow>`, which asks Enhanced's sky for its third state
(ADR 0307): the zenith, the stars and the sun's light follow the sun's depth, and the glow on the sun's side is
carried through the horizon's fog. No moon, and the lit windows keep the night rule. `predawn-stars` is the
default, so sig1 in Enhanced is the state's one default user; no shipped record carries the key. The state
changes the sky, not the world's light: under it the near ground and the player's own Mech are lit by
`predawn`'s cool light, as dark as under `predawn` itself (ADR 0306 gives the figures).

**Bearings.** The HUD's compass counts clockwise from north, with north `+z` and east `-x`. A light's vector
is the way it travels. sig1's own `wa=...,D,-1,-1,0` is a sun at **270 (west)**, 45 degrees up. Enhanced's
sky log prints its azimuth as `atan2(x, z)` of the way toward the sun, 90, which is the compass's 270. Item 88
read the sun's disc off the HUD's tape as 255 to 260, but the tape and the view have different scales: the disc
stood at 270. `sunrise`'s light travels `-1,-0.105,0`, from 270; the
default's, `predawn-stars`', travels `-1,0.07,0`, from 270 and 4 degrees under the horizon. `sunrise-east`'s travels `1,-0.105,0`; the
sky logs it as azimuth -90, which is the compass's 90.

**From the start** (`mercs-app/tests/integration/sig1_bearings.rs`, an instrument): the player starts at
(-846 m, 852 m) facing 220. Nav Alpha (225, 918 m), the Pirate Panther (216, 1,456 m), the Catapult and Orion
(201, 2.15 km), two Clan lances (255 at 1.5 km, 277 at 2.4 km) and Nav Beta (263, 2.6 km) all lie between
south-west and west. `sunrise`'s sun stands 50 degrees to his right, ahead of him: he walks toward it and
sees its disc on the mesas, whose shaded sides face him. The default's, `predawn-stars`', stands on the same
bearing under the horizon: he walks toward its glow, which rises behind the mesas ahead. By the compass that is where a sun sets; the owner
chose it over the east on seeing both. `sunrise-east`'s sun stands 130 degrees to his left, behind him: he
sees the mesas' sunlit east faces ahead, his own shadow falls ahead of him, and from the ground at the start
its disc is hidden behind the mesas to the east.

`predawn`'s glow and `palette`'s sun stand at sig1's own azimuth too, in the west.
