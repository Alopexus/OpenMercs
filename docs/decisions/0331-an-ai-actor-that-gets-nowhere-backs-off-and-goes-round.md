# ADR 0331: An AI actor that gets nowhere backs off and goes round (RULE 157)

Status: built, unflown (2026-12-24). `RULE` version 157, **Enhanced's column alone**: Classic's actors press on, as
both original builds' do. One byte appended after 156's, `Rules::way_out`, 0 `Presses`, 1 `BacksOff`.

## The report

"The iva1scn1 savannah masters still sometimes get stuck on the relief hills it seems, we may need to give this another
look to ensure that they dont."

## What earlier work covered

None of it was about these four. Enhanced's AI steers round an obstacle its probe meets (`RULE` 50), probes along the
ground as well as level (`RULE` 37), and closes when the relief holds its fire (`RULE` 29); those were measured
with Mechs. `RULE` 124 and 130 gave the unstick its reverse, by the walk cycle. The behaviour note already said that an
actor held in the state `target` has no way out at all.

## What happens, measured

`iva1scn1` flown with nothing drawn, ten starts for the player over the map, ten minutes each, the player idle and
moving about. The two patrols are destroyed 5 s in, which sends the four Savannah Masters 2.6 km across the map at him.
*Pressed* is a second told to drive in which the craft made less than 15% of the way its drive commands; *stuck* is ten
seconds of driving that end within 2 m of where they began.

| Player | Relief | Told to drive | Stuck | Pressed | Presses of 5 s or more | Longest |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| idle | on | 13,175 s | 280 s | 3,422 s (26.0%) | 196 | 167 s |
| moving | on | 14,615 s | 230 s | 1,342 s (9.2%) | 49 | 244 s |
| idle | off (the control) | 11,955 s | 300 s | 2,849 s (23.8%) | 118 | 193 s |
| moving | off (the control) | 13,713 s | 90 s | 2,226 s (16.2%) | 83 | 259 s |

**So the relief is not the cause.** The hills that hold them are the map's own ridges and mountains, which stand there
in Classic and in the original too. Two things hold them, and the trace names both:

- **A slope its avoidance takes for ground it can drive over.** The body's sweep runs at the actor's origin, `MGEO`
  field 0 over the ground, and reaches its collision radius ahead. A Savannah Master is low and wide (1.1 m and 5 m), so
  from the level it meets a face steeper than 12.3 degrees before it can rise onto it; for the scene's Mechs that
  figure is 45.5 to 46 degrees. The contact is with ground, so its step is cut short, its speed is kept and no collision
  is counted, and nothing forces the unstick. The avoidance goes round only a face past 40 degrees
  (`WALKABLE_NORMAL_Y`, the recovered dismissal at `0x10064806`), which every Mech there can walk up to and a Savannah
  Master cannot. Traced at a 37 degree foot: at full throttle for 20 s, each probe meeting the hill and passing it as
  ground or meeting nothing, the craft creeps 0.7 units a tick along it where its drive asks for 27.
- **An unstick that cannot reverse.** A collision in `attack` forces arm 10, which backs away by the reverse byte. The
  drive reverses on the walk cycle's reverse gait, and a hovercraft has no walk cycle: it drives on into what it is
  stuck on, at full throttle, for the arm's eight seconds, with the avoidance off because the byte is set, and is then
  forced into it again. In both builds alike.

In the state `target` nothing else can free an actor: the unstick is `attack`'s alone.

## The decision

Under `BacksOff` every AI actor that drives over the ground, whatever its chassis, its state and what holds it:

1. **Pressed for three seconds**, or shaken for five where it stands (less than 5% of its way made, without turning),
   it **backs straight off** for a second and a half, on the drive's own reverse, as the player's: a hovercraft can.
2. Then it **goes round**: full throttle for three seconds on a heading 80 degrees off the one it pressed along, to the
   side it was already creeping to. Pressed again within ten seconds, it goes round for six, then nine, then twelve.
   Pressed on the way round, it backs off and tries the other side.
3. Then its orders have it back.

**One that was reversing drives forward instead** (added the same day, before any release). A Mech's own unstick backs
away by its walk cycle (`RULE` 130), for eight seconds and again; with a wall behind it, it stands pressed in reverse,
and backing off kept it there. It drives on the way it faces for the second and a half it would have backed. Found on
`sol1scn1`, whose third champion was held against his cave's back wall for over two minutes: he is out of the cave in
under a minute now, and in 62 s with no way out at all. `iva1scn1`'s figures below stand (four of its starts: 2.7%
pressed, 4 s at the longest), and the seven other scenes move by a few seconds either way.

It is the legs alone, over the tick's integration, as the wreck clearance is (ADR 0036): the state, the targets, the
aim and the fire are untouched, and it draws no random number. The wreck clearance has the right of way. Flying craft
and emplacements are left out. The recovered avoidance, its 40 degrees and the unstick are unchanged, and no hill was
flattened.

A general way out was preferred to a slope limit for each chassis: it answers both causes above, and whatever else holds
an actor where the probes see nothing.

## Measured after

The same starts:

| Player | Told to drive | Stuck | Pressed | Presses of 5 s or more | Longest |
| --- | ---: | ---: | ---: | ---: | ---: |
| idle | 11,297 s | 0 s | 488 s (4.3%) | 8 | 11 s |
| moving | 14,394 s | 0 s | 319 s (2.2%) | 2 | 14 s |

What is left is the three seconds before each way out, and the four crowding round an idle player.

**Seven other scenes** with AI vehicles or Mechs over a relief, three starts each, idle and moving, 400 s each, before
and after:

| Scene | Told to drive | Stuck | Pressed | Longest |
| --- | ---: | ---: | ---: | ---: |
| `bet2scn1` | 6,052 / 4,100 s | 0 / 0 s | 132 / 48 s | 11 / 3 s |
| `bet4scn1` | 5,747 / 5,747 s | 120 / 0 s | 48 / 30 s | 6 / 3 s |
| `dow2scn1` | 2,261 / 2,400 s | 0 / 0 s | 14 / 19 s | 2 / 3 s |
| `mcc5scn1` | 3,723 / 3,708 s | 20 / 10 s | 52 / 51 s | 24 / 20 s |
| `sig2scn1` | 4,071 / 4,030 s | 350 / 230 s | 238 / 76 s | 40 / 15 s |
| `tra3scn1` | 774 / 774 s | 0 / 0 s | 0 / 0 s | 0 / 0 s |
| `wol2scn1` | 5,040 / 5,114 s | 150 / 0 s | 62 / 41 s | 22 / 5 s |

None got worse. The 230 s left on `sig2scn1` are a Kit Fox that has lost a leg. On `bet2scn1` the Rebel Jenner is held
for less long in the first half minute, and the fight goes another way from there: with a player who does not fight, the
mission is lost a little sooner. The other six ended as before in every flight.

## To put the earlier behaviour back

`MERCS_WAY_OUT=presses`, or `Rules::ENHANCED`'s `way_out`. To have it in Classic, `MERCS_WAY_OUT=backs-off`, or
`Rules::CLASSIC`'s.
