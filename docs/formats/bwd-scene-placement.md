# BWD block placement

Status: **the block grammar, the `BLK\0` and `BLKX` records, the `OBJ\0`
placement record, the identifier-rebase rule, the deferred-placement model and
the matrix a block-scoped placement composes with are confirmed; the axis order
of the three rotation components is unresolved and is left to the caller**

## Source identity

| Boundary | File | SHA-256 | Bytes |
| --- | --- | --- | ---: |
| Producer | `mercsw.dll` | `0E3D7CCCB004EB7DC9FF8F6E9935AE1A9A71DEE3A69E52DBFD1CF42543662376` | 732,672 |
| Corpus | `MW2.PRJ` | `1F4410C0B80F5AB62BFF64F1919B44E9123D8822365C4E77FD0D10A7FA178985` | 51,841,737 |

This table is complete: those are the only two files this document rests on.

Evidence type is `static` plus a read-only full-corpus scan. No original record,
payload, listing, or decoded geometry is stored in this repository; only counts,
distributions, offsets, and arithmetic are described.

## There are two placement languages, and they never meet

Stated before the layouts, because the single most expensive mistake available
here is to read the two as one.

A compiled BWD resource that places geometry does so through **block placement**:
`BLKX` loads a transform accumulator, `BLK\0` captures it and opens a scope,
every `OBJ\0` inside that scope registers a deferred placement, and `ENDB` closes
it. That is this document.

A compiled BWD resource that carries `REPR` is doing something else entirely. It
is filling the model slots of one instance record with alternative appearances,
and it places nothing. That is
[BWD model-state records](bwd-model-states.md).

The archive keeps the two apart absolutely:

| Resources containing | Count |
| --- | ---: |
| `BLK\0` and no `REPR` | 259 |
| `REPR` and no `BLK\0` | 128 |
| both | **0** |

This table is complete over the 2,568 well-formed BWD resources. Zero is the
result that matters: a reader may treat a resource as belonging to exactly one
language, and a reader that merges their instance registries is modelling a
situation the archive does not contain.

## Chunk inventory

| Tag | Fixed size | Role |
| --- | ---: | --- |
| `BLKX` | 44 | loads the nine-integer transform accumulator |
| `BLK\0` | 32 | captures the accumulator, opens a block scope |
| `OBJ\0` | 60 | one deferred placement |
| `ELSB` | 8 | dispatched inside a block scope; does nothing |
| `ENDB` | 8 | closes the innermost block scope |
| `MON\0` | 8 | opens a fresh 64K identifier namespace |
| `MOFF` | 8 | clears the identifier rebase |

This table is complete for the block language. Three further tags — `OBJL`,
`POFO`, and `THNG` — look like members of this family and are not; see
[Records that are not placement](#records-that-are-not-placement).

## `BLK\0`, fixed 32 bytes

| Chunk offset | Type | Meaning |
| ---: | --- | --- |
| `+0x00` | `char[4]` | `BLK\0` |
| `+0x04` | `u32` | complete chunk size, always 32 |
| `+0x08` | `i32` | corner x |
| `+0x0C` | `i32` | corner y |
| `+0x10` | `i32` | corner z |
| `+0x14` | `i32` | extent x, signed |
| `+0x18` | `i32` | extent y, signed |
| `+0x1C` | `i32` | extent z, signed |

This table is complete: all 24 payload bytes are read by the consumer, and none
of them is unaccounted for.

All six integers are loaded with a bare integer-to-float conversion and **no
scaling**. They are world units directly. A negative extent is normalised before
storage:

```text
if extent < 0 { corner += extent; extent = -extent }
max = corner + extent
```

so the record stores a near corner and a far corner. **No shipped block has a
negative extent**, which makes the normalisation an untested branch of the
original as well as of any reimplementation; this project has a synthetic test
for it precisely because the archive cannot supply one.

## `BLKX`, fixed 44 bytes

| Chunk offset | Type | Meaning | Units |
| ---: | --- | --- | --- |
| `+0x00` | `char[4]` | `BLKX` | |
| `+0x04` | `u32` | complete chunk size, always 44 | |
| `+0x08` | `i32[3]` | build scale, per axis | integer multiplier |
| `+0x14` | `i32[3]` | rotation, per axis | `16.16` fixed-point **degrees** |
| `+0x20` | `i32[3]` | translation, per axis | world units, unscaled |

This table is complete: the nine integers are the whole payload.

The accumulator has a compiled default of `{1,1,1, 0,0,0, 0,0,0}`, and **it
returns to that default the instant a `BLK\0` captures it**. A `BLKX` therefore
applies to exactly the next block and to no block after it. A resource with six
`BLKX` chunks and seven blocks has one block at the default, and that is normal
authoring rather than a missing record.

`BLKX` appears as 74 chunks across 40 resources. Most blocks take the default.

## `OBJ\0`, fixed 60 bytes

| Chunk offset | Type | Meaning |
| ---: | --- | --- |
| `+0x00` | `char[4]` | `OBJ\0` |
| `+0x04` | `u32` | complete chunk size, always 60 |
| `+0x08` | `i16` | instance key, rebased by the enclosing namespace |
| `+0x0A` | `i16` | attachment; `-2` block-anchored root, `-1` unparented, otherwise another instance key, rebased |
| `+0x0C` | `i16` | node kind; accepted `0..=7`, otherwise clamped to `4` |
| `+0x0E` | `i32[3]` | build scale, per axis, integer multiplier |
| `+0x1A` | `i32[3]` | rotation, per axis, `16.16` fixed-point degrees |
| `+0x26` | `i32[3]` | translation, per axis, world units, unscaled |
| `+0x32` | `i16` | build parameter, masked `& 0x1FF` |
| `+0x34` | `u32` | authored flags |
| `+0x38` | `i16` | geometry resource identifier; **not** rebased |
| `+0x3A` | `char[12]` | name form; begins inside the chunk and ends ten bytes past it |

This table is complete for the 60 bytes the record occupies. The last row is the
exception that proves it: the field is declared at an offset inside the chunk
and has a length that leaves it. See
[Legacy hazards](#legacy-hazards-and-their-shipped-incidence).

The authored flag word at `+0x34` is shared with
[BWD compiled object records](bwd-objects.md), which owns the collision-category
nibble. This document owns bit `0x800`, which is a placement property.

## Units, stated once

Three quantities live in this record and they are in three different units.
Mixing them is the second-most expensive mistake available here.

| Quantity | Storage | Conversion | Where it acts |
| --- | --- | --- | --- |
| translation | `i32` | none | world matrix |
| rotation | `i32` | `× 2⁻¹⁶`, giving degrees | world matrix |
| build scale | `i32` | none; `1` means `1.0` | vertex array |

This table is complete for the record's numeric fields.

The rotation conversion is not inferred from the value range. It is read
directly: the three rotation components are converted and then multiplied by
exactly `2⁻¹⁶`, in the same straight-line code that converts the build scale
with no multiplier at all. The format knows how to express fixed point and
declines to for the scale.

Across the archive **all 56,709 rotation components — every axis of every one of
the 18,903 placements — are exact multiples of 65,536**. Every authored rotation
is a whole number of degrees. That is a strong independent confirmation of the
divisor: a wrong divisor would not produce integers.

## The build scale is a vector in vertex space

The three integers at `+0x0E` are a per-axis multiplier applied to model
vertices while the model is built. They never enter a matrix. The full
reconciliation with the model-to-world scale recorded in
[POLY model geometry blocks](poly.md) lives there; the part that belongs here is
the authoring distribution and the hazard.

Distinct triples across the 18,903 live placements:

| `(x, y, z)` | Placements |
| --- | ---: |
| `(1, 1, 1)` | 17,811 |
| `(2, 2, 2)` | 292 |
| `(1, 1, 2)` | 278 |
| `(10, 10, 10)` | 162 |
| `(1, 5, 1)` | 102 |
| `(3, 3, 12)` | 99 |
| `(4, 4, 4)` | 65 |
| `(2, 1, 3)` | 38 |
| `(3, 2, 3)` | 24 |
| `(50, 50, 50)` | 8 |
| `(15, 15, 15)` | 6 |
| `(6, 6, 6)` | 4 |
| `(2, 1, 1)` | 3 |
| `(5, 1, 5)` | 3 |
| `(25, 23, 16)` | 3 |
| `(5, 8, 5)` | 2 |
| `(6, 10, 6)` | 1 |
| `(6, 5, 6)` | 1 |
| `(1, 1, 3)` | 1 |

**This table is complete.** Nineteen triples, 18,903 placements, no zero
component and no negative component anywhere.

1,092 placements are non-identity and **555 of those are anisotropic**. That is
the hazard: the scale is a vector, not a scalar, and the two ways to get it
wrong fail in opposite directions.

- Applied in both the vertex data and a placement transform, it is squared.
- Applied in neither, an anisotropically scaled object renders at unscaled
  proportions — which looks like a geometry decode bug and is not one.

Apply it in exactly one place, and keep the axes in order. An axis transposition
is invisible on 17,811 of the 18,903 placements, which is why this project's
test uses `(2, 1, 3)`.

### The twentieth triple, and why it is not in the table above

A raw byte scan of the whole archive finds 19,025 `OBJ\0` chunks rather than
18,903. The 122-chunk excess was at one point supposed to lie outside the
enumerated resource envelopes. **It does not.** All 19,025 lie inside enumerated
envelopes; the 122 the directory-driven BWD walk does not reach belong to the
archive's `FREE` group — its free and deleted space — spread over six `FREE`
group resources of 46, 46, 16, 12, 1, and 1 chunks.

Their triples are `(1,1,1)` 66, `(1,5,1)` 50, and `(1,1,4)` 6, which is 122
exactly and accounts for the excess with nothing left over.

The conclusion is therefore established rather than probable, and it is a
statement about the archive rather than about the format: the excess is
superseded or deleted content retained in free space. `(1,1,4)` is a twentieth
triple that exists **only** in that slack. The live authoritative corpus is
18,903 chunks and 19 triples, and 19,025 must never be quoted as a corpus count.

## Grammar and the transform algebra

A block scope is opened by `BLK\0` and closed by `ENDB`. Between them, every
`OBJ\0` registers a **deferred** placement: the record is bound to the block's
world matrix at load time and instantiated later, so a placement is not a scene
node the moment its chunk is read.

The block's own matrix is:

```text
M_local = T(centre) · T(translation) · R(rotation) · T(-centre)
```

where `centre` is the midpoint of the normalised box. The block rotates about
its own middle and is then displaced. The accumulator's build scale takes no
part in this: it is a vertex-space quantity, and no scale factor of any kind
enters a block matrix.

The world matrix composes with the enclosing block:

```text
M_world = M_parent_world · M_local
```

### Every block-scoped placement composes with the block, including `-1`

Confidence `confirmed`, evidence `static`.

The attachment field at `+0x0A` chooses a **parent node**. It does not choose a
space, and the two were once read as one question. The rule for the matrix a
placement's own transform composes with is:

| Attachment | Composes with |
| --- | --- |
| `-2` | the enclosing block's world matrix |
| `-1` | the enclosing block's world matrix |
| another instance key | that instance, which already carries the block matrix |

This table is complete for the field's three cases.

The first two rows are the same row as far as the matrix is concerned: the
deferred instantiation path performs the identical block-matrix multiplication —
same block-table slot, same local matrix, same destination — for `-1` as for
`-2`. What `-2` adds is a parent node.

The third row is the only one that omits the block matrix, and applying it there
as well would apply it twice.

Two properties of the deferred path matter to a reimplementation and are not
visible in the records:

- the block a placement composes with is a **stored per-instance field**, not
  whichever block is current when the deferred placement is instantiated; and
- the instantiation sweep is a pass over the whole instance table driven from
  the simulation's main entry, rather than a one-shot fixup at the end of the
  load.

The evidence and the history of the disagreement are in
scene assembly validation.
35 of the candidate scene's 53 placements take the `-1` path, so this is the
ordinary case rather than an edge one.

### What the original does instead, and why it does not matter yet

The original does not compose with the immediate parent alone. It walks the
whole ancestor chain, multiplying by each ancestor's **already-composed** world
matrix in turn. At depth 1 the two are the same thing. At depth 2 and beyond the
grandparent is applied twice.

**Maximum nesting depth in the shipped archive is 1**, so the defect is never
exercised. This project composes once, with the immediate parent, and reports
the divergence as an issue whenever a sequence nests deeper. Reproducing the
double application would be reproducing a bug that no shipped data reaches.

### Rotation axis order is not established

The three components, their storage, their fixed-point divisor, and their units
are all confirmed. **The order in which the three per-axis rotations compose is
not**, and neither is the handedness convention. This document does not assert
one, and the reader takes the order as a required argument rather than choosing
silently. It is recorded in [Open items](#open-items).

### `ELSB`

`ELSB` is a real dispatch tag, positioned between `BLK\0` and `ENDB`, whose
consumer is a five-byte function that returns immediately. It is not an
unrecognised tag and it is not a parser artefact: it is dispatched and then does
nothing.

**Zero shipped chunks.** It is described here so that a future reader who finds
the tag in the dispatch does not spend time looking for its effect.

## Identifier namespaces

Instance keys are sixteen bits and are not unique across a scene on their own.
Two chunks manage a rebase:

| Tag | Effect |
| --- | --- |
| `MON\0` | advances a monotonic namespace counter by `0x10000` and installs it as the current rebase |
| `MOFF` | sets the current rebase to `0` |

This table is complete: these are the only two chunks that touch the rebase.

The asymmetry is the whole rule and is easy to get wrong. `MOFF` clears the
**rebase**; it does not rewind the **counter**. A second `MON\0` after a `MOFF`
therefore opens a namespace that has never been used, not a repeat of the first
one. A reader that models `MON\0` as "set rebase to `0x10000`" will produce
colliding keys the moment a resource uses more than one namespace.

What is rebased, and what is not:

| Field | Rebased |
| --- | --- |
| `OBJ\0 +0x08` instance key | yes |
| `OBJ\0 +0x0A` attachment, when it names an instance | yes |
| `OBJ\0 +0x38` geometry resource identifier | **no** |

This table is complete for the fields the rebase can reach.

The rule is validated by effect rather than by a single instruction: without it,
one candidate scene closes with four duplicate instance keys; with it, the
entire archive closes with zero duplicates.

## Corpus results

Counts are over the 18,903 live `OBJ\0` chunks in 390 resources.

Authored node kind at `+0x0C`:

| Authored kind | Placements | Effective kind |
| ---: | ---: | ---: |
| `-1` | 13,692 | 4, clamped |
| `0` | 1,626 | 0 |
| `1` | 266 | 1 |
| `5` | 2,297 | 5 |
| `7` | 1,022 | 7 |

**This table is complete.** Note what it says about the clamp: `-1` is the
single most common authored value, so clamping to 4 is the ordinary case and
must not be treated as an error path. The runtime meaning of each kind is
specified in the scene graph.

Low sixteen bits of the authored flag word at `+0x34`:

| Flags low16 | Placements |
| ---: | ---: |
| `0x000` | 11,659 |
| `0x010` | 8 |
| `0x060` | 28 |
| `0x070` | 4,214 |
| `0x090` | 386 |
| `0x0A0` | 65 |
| `0x0C0` | 259 |
| `0x800` | 2,284 |

**This table is complete.** Every value is either a collision-category nibble or
the placement bit `0x800`, and no value combines the two.

### `0x800` and `attachment == -2` are the same 2,284 records

There are 2,284 placements with `attachment == -2`. There are 2,284 placements
with flag bit `0x800`. There are 2,284 placements with both.

This is an exact biconditional over the whole archive, not a correlation with
exceptions. Bit `0x800` is a redundant authored marker for "this placement is a
block-anchored root", and the two fields carry the same fact in two places.

For a reimplementation the consequence is a choice with a right answer: read the
attachment field, because it carries strictly more information — it also names a
parent instance — and treat a disagreement between the two as a data defect
worth reporting rather than as a case to resolve by precedence. That is what
this project's resolver does.

## One candidate scene

`REC1WLD1`, closed over its includes:

| Property | Value |
| --- | ---: |
| open operations | 8 |
| unresolved references | 0 |
| blocks | 7 |
| blocks nested inside another block | 0 |
| `BLKX` chunks | 6 |
| block-scoped placements | 53 |
| distinct geometry identifiers | 23 |

This table is complete for the properties this document claims about that scene.

Node kinds in that scene, after the clamp: `0` 13, `4` 11, `5` 7, `7` 22 —
complete, and summing to 53.

The placement figure is cross-checked independently of the resolver. Summing the
`OBJ\0` chunk counts of the resources in the closure that contain any —
36 + 3 + 3 + 3 + 3 + 4 + 1 — gives 53 exactly. Two derivations, one from the
grammar and one from raw chunk counting, agree.

## Legacy hazards and their shipped incidence

Every entry here is a defect of the original. **Report them; do not reproduce
them.** Each is given with the measurement that says how much shipped data
depends on it, because a defect no shipped record reaches is a very different
risk from one that fires.

| Hazard | Shipped incidence |
| --- | --- |
| the `OBJ\0` name form at `+0x3A` reads twelve bytes, ten of them past the 60-byte chunk; reachable only when `+0x38 == -1` | **0 of 18,903** |
| block matrices compose with every ancestor's already-composed matrix, applying every ancestor above the parent twice at depth ≥ 2 | max nesting depth **1**; never exercised |
| the model-state slot write is unbounded, and index ≥ 5 lands on the record's attachment field | no resource authors more than five slots; see [model states](bwd-model-states.md) |
| attachment lookup runs before the record registers its own key, so a self- or forward reference logs error `0x2D` and degrades to `-1` | exactly **1** placement |
| `ENDB` decrements the depth and restores the current block but never frees the block-table slot, so 32 slots is a per-load budget | largest scene uses **7** |

This table is complete for the hazards recovered on this path.

The last two deserve a note each. The attachment ordering is not a defect this
project fixes: the lookup ordering is behaviour, and resolving a forward
reference that the original refuses would change which placements have parents.
The resolver keeps the ordering and reports the one case. The block-table budget
is a *load* budget, not a nesting limit — a resource with 33 sequential
top-level blocks exhausts it just as surely as one nested 33 deep.

## Records that are not placement

Three fixed 12-byte chunk families sit close to this one in the dispatch and are
per-actor records, not placements:

| Tag | Position in the stream |
| --- | --- |
| `OBJL` | follows `GP\0\0` |
| `POFO` | precedes `EYEO` |
| `THNG` | sits between `ENDR` and `GP\0\0` |

This table is complete for the families that were checked against block scope.
**None of the three ever appears inside a `BLK\0` scope in the shipped archive.**
They are specified in [BWD model-state records](bwd-model-states.md).

## Reimplementation

`mercs_formats::bwd_scene` provides bounds-checked readers for `BLK\0`, `BLKX`,
`ENDB`, `ELSB`, `OBJ\0`, `REPR`, `ENDR`, `OBJL`, `POFO`, and `THNG`, and a pure
resolver over one ordered chunk sequence.

The resolver is resolver-free in the sense
[the dependency graph](bwd-world-construction.md) uses: the caller supplies the
chunks, and nothing in the module opens a file or consults an archive. It
reproduces the transform accumulator, the block stack, the identifier-rebase
namespaces, and the two scoped instance registries, and it returns placements,
blocks, composed local and world matrices, model-state slots, namespace events,
and an issue list.

**`PlacementSpace` is a statement of what to compose with, and a consumer has to
actually do it.** `mercs_assets::scene::assemble` did not: it looked the named
parent up, confirmed it existed, and then composed against the identity. Every
parented part therefore sat at its own local offset.

The failure mode is worth recording because it survives every obvious check. A
chassis assembled that way still has a Mech-shaped bounding box, a torso above the
legs, feet symmetric about the centre line and all fifteen parts present — while the
toes float halfway up the shins and the arms hang at knee height, because a foot's
translation is authored relative to the lower leg and was never composed through it.
The aggregate looks right and every part is individually in the wrong place. It was
mistaken for missing articulated posing for two sessions.

Composing correctly needs two things beyond reading the field:

- a world matrix for **every** placement, computed before any is bound to geometry.
  A parent may carry no geometry of its own, and a consumer that skips such a
  placement early never computes its matrix and strands the whole limb below it;
- a parent whose own space failed to resolve must propagate that failure to its
  children rather than degrading them to identity. A limb left out reads as a
  missing asset, which is what it is; a limb at its local offset reads as a
  simulation bug.

The composed result puts a Timber Wolf's feet at `y ≈ 1` in a model 1,155 units
tall, so a chassis model **stands on its own origin** and needs no lift to place it
on the ground.

Each placement additionally carries a `PlacementSpace` — the enclosing block, a
named parent instance, or unattached — which is what the rule above resolves to.
It is **not** a caller-selectable option: the composition rule is a recovered
fact, so exposing a choice would be exposing a question that has an answer. A
degraded attachment stays in block space, because the failed lookup degrades it
to "no parent" rather than to "no block".

Two other boundaries are deliberate.

- **The build scale is exposed as a neutral per-axis `i32` triple and is not
  converted, applied, or compared against `1`.** The conversion, the zero guard,
  and the `vertex × scale + bias` composition belong to a model-build layer.
  A record reader that quietly converts would make the anisotropy hazard harder
  to see, not easier.
- **The rotation axis order is a required argument**, following the precedent
  set by the `POLY` integrity variants: where the evidence does not select a
  convention, the caller selects it and the result records which one was used.

**A third boundary is a hazard rather than a decision, and it cost this project a
whole visible fault.** The record's translation and rotation are authored in the
**same frame as the vertices they place**, and this reader emits them in it. A
model-build layer that converts the geometry to another basis and not the
transform has mirrored each part inside its own local frame and then offset it in
the unmirrored one — the two disagree by twice the authored `z` per part when the
conversion negates `z`.

The consumer's job is to conjugate: with `B` the basis change,
`v_out = B · M · v = (B · M · B) · (B · v)`. `mercs_assets::scene` does that.
**Nothing in a bounding box, a part count, a symmetry check or a
feet-reach-the-ground check can see the difference**, because a `z`-only fault
leaves every one of those intact; a Timber Wolf came out with its feet floating
behind its shins while all four passed.

Every hazard above has an issue variant and a synthetic test. Nothing here
enters `mercs-sim`, and no renderer or window state is touched.

## Open items

- The composition order of the three rotation components, and the handedness
  convention of the rotation matrices.
- The per-axis additive bias that shares the build scale's expression has no
  established authoring source; see [POLY model geometry blocks](poly.md).
- The build parameter at `+0x32`, after its `& 0x1FF` mask, has no recovered
  consumer inside this format's boundary.
- The four-byte payload of `OBJL` and `THNG` has no recovered consumer. `POFO`'s
  is two `i16` halves — an instance key and a body location — and it names the node
  a weapon in that location fires from; see
  [BWD model-state records](bwd-model-states.md#pofo-is-a-fire-origin-and-its-payload-is-two-halves).
- Whether the block-table slot is ever freed by a path outside the traced
  loader. Nothing on the traced path frees one.

## Related specifications

- [BWD model-state records](bwd-model-states.md)
- The runtime scene graph
- [BWD compiled object records](bwd-objects.md)
- [BWD world construction and resource dependencies](bwd-world-construction.md)
- [POLY model geometry blocks](poly.md)
- [Environment parameters and the ground plane](environment-parameters.md)
