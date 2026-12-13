# ADR 0060: spa2's cages drawn black and dropping their Mechs, its carrier flying its climb, its JumpShip held on its harpoons

- Status: **Built**, 2026-10-19, wave 5's G8; unflown. The number is a
  placeholder until integration, as is `RULE` version 38. Every decision
  applies in **both presets**, as the owner asked ("Some of these may be
  bugs in titanium itself, so if the recovery turns up that we aren't doing
  anything wrong, we will still need to fix these issues as they are bugs
  regardless"), so none has a row in ADR 0019's table.

## Context

The owner's aside under stage 6's Q11, after his spa2 flights on
`wave5-stage6.exe`: "The mercenary carrier moves to several visible large
cubes that float directly up when it reaches them, I believe they are
supposed to be invisible (recovery might be needed) and if memory serves the
carrier is supposed to drop off hostile mechs, however it never does so and
instead after it reaches it's final cube, it disappears and a minute or so
later we get "Enemy mech destroyed" which is almost certainly a bug. Also,
the jumpship that harpoons the side of the iceberg doesn't remain attached
to the harpoons (it keeps going) which I believe is also a bug."

The stage 7 research
(`<lane-scratch>/scratch-coordinator-6/research/stage7-spa2-rotor-lrm-space.md`,
section 1) read the mission from both archives (identical) and both builds.
G8 replayed the owner's flight 1792335497 with a per-actor height trace
(`MERCS_ACTOR_TRACE`, the run log) and settled what the research could not:

| Merc Mech | Rides its cage up to | Steps off (its hold over) | Falls for | Dies on landing at |
| --- | ---: | ---: | ---: | --- |
| 0, crab | 881,600 (6.8 km over the ice) | tick 4,344 | 7,718 ticks | tick 12,062, y 0: the floor plane past the iceberg's edge |
| 1, flashman | 937,600 (7.4 km) | tick 6,293 | 7,057 ticks | tick 13,350, the ice |
| 2, clint | 965,400 (7.7 km) | tick 8,541 | 7,192 ticks | tick 15,733, the ice |

Each Mech stood on its cage's plate, the plate held it up every tick as it
rose (and, past the cage's last point, as this project's fly-on carried the
cage on), the Mech stepped off when its hold expired, fell for about forty
seconds at spa2's gravity and was killed by the landing (73, 69 and 75
criticals in one step), out of sight, credited to the player. That is the
"Enemy mech destroyed" a minute after the carrier vanished.

## 1. The cages are drawn black: the face tasks (a recovery)

Both builds run `TSK\0` type 1, which rewrites a node's face surface words on
a period (16-bit `0x1000DF2A`, 8-bit `0x10009850`;
[the face tasks](../behavior/face-tasks.md)). spa2's six cage tasks write
word 0 on every face of both parts of each cage from the first tick: palette
entry 0, black, against spa2's black sky with its fog off, so the cages are
unseen in the original. This project read no type 1 task and drew them in
their class colour. **Decision: recover the type 1 task in both presets**,
drawing only (`mercs_formats::face_task`, `mercs_app::face_tasks`, the
client's `face_tasks`). The same recovery makes eleven blinkers on six maps
blink; the 324 star twinkles of six star clusters are read and reach
nothing, since each star is a one-corner face this client's world does not
draw (whether the original lights a pixel for one is unsettled).
`MERCS_FACE_TASKS=off` is the control.
No rule: nothing in the simulation reads a face's word.

## 2. The cages drop their Mechs as they rise (a correction)

Both builds carry a Mech on a rising plate only while the plate climbs less
than its support band in one physical update: the support query keeps
candidates within 1,000 of the query height (`0x100186B1`) and the snap
puts the origin at support plus field 0 (16-bit `0x10039594`-`0x10039745`,
8-bit `0x10029B62`-`0x10029C86`), about 1,500 to 1,580 units for these
three Mechs. The cage's ramp reaches about 434 units a tick, so a physical
update of four ticks or more drops the Mech within a frame or two of the
rise; the owner's captures average 2.3 to 2.7 ticks a frame (memory
*a-threshold-is-per-update*), so even the original's drop depends on the
machine. This project steps one tick and never drops it.

**Decision: each of spa2's three cages lets go of what stands on it from the
first tick it rises** (`mercs_app::spa2_cages::CAGES`, `SPA2ARE5` #3, #5,
#7; `MovingPlacement::releases_rising` and `holds_up`):
`MissionRuntime::carry_moving_support` withdraws its support, and its
colliders join `MissionRuntime::released_scenery`, which the swept world
query passes through. The second half is needed: the query runs from where
the Mech stood, inside the rising plate, and planted it on the plate's top
every tick (the first build of the rule left the Mech riding up unsupported;
`spa2_paths` caught it). The narrowest form: 23 scenes have moving
supports, and none of the others changes. Over the archive each Mech leaves
its plate as it rises (ticks 2,732, 4,552, 6,736), lands on the ice under the
carrier 591 ticks later, whole, and closes on the player once its hold
expires (to 190 to 280 m of him standing at his spawn), as the mission
means.

**The radar-hidden flag is kept.** The three spawns author contact flags
`0x0C00` (`GPS +0x22`), as do sixteen `DUMBFUCK` "Boom" emitters, and no
instruction of the 16-bit build clears bit `0x0800` of an actor's contact
word (the one `and ..., 0xF7FF` is the node flag at `0x1004918D`, 8-bit
`0x1003559E`). So in both builds the three are never on the radar nor on the
cycle keys; the reticle key takes them. The read does not show that the
authors meant them seen: the visible objective "Destroy all enemy boarders"
(group 0 record 3) depends on their deaths, which the player reaches by eye
and the reticle. Left as the original's, and put to the owner.
(**His answer**, stage 7's Q20: "Show them once they land", in both presets:
[ADR 0065](0065-spa2s-drop-finished-and-the-ai-on-its-map-s-gravity.md)
section 1, which also leaves the cages and the Mechs in them unseen, the
carrier leaving level at its cruise in place of this section 3's 80
degrees, and the dropped Mechs falling at spa2's own gravity, 1,080 ticks
rather than 591.)

## 3. The carrier flies its last climb (a correction of Titanium's data)

`droper`'s segment 6 is a `rotate` segment climbing 95,000 units, more than
the divisor 65,536, so `a0 -= asin(dy / 65536)` is not a number in both
builds and the carrier's matrix is garbage for ticks 7,826 to 9,646
([path tasks](../formats/bwd-path-tasks.md), *A climb steeper than the
divisor*). That is the owner's "after it reaches it's final cube, it
disappears". **Decision: a `rotate` segment whose climb is steeper than the
divisor is pitched by the segment's own angle, `atan2(dy, hypot(dx, dz))`**
(`aimed_angles_under`), 9.9 degrees for droper's; every other segment keeps
the original's `asin`. It reaches the simulation (the carrier's colliders
move with it), so it is a rule. Only spa2's carrier changes: twelve `PTBL`s
climb more than 65,536 in a segment and one of them is run by a `rotate`
task.

## 4. The JumpShip stays on its harpoons (a fix to this project's departure)

In both builds the JumpShip stops at authored (-7800, 215000, 150000) at
tick 3,640 and stays. This project's fly-on departure (ADR-less, the
divergences' *A one-shot that ends in flight flies on*) lets a one-shot that
stops beyond the `VIEW` far from the player carry on along its last segment.
`MovingPlacement::stopped_beyond` and `fly_on` measured the end as
`space.apply(pose.position)`, the authored point with z not negated, against
the runtime position: in flight 1792335497 at tick 10,860 they measured the
ship 202,200 from the player, over spa2's far of 200,000, where it stood
100,200 off. **Decision: measure in the runtime frame**
(`MovingPlacement::world_point`, the translation `Rigid::placement` builds).
The ground the end is tested over moves with it. Both presets.

## Plumbing

One `RULE` byte, version 38 (a placeholder), `Rules::path_repairs`
(`PathRepairs::{Before, Corrected}`), **Corrected in both columns** (so no
preset differs by it and a career saved before keeps its preset). A
recording made before version 38 decodes `Before` and replays as flown
(`decode_ruleset`): the steep climb not a number, the fly-on in the authored
frame, the cages carrying their Mechs. `MERCS_PATH_REPAIRS=before` is the
lever (the flight reads Custom). Sections 2 to 4 are under it; section 1 is
drawing only and under `MERCS_FACE_TASKS`. The places version 38 touches:
`mercs-campaign` `ruleset.rs` (the enum, the field, both columns, a test)
and `save.rs` (the constant, the writer, `decode_ruleset`,
`read_ruleset_as_stored`, `appended_since` with 35 to 37 as nothing, the
legacy pop, the rest-as-recorded restores, W11's footing offset,
`FIXTURE_FINGERPRINT` to `0x111f_4382_f3be_5973`, the version's own test);
`mercs-shell` `ruleset.rs` (`Overrides::path_repairs`); the client's
`campaign.rs` (`FlightRules::path_repairs`, the lever, the strip counts,
a test), `preset_restart.rs`, `standard_run.rs` and `main.rs` (the runtime's
`path_repairs`).

## Consequences

- spa2's cages are unseen, the three Merc Mechs land on the ice within a few
  hundred ticks of their cages rising and fight, the carrier flies its path
  out and the JumpShip holds on its harpoons, in both presets.
- The blinkers of `mcc1`, `mcc4`, `mcc7`, `sol1`, `sol4` and `wol1` blink,
  in both presets. The star twinkles wait for a point path.
- The fly-on's frame fix moves which one-shots fly on wherever the authored
  z and the runtime z differ in the test: over the archive's 76 one-shots
  (`fly_on_census`), 32 qualify either way, and from the player's spawn one
  decision moves, `bet4scn1`'s `BET4ARE2` #1, which now stays where it stops
  100 m up, 31,059 from the spawn, inside bet4's far of 50,000.
- The three Merc Mechs stay off the radar and the cycle keys, as in both
  builds (a question for the owner).

## Verification

`mercs_formats::face_task` and `mercs_app::face_tasks` unit tests (the
parse, the frame arithmetic, the palette entry); `mercs_sim::path_motion`
unit tests (the `atan2` pitch, the JumpShip's distance in both frames, a
releasing cage); the archive tests `face_task_census` (346 tasks, the six
black ones `SPA2ARE5`'s), `spa2_paths` (both rules: the drop, the climb, the
ship) and `fly_on_census`; the owner's flight 1792335497 replayed with the
height trace before and after; spa2 from fixed cameras on the base and the
head build.
