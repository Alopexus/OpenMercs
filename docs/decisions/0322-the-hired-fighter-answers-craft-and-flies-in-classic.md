# ADR 0322: The hired fighter answers aircraft and DropShips, gets away from the rest, flies in Classic, and is each pilot's own (RULE 150)

- Status: **built, unflown** (2026-12-23). `RULE` version 150, one byte after 149's. No protocol and no save-format
  change.
- **Amended the same day, before any build of 150 was handed out**: shot at by anything he does not answer, he gets away
  from it (below). The conduct byte's value 3, now Enhanced's column.
- **Completed on 24 December, still before any build of 150**: each pilot flies his own fighter, struck where he is hit
  (below). It is in the conduct's byte, 4 more than the conduct alone, so no format moves.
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

## Answering craft does not make him live longer; getting away does

Measured while every pilot flew the Stuka and his hits were spread over his sections, and before the lancemates had
theirs where they are struck ([ADR 0337](0337-a-lancemates-tables.md)). **The finished rule's numbers are under *Each
pilot in his own fighter***. Four armed minutes, the player walking for two of them and never sending him. "Answers" is the first build of 150
(`MERCS_HIRED_CONDUCT=defends`), "gets away" Enhanced's column now:

| Map | Shot down at 149 | Answers | Gets away | By | Away from the player (over 320 m) |
| --- | ---: | ---: | ---: | --- | --- |
| `gra2scn1` | 48 s | 48 s | lives | a DropShip, before he is with the player | still coming and going |
| `wol1scn1` | 91 s | 91 s | lives | Mechs | turns back 425 m out |
| `lut3scn1` | 115 s | 115 s | 187 s | Mechs | 86 s, to 816 m |
| `wol4scn1` | 119 s | 119 s | lives | Mechs | 148 s, to 814 m |
| `mcc1scn1` | 141 s | 141 s | lives | a Mech | 24 s, to 607 m, and back |
| `lut6scn1` | 142 s | 142 s | lives, but without engines from 151 s | Mechs | 93 s, to 382 m |
| `mcc5scn1` | 236 s | 233 s | lives | Mechs, and an aircraft at the end | 47 s, to 828 m |
| the other 31 | lives | lives | lives | | |

On `lut6scn1` he is hit as he climbs, loses his engines and hangs in the air where he was: he outlives the four minutes
and is of no more use. The player, who fights nobody here, is shot down himself on five of these maps (`wol4scn1` 79 s,
`wol1scn1` 81, `lut3scn1` 121, `mcc5scn1` 191, `gra2scn1` 226), and from then on the fighter comes back to nobody.

With the player kept whole for the four minutes, eight are lost while he answers alone, and four while he gets away
(and `lut6scn1` as above; `lut4scn1` 173 s for 142, `wol5scn1` 177 for 146, `wol3scn1` 211 for 132, and `wol1scn1`, whole at the 148th second
and gone in the 149th, as he was a second later before).

**Sent, he does none of it.** Sent at the nearest hostile whenever he is back, he is shot down on the same seven at the
same seconds as before, but for `lut3scn1` (117 s for 113: between two orders he is not sent, and gets away).

## How he gets away

Asked what he should do about a Mech, the recommendation was to climb and keep his distance until it stops, untested; the
owner's answer: "I agree with your recommendation. Unless he has an instruction to attack already, he should attempt to
distance himself while evading the attacker."

- **What counts as being shot at**: an actor of another side attacking him within the reach of its guns; a shot in the
  air that will pass within 30 m of him in the next second, or a missile after him; a blow that has landed.
- **He climbs to 395 m over the ground, flies away from the attacker, 40 degrees to one side and then to the other in turns of
  three seconds, and no farther than 800 m from the player.** There he turns along that circle, and past it back in.
- **Five seconds after the last of it he turns back** to the player, his circle and his height. In a flight on `lut3scn1`
  he was away for 133 seconds, 820 m at the most; its Mechs disarmed, he was on his circle 25 seconds later and at his
  height after 60.
- **From a craft he is not answering** (he broke off, was called back, or is on his way in) he gets away toward the
  player, for he answers it beside him. Kept 800 m out by `gra2scn1`'s DropShip instead, he never came back near enough
  to answer it while it lived.
- **While he gets away from anything else he answers no craft.** Staying at an aircraft with two Mechs shooting at him
  is what lost him on `mcc5scn1`.

**Height is what saves him.** An AI actor opens fire inside 350 m, measured up as well as along, and raises its guns 45
degrees. The shapes tried, on the seven maps and on ten with the player kept whole:

| Shape | Lost of 7 | Lost of 10 |
| --- | ---: | ---: |
| none (answers craft alone) | 7 | 8 |
| away and weaving to 600 m, **no climb** | 7 | not flown |
| climb 200 m, on his circle | 4 | not flown |
| climb 200 m, a circle of 500 m | 5 | not flown |
| climb 200 m, away to 800 m | 5 | 7 |
| climb 300 m, on his circle | 4 | not flown |
| climb 300 m, a circle of 700 m | 3 | not flown |
| climb 300 m, away to 600 m | 3 | 5 |
| climb 300 m, away to 800 m, the weave 20 degrees | 2 | 5 |
| climb 300 m, across its line of fire, to 800 m | 2 | 5 |
| climb 300 m, away to 800 m | 2 | 5 |
| **climb 350 m, away to 800 m** | **1** | **4** |

They were flown while it was built, the first of them without the last two points above. One flight a map: a difference of one is chance. That climbing matters, and distance without it does nothing, is not.

**How it looks.** The highest he came to is 663 m over the map's zero (`gra2scn1`; on `spa1scn1` and `spa2scn1`, whose decks lie at
1,998 m, 135 m over the deck); the remade sky's skyline stands 940 m high on `bet1scn1`. He takes 14 seconds to climb and
about a minute to come down. Beside hills he keeps his height over the highest ground near him, so he can be 600 m over
the valley he is in. At 800 m he is small and well into the haze of a
map whose fog ends at 1,250 m, as `bet1scn1`'s.

## Each pilot in his own fighter

Every pilot's configuration is the same bytes, and the fighter he flies is only in his record's text: the original's
launch finds the chassis by the configuration's first three letters, which is the Stuka's row for all ten. The owner,
23 December 2026, shown the eight, told that three are much wider than the Stuka and that only the Stuka has engine
flames, and asked "Each pilot's own fighter: yes or no?": "Yes. With hit areas and flames to match."

**So he flies the one his record names, in both presets**, and the HUD names it. Its own are:

- **what a shot meets**: its box, and within it the part on the shot's line;
- **his parts**: a wing comes off, his death throws the rest. They stop the wreck hanging whole in the air when his
  centre torso goes, which the Stuka before this did;
- **his height**, the model's root 45 m over the ground, and **his muzzles**;
- **his engine flames**, under Enhanced, in the look the Stuka has ([ADR 0249](0249-engine-fire-and-smoke-for-dropships-and-fighters.md), its table).

**Not its own**: his collision radius, 15.5 m for all eight. The Thrush's and the Sholagar's chassis author 40 m, more
than his clearance over a roof. Nothing else in the eight chassis differs: class, torso limit and height are the same,
and the weapons, the armour and the speed are the configuration's.

| Fighter | Wide, high, long | Radius its chassis authors | Nozzles |
| --- | --- | ---: | --- |
| Stuka | 27.1 x 3.2 x 23.5 m | 15.5 m | the two nacelles under the wings |
| Reiver | 43.8 x 6.7 x 18.7 m | 15.5 m | the grille in the fuselage's back |
| Slayer | 17.9 x 6.9 x 26.1 m | 15.5 m | the grilles in the wings' backs |
| Thrush | 12.3 x 1.8 x 11.8 m | **40 m** | the fuselage's back plate, between the fins |
| Chippewa | 43.8 x 6.7 x 20.9 m | 15.5 m | as the Reiver |
| Stingray | 16.3 x 6.0 x 21.7 m | 15.5 m | the engine's back |
| Shilone | 43.8 x 5.5 x 14.2 m | 15.5 m | as the Reiver |
| Sholagar | 12.8 x 2.4 x 12.3 m | **40 m** | as the Thrush |

**His engines are his legs**, as every aircraft's in both builds: the first one lost takes his drive. None of the eight
draws a part for them, so a shot reaches them only where it enters his box and meets no part of him, by the draw over his
eight sections. In the 126 flights below under this rule none lost them; in the 42 of the Stuka before it eight did, and
four of those lived on without.

### How long he lives in it

Four armed minutes, the player walking for two, never sending him: six flights on each of the seven maps he was lost on
at 149, with a lance of another size and the player off in another direction each time. Each figure is the second he is
shot down in one of the six; the last row counts all 42. "Spread" is the Stuka with his hits spread over his sections.

| Map | Stuka, spread | Stuka | Reiver | Thrush |
| --- | --- | --- | --- | --- |
| `gra2scn1` | 164, 172 | 168, 170 | 147, 178 | 198 |
| `lut3scn1` | 126, 134, 136; engines at 173 | 130, 130, 168 | 130, 131, 144, 174 | 134, 187 |
| `lut6scn1` | 170; engines at 130 | 127, 149 | 170 | 183 |
| `mcc1scn1` | 227 | none | none | none |
| `mcc5scn1` | 192 | none | 168 | none |
| `wol1scn1` | engines at 91, 190 | 90 | 187, 198 | none |
| `wol4scn1` | 153 | none | 216 | none |
| **Lost of 42** | **9, and 4 without engines** | **8** | **11** | **4** |

With the player kept whole, two flights on each of ten maps, 5, 4, 6 and 4 of 20 are lost.

- **Being struck where he is hit does not make the Stuka's life shorter**: 8 of 42 for 13 lost or crippled.
- **A wide fighter may be lost a little sooner, a small one lives longer.** The Reiver's 11 against the Stuka's 8 is
  within chance; the Thrush's 4 against the Reiver's 11 is less likely to be.
- **The evasion's height and distance stand**: nothing here asks for others.
- **On all 38 maps, one flight each**, he is lost on 5 in the Stuka, 6 in the Reiver and 1 in the Thrush; before, on 6, and
  without engines on a seventh. `gra1scn1` (204) and `mcc2scn1` (194) are two of the Stuka's five: he lived there in the
  table above, and is lost there with his hits spread as well (231, 186), so that came with the lancemates' tables.
- **He touches no more.** Nobody shooting, circling a player who walks, turns and stands for 240 seconds on the 38 maps,
  the Stuka, the Reiver and the Thrush each touch something on the same three (`gra2scn1`, `gra5scn1`, `mcc2scn1`) in five
  of the seconds, as the Stuka did before. In the 42 armed flights, out and back, it is 6 seconds for the Stuka, 11 for
  the Reiver and for the Thrush, 7 before.

## Known limits

- **A volley can still take him at once.** One volley of the DropShip's on `gra2scn1` takes 28 points from one section, enough
  to bring down a whole fighter at once, whether he answers or not.
- **On `wol1scn1` any of them is gone at once at the 149th second**, whole and with nobody after him, where he circles a
  player who stands by then. The map places four nuke markers, the likely cause; it was so before he had his own fighter.
- **He fires little.** Kept alive against that DropShip he answered it for 41 seconds and fired 16 shots.
- **Hunted, he may be gone for minutes**: on `lut3scn1`, the player kept whole, the Mechs keep after him and he does not
  come back in the flight's last 133 seconds. He comes back when they are dead or let him go.
- **What hunted him may turn on the player.** On `wol2scn1` the player, who does not fight in these flights, is brought
  down at the 153rd second where he was not, on `lut2scn1` at the 78th for the 82nd; on `mcc1scn1` he is no longer brought
  down (94 s), and on `mcc2scn1` later (167 s for 130).
- **With the player's Mech destroyed he stops where he is** once he is not getting away: his orders name nobody. So at 149.
- **While a craft hunts him and lives he goes out and back** between the player and 800 m, and does not settle into his
  circle until it is gone or has let him go.
- **A DropShip that rams him shoves him along**, under 149's conduct as well: kept alive against `gra2scn1`'s for five
  minutes, he was pushed over a kilometre from the player with his own course set for him all the while. In a flight he is
  shot down long before that.
- Circling, he drags along a building on `mcc5scn1` for seven seconds, as at 149.

## Checked

Simulated flights and shots on the archive; nobody has flown it by hand yet.

| What | Result |
| --- | --- |
| `gra2scn1`'s DropShip, brought down after three minutes, he kept alive | he answers it, never farther than 850 m, and is back at 200 to 320 m |
| `lut3scn1`'s Mechs, disarmed after four minutes, he kept alive | never a kilometre from the player, and back at 200 to 320 m |
| The same flights under 149's conduct | second for second as flown by a build of 149, on three maps |
| `gra2scn1` under 149's conduct in the Stuka, his hits spread | lost at the 48th second, as then |
| A bolt through the outer wing of a Reiver, a Chippewa and a Shilone, 18 m out, either side | it takes 5 points from that wing's own section, and from nothing else; under the rule before, it meets nothing |
| A bolt 9 m beside a Thrush | meets nothing; under the rule before, it hits him |
| All eight | his own box, muzzles, parts and name; the Stuka's armour, weapons, speed and turn, and 15.5 m |
| Hired, launched, home, saved, reloaded, shot down, debriefed | in Enhanced and in Classic |
| A Classic career of 139, 146, 148 and 149 | takes him; a recording of 149 keeps what it stored |

## Kept as it was

A recording made before 150 replays with him answering nobody, and one made at 149 under Classic without him. A
Classic career saved at 149, which stored none as its column, takes him; an Enhanced career set to fly without him
keeps that. In a recording from before 150 he flies the Stuka, his hits spread over his sections, as he did.

## To put it back

`MERCS_HIRED_CONDUCT=defends` for one who answers craft and gets away from nothing, `escort` for `RULE` 149's fighter in
Enhanced; `MERCS_HIRED_FIGHTER_MODEL=stuka` for the Stuka whoever flies, his hits spread as before;
`MERCS_HIRED_FIGHTER=off` for none in either preset. Each makes a flight Custom.
