# BWD authored contact flag words

Status: **authoring chunk, field offset, and verbatim copy confirmed for all
three contact families; the static-contact record map, the `AFFL` record, and
the complete sets of runtime flag-word writers are confirmed; bit `0x0040` is
closed with a firm negative and a mechanism; the record map of the authoring
chunk, its placement binding and the extent's producer are confirmed; three
fields deliberately keep neutral names**

This specification is based on static analysis of `mercsw.dll` SHA-256
`0E3D7CCCB004EB7DC9FF8F6E9935AE1A9A71DEE3A69E52DBFD1CF42543662376`
together with a read-only full-corpus scan of the `BWD` group of `MW2.PRJ`
SHA-256 `1F4410C0B80F5AB62BFF64F1919B44E9123D8822365C4E77FD0D10A7FA178985`.
Evidence type is `static` plus corpus distribution. No original records,
payloads, or listings are stored in this repository.

It answers one question that two earlier investigations answered differently:
where does the 16-bit flag word carried by every sensor contact come from?

2026-09-22 amendment: the archive census below remains accurate, but its absence
of authored 0x1000 does not cover generated contracts. MW2SHELL.DLL's recovered
random GPS writer at 0x10060EB5 writes 0x1000 at +0x22; 0x10008250 emits it
unchanged. See [random contracts](../behavior/campaign-random-contracts.md).

## The naming collision

The disagreement was not a disagreement about behavior. Several separate
authored 16-bit quantities were each described as "the authored flag word", and
each description was correct about its own subject. They live in different
chunks, sit at different offsets, and reach different runtime destinations.
Nothing copies any of them into any of the others.

| Authoring chunk | Field | Runtime destination |
| --- | --- | --- |
| `OBJ\0` | `u32 +0x34`, low 16 bits | 3D-object descriptor `+0x02`; **not** a contact record |
| `GT\0\0` | `u16 +0x1C` | static-contact record `+0x00`, the contact flag word |
| `GPS\0` | `u16 +0x22` | actor record `+0x14`, the contact flag word |
| `NAVP` | `u16 +0x1A` | marker record `+0x24`, the contact flag word |

This table is complete: these are the only four authored 16-bit quantities that
have been mistaken for one another, and the only three that reach a contact
record. The `NAVP` row is new; an earlier revision recorded marker flag
authoring as untraced.

Chunk offsets throughout this document are relative to the start of the complete
chunk and therefore include its eight-byte tag/size header.

The `OBJ\0` word is the collision-category namespace described in
[BWD compiled object records](bwd-objects.md). It never reaches a contact
record, so an implementation that seeds contact flags from it will produce a
contact table that no authored data supports.

All three contact copies are **verbatim**. The loader performs no masking, no
normalization, no defaulting, and no per-bit translation between the authored
`u16` and the runtime word.

## Markers do not share the record layout

This is the fact most likely to be got wrong, so it is stated before anything
else about markers.

| Family | Flag word | Identified mask |
| --- | ---: | ---: |
| static objects | record `+0x00` | record `+0x02` |
| actors | record `+0x14` | record `+0x16` |
| **navigation markers** | record **`+0x24`** | record **`+0x26`** |

This table is complete: it covers all three contact namespaces.

Seven independent consumers agree on the marker offsets. A marker record's
`+0x00` is its slot-in-use word, not its flags, so a reader that assumes the
static family's layout is wrong from the first byte of the record and will
silently treat a kind code as a flag word. The marker record map, its authoring
chunks `NAVP` and `NAVO`, and all three creation paths are specified in
[BWD navigation markers](bwd-navigation-markers.md); this document covers only
the marker material that belongs beside the other two contact families.

### Not to be confused with the objective-kind mask

Each of the three contact-bearing chunks also carries an objective-kind mask,
and that mask *is* normalized on its way to the objective registrar:

| Chunk | Objective-kind mask | Contact flag word |
| --- | ---: | ---: |
| `GT\0\0` | `+0x1A` | `+0x1C` |
| `GPS\0` | `+0x20` | `+0x22` |
| `NAVP` | `+0x22` | `+0x1A` |

This table is complete for the contact-bearing families. Note that `NAVP`
reverses the ordering: its flag word comes *before* its objective mask, and the
two are eight bytes apart rather than two. The offsets `+0x22` and `+0x1A` both
appear in this table with two different meanings depending on the chunk, which
is precisely the trap the table exists to close.

The normalization rule is

```text
if v & 0x0730 != 0: v |= 0x0730
if v & 0x0003 != 0: v |= 0x0003
```

and it applies to the objective-kind mask only. Applying it on the contact-flag
path is a fidelity bug: an authored contact word of `0x0100` would become
`0x0730`, inventing three set bits that the world author never wrote. The
objective-mask offsets and their normalization are specified in
[BWD objective target registration](bwd-objective-targets.md) and are unchanged
by this document.

## Corpus distribution

Reproduced over the whole `BWD` group of the archive. Every table in this
section is **complete**: each accounts for all records of its family with no
residue and no omitted value.

### `GT\0\0`

1,826 records in 161 resources, uniformly 76 bytes. Values of the contact flag
word at `+0x1C`:

| Authored value | Records |
| ---: | ---: |
| `0x0000` | 742 |
| `0x0400` | 135 |
| `0x0800` | 114 |
| `0x8000` | 835 |

The three set bits are mutually exclusive in every record, and no other bit is
ever authored. `0x8000` co-occurs only with objective-kind mask `0x0000`.

### `GPS\0`

469 records in 316 resources, uniformly 100 bytes. Values of the contact flag
word at `+0x22`:

| Authored value | Records |
| ---: | ---: |
| `0x0400` | 450 |
| `0x0C00` | 19 |

**Every one of the 469 shipped actor-spawn records sets bit `0x0400`.** That is
the whole reason a spawned actor is eligible as a local-player contact: the
eligibility bit is authored, not computed.

### `NAVP`

966 records in 966 resources, uniformly 80 bytes. Values of the contact flag
word at `+0x1A`:

| Authored value | Records |
| ---: | ---: |
| `0x0000` | 966 |

Marker flag authoring exists and is unconditional, and every shipped marker
authors nothing. `NAVO`, the other chunk that can fill a marker slot, has **zero
shipped chunks** and so contributes no authored words at all.

### Measured absences

- Bit `0x0040` is authored **nowhere** in any of the three families.
- Bit `0x1000` is authored **nowhere** in any of the three families.

Both are read by the simulation. Neither has an authoring site in any of the
three chunk families, and neither has a runtime writer on the contact path; see
[Sensor contacts and target lock](../behavior/sensor-contacts-and-target-lock.md).

An earlier revision recorded markers as the one remaining place `0x0040` could
legitimately be authored. That is now settled, and the answer is a firm negative
with a mechanism behind it. Markers do have an authoring channel — `NAVP +0x1A`,
copied verbatim — but every one of the 966 shipped chunks authors `0x0000`, and
the complete ten-store marker writer closure can only ever set bits within
`0x0421`. Bit `0x0040` is authored nowhere and written nowhere in the entire
contact namespace.

The reason it exists at all is a second consumer that no earlier investigation
reported: a marker-arrival path at `0x1003579D` tests the bit and calls a
five-byte function that returns immediately. `0x0040` is the residue of a
feature compiled out of this build, which is why nothing authors it. The full
argument, its search boundary, and the writer closure are in
[BWD navigation markers](bwd-navigation-markers.md).

## Static-contact record map

Runtime static-contact records have stride `0x40`. The table below is
**complete**: the two `0x16`-byte name fields tile the record to its end at
`0x2A + 0x16 = 0x40`.

| Record offset | Type | Recovered role |
| ---: | --- | --- |
| `+0x00` | `u16` | contact flag word, copied verbatim from `GT +0x1C` |
| `+0x02` | `u16` | identified mask, one bit per observing group |
| `+0x04` | `i32` | world-object handle, initialised `-1` |
| `+0x08` | `i32` | `unknown_08`, from `GT +0x18` sign-extended |
| `+0x0C` | `i32` | group index, initialised `-1`, inherited from the enclosing `AFFL` chunk |
| `+0x10` | `i32` | extent; see [Where the extent comes from](#where-the-extent-comes-from) |
| `+0x14` | `char[0x16]` | name, from `GT +0x20`, terminator forced at `+0x29` |
| `+0x2A` | `char[0x16]` | name, from `GT +0x36`, terminator forced at `+0x3F` |

`unknown_08` keeps a neutral name deliberately: the value is copied in, but no
consumer of it was found inside the traced boundary, so nothing supports a role.

The group index at `+0x0C` is the sole input to the static allegiance query. A
negative value yields allegiance `2`, the neutral code shared with
[BWD STAR team and formation table](bwd-star.md). Because the field is
initialised to `-1`, a static contact outside any `AFFL` chunk is neutral rather
than unclassified, and the allegiance option filters therefore reject it.

**The value is a team identity, not a group index.** Read 2026-09-17. The query
`0x1002A7DC` answers `[0x1024F980 + value · 4]`, and the only writer of that
array is the `STAR` loader (`0x100701D0`), which stores each record's allegiance
(`+0x0C`) under the record's **team identity** (`+0x08`), beside storing it in
the group's own `+0x14` (`0x100701B0`). A later record of the same team
overwrites an earlier one. `tra2scn1` shows the difference: its three `Fighter`
contacts sit under `AFFL` 1, its group 1 is neutral, and its team 1 is group 2's,
opposing. Read as a group index they would be neutral; they are enemies.

**A team no `STAR` record names is player-aligned in every mission**, read
2026-09-17. The array is uninitialised data, zero — player-aligned — when the
module is loaded, and nothing in the module clears or writes it but the `STAR`
loader: no `memset`, `memcpy` or `rep stos`/`movs` with a constant destination
reaches it, and the group reset beside it (`0x1002A180`) copies its defaults
into `0x1024F9A0 + group · 0x70`, which begins where this array ends. **And the
module is loaded fresh for every mission.** The launcher `mercswin.exe`,
compressed on disk and read after unpacking, alternates two calls: `0x401680`
loads `MW2SHELL.DLL`, runs `ShellMain` and frees it, and `0x401560` loads
`MERCSW.DLL`, runs `SimMain` for the one mission the shell wrote into
`mw2prm.cfg`, and frees it (`0x401665`). Nothing else holds the module, so the
free unloads it and the next mission starts from a zero array. The 25 shipped
static records that name a team their mission's `STAR` table does not define —
seven of them targetable (`bet2scn1`'s two armored cars, `bet4scn1`'s rescue
helicopter, `lut2scn1`'s aerotech, `out3scn1`'s pirate DropShip, `wol1scn1`'s
helicopter, `wol4scn1`'s mast) — are player-aligned whatever was flown before,
which is what this project reads.

The group reset's neighbour `0x1002A1EE` bounds its group index with a signed
`< 16` alone, so a negative index would copy below `0x1024F9A0` into this
array; no caller is shown to pass one.

The two name fields are `0x16` bytes each and their terminators are forced by
the loader rather than trusted from the record. A compatible reader must bound
both to `0x16` bytes.

## The `GT\0\0` record, and how a static object finds its body

**A static contact has no position.** The map above is complete over the record's
`0x40` bytes and none of them is a coordinate. What the proximity predicate
measures from is resolved through the world-object handle at `+0x04`, so the
question "where is this static object" is answered entirely by *which* object it
is — and that is what `GT +0x08` says.

| Chunk offset | Type | Recovered role |
| ---: | --- | --- |
| `+0x00` | `char[4]` | `GT\0\0` tag |
| `+0x04` | `u32` | complete chunk size, uniformly 76 |
| `+0x08` | `i16` | **the authored instance key of the placement this contact is** |
| `+0x0A` | `i16` | the object's **destroyed form**, a second placement hidden until the object dies, or negative for none |
| `+0x0C` | `i32` | `-1` in every shipped record |
| `+0x10` | `i32` | `-1` in every shipped record |
| `+0x14` | `i32` | `-1` in every shipped record |
| `+0x18` | `i16` | **hit points**, sign-extended into static-contact `+0x08`; zero for an object that cannot be damaged |
| `+0x1A` | `u16` | objective-kind mask, normalized on its way to the registrar |
| `+0x1C` | `u16` | contact flag word, copied verbatim to static-contact `+0x00` |
| `+0x20` | `char[0x16]` | name, to static-contact `+0x14` |
| `+0x36` | `char[0x16]` | name, to static-contact `+0x2A` |

This table is **complete with zero residual**: `0x36 + 0x16 = 0x4C = 76`, and the
two bytes at `+0x1E` are the only ones no field claims.

### `+0x08` is two fields, not one number

Read as the `i32` its alignment suggests, the field takes values like `131,075`
in a resource with 38 placements. Read as two `i16` it is `(3, 2)`, and both are
placement keys. **This is the same shape as the `POFO` payload word** one chunk
family over, which was also retained raw as a single word and is also two `i16`.
A byte range being retained unsplit is a claim about the *bytes*, not about the
field count.

### The key is authored, not rebased

It matches the authored instance key of an `OBJ\0` record directly. The `MON\0`
namespace base that [BWD block placement](bwd-scene-placement.md) adds is applied
by the loader afterwards, and a reader that compares against the rebased key
finds nothing: in a resource under one `MON\0`, every rebased key is `65,536`
higher than anything a `GT\0\0` record stores.

### Corpus results

Over all 1,826 records in 161 resources. Every count is **exact**, not a
majority:

| Property | Records |
| --- | ---: |
| `+0x08` names a placement in the same resource | **1,826** |
| that placement carries a geometry identifier | **1,826** |
| that placement is the one immediately before the `GT\0\0` in chunk order | **1,826** |
| two records naming one placement | 0 |
| `+0x0A` negative | 928 |
| `+0x0A` naming a placement in the same resource | 898 |
| `+0x0A` naming a placement that does not exist | 0 |
| `+0x0C`, `+0x10`, `+0x14` other than `-1` | 0 |
| a name field with no terminator inside its `0x16` bytes | 0 |

**The third row makes the field redundant with chunk order**, which is the same
situation as `0x800` and `attachment == -2` in
[BWD compiled object records](bwd-objects.md) — an exact biconditional over the
whole archive with no exception in either direction. The same conclusion follows
for the same reason: **read the field.** It carries strictly more information
than the position does, since it would still name its placement in an archive
whose chunks were reordered, and a disagreement between the two is a data defect
worth reporting rather than a case to settle by precedence.

The names are **descriptions shown to a player**, not archive symbols: `Building`,
`Armored Car`, `Target: 3rd Floor`, `Wind Power`. Of the 1,826 first names, 168
happen to collide with a `BWD` symbol and 4 with a `POLY` symbol, which is
coincidence rather than a namespace — the binding is the key, not the name.

### `+0x0A` is the destroyed form, and `+0x18` is the hit points

Read on 2026-09-05 (the unattended block's item 6; the reading is in
effect records, *Static objects*). The
world loader's `GT\0\0` arm writes `+0x18` into the static-object table's
hit points (`0x1007249A`), which `0x10013010` subtracts a projectile's, a
splash's or a colliding Mech's truncated damage from and destroys the object
at zero; zero from the start makes an object that cannot be damaged. It
then links the two placements (`0x1005F27B`): the first's node record takes
the slot, and the second's node is **hidden** (`0x800`) at load. When the
object dies, `0x1005F301` hides the first's node, sets bit `4` on the slot's
flag word, and shows the second's — the wreck the player sees where the
building stood; and a second placement whose own slot carries `0x8000` is
thrown as debris (`0x1005F481`), which is the consumer of `0x8000` the
scan below could not find inside its boundary.

#### The second placement is a stub, and the wreck hangs off it

Corrected 2026-09-12, after the project owner reported the training ground's
dropship drawing with its own crashed hull inside it.

The paragraph above calls the second placement "the wreck the player sees", and
that is one node short. **The second placement is a one-triangle stub**, which
the measurement below has always said without the consequence being drawn out:
894 of the 898 that resolve name a node of kind `7`, and a kind-`7` node here is
`SA1FENCJ`, nine units across and a single face. The wreck model is a **child**
of that stub — `SCEFENCJ`, `VCCDROPC` — and it is hidden because hiding
propagates, not because it was named.

`0x1005F52B` is what propagates it. It walks every node once a frame and, for any
node whose parent's flag word carries `0x800`, sets `0x800` on the node as well;
the reverse arm clears it when the parent becomes visible again. So the loader
hides one stub and the whole wreck goes with it, and `0x1005F301` reveals the
stub and the whole wreck comes back.

**A reader that hides only the named placement hides a single triangle**, which
looks exactly like doing nothing. Measured over the archive: of the 835 wreck
placements in its 148 world resources, **831 hang under a stub that some object's
record hides**, the remaining four — three in `indplnt2` and one in `minerig` —
being authored under none. Across the 108 mission scenes that is **46,928 faces**
that a reader must hide and that this project drew until the propagation was
built.

#### Parent removal also removes registered children

Corrected 2026-09-22 after the owner's generated RAN1CAM1 objective remained
in progress with no visible structures left. Visibility propagation was only
part of `0x1005F52B`: before its `0x800` visibility check, it tests a parent's
node-removal bit `0x200`. If that bit is set and the child's is clear, it calls
`0x1005F301` for the child. A registered child receives static-contact bit `4`,
loses its standing node, and reveals its own destroyed form. Its stored hit
points are not rewritten, and this path does not issue another damage event or
destruction credit. `0x1005FBB3` removes collision geometry from hidden nodes.

Evidence is a fresh static trace of `0x10012E9D`, `0x1005F481`, `0x1005F301`,
`0x1005F52B`, `0x1005FBB3` and `0x1005F1F2` in the module identified above.
The local 2026-09-22 `world-01` logs hold the decompilation; no listings or
original resource bytes are committed.

The world installer now supplies registered parent/child links and each
standing node's complete collider subtree to the runtime. Removal follows
registered child links, sets their destruction flags and reveals their forms;
all colliders hidden with the standing subtree are removed. Unrelated objects
at the same position are unaffected. This keeps the objective predicates and
collision state consistent with the existing subtree visibility rule.

In generated seed 32202, chemical-plant placements 5 and 9 are registered
children of placement 3. Previously destroying 3 hid both pipes but left their
objective handles alive. A regression now shoots the five visible roots in
two orders, verifies all seven targets count as destroyed, and returns to Omega
through the normal mission-end path. A portable test covers a registered
grandchild, zero-hit-point children, unregistered collider descendants and
idempotent removal.

The control is in the same resources and is what rules out "anything parented is
hidden": `V_AFLAMC` hangs off the dropship *itself* and `S_1CRSDW`, a carrier's
ground shadow, hangs off the carrier. Both are parented and both stay visible,
because what they hang off is not hidden.

What was measured before the reading still holds and now has its role: of
the 898 that resolve, 894 name a node of kind `7`, 862 are the second-nearest
preceding placement, and 817 sit at the same authored translation as the
placement `+0x08` names. The 928 that are negative sit overwhelmingly on
records whose `+0x08` is a kind-`4` node. `mercs_formats::bwd::StaticObjectRecord::hit_points`
carries the first field, `secondary_placement_key` the second, and
`mercs_assets::mission_runtime::PlacedStatic::{hit_points, destroyed_placement_key}`
carry both to a client.

## Where the extent comes from

The extent at static-contact `+0x10` is **not authored**. `GT +0x10` is `-1` in
every shipped record, and the runtime fills the field from geometry.

There are exactly two references to static-contact `+0x10` anywhere in the
simulation module — one read in the identification predicate and one write — and
the write is a census loop that walks every live static contact:

```text
for i in 0 .. live_static_count:
    object = resolve_world_object(statics[i].world_object_handle)   ; record +0x04
    if object == null:            continue
    model = object.[+0x6C]
    if model == null:             continue
    statics[i].extent = (int) model.[+0x40]                         ; record +0x10
```

`model +0x40` has one writer, the bounding-sphere builder, and it stores

```text
centre = midpoint of the vertex box
radius = greatest distance from that centre to any vertex
```

which is **the same sphere an actor's extent is** — the one
[weapons and projectiles](../behavior/weapons-and-projectiles.md) records as the
broad-phase gate, built from the vertices rather than from the box, so it is not
the box's half-diagonal. The two identification predicates in
[sensor contacts and target lock](../behavior/sensor-contacts-and-target-lock.md)
therefore add the same quantity to the same `20,000`, and a reimplementation that
gave statics a different measure would have two extents where the original has
one.

The radius is a `float` and the extent is an `i32`, and the conversion truncates:
a sphere of `2,999.9` gives `2,999`.

Measured over the archive, the resulting extents run from about 1,300 to 5,400
world units — 13 to 54 metres — against an identification base of 20,000. The
extent is a correction of a few per cent to that range rather than a reshaping of
it, which is worth knowing before treating a discrepancy in it as observable.

### `GT\0\0` tiling

The two name sources sit at `GT +0x20` and `GT +0x36`, and the second one
exactly fills the record:

```text
0x36 + 0x16 = 0x4C = 76
```

which is the uniform `GT\0\0` chunk size measured across all 1,826 records. The
76-byte size is therefore a consequence of the field layout, not an independent
fact about the chunk.

## `AFFL`: the group-index accumulator

`AFFL` is the chunk that supplies static-contact `+0x0C`. It is fixed 12 bytes
and its whole payload is one `i32`.

| Offset | Type | Role |
| ---: | --- | --- |
| `+0x00` | `char[4]` | tag |
| `+0x04` | `u32` | chunk size |
| `+0x08` | `i32` | group index |

This table is **complete with zero residual**. `0x08 + 4 = 12`, the record ends
there, and every one of the 36 shipped chunks is exactly 12 bytes. There is
nothing else in an `AFFL` chunk.

### What it does

The dispatcher holds a single local variable, initialised to `-1` at the start
of every invocation. An `AFFL` chunk stores its group index into that variable.
Every later `GT\0\0` chunk copies the variable into the static contact's `+0x0C`.
Those are the complete set of uses: the variable is written by `AFFL` and read
by the static-contact constructor, and by nothing else.

The consequences of that being a plain variable are worth spelling out, because
the tag looks like it ought to be a bracket:

- it does **not** nest;
- it does **not** repeat with a stack — a second `AFFL` in the same resource
  overwrites the first and nothing restores it;
- it has **no** opening bracket and **no** terminator, so an `AFFL` scope runs
  to the end of the resource;
- a `GT\0\0` before any `AFFL` inherits `-1`, which the static allegiance query
  reads as neutral rather than unclassified.

### Scope is per resource

`INCL` re-enters the dispatcher, so every included resource is a fresh
invocation with its own accumulator initialised to `-1`. A group index therefore
does not leak into an include, and the including resource's accumulator is not
disturbed when the include returns.

### Corpus figures

36 chunks in 36 resources, uniformly 12 bytes. Group index values:

| Group index | Chunks |
| ---: | ---: |
| 0 | 8 |
| 1 | 7 |
| 3 | 3 |
| 4 | 7 |
| 6 | 10 |
| 7 | 1 |

This table is **complete**: it accounts for all 36 chunks, and the missing
values 2 and 5 are genuinely absent rather than omitted.

Three structural facts hold across the corpus without exception, and each was
reproduced independently:

- exactly one `AFFL` per resource, in all 36 resources;
- zero resources where a `GT\0\0` precedes the first `AFFL`;
- zero resources carrying both `AFFL` and `NAVP`.

The last one matters because `AFFL` reaches static contacts only. Nothing in the
shipped corpus puts the two families in the same resource, so no shipped data
tests what an author might have expected `AFFL` to mean for a marker. The answer
is that it means nothing: markers carry no allegiance and are never
allegiance-filtered.

Of the 1,826 accepted `GT\0\0` chunks, 226 fall inside an `AFFL` scope and 1,600
fall outside it. The large majority of static contacts are therefore neutral by
the `-1` default, and the allegiance option filters reject them.

## Actor record

The actor contact flag word is at actor record `+0x14`. The two `0x16`-byte
names reach actor `+0x110` and `+0x126`, sourced from `GPS +0x36` and
`GPS +0x4C`.

The remainder of the actor record has no format claim here. `GPS\0` also carries
a resource reference, specified in
[BWD world construction and resource dependencies](bwd-world-construction.md),
and an objective-kind mask, specified in
[BWD objective target registration](bwd-objective-targets.md).

## Runtime writers of the contact flag words

All three closures below are complete for the traced module, and each table
lists every store to its flag word. They matter to this format specification
because they bound what an authored value can still mean at the moment the
sensor path reads it.

### Static contact flag word, five sites

| Site | Operation |
| --- | --- |
| initialiser | `= 0` |
| authoring | `= GT +0x1C` |
| destruction | `\|= 0x0004` |
| network-replicated identification | `\|= 0x0020` |
| local identification | `\|= 0x0020` |

### Actor flag word, twelve relevant sites

| Site | Operation |
| --- | --- |
| initialiser | `= 0` |
| authoring | `= GPS +0x22` |
| reset | `= (v & 0xBFF8) \| 0x0010` |
| terminal-state entry | sets `0x0010` |
| terminal-state exit | clears `0x0010` |
| power-down control | sets and clears `0x0010` |
| power/shutdown region | sets and clears `0x2000` |
| network update | sets and clears `0x0001` |
| destruction | `\|= 0x0006` |
| identification | `\|= 0x0020` |
| network drop-out | `\|= 0x4800` |
| network rejoin | `&= 0xB7FF` |

The reset mask `0xBFF8` clears the low three bits and bit `0x4000` and preserves
everything else, which is how an authored `0x0400` or `0x0800` survives every
reset for the life of the mission.

### Marker flag word, ten stores

| Site | Operation |
| --- | --- |
| runtime creation | `= 0x0401` |
| `NAVO` creation | `= 0x0000` |
| `NAVP` authoring | `= NAVP +0x1A` |
| three runtime callers | 8-bit `\|= 0x01` each |
| identification, four sites | 8-bit `\|= 0x20` each |

Markers have no reset path, so an authored word survives trivially. All six `OR`
sites are 8-bit stores and cannot reach the high byte; the high byte's only
sources are the two literals and the authored word. The per-site detail is in
[BWD navigation markers](bwd-navigation-markers.md).

### Negative results with their boundary

- No instruction anywhere in the simulation module ORs bit `0x0400` or `0x1000`
  into any of the three contact flag words. The only route in is the authored
  word plus preservation through the actor reset mask.
- Bit `0x0040` has no writer at all, for actors, for statics, or for markers.
  Combined with the authoring absence above, the option word `0x10008` can
  therefore never accept an actor and always rejects with `-4`, while statics do
  not test the bit at all and markers reject it on the same rule as actors.

These are bounded to the simulation module and to the three chunk families
scanned here: 1,826 `GT\0\0`, 469 `GPS\0`, 966 `NAVP`, and zero `NAVO` chunks
across the whole `BWD` group of the archive.

### What this means for the player's objectives — **checked 2026-09-23**

The owner remembered the original letting `t` reach objective structures and
DropShips without `q`. Rechecked from the binary, because a closure scanned for
constants can miss a computed store:

- Every reference to the static flag word (`0x1025F3E0`), including the eleven
  functions that reach it through a pointer, was read. The only stores are the
  five above; the objective evaluators at `0x10040854`–`0x10040C74` only read
  it. The authoring store in `0x10070E92` writes the low half of the `GT +0x1C`
  dword verbatim, with nothing ORed in for an objective-registered object.
- The statics validator `0x10067406` rejects, for the local player, any object
  without `0x0400` or `0x1000` unless `[0x100B18CC]` is set. Only two
  instructions write that bypass: the cycle `0x10066C17` clears it when the
  caller is the player, and `TARGET_AT_RETICLE` (`0x10067B80`) sets it **after**
  its own validation. It starts at zero (`.bss`). So `q` on an unflagged object
  fails once per `t`/`r` and then works until the next cycle.
- The loose `RMG` area files the random generator copies are byte-identical to
  the archive's (65 of 66; `minerig` differs in content, not size).

Measured over the 108 scenes and the owner's recon contract: of the **272
static objects bound to the player's objectives, 22 carry `0x0400`**, in
`bet2`, `bet4`, `buz1`, `sig1`, `tra2`, `tra3` and `wol1`. In most missions
(`bet1`, `gra1`, `iva1`, `lut4`, `mcc4`, `med1`, `out1`, …) no objective
structure is reachable by `t`, and the recon DropShip is typical rather than
an exception. This is the recovered behaviour of this `mercsw.dll`; the
owner's memory may come from another build of the game, which this project
has not read.

## Deliberately unresolved

- `GT\0\0` value `0x8000`, the most common authored value, has no consumer
  inside the traced boundary. It is not given a gameplay reading here. The next
  discriminator is the world/render side that reads the static flag word outside
  the sensor path.
- Static record `+0x08` is copied from `GT +0x18` and never read within the
  boundary. Its corpus shape is recorded here because it is suggestive and a
  later session should not have to re-measure it: the values are small round
  numbers that vary by the record's own name — `Antenna` takes `1` and `5`,
  `Building` takes `25`, `150` and `175`, `Dropship` takes `500` and `2,500` —
  across 129 distinct names. That is the shape of a per-object durability and
  **it is not claimed to be one**; no consumer supports a role, and the
  destruction predicate that would be the obvious candidate is specified in
  [mission objective predicates](../behavior/mission-objective-predicates.md)
  without reading this field.

Marker flag authoring is no longer among these. It is traced, and its result is
recorded above and in [BWD navigation markers](bwd-navigation-markers.md).

## Reimplementation

`mercs_formats::bwd::contact_flag_records` walks a parsed resource and returns,
for each `GT\0\0` and `GPS\0` chunk, the chunk offset, the chunk tag, the
contact family, and the authored `u16` exactly as stored. It is bounds-checked
and returns a truncation error rather than reading short. It deliberately does
**not** apply `normalize_target_kind_mask`, and it is a separate function from
`target_registrations` so that the flag word and the objective-kind mask can
never be conflated by a caller.

`static_object_records` returns the whole `GT\0\0` record, including both
placement keys as separate `i16`, the three reserved words, and both names
bounded to their own `0x16` bytes. It exists beside `contact_flag_records` rather
than replacing it: that function answers one narrow question about two chunk
families and this one answers everything about a single family, and a caller
asking only about the flag word should not have to resolve a scene.

`mercs_assets::mission_runtime::assemble` uses it to place statics. It resolves
each resource that authors one, takes the placement origin the key names through
`mercs_assets::scene::placement_origins`, and reports what it placed in
`AssemblyReport::statics` with the handle each contact received — the handle
rather than a positional pairing, because the namespace can refuse an entry when
it is full and one refusal would shift every later pairing silently. A record
naming a placement the closure cannot resolve is counted in
`statics_unresolved` and left unplaced rather than put at a guessed coordinate.

`mercs_app::geometry::measure_statics` fills the extent from the assembled
world's own instances, in the crate that already owns the model-to-simulation
seam for the same reason.

Markers are returned by `navigation_markers` rather than by that function. The
split follows the record layout: a marker's flag word and identified mask sit at
`+0x24` and `+0x26` instead of `+0x00` and `+0x02`, and none of the surrounding
fields correspond either, so there is nothing for a shared code path to share.
The authored marker word is returned by the same rule, raw and unnormalized,
which is what lets a reader surface a modified `0x0040` that no shipped chunk
contains.

`affiliation_records` returns the chunk offset and `i32` group index of every
`AFFL` chunk. `affiliation_scope` replays the accumulator across one resource
from its `-1` initial value and reports, in chunk order, each `AFFL` that writes
it, each `GT\0\0` that inherits it, and each `INCL` that opens a nested scope —
which makes the last-write-wins rule and the per-resource scope rule testable
against synthetic fixtures, without the archive.

The flag vocabulary itself lives once, in `mercs_sim::sensors::ContactFlags`.
The parser returns a raw `u16` rather than a second copy of that vocabulary, so
the two cannot drift.

## Related specifications

- [Sensor contacts and target lock](../behavior/sensor-contacts-and-target-lock.md)
- [BWD block placement](bwd-scene-placement.md)
- The runtime scene graph
- [BWD navigation markers](bwd-navigation-markers.md)
- [BWD objective target registration](bwd-objective-targets.md)
- [BWD compiled object records](bwd-objects.md)
- [BWD world construction and resource dependencies](bwd-world-construction.md)
- [BWD STAR team and formation table](bwd-star.md)
