# BWD objective target registration

Status: **producer records, symbolic-key source, mask expansion, and handle
families confirmed; `NAVO` is now measured at zero shipped chunks, so every
navigation registration comes from `NAVP`**

This specification is based on static analysis of `mercsw.dll` SHA-256
`0E3D7CCCB004EB7DC9FF8F6E9935AE1A9A71DEE3A69E52DBFD1CF42543662376`
and a read-only scan of `MW2.PRJ` SHA-256
`1F4410C0B80F5AB62BFF64F1919B44E9123D8822365C4E77FD0D10A7FA178985`.
No original records or decompiler output are stored in the repository.

## Registration contract

The BWD dispatcher has exactly four call sites for the objective-target
registrar. Each submits:

```text
(symbolic key, normalized objective-kind mask, 16-bit runtime handle)
```

The registrar compares the key case-insensitively with MTBL record `+0x4A`,
requires a nonzero intersection between the two kind masks, and appends the
handle to that live objective. The legacy limits are 40 handles per objective,
48 objectives per group, and 16 groups.

The symbolic key normally comes from the enclosing BWD resource name. It is
not repeated in every object record. For example, an MTBL key such as
`mis8are1` binds eligible records loaded while dispatching the BWD resource of
that name. This also explains why include filenames and objective keys share
the same namespace.

After an `MTBL` chunk is encountered in the same BWD stream, the dispatcher
changes the current key to the reserved string `$`. Registration records later
in that stream therefore bind `$`, not the enclosing resource name. Recursive
includes establish their own enclosing-resource key.

## Activation is what makes an objective bindable

The registrar does not consider every objective. It requires the objective's
runtime **state byte to be `7`**, and the mission-group materialiser writes `0`
there, so something must raise it first. That something is an **activation by
symbolic key**, and it has exactly two call sites — both inside the BWD
dispatcher. This list is complete for the module.

| Site | Key it activates |
| --- | --- |
| the dispatcher's prologue, once per resource entry | the enclosing resource's name |
| immediately after an `MTBL` chunk in the same stream | the reserved `$` |

Activation walks every mission group that has a loaded table and every objective
inside that group's count, and for each objective whose state is `0`, `1` or `7`
and whose authored key at `+0x4A` matches case-insensitively, it sets the state to
`7`. Including `7` in the accepted set makes re-activation idempotent rather than
an error.

Two consequences a reimplementation has to keep.

- **The two calls are the same two events that set the current key**, and they
  happen *before* any registration record in the stream is dispatched. Activation
  and key selection are one step seen twice, not two mechanisms.
- **Activation returns a bitmask** — the objective index in the low half and the
  group index in the high half — and the dispatcher **short-circuits every
  registrar call site on it being nonzero.** A resource whose name activates
  nothing therefore registers nothing at all, and no key comparison is even
  attempted for its records. Mirroring only the registrar's own key test would
  bind targets the original never bound, for any record whose key happened to
  match an objective activated by some *other* resource in the closure.

The state vocabulary itself is wider than this path needs: dependency evaluation
distinguishes `5` and `6` as the two terminal outcomes. Only the activatable set
and `7` are claimed here.

## What each kind asks, and how the answers combine

A bound handle is only half of an objective. The other half is the question that
objective's kind asks of it, and how the per-target answers combine into one
verdict. The two are separate rules and they pair as follows. **This table is
complete over the kinds that bind targets**; a kind absent from it binds none, and
the control records are the ones that do.

| Kind | Question asked of each target | Combination |
| --- | --- | --- |
| target status | is it destroyed? | all must pass |
| all targets pass | is it destroyed? | all must pass |
| targets discovered | has it been identified? | all must pass |
| group discovery | has it been identified? | all must pass |
| reach target | is an observer inside its radius? | **any** one passing satisfies |
| protect targets | is it destroyed? | any one passing **violates** |
| leave area | is an observer inside its radius? | any one passing **violates** |

Three things this table says that are easy to get wrong.

- **Protect asks the destruction question.** There is no "is it safe" test
  anywhere. A protected target dying is the only news the predicate can report,
  and success comes from surviving the deadline — which is why the protect kind
  inverts the deadline rather than having its own success path.
- **Reach and leave-area ask the same question** and combine the answer in
  opposite directions. One predicate, two verdicts.
- **The quantifiers are not interchangeable with the questions.** A mask can carry
  more than one kind bit, so both lookups must resolve the same kind first or an
  objective gets one kind's question and another's combination. This project's two
  lookups test the bits in the same order for that reason, and a test pins it.

~~An objective that bound nothing stays pending rather than completing.~~
**Corrected 2026-10-22 (wave 5's G13)**: both builds complete it. The
evaluator's target flag starts at 1 and each arm loops over the bound count
`+0xEE`, which the loader zeroes and only the registrar raises; with nothing
bound no loop runs, so the record succeeds on its first evaluation, and a
protect, whose "every target destroyed" flag also starts at 1, fails (16-bit
`0x1004154A`, 8-bit `0x1002F230`; see
[mission-objective-predicates.md](../behavior/mission-objective-predicates.md)).
This project kept such a record pending from 2026-08-16 on the reading that a
binding that failed should not look like a mission that works. Shipped data
authors 36 such records in 18 campaign scenes, and two of them, spa3scn1's
`spa3ens2` and bet3scn1's `bet3ens3`, name resources the scene includes
that hold only `REV` and `DTBL` (no spawn, so nothing registers under
them), and held those missions' ends. `mercs_sim::unbound_targets`, `RULE`
version 61 (a placeholder), answers them as both builds but for a protect,
which waits as one with nothing lost, and binds mcc7scn1's records keyed
`mcc7are1` (a copy of the camp the 16-bit scene never includes) to the
three barracks of `mcc4are1`, the copy it places, as the 8-bit archive
binds them; [ADR 0084](../decisions/0084-a-record-that-bound-nothing-is-answered-spa3-and-bet3-end.md).

**Two bindings corrected at the owner's word** (wave 5's G14, both
presets, `unbound_targets::CORRECTIONS`, `MERCS_BINDING_CORRECTIONS=authored`
the control; [ADR 0088](../decisions/0088-every-record-deciding-at-its-first-evaluation-and-mcc7s-barracks-shown-when-they-fail.md)).
**The registrar's mask test can leave an authored intent unbound**: dom1scn1's
Leader (`dom1ens6`) spawns with the registration mask `0x6`, as every enemy
of dom1 does in both builds' archives, so its hidden discover (record 18,
`0x8`) binds nothing and both builds succeed it at once, its success line
`gene023S` committed as the mission opens; it is bound to the Leader whatever
the mask, and succeeds when he is inspected. **And a binding can be too
broad**: the 16-bit archive authors all 32 of `mcc4are1`'s buildings
protect, so mcc4scn1's "Do not destroy POW Barracks" (records 3 and 15)
binds the whole camp; the 8-bit archive authors three, the barracks, and
binds those; the two records are narrowed to them.

The observer set for a proximity question is "the player **or a group actor**", so
a single position is the wrong shape: an objective can be reached by a lance member
the player never went near. The comparison is on the **horizontal** distance,
consistent with the AI's own distance, so a marker cannot be reached by flying over
it — and a jumping Mech has not left an area.

## Registering records

Offsets below are relative to the start of the complete chunk, including its
eight-byte tag/size header.

This table is complete: the dispatcher has exactly four registrar call sites and
each row is one of them. It is **not** a table of live producers — see the
`NAVO` note below.

| Chunk | Mask field | Runtime handle | Recovered role | Shipped chunks |
|---|---:|---:|---|---:|
| `GT\0\0` | `u16 +0x1A` | `0x0400 \| slot` | static game/world object | 1,826 |
| `NAVP` | `u16 +0x22` | `0x0100 \| slot` | coordinate/radius navigation point | 966 |
| `NAVO` | `u16 +0x0E` | `0x0100 \| slot` | navigation point attached to an object | **0** |
| `GPS\0` | `u16 +0x20` | `0x0200 \| actor_id` | actor/unit created by the enclosing record | 469 |

`GT` slots come from the game-thing allocator, which rejects allocations after
slot `0xFD`. `NAVP` and `NAVO` share a 128-entry navigation table. Actor handles
use the actor's low-byte runtime identifier. Exact slot values consequently
depend on include and creation order; a format parser can recover the family
but must not invent the final handle before mission instantiation.

### `NAVO` has zero shipped chunks

An earlier revision listed `NAVP` and `NAVO` side by side, which implied both
were live producers. They are not. A full scan of the `BWD` group of the archive
finds **zero** `NAVO` chunks, so **all 966 navigation registrations come from
`NAVP`**. The `NAVO` handler exists in the module and its registration path is
recovered, but it has never run on shipped data.

That matters beyond bookkeeping, because the `NAVO` handler leaves two marker
fields uninitialised that `NAVP` writes. A reimplementation must not treat the
handler as validated by the corpus, and must not copy its omissions; see
[BWD navigation markers](bwd-navigation-markers.md).

## Objective-kind mask expansion

The authored `u16` is widened and normalized before registration:

```text
if mask & 0x0730 != 0: mask |= 0x0730
if mask & 0x0003 != 0: mask |= 0x0003
```

The first rule makes the related discovery/proximity/order family mutually
compatible. The second pairs target-status kinds `0x1` and `0x2`. Other bits,
including protect `0x4`, discover `0x8`, and leave-area `0x2000`, remain
independent unless they were authored alongside a family bit.

Examples. **This table is an illustrative subset**, not an enumeration of
authored values; the rule above is the specification.

| Authored | Registered |
|---:|---:|
| `0x0002` | `0x0003` |
| `0x0006` | `0x0007` |
| `0x0100` | `0x0730` |
| `0x0102` | `0x0733` |
| `0x2000` | `0x2000` |

## Archive correlation

Scanning all 2,569 BWD symbols in the local PRJ found 3,261 registrations. This
table is complete: the three families sum to the 3,261 total with no residue.

| Handle family | Records |
|---|---:|
| static object | 1,826 |
| navigation | 966 |
| actor | 469 |

Every one of the 966 navigation records is a `NAVP`.

Of 3,231 MTBL records, 2,640 have a nonempty, non-`Null` key. Within the PRJ
alone, 2,249 keys resolve to a BWD symbol that registers targets and 2,222 pass
the exact normalized-mask intersection. The remaining ordinary target keys are
consistent with loose installed BWDs and dynamically supplied random-mission
resources. A small incompatible set consists mainly of control records that
reuse a resource-shaped name without collecting that resource's objects.

These figures count PRJ symbols rather than deduplicated payloads because an
alias changes the enclosing symbolic key and is therefore behaviorally
meaningful.

## Adjacent MTBL fields

MTBL `+0x2E` is copied to live objective byte `+0x01`. In this executable the
destination has one direct reference: the materializing write itself. The
corpus uses values `0`, `1`, `2`, `4`, and `8`, but they occur across multiple
objective kinds and do not justify a behavioral name. Preserve the byte for
compatibility; treat it as inert unless runtime instrumentation demonstrates an
indirect consumer.

Assignment mode `+0x31` has a narrower recovered effect. Serialized `1` becomes
runtime actor-order bit `0x2`; serialized `2` becomes bit `0x1`. Either low bit
makes an actor unavailable to several new-assignment and target-query paths.
Bit `0x1` additionally suppresses the autonomous target-acquisition path at
`0x10008A55`, while bit `0x2` does not suppress that particular path. These are
reservation/retarget-policy flags, not objective-kind values; semantic editor
labels remain unknown.

## Every figure above is reproduced, and the handle limit is reached

`crates/mercs-assets/tests/integration/corpus_mission.rs` walks the archive through an
independently written binder and reproduces **all four** published figures
exactly: the three family counts summing to 3,261 with no residue, and the join
at 2,640 keyed records, 2,249 resolving to a registering symbol, and 2,222 also
passing the normalized-mask intersection.

Each figure isolates a different step — the key rule, the symbol lookup, the
mask intersection — so a binder that got one right and another wrong still
fails. That is why all four are asserted rather than only the last.

**The forty-handle limit is reached six times in shipped data.** Six
registrations are refused because their objective was already full. The limit is
therefore not a theoretical bound: an implementation that grew the list instead
would bind six targets the original never did, and the affected objectives would
demand more of the player than the original asked. The count is pinned in that
test.

## Reimplementation

`mercs_formats::bwd::target_registrations` extracts the four record types,
reports whether the key comes from the enclosing resource or reserved `$`, and
applies the recovered mask normalization. It deliberately omits final slot
numbers. The full PRJ MTBL corpus report now includes registration families,
authored and normalized masks, key joins, compatibility joins, and the
remaining mismatch counts by objective kind.

`NAVO` keeps its row in that reader because the registration path is real even
though the corpus is empty; a caller that wants to detect a `NAVO` chunk in a
modified world file needs the reader to recognise it.

The rest of the `NAVP` record — position, radius, flag word, name, and the
marker slot it fills — is read by
`mercs_formats::bwd::navigation_markers` and specified in
[BWD navigation markers](bwd-navigation-markers.md).

