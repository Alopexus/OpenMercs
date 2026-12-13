# ADR 0096: The debrief shows the mission's own text

- Status: **Built**, 2026-10-24, wave 5's stage 12, B16; unflown. The
  number is a placeholder until integration. **No `RULE` byte**: nothing
  the simulation steps changes; the shell's screen alone. Both presets
  (the shell has one style).
- The owner, told our debrief shows the outcome, the objectives and the
  pay but not the original's per-mission `DBFS`/`DBFF` texts
  (design review notes, G15's betrayal read, his answer 3): "Yes
  it should. It's been something that we've been needing to do for a
  while, so we might as well do that also."
- Builds on [ADR 0094](0094-a-missions-end-written-down-and-its-verdict-shown-gra3s-two-endings-read.md)'s
  section *gra3's betrayal: the offer and its pay*, which found the name
  rule, and on the briefing's reader
  ([campaign-briefing.md](../behavior/campaign-briefing.md)).

## What the original shows

Read in full in [campaign-mission-result.md](../behavior/campaign-mission-result.md),
*The debrief's text*. In short: the scene's stem plus `DBFS` on outcome
code 2 and `DBFF` otherwise (`0x1001C6EA`), an archive `ORDR` text, or for
a random contract the generator's text from two strings in the shell; laid
out by the briefing's text routine in one panel (558 by 355), with the
objectives table where the text says `\q` (`0x1001BB15`) and, in career
mode, the pay, salvage and loss lines appended under it (`0x1001E89A`);
the second page (the news) behind one toggle; a text not on file brings a
box and an empty panel.

## Decision

The debrief's reading pane shows the outcome's text in both presets, for
campaign and random contracts (`mercs_campaign::debrief`,
`mercs_campaign::authored::debrief`, `mercs_shell::shell::DebriefText`):

- **The text is the original's, chosen by the original's rule**: the name
  from the scene's stem and the outcome code, the archive's `ORDR` read by
  the briefing's reader; a random contract's from the shell's two strings,
  read as data at run time (the catalog's fingerprint guards the
  addresses), its success award grouped by commas.
- **The table is the original's**: *Time*, *Type*, *Objective*, *Status*
  and (career mode) *Reward*, sorted as `0x1001B557` sorts, then the cash
  bounty or (novice mode) the kill count, drawn where the text says `\q`.
  It replaces the screen's own objective list (description, mandatory,
  done or not done), which the original never showed. The two texts with
  no `\q` (`bet4dbff`, `big1dbfs`) get one since B16b (below).
- **The pane's presentation is this project's**, as the briefing's is:
  - the second page sits behind a NEWS tab beside DEBRIEF instead of the
    `lbba`/`lbbdb` toggle (whose captions are art not read), and the tab
    is not drawn when there is no second page (`sig4`, the random
    contracts), where the original's toggle shows an empty panel;
  - the pane scrolls rather than pages, so a long text is never cut;
  - the pay stays in the screen's Settlement column, with this project's
    expense breakdown, rather than appended under the text where the
    original's panel could cut it off; the losses and salvage line follow
    the text as before;
  - a text not on file, or a random contract's with the shell absent,
    shows the original's message as a line in the pane rather than a box,
    and no table.

No lever for the text: the original's screen had it, and the screen
before this lacked it. Classic and Enhanced draw the same.

The owner kept the pay in the Settlement column, the DEBRIEF and NEWS
tabs, and the original's table in place of the old list (his answers to
B16's questions 1, 2 and 4: "keep it in the settlement column", "keep
debrief and news", "Acceptable").

## B16b: the two texts without a table get one, both presets

The owner, told that `bet4dbff` and `big1dbfs` carry no `\q` and so show
no objectives: "that sounds like an accidental omission. Perhaps we can
craft something for them?"

**Where their siblings put it.** Of the other 134 texts, 128 put `\q` on
a line of its own after the letter, the last thing on the first page,
before `\s` (83 after a one-paragraph letter, 20 after two, 12 after
three, 13 after two sender lines); six have a paragraph after it. Their
own families agree: `bet4dbfs` (head, sender, letter, `\q`, `\s`), every
other `bet` text, and `big1dbff` (head, sender, letter, `\q`). Both
uncorrected texts have exactly that shape up to the missing line (head,
sender, a one-paragraph letter, a blank line, then `\s` and the news, in
both).

**The correction is data**: `mercs_campaign::debrief::TABLE_REPAIRS`
names the two texts, and `debrief::with_table` inserts a `\q` line before
the first `\s` (at the end when there is none) into the copy the shell
reads, never into the archive's text, and only into a named text that
carries no `\q`, in `objective_repairs`' manner. **Both presets**; the
lever `MERCS_DEBRIEF_TABLE=authored` (read when the shell starts, saved
nowhere) shows the two texts as authored, without the table, as the
original's shell shows them. The archive census counts 136 tables
corrected and 134 as authored.

## Consequences

- gra3's betrayal debrief (`GRA3DBFF`, the bribe) now reads on the screen
  that pays its 4,000,000.
- `authored::Block` gains `Table`, the `\q` slot; only debrief texts carry
  one (no briefing, news or contract text does), so no other screen
  changes.
- The random catalog reads two more strings from `MW2SHELL.DLL`; its
  fingerprint check is unchanged.
