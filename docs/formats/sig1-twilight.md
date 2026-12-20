# sig1's hour: what the original's files say

Read 2026-12-20 (item 88), both Titanium archives and both `SKYGND.PAR` files. This project flies SIG1CAM1
(`sig1scn1`) by day in both presets, as the 16-bit build draws it. Every other original file places it at dawn.
Nothing here changes a default. `MERCS_SIG1_TWILIGHT` draws three proposed twilights in Enhanced only, for the
owner to judge (`mercs_app::environment::SIG1_TWILIGHTS`).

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

By day under the 16-bit record, in both presets. The three proposals of item 88 and the source of each
number are listed at `SIG1_TWILIGHTS`. `palette` takes the numbers closest to the dusk palette. `sunrise`
puts the sun 6 degrees up at sig1's own azimuth. `predawn` puts it 4 degrees below the horizon, so only its
glow shows. None of them is a night by the rule the windows, the stars and the moon read (`reads_night`).

The key light's azimuth comes from sig1's own `wa`. Enhanced's sky reports it as 90 degrees. In a self-test
of `sunrise` the sun's disc stands under the HUD compass's 255 to 260, west-southwest. So the "sunrise" sun
stands where sig1's day sun stands, which by the compass is not the east.
