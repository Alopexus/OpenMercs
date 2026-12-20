# ADR 0306: SIG1CAM1 flies at sunrise in Enhanced

Status: built, unflown (2026-12-20). **A departure in Enhanced only**, on the owner's decisions of 20 December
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
