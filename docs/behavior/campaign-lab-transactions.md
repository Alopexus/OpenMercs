# MechLab, store, bay and repair transactions

Status: the twelve live collections, the consumer-proven primary and inventory
field roles, all five reachable affordability gates, the customisation cost
expression, both valuation factors, the era modifier matrix, the repair
deficiency model and part sourcing, and the zero time delta are confirmed; the
A/B role assignment is now also confirmed and is **inverted** from the reading
an earlier revision recorded; several catalog fields and index namespaces remain
neutrally named

This specification covers every path in the campaign shell that moves money,
moves a record between the owned and offered collections, or mutates a stored
configuration. It is deliberately separate from campaign income: mission
payment and periodic expenses are documented in
[Mission result ingestion and career settlement](campaign-mission-result.md),
and the durable record that all of these paths debit is documented in
[Campaign career state record](campaign-career-state.md).


Implementation checkpoint, 2026-09-14: repair now also restores missing
components inside surviving sections, using a persistent accepted layout.
Prices and sourcing below are unchanged. See [Combat return](campaign-combat-return.md)
for the mission writer, partial-bin reload rule and MECH v3 repair reference.

## Source identity

- Campaign/shell module: `MW2SHELL.DLL`
- Shell SHA-256:
  `3216B2F1FFD752796CBDCE831F1DE87EE4C969600FA92695DAC3AADCB25828D3`
- Evidence types: `static`, plus read-only validation against locally installed
  career state
- Career root pointer: `0x100D3D58`
- Balance field: career record `+0x012A`

Addresses below are preferred virtual addresses and apply only to this exact
module hash. Analysis tools may split functions differently, so an address
names an entry point rather than a fixed extent. No original record content,
listing, or user-facing text is stored in the repository; only structural
offsets, strides, counts, scalar constants, and floating-point bit patterns are
cited.

| Preferred address | Role |
| --- | --- |
| `0x10011862` | customisation cost expression |
| `0x10011A36` | customisation revert |
| `0x10011C64` | customisation commit |
| `0x10011CE9` | MechLab accept/exit gate |
| `0x1004AD22` | derived-value recompute chain |
| `0x10004455` | equipment store buy, sell and repair |
| `0x10038EB7` | Mech bay buy and sell |
| `0x10037EFA` | Mech bay price preview |
| `0x10026DB4` | primary configuration valuation |
| `0x10026A1B` | era modifier |
| `0x1005EFD4` | Mech repair screen settlement |
| `0x1005C500` | armour/internal deficiency sum |
| `0x1005CF8C` | repair part sourcing and pricing |
| `0x1005EEF0` | repair preview rollback |
| `0x10049C6C` | store category view construction |
| `0x1000437B` | orphan repair routine, unreachable in this build |

## The twelve live collections

The shell keeps its records in module-level list objects, not inside the career
record. The career record holds only their **counts**. The pairing between a
list global and the count field that sizes it is what makes the serialized
container decodable; see
[Shell career save container](../formats/save-shell-career.md), which
independently establishes that the primary family is written as two complete
consecutive arrays sized by a single count, and that arrays A and B are paired
by the record identity at `+0x990` rather than by adjacency.

| Half | Family | List global | Count field |
| --- | --- | --- | --- |
| owned | primary A | `0x100CD118` | `+0x12E` |
| owned | primary B | `0x100CD10C` | `+0x12E` |
| owned | personnel A | `0x100CD124` | `+0x132` |
| owned | personnel B | `0x100CD128` | `+0x136` |
| owned | inventory X (non-ammunition) | `0x100CD134` | `+0x13A` |
| owned | inventory Y (ammunition) | `0x100CD138` | `+0x13E` |
| offered | primary A | `0x100CD11C` | `+0x142` |
| offered | primary B | `0x100CD120` | `+0x142` |
| offered | personnel A | `0x100CD164` | `+0x146` |
| offered | personnel B | `0x100CD168` | `+0x14A` |
| offered | inventory X (non-ammunition) | `0x100CD14C` | `+0x14E` |
| offered | inventory Y (ammunition) | `0x100CD150` | `+0x152` |

Both primary lists of a half share one count field, which is the structural
reason the container carries twelve arrays governed by ten counts.

The A/B suffixes on the primary family mean something specific: one record and
its mirror, associated by identity. **The same suffixes on the personnel
families do not.** Personnel A and personnel B have separate counts, separate
builders, different record sizes and different capacity gates, and the periodic
expense sums both, so treating them as a pair double-charges. See
[Campaign personnel](campaign-personnel.md). The inventory X/Y suffixes are a
third thing again, a class split. Three families, three different meanings for
adjacency.

The X/Y split of the inventory families is a **class** split, not a capacity or
overflow split: family X holds non-ammunition items and family Y holds
ammunition. Every transaction path below selects the family from the item class
before it selects the list, and no path migrates a record between X and Y.

Confidence: `confirmed` for the twelve globals, their count fields, and the
X/Y class split.

### Eight transient category views

Eight further list globals exist and are **never serialized**:

| Half | View | Global |
| --- | --- | --- |
| owned | energy | `0x100CD13C` |
| owned | projectile | `0x100CD140` |
| owned | missile | `0x100CD144` |
| owned | equipment | `0x100CD148` |
| offered | energy | `0x100CD154` |
| offered | projectile | `0x100CD158` |
| offered | missile | `0x100CD15C` |
| offered | equipment | `0x100CD160` |

The constructor at `0x10049C6C` builds them while the store screen is open. It
does not copy: it **empties** the master inventory list into the four category
views, so the master list and its views are never simultaneously populated. The
category assignment is a presentation partition of the same records.

This matters for a reimplementation in one specific way. A naive model that
treats the views as additional collections and sums assets across master plus
views will **double-count** the player's inventory while the store screen is
open, and will produce a different total the moment the screen closes. Model
the partition as a view over one owned collection, or reproduce the move
semantics exactly; do not model nine independent inventory lists.

Confidence: `confirmed` for the eight globals, their absence from the
serialized container, and the emptying behaviour.

## Live primary model

The in-memory primary record is `0x9D3` bytes, the same size and layout as the
serialized primary record. The offsets below are **consumer-proven semantic
roles** for areas that the container specification names neutrally: each one has
a recovered reader or writer in a transaction path documented here. Cross-refer
[Shell career save container](../formats/save-shell-career.md) for the
serialized names, and treat the two documents as describing the same bytes from
two directions.

| Offset | Type | Role | Container name |
| --- | --- | --- | --- |
| `+0x0200` | `i32` | chassis tonnage in hundredths of a ton | `scaled_value_200` |
| `+0x0204` | `i32` | consumed tonnage in hundredths | within `unknown_204` |
| `+0x020C` | `i32` | encoded engine selector | within `unknown_204` |
| `+0x0210` | `i32` | engine rating | within `unknown_204` |
| `+0x0214` | `i32` | engine mass in hundredths | within `unknown_204` |
| `+0x0218` | `i32` | three-bit engine mode mask | within `unknown_204` |
| `+0x021C` | `i32` | tonnage remaining **after the engine only** | within `unknown_204` |
| `+0x0228` | `i32` | heat-sink kind: `0` single, `1` double | within `unknown_204` |
| `+0x0268` | `i32` | ammunition tonnage in hundredths | within `unknown_204` |
| `+0x028C` | `i32[25]` | ammunition slot codes, `-1` empty | `code_array_28c` |
| `+0x02F0` | 14 × 8 bytes | weapon slots | `pair_table_2f0` |
| `+0x0364` | `i32` | selected body location, 0..7 | within `unknown_360` |
| `+0x0368` | `i32[8][12]` | critical slot codes, location-major, stride `0x30` | `table_368` |
| `+0x08E0` | 8 × `0x12` bytes | location records | `locations_8e0` |
| `+0x098C` | `i32` | assigned personnel handle, `-1` unassigned | `handle_98c` |
| `+0x0990` | `i32` | pair identity | `identity_990` |
| `+0x0994` | `i32` | set to 1 on both pair members at lab commit (`0x10011C64`, `0x10018E95`), 0 by the `MEK` builder; read only by the novice reset `0x1001C7CD` and issue `0x10049411`, which keep a Mech while it is positive | `gate_994` |
| `+0x099C` | text | chassis catalog key | `text_99c` |
| `+0x09A3` | text | unit designation | `text_9a3` |
| `+0x09C3` | `i32` | unit era year | `scalar_9c3` |
| `+0x09CC` | `u8` | pending-change flag | `unknown_9cc` |
| `+0x09CF` | `i32` | technology-base flag | `flags_9cf` |

Read 2026-09-13 with the recompute chain, and added here rather than left inside
`unknown_204` (see *The derived-value recompute chain*):

| Offset | Type | Role | Container name |
| --- | --- | --- | --- |
| `+0x0208` | `i32` | **remaining** tonnage in hundredths, `+0x0200 − +0x0204` | within `unknown_204` |
| `+0x0220` | `i32` | gyro mass in hundredths | within `unknown_204` |
| `+0x0224` | `i32` | cockpit mass in hundredths, always `300` | within `unknown_204` |
| `+0x022C` | `i32` | heat-sink mass in hundredths | within `unknown_204` |
| `+0x0230` | `i32` | heat-sink **critical slots** occupied | within `unknown_204` |
| `+0x0234` | `i32` | mass of one jump jet in hundredths | within `unknown_204` |
| `+0x0238` | `i32` | jump-jet mass in hundredths | within `unknown_204` |
| `+0x0240` | `i32` | alternate internal-structure flag | within `unknown_204` |
| `+0x0244` | `i32` | internal-structure mass in hundredths | within `unknown_204` |
| `+0x024C` | `i32` | armour type: `1` selects the ferro points-per-ton | within `unknown_204` |
| `+0x0250` | `i32` | armour mass in hundredths | within `unknown_204` |
| `+0x0258` | `i32` | armour-point ceiling | within `unknown_204` |
| `+0x025C` | `i32` | armour points currently allocated | within `unknown_204` |
| `+0x0260` | `i32` | weapon mass in hundredths | within `unknown_204` |
| `+0x0270` | `i32` | supercharger mass in hundredths | within `unknown_204` |
| `+0x0278` | `i32` | ammunition-protection mass in hundredths | within `unknown_204` |
| `+0x0280` | `i32` | walking movement points | within `unknown_204` |
| `+0x0284` | `i32` | running movement points | within `unknown_204` |
| `+0x0288` | `i32` | jump jets installed | within `unknown_204` |
| `+0x0988` | `i32` | supercharger mass in whole tons | within `unknown_984` |

**`+0x021C` is not the remaining tonnage and this document said it was.** The
engine routine sets it to `+0x0200 − +0x0214`, the chassis tonnage less the
engine alone, before nine other masses are known. The figure a screen must show
as *remaining* is `+0x0208`, written last. The row above is corrected in place
and the old reading is recorded in *Rejected interpretations*.

Two structural notes:

- The critical-slot table is location-major with a stride of `0x30`, so slot
  `s` of location `l` sits at `+0x0368 + l * 0x30 + s * 4`. Both the
  customisation cost expression and the valuation walk it in that order.
- `+0x0364` resolves the first half of the eight unattributed bytes the
  container specification records at `+0x0360`; four bytes at `+0x0360` remain
  unattributed by this surface. The selected body location survives a revert,
  which is why it is not part of the working configuration snapshot.

### Location record, stride `0x12`

| Offset | Type | Role |
| --- | --- | --- |
| `+0x00` | `i32` | internal structure |
| `+0x08` | `i32` | front armour |
| `+0x0C` | `i32` | rear armour |
| `+0x10` | `u16` | flag word; bit `0x100` set when CASE is installed |

Eight records tile `+0x08E0` through `+0x0970`. The transaction paths read
internal structure, front armour and rear armour; the CASE bit is read by the
repair part-sourcing path.

### A and B roles

**Array A is the live configuration. Array B is the mirror.**

An earlier revision of this document recorded the opposite assignment at
`probable` confidence, and named the discriminator that would settle it: the
mission launch parameter writer. That writer has now been traced, it reads the
A-side lists, and **the assignment is inverted**. Every consequence that was
conditioned on the old reading has been revised in place; nothing below still
depends on it.

The evidence is consumer-side, and no single item carries it alone:

- **The mission launch and actor-spawn file writer at `0x10052829` reads owned
  primary A (`0x100CD118`) and owned personnel A (`0x100CD124`).** It
  references neither B-side global. The configuration handed across the module
  boundary to the simulation is the A record, which is what "live" means.
- The MechLab working record is fetched from the **A** list at three sites:
  `0x10016428`, reached from `0x100172CA`, and `0x10018E95`, reached from
  `0x10019C07` and `0x10019E09`. The player edits A.
- The post-mission Mech-destroyed predicate `0x1004A391` is evaluated on the
  **A** record.
- B is created by **cloning A** at every creation site, through the clone
  routine at `0x10048D9E` with the primary stride `0x9D3`. A mirror is made
  from its original, not the other way round.
- The MechLab commit at `0x10011C64` references owned primary B (`0x100CD10C`)
  and not A. It deletes the matching B record and re-appends a clone of the
  edited A record. That is what regenerating a mirror looks like — and it is
  precisely why the earlier reading was reasonable and still wrong. "Only the
  commit writes B" is equally consistent with B being the live copy and with B
  being a mirror rebuilt at each commit; it does not discriminate.

A reference-closure measurement agrees with the same direction. The A-side
globals are read far more widely than the B-side ones:

| Global | Role | References | Functions |
| --- | --- | ---: | ---: |
| `0x100CD118` | owned primary A | 129 | 59 |
| `0x100CD10C` | owned primary B | 47 | 25 |
| `0x100CD124` | owned personnel A | 61 | 32 |
| `0x100CD128` | owned personnel B | 40 | 18 |

The reference counts are corroborating rather than decisive: a mirror that is
regenerated, serialized and freed will accumulate references too. The launch
writer is what settles it.

Confidence: `confirmed`, reproduced by two independent methods — a scan over
decompiled function bodies and a reference-manager closure over the four
globals.

Retain both members verbatim regardless. The mirror is serialized, so a reader
that discards it cannot round-trip a career, and the pair identity at `+0x990`
is the only correct way to associate the two.

## Inventory record

Each inventory record is `0x1A` bytes in both inventory families.

| Offset | Role |
| --- | --- |
| `+0x00` | catalog index within its class namespace |
| `+0x04` | stored currency value |
| `+0x08` | class: `0` weapon, `1` ammunition, `2` equipment |
| `+0x0A` | installed handle; set to `-1` when a class-0 item is sold |
| `+0x0E` | zeroed by the class-0 initialiser |
| `+0x12` | `100` for class 0, `0` for class 1 |
| `+0x16` | `100` for class 1; needs-repair indicator for classes 0 and 2 |

`0x16 + 4 = 0x1A`, which closes the record.

Three points carry weight for a reimplementation:

- **`+0x04` is the only field every pricing path reads.** Buy price, both sell
  credits, and the repair charge are all derived from this one stored value by
  a multiplication and a truncation. There is no per-item price lookup at
  transaction time; the catalog is consulted when the record is created, and
  the value then travels with the record.
- **`+0x16` is overloaded by class.** For classes 0 and 2 it is a
  needs-repair indicator where nonzero means damaged; for class 1 it is
  initialised to `100` and no transaction path tests it. Do not model it as one
  field with one meaning. The container specification independently records
  that this field is reset to `0` on every offered-to-owned move, which agrees
  with the reading here: a newly purchased item is undamaged.
- The catalog index at `+0x00` is namespaced **by class**. The same numeric
  index means a different thing for a weapon, an ammunition type, and an
  equipment item. A reimplementation must carry the class alongside the index
  and must not build one flat item table.

The container specification records a separate byte at `+0x09` that is nonzero
in a majority of the installed save's inventory records. No transaction path
documented here reads or writes it. That is a genuine gap between the two
directions of analysis, and it is recorded as an unknown rather than explained
away.

Confidence: `confirmed` for the class values, the pricing field, the sale
sentinel, and the needs-repair overload.

## Catalog provenance corrections

Two previously recorded catalog field meanings do not survive a consumer check.
The measured results are recorded in
Gameplay data provenance
and summarised here because the transaction paths are the consumers that were
searched.

- The refit-action catalog field at `+0x08` is a **critical-slot count**. The
  equipment store's dropship capacity check consumes it as a slot cost, which
  is a direct consumer and settles the meaning.
- The refit-action catalog field at `+0x0C` and the engine catalog field at
  `+0x0C` have **zero consumers** in this build. Neither is a purchase value in
  use. The engine price a player pays is computed arithmetically from chassis
  tonnage and engine rating in the customisation cost expression, never read
  from the engine table.

Both are measured zero-consumer results with a stated boundary: every reference
to those two ranges was examined in this module. They are not claims that the
fields are meaningless, only that nothing in the shipped build reads them.

## The derived-value recompute chain

Preferred address `0x1004AD22`. Read 2026-09-13; this document has named the
address since it was written and carried no account of the body. **It produces
the consumed tonnage the accept gate's first veto tests**, so until it was read
the veto could not be armed, and a reimplementation that supplied zero for the
consumed tonnage deleted the veto with nothing to notice it.

The chain itself is a dispatcher. It returns immediately on a null record and
otherwise runs eight routines in a fixed order, each taking the primary record:

| Order | Address | What it settles |
| ---: | --- | --- |
| 1 | `0x10046C10` | engine mass, rating, mode mask |
| 2 | `0x10046D82` | jump jets, and their cap |
| 3 | `0x10046E58` | weapon mass |
| 4 | `0x10046BFB` | heat-sink mass |
| 5 | `0x1004B147` | armour mass |
| 6 | `0x10046EC7` | the armour ceiling, and the trim that enforces it |
| 7 | `0x10047103` | ammunition mass |
| 8 | `0x10046E3B` | ammunition protection, then **the sum** |

Order matters in one direction only: the sum runs last, and the jump-jet cap
depends on the walking movement the engine settles. Nothing else reads a value
an earlier routine wrote.

### The sum, `0x10046928`

Eleven terms, all in hundredths of a ton, added in this order into `+0x0204`;
then `+0x0208` takes `+0x0200 − +0x0204`.

```text
consumed = engine        +0x0214
         + gyro          +0x0220
         + cockpit       +0x0224
         + heat sinks    +0x022C
         + jump jets     +0x0238
         + structure     +0x0244
         + armour        +0x0250
         + weapons       +0x0260
         + ammunition    +0x0268
         + supercharger  +0x0270
         + protection    +0x0278
remaining = +0x0200 - consumed
```

Nine of the eleven are written by the chain. **Two are not**: the supercharger
mass is written inside the record builder at `0x100481A3`, and the ammunition
protection is written by the sum's own routine before it adds. A caller that
runs the chain on a record whose supercharger field is stale therefore sums a
stale figure — the original runs the chain on the working record after every
edit, which is why it never observes this.

### The three rounding helpers

Every mass that is not already a whole number of hundredths passes through one
of three helpers, and which one is the whole difference between a figure that
agrees with the original and one that drifts by half a ton.

| Address | Rule |
| --- | --- |
| `0x100462C2` | round **up** to the next whole ton; exact multiples unchanged |
| `0x100462F7` | round **down** to a whole ton |
| `0x1004630C` | add `50`, then round down: round to the **nearest** whole ton, halves up |

### The terms

**Engine, `0x10046C10`.** The rating at `+0x0210` and the mass at `+0x0214` are
both table lookups on the encoded selector at `+0x020C`, from a 16-byte-stride
table at `0x100ABB88`, indexed by the selector modulo `10000`. A selector at or
above `10000` is the alternate engine: **its mass is halved**, and the mode mask
at `+0x0218` becomes `7` rather than `0` — all three bits, not a count. The
halved mass is then quantised by its own low two digits rather than by a helper:
below `25` it rounds down to the whole ton, below `75` it snaps to the half ton,
otherwise it rounds up. So an engine mass is always a whole or half ton.

**Gyro, `0x10046928`.** The engine rating divided by one hundred and rounded
**up** to a whole ton, through `0x100462C2`. The rating is divided and then
multiplied by the same constant before the conversion, which is a no-operation
and is how the source expressed a rating-to-tons ratio; the rounding does the
work.

**Cockpit.** A constant `300`. Three tons, on every chassis, with no test.

**Heat sinks, `0x10046BFB` into `0x10046AFB`.** It counts critical slots whose
code divided by fifty is `160` — the heat-sink family — across all eight
locations and twelve slots, into `+0x0230`. The **slot count is divided** to get
the sink count: by one when the kind at `+0x0228` is single, by two when it is
double on the Clan technology base, and by three when it is double on the Inner
Sphere base. Each sink is one ton. The routine also answers two out-parameters
with that count and with the count plus ten, which is the free allowance stated
elsewhere in this document.

**Jump jets, `0x10046D82`.** The mass of one jet at `+0x0234` is banded on
chassis tonnage: `50` below `5501` hundredths, `100` below `8501`, otherwise
`200`. The installed count at `+0x0288` is **trimmed down** to the walking
movement at `+0x0280` before the mass is taken, one jet at a time, each removal
going through `0x10046320`. The mass is the band times the surviving count.

The removal on this chain is **not the manual unfit transaction**. Verified
2026-09-13 while reviewing the engine control: `0x10046D82` passes
`8500 + current jump count` to `0x10046320`, then decrements the count. The
helper clears matching criticals and has no inventory-list consumer. Thus
downsizing an engine trims the highest numbered excess jets, without returning
stock and without consulting dropship capacity. A manual jet removal still
uses `0x100139A2` and returns its inventory record.

**Internal structure.** The chassis tonnage divided by ten, or by twenty when
the alternate-structure flag at `+0x0240` is set. Integer division, no helper.

**Armour, `0x1004B147` and `0x10046EC7`.** The mass sums the front and rear
armour of all eight location records, counting each only when positive, then
divides by a **points-per-ton** constant chosen by the armour type at `+0x024C`
and the technology base at `+0x09CF`, multiplies by one hundred, and truncates:

| `+0x024C` | `+0x09CF` | Points per ton | Constant |
| --- | --- | ---: | --- |
| not `1` | either | `16.0` | `0x10093B50` |
| `1` | `0`, Clan | `19.2` | `0x10093B60` |
| `1` | non-zero, Inner Sphere | `17.92` | `0x10093B70` |

The result is then rounded to the nearest **half** ton: doubled, passed through
`0x1004630C`, and halved by a signed shift that truncates toward zero.

Separately, `0x10046EC7` computes a point ceiling at `+0x0258` from the same two
flags — the multipliers there are `1.2` and `1.12`, which are those same three
figures expressed against the standard sixteen — and then **trims** the
allocation at `+0x025C` down to the ceiling one point at a time, cycling
locations through a module-level cursor, front armour before rear. The cursor is
a global and is not reset between records, so which location loses its first
point depends on where the previous trim stopped. That is a real ordering
dependence, not an artefact of reading: two identical Mechs trimmed in different
orders lose their points from different legs.

**Weapons, `0x10046E58`.** Fourteen weapon slots at `+0x02F0`, stride eight. A
slot that is not `-1` contributes the mass at its family's row in a 64-byte
stride table at `0x100AC0A0`, indexed by the code divided by one hundred.

**Ammunition, `0x10047103`.** Twenty-five bin slots at `+0x028C`. Every occupied
bin contributes exactly `100`, one ton, whatever it holds.

**Supercharger, `0x100481A3`.** Present only when the record carries an item of
family `7000`. Its mass is the chassis tonnage divided by twenty-five on the
Clan base and by twenty on the Inner Sphere base, rounded, and kept in **whole
tons** at `+0x0988`; the hundredths field at `+0x0270` is that times one
hundred.

**Ammunition protection, `0x10046928`.** Fifty hundredths — half a ton — for
every critical slot whose code divided by ten is `955`, and **only on the Inner
Sphere technology base**. On the Clan base the same slots weigh nothing, which
is why the field is zeroed before the loop that may never run.

### Movement, `0x10046AA1`

Not part of the sum, but written by the same chain and needed by the jump-jet
cap. Walking movement at `+0x0280` is the engine rating times one hundred
divided by the chassis tonnage in hundredths; running movement at `+0x0284` is
`(walk * 3 + 2) / 2`. A zero chassis tonnage is forced to `1` first, which is a
divide-by-zero guard and not a rule.

### Both mass tables were already transcribed

Stated because it was nearly missed. The engine table at `0x100ABB88` is the one
this repository already carries as `mercs_campaign::catalog::ENGINES`, 79 rows of
rating and mass in hundredths; its stride of `0x10` matches, with the rating at
`+0x00`, the mass at `+0x04` and the value at `+0x0C` the catalog already
records as having no consumer. The weapon-family table at `0x100AC0A0` is
`catalog::SHELL_WEAPONS`, 66 rows, and the chain reads the mass at the row's
first field. **Neither needs a corpus pass.** The selector the chain indexes with
is the one `lab::engine_selector` already computes.

### What this does not settle

### What the record builder derives, and how the sum was checked

The chain reads a primary record the builder at `0x10047700` fills from a `MEK`.
Five of its derivations were read 2026-09-13, and the last two are what made the
sum reconcile.

- **The chassis-key gate.** The builder copies the designation's first three
  characters to `+0x099C`, looks the chassis up, and **returns null when the key
  is not a row**. A `MEK` whose key does not resolve is never given a record: the
  aerospace fighters, the dropships and the tanks in the group are parsed by the
  simulation and refused here.
- `+0x0240`, the alternate internal structure, is set by a critical slot of
  family `9000` or `9001`; the structure is then a twentieth of the chassis
  rather than a tenth.
- `+0x024C`, the armour type, is set by a critical slot of family `9500` or
  `9501`, and is what selects the two heavier points-per-ton figures.
- **The alternate engine is a placement, not a code.** The builder asks
  `0x10048452(record, 7850, 1, 0)`: the engine family, in location `1`, the left
  torso. A standard engine's six criticals are all in the centre torso; the
  alternate spreads into the sides, two a side on the Clan base and three on the
  Inner Sphere's. Measured: a Commando has six engine criticals and all are
  centre; a Dire Wolf has ten, two in each side torso; an Awesome has twelve,
  three a side.
- **The heat-sink kind comes from the `MEK`'s own trailer.** `+0x0228` takes the
  second trailer word plus one, and anything not then `1` or `2` is forced to
  `2` — so the word is `0` for single sinks and `1` for double. It takes **three**
  values in the builder, not the two this document recorded. Checked: a Commando
  carries `0`, no sink slots and a cooling of ten; a Dire Wolf carries `1`,
  fourteen sink slots and thirty-four cooling, which is fourteen over the Clan's
  two a sink, plus the free ten, at two cooling each; an Awesome carries `1`,
  twenty-four slots and thirty-six, over the Inner Sphere's three. All three
  reconcile exactly.

The builder also writes `+0x022C` as `(cooling - 10) * 100` and the chain then
**overwrites it** from its own slot count. The two agree once the divisor is
right, which is what checked the divisor.

**How the sum is known to be right.** `every_shipped_mech_fits_inside_its_own_chassis`
runs it over the 212 configurations the builder would accept. 74 land on exactly
100% of their chassis and 207 of 212 fit, which is the shape an authored design
has: it spends its tonnage almost exactly. Nothing in this project produced that
invariant. The first implementation passed all six of its unit tests and put 143
of 291 over; the census is what found both faults.

Five remain over, by two to eleven per cent: three training variants, `senfastd`,
and one whose `MEK` tonnage disagrees with its chassis row.
- The supercharger's family `7000` is named by its constant, not by a catalog
  row; the item-placement predicate at `0x100484AF` was read only far enough to
  see which family it tests.
- The trim cursor in the armour ceiling is a module global whose initial value
  was not read. It only decides which location loses a point first when a
  configuration is over its ceiling, which the lab prevents at edit time.

## Primary configuration valuation

Preferred address `0x10026DB4`. This one routine produces the number that the
Mech bay uses for both buying and selling, and it is the only whole-unit
valuation in the shell.

```text
key = record[+0x99C]
row = first chassis catalog record whose key matches
base = row.base_value if a row matched, else 2000000
value = era_modifier(career_year, record[+0x9C3], base)

for loc in 0..7:
    if loc.front    >= 0: value += loc.front    * 625
    if loc.rear     >= 0: value += loc.rear     * 625
    if loc.internal >  0: value += loc.internal * 200

for loc in 0..7:
    for slot in 0..11:
        if code is installed equipment with a catalog row:
            value += row.purchase_value_per_critical

for each DISTINCT weapon or ammunition code present in the criticals:
    value += the catalog purchase value for that code, counted ONCE
```

The chassis catalog is at `0x100AAC58` with a stride of `0x28` and exactly 71
populated records. A key with no matching row falls back to a base of
2,000,000 rather than failing.

The comparison strictness differs between armour and internal structure: armour
contributes when the stored value is **at or above zero**, internal structure
only when it is **strictly above zero**. A location with zero armour still
executes the addition and contributes nothing; a location with zero internal
structure skips it. The observable difference is nil for the sum, but the
branch structure should be reproduced rather than normalised, because it is the
kind of detail that changes behaviour if a negative sentinel ever appears.

### The counting asymmetry

Installed equipment is valued **per critical slot**. Weapons and ammunition are
valued **once per distinct code**, via an explicit deduplication pass.

This is not a subtlety; it is the single largest source of divergence for a
reimplementation that assumes one consistent rule. A Mech carrying four
identical medium lasers is credited for **one** medium laser, while the same
Mech's three-slot gyro is credited **three times**. Reproduce both rules
separately and do not factor them into a shared "sum the criticals" helper.

Confidence: `confirmed` for the fallback, the two point rates, the two
comparison strictnesses, and the counting asymmetry.

### Era modifier

Preferred address `0x10026A1B`.

```text
result = ftol(base + base * factor)
```

`factor` is a `double` selected by a two-level jump table indexed by the career
year and the unit's era year, each first offset by 3025. The multiplication and
addition happen in floating point; `ftol` truncates toward zero to produce the
integer result.

| career \ unit | 3025 | 3039 | 3050 | 3055 | 3058 | other |
| --- | --- | --- | --- | --- | --- | --- |
| 3025 | 0.0 | +0.5 | +0.75 | 0.0 | 0.0 | 0.0 |
| 3039 | −0.1 | 0.0 | +0.5 | +0.75 | 0.0 | 0.0 |
| 3050 | −0.25 | −0.1 | 0.0 | +0.5 | +0.75 | 0.0 |
| 3055 | −0.5 | −0.25 | −0.1 | 0.0 | +0.5 | 0.0 |
| 3058 | **0.0** | −0.5 | −0.25 | −0.1 | 0.0 | 0.0 |
| other | 0.0 | 0.0 | 0.0 | 0.0 | 0.0 | 0.0 |

Use these exact bit patterns rather than decimal spellings, because the
recovered constants are `double` and a decimal source spelling can round
differently:

| Factor | `double` bit pattern |
| --- | --- |
| +0.5 | `3FE0000000000000` |
| +0.75 | `3FE8000000000000` |
| −0.1 | `BFB999999999999A` |
| −0.25 | `BFD0000000000000` |
| −0.5 | `BFE0000000000000` |

Two irregularities are load-bearing.

**The 3058/3025 cell.** Every other row follows a monotone depreciation
pattern: older equipment is worth progressively less as the career year
advances, and newer equipment commands a premium. In the 3058 row, the 3025
column would continue that pattern with a large negative factor. Instead its
case body is **empty**, so the initialiser value of 0.0 survives and a 3025-era
unit is valued at exactly its base in a 3058 career — more than the same unit
would fetch in a 3039, 3050 or 3055 career.

This is recorded as **reproduce-as-is**. The compiled behaviour is
unambiguous; the intent is not, and static analysis cannot resolve intent. A
reimplementation must emit 0.0 for that cell. Do not "repair" the table to
restore the pattern, and do not treat the anomaly as evidence that the rest of
the table is misread.

**The 3039 row range check.** Row 3039 admits a unit year when
`unit_year - 3025 <= 30`, while every other row checks `<= 33`. The two bounds
are genuinely different and must be reproduced separately.

Confidence: `confirmed` for the matrix, the bit patterns, the empty case body,
and the differing range checks.

## Customisation settlement

### The editing boundary, read 2026-09-13 before its screen

The earlier handover overstated the mutation recovery. The settlement below
was complete; the helpers behind the controls had not been specified.
The following additional reads are the basis for implementing those controls:

- `0x1001AA50` refuses removal of critical families 7300 through 7900. Other
  removals enter `0x100139A2`: the career-mode dropship-capacity check happens
  before mutation. `0x10013E40` clears **every occurrence of the exact item
  code**, not one cell. `0x10013F6F` removes and compacts its weapon record;
  `0x10013ED6` does the same for ammunition. One inventory record returns.
  Equipment return pricing (`0x1002694A`) starts at 10,000, then indexes the
  **critical-equipment** value column directly for inventory indices 1, 2, 5
  and 6. This is not the refit-action table: a returned single sink is 50,000,
  a double sink 10,000, CASE 10,000 and a jet 10,000. Preserve that namespace
  asymmetry rather than replacing it with the unused refit value column.
- `0x100147EF` checks career ownership before placement, refuses damaged stock,
  and dispatches by inventory class. `0x100158F5` assigns the first unused
  positive instance within the weapon's hundreds and limits the weapon list
  to fourteen. `0x10015485` fills empty criticals in order, skipping actuator
  positions whose baseline codes are 7251 through 7699. Arrow IV (classes 34
  and 65) may spill between the paired side torso and arm (1/4 or 3/5);
  other weapons must fit in one section. Failed placement restores the copy.
  `0x10014FE2` moves one matching inventory record to the pending list.
- Heat sinks occupy one slot when single, two when double on Clan chassis,
  three when double on Inner Sphere chassis. `0x10015A18` adds one sink and
  finds its unused instance. `0x10015AD9` adds a jet only below walking
  movement; jets may occupy torsos or legs, never the head or arms. CASE is
  intrinsic on Clan chassis; Inner Sphere placement permits one per section.
  MASC placement keeps the literal code 7000; it does not allocate an instance.
- `0x100123F3` / `0x10012516` and `0x1001257E` / `0x10012669` adjust front and
  rear armour one point at a time. Negative rear means there is no rear
  allocation. The location ceiling is nine for the head and twice the
  chassis-table internal value elsewhere; torso front and rear share it.
  Increasing one side when at the ceiling transfers a point from the other.
  The whole-Mech allocation control changes its allowance in half tons
  (`0x1001229C`, `0x100122E7`). The allocation and mass remain distinct during
  editing; the recompute chain settles the mass from allocated points.
- `0x100481A3` is **inside the record builder `0x10047700`**, not an independent
  placement routine. The earlier supercharger citation names a write within
  that builder. It is not evidence for a general-purpose placement helper.

Raw tool output stays under `ref_env/analysis/ghidra-agents/camp-01/logs/`.
The working configuration and pending inventory belong to the session; cancel
discards both, and only successful accept transfers them to the career.

The MechLab charges nothing while the player works. Placement, removal, armour
adjustment and engine changes all mutate a working copy in place, and the
entire settlement happens once, at the moment the player accepts and leaves.

### Further refit reads after the first screen review, 2026-09-13

These were the recovery notes before implementing conversion. The subsequent
implementation boundary below completes the remaining joins. Conversion is
not ordinary one-section placement.

- **Upgrade sinks (`0x10015CBE`).** Scan all 8 by 12 scratch slots, count and
  clear every code whose integer quotient by 100 is 80. Put that many double
  sinks in inventory, using inventory index 2's critical-table value. The
  routine adjusts the extra-sink mass using `max(engine_rating / 25 - 10, 0)`,
  recomputes, then changes the working sink-kind flag to 1. It converts the
  chassis even if no external sink was present; the converted sinks must be
  fitted again. There is no dropship-capacity comparison in this helper.
- **Downgrade (`0x10015EE3`).** Preserve the first slot of each sink instance
  in location-major order and clear its other slots across every location.
  Change the working sink-kind flag to 0. This is not the inverse of upgrade:
  it does not return all sinks to inventory. The dispatcher `0x100147EF`
  admits upgrade only from kind 0 and downgrade only from kind 1. The caller
  callbacks decrement the action row's displayed quantity in Commander mode;
  the action-list population and working-kind normalisation were the remaining
  joins, settled in the implementation boundary below.
- **Distributed armour/structure.** Dispatcher actions 7 and 8 choose literal
  codes 9500 and 9000, respectively, and request seven criticals for Clan or
  fourteen otherwise. `0x10012FBA` counts empty scratch slots across all eight
  locations and opens the assignment list only when enough exist.
  `0x1001340C` assigns one remaining critical to the first zero slot in the
  selected location. It is a repeated player choice, not automatic placement
  into the next section. The wrapper `0x10018C56` sets pending and the type
  flag only after every critical is assigned, then moves the first matching
  equipment record to the pending list in Commander mode. Its main screen
  accept handler is gated off while assignment is active.
- **Distributed removal (`0x10014153`).** During assignment, remove only the
  first exact matching code in the selected location and return one to the
  remaining counter. Outside assignment, clear the entire family using the
  quotient by ten, reset the type flag and return one inventory record (index
  8 for endo steel, 7 for ferro-fibrous). The outer manual-removal capacity
  gate still runs first.
- **A design's switches (OpenMercs, ADR 0286; the original has no design
  lab).** A design's working copy holds no kits, so its Whole Mech panel
  switches the armour and the structure in one edit each: on, the kit's 7 or
  14 criticals are reserved slots (tester feedback item 62), put one at a time
  in the first free slot of the centre torso, then the side torsos, the legs,
  the arms, never the head (within a rank the location with more free slots,
  the left of equals), refused when the locations but the head hold fewer
  free slots than the kit asks for; off, the family is cleared as the removal
  outside assignment clears it, and no kit comes back. Ferro-fibrous then sets
  the points allowance from the mass, and standard from the points, as the
  wrapper and the removal do. A career's lab refuses both edits.
- **A design's reserved slots make way (OpenMercs, item 62).** In a design's
  working copy every critical of the two families, a switch's or the stock
  configuration's, makes way. A placement or the XL engine is tried as it
  stands; only when that is refused for room is it tried again with the
  reserved slots lifted, and each then returns to its slot if still free,
  else to a free slot of its own location, else to the next free slot by the
  order above. Too few, and the edit is refused with the numbers ("Need 3
  slots. The Mech has 2 free besides ferro-fibrous armour's 14.") and nothing
  changes. Removing a part leaves them where they are. Taking one out by
  hand is refused and names the switch; a stored design's edits are done
  again with the removal clearing the family and putting the kit in the
  lab's stock, as before (`WorkingCopy::kind_cleared_by_hand`), which no
  design made since can hold.
- **A career's kit reserves its slots (OpenMercs, ADR 0295, both rulesets).**
  The kit is bought, stocked and charged as above, and fitting it places its
  7 or 14 criticals in one edit by the design's order (no assignment by
  hand; the kit leaves the stock as the last assignment takes it, Commander
  mode); they make way as a design's do. Taking one out by hand is refused;
  RETURN KIT on the Whole Mech panel is the removal outside assignment above
  (the family cleared, one kit returned, the capacity gate first). A
  co-op refit recorded before this is done again with its assignments and
  its removals by hand as made (`WorkingCopy::refits_assigned_by_hand`,
  `kind_cleared_by_hand`). A saved Mech holding fewer of a kind's criticals
  than its kit gives (the original's live record mid-assignment) loads with
  the reservation finished and the kit taken, or, without room, the kind
  cleared and the kit in the stock (`lab::finish_partial_refits`).
- `0x100160DA` opens dedicated controls for action 0 (engine) and action 9
  (armour allocation). Those rows are not ordinary critical equipment. The
  engine-type writer was still owed at this read and is recovered below;
  movement alone does not implement it.

Logs: `DecompileAddress.java-20260913-193509.log`, `-193546.log`, `-193829.log`,
`-194206.log`, `-194339.log`, and
`DecompileSymbolRefs.java-20260913-194037.log`, under the ignored camp-01 log
directory. Before implementing these, count their source item rows in a real
career and exercise both technology bases across shipped configurations.

### Refit implementation boundary settled 2026-09-13

The builder `0x10047700` finishes by subtracting one from its temporary sink
kind, clamping negative to zero. The working record therefore holds 0/1, as
the editing callbacks require. Writer `0x10048514` stores it directly in the
MEK trailer and writes cooling as `(extra_sink_tons + 10) * (kind + 1)`.
The earlier builder description only followed its temporary 1/2 state.
The same builder fills every scratch cell beyond the MEK's declared slot count
with -1 (lines 96?118). A zero in an inactive MEK cell is therefore not a free
slot. The first distribution census exposed this on `ani00std`: only four of
fourteen assignments were visible. Allocation and sink counts must operate on
the active MEK slice, not its twelve-cell storage array.
After changing sink criticals, derive cooling from their count and kind.
The zero-external-sink helper `0x10014703` permits fitting either kind and
changes the kind without a conversion kit when no external sink remains.

Read to the instruction on 2026-12-18, after a tester's report that doubles
would not fit on a Mech he had upgraded while singles still did:

- The helper takes the kind of the sink being placed. It scans the working
  copy's eight sections of twelve cells for any code from 8000 to 8099 and
  returns if it finds one; otherwise it writes its argument to the kind. That
  is its only write. It has two callers, both in the placement dispatch
  `0x100147EF`: the single-sink arm passes 0 and the double-sink arm passes 1.
  There is no confirmation, and the technology base is not tested; the base
  only chooses two or three slots for a double.
- After the helper, a single is refused when the kind is still double and a
  double when it is still single. Each refusal shows a message that names the
  remedy: the doubles must first be downgraded, or the singles first upgraded.
  With an external sink fitted the helper writes nothing, so these messages
  are what a mismatched sink meets.
- The career's stock gate comes before the helper: without a matching record
  in stock the placement returns with no message and no change.
- The placement's entry snapshots the kind and the two sink totals, and the
  exit for insufficient criticals restores them. A sink that finds no room
  therefore leaves the kind as it was.
- Nothing on this path stores a cooling of 10 or 20. Adding a sink recounts
  the cells from 8000 to 8049 and derives the mass from the count and the
  slots each sink takes.
- The upgrade kit `0x10015CBE` clears every sink cell, adds one loose double
  for each cell cleared and sets the kind to double. A Mech fresh from the kit
  therefore has no external sink, and the first sink placed decides its kind:
  **one single placed then turns it back to a single-sink Mech**, after which
  every double is refused until the kit is fitted again. This is the
  original's behaviour. **The lab departs from it** on the owner's decision of
  the same day (ADR 0285): placing a sink never changes the kind; a kit does
  in a career and a switch does in a design's working copy; and the fitted
  sinks are returned as what they were. Only a stored design's edits are done
  again as this section describes.

Not read: whether a placement can arrive with no section selected. In that
case the dispatch skips the placement and returns success with the kind
already written.

The manual-removal capacity check is not `slot_cost(returned_item)`.
`0x100139A2` passes the whole critical code to `0x10061C29`, which classifies
that value times 100 through `0x10061B13`. Almost every installed code therefore
takes a fallback cost of one. Codes 1..65 can hit a weapon-table row directly,
with the classifier's 28..30 gap. This is another namespace asymmetry; preserve
it even when the returned conversion kit costs zero inventory capacity.
The equipment branches for families 7050..7250 clear the exact code and return
without an inventory item. They were counted on the 212-Mech corpus: zero
occurrences. Their support is a static recovery, not an exercised corpus claim.

The lab entry `0x10016428` rebuilds owned equipment lists through `0x10049C6C`
and appends only actions 9 (armour) and 0 (engine), with no purchase value.
Conversions are owned inventory, supplied by the contract. Across all parsed
archive definitions: upgrade and downgrade each have 59 offered rows, ferro
and endo each 17, and there are no starting equipment rows. The callbacks
decrement displayed action quantity, but the upgrade/downgrade branches never
move the kit record to the pending list; the kit remains owned. Distributed
assignment does move one kit at completion. These are different transactions.

The engine toggle `0x10012D5B` writes literal 7850 into the first two slots of
right torso then left torso, using three when technology base equals 1. It
first calls manual removal for each occupied destination in that order.
Switching back clears exact 7850 codes throughout those two torsos and returns
no engine item. Movement/rating are unchanged by the type toggle. The original
ignores removal refusal and overwrites anyway; ADR 0025 records the guarded
default and comparison lever. A distributed refit is modal: the accept path
`0x10018E95` is unavailable until all assignments finish.

Supporting local logs are `DecompileSymbolRefs.java-20260913-200324.log`,
`RootFieldScan.java-20260913-200420.log`, `-200458.log`,
`DecompileAddress.java-20260913-200520.log`, `-200540.log`, and
`DecompileGrep.java-20260913-200601.log`, `-200720.log`.

### Cost expression

Preferred address `0x10011862`. The operation order below is the order the
legacy code performs and must be preserved exactly.

```text
crit_changes = 0
armour_delta = 0

for loc in 0..7:
    armour_delta += abs( (b.front - a.front) + (b.rear - a.rear) )
    for slot in 0..11:
        na = working critical code
        nb = baseline critical code
        if na != nb and not (na == 0 and nb == -1):
            crit_changes += 1

engine_term = 0
if working[+0x20C] != baseline[+0x20C]:
    K = 20000 if working[+0x20C] >= 10000 else 5000
    t = working[+0x210] * K          // IMUL performed first
    u = working[+0x200] / 100        // signed truncating divide
    engine_term = (u * t) / 75       // signed truncating divide

total = engine_term + crit_changes * 50000 + armour_delta * 625
```

All arithmetic is signed 32-bit. Both multiplications can wrap silently and
neither is checked. Both divisions truncate toward zero, which differs from
flooring for negative operands. The engine term's two divides are separated by
a multiply, so it is **not** algebraically safe to reorder them into a single
expression; `(u * (rating * K)) / 75` with `u` computed first is the recovered
form and a different grouping produces different results under truncation.

Two consequences deserve to be stated plainly, because both are easy to get
wrong and neither is intuitive.

**Armour traded between front and rear within one location is free.** The
absolute value is applied to the **sum** of the front and rear deltas, not to
each side. Moving ten points from rear to front in the same location yields
`(+10) + (−10) = 0`, and `abs(0) = 0`. A reimplementation that takes
`abs(front_delta) + abs(rear_delta)` charges 12,500 for an operation the legacy
build performs for nothing. This is a real, exploitable player-facing
behaviour, not a rounding artifact.

**The empty-slot exemption is asymmetric.** A slot whose working code is `0`
against a baseline of `-1` is exempt and costs nothing; the reverse — working
`-1` against a baseline of `0` — is a change and costs 50,000. The two codes
both represent an unoccupied slot, and the exemption covers only one direction.
Reproduce the condition literally as written above; a symmetric
"both mean empty" test diverges.

Confidence: `confirmed` for the operation order, the constants, the signedness,
both truncations, the summed absolute value, and the asymmetric exemption.

### Accept and exit gate

Preferred address `0x10011CE9`. The order is exact and each step can veto the
one after it.

1. If the pending-change flag at `+0x9CC` is not exactly `1`, return
   immediately. Nothing is prompted, nothing is charged, and leaving proceeds.
2. Prompt the player to confirm the change. **The dialog returns `0` for yes
   and `1` for no** — inverted relative to the usual convention, and a
   reimplementation that assumes nonzero means confirmation will invert the
   entire screen.
3. On no: revert via `0x10011A36` and leave. Nothing is charged.
4. On yes: run the derived-value recompute chain at `0x1004AD22` first, so the
   consumed and remaining tonnage figures are current before they are tested.
5. If chassis tonnage `+0x200` is less than consumed tonnage `+0x204`, display
   the over-tonnage message and **veto leaving**. The player stays in the
   screen with the edit intact and nothing charged.
6. If the shell is in career mode, compute the cost. When
   `balance < cost`, offer to undo: yes reverts and leaves, no **vetoes
   leaving** with the edit intact and nothing charged.
7. Otherwise commit via `0x10011C64`, display the amount charged, then
   subtract it from the balance, set the career dirty byte, and clear the
   pending-change flag at `+0x9CC`.

The commit writes only the B-side owned primary list and sets `+0x994` to `1`
on **both** members of the pair. Concretely it deletes the matching B record and
re-appends a clone of the edited A record, which is how the mirror is kept in
step with the configuration the player just changed. It is not a write of the
live configuration; the live configuration was mutated in place during editing
and is the A record.

Mode behaviour differs and is not cosmetic:

| Shell mode | Behaviour |
| --- | --- |
| 0 (novice) | commits free and silent; no cost is computed or displayed |
| 1 (career) | full path above |
| 2 (instant/random) | never routes here |

The three original user-facing messages on this path are an over-tonnage
notice, an undo offer when the balance is short, and a confirmation of the
amount charged. Their wording is not reproduced here; only their role in the
control flow is specified.

Note the ordering consequence: the cost is **displayed before the balance is
debited**, and the debit is unconditional once the commit runs. There is no
second affordability check between the two.

Confidence: `confirmed` for the gate order, the inverted dialog convention, the
two veto paths, the mode gating, and the commit's write set.

## Equipment store transactions

Preferred address `0x10004455`. One routine handles buying, selling and
repairing inventory items.

### Buy

```text
slot_cost = 1 if item is ammunition
            else the weapon catalog critical count for the item
if used_capacity + slot_cost > 200: refuse
price = trunc(item[+0x04] * 1.0)
if balance < price: refuse
balance -= price
move the record offered -> owned, selecting X or Y by class
```

Capacity is checked **before** affordability. The capacity limit of 200 is the
dropship's carrying capacity expressed in critical slots, and ammunition costs
exactly one slot regardless of the weapon it feeds.

**This project's capacity is 4,000 slots, in both presets** (decided
2026-12-23), one constant,
`career::DROPSHIP_CAPACITY_SLOTS`, for the store, the MechLab's removals, the
kits and the salvage screen's hold. It is as high as the co-operative lobby
allows: a player's Mechlab is sent the whole inventory in one record of at most
64 KiB, 4,368 items at fifteen bytes. A save has no such bound (a chunk an item).
The screens show the slots used and no longer a figure they are out of; a refusal
names it. The salvage screen's eighteen parts of a category a visit are
unchanged.

### Sell

Selling is not a simple inverse, and one branch destroys player property.

```text
if the selection is non-ammunition and undamaged:
    scan the owned list for a DAMAGED duplicate of the same item
    if one is found, sell THAT record instead of the selected one

credit = trunc(item[+0x04] * 0.6f)   if undamaged
       = trunc(item[+0x04] * 0.15f)  if damaged
balance += credit

if the sold record is non-ammunition AND damaged:
    free the record; it does NOT return to the offered list
else:
    move the record owned -> offered
```

The damaged-duplicate substitution means that selecting an intact item can sell
a damaged one at a quarter of the price. A reimplementation that sells the
selected record will produce a different credit and leave different inventory.

The disposal branch is the sharper hazard: a damaged non-ammunition item is
**permanently removed from the game**. It cannot be bought back, because it
never reaches the offered list. Ammunition always returns to the offered list
regardless of its stored condition value.

When a class-0 record is sold, its installed handle at `+0x0A` is set to `-1`.

### Repair

```text
if the selection is ammunition: refuse
busy-wait approximately 150 ms
scan the owned list for the LAST damaged record matching the selection
cost = trunc(last_match[+0x04] * 0.15f)
if balance < cost: refuse
balance -= cost
clear last_match[+0x16]
```

**Milestone-5 discrepancy resolved, 2026-09-14.** A fresh read-only disassembly
of this hash's live callback confirms the gate. `0x10005027` loads the **last
match** pointer and `0x1000502A` reads its stored value at `+0x04`; the multiplication
at `0x1000502D` uses the 15% constant. `0x10005058` compares the signed balance
with that computed cost, and `0x1000505B` branches on **greater or equal** to the
condition clear at `0x10005074` and debit at `0x10005087`. The short-balance branch
returns through the refusal path without clearing or debiting. The callback's
case-9 decompilation agrees. Thus the affordability table was correct; the old
pseudocode and matrix had omitted a gate. The Rust implementation also incorrectly
priced the selected copy rather than the last damaged match. Both are corrected,
with unequal-value duplicates, cost-minus-one, equality and no-write tests.
Local read-only output: `out/m5-recovery.log`; no original listing is distributed.

Three details matter.

**The scan takes the last match, not the first.** With several damaged copies
of the same item, repeated repairs proceed from the end of the list. The order
is observable through subsequent sale prices.

**The stored value is unchanged by repair.** Repairing an item costs 15% of its
stored value and restores its condition, but `+0x04` is never rewritten, so the
item's subsequent sale credit is the full undamaged 60%. Repair-then-sell is
therefore profitable relative to selling damaged: 15% spent to convert a 15%
credit into a 60% one.

**The busy-wait is a defect, not a feature.** The 150 ms delay is implemented
as a spin against a millisecond timer using an unsigned comparison that does not
account for the counter's approximately 49.7-day wraparound. If the wait begins
close enough to the rollover, the comparison never becomes satisfied on the
expected side and the loop does not terminate promptly. Record this as a defect
to avoid. A reimplementation should either omit the delay or implement it with
wrap-safe arithmetic; it must **not** reproduce the unsigned comparison. This
is one of the few places in this surface where the recommendation is to
diverge, and the divergence is deliberate.

Confidence: `confirmed` for the capacity rule, both credit factors, the
damaged-duplicate substitution, the permanent disposal branch, the last-match
scan, the unchanged stored value, and the unsigned wait comparison.

### SELL and REPAIR on the row picked (OpenMercs, Enhanced, 2026-12-23)

[ADR 0336](../decisions/0336-a-damaged-part-is-repaired-only-where-it-is-paid-for.md). Under Enhanced and a custom ruleset
SELL sells the copy on the row picked: an intact one at 60%, back to the market, a damaged one at 15%, scrapped. REPAIR
mends the damaged copy picked at 15% of its own value, and is refused on an intact row ("This copy is intact."). SELL
FIVE and the pad's quantity window stay on the row too. Classic keeps the two routines above, with their texts.
`Shell::sells_the_picked_copy` decides; the transactions are `lab::store_sell_picked` and `lab::store_repair_picked`.

### BUY FIVE, SELL FIVE and the details (an addition, 2026-12-19)

The original store buys and sells one record a press. **BUY FIVE** and
**SELL FIVE** (`Shell::transact_stock_up_to` with `STOCK_MANY`) are an
addition above it, under Classic and Enhanced alike: up to five presses of
the single transaction on the selected row, one after another, each with the
routine above and its own price, so five of them leave the career exactly as
five BUY ONEs or SELL ONEs would (under Classic a SELL FIVE on an intact row
sells damaged duplicates first). They stop at the first refusal (funds, storage),
when the row's last record has gone, or at a sale that ends the session, and the notice says how many of five
were taken and why. With none possible the refusal is the single action's.
The quote shows how many the button would take and what they come to.
Mercenary mode refuses both, as it refuses one. No repair has a FIVE.

**A pad walks off the list onto the commit first** (2026-12-20). On the
touch frame the bar holds OPEN MECHLAB, REPAIR ONE, the FIVE and the readout
under the list (x 264 to 640) and the commit at its right (x 760 to 936). A
pad step keeps to the column it walks, so Down from the list's last row
stopped on BUY FIVE, on SELL FIVE, or on REPAIR ONE for a damaged owned row,
and never on BUY ONE or SELL ONE. The bar now names its commit as the stop a
step from the list enters on (`ui::pad_panel_entered_at`), as the panel jump
(RT) already did. The FIVE is one Left from there. When the commit is greyed
the step keeps its own stop. The desktop store already walked onto BUY ONE
and SELL ONE and is unchanged, and no button moved.

A store row is every equal record, and stands where its first one does. The
shell therefore takes the row's **last** copy: the original's own index is a
record's, and the copies are equal, so the career is the same, but a row whose
copies stand apart (one sold back goes to the market's end, and 13 of the 173
authored markets open with such a row) keeps its place until its last copy
goes. When the selected row does move, as when a repaired copy joins its
intact row, the list scrolls to it.

The store's **details** for a selected weapon or its ammunition are the
shell's weapon table's figures (`catalog::SHELL_WEAPONS`), in the order of
the original's own weapons table (`0x10002C8B` on formats Heat, Damage, the
minimum, the two bands, the maximum, Mass, Crit and Ammo, each a bare number
or `-`), after the technology in the Mechlab's words. The original prints no
unit: its minimum and bands are tabletop hexes (the LRM's 6, 7 and 14) and
its maximum is metres (BattleTech's long range at thirty metres a hex, see
[weapons and projectiles](weapons-and-projectiles.md)). The store shows the
table's maximum in metres and, where the simulation applies one, the
simulation's own minimum, in whole metres: the record's gate in
`mercs_sim::weapon_catalog` (`+0x4C`), which no weapon pace changes, so both
presets read the same. That is thirty metres on every LRM, Clan and Inner
Sphere, and on the Clan SRMs and Streaks, whose table rows hold no minimum;
none on the Gauss rifles, autocannons and PPC, whose table rows hold two to
four hexes the simulation never applies; and none on the Streak SRM 2, whose
quarter-metre gate rounds to nothing. An LRM 20 reads "630 m, minimum 30 m".
The table's maximum and the simulation's offered range differ on 38 of the
66 rows (33 of the 35 Clan rows, the Gauss rifle, both infernos, the Arrow IV
and the anti-missile system, which the table gives no maximum); the store
keeps the table's.

## Mech bay transactions

Preferred address `0x10038EB7`, with price preview at `0x10037EFA`.

### Buy

```text
if owned_primary_count == 12: refuse           // equality, not >=
price = valuation of the A record
if not (price <= balance): refuse              // FPU compare
balance -= trunc(price * 1.0)
move both pair members offered -> owned
set +0x98C = -1 on both members
identity = career[+0x15E]; career[+0x15E] += 1
stamp identity into +0x990 on both members
```

The hangar gate is an **equality** test against 12, not a bound. A count that
somehow exceeds 12 passes the check and the purchase proceeds. Reproduce the
equality; a `>=` bound is a different function on out-of-range input, and the
count is not otherwise constrained.

The affordability comparison is performed on the FPU rather than in integer
arithmetic. It proceeds when the price is less than or equal to the balance,
so an exactly affordable purchase succeeds, in agreement with every other
reachable gate.

A **new** identity is allocated from the career identifier counter and written
to both members. The pair does not retain whatever identity it carried in the
offered lists. This is what keeps the A/B pairing key unique across the owned
half, and it is why the counter in the installed save exactly accounts for
every identity present.

Both members have their assigned-personnel handle cleared to `-1`, so a
purchased Mech arrives with no crew.

### Sell

```text
credit = trunc(valuation_of_A * 0.6f)
balance += credit
move both pair members owned -> offered
set the matching personnel-A entry's +0x20 to -1
```

The personnel side of the sale clears the assignment from the crew record
rather than from the Mech record, using the personnel family A field at
`+0x20`. That field holds the assigned pair's **identity**, matched against
primary `+0x990`, not an array index; see
[Campaign personnel](campaign-personnel.md).

### Both paths value the A record

Buy and sell both call the valuation on the **A** member, which the settled A/B
assignment identifies as the **live** configuration. **A customised Mech
therefore sells at its customised value.** Every credit the player earned by
installing expensive equipment is returned at the sale factor, and every point
of armour bought in the lab is visible to the sale price.

An earlier revision of this document drew the opposite conclusion from the same
arithmetic, because it read A as a stock reference copy. The arithmetic never
changed; only the interpretation moved, which is exactly what the earlier
revision predicted would happen if the launch writer turned out to read A. It
does, so the consequence is inverted here.

The mirror is the thing that is never valued. B is regenerated from A at each
commit, so it can never diverge from the configuration that was priced, and no
valuation path reads it.

### Preview agrees with commit

The price preview at `0x10037EFA` uses the identical valuation and the identical
`1.0` and `0.6f` factors as the commit path. Preview and commit therefore agree
by construction. A reimplementation should share one function rather than
maintaining two, which is the opposite of the advice for the affordability
gates.

Confidence: `confirmed` for the equality gate, the FPU comparison direction,
both factors, the identity allocation, the handle clears, and the
preview/commit agreement.

## Repair screen and part sourcing

Preferred address `0x1005EFD4`. This screen restores damage to an owned Mech and
is structurally unlike every other path here.

### Deficiency model

```text
cost = deficiency(snapshot, reference) - deficiency(working, reference)
if cost < 0: cost = 0        // clamped in the CALLER only
```

The deficiency sum at `0x1005C500` is:

```text
d = 0
for loc in 0..7:
    d += ((ref.front - cur.front) + (ref.rear - cur.rear)) * 625
    d += (ref.internal - cur.internal) * 200
```

There is **no absolute value anywhere in this sum**. That is the deliberate
opposite of the customisation cost expression, which applies `abs` to its
per-location armour delta. The two expressions look superficially similar,
share the 625 constant, and walk the same locations, and they must **not** be
unified. Repairing is directional: restoring armour reduces the deficiency,
and armour above the reference reduces it further, producing a negative
contribution that offsets other locations.

The clamp to zero lives in the caller, not in the deficiency routine. A
reimplementation that clamps inside the sum will get different results whenever
one location's surplus should offset another's deficit.

### The zero-cost stall

When the computed cost is exactly zero, the balance is untouched **and the
pending flag is not cleared**. The consequence is that the screen prompts again
on the next attempt to leave, and continues to do so.

This is a genuine legacy behaviour, reachable whenever a repair selection
happens to net to nothing. It is recorded here so that a reimplementation
neither reproduces it by accident nor removes it by accident; the choice should
be deliberate and recorded.

### Preview mutates durable state

Every other path in this specification computes its preview from a copy. This
screen does not. Selecting parts for repair **moves records out of the durable
owned inventory** into pending lists, and correctness depends on the explicit
rollback at `0x1005EEF0` running on every abandonment path.

This is the only place in the whole transaction surface where a preview touches
durable state, and it is therefore the only place where an interrupted or
crashed session can leave the career in an inconsistent state. A
reimplementation should invert the ownership — compute against a copy and commit
once — and record that inversion as a deliberate divergence, because the legacy
structure has no safe reproduction.

### Part sourcing and pricing

Preferred address `0x1005CF8C`. Three distinct families with three different
rules:

| Family | Consumed from inventory | Charged |
| --- | --- | --- |
| weapons and ammunition | yes | **no — priced at 0** |
| heat sinks, jump jets, CASE | yes | yes, at the equipment catalog price |
| all other equipment | no | yes, at the equipment catalog price |

Weapons and ammunition are free but must be **in stock**; the player pays with
inventory rather than with money. Heat sinks, jump jets and CASE are charged
**and** consumed, so the player pays twice. Everything else is charged with no
stock requirement, so it can always be fitted given money.

Three families, three rules. Do not collapse them, and in particular do not
assume that "consumed from inventory" and "charged" are mutually exclusive.

Milestone-5 caller closure also confirms that `0x1005C500` includes a critical
comparison walk after each section's armour/structure terms, delegating to
`0x1005C922`. `0x1005ECB2` takes the snapshot/working difference of that full
routine and settlement clamps the complete result. The earlier deficiency
pseudocode above describes only the armour/structure component implemented by
`lab::deficiency`; the section transaction adds recovered equipment charges before
the final clamp. Do not clamp the armour component first and lose surplus offsets.
The bulk caller sources equipment per critical cell; weapons/bins use the
all-code restoration helper. Read-only local logs: `out/m5-repair-details.log`
and `out/m5-repair-grouping.log`.

Confidence: `confirmed` for the deficiency expression, the absence of `abs`,
the caller-side clamp, the zero-cost stall, the durable preview mutation, and
the three sourcing families.

## Transaction matrix

Money deltas are signed from the player's perspective. Every time delta is
exactly zero; see the section below.

| Action | Inputs | Validation order | State writes | Money delta | Time delta | Failure behaviour | Confidence |
| --- | --- | --- | --- | --- | --- | --- | --- |
| lab customisation accept | working and baseline primary records, balance, shell mode | pending flag → confirm prompt → recompute → tonnage → affordability | B-side owned primary record; `+0x994 = 1` on both members; `+0x9CC` cleared; career dirty byte | `−cost` from `0x10011862`; zero in novice mode | 0 | tonnage failure and short-balance refusal both **veto leaving** with the edit intact; nothing charged | confirmed |
| lab customisation revert | baseline primary record | none | working record restored; selected body location at `+0x364` preserved | 0 | 0 | not applicable | confirmed |
| store buy | offered inventory record, used capacity, balance | capacity → affordability | record moves offered → owned, family by class | `−trunc(value × 1.0)` | 0 | silent refusal; no state change | confirmed |
| store sell | owned inventory record, owned list | damaged-duplicate substitution → class and condition branch | record moves owned → offered, **or is freed** when damaged and non-ammunition; `+0x0A = −1` for class 0 | `+trunc(value × 0.6f)` undamaged, `+trunc(value × 0.15f)` damaged | 0 | not applicable; the sale always completes | confirmed |
| store repair | owned inventory record | ammunition rejection → busy-wait → last damaged match | `+0x16` cleared; `+0x04` **unchanged** | `−trunc(value × 0.15f)` | 0 | ammunition is refused before anything else happens | confirmed |
| bay buy | offered primary pair, owned count, balance | hangar `count == 12` → FPU affordability | both members move offered → owned; `+0x98C = −1` on both; new identity from career `+0x15E` stamped into `+0x990` on both | `−trunc(valuation(A) × 1.0)` | 0 | silent refusal; no state change | confirmed |
| bay sell | owned primary pair, matching personnel-A entry | none | both members move owned → offered; personnel-A `+0x20 = −1` | `+trunc(valuation(A) × 0.6f)` | 0 | not applicable | confirmed |
| bay price preview | offered or owned primary pair | none | none | 0 | 0 | not applicable | confirmed |
| Mech repair commit | snapshot, working and reference configurations, owned inventory | deficiency difference → caller-side clamp | working configuration; owned inventory consumed for weapons, ammunition, heat sinks, jump jets and CASE | `−cost`, never negative | 0 | at zero cost the balance is untouched **and the pending flag is not cleared**, so the prompt recurs | confirmed |
| Mech repair abandon | pending lists | none | rollback at `0x1005EEF0` returns records to owned inventory | 0 | 0 | correctness depends on the rollback running on every path | confirmed |
| periodic expense | career rate fields, owned counts, personnel lists | **no gate** | balance only | `−total`; see the ingestion spec | 0 | none; the balance is driven negative | confirmed |

## Affordability

Every **reachable** affordability gate in this surface refuses only when the
balance is strictly less than the cost. An exactly affordable action therefore
**succeeds everywhere**.

| Path | Address | Recovered shape | At `cost == balance` | Reachable |
| --- | --- | --- | --- | --- |
| MechLab customisation | `0x10011CE9` | refuse if `balance < cost` | allowed | yes |
| store buy | `0x10004455` | proceed if `balance >= price` | allowed | yes |
| store repair | `0x10004455` | proceed if `balance >= cost` | allowed | yes |
| Mech repair screen | `0x1005EFD4` | refuse if `balance < cost` | allowed | yes |
| Mech bay buy | `0x10038EB7` | FPU compare, proceed if `price <= balance` | allowed | yes |
| orphan repair routine | `0x1000437B` | `cost < balance` | silent no-op | **no — dead code** |
| periodic expense | see ingestion spec | no gate at all | drives the balance negative | yes |

The three surviving shapes — `balance < cost` refuses, `balance >= price`
proceeds, and an FPU `price <= balance` proceeds — are the same predicate
written three ways. They agree at the boundary and at every other point.

This resolves an apparent inconsistency recorded in earlier work, which
compared the lab gate against the orphan routine and concluded that the shell
disagreed with itself about exact affordability. It does not. There was one
live shape and one dead one.

A reimplementation may therefore use a single shared affordability predicate for
all five reachable gates. That is a **change from the earlier guidance**, which
warned against unifying them. The unification is safe precisely because the dead
path is dead; it would not be safe if `0x1000437B` were reachable.

The periodic expense remains outside this rule: it has no gate at all and can
drive the balance negative. The balance is signed and is never clamped.

Confidence: `confirmed` for all five reachable shapes and for their boundary
agreement.

### Why the orphan routine is dead

Two independent measurements are required, and **neither alone is sufficient**.

**Its reference closure is empty.** The routine at `0x1000437B` has zero
references and zero referencing functions. For comparison, control functions
measured in the same module return 4 references across 3 functions, 2 across 2,
and 4 across 1. The empty closure is what rules out **direct calls**: nothing
in the image transfers control to it by a direct call instruction.

**Its address appears nowhere in the image as an embedded constant.** A search
of the whole image for the address value finds no occurrence. That is what
rules out **indirect dispatch**: a function pointer stored in a table, a vtable
slot, or a computed target must materialise the address somewhere as data, and
it does not.

The reason both are needed is that a direct call encodes a **relative
displacement**, not an absolute address. Several confirmed-live functions in
this module likewise have no embedded address, so the absent constant alone
proves nothing about reachability. Conversely, an empty direct-reference
closure alone would leave indirect dispatch open. Together the two results close
both routes.

Confidence: `confirmed` that the routine is unreachable in this build. This is
a build-specific result: it says nothing about other editions, and an
investigation against a different module hash must repeat both measurements.

## Time is always zero

**No transaction in this surface advances the campaign calendar.**

This is a writer-closure result with a stated boundary, not an absence of
search. The campaign year at career `+0x0122` has four references in this
module and exactly **one** writer, which lives inside the campaign definition
loader. No lab path, no repair path, no store path and no bay path writes it.

The corollary is that the following do not exist anywhere in this surface:

- repair duration;
- refit or customisation duration;
- a pending-work or work-order queue;
- a scheduled completion time or any deferred effect.

Every transaction is instantaneous and complete when its commit returns. The
only pending state that exists is the repair screen's part-selection lists,
which are within-screen state rolled back on abandonment, not scheduled work.

A reimplementation must not introduce a time cost for repair or refit as a
"missing feature". It is not missing; the legacy build settles every
transaction at once, and adding a duration changes campaign pacing in a way
that no original behaviour supports.

The boundary of this claim: the writer closure was measured for career
`+0x0122` in `MW2SHELL.DLL` at the stated hash. It does not speak to any
calendar the simulation module may keep for its own purposes, which is a
separate boundary.

Confidence: `confirmed`.

## Preview versus commit ownership

Six of the seven interactive paths follow the same discipline: previews are
computed from copies, and durable state changes only at commit.

| Path | Preview computed from | Durable state touched before commit |
| --- | --- | --- |
| lab customisation | a working copy of the primary record | no |
| bay price preview | the stored A record, read-only | no |
| store buy | the offered record, read-only | no |
| store sell | the owned record, read-only | no |
| store repair | the owned record, read-only | no |
| Mech repair screen | the working configuration | **yes — owned inventory** |

The repair screen is the exception. Selecting parts moves records out of the
durable owned inventory into pending lists, so the career is temporarily
inconsistent between selection and either commit or rollback. The rollback at
`0x1005EEF0` is the only thing that restores it.

Three recommendations follow:

- share one valuation implementation between the bay's preview and its commit,
  because they are proven to agree;
- keep the customisation cost expression pure, since it reads two records and
  writes nothing;
- **invert** the repair screen's ownership so that its preview operates on a
  copy, and record that as a deliberate divergence from the legacy structure
  rather than a bug fix.

## Reimplementation consequences

- Model twelve serialized collections and one owned inventory partition, not
  twenty. The eight category views are a presentation partition that empties
  the master list; summing across both double-counts assets.
- Retain both members of every primary pair and pair them by the identity at
  `+0x990`, never by position. Edit, deploy, value and test destruction against
  the **A** member; regenerate the B member from A at commit rather than
  editing it. Do not collapse a pair into one record: the mirror is serialized,
  so discarding it breaks a round trip.
- Carry the inventory class alongside the catalog index; the index namespace is
  per class and a flat item table is not decodable.
- Keep `+0x16` as two fields' worth of meaning selected by class, or model it
  as a raw byte with class-dependent accessors.
- Preserve the customisation cost operation order literally: the summed
  absolute value, the asymmetric empty-slot exemption, the multiply-before-
  divide ordering of the engine term, and both truncating divides.
- Keep the customisation cost and the repair deficiency as **two separate
  expressions**. They share the 625 constant and nothing else; one takes an
  absolute value and the other deliberately does not.
- Reproduce the valuation's counting asymmetry: installed equipment per
  critical slot, weapons and ammunition once per distinct code.
- Emit the era matrix exactly as tabulated, including the 3058/3025 cell, and
  use the listed bit patterns rather than decimal literals.
- Reproduce the equality test against 12 in the hangar gate rather than
  substituting a bound.
- A single shared affordability predicate is now safe for all five reachable
  gates, because they agree at every point including the boundary.
- Keep the balance signed and unclamped. Only the repair cost is clamped, and
  only in its caller.
- Truncate every currency conversion toward zero. None of the factors round.
- Do **not** reproduce the repair busy-wait's unsigned timer comparison. Omit
  the delay or make it wrap-safe, and record the divergence.
- Give no transaction a duration.
- Treat the permanent disposal of damaged non-ammunition items and the
  damaged-duplicate sale substitution as intentional Classic behaviour, and
  gate any change to them behind an Enhanced ruleset.

## Constants

Use the bit patterns rather than decimal spellings wherever a float is
involved.

| Constant | Value or pattern | Where it applies |
| --- | --- | --- |
| armour point value | 625 | valuation, customisation cost, repair deficiency |
| internal structure point value | 200 | valuation, repair deficiency |
| per changed critical | 50,000 | customisation cost |
| engine numerator, normal mode | 5,000 | customisation cost |
| engine numerator, alternate mode | 20,000 | customisation cost |
| engine divisor | 75 | customisation cost |
| engine selector modulus and alternate threshold | 10,000 | engine selector decoding |
| valuation fallback base | 2,000,000 | primary valuation, unmatched chassis key |
| chassis catalog | `0x100AAC58`, stride `0x28`, 71 records | primary valuation |
| sale factor | `0.6f` = `3F19999A` | store sell undamaged, bay sell |
| damaged factor | `0.15f` = `3E19999A` | store sell damaged, store repair |
| purchase factor | `1.0` = `3FF0000000000000` | store buy, bay buy |
| dropship capacity | 200 critical slots (this project's: 4,000) | store buy |
| hangar capacity | 12, tested by equality | bay buy |
| repair busy-wait | approximately 150 ms | store repair; defect, do not reproduce |

Every currency conversion truncates toward zero.

## Rejected interpretations

- **A generic price table drives the economy.** Rejected. There is no shared
  price table consulted at transaction time. Each screen computes its own price
  from the stored value on the record or from a per-screen expression, and the
  catalogs are consulted only when a record is created.
- **The doubled `0x9D3` primary region is one record, or interleaved pairs.**
  Rejected. It is two consecutive parallel arrays sized by one count and paired
  by the identity at `+0x990`. See
  [Shell career save container](../formats/save-shell-career.md), which
  establishes this independently and explains why the size formula cannot
  distinguish the two models.
- **`0x1000437B` is the live repair gate, and the shell disagrees with itself
  about exact affordability.** Rejected on both counts. The routine is
  unreachable, and every reachable gate shares one shape. The routine is
  retained in this document rather than deleted so that the question is not
  reopened from the same starting evidence.
- **Selling a customised Mech returns the stock value.** Rejected. Both bay
  paths value the A record, and A is the live configuration, so the sale returns
  the customised value at the sale factor. An earlier revision of this document
  rejected the opposite statement on the strength of the earlier A/B reading;
  that rejection is withdrawn and replaced by this one.
- **The A/B role assignment cannot be settled from the shell alone.**
  Rejected. The mission launch parameter writer settles it, and it lives in the
  shell.
- **Placing an item in the lab debits money immediately.** Rejected. The lab
  mutates a working copy and settles once, at accept.
- **The eight category views duplicate the master inventory.** Rejected. The
  master list is emptied into them, so the two are never simultaneously
  populated.
- **The refit-action and engine catalog fields at `+0x0C` are purchase values
  in use.** Rejected. Both have zero consumers in this build; engine pricing is
  computed arithmetically.
- **The repair deficiency and the customisation armour delta are the same
  expression.** Rejected. The customisation delta takes an absolute value of
  the summed front and rear deltas; the deficiency takes no absolute value at
  all.
- **`+0x021C` is the remaining tonnage.** Rejected 2026-09-13, and it was this
  document's own reading until then. The engine routine writes it as the chassis
  tonnage less the engine mass, before nine other masses exist. The remaining
  tonnage is `+0x0208`, written by the sum. A screen that showed `+0x021C` as
  *remaining* would over-report free tonnage on every Mech, by exactly the
  weight of everything that is not the engine.
- **The three-bit engine mode mask at `+0x0218` counts something.** Rejected. It
  is `7` for the alternate engine and `0` otherwise — all three bits or none.

### Chassis stem versus archive name, 2026-09-13

The hangar preview exposed an incorrect assumption in the client resolver.
A direct read of all 71 string pointers at table `0x100AAC58`, stride `0x28`,
field `+0x08`, agrees with the catalog transcription. Five Mech stems exceed
eight characters: `whitworth`, `vindicator`, `centurion`, `trebuchet` and
`highlander`. The PRJ BWD symbols instead name `whitwort`, `vindicat`,
`centurio`, `trebuche` and `highland`. All five resolve when restricted to the
first eight characters; none resolves under its full catalog stem. The other
58 Mech rows already resolve exactly, including the player alias. The eight
negative-tonnage aircraft rows are outside this Mech census.

Keep the compiled strings intact and apply the eight-character archive name
at the client resource boundary, shared by previews and career launches.
This repairs a client lookup mismatch; it does not infer a new transaction
rule or claim that the original's precise truncating caller has been traced.
## Remaining unknowns

- Whether the 3058/3025 era cell was intended to carry a nonzero factor. Static
  analysis establishes the compiled behaviour but cannot resolve intent, and no
  discriminator is available within this boundary.
- ~~The roles of chassis catalog fields `+0x00`, `+0x08`, `+0x0C`, `+0x14`
  and `+0x1C`, and the values of its class field.~~ **Read 2026-09-11**:
  `+0x00` is a run-time slot into uninitialised data; `+0x04` the
  three-character key the valuation matches; `+0x08` the chassis stem
  (see the archive-name correction below); `+0x0C` the display name;
  `+0x10` the tonnage; `+0x18` the era
  year; `+0x20` the technology-base flag `0x1004ADED` returns for a key;
  `+0x24` the valuation's base. `+0x14` is `-1` on every row and `+0x1C` a
  second year on some, both with no consumer found. The table is
  transcribed as `mercs_campaign::catalog::CHASSIS`.

- Why a second chassis lookup stops at index 61 while the valuation scans the
  full range 0 through 70.
- The inventory equipment index namespace beyond the indices 1, 2, 5 and 6
  observed in use.
- Whether the class-1 value of `100` at `+0x16` is a quantity, a condition
  percentage, or unused. No transaction path reads it.
- The inventory byte at `+0x09`, which the container specification shows is
  live in the installed save but which no transaction path here reads or
  writes.
- The flag that bypasses the career-mode ownership requirement at item
  placement.
- The four bytes at primary-record `+0x0360` that remain unattributed after
  `+0x0364` is accounted for.

Two entries previously listed here have been **run and resolved**, and are
recorded as resolved rather than deleted so that neither question is reopened
from the same starting evidence:

- *Which of the two owned primary arrays the mission launch parameter writer
  reads.* Resolved: it reads A. This was the named discriminator for the A/B
  role assignment and the highest-value outstanding check in this surface. See
  the A and B roles section above.
- *How the offered lists are refilled between contracts.* Resolved: the
  campaign definition loader re-initialises all six offered lists and then
  repopulates them from the new definition's chunks, so the offered half is
  replaced wholesale at each definition load. See
  [Campaign contract progression](campaign-contract-progression.md) and
  [Campaign personnel](campaign-personnel.md).

## The record is built from the `MEK`, and the namespace is shared

Read 2026-09-11 for the campaign plan's research item R3: the builder at
`0x10047700` makes a `0x9D3` primary record from a `MEK` resource name. It
copies the `MEK`'s tonnage times 100 to `+0x200`, its movement to `+0x280`
and jump to `+0x288`, its fourteen weapon records to `+0x2F0` and its
critical slots to `+0x368` **unchanged**, so a weapon or equipment code in
the record is the archive's own. Ammunition is the one translation: each
`MEK` ammunition record is given a bin code `(code - code % 100) + 1`,
advanced past any bin already holding it, placed in the first free slot of
the 25-code array at `+0x28C`, and every critical slot whose `MEK` code is
10,000 or more is rewritten to the bin code of the matching entry. The
engine rating is `ceil(tonnage * movement)` clamped to 10 through 400, the
selector `(rating - 10) / 5` plus 10,000 when an engine family 7850
instance 1 is installed, the heat-sink count `(base cooling - 10) * 100`,
the chassis key the name's first three characters, the designation the
name, and the technology base the chassis catalog's `+0x20` for that key.
A campaign therefore keeps a Mech as a `MekConfig` with no loss, which is
what milestone 1 of the plan chose.

## What implements this specification

**Corrected 2026-09-13.** This section used to say that all campaign code was
deferred, that no Rust had been written for this specification and that no crate
had been modified. That was true when it was written and it has not been true
since `crates/mercs-campaign/src/lab.rs` landed: the module implements this
surface point for point, in the shape the deferred section recommended. Anyone
reading this specification under *recovery before code* and concluding that the
module does not exist will build it a second time, which is the reason this
section is now a pointer rather than a sketch.

**`mercs_campaign::lab`** is the whole of it — 995 lines, nine tests, no screen
and no I/O. The boundary the deferred section recommended is the boundary that
was built: a deterministic, side-effect-free module of pure functions, with the
catalogs injected as constants, and transactions that describe their writes in a
[`Receipt`] rather than leaving the caller to guess at them.

Every name below is in `crates/mercs-campaign/src/lab.rs`, and the name is the
citation: this table used to carry a line number per row, which was wrong
within a day of being written and which nothing checks. Grep the name.

| This specification | The function |
| --- | --- |
| the shared affordability predicate | `affordable` |
| engine rating, the alternate-engine test, the selector | `engine_rating`, `has_alternate_engine`, `engine_selector` |
| the critical table derived from the `MEK` as `0x10047700` derives it | `record_criticals` |
| the era matrix, the 3058/3025 anomaly included | `era_modifier` |
| the valuation, equipment per slot and weapons once | `valuation` |
| the customisation cost in its recovered operation order | `customisation_cost` |
| the accept gate and its two vetoes | `accept`, `Accept` |
| the store's slot cost and the hold's capacity | `slot_cost`, `used_capacity` |
| store buy, sell and repair, with the last-match scan | `store_buy`, `store_sell`, `store_repair` |
| the bay's price, buy, sell and the equality gate at twelve | `bay_price`, `bay_buy`, `bay_sell` |
| the deficiency, with the clamp in its caller | `deficiency`, `repair_cost` |
| the three sourcing families | `sourcing`, `Sourcing` |
| every refusal a transaction can give | `Refusal` |

The exact constants of this document are named rather than inlined, in the
module's constant block: `ARMOUR_POINT_VALUE`, `INTERNAL_POINT_VALUE`,
`CRITICAL_CHANGE_COST`, the four engine terms, `VALUATION_FALLBACK_BASE`, both
credit factors as their exact `f32` bit patterns, and the ammunition bin codes.

**The two paths that cannot be reproduced faithfully are omitted rather than
approximated**, both declared in the module's head comment under *Two
deliberate divergences*, and now carrying a row in
[the divergences register](../divergences-from-the-original.md) under *The
defects deliberately not reproduced*, with the argument in
[ADR 0023](../decisions/0023-recovered-defects-the-campaign-does-not-reproduce.md):
the store repair's 150 ms wrap-unsafe busy-wait, and the repair screen's
zero-cost stall. Neither has a lever, by the owner's decision of 2026-09-11
(the campaign plan, section 11): a switch for a defect
nobody wants is dead code.

**The preview inversion the repair section asks for is the shape of the whole
module.** Every cost is a pure function over borrowed records — `valuation`,
`customisation_cost`, `bay_price`, `repair_cost`, `slot_cost`, `used_capacity` —
and the transactions are the only things that mutate, each returning a
`Receipt`. Nothing here touches durable state to show a number, so the legacy
rollback path at `0x1005EEF0` has nothing to reproduce.

### What is built here and has no caller yet

The module is ahead of the screens, and **less so than it was this morning**.
The bay family — `bay_price`, `bay_buy`, `bay_sell` — is wired now: the shell's
hangar screen prices a row, buys and sells, and `--make-save` reaches `bay_buy`
through that screen's own path rather than calling it directly.

**The MechLab family is now wired**, through `Shell::mechlab_view`,
`Shell::accept_mechlab` and the `lab::WorkingCopy` actions. `commit` applies the
accepted configuration, clears pending and debits the decision's cost.
`store_buy`, `store_sell` and `store_repair` now have full Store callers through
`Shell::store_view` and `Shell::transact_stock`; the four MechLab kit rows remain.
`lab::repair_plan` / `repair_commit` orchestrate the three sourcing families for
queued destroyed sections, reached through `Shell::repair_view` / `commit_repairs`.

Milestone 5 uses section selections as atomic restoration units: missing stock
vetoes the commit before armour, structure, inventory or funds change. Weapon/bin
codes are deduplicated by installed code. Equipment is sourced and charged per
critical cell in the bulk path (`0x1005C922` excludes class 2 from the all-code
helper `0x1005C820`). The latter's single-item UI caller has different grouping;
it is not silently substituted for section repair. The source routine at `0x1005CF8C` was
re-read: first intact matching stock for weapons/equipment, class-matching ammo
without a condition test, equipment charges from the critical-equipment table.
Accepted front/rear/internal targets persist in the engine's MECH v2 save chunk;
v1 still loads with an archive fallback. Current configurations retain engine,
criticals, weapons and bins during repair. Previously saved damaged customised
armour without a target cannot be reconstructed exactly.

Individual critical losses within surviving sections and ammunition depletion are
not yet represented in campaign damage data. This section-based transaction is
not a claim of full damage/repair fidelity; recover and persist those losses before
closing that follow-up.

**Do not read that as a table to trust.** It is a fact about the tree on
2026-09-13 and it goes stale on any commit that adds a screen. The command
that regenerates it, and the one this paragraph was written from, is

```text
grep -rn "lab::" crates/ --include=*.rs | grep -v "^crates/mercs-campaign/src/lab.rs"
```

which prints every caller outside the module, with the crate and the file, in
one screen. The campaign plan, section 10, carries the
same census per milestone and the same command. **Run the grep before writing a
transaction function; the odds are it is already here.**

### The edge cases, and which are covered

The deferred section listed the edge cases worth covering. The module's nine
tests — `the_record_criticals_are_the_meks_with_ammunition_as_bins`,
`the_era_modifier_is_the_compiled_table`,
`the_valuation_counts_equipment_per_slot_and_weapons_once`,
`the_customisation_cost_keeps_its_recovered_order`,
`the_accept_gate_runs_in_order`,
`the_store_buys_sells_and_repairs_as_the_specification_says`,
`the_bay_buys_and_sells_at_the_live_valuation`,
`the_repair_deficiency_offsets_and_the_caller_clamps` and
`the_three_sourcing_families` — cover the era matrix including the 3058/3025
anomaly, the customisation order, the per-slot valuation asymmetry, the accept
gate's order, the store's three transactions with a damaged duplicate and a
damaged non-ammunition sale, the bay at the live valuation, the deficiency
offsetting within a location with the clamp outside it, and the three sourcing
families.

**The boundary — a cost exactly equal to the balance — is covered on every
gate this module implements, and was already covered when an earlier draft of
this section said it was not.** Three of the five recovered gates are here, and
each is tested at the boundary and, twice, one unit below it:

| Recovered gate | Here | At the boundary |
| --- | --- | --- |
| MechLab customisation, `0x10011CE9` | `accept` | `the_accept_gate_runs_in_order`: balance 1,249 against cost 1,250 refuses, balance 1,250 commits — *"exactly affordable succeeds"* |
| store buy, `0x10004455` | `store_buy` | `the_store_buys_sells_and_repairs_as_the_specification_says`: a 40,000 balance against a 40,000 item succeeds and leaves zero — *"exactly affordable"* — and the next buy refuses |
| Mech bay buy, `0x10038EB7` | `bay_buy` | `the_bay_buys_and_sells_at_the_live_valuation`: `price - 1` refuses, `price` commits and leaves zero |
| Mech repair screen, `0x1005EFD4` | not here — the screen calls `affordable` itself, in `mercs-shell`'s `Shell::repair_selected` | through `accept`'s boundary, since it is the same predicate |
| store repair, `0x10004455` | `store_repair`, corrected in milestone 5 | last-match value, cost-minus-one refusal and equality tested |

That historical implementation gap is now closed by the fresh caller/instruction
read above. `store_repair` checks the last damaged match's repair cost, and Store
quotes and commits both reach it. The capacity/money ordering and item-sale
substitution remain in the existing engine functions.

Genuinely still uncovered, and worth writing when the screens land:

- **a critical slot changing from `0` to `-1`** — the reverse of the exemption.
  `the_customisation_cost_keeps_its_recovered_order` covers the exemption
  itself (working `0` over baseline `-1`, free), a code cleared to `0` within
  the count (charged), and `-1` to a code (charged); a working `-1` over a
  baseline `0` is the one direction untested.
- **an engine term whose intermediate multiply would wrap.** The test moves
  movement 6 to 7 on 25 tons and checks the ordinary product; nothing exercises
  the `wrapping_mul`.

**An unmatched chassis key is covered**, contrary to an earlier draft of this
paragraph: the last assertion of
`the_valuation_counts_equipment_per_slot_and_weapons_once` values a Mech keyed
`zzz` and checks the difference from the Commando is exactly
`VALUATION_FALLBACK_BASE` less the era-modified base.

### Clan Mechs strip like any other (tester report, 19 December 2026)

A tester could not take any part off his salvaged Clan Mechs in one run of
the game while Inner Sphere Mechs edited normally; after a restart the same
Mechs stripped. The original's removal tests no technology base: `0x1001AA50`
refuses the structural families 7300 through 7900 and nothing else, and
`0x100139A2` checks only the Commander's DropShip capacity before it clears
the code. Ours matches, and was measured, not read:

- Every chassis in the catalogue owned in a Commander career, stock and as a
  worn, salvaged recovery with an arm lost, each fitted critical removed in
  turn, clean and with an Inner Sphere part fitted and not accepted: only the
  structural criticals were refused, on Clan and Inner Sphere Mechs alike.
- In one run, the design lab (Instant Action's EDIT A COPY) on the Timber Wolf
  left by APPLY, CANCEL, DISCARD AND RETURN, BACK and the pad's B, twice
  over, and the career's lab after it: every removal by the "−" and by a drag
  to the stock was taken.
- Aboard the DropShip a Commander's lab is shut ("Customisation requires
  Starport in Commander mode"), adding as well as removing, on every Mech;
  each part's "−" says so. (Its weapon groups are open there since
  2026-12-23: `mechlab-weapon-groups.md`.)

The report's state was not reproduced. What changed: BACK in a design's
working copy is its CANCEL (it used to take the copy's scratch career to its
own Starport, the player's shell still parked); the desktop lab writes each
reason a part cannot come out under the slots, as the touch lab does; a part
dragged to a stock list that a search or filter has emptied still comes off;
and the client's log names each refused removal (`mechlab: removal refused`).
Since 2026-12-23 the message of any refused edit is read whole in the desktop
lab's bar, left of its buttons, in a career's lab and a co-op player's as in a
design's: it was laid out past the bar's right edge (`refused_in_bar`).

## Copies are one row, and ammunition has its tab (OpenMercs, both presets)

Since 2026-12-23. Presentation only: no `RULE`, and no change to the records,
the transactions, the save or a co-op edit.

- **One row for the copies of an item, with its count** (`Double heat sink
  × 4`), in the Mechlab's inventory and its kits for sale, the store's two
  lists and the salvage screen's stores and discards, desktop and touch. The
  store already did; the lab and salvage listed every record. One rule says
  what a copy is (`shell::stock::same_copy`): the class, the catalogue index
  (a Clan weapon's is not its Inner Sphere twin's), the stored value and the
  condition. Ammunition has no condition. The installed handle is not asked:
  no screen shows it and no price reads it, and because it was, a heat sink
  bought from a market and one taken off a Mech were two rows of the store.
- **A damaged copy is a row of its own** and the lab now says "Damaged" on
  it. Two rows that differ only in value each say what a copy is worth: a
  part taken off a Mech gets the catalogue's value (above), which need not be
  the one it was bought at.
- **FIT and SELL take the row's last copy.** A row stands where its first
  copy does, so it keeps its place, and the pad's ring stays on it, until the
  last is gone; the ring then goes to the row that took its place. Under
  Classic SELL on an intact row sells a damaged duplicate first, as `0x10004455` does.
- **Salvage** lists its stores by category and name, as its parts are. LEAVE
  and TAKE BACK choose a copy by the item alone (`0x1006565A`), so a line
  there is the item and its condition, whatever the value.
- Where fitting a part does not use it up (a design's working copy, Mercenary
  mode) the inventory is a catalogue and shows no count.
- **AMMO** is a tab of the lab's inventory beside the weapons', as it was in
  the store. A weapon's tab lists weapons only, in both; ALL lists everything.
  One rule (`StockFilter::lists`) serves both screens and both frames. The
  original's store has four lists, energy, projectile, missile and equipment,
  and none for ammunition (`0x10049C6C`, above).

## A fitted part says its technology, two clicks fit it, and a whole card selects (OpenMercs, both presets)

Presentation only: no rule, save, protocol or design-file change, and each
press is an edit the lab had.

- **Technology.** The inventory's row has said `Clan` or `Inner Sphere`
  since the weapon table's `+0x3C` was read; a fitted weapon did not, and 22
  names (Gauss rifle, LRM 5, Medium pulse laser) stand for a weapon of each.
  `CriticalLine::technology` and `LabWeaponLine::technology` carry the same
  words, for a weapon and for its ammunition: under the name in a slot,
  beside it in the weapon groups' rows, on the second line of the touch
  frame's. A slot too narrow for `Inner Sphere`, as the touch frame's are,
  says `IS`, the Hangar's word. A lost part waiting for repair says it too. Equipment has no mark: an inventory record
  of a heat sink, a jump jet, CASE or MASC names no technology and fits
  either kind of Mech.
- **Two clicks** within half a second on one row of the inventory do what
  its FIT does, into the selected section; two on a fitted part do what its
  `−` does. Each is one edit. One click does neither, so nothing moves
  between the two. The pair is counted for the row or the part itself
  (`mechlab_screen::twice`), not by the toolkit, whose double click counts
  any two near in time. A drag starts once the pointer moves; before, it
  started with the press.
- **What stays.** A refused fit puts its reason in the bar, with its
  figures. Any slot of a part of several takes the whole part off. A fixed
  slot (engine, gyro and the like) and a reserved one stay and the bar says
  why; an empty one does nothing. FIT and `−` are where they were.
- **The touch frame** takes two taps the same way, on a row and on a slot's
  cell; a drag there is the list's scroll. **On a pad** Y fits and X takes
  off (ADR 0302).
- **A section's card** selects its section wherever it is clicked, and its
  edge lights under the pointer. Its name is still the pad's stop. The
  store's, the owned Mechs' and the salvage screen's rows took a click
  anywhere already.

## A part's condition in the lab (read again 2026-12-23)

An installed item has no condition in the original, and none here. What stands between a damaged record and a free
repair is therefore only what fitting asks and which record it uses up.

- **The gate**, `0x10014897`: an owned record of the class and index with `+0x16` zero, or the fitting is refused.
- **A weapon**, `0x100150D1`: the first such record moves to the pending list.
- **A sink, a jet, CASE and MASC**, `0x10015246`: the first record of the index moves, whatever its condition. A test
  of `+0x16` stands at `0x100152A3`, but in a loop over another list with this list's index, and what it picks is the
  same record.
- **The two whole-Mech kits**, `0x10018D78` and `0x10018DB6`: the first record of the index, with no test.
- **A removal** makes a new record with `+0x16` zero (`0x10013C7E`, `0x10013D46`) or 100 for a bin (`0x10013E03`).
- **The DOS shell** (`MW2SHELL.EXE`, addresses in its first object) has the same movers, `0x5EDE0` for a weapon,
  `0x35819` for equipment, `0x38737` for the kits, and none tests a condition.

So in the original an intact sink and a damaged one became two intact ones by a fitting and a removal. **OpenMercs, both
rulesets** ([ADR 0336](../decisions/0336-a-damaged-part-is-repaired-only-where-it-is-paid-for.md)): a damaged part is refused with where to repair it, and a fitting uses up the copy picked
(`WorkingCopy::fit_kit`) or, where none is named, an intact one (`intact_kit`). A part that comes off is worth no less
than the markets ask for it (`returned_value`, `catalog::market_equipment_value`).

**A fitted part's condition** (both rulesets, 2026-12-24, ADR 0336 item 3). `Mech::damaged_parts` holds the critical
codes of the damaged parts a stored wreck brought. `WorkingCopy` takes such a part off as a damaged record at the
market's value and lets the mark go with it (`Mech::forget_lost_damage`); `repair_plan` lists it as a need of its section
that is mended, at 15%, and `repair_commit` clears it. `valuation` counts it at 15%. Saved in the `MECH` chunk's version
5, sent in the co-op Mech record's version 4 and flown from the launch codec's version 5, each written only where there is
one.

**One for one within a visit** (both rulesets, 2026-12-24, ADR 0336 item 6). The charge compares the slots before and
after, so a part fitted and taken off again, or put where one of its kind stood, costs nothing. In the original each
removal still makes a new record at the table's value, 50,000 for a single sink the markets sell at 2,000. Here a part
of a kind put on in the visit comes off as that record, and one put on after a removal leaves the picked record in the
stock and takes the removed one.

## All the remaining armour in one press (OpenMercs, 2026-12-24)

The original places armour a point at a time. **ALLOCATE REMAINING ARMOUR**, in the Whole Mech panel and on the touch
frame's ARMOUR SPACE row, places all that the Mech can still take on its front (`WorkingCopy::fill_armour`). Presentation
only, in both presets: it is made of the lab's own armour edits, so a co-op refit and a stored design hold nothing new.

- **What is left** is the points the armour space allows already and that wait to be placed, then what whole half tons
  of free tonnage buy at the kind's points a ton. The space grows only as far as the points need. The mass's rounding to
  the nearest half ton is not used to gain points.
- **Shared** one point at a time round every front location below its maximum, the head included. In a last round too
  short for all, an odd point goes to the centre torso, then a point a side to the side torsos, the legs and the arms.
  A last point that only a pair could take is left over, so sides that began equal end equal.
- **Rear armour** is neither raised nor lowered; it counts towards its section's maximum. A destroyed section gets none.
- **One step**: all of it or nothing. The lab has no undo but DISCARD, which returns the Mech as it was. With nothing to
  do the button is dark and says why. The charge is the lab's 625 a point.

## Related specifications

- [Campaign career state record](campaign-career-state.md)
- [Campaign personnel](campaign-personnel.md)
- [Mission result ingestion and career settlement](campaign-mission-result.md)
- [Campaign contract progression](campaign-contract-progression.md)
- [Shell career save container](../formats/save-shell-career.md)
- [MEK chassis configuration resources](../formats/mek.md)
- Installed equipment and weapon mount metadata
- Gameplay data provenance
