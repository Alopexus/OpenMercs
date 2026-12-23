# Campaign personnel

Status: the authored origin of every offered person, both record grammars, the
hire and release lifecycle, the shared identity allocator, the capacity gates,
the attribute export chain across the module boundary, and the two constant
tables are confirmed; the absence of any mission-derived personnel field write
is **`confirmed` since 2026-09-11**, the one named gap having been read; the individual meaning of the eight attribute
slots and the gameplay noun for family B remain open

This specification covers where campaign personnel come from, how the two
personnel families differ, what happens to a record between being offered and
being deleted, and which of its bytes cross into the simulation. Money is
covered elsewhere: the periodic salary charge is part of
[Mission result ingestion and career settlement](campaign-mission-result.md),
the durable record that holds every count is
[Campaign career state record](campaign-career-state.md), and the serialized
byte layout is
[Shell career save container](../formats/save-shell-career.md).

## Source identity

- Campaign/shell module: `MW2SHELL.DLL`
- Shell SHA-256:
  `3216B2F1FFD752796CBDCE831F1DE87EE4C969600FA92695DAC3AADCB25828D3`
- Simulation module: `mercsw.dll`
- Simulation SHA-256:
  `0E3D7CCCB004EB7DC9FF8F6E9935AE1A9A71DEE3A69E52DBFD1CF42543662376`
- Main Titanium archive: `MW2.PRJ`
- Archive SHA-256:
  `1F4410C0B80F5AB62BFF64F1919B44E9123D8822365C4E77FD0D10A7FA178985`
- Installed career save: `SHELLMER.CFG`, 85,889 bytes
- Save SHA-256:
  `BE1615DA7039B7930DE27548A1EE5C01382D086C7371ECCDB8A6B617F61EC82D`
- Career root pointer: `0x100D3D58`
- Evidence types: `static`, plus read-only structural measurement of one
  installed career save and a metadata-only tag census over the archive

Addresses below are preferred virtual addresses. Each belongs to exactly one
module and is meaningful only with that module's hash; the shell and simulation
address spaces are never combined. No authored name, callsign, biography, or
other original text is reproduced here. Only offsets, widths, strides, counts,
scalar constants, and the arithmetic that consumes them are recorded.

| Preferred address | Module | Role |
| --- | --- | --- |
| `0x1006B879` | shell | campaign definition loader and offered-list refill |
| `0x10007EB6` | shell | archive fetch by name |
| `0x1006AECC` | shell | family A record builder |
| `0x1006B0DB` | shell | family B record builder |
| `0x1002CE0E` | shell | hire and release, both families |
| `0x10049399` | shell | novice-mode bulk hire at career start |
| `0x10048D73` | shell | identity allocation |
| `0x10048D9E` | shell | primary-record clone, stride `0x9D3` |
| `0x1005B744` | shell | creation of the player's own record |
| `0x1004A254`, `0x1004A2B4` | shell | lookup of the player's own record |
| `0x10052829` | shell | mission launch / actor-spawn file writer |
| `0x10052540` | shell | actor-spawn chunk builder |
| `0x1001D1D3` | shell | career mutation after debriefing |
| `0x1001CCBD` | shell | roster and inventory cleanup |
| `0x1001CF7F` | shell | debriefing callee, **not decompiled** |
| `0x1004A391` | shell | Mech-destroyed predicate |
| `0x1001B632` | shell | family A salary summation |
| `0x1001B6A0` | shell | family B salary summation |
| `0x100B7850` | shell | difficulty seed table |
| `0x100B78B0` | shell | attribute default table |

## The two families are independent, not a mirrored pair

The primary (Mech) family is stored as a matched A/B pair: one identity, two
records, one of them a clone of the other. **Personnel is not.** Families A and
B are two separate collections that happen to be stored next to each other.

Six independent grounds establish this, and no one of them would be sufficient
alone:

- **Separate count fields.** Career `+0x132` sizes family A and `+0x136` sizes
  family B. The primary pair shares a single count, which is exactly what makes
  it a pair.
- **Separate source tags.** A campaign definition names family A resources and
  family B resources through two different chunks.
- **Separate builders.** `0x1006AECC` and `0x1006B0DB` are distinct routines
  producing distinct record sizes.
- **Different record grammars.** `0x2066` against `0x205E` bytes, with
  different field orders and a differently aligned attribute block. A mirror
  cannot have a different layout from its original.
- **Different capacity gates.** The hire gate admits family A while the owned
  count is below 8, and family B while it is below 1.
- **The salary summation adds both.** A mirror would be charged twice.

The last is the decisive one for a reimplementation. If the two were modelled as
a pair, every periodic expense would double-count.

Do not describe these two collections as an A/B pair anywhere, and do not
transplant the pairing-by-identity rule that the primary family requires.

Confidence: `confirmed`.

## Origin: every offered person is authored

**There is no generator and no RNG anywhere on this path.** Each person a
campaign definition offers is an individually named archive resource carrying
one fixed `0x5C`-byte record and an optional description chunk. The shell reads
authored data; it does not roll attributes.

This is a stronger claim than "the values look hand-picked", and it rests on the
loader rather than on the values. The campaign definition loader at
`0x1006B879` carries two chunks whose payloads are arrays of `0x10`-byte
resource names. For each name it fetches a BWD-group archive resource through
the archive fetch at `0x10007EB6`, hands the resource to the matching builder,
and appends the built record to the corresponding offered list. No random source
is consulted between the fetch and the append.

### Four four-character codes, two levels

The naming here is a genuine trap, because two of the four codes differ by one
transposed letter and sit one level apart.

| Code | Level | Role |
| --- | --- | --- |
| `PTLT` | campaign definition chunk | array of `0x10`-byte resource **names**, built into offered family A |
| `THLT` | campaign definition chunk | the same, built into offered family B |
| `PILT` | archive resource chunk | the `0x5C`-byte **record** inside a family A resource |
| `TECH` | archive resource chunk | the `0x5C`-byte record inside a family B resource |

`PTLT` and `THLT` name resources. `PILT` and `TECH` are what those resources
contain. A reader that treats them as one namespace will look for records in the
definition and names in the resource, and find neither.

A metadata-only census of the shipped archive counts 33 `PILT` chunks and 10
`TECH` chunks, so 33 authored family A resources and 10 authored family B
resources are available for campaign definitions to name. Those are corpus
totals, not per-definition offer counts: how many a given definition names is a
property of its `PTLT` and `THLT` chunks.

Confidence: `confirmed` for the loader path, the two chunk levels, and the
counts.

### The authored record, `0x5C` bytes

The record is a chunk in the ordinary framing already established for BWD-group
resources: a four-byte tag, a `u32` complete size that includes the eight-byte
header, and a body.

| Offset | Type | Role |
| ---: | --- | --- |
| `+0x00` | `char[4]` | tag, `PILT` or `TECH` |
| `+0x04` | `u32` | complete size, header included |
| `+0x08` | text[`0x20`] | authored name |
| `+0x28` | `i16[8]` | attribute block |
| `+0x38` | `i32` | salary rate per expense period |
| `+0x3C` | text[`0x10`] | authored text field |
| `+0x4C` | text[`0x10`] | authored text field |

`0x4C + 0x10 = 0x5C`, which tiles the record exactly. The size is fixed: every
authored record in the shipped archive is `0x5C` bytes and both builders assume
it.

### The optional `DSSR` description chunk

A record may be followed by a `DSSR` chunk carrying its biography. The chunk
belongs to the record that precedes it.

### Three legacy hazards on this path

All three are defects in the original walk. A reimplementation must **reject**
each rather than reproduce it, because reproducing them means reproducing a
buffer overrun or a null dereference.

**The declared size is ignored.** Both builders advance the walk by a hard-coded
`0x5C` and never read the size field they just passed over. A resource whose
record declared any other size would desynchronise the original's walk silently,
and every chunk after it would be interpreted at the wrong offset.

**Measured 2026-09-07, and it changes what a reader should do here.** Every
shipped `PILT` chunk declares a size that covers its `DSSR` description as
well as its record — 196 bytes for `PILOT`, 508 for `PILOT1` — so a reader
that validates the declared size against `0x5C` rejects **all 43** authored
personnel resources in the archive. The hard-coded advance is the format's
rule rather than a hazard the data happens to avoid: read the fixed `0x5C`
extent and treat the declared size as the record plus what follows it.
`mercs_formats::personnel::parse_authored` still validates and so has never
read a shipped resource; the note is on the reader.

**The description copy overruns at both ends.** The copy takes
`chunk_size - 1` bytes starting at `chunk + 0x08`. The chunk owns only
`chunk_size - 8` bytes from that point, so the copy reads up to **seven bytes
past the end of the chunk** — in practice, the first seven bytes of whatever
follows. It then writes a terminator at `description[chunk_size]` in a
destination of `0x2000` bytes, with **no bound of any kind**. A declared size of
`0x2000` already writes one byte past the destination; anything larger writes
proportionally further. Bound the source read to the chunk body and reject a
declared size that would write outside the destination. The largest description
chunk that stays inside it is `0x1FFF` bytes.

**A description with no record dereferences null.** The builder attaches the
description to the record it most recently created. A `DSSR` chunk appearing
before any `PILT` or `TECH` chunk therefore writes through a null pointer.
Reject it.

Confidence: `confirmed` for all three, each derived from the recovered walk
rather than from an observed failure.

### Offered lists are replaced wholesale

The loader at `0x1006B879` re-initialises **all six** offered lists before it
dispatches any chunk, then repopulates them from the definition's own chunks.

This answers the question that
[MechLab, store, bay and repair transactions](campaign-lab-transactions.md)
deferred to campaign progression. Offers are not topped up, aged, or carried
forward: loading a campaign definition discards the previous offered half
entirely and rebuilds it from the new definition. A record the player did not
hire is gone, and a record the player did hire is unaffected, because hiring
moved it into the owned half.

The consequence for a reimplementation is that the offered half is
**contract-scoped data owned by the campaign definition**, not durable career
state, even though the save file serializes it. See the same distinction in
[Campaign contract progression](campaign-contract-progression.md).

Confidence: `confirmed`.

## Family A record, `0x2066` bytes

The serialized layout is recorded neutrally in
[Shell career save container](../formats/save-shell-career.md). The roles below
each have a recovered reader or writer in this module. The two documents
describe the same bytes from two directions.

| Offset | Type | Role |
| ---: | --- | --- |
| `+0x0000` | text[`0x20`] | authored name |
| `+0x0020` | `i32` | assigned primary-pair identity; `-1` when unassigned |
| `+0x0024` | `i32` | own identity, allocated from career `+0x15E`; `-1` while offered or authored |
| `+0x0028` | `i16[8]` | attribute block, exported to the mission |
| `+0x0038` | `i32` | written `0` by every producer; **no recovered consumer** |
| `+0x003C` | `i32` | salary rate per expense period |
| `+0x0040` | `i32` | written `0` by every producer; **no recovered consumer** |
| `+0x0044` | text[`0x10`] | authored text field |
| `+0x0054` | text[`0x10`] | authored text field |
| `+0x0064` | text[`0x2000`] | biography |
| `+0x2064` | `u8` | `0` hired subordinate, `1` the player's own character |
| `+0x2065` | `u8` | genuinely untouched by the producer; retain verbatim |

The field at `+0x0020` holds an **identity**, not an array index. It is compared
against the primary-record identity at `+0x990`, which is allocated from the
same counter. Resolving it by position would pair a crew member with whichever
Mech happened to occupy that slot.

### `+0x2064` is a player flag, not an origin flag

The container specification recorded this byte neutrally as `origin_flag_2064`.
That name is wrong and is corrected here.

The byte is written `1` exactly once: on the record the shell creates for the
player at career start, at `0x1005B744`. Every recovered consumer treats `1` as
"this record is the player". Two of them, at `0x1004A254` and `0x1004A2B4`, use
the byte as the **lookup key** for the player's own record, scanning the owned
family A list for the entry that carries it. A third consumer is the salary
summation, which skips it.

The player's record is also distinctive in its contents: every attribute slot
holds `-1`, the salary rate is `0`, and the status byte is `1`. The player
therefore costs nothing and, because every slot is negative, inherits the entire
default attribute vector when deployed. That is not a special case in the
deploy path; it falls out of the ordinary negative-substitution rule described
below.

Confidence: `confirmed` for the single writer, the two lookup consumers, the
salary exemption, and the all-`-1` attribute block.

## Family B record, `0x205E` bytes

Two fields that the container specification named neutrally are corrected here,
and one of the corrections changes what the record *is*.

| Offset | Type | Role |
| ---: | --- | --- |
| `+0x0000` | text[`0x20`] | authored name |
| `+0x0020` | `i32` | **own identity**, allocated at hire from career `+0x15E`; `-1` while offered |
| `+0x0024` | `i32` | **salary rate** per expense period, summed unconditionally |
| `+0x0028` | `i32` | written `0` by the producer; no recovered consumer |
| `+0x002C` | `u8` | selection/assignment toggle, flipped by the roster screen |
| `+0x002D` | `i16[8]` | attribute block, **unaligned**: it starts on an odd offset |
| `+0x003D` | text[`0x10`] | authored text field |
| `+0x004D` | text[`0x10`] | five-character chassis key |
| `+0x005D` | `u8` | removal flag; `1` deletes the record during cleanup |
| `+0x005E` | text[`0x2000`] | biography |

`0x005E + 0x2000 = 0x205E` exactly.

**The correction at `+0x0020` matters more than it looks.** The container
specification called it `assigned_primary_handle` by analogy with the field at
the same offset in family A. It is not one. It is the record's own identity,
written by the hire path, and **family B has no assignment handle at all**.
There is no field anywhere in this record that binds it to a primary record.
The two families are laid out so that their first `i32` looks parallel and is
not; a reimplementation that carries the analogy across will attempt to resolve
a Mech identity out of a field that holds a personnel identity, and will
sometimes succeed by coincidence because both come from the same counter.

The container reader now carries the correction rather than only recording it:
the field is `PersonnelB::identity_0020` in
`crates/mercs-formats/src/save.rs`, which changes the serialized key in the
`personnel_b` arrays as well. The field at the same offset in family A keeps the
assignment name, because there it is accurate. See
[the save container](../formats/save-shell-career.md).

The toggle at `+0x002C` is reachable only when the career's roster size limit at
`+0x2E5F` is at least 3. That field is initialised to 3 and raised to 4
elsewhere, so the gate is satisfied in practice; it is recorded because it is a
real precondition on the only screen that writes the byte.

The attribute block starting at an odd offset is a decoding hazard, not a
curiosity. Overlaying an aligned host array reads the toggle byte as half of the
first slot and shifts every subsequent value. Decode it as a byte stream.

The chassis key at `+0x004D` is consumed by the post-mission cleanup, which
builds a generated `.MEK` path from it and unlinks that file. It is a catalog
key, not a filename: the path is constructed around it.

Confidence: `confirmed` for both corrections, the toggle's gate, the cleanup
consumer of the chassis key, and the removal flag.

## Lifecycle

### Hire and release

Preferred address `0x1002CE0E`, serving both families.

```text
gate = owned_count < 8    for family A
     = owned_count < 1    for family B

if not gate: refuse

identity = allocate()                  // 0x10048D73
unlink the record from the offered list, WITHOUT freeing it
append the same record to the owned list

family A: record[+0x24] = identity; record[+0x20] = -1
family B: record[+0x20] = identity
```

Release is the same motion in reverse: the record moves back to the offered
list, again without being freed or rebuilt.

Two properties are load-bearing.

**No balance is read or written on any hire or release path.** Hiring is free
and releasing pays nothing. Personnel cost enters the career only through the
periodic salary summation, which is charged once per contract as part of
settlement. A reimplementation that debits a signing fee, or credits a refund,
is inventing an economy the legacy build does not have.

**The record object is moved, not copied.** The same allocation appears in the
offered list before the hire and in the owned list afterwards. Every field
except the identity survives the transition, which is why an authored record's
attribute block is the block that eventually deploys.

Family A also forces its assignment field to `-1` at hire, so a newly hired crew
member arrives unassigned even if the authored record carried something else.
This agrees with the Mech bay's purchase path, which clears the assignment on
the Mech side; see
[MechLab, store, bay and repair transactions](campaign-lab-transactions.md).

Confidence: `confirmed` for both gates, the move semantics, the two different
identity destinations, and the absence of any balance access.

### Bulk hire in novice mode

`0x10049399` hires the **entire** offered family A list at career start in
novice mode. The per-record gate still applies, so the transfer stops at the
capacity of 8.

### Identity allocation

Preferred address `0x10048D73`:

```text
identity = career[+0x15E]
career[+0x15E] = career[+0x15E] + 1
return identity
```

The counter post-increments and never decreases. **One counter serves three
different record families**: primary pairs, personnel family A, and personnel
family B. It is not per family, and identities are therefore unique across all
three rather than within each.

This is recorded here and in
[Campaign career state record](campaign-career-state.md) because it explains an
observation that would otherwise look like a coincidence. The installed save
holds a counter of 12 with primary identities `0` through `11` and nothing left
over — which is consistent only because **zero personnel of either family have
ever been hired in that career**. A save in which anyone had been hired would
show gaps in the primary identity sequence, and a reader that expected the
primary identities to be dense would reject it.

Confidence: `confirmed` for the allocator and for the counter being shared
across all three families.

### Capacity

| Family | Gate | Shape |
| --- | ---: | --- |
| owned personnel A | 8 | `count < 8` |
| owned personnel B | 1 | `count < 1` |
| owned primary | 12 | `count == 12` refuses; see the transaction spec |

The two personnel gates are ordinary strict bounds, unlike the hangar gate,
which is an equality test. Do not unify the three.

## Deployment and the attribute export chain

This is the path that gives the attribute block its meaning, and it is the
discriminator that settled the A/B role assignment for the primary family.

### The launch writer reads the A-side lists

Preferred address `0x10052829`. The mission launch file writer walks up to three
lance slots. For each slot it scans **owned personnel A** for an entry whose
assignment field at `+0x20` is not `-1`, resolves that identity in **owned
primary A**, and passes the personnel identity to the actor-spawn chunk builder
at `0x10052540`.

It references neither B-side global. The file handed to the simulation is
therefore built from the A-side primary record, which is what establishes that
**array A is the live configuration and array B is the mirror**. The full
argument and its consequences are in
[MechLab, store, bay and repair transactions](campaign-lab-transactions.md);
it is noted here because this writer is the evidence.

The writer does not read family B's list either, and until 2026-12-23 this
document took that to mean family B never deploys. **It does**: the duty screen's
accept puts a selected record's fighter in the same three-place roster after the
wingmen, so it is written with the lance where a place is left. Family B is the
hired aerotech pilots; see [hired aerotech pilots](hired-aerotechs.md).

### The actor-spawn chunk builder

Preferred address `0x10052540`. The order below is the order the legacy code
performs, and each step overwrites the one before it.

```text
block[0..5] = difficulty_seed_row(row)[0..5]   // row 0 for the lance; see below for opposing stars
block[5]    = 0
block[6]    = 0
block[7]    = lance_slot_index

for i in 0..8:
    block[i] = personnel[+0x28 + i * 2]      // every slot, unconditionally

for i in 0..8:
    if block[i] < 0:                         // strictly negative
        block[i] = default_table[i]

emit a 100-byte actor-spawn chunk carrying block
```

The middle step overwrites **all eight** slots, including the two the seed left
at zero and the one that held the lance slot index. The seeded values therefore
survive only where the person's stored value is negative and the default table
happens to restore something similar — which is a coincidence of the tables, not
a mechanism. A reimplementation that merges the seed and the stored block
per slot, rather than overwriting wholesale and then substituting, will produce
different values.

**The substitution test is strictly "less than zero".** Zero is not negative and
is never substituted. This is the difference between "replace unset slots" and
what the code does, and slots 5 and 6 make it observable: their default is `0`,
so a stored `0` and a stored `-1` produce the same result there, while in slot 1
a stored `0` survives as `0` and a stored `-1` becomes `500`.

Confidence: `confirmed` for the order, the unconditional overwrite, and the
strict comparison.

### Default table, `0x100B78B0`

Applied per slot, only when the stored value is negative.

| Slot | 0 | 1 | 2 | 3 | 4 | 5 | 6 | 7 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Default | 1 | 500 | 300 | 400 | 1 | 0 | 0 | 0 |

The player's own record has every slot at `-1`, so the player deploys with
exactly this vector.

### Difficulty seed table, `0x100B7850`

Nine rows of five `i16`, seeding slots 0 through 4 only. Slots 5 and 6 are
seeded to `0` and slot 7 to the lance slot index. The row index is the star
index, clamped to the range 1 through 8; row 0 is selected when the star index
is `0`, which is the player's own star.

| Row | Slot 0 | Slot 1 | Slot 2 | Slot 3 | Slot 4 |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 0 | 0 | 0 | 0 | 0 | 0 |
| 1 | 1 | 850 | 1 | 850 | 1 |
| 2 | 2 | 700 | 1 | 700 | 2 |
| 3 | 3 | 650 | 1 | 650 | 2 |
| 4 | 3 | 550 | 1 | 550 | 3 |
| 5 | 4 | 450 | 1 | 450 | 3 |
| 6 | 5 | 350 | 1 | 350 | 4 |
| 7 | 6 | 300 | 1 | 300 | 6 |
| 8 | 5 | 250 | 1 | 250 | 6 |

Two observations about the table's shape, both recorded as **reproduce-as-is**:

- slots 1 and 3 are identical in every row and decrease monotonically from 850
  to 250; slot 2 is the constant `1`; slot 4 rises from 1 to 6;
- slot 0 rises from 1 to 6 and then **steps back to 5** in the last row. Every
  other column continues its progression. Static analysis establishes the
  compiled values but cannot resolve whether the step back was intended, so
  emit the table exactly as tabulated and do not smooth it.

Because the row is fully overwritten by the person's own block a moment later,
this table only reaches the mission through slots the person left negative. Its
practical effect is therefore narrower than its size suggests, and it is
recorded in full because the substitution makes it partially observable rather
than dead.

Confidence: `confirmed` for both tables, the clamp, and the row-0 selection.

### The record around the block, and where the lance stands

Read 2026-09-22 from the same two functions. The builder fills the whole
`GPS\0` record, not only the block, and three of its bytes decide where the
lance stands. Offsets are those of
[BWD actor spawn records](../formats/bwd-actor-spawn.md).

| Field | What the builder writes |
| --- | --- |
| `+0x0C` group | the star index: `0` for the player's lance |
| `+0x0D` anchor | `1` for lance slot 0 only |
| `+0x0E` role | `0` for lance slot 0 of star 0, which selects the player's group; `2` otherwise |
| `+0x20` objective-kind mask | `6` |
| `+0x22` contact flag word | `0x0400` |

This table is complete for the fields that place the actor. The launch writer
passes lance slots `0`, `1` and `2` from one three-entry array and writes them
all as one resource, `userstar.bwd`. Lance slot 0 is the anchor and carries the
player-group role, so **it is the player**, and the original's lance is the
player and at most two wingmen. That agrees with the three `ADDRESSEE` records
in [lancemate voices](lancemate-voices.md). This project's `Launch` carries up
to three wingmen, and **the owner chose to keep three on 2026-09-23**; two is
the classic behaviour if a classic configuration ever offers it.

The file replaces the archive's `userstar`, which is the player's whole group
in 104 of the 108 scenes: one Mech, the anchor, at slot 0. So the wingmen join
the player's group after the player, take slots 1 and 2, and are placed through
the group's own formation from the marker the group is placed at, like any
authored member. See
[group placement and formations](group-placement-and-formations.md). The other
four scenes (`mcc4scn1`, `out3scn1`, `sig2scn1`, `sig4scn1`) author their own
player roster and include no `userstar`, so the file never reaches them: the
player flies the scene's own Mech beside its own allies, and no career Mech or
wingman takes part. This project does the same since 2026-09-23, by the same
test (`campaign::career_lance_reaches` asks the closure for `userstar`); until
then it put the career's Mech and lance into those scenes too.

The same writer also writes the opposing stars of a generated mission, star
indices 1 through 5, as `en%02dstar.bwd`. Those records take no personnel
block. **Corrected 2026-10-19 (the stage 7 difficulty read): their seed row
is not the star index.** The row is a separate argument of the builder
`0x10052540`, and for these stars the launch writer computes it at
`0x100529D9`-`0x10052A54`:

```text
row = [0x100B78C0] - 2           (.data: 8, so row 6)
if MW2DIF[+5] == 0: row += 1     (EASY: a worse row)
if MW2DIF[+5] == 2: row -= 1     (HARD: a better row)
if [0x100B78AC] >= 0: row = [0x100B78AC]    (an override; set to -1 at 0x100556D6)
```

Row 6 is (5, 350, 1, 350, 4), what the installed tree's loose
`en01star.bwd`/`en03star.bwd` carry, so they were written at MEDIUM. The
player's lance goes through the builder with row 0 (`0x10052948`), which the
personnel block then overwrites, so a seed row never survives into a lance
record. Which shell flow hands the writer an opposing list (`0x10053192`,
`0x10054234`) is not settled; this project builds no such flow.

Confidence: `confirmed` for the field values and the file name; the
replacement of the archive's `userstar` by the loose file is inferred from the
shared name and the install tree's own loose `userstar`.

### Crossing the module boundary

The simulation's BWD dispatcher copies the actor-spawn chunk's eight `i16`
values into the runtime actor record at `+0x15C` through `+0x16B`, in an
eight-iteration loop.

Producer and consumer were read independently, in two different modules, and
their offsets agree exactly: eight contiguous `i16` values, in order, with no
reordering, scaling, or unit change at the boundary. That agreement is what
makes the attribute block a **specified interface** rather than an internal
shell detail, and it is why the next discriminator for the individual slot
meanings lives on the simulation side.

Confidence: `confirmed` for the destination offsets and the loop count.

## Mission result: deletion is the only effect

Preferred addresses `0x1001D1D3`, which mutates the career after debriefing, and
`0x1001CCBD`, the roster and inventory cleanup it calls. The cleanup runs two
loops.

```text
// Loop 1: family A
for each owned personnel A entry e with e[+0x2064] == 0:
    find the primary A record whose +0x98C matches e's identity
    if mech_destroyed(that record):
        free the primary A record
        find the primary B counterpart by +0x990 and free it
        free the personnel record

// Loop 2: family B
for each owned personnel B entry e with e[+0x2C] == 1:
    unlink the generated .MEK file named from e[+0x4D]
    if e[+0x5D] == 1:
        free the record
```

Two details deserve emphasis. Loop 1 frees **three** records for one destroyed
Mech — both members of the primary pair and the crew record — so a destroyed
Mech takes its crew with it. Loop 2 performs a file-system side effect
unconditionally for a selected record, and frees the record only if its own
removal flag is set; the unlink and the free are separately gated.

### No personnel field is written by a mission

**Nothing on the mission-result path assigns any personnel field.** There is no
experience award, no skill advancement, no injury value, no wound state, and no
fatigue. The attribute block a person carries after a mission is byte-for-byte
the block they carried before it. The only mission-derived effect on personnel
is deletion.

This is a negative result and it is stated with its boundary. One callee on the
debriefing path, at `0x1001CF7F`, was not decompiled. That single gap is the
entire reason this claim is `probable` and not `confirmed`; every other routine
reachable from `0x1001D1D3` was examined and none of them writes a personnel
field. The discriminator that would settle it is decompiling `0x1001CF7F` and
checking it for writes into either personnel record family.

The consequence for a reimplementation is worth stating plainly, because the
absence is more surprising than a rule would be: personnel in this build do not
improve, do not degrade, and do not get hurt. A campaign layer that adds pilot
progression is adding a feature, not restoring one, and it must sit outside the
Classic compatibility kernel.

Confidence: `probable`, with the named gap above.

### Mech-destroyed predicate

Preferred address `0x1004A391`, evaluated on the **A** record.

```text
destroyed = zeroed(location[0]) or zeroed(location[2])

zeroed(loc) = loc[+0x00] == 0 and loc[+0x08] == 0 and loc[+0x0C] == 0
```

The three fields are internal structure, front armour and rear armour, in the
`0x12`-byte location record documented in
[MechLab, store, bay and repair transactions](campaign-lab-transactions.md).
All three must be **exactly** zero, and either of the two locations alone is
sufficient. A negative value in any of the three does not satisfy the test.

Confidence: `confirmed` for the two location indices, the three fields, the
exact-zero comparison, and the disjunction.

## Salary

Family A is summed at `0x1001B632` and excludes records whose status byte is
`1`. Family B is summed at `0x1001B6A0` with no filter at all. Both totals feed
the periodic expense expression, which multiplies the whole accumulator by the
contract's period multiplier exactly once per contract; the full expression and
its literal `+1` are in
[Mission result ingestion and career settlement](campaign-mission-result.md).

The asymmetry is real: the player's own record is exempt from its own salary,
and family B has no equivalent exemption because it has no status byte. Do not
regularise the two loops.

## Corpus limitation

**No field meaning in this specification rests on measured save bytes.** Every
role above is attributed from a recovered reader or writer in the shell module.
This section states what the single installed save can and cannot corroborate,
because the honest answer is "almost nothing".

The one career save on the reference installation contains:

- **zero** owned personnel A records;
- **zero** owned personnel B records;
- **zero** offered personnel B records;
- **one** offered personnel A record.

The only populated personnel array in the entire corpus is offered family A,
with a single entry. Four of the twelve serialized arrays remain unobserved, as
[Shell career save container](../formats/save-shell-career.md) independently
records.

Absence is a result and is reported as one. It means no distribution, no
cross-record consistency check, and no observed hired record exists for any
personnel claim here. The strides are established from the producer's
serialization code and from exact tiling arithmetic, and the field roles from
consumers; neither is a measurement over records.

The one record present reads: identity `-1`, assignment handle `-1`, status `0`,
salary rate `1000`, attribute block `{2, 300, 500, 500, 3, 0, 4, 4}`. Those
values are consistent with an authored record that has never been hired, which
is what the identity of `-1` independently says. **This is one record and is not
a distribution.** It bounds nothing; it is recorded so that a future reader
comparing against the same file knows what to expect.

The most valuable outstanding corpus check is a second save taken after hiring
at least one person of each family.

## Rejected interpretations

- **Offered personnel are generated with a per-career seed.** Rejected. The
  loader fetches a named archive resource for every offered person and no random
  source is consulted on that path. The per-offer seeds stored in the career
  record govern contract offers, not people.
- **Personnel A and personnel B are a mirrored pair like the primary family.**
  Rejected on six independent grounds, of which the doubled salary charge is the
  observable one.
- **Family B `+0x0020` is an assigned-primary handle.** Rejected. It is the
  record's own identity, and family B carries no assignment field at all. The
  offset agreement with family A is a coincidence of layout.
- **Family A `+0x2064` records where a record came from.** Rejected. It marks
  the player's own character, has exactly one writer, and is used as a lookup
  key.
- **A mission awards experience, injury, or any other personnel state.** Not
  supported. No personnel field is assigned anywhere on the mission-result path,
  subject to the one undecompiled callee named above.
- **Hiring costs money.** Rejected. No balance access exists on any hire or
  release path.
- **The eight attribute slots are seeded from difficulty and blended with the
  person's own values.** Rejected. The person's block overwrites all eight
  seeded values unconditionally; only the negative-substitution pass runs
  afterwards.
- **The default table replaces unset slots.** Rejected. It replaces strictly
  negative slots, and zero is not negative.

## Remaining unknowns

- ~~**The individual meaning of each of the eight attribute slots.**~~
  **Answered, and slot 7's answer is not the one this document expected.** The
  discriminator this entry named — enumerating the reads of the simulation actor
  record at `+0x15C` through `+0x16B` — was run, and all eight slots have
  consumers: the firing decision modulus, the three ranges the transition rules'
  `-4`, `-1` and `-2` sentinels name, the skill byte, a behaviour preset, a pilot
  record, and **the pilot's voice index**. See
  [AI targeting and navigation](ai-targeting-and-navigation.md#the-eight-configuration-slots).

  **Slot 7 is not the lance slot.** The seed below writes the lance slot index
  into it and the person's own block overwrites it unconditionally a moment
  later, so what the simulation reads is always the person's. Its one consumer
  hands it to the lance voice table, and the archive's 32 hireable pilot
  records author 27 distinct values across `0..=30` in it — one per pilot,
  where a lance slot would have spanned `0..2`. This is the strongest thing
  the corpus says about a personnel field, and it is the only one: it comes
  from the authored `PILT` resources rather than from a save. See
  [lancemate voices](lancemate-voices.md).

  The bounds recorded here were the check that the reading is right: this side's
  1–6, 850–250, 1, 850–250, 1–6 are exactly what those consumers want, and the
  ladder's direction — best to worst — falls out of a rising slot 0 being a
  slower shooter and a rising slot 4 being a worse pilot.
- ~~**What family B is in gameplay terms.**~~ **Answered 2026-12-23**: the
  hired aerotech pilots, from the hiring hall to the debrief, in
  [hired aerotech pilots](hired-aerotechs.md).
- Family A `+0x38` and `+0x40`, and family B `+0x28`: written zero by every
  producer with no recovered consumer.
- ~~Whether `0x1001CF7F` writes any personnel field.~~ **Resolved
  2026-09-11**: the routine is 36 bytes that return, and writes nothing.
  The negative is `confirmed`.
- Whether the step back in slot 0 of the last difficulty row was intended.
- ~~Two further list globals, `0x100CD12C` and `0x100CD130`.~~ **Resolved
  2026-09-11**: the starting inventory and the starting Mechs; see
  [the campaign definition format](../formats/campaign-definition.md).

## Reimplementation consequences

- Model personnel A and personnel B as two independent collections with their
  own counts, builders, capacities and grammars. Never pair them.
- Load offered personnel from authored resources. Do not write a generator;
  there is nothing to reproduce, and a generator would replace authored content
  with invented content.
- Replace the whole offered half when a campaign definition loads, rather than
  merging or ageing offers.
- Allocate identities from one shared counter across primary pairs and both
  personnel families, and never assume a family's identities are dense.
- Resolve the family A assignment field as an identity against primary `+0x990`,
  never as an array index.
- Decode the family B attribute block as a byte stream; it starts on an odd
  offset.
- Treat `+0x2064` as the player marker, and look the player's record up by it
  rather than by list position.
- Keep hiring and releasing free of any balance effect, and charge personnel
  only through the periodic salary sum.
- Reproduce the deploy order exactly: seed, overwrite all eight, then substitute
  strictly negative slots from the default table.
- Emit both constant tables verbatim, including the last difficulty row.
- Reject all three authored-resource hazards rather than reproducing them: an
  unvalidated record size, an unbounded description copy, and a description with
  no record.
- Do not add pilot progression, injury, or fatigue to Classic mode. Their
  absence is a recovered property of this build, not a missing feature.
- Retain the untouched byte at family A `+0x2065` verbatim rather than assuming
  zero.

## Reader boundary

A bounds-checked, read-only reader lives in
`crates/mercs-formats/src/personnel.rs`. There is **no writer**, by design.

It covers the authored `0x5C` record, the `DSSR` description chunk, and an
attributed view over each serialized personnel record family. The attributed
views are deliberately a separate layer from the neutral container decoding in
`crates/mercs-formats/src/save.rs`: the container reader keeps its neutral
names, and the roles proved by a consumer live here, next to the evidence for
them.

The reader:

- walks the chunk stream with checked arithmetic and rejects a size with the
  sign bit set, a size below the chunk header, or a chunk that runs past the
  resource;
- reads a record at the fixed `0x5C` extent and resumes the walk there,
  refusing only a declared size below the extent (changed 2026-09-11; the
  earlier rule of validating the size against the extent refused every
  shipped resource, since each declares a size covering its description);
- rejects a description chunk that would write past the `0x2000` destination,
  accepting `0x1FFF` as the largest that fits;
- bounds the description body at the chunk boundary, so the original's
  seven-byte over-read is not reproduced;
- rejects a description chunk that precedes any record, and rejects a second
  description for one record rather than silently discarding the first as the
  original does;
- exposes the attribute block as a typed value and the negative-substitution
  rule as a pure function over a stored block and a caller-supplied default
  table;
- exposes the salary rate, the status byte both raw and decoded, the family B
  toggle and removal flag, and retains the fields with no recovered consumer;
- retains unrecognised chunks rather than dropping them;
- exposes authored names, biographies and catalog keys **only as bounded byte
  ranges** into the caller's own slice, with no decoding and no accessor that
  would encourage printing them.

Twenty-six synthetic tests cover a record with its description, both record
tags, an empty resource, an unrecognised chunk, a declared size below and above
the fixed extent, a description larger than the destination, a description
exactly the size of the destination, the largest accepted description, a
description running past the resource, a description before any record, a
duplicate description, the bounded body extent, a truncated chunk header, a size
below the header, a size with the sign bit set, all-negative, all-zero and
mixed-sign attribute blocks, a caller-supplied default table, both attributed
views, the player record and its salary exemption, an unrecognised status byte,
the unaligned family B block against an aligned overlay, and a record of the
wrong length. No test depends on an original file.

## Related specifications

- [MechLab, store, bay and repair transactions](campaign-lab-transactions.md)
- [Mission result ingestion and career settlement](campaign-mission-result.md)
- [Campaign contract progression](campaign-contract-progression.md)
- [Campaign career state record](campaign-career-state.md)
- [Shell career save container](../formats/save-shell-career.md)
- [MEK chassis configuration resources](../formats/mek.md)
