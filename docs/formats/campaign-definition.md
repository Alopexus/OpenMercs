# Campaign definition resources

Status: the resource's framing, every chunk the loader dispatches, each
chunk's record layout, the fields the header populates, the start
definitions for each shell mode, the random-contract naming rule and the
graph's shape are confirmed by a static read of the loader and a full-corpus
census; the meaning of two header words and three record words stays
neutrally named

This specification covers the archive resources a campaign is made of: what
one holds, how the shell reads it, and what the shipped set looks like as a
graph. What the shell does with the values afterwards, the successor
selection, the offers and the settlement, is in
[campaign contract progression](../behavior/campaign-contract-progression.md).

## Source identity

- Campaign/shell module: `MW2SHELL.DLL`
- Shell SHA-256:
  `3216B2F1FFD752796CBDCE831F1DE87EE4C969600FA92695DAC3AADCB25828D3`
- Main Titanium archive: `MW2.PRJ`
- Archive SHA-256:
  `1F4410C0B80F5AB62BFF64F1919B44E9123D8822365C4E77FD0D10A7FA178985`
- Campaign definition loader: preferred address `0x1006B879`
- Random-contract stub loader: `0x1006B689`
- Primary record builder from a `MEK` name: `0x10047700`
- Equipment classifier and index resolver: `0x1004A6C4`, `0x1004A6FE`
- Evidence types: `static`, plus a metadata-only census of every `BWD`
  resource in the archive

Addresses apply only to these exact hashes. No authored text, name or
record content is reproduced here; only offsets, strides, counts, scalar
constants, and the resource names that are the graph's edges.

## A definition is a `BWD` resource with a `CPGN` chunk

The loader fetches a definition **by name** from the `BWD` group and walks
its chunks from byte `0x0C` of the resource content, using the total size
the resource carries at `+0x04`. The twelve-byte head is the group's own
framing (the `BWD` tag, the size, and a word) and is not a chunk.

Every chunk is the ordinary framing: a four-byte tag, a `u32` complete size
including the eight-byte header, and a body. The loader advances by each
chunk's declared size **except for `CPGN`, after which it advances a fixed
`0xA0` bytes whatever the chunk declares**. A reader that trusts `CPGN`'s
size field walks past the rest of the definition and finds nothing; the
census below was written wrong that way once.

**The shipped archive holds 173 definitions**, every one carrying `REV`,
`DTBL`, `CPGN`, `SLST`, `FLST`, `MHLT`, `NEWS`, `PTLT`, `THLT`, `CTNT` and
`WNLT`; `SWNL` in 171, `SMHL` in 172, `EQUP` in 148 (149 chunks, `BET4CAM1`
carrying two) and `AMMO` in 117, one of them empty. The
loader dispatches on **thirteen** tags. An earlier count of fourteen in the
progression specification counted a comparison twice; the thirteen below
are every distinct constant the dispatch compares against. `REV` and `DTBL`
are not among them and fall through the default arm, which advances past
them.

## The thirteen chunks

| Tag | Body | Where it lands |
| --- | --- | --- |
| `CPGN` | the header, `0xA0` bytes | the career record's contract-scoped fields |
| `SLST` | `0x10`-byte resource names | the success successor list and its count |
| `FLST` | the same | the failure successor list and its count |
| `NEWS` | text | `campaign_news_text` |
| `CTNT` | text | `campaign_body_text` |
| `MHLT` | `0x18`-byte records | offered primary A, cloned to B |
| `WNLT` | `0x0C`-byte records | offered inventory X, as weapons |
| `EQUP` | `0x14`-byte records | offered inventory X, as equipment |
| `AMMO` | `0x10`-byte records | offered inventory Y, one record per unit |
| `PTLT` | `0x10`-byte resource names | offered personnel A |
| `THLT` | the same | offered personnel B |
| `SMHL` | `0x1C`-byte records | the contract's **salvaged Mechs**; `CAMP`'s are the starting ones |
| `SWNL` | `0x10`-byte records | the contract's **salvaged items**; `CAMP`'s are the starting ones |

`SMHL` and `SWNL` are the two lists the progression specification recorded
as a flagged lead, feeding globals outside the twelve serialized
collections. They are the career's starting hangar and starting inventory:
the new-career initialiser at `0x1006CBB4` moves every record in them into
the owned collections (a starting Mech into owned primary A with a clone
into B and a fresh identity; a starting item into owned X or Y by its
class) and then empties them. They are never serialized because by the
time a save is written they are empty.

**Corrected 2026-12-23**: that holds of `CAMP` alone. On every other
definition they are the contract's salvage, which the DOS release's shell
hands over after a win and Titanium's does not. See
[contract progression](../behavior/campaign-contract-progression.md), *What a
won contract hands over*.

### `CPGN`, the header

Dword indices are from the chunk's start, so index 2 is the first body
word. The loader reads:

| Chunk dword | Byte | Field |
| ---: | ---: | --- |
| 2 | `0x08` | `campaign_type_selector` |
| 3 | `0x0C` | `campaign_year` |
| 4 | `0x10` | `campaign_scalar_126` |
| 5 | `0x14` | `current_scenario_resource`, text, `0x10` bytes |
| 9 | `0x24` | `presentation_name_0`, `0x10` bytes |
| 13 | `0x34` | `presentation_name_1` |
| 17 | `0x44` | `presentation_name_2` |
| 21 | `0x54` | `presentation_name_3`, then overwritten from a module global that is empty in the shipped image |
| `0x19` | `0x64` | `contract_award_a` |
| `0x1A` | `0x68` | `contract_award_b` |
| `0x1C` | `0x70` | `expense_period_multiplier` |
| 29 | `0x74` | `presentation_name_5` |
| `0x21` | `0x84` | `objective_rate_kind_1` |
| `0x22` | `0x88` | `objective_rate_kind_2` |
| `0x23` | `0x8C` | `objective_rate_kind_4` |
| 36 | `0x90` | `presentation_name_4`; **the contract's faction**, see below |

The name at `0x90` is what the offer builder copies into an offer as its
faction, and it is compared against four faction names to choose the
card's colours. The name at `0x54` is written from the chunk and then
overwritten from the global at `0x100F94BC`, which is zero-length in the
shipped image, so the chunk's value never shows. The other presentation
names have no consumer found in this read.

### The record chunks

All records are little-endian and unaligned. A name is `0x10` bytes, NUL
terminated.

**`MHLT`, `0x18` bytes: a Mech for sale.**

| Offset | Type | Role |
| ---: | --- | --- |
| `+0x00` | name | a `MEK` resource name; the record is built from it by `0x10047700` |
| `+0x10` | `i32` | primary `+0x998`, neutrally `scalar_998` in the container spec; 0 or 1,000,000 in the corpus |
| `+0x14` | `i32` | primary `+0x9C3`, the unit's era year |

**`SMHL`, `0x1C` bytes: a Mech to hand over.** As `MHLT` with one more word:
`+0x10`, its chance out of a hundred, goes to primary `+0x9C7`, `+0x14` to `+0x998`, `+0x18` to `+0x9C3`.

**`WNLT`, `0x0C` bytes: a weapon for sale.** `+0x00` the shell weapon
table's row index (0 through 65), `+0x04` the stored value, `+0x08` the
introduction year. The value is then **overwritten** by the weapon table's
own purchase value at `+0x34`, or 10,000 when that is not positive; the
record's class byte is 0, its installed handle `-1`, its condition 100.

**`EQUP`, `0x14` bytes: an item of equipment for sale.** `+0x00` a refit
action catalog id (0 through 11), `+0x04` the value, then three words into
inventory `+0x0A`, `+0x0E` and `+0x12`, zero in the corpus; the class byte
is 2. The value is not overwritten.

**`AMMO`, `0x10` bytes: ammunition for sale.** `+0x00` the weapon row it
feeds, `+0x04` a **count**, `+0x08` the value, `+0x0C` the year. The loader
appends **one inventory record per unit of the count**, each with the
weapon row as its index, class 1, condition 100, and the value overwritten
by the weapon table's ammunition value at `+0x38`.

**`SWNL`, `0x10` bytes: an item to hand over.** `+0x00` an equipment code in the
critical-slot namespace, classified by `0x1004A6C4`: below 7000 a weapon
(index the code itself), 7000 to 9999 equipment (index resolved through
the 24-record catalog), 10,000 and above ammunition (index
`(code − 10000) / 10000`, a weapon row). Then `+0x04` its chance out of a hundred, `+0x08` the value,
`+0x0C` the year, laid into the record by class as the three chunks above
do, with the same value overwrite for weapons and ammunition.

**`PTLT` and `THLT`**: names of resources carrying a `PILT` or `TECH`
record, per [campaign personnel](../behavior/campaign-personnel.md).

## The start definitions, and the modes

The new-career initialiser loads one definition by name:

| Shell mode | Definition | Then |
| --- | --- | --- |
| 0, *Mercenary* | `NOVICE` | balance zero |
| 1, *Mercenary Commander* | `CAMP` | balance from `contract_award_a`; the five expense rates; the starting lists moved into the owned collections; `+0x239D` set, `+0x23A2` cleared |
| 2, instant action | `CAMP` | the scenario forced to `ran0scn1`; the starting Mechs moved in |

The two names are the main menu's own labels for the modes, recorded in
the design references.

## Random contracts

A definition whose name contains `RAN` is a random contract. The loader
takes the fourth character of the name as a digit and writes the scenario
as `ran<d>scn1` in place of the header's, so `RAN3CAM1` launches
`ran3scn1` and `RANACAM1`, whose fourth character is not a digit, launches
`ran0scn1`. **No `ran*scn1` scene exists in the archive.** Those scenes are
the random mission generator's, which is a simulation-side facility this
project has not recovered; a random contract can be offered and accepted
but cannot be launched until it is. After the walk, a `RAN` definition
also asks for a stub named `RND` plus its own tail, which would override
the scenario and the body text; **no `RND*` resource exists**, so the stub
loader finds nothing and the definition stands as read.
**Corrected 2026-12-20**: no `RND*` resource exists in the archive, but the
stub is not fetched from the archive. A second fetch, `0x10007E88`, reads
`<name>.BWD` from the current folder, and it alone is called for names beginning
`RND` and, from the loader's tail, for `RAN` names rewritten to `RND`. The
install tree's root holds one such file, `rnd0cam1.bwd` (908 bytes: scene
`ran0scn1.bwd`, faction `FREERASS`), which a `RAN0` contract would find; free
play's `RAN1cam1` would ask for `rnd1cam1.bwd`, which is not there. This
project does not read the loose file.

The archive holds 33 random definitions, `RAN0CAM1` through `RANVCAM1`,
each with its own successor lists back into the story.

## The graph

Every successor name of a reachable definition resolves to a definition,
compared without regard to case, with one exception: **`DEATH`**, the
failure successor of the last story contract, which the debrief tests for
by name and answers by ending the career rather than loading anything. One
unreachable definition, `MCC2CAM2`, names a `MCC3CAM2` that does not exist.

From `CAMP`, 110 definitions are reachable over both successor edges. From
`NOVICE`, 37 are, and none of the career's. The remaining 26 are reachable
from neither: `DEMO`, a set of single-definition scenarios whose scenes are
not in the archive (`ALADCAM1`, `CIRCCAM1`, `FLAMCAM1`, `FRONCAM1`,
`GRANCAM1`, `IMPECAM1`, `LADYCAM1`, `LUXOCAM1`, `MIRACAM1`, each naming a
scene of the same stem), and a few alternates (`IVA2CAM2`, `MCC2CAM2`,
`MCC4CAM2`, `MCC4CAM3`, `MASFCAM1`). Nothing in the module names them.

Twelve story definitions name a scene the archive does not carry beyond
the random ones: each of the nine single-definition scenarios above. Every
scene a reachable definition names assembles in this project's mission
assembler except the random ones.

## The named-scenario table

The 23-entry table at `0x100AB918` is a list of scene names. Free play
offers up to three whose completion flag is clear, and turns each into a
definition name by replacing its `SCN` with `cam`, so `mcc1SCN1` offers
`mcc1cam1`. It then offers three random contracts, all named `RAN1cam1`,
each under a fresh seed; the draw of `rand() % 9` beside them is computed
and never used, so the random slot of free play is always the first
random definition.

**Corrected 2026-12-20.** The builder (`0x1000A530`) writes the three random
contracts over the named ones: after copying the named names into slots 0 and
up it sets its counter back to zero (`0x1000A676`) and fills slots 0, 1 and 2
with `RAN1cam1` (`0x1000A766`). The original never offers a named scenario.
Thirteen of the 23 entries (10 to 22, `big1SCN1` to `mou1scn1`) make names no
definition of the archive or the install tree has; each of those scenes is
flown by one `MAS*` contract. The debrief marks an entry done
(`0x1001EDE1`, see [mission result](../behavior/campaign-mission-result.md)).
This project offers the named entries, the thirteen as their `MAS*` contracts,
by the owner's decision ([ADR 0297](../decisions/0297-free-plays-named-scenarios-are-marked-and-playable.md)).

## Legacy hazards

- The `CPGN` advance is fixed at `0xA0` and ignores the declared size. A
  reader must do the same, and must not trust the size for that chunk.
- `NEWS` and `CTNT` are copied by their declared size minus one into fixed
  `0x1000`-byte fields with no bound. The corpus stays inside it; a reader
  must check.
- The record chunks' entry counts are derived from the chunk size by
  integer division, so a trailing partial record is silently dropped.
  Reproduce the division and report the residue.
- `AMMO` expands a count into records with no bound on the count.
- **`BET4CAM1` ends in a chunk that declares past the resource.** Its last
  `EQUP` chunk declares 308 bytes with 12 remaining, so the loader reads
  fifteen equipment records from whatever follows the resource in its
  buffer and offers them for sale. A reader should stop at such a chunk,
  keep what came before it, and report the tail; the divergence is that
  the fourth contract offers 16 items of equipment rather than 31, fifteen
  of which were never authored.

## Reimplementation consequences

- Read a definition generically by tag, name these thirteen, retain the
  rest, and advance `0xA0` after `CPGN`.
- Model the starting lists as part of the definition and move them into the
  career at creation; do not serialize them.
- Carry an inventory record's class beside its index; `WNLT` and `AMMO`
  indices are weapon rows, `EQUP` indices are refit-action ids, and `SWNL`
  codes are classified first.
- Treat `DEATH` as a terminal edge, not a resource.
- Offer a random contract only when a random mission can be launched.

## Related specifications

- [Campaign contract progression](../behavior/campaign-contract-progression.md)
- [Campaign career state record](../behavior/campaign-career-state.md)
- [Campaign personnel](../behavior/campaign-personnel.md)
- [MechLab, store, bay and repair transactions](../behavior/campaign-lab-transactions.md)
- [MEK chassis configuration resources](mek.md)
- [`MW2.PRJ` archive](prj.md)
