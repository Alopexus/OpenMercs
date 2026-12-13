# ADR 0101: Debris thrown and falling at the map's gravity

- Status: **Built**, 2026-10-24, wave 5's stage 13 lane R17b; unflown. The
  number is a placeholder until integration, as is **`RULE` version 74**
  (one byte appended after R15t's 72, over R19's 71; R18b's 73 appends
  none). **A correction, in both presets, on
  every map.**
- The owner's Q14b of stage 12 (design review notes,
  "2026-10-24"), told both originals throw debris cards as fast as the
  map's gravity allows and let them fall at it, where this project throws
  them as at 1 g on every map: "Follow both originals." The stage's
  decision: a correction, both presets, every map; spa3 follows the
  original's 0.3 g here, since R17's exception (ADR 0097) moves only the
  actors; a `RULE` byte if the spawn draws from the simulation's stream.
- Found by R17 ([ADR 0097](0097-spa3s-cave-at-the-ground-maps-pace.md),
  section 6, "Found on the way, not built"; amended there). Amends
  [ADR 0019](0019-the-ruleset-switch.md) (version 74). Corrects
  effect records ("The burst, and the
  debris mover"), which read the mover's gravity and the throw's divisor
  as the compiled 1 g and 1.
- **Amended 2026-10-25 by R17c** (section 6; no new number): a rising
  card, thrown part or wreck's piece bounces off the underside of scenery
  above it, its velocity mirrored about the face and halved along it, both
  presets, every map, **`RULE` version 78** (a placeholder; one byte after
  R19s's 77). A departure; both builds' rise through stays the lever's.

## 1. Both builds' throw and fall, read

Read with Python and capstone over the 16-bit `mercsw.dll` and the
unpacked 8-bit image (`ref_env/analysis/mercsw8`); nothing decompiled is
committed.

- **One gravity a mission, and its multiplier.** The world load's planet
  arm stores the planet record's `+0x08` as the mission's gravity (16-bit
  `0x10070F49`-`0x10070F58`: `fild`, `× [0x10088468] = 1/65536`,
  `× [0x1008846C] = 0.0296`, into `[0x10090148]`; 8-bit
  `0x1006404D`-`0x10064061`: the value times `0x794` in 16.16, rounded,
  into `[0x1006EE30]`). The multiplier is that gravity over the compiled
  `0.0296` (16-bit `0x1001F56E`-`0x1001F57A`, `[0x10090148] / [0x10087228]`
  into `[0x1009014C]`; 8-bit `0x10015F5F`-`0x10015F73`, `(gravity << 16) /
  0x794` into `[0x1006EE34]`). In the 16-bit mission set-up `0x100465AE`
  the movers are all reset (`0x1001549A` at `0x10046C02`), the world loads
  (`0x10073889` at `0x10046C25`) and the multiplier is taken
  (`0x1001F4F0` at `0x10046C81`) before the first frame. The `.data`
  values, `0.0296` and `1`, are what a map of multiplier one leaves there.
- **The fall.** Taking a mover (16-bit `0x10014B00`, 8-bit `0x1000EA90`,
  for a burst card, a thrown part or a wreck's piece alike) writes the
  mission's gravity, negated, into its `+0x20` (16-bit `0x10014BCA`; 8-bit
  `neg` at `0x1000EB0F`, stored at `0x1000EB1D`). The tick integrates the
  vertical velocity by that `+0x20` (16-bit `0x10015177` into the shared
  integrator `0x100060A0`; 8-bit inline, `0x1000EFC5`-`0x1000EFFC`).
- **The throw.** `0x10014BDF` (8-bit `0x1000EB30`) divides each of its
  three velocity draws by `1024 × multiplier` before scaling: 16-bit `fild
  deviate; fld [0x100871A8] = 1024; fmul [0x1009014C]; fdivp; fmul
  [0x100871AC] = 4` at `0x10014C09`, `0x10014C2E` and `0x10014C58` (the
  vertical with `0x400` added first); 8-bit `(deviate << 16) idiv
  ((multiplier << 10) >> 16)` at `0x1000EB66`, `0x1000EB96` and
  `0x1000EBCB`, then `× 0x57E98` in 16.16. The three spins are not
  divided. Nothing else in the throw or the tick reads the planet.
- **No cap or lifetime depends on either.** The card's slot lives the
  record's 1,810 ticks whatever the map, and the mover is freed only by a
  landing slower than `-0.5525` a tick (or one met still rising): **so a
  low gravity keeps a card in the air past its slot's life.** When the 1,810
  ticks are up the pool update hides the card's node and frees the slot
  (16-bit `0x10012AE1`-`0x10012B48`) and **does not free the mover**: the
  mover reset (16-bit `0x1001553D`, 8-bit `0x1000F3A0`) has five callers in
  each build, the mover's taking, a slow landing (`0x10015364`; 8-bit
  `0x1000F1C0`), a thrown part's end and destruction (`0x10014EB1`,
  `0x10014FBA`; 8-bit `0x1000EDD0`, `0x1000EE80`) and the mission's
  set-up (`0x1001549A`; 8-bit `0x1000F350`), and none is the pool update.
  The mover carries the hidden card on, bouncing on the shared coin and
  shedding its smoke (mode 1, `0x1004E460`), until it rests, or until a new
  card is placed in the slot, whose taking finds the mover by the slot's
  node and resets it (`0x10014B26`-`0x10014B89`).

So on a map of multiplier `m` a card leaves `1/m` as fast and falls `m` as
hard: its arc lasts `1/m²` as long, rises `1/m³` as high and carries
`1/m²` as far. The multiplier's only other reader in either build is the
spawn's division of every actor's movement capacity (ADR 0097).

**Where the builds part, not followed here.** The 8-bit build scales a
deviate by `0x57E98` (5.4945) where the 16-bit build scales it by 4, and a
spin by `0x7E98` (0.4945, `deviate × 4051 × 8 / 1024` at `0x1000EBE9`)
where the 16-bit build's is 0.5; its landing quarters the vertical
velocity (`sar 2` at `0x1000F058`) where the 16-bit build halves it; and
its divisor truncates `1024 × multiplier` to an integer (307 on a
station, against 307.19). Both builds' Gaussian tables are the same
generator (thirty uniform draws, `2√90 / 983010`, scaled by 1024; 16-bit
`0x10051649`, 8-bit `0x1003BA5C`). This project follows the 16-bit
build's constants on every map, as it did before; the map's gravity is
what both builds share. A question for the owner.

## 2. This project before, and why it is a `RULE` byte

`mercs_sim::effects` used the compiled `MOVER_GRAVITY = -0.0296` and
`MOVER_VELOCITY_PER_UNIT = 4 / 1024` on every map, and dropped a card's
mover with its slot. **Not presentation alone**: the movers take their
draws from the simulation's stream (six Gaussian draws a throw, a uniform
coin at every bounce, sixty uniform draws for each cloud of smoke a card
sheds within the viewer's reach, R18's reason for `RULE` 70), and a thrown
part is a target of the projectile sweep with sixteen hit points. A card
thrown faster bounces at other ticks and lands elsewhere, so the stream
re-phases and the AI's later draws move. So the rule is stored, and every
recording made before 74 replays under the 1 g throw.

## 3. Built

`mercs_sim::debris_gravity::DebrisGravity::{OneG, Map}`, **Map in both
columns** (`Rules::debris_gravity`; the client's `FlightRules`). The
client hands the pool the rule and the mission's gravity
(`EffectPool::set_debris_gravity(rule, runtime.gravity)`, logged as
`debris gravity:`). Under `Map`:

- a mover is thrown by `thrown_velocity(deviate, m)`, the deviate over
  `1024 × m` times 4, worked in double and rounded once to a float (exactly
  `deviate × 4 / 1024` at `m = 1`), and falls by its own `Mover::gravity`,
  the map's, stamped at the throw;
- a burst card's mover outlives its slot: the slot keeps it as a hidden
  card (`Slot::ghost`), ticked in the slot's turn as it was while the card
  was live, shedding its smoke, until it rests; the next burst into the
  slot resets it; nothing draws it;
- a thrown part and a wreck's piece take the same throw and fall (their
  own ten seconds end their movers, as in both builds).

`OneG`, the rule before and a new pool's default, throws and drops as at
multiplier one on every map and drops the mover with its slot, so a
runtime that sets nothing (the soak, `mission_fight`) is unchanged. A map
of multiplier one is the same under both but for a card still in the air
when its slot ends, which the census below finds for none. spa3 throws at
its 0.3 g under the rule; R17's pace exception (`RULE` 69) divides the
actors' movement only.

Lever: `MERCS_DEBRIS_GRAVITY=one` (`1g`, `before`, `off`) for the 1 g
throw, `map` (`original`, `on`) for both builds'. Either makes a flight
Custom against the other.

## 4. The census, every map

`crates/mercs-app/tests/integration/debris_gravity_census.rs` (ignored,
`MERCS_PRJ`): each of the 108 scenes' gravity as the mission's assembly
reads it, and under both rules the mean card (one standard deviation
upward, `4 / m` units a tick, straight up) and a burst of 32 cards thrown
by the pool on flat ground from the ground until every mover rests. 47 of
the 108 scenes author a multiplier other than one, in five values; under
the rule before every one of them throws as the first row.

| multiplier (scenes) | mean card up, m/s | its arc, s | its peak, m | burst: median arc, s | median / farthest landing, m | last at rest, s | in the air at the slot's end (of 32) |
|---|---:|---:|---:|---:|---:|---:|---:|
| before, every map | 7.28 | 1.48 | 2.70 | 1.11 | 11.2 / 73 | 8.77 | 0 |
| 0.299988 (spa1, spa2, spa3) | 24.27 | 16.50 | 100.1 | 12.30 | 415 / 2,721 | 78.28 | 29 |
| 0.699997 (out1-out4) | 10.40 | 3.03 | 7.88 | 2.26 | 33 / 214 | 18.06 | 5 |
| 0.799988 (28 scenes, sig2 among them) | 9.10 | 2.32 | 5.28 | 1.73 | 22 / 144 | 10.99 | 1 |
| 1.0 (61 scenes) | 7.28 | 1.48 | 2.70 | 1.11 | 11.2 / 73 | 8.77 | 0 |
| 1.099991 (gra1-gra5, wol1-wol5) | 6.62 | 1.23 | 2.03 | 0.92 | 8.4 / 55 | 7.47 | 0 |
| 1.199997 (mcc3, mcc6) | 6.07 | 1.03 | 1.56 | 0.77 | 6.5 / 42 | 7.03 | 0 |

The 0.8 scenes: big1, buz1, dom1, dou1, dow2, iva1-iva5, mcc1, mcc2, mcc4,
mcc5, mcc7, med1, mou1, myb1, rec1, rec2, rev1, rog1, sig1-sig4, sur1,
wou1. On a station a card now rises about 100 m and lands about 400 m
out, and 29 of 32 are still in the air when their slots end at 9.9 s:
hidden from then, their smoke goes on until they rest, the last at 78 s.

## 5. Evidence

The unit tests (`effects::debris_gravity_tests`): the 1 g throw exact; a
burst of sixteen on a 1 g map alike under both rules tick by tick (every
card, every cloud, both cursors of the stream); a station card's draws
over `1024 × 0.299988` and its fall the map's; the mean card's arc `1/m²`
and peak `1/m³`; a station card's mover carrying on and shedding past its
slot, and reset by the next burst; a thrown part by the map's gravity.
The clips (a Mech destroyed on cue on spa3 and on out1, Enhanced and
Classic, `MERCS_DEBRIS_GRAVITY=one` against the column) and the standard
checks are in the lane's report (earlier test records).

## 6. Amendment (R17c, 2026-10-25): a rising card bounces off a roof

The owner, told that with the map's gravity cards rise through spa3's cave
roof (the mean card 100 m, a few over a kilometre): "Agreed, stop cards at
the roof, but do so for both enhanced and classic, as it reads as a bug
otherwise." Asked then whether a card should stop dead at the roof or
bounce: "Bounce actually. Gravity still applies on spa3 and other low
gravity maps, so a piece of debris hitting the ceiling should subsequently
come back down at the correct reflected angle." **A departure, both
presets, every map**, under **`RULE` version 78** (a placeholder; one byte
after R19s's 77). A stop at the roof was built first and replaced by the bounce
before anything recorded it; it is not kept.

**Neither build asks what lies above a mover.** The 16-bit tick
(`0x100150C7`-`0x100153AB`) makes one world query, the support at
`0x100186B1` (`0x100151AB`), behind its falling test (`0x1001518E`); it
calls neither the swept query (`0x10018CEC`) nor the projectile's object
walk (`0x10018AD5`), and its other calls are the node's, the integrator,
the coin, `0x1001572E` (three node calls), the reset and the trail. The
8-bit tick (`0x1000EF50`) asks the ground likewise (section 1's read).

**Built.** `mercs_sim::debris_roof::DebrisRoof::{Through, Bounces}`,
**Bounces in both columns** (`Rules::debris_roof`; the client's
`FlightRules`, handed to the pool by `EffectPool::set_debris_roof`, logged
as `debris roof:`). `MissionRuntime::step_effects` gives the pool a roof
query (`EffectPool::advance_under`): `debris_roof::underside`, a segment
against the scenery a shot stops on (every collider and polygon the world
installs, the remade sheets among them) through the step's spatial index,
a destroyed static gone, answering the fraction of the segment and the
unit normal of the face it entered by. Under `Bounces`, a mover that has
not landed this tick and whose underside rises casts its top's move, half
its radius above its origin (the ground is asked half a radius below it);
the nearest face it enters by from below, a face whose normal points down
and an entry past the segment's start, is the roof. The mover is carried
to where its top meets the face, then set `ROOF_CLEARANCE` (one unit, a
centimetre) clear of it along the normal, and **its velocity is reflected
about the normal** (`debris_roof::reflect`): the part along the normal
reversed and halved, as the 16-bit landing halves the vertical velocity it
reverses (`[0x100871B8] = 2`), the part along the face kept. A flat roof
flips the vertical speed and halves it, the horizontal speed kept; a
sloped face sends the card off at the mirrored angle. The spin is kept
and **nothing is drawn from the stream** at a roof: the landing's coin
(`random_mod(2)`, the second halving and the horizontal reversal) is the
ground's alone. It then falls at the map's gravity. The clearance and the
reflection together are the guard against a mover caught at a roof: it
leaves the face moving away from it and starting off it, so its next move
cannot enter the same face (the polygon test culls a face moved away from,
and the slab test finds no entry). A wall turns nothing; a volume the card
starts inside has no underside to meet. Cards, hidden cards past their
slots, thrown parts and wreck's pieces alike. The cast runs only while a
mover rises and only under the rule, and the pool counts every cast and
every bounce (`EffectPool::roof_tally`). `Through`, a new pool's default,
never asks, so a runtime that sets nothing (the soak, `mission_fight`) is
unchanged. Not drawing alone: a bounced card lands at other ticks, and each
landing tosses the simulation's coin, hence the byte. Lever:
`MERCS_DEBRIS_ROOF=through` (`original`, `before`, `off`) for both builds'
rise through, `bounce` (`bounces`, `roof`, `on`) for the column; either
makes a flight Custom against the other.

**The census, every map**
(`crates/mercs-app/tests/integration/debris_roof_census.rs`, ignored,
`MERCS_PRJ`): each of the 108 scenes assembled with its original world, at
every actor's start set on its ground (564 starts), four bursts of eight
from the mission's own pool and model radii at the map's gravity, through
and bounced, until every mover rests: 18,048 cards, 6,910,388 casts, 331
bounces. **12 scenes bounce a card**, the same twelve the stop met; at
every start where none met a roof the throw is exactly as before (every
resting place and the last rest asserted equal), so the other 96 scenes
are unchanged at their starts.

| scene (multiplier) | starts where a card met a roof / starts | bounces | cards seen sent back down | highest rise through, m | lowest highest rise bounced, m |
|---|---:|---:|---:|---:|---:|
| spa3scn1 (0.3) | 6 / 6 | 175 | 115 | 1,269.1 | 79.8 (the cave floor); 114.0 and 123.7 higher in it |
| rec1scn1 (0.8) | 8 / 10 | 79 | 72 | 66.9 | 13.6 |
| mcc2scn1 (0.8) | 2 / 12 | 20 | 18 | 66.9 | 13.6 |
| out1scn1 (0.7) | 2 / 10 | 19 | 14 | 99.9 | 41.2 |
| gra5scn1 (1.1) | 2 / 4 | 14 | 14 | 25.7 | 15.9 |
| out2scn1 (0.7) | 1 / 12 | 7 | 6 | 99.9 | 41.2 |
| out3scn1 (0.7) | 1 / 11 | 5 | 5 | 99.9 | 50.7 |
| dou1scn1, rec2scn1, sur1scn1 (0.8) | 1 each | 3 each | 3 each | 66.9 | 29.8 |
| sig2scn1 (0.8) | 2 / 12 | 2 | 2 | 66.9 | 66.9 (two cards met an overhang; the highest not lowered) |
| sol1scn1 (1.0) | 1 / 2 | 1 | 1 | 34.3 | 19.6 |

On spa3 four of the six starts are in the cave: there the highest card
turns back 80 m to 124 m up where it rose 1,269 m through the rock (a
little higher than a stop held it, 80 m to 99 m: a card meeting the
sloping vault is sent along it at the mirrored angle before it falls), and
cards bounce more often than they met the roof under the stop (175 against
122): a card can meet the roof more than once. The two starts on the open ground bounce 16 and 8 cards off
overhangs and keep their highest. The census asks only at the actors'
starts; anywhere else a card is thrown under scenery (a building's
overhang, a bridge, a box raised off the ground) it bounces the same way.

**The clips** (`MERCS_REVIEW_KILL=0@400` on spa3scn1, R17b's camera, 100
frames 36 ticks apart; the base build at this branch's launch, this build
under the column, and this build under `MERCS_DEBRIS_ROOF=through`):
through, the highest card is at y 14,629 by the clip's twentieth frame and
100,859 at its last; bounced, no card rises above y 9,618 (the vault, some
80 m over the floor the cards rest on at about 1,390), it is at 8,768 at
the twentieth frame, 4,447 at the seventieth and 1,066 at the last, 47
bounces over 44,124 casts; Classic bounces the same cards in the same
frames (48 bounces by its last, its AI's stream apart after). The lever's
`through` is the base frame for frame (0 pixels over 100 frames). In the
owner's Enhanced world (the remade sheets colliding under the ground
relief, his stage 12b flight's packages) the remade cave roof turns the
highest card back at y 12,199 (52 bounces over 43,830 casts by the last
frame), where the base's rises to 100,122.

## Consequences

- Every map not at multiplier one throws and drops its debris as both
  builds: on the stations a third as heavy and three times as fast, on the
  ground maps between 0.7 g and 1.2 g a little farther or shorter.
- On the low-gravity maps a card can vanish in mid-air when its 1,810
  ticks end, its smoke trail going on without it, as in both builds (on the
  stations most cards; on out1-out4 a few; on the 0.8 maps rarely).
- The movers' draws move with the throw, so a fight with debris in the air
  re-phases the AI's stream differently from before on those maps.
- Lever: `MERCS_DEBRIS_GRAVITY=one`, and every recording before 74.
- **From the amendment (section 6)**: a card, thrown part or wreck's piece
  rising into the underside of scenery bounces off it at the mirrored
  angle and falls, both presets, every map: in spa3's cave the debris
  stays in the cave, under structures elsewhere a few cards turn back
  short. Lever:
  `MERCS_DEBRIS_ROOF=through`, and every recording before 78.
