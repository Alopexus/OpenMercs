# Weapon and projectile timing

Status: weapon record identity, the primary firing/recycle/projectile timers,
**projectile speed**, **the per-weapon gravity flag**, **the guided flag**
and **the muzzle** — an authored scene node per body location — confirmed;
several non-timing fields remain unnamed. **The guided flag, the lock's
lifecycle - its cone, its two-second dwell and the NARC beacon - what a lock
does to a shot, and the seeker that steers it are all recovered, and all
built but two: the lagged steering arm, which one record uses, and what
sets the beacon**

## Measured firing cadence, and why it is not yet matched to the table

Evidence type `dynamic` for the measurements, `observation` for the trigger
behaviour, confidence `probable`. Source: an instrumented capture logging the
selected slot, its table index and its cadence accumulator every frame.

### Missile launchers do not repeat on a held trigger

The project owner reports that **missile launchers fire once per trigger press,
while lasers, autocannons and gauss rifles repeat while the trigger is held**.
This is recorded because it is not a curiosity — it invalidated a measurement,
and any future cadence run has to account for it.

The capture confirms the distinction from the gap structure alone, without
knowing which weapon is which:

| Table index | Shots | Gap structure | Reading |
| ---: | ---: | --- | --- |
| 2 | 3 | irregular, 90 to 135 | manual |
| 6 | 8 | 1,134 to 10,710 | manual |
| 13 | 39 | mode 94, **31 of 38 within six ticks** | held trigger |
| 23 | 44 | mode 152, **34 of 43 within six ticks** | held trigger |

A weapon on a held trigger repeats on a fixed period; a manually clicked one
records the operator's reflexes. Only the first kind measures the engine.

### The slot field has two phases, and the second one is not a counter

The slot field at `+0x10` that the weapon update advances by the frame delta was
first assumed to count toward a recycle value and reset. That is half right, and
the half that is wrong is what made the compiled table impossible to match.

Sampling it every frame shows **two alternating phases**:

| Phase | Behaviour |
| --- | --- |
| counting | starts at zero, rises by the frame delta each update |
| held | jumps to a large value, then stays fixed across frames |

The held value is not arbitrary. It is **the current tick count less roughly 85**
and it rises by about one cycle each time — 13,848 then 13,998 then 14,148 then
14,300 on one weapon. A field that merely filled and reset would peak at the same
number every time, which is why matching the table against those peaks failed.

Slot and table index were also checked directly and pair one to one in the
capture, so chain fire rotating between same-type slots is **excluded** as an
explanation.

### The counting phase fills to `+0x58`

Measuring the peak the counting phase reaches before it hands over to the held
phase, against the compiled record:

| Table index | Counting peak, median | Peak, max | `+0x58` |
| ---: | ---: | ---: | ---: |
| 2 | 43 | 43 | **45** |
| 6 | 16 | 44 | **45** |
| 11 | 13 | 17 | **22** |
| 13 | 43 | 46 | **45** |
| 23 | 57 | 59 | **60** |

Four of the five agree within two ticks, which is inside one frame's quantisation
— the frame that crosses the threshold both fires and resets, so the last value
observed is always just under it. Index 11 is under-sampled at five interrupted
runs and is not evidence either way.

**`+0x58` holds only six distinct values across all 66 records**: 4, 11, 22, 45,
60 and 181. That is the signature of a class field rather than a per-weapon
tuning value, and the values are recognisable — 181 ticks is exactly one mission
second, and 90, 60, 45, 22 and 11 are that divided by two, three, four, eight and
sixteen.

### The first shot of a burst arrives after the counting phase alone

A consequence of the two-phase structure, worth stating because it is easy to
lose and it is visible in the capture.

A burst's **first** shot comes after the cadence — the counting phase — and not
after a whole cycle; only the shots after it are separated by the full period.
That front-loads one shot relative to a steady-state model.

It accounts for a discrepancy that would otherwise look like a defect. A
first-principles prediction for one large laser on a cooling-32 chassis gives a
net **2.06** heat per second, assuming the full period from the first tick. The
instrumented run measured **2.19**, and an implementation that fires after the
counting phase reproduces **2.20**. The measurement is the authority and the
steady-state figure is the approximation, not the other way round.

### The full cycle is both fields

The held phase approximates `+0x54`, and the observed cycle approximates the two
fields summed:

| Table index | Held phase | `+0x54` | Observed cycle | `+0x54` + `+0x58` |
| ---: | ---: | ---: | ---: | ---: |
| 13 | 41 | 45 | 94 | **90** |
| 23 | 84 | 90 | 152 | **150** |

An earlier revision proposed that sum on the strength of two points and then
withdrew it, correctly, as a fit without a mechanism. It is reinstated here
because the mechanism is now observed: the cycle is a counting phase of `+0x58`
followed by a held phase of `+0x54`.

### `+0x54` confirmed by a difference test

Evidence type `dynamic`, confidence **`confirmed`**. Source: a capture that held
each weapon on a continuous trigger in turn, on one chassis in one mission.

Measuring an absolute cycle is biased upward, because the frame that crosses the
threshold both fires and resets, so a measured cycle always runs a fraction of a
frame long. **Differencing removes that bias**, and three of the chassis's
weapons share `+0x58 = 60`, so any difference between them is attributable to
`+0x54` alone:

| Weapon | `+0x54` | `+0x58` | Predicted | Measured median | Error |
| --- | ---: | ---: | ---: | ---: | ---: |
| `cerSLAS` | 72 | 60 | 132 | 134 | +1.5% |
| `cerMLAS` | 90 | 60 | 150 | 152 | +1.3% |
| `cerLLAS` | 108 | 60 | 168 | 170 | +1.2% |

| Separation | Predicted | Measured |
| --- | ---: | ---: |
| `cerSLAS` → `cerMLAS` | 18 | **18.0** |
| `cerMLAS` → `cerLLAS` | 18 | **18.0** |

Both separations land **exactly** on the predicted 18 ticks, and the residual
offset is common-mode at about +2 ticks — roughly half a frame at the capture's
mean frame delta of 3.6, which is what the quantisation predicts.

**Short-cycle weapons are not measurable this way at this frame rate.** `cMGun`
(22 ticks) and `cSPLAS` (29) have cycles only six to eight times the frame delta,
and the firing loop can emit several shots inside one update, so reset detection
misses shots and the median collapses. Their *modal* intervals of 26 and 30
against predicted 22 and 29 are indicative and no more; the pair difference test
fails outright on them. A capture at a higher frame rate would settle them.

`+0x54` spans a much wider set, and it is drawn from the same family of tick
constants as the rest of the engine: 3,620, 2,534, 2,172, 1,810, 1,448, 1,267,
1,086, 905, 724 and 452 all appear, and 3,620, 1,810, 1,086, 724 and 452 are
already documented as the heat gates, the boost capacity and the boost threshold.
Most are integer multiples of 181. **Durations across this engine are built on
the mission second**, not on arbitrary tick counts.

### Missile launchers do not repeat, and that matters for measurement

The project owner reports that missile launchers fire once per trigger press
while lasers, autocannons and gauss rifles repeat on a held trigger, and
independently reports having fired a laser, missiles and an autocannon. The gap
structure identifies the same split without reference to that account: two table
indices repeat tightly, at 31 of 38 and 34 of 43 gaps within six ticks of the
mode, while two others are irregular and span ten thousand ticks.

Only a held trigger measures the engine. A manually clicked weapon measures the
operator, and any future cadence run should exclude missile launchers rather than
click them.

Two incidental confirmations from the same records, both consistent with fields
already recorded elsewhere: `+0x40` holds a damage value and `+0x44` the heat
added per shot, which is the field the firing loop adds into the heat
accumulator.

## Source identity

- Simulation module: `mercsw.dll`
- SHA-256:
  `0E3D7CCCB004EB7DC9FF8F6E9935AE1A9A71DEE3A69E52DBFD1CF42543662376`
- Weapon update: preferred address `0x1006BC57`
- Representative projectile creator: preferred address `0x1006C554`
- Projectile pool update: preferred address `0x10010EB7`
- Projectile collision/update: preferred address `0x10010F40`
- Weapon-record table: preferred range `0x1009A038` through `0x1009BB07`
- Equipment and ammunition construction: preferred address `0x10030534`
- Per-axis constant-acceleration integrator: preferred address `0x100060A0`
- Per-map gravity global: `0x10090148`
- Evidence type: `static`

## Weapon-class records

The simulation contains 66 weapon-class records with a stride of `0x68` bytes.
The complete 6,864-byte range is initialized in the DLL's `.data` section.
Every recovered cross-reference reads from it; no writer or load-time override
was found. It is therefore a compiled simulation catalog, not a table populated
from `DATABASE.MW2`.

Each ends in an eight-byte identifier such as `cLRM20`, `cSRM6`, `cMGun`,
`erPPC`, or `ArrowIV`. The leading `c` distinguishes the first group of records
from otherwise similarly named later records and is retained here as data, not
interpreted as a faction label.

Confirmed or strongly corroborated fields include:

| Offset | Meaning | Confidence |
| --- | --- | --- |
| `0x04` | representative firing callback | confirmed |
| `0x08` | behaviour flags, **copied whole onto the projectile's `+0x04`**; bit `0x01` gates the firing sound to one a cycle, bit `0x02` ungates it, bit `0x04` is player-selectable, bit `0x10` the lagged seeker and bit `0x80` the beacon | structure confirmed, those five bits named |
| `0x10` | weapon type, `0..=12` | grouping only, see below |
| `0x20` | **repeats while the trigger is held** | confirmed, from `0x1006C45D` |
| `0x28` | **guided: the weapon wants a target lock**, `0`/`1` | confirmed |
| `0x2C` | projectiles/rounds in one firing cycle | confirmed |
| `0x30` | ammunition per ton | confirmed, from `0x10030561` |
| `0x38` | whether the projectile falls under gravity, `0`/`1` | confirmed |
| `0x3C` | projectile speed, world units per tick | confirmed |
| `0x40` | **damage one projectile carries**, copied onto the projectile | confirmed, from `0x1006C87F` |
| `0x44` | heat added to the **firer** per successful firing callback | confirmed |
| `0x48` | **heat one projectile delivers to what it strikes** | confirmed, from `0x1006C88B` |
| `0x4C` | **minimum range**, world units | confirmed, from `0x10005309` |
| `0x50` | **maximum range**, world units | confirmed, from `0x10005309` |
| `0x54` | recycle delay | confirmed |
| `0x58` | intra-cycle firing cadence | confirmed |
| `0x5C` | projectile lifetime | confirmed |
| `0x60` | eight-byte weapon identifier | confirmed |

`+0x10` groups the records into thirteen families - large/medium/small laser,
SRM, LRM, ballistic, PPC, gauss, flamer, torpedo, `ArrowIV`, `NARC` - and pairs
with `+0x14`, `+0x18` and `+0x1C`, which look like resource identifiers. The
grouping is clean and nothing recovered names what consumes it, so it is recorded
as a partition rather than as a meaning.

### `+0x28` is the guided flag, and the Streaks are what prove it

Read 2026-09-06. The field holds `0` or `1` across all 66 records and the
HUD is what names it: the reticle draws a **direct-fire** shape
(`RETICLE`/`RCLTGT`) for a class whose `+0x28` is zero and the **lock**
shapes (`RCLGLOC`, `RCLPLOC`, `RCLNOLK`) otherwise, by the lock bits on the
Mech's `+0xE40` — see [the cockpit HUD](hud.md), *The reticle*. So `+0x28`
is the field that says a weapon is fired at a lock rather than at a
crosshair.

**Nineteen records set it**, and they are exactly the guided missiles:

| Set | Records |
| --- | --- |
| LRM | `cLRM20`, `cLRM15`, `cLRM10`, `cLRM5`, `LRM20`, `LRM15`, `LRM10`, `LRM5` |
| Streak SRM | `cSSRM6`, `cSSRM4`, `cSSRM2`, `SSRM2`, `cInfSSRM`, `InfSSRM` |
| Other guided | `cNARC`, `NARC`, `cTorpedo`, `cArrowIV`, `ArrowIV` |

This table is complete. Everything else is clear: every laser, autocannon,
gauss rifle, PPC, flamer, machine gun and `AMS`, and — the point — the
**plain** SRMs.

**That the plain SRMs are clear and the Streaks are set is what corroborates
the reading.** It is exactly the tabletop rule, and it is a distinction no
other field in the record draws. In particular it is not the family nibble
`+0x10` under another name, which disagrees twice: `cInfSSRM` is family 3
with the plain SRMs and is guided, and `cNUKE` is family 4 with the LRMs and
is not. `mercs_sim::weapons::WeaponClass::guided` carries it and
`weapon_catalog.rs` asserts the set by name.

**What consumes it in the firing path is not read yet** — whether the
original refuses the shot without a lock, fires it unguided, or lets it fly
and steers it. Nor is the lock's own lifecycle: `+0xE40 & 0x40`, `& 0x80`
and `& 0x8000` are named by the HUD's reticle and its lock sounds and
nothing is known about what sets them. And **no projectile in this engine
steers**: `mercs_sim::projectiles` integrates position, velocity and a
constant acceleration and nothing else, so guidance is unbuilt as well as
unread.

### What a lock does to a guided weapon's shot

Read 2026-09-06. **The shot is never refused.** A guided weapon fires with or
without a lock; what the lock changes is whether the projectile carries a
target, and a projectile that carries none flies straight.

**The lock is latched onto the weapon slot when the cycle starts.** Four
creation paths do the same thing (`0x1006D489`, `0x1006D587`, `0x1006D6B3`,
`0x1006D850`), each right after resolving the class:

```text
slot[+0x08] = 2                        /* firing */
slot[+0x24] = class[+0x2C]             /* projectiles left in the cycle */
slot[+0x10] = 0
if class[+0x28] and (mech[+0xE40] & 0x0080):
    slot[+0x18] = mech->[0][+0xDC] & 0x00FF     /* the target's index */
    slot[+0x1C] = mech->[0][+0xDC] & 0x0F00     /* ...and its family  */
else:
    slot[+0x18] = slot[+0x1C] = 0
```

So it is **`+0xE40` bit `0x0080`** - the same bit the HUD's missile-lock
reticle and its lock sound read - that decides, and it is sampled **once per
firing cycle** rather than per projectile. Breaking the lock mid-salvo
therefore does not disarm the missiles already committed.

**Every projectile of the cycle inherits it.** The creator at `0x1006C8A2`
copies the pair onto the projectile beside the damage and the heat payload:

```text
projectile[+0x54] = class[+0x40]       /* damage       */
projectile[+0x58] = class[+0x48]       /* heat payload */
projectile[+0x40] = slot[+0x18]        /* the target   */
projectile[+0x44] = slot[+0x1C]
projectile[+0x50] = the firer
```

### The seeker, `0x10011A5E`

Called per projectile per update with the projectile and its current position.
Read 2026-09-06; the arithmetic below is complete except where it says
otherwise.

```text
if projectile[+0x40] < 0:  return           /* nothing latched */
switch projectile[+0x44]:
  0x0200:  target is an actor
           actor = [0x1025F2E0 + index*4]
           if actor[+0x14] & (2|4):         /* gone */
               projectile[+0x18..+0x20] = 0 ; projectile[+0x44] = 0 ; return
           to = actor[+0x50], [+0x54], [+0x58]
  0x0400:  target is a static object
           record = 0x1025F3E0 + index*0x40
           if word[record] & 4:             /* destroyed */
               projectile[+0x18..+0x20] = 0 ; projectile[+0x44] = 0 ; return
           to = 0x1005FC4F(record[+0x04])
  default: return

to -= position
d   = |to|                                  /* 0x100461FE */
if d <= 100.0:      projectile[+0x48] |= 0x8000       /* arrived */
to /= d                                     /* a unit vector */
if d < 3000.0:      to *= 0.95
v = normalise(projectile[+0x0C], [+0x10], [+0x14])    /* 0x1004640B */

if projectile[+0x04] & 0x10:                /* the lagged arm */
    k = float(frame_delta_ticks * 4 * 0xB5)
    a += ((to - v) - a) * k       per axis
else:
    a  =  to - v                  per axis
```

**The steering is an acceleration, not a turn.** `projectile[+0x18]`, `+0x1C`
and `+0x20` are the acceleration triple the pool's own integrator reads
(`0x10011141` feeds them to `0x100060A0`, the movement kernel's per-axis
helper), so a seeker writes them and the ordinary integration does the rest.
The ordinary arm's law is pure pursuit with a damping term: the unit vector to
the target less the unit vector the projectile is already flying along, which
is zero when it is already pointed at the target and at most `2` when it is
flying away.

**A dead target drops the lock rather than the shot**: the acceleration is
zeroed and `+0x44` cleared, so the missile carries on ballistically from
wherever it was.

**When it runs, and what reads the arrival** (read 2026-10-14, wave 5's F6,
in both builds). The projectile update (16-bit, its seeker call at
`0x10011821`; 8-bit `0x1000BB20`, the call at `0x1000C15F`) calls the seeker
**last**, after the impact, the ground test and the expiry, so its
acceleration steers the next update's move; and only while the shot carries
a target family (`+0x44 != 0`) **and its `+0x30` is above zero**. `+0x30` is
the shot's elapsed ticks (corrected 2026-10-15, wave 5's M6; this paragraph
said nothing in the pool writes it again): the creator seeds it with the
firing slot's `+0x10`, the cadence remainder (`0x1006C855`), and the pool's
walk adds the frame's delta to it and takes the delta off `+0x34` **before
it calls the update** (16-bit `0x10010EFC`–`0x10010F1A`, 8-bit
`0x1000BAEC`–`0x1000BAF7`). So `+0x30` is above zero at every update but a
zero-tick frame's, and **the gate never shuts in practice**; this project
steps one tick and needs nothing for it.

**The arrival flag has a consumer** (corrected: this document said none).
The update's head reads the shot's node position and builds the segment
from `+0x24` (the position the last update left) to it, the move the last
update made, for the world ray. A shot whose `+0x48` carries `0x8000`
(16-bit `0x10010FE0`, 8-bit `0x1000BC06`) is taken as hit **in place of the
world ray**, at its node's position, so the move that brought it within 100
units of its target's position is never tested. **What it hits is not the
target** (read 2026-10-15, M6, both builds): the struck descriptor is
`0x1005A6E1(actor->[0x40])`, the descriptor of the chassis's top node, key
0, which is the `DUMMY` placement every chassis opens with, outside its
model states (`OBJ\0 +0x34` low word `0x70` on 123 of the 124 chassis and
`0` on `WARHAWK`, in both archives); the `OBJ\0` handler stamps that word
into the descriptor's `+0x02` (`0x10070BCA`), and only the model-state
parts are given the actor flag `0x100`, the actor index and the section tag
(`0x1001EDE8`–`0x1001EE15`). The hit dispatch (`0x100111A5`, 8-bit
`0x1000BDCF`) tests `+0x02` for `0x100`, then `0x200`, `0x50` and `0x400`,
and the top node is none of them, so the shot dies with its terminal effect
where it stands (`0x10011D40`, spawn flag set) and **no heat, damage or
beacon reaches the actor**. For a static the descriptor is the static's own
(`0x1005FC1D`, flagged `0x200` when it was registered), and the arrival
strikes it as a ray would (`0x10013010`). **The point steered at** is the
actor object's position (`+0x50..+0x58`), its body origin, or a static's
`0x1005FC4F`. All three are built under `RULE` version 25
(`projectiles::Aim::Position`, `MissionRuntime::missile_aim`): [ADR
0051](../decisions/0051-a-lock-for-any-launcher.md), its M6 section.

**The 8-bit seeker**, `0x1000C370`, is the same law in 16.16 fixed point
with two differences: the distance is the octagonal estimate
`(4·max + mid + min) / 4` of the three axis gaps, and **there is no near
scale**: the 16-bit build's `0.95` inside 3,000 units is absent. Its arrival
is the same 100 units, and the lagged arm's gain is
`frame_delta / 0x2D4` there. The velocity's unit vector is taken with the
same estimate (the normaliser `0x100348D0`), so the two terms of the law are
both up to 13 per cent long off the axes.

**A missile that turns round is left crawling, under either law** (wave 5,
MC7): the steering is the unit vector to the target less the unit vector
along the flight, so it only ever turns a shot. A missile that overshoots is
braked while it turns and, once pointed at its target, is not accelerated
again; it creeps on at the speed it had left, about a unit a tick. The lofted
salvos that hover over a light Mech do so under the 8-bit law as often as
under the 16-bit one, so the near scale is not what strands them
(`mercs-sim`'s `a_missile_that_turns_round_is_left_crawling_under_either_law`;
the counts in [the comparison](../wave5/missile-aim-comparison.md)).

**The same crawl is what a pilot sees as a missile hanging after a miss**
(round nine's missile-hang, the owner's "Streak SRMs will sometimes sit
still in space after having just missed a target for multiple seconds before
disappearing"). Against a target that crosses the line the pursuit lags it,
the missile passes a few metres off, turns round and crawls under a unit a
tick until its life ends: a Streak's 543 ticks (3.0 s), an LRM's 724. Nothing
in either build's update removes a slow missile (the update is the impact,
the ground below `y = 0`, the expiry, then the seeker), so the original's
missiles hang the same way. Counted on `sig2scn1` with a light and a medium
Mech walked across the line, Streak 6 and Streak 2 at 60, 120 and 200 m
(`mercs-app`'s `missile_aim_comparison::streaks_at_a_crossing_target`, 192
missiles a cell): standing, 192 of 192 strike under every preset and aim;
crossing at 8 units a tick, 13 to 29 strike and 157 to 172 hang, 1.6 s each
on average; at 15 units a tick, 83 to 106 strike and 46 to 69 hang, 1.1 s
each. Classic and Enhanced, and the original's aim and the sphere's centre,
agree within a few missiles: the hang follows the seeker's law, not the aim
point.

**Enhanced lets go of a missed target** (`RULE` 94, [ADR
0163](../decisions/0163-a-missed-missile-lets-go-enhanced.md); the owner's
"a miss lets go"; Classic keeps the crawl above). Where the seeker runs, a
guided shot whose target is more than 90 degrees off its flight (velocity
and the vector to the point it steers at with a negative dot product)
drops the lock as a dead target's missile does in both builds, its
acceleration zeroed and its target cleared, and flies on straight at the
velocity it had, ending as any unguided shot does: on what it strikes, the
ground, or its expiry (`mercs_sim::missile_let_go`,
`projectiles::guide`). Every shot that carries a target takes it (LRM,
Streak, NARC, torpedo, Arrow IV); a net game's client draws others'
missiles letting go the same way (`net_shots`). In the same census under
Enhanced at 8 units a tick, 3 and 4 missiles hang where 172 and 160 did;
those that passed fly on 88 to 118 m on average, most into the ground. At
15 units a tick 46 to 66 still crawl, 1.1 s each, behind a target they
never pass: a slow chase at under 90 degrees, which the rule does not
release.

**Enhanced leads a moving target** (`RULE` 100, [ADR
0199](../decisions/0199-locked-lrms-against-dumbfired.md); the owner's
"Enhanced leads the target"; Classic keeps the pursuit above). Where the
seeker takes its point, an actor's velocity (its integration's, the triple
the AI's lead `0x10005CAA` reads) times the shot's time to go (the range
over the closing speed, or over the shot's own speed where it is not
closing, at most its remaining life) is added to the point it steers at,
every update; the pull, the let-go and the arrival then see the led point
(`mercs_sim::missile_lead`, `projectiles::steer`). A static, a thrown part
and a standing actor are steered at where they are, the same to the bit.
Every guided shot takes it, an AI's too; a net game's client leads others'
drawn missiles by the velocity it poses their targets with (`net_shots`).

**What a pilot can make of it: the lofted shot.** Nothing in either build
programs a climb. A missile leaves along the aim (the convergence point of
its cycle), and from its first update the seeker turns it toward the target
with at most one unit per tick squared across its path at the LRM's 100
units a tick, a turning radius of about 100 m that grows as the angle to the
target shrinks, losing speed as it turns (the damping term is along the
velocity). So a salvo launched with the torso pitched up climbs before it
turns down onto a target behind a crest, and one launched level flies the
line the crest blocks. **The torso's pitch limit is not the original's
either**: the control update applies no clamp to the tilt (the pan has the
chassis's `MGEO` limit), and the full scale this project's controller gives
the tilt, 90 (45 degrees of aim), is its own
(`mercs_app::controller::DEFAULT_TORSO_TILT_RANGE`). **A lock is needed only
as the cycle opens** (the latch above): pitching the torso past the cone's
16 degrees after the trigger drops the lock bit but not the target the cycle
latched, so the owner's "lock first, then as you launch, aim your mech's
torso upwards aggressively" keeps every missile of the salvo guided. A
beacon's lock does not care for the cone at all.

**The ground stops a shot only below `y = 0`** in both builds: the 16-bit
test asks the support only for a shot under `[0x10087170]` (zero) and
strikes it more than 25 units under that support; the 8-bit build
(`0x1000C07C`) asks `0x100115D0` only for a shot below zero and strikes it
anywhere under the support, with no margin. A raised surface stops a shot
by the collision pass, as a building does, and in this project the ground
relief's tiles are scenery colliders built round every live shot.

**The projectile's `+0x04` is its class's `+0x08`, copied whole** at
`0x1006C846`, so the seeker's two arms are selected by an authored bit. Bit
`0x10` is set on **`cTorpedo` and nothing else** in the whole catalog, which
is why the lagged arm is a curiosity rather than the main path: every LRM and
every Streak takes the plain arm. Its gain still reads as
`frame_delta_ticks x 724`, far too large for the first-order lag the
expression otherwise describes, and with one record behind it that is left as
read rather than chased.

Bit `0x80` of the same word is set on **`cNARC` and `NARC` and nothing else**,
and it is the beacon: see *The lock's lifecycle* below.

### The lock's lifecycle, `0x1006D794`

Read 2026-09-06, and complete. The update runs once per Mech update on the
Mech, whose object is `mech->[0]`.

```text
if obj[+0x10] == 2 and obj[+0x1B4] != 0 and (mech[+0xE40] & 0x0080):
    return                                   /* an established lock is kept */

mech[+0xE40] &= ~0x0080                      /* else it is re-earned each update */
slot  = mech[+0x54] + mech[+0xDE0] * 0x40    /* the selected weapon */
class = catalog[slot[+0x04]]

if mech[+0xDE0] == -1                        /* no weapon selected        */
   or obj[+0xDC] == 0                        /* no target handle          */
   or obj[+0xDC] & 0x1000                    /* the handle's invalid bit  */
   or obj[+0xDC] & 0x0100
   or class[+0x28] == 0:                     /* not a guided weapon       */
       mech[+0xE40] &= ~0x8000
       mech[+0xE40] &= ~0x0040
       return

if obj[+0xDC] & 0x0200:                      /* the target is an actor    */
    target = actors[obj[+0xDC] & 0xFF]
    if target[+0x20][+0xE42] & 1:            /* it carries a beacon       */
        mech[+0xDBC] = 0
        mech[+0xE40] |= 0x0040 | 0x0080 | 0x8000
        return                               /* an instant, full lock     */

d       = obj[+0x50..+0x58] - obj[+0xC8..+0xD0]
in_band = not inside(d, class[+0x4C]) and inside(d, class[+0x50])   /* 0x10015760 */
if in_band:
    yaw   = wrap180(wrap180(obj[+0xD4] - obj[+0x60] % 360) - obj[+0x6C] % 360)
    pitch = (mech[+0x1C] + obj[+0xD8]) % 360
else:
    yaw = pitch = 17.0                       /* one degree outside the cone */
    mech[+0xE40] &= ~0x8000

if in_band and |yaw| < 16.0 and |pitch| < 16.0:
    mech[+0xE40] |= 0x8000                   /* inside the cone this instant */
    if not (mech[+0xE40] & 0x0040):
        mech[+0xE40] |= 0x0040               /* start acquiring              */
        mech[+0xDBC] = 362
    elif mech[+0xDBC] <= 0:
        mech[+0xDBC] = 0
        mech[+0xE40] |= 0x0080               /* the lock is made             */
    else:
        mech[+0xDBC] -= frame_delta_ticks
else:
    mech[+0xE40] &= ~0x8000
    if mech[+0xE40] & 0x0040:
        mech[+0xDBC] += frame_delta_ticks    /* and it decays back           */
        if mech[+0xDBC] >= 362:
            mech[+0xE40] &= ~0x0040
```

**Three bits, and they are three different things.**

| Bit | Meaning | What reads it |
| --- | --- | --- |
| `0x0040` | acquiring, or holding: the dwell counter is live | the lock sound `0xE0`, `MECBYHLX` |
| `0x0080` | **the lock is made** | the firing path's latch, the sound `0x113` `MECXLOCK`, the HUD's `RCLGLOC` |
| `0x8000` | inside the cone *this instant* | the HUD's `RCLPLOC` |

So the HUD's three reticle states are not three thresholds on one quantity;
they are the instantaneous aim, the dwell in progress, and the lock itself.

**The two sounds are read to their arms** (2026-09-07) and built: they are
the player pass's, `0x10017CF9` and `0x10017D4C`, one said as the dwell starts
and one when it lands, each latched, the lock one additionally waiting for the
selected slot's `+0x08` to be `1`. See [hud.md](hud.md), *The player pass's own
sounds*, for the arms and the pans.

**The dwell is 362 ticks, which is exactly two seconds** at the simulation's
181 ticks a second, and it passes the `trunc(181 x s)` tick-family check this
project applies to every recovered duration. It **counts back up** while the
aim is off rather than resetting, and the lock is only dropped when it has
decayed the whole way, so a glance away does not cost the pilot the two
seconds again.

**The cone is +/-16 degrees on both axes**, and the out-of-band sentinel is
`17.0` — one degree outside it, which is what makes the sentinel legible as a
sentinel rather than a magic number.

**The band is the weapon's own** `+0x4C` and `+0x50`, the minimum and maximum
range already recovered above: a target inside the minimum cannot be locked,
which is why the LRMs' 3,000-unit minimum matters twice.

**A beacon locks instantly.** `+0xE42` bit `1` on the target's Mech skips the
band, the cone and the dwell together. It is set at projectile impact
(`0x10011213`) when the striking projectile's `+0x04` carries bit `0x80` — and
that bit comes from the class's `+0x08`, which sets it on **`cNARC` and `NARC`
and nothing else in the catalog**. So the NARC beacon is authored, recovered,
and does exactly what the tabletop rule says.

**The beacon, both builds, and built** (read 2026-10-14, wave 5's F6). The
8-bit lock update tests the same bit before the band (`0x100617C8`–
`0x100617E4`: `or 0x80C0`, the dwell zeroed, return). The setter: on an
impact whose node is an actor's (`[node+2] & 0x100`), the 16-bit update at
`0x10011204` and the 8-bit at `0x1000BE06` test the projectile's `+0x04`
for `0x80` and set the struck actor's Mech `+0xE42 |= 1`, before the damage;
then the computer speaks to the player alone, line `0x24`, *Narc Lock
Aquired*, when the player fired the shot (the firer `[0x1008EB7C]` against
`[0x100AEA48]`), else line `0x25`, *Enemy has acquired Narc beacon lock*,
when the player is struck. Nothing clears the bit but the writes that set
the whole flags word: at a Mech's initialisation (16-bit `0x1002FAA0`,
`0x1002FDA2`, `0x1005203E`; 8-bit `0x1002256E`, `0x10022759`,
`0x1003C23E`) and the network game's state copy, which packs the word's low
four bits into a message (16-bit `0x100211BE`, 8-bit `0x100174E8`) and
unpacks them into a remote Mech (`0x100216B3`, `0x10017762`). So a beacon is
carried for the rest of the mission. In the compiled table the flag (`+0x08`, both
records `0x85`) and the weapon type `12` pick out exactly the same two
records. **This project did not set the bit until wave 5's F6**
(`MissionRuntime::plant_beacon`), so a NARC planted nothing; a recording made
before `RULE` version 21 replays without it.

**The gate at the head is the AI's** (read 2026-09-30): `obj[+0x10] == 2`
is an AI actor and `obj[+0x1B4]` its pilot record's lock percentage, so an
AI's lock, once its own roll has made it, is kept for its life. An AI never
reaches the dwell below: its control update zeroes its `+0xDC` just before
this runs. See project notes, *The AI's
missile lock*. **Still unread**: the meaning of the `0x0100` family bit the
handle is rejected for.

**The lock asks the world nothing, in either build** (read 2026-10-13, for
the owner's report that a lock is made through terrain). The 16-bit update
calls the range test `0x10015760` twice and the C library's `fmod` and
`fabs`, and nothing else. The 8-bit build's counterpart, `0x10061740`
(the same update in 16.16 fixed point: the range compared squared in
64 bits, inline; the dwell `0x16A`; the out-of-band sentinel `0x100001`,
one sixty-five-thousandth of a degree outside the cone; the handle refused
on `0x1000` and `0x0100` together by `test dh, 0x11`), calls nothing at
all. Its inputs come from the contact refresh: the target's position
(`obj[+0xC8..+0xD0]`) and the bearing and elevation (`+0xD4`, `+0xD8`),
written by the per-family validators under `0x10067668`, which call table
readers and the distance and angle arithmetic (`0x10067CFF`) and no world
query either (see [sensor-contacts-and-target-lock.md](sensor-contacts-and-target-lock.md),
*Named negative results*). The world ray, 16-bit `0x10018AD5` and 8-bit
`0x10011930`, has seven call sites in each build: the aim ray
(`0x1006DC4A`, 8-bit `0x10061A50`), a projectile's step, the AI's fire gate
`0x10005050` and four of the AI's avoidance probes; none is on the lock's
path. The firing path samples bit `0x0080` once per cycle; the one ray it
casts (`0x1006C838`, for a firer that is not the local player) refreshes
that firer's aim distance, and its answer is discarded. So **a target behind a hill or a building is locked, held and
fired at as one in the open is**, in both builds; the only sight the lock
ever has is the one `TARGET_AT_RETICLE` implies, by picking the first thing
the reticle ray meets, and a target taken by cycling has none. The Enhanced
ruleset adds a sight line ([ADR 0051](../decisions/0051-a-lock-for-any-launcher.md),
its sight-line section).

### `+0x20` is repeat-on-hold, and it has its own branch

The firing loop reaches `0x1006C454` when a cycle's projectiles are exhausted:

```text
if slot+0x24 != 0:        still emitting, stay in the firing state
if record+0x20 == 0:      fall out - one cycle per trigger press
if no trigger byte held:  fall out
otherwise:
    slot+0x10 = now                  ; the recycle timestamp
    slot+0x08 = 3                    ; the auto-repeat recycle state
    slot+0x24 = record+0x2c          ; reload the cycle
```

There are exactly **two** ways into the firing state and the difference between
them is the whole of the field. From state 1, ready, at `0x1006BF6A`, gated on bit
0 of object `+0xE40` - a latch set on entry and cleared only by the
trigger-release path at `0x10005C21`, so it is an **edge**. From state 3 at
`0x1006C180`, when the recycle has elapsed and a trigger byte is still held - no
latch, so it is a **level**. A record with `+0x20` zero never reaches state 3.

The split it produces is by family, and nothing about the field's position implies
that grouping: every laser, autocannon, machine gun, flamer and `AMS` repeats;
every LRM, SRM, streak SRM, `NARC`, `ArrowIV` and torpedo - and **gauss and both
PPCs** - does not. The project owner had reported gauss as repeating; the field
says otherwise, and a 724-tick recycle emitting one projectile is close to
indistinguishable from a click at four-second intervals, so the code is taken as
the authority and the discrepancy is recorded rather than resolved.

### `+0x4C` and `+0x50` are the offered range band, and they re-fix the world unit

The AI's weapon selection calls a four-way classifier at `0x10005309`:

```text
distance = ai + 0xC0
if distance <  record+0x4C:  return 3      ; inside the minimum
if distance <  record+0x50:  return 2      ; in the band
if distance == record+0x50:  return 1      ; exactly at the maximum
                             return 0      ; beyond it
```

and its one caller accepts `1` and `2`. So `+0x4C` is a minimum range and `+0x50`
a maximum, both in world units.

**`+0x50` is BattleTech's long range at thirty metres to the hex and a hundred
units to the metre, exactly, on every record whose tabletop figure is
unambiguous** - twenty-one of them, with no tolerance:

| Record | `+0x50` | Hexes | `hexes x 30 x 100` |
| --- | ---: | ---: | ---: |
| `SLAS` | 9,000 | 3 | 9,000 |
| `MLAS` | 27,000 | 9 | 27,000 |
| `LLAS` | 45,000 | 15 | 45,000 |
| `PPC` | 54,000 | 18 | 54,000 |
| `erPPC` | 69,000 | 23 | 69,000 |
| `AC2` | 72,000 | 24 | 72,000 |
| `AC20` | 27,000 | 9 | 27,000 |
| `LRM20` | 63,000 | 21 | 63,000 |
| `cerLLAS` | 75,000 | 25 | 75,000 |
| `cerSLAS` | 18,000 | 6 | 18,000 |

The previous session fixed one world unit at a **centimetre** from the gravity
constant. This arrives at the same figure through the weapon table and the
tabletop rules, which share nothing with gravity. Two independent derivations of
one unit is the strongest anchor this project has.

`+0x4C` is zero for everything except the LRMs, which hold `3,000`, the Clan
SRMs and Streaks (`cSRM6` to `cSSRM2`, records 4 to 9), which hold `3,000` too,
and `SSRM2`, which holds `25` (`only_the_long_range_missiles_carry_a_minimum_range`
lists all fifteen). A minimum range on long-range missiles is the tabletop rule,
which corroborates the field; the *value* does not convert the
same way, since the tabletop minimum is six hexes and `3,000` units is thirty
metres rather than a hundred and eighty. The gate is reproduced and the constant
is recorded as authored.

**The band is not the projectile's reach.** `range_units` - speed times lifetime -
is how far the shot can physically get, and the two differ: a flamer is offered
inside 9,000 units and its projectile lives to 10,860.

**What the shot does past that band.** In both builds all of its damage, to the
end of its life. **A departure above them, Enhanced's** (`RULE` 160, ADR 0335):
a straight line less from the band's far edge to nothing at twice it, a PPC's
splash with it (`mercs_sim::range_falloff`). And the band is where the AI is
offered a weapon; under Enhanced it answers who hit it from past it with a
laser, a PPC or a Gauss rifle (`RULE` 161, `mercs_sim::long_fire`).

### `+0x40` and `+0x48` are the two payloads a projectile carries

The projectile creator settles what the record's three floats are for, because it
copies exactly two of them onto the projectile it is building and leaves the third
behind:

```text
; 0x1006C87F and 0x1006C88B
projectile+0x54 = record+0x40      ; damage
projectile+0x58 = record+0x48      ; heat delivered to what it strikes
```

`+0x44` is not copied. It is the **firer's** heat and it is spent at the firing
end, where the AI's own heat projection reads it at `0x10005B4D`. So the record
carries three payloads and the projectile carries the two that travel.

**`+0x48` is non-zero on exactly six of the sixty-six records**, and nothing about
the field's position implies the set: both flamers at `3`, all three PPCs at `3.5`,
and `cNUKE` at `50`. Those are the weapons that cook a target.

**The flamers are what settle it.** Their `+0x40` is **zero** — a flamer carries no
damage at all — so `+0x48` is the whole of what a flamer does to what it hits. Any
other reading of the field leaves both flamer records with no effect whatsoever,
which is not what a flamer is.

This closes an item that had been open for several stages as "an impact delivers
heat to its target, and which field supplies the amount is unidentified". The
answer was a field the earlier sweep had listed as having no traced reader, and it
has two: the creator that copies it and, before that, the construction at
`0x100305BB` that caches it on the ton record.

### The clan and Inner Sphere records differ mostly in range

Forty of the sixty-six share their entire firing cycle with another record and are
separated only by `+0x4C` and `+0x50`: `cLBAC2` reaches 90,000 where `AC2` reaches
72,000, and `cLRM20` and `LRM20` are otherwise identical. The consequence for a
rebuild is concrete - **a `WeaponClass` does not identify its record**, so a
caller that wants a weapon's name has to carry the catalog index rather than
search for a matching set of fields.

The names at `0x60` and the characteristic ammunition values establish the
record identities independently of field position. For example, `cLRM20` has
20 projectiles per cycle and 6 rounds per ton, while `cLRM5` has 5 and 24.

## Ammunition

**All of it is recovered, capacity included.** Two functions resolve a slot's bin
identically and agree on every rule, and a third fills it:

```text
; 0x1006C59B in the firing callback, and 0x1000603C in the AI's availability check
bin = (slot+0x20 < mech+0x1A0) ? mech + slot+0x20 * 0xDA + 0x1A4 : null

; 0x1006C640, spending a round
if bin == null:       fire                ; an energy weapon
if bin.rounds == -1:  fire                ; unlimited
bin.rounds -= 1                           ; one round per projectile
if bin.rounds <= 0:   empty the ton it came from
```

A callback that cannot fire returns zero, and the cadence loop **cancels the whole
firing cycle** rather than skipping one projectile — which is why a dry launcher
goes quiet instead of stuttering.

### "Energy weapon" is encoded twice, and the two agree exactly

`0x10006032` does not ask a weapon whether it needs ammunition; it hard-codes two
class ranges, `0x14..=0x1B` and `0x33..=0x3C`, and passes anything inside them
without looking at a bin. Those are the two contiguous runs of energy weapons in
the catalog — the clan block and the Inner Sphere block — and **they are exactly
the eighteen records whose rounds per ton at `+0x30` is `-1`**.

Two independent encodings of one fact, agreeing on all sixty-six records. Either
would do; the ranges are what the original tests, so those are what is reproduced,
and a test pins the agreement so a later catalog edit cannot quietly break it.

### The bin's capacity is recovered, and it is where nobody looked

**It is in `mercsw.dll` after all**, at `0x10030534`, in the path that builds a
Mech's equipment out of its `MEK` record. It was missed once and the reason is
worth keeping: the earlier sweep enumerated every reference to the catalog **base**
`0x1009A038` and the offsets each one touched. This code never mentions the base.
It adds the record index to a **pre-offset absolute address** instead:

```text
; 0x10030534 - the ammunition record's linked weapon code gives the class
class    = ammunition_record.weapon_code / 100

; 0x10030553 - two catalog fields, each reached at base + field rather than base
per_ton  = [class*0x68 + 0x1009A068]        ; 0x1009A068 - 0x1009A038 = +0x30
         * [class*0x68 + 0x1009A064]        ; 0x1009A064 - 0x1009A038 = +0x2C

; 0x10030736 - accumulated into the class's bin, one ammunition record at a time
bin.rounds += per_ton
```

**So the arithmetic this project inferred was right, cycle factor and all**, and it
is now read rather than believed:

```text
rounds = rounds_per_ton x projectiles_per_cycle x tons
```

The `tons` term is not a field. The construction walks the configuration's
ammunition records and adds one per-ton figure for each, so `tons` is the count of
records naming that class — one per critical slot, which is what the archive lists
and what the lab documentation says about `slot_cost`.

**A grep for a table's base does not find every reader of that table.** The
compiler folds a constant field offset into the absolute address, so a reader of
`+0x30` can be a reference to `0x1009A068` and nothing else. Enumerating references
to `base` finds the code that computes a record pointer; it misses the code that
reads one field and never needs a pointer at all. Enumerating the *range* would
have found it.

### The bin's own layout, and what `+0xD6` points at

The construction and the firing path together give the whole structure. A Mech
carries two parallel arrays:

| Where | What | Stride |
| --- | --- | --- |
| `mech+0x5C`, one per `MEK` ammunition record | the **ton record** | `0x20` |
| `mech+0x1A4`, count at `mech+0x1A0` | the **bin**, one per weapon class | `0xDA` |

A ton record holds the class at `+0x00`, the per-ton figure at `+0x02` as a word,
the record's own ammunition code at `+0x04`, and three floats copied straight out
of the catalog — `+0x40` to `+0x08`, `+0x48` to `+0x0C` and `+0x44` to `+0x10`.

A bin holds the class at `+0x00`, the running total at `+0x02` as an `i32`, the
number of ton records feeding it at `+0x06`, a cursor into them at `+0x0A`, the
list of their indices from `+0x0E`, and at **`+0xD6` a pointer to the ton record it
is currently drawing from**. That is the open question this document carried: not
the critical slot being marked spent, but the current ton.

Spending a round at `0x1006C684` moves both:

```text
bin.rounds -= 1
if bin.rounds <= 0:            current_ton.remaining = 0
if current_ton.remaining > 0:  current_ton.remaining -= 1
else:
    current_ton.remaining = 0
    bin.cursor += 1
    if bin.cursor == bin.ton_count:   bin.cursor -= 1        ; the last ton, stay
    else:
        bin.current = ton_records[bin.slots[bin.cursor]]
        bin.current.remaining -= 1
```

**The total is the whole of what a firing decision reads.** Since 2026-09-14
this project also tracks physical records for cook-off, forced section loss and
mission return. Empty bins are removed from the returned MEK while surviving
partial bins refill on the next launch; see [Combat return](campaign-combat-return.md).

### The per-ton figure is stored in sixteen bits, and it never matters

`0x10030571` writes the product as a **word** and `0x10030739` reads it back
**signed**, so a class whose per-ton figure reached 32,768 would wrap negative and
turn a full bin into an empty one. Nothing comes near: the largest in the catalog is
`cAMS` at 480, and across the archive's 663 ammunition records the largest a
shipped configuration actually feeds is smaller still. The narrowing is
unobservable and is not reproduced — a test pins that so a later edit cannot walk
into it.

### A negative rounds-per-ton is not the unlimited sentinel

The eighteen energy records hold `-1` per ton, and the construction applies the same
product to every class without a sign test: a flamer's cycle of ten would give
`-10`, and `-10` is not the `-1` the firing path compares against. Such a bin reads
as **empty**, not infinite.

Nothing builds one, because an energy weapon resolves a null bin and never asks —
and because no ammunition record in the archive names an energy class, measured
across all 663. But the two facts are separate and the gate is what joins them: it
is load-bearing, not an optimisation, and a guard that mapped `-1` to "unlimited"
would be an invention failing in the direction that flatters the player.

### Three cases, not two

A slot either needs no bin, has one, or needs one the chassis does not carry. The
third is not the first: a chassis whose ammunition failed to resolve would
otherwise get **infinite** rounds, which flatters the player silently. The AI's own
availability check keeps them apart — it passes an energy class unconditionally and
refuses anything else without a live bin — and the firing path is reproduced the
same way.

## A salvo is one launch noise, not one per missile

Read from `0x1006C1A5`–`0x1006C454` on 2026-09-07, after the owner reported the
LRM launch sound replaying through a salvo. It was.

The firing callback runs once per projectile, and its sound block is gated by a
**one-shot global**, `[0x100B1958]`, which has exactly one setter and one
clearer:

```text
0x1006C1A5:  if slot[+0x24] <= 0:            done          /* nothing left in the cycle */
0x1006C1BB:  if slot[+0x24] == class[+0x2C]: [0x100B1958] = 1
                                                           /* the cycle's first projectile */
...
0x1006C2C2:  if class[+0x08] & 1:
0x1006C2C9:      if [0x100B1958] == 0:       skip the sound
0x1006C2E3:      [0x100B1958] = 0                          /* and take it */
0x1006C2D8:  else if class[+0x08] & 2:       take the sound /* ungated */
0x1006C2DD:  else:                           skip the sound
```

So the gate is raised only while the slot's remaining count still equals the
class's whole cycle — the projectile the cycle started with — and the sound
lowers it as it plays. **Every later projectile of the same cycle finds it down
and is silent.**

### The corpus resolves all three arms

All 66 records read out of the image at `0x1009A038`, stride `0x68`, field
`+0x08`:

| Arm | Records | What it means |
| --- | ---: | --- |
| bit `0`, gated | **64** | one sound per firing cycle |
| bit `1`, ungated | **2** — `cAMS` and `AMS` | one sound per projectile |
| neither | **0** | silent; unreachable in shipped data |

The two exceptions are the right ones: an anti-missile system empties
twenty-four rounds a cycle and is meant to be a continuous rattle, and they are
also the only two records carrying `REFUSE_SAME_RESOURCE` in the options word —
the thing that stops twenty-four identical requests stacking. They are the same
two the [player-selectable bit](#weapon-class-records) excludes.

### What it reaches

Every multi-projectile class, not only the missiles. Both `LRM` families fire
five to twenty a cycle, the `SRM`/`SSRM` families two to six, all six pulse
lasers two, `Torpedo` and both `Inf` launchers two, and the flamer **ten**. A
single-projectile weapon is unaffected: its only projectile is always its
cycle's first.

### What this project builds

`WeaponClass::sound_once_per_cycle` carries the bit, transcribed per record
alongside the rest of the catalog, and `classic_shot_is_heard` is the three-arm
predicate. Both sound sites ask it — the placed request and the player's
cockpit-panned one — so a salvo is one noise in either view.

The predicate the gate needs was **already here**: `FiredShot::first_of_cycle`,
computed as the count the cycle had before this projectile left it being a whole
multiple of the class's cycle, and until now read only by the muzzle light. It
generalises the original's equality test to an update that emits more than one
cycle's worth, which is the same answer wherever the original can be asked.

## Weapon groups, and what firing one actually does

**Three groups, and firing one does not fire it all at once.** The weapon update
dispatches on five distinct input bytes on the control block at object `+0x4C`,
and they are separate commands rather than parallel triggers:

| Byte | Command |
| --- | --- |
| `+0x25` | fire the currently selected weapon, held |
| `+0x28` | fire group 0 |
| `+0x29` | fire group 1 |
| `+0x2A` | fire group 2 |
| `+0x2D` | **fire every ready weapon at once**, `0x1006D615` — the alpha strike |

Each of the three group branches does the same two things, at `0x1006BE13`,
`0x1006BE6F` and `0x1006BECC`:

```text
if the fire latch (object +0xE40 bit 0) is already set:  nothing
set the latch
if 0x1006CFF2(mech, group):        ; select into the group
    0x1006D4F2(mech)               ; open every ready weapon of the group (corrected below)
```

**The latch is what makes this one sweep per press.** It is set here and
cleared only by the no-command branch at `0x1006C021`, which also advances the
cursor one step within its group (`0x1006CC81(mech, 0)`), so holding a group key
down fires once. **Corrected 2026-12-07 (ADR 0241)**: this section and *There
is no fire this group at once* below read `0x1006D4F2` as firing one weapon and
tapping as walking the group. `0x1006D4F2` loops (`jne 0x1006D51E` at
`0x1006D5FF`) and opens the cycle of every ready weapon of the cursor's group;
see that section's correction.

### The fifth byte is an alpha strike, and it is a player command

Read 2026-09-11, and it corrects a claim this repository was making. The table
above carried `+0x2D` as "a separate handler" for months, and the combat
handover's heading read *chain fire, not an alpha strike*. **That heading is
right about the three group keys and wrong about the game.**

`0x1006BDC1` dispatches it like the others but on a **one-shot** command that
clears itself rather than on a held key:

```text
if control[+0x2D]:
    if not (mech+0xE40 & 1):        ; the fire latch
        mech+0xE40 |= 1
        0x1006D615(mech)
    control[+0x2D] = 0              ; the command clears itself
```

And `0x1006D615` walks **every** slot and opens a firing cycle on each one
whose phase is ready — which is the same four writes `0x1006D4F2` makes for a
single weapon, applied to all of them in one pass:

```text
for slot in 0 .. mech+0xDDC:
    if slot+0x08 != 1:  continue            ; ready only
    slot+0x08 = 2                           ; firing
    slot+0x24 = record+0x2C                 ; the per-cycle projectile count
    slot+0x10 = 0                           ; the cadence accumulator
    0x10064F91(slot, mech)                  ; the same fire helper the other paths call
    if record+0x28 and mech+0xE40 & 0x80:   ; guided, and a lock is made
        slot+0x18 = target & 0xFF           ; latch the target
        slot+0x1C = target & 0xF00
    else:
        slot+0x18 = 0;  slot+0x1C = 0
```

**There is no heat test, no range band and no ammunition test anywhere in it.**
Every other firing path in the module asks at least one of those; this one asks
only whether the weapon is ready. A pilot who presses it is committing the
whole loadout and taking whatever heat comes.

**The action is `FIRE_ALL_WEAPONS`**, id `0x63` in the action-name table at
`0x10095148`, and the shipped `GAMEKEY.MAP` binds it to **`SHIFT+p`**. The
weapon block of that file, in full:

| Action | Key |
| --- | --- |
| `ADD_WEAPON_TO_GROUP_1` … `_5` | `SHIFT+1` … `SHIFT+5` |
| `TOGGLE_GROUP_FIRE` | `\` |
| `NEXT_WEAPON_GROUP` | `'` |
| `FIRE_WEAPON_GROUP` | `;` |
| `FIRE_CYCLE_WEAPON_GROUP` | `p` |
| `FIRE_ALL_WEAPONS` | `SHIFT+p` |

**This project reproduces all six**, the alpha strike on 2026-09-11 and the
other five on 2026-09-11; see project notes, item 7, and
*The weapon block's other five* below. Its own three group keys — `[`, `]` and
`\`, one per group — stay beside the original's single fire key, because both
reach the same select-advance-fire.

### The weapon block's other five

Read 2026-09-11 through the action table at `0x10095148`, the byte-index table
at `0x1002781E` and the jump table at `0x10027676`.

| Action | Id | Key arm | What the arm does |
| --- | ---: | --- | --- |
| `ADD_WEAPON_TO_GROUP_1` | `0xB0` | `0x10027490` | `0x1006D38A(0)` |
| `ADD_WEAPON_TO_GROUP_2` | `0xB1` | `0x1002749F` | `0x1006D38A(1)` |
| `ADD_WEAPON_TO_GROUP_3` | `0xB2` | `0x100274AE` | `0x1006D38A(2)` |
| `ADD_WEAPON_TO_GROUP_4` | `0xC2` | `0x100274BD` | `0x1006D38A(3)` |
| `ADD_WEAPON_TO_GROUP_5` | `0xC4` | `0x100274CC` | `0x1006D38A(4)` |
| `NEXT_WEAPON_GROUP` | `0xB3` | `0x100274DB` | `+0x2B = 1` |
| `FIRE_WEAPON_GROUP` | `0xB4` | `0x100274F3` | `+0x27 = 1` |
| `FIRE_CYCLE_WEAPON_GROUP` | `0xC6` | `0x100274FF` | `+0x27 = 1` **and** `+0x2B = 1` |
| `TOGGLE_GROUP_FIRE` | `0x62` | `0x100273BC` | `+0x2C = 1` |

**The ids of the last two group-building keys are not contiguous with the first
three**, `0xC2` and `0xC4` against `0xB0`–`0xB2`, so a reading that assumed a
run of five would bind the wrong actions.

**`FIRE_CYCLE_WEAPON_GROUP` has no mechanism of its own.** Its arm sets the
other two commands' bytes and returns. The advance then runs at the head of the
update rather than the tail — `0x1003A4EE` takes it when `+0x27` is also set
and `0x1003B940` when it is not — so one press moves to the next group and
fires *that* group.

**`0x1006D38A(group)`** is the whole of the assignment:

```text
mech = actors[[0x100AEA48]]->[0x20]           ; the local player
slot = mech->[0x54] + mech->[0xDE0] * 0x40    ; the weapon cursor's slot
slot->[0x0C] = group                          ; no bound check, no message
```

**`0x1006CEA4(mech)`, the group advance:**

```text
if mech->[0xDDC] <= 0: return                 ; no weapons
group     = slot[cursor]->[0x0C]
candidate = (group + 1) % 14
while candidate != group and not found:
    for i in 0..14:
        if slot[i] fails any of: carries a weapon, is in `candidate`,
           is not destroyed, record +0x08 bit 2 set:   continue
        mech->[0xDE0] = i;  found = 1;  break
    candidate = (candidate + 1) % 14
```

**Fourteen is the slot count, and it is one of three bounds on the group
field**: `0x1006CFF2` clamps a group to `0..=2` when selecting into one, the
assignment above writes `0..=4`, and this walks `0..=13`.

**`TOGGLE_GROUP_FIRE` and the promotion it governs**, `0x1006BC88`–`0x1006BD71`:

```text
if command[+0x2C]:
    if [0x100A1128]:  [0x100A1128] = 0;  say "Group fire engaged"
    else:             [0x100A1128] = 1;  say "Chain fire engaged"
...
if [0x100A1128] == 0 and mech is the player and command[+0x2B] == 0:
    command[+0x27] = command[+0x25]           ; the trigger becomes the group
    command[+0x25] = 0
```

### There is no *fire this group at once*, and the toggle does not make one

**Wrong: corrected 2026-12-07** (lane r-alpha of world-remake-5 and the
orchestrator's rerun, re-read by lane alpha; ADR 0241). `0x1006D4F2` is a loop:

```text
saved = mech+0xDE0
0x1006CC81(mech, 0)                       ; advance within the cursor's group
first = mech+0xDE0
0x1006D51E:
    if slot[cursor]+0x08 == 1:            ; ready
        slot+0x08 = 2; slot+0x24 = record+0x2C; slot+0x10 = 0
        0x10064F91(slot, mech)
        the lock's latch for a guided class, else zero
    0x1006CC81(mech, 0)
    if mech+0xDE0 != first:  goto 0x1006D51E      ; 0x1006D5FF
mech+0xDE0 = saved
```

so **every group command opens the cycle of every ready weapon of its group**
and leaves the cursor where it stood; the 8-bit build's `0x10061570` is the
same loop. The account below missed the `jne` at `0x1006D5FF`. What it means
for the player's group keys, the held trigger under group fire and
`MERCS_GROUP_FIRE` is a question for the owner (ADR 0241's last section); the
AI's side is `RULE` 119: an AI pilot whose record has a mode presses `+0x27`
(`docs/behavior/ai-weapon-decisions.md`, *The press*). The account as it was:

Read 2026-09-11 on the owner's report that a group key still fires one weapon at
a time with **Group fire engaged**. It does, and that is the module's own
behaviour.

`0x1006D4F2` — what every group command reaches — advances the weapon cursor
with `0x1006CC81` and opens a cycle on **the one slot the advance landed on**.
It has **four callers** and they are the whole of the group machinery:
`0x1006BDAF` for `FIRE_WEAPON_GROUP`'s `+0x27`, and `0x1006BE62`, `0x1006BEBF`
and `0x1006BF1C` for the three group bytes `+0x28`, `+0x29` and `+0x2A`. So
**every group command in the module fires one weapon and steps the cursor.**

The only routine that opens a cycle on more than one slot is `0x1006D615`, the
alpha strike, and it has **one** caller — `+0x2D` — and **no group filter**: it
takes the Mech alone and walks all `+0xDDC` slots. So the module can fire one
weapon of a group, or every weapon on the Mech, and nothing in between.

**`TOGGLE_GROUP_FIRE` changes none of that.** The flag decides only whether the
*held trigger* is promoted into `+0x27`; it is not consulted by the group
commands, which reach `0x1006D4F2` directly whatever it holds. So the toggle is
invisible to a pilot who fires with the group keys and only changes what the
trigger does.

The flag has **four references in the whole module** — three in the toggle and
this one reader — so that promotion is the entirety of what it does. **The
shipped `.data` opens it at `1`**, chain fire, which is the trigger on the
selected weapon; the natural reading of a global as zeroed would have inverted
the trigger's behaviour for every mission.

**And `+0x2B` is never cleared**: two writers, both setting it, no clear
anywhere. One press of `NEXT_WEAPON_GROUP` therefore advances the group on
every update for the rest of the mission and suppresses the promotion for good.
This project makes it an edge and says so.

### A slot's group, and who may be selected

A weapon slot carries its group at `slot+0x0C`, and two helpers read it:

- **`0x1006CFF2(mech, group)`** bounds the group to `0..=2`, returns immediately if
  the cursor is already in that group, and otherwise scans all fourteen slots for
  the first that has a valid class, is not disabled, is in the group, and whose
  **record's `+0x08` bit 2 is set**. It writes the winner to `mech+0xDE0`.
- **`0x1006CC81(mech, fallback)`** advances the cursor to the next slot **in the
  same group** that passes the same tests and **is not the slot it started from**.
  Its second argument is a fallback: non-zero lets it call `0x1006CEA4` when the
  group yields nothing, and the group-fire path passes zero.

`0x1006D4F2` then advances and fires whatever the advance landed on, so the order
for a fresh press is **select, advance, fire** (wrong in its last step: it fires
every ready member of the group, from the one the advance landed on round to
it; see the correction above). A consequence worth stating rather
than smoothing over: against a group of several weapons the select moves the
cursor to the group's first slot and the advance steps past it, so the first shot
comes from the *second* weapon. A group of one is unaffected, because the advance
refuses to return the slot it started from and leaves the cursor where the select
put it.

### Record `+0x08` bit 2 is "a pilot may select this"

Both helpers require it, and **exactly two of the sixty-six records have it
clear**: `cAMS` and `AMS`. An anti-missile system is precisely the weapon a pilot
should never be able to point at anything, and nothing about the bit's position
implies that pair - the corpus does. **Six shipped configurations carry one**
(corrected 2026-12-04, the missiles lane's census of every `MEK`: `ATL01STD`, the
AS7-K Atlas, which 26 missions place; `BHK00STD`, `GRM00STD`, `HOR01STD`,
`RAV00STD` an `AMS`; `EXE02STD` a `cAMS`), where an earlier reading said none
did. The original fires it by itself, never by a pilot's key: see *The
anti-missile system* below.

### Every shipped weapon is in group 0

The group comes from the `MEK` record's mount metadata - the constructor's own
selector, bits 8 through 11 of the second word, clamped to `0..=4`. **1,362 of the
archive's 1,376 weapon records hold `0xFFFFFFFF` there and the remaining fourteen
hold only low values**, so the extracted selector is zero throughout. See
[mek.md](../formats/mek.md).

So on an authored Mech the entire loadout sits in group 0 and one group key
reaches all of it: tapping it walks a Timber Wolf through all ten of its weapons.
Grouping is a Mech-lab decision the archive does not record, and the three-group
machinery is there for a loadout the player builds rather than one the archive
ships.

## Firing-cycle arithmetic

Each Mech has up to 14 weapon slots with a stride of `0x40` bytes. While a slot
is in its firing state, the engine carries a cadence remainder:

```text
cadence_accumulator = prior_remainder + frame_delta_ticks

while cadence_accumulator >= weapon.cadence_ticks
      and projectiles_remaining > 0:
    consumed = firing_callback(...)
    if consumed == 0:
        cancel this firing cycle
        break

    projectiles_remaining -= consumed
    cadence_accumulator -= weapon.cadence_ticks
    heat_input = heat_input + weapon.heat

prior_remainder = cadence_accumulator
```

The loop can emit multiple projectiles during one simulation update and
preserves overshoot. Once the cycle completes, the slot stores the absolute
tick timestamp and enters its recycle state. It becomes ready when:

```text
absolute_ticks - recycle_start_ticks >= weapon.recycle_ticks
```

If the trigger/group remains active after recycling, the slot can return
directly to the firing state; otherwise it becomes ready but inactive.

## Representative timing records

| Identifier | Cycle count | Ammo/ton | Heat/callback | Recycle | Cadence | Lifetime |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| `cLRM20` | 20 | 6 | 0 | 2,534 ticks / 13.921796 s | 11 / 0.060434 s | 724 / 3.977656 s |
| `cSRM6` | 6 | 15 | 1 | 1,448 / 7.955312 s | 60 / 0.329640 s | 543 / 2.983242 s |
| `cMGun` | 1 | 200 | 0 | 11 / 0.060434 s | 11 / 0.060434 s | 57 / 0.313158 s |
| `erPPC` | 1 | -1 | 7.5 | 452 / 2.483288 s | 22 / 0.120868 s | 1,705 / 9.367270 s |

Seconds use the recovered 5,494-microsecond logical tick. `-1` is the stored
ammunition value for this energy-weapon record and is not normalized here.

## Projectile speed and the gravity flag

Both are **recovered**, at `+0x3C` and `+0x38`, and both were recorded as absent
here for several stages. They come out of three instructions in the projectile
creator, which computes the launch state directly from the weapon record:

```text
speed      = f32 at weapon +0x3C
direction  = normalised torso aim
velocity   = speed * direction                     -> projectile +0x0C/+0x10/+0x14
accel.y    = -per_map_gravity * i32 at weapon +0x38 -> projectile +0x1C
accel.x, accel.z = 0                                -> written as literal zeroes
```

**The widths were read off the instructions and not off the decompiler**, which
is the hazard this project has recorded before: `+0x3C` is loaded with
`FLD float ptr` and is genuinely an `f32`, while `+0x38` is loaded with
`FIMUL dword ptr` and is genuinely an `i32`. The decompiler additionally typed
the three velocity stores as integer, and they are `FSTP float ptr`.

### The speed field, and why the reading is safe

`+0x3C` takes twelve values across the 66 records — 10, 20, 70, 80, 88, 100, 150,
220, 240, 280, 300 and 600 — and **a weapon family shares one**, differing only in
lifetime. That is the structural check: there is no reason for all nine lasers to
hold 280 while their lifetimes run 72 to 362 unless the field is the speed and
the pair encodes range.

| Identifier | Speed | Lifetime | Implied range |
| --- | ---: | ---: | ---: |
| `cFLAMER` | 20 | 543 | 10,860 |
| `cMGun` | 300 | 57 | 17,100 |
| `cSPLAS` | 280 | 72 | 20,160 |
| `cerSLAS` | 280 | 90 | 25,200 |
| `cerMLAS` | 280 | 181 | 50,680 |
| `cGAUSS` | 150 | 646 | 96,900 |
| `cerLLAS` | 280 | 362 | 101,360 |
| `cAMS` | 600 | 181 | 108,600 |
| `cerPPC` | 88 | 1,705 | 150,040 |
| `cArrowIV` | 100 | 1,784 | 178,400 |
| `cTorpedo` | 10 | 6,371 | 63,710 |

The ordering is the one a player would expect — a flamer reaches least far, a
machine gun and a small pulse laser next, an `ArrowIV` furthest — and the
autocannons fall in calibre order, all sharing 240 with `cuAC2` reaching 79,440
and `cuAC20` 44,640. `cAMS` is the fastest in the catalog at 600, which is what
an anti-missile system needs to be.

### The gravity flag

`+0x38` holds only `0` or `1`. Ten records set it: `cSSRM6`, `cSSRM4`, `cSSRM2`,
`SSRM2`, `cMGun`, `MGun`, `cNARC`, `NARC`, `cAMS` and `AMS`. Every laser,
autocannon, gauss rifle, PPC and ordinary missile flies flat.

The multiplier is the **per-map** gravity global at `0x10090148`, already
recovered and documented — it is written from scene data by the `BWD` dispatcher
and is not a constant. So a streak SRM falls further on a heavy world, and the
weapon record contributes only the flag.

### The integration is the movement kernel's own

The projectile update calls **one helper three times, once per axis**, passing
that axis's acceleration and writing the velocity back:

```text
position += (delta * acceleration * 0.5 + velocity) * delta
velocity += delta * acceleration
```

That is `0x100060A0`, and it is the same routine the Mech's own movement calls —
so `mercs-sim::movement::integrate_classic_axis` is reused by the pool rather
than a second integrator being written beside it. The `0.5 * a * dt²` term makes
it exact for constant acceleration and therefore step-invariant, which is what
ADR 0008 asks of the fixed step. The agreement across step sizes is analytic
rather than bit-exact: twenty `f32` steps accumulate about 4e-7 of rounding that
one step does not.

### The tension this recovery exposed, and how it resolved

Worth keeping in full, because the recovery's most valuable product was not the
speed field but the contradiction it created.

The earlier stand-in argued 2,000 units a tick from the chassis covering "over
400 units a tick, so a slower projectile is outrun by the Mech that fired it".
The recovered speeds are far lower — 280 for a laser, 10 for a torpedo — while
the movement kernel then measured **527.45** units a tick for a movement-5
chassis at full throttle. On those figures a running Mech outran its own laser
bolt, which cannot be what the original did.

**The movement side was wrong, and it took two corrections rather than one.**
The first restored the throttle's centring, which brought a movement-5 chassis
from 527.45 to 82.4 units a tick and stopped the Mech outrunning its own bolt.
The second, later, corrected the centred control's full scale from `5/32` to
`1/64`: **8.24** units a tick. See [mech movement](mech-movement.md), which owns
both.

The cross-check is worth re-reading against the settled figure, because it is
now comfortable rather than marginal. A Mech at 8.24 units a tick moves at 3 % of
a laser bolt's 280 and 5 % of a `cerPPC`'s 88 — proportions that read as a Mech
and a projectile. At 82.4 it was 29 % of a laser bolt, which passed the test as
stated ("a Mech does not outrun its bolt") while still being implausible. **A
cross-check that only asks for an inequality does not notice a factor of ten
inside it.**

That is what the speed field bought: it was **the first independent cross-check
the movement model had ever had**, and it failed immediately. A quantity that
only ever appears in one subsystem cannot be wrong in a way anything notices.

### Travel time, and a hypothesis the soak does **not** support

A recovered speed makes projectiles slow enough that leading a moving target is a
real requirement, where the near-hitscan invented figure made aim and impact the
same question. At 280 units a tick a shot crosses 10,000 units in 36 ticks and a
`cerLLAS`'s full 101,360 in 362; a Mech at 8.24 units a tick travels some 300
and 3,000 units respectively in that time. The lead grows with range and is
substantial at the long end — though at the settled speed it is three metres at
100 m and thirty at the long end, rather than the thirty and three hundred an
earlier revision of this paragraph claimed.

**The soak does not demonstrate this, and an intermediate measurement that seemed
to was an artefact.** Measured with the recovered projectile speed but *before*
the throttle fix, reference run 0004 landed 731 of 1,150 shots instead of 1,150 —
but only because its stand-in target follows the Mech's own firing line and was
being dragged along at 527 units a tick. With both quantities correct it lands
1,150 of 1,150 again. The figure measured between two fixes meant nothing, and it
is recorded in that run so it cannot be quoted later as though it did.

So travel time remains a **plausible** second explanation for the original's
reported hit-registration behaviour, alongside the standing `observation`-level
lead of a test volume much tighter than the silhouette — and this project has no
evidence separating them. They *are* separable by experiment: travel time misses a
**moving** target and registers on a stationary one, a small volume misses both.
The controlled experiment already specified for the geometry fires at a
**stationary** Mech, so it discriminates them. Run it rather than choosing.

**Run, for this project's own collider, 2026-09-25**
(`projectiles::tests::ppc_bolts_strike_a_standing_mech_every_time`), after
the owner reported PPC bolts going through their target. A Mech-sized box
(8 m across, 11.6 m tall, 5 m deep), bolts aimed at its centre as it stood
when fired, no lead:

| | standing | crossing at 8.24 units a tick |
| --- | --- | --- |
| PPC, 88 units a tick, 100 m | 100% | 0% |
| laser, 280 units a tick, 100 m | 100% | 100% |
| PPC, 300 m | 100% | 0% |
| laser, 300 m | 100% | 0% |

So the rebuild's sweep lets nothing through a standing target, and a
crossing one is missed by flight time alone: a PPC bolt takes 114 ticks
over 100 m, in which the Mech moves 940 units, more than its half-width,
and passes through where it stood. What the owner remembers, the PPC as
the original's most reliable weapon, fits the stale first segment
described below (the entry's previous position is never seeded at spawn,
so a fresh bolt's first sweep runs from where the last one on that entry
died), which this project deliberately does not reproduce. That link is
an inference; what it would take to settle is in the handover.

**A deliberate improvement here is a divergence and should be recorded as one.**
The project owner intends to fix hit registration in the rebuild rather than
reproduce it. That is a legitimate choice and a different kind of decision from
everything else in this document: it wants an ADR naming what the original did
and what Classic does instead, so a future reader cannot mistake the improvement
for a recovery. See ADR 0007, which draws the same line for frame-rate artefacts.

## Projectile pool

The main projectile pool has 255 entries with a stride of `0x6C` bytes. For
each active entry, every update:

```text
elapsed_ticks   += frame_delta_ticks
remaining_ticks -= frame_delta_ticks
```

**A projectile has two deaths, and only one of them is an impact** (read
2026-09-05, `0x100116F5`–`0x100117FA`). The update sets a hit flag when the
segment meets a target, and — if no target was met — when the shot has gone
into the ground: a new height under `[0x10087170]` (zero, the ground plane's
own) asks the support query `0x100186B1(x, y, z)` for the surface under the
shot, the same query the physical update asks under a foot, and a shot more
than `[0x10087174]` (twenty-five units) below that support has struck. Either
way the death routine `0x10011D40` is called with its spawn flag **set**
(`0x100117B0`), and it spawns the projectile's terminal effect at the point of
death, which is what asks for the impact's sound. A shot whose lifetime runs
out without either is the other death: the same routine with the flag
**clear** (`0x100117E8`), no effect and no sound. So a laser fired into the
ground goes up where it lands, and one fired into the sky does not. Read by
`ProjectilePool::update_in_world` and `GROUND_TARGET`; a flight before this
had every ground shot flying on to expire, silently.

The projectile creator initializes remaining lifetime from weapon offset
`0x5C`, adjusted by the slot's cadence remainder. The collision/update path
integrates position using the same raw frame delta. On a valid Mech impact it
can add the projectile's heat payload to the target's heat-input accumulator,
then invokes the general damage dispatcher.
The dispatcher's armor, overflow, critical, and destruction behavior is
specified in [damage-resolution.md](damage-resolution.md).

## Large area-effect pulse

A separate effect initializer creates an expanding area pulse with radius zero,
maximum radius `10,000`, and a duration derived from a global data value. While
active:

```text
radius = min(10_000, radius + 200 * frame_delta_ticks)
remaining_ticks -= frame_delta_ticks
```

It invokes three area-interaction helpers each update. Its caller associates it
with a particular destruction/subsystem condition, but the exact presentation
and damage semantics are still tentative; it should not yet be named as a
specific explosion type in implementation code.

## Reimplementation consequence

Classic mode needs integer tick timestamps, cadence remainders, `f32` heat
accumulation, multi-shot catch-up within one update, and projectile lifetimes
adjusted for cadence overshoot. A naive one-shot-per-render-frame
implementation would change burst duration, heat, ammunition use, and
collision positions.

`mercs-sim::weapons` holds the firing cycle and `mercs-sim::projectiles` the
pool, at its recovered capacity of 255 and refusing rather than growing — a
pool that grew would diverge exactly when a battle is busiest, and a refusal is
counted so that it cannot look like a weapon that stopped working. The pool is
a **world** resource rather than something an actor owns, so `MechState`
reports what it fired and does not hold projectiles.

Every shot of a multi-shot update carries **its own** cadence remainder, not
the slot's final one. They are reconstructed from the final accumulator rather
than recorded: the loop subtracts the cadence once per shot, so the remainder at
the `i`th of `n` shots is `final + (n - 1 - i) * cadence`. That is exact and
needs no buffer sized by a projectile count no record bounds.

### The shape of the hit test — recovered, and an earlier reading withdrawn

**The hit test is a swept segment against the target's axis-aligned bounding
box.** A previous revision of this document said it was four point samples along
the segment; that is **withdrawn**, and the correction is set out below because
the wrong reading was published with a confident headline.

The chain, from the projectile update:

1. the update builds a swept segment from the projectile's previous position to
   its new one (`0x100517C0`, `0x10051992`);
2. `0x10018AD5` walks the candidate list, keeping the nearest confirmed hit and
   gating each candidate on a **ray/bounding-sphere test** (`0x100047FF`);
3. `0x10018EE2` dispatches on the candidate's **collider type** at `+0x24`
   through a table of three-pointer entries at `0x1008FAF0`.

Step 2 was previously described as "a spatial list" filtered by "a cheap
per-object distance … to order and reject". Both halves are wrong and are
corrected in [the two-stage test](#the-test-is-two-stage-and-both-stages-over-cover)
and [the broad phase](#the-broad-phase-is-compiled-in-but-never-enabled) below.

#### The dispatch table, decoded

**This table is not the projectile collider's alone.** An AI actor's avoidance
probe and an actor's own collision solver both reach `0x10018EE2` as well, so one
decision about what is solid serves all three — and a node kind this project does
not implement is passed through by every one of them. See
one collider dispatch, three callers,
which also traces what the entry shared by kinds 2 and 7 does.

Eight entries of three pointers. Slot `+0` is a **point** test, slot `+4` a
**swept** test; the table ends at `0x1008FB4C`, after which the bytes are a
string.

| Type | point test `+0` | swept test `+4` |
| ---: | --- | --- |
| 0 | `0x10017DF0` | `0x10017F60` |
| 1 | `0x100181FA` | `0x10017F60` |
| 2 | `0x10018423` | `0x1001855C` |
| 3 | — | — |
| 4 | `0x1001827B` | `0x1001829A` |
| 5 | `0x10018380` | `0x100183D6` |
| 6 | — | — |
| 7 | — | `0x1001855C` |

`0x10018EE2` prefers the swept test and only falls back to sampling the segment
at four points **when the swept slot is null and the point slot is not**.

**No entry in this table is in that state.** Every type with a point test also
has a swept test, type 7 has a swept test alone, and types 3 and 6 have neither
and take a third fallback. **The four-sample path is dead code**, and the
paragraph that built the original's reported hit-registration behaviour on it was
wrong.

#### The geometry: a slab test against an AABB

`0x10017F60` serves types 0 and 1 and is the one that matters. It reads a
six-float box from the object at `+0x4C` and runs the standard slab method,
one axis at a time through `0x10051CE4`:

```text
refresh the object's box                  ; 0x10019D1F, called first
for each axis:
    intersect the segment with that axis's slab -> (t_near, t_far)
    t_enter = max(t_enter, t_near)        ; and remember which axis won
    t_exit  = min(t_exit,  t_far)
hit if t_enter <= t_exit
```

The axis that produced `t_enter` is retained, which is how the impact face and
normal are known without further work.

So the tested volume is the target's **axis-aligned bounding box**, not a sphere
and not a tightened silhouette.

#### The test is two-stage, and both stages over-cover

The geometry above is the **second** stage. Before it runs, `0x10018AD5` gates
every candidate on a ray/bounding-sphere test at `0x100047FF`:

```c
dist = FUN_100047ff(candidate, ray);   /* 3.4e38 on a miss */
if (dist < best_so_far)                /* best_so_far starts at 3.4e38 */
    ...run the collider dispatch...
```

The miss sentinel `_DAT_10087034` is `3.4e38` and the comparison is **strict**,
so a sphere miss drops the candidate before `0x10018EE2` is reached. This is a
hard gate, not the ordering heuristic an earlier revision described.

The sphere is built by `0x10003EFA` and stored on the object as
`{centre at +0x34, radius at +0x40}`:

- centre = the midpoint of the vertex AABB;
- radius = the **exact** `sqrt` of the greatest squared distance from that
  centre to any vertex.

So it encloses the model. `0x100047FF` then does a correct discriminant test and
returns `t_ca - r`, which *underestimates* the true entry distance — making the
`dist < best_so_far` early-out conservative and therefore sound.

**Neither stage can produce a false miss.** The sphere over-covers, the box
over-covers, and the ordering is conservative.

#### The box is cached, and the cache is coherent

`0x10019D1F` is a refresh-if-dirty keyed on flag bit `0x200` at the object's
`+0x00`, with the six floats lazily heap-allocated at `+0x4C` (`0x10019CC0`,
`0x18` bytes). `0x10019E70` fills them from the mesh's vertex array — base
`mesh+0x18`, `short` count at `mesh+4`, stride `0x58` — reading the **world-space**
slots at record `+0x0C/+0x10/+0x14`, which are exactly the slots `0x10004934`
writes when it transforms vertices.

A module-wide sweep finds **exactly one** function that clears bit `0x200`:
`0x10004ACC`, the node world-transform itself, which also writes the world
position to `+0x34` and bumps a transform version counter at `+0x50`. Its callers
are `0x10004B8C` and the scene-graph propagation `0x1005AE3C`.

**Every transform invalidates the box.** A stale box was a standing candidate for
the registration behaviour; it is eliminated.

#### The broad phase is compiled in but never enabled

`0x10048690` looks like a spatial gather: a 12×12 grid over a world biased by
`150000.0` with cell size `25000.0`, collecting a 2×2 block of cells chosen from
a runtime-initialized offset table at `0x100AF8A8`.

**None of it runs.** The enable flag `DAT_100AF928` is `0` in the image, and at
reference level it has exactly two writers — `0x10047EF0` sets it, `0x10047EFF`
clears it — and **`0x10047EF0` has no references anywhere in the module**. So
`0x10048690` always takes its fallback branch, publishing the global object list
head, and `0x10018AD5` walks **every object in the world**. There is no
broad-phase culling at all.

Recorded so it is not re-derived: the table at `0x100AF8A8` is initialized by
`0x10047F0E` to four quadrants of four `(dx, dz)` pairs, and quadrant 2 is
malformed — `{(0,0), (+1,0), (-1,0), (+1,-1)}`, where a 2×2 block requires
`(0,-1)` in place of `(-1,0)`. A latent bug in dead code.

#### What actually causes the missed shots

**The projectile's previous position is never initialized at spawn.**

The swept segment is built each tick from the projectile record's `+0x24..+0x2C`
to the scene node's current position:

```c
FUN_1005a74f(record[0xf], &cx, &cy, &cz);              /* current */
FUN_100517c0(ray, record[9], record[10], record[0xb],  /* previous */
             cx, cy, cz);
...run the hit test...
record[9] = cx; record[10] = cy; record[0xb] = cz;     /* store for next tick */
```

Those three fields are written by **exactly one** function — `0x10010F40`, at the
*end* of each collision tick. The creator `0x1006C554` does not write them, and
neither does any other function touching the pool at `0x1023C900`. This was
checked twice over: an absolute-symbol search for `0x1023C924/8/C`, and
base-pointer inspection of all six pool-touching functions.

The creator allocates by searching for an **inactive slot of the same weapon type
that already has a scene node**, so slots are pooled and recycled per weapon
class. On a projectile's first collision tick the segment therefore runs from
*the previous shot's dying position* to the new muzzle — a meaningless segment,
and the tick is spent on it. `0x10010EB7` applies no first-tick guard: the gate
at `+0x4C` is zero at spawn, so collision runs immediately.

From tick 2 onward the test is correct and continuous. That asymmetry is the
whole effect:

| Projectile | Ticks alive | Outcome |
| --- | ---: | --- |
| PPC and other slow rounds | many | tick 1 wasted, ticks 2..N correct → registers |
| Lasers and other fast rounds | ~1 | only the spoiled tick runs → passes through |

This matches the project owner's report on both axes: **speed-dependent**
(lasers miss, PPCs hit) because it scales with lifetime in ticks, and
**range-independent** because the failure is at spawn rather than in flight.

The inference not yet measured is the tick count itself — a laser's speed at
weapon record `+0x3C` against its range and the frame `dt` at `DAT_100A6644`,
which is runtime-valued and so absent from the image. The enumeration is solid;
"a laser gets about one tick" is arithmetic still owed.

**Consequence for the rebuild: seed the previous position at spawn.** A
continuous sweep is already correct; that one assignment is the entire fix.

### The divergence is closed: this project sweeps the box

`mercs-sim::projectiles` ran a continuous sweep against caller-supplied
**spheres** for several stages, and the radius the client supplied was `3,000`
units — a thirty-metre ball centred on an actor's feet, around a Mech eleven and
a half metres tall. Nothing missed.

It now runs both of the original's stages, in the original's order: the
ray/sphere gate, then the slab test against an axis-aligned box.

| | Original | This project |
| --- | --- | --- |
| Broad phase | ray/sphere at `0x100047FF` | the same test, hit-or-miss only |
| Volume | axis-aligned box at object `+0x4C` | the same box |
| Search | continuous slab test | continuous slab test |
| Box source | world-space vertices, refreshed per transform | the model's own box, turned by the actor's heading |

**One approximation is left and it is bounded.** The original recomputes the box
from world-space *vertices* whenever a node transforms, so a Mech's box changes
shape as it turns. Doing that here would put the vertex array inside the
simulation loop, which `mercs-sim` cannot see — so a caller supplies the model's
box once and the runtime turns it by the heading. That gives the box of the
rotated *box* where the original gives the box of the rotated *vertices*, and the
first contains the second. For a roughly Mech-shaped hull the difference is a few
per cent of the footprint.

The broad-phase sphere is carried rather than derived from the box, because the
two are different volumes: the original centres it on the box's midpoint and takes
the radius to the furthest **vertex**, so it encloses the model and not
necessarily the box. Deriving it from the box would enlarge it and admit shots the
original drops.

**What it cost, measured on three original scenes** over 40,000 ticks with the
player holding the trigger:

| Scene | 3,000-unit cube | Measured box |
| --- | ---: | ---: |
| `bet3scn1` | 52.7 % of shots land | 7.1 % |
| `dou1scn1` | 54.6 % | 16.4 % |
| `gra3scn1` | 42.7 % | 27.3 % |

That is the size of the stand-in that was there. It is a large change to how hard
the game is, and it is a *recovered* shape replacing an invented one rather than a
tuning choice — but the fallback cube is still there for an actor whose model does
not resolve, so the old behaviour is one field away if the new one proves wrong in
play.


### The muzzle is an authored node, per body location

Confidence `confirmed`, evidence `static` plus a full-corpus scan.

**The muzzle was written up here as unrecovered, and it was not.** The note this
replaces said nothing in the weapon record or the `MEK` mount metadata places an
offset, which is true and is not the question: the offset is not on the weapon at
all. It is a **scene node the chassis authors**, one per body location, and the
weapon's own critical-slot assignment says which of the eight it uses.

The chain is four links and each was already half-written down somewhere:

| Link | Where |
| --- | --- |
| the projectile is created at the position of the node at object `+0x48` | `0x1006C554` → `0x1006DF73` → `0x1006DEFD` |
| the weapon update writes that field per shot, from `object[0x366 + location]` | `0x1006BC57` |
| `location` is the firing slot's `+0x28`, its body location | [the `MEK` join](../formats/mek.md#a-weapons-body-location-is-the-join-not-a-field) |
| the eight-entry array is filled by `POFO`, one chunk per location | [`POFO`](../formats/bwd-model-states.md#pofo-is-a-fire-origin-and-its-payload-is-two-halves) |

This table is complete: there is no fifth step and no other writer of the array.
The object's constructor clears exactly eight entries, which is what fixes the
array's length and the location's zero-based encoding.

**A second node, at `+0x44`, is the aim node and not the muzzle — and it gives
a direction, not a point.** It is authored, by the `EYEO` marker that follows
the `POFO` run, and it is also **where the cockpit camera sits**: the view fill
takes its position from this node's world origin. See
[`EYEO` is the aim node](../formats/bwd-model-states.md#eyeo-is-the-aim-node-where-the-pilot-sits-and-where-the-guns-point),
which carries the reading and the corpus. This paragraph first read the direction helper as
building a ray from the node's *position* and the creator as taking the far end
of that ray less the `+0x48` node; read again on 2026-09-05 to the instruction,
that is not what it does. `0x1006DE54(object, &x, &y, &z)` starts from the unit
forward `(0, 0, 1)`, reads the `+0x44` node's **world rotation as three angles**
(`0x1005A70F`, which hands the node's world matrix at `+0x3C` to the
matrix-to-angles extractor `0x1003232A`), replaces the yaw with the movement
object's own at `+0x1C` — added to it instead when the actor is legged and
falling, `+0xE42 & 4` — builds a rotation from the three (`0x100322FF`) and
turns the forward vector by it (`0x100317CF`). The creator `0x1006DF73` then
turns that direction into the projectile's own pitch and yaw (`atan2`, `asin`,
`0x1005AACC`), places the projectile at the `+0x48` muzzle node's world
position (`0x1006DEFD` → `0x1005A74F`), scatters it up to a hundred units
across the line when the weapon asks (`0x1005169C(200) - 100` along two
perpendiculars from `0x1004640B`), and the velocity is speed times that
direction, as the table above records.

**Corrected 2026-09-19: the creator does not take this direction whole.** It
calls `0x1006DD6D` for every projectile (`0x1006C940`, the only caller), which
builds the ray `0x1006DDD8` along this direction from the `+0x44` node, takes
the point **`(float)obj[+0xA0]` along it** — the aim-distance ramp, this
project's `mech.aim_distance` — and returns that point less the `+0x48`
muzzle; normalised (`0x1004640B`), that is the shot's direction, and the
scatter above is taken about it. So shots **converge on a point at the aim
distance along the aim**, taken as each leaves. What follows was written on
the parallel reading and stands only where the aim distance is far (the ramp
rests at 50,000). See ADR 0018, *What the creator does*. **Built the same day**
as `MissionRuntime::aim_distance_point`: an AI actor's shots take it under
either policy, the player's under `MERCS_CONVERGENCE=classic`; see ADR 0018,
*The lever and the AI*.

~~**So every muzzle of a Mech fires along one direction — the torso's — and shots
are parallel, not converged on a point.**~~ An arm weapon's shot runs parallel to
the centre line from wherever its barrel is, and at range the barrel's offset
is small against a Mech; a reticle drawn where the torso direction points is
where the fire's centre line goes. This project fires the same way
(`MechState::aim_direction`, one direction for every slot) and draws its reticle
at that direction's projection, which in the cockpit is the frame's centre
because the camera looks the same way. **And the camera sits on the aim node**,
since 2026-09-05: the eye and the fire's centre line are one point, so what
separates a shot from the crosshair is its muzzle's own offset from that node —
a Timber Wolf's arm lasers 286 units under it and 380 to either side, its
side-torso weapons 209 above — shrinking with range. Before that the eye was
nine-tenths of the model's height, 219 units above the authored node, and every
arm-mounted shot read as passing well under the crosshair; the archive-backed
`aim_diagnostic` test in `mercs-app` measures the miss per weapon at three
ranges and is what found it.

#### What it looked like before

Zero. `FiredShot` reported the actor's own position as the origin — and an
actor's position is the point its feet stand on, so **every projectile in the world
was created at ground level and travelled along it**, which is exactly how the
client read in play. `StandIns::muzzle_height` closed that with one figure for
every actor and every weapon: 800 units, about a Mech's torso, on the centre line.

That was a labelled stand-in and it was a large one. A Timber Wolf's authored
origins span 485 units at the legs to 1,030 at the shoulders, and its arms sit 368
units off the centre line and 470 forward — so an arm weapon was firing from a
point four metres from where its barrel is.

#### What it costs

Five original scenes, 40,000 ticks, the player holding the trigger, everything
else held fixed. The rate is impacts against every shot either side fired:

| Scene | 800-unit stand-in | Authored origins |
| --- | ---: | ---: |
| `bet3scn1` | 7.1 % | **18.5 %** |
| `dou1scn1` | 16.4 % | **30.6 %** |
| `gra3scn1` | 27.3 % | **31.8 %** |
| `bet5scn1` | 6.4 % | **7.2 %** |
| `dom1scn1` | 37.0 % | **39.2 %** |

**Shots land more often on every scene**, and the three that overlap reproduce the
stand-in column exactly as the hit-volume change measured it, which is what makes
the comparison a measurement of one variable. The soak agrees: 191 impacts to 227
over 327,630 steps, and 25 rear hits to 32.

That direction is worth naming. Sweeping the recovered hit box cut the landing rate
from about a half to between a fourteenth and a quarter, and the open question was
whether that left the game too punishing. Part of the answer is that it was being
measured with the muzzle in the wrong place: a shot starting eight metres up on the
centre line and aimed along the torso does not travel the line the barrel does.

#### One approximation, and it is named — and the tilt half of it is closed

The original re-measures a node's world position from the transform tree every
time anything moves, so an origin follows the torso pan, the torso tilt, and any
articulation of the limb it hangs off. This project stores each origin in the
chassis's own frame and composes it through its parent chain (2026-09-05, the
unattended block's item 5): an origin that hangs off the torso node — the head,
the three torsos and, through the shoulder line, both arms on every shipped
Mech — is taken relative to the torso pivot, pitched by the torso's
presentation tilt about the chassis's `X`, turned by the torso heading and put
back on the pivot, which turns with the legs; the two legs turn with the leg
heading alone. That is the pose the torso node is drawn in (`pose::torso_channels`,
yaw then pitch about the node), and `crates/mercs-app/tests/integration/fire_origin_skeleton.rs`
checks the composition against `pose::compose` on the Timber Wolf's head to the
last digit at five pitch-and-yaw pairs. **Limb articulation is still not
applied**: the arms are not in the animation, so the shoulder line composes the
pan and the tilt only.

**And the body's own pitch was missing from it entirely until 2026-09-06.**
The composition above carries everything about the body except the body: a
Mech's `+0x5C`, which [the topple](mech-movement.md#the-topple) turns to
ninety, reached the renderer, the camera and the hit volume and not the guns.
The owner flew it and reported a legged and toppled hostile firing with its
muzzles where a standing Mech's would be. `projectiles::body_pitched` is the
missing step, applied after the composition and before the actor's position:
back out of the heading, pitch about the body's `X` at the feet, turn back
into the heading — the same axis and the same order `ActorVolume::in_world`
turns the hit box by and `MechState::body_point` places a point by, so the
three still agree. A Mech on its feet has a pitch of exactly zero and is
returned untouched, which is what leaves every standing shot's arithmetic, and
the soak's fingerprint, where it was.

**The direction had the same hole**, and it is the visible half: the original
takes a shot's pitch and roll from the aim node's **world** rotation, and the
node hangs off a torso that hangs off the body, so a Mech lying on its face
aims into the ground. `MechState::aim_direction` composed the torso's heading
and presentation tilt alone, which is the node's world rotation only while the
body is upright; it takes the same `body_pitched` turn now.

**A toppled Mech does fire, and that is not the bug.** The weapon cycle
`0x1006BC57` is gated at `0x1003A4D1` on the lifecycle state being `2` and on
nothing else — there is no test of `+0xE42`'s topple bits anywhere on the path.
What the topple changes is where the guns are and where they point.

**One arm of the original's helper is recorded and not reproduced.** At
`0x1006DEA5` the direction helper branches on `+0xE42 & 4` — the body still
turning, before a node has reached the ground — and on that arm it *adds* the
movement object's yaw to the angle extracted from the node's world matrix
instead of replacing it. The node's world yaw already carries the body's
heading, so the arm double-counts it and a Mech spins its fire round its own
facing for the second or so the fall lasts. This project takes the replace
form throughout, which is the landed body's and the standing body's.

The `FireOrigins::offset` turn is the same one `ActorVolume::in_world` applies
to the hit box, deliberately: a muzzle and the volume around it are placed on one
actor by one facing, and two rotations of one quantity is how the two come apart.

#### The skeleton the origins hang off is authored too, and already parsed

Closing that approximation needs a **pivot**, because a rotation without one is a
rotation about the actor's feet, and a head origin at 944 turned about the feet
moves three times as far as it should. The pivot is in the archive, and — for the
third time in this chain — in a field this project already parses and does not
consume: `ResolvedPlacement::attachment`, which names the placement a node hangs
off, and `placement_origins`, which already gives every placement's position.

Walking a Timber Wolf's eight fire origins up their parent chains gives its
skeleton, in the chassis's own frame (`ChassisModel::fire_origin_chain`,
`torso_pivot`, `fire_origin_hangs_off_torso`; the corpus test above pins it,
in world axes, which negate `X` and `Z`):

```text
1  [ -10,  603,  -20]                         root, at the hips
├─ 12 [  -7,  650,   -8]                      the torso pivot
│  ├─ 18 head       [ -10,  944, -146]
│  ├─ 17 l torso    [ 227, 1030, -135]
│  ├─ 19 c torso    [ -10,  642, -262]
│  ├─ 16 r torso    [-246, 1030, -135]
│  └─ 21 [ -10,  852,   91]                   the shoulder line
│     ├─ 22 [ 197,  874,   91]  →  23 l arm [ 368,  535, -470]
│     └─ 24 [-220,  874,   91]  →  25 r arm [-392,  535, -470]
├─ 3  l leg [  78,  485,  -76]
└─ 2  r leg [ -98,  485,  -76]
```

**Two things fall out of it, and neither was assumed.**

The **six-and-two split is measured rather than reasoned**. The head and all three
torsos share one parent and the two legs share another, which is exactly the
division this project applies by heading — arrived at here from the authored
parenting instead of from an argument about which limb carries what.

And the **arms are not children of the torso node**. They hang off a shoulder line
at `21`, which hangs off the torso at `12`. So an arm origin composes three
transforms where this project applies one, and the arm articulation the paragraph
above lists as unmodelled has a place to live that is already decoded.

The torso pivot sitting at `650` against a head origin at `944` is what makes the
pivot worth having rather than approximating: the lever arm is `294`, not `944`.


## `+0x14`, `+0x18` and `+0x1C` are effect-table indices — closed

Status: **confirmed**

This document recorded these three as looking like resource identifiers with
nothing recovered naming what consumes them. They are indices into the 36-record
effect table at `0x1009BB08` (stride `0x2C`), and the three are not the same kind
of thing:

- **`+0x14` is the projectile's terminal effect** — the impact. `0x1006C870`
  copies it into the projectile's `+0x08`, and `0x10011D88` reads that back on
  projectile death and passes it as the effect code. **Nothing else writes
  projectile `+0x08`.** The semantics are self-evidencing: `cTorpedo` selects a
  water explosion, `cInfSRM`/`cInfSSRM`/`FLAMER` a persistent fire, `cNARC`
  nothing at all, `cNUKE` the large blast.
- **`+0x18` and `+0x1C` are two muzzle effects**, passed to `0x10011E79` at
  `0x1006C24E` and `0x1006C263` immediately after the firer's hardpoint node is
  set. **Every muzzle index used is silent**, so they are visual only — and six
  of the ten have no authored pool instances at all, so they never render. See
  dead ends.

**`+0x28` is the homing flag.** It is `1` for exactly the LRMs, streak SRMs,
`NARC`, `cTorpedo`, `ArrowIV` and their clan variants — every guided weapon and
nothing else — and `0` for plain SRMs. At fire time the projectile takes the
locked target only when `+0x28` is set **and** the firer carries `+0xE40` bit
`0x80`, which the AI's lock roll sets with probability `ai->[0x1B4]`, the pilot
record's own percentage.

**The large area-effect pulse's caller is identified.** `0x10013407` is reached
from `0x1000C9C0` inside the AI work assignment `0x1000C4C4`, on `MTBL` objective
kind `0x1000` — which
[AI transition rules](ai-transition-rules.md) records as "state 0 idle, plus an
untraced call". That is this call. It is effect 22, the `cNUKE` blast, and its
radius grows 200 per tick to 10,000 while splash is applied at 4096 per tick.

**The scripted nuke, read to the instruction** (2026-09-05, the unattended
block's item 8). The assignment's kind switch (`0x1000C9A2`–`0x1000C9C8`)
writes state `0`, idle, for the chosen actor and calls `0x10013407(actor)`:
the radius cap `[0x100A65C0]` is set to `10,000.0`; the palette is asked to
jump to slot `0x12` and hold for `[0x1009BED0] * 2 = 3,620` ticks
(`0x1006B46F(0x12, 3620, 2)`, twice effect 22's lifetime of 1,810 — asked
**before** the spawn, so the pool's own 1,810-tick jump on the effect's first
update is refused while this one runs); the sweep's centre is the actor's
position (`+0x50`), its ticks `3,620` and its radius `0`; and effect 22 spawns
there with the script's owner `-2`. Every effect update then runs
`0x100134F0` first (`0x1001281B`): while ticks remain, the radius grows
`200` a tick to the cap, and three sweeps are handed `4,096.0` at that
radius — the actors' (`0x10012B59`, with the location shares, heat zero),
the static objects' (`0x10012D1A`) and the thrown parts' (`0x100155F6`) —
so everything within ten kilometres is dead on the first frame, buildings
included; the ticks are then counted down. Effect 22's own pool splash, an
eighth a tick, runs beside it as it would for a fired `cNUKE`.

**Corrected 2026-12-20** (tester feedback item 99): "everything within ten
kilometres" is wrong. The cap is 10,000 **units**, which is 100 m, and the
actors' sweep hits a target whose distance is under the radius plus its own
collision radius: the sweep reaches about 100 m plus the target's size, and it
grows there in 50 ticks, not on the first frame. What reaches farther is effect
22's own pool splash, whose radius grows 28 units a tick
(`mercs_sim::effects::NUKE_RADIUS_PER_TICK`) to about 507 m over its 1,810
ticks: in `lut1scn1` with the trap on its bait and that splash kept (the DOS
release, `MERCS_TRAP_MARKERS=full`) it reaches a Mech 180 m away 3.4 s after
the fire and destroys it in about two seconds more. Measured against the
scene's Mechs the sweep reaches 105.5 m (a Timber Wolf) to 107.2 m (a
Gladiator), 101.2 m an Elemental, and holds that radius for 20 s.

**`lut1scn1`'s trap under `RULE` 146 deals its sweep alone** (ADR 0309, both
presets, a departure from every release): the Boom groups stand on the bait, as
the DOS release has them, and the effect 22 their nukes spawn is marked
`splash_withheld`, so it is drawn and heard as any other and its pool splash
damages no actor, building or thrown part. The assembly names those two groups
to the runtime (`MissionRuntime::sweep_only_nuke_groups`) by their markers
`LUT1ST81` and `LUT1ST91`; every other nuke keeps its splash.

The shipped archive authors the kind eight times, on five scenes
(`corpus_mission.rs` prints them): `LUT1SCN1` (groups 8 and 9), `MED1SCN1`
(2), `SIG2SCN1` (6 and 7), `SPA3SCN1` (5) and `WOL1SCN1` (5 and 6), each a
two-actor group binding two targets behind one dependency. **Built:**
`MissionRuntime::{fire_scripted_nuke, ScriptedNuke}` and the constants
beside them, the sweep at the top of `step_effects`, `EffectPool::splash_parts`,
the assignment's arm, and the client's fade to `SCRIPTED_NUKE_PALETTE_SLOT`
for `SCRIPTED_NUKE_TICKS` when `MissionRuntime::nukes_fired` moves. **One
ordering is labelled**: this project's evaluator completes a kind-`0x1000`
record on the pass that activates it, so it is never the eligible record the
assignment reads on a later tick; the runtime therefore also fires on the
record's activation, once per record, choosing the actor as the assignment
would. Whether the original's assignment sees the record through the group's
stored live record (`0x1000BA52`'s store) before the evaluator moves on was
not read. `crates/mercs-app/tests/integration/scripted_nuke.rs` runs the five scenes:
four fire within forty thousand ticks with the player standing still
(`lut1scn1` at tick 2,353, killing the player), `spa3scn1`'s dependency is
never met from the spawn.

**Corrected 2026-12-20** (tester feedback item 99): that test leaves the player
at the world origin (`place_player_at_spawn: false`), and with both Windows
releases' markers `lut1scn1`'s blasts land at (1444, 85) and (1571, 85) m, about
1.4 km from the origin: the trap did not kill him, and nothing in the test says
what did. Placed at his start as a launch places him, the player is untouched by
the trap under the Windows markers. With the Boom groups on the bait, 180 m from
his start, and the effect's whole splash (the DOS release) the trap destroys him
there (18.3 s) unless he is about 500 m from the blasts when they fire; under
`RULE` 146 (ADR 0309), the sweep alone, it leaves him whole there, and destroys
him only if he is inside its 100 m while it runs.

**And the record those indices select is now specified.** Its layout, all
thirty-six records and the two fields that were being misread — `+0x04` is a
`PALG` palette-slot offset rather than a chained effect index, and `+0x20`/`+0x24`
are per-tick splash damage and heat — are in
the effect record.

## What a projectile draws — closed

Status: **confirmed**, read on 2026-09-05 for item 3 of
the HUD-and-projectiles goal, and built
unflown. A projectile is a scene node, and what the node draws is the
`POLY` model of the world placement a `BTHG` record bound to its pool
entry; the light and the glow it throws are in
dynamic lighting.

### The pool entry

`0x1023C900`, 255 entries of `0x6C` bytes, as the reset `0x10010DCF`, the
loader `0x100727AE`, the creator `0x1006C554` and the update `0x10010F40`
write and read it:

| Entry offset | Meaning |
|---:|---|
| `+0x00` | **the weapon type the entry is bound to** — the `BTHG` halfword, written by the loader; the creator's match key |
| `+0x04` | the class's flags, record `+0x08` |
| `+0x08` | the terminal effect, record `+0x14`, with the update's hit flags in its high byte |
| `+0x0C`, `+0x10`, `+0x14` | velocity |
| `+0x18`, `+0x1C`, `+0x20` | acceleration |
| `+0x24`, `+0x28`, `+0x2C` | the previous position, written at the end of each update |
| `+0x30`, `+0x34` | ticks elapsed and remaining |
| `+0x3C` | the scene node, the placement's own |
| `+0x40`, `+0x44` | the homing target's index and kind |
| `+0x48` | live |
| `+0x4C` | the first-tick gate |
| `+0x50` | the firer |
| `+0x54`, `+0x58` | damage and heat payload |
| `+0x5C` | set for the player's missile-camera shot; the update copies its position into `0x100A65C8` |
| `+0x64` | the light handle |
| `+0x68` | the ground mark handle |

**`BTHG +0x0A` is the weapon type, and its reader is the creator.** At
`0x1006C7D7`–`0x1006C81A` the creator walks the 255 entries for the first
whose `+0x00` equals the firing class's `+0x10`, whose `+0x48` is clear
and whose `+0x3C` is set, and at `0x1006C820` returns with no projectile
when there is none. So the pool is per type as the effect pool is per
index, a type the world bound nothing to fires nothing, and a type whose
bound entries are all in flight drops the shot. This closes the open item
in [the bindings specification](../formats/bwd-effect-bindings.md).

### The census

`MW2_SHT1`, the one library every scene includes, binds 207 entries over
nineteen models. Read by `mercs_assets::effects::projectile_library` and
pinned by `crates/mercs-app/tests/integration/render_projectiles.rs`:

| Type | Records | Slots | Model | Faces | Extent after scale |
|---:|---|---:|---|---|---|
| 0 | large and large pulse lasers | 11 | `8774`, scale 3·3·12 | six class-`4` faces, entry `0xF0` | 9 × 6 × 1,320 |
| 1 | medium and medium pulse | 11 | `8775`, 3·3·12 | as above | as above |
| 2 | small and small pulse | 11 | `8776`, 3·3·12 | as above | as above |
| 3 | SRM, inferno SRM and streak | 32 | `8798`, 1·1·2 | a body: class `4`, `0`, `1` faces | 12 × 14 × 378 |
| 4 | LRM, streak SRM, `cNUKE` | 48 | `8798` | the SRM's | as above |
| 5 | machine gun, autocannon, LB-X, ultra, AMS | 32 | `8692`, unit | fifteen class-`0` faces, entry `0x30` | 1 × 2 × 1,194 |
| 6 | PPC and ER PPC | 8 | `8860`/`8861`, 3·2·3 | two class-`3` tags, registry `0x52`/`0x53` | edge 200 |
| 7 | gauss | 6 | `8728`, unit | two tags, registry `0x5A` | edge 100 |
| 8 | flamer | 32 | `8941`–`8948`, 2·2·2 | two tags each, registry `0xF8`–`0xFE` | edge 100 |
| 9 | torpedo | 8 | `9013`, 1·1·2 | class-`4` body | 31 × 27 × 586 |
| 10 | `ArrowIV` | 5 | `8660`, 1·1·2 | class-`4` and `1` body | 175 × 202 × 928 |
| 11 | — | 0 | | | |
| 12 | `NARC` | 3 | `8840`, 1·1·2 | class-`4` and `1` body | 40 × 40 × 412 |

A laser, then, is a thirteen-metre flat-coloured bolt — coloured per
vertex from the palette indices its vertices carry in their texel slots
(read 2026-09-05; see the dynamic-lighting document's float palette); a PPC bolt, a
gauss slug and a flame are sprite tags drawn as the effects are; the
missiles and the ballistic round are geometry. **A flat face draws in a
palette entry**: the dispatcher's arms for classes `0`, `1` (`0x10053153`)
and `4` (`0x10053392`) index the float palette by the word's low byte.
Forty-eight LRM entries against a twenty-missile salvo means a third
salvo in the air drops its tail; eleven per laser type against twelve
Mechs is a limit a flight will meet.

### The node

The creator places the node at the muzzle (`0x1006CA0E` → `0x1006DF73`)
and turns it: `0x1005AACC(node, −pitch, yaw, 0, 0)` with the yaw from
`0x10045FD8(dx, dz)` and the pitch `asin(dy)` in degrees, so the model's
`+Z` — every projectile model's long axis — lies along the launch
direction. `Orientation::aimed` builds it. A homing shot's steer
(`0x10011A5E`) re-aims the node every update; a straight one keeps its
launch orientation. The node is shown at the creation (`0x1005ABC7`) and
hidden at the death (`0x10011D6E`).

**The authored `+Z` is the nose, and it leads (W9, 2026-10-16).** The 8-bit
build turns its node the same way: the creator `0x10061D50` takes the yaw
from `0x10020855(dx, dz)` and the pitch from `0x1002070D`, negated, into
`0x100438A0(node, −pitch, yaw, 0, 0)` at `0x10061D86`, and its seeker
`0x1000C370` re-aims through the same three calls (`0x1000C56D`–`0x1000C599`).
Every projectile model in both archives is authored nose or head at `+Z`:
`ARROW4`'s cone apex at z = 464 ahead of its fins' wide corners at
z = −51..9 (×2 by the build scale), `TORPEDO`'s apex at +293, `NARC`
narrowing toward +206, the
missile `MISSLE1`'s tip at z = 0 with its exhaust behind, and the three
bolts and the `BULLET` tracer running from z = 0 back, so a bolt trails the
shot's point. This project builds the models with the scene basis, which
negates Z, and `Orientation::aimed` turned the **built** `+Z` onto the
flight, so every projectile drew tail first, in both presets: the Arrow IV
flew fins first (the owner's flight note), the torpedo and the NARC
likewise, the missiles' exhaust led, and the bolts and the tracer stood a
length ahead of the shot. `mercs_app::projectiles::orientation` now adds the
chassis' half-turn about the vertical (`MODEL_TO_WORLD_YAW_DEGREES`,
`chassis_model::to_world_axes`) before the aim, so the authored `+Z` leads
and the authored `X` takes the world's handedness as a chassis' does. The
PPC's and the gauss's sprite tags lie on the vertical axis and do not move;
the flamer's is authored 2 units off it and moves 4 to the authored side.
Presentation only: the shot's position, velocity, light and glow are
untouched. The control is `every_projectile_model_flies_nose_first`
(`render_projectiles.rs`, archive-backed): apex at z −928 behind fins to
+102 before, +928 ahead of fins to +18 after, and the same in the 8-bit
build's archive.

**The five missile types leave scattered.** For types `3`, `4`, `9`, `10`
and `12` (`0x1006C9AB`) the placement helper draws one uniform of `200`
less `100` (`0x1006DFE8`) and adds it along the horizontal perpendicular
`p = normalise(−dz, 0, dx)` on X and Z, and along a second vector
`q = (dy·p.z, dz·p.x + p.z·dx, −p.x·dy)` on all three axes
(`0x1006E001`–`0x1006E088`). `q`'s middle term adds where a cross product
would subtract, so a level volley spreads a full hundred vertically along
the axes and not at all at forty-five degrees; reproduced as read in
`projectiles::scatter_offset`, and the draw comes off the shared stream
between the sound request and the creation, where the original's does.

### The trail and the tracer

The update's tail (`0x10011906`–`0x10011968`) switches on `type − 3`
through a table at `0x10011985`: types `3`, `4`, `9`, `10` and `12` call
`0x1004DCC4(previous, moved)` and every other type returns. That is the
missile trail — the particle spawner the debris card's trail shares a
record and a draw with, on its own constants: particles a sixteenth of the
move apart, jittered ten across and fifty up, drifting an eighth of the
move a frame with the card's rise, for ninety ticks (`0x1004D4C4`), in a
ramp built at run time (`0x10112440`) that was not recovered. The tail is
reached only by a shot that lived through the step. Built as
`CloudKind::Missile`, shed by the runtime from `PoolUpdate::trails`, with
the card's ramp standing in for the colour.

A type-`5` round's creation (`0x1006CA61`) places one puff two velocities
ahead of the muzzle (`0x1004E783`): twenty particles a twentieth of the
velocity apart with no jitter, drifting a sixteenth of it a frame with no
rise, in palette entry `3`, for forty-five ticks. `CloudKind::Tracer`.

### The light and the mark

Both in dynamic lighting.
In one line each: the first projectile of a firing cycle carries a point
light of 10,000 units that follows it, grey at a fifth or its flat face's
palette colour; every projectile carries a glow of 2,000 units on the
ground plane under it, which the mark pool's per-frame update keeps under
the shot until the death frees it.

### The anti-missile system

(Read 2026-12-04 by the missiles lane, both builds; **built under `RULE`
112**, ADR 0227, `mercs_sim::anti_missile`. These two walkers were once
labelled "the AI's incoming-missile readers"; they are the AMS's own.)

**An interceptor, not a gun.** `cAMS` (29) and `AMS` (62) are the only
records whose `+0x00` slot is filled: a detector, `0x1000CC95`, beside the
fire method `0x1000CE3F` at `+0x04`. The weapon update calls `+0x00` on
every slot every update (`0x1006C0BE`). On a ready AMS slot the detector
walks the pool (`0x1000CCE5`) for a live shot of type 3, 4, 9, 10 or 12
(any SRM, Streak, LRM, torpedo, Arrow IV, NARC) fired by a side other than
its owner's (`0x1002A7C1`), within 50,000 units and closing (its velocity
toward the Mech), **whatever it is locked on**. One opens a cycle of 24
rounds and offers the owner's target its dodge (`0x10064F91`).

**Each fire call** (every 11 ticks): no projectile is made. It refuses on a
null muzzle (`0x1000CE72`) or an empty bin; otherwise it takes one to five
rounds (`random_mod(5) + 1`, capped by the cycle's remainder: 2.98 on
average over the random table), plays the record's effects and one sound,
and runs the intercept pass `0x1000D08B` (`0x1000D0C8` walks the pool). A
bin run dry parks the slot for the mission. No heat.

**The intercept.** Every shot carries a kill distance (pool `+0x60`, set to
−1.0 at its creation, `0x10010DCF`). The first pass that finds it closing
rolls it once: within 2,500 units it is 0, **immune**; otherwise, on
`random_mod(100) <= 75` (99 of the table's 127 entries, **78 per cent**),
2,500 plus 100 times `random_mod((d − 2,500) / 100)`, and else 0, immune
to every AMS for the rest of its flight. A later pass with the shot inside
a positive kill distance sets its arrived flag (`+0x48 | 0x8000`), and the
next pool update ends it where it is with its terminal effect: **shot
down, no damage to any actor**.

**The toggle.** `TOGGLE_AMS` (action 193, `ctrl+a` in `GAMEKEY.MAP`),
`0x1000CBE0`, parks the local player's AMS slots (state 4, which the update
never advances) or wakes them, with "Anti-missle suite engaged" or
"disengaged". The 8-bit build is the same (`0x10008C30`, `0x10008D90`,
`0x10008F10`, `0x10008BC0`) with its integer lengths. The records' speed,
lifetime and range are never read.

**The details the build follows.** One length for every test: the
octagonal estimate in three dimensions (`0x100461FE`), from the owner's
body origin (`+0x50..+0x58`) to the missile. Closing is `vel . (owner -
missile) > 0`, strictly. The relation (`0x1002A7C1`) is the firer's
group's relation to the player (friendly, opposing, neutral) against the
owner's, not team against team: the player's and his lancemates' missiles
never meet his AMS, and an enemy's AMS ignores another enemy group's. A
fire call draws its rounds first, then walks the pool in entry order; each
eligible missile not yet rolled with more than 2,500 units to go draws its
pass and, passing 100 units or more beyond, its distance. The roll is the
missile's: every AMS tests the same kill distance against its own owner's
distance. The cycle runs its whole count whether or not missiles remain.
**A shot-down missile is taken by the arrival's flag**: locked on an actor,
nothing is delivered; its terminal effect is played, owned by its firer,
so **an Arrow IV shot down still splashes** (effect 35); one locked on a
static strikes the static. Each record's bin is 480 rounds (20 a ton times
24); the RVN-3L carries 960. The AMS runs on Mechs, vehicles and
emplacements (classes 1 to 6) that are running and not shut down; the AI's
is always on.

**Here** (`RULE` 112): Classic's column the original's, Enhanced's the same
interceptor with the owner's odds per missile; every recording made before
112 keeps this project's AMS before, an ordinary pool weapon no key
selects (an alpha strike fired it as zero-damage tracers) that stopped
nothing. `TOGGLE_AMS` is built, on `SHIFT+G` (the original's `CTRL+a`): each
ready AMS slot of the pilot's is parked and each parked one woken, *Anti-missle
suite* *disengaged* (suffix 2, voiced) or *engaged* for the last one changed.
**Not reproduced**: the detector's dodge offer, the hold quirk, the null muzzle, the effects at the muzzle (they are placed at
the owner's body origin), and a shot-down missile striking a static it
was locked on (this project's arrival ignores a static's handle).

### The player's newest missile

The creator also keeps **the player's
newest shot when it is a missile** in `0x1008EB70` (`0x1006CC2D`–`0x1006CC70`:
the entry for types 3, 4, 9, 10 and 12, and −1 for any other player shot,
so a laser after a missile clears it), and the update mirrors a `+0x5C`
entry's position and its velocity's heading, level, into
`0x100A65C8`–`0x100A65E0`: the ordnance camera, built 2026-10-01
([external-camera.md](external-camera.md), *Mode 3: the ordnance view*).
