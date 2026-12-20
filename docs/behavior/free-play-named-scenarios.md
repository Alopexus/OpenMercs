# Free play's named scenarios

Written 2026-12-20. The tables are printed by `crates/mercs-shell/tests/free_play_named.rs` from the
Titanium `MW2.PRJ` and the install tree beside it.

**Built 2026-12-20, later the same day** ([ADR 0297](../decisions/0297-free-plays-named-scenarios-are-marked-and-playable.md)):
entries are marked as the original's debrief marks them, the thirteen undefined entries are offered as the `MAS*`
contracts that fly their scenes, and entry 14 is marked by its scene. A read of the original's shell made after
this note was written corrects it where marked below with the date; the earlier account is kept.

## What free play is

Free play is the Commander's company after the story. The C03A choice after `LUT4CAM1` (the
story's last contract, selector 4) offers continued play or retirement; continued play sets
`free_play_unlocked` ([cinematics](campaign-cinematics.md)). The original's debrief also sets it
in a scenario-specific branch on a `lut` scenario ([mission result](campaign-mission-result.md),
*Exact constants outside the normal path*). From then on the board builder `0x1000A530` draws no
successor list. It offers up to three entries of the 23-entry named-scenario table at
`0x100AB918` whose completion flag is clear, in table order, each scene name made a definition
name by replacing `SCN` with `cam`, then three random contracts named `RAN1cam1`
([progression](campaign-contract-progression.md), [format](../formats/campaign-definition.md)).

**Corrected 2026-12-20.** The original's board never shows those entries. The builder copies up to three unmarked
names into offer slots 0 and up of the success and failure lists, then sets its counter back to zero
(`0x1000A676`), and its random loop writes `RAN1cam1` into slots 0, 1 and 2 of both lists, setting each slot's
random flag; the count becomes 3 (`0x1000A766`). Every named name is written over: **the original's free-play
board is always three random contracts.** Ours offers the named entries ahead of the random contracts, a departure
the owner kept on 20 December (ADR 0297). The debrief's unlock on a `lut` scene comes before its outcome test, not
after it, so any outcome but a Commander's death unlocks (see *What the original does*).

## The table of 23

Every scene is in the archive. No definition of the names below is a loose file in the install
tree. Definitions are named by their first four letters (`MAS1` is `MAS1CAM1`). "Marked done by"
lists the Commander's definitions whose last mission the original's debrief counts against the
entry (below); `CAMP`, `DEMO` and the linear mode's novice chain also name some of these scenes
and are left out.

| # | Entry | Definition | In the archive | Flown by | Offered on the boards of | Marked done by |
| --- | --- | --- | --- | --- | --- | --- |
| 0 | `mcc1SCN1` | `mcc1cam1` | yes | itself | `BET3`, `BET5`, `BETX`, `BETZ`, `MAS1`, `MASA`, `RAN3`-`5`, `TRAZ` | `MCC4`, `MCC7` |
| 1 | `bet1SCN1` | `bet1cam1` | yes | itself (and `BETV`) | `CAMP`, `MCC4CAM2`, `MCC4CAM3`, `RAN1`, `RAN2` | `BET3`, `BET5`, `BETX`, `BETZ` |
| 2 | `spa1SCN1` | `spa1cam1` | yes | itself | `IVA3`, `IVA5`, `MAS3`, `MAS4`, `MASC`, `RANA`-`C` | `SPA3`, `SPL1` |
| 3 | `iva1SCN1` | `iva1cam1` | yes | itself | `LADY`, `MAS2`, `MASB`, `MCC4`, `MCC7`, `RAN6`-`9` | `IVA3`, `IVA5` |
| 4 | `gra1SCN1` | `gra1cam1` | yes | itself | `MASD`, `SPA3`, `SPL1`, `RAN0`, `RAND`-`G` | `GRA3`, `GRA4`, `GRA5` |
| 5 | `sol1scn1` | `sol1cam1` | yes | itself | `GRA3`-`5`, `IMPE`, `MAS5`, `RANH`-`J` | `SOL3`, `SOL6` |
| 6 | `sig1SCN1` | `sig1cam1` | yes | itself | `MAS6`, `MASE`, `SOL3CAM1`-`3`, `SOL6`, `RANK`-`N` | `SIG3`, `SIG4` |
| 7 | `wol1scn1` | `wol1cam1` | yes | itself | `MASF`, `SIG3`, `SIG4`, `RANO`-`R`, `RANV` | `WOL3`, `WOL5` |
| 8 | `Out1SCN1` | `Out1cam1` | yes | itself | `MAS7`, `MASG`, `WOL3`, `WOL5`, `RANS`, `RANT` | `OUT3`, `OUT4` |
| 9 | `lut1scn1` | `lut1cam1` | yes | itself | `MAS8`, `OUT3`, `RANU`, `SAHA`, `WAT1` | `LUT4` |
| 10 | `big1scn1` | `big1cam1` | **no** | `MAS1CAM1` | `BETX`, `BETZ`, `RAN3`, `TRAZ` | `MAS1` |
| 11 | `buz1scn1` | `buz1cam1` | **no** | `MAS8CAM1` | `MASG`, `OUT4`, `RANT` | `MAS8` |
| 12 | `dom1scn1` | `dom1cam1` | **no** | `MAS6CAM1` | `MASE`, `SOL3`, `SOL6`, `RANK` | `MAS6` |
| 13 | `dou1scn1` | `dou1cam1` | **no** | `MASBCAM1` | `MAS2`, `MCC4`, `MCC7`, `RAN6` | `MASB` |
| 14 | `dow2scn1` | `dow2cam1` | **no** | `MASGCAM1` | `MAS7`, `RANS` | **nothing** |
| 15 | `myb1scn1` | `myb1cam1` | **no** | `MASCCAM1` | `IVA3`, `IVA5`, `MAS3`, `RANA` | `MASC` |
| 16 | `rec1scn1` | `rec1cam1` | **no** | `MAS3CAM1` | `RAN8`, `RAN9` | `MAS3`, `MASA` |
| 17 | `rev1scn1` | `rev1cam1` | **no** | `MAS5CAM1` | `GRA3`, `GRA4`, `GRA5` | `MAS5` |
| 18 | `rog1scn1` | `rog1cam1` | **no** | `MAS4CAM1` | `MASC`, `RANB` | `MAS4` |
| 19 | `sur1scn1` | `sur1cam1` | **no** | `MAS2CAM1` | `MASA`, `RAN5` | `MAS2` |
| 20 | `wou1scn1` | `wou1cam1` | **no** | `MAS7CAM1` | `WOL3`, `WOL5` | `MAS7` |
| 21 | `med1scn1` | `med1cam1` | **no** | `MASDCAM1` | `MAS4`, `RANC` | `MASD` |
| 22 | `mou1scn1` | `mou1cam1` | **no** | `MASECAM1` | `RANI`, `RANJ` | `MASE` |

The first ten are each the first definition of a story contract (selector 1, the chain goes on).
Each of the last thirteen scenes is flown by exactly one shipped contract, a one-mission `MAS*`
contract with selector 2 (it ends on the board), offered on story boards. The novice chain's
definitions (`NOVICE5`, `NOVICE8`, ...) fly ten of the scenes too and are left out: they are the
linear mode's.

## What the original does

**Recorded.** The builder's name rule, and that a story offer is the definition "presented as it
stands" by the offer reader `0x1006B2E3` (faction and body text). The completion flags are set by
the debrief constructor `0x1001EDE1`: in its scenario-specific branch the current scenario, with
characters 3 to 7 overwritten by `1scn1`, is looked up in the same table without regard to case,
and a hit sets that entry's flag. The branch is gated on the Commander's mode and on the
definition's selector being 2, 3 or 4, so a contract's last mission marks its entry. The flags
survive the story's end.

What follows from the record and the census: by the story's end the story contracts a career
took are marked by their own last missions, and a `MAS*` contract is marked only if it was taken.
Each board offers several branches and the company takes one, so most `MAS*` contracts are not.
**So the undefined names reach a free-play board as soon as the story entries ahead of them in
the table are marked, and a career that ran the story has marked most of those: the first
free-play board after a story is likely to offer some of them.** The reading that a board
reaches them only after ten named scenarios are completed is right in form, but in the original
those ten are mostly completed during the story, not in free play.

`dow2scn1` reads `dow1scn1` to the debrief's rule, which is not in the table. Nothing the original
flies marks entry 14, so once offered it stays on the free-play board for good.

**Corrected 2026-12-20.** Since the original's board writes its random contracts over the named ones (above), the
undefined names never reach a board in the original, and entry 14 is never offered there either. The marking is as
recorded, and the read settles its order: in the debrief constructor `0x1001EDE1` (the branch at `0x1001F61D` to
`0x1001F666`) the gates are the career's Commander flag and a selector of 3, 2 or 4; the scene with characters 3 to
7 overwritten by `1scn1` is compared without regard to case and a hit sets the flag (`0x1001F700`); if that name
equals `lut1scn1`, `free_play_unlocked` is set (`0x1001F72A`). **Only after both comes the test of outcome 2**
(`0x1001F734`), and it gates only the award, the expenses and the cleanup. So a lost last mission marks its entry
as a won one does. A Commander's death leaves the constructor before the branch and marks nothing. An ejection
leaves on the first entry while its film plays; that the debrief is entered again afterwards and then marks is
inferred.

**Not recorded.** What the original does with an offer whose definition is not in the archive:
what the archive fetch `0x10007EB6` returns for a missing name, what the offer reader does with
that (a blank card, a skipped offer, a crash), and what the definition loader `0x1006B879` does
when the offer is taken. The loader re-initialises the six offered lists before it dispatches a
chunk, so a load that finds nothing may leave the previous contract's header (its scene, pay and
successors) in place and fly the wrong mission, or fault. Nor is the order of the debrief
branch's gates recorded: whether the table lookup, and so the flag, comes before the outcome
test (a failed last mission marks the entry) or after it (only a won one does). Both questions
are a read of those three routines.

**Corrected 2026-12-20** (both questions read). A missing definition, had one been offered: the fetch
`0x10007EB6` reads the archive only and returns nothing on a miss; the offer reader `0x1006B2E3` shows the card
with a "no contract on file" text and leaves the faction as it was; the loader `0x1006B879` opens a modal box
warning of a crash ("Shell crash imminent!") and returns 0 without clearing its lists, and no caller tests the
return, so the previous contract's header would be flown (inferred). There is no table mapping the thirteen to
other names and no fallback. The mark comes before the outcome test, as above.

## What ours does

Ours never sets a completion flag. Nothing in the code writes `named_scenario_completion`, so a
free-play board always offers `mcc1cam1`, `bet1cam1`, `spa1cam1` and three random contracts, and
never reaches the thirteen. The test builds the state directly: a Commander company in free play
with every entry done but one, the board drawn by the builder, then the shell's own steps.

| Step | The ten defined entries | The thirteen undefined entries |
| --- | --- | --- |
| Offer line | the definition's faction, pay, year and scene; launchable | blank: no faction, pay 0, year 0, no scene; **launchable** |
| Departure review | the declared terms; can depart | no terms; can depart |
| Departure | saved, the contract loaded | **refused**: "The contract could not load: the campaign definition big1cam1 is not on file" |
| Briefing | the scene's orders and clip; can launch | not reached |
| Launch | the table's scene, which the archive holds | not reached |
| Settled | saved; the chain's next definition loads; the flag stays clear | not reached |

So the thirteen are a dead end at the departure in ours, and unreachable before it. With every
entry done the board is the three random contracts alone.

**Since ADR 0297 (2026-12-20)** the table above is the state before it. Now the settlement marks an entry as the
original's debrief does (`mercs_campaign::named_scenarios::mark`), and the board offers each of the thirteen as the
contract that flies its scene. The walk, with every entry done but one:

| Step | The ten defined entries | The thirteen undefined entries |
| --- | --- | --- |
| Offer line | the definition's faction, pay, year and scene; launchable | the `MAS*` contract's faction, pay, year and scene; launchable |
| Departure review | the declared terms; can depart | the `MAS*` contract's declared terms; can depart |
| Departure | saved, the contract loaded | saved, the `MAS*` contract loaded |
| Briefing | the scene's orders and clip; can launch | the `MAS*` contract's orders and clip; can launch |
| Launch | the table's scene, which the archive holds | the table's scene, which the archive holds |
| Settled | saved; the chain's next definition loads; the flag stays clear | saved; the entry marked; the board opens on the three random contracts |
| The contract's end | its last mission (selector 2, 3 or 4) marks the entry; the board opens on the three random contracts (`lut1` passes the story's end and its continued-play choice first) | (one mission) |

**Corrected 2026-12-20, the owner's "No ending in free play"** (ADR 0297, its amendment). `lut1` no longer passes
the story's end: a free-play `LUT4CAM1` (selector 4) settles like a contract that ends on the board, won or lost.
The debrief pays it once, as the story's `LUT4CAM1` does; no `MEND` and no continued-play choice; the Landing, then
the board, entry 9 marked. The story's ending and its choice play once, at the story's end, before free play.
`free_play_named::a_free_play_lut4_settles_like_any_contract_won_or_lost` flies it both ways.

## The correction proposed (not built)

**Built 2026-12-20** as ADR 0297, the owner's decision: "Keep named scenarios as a departure and make them work:
mark them complete as the original's debrief does, and offer the 13 as the MAS* contracts that fly their scenes."
Point 3 took its first choice as a proposed default, his to reverse: entry 14 is marked when `dow2scn1` is flown
(by `MASGCAM1`). The proposal as written:

The original's behaviour for the thirteen names is not recorded, and it is likely a dead end of
its own: no definition of those names exists anywhere in the original's files. The correction is
therefore the owner's to decide. What would be built:

1. **Mark the entries as the original's debrief does**: the Commander's mode, selector 2, 3 or 4,
   the scenario's characters 3 to 7 made `1scn1`, looked up without regard to case. Both presets,
   since it is the original's own rule. The outcome gate's place needs the read above.
2. **Offer each of the thirteen as the `MAS*` contract that flies its scene**, from an audited
   table of thirteen rows (entry, the name the builder makes, the definition to offer), held to
   the archive by a test: the definition exists, its header names the entry's scene, it is the
   only story contract that flies it, and its selector is 2. The correction applies only where
   the archive lacks the built name, as `BRIEFING_CLIP_CORRECTIONS` does. The offer is then the
   `MAS*` definition as it stands, so its text, pay, salvage answer and the audited terms tables
   (keyed by the `MAS*` names) all apply unchanged. Both presets, with a decision record.
3. **`dow2scn1`**: mark entry 14 when `MASGCAM1` is flown (by the table of point 2), or keep the
   original's rule, under which it is offered for good once reached.

## Nearby, not changed

- The install tree's root holds `rnd0cam1.bwd` (908 bytes: scene `ran0scn1.bwd`, faction
  `FREERASS`, a Free Rasalhague Republic contract text). [The format](../formats/campaign-definition.md)
  says no `RND*` resource exists, from a census of the archive alone. It is the stub `RAN0CAM1`
  would ask for, not free play's `RAN1cam1`; whether the original's fetch reads loose files is
  unread.
  **Corrected 2026-12-20.** It is read: loose files are read only by a second fetch `0x10007E88`
  (`<name>.BWD` from the current folder), called for names beginning `RND` and, from the loader's tail, for `RAN`
  names rewritten to `RND`. So `rnd0cam1.bwd` belongs to a `RAN0` contract, not to free play's `RAN1cam1`. Ours
  does not read it (not changed).
- The debrief branch that sets `free_play_unlocked` on a won `lut` mission also pays
  `contract_award_a` a second time; it is not built (the 2026-09-23 contract pay handover).
  **Corrected 2026-12-20.** The unlock is not gated on a won mission: it is set before the outcome test, on any
  outcome but a Commander's death. Only the second award (with the expenses and the cleanup) waits for outcome 2.
  Ours reaches free play by the story's end instead: `LUT4CAM1` (selector 4) plays `MEND` on either outcome and its
  continued-play choice sets `free_play_unlocked` (`Shell::finish_story`), as the original's C03A does. Neither
  the debrief's unlock nor its second award is built.

## Tests

`free_play_named::the_named_scenario_table_and_each_entry_walked` (archive-backed, `#[ignore]`):
the table above, the ten defined and the thirteen not, each of the thirteen flown by one `MAS*`
contract with selector 2, entry 14 marked by nothing under the original's rule, and each entry's
walk through the shell as the step table since ADR 0297 gives it, its contract followed to its
end and its entry marked.
`free_play_named::every_stand_in_is_held_to_the_archive` holds the 13-row table to the archive, and
`free_play_named::a_career_plays_free_play_until_the_board_is_random_contracts` takes a company that
flew two `MAS*` contracts in the story through free play until all 23 are marked. The archive-free
tests are `mercs-shell`'s `named_scenario_tests` and `mercs-campaign`'s `named_scenarios`.
