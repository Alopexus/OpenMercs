# ADR 0087: The flying craft climb at their rate, circle while they wait, and fly their course

- Status: **Built**, 2026-10-22, wave 5's R13; unflown. The number is a
  placeholder until integration (G13's 0084, D9's 0085 and R12's 0086 are
  on this lane's base since its rebase onto `b459521a`), as is **`RULE`
  version 63**: rebased after D9's 59, R12's 60, G13's 61 and R12's 62
  (61 is G13's, `Rules::unbound_targets`); R13 wrote it at 61 at launch.
  From the owner's Q4 and Q5 of stage 10 (design review notes, "2026-10-22"): "the aerotech fighters
  sometimes zip up or down vertically 50+ meters in a single frame, which
  is a bug from the original game that we should look to resolve for
  enhanced and classic modes"; "the pirate aerotech fighters are floating
  motionless in space until they move to engage the player presently, we
  might want to put them on a circular patrol"; "The pirate dropship also
  flies towards nav alpha weaving back and forth like it's drunk"; of sig4,
  "it's pirate dropship has the same problems as sig3"; asked "Classic
  too?" of the patrol and the weave, "Yes, classic too."
- Amends [ADR 0019](0019-the-ruleset-switch.md) (version 63),
  [non-Mech movement classes](../behavior/non-mech-movement-classes.md)
  (*Class 8 vertical controller*, *Where this project stands*) and
  [AI targeting and navigation](../behavior/ai-targeting-and-navigation.md)
  (*Cadence*). Three rules, each the same in both presets.
- **Amended by [ADR 0098](0098-the-fighters-smoke-from-their-engines-and-their-ring-clear-of-the-ground.md)**
  (R18, `RULE` version 70, placeholders): the patrol's byte takes a fourth
  value, 3, both columns', under which a waiting fighter circles only where
  its ring clears the ground and scenery in its band by its own size,
  climbing straight up to it first (section 2's fighters circled from the
  ground, dow2's through its crashed DropShip); `2`, this ADR's aerodynes, stays for
  every recording made at 63 to 69. Then by its section 3 (R18b, `RULE`
  version 73, placeholders): a fifth value, 4, both columns', under which
  the fighter climbs out along its ring to that floor, straight up first
  only as far as that climb needs, and over a craft held over its ring;
  `3` stays for every recording made at 70 to 72.

## 1. The jumps: a class 8 craft climbs at its rate (a correction)

### Measured

- **The owner's big1 flight** (`wave5-stage10-e-big1scn1-20261022-165548`,
  73 s, replayed with no window and `MERCS_ACTOR_TRACE=1`, every one of its
  73 checkpoints matching). Its three pirate fighters are actors 3 to 5,
  `AIRCRFTC`, **raw class 8** (field 0 10,000, root 268). No tick moves one
  more than **300 units (3 m)**; but each time its throttle drops from 1.0 to
  0.467 (the pursuit's turn reduction past a 45 unit yaw) it **climbs 26.7 m
  in 9 ticks (50 ms)**, nine times in the flight, and each rose **54 m in 19
  ticks** at its spawn. Its range of heights is 47 to 74 m: no simulated
  move is 50 m, but 27 m in a twentieth of a second, three frames, reads as a
  jump. The same flight's descents take 68 to 109 ticks (the throttle comes
  back slowly). None of his stage 10 flights other than big1 has a class 2 or
  8 fighter; sig3's and sig4's pirate DropShip (`DROPZ`, class 8, field 0
  7,500) bobs 20 m in 8 ticks on the same throttle steps.
- **The census** (`mercs-app` `flying_craft`, ignored; every mission scene
  200 s with the player standing at his spawn, both presets' steering, the
  archive's flat floor): **43 placed flying craft** in 21 scenes, raw class 2
  (18: `AIRCRFTQ`, `DROPA`, `STUKA`, `SHILONEA`, `CHIPPEWB`, `STINGRAB`),
  class 5 (11 `AIRCRFTA`) and class 8 (14: `AIRCRFTC`, `DROPZ`). **Class 2
  and class 5 never change height** (class 2's absolute field 0; class 5's
  frame on its support), and **no path task moves 20 m in a frame**. Every
  class 8 craft does: one tick at most 300 units, one frame (three ticks) at
  most 900, a tenth of a second (18 ticks) up to 5,400; **95 changes of 20 m
  or more inside a tenth** under Classic's steering and 57 under Enhanced's,
  every one the controller's, and 2 by a collision (below).

### Read in both builds

- **The controller** runs once a physical update for raw class 8 (16-bit
  call `0x1003983A`, gated by `[0x100A6C3C] == 0` and `cmp [eax], 8`; 8-bit
  call `0x10029D3B`). It aims at the candidate less `throttle × candidate / 2`
  over full throttle, the throttle the input object's raw axis (`+8`, 16-bit
  `0x100090C7`, 8-bit `0x10005C9E`), and clamps the step at **300 units an
  update** (16-bit `[0x100870B4]` = 300.0; 8-bit `cmp eax, 0x12C` at
  `0x10005CB9`, integer world units); the pitch slews one degree an update to
  ±10 (16-bit `[0x100870A0]`, 8-bit `10 << 16`). **No delta enters it**: 300
  an update in both builds, about 3 m a frame at the original's measured 2.3
  to 2.7 ticks a frame, nine frames for 26.7 m. So the original zips too, as
  the owner says, at 2.5 times this project's duration.
- **This project** steps one tick an update, so the same clamp is 300 a
  tick (the memory note *a threshold is per update*).

### Decided

**Under `CraftClimb::AtItsRate` (both columns), a class 8 craft's height
moves toward what the controller aims at no faster than its climb rate**:
its full-throttle speed on the map (its authored movement through the map's
gravity) times the sine of the controller's own ten degrees. `AIRCRFTC` at
big1's 0.8 g: 3.6 units a tick, 6.5 m a second; `DROPZ`: about 7.1. The
controller's aim, its pitch and its arithmetic are untouched
(`movement::classic_class8_vertical_step`); `mercs_sim::craft_climb::limit`
holds the step it hands back, in `MechState::apply_vertical_rule`. So the
craft noses up ten degrees and climbs at the rate that pitch carries it at
full speed; 26.7 m takes 7.4 s, and a fighter lifting from its spawn rises
its 54 m over 15 s.

**And a collision's vertical push on a living class 8 craft is held to the
controller's own 300 units a tick** (`craft_climb::hold_pushes`, round the
runtime's collision pass), its push across left as the pass makes it. The
collision solver can move a craft far in one tick: under Classic's steering
out2's two class 8 wingmen met twice in 200 s and the push threw one 21.4
and 26.2 m; in the owner's big1 flight replayed under the rate alone (R10's
instrument, `MERCS_R10_CRAFT=after`), a fighter that now flew a different
course pressed on his Mech standing on a hill for 40 ticks and was thrown
50.3 m up in one; and under the runtime's default steering (both builds'
turn toward an obstacle's centre, no preset's) an out2 fighter that sank into
a terrain sheet's mesa (scenery 382, 80 m tall, whose top the support band,
±1,000 of the origin, did not answer) was moved 77 m up and 56 m across.
Held, the craft rises out of what it met at 3 m a tick (in the big1 replay it
touches the Mech on 74 ticks and moves at most 3 m in a tick, 5 m in a tenth).
Whether either build's solver throws a craft so far is not read; the hold
applies under the same rule and lever.

**After** (the census, both presets' steering): no change of 20 m inside a
tenth of a second; one tick at most 296 units (out2's wingmen, under
Classic's steering), one frame at most 288, a tenth at most 226; under
Enhanced's steering one frame at most 21 units (sig3's DropShip), a tenth at
most 129. `MERCS_CRAFT_CLIMB=update` is the control.

## 2. The wait: a fighter circles until it is sent (a departure)

### Measured

The census's wait, per craft, from its spawn to the first tick it moves a
metre: big1's three `AIRCRFTC` 30 to 53 s in shutdown (state 10), then
started up and sent; buz1's four `AIRCRFTQ` (class 2) 7 to 69 s; spa1's six
fighters 7 to 187 s and spa2's two 127 s (shutdown, then sent by their
groups' records); out2's two `AIRCRFTC` all 200 s (shutdown); dow2's one in
state 7 with no throttle for all 200 s; mcc5's `STUKA` and the rest only
their six-second start-up. Five `DROPA` (iva3, iva5, rev1, sig1) and four
`DROPZ` wait as DropShips; `HELD`'s DropShips (`mercs_app::held_craft`) are
path tasks, not actors.

### Decided

**Under `CraftPatrol::Circle` (the columns' value until the DropShips'
answer below, which keeps it for fighters), a fighter (raw class 2 or 8,
smaller than a DropShip: collision radius under 2,000; `DROPA` 4,000, `DROPZ`
3,200, the fighters 750 to 1,550) that stands in a waiting state (idle,
rest, shutdown, or the spawn's) flies a circle of 200 m about the point it
stood at**: a half turn of 100 m out onto it, turning right, at its
full-throttle speed, at the height its class's vertical rule holds it at.
Nothing of its AI is touched (`mercs_sim::craft_patrol::fly`, after every
actor has integrated and before the collision pass): its state, its records,
its power and its orders run as before, and it keeps the circle's velocity
when it is sent. The circle ends for good once its state is no longer a
waiting one, it runs and its orders give it a throttle (so it keeps circling
while it starts up), it dies or it stops flying.

**After** (the census): 23 fighters circle, for 6 s (start-up) to all 200 s;
none meets anything while circling. **The trigger**: every craft is sent on
the same tick as before but big1's three, whose trigger is a sensor's reach
of the player: the circle carries each up to 200 m nearer or farther, so they
were sent at 5,259, 5,280 and 5,471 against 4,098, 5,270 and 7,510.
`MERCS_CRAFT_PATROL=held` is the control.

### The DropShips (the owner's answer, 2026-10-23; to be confirmed on the sheet)

Asked whether a DropShip waiting in the air should circle too: "Depends on
the dropship type. The large ovaloid type dropships typically land
vertically and should not circle. However the dropships that are capable of
atmospheric flight (these look more like very large aerotech craft) can run
a patrol circle when idle also, yes."

**Which is which**, read from the models' shapes on a contact sheet of every
DropShip model the archive places, each at one scale, side-on and from
above (`tools/world-review/dropship_views.py`, headless Blender, over
`mercs-remake turnaround`'s and `world-export`'s geometry; the sheet is on
the share, `imports/remake/world/r13/dropships-1/dropships-sheet.png`, and
the owner confirms it before this is flown): **aerodynes** `DROPA` and
`DROPZ`, the only DropShip actors (the archive's `MGEO` holds no other),
which share one mesh (parts `PA1*`): a flat lifting body 87 m long, 79 m
across and 23 m tall, swept wings, twin fins, engines aft and a wedge nose;
and two structures of the same hull that never fly, `V_BDROPA` (rog1, landed)
and `V_1DROPX` (dow2, crashed nose-down). **Ovaloids**: `V_BDROPB` (a 35 m
sphere on legs), `V_BDROPC` (83 m, the same), `V_BDROPD` (94 m) and
`V_BDROPE` (a 139 m tall egg with a spire), every one a structure, flown if
at all by path tasks (buz1's, big1's and mcc4/mcc7's held DropShips among
them), which no patrol touches. `mercs_assets::dropships` names the two
actors; the assembly hands their indices to the runtime
(`MissionRuntime::craft_aerodynes`).

**Decided** (`RULE` 63's patrol byte takes a third value, `2`,
`CraftPatrol::Aerodynes`, in both columns; `1`, `Circle`, is the fighters
alone): a waiting aerodyne DropShip flies a circle about where it stands,
as a fighter does, but **sized for its speed**: the radius that holds the
pirate fighters' own turn on their 200 m circle (`AIRCRFTC` at 37.5 m/s,
10.7 degrees a second, a lap in 34 s), never less than 200 m
(`craft_patrol::radius_for`): `DROPA` and `DROPZ` at 74 m/s about 395 m
(290 m on wol1, whose gravity slows it), `rev1scn1`'s slow `DROPA`
(movement 4) 200 m. Both builds' yaw envelope for raw class 2 and 8 (180
degrees a second) would allow a 24 m circle, a quarter of the ship's own
length; the fighters' turn keeps its heading swinging no faster than
theirs. **Only where the circle is clear**: at each of 64 points round the
circle and 33 along the half turn out to it the craft must stand its
collision radius (32 or 40 m) above the highest scenery top
(`craft_patrol::circle_clear`), looked at when it first waits and again
every 181 ticks while it hovers; otherwise it hovers as both builds leave
it. A first build without this check flew sig3's and sig4's `DROPZ` (60 m
up in the valley) into the ridges beside it on a 398 m circle: it met
the hill on 190 ticks, was thrown up 29 m in a tenth and was destroyed at 51 s,
never sent; and wol1's circled on its pad. **Its circle ends the tick its
state leaves the waiting ones** (a fighter's runs on through its start-up),
so gra2's `DROPZ`, sent on its first tick, never circles.

**After** (the census `flying_craft`, both presets' steering, 21 scenes with
flying craft, 200 s each, `MERCS_R13_PATROL=fighters` against `circle`):
four DropShips circle, **meeting nothing**: sig1's two `DROPA` (398 m, all
200 s, 339 m over the ground), rev1's `DROPA` (200 m, 77 s until it is sent)
and wol1's `DROPZ` (290 m, 117 s once it has lifted clear, never lower than
38 m over the scenery). Five hover: iva3's and iva5's `DROPA` (a mountain
under the ring), sig3's and sig4's `DROPZ` (the valley's ridges) and gra2's
(sent at once). **Every one of the 41 flying craft is sent, and destroyed,
on the same tick as under the fighters' rule**, in both presets; every
fighter's circle is unchanged. `MERCS_CRAFT_PATROL=fighters` keeps the
fighters' rule alone, `held` both builds'.

## 3. The weave: a flying craft re-probes at the player's cadence (a correction)

### Measured

- **The owner's flights** (`r10_steering_tests` on
  `wave5-stage10-e-sig3scn1-20261022-164214`): the pirate DropShip (actor 1,
  `DROPZ`, 74 m/s) leaves at 141 s on go-direct for Nav Alpha; from 145 s
  its avoidance caches **terrain sheet 1** (a surface up to 188 m) and holds
  for 22 s. Its yaw command stands for whole 90-tick blocks: four blocked
  probes' full yaw (-0.797), the held course (0), then the pursuit's full
  turn back (+0.800) and the turn-reduced throttle (0.467, which also lifts
  it 20 m), so its heading swings between 195 and 256 degrees every two
  seconds and its track strays 89 m off the line.
- **The archive's world** (the census, sig3scn1 and sig4scn1, the same
  table): the straight line to Nav Alpha crosses a ridge 140 m high, with
  ridges of 180 m beside it, and the DropShip flies at 26 to 46 m: the pass
  is right to see them. Its heading swings **1,720 degrees a minute** under
  Classic's steering and 2,707 under Enhanced's.
- **Read in both builds** (R10's read, `ai-targeting-and-navigation.md`,
  *Cadence*): an AI actor re-probes 90 ticks after a refresh that met
  something and 181 after one that met nothing; the player's object every
  10; on every cached tick the commands stand. A Mech turns a few degrees in
  those 90 ticks; a craft at 74 m/s on the wide yaw envelope turns 40 and
  covers 37 m, so it swings past the clear heading each time. The probe runs
  level at the actor's origin (16-bit `0x10064985`/`0x10064993`, `+0x54`),
  11 m above this project's (its position), which changes which ridge it
  meets, not the swing. So both builds weave the same way.

### Decided

**Under `CraftCourse::Prompt` (both columns), a flying craft
(`MechState::flies`) re-probes no later than 10 ticks after any refresh**,
the player's own cadence: it turns until its way is clear and no further.
The pass (the recovered one, or Enhanced's round), its fan, side, yaw,
crawl and held course are unchanged; `craft_course::prompt` brings the next
refresh forward in `steer_round::{pursuit_update, avoidance_pass}`.

**After** (the census, sig3 and sig4): the heading swings **297 degrees a
minute** under Classic's steering (from 1,720) and **258** under Enhanced's
(from 2,707), the course runs 223, 206, 221, 231 degrees down the valley
with no swing, and the DropShip reaches Nav Alpha 5.5 and 6.3 s sooner.
Other craft on pursuit: big1's, out2's and wol2's fighters and gra2's DropShip
change as the census lists. `MERCS_CRAFT_COURSE=cached` is the control.

## Consequences

- **`RULE` version 63** (a placeholder), three bytes after R12's 62: `0`/`1` for
  each rule. A career saved before takes the column (the same in both) and
  keeps its preset; a recording made before replays with the three rules
  before (`decode_ruleset`), so every committed replay and every flight of
  the owner's matches.
- The runtime's defaults are the rules before (`PerUpdate`, `Held`,
  `Cached`), so every harness (the soak, `mission_fight`) flies as before;
  the client hands the flight's rules to the runtime (`main.rs`).
- Levers: `MERCS_CRAFT_CLIMB=update|rate`,
  `MERCS_CRAFT_PATROL=held|fighters|circle` (`circle` the fighters and the
  aerodyne DropShips, the columns' value),
  `MERCS_CRAFT_COURSE=cached|prompt`; a flight under any against its column
  reads Custom.
- Tests: `craft_climb`, `craft_patrol`, `craft_course` unit tests in
  `mercs-sim`; `both_presets_fly_the_craft_at_their_rate_round_and_on_course`
  and `the_flying_craft_load_from_their_own_version` in `mercs-campaign`;
  `the_flying_craft_follow_the_preset_unless_the_lever_or_the_recording_says`
  in `mercs-client` (since 2026-12-08 the first two are rows of `every_rule_has_its_column_values_and_moving_one_makes_custom`
  and `every_rule_loads_from_its_own_version`, the third of `every_rule_by_preset_and_lever_words` and `every_rule_by_recording_version`); the census `flying_craft::the_flying_craft_census`
  (`MERCS_R13_SCENES`, `_TICKS`, `_STEERING`, `_CLIMB`, `_PATROL`, `_COURSE`,
  `_WATCH`, `_ROUTE`) in `mercs-app`; `MERCS_R10_CRAFT=after` in R10's
  replay instrument.
