# ADR 0038: One press takes the target at the reticle

- Status: **Accepted and built**, 2026-09-23. The decision is the owner's,
  chosen from three options after the targeting recovery was rechecked. It is
  an Enhanced departure under [ADR 0019](0019-the-ruleset-switch.md), and
  Classic keeps the original.

## Context

The owner found the recon contract's DropShip hard to target: `t` never
reached it and `q` "eventually worked". Remembering objective structures as
easier to target in the original, the owner asked for the recovery to be
checked before any option was built.

It was, and nothing was missing (`docs/formats/bwd-contact-records.md`, *What
this means for the player's objectives*):

- The target cycle (`t`, `r`, `e`) reaches a static object only when it
  carries contact bit `0x0400` or `0x1000`, and that bit is only ever authored.
  Of the **272 static objects bound to the player's objectives** across the
  campaign and the recon contract, **22** carry it.
- `TARGET_AT_RETICLE` (`q`, `0x10067B80`) validates the object under the
  crosshair and only then sets the bypass latch `[0x100B18CC]` that lifts the
  contact-bit requirement. The cycle clears the latch and it opens clear. So
  the first `q` on an unflagged structure after a cycle, or at the start of a
  mission, is refused, and the second is taken.

Three options were put to the owner: keep it, take the target on one press,
or add objective structures to the cycle. The owner chose the second.

## Decision

**Under Enhanced, `q` sets the bypass latch before it validates**, so one
press takes whatever the crosshair is on, structure or Mech. Nothing else
changes: the cycle still clears the latch, the latch still keeps a held target
alive through the per-update validation as before, and `t` still reaches only
flagged objects.

## Consequences

- `Rules::reticle_lock` (`ReticleLock::AfterValidation` for Classic,
  `FirstPress` for Enhanced), an options-page checkbox, and
  `MERCS_RETICLE=classic` for a flight.
- The career save's `RULE` chunk is version 5. Version 4's slot, the withdrawn
  ADR 0037's byte, is reserved and written as zero, so every version stays an
  exact prefix of the next; older chunks load in their own preset's column.
- `StandIns::reticle_takes_first_press` is **off in every test harness**.
- Test: `one_press_at_the_reticle_takes_an_unflagged_object_only_under_the_rule`
  in `mercs-sim`, with the original's refuse-then-take as its control.
