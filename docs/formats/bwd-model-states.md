# BWD model-state records

Status: **the `REPR`/`ENDR` construct is confirmed to be a model-state selector
rather than placement, the five-slot instance record and the slot cursor are
confirmed, the fifth slot is confirmed to be the cockpit state, and the three
per-actor marker families are confirmed to be per-actor; the four-byte marker
payloads keep no name**

## Source identity

| Boundary | File | SHA-256 | Bytes |
| --- | --- | --- | ---: |
| Producer | `mercsw.dll` | `0E3D7CCCB004EB7DC9FF8F6E9935AE1A9A71DEE3A69E52DBFD1CF42543662376` | 732,672 |
| Corpus | `MW2.PRJ` | `1F4410C0B80F5AB62BFF64F1919B44E9123D8822365C4E77FD0D10A7FA178985` | 51,841,737 |

This table is complete: those are the only two files this document rests on.

Evidence type is `static` plus a read-only full-corpus scan. No original record,
payload, or listing is stored in this repository.

## This is not placement

Stated first, and stated flatly, because the shape of the construct invites the
wrong reading. `REPR` … `REPR` … `ENDR` looks like a bracketed scope containing
`OBJ\0` records, which is exactly what a block scope looks like. It is not one.

**`REPR` places nothing.** It advances a slot cursor over the model array of a
single instance record, and the records inside the region are alternative
appearances of that one instance — a damage or appearance state selector. There
is no box, no transform accumulator, no world matrix, and no anchor.

The two languages are disjoint in the archive as well as in meaning:

| Resources containing | Count |
| --- | ---: |
| `REPR` and no `BLK\0` | 128 |
| `BLK\0` and no `REPR` | 259 |
| both | **0** |

This table is complete over the 2,568 well-formed BWD resources. A resource
belongs to one language or the other, never to both, so a reader never has to
decide which interpretation a given `OBJ\0` falls under by anything subtler than
which bracket it sits in. The block language is specified in
[BWD block placement](bwd-scene-placement.md).

## Record layouts

| Tag | Fixed size | Payload |
| --- | ---: | --- |
| `REPR` | 8 | none; header only |
| `ENDR` | 8 | none; header only |
| `OBJL` | 12 | `i16` instance key at `+0x08`, `i16` body section at `+0x0A`, one-based |
| `POFO` | 12 | `i16` instance key at `+0x08`, `i16` body location at `+0x0A` |
| `THNG` | 12 | one four-byte word at `+0x08` |

This table is complete for the families this document owns.

`REPR` and `ENDR` carry nothing but a tag and a size. All of their meaning is
positional: what matters is where they sit in the chunk order and how many of
them there are. That is why a reader that treats chunk order as incidental will
lose the format entirely.

The `OBJ\0` records inside a model-state region use the layout in
[BWD block placement](bwd-scene-placement.md); the fields are the same and only
the enclosing bracket differs.

## The five-slot instance record

An instance record holds **five** model slots. Each `REPR` advances the cursor
by one, so the *n*-th `REPR` in a resource selects slot *n*, counting from zero.
`ENDR` closes the region.

The construct is not nested and not paired. There is one `ENDR` per resource
regardless of how many `REPR` chunks precede it:

| `REPR` per resource | `ENDR` per resource | Resources |
| ---: | ---: | ---: |
| 1 | 1 | 19 |
| 3 | 1 | 1 |
| 4 | 1 | 43 |
| 5 | 1 | 65 |

**This table is complete.** It covers all 128 resources, all 519 `REPR` chunks,
and all 128 `ENDR` chunks in the archive. Note what is absent: there is no
resource with two `REPR`, and none with more than five.

The five-slot ceiling matters because the legacy write is not bounded. A sixth
`REPR` writes at index 5, which is one past the end of the slot array, and the
bytes it lands on are **the same record's attachment field**. The corruption is
silent and it is local, which is the worst combination: the record survives, its
parent changes.

No shipped resource reaches it. This project refuses the sixth slot and reports
it rather than reproducing the write, and has a synthetic test for the refusal
because the archive cannot supply one.

### The fifth slot is the cockpit state

Recovered 2026-09-06. The fifth slot is the chassis **as its own pilot sees
it**: it is the only slot in which a placement carries collision category
`0xA0`, and that is the category frame pass 7 draws the cockpit from. All 65
of the archive's category-`0xA0` placements are in a fifth slot — 61 on the
state's `_HEAD` part, two on its `_BODY` and two on its `_MAIN` — so the part
that is a head from outside is the cockpit from inside, and the archive holds
no separate cockpit model because it does not need one.

The rest of the slot is an ordinary Mech, differing from the first slot's
chiefly in that head: the shells are untextured where the first state's are
textured, 3,715 class-4 faces of 5,308. See
[the three-dimensional cockpit](../behavior/cockpit.md), and
`mercs-assets/tests/integration/corpus_cockpit.rs` for the census.

## The per-actor markers

`OBJL`, `POFO`, `EYEO` and `THNG` are the same size as each other, sit in the
same part of the chunk stream, and are none of them placement records. Each is
identified by its position relative to a neighbour whose meaning is already
established:

| Tag | Position | Chunks | Resources |
| --- | --- | ---: | ---: |
| `OBJL` | follows `GP\0\0` | 1,233 | 124 |
| `POFO` | precedes `EYEO` | 709 | 115 |
| `EYEO` | follows the `POFO` run | 118 | 118 |
| `THNG` | between `ENDR` and `GP\0\0` | — | — |

This table is a subset in one respect and complete in another: the four tags
are the complete set of 12-byte families checked against block scope, but the
chunk and resource counts are quoted only where
[the world-construction tag census](bwd-world-construction.md) carries them —
`EYEO`'s is from its own corpus test, below. `THNG` is below that census's
100-chunk cut-off, so no count is given here rather than an invented one.

`GP\0\0` is the sole creator of a runtime actor slot, so a family that brackets
it is per-actor by construction. **None of the four ever appears inside a
`BLK\0` scope in the shipped archive**, which is the measurement that rules out
reading them as block members.

Every payload's consumer is recovered below: `OBJL`'s section tag, `POFO`'s
fire origin, `EYEO`'s aim node, and `THNG`'s body node at the end.

### `OBJL` is a section tag: which body section a model node falls off with

Confidence: `confirmed`, evidence `static` plus full-corpus validation
(2026-09-05). **This corrects the statement above it, which had the payload
unconsumed.**

The world loader's `OBJL` arm at `0x1007265E` reads the `i16` at `+0x08` as an
instance key and rebases it by the namespace base in force (`0x1007076A` adds
`[0x100B1980]`, the same base a placement's key takes), reads the `i16` at
`+0x0A`, resolves the key to the node's runtime object through the key table
(`0x1005E783`), and stores the value on the object's record at `+0x20`
(`0x1001F074`). When the object is built, `0x1001EE15` stamps that value into
the node descriptor's `+0x16`. That field has two readers, both in the
section-destruction path: the thrower `0x1005B528`, which walks the model
tree for a node whose `+0x16` equals the destroyed section and throws it
with its whole subtree; and the per-node throw `0x10014CD0`, which gives a
mover to any node of that subtree whose `+0x16` is nonzero — or whose
category is `0x70` — and finishes the rest at once. That is how a limb
falls off, in pieces. See
the effect record,
*A thrown part*.

The value is **one-based** over the `MEK` record's eight body-location records
— the handler indexes its section array as `sections[(section - 1)]` at
`0x10036AB3` — in the order head, left torso, centre torso, right torso, left
arm, right arm, left leg, right leg. `POFO`'s location in the same chunk family
is zero-based over the same order; the two differ by one and nothing else.

**The corpus agrees, exactly.** `crates/mercs-assets/tests/integration/corpus_section_tags.rs`
resolves all 1,233 records over their 124 resources: every key names a
placement of its own chassis, every value is in `1..=8`, and the POLY part
names sort by value — 1 the windshields, 3 the heads, hips and mains, 5 the
`_RARM`, `RWING` and `_RGUN` parts, 6 the `_LARM` parts, 7 the `R` legs, toes
and treads, 8 the `L` legs, 2 and 4 the right and left fins and stabilisers.
The `R`-named parts fall on the **left** side under that order, which is the X
mirror the animation leg found between the model's axes and the world's, seen
from the other end.

| Value | Records | Parts named |
| ---: | ---: | --- |
| 1 | 77 | `WINSH` ×65, `_BODY`, `FRONT`, `TURRT`, `_MAIN` |
| 2 | 16 | `RHFIN`, `RFSLG`, `RHSTB` |
| 3 | 342 | `_HEAD` ×61, `_HIPS` ×57, `_MAIN` ×48, `WINSH` ×34, `ENGIN`, `TURRT`, `CKPIT` |
| 4 | 16 | `LHFIN`, `LFSLG`, `LHSTB` |
| 5 | 120 | `_RARM` ×60, `RWING` ×28, `_RGUN`, `_RFIN`, `BIGUN`, `RLENG`, `BAREL` |
| 6 | 119 | `_LARM` ×60, `LWING` ×28, `_LGUN`, `_LFIN`, `LLENG`, `FLFIN`, `FLWHL` |
| 7 | 268 | `RLLEG` ×61, `RULEG` ×61, `RFTOE` ×49, `RRTOE` ×44, `RFOOT`, `RTRED`, `RLTOE` |
| 8 | 275 | `LLLEG` ×61, `LULEG` ×61, `LFTOE` ×49, `LRTOE` ×44, `LFOOT`, `LTRED`, `LLTOE` |

### `POFO` is a fire origin, and its payload is two halves

Confidence `confirmed`, evidence `static` plus a full-corpus scan.

**`POFO`'s four-byte word is not one quantity.** It is an `i16` instance key at
`+0x08` and an `i16` body location at `+0x0A`, and the loader reads exactly those
two halves: it resolves the key against the same instance registry a placement's
attachment uses, and stores the resulting scene node in an **eight-entry array**
on the actor's runtime object. The array's reader is the weapon update, which
indexes it by the firing slot's own body location and hands the node to the
projectile creator — so the node is where that location's shots leave the Mech
from. (One more reader was found on 2026-11-07: the jump-jet helper
`0x10032ADC` reads entries 6 and 7 for effect `0x19`. And the firing slot's
location is the `MEK` join's after a remap: a leg weapon fires from its side
torso's entry. An entry no `POFO` fills stays null, and both builds' fire slot
then never fires the weapon; see
[weapons without a muzzle](../behavior/weapons-without-a-muzzle.md).) The runtime side is in
[weapons and projectiles](../behavior/weapons-and-projectiles.md#the-muzzle-is-an-authored-node-per-body-location).

The location half is **zero-based over the `MEK` record's eight body-location
records** — head, left torso, centre torso, right torso, left arm, right arm, left
leg, right leg — which is the same order [the `MEK` configuration](mek.md#body-locations)
carries and the same one the damage sections use.

Four corpus measurements carry the reading, and none of them is a trace:

| Measurement | Result |
| --- | --- |
| locations authored anywhere in the archive | every one in `0..=7`, against an array the loader clears eight entries of |
| Mech-shaped chassis authoring all eight | 63 of 64 |
| the one that authors none | `BODYSUIT`, an unarmed figure |
| pairs `4`/`5` and `6`/`7` straddling the centre line | unanimous across all 63, lower index the same side every time |

This table is complete. **The arms and legs being unanimous is the check**: four
consecutive mirrored pairs at exactly the positions the record's ordering puts
them is not something a wrong ordering produces, and it is measured from the
authored geometry rather than assumed.

**One inconsistency is recorded rather than corrected.** Pair `1`/`3`, the two side
torsos, mirrors on every chassis — but *which* of the two sits on which side
disagrees: 43 chassis one way and 20 the other. Those are the two origins closest
to the centre line, where a swapped pair is the least visible mistake to make. A
reimplementation should reproduce the archive's index as authored, because the
original does the same lookup by the same index and putting a shot where the
original puts it is the whole requirement; "fixing" it would be a divergence
dressed as a repair.

**A key resolves first-wins, and the same key is authored once per detail level.**
A chassis opens a namespace, so an authored key of 19 is instance key
`0x10000 + 19`, and five placements answer to it — one per level. The loader
registers a key the first time it sees it and the first level in the file is the
most detailed, so the fire origin lands on the node a player is looking at.
Ignoring the rebase finds nothing; taking the last match finds the wrong node
silently.

### `EYEO` is the aim node: where the pilot sits, and where the guns point

Confidence `confirmed`, evidence `static` plus a full-corpus scan (2026-09-05).

**The marker `POFO` was positioned by has a consumer of its own, and it is the
one the crosshair depends on.** The `BWD` chunk dispatcher's `EYEO` arm at
`0x100722AC` — the arm directly before `POFO`'s at `0x10072341` — reads the
`i16` at `+0x08` as an instance key, rebases it by the namespace in force
(`0x1007076A`), resolves it to a node index (`0x1005E783`), fetches the node
(`0x1001F010`) and stores it on the **current actor object at `+0x44`**. The
halfword at `+0x0A` is not read. Those are the same three helpers the `POFO`
arm calls, whose result goes to the movement object's eight-entry array
instead; a chassis authors one `EYEO` and eight `POFO`s.

Two readers of `+0x44` are recovered, and between them they are the aim:

- **the projectile direction helper** `0x1006DE54` reads the node's world
  rotation as three angles and turns the unit forward by them, with the yaw
  replaced by the movement object's own, so every shot the actor fires leaves
  along this node's facing — see
  [weapons and projectiles](../behavior/weapons-and-projectiles.md#the-muzzle-is-an-authored-node-per-body-location);
- **the view fill** `0x100235E1` takes the cockpit view's **position** from
  it. The camera's subject at `[0x100A6E50]` is an entry of the object table
  `0x1025F2E0` (the player's, by `[0x100AEA48]`, until the view is cycled);
  when it carries a node at `+0x44` the position out-values are the node's
  world origin — `0x10031730` transforms a zero point by the node's world
  matrix, the eye's lift at `[0x100A6E58]` (`MGEO` field 1, zero in every
  record; not a shake) having been added into the local `y` first — and the rotation is the node's world angles (`0x1005A70F`) when
  `[0x100AD360]` is set, or the subject's own `+0x5C/+0x60/+0x64` plus
  `+0x68/+0x6C` otherwise. With no node the position is the subject's
  `+0x50/+0x54/+0x58`.

So the pilot's eye and the fire's centre line are **one node**: a crosshair
drawn where the eye looks is where the volley's centre goes, and each barrel's
`POFO` offset from that node is its miss at range — the original's own
parallax, shrinking with distance.

Corpus measurements, from `mercs-assets/tests/integration/corpus_eye_node.rs`:

| Measurement | Result |
| --- | --- |
| `EYEO` chunks | 118, in 118 resources, one each, every one 12 bytes, high halfword `0` throughout |
| keys resolving to a placement of their own resource | 118 of 118 |
| resources also authoring `POFO` | 115; the three without are unarmed |
| the named placement's part | a `DUMMY` on 104, `TURRT` on 6, `_MAIN` on 3, `PIVOT` on 2, `WINSH` on 2, `MOUNT` on 1 |
| Mech-shaped chassis authoring one | 63 of 63 |
| hanging off the torso node | 63 on the node that turns, the first `THNG` registration since `d1396b1e` (the Cicada's is its root, so its eye turns with its legs); 62 on the name rule's, which finds none on the Cicada, whose root is its body |
| against the head's fire origin | from 240 below to 164 above, mean 24 below |
| off the centre line | `-115` to `+75` |

A Timber Wolf's sits at `(8, 821, 206)` in the chassis's frame, hanging
directly off the torso node at `(7, 650, 8)`: 123 units below the head's fire
origin `(10, 944, 146)`, 286 above the two arm origins and 209 below the two
side-torso ones. **It is not the head node and not the windshield**: the eye
is a dummy placement of its own, and a reimplementation that put the camera at
the head's fire origin, or at a fraction of the model's height, has the
volley's centre in the wrong place by a Mech's shoulder.

**Read by this project since 2026-09-05.** `ActorMarkerRecord::eye_instance_key`
names the key; `ChassisModel::{eye_origin, eye_node, eye_chain,
eye_hangs_off_torso}` place the node and walk its chain;
`mercs_app::geometry::cockpit_eye` hands it to the client composed through the
torso pivot with the torso's pan and tilt, exactly as a torso-hung muzzle is
(`FireOrigins::offset`), and `camera::place` applies the body's pitch and the
leg heading after. The reticle is unchanged — a point out along the aim from
the eye — and now sits where the fire's centre goes because the eye moved to
where the original's is.

## What a reimplementation must not conclude

Three inferences are available here and all three are wrong.

| Tempting inference | Why it fails |
| --- | --- |
| `REPR` opens a scope like `BLK\0`, so the two can share a scope stack | `REPR` does not nest and does not pair; five of them close with one `ENDR` |
| an `OBJ\0` inside a `REPR` region is a placement whose transform is relative to something | it is an appearance of one instance; nothing about the region supplies a transform |
| `OBJL`, `POFO`, and `THNG` are placement records because they sit near `OBJ\0` | none of them appears inside a block scope, and each brackets an actor record instead |

This table is complete for the interpretations that were considered and
rejected.

## Reimplementation

`mercs_formats::bwd_scene` reads all five families and resolves the model-state
region as part of its single ordered walk. It keeps a slot cursor, attaches each
`OBJ\0` to the slot current when it was read, and maintains a **separate**
instance registry for this language — the two registries are never merged,
because no resource ever needs both.

Reported rather than reproduced:

- a sixth `REPR`, refused, with the slot index and the five-slot budget;
- an `ENDR` with no region open;
- a region still open when the sequence ends;
- a per-actor marker inside a block scope;
- a sequence that uses both languages at once.

Tests are synthetic fixtures written from this document.

## Open items

- What distinguishes the five model slots from one another — which slot is the
  undamaged appearance, and whether the ordering is damage severity or something
  else. The slot mechanics are established; the semantics of the individual
  slots are not.
- The high halfword of `EYEO` and of `THNG`, which their arms never read; every
  shipped `EYEO` carries zero there.
- The key resolver `0x1005E783` walks the key/index pair arrays to their end
  and keeps the **last** match it finds, without breaking. The first-wins
  reading above rests on the registration side, which admits each key once and
  is not re-read here, and on the `POFO` corpus measurement that the origins
  land on the most detailed level.
- Which side of a Mech the archive means by body locations `1` and `3`. The pair
  is certain and mirrors on every chassis; the two disagree with each other about
  which is which on 20 of 63.
- Why one resource authors exactly three slots when every other multi-slot
  resource authors four or five.


## `THNG`'s payload is an instance key — closed

Status: **confirmed**

This document recorded `THNG`'s four-byte payload as having no recovered
consumer. It has one.

The `BWD` chunk dispatcher's `THNG` branch at `0x10071BFD` rebases the payload's
leading `i16` through `0x1007076A`, resolves it with `0x1005E783` — a linear
search over the instance-key/node-index pair of arrays at `0x100B099C` and
`0x100B0998`, filled as each `OBJ\0` placement is instantiated — and appends the
resulting **model-node index** to a table at `0x100B1A80`, bumping the count at
`0x100B1978`.

So **`THNG` names an `OBJ\0` placement in the same scope**, and the table is a
per-load scratch registration: `0x10073889` clears all 150 entries and both
counters at the start of every resource parse.

The consumer is the physical update, which claims the first two entries through
the cursor allocator `0x10070DBD` into `movement->[0xD90]` and `+0xD94`. Decoding
`THNG` across roughly seventy shipped chassis makes those two uniform — **the
torso node and the arm or shoulder mount**, hull and turret for tanks — which is
recorded in [primary Mech movement](../behavior/mech-movement.md) and was the
correction that renamed this project's `GroundContactNode`. **Read by this
project since 2026-09-05**: `ActorMarkerRecord::thing_instance_key` names
the key and `ChassisModel::landing_nodes` measures the first two as the body
nodes a legged Mech's fall tests against the ground; see
[the topple](../behavior/mech-movement.md#the-topple).

See also the walk cycle, which is bound through the
same instance keys by `TSK\0`.

## Related specifications

- [BWD block placement](bwd-scene-placement.md)
- The runtime scene graph
- [BWD compiled object records](bwd-objects.md)
- [BWD world construction and resource dependencies](bwd-world-construction.md)
