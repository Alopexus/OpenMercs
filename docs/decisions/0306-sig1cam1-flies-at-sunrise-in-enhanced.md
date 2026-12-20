# ADR 0306: SIG1CAM1 flies at sunrise in Enhanced

Status: built, unflown (2026-12-20); **the default changed on 2026-12-21** to the pre-dawn with stars
(the last section, *21 December: the default is `predawn-stars`*); the text above it is the record of 20
December, kept. **A departure in Enhanced only**, on the owner's decisions of 20 December
2026. Shown item 88's three proposed twilights for SIG1CAM1, he answered "Adopt sunrise". Of its sun, which
stood in the west, he first answered "Move it to the east". Shown the sunrise with its sun in the west and
with it moved to the east, he answered "Back to the west sun", and of the east sun's hidden disc, "Leave it
as it is". Classic is untouched. Drawing only: no `RULE` version, and no save, protocol or recording change.
The simulation reads none of it: its fingerprint is the same at sunrise and by day (below).

## What the original's files say of sig1's hour

The full read is in [sig1-twilight.md](../formats/sig1-twilight.md). In short:

- `sig1plt1`'s `INIT` authors start phase 0 in both Titanium archives. The day clock turns that into a 05:00
  start: stage 0, palette slot 4, `BROW0NDU`, the dusk-and-dawn table. The day lasts 1,000,000 seconds, so the
  stage does not change during a mission.
- The 8-bit build's `SKYGND.PAR` gives `sig1` its `dawn` template's numbers word for word. The briefing
  `SIG1BRF1` says "Time: Pre-Dawn".
- The 16-bit build's `SKYGND.PAR` gives sig1 a day's light (`amb=50,50,20 wa=255,255,200,D,-1,-1,0
  wb=100,100,50,D,1,1,0`) and has no twilight record. In that build the start hour changes nothing that is
  drawn. This project flew sig1 by day in both presets until now.

So every original file except the 16-bit `SKYGND.PAR` places SIG1CAM1 at dawn. No 16-bit record exists for
it, so the look is this project's.

## Where the sun stands, measured

The compass is the HUD's: degrees clockwise of north, north `+z`, east `-x`. A light's vector is the way it
travels, and its source stands against it. These figures come from
`mercs-app/tests/integration/sig1_bearings.rs`, an instrument.

- **sig1's own sun** stands at **270 (west), 45 degrees up**. Its fill stands against it, at 90, 45 degrees
  below the horizon. The sunrise keeps that azimuth at 6 degrees up. The "255 to 260" first read off the
  HUD's tape was 270: the tape and the view have different scales.
- **The player** (Timber Wolf, `tbr00std`) starts at (-846 m, 852 m) facing **220** (south-west). Everything
  the mission sends him to lies between south-west and west:

  | What | Bearing from the start | Distance |
  | --- | --- | --- |
  | Nav Alpha | 225 | 918 m |
  | Pirate Panther, the first target | 216 | 1,456 m |
  | Pirate Catapult and Orion | 201, 202 | 2,141 to 2,160 m |
  | Three Clan Mechs (Nova, Stormcrow, Summoner) | 255 | 1,470 to 1,543 m |
  | Three Clan Mechs (Timber Wolf, Hellbringer, Gargoyle) | 277 | 2,337 to 2,412 m |
  | Nav Beta | 263 | 2,592 m |
  | Two DropShips | 225 | 6.9 to 7.0 km |

- **The west sun** stands 50 degrees to the right of his start heading, ahead of him. He walks toward it for
  the whole mission and sees its disc low over the mesas, whose shaded sides face him. By the compass that is
  where a sun sets, not where it rises; the owner accepted that on seeing both.
- **An east sun** (the lever's `sunrise-east`, shown and declined) stands at 90, 130 degrees to the left of
  his start heading: behind him, over his left shoulder. Under it he walks away from the sun, the mesa faces
  turned toward him are the lit ones and his shadow falls ahead. From the ground at the start its disc is
  hidden behind the mesas to the east, so it shows its glow and its light but not the disc.

## The rule

1. **The record** (`mercs_app::environment::SIG1_TWILIGHTS`, `sunrise`): item 88's `sunrise` word for word.
   `amb=40,40,55 wa=255,153,44,D,-1,-0.105,0 wb=60,60,80,D,1,1,0 fog=150,89,39 density=8000,0,128000
   sky=20,49,81 skyAnim=.01,.05`. The key light stands at 270 and 6 degrees up, on sig1's own bearing. The
   fill is sig1's own direction: at 90, 45 degrees below the horizon, against the sun. sig1's ground keys
   stay its own.
2. **What is the original's in it, and what is ours.** The original's: the sky fill `20,49,81` (`BROW0NDU`
   entry 96); the key light's colour, the dusk ramp's bright end `162,97,28` raised to full; the haze, sig1's
   own fog times the cloud sheet's dusk ratio; the fog's density, and the key and fill lights' directions,
   sig1's own. This project's: the 6 degrees, and the cool ambient and fill.
3. **Default, Enhanced only.** With the lever unset, Enhanced flies `sig1scn1` under `sunrise`. Classic draws
   it by day, as the original's 16-bit build does, whatever the lever, and says so in the log. No dome is
   lent, because no shipped scene has a twilight dome. The row in `BORROWED_LOOKS` is `by_default: true`.
4. **The lever** `MERCS_SIG1_TWILIGHT`:
   - unset, `on`, `twilight` or `sunrise`: the default, the sun in the west;
   - `sunrise-west`: a second name for the default, the name it had while the east sun was tried;
   - `off` or `day`: the day as flown before;
   - `sunrise-east`: the default with its sun turned half a circle, to 90 and 6 degrees up, and its fill
     turned with it (at 270, 45 degrees below), every colour the default's:
     `wa=255,153,44,D,1,-0.105,0 wb=60,60,80,D,-1,1,0`;
   - `sunrise-east-lit`: `sunrise-east` with its ambient and fill doubled (`amb=80,80,110 wb=120,120,160`);
   - `palette` and `predawn`: item 88's other two proposals, unchanged.

## What it looks like

These are self-tests of `sig1scn1` in Enhanced at 5, 40 and 75 s, seat and chase, with the reviewed package's
remade world and plants on.

- **The default**: at 40 s, facing 251 toward the Clan Mechs, the sun's disc stands low on the mesas ahead in
  an orange horizon, under cream clouds; the foreground is dark.
- **`sunrise-east`**, for the record: at 40 s the mesas ahead are lit orange on the faces turned toward him,
  under a slate sky, and his Mech's long shadow falls ahead of him. The near ground is very dark: mean RGB
  above the dash about 30,19,15 at 5 s and 53,28,16 at 40 s, against 132,84,35 by day; under
  `sunrise-east-lit` about 51,32,24 and 73,41,25.

## Proved

- The simulation's fingerprint at 75 s is the same for every variant and by day: Enhanced `0xade1f0d4a8c4037d`
  and Classic `0xacbae2d1c5bfe7f1`.
- With the lever unset, Enhanced's frames of sig1, seat and chase, equal item 88's `sunrise` frames pixel for
  pixel, and so do `sunrise-west`'s; `sunrise-east` and `sunrise-east-lit` equal the east frames shown to the
  owner.
- `MERCS_SIG1_TWILIGHT=off` equals the build before in Enhanced. Classic's frames of sig1 equal the build
  before, the lever unset and set. rog1 and out4 are unchanged in both presets.

## To put it back

`MERCS_SIG1_TWILIGHT=off`. To make the day the default again, set `by_default: false` on
`environment::SIG1_TWILIGHT`.

## 21 December: the default is `predawn-stars`

**The owner's third choice for sig1.** First "Adopt sunrise" (item 88's proposals), then, shown its sun in the
west and in the east, "Back to the west sun" (above). Then [ADR 0307](0307-a-twilight-sky-state-for-enhanced.md)
built a twilight sky state, stars fading toward a glowing horizon, and showed it on sig1 under four new words.
Shown those sheets, he answered: "Use predawn-stars for sig1's default in Enhanced".

1. **The record** is item 97's `predawn-stars` word for word: item 88's `predawn` (`amb=45,50,70
   wa=255,140,70,D,-1,0.07,0 wb=40,45,70,D,1,1,0 fog=90,85,110 density=8000,0,128000 sky=10,20,45
   skyAnim=.01,.05`) with the twilight key `twilight=1,1`. The key light stands at 270, sig1's own bearing,
   4 degrees under the horizon; the fill is sig1's own direction. sig1's ground keys stay its own.
2. **How.** `predawn-stars` is now the first entry of `SIG1_TWILIGHTS`, and the row's default is that first
   entry (`SIG1_TWILIGHT.record` is `SIG1_TWILIGHTS[0].name`), as before. No word is a special case.
3. **The lever** `MERCS_SIG1_TWILIGHT`:
   - unset, `on`, `twilight` or `predawn-stars`: the default, the pre-dawn with stars;
   - `sunrise`, and `sunrise-west`, its second name: the sunrise that was the default from 20 December,
     its record unchanged;
   - `off` or `day`: the day as flown before;
   - `sunrise-east`, `sunrise-east-lit`, `palette`, `predawn`, `predawn-glow`, `predawn-deep`,
     `predawn-stars-east`: unchanged.
4. **Classic** is untouched: it draws the 16-bit build's day whatever the word, and lays nothing, so its sky
   never asks for the twilight state.

### How dark it is

The twilight state changes the sky, not the world's light: the ground and the Mechs are lit by `predawn`'s
cool ambient and fill and a sun under the horizon. Measured on self-tests of `sig1scn1` in Enhanced (the
reviewed package's world, plants on), 960 by 600, sRGB means:

| | 5 s | 40 s | 75 s |
| --- | --- | --- | --- |
| Near ground above the dash, seat (`predawn-stars`) | 28, 20, 20 | 31, 23, 20 | 28, 20, 18 |
| the same, `sunrise` | 37, 21, 18 | 29, 20, 17 | 32, 19, 15 |
| the same, by day | 111, 70, 33 | 98, 64, 30 | 114, 72, 33 |
| The player's Mech from outside, its torso (`predawn-stars`) | 16, 17, 25 | 17, 21, 35 | 15, 18, 28 |
| the same, `sunrise` | 63, 45, 30 | 21, 22, 32 | 35, 30, 30 |
| the same, by day | 69, 66, 47 | 31, 32, 19 | 40, 40, 28 |

The near ground's relative luminance is 0.008 to 0.010, an eighth to a ninth of the day's (0.067 to 0.087),
and close to `sunrise`'s (0.008 to 0.013). Contrast ratios below are WCAG's, `(L1 + 0.05) / (L2 + 0.05)`. The
player's Mech is at the ground's own luminance under `predawn-stars` (1.03 to 1.05:1 against the ground beside
it in the chase view; by day 1.2 to 2.3:1): it is told from the ground by its blue against the ground's
brown, not by its brightness.

The HUD stands out more than by day. The target bracket's red against the ground behind it: 3.4 to 3.6:1
(by day 1.0 to 1.2:1, where only its hue separates it from the orange ground); the range readout under the
bracket 6.0 to 6.5:1 (by day 1.8 to 2.8:1); the pitch ladder over the ground 5.3:1 (by day 2.6:1).

A targeted Mech at the first engagement's range was not measured: in the self-test's 75 seconds and from
fixed cameras 1,456, 750, 450, 300 and 150 m from it at the mission's start, the first target, the Pirate
Panther, stands behind terrain in every look, the day included, so no frame shows it against the ground.

**Proved.** With the lever unset, Enhanced's frames of sig1, seat and chase (27 each, the stills at 5, 40 and
75 s among them), equal item 97's `predawn-stars` frames pixel for pixel; `sunrise` by name equals the
default's frames before this change; `off` equals the day before it; sig1's Classic frames and rog1's and
out4's frames in both presets equal the build before. The simulation's fingerprint is unchanged:
`0xade1f0d4a8c4037d` on sig1 in Enhanced at 75 s under every word, `0x3eafffb0cb6f99b4` on sig1 in Classic at
40 s.

**To put it back.** `MERCS_SIG1_TWILIGHT=sunrise` flies the sunrise; to make it the default again, move
`sunrise` back to the first entry of `SIG1_TWILIGHTS`. `MERCS_SIG1_TWILIGHT=off` flies the day.
