# PRJ resource archive — research notes

- Evidence: static inspection of Titanium `MW2.PRJ` archives and the legacy
  indexed-resource accessors
- Confidence: directory and indexed-group lookup confirmed for both Titanium
  archives; top-level envelope traversal remains variant-sensitive
- Last updated: 2026-08-14

## File header

All integers below are little-endian.

| Offset | Size | Working name | Observation |
|---:|---:|---|---|
| 0 | 4 | `magic` | ASCII `PROJ` |
| 4 | 4 | `declared_size` | Actual file length minus 8 in both samples |
| 8 | 4 | `unknown_08` | `0x0C070162` in both samples; meaning unknown |

The neutral `unknown_08` name is intentional. It must not be named as a version,
flags, date, or checksum without additional evidence.

## DDIT directory

The first chunk begins at file offset 12 and is `DDIT`. Resource code retains
this complete chunk, including its eight-byte envelope, as the directory base.

| DDIT-relative offset | Size | Meaning |
| ---: | ---: | --- |
| `0x00` | 4 | `DDIT` tag |
| `0x04` | 4 | chunk payload size |
| `0x08` | 4 | unknown |
| `0x0C` | 2 | active group count |
| `0x0E` | variable | 24-byte group descriptors |

Both Titanium variants have 28 active groups. The complete chunk reserves space
for more descriptors; bytes beyond the active count must not be interpreted as
live groups.

Each group descriptor is:

| Offset | Size | Meaning |
| ---: | ---: | --- |
| `0x00` | 4 | uppercase group tag, NUL-padded |
| `0x04` | 4 | absolute `INDX` chunk offset |
| `0x08` | 4 | complete `INDX` chunk size |
| `0x0C` | 4 | absolute `SYMB` chunk offset |
| `0x10` | 4 | complete `SYMB` chunk size |
| `0x14` | 2 | offset from resource envelope to content |
| `0x16` | 2 | bias subtracted by the legacy size accessor |

The last two values are 62 and 58 in every observed active descriptor. Their
four-byte difference causes the legacy accessor to read four bytes beyond the
resource content. This is an observed compatibility behavior; the modern
parser exposes the bounded content size separately.

## INDX and SYMB chunks

Both chunks use a 22-byte header:

| Offset | Size | Meaning |
| ---: | ---: | --- |
| `0x00` | 4 | `INDX` or `SYMB` |
| `0x04` | 4 | chunk payload size |
| `0x08` | 4 | unknown |
| `0x0C` | 4 | owning group tag |
| `0x10` | 2 | slot capacity |
| `0x12` | 2 | active/high-water value |
| `0x14` | 2 | unknown |

`INDX` then stores `capacity` eight-byte entries. Entry zero is reserved;
remaining entries are addressed directly by resource ID:

```text
u32 absolute_resource_envelope_offset
u32 complete_resource_envelope_size
```

`SYMB` stores `capacity` 18-byte slots:

```text
byte name[16]       // NUL-padded ASCII
u16  resource_id
```

Empty symbol slots contain a blank name and ID zero. Both Titanium variants'
`MEK` groups have capacity 303 and 295 active symbols, with unique IDs 1
through 295.

## `SYMB` is not how the shipped modules resolve a name

Confidence: `confirmed`, evidence `static` plus whole-file measurement.

This section is placed immediately after the `SYMB` description because reading
that description alone leads to a wrong conclusion about run-time behaviour.

**Neither shipped module contains the literal `SYMB` or `INDX` at all.** A
byte-pattern scan over the whole of each file finds zero occurrences of either
tag in `mercsw.dll` and zero in `MW2SHELL.DLL`; the shell contains `DDIT` exactly
once. `SYMB` is authoring-side metadata. It is authoritative for this project's
tooling, and it is what the directory-driven readers in `mercs-formats` use, but
it is not the mechanism the original game uses to turn a name into an identifier.

The mechanism the original uses is the `TABL` group, described next.

## The `TABL` name tables

Confidence: `confirmed` for the grammar, the group mapping, the agreement counts
and the run-time consumer; evidence `static` plus a full-corpus scan.

The `TABL` group holds 20 indexed resources and 192,500 content bytes.
**Nineteen of them are tables.** Resource 13 does not begin with the tag and is
not one; its envelope declares different content. This table is complete over the
group's index, obtained by walking every `INDX` entry.

Resource content:

| Offset | Size | Meaning |
| ---: | ---: | --- |
| `0x00` | 4 | `TABL` |
| `0x04` | 4 | zero in all nineteen; no consumer |
| `0x08` | 4 | entry count; the consumer reads only its low halfword, as `i16` |
| `0x0C` | variable | 12-byte entries |

Each entry is a ten-byte name followed by a `u16` resource identifier. **Every
name byte is stored negated**, as `(-c) & 0xFF`, and the name is NUL-padded. The
field is ten bytes because the consumer copies ten; bytes 8 and 9 are zero in all
16,001 shipped entries and no shipped name exceeds eight characters, so the last
two bytes are unexercised padding.

Bound a table at `12 + 12 * count`. The remainder is envelope slack, which is 12
bytes in all nineteen live resources but 12, 22 and 32 bytes in superseded copies
retained in the `FREE` group — so the slack is **not** part of the grammar and
must not be read as a terminator record.

### Each table mirrors one group

Agreement between each table and its group's `SYMB` entries, compared
case-insensitively. This table is complete over the twenty `TABL` resources; the
mapping was derived by testing every table against every group rather than by
assuming it, and every assignment is unambiguous.

| Table | Group | Entries | Agreements | Group symbols | Unreachable |
| ---: | --- | ---: | ---: | ---: | ---: |
| 1 | `BWD` | 2,568 | 2,568 | 2,569 | 1 |
| 2 | `POLY` | 9,155 | 9,155 | 9,155 | 0 |
| 3 | `ANIM` | 46 | 46 | 46 | 0 |
| 4 | `PAL` | 122 | 122 | 122 | 0 |
| 5 | `CPIT` | 1 | 1 | 1 | 0 |
| 6 | `HUD` | 2 | 2 | 2 | 0 |
| 7 | `MGEO` | 132 | 132 | 132 | 0 |
| 8 | `MEK` | 295 | 294 | 295 | 1 |
| 9 | `CEL` | 2,621 | 2,621 | 2,627 | 6 |
| 10 | `SNDS` | 715 | 714 | 715 | 1 |
| 11 | `LUMA` | 5 | 5 | 5 | 0 |
| 12 | `SHP` | 248 | 248 | 248 | 0 |
| 13 | — | — | — | — | not a table |
| 14 | `XYC` | 20 | 20 | 20 | 0 |
| 15 | `MUS` | 26 | 26 | 26 | 0 |
| 16 | `FONT` | 6 | 6 | 6 | 0 |
| 17 | `NTXT` | 11 | 11 | 11 | 0 |
| 18 | `MTAB` | 1 | 1 | 1 | 0 |
| 19 | `GIF` | 2 | 2 | 2 | 0 |
| 20 | `PCX` | 25 | 25 | 25 | 0 |
| **Total** | | **16,001** | **15,999** | | **9** |

Nine of the 28 groups have no table: `FREE`, `ARCH`, `TABL` itself, `MENU`,
`DISP`, `XMID`, `TEXT`, `MWK`, and `AIT`.

### The two disagreements are one phenomenon

`MEK` and `SNDS` each have exactly one symbol their table does not reproduce. In
both cases the `SYMB` name is the table's name with a two-character
de-duplication suffix appended, filling the eight-byte limit, and the un-suffixed
base name occurs nowhere else in that group. These are the **only two such
symbols in the entire archive**.

The consequence is behavioural rather than cosmetic: the shipped shell cannot
resolve those two resources by their `SYMB` name, because the table it consults
does not carry that spelling.

The nine unreachable symbols fail for **two different reasons**, and merging them
produces a wrong diagnosis:

| Cause | Symbols | Where |
| --- | ---: | --- |
| the table never received a late archive addition | 7 | 1 in `BWD`, 6 in `CEL` |
| the table holds the un-suffixed base name against a de-duplicated symbol | 2 | 1 in `MEK`, 1 in `SNDS` |

Only the first seven are staleness, and only they would be fixed by regenerating
the tables. The other two are a name-spelling mismatch between the two
namespaces, which regeneration would not obviously resolve: the symbol carries a
suffix and the table carries the base name, and nothing observed says which
spelling the authoring tool considers canonical. The suffix takes the shape of a
short-name de-duplication marker, but no producer for it has been traced, so that
resemblance is recorded and not relied upon.

### The tables are live, not authoring residue

The campaign shell resolves a name through a primitive that takes a group index
and a name, acquires that group's `TABL` resource, reconstructs each negated
name, compares case-insensitively, and returns the entry's identifier or `-1`.
It has 22 call sites in 16 functions, including the mission-launch actor-spawn
path — ordinary shell code, well outside any authoring region. Eight sites pass
a literal group index, and every recovered constant matches the group its
like-numbered table mirrors, which confirms the mapping from code rather than
from name agreement alone.

The simulation module resolves sound names through the same mechanism; see
[BWD audio records](bwd-audio-records.md).

A compiled array in the shell maps a group index back to its table's resource
name for diagnostic text only. **It is incomplete**, omitting several of the
nineteen, and it is reachable only through a data table, which is exactly the
class of constant an instruction-operand scan cannot see. Do not treat it as an
enumeration of the tables. Its exact extent is a worker measurement that the
coordinator did not reproduce; the mapping table above was reproduced and does
not depend on it.

The field-level specification and the reader are in
[Archive TABL name tables](tabl.md).

## Resource envelope

Ordinary indexed resources begin with a `DATA` chunk. The common 62-byte
envelope contains the group tag, resource ID, symbolic name, and filename-like
identifier before the format-specific content. These inner metadata fields are
not all semantically named yet.

Safe content bounds are:

```text
content_offset = stored_offset + group.resource_content_offset
content_size   = stored_size   - group.resource_content_offset
```

The original accessor instead returns `stored_size - resource_size_bias`,
which is four bytes longer in the observed archive. Importer code should use
the bounded content size; a Classic compatibility layer may reproduce the
legacy read only where evidence shows the extra bytes matter.

## Observed top-level record envelope

Beginning at offset 12, the 8-bit-color archive is fully traversable as:

| Relative offset | Size | Field |
|---:|---:|---|
| 0 | 4 | Uppercase ASCII tag |
| 4 | 4 | Payload byte length |
| 8 | variable | Payload |

Records are packed without alignment padding. Observed tags are `DDIT`,
`DATA`, `FREE`, `INDX`, and `SYMB`.

Straight-line traversal of the 16-bit-color archive reaches 5,114 valid records
and then enters a variant-specific area. The recovered `DDIT` directory now
provides authoritative group index and symbol offsets, so parser work does not
need byte-scanning resynchronization. The unresolved straight-line issue remains
evidence that the top-level chunk stream is not uniformly described by the
simple envelope.

Do not implement byte-scanning resynchronization as a format rule. Prefer the
directory's explicit offsets for indexed-resource discovery.

## The `FREE` group retains recoverable deleted content

Confidence: `confirmed`, evidence `static` plus full-file measurement.

`FREE` is one of the 28 active groups in the `DDIT` directory, and its resource
envelopes are enumerated exactly like any other group's. They are not empty.

A whole-file byte scan for well-formed `OBJ\0` chunks — the four-byte tag
followed by a declared complete size of exactly 60 — finds **19,025**. A walk
driven by the directory, restricted to the `BWD` group, finds **18,903**. Every
one of the 19,025 lies inside an enumerated resource envelope; the 122-chunk
difference lies inside six `FREE`-group resources, in runs that chain correctly
at the 60-byte stride.

This matters in two directions. A reimplementation must not treat a raw
tag scan as a corpus census: the live authoritative figure is 18,903, and a
scan-derived 19,025 silently mixes deleted content into a distribution. In the
other direction, the `FREE` group is a genuine source of superseded authored
data, and content that appears only there — one build-scale triple does — must
never be presented as shipped.

The general rule already stated above applies with force here: prefer the
directory's explicit offsets, and do not byte-scan to discover resources.

## Parser behavior

`mercs-formats::prj::parse` is strict and rejects the first structural issue.
`mercs-formats::prj::scan` preserves the valid prefix and reports the issue in a
structured result. `mercs-formats::prj_directory` independently parses `DDIT`,
`INDX`, and `SYMB`, validates all derived bounds, and returns only bounded
resource content. All APIs validate the declared file size.
