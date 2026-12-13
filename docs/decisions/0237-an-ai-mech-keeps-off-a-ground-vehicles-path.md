# ADR 0237: An AI Mech keeps off the path of a ground vehicle it attacks (both presets)

- Status: **Accepted**, 2026-12-06, **built, unflown**; `RULE` version 116 (one
  byte after 115's). **A departure in both presets**, above the recovery: the
  arm 0 request and the unstick are unchanged, and are what run for every
  other target.
- The owner (his checklist of 2026-12-06, `tra3scn1`): "The only detail
  perhaps worth addressing would be ensuring that Dead-Eye keeps a minimum
  distance away from the path the trucks are moving on so that he doesn't
  comedically trample and walk on top of the trucks as he's destroying them,
  which he currently usually does." Of the presets: "Dead-eye's standoff from
  the trucks can be an enhanced and classic fix."

## Context

`tra3scn1`'s Dead-Eye (actor 1, a Catapult, AI slot 0) is told by the
authored mission record to destroy six hover trucks: statics carried along
the road `x = 64800` by path tasks, not actors. Every move he makes in
`attack` is the combat manoeuvre layer (`MissionRuntime::run_combat_manoeuvre`).
The diagnosis (lane d-deadeye, `<lane-notes>\wr4-d-deadeye.md`, the owner's
recorded flight replayed with every checkpoint matched):

- Arm 0 closes to its 150 m standoff and stops; once a truck is inside 4,500
  units it **asks for manoeuvre 10, the unstick** (`0x100636B6`,
  `manoeuvre::ARM0_REQUEST_DISTANCE`), which the next selection takes
  outright: **a charge at the target at the axis maximum with avoidance off**
  (`0x10063F54`). He spent 30.7 of his 47 s in attack in it.
- A truck is one box 4.56 m high; a Catapult's swept segment is lifted
  6.54 m, so the box is never a wall and its top is support: he walked onto
  them (5.25 s standing on a live truck; 21.2 s within 10 m of the road; 0.7 m
  from a truck's centre at the closest).
- The request was wired on 2026-09-18 (project notes
  item 5) to cure the opposite fault: inside its standoff arm 0 gives no
  throttle, an AI Mech that is not moving cannot turn (`0x1003AC7E`), and
  Dead-Eye stood still while a truck drove past behind his torso.
- The original most likely charges the same way (the request and the arm's
  body are recovered). Not established: whether its AI Mech reverses in the
  unstick.

## Decision

`Rules::path_keep_off` (`PathKeepOff::{Charges, Beside}`), **Beside in both
columns**; `mercs_sim::path_keep_off`, `MissionRuntime::path_keep_off` and
`path_keep_off_distance`, read in `run_combat_manoeuvre` through
`MissionRuntime::path_keep_off_place`.

**Who it reaches, by reason.** An AI actor of a Mech's class (`is_mech`, raw
class 1, the table arm 0 and the unstick belong to) whose working target is a
static a path task carries (`MovingPlacement::statics`) **along the ground**:
every point of the path under 50 m over the floor plane as the placement puts
it (`path_keep_off::on_the_ground`), and a course across the ground
(`path_keep_off::course`: the segment the task's last tick was on, or the
next, or the last before it, with length). The census
(`mercs-session`'s `ai_mechs_against_ground_vehicles`, every one of the 108
mission scenes): 23 carry statics on path tasks; **the rule reaches
`tra3scn1`'s Dead-Eye and `bet2scn1`'s Rebel Jenner (actor 1, its destroy
records on the two armoured cars), and no other actor**. `wol1scn1`'s Nova and
Kit Fox destroy a carried static that flies (60 m and up); `big1scn1`'s Atlas
protects one that flies; `bet4scn1`'s SAM sites, `buz1scn1`'s and `bet2scn1`'s
aircraft are not Mechs.

**What it does.**

- **Arm 0 asks for no unstick** for such a target.
- **The legs walk to a place beside the path, whatever arm runs**:
  `path_keep_off::place`, from the vehicle's place and course, **15 m ahead of
  it** (`LEAD`) and **the keep-off and 10 m off its line** (`KEEP_OFF`, 30 m,
  and `PLACE_MARGIN`; so 40 m), **on the side of the line the Mech stands on**
  (the course's left for a Mech exactly on it). The point replaces the arm's
  drive the way a repositioning arm's destination does (arms 7, 12, 13: the
  `drive` the throttle, the avoidance pass and the yaw read); the throttle
  tapers to `PLACE_STANDOFF` (5 m) and is **never the axis maximum** (the
  charge and the unstick walk to it too); the siege's hold does not stop the
  legs. **Near the road** (within the place's distance from the line and
  20 m, `NEAR_MARGIN`) **the legs walk to it without the avoidance pass**,
  as the unstick they replace did (`manoeuvre::suppresses_avoidance`): in
  the owner's flight the pass's detours round the convoy and the actors
  about it, as a truck passed him, swung Dead-Eye from 38 m to 8 m off the
  road, 8.5 m from a truck; farther out the pass runs, so a Mech walking in
  still steps round what is in the way. **The torso keeps tracking and firing** at the vehicle:
  `aim_and_fire` measures its window against the torso, not the heading.
  A holding arm (4, 11) writes no drive, as before; the suicide run (6) is a
  ram by its nature and is left. A walk from the Mech to its place stays on
  his side of the line (a half-plane), so he never crosses it to reach it.
- **The 2026-09-18 cure holds by another route**: the place moves with the
  vehicle, so the legs keep walking, and a walking Mech turns. A truck passing
  him is turned after and kept in the torso's reach instead of being charged.
  In the test below, hits landing on a truck more than 60 degrees off his
  legs' heading and within 60 m (a truck passing him): **89 under Enhanced, 87
  under Classic, 2 with the charge**.
- **A wreck** is no longer a target and its box is unlinked (`RULE` 55): its
  place is ordinary ground. Beside the road he never comes near one (35.8 m at
  the least); nothing else was needed.
- **The keep-off is one constant and a lever**: `MERCS_PATH_KEEP_OFF_DISTANCE=
  <metres>` (1 to 200) for a flight; a recording does not carry it, so a
  flight flown with it replays only under the same lever.

`MERCS_PATH_KEEP_OFF=charge` (or `original`, `off`) puts the charge back and
makes a flight Custom. A recording made before 116 decodes the charge and
replays as flown.

## The owner's flight under the rule

His recorded flight (`fleet-e-tra3scn1-20261206-145420`, recorded at `RULE`
version 112) replayed by this branch's release client (`--replay-check`, his
launch's levers, Dead-Eye traced every 10 ticks): as recorded, 262 of 262
checkpoints matched; a copy moved to version 116 with the charge, 262 of 262
(the control); a copy under the rule (the same inputs, the four bytes 0, 0, 0,
1 appended) drifts at 148.0 s, where the rule first moves him. Lane
d-deadeye's measures (its script reproduces its table on the as-recorded
replay exactly):

| | as flown | **under `RULE` 116** |
| --- | --- | --- |
| nearest a live truck's centre | 0.7 m | **33.3 m** |
| standing on a live truck | 5.25 s | **0 s** |
| within 10 m of the road | 21.2 s | **0 s** (least 24.6 m, at the start of his attack) |
| in the unstick | 30.7 s | **0 s** |
| nearest a wreck | 1.2 m | 36.0 m |
| trucks destroyed | 6 of 6 | **6 of 6** |
| the kills | 162.4, 169.6, 174.7, 181.3, 183.6, 194.3 s | 162.9, 177.0, 191.2, 205.1, 219.2, 233.0 s |

Before the avoidance was left out near the road the same replay came within
8.5 m of a truck (1.71 s within 10 m of the road).

## The test (`mercs-session`'s `path_keep_off`, archive, release)

`dead_eye_keeps_off_the_convoy`: `tra3scn1` with the player standing, the two
trucks the player identifies marked identified at the owner's flight's ticks
(group 0's records 7 and 8, so group 1's destroy records activate when they
did in his flight), Dead-Eye measured over his attack:

| | Enhanced, `RULE` 116 | Classic, `RULE` 116 | the charge (control) | his flight |
| --- | --- | --- | --- | --- |
| nearest a live truck's centre | **33.1 m** | **31.5 m** | 0.5 m | 0.7 m |
| standing on a live truck | **0 s** | **0 s** | 8.73 s | 5.25 s |
| within 10 m of the road | **0 s** | **0 s** | 34.96 s | 21.2 s |
| in the unstick | **0 s** | **0 s** | 43.67 s | 30.7 s |
| hits on a truck passing him | 89 | 87 | 2 | |
| nearest a wreck | 35.8 m | 33.8 m | 0.0 m | 1.2 m |
| trucks destroyed | **6 of 6** | **6 of 6** | 6 of 6 | 6 of 6 |
| the last kill | 238.6 s | 226.5 s | 209.1 s | 194.4 s |

His least distance from the road, 24.8 m, is where his attack began: he came
there in `target`, before the manoeuvre layer runs, and walked out.

**The convoy takes longer to die.** From beside the road he kills a truck
about every 14 s. The same pace held with the keep-off at 20 m and at 25 m
(the lever); only at 15 m, where he came within 5 m of a truck, did the kills
quicken (the last at 190.9 s): the charge's quicker kills came from closing
to a few metres. So the cost is the keep-off's, and the owner's choice.

`rebel_jenner_against_the_cars` (`bet2scn1`, the player standing, 300 s):
with the charge he never comes within 45 m of a car (114.2 m at the least)
and destroys neither, so **he does not trample today** in this harness; under
the rule (Enhanced / Classic) no request, 38.2 / 38.1 m at the least, never on
one; under Classic he destroys both cars (155.1 and 211.9 s), under Enhanced
neither. The unstick a collision forces still runs, to the place: 21.9 s
under Enhanced, 41.2 s under Classic, 10.4 s with the charge (Classic's 41.2 s
is the avoidance left out near the road: with it, 0 s).

`mercs-sim`: `arm_0_requests_no_unstick_for_a_close_ground_vehicle` (the
twin of `arm_0_requests_the_unstick_for_a_close_target`, which stands as it
was: 2,000 units, the charge asks, the rule does not, a path 60 m up still
asks) and `the_legs_walk_to_the_place_beside_the_path` (arms 8 and 10 drive at
the place at the throttle rule's, not wide open); `path_keep_off`'s own.

## Consequences

- A recording made before 116 replays as flown; the soak and the standard
  replays fly no such target.
- Every other target, and every other actor class, keeps the recovered
  request and charge.
- The convoy dies later than with the charge: 39 s in the owner's flight, 17 to 30 s in the test (above).
- Not established: what the original's AI Mech does in the unstick (it may
  back away); if it did, the original never trampled, and this rule only
  matches it by another way.
