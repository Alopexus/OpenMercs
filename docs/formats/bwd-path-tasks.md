# BWD path tables and path tasks

Status: **the `PTBL` loader, the type 5 task's text grammar, its object and path
bindings, its handler's three messages, the clock it runs on, its segment
choice and repeat modes, its six filters and the heading table are confirmed
statically and reproduced (`mercs_sim::path_motion`).** How a moving object
looks in the original has not been compared against a capture.

## Source identity

- Simulation module: `mercsw.dll`, SHA-256
  `0E3D7CCCB004EB7DC9FF8F6E9935AE1A9A71DEE3A69E52DBFD1CF42543662376`
- Archive: `MW2.PRJ`, SHA-256
  `1F4410C0B80F5AB62BFF64F1919B44E9123D8822365C4E77FD0D10A7FA178985`
- Evidence type: `static` analysis of the module above, a read-only scan of the
  archive's `PTBL` and `TSK\0` chunks, and Rust tests over synthetic fixtures
  (`mercs_formats::path_task`)
- Read 2026-09-16, when the owner reported that `tra2scn1`'s airfield had no
  fighters on it.

Chunk offsets are relative to the start of the complete chunk, eight-byte header
included.

## `PTBL`, the path table

| Chunk offset | Type | Meaning |
| ---: | --- | --- |
| `+0x00` | `char[4]` | `PTBL` |
| `+0x04` | `u32` | complete chunk size |
| `+0x08` | `char[64]` | the path's name, NUL-terminated |
| `+0x48` | `i32[7]` × n | the points, `n = (size − 0x48) / 0x1C` |

Each point is `x, y, z, a0, a1, a2, duration`. The loader `0x1006FD5B`
appends the path to one global table (`0x102675E0`, `0x744` bytes an entry,
count at `0x100A62E4`) and **refuses** it, returning without adding it, when the
table already holds 64 paths or the chunk has more than 64 points. It copies the
name with `strncpy(…, 64)` and converts the first six fields of every point with
`fild`, so a stored `41800` is `41800.0` and a stored `90` is `90.0` degrees.
The duration stays an integer: the task divides by it with `fidiv`.

## `TSK\0` type 5, the path task

The task's text (offset 6 of the payload, see
[BWD audio records](bwd-audio-records.md) for the shared header) is
`"<object>;<mode>,<rotate>,<path>"`, and the handler at `0x1000EB08` reads it
like this:

- `strchr(text, ';')` splits it. Text with no `;` gets no path and so no task.
- `sscanf(rest, "%[^,],%[^,],%[^,]")` reads the three fields.
- **The mode** is compared with `_stricmp`: `loop` sets task `+0x18 = 0`,
  `repeat` sets `1`, and anything else sets `2`. The shipped tasks spell that
  `oneshot`, a word the module never compares against.
- **`rotate`**, again `_stricmp`, sets `+0x14`.
- **The path** is the first entry of the table whose name `_stricmp`-matches.
  The task keeps a pointer to it (`+0x08`), so a path must be loaded before the
  task that names it.
- **The object** is `atoi(object)`, rebased by the namespace in force
  (`0x1007076A`) and found as a node (`0x1005E7FB`, `0x1005E8D2`). So it is the
  **authored instance key** of a placement in the task's own resource.

## The handler and its messages

The type 5 handler is `0x1000E89E`, the sixth entry of the task-type table at
`0x100A1130` (types 0 to 5: `0x1000E170`, `0x1000DF2A`, `0x1000E3D0`,
`0x1000D2C0` for animation, `0x1000E68F` for sound, `0x1000E89E`). Its arguments
are `(message, text, clock, interval)`, and it switches on the message:

| Message | Arm | What it does |
| ---: | --- | --- |
| `0` | `0x1000EB01` | **create**: allocates `0x88` bytes, parses the text as above, seeds the filters, sums the durations, finds the node. Answers 0 only when the allocation or the node fails. |
| `1` | `0x1000EE7F` | **tick**, below |
| `-1` | `0x1000E8DE` | **re-arm**: the clock restarts (`+0x0C = clock`), the filters are seeded again and the durations summed again |

Any other message, including the `2` the list's removal `0x1006810A` sends,
answers 1 and does nothing.

## Who ticks it, and on what clock

The world loader's `TSK\0` arm (`0x10072EAB`) reads the type at `+0x08`, the
interval at `+0x0A` and the text at `+0x0E`, and attaches the task to the named
object's own list (`0x1005F138`, the object table `0x100B87C0` `+0x78`), or to
the global list `0x100AEA40` when no object resolves. Attaching
(`0x1006805A`) calls the create message with the clock at that moment and
removes the task at once if it answers 0.

The runner `0x10068235` walks a list once a main-loop iteration: when the clock
has reached a task's due time it sets the next due time to `clock + interval`,
calls the tick with `(1, 0, clock, interval)`, and **removes the task when the
tick answers 0**. The clock is `[0x100A663C]`, the mission clock at 181 ticks a
second (animation). Every shipped type 5
task authors an interval of `0`, so it ticks every iteration, and the global and
per-object lists run straight after the clock update (`0x10047311`,
`0x10047370`) and before the actor passes. So **durations are mission ticks**:
`27300` is 150.8 seconds and `364` is two.

The per-object walk skips an object whose flag word carries `0x800`, the bit a
destroyed static's standing node takes (`0x1005F301`). **A moving object that is
destroyed stops where it died.**

## What a tick does

The task record: `+0x00` node record, `+0x04` node (refetched each tick through
`0x1000466D`), `+0x08` path, `+0x0C` start clock, `+0x10` total duration (every
point's, the last one's included), `+0x14` rotate, `+0x18` mode, `+0x1C`/`+0x2C`/
`+0x3C` the position filters and `+0x4C`/`+0x60`/`+0x74` the angle filters.

1. **Nothing to do** on a missing node, a missing path, or a path of fewer than
   two points: the tick answers 0 and the task is removed.
2. **The segment.** With `elapsed = clock − start`, it walks the points summing
   durations and stops at the first `i` whose cumulative sum reaches `elapsed`
   (`elapsed ≤ sum`), or runs off the end with `i = count`.
3. **The end of the path**, when `i ≥ count − 1`:
   - `oneshot` answers 0 (`0x1000EFC6`), so the task ends once `elapsed` passes
     the sum of every duration but the last. The last point's own duration is
     never used, and the object keeps the pose it last set.
   - `repeat` restarts: `i = 0`, `elapsed = 0`, `start = clock`, and all six
     filters are seeded again (`0x1000EFDA`). It too never runs the last
     point's segment.
   - `loop` only acts past the whole path (`i = count`): `i = 0`,
     `elapsed −= total`, `start = clock − elapsed` (`0x1000F110`). Inside the
     last point's own duration, `i = count − 1` and the segment runs from the
     last point **back to the first**.
4. **The position.** `next` is point `i + 1`, or point 0 when `i` is the last.
   The fraction is `fild(elapsed − segment start) / fidiv(duration)`, stored as
   a float, and each axis's target is `current + (next − current) · fraction`.
   Each of the three filters is stepped and read (`0x100253ED`) and the three
   results go to `0x1005A79B(node, x, y, z)`, the local position.
5. **The angles are not interpolated.** The targets are point `i`'s own
   `a0, a1, a2`. With `rotate`, `a1 += 0x10045FD8(dx, dz)` and
   `a0 −= asin(dy / 65536) · 57.29577951308232`, from the segment's deltas.
   Each target is unwrapped against its filter's current value — the current is
   rewritten as `target − fmod(target − current, 360)` — the filters are stepped
   (`0x10025512`) and the three results go to `0x1005AACC(node, a0, a1, a2, 0)`,
   the same `Zxy` builder a placement's rotation goes through. `0x1005AF3D`
   recomputes the subtree, so **children follow**.
6. The tick answers 1.

### The filters

Both kinds are the timestamped ramp `mercs-sim::movement::ClassicRamp`
documents: `{ stamp, target, current, duration }`, built by `0x10025396` with
`duration = gain · 181.0` (`[0x100872C0]`). The task's gain is `0.3`, so
**54.3 ticks**. A step moves `current` by `(clock − stamp) · (target − current)
/ duration` and snaps onto the target when that step would reach it. It is a
first-order lag: a moving object trails its interpolated point by about 54
ticks of travel, and a turn is most of the way round in a third of a second
and within a thousandth of a degree in about six.

The angle filters (`0x100254B2`, `0x10025512`) carry a period, `360`, at
`+0x10`, and differ from the linear step in three places: the difference is
taken with `fmod` and folded into `(−180, 180]`, there is **no** epsilon snap
before the step, and the result is taken with `fmod` again.

The create message seeds the position filters **at point 0** and the angle
filters **at zero**, all stamped with the creation clock. So the first tick
sets the object at point 0 unturned, and it turns onto the path's angles
from there.

### The heading, `0x10045FD8`

`atan2(dx, dz)` in degrees, through a table. `0x10045E50` fills
`0x101FF900[i] = atan(i / 512) · 57.29577957855229` for `i < 512` and sets
entry 512 to `45`. The function answers:

- `45` when `|dx|` and `|dz|` are both under `1e-7` (`[0x10088110]`);
- `180` or `0` when only `|dx|` is, by the sign of `dz`;
- `−90` or `90` when only `|dz|` is, by the sign of `dx`;
- otherwise, with both made positive, `45` when they agree within `1e-7`,
  `table[_ftol(dx/dz · 512 + 0.5)]` when `dx < dz`, and
  `90 − table[_ftol(dz/dx · 512 + 0.5)]` when not; then `180 − h` for a
  negative `dz` and `−h` for a negative `dx`.

**So a `rotate` task on a path of no length turns its object 45 degrees past the
angle the path authors.**

### A climb steeper than the divisor

`asin` is only defined up to 1, so a `rotate` segment that climbs more than
65,536 units makes `a0` not a number. The x87's NaN is the negative
*indefinite*, and both ramps test the sign bit before they compare, so the
filter snaps onto the NaN and snaps off it again on the next finite target: the
pitch is garbage for that segment only. One shipped `rotate` path does this,
`droper` in `spa2are3`, `spa2scn1`'s "Mercenary Carrier", which climbs 95,000
units a segment.

**What the original draws with that matrix, read as far as the module goes
(2026-09-18).** Only the rotation is not a number: the path position is
finite, and the node transform `0x10004ACC` writes the node's world position
to `+0x34`, which is what the node cull `0x1006AD7B` reads as the sphere's
centre with `+0x40` its radius. So the cull passes the carrier as it would any
node, and its faces reach the device with every corner not a number. What a
rasteriser does with those is the device's, outside the module; no triangle
with a NaN corner has a coverage a clip test can accept, so the likeliest
picture is the carrier missing for that one segment. This project does not
draw it (`MovingPlacement::unposed`), which is that picture; the owner may
remember whether the carrier blinks out on `spa2scn1`.

**He did (stage 6, 2026-10-19): "after it reaches it's final cube, it
disappears".** Corrected in both presets (wave 5's G8, `RULE` version 38,
`PathRepairs::Corrected`): a `rotate` segment whose climb is steeper than
the divisor is pitched by the segment's own angle, `atan2(dy, hypot(dx,
dz))` (`path_motion::aimed_angles_under`), 9.9 degrees for droper's 95,000
over 546,500; every other segment keeps the original's `asin`. The carrier
is posed through ticks 7,826 to 9,646 and flies its path out. A recording
made before version 38 keeps the not-a-number pitch. See ADR 0060.

**And it climbs away level, at its own cruise** (wave 5's G9, `RULE`
version 43, `Spa2Repairs::Corrected`, both presets; the owner after his
stage 7 flight: "tilting to a very strange angle and then flying off at an
impossible speed"). `droper` authors `(90, 180, 0)` on point 6, the point
its steep climb starts from, so `atan2`'s 9.9 degrees left the carrier
pitched 80.1, on its tail, and the segment's authored 305 units a tick (552
m/s), then the last leg's 2,198, took it from a hover. **The 8-bit build
flies it level**: its tick passes `dy << 13` (`0x1000A305`) to its table
`asin`, `0x1002070D`, which answers 90 degrees (`0x5A0000`) for an argument
of `0x20000000` (a sine of one) or more (`0x10020748`), so its pitch is 90
less 90; only the 16-bit build's float `asin` goes not a number. Now, the
8-bit build's rule recovered, a climb steeper than the divisor is pitched by
`asin` of its sine clamped to one (`path_motion::SteepClimb::Clamped`, ahead
of `atan2`): level. And the segments after the carrier's last hold
are flown no faster than its fastest leg between the cages
(`path_motion::departure_plan`, `PathMotion::cruise_departure`, named by
`mercs_app::spa2_cages::CARRIER`): 39.7 units a tick, 13,984 ticks for the
climb and 10,084 for the last leg, on the authored route; the fly-on goes on
at that speed. The last leg's authored about-face happens 5.5 km out, past
spa2's far. See ADR 0065.

### spa2's cages

`spa2are5` places three cages, each a `BOXY` plate (#3, #5, #7; kind 0, a
5 m square whose top holds a Mech up) with a 25 by 23 by 16 m `BOXY` hung off
it (#4, #6, #8; kind -1, drawn only). Each plate carries a one-shot,
`"enter1"` to `"enter3"`: it holds at its Nav Beta point, y 205,000, until
the carrier arrives over it, then rises to y 600,000 in 910 ticks (2,730,
4,550 and 6,734 to 3,640, 5,460 and 7,644). `spa2scn1`'s three Merc Mechs
(groups 1 to 3, crab, flashman and clint) spawn on the plates, 52 m over the
ice (the deck's top, 199,776). Both builds draw the cages black, by their
face tasks ([the face tasks](../behavior/face-tasks.md)).

**The drop is a frame-step effect in both builds.** The physical update
keeps a support only within 1,000 of the query height (`0x100186B1`) and
snaps the origin to support plus field 0 (16-bit `0x10039594`-`0x10039745`,
8-bit `0x10029B62`-`0x10029C86`; field 0 is 504, 582 and 527 for the three),
so a plate keeps its Mech while it climbs less than about 1,500 to 1,580 in
one update. The plate's ramp, the first-order filter of 54.3 ticks, reaches
about 434 units a tick: an update of four ticks or more drops the Mech within
a frame or two of the rise. This project steps one tick, so before `RULE`
version 38 the plate carried its Mech up, and past the plate's last point the
fly-on carried it on: in the owner's flight 1792335497 the three rode to 6.8,
7.4 and 7.7 km over the ice, stepped off as their holds expired, fell for
7,000 to 7,700 ticks and died on landing, credited to the player.

**Corrected in both presets** (G8, `PathRepairs::Corrected`): each cage
(`mercs_app::spa2_cages::CAGES`) lets go from the first tick its pose climbs
above its first point. Its support is withdrawn
(`MovingPlacement::holds_up`, `MissionRuntime::carry_moving_support`) and
its colliders leave the swept world query (`MissionRuntime::
released_scenery`), which would otherwise plant the Mech on the rising
plate's top, since the segment starts inside it. Over the archive
(`spa2_paths`, the player at his spawn) the three leave their plates at
ticks 2,732, 4,552 and 6,736 and land on the ice 591 ticks later, whole; no
other moving support changes.

### An object held before it moves, and buz1's DropShip

Every task starts when the world loads, so a path that opens with segments
of no length holds its object at point 0, drawn, until its first segment
that goes somewhere. **Neither build hides it**: the tick (16-bit
`0x1000EE7F`; the 8-bit build's type 5 handler is `0x10009FC0`, entry 5 of
its task table at `0x10083190`) writes the node's position, angles and
subtree every tick (`0x1005A79B`, `0x1005AACC`, `0x1005AF3D`; 8-bit
`0x10043610`, `0x100438A0`, `0x10043BD0`) and touches no visibility bit.
The census (`path_task_holds`, wave 5's G11, every mission scene, point 0
in the runtime frame, the support under it) finds 19 of the 87 tasks
holding before they move:

| Scene | Object | Path | Over its ground | Holds |
| --- | --- | --- | ---: | ---: |
| `big1scn1` | `BIG1ARE2` #1 | `dship1` | 500 m | 30,940 ticks (171 s) |
| `buz1scn1` | `BUZ1ARE3` to `ARE7` #2 | `launch2` to `launch6` | 1 m (on their pads) | 30 to 151 s, 30 s apart |
| `buz1scn1` | `BUZ1ARE8` #1 | `dropship1` | 801 m | 32,760 ticks (181 s) |
| `mcc1scn1` | `MCC1ARE6` #1 | `ds` | 0 | 1,820 ticks (10 s) |
| `mcc4scn1`, `mcc7scn1` | `MCC4ARE4` #1 | `ds` | 63 m | 72,800 ticks (402 s) |
| `med1scn1` | `MED1ARE2` to `ARE7` #1 | `truck1` to `truck6` | 0 | 1 to 121 s |
| `spa2scn1` | `SPA2ARE5` #3, #5, #7 | `enter1` to `enter3` | 52 m | 15, 25 and 37 s (the cages) |

**buz1's DropShip is unseen until it moves, in both presets** (G11; the
owner's note after stage 8, "The dropship that lands at the end of the
mission on buz1scn1 is visible the whole time up high, lets have it be
invisible until it starts moving", and "Yes, classic too."): drawing only
(`mercs_app::held_craft`, the client's `held_craft`): its faces, original or
remade, and the target view's picture of it are left out until its pose
first leaves point 0, at tick 32,762 (`buz1_dropship`, since 2026-12-08 a row of
`the_held_dropships_hold_until_their_tasks_move_them`). Its static contact
carries no flag the player's target keys take, held or moving, so nothing
else changes; its colliders, support and path are untouched.
`MERCS_HELD_CRAFT=drawn` draws it from the start. The other holds are
listed for the owner; spa2's cages were already unseen (G9). See ADR 0070.

**So are big1's, mcc4's and mcc7's DropShips, in both presets** (wave 5's
G12; the owner's Q25 of stage 9, "Yes, both presets."): `BIG1ARE2` #1
(`dship1`, 500 m up, 30,940 ticks) and `MCC4ARE4` #1 (`ds`, 63 m up,
72,800 ticks; one resource, both scenes) join buz1's in
`mercs_app::held_craft::HELD`, the client's `held_craft` reading the table
and nothing else (`held_dropships`, the archive test: one held craft per
scene, each first moving at the end of its census hold, its statics taken
by the player's target keys on no tick). The holds on the ground (buz1's
fighters, mcc1's DropShip, med1's trucks) stay drawn. See ADR 0078.

## The archive's tasks

Taken by `corpus_path_tasks` in `mercs-assets`, over every resource:

- **87 type 5 tasks and 87 `PTBL` chunks.** Every task names a path its own
  resource authors, ahead of it, and a placement that exists.
- **4 run on stationary paths** — `tra2scn1`'s three fighters and `rec2are2`'s
  dropship — and **83 move** their objects. (An earlier count of 6 matched path
  names across resources; `aero1`, `dship1` and `truck1` each name several
  different paths.)
- **76 `oneshot` and 11 `loop`**, the eleven all `sol1scn1` and `sol4scn1` laser
  sweeps. No task repeats. Every task's interval is `0`.
- **9 sit in resources no mission scene loads** (`lut5are2`, `lut5are3`,
  `mcc7are4`), so 78 run in a mission.
- No path authors a duration of zero. Twelve `PTBL` chunks climb more than 65,536
  units in a segment, and one of them is a `rotate` task's (above).
- The objects are statics with hit points — cars, trucks, hover trucks,
  dropships, aerotechs, helicopters, harpoons — except for the lasers, the
  smoke, the explosion and `spa2are5`'s cruiser and boarding craft, which are
  scenery. Every one is an unparented placement (`attach −1`).

## Where this project stands

**Reproduced.** `mercs_sim::path_motion::PathMotion` is the handler, and
`MissionRuntime::step_path_tasks` ticks every task at the head of each step,
one tick a step, before anything aims, shoots or walks.

- **At load**, `mercs_assets::scene::resolve_closure` binds each task to its
  placement (`ResolvedResource::path_tasks`) and bakes the placement at the
  first point, turned to the angles the first tick aims it at
  (`scene::load_pose`). On a stationary path that is where the object settles,
  which is what the parked fighters have always done here.
- **Every tick**, the task's pose makes a local matrix `L(t)`, and the runtime
  carries the baked subtree by `S · L(t) · (S · L₀)⁻¹`
  (`MovingPlacement::carried`), with `S` the space the placement sits in. That
  transform moves the static contacts standing on the subtree — a static
  contact has no position of its own and is read off its node — and rebuilds the
  box, sphere and polygons of every collider built from it.
- **The client** draws the subtree's baked faces through the same transform
  (`Client::world_seen`), on both the software and the hardware paths.

What is not the original's, and why:

- **A moving object holds things up through a second layer.** The support
  surface is indexed once at load and leaves a moving placement out; every tick
  the runtime hands it each moving collider of a supporting kind where the task
  has carried it (`MissionRuntime::carry_moving_support`,
  `SupportSurface::set_moving`), a box's top or a terrain sheet's polygons, so
  a Mech stands on `dou1scn1`'s dropship. Nothing carries a Mech along with the
  deck horizontally: it is re-planted on the surface under it each tick, and
  the moving layer is walked whole rather than through the index. Twenty-three
  mission scenes have one.
- **A moving object is culled on its carried bounding sphere** and not through
  the grid gather, whose bodies are measured at load. The original registers a
  node in the cell its matrix is in, which for a moving node is where it is now;
  reproducing that needs the grid's cell size, which
  the runtime scene graph lists as
  open.
- **A pose that is not a number is not drawn**, and its colliders and contacts
  stay where the last finite pose left them. Since `RULE` version 38 the one
  shipped case, spa2's carrier, is pitched by `atan2` instead (above).
- **A one-shot that ends in flight flies on** (the divergences, *A one-shot
  that ends in flight flies on*). Its two tests, whether it stopped beyond
  the `VIEW` far from the player and whether it ended 20 m over the ground,
  place the end **in the runtime frame** since `RULE` version 38
  (`MovingPlacement::world_point`, G8). Before, they took the authored point
  with z not negated against the runtime player, which put spa2's JumpShip
  202,200 from a player 100,200 away and flew it off its harpoons. Over the
  archive's 76 one-shots, 32 qualify either way; from the player's spawn one
  decision moves, `bet4scn1`'s `BET4ARE2` #1 (`fly_on_census`).
- **A path flown through a terrain sheet is lifted over it** (`RULE` version
  109, [ADR 0220](../decisions/0220-a-flying-path-clears-the-terrain.md), both
  presets). The handler writes the path's point to the node with no ground
  query, so a path authored through a mountain is flown through it:
  `dou1scn1`'s carrier for half a minute, `dom1scn1`'s, `lut4scn1`'s first
  fighter. Under the rule each such path carries a lift, worked out once along
  its length from the terrain under its footprint (`mercs_sim::path_clearance`)
  and added to the carried transform (`MovingPlacement::lift`); the pose, the
  timing and the end are the handler's. The carrier's shadow sheet `S_1CRSDW`
  keeps the authored transform (`MovingPlacement::grounded`), so it stays on
  the floor.
- The wreck of a destroyed moving object appears where its destroyed form's own
  placement stands. For the shipped objects that is the stub at the block's
  authored spot, because the task moves the standing placement and not the
  stub, which is the original's.
