# ADR 0325: A fighter or a helicopter without its engines comes down (RULE 153)

Status: built, unflown (2026-12-23; the helicopters 2026-12-24, before the version was released, so it keeps its
number). `RULE` version 153, **Enhanced's column alone, decided 2026-12-23**: Classic's craft hang, as the original's.
One byte appended after 152's, `Rules::engine_loss`, 0 `Hovers`, 1 `Crashes`.

## The report

A player: "Pirate Aerotech on SIG1CAM1 can have its engines destroyed and then it just hovers in place. Engine
destruction on an aerotech fighter in atmosphere should cause them to crash into the ground shortly after and be
destroyed."

## What happens, measured

An aircraft's sections are a Mech's, and its engine parts are tagged as its legs. The first leg to go throws the part
and writes the drive multiplier (`+0xDE4`) as `0.0` (16-bit `0x1003674F`); the topple after it is
raw class 1's alone. Class 2's rule then replaces the height with `MGEO` field 0 on every update (`0x1003980F`) and
class 8's controller holds its own (`0x100090A7`). So both builds leave the craft where it stopped, alive, until
somebody shoots it again. This project did the same. One leg emptied at 10 s, 80 s flown:

| Fighter | Scene | Before | Height |
| --- | --- | --- | --- |
| `AIRCRFTC` ("Pirate Aerotech"), class 8 | `big1scn1` | stops and hangs | 74 m |
| `AIRCRFTQ` ("Wolf Aerotech"), class 2 | `buz1scn1` | stops within 9 s and hangs | 188 m |
| `STUKA` ("DC Fighter"), class 2 | `mcc5scn1` | stops within 9 s and hangs | 44 m |

One still waiting to be sent flew on round its circle (ADR 0087) without them.

**SIG1CAM1's own "Pirate Aerotech" is another thing**: a building in the archive's sense (`SIG1ARE2`, 25 hit points)
flown along a scripted path. It has no engines to lose; the hit that empties it blows it into its seven pieces, which
fall. The fighter that hangs under that name is `BIG1CAM1`'s.

## The decision

Under `Crashes`, a fighter (raw class 2 or 8, smaller than a DropShip) with no drive left is let go, as ADR 0057 lets
go of a wreck killed in the air. It keeps the speed it had, falls by the map's gravity with its nose dropping along
its path, and steers and fires no more. Where it meets the ground, a building or another craft it is destroyed: its
death's blast and burn, and the whole of it thrown apart, as any wreck that comes down. The kill is that of whoever
damaged it last when it lost the engine. Killed on the way down, it is its killer's.

**Measured after** (each fighter loses its left engine 40 s in; heights over the ground under it):

| Scene | Fighters | Height when hit | Seconds to the ground | Metres flown on |
| --- | --- | --- | --- | --- |
| `big1scn1` | 3 `AIRCRFTC` | 43, 40, 245 m | 3.1, 3.1, 6.8 | 113, 109, 254 |
| `buz1scn1` | 4 `AIRCRFTQ` | 164, 219, 195, 174 m | 4.7, 7.5, 6.3, 6.5 | 176, 280, 237, 241 |
| `dow2scn1` | 1 `AIRCRFTC` | 7 m | 1.2 | 18 |
| `mcc5scn1` | 1 `STUKA` | 39 m | 3.3 | 122 |
| `out2scn1` | 4 `AIRCRFTC` | 67, 69, 47, 65 m | 4.3, 4.3, 3.7, 4.6 | 185, 185, 152, 165 |
| `wol2scn1` | 2 `AIRCRFTC` | 42, 38 m | 2.6, 2.5 | 71, 68 |

All fifteen came apart where they landed and were credited to the pilot who shot the engine off, those still powered
down and circling included.

- **In an atmosphere alone.** A map of less than half a g is in space: the three stations (0.30 g), and no other of
  the archive's 68 planets, whose least is 0.7. There a fighter without its engines hangs as before.
- **Every fighter**, the player's hired one too, whether he circles the player or answers a craft that came after him.
  His lift over the ground goes with his engines: over `gra4scn1`'s hills he had come to rest on it, 158 m up.
- **Not the DropShips**, which hang the same way when they lose their engines (`DROPA`, `DROPZ`): decided. The player
  defends one in `sig3scn1` and `sig4scn1`.

## The helicopters (2026-12-24)

A helicopter is raw class 5 (`is_helicopter`: that class, drawn clear of its support; the class's submarines are not).
The scenes place eleven, all `AIRCRFTA`, on six maps. It hovers because its frame rests on the ground 100 m under its
model, and an engine lost left it there, alive.

It is let go as a fighter is, with three differences: it has no wings, so its level speed halves every second; its nose
stays level; and its body turns, faster the faster it falls, up to 220 degrees a second, one way for the left engine and
the other for the right. The spun rotor runs down over its five seconds from the moment the engine goes, not from the
death (`MissionRuntime::rotor_runs_down`), on a co-op guest's screen too. Classic's flipbook cycles on, as ever.

| Scene | Helicopters | Height when hit | Seconds to the ground | Metres flown on | Degrees turned |
| --- | --- | --- | --- | --- | --- |
| `bet1scn1` | 1 | 100 m | 4.8 | 29 | 541 |
| `bet2scn1` | 1 | 100 m | 4.5 | 0 | 476 |
| `bet5scn1` | 3 | 100 m | 4.5, 4.6, 4.6 | 29 | 476 to 488 |
| `iva2scn1`, `iva4scn1` | 2 each, waiting | 100 m | 5.1 | 0 | 476 |
| `sur1scn1` | 2, waiting | 100 m | 5.1 | 0 | 476 |

All eleven were destroyed on the ground and credited to the pilot who shot the engine out.

**How the engine is lost.** The helicopter's rotor blades carry no section and its tail rotor is part of the centre
torso, whose loss destroys it at once. Its engine sections, the legs, have no part of the model: of 2,916 level shots
through it from every side none struck one, and splash does. The fighters of `AIRCRFTC`'s, `AIRCRFTQ`'s and `STUKA`'s
models are the same.

**What it does to the missions.** Each of the six scenes was flown for 400 s with the helicopters left alone, crippled
at 40 s under each rule, and killed at 40 s. No scene's order needs a placed helicopter to live or to arrive.

| Scene | The helicopters' part | Crippled, before | Crippled, now |
| --- | --- | --- | --- |
| `bet1scn1` | an optional hidden record destroys it; other records wait for that | it hung, and six records stayed open | they complete, as when it is shot down |
| `bet2scn1` | an optional hidden record destroys it | it hung, and the record stayed open | it is met; the mission ends as it did |
| `bet5scn1` | one enemy group of three | they hung | destroyed |
| `iva2scn1`, `iva4scn1`, `sur1scn1` | wait, powered down, until their group is sent | they hung | destroyed; the mission goes on the same |

**The rescue helicopters of `wol1scn1` and `bet4scn1` are not touched**: each is a building in the archive's sense, 500
hit points on a scripted path, as `SIG1CAM1`'s "Pirate Aerotech" is. It has no engines to lose. Destroyed, it goes to
pieces, which fall. Shot down 40 s in, `bet4scn1`'s fails its record and with it the mission in the same second;
`wol1scn1`'s fails its record, an optional one, and the mission goes on.

## To put the earlier behaviour back

`MERCS_ENGINE_LOSS=hovers`, or `Rules::ENHANCED`'s `engine_loss`.
