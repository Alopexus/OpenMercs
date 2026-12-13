# ADR 0068: The AI steers round an obstacle at its speed (Enhanced)

- Status: **Built**, 2026-10-21, wave 5's R10; unflown. The number is a
  placeholder until integration, as is `RULE` version 50 (the branch's 47,
  renumbered at the pick after G11's 49). **Enhanced only**: Classic, every recording made
  before the version and `MERCS_AI_STEERING=recovered` keep the recovered
  pass.
- Builds on [ADR 0048](0048-ground-relief.md) section 17 (L10: the AI's
  ground-following probe, `RULE` version 37) and
  [ADR 0065](0065-spa2s-drop-finished-and-the-ai-on-its-map-s-gravity.md)
  (G9: every AI actor on its map's gravity, which moved every AI before
  this was measured).

## Context

The owner's Q12 of stage 7, on L10's probe for Dead-Eye on tra3: "Keep it,
but we may still need to improve upon it further as Dead-Eye still slows
down and struggles a bit at the lip that had him stuck previously.
Navigating around it while maintaining full speed would be much better."
His Q21, on bet4: "the hostile vehicles within the city are terrible at
navigating around the buildings currently, so the pathing improvements that
we have planned for Dead-Eye may benefit this scenario as well for the AI
mechs and vehicles of the game generally." His Q1 of stage 8 (the AI on its
map's gravity): "All feels right."

## Measured first, on the head

His stage 8 flights (`wave5-stage8-e-tra3scn1-20261020-211643` and its four
siblings; `wave5-stage8-e-bet4scn1-20261020-212801` and `-215349`) replayed
with no window by the client's ignored `r10_steering_tests`, every checkpoint
matching (73 of 73 on tra3, 101 of 101 on bet4), the tra3 flights run on past
their end to 180 s with the player idle (each ends soon after Dead-Eye meets
the lip). Every AI actor is traced tick by tick: its speed, throttle and turn,
what its avoidance pass has cached and of what kind (an actor, a structure's
box, a surface, a relief tile), each probe's recovered hit and the hit the
pass was handed (L10's ray's where it replaced it), contacts with the world
and what stands there, stalls (half throttle or more a whole second with the
reactor running, under 3 m moved), turn-backs (two seconds or more moving
away from its working target more than 50 m off) and each change of its
working target. Dead-Eye's route and bet4's vehicles' are the same in every
flight of a map (they do not depend on the player's walk), so each map is one
case.

| actor | avoiding | its mean speed (cruise) | at the crawl | world contacts | stalled | goals |
| --- | --- | --- | --- | --- | --- | --- |
| Dead-Eye, tra3 | 43.3 s in 2 episodes | 5.0 m/s (11.9) | 16.4 s | 21 | 0 of 110 s | Nav Alpha at 106.5 s |
| SRM Carrier, bet4 | 57.7 s | 1.9 m/s (6.0) | 30.8 s | 35 (16 at a building) | 0 of 47 s | 163 m off at 101 s |
| Armored Scout, bet4 | 7.0 s | 0.0 | 6.5 s | 1,314 | 94 of 94 s | 389 m off at 101 s |

**Cause, per case** (each shown by the trace; the controls below):

- **Dead-Eye** meets a dune face at 26 s and tra3's lip at 55 s. Every
  refresh whose straight probe is blocked writes the recovered crawl, a
  quarter throttle (`1/256` against `1/64`), and the 90 ticks after write
  nothing, so it stands; once the straight probe clears, the pass hands the
  steering back with the obstacle still cached and the pursuit turns him
  straight at Nav Alpha, behind the face, for the next 90 ticks; the refresh
  after is blocked again. A one-second cycle (`seconds.tsv`: crawl 180, 1,
  179, 3 ticks a second; bearing error -55, -17, -55), at 4.5 to 5.7 m/s.
  At the lip each turn-back ends in the face (contacts 2-3 a second, speed
  0.02 m/s).
- **The SRM Carrier** meets a building's corner at 47 s. The recovered side
  turned it **toward the building's centre** and into its side (contacts at
  49-50 s), then the same crawl and turn-back cycle carried it 60 m along
  the face in 44 s.
- **The Armored Scout** is pushed out of the building it spawns in at 6.4 s
  (below) and stops 14.8 m short of the next one, pressing it at full
  throttle for the rest of the flight. Its probe (halved for a vehicle,
  floored at 15 m, from its centre) reaches 14.75 m at its heading of 190.6
  degrees and its own swept reach is its 14.8 m collision radius: the pass
  never sees the wall it presses.
- **The level cast can miss the slope it climbs**: on one approach to the lip
  (an Enhanced run) the cast from Dead-Eye's feet met nothing ahead where
  L10's ray found the wall 49 m off (`ticks.tsv`: `49m:->surface65544`);
  L10's ray runs only behind a walkable hit, so it never ran and he walked
  into the lip. Why the level cast misses there is not established.

## The recovered steering, read in both builds

Python and capstone, nothing committed. **The 16-bit pass** is
`0x100643E1`-`0x10064805`: the gates (`+0xDB8` zero; no side and throttle
zero; `+0x30` reversing), the cadence against `[0x100A663C]`, the lookahead
(`|v|/7.7`, halved unless class 1, floored at 0.3), four probes built by
`0x1006484C` and walked by `0x10018AD5`, the dismissal `0x10064806` (support
kind and `normal.y >= 0.766`, or category `0x50`), the side by `0x10064A18`,
the sum clamped by `0x10064B24` and negated into the drive yaw, the throttle
`0x3C800000` (1/64) or `0x3B800000` (1/256) when a probe past the first was
cast, class 6 zeroed, the next refresh 10, 181 or 90 ticks. **The 8-bit
build's** is `0x1004A330`-`0x1004A670`, the same rule in 16.16 (probe builder
`0x1004A6C0`, dismissal `0x1004A680` against `0xC41B`, side `0x1004A860`,
clamp `0x1004A930`, throttle `0x400` or `0x100`, lookahead divisor `0x7A120`
over the speed's octagonal approximation, floor `0x4CCC`). **Vehicles and
Mechs share it**: the class only halves the lookahead (all but class 1) and
zeroes class 6's commands.

**The side turns toward the obstacle.** `0x10064A18` takes the bearing of the
blocking record's position (`+0x34`-`+0x3C`) through `0x10067CFF`, the polar
helper the pursuit's bearing `+0xD4` comes from (`0x1006706F`), relative to
the heading `+0x60`; negative gives side `+1`, anything else `-1`; the yaw is
the negated sum of `side * 204`. A positive relative bearing therefore gives
a positive yaw, the pursuit's direction for a target at a positive bearing
error: a turn toward the obstacle's position. `docs/behavior/ai-targeting-and-navigation.md`
had it turning away; its new section records the reading.

## Decision: round the recovered pass, under Enhanced

`mercs_sim::mission_runtime::steer_round`. `AiSteering::Recovered` calls
`steering::classic_pursuit_update` and `classic_avoidance_pass` as they are.
`AiSteering::Round`, Enhanced's, runs the recovered pass, its cadence, cached
obstacle, fan and yaw unchanged, over a world that answers its probes, and
then judges what it wrote. Five changes, each from the measurement:

1. **The probes reach past the actor's size**: every probe (the fan and the
   mirrored re-probe) is cast the prober's collision radius further, the
   reach its own swept query adds to its path.
2. **A new obstacle's side is the clear one**: when the pass meets a new
   obstacle (no side cached), the fan's own diagonals (45 degrees either
   side, at the probe's length) are cast; the turn goes to the one that is
   clear, and with both clear or both blocked, away from the obstacle's
   centre. The bearing the pass is handed carries that turn's sign, so its
   fan is cast across the obstacle and its yaw follows.
3. **The crawl only where the turn cannot be made**: where the pass wrote the
   crawl, the straight probe is cast again to the actor's turning radius at
   its speed under the yaw the pass wrote (the leg-yaw envelope's rate,
   `0x1003AC4F`) plus its reach; blocked, the crawl stands; clear, the
   normal throttle is written. An emplacement (class 3) keeps the recovered
   command.
4. **Along it, not back into it**: on a refresh where the pass hands the
   steering back with its obstacle still cached, a probe is cast toward the
   goal (its bearing error, held to 90 degrees; no longer than the goal is
   far, nor than the probe). Blocked by anything but the goal itself, the
   actor holds its course (yaw 0) at the throttle the recovered helper gives
   a straight run, until the next refresh asks again.
5. **L10's ray where the level cast met nothing**: under the rule, L10's
   ground-following ray also runs where the level cast returned no hit at
   all (`relief_ai::AiProbe::Ground`; it ran only behind a walkable hit).

Two refinements were tried and dropped as measured worse on tra3 (one case
each, so judged on contacts and the crawl): the lifted crawl's turn at full
yaw (8 contacts at the lip against 0) and the hand-back's probe limited to
the swing the pursuit makes in 90 ticks.

## What it changes

**The owner's cases**, the same replays under the rule (`MERCS_R10_STEER=round`;
the checkpoints part at the first changed decision, as they must):

| actor | avoiding | its mean speed (cruise) | at the crawl | world contacts | stalled | goals |
| --- | --- | --- | --- | --- | --- | --- |
| Dead-Eye, tra3 | 18.9 s in 2 episodes | 11.1 m/s (11.9) | 0.0 s | 0 | 0 of 118 s | Nav Alpha at 81.4 s, the next at 146.9 (172.4) |
| SRM Carrier, bet4 | 19.4 s (10.5 of them in its spawn) | 2.7 m/s; the building 3.4 s and 5.5 s at 5.3 and 5.0 | 8.0 s (in its spawn) | 2 | 11 of 90 s (at its goal, against the Scout) | 10 m off at 91 s |
| Armored Scout, bet4 | 64.6 s | 4.4 m/s (6.0) | 10.4 s | 30 (in its spawn) | 3 of 82 s | 102 m off at 101 s |

Dead-Eye passes the lip in 9.9 s at a mean 10.7 m/s (before 25.9 s at 4.5)
and the dune face in 9.0 s at 11.5 (before 17.4 s at 5.7). The decisions
counted on tra3: 144 refreshes run, 2 new sides (1 by the clear diagonal, 2
changed from the recovered), 4 crawls lifted and none kept, 16 hand-backs
held on course and 18 let through; on bet4, 582 refreshes, 8 sides (8
changed), 13 crawls lifted and 37 kept, 85 hand-backs held and 20 let
through.

**Over the corpus**: relief_ai's two instruments (`mercs-app`'s
`relief_ai`, recipe 6 at strength 20, Enhanced's relief AI and probe, every
AI Mech, class 1; a fight is one sample, the drive the controlled leg), the
steering the only thing moved (`MERCS_RELIEF_AI_STEER`):

| case | stalled s of commanded, recovered / round | world / actor contacts | nav legs arrived (mean) |
| --- | --- | --- | --- |
| out1 drive | 0 of 179 / 0 of 187 | 17 / 0, 41 / 0 | 6 of 6 (38 s) / 6 of 6 (36 s) |
| mcc1 drive | 0 of 71 / 0 of 141 | 64 / 12, 9 / 10 | 1 of 2 (103 s) / 1 of 2 (57 s) |
| tra1 drive | 0 of 144 / 1 of 201 | 58 / 27, 3 / 6 | 3 of 4 (62 s) / 4 of 4 (54 s) |
| rog1 drive (the rogue's leg) | 0 of 87 / 0 of 87 | 0 / 0, 0 / 0 | 1 of 1 (88 s) / 1 of 1 (88 s) |
| tra3 drive | 0 of 109 / 0 of 109 | 0 / 0, 0 / 0 | 1 of 1 (112 s) / the same |
| rog1 fight, advancing | 0 of 148 / 0 of 189 | 93 / 2, 10 / 12 | - |
| rog1 fight, held still | 0 of 198 / 0 of 212 | 31 / 0, 0 / 4 | - |
| sig2 fight, advancing | 0 of 70 / 4 of 116 | 60 / 9, 813 / 20 | - |
| sig2 fight, held still | 0 of 34 / 2 of 113 | 131 / 6, 13 / 56 | - |
| mcc1 fight, advancing | 2 of 31 / 6 of 86 | 7 / 2, 4 / 9 | - |
| mcc1 fight, held still | 3 of 49 / 1 of 30 | 5 / 23, 0 / 23 | - |
| lut1 fight, held still | 5 of 113 / 1 of 78 | 0 / 4, 0 / 14 | - |
| out1 fight, advancing | 4 of 212 / 4 of 226 | 481 / 1, 387 / 0 | 7 of 7 / 4 of 6 |
| tra3 fight, advancing | 2 of 95 / 0 of 96 | 4 / 7, 0 / 8 | 1 of 2 (65 s) / 1 of 2 (61 s) |
| bet1, bet4, dou1, tra1 (fights), lut1 advancing | the same or within a second | within a few | the same |

The drives say what the rule is for: world contacts fall where an actor met
an obstacle (mcc1 64 to 9, tra1 58 to 3), legs arrive sooner (mcc1 103 to
57 s, tra1 62 to 54 s and one more leg), the rogue's timed leg on rog1 is
the same to the tick. out1's drive meets its walls 41 ticks against 17 at
the same arrival. The fights are one sample each and part at the first
changed decision: sig2's advancing case puts one actor against the world for
797 ticks inside the unstick (manoeuvre 10, which reverses and suppresses the
pass, so the rule never runs there) where the recovered run put another
there for 58; rog1's world contacts fall 93 to 10 and 31 to 0.

**Not the rule's, found on the way**: bet4's two group-2 vehicles spawn
inside buildings (the Armored Scout at (374, -126) m inside a 60 m by 60 m by
30 m box, the SRM Carrier at (459, -41) m inside another) and are pushed out
through a wall when they first move, at 6.4 s, under either rule. A question
for the owner, not built here: his Q10 of stage 9 answered it, and since R11
([ADR 0080](0080-a-start-inside-a-building-beside-it-and-classics-clear-side.md),
a placeholder) they start beside their buildings under Enhanced. His Q11
took this rule's side choice (item 2) into Classic's recovered pass too, the
rest of it staying Enhanced's.

## Plumbing

`Rules::ai_steering` (`AiSteering::{Recovered, Round}`; Classic's column
Recovered, Enhanced's Round), `RULE` version 50 (a placeholder): one byte
after version 46's; a career saved before takes its column and keeps its
preset; a recording made before replays with the recovered pass
(`decode_ruleset`). mercs-shell's `Overrides::ai_steering`; the client's
`FlightRules::ai_steering` and `MERCS_AI_STEERING=recovered|round` (against
the column, Custom); `main.rs` hands it to `runtime.relief_ai.steering` with
its load-log line; the launcher's Classic block lists `AI_STEERING`. The rule
lives in `mission_runtime/steer_round.rs`; `mission_runtime.rs` (hot) changes
only its two call sites and the module's declaration; the counts are
`ReliefAiState::steer_counts`, and `ReliefAiState::probe_trace` (off in
every flight) is the instrument's trace.

## Verification

- `mercs-sim`'s `a_wall_ahead_is_turned_from_at_speed_toward_the_clear_side`,
  `a_hand_back_holds_the_course_while_the_goal_is_behind_the_obstacle`,
  `a_probe_reaches_past_the_actor_s_own_size` and
  `the_recovered_steering_is_the_recovered_pass`, each with the recovered
  pass as its control.
- `mercs-campaign`'s `the_ai_steering_loads_from_its_own_version` and
  `enhanced_steers_round_an_obstacle`; the client's
  `the_ai_steering_follows_the_preset_unless_the_lever_or_the_recording_says`
  (since 2026-12-08 the two are rows of `every_rule_loads_from_its_own_version` and of
  `every_rule_by_preset_and_lever_words` and `every_rule_by_recording_version`).
- The client's ignored `r10_steering_tests` (the owner's flights, before and
  after) and `mercs-app`'s ignored `relief_ai` instruments with
  `MERCS_RELIEF_AI_STEER=round` (the table above).
