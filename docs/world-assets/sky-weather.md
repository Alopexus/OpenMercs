# The modern sky's weather, from the missions' own records (N17)

Wave 4 task N17, 2026-10-05. The owner, on N13's first question:

> [weather] should probably be inferred from the details that we have from
> the original game, but we can have a bit of creative freedom on how that
> is expressed in-game.

So the modern sky's weather (Enhanced's sky since S7, or
`MERCS_SKY=modern`; `MERCS_SKY_WEATHER=auto`, the default) is a **committed table generated from each mission's records**
by a tool, and the rules below decide every value from a named field. What
is the data's and what is the modern sky's expression of it is said rule by
rule. The decision is [ADR 0047](../decisions/0047-remade-textures.md),
decision 20; the register entry is *The modern sky's weather from the
missions' records (N17)* in [the divergences](../divergences-from-the-original.md).

## What the records carry

| Source | Field | Read by the original | What it tells |
| --- | --- | --- | --- |
| The `WTHR` chunk | kind, flags, rate, velocity, colour table | both builds (what falls) | **rain or snow falls**, how thickly and how hard the wind drives it |
| The palette | the `WTHR` table's first entry | both builds | snow (cool, light) or ash (warm, dark) |
| The scene's script (`<key>SCRI`) | type-4 tasks looping `rain` | the 16-bit build's task runner | corroborates the rain |
| `SKYGND.PAR` `sky` | the fill | 16-bit | blue day, warm dusk, dark night |
| `SKYGND.PAR` `fog`, `density` | the fog's colour and its distance (twice the third field) | 16-bit | the air: clear, haze, dust, mist, smoke, whiteout |
| `SKYGND.PAR` `amb`, `wa`, `wb` | the authored lights | 16-bit | night (the night windows' rule) |
| `SKYGND.PAR` `skyAnim` | the cloud scroll | 16-bit | the wind at the cloud sheet |
| The dome's cloud sheet | its image's mean alpha, its texels' light | 16-bit (the 8-bit build has no dome) | how cloudy, and how bright the original shows its clouds |

Not read: `globalintensity` and `shadowtable` have no traced consumer;
`gclip` and `grounddelta` are the ground's.

## The rules

Every row of the table names, in its `reasons`, the rule behind each value
(`mercs_texgen::weather::infer`).

- **R1, the light.** Night where `amb + wa + wb` is under one half in every
  channel (the night windows' rule, `resident_world::textures::authored_night`);
  dusk where the fill is warm (red over 128 and over twice blue, saturated
  past one half: the `gra` maps' 251, 113, 45); day otherwise. 8 nights, 3
  dusks.
- **R2, what falls** (the data's): a `WTHR` record's kind 1 is rain, kind 2
  snow where its colour is cool and light and ash where it is warm and dark.
  The rate is the record's (or the handler's 14) over 20 a second a cell.
  Rain on `wol1`, `wol2`, `wol4`; snow on `iva1`, `iva2`, `iva4`; ash on
  `mcc3`, `mcc6`. No other scene falls anything.
- **R3, the air** (the data's): no fog authored, clear; otherwise by the
  fog's colour, whiteout (light, complete within 500 m), smoke (dark red),
  mist (dark grey), dust (warm and saturated), haze (the rest). How hazy is
  the record's distance: none at 1.6 km or more, rising to all of it at
  200 m; a record with no distance (the `wol` maps' scale-only law) 0.3.
- **R4, the low layer** (the data's): the dome's cloud sheet's mean cover,
  held to 0.1–0.85, at its own height; no sheet bound, no low layer
  (`gra`, `buz1`, the space and `mis` scenes), as the original draws none.
- **R5, the upper layers** (expression): the modern sky's own broken layer
  at 3.5 km (0.3, or 0.18 with no sheet) and streaks at 8 km (0.35), N13's.
- **R6, the deck** (expression of R2 and R3): what falls falls from a deck,
  so rain raises the low layer to 0.9 and the middle to 0.8 and darkens the
  base by 0.55; snow 0.85, 0.7 and 0.3; ash 0.85, 0.8 and 0.5. Mist, smoke
  and whiteout grey the deck by 0.2 and lift the middle layer to 0.55.
- **R7, the wind** (the data's): `skyAnim` carried through the sheet's
  coordinates, in metres a second at the sheet. Every map that authors it
  authors the same scroll (.01, .05), 80 m/s at 1.1 km; `buz1` and the space
  scenes author none. The modern sky draws it at a share
  (`MERCS_SKY_WIND`, 0.25).
- **R8, a night's clouds** (the data's): the original draws its dome
  unlit, so its night clouds are as bright as the sheet's own texels; the
  modern sky's night clouds take at least that light (the sheet's mean
  linear light times its cover). `mcc2`'s sheet is the day sheet, so its
  night clouds are as bright as the original's (0.13); `bet2`/`bet4`'s is
  dark (0.015).

## What the modern sky draws of it

- The covers and the deck as N13's layers draw them; the haze draws the
  sky's colours toward the horizon's, most near it.
- **Veils of what falls** in the sky the world leaves clear, thickest low
  down: rain as fine grey streaks with slower curtains, snow as a pale veil
  with drifting flakes, ash the same in the brown air's colour. Visual
  only, and in the sky only. Since wave 5's W7 the falls about the eye are
  drawn too, outside the sky: the original's nine cells in Classic, a
  modern near field in Enhanced (`Presentation::falls`, ADR 0047 decision
  24; what falls).
- No record carries lightning. Since W7 the modern falls bring it to the
  rain maps: a stroke lights the clouds through the sky's `flash`, the
  scene and the cockpit together (`falls::lightning`, decision 24).
  `MERCS_SKY_WEATHER=storm` keeps N13's storm as a review value.

**The spires' haze on the green maps** (wave 5, S9) is not in this table:
it is the owner's choice, not a record's, so it has an authored table of its
own, `crates/mercs-texgen/data/sky-spire-haze.csv`
(`mercs_texgen::weather::spire_haze`): a `clearing` a scene, the share of
the spires' air and fog paling they are spared (ADR 0047 decision 23, S9's
addendum; `MERCS_SKY_SPIRES_CLEARING=off` sets it aside).

`MERCS_SKY_WEATHER=dome` sets the table aside for N13's reading of the
sheet alone; `clear`, `fair`, `cloudy`, `overcast`, `storm`, `rain` and
`snow` are fixed review values. A scene the table does not hold takes the
sheet's reading.

## N13's other questions, where the data decides

- **The sun and moon at the key light** (keep): the 16-bit world is lit
  from `wa`, which each of the 79 lit records authors, while the dome's sun and moon are
  panels at fixed places in one shared dome model (`skydome`, 60 scenes),
  so the panels cannot agree with every mission's light and the light is
  the mission's own choice. The plan asks that sun direction and shading
  agree; the key light is the one that does.
- **Dark nights** (lift, to the original's): R8. The original shows its
  night clouds at their texels' own brightness; the modern sky now does.
  The authored fill and lights stay as authored.
- **The wind**: the data fixes its direction and that it is the same
  80 m/s on every map; it does not choose the share (`MERCS_SKY_WIND`).
  The falls' own drift is authored: 50 m/s sideways on `iva`, 100 m/s on
  `mcc3`/`mcc6`, none on `wol`.

## The table and its tool

`crates/mercs-texgen/data/sky-weather.csv`, 108 rows, one a mission scene.
Regenerate it, or check it against the records:

```text
MERCS_PRJ=<MW2.PRJ> [MERCS_WEATHER_OUT=<file>] cargo test --release --locked \
  -p mercs-client --bin mercs-client sky_weather_census -- --ignored --nocapture
```

Without `MERCS_WEATHER_OUT` the census fails unless the committed table is
what the records and the rules make. It asserts three rain, three snow and
two ash scenes. Its census at the committed source: 108 scenes; 8 nights,
3 dusks; air clear 61, haze 23, dust 12, mist 4, smoke 3, whiteout 5.
