# ADR 0285: A Mech's heat-sink kind changes only by a kit or a design's switch, and the sinks are handed back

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
2. **Placing a sink never changes it.** A sink of the other kind is refused whether or not one is fitted, and
   the refusal names what to do.
3. **In a career a kit changes it.** *Upgrade heat sinks* makes it double, *Downgrade heat sinks* makes it
   single. This is the career's lab, the novice career's and a co-op crew member's refit.
4. **In a design's lab a switch changes it.** A design's working copy (Instant Action and a net game's custom
   Mechs) charges nothing and holds no kits, so its Whole Mech panel carries the switch: TO DOUBLES or
   TO SINGLES on the desktop (SWITCH TO ... until 2026-12-23), a HEAT SINKS row on the touch lab's ENGINE step.
5. **Either way, every fitted sink comes off and is handed back as what it was.** Singles come back as
   singles; each double comes back as one double, whatever cells it took. The Mech is left of the new kind with
   none fitted: cooling 20 as doubles, 10 as singles. Sinks of the new kind are the player's to own and fit.
6. As in the original, a kit is not used up and does not check the stock's capacity, and asking for the kind a
   Mech already has is refused.

## The markets

In the original a kit was the source of doubles, and the markets sold few: of the archive's 173 contract
definitions 58 list one double and one lists four (14 of the 58 are named `novice…`); each of those 59 also
lists one upgrade and one downgrade kit; no other lists a double. Under this rule a kit makes none, so **a
market stocks three doubles for each one its definition lists** (`progression::DOUBLE_SINKS_STOCKED`; the
owner's figure). A career also has the doubles of any Mech that ships with them, taken off by hand or by the
downgrade kit. A contract already in a save keeps the market it was saved with.

## The switch on record

The switch is a lab edit of its own, `LabEdit::HeatSinks`, wire kind 10.

- **A design file that holds it is version 4** (`OMDES04`), laid out as version 3. It is written only where a
  design used the switch, so every other design is written as version 1, 2 or 3 as before. A build from before
  this decision refuses a version 4 file by its version, and a server of such a build refuses a joiner's
  version 4 design the same way; the page then offers FLY ITS BASE.
- **A kit was not added to the design lab's parts.** A stored design names a part by its place in the lab's
  stock, so a longer parts list would move the places every stored design already names.
- **Stored edits are done again under the original's placement rule**
  (`WorkingCopy::first_sink_deciding`). A design saved before this decision may have changed its kind the
  original's way, its sinks taken off by hand and the other kind fitted. Under that rule every edit today's
  lab accepts gives the same Mech, so reading a file, a server's judgement of a joiner's design and a lab
  reopening a design all replay under it, and such a design still loads. A player's own edits never run under
  it.
- A career's lab refuses the edit and names the kit, so a co-op crew member cannot send it past the host.

## Tests

- `a_kit_returns_the_sinks_as_they_were_and_alone_changes_the_kind`: both careers, both technology bases.
- `a_designs_lab_sets_the_kind_by_its_switch_and_a_careers_refuses_it`.
- `a_stored_designs_edits_replay_under_the_first_sink_rule`.
- `a_market_stocks_three_doubles_for_each_one_listed`.
- `a_design_with_switched_sinks_is_version_4_and_an_older_one_still_loads` (the archive).
- `shipped_refits_keep_cooling_stock_and_distributed_slots_together` (the archive): all 212 shipped Mechs
  converted both ways.
- `a_design_working_copy_is_the_careers_lab_and_commits_nothing`: the switch is offered and recorded in a
  design's lab and not offered in a career's.

## To put the original's behaviour back

`convert_heat_sinks` in `crates/mercs-campaign/src/lab/edit/refit.rs` and the sink arm of `place_inner` in
`crates/mercs-campaign/src/lab/edit.rs`; the original's placement rule is still there behind
`first_sink_deciding`. The markets: set `DOUBLE_SINKS_STOCKED` to 1.
