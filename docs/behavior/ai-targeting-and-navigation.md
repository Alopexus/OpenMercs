# AI targeting and navigation

Status: major state identities, runtime target handles, complete observed
selector namespace, allegiance relationships, reactive acquisition, the pursuit
driver's state dispatch, pursuit steering, preferred distance, the obstacle
probe fan and its cadence, and the torso sweep confirmed; several transition
range operands remain neutrally named

## Source identity

- Simulation module: `mercsw.dll`
- SHA-256:
  `0E3D7CCCB004EB7DC9FF8F6E9935AE1A9A71DEE3A69E52DBFD1CF42543662376`
- AI state dispatcher: preferred address `0x10008407`
- State transition and entry helpers: `0x1000AF67`, `0x1000A5E5`
- Target selector and nearest-candidate helpers: `0x100094AA`, `0x100098FF`,
  `0x1000AA2F`; shared eligibility test `0x1000AD13`
- Target resolver: `0x1000A168`, which stores the handle in the actor's active
  slot and dispatches through `0x10067668`
- Generic target-state update: `0x10009CD7`
- Bearing, yaw, and throttle helpers: `0x1000AC7D`, `0x1000A3B9`,
  `0x1000A20B`
- Preferred-distance helper: `0x1000A18F`
- Obstacle avoidance: `0x100643E1`; probe construction `0x1006484C`, avoidance
  side `0x10064A18`, symmetric clamp `0x10064B24`, per-hit dismissal
  `0x10064806`; probe direction table `0x1009FE70`
- Torso sweep: `0x1000CACA`
- Representative firing dispatcher: `0x10005370`
- Evidence type: `static`, read both as decompiler output and as the
  instruction stream, plus independently written Rust edge-case tests

Addresses apply only to the exact module hash above.

## Major AI states

The state transition logger indexes a compiled diagnostic-name table. This
establishes the following state IDs:

| ID | State |
|---:|---|
| 0 | idle |
| 1 | avoid |
| 2 | target |
| 3 | attack |
| 4 | flee |
| 5 | follow |
| 6 | recon |
| 7 | patrol |
| 8 | go-direct |
| 9 | rest |
| 10 | shutdown |
| 11 | dead |
| 12 | *unassigned* — see below |

**There is a thirteenth state, and every AI actor starts in it.** State 12 is absent
from the diagnostic-name table, which is why the list above stopped at eleven. The AI
reset at `0x10008330` stores it for actor type 2, the state-handler table at
`0x1008B580` holds a **null** at index 12, and the dispatcher at `0x10008407` guards
its whole body on `state != 12` — so nothing runs at all for an actor in it. Only a
live-record change moves an actor out. See
[AI transition rules](ai-transition-rules.md#the-two-order-paths-and-what-starts-a-missions-ai).

## The state-handler table

The dispatch at `0x1008B580` groups the states in a way their names do not suggest:

| Handler | States | What it does |
|---|---|---|
| `0x10009CBD` | 0 `idle`, 11 `dead` | nothing |
| `0x10009CD7` | 1, 2, 4, 5, 6, 7, 8, 9, 10 | the generic update below |
| `0x10009F0E` | 3 `attack` | clears the two fire controls and fires |
| null | 12 | never reached |

**The `attack` handler computes no throttle and no yaw of its own.** It clears the two
fire controls and delegates to `0x10062270`. So the throttle rule returning zero inside
the preferred distance — the obvious suspect for why AI Mechs stop dead at close range
— is not consulted in this state at all.

The `DEFLT` rules around it are what hold an actor there: `target` moves to `attack` on
arriving within 35,000 units, and `attack` moves back to `target` when the target drifts
outside the same 35,000. So the state an engaged actor spends its time in is `attack`,
and what it does there is entirely `0x10062270`'s business.

## The state change is not only a write of `+0x176`

Read from `0x1000A5E5` on 2026-09-07, after a lance on `bet3scn1` was found
walking into a building for 38,364 of 40,000 ticks.

Every state change goes through one function, and the write of `+0x176` at
`0x1000A7F4` is the *last* thing it does. Around it are an exit action and an
entry dispatch, and **two of the entry arms reach the physical actor** — they
are what stop a parked Mech driving.

### The exit arm, `0x1000A44F`

Read in full on 2026-09-18, after the owner saw Dead-eye's Catapult keep its
nose down all the way back to the dropship on `tra4scn1`.

`0x1000AF67` runs it before the entry on **every** change it lets through,
and `0x1000AF67` is the only caller of the entry `0x1000A5E5` — so the
evaluator, the gates, both order paths and the reactive acquisition all
reach it. (Its only other caller is the death reset `0x10008330`.) It clears
the trigger and the group-fire byte, `[+0x4C]+0x25` and `+0x27`, and then
switches on the state being left through `0x1000A5CD`, indexed by state
minus 2:

| Leaving | Arm | What it does |
|---:|---|---|
| 2 `target` | `0x1000A552` | `0x1000AD13(+0x17A, 2)`: when it answers zero, `+0x17E` is kept whole; otherwise the lance line `0x10010985(10, +0x0C)` when `+0x17E & 0x10` |
| 3 `attack` | `0x1000A4E4` | **the manoeuvre teardown `0x10063171`, then leg yaw, torso tilt and torso pan `= 0`** (`[+0x4C]+0x0C`, `+0x00`, `+0x04`), then the `recon` arm |
| 4 `flee` | `0x1000A59C` | nothing |
| 5 `follow` | `0x1000A4D3` | `0x1000B046` |
| 6 `recon` | `0x1000A516` | the lance line when `0x1000AD13(+0x17A, 8)` and `+0x17E & 0x10` |
| 7 `patrol` | `0x1000A499` | the same with `4`, then `0x1000B046` |

and the common tail clears `+0x17E`'s `0x10` bit, which only `target`'s zero
answer puts back. **Leaving `attack` is the only
thing in the module that levels an AI actor's aim**: the tilt input's other
writers are the aiming paths (`0x100053AF`, `0x10005633`), the per-weapon
nudges (`0x10005864`, `0x10005A23`), the player's auto-aim (`0x1003B1BE`)
and the emplacement reset (`0x10058D23`), none of which runs without a
target, and the control update copies the input into the tilt ramp as it
stands (`0x1003B298`). The generic handler `0x10009CD7`'s torso sweep
(`0x1000CACA`, for follow, recon, patrol and go-direct) writes the pan alone.
So an actor that leaves `target` keeps its elevation, in the original as here.

Built as `MissionRuntime::run_exit_arm`, from `apply_state_transition` and
from an order into the state already held; the manoeuvre teardown is
`MissionRuntime::tear_down_manoeuvre`. A `tra4scn1` trace with both pirates
killed while Dead-eye is in `attack` levels his tilt input on the tick of the
change and the ramp within a second; killed while he is in `target`, the
−3.9 he held stays. Until then this project ran only the order path's sector
release. `0x1000AD13` and `0x1000B046` are not read.

### The entry table

`0x1000A9FB`, thirteen entries, indexed by `state + 1`, so it covers `-1`
through `11`:

| State | Arm | What it does |
|---:|---|---|
| `-1` | `0x1000A79B` | (unreachable: the entry guard refuses the sentinel) |
| 0 `idle` | `0x1000A7C7` | throttle `= 0`, `+0xC0 = 0` |
| 1 `avoid` | `0x1000A7E1` | nothing |
| 2 `target` | `0x1000A68E` | `+0x18E = [0x100A663C] + rand(10) * 0x16`, a timer; then, only when the state being **left** is `patrol` and `+0x1A2 & 0x1000`, marks the actor's own position through `0x10066940` |
| 3 `attack` | `0x1000A7E1` | nothing |
| 4 `flee` | `0x1000A763` | `+0x17E = 1` |
| 5 `follow` | `0x1000A772` | `0x1000B2F8` |
| 6 `recon` | `0x1000A7E1` | nothing |
| 7 `patrol` | `0x1000A780` | `0x1000B101` |
| 8 `go-direct` | `0x1000A7E1` | nothing |
| 9 `rest` | `0x1000A7E1` | nothing |
| 10 `shutdown` | `0x1000A79B` | **dormant bit, reactor down, throttle `= 0`** |
| 11 `dead` | `0x1000A78E` | `+0x17E = 1`, then falls through into the above |

The `shutdown`/`dead` arm is three writes:

```text
0x1000A79B:  actor->[0x14]  |= 0x10          /* the dormant contact bit */
0x1000A7AC:  movement->[0xDD4] |= 3          /* the reactor lifecycle */
0x1000A7C7:  command->[0x08]   = 0.0         /* the drive's throttle */
             actor->[0xC0]     = 0.0
```

The lifecycle is **`OR`ed, not written**: from `OFF` or `RUNNING` it is
`SHUTDOWN`, and from a wreck's `DESTROYED` it is `7`, a value nothing on an AI
actor reads — the self-destruct pass is installed on the local player alone.

### The exit

`0x1000A5EE`, at the head of the same function and before the dispatch. One
test, and it is on the **flag** rather than on the state being left:

```text
if actor->[0x14] & 0x10:
    actor->[0x14] &= ~0x10
    movement->[0xDD4] = 0                    /* OFF, not RUNNING */
```

So leaving a parked state restarts the reactor **from cold**, and the ordinary
start-up arms take the six to eight seconds — the same exit the heat shutdown
takes. And because the actor reset (`classic_actor_flag_reset`, `| 0x0010`)
leaves the bit set, a freshly spawned actor takes this on its very first state
change, which is where an AI actor's `OFF` comes from.

**A departure above it, Enhanced's** (`RULE` 159, ADR 0334): a Mech that leaves
a parked state because it was attacked is up in three seconds, not six to eight
(`mercs_sim::quick_start`).

### Why this is load-bearing, and what it cost to leave out

`shutdown` reaches the **generic handler** (see the table above), and the
generic handler's default arm writes a flat `0.0125` — four fifths of the axis
maximum — with no steering, no avoidance and no reference to any target. There
is nothing in the handler that stops a parked actor walking. **The dead reactor
is the only thing that does**, because the pilot command block runs in
lifecycle `RUNNING` alone (`0x1003A57E`).

A group parked by a `0x400` live record is not a rare case. It is how a mission
holds a reserve: on `bet3scn1`, group 7's six records are a bootstrap, four
destroy orders and a `0x400`, and the destroy chain hangs off *the player's own*
optional reach objective 15 — a 40,000-unit marker at `(6700, -7700)`. Until the
player reaches it the whole group is authored to wait. With the coupling
missing, its two Mechs instead drove: one covered 254,102 units of open ground,
the other spent 38,364 of 40,000 ticks grinding into a building, and between
them they produced 42,737 world contacts of which 42,725 were sustained.

**And that is the whole of what looked like an obstacle-avoidance regression.**
The avoidance pass was never reached for those actors and never at fault; the
`shutdown` handler steers nothing by design.

### One thing this settles about the unstick

Manoeuvre 10 is forced from `0x1006273F` and `0x10062B53`, both inside the
combat-manoeuvre selector `0x10062270`, which only the **`attack`** handler
reaches. So the unstick is not a general recovery: **an actor jammed while in
`target` can never be unstuck**, whatever it has hit, and its only recourse is
the avoidance pass. Measured on `bet3scn1` under the horizontal-velocity snap:
the welded actor spends all forty thousand ticks in `target`, avoiding for
38,731 of them, and no manoeuvre arm is ever selected for it.

**Nor does it free a hovercraft in `attack`**: it backs away by the reverse
byte, which the drive takes from the walk cycle's reverse gait, and a
hovercraft has no walk cycle, so it drives on into what holds it for the
arm's eight seconds. `iva1scn1`'s Savannah Masters stood against its hills so.
**A departure above both, Enhanced's** (`RULE` 157, ADR 0331): any AI ground
actor that has driven for three seconds and got nowhere backs off and goes
round, in any state (`mercs_sim::way_out`).

### What this project builds

`ai::classic_state_entry_goes_dormant`, `classic_state_entry_clears_throttle`
and `classic_state_exit_wakes` are the three rules;
`MissionRuntime::apply_state_transition` runs them. It is called immediately
after **every** state change rather than once per update, and that ordering is
load-bearing: the record change and the leader's work assignment run in the same
pass, so a group released from `shutdown` has to have its dormant bit cleared by
the change before the assignment gathers, or it is refused work for a tick.

`+0xC0` — the float the same arm clears, and the only thing `idle`'s own handler
`0x10009CBD` writes — is a per-actor ranking term the rule pass compares across
actors (`0x100096D4`). This project has no equivalent and does not model it.

## The eight configuration slots

**Recovered, and it closes a question two documents were each waiting on the
other to answer.** `mercs_formats::bwd::ActorSpawnRecord` records that its eight
halfwords at `GPS +0x10` are "copied verbatim into the runtime actor record. No
consumer distinguishes them from one another". `campaign-personnel.md` names
"enumerating the reads of the simulation actor record at `+0x15C` through
`+0x16B`" as the discriminator it was waiting on. This is that enumeration.

The spawn path at `0x10007F35` copies each slot to its own runtime field,
substituting a default for a zero and scaling three of them:

| Slot | `GPS` | Read as | Runtime | Zero becomes | Then | Meaning |
| ---: | --- | --- | --- | --- | --- | --- |
| 0 | `+0x10` | low byte | `+0x186` | `1` | **`+1`** | the firing decision modulus `N` |
| 1 | `+0x12` | `u16` | `+0x19E` | `0xFA` | `×100` | the **far** range, sentinel `-4` |
| 2 | `+0x14` | `u16` | `+0x196` | `0xFA` | `×100` | the range sentinel `-1` names |
| 3 | `+0x16` | `u16` | `+0x19A` | `0xFA` | `×100` | the range sentinel `-2` names |
| 4 | `+0x18` | low byte | `+0x187` | `1` | — | the **skill** byte, one is best |
| 5 | `+0x1A` | low byte | `+0x188` | `0` | — | consumer at `0x100081C1`, untraced |
| 6 | `+0x1C` | low byte | `+0x189` | `0` | — | the same |
| 7 | `+0x1E` | `u16` | `+0x18A` | — | — | the **pilot voice index**, player's group only |

This table is complete for the eight slots.

**Slot 7 was named wrong for one session and the corpus corrected it.** It was
recorded here as the lance slot index, because the campaign shell's ladder
seeds it with one; that seed is overwritten unconditionally by the hired
person's own attribute block a moment later. Its one consumer reads `+0x16A`
directly — the verbatim copy, not the widened `+0x18A` — and hands it to the
lance voice table, and the archive's 32 hireable pilot records author 27
distinct values across `0..=30` in it, one per pilot. See
[lancemate voices](lancemate-voices.md).

**The order matters in one place and is easy to invert.** The zero-substitution
runs *before* the scale and before the increment, so an unauthored range is
25,000 rather than 0, and an unauthored `N` is 2 rather than 1.

The sentinel mapping comes from the two searches that read the fields:
`0x10009720` takes `-4` to `+0x19E` and `-2` to `+0x19A`, and `0x10009B73` takes
`-1` to `+0x196` and `-2` to `+0x19A`. **A positive literal operand is
`value × 100`** in the same searches, which is the same hundredfold the spawn
path applies — so the sentinels and the literals share one unit rather than
happening to agree.

### Two sides of the interface, read independently

The campaign shell's difficulty ladder bounds the same eight slots at **1–6,
850–250, a constant 1, 850–250, 1–6**, with slots 5 and 6 defaulting to zero and
slot 7 to the lance slot index. Every bound matches what the consumers turn out
to want — except slot 7's, which never reaches the simulation at all. The
ladder's *direction* matches too:

- slot 0 rising means a **larger** modulus, and `1/N` is the chance of firing at
  each opportunity — so a rising slot 0 is a slower shooter;
- slot 4 rising means a **worse** skill, since one is best;
- slots 1 and 3 falling from 850 to 250 means **shorter** engagement ranges.

So the ladder runs best to worst on all five, which is a check on the whole
reading rather than on any one slot.

### What the archive authors

Across the 469 `GPS` records:

| Slot | Distinct | Commonest |
| ---: | ---: | --- |
| 0 | 7 | `1` (313), `3` (65), `2` (57), `4` (22) |
| 1 | 18 | `500` (202), `400` (74), `250` (43), `100` (36) |
| 2 | 16 | `500` (178), `400` (116), `300` (54), `600` (36) |
| 3 | 13 | `500` (193), `400` (143), `300` (45), `600` (39) |
| 4 | 6 | `1` (316), `2` (82), `3` (47), `4` (18) |
| 5 | 4 | `1` (290), `0` (173) |
| 6 | 6 | `4` (199), `0` (171), `6` (34), `5` (32) |
| 7 | 1 | `0` — **every record** |

Slot 7 being zero in all 469 corroborates its meaning from the other side: the
shell defaults it to the lance slot index, and the archive's actors are not the
player's lance.

At a hundred units to the slot and a centimetre to the unit, the range band is
**100 m to 600 m**, which is where a Mech fight happens. That is a check on the
hundredfold scale rather than a restatement of it.

Six records author `103` in slot 0, three author `-1` in the range slots and one
authors `20000`. The reads are unsigned and byte-width respectively, so `-1`
becomes `6,553,500` units and `103` becomes `N = 104`. Reproduced as the original
computes them rather than repaired.

## The combat-manoeuvre selector at `0x10062270`

**Recovered.** This is the largest single piece of the AI, it is what `attack`
delegates to, and it is the answer to the project owner's opening complaint —
which turns out to be **half fidelity and half a real gap**: the original's
actors do not circle-strafe, and they are not supposed to hold station either.

`0x10062270` is a second state machine nested inside the `attack` state. A
manoeuvre index sits at AI object `+0x1C4`; while it is `-1` the selector at
`0x10062AA8` chooses one and `0x10062DD7` initialises it, and otherwise it
dispatches on that index over fourteen arms.

### Selection is a Markov chain over a compiled table

`+0x202` holds a table descriptor, and **it has two sources**, which took until
2026-09-11 to notice because only one of them is in the selector.

The one the selector installs is the class-indexed array at `0x100A0470`, stride
8, indexed by the actor's raw `GP` class — the same class
`mercs_assets::chassis::actor_data_from_bwd` already reads — and it is installed
lazily at `0x10062A68`, **only when `+0x202` is still zero**. The other is the
spawn path: `0x1000829E` copies the field out of the **pilot record** the
actor's skill byte `+0x189` selects, and those records carry a second descriptor
array at `0x100A04C0`. So a Mech's table is chosen by its *pilot*, and the class
array is the fallback for an actor whose pilot record carries none.

**It changes nothing about which arms exist**, which is why it hid: all eight of
the pilot descriptors are the same twelve-row Mech table the class array holds,
and record 0 carries a null pointer so a default pilot falls through to the
class. Record 8's descriptor is a zero record, which would leave an actor with no
rows at all; no shipped skill byte reaches it. The mechanism is recorded because
*which tables exist* is the question **nothing selects manoeuvre 12** rests on,
and a second array of descriptors is exactly the thing that would have made that
answer wrong. See project notes, *The pilot
records*.

The descriptor is:

| Offset | Type | Meaning |
| ---: | --- | --- |
| `+0x00` | `i16` | row count |
| `+0x02` | `i16` | rows excluded from the **opening** draw |
| `+0x04` | `ptr` | row array, stride `0x12` |

and a row is `i16` manoeuvre id, `i16` successor count, then up to seven `i16`
successors. This table is complete for the fields the consumer reads.

The draw has two arms. With **no previous manoeuvre**, it is uniform over the
first `rows - excluded` entries and takes each row's own id. With a previous one,
`0x10062D88` finds its row by id — a search, not an index — and the draw is
uniform over that row's successors. A previous manoeuvre the table does not carry
falls back to **row zero** rather than to nothing.

**Repetition is the weight.** There is no weight field: manoeuvre `0`'s
successors are `[0, 1, 2, 3, 4, 4]`, so `4` is twice as likely as any other.

The shipped tables, read out of the module:

| Table | Classes | Rows | Opening | Ids |
| --- | --- | ---: | --- | --- |
| none | 0 | 0 | — | — |
| Mech | 1 | 12 | `0..=4` | `0..=11` |
| aircraft | 2, 8 | 4 | `2, 3` | `2, 3, 7, 13` |
| stationary | 3–7 | 1 | `0` | `0` |
| aggressive | `+0xE18 == 1` | 12 | `0..=4` | `0..=11` |

The Mech table's successor lists are in `mercs_sim::manoeuvre`. Three properties
of it are worth stating because they are behaviour rather than data:

- **the opening draw reaches only `0..=4`**, so manoeuvres 5 through 11 are
  reachable only as somebody's successor — which makes the teardown's memory of
  the last manoeuvre load-bearing rather than incidental;
- **manoeuvre 6's only successor is itself**, so an actor that reaches it never
  leaves. The main selector separately excludes `6` from the withdrawal request,
  which is the tell that this is deliberate;
- the **aggressive** table is the same twelve manoeuvres with more `4`s in the
  successor lists, reached by address rather than by class.

### The arms, and what each initialises

Every manoeuvre gets a deadline of `0x235A` — about fifty seconds — and then its
own case overrides it. `0xB5` is the legacy second these are quoted in.

| Arm | Deadline | What it does |
| ---: | --- | --- |
| 0 | `(rand(5) + 8) × 0xB5` | close to the per-object standoff at `+0x1FE`, default **15,000**; asks for manoeuvre 10 inside `min(standoff, 4500)` |
| 1 | `0xE24` | claim a formation slot on the target and take station at **14,976** |
| 2 | default | close to **5,500** |
| 3 | default | the same, **plus** the reversing yaw below |
| 4 | `0x389` | zeroes both drive controls, then **holds the jump button** — `0x100643D0(actor, 1)` writes drive byte `+0x1D`, which the ground drive's own guard at `0x10038977` reads |
| 5 | default | needs jump jets |
| 7 | default | draws a standoff from `0x10063390` |
| 8 | `(rand(11) + 10) × 0xB5` | sets the drive's `REVERSE_DIRECTION` byte |
| 10 | `0x5A8` **or** `0x2D4` | the unstick, and **two attempts rather than one** — see below |
| 11 | `0x16A` | sets a directional jump-jet byte on the drive — `+0x1E` at `0x10062F5D`, which is the arm the movement update reads as the **right** jet, and only when the circle parameter `+0x1D4` is `0` or `2` |
| 12, 13 | `0x46B4` | about a hundred seconds |

Arms 2 and 3 give up once the target is inside
`max(speed / 7.7, 1.0) × 8000`. The divisor is the same `7.7` the avoidance
lookahead uses. **At the tenfold speed this project ran until the throttle scale
was corrected, that came to 85,600 units — outside the 35,000 the engagement
begins at, so both arms would have abandoned on their first update.** At the
recovered speed it is about 8,560. See
[mech movement](mech-movement.md#how-the-164-was-pinned-and-what-it-costs-in-metres).

### The drive control's four fields

Named here because three of them were only inferred before:

| Offset | Field |
| ---: | --- |
| `+0x00` | torso tilt |
| `+0x04` | torso pan |
| `+0x08` | throttle |
| `+0x0C` | leg yaw |

`0x10005370`, which the arms call with the yaw helper's result, is **not** a yaw
writer: it is the aim-and-fire path, and it writes the two torso fields after
testing the aim window and drawing against the per-object cadence byte at `+0x186`
in units of `0x16` — the recovered 22-tick firing quantum, arriving here from a
second direction.

### The circle-strafe is real, absurd, and almost certainly unreachable

Arm 3 adds to the leg yaw and reverses every `0x21F` ticks — 2.98 seconds. The
cadence is what made this look like a circle-strafe from the outside, and it is.
The magnitude is the problem:

```text
10062488  MOV   ECX,[EAX + 0x1d4]    ; the direction, exactly +1 or -1
1006248e  IMUL  ECX,ECX,0x1c2        ; * 450
10062494  SHL   ECX,0x10             ; << 16
1006249a  FILD  dword ptr [EBP-0x14]
1006249d  FADD  float ptr [EDX + 0xc]
100624a6  FSTP  float ptr [EAX + 0xc]
```

`±29,491,200` into a field whose full scale is `1024`. The control update forms
the yaw rate as `field / 1024 * envelope` at `0x1003AC29` with **no clamp
anywhere in the path**, so this is 28,800 times full deflection and would make a
Mech's heading noise.

It reconciles through the gate. Arm 3 survives selection only when the movement
object's `+0xE14` reaches `655360.0`, and `+0xE14` is the **torso-pan limit** —
the control update clamps the pan symmetrically to it and writes the limit and
its negation straight into the pan target and the drive. **No object-relative
store in the module writes that field a non-zero value**; the only write is the
AI reset zeroing it, and it does that for any Mech whose skill byte is 6.

So the arm is unreachable, which is how a constant like that survives shipping.

**One fork is open and it is not settled by anything recovered.** `655360.0` is
`10 << 16`. If the runtime keeps the authored `16.16` limit raw, the gate is *ten
degrees* and every shipped Mech would pass it — were the field ever populated. If
the runtime keeps degrees, as this project's own decoder produces, nothing
reaches it. The writer was not found, and a field written through a record
pointer is invisible to an offset search; that blind spot is
[documented](mech-movement.md#why-offset-searches-cannot-settle-this-however-wide-the-net).

`mercs_sim::mission_runtime::StandIns::ai_circle_strafe` is off, and the
reasoning above is why rather than a preference.

### The skill byte

`+0x187`, clamped to `1..=6`, and **one is best**: every derived flag is a `<`
test, so a low value sets more of them. The reset derives a flag word at `+0x1F2`
from it; the three the manoeuvre layer consults are bit 1 (`skill < 4`), bit 3
(`class 1 && skill < 6`) and bit 5 (`class 1 && skill < 2`). Bit 3 clear is what
zeroes the torso-pan limit, so **the worst pilots lose their torso twist**.

### What is reproduced, and what is not

`mercs_sim::manoeuvre` carries the tables, the draw, the substitutions, the
initialisation, the teardown and the collision test that ends an arm;
`MissionRuntime::run_combat_manoeuvre` runs them. **All fourteen arms are
reproduced from their own code** as of 2026-09-11. The arms differ
mostly in the standoff they hand the throttle helper, which is why a few of them
cover most of the behaviour.

#### The arm map, and the two cases that are not where they look

Read 2026-09-11. The dispatch is `0x100622B3`, `jmp dword ptr [eax*4 +
0x100627D2]` over a fourteen-entry table, and this is that table with each
arm's body.

| Arm | Dispatch case | Body | Where it stands |
| ---: | --- | --- | --- |
| 0 | `0x100622BA` | inline | reproduced |
| 1 | `0x100622DC` | `0x1006371A` | reproduced |
| 2 | `0x1006241A` | `0x100638D4` | reproduced |
| 3 | `0x10062447` | `0x100638D4` + `0x100643E1` | reproduced |
| 4 | `0x100624E6` | `0x10063CD3` | **built 2026-09-11** |
| 5 | `0x10062528` | `0x10063D6A` | **built 2026-09-11** |
| 6 | `0x10062558` | `0x100639A8` | **built 2026-09-11** |
| 7 | `0x10062579` | `0x10063AA4` | reproduced |
| 8 | `0x100625A6` | `0x10063A3F` | reproduced |
| 9 | `0x100625D0` | `0x10063B70` | **built 2026-09-11** |
| 10 | `0x100625EE` | `0x10063F54` | reproduced |
| 11 | `0x10062507` | `0x10063D30` | **built 2026-09-11** |
| 12 | `0x10062601` | `0x10063FE5` | **built 2026-09-11**, and nothing selects it |
| 13 | `0x1006262B` | `0x10064111` | **built 2026-09-11** |

**Cases 5 and 11 are out of order in both columns**, and that is the trap this
table exists to spring first. Case 11's dispatch site (`0x10062507`) sits
*before* case 5's (`0x10062528`), and case 11's body (`0x10063D30`) sits before
case 5's (`0x10063D6A`). A reading that walks either column in address order
assigns each of those two arms to the other. The bodies are nearly identical
twins, so the mistake would not look like one.

#### The six offsets three arms rest on, settled 2026-09-11

Arms 4, 5 and 9 and the jump gate all compare the same handful of AI-object
fields, and the write-ups of arms 4 and 11 marked two of them *probable*. They
are settled from the routine that writes them, `0x10067040`-`0x100670B9`, which
forms the target's position minus the actor's, hands the difference to
`0x10067CFF` and files the answers:

| Offset | What it is |
| ---: | --- |
| `+0x50`, `+0x54`, `+0x58` | the **actor's own** `x`, `y`, `z` |
| `+0xC8`, `+0xCC`, `+0xD0` | the **target's** `x`, `y`, `z` |
| `+0xC0` | the **horizontal** distance between them |
| `+0xC4` | the **slant** distance |
| `+0xD4` | the bearing |

**The two distances are the other way round from the obvious reading**, settled
2026-09-11 from `0x10067CFF`: it answers a yaw, a horizontal distance, a slant
distance and a pitch, and the caller's out-parameters put the horizontal one at
`+0xC0` and the slant at `+0xC4`. Everything that compares a range against
`+0xC0` — manoeuvre 7's arrival, manoeuvre 5's thousand units, the patrol's
alternation — is comparing the plan distance; manoeuvre 6 is the one that
compares the slant.

**So `+0xCC` is the target's height and `+0x54` is the actor's**, where the
earlier reading had them as a standoff drawn from an authored family and a gap.
The authored family is real and belongs to something else: `0x1006EA10` bulk
converts a spawn template's `+0xBC`..`+0xE8` with `fild`, and the live actor's
copies of those offsets are overwritten by the target solution on every
retarget. A run of `fild`s from an authored record is a template copy, not
evidence about the live object.

Everything that reads them reads as a height once they are heights, and three
comparisons change meaning at once:

- **arm 4 ends when it is 2,000 units above its target**, not when the gap has
  opened past its standoff;
- **manoeuvre 9 jumps when its target is 800 units above it**, not when it is
  well inside its standoff;
- **the landing hold runs below 20,000 units of altitude**, not within 20,000
  of the enemy.

And `0x10064B58`'s second argument is a **height** rather than a range: it casts
from `(+0x50, that height, +0x58)` to the target's position, so the same routine
runs level with the actor for one caller and level with the target for the
other.

#### The jump gate, which is the only route to manoeuvre 9

`0x10062B6A`-`0x10062C0D`, in front of the table draw and replacing it:

```text
if the saved enemy is not an actor:                 return 0
if can_jump(actor, heat < 20) and skill bit 1
   and 0x1006423A(actor)                            /* blocked, and below the target */
   and 0x10064B58(actor, target_height):            /* clear up at the target */
       chosen = previous == 0 ? 9 : 0
       if chosen == 0 and rand_mod(2) != 0:  chosen = 8
       return chosen
```

**The block is a Mech's alone** (read 2026-10-20, wave 5's G11, in both
builds). The selector tests the actor's raw class against `1` once, at
`0x10062B46` (`cmp dword ptr [ecx], 1; jne 0x10062C12`; 8-bit `0x10049193`,
`jne 0x100491F3`), and that one test covers the forced unstick and this gate
behind it: anything else goes straight to the table draw. So the gate's
first answer, manoeuvre 0 for a saved enemy that is not an actor, is never
given to an aircraft, which draws `2, 3` and then `7, 13` from its own table
whatever it attacks. This project asked the gate of every class until
`RULE` version 49 (`mercs_sim::manoeuvre_gate`): spa2's two fighters, sent
at a static on the station's deck, took manoeuvre 0, whose request inside
4,500 units (`0x100636F0`; 8-bit `0x10049A13`) put them in the unstick, and
circled their target in it until they had rammed each other to death. See
[ADR 0070](../decisions/0070-spa2s-fighters-as-aircraft-and-buz1s-dropship-unseen-until-it-moves.md).

**No shipped table lists `9` as a successor and the opening draw cannot reach
it**, so without this block the jump is unselectable — which is how it stayed
unbuilt without anyone noticing it was also unreachable. The two line casts want
opposite answers at two heights: blocked level with the actor, clear level with
the target. Together they are *blocked down here, clear up there*, which is what
something worth jumping over looks like from the ground.

**And the selection's first test is a request**, `0x10062AE4`: a non-zero
`+0x1C8` is taken as the manoeuvre outright, cleared, and returned **before the
forced unstick, the gate, the draw and the substitutions**. That short-circuit is
the only reason manoeuvre 9's queued close jump ever runs — the actor has landed
by the time the next selection happens, and the ground substitution would refuse
it there. `-2` is the withdrawal rather than a manoeuvre and is not built; the
only path that writes it is the hurt-actor block at `0x100626EB`, which also
writes `4` and `6` and belongs with manoeuvre 6.

#### Arm 0 asks for the unstick inside 4,500 units

Read on 2026-09-18 from the arm's body `0x1006363A`, called by the inline case
at `0x100622BA`:

```text
retarget(actor, target)                              /* 0x1000A168 */
if not avoidance(actor):                             /* 0x100643E1 */
    drive[+0x08] = throttle(actor, +0x1FE)           /* 0x1000A20B */
    yaw = steer(actor)                               /* 0x1000A3B9, drive[+0x0C] */
    0x100635DE(actor, yaw)
else:
    yaw = bearing(actor)                             /* 0x1000AC7D */
if actor[+0xC0] < min(actor[+0x1FE], 4500):
    actor[+0x1C8] = 10                               /* request the unstick */
aim_and_fire(actor, yaw)                             /* 0x10005370 */
0x10064D7B(actor)
```

The throttle helper gives **nothing** inside the standoff (`0x1000A252`) and
an AI Mech that is not moving cannot turn (`0x1003AC7E`), so the request is
the arm's only way to keep a target that has come inside its standoff in front
of it; the next selection takes manoeuvre 10 outright and the actor moves again.
`manoeuvre::ARM0_REQUEST_DISTANCE` held the constant and nothing wrote the
request, so an actor stopped at its standoff and let a close target pass behind
its torso limit: Dead-eye against a hover truck on `tra3scn1`, 26 of 30 shots
on it, then standing still while it drove past. Built in
`MissionRuntime::run_combat_manoeuvre`.

**A departure above it, both presets** (`RULE` 116, ADR 0237): the unstick
is a charge at the target with avoidance off, and a hover truck's box (4.56 m)
is under a Catapult's lifted sweep, so Dead-eye ran each truck of the convoy
down and stood on it. Under the rule an actor of a Mech's class whose working
target is a static a path task carries along the ground (every point under
50 m) asks for no unstick, and whatever arm runs its legs drive at a place
beside the vehicle's path (`mercs_sim::path_keep_off::place`: 40 m off its
line on the actor's own side, 15 m ahead of it), never wide open and, near
the road, without the avoidance pass (as the unstick did), while the torso
tracks and fires. The place moves with the vehicle, so the legs keep
walking and can turn, which is what the request was for. The recovery itself
is unchanged; `MERCS_PATH_KEEP_OFF=charge` puts it back.

#### Arms 4 and 11: hold the bearing and shoot

Both are the same three calls, and neither writes a drive control at all:

```text
0x10063CD3 (arm 4) / 0x10063D30 (arm 11):
    retarget(actor, target)                 /* 0x1000A168 */
    yaw = bearing(actor)                    /* 0x1000AC7D, the raw bearing */
    aim_and_fire(actor, yaw)                /* 0x10005370 */
    arm 4:  return actor[+0xCC] + 2000 <= actor[+0x54]
    arm 11: return 0
```

**Neither asks the throttle helper**, where every reproduced steering arm does,
so an actor in one of them keeps whatever drive it already had while it turns
to the target and fires.

**And both of them jump, which this project left out when it built them.** The
bodies are only half of each arm; the initialiser is the other half, and for
these two it does more than set a deadline:

```text
arm 4  (0x10062ED6):  drive[+0x08] = drive[+0x0C] = 0     /* throttle and leg yaw */
                      0x100643D0(actor, 1)                /* hold the jump button */
                      deadline = now + 0x389              /* five seconds */
arm 11 (0x10062F25):  drive[+0x0C] = 0                    /* the leg yaw alone */
                      drive[+0x1E] = 1                    /* the right jet */
                      0x100643D0(actor, 1)
                      deadline = now + 0x16A              /* two seconds */
```

So *stand and shoot* is really **jump and shoot**: arm 4 goes straight up for
five seconds with no direction asked for, and arm 11 jumps to its right for two.
Arm 4 ends itself once it is 2,000 units **above** its target, which is a
ceiling and is the whole reason the arm has an early ending at all; arm 11 runs
its deadline out.

**Arm 11's direction branch is dead.** `0x10062F42` takes the right jet when the
arm parameter `+0x1D4` is `0` or `2` and the forward jet otherwise — and the
initialiser clears that parameter at `0x10062E0C`, thirty instructions earlier
and before the dispatch, so every actor in manoeuvre 11 jumps to its right.

**Both are built**, 2026-09-11, as `manoeuvre::holds_its_drive`: the runtime
skips the throttle write *and* the avoidance probe for them, which is what
"does not call it" means, and arm 4 takes its own abandon condition beside the
deadline. `manoeuvre_diagnostic` counts them per opportunity.

`actor+0xCC` and `actor+0x54` were `probable` and are now settled: they are the
target's height and the actor's own. See *The six offsets three arms rest on*
above, which is where that reading came from and what it cost. The 2,000 is
`[0x10088310]`.

#### Arm 6 is the suicide run, built 2026-09-11

```text
0x100639A8:
    retarget(actor, target)
    if the avoidance pass cleared, or what it is avoiding IS the target:
        steer(actor)                        /* 0x1000A3B9, result discarded */
        drive[+0x08] = throttle(actor, 0)   /* 0x1000A20B, no standoff at all */
    if the range to the target <= 2000:
        drive[+0x44] = 1                    /* SELF_DESTRUCT */
        return 1                            /* end the manoeuvre */
```

**All four of the unidentified pieces are named now**, and together they change
what the arm is:

- **`drive[+0x44]` is `SELF_DESTRUCT`.** `0x1003A593` reads it in the control
  update's `RUNNING` arm, arms `+0xDBC = now + 0x16A` and puts the lifecycle
  into mode `7`; two seconds later `0x1003B425` runs the destruction handler.
  So the arm's ending is the Mech blowing itself up beside what it was
  shooting at.
- **`+0xC4` is the slant distance.** `0x10067CFF` answers a yaw, a horizontal
  distance, a slant distance and a pitch, and the caller files them at `+0xD4`,
  `+0xC0`, `+0xC4` and a local — so **`+0xC0` is the plan distance and `+0xC4`
  the slant**, which is the pair the other way round from the obvious reading.
  Every arm that compares a range against `+0xC0` is therefore comparing the
  horizontal one.
- **`+0x1DC` is the object the avoidance pass is steering around**, written at
  `0x100645DE` from what the probe found and cleared at `0x10064648`. This
  project already carries it as `steering::AvoidanceState::blocking`.
- **`0x10064F05(handle)` is the map object behind a handle**, the `+0x40` of an
  actor record or the static equivalent.

So the avoidance condition is the opposite shape to every other arm's: this one
drives **through** what the pass found, when what it found is the target. That
is what ramming something looks like from inside a steering rule. And the
throttle's standoff is **zero**, where every other steering arm hands the helper
a distance to taper to.

##### And the block that selects it, which is the only one

**No table can draw manoeuvre 6**: its only successor is itself and the opening
draw cannot reach it. Its sole route is the tail of the dispatch,
`0x1006263C`-`0x10062733`, which this project had never had:

```text
if the movement gate is not zero
   and the Mech has weapons and NOT ONE of them can fire     /* 0x10064C70 */
   and the running arm does not commit to its move
   and the running arm is not already 6
   and the actor is not already fleeing:
        if rand_mod(4) != 0 and previous != 5 and can_jump(heat < 40):
            request = 4                     /* one more jump-and-shoot pass */
        else:
            request = rand_mod(100) <= +0x1AC ? -2 : 6
            if the pilot is not elite:  request = -2
```

**`0x10064C70` is *out of ammunition*.** It walks the slot array and asks
`0x10006032` of each — a live bin, or an energy class that needs none, which is
`ammunition::Supply::available` here already — and answers *yes* only when
nothing passed **and the Mech had slots to begin with**. A chassis with no
weapons was never armed and is not dry.

So the whole block is **what a Mech does when it has nothing left to shoot
with**: one more pass three times in four, and otherwise run or ram. `+0x1AC` is
the behaviour preset's threshold, already decoded here as
`pilot::BehaviourPreset::manoeuvre_threshold` and until now with no reader: `0x21`
for the first two presets and `0x64` for the third — and **`0x64` always
withdraws**, because the roll is over `0..=99` and the comparison is inclusive.
The skill flag does the same thing from the other end: **a pilot who is not
elite always runs**, where a good one may ram.

**`-2` is not a manoeuvre.** The selection's request arm dispatches it away from
the draw entirely and changes the actor's state to `4`, *flee*.

##### One route this block looks like it opens is dead

Beside the manoeuvre-4 request the block writes `+0x1D8 = 1`, and the selection
does test that field for `1` and take manoeuvre 5 on it (`0x10062CC3`). It can
never fire. Every selection is preceded by a teardown — `+0x1C4` reaches `-1`
nowhere else — and the teardown clears `+0x1D8` at `0x10063329`. The field's
only other writer is **manoeuvre 1's own body**, which is where its `1` means
something: the siege's hold phase. So the write is inert and is not reproduced,
because in this project the same field is the siege's phase and writing it there
would be a trap rather than fidelity.

##### And two things the selector's tail settles

**A request ends the running arm on the tick it is made**, `0x10062776`: the
abandon test asks whether `+0x1C8` is non-zero, so the arm the last resort
interrupts does not serve out its deadline first.

**Selection and running are on different ticks.** `0x10062270` returns straight
after initialising a freshly chosen arm, so the body does not run until the next
update. This project selects and runs in one call, which is how the six
reproduced arms were built and flown; it is recorded here rather than changed.

#### Arm 9: a jump, in three phases on `+0x1D4`

```text
0x10063B70:
    retarget(actor, target); aim_and_fire(actor, bearing(actor))
    switch actor[+0x1D4]:                   /* the phase the initialiser seeds */
      0:  if 0x10064E99(actor, 0x28) and avoidance(actor):
              jets(actor, 1)                /* 0x100643D0 */
          else:
              jets(actor, 0)
              actor[+0x1D4] = 1
              if 0x10064E99(actor, 0x14) and random_mod(4) == 0:
                  actor[+0x1C8] = 5
              actor[+0x1D0] = now + 0xB5    /* 181 ticks, one second */
      1:  if now > actor[+0x1D0]:  actor[+0x1D4] = 2;  jets(actor, 0)
          else:                              jets(actor, 1)
          steer(actor)                       /* discarded again */
      2:  if 0x100642D5(actor):  return 1
```

So it is **hold the jets for a second, then land**, and phase 0 can queue
manoeuvre `5` — the other jump arm — one time in four.

**Phase 0's second test is not the avoidance pass**, which is what this said
before. It is `0x1006423A`, and it is the *reason* for the jump:

```text
0x1006423A(actor):
    if the working target is not an actor:      return 0
    if 0x10064B58(actor, actor[+0x54]):         return 0   /* the line is clear */
    if target_height - 800 <= actor_height:     return 0
    if the jump charge is the negative sentinel: return 0
    return 1
```

so the jets go on when something is in the way and the enemy is eight hundred
units higher up. `0x10064B58` is a segment cast that answers *clear* when it
meets nothing or when the first thing it meets **is** the target.

**`0x100642D5` is the landing hold**, and it is what makes a jumping actor come
down softly rather than drop:

```text
if the charge is spent or the chassis has no thrust:  return the ground flag
jets = whatever is already asked for
if actor_height < 20000:
    if vertical_speed < -13.73:  jets = 1
    elif vertical_speed > -12.12:  jets = 0
jets(actor, jets)
return the ground flag
```

The two constants are a **hysteresis** rather than one threshold, which is why
the band between them leaves the request alone. Dispatch cases 7, 8 and 12 call
it before their bodies and throw the answer away; none of the three ever asks
for the jets, so for them it is dormant and it is not reproduced there.

**And `0x10064E99` is the one place *may this actor jump* is asked**:

```text
charge >= 6  and  fabs(thrust) >= 1e-7  and  ftol(heat) < limit
```

with the limit `0x28` for a jump and `0x14` for queueing the close jump behind
one. The thrust is the movement object's `+0xE20`, derived from the authored
rating at construction, reduced a jet's share at a time by a critical and zeroed
outright when the gyro goes — **so it is the "does this chassis have working
jets" test**, and it answers for a lost jet as well as for a rating of zero,
which a mission-wide flag could not.

**It draws from the shared random table**, which is what makes it a decision
rather than a movement: `random_mod(4)` on the phase-0 transition.

#### Arms 12 and 13: arm 7 that does not stop

**All three are one body with three endings**, which is the most useful thing
the read turned up: arm 7 is already reproduced, so most of what 12 and 13 need
is built.

```text
the shared body (0x10063AA4 arm 7, 0x10063FE5 arm 12, 0x10064111 arm 13):
    retarget(actor, actor[+0x17A])          /* the saved enemy */
    aim_and_fire(actor, bearing(actor))
    retarget(actor, actor[+0x178])          /* the working handle: a marker */
    if not avoidance(actor):
        drive[+0x08] = throttle(actor, 3000.0)      /* 0x1000A20B */
        steer(actor)                                 /* discarded */
    secondary_aim(actor)                             /* 0x10064D7B, arms 7 and 12 */
```

and then they part:

| Arm | On arrival, `+0xC0 <= 3,000` | Ends itself? |
| ---: | --- | --- |
| 7 | — | **yes**, returns arrived |
| 12 | `0x1000B29E(actor, +0x178)` | no |
| 13 | `0x1000B046(actor)`, then a **new marker at 22,500** if the working handle is the enemy itself, else drive at the enemy again | no |

**Arm 12 also re-picks while it is far away**: every `0x5A8` ticks — eight
seconds, its own timer on `+0x1D0` — if the distance `+0xC0` is over **15,000**
it calls `0x1000B046` and `0x1000B101`. Neither 12 nor 13 ever ends itself; both
run their deadline out, which the initialiser sets to `0x46B4` — a hundred
seconds.

##### The three helpers, and what arm 12 turns out to be

**`0x1000B046(actor)` releases the actor's own temporary markers.** It walks the
navigation-marker table at `0x10246088` — stride `0x54`, count `[0x100B18C4]` —
and for every marker whose flag word `+0x1C` has bit 0 set and whose owner field
is this actor's handle with family `0x200`, calls `0x10066A07`.

**Two things in that walk are not tidy, and both are built**, 2026-09-11:

- **it does not step back after a release**, and the release packs the table
  under it, so the record that slides into the released slot is skipped. An
  actor releasing a contiguous cross of four leaves **two** standing, and those
  two go on the next call — which for arm 12 is its next eight-second re-pick or
  its teardown. Measured rather than reasoned: `4 -> 2 -> 1 -> 0` across four
  calls, which is what `releasing_an_actors_own_markers_leaves_every_second_one_behind`
  asserts;
- **the one it keeps back is `+0x1A2`**, and that field is not a mystery. It
  opens at the sentinel `0x1000` and one path fills it in: `0x1000A68E`, an
  actor leaving `patrol` for `target`, plants a marker **where it stands**
  through this same allocator and keeps the handle. So `+0x1A2` is the stored
  patrol-return marker — the thing selector `0x2101` resolves to and this
  project's `AiActor::patrol_return` — and the keep-back branch is reachable for
  any actor that has been diverted off a route. Read as *the one the actor is
  currently targeting* it looked dead; read off its writer it is not.

The earlier note here said **this project needs no equivalent**, on the grounds
that arm 7's destination is a point on the manoeuvre state rather than an
allocated marker. That is still true of arm 7. It is not true of arm 12, which
is the arm whose markers have to exist in the world, so the release is built
with the allocator.

**`0x1000B29E(actor, handle)` advances the actor to its next navigation
point**, and this is the one that changes what arm 12 *is*:

```text
actor[+0xDC] = handle                    /* the held target */
0x10067E4C(actor, +1, 1)                 /* the next nav point */
if actor[+0xDC] == actor[+0x1A2]:  0x10067E4C(actor, +1, 1)   /* again */
actor[+0x178] = actor[+0xDC]             /* and drive at it */
```

`0x10067E4C(mech, step, flag)` is `NEXT_NAVPOINT` — the same routine the
player's own key reaches, in
[player-command-block.md](player-command-block.md).

**And the third argument is the whole of what arm 12 is**, settled 2026-09-11 by
reading it rather than the routine's name. `0x10067E4C` builds its option word as
`1 | (flag != 0 ? 0x100 : 0)`, and the player's key passes **zero** where
`0x1000B29E` passes **one** — so the player walks every marker and the AI walks
`0x101`, *markers this observer owns*. The ownership gate then rejects any marker
whose bit 0 is clear, which is every marker the mission authored.

So **arm 12 cannot reach a mission navigation point at all.** The only markers it
can land on are the four it planted itself, and what it does is **circulate its
own cross**, with the guns on the saved enemy throughout. *A nav-route patrol
that walks the mission's points in order* was this document's reading for one
revision and it was taken from the routine's name; the option word says
otherwise, and a runtime test now asserts that the cursor passes over both an
authored marker and another actor's.

**`0x1000B101(actor)` scatters four markers around the drive target**, read to
the end 2026-09-11, and it is what arm 12's eight-second re-pick actually does:

```text
radius = 0x1000A18F(actor[+0x178])       /* the family's own — but see below */
position, and for a static radius = 25,000, by the family of +0x178:
    0x400  the static record's own position
    0x200  the actor record's +0x50/+0x54/+0x58
    0x100  the marker record's +0x18/+0x1C/+0x20
    else   give up
place a marker at each of (x ± radius, y, z) and (x, y, z ± radius)  /* 0x10066940 */
0x1000B29E(actor, 0x100)                 /* and step the cursor onto one */
```

So beyond 15,000 units from its enemy the arm **plants a cross of four waypoints
around what it is driving at** and walks onto one of them, which is how a
distant patrol spreads its approach rather than filing straight in. The order is
the order they take slots in: `-x`, `-z`, `+x`, `+z`, all at the target's own
height, and the handle each allocation returns is **thrown away** — the cursor is
seated with the literal `0x100`, marker slot zero, and the ring's ownership gate
is what carries it from there onto something the actor owns.

**And the radius is not what `0x1000A18F` reads as**, corrected 2026-09-11 on the
instruction rather than the switch. The helper has three arms, meant to answer
the marker's own radius, `0x466A6000` for an actor and `0x461C4000` for a static.
**The actor arm has no jump at the end of it**: it writes `15,000` into the local
at `0x1000A1D6` and falls straight into `0x1000A1DD`, which overwrites it with
`10,000`. So an actor and a static answer the same number and the fifteen
thousand is dead; the earlier note here said `14,976`, which is a third figure
and belongs to the siege. Two things sit on top: `0x1000B101` replaces the answer
outright with `25,000` on the **static** arm, which is the one place the two
families differ, and the helper floors every answer at `100` — which is also what
a handle in no family answers.

| The drive target | The cross radius |
| --- | ---: |
| an actor | **10,000** — the fall-through, not the 15,000 its own arm stores |
| a static | 25,000, written by the caller over the helper's 10,000 |
| a marker | the marker's own radius, 3,000 for one this allocator planted |
| nothing | 100, the floor |

**That is the piece arm 12 waits on, and it is a world facility rather than a
rule.** Arms 7 and 13 were built without a marker allocator on purpose — their
destination is a point on the manoeuvre state — and this is the one arm whose
behaviour needs markers that exist in the world, because the nav cursor then
has to be able to *find* them. The cursor itself is nearly free: the contact
ring `MissionRuntime::cycle_contacts` is recovered and general, and it is
pointed at the player only by which actor, group and held handle it reads.

**So arm 12 needs two things**: a navigation cursor on an AI actor, which is
`cycle_contacts` read off a different actor, and **a temporary marker
allocator**, which nothing in this project has and which its own eight-second
re-pick is the only manoeuvre-layer caller of.

`0x1000B29E(actor, handle)` itself is three lines — hold the handle, step the
contact ring forward admitting the markers this actor owns, and step again if
the result is the marker `+0x1A2` names.

Arm 13's marker call is `0x10063390(actor, own_handle | 0x200, 1, 22500.0)`,
the same helper arm 7 uses at `10,000`.

##### Both facilities are built, 2026-09-11, and unflown

Five routines, all of them world facilities rather than rules, and none of them
had an equivalent here before:

| Routine | What it is | Where it lives now |
| --- | --- | --- |
| `0x10066940` | allocate a temporary marker | `World::allocate_temporary_marker` |
| `0x10066A07` | release one, and walk every handle down past it | `World::release_temporary_marker` and `MissionRuntime::release_temporary_marker` |
| `0x1000B046` | release every marker this actor owns | `MissionRuntime::release_own_markers` |
| `0x1000B101` | plant the cross of four and seat the cursor | `MissionRuntime::plant_marker_cross` |
| `0x1000B29E` | step the cursor and drive at what it lands on | `MissionRuntime::advance_nav_cursor` |

**The allocator is a bump allocator over the mission's own marker table.** The
record goes at the live count, the count goes up, there is no free list and no
reuse, and the cap is `0x80` — tested before the write, so a full table declines
rather than writing slot 128. Three of the fields it fills in are what make the
marker findable and all three are the routine's rather than a caller's: the flag
word `0x401`, the owner's handle with its family bits, and the owner's group.
The radius is `3,000`, which is also the preferred distance anything driving at
it tapers to, so an actor walking its own cross stops three thousand units short
of each point rather than standing on it.

**One of those flag bits is worth a note of its own.** `0x0400` is
`LOCAL_PLAYER_CONTACT`, whose entry in `mercs_sim::sensors` records it as
authored in two chunk families and ORed in **nowhere** in the simulation module.
The marker allocator is the exception and the only one, so an AI actor's planted
waypoints are eligible player contacts.

**The release packs the table**, which is why it is two functions here. The
`memcpy` down one stride renumbers every marker above the released slot, and the
original then walks the whole actor array moving **four named fields** down past
it — `+0x178`, `+0x17A`, `+0xDC` and `+0x1A2`. Nothing else is fixed up, so a
handle held anywhere else goes stale; that is the original's answer rather than
an omission here. **The player's held target is the one exemption**,
`0x10066BA2`: the walk skips `+0xDC` for the actor the module is flying, so
whatever the player is holding slides onto its neighbour.

**And the cursor is the recovered contact ring with the observer taken out of
it.** `MissionRuntime::cycle_contacts` had the player's actor, group and held
handle written into its body; splitting those into parameters is the whole of
what the AI side needed, and the walk, the entry and the exit are untouched. The
player's own path is the same function with the same arguments it always passed.

The three corrections above — the option word, the radius fall-through and what
`+0x1A2` is — all came out of building these, and each of them was a constant or
an argument read the plausible way.

##### Arm 12 is built, 2026-09-11, unflown — and nothing in the module selects it

**It is the fifth of this item's arms with no route in, and the emptiest.** The
other four each had a route that something else closed; arm 12 has none. Three
searches, and they were run before the body was built rather than after it
measured zero:

- **no table names it.** The class-indexed descriptor array at `0x100A0470` is
  ten descriptors over four distinct row arrays, and there is a **second
  descriptor array at `0x100A04C0`** that the pilot records at `0x1008B2F8`
  select by the actor's skill byte — a second source of `+0x202`, written at
  `0x1000829E`, that this project did not know about. All eight of those are the
  Mech table. Read out of `.data`, the complete set of manoeuvre ids across every
  descriptor is `0..=11` and `13`, and no row lists `12` as a successor either;
- **nothing writes it into the pending request.** `+0x1C8` is the only other
  thing the selection takes outright. A byte-level scan of `.text` for the
  displacement finds nineteen occurrences, fifteen of them real references and
  four false positives, and every write is accounted for: `0`, `4`, `5`, `0xA`,
  `0xB`, the withdrawal `-2`, and one computed value at `0x1006270D` that is
  `-2` or `6`;
- **nothing writes `+0x1C4` directly.** The only store of a chosen manoeuvre is
  the selection's own at `0x100627AC`; the others are the teardown's `-1` and
  the reset's.

So the dispatch's case 12 and its body at `0x10063FE5` are live code with no
caller **in the original**, not just here. It is built anyway, for the reason arm
13 was: the reading is complete, and *built and provably unreachable* is a
different and more useful state than *not built*. A runtime test forces it
through the request field.

###### And the same census found a sixth arm with no route through the draw

Not what it was written to look for. Printed per arm, *in a table* and *in a
successor list* come apart three times:

| Arm | In a table | In an opening draw | Somebody's successor | Its route |
| ---: | --- | --- | --- | --- |
| 0–4 | yes | yes | yes | the draw |
| 5–8 | yes | no | yes | a successor |
| 9 | yes | no | **no** | the pre-draw jump gate, built |
| 10 | yes | no | **no** | the forced unstick, built |
| 11 | yes | no | **no** | **a request nothing here writes** |
| 12 | **no** | no | no | none anywhere |
| 13 | yes | no | yes | a successor, in the aircraft table alone |

**Arm 11's only route in the module is `0x10064F91`**, which the weapon dispatch
calls in three places (`0x1006BF9F`, `0x1006D57C`, `0x1006D6A8`) and something
else in one (`0x1000CE29`). It reads the actor's skill bit 2, draws
`random_mod(3)`, tests the line of fire, and on a refusal writes `+0x1C8 = 0xB`
with a drawn parameter at `0x10065292` — falling back to a request for `4` at
`0x100652D8`. That is **an evasion asked for by shooting**, a sixth route into
the selector, and this project does not have it: its only request writers are
the last resort and manoeuvre 9's queued close jump.

**Read in full on 2026-09-23, the "line of fire" is the target's, not the
shooter's.** `0x10064F91(shot, firer)` takes the firer's target: its `+0xDC`,
or its persistent target when that names an actor. It acts only behind the
firer's skill bit 2 and a first `random_mod(3)`, and only when that target is
an actor not already in arm 4. If the firer's aim is within 3° and
15° of it (`0x1000AC7D`), the **target** gets a chance to dodge: skill bit
`0x41` (`0x10064E99`) and a `random_mod(3)`. It then probes sideways at
5,000 units, left or right by a coin (`0x1006484C`, `0x10018AD5`). The first
clear side sets the target's `+0x1C8 = 0xB` with the side in `+0x1D4`. With
neither side clear, and skill bit 1, it falls back to `4`. It never withholds
the firer's shot, so it is not a gate on firing into cover.

So arm 11 is reachable in the original and **unreachable here**, which is a
different statement from *built and flown*. The per-opportunity ledger on
`lut4scn1` agrees: 20,748 manoeuvre steps across eleven actors, arms 0, 1, 2, 4,
7 and 8 only, and **no step of 11**. What the owner flew when arms 4 and 11
landed together was arm 4, which holds the same jump button. The route is
recorded rather than built — it is another arm's, and it is a new mechanism in
the weapon dispatch.

##### What arm 12 does, now that it is built

```text
initialiser, 0x100630EE:
    deadline = now + 0x46B4                  /* a hundred seconds */
    0x1000B101(actor)                        /* plant the cross, no distance test */

body, 0x10063FE5:
    retarget(actor, actor[+0x17A])           /* the saved enemy */
    if now > actor[+0x1D0]:
        if actor[+0xC0] > 15,000:            /* the enemy's distance */
            0x1000B046(actor); 0x1000B101(actor)
        actor[+0x1D0] = now + 0x5A8
    aim_and_fire(actor, bearing(actor))
    retarget(actor, actor[+0x178])           /* the waypoint */
    if not avoidance(actor):
        drive[+0x08] = throttle(actor, 3000.0)
        steer(actor)                         /* discarded */
    secondary_aim(actor)
    if actor[+0xC0] <= 3,000:                /* the waypoint's distance */
        0x1000B29E(actor, actor[+0x178])
    return 0                                 /* never arrived */

teardown, 0x100632BE then the common tail:
    0x1000B046(actor)
    actor[+0x178] = actor[+0x17A]
```

**The re-pick is measured against the enemy and the arrival against the
waypoint**, and they are the same field: the body retargets twice and `+0xC0` is
whatever the last retarget put there. Reading the arrival test as a distance to
the enemy would make the arm step its cursor while it was still walking.

**The initialiser's cross is thrown away immediately for a distant enemy**,
which is the sequence rather than a defect. The common initialiser zeroes
`+0x1D0` and arm 12's case does not re-arm it, so the first thing the body does
is find its eight-second timer already due — and past fifteen thousand units it
releases what it was just given and scatters a fresh cross. The initialiser's
plant only survives for an actor whose enemy is close. Measured: two crosses,
eight markers allocated and two released on the arm's first step.

*(The original runs the body on the tick after the selection — `0x100627CE`
returns — where this project runs both in one update. That one-tick offset is
older than this arm and applies to all fourteen; it changes when the double plant
happens, not whether.)*

**The guns stay on the enemy while the legs go to a waypoint**, which is the
order of the body rather than a second target. This project splits the drive and
the aim across two functions, so the aim takes the saved enemy explicitly while a
navigating arm runs; for every other arm the working handle is the enemy and
nothing changes.

**What `+0x17A` is here.** The original's manoeuvre initialiser copies `+0x178`
into `+0x17A` for every arm and its teardown copies it back, which is what lets
an arm point the working handle anywhere. In this project `+0x17A` is
`RuleActor::targets.persistent`, which the transition-rule layer owns, so the
copy is taken on the manoeuvre state for the one arm that needs it rather than
written over the rule layer's field on every selection. For the other thirteen
the copy and the copy-back are a no-op, because nothing moves the working handle
while they run.

**One call arm 12 makes that is not built**: the secondary aim `0x10064D7B`,
which arms 7 and 12 run and 13 does not. It is a torso-pan helper gated on skill
bit 0 and it is unbuilt for arm 7 as well, so it is not an arm-12 gap.

##### Arm 13 is built, 2026-09-11, and its drawn parameter is dead

**The slot is a literal `1` and not the parameter**, corrected on the build's
own read of `0x100641EE`, which pushes the immediate. Arm 13's initialiser does
draw `random_mod(16)` into `+0x1D4` at `0x10063122`, and *the slot in the rose
that picks the first direction* was the natural reading of it — but the arm's
body never touches `+0x1D4`, and neither does the placement helper, which takes
its slot as an argument. Every leg of the patrol goes to slot 1, `+26.6°` off
the actor's own heading and 25,155 units out. **The draw is reproduced even so**,
because it consumes the shared random stream and everything downstream of it
moves if it stops happening; `manoeuvre::PATROL_SLOT` carries the correction and
a test asserts the stream rather than the value.

**What the body does on arrival is alternate**, `0x100641C1`-`0x1006422C`, and
the arm is read here in full because "arm 7 that does not stop" undersells it:

```text
if distance_to_the_working_target <= 3000:
    release the actor's own markers                  /* 0x1000B046 */
    if the working handle is still the enemy:
        plant one at slot 1, radius 22,500           /* 0x10063390 */
    else:
        drive at the enemy again                     /* +0x178 = +0x17A */
```

So an actor marches out, comes back to the enemy, and marches out again, with
the guns on the enemy throughout — the aim is taken from the saved handle before
the drive target is. In this project the destination is a point on the manoeuvre
state rather than an allocated marker, the storage difference arm 7 already
records, so *the working handle is still the enemy* is the destination being
absent and the release has nothing to release. One call of arm 7's the patrol
does **not** make: the secondary aim at `0x10064D7B`.

**And nothing in this project can select it.** Arm 13 is in the aircraft table
alone, and the census in `manoeuvre_diagnostic` — which reads each spawn's class
off its own chassis `GP` chunk rather than off the assembled runtime — finds
that the archive authors **32 spawns across 16 scenes** whose table reaches the
patrol, in raw classes 2 and 8, and that **this project builds none of them**:
`mission_runtime::actor_mechs` drops every spawn whose class is not `1`. The
first version of that census read the classes back out of `runtime.ai` and
reported class 1 everywhere, which proved only that the filter was there. So the
arm is asserted directly, by a runtime test that forces it, and the soak cannot
guard it for a second reason on top of the one arms 4 and 11 already had.

| Class | Spawns | Scenes | Built here |
| ---: | ---: | ---: | ---: |
| 1, Mech | 471 | 108 | 363 |
| 2, aircraft | 18 | 8 | 0 |
| 3 | 27 | 13 | 0 |
| 4 | 31 | 10 | 0 |
| 5 | 11 | 6 | 0 |
| 8, vehicle | 14 | 8 | 0 |

#### Arm 5: a jump approach that stops inside a thousand units

**The range test is the other way round from the way this was first read**, and
it changes what the arm is. `test ah, 0x41` after the compare branches to the
*other* block when the distance is at or under the constant, so the jets-and-
direction block runs while the target is **further** than 1,000 units and the
cut-the-jets block runs once the actor is inside it. Manoeuvre 5 flies at its
enemy and stops on arrival; it is not a close-in attack.

Two things follow. The `6,000` comparison is **live** rather than dead — read
the other way it sat inside a thousand units and could only ever take one of its
two arms — and the thresholds it picks make sense as written: a low bar on the
closing rate near the enemy and one four times higher far from it. And the
`9`/`36` pair is the other way about too: `9` inside the switch and `36` beyond
it.


```text
0x10063D6A:
    retarget(actor, target); aim_and_fire(actor, yaw = bearing(actor))
    done = actor[+0x78] != 0 or movement[+0xDD8] != 0        /* collided */
    if actor[+0x1D4] == 2:  return done                       /* already finished */
    yaw = fabs(yaw)
    wide = actor[+0xE14] < yaw < 3 * actor[+0xE14]            /* the torso-pan limit */
    if actor[+0xC0] <= 1000:
        aim = 0x10064D32(actor)
        limit = actor[+0xC0] <= 6000 ? 36 : 9
        jump_direction(actor, limit > aim ? wide : not wide)  /* 0x10064D0F */
        jets(actor, 1)                                        /* 0x100643D0 */
        if not 0x10064E99(actor, 0x28):  done = 1
    else:
        if command[+0x1D]:  actor[+0x1D4] += 1                 /* the jump request */
        jets(actor, 0)
        command[+0x20] = command[+0x21] = 0
    return done
```

**`wide` is a band, not a threshold**: the bearing has to be outside the torso's
reach *and* within three times it, which is the case where jumping turns the
whole Mech faster than the torso could pan. `actor[+0x20]` is fetched for the
target and never used.

**The direction is the forward/backward pair, not the sideways one.**
`0x10064D0F` writes drive byte `+0x20` and its complement into `+0x21`, which
are *forward* and *backward*; the right and left jets are `+0x1E` and `+0x1F`
and this arm never touches them.

**`0x10064D32` is the closing rate**, `(previous distance - current) / elapsed
ticks`, and it files the current distance as it goes — so it may be asked once
per tick and no more. The manoeuvre initialiser calls it and throws the answer
away (`0x10062F95`), which seeds the memory with the distance at selection;
without that the arm's first rate would be measured against zero.

**And the dispatch adds an ending the body does not have**: case 5 at
`0x10062543` also abandons when the jump charge has run out.

#### What the eight need, now that all eight are read

**`0x1000A20B` is the throttle helper and takes a standoff**, which arms 7, 12
and 13 all call with `3000.0`. That was one of the four unidentified helpers and
it is the one the reproduced arms already reach under another name, so it costs
nothing.

| Arm | What is missing before it can be built |
| ---: | --- |
| 4, 11 | **built 2026-09-11** |
| 12 | a **navigation cursor on an AI actor** and a **temporary marker allocator**; the cursor is the recovered contact ring read off another actor, the allocator is new |
| 13 | **built 2026-09-11**, and unreachable until this project builds a non-Mech actor |
| 6 | **built 2026-09-11**, with the last-resort block that is its only route |
| 5, 9 | **built 2026-09-11**, with the gate that selects 9 and the request that queues 5 |

**The jump jets were never a decision**, corrected 2026-09-11 on the owner's
report that the AI certainly jumps in the original. The archive agrees: on
`lut4scn1` three of the eleven AI actors carry an **authored jump rating of
`3`**, which this project already decodes into `ChassisSpec::jump`, already uses
to seed the player's own jets, and already derives a thrust from. *Can this
actor jump* is therefore authored per chassis, asked by `0x10064E99` out of that
thrust, and needed no recovery at all.

**And the substitution this document twice attributed to jump jets is not
about them at all.** It reads `+0x78` (`0x10062D5A`), not `ai[0x1E]`, and
`+0x78` is **the ground flag** — cleared at `0x100395AA` and set at `0x10039645`
whenever the feet were at or below the support, which
[mech movement](mech-movement.md) has documented as that offset the whole time.
Read the sense off the branch rather than off the name and it falls into place:
`if chosen == 5 and +0x78 != 0: chosen = 0`, so **manoeuvre 5 survives the draw
only for an actor already in the air**. Its own body ends the moment one lands,
and the one thing that puts an actor up there is manoeuvre 9 — or manoeuvre 4,
now that its held jump button is built.

So *the actor carries no jump jets* was never a condition of the substitution,
and `StandIns::ai_actors_have_jump_jets` was standing in for something that does
not exist. It is gone; `can_jump` asks the chassis instead.

**Both are built, 2026-09-11**, together with the gate that selects 9, the
request that queues 5 behind it, and the held jump button arms 4 and 11 were
missing. `manoeuvre_diagnostic` reports the gate's ledger — the survivors of each
of its five clauses — because a gate this deep cannot be judged by how often it
was asked, and on the sampled scenes it refuses at the fourth clause rather than
the first. Manoeuvre 5 does run in shipped missions: `lut2scn1` and `lut5scn1`
each reach it through the table, which arm 4's jets opened by leaving an actor
in the air for its successor draw.

#### Arm 8, the charge, and an asymmetry it exposes

`0x10063A3F` is four instructions of substance: aim with the yaw rule, then store
`1/64` — the axis maximum — into the drive's throttle field **with no reference to
the target's distance**. Every other steering arm asks the throttle helper, which
tapers to zero inside its standoff. So arm 8 is the one that closes flat out.

It is also the arm an engaged actor reaches most: the Mech table lists 8 as a
successor of 2, 3, 4, 5 and 7, which is most of the chain.

Its abandon condition is the movement object's `+0xDD8`, which the **collision
solver** writes and the spawn path zeroes — so the charge runs until it hits
something or its 10-to-20-second deadline expires. That also explains manoeuvre
10, which the selector forces when `0x10065453` finds the same field set:
**10 is the unstick after 8 runs into something.**

**The charge ends itself, and it has to.** Its body reads `+0xDD8` at
`0x10063A7B`, returns it, and the dispatch case at `0x100625C3` sets the abandon
flag on a non-zero result. The selector's own test at `0x1006273F` cannot stand
in for that, because `0x10065453` declines whenever `REVERSE_DIRECTION` is set
and arm 8's init sets it at `0x10062FDF` — so **the charge is permanently
outside the forced unstick**. The two look like one rule and are two.

Arm 10's dispatch case at `0x100625EE` tests no return value at all, so the
unstick never ends itself: it runs its deadline out or the selector ends it.

#### Arm 10, the unstick, and the one thing in it that could free anybody

The arm is recovered in full: init `0x1006308F`, body `0x10063F54`, and a
teardown case at `0x10063294` it shares with the charge.

```text
init, 0x1006308F:
    if movement->[0xDD8] != 0            /* still in contact */
       and actor->[0x1C6] == 10          /* the arm that just ended was the unstick */
       and actor->[0x7C] == -1:          /* and what was hit was not an actor */
            deadline = now + 0x2D4       /* 724 ticks, and no reverse */
    else:
            drive->[0x30] = 1            /* REVERSE_DIRECTION */
            deadline = now + 0x5A8       /* 1,448 ticks */

body, 0x10063F54:
    retarget(actor, target)                       /* 0x1000A168 */
    if drive->[0x30]:  yaw = steer(actor)         /* 0x1000A3B9, no avoidance */
    elif avoidance(actor): yaw = bearing(actor)   /* 0x100643E1 then 0x1000AC7D */
    else:              yaw = steer(actor)
    aim_and_fire(actor, yaw)                      /* 0x10005370 */
    drive->[0x08] = 1/64                          /* the axis maximum */
    secondary_aim(actor)                          /* 0x10064D7B, which opts out
                                                     for manoeuvre 10 by name */

teardown, 0x10063294:
    drive->[0x30] = 0
```

**So it is two attempts and the second is not a reverse.** The first backs out
for eight seconds. If that ends with the actor still in contact, with the
previous arm already the unstick, and with the thing it is against **not another
actor** — `+0x7C` is the collision partner handle, cleared at the top of every
update at `0x10038FA2`, and `-1` means world geometry — the second runs half as
long and drives *forward* instead. Against a wall that is the point: backing out
of one face can press you into another.

**Its steering is not distinctive.** `0x1000A3B9` is the same law as every other
arm's — proportional inside ±45 degrees, saturating at `819.2` of the leg-yaw
field's `1024` — and its throttle is the same `1/64` the charge stores. Stripped
of the reverse flag, arm 10 *is* arm 8 with avoidance switched off and no
self-abandon.

##### What `REVERSE_DIRECTION` is actually read for

A resynced sweep of the whole of `.text` finds drive byte `+0x30` touched at nine
sites in the simulation's own ranges. Six are writes — the two throttle shortcuts
at `0x1003A9C5` and `0x1003AA03`, the drive record's bulk reset at `0x1003B3A9`,
arms 8 and 10's inits, and their shared teardown. **All three reads are
steering-side:**

| Address | What it does |
| --- | --- |
| `0x10064437` | the head of the avoidance pass, which returns "nothing avoided" outright when the byte is set |
| `0x10063F6F` | arm 10's body, taking the same decision inline |
| `0x1006546B` | the forced-unstick test, declining to re-force an arm on an actor already backing out |

There is a fourth read and it is **not** steering. `0x10028BA5`, in the
throttle-band helper, sets the actor's reverse state `+0x88` to `2` from the
byte — and `0x10028BCE` copies `+0x88` into the reverse mode `+0x84` **only when
the raw class is 4**. That is exactly the coupling
[mech movement](mech-movement.md#reverse-is-a-class-4-behaviour-and-on-these-rules-a-mech-has-none)
describes, now confirmed instruction by instruction.

*(An earlier revision of this section said no such reader existed. That was a
sweep read carelessly rather than a finding, and it is withdrawn.)*

So the byte does reach a drive — just not a Mech's. For raw class 1 it sets a
state that nothing downstream reads.

**Corrected, 2026-12-07** (lane r-standoff, both builds; `RULE` 124, ADR
0246): that last sentence was wrong. For a Mech the requested gait `+0x88` is
carried into the current gait `+0x84` by the walk cycle (`0x1000DC68`, which
reference run 0005 shows: [mech movement](mech-movement.md)), so once the
cycle reaches its reverse node the drive halves and negates the speed
(`0x1003AFF2`; 8-bit `0x1002AB49`). **Arms 8 and 10 walk a Mech backward from
its target at half speed, facing it**, and the unstick does back it out. This
project hands the byte to the drive under `RULE` 124 (`mercs_sim::ai_backoff`),
with the gait's delay stood in for by an immediate reverse.

##### Which is why the unstick frees nobody, and the constraint that produces

If the byte does not negate a Mech's speed, arm 10 drives an actor at its target
at full throttle with avoidance off. Against a building between it and its
target, that is a press and not an escape — and it is what this project measures.
Turning the recovered post-integration horizontal snap on welds `bet3scn1`'s
actors to their buildings at **50,250** sustained contacts against 6,250 with it
off, with manoeuvre 10 entered ten times either way and nobody freed. The
reproducer is `mercs_sim::mech::MechState::horizontal_velocity_snap`. The weld
is pinned by `mission_collision::the_snap_still_welds`, which moved to
`dou1scn1` when `bet3scn1`'s class 4 spawns were built and changed its
engagement; its doc comment has the history.

**And the byte cannot simply be made to negate a Mech's speed, because arm 8 sets
it too.** That would turn the charge — which the project owner has flown, and
which reaches its target and collides with it — into a withdrawal. So whatever
path gives a Mech the reverse the owner sees, it is *not* "this byte negates the
speed" applied uniformly. That is a constraint on the search rather than an
answer, and it is a third consumer of the same unknown, beside reverse itself and
the collision-solver gate.

> **The paragraph that stood here said the input was absent, and it no longer
> is.** It read: "This project's world has no collision between actors, so the
> field is always clear, the charge always runs to its deadline and 10 is never
> force-selected." Actor collision now exists — see
> [actor collision](actor-collision.md) — and the charge is ended by it on all
> three measured scenes, six times out of six on `lut4scn1`.

**Manoeuvre 10 is still never force-selected, and the reason is now a measured
one rather than a missing input.** Abandonment and selection are separate
updates: `0x10062293` sends an actor with no running manoeuvre straight to the
selector and everything else to its arm, so an arm that abandons returns without
selecting. For 10 to be forced, the collision has to be *still standing* on the
next update — and a contact between two Mechs never is, because the resolution
places them at exactly the sum of their radii, the distance test is strict, and
the push throws them apart. What sustains a contact is a **fixed** obstacle, so
10 waits on the world half of the collision solver rather than on the actor half.

The shared test has three guards beyond the counter, all recovered: the actor is
not already reversing, the running arm is not one of the four that commit to a
move (**4, 5, 9 and 11**), and the running arm is not already 10.

**And the arm exposes a real asymmetry.** Its init sets `REVERSE_DIRECTION`, which
on the recovered rules reaches no drive path for a Mech — only raw class 4 copies
the reverse state into the movement mode. One arm body is therefore a flat-out
**charge** for a Mech and a flat-out **withdrawal** for a tank. Only the throttle
is modelled here; modelling the flag for a Mech would mean inventing the path
[mech movement](mech-movement.md) has already recorded as missing.
*(Superseded 2026-12-07: the path exists, through the walk cycle; see the
correction above and ADR 0246. Under `RULE` 124 the arm is a withdrawal for
a Mech too.)*

#### The other eight

They fall back to arm 0 and are labelled. The selection they came from is
faithful; what they then do is not. That split is deliberate: a faithful chain
over approximate arms keeps every recovered ratio between manoeuvres visible,
where inventing eight behaviours would bury them.

#### Arm 7, the reposition, and the slot rose behind it

`0x10063AA4` aims at the **persistent** target `+0x17A` and drives at the
**working** one `+0x178` on a 3,000-unit standoff, abandoning on arrival within
3,000. So the legs go one way and the guns stay on the enemy — a strafing run.

**The two names were the wrong way round here until 2026-09-11**, and the
sentence after them was right the whole time. The manoeuvre's own initialiser
and teardown settle it and nothing else has to: `0x10062DE8` copies `+0x178`
into `+0x17A` when an arm starts and `0x1006331F` copies it back when the arm
ends. So `+0x17A` is the **saved** enemy an arm may not disturb and `+0x178` is
the **working** handle it is free to repoint at a temporary marker — which is
exactly what this arm, and 12 and 13 with it, then do.

Where it drives comes from `0x10063390`, which the selector calls at
initialisation. That helper computes a point, **allocates a temporary navigation
marker at it**, flags the marker as owned by the actor, and retargets the actor at
it through family `0x100`. The point itself comes from a sixteen-entry table at
`0x1009FE70`:

```text
offset_x = radius / table[slot].x        ; a zero divisor gives a zero offset
offset_z = radius / table[slot].z
```

**They are divisors, not factors**, and the pairs are small integers — `1:0`,
`1:2`, `1:1`, `2:1` and their reflections. That is how sixteen headings are had
with no trigonometry, and it is why the angles come out `0, 26.6, 45, 63.4, 90 …`
rather than in even 22.5° steps. The offset is in the **reference object's own
frame** and is rotated by that object's matrix before it reaches the world.

Manoeuvre 7 passes its **own** handle, so it sidesteps relative to where it
stands rather than orbiting the enemy, at a radius of `10,000`:

| Target distance | Slots | Angles |
| --- | --- | --- |
| `>= 4000` | 3 or 15 | `+63.4°`, `−26.6°` |
| `< 4000` | 4 or 12 | `+90°`, `−90°` |

**The far pair is not symmetric**, and it is reproduced that way: the mirror of 3
is 13 and the mirror of 15 is 1, and neither appears. It falls out of the two
constants the branch adds — `-12 + 15` against `-8 + 12` — so it is arithmetic
rather than a reading of intent.

#### Arm 1, the siege, and the sector claim

Arm 1 calls the same helper with the **target's** handle and a radius of
`14,976`, which is what makes it a surround rather than a sidestep. Which bearing
it takes is `0x100652E6`, and that is the part worth having.

**Where the actor already stands is a sector of the target's own facing.**
`0x10064ABF` resolves the actor *from the target's point of view*, takes its
relative bearing, and normalises it into `0..360`; the caller then turns it into
an octant:

```text
sector = ftol(bearing / 45.0 + 0.5)     ; >= 8 wraps to 0
```

**The divide and the rounding term are dropped by the decompiler**, for the third
time in this subsystem — they sit between the `CALL` and the `ftol` with the value
on the FPU stack. Read from the C output the test is `bearing >= 8`, which no
ordinary geometry fails, and the whole eight-sector rule looks like dead code. It
is an octant, and sector 0 is dead ahead of the target.

The claim then keeps a besieger **out of the target's frontal arc**:

| Sector the actor is in | Sector it takes |
| --- | --- |
| 0, dead ahead | 2 or 6, drawn — the flanks |
| 1 or 7, the front quarters | 3 or 5 |
| 2, 3, 4 | first unclaimed of `2, 3, 4`, else 4 |
| 5, 6 | first unclaimed of `6, 5, 4`, else 4 |

**The scan starts at the flank, not at the actor.** An actor already directly
behind the target is still sent to sector 2 when 2 is free; its own sector only
chooses which side it comes from. "Walk outward from where you are" is the
natural misreading and is not what the code does.

`target + 0x1F6` is the eight-byte occupancy array, and it lives on the
**besieged** actor: every besieger increments a byte while it holds that sector
and decrements it when it lets go, on abandonment and on every re-claim. The
re-claim runs every `0x21F` ticks off the same field the circle-strafe reverses
on, so a lance that loses a member closes the gap.

The returned slot is `sector * 2` — the even half of the rose, eight bearings at
45° in the target's frame — and the actor drives there in two phases: travel at a
4,000-unit standoff, then hold, resuming travel if it drifts past 4,500. Unlike
manoeuvre 7 it does **not** end on arrival; its 20-second deadline is what ends
it.

**One reproduced defect.** The dead-ahead branch tests occupancy on the
*besieger's* own array rather than the target's, so its "if that flank is taken,
take the other" almost never fires — an actor's own array is zero unless
something is besieging *it*. Reproduced because it is what the original computes.

**What it costs, measured.** Arm 1 is 24 % of manoeuvre ticks. Turning its
steering on takes the soak's AI shots from 165 to 106 with the random stream held
fixed — the largest single behavioural cost of any arm, and expected: an actor
orbiting to a bearing 14,976 units away spends most of the trip with the enemy
outside its torso pan. Across a 60,000-tick run a lance holds up to three
distinct sectors at once and never takes the frontal one, and no claim is left
behind when a manoeuvre ends.

**What it costs, measured.** On the soak, arm 7 takes 4 % of manoeuvre ticks over
eight runs averaging 8 seconds each — so it arrives rather than timing out on the
50-second default deadline. AI shots fall from 230 to 180 when its steering is
enabled with the random stream held fixed, which is the arm doing its job: an
actor driving 63° to 90° off its target spends part of the run with the enemy
outside its torso pan limit and cannot fire. Repositioning costs shooting time,
and that is the trade the manoeuvre exists to make.

## Target representation and lifetime

Runtime targets are compact 16-bit handles:

```text
bits 8..11  object family
bits 0..7   family-local slot
bit 12      invalid/unresolvable marker
```

Confirmed families are:

| Family bits | Resolved object |
|---:|---|
| `0x0100` | navigation or mission marker |
| `0x0200` | live actor |
| `0x0400` | static world object |

The resolver rejects out-of-range, inactive, destroyed, self, and otherwise
contact-ineligible objects as applicable to each family. The full
contact-eligibility gate order, option mask, and range clamp are specified in
[Sensor contacts and target lock](sensor-contacts-and-target-lock.md). Failure
sets bit `0x1000` on the active handle. Successful resolution writes a shared
target solution into
the AI object, including world position, horizontal bearing, vertical angle,
and distance. The target and firing paths therefore consume the same resolved
geometry.

Three target fields have distinct roles:

- the persistent target records the state/order objective;
- the current target can be redirected temporarily by combat behavior;
- the active resolver handle selects which object currently populates the
  shared target solution.

State entry normally copies persistent to current. Some completion paths copy
the current target back into the persistent field, while patrol/follow-style
paths can restore the original objective after engaging another actor.

## Symbolic selectors and nearest-candidate choice

Values with selector bits `0x2000` or `0x4000` are expanded before ordinary
target resolution. The recovered namespace is:

| Selector | Kind | Resolution |
|---:|---|---|
| `0x2100` | singleton | **the asking actor's group's home** (`0x100427F3`, 8-bit `0x1002FEF0`): the first bound target of the group's first kind-`0x20` objective, and **where the group has none, of its record 0**. No shipped record is of kind `0x20`, so the fallback always applies: record 0's first bound target is the group's start marker in all 533 groups of the archive. Corrected 2026-11-22 (`RULE` 107, ADR 0214): this row said only "supported but absent from the corpus", and the selector was built as one world-wide value that no mission supplied |
| `0x2101` | singleton | actor's stored patrol-return navigation marker |
| `0x2200` | singleton | player actor |
| `0x2201` | singleton | leader of the actor's group |
| `0x2202` | singleton | actor itself |
| `0x4200` | iterable actors | player group in single-player; player-aligned actors in multiplayer |
| `0x4201` | iterable actors | actors on a different non-neutral allegiance |

The patrol-return marker is created when a patrolling actor diverts to engage a
target, allowing the later transition table to return it to the interrupted
route. Direct values without `0x2000` or `0x4000` selector bits pass through as
runtime handles.

For an iterable selector, the nearest-candidate helper:

1. expands candidates in table order;
2. rejects handles whose required active flags are absent;
3. resolves each candidate to refresh its distance;
4. compares the floating distance after the legacy `ftol` conversion;
5. retains only a strictly nearer candidate;
6. validates the selected persistent and working handles again before return.

Both searching conditions share that iterator and differ only in the comparison
and the starting limit:

```text
best = none
limit = resolved_range_operand          # see ai-transition-rules.md
running = limit

for each candidate from the iterator:
    if not eligible(candidate): continue        # the shared eligibility test
    if not resolve(candidate):   continue        # refreshes the shared solution
    nearest inside:   if ftol(distance) < running: running = ftol(distance); best = candidate
    farthest outside: if running < distance:       running = ftol(distance); best = candidate

nearest inside:   succeed when running < limit and best exists
farthest outside: succeed when limit < running and best exists
```

The two success tests are mirror images, so a search that never improved on its
starting limit reports nothing rather than reporting the limit's own candidate.
The nearest search compares two `ftol`-converted integers; the farthest compares
the *float* distance against an integer running value. That asymmetry is
recovered, not tidied.

### The eligibility test

The shared test at `0x1000AD13` rejects by default and accepts only when a flag
bit is **clear**. Three things reject before the flag test is reached: any of
the four high handle bits set — which covers the invalid marker at bit 12 — a
handle belonging to no family, and a handle whose record is absent.

The mask depends on a mode word, and only two choices are reachable:

| Mode | Mask | Effect |
|---|---|---|
| 1, 2, 4, `0x1000` | `0x0004` on actors and statics; markers skip the test | rejects the destroyed |
| 8, `0x100` | `0x0020` on all three families | rejects the **already identified** |

Both masks are existing vocabulary — `DESTRUCTION_B` and `IDENTIFIED` from
[sensor contacts](sensor-contacts-and-target-lock.md). The second mode reads as
a search for something not yet known.

Every other mode leaves the mask **uninitialised** and tests against whatever
was on the stack. That is a defect rather than a behaviour, and the
reimplementation refuses those modes instead of reproducing a stack read. The
two searches use mode 2.

### The reactive search, and how weak its preference is

The reactive helper at `0x100098FF` walks the candidates once and keeps two
answers: the nearest outright, and the nearest that no cooperating peer has
claimed. A peer claims its working target while in `target` or `attack` state,
unless it carries any of `0x0016` — the two destruction bits and the dormant bit
— or the per-group cooperative value is `4`. Only actor candidates can be
claimed; a marker or static object enters both answers unconditionally.

**The preference is much weaker than its description.** The claim test and the
assignment to the unclaimed answer are guarded by the *same* flag, set only when
the candidate just improved the running nearest. A candidate that is not an
improvement is therefore never examined for claims and can never become the
unclaimed answer — so once the nearest is claimed, nothing farther away replaces
it, and the unclaimed answer stays whatever earlier candidate happened to
improve and go unclaimed. It works only when iteration order puts an unclaimed
candidate first.

Both answers are then re-validated through the ordinary nearest-inside search
and either can be dropped by it. That is the sixth step of the helper described
above, and this is what it validates against.

Opcode 7 chooses between the two answers on a per-actor flag, and is suppressed
entirely when either of the actor's low two flag bits is set.

Ties therefore keep the first candidate encountered. The shipped AIT tables use
`0x4201` nine times, `0x2201` six times across condition and destination fields,
`0x2101` twice, and `0x2100` once. No declared rule uses `0x2200`, `0x2202`, or
`0x4200`, although executable paths support them. In `target` state, one
branch prefers a suitable actor candidate not already claimed by a cooperating
unit; other states use the general nearest result.

## Group relationships

The BWD `STAR` table supplies a team identity, allegiance, and formation name
for each runtime group. Allegiance 0 is player-aligned, 1 is opposing, and 2 is
neutral. The archive contains 537 group records and no other allegiance value.
See [BWD STAR team and formation table](../formats/bwd-star.md).

The hostile iterable accepts a candidate exactly when its allegiance differs
from the caller and the candidate is not neutral. The player-force iterable is
asymmetric: in single-player it selects actors whose group leader is the player;
in multiplayer it additionally accepts allegiance-zero actors.

## Reactive acquisition

Before the ordinary state handler runs, an unlocked AI object performs a
reactive scan. It searches the live-actor table for an eligible actor that:

- is active and not destroyed;
- is currently in `attack` state;
- has this AI object as its current target;
- belongs to a different allegiance.

Neutral actors are not categorically excluded here: unlike the hostile-set
iterator, this path already requires the candidate to be attacking the caller.
When found, the object transitions to `target` state against that actor. An
associated-unit path may first clear the state of a cooperating object; the
ownership meaning of that association remains unnamed. Explicit lock flags,
already being in `target`/`attack`, and certain existing-target combinations
suppress this reactive transition.

The scan is `0x1000A058` (8-bit `0x10006BE0`), called from `0x10008A55`
(8-bit `0x100057D0`): it walks the object table `0x1025F2E0` (8-bit
`0x10195BA0`) in order and takes the first object carrying neither lifecycle
bit (`+0x14 & 6`) whose **persistent** target `+0x17A` is this actor's index
with `0x200`, that is on another side (`0x1002A83A`) and whose state `+0x176`
is 3. The peer claim of the reactive search (`0x100098FF`) reads the same two
fields.

### A fleeing actor is not turned back

Read 2026-10-24 in both builds (R19r). The acquisition is called for every
AI actor out of state 12, `flee` included: the dispatcher (16-bit
`0x10008407`, 8-bit `0x100047E0`) calls the transition pass (`0x1000854B`,
8-bit `0x10005500`) for an object under AI control and runs the state
handler (`[state*4 + 0x1008B580]`, 8-bit `0x1006A728`) only when the pass
returns zero; the pass calls the acquisition first (`0x10008562`, 8-bit
`0x10005510`), ignores its answer, then walks the rules of the state the
actor is now in. **But the acquisition's first test is the order flags'
bit 0** (`[+0x17E] & 1`, 16-bit `0x10008A5E`, 8-bit `0x100057D7`): set, it
returns before its scan. And **`flee`'s entry writes `+0x17E = 1`**, whole
(16-bit `0x1000A763`, 8-bit `0x1000710E`, slot 5 of the entry tables
`0x1000A9FB` and `0x100072B4`), as `dead`'s does (`0x1000A78E`, 8-bit
`0x10007130`); the out-of-ammunition withdrawal writes it again beside its
change (16-bit `0x10062B17`, 8-bit `0x10049318`). So in both builds a
fleeing actor is never turned back by the acquisition, whoever attacks it,
and the reactive search (opcode 7, `0x10009B7C`, 8-bit `0x10006856`) and
the group's engage-on-sighting (`0x1000C353`, `0x1000C423`; 8-bit
`0x10008588`-`0x10008671`) refuse it on bits 0-1 too.

**Leaving `flee` does not clear it**: its exit arm (`0x1000A59C`) clears
`0x10` alone. Every other writer of `+0x17E`, in either build: the AI reset
(`= 0`, `0x1000835B`; 8-bit `0x10005386`), the player's orders (`= 0` then
the arm's bits, or *Engage at Will*'s `&~3`; `0x1000B6D0`-`0x1000B789`, 8-bit
`0x10007C99`-`0x10007D09`), the record change (`&~3` then the record's bits,
after its state change; `0x1000BC46`-`0x1000BD3C`, 8-bit `0x10008098`,
`0x10008131`), the work assignment (`|=` the record's, after its change;
`0x1000CA12`, 8-bit `0x10008A69`), the engage-on-sighting (`|0x20 &~0x40`,
`0x1000C492`, 8-bit `0x100086BC`) and the entry's mask for the player's own
group (`&3` on entering any state but `attack`, `0x1000A642`, 8-bit
`0x1000704C`). So an actor that has fled stays deaf to the acquisition, in
whatever state its rules take it to next, until its group's record changes
or it is ordered.

**This project did not write it until R19r**, and under both builds' mark
(which lasts) that pulled a Mech the player had hit out of `flee` on every
tick it fled. Traced per actor (`player_attack::ReactionTrace`): in the
census's `mcc1scn1` fight all 191 reactions were one actor, AI 2, out of
ammunition: the attack handler's withdrawal put it in `flee`, the next
tick's acquisition put it in `target`, the arrival rule (`350`) in `attack`
on the same pass, so its handler did not run, and a tick to ten later the
attack handler withdrew it again, from tick 7,475 to 8,319; the flee
handler never ran in that time. In his Classic `bet3` flight brought to 71
the same cycle took bet3's AI 3, 584 times between ticks 18,796 and 19,962,
standing disarmed and facing him (within 45 degrees on 583 of them)
instead of running. Neither a table rule nor the 70% armour (R15's `bet2`
LBT) took either back to `flee`: the withdrawal did, each time. Built under
`RULE` 71's both-builds value (`PlayerAttack::latches_flee`): `flee`'s
entry and the withdrawal write the flags to 1, and the record change and
the work assignment now write their bits after the change, as both builds
order it. `dead`'s write and the player's group's mask are built since
R19s, below.

### The entry's two other writes: `dead`'s latch and the lance mask

Read again in both builds on 2026-10-25 (R19s), confirming R19r's census.
The state change's exit-and-entry function (16-bit `0x1000A5E5`, 8-bit
`0x10007000`, called with the actor and the state it enters, from
`0x1000AF67` and the death reset) makes two more writes of `+0x17E`
between the exit's dormant test and the entry's switch:

```text
if new_state != 3 && actor[+0x08] == object[player][+0x08]:   /* the player's group */
    actor[+0x17E] &= 3                 /* 16-bit 0x1000A61C-0x1000A651, 8-bit 0x10007027-0x1000704C */
switch new_state + 1 (13 entries, 0x1000A9FB / 0x100072B4):
    state 4  flee: actor[+0x17E] = 1   /* 0x1000A763 / 0x1000710E */
    state 11 dead: actor[+0x17E] = 1   /* 0x1000A78E / 0x10007130, then shutdown's arm */
```

The two builds are the same shape instruction for instruction (the 8-bit
build's mask is one `and [esi+0x17E], ecx` with `ecx = 3`). The mask runs
first, so `flee`'s and `dead`'s 1 stand after it.

**Who reads the bits the mask clears.** Every reader of `+0x17E` in either
build (a whole-image sweep of `+0x17E` operands, 16-bit and 8-bit): bit 0,
the reactive acquisition (`0x10008A5E`, 8-bit `0x100057D7`); bits 0-1,
opcode 7 (`0x10009B7C`, 8-bit `0x10006856`) and the engage-on-sighting
(`0x1000C353`, `0x1000C423`; 8-bit `0x10008588`-`0x10008671`); `0x10`, the
exit arms of `target`, `recon` and `patrol` before report 10 (`0x1000A57E`,
`0x1000A532`, `0x1000A4B5`; 8-bit `0x10006F34`-`0x10006FAE`), whose voice
arm is empty; and `0x40`, the acquisition's preset path: an actor with
`+0x1A8` set (the behaviour preset's first field, configuration slot 5)
asks the reactive search for a peer already claiming its attacker
(`0x100098FF(actor, attacker, -3, ..)`, a group member in `target` or
`attack` against it), stands back when that peer carries `0x40`, and
otherwise puts the peer in `idle` (`0x1000AF67(peer, 0, 0, 0)`) and takes
the attacker itself (16-bit `0x10008AE9`-`0x10008B40`, 8-bit
`0x10005830`-`0x1000586E`). `0x20` (the engage-on-sighting's) has no reader.
So in both builds the mask's only consequences are report 10's silent arm
and, for a lancemate claiming an attacker another lancemate with a preset
reacts to, being idled rather than deferred to. **This project builds
neither reader** (the preset path is not in `reactive_acquire`, report 10
is unbuilt), and reads bits 0-1 alone, which the mask keeps: the mask
changes the flags here and nothing an actor does.

**What `dead`'s latch does depends on what follows the entry.** The
player's Shutdown order (state 11) writes the flags to 0, makes the change,
then sets `0x12` (16-bit `0x1000B6EA`, `0x1000B727`, `0x1000B77D`-`0x1000B789`;
8-bit `0x10007CAD`, `0x10007CC5`, `0x10007D01`-`0x10007D09`): `0x13`, so a
lancemate ordered to shut down is deaf to the acquisition, opcode 7 and the
group's engage until ordered again; without the latch it held `0x12`, and
an enemy attacking it turned it to `target`, its exit waking the reactor.
The record change into state 11 (kind `0x800` or `0x10`) clears bits 0-1
and sets the record's after the change, so a group a record holds there
keeps its record's bits and wakes when attacked as before (the table in
[What wakes a powered-down group](ai-transition-rules.md#what-wakes-a-powered-down-group)).
The work assignment never enters 11; a table rule into 11 keeps the latch.

Built as `mercs_sim::entry_flags` under `RULE` 77's both-builds value (a
placeholder): `entry_flags::enter` from `MissionRuntime::run_transition`
after the exit's wake and before the entry's arms; `MERCS_ENTRY_FLAGS=before`
and every recording before 77 make neither write. See ADR 0099, section 6.

### What puts the player in attack

Read 2026-10-24 in both builds (R19). The player's object runs no
transition pass, so nothing writes its `+0x176` but one function, **the
attacker mark**, 16-bit `0x1000B392(actor, target)`, 8-bit `0x100079F0`:

```text
if actor != local player and not networked:  return     /* 0x1000B39B; 8-bit 0x100079FD */
obj = table[actor]
if not (obj[+0x178] == target|0x200 and obj[+0x176] == 3):
    log "%6ld : %2d Mech %2d has attacked mech %2d"      /* the debug sink 0x100315E2 */
obj[+0x17A] = target | 0x200                             /* 0x1000B41E; 8-bit 0x10007A70 */
obj[+0x176] = 3                                          /* 0x1000B428; 8-bit 0x10007A67 */
```

It has two callers in each build, found three ways (the index's calls, the
`E8`/`E9` byte scan, the packed address: no table holds it):

- **the hit**, `0x10011638` in the projectile update `0x10010F40` (8-bit
  `0x1000BFF7`): `mark(shot owner +0x50, struck actor)` on every direct hit
  on a node with the actor flag `0x100`, after the damage dispatcher and
  whether it took the damage or not, on whatever side the struck actor is.
  A seeker's arrival names the chassis's top node, which has no actor flag,
  so it marks nothing; a splash (`0x10012D1A`) never calls it;
- **the contact**, `0x100084CE` in the dispatcher `0x10008407` (8-bit
  `0x10005492` in `0x100047E0`): for an object not under AI control
  (`[obj+0x10] != 2`), when its collision counter `[+0x20]+0xDD8` is not
  zero and its partner `+0x7C` (the actor sweep's, `0x10034569`, cleared at
  the top of each physical update, `0x10038FA2`) is in an opposing group
  (`0x1002A7C1` gives 1), `mark(obj, partner)`. The dispatcher runs at the
  head of the control update (`0x1003A560`), so it reads the last physical
  update's contact.

**It lasts until the next mark** or the AI reset of the player's own death
or spawn (`0x10008330`, from `0x10036427` and `0x10007F7B`; 8-bit
`0x10005360`). Every writer of `+0x176` and `+0x17A` in either build is the
spawn, that reset, the leader succession `0x10009417` (over the dead
leader's own group), the state change `0x1000A44F` and its entry
`0x1000AF67` (an AI object's alone), the manoeuvre start `0x10062DD7` and
the static fixup `0x10066A07`. So a Mech the player struck once stays
attacked by him, its own death included, until he strikes or touches
another; a lancemate or a neutral he strikes takes the mark too, and the
enemy he was marked against is let go. (A neutral can then answer him; a
lancemate, on his side, cannot.)

**This project before R19** published him as attacking what lay under his
reticle (`MissionRuntime::player_aimed_at`) on a tick his weapons fired,
and nothing on any other tick; until 2026-09-12 that was the nearest hostile
inside the AI's `±10°` firing window, and its documents kept saying so. The
reticle's validators refuse a powered-down Mech, so under it shooting a held
group woke nobody, and a ram never counted; measured per opportunity over his
36 stage 11 flights, 13% of its marks were shots that missed and 15% of his
hits came from outside it (ADR 0099). The
window stays the AI's own firing gate (`AI_AIM_WINDOW_DEGREES`); nothing of
the player's uses it now. Both builds' mark is `PlayerAttack::Struck`
(`RULE` 71, a placeholder; ADR 0099), in both presets; the stand-in is
`PlayerAttack::Aimed`, every recording before 71 and
`MERCS_PLAYER_ATTACK=aimed`. See `mercs_sim::player_attack`.

### A static object is a target only by order

Read in both builds on 2026-10-24 (stage 12's R16, wol1scn1's rescue
helicopter). Both searches an actor makes on its own walk **actors**: the
reactive acquisition above (16-bit `0x1000A058`, 8-bit `0x10006BE0`) and the
sighting every hold, idle and follower carries in `DEFLT`, the
reactive-nearest search over the hostile-actor selector `0x4201` (16-bit
`0x10009B73` into `0x100098FF`, 8-bit `0x10006850` into `0x10006660`). So a static
object, a building or a flown placement, is attacked only when a record's
order names it: the work assignment (`0x1000C4C4`) hands its bound handle to
an idle or following actor as a `target` order, and the `target` and
`attack` rules then treat it as any target, its position the one its path
task carries. wol1's helicopter (`WOL1ARE5` #1, 500 hit points, both
archives) is named by one such order: group 1's record 1, released once the
player's own record 5 puts him within 500 m of the group. Groups 2 and 3
are ordered at the player alone. This project's runtime reproduces it:
with the player waiting 450 m from Nav Alpha's group, its Kit Fox is sent
at the helicopter at tick 868 and attacks it from 350 m (`R16`'s
`held_wake::the_groups_asked_for_watched`, authored). Stage 12 adds a
departure that lets every wol1 defender sight it, as the lowest priority
(R16r): never while the player or one of his lance is inside the same
range (by the defender's own sighting search, `0x4201` reactive-nearest),
and turning from it at once, sent by a sighting or by group 1's order, on
the nearest such hostile that comes inside it; see
[ADR 0095](../decisions/0095-lut4s-ravine-group-wakes-on-sight-wol1s-defenders-engage-the-helicopter.md)
(a placeholder) and `mercs_sim::craft_defence`.

## The pursuit driver

One generic update drives six of the twelve states. It resolves the target,
then dispatches:

| State | Bearing | Throttle | Extra |
|---|---|---|---|
| 2 `target` | resolved | banded | clears both fire controls, then fires |
| 4 `flee` | resolved **plus 180**, `fmod 360` | fixed `0.015625` | — |
| 5 `follow` | resolved | banded | torso sweep, then a follow-specific step |
| 6 `recon`, 7 `patrol`, 8 `go-direct` | resolved | banded | torso sweep |

Every other state that reaches this handler — 1 `avoid`, 9 `rest`, 10 `shutdown` —
falls to a default arm that writes throttle `0.0125` for an AI object and steers not
at all. `attack` does not reach it: it has its own handler, and that handler steers
nothing whatever.

Flee is therefore not a separate steering rule: it reverses the bearing and runs
the ordinary yaw command against it. The reversed value is written back to the
AI object's bearing field, but the resolver refills that field at the top of
every update, so it does not accumulate and an actor does not alternate.

Within each arm the order is **avoidance, then throttle, then yaw**, and it is
not interchangeable — see the one-tick lag below.

## Pursuit steering

The resolved horizontal bearing is reduced relative to chassis heading and
wrapped into the signed `-180..180` region. The wrap is a **single step**, not a
modulo: one turn is added below `-180` or subtracted above `+180`, and the upper
comparison is inclusive while the lower is strict. Both operands are already
inside one turn wherever it is reached, so a single step is exact there and a
modulo would differ only on inputs the original never receives.

The yaw command written to the movement control object is:

```text
if bearing_error < -45: yaw = -819.2
if -45 <= bearing_error <= 45: yaw = 819.2 * bearing_error / 45
if bearing_error > 45: yaw = 819.2
```

Thus the central 90-degree window is proportional and larger errors saturate.
The movement ramp documented in [mech-movement.md](mech-movement.md) smooths
this command before applying it to world heading.

The normal throttle helper uses target distance `d`, preferred distance `p`,
current yaw command `y`, mobility-class value `m`, and heat `h`:

```text
if d < p:       throttle = 0
if p <= d <= 2p: throttle = 0.0125
if d > 2p:      throttle = 0.015625

if m is 2 or 8:
    throttle = 0.015625

if throttle != 0 and abs(y) > 45:
    throttle = 0.015625 - (abs(y) / 1.5) / 65536
    throttle = max(throttle, 0.0015625)

if h > 65:
    throttle = throttle / 2

if throttle < 0.0015625:
    throttle = 0
```

The comparisons at `p`, `2p`, yaw `45`, heat `65`, and minimum throttle are
inclusive or strict exactly as shown. The heat threshold and the `2p` factor are
`double` constants; the rest are `f32`. The meanings of mobility classes 2 and 8
remain intentionally neutral.

### The turning reduction lags the turn by one tick

`y` is not the yaw this update is about to command. The helper reads it from the
movement control object, and the driver calls the throttle helper **before** the
yaw helper, so on any update that reaches it `y` is the value the previous
update wrote — or the value avoidance wrote, on a tick where avoidance did.

An implementation that closed that loop within a tick would make a hard-turning
actor slow one tick earlier and would change every approach it makes. It is
reproduced rather than repaired.

### Preferred distance

Preferred distance is a property of the target's **family**, taken from the
handle and not from the pursuer:

```text
family 0x100 (navigation marker): p = the marker record's own radius
family 0x200 (actor), 0x400 (static object): p = 10000
no family — an unresolved or invalidated handle: p = 100

if p < 100: p = 100
```

The marker radius is read from the marker table at the handle's slot, at the
same `0x54` stride the contact path uses.

## Driving an actor from these rules: both bridges recovered

The pursuit commands are recovered, but they are expressed in the original's own
units and this project's boundary contract is a unitless `-1..=1`. Wiring the AI
into `mercs_sim::mission_runtime` needed both bridges, and they turned out to be
of different kinds.

**The yaw bridge is recovered, exactly.** `AI_MAXIMUM_YAW` is `819.2` and
`LEG_PAN_INPUT_RANGE` is `1024.0`:

```text
819.2 / 1024 = 0.8
```

So an AI actor commands at most **four fifths** of the leg-yaw authority a player
has. That ratio is a relationship between two recovered constants, not a chosen
scale, and `mission_runtime` divides by `LEG_PAN_INPUT_RANGE` on that basis. A
test asserts the arithmetic so the claim cannot rot.

**The throttle bridge is recovered, and it was never the AI's problem.** This
entry used to read: `AI_FULL_THROTTLE` is `1/64` against the player's `5/32`, so
`0.015625 / 0.15625 = 0.1` makes an AI actor a tenth of a player's speed, and
"a scale factor is missing from the AI path".

**No factor was missing from the AI path.** The player's `5/32` was wrong and the
correct full scale is `1/64` — the same constant, the same axis, the same
maximum. See
[how the `1/64` was pinned](mech-movement.md#how-the-164-was-pinned-and-what-it-costs-in-metres),
where the AI's own values are one of the three readings that pin it: `0.015625`
full, `0.0125` closing — four fifths — `0.0015625` as the floor, and `1/256` for
the avoidance crawl, which is a clean quarter of full throttle on this scale and
an implausible 2.5 % on the old one.

So `mission_runtime`'s division by `AI_FULL_THROTTLE` is a change of units into
this project's `0..1` demand and nothing more. An AI actor at full throttle now
moves at exactly a player's top speed.

**The method note is the point.** A discrepancy was recorded here, attributed to
the side that looked unrecovered, and parked. It belonged to the side that looked
settled. **When two subsystems disagree by a round factor, the one with more
evidence behind it is not thereby the right one** — a factor of exactly ten
between two constants that feed the same field is a reason to re-read both.

**Preferred distance needed no bridge.** It is recovered and is a property of the
target's family, `10000` for an actor, so the runtime uses
`steering::PREFERRED_DISTANCE_OBJECT` directly. An early revision of the runtime
carried a chosen `30000` labelled as a stand-in; that was simply a failure to read
[preferred distance](#preferred-distance) above, and it is corrected.

**Firing cannot be faithful yet, and this is why.** The recovered cadence is
`next_decision = absolute_ticks + random_mod(N) * 22`, where `random_mod` reads a
**127-entry table whose contents are untraced** and `N` is a per-object
configuration byte this project does not read. Both are prerequisites, so any
cadence implemented now is an invention. What *is* recovered and used is the
**±10 degree aim window**; a fixed interval stands in for the decision, labelled
as such in `StandIns::ai_fire_interval_ticks`. See
AI weapon-decision cadence.

## What the AI should feel like, from the project owner

Recorded because it is **not derivable from the module** and it is the acceptance
target any AI work should be judged against:

- Enemy Mechs **fall behind steadily** when a player runs in a straight line — but
  partly because they do not take a direct path while targeting, rather than purely
  because they are slower.
- **Running from a fight is a bad idea**, because rear armour is much thinner than
  front.
- **A competent player who stands their ground should have the upper hand** against
  AI Mechs, assuming their own Mech is not already coming apart.

### What the state machine settled, and what it did not

The state machine is wired now — both order paths, the reactive acquisition, the group
forwarding, the state handlers and obstacle avoidance — so the two consequences that
used to be pending can be stated.

**"They do not circle-strafe or reposition" resolved into two different
answers.** No shipped rule takes an engaged actor anywhere but between `target`
and `attack` across the 35,000-unit arrival boundary, and the `attack` handler
computes no steering itself — but it delegates to
[the combat-manoeuvre selector](#the-combat-manoeuvre-selector-at-0x10062270),
which is now traced. **Repositioning is real and was missing**: an engaged actor
runs a Markov chain of closing, standing off, flanking and withdrawing
manoeuvres. **Circling is not**: the one arm that strafes is gated behind a field
nothing writes, and its yaw constant is 28,800 times full deflection, which is
what an unreachable arm looks like.

What the state machine did add is the layer *above* the fight: a group parks on its
bootstrap record, takes an order, sends one actor at a time to engage, retaliates when
shot, and returns each actor to what it was doing when its target dies.

**The throttle scale is settled, and not by watching a pursuit.** It was never
going to be: an actor does not beeline — the obstacle probe can put it around a
lancemate — and *what its probes hit* is this project's choice rather than a recovered
one, so "falls behind" confounded a lower top speed with an indirect path whose
indirectness is a stand-in. It was settled by reading the player's side instead. See
[both bridges](#driving-an-actor-from-these-rules-both-bridges-recovered).

**One consequence of the corrected speed is worth recording, because it is new
behaviour rather than a slower version of the old.** Two actors that probe each other
and are within a probe length — about 5,300 units at full throttle, where it used to
be 53,000 — lock into a permanent mutual avoidance: neither dismisses the other, since
only the *working target* is dismissed, so both crawl and arc away instead of closing.
At the old speed the transient was over before the arc bent them. The deadlock belongs
to `ai_avoidance_probes_actors`, which is a stand-in, so it is recorded rather than
tuned; it is also the first sign that the probe geometry is now the right *size*, since
a 53,000-unit lookahead was 530 metres.

**Fleeing is punished now.** `MissionRuntime::resolve_impact` computes facing from
where the shot came from relative to the target's own forward vector, and the struck
section's own front or rear armour takes the damage. The soak records rear hits as a
distinct count for exactly this reason.

## Obstacle override and cadence

Before ordinary pursuit steering, an obstacle helper casts up to four probes
along a speed-derived lookahead. It returns whether it has overridden the
steering, and the driver skips the throttle and yaw helpers when it has.

### Entry gates

Three conditions abandon the query before anything else, including before the
cadence gate — so a gated actor neither probes nor consumes its cached answer:

- a movement-state value is zero. What it holds is not established beyond *the
  query does not run when it is zero*;
- **no side is cached and the commanded throttle is zero.** The conjunction is
  the point: an actor already avoiding keeps probing at a standstill, which is
  how one that its own avoidance stopped ever discovers the way is clear;
- the reverse-direction input flag is set.

### Lookahead

```text
lookahead = horizontal_speed / 7.7
if mobility_class != 1: lookahead = lookahead / 2
if lookahead < 0.3:     lookahead = 0.3
probe_length = lookahead * 5000
```

Class 1 is the class that keeps its full lookahead; the halving applies to every
other. The floor is what makes a stationary actor probe at all: without it every
probe would degenerate to the actor's own position.

The lookahead is recomputed **only when no side is cached**. An actor already
avoiding keeps the one it discovered the obstacle with, so the fan does not
collapse as the actor slows into the thing it is avoiding.

### The probe fan

Probe endpoints come from a sixteen-entry table of paired **divisors**. An
endpoint component is `probe_length / divisor`, and a zero divisor yields zero
rather than an infinity:

```text
index:   0        1        2       3       4
pair:  (0, 1)  (2, 1)  (1, 1)  (1, 2)  (1, 0)   ... continuing around the turn
```

The sixteen endpoints therefore lie on the perimeter of a **square** of
half-width `probe_length`, not on a circle, so the diagonal probes reach about
forty percent further than the straight-ahead one.

Only the first four indices are used. A non-negative avoidance side walks them
forwards; a negative side takes `(16 - index) & 15`, mirroring the fan without a
second table. Index 0 is straight ahead and is the same entry either way.

### Side, accumulation, and the command

The side is chosen once, from the first blocking object, and held while cached:

```text
relative_bearing = bearing(blocking_object) - heading, single-step wrapped
side = +1 if the sign bit is set, otherwise -1
```

Zero is not a possible answer — the test is on the sign bit alone, so a bearing
of exactly zero takes `-1`.

Each blocked probe adds `trunc(side * 819.2 / 4)`, which is `±204`. The written
yaw is the **negation** of the clamped total:

```text
yaw = -clamp(sum, -819.2, +819.2)
```

Two inversions cancel: the fan is cast across the obstacle to measure how wide
it is, and the actor turns away by an amount that grows with the count of
blocked probes. Four blocked probes sum to 816, just inside the clamp — the
probe count and the divisor are the same design decision seen twice.

A probe that hits an object the per-hit dismissal accepts **stops the pass**
without contributing, which is not the same as a clear probe.

The throttle written alongside is `0.00390625` whenever any probe past the first
was cast, and the *normal* throttle when only the straight-ahead probe ran. The
normal throttle is the fixed `0.015625` for every object except the
player-controlled one — see the recovered quirk below. Mobility class 6, and
only class 6, has both commands overwritten with zero afterwards.

### Clearing, and the mirrored re-probe

When the straight-ahead probe comes back clear and the bearing error to the
target is within one degree, the cached obstacle and side are both dropped.

If a side survives that test, one further probe is cast on the **opposite**
side, starting from the edge of the actor rather than its centre. A hit adds the
bare side value — `±1`, three orders of magnitude below the clamp. It does not
steer. What it does is keep the total non-zero, which is the condition for
writing a command at all, so a still-boxed-in actor gets the normal throttle
instead of being left to accelerate on stale commands.

### Cadence

The avoidance result is cached, and a cached tick returns the previous verdict
and **writes no commands** — the ones already on the control object stand.

```text
player-controlled object:      next = ticks + 10
any other, obstacle cached:    next = ticks + 90
any other, none cached:        next = ticks + 181
```

This is an AI/query cadence layered over the per-frame movement update, not a
physics timestep.

**What it does to a fast craft** (wave 5's R13, 2026-10-22): a Mech turns a
few degrees in the 90 ticks a cached verdict stands; sig3's and sig4's
pirate DropShip (`DROPZ`, raw class 8, 74 m/s, the wide yaw envelope) turns
40 and covers 37 m. Flying to Nav Alpha down a valley whose ridges stand
above its height (the straight line crosses one 140 m high), each refresh
that meets a ridge turns it 40 degrees off, and each hand-back turns it 40
degrees back, so it weaves the whole way, in the archive's world under
either preset's steering (its heading swinging 1,720 to 2,707 degrees a
minute) as in the owner's flights. Both builds share the cadence (R10's
read), so the original weaves too. **Corrected in both presets** (`RULE`
version 63, a placeholder; `mercs_sim::craft_course`,
[ADR 0087](../decisions/0087-the-flying-craft-climb-at-their-rate-circle-while-they-wait-and-fly-their-course.md)):
a flying craft (`MechState::flies`) re-probes no later than 10 ticks after
any refresh, the player's cadence; the pass is otherwise unchanged. The
DropShip's heading then swings 258 to 297 degrees a minute down the same
valley and it reaches Nav Alpha 5 to 6 s sooner. `MERCS_CRAFT_COURSE=cached`
keeps the cached refresh.

> **Correction.** Earlier revisions of this document had the two non-player
> intervals the wrong way round — 90 for no obstacle and 181 for one. The
> arithmetic is a borrow-trick on the cached object pointer and has now been
> read twice, once decompiled and once as instructions. It is the way round that
> spends work where it buys something: an actor that knows it is blocked
> re-probes twice as often as one in open ground.

### A recovered quirk: the player's normal throttle

For the player-controlled object the normal throttle is not a throttle. It is
loaded as an **integer** from a field that the torso sweep uses as its 0/1
direction flag, and converted, so the value written is `0.0` or `1.0` against a
full throttle of `0.015625`.

This is recorded rather than repaired. The field, the load width and the sweep's
use of the same offset are all confirmed; what is not established is whether the
path is reached often enough on the player object for it to matter.

### Both builds, and which way the pass turns (R10, 2026-10-21)

Read again in both builds for wave 5's R10 (Python and capstone; nothing
committed). The 16-bit pass is `0x100643E1`-`0x10064805`, its probe builder
`0x1006484C`, its per-hit dismissal `0x10064806`, its side helper
`0x10064A18` and its clamp `0x10064B24`. **The 8-bit build's is the same
rule** at `0x1004A330`-`0x1004A670` (probe builder `0x1004A6C0`, dismissal
`0x1004A680`, side helper `0x1004A860`, clamp `0x1004A930`), in 16.16 fixed
point: the lookahead is the horizontal speed's octagonal approximation times
65,536 over `0x7A120` (so a divisor of about 7.63 against the float build's
7.7), halved for every class but 1, floored at `0x4CCC` (0.3); the probe
length is the lookahead times `0x13880000` (5,000); the dismissal compares
the normal's `Y` with `0xC41B` (0.766); the throttle is `0x400` (1/64) when
only the straight probe was cast and `0x100` (1/256) when any later one was;
class 6 zeroes both; the cadence is 10, 181 or 90 ticks by the same
borrow-trick. Neither build has a separate path for vehicles: the class
changes only the lookahead (halved for all but 1) and class 6's zeroing.

**The pass turns toward the obstacle, not away from it.** Both builds' side
helper takes the bearing of the blocking record's position (`+0x34`,
`+0x38`, `+0x3C`; this project the collider box's centre) through the same
polar helper the pursuit's bearing comes from (`0x10067CFF`, which fills
`+0xD4`), relative to the heading `+0x60`: negative gives side `+1`, anything
else `-1`. The yaw written is the negated clamped sum of `side * 204`, so a
positive relative bearing gives a positive yaw, which turns the actor the way
the pursuit turns it toward a target at a positive bearing error: toward the
obstacle's position. The fan is cast on the other side (a negative side
mirrors the table), so each blocked probe there adds to a turn toward the
obstacle. *Side, accumulation, and the command* above, where the actor
"turns away", is the document's earlier reading and is not what the
instructions do; measured in
this project (`r10_steering_tests`, bet4's SRM Carrier at 47 s) the turn took
the vehicle into the building it was skirting. Recorded, then corrected:
since R11 (below, *Classic's clear side*) both presets turn to the clear
side; `MERCS_AI_SIDE=centre` and every recording made before `RULE` version
54 keep this turn.

**Speed near an obstacle**, in both builds: every refresh whose straight
probe is blocked writes the crawl, a quarter of full throttle, and the 90
ticks that follow write nothing, so the crawl stands; once the straight probe
clears with the target more than a degree off, the pass returns no override
and the pursuit steers at the target for that refresh's 90 ticks with the
obstacle still cached.

### Steering round at speed (Enhanced, R10)

The owner's Q12 of stage 7: "Dead-Eye still slows down and struggles a bit
at the lip that had him stuck previously. Navigating around it while
maintaining full speed would be much better." His Q21: "the hostile vehicles
within the city are terrible at navigating around the buildings currently".
`mercs_sim::mission_runtime::steer_round`, `Rules::ai_steering` (`RULE`
version 50 and ADR 0068, placeholders), Enhanced's column; Classic, every
recording made before the version and `MERCS_AI_STEERING=recovered` run the
recovered pass.

**Measured first** (the client's ignored `r10_steering_tests`, his stage 8
flights replayed with no window, each AI actor traced tick by tick against
what its pass cached and every probe's hit): Dead-Eye on tra3 spent 43.3 s of
his first 81 avoiding at a mean 5.0 m/s against his 11.9, 16.4 s of it at the
crawl, in a one-second cycle of crawl-and-turn-away and turn-back at the
target, and pressed the lip 21 updates; bet4's SRM Carrier spent 44.8 s
along one building's side at 2.0 m/s against its 6.0 (33 contacts, two
turn-backs) after turning into it; bet4's Armored Scout pressed a building
94 seconds at full throttle without its pass ever seeing it, its 15 m probe
(halved for a vehicle and floored) no longer than its own 14.8 m collision
reach.

**The rule** keeps the recovered pass, cadence, cached obstacle, fan and yaw,
and changes five things around it, each from the measurement:

1. every probe is cast the prober's collision radius further, so it sees as
   far past its own front as the recovered lookahead says;
2. a new obstacle's side is the diagonal (the fan's own 45 degrees, at the
   probe's length) that is clear, else away from the obstacle's centre, the
   bearing reported to the recovered pass so its fan and yaw follow;
3. the crawl stands only where the straight probe meets the obstacle within
   the actor's turning radius at its speed under the yaw the pass wrote (the
   leg-yaw envelope's rate) and its reach; anywhere else the normal throttle
   is written (an emplacement keeps the recovered command);
4. a hand-back with the obstacle still cached casts a probe toward the goal
   (no further round than a right angle, no longer than the goal is far);
   where it is blocked by anything but the goal itself, the actor holds its
   course at the throttle the recovered helper gives a straight run, until
   the next refresh;
5. L10's ground-following ray also runs where the level cast met nothing
   (climbing tra3's dune the cast from Dead-Eye's feet met no face where the
   ray found the wall 49 m ahead).

After, the same replays: Dead-Eye avoided 18.9 s at 11.1 m/s with no crawl
and no contact, reaching Nav Alpha 25 s sooner (81.4 s against 106.5);
the SRM Carrier's building took 3.4 s and 5.5 s at 5.3 and 5.0 m/s with no
contact, and it reached its goal 10 m off at 91 s (before, 163 m off at
101 s); the Armored Scout drove 542 m (before 81) and stalled 3 seconds of
82. Over relief_ai's two instruments (recipe 6 at strength 20), see ADR
0068's table.

### Classic's clear side (R11, both presets)

The owner's Q11 of stage 9: "I think we should actually match it to our
enhanced behaviour as this strikes me as a bug (if an AI hits an obstacle,
it should attempt to go around it, not through it, obviously) so we'll treat
this as a bug fix for Classic as well", and in the session, "clear-side turn
only is acceptable". `steer_round::ObstacleSide`, `Rules::obstacle_side`
(`RULE` version 54 and ADR 0080, placeholders), **Clear in both columns**.

Read again for it (capstone, nothing committed): the 16-bit side helper
`0x10064A18` and the 8-bit `0x1004A860` each take one record's position,
the polar helper's bearing less the heading, wrapped, and its sign; neither
looks to either side before choosing.

Under the recovered pass, a new obstacle's side (the first blocking hit with
no side cached) is chosen as the round rule's item 2 chooses it, the fan's
own diagonals at 45 degrees cast **at the recovered probe's length**, the
turn to the one that is clear, away from the obstacle's centre where both
are clear or both blocked, and reported to the pass as the hit's bearing so
its fan and yaw follow. Nothing else changes: the probe length, the crawl,
the cadence, the cached obstacle and the hand-back are the recovered pass's,
so an actor turned to the clear side can still crawl along a face and be
turned back into it at the hand-back (items 3 and 4 above are Enhanced's
alone).

Measured per decision (`mercs-app`'s `obstacle_side` instrument, every
scene idle for two minutes under Classic's stand-ins and floor, the side the
only thing moved): 83 sides chosen, 80 of them other than the centre's; box
contacts 6,402 to 4,901 ticks, other world contacts 5,360 to 3,982, box
contacts within ten seconds of a box decision 7.0 to 5.2 a decision. On his
stage 8 tra3 flight (R10's instrument, `MERCS_R10_SIDE=clear`) Dead-Eye
avoids 30.8 s against 43.3, crawls 12.4 s against 16.4 and never touches the
lip (21 contacts); on bet4 the SRM Carrier turns away from the building it
met but the recovered crawl and hand-back then press it into the next
building's corner (194 contact ticks); the Armored Scout's probe, no longer
than its own reach, is unchanged. See ADR 0080 section 2.

**And the held course** (R11's follow-up; the owner: "Lets see how classic
goes with R10's 'hold the course while the goal is blocked' as well. ideally
we want to resolve most of the poor behaviour if we can."):
`steer_round::AiHold`, `Rules::ai_hold` (`RULE` version 56, a
placeholder), **Held in both columns**. Under the
recovered pass, a hand-back with the obstacle still cached casts the round
rule's probe toward the goal (item 4 above) at the recovered probe's length;
blocked by anything but the goal, the actor holds its course at the straight
throttle until the next refresh. The crawl stays the recovered one. With the
clear side, over the corpus box contacts fall 6,402 to 3,879 ticks and other
world contacts 5,360 to 3,844 (both builds against Classic now); on his
flights Dead-Eye avoids 20.4 s at 8.5 m/s with a 4.0 s crawl and no contact
(43.3 s at 5.0, 16.4 s, 21) and bet4's SRM Carrier rounds the city with no
contact (35). **Item 1, the probe past the actor's size, is not taken into
the recovered pass**: measured on top of the held course it freed bet4's
Armored Scout (stalled 2 of 72 s against 83 of 94) but pressed mcc5's
Mongoose into a building for its last 46 s (1,480 contact ticks against 0);
`steer_round::AiReach::PastSize` keeps it as a measurement's knob. See ADR
0080 section 4.

**And item 1 only where the probe is short of the actor's size** (R11's
second follow-up; the owner: "if it's proving to give a better result then
yes"): `AiReach::PastSizeWhereShort`, `Rules::ai_reach` (`RULE` version 57,
a placeholder), in both columns. On a refresh where the prober is a ground
actor whose collision radius reaches the probe the pass casts (its lookahead
as the pass takes it: the cached one while a side is held, else recomputed
from its speed, so a vehicle's halved lookahead floored at 15 m against bet4's
Armored Scout's 15 m), every probe is cast its radius further; any other
actor's probe is the recovered one. Nine actors in the corpus qualify, every
one that chassis. On top of the held course the Scout stalls 2 of 81 s
against 101 of 112 (idle) and 2 of 72 against 83 of 94 (his flight); no
other actor it acts on moves, and mcc5's Mongoose stays free. See ADR 0080
section 5.

## The torso sweep

States 5 through 8 run a sweep before steering. Only mobility class 1 does
anything:

```text
interval = 32 if abs(commanded_throttle) >= 1e-7 else 64

if ticks + interval < next_step: next_step = ticks + interval
if next_step <= ticks:
    pan = pan + (outward ? +5 : -5)
    if abs(pan) > 45: outward = !outward
    next_step = ticks + interval
```

The deadline is clamped **down** before it is tested, so an actor that starts
moving picks up the shorter interval immediately rather than serving out a
deadline set while it was stationary. The reversal comparison is strict, so a
sweep landing exactly on 45 takes one more step outward.

## Firing relationship

The `target` state clears the two fire controls, resolves its target, computes
throttle and yaw unless avoidance has overridden them, and then calls the
representative firing path with the bearing from the legs (`0x1000A3B9`, or
`0x1000AC7D` under avoidance). Both aim routines take the window against the
torso (the bearing less `+0x6C`) and, every update, ask the torso for the pan
the bearing gives (`0x1000A35D`, drive `+0x04`): an emplacement turns its
guns this way (`RULE` 141, ADR 0281). That path predicts a moving actor's future position
from target velocity and projectile timing before applying the independently
documented aim windows and randomized fire cadence. See
project notes.

## Reimplementation consequence

Classic compatibility should preserve target handles, separate persistent and
working targets, selector expansion order, strict nearest comparison, state
entry copying, and the exact steering arithmetic. World lookup and relationship
tests should be injected interfaces so AI decisions remain deterministic and
testable without renderer or physics-library objects.

`mercs-sim::ai` implements the confirmed state IDs, runtime target handles,
symbolic-selector decoding, allegiance candidate predicates, yaw, and throttle.
`mercs-sim::steering` implements the pursuit driver, the single-step wrap,
preferred distance, the probe fan and its side and cadence rules, and the torso
sweep, re-exporting the yaw and throttle helpers rather than copying them.

`mercs-sim::acquisition` implements the candidate iterator, the eligibility
test, both searches and the reactive helper, and adapts them to the transition
rules' `RuleWorld`.

Geometry remains at the interface boundary because it requires instantiated
mission state. `steering` decides *which* probe to cast, from where and how
long, and an injected `ObstacleWorld` rotates it into world space and answers;
`acquisition` decides which candidate to ask about, and an injected
`AcquisitionWorld` resolves it to a distance.

Two of the rule conditions are only partly covered. The arrival condition's
navigation bookkeeping — patrol-return storage and the `patrol`-state working
target rewrite — is actor state the adapter does not own, so it records which
markers arrived and leaves the bookkeeping to its caller. The forward-event gate
needs the group-associated actor, which the adapter cannot reach, so it declines
rather than pretending an event was delivered.
