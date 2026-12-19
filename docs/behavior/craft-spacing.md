# Craft of one flight and the room between them

A tester of `spa2scn1`: "the two mercenary fighters do not respect each
other's space" (they fly through or on top of each other).

## What both builds do

Nothing keeps two AI craft apart but the actor sweep, which stops two
collision spheres at touching and reflects them
([actor collision](actor-collision.md), *Flyers are swept like everything
else*). An AI actor steers at its own target (the pursuit driver, or its
manoeuvre in `attack`) and its avoidance pass looks for what lies across its
path; nothing in either reads a craft of its own group flying beside it on the
same course. A group's formation offsets place its members at the start and
nowhere after (see [group placement](group-placement-and-formations.md)).

## spa2scn1, measured

The client's archive diagnostic
`spa2_spacing_tests::spa2_fighters_spacing_diagnostic` builds the scene as a
launch does, the player idle at his spawn, and prints both fighters (group 4,
`SPA2ENS4`: AI slots 3 and 4, raw class 2, spheres of 1,500 units, 15 m)
every 5 s and at each pass under 60 m. Both presets alike until tick 33,000;
100 units are a metre, 181 ticks a second.

| Ticks | Orders | Separation |
| --- | --- | --- |
| 0 to 22,600 | waiting (state 10, shutdown), each on its patrol circle (ADR 0087) | 120.2 m, constant: the two circles turn together |
| 22,600 to 34,000 | released by their group's record 1 into `target` (state 2), both at the station (`SPA2ARE1`), at full throttle, on headings 2 degrees apart | **81 m closing to 35 m in 40 s**, then **32 to 36 m for 45 s** abreast, 0.9 m apart in height |
| 34,000 to 49,000 | `attack` (state 3), the aircraft table (2, 3, 7, 13), at two statics on the station's deck | mostly 60 to 250 m; crossing passes at the target as close as **30 m** |
| from 49,000 | one idle in the air (state 0, no throttle), the other in `follow` (state 5) | the moving one passes the held one at 34 m |

Over 60,000 ticks the least distance is **3,009 units (30.1 m)**, the two
spheres touching, in both presets (Classic at tick 35,891, Enhanced at
50,278); they are under 60 m for 10,065 ticks in Classic and 12,879 in
Enhanced, and in contact on 16 and 29 ticks. Neither dies. **Why they
close**: the same order (one record sends both at one target), from starts
120 m apart, on courses that meet at the target; nothing but their spheres
holds them off each other, and their drawn shapes overlap well before the
spheres touch.

The census `spa2_spacing_tests::allied_craft_census` finds every scene with
two or more fighters (raw class 2 or 8, smaller than a DropShip) in one
group, flown idle for 40,000 ticks:

| Scene | Pairs (AI slots), groups | Least distance, Classic / Enhanced | Ticks under 60 m, Classic / Enhanced |
| --- | --- | --- | --- |
| `out2scn1` | (6, 7), (8, 9); groups 5, 6 | 14.4 m / 14.7 m | 1,941 / 2,539 |
| `spa1scn1` | (0, 1), (2, 3); groups 1, 2 | 30.1 m / 30.1 m | 19,763 / 15,980 |
| `spa2scn1` | (3, 4); group 4 | 30.1 m / 30.1 m | 10,065 / 10,005 |
| `wol2scn1` | (6, 7); group 5 | 26.6 m / 16.2 m | 733 / 4,782 |

## Enhanced: craft of one flight keep their distance (`RULE` 145)

[ADR 0288](../decisions/0288-craft-of-one-flight-keep-their-distance.md),
`mercs_sim::craft_spacing`. Classic keeps the original's.

Once an update, before any AI actor moves, every fighter an AI state runs
is read where it stands and as it moves. A pair of one group gives way when
it is within the **reach**, a quarter wider than the distance (75 m at the
stand-in), or when its straight courses would bring it there inside three
seconds (`LOOKAHEAD_TICKS`, the closest approach). Of the two, **one gives
way**:

1. a craft its orders hold still (no throttle: waiting, or on its patrol
   circle) never gives way;
2. a craft on its attack run (in `target` or `attack`, its target within 30
   degrees of its nose and 200 m of it in plan) keeps its run against one
   that is not;
3. otherwise the later AI slot gives way: a wingman to its leader.

Inside the reach **the other gives way too**, unless held or on its run: a
craft cannot outrun one of its own speed turning into it. A craft giving way
to several gives way to the nearest. Giving way is a turn by the AI's own yaw
law (`ai::classic_ai_yaw_command`): straight away from the other when it is
abeam or behind; square across the line between them, on the side nearer the
heading, with the throttle eased to half, when it is ahead, so a craft drops
back beside it rather than turning about. It is an overlay on that update's
integration alone; state, target and orders are untouched, so the craft turns
back to them the update the other is clear. No Mech, ground vehicle, DropShip
or path task's craft.

**Why a reach wider than the distance and a three-second look.** Built first
to give way at the distance itself, closing pairs read one second ahead and
the wingman alone giving way, spa2's fighters still dipped to 46 m: a turn
moves a craft only after its yaw ramp, and its velocity trails its heading by
half a second, and in `attack` the leader's own manoeuvre turned it into the
wingman. Each of the three, measured on the four scenes, took a share of it.

**Measured after** (the same instruments): spa2's fighters, 60,000 ticks
under Enhanced, pass no closer than **64.5 m**, never under 60 m, with no
contact; both still fly their attack table and destroy the station (tick
49,866). The other scenes, 40,000 ticks: `out2scn1` 63.3 m, `wol2scn1`
63.8 m, `spa1scn1` 48.0 m, the last where one fighter on its attack run kept
it and the other could not clear it in time (739 ticks under 60 m, from
15,980). Classic's flights are the same to the bit.

The distance is a stand-in, **60 m** between centres (`DISTANCE`, 6,000
units): twice the 30 m at which spa2's fighters' spheres touch.
`MERCS_CRAFT_SPACING_DISTANCE` sets another in metres (10 to 500), read once
as a mission is built, sealed in a net game, not saved or recorded.
`MERCS_CRAFT_SPACING=off` puts the original's back.
