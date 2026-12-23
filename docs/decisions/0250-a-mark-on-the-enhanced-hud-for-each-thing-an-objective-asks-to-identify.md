# ADR 0250: A mark on the Enhanced HUD for each thing an objective asks to identify

- Status: **Built**, 2026-12-08 (branch `fleet/wr7-hudmark`). **Unflown.** The
  picture only: no rule, no ruleset field, no edit to `mercs-sim`; every
  recording replays with every checkpoint matching.
- The owner's words (flight checklist 5, 2026-12-08), on rec2scn1's four
  identifications, which he flew and was unsure had worked (the diagnosis,
  `notes\wr6-d-rec2-obj.md`, found no fault: each identification is made by
  holding the thing as the target and pressing Inspect inside 274 m, and the
  only cue was a tone and a two-second readout). Offered a mark on the HUD for
  each ship identified, he said: "That seems like a decent idea. Sure." Ordered
  in words, so **on by default under the Enhanced HUD**, `MERCS_IDENTIFY_MARK=off`
  the lever that puts today's HUD back. Classic's HUD (the original's) and the
  original HUD under the Enhanced preset are as they were.
- Task 1 of the same lane, in the same round: the original objectives pane
  (element 19) is no longer drawn under the Enhanced F12 list
  (`hud_original.rs`: it was the one pane round it that the `replaced` flag did
  not skip). No lever: the panes round it have none.
- **Amended 2026-12-24** ([below](#amendment-2026-12-24-no-mark-where-finding-the-thing-is-the-task)):
  where finding the thing is the task, nothing marks it before it is identified.
- Related: [ADR 0038](0038-one-press-takes-the-target-at-the-reticle.md)
  (the reticle key holds an unflagged static, which is how rec2scn1's ships are held); `docs/behavior/player-command-block.md`
  (the identification step).

## The census

Every record of the player's star, in every scene but the `mis*` menu ones, whose
kind asks *has it been identified?* (`TARGETS_DISCOVERED` `0x8`,
`GROUP_DISCOVERY` `0x20`): **24 records in 16 scenes, all kind `0x8`, none `0x20`,
each binding exactly one thing, no navigation marker among them** (a nav point is
identified by standing at it, and has its own mark). Fifteen are actors, nine
statics (all with hit points).

| scene | records | the thing | listed in F12 |
|---|---|---|---|
| bet3scn1, bet5scn1 | 7, 8 | an actor each ("recon1", "recon2") | yes, optional |
| dom1scn1 | 18 | an actor | no text |
| gra2scn1 | 6 | the DL Catapult actor | "Inspect the DL Catapult to use the traitor" |
| gra5scn1 | 1 | the Star League Cache (static) | "Identify the Star League Cache", mandatory |
| lut3scn1 | 1 | the Jaguar Commander (actor) | "Identify the Jaguar Commander", mandatory |
| lut6scn1 | 1 | the same commander | "Find the Jaguar Commander", mandatory |
| mcc2scn1 | 3 | Commander Varus (actor) | "Find Commander Varus", mandatory |
| mcc4scn1, mcc7scn1 | 10 | an actor each | no text |
| med1scn1 | 1 | the terrorist vehicle (static) | "Recon Terrorist Vehicle" |
| rec2scn1 | 2 to 5 | the four DropShips (statics, hp 2500, flying paths) | no text; the line is "Recon all enemy Dropships" (record 6) |
| sur1scn1 | 5 | the chemical plant (static) | "Recon Chemical Plant", mandatory |
| tra3scn1 | 7, 8 | two statics (hp 20) | no text |
| wol3scn1 | 10 | the Clan Commander (actor) | "Find the Clan Commander", mandatory |
| wou1scn1 | 1 to 3 | three actors | no text |

Eleven records in ten scenes have a line of their own in the objectives list;
thirteen have none (rec2scn1's four among them), so **the count cannot live only
on the identification's own line**. Every one of the things can be destroyed
(actors always; every static has hit points) or fly or walk off before it is
identified, and then its objective cannot finish. Seventeen of the 24 records bind a thing that a destroy objective binds
too. The mark does not say a thing is lost.

## The mark

All of it reads what the simulation holds, through the objective's own predicate
(`mercs_sim::objectives::answer`, `Question::Identified`, the player's group: the
`0x20` flag **and** the group's own bit in the discovery word), once a frame. The
rule that gathers it is `mercs_app::hud::identify_groups`.

- **The held target's tag**, in the target box under its range, the Enhanced HUD's
  own words and colours: **NOT SCANNED** in amber (the scratchpad's words and
  colour for a target not yet inspected) until it is identified, **IDENTIFIED** in
  green (the scratchpad's colour for what inspection found) after, each with its
  objective's count, `2 OF 4`. It is the readout's count while the two-second swap
  shows the thing's contents.
- **Its contact**, on the radar and on the compass, where it is one (a thing whose
  flags carry no radar bit, which is rec2scn1's DropShips, is not): a ring round
  the mark, amber while it is to identify, dim once identified (the colour a nav
  point reached and an objective done take).
- **The objective's line** in the F12 list, and on the cockpit's mission page,
  carries `2 OF 4` while it is open and keeps its own word (`DONE`) once settled.
- **Which line counts which things.** An identification record counts toward itself
  where it has a line; where it has none it counts toward the listed record a
  control carries its completion to, through the records it waits on (rec2scn1:
  records 2 to 5 wait-for-all in record 1, which controls record 6, "Recon all
  enemy Dropships": that line reads `0 OF 4`, then `1 OF 4`). The identifications
  with no line anywhere (dom1, mcc4, mcc7, tra3, wou1) are one count of the star's.
  A record that only waits on them (rec2scn1's "Nav-Beta") carries none.
- The VR HUD draws the target box through the same path, so the tag shows there.

## The lever

`MERCS_IDENTIFY_MARK=off` (also `0`, `false`, `none`) leaves it all out; the
client's log says which at the start of a flight (`identify mark: ...`).
`mercs_render::hud::HudState` carries the marks (`identify_marks`,
`identify_held`) and the list's counts (`Objective::identify`); the original HUD
reads none of them.

## Tests

`hud::tests::the_identify_mark_follows_the_objectives_question` (`mercs-app`) takes
rec2scn1's record graph and holds that the marks and the counts follow the
predicate (the flag alone, or another group's bit, is not the group's), that the
count lands on record 6 and not on the nav record, and the lever's words.
`enhanced_hud::tests::a_thing_to_identify_wears_its_state_and_the_count`
(`mercs-client`) holds that the tag, the ring and the list's count are drawn in the
states and colours above and that a state without marks draws what it drew before.
The census is `mission_holds::the_identification_objectives_of_the_archive`
(ignored, needs `MERCS_PRJ`).

## Checked

The owner's rec2scn1 recordings of 2026-12-07 and 2026-12-08 replay on this
build with every checkpoint matching (141 of 141, 111 of 111); the 11 standard
replays all match; the soak's fingerprint is `0x59a0704d2ca632d2`, unchanged; the
client's whole suite in release passes (1907, 299 ignored); `clippy --release
--workspace --all-targets -D warnings` is clean. The self-test's glyph atlas
did not fill (no `glyph atlas` line in the log).

## Seen

Stills from the client's self-test of the owner's rec2scn1 recording of
2026-12-07 (`flights96635755`, the diagnosis's; the Inspect is at tick 6930),
the F12 list open, at 1920 by 1080 and 1280 by 720, row one the flown build
`wr6-1-b469ecce`, then the lever off, on, on with the list closed, on at 720
(`imports\remake\world\world-remake-7\hudmark\sheet-full.png`, and `sheet-diff.png`,
a 1:1 crop of what the mark changed). Before the Inspect (run second 37 to 38) the
held ship says `NOT SCANNED  0 OF 4` in amber under its range, and the list line
`Recon all enemy Dropships  0 OF 4`; just after (38.2, 38.6) the tag says
`IDENTIFIED  1 OF 4` in green and the line `1 OF 4`. Lever off is today's HUD.
lut3scn1's recording of 2026-12-06 shows `Identify the Jaguar Commander  0 OF 1`
in the list. The original objectives pane (blue head, green lines) sits under the
list in the flown build and is gone in this one (`task1-pair-41.png`).
The weak parts: when the box stands low and central, as at second 37, the tag
sits against the speed box and the weapon rows (legible, touching); when it
stands top left, as at 38.6, its name above the box meets the list's line (the
name already did); at 720 the tag is the range's size and small. Not seen:
the contact ring on a real flight (rec2scn1's ships are not radar contacts; the
unit test draws it).

## What is not done

- The mark says nothing of a thing lost (destroyed, or gone) before it was
  identified; the objective then cannot finish and the count stays short.
- A thing in no radar bit and not the target (rec2scn1's DropShips) has no mark
  until it is held: there is no world-space mark on a thing that is not the
  target, because the Enhanced HUD has none for any contact.
- Not timed on the GTX 960 or the M2 Mac; not flown.

## Amendment, 2026-12-24: no mark where finding the thing is the task

A tester's report: on `tra3scn1` the pilot is to scan six trucks for the two that
carry ammunition, and only those two said NOT SCANNED 0 OF 2, so there was nothing
left to scan for. The same held for the Rising Sun Hotel and for the Mechs a mission
asks him to pick out, whose contacts wore the ring. The mark was made for things
whose place is known (rec2scn1's DropShips). The decision: keep it there, and leave
it out where the thing is what the mission asks the pilot to find.

**The rule.** Each of the 24 records is a *search* or a *known* thing
(`mercs_app::identify::SORTED`, one table with a reason beside each entry).

- **A search's thing is told from its neighbours by nothing before it is
  identified:** no words on the target box, no ring on the radar or the compass, no
  count on its line. Once identified it has its green IDENTIFIED and the count of
  those found, `1 OF 2`, and its line counts from the first found (tra3scn1's
  "Identify Trucks with Ammo", which its record 29 completes from 7 and 8).
- **A known thing is marked as before**, from the start.
- **A record the table does not hold is a search**: an add-on's scene, or one an
  add-on adds to an archive scene.

| scene | records | side | why |
|---|---|---|---|
| tra3scn1 | 7, 8 | search | two of six Hover Trucks, "Identify the trucks carrying ammunition" |
| bet3scn1 | 7, 8 | search | "Identify and destroy the rebel leaders": one of three SRM Carriers, and a Panther, among the rebels |
| bet5scn1 | 7, 8 | search | "identify and target the rebel leaders": the same two |
| dom1scn1 | 18 | search | "Identify and destroy the force commander": one of five Mechs that all read Unknown Mech |
| lut3scn1 | 1 | search | "Search the nav points. Find the Smoke Jaguar Commander": one of six Jaguar Mechs |
| lut6scn1 | 1 | search | "Find the Jaguar Commander": one of five Jaguar Mechs |
| mcc2scn1 | 3 | search | "Find Sho-Sa Varus by inspecting buildings and 'Mechs" |
| mcc4scn1, mcc7scn1 | 10, 10 | search | the briefing names the Rising Sun Hotel and not its place, in a city of buildings |
| med1scn1 | 1 | search | one of six Supply Vehicles carries the explosives |
| wol3scn1 | 10 | search | "Find the Clan Commander", who must not be destroyed: one of five Jaguar Mechs |
| rec2scn1 | 2 to 5 | known | all four DropShips, sent to at Nav Alpha; nothing else there looks like one |
| wou1scn1 | 1 to 3 | known | "Identify the damaged 'Mechs near Nav Alpha": the scene's nav point (its Nav Beta) stands on them, and all three of its Rasalhague Mechs are asked for |
| gra2scn1 | 6 | known | the briefing and the line name the Mech, the Legion's only Catapult |
| gra5scn1 | 1 | known | the liner's hull is the place, and the crates are the one thing in it, beside three Mechs, that can be a target |
| sur1scn1 | 5 | known | Nav Alpha stands 48 m from it, and the line and the readout both name it |

**It can still be finished, and the pilot is told.** An inspection from inside the
range plays the same tone on anything; what tells him is the readout, which for two
seconds says what the thing carries or who flies it. Every search's thing has a
telling word there: Ammunition, Unreported Shipment!, Sho-Sa Varus, SJ Commander,
Jaguar Commander, Commander, Rebel Leader Evers, Tank Leader, and Rebels for the
hotel. Then the green mark stays on it.

**Two pages gave the contents away to anyone who held a target**, scanned or not: a
Clan cockpit's INSP page and its keypad's scratchpad wrote CONTENTS AMMUNITION in
green from the moment a truck was held, at any distance. They now say NOT SCANNED
until the scan, as the Enhanced scratchpad does, and the state that the HUDs draw
from no longer carries the contents before one. A nav point reads NAV POINT and
REACHED there, not CONTENTS and nothing.

Names are as the archive writes them and are not changed: the hotel's readout says
Rising-Sun Hotel once it is held. The simulation, the target keys' order, the lock
and every recording are as they were. The original's HUD never had the mark.

Tests: `identify_marks::` (`mercs-app`, needs the archive) holds the table to the
archive's 24 records, tra3's six trucks to one HUD state before a scan, rec2 to what
it was, and finishes every search by inspecting it; `clan_pages::tests::a_targets_contents_wait_for_its_scan`.
