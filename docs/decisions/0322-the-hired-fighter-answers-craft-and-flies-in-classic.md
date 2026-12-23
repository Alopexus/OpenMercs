# ADR 0322: The hired fighter answers aircraft and DropShips, and flies in Classic (RULE 150)

- Status: **built, unflown** (2026-12-23). `RULE` version 150, one byte after 149's. No protocol and no save-format
  change.
- **Open for the owner**: whether he should answer Mechs too (below: that is what kills him), and the picture of
  each pilot's own fighter.
- Related: [ADR 0321](0321-a-hired-aerotech-flies-with-the-lance.md) (the fighter),
  [hired aerotech pilots](../behavior/hired-aerotechs.md).

## Context

At `RULE` 149 a hired aerotech pilot answers nobody until he is sent. Four armed minutes on each of the 38 maps that
let him come, he was shot down on seven. The owner, 23 December 2026, was asked whether he should defend himself,
answering "aircraft and DropShips only, then return to you", and whether Classic should have him, with "his height
above the ground, because the original flies him into the ground on eight maps". His answer: "yes to all".

## Decision

**Enhanced: he answers a craft that comes after him.** An aircraft or a DropShip of another side, closing on him or
attacking him, within 500 m of him. Never a Mech, a vehicle or a turret. He goes at it as the player's own order would
send him.

- **He does not chase.** 800 m from the player he breaks off, and answers nothing more until he is back within 500 m.
  On his way in, 2 km behind, he flies on: answering out there was tried and brought him down on `gra2scn1` at the
  41st second and not the 48th.
- **He comes back** when it is destroyed, or has not been after him for three seconds.
- **The player's orders come first.** Sent, he stays at the player's target whatever is after him. Called back, he
  leaves it alone until nothing is after him.

**Classic has him too**, from 150: in his own place, on his own attributes, 45 m over the ground. He answers nobody
there, as the original's.

**In Classic he circles as well.** The original's fighter flies at the player and turns about over his head. Flown so
over 240 seconds of an unarmed mission on the 38 maps, he touched something on ten: Mechs on seven, an aircraft on one
and DropShips on two, on `mcc5scn1` in eighteen of the seconds and on `wol2scn1` in nineteen. Circling, he touches a
Mech on one, a DropShip on one and a building on three (`mcc5scn1` for seven seconds). His speed over the player's head falls to 9 m/s; circling it is
25 to 37. The original's way stays as `MERCS_HIRED_CONDUCT=direct`.

## It does not make him live longer

Four armed minutes, the player walking for two of them and never sending him:

| Map | Shot down at 149 | At 150 | By |
| --- | ---: | ---: | --- |
| `gra2scn1` | 48 s | 48 s | a DropShip, before he is with the player |
| `wol1scn1` | 91 s | 91 s | Mechs |
| `lut3scn1` | 115 s | 115 s | Mechs |
| `wol4scn1` | 119 s | 119 s | Mechs |
| `mcc1scn1` | 141 s | 141 s | a Mech |
| `lut6scn1` | 142 s | 142 s | Mechs |
| `mcc5scn1` | 236 s | 233 s | Mechs, and an aircraft at the end |
| the other 31 | lives | lives | |

With the player kept whole for the four minutes it is eight maps under either rule, at the same seconds. A craft came
after him within reach on two maps in all: `mcc5scn1` (he answers for five seconds and fires once) and `spa1scn1`
(27 seconds, no shot). Six of the seven are Mechs', which circle under him and shoot up.

Where nothing is wrong nothing changed: he keeps 200 to 320 m from the player in every second he answers nobody.

**What would help is a choice of the owner's**: answering a Mech that shoots at him, or climbing and widening his circle
under fire. Flown at the player's head he lives longer (five of the 38 against eight), because a Mech close under him
cannot raise its guns that far.

## Each pilot in his own fighter: off, for the owner to see

Every pilot's configuration is the same bytes, and the fighter he flies is only in his record's text.
`MERCS_HIRED_FIGHTER_MODEL=own` draws that one, and names it on the HUD; a fighter's name draws that one for any pilot.
**The drawing alone changes**: his height, his radius, his muzzles and what a shot meets stay the Stuka's, so a
recording is the same with it on or off.

| Fighter | Wide, high, long | Faces | Collision radius of its own chassis |
| --- | --- | ---: | ---: |
| Stuka | 27.1 x 3.2 x 23.5 m | 136 | 15.5 m |
| Reiver | 43.8 x 6.7 x 18.7 m | 160 | 15.5 m |
| Slayer | 17.9 x 6.9 x 26.1 m | 86 | 15.5 m |
| Thrush | 12.3 x 1.8 x 11.8 m | 102 | **40 m** |
| Chippewa | 43.8 x 6.7 x 20.9 m | 170 | 15.5 m |
| Stingray | 16.3 x 6.0 x 21.7 m | 95 | 15.5 m |
| Shilone | 43.8 x 5.5 x 14.2 m | 138 | 15.5 m |
| Sholagar | 12.8 x 2.4 x 12.3 m | 83 | **40 m** |

**So it is not quite the look alone.** Flown on their own chassis the Thrush and the Sholagar, the two smallest, would
collide at 40 m, more than his clearance over a roof. Drawn alone, as built, a shot still meets the Stuka's box: it
passes through the outer 8 m of a Reiver's, a Chippewa's or a Shilone's wings, and beside a Thrush it can hit where nothing is drawn.

Seven of the eight show no engine flame: the client knows the Stuka's nozzles alone among these models. They would want
theirs if he chooses the pictures.

## Known limits

- **He is not saved by it** (above). One volley of the DropShip's on `gra2scn1` takes 28 points from one section, enough
  to bring down a whole fighter at once, whether he answers or not.
- **He fires little.** Kept alive against that DropShip he answers it for 41 seconds and fires 16 shots.
- **While a craft hunts him and lives he goes out and back** between the player and 800 m, and does not settle into his
  circle until it is gone or has let him go.
- **A DropShip that rams him shoves him along**, under 149's conduct as well: kept alive against `gra2scn1`'s for five
  minutes, he was pushed over a kilometre from the player with his own course set for him all the while. In a flight he is
  shot down long before that.
- Circling, he drags along a building on `mcc5scn1` for seven seconds, as at 149.

## Checked

Simulated flights on the archive; nobody has flown it by hand yet.

| What | Result |
| --- | --- |
| `gra2scn1`'s DropShip, brought down after two minutes, he kept alive | he answers it, never farther than 798 m, and is back at 200 to 320 m |
| The same flights under 149's conduct | second for second as flown by a build of 149, on three maps |
| Hired, launched, home, saved, reloaded, shot down, debriefed | in Enhanced and in Classic |
| A Classic career of 139, 146, 148 and 149 | takes him; a recording of 149 keeps what it stored |

## Kept as it was

A recording made before 150 replays with him answering nobody, and one made at 149 under Classic without him. A
Classic career saved at 149, which stored none as its column, takes him; an Enhanced career set to fly without him
keeps that.

## To put it back

`MERCS_HIRED_CONDUCT=escort` for `RULE` 149's fighter in Enhanced; `MERCS_HIRED_FIGHTER=off` for none in either preset.
Either makes a flight Custom.
