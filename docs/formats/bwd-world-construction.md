# BWD world construction and resource dependencies

Status: **container framing fully decoded; ingest order and resource identity
confirmed; the include graph is confirmed and was corrected in Wave 6 from two
ingest tags to four; the budget record keeps neutral field names**

This specification is based on static analysis of `mercsw.dll` SHA-256
`0E3D7CCCB004EB7DC9FF8F6E9935AE1A9A71DEE3A69E52DBFD1CF42543662376`
together with a read-only full-corpus scan of `MW2.PRJ` SHA-256
`1F4410C0B80F5AB62BFF64F1919B44E9123D8822365C4E77FD0D10A7FA178985`
(51,841,737 bytes). Evidence type is `static` plus corpus distribution. No
original records, payloads, or listings are stored in this repository.

It describes how a named BWD resource is framed, which records make it pull in
further resources, and what a dependency closure for one scene actually
contains. Record-level meaning of individual world chunks is deliberately out of
scope; see the related specifications at the end.

## Container framing

A BWD file or PRJ resource begins with a twelve-byte header:

| Offset | Type | Meaning |
|---:|---|---|
| `+0x00` | `char[4]` | `BWD\0` |
| `+0x04` | `u32` | declared complete BWD size |
| `+0x08` | `u32` | largest complete chunk size in this resource |

The field at `+0x08` was previously recorded as unknown. It is the largest
chunk size stored in the same resource, and the legacy chunk walk uses it as a
per-chunk upper bound. Across the 2,568 well-formed BWD resources in the
archive it equals the largest observed chunk size in every case, with 371
distinct values. The field at `+0x04` equals the bounded resource content
length in all 2,568 cases as well.

Chunks begin at `+0x0C`. Each chunk is a four-byte tag followed by a `u32`
size, and unlike PRJ chunks that size **includes** the eight-byte chunk header.
Chunks are therefore advanced with:

```text
next = current + size
```

## Chunk acceptance and deliberate divergences

The legacy iterator accepts a chunk when both of the following hold:

```text
size >= 8                       (unsigned test)
header_max_chunk_size >= size   (signed test)
```

and it stops the walk when the next chunk header would begin at or beyond the
declared size. A rejected chunk terminates the walk; it is not skipped.

This project's reader keeps the same lower bound, the same upper bound, and the
same terminating behavior, but is stricter in three places. Each divergence is
deliberate and is chosen so that malformed input cannot produce an out-of-range
read.

| Case | Legacy behavior | This reader |
|---|---|---|
| size with bit 31 set | passes both tests, because the upper bound is compared as a signed value while the lower bound is unsigned | rejected outright |
| chunk whose header starts inside the declared size but whose end runs past it | accepted; only the header start is checked | rejected |
| header bound at `+0x08` with bit 31 set | compares as negative, so every non-negative size fails and the walk yields nothing | rejected as an invalid header |

The first two cases are the reason a compatible loader must not simply mirror
the original comparison. The third case has no shipped example; it is rejected
so that both bounds can be reasoned about as unsigned quantities.

## Resource references

**Four chunk tags cause another BWD resource to be ingested**: `INCL`, `GPS\0`,
`VPTF` and `PITF`.

An earlier revision of this section said two, and that was wrong. `VPTF` and
`PITF` reach the same resource opener as `INCL` and then **re-enter the chunk
dispatcher recursively**, so a closure that ignores them is incomplete for any
resource that carries one. The correction was reported by an investigation into
the chassis records and reproduced independently by the coordinator: the opener
has six call sites, two of which lie inside the dispatcher's own body, and each
is followed a few instructions later by a recursive call back into the
dispatcher. Those two sites fall inside the `PITF` and `VPTF` arms.

This is the fourth defect of one class in this document's history — a list that
reads as exhaustive and is not. The criterion now applied to every enumeration
here is stated under [Corpus results](#corpus-results).

The two ingest tags described below are the two that appear in ordinary world
resources. `VPTF` and `PITF` occur only in chassis resources and are specified
in [BWD chassis presentation references](bwd-chassis-references.md); their
record layout is not repeated here.

### `INCL`, fixed 20 bytes

| Chunk offset | Type | Meaning |
|---:|---|---|
| `+0x00` | `char[4]` | `INCL` |
| `+0x04` | `u32` | complete chunk size, always 20 |
| `+0x08` | `i16` | referenced resource id |
| `+0x0A` | `char[10]` | referenced resource name, at most ten bytes in-chunk |

The name field occupies the ten bytes that remain inside the record. The legacy
loader copies twelve bytes from `+0x0A` and therefore reads two bytes past the
end of a 20-byte chunk. This is a hazard rather than a format rule: the extra
bytes belong to whatever follows the chunk, and a compatible reader must bound
the name to the ten bytes that exist. This reader does, and reports whether a
terminator was found inside the field.

### An `INCL` is placed by the `BLKX` accumulator standing before it

Read 2026-09-12 from `rec1wld1`, and **traced in the module the same day**: there
is no include transform record and no include transform field. There is one
global, and the `INCL` arm does not touch it.

`BLKX` loads a nine-integer transform accumulator — build scale, rotation in
`16.16` degrees, translation in world units — which the module returns to its
compiled default after each block consumes it; see
[BWD scene placement](bwd-scene-placement.md). `rec1wld1`'s whole chunk stream
is an alternation of that record with `INCL`:

```text
  52  INCL rec1are1
  72  BLKX  scale 1,1,1  rot 0, 45, 0     trans -126100, 0, -48300
 116  INCL rec1are2
 136  BLKX  scale 1,1,1  rot 0, 135, 0    trans -127100, 0, -62300
 180  INCL rec1are2
 200  BLKX  scale 1,1,1  rot 0, 0, 0      trans -134100, 0, -43500
 244  INCL rec1are2
 264  BLKX  scale 1,1,1  rot 0, 180, 0    trans -134100, 0, -65300
 308  INCL rec1are2
 328  BLKX  scale 1,1,1  rot 0, 0, 0      trans   -8600, 3000, -52300
 372  INCL rec1are3
 392  BLKX  scale 1,1,1  rot 0, 0, 0      trans -150500, 0, -54300
 436  INCL rec1are4
```

An earlier revision of this table carried four translations that were off by
`1,024` on `x` and one by `512` on `z`. They were transcription slips and the
values above are read from the record bytes.

#### The mechanism: the accumulator is a global and the include arm ignores it

Four addresses settle it, and together they mean a reimplementation has nothing
to decode and one thing to *not* do.

| Address | What it is | What it does with the accumulator |
| --- | --- | --- |
| `0x1005EF87` | the `BLKX` handler | copies the nine dwords to **`0x1009FC00`** |
| `0x1005EA6E` | the `BLK\0` handler | copies `0x1009FC00` into the block's own record, then restores `0x1009FC00` from the compiled default at **`0x1009FC28`** |
| `0x100731B0` | the `INCL` arm | pushes the dispatcher `0x10070E92` as a callback, calls the opener wrapper `0x1006FFFD`, and **does nothing else at all** — no save, no clear, no restore |
| `0x10073889` | the outermost world load | the only place the surrounding state is reset |

So the accumulator is not a local of the dispatcher and it does not go out of
scope when the dispatcher re-enters itself. An `INCL` loaded after a `BLKX`
begins its recursive walk with that accumulator still standing in
`0x1009FC00`, and the first `BLK\0` inside the included resource captures it
— the same capture any other block makes, through the same handler. **The
included resource is placed because its first block is placed.**

Two consequences follow, and the second is the one a reader is likely to get
wrong:

- **A `BLKX` applies to exactly one block, and an include's own first block is
  that block.** A second block in the same included resource takes the compiled
  default, because `0x1005EA6E` restored it.
- **It is the accumulator standing *at the `INCL` chunk*, not the last one in
  the resource.** The two differ, because `BLKX` chunks lie between `INCL`
  chunks. A reader that consumes a resource's whole chunk stream and only then
  descends into its includes hands every include the file's last `BLKX`. Ingest
  interleaves; see [Ingest order and resource identity](#ingest-order-and-resource-identity).

`0x1009FC00` is also not the `PLGO` bias. That record's handler `0x10073B96`
writes three *different* globals, `0x100B19BC`–`0x100B19C4`, and the outermost
load zeroes them; see the `PLGO` entry under
[Dispatch tags with zero shipped chunks](#dispatch-tags-with-zero-shipped-chunks).

#### Why the forward reading is the right one, checked against the data

`rec1are1` is the only include with no `BLKX` before it, and it is also the only
one whose own placement records already carry world coordinates — its fence
posts are authored at `-134,122` and `-125,519`. Every other included resource is
authored about its own origin: `rec1are2`'s three placements sit at `-236` and
`-1,636`. So the resource that needs no transform is exactly the resource the
forward reading gives none, and the four that need one get four different ones.

Placed by the accumulator standing at each `INCL`, the four `rec1are2` instances'
block origins land at `(-126355, -48050)`, `(-127108, -61439)`,
`(-134100, -43500)` and `(-133752, -64436)`, each at its own rotation about its
own centre — all four inside the rectangle the fence describes. The origins
differ from the translations because a block rotates about its own box centre
before it is displaced.

#### Corpus shape, which closes three questions this section used to leave open

Measured over all 2,569 `BWD` resources, and each figure is what makes the
corresponding question moot rather than merely unlikely:

| Measurement | Count |
| --- | ---: |
| `BLKX`-before-`INCL` pairs | **74**, across 40 resources |
| distinct resources an `INCL` places | **66** |
| of those 66, how many open exactly one `BLK\0` | **66** |
| of those 66, how many carry a `BLKX` of their own | **0** |
| of those 66, how many carry an `INCL` of their own | **0** |
| resources with an `INCL` inside an open block scope | **0** |
| mission scenes whose closure loses a `BLKX` today | **40 of 108** |

- **Whether a `BLKX` inside an included resource composes with the one that
  placed it or replaces it.** It replaces it: there is one global, and the inner
  `BLKX` overwrites it. No shipped resource exercises this, because none of the
  66 carries one.
- **Whether a placed include's blocks nest inside the including resource's block
  scope.** The block stack `0x100B09C8` is a global too and is not reset on
  entry, so they would. No shipped resource exercises it either: no `INCL`
  stands inside an open block scope.
- **Whether the transform reaches a placed resource's static contacts and its
  support surface.** It does, and not by analogy — by the same matrix. A
  `GT\0\0` record carries no coordinate of its own; it names a placement in its
  own resource, and that placement is inside the block the accumulator placed.
  **224 `GT\0\0` chunks, in 45 of the 66, are reached this way.**

What the transform does **not** reach is what a placed resource does not
contain. None of the 66 carries a `GPS\0` actor spawn or a `NAVP` navigation
marker, so no spawn and no navigation point is affected by any of this. The
`PTBL` and `TSK\0` chunks that do appear inside them — 32 and 110 — are the
path tasks [BWD path tables and path tasks](bwd-path-tasks.md) describes: the
six on stationary paths now set their object's placement, and the moving ones
still have no consumer in this project.

### `GPS\0`, fixed 100 bytes

| Chunk offset | Type | Meaning |
|---:|---|---|
| `+0x00` | `char[4]` | `GPS\0` |
| `+0x04` | `u32` | complete chunk size, always 100 |
| `+0x0A` | `i16` | referenced resource id |
| `+0x24` | `char[12]` | referenced resource name |

`GPS\0` is the actor-spawn record. Only its resource reference is described
here; its objective-target mask at `+0x20` is documented in
[BWD objective target registration](bwd-objective-targets.md), and the rest of
the record has no format claim in this specification.

### Identifier sentinels and dynamic names

Identifiers `-1` and `-2` request name-based resolution instead of a direct
identifier lookup. This is confirmed for `INCL`. The reader applies the same
classification to `GPS\0` records for uniformity; treat a `GPS\0` classification
as an observation rather than a confirmed rule until an identifier-keyed
consumer is traced.

A name whose first byte is `^` denotes a dynamic substitution entry rather than
a literal resource name. Such a reference must be reported as dynamic and must
not be resolved as a name.

## Ingest order and resource identity

Ingest is strictly depth-first, pre-order, in chunk order, with **no**
de-duplication. A resource that has already been ingested is opened again and
processed again when a second reference names it.

Resource names are matched **case-insensitively**. This is confirmed by a single
scene that references the same resource as `MW2_XPL1` and as `mw2_xpl1`. Any
graph or cache keyed on resource identity must fold case before deciding whether
two references name the same resource.

The two facts above interact, and conflating them produces wrong numbers. A
scene has both an ordered list of open operations, which contains repeats, and a
set of distinct resources, which does not. See the closure figures below.

## Substitution table

| Chunk offset | Type | Meaning |
|---:|---|---|
| `+0x00` | `char[4]` | `STBL` |
| `+0x04` | `u32` | complete chunk size, including header |
| `+0x08` | entry[] | 12-byte entries |

The entry count is:

```text
(chunk_size - 8) / 12
```

The subtraction must be guarded: a chunk size below eight cannot occur in a
well-formed container but can occur in malformed input, and the division is a
floor, so a payload shorter than one complete entry yields zero entries. A
20-byte chunk holds exactly one entry; a 19-byte chunk holds none and has eleven
unused payload bytes.

**Corpus result: `STBL` has zero occurrences in the shipped archive.** The
reader exists so that authored or modified data can be inspected, and so that
the absence is a measured result rather than an untested assumption. Entry
contents therefore have no recovered consumer and are retained as raw bytes.

## Budget chunk

| Chunk offset | Type | Working name |
|---:|---|---|
| `+0x00` | `char[4]` | `DTBL` |
| `+0x04` | `u32` | complete chunk size, always 28 |
| `+0x08` | `i16` | `budget_08` |
| `+0x0A` | `i16` | `budget_0a` |
| `+0x0C` | `i16` | `budget_0c` |
| `+0x0E` | `i16` | `budget_0e` |
| `+0x10` | `i16` | `budget_10` |
| `+0x12` | `i16` | `budget_12` |
| `+0x14` | `i16` | `budget_14` |
| `+0x16` | `i16` | `budget_16` |
| `+0x18` | `i32` | `budget_18` |

`DTBL` is present in every one of the 2,568 well-formed resources.

Three fields correlate exactly with chunk counts in the same resource across
the whole corpus:

| Field | Corpus observation |
|---|---|
| `+0x08` | equals the number of `GP\0\0` chunks, and equally the number of `MGDF` chunks, which co-occur one-to-one; values 0 or 1; nonzero in 125 resources |
| `+0x0E` | equals the number of `OBJ\0` chunks; range 0 through 433 |
| `+0x14` | equals the number of `TSK\0` chunks; range 0 through 54 |

These are correlations over shipped data, not traced consumers. The field names
stay neutral for that reason: an exact match with a chunk count is consistent
with a serialized count, with an allocation budget, with a compiler-emitted
capacity, and with several other authored quantities, and nothing observed so
far discriminates between them. Do not promote these three to count fields until
a runtime consumer proves how they are used.

The remaining six correlate with nothing yet:

| Field | Corpus range |
|---|---|
| `+0x0A` | 0 through 1; nonzero in 67 resources |
| `+0x0C` | 0 through 433 |
| `+0x10` | 0 through 433 |
| `+0x12` | zero in every resource |
| `+0x16` | 0 through 15 |
| `+0x18` | 0 through 2,304 |

## Corpus results

### Completeness criterion

Four defects of one class have now been found in this document and its
neighbours: a list that reads as exhaustive and is a curated selection. Two of
them sent later investigations chasing tags that did exist. Every enumeration in
this specification therefore carries an explicit statement in this form:

> This table is complete over ⟨named enumeration⟩, obtained by ⟨named mechanical
> procedure⟩ over ⟨named source and hash⟩; entries with zero shipped instances
> are listed with a count of zero rather than omitted.

The zero-count rule is the load-bearing half. `STBL`, `ELSB`, `SKYM`, `GNDM` and
`PLGO` are all absent from shipped data, and in every case that absence is
evidence which rules out a reading. A list that silently omits them converts
evidence into a gap.

Where a table is a deliberate subset, it must say so in the same place, as the
tag-count table below does.

### Group and chunk totals

The PRJ `BWD` group holds 2,807 index slots and 2,569 named symbols. Exactly one
symbol is not a BWD container; the other 2,568 parse cleanly under the grammar
above, producing 70,901 chunks across 60 distinct tags.

Tag counts, given as total chunks and the number of distinct resources that
contain at least one.

**Read this table as a curated selection, not as a ranking.** An earlier
revision listed only the tags that had a recovered consumer plus a few of the
largest, which made it look like a top-N table while omitting eight tags whose
chunk counts exceed its lowest entry. That omission caused a later
investigation to doubt whether `BSEC` existed at all. The omitted tags are now
included and marked, and the table below covers every tag with at least 100
chunks. The corpus holds 60 distinct tags in total, so this is still a subset.

| Tag | Chunks | Resources | Note |
|---|---:|---:|---|
| `OBJ\0` | 18,903 | 390 | |
| `BMPJ` | 15,515 | 73 | added |
| `BMID` | 12,943 | 73 | added |
| `INCL` | 2,767 | 246 | |
| `REV\0` | 2,568 | 2,568 | |
| `DTBL` | 2,568 | 2,568 | |
| `GT\0\0` | 1,826 | 161 | |
| `BSEC` | 1,706 | 73 | added |
| `TSK\0` | 1,347 | 191 | added |
| `OBJL` | 1,233 | 124 | added |
| `CAMO` | 996 | 176 | added |
| `NAVP` | 966 | 966 | added |
| `POFO` | 709 | 115 | added |
| `XPLO` | 614 | 3 | added |
| `BTHG` | 573 | 3 | added |
| `MTBL` | 533 | 108 | |
| `REPR` | 519 | 128 | added |
| `GPS\0` | 469 | 316 | |
| `MOFF` | 383 | 381 | added |
| `MON\0` | 381 | 381 | added |
| `BLK\0` | 259 | 259 | added |
| `ENDB` | 259 | 259 | added |
| `GP\0\0` | 125 | 125 | |
| `STAR` | 108 | 108 | |
| `STBL` | 0 | 0 | |

### Dispatch tags with zero shipped chunks

Tags the dispatcher recognises but which carry **zero** shipped chunks are worth
recording, because their absence is what rules out several otherwise plausible
readings.

**Criterion, stated because an earlier revision of this section was wrong.** The
simulation dispatcher tests one contiguous table of four-byte tag constants. The
table holds **89 entries** from `DTBL` onward, and two further entries precede it
— `BWD\0` and `REV\0` — which the dispatcher tests separately, so the table as a
data structure is 91 entries long. See
[the authoring name table](#every-dispatch-tag-has-an-authoring-name). Of the 60 tags that occur in shipped data, 59 appear
in the table and `REV\0` is tested separately just before it, so exactly **30**
table entries never match a shipped chunk. The list below is those 30 and is
**complete for this module**. An earlier revision listed six and read as though
complete; that omission is what led a later investigation to doubt whether
`BSEC` and `ELSB` existed at all.

`TERR`, `VWST`, `STBL`, `GTBL`, `FPRJ`, `GNDM`, `SKYM`, `PLGO`, `ELSB`, `NAVO`,
`LITO`, `POS\0`, `ROT\0`, `GRP\0`, `GON\0`, `GOFF`, `PDSC`, `NEWS`, `CTNT`,
`DSSR`, `MHLT`, `WNLT`, `THLT`, `SMHL`, `SWNL`, `PTLT`, `SLST`, `FLST`, `AMMO`,
`EQUP`.

Three of these matter to accepted specifications. `NAVO` has a working handler
that creates a marker slot, so all 966 navigation registrations come from `NAVP`
alone; see [BWD navigation markers](bwd-navigation-markers.md). `DSSR` supplies
the personnel description chunk described in
[Campaign personnel](../behavior/campaign-personnel.md), so the three legacy
hazards recorded for that reader are guarded but never exercised by shipped
data — the same status as `STBL`.

`PLGO` is the third, and it closes a standing open item elsewhere. Its handler is
the **sole producer of the per-axis additive bias** that shares the build-scale
expression, which [POLY model geometry blocks](poly.md) had recorded as having
no established authoring source. The bias is authored as three `16.16`
fixed-point world units and is sticky within a load, so a single `PLGO` would
displace every model built after it. Its shipped incidence is zero by two
independent measurements — a directory-driven walk of all 2,569 `BWD` resources,
and a byte-pattern scan over the whole 51,841,737-byte archive including the
`FREE` group. The tag is expressible in the authoring language and no shipped
world uses it.

### Every dispatch tag has an authoring name

The tag table is **paralleled, entry for entry, by a table of pointers to
lower-case names** — the keywords of the authoring language the compiled chunks
were produced from. The two tables are the same length and the same order, and the
alignment is not assumed: it is checked at both ends, `bwd`/`rev`/`dtbl` against
the first three tags and `position`/`rotate`/`include` against the tags at the
matching index near the tail.

The names settle several readings that a four-letter tag could not, and three of
them close or narrow open items in this document and its neighbours:

| Tag | Authoring name | What it settles |
| --- | --- | --- |
| `GPS\0` | `gpspec` | the spawn record is a specification of an actor, not a position |
| `GRP\0` | `group` | the group table's authoring chunk; zero shipped chunks |
| `FTBL` | `formation` | the formation template record; see [BWD formation tables](bwd-formation-tables.md) |
| `PTBL` | `path` | a path table, not a placement table |
| `LTBL` | `luma` | the `LUMA` table, not a light table |
| `MON\0` / `MOFF` | `mangle_on` / `mangle_off` | the identifier rebase is **name mangling**, which is exactly what the recovered 64K namespace does |
| `STBL` | `scenario_table` | the substitution table is scenario-scoped; zero shipped chunks |
| `GTBL` | `gp_chassis_table` | a chassis table for the actor family; zero shipped chunks, no consumer |
| `ORDR` | `orders` | one of the six tags with no simulation consumer |
| `PDSC` / `SDSC` | `planet_desc` / `star_desc` | description records, consistent with their shell-side producer |
| `SUPS` | `startupscreen` | closes what `SUPS` is; it is presentation, not simulation data |
| `HTXT` | `hidden_text` | |
| `ANM2` | `anim_2d` | |
| `GON\0` / `GOFF` | `goal_on` / `goal_off` | |
| `POS\0` / `ROT\0` | `position` / `rotate` | placement primitives the authoring language has and no shipped resource uses |
| `TSK\0` | `task` | |
| `POFO` | `pof` | |
| `AFFL` | `affiliation` | |
| `ASND` | `animsound` | |
| `VWSP` / `VWST` / `INIT` | `window` / `start` / `now` | |
| `BMPJ` / `BMID` / `BSEC` / `BMEN` | `3dbitmap_prj` / `3dbitmap_idlist` / `3dbitmap_sec` / `3dbitmap_enable` | the image registry's four stages, named |

**This table is a deliberate subset** of the 91 pairs: it lists the names that
carry information a reader would otherwise have to guess at. The remaining
entries either repeat the tag verbatim — `CPGN`, `PILT`, `TECH`, `NEWS`, `CTNT`,
`DSSR` and the eleven light tags are their own names — or restate what the tag
already says, as `MTBL` does with `mission_table`.

One pair is worth a caution: **`PLNT` and `CLIM` share the name `planet`.** The
name table is not injective, so a name cannot be used to identify a tag in the
other direction.

**Method caution.** An instruction-operand scan for any of these constants
returns nothing, because the dispatcher reads them from this data table rather
than from immediates. The name table is reached the same way and has no code
reference at all, because the code indexes it with a scaled register. Three of the tags above were recovered only by a
byte-pattern scan over initialised memory followed by a reference closure. A
zero result from an operand scan alone is not evidence of absence.

Counts are per PRJ symbol rather than per deduplicated payload, because symbol
aliases remain behaviorally meaningful to the include system.

## Dependency closure for one candidate scene

One candidate mission scene was closed over its references to size the importer
work. The result must be stated under both conventions, because they differ and
reporting only one of them is an error:

| Convention | Resources | Declared bytes | Chunks |
|---|---:|---:|---:|
| distinct resources, case-folded | 26 | 93,459 | 2,878 |
| open operations, repeats included | 28 | 112,859 | 4,088 |

The scene re-opens two resources, which is why the open figures are larger. A
cache keyed on the folded name reproduces the first row; a loader that mirrors
legacy ingest performs the work in the second row.

## Chunks with a recovered simulation consumer

The tags below have a traced consumer inside the simulation module, so their
record contents are specified rather than merely counted. The list is a pointer
table; each linked specification owns the field-level detail.

| Tag | Recovered consumer | Specification |
| --- | --- | --- |
| `INCL` | recursive resource ingest | this document |
| `DTBL` | per-resource budget record | this document |
| `STBL` | substitution table, unexercised by shipped data | this document |
| `OBJ\0` | 3D-object descriptor and collision category | [BWD compiled object records](bwd-objects.md) |
| `MTBL` | mission objective table | [BWD containers and MTBL mission tables](bwd-mtbl.md) |
| `STAR` | group team identity, allegiance, and formation | [BWD STAR team and formation table](bwd-star.md) |
| `GT\0\0` | creates a static-contact record and authors its flag word from `+0x1C`; also registers an objective target from `+0x1A` | [BWD authored contact flag words](bwd-contact-records.md), [BWD objective target registration](bwd-objective-targets.md) |
| `AFFL` | supplies the group index inherited by every static-contact record it encloses, which is the sole input to the static allegiance query | [BWD authored contact flag words](bwd-contact-records.md) |
| `GPS\0` | names another resource, authors the actor contact flag word from `+0x22`, and registers an objective target from `+0x20`; joins a group and may claim its formation anchor | [BWD actor spawn records](bwd-actor-spawn.md), [BWD authored contact flag words](bwd-contact-records.md), [BWD objective target registration](bwd-objective-targets.md) |
| `GP\0\0` | the **sole** creator of an actor slot in the traced dispatch; also carries the raw movement class | this document, [Non-Mech movement classes](../behavior/non-mech-movement-classes.md) |
| `FTBL` | defines one formation template, up to eight slots | [BWD formation tables](bwd-formation-tables.md) |
| `GRP\0` | authors all sixteen group records' formations in one chunk; zero shipped chunks | [Group placement and formations](../behavior/group-placement-and-formations.md) |
| `MGDF` | names the `MGEO` model definition to load, and is its **sole** trigger | this document, [MGEO model linkage records](mgeo.md) |
| `BLKX` | loads the nine-integer transform accumulator consumed by the next `BLK` | [BWD scene placement](bwd-scene-placement.md) |
| `BLK\0` | captures the accumulator, computes a block world matrix, opens a block scope | [BWD scene placement](bwd-scene-placement.md) |
| `ELSB` | recognised between `BLK` and `ENDB`; its consumer is a bare return | [BWD scene placement](bwd-scene-placement.md) |
| `ENDB` | closes a block scope | [BWD scene placement](bwd-scene-placement.md) |
| `MON\0` / `MOFF` | open and close a 64K instance-identifier namespace | [BWD scene placement](bwd-scene-placement.md) |
| `REPR` / `ENDR` | selects up to five model slots of one instance; **not** placement | [BWD model states](bwd-model-states.md) |
| `CAMO` | binds a team identity to a camouflage scheme | [BWD camouflage records](bwd-camo.md) |
| `NAVP` | creates a navigation marker and authors its contact flag word | [BWD navigation markers](bwd-navigation-markers.md) |
| `BMPJ` | appends an archived image reference to the frame set being accumulated | [BWD image registry](bwd-image-registry.md) |
| `BMID` | binds the accumulated frame set to a registry identifier | [BWD image registry](bwd-image-registry.md) |
| `BSEC` | sets a registry identifier's frame period | [BWD image registry](bwd-image-registry.md) |
| `BMEN` | sets a registry identifier's playback mode | [BWD image registry](bwd-image-registry.md) |
| `PALG` | registers twenty `PAL` resource identifiers into a twenty-slot palette-slot array | [Archive `PAL` colour tables](palette.md) |
| `ASND` | overrides an actor's compiled default step sound with a `SNDS` resource | [BWD audio records](bwd-audio-records.md) |
| `MUSI` | selects a `MUS` record, which selects a CD track | [BWD audio records](bwd-audio-records.md) |
| `TSK\0` | six task kinds; kind 4 is a looping ambient emitter that names a `SNDS` resource in a text parameter | [BWD audio records](bwd-audio-records.md) |
| `PLNT` | per-map gravity multiplier, day-length clock, and the ground-plane gate | [BWD environment and planet records](bwd-environment-records.md) |
| `CLIM` / `LITE` / `INIT` / `VIEW` / `HRZM` / `HTXT` / `LTBL` | the rest of the 68-resource planet family | [BWD environment and planet records](bwd-environment-records.md) |
| `VPTF` / `PITF` | name another `BWD` resource, open it, and re-enter this dispatcher recursively | [BWD chassis presentation references](bwd-chassis-references.md) |
| `CPTF` / `HUDF` | name a cockpit or HUD layout resource and load it | [BWD chassis presentation references](bwd-chassis-references.md) |
| `PLGO` | sets the per-axis additive geometry bias; zero shipped chunks | [POLY model geometry blocks](poly.md) |

`ASND` and `MUSI` are the second and third cross-group reference chunks, after
`PALG`. All three carry a PRJ resource identifier for a group other than their
own, and the convention is the same one the geometry identifier uses: the value
addresses the target group's `INDX` table directly.

Two general points belong here rather than in any one record's specification.
**Chunk names are stored lower case while `SYMB` entries are upper case**, so any
comparison between the two must be case-insensitive; this is confirmed for
`ASND` and `MUSI` and is not yet verified for the other name-bearing chunks.
And the unbounded name copy these records use is the **same hazard already
recorded for `INCL`**, so a reader must bound the name field by its declared
extent rather than by a terminator, for every reference chunk.

`PALG` deserves a note because it changes what a dependency closure means. It
references a palette by **PRJ resource identifier**, not by a BWD ingest edge,
so a palette reached this way never appears as an edge in the graph the
resolver-free builder walks. A closure can therefore be complete as a BWD
closure and still be incomplete as an asset closure. The accepted 26-resource
closure for the candidate scene is complete; the palette it uses arrives through
a `PALG` record in one of those same 26 resources. Nothing about the closure was
wrong, and the two figures should not be reconciled by adjusting either one.

`GP\0\0` deserves the emphasis because `GPS\0` is easy to mistake for an actor
creator: `GPS\0` authors an actor's serialized state and its resource reference,
but no other chunk family allocates the runtime actor slot itself. A loader that
creates a slot per `GPS\0` chunk will diverge from legacy actor numbering, and
actor numbering is observable through target handles.

### `GP\0\0` and `MGDF` record layouts

The two chunks co-occur one-to-one in all 125 resources that carry either, and
together they hold everything a chassis needs that its `MEK` configuration does
not.

`GP\0\0` is fixed at 12 bytes: two `i16` after the header. The **second**
selects the raw actor class, and the first is zero in all 125 shipped chunks.
Reading the first would report class zero for every chassis, which is a value
the dispatch table accepts.

| Offset | Type | Working name |
|---:|---|---|
| `+0x08` | `i16` | `leading`, zero throughout the corpus |
| `+0x0A` | `i16` | raw actor class |

`MGDF` is 16 or 20 bytes: an `i16` selector and then a `NUL`-terminated name
running **to the end of the chunk**. The two lengths are the two name-field
widths the archive happens to author, not a format rule — the chunk size is
what bounds the name, and a reader using a fixed width truncates the long form
or overruns the short one.

| Offset | Type | Working name |
|---:|---|---|
| `+0x08` | `i16` | `selector`, distinct per definition, dense from 2 |
| `+0x0A` | name | `NUL`-terminated, to the end of the chunk |

The name is authored in **lower case** while `MGEO` symbols are upper case, in
all 125 pairs, so resolution folds case. The readers return the name as stored;
folding it there would hide that the two namespaces disagree.

All 125 names resolve to an `MGEO` record, and the resulting class histogram —
67, 24, 13, 6, 13, 2 for classes 1, 2, 3, 4, 5 and 8 — reproduces the table in
[articulated controls and jump jets](../behavior/articulated-controls-and-jump-jets.md)
exactly, by a different route.

## The compound's four hangars: what dropping the include transform cost

**Built 2026-09-12**, after the section above was traced in the module. This
records what the defect was and what it cost, because the shape of the fix is
not the shape the defect suggested.

`rec1scn1` is the mission whose objective is a defended compound, and the four
`rec1are2` instances inside it are its Mech hangars — `SA1MHGRC`, `S_BMHGRC`,
`SA1MHGRD`, which is where the name comes from. This project resolved each
resource of a closure on its own, from the compiled default, so all four stood
on top of each other at the world origin, about 130,000 units outside the fence,
and the compound was an empty walled yard with Mechs standing in the open. A
plan view of the courtyard showed nothing in it. The owner reported it from a
flight.

It was not one map. **40 of the archive's 108 mission scenes lost a `BLKX`**
this way, 74 chunks in total, across 66 distinct placed resources.

**What the fix turned out to be, and what it is not.** The expectation recorded
here was that `Closure` would have to carry a transform per resource — the
`(name, bytes)` tuple that four crates take — and that `world::assemble` would
then apply it to vertices, placement origins, static contacts, support boxes and
scenery colliders. None of that was needed, and the reason is the mechanism: the
accumulator is one global and every one of those consumers already derives from
the block matrix that captures it. So the change is *sequencing*, not plumbing:

- `bwd_scene` carries the accumulator across a resource boundary and offers an
  `INCL` hook, so the state machine that owns the accumulator stays in one place;
- `mercs_assets::scene::resolve_closure` walks the closure's own reference tree
  and descends at each `INCL`, interleaving as ingest does — this is the part
  that matters, and a walk that resolves each resource whole before descending
  gives every include the last `BLKX` in the file;
- `world::assemble` and `mission_runtime`'s static-contact walk both take their
  resolutions from that one call, so a building and the contact standing on it
  cannot disagree;
- `Closure` is unchanged and no crate signature moved.

It does move collision geometry, which was the one expectation that held: the
static contacts of 45 placed resources travel with the buildings they belong to.
The soak fingerprint moves with it.

## Generated cells include resources inside an open block

**Corrected 2026-09-22 after the owner's RAN1CAM1 flight.** The pending
accumulator is only half the include state. The generator writes `BLKX`, `BLK`,
then includes the cell's start markers, objective area and navigation resource
before `ENDB`. The outer `BLK` has already consumed the accumulator, but its
matrix remains active. Previously the include callback passed the reset
accumulator alone, placing every cell at its local origin.

Static evidence in the simulation module identified above: `0x1005EA6E` uses
the active block stack and composes the parent matrix; `0x100731B0` re-enters
the dispatcher without clearing that stack. The NAVP arm at `0x10072B4C`
calls `0x1005EF9F`, which transforms its position through the current block's
matrix (`0x1009FBF8`, table `0x100B7888`, stride `0x7C`). Marker heading is
copied independently. Local evidence is in the 2026-09-22 `world-01` analysis
logs; only the conclusions and tests are committed.

`resolve_including_scoped` now carries the active enclosing matrix separately
from `PendingTransform`. Included local blocks compose with it; placements
without a local block inherit it directly; NAVP captures the matrix at its own
chunk. Geometry, support, colliders and static contacts still share the same
scene resolution. Mission assembly applies the marker matrix to both spawn
anchors and runtime navigation targets before the existing Z-axis conversion.

The scoped entry point supports balanced included block streams, as used by the
generated templates. It does not implement a child closing a parent's block or
leaving its own block open into its caller. The earlier archive census found no
INCL inside an open block, so authored include tests alone could not expose this
generated-world case. Synthetic tests cover sibling restoration, nested rotation,
pending transforms alongside enclosing blocks, and markers/placements in an
included resource with no local block.

## Open items

- Six tags occur in the archive but have no recovered consumer **in the
  simulation module**: `ORDR` (222), `CPGN` (173), `SDSC` (67), `SUPS` (67),
  `PILT` (33), and `TECH` (10), together 572 chunks. Nothing in the traced
  simulation dispatch reads them. This is now a statement about `mercsw.dll`
  alone; see the next entry.
- `SDSC` and `SUPS` are narrower than that entry implies and are recorded here
  rather than left in it. Both have a **traced producer in the campaign shell**
  and **no consumer in either module**. The search boundary is reference
  analysis over both shell tag tables and the simulation's single table, plus a
  byte-pattern scan for both constants in both modules, which found each
  constant only inside those tables and at no immediate operand. They occupy a
  67-resource family disjoint from the per-map environment records; see
  [BWD environment and planet records](bwd-environment-records.md).
- **The shell-side dispatcher is confirmed, and this is no longer a lead.** An
  earlier revision recorded as untested the possibility that a second BWD
  dispatcher exists in the campaign shell. It does. `MW2SHELL.DLL`, SHA-256
  `3216B2F1FFD752796CBDCE831F1DE87EE4C969600FA92695DAC3AADCB25828D3`, contains
  a family of BWD chunk dispatchers, and the one at preferred address
  `0x1006AECC` compares against both the `PILT` and `DSSR` tag constants,
  advances by a fixed `0x5C`, and allocates a `0x2066`-byte record. `PILT`
  therefore registers a personnel record; see
  [Campaign personnel](../behavior/campaign-personnel.md). All six tags above
  are reachable from the shell, three through immediate operands and three
  through dispatch tables in initialised data. Record contents for the other
  five remain undecoded, which is a separate question from reachability.
- A method caution worth carrying forward: an instruction-operand scan for a
  tag constant produces false negatives for tags dispatched through a data
  table rather than an immediate. Three of the six were found only by a
  byte-pattern scan over initialised memory followed by a reference closure. The
  simulation's own dispatcher shows the same shape, so a zero result from an
  operand scan alone is not evidence of absence.
- The `STBL` grammar is implemented but unexercised by shipped data, so entry
  contents remain undescribed.
- Identifier-keyed resolution for references whose identifier is not `-1` or
  `-2` needs the archive directory; it is outside the resolver-free graph
  boundary described below.

## Reimplementation

`mercs_formats::bwd` validates the header bound, rejects the three cases in the
divergence table, and provides typed readers for the include record, the
actor-spawn resource reference, the `DTBL` budget record with all nine neutral
fields, and the `STBL` substitution table. Sizes are handled with checked
arithmetic, and unknown values are retained rather than dropped.

`mercs_formats::bwd_graph` builds the dependency graph. It is resolver-free: the
caller injects a provider that maps a case-folded resource name to bytes, so the
builder never touches the filesystem or an archive, and it can be tested with
synthetic resources alone. It produces:

- an ordered depth-first, pre-order visit list with repeats retained, each entry
  carrying its parent, the offset of the chunk in that parent which opened it,
  its depth, declared size, chunk count, and whether it repeats an earlier open.
  The reference offset is what lets a consumer interleave a parent's chunks with
  its children rather than running the list straight through, which the transform
  accumulator requires; two `INCL` chunks naming one resource are two placements;
- the distinct case-folded resource set in first-open order;
- separate `open_totals` and `distinct_totals`, each with a resource count, a
  declared-byte sum, and a chunk sum, matching the two rows above;
- dynamic `^` references reported rather than resolved;
- unresolved and malformed references reported rather than failing the walk; and
- termination on self-includes and cycles, with the offending edge reported, plus
  configurable ceilings on open operations and depth so that non-de-duplicated
  ingest of authored data cannot expand without bound.

`mercs_formats::bwd_scene` owns the transform accumulator and offers entry
points over one state machine: `resolve` for a resource standing alone, which
starts at the compiled default and reports an unconsumed `BLKX` as discarded;
`resolve_continuing`, which takes an accumulator carried in and reports the one
it leaves standing; and `resolve_including`, which additionally calls back at
every `INCL` with the accumulator standing at that chunk and adopts whatever the
include hands back. `resolve_including_scoped` additionally passes the active
enclosing block matrix, as required by generated cells. The other entry points
are conveniences for unscoped callers. A resolved block records whether its accumulator was
carried in, because an offset is unique within a resource and not across a
closure.

`mercs_assets::scene::resolve_closure` is the walk: it rebuilds the reference
tree from the closure's own bytes, descends at each `INCL`, and returns one
resolution per closure entry in the same order. Both consumers of a placed
resource's geometry — the renderer's world assembly and the mission assembler's
static contacts — take their resolutions from that one call.

## Related specifications

- [PRJ resource archive](prj.md)
- [BWD containers and MTBL mission tables](bwd-mtbl.md)
- [BWD objective target registration](bwd-objective-targets.md)
- [BWD compiled object records](bwd-objects.md)
- [BWD authored contact flag words](bwd-contact-records.md)
- [BWD STAR team and formation table](bwd-star.md)
- [BWD environment and planet records](bwd-environment-records.md)
- [BWD chassis presentation references](bwd-chassis-references.md)
- [BWD audio records](bwd-audio-records.md)
- [Archive TABL name tables](tabl.md)
- [BWD actor spawn records](bwd-actor-spawn.md)
- [BWD formation tables](bwd-formation-tables.md)
- [Group placement and formations](../behavior/group-placement-and-formations.md)
