# Campaign salvage

Status: the boundary file's producer and its three consumers, the
simulation's candidate rule, the debrief's per-contract salvage gate and
its table, the salvage screen's verbs and capacities, the per-slot yield
rule with its thresholds, and the commit that turns a stored Mech into an
owned record, and the storable-Mech predicate with its chance table, are
read (2026-09-11); the positive debrief listing and one designation quirk
remain open

This specification covers what happens to the enemy's Mechs, and to the
company's own wrecks, after a successful contract: the file the simulation writes, the button the debrief
shows, the screen behind it, and what accepting salvage does to the career.
It corrects two documents. [Mission result ingestion](campaign-mission-result.md)
lists four boundary files; there are five. [The salvage record file](../formats/salvage-mw2.md)
describes the file's grammar and names a second, incompatible parser; that
parser has no callers.

It was written because the campaign plan's section 11 had said, on
2026-09-11, that salvage does not exist in the original's shell. The owner
said it does, and the owner was right: the shell has a `Salvage.cpp` with a
screen of its own, and the plan's own research table had scheduled it as
item R6.

## Source identity

- Campaign/shell module: `MW2SHELL.DLL`
- Shell SHA-256:
  `3216B2F1FFD752796CBDCE831F1DE87EE4C969600FA92695DAC3AADCB25828D3`
- Simulation module: `mercsw.dll`
- Simulation SHA-256:
  `0E3D7CCCB004EB7DC9FF8F6E9935AE1A9A71DEE3A69E52DBFD1CF42543662376`
- Career root pointer: `0x100D3D58`
- Evidence types: `static`
- Confidence: `confirmed` for the file's producer and consumers, the gate,
  the table, the screen's verbs and the commit; `probable` for the yield
  thresholds, which are read from one decompilation and not yet
  cross-checked against the disassembly

Addresses are preferred virtual addresses in the module named beside them.
No file content, listing or string beyond the shell's own prompts is
reproduced here.

## The fifth boundary file

`salvage.mw2` sits beside the four files the mission-result specification
lists. Its traffic:

| Routine | Module | What it does |
| --- | --- | --- |
| `0x10059D0F` | simulation | writes the file at mission end from a candidate list |
| `0x100599FD` | simulation | removes the file |
| `0x1001EDE1` | shell | the debrief constructor: reads the record count only |
| `0x1001D4EC` | shell | the debrief text: tests the file's existence only |
| `0x100675E8` | shell | the salvage screen's loader: reads every record |
| `0x10065E2F` | shell | the salvage screen's handler: removes the file on leaving |
| `0x1001C96A` | shell | a reader in the MEK-shaped grammar; **zero callers** |

The last row is the second parser the format document warns about. A
callers query over the shell finds no call site and no data reference, so
it is dead, and the format document's instruction to implement only the
confirmed grammar stands on that as well as on the residue arithmetic.

### What the simulation writes

The writer walks a singly linked list rooted at simulation `0x100B00D4`,
each node `0x65F` bytes with its successor at `+0x65B`, counts the nodes,
and returns without writing when there are none. Otherwise it seeds the C
runtime's generator from the clock, opens the file, writes the count as an
`i32`, and for each node writes, in order:

- `0x19` bytes from the node's start, the name; the shell appends `STD`
  to it to name a `MEK` resource, so it is the five-character chassis key;
- `0x32` bytes from node `+0x4E1` and then two zero words, which together
  are the format's `0x3A` label;
- eight groups of `0x28` bytes, one per section: the section's three
  floats converted to integers (front armour, rear armour, internal
  structure, as adjusted below), `0x18` bytes from node `+0x3D + section *
  0x28`, and two 16-bit words from `+0x55` and `+0x57` of the same stride;
  this is the format's `block_a`;
- `0x140` bytes from node `+0x51B`, the format's `block_b`;
- 96 words, each a fresh `rand()`, the format's `block_c`.

So `block_c` is not a recorded state. It is a roll per critical slot,
generated when the file is written and judged when the shell reads it. The
nodes are freed as they are written.

The writer runs from the mission's teardown (`0x10047529`, through the
one-line wrapper `0x100599EE`) beside the routines that write the result
block and the handoff, on every mission end whatever the outcome; the
shell's gate is what makes salvage a reward for success.

### Which Mechs are candidates

Nodes are added by `0x10059A10(mech)`, whose only caller is full-unit
destruction, `0x10035EF6`, at three sites, so **a Mech becomes a salvage
candidate at the moment it dies**, and only if:

- it is on the local player's side (`[obj+8]` equal to the player object's),
  whether it is the player's own Mech (`+0xDD4 == 5`) or a lancemate's,
  which is the recovery of the company's own wrecks; or
- the attacker is the local player, the victim is a Mech (`[obj][0] == 1`)
  and its relation to the player (`0x1002A7C1`) is `1`, an enemy. An enemy
  destroyed by a lancemate, by a vehicle or by its own heat is not a
  candidate, and neither is a neutral.

The Mech class also holds the Elementals' battle armour (`BODYARMR`), the
hovercraft and some vehicles and stand-ins flown through a Mech's records,
and nothing recorded of the writer or the loader excludes them, so the
original most likely offered them (inferred). This project does not: see *A
player salvages only Mechs* below.

[The damage specification](damage-resolution.md)'s account of the routine
records the first site and, at the third, the tally it shares the branch
with; the call is on that branch too, and the specification is amended.

The node carries: the chassis key, from a 22-byte-stride name table at
simulation `0x100AFA45` indexed by the actor's chassis id; `0x18` bytes
from `+0xED3`; the eight-section table from the pointer at `+0x58`, each
section's three floats (front armour, rear armour, internal structure, in
that order as the shell reads them) and `0x1C` more bytes; `0x70` from
`+0x102B`; `0x300` from `+0x109B`; the `0x32` label from `+0xE89`; two
words from `+0x13CD` and `+0x13D1`; and `0x140` from `+0x60`, the format's
`block_b`. Two adjustments are applied before the node is complete:

- **front and rear armour are divided by the difficulty**: by 1, 3 or 4
  for the difficulty byte at `[0x100AEA44]+5` reading 0, 1 or 2, the same
  byte the damage specification's three multipliers come from. What was
  left on a wreck is what the shell offers to repair;
- a section whose internal structure and either armour face are at or
  below the threshold constant at `0x10088268` has all three zeroed, which
  is what the shell's condition function reads as destroyed.

## The debrief gate

The debrief constructor `0x1001EDE1` decides whether the debrief shows a
salvage button. It sets three globals: `0x100C99D0`, the record count read
from the file (zero when the file is absent); `0x100C994C`, "no
opportunity", initially `1` and cleared when the count is positive; and
`0x100CAEB4`, whether the button is offered. Then, in career mode only
(`shell_mode` at `+0x23BB` equal to 1; any other mode skips the table and
clears the button at `0x1001FEA0`), it takes the name at career `+0x166`,
splits it into its three-letter prefix and the digit that follows (`atoi`
of the fourth character), and consults a table compiled into the routine.

**The name at `+0x166` is the contract's scene, not its definition.** The
campaign loader's `CPGN` case (`0x1006C297`) copies it from the header's
scene field (byte `0x14` of the chunk), or writes `ran%dscn1` for a random
contract (`0x1006C27C`). The table's Mercenary-contract prefixes (`big`,
`dou`, `med`, ...) name scenes only: no definition carries them. A
definition that flies another's scene is gated by the scene: `BETVCAM1`
to `BETZCAM1`, the counter-insurgency contract's second run (reached from
the training contract), fly `BET1SCN1` to `BET5SCN1` and take the `bet`
row's answers for missions 1 to 5. Keyed on the definition's name they
read digit 0 and were refused. The census of every definition whose name
and scene answer differently (39, each allowed by its scene) is
`mercs-shell`'s `salvage_gate` test; the Kodiak award (below) reads the
same field.

| Prefix | Salvage allowed |
| --- | --- |
| `bet` | missions 1, 3, 4, 5; not 2 |
| `gra` | 1, 2, 3, 5; not 4 |
| `iva` | 1 only |
| `lut` | 1, 2, 4, 5, 6; not 3 |
| `mcc` | 3, 4, 6, 7; not 1, 2, 5 |
| `tra` | 4 only |
| `spa`, `wol`, `big`, `dou`, `dow`, `med`, `mou`, `myb`, `out`, `rev`, `rog`, `sur`, `sol` | every mission |
| `buz`, `dom`, `rec`, `wou`, `ran` | never |

`ran` is the random contract; the generator's own evaluation text says
"Salvage Rights: Poor", and the table agrees. A prefix not in the table
leaves the allowance at its default of not allowed.

The button is offered when the table allows, the count is positive and the
outcome the ingest reads is the success code, with two overrides: career
`+0x2433` set with a success offers it regardless of the table, and the
`out` prefix's third mission offers it when the salvage screen has not yet
been opened this debrief (`0x100F5044` clear), regardless of the count.
That last case pairs with the loader's Kodiak award below. When it is
offered, a `salv` button is created at (250, 422).

The debrief text `0x1001D4EC`, reached from the text builder `0x1001E89A`
on a success in career mode, appends "No opportunity for salvage was
available" when `0x100C994C` is set, or "No mechs were salvaged" when it is
clear and the count is zero. The shell also carries the strings "Salvaged
Mechs:" and "Salvaged weapons:". **Settled 2026-12-23**: they list the
contract's own salvage lists, which the DOS release hands over and Titanium
switched off when this screen came
([contract progression](campaign-contract-progression.md), *What a won contract
hands over*).

## The salvage screen

`Salvage.cpp` is one screen, entered from the debrief's button through the
window procedure. Its constructor `0x10069BC0` calls the loader; when the
loader returns no candidates it shows "No salvage !!!!!" and the screen
does not open. Otherwise it builds:

- five category tabs, `bcmiss`, `bcenrg`, `bcproj`, `bcequp`, `bcammo`,
  which are modes 0 through 4 of the same classifier the store uses
  (`0x10061B13`: missiles, energy, projectile, equipment, ammunition), and
  a chassis mode 5 with its own button `chss` and a `rchass` control;
- `take`, `leave`, `bcexit`, `msback`, an `arrow` for the next candidate,
  and eight section buttons that set the selected section at record
  `+0x364`, hidden for a destroyed section;
- working copies of the four owned lists: primary A and B (`0x100DDBA0`,
  `0x100DB854`) and inventory X and Y (`0x100EDA58`, `0x100DB84C`); a
  discard list (`0x100DB850`); a 200-entry array of taken criticals
  (`0x100ED738`); and the candidate records as two `0x9D3` arrays, A and B,
  sized for the count plus thirteen.

Its handler `0x10065E2F` gives the buttons these meanings:

- **buttons 2 to 7**: choose mode 0 to 5 and redraw (`0x100647CF`);
- **the arrow**: select the next candidate (`0x10069105`), which also hides
  the store button when the candidate's storable flag is clear;
- **take** (button 8), in a category mode (`0x100652B8`): move the
  selected critical from the candidate into the taken array. Refused with
  "Cannot store any more items" when the working inventory's slot count
  (X items by their slot sizes, Y items as one each) plus this item's would
  reach 201; refused with "Cannot store any more criticals" when more than
  17 items of the mode's class are already taken; refused with "Selected
  critical cannot be moved" for codes 7000 through 7900, 9000 and 9500. A
  code occupying several slots is taken once with its count and cleared
  from every slot on both the A and B copies;
- **take** in a category mode when the selected row is on the discard
  list (`0x1006565A`): return it to the working inventory; in chassis mode
  the same button only refreshes (`0x10064049`);
- **leave** (button 9), in chassis mode (`0x100659C6`): move an owned Mech
  from the working hangar onto the candidate pile, clearing its assigned
  crew's Mech link; refused with "Can't discard last remaining mech" when
  the working hangar holds one. In a category mode (`0x1006581F`): move an
  inventory item, from X or from Y in ammunition mode, onto the discard
  list;
- **store** (button `0x12`, chassis mode, `0x10065C2E`): move the shown
  candidate into the working hangar as A and B records and close the gap
  in the pile; refused with "Cannot store any more 'mechs!" when the
  working hangar would exceed twelve. That is the hangar's capacity from
  the lab specification, applied here before the commit.

On any message that leaves the screen but the one that merely repaints
(`0xC004`), and unless the message is one of three that bypass it
(`0xC02E`, `0xC002`, `0xC02B`), the handler prompts "Accept Salvage ?"
with Yes and No. No keeps the screen. Yes commits. Then, unless the message
is `0xC02E`, the file is removed, and unless it is `0xC00A`, `0x1001D1D3`
is called, the routine the mission-result specification names as the root
of the debriefing path; whether that re-runs the settlement is an open
item. Every control and list is freed.

**This project's screen differs in layout only (2026-09-25).** The owner
found the original's layout slow: one candidate at a time, behind the
arrow, and one category mode at a time. Finding every part meant visiting
every candidate in every mode. So this project's screen:

- lists every candidate's parts at once, with ALL and the five categories
  as filters;
- takes a part from any candidate straight from the list, and takes
  everything shown in one press;
- shows the selected part's candidate, sections, hold slots, category
  count and company stock beside the list;
- gives each storable candidate its own STORE MECH.

The verbs, refusals, limits and working copies above are unchanged, and
each action still goes through the session's own take, store, leave and
return.

## The loader and the yield rule

`0x100675E8` reads the file in the confirmed grammar and builds each record
into a `0x9D3` primary record:

1. the name with `STD` appended names a `MEK` resource, and the primary
   record builder `0x10047700` produces the stock configuration from it;
   the same builder the campaign loader uses for a Mech for sale. The
   record's `MEK` file name at `+0x9A3` becomes the name with `MER.MEK`
   appended. A name whose resource the builder cannot produce is skipped,
   and the count is reduced accordingly;
2. `block_a`, read as eight groups of ten words, fills the record's
   location table: word 2 to `+0x8E0`, word 0 to `+0x8E8`, and word 1 to
   `+0x8EC` for sections 1, 2 and 3 only, with `-1` there for the rest.
   The format document's correspondence is this routine;
3. the label becomes the record's display name at `+0x00`; the selected
   section is 0;
4. the record is duplicated as its B twin; the B twin keeps the stock
   criticals, and the A record's criticals are then judged slot by slot.

The judgement, for each section and each of its slots (twelve, or six for
sections 0, 6 and 7): the section's condition is `0x1004AE6F(record,
section)`, 0 through 3; the slot's roll is `block_c[slot + section * 8]`
modulo 100; the slot's class is `0x10061B13(code)`, where 4 is ammunition.
A slot that is empty, whose code's hundred is not a class, or that has
already been judged as part of a multi-slot item is left alone, except
that a section at condition 3 empties it. Otherwise:

| Condition | Roll | Result |
| --- | --- | --- |
| 0 | under 21 | destroyed: code cleared, state 2 |
| 0 | 21 to 54 | damaged, state 1; ammunition intact, state 0 |
| 0 | 56 and above | intact, state 0 |
| 1 | under 30 | destroyed |
| 1 | 32 to 64 | damaged, or intact for ammunition |
| 1 | 66 and above | intact |
| 2 | under 46 | destroyed |
| 2 | 46 to 94 | damaged, or intact for ammunition |
| 2 | 96 and above | intact |
| 3 | any | destroyed |

The rolls the table does not name (55; 30, 31 and 65; 95) fall through
every branch and leave the slot's state at its initial `-1`. That is what
the code does, and a reimplementation should reproduce the thresholds as
written rather than close the gaps. The state lives at `+0x4E8` in the
same `8 x 12` shape as the criticals. A code present in other slots takes
the judged slot's code and state, so a multi-slot item is one item.

Afterwards a section at condition 3 has every slot cleared; the weapon
table at `+0x2F0` (fourteen code and section pairs) and the ammunition
table at `+0x28C` (twenty-five codes) are rebuilt from the surviving
slots, classes 0 to 2 into the first and class 4 into the second, each
code once; both are copied to the B twin; and both records go through the
recompute chain `0x1004AD22`. A storable flag per candidate is then set
from `0x1006729D(index)`, below.

**The B twin is the repair reference, and a stored wreck keeps it
(tester feedback, 2026-12-19).** The repair screen takes its reference
record from owned primary B: every write of the reference global
`0x100DB774` (at `0x1005EB59`, `0x1005FEDC` and `0x1005FFAB`) stores what
`0x10047500` finds in `0x100CD10C`, and `0x1005C922` and `0x1005FCA2`
restore each cell where the working record differs from it. So in the original a head shot's
cockpit, sensors and life support are cleared from A and still held by B:
destroyed, and the bay repairs them at their price. This project built the
hangar Mech from A alone, with no reference, so a salvaged Mech lost its
destroyed sections' fixed components for good: the lab counted their slots
free (a head of six showed six) and parts could be fitted there. A tester
found it on his salvaged Mechs. `Candidate::from_record` now gives the
Mech a repair reference holding every fixed component (shoulder to life
support, 7300 to 7999) its destroyed sections lost; the weapons, bins and
equipment a destroyed section held are not carried, as before.

The lab holds such slots (`lab::held_for_repair`): a slot whose reference
holds a fixed component the configuration has lost is shown *Lost ...
(repair)*, is not counted free, and takes no part, refit critical or
engine critical. That is a departure from the original's placement in both
rulesets: `0x10015485` skips only actuator positions its baseline still
holds, so its lab would fill a destroyed cockpit's slot. The same holds for
a company Mech back from a mission with a section or a sensor destroyed.

Careers saved before this are mended once when they load
(`Shell::mend_fixed_components`): each hangar Mech is matched to its
chassis's archive configuration, the fixed components it lost track of
return to its reference (and to the configuration where the section
stands), and a part fitted into their slots comes off whole into the
inventory. The engine is left alone, since a refit moves it.

### Whether a candidate can be stored whole

`0x1006729D(index)` decides whether the store button is offered for a
candidate, and it is where a clean kill pays. A section's condition is
`0x1004AE6F(record, section)`: `3`, destroyed, when front armour, rear
armour and internal structure are all at or below zero; otherwise a
damage level from 0 to 15 is computed twice, from front plus internal and
from rear plus internal, each against the maximum packed in the location
record's fifth word, the larger taken, and the condition is `0` at level
0, `1` from 1 to 11, and `2` at 12 and above. Then:

- **a destroyed centre torso (section 2) is never storable**;
- count the sections at each condition, `n0` through `n3`. **Seven or
  more intact sections is storable outright**, which is what a head shot
  leaves: the head destroyed and the other seven untouched. So are six
  intact with one lightly damaged; four or more intact with fewer than
  five lightly damaged and at least six of the two together; and two or
  more intact with fewer than six lightly damaged and at least six of the
  two together;
- otherwise a chance is set and rolled against the candidate's own roll
  block (its `index`th word, modulo 100; a quirk, since the block is
  indexed by the candidate's position rather than by a slot): 90 for one
  heavily damaged section with at least six others intact or light, or
  for at least one light section with at least six intact; 80 for two or
  three light with at least four intact; 70 for four or five light with
  at least four intact; 60 for six or more light; 50 for one heavy with
  at least five intact or light; 40 for two or three heavy with at least
  four intact or light; 30 for four or five heavy with the same, for one
  or two destroyed sections, or for more than six heavy; 5 for three or
  more destroyed; and 0, never storable, for every other mix. A roll under
  the chance is storable, again unless the centre torso is destroyed.

A candidate that is not storable is still on the pile for stripping.

**The Kodiak.** When the scene at `+0x166` has the prefix `out` and its
digit is 3, the loader appends one more candidate built from `KDK00STD`,
named `KDK00MER.MEK`, storable, unjudged, with its tables rebuilt from the
stock configuration. The debrief gate's override for the same contract is
what makes the button appear for it. This is the story's Kodiak award,
authored in code rather than in a definition.

## The commit

`0x10069597` runs on Yes. The working copies of primary A and B and
inventory X and Y replace the career's four owned lists, each list
re-created with the same element callbacks the career uses; the discard
list's records are freed. Then each stored Mech, kept as a pair of
`0x9D3` copies in two static arrays counted by `0x100F50B0`, becomes an
owned pair:

- the two digits after the designation's three-letter prefix are set to
  the largest such number among owned Mechs sharing the prefix. The
  routine takes the maximum and writes it back without adding one, so a
  stored Mech takes the same number as the highest existing one; recorded
  as read, and a candidate for the divergences document rather than a rule
  to keep;
- the era year at `+0x9C3` is the chassis table's seventh field for the
  record's chassis key, looked up by `0x10048F0C`;
- `0x10048DF5(record, owned A)` runs, unread;
- the assigned crew at `+0x98C` is `-1`; the identity at `+0x990` is drawn
  from the career's issuer (`0x10048D73`) and shared by the pair; the
  recompute chain runs on the A record; the selected section is 0;
- the pair is appended to owned A and B.

Nothing is charged. Salvage costs nothing and pays nothing directly; its
value enters the career as Mechs to fly or sell and parts to fit or sell,
through the lab specification's valuation.

## An observation for the progression specification

`0x1001CE81`, called by the debrief text builder on a success in career
mode, walks two lists and rolls `rand() % 100` against a per-record
percentage: offered support records against `+0x12`, and the records on
`0x100CD130` against `+0x9C7`, setting an availability byte (`+0x09` and
`+0x9CE`) from the outcome. The progression specification reads
`0x100CD130` as the starting-Mech list consumed at career creation. Both
readings can hold, but the roll means the list is also consulted after a
mission, and the `SMHL` record's extra word at `+0x9C7` is a percentage.
*Settled 2026-09-23:* no instruction in the shell reads `+0x9CE`, and nothing
moves an entry of `0x100CD130` into the hangar in mode 0. *And 2026-12-23*:
the other list is the definition's `SWNL` items, not support records; both are
the contract's salvage, live in the DOS release. A novice pilot's
Mechs come from the definition's offered list instead. See *The start
definitions* in [contract progression](campaign-contract-progression.md).

## Remaining unknowns

- The `0x18` bytes after each section's three floats, and the `0x70` and
  `0x300` blocks the node carries that the writer does not emit.
- Whether `0x1001D1D3` after the screen re-applies the settlement.
- `0x10048DF5` on the commit.

## A contract's promised salvage (OpenMercs departure, both presets, 2026-12-19)

Thirteen contracts' *ComStar contract evaluation* declares salvage rights
(`terms::AUDITED`). On four the table refuses the scene the first mission
flies: `SIG1CAM1` ("Excellent"), `MCC1CAM1`, `TRA1CAM1` and `TRAWCAM1`
("Poor"; the last two both fly `TRA1SCN1`). Read mission by mission, the
table is deliberate: it refuses salvage where the unit leaves the field,
raids and runs, works covertly, trains or escapes, and it keeps the TRA
contract's promise on `TRA4` and the MCC contract's on `MCC3`, 4, 6 and 7.
Only Sigurd's promise is kept on no mission: `sig` is not in the table.

**By the owner's decisions of 19 December, in Classic and in Enhanced**
([ADR 0294](../decisions/0294-a-salvage-promise-the-table-keeps-nowhere.md)),
the first mission of a contract whose evaluation promises salvage and whose
missions the table allows **none** of offers the button and its pile. That
is `SIG1CAM1` alone. `MCC1CAM1`, `TRA1CAM1` and `TRAWCAM1` keep the table's
answer. The table is unchanged (`salvage::allowed`); the departure sits
above it in `salvage::contract_allowed`, as
`salvage::a_promise_the_table_keeps_nowhere`, and reads two audited tables:
the evaluation must be the audited one (`terms::promises_salvage`), and the
record of where the table keeps each promise
(`terms::AUDITED_SALVAGE_KEPT`: each contract's missions, every definition
its success and failure successors reach until the contract ends, and how
many the table allows) must say none. No definition is named in the code.
The career mode only, as the gate; never a generated contract.

`mercs-shell`'s `salvage_gate` test `where_the_table_keeps_each_salvage_promise`
derives `AUDITED_SALVAGE_KEPT` from the archive, and
`the_promise_opens_exactly_one_definition` loads every definition and names
any definition other than `SIG1CAM1` the departure opens.

**The declared word changes nothing.** No module of the original holds
"Excellent" or "Good"; "Salvage Rights" and "Poor" occur once, in the
random contract's evaluation template, which is printed and never
compared. The gate reads the scene; the pile, the yield and the storable
chance read the wrecks alone. So "Poor" and "Excellent" recover alike,
here as there.

## The debrief says why there is no salvage (OpenMercs, both presets, 2026-12-19)

Where a won mission of a contract that declares salvage rights offers none,
the debrief's salvage line says why, in place of "Salvage: none on this
contract.", on the desktop and on touch, in Classic and in Enhanced. The
reason comes from an audited table keyed by the scene
(`salvage::AUDITED_WITHHELD`), never from prose at run time, so a second
run or a failure branch flying the same scene carries it too
(`TRAXCAM1` on `TRA2SCN1`, `SIG5CAM1` on `SIG2SCN1`, `IVA5CAM1` on
`IVA3SCN1`). The lines are one table, `salvage::WITHHELD_LINES`:

| Reason | Scenes | The debrief's line |
| --- | --- | --- |
| The unit withdrew | `BET2` (the governor's evacuation), `GRA4` (leaving Gravenhague), `IVA3` (fleeing to the DropShip; `IVA5CAM1` flies it too) | Salvage: none. The unit withdrew from the field. |
| A raid behind the lines | `IVA2`, `IVA4` (destroy the landing field, "then escape as quickly as possible") | Salvage: none. A raid behind the lines leaves no time to recover anything. |
| A covert operation | `LUT3` (the Jaguar commander's assassination), `MCC1` and `MCC5` (the secret base), `MCC2` (the ambush from the cave) | Salvage: none. A covert operation leaves nothing behind. |
| A training exercise | `TRA1` to `TRA3` | Salvage: none. Nothing is recovered from a training exercise. |
| An escape | `SIG2` (the breakout), `SIG3` and `SIG4` (the run for the DropShip) | Salvage: none. The unit escaped and could not stop to recover anything. |

`SIG1` would be a raid ("destroy the airfield and proceed to Nav Beta where
you can escape"), but its promise opens it. A lost mission keeps "Salvage:
none on this contract."; so does the other career mode, which offers no
salvage at all, a generated contract, and a refused mission of a contract
that declares nothing (`MAS3CAM1`, `MAS6CAM1` and the like).
`mercs-shell`'s `salvage_gate` test
`every_refused_mission_of_a_promising_contract_says_why` holds the table to
the archive: every mission of those contracts the gate refuses has a
reason, the table names exactly the scenes they fly, and no mission the
gate allows has one. The debrief record carries the reason
(`DebriefRecord::salvage_withheld`); it is not saved, so no save changes.

**Where the reason is drawn** (the owner, 2026-12-20, both presets). The
reason stands with the results, in the weight of the "Cash bounty" line,
not small and dim at the report's foot. On the desktop it is the line
directly under the cash bounty (or under the objectives table where no
bounty is paid), in its size and colour; where the text draws no table (a
text not on file) it stays at the foot in that weight. On touch the right
column (OBJECTIVES and SETTLEMENT) is full, so it is the report pane's first
line, beside OBJECTIVES and above the fold however long the report, in the
bounty's size and colour there. The report below it moves down by the
line's height and spacing; the Settlement's counting figures do not move.
The other salvage lines ("this contract allows recovery", "none on this
contract") keep their place and weight at the foot.
`contract_screen_tests::the_no_salvage_line_sits_with_the_results` holds
MCC1 and TRA1 to this at 1280 x 720, 1920 x 1080 and on the touch frame.

## A player salvages only Mechs (OpenMercs departure, both presets, 2026-12-20)

The owner: Elementals, and anything else that is no Mech, are not salvage
([ADR 0308](../decisions/0308-a-player-salvages-only-mechs.md)). The
recovery kept the original's candidate test and built each record from the
chassis table's row for the chassis the actor stands on. The census
(`mercs-client`'s `salvage_census_tests`: every actor of the 47 scenes the
82 definitions with salvage rights fly, destroyed in turn by the player,
through the client's own recovery) found 352 offers, 19 of them no Mech:
the 17 SJ Elementals of `lut1`, `lut4`, `wol3` and `wol5` (`elm00std` on
`bodyarmr`, kept as `isb00`, the table's battle-armour row), and `mcc4`'s
"Crippled Atlas" and "Damaged Orion" (`mbt00std`, a tank's configuration,
kept as a stock Atlas and Orion). A stored Elemental was a one-ton "Mech" the
bay listed, repaired, sold (1,538,640 C-bills in the case measured) and
launched.

**Now** a wreck is a candidate only where its **configuration** (the spawn
record's, from the assembly report) is a Mech a player may own,
`catalog::a_players_mech`: its key has a chassis-table row, and the row
weighs a Mech's tonnage (the table's two battle-armour rows weigh 1 t, its
aircraft rows -1). It is the test multiplayer's lists ask
(`mercs_server::a_player_may_fly` calls it). `salvage::candidate_allowed`
asks it in single player and in co-op, after the original's side, class and
killer tests. A Mech's configuration flown on another Mech's chassis is
still kept as that chassis's stock Mech (`big1scn1`, `mcc7scn1`).

A career saved before this with one stored, or with one on a pile not yet
accepted, keeps it: the load keeps the career as saved, and the Mech still
sells. Nothing else in a career puts a Mech in the player's hands from the
spawns: the stores' Mechs, the start definitions' and the Kodiak are
authored by name, and all are Mechs (`salvage_gate`'s
`every_mech_a_definition_puts_in_a_careers_hands_is_a_players_mech`).

## Related specifications

- [Mission result ingestion and career settlement](campaign-mission-result.md)
- [Damage resolution](damage-resolution.md), for full-unit destruction
- [MechLab, store, bay and repair transactions](campaign-lab-transactions.md)
- [Campaign contract progression](campaign-contract-progression.md)
- [Salvage record file](../formats/salvage-mw2.md)
- [Shell career save container](../formats/save-shell-career.md)


## M6 implementation audit (2026-09-14)

Fresh read-only decompilation and instruction checks underpin the implementation
in `mercs-campaign/src/salvage/recovery.rs`. Local evidence logs are
`out/m6-salvage-{recovery,state,items,instructions,transactions}.log`.

Corrections to the earlier prose:

- The installed records contain eight-character names ending in `std`. In
  `0x100675E8`, the decompiler's array base is three bytes before the logical
  string. Its indexed S/T/D writes replace the final three characters; they do
  not append another STD. All three installed records now resolve, alongside
  the 63 stock configurations (733 recoverable groups).
- Salvage's bins retain canonical MEK-derived codes: 11001 resolves to ammunition
  catalogue row 10 via `(code-10000)/100`. The lab's expanded calculation
  namespace cannot be passed to this converter. The implementation isolates the
  salvage conversion rather than changing approved lab calculations.
- `0x10048DF5`, previously unread, scans for the first unused two-digit serial
  across the owned list and rewrites the designation. The intermediate maximum
  assignment in the commit does not create the final duplicate claimed above.
- `0x1006565A` has no capacity check when taking an item back from discards. It
  selects the first matching class/index and prefers the first later intact
  duplicate. `0x1006581F` uses the reverse preference when leaving an item.
- `0x10061C29` classifies an X inventory record's index times 100 before choosing
  the weapon slot count, falling back to one. Y ammunition always counts one.
  This is distinct from Store's equipment-slot calculation. Keep that distinction
  in both the action and its capacity readout.
- The taken-category check refuses when the count already exceeds 17, so the
  18th is admitted and the 19th refused. The documented yield threshold gaps
  were cross-checked at instruction level and remain unassessed states.
- The CASE conversion rounds to a hundred then compares against 9550. That arm
  is unreachable; the safe compiled-result choice and bounds on an out-of-range
  candidate roll are explicit in ADR 0028, not claimed as defined legacy output.

**A stored wreck's damaged parts (OpenMercs, both rulesets, [ADR 0336](../decisions/0336-a-damaged-part-is-repaired-only-where-it-is-paid-for.md)).**
The original stores a wreck without reading `+0x4E8`, and its Mech has no place for a part's condition, so every part
the screen called damaged came off in the lab intact. `SalvageSession::store` now marks them on the Mech
(`Mech::damaged_parts`): fitted, damaged, of no use in flight until the bay repairs them, and damaged when they come off.
A company Mech left on the pile shows its own there. The wreck's line counts them.

The +0x4E8 table's scalar consumers are the salvage loader, display and item
transfer. Yield damage tags extracted inventory; destroyed critical codes are
removed from stored configurations. This is not evidence that individual combat
critical hits persist through the campaign, which remains separate work.

M6 uses working copies and settles the mission once before salvage. Accept commits
inventory/Mechs, clears pending recovery and autosaves without calling settlement.
Pending inputs and draws survive saves in SALV v1. Mission candidates use the
victim's own side, class and player kill attribution; no aggregate-kill proxy.
The producer's zeroing threshold at simulation 0x10088268 is 0.0.

**A record's sections are the Mech's at its death (2026-09-25).** Until
then the client read each wreck's sections at mission end. A wreck goes on
taking damage after it dies: from its own burn, from splash, and from
scripted nukes. The owner's `Wol1Cam1` salvage showed head kills with every
section destroyed.

A probe measured sixteen deaths on `med1scn1`, `wol1scn1`, `lut1scn1` and
`mcc1scn1`:
- eleven lost more sections after death;
- 74 sections were destroyed at the deaths, and 102 at mission end;
- a cockpit kill on `mcc1scn1` died with nothing destroyed and ended with all
  eight gone;
- wreck structure ran to about −3 × 10⁷.

The node the original builds at `0x10059A10` copies the section table at
full-unit destruction. So `MechState::sections_at_death` is set once by
`light_death`, which is this project's full-unit destruction, and
`mission_recovery` reads it.

**And in the chassis's own figures (2026-09-25).** The original divides the
node's armour by the difficulty (above), and leaves structure as it stands.
This project's durability lever (ADR 0014) scales **both** at load, so
`recovery_sections` divides both by it, as the lance's return does
(`combat::returned_config`). It had divided the armour alone, and a salvaged
Timber Wolf was stored at 222 structure of 114.

With the snapshot, seven of the sixteen records differ from the end of the
tick the Mech died on, all in the head alone. The record has the head at or
below zero; later in that tick the head reads one point. **This is the
original's order, not a fault.** [Damage resolution](damage-resolution.md)
records two facts:

- a destroyed section's component sweep runs before its location arm;
- the cockpit's critical arm (`0x10037664`) has no unforced gate.

So a head going sweeps its cockpit, and full-unit destruction builds the
node there, with the head spent. Only then does the head's own arm draw its
one in five, and four times in five it restores one point to a Mech that is
already dead. A destroyed head is therefore fatal whenever the head holds a
cockpit, and the record keeps it destroyed.

## Leaving salvage is confirmed (OpenMercs, 2026-12-16)

Tester feedback item 20. The original's recovery screen accepts at once, and a
part left on the field is gone. Here ACCEPT asks first whenever something would
be abandoned, and settles at once only when nothing would.

**What counts as left**, over the whole session whatever the filter shows
(`SalvageSession::left_behind`):

- a wreck that could be stored whole and is still on the pile, listed once with
  the takeable parts on it (its parts go with it either way, so they are not
  counted again);
- takeable parts on a wreck that can only be stripped (the engine, gyro,
  cockpit and actuators never count: they cannot be moved);
- a company Mech put on the pile this visit;
- items from the company's stores marked to leave.

A visit that took nothing reads *Leave all salvage*; a partial take reads
*Leave remaining salvage* and lists what the company keeps.

**The answers.** REVIEW SALVAGE is focused when the question opens and returns
to the draft exactly as it was: picks, selected part, filter and each list's
scroll. Escape, a pad's B and Android's Back are REVIEW. LEAVE REMAINING
SALVAGE settles the recovery. The press that opened the question cannot answer
it: LEAVE is dark until that button or key has been let go. Changing the draft
withdraws the question. BACK with no question up is still the separate
*discard the picks* action and leaves the recovery pending.

**Settlement is saved before it is applied** (`Shell::settle_salvage`). The
career the draft would make is written to the autosave first and replaces the
live career only when the write succeeds. A failed write leaves the draft, the
pending recovery and the career as they were, with a notice, to be accepted
again. The ownership check (`the career changed; reopen salvage`), the hangar's
twelve, the hold's 200 and the eighteen a category are unchanged. Salvage moves
no money and no date.

A scripted career with no player to ask calls
`Shell::accept_salvage_leaving_the_rest`. No screen does.
