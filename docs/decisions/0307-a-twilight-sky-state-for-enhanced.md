# ADR 0307: A twilight sky state for Enhanced

Status: built, unflown (2026-12-20), reached by no default; **since 2026-12-21 sig1's default in Enhanced
asks for it** (below, *One default user*). On the owner's answer of 20 December 2026: asked
whether Enhanced's sky should gain a third state, so a pre-dawn can show stars and a glowing horizon together, he
answered "Yes, build a twilight sky state". This record builds the state and shows it on SIG1CAM1 by name under
`MERCS_SIG1_TWILIGHT`; sig1's default stays ADR 0306's sunrise, and no other scene moves. Enhanced only, drawing
only: no `RULE` version, no save, protocol or recording change, and the simulation's fingerprint is unchanged.

## The two states before it

Enhanced's modern sky (`sky_modern.rs`, `sky_modern.wgsl`) has two states, chosen by one test, the night rule
(`resident_world::textures::authored_night`, the same as `mercs_app::environment::reads_night`): in every
channel, the ambient and both fixed lights of the mission's record together under 0.5.

| | The night (rule true) | The day (rule false) |
| --- | --- | --- |
| Zenith | the record's sky fill × 0.8 (`[0.002, 0.003, 0.006]` where it authors none) | the fill × 0.8 |
| The key light's body | a moon: a flat disc, 0.9 degrees, a faint halo | a sun: a disc 40 times white, its glare and aureole, and, when low, a warm band on its side of the horizon (`low = 1 - smoothstep(0, 0.5, sin elevation)`) |
| Stars | strength 1 (`ModernSky::stars`), where the sky behind is dark (luma 0.004 to 0.03) | none |
| Lit windows, street lamps, beacons | lit (the same rule) | off |
| Bloom | follows the light continuously (`bloom::darkness`), not the rule | the same |

**The shipped records against the rule** (`SKYGND.PAR`, 79 records with lights): 8 read as night, 71 as day.
The brightest nights sum to 0.470588 in their bluest channel (bet2, bet4, tra3: `amb=0,0,10 wa=20,20,55
wb=55,55,55`); the dimmest days to 1.000 (lut3, lut4, lut6: `amb=15,10,5 wa=200,200,200 wb=40,0,0`). Nothing
falls between 0.47 and 1.0, and every shipped sun stands 35 to 45 degrees up, so before item 88 no shipped
scene drew the low sun's band at all.

Item 88's `predawn` (`amb=45,50,70 wa=255,140,70,D,-1,0.07,0 wb=40,45,70`, sums 1.33, 0.92, 0.82) is a day by
the rule: no stars, and its sun, 4 degrees under the west horizon, draws the day's band, which the horizon's fog
layer then covers (the fog takes the whole sky below about 1.5 degrees and half at 3). Measured with the shader
before this record (the device test below): the band 1 to 4 degrees up toward such a sun is sRGB `106, 94, 110`,
and away from it `85, 81, 105`; the fog's own colour is about `89, 84, 109`.

## Where the third state belongs

A named request in the record, with every term inside it a smooth function of the sun's height:

- **Not the summed light alone**: no shipped record lies between the two sides, so any band of the summed
  light would be chosen by this project, and moving the rule would move every day or night scene near it.
- **Not the sun's height alone**: no shipped sun is low, but a state switched by the sun's height would take
  any later record with a low sun into it unasked.
- So the record asks (`twilight=<stars>,<glow>`), and nothing is asked by default; within the state the sky
  follows the sun's depth, so a sun a little higher or lower moves it a little (the unit test below sweeps it
  in tenths of a degree). A record whose light reads as night keeps the night's sky though it carry the key.

## The rule

1. **The key** `mercs_app::environment::TWILIGHT_KEY`, `twilight=<stars>,<glow>`, two numbers 0 to 4. No
   shipped record carries it (an archive-backed test reads every record). A borrowed look lends it with its
   light (`BorrowedLook::lay_over` carries it beside `NIGHT_KEYS`); Classic lays nothing, so never has it.
2. **The state's terms**, from the key light's elevation `e` (degrees; negative under the horizon), its
   depth `d = max(-e, 0)` and `ease(x) = smoothstep` on `[0, 1]`:
   - the night's share `n = ease(d / 12)`: 0 with the sun at the horizon, 1 at 12 degrees under
     (`TWILIGHT_NIGHT_DEPTH`, nautical twilight's end);
   - the zenith: the record's (fill × 0.8) moved toward the night's `[0.002, 0.003, 0.006]` by `n`;
   - the sun's light: its colour × `(1 - n)`, so its glow, its aureole and the light the clouds and the
     spires take all fade as it sinks;
   - the stars: `stars × ease(d / 6)` (`TWILIGHT_STARS_OUT`, civil twilight's end), the night's own field,
     dimmed where the sky behind them is bright, over luma 0.01 to 0.08 (the night's mask is 0.004 to 0.03,
     which took them out of the whole western sky above a glow: the first iteration, below), and in the
     lowest fifteen degrees;
   - the glow: `glow × 0.6` (`TWILIGHT_GLOW`) of the faded sun colour where the band meets the horizon
     straight toward the sun, falling to `1/e` at a height whose sine is 0.1 (`TWILIGHT_REACH`, about 6
     degrees), weighted by `((1 + cos a) / 2)^3` round the compass from the sun's bearing (gone straight
     away from it); with a broader, paler lightening above it (0.05 of that, four times the reach). The glow
     joins the sky under the clouds and is carried through the haze and the fog the horizon is drawn through.
3. **The moon**: none. The key light is the sun under the horizon; a moon would need a second body the record
   does not author.
4. **Lit windows, street lamps and beacons**: they keep the night rule, so they stay off in the twilight. Every
   twilight record reads as no night's, and the same rule also gathers the world's lights, the atmospherics'
   weather and the shadows' log; moving it for the twilight would move the world's light, which this record
   leaves alone.
5. **Bloom** follows the record's light on level ground continuously, as before (`bloom::light_of`); the state
   changes nothing it reads, so it cannot jump.
6. **The shader.** `sky_modern.wgsl` is untouched. The state is drawn by a second pipeline whose shader is the
   modern sky's with four lines spliced (`hardware::sky::modern::TWILIGHT_SPLICES`) and `sky_twilight.wgsl`
   appended. It is made the first time a frame asks for the state; a sky without the state never compiles it.
   Its two numbers ride the block's two floats that were always 0 (`depth.w`, the reach; `air.w`, the glow), so
   a sky without the state hands the device the same bytes as before.

## sig1's proposals (under `MERCS_SIG1_TWILIGHT`, not the default)

Each is item 88's `predawn` word for word (its light, fog and sky) with the key:

| Word | Sun | Key | What |
| --- | --- | --- | --- |
| `predawn-stars` | 4 degrees under the west (270) | `twilight=1,1` | the state at its own strengths |
| `predawn-glow` | 4 under the west | `twilight=0.6,1.8` | fewer stars, a stronger glow |
| `predawn-deep` | 8 under the west (`wa=...,D,-1,0.14,0`) | `twilight=1,1` | the rule alone takes it nearer the night |
| `predawn-stars-east` | 4 under the east (90) | `twilight=1,1` | for comparison: the glow behind the player |

The state's numbers for each (`n`, stars, glow): `predawn-stars` 0.259, 0.741, 0.6; `predawn-glow` 0.259,
0.444, 1.08; `predawn-deep` 0.741, 1.0, 0.6 (of a sun colour at 0.259); `predawn-stars-east` as
`predawn-stars`.

## What it looks like

Self-tests of `sig1scn1` in Enhanced with the reviewed package's world and plants on: seat and chase at 5, 40
and 75 s, and fixed cameras 25 m up looking west and east 15 degrees above the horizon, with the day and item
88's `predawn` as the first rows.

- **`predawn-stars`**: looking west (at 40 s the seat faces 251), the mesas stand dark against a peach band that
  rises from behind them and fades into a dark sky; stars stand over the whole western sky down to about 15
  degrees and thin out into the band. Looking east, a navy sky full of stars. The band 1 to 4 degrees up toward
  the sun is sRGB `179, 145, 136` in the device test, against `85, 81, 105` away and `106, 94, 110` before.
- **`predawn-glow`**: a stronger band, fewer and fainter stars. **`predawn-deep`**: a fainter, lower band and
  more stars, nearer a night. **`predawn-stars-east`**: the band behind the player at the start, ahead of him at
  5 s (he faces 067), a starry west ahead of him at 40 s.
- The HUD, the target bracket and the target pane read in every row. The near ground and the player's Mech are
  as dark as under item 88's `predawn`: the state changes the sky, not the world's light.
- **The first iteration** drew the broad lightening at 0.15 and kept the night's star mask (luma 0.004 to
  0.03): from the seat and looking west no star stood below about 35 degrees. Its sheets are kept beside the
  final ones.

## Proved

- **Nothing moves unasked.** Against the build before, every frame (the 27 a self-test writes, stills at 5, 40
  and 75 s among them) is the same to the pixel for sig1 at its default, `off` and `predawn`, seat and chase;
  for lut3 (the dimmest shipped day), bet2 (the brightest shipped night), rog1 and out4 at their nights; and
  for sig1 in Classic with `MERCS_SIG1_TWILIGHT=predawn-stars`, which Classic does not lay. A control pair
  (sunrise against day) differs in 21 of 27. Item 88's `predawn` frames equal those the owner was shown.
- **The simulation's fingerprint** is `0xade1f0d4a8c4037d` at 75 s on sig1 in Enhanced under every word,
  the four new ones included.
- **The cost.** The modern sky's shader text is unchanged, and a frame without the state hands the device the
  same block (a unit test compares it float by float) and the same pipeline; the twilight's pipeline is made
  only when asked (the device test checks both ways). Timed on the development PC by the GPU's own timers
  (`MERCS_SELFTEST_PROFILE_GPU=parts`, the row "world: remade sky", sig1 seat, 20 s, runs in A-B-B-A order):
  the lever unset, 0.017 and 0.017 ms in the build before and 0.017 and 0.017 in this one; the state itself
  0.019 and 0.018 ms against `predawn`'s 0.018 and 0.017 under the day's sky, at 960 by 600. Not timed on the
  GTX 960.
- **Tests**: `environment::twilight_state_tests` (the key and the proposals; no shipped record carries the
  key, archive-backed), `sky_modern` `the_twilight_state_follows_the_suns_depth`, and in the device
  `the_twilight_shader_is_the_modern_one_spliced`, `the_twilight_takes_only_the_blocks_spare_floats` and
  `the_twilight_draws_stars_over_a_glowing_horizon` (GPU).

## One default user (2026-12-21)

Shown the sheets of the four proposals, the owner answered "Use predawn-stars for sig1's default in Enhanced".
`predawn-stars` is now the first entry of `SIG1_TWILIGHTS`, so SIG1CAM1 in Enhanced flies under it with the
lever unset (ADR 0306, its section of 21 December). It is the state's one default user: no shipped record
carries the key (the archive-backed test still reads every record and finds none), and the key reaches sig1's
record only as part of a proposal's record laid over the shipped one in Enhanced. Classic lays nothing, so
asks for nothing. The state, its numbers and its shader are as built above; nothing about the world's light
changed with the default.

## To put it back

Until 2026-12-21 nothing was on by default; now sig1's default in Enhanced is the state's one user.
`MERCS_SIG1_TWILIGHT=sunrise` flies sig1 without it. To remove the state, take the four `predawn-*` proposals out of `SIG1_TWILIGHTS`; with
no record asking, the twilight pipeline is never made.
