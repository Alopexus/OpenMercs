# ADR 0218: The water answers a Mech, and a second look of the water

- Status: **Built behind levers, the default unchanged**, 2026-11-24 (branch `fleet/water`,
  from `fleet/fixes-29` `1bb98913`). **Unflown; the owner has picked nothing yet.** No `RULE`:
  nothing in the simulation changes, and a Mech moves and heats in the water as it did.
- The owner's words (2026-11-23): "I'd like to see water that visibly responds to the mass of a
  mech splashing down into it or wading through it (ripples and movement) ... the main focus is
  on improving the aesthetics of the water, rivers and lakes." In the session's prompt: "Water
  that visibly answers a Mech: ripples and movement where it wades, a wake behind it, and a
  splash that leaves waves when it drops or falls in, bigger for a heavier Mech. Show me a light
  Mech and a heavy one side by side." Mid-session (2026-11-24): "if you'd like to completely
  recreate the water shader, I'm certainly not partial to the current one and would be keen to
  see if you could create a better whole-new shader/effect that better meets the spec of the
  plan." Earlier, still open: the water is "a bit too dull at night (bet2, bet4) ... more
  reflective of the night sky".

## Context

Measured before anything was changed (`--probe water-review`, below; `notes/water.md` in the
fleet's folder has every command).

- **The surface never answered anything.** A wading Mech threw a spray at its feet and a
  landing threw a splash (billboard puffs, `wading.rs`); the water itself was two octaves of
  value noise riding downstream.
- **At night it was a black sheet.** The reflection took the sky as two colours, the zenith's
  and the horizon's; on bet2scn1 the sky above is cloud and stars and the lake under it shows
  neither.
- **Its cost on the GTX 960 had never been written down.** At 1920x1080 from the cockpit, four
  runs of 20 s a cell, the water drawn less `MERCS_WATER=off`: the whole frame 0.40 to 0.60 ms
  longer (bet1scn1's start 20.10 to 20.70 ms; dou1scn1's 18.10 to 18.50; bet1scn1 stood in a
  lake 18.60 to 19.20), **nearly all of it CPU**: the mesh rebuilt about the eye every frame
  (`sprites: water` 0.28 to 0.39 ms, `device: up water` 0.06). The GPU's row `world: water`
  was 0.00 to 0.07 ms.

## Decision (what is built; each part his to pick)

### 1. The marks: what disturbs the water (`MERCS_WATER_MARKS=on`)

The brief's cheaper way: the disturbances are events the client already holds, summed in the
water's shader. No texture and no state, so a replay and a net client draw the same water, and
every view (the chase camera, the cockpit, a headset's two eyes) shares them.

- **A footfall in the water** (the planted walk's footholds, where each foot came down) leaves
  a ring of waves: 5 to 15 cm high, a wavelength of 1.0 to 1.9 m and a life of 2.6 to 4.2 s
  from 20 tons to 100, half as high again at a run.
- **A wading Mech sheds a ring** from where it stands every 2.2 m of its way and at most four
  a second, each spreading at 0.31 of the Mech's own speed (the sine of 18 degrees, within 1.5
  to 5 m/s), so the rings behind it stand in a wake that widens at one angle whatever its pace.
- **The water round its legs is churned**: fast noise within 2.5 to 5.5 m, with foam, low when
  it stands and stronger the faster it wades.
- **A splash leaves rings** (`wading::Splashed`): a shot's by its splash's width; a Mech's by
  its tons and how fast it came down (taken from its last tick in the air; a fall's from 20 m
  is 22.7 m/s), 14 to 44 cm high at 12 m/s, with two weaker rings 0.55 s and 1.2 s behind the
  first as the water closes over where it went in. A Mech going down in the water (a topple, a
  wreck) is taken at 7 m/s.
- **In the shader** (`marks_at`): a ring is a packet of waves behind a front, sharp ahead of it
  and trailing off over a width that grows with its age, fading over its life and as it
  spreads; the marks' slopes tilt the normal, their crests take a little of the sky, and foam
  rides the young fronts. The nearest 48 to the eye within 400 m are handed to a view
  (`WATER_MARKS`); with none the count is zero and the path before runs.
- Levers: `MERCS_WATER_MARKS_TUNE=height=,length=,life=,wake=,foam=,churn=,mass=` (each a
  scale, 1 unset; `mass=0` makes every Mech a 60-tonner) for his rows;
  `MERCS_WATER_MARKS_STRESS=<n>` (n rings round every view's eye, for timing);
  `MERCS_WATER_MARKS_TRACE=1`.

Files: `crates/mercs-client/src/water_marks.rs`, `hardware/water.wgsl`, `hardware/water.rs`,
`wading.rs` (`Splashed`, `Thrower`), `main.rs` (the Mechs in the water gathered beside the
atmospherics'), `crates/mercs-render/src/device.rs` (`WaterMark`, `WATER_MARKS`).

### 2. A second look of the water (`MERCS_WATER_LOOK=2`)

A new fragment, `fs_second`, beside the first in `water.wgsl` (`fs_main` is untouched; the
pipeline takes its fragment by the lever), on the same sheet and the same frame.

- **Waves**: five trains from 7 m to 0.7 m, each its own way about the flow at the pace water
  carries a wave of its length, their field bent at two scales, rising and falling in gusts.
  Their slopes are summed exactly. A train is left out where it is shorter than four of the
  pixel's own footprint on the water, so far water and water seen at a glance is calm (the
  first cut faded by distance alone and drew a moire across a lake).
- **The sky in it**: the gradient as before; the sun's or the moon's light as a rough
  surface's glitter (Beckmann's spread, roughness 0.21, broken into twinkling points); and
  **the sky's own clouds, stars and disc** (`SkyRemade::reflected_more`, `WaterSky`), so a
  lake at night carries the sky.
- **The body**: light absorbed along its path through the water (1.25 a metre), so a shallow
  shows its bed and the deep is dark; the scattered colour green in the shallows and
  blue-black in the deep, brighter on a wave's face turned to the sun.
- **The shore**: a line of foam lapping where the water thins to nothing.
- The marks, as in the first look.
- Lever: `MERCS_WATER_LOOK_TUNE=waves=,glitter=,shore=,clear=`.

### 3. The instrument

`--probe water-review <scene>` (`probe/water_review.rs`): cameras taken from the river alone
(the ford: the course's step nearest the spawn with water 200 m either way; the lake nearest
it), and acts by `MERCS_WATER_REVIEW`: `stills`, `ford`, `wade`, `drop`, `hot`, `shots`. An act
but `stills` is a clip. The Mech is `--mech`'s, so a light and a heavy one are two runs of the
same pictures. It steps the client (`Simulation::step(client, ..)`): its first version stepped
the Session under it and threw no splash.

## Evidence

- **Row one proven**: bet1scn1's thirteen stills from the build before the marks and from this
  head with no lever set are identical to the pixel in eleven; the other two differ by exactly
  the pixels two runs of the build before differ by (354 and 7: plants on the far bank
  arriving at different moments). `scripts/same.py`, `where.py` in the lane's scratch.
- **Mass reads**: the Jenner (35 t) and the Atlas (100 t) dropped from 20 m into bet1scn1's
  lake, wading its river and fording it, side by side, in three rows (what he sees now, the
  first look with the marks, the second look with the marks):
  `<imports-share>\remake\world\water\show\`.
- **Unit tests** (16, `-- water wading`): mass in a footfall and a splash, a wake's count and
  speed, a standing Mech sheds none, the view's nearest 48, the block's layout against the
  shader's struct; the shader validates with naga.
- **The GTX 960** (1920x1080, the cockpit view, bet1scn1; the first three columns four runs
  of 20 s a cell at `e44225e7`, the second look's two runs at `2840bbfb`; the lake is the
  dearest place, the water round the whole view):

  | stood | today's water | + its own marks | + 48 rings (the cap) | second look | second look + 48 rings |
  | --- | --- | --- | --- | --- | --- |
  | on the river's bank, `world: water` | 0.00 ms | 0.00 | 0.06 | 0.03 | 0.09 |
  | in the river | 0.01 | 0.01 | 0.06 | 0.04 | 0.09 |
  | in a lake | 0.08 | 0.12 | 0.51 | 0.33 | 0.78 |
  | in a lake, the whole frame | 19.20 to 19.30 | 19.30 | 19.70 | 19.45 | 19.95 |

  So the marks cost nothing where nothing disturbs the water, 0.04 ms for a Mech's own churn,
  and 0.43 ms at their cap of 48 rings in a lake; the second look costs a quarter of a
  millisecond more than the first in a lake (its first build, before the footprint fade and
  the rough glitter, 0.27 ms). The first look with no lever set times as it did before the
  marks (0.078 ms against 0.073). These are from the cockpit, where the dash covers the lower
  view; a chase camera over a lake shows more water and will cost more in proportion. Not
  measured there.

## After his first look (2026-11-24): the research, the slope map, a heavy body

His words on the first rows: "1. They're a good start, but the splash is still a bit lacklustre.
It's fine for weapon impacts, but for the mass of a mech hitting the water or wading through, we
need something more. 2. The new one is moving in the right direction, but it still looks very
artificial and 'video-gamey' currently. I quite liked the sun reflections off the original water
shader and that's not present in the new one. Perhaps it would be worth investigating several
fast and efficient realtime water shaders online before proceeding further."

**The research** is `notes\water-research.md` in the fleet's folder (one agent, read-only, the
sources read where they would load and each claim marked). What it found that changed the build:

- The glitter went because the second look's normal was too smooth. Measured water (Cox and
  Munk) has a root-mean-square tilt of 6.6 to 13 degrees; the first look's tilt of up to 18 sat
  in that range and five sine trains do not. A rough normal under a narrow lobe draws separate
  points of light; what distance filters out of the normal is added to the lobe's width.
- A small generated map of slopes, sampled in a few layers at scales that share no factor, holds
  far more waves than any sum a pixel can afford, and its samples cost less than the noise the
  sum paid. A lake's waves are 1 to 3 m long, not 7. Gusts do most of the rest.
- A splash's time is its size: a 10 m crown is 2.9 s in the air, mist hangs 3 to 5 s, foam 5 to
  10 s. Fine spray reads as large and a few big drops as small. A wake's waves run at the square
  root of g times the depth.

**Built on it** (`5ffad7df`, the defaults unchanged; section 2 above describes the second look's
first build, which this replaces where they differ):

- **The second look's waves** are three layers of a slope map made once (`water.rs`,
  `slope_map`: 64 waves a 256-texel tile, each a whole number of cycles so it tiles, 3 to 40
  cycles with the most slope at 8, root-mean-square slope 0.11; nine levels), their tiles 19 m,
  11.7 m and 4.5 m, each turned and riding its own way over water that drifts downstream. Gusts
  scale the two finer layers between 0.35 and 1.2 in patches thirty metres across. The sine
  trains are gone.
- **The glitter** is a lobe as narrow as the first look's glint (a slope variance of 0.0014) on
  that normal. The map's third channel is the mean of the slope's square, so a coarser level
  knows what it averaged away, and that is added to the lobe: near water sparkles, far water
  carries a sheen, and neither shimmers.
- **Foam** (both looks) is whiter, mottled from the first and ragged at its edge, and there is a
  third mark, a patch of foam that spreads, breaks into flecks and is gone: where a Mech went in
  (6 to 12 s by its tons) and shed along a wading Mech's way as its white wake (3 to 6.5 s). A
  view takes 64 marks.
- **A Mech's entry** (`PlumeKind::Plunge`, under `MERCS_WATER_MARKS=on`): a crown of fine
  streaked drops thrown out and up (three sets of 48), the column that rebounds behind it, mist
  that hangs and a surge of mist rolling out along the water; 10 m across and 5 m high for a
  light Mech stepping in, 30 m and 26 m for an Atlas dropped from 20 m; timed as a thrown thing
  is. The spray round a wading Mech's feet is by its tons, with a burst at each footfall, and
  its rings spread at the square root of g times the depth, so a walk pushes a broad wake and a
  run trails a narrow one. `MERCS_WATER_MARKS_TUNE` gains `splash=`, `spray=`, `trail=`.

**Evidence**: the second rows, `<imports-share>\remake\world\water\show2\` (what he
sees now over the new water: the Jenner beside the Atlas at the drop, the wade and the ford; the
hot Mech; the shots; stills by day, by night and on out1). 37 unit tests (`-- water wading
plumes`): the slope map tiles and keeps its roughness in its coarsest level. The GTX 960, as the
table above (two runs of 20 s a cell at `5ffad7df`): the second look in a lake **0.18 ms**
(its sine trains 0.33; today's water 0.08), on the river's bank 0.02, stood in the river 0.02;
with 48 rings round the eye 0.68 ms in a lake (the first look with them 0.57). So the slope map
is the cheaper look as well as the more natural one.

## His picks, and the marks' window (2026-11-24)

His words on the second rows: "1. Yes. The new water reads as much more natural now and the
sun's glints are looking great. 2. It's wake looks good, I'll take a closer look at it tomorrow
but I'd say that it's good enough for now and we can tune further later if needed. 3. Yes
please." (3: the marks drawn once a frame into a small texture, before the steam.)

- **The second look and the marks are the defaults** (`d384c23b`). `MERCS_WATER_LOOK=1` and
  `MERCS_WATER_MARKS=off` are the water before this ADR. The wake's tuning is left for his closer
  look. A default of what is drawn has changed: the GPU half of the archive suites is due
  before a flight build, on his word.
- **The marks are stamped into a window** (`8322ca56`; `hardware/water_marks.wgsl`): once a
  frame, a quad a mark, summed into 1,024 texels over 256 m about the frame's first view's eye
  (rg the slope, b the foam, a the height), and the water's shader reads it with one sample
  where it summed up to 64 marks at every pixel. The window is cleared and drawn anew each frame
  from the marks' own ages, so it holds no state and a replay draws the same water (the research
  proposed a foam channel decayed from frame to frame; the foam's patches carry their own ages
  and need none). A frame takes 256 marks within 140 m.
- **The GTX 960** (`r2\batch-w4.out`; two runs of 20 s a cell, the cockpit view), `world: water`
  with the stamp's pass charged to it:

  | stood | first look | + 48 rings | second look | + 48 rings | the loop at `5ffad7df`, second look + 48 |
  | --- | --- | --- | --- | --- | --- |
  | on the river's bank | 0.01 ms | 0.07 | 0.02 | 0.08 | 0.09 |
  | in the river | 0.01 | 0.07 | 0.02 | 0.08 | 0.09 |
  | in a lake | 0.08 | 0.15 | 0.18 | 0.25 | 0.68 |

  The 48 rings cost 0.06 ms wherever the eye stands, where the loop cost 0.5 ms in a lake.
- Seen: the Atlas's drop and wade from the stamped build beside the loop's, the same cameras:
  the same rings, foam and wake, the foam's edges a little softer at a quarter of a metre a
  texel.

## Steam where a hot Mech cools (the session's task 2)

His ask (2026-11-23): "steam rising from the water if a mech is cooling it's heatsinks within
the water". Built (`f2de5f37`, `df2d106c`, `4c8e510d`; `atmospherics.rs`, `Look::Steam`):

- A Mech steams by how far its heat is from 40 (where the best AI pilots leave the water)
  toward the overheat threshold (80), times the share of its cooling the water gives it against
  the most it can (`water_cooling::MOST`, at 2 m deep). Puffs leave the waterline round its legs
  (1.5 m out for the lightest, 4 m for an Atlas), one every 7 ticks at its least and every 2.5 at
  its fullest, rising and carried by the wind as the vent's haze is. The churn round its legs
  seethes with it. Friend and enemy alike. It changes no heat; the HUD's COOLING cue is as it
  was.
- **His picks of the rows** (`show3\steam-how-{hot,thick,high}-*.mp4`; 2026-11-25): "1. as
  built. 2. thick 0.75 (between 0.5 and 1). high 1. 3. The steam shouldn't be visible inside the
  cockpit, but beyond the canopy it should be visible. perhaps make it thinner from your own
  mech. 4. Yes, however I'll need to author the audio for this later." So: from 40, thick 0.75,
  high 1, the default (`MERCS_WATER_STEAM=off` draws none; `from=`, `thick=`, `high=` move it);
  the player's own Mech's at 0.45 of another's cover (0.7 since his pick of the seat's rows,
  below), in the chase view too (the puffs are made
  without knowing the view); no puff nearer the eye than the plumes' near fade (1.5 m, whole
  from 6 m). Seen from the cockpit and timed on the GTX 960 in the next section.
- The hiss waits for his audio.

## The steam from the seat, and what it cost (2026-11-25, the second session)

The rows he picked from were drawn by outside cameras. `--probe water-review`'s act `seat`
(`1fe07202`) stands the hot Mech in the same deep water and draws it from its own cockpit, as
flown, beside the near camera at the same ticks.

- **As committed, none of the player's own steam is drawn from the seat.** The seat's frames with
  the steam on and off are the same to the pixel (the Catapult's cockpit looking ahead and tilted
  20 degrees down, the Timber Wolf's, the Atlas's; own 0.45 and own 1; and the GTX 960's own
  stills). The puffs start within 1.5 m + 2.6 cm a ton of the Mech's middle (3.2 m for the
  Catapult), under the pilot's eye; a puff is a billboard at its centre's depth, and the plume
  pass fades one nearer the eye than 6 m and draws none nearer than 1.5 m. So "not visible
  inside the cockpit" holds, and "beyond the canopy it should be visible" does not.
- **Where a puff does show, it shows beyond the canopy only**: with the ring moved out, the
  difference against the control lies on the sky, the far ground and the water, and is nothing
  on the dash, the panels and the screens (the cockpit is drawn in its own slice of depth, nearer
  than any puff the fade leaves).
- **It cost the GTX 960 3.4 to 3.9 ms a frame from the cockpit for those unseen puffs**
  (bet1scn1 stood in the lake and in the river, `MERCS_WATER_STEAM_STRESS=1`, two runs of 20 s
  each; `world: plumes and trails` 0.04 to 3.41 ms and 0.10 to 3.87 ms; the whole frame's median
  19.45 to 21.45 and 22.00 to 24.10 ms, its 95th percentile 21.2 to 31.2 and 25.5 to 36.8). At
  half its share, 0.64 and 0.68 ms. Some 190 billboards up to 12 m across, each over the whole
  screen at no cover.
- **The cull** (`4c93e41d`, `plumes.wgsl`): a billboard not stretched along its way has every
  corner at its centre's depth, so the fade takes all of it or none; one it takes whole is put
  past the far plane in the vertex stage. It changes no pixel: the seat's, the drop's and the
  shots' frames match the client before it, and so do the 960's three stills. (The first seat
  frame's map screen has two states between runs of one client; that is the cockpit's, and was
  there before.) **It gives back a third**: 3.41 to 2.33 ms in the lake and 3.87 to 2.69 in the
  river, the client before it timed beside it; the puffs between 1.5 and 6 m of the eye still
  cover the screen at little cover.
- **The levers for his pick** (`MERCS_WATER_STEAM`): `own=<n>` (0.45 then) and `ring=<n>` (1
  then: how far out the player's own Mech's steam starts against another's). His rows, the
  Catapult's seat and the near camera: `show4\own-steam-rows-{seat,near}.mp4` and their stills. From the seat a wider
  ring reads as a veil over the view ahead that thickens and thins, not as wisps: the puffs
  grow to 6 to 12 m across within 10 m of the eye.
- **His pick (2026-11-25)**: "Agreed, row 4": his own Mech's steam at 0.7 of another's cover,
  starting 3 times as far out (`STEAM_OWN`, `STEAM_RING`; the defaults; `own=0.45,ring=1` is the
  steam before). Another Mech's is as it was.
- **What his pick costs the GTX 960, and fewer, thicker puffs** (the same two places, the cockpit
  view, the steam at its fullest; `world: plumes and trails`, lake then river): his pick 5.04 and
  4.77 ms, the whole frame's median 19.25 to 25.95 and 21.95 to 27.95 ms. `sparse=<n>` (`bdde1d14`;
  1 as he picked) draws one of his own Mech's puffs in n at n times the cover: **one in two 2.10
  and 2.02 ms** (the frame 21.60 and 24.25), one in three 1.67 and 1.64 (21.35 and 23.60). From
  the seat the veil is as heavy and lumpier (`show5\own-steam-fewer-puffs-{seat,near}.mp4`).
  **His pick (2026-11-25, "we'll go with your recommendation")**: one in two (`STEAM_SPARSE`;
  `sparse=1` is row 4 as first picked).
- **The instruments**: `MERCS_WATER_STEAM_STRESS=<share>` makes every Mech in water steam at
  that share whatever its heat (the 960's census cannot make a Mech hot);
  `MERCS_WATER_REVIEW_TILT` tilts the seat's view.

## Not built, and open

- The scene's depth is still not read: the shore fades by the vertices' depth (5 m apart), and
  nothing refracts.
- His picks: the marks on or off by default; their sizes, lives, the wake's strength and the
  foam; the first look or the second; the second look's waves, glitter, shore foam and
  clarity.
- A shot's splash is the puffs it was (he found it fine for weapon impacts).
- A ripple field (the brief's way (b): a height field stepped as a wave, which would give
  interference and waves that turn back off a bank) was not built: way (a) reads, and costs
  half a millisecond at its cap.
- The water's mesh is still rebuilt each frame (0.4 ms of CPU on the 960; the brief's task 7).
- The marks reach nothing but the water: no wet banks, no ripples on a puddle.
