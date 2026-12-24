# ADR 0334: The held Mechs near one that is hit wake with it, and start quickly (RULE 158 and 159)

Status: built (2026-12-24), flown on `lut2scn1` (2026-12-25). `RULE` versions 158 and 159, **Enhanced's column alone**, one byte each:
`Rules::wake_together` (0 `Alone`, 1 `Together`) and `Rules::quick_start` (0 `Cold`, 1 `Quick`). Classic does not change.
With [ADR 0335](0335-damage-falls-off-with-distance-and-the-ai-answers.md)'s two rules it answers one report.

## The report

A player takes several ER PPCs, stands far back on `lut2scn1` and destroys the enemy before it powers up.

## Why it works in the original

A mission holds its reserves powered down ([what wakes a powered-down group](../behavior/ai-transition-rules.md)): until
the group's own record changes, a hostile comes inside a member's sight, or something attacks one of them. The last
wakes **the one that was struck and no other** (16-bit `0x10008A55` with `0x1000A058`), and its reactor starts from cold,
six to eight seconds. `lut2scn1`'s four stand 1,190 to 1,341 m from the player's start and within 160 m of one another,
their sight is 500 m and their holds run 90, 160 and 210 seconds.

Four ER PPCs do 108 points together, splash and all. Measured over five starts, a player who fires them at one Mech until
it is dead and then at the next that sleeps kills two or three of the six before they fire a shot, 29 of 30 in five
minutes, for 1,673 points of damage to himself.

## The decision

1. **Waking together (158).** When a pilot or one of his lance hits a held hostile Mech, with a shot, its splash or a
   blow, every held Mech hostile to him within 600 m of it wakes and goes for whoever shot. It does not chain: the hit
   wakes, a Mech that woke does not.
2. **A three second start-up (159)** for a parked Mech woken by an attack, on every mission. A start-up nobody attacked
   for keeps its six to eight seconds: a mission's opening, a hold that ends, a hostile it sees, a reactor the heat shut
   down.
3. **On the Luthien missions, `lut1` to `lut6`, for now** (158 alone). Another planet's scenes are one line in
   `mercs_sim::wake_together::wakes_in`; who would wake there is listed below.

**Who is not woken.** A Mech that is parked but not under one of the timed holds, a wreck, a vehicle, an emplacement,
the unseen anchor of a scripted nuke (`lut1scn1`'s Booms), and one whose record makes it deaf to attack: a hit on that
one does not wake it in the original either. On these six maps that is `lut1scn1`'s two pairs of Elementals, which wait
for the player to pass their markers. A hit on one of them still wakes the held Mechs near it.

**One start-up is heard** for all that wake together, the nearest in the list, where each would have played its own.

## A hold that ends while they fight

Groups 3 and 4 of `lut2` and `lut5` are not sent at the player when their hold ends. They are to break through his line
to a marker behind it, which fails *Hold the Line at Nav Alpha*, and there they stand. Left to that, a Mech woken early
walked out of the fight at its deadline, past the player, and stood idle for the rest of the mission (309 and 239
seconds, measured). So a Mech this rule woke **stays at it**: its group's new orders
wait until it has had nobody to go for for five seconds. It also has no saved state to go back to, where the original's
reaction would have it shut down again once its target is lost.

## Measured

`lut2scn1`, Enhanced, MEDIUM, five starts of five minutes. The player is kept whole and what he loses is counted; his
Timber Wolf has 1,034 points. **The sniper** walks up until he sees a sleeping Mech (about 250 m) and stays on it until it
is dead. **The brawler** walks up to 400 m and fights the nearest from inside 690 m. *Asleep* is killed before it fired a
shot.

**The sniper**

| Rules | Killed | Asleep | He lost | Awake at, s | First shot at, s |
| --- | ---: | ---: | ---: | --- | --- |
| before | 29 of 30 | 13 | 1,673 | 28, 62, 32, 121 | 40 (742 m); 85 (744 m); 50 (685 m); never |
| 158, together | 26 of 30 | 5 | 8,086 | 28, 27, 28, 28 | 40 (741 m); 50 (741 m); 45 (686 m); 64 (681 m) |
| 159, quick start | 30 of 30 | 13 | 1,788 | 24, 57, 29, 126 | 36 (743 m); 80 (740 m); 46 (685 m); 162 (685 m) |
| 160, fall-off | 26 of 30 | 7 | 2,291 | 28, 96, 32, 168 | 40 (740 m); 119 (743 m); 49 (687 m); 192 (683 m) |
| 161, long shot | 23 of 30 | 6 | 2,933 | 28, 85, 32, 143 | 31 (904 m); 89 (1003 m); 33 (968 m); 144 (1096 m) |
| 159 to 161 | 27 of 30 | 5 | 3,304 | 24, 89, 29, 138 | 24 (1012 m); 94 (1006 m); 31 (949 m); 139 (1080 m) |
| all four | 24 of 30 | 5 | 8,364 | 24, 24, 24, 24 | 24 (1012 m); 32 (963 m); 41 (683 m); 59 (685 m) |

**The brawler**

| Rules | Killed | Asleep | He lost | Awake at, s | First shot at, s |
| --- | ---: | ---: | ---: | --- | --- |
| before | 28 of 30 | 0 | 2,501 | 32, 97, 151, 217 | 40 (742 m); 116 (586 m); 151 (434 m); 218 (387 m) |
| 158, together | 21 of 30 | 0 | 9,902 | 32, 31, 33, 33 | 40 (740 m); 50 (739 m); 45 (686 m); 62 (684 m) |
| 159, quick start | 29 of 30 | 0 | 2,894 | 28, 97, 169, 219 | 36 (736 m); 116 (564 m); 174 (416 m); 220 (496 m) |
| 160, fall-off | 26 of 30 | 0 | 3,364 | 32, 97, 169, 218 | 40 (742 m); 125 (398 m); 174 (388 m); 220 (628 m) |
| 161, long shot | 26 of 30 | 0 | 3,618 | 32, 97, 169, 218 | 33 (885 m); 115 (404 m); 169 (430 m); 219 (390 m) |
| 159 to 161 | 25 of 30 | 0 | 3,500 | 28, 97, 156, 218 | 28 (920 m); 125 (435 m); 157 (447 m); 220 (417 m) |
| all four | 24 of 30 | 0 | 8,686 | 28, 28, 28, 28 | 29 (916 m); 32 (964 m); 40 (684 m); 55 (677 m) |

*Awake at* and *first shot at* are the middle ones of the five flights for the Ryoken, the Mad Cat, the Linebacker and the
Masakari, the four that were asleep. The one still killed before it fires in every flight is the Black Hawk, which is
awake from the start and dies to his first volley; none of the sleeping ones does any more.

**A lone player on `lut2scn1` now meets four Mechs at once**, where they came one by one. That is what waking together
is, and it is felt by the player who walks in as much as by the one who stands back.

**The missions stay sound.** For each of the 31 held Mechs of `lut1` to `lut6` in turn: one hit at 20 s, the player kept
whole and standing still, every enemy destroyed at 400 s. Each held Mech within 600 m was after him within a second and
none farther off, up in 3.0 s, with one start-up heard; none stood idle for more than 10 s in the six minutes after,
unless it had fled from him first; and the player's records ended as where nobody was hit. One thing differs, in his
favour: an enemy who fights him does not walk past him to the marker, so on `lut5` a company woken by a hit on its
Linebacker did not break his line, which the sleeping one did. On `lut2` the two that were never asleep broke it
instead.

**By difficulty.** The same at the three levels (killed of 30, and what he lost). At EASY an enemy has a third of
MEDIUM's armour. With all four rules a fight on `lut2scn1` at EASY costs a lone player about what it did at MEDIUM
before, and he still kills all of them; most of that is waking together (without it he loses 881 and 499). An ordinary
fight on a map where nobody wakes together is as it was ([ADR
0335](0335-damage-falls-off-with-distance-and-the-ai-answers.md), *Measured*).

| Level | Who | Before: killed, lost | 158 alone | All four |
| --- | --- | ---: | ---: | ---: |
| EASY | sniper | 30 of 30, 105 | 30 of 30, 728 | 30 of 30, 1,236 |
| EASY | brawler | 30 of 30, 186 | 30 of 30, 1,976 | 30 of 30, 2,318 |
| MEDIUM | sniper | 29 of 30, 1,673 | 26 of 30, 8,086 | 24 of 30, 8,364 |
| MEDIUM | brawler | 28 of 30, 2,501 | 21 of 30, 9,902 | 24 of 30, 8,686 |
| HARD | sniper | 27 of 30, 2,574 | - | 19 of 30, 9,886 |
| HARD | brawler | 20 of 30, 4,306 | - | 17 of 30, 9,701 |

## Who would wake on the other maps

From a hit on any one of the group, by where they stand at the start. *Timed* is a hold with its own deadline, *sprung*
one that ends with a record of the player's (a marker reached, a group destroyed), *held* one nothing ends but a sighting.
*Alone*: nobody would wake with it. No other scene holds Mechs at its start.

| Scene | Who wakes together | From his start | The hold | Recommended |
| --- | --- | --- | --- | --- |
| `bet1scn1` | Commando (alone) | 1693 m | sprung | no difference |
| `bet3scn1` | Jenner (alone) | 851 m | timed 30 s | no difference |
| `bet5scn1` | Mongoose (alone) | 1106 m | held | no difference |
| `big1scn1` | Atlas (alone) | 1047 m | sprung | no difference |
| `dom1scn1` | 4 unknown Mech | 1479 to 1541 m | sprung | no: unknown Mechs the mission sends in itself |
| `dou1scn1` | Panther (alone); Panther (alone) | 1001; 807 m | timed 120 s; timed 120 s | no difference |
| `dow2scn1` | Mad Cat, Ryoken, 2 Phantom | 614 to 787 m | sprung | yes |
| `gra1scn1` | Hunchback, Catapult | 825 to 892 m | sprung | yes |
| `gra2scn1` | Jenner, Hunchback, Catapult, Centurion, Thug | 1550 to 1600 m | timed 10 s, 120 s, 240 s | no: five waves over four minutes, all at once |
| `gra4scn1` | Assassin, Jenner | 583 m | sprung | yes |
| `iva1scn1` | 4 Savannah Master | 2756 to 2961 m | sprung | yes |
| `iva2scn1` | Centurion, Sentinel; Stalker (alone) | 1708 to 1802; 1930 m | sprung; held | yes |
| `iva3scn1` | Jenner (alone); Crab, Assassin; Zeus, Thug | 920; 1726 to 1775; 2479 to 2534 m | timed 20 s; sprung; sprung | yes |
| `iva4scn1` | Catapult (alone) | 1930 m | held | no difference |
| `iva5scn1` | Jenner, Cicada; Clint, Catapult; Zeus, Victor, Thug | 789 to 908; 1726 to 1775; 2430 to 2534 m | timed 20 s; sprung; held | yes |
| `mcc1scn1` | Awesome (alone); Jenner, Javelin | 1297; 1682 to 1730 m | held; sprung | yes |
| `mcc2scn1` | Javelin (alone); Panther, Vindicator | 974; 1320 to 1390 m | sprung; sprung | yes |
| `mcc3scn1` | Dragon, Centurion, Atlas, Awesome | 921 to 971 m | sprung | no: two assaults and two mediums, sprung as one ambush |
| `mcc4scn1` | Panther, UrbanMech; UrbanMech, Crippled Atlas, Javelin, Damaged Orion | 1011 to 1184; 2127 to 2313 m | sprung; sprung | yes |
| `mcc6scn1` | Dragon, Centurion, Atlas, Awesome | 814 to 858 m | sprung | no: as `mcc3scn1` |
| `mcc7scn1` | Panther (alone); Javelin, Commando; UrbanMech, Crippled Atlas, Javelin, Damaged Orion | 1018; 1011 to 1184; 2127 to 2313 m | sprung; sprung; sprung | yes |
| `med1scn1` | 3 unknown Mech | 2822 to 2981 m | sprung | no: unknown Mechs the mission sends in itself |
| `mou1scn1` | Clint (alone); Vindicator, UrbanMech, 2 Trebuchet | 1229; 1018 to 1111 m | held; timed 70 s, 140 s | no: two timed waves |
| `myb1scn1` | Whitworth, JagerMech; Whitworth, Jenner | 1696 to 1714; 2055 to 2112 m | sprung; sprung | yes |
| `out1scn1` | Gladiator, Man O War; Linebacker, Vulture; Kodiak, Grizzly; Kodiak, 2 Dasher | 1442 to 1500; 2134 to 2209; 1822 to 1931; 691 to 846 m | sprung; sprung; sprung; sprung | yes |
| `out2scn1` | Gladiator, Kodiak; Linebacker (alone); Kodiak, Grizzly; 2 Dasher | 1614 to 1662; 1180; 881 to 982; 391 to 419 m | held; held; held; sprung | yes |
| `out3scn1` | Kodiak, Grizzly; Kodiak, 2 Dasher | 2153 to 2235; 2543 to 2652 m | held; held | yes |
| `out4scn1` | Vulture (alone) | 1370 m | timed 180 s | no difference |
| `rec1scn1` | Whitworth, Commando, UrbanMech, Centurion, Assassin, Javelin, Jenner | 1176 to 1268 m | sprung | no: seven waves, all at once |
| `rec2scn1` | Assassin, Quickdraw, Jenner, Panther | 811 to 1192 m | timed 30 s, 60 s | no: two timed waves |
| `rog1scn1` | Thug (alone) | 1088 m | timed 120 s | no difference |
| `sig1scn1` | Catapult, Orion; 3 unknown Mech; 3 unknown Mech | 2141 to 2160; 1470 to 1543; 2337 to 2412 m | sprung; sprung; sprung | no: two of the three are ambushes of unknown Mechs |
| `sig2scn1` | Phantom (alone); Uller (alone) | 3069; 2963 m | sprung; held | no difference |
| `sig3scn1` | Ryoken, Black Hawk; Thor, Naga, Masakari | 1872 to 1933; 3133 to 3351 m | sprung; sprung | yes |
| `sig4scn1` | Ryoken, Black Hawk; Thor, Naga, Mad Cat | 2095 to 2154; 3361 to 3579 m | sprung; sprung | yes |
| `sur1scn1` | Vindicator, Clint, Commando, Panther | 1848 to 1952 m | timed 90 s, 30 s | no: two timed waves |
| `tra3scn1` | Dead-Eye (alone) | 6526 m | held | no difference |
| `tra4scn1` | Javelin, Panther | 1171 to 1214 m | sprung, held | yes |
| `wol1scn1` | Black Hawk, Uller; Thor, Mad Cat; Masakari (alone) | 620 to 721; 1120 to 1182; 1274 m | sprung; sprung; sprung | yes |
| `wol2scn1` | 2 Uller, Mad Cat, Vulture | 582 to 785 m | timed 60 s, 120 s, 240 s | no: three timed waves |
| `wol3scn1` | 2 Uller; Gladiator (alone); Thor, Masakari | 890 to 910; 1092; 1549 to 1561 m | sprung; sprung; sprung | yes |
| `wol4scn1` | Mad Cat, Masakari | 2000 to 2062 m | timed 180 s, 300 s | yes |
| `wol5scn1` | 2 Uller; Gladiator (alone); Thor, Masakari | 890 to 910; 1092; 1549 to 1561 m | sprung; sprung; sprung | yes |
| `wou1scn1` | Vulture (alone); Naga (alone); Mad Cat (alone) | 1118; 1160; 2229 m | timed 5 s; timed 10 s; sprung | no difference |

## To put it back

`MERCS_WAKE_TOGETHER=alone` and `MERCS_QUICK_START=cold`, or `Rules::ENHANCED`'s two fields. To have them in Classic,
`together` and `quick`, or `Rules::CLASSIC`'s.
