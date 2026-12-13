# ADR 0013: A leg holds once, and the second time it goes

- Status: Accepted
- Date: 2026-09-06
- Relates to [ADR 0011](0011-sound-device.md), the project's first deliberate
  departure from a recovered law, and takes its shape: the sim keeps the law
  as read, the choice sits on the caller, and an environment variable puts the
  law back.
- Relates to [ADR 0007](0007-classic-numerical-behaviour.md), which draws the
  line this one crosses on purpose.

## Context

The owner put about thirty clan ER large laser shots into one leg of a
Commando, watched it go yellow then red, and watched the last twenty-six land
without taking it off, and asked whether that was a bug.

**It was not.** The section-destruction handler's leg arm was re-read at the
instruction level, and this project matched it:

```text
0x100366B8  if mech->[0xE40] & 0x20:  destroy the centre torso   /* a leg already lost */
0x100366CA  draw = 0x1005169C(100)                               /* table[cursor++] % 100 */
0x100366D7  if draw >= 0x5F:          the loss                   /* 95 */
0x100366DD  if forced:                the loss
0x100366E8  if actor type != 1:       the loss
0x100366F0  section->[0x08] = 1.0     /* one point of structure */
0x100366FE  section->[0x26] &= ~0x2000
0x1003670B  mech->[0xDE4] = 0.2       /* the hobble */
```

Everything below 95 restores the leg. Three other routes were checked and none
is a way past the draw: the breach criticals' `12` calls the handler through
`0x100365B8`, which passes zero as the fourth argument, so the draw still
applies; the only caller passing one is `0x10038750`, a sweep that destroys a
section already at zero, which is the spawn path and not a weapon; and the
handler zeroes the section on entry at `0x10036610`, which this project's own
entry condition matches.

`a_leg_takes_about_twenty_hits_to_come_off_after_the_first` measures what that
costs in this build: **153 legs of 200 come off inside thirty hits, at a mean
of fourteen**, so the owner's run was about a one-in-four outcome.

## The argument

**The draw is per *hit*, not per unit of damage.** A restored leg is one point
of structure with no armour, so every later hit that reaches it empties it
again and draws again. What decides how fast a Mech is legged is therefore the
number of times its leg is emptied — which is a weapon's **rate of fire**, and
has nothing to do with how hard it hits:

| Weapon | Hits on the leg | Chance it comes off |
| --- | ---: | ---: |
| A twenty-missile volley | 20 | 64 % |
| A machine gun burst, two damage a round | 20 | 64 % |
| A clan ER large laser | 20 | 64 % |
| The same laser, one shot | 1 | 5 % |

The rows are identical because the damage column does not appear in the rule
at all. A machine gun legs a Mech exactly as fast as a clan ER large laser
does, per round; an LRM salvo legs one in a single volley. The owner's words:
that ordering "strikes me as being entirely wrong", and it is hard to read it
as anything but an accident of where the draw was put.

**But the rule was reaching for two things worth keeping**, which is why this
document does not simply delete it. A leg should not fall off the instant its
structure crosses zero — there should be some overkill margin. And a crippled
Mech still standing, on the `0.2` drive multiplier the restore writes, is a
better state than a downed one; the module clearly wanted it, and at one point
of structure it could never last long enough to be one.

**What was wrong was the unit, not the intent.** The margin was expressed as a
number of *hits* — a geometric distribution — where every other decision in
the damage model is expressed in damage.

## Decision

**A leg holds once, and the second time it goes.**

- The first hit that empties a leg does not take it off. The leg is restored
  to `HOBBLE_RESTORE_FRACTION` — **half** — of its **own authored** structure,
  the drive multiplier drops to the module's `0.2`, and the leg is marked
  (`MechState::hobbled`).
- The next hit that empties it takes it off, through the module's loss arm
  unchanged: the throw, the zeroed drive multiplier, and the topple seeded
  from the Gaussian table on the common actor class.
- The second leg lost still cascades into the centre torso, and the death
  after it is the module's.

So the cost of a leg is `armour + structure + half the structure`, **in
damage, whatever delivers it**. A hundred one-point hits and seven fifteen-point
hits take the same leg at the same point;
`the_cost_of_a_leg_is_damage_and_not_hit_count` is that assertion.

`StandIns::leg_loss` selects the rule and `LegLoss::TwoStage` is the shipped
setting. The client reads `MERCS_LEG_LOSS`; `classic` gives
`LegLoss::ClassicRoll`, which is the module's rule exactly — the draw, the
one-point restore, and everything that follows from them.

**Two conditions of the module's arm are kept under both rules**: the forced
path never holds, and an actor whose type is not `1` never holds. Those are
recovered and this decision has no quarrel with them.

**The head's own draw is untouched.** It has the same per-hit shape and the
same argument would apply, but a headshot that always killed is a far larger
change than was asked for, and it is the owner's to make.

## Consequences

- **The hobble becomes a real state.** Under the module's rule it was one point
  of structure and evaporated on the next hit; it is now half a leg's
  structure long, and its length scales with damage like everything else. It
  is also, until the actuator criticals are built, the only path to a `0.2`
  drive multiplier in this build — those handlers are read and not built, and
  when they are, the hobble gains a second source that also scales with
  damage.
- **`HOBBLE_RESTORE_FRACTION` is invented**, and it is the only invented figure
  in the rule. Half was chosen so a leg costs one and a half times its
  structure; one would make it double. Nothing in the module supplies it,
  because the module has no equivalent quantity.
- **The classic draw is skipped rather than discarded** under the two-stage
  rule, so the shared random cursor advances differently between the two
  settings and later AI decisions diverge. Preserving alignment by drawing and
  throwing the result away would be a lie about what the rule is.
- **The soak does not move**: it holds at `0xcdc445440332ff1f`, because no leg
  is emptied in it.
- **The recovery is not lost.** `mercs-sim` still carries the module's rule and
  its addresses, the `mercs-sim` test fixture runs it so the measurement above
  stays live, and `MERCS_LEG_LOSS=classic` restores it in play.
- A later reader who finds legs coming off predictably and goes looking for the
  `0x5F` comparison will find it, and this document beside it.
