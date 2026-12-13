# ADR 0128: Enhanced pushes a slow walk-off clear of the wall

- Status: **Built**, 2026-11-02, unflown; `RULE` version 93 (one byte after
  89's; 85 to 88 and 90 to 92 are other lanes' numbers). **An Enhanced departure** in the
  rules group of [ADR 0019](0019-the-ruleset-switch.md); Classic keeps the
  original's drop.
- The owner's decision, 2026-11-02 (the fleet's ik-land question): the
  simulation gives a slow walk-off a small outward push so it lands clear of
  the wall, under Enhanced only.

## Context

`mercs_sim::walk_off` drops a Mech the update its centre crosses an edge
(the ground under its step falls away faster than 45 degrees) and keeps its
horizontal velocity, the drive gated off, as both original builds do
(`docs/behavior/fall-impact-classification.md`; the module's own notes).
Nothing moves it away from the face. So a slow walk-off falls almost
straight down the face of the roof or cliff it left: at a tenth of throttle
off a 10 m ledge the lab's Catapult's centre lands 1.6 m past the face.
Its collision radius (640 units, `MGEO` field 6) and its drawn legs and
body are still in the wall. The IK lab's drawn carry
(`Tuning::topple_carry`, ADR 0121's lane) keeps the drawing out of the wall in the air, but where the Mech
lands is the simulation's: after the touchdown the Catapult at 0.1
throttle still stands 49 units into the wall, the Timber Wolf 80, until it
walks out. Only the simulation can move the landing.

## Decision

Under `Rules::walkoff_push` (`WalkOffPush::{Recovered, Clear}`, Clear in
Enhanced's column), `mercs_sim::walkoff_push`:

1. **When.** On the update a supported actor's ground drops away under its
   step (more than the metre's band, or a face steeper than 45 degrees under
   the walk-off rule) with its jets not lifting it, once; never again in the
   fall. **Only off a face at least the actor's own vertical extent high**
   (`walkoff_push::least_drop`, `MGEO` field 0's measure, a Catapult's 654):
   off a lower one the drawn Mech steps down on its legs rather than falling
   past a wall, and the push so short a fall would need to carry a
   collision radius clear in its few updates is a leap, not a nudge (off a
   1.5 m step, which the band catches half a metre down, a Catapult's 640
   in about sixty updates, 20 m/s). A jump, a flyer and a wreck let go are
   untouched.
2. **Which way.** Outward along the normal of the edge it left, measured
   from the support it lost: the integration's own support query asked in a
   ring of 16 directions at the actor's collision radius, a height above the
   middle of the drop counting as the top; the normal points away from the
   ring's top directions. The face is placed behind the actor along the
   normal by twelve halvings.
3. **How much.** The least outward speed that carries the centre its
   collision radius out from the face by the update it lands: the landing
   update counted from the drop as the fall integrates it (from rest, the
   map's gravity a tick, `g n (n + 1) / 2` after `n` updates), the fall being
   the drop the walk-off's own support query answered less the metre's band
   that catches every fall (`movement::GROUND_FOLLOW_BAND`; the whole drop
   off an edge the walk-off rule flagged, which the band no longer catches).
   Less the outward speed it already has: a walk-off whose own speed already
   carries it that far takes nothing, so the push scales away to zero above
   that speed. It is added to the horizontal velocity, which the fall keeps.
4. **The landing takes it back.** On the update the actor stands again the
   push comes back out of its velocity (along the push, as much of it as is
   still there, never past zero toward the face), so it lands at the speed
   it walked off at. Without it the lab's planted feet slid 430 to 520 u/s
   after a pushed landing while the drive ramped a Catapult walking at a
   tenth of throttle back down from the push.
5. **The plumbing.** `MissionRuntime::walkoff_push` (Recovered by default,
   so every harness flies the original's drop) handed to every actor's
   integration with the walk-off rule; `MechState::walkoff_push`;
   `FlightRules::walkoff_push`; the assembly prints it. A recording made
   before `RULE` version 93 decodes Recovered and replays as flown; a career
   saved before it takes its column's value and keeps its preset.
   `MERCS_WALKOFF_PUSH=recovered` (or `original`, `classic`, `off`) gives the
   original's drop under Enhanced; `pushed` (or `clear`, `on`) the push under
   Classic; either makes the flight Custom.

## Measured

**`mercs-sim`'s measuring test**
(`mech::tests::a_slow_walk_off_is_pushed_clear_of_the_face_under_enhanced_only`):
a Mech walking at a held throttle off a sheer face (the plane `z = 0`), the
centre's distance from the face at the touchdown, recovered and pushed, per
collision radius (the corpus's sizes at movement ratings of their class;
the fixture's 70 tons and 760 vertical extent):

| Drop | Chassis (radius, movement) | 0.1 | 0.15 | 0.25 | 0.5 |
| --- | --- | ---: | ---: | ---: | ---: |
| 10 m (276 ticks) | battle armour (125, 3) | 171 / 171 | 256 / 256 | 428 / 428 | 854 / 854 |
| | Assassin (510, 7) | 398 / **510** | 599 / 599 | 996 / 996 | 1956 / 1956 |
| | Catapult (640, 4) | 228 / **640** | 342 / **640** | 570 / **640** | 1136 / 1136 |
| | Timber Wolf (700, 5) | 285 / **700** | 427 / **700** | 712 / 712 | 1417 / 1417 |
| | Atlas (810, 3) | 171 / **810** | 256 / **810** | 428 / **810** | 854 / 854 |
| 30 m (495 ticks) | battle armour (125, 3) | 306 / 306 | 459 / 459 | 766 / 766 | 1530 / 1530 |
| | Assassin (510, 7) | 714 / 714 | 1073 / 1073 | 1785 / 1785 | 3503 / 3503 |
| | Catapult (640, 4) | 408 / **640** | 613 / **640** | 1021 / 1021 | 2037 / 2037 |
| | Timber Wolf (700, 5) | 510 / **700** | 765 / 765 | 1276 / 1276 | 2538 / 2538 |
| | Atlas (810, 3) | 306 / **810** | 459 / **810** | 766 / **810** | 1530 / 1530 |

Recovered / pushed, units. Every pushed landing is its radius out (within
0.1) or, where the walk already carried it further, exactly the recovered
landing; the fall takes the same ticks either way; off a 5 m face (under
the fixture's 7.6 m vertical extent) nothing is pushed. The largest push,
the Atlas at a tenth of throttle off 10 m, adds 2.3 units a tick (420 u/s,
4.2 m/s) to a 0.62 walk; the Catapult's adds 1.5 (270 u/s).

**The IK lab's ledge with the archive's chassis** (`tools/ik-lab`,
`drive::tests::ledge_push`; 1,000 down, 247 ticks of fall at the lab's
gravity), the centre past the edge at the touchdown, recovered / pushed:

| Chassis (radius) | 0.1 | 0.15 | 0.25 | 0.5 |
| --- | ---: | ---: | ---: | ---: |
| Commando (500) | 244 / **500** | 359 / **500** | 564 / 564 | 962 / 962 |
| Catapult (640) | 163 / **640** | 243 / **640** | 395 / **640** | 713 / 713 |
| Timber Wolf (545) | 204 / **545** | 303 / **545** | 484 / **545** | 843 / 843 |
| Atlas (810) | 123 / **810** | 183 / **810** | 303 / **810** | 565 / **810** |

**The drawing** (the ik-land lane's `wall.mjs` over the lab's module: every
vertex of the posed walk inside the ledge's wall; this branch has no drawn
carry, so the control is the drawing without it), deepest into the wall in
the air / after the landing, recovered against pushed:

| Chassis | 0.1 | 0.15 | 0.25 | 0.5 |
| --- | --- | --- | --- | --- |
| Catapult | 223 / 142 against **51 / 0** | 158 / 50 against **0 / 0** | 99 / 0 against **64 / 0** | 55 / 0 against 55 / 0 |
| Timber Wolf | 231 / 161 against **23 / 0** | 158 / 53 against **53 / 0** | 69 / 0 against **62 / 0** | 61 / 0 against 61 / 0 |
| Commando | 119 / 0 against **5 / 0** | 60 / 0 against **4 / 0** | 0 / 0 against 0 / 0 | 0 / 0 against 0 / 0 |

Pushed, nothing is in the wall after any landing, and in the air only a
leg at the lift-off frames (2 to 15 frames, as at half throttle unpushed),
where the recovered drop had legs and body in it for 40 to 90 frames. The
planted feet's slide after the landing is as recovered (1 to 5 u/s; 430 to
520 before the landing took the push back out).

**Off bet1's riser** (`relief_cliffs::a_slow_walk_off_down_the_riser_is_pushed_only_off_a_tall_face`,
the whole runtime): recipe 6's 74-degree face is not sheer, and a slow
walk-off off its top falls only until it meets the face below it, then
walks on down the face: the first hop is 52 units at a tenth of throttle
(59 ticks), 110 at 0.15 and 268 at a quarter, none as tall as the player's
Mech's vertical extent (550), so nothing is pushed and each lands where the
original's drop lands it; at half throttle it falls 840 and lands 763 past
the edge, beyond its 545 radius, so it is not pushed either. The rule is
for sheer faces: roofs, the lab's ledge and cliffs steeper than the fall's
own curve.

## Consequences

- Classic, every recording before `RULE` 93 and the lever keep both builds'
  drop exactly: `walkoff_push::find_edge` is not even asked.
- The push is horizontal only: the fall's time and its vertical speed at
  the landing are the original's (the measuring test asserts the same fall
  in ticks).
- **Single player does not move**: the 11 standard replays were all
  recorded before `RULE` 93 and decode the original's drop (all 11 matched
  every checkpoint), and the soak builds its runtime without `FlightRules`
  (`0x59a0704d2ca632d2`, unchanged). The fight suites build theirs without
  `FlightRules` too, so they fly the original's drop and say nothing of the
  push; its evidence is the `mercs-sim` measuring test, the lab's ledge and
  the riser's archive test, which set the rule on the runtime or the Mech
  themselves.
- The landing height is the drop the walk-off's support query answered
  (`SupportSurface::height_at`'s band of 10 m about the actor); off a top
  more than 10 m above anything, that answer is the ground plane, so on
  relief that lies above the plane far below a tall top the push is
  computed for a longer fall than it gets and lands short of the radius by
  that ratio.
- The ruleset's bytes reach a net game's client in the welcome
  (`mercs_net::msg::ServerWelcome::ruleset`); a client and a server of
  different `RULE` versions already fail to decode each other's rules, so
  `PROTOCOL_VERSION` is unchanged.
