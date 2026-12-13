# BWD navigation markers

Status: **marker record map, both authoring chunks, all creation paths, and the
complete flag-word writer closure confirmed; the `0x0040` question is closed
with a firm negative and a mechanism; three fields deliberately keep neutral
names**

## Source identity

- Simulation module: `mercsw.dll`, 732,672 bytes, SHA-256
  `0E3D7CCCB004EB7DC9FF8F6E9935AE1A9A71DEE3A69E52DBFD1CF42543662376`
- Archive: `MW2.PRJ`, 51,841,737 bytes, SHA-256
  `1F4410C0B80F5AB62BFF64F1919B44E9123D8822365C4E77FD0D10A7FA178985`
- Evidence type: `static` analysis of the module above, plus a read-only
  full-corpus scan of the `BWD` group of the archive above, plus independently
  written Rust edge-case tests over synthetic fixtures
- Confidence: high for the record map, the `NAVP` field roles, the creation
  paths, and the writer closure; the individually reduced claims are marked
  where they occur, and the open items carry their own discriminators
- Preferred addresses below apply **only** to the module hash above. No original
  records, payloads, or decompiler output are stored in this repository.

Chunk offsets throughout this document are relative to the start of the complete
chunk and therefore include its eight-byte tag/size header. Record offsets are
relative to the start of a runtime record.

## The result

### Position inside an active block (2026-09-22 correction)

The `NAVP` dispatcher at `0x10072B4C` calls `0x1005EF9F` on the authored
position before storing it. With an active block (`0x1009FBF8 != -1`), that
routine applies the block's matrix from the table at `0x100B7888`, stride
`0x7C`. An included resource sees the enclosing block too. Heading is copied
separately and is not rotated by this call. Evidence is static analysis of the
simulation module identified above; no decompiler output is committed.

`scene::resolve_closure` captures the active matrix per NAVP chunk, and mission
assembly applies it before the existing authored-to-runtime Z reflection, for
both group placement and marker contacts. The first generated-contract delivery
omitted this step. Synthetic nested/sibling tests and the owner's generated seed
32202 now cover it; ordinary unblocked markers retain their original positions.

### Contact flags

An accepted specification recorded two related open items: that navigation
markers were "the one place bit `0x0040` could legitimately originate", and that
marker flag authoring had not been traced. Both are now closed, and the answer
is more interesting than either open item anticipated.

Markers **do** have an authoring channel for their contact flag word. `NAVP`
`+0x1A` is copied into the marker's flag word verbatim, with no mask, no
default, and no condition. The mechanism a `0x0040` would need in order to exist
is present and working.

It is nevertheless never used. The authored value is `0x0000` in **all 966**
shipped `NAVP` chunks, and no runtime writer can produce `0x0040` either. So:

> Bit `0x0040` is authored nowhere and written nowhere in the entire contact
> namespace — actors, static objects, and markers alike.

And there is an explanation rather than merely an absence. Bit `0x0040` has a
second consumer that no earlier investigation reported: a marker-arrival path at
`0x1003579D` tests the bit and, when it is set, calls a **five-byte function
that returns immediately**. The bit is the surviving hook of a feature that was
compiled out of this build. That converts an unexplained gap into an explained
one: nothing authors `0x0040` because nothing in this build would do anything
with it, and the one gate that still requires it — option word `0x10000` — is
consequently unreachable by design rather than by oversight.

A reimplementation must therefore *not* synthesise `0x0040` to make that gate
reachable. It must also not silently drop the bit: the copy from `NAVP +0x1A` is
unconditional, so a modified world file carrying `0x0040` would still reach the
runtime word, and a faithful reader has to surface it.

### Search boundary for the negative

The claim is bounded to the simulation module at the hash above and to the `BWD`
group of the archive at the hash above. Within that boundary it covers all three
contact families: the 1,826 `GT\0\0` and 469 `GPS\0` chunks already enumerated
in [BWD authored contact flag words](bwd-contact-records.md), and now the 966
`NAVP` and zero `NAVO` chunks. On the runtime side it covers the complete store
closure of the marker flag word given below. Three independent methods produced
the same negative, each carrying a positive control that did find the bits the
same method was asked to find, so the result is not an artefact of a single
search that could quietly return nothing.

Nothing is claimed about other executables, other archives, or the two loose
tools that ship alongside the game.

## Marker namespace

| Property | Value |
|---|---|
| table base | `0x10246080` |
| record stride | `0x54` |
| capacity | `0x80`, that is 128 |
| live count | `0x100B18C4` |
| target handle | `(u8)slot \| 0x0100` |

This table is complete: it lists every module-scope quantity that describes the
marker namespace itself, as opposed to the contents of a record.

The capacity is a hard limit, not a hint. Every creation path tests
`count < 0x80` before allocating and the table has no growth path, so a 129th
marker has no representable slot.

The live count has four writers and **no reset-to-zero writer anywhere in the
module**. That is a recovered negative with the same boundary as the section
above. Whatever clears the count between missions is outside this module, and a
reimplementation that reuses a process across missions must supply the reset
itself rather than assume it happens.

## Marker record map

Stride `0x54`. This table is **complete**: every byte of the record is
accounted for, and the two name fields tile the record exactly.

| Offset | Type | Recovered role |
|---:|---|---|
| `+0x00` | `i32` | slot-in-use / kind. The validator's fourth gate rejects with `-3` when it is zero, and identification requires it nonzero |
| `+0x04` | `i32` | attached world-object handle. When nonzero the validator refreshes `+0x18`/`+0x1C`/`+0x20` through it |
| `+0x08` | `i32` | owner handle, compared against `observer_index \| 0x0200` |
| `+0x0C` | `i32` | owning group index, compared against the actor context's `+0x08` |
| `+0x10` | `f32` | marker radius, the identification threshold; substituted with `20000.0` when it is `<= 0.0` |
| `+0x14` | `f32` | **the heading a group faces when it is placed here**; see below |
| `+0x18` | `f32` | X |
| `+0x1C` | `f32` | Y |
| `+0x20` | `f32` | Z |
| `+0x24` | `u16` | **contact flag word** |
| `+0x26` | `u16` | identified mask, `1 << (group & 0x1F)` |
| `+0x28` | `char[0x16]` | name; `0x15` bytes are copied and a terminator is forced at `+0x3D` |
| `+0x3E` | `char[0x16]` | second label; read only, no writer exists |

### The offsets that break the family pattern

Markers put the contact flag word at `+0x24` and the identified mask at
`+0x26`. The actor and static families put the same two words at `+0x00` and
`+0x02`. Seven independent consumers agree on the marker offsets, so this is not
a transcription accident.

The consequence is blunt: a reader written against either of the other two
families is wrong about a marker from its very first byte, because marker
`+0x00` is the slot-in-use word rather than the flags. This is the single
easiest way to get the marker namespace wrong, and it is why
`mercs_formats::bwd` gives markers their own reader instead of a third variant
of the shared contact-flag reader.

### `+0x14` is the placement heading

This field previously kept the neutral name `scalar_14`, because one HUD consumer
is not enough to support a role name. There is a second consumer and it settles
the question: the mission-start group placement path reads it as the **heading the
group faces** when it is placed at this marker, and writes it straight into the
anchor actor's rotation. See
[group placement and formations](../behavior/group-placement-and-formations.md).

The corpus supports it on both counts. **422 of the 966 shipped markers author a
nonzero value**, so the field is exercised rather than vestigial, and **all 966 are
exact multiples of 65,536** — which confirms the `1/65536` divisor by the same
argument the `BLKX` rotations settle it with, since a wrong divisor would not
produce whole degrees. The authored set is 21 values: `0`, `1`, `30`, `35`, `40`,
`60`, `90`, `100`, `110`, `120`, `122`, `130`, `160`, `180`, `225`, `245`, `270`,
`290`, `300`, `320` and `1800`.

`1800` degrees is five full turns. It is recorded rather than normalised, because
whether the runtime reduces it is a property of the rotation builder and not of
this field.

The reader still returns the raw `i32` and still performs no division, on the rule
stated under [Reimplementation](#reimplementation): the arithmetic belongs to
mission instantiation.

## `NAVP`: the authored producer

Fixed 80 bytes across all 966 shipped chunks. This table is **complete** for the
record: every field the loader reads is listed, and the remaining bytes are
described immediately below it.

| Offset | Type | Destination and transform |
|---:|---|---|
| `+0x08` | `i32` | marker `+0x18` (X), through the world coordinate transform, **no scale** |
| `+0x0C` | `i32` | marker `+0x1C` (Y), same |
| `+0x10` | `i32` | marker `+0x20` (Z), same |
| `+0x14` | `i32` | marker `+0x14`, multiplied by `1/65536`; that is, a `16.16` fixed-point quantity |
| `+0x18` | `i16` | marker `+0x00`, sign-extended |
| `+0x1A` | `u16` | marker `+0x24`, the contact flag word, **verbatim** |
| `+0x1C` | `i16` | marker `+0x08`, sign-extended |
| `+0x1E` | `i16` | marker `+0x0C`, sign-extended |
| `+0x20` | `u16` | marker `+0x10`, zero-extended and multiplied by `100.0` |
| `+0x22` | `u16` | the objective-target registrar, as the objective-kind mask |
| `+0x24` | `char[0x15]` | marker `+0x28`, copied with a bounded `0x15`-byte string copy |

`+0x39` through `+0x4F`, 23 bytes, are read by nothing. They are zero in all 966
shipped chunks. The fixed 80-byte size is therefore not derived from the field
layout the way the 76-byte `GT\0\0` size is; the payload ends at `+0x39` and the
rest is padding that the corpus happens to zero.

### Two fields that are not the same word

`+0x1A` is the contact flag word and `+0x22` is the objective-kind mask. In the
other two contact families those two quantities are two bytes apart, which is
exactly why they have been confused before. In `NAVP` they are eight bytes
apart, but the hazard is unchanged: only the objective-kind mask is normalized
on its way to the registrar, by the rule given in
[BWD objective target registration](bwd-objective-targets.md). Applying that
expansion to `+0x1A` would invent set bits that no world author wrote.

## `NAVO`: the second producer, with zero shipped chunks

`NAVO` also fills a marker slot, under the same capacity gate. Its objective-kind
mask is at `+0x0E` and its radius source is at `+0x0C`.

**`NAVO` has zero chunks in the shipped corpus.** Every one of the 966
navigation registrations in the archive comes from `NAVP`. Nothing below has
ever executed on shipped data, and no corpus can validate it.

| Marker field | What `NAVO` writes |
|---|---|
| `+0x00` | literal `1` |
| `+0x08` | literal `0` |
| `+0x10` | chunk `+0x0C`, **unscaled** — unlike `NAVP`, no `100.0` factor |
| `+0x24` | literal `0` |

This table lists the recovered writes only, and it is a subset of the marker
record rather than a complete initialisation: `+0x0C`, the owning group index,
and `+0x28`, the name, are **not written at all**.

That omission is the point of documenting a record with no instances. A marker
slot that is reused would inherit whatever the previous occupant left in those
two fields, which for the owning group index means an arbitrary allegiance
comparison and for the name means a stale label. Because the count has no reset
writer and no shipped chunk ever takes this path, the defect is latent rather
than observed. A reimplementation must initialise both fields explicitly and
must not reproduce the omission for authenticity's sake; there is no authentic
behaviour here to reproduce.

## Creation paths

Three paths fill a marker slot. This list is complete for the module.

### `NAVP`

1. Test `count < 0x80 && count != -1`. Abandon the record if it fails.
2. Fill the slot from the table above.
3. Register an objective target from `+0x22`, family `0x0100 | slot`.
4. Increment the count.

### `NAVO`

The same gate, then the four writes listed above and the increment. Zero shipped
chunks.

### Runtime creation, `0x10066940`

| Marker field | Value |
|---|---|
| `+0x00` | `1` |
| `+0x08` | `actor \| 0x0200` |
| `+0x0C` | the creating actor's group |
| `+0x10` | `3000.0` |
| `+0x24` | `0x0401` |
| `+0x28` | one byte followed by a terminator |

This table is complete for the fields this path writes; the remaining fields are
left as found.

Four call sites reach this path. Three of them redundantly `OR` bit `0x01` into
the flag word immediately afterwards, which the literal `0x0401` already
contains — a harmless redundancy that is worth recording because it accounts for
three of the ten stores in the closure below.

Bit `0x0401` is `0x0400`, local-player contact eligibility, together with
`0x0001`, which for markers is the ownership discriminator. Every runtime-created
marker is therefore owned and eligible, while every authored one has `0x0000`
and is neither.

## The complete flag-word writer closure

Every store to marker record `+0x24` in the module, ten in total across the
seven rows below. This table is **complete** within the boundary stated above.

| Site | Store |
|---|---|
| runtime creation `0x10066940` | `= 0x0401` |
| `NAVO` creation | `= 0x0000` |
| `NAVP` creation | `= NAVP +0x1A`, verbatim |
| runtime caller 1 | 8-bit `\|= 0x01` |
| runtime caller 2 | 8-bit `\|= 0x01` |
| runtime caller 3 | 8-bit `\|= 0x01` |
| identification, four sites | 8-bit `\|= 0x20` each |

The reachable value set follows directly. A marker's flag word can only ever
contain bits drawn from `0x0401`, from an authored `NAVP +0x1A`, from `0x01`,
and from `0x20`. All six `OR` sites are 8-bit stores, so none of them can reach
the high byte at all; the high byte's only sources are the two literals and the
authored word.

Since every shipped authored word is `0x0000`, the set of bits any marker flag
word can hold in shipped play is bounded above by `0x0421`, that is by
`0x0400 | 0x0020 | 0x0001`. This is an upper bound on the bits, not a claim that
every combination within it occurs. `0x0040` lies outside the bound, which is
the runtime half of the negative stated at the top of this document.

## Corpus distributions

Reproduced over the whole `BWD` group of the archive. Every table in this
section is **complete**: each covers all 966 shipped `NAVP` chunks with no
residue.

### `+0x18`, the slot-in-use / kind word

| Authored | Chunks |
|---:|---:|
| `0` | 374 |
| `1` | 590 |
| `2` | 2 |

**374 shipped markers author `0`.** Sign-extended, that makes marker `+0x00`
zero, which makes the validator's fourth gate reject the marker with `-3`
permanently. Those markers can never be identified and can never be acquired as
a target. They still register as objective targets, because registration happens
on the `NAVP` path and never consults `+0x18`.

This is shipped-data behaviour and not a parser artefact. It was reproduced
independently, and the two facts fit: an objective marker that the mission
scripting must reference does not have to be a thing the player can lock onto.
A reimplementation that "fixes" these records by defaulting the field to `1`
changes which markers the player can acquire.

Values `1` and `2` are not distinguished by any recovered consumer; see the open
items.

### `+0x1A`, the contact flag word

| Authored | Chunks |
|---:|---:|
| `0x0000` | 966 |

### `+0x1C`, the owner handle

| Authored | Chunks |
|---:|---:|
| `0` | 966 |

Authored markers are unowned, which is consistent with `+0x1A` being `0x0000`:
ownership bit `0x0001` is clear, so the owner handle is never compared.

### `+0x1E`, the owning group index

Spans `0` through `11` across the corpus.

## Marker-only readers of the flag word

Two bits have consumers that exist only on the marker path. Both corroborate
readings that were reached from other directions.

- Bit `0x0100` makes a consumer substitute a fixed label for the marker's name.
  That is the same "identity concealed until identified" reading already
  recorded for the shared flag vocabulary, arrived at here from an unrelated
  consumer.
- Bit `0x0001`, the ownership discriminator, additionally gates the map and
  navigation overlay, which draws **only** markers whose ownership bit is
  **clear**. Authored markers are drawn and player-dropped ones are not, on that
  path. The bit is therefore doing two jobs at once, and its polarity is
  inverted between them, which is worth stating plainly because the natural
  guess is the opposite.

## Known defect: identified-mask width

The identified-mask store at marker `+0x26` is 16 bits wide while the shift that
computes the bit is 32 bits, `1 << (group & 0x1F)`. A group index of 16 or above
therefore sets a bit in the upper half of a 32-bit intermediate that is
discarded on store, so such a group can never record an identification.

This is the same latent defect already recorded for static contacts in
[Sensor contacts and target lock](../behavior/sensor-contacts-and-target-lock.md).
The authored `+0x1E` corpus tops out at `11`, so nothing in shipped data reaches
it, but the runtime group index has no independent upper bound and the defect is
reproduced rather than corrected.

## Deliberately unresolved

Each item names the discriminator that would settle it.

- **Marker `+0x3E`.** Its `0x16`-byte width is inferred from the record tiling
  exactly, `0x28 + 0x16 = 0x3E` and `0x3E + 0x16 = 0x54`, and the one consumer
  that touches it treats it as a label. No writer exists anywhere.
  Discriminator: a writer, in this module or another, or a consumer that
  distinguishes it from `+0x28`.
- **`NAVP +0x18` values `1` versus `2`.** Two chunks author `2` and no consumer
  distinguishes it from `1`; both are merely nonzero to every reader found.
  Discriminator: a consumer that compares the field against a literal rather
  than against zero.
- **The marker count reset.** Four writers, none of which sets it to zero.
  Discriminator: a cross-module reference to `0x100B18C4`, or a mission-teardown
  path outside this module.
- **Whether `0x10066940` is the player's "drop nav point" command.** Its four
  callers set the ownership bit and the creating actor's handle, which fits, but
  the input binding was not traced. Discriminator: the input command byte that
  reaches any of the four callers.
- **Whether `NAVO` supplies a position.** Its recovered write set does not
  include one, and with zero shipped chunks there is nothing to check against.
  Discriminator: the full write closure of the `NAVO` handler, or a single
  shipped chunk from outside this archive.

## Reimplementation

`mercs_formats::bwd::navigation_markers` walks a parsed resource and returns one
record per `NAVP` chunk, in chunk order, carrying the chunk offset, the three
position `i32`s, the `16.16` scalar as a raw `i32`, the slot-in-use word, the
authored `u16` flag word exactly as stored, the owner handle, the owning group
index, the unscaled radius, the un-normalized objective-kind mask, and the name
bounded to `0x15` bytes with terminator presence reported separately.

It deliberately performs **none** of the runtime arithmetic: no coordinate
transform, no `100.0` radius factor, no division by `65536`. Those belong to
mission instantiation, and a format reader that folded them in would be
reporting a world it cannot see. It equally deliberately performs no
normalization of the flag word, on the same rule as
`contact_flag_records` — which is what makes the round-trip test for `0x0040`
meaningful: the reader surfaces a modded value that shipped data never contains.

`NavigationMarkerRecord::slot_in_use` exposes the one derived predicate that a
validator needs, so the `-3` rejection of the 374 kind-zero markers is testable
against a synthetic fixture.

`affiliation_records` returns the chunk offset and group index of every `AFFL`
chunk, and `affiliation_scope` replays the `-1`-initialised accumulator across
one resource, reporting each `AFFL` that writes it, each `GT\0\0` that inherits
it, and each `INCL` that begins a nested scope. The `AFFL` record itself is
specified in [BWD authored contact flag words](bwd-contact-records.md).

All of it is bounds-checked and returns typed errors rather than reading short
or panicking, including for `AFFL` and `NAVP` chunks that are one byte either
side of their fixed sizes.

## Related specifications

- [BWD authored contact flag words](bwd-contact-records.md)
- [Sensor contacts and target lock](../behavior/sensor-contacts-and-target-lock.md)
- [BWD objective target registration](bwd-objective-targets.md)
- [BWD world construction and resource dependencies](bwd-world-construction.md)
- [BWD STAR team and formation table](bwd-star.md)
