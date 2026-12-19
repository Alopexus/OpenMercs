# Mission result ingestion and career settlement

Status: file-based shell/simulation boundary, mission result block layout,
its producing side, payment rule, expense rule, career mutation ordering and
the roster cleanup loops confirmed; the absence of any mission-derived personnel field write is
**`confirmed` since 2026-09-11**, the one callee having been read and found empty; several result-block fields and
the internal grouping of the career handoff block remain neutrally named

## Source identity

- Campaign/shell module: `MW2SHELL.DLL`
- Shell SHA-256:
  `3216B2F1FFD752796CBDCE831F1DE87EE4C969600FA92695DAC3AADCB25828D3`
- Simulation module: `mercsw.dll`
- Simulation SHA-256:
  `0E3D7CCCB004EB7DC9FF8F6E9935AE1A9A71DEE3A69E52DBFD1CF42543662376`
- Mission result writer (simulation): preferred address `0x100424DD`
- Mission table materialiser (simulation): `0x1003FCA0`
- Payment accumulation: preferred address `0x1001BB15`
- Contract compensation: `0x1001E89A` (career-mode debrief text), summed by
  `0x1001B7E0`
- Periodic expense accumulation: `0x1001B6FF`
- Independent expense breakdown screen: `0x100284C0`
- Career mutation after debriefing: `0x1001D1D3`
- Roster/inventory cleanup: `0x1001CCBD`
- Evidence types: `static`, plus read-only inspection of locally installed
  runtime state

Addresses apply only to these exact module hashes. Only structural offsets,
counts, and scalar constants are recorded here; no original file content is
stored in the repository.

## The shell and the simulation never share memory

The campaign shell and the simulation are separate modules that do not run
concurrently and do not exchange pointers. The complete handover is:

1. the shell writes a mission launch parameter file;
2. the shell saves the career;
3. the shell posts a quit message and exits;
4. the simulation runs the mission and writes result files back;
5. the shell restarts, reloads the career, and opens debriefing.

Five fixed-name files form the named result/launch boundary. **Corrected
2026-09-14:** simulation teardown also rewrites generated MEK files with
surviving criticals, weapons and ammunition records. See
[Combat return](campaign-combat-return.md). The five named files' sizes on the
locally installed tree are:

| Boundary file | Installed size (bytes) | Written by | Read by |
| --- | ---: | --- | --- |
| career save | 85,889 | shell | shell |
| mission result block | 2,516 | simulation | shell |
| career handoff block | 214 | simulation | shell |
| mission launch parameters | 836 | shell | simulation |
| salvage records | 3,325 | simulation | shell |

The salvage file is written at mission end and consumed by the debrief and
the salvage screen; see [Campaign salvage](campaign-salvage.md).

A byte search over the simulation image finds the mission-result,
career-handoff, and salvage file names, and does **not** find the career-save
name. The career save is therefore shell-owned: the simulation neither reads
nor writes it. Confidence: `confirmed`.

Note that the mission result block is exactly the same `0x9D4` size as the
`mission_block` member embedded in the career record at `+0x243B`, and the
`0x50` bytes the shell consumes from the career handoff file are exactly the
`career_handoff_block` member at `+0x2E0F`. The record carries a copy of both,
which is how an explicit save/load cycle can re-export them; see
[Shell career save container](../formats/save-shell-career.md).

## Mission result block

Fixed size `0x9D4` = 2,516 bytes.

| Offset | Type | Meaning |
| ---: | --- | --- |
| `+0x00` | `char[4]` | tag |
| `+0x04` | `i32` | objective record count |
| `+0x08` | `i32` | `unknown_08`; no recovered consumer |
| `+0x0C` | `i32` | `unknown_0c`; observed `-1` |
| `+0x10` | `i32` | mission outcome code |
| `+0x14` | record[48] | objective records, stride `0x34` |

The record array capacity is exactly 48, because the block tiles precisely:

```text
0x14 + 48 * 0x34 = 0x9D4
```

That exact fit confirms both the capacity and the total block size. A parser
must still reject a declared count above 48 rather than trusting the header.

Mission outcome codes at `+0x10` are handled by two independent classifiers,
which agree:

| Code | Handling |
| ---: | --- |
| 2 | success in both classifiers |
| 0 | handled as failure |
| 3 | handled as failure |
| 4 | handled as failure |
| other | reaches a diagnostic path |

The individual authored distinctions between 0, 3, and 4 are not recovered.
Preserve the raw code; do not collapse the three failure codes into one value.

### Objective record

Stride `0x34` bytes.

| Offset | Type | Meaning |
| ---: | --- | --- |
| `+0x00` | `i32` | outcome: 0 failed, 1 successful, other values unknown |
| `+0x04` | `i32` | objective kind; 0, 1, 2, 4, and 8 are handled |
| `+0x08` | `i32` | `unknown_08`; no recovered consumer |
| `+0x0C` | `i32` | elapsed whole seconds; negative means not applicable |
| `+0x10` | `i32` | the objective's **mandatory** flag |
| `+0x14` | `char[32]` | description text |

The field at `+0x08` takes values that superficially resemble elapsed times in
the sampled block, but no consumer reads it. That resemblance is not evidence,
and the field keeps a neutral name.

## The producing side

**When the writer runs is not this document's, it is
[mission-end.md](mission-end.md)'s.** `0x1004761E` calls it from the
simulation's teardown, and what got the simulation there is one of two
latches — the objectives resolving, or the player's own Mech being
destroyed. The second writes no status anywhere, so the outcome code below is
still the `0` an unfinished mission carries, which both classifiers read as a
failure.

Writer: preferred address `0x100424DD` in the simulation module. It reads one
runtime mission group and writes the whole `0x9D4` block in a single `fwrite`.
The runtime group is materialised from the serialized `MTBL` table by
`0x1003FCA0`, and reading the two together settles four things this document
previously listed as unrecovered.

**The block describes one star, not the mission.** The writer selects a single
runtime group through a global index. A mission with several stars therefore
produces one block per debrief rather than a merged objective list.

**Only visible objectives are emitted.** The loop skips any runtime record whose
visibility flag is clear — the flag the materialiser sets from the serialized
`'V'` marker. An objective hidden by a control operation is absent from the
debrief entirely, rather than present and marked hidden.

**The verdict outside the shell** (this project's, wave 5's G15, ADR 0094):
the debrief, which shows the verdict, is the shell's alone, so a flight
launched without the shell (the Fly scripts, instant action) never showed
one. The client now writes the outcome and the debrief's lines, the records
this block would carry with their statuses, to the flight's log at the
latch, campaign or not; and in a direct launch it shows the verdict on
screen (a box under the Enhanced HUD, the message bar's line under
Classic's; [mission-end.md](mission-end.md), *What a flight says and shows
at the end*). The block itself and the shell's classification are
unchanged.

**The capacities are structurally equal.** The runtime group holds exactly 48
objective records of stride `0x13F` starting at group `+0x3A`, which fills its
`0x3C0A` structure to the byte, exactly as the result block's 48 records fill
`0x9D4`. The emitting loop has no bounds check and does not need one: it cannot
produce more records than the group holds. A *reader* must still reject a
declared count above 48, because the header is not the producer.

### Field derivations

| Block field | Runtime source | Materialised from |
| --- | --- | --- |
| header `+0x10` outcome code | group `+0x38`, a **byte**, widened | written during the mission |
| record `+0x00` outcome | `status_byte == 5` | status initialised to `0` |
| record `+0x04` kind | record `+0x3B` byte | serialized `MTBL` byte `+0x54`, verbatim; **payload-relative**, which is objective record `+0x2E` |
| record `+0x0C` elapsed | record `+0xA5` | initialised to `-1` |
| record `+0x10` mandatory | record `+0xAF` | serialized `'M'` marker at `+0x55` |
| record `+0x14` text | record `+0xE7` | serialized text at `+0x7D` |
| inclusion filter | record `+0xAE` | serialized `'V'` marker at `+0x2A` |

Three consequences worth stating separately:

- **The outcome test is `status == 5`**, an equality against one runtime status
  value, not a range and not "anything but zero". The producer therefore only
  ever writes `0` or `1` — which is why the shell's `!= 0` payment test and this
  producer agree in practice even though they are different tests.
- **"Negative means not applicable" is not a sentinel the writer chooses.** The
  elapsed field is initialised to `-1` at materialisation, so an objective that
  never completed still carries it.
- **The serialized offsets in this table count from the `MTBL` payload**, not
  from an objective record: `+0x54` and `+0x55` are the first record's `+0x2E`
  and `+0x2F`, `0x26` header bytes further on. Read as record offsets, `+0x54`
  lands in the target-group word and yields 255 on almost every record. This
  project made that mistake until 2026-09-23 and paid no objective rate. See
  [BWD `MTBL`](../formats/bwd-mtbl.md) for the measurement against the
  installed result file.
- **The kind at `+0x04` is a byte of its own**, copied verbatim from serialized
  `MTBL` `+0x54`. It is *not* a narrowing of the objective kind mask at
  serialized `+0x00`, and the two are not known to agree. A reimplementation
  must carry the byte rather than deriving one from the mask.

Validation against the installed result file: count 4, mission outcome code 0,
objective kinds `{2, 8, 1, 1}`, objective outcomes drawn from `{0, 1}`, and one
objective carrying a negative elapsed time. Confidence: `confirmed` for the
layout and capacity; the meaning of objective outcome values other than 0 and 1
is unresolved because none occurred.

## Career handoff block

The shell consumes `0x50` = 80 bytes out of a larger file (214 bytes on the
installed tree). Only three fields have recovered readers.

| Offset | Type | Meaning |
| ---: | --- | --- |
| `+0x1D` | `u8` | pilot status: 1 alive, 2 ejected, 4 dead; independent of mission outcome |
| `+0x1E` | `u16` | confirmed kill count, first field |
| `+0x4A` | `u16` | confirmed kill count, second field |

The installed file holds status code 4.

The meanings and movie destinations were recovered on 2026-09-21 from both
the simulation writer and shell reader. See
[campaign cinematics](campaign-cinematics.md). Mission failure alone does not
write 4; a successful mission does not write 2.

**The producer, found 2026-09-23.** The handoff is the simulation's block at
`0x101FD6E0`: the pool reset `0x10010C60` clears its `0xD6` bytes, which is the
installed file's 214, and `+0x1D` is the pilot status the death handler writes
(`0x100360E7`, `0x10036119`, `0x1003613E`) and the mission start sets to 1
(`0x1004722D`). The two kill fields are incremented in the death handler
`0x10035EF6`, in its **second** tally block, `0x1003625B`–`0x1003633E`, which is
not behind the attacker gate at `0x1003614E`:

```text
if victim[+0x14] & 0x1400:                     /* radar-eligible */
    relation = 0x1002A7C1(victim[+4])          /* 0 friendly, 1 opposing, 2 neutral */
    if victim class == 1:  +0x22, +0x1E, +0x20 by relation 0, 1, 2
    else:                  +0x4E, +0x4A, +0x4C by relation 0, 1, 2
```

So the two `0x2C` records are the Mech tallies and the other-class tallies,
each by relation, and **`+0x1E` is the enemy Mechs destroyed and `+0x4A` the
enemy actors of every other class destroyed, by anyone**. The kill bonus pays
for the lance's kills as for the player's. Confidence: `confirmed`. This
project wrote the player's own gated count into `+0x1E` and zero into `+0x4A`
until 2026-09-23, so a lance's kills paid nothing (owner flight: three Mechs
down, "confirmed kills 1"). `MissionRuntime::handoff_kills` now carries both.

Every remaining byte of the block is persisted into the career save and
re-exported on an explicit load, but is never read by the shell.

## Payment rule

Preferred address `0x1001BB15`. The order below is the order the legacy code
performs, and it matters because the sort happens before accumulation.

```text
kills = widen_u16(handoff[+0x1E]) + widen_u16(handoff[+0x4A])
gross = 0
sort a pointer array over the objective records

for each objective record r in sorted order:
    if r.outcome != 0:
        match r.kind:
            1 -> gross += objective_rate_kind_1   // career +0x01EE
            2 -> gross += objective_rate_kind_2   // career +0x01F2
            4 -> gross += objective_rate_kind_4   // career +0x01F6
            0, 8, or unrecognised -> gross += 0

if shell_mode == 1 and kills > 0:
    gross += kills * objective_rate_kind_4
```

Three details are load-bearing:

- **The per-objective test is `outcome != 0`, not `outcome == 1`.** Any nonzero
  outcome value pays. The hypothesis that the test is an equality against 1 is
  rejected. A result block carrying an outcome value of, say, 2 would be paid
  by the legacy build, and a reimplementation that tests for equality would
  silently underpay.
- The two kill counts are widened from unsigned 16-bit before being summed, so
  the sum cannot wrap at 16 bits.
- The kill bonus uses the *same* rate field as objective kind 4. The kind-4
  award rate and the per-confirmed-kill rate are one value, not two.

Kinds 0 and 8 are handled by the switch but contribute nothing. That is
deliberate silence, not a missing case.

Novice mode (shell mode 0) takes the same branches and reaches the same
accumulator, but suppresses the currency text and never spends the result.
Reproduce the branch structure rather than short-circuiting it, so that any
side effect on the sorted array ordering is preserved.

Confidence: `confirmed`.

## Contract compensation

**Added 2026-09-23. This specification said the ordinary settlement never pays
`contract_award_a`, and that was wrong.** The payment rule above is only the
first half of the income. The debrief constructor `0x1001EDE1` zeroes an award
global (`0x100C8F74`), runs the payment rule (which zeroes and fills the income
accumulator `0x100C8F6C`), and then, in shell mode 1 only, calls the career
debrief text builder `0x1001E89A`:

```text
match mission_outcome_code:            // 0x100C8F88
    2:        compensation = contract_award_a    // career +0x01E6
              last_mission_success = 1
    0, 3, 4:  compensation = contract_award_b    // career +0x01EA
              last_mission_success = 0
    other:    diagnostic text, compensation stays 0, no income lines
income += compensation                 // inside 0x1001B7E0, the text builder
```

The code-2 arm first calls `0x1001B550`, which would route to the award-B arm
if it returned 1; it is `return 0`. `0x1001B7E0` prints *Funds*, *Contract
compensation*, *Total Income* (the accumulator after the addition), *Total
expenses* and *Balance*, and it is the accumulation's only site: it is called
once on either path and has no other caller. Novice mode's screen `0x1001E6BA`
never touches the award global.

**This is the pay the contracts board advertises.** The random-contract
generator `0x1004F490` formats its success award, which `0x1006B2E3` passes
from the definition's `CPGN` payload word `0x17` (chunk word `0x19`, the same
field as `contract_award_a`), into the offer's *Maximum Pay: … C-Bills plus
bounty and bonus*, beside *Minimum Pay: Bounty*; the briefing's *Mission Pay*;
and the success text's *Your compensation of … C-Bills has been deposited*.
"Bounty and bonus" are the kill bonus and the objective rates.

The authored campaign carries large awards: across the story walk they run
from 250,000 to 10,000,000 on success, against rates-and-kills totals of
150,000 to 750,000 a flight, so they are most of a career's income and the
15,000,000 ending threshold was set against them.

Confidence: `confirmed`. Implemented as `settlement::compensation`; before
2026-09-23 a recon contract offered at 400,000 paid 225,000.

## The debrief's text

**Read 2026-10-24 (wave 5's B16)** from the debrief constructor
`0x1001EDE1`, its text routine `0x1001C6EA`, its button callback
`0x100206BB`, the payment rule `0x1001BB15` and the career text builder
`0x1001E89A`. The shell is one `MW2SHELL.DLL` for both simulation builds
(the 8-bit tree carries none), so this is both builds' debrief.

**Which text.** `0x1001C6EA` takes the scene name's first four characters
(stopping at a NUL or a `.`), pads them with `_` to four, and appends
`DBFS` when the result block's outcome code (`+0x10`) is 2 and `DBFF` for
any other code (the test at `0x1001C761`); `0x1000739D` upper-cases the
name. So `gra3scn1` shows `GRA3DBFS` on a win and `GRA3DBFF` on codes 0, 3
and 4, whatever the failure. The constructor calls it at `0x1001F21F` with
the scene name it was given and the result block it has just read
(`0x100C8F78`).

**Where it comes from.** `0x100076EB`, the briefing's loader, reads it. A
name beginning `RAN` is a random contract's: the shell opens the file the
generator wrote (`ranNdbfs.bwd`, `ranNdbff.bwd`) instead of the archive.
Any other name is an archive resource, and its first `ORDR` chunk is the
text. **A text not on file** brings up the shell's box *No
briefing/debriefing on file for: NAME* with an Ok button (`0x100280BA`),
and the debrief then lays out no text at all.

**The random contracts' two texts** are written by the generator
`0x1004F490` from two strings compiled into the shell (`0x100B7100`, the
success, and `0x100B7084`, the failure): a `\l` *MISSION SUCCESSFUL* or
*MISSION FAILED* head, one line in the employer's voice, and `\q`. The
success line prints the contract's success award, `contract_award_a`, with
its digits grouped by commas (`0x1005108F`), the same award the offer and
the briefing print. Neither has a second page.

**How it is laid out.** The text fills text panels through the briefing's
routine (`0x10007609`, `0x100765D9`) in the rectangle at (46, 38), 558 by
355 on the 640 by 480 screen (the briefing's is at (34, 29), 301 by 370).
A panel ends when it fills or at `\s`. The constructor keeps two panels:
the first is shown, the second waits behind a toggle (`0x100206BB` case
2, the `lbba` button at (45, 422), which becomes `lbbdb` to come back);
any further panel is dropped. With no second panel the toggle shows an
empty one. The markup is the briefing's
([campaign-briefing.md](campaign-briefing.md)) with one addition the
briefing never uses: **`\q` is where the shell writes its caller's
string** (`0x100073F0`), and the debrief's caller passes the objectives
table the payment rule has just written into it.

**The objectives table** (`0x1001BB15`, the same pass that sums the
rates): a header row *Time*, *Type*, *Objective*, *Status* and, in career
mode, *Reward*, with tab stops at 40, 110 and 400 pixels and the reward
right-aligned at 514; then a row per visible objective, sorted by elapsed
time (`0x1001B557`: completed ones first, earliest first; a negative time
after all of them; `qsort`, so equal times in no set order). *Time* is
`mm:ss` with the hour dropped (*Objective time display quirk* below) or
`DNF`; *Type* is the result kind's name (0 *Default*, 1 *Target*, 2
*Bonus*, 4 *Bounty*, 8 *Return*, else *Unknown*); *Objective* is the
description with each run of blanks one space (`0x1001B5C5`); *Status*
*Successful* or *Failed*; *Reward* the kind's rate when it succeeded and 0
when not, for kinds 1, 2 and 4, 0 for kind 8 and an unknown kind, and blank
for kind 0. In career mode a kill adds *Cash bounty for N confirmed
kill(s)* with the kills at the kind-4 rate; in novice mode the table ends
*Total confirmed kills: N*.

**What follows the text.** In career mode `0x1001E89A` then lays more
lines into the **first** panel, after the text that panel already holds:
*Funds*, *Contract compensation*, *Total Income*, *Total expenses*, a rule
and *Balance* (`0x1001B7E0`); the salvage line (*No opportunity for salvage
was available* when the contract allows none, *No mechs were salvaged*
when it allows salvage and none came back; `0x1001D4EC`); and a line for
each of the company's Mechs destroyed with its pilot (`0x1001DB52`).
Whatever does not fit the panel is lost. Novice mode (`0x1001E6BA`) adds
nothing to the text.

**The census** (both archives, 2026-10-24): 108 scenes under 78 stems;
the 68 campaign stems each carry a `brf1`, a `dbfs` and a `dbff` (136
debrief texts, one `ORDR` chunk each, 233 to 2,785 characters, `mcc7dbfs`
the longest); the other ten stems are the random templates `mis0` to
`mis9`, whose debriefs the generator writes. The definitions' headers fly
67 of the 68 (no definition names `iva5scn1`, so `iva5dbfs` and
`iva5dbff` are reached by none), and 14 definitions name scenes the
archive does not carry (`aladscn1`, `circscn1` and twelve more), so they
are never flown and need no text. Every text heads `\l\c`
*MISSION SUCCESSFUL* (68), *MISSION FAILED* (60), *MISSION FAILED - YOU
ARE ...* (7: marooned, captured, executed three times, dead twice) or, once
on a failure, *MISSION COMPLETE*. 134 carry one `\q`, on a line of its own
after the sender and the letter, the last thing on the first page in all
but six (`bet4dbff` and `big1dbfs` carry none, so the original's debriefs show no
table); 134 have a second page after `\s`, mostly a news service's dated
piece, otherwise a history's page, a pamphlet, a DropShip captain's note
or a notice that communications are jammed; `sig4dbfs` and `sig4dbff`
have none, and `gra3dbff` ends with an empty third. Escapes used: `\n`,
`\t`, `\c`, `\l`, `\s`, `\q`, `\p` and `\m`; one byte above `0x7F`,
`sig4dbfs`'s `0x92` apostrophe (Windows-1252). The 8-bit archive carries
the same 136 names with the same `\q` and `\s`; 30 of its texts differ in
length by a few bytes, mostly a `\n` line break, and three of its heads
contradict their outcome (`med1dbff` and `sol3dbff` head *MISSION
SUCCESSFUL*, `sol6dbfs` *MISSION FAILED*), which the Titanium archive
corrects: a debrief read from the 8-bit archive shows them as written.

**This project** (`mercs_campaign::debrief`, `authored::debrief`,
`mercs_shell::shell::DebriefText`; [ADR 0096](../decisions/0096-the-debrief-shows-the-missions-own-text.md),
a placeholder) shows the outcome's text in the debrief's reading pane, in
both presets: the report with the table where it says `\q`, then the
Mechs and crew lost and the salvage line; the news behind a NEWS tab
beside DEBRIEF, as the briefing's journal is. The pane scrolls rather than
pages, so nothing overflows into a lost panel. The pay stays in the
screen's own Settlement column rather than under the text. A random
contract's texts are read from the shell's two strings at run time, as
the rest of its catalog is; with the shell absent, or a text not on file,
the pane says *No briefing/debriefing on file for: NAME* and shows no
table, as the original's empty panel does. **`bet4dbff` and `big1dbfs`,
which their authors left without a `\q`, get one** (wave 5's B16b, the
owner: "that sounds like an accidental omission"): a `\q` line before the
first `\s`, where 128 of the other 134 carry it, inserted into the copy
read (`debrief::TABLE_REPAIRS`, `debrief::with_table`); both presets;
`MERCS_DEBRIEF_TABLE=authored` shows them as authored. Tests:
`debrief::tests`, `authored::tests::a_debrief_splits_into_its_report_and_its_news`,
`debrief_text::tests` in `mercs-shell`, and the archive census
`media::tests::every_debrief_lays_out_its_report_and_its_news`.

**The figures count** (the owner, 20 December 2026; presentation only, both
presets, desktop, touch and the headset's panel, which draws the same
page). The original prints its figures at once. Here the reward counts up
from nothing to its amount in 1 s, holds for 0.5 s, and then the balance
counts from the balance before to the balance after in 1 s: up for a gain,
down for a net loss (`crate::count_up`, its three constants
`REWARD_SECONDS`, `PAUSE_SECONDS` and `TOTAL_SECONDS`). The reward is the
desktop Settlement column's *Compensation*, *Rates and kills* and *Total
income*, and the touch frame's PAY. The balance is the desktop's *Balance
after*, and on the touch frame BALANCE and the header's C-BILLS. Each count
eases out and ends exactly on its figure. While it counts, a figure is
padded to the width of its final figure, so nothing beside it moves. The
expenses, the balance before, the kills and the text's own table do not
count. The settlement is made and autosaved before the page draws, as
before. The count goes by the clock, not by frames, and leaves no record
beyond the shell's run. Any click, key, wheel, touch or pad button finishes
both counts at once and still acts, and every control works from the first
frame. A debrief shown again after another screen shows its figures
finished, as does a screen's picture. No sound and no setting: *less
flashing* does not stop it, because nothing here flashes.
`MERCS_SELFTEST_COUNT` under `MERCS_SELFTEST_DEBRIEF` shoots five moments of
gra3's debriefs and of a Jandex flown for nothing, a net loss. Tests: `count_up::tests`; in the client's touch tests
`the_debrief_counts_its_pay_then_its_balance`,
`a_net_loss_counts_the_balance_down`,
`continue_works_while_the_figures_count` and
`the_desktop_settlement_counts_and_finishes_as_today`; and, with the
archive,
`the_debriefs_count_leaves_the_books_alone_and_continue_continues`.

Confidence: `confirmed` for the name, the selection, the two panels, `\q`
and the table's columns and order, and the appended lines; the button
captions (`lbba`, `lbbdb`) are art not read.

## Periodic expense rule

Preferred address `0x1001B6FF`. The operations are ordered exactly as written.

```text
acc  = per_primary_rate_a * owned_primary_count            // career +0x23A3
acc  = acc + per_primary_rate_b * owned_primary_count + 1  // career +0x23A7, literal +1
acc += flat_rate_a                                          // career +0x23AB
acc += flat_rate_b                                          // career +0x23AF
acc += flat_rate_c                                          // career +0x23B3

for each owned personnel-A entry e:
    if e[+0x2064] == 0:
        acc += i32 at e[+0x3C]

for each owned personnel-B entry e:                         // no status filter
    acc += i32 at e[+0x24]

total = acc * expense_period_multiplier                     // career +0x01FA

if flag == 1:
    balance -= total
```

### The literal `+1`

The trailing `+ 1` on the second per-primary term is not a decompiler artifact.
The expense breakdown screen at `0x100284C0` is an independent code path, and it
reproduces the identical expression in both the value it displays and its
running subtotal. Two independent paths agreeing on the same odd term is what
promotes this from a suspicious constant to a `confirmed` rule. Preserve it
exactly; do not fold it into a rate or drop it as a rounding artifact.

### Asymmetric personnel filtering

Personnel-A entries are filtered by a status byte at `+0x2064` and contribute
only when that byte is zero. Personnel-B entries are summed unconditionally,
with no status filter. This asymmetry is real and observable: a personnel-A
entry in a nonzero status stops costing, while the equivalent personnel-B entry
does not. Do not regularize the two loops into one shared helper.

Both personnel fields now have attributed roles, and one of them changes the
reading of this filter. The personnel-A byte at `+0x2064` marks the **player's
own character**: it is written `1` exactly once, on the record the shell creates
for the player at career start, and `1` is the only nonzero value any producer
writes. The filter therefore says "the player draws no salary" rather than
"records in some state stop costing". The personnel-A field at `+0x3C` and the
personnel-B field at `+0x24` are both salary rates; the two summation sites are
`0x1001B632` and `0x1001B6A0`.

The two personnel families are **independent collections, not a mirrored pair**.
That is what makes summing both correct here. A model that paired them, by
analogy with the primary family, would charge every salary twice. See
[Campaign personnel](campaign-personnel.md).

All arithmetic is signed 32-bit with wraparound. Nothing is clamped, and there
is no affordability gate anywhere in this path, so the deduction can drive the
balance negative. See the affordability discussion in
[Campaign career state record](campaign-career-state.md).

Confidence: `confirmed` for the ordering, the `+1`, the filter asymmetry, the
two attributed personnel fields, and the absence of clamping. The reading of the
five career rate fields as distinct cost categories is `probable`; those names
derive from interface labels.

## Career mutation order

Preferred address `0x1001D1D3`. In career mode the sequence is exactly:

1. add the income to the balance: the gross payment and the contract
   compensation, already summed into one accumulator by the debrief;
2. subtract the expense total;
3. run the roster/inventory cleanup at `0x1001CCBD`;
4. switch on `campaign_type_selector` to choose and load the next campaign
   definition, setting `campaign_terminated` in two of the four cases.

The ordering is observable because the intermediate balance is used by later
steps. Payment before expense, and both before cleanup, is required for
compatibility.

Novice mode performs no monetary change at all. It still reaches the payment
accumulator and still runs the later steps; only the balance is left alone.

Confidence: `confirmed`.

## Roster and inventory cleanup

Preferred address `0x1001CCBD`, step 3 above. It runs two loops, one per
personnel family, and they do different things.

```text
// Loop 1: personnel family A
for each owned personnel-A entry e with e[+0x2064] == 0:
    find the primary A record whose +0x98C matches e's identity
    if mech_destroyed(that record):
        free the primary A record
        find the primary B counterpart by +0x990 and free it
        free the personnel record

// Loop 2: personnel family B
for each owned personnel-B entry e with e[+0x2C] == 1:
    unlink the generated .MEK file named from e[+0x4D]
    if e[+0x5D] == 1:
        free the record
```

The destruction test at `0x1004A391` is evaluated on the **A** member of the
pair, which is the live configuration:

```text
destroyed = zeroed(location[0]) or zeroed(location[2])
zeroed(loc) = loc[+0x00] == 0 and loc[+0x08] == 0 and loc[+0x0C] == 0
```

All three fields — internal structure, front armour and rear armour — must be
**exactly** zero, and either location alone is sufficient.

Loop 1 frees **three** records for one destroyed Mech: both members of the pair
and the crew record. A destroyed Mech takes its crew with it. Loop 2's file
unlink and record free are separately gated, so a selected record can have its
generated file removed and still survive.

### No personnel field is assigned by a mission

**Nothing on this path writes any personnel field.** There is no experience
award, no skill change, no injury, and no wound state. The only mission-derived
effect on personnel is deletion.

This is a negative result with a stated boundary. One callee on the debriefing
path, at `0x1001CF7F`, was not decompiled; every other routine reachable from
`0x1001D1D3` was examined and none of them writes into either personnel record.
That single gap is the entire reason this claim is `probable` rather than
`confirmed`, and decompiling `0x1001CF7F` is the discriminator that would settle
it.

The consequence deserves stating plainly because an absence is easy to mistake
for an oversight: personnel in this build do not improve, degrade, or get hurt.
Adding pilot progression is adding a feature, and it belongs outside the Classic
compatibility kernel. Full derivations are in
[Campaign personnel](campaign-personnel.md).

Confidence: `confirmed` for both loops, the three-record free, the separate
gating in loop 2, and the destruction predicate; `probable` for the absence of
any personnel field write, with the gap named above.

## Objective time display quirk

Objective elapsed times are formatted from the `i32` at objective record
`+0x0C` as:

```text
seconds = t % 60
minutes = (t / 60) % 60
hours   = (t / 3600) % 24
```

using signed C integer division and remainder. Only minutes and seconds are
printed. The hours component is computed and discarded.

The consequence is that any objective at or beyond one hour displays a wrapped
minute value: 3,600 seconds prints as zero minutes and zero seconds rather than
sixty minutes. This is a legacy display quirk, not a data problem, and a
Classic-compatible presentation must reproduce it. A negative time prints a
placeholder instead of a number.

Confidence: `confirmed`.

## Exact constants outside the normal path

| Constant | Where it applies |
| ---: | --- |
| 15,000,000 | ending selection; when the balance plus a computed value is strictly less than this threshold, a different ending resource is chosen |
| 50,000,000 | a developer cheat: the debrief constructor `0x1001EDE1` adds it when T, O, B and Y are all held (`GetAsyncKeyState` `0x54`, `0x4F`, `0x42`, `0x59`), in any mode and on any outcome |

**Corrected 2026-09-23.** The 50,000,000 was recorded here as a
scenario-specific branch, and `settlement::SCENARIO_BONUS` waited for its
"unrecovered" scenario name. It has no scenario gate; it is the held-key cheat
above.

A scenario-specific branch in the same constructor adds `contract_award_a` to
the balance, sets `free_play_unlocked` (career `+0x242F`), charges expenses and
runs the cleanup. It is gated on all four of:

- shell mode 1;
- `campaign_type_selector` in `{2, 3, 4}`;
- the current scenario, with characters 3 to 7 overwritten by `1scn1`, found
  case-insensitively in a 23-entry name table (`0x100AB918`; a hit also sets
  that entry's flag at career `+0x23D3 + 4i`) and equal to `lut1scn1`, so any
  `lut` scenario;
- mission outcome code 2.

The ordinary settlement still follows, so on that mission the award and the
expenses are both applied twice. Reproducing the branch without its full gate
set would do that on ordinary missions.

Confidence: `confirmed` for the constants, the comparison strictness, and the
gate set.

**Corrected 2026-12-20** (a read of the branch at `0x1001F61D` to `0x1001F666`).
The four gates above are not one gate. The branch is entered on the first two
(the career's Commander flag, a selector of 3, 2 or 4). The scene with
characters 3 to 7 made `1scn1` is looked up first, and a hit sets the entry's
flag (`0x1001F700`) on any outcome. If that name equals `lut1scn1`,
`free_play_unlocked` is set (`0x1001F72A`), on any outcome. Only then comes the
test of outcome 2 (`0x1001F734`), and it gates only the second award, the
expenses and the cleanup. So a lost last mission marks its entry, and a lost
`lut` mission unlocks free play. **The death exit**: a Commander's death leaves
the constructor before this branch, so it marks and unlocks nothing; an
ejection leaves on the first entry while its film plays, and that the debrief
is entered again afterwards and then marks is inferred. This project marks
entries by this rule (ADR 0297, `mercs_campaign::named_scenarios::mark`), its
Commander's death ending the session before any debrief; the unlock and the
second award are not built (free play opens at the story's end's
continued-play choice).

## Rejected interpretations

- **The shell hosts the simulation or shares a career structure with it in
  memory.** Rejected. The complete boundary is four fixed-name files, and the
  shell exits before the simulation runs.
- **The per-objective award test is `outcome == 1`.** Rejected; the test is
  `!= 0`.
- **The `+1` in the expense sum is a decompiler artifact.** Rejected; an
  independent display path reproduces it.
- **The `+0x08` field of an objective record is a second elapsed time.** Not
  supported; the resemblance is coincidental in the sampled data and no
  consumer reads it.
- **A mission awards personnel experience, injury, or any other state.** Not
  supported. Deletion is the only recovered mission-derived effect on personnel,
  subject to the one undecompiled callee named above.
- **The personnel-A status filter distinguishes several roster states.** Not
  supported. The only nonzero value any producer writes is `1`, and it marks the
  player's own character.

## Remaining unknowns

- Roughly `0x2C` bytes of the career handoff block that the shell never reads.
- Mission block header fields `+0x08` and `+0x0C`, and objective record fields
  `+0x08` and `+0x10`.
- The individual meanings of mission outcome codes 0, 3, and 4.
- Objective outcome values other than 0 and 1.
- Whether the `0x2C`-stride reading of the handoff block reflects two
  per-side statistics records.
- The producer side of both blocks inside the simulation, which was outside
  this investigation's boundary.
- ~~Whether the undecompiled debriefing callee at `0x1001CF7F` writes any
  personnel field.~~ **Resolved 2026-09-11**: it is empty.

## Reimplementation consequences

- Model the shell/simulation handover as a serialized message boundary. A
  modern engine need not exit between the two, but it must keep the same
  ownership: the career save is shell-owned, the result and handoff blocks are
  simulation-owned.
- Preserve every raw code rather than mapping to booleans. Mission outcome and
  objective outcome both carry more states than the shell distinguishes.
- Implement payment and expense as pure functions of the result block, the
  handoff block, and the career record, with the balance mutation applied by
  the caller in the documented order. That keeps novice mode expressible as
  "compute but do not apply".
- Keep the `+1`, the `outcome != 0` test, the unfiltered personnel-B loop, and
  the discarded hours component behind Classic compatibility. Enhanced rules
  may replace them, but must not be the default when reading original saves.
- Bound the objective array at 48 and reject a declared count above that.
- Keep the cleanup's two personnel loops separate, evaluate destruction against
  the A member of a pair, and free all three records when a Mech is destroyed.
- Do not write any personnel field as a result of a mission. Deletion is the
  only recovered effect.

Implementation of the payment and expense kernel is **deferred** by decision of
the project owner. The recommended boundary is a deterministic module that
takes decoded result and handoff values plus the current rate fields and
returns a settlement, with no file access and no presentation. Nothing in this
specification has been implemented in Rust.

## Related specifications

- [Campaign career state record](campaign-career-state.md)
- [Campaign personnel](campaign-personnel.md)
- [Campaign contract progression](campaign-contract-progression.md)
- [Shell career save container](../formats/save-shell-career.md)
- [Mission and objective timing](mission-objective-timing.md)
- [BWD containers and MTBL mission tables](../formats/bwd-mtbl.md)
