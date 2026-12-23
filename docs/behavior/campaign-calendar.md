# The career calendar

Written 2026-12-16 for tester feedback item 17. This is OpenMercs's own rule set. The original
has no advancing calendar: a definition declares a year, a contract's text names a work period,
and nothing in the shell ties one to the other.

## What the archive carries

Audited read-only against the Titanium `MW2.PRJ` through the `BWD` reader
(`crates/mercs-shell/tests/calendar_audit.rs` prints the table, `calendar_table.rs` holds the code
to it).

- 173 symbols of the `BWD` group carry a campaign definition, each its own resource (no aliases).
- 110 are reachable from `CAMP` and 37 from `NOVICE`. The rest (`ALADCAM1`, `CIRCCAM1`,
  `MASFCAM1`, the `*CAM2`/`*CAM3` variants and others) are named by no reachable successor list.
- Every definition's header declares a year. It prices the market and seeds the generator, and
  the calendar never writes it. `NOVICE` declares 3039 while the generator refuses a year before
  3044; that eligibility rule is unchanged.
- **29 definitions state a work period**, always the same way: the `Begin Date:` and `End Date:`
  fields of the body's *ComStar contract evaluation*, each a tab run and `Month D, YYYY`
  (`MAS3CAM1` writes `Sept`). All 29 are the first definition of a contract, the one a board
  offers. No mission inside a chain carries dates.
- **No definition carries an application deadline.** `Begin Date` is the start of a work period.
  Dates in prose (a journal, the offer's own sentences) are never read.
- The linear campaign's 37 definitions carry no dates at all.
- `RANVCAM1` carries the two fields in its template, but a random contract's text is replaced by
  its generated briefing, so the template's dates are never shown and never read.

| Definition | Scene | Begin | End |
| --- | --- | --- | --- |
| TRA1CAM1 | tra1scn1 | 1 June 3044 | 15 July 3044 |
| BET1CAM1, BETVCAM1 | bet1scn1 | 1 August 3044 | 15 December 3044 |
| TRAWCAM1 | tra1scn1 | 1 December 3044 | 15 January 3045 |
| MAS1CAM1 | big1scn1 | 1 March 3045 | 1 May 3045 |
| MASACAM1 | rec2scn1 | 1 May 3045 | 1 June 3045 |
| MCC1CAM1 | mcc1scn1 | 1 June 3045 | 15 October 3045 |
| MAS2CAM1 | sur1scn1 | 1 June 3045 | 20 November 3045 |
| MASBCAM1 | dou1scn1 | 1 December 3045 | 31 January 3046 |
| IVA1CAM1 | iva1scn1 | 1 June 3046 | 1 November 3046 |
| MAS3CAM1 | rec1scn1 | 1 June 3046 | 5 September 3046 |
| MASCCAM1 | myb1scn1 | 1 December 3046 | 15 January 3047 |
| MAS4CAM1 | rog1scn1 | 1 February 3047 | 1 March 3047 |
| SPA1CAM1 | spa1scn1 | 1 March 3047 | 15 August 3047 |
| MASDCAM1 | med1scn1 | 1 August 3047 | 1 September 3047 |
| GRA1CAM1 | gra1scn1 | 1 April 3048 | 10 October 3048 |
| MAS5CAM1 | rev1scn1 | 1 November 3048 | 1 December 3048 |
| SOL1CAM1 | sol1scn1 | 1 January 3049 | 15 April 3049 |
| MASECAM1 | mou1scn1 | 1 March 3049 | 15 April 3049 |
| MAS6CAM1 | dom1scn1 | 1 May 3049 | 1 June 3049 |
| SIG1CAM1 | sig1scn1 | 1 September 3049 | 15 February 3050 |
| MASFCAM1 (unreachable), RANVCAM1 (template) | ran0scn1 | 1 September 3049 | 15 October 3049 |
| WOL1CAM1 | wol1scn1 | 1 October 3050 | 31 December 3050 |
| MAS7CAM1 | wou1scn1 | 1 January 3051 | 1 March 3051 |
| MASGCAM1 | dow2scn1 | 1 May 3051 | 1 July 3051 |
| OUT1CAM1 | out1scn1 | 1 August 3051 | 15 December 3051 |
| MAS8CAM1 | buz1scn1 | 1 September 3051 | 15 December 3051 |
| LUT1CAM1 | lut1scn1 | 15 January 3052 | 15 June 3052 |

`MASBCAM1`'s header year is 3046, later than its start. The table is
`mercs_campaign::calendar::AUDITED`.

## How an offer leaves the board

A board is a successor list, chosen by the last outcome. Taking any offer replaces the board
with the one its story branch opens, so an offer can go while its dates still fit. On the
archive's board after the training campaign (`BETVCAM1`, `RAN3CAM1`), the generated job's lists
are `MCC1CAM1`, `RAN4CAM1`, `MAS1CAM1`: the counter-insurgency campaign is gone whatever the
date. `progression::aftermath` walks a contract's definitions over both outcomes of each
mission with the debrief's own selector and returns every board it can end on. Two names for
one contract (`BET1CAM1` and `BETVCAM1`: the same scene on the same dates) count as the same
offer.

In free play the board is drawn from the named-scenario table and three random contracts after
every job, so no offer is lost to another.

## The rules

1. **A generated campaign mission lasts exactly one calendar month**, charged once when its flown
   result settles, success or failure. The day is kept where the next month has it and clamped
   to the month's last day where it has not; the kept day survives the clamp (31 January, 28 or
   29 February, 31 March). Years follow the Gregorian rule.
2. **An authored contract keeps its dates.** The first flown result of the deployment reaches
   the listed start, the end of the deployment reaches the listed end, each once, and neither
   moves the date backwards. A contract whose period is already behind the company moves
   nothing.
3. **Nothing else takes time**: refreshing or reading the board, declining, signing, a contract
   cancelled before a mission is flown, loading a save, salvage, repairs, reopening a debrief,
   Instant Action.
4. **A date is as good as its evidence.** A date read from a contract is a known day. A career
   opens on the earliest listed start among its first offers as an *estimated* month
   (`CAMP`: June 3044), and stays an estimate until a contract's own date replaces it. A career
   with no dated offer in sight has only its year. Since 2026-12-21 a screen writes an estimated
   month plainly (`August 3044`, `Stamp::label`) wherever the current or a projected date is
   shown: the top line, the company column, the contract board and its projected returns, the
   departure review. The month is still an estimate in the model (`Precision::Month`, saved as
   such) and still counts as one (a return in a start's own month is uncertain); only the words
   are gone. A year alone still reads `3039 (month not on record)`. Nothing saved changes.
5. **A listed start is a planning date.** A projected return after another offer's start is a
   warning on the board. Nothing is refused, removed or rerolled by date.

The departure signs the deployment's time (`Calendar::sign`) and the save keeps what was
signed, so the dates charged are the ones the departure review showed.

## What each screen says

The contracts board shows two kinds of line beside the picked offer: its own (its dates, the
wait, the projected return, that one outcome ends the career, that it leads on to the story's
last mission), and what taking it does to the other offers, each by its title: that it leaves
the board, is offered again only on some outcomes, or is offered again afterwards, with its
dates. How boards work in general (that taking a job replaces the board, and that generated jobs
are drawn afresh) was two more lines there until 2026-12-24 and is no longer said. The departure
review shows the first kind alone (since 2026-12-24): there the player signs one contract, and a
line that named another offer read as one of its terms. Both come from `Shell::offer_lines`;
`BOARD_NOTES` and `DEPARTURE_NOTES` in `crates/mercs-shell/src/shell/calendar.rs` say which
screen has which.

## Decisions taken here

- A contract cancelled after a mission was flown keeps the date its start reached and is not
  charged to its end.
- The linear campaign's date is an estimate throughout: it follows the listed start of the
  dated contract that flies the same scene (`NOVICE1` flies `tra1scn1`, so June 3044), forwards
  only.
- A career saved before the calendar is given an estimate from the board or contract it holds,
  the same on every load, and keeps every offer. A generated mission settled before the
  calendar existed is not charged afterwards.
- The co-op host's career holds the calendar; a joining player's shell settles nothing.

## Save

Chunk `CLND`, version 1, written only when the career has a calendar and kept verbatim by a
build that predates it: year `i32`, month, day, precision (0 day, 1 estimated month, 2 year
only), the kept day, then the signed deployment (present flag, serial `u32`, kind, two dates,
start reached, charged). The container's format version is unchanged.
