# BWD chassis reference records

Status: **the per-chassis residence of all four tags, their shared layout and
their cross-group identifier agreement are confirmed; `VPTF` and `PITF` are
confirmed to ingest a further `BWD` resource recursively, which corrects an
accepted statement in a coordinator-owned specification; the record contents
`CPTF` and `HUDF` load are described by shape and validation only, and their
component meanings stay unnamed**

## Source identity

| Role | File | SHA-256 | Bytes |
| --- | --- | --- | ---: |
| Simulation module | `mercsw.dll` | `0E3D7CCCB004EB7DC9FF8F6E9935AE1A9A71DEE3A69E52DBFD1CF42543662376` | 732,672 |
| Archive | `MW2.PRJ` | `1F4410C0B80F5AB62BFF64F1919B44E9123D8822365C4E77FD0D10A7FA178985` | 51,841,737 |

Evidence type is `static` plus a read-only full-corpus scan of the archive's
`BWD` group. Every corpus figure below was produced by one walk and
independently reproduced by a second. No original records, payloads, listings,
resource names or chassis names are stored in this repository; only counts,
offsets, distributions and arithmetic.

Chunk offsets include the eight-byte tag and size header, matching
[BWD world construction](bwd-world-construction.md). All integers are
little-endian.

## These four tags are per-chassis, and they are not per-map

Stated first, because these records were briefed as part of a per-map
environment set and they are not.

`VPTF`, `CPTF`, `HUDF` and `PITF` occupy **67 `BWD` resources** that are
**disjoint** from the 68 resources carrying the per-map planet records and from
the 67 carrying the briefing records. The partition, its zero intersections and
its exact union of 202 resources are recorded in
[BWD per-map environment records](bwd-environment-records.md).

| Tag | Chunks | Resources | Complete size |
| --- | ---: | ---: | ---: |
| `VPTF` | 67 | 67 | 20 |
| `CPTF` | 67 | 67 | 20 |
| `HUDF` | 67 | 67 | 20 |
| `PITF` | 66 | 66 | 20 |

This table is **complete** for these four tags across the whole archive. The
first three co-occur in all 67 resources; `PITF` is present in 66 of them and
absent from one. No resource carries more than one chunk of any of the four.

A loader that reads these four tags out of a mission's environment resource
finds nothing, and a dependency closure that expects them alongside the planet
records is looking in the wrong resources. They belong to a chassis.

## One layout, shared with the other reference chunks

All four records have the shape already established for `INCL`, `ASND` and
`MUSI`: an identifier and a name that should select the same resource.

| Chunk offset | Type | Meaning |
| ---: | --- | --- |
| `+0x00` | `char[4]` | `VPTF`, `CPTF`, `HUDF` or `PITF` |
| `+0x04` | `u32` | complete chunk size including the header; always 20 |
| `+0x08` | `i16` | referenced resource identifier |
| `+0x0A` | `char[10]` | referenced resource name, bounded by the ten bytes that remain in the chunk |

The name field is ten bytes, not fourteen: these records are 20 bytes where
`ASND` is 24. A reader that reuses the `ASND` name extent overruns the chunk.

Identifiers `-1` and `-2` request name resolution instead of identifier
resolution, the same convention `INCL` and `GPS\0` use, which is why the field is
signed. Chunk names are stored lower case and archive symbol names upper case,
so any comparison between the two must fold case.

## Cross-group agreement is complete

Each tag names a resource in a specific archive group. In every record that can
resolve, the stored identifier equals the identifier of the co-stored name's
symbol.

| Tag | Target group | Records agreeing | Sentinels |
| --- | --- | ---: | ---: |
| `VPTF` | `BWD` | **67 of 67** | 0 |
| `CPTF` | cockpit group | **67 of 67** | 0 |
| `HUDF` | HUD group | **66 of 66** | 1 |
| `PITF` | `BWD` | **66 of 66** | 0 |

This table is **complete** for all four tags across the whole archive. As with
`ASND` and `MUSI`, both resolution paths recover the same resource on shipped
data, so the redundancy hides which path the original actually runs; the
identifier path is the one traced.

**The single `HUDF` sentinel does not resolve by either path.** Its identifier is
`-1`, which requests name resolution, and its co-stored name matches no symbol in
the target group. The record therefore selects nothing. It sits in a resource
that the accepted evidence characterises as a development chassis rather than a
shipped one, which is why it is reported as an authored dead reference rather
than as a loader defect. A compatible reader should report it and continue.

## `VPTF` and `PITF` ingest another `BWD` resource

Confidence `confirmed`. Both handlers open the referenced `BWD` resource and
**re-enter the chunk dispatcher on it**, exactly as the include record does. They
are recursive ingest edges, not passive references.

**This corrects an accepted cross-cutting statement.**
[BWD world construction](bwd-world-construction.md) records that *exactly two*
chunk tags cause another `BWD` resource to be ingested. **Four do:** `INCL`,
`GPS\0`, `VPTF` and `PITF`. That specification is coordinator-owned and is
deliberately **not edited by this document**; the finding is recorded here and
flagged for central amendment, together with the criterion that the amended
statement should carry.

Two consequences follow immediately.

- **A dependency closure that walks only include and spawn edges is incomplete
  wherever it reaches a chassis resource.** The 26-resource closure accepted for
  the candidate mission scene is unaffected, because it does not reach one; a
  closure that does reach one will under-report.
- **Non-de-duplicated recursive ingest applies here too.** The ingest rules in
  that specification — depth-first, pre-order, no de-duplication, case-folded
  identity, cycle termination — govern these two edges unchanged. A
  reimplementation must apply its existing open-count and depth ceilings to
  them.

## `CPTF` and `HUDF` load layout records

Both tags reference a resource in a group of their own and load a fixed set of
values from it. The **shape** of what is loaded is confirmed; the **meaning** of
the individual components is not established by any decompiled consumer, so no
component is named here.

### `CPTF`

The referenced cockpit resource supplies a layout consisting of a group of five
rectangles, a further group of nineteen rectangles, and one coordinate pair.
Nothing validates or transforms them on the load path.

### `HUDF`

The referenced resource supplies five pairs, three scalars and fifteen
rectangles. Two rules on the load path matter more than the shape.

**Component-wise validation, with zeroing rather than rejection.** Each component
is checked against the range 0 through 100. A component outside the range does
not reject the record and does not abort the load: the failing item is written as
zero. A reimplementation that rejects instead will diverge on any authored value
outside the range, and one that clamps instead will invent a value the original
never produced.

The 0-to-100 range corroborates a percentage-of-frame reading for these
coordinates, and the neighbouring raster-space rescale recorded for `HRZM` in
[BWD per-map environment records](bwd-environment-records.md) makes such a
reading plausible. **No consumer proves it**, so the components keep no name and
this paragraph is an observation, not a field definition.

**Replication across eight slots, behind a one-shot flag.** The validated layout
is replicated into eight slots, and the whole load is guarded by a flag that the
load itself sets, so only the first `HUDF` chunk reached in a process takes
effect. Inside the original's per-mission module lifetime that is harmless — one
chassis's layout is loaded once and used. A reimplementation that keeps a single
process alive across missions must reset the flag explicitly, or the second and
every later mission will present the first mission's layout. This lifetime
consequence is `inference` from the flag's shape and the module's per-mission
lifetime; the flag behaviour itself is `confirmed`. The same hazard class is
already recorded for the image registry's once-per-process reset in
[BWD authored image registry](bwd-image-registry.md).

## Legacy hazard: unbounded name copies

`VPTF` and `PITF` copy their name field with an **unbounded string copy**. This
is worse than the bounded-but-overlong copy recorded for `INCL`, which reads a
fixed two bytes past a 20-byte chunk: here there is no length limit at all, so a
name with no terminator inside its ten declared bytes runs into whatever follows
the chunk until a zero byte happens to appear. `HTXT`, in the planet family,
shares the defect.

Across the name-bearing chunks of this family every shipped name terminates
inside its declared extent, so the hazard is **latent, not live**. A compatible
reader must still bound the name by the ten bytes that exist and report whether a
terminator was found, exactly as the `INCL` and `ASND` readers do.

## Reimplementation consequence

No new reader ships with this specification. These are four instances of a record
shape the repository already reads, and they must reuse the existing bounded-name
and identifier-sentinel helpers rather than a private copy.

- **Bound the name to ten bytes.** The `ASND` fourteen-byte extent is wrong here.
- **Treat `VPTF` and `PITF` as ingest edges** in any graph builder, subject to
  the same cycle termination and ceilings as include edges.
- **Do not place these tags in a per-map environment loader.** They are
  per-chassis, and the resource sets are disjoint.
- **Report the unresolvable `HUDF` reference** rather than treating it as
  corruption or substituting a default.
- **Zero, do not reject and do not clamp**, a `HUDF` component outside 0 through
  100.
- **Reset the `HUDF` one-shot flag** at mission boundaries if the process
  outlives a mission.

## Open items

- What the `CPTF` and `HUDF` layout components mean individually. The shipped
  distributions were not collected for the referenced resources' contents, which
  are outside this specification's boundary.
- Whether the eight `HUDF` slots correspond to a fixed presentation set or are
  indexed at runtime. Only the replication itself is traced.
- Which resolution path — identifier or name — the original actually takes for
  `CPTF` and `HUDF`. Shipped data cannot discriminate, because the two agree in
  every resolvable record.
- Whether the one resource that carries no `PITF` chunk is the same one that
  carries the unresolvable `HUDF` reference. The two counts are consistent with
  that reading and nothing in the accepted evidence establishes it.

## Related specifications

- [BWD per-map environment records](bwd-environment-records.md)
- [BWD world construction and resource dependencies](bwd-world-construction.md)
- [BWD audio records](bwd-audio-records.md)
- [BWD authored image registry](bwd-image-registry.md)
- [PRJ resource archive](prj.md)
