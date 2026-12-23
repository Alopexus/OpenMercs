# MASC

Status: **recovered whole from both Windows builds** (2026-12-23) and built, Classic's column from `RULE` version 148
([ADR 0319](../decisions/0319-a-pilots-masc-is-the-originals.md)). **Enhanced flies another rule**, MechWarrior
Online's ([ADR 0320](../decisions/0320-enhanceds-masc-is-mechwarrior-onlines.md)), in *Enhanced's rule* below; the rest
of this document is the original's. `mercs_sim::masc`.

**The first version of this document was wrong at its root.** It gave MASC the charge at object offset `0xDF4`:
1,810 ticks, 9.94 seconds, drained while active and recovered at a quarter of the rate. That charge is the **jump
jets'** and nothing else's ([the boost timer](boost-timer.md)). The mistake came from one long function: the
control update `0x1003A449` holds both, and the text *MASC malfunction.* was taken to name the timer 1,400 bytes
above it. *What was wrong*, below, lists each claim and what it really is. The file keeps its name because other
documents link to it: MASC has no timer.

## Source identity

- Simulation module: `mercsw.dll`, SHA-256
  `0E3D7CCCB004EB7DC9FF8F6E9935AE1A9A71DEE3A69E52DBFD1CF42543662376` (the 16-bit colour build), and the 8-bit
  build's `MERCSW.DLL`. Both hold the same rule; the 8-bit addresses stand after a stroke.
- Evidence type: `static`, every branch from the key to the drive read, and every reference to each of the four
  words below found by a sweep of the whole module.

| Word | Meaning | Written at |
| --- | --- | --- |
| `[0x100AD350]` / `[0x1008A2C0]` | MASC is engaged | the key `0x1003B9AF`, `0x1003B9DC`; the malfunction `0x1003B104` |
| `[0x100AD34C]` / `[0x1008A2BC]` | a press not spent yet | the key handler `0x10027437`; spent at `0x1003B989` |
| `[0x100AD374]` / `[0x1008A2E4]` | the clock at the last malfunction roll | `0x1003B074` |
| Mech `+0xE40 & 0x10` | this Mech has MASC | construction `0x10030216` |

The first three are words of the module and not of a Mech: there is one MASC switch in the game, the local
player's.

## Who has it

Construction (`0x100301AA`-`0x10030216`) walks the twelve critical words of every section and sets the flag for any
word in 7,000 to 7,049, the MASC family. **Nothing clears it.** No `and` anywhere in the module leaves bit `0x10` of
`+0xE40` out, and the critical-hit handler has no case for the family
([damage resolution](damage-resolution.md)). So a MASC slot shot away takes nothing from the pilot.

`+0xDF8`, which this document used to call MASC's rating, is the number of jump jets left.

## The key

`TOGGLE_MASC`, `v` in the shipped `GAMEKEY.MAP`. **It is a toggle**, not held: `INPUTW.MAP`, which binds the held
controls, does not name it. The handler stores a request and returns. The player's pass spends it
(`0x1003B97C` / `0x1002B1D3`), and that pass runs its lifecycle-2 arm only, so a press made while the reactor is
down or starting waits and acts when it runs.

| | Sound (`0x10007134`, volume 100, not placed) | The computer |
| --- | --- | --- |
| engaged | `0xDC` | line 31 with suffix 1: *MASC engaged* |
| disengaged | `0xDB` | **nothing**: the line is posted with suffix 0, and the poster returns at once on 0 (`0x10010ABD` / `0x1000B826`) |
| no MASC on the Mech | none | none; the message bar says *Not equipped with MASC.* for `0x16A` ticks |

The HUD draws `MASC` while the switch is set (row 23, `0x100698A6`). A shutdown leaves the switch as it is.

## What it does

The control update, each time it runs (`0x1003B01F`-`0x1003B16E` / `0x1002AB59`-`0x1002AC51`), after the drive's
target speed has been made from the throttle and halved and turned round in reverse:

```text
if a jump is commanded (the jets' key held on a Mech with jets):    skip all of it
if the walk cycle's current key does not raise actor[+0x80] bit 1:  skip all of it
the malfunction roll (below)
the drive's ramp = 90.5 ticks                       (90 in the 8-bit build)
if MASC is engaged and this Mech is the local player's:
    target speed = target speed / 2 + target speed  (1.5 times)
```

**The second gate is most of the rule.** Bit 1 of `actor[+0x80]` comes from the flag `0x010` on an animation key: the
sequencer clears it at every key boundary and raises it again from the key it reaches (`0x1000DC74`, `0x1000DCF7`).
A stride is six keys, and two carry the flag, the one after each footfall ([the `ANIM` format](../formats/anim.md)).
On the keys between, the target is the throttle's own. So the drive is pushed twice a stride and falls back twice,
and its half-second ramp smooths that into a steady gain:

```text
mean speed = (1 + 0.5 * 2/6) = 7/6 of the throttle's: about 17 % more, not 50 %
```

The flag is on the same keys in every Mech's cycle that was measured (below), in the walk, the run and the reverse.
Whether the authors meant a push from the planted foot or meant the gate for the ramp alone is not known. It is what
both builds do.

- **Turning** is untouched. The leg yaw's speed factor reads the ramped speed and is exactly 1 at every speed the
  game reaches ([articulated controls](articulated-controls-and-jump-jets.md)).
- **Heat** is untouched while it runs: the drive's heat follows the throttle (`0x1003B29D`), which MASC does not move.
- **There is no limit on how long it runs** but the malfunction.
- **With jump jets** the two share nothing. A jump commanded leaves MASC out for as long as the key is held, and the
  jets' charge is neither spent nor recovered by MASC.
- **The AI never uses it.** The one switch is read only for the local player's Mech, and nothing but his key sets it.
  In a network game each machine had its own.

## The malfunction

Inside the same two gates and before the speed (`0x1003B03F`-`0x1003B104` / `0x1002AB71`-`0x1002AC15`), for the local
player's Mech while MASC is engaged:

```text
if clock - last_roll > 181:                         more than a second
    last_roll = clock
    if random_mod(60) == 12 and not invulnerable and lifecycle == 2:
        message bar: "MASC malfunction." for 0x16A ticks;  sound 0xDA
        heat = heat + heat / 2                      (the 8-bit build adds a quarter)
        MASC is off
```

`random_mod` walks a fixed table of 127 numbers ([random](../../crates/mercs-sim/src/random.rs)), and **one** of them
answers 12 to 60 (entry 9, 30,612). So a malfunction comes about once in 127 rolls, not once in 60: some minutes of
running, more or less by what else draws from the table. Standing still rolls nothing, since no key is current. The
cost is half of the heat **the Mech carries at that moment**, so it is nothing to a cool Mech and a shutdown to a hot
one. The pilot can engage it again at once, and the next roll is still a second away.

## Measured here

`crates/mercs-session/tests/masc.rs`, on the archive, the original's rule:

**Who carries it.** 25 of the archive's 291 configurations, by construction's own test: the Fire Moth (eight), the
Executioner (five), three of `bhm`, two each of `tar` and `rfl`, and one each of `com00std`, `prg00std`, `ktf01afu`, the
Elemental's `ele00spc` and the aircraft `aero`. The Executioner is the one a scene flies that has jump jets too. No
section holds a MASC word past its counted slots, so reading the counted ones is reading all twelve.

**The push**, over ten strides at full throttle: 33.3 % of the ticks on each of the four chassis flown (`atlas`,
`executnr`, `firemoth`, `kitfox`; a key of 42 or 28 ticks).

**On flat ground** the mean speed is 1.1666 times the throttle's, against 7/6. **It surges with the stride**, and the
speed readout with it: a Mech the readout holds at 97 km/h swings between 108 and 120 with MASC on, ten km/h within a
second for the Executioner on Classic's ground. That is the original's, and Classic keeps it. **On `bet1scn1`'s hills**
(Enhanced's ground, at `RULE` 147), 25 seconds at full throttle from a standstill, the Executioner Prime (95 t, movement
4, jump 4):

| | MASC off | MASC on |
| --- | --- | --- |
| Ground covered | 287 m | 335 m |
| Mean speed, last ten seconds | 43.4 km/h | 49.7 km/h (1.14 times) |
| Fastest, last ten seconds | 46.7 km/h | 55.3 km/h |
| Nine tenths of the throttle's full speed after | 266 ticks (1.47 s) | 239 ticks (1.32 s) |
| Heat | 0.00 | 0.00 |
| The jets' charge | 1,810 | 1,810 |

Twenty-five seconds is two and a half times what the charge would have lasted. A Mech without MASC, and a MASC Mech
under Classic or under a recording's ruleset from before 147, step a pressed key bit for bit as none.

**In a net game** (`crates/mercs-server/tests/masc.rs`, two pilots, the prediction 30 ticks ahead, a snapshot every six
ticks): 606 snapshots agreed over twenty seconds, and one was corrected, the server's malfunction.

## What was wrong

| This document said | It is |
| --- | --- |
| MASC runs on the charge at `+0xDF4`, 1,810 ticks | the jump jets' charge: its selector reads the jets' key byte, `+0x1D` |
| the 452-tick crossing `0x10032ADC` is MASC's | the jump-jet helper: the jets' sound and effects |
| the accumulator `level * 3 / 512` a tick | the jets' heat: the jets left, times 0.0059, into the heat's input `+0xDC4` |
| the level or rating 3 at `+0xDF8` | the jump jets left; 3 is a diagnostic's |
| MASC sets the 90.5-tick ramp | every Mech's does, on the stride's flagged keys, MASC or none |

## What this project builds

`Masc::Original`, Classic's column from `RULE` 148 (Enhanced's at 147): all of the above, with the 16-bit build's half
for the heat, for every **pilot's** Mech (in a net game each pilot has his own switch, as each machine had).
`Masc::Absent`, Classic's column at 147 and every recording made before it, leaves the key dead.

- The drive here has no separate ramp for the target: it settles on its command over the same 90.5 ticks, and the
  command takes the factor. The mean is the same, 7/6.
- The invulnerable test is a cheat code's and is not built.
- In a net game the server rolls. A client's prediction carries the switch and the walk cycle's phase, which the
  server tells him, and never rolls for itself.

## Enhanced's rule

`Masc::Online`, `RULE` 148: MechWarrior Online's MASC, a departure on the owner's word. The figures, the reasons and the
mapping onto this drive are in [ADR 0320](../decisions/0320-enhanceds-masc-is-mechwarrior-onlines.md). In short, a tick
at a time, in the order the runtime takes them:

1. The MASC is seated on a pilot's Mech while every slot of it stands (`MissionRuntime::seat_masc`), with the mark its
   weight and technology give (`masc::tier`).
2. The drive: target times the mark's factor, rate times 2.75 or 2.5, the legs' turn times 1.25, unless a jump is
   commanded (`MechState::masc_acts`, `masc_boosts`).
3. The key's press flips the switch.
4. The gauge: +5 of 9,101 while on, -1 while off (ten seconds and fifty at 5,494 microseconds a tick), the warning as it
   reaches 6,826.
5. At 6,826 or over while on, and 91 ticks since the last: each leg's structure loses its share, one leg settled before
   the other is struck. A leg that gives way ends it: the switch goes off, and a press is not taken for 182 ticks.
