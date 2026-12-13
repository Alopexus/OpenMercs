# ADR 0095: lut4's ravine group wakes on sight; wol1's defenders engage the rescue helicopter

- Status: **Built**, 2026-10-24, wave 5's stage 12, R16; unflown. The
  number is a placeholder until integration, and so is **`RULE` version
  67** (two bytes after R15's 66, D10's 65 before it). Both presets: two
  departures, each with a lever.
- The owner (stage 11's answers, design review notes,
  "2026-10-23, night"), Q15's note: "The powered down mechs in front of the
  player in the ravine (two hellbringers and a timberwolf) remain shutdown
  even when the player is very close to them. A failed recovery? They
  should probably be powered up and engaging the player long before they
  can be attacked by the player I should think." In the session: "Yes, I'm
  quite sure that they should. a further look at recovery for something
  that we might have missed should clarify that I suspect." Q13's aside:
  "the hostile clan mechs on wol1scn1 should probably engage the friendly
  helicopter as it's approaching each of their platforms, assuming that
  they haven't already engaged the player's lance." In the session: "I
  think that they should, but only if they're not already engaging the
  player, and at a sensible engagement distance to keep it reasonable for
  the player to defend the helicopter as the mission is authored", and,
  Classic too: "It probably should, yes. ... That may also be a missed rule
  that we should have recovered as well, so if you'd like to check for that
  as well, you're welcome to do so."
- Builds on [the AI transition rules](../behavior/ai-transition-rules.md)
  (*What wakes a powered-down group*, new with this ADR) and
  [AI targeting and navigation](../behavior/ai-targeting-and-navigation.md)
  (*A static object is a target only by order*, new).

## lut4: what holds the ravine group, in both builds

lut4scn1's group 1 (`lut4ens1`: a Timber Wolf, the group's anchor, and two
Hellbringers; each `GPS` range slot 400, so 400 m) stands powered down in
the ravine 600 m west of the player's start, beside group 4's three
Elementals. Its table (identical in both builds' archives):

| record | kind | depends on | deadline | what |
| ---: | --- | --- | ---: | --- |
| 0 | `0x10` bootstrap | — | — | parks the group (state 11) |
| 1 | `0x2` destroy `userstar` | record 2 complete | — | the attack on the player |
| 2 | `0x800` | record 0 complete | 100 s | the hold |

Group 4's hold, by contrast, is `0x400` with a 5-second deadline, and groups
2 and 3 (`lut4ens2`, `lut4ens3`, a kilometre south and north) hold `0x800`
until the player destroys `lut4ens1` and `lut4ens2` respectively.

Both builds give the two hold kinds different states (16-bit
`0x1000BAFE`-`0x1000BB2D`, 8-bit `0x10007FC1`-`0x10007FF2`): `0x400`
*shutdown* (10), `0x800` *dead* (11). Both go dormant with the reactor down
and both are timers that succeed on their deadline alone. The difference is
the one rule each carries in `DEFLT` (byte-identical in both archives):
state 10's is a reactive-nearest sighting of a hostile actor inside the
actor's own `-1` range, forwarded to the leader, who sends one actor after
it; state 11's is the always-false condition. So **in both builds lut4's
ravine group wakes only at 100 seconds, or when something attacking it
sets off the reactive acquisition** (16-bit `0x10008A55`, 8-bit
`0x100057D0`; the player counts as attacking it when a shot of his strikes
it, `0x10011638` into `0x1000B392`). No wake was missed: this project does
exactly that. His flight (`wave5-stage11-e-lut4scn1-20261023-213012`,
replayed traced at `wave5-stage11.exe`, every one of its 77 checkpoints
matching) ended at 78 s, 22 s short of the record, beside the Timber Wolf
after the ravine's three Elementals had come for him (woken at 6 s, killed
at 40, 47 and 52 s); the group never woke and he never shot it. The census
(215 holds in both archives, identical; 169 `0x400`, 46 `0x800`) shows the
`0x800` hold as the authors' tool for a group that waits for its trigger.

## wol1: who may engage the helicopter, in both builds

wol1scn1's rescue helicopter (`WOL1ARE5` #1, "Helicopter", 500 hit points,
flown by a path task at 60 m and 7 m/s) lands on the three hills the Clan
holds: Nav Alpha at about 110 s, Nav Beta at 220 s, Nav Gamma at 290 s;
its charges are the scripted nukes of groups 5 and 6 at 140 and 285 s,
which destroy both DropShips (the player's records 13 and 14) and every
Mech standing by them. Each hill's group stands powered down under a
`0x400` hold beside its nav point: group 1 (a Nova and a Kit Fox, 400 m)
at Alpha, group 2 (a Summoner and a Timber Wolf, 500 m) at Beta, group 3
(a Warhawk, 500 m) 400 m from Gamma. The table names the helicopter in one
AI order: **group 1's record 1, "destroy `wol1are5`"**, released when the
player's hidden record 5 (within 500 m of the group's start) completes,
which the work assignment (`0x1000C4C4`) gives to an idle or following
actor as a `target` order on the helicopter's handle. Groups 2 and 3 are
ordered at the player only (on his records 6 and 7). Nothing else sends a
Mech at a static object: every search an actor makes on its own walks
actors (the sighting's selector `0x4201`; the reactive acquisition's
attacker scan, 16-bit `0x1000A058`, 8-bit `0x10006BE0`). **So in both builds
only Nav Alpha's pair is ever sent at the helicopter, and only once the
player has come within 500 m of them** (when it is usually already
fighting him, its sighting being 400 m). This project reproduces it: the
order reaches the Kit Fox and it attacks the helicopter from 350 m. In
his three wol1 flights (replayed traced, every checkpoint matching: 159,
101 and 88) the order was released only in `-205241`, at 38 s, and he had
both of the pair dead by 51 s.

## Decision

1. **lut4's ravine group wakes on sight** (`mercs_sim::held_wake`,
   `HeldWake::Sighted` in both columns): its record 2 is held as a `0x400`
   hold, the kind the authors give 169 of the archive's 215 holds. The same
   100-second deadline releases it to the same order; in front of that,
   the authors' own sighting at each actor's own range, **400 m**: the
   first hostile inside it is forwarded to the Timber Wolf, who sends the
   group after him one actor a tick, each taking the ordinary six to eight
   seconds to start. R16 changed only this hold; R16r adds lut4's groups 2
   and 3 and lut2's and lut5's timed holds (decision 4). Every other
   `0x800` hold stays as authored.
2. **wol1's defenders sight the helicopter as they sight a Mech**
   (`mercs_sim::craft_defence`, `CraftDefence::Engaged` in both columns):
   each live actor of groups 1, 2 and 3 that is in neither `target` nor
   `attack` (so not one already engaging the player or his lance) and has
   the helicopter inside its own sighting range (its `-1` range while held,
   its `-2` range otherwise: **400 m for Alpha's pair, 500 m for Beta's and
   Gamma's**) forwards it to its leader, as the forwarding gate does; the
   leader sends one actor after it, saving what it was doing
   (`0x1000C0C2`'s answer to a sighting). An actor so sent lets the
   helicopter go, back to what it saved, once it is farther than that
   range: it does not chase it to the next hill. An actor the player then
   attacks turns on him (the reactive acquisition, unchanged), and resumes
   the helicopter when he is gone. Group 1's own order is untouched.
   R16r makes the helicopter the lowest priority (decision 5).
3. **Both presets**, as the owner asked; `MERCS_HELD_WAKE=authored` and
   `MERCS_CRAFT_DEFENCE=authored` give both builds' rules (a flight reads
   Custom), and every recording made before version 67 replays under them.

## Measured

(`held_wake::*` in mercs-app's archive suite and
`combat_tests::lut4s_ravine_group_and_wol1s_helicopter_in_both_presets` in
the client's, both builds' rules and the new ones, the player kept whole.
R16's figures, before R16r's priority: its own are in the next section.)

**lut4**, the player walking at 25 m/s from his start straight at the
Timber Wolf and stopping 50 m from it (16,000 ticks, 88 s):

| | woke | running | the player then |
| --- | --- | --- | --- |
| both builds' hold | none of the three, beside him for a minute | — | — |
| sighted | ticks 1,380-1,382 (7.6 s), the Timber Wolf with him at 400 m, the two Hellbringers sent by it | 2,691-2,823 (7.2-8.0 s later) | 216-242 m off |

Standing at his start (593-607 m off, outside every range), both rules wake
all three at tick 18,282 (101 s) on their record, running about 8 s later.

**wol1**, 60,000 ticks (331 s), the player standing at his start or
defending each hill in turn (walking at 25 m/s, each defender destroyed
ten seconds after it comes within 300 m of him):

| | the helicopter | the DropShip records 13 and 14 |
| --- | --- | --- |
| both builds', standing | untouched (500 of 500) | both succeeded by the charges (the nukes at 140 and 285 s) |
| both builds', defended | untouched | both succeeded |
| engaged, standing | Alpha's pair sights it at 400 m at 29 s, running at 35-37 s, firing at 37 s; **destroyed at 58 s** (tick 10,501), on its way in | both still active |
| engaged, defended | untouched (he reaches Alpha's pair first; they turn on him) | both succeeded |
| engaged, he sets out 15 s late | 432 of 500 | both succeeded |
| engaged, 30 s late | 112 of 500 | both succeeded |
| engaged, 45, 60 or 90 s late | destroyed at 58 s | both still active |

**His flights.** As recorded (version 64) they replay at the head to every
checkpoint (lut4 77, wol1 159, 101 and 88). Brought to version 67 (the
version word and the two bytes, nothing else): lut4's departs at 1 s,
where the held group's state 10 handler writes its throttle under the dead
reactor that state 11's did not, and the ravine group wakes at 66 s with
him 400 m off, about ten seconds before he dropped among them; wol1's `-205241`
still matches all 159 (he was inside Alpha's pair's 400 m before the
helicopter, and the table's order had the Kit Fox); `-205531` and `-205724`
depart at 29 s, when Alpha's pair sights the helicopter with him 700 to
800 m off.

So under the departure the player has about half a minute from his start
to draw Nav Alpha's pair before the helicopter reaches their 400 m, and
Beta's and Gamma's in the minutes after; the helicopter's own course and
the charges are as authored. Every other held actor in the archive wakes
exactly as before (the hold census, 283 held actors in 59 scenes, the
player standing: identical record for record but lut4's group 1, now
`0x400` and still woken at 101 s, and wol1's group 1, now woken at 29 s by
the helicopter).

## R16r: more holds on sight, and the helicopter the lowest priority

The owner, on R16's questions: "1. 400 m should be good. 2. Yes. 3. I
think that will be fine as long as the hostile mech's don't decide to
switch target back to the helicopter while they're already engaging the
player one one of their lance members. the helicopter should be a low
priority target to the enemy mechs compared to the player and their
lance." Both are values of RULE 67's two bytes as they stood: no new byte,
no new value.

4. **lut4's two other dormant groups and lut2's and lut5's timed holds
   wake on sight** (`HOLDS`, nine records, each its group's record 2,
   authored `0x800`): lut4's group 2 (a Storm Crow and a Mad Dog, 500 m),
   released in both builds only when the player has destroyed the ravine
   group (his record 1), and group 3 (a Warhawk, 500 m, and two
   Cauldron-Borns, 400 m), released when he has destroyed group 2 (record
   2); lut2's and lut5's groups 3, 4 and 5 (lut2 a Storm Crow and a Timber
   Wolf, lut5 a Storm Crow; a Linebacker; a Warhawk; each 500 m),
   released by their 90, 160 and 210 seconds.
5. **The helicopter is the lowest priority.** A defender sights it only
   while no hostile actor (the player or one of his lance) is inside the
   same range, by its own sighting's search (`DEFLT`'s reactive-nearest of
   selector `0x4201` at its `-1` range held, `-2` otherwise); otherwise
   the hostile is left to that sighting. One on the helicopter, sent by a
   sighting or by group 1's own order, turns at once on the nearest
   hostile actor inside that range, entering `target` on it as the
   reactive acquisition does on an attacker: one a sighting sent keeps
   what it saved, so it goes back to its post when that fight ends; one
   the order sent saves the order, so it goes back to the helicopter. A
   defender engaging the player or his lance still never sights it, and
   the leader's dispatch never sends one.

**Measured** (mercs-app's `held_wake::every_named_hold_wakes_on_sight_walked_and_stood`
and `wol1s_helicopter_is_the_lowest_priority`; the client's
`the_named_holds_and_wol1s_lowest_priority_helicopter_in_both_presets`,
Classic and Enhanced alike). The holds, the player walking at 25 m/s from
his start straight at the group's first actor, or standing (40,000 ticks):

| hold | its start | as authored, walked | sighted, walked | stood, both rules |
| --- | ---: | --- | --- | --- |
| lut4 group 1 (ravine) | 593 m | tick 18,282 (101 s), he beside it | tick 1,380 (7.6 s), at its 400 m | tick 18,282 |
| lut4 group 2 | 924 m | never (he never destroys group 1) | tick 3,032 (16.8 s), one at 500 m, the other dispatched from 599 m | never |
| lut4 group 3 | 1,028 m | never | tick 3,775 (20.9 s), at 407 m | never |
| lut2 groups 3, 4, 5 | 1,190-1,341 m | never: he leaves the mission area at 21 s, 649-800 m off, which ends it | the same | ticks 16,472 (91 s), 29,142 (161 s); group 5's 210 s after the mission's own end at 200 s |
| lut5 groups 3, 4, 5 | 1,041-1,111 m | never: he leaves the area at 25 s, 401-470 m off | the same: not sighted in the 2-5 s he was inside 500 m (not explained) | ticks 16,472 (91 s), 29,142 (161 s); group 5's 210 s after the mission's own end at 192 s |

So lut4's two later waves come for a player who walks at them, where both
builds hold them until he has destroyed the wave before; lut2's and
lut5's timed waves stand at the edge of the area the player may fly in,
and the change there is all but inert.

wol1, 60,000 ticks; before is R16's rule (rebased, unchanged):

| | before | R16r |
| --- | --- | --- |
| a lancemate held 250 m from Alpha's pair (inside both of their 500 m), the player standing | the same (an engaged defender was already left alone) | both pair on the lancemate from tick 3; the helicopter passes within 13 m and 123 m of them (Classic 4 m and 7 m, Enhanced 1 m and 4 m) while they engage it; neither turns to it before both are destroyed, at 147 s |
| the player stands until a defender is on the helicopter, then walks at it | the Kit Fox, on it from tick 5,240, has him inside its 500 m at tick 6,786 and stays on the helicopter until tick 10,466 | it turns on him on tick 6,786, the tick he comes inside its range; the Nova at tick 6,105, as he comes inside its; none turns back |
| engaged, he stands at his start | the helicopter destroyed at 58 s (tick 10,501), on its way in; both DropShip records left active | Alpha's pair, closing on the helicopter, come inside 500 m of him and turn on him (46 s, 68 s); it lives past Nav Alpha (first hit at 38.5 s), and Beta's Timber Wolf destroys it at 160 s (tick 29,009; Classic 29,600, Enhanced 29,581): Alpha's DropShip record succeeds, Beta's is left active |
| engaged, he defends each hill | lives, both records | lives, both records |
| engaged, he sets out 15 s late | 432 of 500 | 500 of 500 |
| 30 s late | 112 of 500 | 490 of 500 |
| 45 s late | lost at 58 s | 186 of 500, both records |
| 60 s, 90 s late | lost at 58 s | 170 of 500, both records |

## Consequences

- His lut4 and wol1 recordings, the standard run's and every recording
  made before version 67 replay as flown: both rules decode as both
  builds'. The soak and mission_fight assemble without the client's scene
  corrections and do not move.
- lut4 is harder at its start: the ravine group comes at a player who
  heads west within about 10 s of his start, beside group 4's Elementals,
  where both builds gave him 100 s.
- wol1 asks the player to defend: a pilot who stays at his start loses the
  helicopter (R16: before it lands at Nav Alpha; with R16r's priority,
  Alpha's pair turn on him as they close and it is lost at Nav Beta, at
  160 s, Alpha's charge done), and with it a charge that destroys a
  DropShip; he must then destroy that one himself.
- lut4's three waves come for a player who walks at them; lut2's and
  lut5's timed waves, at the area's edge, are all but unchanged.
- **Found, not built**: the player's attack publication in both builds is
  his shot's hit (`0x10011638`) and his contact (`0x100084CE`), where this
  project stands in with the nearest hostile inside his `±10°` aim on a
  firing tick (`ai-transition-rules.md`, *Stand-ins*).
