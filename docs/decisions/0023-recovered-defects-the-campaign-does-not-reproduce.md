# ADR 0023: A recovered defect may be omitted with no lever back

- Status: **Accepted**, 2026-09-13. The decision itself is the owner's, given
  on 2026-09-11 and recorded in
  the campaign plan, section 11; this ADR is written
  after the fact to carry the argument and to give the two divergence rows
  something to cite. Both omissions were already built and declared at their
  site, in the head comment of `crates/mercs-campaign/src/lab.rs` under *Two
  deliberate divergences*.
- Narrows [ADR 0007](0007-classic-numerical-behaviour.md), which draws the line
  every departure crosses on purpose, and
  [ADR 0019](0019-the-ruleset-switch.md), which made every departure a switch.

## Context

This project's rule has been that a deliberate departure from the original
gets three things: an ADR carrying the argument, an environment variable that
restores the original's behaviour exactly, and a row in
[the divergences register](../divergences-from-the-original.md). The lever is
the load-bearing one. It is what keeps a recovery *runnable* rather than only
written down, and it is why a flight report about a rule has always been
answerable by flipping a switch and flying it again.

**The transaction surface produced two departures that the rule does not fit.**
Both are read to the instruction, both are in
[the lab transactions specification](../behavior/campaign-lab-transactions.md),
and neither is a rule:

- **The store repair's busy-wait.** A 150 ms spin against a millisecond timer,
  compared unsigned, with no account of the counter's ~49.7-day wraparound. Begun
  close enough to the rollover, the comparison never becomes satisfied on the
  expected side and the loop does not terminate promptly. The specification
  itself says a reimplementation must **not** reproduce the unsigned comparison.
- **The repair screen's zero-cost stall.** When a repair selection's cost comes
  to exactly zero the balance is untouched **and the pending flag is not
  cleared**, so the screen prompts again on the next attempt to leave, and again,
  for ever.

Neither is a numerical law, an authored value, or a thing a player could prefer.
The first is a hang. The second is a prompt that cannot be dismissed.

## Decision

**A recovered behaviour that is a defect of this class — one that costs the
player time or control and gives nothing back — may be omitted with no lever,
provided the omission is recovered first, argued here, declared at its call
site, and rowed in the register.**

The owner's sentence is the whole argument and it is quoted rather than
paraphrased:

> a switch for a defect nobody wants is dead code.

Three conditions, and they are what keep this from becoming a licence:

1. **The defect is read to the instruction before it is omitted.** Both of
   these are in the specification with their addresses, their comparison and
   their consequence. Omitting something *unread* is a stand-in, not this.
2. **The omission is declared where the code is**, not only in a document —
   `lab.rs`'s head comment names both, and design plan section 10
   repeats the second for the milestone-5 screen so that a screen does not
   reintroduce it.
3. **It applies to defects, not to rules.** A rule a player might prefer the
   original shape of keeps its lever, whatever anyone here thinks of it. The
   sound pan law is the precedent in the other direction: the owner calls it a
   bug, and it still has `MERCS_AUDIO_PAN=classic`, because a player could
   genuinely want it.

## What this costs, stated before it is accepted

- **The register stops being uniform.** Until now every row had a lever and
  "put it back" was one sentence. The register grows a fourth kind of entry and
  a reader has to know the difference. That is answered by saying it in *How to
  read it* rather than leaving it to be inferred from a missing line.
- **The original's behaviour stops being runnable for these two.** This is the
  real cost and it is accepted knowingly: nobody can fly the busy-wait's hang to
  see it. What stands in for it is that both are written down in full, with the
  comparison that causes them, in a specification that is not going anywhere.
- **A later reading could find that one of them is load-bearing.** The stall in
  particular is a prompt that the original's own screens sat behind, and it is
  conceivable that some other path depended on the pending flag surviving. If
  that turns up, this ADR is the place it gets revisited, and a lever is cheap
  to add later and impossible to remove once players have it.

## Still open

- **Owner flight remains open.** Milestone 5 now exposes Store repair and
  copy-based Mech repair. Native interaction and zero-cost commit tests cover
  completion without either stall; these do not constitute an owner flight.
- **The third unreproducible path in that specification is not covered by
  this.** The repair screen's durable preview mutation is *inverted* rather than
  omitted — every cost in `mercs_campaign::lab` is a pure function and every
  transaction returns a receipt — which is a stronger guarantee than the
  original's and needs no lever for a different reason: there is no behaviour a
  player could observe.
