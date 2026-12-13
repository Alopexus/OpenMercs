# ADR 0081: sol1's beacons much stronger and all four shown, and its billboard glowing, under Enhanced

- Status: **Built**, 2026-10-22, wave 5's E7; unflown. The number is a
  placeholder until integration. **No `RULE` byte**: every rule here is
  presentation (a halo, a point light, a face's winding where it is drawn,
  an image's light); nothing the simulation reads, no recording's replay,
  no save. It builds on [ADR 0076](0076-class-0-and-1-faces-in-their-palette-colour-and-sol1s-lights.md)
  (E6), whose beams stand as built.
- **Amended by [ADR 0089](0089-sol1s-beacons-out-of-step-its-night-sky-and-the-rotor-about-its-hub.md)**
  (E8, 2026-10-23, a placeholder): under Enhanced sol1's four beacons blink
  out of step, three slower (`MERCS_ARENA_BEACON_BLINK=together` the
  control); the strength 6 and the 40 m pull stand.
- The owner's words (stage 9's questions, recorded in
  design review notes, "2026-10-21, night"): Q1, "The beams are
  looking good to me. But I think the beacons need to be much stronger
  still."; in the session, on easing the beacons' light, "Correct, the
  beacons keep switching with the blink, as in both originals."; Q2 (show all
  four under Enhanced, a halo from both sides?), "yes, enhanced only."; Q3
  (give the billboard the lasers' emissive glow under Enhanced?), "Yes."

## 1. What the arena does with its beacons (read)

- **The placements** (both archives, the stage 9 read's `sol1-data`):
  `S_1LIGHT` (one triangle, 5.65 by 4.38 m, class 0) is placed four times,
  `SOL1ARE1` #6, `ARE2` #1, `ARE3` #2, `ARE4` #0, **every one unrotated**
  (`rot [0, 0, 0]`, scale 1), at the corners. So the one face of all four is
  turned the same way: this client's load log gives each the normal
  (0.40, -0.38, -0.83), at (179, 61.6, ±184) and (-178, 61.6, ±184) m;
  towards the arena's middle for the two at this client's `+z` corners,
  away from it for the two at `-z`. **Both builds cull a face seen from
  behind** (the 16-bit face emitter `0x10056EB6`, its first test,
  `docs/reverse-engineering/frame-draw-reach.md`, *The back-face cull*; the
  8-bit's by the stage 9 read, "the back-face cull, which both emitters
  have", not read again here; this client's stage, `mercs_render::submit`), so two
  are drawn from inside and two from outside. Nothing else (no face task, no
  winding at load) picks them; the face tasks only rewrite the word. sol4
  places three (`SOL4ARE2` to `4`), the same way.
- **Where they stand** (E7's renders, `imports/remake/world/e7/cams-1`): on
  the walls' tops at the corners, behind the walls' inner edges and at the
  arena's grating roof, whose underside starts at the walls' tops. **From
  anywhere under the roof**, the floor and any jump included, **no beacon is
  seen**, facing in or out: the wall's top hides the face and a halo at it.
  They are seen only from above the roof (E6's own beacon view stood at
  80 m). In the owner's flights a beacon was therefore only its light on the
  walls near its corner.

## 2. Decision

Under Enhanced (the glow's own gate, `crate::arena_glow::wanted`: not
Classic's look, not `MERCS_PALETTE_FACES=standin`, not
`MERCS_ARENA_GLOW=off`):

1. **The beacons much stronger** (`crate::arena_glow::BeaconLook`), at a
   strength over E6's as built, **6 by default** (the owner's pick from the
   sheet, 2026-10-22: "Strength 6"; E7 built 3.5)
   (`MERCS_ARENA_BEACON=<scale>`, `e6` or `1` E6's; the comparison sheet's
   steps 1, 2, 3.5 and 6, the default the strongest):

   | Strength | Halo | Core (towards white) | Bloom | Light |
   | --- | --- | --- | --- | --- |
   | 1 (E6) | 10 m, 0.45 | 2.5 m, 0.85 (half) | none | 1.2 of its colour to 120 m |
   | 2 | 17 m, 0.55 | 4.1 m, 0.88 (0.6) | 52 m, 0.05 | 2.4 to 182 m |
   | 3.5 | 27 m, 0.70 | 6.0 m, 0.93 (0.75) | 82 m, 0.13 | 4.2 to 255 m |
   | **6** | **42 m, 0.85** | **8.7 m, 1.0 (0.85)** | **126 m, 0.25** | **7.2 to 352 m** |

   The halo's reach grows as the strength to the 0.8, the core's to the
   0.7, the light's reach to the 0.6 (a light on a wall top 62 m up reaches
   the floor only within its radius, ADR 0052's falloff weighing it to
   nothing there; at 3.5 it reaches the arena's middle, 260 m off, and the
   floor below the walls strongly), its strength as the strength. The core
   is taken further towards white: against sol1's red fog a red halo hardly
   shows, so a stronger beacon reads by a whiter core. **Still switching with
   the blink**: a light and a halo while the beacon's face task holds entry
   63, none while it holds entry 0, as E6 (the owner's session answer; no
   easing). One light a lit beacon, as before, so the point lights' count is
   E6's (12 for the beams and up to 4 for the beacons on sol1; 10 and 3 on
   sol4).
2. **All four shown** (`MERCS_ARENA_BEACON_SIDES=one` the control, E6's and
   both builds' picture):
   - **the face from either side**: where it is drawn, a beacon's face whose
     back is towards the eye is drawn with its winding reversed
     (`Arena::face_beacons`, called on the stage's world lists after the
     restored cards are turned, `Client::world_seen`), so the back-face test
     keeps it; it is found by its corners as the world holds them (a beacon
     never moves) among the faces carrying a palette word;
   - **the halo from either side** (the facing test dropped);
   - **and from inside the arena**: a beacon's halo is drawn 40 m nearer
     the eye along the line of sight (at most half way), at the same place on
     the screen and the same size there (`pulled`), so it is not hidden by
     the wall's top: from the floor all four glow at the corners' tops, cut
     where the roof's grating stands in front. At 20 m one beacon of a pair
     stayed hidden from the floor, at 40 m both showed (the trial,
     `MERCS_ARENA_BEACON_PULL=<metres>`). The face is not pulled: a 5 m
     triangle drawn through the wall would float over it; it shows from
     either side where it can be seen at all, from above the roof.
3. **sol1's billboard glowing** ("Death or Glory", `S_1BILLB`, the restored
   channel `0x1F2`): drawn at its own colours whatever the light, as the
   stage draws a face of `Stage::full_colour` (K6's path, which Classic's
   images already take), so the arena's dim light, the point lights and the
   damage appearance leave it at full and the fog still covers it
   (`world_repair::full_colour`, `crate::arena_glow::billboard_glows`;
   `MERCS_ARENA_BILLBOARD=lit` the control). **On the face's channel, not in
   its frames**, so it holds whatever draws the frames (P11's remade frames
   now, P12's later). Classic keeps its own drawing, the archive's frames
   held at full colour (K6); unchanged.
   - **No halo round it.** A halo is drawn round a line or a point; one the
     board's shape would glow round the whole board while it is blank (frame
     32) and while the words are half wiped, and one that follows the
     lettering would have to read the frames, which P12 replaces. The
     emissive face reads as the beams do; a halo is put to the owner.

`MERCS_ARENA_GLOW=off` and `MERCS_PALETTE_FACES=standin` take every part
back with E6's glow. With `MERCS_ARENA_BEACON=e6`,
`MERCS_ARENA_BEACON_SIDES=one` and `MERCS_ARENA_BILLBOARD=lit` the picture
is E6's, pixel for pixel (E7's controls).

## 3. Cost (counted, not timed)

- Point lights: unchanged in number (above); each beacon light reaches
  further (352 m at 6 against 120), so more of the arena's gated draws are
  inside its sphere while it is lit.
- Halos: a lit beacon draws three (bloom, halo, core; E6 two), each a fan of
  12 triangles, and all four lit beacons draw them (E6 the two facing the
  eye): at most 12 halos and 144 triangles for sol1's beacons in a view
  (E6: 4 and 48), 9 and 108 on sol4; the beams' 12 halos and 24 polygons are
  unchanged.
- Faces: none added. Of the stage's world list, each face carrying a palette
  word is compared against the four beacons' corners once a view; a beacon
  seen from behind is copied reversed.
- The billboard: one channel more in the stage's full-colour list under
  Enhanced on sol1.

## 4. Questions put to the owner

- The strength: the sheet (`imports/remake/world/e7/sheets-1`) shows E6's,
  2, 3.5 (the default) and 6 from the floor and from the start, lit and
  unlit.
- The halos from inside are drawn 40 m nearer the eye so they clear the
  walls' tops; from the floor they are cut along the roof's grating. Keep,
  or drop the pull (only their light would show from inside, as in both
  originals)?
- A halo round the billboard (see 2.3), or the emissive face alone? He
  answered: "lets see how the billboard looksk with a halo after P12." P12
  draws the frames from their strokes and lays a halo that follows the
  lettering, on by default for him to judge
  ([ADR 0082](0082-sol1s-billboard-drawn-from-its-strokes-with-a-halo.md),
  `MERCS_BILLBOARD_HALO=off`).
