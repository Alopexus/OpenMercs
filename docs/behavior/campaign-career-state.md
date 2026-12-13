# Campaign career state record

Status: root identity, size, writer closure, initialization defaults, balance
arithmetic, and the scope of the identifier counter confirmed; several interior
fields remain neutrally named

## Source identity

- Campaign/shell module: `MW2SHELL.DLL`
- Shell SHA-256:
  `3216B2F1FFD752796CBDCE831F1DE87EE4C969600FA92695DAC3AADCB25828D3`
- Simulation module (boundary only): `mercsw.dll`
- Simulation SHA-256:
  `0E3D7CCCB004EB7DC9FF8F6E9935AE1A9A71DEE3A69E52DBFD1CF42543662376`
- Main Titanium archive: `MW2.PRJ`
- Archive SHA-256:
  `1F4410C0B80F5AB62BFF64F1919B44E9123D8822365C4E77FD0D10A7FA178985`
- Evidence types: `static`, plus read-only validation against locally installed
  runtime state
- Career root pointer: preferred address `0x100D3D58`

Addresses below are preferred virtual addresses and apply only to these exact
binaries. No original record content is stored in the repository; only
structural offsets, sizes, and scalars are cited.

## Root identity and writer closure

Every durable campaign value the shell keeps lives inside a single
heap-allocated, byte-packed record of `0x2E63` bytes (11,875 decimal). The
record is reached exclusively through one module-level pointer at `0x100D3D58`.

That pointer has 767 references spread over 120 functions, of which only five
are writers. The writer set is closed and small:

| Producer | Function | Write sites | Role |
| --- | ---: | ---: | --- |
| boot allocation | `0x100428D3` | `0x100429FE` | allocates the record once during shell startup |
| new-career initializer | `0x1006CBB4` | `0x1006CBEF`, `0x1006CC31` | populates a freshly started career |
| save loader | `0x1006DDF6` | `0x1006E048`, `0x1006E090` | replaces the record from a stored career file |

Confidence: `confirmed`. The remaining 762 references are reads, which is what
makes the record authoritative rather than one of several competing copies of
campaign state.

The record is unaligned and byte-packed. Multi-byte fields are not guaranteed
to sit on natural boundaries, so a reimplementation must read it as a byte
stream with explicit little-endian scalar decoding rather than by overlaying a
host structure.

## Field map

Names below are deliberately neutral. Where a name states a purpose, that
purpose has a recovered consumer; where it does not, the field is preserved by
offset only.

| Offset | Type | Name | Notes |
| ---: | --- | --- | --- |
| `+0x0000` | `u8` | `dirty_flag` | cleared by the save writer |
| `+0x0001` | `u8` | `unknown_01` | no recovered consumer |
| `+0x0002` | text | `save_slot_display_name` | NUL-terminated |
| `+0x0102` | text | `player_unit_name` | player company/unit label |
| `+0x0122` | `i32` | `campaign_year` | single writer; see progression spec |
| `+0x0126` | `i32` | `campaign_scalar_126` | populated from the header chunk; consumer unresolved |
| `+0x012A` | `i32` | `balance_cbills` | signed, never clamped |
| `+0x012E` | `i32[5]` | `owned_list_counts` | primary, personnel A, personnel B, inventory X, inventory Y |
| `+0x0142` | `i32[5]` | `offered_list_counts` | same five list families |
| `+0x0156` | `i32` | `salvage_blob_present` | drives the optional save section |
| `+0x015A` | `i32` | `forced_zero_15a` | written as zero by both the reader and the writer |
| `+0x015E` | `i32` | `identifier_counter` | monotonic allocator; see the scope note below |
| `+0x0162` | `i32` | `current_contract_seed` | RNG seed of the contract in progress |
| `+0x0166` | text[`0x10`] | `current_scenario_resource` | archive resource name |
| `+0x0176` | text[`0x10`] | `presentation_name_0` | |
| `+0x0186` | text[`0x10`] | `presentation_name_1` | |
| `+0x0196` | text[`0x10`] | `presentation_name_2` | |
| `+0x01A6` | text[`0x10`] | `unrecovered_name_slot` | slot-shaped gap with no recovered writer or reader |
| `+0x01B6` | text[`0x10`] | `presentation_name_3` | written from the chunk, then immediately overwritten from a module global |
| `+0x01C6` | text[`0x10`] | `presentation_name_4` | |
| `+0x01D6` | text[`0x10`] | `presentation_name_5` | |
| `+0x01E6` | `i32` | `contract_award_a` | contract compensation on a successful mission (`0x1001E89A`); also seeds the starting balance |
| `+0x01EA` | `i32` | `contract_award_b` | contract compensation on a failed mission, outcome 0, 3 or 4 (`0x1001E89A`) |
| `+0x01EE` | `i32` | `objective_rate_kind_1` | award per successful objective of kind 1 |
| `+0x01F2` | `i32` | `objective_rate_kind_2` | award per successful objective of kind 2 |
| `+0x01F6` | `i32` | `objective_rate_kind_4` | award per successful objective of kind 4, and the per-confirmed-kill rate |
| `+0x01FA` | `i32` | `expense_period_multiplier` | contract duration expressed as an expense multiplier |
| `+0x01FE` | `i32` | `campaign_type_selector` | observed values 0 through 4 |
| `+0x0202` | `0xA0` bytes | `success_successor_list` | ten slots of `0x10` bytes; see note below |
| `+0x02A2` | `0xA0` bytes | `failure_successor_list` | same shape as the success list |
| `+0x0342` | text[`0x1000`] | `campaign_news_text` | |
| `+0x1342` | text[`0x1000`] | `campaign_body_text` | |
| `+0x2342` | `i32[20]` | `per_offer_seeds` | sentinel `-1` marks an unused slot |
| `+0x2392` | `i32` | `success_successor_count` | |
| `+0x2396` | `i32` | `failure_successor_count` | |
| `+0x239A` | `u8` | `transient_screen_flag_a` | |
| `+0x239B` | `u8` | `transient_screen_flag_b` | |
| `+0x239C` | `u8` | `last_mission_success` | selects which successor list is consulted |
| `+0x239D` | `u8` | `campaign_terminated` | **name kept, meaning corrected 2026-09-11**: set to 1 at career start and by the two selector cases that end a contract; it marks *between contracts, with the board open*. See the progression specification |
| `+0x239E` | `i32` | `chosen_successor_index` | |
| `+0x23A2` | `u8` | `contract_in_progress` | |
| `+0x23A3` | `i32` | `per_primary_rate_a` | expense rate per owned primary record |
| `+0x23A7` | `i32` | `per_primary_rate_b` | second per-owned-primary family |
| `+0x23AB` | `i32` | `flat_rate_a` | |
| `+0x23AF` | `i32` | `flat_rate_b` | |
| `+0x23B3` | `i32` | `flat_rate_c` | |
| `+0x23B7` | `u8` | `resumed_from_load_suppression` | |
| `+0x23B8` | `u8` | `offers_already_generated` | |
| `+0x23B9` | `u8` | `feature_gate` | feature/technology availability gate |
| `+0x23BA` | `u8` | `pending_refresh` | |
| `+0x23BB` | `i32` | `shell_mode` | 0 novice, 1 career, 2 instant/random |
| `+0x23BF` | `i32` | `screen_id_0` | |
| `+0x23C3` | `i32` | `screen_id_1` | |
| `+0x23C7` | `i32` | `screen_id_2` | |
| `+0x23CB` | `i32` | `screen_id_3` | |
| `+0x23CF` | `i32` | `generated_contract_selector` | |
| `+0x23D3` | `i32[23]` | `named_scenario_completion` | one flag per entry of the 23-entry named-scenario table |
| `+0x242F` | `i32` | `free_play_unlocked` | |
| `+0x2433` | 8 bytes | `unrecovered_gap_2433` | no recovered accessor |
| `+0x243B` | `0x9D4` bytes | `mission_block` | mission result block; see the ingestion spec |
| `+0x2E0F` | `0x50` bytes | `career_handoff_block` | see the ingestion spec |
| `+0x2E5F` | `i32` | `roster_size_limit` | initialised to 3 and raised to 4 elsewhere |

The three tail members tile the end of the record exactly:
`0x243B + 0x9D4 = 0x2E0F`, `0x2E0F + 0x50 = 0x2E5F`, and `0x2E5F + 4 = 0x2E63`.
That exact fit is the strongest structural confirmation of the total size.

Correction on the paired list families: each of the five count fields in
`owned_list_counts` and `offered_list_counts` sizes **two** written arrays
rather than one, so the ten counts govern twelve serialized arrays. The primary
family in particular is written as two complete consecutive arrays of
`0x9D3`-byte records, both sized by the same count, and record *i* of the first
array corresponds to record *i* of the second — not to record *i + 1* of the
same array, as a doubled-stride reading would imply. The correspondence is
carried by a record identity field, and `identifier_counter` at `+0x015E`
allocates those identities across both halves. See
[Shell career save container](../formats/save-shell-career.md).

### Identifier counter scope

Preferred address `0x10048D73`. The allocator returns the current value of
`+0x015E` and post-increments it. It never decreases, and released identities
are never reused.

**One counter serves three record families**: primary pairs, personnel family A,
and personnel family B. It is not a per-family allocator, so identities are
unique across all three rather than within each, and no family's identities are
dense.

That scope resolves an observation in the installed save that would otherwise
look like a tidy coincidence. The counter reads 12, the primary identities read
`0` through `11`, and nothing is left over — which holds **only because zero
personnel of either family have ever been hired in that career**. In a career
where anyone had been hired, the primary identity sequence would have gaps at
the values the personnel allocations consumed.

The hazard for a reimplementation is a reader or a validator that treats the
primary identities as a dense range, or that reconstructs the counter as
`max_primary_identity + 1`. Both work on this one save and both break on any
save with a hired roster. Derivations are in
[Campaign personnel](campaign-personnel.md).

Confidence: `confirmed` for the allocator shape and for the three families
sharing it.

### Successor-list stride

Both successor lists are `0xA0` bytes, confirmed by adjacency: the success list
runs from `+0x0202` to the failure list at `+0x02A2`, and the failure list runs
to the news text block at `+0x0342`.

Each list holds **ten slots of `0x10` bytes**. An earlier working note recorded
sixteen slots of `0x10` bytes, which is not possible: that would occupy `0x100`
bytes against a measured extent of `0xA0`. Three independent observations
against locally installed career state settle the decomposition:

- `0xA0` divides by `0x10` exactly ten times, whereas sixteen slots would
  require a ten-byte stride;
- every populated entry in the sampled list begins on a `0x10` boundary, with
  successive entries separated by exactly `0x10` bytes;
- reading the list under a ten-byte stride produces slots whose contents
  straddle a terminator, while a `0x10` stride yields well-formed
  NUL-terminated fields in every slot of both lists;
- the live count at `+0x2392` equals the number of populated `0x10`-byte slots
  in the same file.

The `0x10` stride also matches the resource-name convention used elsewhere in
this record. Confidence: `confirmed` for the `0xA0` extent, the `0x10` stride,
and the resulting ten-slot capacity.

The capacity matters for a reimplementation. An array sized at sixteen entries
would read `0x60` bytes past the end of each list — into the failure list for
the first, and into the campaign news text block for the second. The paired
counts at `+0x2392` and `+0x2396` bound how many of the ten slots are live and
should still be honoured rather than scanning for terminators.

## Four state categories in one record

The record deliberately mixes four lifetimes. A reimplementation should not
inherit that mixture.

| Category | Representative fields | Correct lifetime |
| --- | --- | --- |
| durable career state | balance, list counts, identifier counter, named-scenario completion flags, free-play flag, roster limit | persists across every contract |
| current contract state | award and rate fields, period multiplier, successor lists, campaign type, scenario and presentation names, text blocks, contract seed, contract-in-progress flag | replaced wholesale by each campaign definition |
| mission launch parameters | mission block, career handoff block | crosses the process boundary to the simulation |
| transient UI/screen models | screen ids, screen flags, pending-refresh flag, resumed-from-load suppression, offers-already-generated flag | should not survive a session at all |

Keeping the four together is why nearly every screen in the shell touches the
same global, and why the save file has to carry presentation state. A new
engine should split them into separate owned values and reconstruct the legacy
byte layout only at the serialization boundary.

## New-career initialization

The new-career initializer at `0x1006CBB4` writes the following defaults. Each
has exactly one writer, and all five are written only in shell mode 1 (career).

| Field | Offset | Default |
| --- | ---: | ---: |
| `per_primary_rate_a` | `+0x23A3` | 10,000 |
| `per_primary_rate_b` | `+0x23A7` | 2,000 |
| `flat_rate_a` | `+0x23AB` | 1,000 |
| `flat_rate_b` | `+0x23AF` | 500 |
| `flat_rate_c` | `+0x23B3` | 720 |

Starting balance depends on shell mode:

| Shell mode | Starting balance |
| ---: | --- |
| 0 (novice) | set to 0 |
| 1 (career) | set to `contract_award_a` of the campaign definition just loaded |
| 2 (instant/random) | not written at all |

Mode 2 therefore inherits whatever balance the record already holds. Any
reimplementation that unconditionally zeroes the balance on entry will diverge
from the legacy behavior in that mode.

Confidence: `confirmed` for the values and their mode gating. The semantic
reading of the five rates as distinct expense families is `probable`; the names
derive from user-interface labels on the expense breakdown screen rather than
from an independent consumer.

## Balance arithmetic and affordability

`balance_cbills` at `+0x012A` is a signed 32-bit value. It is never clamped at
zero and can legitimately go negative. There are 15 assignment sites across 9
functions, divided between two investigations:

| Owner | Functions | Write sites | Scope |
| --- | ---: | ---: | --- |
| `LAB-01` | 5 | 9 | lab, store, bay and repair transactions; one of the nine sites is unreachable |
| `CAMP-01` | 4 | 6 | mission payment, periodic expense, and scenario-specific awards |

Every **reachable** affordability gate refuses only when the balance is
strictly less than the cost, so an action costing exactly the remaining balance
**succeeds everywhere**.

| Path | Address | Recovered shape | Effect at `cost == balance` | Reachable |
| --- | ---: | --- | --- | --- |
| lab customisation | `0x10011CE9` | refuses when `balance < cost` | allowed | yes |
| store buy | `0x10004455` | proceeds when `balance >= price` | allowed | yes |
| store repair | `0x10004455` | proceeds when `balance >= cost` | allowed | yes |
| Mech repair screen | `0x1005EFD4` | refuses when `balance < cost` | allowed | yes |
| Mech bay buy | `0x10038EB7` | FPU compare, proceeds when `price <= balance` | allowed | yes |
| orphan repair routine | `0x1000437B` | `cost < balance` | silent no-op | **no — dead code** |
| periodic expense deduction | see the ingestion spec | no gate at all | balance is driven negative | yes |

An earlier revision of this document recorded an inconsistency between the lab
gate and the routine at `0x1000437B`, and warned against unifying the two. That
inconsistency is resolved: there was one live shape and one dead one. The
routine at `0x1000437B` is unreachable in this build, established by two
independent measurements that are each individually insufficient. Its reference
closure is empty — zero references and zero referencing functions, against 4/3,
2/2 and 4/1 for control functions measured in the same module — which rules out
direct calls. Its address also appears nowhere in the image as an embedded
constant, which rules out indirect or table dispatch. Both are needed, because
a direct call encodes a relative displacement rather than an absolute address,
and several confirmed-live functions in this module likewise have no embedded
address.

A single shared affordability predicate is therefore safe for all five
reachable gates. The periodic expense remains outside that rule: it has no gate
at all. Full derivations are in
[MechLab, store, bay and repair transactions](campaign-lab-transactions.md).

All career arithmetic is signed 32-bit with wraparound. No path saturates or
clamps.

Confidence: `confirmed` for the writer count and its two-way split, the
signedness, the absence of clamping, every reachable comparison shape, and the
unreachability of `0x1000437B`.

## Rejected interpretations

- **Campaign state lives in `DATABASE.MW2`.** Rejected. No field in this record
  has a writer that reaches the database object. See the provenance amendment.
- **Campaign catalogs are compiled into the DLL like the weapon tables.**
  Rejected for campaign state. Every field with a recovered writer is sourced
  either from a parsed archive chunk or from the career save file. This is a
  different provenance class from the compiled weapon, refit, and engine
  catalogs.
- **The shell hosts the simulation, or the two share a career structure in
  memory.** Rejected. The boundary is entirely file-based; see
  [Mission result ingestion](campaign-mission-result.md).
- **Pilot hiring debits the balance at hire time.** Rejected. No hire or release
  path reads or writes the balance; personnel cost enters it only through the
  periodic salary summation. This was previously recorded as unsupported and is
  now a measured negative over both hire paths. See
  [Campaign personnel](campaign-personnel.md).
- **`identifier_counter` allocates only primary-pair identities.** Rejected. The
  same counter serves both personnel families, which is why the installed save's
  dense primary identity sequence is a property of its empty roster rather than
  of the allocator.

## Remaining unknowns

- `unknown_01` at `+0x0001`.
- `campaign_scalar_126` at `+0x0126`; populated but with no recovered consumer.
- The eight bytes at `+0x2433` and the `0x10`-byte name-shaped slot at
  `+0x01A6`, neither of which has a recovered accessor.
- The individual meanings of `campaign_type_selector` values 0 through 4.
- The player-facing meaning of `flat_rate_b` and `flat_rate_c` beyond their
  interface labels.
- What `roster_size_limit` bounds. One recovered consumer gates the personnel
  family B selection toggle on it being at least 3, which is a consumer rather
  than an answer: it does not establish whether the field also bounds a deployed
  lance or a hangar.

Two entries previously listed here have been **resolved** and are recorded
rather than deleted, so that neither is reopened from the same evidence:

- *Which member of each paired list family is live versus authored/original.*
  Resolved for the primary family — **A is live and B is a mirror cloned from
  A** — and dissolved for the personnel families, which are two independent
  collections rather than a pair. See
  [MechLab, store, bay and repair transactions](campaign-lab-transactions.md)
  and [Campaign personnel](campaign-personnel.md).
- *Field-level layouts of the serialized record arrays.* Resolved:
  [Shell career save container](../formats/save-shell-career.md) records the
  byte layouts, and the lab and personnel specifications attribute the field
  roles.

## Reimplementation consequences

- Model the four categories as four separate values with their own lifetimes,
  and generate the packed `0x2E63` layout only when writing a legacy save.
- Retain every unknown byte verbatim so that loading and re-saving an original
  career is lossless.
- Read the record as an unaligned little-endian byte stream. Do not overlay a
  packed host structure; the layout has no alignment guarantees and the
  compiler-chosen padding of a modern struct would not match.
- Keep the balance signed and unclamped, and keep each affordability comparison
  where it was found.
- Persist `identifier_counter` as a value in its own right. Do not reconstruct
  it from the largest primary identity: the same counter allocates personnel
  identities, so the primary sequence is not dense in any career with a roster.
- Treat the contract-scoped block as replaceable data owned by the campaign
  definition rather than as career state, so that loading a new definition
  cannot accidentally clear durable career values.
- Do not persist screen ids or refresh flags in a modern save; reconstruct them
  from the session instead, while still emitting compatible values into a
  legacy save.

## Related specifications

- [Mission result ingestion and career settlement](campaign-mission-result.md)
- [Campaign contract progression](campaign-contract-progression.md)
- [Campaign personnel](campaign-personnel.md)
- [MechLab and shop transactions](campaign-lab-transactions.md)
- [Shell career save container](../formats/save-shell-career.md)
- Gameplay data provenance
- Installed equipment and weapon mount metadata
