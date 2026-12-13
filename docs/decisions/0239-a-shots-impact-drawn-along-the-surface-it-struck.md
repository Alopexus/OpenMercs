# ADR 0239: A shot's impact drawn along the surface it struck (Enhanced)

- Status: **Built**, 2026-12-06 (branch `fleet/wr4-impacts`). **Unflown.**
  Presentation only, Enhanced only; `MERCS_IMPACT_NORMAL=off` is the look as
  it was. No rule, no ruleset version, no change to the simulation's event.
- The owner's words. His flown checklist of the world uplift's second
  flight (2026-12-06): "Weapon impact sites should display their effects
  relative to the normal facing of the surface that they hit, rather than
  straight up. This should also carry for the small shockwave from the
  impact point as well."
- Related: [ADR 0104](0104-enhanced-debris-the-thing-broken.md) (item 13's
  debris, `crates/mercs-client/src/debris.rs`); [ADR 0106](0106-enhanced-projectiles.md)
  (the projectiles' hits); [ADR 0118](0118-a-wrecks-fire-goes-out.md)'s second
  part (the heavy hits' chunks, already thrown about the surface's normal);
  [ADR 0125](0125-heavy-hits-press-craters-into-the-drawn-ground.md) (a crater
  stays a vertical press of the ground; a hole already lies on its face);
  [ADR 0152](0152-smoke-rises-from-the-craters-and-the-holes.md) (the columns).

## Context

Every effect Enhanced draws where a shot lands was placed about the world's
up: the clods and chips thrown "up and out", the dust's column and skirt, the
explosion's fire jets, sparks and smoke, a laser's molten sparks and wisp, a
round's ticks of sparks and kick of dust, the burning brands, the shockwave's
ring (a ring in the world's horizontal plane), and a PPC's sear. On the remade
world's steep terrain (sig2scn1's canyon walls, lut3scn1's banks,
mou1scn1's hill) a shot into a slope or a wall drew its fan into the face and
its ring cut through it.

**The simulation's impact carries no normal** (`projectiles::Impact`: its
position, the shot's direction, what it struck), and the cards it spawns
carry only a place. The client can find one without touching the event:

- the ground (`GROUND_TARGET`): the support's own face under the point,
  `SupportSurface::normal_at` (the relief's triangle, or a support polygon's);
- a piece of scenery (a structure's box, a remade terrain sheet, an archive
  face set): the face the shot's line enters within a metre of the point, by
  the simulation's own segment test (`projectiles::segment_hit_indexed`, a
  pure query: a box's face, or a sheet's polygon);
- a Mech's hull: its target is a box and the client has no cast against the
  drawn Mech. **As before** (the shards already fly away from the body's
  middle).

## Decision

### What an impact draws, before and after

| weapon | struck | effect | before | after (on) |
|---|---|---|---|---|
| autocannon / machine-gun burst (card 11) | ground, relief | clods and stones (`Throw`) | up and out about the world's up | up and out about the support face's normal |
| | ground | dust (column, skirt) | straight up, skirt level | column thrown along the normal, bending up as it hangs; skirt along the surface |
| | ground | blast mark | on the slope (finite differences) | the same; on a face steeper than 60 degrees, on the face at the hit |
| | sheet, archive face, structure | chips, building's puff | up and out, puff straight up | about the face entered (segment test) |
| | Mech hull | shards, sparks, flash, grey puff | away from the body, up | **as before** (no hull normal on the client) |
| autocannon shell (`Blast.shell`) | any surface | fireball, jets, flash, smoke | about the world's up | jets, flash about the normal; smoke rising off it and bending up |
| | | shell sparks plume | never drawn (seed `tick ^ 0x5E11`) | carries the normal; still never drawn (a fault before this change, left) |
| AC/20 | | brands, ring, light | up and out; ring level; light over | thrown about the normal; ring in the surface's plane from the hit; light out along the normal |
| AC/10 and up, missiles, PPC, Gauss | ground, face | chunks | already about the normal (ADR 0118) | unchanged |
| | | chunks' dust | straight up | along the normal (the impact's own) |
| AC/10 and up, missiles | ground | crater | a vertical press | **unchanged** (the terrain shader's; not this lane) |
| | structure face | hole and its smoke | already on the face | unchanged |
| missile (card 3), SRM, LRM | any surface | fireball, smoke, brands, ring, light | about the world's up; ring level, on the ground under it | about the normal; ring in the surface's plane, a wall's included |
| laser (cards 0 to 2) | any surface | burn, molten sparks, wisp | sparks thrown up, wisp rising | sparks thrown off the face, wisp off it and bending up; the burn is a billboard (no up) |
| | ground, near a face | scorch | on the slope (garbage on a near-vertical face) | slope; steeper than 60 degrees, on the face |
| machine gun (card 5) | any surface | ticks of sparks, flash, kick of dust | up; kick level | thrown off the face; kick along it |
| PPC (card 6) | any surface | flash, sparks, blue glow | about the world's up | about the normal (its extra spark plumes never drawn, as before) |
| | ground | scorch, sear ring | scorch on the slope; **sear level** | scorch as above; sear in the face's plane |
| Gauss | any surface | spark cone | along the shot, its vertical turned up | along the shot across the surface, turned out of it |
| | ground | dust (seed `tick ^ 0x6A55`) | never drawn | still never drawn |
| deaths, wreck pops, ammunition, stomps, rubble, nuke | | | about the world's up | unchanged (no shot struck a surface) |

### The rule

- **Thrown** things (pieces, chips, brands, sparks, the fire's jets, the
  flash's puffs, the dust's skirt, a round's kick of dust, the ring) are
  thrown in the surface's frame: the shortest turn taking the world's up to
  the normal (`debris::turn_up`, `plumes.wgsl`'s `impact_turn`), so on level
  ground nothing changes, on a 40 degree slope the fan leaves the slope's
  face, on a wall it leaves the wall. Gravity stays the world's.
- **What rises** (an explosion's smoke, a laser's wisp, the dust's column)
  starts along the normal and bends to the world's up as it ages: its rise is
  `mix(turned, upright, k)`, `k` going 0 to 1 over the first half of the
  smoke's or the wisp's life, and over the dust column's hanging (a fifth to
  seven tenths of its life, after its throw).
- **The ring** lies in the surface's plane, lifted along the normal; a blast
  that struck a face rings from the hit itself (a wall's ring stands on the
  wall), else on the ground under it as before.
- **A scorch** keeps its slope where a slope can hold it (12 bits, up to 64
  degrees); on a face steeper than 60 degrees that a shot struck it lies on
  the face at the hit. A PPC's sear lies in the face's plane (it lay level
  before).
- **A Gauss slug's glance** goes on along its line across the surface and
  turns out of it (`glancing_off`; off level ground, `glancing` itself).
- A normal within about a degree of the world's up is the world's up, and
  one facing more than 30 degrees down (an overhang's underside) is not
  turned to.

### How the normal reaches the shader

No change of the plume's instance (28 bytes): the normal rides in bits unused
today. A ring's, a scorch's or a sear's `height` (always 0) holds two 11-bit
octahedral fields; a dust's, a hit's or an explosion's seed (a tick, under
2^24) holds two 4-bit fields in its top byte, which the shader masks off.
`plumes.wgsl` itself is unchanged: the "on" text is `hardware::plumes::tilted`,
seventeen named lines turned and the helpers set before `vs_main` (a test
holds that every line stands once in the shader, and that the turned text
validates in the full, census, half, 16-bit, filtered, wrapped and layered
forms). With no normal every turned line computes the same numbers to the bit
(a turn by the identity; sums in their order), so level ground draws as it
did.

### The lever

`MERCS_IMPACT_NORMAL=off`: no normal is found, every throw is the world's up,
and the plumes' shader is `plumes.wgsl`'s text to the byte. Unset or anything
else: on, under Enhanced. **Classic**: unchanged. Its impacts are the
originals' cards, not this code (`debris::chosen` is false under Classic), so
nothing of it is turned; the shader's turned text is built under Classic too
(no Classic plume carries a normal, so it draws the same pixels).

## Evidence (unflown)

`--probe debris-review` with `MERCS_DEBRIS_REVIEW_WEAPON` (AC20, LLAS, SRM6), a
face found by `MERCS_DEBRIS_REVIEW_FIND` (lines cast as a shot meets the
scenery), frames from the seat, the chase view and the side
(`MERCS_DEBRIS_REVIEW_VIEWS`), in the launcher's dry-run environment of the
flight build `wr3-1-e3056296`, client `1e63322d`, off and on:

- **flat** (sig2scn1's start, the plane): no normal is found; every frame on
  and off the same, but one pixel by one level in one side frame of 27.
- **slope** (mou1scn1, a remade sheet at 33.9 degrees): the fireball sits
  off the slope, the brands and pieces leave its face, and the ring's dust
  lies along the slope where it rolled level out over the air downhill (and
  into the slope uphill) before.
- **wall** (sig2scn1's canyon sheet, 82 degrees): the brands and the fire leave the wall;
  before, a brand flew off along the face, toward the rock.
- **structure** (a sig2scn1 box, 90 degrees): the ring stands on the face;
  the AC/20 and the SRM break the box itself, so it goes mid-effect.
- Still faulted, on and off alike: an explosion's lowest puffs are cut by
  the surface they sit on (a puff's radius over its lift); a laser's burn,
  a billboard at the point, is half hidden on a slope. The chase view looks
  over the scene's own Pegasus or Timber Wolf at the hit and shows little of
  it: the sheets use the seat.

Sheets: `<imports-share>\remake\world\world-remake-4\impacts\`
(`impacts-AC20.jpg`, `impacts-LLAS.jpg`, `impacts-SRM6.jpg`, the slope's ring
1:1 in `ring-slope-crop.png` and `ring-slope-ac20-035-off-over-on.png`).

**Cost.** The staged heavy fight (the cost run, `MERCS_SELFTEST_PROFILE`,
the GPU's own rows), "world: plumes and trails": on this PC (3090,
mou1scn1) off 0.544 and 0.477 ms, on 0.485 and 0.470; on the GTX 960 (the
shader's shape changed; bet1scn1's fight, three passes alternating) off
14.188, 14.233, 14.239 ms, on 14.219, 14.234, 14.250: +0.014 ms, within the
runs' spread.

**Found on the way, not changed:** three plumes the debris emits are never
drawn, because their seeds are their tick xor a constant and the shader reads
the seed as their start: a shell's sparks (`tick ^ 0x5E11`, 48 s or more off),
a PPC's extra sparks and a Gauss slug's extra sparks (`tick ^ k * 0x9E3779B9`),
and a Gauss slug's dust (`tick ^ 0x6A55`, 30 s or more off).

## Second part: the four further plumes drawn (`MERCS_IMPACT_SPARKS`, 2026-12-07)

**His words** (told of the four above, asked whether he wanted them fixed):
"Also yes, I would like to fix those four weapon effects drawing issues too."

**The cause.** Each of the four is another plume from the same tick as its
blast's own: a shell's sparks (an explosion, bit 9), a PPC's second and third
sparks, a Gauss strike's five further spark plumes, a Gauss strike's dust off
the ground. Each needed puffs of its own, not its first plume's again, and was
given them by XORing its seed: `tick ^ 0x5E11`, `tick ^ k * 0x9E3779B9`,
`tick ^ 0x6A55`. `plumes.wgsl` reads the seed as the tick the plume starts at
(`clock - f32(seed) / TICKS_PER_SECOND`), so each started 30 s (the dust) to
hours (the `k * 0x9E3779B9` ones, whose low 24 bits move by 0x3779B9 or more)
from its tick, and no puff of theirs was ever alive while their blast was kept.
Under the first part the explosions' and the dust's seeds also carry the
normal in their top byte, which the shader masks off; that did not change
this.

**Confirmed in the code and the pass**: `MERCS_IMPACT_SPARKS_TRACE=1` counts,
each view, the four plumes handed to the pass and how many the shader draws by
its own reading of their seed (masked as the shader masks it, alive from 0 to
the longest life its constants give). Staged shots (`--probe debris-review`,
AC20, PPC, GAUSS; sig2scn1's start and mou1scn1's 33.9-degree sheet; stills at
0.15, 0.4, 0.8 and 2 s), `off`: shell sparks 0 of 1 drawn, the PPC's 0 of 2,
the Gauss's sparks 0 of 5, its dust 0 of 1, at every still. `on`: all of them
while within their life (1/1, 2/2, 5/5, 1/1 at 0.15 and 0.4 s; the dust to
2 s).

**Others of the kind.** Every emitter of a kind whose seed the shader reads as
its start (mark, sear, shock, hit, Gauss, nuke, explosion, dust, splash and a
plunge), in the debris, atmospherics, bolts and wading: all seed a plain tick
(or a tick with the normal in the top byte, masked) but these four. Seeds
XORed elsewhere (a fire's, a wreck fire's, a ground fire's, a brand's streak
and smoke, the puffs of trails, smoulders and columns, the beams, bolts, arcs,
globes and jets, the CPU throws' and scraps' own) belong to kinds that read
their seed as randomness or flicker only. One reader of a seed as a tick is on
the CPU: the bloom's `glowing_plumes` (`burning(p.seed, ..)`) takes an
explosion's seed unmasked, so under the first part an explosion whose shot
struck a surface with a normal (a slope, a sheet, a wall, a structure) is left
out of the glow: noted, not changed here.

**The fix.** Under `MERCS_IMPACT_SPARKS` (unset or anything but `off`, under
Enhanced) each of the four is seeded with its tick and numbered by `again`
(1 for a shell's sparks and the Gauss's dust, `k` for the PPC's and the
Gauss's further sparks), held in the kind byte's bits 5 to 7, which no kind's
number reaches (every kind is under 32; a test reads them from the shader).
`PlumeKind::Explosion` and `::Gauss` gain `again`, `::Dust` a second field;
every other emitter gives 0, so its bytes are as before. The 28-byte instance
is unchanged. The shader's text under the lever is `hardware::plumes::sparked`:
the kind read from bits 0 to 4, `again` from 5 to 7, and an explosion's, a
Gauss strike's and a dust's draws taken from `seed ^ again * 0x9E3779B9`
(the seed itself where `again` is 0, so every other plume draws the same
numbers), the census's kind byte narrowed alike; the time is the seed's, as
every plume's. It applies after the first part's `tilted` and the levers'
forms; a test holds that its lines stand once in every form, that undoing them
gives `plumes.wgsl`'s text to the byte, and that it validates in ten forms.

**The lever.** `MERCS_IMPACT_SPARKS=off`: the seeds as before, `again` 0, the
shader's text as it was to the byte: the picture of before (the four not
drawn). **Classic**: unchanged (its impacts are the original's cards; the
shader's sparked text is built under Classic too and, `again` being 0 there,
draws the same pixels).

**What each looks like now** (unjudged before: never drawn; nothing tuned):

- **A shell's sparks** (AC/20): a star of 48 thin hot-orange streaks
  out of the fireball (none before: the burst's own yellow streaks were all
  there was), gone by 0.75 s; on the slope thrown about its normal, off the
  face. No fault seen.
- **A PPC's second and third sparks**: 96 white sparks beside the first
  plume's 34, a denser white starburst; by 0.4 s single streaks cross the
  seat's view and the sky 20 m and more out, as the first plume's already did.
  No fault seen.
- **A Gauss strike's further sparks**: five plumes all round, about 225 more
  white-yellow streaks; a dense starburst that fills the side view's middle at
  14 m (the first plume's cone had 45). The Gauss kind takes no normal, so on the slope a share fly into the
  face (hidden by it). The owner's "a lot of sparks"; whether this is too many
  is his to say.
- **A Gauss strike's dust**: faults first. At 0.15 s its first puffs sit
  inside the white flash and darken its middle to a grey-brown smudge (flat
  and slope). By 0.4 to 0.8 s it is a column about 8 m high, narrow, its puffs
  rising as separate beads; it hides little of the scene. On the remade sheet
  it is the map's soil brown beside the sheet's grey (the chunks' own dust
  there is the sheet's colour), and it stands straight up from under the hit
  (it carries no normal). Each is the effect as it was written, shown, not
  changed.

Sheets (seat and side, off | on, flat and slope):
`<imports-share>\remake\world\world-remake-4\sparks\`
(`sparks-AC20.jpg`, `sparks-PPC.jpg`, `sparks-GAUSS.jpg`, 1:1 crops
`crop-<weapon>-<place>-<view>-<frame>.png`, whole frames at 0.4 s
`look-PPC-0400.png`, `look-GAUSS-0400.png`). Every still before the shot is
the same off and on.

**Cost.** The staged heavy fight, "world: plumes and trails": on this PC
(mou1scn1) off 0.518 and 0.467 ms, on 0.472 and 0.511; on the GTX 960
(bet1scn1's fight, three passes alternating, client `887e5224`) off 14.198,
14.237, 14.246 ms, on 14.238, 14.252, 14.261: +0.023 ms on the means, about
the off runs' own spread (0.048).

## Third part: the Gauss rifle's sparks reduced, its dust mended (`MERCS_GAUSS_SPARKS`, `MERCS_GAUSS_DUST`, 2026-12-07)

**His words** (checklist 3, build `wr4-1-4600bbff`, asked about "the Gauss
rifle's further sparks (about 225 more streaks: possibly too many); the Gauss
rifle's dust (it darkens the middle of the white flash, then stands as a
narrow column of beads 8 m high, soil-brown and upright even on a grey
sheet)"): "Sparks get a little reduction and we'll mend the dust." He
ordered it in words, so both are defaults; the picture he flew stays behind
the levers' `flown`.

**Each cause, in the code and in a frame** (staged shots, `--probe
debris-review` with `MERCS_DEBRIS_REVIEW_WEAPON=GAUSS`, in the launcher's
dry-run environment of `wr4-1-4600bbff`; flat: sig2scn1's start, soil; slope:
mou1scn1's 34 degree grey sheet; wall: sig2scn1's canyon sheet at 82
degrees; the strike lands about 0.02 s after the shot, the flash brightest in
the 0.04 s still):

- **The further streaks**: five further plumes (`GAUSS_SPARK_PLUMES`), each
  `plumes.wgsl`'s 48 puffs less its flash's three (a further plume's height
  1 draws no flash): 5 x 45 = 225, as lane sparks counted (the trace: 5/5
  drawn).
- **The dust darkened the flash's middle**: the plumes are drawn in one pass,
  premultiplied over, in the order they are handed, unsorted; the dust was
  handed after the strike's flash and sparks, so its cover (`DUST_COVER` 0.7,
  full by about 0.09 s) lay over the additive white. Seen: in the flash's
  middle 40 px, the flown build with the four further plumes off (no Gauss
  dust; sparks only add light) against on, at 0.08 s from the seat: flat
  907 against 54 pixels over 235, slope 1,299 against 1; at 0.15 s flat
  1,042 against 0.
- **Upright**: the dust's seed was its plain tick, with no normal in its top
  byte (`seed_with` was not called), and its base the ground under the hit;
  every other dust of the first part carries the normal. A face struck over
  1.5 m above the ground under it threw no dust at all.
- **Soil-brown on a grey sheet**: `PlumeKind::Dust(soil, ..)`, the map's one
  soil colour, whatever it struck. The building's puff and the chunks' dust
  take `Surface::Building`'s `colours[0]` (`main.rs`'s `scenery_colours`).
  **No sheet's own colour reaches a plume today**: a remade sheet's scenery
  target has no static behind it, so `scenery_colours` answers its fallback,
  `CONCRETE` (128, 124, 116), on mou1scn1's sheet and on sig2scn1's canyon
  alike (the strike's trace, `MERCS_IMPACT_SPARKS_TRACE=1`, prints what it
  struck). The sheet's drawn colour is its material on the GPU, which no CPU
  plume reads.
- **A column of beads 8 m high**: `GAUSS_DUST` = 450 cm across, 800 high,
  one plume: the column's 30 puffs rise to `h` (their heights biased high,
  `fill = q^0.7`) while their radii (about 0.3 to 0.9 m, 0.6 of that at the
  top) and their spread scale with `w`; at a height 1.8 times the width they
  stand apart up an 8 m line (the seat's 0.8 s still). The 8 m is the
  constant as written.

**The mend** (`crate::debris`, no shader change; Enhanced only):

- **Sparks**: `MERCS_GAUSS_SPARKS` names the further streaks: `flown` or
  `225` (five plumes), `180` (four), `135` (three, **the default**), `90`
  (two). Whole plumes, so the counts are 180, 135 and 90 rather than the
  brief's 170, 130 and 95. Reach, speed, colour and the first plume's cone
  are as they were. No count is plainly right on the sheets; 135 is the
  middle one.
- **Dust**: `MERCS_GAUSS_DUST` unset (or anything but `flown`), mended:
  handed **before** the strike's flash and sparks, which add their light over
  it; seeded with the strike's normal (`seed_with`), so the first part's
  turned dust carries it off the surface and bends it up as it hangs; from
  the hit itself where it struck a face or a sheet (and drawn there however
  high), from the ground under it otherwise, as before; in the colour of what
  it struck as the building's puff and the chunks' dust take it (`colours[0]`
  of a face, sheet or rubble; the soil's on the ground, which the grassland's
  ground layer still recolours, ADR 0209). It is **two plumes**, 400 by 350
  cm and 550 by 600 cm, each its own puffs (`again` 1 and 2), in place of one
  450 by 800 column: a dense low body and a wider, taller one over it, so it
  widens and thins as it rises, to about 6 m where the flown one stood 8 m.
  Pairs of numbers `width,height,...` (up to four plumes) set other bodies.
  `flown`: as `wr4-1-4600bbff` drew it.
- `MERCS_IMPACT_SPARKS=off` is as it was: the five further spark plumes and
  the one dust, seeded as before, not drawn. **Classic**: unchanged (its
  impacts are the original's cards).

**Evidence.** Client `3ca35225` (release `mercs-client-p3.exe`): every still
of the build with both levers `flown` equals the flown build's, 36 of 36
(flat, slope, client `p1`). The flash's middle (40 px at the no-dust
control's brightest pixels) now matches the no-dust control: at 0.08 s from
the seat flat 1,099 pixels over 235 (control 1,069, flown 91), slope 1,413
(1,413, 259); from the side flat 1,356 (1,348, 196), slope 1,524 (1,514,
719). On the slope the dust leaves the face and rises, grey; on the canyon
wall it leaves the wall level and rises, grey against the brown rock (the
fallback colour, above). Seen faults kept: the wall's grey; the chunks'
pieces stay dark inside the flash, on and off alike.

Sheets (row one or the left column the flown build):
`<imports-share>\remake\world\world-remake-5\gauss\`:
`gauss-flat.jpg`, `gauss-slope.jpg`, `gauss-wall.jpg` (seat and side, 0.04
s the brightest, 0.08 s two frames on, 0.8 s the dust tallest);
`flash-crops-40.png`, `-80.png`, `-150.png` (1:1, flown | new);
`sparks-counts.jpg` (225 | 180 | 135 | 90, seat then side); the dust's trials
`shapes2-flat-crop-0800.png`, `shapes2-seat-crop-0800.png`,
`shapes2-slope.jpg`.

**Cost.** The staged heavy fight (a Gauss slug among each quarter second's
volley), mou1scn1, "world: plumes and trails" on this PC: flown 0.478 and
0.470 ms, new 0.472 and 0.469 (a Gauss strike is now six plumes, was
seven). The shader's text is unchanged at every lever's value, so no GTX 960
batch was run.

## Fourth part: a hit on a Mech's hull drawn on the drawn hull (`MERCS_IMPACT_HULL`, 2026-12-07)

**His word** (checklist 3, asked whether a hit on a Mech should be drawn on
its hull, along the hull's own surface): "Yes". He flew the first three
parts: "Tested and working nicely now." Ordered in words, so a default;
the picture he flew stays behind `MERCS_IMPACT_HULL=off`.

**The cause** (lane d-hull's diagnosis, seen again here in the client). A
Mech's target in the simulation is one axis-aligned box round its whole
model, turned by its heading and boxed again (`ActorVolume::in_world`);
`Impact.position` is where the shot's step entered that box, and the
impact carries no normal. So every effect of the first three parts stood
in the air in front of the plate, and the hull kept the world's up (the
table above: "Mech hull ... as before"). Staged (`--probe debris-review`,
gra1scn1's AI Catapult, an AC/20 from the player's arm), the trace prints
the box's point `(-134, 709, 48562)` and the shot's line meeting the drawn
remade hull 1.33 m further on (the archive hull 1.09 m): d-hull's figures
to the centimetre. Found on the way: that burst was classed **Ground**
(`debris_surface` asks whether the point lies within three quarters of the
body's height of the feet across; the box's point lay 5.8 m out), so a hit
on the Catapult's nose threw clods of soil and a soil-brown dust.

### The rule

- **The hull's point and normal.** Each step, for each impact whose target
  is a drawn actor (a Mech, a vehicle, a turret, a wreck that stands), the
  shot's line is cast against the actor's **drawn, posed** triangles, as
  the frame poses them (`Client::hull_hits`): a remade Mech by its draw's
  part rows (`Mission::hull_parts`), an archive body by the faces
  `push_actor` places. The line runs through the parts' whole reach, from
  before it to past it, so a seeker's arrival reported inside the body is
  cast from outside. The first face met gives the effect its place and its
  normal (facing back along the shot).
- **A line that meets no drawn face** (a hit by the box only) is drawn
  where it first passes within a metre and a half of the hull, on the
  hull's nearest point there, facing back along the shot; farther than
  that, where the simulation put it, facing back along the shot. (The
  first graze, not the closest pass: the closest pass of a 3 m glance past
  the pod lay 6.5 m on, on the body's far side.)
- **Off the face.** The effect is drawn 30 cm off the plate along the
  normal (`MERCS_IMPACT_HULL_LIFT=<cm>`): a burn or a fireball is a
  billboard facing the eye, and centred on the plate the plate hid the half
  behind it (seen: a laser's burn on the Catapult's nose cut straight by the
  face).
- **What takes it**: the explosions (not a death's, a nuke's or a wreck's
  pop), an echo of a refused card, a burst's shards, sparks, flash and puff,
  a laser's and a machine gun's hit, a Gauss strike's spark cone. A burst on
  a hull throws the **struck actor's armour** (its paint and trim) whatever
  its place says, and its shards and sparks leave the plate about its normal
  (up and out in a cone about it, from 5 cm off the face) where they flew
  away from the body's middle, level; the puff leaves the plate and bends up
  (its seed carries the normal, as a building's does). A shot an
  anti-missile system brought down takes none of it. A thrown part (a
  sphere) takes the normal out of its middle through the point.
- **Cost bounded.** Each remade part's triangles are held in a
  bounding-volume tree in the part's own frame (`debris::hull::Tree`, built
  once a chassis at load, the cockpit variants left out); the line is taken
  into each part's frame by the inverse of its rows; a box test before any
  triangle. An archive body (355 to 478 triangles) is placed and treed when
  struck, once a step. At most 32 casts a step, and a graze tries at most
  256 triangles; past either, where the simulation put it, facing back
  along the shot. `MERCS_IMPACT_HULL_TRACE=1` prints each step's answers
  and their time.
- **The simulation is untouched**: the hull is the client's drawing; the
  struck actor is found by its handle (`runtime.actor_handles`), the thrown
  part by its index; no rule, no state. The fleet's replays and soak prove
  it (below).
- `MERCS_IMPACT_NORMAL=off` still turns every normal off (the place still
  moves onto the hull). **Classic**: unchanged (its impacts are the
  original's cards; `Debris` is off).

### A sheet's dust in the sheet's colour (`MERCS_SHEET_DUST`)

The third part's mended Gauss dust, and every building puff and chip off a
remade terrain sheet, took `scenery_colours`' fallback grey (`CONCRETE`,
128, 124, 116): a sheet has no static behind it. Two causes, both seen by
`MERCS_SHEET_DUST_TRACE=1`: no static, and the struck target is not the
sheet's own piece but one of its **further chunks** (`sheet_collision::install`
appends them after every piece the world keys: sig2scn1's canyon wall is
scenery 161 of 377, the world keying 75). Now a piece with no static takes
the colours of the faces its placement draws in the archive (their images'
means, as a static's are), a chunk its sheet's (`debris::sheet_owner`: the
keyed piece whose polygons start last at or before its own). sig2scn1's
wall: (149, 89, 37), brown. `MERCS_SHEET_DUST=off`: the grey, as before.

### Evidence (unflown)

Staged by `--probe debris-review` on gra1scn1's AI Catapult, remade and its
archive hull (`MERCS_REMAKE` at an empty folder), in the launcher's dry-run
environment of the flown build `wr4-1-4600bbff`; the review gained
`MERCS_DEBRIS_REVIEW_BEARING` (the Mech turned from facing the player),
`_AIM` (an aim height over its feet), `_HIGH` (a shot from higher), `_TWIST`
(its torso held turned), `_WALK` (its throttle held, its legs walking where
it stands) and `_ROUNDS` (rounds at once), and prints the hull's answer for
each impact; `MERCS_IMPACT_HULL_TRACE=1` prints each step's answers and
their time.

- **The lever off is the flown picture**: client with
  `MERCS_IMPACT_HULL=off` against the flown build's own stills (lane d-hull's
  runs), ten cases of four frames: 37 of 40 the same to the byte; the other
  three differ only in the cockpit's dash rows (y 539 to 719), which differ
  run to run; the control (off against on) differs by 640,000 pixels.
- **Where the hull's answer puts the hit** (from the impact's place):
  front, remade 1.33 m on, archive 1.09 m; a leg from the side (aim 3 m)
  3.24 m; the back 1.00 m; from 25 m up 2.04 m (the normal 13 degrees off
  up, on the head's top); the torso turned 30 degrees and walking 5.20 m
  (the box does not turn with the torso); every one a drawn face met
  (`Ray`). The 3 m PPC glance past the pod meets no face: a graze on the
  archive hull 3.89 m on; on the remade hull its graze lies past the walk's
  budget, so it stays where it was (`Far`; the sheets' row of it was drawn
  before the budget, at a graze 5.06 m on).
- **In a staged fight** (the debris review's cost run with its volleys, three
  Mechs killed half a second apart, every quarter second rounds at points
  among them): of 21 hits on actors, 2 met a drawn face, 14 grazed within
  1.5 m, 5 passed farther; 83 hits on thrown parts took their sphere's
  normal. (The volleys aim at points up to 18 m from the Mechs, so most are
  by the box alone.) In the staged shots at the Mech, every aimed hit met a
  face; of twenty LRMs at once on its front, 16 met a face and 4 passed by
  (their grazes on the remade hull past the walk's budget: drawn where they
  were). **On a remade hull a graze is rarely found within the budget**:
  the Near rule works on the archive hull, and on the remade one mostly
  falls back to the place as before.

Seen in the sheets, faults first: from the side camera (square to the shot,
on the Mech's right) a hit on the nose's left face is hidden by the nose,
as it is drawn; an explosion's lowest puffs and a laser's burn are still
cut by the plate where they face the eye at a slant (lifted 30 cm, less
than before); the PPC's and the AC/20's smoke now leaves the plate sideways
and bends up, a dark puff over the Mech's head at 0.3 s that the flown
build hid inside the flash. With the hull on, the AC/20 burst on the nose
throws the Catapult's paint and steel, where it threw soil before.

Sheets (`<imports-share>\remake\world\world-remake-5\hullhit\`):
`hull-front-remade.jpg`, `hull-front-archive.jpg` (the flown build, then
on), `hull-leg.jpg`, `hull-back.jpg`, `hull-glance-above-twist.jpg` (off,
then on; seat and side at 0.12 and 0.3 s), 1:1 crops off | on
`crops-debris-00120.png`, `crops-side-debris-00120.png`,
`crops-debris-00300.png`, `crop-LLAS-seat-0120.png` (the burn before and after
the lift); the sheet's dust `sheet-dust.jpg`, `crop-sheet-dust-wall-0800.png`.

**Cost** (this PC, release, `MERCS_IMPACT_HULL_TRACE=1`'s step times, the
machine shared with other lanes' builds, so a run's figures move by up to
two times). The first cut was far over: twenty LRMs at once on the remade
Catapult's front cost 12.9 ms in one step, four grazes walking most of the
body. Walking each tree nearest node first, bounding a part's stretch by
its largest scale, trying each triangle's own box, making each struck body
once a step (`hull::Body`), trying the parts nearest first and holding a
graze to 256 triangles brought it to **0.08 + 0.33 ms** over the two steps
the volley lands in (client `916bdf2c`: 12 faces and 4 grazes given up in
the second; 0.03 to 0.04 ms of each step posing the Mech; the four grazes
cost most of the rest), 0.06 + 0.25 ms on an earlier, quieter run that kept
the best graze found; forty at once (32 cast, 1 past the cap) 0.11 + 0.32
ms; twenty on the archive hull 0.20 + 0.20 ms, nearly all of it placing and
treeing the archive body (`push_actor`'s faces) each step. **The brief's budget, under 0.2 ms in the
frame, is not met** for a volley: a frame (three steps) that holds both
steps pays 0.3 to 0.5 ms. In the staged heavy fight: 2.25 ms over 69
steps, the most in a step 0.31 ms; "world: plumes and trails" off 0.539,
on 0.539 ms; the frame's compose mean 9.47 and 9.47 ms. The shader's text
is unchanged at every lever's value (the normal rides in the seeds and
heights as the first part's does), so no GTX 960 batch was run.

## Fifth part: a Gauss round's strike drawn from its impact when no card answered it (`MERCS_GAUSS_ECHO`, 2026-12-07)

**His words** (checklist 4, block 3, `sig2scn1` in an Atlas AS7-K): "Gauss
shots are looking great now, however when fired into a destructable
structure, the sparks effect does not appear. it does when firing at a mech
or terrain. Also, the gauss shot seems to sometime go straight through a
mech, this may need checking." The second sentence is a rule of the
simulation (the Kit Fox's shot box is shorter than its drawn body) and
another lane's; this part is the first.

**The cause** (lane wr6 d-gauss, proven by turning it on and off on his two
recordings; its notes `notes/wr6-d-gauss.md`). The strike of the third part
is drawn from a fresh burst card of the round's own. The effect pool has 32
cards of the burst's index, each living 10 s, and `EffectPool::burst` fills
only dead ones: with all 32 live it places none and the hit is scored with
nothing drawn (his two structure hits came with the pool full of his own LRM
salvo, a wreck's pops and his earlier Gauss hits; so did some on the Kit
Fox). A killing round's card is placed and then dropped, its Mech being
burnt armour by then. A refused explosion was already drawn from its impact
(the owner's report of checklist 23, `Blast::echo`); the burst's index was
not among them, so the Gauss and the autocannon's shell had no echo. Older
than the session (the pool 2026-09-04, the strike keyed on its card
2026-10-26 and 2026-11-07).

**The change** (the picture only; no pool size, card or rule of the
simulation moves): each Gauss impact of a step that no strike answered (no
card of its own, or its card dropped) is drawn from the impact itself, at
the drawn hull where it struck one or the surface it struck, along that
surface's normal: the same flash, sparks and dust, and what a card's strike
throws besides (the heavier kick of pieces, the gouge on ground, and where
no card made one the ordinary throw with its dust and the shot's mark; none
off a Mech already destroyed). On by default, he having ordered the Gauss's
picture in words; `MERCS_GAUSS_ECHO=off` draws the strike from a card only,
as flown. `MERCS_IMPACT_CENSUS=1` prints a line a step impact (weapon,
effect, whether a card of its own was placed, whether its strike was drawn).

**Figures** (his two recordings replayed on the branch's build, every
checkpoint matched with the echo on and off: flight 1 133 of 133, flight 2
113 of 113). Flight 1: 16 Gauss impacts, 10 strikes drawn with the echo off,
16 on (6 echoes: 5 with no card, 1 killing round's); flight 2: 14 impacts, 10
off, 14 on (4 echoes: 3 no card, 1 killing round's): the ten unanswered in
all, each now drawn. The structure hit of flight 1 at tick 23934 (the round
destroys static 12 at (5765, 1467, 73259), a wall facing -x): with the echo
off a small yellow burst of the blowout and a few streaks; on, the white
flash and the fan of white-blue sparks on the face (`stills/{off,on}` under
the lane's scratch). Every other weapon's impact picture keyed on a card
(the lasers' hits, the autocannon's shell) also vanishes when the pool
refuses its card; the census of the three recordings is in `notes/wr6-gauss-strike.md`
and the owner decides whether they follow.

## Sixth part: a laser's, a machine gun's and an autocannon's impact drawn from its impact when no card answered it (`MERCS_IMPACT_ECHO`, 2026-12-08)

**His words**, told that the full effect pool swallowed other weapons'
impact pictures as it had the Gauss's (41 of 159 medium laser impacts and 5 of
14 autocannon shells drew nothing over three recordings) and asked whether
they should have the same mend: "Yes, same fix as the gauss." Of the Gauss's
mend, flown: "Perfect now."

**The census** (lane wr7 impact, twelve recordings: the three of the last
lane and nine of his flights of 2026-12-08, each replayed with the echo on
and off, every checkpoint matching in all 24 runs; `MERCS_IMPACT_CENSUS=1`
now also says, for each impact, whether a picture was drawn, whether the echo
drew it, and the cards of its index live, within the crowd radius and bound).

| family (weapon type, effect) | impacts | no card | drawn off | drawn on |
|---|---|---|---|---|
| large laser (0, 0) | 68 | 1 | 67 | 68 |
| medium laser (1, 1) | 710 | 118 | 592 | 710 |
| small laser (2, 2) | 27 | 0 | 27 | 27 |
| autocannon shell (5, 11) | 20 | 8 | 12 | 20 |
| Gauss (7, 11) | 40 | 12 (+4 dropped) | 24 | 40 |
| machine gun (5, 5) | none in the twelve | | | |
| PPC (6, 6), missiles | not this part's: an explosion's refused card is echoed by `REFUSED_LEVER` | | | |

**The causes.** The shell's and the Gauss's are the sixth part's: the burst's
index has no crowd test, and all 32 of its cards were live (8 of 8 shells,
12 of 12 Gauss impacts with no card, seen in the census's `live 32 slots 32`).
A laser's is not the pool's: the laser indices have their own 10 slots (the
medium's) and `EffectPool::spawn`'s crowd test refuses a fourth live card of
an index within 500 units. Of the 118 medium laser impacts with no card, 112
were refused by the crowd (three cards of the index already within the radius,
the index's slots not full: 3 to 9 live of 10), 5 by full slots and 1 by
neither seen; the large laser's one was the crowd. That is a pilot holding
his lasers on one Mech, the case where the hits should be most visible.

**The change** (the picture only; no pool size, card or rule moves). A hit
impact (indices 0, 1, 2 and the machine gun's 5) that no new card of its index
answered (cards matched to impacts one to one within a unit of their point)
draws the same hit as the card would, the plume, the scorch or pock and the
laser's light on the cover, on the drawn hull where it struck one or the
surface and its normal, at most six a step of one family
(`ECHO_HITS_A_STEP`, so a machine gun's stream cannot fill the held hits
in a moment; the cap was never reached in the twelve recordings). A
non-Gauss round of the burst's index (an autocannon shell) that no card
answered, or whose card's blast was not drawn, draws its burst as its card
does (the calibre's fireball and brands, the throw with its dust, the mark and
the small calibres' cleared cover), through the Gauss echo's own path.
Missiles and the PPC are explosions and were already echoed. On by default:
he ordered it. **`MERCS_IMPACT_ECHO=off`** puts today's behaviour back for these
families; `MERCS_GAUSS_ECHO` still means the Gauss's alone. The client's log
says which is on.

**Figures.** Every checkpoint of the twelve recordings matched with the echo
on and off (133, 113, 233, 113, 104, 87, 111, 208, 72, 49, 103 and 136); the
echoes drew 118 + 1 medium and large laser hits, 8 shells and 16 Gauss strikes.
One impact of each of a medium laser (flight 1 tick 4906, three cards within
5 m) and a shell (tick 12834, the burst's 32 cards live), framed with and
without (`probe::replay_still`, widened to any weapon by
`MERCS_STILL_WEAPON`): off, nothing at the impact; on, the laser's glow and
sparks and the shell's fireball and sparks on the Mech's leg (stills under
`imports/remake/world/world-remake-7/impact/`). The GPU's own timers
(`MERCS_GPU_TIMERS=parts`, the windowed replays of flights 4 and 1, 22 and 26
windows of five seconds, repeated in the reverse order): busy time on against
off +0.005 and -0.002 ms (flight 4, mean 1.46 ms) and +0.010 ms (flight 1);
the plume pass 0.14 against 0.14 and 0.058 against 0.057 ms.

**Not measured:** the machine gun's echo has no impact in any recording, so it
is tested in the unit test only (and AMS shots, which share its index, were
not flown either).
