# ADR 0051: A missile lock for any launcher aboard

- Status: **Accepted and built**, 2026-10-12, unflown. The decision is the
  owner's, given after his headset flight of 2026-10-11. It is an Enhanced
  departure under [ADR 0019](0019-the-ruleset-switch.md), and Classic keeps
  the original.

## Context

In the headset the owner held LRMs on a target under the crosshair and no
lock came. Two things stood in the way.

- **A defect, repaired for both rulesets** (commit `3ea571f7`). The lock
  (`0x1006D794`) reads the selected weapon, the original's one cursor at
  `mech+0xDE0`, which the group keys move as well as the selection. This
  project keeps that cursor in two fields (`MechInput::selected_weapon` and
  `MechState::group_cursor`), and the lock read only the first, so a pilot
  who fires by group, as a headset's controllers do, never began a lock. It
  now reads the selection, else the group cursor, as firing does.
- **The original's rule itself.** A lock is earned only while a guided
  weapon is the selected one, and its range band is that weapon's. Fire a
  laser group and the LRMs aboard earn nothing.

The owner: "any mech with lock-capable missile systems should actually
attempt to achieve missile lock irrespective of which weapon system is
currently selected, similar to mechwarrior 4 and other later games. The
'classic' ruleset can of course, omit this change, but our 'enhanced'
ruleset should do this instead."

## Decision

**Under Enhanced, the lock is earned for any guided launcher the Mech carries
that can still fire, whatever is selected.** Each update the runtime hands
the recovered lock (`target_lock`) the same conditions as before, with the
selected weapon replaced by every such launcher: the lock is wanted while one
is aboard, and in band when one of them locks at the target's distance. A
launcher can fire when a critical has not destroyed it and it is an energy
weapon or its bin has rounds (`MechState::can_fire`, the test
`is_out_of_ammunition` asks of each slot). The cone, the dwell, the beacon
and the handle's checks are the original's.

What follows from the lock is unchanged: a guided shot fired while it is
held carries the target, whichever way it was fired.

## Consequences

- `Rules::missile_lock` (`MissileLock::SelectedWeapon` for Classic,
  `AnyLauncher` for Enhanced), an options-page checkbox, and
  `MERCS_MISSILE_LOCK=classic` for a flight.
- The career save's `RULE` chunk is version 14; an older chunk loads in its
  own preset's column.
- `StandIns::lock_with_any_launcher` is **off in every test harness**.
- **The HUD shows the lock whatever is selected.** While the lock is being
  earned or held, the reticle is the lock's (`PartialLock`, `GroupLock`),
  which the Enhanced HUD draws as LOCKING and MISSILE LOCK; otherwise the
  selected slot's, as before.
- **The lock tone waits for a guided launcher ready**, not the selected
  slot.
- Test: `the_any_launcher_rule_locks_whatever_is_selected` in `mercs-sim`:
  with a laser selected and with nothing selected the LRM aboard locks under
  the rule and not under the original's; a destroyed launcher earns nothing.

## The sight line (wave 5, F5)

- Status: **Proposed, built 2026-10-13, unflown.** Its `RULE` version is
  18, set at integration. **In both presets, and sparing a NARC beacon,
  since 2026-10-14** (the owner's Q14 and Q15; wave 5's F6, built unflown,
  `RULE` version 21): see *Classic too,
  the NARC beacon and the lofted shot* below.

The owner, 2026-10-13: "The player can missile lock targets through terrain
and other solid surfaces currently, we need a check to prevent this."

### What the original does

**It checks nothing, in either build** (read 2026-10-13;
[weapons-and-projectiles.md](../behavior/weapons-and-projectiles.md), *The
lock's lifecycle*). The lock update (16-bit `0x1006D794`, 8-bit
`0x10061740`) calls only the range test and the C library's `fmod` and
`fabs` in the 16-bit build, and nothing in the 8-bit one. The contact
refresh that hands it the target's position and angles calls no world query
either. The world ray (16-bit `0x10018AD5`, 8-bit `0x10011930`) has seven
call sites in each build, none on the lock's path. So no sight line is
tested when a lock is acquired, held or fired on: a target behind a hill or
a building is locked as one in the open is. This project missed nothing,
and the check is a departure: Classic keeps the original's lock.

### Decision

**No lock is earned or held while the line from the player's eye to the
target is blocked** (under Enhanced as built; in both presets since F6).

- **The line** runs from the eye, the chassis's aim node carried by its
  torso (`EYEO`, where the cockpit camera sits and the crosshair looks
  from; the muzzle-height stand-in for a chassis that authors none), to the
  point the AI's line of fire aims at: an actor's centre mass, or the middle
  of a static's own collider.
- **What blocks it** is the AI's line-of-fire search (ADR 0035),
  `line_of_fire_blocker`, now shared: every live scenery collider, which is
  the structures, the archive's and the remade sheets the simulation
  collides with, and the ground relief's tiles (built along the line before
  it is cast, at the simulation's heights); a collider with polygons blocks
  by its surface, and only more than 10 m short of the target
  (`LINE_OF_FIRE_TARGET_GROUND`, the ground the target stands on); the
  target's own colliders and any box overlapping them never block, so a
  building that is the target does not block its own lock. To that the lock
  adds **the floor plane**, as the reticle ray has it: blocked where the line
  goes down through `y = 0` more than 10 m short of the target, except where
  the relief is raised, which stands in for the floor there. Actors block
  nothing, as they do not block the line of fire.
- **The timing is the cone's.** A blocked line hands the recovered update
  (`target_lock`) the target out of band, the path it already takes when the
  aim leaves the cone: the lock bit goes on that update, the cone bit with
  it (so the HUD draws no lock), and the dwell climbs back a tick an update.
  A target that steps out again before the dwell has climbed all the way is
  locked once the dwell has counted back down, as after a glance away.
- **A beacon** was refused through a hill too, as built; since F6 its lock
  holds through cover (below).
- **Missiles already in flight keep the seeker their cycle latched**; their
  guidance is unchanged.
- **The AI's lock is untouched**: it is a pilot's roll, kept for life
  (`ai-weapon-decisions.md`), and an AI under Enhanced already holds fire
  without a line of fire.

**When it is asked, and its cost.** Only while the update would otherwise
count the dwell or hold the lock: a guided weapon (any launcher, under this
ADR's first rule), a lockable target in band and the aim inside the cone,
or a beacon. Then once an update, at 181 a second. One check is one walk of
the scenery index along the segment (the collider tree, and the relief
tiles appended after it) with each candidate's sphere and box tested, and
the surface test over the triangles of each candidate whose box the segment
enters; it stops at the first collider that blocks. Counted, not timed
(`lock_sight_cost`): on the tests' ridge 12 candidates, 4 of them admitted
by their boxes, 1,216 triangles at most; on `sig2scn1` at ground detail 20,
a hostile 552 m out behind a relief tile, 959 candidates (every collider
the scenery holds: the index, whose groups follow the scenery's order, culls
none on that line), 2 admitted, 1,024 triangles at most. At 181 checks a
second that is about 174,000 sphere gates and at most about 185,000
triangle tests a second while the aim holds a lockable target in the cone
and the band, and none otherwise. The AI's line of fire pays the same per cast.

### Consequences

- `Rules::missile_sight` (`MissileSight::Ignored` for Classic, `Required`
  for Enhanced, as built; `Required` in both since F6), an options checkbox
  under the lock's, and `MERCS_LOCK_SIGHT=classic` (or `off`) for a flight;
  `MERCS_LOCK_SIGHT=on` turns it on whatever the career says.
- The career save's `RULE` chunk is version 18; an older
  chunk loads in its own preset's column, and **a recording older than it
  replays with the original's lock** (`decode_ruleset`), so every committed
  flight replays as flown.
- `StandIns::lock_needs_sight` is **off in every test harness**, so the
  soak and `mission_fight` do not move.
- `MissionRuntime::player_lock_sight` records what the last check found
  (an instrument, as `player_missile_lock_conditions` is), and
  `MERCS_SELFTEST_LOCK_SIGHT=behind|open` pins the held hostile behind the
  ground or in the open down the aim and prints the lock each second
  (`lock_sight_probe`).
- Tests in `mercs-sim` (`mission_runtime/lock_sight_tests.rs`): behind a
  ridge of relief, behind a building, in the open (on the same tick as the
  original's), a building target with its twin box, a lock lost behind cover
  coming back after the dwell it lost, and the floor plane into a pit; and
  in `mercs-campaign`, the version's column and the recording's original
  lock.

### Decided (the owner, 2026-10-14)

- **Classic takes it too**, Q14: "Yes, classic too." Built in F6, below.
- **A NARC beacon's lock holds through cover**, Q15, and the lofted shot
  must work. Built in F6, below.
- **Other Mechs and vehicles do not block it**, Q16: "That's fine, they
  shouldn't block locks." Kept as built.
- **The line aims at centre mass**, Q8: "This is right." Kept as built.

## Classic too, the NARC beacon and the lofted shot (wave 5, F6)

- Status: **Proposed, built 2026-10-14, unflown.** `RULE` version 21.

The owner, 2026-10-14. Q14: "Yes, classic too." Q15: "Yes it should, but
the missiles (generally) need to be fired in an arc upwards, a bit of an
advanced tactic used by players, lock first, then as you launch, aim your
mech's torso upwards aggressively, forcing the missiles up into the air,
getting them to arc back down on your target over the hill while the lock
is still valid. This should still apply."

### What the original does

Read in both builds ([weapons-and-projectiles.md](../behavior/weapons-and-projectiles.md),
*The seeker* and *The lock's lifecycle*):

- **A beacon locks before anything else is asked**: the update tests the
  target's `+0xE42` bit `1` ahead of the band and the cone (16-bit
  `0x1006D8A6`, 8-bit `0x100617C8`) and makes a full lock at once, so no
  aim, range or dwell is needed while it is carried.
- **A NARC hit sets that bit** (16-bit `0x10011204`, 8-bit `0x1000BE06`),
  and nothing clears it but the Mech's initialisation. **This project never
  set it**: `MechState::beacon` was read by the lock and written by nothing,
  so a NARC planted no beacon and the tactic could not have worked under any
  rule.
- **The seeker latches at the trigger, not per missile**: a guided cycle
  copies the lock onto the slot as it opens (16-bit `0x1006D489`, 8-bit
  `0x10061523` and its three siblings), and every missile of the cycle
  carries it. So the lock is needed only as the trigger is pulled: pitching
  the torso past the cone's 16 degrees afterwards drops the lock bit, not the
  salvo's target.
- **It steers by pure pursuit from its first update**, an acceleration of
  the unit vector to the target less the unit vector along the flight
  (16-bit `0x10011A5E`, 8-bit `0x1000C370`), at most one unit a tick squared
  across the path at the LRM's 100 units a tick. Nothing programs a climb:
  a salvo launched along a pitched-up aim climbs because it was launched
  that way, then turns down onto the target.
- **The ground stops a shot only below `y = 0`**; a raised surface stops it
  as a building does. The torso's tilt has no clamp in the control update;
  the controller's full scale (45 degrees of aim) is this project's own.

### Decision

- **The sight line is a correction in both presets**: `Rules::CLASSIC`
  carries `MissileSight::Required`. A Classic career saved before
  version 21 takes it and keeps its preset (one saved at 18, 19 or 20, which
  stored the original's lock as its column, included); one that turned the
  line off keeps it off. **A recording made before 21 replays as flown**:
  Classic's lock through anything.
- **A beacon's lock holds through cover**: the sight line is not asked for
  a beaconed target, in either preset, as the recovered update locks it
  before it reads the aim. The rule's first form refused it, but nothing
  planted a beacon then, so no recording can tell the two apart.
- **A NARC hit plants its beacon** (`MissionRuntime::plant_beacon`): the
  recovered setter, built late, with the computer's two lines (*Narc Lock
  Aquired* to the player who fired it, *Enemy has acquired Narc beacon
  lock* to the player struck). It is the original's rule in both columns,
  carried as `Rules::narc_beacon` only so that **a recording made before
  version 21 replays without it** (`NarcBeacon::Unplanted`). The NARC is
  told by its weapon type, `12`, which picks out exactly the two records
  whose class flags carry the beacon bit.
- **Nothing in the missiles' flight changes**: the seeker, the latch, the
  torso's range and the terrain test are as they were. They do not stop the
  lofted shot (below), so none of them is this project's fault to fix.

### The lofted shot, counted

Per missile, never one salvo, in `mercs-app`'s archive-backed
`lofted_shot` on `sig2scn1` at ground detail 20 (recipe 4): the player armed
with an LRM 20, every other actor disarmed and held behind the player, the
target pinned at the middle of the first run of spots the relief hides down
eight headings (346 m to 432 m out), the torso brought to its tilt before
the trigger. Missiles that struck the target, the crest, or anything else:

| Under | Level (tilt 0) | Tilt 40 (20 deg) | Tilt 60 (30 deg) | Tilt 90 (45 deg) |
| --- | --- | --- | --- | --- |
| Classic, beaconed | 40 / 120 / 0 of 160 | 160 / 0 / 0 | 160 / 0 / 0 | 160 / 0 / 0 |
| Enhanced, beaconed | 15 / 145 / 0 of 160 | 160 / 0 / 0 | 160 / 0 / 0 | 160 / 0 / 0 |

- **The beacon's lock held** on all 64 salvos, as the cycle opened and
  after its last missile left, and every missile carried the target.
- **Without the beacon there is no lock behind the crest** under either
  preset (0 of 8 salvos locked, nothing latched; the unguided salvos put 140
  and 160 of 160 into the crest). The control, the original's rule on the
  same map: 4 of 4 locked through the crest.
- **A lock earned in the open guides its salvo after the target steps
  behind the crest**: the lock was lost every time (8 of 8 under each
  preset) and every missile still steered; level, 40 and 17 of 160 struck;
  pitched up from the trigger, 160 of 160 under both.
- **Behind a building** (four spots a static's collider hides), beaconed:
  level 20 of 80 struck, 60 hit the building; lofted 80 of 80.
- On the tests' own 30 m ridge 100 m short of a target 200 m out, a closer
  and steeper case: level 0 of 20 struck, all 20 into the ridge; at 45
  degrees 9 struck, 3 into the ridge and 8 into the floor round the target,
  the pursuit overshooting a target so close below it.

A level salvo sometimes clears a crest that hides the target's centre from
the eye: the missiles leave from the launchers, not the eye, and steer at
the target's sphere centre, not its centre mass.

### Consequences

- `Rules::narc_beacon` (`NarcBeacon::Planted` in both columns), the `RULE`
  chunk's version-20 byte; `StandIns::narc_plants_beacon`, on in every
  harness; `FlightRules::narc_plants_beacon` in the client.
- The options checkbox now says a NARC beacon locks through cover.
- `MERCS_SELFTEST_LOCK_SIGHT_BEACON=1` plants a beacon on the hostile the
  sight probe pins: on `sig2scn1` at ground detail 20, 590 m out behind a
  relief tile, the lock is made at once and the line never asked, where
  without it all 722 checks refuse, under both presets.
- Tests: in `mercs-sim`, a beacon locking through the ridge at once and
  unasked, a NARC hit planting it and saying so (and planting nothing for
  an older recording), and three salvo tests over the ridge (beaconed level
  and lofted, unbeaconed, and a lock earned in the open then lost behind
  the ridge); in `mercs-campaign`, the version-20 columns, careers and
  recordings; and the archive-backed `lofted_shot` in `mercs-app` on
  `sig2scn1`.
- **Not reproduced, recorded for later**: the seeker's gate on the
  projectile's `+0x30`, the arrival strike within 100 units without the
  world ray, the 8-bit build's octagonal distance and missing near scale,
  and the point steered at (the actor's position there, the target's sphere
  centre here). None of them stands in the lofted shot's way. **Built since in
  M6** (below), and two of them read again: the `+0x30` gate never shuts,
  and the arrival strikes a static but delivers nothing to an actor.

## The original's aim point and arrival (wave 5, M6)

- Status: **Accepted 2026-10-15 as the owner's option 3**: the original's
  aim and arrival in Classic, the sphere's centre (this project's earlier
  seeker) in Enhanced. `RULE` version 25.

**The owner's choice** (2026-10-15), after MC7's per-missile comparison of
the three rules (`docs/wave5/missile-aim-comparison.md`): option 3. Under the
original's aim a third to two fifths of a lofted salvo at middle pitch
against a light Mech overshoots and hovers until it burns out (the 16-bit
and 8-bit pursuit laws alike), a building takes a third of a salvo at its
foot, and on sloped ground about 2 per cent of LRMs arrive as duds; the
sphere's centre has none of these, at the cost of more of a salvo into the
crest against a long low hull (the Pegasus). Classic keeps the original's,
warts included.

The owner's Q8 of stage 2, to F6's question "The original steers at the
target's position, and a missile within 1 m of it strikes outright, without
the world ray. Do you want the original's steering point and arrival strike
built": "Yes, lets do that."

### What the original does

Read again in both builds (Python and capstone; nothing committed):

- **The point steered at** is the actor object's `+0x50..+0x58`
  (16-bit `0x10011AEB`, 8-bit `0x1000C3E5`): its **body origin**, the
  position the physical update keeps one clearance (`MGEO` field 0) above
  the support, about the hips, not the feet. A static's is
  `0x1005FC4F(record +0x04)` (8-bit `0x10046CD0`), the object's position.
- **The arrival radius is 100 units, a metre**, in both: `[0x10087158]`,
  `100.0`, against the Euclidean distance in the 16-bit build; `0x64`
  against the octagonal estimate in the 8-bit one (which reads up to about
  13 per cent short, so it arrives from a little further on a diagonal).
- **Which weapons**: every shot that carries a target family, which is every
  guided record's (the nineteen with `+0x28` set: the LRMs, the Streak
  SRMs, the NARCs, the torpedo and the Arrow IVs) fired with a lock; a plain
  SRM never carries one.
- **The `+0x30` gate is open**: `+0x30` is the elapsed ticks, which the
  pool's walk advances before every update (16-bit `0x10010EFC`, 8-bit
  `0x1000BAEC`), so it is above zero at every update but a zero-tick
  frame's. F6's reading missed the walk.
- **The arrival replaces the world ray.** The update tests the move the
  last update made, at its head; a flagged shot skips that test and is
  taken where it stands (16-bit `0x10010FE0`–`0x10011070`, 8-bit
  `0x1000BC06`–`0x1000BC74`), so the move that brought it within the metre
  is never tested.
- **And it strikes nothing on an actor.** The descriptor it hands the hit
  dispatch is `0x1005A6E1(actor->[0x40])`: the chassis's top node, key 0,
  the `DUMMY` placement every chassis opens with before its model states.
  The `OBJ\0` handler gives a descriptor its authored flag word
  (`0x10070BCA`), `0x70` on 123 of the 124 chassis and `0` on `WARHAWK`
  (both archives, `OBJ\0 +0x34`); only the model-state parts get the actor
  flag `0x100`, the actor's index and the section tag
  (`0x1001EDE8`–`0x1001EE15`). The dispatch (`0x100111A5`, 8-bit
  `0x1000BDCF`) finds none of `0x100`, `0x200`, `0x50` or `0x400` on it, so
  the shot dies with its terminal effect (no missile's splashes) and **no
  heat, no damage and no beacon** reach the target. On a static the
  descriptor is the static's own, flagged `0x200` at registration, and the
  arrival strikes it as the ray would (`0x10013010`). F6's "strikes
  outright" was the static's case read as the actor's.

### Decision

**The original's rule in both presets**, as the brief asked and the owner
answered: `Rules::missile_aim = MissileAim::Original` in both columns, and
`MissionRuntime::missile_aim` defaults to it, so every harness flies it.

- The seeker steers at the target's position: an actor's
  `MechState::classic_origin` (its body origin), a static's world position
  (the reading the proximity predicate takes of `0x1005FC4F`).
- A move that ends within a metre of that point is not swept; at the next
  update the shot is spent where it stands (`projectiles::Aim::Position`,
  `Impact::arrival`). On a static it strikes; on an actor it delivers
  nothing but its terminal effect (`StepReport::missile_arrival_duds`).
- **`MERCS_MISSILE_AIM=strike`**, `MissileAim::Strike`: the arrival at an
  actor is delivered as a hit where the shot stands, with its heat and its
  beacon. That is what F6 described and the owner agreed to; it is in
  neither column, a departure for him to choose (the divergences entry).
- **`MERCS_MISSILE_AIM=sphere`**, `MissileAim::SphereCentre`: this
  project's earlier seeker, at the sphere's centre with no arrival. A
  recording made before version 25 replays under it, so every committed
  flight replays as flown.
- Not followed: the 8-bit build's octagonal distance and missing near
  scale (the 16-bit law stays this project's seeker).

### What changes, counted

Per missile, beaconed so the lock needs no cone, on `sig2scn1` at ground
detail 20 (`lofted_shot`; logs in M6's report).

**F6's crests** (eight spots, 284 m to 432 m, 160 missiles a tilt), struck
of 160:

| Under | Level | Tilt 40 | Tilt 60 | Tilt 90 |
| --- | --- | --- | --- | --- |
| Classic, sphere's centre (F6) | 40 (120 crest) | 160 | 160 | 160 |
| Classic, the original's | 40 (120 crest) | 120 (40 lost) | 128 (20 crest, 12 lost) | 160 |
| Enhanced, sphere's centre (F6) | 15 (145 crest) | 160 | 160 | 160 |
| Enhanced, the original's | 20 (140 crest) | 100 (60 lost) | 140 (20 crest) | 160 |

**The lofted shot still works at the full pitch and loses whole salvos at
the middle tilts.** None of these shots arrived: the difference is the
point steered at. The target here, a 35 t Mech, has its body origin 226
units over its soles and its box from 137 to 455, where its sphere's centre
is at 296. A salvo lofted at 40 from 284 m that steers for the lower point
passes about 8 m over the box (`trace_one_lofted_salvo`), overshoots, and
the 16-bit seeker's own law then brakes it to a stop: inside 3,000 units
the pull toward the target is scaled to 0.95 while the damping along the
flight is 1, so a missile flying away from its target sheds its speed and
hovers at about a unit a tick until its 724 ticks run out. Which salvos
overshoot turns on a few tens of units at the crest; under the sphere's
centre the same spots happened to come down on the box. Behind a building,
level: 40 of 80 struck (20 under the sphere's centre); lofted 80 of 80.

**In the open** (four headings, 200 m and 400 m, 160 LRMs a Mech; the
original's against the sphere's centre): the 35 t Mech 132 against 133, the
20 t 120 against 120, the 30 t 160 against 140, the 40 t 144 against 120;
the rest expired in flight under both. **No LRM arrived**: a long shot's
approach meets the box's faces more than a metre from the body origin.
**The Streak SRM 6 at 200 m on the 35 t Mech, whose box stands only 159
units above and below its centre, arrived 17 times in 24**, and under the
original's rule those 17 delivered nothing (7 struck), where the sphere's
centre and the striking arrival put all 24 on it. On the 20, 30 and 40 t
Mechs every Streak struck under all three rules. The map's one vehicle took
no lock in this harness, so its LRMs flew unguided under all three, and its
nuke marker cannot be locked; a vehicle and a small target are not
measured.

**Why this project arrives far less often than the original would**: a shot
here moves one tick (about 100 units) an update and is swept against a box,
where the original's moves about two and a half ticks a frame and is tested
against the model's own faces, which stand nearer the body origin. Under
the original's stepping a larger share of guided shots would come within
the metre before their move was tested, and burst.

### Consequences

- `Rules::missile_aim` (`MissileAim::Original` in both columns), the
  `RULE` chunk's version-24 byte (0 the sphere's centre, 1 the original's,
  2 the striking arrival); a career saved before it takes the column, a
  recording the sphere's centre. `FlightRules::missile_aim` in the client
  and the `main.rs` line that hands it to the runtime, which logs
  `missiles: Original (...)` on every mission build.
- `mission_fight` moves (one sample on a diverged random stream, not a
  measurement of the rule): the player fired 137 against 135, the AI 60
  against 53, 117 impacts against 109, and the player lived. The soak's
  fingerprint does not move; M6's report says what it reaches.
- Tests: in `mercs-sim`, the arrival within a metre taken at the next
  update with its move unswept, and the point given; in `mercs-campaign`,
  the version's columns, careers and recordings; in the client, the lever
  and an older recording; the archive-backed counts above.
