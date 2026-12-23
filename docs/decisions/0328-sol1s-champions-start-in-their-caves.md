# ADR 0328: sol1's champions start in their caves (RULE 154)

Status: built, unflown (2026-12-23). `RULE` version 154, **both columns**: one byte appended after 153's,
`Rules::arena_starts`, 0 `Titanium`, 1 `Dos`. A correction of the original's data from the original's other
releases.

## The report

A player: "In the first Solaris mission the enemy mechs are not currently spawning in their respective 'cave'
starting locations as they should. This may be a change that was made in Titanium, but I think we should match the
original DOS game's placement of these mechs at the start of the mission."

## The three archives

`SOL1CAM1` flies `sol1scn1`, an arena with a cave on each of its four sides. The player and three champions (a
Bombardier, a Victor and an Awesome, each a group of one) start at four markers:

| marker (`NAVP`, x, y, z) | Titanium 16-bit | Titanium 8-bit | DOS v1.05 |
| --- | --- | --- | --- |
| `SOL1ST01`, the player | 27000, 2700, 0 | the same | the same |
| `SOL1ST11`, the Bombardier | **0, 0, 0** | -27000, 2700, 0 | -27000, 2700, 0 |
| `SOL1ST21`, the Victor | **20, 0, 20** | 0, 2700, 27000 | 0, 2700, 27000 |
| `SOL1ST31`, the Awesome | **-20, 0, -20** | 0, 2700, -27000 | 0, 2700, -27000 |

The headings and every other resource of the scene are the same in the three. So the report is the 16-bit release's
own behaviour: its three champions start inside one another in the middle of the arena, 270 m from the player.

## The decision

Under `Dos` the three markers stand where the DOS release and the 8-bit Titanium have them
(`mercs_sim::arena_starts::MOVED`), each keeping its own heading. The assembly sets the marker's position as it reads
it, so everything that reads the marker agrees. Each marker is read by one order alone, its group's start.

The 16-bit archive changed start markers in nine other missions too (`bet1`, `bet2`, `gra1`, `gra2`, `gra4`, `iva3`,
`lut4`, `mcc4`, `mou1`). They stay as they are: decided. The raised ones are already set on the ground
([ADR 0067](0067-spawns-set-on-their-ground.md)).

A save that predates 154 takes its column's, the caves. A recording that predates it replays as flown.

## Measured

`crates/mercs-session/tests/arena_starts.rs`, the mission flown headless as a launch builds it, the player whole and
standing in his cave:

| | before (`Titanium`) | after (`Dos`) |
| --- | --- | --- |
| each champion's distance from the middle | 0 m | 270 m, as the player's |
| height once on the floor | 0.0 m | 25.2 m, the player's own |
| under 200 m from the middle, Bombardier / Victor / Awesome | at the start | 14 / 22 / 48 s (Classic), 19 / 19 / 79 s (Enhanced) |
| the Bombardier destroyed | 60 s (Classic), 40 s (Enhanced) | 100 s, 90 s |

The Bombardier and the Victor come for the player through the middle and along the rim; all three reach him and
fight, in five minutes, in both presets. **None of the three headings faces out of its cave**, in any archive: the
Bombardier and the Awesome face a side wall and the Victor its back wall. They turn by themselves, so the DOS headings
stand. The Awesome is the slow one: under Enhanced it spends its first minute turning about inside its cave before it
walks out. With the player walking instead of standing it is out in 59 s, the other two in 20.

## To put the earlier behaviour back

`MERCS_ARENA_STARTS=titanium`, or `arena_starts` in `Rules::CLASSIC` and `Rules::ENHANCED`.
