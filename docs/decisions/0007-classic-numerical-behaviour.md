# ADR 0007: What "Classic" means numerically

- Status: Accepted
- Date: 2026-08-16

## Context

This project has always required that Classic numerical behaviour be kept
separate from Enhanced design choices. It has never defined where the line
falls, and the question is far harder to retrofit than to build in.

The Phase 1 capture session made it concrete rather than abstract. Jump-fuel
recovery is `charge += frame_delta / 4` as a **truncating** integer divide, so
any frame delta below four recovers nothing. The same build, on the same
machine, with only the renderer changed, recovered **3.9 percent** of nominal at
one frame rate and **61.3 percent** at another — and `sum(delta // 4)` predicted
the observed recovery to within about one percent at both. See
[the shared boost timer](../behavior/boost-timer.md).

That is not a gameplay decision anyone made. It is an integer division
interacting with a frame rate nobody anticipated, and it is the clearest example
of a class: quantities computed by a **nonlinear** function of the frame delta.

## Decision

**Classic reproduces the original's rules. It does not reproduce artefacts of
the original's frame rate.**

Where the original loses precision through truncation of a per-frame quantity,
Classic **carries the remainder between updates** rather than discarding it.
This restores the documented rate at any frame rate without changing the rate
itself.

The project owner's position, recorded through several waves and reaffirmed
here, is that **a divergence which is an artefact rather than a design choice is
a defect to fix**. This decision applies that position to Classic rather than
deferring it to Enhanced.

### What Classic still reproduces exactly

The decision is narrow. It exempts frame-rate artefacts and nothing else.
Classic continues to reproduce, exactly:

- **Integer tick arithmetic and its constants** — the 5,494 µs tick, the 181-tick
  mission second, and the tick-denominated gates.
- **Strict comparison boundaries.** Thermal shutdown is a fixed tick gate
  entered after the overheat condition persists, not a heat level; measured
  across a 3.5-fold range of ramp rates, the interval varied 7 percent while
  peak heat varied 148.
- **`f32` storage and operation ordering** where the original used it. Heat
  accumulates in `f32` and retains fractional values; the ordering of the
  multiplies is load-bearing.
- **Truncated authoring.** Authored `16.16` gravity is `floor(intended * 65536)`
  and must be carried as the stored integer; recovering a decimal multiplier
  first diverges on 47 of the 68 shipped maps. This is truncation in the *data*,
  not in a per-frame accumulation, and it stays.
- **Recovered formulae in full**, including their thresholds and asymmetries —
  the landing-damage rule's strict threshold and equal-leg split, the weapon
  cycle as counting phase plus held phase, the area-damage share structure.

The discriminator is simple: **does the quantity's value depend on how the
elapsed time was divided into frames?** If yes, Classic removes that dependence.
If no, Classic reproduces the original bit for bit.

## Consequences, including one that costs us something

**Classic will not match the reference captures on artefact-affected
quantities.** This is the real price and it should not be discovered later.

The reference captures remain the authority for **rules** — heat gates, weapon
cycles, landing damage, gravity, the clock model — and every one of those was
confirmed against them. They are **not** the authority for the numeric value of
an artefact-affected quantity, because that value is a property of the machine
that produced the capture rather than of the game.

Phase 3's acceptance criterion, that deterministic replays are compared against
reference captures, must therefore be read per quantity. A conformance suite
needs to classify each measured quantity as rule-derived or frame-rate-derived,
and compare only the former against captured values. The classification is not
onerous: the artefact class is small and the capture session identified its
members.

**Enhanced is not thereby emptied.** It remains the mode for changes that are
design choices rather than defect fixes — configurable shutdown rules, higher
precision, modern balance. The distinction moves from "artefact versus
faithful" to "defect versus design", which is the more defensible line and the
one this project has argued for throughout.

**A fixed simulation step is a separate question and remains open.** Carrying
remainders makes artefact-affected quantities frame-rate independent, but it
does not by itself make a replay reproducible: `f32` integration under a varying
delta still accumulates differently. If deterministic replay is wanted — Phase 3
scope asks for it — a fixed simulation step decoupled from the render rate is
the mechanism, and it is orthogonal to this decision. Recorded in
[open decisions](0000-open-decisions.md).

## Implementation note

Every site where this applies must be **marked in the specification and in the
code**, with the original's expression recorded beside the Classic one. A reader
must be able to see what the original computed and what we compute instead, or
this decision becomes indistinguishable from a bug over time.

The first such site is the shared boost timer. The specification already records
both the original arithmetic and the remainder-carrying form.

## This decision is now checkable

`crates/mercs-app/tests/integration/conformance.rs` is the classification this ADR asks for,
as an executable table rather than prose. Every measured quantity carries its
class, the reason for it and its source; rule-derived quantities are compared
against their captured values at tolerances **derived from the capture**;
frame-rate-derived quantities have the rule asserted instead, together with a
demonstration that the artefact is real — because a check that only asserted the
rule would also pass on a quantity that had no artefact and was misclassified.

A third class, **unresolved**, holds the quantities where the recovered rule and
the capture disagree and neither is settled. The implementation follows the
recovered value and the measured range is recorded beside it, so the
disagreement is carried explicitly rather than resolved by whichever number was
easier to assert.

The list is generated by a macro and dispatched through an exhaustive match, so
**a quantity cannot be added without being classified and checked**. That
mechanism is the point; the alternative is a table that slowly stops describing
the code.

### And a second mechanism, because the first only covers half of it

The macro constrains what is *present* in the table and says nothing about what
is *missing* from it. Those are different failures, and the second is the one
this ADR actually fears: not an unclassified entry, but a measurement that never
became an entry at all.

So the suite reads reference run 0003's own `Measurements` tables at test time
and requires **every published row** to be either classified or refused in
writing, with a reason. Publish a new measurement in a capture write-up and the
suite fails until somebody says where it went. The audit that built this found
one row that had been confirmed in the capture and absent from the table since
the table was written — jump fuel drain, at +0.6 percent. Nothing was wrong with
the implementation, which is the point: nothing would have said so if there had
been.

Two rows are refused rather than classified, and both refusals are of the same
shape: they measure the **capture** rather than the game. Module base stability
across launches is a property of the loader and the rig; gravity override
inactivity establishes that the session used authored gravity, so that the two
gravity rows measure what they claim. Both are enforced by the post-session
checklist instead.

### What the table does not cover, deliberately

It covers quantities **a reference capture speaks to**. That is the scope this
ADR asks for, because the question it exists to answer — "we diverge from the
capture here; is that expected?" — cannot be posed about a quantity no capture
measured.

It is therefore not an inventory of every recovered constant. Statically
recovered figures are held to their specifications by the corpus tests in
`mercs-assets`, which reproduce every published count through an independently
written reader. Two mechanisms for two kinds of claim. A fourth class here for
"recovered, but no capture" would be a class that can never diverge, which is a
label rather than a classification.

The remainder-carrying sites are recorded there too, and executably: each
computes both the original's arithmetic and the Classic form, and the test fails
if they agree — a site where they agree has no artefact and does not belong on
the list.

## Related

- [The shared boost timer](../behavior/boost-timer.md)
- [Heat accumulation and shutdown timing](../behavior/heat.md)
- Reference run 0003
- [ADR 0006: In-repository rendering and input](0006-in-repository-rendering.md)
