# Non-Mech movement classes

Status: **shared callback boundary, class 2/8 steering and vertical rules,
class 4 reverse coupling, class 8 presentation exception, and class 5 absence
of hard-coded movement branches confirmed; the two aim nodes read; the
height an actor's model stands at read; every authored class built**

## Source identity

- Simulation module: `mercsw.dll`
- SHA-256:
  `0E3D7CCCB004EB7DC9FF8F6E9935AE1A9A71DEE3A69E52DBFD1CF42543662376`
- BWD dispatcher: preferred address `0x10070E92`
- Actor-class dispatch table: `0x1008F3E0`
- Shared physical update: `0x1003880D`
- Shared control/gameplay update: `0x1003A449`
- Class 8 vertical helper: `0x100090A7`
- Class 2/8 AI throttle helper: `0x1000A20B`
- Class 4 control-state helper: `0x10028ABB`, called at `0x1003AA98`
- Node rotation: `0x1005AACC`; aim ray: `0x1006DDD8`
- Shared per-actor pre-update: `0x10008407`
- Class 8 presentation helper: `0x10009214`
- Evidence type: `static`, installed input-map correlation, complete local BWD
  chassis corpus, whole-module class-constant sweeps, independently written
  Rust edge-case tests

Addresses apply only to the exact module hash above. Original BWD resources,
decompiler projects, and analysis logs remain in ignored reference storage.

## Dispatch boundary

A chassis BWD's 12-byte `GP` chunk contains the raw actor class in its second
`i16`. It is not the `GPS` spawn record. Classes 1, 2, 4, 5, 6, and 8 point to
the same seven major callback addresses, including allocation, construction,
physical movement, control/gameplay update, lifecycle handling, and cleanup.
They therefore use the same large movement state, five control ramps,
articulated model nodes, damage/equipment state, and collision pipeline.

Classes 3 and 7 are genuine alternate callback families. Authored class 3
records are buildings, SAM sites, and turrets; their update retains aiming and
lifecycle work without the shared translating physical callback. The family is
read in full and built in [class 3 emplacements](class-3-emplacements.md). Class 7 has
no authored `GP` record in the local archive and uses three independent XYZ
ramps to follow a scripted target position. It must remain a dormant raw class,
not be assigned a vehicle name from behavior alone.

This boundary is important: archive names such as helicopter, tank, aircraft,
submersible, and DropShip do not select separate C++ movement classes. Most of
their variation comes from authored model/configuration values and ordinary
runtime state.

## Raw class behaviors

| Raw class | Hard-coded behavior recovered in the shared movement family |
|---:|---|
| 1 | ordinary integrated vertical candidate; standard yaw envelope |
| 2 | wide yaw; fixed AI cruise-throttle base; candidate Y replaced by first decoded `MGDF` value |
| 4 | standard yaw; class-specific coupling of reverse input to movement mode |
| 5 | standard yaw; no raw-class movement branch found |
| 6 | same callback family but no authored local chassis record |
| 8 | wide yaw; fixed AI cruise-throttle base; active vertical controller; extra line/trail presentation |

The complete BWD scan remains heterogeneous within these classes. These are
compatibility IDs, not safe public labels such as `Aircraft` or `Tank`.

### The authored assignment, by name

Resolved from the archive through `mercs_assets::chassis::actor_data_from_bwd`
over all 125 shipped chassis. The counts reproduce the histogram
`corpus_chassis` asserts, which was derived independently through the
disassembly.

| Class | Count | Chassis |
| ---: | ---: | --- |
| 1 | 67 | `ANIHILAT`, `ASSASSIN`, `ATLAS`, `AWESOME`, `BODYARMR`, `BOMBADER`, `BTTLHAWK`, `CATAPULT`, `CAULDRON`, `CENTURIO`, `CICADA`, `CLINT`, `COMMANDO`, `CRAB`, `CYCLOPS`, `DIREWOLF`, `DRAGON`, `DUMBFUCK`, `ELEMENTA`, `ELEMENTL`, `EXECUTNR`, `FIREMOTH`, `FLASHMAN`, `GARGOYLE`, `GRIMREAP`, `GRIZZLY`, `HATAMOTO`, `HELLBRGR`, `HIGHLAND`, `HNCHBACK`, `HORNET`, `ISJENNER`, `JAGERMEC`, `JAVELIN`, `JENNER`, `KITFOX`, `KODIAK`, `LINEBACK`, `MADDOG`, `MAULER`, `MONGOOSE`, `NAGA`, `NOVA`, `ORION`, `PANTHER`, `PEGASUS`, `PHANTOM`, `QUIKDRAW`, `RAKSHASA`, `RAVEN`, `SALAMNDR`, `SAVANNA`, `SENTINEL`, `STALKER`, `STRMCROW`, `SUMMONER`, `THUG`, `TIMBRWLF`, `TREBUCHE`, `URBANMEC`, `VEHICLEI`, `VICTOR`, `VINDICAT`, `WARHAWK`, `WHITWORT`, `WOLFTRAP`, `ZEUS` |
| 2 | 24 | `AEROMESA`, `AIRCRF1D`, `AIRCRFTQ`, `CHIPPEWA`, `CHIPPEWB`, `DROPA`, `MINELAYR`, `REIVER`, `SHILONE`, `SHILONEA`, `SHOLAGAR`, `SLAYER`, `SPACCFT1`, `STINGRAB`, `STINGRAY`, `STUKA`, `THRUSH`, `VEHICLEA`–`VEHICLEF`, `VEHICLEH` |
| 3 | 13 | `BUILDING`, `DUMBTURT`, `SAMSITE`, `TURRETA`–`TURRETJ` |
| 4 | 6 | `TANKA`, `TANKB`, `TANKC`, `TANKE`, `TANKG`, `VEHICLEG` |
| 5 | 13 | `AIRCRFTA`, `AIRCRFTB`, `AIRCRFTD`–`AIRCRFTH`, `AIRCRFTX`, `AIRCRFTY`, `AIRCRFTZ`, `SUBA`, `SUBB`, `SUBD` |
| 8 | 2 | `AIRCRFTC`, `DROPZ` |

Two consequences worth stating, because both were load-bearing elsewhere:

- **Class 1 is every Mech**, including the battle-armour records. **No Mech is
  class 4**, so the class-4 reverse coupling below is unreachable for a Mech.
  This is what closes the reverse question in
  [primary Mech movement](mech-movement.md#the-class-premise-checked-against-the-archive-rather-than-assumed).
- Class 6 and class 7 have dispatch entries but **no authored chassis at all**,
  so nothing in the shipped game runs them. `VEHICLE*` names span classes 1, 2
  and 4, which is why a name is never a safe proxy for a class.

## Class 2 vertical replacement

The primary physical update normally integrates X, Y, and Z into a candidate
endpoint. Under the recovered ordinary execution gate, class 2 then replaces
candidate Y with movement-state offset `+0xE00` before installing the actor
position.

That value is the first of seven values decoded from the chassis `MGDF` chunk.
It is also used as the model's vertical translation during construction and as
clearance in support-height calculations. `model_vertical_offset` is therefore
the strongest bounded name. Calling the class-2 rule "terrain following" would
overstate the static evidence: the literal rule is:

```text
if raw_class == 2:
    candidate_y = model_vertical_offset
```

The value is an **absolute** height, not one over the support: see
[Height](#height), which is what makes it a flight altitude on the archive.

## Class 8 vertical controller

Class 8 instead passes candidate Y through a dedicated controller. With input
object throttle `t`:

```text
adjusted_y = candidate_y - t * ((candidate_y / 2) / 0.015625)
vertical_difference = current_y - adjusted_y

if abs(vertical_difference) > 300:
    adjusted_y = current_y - sign(vertical_difference) * 300
```

The difference is calculated before the 300-unit displacement clamp and is
not recalculated afterward. It also drives actor pitch:

```text
pitch_target = sign(vertical_difference) * 10 // zero difference -> zero

if pitch != pitch_target:
    pitch -= sign(pitch - pitch_target) // one degree per update
```

The sign step uses the engine-wide `1e-7` epsilon, although the outer pitch
comparison is exact. This is an update-count slew, not a delta-time-scaled
rate. Classic compatibility should retain the evaluation order and pre-clamp
difference. Enhanced flight can replace it behind an explicit ruleset.

**Read again in both builds (wave 5's R13, 2026-10-22).** The 16-bit
controller `0x100090A7` is called once a physical update at `0x1003983A`
(gated by `[0x100A6C3C] == 0` and the raw class `8`), reads the throttle from
the input object's `+8` (`0x100090C7`) and clamps at `[0x100870B4]` = 300.0;
the 8-bit build's is `0x10005C80`, called at `0x10029D3B`, the same law in
integer world units (`cmp eax, 0x12C` at `0x10005CB9`, the pitch `10 << 16`).
Neither scales the 300 by the update's ticks. **So the height a class 8 craft
aims at moves with its throttle at once, and the craft follows at 300 units
an update**: an AI fighter's throttle falls from full to 0.467 the moment its
yaw passes 45 (the turn reduction), which lifts `AIRCRFTC`'s aim 26.7 m, and
the clamp carries it there in nine updates. In the original that is nine
frames (about 3 m a frame at its 2.3 to 2.7 ticks a frame); this project
steps one tick an update and took 300 a tick, 50 ms for the 26.7 m, the
owner's "zip up or down vertically 50+ meters in a single frame" (stage 10's
Q5). **Corrected in both presets** (`RULE` version 63, a placeholder;
`mercs_sim::craft_climb`, [ADR 0087](../decisions/0087-the-flying-craft-climb-at-their-rate-circle-while-they-wait-and-fly-their-course.md)):
the controller's step is held to the craft's climb rate, its full-throttle
speed at the controller's ten degrees (3.6 units a tick for `AIRCRFTC` at
0.8 g, 7.1 for `DROPZ`); the controller itself, its aim and its pitch are
unchanged; and a collision's vertical push on a living class 8 craft is held
to the controller's 300 units a tick (`craft_climb::hold_pushes`), where the
solver had thrown a fighter 50 m in one. `MERCS_CRAFT_CLIMB=update` keeps
300 a tick and the push as the solver makes it.

## AI throttle and steering

The AI movement path derives a normalized throttle base from current target
distance `d` and preferred distance `p`:

```text
if d < p:        base = 0
if p <= d <= 2p: base = 0.0125
if d > 2p:       base = 0.015625

if raw_class == 2 or raw_class == 8:
    base = 0.015625
```

Thus classes 2 and 8 do not stop merely because the ordinary range branch
would return zero. Subsequent shared modifiers still apply. Absolute yaw
command above 45 reduces throttle from `0.015625` using
`abs(yaw) / 1.5 / 65536`, with a `0.0015625` floor. Heat above 65 halves the
result. Values then below `0.0015625` become zero. This logic was already
implemented in `mercs-sim::ai`; the present pass confirms that its
`mobility_class` argument is the raw BWD `GP` class.

Normal yaw retains the separately recovered raw-class rule: classes 2 and 8
use a 180-degree envelope, while all other classes use 90 degrees. Class 5 has
no special altitude, yaw, throttle, or collision branch in the full static
sweep.

## Class 4 reverse coupling

The installed maps identify input-object byte `+0x30` as
`REVERSE_DIRECTION`. The shared control update classifies the ramped normalized
throttle only while it is strictly greater than `0.016113281`:

```text
excess = max(throttle_current - 0.015625, 0)

excess < 0.00390625  -> throttle band 1
excess < 0.01171875  -> throttle band 2
otherwise            -> throttle band 3, reverse state 1
```

If the previous band is 2, a proposed band 3 is held at 2. Active
`REVERSE_DIRECTION` sets reverse state 2. Raw class 4 alone copies that reverse
state to actor movement mode. The already recovered speed path treats movement
mode 2 by reversing and halving the nonzero drive command.

At or below `0.016113281`, the helper sets throttle band to 0 and reverse state
to -1, but does not replace movement mode. This strict boundary and retention
are preserved in the compatibility kernel.

**Where it runs.** The control update calls the helper at `0x1003AA98` on every
update: when the lifecycle state is not `2`, `0x1003A585` jumps past the command
block straight to the call, so it is gated on neither power nor piloting. The
helper reads the throttle ramp's current value (`movement->[0x4C]`), and the
drive reads the same field at `0x1003AFAB` with nothing stepping the ramp in
between, then halves and negates a nonzero command while `actor->[0x84] == 2`
(`0x1003AFF2`). Later in the same update a chassis whose lifecycle state is not
`2` has its band cleared and `+0x88` set to `-1` by `0x10028A5A`
(`0x1003B2E0`); the mode is left alone.

A proposed band 3 is held at 2 whenever the previous band is 2, and a throttle
opening from rest passes band 2 on its way up, so a class 4 chassis at full
throttle sits in band 2 with reverse state 1.

## Presentation and collision

The common active-actor pre-update has one raw movement-class presentation
exception. Classes 2 and 8 enter a wrapper whose class-2 body is empty in this
build. Class 8 transforms model-local points `(0, 0, -1000)` and
`(0, 0, -1300)` into world space and submits the resulting segment to a
presentation helper. Its exact visual primitive remains unnamed; line/trail is
the bounded description.

Classes 1, 2, 4, 5, and 8 retain the same physical collision solver and retry
path. No raw checks for classes 4 or 5 occur in the shared physical callback,
and no class-specific branch for these movement classes was found in the
solver. Separate collider-type and damage-location exceptions still exist and
must not be conflated with BWD `GP` movement class.

## Height

### What is read

- **The support test subtracts field 0.** The physical update forms
  `candidate_y - [+0xE00] - support` (`0x10039594`), snaps a body below its
  support to `support + [+0xE00]` (`0x1003971B`), and the HUD's altitude is
  `y - [+0xE00]` (`0x10069CED`). So an actor resting on the ground has its
  origin field 0 over the support.
- **The support query is asked at the candidate**, the origin (`0x10039200`),
  and answers only within `±1,000` of that height, falling back to the plane at
  `0.0` (`crate::support`).
- **The class rules run after the snap** (`0x10039801`) and the result is
  installed as the origin at `0x1003985B`.
- **The class 8 throttle** is the input object's `+8`, the same raw axis the
  control update scales into the throttle target at `0x1003AA34`, `0` to
  `1/64`. Each update the snap lifts the origin to field 0 over the support and
  the controller takes `t * field_0 / 2` off it, at most 300 an update, so a
  class 8 actor cruises between half of field 0 (full throttle) and all of it
  (idle).
- **The model node follows the origin.** The physical update writes the
  position into the translation of the actor's model node `actor->[0x40]`
  every update (`0x100398E0`–`0x10039901`, through `0x1005A79B`), after the
  constructor has added field 0 to it (`0x1003839E`, through `0x1005A7CA`).

### What is inferred, and why

**That node is the chassis's root placement, so the root is drawn at the
origin.** The alternative, that the whole chassis frame hangs off it, would draw
every Mech field 0 above its feet. The archive agrees with the inference
throughout:

| Chassis | Field 0 | Root authored at | Drawn |
| --- | ---: | ---: | --- |
| every `TANK*`, `SUBA`, `SUBB` | = root | | on its support |
| 55 of 67 Mechs | = root | | on its support |
| `ATLAS`, `HIGHLAND` and ten more Mechs | 818, 902 | 759, 801 | within about 100 units of it |
| `AIRCRFTB`, `AIRCRFTX`–`Z` (class 5) | 10,000 | 104 | hovering 10,000 up |
| `AIRCRFTA` (class 5) | 10,000 | 10,000 | hovering 10,000 up |
| `AIRCRFTE`–`H` (class 5) | 4,500–9,000 | 10,000 | hovering at field 0 |
| `STUKA`, `CHIPPEWA`, `SHILONE` (class 2) | 4,500 | 101–124 | 4,500 above the world's zero |
| `AIRCRFTQ` (class 2) | 195,000 | 268 | 195,000 |

Every helicopter then hovers at its own field 0 whatever height its root is
authored at, and `buz1scn1`'s `AIRCRFTQ` fighters fly 9,000 units over a player
standing on a plateau at 185,904. A reading that drew the chassis frame at the
origin less field 0 would leave `AIRCRFTB` on the ground beside a hovering
`AIRCRFTA` and put `buz1scn1`'s fighters under the plateau.

## The two aim nodes

The shared physical update ends by posing two nodes, and they are the same pair
the class 3 family poses: the chassis's first two `THNG` registrations, which
the constructor takes from the registration cursor (`0x10070DBD`) into
`+0xD90` and `+0xD94`.

```text
pitch = tilt_current / 2                                /* 0x1003A1D0 */
0x1003A1DF  if [+0xD94]:
                ray   = 0x1006DDD8(actor)          /* from node actor->[0x44] */
                point = 0x10051A46(ray, actor->[0xA0])
                d     = point - world position of [+0xD94]
                angle = -asin(d.y / 0x100461FE(d)) * 57.29578 - pitch
                0x1005AACC([+0xD94], angle, 0, 0, 0)
0x1003A36E  if [+0xD90]:
                actor->[0x68] = +0xE40 & 0x2000 ? pitch : 0
                actor->[0x6C] = pan_current
                actor->[0x70] = 0
                0x1005AACC([+0xD90], [0x68], [0x6C], [0x70], 1)
```

`0x100461FE` takes the absolute value of each component first, the shape of
an approximate magnitude. While the fall flag `+0xE42 & 4` is set,
`0x1003A202` subtracts from the tilt, for the length of the ray build, the
first of three values `0x1005A70F` reads from the node at `actor->[0x44]`, and
puts the tilt back after. `0x1005AACC` passes its angles to `0x10031EC9` and
installs the result on the node through `0x1005A8A7`.

So **the torso articulation goes to the first `THNG` node for every class in
the family**, and the second node elevates towards a point on the aim ray. The
ray (`0x1006DDD8`) starts at the world position of the node at `actor->[0x44]`
and is 150,000 units long; the point is `actor->[0xA0]` along it. No
register or immediate write to an actor's `+0xA0` is in `.text`: the one
immediate write, `11,703` at `0x10028F11`, is to a HUD layout record (its
callers pass the element globals from `0x1025F088`), and `0x1006EC9E` reads a
`+0xA0` of a record it converts to floats, whose owner is not identified.

**Found 2026-09-18, through the reticle ray: `+0xA0` is a ramp's current
value**, and its set-up read the same day. The actor record's initialiser
(`0x10015B3C`) builds two integer ramps with `0x100252C0(record, target,
current, seconds)`, which stores the clock as the last tick and
`ftol(seconds × 181)` as the period:

| Ramp | Last tick | Target | Current | Period |
| --- | --- | --- | --- | --- |
| `+0x98` | `+0x98` | `+0x9C` = 50,000 | **`+0xA0`** = 50,000 | `+0xA4` = 36 ticks (0.2 s) |
| `+0xA8` | `+0xA8` | `+0xAC` = 50,000 | `+0xB0` = 50,000 | `+0xB4` = 3,620 ticks (20 s) |

`0x10025312` steps one: `current += (target − current) × (clock − last) /
period` in 32-bit integers, landing on the target rather than passing it, then
`last = clock` — a first-order lag, not a linear ramp. The reticle ray
(`0x1006DC4A`) steps `+0xA8`, writes `+0xB0 = length > 2000 ? (int) length :
2000` on a hit on a node flagged `0x100` or `0x200` (an actor's, a registered
static's), sets `+0x9C = +0xB0` and steps `+0x98`. So **the second node aims at
a point 500 m out until the ray meets something, closes on that in a fifth of
a second, and drifts back out over twenty once the ray meets nothing that
counts**. The ray is cast for the local player every physical update
(`0x1003A1C8`) and for any other actor by the projectile creator, once it has
found the shot a pool entry (`0x1006C826`–`0x1006C838`); a miss by any caster
clears the player's reticle latch (`0x1006DD2A`).

**The second node on the archive, measured 2026-09-18**: on every Mech it is a
bare node **both arms hang off** (`TW1_LARM` and `TW1_RARM` on the Timber Wolf,
with the arm decals where a chassis has them), on `TANKA` the barrel, on
`TANKB` the node carrying both guns, on `TANKC`, `TANKE` and `TANKG` the turret
itself, and on the aircraft and hover families nothing that draws.
`corpus_vehicle_models::the_elevation_turns_the_arms_and_the_barrel_alone`
asserts it for the Timber Wolf and `TANKA`.

**And the torso takes the half tilt**: the shared family's constructor
`0x100380D0` sets `+0xE40 |= 0x2000` (`0x10038254`) after the spawner has
zeroed the word (`0x10051F76`, then `0x10052033`), so `+0x68 = pitch` and the
first node is pitched as this project draws it. With the node rotation's
angle positive nose-down, the second node's `−asin(…) − pitch` is
`torso_up − elevation_up`: the arms point at the aim point in the world. On
the torso's own line that is the torso's pitch plus a convergence of a few
hundredths of a degree at 500 m and up to 4.4° at the 2,000 floor (the Atlas,
whose arm node sits 170 units under its eye).

**Built** as `mercs_sim::aim_distance` (the two ramps on `MechState`, stepped
by `MissionRuntime::cast_reticle_ray` and, for an AI actor, after its shots
are created), `MissionRuntime::elevation_channel`, and
`mercs_assets::pose::elevation_channels`, which the client adds to every
actor's pose and the player's. **And the arms' muzzles**, 2026-09-18: the
original reads a muzzle off the posed tree, so a weapon under the second node
follows it; `FireOrigins::elevation_sections` names the origins that hang off
it (the same test an emplacement's tilt uses) and `offset_elevated` turns them
about the node by the channel before the torso carries them, for the player's
shots and every AI actor's. The shot's direction is the aim node's and does
not change.

**The topple arm, read 2026-09-18 and built the same day.** While
`+0xE42 & 4` is set (`0x1003A1F4`) — a fall under way, not yet down —
`0x1003A202` calls `0x1005A70F(node, &a, &b, &c)` on the aim node
`actor->[0x44]`, a decomposition of the node's world matrix at `+0x3C` into
three angles through `0x1003232A`, and takes the first off the tilt `+0x1C`
for the length of the ray build, putting it back at `0x1003A277`. It pairs
with the direction helper's own topple arm (`0x1006DE54`, `0x1006DEA5`):
standing, the helper builds its pitch from the tilt alone and ignores the
node's world pitch; toppling, it adds the node's world pitch to the tilt.
Around the second node's ray the two cancel, so **that ray goes out as if
the body were upright**, while the reticle ray cast just before it
(`0x1003A1C8`) and the shots keep the fall. Once the body is down the flag
is clear and the arms aim along the body as it lies.

This project composes the direction rather than reading a matrix, and
`MechState::aim_direction` turns the upright aim by the body's pitch
(`projectiles::body_pitched`), so it did count the fall for the elevation
too. `MechState::elevation_ray_direction` leaves it out while
`MechState::toppling`, and `MissionRuntime::elevation_channel` builds on it.
It lasts the second or two of a topple and touches only the arms'
elevation. *Inference*, not read: in the original's own terms the tilt
`+0x1C` and this project's scaled tilt are taken to be the same pitch, as
the rest of the aim already takes them.

What that means on the archive:

| Chassis | First node (torso articulation) | Second node (elevation) |
| --- | --- | --- |
| `TANKA` | `KA1TURRT` | `KA1BAREL`, off the turret |
| `TANKB` | `KB1TURRT` | an unnamed node carrying both guns, off the turret |
| `TANKC` | `KC1TURRT` | the same node |
| `TANKE` | an unnamed node | `KE1TURRT`, off it |

This project's name rule for a Mech's torso (`ChassisModel::torso_node`, the
ancestor of `_HEAD` or `WINSH` under the hips) picks the first `THNG` node on
62 of the 67 Mech chassis. It picks something else on `CICADA`, `DUMBFUCK`,
`PEGASUS`, `SAVANNA` and `VEHICLEI`, and on every other chassis it finds a hull
or nothing, which is asserted in `mercs-assets/tests/integration/corpus_vehicle_models.rs`.

## Where this project stands

**Every authored class is built**: `actor_mechs` builds all 572 spawns. Classes
2, 4, 5 and 8 run through `MechState` as a Mech does, with these differences.

- **Class 4's reverse is its movement mode.** `MechState::{throttle_band,
  movement_mode}` carry `+0x8C` and `+0x84`, written by
  `movement::classic_class4_state` ahead of the drive from the ramped
  throttle it drives on. A Mech keeps reversing on `REVERSE_DIRECTION` as
  before, standing in for its gait.
- **Their aim turns the first `THNG` node.** `MechState::turns_about_mount` is
  true for every class but 1; the client poses the walk cycle with
  `pose::mount_torso_channels`, and hit boxes and muzzles turn about
  `ChassisModel::mount_pivot`, as an emplacement's do. On a tank the pitch is
  applied on that node too, so the pivot is exact.
- **Their position is their model's frame.** A Mech's position is its feet, the
  original's origin less field 0. A vehicle's
  (`MechState::is_shared_family_vehicle`) is the origin less its root's
  authored height, so the model is drawn from its position with no lift and
  what reads the position (aim points through the measured volume, hit boxes,
  muzzles) finds the model where it is drawn. `ChassisSpec::rest_height`, field
  0 less the root's height and set by `measure_actors`, is how far that frame
  rests over its support: the ground test and the snap use it, the support
  query is asked at the origin, and the swept query's clearance is the root's
  height.
- **Class 2** holds its origin at field 0 after the snap; **class 8** passes the
  origin through `movement::classic_class8_vertical_step` with the raw throttle
  axis, which also slews `MechState::pitch_degrees`, and since `RULE` version
  63 (R13) the step it hands back is held to the craft's climb rate
  (`MechState::craft_climb`, above).
- **A fighter waiting in the air circles** (R13, `RULE` version 63, a
  departure in both presets; `mercs_sim::craft_patrol`): a raw class 2 or 8
  craft smaller than a DropShip (collision radius under 2,000) that stands in
  a waiting state flies 200 m round where it stood until it is sent, its AI
  untouched; both builds leave it standing still. Under the columns' value
  (`CraftPatrol::Aerodynes`) a waiting **aerodyne DropShip** (`DROPA`,
  `DROPZ`, named by `mercs_assets::dropships`) circles too, on
  `craft_patrol::radius_for` its speed, where `craft_patrol::circle_clear`
  finds its collision radius clear of the scenery all round, and leaves the
  circle the tick it is sent; an ovaloid DropShip is only ever a structure
  or a path task's. **And a fighter only where its ring is clear** (R18,
  63's patrol byte's value 3, `CraftPatrol::Clear`, both columns from
  `RULE` version 70): a waiting fighter's ring is looked at once, at the
  points `circle_clear` reads; a fighter lower than the highest top under
  it in the band it flies in and its own size (`craft_patrol::band_floor`)
  climbs straight up at its climb rate first, then circles held no lower.
  Every `AIRCRFTC` waits on the ground, so out2's, wol2's and big1's lift
  7.5 to 19 m in 1 to 3 s before they circle, and dow2's to 62 m over the
  crashed DropShip (`V_1DROPX`, 55 m) its ring crosses. See
  [ADR 0098](../decisions/0098-the-fighters-smoke-from-their-engines-and-their-ring-clear-of-the-ground.md).
  **And it climbs out along its ring** (R18b, 63's patrol byte's value 4,
  `CraftPatrol::ClimbOut`, both columns from `RULE` version 73): it reaches
  that floor climbing along its ring at its climb rate, held no lower than
  that climb (`Circle::planned`), straight up first only as far as the
  climbing ring from there clears everything under it by its own size
  (`craft_patrol::climb_out_lift`); a craft a path task holds over its ring
  raises its floor over that craft (`craft_patrol::held_top`: big1's
  DropShip over fighter 5, to 646 m). out2's, wol2's and big1's fighter 3
  leave the ground at once; dow2's climbs 54 m straight up, then out. See
  ADR 0098's section 3.

The class-1 checks the runtime already carried keep a vehicle out of the leg
hobble, the topple and the unstick (`actor_class == 1`), and its kill line is
the vehicle's or the aircraft's. `mercs-app/tests/integration/tanks.rs` flies `bet2scn1`,
whose LBTs and allied tank wake, drive, turn their turrets, fire and destroy
each other. `mercs-app/tests/integration/aircraft.rs` flies `buz1scn1`, whose class 2
fighters hold 195,000 and strafe the player to death, and `out2scn1`, whose
class 8 fighters settle between half and all of field 0 over the ground and
attack. Several scenes park their vehicle groups until a script releases them,
as they do Mechs.

**Their destruction is a Mech's**, read 2026-09-18 for the owner's question
about vehicles. Nothing in the death path branches on the class but the
computer's kill line (`0x10036370`, the table at `0x1003653D`): no chassis
names a wreck model (the `SC…` and `VC…` placements a scan finds are the
Stormcrow's and `VEHICLEC`'s own parts), and the `VC…` wrecks in the archive
are scenery vehicles' destroyed forms, the statics' path. So a tank, a turret
or an aircraft dies as a Mech does:

- **its sections throw their tagged parts**: a tank's treads are tagged as
  legs, its turret as the head or a torso and its barrel as an arm, so a
  tread shot off flies and stops the tank (the first leg loss holds only for
  class 1), and the centre torso's loss throws the hull and everything still
  on it;
  **An aircraft's engines are its legs**: the first one lost leaves it no
  throttle, and its class's vertical rule holds it where it stopped, alive,
  in both builds. Under Enhanced a fighter or a helicopter then falls and is
  destroyed where it lands (`RULE` 153, ADR 0325, `mercs_sim::engine_loss`).
  No part of the model hangs off those sections, so no direct hit reaches
  them on a fighter or a helicopter: splash does;
- **its model drops to its second detail level** (`0x1001E9DF(slot, 1)`;
  [damage resolution](damage-resolution.md), *Full-unit destruction*);
- **what is left standing burns**, and **comes apart whole when run into**,
  or, for a wreck still in the air, when it meets something or lands hard
  ([actor collision](actor-collision.md), *A wreck in the sweep*). An
  emplacement is run into and never moves.

**A vehicle's weapons are a Mech's too, and its parts do not carry
them** (round nine's vehicle-hits, 2026-11-06; the owner's report that
bet4's SRM Carriers fire weapons that have been destroyed). A weapon is
disabled only by a critical on its own section's assignment, by that
section's component sweep, or by the death; the firing path asks nothing
else (the slot state alone, `0x1006C56D` the muzzle's null test). The
census (`mercs-app` `vehicle_hits::what_each_actor_is_to_the_damage_path`)
for bet4scn1:

| Actor | Weapons and their sections | Parts a direct hit meets | Muzzles |
| --- | --- | --- | --- |
| SRM Carrier (`tankc`, `srm00std`) | SRM 6 LA, SRM 6 RA, machine gun HD | body CT, turret RA, treads LL and RL | all four authored (LT, RT, LA, RA) under the turret |
| Armored Scout (`tankb`, `lbt00std`) | small laser RT, medium laser LA, SRM 4 LT | body, wheels and turret CT, windshield HD, guns LA and RA | LA and RA, each under its gun |
| Rebel SAM (`samsite`, class 3) | LRM 15 LT, LRM 15 RT | rack and body CT, wheels LL and RL | LT and RT under the rack |

So when the carrier's turret comes off (its right arm emptied) the right
SRM 6 goes with it, and in both builds the left SRM 6 fires on from the
turret's muzzle; a direct hit can never reach the left arm or the head,
only a splash (a share of 1.0 and 0.5) or the death. The original's
surviving weapon fires from where its muzzle node was when the turret
came off: the thrower unlinks a muzzle node and keeps its world matrix
(`0x1005AFF2`), so its shots leave a fixed point in the world. **The
carrier's machine gun never fires in the original**: the carrier authors
no head muzzle, a weapon's muzzle is its own location's `POFO` node with
no fallback (the eight-entry array at `+0xD98`, written only at
`0x100723EC`), and the fire slot returns at a null muzzle (`0x1006C573`)
before any shot, sound or heat, so the gun only recycles (read
2026-11-06, round nine's vehicle-muzzles; this paragraph first had it
firing on).

**This project, in both presets** (`RULE` 95's second byte, ADR 0167, the
owner's word of 2026-11-06): **a weapon whose muzzle hangs under a thrown
part is destroyed with it**, as a weapon in a lost section is, so the
carrier loses both SRM 6 with its turret. Before 95 (and under
`MERCS_THROWN_MUZZLES=fire`) the left SRM 6 fires on from the turret's
place on the moving vehicle, not the original's fixed point. Over the
shell catalogue's chassis and every chassis the scenes spawn
(`vehicle_hits::every_chassis_muzzle_against_the_throws_that_carry_it`, 88
chassis, 621 fire origins) the carrier's LT, RT and LA origins are the only
ones an arm's or a leg's throw carries that is not their own location's,
so no Mech changes. **Not the original's either**: this project fires the
carrier's machine gun from the stand-in muzzle height on the centre line
(`muzzle_origin`'s fallback for a location with no authored origin), where
the original never fires it; asked of the owner, unbuilt. It is one of 39
such weapons on 14 AI loadouts, confirmed from the archive's records and
both builds: [weapons without a muzzle](weapons-without-a-muzzle.md). The scout's right gun (tagged RA) carries no weapon; its
small laser and SRM 4 sit in the side torsos, which a body hit reaches
through the dispatcher's torso draw (see [damage
resolution](damage-resolution.md), *Dispatcher input and locations*).
Over the 108 mission scenes' 90 distinct AI loadouts
(`vehicle_hits::every_spawned_weapon_against_the_parts_that_carry_it`), the
carrier is the only one whose muzzle another section throws while it
lives, and 39 of the 414 weapons sit in a section no part is tagged to (a
part tagged to the centre torso counted as reaching all three torsos):
those only a splash or the death disables.

**Not the original's**:

- ~~**A Mech is still posed by the name rule**~~ **Turned by the first `THNG`
  node since 2026-09-18**, at the owner's word: `ChassisModel::torso_node`
  prefers the registration and keeps the name rule for a model with none.
  `CICADA`'s registration is its root, so its legs turn with its body.
- **A Mech stands on its lowest animated foot**, where the original rests its
  origin field 0 over the support and draws its root there. Measured
  2026-09-18, field 0 less the root's authored height is nonzero on twelve
  Mechs: `HIGHLAND` +101, `ATLAS` +59, `DUMBFUCK` +50, `WARHAWK` +8,
  `GARGOYLE` +3 (the root below field 0), and `JENNER` −61, `TIMBRWLF` −53,
  `DIREWOLF` −45, `HELLBRGR` −41, `SUMMONER` −6, `VICTOR` −3, `NOVA` −2.
  **Left as it is, deliberately**: the grounding was flown and accepted on the
  `WARHAWK` and `HELLBRGR`, and what cancels the walk cycle's root bias in the
  original is not read — the foot pass `0x10039B70` is the topple's alone
  (`+0xE42 & 4`), so it cannot be. Until that is read, drawing the root at
  field 0 would trade an accepted picture for an unread one.
- **A Mech's support query is asked at its feet**, not at its origin. Both lie
  within the band of the ground under a standing Mech.
- **Class 8's trail** is built: `0x10009214` is not a line primitive but the
  missile trail's own shed (`0x1004DCC4`), run from the AI pre-update's tail
  (`0x10009068`) for an AI-controlled actor outside state 12, from the model's
  `(0, 0, −1000)` along the vector to `(0, 0, −1300)`. **Corrected by R18**
  (wave 5; the owner's Q8 of stage 11, "the smoke stream ... is currently
  coming from the nose of the fighters"): this said the original's model
  faces `−Z` and shed the cloud ahead of the root along the heading, at the
  nose. Both builds carry the two points through the model node's world
  matrix (16-bit `0x1005AFCD`, `+0x3C`, then the affine point transform
  `0x10031730`; 8-bit `0x10005D40`, the integers `−1000` and `−1300`, through
  `0x10043C80` and `0x10023A20`), the matrix the model is drawn by, and the
  models are authored nose at `+Z`: `AIRCRFTC`'s pointed nose reaches
  `z = +1233`, its swept wings, twin fins and engine block lie from `−700`
  to `−1289` (the integration test
  `flying_craft::the_fighters_smoke_leaves_from_behind_their_engines`). So
  the smoke leaves from behind the engines, as `CraftTrail::Engines` sheds
  it (`RULE` version 70, a placeholder, both presets); `CraftTrail::Nose`
  is the misread, which every recording made before replays. See
  [ADR 0098](../decisions/0098-the-fighters-smoke-from-their-engines-and-their-ring-clear-of-the-ground.md).
- **The HUD's damage panes** draw a Mech's eight sections for every class.
- **Not flown**: no vehicle behaviour has been compared against the reference
  game.

## Reimplementation consequence

`mercs-sim::movement` now exposes literal raw-class vertical selection, the
class-8 vertical/pitch step, and the class-4 reverse-state coupling. The
existing `mercs-sim::ai` throttle helper retains the class-2/8 override.
Classic mode should preserve raw IDs and ordered `f32` operations. A modern
type taxonomy can be layered on imported metadata, but it must not replace
these IDs until every heterogeneous authored exception has an explicit
compatibility mapping.
