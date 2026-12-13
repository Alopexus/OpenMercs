# ADR 0100: Enhanced draws plumes of smoke and fire where the cards were

- Status: **Built**, 2026-10-25, item 9 of
  the remaining tasks; unflown. **An Enhanced
  departure** in the presentation group of
  [ADR 0019](0019-the-ruleset-switch.md); Classic keeps the recovered cards
  ([ADR 0054](0054-effect-cards-and-scenery-images.md)). No `RULE` version:
  the plumes follow the cards' existing setting (`Presentation::effect_cards`)
  and reach nothing the simulation reads.
- The owner's decisions: wave 5's Q2 (design review notes, lines
  28-40), "particle plume* is actually the correct way to go ... for
  enhanced", and Enhanced keeps the cards omitted until the plumes exist
  (lines 240-246). This session's scope round (2026-10-25): **the map's
  cards first**, the wrecks' fires and the explosions to follow on the same
  system; **grey smoke** on sig2's towers, as Classic's; **lit soft
  particles** rather than ray-marched volumes; **the fires light the scene
  round them**, flickering.

## Context

The 8-bit original binds 30 smoke and fire cards that Titanium's archive
leaves out; 7 faces in 5 scenes place them (sig2's two tower smokes, lut2's
and lut5's smoke riding a path beside the crashed aircraft, lut4's fire,
mcc1's two fires; [effect cards](../world-assets/effect-cards.md), *Census*).
Classic draws them as recovered. Enhanced left them out
(`MissionWorld::omitted_images`), and nothing stood in their place.

## Decision

1. **A plume where each omitted card stood.** An identifier from `0x1A5`
   to `0x1B8` (`A9SMO*`) is smoke, from `0x196` to `0x1A4` (`A9FIR*`) fire
   (`plumes::kind_of`). The world now keeps the omitted face's corners
   (`OmittedImage::corners`); the plume rises from the middle of the card's
   lower edge and is sized by the card's width and height
   (`plumes::stance`). A card a path task carries (lut2's, lut5's) rides the
   task's transform, and is hidden while the task holds it unposed.
2. **A smoke card over a stack rises from the stack's middle** (the owner,
   2026-10-25: "a bit more central at the top of the geometry of each
   tower"). sig2's cards are wider than the towers and hung to one side,
   11 to 13 m off their middles. `plumes::stack_top` takes the highest
   corner within half the card's width of its edge, and the faces with two
   corners or more at that height (to a tenth of the card's width below it)
   joined through shared corners to the face holding the nearest one; the
   plume rises from the mean of their top corners. Only faces drawn at the
   start count: the towers' destroyed forms, hidden until a tower dies,
   stand 10 cm above the rims and up to 10 m off their middles. sig2's
   plumes rise from (17443, 3678, 103196) and (21481, 3678, 103196), the
   middles of the two octagons as drawn (checked from straight above). A
   placement's run of faces would not do: the world keeps only the first
   copy of a model placed twice. Fires, and carried cards, stand on the
   card's edge.
3. **Lit soft particles** (`hardware/plumes.wgsl`). Each plume is one
   instance of 48 billboards placed by the clock, the puff's index and the
   plume's seed alone, a new generation drawing new numbers: stateless, as
   the Mechs' own flames are, so nothing is stepped. Integer hash (PCG),
   not a `sin` hash. Smoke rises buoyant, swells, leaves the stack straight
   (its wander grows as t^1.5, its lean downwind as t^2.5, after the
   owner's note that the smaller tower's column read off its middle), and
   drifts with the props' wind (`dressing::scene_wind`). A puff is shaded
   as a ball, its surface lumped by its texture: the scene's ambient, less
   underneath; its key light wrapped round the ball; its second authored
   light, the ground's bounce, from below; the light taken 30% towards its
   own grey (sig2's ambient has almost no blue, which made the grey smoke
   olive); a cool grey albedo. A fire is 28 flame tongues low on the card
   (a third of its height; the card holds the smoke above them too), dimmer
   than full so overlapping tongues stay yellow-orange, and 20 puffs of
   darker smoke lit from below by the flames. Premultiplied over the world
   after its shadows and before the explosions, tested against its depth,
   not written; fogged by the world's law and ramp.
4. **Each fire lights the scene round it**: a point light 0.35 of the card
   up, reach 20,000 (an effect's), warm `(0.8, 0.45, 0.16)`, flickering by
   two sines, under the preset's light law (Enhanced's falloff).

The looks were iterated with the owner from review-probe stills; each
approved shader is kept on the share, `imports/remake/world/item9/looks`
(look 1 the first he approved, look 3 the light pass, look 4 the fires he
approved; the committed shader is look 4 with the straighter column), with
the frames he saw in `frames` and the run helper `run.py`.

## Levers

`MERCS_PLUMES=off` leaves the plumes and the fires' lights out (the
control). The cards' own lever, `MERCS_WORLD_EFFECT_CARDS=recovered`, draws
the cards instead under Enhanced, and then no card is omitted and no plume
stands. The software rasteriser draws no plumes (`Device::draw_plumes`
defaults to nothing); the fires' lights still reach it.

## Not built

- **Soft edges where a plume meets geometry**: the world's pass has no
  depth texture a particle can read, so a puff meets the ground or a wall
  at a hard line. It shows least at the tower tops; most where a fire's
  flames meet the ground.
- **Sorting**: a plume's puffs blend in index order, not far to near; with
  thin grey smoke it does not show.
- **The wrecks' fires, the death explosion and the impact explosions** stay
  as they are (ADR 0039, ADR 0058); they are the stream's next step.

## Evidence

See [effect cards](../world-assets/effect-cards.md), *The Enhanced plumes
(item 9)*.
