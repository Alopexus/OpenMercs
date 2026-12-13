# BWD `GPS\0` actor spawn records

Status: **the record map is complete and every field is attributed; the absence
of a coordinate is a recovered negative rather than a gap; the eight halfwords of
serialized state are returned as authored and all eight now have named consumers
elsewhere, slot 7 being the pilot's voice**

## Source identity

| Boundary | File | SHA-256 | Bytes |
| --- | --- | --- | ---: |
| Producer | `mercsw.dll` | `0E3D7CCCB004EB7DC9FF8F6E9935AE1A9A71DEE3A69E52DBFD1CF42543662376` | 732,672 |
| Corpus | `MW2.PRJ` | `1F4410C0B80F5AB62BFF64F1919B44E9123D8822365C4E77FD0D10A7FA178985` | 51,841,737 |

This table is complete: those are the only two files this document rests on.
Evidence type is `static` plus a read-only full-corpus scan. Chunk offsets include
the eight-byte chunk header. The authoring language calls the tag `gpspec`.

## The record has no coordinate, and that is the finding

Stated first because it was the expensive question. The numeric region runs from
`+0x08` to `+0x23` — 28 bytes — and printable text begins at `+0x24` in every one
of the 469 shipped records. Every one of those 28 bytes is attributed below, and
none of them is a position. The widest halfword anywhere in the region is 20,000
against a world the navigation markers reach 4,000,000 into, and no adjacent
32-bit triple spans it.

An actor is placed by the group it joins, at a navigation marker, through a
formation slot. See
[group placement and formations](../behavior/group-placement-and-formations.md).

## Layout, fixed 100 bytes

| Chunk offset | Type | Meaning |
| ---: | --- | --- |
| `+0x00` | `char[4]` | `GPS\0` |
| `+0x04` | `u32` | complete chunk size, always 100 |
| `+0x08` | `i16` | `scalar_08`; reaches model selection and nothing else |
| `+0x0A` | `i16` | referenced resource identifier |
| `+0x0C` | `u8` | group index, clamped against the 16-entry group table |
| `+0x0D` | `u8` | equal to `1` makes this actor its group's formation anchor |
| `+0x0E` | `u8` | copied into the runtime actor; **zero selects this actor's group as the player's group** |
| `+0x0F` | `u8` | read by nothing on the traced path |
| `+0x10` | `i16[8]` | serialized state, copied verbatim into the runtime actor |
| `+0x20` | `u16` | objective-kind mask |
| `+0x22` | `u16` | contact flag word |
| `+0x24` | `char[9]` | chassis `BWD` resource name |
| `+0x2D` | `char[9]` | `MEK` configuration name |
| `+0x36` | `char[0x16]` | **the unit's display name**, copied to the actor's `+0x110` |
| `+0x4C` | `char[0x16]` | a second name, usually a pilot, copied to the actor's `+0x126` |
| `+0x62` | `u8[2]` | read by nothing |

**This table is complete**: the fields tile the 100 bytes exactly, `+0x4C` plus
`0x16` reaching `+0x62` and two bytes remaining. Both remaining bytes are zero in
all 469 shipped records, and `+0x0F` is zero in all 469, so the two negatives are
measured rather than assumed.

### The two labels are what the HUD calls an actor

`0x100733E4` and `0x10073413` copy them to the runtime actor's `+0x110` and
`+0x126`, and the target readout draws both on their own lines, the pilot
above the unit — see [the HUD](../behavior/hud.md) — `+0x110` as the name, with
`Mech` substituted when it is empty, and `+0x126` on the tick a target
changes. See [the HUD](../behavior/hud.md).

The corpus says which is which. `bodyarmr` authors `SJ Elemental` in the first
and `MechWarrior Lania`, `MechWarrior Lee` and so on in the second; `timbrwlf`
authors `SJ Mad Cat` and `Star Commander Lane`; `vehiclei` authors `Hover
Truck` and `Rebel Command`.

| Measurement | Value |
| --- | ---: |
| records | 469 |
| with an empty `+0x4C` | 239 |

These are display names and not resource identifiers: the `bodyarmr` resource
is authored as *SJ Elemental* in every one of its spawns. A reader that shows
the chassis resource where the game shows a name labels an Elemental
`bodyarmr`, which is the fault a flight reported.

### The two name fields, and a legacy overread

The record's own layout gives each name nine bytes: `+0x24` to `+0x2C` and `+0x2D`
to `+0x35`, eight characters and a terminator.

Two consumers read the first field at two different widths. The resource opener
copies **twelve** bytes from `+0x24`, which runs three bytes into the second name
field; model selection copies **eight** and forces a terminator. The overread is a
hazard rather than a format rule — a terminator stops it for every shipped record
— and a reader must bound the field to what exists rather than reproduce it.

### `scalar_08`

The field reaches model selection as an argument alongside both names and has no
other consumer. One call site is not enough to support a role name, so it keeps a
neutral one.

### The eight halfwords at `+0x10`

They are copied verbatim into the runtime actor record at `+0x15C` through
`+0x16B` as a block (`0x10073389`), and this reader returns them as authored
rather than naming them individually. All eight have consumers now, and they
are named where those consumers are rather than here:

- slots 0 through 6 are the actor's AI configuration — the firing decision
  modulus, three sentinel-named ranges, the skill byte, a behaviour preset and
  a pilot record — in
  [AI targeting and navigation](../behavior/ai-targeting-and-navigation.md);
- **slot 7 is the pilot's voice index**, the actor's `+0x16A`, read only for
  an actor in the local player's group, in
  [lancemate voices](../behavior/lancemate-voices.md). Every one of the 469
  shipped records authors it as `0`; the values that matter are authored in
  the campaign shell's personnel records and arrive through the launch file.

## The second name settles a standing question

The `MEK` configuration namespace and the chassis `BWD` namespace do not share
symbols — `ANI00STD` against `ANIHILAT` — and the binding between them was
recorded as unrecovered, approximated by a three-letter name prefix. It is
authored here.

| Measurement | Value |
| --- | ---: |
| distinct `(chassis, configuration)` pairs | 91 |
| first names that are `BWD` symbols | **91 of 91** |
| second names that are `MEK` symbols | **91 of 91** |
| distinct chassis names | 70 |
| distinct configuration names | 65 |
| pairs whose first three letters agree | 23 of 91 |

**This table is complete.** The prefix heuristic would be wrong about 68 of the 91
shipped pairs, so it must not be used where a spawn record is available. It
remains the only option for a configuration reached some other way.

The reason it fails is visible in the first pair the authored list yields:
`JEN00STD` names the chassis `ISJENNER`. Chassis resources carry a faction prefix
that configurations do not, so the two names can disagree from their first
character, and no amount of prefix matching recovers the pair. A heuristic that
requires the names to start alike is not a weakened version of the rule; it is
looking at the wrong end of the string.

## Corpus distributions

Over all 469 shipped chunks in 316 resources. Every table is complete.

### `+0x0C`, the group index

Spans **0 through 11**: 6, 106, 93, 75, 73, 56, 30, 12, 10, 4, 2, 2 for groups 0
through 11, summing to 469. No record needs the out-of-range clamp. The range is
exactly the range `NAVP +0x1E` spans, which is independent corroboration that the
two fields index one namespace.

### `+0x0D`, the anchor flag

| Measurement | Value |
| --- | ---: |
| records with the flag set | 316 |
| resources with exactly one | 316 |
| resources with none or more than one | 0 |
| flag at the resource's first spawn | **316 of 316** |

One anchor per roster, always the first. The test is equality with `1`, not
merely nonzero, and this project's reader keeps that distinction.

### `+0x0E`, the role byte

| Authored | Records |
| ---: | ---: |
| `0` | 5 |
| `2` | 464 |

Only five shipped spawns select their group as the player's, so the player's group
is generally established elsewhere. No shipped record authors any other value.

### Resource references

The 469 records name 70 distinct resources, all chassis, by direct identifier.
**No shipped spawn uses the `-1` or `-2` name-resolution sentinels** that
[BWD world construction](bwd-world-construction.md) classifies for uniformity, so
that classification remains an observation for this family rather than a confirmed
rule.

## Where a spawn sits in a resource

All 469 are at block depth zero. In each spawn-bearing resource the budget record
precedes exactly one spawn and the rest follow each other, and nothing else
precedes a spawn anywhere. A spawn is therefore never inside the block placement
language, and the two never interact.

Chunk order is load-bearing: actors are created in chunk order, and the group
assigns formation slots by creation order, so a reader must not reorder or
deduplicate the sequence.

## Reimplementation

`mercs_formats::bwd::parse_actor_spawn_record` returns every field above, with
both names bounded to the eight bytes the handler copies and their terminator
presence reported separately, the group index returned **as authored** with the
clamp available as a separate method, and the anchor flag tested for equality with
one. `actor_spawn_records` collects them in chunk order.

`parse_actor_spawn` remains as the narrower reader that returns only the resource
reference with its sentinel classification, because the dependency-graph builder
wants that and nothing else.

## Related specifications

- [Group placement and formations](../behavior/group-placement-and-formations.md)
- [BWD formation tables](bwd-formation-tables.md)
- [BWD authored contact flag words](bwd-contact-records.md)
- [BWD objective target registration](bwd-objective-targets.md)
- [BWD world construction and resource dependencies](bwd-world-construction.md)
- [`MEK` chassis configurations](mek.md)
