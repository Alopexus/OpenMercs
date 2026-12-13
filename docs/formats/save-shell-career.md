# Shell career save container

Status: container ordering, size formula, trailer, the twelve-array
decomposition, and the interior layouts of the four record families are
confirmed against one installed save; the primary A/B roles are now settled,
three personnel field names are corrected below, and one of those corrections is
now carried by the reader; several interior scalars remain neutrally named and
four of the twelve arrays have never been observed populated

This specification covers the container and the record families it carries: the
order of the sections, how their sizes are derived, the two primary-record
readers, and the interior offsets of each record kind. The layout of the
`0x2E63` career record is documented separately in
[Campaign career state record](../behavior/campaign-career-state.md), and the
salvage section's own grammar in [Salvage record file](salvage-mw2.md).

## Corpus: two saves

A **second career save** was produced deliberately to attack the gaps below: one
pilot hired, one contract run to a successful debrief against three Mechs and a
DropShip. It is 69,137 bytes against the reference's 85,889, and it tiles with
zero residue and the same `0x000000FF` trailer.

| Array | Reference | Second save |
| --- | ---: | ---: |
| owned primary | 1 | 1 |
| **owned personnel A** | **0** | **2** |
| owned personnel B | 0 | **0** |
| **owned inventory X** | **0** | **3** |
| **owned inventory Y** | **0** | **1** |
| offered primary | 11 | 6 |
| offered personnel A | 1 | 0 |
| offered personnel B | 0 | **0** |
| offered inventory X | 41 | 41 |
| offered inventory Y | 165 | 165 |

**Three of the five never-observed arrays are now observed populated**, at their
predicted strides and with the file tiling exactly: owned personnel A at stride
8,294, and owned inventory X and Y at stride 26. Those strides were previously
established only from serialization code and tiling arithmetic; they now rest on
measured bytes.

**The hire transaction is visible in the diff.** Offered personnel A went 1 → 0
while owned personnel A went 0 → 2. The count of two against a single hire is
**not explained** by this save alone; the candidates are that the career's own
pilot is materialised at the first contract alongside the hire, or that a person
occupies two records. One further save with a known number of hires separates
them.

Owned inventory became populated without any purchase — the operator reports
being unable to afford one — so the likely producer is **salvage from the
contract** rather than the store. That is a reading, not a measurement.

### Still unobserved, now across two saves

**Personnel B is empty in every position in both files**: owned and offered,
reference and second. Primary A and B are both populated in both saves, so the
parallel-family pattern does not extend to personnel. Its stride of 8,286 —
eight bytes short of personnel A's 8,294 — still rests on code and arithmetic
alone.

**The salvage section is still absent, and there is now a mechanism for why.**
The flag is clear and the section empty even after a successful contract with
four kills, and `salvage.mw2` is **not present on the guest at all** though it
exists in the reference tree. That matches the documented transaction: the
external salvage file is imported, then unlinked, then cleared. Capturing a
populated salvage section would require saving between the mission ending and
the debrief consuming it, which the shell may not permit.

## Correction: the identifier counter is an issuer, not a census

The acceptance argument below rested in part on the career identifier counter at
`+0x15E` reading `12` and "exactly accounting for identities 0 through 11". **The
second save refutes that reading.** Its counter is `20` against a primary pair
count of `7`.

The counter is a **monotonically increasing issuer** of identities, not a count
of live records. The reference save matched only because it was a fresh career
in which nothing had yet been retired. A reimplementation must not derive record
counts from it, and must not validate a save by comparing the two.

This is exactly the check a second save was named as most valuable for, and it
found a real error. The remaining interior cross-checks — zero-residue tiling,
A/B scalar agreement, and the inventory `+0x08` partition — all still hold on
both files.

## Corpus limitation

Every byte-level claim below that mentions "the installed file" rests on the
single reference save; claims naming the second save are marked where they
appear.

That file has zero owned-personnel records of either family, zero owned
inventory records of either family, zero offered-personnel-B records, and a
clear salvage flag. Consequently **five of the twelve record arrays, and the
entire in-file salvage section, have never been observed populated.** Their
strides are established from the producer's serialization code and from exact
tiling arithmetic, not from measured bytes.

The five are owned personnel A, owned personnel B, owned inventory X, owned
inventory Y, and offered personnel B. An earlier revision of this paragraph said
four while its own sentence enumerated five, and the remaining-unknowns section
below has always listed five. The count of four was the error; it was found by a
metadata report built against this specification, and the measured
`empty_sections` list is reproducible with `mercs-tool save-career-info`.

Acceptance rests on interior cross-checks rather than on breadth:

- the record identity at primary-record `+0x990` reads `0,1,…,10` and then
  `0,1,…,10` again across the offered primary region, and `[11, 11]` across the
  owned primary region;
- the career identifier counter at `+0x15E` is `12`, exactly accounting for
  identities `0` through `11`;
- sampled scalars agree across each A/B pair;
- every declared array tiles the file with zero residue;
- inventory `+0x08` partitions cleanly into the values `0`, `1`, and `2`.

Nothing here should be read as a claim of corpus breadth. A second save,
particularly one with a set salvage flag and nonzero owned-personnel counts,
remains the most valuable outstanding check.

The personnel families are the sharpest case. The only populated personnel array
in the entire corpus is **offered personnel A, with exactly one record**; the
other three personnel arrays hold nothing. No personnel field meaning recorded
anywhere in this project rests on measured save bytes — every one of them is
attributed from a recovered reader or writer in the shell module. See
[Campaign personnel](../behavior/campaign-personnel.md), which states that
boundary in full.

## Source identity

- Campaign/shell module: `MW2SHELL.DLL`
- Shell SHA-256:
  `3216B2F1FFD752796CBDCE831F1DE87EE4C969600FA92695DAC3AADCB25828D3`
- Save writer: preferred address `0x1006D093`
- Save loader: `0x1006DDF6`
- Short-stride primary-record reader: `0x1006D8C1`
- Corruption retry rewind: `0x1006DD24`, resuming at `0x1006D904`
- Career root pointer: `0x100D3D58`
- Evidence types: `static`, plus read-only structural measurement of one
  installed career save
- Confidence: `confirmed` for the section ordering, the size formula, the
  twelve-array decomposition, the trailer, and the record strides

Addresses apply only to this exact module hash. No save content is stored in
the repository; only offsets, strides, counts, and derived arithmetic.

## Correction: twelve arrays, not ten doubled-stride ones

An earlier revision of this document stated that the container holds **ten**
record arrays and that the two primary families use a doubled `2 * 0x9D3`
stride. **That model is wrong and must not be implemented.**

The file holds **twelve arrays governed by ten count fields**. The primary
family is written as **two complete consecutive arrays** of `0x9D3`-stride
records, both sized by the same count field. The B-side count is never stored
separately.

The discriminator is the record identity at primary-record `+0x990`. Read across
the offered primary region of the installed save, the identities are
`0,1,2,…,10` followed by `0,1,2,…,10`. Under the doubled-stride model the same
bytes would have to read `0,0,1,1,2,2,…`; they do not. The owned primary region
reads `[11, 11]`, and the career identifier counter at `+0x15E` is `12`, which
accounts for identities `0` through `11` with nothing left over.

**The byte total is identical under both models**, because `2 * 0x9D3 * n` and
two arrays of `0x9D3 * n` occupy the same space. The size formula therefore
validates either way, and a size check cannot detect the error.

The consequence is a silent, plausible-looking corruption. A reader built on the
doubled-stride model pairs record *i* of array A with record *i + 1* of array A,
instead of with record *i* of array B. Every field it reports is a real field
from a real record; only the association is wrong, and the reported data will
look entirely reasonable. This is the single most important correctness point in
this specification.

A conforming reader must zip arrays A and B and **verify that
`a.identity == b.identity` at every index**, treating a mismatch as an error
rather than pairing by position and continuing.

## Writer sequence

The writer at `0x1006D093` performs these steps in order:

1. temporarily substitute the previous screen id for the current one, so that
   reloading the file resumes on the correct screen rather than on the screen
   that happened to be open when the save was taken;
2. clear the dirty flag at career offset `+0x0000`;
3. refresh all ten list counts at `+0x012E` and `+0x0142` from the live lists;
4. set the salvage-section flag at `+0x0156`;
5. write the complete `0x2E63`-byte career record;
6. restore the original screen ids in memory;
7. if the salvage condition holds, write a `u32` length followed by that many
   verbatim bytes;
8. write the twelve record arrays in a fixed order;
9. write a `u32` trailer.

Steps 1 and 6 mean the on-disk screen id deliberately differs from the in-memory
screen id at the moment of writing. A reimplementation that writes the live
value will resume on the wrong screen.

Step 3 means the counts in the record are authoritative for the file: they are
refreshed immediately before serialization, so a reader may use them to size the
array region, subject to the validation rules below.

## Section order and size formula

The arrays are written offered-first, then owned, each half in the same internal
order. Both primary arrays of a half are sized by that half's single primary
count.

| Order | Section | Count field | Stride |
| ---: | --- | --- | ---: |
| 1 | career record | fixed | `0x2E63` |
| 2 | salvage length | present only when the flag reads exactly `1` | 4 |
| 3 | salvage body | declared by the preceding `u32` | 1 |
| 4 | offered primary A | `offered.primary` | `0x9D3` |
| 5 | offered primary B | `offered.primary` | `0x9D3` |
| 6 | offered personnel A | `offered.personnel_a` | `0x2066` |
| 7 | offered personnel B | `offered.personnel_b` | `0x205E` |
| 8 | offered inventory X | `offered.inventory_x` | `0x1A` |
| 9 | offered inventory Y | `offered.inventory_y` | `0x1A` |
| 10 | owned primary A | `owned.primary` | `0x9D3` |
| 11 | owned primary B | `owned.primary` | `0x9D3` |
| 12 | owned personnel A | `owned.personnel_a` | `0x2066` |
| 13 | owned personnel B | `owned.personnel_b` | `0x205E` |
| 14 | owned inventory X | `owned.inventory_x` | `0x1A` |
| 15 | owned inventory Y | `owned.inventory_y` | `0x1A` |
| 16 | trailer | fixed | 4 |

The count fields live in the career record:

| Career offset | Contents |
| --- | --- |
| `+0x012E .. +0x013E` | five owned counts: primary, personnel A, personnel B, inventory X, inventory Y |
| `+0x0142 .. +0x0152` | the same five offered counts |
| `+0x0156` | salvage-section flag |
| `+0x015E` | identifier counter, allocating identities across both primary halves |

Total file size:

```text
total = 0x2E63
      + (salvage_flag == 1 ? 4 + declared_length : 0)
      + 2 * 0x9D3  * offered.primary
      + 0x2066     * offered.personnel_a
      + 0x205E     * offered.personnel_b
      + 0x1A       * offered.inventory_x
      + 0x1A       * offered.inventory_y
      + 2 * 0x9D3  * owned.primary
      + 0x2066     * owned.personnel_a
      + 0x205E     * owned.personnel_b
      + 0x1A       * owned.inventory_x
      + 0x1A       * owned.inventory_y
      + 4
```

The doubling in the primary terms is the two arrays, not a doubled stride.

## Validation against the installed save

The single career save present on the installed tree was measured against the
formula with the counts read from its own record:

| Count | Value |
| --- | ---: |
| `offered.primary` | 11 |
| `offered.personnel_a` | 1 |
| `offered.personnel_b` | 0 |
| `offered.inventory_x` | 41 |
| `offered.inventory_y` | 165 |
| `owned.primary` | 1 |
| all remaining owned counts | 0 |
| salvage flag | clear |
| identifier counter | 12 |

The formula predicts 85,889 bytes. The actual file is 85,889 bytes, with zero
residue. Because any single wrong stride would leave a nonzero remainder given
these counts, the exact fit confirms the section order and every stride
simultaneously — but, as noted above, it cannot distinguish the twelve-array
model from the doubled-stride one. Only the identity sequence does that. The
trailer in this file reads `0xFF`.

## Record layouts

All records are byte-packed, unaligned, and little-endian. A reimplementation
must decode them as a byte stream with explicit scalar reads rather than by
overlaying a host structure.

Names are deliberately neutral. Assigning transaction or gameplay meaning to
these fields is a separate, later investigation; nothing below should be read as
a semantic claim.

### Primary record, `0x9D3` bytes

| Offset | Type | Name | Notes |
| ---: | --- | --- | --- |
| `+0x000` | text[`0x100`] | `text_000` | |
| `+0x100` | text[`0x100`] | `text_100` | |
| `+0x200` | `i32` | `scaled_value_200` | |
| `+0x204` | `0x88` bytes | `unknown_204` | no recovered accessor |
| `+0x28C` | `i32[25]` | `code_array_28c` | `-1` sentinel; ends exactly at `+0x2F0` |
| `+0x2F0` | 14 × 8 bytes | `pair_table_2f0` | `-1` sentinel in the first word |
| `+0x360` | `i32` | `unknown_360` | no recovered consumer; observed zero |
| `+0x364` | `i32` | `selected_body_location` | 0 through 7; preserved by the MechLab revert path |
| `+0x368` | `u32[8][12]` | `table_368` | `0x180` bytes |
| `+0x4E8` | `u32[8][12]` | `table_4e8` | `0x180` bytes, initialised to `-1` |
| `+0x668` | 8 bytes | `unknown_668` | |
| `+0x670` | 78 × 8 bytes | `entry_table_670` | ends exactly at `+0x8E0` |
| `+0x8E0` | 8 × `0x12` bytes | `locations_8e0` | ends exactly at `+0x970` |
| `+0x970` | 4 bytes | `unknown_970` | |
| `+0x974` | `0x14` bytes | `unknown_974` | no recovered accessor |
| `+0x988` | `i32` | `scalar_988` | |
| `+0x98C` | `i32` | `handle_98c` | cross-family handle; `-1` unassigned |
| `+0x990` | `i32` | `identity_990` | **the A/B pairing key** |
| `+0x994` | `i32` | `gate_994` | signed |
| `+0x998` | `i32` | `scalar_998` | |
| `+0x99C` | text[7] | `text_99c` | |
| `+0x9A3` | text[`0x20`] | `text_9a3` | |
| `+0x9C3` | `i32` | `scalar_9c3` | |
| `+0x9C7` | `i32` | `scalar_9c7` | |
| `+0x9CB` | `u8` | `external_marker_9cb` | external-file marker |
| `+0x9CC` | `u8` | `unknown_9cc` | |
| `+0x9CD` | `u8` | `scalar_9cd` | |
| `+0x9CE` | `u8` | `unknown_9ce` | |
| `+0x9CF` | `i32` | `flags_9cf` | **only bits 0–1 are meaningful** |

`0x9CF + 4 = 0x9D3` exactly, which closes the record.

Extent note: the fourteen-entry table at `+0x2F0` was recorded during
investigation as ending at `+0x364`, but fourteen eight-byte entries tile only
to `+0x360`. The entry count and stride are primary, and the discrepancy is now
resolved by inspection of every primary record in the installed career state.

The table ends at `+0x360`. The eight bytes that follow are two separate
four-byte words, both observed zero in all twenty-four records present. They are
not a fifteenth entry: an unused entry of this table carries `-1` in its first
word and zero in its second, whereas both words here are zero, so a fifteenth
entry would be structurally distinguishable from every unused entry that
precedes it.

The second of the two words now has a consumer. Transaction analysis of the
MechLab identifies `+0x364` as the currently selected body location, a value in
the range 0 through 7 that the revert path preserves verbatim while overwriting
the rest of the working model. That is consistent with the observation above
rather than contradicting it: 0 is a legal selection, and the only available
career state happens to hold 0 in every record. See
[MechLab and shop transactions](../behavior/campaign-lab-transactions.md).

The first word, at `+0x360`, still has no recovered consumer and keeps the name
`unknown_360`. Note that this field is a live editing-session value rather than
durable career state, so a reimplementation should not assume it carries meaning
across a save and reload.

Confidence: `confirmed` for the fourteen-entry extent ending at `+0x360`;
`probable` for `+0x364` being the selected body location, since the supporting
evidence is a runtime consumer rather than a distribution over stored values;
and open for `+0x360`.

#### Location record, `0x12` bytes

| Offset | Type | Name |
| ---: | --- | --- |
| `+0x00` | `i32` | `value_00` |
| `+0x04` | `i32` | `value_04` |
| `+0x08` | `i32` | `value_08` |
| `+0x0C` | `i32` | `value_0c` |
| `+0x10` | `i16` | `value_10` |

`value_0c` is populated only for location indices 1, 2 and 3, and reads `-1` for
index 0 and indices 4 through 7. That asymmetry was confirmed independently at
two sites, and it is consistent with the three-value armor triple described in
[MEK chassis configuration resources](mek.md), where only the torso locations
carry the third value. The correspondence is suggestive rather than proven, and
the field keeps a neutral name here.

### Personnel A record, `0x2066` bytes

| Offset | Type | Name | Notes |
| ---: | --- | --- | --- |
| `+0x0000` | text[`0x20`] | `text_0000` | |
| `+0x0020` | `i32` | `assigned_primary_handle` | `-1` when unassigned |
| `+0x0024` | `i32` | `identity_0024` | own identity; authored records carry `-1` |
| `+0x0028` | `i16[8]` | `slots_0028` | `-1` sentinels |
| `+0x0038` | `i32` | `scalar_0038` | |
| `+0x003C` | `i32` | `scalar_003c` | |
| `+0x0040` | `i32` | `scalar_0040` | |
| `+0x0044` | text[`0x10`] | `text_0044` | |
| `+0x0054` | text[`0x10`] | `text_0054` | |
| `+0x0064` | text[`0x2000`] | `description_0064` | |
| `+0x2064` | `u8` | `origin_flag_2064` | **name corrected below**: this is the player marker |
| `+0x2065` | `u8` | `pad_2065` | never written by the producer |

The trailing byte is genuine record space that the producer leaves untouched, so
its content is whatever the allocation held. A reader should retain it rather
than assume zero.

The consumer-proven roles of every field in this record are in
[Campaign personnel](../behavior/campaign-personnel.md). Treat the two documents
as describing the same bytes from two directions.

### Personnel B record, `0x205E` bytes

| Offset | Type | Name | Notes |
| ---: | --- | --- | --- |
| `+0x0000` | text[`0x20`] | `text_0000` | |
| `+0x0020` | `i32` | `identity_0020` | the record's own identity; `-1` while offered. **Renamed**; see below |
| `+0x0024` | `i32` | `scalar_0024` | **corrected below**: salary rate |
| `+0x0028` | `i32` | `scalar_0028` | |
| `+0x002C` | `u8` | `scalar_002c` | |
| `+0x002D` | `i16[8]` | `slots_002d` | **unaligned** |
| `+0x003D` | text[`0x10`] | `text_003d` | |
| `+0x004D` | text[`0x10`] | `text_004d` | |
| `+0x005D` | `u8` | `scalar_005d` | |
| `+0x005E` | text[`0x2000`] | `description_005e` | |

`0x005E + 0x2000 = 0x205E` exactly. The `i16` array at `+0x002D` starts on an
odd offset; decoding it by overlaying an aligned host array is not portable and
will not match.

#### Correction: three personnel field names

Three names in the two personnel tables were assigned before any consumer for
those bytes had been recovered. Consumers now exist, and two of the three names
are actively misleading. The corrections are recorded here, and an attributed
view carrying the corrected roles lives in
`crates/mercs-formats/src/personnel.rs`.

| Field | Name as first recorded | Corrected role | Name the reader emits |
| --- | --- | --- | --- |
| personnel A `+0x2064` | `origin_flag_2064` | the player marker: written `1` exactly once, on the record the shell creates for the player, and used as the lookup key for that record | `origin_flag_2064`, unchanged |
| personnel B `+0x0020` | `assigned_primary_handle` | the record's **own identity**, allocated at hire. Family B carries no assignment field at all | **`identity_0020`** |
| personnel B `+0x0024` | `scalar_0024` | salary rate per expense period, summed unconditionally | `scalar_0024`, unchanged |

This table is complete: these are the only three personnel names a recovered
consumer contradicts.

The historical names are kept in the first column deliberately. Anything written
against an earlier revision of this document, or against an earlier serialized
probe, used them, and a correction that erases the name it corrects cannot be
followed.

The middle correction is the one that can silently produce wrong output, and it
is the one the reader has now been renamed for. The name was assigned by analogy
with the field at the same offset in family A, which genuinely is an assignment
identity. The analogy does not hold, and because both values are drawn from the
same career-wide identity counter, a reader that follows the analogy will
sometimes resolve a real primary record and report a plausible, wrong
association.

`PersonnelB::assigned_primary_handle` in `crates/mercs-formats/src/save.rs` is
therefore now `PersonnelB::identity_0020`, matching that file's own convention
for a record's own identity — `PersonnelA::identity_0024` and
`PrimaryRecord::identity_990`. The type derives its serialization from its field
names with no rename attribute, so **the JSON key inside every `personnel_b`
array changes with it**, from `assigned_primary_handle` to `identity_0020`. That
is the only downstream effect: the field has no other reader, and
`mercs-tool` refers to these arrays only by section.

`PersonnelA::assigned_primary_handle` at the same offset is genuine and keeps
its name.

The first correction is unfinished in the same sense the second one was. A
recovered consumer contradicts `origin_flag_2064` with equal force, and renaming
it would be a change of exactly the same kind and the same size. It is recorded
here and deliberately not made in the same pass as the family B rename, so that
each rename can be reviewed against its own evidence.

Derivations, consumers and confidence are in
[Campaign personnel](../behavior/campaign-personnel.md).

### Inventory record, `0x1A` bytes (families X and Y)

| Offset | Type | Name | Notes |
| ---: | --- | --- | --- |
| `+0x00` | `i32` | `catalog_index` | |
| `+0x04` | `i32` | `scalar_04` | |
| `+0x08` | `u8` | `kind` | observed values `0`, `1`, `2` |
| `+0x09` | `u8` | `unknown_09` | **not padding** |
| `+0x0A` | `i32` | `scalar_0a` | |
| `+0x0E` | `i32` | `scalar_0e` | |
| `+0x12` | `i32` | `scalar_12` | |
| `+0x16` | `i32` | `scalar_16` | reset to `0` on every offered-to-owned move |

`0x16 + 4 = 0x1A` exactly.

`+0x09` is non-zero in 125 of the 206 inventory records in the installed save,
so it must be retained. Treating it as alignment padding would discard live
data.

A descending comparator over these records exists in memory, but the serialized
order is **not** sorted. A reader must preserve file order and must not
normalize it; re-sorting on load would change which record any index-based
reference resolves to.

## Loader modes

The loader at `0x1006DDF6` mirrors the writer's section order.

### Short-stride primary-record reader

The alternate primary-record reader at `0x1006D8C1` is neither a legacy record
path nor a compressed one. It reads `0x9D3` bytes, masks the `u32` at record
`+0x9CF` with `3`, then seeks the stream back three bytes, so its **net stream
consumption is `0x9D0` bytes per record**.

There is no compression involved: no dictionary, no code table, and no bit
reader appears anywhere on this path. The behavior is simply a short stride with
an overlapping tail read, and because only bits 0–1 of the field at `+0x9CF` are
ever consulted, the three bytes that are re-read belong to the next record and
are discarded.

Selection is **not** made by a header discriminator, because the container has
no header. The short-stride reader is reached only when the **final** section
comes up short, at which point the loader switches **all four** primary loops on
a retry pass. The mode is therefore a whole-file property discovered at the very
end of parsing, not a per-record or per-section option.

A reimplementation should expose the short stride as an explicit caller choice.
Reproducing the automatic fallback would let a mis-strided file be silently
accepted under whichever model happens to consume it, which is exactly the
failure mode this specification is trying to prevent. A reimplementation should
also not emulate the read-past-then-seek-back: reading `0x9D0` bytes and
synthesizing the masked value from the last byte the record actually owns
produces the same result without ever reading outside the record.

### One-shot corruption retry

The retry entered at `0x1006DD24` and resuming at `0x1006D904` is strictly
**one-shot**. Its rewind target is the byte immediately after the career record
and **before** the salvage section, so the salvage section is re-read and
re-exported on the retry pass.

Before retrying, fourteen in-memory lists are freed and emptied **without
invoking element free callbacks**.

If the retry pass also fails, the loader shows a diagnostic and **still returns
success**. The caller therefore proceeds with a partially populated career. This
is a hazard: a reimplementation that returns success after a failed retry
inherits it, and one that returns failure diverges from observable legacy
behavior. The safer choice for a new engine is to fail the load and say so, and
to record that as a deliberate divergence.

### Detection gap

The **only** length check in the entire loader is the final owned-inventory-Y
read. Every earlier section is read without any short-read test.

When the owned-inventory-Y family is empty — as it is in the installed save —
that check never runs against any bytes, and a mis-strided file is therefore
**never detected at all**. The whole retry mechanism is unreachable for such a
file, and the load completes "successfully" with misaligned records throughout.

A reimplementation must check every section against the bytes actually
remaining, not merely against a declared total.

### Behavioral split of the two entry points

| Behavior | Explicit user load | Post-mission resume |
| --- | --- | --- |
| re-export the stored mission block to the simulation's file | yes | no |
| re-export the stored career handoff block | yes | no |
| re-export the salvage section | yes | yes |
| per-record captured markers | cleared | external file imported, then unlinked, then cleared |
| regenerate a contract from the stored seed | yes | no |

The salvage re-export row corrects an earlier revision of this document, which
claimed the post-mission resume skips it. It does not: **salvage re-export is
unconditional in both modes.**

The per-record marker row is likewise more than a yes/no. An explicit load
simply clears the markers. A post-mission resume first imports the external
marker file, then unlinks it, and only then clears the in-record markers, so the
mission's marker results reach the career before the record state is reset.

The reason the other rows differ is the direction of travel. An explicit load
must reconstruct the simulation-facing files, because those files on disk belong
to whatever mission was last run and no longer match the career being loaded. A
post-mission resume is reading a career saved moments earlier by the same
session, and the simulation-facing files are the fresh ones it is about to
consume, so overwriting them would destroy the mission result.

A reimplementation must keep these two entry points distinct. Collapsing them
into one "load career" function will either clobber a fresh mission result or
leave stale simulation files behind, depending on which behavior is kept.

## No version, magic, length header, or checksum

The container carries **no version field, no magic value, no length header, and
no checksum anywhere**.

This is a negative result with a stated search boundary. It was established by
checking, in this module:

- the save writer at `0x1006D093` in full;
- the save loader at `0x1006DDF6` in full;
- both exceptional paths, namely the short-stride reader and the corruption
  retry;
- all four callers of the loader.

Nothing on any of those paths reads or writes an identifying, versioning, or
integrity value.

The trailer is the literal `0x000000FF`. The loader reads it into a discarded
local and never compares it against anything, so it is a write-only marker in
practice. A reader should preserve the value rather than assert it: only one
value has ever been observed, and asserting `0xFF` would reject a file the
original would accept.

The absence of any discriminator is itself the hazard. A reader has only the
size arithmetic and the identity pairing to distinguish a valid file from a
mismatched one, and the size arithmetic alone cannot distinguish the two primary
models.

## Compatibility hazards

### The salvage gate can disagree with itself

The loader's salvage gate is a **strict `== 1`** on the flag at career `+0x0156`.
The writer, however, *sets* that flag under a different screen-id condition than
the one it later uses to decide whether to *emit* the section.

The two conditions can therefore disagree, producing a file whose flag claims a
salvage section that was never written, or the converse. Either way the reader
and the file desynchronize by `4 + declared_length` bytes at the very start of
the array region, and **every subsequent array is misaligned**.

Because the sections that follow are fixed-stride and unchecked, this
desynchronization does not announce itself. A reimplementation should treat a
size mismatch as a hard error and must not "explain it away" by guessing that
the salvage section is present or absent contrary to the flag.

### A short file loads as an all-zero career

The loader does not check the return value of the career-record read. A file
shorter than `0x2E63` bytes therefore loads "successfully", leaving the career
record whatever the read managed to place plus whatever the buffer already held
— in practice, an all-zero career with all counts zero, which then trivially
satisfies the rest of the parse.

A reimplementation must require `0x2E63` bytes and fail otherwise.

## Reader boundary

A bounds-checked, read-only reader lives in `crates/mercs-formats/src/save.rs`.
There is **no writer**, by design.

The reader:

- requires `0x2E63` bytes for the career record and retains it verbatim as an
  opaque span alongside the decoded header scalars;
- decodes the ten counts, rejects negative counts, and rejects any count whose
  stride multiplication overflows;
- computes the expected total in 32-bit arithmetic, on the grounds that a
  region whose byte size does not fit in a `u32` cannot describe a real file
  from a 32-bit-era producer;
- checks every section against the bytes actually remaining, so that a shortfall
  is reported against the specific array that ran out;
- requires room for the salvage `u32`, rejects a declared length exceeding the
  remainder, exposes the body as an opaque span, and offers an **optional**
  parsed view under the confirmed salvage grammar that fails cleanly on a
  nonzero residual;
- requires four trailer bytes and preserves the value rather than asserting
  `0xFF`;
- models each primary family as pairs built by zipping arrays A and B, verifying
  `a.identity == b.identity` at every index and surfacing a mismatch as a
  distinct error;
- exposes the short stride as an explicit caller choice, never an automatic
  fallback, and synthesizes the masked `+0x9CF` value from within the `0x9D0`
  bytes the record owns rather than reading past and seeking back;
- retains every unresolved span as raw bytes.

**Lossless round tripping is not claimed.** The ordering is fully determined, so
it is achievable, but it must be demonstrated by an actual round-trip test
before the claim is made — and that requires a writer, which does not exist.
Today the reader decodes fixed-width text fields up to their first terminator
and does not retain residue behind that terminator, so a byte-exact round trip
would not yet succeed.

The explicit-load and post-mission-resume behaviors are side-effect policies,
not parsing differences, and belong at the call site rather than inside the
reader.

Thirty-two synthetic tests cover the minimum legal file, one record in every
family, a truncated career record, an array truncated mid-record, a count that
overflows on multiplication, counts plausible alone but overrunning together, a
negative count, a missing trailer, a preserved non-`0xFF` trailer, one extra
trailing byte, the five salvage failure and success cases, identity mismatch,
the `-1` identity sentinel, duplicate identities, both short-stride directions,
inventory kind decoding and order preservation, and an unterminated personnel
description. No test depends on an original file.

## Remaining unknowns

- The transaction and gameplay meaning of the primary and inventory record
  fields not yet attributed by a recovered consumer.
- The consumer of the word at `+0x360`. Its extent is settled and its neighbour
  at `+0x364` is now attributed; only this one remains open.
- The meaning of the trailer value beyond its presence and width.
- Whether the short-stride reader corresponds to an earlier edition of the
  format, and what the two meaningful bits at `+0x9CF` select.
- The conditions that trigger the corruption retry in practice, and whether a
  retried load is ever fully successful.
- The contents and interpretation of every array that has never been observed
  populated: owned personnel A and B, owned inventory X and Y, offered personnel
  B, and the in-file salvage section.

One entry previously listed here has been **resolved** and is recorded rather
than deleted:

- *Which member of each A/B primary pair is live and which is an authored or
  original copy.* Resolved: **A is live and B is a mirror regenerated from A**.
  Both are still serialized, so both must be retained and paired by identity;
  the resolution changes which member a consumer should read, not what a reader
  should keep. The evidence is in
  [MechLab, store, bay and repair transactions](../behavior/campaign-lab-transactions.md).

## Related specifications

- [Salvage record file](salvage-mw2.md)
- [Campaign career state record](../behavior/campaign-career-state.md)
- [Campaign personnel](../behavior/campaign-personnel.md)
- [MechLab, store, bay and repair transactions](../behavior/campaign-lab-transactions.md)
- [Mission result ingestion and career settlement](../behavior/campaign-mission-result.md)
- [Campaign contract progression](../behavior/campaign-contract-progression.md)
- [MEK chassis configuration resources](mek.md)
- [`DATABASE.MW2` outer container](database.md)
