# ADR 0074: The space missions' planets, nebulae and sun remade under Enhanced

- Status: **Built**, 2026-10-21, wave 5's S11; unflown. The number is a
  placeholder until integration. **No `RULE` version**: drawing only, under
  the sky Enhanced already stores (`Presentation::sky`, `RULE` version 24's
  column: Modern under Enhanced, Original under Classic). Extends
  [ADR 0059](0059-the-space-missions-sky.md) (the starfield, under which
  these are laid) and [ADR 0047](0047-remade-textures.md) decision 13 (the
  remade sky's panels, `MERCS_SKY=remade`, whose placement this reuses).

## Context

The owner, stage 7's Q17, after S10's starfield ("That's looking excellent,
thank you."): "I think we should probably also redo the various other
celestial textures that are present for those missions as part of the
enhancement suite as the current textures for the distant planetary bodies
and nebulas are looking quite dated. Keep them for classic, replace them for
enhanced." His Q22 keeps the starfield and the 455 `STAR` points undrawn in
both presets; stage 8's Q17 leaves the unplaced moon (`S_1MOONA`), radar and
force fields unplaced.

### What the space missions draw (the census)

`celestial_census` (mercs-app's archive tests, over the 16-bit archive's 108
mission scenes as the client assembles them) asserts:

- **The space missions** are `spa1`, `spa2` and `spa3` (a `PLNT` gravity
  under half a g under a black sky, `sky_remade::space::is_space`); no other
  scene, and a random contract on a station's map takes its map's.
- **What draws their celestial images is the dome alone**: Titanium's
  `skydom1` (`TL1STARD`), re-centred on the eye, its faces about 500,000
  units out. spa1 binds seven faces, spa2 six (its `0x15D` is unbound, so no
  `SPA1OBJ2`), spa3 has no dome. No world face, no class 2 channel and no
  face task draws a planet, moon or nebula on any scene. The one celestial
  image off a dome is `SPA1OBJ5`, the asteroid field, which the stations'
  registries bind to a channel some placed actors' hulls carry (spa1:
  `chippewb`, `shilonea`, `stingrab`, `timbrwlf`; spa2: `clint`, `crab`,
  `flashman`, `shilonea`, `stingrab`, `timbrwlf`): a texture on their hulls,
  left as it is.
- **The 8-bit build has no dome** (the backdrop,
  read for that document: no `WTBO` arm tests for `tl1star`, the sky is two
  flat fills), so its space missions show none of these images; the 16-bit
  build's are what Classic keeps.

| Face | Channel | Image | What | Centre (azimuth, elevation) | Size on the sky |
| ---: | --- | --- | --- | --- | --- |
| 0 | `0x18D` | `SPA1OBJ1` | a violet spiral galaxy with a pink core, scattered specks of stars | -35.6, 33.4 | 34.0 by 31.8 degrees |
| 1 | `0x17C` | `SPA1OBJ6` | a faint swirl of violet nebula | -66.9, -9.4 | 27.3 by 25.5 |
| 2 | `0x15D` | `SPA1OBJ2` (spa1 only) | a blue planet of seas and cloud | -98.4, 33.1 | 22.0 by 20.1 |
| 3 | `0x16C` | `SPA1OBJ3` | a banded brown planet, a grey moon before it, a small violet planet, in violet haze | -177.9, 9.6 | 54.9 by 57.4 |
| 4 | `0x18C` | `SPA1OBJ5` | an asteroid field over violet haze | 127.0, -14.4 | 23.4 by 21.6 |
| 5 | `0x16D` | `MCC1SUN` | a white star's flare | 57.8, -11.8 | 23.5 by 23.4 |
| 6 | `0x17D` | `SPA1OBJ4` | four moons in a dark violet nebula | 41.2, 36.5 | 22.8 by 21.2 |

Each is a 128-texel image with a graded alpha in sixteen levels, laid once
over its face (its texels run from about 1 to 2 image repeats). At 16 to 20
pixels a degree (a 1080p desktop view's 60-degree height, the headset's
centre) the original shows 2 to 8 screen pixels a texel: blocky outlines,
sixteen visible rings in the sun and the haze, and painted planets lit flat
from the eye whatever the dome's sun says.

## Decision

1. **Under Enhanced, each face whose image has a committed recipe is made
   again and drawn by the device; Classic keeps the archive's.** A space
   mission whose flight's sky is the modern one (Enhanced's; a space dome
   cannot take it, so it drew the original's dome before) builds its remade
   bodies at load (`sky_remade::celestial`); under Classic's look the remade
   skies are set aside (`RemadeSky::requested_for`) and the device declines
   them under Classic's look and the nearest fetch, so Classic draws the
   archive's faces exactly as before. A face with no recipe keeps the
   original's. `MERCS_SPACE_BODIES=archive` draws the archive's under
   Enhanced (the control).
2. **Made over each face's own square**, `s` along its first edge and `t`
   along its last, at 1,024 texels (`mercs_texgen::celestial::SIZE`: about a
   texel a pixel on the largest, `SPA1OBJ3`'s 57 degrees, and two or more on
   the rest), sampled through the face's own texel coordinates as the
   original is, so every body stands where it did. The device draws them in
   one triangle at the viewport's far depth after the stars (ADR 0059),
   each laid over the ones before in the original's order by its alpha
   (premultiplied), sampled with their reduced levels from gradients taken
   before any branch, at infinity (two eyes see them the same); the dome
   the world draws leaves those faces out (`hardware::sky::bodies`,
   `sky_bodies.wgsl`).
3. **A recipe per image, measured from its pixels** (`crates/mercs-texgen/celestial/`,
   keyed by the original's pixel key, `mercs_texgen::celestial`):
   - **Bodies** (planets and moons): circles fitted to their outlines
     (`SPA1OBJ2`, `SPA1OBJ3`'s three), ellipses where the original paints
     them so (`SPA1OBJ4`'s four moons, each a little taller than wide),
     drawn back to front as spheres: the original's colours and markings,
     its painted light taken out (divided by a broad blur of its own
     lightness), a fine detail over them on the sphere at the new
     resolution, an antialiased limb.
   - **Lit by the dome's own sun**: the face whose recipe is a sun
     (`MCC1SUN`, azimuth 57.8, elevation -11.8) gives the light; each body
     is lit from it in its image's axes at its face, a soft terminator and a
     faint night side (a twenty-fifth of its day; a fifth for `SPA1OBJ4`'s
     moons inside their glowing nebula). So the blue planet (149 degrees
     from the sun) is nearly full, the brown planet and its moon (125)
     gibbous, the four moons (51) crescents. `MERCS_SPACE_BODIES_SUN=eye`
     lights them from the eye, as the original painted them.
   - **Atmospheres where the original suggests one**: the blue planet (seas
     and cloud) and the small violet planet: a rim brightening toward the
     limb on the lit side and a thin halo outside it, strongest toward the
     sun and all round when the sun is behind.
   - **Gas** (the nebulae, the galaxy, the haze behind the bodies): the
     original's colour and cover softened by a texel and upscaled smoothly
     (the sixteen bands and the stepped outlines go), with a domain-warped
     fractal structure laid over that keeps its mean cover and fine ridged
     filaments in its light; where a body or rock stood, the gas behind it
     is filled from about it.
   - **The asteroid field's rocks**, found by their hue: their outlines
     rounded off their texel steps and kept sharp at the new resolution,
     half their light made again from their own shapes under the sun.
   - **The galaxy's specks**: each small isolated speck drawn as a crisp
     point of its colour where it was.
   - **The sun**: its flare made again from its measured profile (the mean
     cover of each of the original's rings) as one smooth corona, a hot
     core and its five rays both ways, without the sixteen rings.
4. **Deterministic and cached**: the generator uses integer hashes,
   periodic noise, the four operations and `sqrt` (the crate's test refuses
   a transcendental); each image is kept in the texture cache by a digest
   of the generator's version, the recipe, the face, the size and the
   original's bytes. Nothing is committed but the recipes.

## Measured

On the share, `imports/remake/world/s11/`: `census-1/` (the images, the
faces, the contact sheets), `trial-1/` (each face's image archive against
remade, from the generator alone), `renders-2/` (self-tests at 1920x1080
from the owner's flight environment, the base build of the launch commit
against this one: the opening view and four turns of the free camera, b to
the four moons and the sun, c to the asteroid field, d to the brown planet,
e carried off the deck toward the sun), `sheets-1/` (before and after, 1:1
crops), `vr-1/` (the headset stand-in at 2,364 a side).

- **Classic: 0 pixels** against the base in every frame of spa1, spa2 and
  spa3, opening and turns (RGB); sig2 and mcc1 (whose sun is `MCC1SUN`) 0
  in both presets.
- **Enhanced with `MERCS_SPACE_BODIES=archive`: 0 pixels** against the base
  in every frame of the three stations; spa3's default too (no dome).
- **Enhanced, default**: 0.45 to 0.73 million pixels change in the hardware
  frames of spa1 and spa2 (the approved change); the software frames do not
  change.
- **The nearest fetch**: this build against the base, both under it, 0
  pixels (the device declines the bodies); the must-differ control (this
  build's nearest against the base's linear) differs in 13.4 million.
- **The made images keep the originals' light**: the gas-only images'
  mean cover and light are within 3 % of the originals' (`SPA1OBJ1` 0.256
  against 0.259 cover; `SPA1OBJ6` 0.0112 against 0.0113 light); the bodies'
  change with their phases.

## Consequences

- Enhanced's spa1 and spa2 skies change where the dome's faces are; spa3
  (no dome) and every other scene draw as before, and Classic draws as
  before to the pixel. With `MERCS_SPACE_BODIES=archive` Enhanced draws as
  the base to the pixel.
- `mercs_render::device::SkyFrame` gains `bodies: Option<SpaceBodies>`; a
  full literal of it needs the field. `RemadeSky` gains `bodies`.
- One more full-viewport draw a view on spa1 and spa2 under Enhanced (up to
  eight ray-plane tests and texture fetches a clear fragment); a 1,024-texel
  array of six or seven layers with their levels (about 37 MB on the device
  for seven); made at a mission's first load (seven 1,024-texel images from
  128-texel originals) and read from the texture cache after.
- The software rasteriser (the self-test's CPU frames) draws the original's
  faces, as it draws no remade sky.
- Nothing reaches the simulation, a save or a recording; no `RULE` version.

## Questions for the owner

- The planets lit by the dome's sun show phases the original never painted
  (the four moons as crescents, their night sides dark against the nebula).
  Keep the sun's light, or light them from the eye as the original painted
  them (`MERCS_SPACE_BODIES_SUN=eye`)?
- spa3 has no dome in either build, so it has no planets or nebulae, only
  the stars. Should it get some (a new departure), or stay bare as both
  originals have it?
- `SPA1OBJ4`'s moons are painted a little taller than wide; they are drawn
  as such ellipsoids, keeping the original's outlines. Round them?

## Amendment: the moons round on the sky (P12, wave 5 stage 10; built, unflown)

The owner's answers to stage 9 ("2026-10-21, night"): Q16, the moons'
shape, "Round."; Q15, their light, "Keep." No `RULE` byte; drawing only.

**What the eye saw.** The dome is re-centred on the camera across, with
its height held, so from spa1's deck the eye stands about 200,000 units
above the dome's centre. The moons' outlines were carried through their
face's texels and corners as the deck sees them (P12's
`imports/remake/world/p12/tools/sky_aspect.py`, on S11's census of the
faces). Measured that way, they stood taller than wide:

| Body | Taller than wide, from the deck |
| --- | --- |
| `SPA1OBJ4`'s four moons | 1.28, 1.36, 1.33, 1.41 |
| `SPA1OBJ3`'s moon | 1.19 |
| the brown planet | 1.11 |
| the violet planet | 1.03 |
| the blue planet | 1.01 |

That is the painted ellipses (1.23 to 1.34 in the image) made worse by the
face's own stretch (its rows' texels 8 % longer than its columns'). The
self-test renders agree: lit from the eye, the four moons measured 1.30 to
1.42 on the screen.

**Decision.**

1. **A body may be drawn round** (`celestial::Body::round`; S11's
   recipes mark `SPA1OBJ4`'s four moons and `SPA1OBJ3`'s moon).
   - Its outline is the ellipse in the image that the sky shows as a
     circle, from the eye the face is given (`celestial::Face::corners`,
     the face's corners about the eye). `Outline::drawn` computes it from
     `celestial::sky_metric`, the image's measure on the sky at the
     body's centre.
   - Its area on the sky is the painted ellipse's there, so its size is
     kept, as are its centre, colours, markings and light: the dome's sun
     still gives Q15's crescents.
   - The painted ellipse still decides which of the original's texels are
     the body's, so the gas behind it is filled as before.
   - Where the round outline would pass its face's edge, its centre moves
     in by the least that keeps it whole, and its size is kept
     (`Outline::on_the_face`). `SPA1OBJ4`'s right moon moved in 2.45
     texels, 8 pixels on a 1080p view (0.48 degrees); without that, its
     right edge was cut straight. Since the follow-up below, a body's
     atmosphere is kept on the face with it, and the blue and violet
     planets move too.
2. **From where the player stands**: the client gives the sky the player's
   height before it is built (`sky_remade::celestial::set_eye_height`,
   from `main.rs`), and the faces' corners about that eye. On the deck
   that is 201,000; a jump moves the measure by under 1 %.
3. **`MERCS_SPACE_BODIES_ROUND`**:
   - `all`, the default since the follow-up below: every planet and moon;
   - `moons`: the bodies the recipes mark (P12's first default);
   - `painted`: S11's outlines, as before (the control).

   `MERCS_SPACE_BODIES=archive` draws the archive's panels as before.
4. `CELESTIAL_GENERATOR_VERSION` is 5, so every cached body is made again
   once (versions 2 to 4 never shipped).

**Measured** (P12's report; `imports/remake/world/p12/`):
- Lit from the eye, the four moons' outlines fitted from the pixels went
  from 1.42, 1.35, 1.31, 1.30 taller than wide to 1.012, 1.007, 1.011,
  1.014. Their areas on the screen stayed within 0.3 %.
- Classic: 0 px against the base in every spa1 and spa2 case.
- `MERCS_SPACE_BODIES_ROUND=painted`: 0 px against the base.
- The opening view: 0 px (the moons' face is not in it).

### Follow-up: every body round (P12, after the pick; built, unflown)

The owner, on P12's questions: "yes round the planets too, the half-degree
moon shift is fine" (and "yes to billboard halo at 0.55").
`MERCS_SPACE_BODIES_ROUND`'s default is now `all`: the blue, brown and
violet planets are drawn round from the player's height too, by the same
rule. Each keeps its area on the sky, its colours and markings, its
atmosphere (drawn about the round limb) and the dome's sun, and its centre
except where it must move in to stay whole on its panel.

**The panel's edge, atmospheres included.** `on_the_face` now counts a
body's atmosphere (its halo, `width` times the radius beyond the limb) with
its outline. Where the panel's span cannot hold all of it, the body is
centred in the span, so what is cut is cut evenly.
- **The blue planet** cut its halo straight at its panel's right edge
  (image x 123.0) even as S11 painted it. Round, it would have cut the
  limb itself. Its outline with its halo (2.9 texels) is 124.5 texels
  across, against a span of 124. It is centred across, so it moves 3.5
  texels left and 1.76 up: 0.77 degrees. A quarter texel of the fading
  halo's outer edge is left off each side.
- **The violet planet**, round with its halo, passed its panel's right
  edge (x 125.95) by 0.85 texels. It moves in by that: 0.37 degrees.
- **The brown planet and every moon** (no atmosphere) are not moved,
  except `SPA1OBJ4`'s right moon (above).

From the face geometry at the player's height (201,000 on both stations;
P12's `tools/round_check.py`, the law again in Python):

| Body | Taller than wide on the sky, before | after | Area on the sky | Moved in |
| --- | --- | --- | --- | --- |
| the blue planet | 1.008 | 1.000 | kept | 3.5 and 1.76 texels (0.77 degrees) |
| the brown planet | 1.111 | 1.000 | kept | none |
| the violet planet | 1.025 | 1.000 | kept | 0.85 texels (0.37 degrees) |

Measured from the pixels, lit from the eye, each outline carried to the
sky's tangent plane at its own centre before the fit (P12's
`tools/measure_bodies.py`; `imports/remake/world/p12/planets-2` for P12's
picked build, `planets-3` for this one):
- the blue planet: 1.030 to 1.026;
- the violet planet: 1.023 to 1.004;
- the brown planet: 1.103 to 1.006.

Their areas on the screen moved by -0.7 %, +0.8 % and +0.4 %. The blue
planet's residual 2-3 % is the fit's own: by the geometry its painted
outline is 1.008, yet it measures 1.030, its halo cut on one side. Now
its edge is whole.
- Classic: 0 px in every spa1 and spa2 case.
- `MERCS_SPACE_BODIES_ROUND=moons`: 0 px against P12's picked build, from
  both starts and every view.
