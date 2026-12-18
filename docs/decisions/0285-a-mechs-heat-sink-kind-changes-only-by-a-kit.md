# ADR 0285: A Mech's heat-sink kind changes only by a kit, and a kit hands the sinks back

Status: built, unflown (2026-12-18). **A departure in both rulesets**, Classic and Enhanced, on the owner's
decision of 18 December 2026: he judges the original's behaviour an oversight of its developers and not their
intent. No `RULE` version: the lab is the career's, not the simulation. In co-op the host's lab judges a
crew member's refit, so the host's build decides.

## The report

A tester upgraded a Mech to double heat sinks, could not fit doubles and could still fit singles.

## The original (read to the instruction, `docs/behavior/campaign-lab-transactions.md`)

- The upgrade kit clears every fitted sink and adds one loose *double* for each cell cleared: every single
  becomes a double for the kit's price, and the kit is not used up. The downgrade kit keeps the first cell of
  each double as a fitted single.
- With no external sink fitted, the first sink placed decides the Mech's kind, in either direction, with no kit
  and no message. A Mech fresh from the upgrade kit has none fitted, so one single placed turns it back to a
  single-sink Mech, and every double is refused from then on. That is what the tester met.
- A Mech that carries only its engine's ten sinks is in that state all the time: its kind is whatever the next
  sink placed happens to be.

## The rule

1. **A Mech's heat-sink kind is the Mech's own.** It covers the ten sinks in the engine, so a Mech with none
   fitted has a kind all the same. The lab's Whole Mech panel reads SINGLE SINKS or DOUBLE SINKS.
2. **Only a kit changes it.** *Upgrade heat sinks* makes it double, *Downgrade heat sinks* makes it single.
   Placing a sink never changes the kind. A sink of the other kind is refused whether or not one is fitted,
   and the refusal names the kit to fit.
3. **A kit takes every fitted sink off and hands each back as what it was.** The upgrade returns the singles as
   singles; the downgrade returns each double as one double, whatever cells it took. The Mech is left of the
   new kind with none fitted: cooling 20 after an upgrade, 10 after a downgrade. Sinks of the new kind are the
   player's to own and fit.
4. As in the original, a kit is not used up and does not check the stock's capacity, and fitting the kind a
   Mech already has is refused.

This holds in the career's lab, the novice career's and a co-op crew member's refit.

## The lab without kits

A design's working copy (Instant Action and a net game's custom Mechs) holds no kits. Its parts are a fixed
list, and a stored design names a part by its place in the lab's stock, so a kit cannot be added to that list
without moving the places every stored design already names. **That lab keeps the original's rule for now**
(`WorkingCopy::first_sink_deciding`): with no sink fitted the first one placed decides the kind, and with one
fitted the other kind is refused until the fitted ones come off. Nothing is charged or used up there, so the
rule costs a designer nothing, but it is the rule the owner called unclear. Closing it needs a control of the
lab's own and a new kind of stored edit; see *Open*.

## What it changes for a career

In the original a kit was the source of doubles. Under this rule it is not, and a career gets doubles from
what it buys and what it strips. The archive's markets, counted over all 173 contract definitions: 58 offer
one double and one offers four (14 of the 58 are named `novice…`); each of those 59 also offers one upgrade and
one downgrade kit; no other market offers a double. A Mech that ships with doubles gives them up when they are
removed by hand or by the downgrade kit.

## Open

- **Whether markets should stock more doubles.** One a contract makes a double-sink refit a long project. Not
  decided; nothing was added.
- **The design lab.** A Whole Mech control there (SINGLE SINKS / DOUBLE SINKS) needs a new stored edit, so a
  new version of the design file written only where a design uses it, and the same edit on the co-op wire.

## Tests

`a_kit_returns_the_sinks_as_they_were_and_alone_changes_the_kind` (both careers, both technology bases),
`a_lab_without_kits_takes_its_kind_from_the_first_sink_placed`, and the archive's
`shipped_refits_keep_cooling_stock_and_distributed_slots_together`, which converts all 212 shipped Mechs both
ways.

## To put the original's behaviour back

`convert_heat_sinks` in `crates/mercs-campaign/src/lab/edit/refit.rs` and the sink arm of `place_inner` in
`crates/mercs-campaign/src/lab/edit.rs`; the original's placement rule is still there behind
`first_sink_deciding`.
