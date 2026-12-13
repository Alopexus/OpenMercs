# ADR 0016: A Mech's armour facings turn with its torso

- Status: Accepted
- Date: 2026-09-09
- Relates to [ADR 0013](0013-leg-loss-survival-roll.md) and
  [ADR 0011](0011-sound-device.md), and takes their shape: the sim keeps the
  law as read, the choice sits on the caller, and an environment variable puts
  the law back.
- Relates to [ADR 0007](0007-classic-numerical-behaviour.md), which draws the
  line this one crosses on purpose.

## Context

The owner reported taking damage to the rear torso while turned to face an
enemy Mech, and asked whether the hitboxes were right. Two faults came out of
that question. The first was this project's own and is not what this document
is about: the rear test was a rule the project had chosen — the sign of the
impact point along the target's forward vector — where the module asks whether
the **shot's course** lies within ninety degrees of the target's heading. That
is recovered, specified in
[damage resolution](../behavior/damage-resolution.md), and simply a fix.

The second is the module's, and it is real:

```text
0x10011270  shot    = angle(projectile[+0x0C], projectile[+0x14])
0x10011296  bearing = target[+0x60] - shot
0x100112A6  bearing = fmod(bearing, 360.0)            /* then wrapped to +-180 */
0x1001132C  if -90 < bearing < 90:  location |= 0x8000
```

`target[+0x60]` is the object's own yaw. The physical update integrates it from
the **leg** turn rate at `0x10039880`, and the radar map adds it to a
torso-relative bearing to get a world bearing (`0x1004F8C2`). The torso twist is
a separate quantity on a separate structure — `mech[+0x20][+0x0C]` — and the
facing test never reads it.

So in the original a pilot who twists ninety degrees to fight something on his
flank presents it his **rear armour** while looking straight at it, and his own
damage pane shows a rear hit on a section his cockpit is pointing at. Twisting
past ninety, which every Mech in the archive can do, turns his front into his
back without his legs moving.

## The argument

**The twist moves the armour, because the armour is on the torso.** A Mech's
rear armour is a property of the torso sections — locations 2, 3 and 4, and no
others carry a second armour value at all — and those sections are the ones the
twist turns. The model agrees with that reading and the module's own draw
agrees with the model: the torso node is posed by the twist, so the geometry a
round meets is the twisted geometry, and the section it resolves to is read off
the node it struck. Only the *facing* is judged against something else.

**So the module is inconsistent with itself, in one place.** Everything else
about a shot into a twisted torso uses the twisted torso: which section, which
node comes off, where the impact effect goes. The facing alone reaches past the
torso to the legs, and there is no reading of it under which that is deliberate
— it is one field read where another was meant.

**It is also unplayable in the direction that matters.** Torso twist is the
control that lets a Mech fight while walking somewhere else, which is most of
how the game is flown. Under the module's rule, using it correctly is punished:
the pilot who tracks a target across his front is thinning his own armour as he
does it, and nothing on screen says so.

**Against that, the usual argument for keeping a recovered law.** It is the
original's behaviour, some of the original's difficulty rests on it, and this
project's whole value is that the recovered rules are what run. That is why the
module's rule stays reachable and stays tested rather than being deleted.

## Decision

**A Mech's armour facings are measured against its torso heading — the legs'
heading plus the torso pan — and not against its legs.**

- `MissionRuntime::facing_heading_of` answers the torso heading, and the
  facing test at `damage::classic_rear_facing` is given that instead of the
  legs'. The two are the same number on a Mech standing square, so nothing but
  a twisted torso can tell them apart.
- **Only the facing moves.** The frame a shot's line is carried into to find
  which *section* it struck stays the legs' heading, because that is the frame
  the part boxes are placed in; and the rear flag still applies to the three
  torsos alone, which is the module's rule and unchanged.
- **The area-effect path is untouched.** It sets no rear flag in the module and
  sets none here.
- `StandIns::facing_heading` selects the rule and `FacingHeading::Torso` is the
  shipped setting. The client reads `MERCS_ARMOUR_FACING`; `classic` gives
  `FacingHeading::ClassicLegs`, which is the module's rule exactly.

`a_shot_into_a_twisted_torso_meets_front_armour` is the assertion, both ways
round: a round arriving on the face of a torso twisted 120 degrees meets front
armour under the shipped rule and rear armour under the module's.

## Consequences

- **Torso twist becomes safe to use.** Tracking a target across the front no
  longer thins the armour that is pointing at it, which is what the control is
  for.
- **A Mech running away is still soft.** Nothing about the rear arc changes for
  a pilot who is not twisted, and a pilot twisted *toward* his pursuer now
  presents that pursuer his front — which costs the pursuer, and is the same
  trade a player already makes by twisting rather than turning.
- **The AI is unaffected in practice.** AI actors carry the same ramp and this
  project does not drive their torso pan, so their two headings are equal and
  the rule change moves nothing for them. If AI torso twist is ever built, it
  will inherit this rule and should.
- **The soak's fingerprint moves**, as any facing change diverges the whole
  fight. It is compared against a repeat run rather than a recorded constant,
  so nothing is pinned to the old value.
- **The module's rule stays runnable.** `MERCS_ARMOUR_FACING=classic` is the
  original's behaviour and a test holds it, so the recovery is not lost by
  being departed from.
