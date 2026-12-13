# ADR 0020: The campaign crate, and the save it writes

Implementation amendment, 2026-09-22: container version 3 adds mandatory
`HIST` v1 for presentation-only company totals, pilot service records, founding
metadata and dispatch history/read marks. Version 1/2 saves remain readable;
their missing history is marked incomplete and only the current dispatch is
seeded. Version 3 is refused by older clients so they cannot silently keep
stale history while changing the career. See [career records](../behavior/campaign-records.md).

- Status: **Accepted**, 2026-09-11, in milestone 1's commit, drafted the
  same day beside the campaign plan. `mercs-campaign`
  exists with the four lifetimes, the ruleset and the save as decided
  below; `mercs-shell` is milestone 3's. One thing the build added to the
  decision: `mercs-tool` gained `mercs-campaign` as a dependency for its
  `career-info` command, which is the readable view of the binary save, so
  the architecture test gained the new crate's row and one edited row.
- Builds on [ADR 0017](0017-career-save-format.md), which decided that the
  save is this project's own and left the design to this leg, and on
  [ADR 0019](0019-the-ruleset-switch.md), which requires a career to record
  what it was played under.
- Follows the crate discipline of [ADR 0006](0006-in-repository-rendering.md)
  and [ADR 0010](0010-windowing-layer.md): a kernel that depends on nothing it
  does not need, enforced by the architecture test.

## Context

All five campaign specifications are decoded and none is implemented. There
is no campaign crate. The original's career is one byte-packed record of
`0x2E63` bytes mixing four lifetimes, reached through one global pointer from
120 functions, and its container carries no version, no magic, no length and
no checksum. ADR 0017 declined to write that container and asked this leg for
a format with a version and room for records it does not understand.

Two crates in the workspace already hold the pieces the campaign plugs into.
`mercs_sim::result` produces the mission result block and the career handoff
as values with an encoding. `mercs_formats::save` reads the original's
container, read-only, and `mercs_formats::mek` parses the chassis
configuration a Mech is built from.

## Decision

### The crate

**`mercs-campaign` is the engine.** It depends on `mercs-formats` and
`mercs-sim` and on nothing else, internal or external. It holds the career's
four lifetimes as four separate types, every rule in the five specifications
as a pure function that returns a description of writes rather than performing
them, the shell's compiled catalogs transcribed, the campaign-definition graph,
and the save.

**`mercs-shell` is the flow between missions.** It depends on
`mercs-campaign`, `mercs-assets`, `mercs-formats` and `mercs-sim`, and on
nothing external. It holds the state machine of a session outside a mission
and a view-model per screen, each with the data it shows and the actions it
offers, none of which touches a toolkit. It produces a `Launch` value for the
client and consumes a `Debrief`.

**The client holds both.** `mercs-client` gains the two internal rows. No
existing row in the architecture test is edited.

The campaign-definition reader lives in `mercs-formats` as `campaign`, because
it is a bounds-checked reader over an archive resource. It retains every chunk
whose tag it does not name.

### The seam

The original's shell and simulation exchange four fixed-name files across a
process exit. This project exchanges two values across a function call and
keeps the ownership exactly: the simulation owns the result and the handoff
and never reads the career; the shell owns the career and never constructs a
result. The result block's encoding is kept as the fixture format and as a
lever that writes it to disk for a flight's debrief to be checked by hand.

### The save

**A tagged chunk container**: four-byte tag, `u32` length, body. A header
chunk carries the format version and the engine version that wrote the file.
Each chunk after it is versioned by its own tag. Unknown chunks are retained
as tagged spans and written out again unchanged. The writer is
byte-deterministic from the state, so a save can be fingerprinted in a test.

Two of the four lifetimes persist. The durable career persists in full. The
current contract persists as the definition's name, the offered half as
records, the generated offers as values rather than as seeds, the chosen
offer, and whether a mission is pending. Launch parameters are rebuilt from
the contract. Transient screen state does not persist; where a career resumes
is a campaign phase.

A ruleset chunk carries the preset and every individual setting of both the
ruleset group and the presentation group, as ADR 0019 requires, so a career
can say what it was played under including Custom.

Save points are after a career is created, after every settlement, and on
demand from any shell screen between contracts. Never inside a mission, never
with a result pending settlement. Named slots under the user's data directory,
`MERCS_SAVES` overriding, with an autosave slot the settlement writes.

**The legacy import** reads an original container through
`mercs_formats::save`, carries what maps, retains every neutrally named field
as an opaque chunk, and reports what it did not carry: the offer seeds, which a
different generator cannot interpret. It is a want, and the owner placed it
at the end of the project on 2026-09-11, once the rest is established and
its full scope is known.

## Why not a text format

`serde_json` would be readable, and `mercs-formats` already carries `serde`.
Retaining unknown fields through a typed round trip needs a pass-through map
on every struct, and forgetting one drops data silently, which is the failure
ADR 0017 exists to prevent. A chunk container retains what it does not
understand by construction. Readability is served by a `mercs-tool` command
that prints a save as JSON.

## Consequences

- The architecture test gains two internal rows and the kernels gain no
  dependency. `mercs-sim` still depends on nothing.
- A save written by a later version of this engine loads in an earlier one
  with its unknown chunks carried, and the reverse loads with defaults for
  the chunks it lacks. Both directions are tested from the first commit.
- A mod's state is a chunk with the mod's own tag, and survives a reload with
  no engine code that knows about it. Phase 5 inherits a format that already
  does what its schema-versioning item asks.
- The original's screen-id save hack, its one-shot corruption retry that
  returns success, and its salvage flag that can disagree with itself are not
  reproduced. Each is recorded in the container specification as a hazard,
  and the import reports rather than guesses when it meets one.
- The campaign records offers rather than seeds, so a legacy save's offer
  list is not carried across. ADR 0017 and the progression specification both
  say this is the price of not reproducing the generator bit for bit, and it
  is paid.


Implementation amendment, 2026-09-14: container version 2 adds mandatory DPLY v1
for durable deployment and settled-result continuation. Version-1 saves migrate
under the explicit rules in [campaign deployment](../behavior/campaign-deployment.md).
Older readers reject version 2; this prevents an older client silently ignoring
on-contract restrictions. Existing MECH/CARE/CONT payload versions are unchanged.

Implementation amendment, 2026-09-22 (random contracts): CONT v2 appends the
current mission snapshot and each offer's optional snapshot/refusal. Snapshots
hold the seed, year, employer, briefing and bounded named BWD resources. The
container remains version 3; CONT v1 is still emitted for contracts without this
data, preserving the v3 reference fixture. Older readers reject CONT v2 by its
known chunk version. CONT v1 random offers acquire snapshots when the board is
opened with the supported source catalog. Generation errors are retried after
loading a save; successful snapshots are never regenerated. Unknown unrelated
chunks keep their existing round-trip behavior.
