# ADR 0256: An AI Mech's reverse follows its walk cycle, as the original's does (both presets)

- Status: **Accepted**, 2026-12-08, **built, unflown**; `RULE` version 130
  (no byte: RULE 124's byte gains the value 2). **A recovery in both
  presets.** The orchestrator's scope after lane r-backdelay's read; the
  owner can say no with the lever.
- The owner (checklist 5, D3, after flying RULE 124 in `sig2scn1`): "Seems
  to be good, but we should recover that if we can also." ("That" is the
  original's delay: its Mech drives forward until its walk cycle reaches the
  reverse node, where RULE 124 as built reversed at once.)

## Context

[ADR 0246](0246-an-ai-mech-backs-away-in-the-charge-and-the-unstick.md)
(RULE 124) set an AI Mech's reverse input from arms 8 and 10's reverse byte
and stood in for the gait's delay: the drive reversed on the update the byte
was set and went forward on the update it cleared. Lane r-backdelay read the
mechanism in both builds (`<lane-notes>\wr7-r-backdelay.md`) and modelled
it over the archive's key arrays (`testfig.py`, `window.py`).

**The mechanism** (16-bit addresses; the 8-bit build has the same code):

```text
0x10062FDF, 0x100630BC   arms 8 and 10 set the drive byte +0x30; 0x10063294 their teardown clears it
0x1003AA98 -> 0x10028AC8 every control update: the gait selector. Throttle at or below 33/2048: requested -1,
                         rate 0. Else rate 1/2/3 by band (3 = fast, requested 1); rate clamped to 2 if +0x84 == 2;
                         byte set: requested +0x88 = 2. The +0x88 -> +0x84 copy is raw class 4's only.
0x1000D2C0               the sequencer task, once a main-loop iteration for every object (0x10047370 ->
                         0x1005E7D4 -> 0x1005F169), after the control update in the frame
0x1000D674 -> 0x1000DD80 an inactive cycle activates when +0x88 or +0x84 is not -1, sets +0x94, nothing else
0x1000D828               key -1 -> key 0, +0x14 = 0, +0x84 = 0, and key 0's sequence runs in the same call
0x1000D862               one sequence a key expired (JEQ, JCHG, JSTOP, TARGET/FROM search, LOOPCOND/LOOPUNC, END)
0x1000DC68               the retarget writes +0x84 = want (the reverse node: TARGET 2 at key 20, landing 21 or 22)
0x1000DD44-0x1000DD74    END with +0x88 == -1: inactive, +0x84 = -1
0x1003AFF2               +0x84 == 2 and a nonzero command: speed / 2.0 * -1.0  (8-bit 0x1002AB49)
8-bit: sequencer 0x10008F10 (restart 0x10009297, retarget 0x100094D5, END 0x10009564), selector 0x1001CCE0,
tempo 0x10009770; the archives' 46 key arrays and all 112 bindings are identical in both builds.
```

So the byte asks for the reverse gait, and the drive turns round only when
the cycle's own walk through the key array reaches state 2. From a run (a
charging Mech at full throttle is running) the cycle first goes back to the
walk segment. **The window, at full throttle** (the model, 1,200 phases):
Kit Fox 66 to 242 ticks from a walk, 197 to 364 from a run; Jenner 108 to 309
and 258 to 449; Fire Moth 95 to 271 and 198 to 365; Mad Dog 98 to 362 and 211
to 462; Centurion and Atlas (`GARGANIM`) 141 to 405 and 254 to 505; Warhawk
400 to 741 from a run. Inside it the Mech drives flat out at its target. A
byte that clears before the node never reverses the Mech; one that clears
after it leaves the Mech backing away until the reverse loop exits (137 ticks
for a Kit Fox from a seated start, 180 to 399 for others).

## Decision

`AiBackoff::Cycle`, **both columns**, 124's byte value 2; 1 (`Reverse`) is
now RULE 124 as built, the reverse at once.

- **`mercs_sim::animation::GaitCycle`** is the task as it bears on the gait,
  integers only (key, ticks left, active, current and requested gait, rate,
  key duration), beside the evaluator whose `sequence` it calls: the
  activation, the restart from key -1, one sequence a key expired, the END.
  `GaitCycle::new` refuses a key array with no TARGET-2 key.
- **`MechState::gait_cycle`** holds it; `mercs-assets` fills it from
  `chassis_animation::animation` (keys, period on `TSK` binding 0) for every
  Mech it builds. It steps **after the drive** every update, the selector
  first (`classic_select_gait` over the ramped throttle and the byte), as the
  task walk follows the control update: a node reached on update n reverses
  the drive on n+1.
- **`MechState::reverse_by_cycle`**: the runtime sets it every AI update
  under `Cycle`; the drive then reverses on the cycle's gait (both drive
  sites, `step` and `commanded_speed`). Raw class 4 reverses on its movement
  mode as before. An actor with no cycle never reverses under 130.
- **AI actors only.** The player's own reverse is the same code in the
  original but changes what he feels at the controls; it is left as it is
  (`reverse_by_cycle` false), and asked (below).
- The state is the simulation's: deterministic, from the ramped throttle and
  the byte, the same on a server and in a replay. No `classic_*` function
  changed.

**Lever**: `MERCS_AI_BACKOFF=cycle` (or `gait`, `original`) the rule;
`at-once` (or `now`, and every word that meant RULE 124 before: `reverse`,
`back`, `on`) RULE 124 as built; `forward` (or `off`, `charge`) the rule
before 124, no reverse at all. Any value against the column makes a flight
Custom; the session's log line names all three. A career saved before 130
that stored the reverse at once (both columns' from 124) takes the cycle's
and keeps its preset; a recording made before 130 replays as flown.

## What is recovered and what is not

- **Recovered**: the forward window before the reverse and the hold after
  the byte clears, per chassis, from the archive's own keys and periods; the
  reverse clamp's normal tempo while reversing; no reverse for a resource
  with no reverse node.
- **Not**: the original's frame step. It advances the task by its frame
  delta (2 or 3 ticks, one key a call at most); the simulation steps 1 tick,
  which moves a window by up to about 4 ticks. The phase of a given original
  flight: the window depends on the whole walking history since spawn, so it
  is reproduced in distribution, not tick for tick. The player's delay (not
  built; his question).

## What it does

**The test against the read's model** (`mercs-assets` integration,
`walk_cycle_reverse::an_ai_mechs_reverse_waits_for_its_walk_cycle`, archive):
a Mech seated at rest at full throttle, the byte set at update 1000, cleared
400 updates after the node. Every figure equals `testfig.py`'s:

| Chassis | Forward window | Reverse held after the byte clears |
| --- | ---: | ---: |
| Kit Fox (`KITFANIM`, P37) | 290 | 137 |
| Jenner (`JENNANIM`, P42) | 315 | 295 |
| Fire Moth (`FIREANIM`, P37) | 319 | 212 |
| Centurion (`GARGANIM`, P55) | 473 | 180 |
| Mad Dog (`MADDANIM`, P55) | 430 | 399 |

The Kit Fox's gaits: walk at 2, run at 86, walk at 1094, reverse at 1290,
walk at 1827; its drive slows from 1291 and speeds up again from 1828. Under
RULE 124 as built it reverses at 1000.

**Three ways** (the player standing, Enhanced; `kitfox_closing.rs` with
`MERCS_KF_BACKOFF`; forward is the rule before 124):

`sig2scn1` (`kf_series`):

| | Kit Fox least | inside 30 m | Fire Moth least | inside 30 m | contact samples |
| --- | ---: | ---: | ---: | ---: | ---: |
| forward | 12.3 m | 4.0 s | 11.4 m | 4.0 s | 0 |
| at once (124) | 103.6 m | 0.0 s | 15.1 m | 1.8 s | 1 |
| cycle (130) | 145.6 m | 0.0 s | 40.3 m | 0.0 s | 10 |

(Under 130 the fight takes another course: the Kit Fox's last sample in
attack is at 111.8 s, the Fire Moth's at 289.8 s.)

The 108 scenes (`kf_reach`, 6 minutes):

| | forward | at once (124) | cycle (130) |
| --- | ---: | ---: | ---: |
| AI Mechs attacking an actor | 115 | 115 | 114 |
| least distance under 30 m | 57 | 23 | 22 |
| a stretch of 3 s or more inside 30 m | 38 (24 scenes) | 13 (11) | **16 (12)** |
| a stretch of 10 s or more | 20 | 1 | 2 |
| time inside 30 m (on the player) | 829 s (664) | 136 s (84) | 137 s (70) |
| of it in arms 8 and 10 | 513 s | 47 s | 52 s |
| time in contact | 74.1 s | 3.3 s | **32.3 s** |

**The delay gives back contact, not closeness**: the time inside 30 m is
the same as RULE 124's, but the time in contact rises from 3 to 32 s, under
half the forward drive's 74 s. A Mech
that drives on at its target for one to three seconds after a touch rams
again before it backs away. It is the original's behaviour and what he asked
to recover; it is also the thing he first complained of. The lever puts 124
back.

**His recordings** (`sig2scn1`, moved on to 130 with 124's byte 0, 1 and 2,
replayed headless; the mission's `COLLISION` lines, the actor traces' plan
distance):

| | `COLLISION` lines | Kit Fox inside 30 m (least) | Fire Moth inside 30 m |
| --- | ---: | ---: | ---: |
| `204124` forward (as flown, 133 of 133 checkpoints) | 6 | 6.8 s (12.7 m) | 5.1 s |
| `204124` at once (drifts at 22.0 s) | 0 | 0.0 s (39.1 m) | 2.7 s |
| `204124` cycle (drifts at 23.0 s) | 4 | 0.0 s (48.6 m) | 1.8 s |
| `204621` forward (as flown, 113 of 113) | 23 | 26.7 s (12.4 m) | 4.3 s |
| `204621` at once (drifts at 14.0 s) | 0 | 0.0 s (110.7 m) | 0.0 s |
| `204621` cycle (drifts at 15.0 s) | 0 | 0.5 s (29.2 m) | 0.0 s |

His two flights of 2026-12-08 (`035351`, `035827`, flown under 124) match
every checkpoint under all three: no AI Mech entered arm 8 or 10 in either,
so 130 changes nothing there. The cycle's drift comes a second after the
reverse at once's, the window. A replay of fixed inputs, not a flight.

## Actors with no walk cycle

A census over the 108 scenes (`kf_reach`'s `BYTE` lines, RULE 124 as built):
87 AI actors hold the byte at some time. Six have no cycle: four raw class 4
tanks (`tankc`, `bet5scn1` three, `mcc7scn1` one), which reverse through
their band helper as before; one class 3 SAM site (`wol2scn1`), which has no
drive; and **one class 5 aircraft, `bet5scn1`'s `aircrfta` (ai 6), which
held the byte 8 s in its unstick and reversed under 124. Under 130 it does
not reverse: it drives forward through its unstick at its target**, as both
builds' does. No class 1 actor lacks a cycle.

## What a watcher sees

The client's legs run their own copy of the same machine
(`chassis_animation::ActorAnimation`) from the same ramped throttle and the
same byte. Under RULE 124 as built, a charging Mech's legs kept walking or
running forward for the cycle's window while the Mech already slid backward.
Under 130 the motion follows the same cycle, so legs and motion agree to
within the client's frame step and its one-call-earlier revive (a few ticks,
and a phase that can drift over a long fight). Feeding the client the
simulation's gait would mean replacing `ActorAnimation`'s own gait state for
AI actors: more than a few lines, and not built.

## The question for the owner

The player's reverse. The original runs the same code for him: from a run at
full throttle his Kit Fox would drive on 197 to 364 ticks (1.1 to 2.0 s)
after he presses reverse, an Atlas 254 to 505 (1.4 to 2.8 s); from a walk
66 to 242 (0.4 to 1.3 s) and 141 to 405 (0.8 to 2.2 s). Here he reverses at
once. Recover it for him too?
