# ADR 0098: The fighters' smoke from their engines, and their ring clear of the ground

- Status: **Built**, 2026-10-24, wave 5's R18; unflown. The number is a
  placeholder until integration, as is **`RULE` version 70** (its byte
  after R17's 69, over D10's 65, R15's 66, R16r's 67 and G15r's 68). From the owner's Q8 of stage 11
  (design review notes, "2026-10-23, night"): "I did notice that
  the smoke stream that is supposed to be coming from the back of the
  engines on the aerotech fighters on big1scn1 is currently coming from the
  nose of the fighters, so we'll want to fix that"; and of Q9, R13's
  question whether the DropShips' clearance check should keep the fighters
  off the ground and out of the scenery: "ensuring that they fly above the
  standing height of the dropshop on the map? if that's what you mean then
  yes." Decided: a waiting fighter circles only where it clears the ground
  and scenery under its whole ring by its own size, climbing clear first,
  both presets.
- Amends [ADR 0087](0087-the-flying-craft-climb-at-their-rate-circle-while-they-wait-and-fly-their-course.md)
  (the patrol), [ADR 0019](0019-the-ruleset-switch.md) (version 70) and
  [non-Mech movement classes](../behavior/non-mech-movement-classes.md)
  (*Class 8's trail*). Two rules, each the same in both presets.
- **Amended by R18b** (2026-10-24, unflown; **`RULE` version 73**, a
  placeholder, appending nothing): from the owner's Q15 of stage 12
  ("they should probably climb out as they're not VTOL designs"), a
  waiting fighter climbs out along its ring instead of straight up, and a
  fighter under a held DropShip climbs over it. Section 3.
- **Amended by R18d** (2026-10-25, unflown; **`RULE` version 76**, a
  placeholder, appending nothing: 60's spawn clear byte's value 2): from
  the owner's answer to R18c ("option B is fine as long as the craft has
  enough clearance between the buildings to take off cleanly without
  hitting anything. If furhter repositioning is required to achieve that
  outcome, do it."), a fighter that starts inside scenery (big1's fighter
  4, inside `S_BNUCBA` in both originals) starts on the nearest ground from
  which its whole take-off is clean. Section 4.

## 1. The smoke: from behind the engines, as both builds (a correction)

### Read in both builds

- **The trail** (16-bit `0x10009214`, run from the AI pre-update's tail
  `0x10009068` for an AI-controlled actor outside state 12; 8-bit
  `0x10005D40`) builds two points in the **model's own frame**: 16-bit
  locals `(0, 0, -1000.0)` and `(0, 0, -1300.0)` (`0xC47A0000` at
  `0x10009233`, `0xC4A28000` at `0x1000923A`); 8-bit integers `-1000` and
  `-1300` (`0xFFFFFC18` at `0x10005D5A`, `0xFFFFFAEC` at `0x10005D62`).
- **Both carry them into the world by the model node's world matrix**: the
  node is `[actor + 0x40]`, its world matrix `+0x3C` (16-bit `0x1005AFCD`,
  8-bit `0x10043C80`), and the transform is the full affine one, three rows
  and the translation at `+0x24..+0x2C` (16-bit `0x10031730`, floats; 8-bit
  `0x10023A20`, 16.16 with `shrd 0x1D`). The first point and the difference
  go to the missile trail's shed (16-bit `0x1004DCC4`, 8-bit `0x10038F50`).
  The matrix is the one the model's geometry is drawn by, so the points sit
  where the model's own `z = -1000` and `-1300` are drawn.
- **The model faces `+Z`.** `AIRCRFTC`, as the client draws it (world
  axes, the authored `X` negated, `chassis_model::to_world_axes`), runs
  from a pointed nose at `z = +1233` (a single spike from `+224`) back to
  its tail at `-1289`: its swept wings (half-span 771) at `-785` to
  `-1037`, its twin fins (up to `y = 744`) at `-1037` to `-1289`, its
  engine block from `-700` back (the integration test
  `flying_craft::the_fighters_smoke_leaves_from_behind_their_engines`,
  which prints the profile and asserts it; picture on the share,
  `r18/smoke-1/aircrftc-smoke.png`). Every projectile model is authored the
  same way (`weapons-and-projectiles.md`). So in both builds the smoke
  leaves 10 m behind the root along the tail, from the engines.

### This project's misread

`MissionRuntime::shed_class8_trail` (2026-09-17) read the model as facing
`-Z` and "half-turned" the two points to `+1000` and `+1300` along the
heading: the smoke left at the nose spike's tip (`+1000` to `+1300` against
the nose's `+1233`), which the owner saw. The authored frame maps to the
world's by negating `X` alone, so an authored `-Z` is behind the heading
here too.

### Decided

**Under `CraftTrail::Engines` (both columns) the two points are both
builds'**, `-1000` and `-1300` along the heading through the craft's pitch
about its root (`mercs_sim::craft_trail`). **Not presentation alone**: the
shed takes sixty draws from the simulation's random stream when its point
lies within the viewer's reach (`Effects::shed_missile_trail`), and the
reach is the camera's, an input of the simulation's a recording keeps, so
where the point lies decides, at the edge of that reach, whether the draws
are taken. Hence a `RULE` byte: a recording made before version 70 replays
with the smoke at the nose (`CraftTrail::Nose`), exact. The soak and every
harness that sets no viewer shed every cloud whichever way, so they are
unmoved. `MERCS_CRAFT_TRAIL=nose` is the control.

## 2. The ring: a waiting fighter clears the ground first (a departure, with R13's)

### Measured

R13's census found waiting fighters circling at ground level (out2's four,
wol2's two, big1's three: every `AIRCRFTC` waits on the ground where it is
placed and its class 8 controller lifts it at its climb rate while it
circles) and "under scenery" (big1's fighter 5 down to 600 m under a top,
dow2's 46 m, big1's fighter 4 8 m). Measured again here, with what tops each
ring (the census `flying_craft`, every scene 200 s, the column's climb and
course, both presets' steering, `MERCS_R13_PATROL=circle` against `clear`):

| scene, slot | waits on | its ring's floor (what tops it) | R13: circles between, lowest over what is under it | sent (R13) |
| --- | --- | --- | --- | --- |
| big1 3 | the ground | 0 m (the floor plane) | 0 to 74 m, 0 m | 5,280 |
| big1 4 | the ground | 7.6 m (box 31, a structure 7.6 m tall) | 0 to 74 m, -8 m | 5,259 |
| big1 5 | the ground | 600 m read; 11.3 m under the band (below) | 0 to 74 m, -1 m | 5,471 |
| dow2 4 | the ground | 54.8 m (box 2, dow2's crashed DropShip, `V_1DROPX`) | 0 to 25 m, -46 m | 1 (no throttle: it circles on) |
| out2 6, 7 | the ground | 0 m, 0.4 m (a terrain sheet) | 0 to 57 m, 0 m | never |
| out2 8, 9 | the ground | 0.7 m, 0 m | 0 to 47, 56 m, 0 m | 2, 1 |
| wol2 6, 7 | the ground | 0.3 m, 2.0 m (a terrain sheet) | 0 to 74 m, 0 m | 1,992, 1,991 |

The other 32 flying craft (the 13 other waiting fighters, buz1's four,
mcc5's `STUKA` and spa1's and spa2's eight, already clear of their rings;
the four circling DropShips and the rest) are the same under both rules,
every one sent and destroyed on the same tick.

- **big1's fighter 5 is not under scenery**: its spawn lies under big1's
  held DropShip (`V_BDROPE`, its box from 500 m to 639 m), which its path
  task holds over the fighters' field until it moves (not drawn till then,
  `MERCS_HELD_CRAFT`). R13's measure cast down from 600 m and met the
  DropShip's box from inside, so it read 600 m. Read with a cast from
  above every collider, the fighter circles 426 m or more beneath it. A
  first build of this rule that cleared it climbed the fighter straight up
  for 49 s, to 316 m of the 607 m it was given (it was sent 11 s later
  than under R13's rule, and climbed on with no throttle;
  `r18/measure-1/census-first`).
- **dow2's fighter circles through a crashed DropShip**: dow2's `V_1DROPX`,
  nose-down, 55 m tall (box 2), stands
  under its ring and it circles at 0 to 25 m.

### Decided

**Under `CraftPatrol::Clear`** (63's patrol byte's value 3, both columns
from version 70) a waiting fighter's circle is looked at once, when it first
waits, at the 97 points `circle_clear` reads (64 round the ring, 33 along the
half turn out, the first where it stands). **Its floor** is the highest
ground or scenery top there **in the band it flies in**, and its own
collision radius (7.5 m for `AIRCRFTC`): the band reaches where its class's
rule holds it while it waits (its height and its resting height over its
support, 97 m for `AIRCRFTC`) and up through every collider it then meets;
a collider whose foot lies above the band is over its ring, not under it
(`craft_patrol::band_floor`, `scenery_top_under`, cast from 10 km). A
fighter already that high circles at once; one lower climbs straight up over
where it stands at its climb rate (6.5 m a second for `AIRCRFTC` at 0.8 g),
level and at its heading, then circles, held no lower than the floor; above
it its class's rule moves it as before. Its AI is untouched: the same
triggers send it, from where its climb or circle has taken it. The
DropShips' rule is R13's (`Aerodynes`).

**After**, under both presets' steering alike (`r18/measure-1/census`,
`compare-*.txt`): ten craft change, and none meets anything while it climbs
or circles.

| scene, slot | its floor | climbs straight up | then circles between, lowest over what is under it | sent |
| --- | --- | --- | --- | --- |
| big1 3 | 7.5 m | 1.2 s (209 ticks) | 7.5 to 74 m, 8 m | 5,415 |
| big1 4 | 15.1 m | 2.3 s | 15.1 to 74 m, 8 m | 5,406 |
| big1 5 | 18.8 m | 2.9 s | 18.8 to 74 m, 18 m | 6,018 |
| dow2 4 | 62.3 m | 24.0 s (its movement 4, 1.4 units a tick) | 62.3 to 87.5 m, 16 m | 1 |
| out2 6, 7 | 7.5, 7.9 m | 1.0, 1.1 s | 7.5 to 57 m, 8 m | never |
| out2 8, 9 | 8.2, 7.5 m | 1.1, 1.0 s | 8.2 to 47, 7.5 to 56 m, 9, 8 m | 2, 1 |
| wol2 6, 7 | 7.8, 9.5 m | 1.7, 2.0 s | 7.8 to 74, 9.5 to 74 m, 8, 10 m | 1,992, 1,991 |

big1's three are sent later (0.7 to 3.0 s) because their trigger is their
sensors' reach of the player, which their circles now carry about later;
their fights in the census (the player idle at his spawn) run otherwise
from there. Every other craft is sent and destroyed on the same tick as
under R13's rule.

## Consequences

- **`RULE` version 70** (a placeholder): 63's patrol byte takes 3 (`2`
  stays R13's aerodynes, so a recording at 63 to 69 replays exact; a career
  saved before 70 that stored 2, both columns' then, takes 3,
  `take_corrections`), and one byte appended after R17's 69: `0` the nose,
  `1` the engines. A career saved before takes the column and keeps its
  preset; a recording made before replays with the smoke at the nose.
- The runtime's defaults are the rules before (`CraftTrail::Nose`,
  `CraftPatrol::Held`), so the soak and `mission_fight` fly as before; the
  client hands the flight's rules to the runtime (`main.rs`) and logs
  `flying craft: ... smoke Engines`.
- Levers: `MERCS_CRAFT_TRAIL=nose|engines`;
  `MERCS_CRAFT_PATROL=held|fighters|circle|clear` (`circle`, or
  `aerodynes`, R13's; `clear`, or `on`, the columns'). A flight under
  either against its column reads Custom.
- Tests: `craft_trail` and `craft_patrol` unit tests and
  `a_class_8_craft_sheds_its_smoke_behind_its_engines` in `mercs-sim`;
  `the_craft_trail_loads_from_its_own_version` and
  `the_clear_ring_takes_the_aerodynes_careers_and_keeps_their_recordings`
  in `mercs-campaign`;
  `the_craft_trail_follows_the_preset_unless_the_lever_or_the_recording_says`
  in `mercs-client` (since 2026-12-08 the two `the_craft_trail_` tests are rows of
  `every_rule_loads_from_its_own_version` and of `every_rule_by_preset_and_lever_words` and `every_rule_by_recording_version`, and the
  `the_clear_ring_takes_` test a row of `every_older_career_keeps_its_recordings`); the census and
  `the_fighters_smoke_leaves_from_behind_their_engines` in `mercs-app`
  (archive). `MERCS_REVIEW_FOLLOW` gives the shading review's clip a
  camera that follows an AI slot (the smoke clips).

## 3. The climb out along the ring, and over a held DropShip (R18b, an amendment)

From the owner's Q15 of stage 12 (design review notes,
"2026-10-24"), asked whether big1's fighter 5 should climb over the DropShip
held 500 m to 639 m above its field and whether a straight lift-off of 1 to
3 s reads right: "That sounds ok, they should probably climb out as they're
not VTOL designs, but aside from that, what you've outlined here sounds good
to me." **A departure, both presets**, as section 2: neither build moves a
waiting fighter, so there is nothing to recover; the rule is this project's.

### Decided

**Under `CraftPatrol::ClimbOut`** (63's patrol byte's value 4, both columns
from **`RULE` version 73**, a placeholder that appends nothing) a waiting
fighter's ring and floor are section 2's, but it reaches the floor by
**climbing out along its ring**: the circle as R13 flies it (the half turn
out, then round), its height held no lower than a climb at its climb rate
(`craft_climb::climb_rate`, 3.6 units a tick, 6.5 m/s, for `AIRCRFTC` at
0.8 g; `Circle::planned`, `Circle::rise`) until it reaches the floor, then
the floor, as before. Its class 8 controller climbs it at the same rate, so
the hold acts only where the controller would hold it lower.

- **The climb is looked at once, before it begins** (`craft_patrol::climb_meets`),
  tick by tick along the ring exactly as it will be flown: at each point
  nothing under it (the colliders whose foot lies no higher than it, cast
  from 10 km as `scenery_top_under`, and the floor plane) may stand higher
  than its own size (7.5 m) below it, nor, **until it has climbed its own
  size, higher than its field** (the height it lifts from). Once it reaches
  its floor the ring's floor holds it, as section 2. Only colliders whose box
  lies within the ring's reach and between its field and its floor are read
  (`climb_candidates`).
- **Where the climb from its field passes through something** it first
  climbs straight up, as section 2 has it, **only as far as the climbing
  ring from there passes clear**: the lowest height a whole tick's climb at
  a time above its field from which it does, found by halving
  (`climb_out_lift`; at worst its floor, where it circles at once, which is
  section 2's rule). This is the smallest rule found that gets a fighter out
  without passing through anything: no new shape, only where section 2's
  straight climb stops.
- **A craft held over its ring**: the highest top of any collider a path
  task carries over the points its ring is looked at by
  (`craft_patrol::held_top`) raises the band its floor is read in to that
  craft's top, so the fighter climbs on along its ring until it clears the
  craft by its own size. big1's DropShip (`V_BDROPE`, box 70, 500 m to
  639 m, held by its path task over fighter 5's field and its half turn
  out): fighter 5's floor becomes 646.4 m. **When the DropShip moves on**
  the fighter keeps its height while it waits: its floor is looked at once,
  which is the simpler rule (returning to its cruise would need the floor
  read again every tick or on the DropShip's move).

### Measured

The census (`flying_craft`, every scene 200 s, the column's climb and course,
`MERCS_R13_PATROL=clear` against `climb`, both presets' steering; share
`r18b/census-1`): **ten of 43 flying craft change, alike under both
steerings**; none is short of its own size over the scenery under it once
it has climbed that much, nor inside anything, while it climbs, but big1's
fighter 4, which starts inside a building.

| scene, slot | before (R18): straight up | after: straight up, then out along its ring | at its floor | sent (before, after) |
| --- | --- | --- | --- | --- |
| big1 3 | 1.2 s to 7.5 m | none; 1.2 s out to 7.5 m | tick 209 both | 5,415, 5,280 |
| big1 4 | 2.3 s to 15.1 m | 2.3 s to 15.1 m (it stands inside `S_BNUCBA`, `BIG1ARE1#35`, 7.6 m: the climb from inside meets the building at once) | tick 421 both | 5,406 both |
| big1 5 | 2.9 s to 18.8 m | 1.4 s to 9.0 m (a box 11.3 m tall beside its half turn out), then 37.5 s out toward 646.4 m, 251.7 m when sent | never (floor 646.4 m) | 6,018, 5,721 |
| dow2 4 | 24.0 s to 62.3 m | 20.8 s to 53.9 m (its crashed DropShip `V_1DROPX`, 55 m, beside it), then 3.2 s out | tick 4,350 both | 1 both |
| out2 6, 7, 8, 9 | 1.0 to 1.1 s to 7.5 to 8.2 m | none; 1.0 to 1.1 s out | the same ticks | never, never, 2, 1 both |
| wol2 6, 7 | 1.7, 2.0 s to 7.8, 9.4 m | none; 1.7, 2.0 s out | the same ticks | 1,992, 1,991 both |

Each reaches the height its controller cruises at on the same tick as before
or sooner: out2's four (6.2 to 7.6 s), wol2's fighter 6 (15.5 s) and big1's
fighter 4 on the same ticks; wol2's fighter 7 at 15.5 s against 16.5 s,
big1's fighter 3 at 33.9 s against 34.9 s, dow2's at 30.2 s against 33.4 s;
big1's fighter 5 is still climbing toward its floor when it is sent (its
trigger is its sensors' reach of the player, so a climbing ring carries it
there sooner or later, as section 2 found). With the player idle at his spawn, fighter 5 never
reaches 646 m before it is sent at 31.6 s; a pilot who keeps away from it
longer will see it climb on, about 100 s from its field to the DropShip's
top.

Clips (share `r18b/`, Enhanced before and after, Classic after, from the
mission's first tick): `clips-near-1`, a fixed camera 50 m beside each field
(before, out2's, wol2's and big1's fighter 3 rise in place for a second;
after, each leaves its field in a climbing turn at once), dow2's from 120 m
beside the crashed DropShip, big1's fighter 4 rising out of `S_BNUCBA`
either way, and a camera under big1's held DropShip looking up (after,
fighter 5 climbs into view toward it; before, it never does);
`clips-follow-1`, a camera following each fighter.

### Consequences

- **`RULE` version 73** (a placeholder): 63's patrol byte takes 4, both
  columns; 3 stays section 2's straight climb, so a recording at 70 to 72
  replays exact; a career saved before 73 that stored 3 takes 4
  (`take_corrections`; one saved before 70 on 2 takes 3, then 4). No byte is
  appended after R15t's 72 (`appended_since`'s 73 is 0).
- The runtime's default stays `CraftPatrol::Held`: the soak and
  `mission_fight` fly as before. The client's `flying craft:` line reads
  `waiting ClimbOut`.
- Lever: `MERCS_CRAFT_PATROL=climb` (or `climb-out`, `on`) the columns';
  `clear` section 2's straight climb, a flight Custom.
- Tests: `a_fighter_climbs_out_along_its_circle_and_straight_up_only_as_far_as_it_must`
  in `mercs-sim`; `the_climb_out_takes_the_clear_ring_careers_and_keeps_their_recordings`
  in `mercs-campaign` (since 2026-12-08 a row of `every_older_career_keeps_its_recordings`); the client's lever test; the census's climb lines in
  `mercs-app` (archive).

## 4. A fighter that starts inside scenery takes off from clear ground (R18d, an amendment)

From the owner's answer to R18c (design review notes,
"2026-10-24"), asked whether big1's fighter 4, which both originals start
inside the plant building `S_BNUCBA` (`BIG1ARE1#35`, 7.6 m) on Nav Beta's
point, should start on the roof (A), on the nearest clear ground 14 m
west-south-west between the two cooling towers (B), or keep its start and be
lifted out at the original's pace (C): "For R18c option B is fine as long as
the craft has enough clearance between the buildings to take off cleanly
without hitting anything. If furhter repositioning is required to achieve
that outcome, do it." **A departure, both presets**: both builds place it
inside (R18c, read in both, 16-bit `0x1002A44B`, 8-bit `0x1001DFE0`), so
there is nothing to recover.

### Measured: B does not take off cleanly

Its take-off from B, flown as `ClimbOut` flies it (`fighter_start::take_off`:
R18b's straight climb, then out along the half turn and once round the
ring, tick by tick), and measured exactly against every box and face of
the scenery above the ground it lifts from (`fighter_start::body_nearest`):

- B is (98.1, 0, -515.4) m, R18c's spot (the search below finds it first:
  14.0 m out at bearing 247.5 degrees), 10.8 m and 10.5 m from the two
  towers (`S_BNUCTR`, 36.8 m) and 8.6 m from the building.
- Its ring's floor is 44.3 m (the towers' tops and its size). **R18b's
  check sends it straight up 8.1 s (1,471 ticks) between the towers to
  42.1 m**, the lowest height from which its climbing turn passes over what
  is under it by its size; from there R18b's check reads clear.
- **That turn passes a top corner of the tower it heads for**
  (`BIG1ARE1#33`, its corner at (97.3, 36.8, -526.2) m) **7.1 m from its
  centre** at tick 1,530, (97.6, 43.8, -525.1) m: within its size (7.5 m)
  from tick 1,516. R18b's check casts straight down under the craft's
  centre, so a top 0.3 m beside its path is not read.

So B fails by 0.4 m, after a vertical lift-off of 8 s the owner's "not
VTOL designs" already turned down.

### Decided

**Under `SpawnClear::Fighters`** (60's spawn clear byte's value 2, both
columns from **`RULE` version 76**, a placeholder that appends nothing) the
first step, after R12's moves, puts **a fighter** (raw class 2 or 8,
smaller than a DropShip) **whose root lies inside a box or behind a
polygon surface over it** on the nearest ground from which its whole
take-off is clean (`fighter_start::search`):

- **R18c's search for clear ground**: rings round its start a metre apart
  out to 300 m, 64 bearings each (+z first, turning toward +x); a spot
  stands clear when no box standing over its ground lies within its size
  and a metre in plan, no surface over it faces up, and its ground lies
  within 3 m of its start's height.
- **And the take-off from there is clean**: flown as `ClimbOut` flies it
  (its ring, its floor, R18b's straight climb, the climb out along the
  ring and once round it), R18b's check meets nothing from where the
  straight climb stops, and **no tick's root comes within its own size of
  anything above the ground it lifts from** (half a metre over its field),
  every box and every face measured exactly.
- **The relief ground** (Enhanced's ground detail) is read for where it
  stands, a spot's ground being the relief's surface where that is higher,
  and not for the take-off: R18's floor and R18b's check do not read it
  either (its tiles stand only where actors have been), the path flown is
  the lowest the climb holds it at, and its class 8 controller holds it
  over its support, the relief included. The flown take-off is measured
  against it (below).
- It stands on its ground there, at its authored heading. Nothing else is
  moved: DropShips never (iva3's and iva5's `DROPA` are lifted clear by
  class 2's rule on their first update in both builds), and R18c's census
  finds no other flier inside scenery.

**big1's fighter 4**: 177 spots standing clear fail before the one chosen,
**55.0 m from its start at bearing 101.2 degrees, (164.9, 0, -520.7) m**,
east of the building beyond the row of small plant buildings (`S_BNUCBB`,
3.1 m). Its floor is 7.5 m, so it climbs out along its ring at once, with
no straight climb; its nearest approach to anything is 8.1 m (`S_BNUCBB`
`BIG1ARE1#45`, at tick 251, 7.2 m up).

### Measured: the runtime's take-off

`start_inside::every_fighter_inside_scenery_takes_off_clean` (archive),
the columns' patrol, climb and course, 9,000 ticks: under `Geometry` (the
authored start, the control) fighter 4 is within its size of something on
545 of 6,555 ticks climbing or circling, inside `S_BNUCBA` on 211, nearest
0.00 m; under `Fighters` it is moved to (164.9, 0, -520.7) m on the first
step, and is within its size of something on 0 of 6,628 ticks, inside a
box on 0, nearest 8.08 m. Over every scene the rule finds one of the 23
fighters inside scenery, this one. **Over the relief** (recipe 6 at
strength 20, as Enhanced flies; `MERCS_R18D_RELIEF=1`) the search chooses
the same spot, and the flown take-off, measured against the relief ground
too, is within its size of anything on 0 ticks, nearest 8.08 m (the same
small building); its ring's floor there reads the relief's tiles, 21.9 m,
and it climbs out along its ring to it in 3.4 s. (R13's census lever
`MERCS_R13_RELIEF=1` had never put the relief under its flights: its
stand-ins left the relief's rule off, so the install declined; it does now.)

The census (`flying_craft`, every scene 200 s, the columns' climb, course
and patrol, every start beside under `Geometry` against `Fighters`, both
presets' steering): **one of 43 flying craft changes**, big1's fighter 4.
Before, it climbs straight up 2.3 s to 15.1 m out of the building, short of
its size and inside something on 211 ticks; after, it climbs out along its
ring from its new field at once (1.2 s to its 7.5 m floor), short of its
size on 0 and inside on 0; at its cruise (74.0 m before, 70.6 m after) at
32.3 s and 32.2 s; sent at tick 5,406 before, 5,479 after (its trigger is
its sensors' reach of the player, from 55 m further east). Under
Enhanced's steering big1's fighter 3 also differs downstream: destroyed at
tick 10,960 before, not within the 200 s after (the same up to then).

### Consequences

- **`RULE` version 76** (a placeholder): 60's spawn clear byte takes 2,
  both columns; 1 stays R12's rule with the fighters as authored, so a
  recording at 60 to 75 replays exact; a career saved before 76 that stored
  1 takes 2 (`take_corrections`). No byte is appended after R17b's 74
  (`appended_since`'s 75 and 76 are 0).
- The runtime's default stays R11's `Buildings` under the authored
  placement: the soak and `mission_fight` fly as before.
- Lever: `MERCS_FIGHTER_START=authored` (or `original`, `inside`, `off`)
  R12's rule with the fighters as authored, a flight Custom; `clear` (or
  `on`, `moved`) the columns'. `MERCS_SPAWN_PLACEMENT=clear` is R12's rule
  as before, `on` now the columns'.
- The body measure found what R18's ring floor (97 sampled points) and
  R18b's check (a cast under the craft's centre) do not read: a top beside
  the path. It decides only this start here; the census
  (`flying_craft`'s body line) reports every waiting craft's nearest
  approach, and finds three of R18b's take-offs, unchanged here, coming
  within their size of scenery: big1's fighter 3 on 89 ticks (4.9 m from a
  52 m building, `box 68`, circling at tick 5,245), big1's fighter 5 on 17
  (7.3 m from the 11.3 m `box 47` in its straight climb) and dow2's on 457
  (5.3 m from its crashed DropShip's surface). A question for the owner.
- Tests: `a_fighter_inside_a_building_takes_off_from_ground_clear_all_the_way`
  in `mercs-sim`; `the_fighters_start_takes_the_geometry_careers_and_keeps_their_recordings`
  in `mercs-campaign` (since 2026-12-08 a row of `every_older_career_keeps_its_recordings`); the client's lever test; the archive census in
  `mercs-app`.
