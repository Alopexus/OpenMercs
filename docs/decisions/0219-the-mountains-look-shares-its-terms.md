# ADR 0219: The mountains' look works its terms out once a fragment

- Status: **Built**, 2026-11-24 (branch `fleet/fixes-31`, from `fleet/fixes-29` at `1bb98913`;
  commit `efdcd818`). **Not in flight build 30; unflown.** No `RULE`: nothing in the
  simulation changes.
- The owner's words. Of the mesas' cost on the GTX 960 and the proposal to fly them as they
  are and make the look's shader cheaper next: "1. Agreed." Of this session's first job:
  "Make the mountains' look cheaper on the GTX 960 without changing the picture. The mesas on
  sig1 cost 4 to 6.5 ms a frame there, and the last session found where the shader repeats
  its work. Prove the picture is the same from the same cameras, and time it on the 960."

## Context

sig1scn1's nine mesas made anew cost the GTX 960 4 to 6.5 ms a frame over the original's
(`notes/fixes-30.md`): 2.3 ms of it their geometry and 3.6 ms the mountains' look
(`hardware/mountain_look.rs`) on walls that fill the view, all in the GPU row `world: fans`.
Of the look, its rock scales were 0.6 ms and the ground on the gentle ground 0.3 ms; the
other 2.7 ms was the strata, the field and the foot as the shader was written.

The repeats, read off the text:

- The world's shader asks for the steep weight at two lines of one fragment (`covered`, and
  again where the rock is laid), of the same normal and place. On a mountain each asking was
  `mountain_slope_weight`: a 29 m wander, the beds (three noises), the sheets' field's shape
  (four reads of the field) and two cosines.
- `mountain_rock` then worked the beds and the shape out a third time.
- `mountain_foot_of` worked its two wander noises out before asking whether a foot could be
  there at all.

A noise is four lattice hashes of integer multiplies. A wall's fragment did 64 hashes and 12
reads of the field.

## Decision

Three changes to the look's text, each giving the same value at every fragment:

1. **The steep weight once.** The look's patch puts `mountain_slope_weight` at the first
   line and `select(0.0, covered, paired)` at the second.
2. **The beds and the shape kept for the rock.** The weight leaves them in two private
   variables (`mountain_bed`, `mountain_form`; `mountain_foot` was the pattern), also on a
   face that looks down, where it returns before its own use of them. The rock reads them.
   The weight is asked for before the rock on every mountain's fragment that reaches the
   rock.
3. **The foot leaves early.** With none of the ground's share and a height over the tallest
   foot the wander could give (2.4 x 2.81 x the foot's reach: the wander is under 1, so the
   foot's top is under 2.8 times the reach), there is no foot whatever the wander, and its
   two noises are not worked out. That is most of a mesa's wall.

A wall's fragment now does 28 hashes and 4 reads. The test `the_look_shares_its_terms` holds
the three in the patched text.

## Consequences

- **The picture is the same.** Old client (`1bb98913`'s code) against new from the fixed
  views of out1scn1 (33), sur1scn1 (37) and sig1scn1 (50) under High quality, in fresh
  folders, compared in RGB:

  | | views | the same to the pixel | off by one level of 255 and nowhere more | off by more |
  |---|---|---|---|---|
  | plants off, old against new | 120 | 76 | 44 (128 pixels in all; 38 the most in one view of 2,073,600) | 0 |
  | as flown, old against new | 120 | 72 | 43 | 5 |
  | as flown, old against old again | 120 | 112 | 0 | 8 |

  The one-level pixels are the change's: the arithmetic is the same and the driver compiles
  another text, so a value on a rounding's edge falls the other way. Two runs of one client
  never differ so. The larger differences as flown are patches of plants: a view waits only
  for the foliage's cells within 60 m of the camera, so a patch farther off is in a still or
  not by the run's timing, and two runs of one client differ by them in 8 views. In one view
  of sur1scn1 (`z-west`) a patch of shrubs on the ground is in both old runs and neither new
  one; with the plants off that view is the same but for the one-level pixels, and the
  shader's text places no plant.
- **The GTX 960** (two passes of two 20 s runs each, every run exit 0; old client against
  new; GPU busy and the whole frame's median, ms):

  | | old | new | the look off | saved |
  |---|---|---|---|---|
  | sig1scn1, the start (on M's shelf) | 18.55 / 27.95 | 17.40 / 26.90 | 14.95 / 24.80 | 1.16 / 1.05 |
  | sig1scn1, the runway | 16.24 / 24.65 | 15.59 / 23.80 | 14.36 / 22.30 | 0.65 / 0.85 |
  | out1scn1, the start | 12.35 / 20.15 | 12.14 / 20.05 | | 0.21 / 0.10 |
  | out1scn1, by the hill | 15.03 / 24.05 | 14.77 / 23.85 | | 0.26 / 0.20 |

  All of it is the row `world: fans` (6.99 to 5.83 ms at sig1's start, 4.34 to 3.68 on the
  runway, 1.86 to 1.68 and 3.99 to 3.72 on out1). The look's own cost on the mesas goes from
  3.60 to 2.45 ms at the start and from 1.88 to 1.23 on the runway, a third less. The
  driver had not folded the repeats by itself.
- **What the mesas still cost**: against the original's mesas (12.36 ms of GPU time at the
  start in `notes/fixes-30.md`'s batch) about 5.0 ms where it was 5.9: their geometry's
  2.3 and the look's 2.45.
- **Not checked**: the Mac; VR.

## Left for later

What remains of the look is work it does once: the rock's nine samples and the scales'
seven, sixteen hashes for the weight and twelve for the field's drift and warmth. Cheaper
than that changes the picture, a little, so it is the owner's to choose:

- the slow noises (the field's 173 m, 380 m and 610 m, the beds' 90 m wander) worked out at
  the vertices and carried across a triangle, or read from a small baked texture as the
  ground's noise is: the same look to the eye, not to the pixel;
- a projection of the rock left out where its weight is under a thousandth;
- or the look held off the mesas at the lower quality levels.

## The slow noises baked (fixes-33, 2026-11-26; the default)

The owner, of the ice made anew and every mountain made anew (checklist 32): "Are we baking
the cover ...? if not, we probably should be". Nothing of the look was baked: every term is
worked out a fragment at a time. On the GTX 960 (fixes-33's `batch33a`, the look's parts
switched off one at a time, GPU busy) the look costs 2.24 ms by iva2scn1's pillars and 3.00
ms at wou1scn1's R range; the made-anew shapes without it 0.5 to 1.5 ms. A bake of the whole
look's result is not possible at the rock's density (2048 texels for 16 m); a bake of its
slow noises is. His answer: "Build the bake".

- **The rule** (`ground_noise.rs`, `LOOK_LAYER`; `mountain_look.rs`, `MERCS_MOUNTAIN_NOISE`):
  the ground's noise bake gains a fourth layer, 2048 texels a side over the blend's 12.8 km
  domain (6.25 m a texel; 16 MiB): the steep band's 29 m wander, the beds' 90 m wander, the
  field's drift (its two noises' weighted sum) and its warmth, each the shader's own
  `blend_noise` of the domain's metres, held in eight bits. Where the bake answers (asked
  for, up, the place inside its domain) the steep weight reads the layer once a fragment and
  the beds, the band's push and the field take its channels; elsewhere, and under
  `MERCS_MOUNTAIN_NOISE=live`, they are evaluated as before. The two shaders differ in one
  constant.
- **What it saves** (`batch33b`, baked against live in the same client): **0.55 ms by the
  pillars, 0.48 ms on the range**. Less than `scales,foot`'s gap in `batch33a` (1.3 and 2.0
  ms) suggested: that variant also takes the band's push away, so it changes how much of a
  mountain is rock, and its gap was never all noise.
- **What it changes**: on iva2scn1, from the shading review's 39 cameras, the live client is
  build 32's to the pixel in every frame, and the baked one differs in at most 0.03% of a
  frame's pixels by more than 8 levels (the difference times eight is black). wou1scn1's
  frames vary from run to run (build 32 against itself: 30 of 60 the same, up to 4.1% of a
  frame), so no change of the bake's shows there beyond that.
- **His yes** (2026-11-26, shown the stills and the numbers): "Default, and keep cutting".
  Baked is the default; `MERCS_MOUNTAIN_NOISE=live` is the look before.
- **Still live**: the beds' profile by height (two noises of `h`, 8 hashes), M9's sheet field
  (4 storage reads), the scales' seven samples (0.45 ms), the foot (0.55 ms).
- **Two more cuts tried and taken out** (`b3c849a2`, `e48f5318`; the 960's `batch33c` to
  `33e`): the foot's wander from a fifth layer of the bake saved 0.15 ms for 16 MiB more;
  leaving out a rock projection weighing under a thousandth (`proj`, ADR 0219's second item)
  saved 0.10 ms by the pillars and cost 0.43 ms more on the range, its branches dearer than
  the samples they skipped. And a trim gated by a constant that is false still cost the 960
  0.2 to 0.8 ms: a lever that changes the shader puts its code into the text only when asked.
  His word (2026-11-26): "Take proj out; stop here".
