# What a lancemate actually says

Status: the voice table, the five points, the assignment, the addressee
dispatch and the report map are confirmed end to end; the placement field that
carries a pilot's voice is pinned and measured over the whole corpus; the
`LANCE` table this project thought was the system is **wholly unreachable**,
by a complete enumeration of the module's posting sites

## Source identity

- Simulation module: `mercsw.dll`
- SHA-256:
  `0E3D7CCCB004EB7DC9FF8F6E9935AE1A9A71DEE3A69E52DBFD1CF42543662376`
- Corpus: `MW2.PRJ`, SHA-256
  `1F4410C0B80F5AB62BFF64F1919B44E9123D8822365C4E77FD0D10A7FA178985`
- The voice table: `0x1008C9C0`, 33 pointers
- The point records: `0x1008CA48`, five records of eight bytes
- The assignment: `0x10010B36`, called once, from `0x10008149`
- The line poster: `0x10010800`
- The report poster: `0x10010985`, dispatching at `0x100109E2`
- The report dispatch table: `0x10010A7A`, ten entries
- The spawn-record copy: `0x10073389`; the field's reader: `0x10008149`
- Evidence type: `static`, plus a read-only full-corpus scan

Addresses apply only to the exact module hash above.

## The result

> A lancemate speaks in **his own pilot's voice**, chosen by a field in the
> mission's spawn record, and the `LANCE` table of *«Point 2» reports target
> destroyed* lines is authored, complete, and reached by nothing.

Both halves are corrections. This project recorded `0x10010985(report,
addressee)` as posting `LANCE[report]` after `ADDRESSEE[addressee]`, and
recorded the spawn record's slot 7 as a lance slot index.

## The dispatch, and why the `LANCE` table is dead

`0x10010985` accepts a report of `0..=10` and an addressee of `0` or more,
resolves `ADDRESSEE[addressee]` and `LANCE[report]` into locals, and then
dispatches on `report - 1` through the ten-entry table at `0x10010A7A`.

| Report | The `LANCE` words | Arm | What is said |
| ---: | --- | --- | --- |
| 0 | `cannot do this` | the default | the pair — **never posted** |
| 1 | `attacking your target` | `0x10010800(a, 2)` | the pilot's **attacking** line |
| 2 | `joining formation` | `0x10010800(a, 4)` | the pilot's **joining** line |
| 3 | `patrolling your target` | `0x10010800(a, 3)` | the pilot's **defending** line |
| 4 | `running awayyyyyy` | `0x10010800(a, 5)` | the pilot's **fleeing** line |
| 5 | `reports target destroyed` | `0x10010800(a, 6)` | the pilot's **kill** line |
| 6 | `destroyed` | `0x10010800(a, 7)` | the pilot's **death** line |
| 7 | `critical hit` | the default | the pair — **never posted** |
| 8 | `ejecting` | the default | the pair — **never posted** |
| 9 | `reports system shutdown` | `0x10010800(a, 1)` | the pilot's **acknowledgement** |
| 10 | `reports task complete…` | `0x10010A62` | compiled empty; nothing |

**This table is complete.** Report `0` reaches the default arm the same way
`7` and `8` do: the switch index is `report - 1` compared *unsigned* against
`9`, so `0` wraps and falls through.

**Nothing passes 0, 7 or 8.** The module has exactly seven call sites of
`0x10010985`, and every one of them pushes a literal:

| Site | Report | Where |
| --- | ---: | --- |
| `0x10009CAF` | 5 | inside condition opcode 6, the `TargetLost` success path |
| `0x1000A4CB` | 10 | the AI reset's state-exit arm, flag `+0x17E & 0x10` |
| `0x1000A548` | 10 | the same, a second arm |
| `0x1000A594` | 10 | the same, a third |
| `0x1000B946` | 1, 2, 3, 4 or 9 | the player's lance-order dispatch |
| `0x10010AAF` | 2 | a one-line wrapper, `f(a) { post(2, a) }` |
| `0x100364FA` | 6 | the destruction handler |

**This table is complete**, and it was established twice: once from a
resyncing disassembly of the whole `.text` section, and once from a byte-level
scan of the file for the `E8`/`E9` relative encoding of the target, which
agrees exactly. A scan of the **whole file** for the function's address as a
little-endian dword finds no hit at all, so there is no table of function
pointers reaching it either.

So the default arm is unreachable, and with it both `0x1008CA98` (`LANCE`, 11
records) and `0x1008CA70` (`ADDRESSEE`, 3 records). Report 10's arm is
compiled empty, so the three sites that post it say nothing. **Four of the
eleven reports are inert and the other seven speak in a pilot's voice.**

This corrects an earlier reading here of *nine of the eleven `LANCE` records
are authored and never spoken*. It is eleven of eleven.

## The voice table, `0x1008C9C0`

33 pointers, contiguous, `0x60` apart, each to eight twelve-byte records — a
`SNDS` resource and a string, the same record shape as every other table in
[computer messages](computer-messages.md). The clips are the `STAR*` family,
`SNDS` 363 through 583.

**33 and not 32**, which matters because the last one is the odd one out.
Three independent facts agree: the pointers run to `0x1008CA40` inclusive at a
uniform step, with the point records starting immediately after it; the
assignment's own bound check is `voice < 0x21`; and the archive holds 33
`PILOT*` resources.

The eight records are one **role** each, and the words say so rather than the
names:

| Line | Role | Set 0's words |
| ---: | --- | --- |
| 0 | check-in | *Repear Online…* |
| 1 | acknowledgement | *Acknowledged.* |
| 2 | attacking | *Its going down.* |
| 3 | defending | *Everything under control here.* |
| 4 | joining | *On My way!* |
| 5 | fleeing | *Damn it, I'm outta here!* |
| 6 | kill | *<laugh> YES!!!* |
| 7 | death | *I'LL SEE YOU IN HELL!!!!* |

**This table is complete**, and the report map above is the independent check
on it: *reports target destroyed* takes line 6, *destroyed* takes line 7,
*joining formation* takes line 4.

The check-in lines are the callsigns: *Repear, Crash, Demon, Undertaker, Tusk,
Burn-Man, Mr. HAPPY, Lobo, Head-Shot, Ghengis, chuckles, Death-Angel, Puppy,
The Sandman, Kid, Havoc, Snake-Charmer, Scarface, HoffMUNCH, Kobiyashi, Ice
Dancer, Widow, Nightmare, Dark Angel, Cross-bones, Deathjester, Fox Fire,
Tequila* — 28 distinct names across 33 sets, which is the tell for the defect
below.

### Five sets speak with another pilot's clips, and they are two different defects

| Sets | What is shared | What is not |
| --- | --- | --- |
| 15 with 11 | the eight `SNDS` ids, 451–458 | the words: 15 is Havoc's, 11 is Death-Angel's |
| 25, 26, 27, 28 with 24 | the whole record, words included | — |

**This table is complete.** Set 15 is the sharper case: Havoc's own words are
there and only the sound field is wrong, and `STAR16**` sits complete in the
archive at `SNDS` 483–490 — **exactly the gap** between set 14's run (475–482)
and set 16's (491–498). The table steps over a block that exists. Sets 25 to
28 are Cross-bones's record repeated four times, so four further blocks
(`STAR26**` through `STAR29**`, `SNDS` 647–678) are authored and unreachable.

Three further lines are substituted with set 18's last (`SNDS` 514): set 19's
death, sets 24 to 28's death, and set 30's fleeing. Only the last of the three
covers a clip that was genuinely never recorded — the archive has `STAR3106`
for no set, while `STAR2008` and `STAR2508` both exist.

The symbol names carry a one-based pilot number, so `STAR<n>**` is set `n - 1`:
`STAR0101` is `SNDS` 365, set 0's check-in, and `STAR1601` is 483, the first of
the block set 15 steps over. That is how the gaps above were confirmed against
the archive rather than inferred from the numbering.

Set 31 and set 32 are both *Tequila* in words: 31 has the recorded clips,
576–583, and **32 is the aerotech's** (corrected 2026-12-23; it was read here as
a set never recorded). Six of its eight lines name `SNDS` 236, `aerotch1`, its
kill line 216, `aerotch2`, and its last 402. The archive agrees that set 32 is
not a Mech pilot: it holds `STAR01**` through `STAR32**` and **no `STAR33**`
at all**, so 32 authored blocks stand behind 33 table sets, and `STAR3106` is
the only line missing from the 32 that exist.

**The collisions are reachable rather than merely present.** Five of the
archive's 32 hireable pilots select one of the duplicating sets: the pilots on
voices 24, 27 and 28 all speak Cross-bones's clips, and the two on 11 and 15
both speak Death-Angel's.

## The five points, `0x1008CA48`

Five records of eight bytes: a voice index and the half of the check-in
alternation that point will speak next. The readers index them as
`0x1008CA40 + addressee * 8`, so the array is one-based on the addressee and
its notional element `0` overlaps the last pointer of the voice table.

`.data` initialises them, and **two of the five do not open silent**:

| Point | Opening voice |
| ---: | ---: |
| 1 | `-1`, silent |
| 2 | `-1`, silent |
| 3 | `-1`, silent |
| 4 | `32` |
| 5 | `32` |

**This table is complete.** Point 4 is the group's **leader**, and the
assignment refuses it, so whoever stands there answers in set 32's voice for
the life of the mission. That is a hired aerotech, and set 32 is his
([hired aerotech pilots](hired-aerotechs.md)). **The leader branch fires in 0 of
the archive's 108 scenes** as shipped: he comes only with a career's launch.

### The assignment, `0x10010B36(slot, voice)`

Three refusals, and the interesting one is the third:

- the slot must be `1..=5`, so a member seated at slot `0` never gets a
  voice — and **that member is the player**, below;
- the slot must not be `4`, the group handler's leader slot;
- the voice must be `0..=32`.

Its one caller is `0x10008149`, in the spawn path's AI configuration, and it
is guarded: the actor's group index must equal the local player's
(`actor_table[[0x100AEA48]] + 8`). So voices are assigned to the player's
lance and to nobody else in the mission.

### The dispatch, `0x10010800(addressee, line)`

The addressee must be `0`, `1`, `2` or `4`; the line must be `0..=7`. A point
holding a negative voice is silent. There is **no upper bound on the read**,
so a voice above 32 would index past the table — unreachable, because the
assignment bounds it and the initial values are `32`.

`0` is *all points* and takes **two** voices: point 1's as the head and point
2's as the tail, committed as one line through the same
`0x1000FEC0(head, tail, -1)` the computer's own messages use. That is why *all
points* is two clips and one line of text, exactly as `Critical hit : ` +
`gyro` is.

**Line 0 alternates.** Asked for the check-in, a point speaks its callsign and
its acknowledgement in turn on its own toggle; every other line is spoken as
asked. The head and the tail of *all points* toggle independently.

### The two ranges do not agree, and two lancemates is the consequence

| Slot | Who stands there | Assignable | Addressable |
| ---: | --- | --- | --- |
| 0 | the **player** | no | no |
| 1 | the first wingman, *Point 2* | yes | yes |
| 2 | the second wingman, *Point 3* | yes | yes |
| 3 | a third wingman | yes | **no** |
| 4 | the group's leader | **no** | yes |
| 5 | a fifth member | yes | **no** |

**This table is complete**, and the mismatch is the original's. Slots 3 and 5
are written by the assignment and read by nothing; slot 4 is read and written
by nothing. So **a lance has two speaking wingmen however many Mechs are in
it**, and the `ADDRESSEE` table's three authored records — *All points*, *Point
2* and *Point 3* — tile exactly the three addressees a lancemate report can
name, with the player as Point 1.

The **menu** commands a wider set than the voice answers on: the Command
Computer addresses points 2, 3, 4 and 5, so a lance can be ordered where it
cannot reply. See
[the Command Computer](command-computer.md#what-the-menu-can-say-that-the-voice-cannot).

### Who stands at slot 0, and who at slot 4

The group handler seats an ordinary member at the group's current member
count and takes the **leader branch** — slot 4 — only for an actor whose raw
class is `2` or `8`, in the player's group, when the group has no leader yet.
Classes 2 and 8 are **aircraft and dropships**; every Mech is class 1. So a
player flying a Mech takes the ordinary branch, and being his roster's first
spawn he lands on **slot 0**. The wingmen fill 1, 2 and 3.

An earlier draft of this document, and of
[group placement](group-placement-and-formations.md), said the player's Mech
sits at slot 4. Two measurements refute it: `timbrwlf` and every other Mech
chassis author class `1` in their `GP\0\0` chunk, and resolving every spawn's
class across the archive fires the leader branch in **0 of 108 scenes**.

The correction makes the refusals coherent rather than arbitrary. The
assignment refuses slot 0 because that is the player, who does not answer
himself; it refuses slot 4 because that is the leader, who is not a lancemate
either. What is left over is a genuine defect and a small one: a **third**
wingman, at slot 3, is given a voice that nothing can ask for.

## Which placement field carries the voice

The chain, and every step of it is traced:

1. `0x10073389` — the `GPS\0` handler copies the record's eight halfwords at
   `+0x10` into the runtime actor at `+0x15C + i * 2`, in an eight-iteration
   loop. So record slot 7 is actor **`+0x16A`**.
2. `0x1000811A` — the spawn path's AI configuration zero-extends `+0x16A`
   into `+0x18A`.
3. `0x1000813B`–`0x10008149` — when the actor's group is the local player's,
   `+0x18A` is passed to the assignment with the actor's formation slot
   (`+0x0C`).

`+0x16A` has exactly one reader across a complete `.text` sweep, and `+0x18A`
has exactly one write and one read. The field has no other consumer.

### The corpus settles it, from both sides of the module boundary

`mercs_sim::ai::AiConfiguration` carried this slot as `lance_slot`, because
[campaign personnel](campaign-personnel.md) recovered the shell seeding slot 7
with the lance slot index. **That seed never survives**: the launch writer
overwrites all eight slots from the hired person's own attribute block
unconditionally a moment later (`0x10052540`), and only strictly negative
slots are then substituted.

Two populations, measured by
`crates/mercs-assets/tests/integration/corpus_pilot_voices.rs`:

| Population | Records | Slot 7 |
| --- | ---: | --- |
| `GPS\0` mission spawns | 469 | `0` in **all** of them |
| `PILT` hireable pilots, `PILOT1`–`PILOT32` | 32 | 27 distinct values across `0..=30` |
| `PILT` player template, `PILOT` | 1 | `0` |
| `TECH` aerotechs | 10 | `0` in all of them |

**This table is complete.** The mission spawns authoring nothing is not a
counter-example but the expected shape: they are the AI's actors, in nobody's
lance, and their `+0x16A` is never read. The pilots authoring one value each,
inside the voice table's range, is what a per-pilot identity looks like — a
lance slot index would have spanned `0..2`, and every other slot of the same
block repeats across the roster the way a skill or a range does.

The four pilots at `0` alongside `PILOT2` are `PILOT26` through `PILOT29`,
which are also the four whose two authored text fields are empty where every
other hireable pilot's read `dizz`. They are recorded as authored.

## Who fires which report

The question this document was opened to answer was *which AI rule fires which
report*, on a reading that `0x1000B946` took the report from a `word` on the
transition-rule record. **There is no such field.** `0x1000B7AA` is the
player's **lance-order dispatch**, not a rule path: it switches on the order
code and each arm assigns a compile-time report.

| Order code | Selector it sets | Report |
| ---: | --- | ---: |
| 2 | the player's current target, `+0xDC` | 1, attacking |
| 3 | none | — |
| 5 | `0x2201` | 2, joining |
| 7 | the player's current target, `+0xDC` | 3, defending |
| 8 | `0x2100` | 4, fleeing |
| 11 | none | 9, acknowledgement |
| 4, 6, 9, 10 | the default arm | — |

**This table is complete** for the ten-entry jump table at `0x1000B957`, which
covers order codes `2` through `11`. The six live codes are issued by six
sibling handlers at `0x10007A7F`, each of which also records the order in
`0x1008AC90[addressee]`; two further sites issue codes `2` and `5` to
addressee `4`, the group's leader slot, through a validity test
(`0x10007820`) that accepts `4` unconditionally where every other addressee
must be below the group's member count.

**Report 0 is unreachable by a fall-through.** Order code 2's arm writes
report `0` when the selector carries bit `0x100`, and then falls into the next
arm's `report = 1` without a jump. The store is dead.

So the reports divide as:

| Report | Fired by | Built here |
| ---: | --- | --- |
| 1, 2, 3, 4, 9 | the player's six lance-command keys | no — the keys are unbuilt |
| 2 | `0x1000CA85`'s re-seat arm, via `0x10010AA2` | no — that function is unreachable in this build |
| 5 | the `TargetLost` condition's success path | **yes** |
| 6 | the destruction handler | **yes** |
| 10 | three arms of the AI reset | inert; the arm is empty |

`0x1000CA85` has no caller and no data reference anywhere in the file, so its
wrapper's report 2 is unreachable along with it.

### The two built triggers, and the guards they carry

Both posting sites guard the same way, and the guard is what makes this the
*player's lance* rather than any friendly group:

```text
group_anchor(actor.group) == [0x100AEA48]      /* 0x1002A689 */
```

`0x1002A689(group)` returns the group table's `+0x00`, the formation anchor's
actor index. The destruction site adds a first guard that the victim is **not**
the local player, which is why the player's own death says nothing here.

Both address the report to the actor's own `+0x0C` — its **formation slot** —
which is what makes the addressee namespace and the formation namespace one
thing.

## Hazards

Every entry is a defect of the original, with how much shipped data reaches
it. **Report them; do not reproduce them silently.**

| Hazard | Shipped incidence |
| --- | --- |
| the assignment writes slots 3 and 5, which no addressee can name | every lance with more than two wingmen |
| addressee 4 is readable and never written, so a leader would answer on set 32 | unreachable; the leader branch fires in 0 of 108 scenes |
| set 15 names set 11's clips while `STAR16**` sits unused | 2 hireable pilots collide |
| sets 25–28 repeat set 24 whole | 3 hireable pilots collide |
| the read applies no upper bound to a point's voice | unreachable; the assignment bounds it |
| `ADDRESSEE` has three records and addressee `4` would index past it | unreachable; the arm that reads it is dead |
| report `0`'s store is overwritten by a fall-through | unreachable; nothing posts report 0 |
| `0x10010985` refuses `-1` but not other negatives before indexing `LANCE` | unreachable; every call site passes a literal |

## Deliberately unresolved

- **Whether the re-slot pass runs before the first report.** Which slot a
  lancemate holds at spawn is settled above; a separate path recomputes a
  group's slots from its live membership, putting the anchor on 0 and the rest
  on 1, 2, 3, and if it runs mid-mission a wingman can change point. It would
  move the player off slot 0 only if he is not his group's anchor.
  Discriminator: the caller order at mission start. See
  [group placement](group-placement-and-formations.md).
- **What `+0x17E & 0x10` is**, the flag the three report-10 sites test. The
  arm they post to is empty, so nothing is lost by not knowing.
- **Whether the shell ever assigns a lancemate to slot 3.** Its launch writer
  walks three lance slots; whether the third reaches an addressable point is a
  campaign-layer question this project cannot yet run.

## Reimplementation

`mercs_sim::lance_voices` owns the table and the rules and the runtime owns the
triggers, which is the division every other kernel here keeps.

- `VOICES` is the module's table transcribed whole, 33 sets of eight, with the
  duplicated sets reproduced as authored.
- `LanceVoices::assign` keeps the three refusals separate, and
  `LanceVoices::speak` keeps the reader's four addressees, so the mismatch
  above is a property of the code rather than a comment about it.
- `LanceVoices::new` opens points 4 and 5 at `32`, because that is authored
  `.data` and not a default.
- `report_line` returns `Route::UnreachablePair` for reports 0, 7 and 8 rather
  than posting `LANCE`, so a future call site that passed one would be visible
  instead of silently plausible.
- `MissionRuntime::post_report` commits a line exactly as `post_message` does,
  and `report_lancemate` carries the two guards.
- `AiActor::formation_slot` is the actor's `+0x0C`, set from the group's own
  assignment at mission assembly.

**Every shipped mission's lance speaks as Repear**, because every `GPS\0`
record authors voice `0`. That is the original's behaviour for a mission
loaded from the archive; the campaign shell is what authors a lance apart, and
this project has no campaign layer yet.

## Related specifications

- [The computer's messages](computer-messages.md)
- [The Command Computer](command-computer.md)
- [The message bar](message-bar.md)
- [Group placement and formations](group-placement-and-formations.md)
- [AI transition rules](ai-transition-rules.md)
- [AI targeting and navigation](ai-targeting-and-navigation.md)
- [Campaign personnel](campaign-personnel.md)
- [BWD actor spawn records](../formats/bwd-actor-spawn.md)
