# BWD `CAMO` team camouflage assignments

Status: **record layout, the signed clamp, the exclusive runtime binding, and
the base-plus-override ingest rule confirmed; full-corpus decomposition
reproduced independently with zero residual**

This specification is based on static analysis of `mercsw.dll` SHA-256
`0E3D7CCCB004EB7DC9FF8F6E9935AE1A9A71DEE3A69E52DBFD1CF42543662376`
(732,672 bytes) together with a read-only full-corpus scan of `MW2.PRJ` SHA-256
`1F4410C0B80F5AB62BFF64F1919B44E9123D8822365C4E77FD0D10A7FA178985`
(51,841,737 bytes). Evidence type is `static` plus full-corpus distribution.
Every corpus figure below was produced by one archive walk and reproduced by a
second, independently written one. Preferred addresses are meaningful only
against the `mercsw.dll` hash above and are never combined with addresses from
another module. No original records, payloads, listings, image data or colour
tables are stored in this repository.

## Headline result

`CAMO` is the authored front end of the camouflage system: each chunk binds one
**team identity** to one **camouflage scheme**, and the runtime keeps those
bindings in an eight-entry table that the model load path reads when it rewrites
a face's texture channel. The record does nothing else. Its dispatch arm has
exactly one effect, a single indexed store, and the table it stores into has
exactly one reader.

Two consequences shape a reimplementation more than the layout does.

- **Both fields are clamped with signed comparisons.** A negative team identity
  is not rejected; it collapses to 0 and silently overwrites team 0's scheme.
- **Ingest is base plus override.** A scenario's `CAMO` chunks are read *after*
  the complete eight-entry default carried by the map it includes, so the last
  writer wins and a sparse scenario set is an override rather than a full table.

The transform the table feeds — which faces are affected, by how much, and under
what gate — is specified separately in
the camouflage channel remap. This
document stops at the table.

## Chunk framing

An ordinary BWD chunk inside the container described in
[BWD world construction](bwd-world-construction.md): a four-byte tag followed by
a `u32` complete size that **includes** the eight-byte header. All integers are
little-endian.

| Chunk offset | Type | Meaning |
|---:|---|---|
| `+0x00` | `char[4]` | `CAMO` |
| `+0x04` | `u32` | complete chunk size, 16 |
| `+0x08` | `i32` | team identity key; observed 0 through 7 |
| `+0x0C` | `i32` | camouflage scheme; observed 0 through 7 |

This table is **complete**: it assigns every one of the sixteen bytes, and the
payload has no unassigned field.

The fields are `i32` rather than `u32` because the consumer compares them with
signed comparisons, not because a negative value was observed. No shipped chunk
carries one; see [Corpus results](#corpus-results).

## The dispatch arm and its clamp

The arm that handles the tag performs one indexed store into the eight-entry
runtime table at `0x100A1198`, having clamped both fields:

```text
key    = clamp(record[+0x00])
scheme = clamp(record[+0x04])
camo_table[key] = scheme

clamp(v):                # exactly as the original writes it, twice
    if v < 1:  v = 0
    elif 7 < v: v = 7
    return v
```

Three properties of that clamp are load-bearing.

**It is signed.** A reader that treats either field as unsigned sees `-1` as
4,294,967,295, clamps it to 7, and writes team 7's slot. The original writes
team 0's. Both readings agree on every shipped chunk and disagree on the first
malformed one, which is why the reimplementation has a `-1` fixture.

**A bad key aliases rather than being rejected.** There is no diagnostic, no
skipped write, and no error path. A key outside `0..=7` lands on slot 0 or slot
7 and overwrites a legitimate team's scheme. A reimplementation must not
"repair" this by rejecting the record silently: reproduce the aliasing, or
report it, but do not change which slots end up written without saying so.

**It clamps the scheme too.** The same clamp is applied to `+0x04`, so a scheme
of 9 becomes 7 rather than reading past the eight-entry base channel table the
remap indexes. That is the reason the remap's table lookup can never go out of
range no matter what `CAMO` says.

## The binding is exclusive

`0x100A1198` has **exactly two references in the whole module**: the dispatch
arm's write above, and the read inside the channel remap at `0x100745EB`.

Search boundary, stated because a closure claim is only as good as its method:
every reference recorded by the reference manager to the table address was
enumerated across all initialised blocks of `mercsw.dll`, and the same query
form returns non-zero counts for control addresses known to have many
references, so the method finds references where they exist. The claim is
bounded to this module. The campaign shell was not scanned; see
[Open items](#open-items).

That closure is what makes the identification strong rather than plausible. The
record does not merely correlate with camouflage; the only thing the authored
value can reach is the remap, and the only thing the remap can read is this
record's value.

## Corpus results

All figures are over the whole archive, not a sample.

| Property | Value |
|---|---:|
| `CAMO` chunks | 996 |
| resources containing at least one | 176 |
| chunks whose complete size is 16 | 996 |
| chunks with a non-zero payload high byte | 0 |
| chunks with either field outside `0..=7` | 0 |
| malformed or short chunks | 0 |

**Zero residual:** every chunk is exactly long enough for every field the
consumer reads, and every field carries a value the consumer accepts without
clamping. Both fields fit in a byte in all 996 chunks, which is a check on the
`i32` reading rather than a reason to narrow it — the consumer reads four bytes.

### Field distributions

Both histograms below are **complete**, not curated or thresholded: every
observed value appears, and each column sums to 996.

| Team identity key | Chunks |
|---:|---:|
| 0 | 124 |
| 1 | 144 |
| 2 | 119 |
| 3 | 119 |
| 4 | 135 |
| 5 | 118 |
| 6 | 136 |
| 7 | 101 |

| Camouflage scheme | Chunks |
|---:|---:|
| 0 | 51 |
| 1 | 152 |
| 2 | 23 |
| 3 | 216 |
| 4 | 279 |
| 5 | 120 |
| 6 | 50 |
| 7 | 105 |

The key histogram is close to flat, as a per-team key should be. The scheme
histogram is not: schemes 3 and 4 together account for just under half of all
assignments and scheme 2 for one chunk in forty. That asymmetry is authoring
preference, and it is the reason a corpus sample cannot stand in for the
transform — the six schemes above 1 are all reachable, but exercising only the
common ones misses half the channel matrix.

### Within a resource

- Keys are **unique within a resource in all 176**. No resource assigns the same
  team twice, so no override happens inside one chunk stream.
- Chunks are **contiguous in all 176**. The family is authored as one run, not
  scattered through the resource.

Both statements are complete counts, not spot checks. Neither is enforced by the
consumer: duplicate keys inside one resource would simply be applied in order,
and a scattered run would behave identically. They are authoring regularities,
recorded because they are what makes the ingest rule below legible.

## Ingest ordering: base plus override

Ingest is depth-first, pre-order, in chunk order, with no de-duplication; see
[BWD world construction](bwd-world-construction.md). Applied to `CAMO`, that
ordering plus one measured authoring fact produces the whole rule.

The 176 resources split cleanly:

| Group | Resources | `CAMO` chunks each |
|---|---:|---|
| carries `STAR` | 108 | 1, 2, 3, 6 or 8 |
| carries no `STAR` | 68 | **exactly 8 in every one** |

This table is **complete**; the two groups partition all 176.

Every `STAR`-bearing resource also carries `CAMO`, with no exceptions; the
converse does not hold, and the 68 resources that carry `CAMO` without `STAR`
are exactly the ones carrying a complete eight-entry set. Chunk counts where `STAR` is present, **complete** across all 108:

| Chunks in the resource | Resources |
|---:|---:|
| 1 | 3 |
| 2 | 19 |
| 3 | 39 |
| 6 | 41 |
| 8 | 6 |

The arithmetic closes: `3 + 19 + 39 + 41 + 6 = 108` resources carrying
`3·1 + 19·2 + 39·3 + 41·6 + 6·8 = 452` chunks, and the 68 complete sets carry
`68 · 8 = 544`, for 996. That is the check that the split partitions the corpus
rather than sampling it.

**In all 108 `STAR`-bearing resources the first `INCL` precedes the first
`CAMO`, with zero exceptions.** Under depth-first ingest the included resource
is therefore fully read before the including resource's own `CAMO` chunks are,
so a scenario reads the map's complete eight-entry default first and its own
sparse set last.

```text
scenario resource
    INCL  -> map resource
                 CAMO ×8      # complete default, every slot written
    CAMO ×3                   # override, last writer wins
```

A reimplementation that sorts, de-duplicates, or applies the scenario's chunks
before the closure's will produce a different table for the majority of
scenarios and will not fail on the six resources that happen to author all eight
slots themselves.

Simulating full depth-first ingest with no de-duplication over all 108 scenario
closures yields only **10 distinct effective eight-entry tables**, and **team 7
maps to scheme 7 in all ten**. Both figures are stated as measurements of the
shipped corpus, not as rules: nothing in the consumer privileges team 7, and the
narrowness of the effective set is an authoring property that a reimplementation
must not encode as a constraint.

## How the tag was found

Worth recording as method rather than result. `CAMO` is dispatched through a
**data table**, so an instruction-operand scan for the four-character constant
finds nothing at all — the tag never appears as an immediate. It was recoverable
only by a byte-pattern scan over initialised memory to locate the constant,
followed by a reference closure from that location to the arm that consumes it.

A zero result from an operand scan is therefore not evidence that a tag is
unhandled. The same caution applies to every remaining undecoded BWD tag.

## Legacy hazards

- **The signed clamp aliases.** Covered above; it is the one place where a
  natural unsigned reading silently diverges.
- **No consumer-side validation exists at all.** The arm cannot fail. There is
  no path on which a `CAMO` chunk is rejected, so a corrupt chunk is applied
  rather than skipped.
- **A short chunk is not detected by the arm.** The dispatcher's own size
  handling was not traced to a rejection; every shipped chunk is 16 bytes, so
  the behaviour on a shorter one is unexercised. This reader rejects any size
  other than 16 rather than guessing.

## Reimplementation

`mercs_formats::camo` provides a bounds-checked reader for the chunk and for the
bare eight-byte payload, both of which report a size other than the shipped 16
as an error rather than reading past what exists.

The record exposes `team_identity` and `scheme` as raw `i32`, exactly as stored,
with a separate `clamped()` accessor that reproduces the signed clamp and
**reports** whether either field was moved. Nothing silently normalises: a
consumer that wants the legacy aliasing gets it, and a consumer that wants to
know an alias happened can ask.

`CamoTable` is a pure eight-entry table with `apply` and `apply_all`; applying a
record sequence in ingest order is the whole of the base-plus-override rule, so
the fixture for it is a three-record scenario applied after an eight-record map
default. The table starts from the identity — team `n` wears scheme `n`. **That
starting point is this project's choice, not a recovered original default**: the
module image's initial contents for `0x100A1198` were not recovered, and every
shipped closure overwrites all eight slots before a face is drawn.

There is no writer. The remap the table feeds is implemented in the same module
and described in
the camouflage channel remap.

## Rejected interpretations

| Interpretation | Why it was rejected |
| --- | --- |
| `CAMO` selects a texture or an image resource | the payload is two small integers and the consumer's only effect is an indexed store into an eight-entry table of schemes |
| the fields are unsigned | the consumer's clamp uses signed comparisons; the two readings disagree on a negative key |
| an out-of-range key is rejected | it is clamped, so it aliases team 0 or team 7 and overwrites a legitimate slot |
| a scenario's `CAMO` chunks are the complete table | 102 of 108 `STAR`-bearing resources carry fewer than eight, and the map they include supplies the rest |
| the camouflage system is the per-actor surface table at view context `+0x74` | that table has no producer anywhere in the module and emits untextured colour indices; see the remap specification |
| the tag is unhandled because an operand scan finds no reference to it | the tag is reached through a data table, where an operand scan is blind by construction |

## Open items

- Whether the campaign shell has its own `CAMO` dispatch arm. Only `mercsw.dll`
  was scanned, and the negative above is bounded to that module.
- The initial contents of `0x100A1198` in the module image, and therefore what a
  team wears before any `CAMO` chunk is read.
- What a scheme number meant to the authors. The numbers are opaque; only their
  effect on a channel is recovered.
- Why 108 scenarios collapse to 10 distinct effective tables. This is measured,
  not explained.

## Related specifications

- Camouflage channel remap
- [BWD world construction and resource dependencies](bwd-world-construction.md)
- [BWD `STAR` team and formation table](bwd-star.md)
- [POLY per-face surface word](poly-surface-word.md)
- Texture channel table
