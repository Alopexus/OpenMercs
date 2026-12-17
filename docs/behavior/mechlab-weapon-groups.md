# Weapon groups and fire modes in the Mechlab

Written 2026-12-17 for tester feedback item 23. This is OpenMercs's own feature. The original sets
weapon groups in the cockpit (`ADD_WEAPON_TO_GROUP_1` to `_5`), keeps none of it with a Mech, and
has one chain fire and group fire toggle for the whole Mech.

## What is kept, and where

- **A weapon's group** is the Mech configuration's own field: bits 8 to 11 of the weapon's mount
  metadata (`MekWeapon::constructor_selector`), which is what a mission already seats each weapon
  by (`mercs-assets/src/chassis.rs`). The lab writes that field, so a group is saved in the
  career's `MECH` record exactly as the rest of the configuration is, with no new bytes. A weapon
  fitted in the lab holds the default selector, which reads as group 1.
- **A group's fire mode** is new: `Mech::group_fire`, five booleans, group fire or chain fire.
  Every Mech has all five in chain fire until the lab sets one, which is the state a mission
  started with before.

## The lab's two edits

`WorkingCopy::set_weapon_group(weapon, group)` and `WorkingCopy::set_group_fire(group, on)`
(`mercs-campaign/src/lab/edit.rs`), recorded as `LabEdit::WeaponGroup` and `LabEdit::GroupFire`.
Each is pending work on the working copy: ACCEPT keeps it with the Mech, DISCARD drops it. Neither
costs or weighs anything; the customisation cost reads armour, criticals and the engine. An accept
of groups alone is still a lab accept, so it sets the lab's gate flag as any accept does.

## Saved with the career

- Groups: in the `MECH` chunk, unchanged format.
- Modes: an optional `WGRP` chunk, one record a Mech (identity, one byte, a bit a group), written
  only for an owned Mech with a group in group fire. A career with none set writes no chunk and its
  bytes are what they were. A build from before the chunk keeps it verbatim as an unknown chunk, so
  there is no format bump.
- **Migration.** A save from before the chunk loads with every group in chain fire and is written
  back byte for byte until a mode is set. A record for a Mech no longer owned is let go rather than
  refused, because an older build keeps the chunk through a sale it knows nothing of.

## Flown

`build_launch` clones the owned Mech into the launch, so the groups and modes cross with it. The
launch codec's version 2 appends a mode byte a slot; the writer takes version 1 when no slot has a
mode set, so a launch without modes, and every recording made before them, has the bytes it had.

At assembly `apply_launch` seats the career's Mech and sets the pilot's `group_fire_by_group` from
it (`mercs-session/src/launch.rs`). That array is read only under the rules that give each group
its own mode (`RULE` 135 on: Enhanced's column).

- **Enhanced:** the Mech launches with the lab's modes.
- **Classic and any rules with one toggle for the whole Mech:** the modes are kept with the Mech
  and unread; the Mech starts in chain fire, as the original does. The lab says so. Whether
  Classic's single toggle should take a mode from the lab is the owner's to decide.
- **A net game and a co-op mission** (tester feedback item 32, protocol 30) fly what single
  player flies. Under Enhanced each pilot has his own five modes on the server, his `\` flips his
  selected weapon's group, and every held group key fires its own group in its own mode (`RULE`
  135 and 137). His input carries every held group key (`InputState::fire_groups`); his own
  status tells him his groups' modes and the whole Mech's toggle (`OwnStatus::groups`). His
  client's prediction steps `\` at once from the same input under the same rule, and a told mode
  that differs at a compared tick is a correction from the server's (`Predictor::tell_groups`),
  so his Enhanced HUD's group squares, which read the prediction, show the press at once and the
  server's state after. Classic's net game keeps its one toggle for the whole Mech (the walk).
  A weapon's selection is an order (the reliable stream) and `\` rides the input, so on a lossy
  link a `\` pressed within about a round trip of a selection can reach the server first and act
  on the selection the server still holds; the prediction is then corrected to the server's.
  Measured once in four runs at 75 ms and 2 % loss with a one-tick gap; never with 330 ms.
  - **Versus:** a pilot's Mech is a stock configuration the hello names, with no mode set, so
    every group starts in chain fire.
  - **Co-op:** every pilot is seated with the modes saved on his Mech, the commander from the
    launch's player (`apply_launch`) and each person from his lance place (`coop::seat_people`,
    and `seat_own_roster` for a career Mech on the four scenes that author their own player; a
    craft of the scene's starts in chain fire). The lobby's Mech record (`encode_coop_mech`)
    carries the modes at its version 2, written only when one is set, so a co-op player's lab
    shows them and offers them; a change is sent to the commander with the refit (wire kind 8),
    whose shell judges it as every lab edit and keeps it with the Mech (`lab::commit`), and the
    co-op launch carries it.
- A scene that authors its own player roster (the four without `userstar`) flies the scene's Mech,
  so nothing of the career's Mech applies, as before.

Instant Action's own designs keep their modes where they were (the launch's
`@openmercs/player-modes` resource); nothing of that changed.

## A weapon in several groups (tester feedback item 29, `RULE` 142)

Enhanced's column from `RULE` 142 (ADR 0282, `GroupKeys::Shared`); Classic keeps one group a weapon,
as the original. As in MechWarrior Online and MechWarrior 5.

- **A weapon's groups are a set of five** (`WeaponSlot::groups`, a bit a group), seeded from the
  mount's one group, so a Mech nobody has set flies as under `RULE` 137. A weapon may be in no group.
- **The grid's cell cursor** (`mech::GridCursor`) is the simulation's, so a recording holds it: a
  weapon row and a group column. The row follows the selected weapon (the number keys and Tab, else
  the group cursor) whenever that changes; Up and Down move the row alone, wrapping; Left and Right
  move the column over the five groups, wrapping. The toggle puts the row's weapon in the column's
  group or takes it out. Each is a request input (`MechInput::group_grid`), acting on its press.
- **A group key** fires every weapon in its group, in that group's mode. **A weapon in two held
  groups fires once**: the keys' triggers are one set of slots and a volley opens a ready weapon only.
  **Chain fire walks a group's own members** in slot order.
- **`\`** flips the mode of the cursor's group (the column), not the selected weapon's.
- **The trigger** (the proposed default, written down here): it fires the selected weapon's group
  when the weapon is in one; when it is in several, the cursor's group if that is one of them, else
  its lowest; when it is in none, the weapon alone, as chain fire does. Under group fire the trigger
  is promoted into `;` on that group, as under `RULE` 135.
- **The alpha strike** fires every ready weapon, a weapon in no group too.
- **`Shift+1` to `Shift+5`** still put the selected weapon in one group: its set becomes that group.
- **The mount's one group** (the configuration's selector, what every rule without sets and the saved
  configuration read) stays a member while the weapon has one: the lowest when the toggle takes it out.
- **A recording** writes the grid's presses only on the ticks one is pressed; one made before 142
  replays as flown (one group a weapon).
- **A net game and co-op** fly shared groups under Enhanced on protocol 30 (the proposed default): the
  input carries the grid's presses, the pilot's own status his weapons' sets and the whole cursor,
  which his prediction steps from his own presses and compares (`OwnGroups::shared`). Under this rule
  `\` acts on the cursor's column, moved only by input on the same stream, so item 32's race (a `\`
  within a round trip of a selection) is closed for `\`; it moves to the toggle, whose row follows the
  selection, an order on the reliable stream.

## The screens

- **Desktop:** WEAPON GROUPS in the lab's whole-Mech panel, with the groups in a line beside it,
  opens a window: a row of modes (CHAIN or GROUP under G1 to G5), then a row a fitted weapon with
  its group lit. A window because the lab's right column has no room for a row a weapon: an
  inline panel pushed the funds under the bottom bar. The window closes when the lab is left.
- **Touch:** a fourth step at the lab's head, GROUPS, beside LOADOUT, ARMOUR and ENGINE: the same
  rows, scrolling, with the kit's 48-high segments. GROUPS is not on board 3.

## Tests

- `mercs-campaign`: the two edits (free, pending, refusals, the group's own bits), the accept, the
  `WGRP` chunk (only when set, round trip, a stale record, seven malformed chunks), the launch
  codec's two versions.
- `mercs-coop`: the two edits across the wire.
- `mercs-shell`: the lab's view and actions, DISCARD and ACCEPT, the save round trip and migration,
  the launch built from the career, Classic's note, a co-op lab, and a co-op player's mode set in
  his lab, kept by the commander and launched (item 32).
- `mercs-campaign` (item 32): the lobby's Mech record with and without modes.
- `mercs-session/tests/coop.rs` (archive, item 32): every co-op pilot seated with his Mech's modes
  on bet1scn1 and mcc4scn1, a guest's `\` flipping his own group alone.
- `mercs-server/tests/group_modes.rs` (archive, item 32): two pilots on bet1scn1 with different
  modes, in one process with a prediction each (every compared state agrees, the prediction fires
  the server's shots), Classic's one toggle, and two predicting bots through the loopback, clear
  and at 75 ms with 2 % loss.
- `mercs-session/tests/lab_weapon_groups.rs` (archive): an Atlas set in the lab, launched through
  the codec and flown on bet1scn1. Under Enhanced one tap of group key 1 opens every weapon of the
  group in group fire and group key 2 opens one; the same Mech with no mode set opens one (the
  control); under Classic it opens one.
- `mercs-client`: the touch GROUPS step on three displays with the pad's walk and taps; the
  desktop window worked by the pointer, with fourteen weapons.
