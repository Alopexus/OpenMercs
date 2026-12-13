# BWD compiled object records

Status: **chunk framing, the collision-category flag field, the placement flag
bit `0x800` and the per-axis build scale confirmed; the remaining object fields
are specified as a placement record in
[BWD block placement](bwd-scene-placement.md)**

Compiled BWD resources contain fixed 60-byte `OBJ\0` chunks. The runtime object
loader reads a 32-bit flag word at chunk offset `+0x34`, then copies its low 16
bits into the constructed 3D-object descriptor. Collision consumers classify
that descriptor with `flags & 0x00F0`; this is independent of the actor's BWD
`GP` movement class.

| Chunk offset | Type | Confirmed use |
| ---: | --- | --- |
| `+0x00` | `char[4]` | `OBJ\0` tag |
| `+0x04` | `u32` | complete chunk size, normally 60 |
| `+0x0A` | `i16` | attachment; `-2` selects the enclosing block's anchor |
| `+0x0E` | `i32[3]` | per-axis build scale |
| `+0x34` | `u32` | authored object flags |
| `+0x38` | `i16` | loader resource reference; `-1` requests allocation |

**This table is a subset.** It lists the fields this document makes a claim
about. The complete 60-byte layout — instance key, node kind, rotation,
translation, and build parameter as well as the rows above — is in
[BWD block placement](bwd-scene-placement.md), which owns the record as a whole.

The `mercs-formats` reader exposes the full flag word, category nibble, and
whether authored bit `0x0200` is set. It does not name the category values.
One consumer names one: the section-destruction throw gives a debris mover
to a node of category `0x70` whether or not it carries a section tag
(`0x10014CFD`–`0x10014D05`), and in the shipped chassis that is what the
bare muzzle and mount nodes carry — 1,027 of the 1,028 untagged nodes with
no geometry at the nearest detail level, against 209 untagged decal and
logo parts at category zero, which the throw removes without a body. See
the thrown part;
`mercs_assets::chassis_model::THROWABLE_CATEGORY` carries the value.
Runtime construction can augment descriptor/collision state, so absence of an
authored bit is not necessarily absence of the corresponding runtime property.

The Titanium archive corpus contains 18,903 records and categories `0x00`,
`0x10`, `0x60`, `0x70`, `0x90`, `0xA0`, and `0xC0`. It contains no `0xB0`
record and no authored `0x0200` bit. The behavioral consequences of `0xB0` are
documented in
[Collision damage and object categories](../behavior/collision-damage.md).

This word reaches the 3D-object descriptor at `+0x02` and is not a sensor
contact flag word; the authored contact flag words live in `GT\0\0` and `GPS\0`
and are specified in
[BWD authored contact flag words](bwd-contact-records.md).

## Bit `0x800` is a placement bit, not a collision bit

The flag word carries one more authored bit, and it belongs to a different
subsystem from the category nibble.

**2,284 records set bit `0x800`. 2,284 records have `attachment == -2`. The same
2,284 records do both.** This is an exact biconditional over the whole archive,
with no exception in either direction, and `-2` is the attachment sentinel
meaning "anchored to the enclosing block". Bit `0x800` is therefore a redundant
authored marker for a block-anchored root.

Two consequences for a reader.

- It does not participate in collision classification. `flags & 0x00F0` is
  unaffected by it, and no shipped record combines `0x800` with a nonzero
  category nibble.
- Where the two fields could ever disagree, prefer the attachment field: it
  carries strictly more information, since a value other than `-1` or `-2` also
  names a parent instance. A disagreement is a data defect worth reporting, not
  a case to settle by precedence.

## The build scale is three integers, not one

The three `i32` values at `+0x0E`, `+0x12`, and `+0x16` are a **per-axis integer
multiplier** applied to model vertices when the placed model is built. They are
converted by a bare integer-to-float load with no divisor, so a stored `1` means
`1.0` and a stored `50` means `50.0`. There is no fixed-point interpretation
here; the record's rotation fields, twelve bytes later, are fixed point and are
converted as such in the same straight-line code.

The scale is a **vector**. Of the 1,092 shipped records with a non-identity
triple, 555 are anisotropic. It also never enters a matrix: it acts in vertex
space only. The authoring distribution, the reconciliation with the
model-to-world scale, and the double-application hazard are in
[BWD block placement](bwd-scene-placement.md) and
[POLY model geometry blocks](poly.md).

`mercs_formats::bwd_scene` exposes the triple as a neutral `i32` array and does
not convert it, apply it, or compare it against `1`.

## Related specifications

- [BWD block placement](bwd-scene-placement.md)
- [BWD model-state records](bwd-model-states.md)
- The runtime scene graph
- [POLY model geometry blocks](poly.md)
- [BWD world construction and resource dependencies](bwd-world-construction.md)
