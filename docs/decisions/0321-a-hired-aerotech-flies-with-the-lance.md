# ADR 0321: A hired aerotech flies with the lance (RULE 149)

- Status: **built, unflown** (2026-12-23), Enhanced's column, single player. `RULE` version 149, one byte. The launch
  record's version 4, written only for a launch he is in. No protocol and no career-save change.
- **Open for the owner: Classic too?** The original has him. Classic keeps flying without him; it is one value in its
  column, and his height would then be a choice of its own (below).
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

**Where he may fly** is the original's rule: a mission that allows three starmates or more, and generated contracts.
The number is the archive's (`SDSC`, `mercs_formats::starmates`). The roster and the briefing say before the launch
whether he comes. A mission that bars him charges no support salary. That number is not applied to the wingmen: the
three-wingmen lance is the owner's decision of 23 September 2026.

**Not in co-op or a net game.** The co-op page says he stays behind, and he costs nothing there.

**A field beside the lance, not a fourth lance entry**: the client and the co-op return look a mate up as
`lance[formation slot - 1]`.

## Not taken

- **Each pilot in the fighter his record names.** The archive has all eight models, and all eight configurations are
  the same bytes, so only the look would change. That is a look for the owner to decide.
- **Classic at 45 m over the map's zero.** If the owner wants him in Classic, that height is the original's and is
  wrong on eight maps; the correction is the recommendation there too.

## Checked

CHECKED

## To put it back

`MERCS_HIRED_FIGHTER=off` in Enhanced; `MERCS_HIRED_FIGHTER=flown` turns him on in Classic. Either makes a flight
Custom.
