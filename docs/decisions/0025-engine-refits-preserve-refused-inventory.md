# ADR 0025: Engine refits preserve equipment when inventory is full

- Status: implemented for review; unflown.
- Boundary: campaign lab working-copy engine conversion.

`0x10012D5B` converts a standard engine to XL by calling the manual-removal
routine for occupied side-torso destination slots, then writing engine codes
there. Manual removal can refuse when dropship inventory is full. The caller
ignores that refusal and overwrites the critical anyway, leaving equipment
without its slots and without its returned inventory record.

The default transaction returns the refusal and retains the complete working
copy. No partial inventory returns or engine writes survive. This preserves
the lab's existing atomic mutation contract and avoids losing a player's item
when a refit cannot return it to inventory. The refusal is visible before
the player attempts the action because the view runs the same transaction.

`MERCS_ENGINE_REFIT=classic` restores the overwrite after refusal for comparison.
The shell chooses the policy when opening a draft; the campaign helper receives
it as data and performs no environment reads. The original writer's slot order,
technology-base comparison, exact engine code and standard-engine removal
remain recovered behaviour under both settings.

Unit checks exercise a full inventory with an occupied destination under both
policies. The shipped-Mech census exercises conversion and return across both
technology bases. The owner has authorised continued recovery and refit work;
the new behaviour remains unflown until his review.
