# ADR 0094: A mission's end written down and its verdict shown in a direct launch; gra3's two endings and out2's Nav Delta read

- Status: **Built**, 2026-10-23, wave 5's stage 12, G15; unflown. The
  number is a placeholder until integration. **No `RULE` byte**: nothing
  the simulation steps moves (every one of the owner's stage 11 flights that
  ends replays to every checkpoint (16 of them), the standard run's 11 too, and the
  soak's fingerprint stays R14's `0x59a0704d2ca632d2`); a presentation
  lever, `MERCS_MISSION_VERDICT=off`, gives the picture before. Both
  presets.
- Amended 2026-10-24, G15r: **gra3's bribe taken at the DropShip**, both
  presets, `RULE` version 68 (a placeholder; see the section of that
  name).
- The owner (stage 11's answers, design review notes,
  "2026-10-23, night", Q5): "I think that there are two endings to gra3.
  Turning around and returning towards nav Alpha will have the DC mechs
  turn on you. killing them terminates the mission, is that case correctly
  handled? (I believe it is, but I can't verify as I don't see the mission
  result screen) Returning to Nav Alpha without first killing the DC mechs
  in that scenario also doesn't end the mission (should it?)." And Q9: "the
  objective on out2 is to go to nav delta and clear it. Is that supposed to
  be hidden by any chance? ... The briefing should reveal as much."
- Builds on [ADR 0078](0078-mcc1-ends-without-the-meeting-an-ammunition-explosion-credited-three-dropships-unseen.md)
  (the mandatory word decides the end, both builds; `MERCS_MISSION_TRACE`),
  [ADR 0084](0084-a-record-that-bound-nothing-is-answered-spa3-and-bet3-end.md)
  and [ADR 0088](0088-every-record-deciding-at-its-first-evaluation-and-mcc7s-barracks-shown-when-they-fail.md).

## What a flight showed at a mission's end

The runtime latches the end the original's way
([mission-end.md](../behavior/mission-end.md)): the player's group no
longer running, or the player's Mech destroyed or ejected; two seconds
later `mission_over` holds and the window stops stepping. Before this:

- **The flight's log** (`MERCS_LOG`, the `client.log` of every Fly folder)
  wrote each objective's change and **nothing at the end**. stdout said
  `mission: over at tick N (Some(Objectives))` and no verdict.
- **On screen, Enhanced**: nothing. The Enhanced HUD leaves the message
  bar off the screen (the owner, 2026-10-01), so *Exiting Mission Area...*
  and *Press SPACEBAR to advance viewpoint, or CTRL-Q to exit.* never
  show; the world stops and the window waits to be closed.
- **On screen, Classic**: the original's two banners on the bar, neither
  naming the result.
- **In the original** the verdict is the shell's: its debrief reads the
  result block ([campaign-mission-result.md](../behavior/campaign-mission-result.md))
  and shows the scene's `DBFS` or `DBFF` text (*MISSION SUCCESSFUL*,
  *MISSION FAILED*). A campaign flight here hands the window back to the
  shell's debrief too (`campaign::ENDING_HOLD`). **A direct launch has no
  shell**, so a Fly-script flight never showed one: what the owner meant
  by "I can't verify as I don't see the mission result screen".

## Decision

`mercs-client`'s `mission_verdict`, both presets:

- **Written once, at the latch**, to stdout and the flight's log, campaign
  or not: `mission: ENDED at tick T (s), <why>; the player's star (group
  G) <status>: MISSION SUCCESSFUL | MISSION FAILED | MISSION FAILED: OUT OF
  TIME`; then `mission: decided by ...`, the records that decided it as
  the group loop aggregates (a failed mandatory record and the control
  that failed it, every mandatory record succeeded, a control on the whole
  group, or the deadline; for a player destroyed or ejected with the star
  still running, nothing, the shell reading a failure, and every mandatory
  record still holding the end); then `mission: debrief: ...`, every record
  the result block carries (the shown ones) with its words and status.
- **Shown in a direct launch** (an `App` with no campaign flight; the
  self-test too), from the latch for as long as the window stays: under
  the Enhanced HUD a box at the frame's middle, under CRITICAL DAMAGE's
  place so a death shows both, *MISSION SUCCESSFUL* in the HUD's green or
  *MISSION FAILED* in its red, coming up over a quarter second; under
  Classic's HUD the bar's *Exiting Mission Area...* line reads the verdict
  after it (*Exiting Mission Area... Mission successful.*), in the bar's
  own font. The box and the line are drawn from the watch; the runtime's
  bar and its slots are untouched.
- **A campaign flight shows nothing new**: its shell's debrief is the
  verdict, as the original's.
- `MERCS_MISSION_VERDICT=off`: nothing on screen (the log lines stay).

**Not in the headset**: the VR HUD lays its elements out on its own planes
(`vr_hud.rs`) and does not draw the box; Classic's line reaches the
headset with the bar. A follow-up if the owner wants the box there.

## Measured

- **His 16 stage 11 flights that end** (and gra3's `-203408`, which does not),
  replayed with no window in their launch environments, every checkpoint
  matching: 11 `MISSION SUCCESSFUL` (bet3 x3, sol1, big1, buz1, mcc1, mcc7,
  out2, sol4, wol2), gra3 x2 `MISSION FAILED` by a failed mandatory record,
  sig3 and wol1 the player destroyed and wol1 ejected, `MISSION FAILED`
  (not completed).
- **Frames** (the self-test over his recordings, stopped each second, the
  base build against this one): before the latch every frame equal in RGB;
  from it the box's 522 by 70 pixels alone differ (36,540 pixels, Enhanced:
  gra3, sig3's death); Classic's bet3 the bar's line alone (666 pixels);
  with the lever off every frame equal to the base; the nearest-filter
  control differs on every hardware frame. sig2's self-test, which ends no
  mission, equal on the CPU and GPU worlds and Classic's HUD.

## gra3's two endings, read

**The table** (`gra3scn1`'s `MTBL`, byte for byte the same in both
archives, as are every `gra3` resource's chunks and its `NAVP` markers;
the briefing and both debriefs the same). The player's group 0:

| Record | Kind | Req. | Shown | Needs | What |
| ---: | --- | --- | --- | --- | --- |
| 1 | destroy | M | yes | | "Clear the ship of Enemies": the Dread Legion's Centurion, Crab and Flashman (group 1) |
| 2 | reach | O | no | | within 300 m of the hull's approach (marker `gra3gou1`) |
| 3 | reach | O | no | 2 succeeded | back within 1.2 km of Nav Alpha (`gra3gou2`; the start is 1.1 km from it) |
| 4 | reach | O | no | 3 succeeded | within 1 km of Nav Alpha (`gra3gou3`) |
| 5 | reach | M | yes | 1, 3 or 4 succeeded | "Nav Alpha", the dust-off (100 m) |
| 6, 7 | fail 3, fail 4 | O | no | 1 succeeded | the turn-back closed once the ship is clear |
| 8, 9 | destroy | O | no | | the Draconis Thug (group 2) and Dragon (group 3) |
| 10 | reach | O | no | 8 and 9 succeeded | "Destroy Draconis Support": Nav Alpha (`gra3gou4`) |
| 11 | fail group 0 | O | no | 10 succeeded | |
| 12 | fail 1 | O | no | 8 and 9 succeeded | |
| 13, 14, 16 | leave, leave, fail group 0 | O | no | | leaving the area fails the mission |
| 17 | reach | O | no | | inside the hull: the Dread Legion's attack (group 1 record 1) |
| 18, 19 | show 10, hide 1 | O | no | 4 succeeded | the turn-back |

Groups 2 and 3 (the Draconis Mechs, `PlayerAligned`, team 1) attack the
player (record 2, destroy `userstar`) once record 4 succeeds, and each
one's death marks record 4 succeeded (record 1, objective succeeds) if it
has not yet. The briefing: "ENTER the HULL and DESTROY the DREAD LEGION
... RETURN to your DROPSHIP at NAV ALPHA when the DREAD LEGION is
destroyed"; `gra3dbff`: "As you have failed to meet the terms of your
contract, you have been terminated. You have allowed the Dread Legion to
escape ... We intercepted the Dread Legion's transmitted bribe attempt".

**So the two endings are the table's**: clearing the ship and dusting off
at Nav Alpha wins; turning back toward Nav Alpha before the ship is clear
(near the hull, then back past the start) makes the pilot a deserter: the
Draconis Mechs turn on him, "Clear the ship" is hidden and "Destroy
Draconis Support" shown. **Destroying both fails the mission on that
pass**: record 12 fails record 1, mandatory, and a failed mandatory
record fails the group. Record 10's own ending (Nav Alpha after both are
dead, record 11 failing the group) can never come first: record 12 needs
the same two deaths and fires on the same pass. **A deserter on Nav Alpha
with the Draconis Mechs alive does not end it** in either build: record 5
succeeds and record 1, hidden, still holds the end; clearing the ship
after all wins it.

**Both builds read the table so** (beyond ADR 0078's aggregation and the
controls already specified in
[mission-objective-predicates.md](../behavior/mission-objective-predicates.md)):
the aggregation fails a group on a mandatory record at 6 or 8 (16-bit
`0x100422C3`-`0x10042305`, the failed status 3 at `0x10042381`; 8-bit
`0x1002FB55`-`0x1002FB6A`, `0x1002FB94`); the objective-fails control
writes 6 unless its target is already 5 or 6 (16-bit `0x10041D61`, the
guard at `0x10041DCB`; 8-bit `0x1002F838`, the guard at `0x1002F87A`, the
write at `0x1002F893`); the group-fails control writes 3 with no guard
(16-bit `0x10041C30`, the write at `0x10041C62`; 8-bit `0x1002F778`,
`0x1002F79F`); the visibility control toggles the shown byte only (8-bit
`0x1002F7C8`), which the aggregation never reads.

**His three flights, traced** (`MERCS_MISSION_TRACE=1810`, every
checkpoint matching):

- `-203408`: near the hull (record 2, tick 3,209), inside it (17, 5,289:
  the Dread Legion attacks); the last of the three destroyed at 14,998
  (record 1 succeeded; 6 and 7 fail 3 and 4; 5, "Nav Alpha", active); he
  left the mission from its menu at about 102 s, 1.7 km from Nav Alpha.
  **It should then have ended, a success, on Nav Alpha**, as both builds'
  table has it (the script's loyal run).
- `-203614`: near the hull (4,035), back past the start (3 at 6,067, 4 at
  8,496: 10 shown, 1 hidden, the Draconis Mechs' attack); the Dragon
  destroyed at 17,369, the Thug at 24,264: record 12 fails record 1, and
  the mission ends, **MISSION FAILED**, as both builds end it.
- `-203937`: the same turn (2 at 4,826, 3 at 7,517, 4 at 9,459); on Nav
  Alpha at 15,523 (record 5 succeeded; the end held by record 1, as both
  builds hold it); the Thug at 26,232, the Dragon at 31,232: **MISSION
  FAILED** by record 12.

"credited to the player; the player's kills 0" on each Draconis death is
both builds' tally: a kill counts only an opposing victim
([damage-resolution.md](../behavior/damage-resolution.md), *Kill
attribution*); the Draconis Mechs are on the player's side.

**Nothing built for gra3**: this project ends both endings as both builds
do (`mission_verdict::tests::gra3s_two_endings_in_both_presets`, since
G15r `gra3s_endings_in_both_presets` with the tables as authored, Classic
and Enhanced alike: the loyal run and the deserter who clears the ship
after all succeed, the deserter who destroys both Draconis Mechs fails on
that pass, the deserter on Nav Alpha runs on with record 1 holding).
Whether a deserter reaching Nav Alpha should end the mission is a
question for the owner (the authors wrote no such ending); he answered
"Yes, fix the hole.": see *gra3's bribe taken at the DropShip* below.

## out2's Nav Delta, read

`out2scn1`'s player's group 0 (the table and markers the same in both
archives): record 1 "Goto to Nav Delta" (a reach of `out2nav4`, 100 m)
and record 2 "Clear Nav Delta" (destroy `out2ens1`, the Executioner at
Nav Delta) are **mandatory and shown from the first second**; the only
others are a hidden reach of the map's middle (it sends group 4's two Fire
Moths to Nav Beta and on the player) and the two leave-the-area records.
**Nav Delta's marker is a nav point like the others**: `out2nav4`, "Nav
Delta", in use, owned by the player's group, on the nav list from the
start with Alpha, Beta and Gamma. Nothing reveals it because nothing hides
it. **What guards it**: the Executioner, powered down on it (in his flight
it powered up at tick 17,310, the player 500 m off), and 65 m off the
Kodiak he is sent to steal (group 7, left powered down). **The others**:
a Linebacker 430 m from Nav Beta, a Kodiak and a Grizzly 50 m from Nav Gamma
with two aircraft 300 m off, two more aircraft 2 km out, the two Fire Moths at the
middle; Nav Alpha, 900 m from the start, unguarded. **The briefing**
(`out2brf1`, both archives alike): "The Ghost Bears are vainly attempting
to guard all possible objectives in the area. Now the time has come to
steal the OmniMech. Stay away from areas you have already attacked or
threatened, as they will surely be guarded. ... GOTO NAV DELTA and STEAL
the GHOST BEAR 'MECH. DESTROY all ENEMIES near NAV DELTA. ... Objectives
Target: GOTO NAV DELTA / Target: DESTROY ALL ENEMIES NEAR NAV DELTA"; the
journal: "All the 'Mechs that should be scouring the planet looking for us
are instead protecting the useless installations I destroyed a week ago."
So **not a find-the-right-point mission**: the guarded nav points are the
decoys the campaign's earlier raids made, and the briefing names Nav Delta
outright. The briefing movie's speech (`OUT2BRF1.SMK`, 5.7 s) was not
transcribed (no speech recogniser on this machine). His flight `-205951`
ends **MISSION SUCCESSFUL** at 129 s (the Executioner destroyed at
23,075, Nav Delta reached at 23,340). Nothing built.

## gra3's betrayal: the offer and its pay (G15's follow-up, read only)

The owner: "The mechs in the ship claim to pay you 'twice what the combine
is paying you if you return to your dropship, we'll take it from here' if
returning to the dropship at nav alpha without destroying the two DC mechs
doesn't successfully end the mission (with an alternative outcome) that
seems like either something we haven't recovered properly, or an
oversight on the developers part".

**The offer is a record's success line.** Records 2, 3 and 4 of the
player's group carry the success tokens `gra3001S`, `gra3002S` and
`gra3003S`, three voice clips in the archive's `SNDS` (11.9 s, 7.2 s and
6.1 s at 11,025 Hz). The evaluator's success tail hands a record's pair
to the announcer (16-bit `0x1004216A`-`0x1004217F` calling `0x10040FBE`
with 5; 8-bit `0x1002F9D5`-`0x1002F9E6` calling `0x1002EDB0` with 5),
which commits the sound whatever the record's visibility and posts no
words for a hidden one (G14's read, `0x10041097` / `0x1002EE6F`); the
three records' descriptions are empty, so the bar carries nothing. So
the offer (`gra3001S`, the longest) plays on record 2, the approach to the
hull, and the two shorter lines on records 3 and 4, the return past the
start (his flights: -203408 at tick 3,209; -203614 at 4,035, 6,067 and
8,496; -203937 at 4,826, 7,517 and 9,459). Windows' dictation reads only
fragments of `gra3001S` ("Attention ... the combine ..."), not enough to
quote; the owner's words are the transcript. **What the offer changes in
the table** is set out above: record 4 (inside 1 km of Nav Alpha) shows
10 and hides 1 and releases **the Draconis Mechs'** record 2, destroy
the player (groups 2 and 3). The ship's Mechs (group 1) never change
sides: their only order, destroy the player, waits on record 17 (the
player inside the hull), offer or not.

**The pay is the shell's, and it is authored.** The shell (one
`MW2SHELL.DLL` for both simulation builds; the 8-bit tree carries none)
reads the result block's outcome code alone (`0x100C8F88`):

- the debrief's text is the scene's `DBFS` when the code is 2 and its
  `DBFF` otherwise (`0x1001C6EA`, the test at `0x1001C761`, called from
  the debrief constructor at `0x1001F21F`);
- the contract's compensation is `contract_award_a` on 2 and
  `contract_award_b` on 0, 3 or 4 (`0x1001E89A`;
  [campaign-mission-result.md](../behavior/campaign-mission-result.md),
  *Contract compensation*);
- the next contract comes from the definition's success or failure list
  by the same flag ([campaign-contract-progression.md](../behavior/campaign-contract-progression.md)).

**`gra3cam1` (both archives alike) carries `award_a` 2,000,000 and
`award_b` 4,000,000**: the failure pays twice the success, the bribe's
"twice what the combine is paying you". Its `gra3dbff` is the betrayal's
debrief ("terminated ... We intercepted the Dread Legion's transmitted
bribe attempt"); its success and failure lists are the same three
(`Sol1Cam1`, `Mas5Cam1`, `RanHCam1`), and its selector (type 2) ends the
contract either way. No record is read as a betrayal: the objective rates
pay each shown record that succeeded by its result kind (record 1 kind
1, record 5 kind 8, record 10 kind 1), the kill bonus by the handoff's
tallies. **So the betrayal outcome is the failure outcome, by design**:
any failure of gra3 pays 4,000,000 and shows the bribe's debrief, MISSION
FAILED at its head.

**The failures there are after the offer, in both builds**: both
Draconis Mechs destroyed (record 12 fails record 1, code 3); leaving the
area (record 14, 2.2 km from the map's middle, then 16 fails the group,
code 3; Nav Alpha is 1.8 km out, the boundary 400 m past it); the player
dead or ejected (code 0, which pays `award_b` too). **Nav Alpha alone ends
nothing**: on that pass record 5 succeeds; 10, 11 and 12 fail their
dependency test and are not evaluated further; 13 and 14 answer inside
the area; the aggregation finds 0 and 5 succeeded and 1 active (hidden),
so the group runs on (16-bit `0x10042286`-`0x1004233F`, 8-bit
`0x1002FB4C` loop). Record 10's own "escape" (Nav Alpha once both
Draconis Mechs are dead, 11 failing the group) can never come first,
since 12 fails the group on their deaths. **An authors' oversight, not a
recovery this project missed**: the pay and the debrief for taking the
bribe exist; the table gives no way to take it at the DropShip itself.

**This project** pays the same (`mercs_campaign::settlement::compensation`:
`award_b` on a failure, 4,000,000 for gra3) and picks the next contract
by the same flag. Its debrief does not show the `DBFS`/`DBFF` texts (it
shows the outcome, the objectives and the settlement): a presentation the
shell has and this project does not (it does since B16's
[ADR 0096](0096-the-debrief-shows-the-missions-own-text.md)). The flight's MISSION FAILED box
reads as `gra3dbff`'s own head reads. Nothing built.

**The smallest correction that would author it** (the owner's to decide;
a `RULE` byte, since his turn-back recordings that reach Nav Alpha
would move): record 10's dependencies taken as "4 succeeded" in place of
"8 and 9 succeeded", so a deserter on Nav Alpha completes record 10 and
record 11 fails the group on that pass. That is the betrayal at the
DropShip: code 3, `gra3dbff`, 4,000,000, plus record 10's kind 1
(100,000), shown and succeeded. Record 12 stays, so destroying both
Draconis Mechs still ends it as before. Both presets or Enhanced alone is
his to say.

## gra3's bribe taken at the DropShip (amended 2026-10-24, G15r)

The owner: "Yes, fix the hole. Happy with what you've asserted there."
Both presets, the coordinator's recommendation he accepted. `RULE`
version 68 (a placeholder), `Rules::dependency_repairs`, corrected in both
columns; `MERCS_DEPENDENCY_REPAIRS=authored` is the table as both builds
read it, and every recording made before version 68 replays so.

**The sketch above was one row short.** With record 10 waiting on record 4
alone, a deserter who goes back and clears the ship after all, then
dusts off, would fail: record 10 activates on the turn and stays active
(a dependency is read only while a record is pending), `gra3gou4` is
`gra3nav1`'s place and radius (both (0, 0, -180000), 100 m), so on Nav
Alpha records 5 and 10 succeed on the same pass and record 11, visited
before the aggregation, fails the group. Both builds win that flight (the
script's `DeserterClears`, authored), and the read above said it still
wins. The table's vocabulary carries no "not succeeded", and no authored
record can be retargeted without a side effect (records 6 and 7, "fail 3"
and "fail 4 once 1 succeeds", keep a loyal pilot walking home from the
turn-back's lines and from the Draconis attack). So the repair is two
parts, one row of `mercs_sim::objective_repairs::REWIRES`:

- **Record 10 waits on record 4 succeeded** (mode any) in place of 8 and 9
  succeeded (mode all). The row is keyed to the table: scene, group 0,
  record 10's kind (reach), the group's 20 records and the authored
  dependencies are all checked, and the record must still be pending.
- **A record 20 is appended**: an objective-fails control, hidden,
  optional, no tokens, waiting on record 1 succeeded and naming record 10,
  written by the same arm as the authored ones (a target already over is
  left alone). Once the ship is clear the bribe is off.

Record 12 is untouched. **The census** (`mcc1_ending::the_dependency_repairs_census`, since 2026-12-08 a block of
`the_optional_objectives_census`,
every scene of the archive built and repaired, the 16-bit build's archive
and the 8-bit build's): only gra3scn1 changes, and its table before the
repair is the one the row is keyed to in both.

**Flown by script** (`mission_verdict::tests::gra3s_endings_in_both_presets`,
five scripts, Classic and Enhanced alike, authored and corrected; the
settlement each would make in a campaign beside it, `gra3cam1`'s selector
2 ending the contract either way, its lists the same three):

| Script | Authored | Corrected |
| --- | --- | --- |
| Loyal: clear the ship, Nav Alpha | succeeded, award A 2,000,000 + 100,000 (record 1) | the same (record 20 fails record 10 while pending, hidden: nothing shown or paid moves) |
| Deserter, both Draconis Mechs destroyed | failed by record 12, award B 4,000,000 | the same |
| Deserter on Nav Alpha, the Draconis Mechs alive | runs on, record 1 holding | **failed on that pass**: records 10 and 11 succeeded, outcome 3, award B 4,000,000 + 100,000 (record 10), "decided by a control on the whole group: group 0 record 11" |
| Deserter who clears the ship, then Nav Alpha | succeeded, award A | succeeded, award A; record 10 shown failed (record 20), where both builds leave it in progress |
| Deserter on Nav Alpha, then the ship cleared there | succeeded once the ship is clear | failed on Nav Alpha, as the deserter above |

**His three gra3 flights** (stage 11, recorded at `RULE` 64): replayed as
recorded, every checkpoint matches and each ends as before (-203408 101,
-203614 136, -203937 174 checkpoints). Carried to version 68 with the
repair on (the recording's ruleset re-encoded: D10's 65, R15's 66 and
R16's 67 bytes as he flew, 0, then 68's byte corrected), **-203937 ends at tick 15,523 (85.8 s), on
Nav Alpha**, MISSION FAILED, decided by record 11, records 5 and 10
complete, where it ended at 31,232 by record 12 before; the simulation's
checkpoints still match to its end (174), so it parts only in the
mission's end. -203408 (the loyal clear, left from the menu) and -203614
(both Draconis Mechs destroyed, 24,264) end as before.

What the pilot sees: the same box and debrief as any failed gra3 (MISSION
FAILED, and `gra3dbff`'s text on the debrief since B16), with "Destroy Draconis
Support" complete beside "Nav Alpha".

## Consequences

- Every flight's log now says how its mission ended and why; the lanes'
  "does this mission end" question reads from one line.
- A direct launch shows the verdict; the original's banners are kept
  (Classic's line is extended, not replaced).
- No `RULE`, no saved field for the verdict: its lever is read per flight.
  gra3's bribe (G15r) takes `RULE` version 68 (a placeholder): a turn-back
  recording that reaches Nav Alpha ends there.
