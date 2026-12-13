# ADR 0106: Enhanced draws its own projectiles and lights them

- Status: **Building**, 2026-10-27, unflown. **An Enhanced departure** in
  the presentation group of [ADR 0019](0019-the-ruleset-switch.md); Classic
  keeps the original's projectile models, their colour sheet on the ground
  and their lights. No `RULE` version: nothing here reaches the simulation
  (the Gauss's and PPC's speed are [ADR 0105](0105-enhanced-retimes-gauss-ppc-and-autocannons.md)'s).
- The owner's decisions: design review notes, "The impacts'
  stills", "The projectiles' rework" and the looks after them.

## Context

The original draws a laser as a 13 m flat-coloured box, a missile as a body,
a PPC bolt and a Gauss slug as sprite tags (a grey ball for the Gauss), and
lays a square of the shot's palette colour on the ground under every shot
(the mark pool's glow), with a point light for a firing cycle's first shot.
The owner: "The lasers are mostly correct, but need to be emissive and
instead of the current colour sheet that weapon projectiles apply to the
terrain, for enhanced mode we should replace that with the use of our
proper lighting system to illuminate the scene." The world has no bloom, so
emissive means bright additive light on item 9's plume pass.

## Decision

Under Enhanced, where the GPU world draws (`Client::bolts_on`: Enhanced's
pieces on, `MERCS_BOLTS` not `original`), in `crates/mercs-client/src/bolts.rs`:

1. **The colour sheet is gone** under every projectile (`Client::ground_glows`
   lays none); the shots light the ground with point lights instead.
2. **A laser's bolt is a beam** (`PlumeKind::Beam`, `plumes.wgsl`'s
   `KIND_BEAM`): three puffs stretched along the bolt's 13.2 m, a white-hot
   core (7, 5 or 4 units thick for a large, medium or small laser), a halo
   of its colour 3.5 times as wide and a faint glow 9 times, flickering a
   little; its colour the bolt's palette entry through the base palette
   (`Client::laser_colours`). The original's box is not drawn. The way rides
   in the plume's seed (a streak's bearing and climb).
3. **Every laser bolt has a light** of its colour, 25 m across, put after
   the explosions', fires' and beacons' and nearest the player first, as the
   world takes the first 32 lights; the original's light for a laser's
   first shot is dropped. The other projectiles keep the original's light
   until their own look.

Approved on stills at night and by day (the owner: "The beam and it's light
both look good to me").

4. **A Gauss slug** (`PlumeKind::Bolt { ppc: false }`; the owner: "quite
   small ... accelerated by the rifle at immense speed", then "the trail
   streak ... can be a little longer"): a white-hot slug 8 units across in a
   tight glow, a bright white-blue streak up to 50 m behind it and a faint
   trail up to 160 m, each no longer than it has flown and fading to its
   tail; a small cool light. The grey ball is not drawn. At ADR 0105's
   815 m/s it reads as a flash of light.
5. **A PPC's bolt** (`PlumeKind::Bolt { ppc: true }`, `Globe`, `Arc`; the
   owner's MechWarrior 5 screenshot, then "a light blue pulsating ball of
   concentrated energy with small arcing electrical tendrils similar in
   appearance to a plasma globe", the arcs to what it passes, and that they
   "jump around"):
   - a thick blue-white beam trailing up to 120 m, fading to the muzzle,
     with three jagged arcs twisting round it, struck anew every 0.04 s
     (kept as it was: "Keep it as it is");
   - its head a plasma ball: a light-blue core pulsing nine times a second
     in a soft glow, seven forked tendrils crawling round it;
   - bright jagged arcs from the ball to the ground and the nearest
     structure within 15 m and to the nearest two Mechs within 20 m
     (`bolts::reached`), none in its first 15 ticks (so not to the Mech
     that fired it), each jumping every 10 ticks on its own beat to a new
     point (the ground up to 4.5 m about, a structure along its box, a Mech
     from its feet to its shoulders and to either side), a spark where it
     lands;
   - a strong blue light at its head. Presentation only; no damage.
6. **A PPC on the player's displays and HUD** (the owner: "a small static
   effect on the MFDs of the mech being passed", "Any PPC passing close",
   then the HUD panels "very mild if the PPC ball is just in range ... more
   severe if it's close and momentarily extreme if hit by the PPC, then
   settling down on a curve"):
   - a ball passing within 20 m of his Mech (`bolts::passing`, 1 at the
     body) takes the remade cockpit's screens' signal as a lighter PPC hit
     does (`cockpit_instruments`, 60% of a full hit at the body);
   - the Enhanced HUD's turned panels glitch (`hud_static`,
     `instrument::Canvas::glitch`): a hit at its charge or a pass at 0.6
     times the square of its nearness sets the strength, which settles over
     0.8 s on a square; up to three bands of 20 to 60 rows of a panel cut
     out and drawn again shifted sideways (2 px faint to 46 px at full),
     repainted from their brightness in magenta or cyan and, past a third,
     red and blue ghosts either side; the rest flickering; up to eight
     streaks of static. The frame's own plane (the reticle, the compass) is
     left still. Halved under less flashing.
   The review shows both: `MERCS_DEBRIS_REVIEW_INCOMING=1` fires at the
   player (a round from no actor, so it may strike him), `_MISS` by how far;
   its log prints the glitch's strength each frame. A review lends the GPU
   world to its pictures between frames, so the step asks the rule
   (`bolts::lever_on`, the pieces on), not whether the world is resident.

The runtime keeps the weapon pace it applied (`MissionRuntime::weapon_pace`),
so the review's rounds fly as a mission's do.

7. **A missile** (SRM, LRM and streak, torpedo, Arrow IV; the owner: "a
   bright exhaust flame, a smoke trail behind each missile ... and a
   moving light", then three rounds of notes): its body the original's
   model, but the model's own flame faces left out
   (`bolts::trailing_faces`: any face starting at the body's rear cap and
   reaching past it, `8798`'s two crossed triangles 1.8 m long, drawn
   black in the review and through the flame); a brand's flickering flame
   (`PlumeKind::Streak`) from just behind the rear cap (`bolts::body_rear`,
   measured from each model: the SRM/LRM's 2 m behind the shot, Arrow IV's
   at its origin with its fins round the flame); a warm light 15 m across;
   and a smoke trail (`bolts::Trails`): its path sampled every 2 ticks, a
   puff laid each 0.6 of its size (at least 40 units) apart, 0.2 to 0.9 m
   across new and 0.9 to 1.6 m spread for an LRM to Arrow IV, light grey,
   thinning away over 0.8 s and rising, one billboard each. The original's
   missile trail particles (`CloudKind::Missile`) are not drawn. No glow
   at the nozzle (tried, declined). Approved: "Lets fix that last detail
   and then I think it's good."
   Its body is not the palette's (entry 0, black in 120 of the 122
   palettes) but a dark gunmetal `(46, 48, 52)`, its fins and other parts
   `(28, 30, 32)` and its warhead (the body's front fifth) `(84, 86, 88)`,
   lit by the scene (`bolts::missile_colours`; the owner: "Gunmetal grey",
   then "half way to black from there").

8. **A ballistic round's tracer** (weapon type 5: the machine guns', the
   AMS's and every autocannon's, plain, Ultra and LB-X; the owner: "Hot
   tracer streaks ... sized by calibre"): a beam (`PlumeKind::Beam`) in hot
   orange-yellow back from the round, no longer than it has flown, by its
   damage 1.5 to 7 units thick and 4.5 m (a machine gun's) to 10.5 m (an
   AC/20's) long (`bolts::TRACERS`), in place of the original's long box
   (`8692`) and its tracer puff (`CloudKind::Tracer`); an autocannon's with
   a small warm light (12 m), a machine gun's with none. **Muzzle sparks**
   (the owner: "throw a few sparks on occasion from the weapon firing the
   AC rounds"): a round leaving the barrel throws, one time in about three
   (an AC/2's) to two (an AC/20's), sixteen hot orange sparks forward in a
   cone from the muzzle (`PlumeKind::Gauss` with a negative cone: no
   flash), half a Gauss spark's speed and no finer than 8 cm, so they read
   at fighting range (a finer first version was compared and declined);
   `MERCS_MUZZLE_SPARKS=always` throws them every round, for a review.

9. **A flamer** (weapon type 8; the owner: "a stream of lit fire
   particles instead of the original's flame tags"): each of its stream's
   projectiles a blob of fire (`PlumeKind::Jet`) in place of its sprite
   tags (`8941` to `8948`), 0.75 m across growing to 2.7 m over its life:
   twelve puffs of churning flame (the explosions' jagged shading) flaring
   and dying in turn, cooling warm yellow to orange to deep red and fading
   at its end, a little smoke trailing it lit by the fire; the stream's
   first blob carries a flickering warm light (20 m). Where it lands, its
   card (effect 10, a flamer's or an inferno's) gives way to item 9's lit
   fire 3.5 m across and 6.5 m high (`debris::FLAMER_FIRE`), catching and
   dying down over 0.6 s at either end of its 5 s, the first three with a
   flickering light. Three looks: the first, a toned-down second, and the
   middle of the two, chosen ("The new middle version is great").

## Cost

Measured 2026-10-27 on the RTX 3090 at 1920 by 1080 with ADR 0104's cost
run and its new volleys (`MERCS_DEBRIS_REVIEW_COST_FIRE=1`: over three
seconds, every quarter second two large lasers, a PPC, a Gauss slug, an
AC/20 and an AC/5 round, four machine-gun rounds and five flamer blobs at
the three dying Mechs, and twice an LRM-20's twenty), against the same
frames with `MERCS_DEBRIS=cards` (the original's cards and rounds), two
runs each:

| | device ms, median | p95 | compose ms, median | p95 | most plumes |
| --- | --- | --- | --- | --- | --- |
| Enhanced, with the volleys | 5.35, 5.74 | 6.31, 6.79 | 5.09, 5.31 | 7.10, 7.26 | 13,895 |
| the cards, with the volleys | 4.17, 3.87 | 4.91, 4.64 | 4.87, 4.71 | 6.81, 6.20 | 0 |
| Enhanced, no volleys (ADR 0104's run) | 4.96 | 5.73 | 4.84 | 6.31 | 8,675 |

So at this heavy peak the debris and the projectiles together cost about
1.2 to 1.9 ms of the GPU (median) and 0.2 to 0.6 ms of the CPU's
composition; the projectiles' share is about 0.5 ms of the GPU over ADR
0104's 1.0 ms. ADR 0104's run alone now reads 4.96 against its 4.46 to 4.74
then, the impacts of decision 13 among the change, within about two runs'
spread. The first frame's composition (500 to 600 ms against 200 to 230)
is the new shaders' first use. A headset draws twice; its cost is for the
flight's `MERCS_GPU_TIMERS`, and his slower machines' for their own runs.

## Still to build

Nothing of the looks; the rework (with ADR 0105's rules) waits for the
owner's flight, and its cost on his slower machines with the debris's.
