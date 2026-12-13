# Actor collision: the sweep, the response, and the manoeuvre it ends

Status: the actor-versus-actor sweep, its response and the collision counter are
recovered and reproduced; the eligibility gate is recovered and **deliberately
not reproduced**, for a reason recorded below. The solver's other two questions
are now recovered too — the second is **dead on shipped data** and the third,
the swept query, is implemented and **running**.

## Source identity

- Simulation module: `mercsw.dll`
- SHA-256:
  `0E3D7CCCB004EB7DC9FF8F6E9935AE1A9A71DEE3A69E52DBFD1CF42543662376`
- Physical update, which owns the pipeline: `0x1003880D`
- Collision solver: `0x10034470`
- Actor-versus-actor sweep: `0x10034973`
- World sphere sweep, dead on shipped data: `0x10034DBC`
- Swept segment query: `0x10018CEC`, and the segment helpers `0x100517C0`
  (build), `0x100518EE` (length), `0x1005190E` (normalise), `0x10051A46`
  (set length)
- Support query the ground test calls: `0x100186B1`
- The wreck scatter, on contact with a lifecycle-`4` actor: `0x1003551A`
- Approximate vector magnitude: `0x100461FE`
- Manoeuvre 8, the charge: `0x10063A3F`
- Forced manoeuvre 10: `0x10065453`, called from `0x1006273F` and `0x10062B53`
- Evidence type: `static`, plus a full-archive measurement of the authored
  collision radius and a three-scene dynamic measurement of the result

Addresses apply only to the exact module hash above.

## The pipeline

The physical update produces a displacement and a candidate endpoint, then calls
the solver, which asks three questions in order and stops at the first that
answers:

| | Question | Against | Status |
| ---: | --- | --- | --- |
| 1 | `0x10034973` — sphere at the endpoint | every other actor | reproduced |
| 2 | `0x10034DBC` — sphere at the endpoint | objects of node kind `6` | **dead on shipped data** |
| 3 | `0x10018CEC` — swept segment along the path | the collider set a shot uses | reproduced |

**Question 2 can never register a hit on shipped data.** It walks the object list
testing `node->[0x24] == 6` and the archive authors **no kind-6 placements at
all** — 0 of 18,903, measured in `mercs_app::world` — so the whole of what is
ordinarily called "world collision" is question 3. Its arithmetic is otherwise
the actor sweep's: sphere against `node->[0x40] + actor radius`, centre at
`+0x34`, separation to exactly touching. One detail is worth recording because it
is not the actor sweep's: its push speed is `-|v| / 2` compared against `1.0` and
floored there, and since the value is negated it is **always** below the floor,
so a kind-6 contact would push at exactly one unit however fast the actor was
going.

**The solver runs twice per update.** `0x10039004` is the primary pass. If it
collides, the caller recomputes the remaining displacement from the clipped
endpoint and calls again at `0x100390B0`. Two details of the retry are rules
rather than mechanics:

- the collision counter is read at `0x10039071` and written back unchanged at
  `0x1003915B`, so an update that collides **counts once** however many passes
  it took to resolve;
- if the retry also collides, `0x100390F2` multiplies each velocity component by
  `2.0`. A mover still stuck after being separated once is thrown twice as hard.

The partner handle at actor `+0x7C` is cleared at the top of every update, at
`0x10038FA2`, before anything reads it.

## Who runs it, and why this project runs it for everybody

`0x1003450A` gates the whole solver:

```text
is_player = (actor->[0x04] == player_actor_index)
if !is_player && movement->[0xDD4] != 2 && movement->[0xDD4] != 4:
    movement->[0xDD8] = 0
    return 0                      /* no test of any kind */
```

`+0xDD4` is the actor movement mode. Taken at face value, and given this
project's conclusion that [a Mech's movement mode is never
`2`](mech-movement.md), the sweep would be the player's alone.

**That conclusion is already recorded as unsafe by the document that reaches
it.** `mech-movement.md` says "a Mech never does" and then, two sections later,
that the project owner confirms a Mech visibly reverses in the original — which
needs the same mode — and concludes: "the trace is incomplete: there is a path
to a negative signed speed that this reading did not find."

Actor collision is a **second observation constraining the same unknown**, from
a different direction. The owner reports that AI Mechs collide with one another
and cannot intersect. Neither mechanism that could deliver that without mode `2`
survives inspection:

- **not the avoidance pass.** Its per-hit dismissal at `0x10064806` takes one
  argument, the collider record, and tests node kind, normal `Y` and category —
  there is no target in it, so an actor's probes really do treat every other
  actor as an obstacle. But states 1, 9 and 10 run no avoidance pass at all, and
  the interpenetration measured on `dou1scn1` was between two actors both in
  state 10.
- **not manoeuvre 8's abandon condition** at `0x10063A7B`, which reads the
  collision counter off the AI actor's own movement object and would be dead
  code under a gate that never lets an AI actor set it.

So `mercs_sim` runs the sweep for every actor. **That is a labelled inference
from two observations, not a recovered store**, and it is the same open thread as
reverse.

## The collision radius is `MGEO` field 6

`+0xE1C` on the movement object, and the archive authors it per chassis.

**The identification is an offset run anchored at both ends.** The debug console
at `0x1007222E` registers seven consecutive pointers into a live movement object
— `+0xE00`, `+0xE04`, `+0xE08`, `+0xE0C`, `+0xE10`, `+0xE14`, `+0xE1C` — one per
`MGEO` field in order. Field 5 lands on `+0xE14`, independently known as the
torso-pan limit, so the run is pinned rather than counted from one end. Note the
gap: `+0xE18` is not in the run.

**The corpus is the corroboration.** For a Mech the field tracks that chassis's
own symmetric extent in field 0 and sits just under it:

| Chassis | Field 0 | Field 6 |
| --- | ---: | ---: |
| `ATLAS` | 818 | 810 |
| `ANIHILAT` | 760 | 750 |
| `AWESOME` | 740 | 730 |
| `CATAPULT` | 654 | 640 |
| `ASSASSIN` | 522 | 510 |
| `BODYARMR` | 130 | 125 |

All 125 chassis author a whole number. Exactly one authors zero and it is a
class-3 stationary. Of the 67 class-1 records, 63 fall between 440 and 890 —
against the 442 to 560 half-extents this project measures off the models for the
projectile sweep — and the remaining four are the battle-armour records the class
shares with Mechs.

The other reader of the same field is `0x1006493B`, which offsets a lateral point
by it. It is a radius, and the sweep compares a distance against the **sum** of
two of them.

## The sweep

`0x10034973(mover, &x, &y, &z, &out_actor)`, walking the actor table in its own
order. `x`, `y` and `z` arrive holding the candidate endpoint and may be written
back.

A candidate is skipped when it is the mover itself, has no movement object,
carries the removal flag `+0xE40 & 0x100` that `0x1003551A` sets on a mode-`4`
object, or carries `+0x14 & 0x4000` on the actor. Skipping continues the walk; it
does not end it.

### A wreck in the sweep is run through and scattered

Both arms below test the candidate's `+0xDD4` against `4` after their own reach
test and before any resolution (`0x10034A31`, `0x10034C54`), and a `4` takes a
third path that is neither: `0x1003551A` is called, **no hit is registered**,
and the sweep **returns** — so the mover passes straight through, and no later
actor in the table is tested on that pass. `+0xDD4` is the lifecycle word, and
`4` is destroyed: this is a wreck that has not yet come apart.

**`0x1003551A`, the scatter**, read 2026-09-18. It calls `0x10014E39(obj->[0x40],
0x1001F411, 0x3E7)` — the subtree throw from the `GP\0\0`'s top node, key 0 —
sets the removal flag `+0xE40 |= 0x0100`, and plays `0xA9` `KICKCHNK` at the
wreck (`0x100355CB`). The throw is the per-node throw of
effect records, *A thrown part*, with a section argument
that is not zero: every tagged node not of category `0x70` flies on a debris
mover with sixteen hit points and the ten-second life, and every other node —
the top node, the muzzle markers, the untagged decals — is finished at once.
So **the whole model comes apart and nothing of the wreck is left standing**;
the lifecycle arm's fire burns on at its position. `0x1001F411` is the
callback a thrown node's finish runs: it releases that node's entry in the
`0x48`-stride model pool at `0x10250FA0` (`+0x46 = 1`). It does not run at the
throw; this document once said it "activates" the entry.

The removal flag takes the wreck out of every later sweep (`0x100349E9`), out
of the splash sweep (`0x10012BAC`), and ends its physical update
(`0x10038861`).

**Three callers, every one gated on the lifecycle being `4`:** the two sweep
arms above, when another actor runs into the wreck; and the wreck's own
physical update, which runs only while the wreck is in the air (it returns at
once for a supported wreck, `0x1003884D`). There, the wreck comes apart when
its own solver answers — an actor or the world (`0x10039161`–`0x10039171`) —
and when it lands below the touchdown's `−5.38` a tick (`0x10039673`–
`0x10039683`), in place of the touchdown, its sound and its damage.

**The project owner describes the behaviour from play**: a destroyed Mech that
has not already blown apart into chunks can be run through by the player or by an
AI Mech, and doing so scatters its parts as if it had exploded. That is this arm.

**Built** 2026-09-18: `collision::classic_actor_sweep_outcome` (`ActorSweep::
Scattered`), `MissionRuntime::scatter_wreck`, `MechState::scattered` and
`scatter_pending`, `ChassisModel::scatter_throws`, and the client's scatter
lists. A wreck on the ground runs no solver of its own. Key 1 is walked as key
0's child: the loader creates a model-state part whose parent does not resolve
under the actor's top node (`0x1001E758`, `0x1001ECCB`), so the whole visible
model hangs from key 0.

**Two arms, differing in what they test rather than in what they do.**

The **ordinary arm** is a strict comparison:

```text
distance = approximate_magnitude(candidate - other.position)
collides if distance < mover.radius + other.radius
```

The **mutual-resolution arm** fires when `other->[0x7C] == mover_index` and
`other`'s table index is lower than the mover's, and it performs **no distance
test at all**. The earlier actor resolved the pair on its own pass and recorded
this one; this is the later actor taking the same resolution from the other side.
By then the pair is exactly touching, so a distance test would find nothing and
the second actor would never be separated.

Both arms then resolve identically:

```text
offset  = candidate - other.position
length  = approximate_magnitude(offset)
normal  = length > 1e-7 ? offset / length : (0, 0, 1)
endpoint = other.position + normal * (mover.radius + other.radius)

speed   = approximate_magnitude(mover.velocity - other.velocity)
push    = normal * max(speed / 2, 1)
mover.velocity = push
```

Four things in that are easy to get wrong:

- **the substitute normal is `+Z`, not zero.** Two actors at one point have no
  recoverable direction; a zero normal would leave them coincident and publish a
  contact normal the damage resolver bands as a side hit.
- **the endpoint is measured from the other actor**, not backed off along the
  path, so the resolution does not depend on how deep the candidate had reached.
- **the push replaces the velocity.** `+0xE28` is where the physical update keeps
  its working velocity between updates — loaded at `0x10038912`, published to
  `+0xE34` at `0x10038F4E` for the sweep and the impact entry to read, and
  written back at `0x100398BC` — and the sweep stores straight over it. A
  collision does not deflect a Mech; it stops it dead and throws it back out.
- **the push has a floor of `1.0` and the damage gate does not.** Two actors that
  meet at a standstill are separated and take nothing.

The normal is published into the three globals `0x100A66FC`, `0x100A6700` and
`0x100A6704`. That is one writer with several readers: the
[contact-location resolver](collision-damage.md) bands `0x100A6700` for a head or
leg hit, and the avoidance pass's walkable-surface test reads the same address.

### The magnitude is not a length

`0x100461FE` takes the absolute value of each component, sorts them, and returns
`(max * 4 + mid + min) / 4` — the `4.0` is `0x10088130`. Exact on an axis and
**low** off one: `1.25` against `1.4142` on the unit square's diagonal, `1.5`
against `1.7321` on the cube's, so up to about thirteen per cent under.

Both consequences are observable. It gates the impact damage, so an oblique
collision does less damage than its true speed would give and one just over the
`2.0` threshold may register nothing. And it measures the separation, which makes
the collision radius slightly **anisotropic** — two actors approaching along a
diagonal read as nearer than they are and touch sooner.

## Question 3: the swept segment

This is what stops a Mech at a wall, and it is a different shape from the actor
sweep. That one tests where the actor *ended up*; this tests the **path** it
took, so an actor moving fast enough to clear an obstacle in one update is still
stopped by it.

```text
if |dx| <= 1e-7 and |dy| <= 1e-7 and |dz| <= 1e-7:
    return counter != 0 ? ++counter : 0       /* standing still keeps a contact */

seg       = segment(old_position, candidate_position)
extension = field_0 * |seg.direction.y| + field_6 * (1 - |seg.direction.y|)
seg.length += extension
if not query(seg, &collider):  return 0

++counter
if the published normal is all zeroes:
    normal = normalise(segment(collider.centre, seg.endpoint))

deflected      = direction - 2(normal · direction) normal
actor.velocity = deflected * -approximate_magnitude(velocity) / 4
seg.length    -= extension
leftover       = original_length - seg.length
endpoint       = seg.endpoint + deflected * leftover / 4
```

Four things in that are easy to get wrong.

**The extension blends two authored extents.** `field_6` is the collision radius
already recovered above; `field_0` is the other end of the same `MGEO` record and
this is where it is named — see below. Neither is used alone.

**The normal can be absent.** A segment that begins *inside* a volume has no
entry face, and the slab test publishes zeroes. The original tests all three
components against zero and builds a direction from the collider's centre to the
contact point instead, so an actor already inside something is pushed out away
from its middle.

**The response is a reflection, not a separation.** An actor contact pushes
straight out along the line between two actors; a world contact mirrors the
travel about the face, which is what lets a Mech slide along a wall rather than
stop dead against it. The velocity it leaves is a **quarter** of the incoming
approximate speed, reversed — `0x10087EC0` — which is the response
[mech movement](mech-movement.md) already recorded without saying which query it
belonged to.

**The endpoint is not the contact.** The actor is backed off by its own extent
and then slid along the deflection by a quarter of whatever travel was left, so a
glancing contact carries the rest of the step along the obstacle. The clip is not
floored: a contact closer than the actor's own extent gives a negative length,
and `0x10051A46` writes `endpoint = origin + direction * length` with no clamp,
putting the endpoint behind where the actor started.

### `MGEO` field 0 is the ground clearance

The physical update forms, at `0x10039200`:

```text
support        = 0x100186B1(candidate_x, y, candidate_z)
feet_above_ground = candidate_y - actor->[0xE00] - support
```

`+0xE00` is `MGEO` field 0, from the same seven-pointer console run that pins the
collision radius. Subtracting it from an actor's `Y` and comparing against the
support height makes it **the height of the actor's origin above its feet**, and
field 2 being its exact negation in every shipped record makes the pair a
symmetric body range. `ATLAS` authors 818 against a collision radius of 810.

**This project puts an actor's origin at its feet**, so its clearance is zero and
the expression collapses to `position.y - support`. That is a frame difference
rather than a missing quantity, and it is load-bearing for question 3: run in
this project's frame the segment is coplanar with the ground plate an actor
stands on, and the slab test reports the actor as inside it on every update.

### The ground is not an obstacle

`0x10039370`, and without it every actor is in contact on every update.

```text
if normal.y > 0.7071 and -10000 < feet_above_ground < 1000:
    counter = 0            /* not "ignore" — actively clear */
```

Both edges are exclusive. The lower one stops a Mech that has fallen a long way
through the world from having its landing quietly cancelled; the upper is what
lets it step **up** onto something a little higher rather than being stopped by
it. And the rule clears the counter rather than skipping the contact, so standing
on the ground actively cancels a contact that another test had recorded.

### A step of nothing is its own arm

`0x1003464b`, ahead of the sweep and after the eligibility gate. The test is per
component against `1e-7` rather than on the length:

```text
if |dx| < 1e-7 and |dy| < 1e-7 and |dz| < 1e-7:
    if counter != 0:  counter += 1;  return counter    /* 0x10034657 */
    else:             return 0                          /* 0x1003467a */
```

**An actor that has not moved keeps the contact it already had.** It is not swept
— there is no direction to extend a segment along — but the standing contact is
re-counted rather than cleared, so a Mech held against a wall that comes to a
complete stop still reaches the forced unstick. Clearing here would take the
counter away from exactly the actor that needs it.

**This arm is only reachable once gravity stops moving a resting actor.** With
the vertical suppression at `0x10038e7c` absent, every actor's step has a tick of
gravity in it and no step is ever exactly zero — which is how a reimplementation
can carry the wrong rule here for a long time without seeing it.
See [mech movement](mech-movement.md).

## The counter, and its lifecycle

`+0xDD8` on the movement object is a **consecutive**-collision counter, not a
cumulative one. The solver's tail at `0x1003494A` clears it on any pass that
finds nothing, and returns it, so the solver's result *is* the counter.

It is incremented once per colliding pass, and cleared:

- at spawn, `0x10038240`;
- when the eligibility gate declines, `0x1003452B`;
- when a pass finds nothing, `0x10034953`;
- by the physical update's upward-contact arm at `0x10039370`, when the contact
  normal's `Y` exceeds `0.7071` and a height difference lies between `-10,000`
  and `1,000`. That is a step-up rather than a collision. It belongs to the world
  half of the solver and is **not** reproduced here.

`0x10008407` reads the counter and the partner handle, for an object not
under AI control, and when the partner's group is opposing calls
`0x1000B392`, which returns immediately unless the actor is the player's or
the session is networked. **Corrected 2026-10-24 (R19): it is a gameplay
path, not only a log.** Past its debug line (`"%6ld : %2d Mech %2d has
attacked mech %2d"`, printed only when the mark is new) it writes the
player's `+0x17A` to the partner and his `+0x176` to 3, `attack`: both
builds' **attacker mark**, which is what the reactive acquisition of an
asleep or busy actor reads. Bumping into an enemy counts as attacking it.
See [AI targeting and navigation](ai-targeting-and-navigation.md#what-puts-the-player-in-attack).

## What a collision does to the manoeuvre layer

**Manoeuvre 8 is the charge**: `0x10063A3F` aims with the yaw rule and stores
`1/64`, the axis maximum, into the drive's throttle field with no reference to
the target's distance. Its last act is to read the collision counter and return
it, so the arm abandons itself on contact. Short of that, only its own
ten-to-twenty-second deadline ends it.

`0x10065453` is the shared test:

```text
if movement->[0xDD8] == 0:                     return 0
if actor->[0x4C]->byte[0x30] == 1:             return 0   /* already reversing */
if actor->[0x1EA] != 0:                        return 0
if (i16)actor->[0x1C4] == 10:                  return 0   /* already unsticking */
return 1
```

It is called from two places, both of which first test the actor's raw class
against `1` — so **only a Mech is unstuck this way**:

- `0x1006273F`, in the update, which ends whatever arm is running;
- `0x10062B53`, inside the draw, which replaces the drawn arm with `10`
  outright. That matters: 10 does not have to be reachable from whatever ran
  last, and the arm that most often ran last is the charge, whose successor list
  does not contain 10.

`+0x1C4` is the running manoeuvre. `+0x1EA` is cleared by the initialiser at
`0x10062DD7` for every arm and set to `1` by four of them — **4, 5, 9 and 11**,
read off the initialiser's jump table at `0x10063139`. Two are the jump-jet arms
and one zeroes both drive controls before it starts, so what they share is that
they are driving themselves through something; both readers of the field use it
to decline to interfere. The binary gives no better name than that.

**Abandonment and selection are separate updates.** `0x10062293` sends an actor
with no running manoeuvre straight to the selector and everything else to its
arm, so an arm that abandons returns without selecting and the next update
draws. Manoeuvre 10 is therefore forced only when a collision is *still* standing
on the update after the one that ended the last arm.

## Reimplementation consequence

`mercs_sim::collision` holds the sweep, the response and the counter;
`MissionRuntime::step_collisions` runs it for every actor in table order, once
every actor has integrated. `mercs_sim::manoeuvre::collision_forces_unstick`
holds the shared test.

Three divergences, all labelled in the code:

- **the eligibility gate is not reproduced**, for the reason argued above;
- **the mode-`4` arm is not reproduced**, so a destroyed Mech is solid where
  the original lets one actor run through it and scatter it;
- **the reversing guard is passed `false`**, because the condition is the drive
  control's `REVERSE_DIRECTION` byte and nothing copies that state into a Mech's
  drive on the recovered rules. It is the same gap that leaves a Mech unable to
  reverse, and when that path is found this becomes the actor's own state.

### Why question 3 was switched off, and what turned it on

The rule was recovered and unit-tested long before it could be run. What was
unsettled was **what it should be tested against**, and then, once that was
settled, **which point in the update it should be asked about**.

This project sweeps against the boxes of node kinds `0` and `1`, which is the set
a *shot* stops on — and kind `0` is also the set the support query stands an
actor **on**, so it contains the ground. Sweeping an actor against the ground it
is standing on produced a contact on almost every update, and both ways out were
measured:

- **the original's arithmetic at face value**: a stationary player on `lut4scn1`
  reached a displacement of `1e17` and then `inf` within one soak, and the
  mission it had been winning flipped to a loss. The mechanism is a feedback loop
  rather than one bad value — the recovered normal is normalised with the
  approximate magnitude, which is not a true length, so a "unit" normal can be
  fifteen per cent long and the reflection amplifies by roughly `|N|²` each
  bounce. **The original normalises the same way**, at `0x1005190E`, so this is
  its own arithmetic meeting a contact rate it never sees;
- **flooring the clip at zero**, which the original does not do: the divergence
  went, the mission was restored, and `bet3scn1` was left with 53,137
  update-pairs of unbroken contact and actors permanently stuck against
  buildings.

Neither was the original, and in the end neither was about the arithmetic at all.

**First, the candidate set.** The open question was whether an actor collides
with the same node kinds a shot stops on. It does: this query reaches the
collider dispatch at `0x10018EE2` through `0x10018CEC`, which is the very
function the projectile collider uses. Shots, probes and actors share one
decision about what is solid, and there is no separate actor collider set.
See the collider dispatch table.
Kinds `2` and `7` went in, and chasing the rest found **four faults in the
collider itself**, three of them older than this query and costing the projectile
collider and the avoidance probe as much: a segment starting inside a box
reported no face where the original always reports one; the entry/exit interval
was tested once where the original tests it again after clamping; a box returned
a `0..1` parameter where a polygon returned world units; and every polygon is
back-face culled by one shared routine, its normal never turned to oppose the
segment.

**Then the frame, and that was the whole of the residual.** Both remaining faults
were the same mistake in two places: the runtime was asking about a position from
a different point in the update than the original does.

- **The segment ends at the integrated candidate, not at the settled position.**
  The ground snap runs *after* the solver — [mech movement](mech-movement.md)
  records it as "after collision and ground-height queries, downward contact
  zeroes vertical velocity and snaps Y to the support height" — so the snap is
  the physical update's *response* to what the sweep found, and never part of the
  path it tests. This project settles inside its integration and was sweeping to
  the settled position, which puts the entire snap inside the segment. On
  `lut4scn1` the player spawns at `y = 0` on a plinth whose top is at `749`, so
  the first update's snap became a 749-unit swept segment that entered that
  plinth through its **underside** — the `(0, -1, 0)` contact the ground test is
  not looking for — and threw the player to `-1,368`, where it stayed for the
  rest of the run. `MechState` now records the candidate and the query reads it
  back.
- **The support is asked at the candidate, not at where the step began.** The
  physical update forms `support = 0x100186B1(candidate_x, y, candidate_z)`, on
  the endpoint. This project was settling to the support under the *previous*
  position, which on a slope leaves a Mech permanently one step of travel low —
  far enough into the hillside that the swept query reports its body as embedded
  in the face it is walking on and throws it out.
  `MechState::step_over_support` takes the query as a closure, so there is no
  height held between integrating and settling and therefore no stale one to
  pass.

**Neither was a fault in the collision arithmetic**, which was right throughout;
both were the runtime handing it the wrong point. With them fixed the query runs
unconditionally and there is no stand-in left.

The second of the two also closed a failure that had nothing to do with
collision and had stood since before the world existed: a projectile travelling
below the ground on `lut4scn1`. An actor settled to the support under where it
*used* to be fires from a muzzle below the terrain, and the fight test's "nothing
travels along the ground" assertion had been reporting exactly that — `-3,320`,
then `62.5` as the collider work narrowed it, and now `141` against a lowest fire
origin of `141`.

### What it does now

Forty thousand ticks on each of three scenes:

```text
             world contacts   sustained   manoeuvre 10   deepest overlap
                                                          actor / player
bet3scn1              5,917       5,760              5        33 /    0
lut4scn1                  0           0              0         0 /   57
dou1scn1                 13           6              1        55 /    0
```

Those numbers are with the vertical suppression in. **Without it they were 1,426,
0 and 12 contacts**, and the difference is a direction rather than a threshold: a
slow-moving actor's step was previously dominated by its per-tick fall, so its
segment pointed down at the ground it was standing on instead of along the way it
was walking, and it missed the building in front of it. `bet3scn1` is a city
street and finds most of the difference.

**Nearly all of `bet3scn1`'s sustained total is one actor**, which holds a
contact for 5,561 consecutive updates while travelling 5,137 units along it. That
is a Mech scraping down a block, not a Mech stuck: the response is a slide along
the obstacle rather than a stop, and manoeuvre 10 fires five times on the scene.
The failure mode this is measured against — the clip floored at zero — produced
53,137 update-pairs with actors that never moved again.

**Manoeuvre 10 had never been selected in this project before this query ran**,
on any scene, in any run. A contact between two Mechs never lasts two updates —
the resolution places them at exactly the sum of their radii, the distance test
is strict, and the push throws them apart — so the counter is always clear by the
time the selector runs. What sustains a contact is a **fixed** obstacle, which is
question 3. `mission_collision` used to assert both of those totals were zero; it
now asserts they are not, which is the same marker read the other way round.

`lut4scn1`'s zero is the scene rather than the query: it is a canyon wide enough
that nobody ran into it over these forty thousand ticks. The same run has the
player crossing 120,000 units of it without one spurious contact, which is what
the residual used to make impossible.

### Measured result

Forty thousand ticks on three scenes, deepest true-distance overlap in world
units, before any of this existed and after. The before column measures against a
flat 750-unit radius because that build does not read the authored one.

```text
              actor-actor        actor-player       ticks overlapping
            before   after     before   after     before      after
bet3scn1         0      32      1,499       4     3,267/0        1/6
lut4scn1     1,243       0      1,474      68   5,562/29,578   145/0
dou1scn1       334      32      1,498      14     3,283/382     6/124
```

An overlap of 1,499 against a separation of 1,500 is two Mechs sharing a centre.
The residual tens of units after are the approximate magnitude, which for a pair
of the largest Mechs bounds at about 230.

Charges started against charges ended by a collision, over the same runs:

```text
              charges   arms ended by a collision
bet3scn1            9   {0: 1, 1: 1, 8: 5}
lut4scn1            6   {0: 3, 1: 3, 8: 6}
dou1scn1            8   {0: 3, 1: 6, 2: 1, 3: 2, 7: 1, 8: 5}
```

## Flyers are swept like everything else

Read 2026-09-25, after `wol1scn1`'s flying DropShip killed the owner and then
a lancemate.

- **The sweep has no class test.** `0x10034973` meets a helicopter, a fighter
  or a DropShip exactly as it meets a Mech. `DROPZ`'s 3,200 radius at 3,750
  over the ground reaches the ground.
- **The push reaches the landing test.** After a collision, the physical
  update `0x1003880D` reloads its working velocity from `+0xE28`, which holds
  the push. Its landing test then charges both legs on that velocity's
  vertical part. So a flyer above a Mech pushes it down, and the Mech is
  charged as if it had landed.
- **The solver sweeps actors before its zero-step arm** (`0x10034470`), so
  even a Mech standing still is swept.

Enhanced departs from all this under
[ADR 0041](../decisions/0041-flying-craft-give-way-to-the-ground.md): a ground
actor's sweep leaves flyers out.

**The pair test compares the two origins, both builds' frame** (built
2026-10-18, wave 5's V9, `RULE` version 30 placeholder;
`mercs_sim::actor_pair_frame`). Both arms of `0x10034973` read the other
actor's object position against the mover's candidate (16-bit
`0x10034A5D`-`0x10034A9B` and `0x10034BF4`-`0x10034C3B`; 8-bit
`0x100264F3`-`0x1002651E` and `0x1002643A`-`0x10026464`), and the candidate
is the mover's object position plus its step (16-bit `0x10034479`, 8-bit
`0x10025F42`): two origins, each field 0 over the support. This project had
compared a Mech's feet and a vehicle's model frame, the origin less its
root: 565 units low for `DROPZ` against a 75 t Mech, a few hundred either
way between two Mechs, and the whole 10,000 for `AIRCRFTA`, whose frame is
on the ground, so a Mech walking well beneath the helicopter met its sphere
(the owner's report of 2026-10-18) and scattered its wreck 100 m up.
`step_collisions` now lifts each pair with a shared-family vehicle in it
into the original's frame (each actor by its own origin offset, a Mech's
carried by its topple) and runs the recovered sweep unchanged, as
`sweep_world` already lifted its segment. **Two Mechs are still compared
at their positions** until the owner chooses the full form
(`MERCS_PAIR_FRAME=origins`): over the 108 mission scenes it changes 72 of
612,080 pair tests on the as-built state, 71 of them between two Mechs at
the edge of their radius sum (the narrow form only `sur1scn1`'s Whitworth
under its `AIRCRFTA`), it carries a toppled Mech's sphere with its body,
as the original's topple moves the object position (`0x10039E5F`), and it
moves three archive guards; [ADR 0041](../decisions/0041-flying-craft-give-way-to-the-ground.md)'s
V9 addendum has the census. A recording made before version 30 replays at
the positions (`MERCS_PAIR_FRAME=positions`).

## An invisible actor still blocks

Found 2026-10-14 from the owner's headset flight on `sig2scn1`. His Catapult
stopped against nothing, and he ended the flight still pressed against it.
`MERCS_CONTACT_TRACE=1` on the replay named it (all 68 checkpoints matched).
The other actor was **actor 7, chassis `DUMBFUCK`, HUD label *Boom***, at
(24700, 0, 92800). It is class 1, powered down (lifecycle 3), has an `MGEO`
collision radius of 100, and its model is one flat triangle at height 0.
Against the Catapult's 640 that is a 740-unit cylinder with nothing drawn in
it. All 11 contacts with it, from tick 9672 to the end, sat 718 to 743 units
from its centre. Its group-7
twin, actor 9 at (30500, 0, 92800), accounted for all 26 contacts between
ticks 3902 and 5136.

**What a Boom is.** Sixteen spawn records author one, all in the `*NUKn`
include resources, each with contact flags `0x0C00` (`0x0C10` once loaded) and
the `TUR00DRP` loadout:

| Scene | Booms (actor index at) |
| --- | --- |
| `lut1scn1` | 9 (135900, 0, 0), 10 (144400, 0, −8500), 11 (148600, 0, 0), 12 (157100, 0, −8500) |
| `med1scn1` | 4 and 5, both at (−213800, 0, 194800) |
| `sig2scn1` | 6 (16200, 0, 101300), 7 (24700, 0, 92800), 8 (22000, 0, 101300), 9 (30500, 0, 92800) |
| `spa3scn1` | 4 (−26700, 0, −20000), 5 (−18200, 0, −11500) |
| `wol1scn1` | 7 (79000, 3200, −19300), 8 (78000, 3200, −19300), 9 (32900, 3200, −100600), 10 (31900, 3200, −100600) |

`sig2scn1`'s mission table keys its kind-`0x1000` records to them (groups 6
and 7). That kind is the scripted nuke
(effect records), whose effect 22 spawns at the assigned
actor's position. **So a Boom is the invisible anchor of a scripted nuke.**
This is inferred from the data and those two specifications together.

**The original blocks on it too.** This was read 2026-10-14 in the 16-bit
build. The sweep's walk (`0x10034973`–`0x10034DBB`) has exactly the four skips
above (`0x100349C5`–`0x10034A06`). It tests no lifecycle 3, no `0x0800` or
`0x0400`, no class and no model before the reach test. Class 1's create
method (`0x1003BBD8`) always allocates the movement object, and the `GPS` arm
copies `+0x22` into the actor's `+0x14` verbatim (`0x100733CE`). `0x4000`'s
one writer is the network drop-out (`0x10020D25`). The removal flag's one
writer is the scatter, which needs lifecycle 4. Nothing takes an entry out of
the table during a mission. **So this project's collision with a Boom is
Classic's rule, not an assembly fault.** The owner did not hit these spots in
the original. If that turns out to matter, the next thing to check is whether
the original's `+0xE1C` for `DUMBFUCK` really is 100.

**Corrected in both presets** (the owner, 2026-10-14: "lets have mechs pass
through the nuke markers in both classic and enhanced as a correction";
`RULE` version 20). Every mover's sweep leaves the markers out, picked out
by their flat model. The hidden bit is not the key, because `spa2scn1`'s
three hidden Merc Mechs also carry `0x0C00`. See ADR 0041's addendum and
the divergences entry. `MERCS_NUKE_MARKERS=solid` keeps the original's wall,
and so does a recording made before version 20.
`mercs-app/tests/integration/invisible_contact.rs` is the proof. It walks a
Pegasus (radius 600) west at actor 7: with the correction it comes within 5
units of the Boom's centre, and without it the walk is held at 700.

## A destroyed static is not swept, and an overhang is not stood on

Read 2026-10-22 in both builds for wave 5's W15, after the owner's notes to
stage 9 (mcc1's destroyed wall sections still blocking; spa3's cave walls
walked through and an AI above the cave).

**Question 3 walks the grid's cell lists, and the removal takes a destroyed
object out of them.** The swept query `0x10018CEC` (8-bit, inline in
`0x1000F400` from `0x10011AF9`) gathers cells through `0x10048690` and
follows each cell's list by the node's `+0x10` link, skipping a node whose
word at `+0x02` carries `0x100` or whose kind is `6`. The static removal
`0x1005F301` (8-bit `0x10046630`) frees the standing object's node at its
record's `+0x1C` through `0x100046E3` (8-bit `0x10002DC0`), which first
unlinks it from that list (`0x100490B2`, 8-bit `0x10035500`: the `+0x0C` /
`+0x10` pair cleared; the 16-bit build also sets the cell indices at
`+0x44`/`+0x48` to 9,999), and then reveals the destroyed form. The support
query `0x100186B1` walks the same lists. **So a destroyed object stops
nothing and holds nothing up**; its destroyed form does what its own
geometry does. This project swept against a destroyed static's colliders
until `RULE` version 55 (`MissionRuntime::scenery_removed` was honoured by
shots, splashes and the draw, not by `sweep_world`), and kept its box's top
in the support.

**The support's polygon descent takes only an upward face.** The kind-5
support entry (`0x100183F8`, 8-bit `0x10011390`) descends the polygon
node's bounding volumes (`0x1001AD58`, 8-bit `0x10013100`) and at a leaf
tests each face's plane normal `y` (`+0x18`) against `0.0` and skips it
unless greater (16-bit `0x1001AED5`-`0x1001AEE6`; 8-bit
`0x1001321D`-`0x10013222`, `jle` on the 16.16 value), before the
point-in-face test; it returns the first face that holds the point. So an
overhang, a ceiling or a body's underside is never ground, which this
project's support (either facing, the highest in band) had wrong until
version 55: spa3's cave walls lean in and face down over the floor, and
the support set an actor on a wall's underside up to ten metres over it,
from where it walked out through the wall from inside, where the swept
query, which meets a face only from the side it faces, does not see it.
`mercs_sim::world_collision` holds the rule; ADR 0079 (a placeholder) the
measurements.

## Related

- [ADR 0041](../decisions/0041-flying-craft-give-way-to-the-ground.md) — the
  Enhanced departure for flyers.
- [Collision damage and object categories](collision-damage.md) — the severity
  arithmetic and the contact bands this sweep feeds.
- [Mech movement](mech-movement.md) — the physical update, the collision
  pipeline's other two questions, and the movement-mode thread.
- [AI targeting and navigation](ai-targeting-and-navigation.md) — the manoeuvre
  chain and the avoidance pass.
- [`MGEO`](../formats/mgeo.md) — the record the collision radius is field 6 of.
- The collider dispatch table —
  what each node kind is, and the one table shots, probes and actors share.
