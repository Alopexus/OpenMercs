# BWD audio selection records

Status: **three authored selection paths are confirmed — the two fixed
reference chunks, the mission table's four name fields, and a looping-emitter
task chunk; the fixed chunks select by identifier and the other two select by
name, and that inversion is confirmed in both directions; the previously
recorded four-chunk anomaly is withdrawn, and the four records behind it are
characterised as a structural set whose run-time consumer remains untraced**

## Source identity

| Role | File | SHA-256 | Bytes |
| --- | --- | --- | ---: |
| Loader | `mercsw.dll` | `0E3D7CCCB004EB7DC9FF8F6E9935AE1A9A71DEE3A69E52DBFD1CF42543662376` | 732,672 |
| Archive | `MW2.PRJ` | `1F4410C0B80F5AB62BFF64F1919B44E9123D8822365C4E77FD0D10A7FA178985` | 51,841,737 |

Evidence type is `static` throughout, backed by read-only full-corpus scans of
the `BWD` and `SNDS` groups. Chunk offsets are relative to the start of the
complete chunk and therefore include its eight-byte tag and size header,
matching the convention in
[BWD world construction](bwd-world-construction.md).

## What this revision withdraws

Three previously recorded statements do not survive the corpus and consumer
checks below. They are listed rather than quietly edited, because this project
records retractions.

| Previously recorded | Status | Replaced by |
| --- | --- | --- |
| `ASND` and `MUSI` are the only two world-data chunks that select an audio resource | **withdrawn** | [Three authored selection paths](#three-authored-selection-paths) |
| Four `ASND` chunks name a `RIFF` resource the step path cannot load, recorded as an unexplained anomaly | **withdrawn** | [One resource, four references](#one-resource-four-references) |
| `ASND` lives in the per-map environment resources | **wrong** | [Where `ASND` actually lives](#where-asnd-actually-lives) |

The third statement was never made in this specification; it appears in the
project's planning documents, which are amended by their owner. It is recorded
here because this is the specification that carries the evidence against it.

A fourth statement is refuted elsewhere and noted here for continuity: a
mission's dependency closure **does** name sounds, through four `MTBL` fields.
See [BWD containers and MTBL mission tables](bwd-mtbl.md).

## Three authored selection paths

| Path | Carrier | Names | Resolved at run time by | Populated instances |
| --- | --- | --- | --- | ---: |
| fixed reference chunk | `ASND` | a `SNDS` resource | identifier | 67 chunks |
| fixed reference chunk | `MUSI` | a `MUS` resource | identifier | 104 chunks |
| mission-table field | `MTBL`, four fields | a `SNDS` resource | **name** | 1,803 fields |
| task chunk | `TSK\0` kind 4 | a `SNDS` resource | **name**, inside a text parameter | 46 of 62 chunks |

This table lists every authored selection path traced so far. It is **not**
claimed complete. Two of the four rows were unknown one wave ago, and the
runtime reaches many more sounds from compiled tables that no archive record
names at all; the residual is quantified in
the audio middleware interface.

The two halves of the table disagree about which stored field is live, and that
is the single most consequential fact in this document. It is stated in full
under [Identifier or name](#identifier-or-name-the-two-halves-disagree).

## The two fixed reference chunks

`ASND` and `MUSI` are both fixed 24 bytes and share a layout.

| Chunk offset | Type | Meaning |
| ---: | --- | --- |
| `+0x00` | `char[4]` | `ASND` or `MUSI` |
| `+0x04` | `u32` | complete chunk size including the header; always 24 |
| `+0x08` | `i16` | referenced resource identifier |
| `+0x0A` | `char[14]` | referenced resource name, NUL-padded |

`ASND` names a `SNDS` resource. `MUSI` names a `MUS` resource. Neither chunk
carries a volume, a priority, a loop flag, or any other parameter: the whole
record is a reference.

The name field occupies the fourteen bytes that remain inside the chunk. The
legacy loader copies it with an **unbounded string copy**, so a name with no
terminator inside those fourteen bytes runs into whatever follows the chunk.
This is the same hazard the `INCL` chunk carries, and it is handled the same
way: a compatible reader bounds the name to the fourteen bytes that exist and
reports whether a terminator was found inside the field.

**No shipped chunk exercises the hazard.** All 171 `ASND` and `MUSI` names
terminate inside their declared extent, and a concurrent investigation found the
same negative across every other name-bearing chunk tag in the archive, under
every counting convention it tried. Evidence type `static`, confidence
`confirmed`.

That negative is a reason to keep the bound, not to drop it. The unbounded copy
is in the loader whether or not the shipped data provokes it, and the inputs a
reimplementation must survive include edited and malformed archives, which are
not shipped data.

### The identifier convention is the geometry convention

Identifiers `-1` and `-2` request resolution by name instead of by identifier,
exactly as they do for `INCL` and `GPS\0`. That is why the field is signed.

What the corpus shows is stronger than the convention requires:

| Chunk | Chunks | Host resources carrying them | Identifier equals the co-stored name's `SYMB` identifier | Sentinels |
| --- | ---: | ---: | ---: | ---: |
| `ASND` | 67 | 67 | **67 of 67** | 0 |
| `MUSI` | 104 | 104 | **104 of 104** | 0 |

This table is **complete** for both chunk tags across the whole archive. Every
authored chunk carries both a valid identifier and a name, they agree in every
case, and no chunk uses a sentinel. On this path the identifier lookup is what
actually runs, but the redundancy means either lookup recovers the same
resource on shipped data.

No host resource carries more than one chunk of either tag. The middle column
counts the resources that *carry* a chunk, not the resources those chunks
*name*; the two are very different numbers, and conflating them is what
produced the withdrawn anomaly below.

### Case differs between the two namespaces

The archive stores these chunk names in **lower case** and the corresponding
`SYMB` entries in **upper case**. A reimplementation that compares them byte for
byte finds zero matches and will conclude, wrongly, that the name path is
broken. Compare case-insensitively; the group-tag comparison elsewhere in the
`PRJ` reader already does the same, and so does the resolver used by the two
name-selecting paths described later in this document.

## `ASND` overrides a compiled default

**Read by this project since 2026-09-05**:
`mercs_assets::chassis_animation::step_sound` reads the identifier off the
chassis's `ASND`, and the client plays it at the actor on every footstep key the
walk cycle enters; see the animation.

An `ASND` chunk writes its resource identifier into the actor record. It does
not enable a feature or turn a sound on.

The distinction matters because the step-sound path has a **compiled default of
resource identifier 282**. An actor with no `ASND` chunk is not silent; it uses
the default. What the chunk does is replace that default for one actor. A
reimplementation that treats a missing `ASND` as "no sound" is silent where the
original is not, and a reimplementation that treats a present `ASND` as "sound
enabled" has the causality backwards.

## Where `ASND` actually lives

`ASND` was previously described as belonging to the per-map environment
resources, alongside the fixed one-record-per-map tags. **That is wrong**, and
two independent co-occurrence measurements over all 67 host resources refute
it.

| Tags tested in the same host resource | Hosts, of 67 |
| --- | ---: |
| any per-map environment tag (`PLNT`, `CLIM`, `LITE`, `INIT`, `VIEW`, `HRZM`, `HTXT`, `LTBL`) or `SDSC`/`SUPS` | **0** |
| `MTBL` or `BLK\0` | **0** |
| `GP\0\0`, `THNG`, `OBJ\0` and `REPR`, all four present | **67** |
| the chassis presentation tags | 63 |

The tags in this table were selected to discriminate between the environment
reading and the actor reading. The counts are complete over the 67 hosts, but
the tag list is **not** a complete inventory of the tags those resources
contain.

The result is unambiguous in both directions: no `ASND` host is a map, and every
`ASND` host carries the object and representation tags that define an actor. The
record modifies one actor type, not one map, which is what a per-actor
step-sound override implies anyway. Evidence type `static`, confidence
`confirmed`.

**The 63 in the last row is not an incidental shortfall.** The four hosts that
carry no chassis presentation record are *exactly* the four whose `ASND` chunk
names a `RIFF` resource. That set equality is specified in
[One resource, four references](#one-resource-four-references), and the two
figures belong together: 63 and 4 partition the same 67 hosts twice over — once
by presentation records and once by named container class — and the two
partitions coincide.

The per-map environment tags themselves are specified elsewhere and are not
described here.

## One resource, four references

The previous revision recorded that four of the 67 `ASND` chunks name a `RIFF`
resource which the step-sound path, requiring the `SFLX` signature, cannot load,
and left that as an open anomaly with two surviving readings. **Both halves of
that framing were wrong.**

All 67 `ASND` chunks between them name just **four distinct `SNDS` resources**:

| Class of the named resource | Distinct resources | Chunks naming them |
| --- | ---: | ---: |
| `SFLX` | 3 | 63 (28, 20 and 15) |
| `RIFF` | **1** | **4** |
| **Total** | **4** | **67** |

This table is **complete** for the tag. So there are not four anomalies. There
is one authored resource referenced by four host resources, which is a much
weaker signal than four independent authoring mistakes — and it is entirely
ordinary for several actors to share one ambient.

The second half of the correction is that a `RIFF`-capable consumer now exists.
The looping ambient emitter described below reaches its resource through a
different middleware entry point and is the consumer of six distinct `RIFF`
resources, one of which is exactly the resource these four chunks name.

### The four are a structural set, not a scatter

The concurrent environment investigation noticed an arithmetic coincidence
between two counts of four and asked for an intersection check. The coordinator
reproduced it, and the result is exact.

| Property of an `ASND` host | Hosts, of 67 |
| --- | ---: |
| carries at least one of the fourteen fixed environment or chassis record tags | 63 |
| carries **none** of them | **4** |
| names an `SFLX` resource | 63 |
| names the `RIFF` resource | **4** |

Both partitions are **complete** over the 67 hosts, and the two four-element
sets are **equal** — set equality, not overlap. Evidence type `static`,
confidence `confirmed`. The observation is the environment investigation's; the
confirmation is the coordinator's independent reproduction.

The fourteen fixed record tags divide the resources that carry them into a
per-map family and a chassis family. These four hosts are in neither. They carry
no cockpit-layout reference, no HUD reference and no pitch reference, and they
are precisely the four whose step-sound slot names a container class the step
path rejects. Those two properties are not plausibly independent.

**This weakens the authoring-defect reading considerably.** An authoring slip is
a scatter: it lands where a person made a mistake, and there is no reason for it
to land on exactly the four resources that also lack every chassis presentation
record. A property that coincides perfectly with an unrelated structural
partition is a property of the structure, not an accident of authoring. The four
records are now **characterised** rather than merely counted.

The natural reading is that these four are not actors the player occupies. A
host with no cockpit and no HUD is not something you sit inside, and it names a
looping-capable container rather than a footstep container — which is what an
aircraft or a similar non-piloted actor would want. Evidence type `inference`,
confidence `probable`, and no better than that: the structural fact is
established, the semantic one is not. Nothing traced identifies what these four
host resources represent, and the tag inventory that would settle it belongs to
the environment specifications rather than to this document.

### What is still not established

Which path those four hosts take at run time. The step-sound consumer still
requires the `SFLX` signature, so if the four chunks feed it they still fail; if
the emitter path reads the same actor field, they play. The set equality above
makes the second reading more attractive but does not demonstrate it — it
characterises the four records, not the code that consumes them.

This therefore remains a **narrowed open item rather than a resolution**, and the
discriminator is unchanged: one targeted observation under the reference virtual
machine, watching whether an actor of one of those four types emits sound,
settles it.

Until then a reimplementation should reproduce the signature check on the step
path, record the case, and not silently add a `RIFF` arm to a consumer that
provably does not have one.

## `MUSI` selects a music track

A `MUSI` chunk selects a `MUS` resource. `MUS` is not audio — it is a
two-integer ASCII record naming a CD redbook track — so a `MUSI` chunk is a
request for the CD player and not for the sample mixer. See
[MUS and XMID music resources](mus-and-xmid.md). The two subsystems do not meet:
nothing in the effects path reads a `MUS` resource and nothing in the music path
reads a `SNDS` resource.

## `TSK\0` kind 4: the looping ambient emitter

A `TSK\0` chunk carries a kind value whose low 16 bits select one of six
handlers. The dispatch has exactly six entries and the shipped corpus uses all
six.

| Kind low word | Chunks |
| ---: | ---: |
| 0 | 6 |
| 1 | 346 |
| 2 | 36 |
| 3 | 810 |
| **4** | **62** |
| 5 | 87 |
| **Total** | **1,347** |

This table is **complete**: it covers every `TSK\0` chunk in the archive, and
the observed range 0 through 5 matches the dispatch table's six entries exactly,
with no value falling outside it.

**Read since** (W8, 2026-10-15, both builds): kind 0 (`0x1000E170`) is a
**spin**, `"<node>;%f,%f,%f,%f"`, degrees about the node's own axes a period
of the fourth number's seconds; its six chunks are `iva1are1`'s turbine
blades. See [the spin tasks](../behavior/spin-tasks.md).

Kind 4 dispatches to a **looping ambient emitter**. It is the third authored way
to select a sound, and it was not reported anywhere before this revision.

### The parameter is text

Unlike `ASND`, this chunk does not carry a binary reference. It carries a
delimited text parameter whose grammar is:

```text
integer ';' integer ',' name ',' integer
```

The name is looked up in the `SNDS` group through the same case-insensitive
archive resolver the mission tables use, described under
[Identifier or name](#identifier-or-name-the-two-halves-disagree). No identifier
is stored beside it, so on this path the name is the only reference that exists.

The second integer is a distance. It is **multiplied by 100 when the chunk is
loaded**, and the emitter stops feeding the voice once the listener is beyond
the scaled value. The unit of the scaled distance is the runtime's own and is
not named here. The first and last integers are not interpreted in this
revision and keep no name.

**Read since** (S8, 2026-10-15, both builds; [the sound tasks](../behavior/sound-tasks.md)):
the first integer is the **node** the sound stands at, an authored instance
key in the chunk's own resource; the range is authored in **metres**, so the
scaled value is world units at a hundred to the metre; and the last integer
is the task's **switch**, a zero letting the voice go on every update (all
shipped chunks carry `1` but `iva1are1`'s three windmills, `10`). The 16
non-resolving chunks are the four `crowd03` emitters of each of `sol1scri`
to `sol4scri`: no archive symbol and no file in the install tree carries
the name, so they are silent. The pitch table is drawn from on **every
update**, not once a voice.

### What the corpus names

| Observation | Result |
| --- | ---: |
| Kind-4 chunks | 62 |
| Naming a resolvable `SNDS` symbol | **46** |
| Not resolving to a `SNDS` symbol | 16 |
| Distinct resources reached | **7** |
| — of those, `RIFF` | 6 |
| — of those, `SFLX` | 1 |
| Chunks resolving to a `RIFF` resource | 43 |
| Chunks resolving to an `SFLX` resource | 3 |

This table is **complete** over all 62 kind-4 chunks. The 16 non-resolving
chunks are an open item: they may name something outside the `SNDS` group, or
carry the parameter for a purpose the emitter does not use. Nothing traced
discriminates, and they are not assumed to be defects.

The class split is the interesting part. This path is overwhelmingly a `RIFF`
consumer — 43 of 46 resolving chunks and 6 of 7 distinct resources — which is
the exact inverse of `ASND`, where 63 of 67 chunks name `SFLX`. Two selection
paths that both target the same archive group prefer opposite container classes.

### Why it can carry `RIFF`

The streaming path specified in
the audio middleware interface
decodes `SFLX` blocks into a double buffer and would reject a `WAVE` image. The
emitter does not use it. It hands the resource image to the middleware's
file-image entry point instead, which parses a `WAVE` container itself.

The dispatch, the parameter grammar, the name resolution and the class split are
`static` and `confirmed`. That the file-image entry point would reject an `SFLX`
image — and therefore that the choice of entry point is what makes the class
split possible — rests on public knowledge of the middleware rather than on a
trace of it. Evidence type `public` plus `inference`, confidence `probable`.

This path is also where the ten-entry pitch table is used: the emitter selects an
index at random per voice, and it is the **only** consumer of that table.

## Identifier or name: the two halves disagree

Both fixed chunks store an identifier and a name, and the identifier lookup is
what runs. Both name-selecting paths do the opposite.

The mission-table materialiser makes four calls to the archive name resolver,
passing archive group index 10 — the `SNDS` group — and a pointer to the stored
**name**, at each of the four fields specified in
[BWD containers and MTBL mission tables](bwd-mtbl.md). The co-stored `i16` is
never read on that path. The `TSK\0` kind-4 emitter reaches the same resolver
with the name parsed out of its text parameter. Resolution is case-insensitive
in every case.

| Path | Stored | Read at run time | Dead |
| --- | --- | --- | --- |
| `ASND`, `MUSI` | identifier and name | identifier | name |
| `MTBL`, four fields | identifier and name | **name** | identifier |
| `TSK\0` kind 4 | name only | name | — |

This table is **complete** for the three paths, and the inversion is
`confirmed` in both directions.

The consequence is narrow but real. Across the whole shipped archive the stored
identifier and the resolved name agree — 67 of 67 and 104 of 104 for the fixed
chunks, 1,803 of 1,803 for the mission-table fields — so a reader that takes
either field reproduces the original exactly on shipped data. The two readings
separate only on an **edited** archive: change a name without changing its
identifier, or renumber a group, and a reader that trusts the identifier
diverges from the original on `MTBL` and agrees with it on `ASND`. A
reimplementation should therefore resolve each path the way the original does
rather than picking one rule for all of them.

## Reimplementation

No new reader ships with this specification.

The fixed chunk layout is small and belongs with the other fixed-size `BWD`
chunk readers rather than in a module of its own; the audio work in this crate
is the `SNDS` container reader in `mercs_formats::snds`. When `ASND` and `MUSI`
are decoded they must use the existing bounded-name and identifier-sentinel
helpers rather than a private copy, and the name comparison must be
case-insensitive.

Three properties matter more than the layout for anything that computes a
mission's audio dependencies:

- resolve `MTBL` fields by **name** and the fixed chunks by **identifier**, for
  the reason given above;
- treat a `TSK\0` kind-4 parameter as text and bound every field of it, since a
  malformed parameter is a parse problem rather than a bounded record read;
- do not assume a named resource is `SFLX`. Two of the three paths reach `RIFF`
  resources, and one of them reaches almost nothing else.

## Rejected interpretations

| Interpretation | Why it was rejected |
| --- | --- |
| `ASND` and `MUSI` are the only authored audio selectors | mission tables carry four `SNDS` name fields and `TSK\0` kind 4 carries a fifth path |
| `ASND` is a per-map environment record | 0 of 67 hosts carry any per-map environment tag; 67 of 67 carry the actor tags |
| four `ASND` chunks are four authoring defects | they are four references to one resource; a `RIFF`-capable consumer exists; and the four hosts are exactly the four carrying no chassis presentation record, which an authoring slip would not select |
| a present `ASND` chunk enables a sound | the step sound has a compiled default; the chunk replaces it |
| the identifier is the live field everywhere | it is live for the fixed chunks and dead for the mission-table fields |
| a `MUSI` chunk requests the sample mixer | `MUS` selects a CD redbook track and never reaches the effects path |

## Open items

- Whether the four hosts naming the single `RIFF` resource take the step path,
  which would reject it, or the emitter path, which would play it. One targeted
  observation settles this. The four records are now characterised — they are
  exactly the hosts carrying no chassis presentation record — but the consumer
  is still untraced, and characterising the data does not trace the code.
- What those four host resources represent. The non-piloted-actor reading is
  `inference` at `probable`; the tag inventory that would settle it belongs to
  the environment specifications.
- ~~What the 16 non-resolving `TSK\0` kind-4 parameters name.~~ `crowd03`,
  four on each Solaris arena's script (S8, 2026-10-15).
- ~~The meaning of the first and last integers in the kind-4 parameter, and the
  unit of the scaled distance.~~ The node, the switch, and metres (S8; see
  [the sound tasks](../behavior/sound-tasks.md)).
- Whether resource 282's compiled step default is itself overridable by data, or
  only per-actor by `ASND`.
- Whether a `MUSI` chunk's effect survives a mission restart, which is a
  behaviour question rather than a format question.

## Related specifications

- [BWD containers and MTBL mission tables](bwd-mtbl.md)
- [SNDS audio resources](snds.md)
- [MUS and XMID music resources](mus-and-xmid.md)
- [BWD world construction and resource dependencies](bwd-world-construction.md)
- Audio middleware interface
