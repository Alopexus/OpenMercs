# ADR 0080: A start inside a building begins beside it; Classic's AI turns to an obstacle's clear side and holds its course while its goal is blocked

- Status: **Built**, 2026-10-22, wave 5's R11 and its follow-up (section
  4); unflown. The number is a placeholder until integration, as are `RULE`
  versions 54 (the first build's two bytes; 53 appends nothing) and 56 (the
  follow-up's held course, appended after W15's 55). **Amended by section 4
  the same day**: the
  start beside a building is now both presets' (sections 1 and 3 describe
  the first build, Enhanced's alone), and Classic also holds its course.
  **Extended by [ADR 0086](0086-a-start-inside-any-geometry-begins-clear-of-it-out-in-the-road.md)**
  (R12, `RULE` 60, placeholders): a start inside a building now stands out
  in the middle of the road in front of the face it leaves by (at most
  30 m), not a metre beside it, and a start inside a hill or a mountain
  is moved clear too; section 1's rule is `MERCS_SPAWN_PLACEMENT=beside`
  and every recording made before version 60.
- The owner's answers to stage 9 (earlier test records, recorded
  in design review notes, "2026-10-21, night"): Q10, on bet4's two
  vehicles that start inside two buildings, "Start beside them under
  enhanced."; Q11, on both originals turning an AI toward an obstacle's
  centre, "I think we should actually match it to our enhanced behaviour as
  this strikes me as a bug (if an AI hits an obstacle, it should attempt to
  go around it, not through it, obviously) so we'll treat this as a bug fix
  for Classic as well", and in the session on its scope, "clear-side turn
  only is acceptable".
- Builds on [ADR 0068](0068-the-ai-steers-round-an-obstacle-at-its-speed.md)
  (R10: Enhanced's steering round an obstacle, whose side choice Classic now
  takes alone) and [ADR 0067](0067-spawns-set-on-their-ground.md) (G10: the
  first step's settle, which sets a moved start on the ground).

## 1. A start inside a building begins beside it (Enhanced, a departure)

### What both builds do

The group placement writes the marker's position and asks nothing of the
world: the 16-bit placement `0x1002A44B` calls only `0x1002A57C` (the
slot), `0x1005A79B` (the position store), `0x1005AACC` and `0x1005AF3D`;
the 8-bit `0x1001DFE0` stores each member's position likewise (G10's read,
confirmed here with capstone). No collider is tested, so an actor authored
inside a building stands inside it. Its first step's swept world query
then begins inside the box, which reports no entry face; the response builds
the normal from the box's centre to the contact
(`collision::classic_contact_normal_from_centre`, the original's own test
of a zero normal) and takes the clipped length at face value, so the actor
leaves the box through whichever wall faces away from the centre.

### The census

`mercs-app`'s ignored `spawn_beside` test: every `STAR` scene assembled as
the client assembles it (the ground relief off), and the runtime's own test,
`spawn_beside::enclosures`: a ground actor (every raw class but 2, 3 and 8)
or the player whose swept query's start (its position lifted by its
clearance, as `MissionRuntime::sweep_world` lifts it) lies strictly inside
a box collider (`Target::polygons` `None`, the box is the volume) that no
path task moves. **Five actors in four scenes**, none of them a player:

| scene | actor | placement (box, x by z by y) | depth inside | the original's: leaves the box | beside: moved |
| --- | --- | --- | --- | --- | --- |
| bet2scn1 | 0 Rebel Jenner (class 1, radius 6.3 m) | BET2ARE4 #115, 60.7 by 60.7 by 72.0 m | 11.1 m | tick 1,305 (7.2 s) | 18.4 m |
| bet3scn1 | 0 Rebel Panther (class 1, 5.1 m) | BET2ARE4 #29, 60.8 by 60.8 by 30.0 m | 11.4 m | stays inside the 30 s watched | 17.5 m |
| bet4scn1 | 2 Armored Scout (class 4, 15.0 m) | BET1ARE2 #45, 60.8 by 60.8 by 30.0 m | 14.6 m | tick 1,158 (6.4 s) | 30.6 m, to (374.0, -156.6) m |
| bet4scn1 | 3 SRM Carrier (class 4, 5.0 m) | BET1ARE2 #46, 59.5 by 59.5 by 54.0 m | 6.6 m | tick 1,322 (7.3 s) | 12.6 m, to (459.0, -53.6) m |
| bet5scn1 | 0 Rebel Panther (class 1, 5.1 m) | BET2ARE4 #29, 60.8 by 60.8 by 30.0 m | 11.4 m | stays inside the 30 s watched | 17.5 m |

Every one lies more than 6 m inside, its query's start well within the box
(no marginal overlap of a wall). Under the rule none starts, or stands at any
tick of the 30 s watched, inside a box; nobody else moves. The 8-bit archive
was not censused.

### Decision

`mercs_sim::spawn_beside`, `Rules::spawn_placement`
(`SpawnPlacement::{Authored, Beside}`), **Beside in Enhanced's column,
Authored in Classic's** (a departure; the launcher's Classic block sets
`MERCS_SPAWN_PLACEMENT=classic`). On the mission's first step, in G10's
settle block just before the settle, every actor `enclosures` names is put
at the nearest clear spot beside its box: the box's four side faces pushed
out by the actor's collision radius and a metre, straight out from where it
stands, nearest first, clear when no box round its body (one wholly under
its feet is ground) comes within its radius and a metre and no other ground
actor's radius meets its own; where no face is clear, rings round its start
every metre out to 300 m, every five degrees. **Its heading is as
authored**; the settle then sets it on its ground there. bet4's Armored
Scout leaves by its building's south face, facing south as authored; the
SRM Carrier by its south face, facing the building (north) as authored, so
its first refresh turns it away along the wall.

### What it changes

His stage 8 bet4 flight (`wave5-stage8-e-bet4scn1-20261020-212801`)
replayed through R10's instrument under Enhanced's round steering, the
start authored and then beside (`MERCS_R10_PLACEMENT=beside`, a trial; the
checkpoints part on tick 181, as they must): the Armored Scout no longer
spends 0 to 24 s inside its spawn (30 contacts there) and stalls 0 of 78
commanded seconds (3 of 82); its 31 contacts now come later, at another
building's corner (32 to 72 s). The SRM Carrier's crawl in its spawn goes
from 8.0 s to 0.5 s and its stalls from 11 of 90 s to 0 of 83; both reach
the same part of the city by 101 s. Over the corpus (the side instrument
below, Enhanced's round steering on the flat floor, authored then beside)
only bet2 to bet5 move: box contacts 20 to 0 on bet2, 1,591 to 499 on bet5,
3 and 3 on bet3, 8 to 28 on bet4 (the carrier against its own building on
its first turn, and a corner later).

## 2. Classic's AI turns to an obstacle's clear side (a correction, both presets)

### What both builds do (R10's read, confirmed here)

The side helper takes the bearing of the blocking record's own position
relative to the heading and turns the actor toward it: 16-bit `0x10064A18`
subtracts the actor's position from the record's `+0x34`, `+0x38`, `+0x3C`,
calls the polar helper `0x10067CFF`, subtracts the heading `+0x60`, wraps
and returns the sign; 8-bit `0x1004A860` the same in 16.16 (`0x1004CCF0`,
`+0x60`, the wrap at `0xB40000`, `setge`). One record, one bearing: neither
build looks at either side before choosing.

### Decision

`mercs_sim::mission_runtime::steer_round::ObstacleSide::{Centre, Clear}`,
`Rules::obstacle_side`, **Clear in both columns**. Under the recovered pass
(`AiSteering::Recovered`, Classic's) with `Clear`, the recovered driver and
pass run unchanged over a world that reports a new obstacle's bearing on the
side to turn to, chosen exactly as R10's rule chooses it: the fan's own 45
degree diagonals are cast **at the recovered probe's length** (no reach
added), the turn goes to the one that is clear, and with both clear or both
blocked away from the obstacle's centre. **Nothing else of R10's**: the
probe length, the crawl, the cadence, the cached obstacle and the hand-back
are the recovered pass's (his "clear-side turn only"). Enhanced's round
steering already chooses its side so and does not read the setting. No
`classic_*` function is edited; `steer_round::{pursuit_update,
avoidance_pass}` wrap them.

### Measured per decision

**The corpus** (`mercs-app`'s ignored `obstacle_side` instrument): all 108
scenes flown idle for two minutes under Classic's stand-ins and floor, the
player powered and standing, the side the only thing moved; every AI ground
actor counted while it lives. A fight is one sample and parts at the first
changed decision.

| | decisions: box / other scenery / actor | box contacts | other world contacts | actor contacts | box contacts within 10 s of a box decision | stalled s of commanded |
| --- | --- | --- | --- | --- | --- | --- |
| the centre (both builds) | 22 / 30 / 19 | 6,402 | 5,360 | 1,226 | 155 (7.0 a decision) | 702 of 7,498 |
| the clear side | 24 / 36 / 17 | 4,901 | 3,982 | 1,124 | 124 (5.2 a decision) | 681 of 7,604 |

The rule decided 83 sides (23 by the one clear diagonal, 60 away from the
centre), 80 of them other than the centre's turn. Per scene (the instrument's
table, `side-table.md` on the share) it fell on bet5 (box contacts 1,399 to
63), sol3 (world 2,764 to 1,627), sol1 (752 to 226), dom1 (176 to 0), gra2
(181 to 0), mcc2 (95 to 16), rog1 (39 to 0), sig4 (51 to 2), lut1 (box 48
to 0), and rose on gra1 (world 287 to 798), mcc3 (538 to 702), gra3 (183 to
212), iva5 (80 to 101) and tra3 (0 to 43).

**His flights through R10's replay instrument** (the recovered pass, the
side set as a trial, `MERCS_R10_SIDE=clear`; the centre run is the control
and reproduces R10's numbers to the tenth):

- **tra3, Dead-Eye** (stage 8, `211643`, run on to 180 s): avoiding 43.3 s
  in 2 episodes at a mean 5.0 m/s, crawl 16.4 s, 21 contacts at the lip,
  Nav Alpha at 106.5 s; **with the clear side** 30.8 s at 5.9 m/s, crawl
  12.4 s, **no contact**, Nav Alpha at 95.4 s and the next at 161.0 s
  (172.4). At the lip the side is the other one (east, R10's clear way)
  and the episode takes 13.4 s at 6.2 m/s against 25.9 s at 4.5.
- **bet4, the SRM Carrier** (stage 8, `212801`): the centre's turn took it
  into the building's side at 47 s and 45 s along it (35 contacts). The
  clear side turns it away at 48.5 s, south into the next street, where the
  recovered crawl and hand-back carry it east along the next building's
  north face to its corner and press it there (194 contact ticks) until it
  rounds it at about 99 s, 184 m from its goal (168 m under the centre).
  **The Armored Scout is unchanged** (94 of 94 s stalled): its probe, from
  its centre and no longer than its own reach, never sees the wall it
  presses, and the probe length stays the original's.
- **mcc1** (his stage 9 flight, `211955`, the recovered pass as a trial):
  three sides changed, every one away from the centre; a DC Jenner then met
  the base's walls 34 ticks against 4. One sample.

So the side alone does what he asked of it, an AI meeting an obstacle turns
for the way round it, and over the corpus world contacts fall by about a
quarter; where the recovered crawl and hand-back then turn an actor back
into a face (bet4's carrier at a corner, mcc1's Jenner), the rest of R10's
steering, which he kept Enhanced's, is what would carry it round. A question
for him.

## 3. Plumbing (`RULE` version 54, a placeholder)

(As first built; section 4 makes the start the same in both columns, a
column change under 54, and adds `ai_hold` as version 56's one byte.)
Two bytes after version 52's (53 appends nothing here): `spawn_placement`
(0 authored, 1 beside), **by column**, and `obstacle_side` (0 centre, 1
clear), **the same in both columns**. A career saved before takes its
preset's column for both and keeps its preset; a recording made before
replays with the authored start and the centre's side (`decode_ruleset`),
since every actor that starts inside a building or meets an obstacle moves.
mercs-shell's `Overrides`; the client's `FlightRules::{spawn_placement,
obstacle_side}`, `MERCS_SPAWN_PLACEMENT=authored|beside` (`classic` reads
authored) and `MERCS_AI_SIDE=centre|clear`, each against the column a Custom
flight; `main.rs` hands them to `runtime.spawn_placement` and
`runtime.relief_ai.obstacle_side` with their load-log lines; the run log
names each start moved beside its building (or still inside under
Authored). **The runtime's defaults are the original's** (`Authored`,
`Centre`), so every harness (the soak, mission_fight, mission_collision)
runs as before; `MERCS_SOAK_AI_SIDE=clear` and
`MERCS_SOAK_SPAWN_PLACEMENT=beside` are the soak's diagnostics. The remade
sheets' flight (`sheet_collision`) pins the centre's side and the authored
start beside R10's pinned recovered pass.

## 4. The follow-up: every start beside its building in both presets; Classic holds its course (corrections)

The owner on the numbers above: "1. Lets see how classic goes with R10's
'hold the course while the goal is blocked' as well. ideally we want to
resolve most of the poor behaviour if we can. 2. That sounds unintentional
so I'll suggest that the panther should start beside the building
instead."; then "Right, lets fix up that panther then, and the jenner that
you mentioned also"; and of Classic, "lets fix it for classic too as it
does sound like a bug to me".

### The orders read first

`spawn_beside`'s ignored `the_orders_of_each_start_inside_a_building`: each
start's group table and every record naming its group, then three minutes
flown idle under the authored start. **None is authored to wait hidden.**
bet3's and bet5's Rebel Panther (group 1, an opposing group: allegiance
1, and the player's group 0's record 2, key `bet3ens1`/`bet5ens1`, binds
it as a target to destroy; corrected by R12's follow-up, this said "the
player's ally") carry a
bootstrap and one timed order of kind `0x200` with no deadline (`-1`), so
it never expires: a standing order, no route, no trigger but the bootstrap,
engage at will. It idles (state 0) and, on bet5, takes an enemy at 59 s and
leaves its building through a wall (tick 10,751); on bet3 nothing comes in
three minutes. bet2's Rebel Jenner (group 1) is given two kind `0x2` records
(`bet2are2`, `bet2are3`) from the bootstrap on and drives out through a wall
at 7.2 s. bet4's two (group 2, enemies) take their patrol (state 7) on tick
2 and leave at 6.4 and 7.3 s. No other group's record names any of them.

### Built

- **`Rules::spawn_placement` is Beside in both columns** (Classic's moved
  from Authored, a correction; no new byte). The launcher's Classic block no
  longer pins `MERCS_SPAWN_PLACEMENT`. The census is unchanged (five actors in
  four scenes, every one beside its building in both presets, none inside a
  box at any tick of 30 s).
- **`Rules::ai_hold`** (`AiHold::{HandedBack, Held}`), **Held in both
  columns**, a correction: under the recovered pass, a hand-back whose line
  toward the goal (held to a right angle, no longer than the goal is far or
  the recovered probe) is still blocked holds the course at the straight
  throttle until the next refresh, R10's item 4; the crawl stays the
  original's. **`RULE` version 56**, one byte appended after W15's 55 (a
  field had to be added for its own lever, `MERCS_AI_HOLD=handed|held`; it
  was the follow-up's third byte at 54 until W15's 55 was picked). The round
  steering holds its course itself.
- `steer_round` now runs every rule through one `round_pass` that takes the
  changes it asks (`Changes`): every one under Round; under the recovered
  pass the corrections the rules name, never the crawl's. The control: the
  clear side alone measures exactly as the first build did (every count of
  the corpus table and his replays identical).

### Measured, Classic before and after

**The corpus** (the `obstacle_side` instrument, every scene idle for two
minutes, Classic's stand-ins and floor):

| case | box contacts | other world | actor | box contacts within 10 s of a box decision | stalled s of commanded |
| --- | --- | --- | --- | --- | --- |
| both builds (centre, authored) | 6,402 | 5,360 | 1,226 | 155 (7.0 a decision) | 702 of 7,498 |
| the clear side (R11's first build) | 4,901 | 3,982 | 1,124 | 124 (5.2) | 681 of 7,604 |
| and the start beside | 5,233 | 3,981 | 1,125 | 556 (23.2) | 688 of 7,663 |
| **and the held course (Classic now)** | **3,879** | **3,844** | **1,199** | 353 (13.1) | 741 of 8,184 |
| and the probe past its size (not taken) | 3,918 | 3,090 | 1,210 | 72 (2.7) | 555 of 8,097 |
| Enhanced's round steering, beside | 2,824 | 2,998 | 688 | 180 (6.2) | 492 of 8,261 |

The start beside, under the original's crawl and hand-back alone, put bet2's
Jenner and bet5's Panther against the building they now stand beside (each
faces it as authored): 276 and 440 box contact ticks. The held course takes
bet2's to 4. bet5's fight then parts (its contacts move to other actors:
759).

**His flights** (R10's replay instrument, the recovered pass with each
correction set as a trial):

| actor | both builds | clear side | + beside | **+ held (Classic now)** | + probe past its size |
| --- | --- | --- | --- | --- | --- |
| tra3, Dead-Eye | avoiding 43.3 s at 5.0 m/s, crawl 16.4 s, 21 contacts, Nav Alpha 106.5 s | 30.8 s at 5.9, 12.4 s, 0, 95.4 s | the same | **20.4 s at 8.5, 4.0 s, 0, 86.1 s** | 20.9 s at 9.0, 3.5 s, 0, 84.1 s |
| bet4, SRM Carrier | 57.7 s at 1.9, crawl 30.8 s, 35 contacts | 63.6 s, 33.8 s, 196 | 63.6 s, 33.3 s, 132 | **28.8 s at 3.3, 9.9 s, 0 contacts, 469 m walked** | 28.8 s, 10.4 s, 0, 477 m |
| bet4, Armored Scout | stalled 94 of 94 s, 1,314 contacts | the same | stalled 83 of 94, 1,014 | **the same** | **stalled 2 of 72, 27 contacts, 464 m walked** |
| mcc1, DC Jenner (AI 7) | 4 contacts | 34 | 34 | **28 (none at a box)** | 28 |

### R10's probe past the actor's size: measured, not taken

On top of the held course, every probe cast the actor's collision radius
further (`AiReach::PastSize`, a runtime knob no rule sets): it frees bet4's
Armored Scout (the wall its short probe never saw: stalled 2 of 72 s against
83 of 94), takes Dead-Eye to Nav Alpha 2 s sooner, and over the corpus world
contacts fall 3,844 to 3,090 and stalls 741 to 555 s. **But it makes another
actor worse**: on mcc5 the Mongoose, which the held course had freed (box
contacts 1,356 under both builds, 0 held), presses a building from 74 s to
the end (1,480 contact ticks, stalled 35 of 190 s), and smaller rises on
bet5 (759 to 824), iva5 (54 to 71), gra5 (3 to 13). By the follow-up's rule
(only if it helps without making others worse) it is left out; the numbers
are his to judge. (Section 5: he took a narrower version, only for an
actor whose own size reaches its probe's length.)

## 5. The probe past the actor's size, only where the probe is short of it (a correction, both presets, `RULE` 57)

The owner, on section 4's question (bet4's Armored Scout stalls on its
patrol because its probe, 15 m from its centre, is no longer than its own
15 m size): "if it's proving to give a better result then yes."

**Built**: `steer_round::AiReach::PastSizeWhereShort`, `Rules::ai_reach`
(`AiReach::{FromCentre, WhereShort}`), **WhereShort in both columns**: under
the recovered pass, on a refresh where the prober is a ground actor and its
collision radius reaches the probe the pass casts (its lookahead as the pass
takes it), every probe is cast its radius further, R10's item 1; every other
actor's probe is the recovered one. Enhanced's column holds WhereShort too,
but its round steering reaches past every actor's size itself and does not
read it. `RULE` version 57 (a placeholder), one byte after 56's; a career
saved before takes it and keeps its preset; a recording made before replays
with every probe from the centre. `MERCS_AI_REACH=centre|short`.

**Census** (the `obstacle_side` instrument's per-actor rows): nine ground
actors' size reaches their probe's floor, every one the Armored Scout's
chassis (`tankb`, class 4, radius 15.0 m against a 15.0 m floor): bet1's
actors 1 and 2, bet2's 1, 2 and 3, bet4's 2, 4 and 5, mcc7's 0. The rule
acted on 294 refreshes in two minutes, in those four scenes alone (bet4 166,
mcc7 115, bet2 9, bet1 4). A first build that also took flyers and
emplacements acted in five more scenes (gra2, mcc5, out3, rev1, spa1) with no
measured change; it was narrowed to ground actors, the case it is for.

**Measured on top of the held course** (the corpus idle for two minutes
under Classic's floor, on the rebased build, whose world contacts W15's rule
had already lowered): box contacts 3,879 to 2,564 ticks, other world 2,645
to 2,645, actor 1,195 to 1,189, stalled 647 to 541 of about 8,200 commanded
seconds. **Per actor, only two differ**: bet4's Armored Scout (stalled 101
of 112 s to 2 of 81, box contacts 1,276 to 12) and bet4's SRM Carrier, whose
path changes with the Scout's (stalled 21 of 99 to 14 of 98, contacts 54 /
39 to 3 / 30); every other actor of the 405 is identical, mcc5's Mongoose
still freed (0 box contacts, 0 of 82 s stalled), and none of the other eight
actors the rule acts on moves. His flights: bet4's Armored Scout stalled 83
of 94 s to 2 of 72, 464 m walked (88), 27 contacts none at a box; the SRM
Carrier, not touched by the rule, 0 to 9 contact ticks (1 at a box) and 3 of
85 s stalled to 0 of 75; Dead-Eye (tra3) and mcc1's DC Jenner identical (the
rule never acts on them). **Taken in**: it frees the Scout and makes no actor
it acts on worse.

## Verification

- `mercs-sim`'s `a_short_actor_s_probe_reaches_past_its_size_and_no_other`,
  `mercs-campaign`'s `the_ai_reach_loads_from_its_own_version` and
  `both_presets_reach_past_a_short_actor_s_size`, the client's
  `the_short_probe_reaches_past_its_size_unless_the_lever_or_the_recording_says`
  (section 5). Since 2026-12-08 `the_ai_reach_loads_from_its_own_version` is a row of
  `every_rule_loads_from_its_own_version`, `both_presets_reach_past_a_short_actor_s_size` a row of
  `every_rule_has_its_column_values_and_moving_one_makes_custom`, and the client's test a row of
  `every_rule_by_preset_and_lever_words` and `every_rule_by_recording_version`.
- `mercs-sim`'s `classic_takes_the_clear_side_and_nothing_else` (the side
  right where the centre's is left, the crawl, the probe length and a cached
  side the recovered pass's), `classic_holds_its_course_while_the_goal_is_behind_the_obstacle`,
  `a_start_inside_a_building_is_put_beside_its_nearest_face_under_beside_only`
  and `a_blocked_face_sends_the_start_to_the_next_nearest`.
- `mercs-campaign`'s `the_spawn_placement_and_obstacle_side_load_from_their_own_version`
  (all three bytes), `both_presets_start_beside_a_building`,
  `both_presets_turn_to_the_clear_side` and
  `both_presets_hold_the_course_while_the_goal_is_blocked`; the client's
  `the_start_the_side_and_the_hold_follow_the_preset_unless_the_lever_or_the_recording_says`.
  Since 2026-12-08 `the_spawn_placement_and_obstacle_side_load_from_their_own_version` is a row
  of `every_rule_loads_from_its_own_version` and the three `both_presets_` tests are rows of
  `every_rule_has_its_column_values_and_moving_one_makes_custom`.
- `mercs-app`'s ignored `spawn_beside` census and orders reading and the
  `obstacle_side` instrument (cases `centre`, `clear`, `clear-beside`,
  `held`, `reach`, `round`, `beside`); R10's ignored replay instrument with
  `MERCS_R10_SIDE`, `MERCS_R10_PLACEMENT`, `MERCS_R10_HOLD` and
  `MERCS_R10_REACH`.
