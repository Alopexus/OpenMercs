# BWD containers and MTBL mission tables

Status: **container framing and complete fixed record layout confirmed; the
four sound-selection fields are confirmed and named, and the previous reading of
them as unconsumed metadata beside a presentation token is withdrawn; the
objective key field keeps its established meaning**

This specification is based on static analysis of `mercsw.dll` SHA-256
`0E3D7CCCB004EB7DC9FF8F6E9935AE1A9A71DEE3A69E52DBFD1CF42543662376`
and a read-only scan of `MW2.PRJ` SHA-256
`1F4410C0B80F5AB62BFF64F1919B44E9123D8822365C4E77FD0D10A7FA178985`.
No original records are stored in the repository.

## Corpus result

The PRJ `BWD` group contains 2,569 indexed resources. One is not a BWD
container. Of the remaining resources, 108 contain mission tables:

- 533 `MTBL` chunks;
- 3,231 fixed-size objective records;
- 15 objective kind values present in the corpus;
- scenario families including the campaign, training missions, and all four
  random-mission-generator scenario sizes.

Every parsed `MTBL` obeys the header and record grammar below.

## BWD framing

A BWD file or PRJ resource begins with:

| Offset | Type | Meaning |
|---:|---|---|
| `+0x00` | `char[4]` | `BWD\0` |
| `+0x04` | `u32` | declared complete BWD size |
| `+0x08` | `u32` | largest complete chunk size in this resource |

Chunks begin at `+0x0C`. Each chunk contains a four-byte tag and a `u32` size.
Unlike PRJ chunks, this size includes the eight-byte chunk header. Chunks are
therefore advanced with `next = current + size`. The legacy walk uses `+0x08` as
a per-chunk upper bound; the complete acceptance rules and the safer divergences
adopted here are in
[BWD world construction and resource dependencies](bwd-world-construction.md).

## MTBL header

An `MTBL` chunk has a 0x26-byte header followed by 0x97-byte records:

| Offset | Type | Meaning |
|---:|---|---|
| `+0x00` | `char[4]` | `MTBL` |
| `+0x04` | `u32` | complete chunk size, including header |
| `+0x08` | `i32` | group index |
| `+0x0C` | `i32` | group deadline in mission seconds; `-1` disables it |
| `+0x10` | `i16` | group-success sound identifier; `-1` means none; not read by the loader |
| `+0x12` | `char[9]` | group-success sound name, resolved in the `SNDS` group |
| `+0x1B` | `i16` | group-failure sound identifier; `-1` means none; not read by the loader |
| `+0x1D` | `char[9]` | group-failure sound name, resolved in the `SNDS` group |

The record count is exactly:

```text
(chunk_size - 0x26) / 0x97
```

The subtraction must be guarded against underflow: a chunk whose size is below
0x26 is malformed and must be rejected rather than wrapped or truncated to zero.

The legacy runtime allocates 16 groups and 48 live objective slots per group.
Those are compatibility limits, not requirements imposed by the safe parser.

## Objective record

| Offset | Type | Meaning |
|---:|---|---|
| `+0x00` | `u32` | objective kind/order mask |
| `+0x04` | `u8` | visibility: `H` hidden, `V` visible |
| `+0x05` | `u8` | unknown; zero throughout the corpus |
| `+0x06` | `u8` | dependency mode: zero means any, one means all |
| `+0x07` | `u8[3]` | unknown; zero throughout the corpus |
| `+0x0A` | dependency[8] | prerequisite expression |
| `+0x2A` | `i32` | objective deadline in mission seconds; `-1` disables it |
| `+0x2E` | `u8` | **result kind**: copied to the mission result's objective `+0x04`, which settlement pays by; see below |
| `+0x2F` | `u8` | requirement: `M`, `O`, or `N` |
| `+0x30` | `u8` | actor assignment limit; zero uses all available actors |
| `+0x31` | `u8` | assignment mode, 0, 1 or 2: the order flags both AI order paths give an actor (`0x1000BD7E`: 1 → `0x2`, 2 → `0x1`), either of which switches its reactive search off; see [AI transition rules](../behavior/ai-transition-rules.md), *The record change* |
| `+0x32` | `i16` | objective-success sound identifier; `-1` means none; not read by the loader |
| `+0x34` | `char[9]` | objective-success sound name, resolved in the `SNDS` group |
| `+0x3D` | `i16` | objective-failure sound identifier; `-1` means none; not read by the loader |
| `+0x3F` | `char[9]` | objective-failure sound name, resolved in the `SNDS` group |
| `+0x48` | `i16` | key metadata, not consumed by the recovered loader |
| `+0x4A` | `char[9]` | symbolic objective/target-set key |
| `+0x53` | `i16` | target group for control objectives; `-1` when absent |
| `+0x55` | `i16` | target record for control objectives; `-1` when absent |
| `+0x57` | `char[64]` | display description |

The four name-and-identifier pairs at `+0x32`, `+0x3D` and in the header select
audio, not display text. That reading replaces an earlier one and is specified
in full in [Mission tables select sounds](#mission-tables-select-sounds) below.
The pair at `+0x48`/`+0x4A` is a different field family and is unchanged; see
[Symbolic target binding](#symbolic-target-binding).

**`+0x2E` is the objective's kind as the mission result reports it** (settled
2026-09-23). The [mission result](../behavior/campaign-mission-result.md)
specification gives it as serialized `+0x54`. That offset counts from the chunk
payload, `0x26` bytes ahead of the first record, and so does its `'M'` marker at
`+0x55`, which is this table's `+0x2F`. Two measurements settle it:

| Measurement | Value |
| --- | --- |
| records in the archive | 3,231 |
| `+0x2E` values | 0 × 2,874; 1 × 227; 2 × 68; 4 × 4; 8 × 58 |
| records matching an objective of the installed result file, `mw2msn.cfg` | 98 |
| of those, `+0x2E` equal to the kind the original wrote | **98** |

The value set is exactly the five kinds settlement handles. This project read
the high byte of `+0x53` for one release, which is 255 or 0 on every record, so
no campaign objective paid its rate until the correction.

`M` is the mandatory class used when aggregating group success and failure.
`O` and `N` are both non-mandatory in that path; their authored distinction is
preserved as optional and neither rather than collapsed.

## Mission tables select sounds

**This corrects an earlier reading in this document**, which described the four
`i16` fields as "metadata, not consumed by the recovered loader" and the four
`char[9]` fields beside them as presentation tokens hashed by the
completion-notification path. Both halves are withdrawn. The `char[9]` fields
name `SNDS` resources, and what the completion path enqueues is a sound request.

The correction matters beyond this document. The project previously recorded
that a mission's dependency closure never names a sound, and treated that as a
qualification on an entire phase gate. **It is refuted.** Every mission table in
the archive names two sounds in its header, and 737 further sound fields are
populated across its objective records.

### The corpus

| Location | `i16` | Role | Records or chunks carrying a name | Identifier agrees with the name's `SYMB` id | Disagreements | Sentinel, `i16 == -1` |
| --- | --- | --- | ---: | ---: | ---: | ---: |
| header `+0x10` / `+0x12` | success | group | 533 of 533 | 533 | **0** | 0 |
| header `+0x1B` / `+0x1D` | failure | group | 533 of 533 | 533 | **0** | 0 |
| record `+0x32` / `+0x34` | success | objective | 648 | 648 | **0** | 2,583 |
| record `+0x3D` / `+0x3F` | failure | objective | 89 | 89 | **0** | 3,142 |

This table is **complete** for the archive: 533 `MTBL` chunks and 3,231
objective records across the 108 mission-bearing resources, every field of every
one of them examined. The two record rows account for all 3,231 records each
(648 + 2,583 and 89 + 3,142).

The totals are **1,803 name-to-identifier agreements and zero disagreements**.
Evidence type `static`, confidence `confirmed`.

### The discriminator

A name that happens to match a symbol is not proof on its own, so the same test
was run against the structurally identical pair at `+0x48`/`+0x4A` — same `i16`
followed by the same `char[9]`, eleven bytes further into the same record.

| Field pair | Records examined | Name matches a `SNDS` symbol |
| --- | ---: | ---: |
| `+0x32` / `+0x34` | 3,231 | 648 |
| `+0x3D` / `+0x3F` | 3,231 | 89 |
| `+0x48` / `+0x4A` | 3,231 | **0** |

This table is **complete**: all three pairs were tested against the same symbol
table over the same 3,231 records.

This is what separates the two field families, and it is why the sound reading
is safe to adopt while `+0x4A` keeps its established meaning. `+0x4A` binds
world objects, matches against the object-loading path's symbolic key, and has
nothing to do with audio. A shared record shape does not imply a shared
namespace.

### The name is live and the identifier is dead

The mission-table materialiser makes four calls to the archive name resolver,
passing archive group index 10 — the `SNDS` group — and a pointer to the stored
**name** at each of `+0x12`, `+0x1D`, `+0x34` and `+0x3F`. The co-stored `i16` is
never read on that path. Resolution is case-insensitive, which matters because
the archive stores these names in lower case against upper-case symbol entries.

**This is the reverse of the `ASND` convention.** There the stored identifier is
what runs and the name is redundant; here the name is what runs and the stored
identifier is redundant. Two chunk families in the same container, both storing
both fields, resolving in opposite directions. See
[BWD audio selection records](bwd-audio-records.md), which specifies the
inversion from the other side.

The consequence was once stated as bounded, and it is not. Because agreement is
1,803 of 1,803, a reader that trusts the identifier reproduces the original on
every record **whose sound is in the archive** — and silently loses every record
whose sound is a loose file, which is all 37 of the training instructor's. See
[The sentinel, and the gate that was wrong](#the-sentinel-and-the-gate-that-was-wrong--corrected-2026-09-12).
Resolve by name, against both namespaces.

### The sentinel, and the gate that was wrong — **corrected 2026-09-12**

`i16 == -1` means no sound **in the archive**: 2,583 objective records carry the
sentinel in the success slot and 3,142 in the failure slot.

This section used to say that many of those slots still hold a leftover token
beside them, and that **a reader must gate on the identifier and not resolve the
token**, or it would attach sounds to objectives that select none. That
instruction is **withdrawn**, and the third campaign flight is what withdrew it.

A sentinel does not mean *no sound*. It means *no sound in this container*. The
archive is not the whole `SNDS` namespace: the module also scans a directory
called `keating` beside the executable for `*.sfl` and registers every file it
finds under its own stem, and an objective's name resolves against that registry
as readily as against a symbol. The shipped installation holds 46 such files,
and 37 of them are named by mission tables — the whole spoken part of the four
training contracts, nine lines in `tra1scn1` alone, every one of them sitting
against a sentinel identifier.

So the rule is the plain one the resolver already implies: **resolve the name,
in both namespaces, and take `-1` only when neither holds it.** Gating on the
identifier silences exactly the lines the archive does not carry, which is
audible — the owner flew the training contract and reported the computer's own
`gene*` lines playing normally while the instructor said nothing, which is that
split precisely.

The corpus below is unchanged and is the archive's half of the count.

### The loose directory, `0x10043284`

```text
sprintf(dir, "%s\\*.sfl", "keating"); FindFirstFileA(dir, &find)
  -> on failure, the CD letter from 0x1004F180 and "%c:\\%s\\*.sfl"
for each match: 0x100431A0(name, create = 1)     /* the name table */
then the directory is kept for later opens
```

`0x100431A0` is a 101-bucket hash chain over the names, folded with `or 0x20`
and compared with `stricmp`, capped at 200 entries. `0x100433D2(name)` appends
`.sfl`, looks the stem up with `create = 0`, and opens `<dir>\<name>.sfl`
through the middleware, returning the handle.

The objective announcer `0x10040FBE(group, record, mode)` is what calls it:
mode 5 takes the success identifier at `record + 0x81` and the success name at
`record + 0x89`, mode 6 the failure pair at `+0x85` and `+0x99`, and it hands
the committer `0x10010B21` **the archive identifier, the words and the loose
handle together**. A line therefore has two places it can come from and the
committer plays whichever resolved. The words are the objective's authored
description run through `"%s successful"` or `"%s failed"` — which is where the
*Mission successful* on the message bar comes from.

Built as `mercs_assets::loose_sounds`, which gives each loose file a synthetic
`SNDS` identifier above the archive's range so that one kind of value reaches
the policy table, the runtime's spoken lines and the client's voice channel. A
loose identifier is outside the policy array's `0x4B0` window and so reads as
undescribed — default priority, no concurrency limit — which is what the
original gives it too, its descriptor table being keyed by archive identifier.
`crates/mercs-app/tests/integration/mission_instruction.rs` carries the census.

### Where the resolved identifiers go

**Built 2026-09-11 and corrected 2026-09-12**: the assembler carries each
table's header pair and each record's pair onto the runtime and the runtime
speaks the objective's or the group's sound on the voice channel when the
evaluator completes it. The first build gated on the identifier as this
section used to ask; it now resolves the **name**, against the archive's
`SNDS` symbols first and the loose `keating` directory second. Over the
whole archive that is 737 archive sounds and 37 loose ones across 3,231
objective records, the loose ones all in the four training scenes.

On completion the runtime reads the resolved identifier back out of the fields
the materialiser wrote and enqueues a playback request. Group-level success and
failure identifiers are held in two runtime globals; the per-objective pair is
held in the runtime objective record. The queue those requests enter is
specified in
the audio middleware interface.

## Dependencies

Each dependency is four bytes:

| Offset | Type | Meaning |
|---:|---|---|
| `+0` | `u8` | relation code |
| `+1` | `u8` | referenced record index |
| `+2` | `u8` | referenced group index |
| `+3` | `u8` | unknown; zero in the corpus |

Relation codes are:

| Code | Becomes true when the referenced objective is |
|---|---|
| `C` | complete, whether successful or failed |
| `S` | successful |
| `F` | failed |
| `I` or `0xFF` | unused/terminating entry |

The runtime expands each dependency to three 32-bit values. Evaluation stops
at the first unused entry. Mode zero activates when any dependency is true;
mode one requires all listed dependencies. Kind `0x10` bypasses dependency
evaluation and is used as the first bootstrap record in every observed group.

## Symbolic target binding

The BWD object-loading path submits a symbolic key, a compatible objective-kind
mask, and a 16-bit object handle. Function `0x1004045B` matches that key against
record `+0x4A`, marks the record ready for target collection, and appends the
handle. A live objective can hold up to 40 such handles.

This is why authored descriptions and engine target names are separate fields:
`+0x4A` binds world objects; `+0x57` is shown to the player. The objective
predicate then interprets each handle by its target family.

The complete producer-side record offsets, resource-name keying rule, mask
normalization, handle construction, and archive correlation are documented in
[BWD objective target registration](bwd-objective-targets.md).

## Objective kinds

The names below describe recovered runtime operations. They are not claimed to
be the original editor's labels.

| Mask | Corpus count | Confirmed operation |
|---:|---:|---|
| `0x000001` | 0 | same target-status predicate family as `0x2` |
| `0x000002` | 907 | all bound targets pass the destruction/status test |
| `0x000004` | 158 | preserve/protect bound targets; deadline and destruction select success/failure |
| `0x000008` | 52 | all bound targets have been discovered by the group |
| `0x000010` | 533 | bootstrap record; dependency expression is always eligible |
| `0x000020` | 0 | group-wide discovery variant supported by the runtime |
| `0x000100` | 483 | the group's formation anchor (its leader; the player's own Mech for his group) reaches every bound target's proximity radius; see [mission objective predicates](../behavior/mission-objective-predicates.md) |
| `0x000200` | 219 | timed order: **expiry is success** |
| `0x000400` | 190 | timed order: **expiry is success** |
| `0x000800` | 48 | timed order: **expiry is success** |
| `0x001000` | 8 | actor-position effect/order; the evaluator has no arm, so it takes the default |
| `0x002000` | 187 | actors remain outside bound-target proximity; used by leave-area orders |
| `0x010000` | 34 | mark a target group successful |
| `0x020000` | 126 | mark a target group failed |
| `0x040000` | 56 | toggle a target objective's visibility |
| `0x080000` | 84 | mark a target objective failed |
| `0x100000` | 146 | mark a target objective successful |
| `0x200000` | 0 | reset a target group |
| `0x400000` | 0 | reset a target objective |

### How each kind actually resolves

The kinds above are what an objective *is*. How one reaches a terminal status is a
separate question, and the evaluator answers it with a switch on the kind mask plus
two flags computed before it:

| Flag | Meaning |
| --- | --- |
| the target flag | the per-target predicate's combined answer, **initialised true** |
| the expiry flag | `deadline < now - started`, false when either is negative |

The objective's start second is stamped the first time it is evaluated and is
`-1` before that, which is what makes the expiry flag meaningful only after
activation.

Four groups of kinds follow, and the last two matter most.

- **Target-driven kinds** — `0x0002`, `0x0008`, `0x0020`, `0x0100`, `0x2000` — clear
  the target flag when their predicate fails, and the tail turns it into success.
  Which predicate each asks, and how each combines its per-target answers, is in
  [mission objective predicates](../behavior/mission-objective-predicates.md).
  Note there that `0x0100` requires **all** its bound targets and that `0x2000`
  succeeds by being **outside** all of its; both correct earlier readings.
- **The protect kind, `0x0004`**, has its own arm, because expiry and destruction
  select success and failure in the combination this specification records
  elsewhere. It is the only kind that writes a failed status without a deadline.
- **Four kinds share one arm and complete on the clock alone**: `0x0000`, `0x0200`,
  `0x0400` and `0x0800`. When the expiry flag is set they succeed. They ask nothing
  of any bound target, so no world state moves them. The arm has exactly one thing
  that blocks it: while the group's **formation anchor** carries destruction bit
  `0x02` and a module-scope flag is set, it returns without completing.
- **The seven control bits have seven arms, and each completes its own record.**
  A control objective performs its operation and marks itself successful in the
  same step; its dependency expression is its trigger and applying is its
  completion. An arm whose guard fails — an out-of-range reference, or a target
  objective already at `5` or `6` for the two arms that set an objective's status
  — leaves the record **active** to be retried, rather than failing it. The arms
  and their guards are tabulated in
  [mission objective predicates](../behavior/mission-objective-predicates.md).

**And the default matters more than any arm.** The switch has **no arm for
`0x0010`**, the bootstrap, or for `0x1000`. Those fall through to the tail, where
the target flag — still `true`, because no arm ran a per-target loop — completes
them with **success on their first evaluation**. That is how every mission's
dependency chain starts: the bootstrap record each group carries as its first
objective succeeds immediately, and everything that depends on it activates.

A reimplementation that treats an unhandled kind as "stays pending" therefore
deadlocks every mission in the archive, because 533 groups begin with a bootstrap.
The default is the rule, not a fallback.

**And a reimplementation that leaves a control record pending cannot finish a
mission either**, for the same shape of reason: 446 shipped control records are
the scripting that turns one objective's completion into another's, and the
player's star in a shipped mission can hold mandatory records that *only* a
control can complete.

The per-objective deadline uses a strict `elapsed > deadline` comparison, while
the group deadline uses `elapsed >= deadline`. See
[Mission and objective timing](../behavior/mission-objective-timing.md).

### The counts above are reproduced, and two properties fall out of them

`crates/mercs-assets/tests/integration/corpus_mission.rs` walks all 533 tables in 108 scenes
through an independently written reader and reproduces **every** count in the
table above exactly. Two things follow that this specification does not state:

- The counts sum to **3,231**, which is also the total record count, so **every
  record sets exactly one** of these bits.
- The 533 bootstrap records are **one per table**, and no group lacks one.

Four structural properties the runtime relies on also hold across the whole
corpus: no dangling dependency reference, no dangling control target, and no
star that has neither a mandatory objective nor a deadline — that last being the
only two ways a star can reach a terminal state on its own.

**Two control records name no target.** `MCC6SCN1` record 4 and `SIG1SCN1`
record 17 carry the `-1` absent sentinel in both target fields while setting a
control bit, so they are control records that perform no control. The sentinel
is authored rather than corrupt, so these are recorded as authored no-ops rather
than as reader failures.

## AI assignment fields

The active record's kind mask drives the AI profile selection documented in
[AI transition rules](../behavior/ai-transition-rules.md). Field `+0x30` limits
how many available actors receive an assignment. Zero substitutes the complete
available count. Field `+0x31` is transformed as follows before being merged
into actor order flags:

```text
serialized 1 -> runtime flag 2
serialized 2 -> runtime flag 1
other        -> runtime flag 0
```

Either low runtime bit reserves the actor from several assignment/target-query
paths. Runtime bit `1` additionally suppresses one autonomous target-acquisition
path; runtime bit `2` does not suppress that path. Their original editor labels
remain unresolved. See
[BWD objective target registration](bwd-objective-targets.md).

## Reimplementation

`mercs-formats::bwd` parses the outer chunk stream and
`mercs-formats::mtbl` parses mission tables without relying on packed host
structs. The research CLI can inspect a loose scenario, a named PRJ resource,
or the full local corpus:

```powershell
mercs-tool bwd-mtbl-info <file.bwd>
mercs-tool prj-bwd-mtbl-info <file.prj> <bwd-symbol>
mercs-tool prj-mtbl-corpus-info <file.prj>
```

The reader already keeps both halves of each of the four sound fields, so no
layout change follows from this revision. Its neutral field names predate the
reading above and now understate what they hold — one is called a token and the
other metadata, when they are a resource name and a resource identifier. That is
a naming correction for the crate owner, not a format change.

A dependency report built on this reader must resolve by name, gate on the `-1`
identifier, and compare names case-insensitively; the reasons for all three are
above.

## Related specifications

- [BWD audio selection records](bwd-audio-records.md)
- [BWD objective target registration](bwd-objective-targets.md)
- [Mission objective predicates](../behavior/mission-objective-predicates.md)
- [BWD world construction and resource dependencies](bwd-world-construction.md)
- [Mission and objective timing](../behavior/mission-objective-timing.md)
- [SNDS audio resources](snds.md)
- Audio middleware interface
