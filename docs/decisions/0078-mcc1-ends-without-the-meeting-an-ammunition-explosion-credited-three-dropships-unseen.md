# ADR 0078: mcc1 ends without the optional meeting; an ammunition explosion's kill is the shooter's; three more DropShips are unseen until they move

- Status: **Built**, 2026-10-21, wave 5's G12; unflown. The number is a
  placeholder until integration, as is `RULE` version 52 (W15 may take 53
  beside it). **Every decision applies in both presets**, the owner's
  answers to stage 9 (earlier test records, recorded in
  design review notes, "2026-10-21, night"): his note on mcc1 under
  Q19, with "So classic needs the fix too." in the session; Q7, "Yes."; Q25,
  "Yes, both presets."
- Amends [ADR 0069](0069-a-wreck-s-blast-to-its-killer-a-wall-s-kill-to-the-last-to-damage-it.md)
  (D8 found the ammunition explosion's owner and left it a question) and
  [ADR 0070](0070-spa2s-fighters-as-aircraft-and-buz1s-dropship-unseen-until-it-moves.md)
  section 2 (buz1's DropShip, the table the three join).
- Amended by [ADR 0084](0084-a-record-that-bound-nothing-is-answered-spa3-and-bet3-end.md)
  (stage 11's G13, a placeholder): a second cause of a mission that never
  ends, a record that bound nothing (spa3scn1, bet3scn1), and
  `MERCS_MISSION_TRACE` also names each computer line and each AI actor
  that wakes.

## 1. mcc1 ends when both primaries are done, the optional meeting made or not (a correction, both presets, `RULE` 52)

### Context

The owner's note on stage 9 (Q19): "I just discovered a bug on mcc1scn1. If
you don't complete the optional objective of meeting with the rebel mech at
nav alpha and then proceed to complete the mission, it isn't ending upon
completion of both primary objectives." His flight is
`scratch-owner-review/wave5-stage9-e-mcc1scn1-20261021-211955`.

### Measured

**His flight, replayed with no window and traced** (`MERCS_MISSION_TRACE`,
a new runlog lever: the player's star's table on the first step, then every
mandatory record not yet succeeded with its target's distance from the
group's anchor, on each change and every 10 s; all 273 checkpoints match).
The player's star is group 0, 22 records. Mandatory: the bootstrap (0);
"Rendezvous with Rebel Mech at Nav Beta" (5, a reach of marker 11 at
(-86,500, 0, 5,800), radius 10,000, **hidden**, active from the start);
"See Rebel Command safely to Nav Delta" (10, protect `mcc1tan1`, hidden
until record 7 shows it); "Defend Base at Nav-Gamma" (11, protect three
statics, hidden); "Escape to Nav Delta" (15, a reach of marker 13, hidden
until record 12 shows it). Optional and shown: "Rendezvous with Rebel Mech
at Nav Alpha" (4, a reach of marker 10 at (-137,900, 0, 80,200), radius
10,000). Records 1 and 2 (`0x40000`, visibility toggles) swap records 4 and
5 into and out of view once any of 3 (a hidden reach of `mcc1gou1`, marker
14 at Nav Alpha, radius 70,000), 4 or 5 completes; record 6 shows "Defend
Base" once 5 completes; group 2 (the rebel Mech) starts on 5's success.

He went south past Nav Gamma, destroyed both enemy Mechs (records 8 and 9,
19,134 and 20,734), which showed 10 and 15 and granted 11 (control 13,
20,735); the tank reached Nav Delta and 10 succeeded at 31,469 (group 3's
control 4), and 15 at 31,470 with him there. From then to the end of his
flight (48,870) **record 5 alone held the end**, active and hidden; he came
no nearer than 71,345 units (713 m) to its marker, against its 100 m
radius, and was never shown it (record 3, 4 or 5 never completed).

**A run that makes the meeting** (`mcc1_ending`, the archive test: a script
that sets the player on each place he must reach and destroys the two enemy
Mechs; 60,000 ticks). Without the meeting, under the table as authored, the
primaries succeed at 11,062 and 11,101 and the mission runs on to the end,
record 5 holding it; with the meeting (Nav Alpha at tick 1, Nav Beta at 61)
the star succeeds at 11,041 as the second primary does. Repaired, without
the meeting it succeeds at 11,101, as the second primary does; with it, at
11,041, unchanged.

**His flight after the repair** (the same replay, its ruleset brought to
version 52 with the repair's byte set): the star succeeds at 31,470, as
"Escape to Nav Delta" does, and the mission is over two seconds later
(the trace's 32,580 line reads "the mission over"); with the byte clear it
runs on as flown. All 273 checkpoints match both ways and as recorded: the
checkpoints fold no mission state, and the repair moves none of the fight.

### Read in both builds

(16-bit `mercsw.dll`, the unpacked 8-bit `MERCSW.DLL`; Python and capstone,
nothing committed.)

- **The aggregation.** The group loop (16-bit `0x100421E6`, 8-bit
  `0x1002EA40`) evaluates every record, then, for a group still running,
  walks its records: a record whose mandatory word `+0x75` is set and whose
  status is not 5 clears the success flag (16-bit `0x100422A9`-`0x10042333`,
  8-bit `0x1002FB4C`-`0x1002FB7A`); 6 or 8 sets the failure flag. Success
  writes status 2 (16-bit `0x1004234E`, 8-bit `0x1002FBCB`). The 16-bit
  build also succeeds a group when `[0x100AD398]` is set, which only a
  typed cheat writes (`0x10025EDD`, in the cheat parser `0x10025CE4`).
- **The word.** The materialiser (16-bit `0x1003FCA0`, 8-bit `0x1002DE20`)
  writes `+0x75` as the serialized requirement byte (`MTBL` record `+0x2F`)
  `== 'M'` (16-bit `0x1003FF49`, 8-bit `0x1002E108`), and the visibility
  byte `+0x74` apart from it as `+0x2A == 'V'` (16-bit `0x1003FF13`, 8-bit
  `0x1002E0F5`). Nothing else writes `+0x75` in a single-player game (the
  8-bit build's `0x1001748F` is the network replication handler); its other
  readers are the group-discovery arm (8-bit `0x1002F5DC`) and the result
  writer (16-bit `0x10042626`, 8-bit `0x1002FD5B`).
- **The end.** Both latch the end on the pass the player's group is no
  longer running (16-bit `0x100423EE`, 8-bit `0x1002FBE5`, the group
  against the player's), and on nothing about any other group.

So both builds hold mcc1 on Nav Beta exactly as this project did: the fault
is the table's (an authored mandatory record shown only through an optional
one), and both originals never end the owner's flight either. **A
correction, in both presets**, his rule for these bugs.

### Decision

`mercs_sim::objective_repairs`: `ObjectiveRepairs::Corrected` takes each
record `REPAIRS` names as optional, after assembly (the client's
`build_mission`, which a replay goes through too). `REPAIRS` names mcc1's
group 0 record 5 alone, checked by its kind (a reach) and its requirement
(mandatory) before it applies. Everything else about the record is the
table's: when it starts, what it asks, its visibility, the records that wait
on it (6, group 2's three), its announcement. `Rules::objective_repairs`,
**`RULE` version 52** (a placeholder), one byte, `Corrected` in both
columns; a career saved before takes the column and keeps its preset; a
recording made before replays with the tables as authored (his flight
replays as flown: the mission never ends). `MERCS_OBJECTIVE_REPAIRS=authored`
is the control (`corrected` the other way).

### The census

`mcc1_ending::the_optional_objectives_census`, every mission scene's
player's star: **64 scenes** show an optional objective; the repair changes
mcc1's record 5 and nothing else. Every mandatory record that starts hidden
is listed with what shows it. Four others are shown only through an
optional record: `sig3scn1`'s and `sig4scn1`'s "New Dust-Off: Nav Beta"
(record 5, shown when the hidden reach of `sig3gou8`/`sig4gou8` completes,
after which "Dust-Off at Nav Alpha" is hidden: the extraction moved, which a
pilot must reach), `spa1scn1`'s "Defend Engines" (11, a protect that
completes by its controls) and `spa2scn1`'s "Destroy Boarding Harpoons"
(2). They were asked of the owner, who answered "We should repair the
objective issues present in sig3, sig4, spa1 and spa2 as well." **Flown
first, none of the four holds an end the pilot is not shown, and none is
repaired** (the follow-up below; a question back to him). The 40 `mis` scenes'
"Dustoff Site: Nav Omega" is shown by a mandatory record. Fourteen scenes
hold mandatory records that nothing ever shows (destroys, protects, reaches,
buz1's timed order, lut5's leave-area order), none shown through an
optional record; the two read closely are each the hidden part of an
objective the pilot is shown (lut1's three nav points under "Search the Nav
Points" and its five Clan Mechs under "Destroy all Clan Mechs"; bet4's Nav
Alpha beside "Escort the rescue chopper to Nav Alpha").

### The follow-up: sig3, sig4, spa1 and spa2 flown before any repair

The census's test of the shape (a mandatory record shown only through an
optional one) counts a revealer as optional when it is an optional *timer*
or a record another group's control grants, and both of those complete in
every flight. So each of the four was flown by a script first
(`objective_endings`, a pilot who stands on the targets he is shown, in
order, once each is active, and destroys the actors a named record binds;
his sections kept whole):

- **sig3scn1.** "New Dust-Off: Nav Beta" (record 5) is shown by records 3
  and 4 when `sig3gou8` (record 11) completes, and `sig3gou8` is a marker at
  (400,000, 400,000, -400,000) no pilot reaches: its only route is the
  pirate DropShip's group's control (group 2 record 6), which grants it when
  the DropShip has waited 20 s at Nav A (the DropShip leaves at 140 s and
  arrives at 111,418 ticks). A pilot at Nav Alpha then sees Alpha hidden and
  Beta shown (115,117); Beta counts once its guard `sig3ens4` (record 6,
  220 m from it) is destroyed; the mission ends as the DropShip reaches Nav
  B (167,683, control 9 granting "Defend Pirate Drop-Ship"). With
  `sig3ens2` destroyed before the DropShip reaches Nav A, its group's
  control 4 sets the player's star succeeded there instead (111,418). A
  pilot who never goes to Beta does not end it: the extraction is required.
- **sig4scn1.** The same table with Beta active from the hidden reach at
  Alpha; flown as shown it ended when the DropShip reached Nav A with
  `sig4ens2` dead (111,418), and otherwise Beta is shown as on sig3.
- **spa1scn1.** "Defend Engines" is shown at 251 s by an optional timer
  (record 10, 250 s; tick 45,431 in every flight) and granted, with "Defend
  Command Center", by records 2 and 13 when all four enemy groups die (both
  at 402 when the script destroys them): it never holds the end beyond the
  shown objective. Idle, the engines fall at 55,630, after it is shown, and
  the mission fails, as authored.
- **spa2scn1.** "Destroy Boarding Harpoons" (300 s from the start) is shown
  at 41 s by an optional timer (record 9, 40 s; tick 7,422); idle, it times
  out at 54,481 and the mission fails, as authored.

So none of the four is mcc1's fault (an end held by an objective the pilot
is never shown). Taking the record as optional would change nothing on
sig3 and sig4 (control 9 still needs Beta succeeded) and would remove the
authors' requirement on spa1 (losing the engines would no longer fail it)
and spa2 (the harpoons' five minutes). The repair stays mcc1's alone; the
owner is asked whether he saw something these flights did not.
`objective_endings::the_four_show_what_holds_their_end_and_end_when_it_is_done`
holds the four flows.

## 2. An ammunition explosion's blast is the blow's that set it off (a recovery, both presets, no `RULE` byte)

### Context

D8's find, put to the owner as Q7 of stage 9 (a Mech's ammunition explosion
kills a neighbour; both originals credit whoever made the hit, this project
nobody): "Yes."

### Read in both builds

- **16-bit.** The critical handler `0x10036AA9` takes the attacker as its
  first argument; its ammunition arm pushes `[ebp+8]` at `0x10036FD4`, then
  `push 7` and the effect spawner `0x10011E0B`, whose first argument is the
  owner the pool entry keeps (`+0x28`) and the splash sweep hands the
  dispatcher as the attacker (D8's chain, ADR 0069 section 1).
- **8-bit.** The handler is `0x10027D60` (`sub esp, 0x14` and four register
  pushes; its body's frame puts the first argument at `[esp+0x28]`). At
  `0x1002818F`, six pushes over that frame, `mov edx, [esp+0x40]` is that
  first argument, pushed before `push 7` into the spawner `0x1000C680`. The
  overflow's recursive call (`0x10028241`) hands on `[esp+0x30]` with one
  push on the stack: the same argument, as the 16-bit `0x1003713B` hands on
  `[ebp+8]`.
- **The heat override's cook-off** calls the handler with its own first
  argument (16-bit `0x10035A4B`), the Mech's own index (D8's table).

### Decision

`mercs_sim::kill_credit::AmmunitionCredit::Attacker` (both presets):
`ammunition_explosion` spawns effect 7 owned by the critical's attacker,
else the Mech's own handle (this project's override band carries none; both
builds pass the Mech's own there). `AmmunitionCredit::Victim`, this
project's rule before, is the control under `MERCS_AMMUNITION_CREDIT=victim`.
**No `RULE` byte**: the owner moves no state a recording replays (the
effects sweep never excluded the owner and follows the struck anchor, not
the owner), which the census holds to the tick.

### The census

`kill_credit::the_ammunition_credit_census_over_the_corpus`: D8's harness,
every mission scene flown twice in lockstep (`Victim` before, `Attacker`
after; D8's rules in both), the state hash asserted equal every tick.
At 60,000 ticks with `mission_fight`'s pilot (0.6 throttle, firing his first
weapon): 108 scenes, **99 ammunition explosions, 141 deaths, none credited
differently** (no blast of a bin going up killed anything in these fights);
the fights equal to the tick. At full throttle: 98 explosions, 144 deaths,
none credited differently. So no corpus fight shows the change; it reaches
a death only where a bin's blast is what kills a neighbour. The rule is held by
`mission_runtime::tests::an_ammunition_explosion_is_owned_by_the_blow_that_set_it_off`
(the blast owned by the critical's attacker; by the Mech itself with no
attacker, and under `Victim`). D8's own census at 20,000 ticks reads as D8
recorded it (71 deaths, one credited differently, a wreck's blast).

## 3. big1's, mcc4's and mcc7's DropShips are unseen until they move (a departure, drawing only, both presets)

### Context

G11's census of every path task holding its object before it moves listed
three more DropShips held in the air; the owner's Q25 of stage 9: "Yes, both
presets."

### Decision

`mercs_app::held_craft::HELD` gains `BIG1ARE2` #1 (`dship1`) and `MCC4ARE4`
#1 (`ds`, the one resource mcc4scn1 and mcc7scn1 share); the client's
`held_craft::hides` reads the table and nothing else, so each craft's faces
(original and remade) and the target view's picture of it are left out until
its pose first leaves point 0. Neither build hides them (G11's read of the
path task's tick, ADR 0070 section 2). Drawing only: colliders, support,
path and simulation untouched, so no `RULE`. `MERCS_HELD_CRAFT=drawn` draws
all four from the start.

### Measured

`held_dropships` (the archive test, the player at his spawn): one held
craft per scene; `BIG1ARE2` #1 holds 30,940 ticks of its path and first
moves at tick 30,942; `MCC4ARE4` #1 holds 72,800 and first moves at 72,802
on both mcc4scn1 and mcc7scn1. Each one's static contact carries flags 0,
and the player's target keys (`ACTORS_AND_STATICS`) take it on no tick,
held or moving: nothing but the drawing changes.

**Frame sequences** (`--probe shading-review` clips from a fixed camera,
the player at his spawn, 60 frames 40 ticks apart, the base
`wave5-stage9.exe` against the head, in the environments of his stage 9
mcc4 flight for Enhanced and his Classic spa3 flight for Classic): big1's
from tick 30,040, the head differs from the base on frames 0-22 (to
30,920, the craft) and is identical from frame 23 (30,960) on, both
presets; mcc4's and mcc7's from 71,640, the head differs on frames 0-29
(to 72,800) under Classic and 0-30 under Enhanced, identical after. Frame
30 (72,840) under Enhanced draws the craft but not yet its shadow on the
ground, which is back from the next frame: the shadow lags the craft by a
frame as it appears (found here, not changed). `MERCS_HELD_CRAFT=drawn`
renders RGB-identical to the base on every frame of the three. The craft is
drawn where its path task's pose puts it (mcc4's at about (-91,000, 6,300,
-82,100) in the runtime frame); its static contact stands elsewhere, at
twice that (-182,000, 12,600, -164,200), which nothing reads (flags 0, no
target key, no radar), found here and left as it is.

## Consequences

- mcc1 ends for a pilot who skips the meeting; the meeting still plays out
  when it is made, and the end is unchanged then.
- A neighbour killed by a bin going up is the shooter's kill: his tally,
  his pilot's record, his salvage; the pay is unchanged (its kill bonus
  counts every enemy death).
- Three craft appear only as they move off.
- The places `RULE` 52 touches, for its renumbering at the pick, are in the
  G12 report's handoff.
