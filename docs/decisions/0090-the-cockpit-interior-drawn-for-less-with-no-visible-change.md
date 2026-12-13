# ADR 0090: The cockpit interior drawn for less, with no visible change

- Status: **Measured and built**, 2026-10-23, wave 5's stage 11, K7;
  unflown. The number is a placeholder until integration. **No `RULE`
  byte**: presentation only, and every saving is a lever whose default draws
  the base's picture to the pixel (0 px in RGB in every desktop self-test
  frame and every headset eye of the box review, against the base build).
- **Amended** 2026-10-24, wave 5's stage 12, K8 (unflown): the dash radar's
  canvas drawn for less, and the glow trim made the default, as the owner
  answered stage 11's Q16 and Q17. See *Amendment: the radar's canvas and
  the glow trim (K8)*. Its pictures are no longer the base's to the pixel:
  the glow trim and the radar's map in one move a few pixels by a level.
- The owner (stage 10's answers, design review notes,
  "2026-10-22"), asked whether the next performance lane should look at the
  cockpit interior (L12c: 63% of gra4's fragments a frame): "Yes. The
  cockpit interior is known to be quite expensive, so a performance lane
  spent focused on it would be time well spent."
- Builds on [ADR 0044](0044-the-pilot-sits-inside-the-remade-mech.md) (the
  pilot inside the remade Mech, its interior and the player's own body
  from the cockpit) and [ADR 0077](0077-the-remade-ground-drawn-coarser-with-distance-cell-by-cell.md)'s
  L12c amendment (the device's counts, `MERCS_GROUND_TALLY_GPU`).

## The instrument

L12c's counts (pipeline statistics per stretch of the world's pass) now
split the cockpit by part, and each stretch also counts **the samples that
passed their depth test** (an occlusion query) and how many stretches a
label took:

| label | what it draws |
| --- | --- |
| `view_interior_depth` | the opaque interior's depth, drawn ahead of the world (audit finding 2); uncounted before |
| `view_interior_opaque` | its opaque faces shaded (`fs_main`) |
| `view_interior_glass` | the canopy and the displays' covers (`fs_glass`) |
| `view_interior_glow` | the glow cards and sparks (`fs_glow`, `fs_spark`) |
| `interior_shadows` | the interior's own shadow tiles, depth alone; uncounted before |
| `interior_screens` | the displays' canvas drawn into the screen atlas; uncounted before |
| `view_mechs_cut` | a remade Mech drawn with parts left out: from the cockpit, the player's own body |

L12c's `view_interior` is the sum of the opaque, glass and glow rows.
The VR stand-in's device now takes the statistics feature too
(`vr_frames.rs`), so the counts reach the two 2364-pixel eyes.
`MERCS_COCKPIT_LIGHT_VIEW=work` draws the shader's work at each interior
fragment in place of its colour (`interior.wgsl`, `work_view`): the
practical lights carried through to the irradiance, the mission's point
lights reaching it, the paint's path. `tools/world-review/cockpit_cost_table.py`
summarises the tally files; `cockpit_cost_paths.py` replays his flights for
the coordinator's timings, each lever on and off.

**A correction to L12c's reading.** The clipper's "primitives out" on the
RTX 3090 is not the triangles reaching the screen: the canopy's 256
triangles in the view gave 34 out and 1.67 M fragments. The player's own
body is measured by its fragments and samples instead: 302 pixels a frame
on the desktop drive, none in the headset.

## What it costs, by part

The remade Catapult on gra4, desktop 1920x1080, ten seconds of the
self-test's drive (throttle, a quarter turn, torso pan, firing; frames 100
to 602), per frame, every K7 lever off (the base's drawing):

| part | vertex runs | triangles in | fragments | samples passed |
| --- | ---: | ---: | ---: | ---: |
| interior depth ahead of the world | 112,801 | 68,396 | 0 (no shader) | 2,815,292 |
| interior opaque, shaded | 112,801 | 68,396 | 704,564 | 704,564 |
| glass | 907 | 563 | 1,669,949 | 1,669,949 |
| glow cards | 890 | 445 | 1,411,789 | 1,411,789 |
| shadow tiles | 179,538 | 108,861 | 0 (depth alone) | 700,580 |
| the displays' canvas | 20,641 | 6,880 | 2,976,143 | (no depth) |
| the player's own body | 120,954 | 40,612 | 302 | 302 |

The frame's total is 8.98 M fragments, of which the interior's opaque, glass
and glow are 3.79 M (L12c's 3.8 M) and the canvas another 2.98 M. sig2 and
sol1 read the same in the view to 0.1% (the interior is fixed to the eye);
sol1's four beacons take four shadow tiles, 451,205 vertex runs and 1.58 M
samples a frame against gra4's 179,538 and 0.70 M. The same
drive in the remade Commando (no interior: the archive's shell) and the
archive Cicada totals 2.70 M and 2.45 M fragments a frame.

In the VR stand-in (two 2364 x 2364 eyes, 11.2 M pixels, the head still,
gra4), per frame: depth 16.8 M samples; opaque 4.52 M fragments; glass 7.76 M;
**glow 11.93 M**; shadow tiles 286 k vertex runs (two passes, one an eye);
canvas 2.41 M; the own body 241,908 vertex runs and no fragment. The interior
is 24.2 M of the frame's 34.0 M fragments (71%).

**What the eye cannot see.** On the desktop's forward view 7,492 of the
interior's 68,396 opaque triangles lie in the view (11%); the rest are
behind the pilot, under him or past the frame's sides, and before K7 every
one ran the vertex shader twice a view (the depth pass and the shaded one).
Inside the view the depth pass passes 2.82 M samples for 0.70 M visible
pixels: the faces under the console and behind the dash are rasterised for
depth but never shaded (the depth pass's purpose). The shaded pass's
fragments equal its samples: each visible pixel is shaded once.

**The shader's work** (`work_view`, the cockpit frame, about 600,000
interior pixels of each map): 43% of them are displays and legends (the
screen atlas through `display`: up to eight rectangle tests and one to three
filtered samples), 49% painted faces (the kit's noise: six gradient-noise
octaves, 48 hashed gradients, 144 `sin` a fragment; a chamfer's chips five
octaves more, 7% of pixels), under 1% lamp lenses. Every pixel carries 9.2
of the 32 practical lights through to the irradiance on average (each a
GGX highlight), 8% fifteen or more; the mission's point lights reach next to
none on gra4 and sig2, and four at every pixel on sol1 (its beacons), each
with its shadow tile's nine compare taps. Every pixel also takes the
occlusion map, the sun's tile (nine taps) and the world's shadow map (nine
taps a cascade).

**Textures.** The occlusion map and the decals 2048 x 2048 RGBA with full
levels (22.4 MB each; the shader reads the occlusion map's red and green
only), the screen atlas the same (22.4 MB), the shadow atlas 2048 x 2048
depth (16 MB); 5.4 MB of vertices and 0.8 MB of indices: L12c's 90 MB.

## Why the player's own body cost 121 k vertex runs

**Demonstrated.** `remade.rs` drew a remade Mech in one draw of its whole
index buffer, and a part the frame leaves out (from the cockpit, the
Catapult's head, 31,674 of its 118,885 corners, and its canopy) only had its
rows zeroed, so its corners still ran the vertex shader and collapsed onto
the eye. The rest of the body (hips, arms, legs, feet) lies below and behind
the eye or nearer than the world pass's near plane, and ran the shader too.
**The control**: drawn part by part (`MERCS_REMADE_PART_CULL`), the same
frames take 2,017 vertex runs a frame for the same 302 fragments and 302
samples (120,954 before); in the headset 3,600 (still) and 54,621 (looking
round) against 241,908, no fragment either way; the Commando's own body,
whose arms show, 18,888 against 66,060 for the same 146 fragments.

## Decision: four savings, each a lever, each 0 px

1. **The remade Mechs part by part** (`MERCS_REMADE_PART_CULL=on|off`,
   `hardware/remade.rs`). Each model's triangles are grouped at upload into
   runs of consecutive triangles on one part and each part's box at rest;
   a view draws the runs of the parts it holds rows for whose box can show
   (the shader's own matrix, every corner past one plane of the clip volume
   is left out), adjacent runs merged, in the whole draw's order. The
   shadow cascades draw every Mech whole.
2. **The interior in chunks** (`MERCS_COCKPIT_CHUNK_CULL=on|off`,
   `hardware/interior.rs`). The opaque faces and the glass in runs of 256
   triangles of their own order, each with its parts' boxes; a view draws
   the runs it can see, merged, in order, in the depth pass, the shaded
   pass and the glass. Desktop: 112,801 to 14,827 vertex runs a pass; the
   headset still 226,052 to 50,548, looking round to 81,802-91,507.
3. **The shadow tiles kept** (`MERCS_COCKPIT_SHADOW_CACHE=on|off`): the
   tiles are drawn again only when a part's place or a light's tile has
   moved (a hash of their bits, which is all the caster reads). It saves the
   pass only while the Mech, its controls and the lights stand still (the
   desktop at rest); a headset's two eyes stand apart, so each eye draws its
   own, and a moving Mech draws them every frame as before. **In his
   flights it almost never fires**: the tiles were drawn on 99.98% of
   sig2's and gra4's frames and 99.89% of sol1's, with it on as off (the
   parts' places move every frame in flight). It is kept as an exact,
   cheap lever; keying the tiles in the Mech's own frame, so a walk's
   sway does not redraw them, is left to a successor.
4. **The displays' canvases kept** (`MERCS_COCKPIT_CANVAS_CACHE=on|off`,
   `hardware/instrument.rs`). A screen handed to the device again with the
   same canvas to the byte (its instances, panels, rectangle, glyphs and map
   layer), redrawn only because a turning model or a camera's picture
   stands on it, has its canvas copied back from the copy taken when it was
   last drawn (a texture holding the screens' rectangles) in place of being
   drawn again. The target's and the damage displays turn their Mech every
   frame, so their canvases were drawn every frame. Desktop 2.98 M
   fragments a frame to 2.23 M (20,641 vertex runs to 5,435); the headset
   2.41 M to 1.94 M. What remains is the radar's canvas, new every frame:
   about 2.2 M fragments into its 512 x 384 texels.

All four are on by default and draw the base's picture to the pixel.

**In his own flights** (stage 10's sig2, 88 s; gra4, 87 s; sol1, 31 s;
replayed as self-tests, every checkpoint matched), per frame, every lever
off against on: the interior's vertex runs 113,005 to 15,010 a pass on sig2
(113,004 to 17,184 gra4, 112,965 to 15,035 sol1); the own body 120,954 to
1,823 (170,003 to 3,180; 403,764 to 19,107, sol1's other cut Mechs among
them); the canvas 2.68 M fragments to 2.16 M (2.79 M to 2.23 M; 2.38 M to
1.87 M); the frame's vertex runs 3.23 M to 2.90 M (2.44 M to 2.06 M; 2.11 M
to 1.52 M), its fragments 8.85 M to 8.33 M (8.56 M to 8.00 M; 9.92 M to
9.41 M). Every interior fragment and sample count is equal on and off.

**Not built as a default: the glow cards trimmed** (`MERCS_COCKPIT_GLOW_TRIM`,
off). A card's halo adds under 0.4 of a level past 2.11 margins, and the
cards reach 3, so a third of the glow's fragments add nothing a pixel keeps
(desktop 1.41 M to 0.92 M; the headset still 11.9 M to 7.7 M). But a card
drawn smaller moves its corners, so its two triangles' interpolation does:
418-450 pixels of 16 desktop frames move by one level (two at most); at 2.9
margins 402-627 still move. The owner is asked. (He authorized it: K8's
amendment below makes it the default.)

## Amendment: the radar's canvas and the glow trim (K8)

The owner, stage 11's answers (design review notes, "2026-10-23,
night"): Q17, the radar's canvas, "Worth it, measure it and see how it
performs."; Q16, explained in the session, "Yes, The glow trim is
authorized."

**What the radar's 2.2 M pixels were.** The dash's centre display draws the
Enhanced HUD's console page (`enhanced_hud::console_page`) into its 512 x 384
rectangle of the screen atlas every frame. Counted by layer
(`MERCS_RADAR_CENSUS`, `radar_map::canvas`: each layer's instances and the
pixels their quads cover, which is what the device shades), the running page
in his stage 10 sig2 flight (4,891 frames; gra4 and sol1 the same to 1%),
before:

| layer | quads | pixels a frame | its bytes changed on | what it is |
| --- | ---: | ---: | ---: | --- |
| page | 1 | 196,608 | 0% | the page's black |
| field | 1 | 196,608 | 0% | the radar's ground |
| map | 2 | 393,216 | 99.9% | the contours' map, a channel each (minor, major) |
| pulse | 4 | 410,027 | 64% | the pulse's edge and trailing rings, each a square round its circle |
| frame | 1 | 196,608 | 0% | the field's outline: a rectangle for a line round its edge |
| rings | 4 | 326,928 | 0% | the half-reach and reach rings (each with its rim) |
| ticks | 24 | 5,283 | 98% | the bearings' ticks |
| cone | 4 | 128,890 | 0% | the view cone's two lines |
| north, contacts, nav, legs, range | 251 | 51,340 | 80-100% (range 0%) | the marks |
| bars | 246 | 159,734 | 59% | the speed and heat bars on their grounds |
| **all** | 537 | **2,065,241** | | |

The device's own count of the screens agrees (2.16 M fragments a frame for
every screen, the radar the most of it). **The player stood still (no step,
turn, twist or range change) on 0.1% of sig2's frames, 0.3% of gra4's, none
of sol1's**, and the map changed on 99.7-100% of them: a canvas keyed on
the player's place and heading (the brief's first idea, and B4's measured
13% in `docs/perf/dash-screens.md`) would be drawn again nearly every frame
in flight. Two kinds of layer were the cost: **two full layers that never
change** (the page's black and the field's ground), and **quads far larger
than their shapes** (the map, the pulse, the outline, the rings, the cone).

**Decision: three savings, each a word of `MERCS_RADAR_CANVAS`** (`on` all
three, the default; `off` the page as before; or a list):

1. **`still`, the ground kept.** The page's black and the field's ground
   (`Canvas::hold_still`, held only when the first instance is an opaque fill
   of the whole canvas, so nothing under it shows) are drawn once into a still
   canvas of their own (`hardware/instrument.rs`, a texture holding the
   screens' rectangles) and copied under the rest each frame, drawn again
   only when their bytes, the panels they stand on, or the glyphs or map they
   read change. 393,216 pixels a frame become one copy of 786,432 bytes; in
   his flights the ground was kept on 99.9-100% of the running frames (drawn
   again during the start-up). Exact.
2. **`tiles`, the quads cut.** An arc's, a stroked rectangle's and a long
   line's quad on a flat panel is cut into rows of 8-pixel tiles, those its
   coverage cannot reach (the shape's width's half, half a pixel, and a pixel
   more) left out, each row's run of kept tiles one instance
   (`Canvas::trim`); the contours' map into 16-pixel tiles, kept where the
   map's 8-texel blocks hold a line under the tile's footprint and its
   bilinear taps (`MapLayer::blocks`, found when the map is drawn on its
   thread). The shader covers each pixel by its own place and the instance's
   numbers alone, and a pixel no shape can reach takes nothing in the blend,
   so the pixels are the same. Exact.
3. **`one-map`, the map in one.** The contours' two channels read by one
   instance, the major lines over the minor in the shader, premultiplied,
   rather than in the blend. Where only one channel holds a line the pixel
   is the same; where both do it rounds once instead of twice. **This is the
   radar's only picture change.**

After, the same sig2 flight: page and field 0 (kept), map 111,367 (71
quads), pulse 44,794, frame 14,080, rings 51,840, cone 17,997, the marks
about 56,000, bars 131,442: **427,367 pixels drawn a frame against
2,065,241** (gra4 383,912 against 2,065,352; sol1 323,597 against
2,056,673), for about 1,640 quads against 537 (about 9,800 vertex runs
against 3,200). The device, his three flights (stage 10's sig2 88 s, gra4
87 s, sol1 31 s, every checkpoint matched), K8's two levers off against on,
per frame: the screens' fragments 2.16 M to 0.58 M (sig2), 2.23 M to 0.61 M
(gra4), 1.87 M to 0.52 M (sol1); the screens' vertex runs 5,235 to 11,595,
6,145 to 12,026, 5,412 to 9,953. In the headset's stand-in (gra4, two 2364
eyes, head still) the screens 1.94 M to 0.33 M. The canvas is drawn once a
frame whatever the eyes, so the stand-in's radar counts are the desktop's.

**The pictures** (self-tests on gra4, sig2 and sol1 in the remade Catapult,
16 frames each, and the box review's six frames, desktop and a 2364-pixel
eye, against the base build in RGB): `still,tiles` with the glow trim off,
0 px in all 54 frames. `one-map` moves 9,746 of the radar's 196,608 pixels
on gra4, 13,675 on sig2 and 581 on sol1 (the canvas at 1:1,
`cockpit-screens.png`), by one level (two for 3-5% of them), where the
contours crowd on a steep slope; seen on the dash, 655-8,063 pixels of a
desktop frame and about 20,000 of a headset eye, by 1-3 levels.

**The glow trim by default** (`MERCS_COCKPIT_GLOW_TRIM`, now on unless it
says `off`): the cards to 2.11 margins. With the radar's canvas off, it moves
450, 418 and 421 pixels of 16 frames on gra4, sig2 and sol1, by a level (one
pixel of the pitched frame by 10 on sig2 and sol1), as K7 measured. In his
flights the glow cards' fragments go from 1.41 M to 0.92 M (sig2), 1.42 M to
0.92 M (gra4) and 1.51 M to 1.03 M (sol1), the headset still from 11.93 M to
7.66 M.

**The whole frame**, K8's two levers off against on, his flights: 8.34 M
fragments to 6.27 M (sig2), 8.00 M to 5.87 M (gra4), 11.49 M to 9.65 M
(sol1); the headset still 33.49 M to 27.58 M. Vertex runs up 0.2-0.3%.

**Classic.** The console page is drawn only under the Enhanced HUD; without
it the dash's centre display is a labelled stand-in (contacts and range in
words), and the original's own radar is the recovered HUD's, which this
does not touch. The cut quads apply to every page the cockpit's screens
draw, in both presets, and draw the same pixels.

## Levers

| lever | default | off draws |
| --- | --- | --- |
| `MERCS_REMADE_PART_CULL` | on | every remade Mech whole |
| `MERCS_COCKPIT_CHUNK_CULL` | on | the interior whole in every pass |
| `MERCS_COCKPIT_SHADOW_CACHE` | on | the shadow tiles every pass |
| `MERCS_COCKPIT_CANVAS_CACHE` | on | every canvas handed over |
| `MERCS_COCKPIT_GLOW_TRIM` | on (K8; off before) | the cards to 3 margins, as built (a number: the margins given) |
| `MERCS_RADAR_CANVAS` | on (`still,tiles,one-map`) | the radar page drawn whole, as before K8; `still,tiles` draws the base's pixels exactly |
| `MERCS_RADAR_CENSUS=<file>` | (unset) | the radar page's layers counted, a JSON line a frame |
| `MERCS_COCKPIT_LIGHT_VIEW=work` | (a view) | the shader's work for counting |

None is a departure from the original (the original has no remade
interior), so none enters the divergences' lever table.

## Related

- [ADR 0044](0044-the-pilot-sits-inside-the-remade-mech.md),
  [ADR 0063](0063-classic-s-cockpit-and-the-thermal-view-through-the-glass.md),
  [ADR 0071](0071-enhanced-flies-the-remade-mechs-and-the-thermal-glow-at-1-5.md),
  [ADR 0077](0077-the-remade-ground-drawn-coarser-with-distance-cell-by-cell.md).
- earlier test records.
