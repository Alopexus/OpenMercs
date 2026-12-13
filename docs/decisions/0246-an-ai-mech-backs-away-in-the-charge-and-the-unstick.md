# ADR 0246: An AI Mech in the charge or the unstick backs away as the original's does (both presets)

- Status: **Accepted**, 2026-12-07, **built, unflown**; `RULE` version 124 (one
  byte after 123's). **A recovery in both presets**: both builds' Mech walks
  backward from its target in manoeuvres 8 and 10, and ours drove forward at
  it. The orchestrator's decision after lane r-standoff's read (a recovery is
  the original's behaviour, as rules 118 to 120 were); the owner is told and
  can say no.
- The owner (checklist 4, `sig2scn1`, build `wr5-1-1ecd2d34`): "the kit fox
  seems to charge directly into the player's mech, so we might want to apply
  the 30m circling rule that we applied to dead-eye to all AI mechs to keep
  them from piloting like idiots (though part of the problem may be the kit
  fox's limited torso twist [...] the kit fox should still be keeping a
  minimum, distance from it's target)."

## Context

**Measured** (lane d-kitfox, `<lane-notes>\wr6-d-kitfox.md`; both of his
flights replayed on the flown exe, every checkpoint matched): the charge is
manoeuvre 8 and the unstick, manoeuvre 10, both driving forward flat out at
the target. In his flight `204621` the Kit Fox touched him twenty times
between 80.3 and 107.0 s. Over the 108 scenes, the player standing, 40 of
116 attacking AI Mechs stayed inside 30 m of their target for 3 s or more,
529 of their 855 s inside 30 m in arms 8 and 10. Taking the two arms away
turned it off (the Kit Fox's least distance 12.3 m became 101.6 m). The
torso twist costs the Kit Fox shots; it does not make it charge.

**Read in the original** (lane r-standoff, `wr6-r-standoff.md`, both builds):

```text
16-bit 0x10062FDF, 0x100630BC   arms 8 and 10's init: drive[+0x30] = 1   (8-bit 0x10049544, 0x100495F6)
       0x10063294               their shared teardown: drive[+0x30] = 0
       0x1003A449 -> 0x10028ABB the class-1 control update calls the gait selector every update;
       0x10028BA5               movsx drive[+0x30]: requested gait +0x88 = 2 (reverse)
       0x1000DC68               the walk cycle carries +0x88 into +0x84 at its reverse node
       0x1003AFF2               +0x84 == 2 and a nonzero command: speed / 2.0 * -1.0  (8-bit sar 1, neg 0x1002AB49)
```

The legs keep steering at the target (the yaw rule reads the bearing, not
the direction of travel), so **the Mech walks backward from its target at
half speed, still facing it**, until the arm ends: arm 8 on contact or after
10 to 20 s, arm 10 after its 1,448 ticks. Arm 10's init does not set the byte
on a second attempt while the Mech is still against world geometry
(`0x1006308F`), which this project already had (`manoeuvre::initialise`).

This project kept the byte on the manoeuvre
(`ManoeuvreState::reverse_direction`) for its two other readers (the
avoidance pass at `0x10064437` and the forced-unstick guard at `0x1006546B`)
and never set the AI's reverse input. Its own document's sentence "for raw
class 1 it sets a state nothing then reads" missed the walk cycle's writer.
**So the ramming is not the original's: it is a recovery this project lacked.**

## Decision

`Rules::ai_backoff` (`AiBackoff::{Forward, Reverse}`), **Reverse in both
columns**; byte 0 forward, 1 reverse. `mercs_sim::ai_backoff`;
`MissionRuntime::ai_backoff` (default `Forward`, so every harness and the
soak are unchanged).

**What**: in `run_combat_manoeuvre`, on every update of an arm that writes
its drive, `input.reverse` is the manoeuvre's reverse byte under the rule;
`tear_down_manoeuvre` clears it (`0x10063294`). The drive already halves and
negates a Mech's command under reverse (`movement::classic_reverse_command`),
and the yaw rule steers the legs at the target as before. Only arms 8 and 10
set the byte, and only the Mech tables list them, though arm 0's request
reaches arm 10 for any class with an arm 0: a raw class 4 actor reverses through
its band helper, as both builds' does.

**Not at a place beside a ground vehicle's path** (`RULE` 116, ADR 0237): a
charge or an unstick at a vehicle a path task carries walks to the place,
and a reverse there would walk it backward from the place. That rule is a
departure above the recovery and keeps its legs.

**The gait's delay is stood in for, not recovered** (until `RULE` 130:
[ADR 0256](0256-an-ai-mechs-reverse-follows-its-walk-cycle.md) recovers it,
the drive reversing on each Mech's own walk cycle; what follows is 124 as
built, `MERCS_AI_BACKOFF=at-once`). The original's Mech
keeps walking forward until its walk cycle reaches the reverse node
(measured for the player at 1 to 445 ticks; a Jenner's key layout predicts
about 378), and keeps reversing after the teardown until the cycle comes
round again. The simulation carries no walk cycle: the evaluator
(`mercs_sim::animation`) is driven by the client from the archive's `ANIM`
keys, for the picture and the footsteps. So the drive reverses on the update
the byte is set and walks forward on the update it is cleared, which is what
the player's reverse already does (`movement.rs`, a labelled divergence).
Recovering it would mean carrying each chassis's `ANIM` key state machine
into the simulation and stepping it for every actor; nothing here measured
that the window matters beyond the first metres of a charge.

`MERCS_AI_BACKOFF=forward` (or `off`, `charge`) puts the forward drive back
and makes a flight Custom. A recording made before 124 decodes forward and
replays as flown.

## What it does (the player standing, Enhanced, with RULE 125)

**`sig2scn1`, the session harness** (`kitfox_closing.rs`'s `kf_series`,
lane d-kitfox's test, the player standing; before is d-kitfox's run):

| | Least distance | Inside 30 m | Contact samples |
| --- | ---: | ---: | ---: |
| Kit Fox, before | 12.3 m | 4.0 s (all in arm 10) | 0 |
| Kit Fox, RULES 124 and 125 | **103.6 m** | **0.0 s** | 0 |
| Fire Moth, before | 11.4 m | 4.0 s (arms 4, 8, 10) | 0 |
| Fire Moth, RULES 124 and 125 | 15.1 m | 1.8 s (arm 1's siege 1.6 s) | 1 |

The player standing lives longer: the AI's last sample in `attack` moves
from 146.6 to 245.4 s.

**His two flights** (`<flight-runs>\fleet-e-sig2scn1-20261207-204124`
and `-204621`), the recordings' rulesets moved on to 125 and replayed
headless on this branch's client. Moved on with both rules off, every
checkpoint matches (133 of 133, 113 of 113). With RULE 124 they drift at
22.0 and 14.0 s, the Fire Moth's first unstick; RULE 125 alone changes
nothing in this scene (both Mechs fly 150 m records). Contacts are the
mission's `COLLISION` lines with the AI Mech nearest:

| | Contacts with him | Inside 30 m | Least |
| --- | ---: | ---: | ---: |
| `204124`, Kit Fox, before / after | 3 / **0** | 6.8 / **0.0 s** | 12.7 / 39.1 m |
| `204124`, Fire Moth, before / after | 3 / **0** | 5.1 / 2.7 s | 13.2 / 14.6 m |
| `204621`, Kit Fox, before / after | 20 / **0** | 26.7 / **0.0 s** | 12.4 / 110.7 m |
| `204621`, Fire Moth, before / after | 3 / **0** | 4.3 / **0.0 s** | 12.5 / 82.2 m |

A replay of fixed inputs, not a flight: after the drift his recorded inputs
fly a different fight. Neither AI Mech dies in the moved replays (both died
in his flights); in `204621` the Fire Moth, now kept off, opens 59 weapon
cycles against 10 and he takes 822 armour and 34 structure against 349.

**The 108 scenes** (`kf_reach`, the player standing, 6 minutes, Enhanced):

| | Before | RULES 124 and 125 |
| --- | ---: | ---: |
| AI Mechs attacking an actor | 116 | 116 |
| least distance under 30 m | 60 | 24 |
| a stretch of 3 s or more inside 30 m | 40 (25 scenes) | **13 (11 scenes)** |
| a stretch of 10 s or more | 20 | 1 |
| time inside 30 m (on the player) | 855 s (678 s) | **137 s (84 s)** |
| of it in arms 8 and 10 | 529 s | 47 s |
| time in contact | 74 s | **3 s** |

By arm after: 1 6 s, 4 12 s, 5 41 s, 7 29 s, 8 26 s, 10 21 s (before 91,
96, 45, 90, 187, 342). Of the 13 left, the arm holding most of each one's
time inside 30 m is the jump attack (5) for 4, the reposition (7) for 3,
the charge (8) and the unstick (10) for 2 each, the siege (1) and the
jump-and-shoot (4) for 1 each. Two of the 13 were not on the before list
(`iva3scn1`'s Jenner, `lut1scn1`'s Executioner): their fights took another
course.

## What is left, for the owner's minimum distance

Not built (his decision after he has flown this). A rule keeping an AI Mech
off its target would have to cover: the jump attack (arm 5, which lands
where it lands), arm 7's reposition point (planted round the actor, which
can sit next to the target), the forward window of the gait the original
has and this port does not model (a few metres at most at a charge's
start), arm 10's second attempt against world geometry (forward by the
original's own rule), arms 2 and 3 (a 55 m standoff, given up inside a
speed-scaled range), and arm 6's ram.

## Not measured

- Classic's column flown (both columns take the rule; the measures are
  Enhanced's).
- Whether an AI Mech's walk cycle reaches the reverse node as the player's
  does (inferred from the shared control update, not seen in a reference run
  of an AI actor).
- Which contact kinds force arm 10 (r-standoff: not established).

## The tests

`mission_runtime::tests::an_ai_mech_backs_away_in_the_charge_under_the_rule`:
the hostile 200 m from the standing player in arm 8 reverses on all 900
updates, backs away, faces him within 5 degrees, at 0.45 to 0.55 of the
forward speed; the teardown clears the reverse; under the rule before it
closes; at `RULE` 116's place it does not reverse.
