# ADR 0282: Enhanced's weapons may be in several groups, set from a grid (RULE 142)

Status: built, unflown (2026-12-17, tester feedback item 29, lane b5-fire). `RULE` version 142, Enhanced's
column: a seventh value of `RULE` 129's `group_keys` byte (no byte appended), `GroupKeys::Shared`. Classic does not
change: one group a weapon, as the original. **A departure**, Enhanced's only.

## The ask

Tester feedback item 29 (`docs/PLAN_TESTER_FEEDBACK_03_2026-12-17.md`): as in MechWarrior Online and MechWarrior 5,
one weapon may belong to several groups. The arrow keys move a cursor over the weapon list's cells (weapons down,
groups 1 to 5 across) and Right Ctrl puts the weapon under the cursor in that group or takes it out; `\` still
toggles chain fire and group fire for a group.

## The rule

Everything 137 does (ADR [0272](0272-enhanced-s-held-group-keys-each-fire-their-own-group.md)), and:

- **A weapon's groups are a set of five**, a bit a group (`WeaponSlot::groups`). It is seeded from the mount's one
  group (`group_keys::set_of`), so a Mech nobody has set flies exactly as under 137. Every membership test of the
  player's Mech reads the set (`WeaponSlot::in_group`, `MechState::shared_groups`): the volley, the volley's held
  sustain, the chain walk's select and advance (`first_selectable_in`, `advance_from`), `NEXT_WEAPON_GROUP`, the
  sweep's select. An AI Mech never takes the rule.
- **The grid's cell cursor** (`mech::GridCursor`), the simulation's own: a weapon row and a group column. The row
  follows the selected weapon (the number keys and Tab, else the group cursor) whenever that changes; Up and Down
  move the row alone and wrap; Left and Right move the column over the five groups and wrap. The toggle puts the
  row's weapon in the column's group or takes it out (`MechState::toggle_weapon_group`). Five new request inputs,
  one bit each in `MechInput::group_grid`, each acting on its press (the runtime's request edges).
- **Firing.** A group key fires every member of its group in its group's mode. A weapon in two held groups fires
  once: the keys' triggers are a set of slots, and a volley opens only a ready weapon. Chain fire walks a group's
  own members in slot order.
- **`\`** flips the mode of the cursor's group (its column), not the selected weapon's.
- **The trigger** (the proposed default): the selected weapon's group when it is in one; when it is in several,
  the cursor's group if that is one of them, else its lowest; when it is in none, the weapon alone, as chain fire.
  Under group fire the trigger is promoted into `;` on that group, as under 135 (`MechState::trigger_group`).
- **The alpha strike** fires every ready weapon, a weapon in no group too, as before.
- **`Shift+1` to `Shift+5`** still move the selected weapon to one group: its set becomes that group alone.
- **The mount's one group** stays a member while the weapon has one (the lowest when the toggle takes it out),
  because the saved configuration and every rule without sets read it.

## What replays

A recording made before 142 stores 5 and replays 137 (one group a weapon); the grid inputs are written only on the
ticks one is pressed, so a recording that never presses one is the text it was. An Enhanced career saved at 137 to
141, which stored 5 as its column, takes 6 and reads as Enhanced. `MERCS_GROUP_KEYS=together` gives 5 (a Custom
flight); `shared`, `sets`, `grid` and `mwo` give 6.

## Net games

Shared groups fly in a net game and co-op on protocol 30 (the proposed default, with item 32's per-group modes):
the input carries the grid's presses (`InputState::group_grid`, a flag and five bits), and the pilot's own status
his weapons' sets and the whole cursor (`OwnGroups::shared`), which his prediction steps from his own presses and
compares as it compares the modes. A difference at a compared tick is a correction ("groups").

**The race item 32 found**, a `\` within a round trip of a selection acting on the server's earlier selection, is
closed for `\` under this rule: `\` flips the cursor's column, which only grid presses move, and those ride the same
input stream as `\`, in order. It moves to the toggle: the row follows the selection, an order on the reliable
stream, so a toggle pressed within a round trip of a selection can act on the earlier row. The prediction is then
corrected to the server's. Up and Down, on the input stream, have no race.

## The pad and the touch flight deck

The grid's five actions have keyboard defaults (the arrows and Right Ctrl). The pad has the actions with no
default button, since its D-pad is full on both layers, and the touch flight deck has no grid control in flight.
**Decided by the owner, 2026-12-18**: that stands for now. A pad or touch player sets shared groups in the Mechlab,
whose grid has the toggles on desktop and touch, and a pad player may bind the actions.
