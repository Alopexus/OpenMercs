# BWD authored image registry

Status: **all four chunk records, the authoring rule, the runtime registry
shape, the frame-advance arithmetic, the two runtime setters and their two
callers confirmed, with two earlier misreadings of the advance corrected; the
unbound-period authoring pattern remains open**

This specification is based on static analysis of `mercsw.dll` SHA-256
`0E3D7CCCB004EB7DC9FF8F6E9935AE1A9A71DEE3A69E52DBFD1CF42543662376`
(732,672 bytes) together with a read-only full-corpus scan of `MW2.PRJ` SHA-256
`1F4410C0B80F5AB62BFF64F1919B44E9123D8822365C4E77FD0D10A7FA178985`
(51,841,737 bytes). Every corpus figure below was produced by one archive walk
and independently reproduced by a second, separately written walker. Evidence
type is `static` plus full-corpus distribution unless a claim says otherwise.
No original records, payloads, listings, image data, colour tables or decoded
frames are stored in this repository.

Preferred addresses are meaningful only against the `mercsw.dll` hash above.

## These records are not terrain

The four chunk families described here — `BMPJ`, `BMID`, `BSEC` and `BMEN` —
were investigated on the hypothesis that they carried a ground lattice. **That
hypothesis is refuted, and the refutation is the main result.** They are the
authored front end of a 512-slot multi-frame image registry: they name archived
images, group them into animation frame sets, give those sets identifiers, and
set a frame period and a playback mode.

Nothing in the traced dispatch or in the shipped archive is a heightfield. The
supporting negatives are all measured, not assumed:

- there is no cell record, no grid record, no row/column pair, and no elevation
  array in any BWD chunk family;
- the largest chunk in the entire 70,901-chunk corpus is 5,625 bytes, and every
  record of these four families is 12 to 20 bytes, so no BWD tag anywhere
  carries a lattice-sized payload;
- five sibling tags whose names invite a terrain reading — `TERR`, `GNDM`,
  `SKYM`, `FPRJ` and `PLGO` — have **zero** chunks in the shipped archive;
- the ground the renderer actually draws is one flat quad at world `Y = 0`, and
  the fallback support height is the compiled constant `0.0`, which is the same
  plane. See [Environment parameters and the ground plane](environment-parameters.md).

A future contributor must not write a heightfield by analogy with this
document. There is nothing here to build one from.

## Chunk framing

These are ordinary BWD chunks: a four-byte tag followed by a `u32` complete
size that **includes** the eight-byte header, inside the container described in
[BWD world construction](bwd-world-construction.md). All integers are
little-endian and all offsets below are measured from the start of the chunk.

### `BMPJ` — append an image to the current frame set

Complete size 16 or 20.

| Chunk offset | Type | Meaning |
|---:|---|---|
| `+0x00` | `char[4]` | `BMPJ` |
| `+0x04` | `u32` | complete chunk size, 16 or 20 |
| `+0x08` | `i16` | archived image resource identifier, sign-extended; `-1` requests name resolution |
| `+0x0A` | `char[size-10]` | reference name; six bytes at size 16, ten bytes at size 20 |

The name is read only when the identifier at `+0x08` is `-1`. When the
identifier is any other value it selects an archived image directly and the
name bytes are not consulted.

### `BMID` — bind a registry identifier to the current frame set

Complete size 12 in every shipped chunk.

| Chunk offset | Type | Meaning |
|---:|---|---|
| `+0x00` | `char[4]` | `BMID` |
| `+0x04` | `u32` | complete chunk size, 12 |
| `+0x08` | `i16` | registry identifier, sign-extended; accepted only in `0..=511` |

### `BSEC` — set a frame period

Complete size 12 in every shipped chunk.

| Chunk offset | Type | Meaning |
|---:|---|---|
| `+0x00` | `char[4]` | `BSEC` |
| `+0x04` | `u32` | complete chunk size, 12 |
| `+0x08` | `i16` | registry identifier; **not** range-checked by the period write |
| `+0x0A` | `i16` | frame period, in absolute simulation ticks |

The missing range check on `+0x08` is a real defect with a shipped example. See
[Legacy hazards](#legacy-hazards).

### `BMEN` — set a playback mode

Complete size 12 in every shipped chunk.

| Chunk offset | Type | Meaning |
|---:|---|---|
| `+0x00` | `char[4]` | `BMEN` |
| `+0x04` | `u32` | complete chunk size, 12 |
| `+0x08` | `i16` | registry identifier |
| `+0x0A` | `i16` | playback mode |

## The authoring rule, stated from the consumer

The four families are not independent records. They are a small ordered
language, and its meaning is carried by two pieces of dispatch state that live
across chunks within one chunk stream: a **current set counter** and a
**pending flag** that means "the next append opens a new set".

| Tag | Consumer | Effect |
| --- | --- | --- |
| `BMPJ` | `0x10001DE2` | if the pending flag is set, increment the set counter and clear the flag; then append the image reference at the first free entry of the current set |
| `BMID` | `0x10001EFC` | bind the identifier to the **current** set, set its state and mode to 1 and its frame index to 0, then set the pending flag |
| `BSEC` | `0x10002182` period, then `0x10002094` mode | overwrite the period, then force mode 1 |
| `BMEN` | `0x10002094` | overwrite the mode |

Expressed as a procedure:

```text
on BMPJ:
    if pending:
        current_set += 1
        pending = false
    if current_set holds 32 frames:
        reject this chunk
    else:
        frames[current_set][first free entry] = image reference

on BMID with id in 0..=511:
    ids[id].frame_set = current_set
    ids[id].frame     = 0
    ids[id].state     = 1
    apply_mode(id, 1)
    pending = true

on BSEC:
    ids[id].period = authored period        # no range check on id
    apply_mode(id, 1)                       # range-checked

on BMEN:
    apply_mode(id, mode)                    # range-checked

apply_mode(id, mode) with id in 0..=511:
    ids[id].mode = mode
    if ids[id].period == 0 and its frame set holds more than one frame:
        ids[id].period = 45
```

Three consequences of this rule matter more than the individual records.

**Consecutive `BMID` chunks alias.** A `BMID` binds the current set but does not
advance it; only the *next* `BMPJ` does, because of the pending flag. Two or
more `BMID` chunks in a row therefore give several identifiers to one frame set.
This is normal authored practice, not a defect, and a reimplementation that
allocates a set per `BMID` will produce a different identifier space.

**A single `BMPJ` followed by a `BMID` is a still image.** The set holds one
frame, so the default period is not installed and the identifier never animates.
This single-frame case is the overwhelming majority of shipped data and is the
discriminator the corpus identity in [Corpus results](#corpus-results) rests on;
it has its own test.

**The default period is reachable from both the binder and the mode setter.**
Both `BMID` and `BSEC` reach it, which is why an authored period of zero on a
multi-frame set still ends at 45.

A coordinator check refines an earlier reading here. The constant 45 appears in
the decompiled body of **both** the binder at `0x10001EFC` and the shared mode
setter at `0x10002094`, so a description placing it in the shared setter alone
is too narrow. The composite behaviour in the pseudocode above is unchanged by
this and remains what was traced; only the attribution of where the constant
sits is corrected. Whether the multi-frame gate is evaluated once in the shared
setter or separately at each caller is still not discriminated by shipped data,
because both models produce identical results on every shipped chunk — which is
also why the corpus identity in [Corpus results](#corpus-results) holds under
either. Confidence `probable` for the placement, `confirmed` for the behaviour.

## Runtime state

Two fixed arrays hold the registry. Field names below are this project's; the
original names are unknown.

### Frame-set array, base `0x10288D40`

512 sets of 32 entries. Set stride `0x300`, entry stride `0x18`.

| Entry offset | Type | Working name | Meaning |
|---:|---|---|---|
| `+0x00` | `i16` | `image_id` | archived image identifier; `-1` marks a free entry |
| `+0x04` | ptr | `index_bytes` | resident index-byte block |
| `+0x08` | ptr | `colour_table` | resident colour table |
| `+0x0C` | `u32` | `width` | |
| `+0x10` | `u32` | `height` | |
| `+0x14` | `u32` | `record_mode_word` | copied from the image record's mode word |

The field at `+0x14` is copied verbatim from the source image record. Its
meaning belongs to the consumption side and is not claimed here; see
[Related specifications](#related-specifications).

Residency is built at `0x1000275A`. It accepts one specific image record class
and copies that record's colour table into a fixed 1,024-byte buffer. The
record's internal layout, its colour semantics and its transparency handling are
outside this specification.

### Identifier array, base `0x102E9160`

512 entries, stride `0x12`. Array position **is** the registry identifier, which
is why the accepted range is exactly `0..=511`.

| Entry offset | Type | Working name | Meaning |
|---:|---|---|---|
| `+0x00` | `i16` | `frame_set` | owning frame-set index |
| `+0x02` | `i16` | `frame` | current frame index within the set |
| `+0x04` | `u16` | `period` | frame period in absolute simulation ticks |
| `+0x06` | `i16` | `mode` | playback mode |
| `+0x08` | `i16` | `state` | `-2` uninitialised; any negative value disables the identifier |
| `+0x0A` | `i32` | `last_advance` | absolute tick of the last advance, less the remainder carried; **zero means "not started"**, which is the array's initial value and what the frame setter writes |
| `+0x0E` | `i32` | — | written once by the append path and never read; see [Legacy hazards](#legacy-hazards) |

## Frame advance

One pass at `0x10001C74` runs once per frame, from `SimMain`'s loop at
`0x10047375`, over all 512 identifiers, with the mission clock at `0x100A663C`
as its time. Per identifier:

```text
if state < 0 or mode == 0 or period == 0:
    skip this identifier

if last_advance == 0:                                  # 0x10001CE4
    last_advance = now
elapsed = now - last_advance
steps = elapsed / period                               # signed, truncates toward zero
if steps <= 0:
    skip this identifier                               # timestamp included

start = frame
repeat steps times:
    frame = (frame + 1) mod 32
    if frames[frame_set][frame].image_id < 1:
        frame = 0
if mode == 2 and frame < start:                        # 0x10001DAD
    mode = 0
    frame = 0

last_advance = now - (elapsed - steps * period)
```

Six properties of this loop must survive reimplementation. An earlier reading
of this section had the last two wrong and they are corrected here.

- **The divide is a signed truncating divide**, not a floor and not a
  rounding. A step count that is zero or negative leaves the frame index alone.
- **The remainder is preserved.** The timestamp advances by `steps * period`
  rather than being set to the current tick, so a period that does not divide
  the update interval does not drift.
- **The wrap condition tests the next slot, not the set length.** An entry whose
  image identifier is below 1 ends the set, so identifier `0` terminates a set
  exactly as the free marker `-1` does. An image identifier of zero can
  therefore never occupy a middle frame.
- **A zero timestamp means "not started".** The pass writes the current tick
  into it and then subtracts, so an identifier whose timestamp is zero shows
  its current frame for one full period from that pass before stepping. The
  array is zero at process start and the frame setter below writes zero, which
  is how a rewound set restarts from its first frame rather than from a
  free-running phase. A consequence worth pinning: a pass at mission tick zero
  writes zero and starts nothing, so a clock cannot start at tick zero.
- **Mode 2 clears when the frame lands below where it started.** The compare
  is made once, after all the steps, against the frame the pass began with; a
  mode-2 identifier that wrapped is set to frame 0 and mode 0 regardless of
  where its steps ended, and one whose steps returned it to exactly the frame
  it started on has not wrapped by that compare and keeps playing. Mode 2 is a
  play-once mode. Mode 1 loops.
- **The set is left on frame 0 when it stops**, which for an effect's frame
  set is the explosion's first image and not its last.

Periods are counted in **absolute simulation ticks**, the same domain as the
clock described in [Legacy simulation clock](../behavior/simulation-clock.md).
At the accepted nominal 182.0167 Hz:

| Period | Approximate seconds |
|---:|---:|
| 18 | 0.099 |
| 45 | 0.247 |
| 91 | 0.500 |

The unit identification is evidence type `static`, confidence `probable`. The
frame gate itself is `confirmed`.

## Consumers

| Preferred address | Role |
|---|---|
| `0x10001DE2` | `BMPJ` append |
| `0x10001EFC` | `BMID` bind |
| `0x10002182` | `BSEC` period write, unchecked identifier |
| `0x10002094` | mode setter, reached by `BSEC` and `BMEN`, by the world loader and by the effect spawner |
| `0x10002106` | frame setter, reached by the effect spawner |
| `0x10001C74` | per-frame advance over all 512 identifiers |
| `0x1000275A` | residency builder for a frame-set entry |
| `0x1000219E`, `0x100022CA` | runtime registry query |

The residency builder and the two query entry points are shared with the
consumption-side investigation and are listed here only so that this document's
call map is complete.

### The two setters, and who reaches them at run time

**The mode setter** `0x10002094(identifier, mode)` writes the mode unless the
identifier's state is the uninitialised `-2`, and then, whether or not it wrote
the mode, replaces a zero period with the default 45 at `0x100020DE`. So the
default-period gate lives inside the setter and every caller gets it, which
answers an earlier open item here.

**The frame setter** `0x10002106(identifier, frame)` reads a frame of 32 or
more as 0, refuses a disabled identifier, refuses a frame whose slot in the set
holds no image, and otherwise writes the frame and **zeroes the timestamp**, so
the next advance pass starts counting from itself.

Two consumers outside the authoring path reach them, both on an effect's
account and both specified in
[BWD effect and projectile bindings](bwd-effect-bindings.md):

- the world loader, at `0x100729AF`, calls the mode setter with `2` for every
  effect placement's identifier as it binds the placement into the effect
  pool — a precharge that gives every explosion's set the default period;
- the effect spawner, at `0x10012538` and `0x10012550`, calls the frame setter
  with `0` and then the mode setter with effect record `+0x1C` — `2` for
  thirty-five records, `1` for the flamer's persistent fire — so an explosion
  plays its set once from its first frame at the spawn, and the fire loops.

## Corpus results

The archive walk that produced these figures reproduces the accepted baseline:
2,568 parsing BWD containers, 70,901 chunks, 60 distinct tags, with `ELE00STD`
the single non-container symbol.

| Tag | Chunks | Resources | Complete sizes |
|---|---:|---:|---|
| `BMPJ` | 15,515 | 73 | 20 in 14,698; 16 in 817 |
| `BMID` | 12,943 | 73 | 12 in all |
| `BSEC` | 1,706 | 73 | 12 in all |
| `BMEN` | 80 | 2 | 12 in all |

The `BMPJ` and `BMID` resource sets are identical in both directions, and
`BSEC` occupies the same 73 resources. **Zero residual:** every chunk of all
four families is long enough for every field the traced code reads. Sibling
tags with a terrain-sounding name and zero shipped chunks are listed in
[These records are not terrain](#these-records-are-not-terrain); for
completeness, `HRZM` has 68 chunks in 68 resources and `BLKX` has 74 chunks in
40.

The 84 loose `.bwd` files in the install root parse cleanly and contain **zero**
chunks of any of these four families. The registry is authored only inside the
archive.

### Frame sets

Emulating the authoring rule over the whole corpus partitions the 15,515 `BMPJ`
chunks into **11,605 frame sets** whose sizes sum to exactly 15,515, with
maximum 32 and minimum 1.

| Set size | Sets | | Set size | Sets |
|---:|---:|---|---:|---:|
| 1 | 11,237 | | 17 | 2 |
| 2 | 76 | | 19 | 6 |
| 3 | 2 | | 20 | 6 |
| 4 | 8 | | 21 | 4 |
| 5 | 7 | | 22 | 4 |
| 6 | 2 | | 23 | 1 |
| 9 | 72 | | 24 | 2 |
| 13 | 2 | | 26 | 2 |
| 14 | 78 | | 31 | 4 |
| 15 | 76 | | 32 | 14 |

The 32-frame hardware limit is **reached** by fourteen shipped sets, not merely
approached. A reimplementation that silently allows a 33rd frame is not
compatible with authored data; the original rejects the append.

### The layer relation

Identifiers bound to a multi-frame set total **1,706 — exactly the `BSEC` chunk
count — and the two agree per resource across all 73 resources with zero
mismatches.**

This is the decisive result of the investigation. It says that the authored
period record and the animated identifier are the same population: a period is
authored for exactly those identifiers whose frame set holds more than one
frame. The relation was established from the consumer, by emulating the
authoring rule, rather than by pattern-matching totals, and it was reproduced
independently.

The superficially interesting 15,515-to-12,943 chunk ratio near 6:5 is
arithmetic residue of aliasing and single-frame authoring. It has no geometric
meaning and must not be read as one.

### Field distributions

`BMPJ` carries 15,372 direct identifiers, and **all 15,372 resolve to a valid
archived image identifier, with zero failures.** The remaining 143 chunks use
the `-1` name form and carry 75 distinct names. **None of those 75 names matches
an image symbol name or an entry in the name table the resolver consults**, so
all 143 are dropped at load in a stock install. They are recorded here as a
measured negative: a reimplementation should expect them, report them, and not
treat the failure as corruption.

`BMID` carries 443 distinct values, every one inside `0..=511`, with no
out-of-range value anywhere in the archive.

### The identifier space is wider than the face-addressable half

Authoring covers the whole `0..=511` range: 243 of the 443 distinct `BMID`
values are at or above 256, and the ground plane's identifier is 330. On the
consumption side a model face's low byte is biased by `+0x100`, so a face can
only address identifiers 256 through 511. The bias therefore restricts what a
face can select; it does not restrict what BWD may author, and the two halves
of the identifier space are both populated. The face-side encoding itself
belongs to the consumption-side specification and is not described here.

`BSEC` carries 1,705 identifiers inside `0..=511` and **exactly one at `-1`**,
which is the unchecked-write hazard below. Authored periods:

| Period | Chunks | | Period | Chunks |
|---:|---:|---|---:|---:|
| 18 | 1,293 | | 20 | 6 |
| 91 | 276 | | 21 | 6 |
| 9 | 74 | | 10 | 4 |
| 16 | 16 | | 90 | 4 |
| 14 | 12 | | 145 | 2 |
| 12 | 10 | | 163 | 2 |
| | | | 0 | 1 |

`BMEN` carries mode **2 in all 80 chunks**, over 40 distinct identifiers, in
only two resources. No shipped chunk authors any other mode through `BMEN`.

Exactly 70 `BSEC` identifiers are not bound by an earlier `BMID` in the same
resource. That is a systematic authoring pattern rather than a handful of
mistakes, and it is reported as measured. No explanation is offered here,
because none is evidenced; see [Open items](#open-items).

## Legacy hazards

Each of these is a defect in the original that a reimplementation must reject
rather than reproduce, and each has its own test.

**The period write has no bounds check.** `0x10002182` indexes the identifier
array with the raw `i16` from `BSEC +0x08`. Exactly one shipped chunk carries
`-1`, which makes the original write two bytes eighteen bytes *before* the
array. The mode setter that runs immediately afterwards *does* range-check, so
the follow-up mode write is skipped and the corruption is limited to that one
halfword. A compatible reader must report the out-of-range identifier and
perform no write at all.

**The append path writes a dead value with the wrong index.** After appending a
frame, the original writes a value into the identifier array at `+0x0E` indexed
by the **frame slot** rather than by the identifier or the set. No reader of
that field exists anywhere in the module, so the write is inert. It must not be
modelled as an index, a back-reference or a count; this project's model has no
field for it at all, and this paragraph is the only place it is recorded.

**The registry reset runs once per process.** It is gated on a sentinel that the
reset itself clears, and it has exactly one caller, so the set counter never
returns to zero after the first mission. Inside a per-mission DLL lifetime this
is harmless. A reimplementation that keeps one process alive across missions
must reset the registry explicitly, or it will silently exhaust the 512 frame
sets after enough loads. This project's resolver is a pure function over one
chunk sequence and therefore starts from a clean registry every call, which is
the deliberate divergence.

## Open items

- The 70 `BSEC` identifiers with no `BMID` binding in the same resource. The
  next discriminator is to run the authoring emulation over a full include
  closure instead of per resource, since a binding may live in an included
  resource.
- The 75 unresolved reference names. They resolve to nothing in a stock install;
  whether they were ever resolvable is unknown.

## Reimplementation

`mercs_formats::image_registry` provides bounds-checked readers for all four
records and a pure authoring-model resolver.

The readers return raw serialized values plus a classification. `BMPJ` reports
whether the reference is direct or by name, and bounds the name to the bytes
that exist inside the chunk, reporting whether a terminator was found. A `BMPJ`
chunk shorter than the smaller shipped form is rejected rather than read with a
guessed name length, and the three control records are rejected unless they are
exactly twelve bytes.

The resolver consumes a chunk sequence in order and reproduces the authoring
rule exactly: the pending flag, the 32-frame rejection, the `0..=511`
acceptance, the aliasing of consecutive binds, and the multi-frame-only default
period. It produces frame sets, identifier states, and a list of issues. Every
legacy defect above is **reported** through that issue list rather than
reproduced: an out-of-range period target performs no write, a 33rd append is
rejected, and a 513th frame set is refused. There is no writer, and nothing in
this module enters the deterministic simulation crate — the registry is
presentation state.

`mercs_formats::image_registry::RegistryClock` is the runtime half: the
per-frame pass, the frame setter and the mode setter over a resolved registry,
each reproduced as above and pinned by a test per property, including the two
that an earlier reading of the pass had wrong. `mercs_assets::face_images::bind`
decodes every frame of every set an identifier can show, and
`mercs_app::effects::EffectAnimation` drives the clock the way the original
drives it for effects: the loader's precharge at bind, the spawner's rewind and
re-mode at each spawn, and the pass once a frame with the mission tick.

## Related specifications

- [BWD world construction and resource dependencies](bwd-world-construction.md)
- [Environment parameters and the ground plane](environment-parameters.md)
- [PRJ resource archive](prj.md)
- [Legacy simulation clock](../behavior/simulation-clock.md)
