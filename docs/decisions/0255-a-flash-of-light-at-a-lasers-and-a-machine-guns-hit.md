# ADR 0255: A short flash of light where a laser or a machine gun strikes, ranked under every other light (Enhanced, behind a lever)

- Status: **Built**, 2026-12-08 (branch `fleet/wr8-flash`). **Amended 2026-12-09** (branch `fleet/wr10-flash`,
  after the owner flew it): **on by default as `all`**, at four times `bright`'s strength as a stand-in for his
  number, with a dial he turns in flight; `MERCS_IMPACT_FLASH=off` the flown build's frames. **Amended again**
  the same evening (branch `fleet/wr10-flash2`): a glow at the strike that the bloom takes and the surfaces'
  share held, so the flash reads brighter in the beam's colour as the strength rises; and a destruction flash
  behind `MERCS_DESTRUCTION_FLASH=on`. **Amended a third time** 2026-12-10 (branch `fleet/wr12-flash3`, after
  checklist 9): the flash by weapon class, every class `clamped` by default, the large lasers over the medium over
  the small, a flash for the PPC's, Gauss's, autocannons' and missiles' hits, `MERCS_IMPACT_FLASH_LOOK=flown` the
  flown flash whole; the destruction flash brighter, whole at once and fading over 0.1 s. **Amended a fourth
  time** 2026-12-12 (branch `fleet/wr13-flash4`, after checklist 10): the destruction flash gone by his dial's
  0.4 s, still behind its lever (0.6 ms on the GTX 960 while it burns); `MERCS_DESTRUCTION_FLASH=radiate`, a
  front of light that leaves the wreck and fades. **Amended a fifth time** 2026-12-12 (branch `fleet/wr13-flash5`,
  his word that night): `MERCS_DESTRUCTION_FLASH=pulse` and `pulse-radiate`, the destruction flash as a few rapid
  pulses picked by a seed from each destruction, with a cap on full-depth pulses for photosensitive players; a
  lever, off by default. See the amendments at the end. The picture only: no rule, no ruleset field, nothing of the simulation moved; every recording
  replays as before.
- The owner's wish (the go-live plan of 2026-12-07, item 13, in scope by his word of 2026-12-08): "a flash of
  light where a weapon strikes". The plan: "Brightness and reach, from stills. Whether the flash lights the
  Mech that was hit or only the ground around it" are his to decide.
- Related: ADR 0239 (the debris's impact pictures; its sixth part, the echo, `MERCS_IMPACT_ECHO`); the light
  picker (`light_pick.rs`: `MERCS_LIGHTS_GROUPS`, `MERCS_LIGHTS_MERGE`, `MERCS_LIGHT_PICK_STATS`); ADR 0052
  (the falloff law under Enhanced).

## What was there (read before designing)

Every explosion carries a flash and a fire's flicker (`Blast::light`: 4.0 at the flash over 0.15 s, reach
15 to 60 m by its width), so missiles, autocannon shells, PPCs and the Gauss light their impact. A laser bolt
and a tracer carry a light while they fly (`bolts::lights`). **A laser's or a machine gun's hit (`HITS`:
effects 0, 1, 2 for the large, medium and small lasers, the pulse lasers among them, and 5 for the machine
gun's and the AMS's rounds) offered none.** The flamer has its fires' lights.

The frame's lights are gathered by source in `Client::tagged_lights`, then `point_lights_about`: the census;
`merged` (`MERCS_LIGHTS_MERGE`, off on Windows); `gathered` (`MERCS_LIGHTS_GROUPS`, 30 on Windows, 4 on
Android and macOS: the nearest pairs joined while more are left); then `pick` (under the falloff law and
more than 32): by strength times the share of the view its reach fills, two places held for the player's
shots, the kept in the frame's order. Every GPU pass takes the first 32. **The city's street lamps are not
among them**: they go by their own channel (`device.set_lamps`, `dressing::street_light`), so no point light
can push a lamp out. A fire (a wreck's, a brand's, a flamer's, a plume's, a burning tree's) is in the 32 and
ranks by its weight like any other.

## What moved (the client's picture, behind the lever)

New `crates/mercs-client/src/debris/flash.rs`; `Debris::observe` records a flash for each hit it draws (a
card's or an echo's), `Debris::flash_lights` offers them, `light_pick::after_the_rest` ranks them.

- **The flash**: a point light (the falloff law) 60 units out from the surface struck, in the bolt's own
  colour (the laser's palette colour; a round's a muzzle-flash yellow at 0.6 of a large laser's peak; a
  medium laser 0.8, a small 0.6), **full for 0.05 s (three frames at 60 Hz), then fading straight down to
  nothing at 0.1 s**.
- **Merged**: flashes alive at one moment that stand within **15 m** (1,500 units) of a group's first are one
  light at their middle by strength, their colours summed and **held to 1.5 times one flash's peak**; at most
  8 groups a frame, the newest. A machine gun's dozen rounds on one spot are one flash.
- **Ranked under every other light**: the flashes are offered after the rest has been merged, gathered and
  picked, into the places the rest left of the 32, the strongest first by the picker's own weight. The rest's
  pick is made before a flash is looked at, so no fire, blast, beacon or bolt loses its place to one. The
  blast's shadow-casting light, added after, pops the last light when 32 are full: a flash then.
- **The lever `MERCS_IMPACT_FLASH`**: `off` (**the default**); `ground`, a hit on the ground, a wall or a
  building or a vehicle (a vehicle's face is a building's to the debris) flashes where it struck, and **a hit
  on a Mech's armour does not flash**, so the Mech hit is not lit by its own hit (a miss beside a Mech still
  lights it); `all`, every hit flashes where it struck, lighting the Mech hit. **`MERCS_IMPACT_FLASH_LOOK`**:
  `soft` (peak 1.5, reach 8 m: about a tracer's light) or `bright` (3.0, 15 m; an explosion's flash is 4.0 over
  15 to 60 m).
- Under Classic (the debris off) and the original's box law none is offered. No shader, uniform or vertex
  layout changed: off draws the old shaders' text with the old lights.

## Measured

**Off is today's frame.** The staged heavy fight (`--probe debris-review bet1scn1` with
`MERCS_DEBRIS_REVIEW_COST_FIRE=1`: three Mechs killed 30 m ahead, burning, and every quarter second a volley of
two large lasers, four machine-gun rounds, an AC/20, an AC/5, a PPC, a Gauss slug, flamers and LRMs) on the
3090: five whole frames of the flown build `wr7-1-785c7d49` and of this build with the lever unset are equal to
the byte. No shader's text changed. The 11 replays match every checkpoint and the soak's fingerprint is
`0x59a0704d2ca632d2`.

**Fires keep their place** (`MERCS_LIGHT_PICK_STATS=1`, four runs, two each way, in 120-frame windows): the
lights kept other than the flashes were 3,413, 3,600 and 3,600, of them the 200 m ones (the effects' and the
fires') 364, 715 and 1,426, the same with the flashes on and off; the flashes offered 131, 82 and 0 and taken
111, 71 and 0. The Windows gathering (30) leaves two of the 32 places free in that fight; the flashes fill
them and nothing else.

**Cost on the 3090** (1920 x 1080, the GPU's own rows, the mean of two runs each way, the order reversed in the
second pair): the sum of rows 14.36 ms with the flashes (`all`, `bright`) against 14.16 without; the runs'
order alone moved every row together by up to 0.8 ms (14.74 / 14.19, then 13.98 / 14.14). The rows that take
the lights: relief ground 0.458 / 0.441, props 0.776 / 0.746, remade Mechs 0.421 / 0.400, the cockpit 0.212 /
0.207. Nothing above the runs' spread: at most two lights more of the 32 every lit pixel already walks.

**Stills** (on the share, `<imports-share>\remake\world\world-remake-8\flash`; the
`superseded-*` sheets are the two `ground` placements below): tra3scn1 at night, a medium laser on a building
(the SPARE PARTS target) and the ground before it: a pool of the beam's red on the ground, wide at `bright` (15 m), full
for three frames and gone by the sixth (the strip, +0 to +18 steps). By day in the staged fight the flashes
are lost in the fireballs (375 pixels at most differ by more than 12 levels). sig2scn1 by day, a large laser
on the player's Catapult: `all` lights the struck Mech's legs red for the flash; from its seat the world in
view is unchanged (the cockpit's screens differ between every two runs, the flash's or not: not whitened).
`ground` was tried twice as a light beside the Mech hit, and both failed on that hit: on the simulation's
support under the hit it stood 69 m under the canyon floor drawn there (the trace `MERCS_IMPACT_SPARKS_TRACE=1`
prints each hit's flash) and lit nothing; at the hit's height and 0.8 of the reach out it lit the Catapult's
torso and pods red. A point light cannot leave out the Mech it stands beside, and a light kept off one pass
would need a mask the shaders do not have (their text is not changed here), so under `ground` a hit on a
Mech gives no flash.

**Cost on the GTX 960** (the plan's own measure; the R2 under its lock, the same staged fight, 1920 x 1080, this
build copied there and warmed, two runs each way in the order warm, off, all, all, off, warm): the GPU's busy
time 30.07 ms off against 30.12 with `all`, `bright`: **+0.05 ms (+0.2 %)**, the off runs 0.06 apart. The rows
that take the lights: relief ground 7.606 / 7.643, remade Mechs 1.061 / 1.070, props 2.793 / 2.797, the cockpit
0.951 / 0.950.

The timings and stills but the last `ground` frames were taken with this branch's build before its last two
changes (clippy's three findings in `flash.rs`, and `ground`'s rule for a Mech hit), which leave `off` and
`all` as they were.

## What he picks

On or off; `ground` or `all`; `soft` or `bright` (brightness and reach together).

## Not measured

- The machine gun's flash in a recorded flight: none of the recordings read carries a machine gun's hit (the
  impact lane's census of twelve found none); it is seen only in the staged fight, by day, among fireballs.
- `ground` as built (no flash on a Mech hit) is proven by the code and the trace's words, not by a still of
  its own after the change: its frames on a Mech hit are `off`'s by construction.
- A pulse laser's stream and the AMS by name: they share the lasers' and the round's hits (`HITS`), not
  framed apart.
- Android and macOS: not run. Their gathering keeps 4 lights for cost (the owner's word of 2026-12-01), and the
  flashes are offered after it into the 32's free places, so there up to 8 flashes would add to the 4. Before
  the flash is a default on those, it wants the phone's and the M2's figures, or a cap at the gathering's
  count.

## Amendment, 2026-12-09: on by default as `all`, four times `bright`, and a dial

The owner flew it on tra3scn1 at night with the Atlas (checklist 8, block 7 and item 9): "'all' & 'bright' is
still not nearly bright enough, several times more than this is desired. Perhaps give me a lever to adjust and
I'll dial it in." and "Needs to be brighter than bright presently is. On and all."

**What moved** (`debris/flash.rs`, `debris.rs`, `main.rs`; the client's picture only):

- **`MERCS_IMPACT_FLASH`**: unset is now `all` (every hit flashes, a Mech's armour lit by its own hit);
  **`off` puts the flown build's frames back to the byte**; `ground` stays a value. Under Classic none, as
  before: Classic draws no debris, so no flash (his word on Classic is not asked yet).
- **The look** is four numbers: strength (the peak, in times `bright`'s 3.0), reach (metres), life (seconds,
  gone by then) and hold (the share of the life at full, then fading straight down). **The default is four
  times `bright`'s strength** (peak 12) at `bright`'s 15 m, 0.1 s and half the life held: a stand-in for the
  number he dials, from his "several times". `MERCS_IMPACT_FLASH_LOOK=soft|bright` keep the two looks he flew.
  **`MERCS_IMPACT_FLASH_TUNE='strength=..,reach=..,life=..,hold=..'`** sets any of the four at launch over the
  look; a pair it does not understand is named in the log. The fall with distance is every falloff light's
  (`(1 - (d / r)^2)^2`, none past the reach): it has no handle of its own without a shader change.
- **The dial**: with `MERCS_IMPACT_FLASH_DIAL=on`, the grave key (the key left of 1) shows a small panel in the
  place of the toolkit's spike screen: a slider for each of the four numbers (strength 0 to 40 times `bright`,
  reach 1 to 80 m, life 0.02 to 1 s, hold 0 to 1), the `MERCS_IMPACT_FLASH_TUNE=...` line for the look on
  screen, a button that copies it to the clipboard, and buttons back to the launch's look and to the build's
  default. The line is also written to the flight's log each time a slider is let go (`impact flash dial:`).
  A new hit takes the new look. The mouse is the panel's while it is up (the aim's again when the grave key
  hides it); the stick, the pad and the keys fly on under it. Without the lever the grave key shows the spike
  as before.

**What "several times brighter" meets in the renderer** (stills: tra3scn1 at night from the seat, the
debris review's Timber Wolf firing a medium laser 20 m ahead at the ground, at a static's face and at a
Catapult, and a machine gun's rounds at the ground, 0.06 s after the shot, at 1, 4, 10 and 20 times `bright`;
on the share, `<imports-share>\remake\world\world-remake-10\flash`):

- **No white disc and no bloom blow-out**: about the hit no pixel newly reaches 254 in any channel at any
  strength. The impact's own card was already white-hot.
- **The light clamps per channel at the surface.** Past `bright` the beam's red is already full; the other
  channels follow, and the lit place turns from the beam's red to the surface's own colour as by day (the
  Catapult's legs beige at four times, the ground tan at ten and twenty). Above about four times a larger
  strength buys no more brightness where the flash is full, only a wider full-lit core (the falloff's curve
  times a larger number reaches the clamp farther out), and the hue goes. A red flash brighter than that, or
  one that blooms, needs the shaders' sum to pass 1 into the bloom or a hue-keeping clamp: not built, and the
  dial cannot do it.
- **The archive's statics take point lights per face, at the face's centre**: the struck face of a wall is lit
  evenly to its edges and its neighbour stays dark until its own centre is within reach, so a strong flash on
  a wall is a lit facet with a hard border. That is the edge that shows, not a box: under Enhanced's falloff a
  flash is a sphere; the box is the original's law (Classic). The relief ground and the remade Mechs are lit
  per pixel: a smooth pool, no edge.
- **At his own range the pool is small.** His flight of the day replayed (the Atlas's seat, his first laser
  hit, on a ridge's crest seen at a grazing angle): the flash is a thin red streak; in a 560 x 360 crop about
  it 526 pixels differ by more than 12 levels at `bright`, 3,703 at four times, 9,102 at twenty. At that range
  15 m of reach is a few pixels across, so the reach grows it more than the strength does: both are on the dial.
- Ranked under every other light, as before: the strength changes a colour, not the count of lights.

**Measured.** `MERCS_IMPACT_FLASH=off` against the flown build `wr9-1-ad7c5a1b` with the lever unset, on the
four situations above, five frames each: 20 of 20 whole frames equal to the byte (a control pair, off against
`bright` on the Mech, differs by up to 116 levels). **The GTX 960** in the staged fight (`--probe debris-review
bet1scn1`'s cost run, 1920 x 1080, two runs each way, order warm, off, default, twenty, twenty, default, off,
warm): GPU busy off 30.08 ms (runs 0.07 apart), the default 30.15 (+0.07, runs 0.07 apart), twenty times
30.13 (+0.05, runs 0.02 apart); the light-taking rows (off / default / twenty) relief ground 7.606 / 7.653 /
7.644, remade Mechs 1.060 / 1.073 / 1.070, props 2.795 / 2.799 / 2.796. Neither of his two tra3scn1
recordings of the day holds a hit on a Mech or a wall (47 hits, all on the ground), hence the review's own
shots.

**Not measured**: the phone and the M2 (the note above on their gathering stands, now that it is a default);
a night fight of many Mechs; the dial's panel driven by hand (built on the spike screen's path, which flights
have shown; its sliders were not dragged by a lane).

## Second amendment, 2026-12-09 (later): brighter than the surfaces' clamp, and a destruction flash

### Where the brightness stopped

Lane flash found that past about four times `bright` a stronger flash only turned the lit place from the beam's
red to the surface's own colour and widened it. The limits, read in the code:

- **The surfaces' clamp**: every lit shader sums its lights and clamps the sum a channel at 1 before it takes
  the surface's colour (`terrain_ground.wgsl`: `let light = clamp(vec3<f32>(base) + point_lit, 0, 1)`, and the
  same on flat and raised cells; `remade.wgsl`'s `clamp(vec3<f32>(fixed) + dynamic, 0, 1)`; `world_mesh.wgsl`'s
  per-corner intensity clamped to 1). A lit surface never passes its own colour; a red light strong enough
  fills the green and blue too, so the place goes to its daylight colour.
- **The frame**: `FRAME_FORMAT` is `Rgba8Unorm`, display values, nothing above 1, no tone curve between the
  world's pass and the screen.
- **The bloom's bright input**: a scene texel's colour times `((luma - 0.9) / 0.1)^2`; the lit ground at its
  brightest is a dark surface's daylight colour, far under a luma of 0.9, so the bloom took nothing from it.
- **What reads bright**: the beams, bolts, explosions, a laser's burn and the beacons' and lamps' lenses are
  drawn a second time into the bloom's effects glow (`EffectGlow::Only` for the plumes, `Also` for the halos),
  which the bright pass adds unthresholded (its gain 0.5, then the bloom's strength: 8 at night, 2 by day).
- **The review probe flies without the bloom** (it has no Options row): lane flash's stills had none. The
  owner flies with it (his run of the day: adaptive, 8 at night, effects 0.5). The stills here set
  `MERCS_BLOOM=auto` in both rows.

### What moved (the client's picture; no shader, uniform or vertex layout)

The flash's look gains two numbers, both on the tune line and the dial:

- **`glow`**: a soft round glow at each flash group (`flash::glows`), facing the eye, drawn as the beacons'
  glows are (`mercs_render::halo`, the existing blended glow pipeline, tested against the world's depth),
  standing its own size nearer the eye than the strike so the surface struck does not cut it in half. Its
  colour is the beam's going to white as the strength rises (`1 - exp(-hue * k * 2)` a channel, `k` the
  flash's strongest channel over twice `bright`'s peak), its alpha `k` below 1. It is drawn into the frame,
  then again a quarter as strong into the bloom's glow alone (at a whole share the default was a white disc:
  the bloom lays its glow on four times at night).
- **`surface`**: the most of the strength the surfaces' light takes, times `bright`'s. Past it the strength
  goes to the glow alone, so the lit pool stays in the beam's colour.

The default: strength 4 (a stand-in), reach 15 m, life 0.1 s, hold 0.5, glow 1.5 m, surface 1.5.
**`MERCS_IMPACT_FLASH_LOOK=clamped`** (or `glow=0,surface=all` in the tune, or the dial's *Clamped, no glow*)
is the first amendment's look; `soft` and `bright` are as flown. `MERCS_IMPACT_FLASH=off` draws nothing new.

**Stills** (tra3scn1 at night from the debris review's seat, a medium laser 20 m ahead, 0.06 s after the shot,
the bloom on as he flies it: `<imports-share>\remake\world\world-remake-10\flash2\`, `crops-*`
and `whole-*`; left lane flash's look, right this one's; lane flash's cells at 1, 10 and 20 times and on the
Mech and the machine gun are its own frames, taken without the bloom). Seen: the lit pool stays in the beam's red
at every strength (no tan core), and the glow at the strike reads brighter as the strength rises: a small red
ball at 1, a red-orange glow with a pink halo at 4, going to white at 10 and a white disc with a pink rim at 20
(in a 560 x 360 crop of the ground, white pixels 729, 877, 1,230 and 1,664). **Still wrong**: at 10 and 20 the
glow is a white disc whose rim (the halo's twelve sides, alpha falling straight to nothing) shows; the pool is
held to 1.5 times `bright`, so above that the lit ground no longer widens with the strength (the reach does
that); the glow stands a glow nearer the eye than the strike, so it can show over a wall's edge within that
distance; the archive's statics still light a struck face evenly to its border (lane flash's finding, not
touched). Not framed: the wall and the machine gun above 4 times, 1 and 10 on the Mech and the wall.

**Off is the flown build's frame**: `MERCS_IMPACT_FLASH=off` with this client against the flown build
`wr9-1-ad7c5a1b` (lane flash's frames of it, without the bloom), the four situations, before and at 0.06 s: 8 of
8 whole frames equal to the byte (a control, off against four times on the ground, differs by up to 252). The
frames at 0.03, 0.1 and 0.2 s were taken but have no flown frame to meet.

**Cost on the GTX 960** (the staged fight, `--probe debris-review bet1scn1`'s cost run, 1920 x 1080, the bloom on
in every run, by day there: strength 2; this lane's client and lane flash's, order lane warm, lane off | warm,
off, default, twenty, twenty, default, off, warm | lane off; every run exit 0, no device error): GPU busy off
31.049 ms with lane flash's client (runs 0.005 apart) and 31.049 with this one (0.009 apart): the shader's shape
unmoved. The default 31.101 (+0.05, runs 0.016 apart), twenty times 31.096 (+0.05, 0.033 apart). The rows that
take the lights (off / default / twenty): relief ground 7.630 / 7.671 / 7.670, remade Mechs 1.063 / 1.072 /
1.071, props 2.796 / 2.800 / 2.799; the bloom's effects glow 0.595 in all. That client fed the glow whole into
the bloom at 2.5 m; the committed one (a quarter, 1.5 m, one more draw of the glows) was timed again below:
the default +0.06, twenty times +0.06.

### The destruction flash (a lever, off by default)

The owner, 2026-12-09, about 21:52: "As part of the flash additions, I would also like to experiment with having
a very bright flash at the moment of a mech's destruction, can we add that too with this pass?"

What a destruction draws today: the death's explosion (effect 13) gives a warm light of 4.0 at its flash,
fading straight down over 0.15 s, under a fireball's 1.5 dying away over half a second to a second and a half
and flickering, reaching three and a half times the fireball's width (15 to 60 m); four further bursts follow at
0.35, 0.8, 1.3 and 2 s, each its own smaller light; the wreck's fires burn on, and the explosion is drawn into the
bloom's glow for 3 s.

**`MERCS_DESTRUCTION_FLASH=on`** (unset, nothing drawn): the step a Mech is first seen destroyed (the player's
included), a white-hot light (`[1.0, 0.92, 0.78]`) at its middle, by the same means as the impact flash: the
light (all of it on the surfaces: a white light keeps its hue at the clamp) and the glow. The stand-in look:
strength 16 times `bright` (peak 48: four times the impact flash's default, twelve times the death's own flash),
reach 40 m, life 0.25 s, held whole for its first 0.075 s, glow 8 m. `MERCS_DESTRUCTION_FLASH_TUNE='...'` (the
same six keys) sets it at launch; with the lever on, the dial (`MERCS_IMPACT_FLASH_DIAL=on`, the grave key) shows
a second group of the same sliders with its own line to copy, and the panel scrolls.

**Its place among the lights**: it is one of the debris's own lights (with the explosions' and the fires'), so it
is gathered and picked as any other light by its weight; with more than 32 it can push out the weakest of the
rest (a far fire, a bolt going by) for its quarter second. The impact flashes are offered after the rest is
picked, so a destruction never loses its place to one. Under Classic none (Classic draws no debris).

**Seen** (`kill-night-seat.png` on the share: tra3scn1 at night, the debris review's staged kill of the Catapult
20 m ahead, from the seat, 0.01, 0.03, 0.05 and 0.15 s after; row one the lever unset): at the stand-in the
whole view goes white for the flash (a 480 x 360 crop's mean 239 of 255 against 52 without), the ground about
the Mech lit to its daylight colour; at 0.15 s still mostly white, gone by 0.25 s. It is the brightest thing in
the game and plainly too much at 20 m: the 8 m glow, nearer the eye by its size, fills the view. A stand-in for
his dial: the glow and the strength are the first sliders to turn. **The player's own destruction** (inferred,
not framed): the flash stands at the player's Mech's middle, within its glow of the eye, so the seat's view goes
white for a quarter second. Unset, nothing is recorded or drawn (by construction; not compared to the byte).

**Cost on the GTX 960** (the staged fight, whose cost run kills three Mechs, the bloom on; this client, order
off, default, twenty, destruction, destruction, twenty, default, off; every run exit 0, no device error): GPU
busy off 30.984 (runs 0.111 apart), the impact flash's default 31.040 (+0.06, 0.075 apart), twenty times 31.044
(+0.06, 0.040 apart), with `MERCS_DESTRUCTION_FLASH=on` 31.236 (+0.25, 0.007 apart): relief ground 7.614 to
7.736, the shadow map 2.428 to 2.516 (inferred: the destruction's light, the strongest, casts the blast's
shadows for its quarter second over 40 m), remade Mechs 1.061 to 1.082.

## Third amendment, 2026-12-10: the flash by weapon class, clamped by default, the other weapons' hits, the destruction flash's shape

The owner flew checklist 9 on tra3scn1 at night in the Atlas (block 6 and item 5; his runs
`fleet-e-tra3scn1-20261210-185834` to `-201718`). As it flew: "The medium pulse laser brightness on impact is good,
but the blue large laser and ER large laser impacts need to be brighter and more massive than they are currently."
With the dial (his run of 19:00 logged strength 40 with glows of 20 to 1.5 m, then surface 8, `all`, 8, then
strength 4 with surface 8): "ER Large laser needs surface 8.0. other defaults are seemingly ok. Small laser and er
small laser might need a boost too (red laser) but that's not yet checked. We should have a light flash for PPC,
Gauss, LRM and other weapon impacts as well and lrm explosions themselves should also emit light while they're
active." Of `MERCS_IMPACT_FLASH_LOOK=clamped` (his run of 19:05): "The clamped result seemed better I think. lets
ensure that the blue Large lasers (and ER Large lasers & Large pulse lasers) get a slightly greater impact glow
than the green of the medium lasers, ER medium lasers and medium pulse lasers, and the small lasers, er small
lasers and small pulse lasers get a slightly lesser glow than the medium lasers." Of the destruction flash
(`MERCS_DESTRUCTION_FLASH=on`, his runs of 20:16 and 20:17): "Might need to be a brighter flash with a slight
fade out (sudden ramp up to bright, then fade out over 100ms)."

### What was there (read before building)

- **Every explosion already lights its impact** (`Blast::light`): a missile's, an autocannon shell's, a PPC's
  and a Gauss slug's, 4.0 at the flash fading over 0.15 s (a PPC's 1.4 times over half a second, a Gauss's 3.0
  white-blue over 0.15 s), then the fireball's 1.5 dying away and flickering, reaching three and a half times
  the fireball's width within 15 to 60 m. **An impact the effect pool refused** (an echo, `MERCS_REFUSED_IMPACTS`)
  **gives no light** (`Debris::lights` leaves echoes out). So "a light flash for PPC, Gauss, LRM" was read as: a
  flash of the same kind as the lasers', ranked as theirs, in each weapon's colour, on top of the explosion's own
  light (inferred from the code and his words, not from a frame of his: neither of his two recordings of the
  day was replayed).
- **The large laser's light is mostly its blue channel**: a flash's colour is the beam's, its strongest channel
  at the peak, so at one peak a blue light carries far less luma than a green one (Rec. 709 luma of pure blue
  0.07, green 0.72, red 0.21; inferred as the reason the blue large lasers read weaker than the green mediums
  at the flown default, where a large laser's peak was 1.25 times a medium's).
- **The clamp** (the second amendment): a surface's light is clamped a channel at its own colour. Under
  `clamped` the whole strength is on the surfaces: past about one and a half times `bright` the beam's hue goes
  to the surface's own colour and a stronger flash widens the fully lit core. His two answers do not conflict:
  as flown the large lasers' surfaces took only 1.5 times `bright` of their 4 and the rest went to the glow; his
  dial moved the surfaces' share up (8, `all`) and he chose `clamped`, where the surfaces take all of it. So
  `clamped` is the default and the large class is built brighter in it.

### What moved (`debris/flash.rs`, `debris.rs`, `main.rs`; the client's picture only)

- **A class a flash** (`flash::Class`): the large, medium and small lasers (a laser hit's size: the pulse and ER
  lasers among them), a round (machine gun, AMS), a PPC (effect 6 or weapon type 6), a Gauss slug (weapon type
  7), an autocannon shell (effect 11 otherwise), an LRM's missile and an SRM's (effect 3, under and over a
  damage of 1.5, the balance census's own split), a torpedo or an Arrow IV (effects 34, 35). A **table**
  (`flash::Table`) gives each class its look. The flamer has its fires' lights and is not a class.
- **The default: every class `clamped`** (no glow, all of the strength on the surfaces). The numbers, all
  stand-ins but his surface 8.0 (strength in times `bright`'s 3.0):

  | class | strength | reach | life | full for | colour |
  |---|---|---|---|---|---|
  | large lasers | 8 (surface 8.0, his) | 20 m | 0.1 s | 0.05 s | the beam's |
  | medium lasers | 3.2 (the flown clamped medium: 4 at 0.8) | 15 m | 0.1 s | 0.05 s | the beam's |
  | small lasers | 2.4 (4 at the flown 0.6) | 12 m | 0.1 s | 0.05 s | the beam's |
  | rounds | 2.4 (as flown) | 15 m | 0.1 s | 0.05 s | muzzle yellow |
  | PPC | 8 | 25 m | 0.5 s (its flash's puffs) | 0.1 s | blue-white (the PPC's own light's) |
  | Gauss | 6 | 20 m | 0.15 s (its flash's) | 0.05 s | white-blue |
  | autocannon | 4 | 15 m | 0.25 s | 0.075 s | hot orange |
  | LRM | 3 | 12 m | 0.9 s (its fireball's longest) | 0.12 s (its white-hot flash) | the explosions' warm |
  | SRM | 4 | 15 m | 0.9 s | 0.12 s | warm |
  | torpedo, Arrow IV | 8 | 30 m | 0.9 s | 0.12 s | warm |

  **A missile's flash lasts as long as its fireball is drawn** (`plumes.wgsl`'s `EXPLOSION_FIRE_LIFE` 0.45 to
  0.9 s), on top of the explosion's own light; it is offered for every missile that strikes, whether its card
  was drawn or refused, and not for one an AMS shot down.
- **The cap on a volley is the merge, as before**: flashes alive at one moment within 15 m of a group's first
  are one light held to 1.5 times its strongest look's peak, at most 8 groups a frame (the newest), offered
  after every other light into the places left of the 32. An LRM 20's twenty missiles landing within a few
  metres are one light (the test; in the staged shot below its twenty hits were one group); a volley spread
  wider is a few. A group reaches as far as its farthest-reaching flash.
- **`MERCS_IMPACT_FLASH_LOOK=flown` puts the flown flash back whole**: the flown default's one look (strength 4,
  glow 1.5 m, surface 1.5) on the lasers and rounds at their old shares (1.0, 0.8, 0.6, 0.6), no other weapon's
  hit flashing, and the destruction flash's first stand-in where it is on. `soft`, `bright` and `clamped` stay
  the one looks he flew. `MERCS_IMPACT_FLASH=off` draws nothing new, as before.
- **The tune by class**: `MERCS_IMPACT_FLASH_TUNE='large.strength=8,large.surface=8,ppc.reach=30'`; a pair
  without a class sets every class (under a flown look the one look, as before); `<class>.strength=0` gives a
  class none. **The dial** (`MERCS_IMPACT_FLASH_DIAL=on`, the grave key) shows a row of the classes, the one it
  tunes named with what it covers ("the large lasers: large, ER large, large pulse (the blue)"), that class's
  six sliders, and one line for the whole table: each class's numbers that differ from the build's.
- **The destruction flash's shape** (still his experiment, behind `MERCS_DESTRUCTION_FLASH=on`): 32 times
  `bright` (twice the first stand-in), 60 m (40 before), full from its first frame for 0.05 s, then fading over
  0.1 s **so that the fade is seen** (`flash::seen_share`): the light's strongest channel falls geometrically
  from the peak to 1, the clamp's level, by the end of the fade. A straight fade from a peak of 96 stays above
  the surfaces' clamp for all but its last frames (the 80 m strip below: the first build of this amendment faded
  straight and showed no fade). Under `LOOK=flown` the first stand-in (16 times, 40 m, whole for 0.075 s, gone
  straight by 0.25 s). The dial's destruction group says the shape in words ("bright at once (no rise), 50 ms
  full, then fading over 100 ms, down to a lit surface's full light by the end") over its sliders.

No rule, no shader, uniform or vertex layout. Under Classic none, as before (Classic draws no debris).

### Measured

**The flown flash back whole** (`MERCS_IMPACT_FLASH_LOOK=flown` against the flown build `wr11-1-2bfa78f4` with its
levers unset; tra3scn1 at night, the debris review's Timber Wolf firing one round 20 m ahead at the ground, the
large, medium and small lasers, a PPC, a Gauss rifle, an AC/20 and an LRM 20's twenty; frames before and 0.06,
0.3 and 0.6 s after, from the seat and from the review's side camera 14 m off the shot; the bloom as he flies it;
the launcher's dry-run levers for tra3scn1): 55 of 56 whole frames equal to the byte. The one (the medium laser,
the seat, 0.06 s) differs only on the cockpit's tactical map screen, its contour lines brighter in the flown
build's frame; the world, the flash and the HUD are equal. Each build run twice gives the same frame twice, so
the difference is repeatable; its cause was not found (inferred: the screen's refresh phase; the two builds also
resolve their bundled assets from different trees).

**Off is the flown build's frame**: `MERCS_IMPACT_FLASH=off` in both builds, a medium laser 20 m ahead, before
and 0.06 s: tra3scn1, bet1scn1 and sig2scn1, 6 of 6 whole frames equal to the byte. The 11 replays match every
checkpoint and the soak's fingerprint is `0x59a0704d2ca632d2`.

**Seen** (sheets on the share, `<imports-share>\remake\world\world-remake-12\flash3\`:
`<view>-<frame>\crops-*.png` 1:1 crops, row a weapon, the flown build left, this default middle, the difference
times four right; `whole-*.png` the frames; `figures-*.txt` the numbers):

- **The review draws every laser red**: its Timber Wolf's beams take the colour fallback (`LASER_RED`), not the
  blue and green he flies, so the sheet shows the classes' sizes and strengths, not their hues.
- **The lasers**: the clamped pool lies in the ground's own colour (tan) rather than the beam's red, and the
  flown default's pink glow is gone; the large class's pool is the widest, the medium's next, the small's least.
  A 560 x 360 crop's mean luma at 0.06 s from the seat, flown to this: large 29.0 to 43.6, medium 26.3 to 29.7,
  small 23.5 to 25.8; from the side 40.3 to 57.2, 36.3 to 38.4, 31.4 to 31.3.
- **The other weapons**: a PPC's flash lights the Catapult standing beside the strike white-blue (9.5 to 18.1 at
  0.06 s, 23.5 to 29.7 at 0.3 s); a Gauss's lights the ground about its strike (44.8 to 64.9 at 0.06 s, gone by
  0.3 s); an AC/20's (29.5 to 39.1 at 0.06 s). **An LRM 20's adds little**: at 0.3 s 5,701 pixels of the crop
  differ by more than 12 levels and its mean luma moves 51.4 to 52.4: the missiles' own explosions already light
  the ground about them to the clamp, and the twenty are one light 12 m round. Its reach and strength are the
  sliders that would show it more.
- **The light count** (the staged fight, `bet1scn1`'s debris review cost run with the projectiles' volleys,
  twice an LRM 20's twenty among them, `MERCS_LIGHT_PICK_STATS=1`, the 3090): the lights kept other than the
  flashes 3,413, 3,600 and 3,600 in its three 120-frame windows, of them the effects' and fires' 364, 715 and
  1,426, the same as with the lasers' flashes alone (this ADR's first measure); the flashes offered 312, 259 and
  0, taken 204, 158 and 0 (lasers and rounds alone: 131, 82, 0 and 111, 71, 0). At most 8 a frame by
  construction; 40 LRM hits were traced in it.

**Cost on the GTX 960** (the R2 under its lock; the same staged fight, 1920 x 1080, the bloom on, this lane's
client in every run; order warm, off, flown, default, default, flown, off, warm; every run exit 0): GPU busy off
30.770 ms (runs 0.069 apart), `flown` 30.829 (+0.06, 0.058 apart), the classes' default 30.890 (+0.12 over off,
+0.06 over flown; 0.004 apart). The rows that take the lights (off / flown / default): relief ground 7.393 /
7.431 / 7.489, remade Mechs 1.061 / 1.070 / 1.083, props 2.805 / 2.809 / 2.817; the cockpit 0.952 / 0.957 /
0.952. The fight's two LRM 20 volleys fall inside its timed window, so the volley's cost is in these figures, not
timed alone.

**The destruction flash** (tra3scn1 at night, the review's staged kill of the Catapult from the seat, frames
20 ms apart, `MERCS_DESTRUCTION_FLASH=on` in both rows, row one the flown build; a 480 x 270 crop about the
middle, its mean of 255; `kill-strip-seat-20m.png` and `kill-strip-seat-80m.png` on the share, the
`superseded-*-straight` strips this amendment's first build, which faded straight). At 80 m: the flown 70, 70,
69, 69, 69, 68, 67, 67, 67 from 20 to 200 ms and 50 at 250; this 77, 77, 77, 75, 72, 63, 51, 43, 46 (the
explosion's own fire after): brighter and wider for its first 60 ms (the hill face behind the Mech lit), then
a fade seen from 80 to 160 ms. The first build (32 times, 40 m, straight) measured the flown's 70 to 66 to
140 ms and dropped at 160: past the clamp a stronger light read no brighter and a straight fade was not seen
(hence the seen fade and the 60 m). At 20 m both whiten the view (247 at 20 ms); this one falls from 236 at
100 ms to 221, 191 and 163 at 120 to 160 ms where the flown stays at 234 to 225 until 200. **Under `LOOK=flown`
the flown destruction flash** at 80 m: 12 of 12 frames equal to the flown build's.

**Not measured**: the blue and green beams' own flashes (the review's lasers are red; his flight is the
measure); a hit on a Mech or a wall by class; the phone and the M2 (the note above on their gathering stands);
the destruction flash's cost on the GTX 960 at its new 60 m (it is off by default; the first stand-in's 40 m
cost 0.25 ms); a recording of his replayed.

### What he picks

Each class's numbers on the dial (`MERCS_IMPACT_FLASH_DIAL=on`, the grave key; the class row at the top), and
whether the large lasers' blue reads "slightly greater" than the mediums' green in his own flight (the stills
could not show the hues); whether the missiles' flash should reach farther; the destruction flash's strength,
reach, hold and life (its group on the dial, with `MERCS_DESTRUCTION_FLASH=on`).

## Fourth amendment, 2026-12-12: the destruction flash lasts 0.4 s, and a light that radiates outward (both behind the lever)

The owner flew checklist 10 on tra3scn1 at night in the Atlas with `MERCS_DESTRUCTION_FLASH=on` and the dial (his
runs `fleet-e-tra3scn1-20261211-214720` and `-214925`; the dial's last line in both
`MERCS_DESTRUCTION_FLASH_TUNE='strength=32.00,reach=60.0,life=0.400,hold=0.33,glow=...,surface=all'`), line 9.1:
"Looking good. I think having the destruction flash last a bit longer, maybe a value of 0.4 might be better.
Otherwise I'm happy with this result." And E9: "I think we can enhance the mech explosion a bit more, perhaps a
light that radiates outwards for a moment and fades? The effect could be a bit more substantial I suspect." Of
the impact flash by class (lines 1.1 and 1.2): "Good." and "Looking good." The classes are not touched.

### What moved (`debris/flash.rs`, `debris.rs`, `main.rs`; the client's picture only)

- **The destruction flash's life is 0.4 s**, his dial's: the dial's life slider is the seconds the flash is gone
  by, and the dial keeps the hold's share as the life moves, so what he saw at 0.4 was whole for a third of it
  (0.133 s), then the seen fade over 0.267 s. `DESTRUCTION` is that look; the rest of it (32 times `bright`,
  60 m, glow 8 m, all on the surfaces) as before.
- **It stays behind its lever** (`MERCS_DESTRUCTION_FLASH=on`). The session read "Otherwise I'm happy with this
  result." as a wish for it by default, with a bound: no default that costs the GTX 960 more than 0.5 ms while
  it burns. It costs 0.6 ms (below), so unset is still none, the flown frames.
- **`MERCS_DESTRUCTION_FLASH=radiate`**: the flash and a front of light that leaves the wreck and travels outward
  over the ground, the walls and the Mechs near it, fading as it goes (`flash::Radiate`,
  `flash::radiate_lights`). A point light under Enhanced's falloff law is a sphere, `(1 - (d / r)^2)^2`, so one
  light whose reach grows is a disc brightest at its middle, not a front. The front is eight lights on a
  circle about the wreck's middle, its radius growing at the look's speed to its final radius, each light
  reaching the band or half the radius, whichever is more, standing a third of its reach over the middle
  (neighbours overlap into a band, and the clamp evens it where the front is strong), white-hot, its strength
  falling from the peak as a fade is seen (down to the clamp's level over the life) and straight to nothing with
  it. The stand-in: twelve lights, 100 m a second to 100 m (past the flash's 60 m, so the front is seen leaving
  its white), a 15 m band, sixteen times `bright`'s strength (half the flash's), gone by 1 s. The first try
  (eight lights at the middle's own height, eight times, 120 m a second, 0.9 s) read from the chase view as eight
  separate dim pools moving out: a light that low meets the ground at a grazing angle, and eight lights 0.77 of
  the radius apart, each reaching half of it, do not overlap. `lights=1` is the disc (one light whose reach is the front's plus
  the band, its strength falling as the square of the reach), kept to compare.
- **Its lights**: in the frame's list after the debris's own (gathered and picked as any other, ahead of the
  impacts' flashes), and never the blast's shadow-caster (`Client::shadowing_light` picks the brightest of the
  debris's lights; a caster moving along the front every frame would swing the shadows). At most twelve a
  destruction while it lives; the frame's cap of 32 is unchanged.
- **The tune and the dial**: `MERCS_DESTRUCTION_RADIATE_TUNE='speed=..,radius=..,band=..,strength=..,life=..,lights=..'`
  (metres a second, metres, metres, times `bright`'s, seconds, 1 to 12); with `MERCS_IMPACT_FLASH_DIAL=on` and
  the lever at `radiate` the dial shows a third group of those six sliders with its own line to copy, written
  to the log as the others are.

Under Classic none, as before (Classic draws no debris; Enhanced only, his word: "No, flash is enhanced only.").
No rule, shader, uniform or vertex layout.

### Measured

**Cost on the GTX 960** (the R2 under its lock; the debris review's cost run on bet1scn1 with its three Mechs
killed half a second apart and no volleys, `MERCS_DEBRIS_REVIEW_COST_FIRE=0`, 120 frames, at 20, 60 and 80 m,
1920 x 1080, the bloom on; the GPU's own timers a frame, `profile.csv`, the busy time a frame's span less the idle
between submissions, over the frames a destruction burns (0.4 s after each kill, 74 frames); two runs each way,
the second pair in reversed order; every run exit 0). First the flown build `wr12-1-f1420375` with
`MERCS_DESTRUCTION_FLASH=on` and `MERCS_DESTRUCTION_FLASH_TUNE='life=0.4'` (his dial's look) against the lever
unset:

| range | off | on (0.4 s) | cost while it burns |
|---|---|---|---|
| 20 m | 21.468 ms (runs 0.075 apart) | 22.091 (0.054) | +0.62 ms |
| 60 m | 12.968 (0.017) | 13.572 (0.007) | +0.60 ms |
| 80 m | 12.236 (0.096) | 12.547 (0.018) | +0.31 ms |

At 60 m the rows that move: relief ground 3.420 to 3.645, the shadow map 2.526 to 2.773 (the flash, the
brightest of the debris's lights, casts the blast's shadows while it burns: seen in `Client::shadowing_light`'s
rule; that it is this flash's doing is inferred), remade Mechs 0.626 to 0.670, the cockpit 0.793 to 0.842. A warm
run (unset, 60 m) at each end measured 12.985 (0.041), as the off runs. **Over 0.5 ms at 20 and 60 m, so it is not
made a default.** Over the whole 2 s run the cost is diluted (60 m: 13.912 to 14.133), which is why the burning
frames are the measure.

This lane's client (`d3bde98c2`, the first try of the front), unset, `on` and `radiate`, the same runs: 20 m off 21.484 (0.093), `on` 22.073
(0.017, +0.59), `radiate` 22.990 (0.029, +1.51); 60 m off 12.967 (0.010), `on` 13.588 (0.022, +0.62), `radiate`
14.088 (0.010, +1.12), over the flash's 0.4 s windows; over the front's 0.9 s windows `radiate` costs +0.65 (20 m)
and +0.69 ms (60 m) over unset, +0.63 and +0.41 over `on`. The flash at 0.4 s measures the same in both
clients. With `radiate` at 20 m the shadow map row fell under the unset run's (2.875 against 3.198): cause not
found (inferred: the front's eight lights may push the blast's shadow-caster out of the frame's 32, and the
shadows then go for those frames; not looked at in a frame).

The second try (`d2c3ac676`, the committed stand-in; the same runs, two each way): `radiate` against unset over the
flash's 0.4 s windows 21.519 (0.011) to 23.094 ms (0.027) at 20 m, +1.58, and 12.995 (0.012) to 14.003 (0.020) at
60 m, +1.01; over the whole run, which the front's 1 s windows cover, +0.52 and +0.48 ms. Over the bound: it is a
look behind its lever, and its lights' count (`lights`) and reach are its cost's handles.

**Off is the flown build's frame** (the lever unset in this client against the flown build `wr12-1-f1420375`, the
launcher's dry-run levers, the bloom as he flies it, both controller levers off): tra3scn1 at night, the Atlas's
seat, the debris review's staged kill of the Mech 20 m ahead, 31 frames from before to 0.9 s after: 31 of 31 equal
to the byte; bet1scn1 by day, the kill 60 m ahead, from the seat and the chase view: 62 of 62; sig2scn1, the kill
20 m ahead, before, at 0 and 0.1 and 0.3 s: 4 of 4. (The first two scenes with this lane's first build, the third
with the committed one; between them only the radiating light's code moved, which unset never runs.) The 11
replays match every checkpoint and the soak's fingerprint is `0x59a0704d2ca632d2`; the client's suite 1,704
passed.

**Seen** (sheets on the share, `<imports-share>\remake\world\world-remake-13\flash4\`: the
strips row one the flown build, two `on`, three `radiate`, a cell every 40 ms to 0.48 s then to 0.9 s, the whole
frame's and the middle's mean luma written on each, every 20 ms frame's figures in the `.txt` beside it; the
`crops-*` 1:1; the `superseded-try1-*` the first try of the front):

- **The 0.4 s flash** at 60 m from the seat (`night-60m-seat.png`): the ground about the wreck lit to its tan from
  20 ms, whole to about 0.3 s, then fading, gone into the explosion's own light by 0.4 s (the middle 480 x 270's
  mean 101 at 20 ms, 93 at 0.3 s, 86 at 0.32 s, then as the flown 85 to 88). At 20 m it whitens the view: 245 at
  20 ms, 209 at 0.3 s, 149 at 0.4 s where the flown reads 115 to 142. The lit field's curved hard border on the
  ground is in the flown build's frames too (the scene's, not the flash's): no square edge was seen.
- **The radiating light** from the chase view at 60 m (`night-60m-chase.png`, `crops-chase-60m-radiate.png`): a
  lit band leaves the wreck as the flash fades, its inner edge scalloped by its lights at 0.36 to 0.4 s, travels
  over the ground towards the player, and at 0.56 to 0.72 s passes the player's Atlas, lighting its back and legs
  in white (the chase view's mean 11 under the flash alone, 23 to 25 with the front); gone by 0.9 s. From the
  seat the ground ahead stays lit past the flash's end (to 0.48 s), and at 0.64 s the front reaches the player's
  own Mech and lights its hull at the foot of the view.
- **At 20 m** (`night-20m-seat.png`) the front passes the player within 0.2 s: from the seat it whitens the view
  from 0.16 to 0.32 s and is the flown look again from 0.4 s, so near a kill it reads as a longer white, not a
  front. **By day** on bet1scn1 at 60 m (`day-60m-chase.png`, `day-60m-seat.png`) the flash's round pool whitens
  the ground about the wreck to 0.24 s, its rim plain in daylight, and the front's pale ring is seen moving out
  past the player's Mech from 0.28 to 0.48 s.
- **At 80 m** (`night-80m-seat.png`) the flash lights a wide field to 0.28 s whose far border is jagged and
  angular in both lit rows (the terrain's own ridges or the blast's shadows, by its look; not traced), and the
  front is plainest from the seat: a lit band sweeping from the wreck towards the player from 0.32 to 0.64 s.
- **The disc** (`lights=1`, `night-60m-disc.png`, from the seat at 60 m) reads as the flash lasting a little
  longer and is gone by 0.36 s; the twelve lights' front is the stand-in.
- **Nobody has seen any of it move**: these are stills 20 ms apart; the owner's flight is the measure.

### What he picks

Whether the 0.4 s flash should be a default at its cost (0.6 ms on the GTX 960 while it burns), or wait for a
cheaper form (its share of the shadow map is one handle); whether the radiating light reads as he meant, and its
speed, final radius, band, strength, life and lights on the dial's third group (`MERCS_DESTRUCTION_FLASH=radiate`,
`MERCS_IMPACT_FLASH_DIAL=on`, the grave key).

## Fifth amendment, 2026-12-12: the destruction flash as rapid pulses, seeded by each destruction (behind the lever)

The owner, typed to the session at about 01:45 on 2026-12-12, after reading that the 0.4 s flash and the
radiating light were merged: "Perhaps the mech destruction flash should pulse several times rapidly, somewhat
representing the mech's reactor core being breached and flashing several times brightly at the start of the
explosion. We could have the extract number of flashes, the strength of the flashes and the total duration be
determined from a seed derived from the mech's position on the map at the time of its destruction to keep it
deterministic but excitingly different and seemingly random to a player who is not simply replaying a recorded
session. What do you think?" The session answered yes, behind its own lever, on five points (the seed, the
weight's lean, the last pulse the strongest with the front leaving from it, a cap on the flash rate for
photosensitive players, the cost); he has not replied to it. **Nobody has seen it move.**

### What moved (`debris/flash.rs`, `debris.rs`, `main.rs`; the client's picture only)

- **`MERCS_DESTRUCTION_FLASH=pulse`**: the destruction flash (its strength, reach and glow, `DESTRUCTION` and its
  tune) as a few rapid pulses; **`pulse-radiate`** the pulses and the radiating light of the fourth amendment,
  the front leaving from the last pulse. `on` and `radiate` are as the fourth amendment made them; unset, none.
- **The seed** (`flash::seed_of`): an integer hash (splitmix64's mix, no float hash) of the Mech's feet rounded to
  the metre, its actor and the tick of its destruction, latched the step the debris first sees it destroyed (a
  wreck goes on taking damage and may move). Two Mechs dying on one spot differ; a replay gives the same pattern.
  It draws nothing from the simulation's random numbers and changes no state of the simulation: no rule, no
  replay, no fingerprint moves.
- **The pattern** (`flash::Pattern`, picked once at the destruction and carried on the death's flash): the seed
  draws the count of pulses, the whole's length and each pulse's strength in their ranges, and a heavier Mech
  leans each draw upward (a draw `u` becomes `u (1 - lean) + w lean`, `w` 0 at 20 t and 1 at 100 t: at the
  stand-in's half, a light Mech draws from the lower half of each range, an assault Mech from the upper). The
  strengths are put in rising order, so the last pulse is the strongest; the last (the release) takes 35 to 50 %
  of the whole, the breach's pulses share the rest in uneven slots (each slot's share drawn from 0.4 to 1.6). Each
  pulse rises straight in 12 ms (at most a quarter of its slot), is whole for a fifth of its slot (the release
  for a third, as the steady flash), then falls geometrically to its dip by its slot's end; the release fades
  as the steady flash's seen fade, to a lit surface's full light, and none after the whole.
- **The stand-in**: 2 to 5 pulses over 0.3 to 0.7 s, each 60 to 100 % of the flash's strength, the weight leaning
  half.
- **The rate cap** (for photosensitive players: at 20 m the flash whites out most of the view): a pulse that starts
  sooner than a third of a second after the last full-depth one does not fall to dark before it; its dip is held at
  `dip`, so no more than three full-depth pulses come in any second. A dip held over the cap leaves the light's
  strongest channel at four times a lit surface's full light (`dip`; the light is about eighty times that at a
  pulse's peak): the first try left three quarters, and the lit ground went about dark at every dip (a pixel away
  from the light's middle sees the dip times the light's fall), so a dip over the cap read as a full-depth flash; at
  four the view keeps about half of what the flash adds (below). The stand-in's ranges, 0.3 to 0.7 s, allow at most
  three full-depth pulses in all: the first, and those that start a third of a second after the last; over seeds 1
  to 399 (`pulses.py`, a port checked against the client's own log lines) the release follows a full-depth dip in
  none of a 25 t Mech's patterns (its release starts before a third of a second), 91 of a 70 t Mech's and 214 of a
  100 t Mech's; every other dip is held.
- **The tune and the dial**: `MERCS_DESTRUCTION_PULSE_TUNE='fewest=..,most=..,shortest=..,longest=..,weakest=..,
  strongest=..,weight=..,rate=..,dip=..,seed=..,tons=..'` (pulses; seconds; shares of the flash's strength; the
  lean 0 to 1; full-depth pulses a second, 0 no cap; the dip's light in times a lit surface's full; a forced seed,
  0 each destruction's own; forced tons, 0 the Mech's own), read at launch. With `MERCS_IMPACT_FLASH_DIAL=on` the
  dial shows a fourth group of those sliders and its line, with **Next seed** and **Again** (the last
  destruction's flash once more, from now, under the look turned: a picture only), so he can step through
  patterns on one kill. Each destruction writes its pattern to the log with the tune that replays it
  (`destruction pulses: tick .. actor .. seed .. tons ..: N pulses over .. ms [..] (MERCS_DESTRUCTION_PULSE_TUNE='seed=..,tons=..' replays it)`).

Under Classic none, as before. No rule, shader, uniform or vertex layout.

### A "reduce flashes" option (not built)

An option for photosensitive players would switch `pulse` to `on` and `pulse-radiate` to `radiate` (one flash, no
pulses), since a dip held over the cap still counts as a flash under the usual guidance (a swing of a tenth of
the brightness or more); and it would be worth asking whether it should also soften the steady flash itself at
close range (it whitens the view at 20 m) and the impact flashes in a heavy fight. No menu row was built.

### Measured

**Cost on the GTX 960** (the R2 under its lock, the fourth amendment's runs: the debris review's cost run on
bet1scn1, its three Mechs killed half a second apart, no volleys, 120 frames, 1920 x 1080, the bloom on, the GPU's
own timers a frame, the busy time over the frames a destruction burns, 0.4 s after each kill; two runs each way,
the second pair reversed; every run exit 0; each destruction its own seed). This lane's client with the dip at
four (the tune, which is the committed default and nothing else):

| range | off | `on` (0.4 s) | `pulse` | `pulse-radiate` |
|---|---|---|---|---|
| 20 m | 21.450 ms (runs 0.044 apart) | 22.060 (0.058), +0.61 | 21.631 (0.006), +0.18 | 22.362 (0.175), +0.90 |
| 60 m | 13.043 (0.155) | 13.580 (0.006), +0.54 | 13.579 (0.007), +0.54 | 13.843 (0.005), +0.86 |

(`pulse-radiate` from the first batch, the dip at three quarters, whose off rows read 21.461 (0.041) and 12.980
(0.033), `on` 22.080 and 13.594, `pulse` 21.639 and 13.597: the dip moves no cost.) Over 0.7 s windows, the
longest pattern: 20 m off 22.887, `on` 23.110, `pulse` 22.922; 60 m off 13.485, `on` 13.798, `pulse` 13.817. **A
pulse costs what the steady flash costs while lit at 60 m (+0.54 ms), and less at 20 m (+0.18 against +0.61 in
both batches)**: cause not found (the shadow map's row with the pulses at 20 m reads under the off runs', 3.102
against 3.196, as the fourth amendment's front did at 20 m; not looked at in a frame).

**The dip, seen** (tra3scn1 at night, the debris review's staged kill of the Mech 60 m ahead, the assault pattern
forced, `seed=2,tons=100`, one build with the dip given by the tune; the view's middle 480 x 270's mean luma): at the
capped dip near 200 ms the flash's frames read 98, the flown build's 59; the dip at three quarters 62 (8 % of what
the flash adds kept), at two 68 (23 %), at four 79 (51 %); from the chase view 16, 19 and 23 against 30 and 15.
The full-depth dip before the release (340 to 360 ms) reads as the flown build's, 76 to 79.

**At 20 m** (`night-20m-seat.png`, `crops-seat-20m-pulse.png`; the whole frame's mean luma): the steady flash
whitens the view (89) to 0.3 s; the pulses the same, but at a held dip the view greys and the explosion shows
through it (the assault pattern 70 at 200 ms, against 89 and the flown 40), and at a full-depth dip it is the flown
build's view (45 to 49 at 340 to 360 ms) before the release whitens it again from 380 ms. The light Mech's two
pulses read as one long white with a dim at 320 ms (71) and a second white to 460 ms.

**At 60 m** (`night-60m-seat.png`, `night-60m-chase.png`; rows the flown build, `on`, then `pulse` on a light
(25 t, seed 5: two pulses), a heavy (70 t, seed 5: four) and an assault Mech (100 t, seed 2: five), then
`pulse-radiate` (100 t, seed 2); the tons and seed forced by the tune on tra3scn1's AI Mech, the dip at four):
from the chase view a held dip shrinks the lit pool about the wreck (the view's middle 24 at 60 ms and 23 at
200 ms against 30 lit and 15 flown), a full-depth dip leaves the flown build's dark (the heavy's 280 to 320 ms, the
assault's 340 to 360 ms), and the release lights the pool again from 380 ms to about 0.52 s, brighter than the
breach (its strength the highest: 0.90 and 0.99 of the flash's). The light Mech's held dip at 325 ms falls
between two frames: its strip reads as one long flash, then a brighter second from 340 to 480 ms. With
`pulse-radiate` the front leaves from the release: it is seen from the chase view at 0.8 to 1.1 s (48 to 51
against 42 to 44 without it), later than the fourth amendment's front by the release's 374 ms. No square edge
was seen. The first try's rows (the dip at three quarters) are the `superseded-dip075-*` sheets; the dip's three
values side by side `dips-60m-seat.png` and `-chase.png`. **At 80 m** (`night-80m-seat.png`, the assault pattern
and `pulse-radiate`): the view's middle 81 lit, 71 at the held dip at 60 ms, 58 at the full-depth dip at 340 ms
(the flown build's 51), 79 to 89 at the release; the front keeps the ground lit from 0.58 to 0.8 s (79 to 82
against 71 to 78).

**Off is the flown build's frame** (the lever unset in this lane's committed client against the flown build
`wr12-1-f1420375`, the launcher's dry-run levers, the bloom as he flies it, both controller levers off; each scene
with a staged kill): tra3scn1 at night, the Atlas's seat, the kill 20 m ahead, 43 frames from before to 1.2 s
after: 43 of 43 equal to the byte; bet1scn1 by day, the kill 60 m ahead, from the seat and the chase view, before
and at 0, 0.1 and 0.3 s: 8 of 8; sig2scn1, the kill 20 m ahead, the same moments: 4 of 4. The 11 replays match
every checkpoint and the soak's fingerprint is `0x59a0704d2ca632d2`; the client's suite 1,706 passed.

**Nobody has seen it move**: these are stills 20 ms apart, and a still strip cannot show how a flicker feels; a
held dip lasts only the last few milliseconds of its slot's fall, so a strip may step over it. The brightness
against time for six seeds (`pulses-six-seeds.png` and `.txt`) is drawn from `pulses.py`, a port of the pattern
whose summaries equal the client's log lines for the strips' four patterns.

### What he picks

Whether the pulses read as a reactor's breach; their ranges, the weight's lean, the cap and its dip on the dial's
fourth group (`MERCS_DESTRUCTION_FLASH=pulse` or `pulse-radiate`, `MERCS_IMPACT_FLASH_DIAL=on`, the grave key;
Next seed and Again on one kill); and whether the cap of three full-depth pulses a second, with its dip, is the
right guard.

## Flight default after checklist 11 (2026-12-12)

Checklist 11 E4 selects `pulse-radiate` in Enhanced. The last pulse launches the light front.
The player tested this combination on tra3scn1 at night and bet1scn1 by day.
`MERCS_DESTRUCTION_FLASH=off` restores the previous default. Classic still omits the debris lights.
The prior GTX 960 measurements for the earlier pulse timing were +0.90 ms at 20 m and +0.86 ms
at 60 m during the effect. The menu option to reduce flashes remains open.
