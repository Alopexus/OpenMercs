# Sensor contacts and target lock

Status: contact namespaces and capacities, the **per-family** candidate gate
orders, the player visibility and range-clamp rules, the distance arithmetic,
the one-shot identification thresholds, the acquisition result code, the ring
iterator and the refresh cadence are confirmed; actor contact eligibility,
option bit `0x100`, and marker flag authoring are now resolved; both trigonometric
primitives are identified and the distance arithmetic's quarter-turn shift is
corrected; bit `0x0040` is closed as a firm negative with a mechanism

An earlier revision of this document carried a single "all families" gate table
and recorded actor eligibility as unresolved. Both are corrected here. The
correction is cross-referenced against
[BWD authored contact flag words](../formats/bwd-contact-records.md) and
[BWD navigation markers](../formats/bwd-navigation-markers.md), which specify
where each contact flag word is authored; the three documents are maintained
together because the parser and this kernel must agree by construction.

## Source identity

- Simulation module: `mercsw.dll`
- SHA-256:
  `0E3D7CCCB004EB7DC9FF8F6E9935AE1A9A71DEE3A69E52DBFD1CF42543662376`
- Evidence type: `static`, independently written Rust edge-case tests
- Preferred addresses are recorded in the accepted research packet. This
  specification was written from that packet without direct binary inspection,
  so it does not restate address anchors. Every numeric claim below applies only
  to the module hash above.

## Three separable layers

The recovered path is not one "targeting" system. It is three layers that this
document deliberately keeps apart:

1. a **contact namespace** of three fixed-capacity tables, each member of which
   carries a 16-bit flag word and a 16-bit per-group identified mask;
2. a **candidate validator** that answers, for one observer and one candidate,
   whether that candidate is currently eligible, driven by a caller-supplied
   option mask;
3. a **one-shot identification step** that converts an eligible, close-enough
   candidate into a known contact for the observer's group and publishes a small
   result code.

AI target *selection* and HUD *drawing* are neighbouring systems. Selection
strategy is specified in
[AI targeting and navigation](ai-targeting-and-navigation.md). This document
stops at the state handed to presentation and does not describe how that state
is drawn.

## Contact namespaces and capacities

This table is complete: these are the only three contact namespaces.

| Namespace | Capacity | Record stride | Handle family bits |
| --- | ---: | ---: | ---: |
| navigation and mission markers | 128 | `0x54` | `0x0100` |
| live actors | index range enforced as `0 <= i < 60` | not established here | `0x0200` |
| static world objects | 254 | `0x40` | `0x0400` |

The handle family bits match the runtime target handle already documented in
[AI targeting and navigation](ai-targeting-and-navigation.md). Every namespace
member carries the same two words:

- a 16-bit flag word, whose bit numbering is shared across all three families;
- a 16-bit identified mask, one bit per observing group.

A reimplementation must enforce the capacities rather than growing the tables.
A 129th marker or a 255th static contact has no representable slot.

### The two words are not at the same offsets in all three families

| Family | Flag word | Identified mask |
| --- | ---: | ---: |
| static objects | record `+0x00` | record `+0x02` |
| actors | record `+0x14` | record `+0x16` |
| markers | record `+0x24` | record `+0x26` |

This table is complete: it covers all three namespaces.

The *vocabulary* is shared; the *layout* is not. Marker record `+0x00` is the
slot-in-use word that gate 4 below reads, so code written against the static
family reads a kind code where it expects flags. The marker record map is in
[BWD navigation markers](../formats/bwd-navigation-markers.md).

## Contact flag word

This table is complete on its stated criterion: it lists every bit for which
this investigation recovered a consumer or a writer. `0x0080` and `0x0200` are
absent because neither was recovered for them, not because the table was
filtered down to interesting entries.

| Bit | Recovered role | Authored by |
| ---: | --- | --- |
| `0x0001` | network-updated; on markers it is instead the ownership discriminator, and it additionally gates the map/nav overlay, which draws only markers whose bit is **clear** | `NAVP +0x1A`, runtime |
| `0x0002` | destruction bit | runtime only |
| `0x0004` | destruction bit | runtime only |
| `0x0008` | static-only lifecycle bit, neutrally described | runtime only |
| `0x0010` | live actor state bit; gates local-player visibility | runtime only |
| `0x0020` | identified/known; the only bit written by the identification step | runtime only |
| `0x0040` | required when option bit `0x10000` is used; also tested on a marker-arrival path that calls a stub | `NAVP +0x1A`, uniformly `0x0000` in the shipped corpus |
| `0x0100` | identity concealed until identified; on markers a consumer substitutes a fixed label for the marker's name | `NAVP +0x1A`, runtime |
| `0x0400` | eligible as a local-player contact | `GT +0x1C`, `GPS +0x22`, `NAVP +0x1A` |
| `0x0800` | excluded from the local player | `GT +0x1C`, `GPS +0x22` |
| `0x1000` | eligible as a local-player contact and exempt from the range clamp | **nothing** |
| `0x2000` | actor power/shutdown-region bit, neutrally described | runtime only |
| `0x4000` | a remote player gone silent: set with `0x800` when no network packet has come from that player for 910 clock units, cleared when they resume ([netmech.md](netmech.md), *Transport and synchronisation*; corrected 2026-10-27, was "multiplayer-slot bit") | runtime only, network games |
| `0x8000` | static bit whose consumer is outside this boundary | `GT +0x1C` |

The "authored by" column now lists `NAVP +0x1A` wherever the marker authoring
channel can carry a bit, because that copy is unconditional and carries whatever
the world file holds. It does not mean any shipped chunk sets the bit: every one
of the 966 shipped `NAVP` chunks authors `0x0000`, so in shipped play the marker
channel contributes nothing at all. The distinction matters to a reimplementation
— the channel must be preserved, and the corpus must not be mistaken for the
channel's range.

The actor validator rejects a candidate whose flag word intersects `0x0006`.
The static validator rejects a candidate whose flag word intersects `0x0004`.
The asymmetry is preserved as observed; bit `0x0002` is not consulted on the
static path.

Bits `0x0008`, `0x2000` and `0x8000` are recorded without a gameplay label
because no runtime consumer in this path proves one. `0x8000` is the most
common authored static value and its consumer lies outside the traced boundary,
so it is deliberately left unlabelled rather than guessed.

### Bit `0x0010` is a live actor state bit, not a construction bit

An earlier revision described `0x0010` as "set on construction and on reset".
The complete writer closure is wider and the label was misleading. The bit is
written by:

- the actor initialiser, indirectly, by zeroing the whole word;
- the reset path, `= (v & 0xBFF8) | 0x0010`;
- entry to two terminal actor states, which set it, and exit from them, which
  clears it;
- power-down control, which both sets and clears it.

It is therefore a state bit that comes and goes during ordinary play, and it
gates local-player visibility with reject `-3` on the actor path only. Neither
the static nor the marker validator consults it.

### Provenance of the eligibility bits

Bits `0x0400` and `0x0800` arrive as authored world data, copied verbatim
without masking or normalization: static contacts from `GT\0\0 +0x1C`, actors
from `GPS\0 +0x22`, markers from `NAVP +0x1A`. Every one of the 469 shipped
actor-spawn records sets `0x0400`, which is why spawned actors are eligible as
local-player contacts. Markers reach the same state a different way: the runtime
marker creator writes the literal `0x0401`, so a player-created marker is
eligible and owned, while every authored marker is `0x0000` and is neither.

Bit `0x1000` is read by this path, is authored nowhere in any of the three chunk
families, and has no runtime writer anywhere in the simulation module. It
therefore never appears in shipped play. Markers do not change this: their
authoring channel could carry the bit and no shipped chunk does, and their
writer closure cannot produce it.

The full authoring specification, the corpus distributions, and the complete
writer closures are in
[BWD authored contact flag words](../formats/bwd-contact-records.md) and
[BWD navigation markers](../formats/bwd-navigation-markers.md).

### Bit `0x0040` is a compiled-out feature

An earlier revision recorded markers as the one remaining place `0x0040` could
legitimately originate, because marker flag authoring had not been enumerated.
It has been now, and the answer is negative in a way that also explains itself.

Markers do have an authoring channel: `NAVP +0x1A` is copied verbatim into the
marker's flag word. All 966 shipped chunks author `0x0000`. The marker writer
closure is ten stores, whose reachable bits are bounded by `0x0421`. So the bit
is authored nowhere and written nowhere across actors, statics, and markers
alike.

The mechanism behind that absence is a second consumer that no earlier
investigation reported. A marker-arrival path at `0x1003579D` tests bit `0x0040`
and, when it is set, calls a **five-byte function that returns immediately**.
The bit is the surviving hook of a feature compiled out of this build. Option
word `0x10000` is therefore unreachable by design rather than by oversight, and
the reject `-4` it produces on the actor and marker paths is the correct
behaviour rather than a symptom of missing data.

A reimplementation must not synthesise `0x0040` to make that gate reachable, and
must not drop it either: the authored copy is unconditional, so a modified world
file carrying the bit would still reach the runtime word.

### Actor flag reset

```text
flags = (flags & 0xBFF8) | 0x0010
```

The mask clears the low three bits and bit `0x4000` and preserves everything
else. This is the mechanism by which an authored `0x0400` or `0x0800` survives
for the life of the mission: the reset never touches those bits and nothing else
sets them. A reimplementation that rebuilds the flag word from scratch on reset
loses the authored eligibility and produces an actor the local player can never
see.

## Option mask and family admission

The validator is driven by a 32-bit option mask supplied by the caller. Family
admission is expressed as a per-family *reject* mask: a family is admitted
exactly when the option mask does not intersect its reject mask.

This table is complete: one row per contact namespace.

| Family | Reject mask | Reject code |
| --- | ---: | ---: |
| markers | `0x0E` | `-9` |
| actors | `0x15` | `-9` |
| static objects | `0x23` | `-9` |

Additional option bits. This table is complete: every option bit that any of the
three validators tests appears here or in a family reject mask above.

| Bit | Requirement | Tested by |
| ---: | --- | --- |
| `0x100` | candidate flag `0x0001` must be set, else reject `-6` | markers only |
| `0x10000` | candidate flag `0x0040` must be present, else reject `-4` | actors and markers |
| `0x20000` | candidate allegiance must be `0` (player-aligned), else reject `-9` | actors and static objects |
| `0x40000` | candidate allegiance must be `1` (opposing), else reject `-9` | actors and static objects |

The "tested by" column is part of the specification. No single validator applies
all four, and the earlier revision's claim that these applied to every family
was wrong.

Allegiance codes `0`, `1` and `2` are player-aligned, opposing and neutral, the
same encoding as
[BWD STAR team and formation table](../formats/bwd-star.md). Markers carry no
allegiance and are never allegiance-filtered.

Observed caller wrappers. **This table is a subset**, not the option word's
range: it lists the words actually constructed by the wrappers found in this
module, and other words are representable.

| Option word | Admitted |
| ---: | --- |
| `0x1` | markers only |
| `0x101` | markers only, restricted to markers the observer owns |
| `0x2` | actors only |
| `0x4` | static objects only |
| `0x8` | actors and static objects |
| `0x10008` | static objects only in practice: the actor gate requires flag `0x0040`, which nothing authors or writes |
| `0x20008` | actors and static objects, player-aligned only |
| `0x40008` | actors and static objects, opposing only |

The `0x101` wrapper is a genuine constructed option word: the marker cycle
wrapper starts from `0x1` and sets bit `0x100` when one of its incoming
parameters is nonzero. Bit `0x100` restricts the cycle to markers the observer
owns; see the marker gate order below.

## Candidate validator gate orders

The validator returns `1` on acceptance and a negative reject code otherwise.

Each of the three gate tables below is **complete and ordered**: every gate the
validator applies is listed, in the order it applies them, and a gate absent
from a table is absent from that validator.

**There is no shared gate order.** Each family has its own sequence, and the
differences are not cosmetic: the same candidate can produce different reject
codes under different orderings, and the ring iterator treats two of those codes
as navigation signals. The three orders below are the specification.

Reject codes `-1` and `-2` have a second meaning to the ring iterator described
below; the other codes only terminate the current candidate.

### Actor gate order

| Order | Gate | Reject |
| ---: | --- | ---: |
| 1 | candidate index is negative | `-1` |
| 2 | candidate index is at or beyond the live actor count | `-2` |
| 3 | `options & 0x15` | `-9` |
| 4 | `bypass == 0` and `flags & 0x0010` and the observer is the local player | `-3` |
| 5 | `flags & 0x0006` | `-3` |
| 6 | the candidate is the observer itself | `-3` |
| 7 | `options & 0x10000` and not `flags & 0x0040` | `-4` |
| 8 | `options & 0x20000` and allegiance is not `0` | `-9` |
| 9 | `options & 0x40000` and allegiance is not `1` | `-9` |
| 10 | `bypass == 0` and not `flags & 0x1400` and the observer is the local player | `-5` |
| 11 | `flags & 0x0800` and the observer is the local player | `-5` |
| 12 | null geometry handle, or the world-presence query fails | `-8` |
| 13 | not `flags & 0x1000` and `slant > 175000.0` and the observer is the local player | `-7` |
| — | otherwise | `1` |

Gate 4 was entirely absent from the earlier revision. It is the only place bit
`0x0010` is consulted, and because the bit is set on reset it rejects any actor
in a reset or powered-down state for a local-player observer that has not
latched the bypass.

### Static object gate order

| Order | Gate | Reject |
| ---: | --- | ---: |
| 1 | candidate index is negative | `-1` |
| 2 | candidate index is at or beyond the static contact counter | `-2` |
| 3 | `options & 0x23` | `-9` |
| 4 | `flags & 0x0004` | `-3` |
| 5 | the allegiance filters, in the actor order | `-9` |
| 6 | the bypass chain | `-5` |
| 7 | `flags & 0x0800` against the local player | `-5` |
| 8 | two world-presence queries | `-8` |
| 9 | the range clamp | `-7` |
| — | otherwise | `1` |

The static path has **no** `0x10000`/`0x0040` gate and **no** `0x0010` gate. A
static contact under option word `0x10008` is therefore admitted while an actor
under the same option word always rejects with `-4`.

### Marker gate order

| Order | Gate | Reject |
| ---: | --- | ---: |
| 1 | candidate index is negative | `-1` |
| 2 | candidate index is at or beyond the marker counter | `-2` |
| 3 | `options & 0x0E` | `-9` |
| 4 | the marker slot is not in use | `-3` |
| 5 | `options & 0x10000` and not `flags & 0x0040` | `-4` |
| 6 | ownership, described below | `-6` |
| — | otherwise | `1` |

The marker path has **no** bypass test, **no** `0x0800` test, **no** allegiance
filter, and **no** range clamp. The marker validator never reads the
restriction-bypass latch at all.

Gate 4 reads marker record `+0x00`, which is authored by `NAVP +0x18`. **374 of
the 966 shipped `NAVP` chunks author zero there**, so those markers fail this
gate permanently and can never be identified or acquired. They still register as
objective targets, because registration never consults the field. That is
shipped-data behaviour, and a reimplementation that defaults the field to a
nonzero value changes which markers the player can lock onto.

### What changed against the earlier revision

- The family option mask is tested **third** in every validator, not last.
- The allegiance filters precede the visibility gate on the actor and static
  paths.
- The `0x10000`/`0x0040` gate belongs to actors and markers only.
- The player visibility gate belongs to actors and static objects only.
- World-presence rejection applies to actors as well as static objects.
- The actor `0x0010` gate exists.
- Only the marker sequence has a slot-in-use test. The earlier revision folded
  an "inactive" test into gate 3 for all three families; the recovered actor and
  static sequences have none, and liveness on those paths is carried by the
  index gate against the live count, plus the actor `0x0010` state gate.

### Where this project stands on static contacts

Built 2026-09-17, after the owner reported that `tra2scn1`'s parked fighters were
neither on the radar nor targetable. The player's target keys walk the actors
and then the static contacts, as the ring does under option words `0x8`,
`0x20008` and `0x40008` (`MissionRuntime::target_candidates`); a static passes
the gates above with the ring's bypass latch at zero, so it must author
`0x0400` or `0x1000`. `TARGET_FRIENDLY` and `TARGET_NEAREST_ENEMY` filter it by
its own side, and the reticle key takes one met through its collider.

**The radar's static loop** (`0x10050041`–`0x100500E7`) walks the static table
after the actors and draws a contact whose flags carry `0x1400` and none of
`0x001E`, at its node's position, in the relation `0x1002A7DC` gives it.

Across the 108 mission scenes that makes **135 static contacts** targetable and
on the radar, in 20 scenes: 115 opposing (ECM pods, crystals, hover trucks,
aerotechs, the fighters) and 20 player-aligned (dropships, a helicopter, a
mast). Every other static authors no eligibility and is neither.

### Where this project stands on the acquisition keys

Built 2026-09-17, after the handlers were read
([player command block](player-command-block.md#the-five-acquisition-handlers)).

- **An actor's contact flags are its `GPS +0x22`**, verbatim, placed on its
  contact by `mercs_assets::mission_runtime`: `0x0400` on 450 of the 469
  records and `0x0C00` on nineteen (sixteen `DUMBFUCK` "Boom" emitters and
  `spa2scn1`'s three Merc Mechs), which the player can neither cycle to nor see
  on the radar. The runtime's own writers (the dormant bit, the destruction
  bits) act on that word.
- **The target keys walk the cycle**: `NEXT_TARGET`, `PREV_TARGET` and
  `RESET_TARGET` with `0x8`, `TARGET_FRIENDLY` with `0x20008`, and
  `TARGET_NEAREST_ENEMY` as its handler does, by slant distance. The stand-in
  candidate list is gone.
- **The latch is modelled** (`MissionRuntime::restriction_bypass`): the cycle
  clears it, `TARGET_AT_RETICLE` sets it, and the identification step validates
  the held handle every update with it, so a target taken by cycling is dropped
  when it goes dormant and one taken under the crosshair is kept. It opens clear
  with each mission rather than surviving between them.
- **The reticle key** validates what the ray met with option word `0`, so it takes
  a lancemate. The ray is this project's own.
- **The radar's actor loop** (`0x1004FF76`–`0x1004FFE0`) takes a contact whose
  flags carry `0x1400` and none of `0x0800`, `0x4000` or `0x0016`.
- **The missile lock takes a static**, where its world record stands, and a
  missile fired under it steers at the first live collider the static's
  placement built.

Not built: the autopilot byte the keys write.

### Player visibility gate

This gate is two separate tests, evaluated in this order. The first is a
three-way bypass chain:

```text
if restriction_bypass_mode != 0:      no restriction
else if (flags & 0x1400) != 0:        no restriction
else if observer is not local player: no restriction
else:                                 reject -5
```

Then, separately and unconditionally:

```text
if (flags & 0x0800) != 0 and observer is the local player: reject -5
```

The second test is not an `else` branch of the first. A candidate carrying both
`0x1000` and `0x0800` passes the bypass chain on its second step and is then
rejected by the exclusion test. Preserving that ordering matters: collapsing the
two tests into one expression changes the outcome for that combination.

This gate applies to actors and static objects only.

### The restriction-bypass latch

`restriction_bypass_mode` is **not** a mission mode, a difficulty setting, or a
configuration value. An earlier reading treated it as one; that reading is
withdrawn.

It is a module-scope `i32` in uninitialised data, initial value `0`, shared by
every observer. It has exactly two writers, and this table is complete:

| Writer | Effect |
| --- | --- |
| top of the ring iterator, when the cycling actor is the local player | forces the latch to `0` |
| last statement of the nearest/reticle acquisition | sets the latch to `1`, unconditionally |

Both writers are reached only from one-shot input command bytes that are cleared
immediately after use, so the latch records which of the two acquisition gestures
the local player last performed. It persists across missions within one process
run; nothing resets it at mission boundaries. The marker validator never reads
it, and the actor gate 4 and gate 10 tests plus the static gate 6 test are its
only readers on this path.

A reimplementation must model it as injected mutable state owned by the
acquisition layer, not as a per-mission constant and not as a tuning knob.

### Marker ownership gate

```text
if (marker_flags & 0x0001) == 0:
    if (options & 0x100) != 0: reject -6
else:
    if marker_owner_handle != (observer_index | 0x200): reject -6

if marker_owning_group_index != observer_group_index:
    reject -6
```

Option bit `0x100` is resolved by this gate: it rejects any marker whose
ownership bit `0x0001` is clear, restricting a marker cycle to markers the
observer owns. The two branches are exclusive, so an unowned marker is never
compared against an owner handle and an owned marker is never rejected by the
option bit alone.

The owner comparison reconstructs an actor target handle from the observer's
own index, reusing the actor family bits `0x0200`. The owning-group comparison
applies to every marker, whether or not bit 0 is set.

### Range clamp

The clamp applies to actors and static objects only:

```text
accept when (flags & 0x1000) != 0
         or slant_distance <= 175000.0
         or the observer is not the local player
otherwise reject -7
```

`175000.0` has the exact `f32` bit pattern `0x482AE600`.

The separate nearest-contact search uses the mirror-image comparison and
rejects when `175000.0 < best_slant_distance`. Both spellings therefore accept
the boundary value `175000.0` itself.

## Distance and bearing arithmetic

All arithmetic is `f32`. The operation order below is part of the
specification; rearranging it changes results.

```text
dx = target_x - observer_x
dy = target_y - observer_y
dz = target_z - observer_z

horizontal_bearing = polar_angle(dx, dz)

if abs(dx) <= abs(dz):
    t = trig_partner(horizontal_bearing + 90)      # cosine
    horizontal = (abs(t) < 1e-7) ? 0 : dz / t
else:
    t = trig_partner(horizontal_bearing)           # sine
    horizontal = (abs(t) < 1e-7) ? 0 : dx / t

elevation = polar_angle(dy, horizontal)

u = trig_partner(elevation + 90)                   # cosine
slant = (abs(u) < 1e-7) ? 0 : horizontal / u
```

> **Correction.** Earlier revisions of this document had `trig_partner` called on the
> bare angle in all three places, and the reimplementation followed. Two of the three
> calls add **90** first, and the constant is a real `f32` in the module at
> `0x1008839C`. The decompiler drops the addition because it is an `fadd` on a value
> already in the FPU stack; the instruction stream at `0x10067D8A` and `0x10067DDF`
> shows it.
>
> The correction matters because `trig_partner` is a **sine** table, not a cosine one
> — see below. The two branches deliberately divide by *different* things: each takes
> the larger delta and divides it by the component that pairs with it, `dz` by the
> cosine and `dx` by the sine, which is what keeps the divisor away from zero wherever
> the target happens to lie. Written with one partner call for both branches, half the
> plane is always wrong, and which half depends on what the host supplied.
>
> This project supplied a cosine and no shift, so the wrong half was targets off to
> the **side**: one due east or west of the observer landed on the `1e-7` guard and
> reported distance **zero**. It was found by wiring the AI state machine, whose
> arrival test then believed every such actor had already been reached.

Notable properties:

- there is **no** squared-distance comparison and **no** square root anywhere in
  this path; distances are produced by division against a trigonometric partner
  value;
- the guard constant is exactly `1e-7`, bit pattern `0x33D6BF95`, and the
  comparison is a strict `<`;
- a guarded division yields exactly `0`, never an infinity or a NaN, so a
  degenerate geometry collapses to zero distance rather than propagating a
  non-finite value into the range clamp.

`polar_angle` and `trig_partner` are the legacy trigonometric primitives. They
are an injected boundary: a reimplementation must supply them rather than
hard-coding a host library, because their exact rounding is part of Classic
compatibility and has not been characterised here.

**What each one is, however, is now settled**, and a host that guesses differently
gets wrong distances rather than differently rounded ones:

- `polar_angle(first, second)` at `0x10045FD8` is `atan2(first, second)` in
  **degrees**, in the engine's heading convention. It returns exactly `0`, `180`, `90`
  and `-90` for the four axis cases — `(0, +z)`, `(0, −z)`, `(+x, 0)`, `(−x, 0)` — so
  zero is along `+Z` and ninety is at `+X`. Below a `1e-7` epsilon on both components
  it returns `45`.
- `trig_partner(angle)` at `0x10045ED6` is **`sin(angle)`**, in degrees. It folds
  `|angle|` modulo 360, folds again above 180 with a sign flip, splits at 90, indexes
  a table at `0x101FF0E0`, and re-applies the sign — and its answer for an angle below
  the epsilon is `0.0`, which is a sine's answer and not a cosine's.

Both take their argument and return their result in the x87 stack, which is why the
decompiler shows `trig_partner` as taking no argument at all.

## Identification

Identification is one-shot and input-triggered. It uses the two-dimensional
**horizontal** distance, not the slant distance. This is deliberately asymmetric
against the range clamp, which uses the slant distance. Both readings come from
the same solution above, and a reimplementation must not unify them.

**The input is `INSPECT_TARGET`**, resolved 2026-09-06. The step is
`0x10067668`, the per-Mech update calls it once per update on every Mech
(`0x1003A8A0`), and the trigger is the one-shot request byte at
`mech[+0x4C] + 0x3B` — which for the local player is the global `0x100A7B23`
the key handler writes. The step reads that byte, clears it, and only then
reaches the two predicates below; with the byte clear it validates the held
target and returns. So the actor and static rows are the key's rule, not a
sweep's: nothing is identified by proximity alone. The marker row is different
and is not reached from the request at all — see
[the player's command block](player-command-block.md), *The marker arrival
arm*, which also carries the block's full offset map.

This table is complete: one predicate per contact namespace.

| Family | Identified when |
| --- | --- |
| actors | `horizontal < 20000.0 + chassis_extent` |
| static objects | `horizontal < (f32)(record_extent + 20000)` |
| markers | `horizontal < marker_radius` |

**The two extents are different quantities, and only the base is shared.** This
was a hole in the table until 2026-09-12 and the two arms had to be read side by
side to close it.

- **An actor's extent is authored per chassis.** The actor arm reads nothing off
  the contact record: it takes the actor object's `+0x20` — that actor's movement
  object — and adds the float at `+0xE1C`. `+0xE1C` is `MGEO` field 6, the
  collision sweep's half-width, pinned at both ends of the debug console's
  seven-pointer run; see [actor collision](actor-collision.md), *The collision
  radius is `MGEO` field 6*, and [`MGEO`](../formats/mgeo.md). So the whole
  predicate is `horizontal < 20000.0 + movement->[0xE1C]`.
- **A static's extent is measured off its model.** The static arm reads the
  contact record's own `+0x10`, which the census loop at `0x10073B32` fills from
  the model's bounding-sphere radius (`model + 0x40`, written by `0x10003EFA`)
  truncated to an `i32`.

The marker radius is authored in `NAVP +0x20`, multiplied by `100.0` on its way
into the record, and substituted with `20000.0` when the stored value is
`<= 0.0`. A runtime-created marker gets `3000.0` instead.

The actor "too far" branch is the exact complement, `20000.0 + extent <=
horizontal`, so the boundary value itself is out of range.

`20000.0` has the exact `f32` bit pattern `0x469C4000`. The runtime marker
default radius is `3000.0`, bit pattern `0x453B8000`.

For static objects the addition happens in **32-bit integer arithmetic first**
and the sum is converted to `f32` afterwards. This is a fidelity rule, not an
observable gameplay difference: the two orderings only diverge for extents far
above any realistic authored value, because `20000` is a multiple of the `f32`
spacing throughout the plausible range. The rule is documented and tested as a
documented-order assertion.

On success the target's flag word gains bit `0x0020` and its identified mask
gains `1 << (observer_group_index & 0x1F)`.

### What the extent runs, per class

Measured, not quoted: `cargo test -p mercs-assets --test integration corpus_chassis:: --
--ignored --nocapture` walks every `BWD` that resolves an `MGEO` record and
prints the distribution of field 6 per actor class. Run 2026-09-13, 125 chassis:

| Class | n | min | median | max | identification range at the max |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 1 — Mechs | 67 | 100 | 590 | 890 | 208.9 m |
| 2 | 24 | 250 | 1,550 | 4,000 | 240.0 m |
| 3 | 13 | 0 | 500 | 3,200 | 232.0 m |
| 4 | 6 | 350 | 750 | 1,500 | 215.0 m |
| 5 | 13 | 250 | 1,000 | 12,000 | 320.0 m |
| 8 | 2 | 750 | 3,200 | 3,200 | 232.0 m |

**Among Mechs the consequence is small**, and worth stating so nobody goes
looking for a bigger one. Class 1 runs 100 to 890, so actor identification runs
between 201.0 m and 208.9 m: a spread of 7.9 m over the whole class. Four
class-1 records sit under Mech scale — `DUMBFUCK` 100, `BODYARMR` 125,
`ELEMENTA` and `ELEMENTL` 170 — and the other 63 fall between 440 and 890. An
`ATLAS` authors 810 and the widest class-1 record is `HIGHLAND` at 890, so the
`ATLAS`-to-`BODYARMR` gap is 6.85 m but the class's own extremes are 7.9 m
apart. A chassis extent of zero gives the bare 200 m.

### Off a Mech the consequence is not small, and this project has not built it

**This is the half of the rule that is not implemented, stated here so a reader
does not take the section above for the whole of it.**

Only class-1 spawns are built as actors with a chassis specification. Five
builders in `crates/mercs-assets/src/mission_runtime.rs` each drop a spawn whose
`actor_class != 1` — `spawnable_mechs`, `mech_from_pair`, `mech_from_config`,
the AI spawn loop and `player_mech` — deliberately, and documented at each site
against [non-Mech movement classes](non-mech-movement-classes.md). It is a
filter and not a gap in a join.

Its consequence for this rule: a vehicle, tank, turret, building, aircraft,
submarine or dropship contact — which is what the other classes are, by the
names the census walks — has no specification to take an extent from, so it keeps zero and is
identified at the flat 200 m. The original identifies it at
`20,000 + its own +0xE1C`, and the table above is what those records author —
**up to 320 m for the widest class-5 record against the 200 m this project gives
it, a recovered range up to 60% longer than the one in force.** Nothing about a
flat extent looks wrong from the outside, which is why it is written down here.

Retiring it means either building non-Mech actors, or carrying each spawn's
authored field 6 into its contact without building anything —
`mercs_assets::chassis::actor_data_from_bwd` already decodes it for every class.
The stand-in is labelled at its site in
`mercs_app::geometry::measure_actor_extents`.

## Acquisition result code

The identification step publishes a small integer to presentation. It is
written only when the observer is the local player; other observers leave the
field at `0`.

This table is complete: no other value is ever published.

| Code | Recovered reading |
| ---: | --- |
| 0 | not evaluated or not resolved |
| 1 | newly identified by this check |
| 2 | beyond identification range |
| 3 | already identified by this group |

The numbering is confirmed. The English labels are the recovered reading, not
original terminology.

## Ring iterator

A separate helper walks the namespaces as a ring in the order

```text
actors -> static objects -> markers -> actors
```

with a caller-supplied step of `+1`, `-1`, or `0`, where `0` restarts at the
first actor. Before the walk begins, the iterator clears the restriction-bypass
latch to `0` when the cycling actor is the local player; that is one of the
latch's two writers. The walk is bounded by

```text
actor_count + static_count + marker_count + 3
```

iterations, so it always terminates even when every candidate rejects.

Two reject codes are reused as navigation signals:

- `-2` (index at or beyond the live count) advances to the next family;
- `-1` (negative index) wraps backwards to the previous family.

On success the iterator writes `family_bits | slot` into the observer's target
handle. On exhaustion it sets the invalid bit `0x1000` on that handle, matching
the failure convention already documented for runtime target handles.

## Refresh cadence

The contact refresh runs **once per per-Mech gameplay update**. There is no tick
timestamp and no cached interval anywhere in this path. This subsystem is
explicitly outside the 10/90/181-tick AI query cadence described in
[AI targeting and navigation](ai-targeting-and-navigation.md), and it does not
consume the frame delta or absolute tick values described in
[Legacy simulation clock](simulation-clock.md).

## Named negative results

These are findings, not gaps. Each was looked for and is absent from the
recovered path:

- there is **no** line-of-sight, terrain, ray, or occlusion query anywhere in
  this path;
- sensor range is **not** weapon range; the weapon catalogue is untouched here;
- there is **no** ECM gate and **no** installed-equipment gate;
- distances are **not** compared squared;
- radar contacts are **not** built into a separate capped array; presentation
  iterates the live tables and filters on the flag word;
- identification is **not** refreshed on a cached tick interval;
- flag bit `0x0040` has **no** writer anywhere in the simulation module, for
  actors, statics, or markers, and no shipped authoring site in any of the three
  contact-bearing chunk families — markers can author it and none does;
- flag bit `0x1000` likewise has no writer and no authoring site, so no shipped
  contact is exempt from the range clamp.

A reimplementation that adds line-of-sight, an ECM modifier, or a squared-range
comparison is producing Enhanced behavior, not Classic behavior. One that
synthesises `0x0040` or `0x1000` to make a gate reachable is doing the same.

## Bounded uncertainty and open items

### Resolved: actor local-player contact eligibility

An earlier revision recorded this as unresolved and offered two explanations.
The first is correct and the second is withdrawn. Actor flag bits `0x0400` and
`0x0800` are authored in the `GPS\0` spawn record at `+0x22` and copied verbatim
into the actor's flag word; every shipped record sets `0x0400`. The
restriction-bypass latch is real but is a one-shot input latch rather than a
normal-play mode, so it cannot be the explanation.

Bit `0x1000` remains written and authored nowhere, which is now a measured
result rather than an open question.

### Resolved: marker flag authoring

Marker flag words are now enumerated. `NAVP +0x1A` is the authoring channel,
`0x0000` in all 966 shipped chunks, and the runtime writer closure is ten stores
bounded to `0x0421`. Option word `0x10000` is unreachable on the marker path for
the same reason it is unreachable on the actor path, and the reading of `0x0040`
as the remnant of a compiled-out feature is recorded above.

Two marker-only readers came out of the same work and are folded into the flag
table: bit `0x0100` makes a consumer substitute a fixed label for the marker's
name, corroborating the "identity concealed until identified" reading from an
unrelated direction; and bit `0x0001`, besides being the ownership
discriminator, gates the map and navigation overlay, which draws only markers
whose bit is **clear**. Authored markers are drawn and player-created ones are
not, on that path — the inverse of the intuitive polarity.

### `GT\0\0` value `0x8000`

The most common authored static value has no consumer inside the sensor
boundary. Its reading is deliberately withheld. The next discriminator is the
world/render side that reads the static flag word.

### Identified-mask width against the group index

The identified mask is 16 bits wide, but the bit index is computed as
`group_index & 0x1F`. Group indices of 16 and above therefore alias into a
32-bit intermediate whose upper half is lost on store, so such a group can never
record an identification. The shipped `STAR` corpus keeps team identities in the
range 0 through 7 and the authored marker group index `NAVP +0x1E` spans 0
through 11, but no independent upper bound on the runtime *group* index was
established, so this remains a bounded uncertainty rather than a dead branch.

The defect is present in the marker path on identical terms; it is one narrow
mistake repeated per family rather than a static-contact peculiarity.

### Resolved: option bit `0x100`

The marker validator's own use of the option word was traced independently of
the wrapper that supplies it, which was the discriminator the earlier revision
asked for. Bit `0x100` rejects with `-6` any marker whose ownership bit `0x0001`
is clear, restricting the cycle to markers the observer owns.

The separately verified wrapper observation stands unchanged: the marker cycle
wrapper builds its option word at run time, starting from `0x1` and setting bit
`0x100` when one of its incoming parameters is nonzero. `0x101` is a genuine
constructed option word and not a transcription of `0x10001`, and the bit is
chosen by the caller rather than authored in data.

### The trigonometric partner primitive

The accepted arithmetic records the same partner primitive in both magnitude
branches of the horizontal-distance computation. Whether the host primitive is
genuinely identical in both branches, or whether the two branches consume
different members of a paired sine/cosine result, was not distinguished. The
primitive is an injected boundary, so this uncertainty is confined to the host
implementation and does not affect the recovered gate order, guard constant, or
operation ordering.

## Scope boundaries

The field-level authoring of all three contact flag words is specified in
[BWD authored contact flag words](../formats/bwd-contact-records.md), together
with the static-contact record map, the `AFFL` group-index accumulator, and the
corpus distributions. The marker record map, its two authoring chunks, and its
three creation paths are in
[BWD navigation markers](../formats/bwd-navigation-markers.md). This document
consumes those results; it does not restate the chunk layouts.

An earlier revision placed marker flag authoring outside every document and
treated a marker flag word as inbound data of unspecified provenance. That is no
longer the case.

This document also does not describe radar or contact drawing, cockpit layout,
weapon range gating, or AI target-selection strategy.

## Reimplementation consequence

Classic compatibility requires the exact **per-family** gate orders, the exact
reject codes, the `f32` operation order and `1e-7` guard, the slant/horizontal
asymmetry between the range clamp and identification, the
integer-then-convert static extent sum, the fixed table capacities, the actor
reset mask, and the ring iterator's family order and iteration bound.

Two cross-boundary rules must hold together, which is why the parser and this
kernel are specified as one unit:

1. the authored contact word is copied verbatim, so a reader must never apply
   the objective-mask normalization to it; and
2. the flag vocabulary exists once. `mercs_sim::sensors::ContactFlags` owns it,
   and `mercs_formats::bwd::contact_flag_records` returns a raw `u16` rather
   than a second copy.

The `mercs-sim` sensors module implements the flag vocabulary, the actor reset
mask, the option mask and the three family reject masks, the three per-family
validators as pure functions returning a typed reject reason with its legacy
numeric code retained, the distance solution with injected trigonometric
primitives, the three identification predicates, the identified-mask update, the
acquisition result code, the bounded ring iterator, and the fixed-capacity
tables.

World-object presence and position, model handles, trigonometric primitives, the
restriction-bypass latch, input command bytes, and everything downstream of
presentation state stay outside the deterministic kernel as parameters or trait
objects.

## Related specifications

- [BWD authored contact flag words](../formats/bwd-contact-records.md)
- [BWD navigation markers](../formats/bwd-navigation-markers.md)
- [AI targeting and navigation](ai-targeting-and-navigation.md)
- [Legacy simulation clock](simulation-clock.md)
- [BWD STAR team and formation table](../formats/bwd-star.md)
- [Primary Mech movement](mech-movement.md)
