# The Enhanced sky and distant silhouettes: a prototype (N13)

Wave 4 task N13, 2026-10-05. The owner's review of wave 3
(review):

> Distant spires and other map skybox-like details are still the originals
> and need an uplift.

> **B6. Sky.** It's alright, but has the same issues that the original game
> had. For the enhanced version, I think we're better off replacing the
> existing sky system entirely with a modern sky implementation including
> more realistic multi-layer clouds and weather effects.

A bounded prototype behind its own lever, `MERCS_SKY=modern`, off by
default; Classic keeps its recovered sky. **Since wave 5's S7 it is
Enhanced's sky by default**, with N17's weather table and spires and without
the paler farther range (`Presentation::sky`; ADR 0047 decision 23). Rollout waits on the owner's
review and N08's frame budget (the plan,
N13). The decision is [ADR 0047](../decisions/0047-remade-textures.md),
decision 17; the register entry is *A modern sky under Enhanced (N13)* in
[the divergences](../divergences-from-the-original.md). Archive units are
centimetres (a hundred to the metre).

## Which distant silhouettes are sky and which are world

The census is `mercs-app/tests/integration/distant_silhouettes.rs`
(ignored, archive-backed; `MERCS_CENSUS_OUT=<folder>` writes every ring
image). It looks at the three places a far shape can come from, over all
108 mission scenes.

| Source | What draws it | Scenes | Moves with the eye? | Fogged? |
| --- | --- | ---: | --- | --- |
| **The dome's ring** (sky decoration) | sixteen upright shells, 184,518 out, 0 to 93,993 high, four 128-texel images of the planet's mountains under a banded haze (the backdrop) | 58 bound (27 distinct image sets) | re-centred on the camera: never nearer | no (the dome is left unfogged, as flown) |
| **The far scenery** (collision category `0x90`, its own tree pass with no far distance) | world geometry | **0**: no scene carries one | n/a | n/a |
| **Tall world placements** (ordinary grid-pass geometry, mostly the `*ARE*` area sheets) | world geometry | 62 with a placement topping 60 m | no, it stands in the world | yes, by the world's fog |

So **every "distant spire" that stands round the horizon in a fixed
direction whatever the Mech does is the ring**: the spires are painted into
its four images (the `sig` set's second and fourth images are narrow
needles of rock). The ring is drawn on 58 scenes; the `sol` arenas and
`buz1scn1` author a ring whose images bind nothing (S1's missing channels),
the two `spa` scenes have a space dome with no ring, and the 40 `mis*`
scenes have no dome.

What reads as a nearer skyline is **world geometry**: canyon and area
sheets (`SIG2ARE1` tops at 188 m, `MOU1ARE1` 615 m, `REC2ARE6` 1,039 m,
`BUZ1ARE8` 2,799 m, `WOL1ARE3` 3,080 m, `SPA2ARE5` 4,162 m). Those belong to
the world assets (W, ADR 0049) and the fog (N11), not to the sky: the sky
cannot uplift them, and the prototype leaves them as they are. In 42 scenes
the tallest world placement tops 150 m, in 8 it tops 500 m and in 5 a
kilometre. The census prints the tallest per scene, and
`MERCS_CENSUS_SCENE=<scene>` lists every placement of one scene over 30 m
(on `sig2scn1`, eleven `SIG2ARE1` canyon sheets topping 61 to 188 m and the
two cooling towers at 38 m; the needle-shaped rocks round its horizon are
the ring's).

## The distant-feature uplift, and how far it goes

The representative uplift is the ring itself, the one source of the
spires. The prototype keeps each map's skyline and its painted rock, so a
map is still recognisably itself, and changes how it is drawn: the
silhouette is read per column and roughened below a texel (no stair-steps
of the 1,024-column strip), the rock takes a finer grain, the key light
shades it (and lights its skyline from behind where the sun is), its feet
stand in the fog layer the ground is fogged by, and a second, paler range
behind it gives the horizon depth. It is a modest uplift and a test of the
layering, not new art: the rock is still the 1990s painting under the
grain. Real distant geometry (meshes built from each map's skyline, or
authored replacements) is the next step if the owner wants the spires
themselves remade; it would take the world's lighting and fog for free and
cost a few thousand triangles a map.

## What the prototype draws

`MERCS_SKY=modern` replaces every face of a planet's dome (eight ring faces
or more, bound or not: 65 scenes) with one pass over the sky the world
left clear. A space dome or no dome keeps the original's. A level sheet
under the eye (`skydomf`'s mist on the `wol` maps) is kept and drawn as
the original's.

**No day/night cycle.** Every term is fixed by the mission's own records:

| Term | Read from |
| --- | --- |
| Zenith | the mission's `sky` fill (`SKYGND.PAR`), at 0.8 in linear light; a mission with no fill takes the key light's hue (night: near black) |
| Horizon | the world's fog colour where the mission fogs; otherwise the fill lightened toward the key light |
| Sun or moon | at the key light (`wa`, L1), against its direction of travel, in its colour: the sky's sun is where the world's shading says it is. A night scene (`authored_night`, the windows' rule) draws a moon there, and stars |
| Low clouds | the dome's own cloud sheet: its height (113,651), its mean cover (0.47 on `sig`), drifting the way the original scrolls it (`skyAnim` carried through the sheet's coordinates) at a quarter of the speed (`MERCS_SKY_WIND`); no bound sheet, no low layer (`gra`, as the original draws none) |
| Upper clouds | new: a broken layer at 3.5 km, streaks at 8 km |
| Distant range | the ring's skyline, read column by column (`mercs_texgen::sky::silhouette`, T5's rule), at the ring's radius and height, its rock the ring's own painted strip with a finer grain, lit by the key light, a farther range behind it, haze at its feet |
| Fog | the world's fog colour, through a layer whose height is a fixed share of the fog distance (below) |

The weather is `MERCS_SKY_WEATHER=auto` (the dome's cover, named fair,
cloudy or overcast by it), or a fixed `clear`, `fair`, `cloudy`,
`overcast` or `storm` for review.

## Two cloud techniques, compared

Both draw in the same single pass and both draw the two upper layers as
sheets; they differ in the low layer (`MERCS_SKY_CLOUDS`).

- **Sheets** (`layers`, the default): each layer is a plane at its
  height; a pixel samples a tiled 256-square image of four noise octaves
  (one a channel) twice, warped, and once more toward the sun for
  self-shadow. Thick bases darken and thin edges light through, the look
  of a cloud seen from under it.
- **March** (`march`): the low layer is a slab 600 m thick, crossed in
  24 fixed steps (each a cover sample and a 64-cube volume sample), with
  four more volume samples toward the sun at each step where the cloud is
  thick, stopping where the slab turns opaque. The step offset is read
  from the direction, never the pixel, so both eyes take the same steps.

Costs, counted rather than timed (no performance figures are taken by
workers). Samples a pixel are each sky pixel's own count, written by
`MERCS_SKY_DEBUG=taps` and read off the frames; texture memory is what the
device holds; passes are draws a view.

| | Original dome | Remade sky (T5) | Modern, sheets | Modern, march |
| --- | --- | --- | --- | --- |
| Draws a view | the dome's 19 faces through the world's pipeline | 2 full-view draws (shells, then the sky) and the faces it keeps | **1** full-view draw | **1** full-view draw |
| Texture samples a sky pixel | 1 a covering face | up to 20 by the code (8 panels, a sheet and the ring in each draw); 8 on `sig2scn1` | **mean 7.3 to 8.6, p95 9 to 11, most 12** | **mean 57.8 to 62.0, p95 78 to 91, most 98 to 102** |
| Samples a frame, two 2364-square eyes | | | **32 to 55 million** | **256 to 385 million** |
| Texture memory | the dome's 128-texel images | about 41 MB on `sig2scn1` (an 8,192 x 1,024 ring, a 1,024 cloud repeat with levels, two 512 panels) | **0.84 MiB**: the noise image with levels (341 KiB), the skyline (4 KiB), the ring's strip (512 KiB) | **1.84 MiB**: the same and the 64-cube volume (1 MiB) |

The sample counts are measured from `MERCS_SKY_DEBUG=taps` frames of
`sig2scn1` and `mcc2scn1`, looking toward and away from the sun, sky 39 to
59% of the frame (`cost/taps-report.json` on the share), and scaled to two
eyes by the sky's share. Both techniques draw only where the world left the
depth clear, so a view full of ground pays for little sky. The march costs
seven times the sheets' samples a pixel, and a 3D texture's sample is the
dearer kind; no timing is claimed here (the coordinator takes figures in a
quiet window, N08 sets the budget).

Quality, from the review frames (`main/`, `sheets-*` on the share): the
sheets give crisp, broken cumulus whose thick bases darken and whose edges
light through, and they hold their detail to the horizon through their
levels; the march gives rounder, softer heaps with real depth where the
slab is crossed obliquely, but at 24 steps its cloud edges are smooth to
the point of blur and its tops do not read from below, so at this cost it
does not look better than the sheets from a Mech's cockpit, which only
ever sees the deck from under it. **The prototype's default is the sheets**;
the march stays behind its lever for the owner to judge, and for a later
flying or high camera, which is where a volume pays.

## Rain, storm and fog: the scope

Built, visual only:

- **Storm** (`MERCS_SKY_WEATHER=storm`): a near-total low deck a quarter
  lower, the sun dimmed, the upper layers mostly hidden, and lightning:
  in about one window of 6.5 simulated seconds in four, a flash of 0.04 of
  the window lights the clouds' undersides only. It is chosen from the tick,
  so a replay sees the same flashes.
- **Overcast**: the deck at 0.86 cover, a quarter darker.
- **Fog** meets the horizon (below).

Not built, and what each would need:

- **Rain**: a precipitation layer per eye after the translucent world,
  depth-tested, streaks scrolled by their fall and the view's motion: one
  more full-screen pass a view, two to four samples a pixel; and wet ground
  (darker albedo, a sharper highlight) in the world's material shader,
  which is N12's. Neither belongs in the sky pass.
- **Lightning that lights the world**: it would change the scene light
  (L1's uniform) for a frame, an Enhanced departure in its own right, with
  a comfort switch for photosensitive pilots. The prototype keeps the flash
  in the clouds.
- **Weather that thickens the fog**: the fog's distance would follow the
  weather; that is N11's curve to own.
- **Thunder and rain sound**: the audio crate's.
- **Gameplay** (wind on a Mech, sensors in rain): none. The plan keeps
  weather visual unless agreed separately.

No mission authors weather: `SKYGND.PAR` has no such key, and the 8-bit
build reads none of the sky's keys. A storm is a lever, not a mission's,
until the owner decides how maps choose one.

**Corrected by N17**: eight missions do author weather, in a `WTHR` chunk
both builds read and draw as rain or snow about the eye (rain on three
`wol` maps, snow on three `iva` maps, a dark brown fall on `mcc3` and
`mcc6`); see what falls. The modern
sky's weather is now a table generated from every mission's records
([sky weather](sky-weather.md)); a storm stays a review lever.

## How the sky meets the fog, for N11

The world fogs linearly to the record's colour at its distance `D` (750 m
on `sig2scn1` under today's Enhanced tuning, `MERCS_FOG_TUNING=1.5`; N11
takes it to 1.25 km with a gentler ramp). The sky treats the fog as a layer
over the ground whose height is `k D`, so a ray at elevation `e` crosses
`k D / sin e` of fog and is fogged by the world's own curve at that depth:

`share(e) = F(min(k / sin e, 1))`, with `F` the world's curve (linear
today) and `k = 0.5 sin 3°` (`HAZE_DEGREES`, half fogged 3° up).

- At the horizon the sky is exactly the fog colour, as the far ground is,
  so the two meet with no seam whatever `D` is.
- `k` is a share of `D`, so the band keeps its angle when `D` changes:
  N11 can take `D` to 1.25 km and the sky's band stays 3° to its half.
  If N11 prefers a layer of fixed height in metres, `k = H / D` instead,
  and the band narrows as the fog recedes.
- **N11 must pass its curve to the sky** when it changes `F`: the term is
  `ModernSky::fog` (colour and `k`) and `fogged()` in `sky_modern.wgsl`.
  A ramp that is not linear has to be the same function in both, or the
  horizon parts at the seam.
- The distant range stands in the layer: its feet are fully fogged and
  its peaks clear, by the same formula. World geometry beyond `D` is fogged
  by the world, not the sky.
- The remade sky (T5, `MERCS_SKY=remade`) uses a fixed band of 5° of the
  fog's colour instead; it is not changed here.

**What N11 did** (ADR 0047 decision 18): the world's range is 1.25 km and
its curve `F` is `MERCS_FOG_CURVE` (`smooth` by default, `linear`, `haze`).
`ModernSky::fog_curve` carries `F` to the sky and `fogged()` applies it to
`min(k / sin e, 1)`, so the sky and the ground agree by one function. `k`
stays `0.5 sin 3°`: the band keeps its angle (half at 3° under the line and
the smoothstep, about 5° under the ease-out), because a fixed height would
narrow it to 1.8° at 1.25 km behind fully fogged distant geometry. Whether
it should be an angle or a height stays the owner's question. The remade
sky's band and the original's dome are unchanged; every curve is 1 at the
range, so the horizon seam does not move.

## N17: real geometry for the spires, and the band on the other skies

Wave 4 task N17. The owner, on N13's questions: "Real distant geometry for
the spires would also be a welcome addition", and on N11's flat silhouettes
he wanted the fog band on the original sky "as a toggle option, but a
recommended addition". The decisions are ADR 0047 decisions 19 to 21.

**The spires** (`MERCS_SKY=modern`, `MERCS_SKY_SPIRES=on` by default):
each map's skyline, read from its ring as N13 reads it, is built into a ring
of mountains by `mercs_texgen::spires` and drawn as far geometry.

- **Placed beyond the world.** About the middle of the world's faces' box;
  the inner row 500 m past the farthest world face (and at least 3 km out),
  the crest 3.6 km further, 21 rows to 4.6 km behind the crest. On the 58
  ringed scenes the world reaches 0.25 to 5.8 km from its middle, so the
  crests stand 6.6 to 9.9 km out and the tallest peaks 2.2 to 4.4 km high.
- **The painted skyline kept.** Seen from the middle, every one of the
  1,024 columns' crests stands at the painted line's elevation and nothing
  rises above it (`spires::tests`); a needle one column wide keeps its
  height. Away from the middle the range shifts as real geometry does
  (the dollies in `run-2/dolly`).
- **Drawn without a depth of its own**: after the sky, where the world left
  the frame clear, at the frame's far depth, backs culled, outermost row
  first. The world's own faces always stand in front of it (the GPU test
  `the_spires_stand_on_the_skyline_behind_the_world` keeps a near wall's
  every pixel). The order is exact between rows while the eye is inside the
  inner row, which the play area always is.
- **Lit and fogged as the world is.** The key light and the sky's ambient,
  the painted strip's rock with a finer grain, paled toward the sky's
  horizon colour over 35 km of air (sooner in the mission's haze), and the
  world's fog through the sky's layer, so the feet are the fog's colour at
  the horizon and the peaks clear (`MERCS_SKY_SPIRES_FOG=distance` fogs by
  distance alone, as the world does: at 1.25 km that is flat fog colour).
- **Budgets, counted** (`spire_packages`, `packages-1/budgets.csv` on the
  share): 32,170 to 39,960 triangles a mission (mean 35,606), 21,504
  corners of 36 bytes, at most 1.25 MB of vertex and index buffers, the
  ring's strip (512 KiB) and one indexed draw a view. No timing is claimed.
- **Packages**: `MERCS_SPIRES_OUT=<folder>` with the `spire_packages` test
  writes every ringed scene's `spires.glb` (metres) and `manifest.json`;
  the client builds the same mesh from the same function at mission load,
  so there is no package to ship.

**The band on the original and remade skies** (`MERCS_HORIZON_FOG`, on):
the modern sky's layer, drawn after the backdrop over what lies at or
beyond the world's fog distance. On `mcc4scn1`'s chase view (the city
between 640 m and 1.25 km, N11's measure) the largest adjacent-row step at
the horizon falls from 29.5 to 6.2 under the original sky and from 66.3 to
6.2 under the remade one, the modern sky's own 6.2 at the same fog. Off, the
frames are the launch base's to the pixel.

## Reproduce

- Census: `MERCS_PRJ=<MW2.PRJ> cargo test --release --locked -p mercs-app
  --test integration distant_silhouettes -- --ignored --nocapture`.
- Stills: `tools/world-review/capture_sky_modern.py` (every lever pinned,
  one client at a time) and `sky_modern_sheet.py` for side-by-side sheets.
- Clips: `tools/world-review/clip_sky_modern.py` (the shading review's
  fixed Mech's-eye camera, stepped). Two properties of that instrument: the
  probe flies the scene's own player Mech (it takes no `--mech`), and the
  original's cloud scroll is advanced by the window's and the self-test's
  frame loop, not by the simulation's step, so the original sky stands still
  in a probe clip while the modern one (driven by the tick) moves. Compare
  the original's motion in a flight, not in the clip.
- RGB controls: `tools/world-review/compare_runs_rgb.py`.
