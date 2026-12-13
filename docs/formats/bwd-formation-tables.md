# BWD `FTBL` formation tables

Status: **record framing, slot layout, both capacity gates and the fixed-point
divisor confirmed; the heading of the anchor's own slot has no recovered
consumer and is recorded as such**

## Source identity

| Boundary | File | SHA-256 | Bytes |
| --- | --- | --- | ---: |
| Producer | `mercsw.dll` | `0E3D7CCCB004EB7DC9FF8F6E9935AE1A9A71DEE3A69E52DBFD1CF42543662376` | 732,672 |
| Corpus | `MW2.PRJ` | `1F4410C0B80F5AB62BFF64F1919B44E9123D8822365C4E77FD0D10A7FA178985` | 51,841,737 |

This table is complete: those are the only two files this document rests on.
Evidence type is `static` plus a read-only full-corpus scan. Chunk offsets include
the eight-byte chunk header.

## What a formation template is

A `STAR` record names a formation; `FTBL` defines one. A template is a name and up
to eight slots, and each slot is an offset and a heading. It is **relative**: the
offsets are in the frame of the group's formation anchor and mean nothing until a
group is placed. How that happens is
[group placement and formations](../behavior/group-placement-and-formations.md);
this document owns the record.

The authoring language calls the tag `formation`.

## Layout

| Chunk offset | Type | Meaning |
| ---: | --- | --- |
| `+0x00` | `char[4]` | `FTBL` |
| `+0x04` | `u32` | complete chunk size, including header |
| `+0x08` | `char[0x10]` | template name |
| `+0x18` | slot[] | `0x0C`-byte slot records |

This table is complete: the four rows account for every byte of the chunk.

The slot count the loader computes is

```text
(chunk_size - 0x18) / 0x0C
```

and the subtraction is **unsigned**, so a chunk shorter than `0x18` produces a
very large count that fails the capacity gate and the chunk is refused. The
division floors, so payload bytes after the last complete slot are invisible to
the loader; this project's reader reports them instead.

### Slot record, fixed 12 bytes

| Slot offset | Type | Meaning | Units |
| ---: | --- | --- | --- |
| `+0x00` | `i32` | offset along X from the anchor | world units, no scale |
| `+0x04` | `i32` | offset along Z from the anchor | world units, no scale |
| `+0x08` | `i32` | heading | `16.16` fixed-point degrees |

This table is complete: the three integers are the whole slot.

The first two are converted with a bare integer-to-float conversion and no
multiplier. The third is converted and then multiplied by exactly `2⁻¹⁶`, in the
same straight-line code — the same shape as the `BLKX` rotations and `NAVP +0x14`,
and the same argument settles it: **all 966 shipped `NAVP +0x14` values are exact
multiples of 65,536**, so the divisor produces whole degrees rather than
arbitrary fractions.

The heading is **absolute**, not an offset from the anchor's heading. The
placement path writes it straight into the member's Y rotation while rotating the
member's *position* by the anchor's matrix, and that asymmetry is recorded in the
behaviour specification rather than resolved here.

## Two capacity gates

| Gate | Value | What happens when it fails |
| --- | ---: | --- |
| slots per template | 8 | the whole chunk is refused; nothing is truncated |
| templates per load | 32 | the chunk is refused and the load continues without it |

This table is complete for the gates on this path.

The second is a *per-load* budget rather than a per-resource one, and it has no
growth path. The archive holds 34 chunks in total, so an unusually large closure
could reach it; no shipped closure is known to.

The eight-slot capacity is the same width as the runtime group's member array and
as the three per-group float arrays, so the three agree and a template can address
every member of a full group.

## Corpus results

Reproduced by `crates/mercs-assets/tests/integration/corpus_group_placement.rs` over the whole
`BWD` group.

| Measurement | Value |
| --- | ---: |
| `FTBL` chunks | 34 |
| resources containing at least one | 20 |
| distinct names, case-folded | 24 |
| templates declaring 5 slots | 33 |
| templates declaring 8 slots | 1 |
| templates with any other slot count | 0 |
| chunks that fail to parse | 0 |

**This table is complete**: 33 and 1 sum to 34 with no residue.

Five names are defined more than once — `bridge` and `elm` twice, `platoon` four
times, `sline` five times, `wait` twice. The loader appends unconditionally and
the lookup takes the **first** match in table order, so a later duplicate is
shadowed rather than merged. A reader must not deduplicate by name, because which
copy wins depends on load order.

One name a `STAR` record uses, `line`, is defined by no `FTBL` anywhere in the
archive. The consequence belongs to the placement path and is recorded there.

### The slot heading

| Measurement | Value |
| --- | ---: |
| slots across all 34 chunks | 173 |
| with a nonzero heading | 40 |
| templates with at least one | 12 |
| whole multiples of 65,536 | **173 of 173** |

**This table is complete.** The authored set is 0, 52, 90, 104, 180, 208 and 270
degrees. 133 slots author zero, and since the placement path does not compose the
value with the group's heading, those members face world `+Z` whatever direction
their group was placed facing. The behavioural consequence belongs to
[group placement and formations](../behavior/group-placement-and-formations.md).

### Name resolution folds case

`STAR` matches the formation name case-insensitively, and the two namespaces do
not agree on case, so a comparison must fold it. The readers return names as
stored; folding them there would hide the disagreement, which is the same rule
already applied to `MGDF` against `MGEO`.

## Reimplementation

`mercs_formats::formation` provides a bounds-checked reader for one `FTBL` chunk
and returns the name with its terminator presence reported separately, plus one
record per slot carrying the slot index and the three authored integers.

Three boundaries are deliberate:

- **The heading is returned as the authored `16.16` integer**, with a helper that
  divides by `65536`. The conversion is available and never applied on the way in.
- **Nothing is rotated, translated or scaled.** Turning an offset into a world
  position needs the anchor, which is a runtime quantity a record reader cannot
  see.
- **A slot count above the loader's capacity is an error, not a truncation**,
  because the original refuses the whole chunk and a reader that kept the first
  eight slots would invent a template the game never had.

## Related specifications

- [Group placement and formations](../behavior/group-placement-and-formations.md)
- [BWD `STAR` team and formation table](bwd-star.md)
- [BWD actor spawn records](bwd-actor-spawn.md)
- [BWD navigation markers](bwd-navigation-markers.md)
- [BWD world construction and resource dependencies](bwd-world-construction.md)
