# Articulated controls and jump jets

Status: **control-axis ownership, feet-to-torso behavior, chassis-class yaw
rules, jump-fuel timing, and directional jump thrust confirmed**

## Source identity

- Simulation module: `mercsw.dll`
- SHA-256:
  `0E3D7CCCB004EB7DC9FF8F6E9935AE1A9A71DEE3A69E52DBFD1CF42543662376`
- Per-actor control update: preferred address `0x1003A449`
- Primary physical update: `0x1003880D`
- Mech construction: `0x1002F9E0`
- BWD dispatcher and chassis-class installation: `0x10070E92`
- BWD model-definition decoder: `0x100242A0`
- Evidence type: `static`, installed control-map correlation, full local BWD
  chassis corpus, independently written Rust edge-case tests

Addresses apply only to the exact module hash above. Original control maps and
BWD resources remain in ignored reference storage.

## Input object and ramp ownership

The installed control maps name the analog and digital actions consumed by the
simulation. The core input object begins with:

| Offset | Recovered action |
|---:|---|
| `+0x00` | torso tilt |
| `+0x04` | torso pan |
| `+0x08` | throttle |
| `+0x0C` | legs pan delta |
| `+0x10` | alternate legs-pan channel copied under mode gates |
| `+0x1D` | jump-jet enabled |
| `+0x1E` | jump left |
| `+0x1F` | jump right |
| `+0x20` | jump forward |
| `+0x21` | jump backward |

Five adjacent timestamped ramps at Mech-state offset `+0x04` now have exact
ownership:

| Ramp | Target/current state indices | Meaning |
|---:|---:|---|
| 0 | `2` / `3` | torso pan/yaw |
| 1 | `6` / `7` | torso tilt/pitch |
| 2 | `10` / `11` | signed chassis speed |
| 3 | `14` / `15` | leg/world yaw rate |
| 4 | `18` / `19` | normalized throttle |

The torso-pan target is clamped symmetrically to a per-chassis value. That
limit is not part of the `MEK` configuration. A chassis BWD's `MGDF` record is
decoded into seven actor values; its sixth integer is converted from 16.16
fixed point with `1 / 65536` and becomes the torso-pan limit in degrees.

**The chain is now decoded end to end.** `MGDF` does not hold the seven values
itself — it *names* the `MGEO` resource that does, and is the sole trigger of
that load. Reading it therefore takes two hops: `MGDF` name → `MGEO` record →
field 5. All 125 shipped chassis resolve, and the decoded limits are `0`, `15`,
`45`, `90` and `361` degrees, distributed as an angle limit would be — 82 of
125 at `90`, and every one of the eleven at `361` a turret. See
[MGEO model linkage records](../formats/mgeo.md) and
[BWD world construction](../formats/bwd-world-construction.md) for the layouts.

## Presentation joints

The actor heading is the leg/world yaw. Torso pan remains relative to it. The
physical update sends this articulation to the model:

```text
torso pitch = powered ? ramped torso tilt / 2 : 0
torso yaw   = ramped torso pan
torso roll  = 0
```

One model child receives those three values directly. A second child is an
aim-facing articulation: it derives a vertical angle to the current aim point,
compensates for torso pitch, and installs paired rotations. Its role as a
downstream target-facing joint is confirmed.

### Which child, and which way round

**The original's rule is now read, and it is not a name.** The physical update
sends the triple to the node at `+0xD90` (`0x1003A3E3`) and an elevation to the
node at `+0xD94` (`0x1003A365`), the chassis's first two `THNG` registrations.
The name rule below agrees with the first on 62 of the 67 Mech chassis. Since
2026-09-18 (`d1396b1e`, the owner's call) every class, a Mech too, is posed on
the first `THNG` node, `chassis_model::ChassisModel::torso_node`; the name rule
is kept as `named_torso_node`, for a model that registers none. See
[non-Mech movement classes](non-mech-movement-classes.md#the-two-aim-nodes).

**Identified, from the archive.** The name rule,
`chassis_model::ChassisModel::named_torso_node`, is the ancestor of the cockpit
that hangs directly off the hips — walk up from the `_HEAD` part, or from
`WINSH` on a chassis that has no head, and take the last node before the root.

**A second and unrelated identification agrees with it every time.** 37 of the
112 models that bind a walk cycle also bind a `Rotate(Y)` channel, and a torso
yaw is exactly what a walk cycle puts there — an upper body counter-rotating
against its own stride. On **all 37 the two pick the same node, with no
disagreements**. The structural rule then covers 68 more models carrying no yaw
track, and the 7 with neither are four tanks, `VEHICLEA`, `DUMBFUCK` and
`CICADA`, whose model root *is* its body: `CC1_HEAD` is node 1 with the legs
hanging off it, so it has no separate torso by name.

The first `THNG` registration, the node that turns, agrees with the walk cycle
on the same 37 and reaches six models the name rule does not (`CICADA`,
`DUMBFUCK`, `TANKA`, `TANKC`, `TANKE`, `TANKG`), leaving 74 with no yaw track
and `VEHICLEA` alone with neither. `CICADA`'s registration is its root: its legs
turn with its body, as in the original. Both censuses are asserted in the same
test.

The node owns the right things. On a Hellbringer it carries `HB1_HEAD`,
`HB1WINSH`, both decals and both arms, and no part of either leg — asserted for
four chassis in `mercs-assets/tests/integration/corpus_part_nodes.rs`.

**Both signs are settled against conventions this repository already carries**,
not against a flight:

- **Yaw is the pan, unnegated.** `Matrix4::rotation_y` is character for
  character the yaw `mercs-client` applies for an actor's heading, and a torso
  heading is the leg heading *plus* the pan, so one convention serves both.
- **Pitch is negated.** `camera::direction` builds `y = sin(pitch)`, so positive
  is *up*; `Matrix4::rotation_x` sends a point in front to `y = −sin(θ)·z`,
  which is down. The negation is what keeps the drawn torso and the cockpit view
  pointing the same way.
- **The chirality table's "kind 4, rotate Y: negate" does not apply**, and it
  invites the opposite, so it is worth stating: that row governs *authored
  samples*, which are in the authored basis. A torso pan is a simulation
  quantity already in the world's convention.

Yaw is applied before pitch, which composes as `R_y · R_x` — the pitch axis
follows the torso round rather than staying with the legs. The other order tips
the aim sideways as the torso comes off centre.

## Feet-to-torso action

Installed key maps identify discrete action `0x28` as `FEET_TO_TORSO`. It sets
a player-only transient flag; it is not an aircraft or movement-class mode.

While the torso-pan current value lies outside the strict interval `(-4, 4)`,
the update commands leg yaw at `-55` or `+55` degrees per legacy second toward
the torso. If the leg/world heading changed since the prior update, that
heading delta is subtracted from both torso-pan target and current values. This
keeps the torso approximately world-facing while the legs rotate underneath.
Heading comparison unwraps crossings between the `> 90` and `< -90` regions.

Once torso pan enters the strict dead band, the update zeroes leg-yaw target
and current, torso-pan target and current, and the input object's torso-pan
field. It then requests an input refresh and clears the transient action.
Values exactly `-4` and `+4` do not complete the action.

## Authored chassis classes and yaw envelopes

Every chassis BWD can contain a 12-byte `GP` record whose second `i16` selects
one of the engine's raw actor classes. This is distinct from the `GPS` spawn
record. A complete scan of `MW2.PRJ` found the table below, which
`mercs_formats::bwd::actor_class_records` reproduces exactly through a reader
written from the record layout rather than from this table:

| Raw class | Chassis records | Observed families |
|---:|---:|---|
| 1 | 67 | predominantly Mechs; also elemental and exceptional vehicle records |
| 2 | 24 | aerospace craft, vehicles, and one DropShip family |
| 3 | 13 | buildings, SAM sites, and turrets |
| 4 | 6 | tanks and a vehicle family |
| 5 | 13 | helicopters, submersibles, and related aircraft records |
| 8 | 2 | one aircraft and one DropShip family |

Classes 6 and 7 have dispatch-table entries but no authored `GP` record in the
local archive. Classes 1, 2, 4, 5, 6, and 8 share the primary movement/control
callbacks; classes 3 and 7 use alternate callback families.

Normal steering computes:

```text
speed_angle = signed_speed / 10000
speed_angle = min(speed_angle, 80) // no matching lower clamp observed
envelope = raw class 2 or 8 ? 180 : 90
yaw target = (legs_pan / 1024) * envelope
             * legacy_sine_lookup(speed_angle + 90)
```

`signed_speed` is the signed-speed ramp's **current**, not its target.

**The speed factor never fires on shipped data.** `legacy_sine_lookup` indexes a
table by a *truncated whole degree*, so the index leaves degree 90 only once
`signed_speed / 10000` reaches 1 — 10,000 units a tick, against a movement-5
chassis's full-throttle 8.24. The term is reproduced because it is recovered, but
it multiplies by exactly `1.0` for every speed the engine produces. See
[mech movement](mech-movement.md).

Active jump-command steering instead uses `(legs_pan / 1024) * 180` without
the speed factor. The classes with the wider normal envelope include aircraft,
but they are heterogeneous. Calling this branch a universal "air-control
mode" would be incorrect; compatibility code retains the raw class test.

## Jump capability and fuel

Mech construction interprets the serialized `MEK` jump value as follows:

| Jump value | Fuel sentinel/capacity | Rating | Acceleration |
|---:|---:|---:|---:|
| `0` | `-2` | `0` | `0` |
| negative | `-1` | `0` | `0` |
| positive | `1810` | authored value | `0.1184 * jump / movement` |

**The fuel field has a document of its own.** It is the boost charge at object
offset `0xDF4`, which only the jets use: MASC has no timer and never touches it
([MASC](masc-timing.md), corrected 2026-12-23). The
capacity, the sentinels, the recovery rate and the diagnostic paths are all
properties of that shared mechanism, which is specified in
[the shared boost timer](boost-timer.md). What is jump-specific is the
construction table above and the directional physics below.

The two negative values are distinct non-operational sentinels. A diagnostic
control can turn `-2` into capacity `1810`, rating `3`, and acceleration
`3.0 × gravity_magnitude`; it is deliberately excluded from ordinary capability
logic. That expression is a compiled `3.0f` multiplied by the **per-map gravity
global**, so it is `3 × 0.0296` only where the map's multiplier is one. This
resolves a caution recorded earlier in this document: the two quantities are the
same, and both are per-map.

**Whether shipped jump jets ever take the recovery arm is an open question.**
The project owner reports that spent fuel is not regained during a mission in
this edition, while other MechWarrior 2 and Mercenaries releases refill it
gradually. The recovery arm below is present in this build, so the static
reading and the observation disagree. See the open item in
[the shared boost timer](boost-timer.md), which names the discriminator. Do not
encode either behaviour as Classic until it is settled.

Nonnegative fuel recovers when jump is disabled or the actor lifecycle is not
active:

```text
fuel += trunc_toward_zero(delta_ticks / 4)
```

If fuel is already at or above `1810` at the start of a recovery update, it is
set to `1810`. The addition path does not post-clamp, so an unusually large
delta can overshoot for one update and is corrected on the next.

With jump enabled in the active lifecycle, the command is marked active, fuel
drains by raw delta ticks, and values below one clamp to zero. A player-only
diagnostic flag can bypass drain. The control-update flag can remain active at
zero fuel, but physical thrust additionally requires `fuel > 0`.

## Directional jump physics

**The whole of this section is inside the jump block**, which the three guards at
`0x10038bbf`, `0x10038bcf` and `0x10038bdf` — a non-zero jump input byte, a
positive charge, and movement mode `2` — each branch straight past. A Mech that is
not thrusting keeps the seed the update opened with, which is the negated gravity
magnitude and nothing else.

That is worth stating as a rule rather than leaving implicit, because the
correction below is proportional to `gravity - thrust`: running it with a zero
thrust gives `+gravity * 3620 * v / divisor`, which **exactly cancels gravity at
the climb ceiling and exceeds it above**. A reimplementation that evaluates this
expression for a Mech whose jets have just cut out has one that coasts upward for
ever, and nothing else in the game makes a Mech rise without thrust, so the shape
of the expression hides it.

Active physical thrust begins with the gravity magnitude and the authored jump
acceleration. Rising vertical velocity adds:

```text
((gravity_magnitude - jump_acceleration) * 3620 * velocity_y) / climb_divisor
```

**The divisor is authored per map and is not the `100000` this document spelled
inline.** It is `PLNT +0x28`, stored unscaled into the global at `0x10099fe8`
whenever the field is positive, and every one of the sixty-eight shipped records
authors a positive value — fifty-seven of them `50,000`. See
[BWD environment and planet records](../formats/bwd-environment-records.md).

**This is a terminal climb rather than a nudge.** The correction opposes the
thrust in proportion to the climb rate, so the net vertical acceleration reaches
zero at

```text
terminal climb = climb_divisor / 3620      units a tick
```

in which neither the chassis nor the gravity appears. A heavier Mech takes longer
to reach the ceiling and does not pass it; a low-gravity world does not raise it.
On the fifty-seven maps authoring `50,000` that is 13.81 units a tick, and a full
1,810-tick charge from a standstill reaches about 260 metres.

**`gravity_magnitude` is a per-map authored quantity, not the constant this
document previously spelled inline.** It is `stored / 65536 * 0.0296`, evaluated
in that order in `f32`, from a `16.16` multiplier in the world's planet record.
The multiplier is exactly one — giving the `0.0296` written here before — in only
21 of the 68 shipped maps; the other six observed values range from 0.3 to 1.2.
This narrowing applies to the vertical-acceleration expressions in this section.
The `0.0296` appearing in the diagnostic-sentinel row above is **not** claimed to
be the same quantity: whether that path scales gravity or a separate jump
constant has not been traced, and it is left as written rather than narrowed on
an assumption. See
[BWD environment and planet records](../formats/bwd-environment-records.md) and
[Primary Mech movement](mech-movement.md).

This matters more here than it looks. Jump-jet behaviour depends on the
*difference* between jump acceleration and gravity, so a map with a 0.3
multiplier does not merely fall slower — it changes which authored jump ratings
produce net lift at all.

The ordinary vertical acceleration is therefore that correction plus jump
acceleration minus gravity. Directional controls are considered only when the
legs-pan input is exactly zero. They have fixed priority rather than combining:

```text
left > right > forward > backward
```

Using the heading-derived horizontal forward basis `(forward_x, forward_z)`:

| Direction | X thrust | Z thrust |
|---|---:|---:|
| left | `-forward_z * jump_acceleration` | `forward_x * jump_acceleration` |
| right | `forward_z * jump_acceleration` | `-forward_x * jump_acceleration` |
| forward | `forward_x * jump_acceleration` | `forward_z * jump_acceleration` |
| backward | `-forward_x * jump_acceleration` | `-forward_z * jump_acceleration` |

Selecting any direction makes the thrust horizontal-only. While rising,
vertical acceleration becomes gravity alone; otherwise it becomes zero.

The same branch applies a horizontal speed correction. Its speed estimate is:

```text
max(abs(vx), abs(vy), abs(vz))
    + (sum of the other two absolute components) / 4
```

With `capacity = movement_capacity * 0.015625 * 2.5`, non-negligible speed,
capacity, and jump acceleration produce:

```text
capacity2 = capacity * capacity
denominator = capacity2 - (3 * capacity) / 4
quadratic = (jump_acceleration - (jump_acceleration / capacity) / 3)
            / denominator
linear = (jump_acceleration - quadratic * capacity2) / capacity
drag = -((quadratic * speed + linear) * speed)
drag_x = drag * velocity_x / speed
drag_z = drag * velocity_z / speed
```

There is no corresponding vertical drag term in this path.

The drag cancels the thrust exactly at `speed = capacity`: that is a jet's
top speed in plan, units a tick, which R15's cheap jump test below reads.

## An AI jump kept out of a narrow gap (this project, both presets)

Neither build asks where an AI's jet carries it: the manoeuvre layer's
jump arms latch a directional jet toward the target (manoeuvre 5's
`0x10064D0F`, 9's, 11's) and the branch above pushes the actor that way.
This project refuses a directional jet whose landing would put the actor
in a corridor narrower than its turn width (its diameter and a metre each
side), latching no jet (straight up) where that lands clear, else the
opposite jet (`mercs_sim::jump_landing`, `Rules::jump_landing`):

- **R12's forecast** (`RULE` 62, ADR 0086 section 8): the flight stepped by
  the actor's own movement update for up to three seconds, where its body
  first meets a building's face, or touches down. About 365 to 465
  movement steps a write in a city. Every recording made at 62 to 65, and
  `MERCS_AI_JUMP=exact`.
- **R15's probe** (`RULE` 66, a value of 62's byte, both columns; the
  owner: "The math can be crude, as long as it gets the job done"): the
  landing read off a straight line, the velocity in plan plus the jet's top
  speed (above) on its heading, carried two seconds; one ray along it at
  the body's height to the first face, where it comes down at the face's
  foot. No step at all, about 150 to 200 ray-box tests a write. Over the
  corpus and the owner's three stage 11 bet3 flights it latches every jet
  the forecast does; in his stage 10 flight it holds the Panther straight
  up at #30's corner, where the forecast let it in. See
  [ADR 0093](../decisions/0093-a-cheap-jump-test-and-bet2s-tank-on-its-way.md)
  (a placeholder).

## Reimplementation consequence

`mercs-sim::mech` composes these rules into the player Mech: the leg-yaw ramp
target carries the whole steering expression — envelope and speed factor, or the
wider jump envelope without it — rather than a normalised command scaled
afterwards, because ramp 3 holds degrees per legacy second. Torso pan is clamped
to the chassis limit on the **target** only, so a wind-down from outside the
limit still runs in. Feet-to-torso is a latched transient overriding both the
leg-yaw command and the torso pan.

One modelling decision has no counterpart in the original. It zeroes its own
input object's torso-pan field on completion and requests a refresh; this kernel
does not own the input object, since intent arrives per tick from a caller, so
it reports `torso_pan_reset_requested` for that one tick instead. Without it the
next tick re-commands the pan the action just wound out.

The speed factor's `sin(angle + 90)` uses the portable sine (ADR 0317). The original reads
a legacy table and the two are **not** claimed bit-compatible, which is why
`classic_ground_yaw_target` still takes the factor as an argument: an exact
table substitutes at one call site without the rule changing shape.

**The presentation half is now joined up.** `classic_torso_articulation` was
computed every tick and read by the camera alone, so a pilot could swing the
view ninety degrees while the drawn Mech stared straight ahead — in the chase
view the torso never moved at all. `mercs_assets::pose::torso_channels` turns
the triple into pose channels and `mercs-client` applies them to the player and
to every AI actor, which carry the same ramps.

`mercs-sim::movement` now exposes the confirmed raw-class yaw envelopes,
model-angle conversion, torso articulation, feet-to-torso transition, jump
capability formula, fuel update, approximate magnitude, directional priority,
and jump acceleration. The normal yaw helper accepts the legacy sine lookup's
result as an input so a future exact lookup-table implementation can be
injected without pretending the portable sine function is bit-compatible.

Modern controls can allow combinations and analog jump vectoring as an
Enhanced option. Classic mode should preserve exact-zero legs-pan gating,
direction priority, horizontal-only directional thrust, strict dead bands,
ordered `f32` operations, and the raw class 2/8 exception.

The remaining class-specific vertical, AI throttle, reverse-mode, and
presentation branches are documented in
[Non-Mech movement classes](non-mech-movement-classes.md).
