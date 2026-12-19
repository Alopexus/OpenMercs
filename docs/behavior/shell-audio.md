# Shell audio: room beds, interface sounds and the public-address chatter

Status: **the selection is recovered**. Which sound each shell screen plays,
from which archive, at what level, and whether it loops, is read from the
binary and listed below. The trigger cadence of the announcement picker is
read as a rule but its period is not measured; one screen family's bed level
is a recovered defect and needs the owner's call.

**Built from this page so far**, all in
`crates/mercs-client/src/shell_sound.rs` (2026-09-20): the archive reader and
the output stream; the arrival one-shots; **the room beds**, one per room,
looping, at the original's own levels — except the three this page records as
unset, which take the level their siblings use under
[ADR 0031](../decisions/0031-the-beds-the-original-never-set-a-level-on.md)
with `MERCS_SHELL_BED_UNSET=classic` back to the original's; **the doors**,
items 67 and 68 on the movement itself; and **the public-address chatter**, in
the two rooms of this client's that have a picker in the original.

Only the spatial bay is unbuilt, and it is the one part that is an extension
rather than a recovery.

**The chatter carries no invented interval.** The original's picker is
consulted on every idle message and does nothing while the sound it last drew
is still playing, so the spacing is not a timer — a draw happens the moment the
last one ends. Reproducing that exactly is what let the one number this page
could not measure stay unmeasured. The draw itself uses a small local xorshift
rather than the simulation's recovered 127-entry cursor, which belongs to the
mission side; any uniform draw satisfies the rule, and **it is seeded from the
clock**, because a fixed seed makes every session open on the same sequence and
the bay's table is 52% silence.

**This client has one Mech bay where the original has three screens of it**, so
its hangar, lab and repair bay all draw from the bay hub's table
(`0x100A7538`). The bay's lit view and the Mech market have their own, which
are recorded above and not mapped.

Recovered 2026-09-20, for the owner's request of the same day: the original's
background loops for the bay, starport, dropship and office, the panel chimes,
and spatial placement in the Mech bay.

## Source and method

Read-only static analysis of the locally installed shell module and its data
archive.

- Shell module: `MW2SHELL.DLL`, SHA-256
  `3216B2F1FFD752796CBDCE831F1DE87EE4C969600FA92695DAC3AADCB25828D3` — the same
  binary the five existing campaign specifications cite.
- Sound archive: `DATABASE.MW2`, SHA-256
  `6F04FC958C88E6BDFEFEA9A43FF8624B6EEB99FDD8454A943B7D0234FFD7435E` — the hash
  already recorded in [database.md](../formats/database.md), independently
  reproduced here.
- Evidence type: `static`, with `inference` marked where it is used.
- Addresses are preferred virtual addresses for that shell binary. **Both
  original modules prefer image base `0x10000000`**, so a bare address is
  ambiguous between the simulation and the shell; every address on this page
  is the shell's.

Instruction indexes, extracted audio and the scripts that produced the tables
stayed local, per [the research protocol](../research-protocol.md). The
measurements and addresses below are the publishable result.

## The archive is not the one the request assumed

The request was framed against the `SNDS` group of `MW2.PRJ`, and a census of
that group was taken to support it. **The shell does not read it.** Every
sound the shell plays is an item of `DATABASE.MW2`.

The shell builds exactly two archive objects, at `0x10042ABE` and `0x10042B15`,
from two filenames held in adjacent globals; the first is `DATABASE.MW2` and the
second the shell's patch file. Every sound object in the module is constructed
against the first. So `MECOMBEP`, `FORCEHUM`, `MECREACT` and the rest of the
`SNDS` census belong to the simulation, and naming them for a shell screen would
have bound the wrong corpus.

This is worth stating plainly because the mistake is cheap to repeat: the two
archives index from small integers, both start near 1, and an id that resolves
to a plausible-sounding symbol in the wrong archive looks like a confirmation.

## The sound object

One class, at `0x10071CF7`–`0x100724xx`, wrapping Miles (`mss32.dll`). The
shell holds its own digital device; it does not borrow the simulation's.

| Operation | Address | What it does |
| --- | --- | --- |
| construct | `0x10071CF7` | `(device, archive, item)` — pulls the item through `0x1001AFF5`, allocates a Miles sample handle |
| set level | `0x10072249` | clamps to `0..127`, stores it, scales by the master and sets the Miles sample volume |
| loop | `0x10072132` | takes **no argument**: sets the loop count to `0`, which in Miles is *loop forever* |
| start | `0x1007215F` | starts the sample |
| play and wait | `0x100721A5` | starts it and **spins** on the Miles sample status until it has finished — a blocking play, 27 call sites |
| still playing | `0x1007220F` | reads the Miles sample status and returns, without blocking |
| stop / release | `0x100721DC` / `0x10071FA9` | stop, and free the handle |

Two constructor defaults carry the whole rule:

- **loop count `1`** (`0x10071D5A`) — a sound is a one-shot unless `0x10072132`
  is called on it;
- **level `1`** (`0x10071D50`), on the `0..127` scale — a sound is *nearly
  silent* unless a level is set.

The master multiplier is a 16.16 fixed-point value that ships at `0x00010000`,
exactly 1.0, and the only writer is the audio options path at `0x1002723E`. So
at shipped settings the stored level reaches Miles unchanged.

A screen constructs its sounds once, stores each in its own global, and every
later call — from its event handlers, which are separate functions — reaches the
object through that global. Reading a screen's sounds therefore means keying on
the global, not on the constructing function.

## The inventory

`DATABASE.MW2` items **49 through 121** are RIFF/WAVE, and items 1–48 are not.
The run is contiguous: 73 sounds, no gaps, nothing else of that type elsewhere
in the file. All are uncompressed PCM.

Two pairs are byte-identical: items 64 and 95, and items 106 and 115. The
format document already records that items 6 and 9 are identical, so duplicate
payloads are a known property of this archive rather than a reading error.

**Item 119 is 7.88 seconds of digital silence** — 173,838 samples of exact
zero. It is not padding; it is used deliberately, and the announcement rule
below is built on it.

Thirty-eight items are named by a literal at a construction site. The remaining
thirty-five are reached through the announcement tables, except for items 56,
60, 65, 66, 85, 94, 104, 116 and 117, for which this pass found no reader. Item
60 is a 13.3-second stereo bed and item 56 a loud, very steady 7.8-second one;
both are the shape of a room tone that was authored and not placed. **Treat
"no reader" as a statement about this search**, not about the binary.

## The room beds

Twenty-six screens each construct exactly **one** looping sound and start it as
the screen comes up. No screen has two. The owner's recollection of "one for
the main mechbay view and another for the mechlab panel" is right in substance —
they are different rooms with different beds — but each holds a single bed.

Beds and interface sounds are drawn from disjoint sets: **no item is used both
as a bed and as a one-shot.**

| Screen | Address | Item | Level |
| --- | --- | ---: | ---: |
| Starport | `0x10072619` | 63 | **unset** |
| Office room, with its doors and star map | `0x10055B5F` | 61 | 30 |
| Office overview | `0x10009BCF` | 61 | 30 |
| Office contract board | `0x1000B06B` | 61 | 30 |
| Expense breakdown | `0x100284C0` | 61 | 30 |
| Hiring hall | `0x1002BD88` | 61 | 30 |
| Inventory | `0x10030204` | 61 | 30 |
| Mech bay, lit view | `0x10035B2B` | 58 | 10 |
| Mech bay hub | `0x100364CF` | 58 | 10 |
| Mech market | `0x10038251` | 59 | 20 |
| Arms dealer | `0x10003B02` | 59 | 40 |
| Lab customisation | `0x10016428` | 102 | 10 |
| Dropship | `0x100229FA` | 64 | 30 |
| Dropship, career-flag entry | `0x10023B59` | 64 | 30 |
| Dropship bay | `0x10059A4A` | 64 | 30 |
| Debrief | `0x1001EDE1` | 64 | 30 |
| Duty assignment | `0x100251F4` | 96 | 30 |
| Weapon groups | `0x10029F4E` | 55 | 50 |
| Mission briefing and launch | `0x1005375C` | 55 | 30 |
| Contract selection | `0x1005824F` | 55 | 30 |
| Repair bay | `0x1005DAFE` | 55 | 17 |
| Save and load | `0x1006EE78` | 105 | 50 |
| Main menu | `0x100737AD` | 49 | 30 |
| Letter and news reader | `0x1005129D`, `0x10052293` | 63 | **unset** |
| Registration | `0x1005B372` | 63 | **unset** |

The letter and news reader's two entry points share one sound object, so the
twenty-six bed constructions occupy twenty-five distinct globals.

Measured character of each bed, which is what makes them recognisable as room
tone rather than as effects — *steadiness* is one minus the relative spread of
20 ms frame levels, so a constant bed sits high and a transient sits near zero;
*centroid* is the spectral centroid in Hz:

| Item | Seconds | Channels | Rate | Bits | Steadiness | Centroid |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 58 | 9.04 | **2** | 22050 | 16 | 0.71 | 2251 |
| 59 | 9.01 | **2** | 22050 | 16 | 0.74 | 1930 |
| 61 | 8.66 | **2** | 22050 | 16 | 0.70 | 448 |
| 63 | 7.98 | 1 | 11025 | 8 | 0.69 | 1600 |
| 64 | 7.98 | 1 | 11025 | 8 | 0.73 | 336 |
| 96 | 4.17 | 1 | 11025 | 8 | 0.83 | 1534 |
| 102 | 6.32 | 1 | 11025 | 8 | 0.69 | 2270 |
| 105 | 4.01 | 1 | 11025 | 8 | 0.78 | 1406 |
| 49 | 3.52 | 1 | 11025 | 8 | 0.78 | 600 |
| 55 | 3.99 | 1 | 11025 | 8 | 0.54 | 375 |

The three **stereo** beds are the Mech bay, the Mech market and arms dealer, and
the office family. They are the only stereo sounds in the archive, and at nine
seconds and 22 kHz they are the most expensively authored thing in it. The
office bed and the dropship bed are the deep ones, with centroids near 340–450
Hz; the bay's is brighter.

## A recovered defect: three screens never set their bed's level

The four bed constructions that use item 63 — Starport, the letter and news
reader (two entry points, one object) and registration — are the **only**
constructions in the module with no level set on them anywhere. Counted
module-wide rather than inside the constructing function, they have zero calls
to `0x10072249`; the other twenty-two have exactly one, except the dropship bay
which has two at the same value.

So those screens play a 7.98-second loop at level `1` of `127`, with the master
at unity. That is roughly 42 dB below the levels its neighbours use and is
inaudible in practice.

Nothing distinguishes these screens otherwise, and item 63 is a normal,
well-levelled recording — it is not a quiet file being compensated for. The
reading is that the level call was omitted.

**This needs the owner's call.** It is a defect of the class
[ADR 0023](../decisions/0023-recovered-defects-the-campaign-does-not-reproduce.md)
describes — recovered, not a rule, and giving the player nothing — but unlike
the two it covers it costs no time or control, so it does not fall under that
ADR automatically. The Starport is one of the four rooms the request names, so
reproducing the silence would answer the request with nothing. The options are
to reproduce it exactly, or to set it to the level its siblings use (30) and
take a divergence row.

A second authored overshoot, harmless: one interface sound is set to level
`128`, one past the top of the scale. The setter clamps it to `127`.

## Interface sounds

Every other construction is a one-shot, started from the screen's event
handlers. The items in common use across many screens are the interface
vocabulary:

| Item | Seconds | Rate | Bits | Screens | Levels used | Character |
| ---: | ---: | ---: | ---: | ---: | --- | --- |
| 52 | 0.01 | 22050 | 8 | 8 | 20, 50 | a 328-sample tick, the shortest sound in the archive |
| 53 | 0.27 | 22050 | 8 | 18 | 20, 30, 50 | the common click |
| 57 | 1.43 | 11025 | 8 | 21 | 30, 40, 50, 55 | the most widely used; long and peaky, with a gap in it |
| 51 | 0.25 | 22050 | 8 | 4 | 40 | a second click |
| 50 | 0.41 | 22050 | 8 | 4 | — | bright and very steady, centroid 5861 Hz |
| 67 | 2.06 | 11025 | 8 | 4 | 25, 30, 40 | |
| 62 | 2.11 | 11025 | 8 | 3 | 40, 55 | |
| 103 | 2.49 | 11025 | 8 | 2 | 50 | |
| 54 | 0.88 | 22050 | 16 | 2 | 50 | |

Items 68–84 are each constructed by exactly one screen, are 0.75–3.5 seconds,
and have the peaky, gap-bearing shape of speech rather than of an effect. They
are that screen's own announcements. All are set to level 50 except items 68 and
71 at 40 and item 84 at 20.

Item 50 is constructed four times with **no** level set on it in the
constructing function, which by the same rule as the beds means the default —
but unlike the beds it is held in a stack local rather than a global, so this
pass could not follow it module-wide. That one is genuinely open.

**Built 2026-12-20** as the sound of a briefing's orders and journal, and a
MercNet article, writing themselves in (`ShellSound::text_draw`): a second
loop beside the room's bed, which it never touches, started when the letters
begin and stopped when they are written, a press finishes them, or the page is
left. The level is **this project's, not a recovery**: `TEXT_DRAW_LEVEL`, 50
(the interface sounds' level), because the open reading above gives no number
and a level of 1 would not be heard; `MERCS_TEXT_DRAW_LEVEL=<0..127>` tries
another. As loaded, item 50 is 8,960 frames at 22,050 Hz (0.406 s), mono,
8-bit; its ends meet (first sample 129, last 137, a step across the join of
0.0625 against a median step of 0.0859 inside it), so it wraps as it is. The
original has no MercNet screen and so no record of the sound beside the
founding letter's narration; this client lets the narration speak alone.

## The public-address chatter

Six screens run a random announcement picker. All six are the same inlined
routine — Starport `0x10073465`, Mech bay `0x10036317`, `0x10036F81` and
`0x1003A088`, the letter and news reader `0x10052293`, and registration
`0x1005BE90`.

The rule, read at `0x10073465`:

1. Return at once unless a module-wide enable flag is set.
2. Return if a previously started announcement is **still playing**, tested with
   `0x1007220F`. This is what spaces the announcements; there is no timer.
3. Release the previous announcement object.
4. Draw `rand() % N` and read item id `table[draw]`.
5. Skip if the id is `1`. **No table contains a `1`**, so this arm never runs;
   the sixth picker omits the test altogether.
6. Construct, set level `5` if the id is `9` or less and `15` otherwise, start.
   **No table contains an id below 86**, so the level is always `15`.
7. Keep the object in a global so step 2 can test it next time.

The picker is reached once per dispatch of the shell's own idle message
(`0xc004`), which every screen's handler tests. That message is synthesised
inside the shell rather than by a Windows timer; **its period is not measured**,
and it is the one number this specification is missing.

The tables. Each length is measured rather than assumed: every entry lies in
49–121, and the word immediately after the last one begins an unrelated object.

| Screen | Address | Entries | Index | Distinct sounds | Silence weight |
| --- | --- | ---: | --- | ---: | --- |
| Starport `0x10073465` | `0x100BB2B0` | 25 | `rand() % 25` | 20 | 6 of 25 |
| Letter and news reader `0x10052293` | `0x100B75C0` | 25 | `rand() % 25` | 20 | 6 of 25 |
| Registration `0x1005BE90` | `0x100B8880` | 25 | `rand() % 25` | 20 | 6 of 25 |
| Mech bay `0x10036317` | `0x100A7318` | 23 | `rand() % 23` | 15 | 9 of 23 |
| Mech bay `0x10036F81` | `0x100A7538` | 29 | `rand() % 29` | 15 | 15 of 29 |
| Mech bay `0x1003A088` | `0x100A76A0` | 4 | `(rand() % 16) >> 2` | 3 | 2 of 4 |

The Starport, reader and registration tables are identical in content. The two
larger Mech bay tables drop the eight items those three share in their middle
and substitute three of their own; the third bay table is a short one holding
two sounds the others never use and silence twice.

**The sixth picker is not quite the same routine.** `0x1003A088` divides by 16
and shifts the remainder right by two to index four entries — so the draw is
uniform over the four, and the extra arithmetic buys nothing — and it omits the
sentinel test the other five carry.

**Silence is an entry, not a gap.** Item 119 — the 7.88 seconds of exact zero —
occupies six of twenty-five slots in three tables and nine of twenty-three in
the Mech bay's. Because step 2 refuses to start anything while the previous
sound is still playing, drawing silence buys a 7.88-second pause. So the
audible rate is roughly three-quarters of draws in the Starport and
three-fifths in the bay, with the rest of the time spent deliberately quiet.

A reimplementation should reproduce the *distribution*, not play a silent
buffer: draw from the table, and on a silence entry wait 7.88 seconds.

## What the sounds are

**Identified by the owner on 2026-09-20**, from the archive played back as
`.wav` (`mercs-client --export-shell-sounds`). He played the game; this is
testimony, not a reading, and it is the only source for most of these — the
binary says *where* a sound is used, never what it is. Where a row below can be
checked against the reading it agrees, and those agreements are noted.

Two guesses from the binary had already missed on the ComStar chime before this
list settled it. The lesson is cheap to state: **the binary cannot name a
sound.** It can say which screen holds it and at what level, and that is what
made both wrong guesses look reasonable.

### Interface

| Item | What it is |
| ---: | --- |
| 50 | the text-draw sound, while a mission briefing or the pilot's journal writes itself out letter by letter. **Agrees with the reading**: it is the one interface sound the original *loops*, held in a field of another object, which is why this pass's global-slot tracking missed it |
| 51 | changing which Mech section is selected in the lab — arm, leg, centre torso |
| 52 | incrementing or decrementing anything in the lab: armour, ammunition |
| 53 | a button press, such as changing chassis on the instant-action screen |
| 54 | the computer voice, *"Accessing"* |
| 57 | leaving the lab or another screen once finished with it |
| 62 | the computer-access sound aboard the Dropship |
| 67 | a door opening. **Agrees with the reading**: the office and the Starport both play it, and both rooms' controls are named for doors |
| 68 | the Dropship's door at the Starport |

### Spoken

| Item | What it says |
| ---: | --- |
| 69 | *"All new arrivals please register at the ComStar terminal"* |
| 70 | *"Access denied, verify your security clearance at a ComStar terminal"* — for reaching the office before a callsign and company name have been entered |
| 71 | *"Access denied, secure a contract before boarding"* |
| 72 | *"Access denied, no Mechs available for combat"* |
| 74 | *"Accessing finances"* |
| 80 | *"Enter callsign"* |
| 83 | *"Game saved"* |
| 84 | **the ComStar terminal's chime.** The original holds it in the Starport at level 20 and plays it on the route to the terminal, blocking until it finishes |

All eight of the Starport's own sounds — 67, 68, 69, 70, 71, 72, 84 — are
constructed by `0x10072619`, and every one of the owner's descriptions is of
something that happens in a starport. That is the strongest single agreement
between his list and the reading.

### Ambience and the chatter

| Item | What it is |
| ---: | --- |
| 59 | the shop's background |
| 59, 61 | generic room background, used in several spaces |
| 60 | more Mech bay background. **No reader was found for it** |
| 86, 87, 89, 90, 91, 92, 93, 94 | random sounds laid over the looping background |
| 97, 98, 99 | whirring servos, things being moved about — the owner places these aboard the Dropship |
| 100, 101 | the same, for the Mech bay |
| 106, 107, 108, 109, 110 | background voices in the Mech bay |
| 111, 112, 113, 114 | background voices in the Starport |
| 116 | another Mech bay sound, from near a Mech, occasionally |
| 85 | unidentified. The owner does not recall hearing it and suspects it was left in. **No reader was found for it**, which agrees |

**One place the list and the tables disagree, and it is worth keeping.** The
owner places 97–99 aboard the Dropship, but the two larger announcement tables
that carry them belong to the **Mech bay** (`0x10036317`, `0x10036F81`), and
the Starport's table carries 86–93 in their place. He hedged that one; the
tables did not. A future reader should trust the table for *where it plays* and
the owner for *what it is*, because that is what each actually knows.

## The shell's MercNet is a different program

Recorded 2026-09-20, after the owner flew the panel and heard the wrong
thing. **The original has no MercNet screen at all.** `0x10074399` launches
`mercnet.exe` with `CreateProcessA`, having called `_AIL_shutdown` first, and
that executable is 16,000 bytes with no audio of any kind in it — no `RIFF`,
no Miles or `winmm` import, no sound API named.

So there is no chime to recover for that panel, and the screen this project
had taken for it was the **registration** screen: item 80 is the line that
asks for a callsign, played as the company-naming screen comes up. It is
bound there now.

**The chime this client plays there is item 84**, which the owner identified —
the ComStar terminal's own. The original holds it in the Starport at level 20
and plays it at `0x10072F85` on the route to the terminal, blocking through
`0x100721A5` so it finishes before the screen changes. The item and the level
are the original's; what this client supplies is the event, because the
original opens no panel to attach one to.

Two readings from the binary missed it first — item 80, because the screen
carrying a ComStar-branded control looked like the panel, and item 117, because
it is the archive's one unplayed tone of about the right shape. Neither is
wrong about the binary. Both are wrong about the sound, and **that is the
limit of what a disassembly can settle here.**

## What is not recovered

- **The idle message's period**, which sets how often the picker is consulted
  and therefore the announcement rate. Everything else about the picker is read.
- **Spatial placement.** The request asks for bay ambience originating near the
  Mechs. The original has none: the sound object exposes level and loop count
  and nothing else, no pan and no position, and the bay bed is a stereo file
  that carries its own image. Spatialising it would be an extension, not a
  recovery, and needs an ADR and a lever.
- **What each announcement says.** Deliberately not transcribed; the audio stays
  local under the research protocol.
- ~~**Music.** The shell drives Miles sequences too — allocate at `0x10071AF0`,
  set loop count at `0x10071B96`, volume at `0x10071C70`, start at `0x10071C14`
  — which is the original's own shell music, separate from everything above.
  Not traced in this pass.~~ **Traced 2026-10-13 (wave 5, M5): the shell's
  sequence player never plays.** The class's only users are the window
  procedure's activate and deactivate arms (start `0x100409F6`, stop
  `0x10040A26`) on an object at `[0x100CF3C4]`, which nothing writes, and its
  constructor `0x10071AF0` has no call, no jump and no stored pointer (a
  three-way search). The shell imports no MCI function either (the 8-bit
  shell is packed; its imports alone were read, and carry none). So **the
  original's shell has no music at all**: the CD track is the mission's, from
  the mission going live to its close, and the movies carry their own audio.
  This client's shell beds (ADR 0030) are an addition, not a recovery.
- **Readers for items 56, 60, 65, 66, 85, 94, 104, 116 and 117**, per the
  caution in *The inventory*.

## Notes for building it

Recorded here because they follow from the reading, not as a plan.

- **The beds mix with the music, they do not duck it.** Each is a single
  infinite loop started once when a room comes up and released when it leaves.
  The existing per-room music rule keys on the same room identity, so a bed is
  a second layer against the same key.
- **The level scale is `0..127` and linear into Miles**, with the master at
  unity. The authored levels are mostly 30, with the Mech bay and lab at 10 and
  the chatter at 15 — the beds are quiet against the interface sounds, which sit
  at 50.
- **The archive is already readable.** `DATABASE.MW2`'s outer container is
  specified and implemented in `mercs_formats::database`, and the items are
  plain RIFF/WAVE, which `mercs_audio::pcm` already decodes. Nothing new is
  needed to play any of them.
- **Keep it separable from the music switch**, per the request: the owner may
  want one without the other.
