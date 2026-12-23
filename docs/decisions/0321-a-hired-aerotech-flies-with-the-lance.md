# ADR 0321: A hired aerotech flies with the lance (RULE 149)

- Status: **built, unflown** (2026-12-23), Enhanced's column, single player. `RULE` version 149, one byte. The launch
  record's version 4, written only for a launch he is in. No protocol and no career-save change.
- **Amended the same day by [ADR 0322](0322-the-hired-fighter-answers-craft-and-flies-in-classic.md)** (`RULE` 150):
  Classic has him too, 45 m over the ground; under Enhanced he answers an aircraft or a DropShip that comes after him.
- Related: [hired aerotech pilots](../behavior/hired-aerotechs.md) (the reading),
  [the Command Computer](../behavior/command-computer.md),
  [ADR 0087](0087-the-flying-craft-climb-at-their-rate-circle-while-they-wait-and-fly-their-course.md) (the waiting
  fighters' circle).

## Context

A company may hire one aerotech pilot, pay him and select him, and he never flew. The original flies him, in a Stuka
2 km behind the player, on two keys of his own, but only beside a lance of at most one wingman; with two he is left
out of the launch file without a word. The owner, 23 December 2026: "Build the original's fighter with its faults
fixed, single player first."

## Decision

**As the original has him**: one Stuka for every pilot; formation slot 4, 2 km behind the player; holding fire until
he is sent; `ALT+X` at the player's target and `ALT+C` back; the sounds the archive holds for him; no limit on his
stay. Shot down, he is gone for good and the debrief names him; brought home, he is whole for the next mission at no
cost. His salary joins every settlement he could have flown for.

**Its faults, mended**:

- **He has a place of his own**, in the launch and in the group, so he comes beside no, one, two or three wingmen.
- **He flies on his own attributes**, not the last lance member's.
- **His 45 m is over the ground under him**, not the map's zero. The ground is read ten times a second, round him and
  600 m ahead. He begins an ordinary climb where a cliff ahead asks for one, sinks at ten degrees, and his vertical
  speed changes gradually. A single tower is cleared and not followed. Off the edge of a deck in space he keeps the
  player's level.
- **He is already flying at the start.** The original hangs him where he was placed until his reactor is up.

**Beside the player he circles, 250 m out at full speed.** This is this project's, not the original's: both builds
send a following craft at the player and never slow it, so it reaches him and turns about over his head for as long as
he stands. Measured before the change on `bet1scn1`: within 20 m of the player, at 9 to 25 m a second.

**He leaves the player only when he is sent.** The original's rules let a follower turn on whoever aims at him, and
that took him off after the first Mech that did, back to whoever stood in world slot 1 and not to the player
(`wol2scn1`, from the 61st second on). Under fire he now stays beside the player, the record of the player's group
gives him no work, and when his target is destroyed he comes back by himself. Two of the archive's flying machines
needed a rule of their own: a DropShip that hunts him does not lead him off (`gra2scn1`), and a craft rising beside
him is gone round, never climbed over (`spa2scn1`'s carrier, 475 m tall).

**A building is one target.** Its storeys are pieces of their own in the archive, and the ones over the piece the
player picked would hold his fire from above for as long as he flew round it. They do not count as cover for him.

**How he is ordered**: `ALT+X` and `ALT+C`, both on the Controls page; *Aerotech* in the Command Computer, the list and
the radial, with his two orders and no other; on the touch screen `AERO` among the orders, there only while he flies.
*Command All* does not reach him, as in the original.

**Where he may fly** is the original's rule: a mission that allows three starmates or more, and generated contracts.
The number is the archive's (`SDSC`, `mercs_formats::starmates`). The roster and the briefing say before the launch
whether he comes. A mission that bars him charges no support salary. That number is not applied to the wingmen: the
three-wingmen lance is the owner's decision of 23 September 2026.

**Not in co-op or a net game.** The co-op page says he stays behind, and he costs nothing there.

**A field beside the lance, not a fourth lance entry**: the client and the co-op return look a mate up as
`lance[formation slot - 1]`.

## Known limits

- **He does not answer fire until he is sent.** Four armed minutes on each of the 38 maps, the player walking for two
  of them and never sending him: he is shot down on seven, soonest by `gra2scn1`'s DropShip, 47 seconds in and before
  he reached the player (then `wol1scn1` 90 s, `lut3scn1` 114, `wol4scn1` 118, `mcc1scn1` 140, `lut6scn1` 141,
  `mcc5scn1` 235).
- **He hits little.** He passes over a Mech at 27 m/s and fires as every AI pilot of his skill does: 24 shots in
  three minutes on `bet1scn1`.

## Not taken

- **Each pilot in the fighter his record names.** The archive has all eight models, and all eight configurations are
  the same bytes, so only the look would change. That is a look for the owner to decide: ADR 0322 has it behind a lever.
- **Classic at 45 m over the map's zero.** If the owner wants him in Classic, that height is the original's and is
  wrong on eight maps; the correction is the recommendation there too.

## Checked

Simulated flights on the archive (`mercs-session`'s `hired_aerotech` tests, every other actor's weapons out unless
said); nobody has flown it by hand yet.

| What | Result |
| --- | --- |
| Four minutes behind a player who walks 80 s, turns 40 s and stands 120 s | `bet1scn1`, `wol2scn1`, `gra4scn1`: with him from the 78th to the 89th second, then 200 to 320 m from him every second, over 25 m/s, nothing touched |
| The eight high maps, three minutes each | nothing touched; his height never jumps |
| Every record of the player's group made live in turn, on the 38 maps that let him come, with no and one wingman | 1,362 records: he follows the player through all of them |
| The strike | a Mech 1,600 m off hit from 360 m; a tower's ground floor brought down in four and a half minutes; no target, no strike |
| His target dies, or `ALT+C` | back beside the player by himself, within 260 m |
| Two idle minutes on those 38 maps, with him and without | no record bound to him; none of the player's fails because of him; 36 maps end alike, on `mcc2scn1` and `wol4scn1` enemies turn on him first |
| Hiring to debrief in the client's own build | home, he flies again after a save and a reload; an attempt before a restart settles nothing; an aborted mission keeps him; shot down, he is gone |
| Classic, and every recording from before 149 | without him |

## To put it back

`MERCS_HIRED_FIGHTER=off` in Enhanced; `MERCS_HIRED_FIGHTER=flown` turns him on in Classic. Either makes a flight
Custom.
