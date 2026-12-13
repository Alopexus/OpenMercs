# ADR 0036: AI Mechs keep clear of burning wrecks

- Status: **Accepted and built**, 2026-09-23. The decision is the owner's,
  taken after the second checklist flight. It is an Enhanced departure under
  [ADR 0019](0019-the-ruleset-switch.md), and Classic keeps the original.
- Relates to [ADR 0035](0035-ai-holds-fire-when-the-world-is-in-the-way.md),
  the other AI departure added the same day.

## Context

On the owner's Defend contract the lance killed the Assassin at Nav Beta, and
the Centurion stood in its explosion and died.

A Mech's death spawns the death effect (13) once at its node, and its wreck
then burns for `0x712` ticks, popping effect 3 or a burst of four on a fifth
of frames. Each pop lands half a Gaussian deviate from the wreck on each axis
(`0x10032994`). In the shipped difficulty file every damaging effect splashes
everything within its model's radius plus the victim's collision radius, the
shooter and its own side included. On `ran4scn1` the death blast reaches
2,113 units and a pop 893.

**Nothing in the original's AI can see this.** Seven functions in
`mercsw.dll` address the live effect pool (`0x102434A0`): the pool reset
`0x10010C60`, the entry clear `0x10010D7D`, the spawner `0x10011EA8`, the
update `0x1001280E`, the burst `0x1001314A`, the scripted nuke `0x10013407`
and the world-load dispatcher `0x10070E92`. None is AI code. The AI's `avoid`
state (1) has an empty handler (`0x1000A7E1`), and `DEFLT` does not declare
it. So an original Mech stands wherever its orders put it, wreck or not.

Measured on the owner's contract: a Centurion held five metres from the
Javelin as it dies takes **768 damage and is destroyed** within six seconds.
A Mech in formation usually walks off anyway, because its orders take it
elsewhere; the one that dies is the one whose orders keep it there.

## Decision

**Under Enhanced, an AI Mech inside a burning wreck's blast walks out of it.**

- The blast's reach is the map's own: the larger of the death effect's bound
  radius and a pop's radius plus the furthest the pops' scatter can put one
  (half the Gaussian table's largest deviate, on both axes). The Mech's
  collision radius and a margin of 1,000 units are added. A Mech already
  clearing a wreck walks another 1,000 before stopping, so it does not stop
  and start on the edge.
- Inside that, the Mech's legs are taken over after its state's handler has
  run: full throttle, straight away from the nearest burning wreck. With the
  wreck ahead of it, it **backs out** facing the wreck instead of turning
  round, because the blast is at its worst in the first second and a half
  turn at an AI's yaw rate takes two.
- Only the legs, and only on what is integrated that tick. The torso aims and
  fires as the state decided, and the actor's own input is never written:
  the state handlers write the throttle and the turn but not the reverse, and
  an idle one writes neither. The first build wrote them, and on the owner's
  recon flight a wingman backed out of a wreck and drove backwards for the
  rest of the mission.
- Only Mechs (actor class 1): vehicles, aircraft and emplacements are
  unchanged.

The first second cannot be escaped. A Mech from a standstill does not outrun
the death blast, and the held Centurion still takes 71 damage under the rule,
about 40 of it before it has moved. It survives.

## Consequences

- `Rules::wreck_clearance` (`WreckClearance::Ignored` for Classic,
  `KeepClear` for Enhanced), an options-page checkbox, and
  `MERCS_AI_WRECKS=classic` for a flight.
- The career save's `RULE` chunk is version 3, appending the setting after
  ADR 0035's. Versions 1 and 2 are exact prefixes. A setting an older save
  lacks takes Classic's value when everything it does record is Classic's,
  and Enhanced's otherwise, so no save changes preset on loading.
- `StandIns::ai_clears_wrecks` is **off in every test harness**, and the soak
  stays at `0x34f2504efea29458`. `EffectPool::reach_of` reads a bound
  effect's splash radius.
- Tests: `an_ai_mech_walks_out_of_a_burning_wreck_only_under_the_wreck_rule`
  in `mercs-sim` (the wreck both ahead and behind), older rulesets loading in
  their own column in `mercs-campaign`, and
  `a_wingman_on_a_fresh_wreck_walks_out_under_the_wreck_rule` in
  `mercs-client`'s archive suite: 768 damage and dead under Classic, 71 and
  alive under Enhanced. Cleared on 2026-12-08: the simulation's
  `an_ai_mech_walks_out_of_a_burning_wreck_only_under_the_wreck_rule` stands for it, and
  asserts the relation (the original's Mech takes damage, Enhanced's under a
  quarter of it), not those figures; what it does not assert is in
  `docs/TEST_AUDIT_APPLIED_2026-12-08.md`.
- It is predictive only from the moment of death. A Mech is not kept away
  from an enemy that is about to die.

## Amendment, 2026-10-20 (wave 5's D7, `RULE` version 40, a placeholder): the blast's radii are the models' stored spheres

The reach above read each effect's radius as the farthest corner of its
model from the model's origin, which this project handed the pool: the
death blast's 2,113 and a pop's (effect 3's) 893, the "pop 893" of the
context. **Both original builds splash by the model's stored sphere**, the
farthest vertex from the middle of the box round its vertices
(`[[node]+0x6C]+0x40`, built at 16-bit `0x10003EFA` and 8-bit
`0x100027A0`): **1,906 for the death blast and 564 for a pop**. Since
`RULE` version 40 the pool reaches by those, in both presets
([ADR 0062](0062-splash-by-the-stored-sphere-a-landing-s-credit-and-a-custom-career-s-2.md)),
and `EffectPool::reach_of`, which this rule reads, follows it: under
Enhanced an AI Mech walks out of a blast reaching the larger of 1,906 and
564 plus the pops' scatter, plus its collision radius and the 1,000-unit
margin, where it was 2,113 and 893 plus the scatter. A recording made
before version 40 replays with the old radii, and
`MERCS_SPLASH_SPHERE=origin` flies them. The wreck's blast itself, under
either preset, now reaches what the original's reaches.
