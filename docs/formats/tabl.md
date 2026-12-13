# `TABL` name-to-identifier resolution tables

Status: **the resource grammar, the entry layout, the stored-name negation, the
signed low-halfword count, the case-insensitive lookup and the miss sentinel are
confirmed; the table-to-group mapping is confirmed by exhaustive cross-testing;
the two symbols the tables cannot resolve are confirmed and their cause is
identified; what the word at `+0x04` is for remains unclaimed**

## Source identity

| Boundary | File | SHA-256 |
| --- | --- | --- |
| Campaign/shell consumer | `MW2SHELL.DLL` | `3216B2F1FFD752796CBDCE831F1DE87EE4C969600FA92695DAC3AADCB25828D3` |
| Simulation | `mercsw.dll` | `0E3D7CCCB004EB7DC9FF8F6E9935AE1A9A71DEE3A69E52DBFD1CF42543662376` |
| Corpus | `MW2.PRJ` | `1F4410C0B80F5AB62BFF64F1919B44E9123D8822365C4E77FD0D10A7FA178985` |

This table is complete: those are the only three files this document rests on.

Evidence type is `static` plus a read-only full-corpus scan. **No original name
is reproduced anywhere in this document.** A `TABL` resource is literally a list
of original resource names, so every result below is stated as a count or an
agreement rate. That constraint is a reporting rule, not a limitation of the
measurement.

## Stated first: this is what resolves a name, and `SYMB` is not

Confidence `confirmed`, evidence `static`.

[The PRJ resource archive](prj.md) describes a per-group `SYMB` chunk that maps
a sixteen-byte name to a resource identifier, and it is easy to read that as the
mechanism the game uses to find a resource by name. **It is not the mechanism
the shipped modules use.**

- Neither `MW2SHELL.DLL` nor `mercsw.dll` contains the four-byte tag `SYMB`, and
  neither contains `INDX`.
- The shell resolves a name to an identifier through `TABL` at **22 call sites
  across 16 functions**, and the mission-launch path reaches them.

`TABL` is therefore live run-time machinery rather than authoring residue left
in the archive. That distinction is the reason this specification exists: a
reimplementation that builds its name lookup on the directory's symbol chunks
will resolve names the original cannot, and will fail to reproduce the two
resolution failures recorded below.

The claim is bounded to one step. This document says how a **name becomes an
identifier**. How an identifier then becomes a resource offset is the archive
directory's business and is unaffected; see [the PRJ archive](prj.md).

## Resource inventory

Confidence `confirmed`, evidence `static` over the archive.

The archive holds **20 indexed resources** in the group that carries these
tables, and **19 of them are tables**. Resource 13 does not begin with the tag
and is not a `TABL` chunk at all.

The off-by-one is worth stating explicitly because a reimplementation that sizes
an array from the resource count and then parses every slot will fail on that
one resource, and because "twenty tables" was the working figure before the
resources were checked individually.

## Resource grammar

| Offset | Type | Meaning |
| ---: | --- | --- |
| `+0x00` | `char[4]` | the tag `TABL` |
| `+0x04` | `u32` | zero in all 19 tables; no recovered consumer |
| `+0x08` | `u32` | entry count — but see below |
| `+0x0C` | entry[count] | 12 bytes each |

This table is complete for the header: twelve bytes, none unaccounted for.

### The count is a signed halfword

Confidence `confirmed`, evidence `static`.

The field at `+0x08` is 32 bits wide in the file. **The consumer reads only its
low halfword, and reads it as a signed `i16`.** The high halfword is never
examined.

Every shipped table declares a count that fits comfortably in a positive `i16`,
so no shipped resource distinguishes the two readings — which is exactly why the
distinction has to be written down rather than discovered later. A table
declaring more than 32,767 entries, or a resource whose high halfword is not
zero, behaves differently under the two readings.

## Entry

| Offset | Type | Meaning |
| ---: | --- | --- |
| `+0x00` | `u8[10]` | name, each byte stored negated, NUL-padded |
| `+0x0A` | `u16` | resource identifier |

This table is complete: twelve bytes, both fields read.

### The name field is ten bytes, and two of them are never used

Confidence `confirmed`, evidence `static` plus full-corpus measurement.

The consumer copies **ten** bytes out of the entry, not eight. Eight is the
tempting figure because it is the width every shipped name actually needs:

| Measurement | Value |
| ---: | --- |
| shipped entries | 16,001 |
| entries whose byte 8 or byte 9 is non-zero | **0** |
| longest shipped name | 8 bytes |

This table is complete for the name field's occupancy.

So the last two bytes are **unexercised padding rather than absent structure**.
A reader that copies eight bytes matches every shipped table and diverges from
the original the moment a longer name exists. This project's reader takes the
full ten and reports a field with no terminator in it, which no shipped entry
has.

### The stored negation

Confidence `confirmed`, evidence `static`.

Each name byte is stored as its two's-complement negation:

```text
stored = (-character) & 0xFF
character = (-stored) & 0xFF
```

The transform is its own inverse, and a NUL is its own negation, so the
terminator survives it unchanged and padding bytes stay zero. The practical
consequence is that a stored name is not legible as text in a hex view, which is
worth knowing before concluding that a resource is compressed or encrypted.

## Lookup

Confidence `confirmed`, evidence `static`.

| Property | Rule |
| --- | --- |
| comparison | case-insensitive |
| scan | linear, in stored order |
| miss | returns `-1` |

This table is complete for the lookup's observable behaviour.

The miss result is a **sentinel, not an error**. Callers test the returned value
rather than a status, so a reimplementation that raises an error on a missing
name changes control flow at 22 call sites.

No shipped table carries a duplicate name, so the tie-break is untested against
shipped data; nothing in the grammar forbids one, and this project's reader
returns the first match in stored order.

## Extent and slack

Confidence `confirmed`, evidence `static` plus full-corpus measurement.

A table occupies exactly:

```text
extent = 12 + 12 * count
```

Bytes past that inside the resource's bounded content are **envelope slack and
are not part of the grammar**. The measurement that settles this is the spread:

| Population | Slack after the last entry |
| --- | --- |
| all 19 live tables | 12 bytes |
| superseded copies | 12, 22, or 32 bytes |

This table is complete for the slack widths observed.

A single constant across the live set would have been easy to mistake for a
trailer record. The superseded copies show it is not one, because a trailer
record does not change width. A reader must bound at the computed extent and
report the remainder without interpreting it.

## Table-to-group mapping

Confidence `confirmed`, evidence `static` plus full-corpus measurement.

The mapping was derived by testing **every table against every group** rather
than by assuming that table *n* serves group *n*. Each row therefore records a
measured agreement rate, not an assignment.

| Table | Group | Entries | Agreements | Group symbols | Symbols the table cannot reach |
| ---: | --- | ---: | ---: | ---: | ---: |
| 1 | `BWD` | 2,568 | 2,568 | 2,569 | 1 |
| 2 | `POLY` | 9,155 | 9,155 | 9,155 | 0 |
| 3 | `ANIM` | 46 | 46 | 46 | 0 |
| 4 | `PAL` | 122 | 122 | 122 | 0 |
| 5 | `CPIT` | 1 | 1 | 1 | 0 |
| 6 | `HUD` | 2 | 2 | 2 | 0 |
| 7 | `MGEO` | 132 | 132 | 132 | 0 |
| 8 | `MEK` | 295 | **294** | 295 | 1 |
| 9 | `CEL` | 2,621 | 2,621 | 2,627 | 6 |
| 10 | `SNDS` | 715 | **714** | 715 | 1 |
| 11 | `LUMA` | 5 | 5 | 5 | 0 |
| 12 | `SHP` | 248 | 248 | 248 | 0 |
| 13 | — not a table | — | — | — | — |
| 14 | `XYC` | 20 | 20 | 20 | 0 |
| 15 | `MUS` | 26 | 26 | 26 | 0 |
| 16 | `FONT` | 6 | 6 | 6 | 0 |
| 17 | `NTXT` | 11 | 11 | 11 | 0 |
| 18 | `MTAB` | 1 | 1 | 1 | 0 |
| 19 | `GIF` | 2 | 2 | 2 | 0 |
| 20 | `PCX` | 25 | 25 | 25 | 0 |
| **Total** | | **16,001** | **15,999** | | **9** |

**This table is complete.** Every one of the 19 tables appears, every group it
was tested against is accounted for, and the entry column sums to the corpus
total with nothing left over.

Sixteen of the nineteen tables agree with their group on **every** entry. The
whole of the disagreement is two entries.

## The two entries that do not resolve

Confidence `confirmed`, evidence `static` plus full-corpus measurement.

The `MEK` table agrees on 294 of 295 and the `SNDS` table on 714 of 715. These
are not two unrelated anomalies; they are one phenomenon appearing twice.

In each case the archive's symbol carries a **two-character de-duplication
suffix** that the table's entry does not. The table stores the unsuffixed form,
the symbol stores the suffixed form, and a case-insensitive comparison of the
two fails.

**These are the only two such symbols in the entire archive.** That is what
raises the finding above coincidence: the suffix convention is used twice, and
both uses break the name lookup.

The consequence is behavioural rather than cosmetic. The shipped shell **cannot
resolve those two resources by their symbol name**, because the only mechanism
it has for doing so is the table, and the table's entry names something the
archive does not contain. Whether either resource is reachable by some other
route — a compiled identifier, a different table, or not at all — is not settled
here and is listed in [Open items](#open-items).

A reimplementation that resolves names through the directory's symbol chunks
will resolve both of these successfully, and will therefore reach two resources
the original never reaches from a name.

## Nine symbols are unreachable, for two different reasons

Confidence `confirmed`, evidence `static` plus full-corpus measurement.

Nine group symbols cannot be reached through a table. They decompose cleanly:

| Cause | Symbols | Groups |
| --- | ---: | --- |
| the table carries no entry for the symbol at all | 7 | `BWD` 1, `CEL` 6 |
| the entry exists but omits the symbol's de-duplication suffix | 2 | `MEK` 1, `SNDS` 1 |
| **total** | **9** | |

This table is complete and accounts for every unreachable symbol.

**The two halves fail for different reasons, and merging them gives the wrong
conclusion.** Read together they look like one story — "the tables are stale" —
and only one half is staleness.

| | 7 absent symbols | 2 suffix mismatches |
| --- | --- | --- |
| what went wrong | the group gained a symbol the table never received | the table holds the un-suffixed base name; the archive spells the symbol with a de-duplication suffix |
| the table's entry | does not exist | exists, and names nothing in the group |
| regenerating the table from the directory | fixes it | **does not fix it**, unless the naming convention is reconciled too |

This table is complete for the two causes.

The first column is ordinary staleness: the group grew and its table did not. A
`TABL` is a **snapshot of its group at the time it was built** rather than a view
of it, so the two drift apart as the archive is edited.

The second column is a name-spelling disagreement and would survive a
regeneration that used the same convention on both sides. It is the more
interesting failure of the two precisely because the obvious repair does not
touch it.

Neither is an error to repair here. This is the shipped state, and a
reimplementation that resolved names through the directory instead would make
all nine resources name-resolvable when the original can resolve none of them.

## Rejected interpretations

| Interpretation | Why it was rejected |
| --- | --- |
| `SYMB` is how a running game resolves a resource name | neither shipped module contains the tag; the shell resolves through `TABL` at 22 call sites |
| there are twenty tables, one per indexed resource | resource 13 does not carry the tag |
| the entry name field is eight bytes | the consumer copies ten; bytes 8 and 9 are merely never occupied |
| the entry count is a `u32` | only the low halfword is read, and it is read signed |
| the bytes after the last entry are a trailer record | their width varies between 12, 22, and 32 across copies |
| table *n* serves group *n* by construction | the mapping was measured by cross-testing every table against every group, and is reported as agreement rates |
| the two disagreements are corrupt entries | both are the same de-duplication-suffix mismatch, and those are the only two such symbols in the archive |
| all nine unreachable symbols are late archive additions | seven are; the other two are name-spelling mismatches that regenerating a table would not fix |
| a lookup miss is an error condition | it returns `-1`, and callers test the value |

This table is complete for the interpretations considered and rejected.

## Reimplementation

`mercs_formats::tabl` reads one bounded resource and performs lookups against
it. It opens no file and consults no archive.

- The tag, a header shorter than twelve bytes, a negative declared count, and a
  count whose entries would leave the supplied slice are all rejected.
- The count is taken from the low halfword as `i16`, and the complete 32-bit
  field is retained beside it so the two cannot be confused.
- The word at `+0x04` is retained under a neutral name rather than discarded.
- Names are decoded by undoing the negation over the full ten bytes, and a field
  with no terminator is reported rather than silently extended.
- `lookup` is ASCII case-insensitive, scans in stored order, and returns the
  `-1` sentinel on a miss rather than an error.
- The table is bounded at `12 + 12 * count`; anything past that is reported as
  a trailing byte count and is not interpreted.
- A stored resource identifier is **not** validated. Deciding whether an
  identifier is live requires the archive directory, and a record reader that
  needed one would stop being a record reader.

Tests are synthetic fixtures written from this specification. None of them opens
an original file, and no original name appears in any of them.

## Open items

- What the word at `+0x04` is for. It is zero in all 19 tables, so the archive
  cannot discriminate any hypothesis about it.
- Whether the two resources whose names cannot be resolved are reachable by any
  other route at run time, and whether either is reached by a shipped path.
- Whether the de-duplication suffix is applied by the archive builder or is
  authored, which would say whether the mismatch is a build defect or an
  authoring one.
- The tie-break for duplicate names, which no shipped table exercises.

## Related specifications

- [PRJ resource archive](prj.md), whose `SYMB` description this document
  qualifies
- [Archive `PAL` colour tables and `LUMA` light ramps](palette.md)
- [POLY model geometry blocks](poly.md)
- [SNDS audio resources](snds.md)
- [MEK chassis configuration resources](mek.md)
