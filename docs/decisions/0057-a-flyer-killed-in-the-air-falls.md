# ADR 0057: A flyer killed in the air falls and comes apart where it lands; a Mech off a cliff's top falls by gravity

- Status: **Built**, 2026-10-18, wave 5's V10; unflown. The number is a
  placeholder until integration, as is `RULE` version 32. Both decisions are
  the owner's (stage 5's Q14 and Q3, and his answer in the session), both
  apply in **both presets**, and neither has a row in ADR 0019's table.
- Amended by [ADR 0058](0058-splash-from-the-origin-a-wreck-s-fire-and-the-rotor.md)
  (V11, a placeholder): every wreck's fire now follows it, and a falling
  flyer's burns until it lands, then its own ten seconds (`RULE` version 36);
  the figures below for the burn are V10's.

## 1. A flyer killed in the air falls whole and comes apart where it lands

### Context

The owner's flight note of 2026-10-18: "a helicopter can die in the sky (to a
headshot presumably) and never fall out of the sky, it explodes up there, but
the body of the helicopter never comes apart during the explosion and so it
just stays there, we should fix that." The stage 5 research
(`<lane-scratch>/scratch-coordinator-5/research/stage5-helicopters-reactors.md`,
section 1) and V9 read it from both builds, and V10 read the burn:

- **A flyer rests on its support.** The physical update forms `feet =
  candidate_y - field 0 - support`, marks the object supported (`+0x78 = 1`)
  for `feet <= 0` and snaps it for `feet < 0` (16-bit
  `0x10039594`-`0x10039645`, the snap `0x1003971B`-`0x10039745`; 8-bit
  `0x10029B62`-`0x10029BD9`, the snap `0x10029C6E`-`0x10029C86`). A class 5
  helicopter hovers `MGEO` field 0 up and is supported on every tick. Class 2
  replaces its height with field 0 (16-bit `0x1003980F`, 8-bit `0x10029D21`)
  and class 8 runs its throttle controller (16-bit `0x10039828` into
  `0x100090A7`, 8-bit `0x10029D31` into `0x10005C80`); neither tests the
  lifecycle.
- **A supported wreck runs no physical update** (16-bit
  `0x1003884D`-`0x10038877`, 8-bit `0x1002908F`-`0x1002909D`), and nothing in
  the death lowers it (full-unit destruction `0x10035EF6`, read to its `ret`).
- **What breaks a body up** is the centre torso's throw (its whole subtree)
  or the scatter `0x1003551A` (8-bit `0x10026F60`), which a wreck still in
  the air takes on whatever it meets (`0x10039161`-`0x10039171`) or on a
  landing harder than `-5.385` a tick (16-bit `0x10039673`-`0x10039683`, 8-bit
  `0x10029BE6`-`0x10029BFA`).
- **The burn follows the object.** The destroyed lifecycle arm calls the
  burn every update until its deadline (16-bit `0x1003B6D3`, 8-bit
  `0x1002AFBE`), and the burn spawns effect 13 at the object's position as it
  is then (16-bit `0x1003292E` reads `+0x50..+0x58`; 8-bit `0x100247B0` the
  same).

So in both builds a flyer killed by anything but its centre torso (a head
draw, a critical) dies supported and hangs where it died, burning, for good.
This project reproduced it.

### Decision

**The correction, in both presets** (Q14: "Enhanced and classic. A dead
helicopter should not be left hanging in the air, this was almost certainly
an oversight on the part of the game's original developers, so we'll treat it
as a bug fix across the board"; of the two forms, "We'll go with option
(a)"): `Rules::flyer_wrecks`, `FlyerWrecks::Fall` in both columns
(`mercs_sim::flyer_wrecks`).

- **Let go once.** A destroyed flyer (`MechState::flies`, the drawn class of
  V9) that is still whole, not scattered and its centre torso not destroyed
  (whose arm already threw the body; left as it is), is released on its first
  destroyed tick: `MechState::wreck_falls` is set and its supported flag
  cleared, so the airborne-wreck path the project already had runs it.
- **It rests by its wreck model's lowest vertex.** `ChassisSpec::wreck_floor`
  is the lowest vertex of the chassis's second detail level (the level the
  death rebuilds it from and the client draws a wreck at; the first where the
  chassis has no second), measured by `measure_actors` beside `model_floor`.
  The falling wreck asks the support under that point and comes to rest when
  the drawn wreck meets the ground (`AIRCRFTA`'s frame, whose root is
  authored 10,000 up, ends 10,031 units below the ground, its model on it).
  `rest_height` itself is unchanged: the origin, the target box, the
  contact trace and the pair frame read it.
- **The class rules let it go.** Class 2's absolute height and class 8's
  controller are skipped for a falling wreck.
- **It falls by the map's gravity from rest**, its horizontal velocity kept,
  and comes apart through the scatter (the whole model thrown, `KICKCHNK`) on
  its landing (a fall of more than about 5 m at a gravity of one lands harder
  than the threshold) or on anything it meets on the way. **Its swept query runs along
  its drawn wreck's lowest point, lengthened by its radius alone**: the
  original's frame for a vehicle is its origin with `MGEO` field 0 below it,
  which for `AIRCRFTA` reaches the ground under the craft, so a fall swept in
  that frame would meet the relief a hundred metres up and come apart there.
- **Its burn comes down with it**: the runtime moves the wreck's burn
  (`EffectPool::burn_at`) to its origin each tick it falls, as both builds'
  burn reads the object's position each update. Every other wreck's burn stays
  where it died, as before.

`FlyerWrecks::Hover` is both builds' rule. A recording made before `RULE`
version 32 replays under it, and `MERCS_FLYER_WRECKS=hover` (or `classic`,
`off`) is the control; the flight reads Custom.

## 2. A Mech that walks off a cliff's top falls by the map's gravity

### Context

Q3 of stage 5, walking off a cliff's top: "Mostly fine, however the speed with
which the mech falls over the side should stem from standard gravity for the
map (matching falling speed as if the mech had used jumpjets and then fell)."

**Measured** (`relief_cliffs::a_walk_off_falls_as_a_jump_s_descent`,
`bet1scn1`'s recipe 6 at 20, the player's Catapult at full throttle off the
riser nearest its spawn, a 12.4 m drop, square on): under this project's rule
the Mech was **supported on every one of the 186 ticks** from 10 m short of
the riser's line to the low ground, its vertical velocity zero throughout,
dropping 5.1 to 12.6 units a tick from the first tick of the face (its
walking speed of 8 units a tick times the face's slope); it covered the drop
in 125 ticks. A jump's descent from the same height on the same map (fuel
spent, thrust off, from rest) gains 0.0296 units a tick each tick and took
277 ticks. **The cause** is the ground-follow band
(`movement::GROUND_FOLLOW_BAND`, a metre a tick): a labelled divergence that
keeps a supported actor on the ground while its feet are within a metre above
it, without which a Mech cannot walk down a hill; on a cliff's face it held
the Mech to the face. **The control**: the same walk with the band no longer
following a descent steeper than 45 degrees leaves the face on its first
steep tick and falls tick for tick as the jump's descent does.

**Both builds** have no band: `feet <= 0` marks the object supported and
`feet < 0` snaps it (the addresses above), so an actor whose ground drops
away under its step is unsupported at once, its vertical velocity zero, and
falls by the map's gravity with its horizontal velocity kept (the drive is
gated off while unsupported, `0x10038965`), as a Mech whose jump has spent
its fuel falls (`0x10038940` seeds the acceleration with gravity alone). So a
walk-off and a jump's descent fall the same in the original: the difference
is this project's, and its correction is a recovery in both presets.

### Decision

**The original's fall off an edge, in both presets**: `Rules::walk_off`,
`WalkOff::Fall` in both columns (`mercs_sim::walk_off`).

- The band follows the ground down only where that ground is ground by the
  swept query's own measure: **no steeper than its contact rule's 45
  degrees** (`collision::GROUND_CONTACT_NORMAL_Y`, the original's constant,
  past which this project already meets a face as a wall going up, R9's
  risers among them). A supported actor whose ground drops more than its
  step's horizontal travel in one update has walked off an edge: it is
  unsupported, as both builds have it.
- **Until it stands on something again the band catches nothing**
  (`MechState::off_edge`), so the face it left cannot catch it on the way down
  and it lands as the original lands everything, on reaching the ground. A
  jump's landing, and every other fall, still lands at the band's metre as
  before; the walk-off's last metre is its own (on `bet1scn1` it fell 250
  ticks, the jump's descent 277 to the band, with the same vertical velocity
  on every tick they share).
- Walking down any slope of up to 45 degrees is unchanged (the relief's
  steepest off the cliffs is 35.06 degrees). Flyers keep the band.

`WalkOff::Follow` is this project's rule before; a recording made before
`RULE` version 32 replays under it, and `MERCS_WALK_OFF=follow` (or `off`) is
the control; the flight reads Custom. The band itself remains a divergence
for walkable descents (`docs/behavior/mech-movement.md`).

## The census

**Who falls under the correction**: the placed flyers of V9's census (the
drawn class, `helicopters::the_flyers_are_the_craft_drawn_off_the_ground`):
`AIRCRFTA` (class 5, drawn 10,031 up, 11 placements on `bet1`, `bet2`,
`bet5`, `iva2`, `iva4`, `sur1`), the class 2 craft held at an absolute
195,000 to 213,000 (`AIRCRFTQ` on `buz1`, `CHIPPEWB`, `SHILONEA`,
`STINGRAB`), class 8 (`out2scn1`) and the rest of the nine placed flyers.

**Measured** (`flyer_wrecks::`, the archive suite, each craft killed by its
head where it flies, as the head arm's draw kills it; then stepped on):

| Craft | Its drawn wreck's lowest point over the ground at death | Landed | Its speed at landing | Came apart |
| --- | ---: | ---: | ---: | --- |
| `bet1scn1` `AIRCRFTA` (class 5), flat floor | 10,031 | tick 814 | 24.2 a tick | on landing |
| the same over 5.4 m of Enhanced's relief at 20 | 9,486 | tick 791 | 23.5 | on landing, on the relief |
| `buz1scn1` `AIRCRFTQ` (class 2) | 194,731 | tick 3,620 | 107.3 | on landing |
| `out2scn1` `AIRCRFTC` (class 8) | 300 | tick 113 | 3.4 | no: a soft landing, whole on the ground |

Every landing is within gravity's time from rest (`sqrt(2h/g)`, the band's
last metre less), the drawn wreck ends on the ground, and the burn follows
the wreck for as long as it burns (its ten seconds, `0x712` ticks: all of
`AIRCRFTA`'s fall, half of `AIRCRFTQ`'s 2 km). Under `Hover` every one
stays where it died, whole. **The control for the sweep's frame**: with the
falling wreck swept in the original's vehicle frame (its origin, `MGEO` field
0 below it), the `AIRCRFTA` over the relief came apart on the tick after its
death, a hundred metres up.

`out2scn1`'s class 8 craft flies 3 m up, so it lands softer than the
landing scatter's threshold (`-5.385` a tick) and stays whole, burning on
the ground: the original's own rule for a wreck's landing, which the
owner's option (a) names. Whether a flyer should always come apart on the
ground is put to him.

## Plumbing

`RULE` version 32 (placeholder) appends two bytes after version 31's
footing: the flyer wrecks (0 hover, 1 fall) and the walk-off (0 follow, 1
fall), both 1 in both columns. A career saved before it takes them and keeps
its preset; a recording that predates it replays hovering and following
(`save::decode_ruleset`). `mercs_shell::Overrides` carries both;
`mercs-client`'s `FlightRules` and `overrides_from` read
`MERCS_FLYER_WRECKS=hover|fall` and `MERCS_WALK_OFF=follow|fall`;
`build_mission` hands them to `MissionRuntime::flyer_wrecks` and
`MissionRuntime::walk_off`, and the flight log says which. No options row:
neither differs between presets.

## Consequences

- A helicopter killed by its head on `bet1scn1` falls a hundred metres, about
  4.5 seconds, burning, and comes apart where it lands; a class 2 craft falls
  about 2 km, about 20 seconds, its burn out after the first ten; class 8
  from wherever it flies (3 m on `out2scn1`, where it lands whole).
- A Mech that walks off a cliff's top now sails out from the face on its
  walking speed and falls by the map's gravity to the low ground, landing
  harder (on `bet1`'s 12.4 m riser at 7.25 units a tick, above the landing
  sound's threshold and below the damage's).
- A falling flyer's wreck is a solver mover while it falls: a Mech under it
  meets it as it arrives, and it comes apart on it.
- The soak holds its anchor (`0x34f2504efea29458`): nothing in its thirty
  minutes reaches either rule (no flyer dies in it, and no supported step
  drops off a descent steeper than 45 degrees). `mission_fight` passes, its
  fights over the relief included.
