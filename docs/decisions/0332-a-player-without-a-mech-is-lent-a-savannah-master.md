# ADR 0332: A player without a Mech is lent a Savannah Master

- Status: **built, unflown** (2026-12-23). Both presets. **Protocol 34** (the lobby's roster row and debrief line). No
  `RULE`, save or recording change.
- Related: ADR 0222 (co-op: §5 the bay, §7 the launch, §9 the settlement, §12 a scene's own craft),
  [ADR 0298](0298-multiplayer-offers-mechs-alone.md) (multiplayer offers Mechs alone: this is its one exception),
  [ADR 0283](0283-a-hovercraft-seat-strafes.md) (how the seat drives).

## Context

A co-op player flies a Mech of the commander's bay. One whose commander had none to spare read "None yet: ask the
commander for one", and the launch went without him. A company early in its career owns one Mech, the commander's.

**The original** has no co-operative campaign, so it has nothing to be faithful to here. Its archive has the craft: the
Savannah Master, `sva00std` on the chassis `SAVANNA`, a class 1 actor as every Mech is, of which `iva1scn1`
flies four.

## Decision

Decided 23 December 2026: in co-op, on any mission, whenever the commander has no Mech to give a player, he flies a
free Savannah Master. It is never kept, sold or salvaged, and losing it costs nothing.

1. **Who.** Each connected player without a Mech, less one for each Mech standing free in the bay (crewed by nobody and
   not a wreck), in the roster's order (`mercs_campaign::coop::owed_a_loan`). A free Mech is the commander's to assign:
   his page says so under the player it is free for, who can ask for it, and who stays behind if nobody assigns it, as
   before. Never the commander himself, and never an AI lance mate.
2. **When.** The lobby shows it from the moment the player is admitted, as "Savannah Master (on loan)", on every page.
   It is worked out again whenever the bay or its crews change, so a Mech bought or freed before the launch can be
   asked for and taken. A player's own Mech always goes before it: the three lance places are filled by players with a
   Mech, then by players on the loan, then by the career's AI pilots.
3. **It is nobody's.** The lance place carries the archive's configuration with **no identity**, and the seating calls
   it a craft of the archive's (`SeatCraft::Configuration`), as it calls the Pegasuses of `sig2scn1`. Everything that
   follows a Mech home goes by one or the other: the bay, the repairs, the wreck, the save, the price, the Mechlab.
   His kills and his mission count on his record as they always did, and the debrief says "Flew the Savannah Master on
   loan".
4. **Any mission but the two that supply craft** (`sig2scn1`, `sig4scn1`), where a guest flies the contract's own as
   before. On `mcc4scn1` and `out3scn1` the loan stands where the player's career Mech would.
5. **How it flies** is ADR 0283's seat: it has no torso to turn. Under Enhanced `A` and `D` strafe and the look
   controls turn the hull; under Classic `A` and `D` turn it.
6. **Its name** is written by the launch: the configuration calls itself "UM-R60 UrbanMech".

A 33 client cannot read the new row, so 33 and 34 refuse each other at the hello, as every change of protocol does.

## Consequences

- A contract can be flown with friends from a career's first day.
- **To take it away**: `CoopLobby`'s `loan` set to `None`. **To lend it whether or not a Mech stands free**:
  `owed_a_loan` without its `skip`.
