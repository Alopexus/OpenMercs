# POLY model geometry blocks

Status: **container framing, block header, vertex and face records, the
variable face stride and the integrity accumulator confirmed; the coordinate
scale is now specified as a build-time parameter with a compiled default rather
than as a property of the record; the per-face surface word is decoded and
specified separately; the additive bias's producer, units and sticky lifetime
are confirmed with zero shipped incidence; the block-name suffix is confirmed as
a mesh switch key whose selector is probably dead; two header halfwords keep no
claim; the animated sky channel `0x8C` is now read in full, its rotation angle
is identified as the camera's heading, and measuring that rotation is now the
strongest evidence that the original's backdrop is anchored to the viewer; and
the side of the renderer boundary each clip belongs to is now stated**

This specification is based on static analysis of `mercsw.dll` SHA-256
`0E3D7CCCB004EB7DC9FF8F6E9935AE1A9A71DEE3A69E52DBFD1CF42543662376`
together with a read-only full-corpus scan of `MW2.PRJ` SHA-256
`1F4410C0B80F5AB62BFF64F1919B44E9123D8822365C4E77FD0D10A7FA178985`.
Evidence type is `static` plus full-corpus validation. No original records,
payloads, listings, or decoded geometry are stored in this repository.

## Coordinate units, stated first

**This format carries no scale of its own.** Decoding a `POLY` block yields
integer coordinates and nothing else — no conversion, no divisor, no
fixed-point interpretation lives in the record.

Turning those integers into world coordinates is a separate build step, and it
reads a per-axis scale and a per-axis bias out of a small build-time parameter
block:

```text
world_axis = f32(vertex_axis) * scale_axis + bias_axis
```

The module initialises that block to scale `1.0f`, bit pattern `0x3F800000`, on
all three axes, and bias `0.0f`, and the ordinary non-placed model-build path
re-asserts exactly `1.0, 1.0, 1.0` before invoking the builder. **That is the
sense in which the model-to-world scale is one with zero bias: it is the default
the ordinary path installs, not a property of the record.**

The practical statement therefore has a condition attached, and the condition is
the whole point:

> A `POLY` coordinate is a world unit **whenever the default is in force**.

It stops being one when a placement installs different values, which is an
authored case rather than a decode error. 1,092 of the archive's 18,903
placements do exactly that, 555 of them anisotropically; see
[BWD block placement](bwd-scene-placement.md) for the distribution and for the
authored record that supplies the scale.

Three properties of the scale matter to anyone reimplementing this format, and
each was read directly rather than inferred:

- **It is purely a vertex-space operation.** Each of the three globals has
  exactly one reader in the module — a single multiply in the vertex loop —
  confirmed both by reference closure and by a whole-image byte-pattern scan
  that found no data table containing any of the three addresses. The scale is
  baked into the built model's vertex array and **touches no matrix**.
- **It is a vector, not a scalar.** Applying it in both the vertex data and a
  placement transform squares it; applying it in neither renders an
  anisotropically scaled object at unscaled proportions, which reads as a
  geometry decode bug and is not one. Apply it in exactly one place.
- **Its zero guard never fires on shipped data.** A component is forced to
  `1.0f` when its magnitude is strictly below `1e-7`; equality passes through
  unchanged. The source is an integer load, so only exactly zero could trigger
  it, and no shipped record has a zero component.

The additive bias shares that expression, has a compiled default of `0.0`, and
now has a **known producer**. It is authored by a `PLGO` chunk; see
[The additive bias and its producer](#the-additive-bias-and-its-producer) below.
The section matters more than its zero shipped incidence suggests, because the
bias behaves differently from the scale in a way that changes what a
reimplementation must reset and when.

### The additive bias and its producer

Confidence `confirmed` for the record, the conversion, the reset and the sticky
lifetime; `confirmed` for the zero incidence, whose search boundary is stated
below. Evidence `static` plus a full-corpus scan.

The bias was expected to be a firm negative — an arithmetic term with no
authoring source. It is not. Its producer is a `PLGO` chunk under the BWD
container grammar:

| Chunk offset | Type | Meaning |
| ---: | --- | --- |
| `+0x00` | `char[4]` | `PLGO` |
| `+0x04` | `u32` | complete chunk size |
| `+0x08` | `i32` | bias, axis 0 |
| `+0x0C` | `i32` | bias, axis 1 |
| `+0x10` | `i32` | bias, axis 2 |

This table is complete for the fields the consumer reads.

Each component is converted by exactly `2⁻¹⁶`, so the bias is authored as
**`16.16` fixed-point world units**, axis-paired with the build scale that
shares its expression. The format therefore knows how to express fixed point and
declines to for the scale, which is the same asymmetry
[BWD block placement](bwd-scene-placement.md) records between its rotation and
its build scale.

#### Its lifetime is different from the scale's, and that is the hazard

This is the part that matters, and it is not symmetrical with the scale:

| Property | Build scale | Additive bias |
| --- | --- | --- |
| compiled default | `1.0` per axis | `0.0` per axis |
| reset at the head of every world load | yes | yes |
| re-asserted before each ordinary model build | **yes** | **no** |
| effect of one authored record | that build only | every later build in the load |

This table is complete for the two parameters' lifetimes.

The scale is re-asserted per build, so a stale value cannot survive into the
next model. The bias is not. Nothing between two model builds resets it, so a
single `PLGO` **displaces every model built after it until the next world load**.
A reimplementation that models the bias as a per-build parameter, by analogy
with the scale, will not reproduce that; and because the reset happens at load
head, the defect would be invisible in any test that builds one model.

#### Zero shipped incidence, with its search boundary

| Measurement | `PLGO` chunks |
| --- | ---: |
| directory-driven walk of all 2,569 `BWD` resources | **0** |
| byte-pattern scan of the whole 51,841,737-byte archive, deleted space included | **0** |

This table is complete, and the zero is stated as a row rather than as an
omission because a zero count is a result.

The two rows are deliberately different methods with different blind spots. The
first sees only what the directory enumerates; the second sees free and deleted
space as well, which is where
[the PRJ archive](prj.md) records that superseded authored content survives.
Neither finds one.

The tag is nonetheless real. It appears in the shell's chunk-emitter table, so
the authoring language can produce it and the simulation dispatcher recognises
it; see [BWD world construction](bwd-world-construction.md), which lists it
among the dispatch tags with zero shipped chunks. What is established is that
**no shipped world uses it**, not that it cannot exist.

### The `105.49` constant belongs to a different quantity

The `105.49` constant in [Primary Mech movement](../behavior/mech-movement.md)
is a rate scale applied to a *different* serialized quantity, the MEK movement
integer. It has nothing to do with this format and must never be applied to a
vertex. Conflating the two is the obvious mistake here, which is why it is
stated before the layout rather than in a footnote.

## Container

A `POLY` resource is a packed sequence of one or more geometry blocks. There is
no count, no directory, and no terminator record. The walk ends when the cursor
reaches the bounded resource content length, so **zero residual is the loader's
own termination condition** rather than an assumption a reimplementation adds.

Blocks are advanced by:

```text
next = current + 0x20 + vertex_count * 16 + sum(face strides)
```

A resource with zero content bytes contains zero blocks. That is a valid
outcome; see the corpus results.

## Block header

| Offset | Width | Working name | Meaning |
| ---: | ---: | --- | --- |
| `+0x00` | 4 | `magic` | the four-byte tag `WTBO` |
| `+0x04` | `u32` | `integrity_word` | compared against a computed accumulator; a mismatch aborts the original's load |
| `+0x08` | 16 | `scrambled_name` | negated name field, see below |
| `+0x18` | `i16` | `vertex_count` | sign-extended, then shifted left four to size the vertex array |
| `+0x1A` | `i16` | `face_count` | face-array loop bound |
| `+0x1C` | `u16` | `block_flags` | see below |
| `+0x1E` | `u16` | `block_word_1e` | zero in every shipped block; no recovered consumer |

The name field is stored negated. Each of the sixteen bytes is two's-complement
negated **when the first byte exceeds `0x80`**. The comparison is strict: a
leading byte of exactly `0x80` leaves the field untouched. A reimplementation
that uses `>=` will mis-decode any such field, so the boundary has its own test.

## Vertex record

Sixteen bytes:

| Offset | Type | Working name |
| ---: | --- | --- |
| `+0x00` | `i32` | `x` |
| `+0x04` | `i32` | `y` |
| `+0x08` | `i32` | `z` |
| `+0x0C` | `i16` | `word_0c` |
| `+0x0E` | `i16` | `word_0e` |

The two trailing halfwords are sign-extended by the original but are never
negative in shipped data, where they span 0 through 18,900. Nothing observed so
far discriminates between the candidate meanings, so they keep positional names.

## Face record and its variable stride

A face record begins with two halfwords:

| Offset | Type | Working name |
| ---: | --- | --- |
| `+0x00` | `u16` | `surface_word` |
| `+0x02` | `u16` | `index_count` |
| `+0x04` | `u16[]` | index slots |

The stride is **12 bytes when `index_count` is below 5 and 18 bytes otherwise**.
The original computes it as `(((n < 5) - 1) & 6) + 12`, which is the same
two-valued function written branchlessly.

The consequence is the part a reimplementation gets wrong. The number of index
slots the record *stores* follows the stride, not the declared count:

| Stride | Index slots stored | Declared counts that select it |
| ---: | ---: | --- |
| 12 | 4 | 0 through 4 |
| 18 | 7 | 5 and above |

A 12-byte record always carries four slots and an 18-byte record always carries
seven, **regardless of the declared count**. A three-index face therefore has a
fourth slot present in the file, and a five-index face has two slots beyond its
declared count. Those extra slots are not padding to be discarded, because the
integrity accumulator can read them; see the next section.

## The integrity accumulator

The stored word at `+0x04` is reproduced by folding the block's serialized
contents. All arithmetic wraps at 32 bits.

```text
fold(a):  s = (a < 0) ? -1 : 0
          t = abs(a) & 0xFFFFF
          return (t ^ s) - s          # sign-magnitude fold to 20 bits

acc = 0
after each vertex: acc = fold(acc + x + y + z + word_0c + word_0e)
after each face:   acc = fold(acc + sum(index slots read) + surface_word + index_count)
```

The fold keeps the magnitude in twenty bits while preserving the sign, so the
accumulator is a signed sign-magnitude quantity rather than a plain masked sum.

### Two variants, both of which matter

The only difference between the two recovered variants is which index slots a
face contributes:

| Variant | Narrow face | Wide face |
| --- | --- | --- |
| all-slot | all four slots | all seven slots |
| shipped-loader | all four slots | only `index_count` slots |

They agree unless a wide face has nonzero data in slots past its declared
count. Over the 11,709 blocks that parse:

| Variant | Blocks reproducing the stored word | Blocks failing |
| --- | ---: | ---: |
| all-slot | 11,706 | 3 |
| shipped-loader | 11,698 | 11 |

The eight-block difference is real. Those eight blocks carry a word the
authoring tool produced by summing every slot, and the shipped loader would
refuse them.

**A verifier must therefore be opt-in with both variants selectable, and must
never be an implicit rejection.** A reader that always applies the
shipped-loader variant rejects eight blocks the archive contains; a reader that
always applies the all-slot variant accepts blocks the original refused. Neither
is a safe default, so this project has no default: the caller either asks for a
variant or asks for both results.

## Block flags at `+0x1C`

| Bit | Blocks | Effect |
| ---: | ---: | --- |
| `0x2000` | 2,003 | withholds the final vertex from geometry |
| `0x1000` | 1,681 | enables the name-suffix rule |

Bit `0x2000` does not shrink the array or drop a vertex. The final vertex is
read as part of the vertex array, contributes to the integrity accumulator like
any other vertex, and is then used as the position of a separately allocated
linkage object attached to the model rather than as a geometry vertex. A reader
must surface it separately: silently dropping it loses an authored position, and
silently keeping it inserts a vertex the original never rendered.

**The linkage object is the part's own node**, read 2026-09-18: with `0x2000`
set the model builder (`0x1007449D`–`0x100745D2`) allocates a child node
under the placement's, sets its local translation to the withheld vertex
(`0x1007452A`–`0x10074554`), hangs the block's model on it, and gives every
part after the first the category `0x50`. The part's geometry is authored
about that node. Only wrecks author parts — 401 `SC`, `TC` and `VC`
resources, every part with a non-zero linkage — and a reader that drops the
vertex draws every part of a wreck stacked at the model's origin, as this
project did until then. `mercs_assets::mesh::MeshBlock::linkage`.

Bit `0x1000` enables a rule that splits the unscrambled name at its first
underscore and converts the remainder. What that number is for is specified in
[the block-name suffix](#the-block-name-suffix-is-a-mesh-switch-key) below.

The flag word masked with `0xCFFF` selects a mode. Only masked values 1 and 2
select one; masked 0 and 3, and any other masked value, clear both mode globals.
The selected modes have no recovered consumer inside this format's boundary, so
they are exposed as neutral selectors.

### The two bits are one sub-field, and the gate is a latch

Confidence `confirmed`, evidence `static`, independently reproduced by the
coordinator.

The table above reads as two independent switches and they are not. The pair is
its own sub-field, and the way the suffix rule is enabled is **not** a test of
two bits at the point where the name is parsed.

The loader does this, in this order:

| Step | Condition | Effect |
| ---: | --- | --- |
| 1 | `0x2000` clear **and** `0x1000` set | sets a module-level flag global |
| 2 | `0x2000` set | takes the other arm entirely and sets a *different* global |
| 3 | the first global is non-zero | searches the block name for an underscore and converts the remainder |

This table is complete for the enabling path.

So the enabling combination is `0x1000` **set** with `0x2000` **clear**, and the
shape is a **latch**: the bit pair writes a global at one point in the load, and
the suffix parse consults that global afterwards. The two are neither adjacent
nor per-name.

That matters to a reimplementation more than the bit values do. A reader that
models the gate as a nested test at the parse site gets the same answer for a
single block and a different one for a sequence, because a latch carries a
decision forward and a nested test does not. This project's reader models
neither: it exposes the split whenever `0x1000` is set and leaves the latch to a
build layer, because the chain the latch feeds is runtime state.

Step 2 is worth its own note. `0x2000` does not merely fail to enable the suffix
rule — it selects a different arm and writes a different global. The two bits are
alternatives within one field rather than a flag and its absence.

The corroboration is in the same function. The two further mode comparisons mask
the flag word with `0xCFFF` before comparing, which clears precisely `0x1000`
and `0x2000`. That other selector deliberately excludes this pair, which is what
one would expect if the pair is a sub-field of its own and not two loose flags.

## The block-name suffix is a mesh switch key

Confidence `confirmed` for the split, the conversion, the chain and its
ordering; `probable` for the claim that no shipped path ever switches, with the
search boundary stated below. Evidence `static` plus a full-corpus measurement
recorded in
model identification.

Once the latch described in
[the two bits](#the-two-bits-are-one-sub-field-and-the-gate-is-a-latch) is set,
the loader splits the unscrambled name at its **first** underscore and, when the
remainder begins with a digit, converts it to an `f32`. That float is a
**threshold key**. The block is inserted into a singly-linked chain of
alternative meshes hanging off a single scene node, and the chain is kept in
ascending key order.

So the suffix is a numeric switch key over alternative meshes on one node. That
is level of detail *in shape*, per node — and it is a **different mechanism**
from the resource-level level of detail selected by symbol name, which is
specified in the model-identification document above. The two are easy to merge
and must not be: one switches between blocks inside a resource, the other
between resources.

### Why the value is not called a distance

Three separate reasons, and each is sufficient on its own.

| Reason | Detail |
| --- | --- |
| no consumer compares it to anything | the three selector functions that would perform the switch have **zero references** in the simulation module and are not exported |
| the ordering is latent-inverted | the selector returns the first chain entry at or below the value, while the chain is built ascending; the two do not agree |
| the corpus contains a population of all-zero suffixes | 90 resources carry `(0, 0, 0, 0, 0)` and 30 carry nine zeros, which is not a distance series |

This table is complete for the reasons considered.

The project's name for the value is **`chain_threshold`**. `lod_distance` is
specifically rejected: it would promote a unit and a comparand out of a number
in a name, which is exactly the inference the research protocol forbids.

### The selector is dead, and the search boundary is narrow

**Corrected 2026-09-05: the selector is live, and it is the model draw
itself.** `0x10055950(node, depth)` — the function every frame pass draws
a node through — walks the chain at `node+0x1C` at `0x10055993`–`0x100559EC`:
a first entry with a zero key is taken outright; otherwise the walk advances
while `[view+0xB8] × key ≤ depth` and takes the last entry it passed, so the
chosen mesh is the one with the largest key at or below `depth / K`, with
`K = halfwidth_px × fov_factor / (detail × 160)` (`0x1006AA1F`–`0x1006AA86`;
2.0 at 640 wide, the default field and detail 1). A chain `(1, 35000)`
switches at 70,000 units of depth, `(1, 75000)` at 150,000. The ascending
key order and the "first at or below the value" selection agree once the
comparison is read as `K × key ≤ depth`; the inversion recorded below was
an artefact of reading the three unreferenced helpers rather than the draw.
See the frame's reach, *The
far pass's level of detail*. The paragraphs below are kept as the earlier
reading.

Nothing in a shipped path ever switches. Selection rests on the first entry of
the chain, permanently.

The claim is `probable` rather than `confirmed` because of what the search
covered:

| Covered | Not covered |
| --- | --- |
| reference closure within the simulation module | the renderer plugin DLLs |
| that module's export table | |

This table is complete for the search boundary.

The renderer plugins are the named next discriminator. A plugin resolving one of
the three selectors by name would raise the claim to a firm negative or refute
it outright, and until that is checked the module-local result cannot be
promoted.

The latent inversion is unobservable for the same reason — an inverted selector
that is never called produces no wrong output — and it is a further reason not
to read a distance into the number. A mechanism whose ordering does not agree
with its selector has not been proven to work in the direction its shape
suggests.

### What a reader that concatenates the chain draws, measured 2026-09-12

The correction above says the selector is the model draw and takes **one** chain
entry. The cost of not reproducing that is worth stating in numbers, because the
fault it produces reads as the opposite of what it is.

| Measurement | Count |
| --- | ---: |
| `POLY` resources that parse | 9,153 |
| with more than one chain entry | **685** |
| chain lengths | 414 of two, 269 of three, one of four, one of eight |
| faces in every block | 198,078 |
| faces past the first chain entry | **23,078** |

Every shipped chain keys its nearest entry at `1`. So a reader that concatenates
a chain draws each model **together with the coarser models that are meant to
replace it**, superimposed and slightly differently shaped. It does not look like
a level-of-detail fault. It looks like extra structure: this project drew the
compound of `rec1scn1` with what appeared to be rubble heaped against the inside
of its fence, and the project owner reported it from a flight as scenery in the
wrong place. Nine wall sections each carried their own 47,500-key alternative,
and each Mech bay carried two.

**The two arms of the bit pair are what separates an alternative from a part**,
and both appear in one compound. `S_AFENCJ`, the standing fence, has two blocks
both flagged `0x1002` — alternatives, one drawn. `SCEFENCJ`, its wreck, has six
blocks all flagged `0x2002` — parts, all drawn. A reader that treats the blocks of
a resource uniformly gets one of the two wrong whichever way it chooses.

## Corpus results

The PRJ `POLY` group holds 10,703 index slots, 9,155 named symbols, and
7,235,742 bytes of bounded resource content.

**9,145 resources parse with zero residual and every block's accumulator
matching**, covering 11,706 blocks, 278,079 vertices, and 198,077 faces.

The ten exceptions are each characterised rather than lumped together:

| Count | Exception |
| ---: | --- |
| 7 | zero content bytes; an envelope with no blocks |
| 1 | a directory entry that does not point at a resource envelope: a broken entry, not a format variant |
| 1 | a three-block resource whose blocks all fail both accumulator variants and which contains a count field of 229 that overruns its block |
| 1 | a single-vertex placeholder whose stored word matches under neither variant |

Declared index counts across the corpus:

| Declared count | Faces |
| ---: | ---: |
| 3 | 123,729 |
| 4 | 69,096 |
| 5 | 2,231 |
| 6 | 2,187 |
| 7 | 819 |
| 2 | 10 |
| 1 | 5 |
| 229 | 1 |

**There is no observed value between 8 and 228.** The gap is why the 229 is
classified as corruption in a single resource rather than as an unexplored
authored range.

## The image seam

No `POLY` record contains a name, resource identifier, or string that reaches
any image group. The only surface reference in the format is the per-face
`u16 surface_word`, which takes 713 distinct values across the corpus.

### Three bases exist, and two of them are published here

A later reimplementation reproduced the **strict** face total exactly and then
appeared to contradict the lenient one. It did not; it had introduced a third
basis without noticing, and the distinction is worth stating so that the next
reader does not repeat the mistake.

| Basis | Blocks | Vertices | Faces |
| --- | ---: | ---: | ---: |
| Permissive walk, counting a partially-read block | 11,710 | 278,144 | **198,157** |
| Streaming walk, discarding a block that fails mid-face | 11,709 | 276,128 | 198,136 |
| Strict: only resources that parse with zero residual | 11,707 | 276,080 | **198,078** |

The two bold figures are the ones this document publishes. The middle row is
neither, and a reader that walks blocks as a stream and drops the failing one
lands on it naturally.

The difference between the first two rows is a single block whose face array
runs past the end of its resource. A permissive walk counts that block together
with the faces it managed to read; a streaming walk discards it whole. **Neither
is wrong, and the original does neither** — it aborts the entire resource, which
is the strict row.

A reimplementation should therefore quote the strict figures, and any comparison
against the other two must say which walk produced them.

**The 713 and 198,157 figures are lenient counts.** They include 79 faces read
from `SCBSTEAL` before its third block fails to parse — bytes the original's
loader never reaches, because a failed block aborts the load. Counting only
resources that parse cleanly with zero residual gives **198,078 faces and 709
distinct surface words**; the difference falls entirely in classes `0x0000`,
`0x1000` and `0x4000`. Both conventions are defensible and neither invalidates
any claim below, but a reimplementation must state which it uses. The strict
figures are what an independently written reader reproduces, because a reader
that honours the abort never sees the other 79.

This section previously left the word's meaning deliberately unclaimed. **It is
now claimed**, and the binding is specified in
[the POLY per-face surface word](poly-surface-word.md). The result in one
sentence: the word is a packed bit-field whose high nibble selects a dispatch
arm, and for a textured arm the low byte plus `0x100` indexes a 512-entry runtime
texture channel table.

Three points belong here because they touch this format's own claims:

- The seam is **arithmetic, not nominal**. The absence of a name or identifier in
  the record is not an incomplete format; naming was never how a face reaches an
  image.
- Bit `0x8000` was described here as selecting a runtime indirection path. That
  reading is superseded. At load time the substitution it gates is dead — the
  substitution table's only writer has zero call sites — and at draw time the bit
  is simply the top bit of the class nibble. It remains set in **zero** of the
  198,157 shipped faces.
- The 713 distinct values partition exactly into eight classes, all of them at or
  below `0x7000`. The decomposition table is in the linked specification and its
  totals are these totals.

This reader still exposes the stored word without interpreting it. Decoding is
offered as a separate view type, `SurfaceWord`, which performs bit extraction
only; parsing never consults it, and nothing here resolves a channel to an
image.

## Reimplementation

`mercs_formats::poly` provides a block iterator with checked bounds, typed
vertex and face views, and retained unknown words.

- Every count is validated against the remaining bytes before anything is
  allocated, and size arithmetic uses checked multiplication and addition.
  A negative declared count is rejected outright.
- The face array is appended one validated record at a time, so an untrusted
  face count never sizes a reservation. A declared index count larger than the
  slots the record stores, the archive's single 229, is reported through
  `PolyFace::declared_count_exceeds_slots` rather than allocated or rejected.
- Integrity verification is opt-in. `PolyBlock::computed_integrity` takes an
  `IntegrityVariant`; `PolyBlock::integrity_report` returns both results next to
  the stored word. Parsing never consults either one, so a block that fails both
  is still readable.
- A withheld linkage vertex appears as `PolyBlock::linkage_vertex` and is absent
  from `PolyBlock::vertices`, while `declared_vertex_count` retains the stored
  figure. The accumulator still folds it.
- The name is exposed unscrambled, with a flag recording whether the negation
  rule fired, and the suffix split is available only when bit `0x1000` is set.
  The converted value is `NameSuffix::chain_threshold`, an `Option<f32>` that is
  `None` when the remainder does not begin with a digit, which is the loader's
  own gate. The reader does not model the chain, its ordering, or the flag-bit
  latch: a linked list of alternative meshes is runtime state, the latch is a
  module-level global written at one point in the load and read at another.
  Exposing the split on `0x1000` alone is the record-level answer; reproducing
  the latch belongs to a build layer that has somewhere to keep it.

  **The build layer now does it.** `mercs_assets::mesh::MeshBlock` carries the
  key as `chain_threshold`, `None` for a block that is a part rather than an
  alternative; `Mesh::chain_entry_for(scaled_depth)` answers with the entry the
  draw would take — the largest key at or below the depth, and the nearest entry
  when none qualifies, so the chain is never empty-handed; and
  `Mesh::drawn_blocks` yields every part plus that one alternative.
  `mercs_assets::scene::assemble` builds a world through it at depth zero.

  **Selecting per frame is the remaining half.** A world is assembled once and
  drawn from everywhere, so there is no one depth to assemble at. Depth zero is
  right for the near field and the maps measured never reach the switch: the
  frame's own scale is `K = halfwidth_px / (detail × 160) × fov_factor`, which at
  the client's widths puts the smallest shipped second key of 13,000 at 39,000
  units of depth or further, against a fog that ends at 50,000. The renderer
  already carries a depth per body for its cull and is where the switch belongs.
- The surface word is retained raw and is additionally readable through
  `PolyFace::surface`, a `SurfaceWord` view of masks and shifts described in
  [its own specification](poly-surface-word.md). Parsing never consults it.

The bias producer is read separately, because it is a BWD chunk rather than part
of this format. `mercs_formats::bwd::parse_build_bias` returns three neutral
`i32` in stored order and `mercs_formats::bwd::build_bias_world_units` applies
the `2⁻¹⁶` conversion as a pure function. The conversion is kept out of the
reader for the same reason the build scale's is: converting inside a record
reader hides which layer owns the arithmetic.

Two properties of that reader follow from the zero incidence rather than from a
preference. Its length check is a **minimum**, not the exact check every shipped
chunk family gets, because no measurement can supply a fixed size for a chunk no
resource authors. And its collector returns an empty vector for every shipped
resource, which a test asserts, so that the zero result is pinned rather than
assumed.

Tests are synthetic fixtures written from this specification. None of them loads
an original file, and no decoded geometry is stored in the repository.

## Open items

- ~~The two trailing vertex halfwords have no recovered consumer. **They are not
  texture coordinates.**~~ **Withdrawn. They are texture coordinates**, and the
  consumer is recovered end to end — see
  [the trailing halfwords are texel coordinates](#the-trailing-halfwords-are-texel-coordinates).
  The refutation below is kept because the way it failed is worth carrying: it
  tested whether a value **fits inside** its image, which presumes the sampler
  clamps. The engine divides by the image dimension and lets the device wrap, so
  18,900 against a 64-texel image is three hundred tiles rather than an
  out-of-range coordinate. Every measurement in it is correct and the predicate
  was wrong.

  The original text follows.

  That reading was the obvious candidate, since they are
  the only unexplained per-vertex quantity and the face record carries no
  coordinates of its own, and it has been tested and refuted:

  | Measurement | Value |
  | --- | ---: |
  | halfwords sampled across the group | 556,288 |
  | maximum value | 18,900 |
  | maximum `CEL` class B image dimension | 128 |
  | ratio | **147.7x** |
  | halfwords exceeding 128 | 167,387 (30.1%) |

  Resolving each face to the image it actually reaches, 83.9 percent of faces
  have at least one corner outside that image's dimensions. A fixed-point
  reading fails as well: a radix large enough to bring 18,900 into range
  collapses the median of 126 to under a hundredth, sampling a single texel per
  face. Correlation between image dimension and halfword magnitude is 0.28.

  The values are genuine per-vertex data — only 0.8 percent of faces carry three
  identical corners — so they mean something. They do not mean texel
  coordinates for the images their faces resolve to.

  One model, `AT2_FULL`, is a seductive counter-example: maximum halfwords of
  63 against a 64x64 image with every face in range, producing structured
  banding rather than noise. It sits in the 10 percent tail rather than being
  representative, and sampling any coherent image through a smooth affine map
  produces structure, so it is recorded as suggestive and refuted rather than as
  a result.

  > **That counter-example was the answer, and dismissing it was the mistake.**
  > `63` is `64 - 1`, and the recovered normalisation for an image whose mode
  > word is zero is exactly `value / (dimension - 1)`. A maximum halfword of 63
  > against a 64x64 image is a model whose texture spans the image precisely
  > once. It read as a tail case only because the majority of models tile, and
  > tiling is what the surrounding measurements were counting as failures.
- `block_word_1e` is zero in every shipped block, so its meaning is untestable
  against shipped data.
- Whether any renderer plugin references one of the three chain selectors. This
  is the discriminator that would settle the dead-selector claim; see
  [the block-name suffix](#the-block-name-suffix-is-a-mesh-switch-key).
- The surface word's remaining unknowns are listed in
  [its own specification](poly-surface-word.md) rather than here.
- The mode selected by masked flag values 1 and 2 is observed at the flag word
  but its consumer is outside this format's boundary.

## The trailing halfwords are texel coordinates

Status: **the chain is confirmed instruction by instruction from the archive
record to the renderer submission; the device addressing mode is no longer
assumed — all three plugins wrap on the modes that carry model geometry, read
out of the plugins themselves**

`word_0c` and `word_0e` of the 16-byte vertex record are the vertex's **texel
coordinates in the bound image**, carried unchanged through the runtime and
normalised at submission time by that image's dimensions.

### The chain

Every step below was disassembled and re-checked against `mercsw.dll`, SHA-256
`0E3D7CCC...62376`, at preferred base `0x10000000`.

```text
POLY vertex +0x0C (i16)  ->  movsx, fild                    0x10074190, 0x100741A0
POLY vertex +0x0E (i16)  ->  movsx, fild                    0x100741B9, 0x100741C3
                             call 0x1000395E(model, x, y, z, u, v)   0x1007421E
runtime model vertex, stride 0x58   +0x18 = u, +0x1C = v    0x100039C7, 0x100039D0
projected vertex, 0x30 bytes        +0x14 = u, +0x18 = v    0x1005669F, 0x100566AB
render record, stride 0x24          +0x1C = u, +0x20 = v    0x10056522, 0x1005652E
```

**The load-bearing detail is at the loader.** `0x1007421E` pushes six arguments,
and `x`, `y` and `z` are each scaled by a build constant and biased by a build
offset — `0x100A1178/7C/80` and `0x100B19BC/C0/C4` — on the three `fmul`/`fadd`
pairs immediately above the call. **`u` and `v` are pushed raw.** They are the
only two of the six that no build transform touches, which is what a texel
coordinate looks like and what a geometric quantity does not.

Two further properties corroborate it without relying on that chain:

- **the clippers interpolate them.** `0x100566FD` lerps the projected `+0x14`
  and `+0x18` at `0x100568BB`/`0x100568C4`, and the model-space clippers do the
  same at `0x100540F4`/`0x10054127` and `0x100546BA`/`0x100546ED`. A clipper
  interpolates per-vertex **attributes**; it has no reason to interpolate an
  index, a flag or a count;
- **nothing else writes them** between construction and submission except those
  lerps. The projection at `0x10056B0E` fills the integer screen X and Y at
  `+0x0C`/`+0x10` and leaves the pair alone.

### The normalisation, and it has two paths

`0x10001081` rewrites the array in place before handing it to the plugin. The
image's **mode word** — the `CEL` mode carried in the texture-channel table entry
at `+0x14` — selects which:

```text
channel = (surface_word & 0xFF) + 0x100        /* the documented bias, 0x10001124 */
mode, w, h = channel_table_lookup(channel)     /* 0x1000219E */

if mode != 0:                                  /* path A */
    vmin = min(v) over the face's vertices     /* seeded 1.0e9, 0x100011B7 */
    u = u / w                                  /* 0x100011EE, fdivr */
    v = (v - vmin) / h                         /* 0x100011FD, 0x10001200 */
else:                                          /* path B */
    u = u / (w - 1.0)                          /* 0x1000124F, 0x10001258 */
    v = v / (h - 1.0)                          /* 0x10001264, 0x1000126D */

rhw = view->[0x94] / depth
```

`0x1008700C` is `1.0`. Both `fdivr` forms were read as reverse divides — the
dividend is the memory operand — and both were re-checked from a resync that
sweeps cleanly through the anchor.

Three things about this are easy to get wrong and each changes the picture:

- **path A divides by the dimension, path B by the dimension minus one.** Not a
  transcription slip; they are different instruction sequences in different
  branches;
- **path A rebases V and leaves U alone.** Each polygon's minimum V is pinned to
  zero for a mode-nonzero image while U keeps its absolute value. **Why is not
  established.** It is a real behavioural difference between the two texture
  classes, and an implementation that ignores it misplaces every alpha-keyed
  decal;
- **the rebasing is per polygon, at draw time, and *which* clip it follows is
  the load-bearing half.** `vmin` is computed over the vertex run being
  submitted and stored nowhere, so it must be applied after clipping produces
  the final run and not to the source geometry. But the engine does not own all
  of the clipping: it projects, clips in depth, normalises, and hands the plugin
  **screen-space pixels**, and the plugin then runs its own four-plane
  Sutherland–Hodgman clip against a screen rectangle. So the depth clip is
  upstream of `vmin` and the rectangle clip is downstream of it. Collapse the
  two and a face's texture origin starts depending on where the frame's edges
  cut it. See [the render vertex record](render-vertex.md), *Coordinate space*
  and *Clipping*.

The sky's own submitter, `0x100019C1` from `0x1005521B`, builds vertices with
authored already-normalised coordinates and does no normalisation at all. The
skydome resource in a mission's closure is a different thing and does go through
the chain above — see the next section, which is about the one channel that
escapes the mode word.

### The animated sky channel, `0x8C`

Confidence `confirmed`, evidence `static`, read instruction by instruction at
`0x100010C9`–`0x100012ED` and `0x10001000`–`0x10001057`.

**The mode word does not decide this channel's path; the channel does.** Before
the `+0x100` bias is applied, `0x100010C9` compares the channel argument against
`0x8C` and a match sets a local flag. The flag does three things, and the first
of them overrides the selector this document has just specified:

```text
if channel == 0x8C:                       /* before the bias, 0x100010C9 */
    sky   = 1
    theta = -view->[0x0C] * pi / 180      /* pi at 0x10087004, 180 at 0x10087008 */
    c, s  = cos(theta), sin(theta)        /* 0x100865D6, 0x100865D0 */
channel += 0x100

if mode > 0 and not sky:                  /* 0x1000117F gates the whole loop */
    ...path A, with the polygon minimum...
else:                                     /* path B, and the sky is always here */
    u = u / (w - 1)
    v = v / (h - 1)
    if sky:
        u += scroll_u                     /* 0x100B009C */
        v += scroll_v                     /* 0x100B00A0 */
        if display_state != 2:            /* 0x1009E92C */
            rotate(u, v) about (0.5, 0.5) by (c, s)
```

0. **"Sky" is the channel and nothing else, and the sky is not the only thing
   that names it.** The flag every line below calls *sky* is set by
   `channel == 0x8C` at the head of `0x10001081`, before the `+0x100` bias.
   A `skydome`'s cloud sheet names it — and so does **every Mech's
   windscreen**: 284 `WINSH` faces across 63 of the 65 chassis, all class 5,
   all on `0x8C`, and no other part of any chassis on either. So a canopy is
   texture-mapped with the cloud sheet, scrolled and turned by the camera,
   which is what makes it read as glass. See
   [the cockpit](../behavior/cockpit.md), *What makes a Mech's windscreen
   glass*, and `corpus_cockpit`'s
   `the_windscreen_is_the_animated_sky_channel`.
1. **Path A is skipped outright.** `0x1000117F` tests the flag beside the mode
   test at `0x10001175`, so a sky face takes path B *whatever its image says*.
   This matters because the shipped data disagrees with itself here: every
   `skydome`'s cloud sheet names channel `0x8C` and binds a **mode 3** image, so
   an implementation that reads the mode word alone rebases V on the polygon
   minimum of a face that is always clipped, and the sky's texture then slides
   as the camera moves. See [the rasteriser's own note](../../crates/mercs-render/src/texture.rs).
2. **A scroll offset is added to both coordinates.** The accumulator is at the
   top of the per-frame driver, `0x100555CD`–`0x10055647`:
   `scroll += frame_delta_ticks * rate`, then `scroll -= 1.0` while it exceeds
   `1.0` — so the offsets live in normalised texture space and wrap at one. The
   two rates are `0x100B0094`/`0x100B0098`, **parsed out of `SKYGND.PAR`** at
   `0x100539E9`/`0x100539EE` and then divided by `181.0` at `0x1008822C`. That
   divisor is a per-second-to-per-tick conversion and it is **181, not the 182
   the clock runs at**; it must not be tidied.
3. **The pair is rotated about `(0.5, 0.5)`.** `0x10001000` takes `(cos, sin,
   &u, &v, scale)` and computes the ordinary rotation about `scale * 0.5`, with
   `0.5` at `0x10087000` and the call site passing `1.0`. The angle is the view
   record's `+0x0C` **in degrees**, negated. The rotation is skipped when
   `0x1009E92C` holds `2`; that global is statically `1`, is written `1` or `2`
   from two places each, and its meaning is not recovered.

The three are separable. **All three are reproduced on a Mech's windscreen
since 2026-09-12; on the backdrop the first two are and the third is
deliberately not**, because this project's dome is world-anchored where the
original's appears to be viewer-anchored. See
[the remaining unknowns](#the-animated-sky-channels-remaining-unknowns) and
[what the rotation measures out at](#the-rotation-is-evidence-that-the-backdrop-is-anchored-to-the-viewer).

#### `view->[0x0C]` is the camera's heading

Confidence `confirmed`, evidence `static`, and this closes the item this section
carried. The chain is four functions:

| Address | What it does |
| --- | --- |
| `0x10022BC5` | calls `0x10023D89` with six out-pointers and writes them into the view record |
| `0x10023D89` | forwards all six to `0x100235E1`, then adds the glance's two eased offsets, yaw and pitch (not a shake; [external-camera.md](../behavior/external-camera.md), *Mode 0: the glance*) |
| `0x100235E1` | fills the rotation triple from the camera's subject object (`[0x100A6E50]`, an object-table entry) at `+0x5C`, `+0x60`, `+0x64`; when the subject carries an aim node at `+0x44` — the `EYEO` marker's — the **position** triple is that node's world origin and the rotation is overwritten with the node's world angles (see [`EYEO`](bwd-model-states.md#eyeo-is-the-aim-node-where-the-pilot-sits-and-where-the-guns-point)); with no node the position is the subject's `+0x50/+0x54/+0x58` |
| `0x1003232A` | extracts three Euler angles in degrees from a 3×3 matrix at `object+0x3C` |

The out-pointer that reaches `+0x0C` is the extractor's **second** output, and
the extractor computes it as

```text
atan2(m[+0x08], m[+0x20]) * 180 / pi        /* 0x10032424 */
```

which is `atan2` of the forward vector's `x` over its `z`. **That is the
heading**, on the same convention this project's own `camera::direction` uses:
heading zero along `+Z`, increasing toward `+X`. Two further readings agree —
the first output is `asin` of the same vector's `y`, which is the pitch, and a
sibling at `0x10023E62` writes `90.0` into `+0x10`, which is a pitch looking
straight down and is meaningless as a heading or a roll.

Two anomalies in the extractor are recorded rather than resolved, because both
sit in branches a level camera never takes and neither changes the reading:

- **the pitch's sign disagrees between its two branches.** For `|m[+0x14]| > 0.1`
  it is `sign(m12) * acos(hypot(m02, m22))` and for the small case it is
  `-asin(m12)`, which are opposite. They cannot both be right at the boundary;
- **the gimbal-lock branch assigns the wrong two outputs.** At `0x100323B7` it
  puts `±90` into the *heading* and zero into the pitch, where the pitch is the
  angle that saturates. It is reached only when the camera looks within about
  six degrees of straight up or down.

#### The rotation is evidence that the backdrop is anchored to the viewer

**Not a reading of the listing — a measurement of what the listing does.** The
rotation is reproduced in `mercs_render::texture` and fed by nothing, and this
is why.

`crates/mercs-app/tests/integration/render_textured_world.rs` measures a camera that only
pivots against fixed world directions: a backdrop owes every direction the same
colour at every heading, so a ray's spread across orientations is how far the
sky moved. On `bet1scn1`'s cloud sheet:

| | rays | mean | median | lurching |
| --- | ---: | ---: | ---: | ---: |
| still | 367 | 8.0 | 0 | 33 |
| scrolling only | 373 | 8.2 | 0 | 31 |
| rotating by the heading | 396 | **84.6** | **87** | **394** |

**The rotation destroys world-anchoring**, and it destroys it in exactly the way
the backdrop was once reported for — *"it suddenly scrolls by quickly if the
player turns"*. A behaviour cannot both be authentic and be the fault the
original does not have, so one of the two surrounding assumptions is wrong, and
the economical one to drop is that the original draws its backdrop as ordinary
world geometry.

**So this is the strongest evidence yet that the original's skydome is anchored
to the viewer's rotation**, with the texture turn restoring the world-fixed
appearance rather than removing it. That was already an open question — see
*One earlier candidate is dead* in the client handover, which established only
that the dome is not anchored against *translation*. Anchoring against rotation
is a separate claim and this is the first evidence bearing on it.

What would settle it is the skydome's own placement path: whether the engine
re-orients that resource per frame the way `0x1005521B` re-centres the ground
quad. Until then the scroll is landed and the rotation is not, because half of a
pair whose other half is missing is worse than neither.

**Read 2026-09-12, and it settles half of it.** The placement path is the tail
of the ground-quad pass — see *The backdrop is re-centred on the camera* below.
It sets a **translation and nothing else**, so the dome follows the pilot and
its heading stays world-fixed. The rotation stays unbuilt, and now for a reason
rather than for want of one: the engine does not turn the dome, so a texture
turn that restores world-anchoring would be undoing an anchoring the original
does not apply.

#### The backdrop is re-centred on the camera — **read 2026-09-12**

`0x1005559A` is the frame's step 2, the ground-quad pass, and it ends with
this:

```text
10055758  if [0x100B0080] == 0: skip            /* the backdrop object */
10055761  node = backdrop->[0x18]               /* the same node pass 4 walks */
10055785  0x1005A79B(node, view->[0x00], 0.0, view->[0x08])
10055791  0x1005AF3D(node)                      /* recompute the subtree */
```

`[0x1009E90C]` is the view block and its `+0x00`, `+0x04` and `+0x08` are the
camera's world position — the same triple `0x1006AAC2` builds the view matrix
from. `0x1005A79B(node, x, y, z)` writes `node->[0x30..0x38]` and sets the
dirty bit at `+0x74`; `0x1005AF3D` is the subtree recompute. So **the backdrop
is moved to the camera's `x` and `z` every frame, with `y` held at zero**, and
the sky pass at step 4 then walks it where it now stands. The pass runs
whenever the sky is enabled or the ground quad is (`0x1001BF17`), so a frame
that draws the dome has always re-centred it first.

This **corrects** the client handover's *One earlier candidate is dead*, which
recorded that the dome is not anchored against translation. It is.

It matters because the dome is the same resource on every map, authored about
the world origin, while a mission's terrain is not: `tra1scn1`'s ground spans
x `-138,360..67,836` and z `-270,898..101,154`, so its centre stands 92,000
units off the dome's and the player's opening mark 174,000. Drawn at the
authored place, the ring of mountains painted on the dome's lower band sits
nearer on one side of the map than the other and runs into the terrain. The
owner reported exactly that on the third campaign flight. Built in
`mercs-client`'s `Client::backdrop_at`, over `MissionWorld::backdrop_origin`.

#### Which object is the backdrop — **read 2026-09-23**

`[0x100B0080]` has one writer, `0x100745DF` in the object loader
`0x10073D2F`, and it is chosen **by the `WTBO` block's name**:

```text
10073d2f  block = archive + offset; block->magic must be 'WTBO' (0x10088474)
          name  = block->+0x08, 16 bytes, negated when the first byte > 0x80
          if _strnicmp(name, "tl1skyd", 7) == 0             /* 0x100A11C0 */
          or _strnicmp(name, "tl1star", 7) == 0:            /* 0x100A11C8 */
              is_backdrop = 1
              if [0x100B0080] != 0: return -1               /* a second is refused */
          ... build the object ...
100745df  if is_backdrop: [0x100B0080] = object
```

So one object per mission is re-centred, whatever its size, and nothing else
is, whatever its reach. The archive's three domes are `tl1skydm` (`skydome`),
`tl1skydf` (`skydomf`) and `tl1stard` (`skydom1`, the space scenes, placed
90,000,000 units down and reaching only 525,000 across). No scene loads two.

This **replaces an extent test** the world assembler used until the same
day: a resource any of whose fixed placements reached beyond 500,000 units
was classed as the backdrop, and that caught eleven resources the original
never re-centres. `sig2are1`, `sig3are1` and `sig4are1` carry two landscape
sheets (`tl1sigca`, `tl1sigcg`) reaching about 590,000, so their walls and
buildings were moved under the camera with the dome; the owner saw it flying
`sig2scn1`. Eight `*star` resources hold only `dummy_` points millions of
units out, and each overwrote the dome's origin with one of theirs.
`mercs_app::world::BACKDROP_NAMES` carries the rule now.

The scroll is unaffected by all of this and is landed: it is one offset for the
whole frame, so it moves the sky over *time* and not over heading, which the
middle row above measures.

#### The animated sky channel's remaining unknowns

- ~~**Which camera angle `view->[0x0C]` is.**~~ Closed: it is the **heading**,
  traced through four functions to an `atan2` of the forward vector. See
  [its own section](#view-0x0c-is-the-cameras-heading) above. What replaced it
  is a larger question — **whether the original's skydome is anchored to the
  viewer's rotation** — which the rotation's own measurement raises and cannot
  answer.
- ~~**The two scroll rates**~~ and ~~**the accumulator**~~, both built:
  `mercs_formats::skygnd` parses `SKYGND.PAR`, `MissionParameters::scroll_per_tick`
  applies the `181.0` divisor, and `mercs_app::sky::SkyScroll` accumulates and
  wraps. `bet1`'s authored `.01,.05` reaches the renderer as `5.52e-5` and
  `2.76e-4` per tick.

  The advice this item carried — that the scroll "wants building next to the
  rotation rather than alone, because a scroll without the rotation is half an
  animation" — is **withdrawn**. It assumed a backdrop anchored to the viewer,
  where a scroll alone would drift in a fixed screen direction. Against a
  world-anchored backdrop it drifts in a fixed *world* direction, which is what
  weather does, and it is the rotation that is the wrong half. See the section
  above.
- ~~**Whether the original's skydome is anchored to the viewer's rotation**~~.
  Closed 2026-09-12, and the answer is no: the placement path is the
  ground-quad pass's tail, `0x10055758`, and it writes a **translation only**.
  The dome follows the camera horizontally and its heading is world-fixed, so
  the texture rotation stays off and the scroll stands alone. The same reading
  refutes the other half of the old note — the dome *is* anchored against
  translation. See *The backdrop is re-centred on the camera* above.
- **What `0x1009E92C` is**, and therefore when the rotation is suppressed. It is
  statically `1`, so the suppressing value is unreachable in shipped data and
  this matters only to whoever answers the item above.

### The device wraps, and that is now read rather than assumed

Confidence `confirmed`, evidence `static`, read out of all three plugin modules
and out of the submitting side in `mercsw.dll`. The addresses are recorded in
the renderer plugin interface,
which owns the four-module address table; only the result is stated here,
because it is the result that this format's reading depended on.

The claim above rested on the device tiling rather than clamping, and a coordinate
of 18,900 against a 64-texel image is meaningless under a clamping sampler. That
assumption is discharged:

| Module | How addressing is chosen | What the geometry path gets |
| --- | --- | --- |
| `zglide.dll` | one `grTexClampMode` call, at device start-up | wrap on both S and T, for every mode, permanently |
| `zredline.dll` | bit 5 of a device flag word | initialised clear — wrap — and no writer ever sets it, so the clamp entry points are never called |
| `dx5draw.dll` | per submission mode, through render-state id 2 | wrap for the two modes that carry model geometry |

Only `dx5draw` can clamp at all, it does so under one submission mode, and
**that mode is not one the model path issues**. The model submitter selects
between exactly two modes on a single predicate, and both of them set
`D3DTADDRESS_WRAP`; the clamping mode is reached only by three sprite-quad
sites that draw four vertices out of a fixed buffer. The two hardware devices
have no clamp path at all on the traced code.

The three devices therefore agree, which is the part that makes this load
bearing rather than incidental: a reading that needed one device's setting to
be true would be weak, and a reading that three independently written devices
all honour is not.

### What is not established

- **the asymmetry in path A**, above.
- **the corpus histogram is reported rather than reproduced here.** A scan of all
  9,155 `POLY` resources found the halfword values piling up on multiples of 63
  — `0`, `63`, `126`, `189`, `252` are the five commonest, and 29.25 percent of
  all halfwords are exact multiples of `63` against 17.6 percent for `64`, nearly
  all of which is the zero bucket. That is the signature of `value / (dim - 1)`
  on a 64-texel image. It agrees with `AT2_FULL` above and with the recovered
  arithmetic, and it is recorded as corroboration that a future session can
  re-measure rather than as the basis of the claim. **The basis of the claim is
  the instruction chain.**

## Related specifications

- [POLY per-face surface word](poly-surface-word.md)
- [PRJ resource archive](prj.md)
- [MGEO model linkage records](mgeo.md)
- [BWD world construction and resource dependencies](bwd-world-construction.md)
- [BWD compiled object records](bwd-objects.md)
- [BWD block placement](bwd-scene-placement.md), which owns the authored
  per-axis build scale that displaces the default
- [Environment parameters and the ground plane](environment-parameters.md)
- [Primary Mech movement](../behavior/mech-movement.md), whose
  `105.49` scale is **not** this format's coordinate conversion
