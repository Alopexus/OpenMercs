# ADR 0076: The world's class 0 and 1 faces in their palette colour, sol1's and sol4's beams and beacons glowing under Enhanced, and sol1's fog at 750 m

- Status: **Built**, 2026-10-21, wave 5's E6; unflown. The number is a
  placeholder until integration. **No `RULE` byte**: every rule here is
  presentation (a face's colour, a halo, a light, a fog's range); nothing
  the simulation reads, no recording's replay, no save.
- The owner's words (stage 8's Q22 and the session after the sol1 read,
  recorded in design review notes, "2026-10-20"): "if I'm
  remembering sol1scn1 correctly, the animated lines dashing around the place
  are supposed to be red coloured glowing laser beams (like a rave) and
  there's also supposed to be cycling red lighting throughout the arena";
  asked whether class 0/1 faces should draw their palette colour unlit:
  "for classic yes. For enhanced, Perhaps we can apply a more modern
  lighting technique to achieve a similar effect that looks substantially
  better"; of the fog: "We'll keep the red fog, but perhaps have it fade
  fainter", then, from the comparisons, "750 m smooth looks good to me for
  the sol1 fog. Lets lock that in."
- The read it rests on is the stage 9 research
  (`scratch-coordinator-6/research/stage9-sol1-lasers-lights.md`, local) and
  E6's own reads below, both builds.

## 1. What both builds draw for a class 0 or class 1 face (read by address)

A class 0 or class 1 surface word binds no image. Read in the 16-bit
`mercsw.dll` and the unpacked 8-bit `MERCSW.DLL`:

- **The dispatcher** (16-bit `0x10053040`) sends classes `0x0000` and
  `0x1000` to one arm, `0x10053153`-`0x100532E3`. Each corner takes the float
  palette `0x102880C0` at the entry, alpha `0xFF` (`0x1005321D`), **intensity
  `0xFF` at `+0x10` (`0x10053224`)** whatever the light pass put there, then
  the fog byte; mode `0x0F`.
- **Class 0**: the primary surface filter (16-bit `0x1001AFB0`; its class
  switch `0x1001B2A6`) rebuilds the word as `((w & 0x0F00) >> 4) | ((w &
  0x00FF) >> 4)` at `0x1001B33C`-`0x1001B380` and returns before any light
  is read (8-bit `0x1001397B`-`0x100139AD`). So a class 0 face shows its
  entry whatever the light: sol1's beams (`0x00B0`, entry 11, (252, 12, 12)).
- **Class 1 is not the same, and the stage 9 brief's "class 0/1 at their
  palette colour, unlit" holds for class 0 alone.** Class 1 falls to the
  filter's default arm (16-bit `0x1001B480`; 8-bit `0x1001396A`): the shade
  routine (16-bit `0x1002F543`, called at `0x1001B557` with the word's low
  byte as its third argument; 8-bit `0x10022350`, called at `0x100135CA`)
  gives a level, and the tail (16-bit `0x1001B6FD`-`0x1001B72C`; 8-bit
  `0x10013784`-`0x1001379B`) makes the entry `((w & 0x0F00) >> 4) | level`.
  The 16-bit level is its light accumulator (128 the full light) times
  `(w & 0xFF) >> 1`, over `0x440`, below 1 none, above 15 fifteen
  (`0x1002F742`-`0x1002F77A`). So a class 1 face is a ramp the word names,
  stepped by its light, the low byte how bright it can get; then drawn at
  full intensity by the same arm. A node with descriptor bit `0x400` returns
  the word unchanged (`0x1001B48B`); no model a world class 1 face is drawn
  from carries the bit (E6's census).
- **The builds differ after the filter.** The 8-bit class 0/1 arm
  (`0x1003D000`, the stage 9 read) draws an entry at or above `0x30` (but
  `0x60`-`0x7F`, `0xEA`, `0xDF`) as `(entry & 0xF0) + light` through its
  Gouraud routine, so it puts the face's own light level in place of the
  filter's: the 8-bit build draws a class 1 face (and sol1's beacons' entry
  63) on its ramp up to the ramp's top in the full light, where the 16-bit
  arm draws the filter's entry, which the low byte keeps lower. The
  16-bit arm does not shade again. Classic follows the 16-bit arm, as the
  brief asks (and as Classic's full-intensity beacons need). The 8-bit fill
  routines were not followed inside (the read's own caveat).

This project drew every such face in `mercs_app::world::albedo_for`'s
invented class colour (class 0 `[122, 126, 118]`, class 1 `[138, 116, 88]`),
lit: sol1's beams grey.

## 2. The census

`mercs-app`'s archive test `palette_census` (every face of the 108 scenes'
worlds as the client assembles them; output on the share,
`imports/remake/world/e6/census-1/`): **301 class 0 and 2,652 class 1 world
faces are drawn flat** (none binds an image, none on a model with bit
`0x400`, none in a backdrop), in **41 scenes** whose colour changes. The
stage 9 read's 2,155 counted the archive's blocks, not the scenes' drawn
faces. The largest groups: the vehicles placed as scenery and their wrecks
(`VCHFLEEF`, `V_BFLEEI`, `VCBFLEEI` and kin, class 1 `0x1440`/`0x1330`, near
black in the full light, entries `0x43`/`0x34` of their scene's palette),
mcc4's and mcc7's pads and ramps (`S_1MCPAB`, `TL1MCPAD`, `TL1MCRMP`, greys and
browns), the beacons and blinkers (`V_AFLAMC`, `V_AFLAME`: class 0, red), the
crier wrecks (`SCGCRIER`, black), sol1's and sol4's beams (`S_1LASER`, 33
faces) and beacons (`S_1LIGHT`). Only sol1scn1 (six beams, four beacons) and
sol4scn1 (five, three) place either model (asserted).

## 3. Decision

1. **Both presets colour the world's class 0 and class 1 faces from the
   mission's palette** (the base the day clock holds from noon; a note of
   2026-12-20: the original's clock starts at the planet's own phase, and its
   16-bit build fills this palette once a mission from slot 0 whatever the
   stage, `docs/formats/palette.md`,
   `restored_images::SCENERY_PALETTE_SLOT`, as the restored images): a
   class 0 face its entry, a class 1 face its ramp's entry in the full light.
   The stand-in is gone from both (`albedo_for` keeps it for the triangle
   list's class view alone). `MERCS_PALETTE_FACES=standin` restores it, lit,
   and turns the glow below off (the control: the base build's picture).
2. **Classic draws them as both builds do** (a correction, the 16-bit's
   rule): class 0 at its entry whatever the light, class 1 at its ramp's
   entry by the face's light, at full intensity, fogged; a face a face task
   rewrites likewise (the beacons full red in their blink). The face carries
   its word (`mercs_render::raster::Face::palette_word`) and the stage draws
   it from its palette (`Stage::palette`, `mercs_render::palette_shade`), so
   the GPU world leaves such faces to the stage (`resident_world::claim`).
   The client's per-face light, the mean of its three channels, stands in
   for the 16-bit accumulator over 128; how `0x1002F543` sums the authored
   lights and its fog subtraction are not carried (labelled).
3. **Enhanced lights them** as every face, from that colour, except
   **sol1's and sol4's beams and beacons**, found by their models
   (`S_1LASER`, `S_1LIGHT`), which take the modern treatment
   (`crate::arena_glow`, `mercs_render::halo`):
   - drawn at their entry whatever the light (emissive), as Classic;
   - a **soft halo facing the eye** along each beam (a 2.5 m halo at alpha
     0.4 and a 0.4 m whitened core at 0.9, each at least 4 and 1 pixels
     either side on the screen) and round each lit beacon whose face is
     towards the eye (10 m at 0.45, a 2.5 m core at 0.85), submitted as the
     ground glows are (untextured, alpha from the axis to the rim, blended,
     depth-tested, writing none);
   - **red light cast on the arena**: two point lights along each beam's part
     below the world's top (sol1's 89.75 m) at 80 m and 0.9 of its colour,
     and one at each lit beacon at 120 m and 1.2 of its colour, under the
     flight's light law (ADR 0052's falloff), after the frame's own lights.
     So the floor, the columns, the walls and the Mechs take a moving red
     light as the beams sweep, and a red pulse as the beacons blink.
   `MERCS_ARENA_GLOW=off` draws them as the other class 0 faces, lit, with no
   halo and no light (the control).
4. **sol1's fog runs to 750 m on the smooth curve under Enhanced** (1.5
   times the device's 500 m); every other map keeps Enhanced's 1.25 km
   (`MERCS_FOG_TUNING`), Classic the original's 500 m line. **Chosen by the
   record's mission key** (`mission=sol1` of `SKYGND.PAR`), not by its red
   fog: his decision names sol1, and a rule on the fog's colour would take any
   record that authored one later without his word (today sol1's is the only
   `fog=255,0,0` of 94). `MERCS_SOL1_FOG_TUNING=<gain>|map` (`map` takes every
   map's range); `MERCS_FOG_TUNING=legacy` takes both back. The owner's
   launcher pins `MERCS_FOG_TUNING=2.5`, which is why sol1's range has a
   lever of its own rather than riding on that one.

## 4. Cost (counted, not timed)

- Classic: each class 0 or 1 face is drawn by the stage instead of the GPU
  world: at most 634 faces a scene (mcc4scn1, mcc7scn1), 22 on sol1.
- Enhanced, sol1: the 22 beam and beacon faces by the stage; per view, 12
  halos for the beams (2 strips of 4 corners each) and 2 for each lit beacon
  facing the eye (12-sided fans): at most 20 halos, 72 polygons; per frame,
  12 point lights for the beams and up to 4 for the beacons (16 of the
  world shader's 32), which every gated draw within reach takes per
  fragment. sol4: 10 and 3. No other scene places either model.

## 5. Questions put to the owner

- The class 1 faces drawn near black under both presets (the placed vehicles
  and wrecks of mcc4, mcc7, lut3/4/6, iva2/4 and others): both builds draw
  them so in the full light of their palettes, by the read above. Keep, or
  lift Enhanced's?
- The glow's sizes and the light's strength and reach, and whether the
  beacons' light should ease rather than switch.
