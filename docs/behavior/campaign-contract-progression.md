# Campaign contract progression

Status: campaign-definition provenance, chunk dispatch mechanism, successor
selection, offer generation, and the wholesale replacement of the offered lists
confirmed; two personnel chunk tags are now named because their consumers are
recovered, the remaining chunk tags are deliberately unnamed, and the absence of
an advancing calendar is a bounded negative over one module

Implementation amendment, 2026-09-22: random contract generation is implemented.
The previously unread generator and its BWD writers are specified in
[random contracts](campaign-random-contracts.md). Offers retain generated
resources and briefing data in CONT v2; the original simulation-side consumer
is the normal scene loader. The historical unread statements below are superseded
by that specification.

## Source identity

- Campaign/shell module: `MW2SHELL.DLL`
- Shell SHA-256:
  `3216B2F1FFD752796CBDCE831F1DE87EE4C969600FA92695DAC3AADCB25828D3`
- Main Titanium archive: `MW2.PRJ`
- Archive SHA-256:
  `1F4410C0B80F5AB62BFF64F1919B44E9123D8822365C4E77FD0D10A7FA178985`
- Campaign definition loader: preferred address `0x1006B879`
- Archive fetch by name: `0x10007EB6`
- Offer builder: `0x1000A530`
- Equipment classifier: `0x1004A6C4`
- Equipment index resolver: `0x1004A6FE`
- Evidence types: `static`, plus read-only validation against locally installed
  runtime state

Addresses apply only to these exact hashes.

## Campaign definitions are archive resources

Campaign definitions are chunked resources fetched **by name** from the main
project archive through the loader at `0x1006B879`, which calls the archive
fetch at `0x10007EB6`. They live under the same three-letter group tag already
documented for world and mission data.

They do **not** come from `DATABASE.MW2`. The database object the shell
constructs in the same startup function serves only the font, sprite, and other
media items already documented in
[`DATABASE.MW2` outer container](../formats/database.md). This is the same
provenance distinction recorded in
Gameplay data provenance:
the weapon, refit, and engine catalogs are compiled into the DLL, while
campaign and contract state is archive-backed and save-backed.

Confidence: `confirmed`.

## Chunk dispatch

The loader dispatches on **thirteen** four-byte chunk tags. **Every one is
now named, from its handler rather than from the shape of its fields**, in
[the campaign definition format](../formats/campaign-definition.md),
written 2026-09-11 from a read of the loader's dispatch and a census of the
173 definitions in the archive. An earlier count of fourteen here counted
one comparison twice. The grouping below stands as the summary.

| Group | Chunks | Effect on the career record |
| --- | ---: | --- |
| header | 1 | populates `campaign_year`, `campaign_scalar_126`, all five award and rate fields, the period multiplier, `campaign_type_selector`, `current_scenario_resource`, and the six presentation names; advances by a fixed `0xA0` bytes |
| successor lists | 2 | populate the success and failure successor arrays at `+0x0202` and `+0x02A2` and their counts at `+0x2392` and `+0x2396` |
| text | 2 | fill `campaign_news_text` and `campaign_body_text` |
| offered records and inventory | 9 | build the offered record and inventory lists |

One detail of the header chunk is worth recording because it is
counter-intuitive: the presentation name at `+0x01B6` is written from the
chunk and then immediately overwritten from a module global. The chunk value at
that position is therefore inert in the shipped build. Preserve the chunk field
when parsing, but reproduce the overwrite when constructing runtime state.

Inventory entries are classified through the equipment classifier at
`0x1004A6C4` and resolved through the index resolver at `0x1004A6FE`, the same
pair documented in
Installed equipment and weapon mount metadata.
Campaign inventory therefore shares its code space with critical-slot
equipment; it is not a separate catalog.

Confidence: `confirmed` for the dispatch, the field population, the fixed
`0xA0` header advance, and the classifier reuse. `tentative` for the authored
purpose of any tag other than the two named below, which is why the rest are
left unnamed.

### The two personnel chunks are named, because their consumers are recovered

Two of the nine record-and-inventory chunks now have a full consumer chain, so
naming them is a measurement rather than a resemblance.

| Tag | Payload | Consumer |
| --- | --- | --- |
| `PTLT` | array of `0x10`-byte resource names | each name is fetched through `0x10007EB6`, built by `0x1006AECC`, and appended to offered personnel A |
| `THLT` | the same | built by `0x1006B0DB` and appended to offered personnel B |

Neither chunk carries personnel data. It carries **names of other archive
resources**, and each of those resources carries one fixed `0x5C`-byte record
tagged `PILT` or `TECH`. Four four-character codes are involved and two of them
differ by a transposed letter, so the distinction is easy to lose:
`PTLT`/`THLT` are chunks of a campaign definition, `PILT`/`TECH` are chunks of
the resources those chunks name. The record grammar, the description chunk that
may follow it, and the three legacy hazards on that path are in
[Campaign personnel](campaign-personnel.md).

The consequence for progression is that **offered personnel are authored, not
generated**. No random source is consulted anywhere between the fetch and the
append. The per-offer seeds stored in the career record govern contract offers;
they do not produce people.

Confidence: `confirmed` for both tags, their payload shape, and the builders
they feed.

### The offered lists are replaced wholesale

The loader re-initialises **all six** offered lists before it dispatches any
chunk, and then repopulates them from the definition's own chunks.

Offers are therefore not topped up, aged, or carried across a contract
boundary. Loading a campaign definition discards the previous offered half
entirely. A record the player did not take is gone; a record the player did take
is unaffected, because hiring or buying moved it into the owned half before the
new definition loaded.

This answers a question that
[MechLab, store, bay and repair transactions](campaign-lab-transactions.md)
explicitly deferred to this specification.

The consequence for a reimplementation is that the offered half is
**contract-scoped data owned by the campaign definition**, in the same category
as the award rates and the successor lists, even though the save file serializes
it alongside durable career state. Do not model it as inventory the player
accumulates.

Confidence: `confirmed`.

## Successor selection

After debriefing, the next campaign definition is selected as:

```text
list  = last_mission_success ? success_successor_list : failure_successor_list
next  = list[chosen_successor_index]
```

where `last_mission_success` is the flag at `+0x239C` and
`chosen_successor_index` is the value at `+0x239E`. A clear success flag
selects the failure list; the flag is the discriminator, not the mission
outcome code, which is consumed earlier. The counts at `+0x2392` and `+0x2396`
bound the respective lists.

Each `0xA0`-byte list holds ten slots of `0x10` bytes; the derivation and the
over-read hazard of assuming a larger capacity are in the successor-list note in
[Campaign career state record](campaign-career-state.md).

## Offer generation

The offer builder at `0x1000A530` draws from whichever successor list matches
the success flag, and stores or restores a per-offer RNG seed under the control
of `offers_already_generated` at `+0x23B8`:

- when the flag is clear, offers are generated fresh and their seeds are stored
  into the twenty `i32` slots at `+0x2342`, whose unused entries carry the
  sentinel `-1`;
- when the flag is set, the stored seeds are restored instead, so that a
  reloaded career presents the same offers it presented before.

Seed storage rather than offer storage is the reason a career save can
reproduce a contract list without serializing the contracts themselves. A
reimplementation must reproduce the legacy generator bit-for-bit if it wants
stored seeds to remain meaningful; otherwise it must serialize the generated
offers instead and accept that legacy saves cannot reproduce their offer list.

With `free_play_unlocked` at `+0x242F` set, the builder takes a different
source entirely: it offers up to three entries drawn from the 23-entry
named-scenario table whose corresponding completion flag at `+0x23D3` is still
zero. Successor lists are not consulted in that mode.

**Corrected 2026-12-20.** Those named offers do not survive the builder. It
copies up to three unmarked names (made `cam` names) into slots 0 and up of the
success and failure lists, then sets its counter back to zero (`0x1000A676`),
and its random loop writes `RAN1cam1` into slots 0, 1 and 2 of both lists,
setting each slot's random flag; the count becomes 3 (`0x1000A766`). **The
original's free-play board is always three random contracts.** This project
offers the named entries beside them, a departure the owner kept on 20 December
2026 ([ADR 0297](../decisions/0297-free-plays-named-scenarios-are-marked-and-playable.md),
[free play's named scenarios](free-play-named-scenarios.md)).

Confidence: `confirmed`.

## What the read of 2026-09-11 settled

Four things this specification left open are closed by reading the loader,
the offer builder at `0x1000A530`, the offer reader at `0x1006B2E3` and the
post-debrief selector at `0x1001D1D3` to the instruction, and by a census
of the archive's definitions. Each is recorded here; the format document
carries the chunk layouts.

**The start definitions.** The new-career initialiser loads `NOVICE` in
shell mode 0 and `CAMP` in modes 1 and 2, mode 2 then forcing the scenario
to `ran0scn1`. The two lists the loader fills from the `SWNL` and `SMHL`
chunks, at `0x100CD12C` and `0x100CD130`, are the **starting inventory and
starting Mechs**: the initialiser moves every record in them into the
owned collections in career mode (a Mech into owned primary A with a clone
into B and a fresh identity; an item into X or Y by its class byte) and
empties them, which is why they are not serialized. The flagged lead is
closed.

*"In career mode" means modes 1 and 2, measured 2026-09-23 from the
initialiser `0x1006CBB4`.* Mode 0 loads `NOVICE`, zeroes the balance and moves
nothing, so NOVICE's `SMHL` list (`cmd00std`) stays in `0x100CD130`. That list
is not how a novice pilot gets a Mech. Nothing moves an entry of it into the
hangar. Its only readers are the loader, the initialiser, the post-mission
roll `0x1001CE81` (which writes an availability byte at `+0x9CE` that no
instruction reads) and the frees. The salvage reader `0x1001C96A` appends to
it.

**The novice issue, recovered 2026-09-23.** A linear career has no market
because the definition's offered lists are handed over whole. Three routines
do it:

- `0x10049411` keeps the owned Mechs whose `+0x994` is positive (set only
  by the lab accepts `0x10011C64` and `0x10018E95`), then appends every
  offered primary Mech (the definition's `MHLT`) to owned A with a clone in
  B, and empties the offered lists. It allocates no identity: the `MEK`
  builder `0x10047700` has already given each record one, with `+0x994 = 0`
  and no crew.
- `0x10049399` is the bulk hire of the offered crew.
- `0x100495AF` appends every offered item, non-ammunition and ammunition,
  to owned X and Y with `+0x16` cleared. Nothing removes items, so the
  inventory grows by each definition's whole stock.

Registration `0x1005B744` runs the three in mode 0 on `NOVICE` (18 Mechs and
184 items) and, unlike mode 1, seats nobody. The dropship's `C016` in
`ShellWindowProc` runs them again in mode 0 after every definition it loads.
It loads whenever it is entered from anywhere but `C036`, `C02E` or `C02D`,
taking the first entry of the list `+0x239C` selects (`+0x239E` is never set
without a board). The initialiser sets `+0x239C` to 1, and the takeoff movie
enters `C016` from `C016`, so a new linear career's first flight is `Novice1`
and `NOVICE`'s own scene is never flown.

The shell's strings name the player's part: "Assign yourself a mech on the
duty roster!" and "You must assign yourself a mech!". The pilot takes an
issued Mech on the existing duty roster, and no other screen is involved.

After a flight, the novice selector `0x1001D1D3` loads case 1's success
successor without issuing, and the result screen's "next mission" button
posts the briefing (`C012`) directly. Cases 2 and 3 run the reset
(`0x1001C7CD` on the same `+0x994` gate, then `0x1001C8F6`). The next
Starport-to-dropship entry then loads the next definition and issues it, so
the pilot flies the new definition's Mechs and keeps only what the lab
committed.

**What an offer is.** The builder takes the successor list the success
flag selects, and for each name in it creates one offer object and asks the
reader to fill it from the named definition: the definition's faction
(the `CPGN` name at chunk byte `0x90`, compared against four faction names
for the card's colours) and its `CTNT` body text as the card's text. **A
story offer is therefore the successor definition presented as it
stands.** For a definition whose name begins `RAN`, the reader additionally
calls the random-contract term builder at `0x1006ADAB`, which seeds the C
runtime's generator (from the millisecond clock modulo 256,000,000 on the
first offer, from `rand()` after) and hands a block carrying the digit, the
two awards, the year and the seed to `0x1004F490`, the shell half of the
random mission generator, whose return the builder stores as the offer's
seed. The per-offer seeds at `+0x2342` are therefore **random contracts'
seeds only**; a story offer stores what the reader returned for it, which
is not consulted again. Nothing in the generator behind `0x1004F490` has
been read, and no `ran*scn1` scene exists in the archive: **random
contracts need a random mission generator this project has not recovered,
on either side of the module boundary.**

**Free play** offers up to three entries of the 23-entry named-scenario
table whose completion flag is clear, each scene name turned into a
definition name by replacing `SCN` with `cam`, and then three random
contracts, every one named `RAN1cam1` under its own `rand()` seed; the
`rand() % 9` computed beside them is never used.
**Corrected 2026-12-20**: the named entries are written over by the random
loop, which starts again at slot 0, so the original's free-play board is the
three random contracts alone (the paragraph on the builder above). The entries
are marked by the debrief (`0x1001EDE1`), and the offers of ours are ADR 0297's.

**The selector's four cases, after settlement in career mode.** Case 0
loads the first success successor whatever the outcome. Case 1 loads the
first success successor on success and the first failure successor on
failure, unless that name is `DEATH`, which posts the ending. Case 2 ends
the contract on success and on failure alike, `DEATH` again posting the
ending, and sets `+0x239D`. Case 3 loads the first success successor on
success and sets `+0x239D` on failure. Case 4, which one definition
carries, falls through the switch untouched. In novice mode case 1 loads
the success successor on success, cases 2 and 3 on success run the novice
roster reset (`0x1001C7CD` keeps only the Mechs with `+0x994` set and
`0x1001C8F6` returns the player to an empty roster), and nothing else
changes.

**`+0x239D` is not "terminated".** The initialiser sets it to 1 at career
start with `+0x23A2` clear, and the selector sets it in the two cases that
end a contract without loading the next definition. Its meaning is
*between contracts, with the board open*, and the offer builder is what
runs in that state. The career-state field keeps its recorded name with a
note, so that nothing written against it is orphaned.

**The one undecompiled callee is empty.** `0x1001CF7F`, called on success
in three of the four cases, is 36 bytes that return. The claim that no
mission-derived write reaches a personnel field is `confirmed`.

## The ending

Read 2026-09-11 from `0x1001EC9A`, the routine the selector posts when a
successor is `DEATH`, and from the shell's own end-career menu item in the
window procedure, which repeats it. It sets the selector at `+0x1FE` to 4.
In career mode it then writes a score record (`0x1002EBA2`: the player's
name, the unit's name at `+0x102`, and the net worth) and plays one media
item by name through `0x10070135`: `mrich` when the balance at `+0x12A`
plus `0x1004A8F8` is 15,000,000 or more, `mpoorw` when it is less. The
sum `0x1004A8F8` is the valuation of every owned primary record through
the lab's valuation and of every record in every owned inventory list
through the item valuation, added without a bound. In the linear novice
mode the routine plays `mend`. The media items are video; the shell
reaches them by name, and what plays is
the campaign plan's milestone 7.

Built as `mercs_campaign::ending`: the threshold, the three names, and
the net worth as the balance plus the lab's valuation of each Mech and
each item's stored value. The score record is not reproduced; the counters
the plan's section 11 keeps outside the compatibility kernel carry what it
recorded.

## There is no advancing in-shell calendar

This is a negative result, and it is bounded to one module.

`campaign_year` at `+0x0122` has exactly one writer: the header chunk of a
campaign definition. There is no increment site anywhere in `MW2SHELL.DLL`.
Every campaign definition re-declares the year, so the value moves only when a
new definition is loaded, and it can move backwards as easily as forwards.

The field has exactly three recovered consumers:

| Consumer | Use |
| --- | --- |
| random mission generator | rejects years below 3044 with a diagnostic; given `-1`, draws a value bounded by 3044 and 3054 |
| availability/valuation path | gates what may be offered or priced |
| save-slot list | displayed alongside each stored career |

Contract duration behaves the same way. `expense_period_multiplier` at
`+0x01FA` is re-declared by every campaign definition and is charged exactly
once, at mission completion, as the multiplier in the expense sum documented in
[Mission result ingestion](campaign-mission-result.md). There is no elapsed
time being accumulated and no per-period tick.

The consequence is that campaign progression in this build is a graph walk over
named definitions, not a simulated timeline. Time appears only as a declared
year on each definition and as a per-contract expense multiplier.

Confidence: `probable`, not `confirmed`. The claim is a bounded negative: no
writer other than the header chunk exists **within this module**. The
simulation was not searched for a calendar, and no dynamic evidence was
collected. The discriminator that would settle it is a full writer scan of the
year field's counterpart in `mercsw.dll`, or a controlled observation of the
save-slot year across several completed contracts.

The reading of 3044 and 3054 as calendar years, rather than as opaque bounds,
is also `probable`: it rests on the value range and the field's presentation
alongside a career, not on an independent consumer that treats them as dates.

## Rejected interpretations

- **Campaign definitions come from `DATABASE.MW2`.** Rejected. The loader
  fetches named resources from the project archive; the database object in the
  same function serves only media items.
- **Campaign catalogs are compiled into the DLL like the weapon tables.**
  Rejected for campaign state. Every field with a writer is populated from a
  parsed chunk or from the career save.
- **A running campaign calendar advanced by mission completion.** Rejected
  within this module, with the bound stated above.
- **Contract duration is an elapsed period tracked across a contract.** Not
  supported. It is a multiplier applied once.
- **Offered records persist or accumulate across contracts.** Rejected. All six
  offered lists are re-initialised before any chunk is dispatched.
- **Offered personnel are generated per career.** Rejected. Each one is a named
  archive resource carrying an authored record, and no random source is
  consulted on that path.

## Remaining unknowns

- ~~The individual meanings of the 12 chunk tags other than `PTLT` and
  `THLT`.~~ **Resolved 2026-09-11**: all thirteen are named in
  [the campaign definition format](../formats/campaign-definition.md).
- ~~The meanings of `campaign_type_selector` values 0 through 4.~~
  **Resolved 2026-09-11** above; value 4 falls through the switch.
- What the shell half of the random mission generator at `0x1004F490` does
  with an offer's block, and how the simulation builds a `ran*scn1` scene.
  Both unread; both are what a random contract needs.
- `campaign_scalar_126`, populated by the header chunk with no recovered
  consumer.
- ~~Two further list globals, `0x100CD12C` and `0x100CD130`.~~ **Resolved
  2026-09-11**: the starting inventory and the starting Mechs, moved into
  the owned collections at career creation and never serialized.
- Whether a calendar exists on the simulation side.

Two entries previously listed here have been **resolved** and are recorded
rather than deleted:

- *The successor-list slot stride.* Resolved: ten slots of `0x10` bytes, derived
  in [Campaign career state record](campaign-career-state.md).
- *Which member of each paired offered/owned list family is live versus
  authored.* Resolved for the primary family — **A is live, B is a mirror
  cloned from A** — and dissolved for the personnel families, which are not a
  pair at all. See
  [MechLab, store, bay and repair transactions](campaign-lab-transactions.md)
  and [Campaign personnel](campaign-personnel.md).

## Reimplementation consequences

- Treat a campaign definition as replaceable contract-scoped data loaded by
  name from the archive, distinct from durable career state. The six offered
  lists belong to that contract-scoped category, not to the durable half.
- Load offered personnel from authored resources named by the definition. Do
  not write a generator; there is nothing to reproduce, and one would replace
  authored content with invented content.
- Parse the chunk stream generically and retain unrecognised tags rather than
  requiring all 14 to be understood; the four functional groups above are
  sufficient to construct a runnable campaign.
- Reproduce the `+0x01B6` overwrite so that the presented value matches the
  legacy build.
- Reuse the existing equipment classifier and index resolver for campaign
  inventory instead of introducing a second code space.
- Model progression as an explicit graph over named definitions with two
  successor edges per node, selected by the mission success flag.
- Do not add an advancing calendar to Classic mode. If a modern mode wants
  elapsed time, keep it outside the compatibility kernel and outside the legacy
  save layout.
- Either reproduce the legacy RNG exactly or serialize generated offers; do not
  store seeds that a different generator will interpret differently.

The campaign-definition reader is milestone 2 of
the campaign plan, against
[the format document](../formats/campaign-definition.md).

## Related specifications

- [Campaign career state record](campaign-career-state.md)
- [Campaign personnel](campaign-personnel.md)
- [MechLab, store, bay and repair transactions](campaign-lab-transactions.md)
- [Mission result ingestion and career settlement](campaign-mission-result.md)
- [Shell career save container](../formats/save-shell-career.md)
- Installed equipment and weapon mount metadata
- Gameplay data provenance
- [`MW2.PRJ` archive](../formats/prj.md)
