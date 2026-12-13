# ADR 0032: The Starport does not draw its one glitched announcement

- Status: **Accepted**, 2026-09-20, on the owner's report the same day: *"audio
  file 88 is currently included in our background chatter collection in the
  starport, we need to remove it, that file is glitched and has a harsh moment
  of loud static noise."*
- **Amended the same day, before flight.** It was built with a lever and this
  ADR argued for one; the owner scrapped it: *"I'm confident that file never
  plays in the original game as well, so there's no reason to include it in the
  classic chatter either."* The argument for the lever is kept below under
  *What was argued first*, because the reasoning it was wrong about is the
  reusable part.
- Applies [ADR 0023](0023-recovered-defects-the-campaign-does-not-reproduce.md)
  — a recovered defect may be omitted with no lever — to a defect in the
  archive's data rather than in the module's code. It is the first omission
  outside that ADR's own two.

## Context

The Starport's public-address chatter is drawn from the table at `0x100BB2B0`,
25 entries, and the letter reader's and the registration screen's tables are
identical in content. The table, the picker and the weighting are recovered and
this client reproduces them.

**One of the 25 entries is a damaged recording.** Item 88 is a 13.83-second
announcement carrying a burst of full-scale noise, measured from the archive's
own PCM by way of `--export-shell-sounds`:

| | item 88 | the rest of item 88 | loudest other Starport entry |
| --- | ---: | ---: | ---: |
| peak | 1.000 | 0.994 | 0.984 |
| loudest 20 ms, RMS | 0.886 | 0.036 | 0.425 |
| samples at the rail | 31 | 0 | 8 |

The burst runs **1.297 s to 1.392 s, 95 ms**, and is **25 times the rest of its
own clip** by RMS. Speech in this table sits at 0.08–0.2. It is not a loud
announcement; it is a defect in the recording.

## Decision

**The Starport's picker does not draw item 88, and nothing puts it back.** The
recovered table is kept whole as `CHATTER_STARPORT_RECOVERED` and the drawn
table is derived from it at compile time by a `const fn` that removes exactly
one entry — it fails to compile if the item is absent or appears twice, so the
two cannot drift apart.

The entry is **dropped rather than replaced with silence**. Silence already
carries six of the table's twenty-five draws; substituting would make it seven
and lengthen the room's dead air. Dropping leaves every other announcement on
1/24 instead of 1/25, which no ear can hear, and leaves silence's share very
nearly where the original puts it.

## The open question, which the lever would not have answered

**The owner believes the clip never plays in the original.** If that is right
this is a **repair** — this project was playing something the original does not
— and the omission framing is the wrong one.

It is not verified. This client draws uniformly over the table with its own
`rand()` stand-in, and **the Starport picker's own index arithmetic has not
been read**. That it might not be a plain uniform draw is not idle: the Mech
market's picker (`0x10038251`, table `0x100A76A0`) divides by 16 and shifts the
remainder right by two, which is uniform over four and buys nothing — so the
original's pickers do carry arithmetic worth reading.

**What would settle it:** read the picker at `0x10072619` and establish which
of the 25 slots it can reach. If slot 12 is unreachable, this ADR should be
retired and the register row moved to the repairs.

Until then the register files it as the more conservative reading — an
omission, which assumes we *are* diverging.

## What was argued first, and why it was wrong

The first version of this ADR kept a lever, on the reasoning that ADR 0023's
two omissions are *behaviours read to the instruction* that cannot be flown at
all — a busy-wait's hang, a prompt that cannot be dismissed — whereas playing a
damaged clip is perfectly runnable, so the cost that ADR accepts knowingly (the
original's behaviour stops being runnable) would be paid here for nothing.

That reasoning has a hole, and it is worth keeping: **a lever is only worth its
line if someone might pull it.** The busy-wait's lever is dead code because
nobody wants a hang; this one is dead code because nobody wants 95 ms of
full-scale noise, and — if the owner is right — because it would be restoring
something the original never does. Runnability is not the test. *Would anyone
run it* is the test, and that is what the owner's sentence has said all along.

## What this costs

- **A player who wants the archive exactly as shipped cannot have it here.**
  Accepted: the measurement above is what stands in for the experience, and the
  clip is one `--export-shell-sounds` away for anyone who wants to hear it.
- **If the archive is ever re-extracted and item 88 comes out clean**, this is
  dead weight. `GLITCHED_CHATTER_ITEM` and its measurement are one constant and
  one `const fn`; this ADR names the numbers to re-measure against.
- **Only the Starport is examined.** The bay's table never held item 88, and
  nothing else in the shell's audio has been audited for damage this way. The
  export path and the method are written down above, so the next report of a
  bad clip is a measurement rather than an argument.
