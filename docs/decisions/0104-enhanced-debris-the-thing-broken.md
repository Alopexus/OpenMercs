# ADR 0104: Enhanced answers the burst's cards with pieces of what was struck

- Status: **Building**, 2026-10-26, item 13 of
  the remaining tasks; unflown. **An Enhanced
  departure** in the presentation group of
  [ADR 0019](0019-the-ruleset-switch.md); Classic keeps both originals'
  cards (effect records, "The burst, and
  the debris mover"). No `RULE` version: nothing here reaches the
  simulation.
- The owner's decisions: design review notes, "2026-10-26: item
  13, the Enhanced debris rework, the question round" and the stills after
  it. Scope: the impact bursts, Mech deaths and their parts, buildings and
  vehicles, and the explosions and wrecks' fires; **presentation only**;
  **the thing, broken**; **settle, then fade**.

## Context

Both originals answer a ballistic round's landing, a missile's (its second
spawn, `0x10B`), a burning wreck's pops and a static object's end with a
burst of effect index 11: four, eight or sixteen small authored cards,
tumbling, bouncing and shedding a smoke cloud every reference frame. The
cards are the simulation's: each throw takes six Gaussian deviates, each
bounce a coin, each cloud sixty uniform draws, all from the streams the AI
draws from. Replacing them in the simulation would re-phase every Enhanced
fight; drawing over them changes nothing that is played.

## Decision

1. **The cards stay in the simulation, undrawn under Enhanced.** Every
   index-11 effect (a burst's card, flying or lying) and every card trail
   (`CloudKind::Card`) is left out of the frame where the pieces are drawn
   (`debris::Debris::replaces_cards`: the look is not Classic's, the GPU
   world draws, `MERCS_DEBRIS` is not `cards`). The CPU stage, which draws
   no pieces, keeps the cards.
2. **Each card is answered by six pieces** (`debris::Throw::piece`), found
   by its spawn's generation the step it appears: clods in the ground's
   colour and stones of it greyed, 10 to 60 cm across, thrown up and out
   at 4 to 11 m/s, tumbling, falling at the map's gravity (9.8 m/s² times
   its multiplier), bouncing once and lying still; after 25 s they sink
   away over 3 s. Placed by their card's spawn, number and the clock alone,
   as item 10's splinters are: nothing is stepped. Drawn lit and shadowed
   through the dressing's instanced draw, their four stone meshes appended
   to the props' set (`Dressing::debris_base`) or held alone where a map
   has no props.
3. **The ground's colour** is the floor image's mean texel
   (`debris::mean_colour`), which a remade recipe's albedo mean is scaled
   to (`Recipe::colour`), so it is the drawn ground's under either look.
4. **A burst on the ground** (its first card within 1.5 m of the support)
   **throws up soil and dust** (`PlumeKind::Dust`, item 9's lit particles:
   a column thrown up fast that hangs and sinks, a skirt rolling out, gone
   by 2.6 s, in the ground's colour) **and leaves a blast mark**
   (`PlumeKind::Mark`; the owner: "a blast mark decal could be left on the
   ground where the impact occured", then "a bit more jagged and
   blast-like, perhaps with a few lines cast from the centre indicating
   scrapes from the exploded munition"): soot 3.2 m across, ragged by its
   bearing, scorched darker at its middle, eight scrapes cast out from the
   centre, laid on the ground's slope under it, lying 60 s and fading over
   5 s. At most 64 marks and 400 throws are held, the oldest going first.
5. **Culled when unseen** (Q10): a throw or a mark out of the player's
   sight for 15 s is let go, as item 10's bursts are.
6. **Armour off a Mech** (`debris::Surface::Armour`). The client says
   what a burst struck (`Client::debris_surface`): a shot that landed
   there this step says it (the ground and scenery are the ground's);
   otherwise a burst inside a Mech's body, a cylinder about its feet three
   quarters of its clearance wide and twice it high, is that Mech's
   armour, which takes in a burning wreck's pops. Each card throws three
   shards of plate (two jagged slab meshes, 12 to 45 cm) in the Mech's
   remade scheme's first colour, its second, or bare steel, scorched dark
   off a wreck, flung away from the body, bouncing and settling flat; and
   five sparks, glowing streaks that burn out within half a second. The
   burst's first card adds a white-hot flash, seven thick streaks gone in
   0.08 s, and a grey puff 2.6 m across (the dust's kind, in grey). No
   dust off the ground and no mark. Judged by the owner on the remade
   Commando (bet1scn1) and Catapult (gra1scn1).
7. **Buildings and vehicles.** An object's colours are its two main ones
   by the area of the faces it stands in, each face its image's mean or
   its albedo (`debris::face_colours`, `Client::scenery_colours`,
   remembered by handle). A burst a shot landed on scenery with, or one
   inside a static's box (a removal's own burst), throws four chips a card
   in them (`Surface::Building`, 8 to 38 cm) and a puff of dust in the main
   one. **A static object's removal** (`MissionRuntime::scenery_removed`,
   once each) throws rubble (`Surface::Rubble`): a chunk a 20 m³ of its
   box, 24 to 120, a share of its narrower side across (25 to 120 cm at
   the base), from anywhere in its upper two thirds, out from its middle
   and up, 15% of them burnt; a dust cloud as wide and high as it in its
   main colour, which the shader keeps up longer the wider it is (to three
   times a burst's); and a blast mark at its foot sized to it (3.2 to
   25 m). The simulation's own wreck thrown apart and the original's
   destroyed form stand as before in both presets. The owner's stills:
   mcc1scn1's and gra1scn1's buildings against Classic. A second look,
   40% of the chunks a broken wall's grey `(158, 152, 142)`, the rest
   lifted 30%, the dust halfway to the grey, was declined: "I think I
   preferred v1 honestly. the darker chunks and smoke suited better".

8. **A Mech's parts and a wreck's pieces lie on** (`debris::Ghost`). The
   simulation finishes a thrown part 1,810 ticks after its throw; under
   Enhanced one let go with its time run out (no more than five ticks
   left) and lying still is kept as a copy and drawn beside the
   simulation's own (`Client::drawn_parts`), where it lay, until 25 s after
   its throw, then sinks away over 3 s (the owner: "they can persist just
   as presentation details for a bit longer before fading under our new
   rules", then "25 s seems good to me for the parts too"). One shot apart,
   or still in the air, goes as before. At most 128 are kept, each culled
   unseen. The simulation is untouched: the review's Enhanced kill keeps
   11 parts live at 9.5 s with the copies on and with `MERCS_DEBRIS=cards`.

9. **Scorch marks** (the owner: "a few scorch marks on the terrain where
   the chunks come to rest ... and definitely a large one at the position
   where the mech exploded"): a blast mark where a thrown part first comes
   to rest, three times its radius across (1 to 3.5 m), and one under a
   Mech that dies within 1.5 m of the ground, 1.6 times its clearance
   across (7 to 14 m); each as a burst's mark, lying 60 s.

10. **The explosions** (the owner: "The explosion cards themselves can
    also be replaced with a new set of modern volumetric explosion visual
    effects", then "Lit particles", every group; the look iterated over
    six videos to v6, approved: "That's looking very nice now"). Under
    Enhanced the cards of the death (13), the missile (3), the PPC (6), the
    torpedo (34), Arrow IV (35) and an ammunition bin or a shot-apart part
    (7) are not drawn (`Debris::hides`); each spawn is answered on item
    9's plume pass by `PlumeKind::Explosion` (`debris::EXPLOSIONS`, a
    fireball 3 to 14 m across):
    - a white-hot flash (no wider than 6 m), then a fireball of jets of
      flame bursting out along their own ways, stretched along them while
      fast, travelling on and swelling as they fade (the owner: "keep
      expanding in size as they fade out ... continue on their thrown
      trajectory"), cooling white-yellow to deep red, electric blue for a
      PPC; then grey smoke rising and spreading, lit orange on its
      underside by the fire;
    - every flame puff drawn jagged, not round (the owner: "a bit more
      jagged and explosion-like"): its rim thrown out by layered noise,
      its inside churning hot and cool with the clock;
    - burning brands (28 from a death, 6 from a missile): an ember thrown
      up to 20 m with a flame trailing back along its flight
      (`PlumeKind::Streak`) and thick murky smoke left where it flew and
      smouldering where it lands (`PlumeKind::Puff`, the owner: "thick
      murkey smoke that follows the thrown fireballs and chunks"); thrown
      parts trail the same smoke; one brand in three starts a small fire
      where it lands, burning 5 to 10 s; two sparks a brand;
    - a death plays out with four secondary bursts over 2 s (the owner:
      "more spectacular and drawn out");
    - a ring of dust racing out along the ground under a blast near it
      (`PlumeKind::Shock`);
    - the original's yellow point light and ground glow left out where the
      explosion stands in, and its own light instead: a very bright flash
      for 0.15 s, then the fireball's warm light flickering erratically
      (`debris::erratic`; the owner: "more erratic and flickering
      different brightnesses"), judged in a night scene;
    - a burning wreck's ten seconds: a continuous fire (8.5 m, item 9's)
      with its own flickering light, its pops small flares and their
      bursts one scorched shard and two sparks; at the burn's end the
      fire goes out, its last smoke rising on, rather than shrinking
      ([ADR 0118](0118-a-wrecks-fire-goes-out.md)), and so do the small
      fires its brands start on the ground round it
      ([ADR 0122](0122-the-pieces-fires-go-out-and-the-skate-sparks.md));
    - a heavy hit's chunks: a missile's, Arrow IV's, an AC/10's or
      AC/20's, a PPC's, a Gauss slug's or a torpedo's above water throws
      2 to 12 chunks of the ground or the building, sized by the weapon,
      out of the surface it struck, and the AC/10 and up a dust plume
      ([ADR 0118](0118-a-wrecks-fire-goes-out.md), part two;
      `MERCS_HIT_CHUNKS=off`);
    - the heavy hits' craters pressed into the drawn relief ground, a
      shallow bowl and its scorch, kept for the mission
      ([ADR 0125](0125-heavy-hits-press-craters-into-the-drawn-ground.md);
      `MERCS_CRATERS=off`);
    - a shake of the cockpit's view near a blast (`Debris::shake`, added
      in `Client::placement`, never in a headset; `MERCS_EXPLOSION_SHAKE=off`);
    - every plume puff faded within 1.5 to 6 m of the eye, so a burst on
      the cockpit is not a wall across the view.
    Classic keeps the cards, their light and glow. The review's frames for
    a tick are taken before its spawn or kill: taken after, a killed Mech
    was hidden a frame before its parts were thrown (the owner saw it), in
    both presets and in no flight.

11. **The PPC** (the owner, the impacts' video: "the PPC needs work";
    then "the jagged connecting arcs are not quite what I had in mind ...
    a large number of white sparks out from the impact point ... a very
    bright almost white flash at the impact point of a PPC that decays
    over half a second"; then "should grow before it fades out ... the
    blue ring on the terrain could probably expand"). A PPC's explosion
    (4.5 m) is a nearly white flash at the strike, swelling to about three
    times its first size as it fades over half a second, its light fading
    with it; about 120 white sparks (its own plume's 34 and two plumes of
    sparks alone, `PlumeKind::Explosion::sparks_only`), each a streak
    along its flight with a faint blue halo, falling and out within a
    quarter to three quarters of a second; a small blue glow, no smoke;
    on the ground a scorch 2.6 m across and a blue-white ring round it
    (`PlumeKind::Sear`) spreading out over 0.8 s to 5.2 m and fading over
    3 s. Built over seven looks; forked electric arcs were built and
    dropped. Its last look (`video/item13-ppc-night-v4-enhanced.mp4`) is
    approved ("I'm happy with it"). A stretched puff now runs between its two
    ends in the world rather than its length across the screen
    (`plumes.wgsl`), which joined the arcs and left the death's jets as
    they were.

12. **The nuke** (effect 22, the scripted `cNUKE`; the owner: "a large
    fireball and mushroom cloud", then "Kill-zone scale", "About 60 s",
    "Keep it, add light"). Its card is hidden as the other explosions'
    (`debris::NUKE_INDEX` among `EXPLOSIONS`), and it is drawn in sixteen
    plumes of the explosion kind (`PlumeKind::Nuke`, bit 10 of the kind
    word, its part in bits 11 to 14, the ground's colour in five bits a
    channel above; `plumes.wgsl`'s `NUKE_*`) from the ground under it:
    - a blinding white flash, swelling to about 360 m across as it fades
      over 0.8 s;
    - a fireball (its width 100 m, the sweep's kill reach) swelling within
      1.2 s to twice that, 200 m across (the owner, the first video:
      "The initial blast needs to be much larger but everything else is
      looking excellent"), held until its rise spreads it wider, to 260 m
      as it reaches 280 m up; churning and cooling white to deep red over
      about 10 s, settling into the cap's core;
    - the cap: smoke round the fireball first, opening into a ring that
      rolls up its inside and down its outside, lit orange from within
      while the fire burns, dark grey-brown lightening as it ages;
    - the stem: dust in the ground's colour drawn up from the ground into
      the cap, wide at its foot;
    - the base surge: dust rolling out along the ground to 240 m;
    - the shockwave (decision 10's) racing out to 400 m; brands as a
      death's, 30, with their fires; a scorch 60 m across at the middle
      and six of 50 m round it, 40 m out, each on its own slope;
    - its light a flash eight times an explosion's base strength over
      0.8 s, then the fireball's warm light rising with it and flickering
      as it dies away over 6 s, reaching 400 m; the cockpit's shake a long
      rumble dying away over 2.5 s;
    - everything drifting downwind after 6 s and thinning away from 30 s,
      gone at 60 s (the blast held 62 s).
    The original's palette white-out is kept as it is (both presets).
    Past the most explosions held the oldest go first, **but never a
    nuke**: its sweep's kills raised 64 on gra1scn1 within 15 s and
    pushed it out (`make_room`). The review fires it as the script does
    (`MERCS_DEBRIS_REVIEW_CODE=22`: `fire_scripted_nuke`, its sweep and
    sound); the review's pictures do not show the palette, so not the
    white-out, which the window does (the client handover, 2026-09-08).

13. **The autocannons', Gauss rifle's, lasers' and machine guns'
    impacts** (the owner: "Shell burst by calibre", "Heavy kinetic hit",
    "Lasers, Machine guns and AMS"; then "a lot of sparks" for the Gauss
    and "some sparks" for the machine gun; the stills approved). A
    ballistic burst's first card finds the round that threw it among the
    step's impacts (`impact_effect` 11, within 2 m); its damage tells the
    calibre, and the Gauss rifles (weapon type 7) alone do 15 among the
    ballistic classes (`is_gauss`, a test pins it against the catalog):
    - **an autocannon's shell** (`debris::SHELLS`; plain, Ultra and LB-X
      by their damage): an explosion 1.5, 2, 3 or 4.5 m across for 2, 5,
      10 or 20 damage, its smoke rising 1.6 times that, a plume of hot
      orange sparks (an explosion's sparks alone, not electric), the
      AC/20's four brands and its shockwave (none below it);
    - **a Gauss slug's strike** (`PlumeKind::Gauss`): no fire; a hard
      white-blue flash 4 m across and its light, gone in 0.15 s; a cone of
      sparks and fragments thrown on along its line glancing up, and five
      plumes of sparks all round; a dust column 4.5 m by 8 m; three times
      a burst's pieces; a gouge of three marks along its line;
    - **a laser's hit** (effects 0, 1 and 2, `debris::HITS`, its card
      hidden): a glowing burn 1.5, 1.1 or 0.8 m across in its beam's
      colour (its bolt's palette entry through the base palette,
      `Client::laser_colours`; a laser red while the base is still the
      black neutral, as in the review), sixteen molten sparks, a wisp of
      smoke and a small scorch;
    - **a machine gun's or an AMS's** (effect 5): a flash, ten hot sparks
      within 0.3 s, a kick of dust off the ground and a pock;
    - the scorches and pocks held apart from the marks (96), so a burst of
      fire does not push the larger marks out; the hits 3 s (192 held).
    The review fires a real round (`MERCS_DEBRIS_REVIEW_WEAPON=<catalog
    name>`, with `_SALVO`).

14. **Everything thrown rests where it comes down** (round six, 2026-11-05;
    the owner, round five's flight: "Dirt debris kicked up from ground
    impacts sometimes comes to rest hovering above terrain relief rather
    than properly sat upon the relief, lets fix that", then "this also
    seemingly impacts the placement of fire motes from an explosion or
    other source"). **The cause**: a throw's pieces all came down on one
    height, the ground under the hit (`Throw::ground`), and an explosion's
    brands on the ground under the explosion (`Blast::ground`), wherever
    each landed; a heavy hit's chunks sampled the ground once where a fall
    to the hit's height would land, and their bounce's end never. On level
    ground that is right; on a slope a piece thrown 10 m downhill lay 3 or
    4 m over the relief, one thrown uphill under it (hidden), and a brand
    thrown 50 m lay as much as 9 m up. The drawn ground was not the cause:
    within 512 m of the eye the relief ground draws level 0, the
    simulation's heights to the bit (`relief_ground::drawn_height_in`), and
    the census found no corner where the drawn height and the support
    differ; a crater's bowl is shading and a parallax only (the ground's
    depth is not written), so nothing can sink into it unseen.
    **Now** each piece, chunk and brand is followed along its own fall
    (`debris::meet`, the step's new ones once, as they are made): marched
    0.08 s at a time against the support under it (`height_below`, no
    higher than 4 m over the hit, or the hit's own height off a building,
    a Mech or rubble, so nothing lands on a roof it was not thrown over)
    and halved ten times, so it comes down where its fall meets the ground,
    rising or falling, and a piece's bounce ends on the ground where it
    stops (`Fall::rests`, `Fall::settle`). A brand's ember and the ground
    fire it starts lie on that ground. A fall never over the ground it is
    thrown from (into a bank) comes down as before; one meeting nothing,
    50 m down. **The census** (`MERCS_DEBRIS_REVIEW_REST`, below), each
    piece's lowest drawn corner against the drawn ground under it, on
    `bet1scn1`'s steepest even relief near the start (39%, 21 degrees;
    a five by five grid of bursts, twelve heavy rounds, nine missiles'
    explosions and an Arrow IV's):

    | | before: over 5 cm | max | after: over 5 cm | max |
    | --- | --- | --- | --- | --- |
    | clods (192) | 104 | 661 cm | 0 | 4 cm |
    | chunks (72) | 10 | 31 cm | 0 | 5 cm |
    | brands' embers (64) | 45 | 877 cm | 1 | 271 cm |
    | brands' ground fires | 11 of 12 | 695 cm | 0 of 13 | 0 cm |

    On `sol5scn1`'s (42%, 23 degrees) the same: clods 104 over 5 cm
    before (816 cm at most) and none after (2 cm); chunks 15 (90 cm) and
    none; brands' embers 48 (851 cm) and none; their fires 9 of 14 and
    none of 16. The flat control (the same volley on level ground) on
    `bet1scn1` is the same before and after: no clod, chunk or brand over
    5 cm. On `sol5scn1`'s low ground (0.6 m under the floor plane) the
    AC/20's, Gauss slug's and PPC's chunks lay 0.5 to 0.6 m over it before
    and after alike, **not yet explained**: the support answered the floor
    plane (0) for them when they were thrown and the relief (-0.6 m) at the
    census, while the clods and brands of the same volley lay right (a
    first guess, the hits reported under the relief, changed nothing and
    was taken out). Settling cost 1.07 ms over the whole census run
    (25 bursts, 12 rounds, 10 explosions), 0.10 ms in its worst step. The one brand left over
    the ground after (the Arrow IV's, 54 m off, 2.7 m over level ground)
    is not explained yet: the support under it reads the floor at the
    census, so what it met at its landing is no longer there (a vehicle's
    top is the likeliest; the support's moving boxes count). `MERCS_DEBRIS_REST=hit`
    rests everything on the ground under its hit as before; the console
    says the rule once.

## Cost

Measured 2026-10-26 on the RTX 3090 at 1920 by 1080
(`MERCS_DEBRIS_REVIEW_COST=1`: three Mechs killed 30 m ahead half a second
apart, six salvos of six missile impacts among them, six seconds at sixty
frames; the same frames with `MERCS_DEBRIS=cards` the control, the
simulation being the same): at the peak, 8,675 of the debris's plumes
(nearly all trail puffs). The CPU's composition rises by 0.15 to 0.3 ms a
frame at the median; the device's wait (its GPU time with a read back
that is the same every frame) by about 1.0 ms at the median and 1.2 to 1.5
ms at the 95th percentile (4.46 to 4.74 ms against 3.43 over four runs).
Leaving out one part at a time (`MERCS_DEBRIS_COST_OFF`: `trails`,
`flames`, `blasts`, `fires`, `dust`, `marks`, `pieces`) moves the median
by no more than the runs' own spread, about 0.3 ms: the cost is spread
over every part, with no one to cut. Drawing a mark's or a puff's plume as
one billboard, not 48 (`hardware::plumes::single_run`), left the time
where it was: the cost is the pixels' overdraw, not the vertices. A
headset draws twice at a higher resolution; its cost is to be read with
`MERCS_GPU_TIMERS` in a flight.

## Levers

`MERCS_DEBRIS=cards` keeps both originals' cards under Enhanced (the
control). `--probe debris-review <scene>` (the launcher's `-ProbeName
debris-review`) spawns one burst on the ground ahead of the player
(`MERCS_DEBRIS_REVIEW_RANGE`, `_CODE`, `_AT`) and writes frames from the
cockpit; `MERCS_DEBRIS_REVIEW_TARGET=mech` on an AI Mech's body instead
(`_CHASSIS` picks it by name, `_OUT` how far in front of its body origin);
`=building` blows up the nearest building-sized static
(`MissionRuntime::destroy_static_for_review`, or `_SCENERY` by index). The
log tallies what the throws struck.
`MERCS_DEBRIS_REVIEW_REST=slope` (or `=flat`, the control; `_AT=<x>,<z>`
a place of the caller's) lands the rest's census (point 14) on the
steepest even relief within 400 m of the start and writes `rest.csv`, a
line a piece, and close stills (`rest-field.png`, `rest-worst.png`,
`rest-brand.png`; `_LOOK`, `_BRAND`, `_CAMERA` and `_BRAND_CAMERA`, as
a first run prints them, give a second run the same pieces and views).
The stills the owner saw are on the share, `imports/remake/world/item13/`
(`v1`, `v2`, `v3`, `armour-v1`, `armour-v2`, `buildings-v1`,
`buildings-v2`, `parts-v1`, `parts-v2`).

## Still to build

The nuke's look approved on video; the explosions' cost measured (VR
first) before a flight build. Heat shimmer was offered and left out.

## Amendment, 2026-11-15: an impact the pool refused still explodes

The owner, checklist 23, on bet1scn1's Armored Scouts (`tankb`): "some
LRMs are not exploding upon reaching their target, rather they just simply
disappear". **Measured** in his recorded flights (`MERCS_MISSILE_TRACE=1`
under `--replay-check`, `missile_trace.rs`): every missile struck (the
scout, its wreck or its thrown parts), and its impact went to the effect
spawner as ever, but the spawner refused most of the cards. It refuses a
fourth live card of an index within 5 m and a card with no free slot of
its index (effect 3 has eight; each card lives 253 ticks), both builds'
rule (`mercs_sim::effects::CROWD_LIMIT`, ADR 0199's *The splash*). Of an
LRM 15 salvo of fifteen on one standing target the first three draw and
the other twelve none: of the Catapult's LRM impacts, 9 of 60 drew a card
in `fleet-e-bet1scn1-20261115-152446`, 47 of 180 in `-152639`, 69 of 193
in `fleet-e-wol1scn1-20261115-145037`. Under Enhanced the card is what
raises item 10's explosion, so a refused card is a missile gone with no
fire, no smoke and (a refused spawn is silent) no sound.

**Decision, presentation only.** Each step, the impacts of an
explosion's index ([`debris::EXPLOSIONS`](../../crates/mercs-client/src/debris.rs))
with no new card at their point (`debris::refused_impacts`, matched one
card to one impact) are answered by the same explosion (a burning wreck's
pop near one), marked an **echo** (`Blast::echo`): no brands, no light and
no shake (the cards that did place give those), and past the most held
(`MAX_BLASTS`) the echoes go first, so a death's explosion is kept as long
as before. The simulation is untouched: the pool, its refusals, the
splash (RULE 101) and the shared stream are as they were; nothing is read
back. Classic draws the original's cards and keeps its refusals.

**Lever.** `MERCS_REFUSED_IMPACTS=hidden` draws nothing for a refused
impact, as before (the control). The self-test clip
(`MERCS_SELFTEST_MISSILE_CLIP=open`, the Catapult's own LRM 15 at a
Commando pinned 120 m off on bet1scn1) gives the same frames to the pixel
until the first refused impact (frame 222) and a missile's fire for each
missile after it: `<lane-scratch>\lrm\stills\report2-clip-side-before-after.png`.
Not measured: the echoes' cost on the GTX 960 (a salvo raises up to
twelve more explosion plumes, each held as long as an explosion is).

## Amendment, 2026-12-23: the relief is solid to what is thrown

The owner, after flying the Warhawk's ER PPCs: "occasionally debris chunks
from weapon impacts with the terrain ... float well above the terrain
relief still, instead of settling upon the surface". **The cause**: under
Enhanced a shot at raised or sunken ground strikes a tile of the relief,
which is scenery to the simulation, so what it threw was settled as off a
building, on nothing higher than the hit. A piece thrown up the slope then
found nothing to rest on, and `height_below` answers nothing with the
floor plane at `y = 0`: in a valley of the relief it hung there, on a hill
it lay buried. Point 14's unexplained chunks on `sol5scn1`'s low ground
were the same. A burning brand had one more way: a fall of more than 50 m
ended there, in the air.
**Now** the relief is solid to everything thrown (`debris::rest_ground`:
where it stands higher than a piece may rest, the piece has met it), what
is thrown off a relief tile or a terrain sheet rests as off the ground, up
to 4 m over the hit, a bounce into a cliff ends at it, what is thrown into
a bank stays at the hit, and a fall is followed 300 m. The marks take the same ground. Off a building nothing
lands on its roof, as before. The simulation is untouched.

**The census** (`MERCS_DEBRIS_REVIEW_REST=wide`, `probe/debris_wide.rs`): the
same rounds before and after from 16 places on each of `rec1scn1`,
`gra4scn1`, `out2scn1` and `lut4scn1`, each piece against the relief, the
terrain sheets and the drawn faces under it.

| | lying | over 20 cm up | highest | wholly under the terrain |
| --- | --- | --- | --- | --- |
| ER PPC, before | 13,334 | 774 | 60 m | 1,501 |
| ER PPC, after | 13,784 | 0 | 14 cm | 46 |
| five weapons, before | 83,492 | 7,070 | 229 m | 13,552 |
| five weapons, after | 85,326 | 53 | 122 m | 212 |

The 53: 45 pieces of one blown-up building's rubble on the box of the tower
beside it (its collision box stands past what is drawn), and eight brands'
embers stopped against a cliff or a wall, gone in seconds. Not mended: a
piece on a roof stays where it lay if the building is destroyed under it.

**Cost**, 960 heavy rounds, the median of three runs each way: settling
what they threw 86 ms in all before and 123 ms after on `rec1scn1`, 126 ms
and 140 ms on `gra4scn1` (at most 0.04 ms a round more); the worst single
step 1 to 2 ms either way.
