# Class 3: emplacements

Status: **the class 3 callback family's construction, physical update, control
update and lifecycle arms are read at the instruction level and reproduced
(`MechState::step_emplacement_aim` and the runtime's class 3 arms), arm 3 and
the tilt node included**.

## Source identity

- Simulation module: `mercsw.dll`, SHA-256
  `0E3D7CCCB004EB7DC9FF8F6E9935AE1A9A71DEE3A69E52DBFD1CF42543662376`
- Archive: `MW2.PRJ`, SHA-256
  `1F4410C0B80F5AB62BFF64F1919B44E9123D8822365C4E77FD0D10A7FA178985`
- Evidence type: `static`, a read of the complete archive
  (`corpus_actor_classes` in `mercs-app`, `corpus_class3_models` in
  `mercs-assets`), and archive-backed runtime tests (`emplacements` in
  `mercs-app`)
- Read 2026-09-17.

## The family

The actor-class table at `0x1008F3E0` holds nine rows of eight words: the class
id, then seven callbacks. The shared family (classes 1, 2, 4, 5, 6 and 8) is
`0x1003BBD8`, `0x100380D0`, `0x1003880D`, `0x1003A449`, `0x1003B7DD`,
`0x1003BB66`, `0x1003BB8A`. Class 3's row, at `0x1008F440`:

| Slot | Shared family | Class 3 |
| ---: | --- | --- |
| allocate | `0x1003BBD8` | `0x10058E16` |
| construct | `0x100380D0` | `0x100587E0` |
| physical update | `0x1003880D` | `0x10058A32` |
| control update | `0x1003A449` | `0x10058B17` |
| player pass | `0x1003B7DD` | none |
| — | `0x1003BB66` | none |
| clean up | `0x1003BB8A` | `0x10058E11` |

The whole family is about 1,600 bytes. It carries the Mech's movement state
layout and calls the Mech's weapon, targeting, lock and heat updates, but it
has **no legs, no drive, no jump, no fall and no collision solver**.

## Construction, `0x100587E0`

- Two nodes from the `THNG` registration cursor (`0x10070DBD`) into `+0xD90`
  and `+0xD94`, the pan node and the tilt node.
- The ramps at `+0x04` (pan) and `+0x14` (tilt) are built at zero with gain
  `0.8` (`0x3FE999999999999A`), so **144.8 ticks**. A Mech's torso ramps take
  45.
- The lifecycle word `+0xDD4 = 0`, off, with the timer `+0xDBC` and a dozen
  neighbouring fields zeroed, `+0xDDC = 14` and `+0xE40 = 0x2000`.
- The root node is given the model's vertical offset `+0xE00` as its
  translation (`0x1005A7CA(root, 0, +0xE00, 0)`), its subtree refreshed, and
  its world matrix and position read back into the object (`0x1005A70F`,
  `0x1005A74F`). The object's angles `+0x68`–`+0x70` are zeroed.
- A shadow mark is registered (`0x1005C2EB(1, obj)` into `+0x140`), and
  `0x10007F35`, which a Mech's construction reaches too, is called on the
  object.

## The physical update, `0x10058A32`

```text
+0xDC4 = 0
step the pan ramp  (+0x04)    ; 0x100253ED
step the tilt ramp (+0x14)
if tilt node:  0x1005AACC(tilt node, tilt current +0x1C, 0, 0, 0)
if pan node:   angles = (0, pan current +0x0C, 0)
               0x1005AACC(pan node, angles, 0)
0x1005AF3D(root)
```

The tilt node takes the tilt **whole** and whatever the lifecycle state. A
Mech's presentation halves it and levels it while shut down.

## The control update, `0x10058B17`

```text
0x10008407(obj)                          ; the AI pre-update, as a Mech's
if +0xDD4 == 2:                           ; running
    0x1006BC57                            ; the weapon update
    the target handle kept or cleared     ; 0x10067668, as a Mech's
    0x1006D794                            ; the missile lock
    +0xDF0 = 0; input +0x43 = 0
    if +0xE40 & 4 and not +0xE40 & 8: input +0x08 = 0
    if limit (+0xE14) >= 360:
        behind = input pan - pan current
        while behind > 180:  behind -= 360
        while behind < -180: behind += 360
        pan target = input pan
        pan current = input pan - behind
    else:
        pan target clamped to ±limit      ; never written from the input
    tilt target = input tilt (+0x00)
else:
    pan target = tilt target = 0
    input +0x08, +0x04, +0x00 = 0
0x10035A9B                                ; the heat update
switch +0xDD4 (table 0x10058DFD):
    0: +0xDD4 = 1; +0xDBC = now + 0x43E + rand(0x16A)    ; no sound
    1: if now > +0xDBC: +0xDD4 = 2
    2: nothing
    3: +0xDD4 = 0
    4: if +0xDBC == 0:
           +0xDBC = now + 0x712
           0x100427DC()                   ; an empty function
       if now < +0xDBC: 0x1003292E(obj)   ; the burn
```

`[0x10088258]`, `[0x1008825C]` and `[0x10088260]` are `360`, `180` and `-180`.

### What differs from a Mech

| | Mech | Emplacement |
| --- | --- | --- |
| torso ramps | 45 ticks | 144.8 ticks |
| presentation tilt | half, and zero while shut down | whole, always |
| a free pan (limit ≥ 360) | clamped to ±limit | unwrapped to the short way round |
| a limited pan | the input, clamped | **never from the input** |
| targets while not running | held | zeroed |
| start-up | `MECTURX2` or `NONPSTRT` | silent |
| destroyed arm | burns once with the deadline clear, which lights effect 13, then arms it | arms the deadline first, so **no effect 13** |
| after the burn | `+0xE40` gains `0x200`, which stops the control update | nothing |
| shut down (`3`) | handled by the heat and start-up arms | straight back to `0`, off |
| translation, fall, collision | the physical update | none |

## The archive

**Thirteen chassis are class 3**, and every one has two `THNG` nodes, the second
hanging off the first:

| Chassis | `MGEO` pan limit | Parts |
| --- | ---: | --- |
| `BUILDING` | 90 | `BD1_MAIN`, `BD1_POOL` |
| `DUMBTURT` | 361 | none |
| `SAMSITE` | 361 | 8, with wheels and a launcher rack |
| `TURRETA`, `TURRETJ` | 361, 90 | `TA1_BASE`, `TA1_BODY` and two guns |
| `TURRETB`, `TURRETC` | 361 | a base, a body and one or two guns |
| `TURRETD` | 361 | 21, an aircraft hull with a turret on it |
| `TURRETE` | 361 | 13, a dropship |
| `TURRETF`–`TURRETI` | 361 | a hull with legs or treads and a turret |

`BUILDING` and `TURRETJ` author a pan limit of 90, so they never pan.

**27 spawns in 13 mission scenes** fly one: `bet4scn1` (2 SAM sites),
`iva1scn1` (2), `lut3scn1` (3 mobile artillery, player-aligned), `lut6scn1` (3),
`mcc2scn1` (6), `mcc3scn1` (3), `mcc4scn1` and `mcc7scn1` (the Rising-Sun Hotel),
`out3scn1` and `out4scn1` (a DropShip on `turrete`), `sig2scn1` (2 Clan
turrets), `tra2scn1` (1) and `wol2scn1` (1 SAM site). Their configurations
are ordinary `MEK` loadouts, several of them a Mech's: `iva1scn1`'s turrets
fly `pnt00std`, the Panther.

Objectives bind them in eight scenes: destroy (`0x2`) in `iva1scn1`,
`lut6scn1`, `mcc3scn1`, `out3scn1` and `out4scn1`; protect (`0x4`) in
`bet4scn1`, `out3scn1` and `out4scn1`; discover (`0x8`) in `mcc4scn1` and
`mcc7scn1`.

**`tra2scn1`'s turret never fights.** Its group's first marker, `tra2st21`, is
authored at `(400000, 400000, 400000)`, and the group's table is a bootstrap and
one timed order with no deadline. Nothing moves it, so the mission's only
opposing actor stands four kilometres up and seven away for the whole mission.

## Where this project stands

**Built.** `mission_runtime::actor_mechs` builds class 3 spawns as it builds
Mechs, and `MechState` runs them through its emplacement arm
(`MechState::is_emplacement`); a scene's player is never taken from one.

- **Aim**: `step_emplacement_aim` is the control update's torso block and the
  physical update above. `torso_articulation` gives the whole tilt.
- **Draw**: the client poses the two `THNG` nodes
  (`pose::emplacement_channels`) in place of a walk cycle.
- **Fire**: the weapon and heat updates are the Mech's. Muzzles and hit boxes
  pan about the pan node (`ChassisModel::mount_pivot`, `turns_with_mount`)
  and tilt about the tilt node (below).
- **Lifecycle**: start-up is silent, and a destroyed emplacement burns without
  effect 13 (`EffectPool::smoulder`). It is never moved by the collision
  solver, and other actors still run into it — **a live one**. A destroyed
  one is at lifecycle `4`, which the actor sweep tests on every candidate, so
  an actor that runs into it throws its whole model apart and goes through
  (`0x1003551A`; [actor collision](actor-collision.md), *A wreck in the
  sweep*). An emplacement never scatters itself: its physical update does not
  call the solver or the landing arm.
- **The AI** is a Mech's. The tilt it asks for is ADR 0018's fix, not a
  recovery, and an emplacement asks for the elevation itself because its tilt
  node is not halved.
- **In `target` it turns its guns** (`RULE` 141, ADR 0281, both presets):
  the original's aim routines ask every actor's torso for the pan its legs
  are short by and take the window against the torso (`0x10005633`), and an
  emplacement's legs never turn, so that pan is what brings its guns round.
  Before 141 this project asked it of a leading pilot alone, and an
  emplacement in `target` (its target beyond 350 m) fired only when the
  target walked into ten degrees of its hull: `mcc3scn1`'s artillery opened
  31 to 49 s after the lance was found, 1.4 to 4.5 s under
  the rule.

- **Muzzles and hit boxes turn as the nodes are drawn**: the pan about the pan
  node, and the tilt about the tilt node for what hangs off it
  (`FireOrigins::tilt_pivot`, `TorsoTwist::tilt_pivot`,
  `PartThrow::tilts_with_mount`); the mount itself pans and does not tilt.
- **Arm 3** (`0x10058DAA`) writes off. The heat update's shutdown write
  (`0x10035BF1`) and a parking state entry both land there, so a parked
  emplacement starts up again, and an overheated one never reaches the
  shutdown's exit (`0x10035E08`, which needs lifecycle `3` and is the only
  arm that clears the overheat latch): it goes off, restarts on the ordinary
  timer, and shuts down again 1,086 ticks after it is running for as long as
  the latch stands, because the latch, the shutdown and the start-up deadline
  are one field, `+0xDBC`.

### The HUD's panes

**No divergence to build.** The damage wireframe (`0x10060F93`) and the HTAL
bars (`0x10061260`) read the player's own Mech, and the player never flies an
emplacement. The one pane that shows an emplacement is the target pane, which
renders the target's own model and, in display mode 1, shades each part by its
node's section damage; this project does the same through the part's `OBJL`
tag. So an emplacement's panes are its own model, as the original's are.

What is not the original's, or not read:

- **One update of order.** A parking entry and a heat shutdown are both
  written after this project's lifecycle step in its tick, so an emplacement
  can read `SHUTDOWN` for the one update before arm 3 spends it, where the
  original's AI pre-update and heat update run ahead of the switch in the same
  control update.
