# The player's command block

Status: **the block at `0x100A7AE8` is identified as the local player's
per-Mech command block, and the request bytes the key handlers write are
resolved to their consumers**; this closes the "write-only request flag" dead
end recorded against `INSPECT_TARGET`, the nav-point keys and the targeting
keys

## Source identity

- Simulation module: `mercsw.dll`
- SHA-256:
  `0E3D7CCCB004EB7DC9FF8F6E9935AE1A9A71DEE3A69E52DBFD1CF42543662376`
- Block assignment: `0x10015A69`, at `0x10015A99` and `0x10015AAE`
- Per-Mech update, which is the consumer: `0x1003A449`
- Identification step, which consumes one byte of its own: `0x10067668`
- Local player's actor index: `[0x100AEA48]`
- Evidence type: `static`

## What the block is

Every Mech object carries a pointer at `+0x4C` to a **command block**: the
intent one update's worth of control produces, which the per-Mech update then
spends. The construction path assigns it in two arms:

```text
obj[+4] = actor_index
if actor_index == [0x100AEA48]:   obj[+0x4C] = 0x100A7AE8   /* the local player */
else:                             obj[+0x4C] = obj + 0x206  /* everyone else */
```

So the local player's command block **is** the block of globals at
`0x100A7AE8`, and every other Mech's is inline in its own object. `+0x4` is the
actor's own index and `+0x8` is its group index; the identification step reads
both.

**This is why the request flags looked write-only.** A scan for references to
`0x100A7B23` finds one instruction, the key handler's write, because every
reader reaches the byte as `mech[+0x4C] + 0x3B` instead. The same applies to
the nav-point bytes and to the targeting request bytes, all of which were
previously recorded as having no consumer in this module. They all have one.

## The request bytes

Each is a one-shot: the update tests it, acts, and writes it back to zero. The
key handlers are reached through the action table at `0x10095148`, the
byte-index table at `0x1002781E` and the jump table at `0x10027676`; see
[the HUD](hud.md), *The unbuilt keys, resolved*.

This table is complete on its stated criterion: every byte of the block that
the per-Mech update or the identification step tests as a one-shot request.

| `+` | Global | Action | What the update does with it |
| ---: | --- | --- | --- |
| `0x1D` | `0x100A7B05` | — | `0x1003AB03`, the jump-jet arm |
| `0x26` | `0x100A7B0E` | — | `0x1003B8EF`, a cue and `0x1006CD92` |
| `0x27` | `0x100A7B0F` | `FIRE_WEAPON_GROUP` | the group's next weapon |
| `0x2B` | `0x100A7B13` | `NEXT_WEAPON_GROUP` | `0x1006D3C6` → `0x1006CEA4`, at the update's head with `+0x27` set (`0x1003A4EE`) and at its tail without (`0x1003B940`). **Never cleared** — see below |
| `0x2C` | `0x100A7B14` | `TOGGLE_GROUP_FIRE` | `0x1006BC88`: flips `[0x100A1128]` and says *Chain fire engaged* or *Group fire engaged* |
| `0x2D` | `0x100A7B15` | `FIRE_ALL_WEAPONS` | — |
| `0x30` | `0x100A7B18` | `REVERSE_DIRECTION` | — |
| `0x31` | `0x100A7B19` | `NEXT_NAVPOINT` | `0x10067E4C(mech, +1, 0)` |
| `0x32` | `0x100A7B1A` | `PREV_NAVPOINT` | `0x10067E4C(mech, -1, 0)` |
| `0x33` | `0x100A7B1B` | `RESET_NAVPOINT` | `0x10067E4C(mech, 0, 0)` |
| `0x34` | `0x100A7B1C` | `NEXT_TARGET` | `0x10066C17(mech, +1, 0x8)` |
| `0x35` | `0x100A7B1D` | `PREV_TARGET` | `0x10066C17(mech, -1, 0x8)` |
| `0x36` | `0x100A7B1E` | `RESET_TARGET` | `0x10066C17(mech, 0, 0x8)` |
| `0x37` | `0x100A7B1F` | `TARGET_AT_RETICLE` | `0x10067B80()` |
| `0x38` | `0x100A7B20` | `TARGET_FRIENDLY` | `0x10067ED0(+1)` |
| `0x39` | `0x100A7B21` | `TARGET_NEAREST_ENEMY` | `0x10067F28()` |
| `0x3A` | `0x100A7B22` | `TARGET_LAST_SHOT` | **cleared, and nothing else** |
| `0x3B` | `0x100A7B23` | `INSPECT_TARGET` | consumed by `0x10067668`; see below |
| `0x3C` | `0x100A7B24` | `NEXT_OBJECTIVE` | `0x10066C17(mech, +1, 0x10008)` |
| `0x3D` | `0x100A7B25` | `NEXT_GAMETHING` | `0x10067E7E(+1)` |
| `0x3E` | `0x100A7B26` | `PREV_GAMETHING` | `0x10067E7E(-1)` |
| `0x3F` | `0x100A7B27` | `RESET_GAMETHING` | `0x10067E7E(0)` |
| `0x40` | `0x100A7B28` | `NEXT_GAMEPIECE` | `0x10067EA7(+1)` |
| `0x41` | `0x100A7B29` | `PREV_GAMEPIECE` | `0x10067EA7(-1)` |
| `0x42` | `0x100A7B2A` | `RESET_GAMEPIECE` | `0x10067EA7(0)` |
| `0x43` | `0x100A7B2B` | `TOGGLE_AUTOPILOT` | toggles `mech[+0xDF0]`, message `0x1D` |
| `0x44` | `0x100A7B2C` | `SELF_DESTRUCT` | `+0xDD4 = 7`, `+0xDBC = now + 0x16A`; two seconds later `0x1003B425` runs `0x10037FD6(mech, 0)` — message `4` and the destruction handler |
| `0x45` | `0x100A7B2D` | — | `0x1003AAB4` |
| `0x46` | `0x100A7B2E` | — | `0x1003A9B5`, clears `+0x30` |
| `0x47` | `0x100A7B2F` | — | `0x1003A9F3` |

The block's first `0x18` bytes are the analogue axes and are not itemised here.
`JETTISON_AMMO` is **not** in this block: it is the separate global
`[0x100AD348]`, tested at `0x1003B95D` in the same update.

**Two arms clear the wrong byte, and it is the original's own defect.**
`RESET_GAMETHING` (`+0x3F`) writes zero to `+0x3E` at `0x1003A7EF`, and
`RESET_GAMEPIECE` (`+0x42`) writes zero to `+0x41` at `0x1003A861`. Each leaves
its own request byte set, so the action repeats every update until something
else clears it, and each clears a neighbour that may not have been asked for.
Recorded as read. A reimplementation that clears the right byte is choosing,
and should say so.

**Corrected 2026-12-08 (lane r-trigger, both builds; ADR 0241's amendment):
`+0x2B` is cleared every frame.** It is `weapon_cycle_group` in the input-map
table (`0x10094628`, 8-bit `0x10073310`), an edge record (type 2), and the
input poll `0x1002C516` (8-bit `0x1001FBDC`) zeroes every typed record's byte
each frame through the table's pointer (`0x1002C6B5`) before it ORs in the
press. The read below missed that store because it has no absolute address.
So one press advances one group, and this project's edge is the original's
behaviour, not a repair. The same table makes `+0x25`, `+0x27` and
`+0x28`-`+0x2A` level bytes (1 every frame the key is held), and the
GAMEKEY.MAP `;` a one-frame pulse. The paragraph is kept as it was read:

**And a third byte is never cleared at all**, found 2026-09-11 and worse than
those two. `NEXT_WEAPON_GROUP`'s `+0x2B` has exactly two writers in the module,
`0x100274DB` and `0x10027506`, both storing `1`, and **no store of zero
anywhere**. So one press advances the weapon group on every update for the rest
of the mission, and — because the trigger promotion at `0x1006BD26` requires
`+0x2B` to be zero — the held trigger stops being promoted into the group-fire
command for good. `mercs_sim::mech::MechState::next_weapon_group` reproduces the
advance and makes the command an edge, which is a repair and is labelled as one.

## `INSPECT_TARGET` is the identification step's trigger

`+0x3B` is not consumed by the per-Mech update's request block at all. It is
read and cleared inside the **identification step** `0x10067668`, which the
per-Mech update calls at `0x1003A8A0` once the request block has been spent:

```text
is_local  = mech[+4] == [0x100AEA48]
slot      = mech[+0xDC] & 0x0FF
family    = mech[+0xDC] & 0xF00
invalid   = 1

switch family:                             /* validate the held target */
  0x200 actor:   if validate_actor (mech[+4], slot, 0) >= 0: invalid = 0
  0x400 static:  if validate_static(mech[+4], slot, 0) >= 0: invalid = 0
  0x100 marker:  if validate_marker(mech[+4], slot, 0) <  0: break
                 invalid = 0
                 /* the arrival arm, below */

if invalid:  mech[+0xDC] |= 0x1000;  return 0
if is_local: [0x100B18C8] = 0                 /* the acquisition result */

request = mech[+0x4C][+0x3B]
mech[+0x4C][+0x3B] = 0
if request == 0:  return 1

switch family:                             /* actors and statics only */
  0x200 actor:  ...
  0x400 static: ...
return 1
```

So **inspection is the identification step's input**, and the step's own
one-shot rule — already specified in
[sensor contacts and target lock](sensor-contacts-and-target-lock.md),
*Identification* — is the rule for the key. A marker target ignores the
request: the switch under it has no marker case.

### The marker arrival arm

Inside the validate switch, and therefore **not** gated by the request:

```text
if mech[+0xC0] < marker[+0x10]                 /* horizontal distance < radius */
   and mech[+0x20][+0xDF0] != 1                /* not on autopilot */
   and mech[+4] == [0x100AEA48]:               /* the local player */
        if (marker.flags[+0x24] & 0x20) == 0:
             marker.flags[+0x24]  |= 0x20
             marker.mask [+0x26]  |= 1 << mech[+8]
             0x10007134(0xFC, 100, 0x40, 5, 0x50)   /* non-positional cue */
        0x10067E4C(mech, +1, 0)                     /* advance the nav point */
```

**The advance is inside the arrival test, not beside it**, and this
document had it beside. The three gates each jump to `0x10067815`, the
switch's own exit, past everything; only the already-marked test at
`0x100677A7` jumps to `0x10067805`, which is the advance itself. So the
advance runs whether or not the marker was newly marked — but **only on an
update where the Mech is inside the marker's radius**. Reaching a
navigation point is what moves you to the next one; merely holding one
does not.

The correction is not academic. This project built the advance outside the
gate, so a nav point selected across the map stepped once a tick: the owner
flew it on 2026-09-06 and saw the marker on the frame alternating with the
off-screen target arrow, which is the handle walking the whole ring at the
frame rate.

## Every writer of a discovery bit

This table is complete for the module: a sweep for `or ..., 0x20` over `.text`
returns twenty-three instructions, and these are the four that reach a contact
record's flag word.

| Where | Family | Condition |
| --- | --- | --- |
| `0x100677B6` | marker | the arrival arm above |
| `0x100678F5` | actor | `INSPECT_TARGET`, inside the identification range |
| `0x100679C4` | static | `INSPECT_TARGET`, inside the identification range |
| `0x10040C26` | marker | the proximity predicate's marker arm |

Each is paired with an `or` into the identified mask two bytes past the flag
word, and both marker arms enqueue resource `0xFC`.

The fourth is the one
[mission objective predicates](mission-objective-predicates.md) recorded as
"the only writer of a discovery bit this trace reached". It is not the only
one, and it is not the one that answers for an actor or a static: those are
identified by the key. `0x10040C74`, the networked proximity predicate, carries
a fifth at `0x10040F6E` on the same marker arm and is not traced.

## A correction to the proximity predicate's marker arm

The recovered condition was written as "when the asking group is the one held
in `0x100AEA48`". `0x100AEA48` holds the **local player's actor index**, not a
group index, and `0x10040BEA` reads the asking group's formation anchor out of
`group_table[group * 0x3C + 0x1024F5C0]` before comparing. The condition is
therefore *the asking group's formation anchor is the local player*, which is
the same test the identification step's marker arm makes directly on the
observing Mech. The rest of that arm — the anchor's `0x2000` flag, the marker
not already marked, and the marker's first word nonzero — stands as written.

## Every cycling key is one function with a different option word

`0x10067E4C(mech, step, flag)` is three instructions and a tail call: it
builds `1 | (flag ? 0x100 : 0)` and calls `0x10066C17(mech, step, options)`.
Both key handlers pass `flag = 0`, so the nav-point keys are the contact ring
with an option word of exactly `0x1`.

That makes the whole cycling family one function:

| Keys | Step | Options | Admits |
| --- | --- | ---: | --- |
| `NEXT`/`PREV`/`RESET_NAVPOINT` | `+1`, `-1`, `0` | `0x1` | markers only |
| `NEXT`/`PREV`/`RESET_TARGET` | `+1`, `-1`, `0` | `0x8` | actors and statics |
| `NEXT_OBJECTIVE` | `+1` | `0x10008` | actors and statics carrying flag `0x40` |

The option words are the ones
[sensor contacts and target lock](sensor-contacts-and-target-lock.md) already
specifies, and each family is admitted exactly when the word misses that
family's reject mask.

### `0x10066C17`, the cycle

```text
if mech[+4] == [0x100AEA48]:  [0x100B18CC] = 0

family = mech[+0xDC] & 0xF00
slot   = mech[+0xDC] & 0x0FF
if step == 0 or (mech[+0xDC] & 0x1000):        /* reset, or the held handle invalid */
    family = 0x200 ; slot = 0 ; step = +1      /* restart at the first actor */
else:
    slot += step

bound = actors[0x100A6634] + statics[0x100A6638] + markers[0x100B18C4] + 3
repeat bound times, until accepted:
    r = validate(family)(mech[+4], slot, options)
    r == -2  ->  family = next(family)      ; slot = 0
    r == -1  ->  family = previous(family)  ; slot = live_count(family) - 1
    r ==  1  ->  accepted
    else     ->  slot += step

if accepted:
    mech[+0xDC] = family | slot
    if family == 0x100:  mech[+0x104] = family | slot     /* the navigation point */
else:
    mech[+0xDC] |= 0x1000

if (mech[+0x104] & 0x100) == 0 and mech[+0x20][+0xDF0] != 0:
    mech[+0x4C][+0x43] = 1                                /* cancel the autopilot */
```

The walk is the ring iterator already specified — actors, statics, markers,
actors, with `-2` advancing a family and `-1` wrapping backwards — and this
adds its two ends. **The entry** starts at the held handle's slot plus the
step, so a cycle continues from wherever the last one stopped, and a zero step
or an invalid handle restarts at actor zero going forwards. **The exit** writes
the handle back, and for a marker copies it into `mech[+0x104]` as well.

So there is **one target handle**, and a nav-point key moves it: selecting a
navigation point deselects whatever Mech was held. And the autopilot tail says
what a navigation point is for — losing it while the autopilot is on requests
`TOGGLE_AUTOPILOT`, which turns the autopilot off.

`RESET_TARGETTING` (`CTRL+t`, `0x10026E7D` → `0x10066ED5`) is not part of this
family: it ORs the invalid bit into the local player's handle and does nothing
else, which is dropping the target rather than cycling to another.

### The five acquisition handlers

Read 2026-09-17. Each takes the local player's Mech from the actor table
(`[0x1025F2E0 + [0x100AEA48]*4]`).

| Handler | Key | Body |
| --- | --- | --- |
| `0x10067E7E(step)` | `*_GAMETHING` | `0x10066C17(mech, step, 0x4)`, statics |
| `0x10067EA7(step)` | `*_GAMEPIECE` | `0x10066C17(mech, step, 0x2)`, actors |
| `0x10067ED0(step)` | `TARGET_FRIENDLY` | `0x10066C17(mech, step, 0x20008)`, a cycle and not a search |
| `0x10067EFC(step)` | (none) | `0x10066C17(mech, step, 0x40008)`, the opposing cycle |
| `0x10067F28()` | `TARGET_NEAREST_ENEMY` | below |
| `0x10067B80()` | `TARGET_AT_RETICLE` | below |

`TARGET_NEAREST_ENEMY` walks the opposing cycle once round and keeps the least
slant distance (`mech[+0xC4]`):

```text
saved = mech[+0xDC] ; last = 0 ; best = -1 ; best_d = 0x7F7FC99E
autopilot = mech[+0x20][+0xDF0] == 1
0x10067EFC(0)                                  /* restart */
while last != best:
    last = mech[+0xDC]
    if last & 0x1000: break                    /* the walk found nothing */
    if mech[+0xC4] < best_d: best = last ; best_d = mech[+0xC4] ; last = 0
    0x10067EFC(+1)
if best == -1 or best_d > 175000.0:            /* 0x10088390 */
    mech[+0xDC] = saved
    if autopilot: mech[+0x4C][+0x43] = 0
else:
    mech[+0xDC] = best
    if 0x10067668(mech) == 0:                  /* the identification step */
        mech[+0xDC] = saved
        if autopilot: mech[+0x4C][+0x43] = 0
```

The walk ends when it comes back to the best without improving on it, so every
opposing contact is measured once and a tie goes to the first in cycle order.
The identification step returns `0` exactly when the held handle fails its
family's validator with option word `0` (it then sets the invalid bit) and `1`
otherwise.

`TARGET_AT_RETICLE` validates what the aim ray met and sets the latch:

```text
saved = mech[+0xDC] ; new = -1
0x1006DC4A(mech)                               /* the aim ray */
node = [0x100B1954]
if node:
    if node[+2] & 0x100 and 0x10067128(player, node[+0x14], 0) >= 0: new = node[+0x14] | 0x200
    elif node[+2] & 0x200 and 0x10067406(player, node[+0x14], 0) >= 0: new = node[+0x14] | 0x400
    if new != -1 and new != mech[+0xDC]:
        mech[+0xDC] = new
        if (mech[+0x104] & 0x100) == 0 and autopilot on: mech[+0x4C][+0x43] = 1
        if 0x10067668(mech) == 0:
            mech[+0xDC] = saved
            if autopilot: mech[+0x4C][+0x43] = 0 ; mech[+0x20][+0xDF0] = 1
[0x100B18CC] = 1                               /* the bypass latch */
```

Option word `0` carries no allegiance filter, so the reticle takes a lancemate.
`[0x100B18CC]` is the restriction-bypass latch of
[sensor contacts and target lock](sensor-contacts-and-target-lock.md#the-restriction-bypass-latch):
the cycle clears it and this sets it, and the nearest-enemy search, being a
cycle, clears it.

### The aim ray, `0x1006DC4A`, read 2026-09-18

```text
ramp mech[+0xA8] steps                              /* 0x10025312 */
ray = 0x1006DDD8(mech)
      /* origin: aim node mech[+0x44], y += *[0x100A6E58] (the local player's
         movement +0xE04); direction 0x1006DE54; length 150,000 (0x48127C00) */
hit = 0x10018AD5(&ray, &node, mech[+4])            /* the projectile collider */
if hit and node:
    if node[+2] & 0x100 or node[+2] & 0x200:
        mech[+0xB0] = max(2000, (int) length)       /* 0x100518EE, 0x10088418 */
        if mech[+4] == [0x100AEA48]: [0x100B1954] = node
    /* any other node writes nothing */
else:
    [0x100B1954] = 0
mech[+0x9C] = mech[+0xB0];  ramp mech[+0x98] steps
```

It is called from three places: the physical update for the local player
every tick (`0x1003A1C8`, gated on `mech[+4] == [0x100AEA48]`), the reticle
key above (`0x10067BB3`), and the firing path for every other Mech
(`0x1006C838`). **`[0x100B1954]` is a latch, not "what the crosshair is on"**:
a hit on a node with neither flag leaves it naming whatever it named before,
so the key pressed at unregistered scenery takes the Mech the crosshair last
crossed. It is cleared by a miss, by the death when it names the victim
(`0x10035F5F`, the node's `+0x14` against the victim's index) and by a
static's removal when it names the static (`0x10012EB1`). **Nothing that draws
reads it** — its only readers are this key and those two clears — so the
HUD's box around an unlocked Mech under the crosshair, which this project has
drawn since 2026-09-05, has no counterpart found in the module.

Built as `MissionRuntime::cast_reticle_ray`, per tick before the
identification step and again by the key, with `reticle_node` the latch and
`reticle_contact` this tick's meeting for the HUD's stand-in. Not modelled:
`+0xE04` in the origin (`MGEO` field 1 — the eye's lift, zero in every
shipped record, so nothing is missing; see [MGEO](../formats/mgeo.md)), the `+0xB0` distance ramp, and the firing path's call
for other Mechs. This project's ground plane is not an object the collider
walks and does not stop the ray.

## The autopilot

Read 2026-09-18. `TOGGLE_AUTOPILOT` is **`a`** in the shipped `GAMEKEY.MAP`
(action 97, handler `0x100273B0`) and sets the request byte `+0x43`. The
per-Mech update spends it after the identification step and the lock:

```text
0x1003A8B4  if (cmd[+0x10] != 0 or [0x100A7094]) and mech[+0xDF0]:  cmd[+0x43] = 1
            /* cmd+0x10 is the pilot's own turn axis; [0x100A7094] is
               FEET_TO_TORSO's latch (`m`, 0x10026D7E) */
0x1003A8ED  if cmd[+0x43]:
                mech[+0xDF0] = !mech[+0xDF0]
                local player: 0x10010AB9(0x1D, 1 engaged / 2 disengaged)
            cmd[+0x43] = 0
0x1003A974  if not autopilot: cmd[+0xC] = cmd[+0x10]   /* the pilot's turn is the turn */
0x1003A9A5  0x100355E0(mech)                          /* the drive */
```

**The drive**, `0x100355E0`, with `+0xDF0` 1: with no navigation point held
(`+0x104` without `0x100`, or with `0x1000`) it resets to the first
(`0x10067E4C(mech, 0, 0)`) and steps on past every reached one (marker flag
`0x20`), marking the handle invalid after a lap of them. Within the marker's
radius (`mech[+0xE8]`, the horizontal distance to the nav point, against the
radius at `0x10246090 + index × 0x54`) and for the local player, it marks the
marker reached with the group's bit and the cue `0xFC` — **the arrival the
identification step skips while the autopilot flies** (`0x10067776`) — and
steps to the next; wrapping below the index it came from switches the
autopilot off, silently, with `cmd[+8] = 0` and the throttle latch `+0x24`
set. Otherwise the avoidance pass runs on the player's object
(`0x100643E1`) and, when it does not take over, the steer `0x1000A3B9`
writes the turn `cmd[+0xC]` at the nav point's bearing — `0x1000AC7D` takes
`+0xFC`, the nav point's, for a local player on the autopilot, not the held
target's. **The throttle is the pilot's**, but for two writes: the avoidance
pass's, and the restore after it — `+0x1D4` holds `ftol(cmd[+8])`, which is 0
at any throttle, and is written back when the way is clear (the quirk in
[ai-targeting-and-navigation.md](ai-targeting-and-navigation.md), *The
player's normal throttle*), so after an avoidance the Mech is left at zero
throttle.

**The acquisition keys' writes** (above): a cycle's exit, and the reticle
key's new target, ask the autopilot off when no nav point is held; the
nearest-enemy search's two failure arms clear the request.

**Built 2026-09-18**: `MissionRuntime::player_autopilot`,
`request_autopilot_toggle` and `step_autopilot`, with the obstacle probe
generalised to the player's object; the `AUTOPILOT` readout reads it. **On
`h`**, because this client's legs hold `a`; the key is the owner's call.
**The stop at the last nav point holds; the avoidance's writes do not.**
Built 2026-09-19 and corrected the same day. The arrival writes `cmd[+8] = 0`
*with* the `throttle_set` byte, `+0x24` = `0x100A7B0C` (`0x1003580D`–
`0x1003581C`), the byte the number row's throttle keys set too
(`0x1002766B`). The avoidance crawl and the restore after it (`0x10035868`)
write `cmd[+8]` without it. *Inferred*, since the `=`/`-` integration was not
found: the device layer writes its own throttle over `cmd[+8]` each frame
unless `throttle_set` asks it to take the block's. So only the stop outlasts
its update: `MissionRuntime::player_throttle_latch` holds it until the pilot's
own input moves, and the client takes it as its held level (`Aim::throttle`).
The avoidance writes last their update, and **the "left at zero throttle after
an avoidance" quirk above does not survive the next frame** on this reading.

**The autopilot never raises the throttle**, and the owner confirmed it in
the original on 2026-09-19. The steer `0x1000A3B9` writes
the turn alone (`0x1000A3FC`, `0x1000A41B`, `0x1000A445`), and the drive
writes the throttle only at the stop and in the avoidance. Engaged at a
standstill, it turns toward the nav point and does not move off.

**The turn is held** (`player_autopilot_turn`): an update where the drive
writes none keeps the last, and the avoidance pass holding its verdict
between probes writes nothing, as the AI's drive record does, where it used
to fall through to the plain steer.

## What this does not settle

- **The HUD's crosshair box without a lock** — see above; whether the original
  draws one is for the owner to say.
- **`TARGET_LAST_SHOT`** is tested and cleared with no action at all. That is
  the code as read, not an omission in this reading.
- **The autopilot byte** — answered 2026-09-18: see *The autopilot* above.
