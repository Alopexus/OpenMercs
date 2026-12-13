# ADR 0035: An AI holds fire while the world is in the way

- Status: **Accepted and built**, 2026-09-23. The decision is the owner's,
  taken after the first checklist flight. It is an Enhanced departure under
  [ADR 0019](0019-the-ruleset-switch.md), and Classic keeps the original.
- Relates to [ADR 0018](0018-weapon-convergence.md), the other departure
  that changes how an AI shoots.

## Context

On the owner's Defend contract (`Ran4Cam1`, seed 3334) the enemy Javelin at
Nav Alpha died before anyone engaged it. It had walked to the walled compound
its target stands in, pressed against the outer wall, and fired its SRMs at a
target 214 m away on the far side. Every missile burst on the wall about
4.5 m in front of it. The missile impact's splash reaches the shooter too, and
it wore the Javelin down: 88.9 points over 30,000 ticks.

That is probably the original's behaviour. The splash sweep does not exclude
the effect's owner (the dynamic capture in
[damage resolution](../behavior/damage-resolution.md) measured four splash
events, all self-inflicted). No test in the original stops an AI firing into
cover: its fire decision is the aim window and the decision draw
(AI weapon decisions). The routine once
read as a line-of-fire test, `0x10064F91`, turned out to be the *target's*
dodge ([AI targeting](../behavior/ai-targeting-and-navigation.md)). So
this is not a defect to fix but a choice.

## Decision

**Under Enhanced, an AI actor holds fire while a world collider lies on the
line from its aim node to its target.** Under Classic it fires as the original
does.

- The check runs only on a shot the fire decision has **already granted**, and
  after the decision's random draw. So the random stream is the same either
  way, and the rule changes nothing but whether a granted shot leaves.
- The line ends at an actor's centre mass. For a static target it ends at the
  centre of the target's own collider, because a static's position is its
  placement origin on the ground and a line to that grazes every floor plate.
- A collider does not block if it holds the aimed-at point, or if it overlaps
  one of the target's own colliders. The first is a target standing inside
  something. The second is the building itself and the unregistered twin boxes
  that often share its footprint.
- Actors are not obstacles. The rule is about walls, not friendly fire.

An actor that holds fire keeps its state and keeps steering, so it walks on
around the wall and fires once the line is clear.

### Amended 2026-09-24: a collider with polygons is its surface

On the owner's `Wol1Cam1` flight his Centurion lancemate fired 80 LRM rounds
into the side of Nav Alpha's landing-zone platform while it was after an
Elemental on top. Its missiles burst 4 to 6 m in front of it and wore its armour
from 264 to 128, although the rule was on.

The platform is one collider with 28 polygons, and its box tops out at exactly
the height the Elemental stands at, 1,901. The aimed-at point, the Elemental's
centre mass with no vertical offset, was on the box's top face, so the box
"held" it. The exemption for a target standing in something then waved the
platform through.

A box with polygons only bounds its mesh, so the exemption now applies to plain
boxes alone. A collider with polygons blocks when the line meets its surface
more than `LINE_OF_FIRE_TARGET_GROUND` (1,000 units) short of the target;
closer than that it is the ground the target stands on. Test:
`a_polygon_collider_blocks_by_its_surface_even_when_its_box_holds_the_target`.

## Consequences

- `Rules::ai_line_of_fire` (`AiLineOfFire::Ignored` for Classic, `Required`
  for Enhanced), the options page's checkbox, and
  `MERCS_AI_LINE_OF_FIRE=classic` for a flight.
- The career save's `RULE` chunk is version 2, which appends the setting after
  the presentation group. A version-1 chunk is an exact prefix. It loads as
  `Ignored` when every other rule is Classic's, and as `Required` otherwise,
  so no old save changes preset on loading.
- `StandIns::ai_needs_line_of_fire` is **off in every test harness**, so the
  soak and fight fingerprints do not move. Only a flight takes the ruleset's
  value.
- Tests: `a_wall_in_the_way_withholds_ai_fire_only_under_the_line_of_fire_rule`
  and `a_building_target_does_not_block_its_own_line_of_fire` in `mercs-sim`.
  The owner's scenario is
  `a_mech_behind_a_wall_holds_fire_under_the_line_of_fire_rule` in
  `mercs-client`'s archive suite, which runs both rules (cleared on
  2026-12-08: the two simulation tests above stand for it; what they do not
  assert is in `docs/TEST_AUDIT_APPLIED_2026-12-08.md`).
- Cost: one pass over the world's colliders per granted AI shot, which is a
  few shots a second across a mission.
