# AI transition rules and mission-order ingestion

Status: **confirmed structure and control flow, rule-table slot assignment, the
state-change guard and its entry modes, the spawn state, and both order paths;
several predicate operands remain neutral**

This note describes how Titanium turns mission orders into per-actor AI state
transitions. It separates three different data layers that the original engine
couples at runtime:

1. `MTBL` mission records provide objective/order masks and target data.
2. A compiled lookup maps the first active order bit and group role to an `AIT`
   profile.
3. Packed `AIT` rules decide later state transitions.

The evidence is static analysis of `mercsw.dll` SHA-256
`0E3D7CCCB004EB7DC9FF8F6E9935AE1A9A71DEE3A69E52DBFD1CF42543662376`
and a read-only corpus check of `MW2.PRJ` SHA-256
`1F4410C0B80F5AB62BFF64F1919B44E9123D8822365C4E77FD0D10A7FA178985`.
Addresses below apply only to that DLL.

## `AIT` resource set

Startup function `0x1000B435` loads resource IDs 1 through 9 from PRJ group
`AIT`. The directory symbols establish these names:

| ID | Symbol | Declared states | Declared rules | Retained bytes |
|---:|---|---:|---:|---:|
| 1 | `DEFLT` | 9 | 14 | 0 |
| 2 | `FDEFEND` | 1 | 1 | 96 |
| 3 | `FDESTROY` | 1 | 1 | 96 |
| 4 | `FLEAVE` | 1 | 1 | 0 |
| 5 | `FRECON` | 4 | 5 | 36 |
| 6 | `LDEFEND` | 1 | 1 | 84 |
| 7 | `LDESTROY` | 1 | 1 | 56 |
| 8 | `LLEAVE` | 1 | 1 | 0 |
| 9 | `LRECON` | 4 | 7 | 0 |

`F` and `L` are supported as follower and leader by the profile selector:
`0x1000BD9F` compares the actor ID with the selected group-leader ID and chooses
the corresponding column. Bytes after a table's declared rules are retained
PRJ storage, not additional declared rules; the new parser reports but does not
interpret them.

### Which slot each table lands in, and why `DEFLT` is always present

The nine resources are wildly uneven — `DEFLT` declares nine states and fourteen
rules while `LDESTROY` declares one of each — and an actor carrying only its order's
profile would have almost no behaviour at all. It does not. The three rule-table
slots at object offsets `0x148`, `0x14C` and `0x150` are filled like this:

| Slot | Written by | Contents |
|---:|---|---|
| 0 | the spawn path `0x10007F35` | matrix **row 0**, the no-order default: `DEFLT` |
| 1 | nothing | always empty |
| 2 | both order paths | the profile the live record's first order bit selects |

The AI reset at `0x10008330` clears all three by installing the `-1` null profile
into each, and the spawn path then calls the selector with index `0`. **The matrix
is indexed by first-set-bit plus one**, so row 0 is a row no order bit can reach,
and every one of the six per-actor-type matrices holds `DEFLT` in both of its
columns there. The matrices are in fact byte-identical to one another, so the actor
type is not a discriminator at all — the earlier reading that types 1–6 shared a
matrix and type 8 borrowed type 5's understated it.

An actor therefore always has `DEFLT` underneath, and an order layers on top of it.
The merge's later-layer-wins rule is what makes that useful rather than redundant.

## Packed table schema

All integers are little-endian. A table starts with a state directory:

```text
u16 state_count
repeat state_count times:
    i16 state
    u16 rule_count
repeat sum(rule_count) times, grouped in directory order:
    AiTransitionRule rule
remaining bytes:
    retained/unknown resource storage
```

Each rule is exactly 12 bytes:

| Offset | Type | Meaning |
|---:|---|---|
| `+0x00` | `u16` | condition opcode |
| `+0x02` | `u16` | selector A |
| `+0x04` | `i16` | selector B or numeric condition operand |
| `+0x06` | `u8` | success-gate opcode |
| `+0x07` | `i16` | destination state (unaligned) |
| `+0x09` | `u16` | destination selector (unaligned) |
| `+0x0B` | `u8` | unknown/padding; zero in every declared Titanium rule |

The table walker at `0x100086F6` computes the rule start as
`2 + state_count*4 + preceding_rule_count*12`. It merges matching-state rules
from actor table slots 2, 1, then 0. A later layer therefore has first priority.
Rules duplicate an existing `(condition_opcode, selector_a)` pair are skipped.
The per-actor merged list holds at most the available six pointer slots,
including its null terminator.

## Selector substitution

Resolver `0x1000A10F` substitutes three special selector values:

| Value | During condition evaluation | During destination evaluation |
|---:|---|---|
| `0x0040` | working/current target | working/current target |
| `0x0025` | zero | condition result handle |
| `0x002A` | persistent target | persistent target |

Other values pass through unchanged. This explains rules that acquire a handle
and then enter a new state with selector `0x0025`.

After substitution, the target iterator recognizes the singleton and iterable
selector namespace documented in
[AI targeting and navigation](ai-targeting-and-navigation.md). In the 32
declared Titanium rules, the authored high selectors are `0x2100`, `0x2101`,
`0x2201`, and `0x4201`; the executable also supports player, self, and
player-force selectors not used by those resources.

## An order enters a state from outside

The pass below is how an actor moves itself. The **player's orders** move it
too, through the same machinery: `0x1000B57F` walks the actors a selector
yields and, for each, runs the current state's exit arm, writes the ordered
target into both target fields, enters the ordered state and rebuilds the
merged list. The order codes **are** states — `2` target, `3` attack, `5`
follow, `7` patrol, `8` go-direct, `11` the shutdown state.

Two properties of that path belong here rather than there. An order is refused
unless one of the actor's **three rule layers declares the state**
(`0x1000AEEA`), so what a lancemate will accept is authored per actor. And the
walk's "allowed" flag is **set once before the loop and only ever cleared** —
the same shape as the match flag below, in a second loop. The full read is in
[the Command Computer](command-computer.md#what-an-order-actually-does).

## Condition opcodes

Evaluator `0x1000854B` runs the reactive acquisition at `0x10008A55`, then walks
the merged list. Per rule it substitutes both operands, checks the pending
event, evaluates the condition through an eight-entry dispatch table at
`0x1008B5B8`, applies the gate through a five-entry table at `0x1008B5D8`,
resolves the destination selector, and calls the normal state-change path.

**The pass ends when a gate takes a destination**, which is not the same as when
a condition succeeds — see the gate table below.

| Opcode | Implementation | Confirmed operational behavior |
|---:|---|---|
| 0 | **null** | no implementation; see the pending-event check |
| 1 | `0x1000964C` | choose nearest valid candidate strictly inside a range |
| 2 | `0x10009720` | choose farthest valid candidate strictly outside a range |
| 3 | `0x10009546` | arrival/inside-range test with navigation-target side effects; delegates to opcode 1's search |
| 4 | `0x10009511` | return selector A unchanged |
| 5 | `0x10009528` | always false; used by the inert `state = -1` profile records |
| 6 | `0x10009C69` | return selector A when the target **fails** the lifecycle test — destroyed, invalidated, or naming no record |
| 7 | `0x10009B73` | reactive nearest-valid acquisition using actor range configuration |

### Opcode 6 succeeds when the target is gone, not when it survives

**Correction.** This document previously described opcode 6 as returning selector A
when the target *passes* a status test, and the reimplementation followed. The
polarity is the other way round, and three readings agree:

- `0x10009C69` calls the shared eligibility test at `0x1000AD13` and returns zero —
  failure — when that test returns zero;
- `0x1000AD13` returns **1 for rejected**: it initialises its answer to `1` and
  clears it to `0` only when the candidate's rejecting flag bit is clear;
- the nearest-inside search at `0x1000964C` resolves a candidate only when the test
  returns zero, which is the same convention read from the other side.

So the condition means *my target is gone*. Read the other way it makes the shipped
tables incoherent rather than merely different: `DEFLT`'s `attack` state leads with
this condition under the resume gate, so an actor whose target was **alive** would
have abandoned its attack on the first tick of every engagement. Read correctly it
pairs with the reactive acquisition, which saves the actor's previous state on the
way in precisely so that this rule can resume it.

The condition's success path also fires a notification through `0x10010985`,
and it is reproduced now. The report is the literal `5` — *reports target
destroyed* — pushed at `0x10009CAD` between the eligibility test and the
return, behind two guards of its own: the asking actor's group's formation
anchor must be the local player, and the report is addressed to the actor's
formation slot. **The report is not a field on the rule record**, which is
what this document and the effects handover both expected to find; every one
of the module's seven posting sites pushes a literal. `ForwardingRuleWorld`
records the success the way it already records a forwarded event, and
`MissionRuntime` posts it. See [lancemate voices](lancemate-voices.md).

### The pending-event check is not opcode 0

Opcode zero's dispatch slot is null, and the pending-event match is a separate
check applied to **every** rule before its condition:

```text
if rule.condition_opcode == actor.pending_event_code
   and substituted(rule.selector_a) == actor.pending_event_target:
       matched = true
       actor.pending_event_code = 0        # consumed
```

A matched rule's condition is not evaluated at all, and the handle its
destination's `0x0025` resolves to is the substituted selector A rather than a
condition's answer. Nothing in the shipped tables uses opcode zero; a rule that
did would reach the null slot unless this check caught it first.

**The match flag is set once before the loop and never cleared.** If the
matching rule's gate declines the destination, every *later* rule is taken as
successful without its condition being evaluated. This is recorded as a quirk
of the recovered control flow, not as a design.

### Range operands differ by condition

The summary this document previously gave — `-4` is the far range, `-2` and `-1`
are other configured ranges, zero is the family radius — is a **union across the
three searching conditions**, not a rule any one of them follows. Each reads its
own subset and lets every other value fall through to ordinary arithmetic:

| operand | 1 nearest inside | 2 farthest outside | 7 reactive nearest |
|---:|---|---|---|
| `-4` | `-400` world units | actor far range | `-4` hundreds |
| `-3` | unbounded (`100000000`) | zero | `-3` hundreds |
| `-2` | `-200` world units | configured range | configured range ÷ 100 |
| `-1` | `-100` world units | `-100` world units | configured range ÷ 100 |
| `0` | zero | family preferred radius | family preferred radius |
| `n>0` | `n × 100` | `n × 100` | `n`, unscaled |

Opcode 3 substitutes the family radius for a zero operand and then searches as
opcode 1 does. Opcodes 4, 5 and 6 do not read the operand.

The reactive search takes its operand in hundreds of world units and scales
internally, which is why its sentinels *divide* by 100 where the others
multiply.

A sentinel used outside its own condition's subset becomes a **negative limit**,
which no distance satisfies — so it does not mean *unbounded* or *default*, it
means the condition never succeeds. The shipped tables never do this: each
sentinel appears under a condition that recognises it. That is a check on this
reading rather than a coincidence.

Semantic names remain deliberately broad where the candidate filter itself is
not fully decoded.

## Success-gate opcodes

| Opcode | Implementation | Behavior | Ends the pass |
|---:|---|---|---|
| 0 | `0x10009F38` | accept the destination unconditionally | yes |
| 1 | `0x10009F4E` | clear the saved slot, then accept | yes |
| 2 | `0x10009F6A` | save current `(state, target)`, then accept | yes |
| 3 | `0x10009FE8` | resume a saved `(state, target)` and suppress this rule's destination; accept its own only when nothing is saved | only when nothing was saved |
| 4 | `0x1000B48E` | forward an event to the group-associated actor and suppress this rule's destination | no |

Gates 3 and 4 return "destination not taken", and the evaluator's loop
**continues** rather than ending. A later rule can therefore override an actor
that has just resumed, and a forwarding rule does not stop the rules below it
from running.

**After a resume, the loop continues down the resumed state's list.** The
evaluator reads the rule pointer from `[actor+0x144]` afresh on every step, and
the state change a resume makes ends by rebuilding that list in place for the
new state (`0x1000AF67` calls `0x100086F6`, which empties `[+0x144]` and
refills it). The index is not reset, so the next rule read is the new state's
rule at the next index. For the shipped `attack` state this matters. Its list
is *target lost → resume*, then *patrol return farther than the far range →
resume*, then *working target farther than 350 → target it*. A lancemate that
resumes `follow` on its kill has the formation anchor, the player, restored as
its working target. `follow` has one rule, so the original's pass ends. This
project walked the rest of `attack`'s list until 2026-09-23, and its last rule
sent the whole lance after the player.

## What a state change actually does

Every transition — from the evaluator, from a gate, from either order path, from the
reactive acquisition — goes through `0x1000AF67`, and it does more than store a
number.

```text
if destination_state == -1: return                  # the sentinel is refused
if not any_rule_table_layer_declares(destination_state): return   # ← the guard
clear or save the saved slot, per the caller's flag
if destination_state == 5 and destination_selector == 0x2201 and self is group leader:
    destination_state, destination_selector = 0, 0   # a leader follows nobody
resolved = expand(destination_selector)
persistent_target = resolved
working_target    = resolved                        # entry copies persistent to current
run the state-entry hook, storing destination_state
rebuild the merged rule list
```

**The leader rewrite was built and never called until 2026-09-18.**
`ai_rules::classic_follow_leader_entry` carried it and only its tests reached
it, so a group leader whose `attack` rule resumed to *follow the leader*
(`0x2201`) followed itself and never went idle — and the work assignment takes
a leader only when it is idle. On `tra3scn1` that left Dead-eye, alone in his
group, destroying one ammunition truck and then ignoring the rest of a destroy
record that was still active. `MissionRuntime::run_transition` now applies it
to every change before the exit and entry actions.

#### The leader's selector

`expand` is `0x100094AA`. A destination without a selector bit passes through. Any other goes to the acquisition search
(`0x100098FF`, unbounded), and `0x2201` is answered there by `0x1000AA2F` with the leader the actor's group records
(`0x1002A689`, the word at `0x1024F5C0` in the group's 60-byte record), the player for the player's group. The search
keeps him only where he resolves for the actor, and gives 0 where he does not, or where the group has no live record.
When a leader is destroyed, `0x1000930C` records the next living member in his place and `0x10009417` moves whoever's
persistent target was the dead leader to the new one. Read in the 16-bit build.

This project kept the raw word at the entries the rules take, so an actor sent to its leader followed whoever stood in
world slot 1. `RULE` 151 ([ADR 0323](../decisions/0323-a-wingman-comes-back-to-the-player.md)) expands it for the player's
group, whose leader is the player. The other groups keep the raw word: expanding theirs moves enemies, by the census in
that record. The succession itself is not built.

**The declaration guard is the load-bearing part.** `0x1000AEEA` walks the three
layers' *state directories* and answers whether any of them declares the destination.
A transition to a state no layer declares is **silently refused** — and the
evaluator still returns "transition taken", so its caller skips the state handler.
An actor can therefore lose a tick of steering to a rule that moved it nowhere.

Two consequences follow from the shipped tables. An actor carrying only `DEFLT` can
never enter `avoid`, `recon` or `rest`, because `DEFLT` declares none of the three; a
recon-profile actor can enter `recon`, because `LRECON` declares it. And a state a
table declares with **zero** rules still admits entry, because the guard reads the
directory rather than the rule list.

### The entry flag: who clears and who saves

The third step above takes a flag, and the callers disagree in a way that is the
whole mechanism behind the excursion-and-return shape of the tables:

| Caller | Flag | Effect |
|---|---:|---|
| order assignment `0x1000AE8F` | `0` | clear |
| the resume gate `0x10009FE8` | `0` | clear — harmless, it has just popped |
| the reactive acquisition's peer reset | `0` | clear |
| **the reactive acquisition** `0x10008B59` | `1` | **save** |
| **the group engage-on-sighting** `0x1000C0C2` | `1` | **save** |
| the transition evaluator `0x100086DC` | *not passed* | — |

So being *sent* to engage saves what the actor was doing and lets opcode 6 resume it,
while an order discards it.

The evaluator's call site pushes **three** arguments where the callee reads four, so
the original tests a stack slot nothing wrote. That is the same class of defect as
the uninitialised eligibility mask, and the reimplementation refuses it the same way:
it leaves the saved slot alone. Leaving it alone is also the only reading the shipped
tables are coherent under, since `DEFLT`'s patrol state saves through the save gate
so that `attack` can resume to it, and an entry that saved again on every ordinary
transition would overwrite that with the state it had just left.

**Corrected 2026-11-22 (`RULE` 107, ADR 0214): the evaluator passes 0, and the
entry clears.** The paragraph above and the table's last row are a miscount,
kept here because the reasoning is how it went wrong. Three pushes sit directly
above the call at `0x100086DC`, but the fourth argument is pushed **first**: the
constant 0 at `0x100086A2` (8-bit build `0x10005609`), before the nested call
that expands the destination (`0x1000A10F`), whose own four arguments
`add esp, 0x10` removes, leaving the 0. The callee receives `(actor, state,
destination, 0)` on the one path to the call, and the caller pops 16 bytes after
it. Two readers found it independently in both builds. The table's last row
should read: the transition evaluator, `0`, clear.

What follows from that:

- **A saved excursion lives only while the actor is in `target`.** Being attacked
  or sent saves and enters `target`; the rule that takes the actor on into
  `attack` is the evaluator's, and clears. An actor in `attack` has nothing
  saved, its "target lost, resume" takes the rule's own destination, and a record
  change is not refused for it.
- **The save gate's save does not outlive the entry.** The gates are called
  before the entry (the table at `0x1008B5D8`, called at `0x10008694`); gate 2
  saves, then the entry clears. `DEFLT`'s patrol rule (reactive `0x4201`, gate 2,
  to `target`) is the only gate-2 rule in the nine tables, and the slot is empty
  after it. A patroller comes back to its route through the work assignment. The
  "only reading the tables are coherent under" argument rested on that one rule.
- Two rows the table lacked: a player's order enters with `0` for patrol and `1`
  for any other code (`0x1000B70D`, `0x1000B727`), and the flee entry with `0`
  (`0x10062B0C`).

The reimplementation takes the entry as read since `RULE` 107
(`mercs_sim::state_entry`; `MERCS_AI_ENTRY=held` and an older recording keep the
slot as before).

### An order cannot move an actor mid-excursion

`0x1000AE8F`, the wrapper both order paths go through, changes state only while the
saved slot is **empty**. Otherwise it writes the pair at index *count* of the saved
array while the resume gate reads index *count − 1*, so the write lands in a slot
nothing ever reads. The observable effect is that an order is simply lost on an actor
part-way through a saved excursion — one that has reacted to being attacked, say —
until that excursion resumes. It is reproduced as *nothing happens*.

### The saved slot is one entry deep

Gate 2 appends only while the count is zero and otherwise overwrites the single
slot without growing it. An actor that saves twice has forgotten the first save.
A growable stack would return an actor to a state the original had already
discarded, and only in the nested case a simple test never reaches.

### What gate 4 actually writes

The forwarded event is `(sending rule's condition opcode, sender's active
resolver handle)`. Neither is the rule's destination selector — the gate does
not read one, so a rule can forward and still name a destination it will never
take. The recipient is the group-associated actor resolved from the sender, and
the write happens **only when no event is already pending** on it.

That the event code is a condition opcode is what closes the loop with the
per-rule check above: the receiver matches it against its own rules' opcodes.

**The active resolver handle is `actor+0xDC`, and every search writes it.**
`0x1000A168(actor, handle)` opens with `actor[+0xDC] = handle` and then
resolves the target solution, and the searches resolve each candidate through
it. The reactive search `0x100098FF` finishes by re-checking its two answers
through `0x1000964C`, the unclaimed one and then the nearest, so after a
sighting the field names the **nearest** enemy, and that is what gate 4 sends.
Every shipped gate-4 rule is a reactive-nearest one, so the gate always runs
straight after that search.

This project did not write the field until 2026-09-23, and it stayed at its
spawn value, 0. So every forwarded sighting was aimed at nothing. The leader's
`0x1000C0C2` sent a follower after handle 0, and the attack state's leading
*target lost* rule succeeded on the next pass (an absent record is a lost
target). Each such pass also posts report 5. For the player's lance, on
*Engage at Will*, that was a wingman announcing a kill on every tick and never
firing (owner flight, 2026-09-23). For enemy groups it meant a lance never
peeled off to engage. `RuleWorld::last_resolved` now carries the resolved
handle out of the reactive search, and the evaluator stores it.

## Mission `MTBL` ingestion

The mission chunk dispatcher at `0x10070E92` routes `MTBL` data to
`0x1006FC6C`, which allocates and copies the complete chunk. Function
`0x1003FCA0` then materializes its runtime form.

The outer record facts currently safe to name are:

```text
MTBL table header: 0x26 bytes
record count:       (declared_size - 0x26) / 0x97
record stride:      0x97 bytes
table/group index:  s32 at table +0x08
order/type mask:    u32 at record +0x00 (table +0x26 for record zero)
```

The complete header, dependency expression, target binding, presentation
fields, assignment controls, and objective-kind operations are documented in
[BWD containers and MTBL mission tables](../formats/bwd-mtbl.md).

The mission update at `0x100421E6` selects the current live record. A change
calls `0x1000BA52`, while state 6 periodically calls `0x1000C4C4` to assign
work from that record. Both paths scan the 32-bit mask from bit 0 upward. The
first set bit chooses the profile; later simultaneous bits do not influence
profile selection.

The recovered order-bit/profile matrix is identical for actor types 1 through
6 (type 8 shares the type-5 matrix):

| First set bit | Leader profile | Follower profile |
|---:|---|---|
| 0, 1 | `LDESTROY` | `FDESTROY` |
| 2 | `LDEFEND` | `FDEFEND` |
| 3, 5, 8 | `LRECON` | `FRECON` |
| 4, 6, 7, 9, 10, 11, 12 | `DEFLT` | `DEFLT` |
| 13 | `LLEAVE` | `FLEAVE` |
| 14 | null | null |

Bit 15 would index beyond the recovered 16-entry matrix and is therefore not
treated as valid input by the new compatibility helper. The runtime paths
observed here use masks only through bit 13.

After installing the selected profile into actor rule-table slot 2, the order
path selects an initial state/target, updates order flags, and rebuilds the
merged transition list. Normal state entry then proceeds through the state
dispatcher documented in
[AI targeting and navigation](ai-targeting-and-navigation.md).

## The two order paths, and what starts a mission's AI

An AI actor **spawns in state 12**, which is absent from the twelve-entry
diagnostic-name table and is why it was missed. Three things establish it: the AI
reset at `0x10008330` stores `0xc` for actor type 2, the state-handler table at
`0x1008B580` holds a **null** at index 12, and the dispatcher at `0x10008407` guards
its entire body on `state != 12`. Nothing runs for an actor in it — not the
transition pass, not the leader's work assignment, not steering.

So a mission's AI is started by the only path that does not consult the actor's
state: the **record change**.

### The record change, `0x1000BA52`

Runs when a group's live `MTBL` record changes. For every actor of the group whose
contact flags carry none of `0x06`, it installs the selected profile into slot 2 and
enters a state chosen from the record's kind — read as a `u16` and compared for
**equality**:

| Live record kind | State entered |
|---:|---|
| `0x400` | 10 `shutdown` |
| `0x800`, `0x10` | 11 `dead` |
| anything else | 5 `follow`, aimed at the group leader |

The leader itself becomes `idle` with no target, through the rewrite in the entry
path above. Since every shipped group opens on a bootstrap record whose kind is
`0x10`, **a mission's first tick parks its lances** and the group starts acting only
when its live record advances.

**A group with no live record is not left alone** (read 2026-11-23 in both
builds, after the owner's checklist 28: `myb1scn1`'s escort standing at its
third waypoint). The scan at the end of a group's pass starts at -1
(`0x10042432`-`0x10042495`, 8-bit `0x1002FC1B`-`0x1002FC63`) and a change to
-1 calls the record change like any other. With the index at -1 it
**substitutes kind `0x200`** (`0x1000BAD3` to `0x1000BAF0`, 8-bit `0x10007FB5`):
the followers enter `follow` on the leader under the default profile (row 10
of the matrix at `0x1008B400`, 8-bit `0x1006A5A8`), and the leader becomes
`idle` with no target. While the index is -1 the work assignment returns at
once (`0x1000C55E`, 8-bit `0x1000875F`) and so does the reactive search
(`0x10009972`, 8-bit `0x100066C6`), so the default profile's opcode-7 rules
never fire; the idle handler only zeroes `+0xC0`. **There is no fallback
order**: no follow-the-player, no go-home. The group stands until a record
of its own becomes eligible; it still turns on an attacker
(`0x10008A55`). This project's `apply_record_change` returns early on no
live record (`mercs-sim`'s `mission_runtime.rs`): for a lone leader the
result is the same, for a group with followers or an actor in a fight it
is not. Not built.

**It also sets each actor's order flags from the record** (read 2026-09-23):
`+0x17E = (+0x17E & ~3) | 0x40 | 0x1000BD7E(mode)`, where `mode` is the record's
assignment mode (`MTBL` `+0x31`, runtime record `+0xB7`) and `0x1000BD7E` returns
`0x2` for mode 1, `0x1` for mode 2 and 0 otherwise. Either low bit switches off
the reactive search, opcode 7 (`0x10009B73`), so **an actor sent on a mode-1 or
mode-2 errand does not go hunting on its own**. That is what keeps the training
instructors, who are neutral and whose hostile set would otherwise hold the
player, off the trainee: every record of their groups is mode 1. 316 of the
archive's 3,231 records carry mode 1 or 2. `0x40`'s reader is not traced.

### The work assignment, `0x1000C4C4`

Called every tick by the group's **leader**, from the dispatcher. It assigns at most
one actor per tick:

1. return if the live record's kind is zero or intersects `0xe10` — bits 4, 9, 10 and
   11, which is why a bootstrap record assigns nobody;
2. gather the group's actors whose flags carry none of `0x16` — the wider word,
   including the dormant bit that the record change tolerates;
3. walk the record's bound target handles **in order** and take the first that is
   eligible under a mode which is *the kind mask itself*, and that does not already
   have its share of actors. The share is the record's `+0x30` actor limit, or the
   available count when that is zero;
4. count an actor against a handle only when its working target is that handle **and**
   its state is the one that kind expects — `target`/`attack` for a destroy order,
   `patrol` for a protect order, `go-direct` for a reach order, `flee` for a
   leave-area order, any state at all for kind `0x1000`. An actor merely following
   counts against nothing, which is what makes followers the pool assignments draw
   from;
5. choose the first available actor that is `idle`, then the first that is `follow`
   and not otherwise busy, and the leader only if nothing else was available and it is
   idle;
6. install the profile, enter the state the kind names, and OR the record's order
   flags (`0x40 | 0x1000BD7E(mode)`, as the record change computes them) into the
   chosen actor's `+0x17E`:

| Live record kind | State assigned |
|---:|---|
| `1`, `2`, `8` | 2 `target` |
| `4` | 7 `patrol` |
| `0x20`, `0x100`, `0x200`, `0x400` | 8 `go-direct` |
| `0x1000` | 0 `idle`, plus an untraced call |
| `0x2000` | 4 `flee` |

**The two halves of one record disagree about how to read the same field.** The
profile selection takes the first set bit; the state selection compares the whole mask
for equality. A record whose kind is `0x102` therefore selects a profile and no state.
That is the original's answer, not a tidied one.

Step 3's eligibility mode is where the recovered defect bites: `eligibility_mode`
recognises only `1`, `2`, `4`, `8`, `0x100` and `0x1000`, and every other kind leaves
the original's mask uninitialised. The reimplementation refuses those rather than
reproduce a stack read, so a leave-area order — kind `0x2000`, 187 shipped records —
assigns nobody. That is a stated gap, not a silent one.

### The leader's forwarded event

Before assigning, the leader consumes any event pending on it, through
`0x1000C077`:

- code `0` — re-run the record change for the whole group;
- code `7`, the reactive-nearest opcode every gate-4 rule in the shipped tables
  carries — run `0x1000C0C2`, which sends **one** actor to `target` against the
  forwarded handle, saving what it was doing.

That closes the loop the forward-event gate opens. A follower in `idle`, `follow`,
`go-direct` or `shutdown` forwards a sighting to its leader; the leader peels one
actor off per tick; and because the recipient slot accepts a write only when it is
empty, a lance engages **gradually** rather than all at once.

`0x1000C0C2` requires its candidate to be off the player's own side, to carry neither
low order-flag bit, and to be in neither `target` nor `attack` already. Its tie-break
between candidates reads a per-object field whose meaning is not established, so the
reimplementation takes the first eligible actor in slot order.

## What wakes a powered-down group

Read in both builds on 2026-10-24 (stage 12's R16, after the owner found
lut4scn1's ravine group asleep with him beside it). A group the table parks
holds one of two kinds, and the record change gives each its own state
(16-bit `0x1000BAFE`-`0x1000BB2D`, 8-bit `0x10007FC1`-`0x10007FF2`): `0x400`
enters 10 `shutdown`, and `0x800` (as the bootstrap's `0x10`) 11 `dead`.
Both entries set the dormant bit and take the reactor down (16-bit
`0x1000A79B`, the dead arm `0x1000A78E` writing `+0x17E = 1` and falling
into it; 8-bit `0x10007130`-`0x1000713D`), the record change then setting
`+0x17E` from the record's mode over it (16-bit `0x1000BC43`-`0x1000BC67`),
and both kinds are timers that succeed on their deadline alone. The exit
clears the bit and restarts the reactor from cold (16-bit `0x1000A5EE`, 8-bit
`0x10007010`). What can wake an actor in each, in both builds:

| What | `0x400` (state 10) | `0x800` (state 11) |
| --- | --- | --- |
| its group's live record changes (its own deadline, or a lower record's dependencies taking the live slot) | yes | yes |
| a hostile **actor** inside its own `-1` range (`GPS` slot 2, `+0x196`; 16-bit `0x10009BB5`, 8-bit `0x1000687B`): `DEFLT`'s state-10 rule, reactive-nearest under the forwarding gate, to the leader, who sends one actor to `target` (`0x1000C0C2`) | yes | no: `DEFLT`'s state-11 rule is the always-false condition |
| an actor in `attack` against it, through the reactive acquisition (16-bit `0x10008A55` with `0x1000A058`, 8-bit `0x100057D0` with `0x10006BE0`), unless the record's mode set `+0x17E`'s low bit | yes | yes |

`DEFLT` and every other `AIT` table are byte-identical in both builds'
archives. The player counts as attacking through `0x1000B392` (8-bit
`0x10007A67`), which writes his working target and state 3: the projectile
collision calls it with what a player's shot struck (`0x10011638`) and the
dispatcher with the actor he is in contact with (`0x100084CE`). This
project stands in for it with the nearest hostile inside his `±10°` aim on
a tick his weapons fired (see *Stand-ins* below); the hit and the contact
are found, not built.

**The corpus, censused** (both archives, record for record identical): 215
holds in 65 scenes' AI groups, 169 of kind `0x400` and 46 of `0x800`. Of
the `0x800` holds, 7 are released by their own deadline (lut4's group 1 at
100 s, lut2's and lut5's groups at 90, 160 and 210 s), 34 by another record
and 5 by nothing: a group switched off for good once one of the player's
records completes (iva1's and sig2's turret pairs, mcc1's vehicle, sig3's
and sig4's group 5). So an `0x800` hold is an
ambush that waits for its trigger whatever the player does short of
shooting it, and an `0x400` hold one that springs on sight: lut4's ravine
group is the first, as authored. This project's runtime wakes them so
(mercs-app's `held_wake::every_powered_down_hold_and_when_it_wakes`, the
player standing at his start 20,000 ticks): of 283 held actors, 41 woke on
their record (lut4's ravine group at 101 s), 16 on a sighting, every one
of them `0x400`, its group having seen a hostile inside a member's own
range (gra4's four at the
first tick, the player 583 m inside their 600 m; big1's at 600 m; bet5's
at 400 and 500 m), and 226 were still held. See
[ADR 0095](../decisions/0095-lut4s-ravine-group-wakes-on-sight-wol1s-defenders-engage-the-helicopter.md)
(a placeholder) for what stage 12 changed: lut4's ravine group (R16), then,
on the owner's "Yes" (R16r), lut4's two other dormant groups (released in
both builds only by the player's records 1 and 2, destroying the group
before) and lut2's and lut5's three timed holds each (90, 160 and 210 s),
all held as `0x400` in both presets (`mercs_sim::held_wake::HOLDS`).
lut2's and lut5's groups stand at the mission area's edge: a player
walking straight at them leaves it, which ends the mission, 21 to 25 s
from his start, lut2's then 650 to 800 m off and lut5's 401 to 470 m, and
lut5's did not sight him in the few seconds he was inside their 500 m (not
explained; R16r's report). In practice the change there is all but inert.
Every other `0x800` hold stays as authored.

**A departure above both kinds, Enhanced's** (`RULE` 158, ADR 0334): on the
Luthien missions a held Mech that the player's side hits wakes every held one
within 600 m of it, and each stays after whoever shot when its own hold ends,
its orders waiting (`mercs_sim::wake_together`). The table above is still what
wakes one by itself.

## The update order per tick

From the dispatcher at `0x10008407`, for an actor out of state 12:

1. if this actor is its group's leader, run the work assignment for the group;
2. run the transition pass;
3. **only if the pass produced no transition**, run the state's own handler;
4. resolve the working target.

Step 3 is the one worth stating: an actor that transitioned this tick does not steer
this tick, and the drive commands from its previous update stand.

## The nine tables are reproduced, and three observations fall out

`crates/mercs-assets/tests/integration/corpus_ai.rs` converts all nine resources through an
independently written reader and reproduces every row of the table above —
declared states, declared rules and retained bytes, per resource rather than in
total, because a total would pass on a reader that mixed two tables up. The
rows sum to the 32 declared rules this document counts elsewhere.

Three things the walk settles that this document does not state:

- **Only five of the eight condition opcodes are authored**: 2, 3, 5, 6 and 7.
  Opcodes 0, 1 and 4 are supported and unused by shipped tables. Likewise only
  four of the five gates are authored — 0, 2, 3 and 4, with `ClearStack`
  unused.
- **`0x2100` appears only as a destination selector**, never as selector A. The
  four authored high selectors are a property of *both* selector positions
  taken together, not of selector A alone; a walk over selector A finds three of
  the four and looks like a missing value.
- **The always-false opcode has three users, going to `-1` twice and to state
  11 once.** Note that an always-false rule is still reachable: a pending event
  matching its opcode and selector fires it without evaluating the condition. The third is not a counter-example: this document says opcode 5 is
  *used by* the inert `state = -1` records, not that every always-false rule is
  one, and a condition that never succeeds makes its destination unreachable
  whatever the destination says.

Seven rules use the condition-result selector `0x0025` as their destination,
which is the shipped example of a rule acquiring a handle and then entering a
state aimed at it. The substitution rule is therefore exercised by authored
data rather than only by the executable.

### No table enters `flee`

Read 2026-10-24 (stage 13's R15t, for bet2's LBTs), in both builds. **No rule
of the nine tables names state 4 as its destination**; `DEFLT`, `FLEAVE` and
`LLEAVE` hold rules *in* `flee` (farthest outside a range on the working
target: `DEFLT`'s at 1,000, so an actor that has fled 1 km goes idle), none
into it. Of every caller of the state change (16-bit `0x1000AF67`, 8-bit
`0x100076C0`), one passes the literal 4: **the withdrawal** on the manoeuvre
dispatch's tail (16-bit `0x10062B0C`, 8-bit `0x10049310`). The others pass
the pass's table destination, a resumed save, the order assignment (whose
only flee is the work assignment's leave-area kind `0x2000`, which this
project assigns nobody under) or the player's order codes (none is 4).
The withdrawal is drawn (16-bit `0x1006263C`-`0x10062733`, 8-bit
`0x10048E8F`-`0x10048F3A`, the same in both) when the movement gate is set,
the actor has weapons and none can fire (16-bit `0x10064C70` over
`0x10006032`, 8-bit `0x1004AA10` over `0x10003B20`: each weapon destroyed,
or needing a bin that is empty; energy weapons, types `0x14`-`0x1B` and
`0x33`-`0x3C`, need none), its running arm neither commits to its move nor
is the suicide run, and it is not already fleeing. Then a jump on three
draws in four if it can jump and its last arm was not 5, else the
withdrawal, which an elite pilot (`+0x1F2` bit 5, class 1 alone) trades for
the suicide run when its roll is above its preset's threshold. So **a
vehicle withdraws whenever it is disarmed**. In bet2scn1 that is what sends
an LBT off at about 70% armour: its three weapons destroyed by the friendly
tank's fire (R15t's trace of the owner's Classic flight: AI 1 at 13.6 s,
168 of 240, three of three destroyed).
[ADR 0093](../decisions/0093-a-cheap-jump-test-and-bet2s-tank-on-its-way.md)
section 8 keeps bet2's three in their fight (`RULE` 72, a placeholder).

## Reimplementation boundary

`mercs-sim::ai_rules` implements the merge, both substitution positions, the
per-rule pending-event check and its sticky flag, the per-condition range
operands, the one-deep saved slot, the five gates including which of them
end the pass, the three rule-table layers and which slot each is filled from, the
declaration guard, and the three entry modes. World queries stay behind an injected
`RuleWorld`.

`mercs-sim::mission_runtime` wires all of it to a running mission: it publishes each
actor's state and working target into the world every tick so the peer claim test and
the reactive scan have something to read, runs both order paths per group, delivers
forwarded events to group leaders, and dispatches the state handlers. `mercs-assets`
loads the nine `AIT` resources once and installs `DEFLT` into every actor's slot 0.

Two deliberate differences, and two stand-ins.

**Differences.** Where a resume moves the actor and no later rule transitions it, the
original's evaluator returns "no transition" while the actor has in fact moved;
`evaluate_pass` reports the move, because a kernel whose answer is *what the pass
decided* would otherwise hide it. And the evaluator's entry flag is an uninitialised
stack slot in the original, so the reimplementation leaves the saved slot alone — see
the entry-flag table above.

**The three configured ranges are recovered and read.** They are authored per
actor in its `GPS` spawn record and land on three different runtime fields, so
the three sentinels genuinely name three different numbers rather than one shared
default:

| Sentinel | Runtime field | `GPS` slot | Shipped values |
| --- | --- | --- | --- |
| `-4`, the far range | `+0x19E` | `+0x12` | 100–600, times a hundred |
| `-1` | `+0x196` | `+0x14` | the same band |
| `-2` | `+0x19A` | `+0x16` | the same band |

Each substitutes `0xFA` when the slot is zero and is then multiplied by a
hundred, so an unauthored actor gets 25,000 on all three — which is the one value
that used to stand in for every actor. See
[AI targeting and navigation](ai-targeting-and-navigation.md#the-eight-configuration-slots).

**The player's attack is both builds' since R19** (2026-10-24; `RULE` 71 and ADR
0099, placeholders). The runtime publishes the player as attacking, for the
reactive acquisition and the peer claim, the actor his shot last struck or the
opposing actor he last touched, until another or his death: both builds' attacker
mark (`0x1000B392`, 8-bit `0x100079F0`, from the hit `0x10011638` and the contact
`0x100084CE`; read in
[AI targeting and navigation](ai-targeting-and-navigation.md#what-puts-the-player-in-attack)).
That is what makes the reactive acquisition reachable for the player specifically,
and the work assignment engages the player without it. **The acquisition
skips a fleeing actor** in both builds: `flee`'s entry writes the order flags
to 1 and the acquisition returns on bit 0 (R19r; built under the same version's
both-builds value; read in
[AI targeting and navigation](ai-targeting-and-navigation.md#a-fleeing-actor-is-not-turned-back)).
**Until then a stand-in**
did it: what lay under his reticle on any tick his weapons fired, for that tick
(documented here as the nearest hostile inside the AI's `±10°` aim window, which it
had stopped being on 2026-09-12); it is `MERCS_PLAYER_ATTACK=aimed` and every
recording before 71.

`mercs-formats::ai_rules` provides a bounds-checked parser that preserves
unknown fields and retained storage. `mercs-formats::bwd` and
`mercs-formats::mtbl` now expose the upstream mission data, while
`mercs-sim::ai::classic_ai_rule_profile` captures the confirmed
first-bit/group-role lookup. Enhanced AI can replace policy while Classic mode
continues to consume the original rules deterministically.
