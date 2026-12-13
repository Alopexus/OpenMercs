# BWD STAR team and formation table

Status: **record framing, team identity, allegiance, and formation reference
confirmed; the team identity additionally confirmed as the camouflage table
key, traced from this record to the drawing path at both ends**

This specification is based on static analysis of `mercsw.dll` SHA-256
`0E3D7CCCB004EB7DC9FF8F6E9935AE1A9A71DEE3A69E52DBFD1CF42543662376`
and a read-only scan of `MW2.PRJ` SHA-256
`1F4410C0B80F5AB62BFF64F1919B44E9123D8822365C4E77FD0D10A7FA178985`.

## Layout

A `STAR` chunk has the ordinary eight-byte BWD chunk header followed by
0x18-byte records. Record position is the runtime star/group index.

| Offset | Type | Meaning |
|---:|---|---|
| `+0x00` | `u32` | team identity, observed range 0 through 7 |
| `+0x04` | `u32` | allegiance code |
| `+0x08` | `char[16]` | case-insensitive compiled formation name |

This table is **complete**: it assigns all 0x18 bytes of the record.

The loader at `0x10070145` writes the team identity and the allegiance into the
runtime group record and builds a reverse team-identity-to-allegiance lookup. The
formation name selects a formation template — authored by an `FTBL` chunk, see
[BWD formation tables](bwd-formation-tables.md) — which is copied into
group-local mutable storage.

The runtime group record is `0x3C` bytes and its full map, including the fields
this loader does not write, is in
[group placement and formations](../behavior/group-placement-and-formations.md).
Two fields of it belong here: the team identity lands at group `+0x0C` and the
allegiance at group `+0x14`. An earlier revision of this section gave the team
identity's destination as group `+0x00`, which is the anchor actor index; the
offsets were stated against a base one field along.

Two override hooks sit in the formation lookup, one for the player's group and one
for every other group. Both are module-scope values with no traced writer on this
path, so an authored formation name is used only when neither is set.

## The team identity is the camouflage key

The value at `+0x00` is not only a group label. It is the index into the
eight-entry runtime camouflage table, so it decides which camouflage scheme
every actor of the group is drawn with.

The chain is traced at both ends, which is why this is a dependency rather than
a correlation: the loader at `0x10070145` writes the group's team-identity field
from `STAR` record `+0x00`, and the model load path at `0x100745EB` reads that
same field — reaching the group through the actor's `+0x08` — to index the table.
The authored range `0..=7` is exactly the table's width.

Two practical consequences. Changing a `STAR` record's team identity changes
both the group's identity **and** its appearance, because the two are the same
field. And a reimplementation must not substitute allegiance here: allegiance
lives at `+0x04` of this record and at `+0x08` of the runtime group record, and
the drawing path never reads it.

The scheme a team wears is authored by `CAMO` chunks; see
[BWD `CAMO` team camouflage assignments](bwd-camo.md) and
the camouflage channel remap.
Every `STAR`-bearing resource in the archive also carries `CAMO`, in all 108
cases.

## Allegiance

All archived records use three values, so the table below is **complete** and
its record column sums to the 537 records in the corpus:

| Value | Operational meaning | Corpus records |
|---:|---|---:|
| 0 | player-aligned | 151 |
| 1 | opposing | 376 |
| 2 | neutral/noncombatant | 10 |

These names are supported by AI candidate selection, multiplayer normalization,
and mission-result survivor counters. The hostile actor selector rejects the
caller's own allegiance and always rejects allegiance 2. Reactive retaliation
only requires a different allegiance because the candidate must already be
attacking the caller.

## Corpus result

The PRJ contains 108 `STAR` chunks and 537 records. All parse with the fixed
grammar above. Team identities are confined to 0 through 7. The formation
namespace contains 17 case-insensitive names; `star` accounts for 504 records,
with smaller authored sets such as `line`, `lineabreast`, `spread`, `tight`,
and mission-specific formations.

Counts are per PRJ symbol rather than deduplicated payload because symbol aliases
remain behaviorally meaningful to the BWD include system.

## Every figure above is reproduced

`crates/mercs-assets/tests/integration/corpus_mission.rs` walks the archive through an
independently written converter and reproduces all of them: 108 chunks, 537
records, the allegiance split 151/376/10 with no residue, team identities
confined to 0 through 7, a 17-name case-insensitive formation namespace, and
504 records using `star`.

Two consequences are implemented in `mercs-sim::forces` and worth stating here
because the selector rules are easy to collapse into one:

- **The hostile selector and the retaliation selector are different tests.**
  Acquisition rejects the caller's own allegiance *and* always rejects
  allegiance 2; retaliation only requires a different allegiance. Sharing one
  predicate would make a neutral that opened fire immune to return fire.
- **The neutral rejection is a rule about the candidate, not the caller.** A
  neutral group is therefore not prevented by this selector from acquiring
  player-aligned or opposing targets. That reads oddly and it is what the
  selector does, and the implementation records the asymmetry rather than
  inventing a symmetry. What keeps noncombatants passive is elsewhere:
  **Found 2026-09-23, and it is not in the selector.** The candidate walk
  `0x1000AA2F`, the side test `0x1002A83A` (allegiance equality), the search
  and the validator add no caller-side test, and only multiplayer
  (`0x100739F9`) rewrites a group's allegiance. What keeps the noncombatants
  passive is their **mission records**: both order paths turn a record's
  assignment mode (`MTBL` `+0x31`) into order flags that switch the reactive
  search off, and every record of the training instructors' and trainees'
  groups is mode 1. See [AI transition rules](../behavior/ai-transition-rules.md),
  *The record change*. Before this was carried, every training instructor
  attacked the player.

## Reimplementation

`mercs_formats::star` provides a bounds-checked parser and a typed allegiance
value. The PRJ mission-corpus report includes table, record, team-identity,
allegiance, and case-normalized formation counts. The camouflage table the team
identity indexes is implemented separately in `mercs_formats::camo`; the two
modules do not depend on each other, because the join between them is runtime
group state rather than an archive relation.

## Related specifications

- [BWD `CAMO` team camouflage assignments](bwd-camo.md)
- [BWD formation tables](bwd-formation-tables.md)
- [Group placement and formations](../behavior/group-placement-and-formations.md)
- Camouflage channel remap
- [BWD world construction and resource dependencies](bwd-world-construction.md)

