# MGEO model linkage records

Status: **record length, field count, conversion, and the field 5 scale
confirmed; fields 0, 5 and 6 are named by traced consumers and the other four
keep positional names**

This specification is based on static analysis of `mercsw.dll` SHA-256
`0E3D7CCCB004EB7DC9FF8F6E9935AE1A9A71DEE3A69E52DBFD1CF42543662376`
together with a read-only full-corpus scan of `MW2.PRJ` SHA-256
`1F4410C0B80F5AB62BFF64F1919B44E9123D8822365C4E77FD0D10A7FA178985`.
Evidence type is `static` plus full-corpus validation.

## MGEO is not geometry

The tag invites the assumption that an `MGEO` resource holds model geometry. It
does not. All 132 shipped records are exactly 28 bytes: seven signed 32-bit
fields converted to `f32`. There is no count, no vertex array, no index array,
and no per-record variation in length. Model geometry lives in `POLY`; see
[POLY model geometry blocks](poly.md).

The two namespaces are disjoint in the shipped archive. `MGEO` names intersect
`POLY` names in **0** cases and `CEL` names in **0** cases.

## Layout

| Offset | Type | Working name |
| ---: | --- | --- |
| `+0x00` | `i32` | `field_0` |
| `+0x04` | `i32` | `field_1` |
| `+0x08` | `i32` | `field_2` |
| `+0x0C` | `i32` | `field_3` |
| `+0x10` | `i32` | `field_4` |
| `+0x14` | `i32` | `field_5` |
| `+0x18` | `i32` | `field_6` |

Each field is converted to `f32`. Field 5 is then multiplied by exactly
`2^-16`, bit pattern `0x37800000`. No other field carries a scale or a bias.

```text
decoded[i] = f32(field_i)
decoded[5] = f32(field_5) * f32::from_bits(0x37800000)
```

The scale must be spelled as a bit pattern rather than a decimal literal.
`2^-16` happens to be exactly representable, but the project rule exists so that
a recovered float can never drift through source spelling, and this constant is
no exception.

### Why field 5 is fixed point

Two facts together establish it. The scale is exactly `2^-16`, and **every one
of the 132 records has zero in that field's low sixteen bits**. A quantity
scaled by `2^-16` whose fractional half is always zero is a 16.16 fixed-point
value that shipped data happens to author on integer boundaries. A reader must
still decode the fractional half correctly, because authored or modified data
can populate it.

## Load trigger

An `MGDF` chunk in the world data is the sole trigger of an `MGEO` load. No
other traced path reaches this record family. Chunk-level detail belongs to
[BWD world construction and resource dependencies](bwd-world-construction.md).

## Corpus results

All 132 records parse under the fixed grammar above.

| Field | Corpus observation |
| --- | --- |
| `field_0` | 86 distinct values in 0 through 335,000 |
| `field_1` | zero in all 132 records |
| `field_2` | equals the negation of `field_0` in all 132 records |
| `field_3` | zero in all 132 records |
| `field_4` | zero in all 132 records |
| `field_5` | 6 distinct decoded values; low sixteen bits zero in all 132 records |
| `field_6` | 60 distinct values in 0 through 12,000 |

## Naming

All seven fields keep positional names. Their consumers are known, but those
consumers belong to other specifications, and importing a name across that
boundary here would record inference as a format field. The exact-negation
relationship between fields 0 and 2, and the three all-zero fields, are stated
as corpus properties rather than promoted into a semantic shape: an exact
correlation over 132 authored records is consistent with several different
authored quantities and does not discriminate between them.

### Field 5 is the torso-pan limit, in degrees

The exception, settled after this specification was written. The control
specification reads a chassis's torso-pan limit from the sixth integer of the
record an `MGDF` chunk names, converted from 16.16 fixed point — which is this
field, this record and this conversion. See
[articulated controls and jump jets](../behavior/articulated-controls-and-jump-jets.md).

The corpus agrees on the unit rather than merely permitting it. The decoded
values are `0`, `15`, `45`, `90`, `361` and `720`: whole degrees, with the two
above a full turn being how a freely rotating mount is authored, and they
distribute by actor class as an angle limit would — 82 of the 125 referenced
records carry `90`, and the eleven at `361` are turrets.

**The count of distinct values depends on which set is counted.** Six is across
all 132 records. Across the 125 an `MGDF` chunk actually names it is **five**,
because seven records — including the only one carrying `720` — are referenced
by no chassis. Both figures are right and neither refutes the other.

### Field 6 is the collision radius, in world units

The second exception, settled the same way and with a stronger anchor.

**The whole record is one object's tunable block, and the block names the
field.** The simulation's debug console at `0x1007222E` registers seven
consecutive pointers into a live movement object — `+0xE00`, `+0xE04`, `+0xE08`,
`+0xE0C`, `+0xE10`, `+0xE14` and `+0xE1C` — which is one pointer per field of
this record, in order. Field 5 lands on `+0xE14`, already known independently as
the torso-pan limit, so the run is pinned at a known point rather than counted
from one end and hoped over. Field 6 is `+0xE1C`. Note the gap: `+0xE18` is not
in the run.

`+0xE1C` is what the actor-versus-actor collision sweep sums with the other
actor's to get a separation distance, and what a lateral-offset helper displaces
a point by. See [actor collision](../behavior/actor-collision.md).

The corpus agrees on the unit here too, and this is the part that could not have
come out coincidentally: for a Mech the field tracks that chassis's own
symmetric extent in field 0 and sits just under it.

| Chassis | Field 0 | Field 6 |
| --- | ---: | ---: |
| `ATLAS` | 818 | 810 |
| `ANIHILAT` | 760 | 750 |
| `AWESOME` | 740 | 730 |
| `CATAPULT` | 654 | 640 |
| `ASSASSIN` | 522 | 510 |
| `BODYARMR` | 130 | 125 |

It is the authored half-width rounded down to something round. All 125
referenced records author a whole number; 63 of the 67 class-1 records fall
between 440 and 890, and the remaining four are the battle-armour records that
share the class. **Exactly one chassis authors zero** and it is a class-3
stationary, which is the right answer for something with no width of its own and
which `corpus_chassis` asserts rather than tolerates — a second zero would mean
a reader had drifted onto a field that is mostly zero.

### Field 1 is the eye's lift, and it is zero

Settled 2026-09-18 from the same seven-pointer run: field 1 is `+0xE04`. The
HUD's construction stores its address in `[0x100A6E58]` for the local player
(`0x10017404`), and exactly two readers add the float there to a height: the
view's fill, onto the camera's `y` at the aim node (`0x1002366A`), and the
reticle ray, onto its origin (`0x1006DE1A`). Nothing in `.text` writes it but
the record's own load, and the debug console at `0x1007226D` exposes it. So it
is a vertical lift of the pilot's eye above the aim node — and **it is zero in
all 132 records**, so the eye is the aim node on every shipped chassis. A
reader that leaves it out of the camera and the ray loses nothing.

### Field 0 is the ground clearance, in the same units

The third exception, and it comes from the same seven-pointer run: field 0 is
`+0xE00`. The simulation's physical update forms
`candidate_y - field_0 - support_height` to decide whether a contact is the
ground it is standing on, which makes the field **the height of an actor's origin
above its feet**. The swept collision query reads it again as the extent to
lengthen a path by when the travel is vertical.

Field 2 being the exact negation of field 0 in every shipped record makes the
pair a symmetric body range rather than a lone offset, which is consistent. For a
Mech the clearance sits within a few units of the collision radius — `ATLAS` 818
against 810 — and for an aircraft the two diverge hugely, `AEROMESA` authoring
35,000 against 750, which is what a flying object's resting height above ground
looks like.

See [actor collision](../behavior/actor-collision.md).

The other four fields keep their positional names.

## Reimplementation

`mercs_formats::mgeo` parses one record and requires exactly 28 bytes; a 27- or
29-byte payload is rejected rather than padded or truncated. It exposes the
seven raw `i32` next to the seven decoded `f32`, with the `2^-16` scale applied
to field 5 only and written as `f32::from_bits(0x37800000)`.

Two observations are reported rather than enforced:

- `MgeoRecord::scaled_field_has_fraction` reports a nonzero low half of field 5;
- `MgeoRecord::matches_shipped_shape` reports whether fields 1, 3 and 4 are zero
  and field 2 negates field 0.

A record that fails either check still parses. Enforcing a corpus correlation
would turn an observation into a format rule.

Tests are synthetic fixtures written from this specification. None of them loads
an original file.

## Open items

- Fields 1, 3 and 4 are zero in every shipped record and no consumer has been
  traced for any of them.
- Field 2 is the exact negation of field 0, which makes it the other end of a
  symmetric range; no consumer reads it directly.

Four items are closed. `field_5` is the torso-pan limit in degrees, `field_6` is
the collision radius and `field_0` is the ground clearance, both in world units,
all as above.
And the `MGDF` chunk's layout is now specified in
[BWD world construction and resource dependencies](bwd-world-construction.md);
`mercs_formats::bwd::model_definition_records` reads it, and all 125 shipped
chunks resolve to an `MGEO` record by name.

## Related specifications

- [PRJ resource archive](prj.md)
- [POLY model geometry blocks](poly.md)
- [BWD world construction and resource dependencies](bwd-world-construction.md)
