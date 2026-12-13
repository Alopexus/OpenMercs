# ADR 0017: The career save is this project's own, and the original's is an import

- Status: Accepted
- Date: 2026-09-09
- Supersedes the compatibility clause of the Phase 4 exit gate in
  the project plan, which is amended alongside this.
- Relates to [ADR 0001](0001-project-direction.md), which sets the project's
  direction, and to [ADR 0007](0007-classic-numerical-behaviour.md), which is
  about the *simulation's* fidelity and is untouched by this.

## Context

The campaign is the next leg after the simulation's remaining items, and the
shell after that. Both need a career to read and write: money, Mechs owned,
pilots, contracts taken, salvage.

The original's container is decoded — a fixed-size career record of `0x2E63`
bytes, an optional salvage section, twelve fixed-stride record arrays governed
by ten count fields, and a four-byte trailer, specified in
[the save container format](../formats/save-shell-career.md) and read by
`mercs_formats::save`. **That reader is deliberately read-only** and does not
claim byte-exact round-tripping: fixed-width text fields are decoded to their
first terminator and any residue behind it is not retained.

So writing that container was never free. It would need a writer, a
demonstrating round-trip test, and a decision about every byte the reader
currently discards.

The project plan's Phase 4 exit gate asked for a campaign playable **in
compatibility mode** without the legacy executable, which reads as a commitment
to that container.

## The argument

**The shell is being modernised, and the container is the thing that would stop
it.** The owner's direction for the shell is not a one-for-one reproduction:
the parts that carry the original's mood are kept, and the systems that are
old-fashioned and arbitrarily input-heavy — the MechLab, inventory, shopping,
weapon grouping, contract selection, instant-action setup — are overhauled. A
fixed-stride record array with ten count fields expresses exactly what the
original's shell expressed and nothing more. Every enhancement past that point
would have to be smuggled into a spare field or kept outside the save, where it
would not survive a reload.

**The owner's words**: it *was a bit of a mess and likely limits us a lot for
modding potential and other improvements/enhancements that we might want*.

**Modding is the second reason and it is not smaller than the first.** Phase 5
names mod packages, override precedence and schema versioning. A container with
no version field and no room for unknown records cannot carry a mod's state
across a reload, so committing to it in Phase 4 would mean replacing it in
Phase 5 anyway.

**Against that, what compatibility would have bought**: a player's existing
career carried into this engine, and a check on the campaign's own correctness
by writing something the original could read back. The first is answered by the
import below. The second was always weak, because the original executable is
what would have to read it and that is a manual test nobody would run twice.

**Nothing about the simulation changes.** This is a decision about the shell's
persistence and only that. The mission result block stays as recovered —
`mercs_sim::result` produces it and
[the mission result behaviour](../behavior/campaign-mission-result.md) specifies
it — because that is the *simulation's* half of a boundary, not the shell's
storage.

## Decision

**The career save is this project's own format, and the original's container is
an import path rather than a target.**

- The campaign defines its own persistence, versioned from its first commit, with
  room for records it does not yet understand so that a mod's state and a later
  enhancement survive a reload.
- **`mercs_formats::save` stays read-only and stays specified.** It is what an
  importer reads, and it remains the corpus check on the format document.
- **A legacy import is a want, not a requirement**, and is scheduled no earlier
  than a career that can be written at all: read an original save, carry across
  what maps, and report what does not rather than guessing at it.
- **The Phase 4 exit gate drops "in compatibility mode."** It becomes: a new
  campaign can be played to completion without the legacy executable.

## Consequences

- **The campaign leg starts with a format decision rather than inheriting one**,
  which is work this ADR creates. It is the right place for it: the alternative
  is discovering the container's limits halfway through the MechLab.
- **A player cannot carry an original career across on the day the campaign
  lands.** Named so nobody is surprised by it.
- **The save-container document keeps its value.** It stops being a target and
  goes on being a specification of the original, which is what the importer and
  the archive research both need.
- **Byte-exact round-tripping is no longer owed to anybody**, so the reader's
  standing caveat stops being a debt.


## MECH chunk version 2, 2026-09-14

Milestone 5 appends an optional repair target to each MECH body: one boolean,
then eight front/rear/internal triples of signed i32 values when present.
The original v1 body prefix is unchanged. The reader accepts v1 without a target
and uses the archive fallback; v2 preserves accepted allocations across damage,
save/reload and repair. A pinned test regenerates the exact former fixture bytes
and checks the old fingerprint, and a separate round trip covers present targets.
The container version remains 1; the independently versioned MECH chunk advances
to 2. Earlier executables refuse that newer chunk as designed. This adds no
individual critical-loss or ammo-depletion persistence; those remain follow-ups.


M6 adds optional `CRST` v1 (256x256 straight RGBA, exactly 262,144 pixel bytes)
and repeatable `SALV` v1 recovery-input chunks. Existing CARE/MECH versions remain
unchanged. Absent chunks mean no custom crest/pending recovery. CRST rejects
duplicates, wrong lengths and newer versions; SALV bounds record count to 256,
reads each field with the existing cursor and rejects trailing bytes. Rolls are
stored once as 96 u16 values. The shell also preserves unknown chunks through
install/save, not only through the container's direct decode/encode round trip.

## MECH chunk version 3, 2026-09-14

Combat return adds an optional accepted component configuration for repair.
The encoder uses v3 only when this reference exists; otherwise it retains v2
and its established fixture bytes. v1/v2 continue to load. The v3 payload and
validation are specified in [Combat return](../behavior/campaign-combat-return.md).
The container remains version 1. Unknown unrelated chunks remain preserved.
This supersedes the historical critical-loss follow-up above; owner flights
remain in the review checklist.

## MECH chunk version 4, 2026-09-23

The linear mode's issue and reset keep a Mech only when the lab has committed
it: the original's primary `+0x994`, written by the lab accept and nothing
else. v4 carries it. After the v2 body it writes one boolean for whether a
repair reference follows, the reference if it does, and then one boolean for
the gate. The encoder writes v4 only for a Mech whose gate is set. Every other
Mech keeps its v2 or v3 bytes, so the pinned fixture is unchanged. v1 to v3
load with the gate clear. The container remains version 3. See
[contract progression](../behavior/campaign-contract-progression.md), *The
start definitions*.
