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
- **A net game and a co-op mission** fly one toggle for the whole Mech (no message carries a
  group's mode), so modes are unread there. A co-op player's lab sets groups, which are sent to
  the commander as lab edits (wire kinds 7 and 8) and flown, and offers no mode.
- A scene that authors its own player roster (the four without `userstar`) flies the scene's Mech,
  so nothing of the career's Mech applies, as before.

Instant Action's own designs keep their modes where they were (the launch's
`@openmercs/player-modes` resource); nothing of that changed.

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
  the launch built from the career, Classic's note, a co-op lab.
- `mercs-session/tests/lab_weapon_groups.rs` (archive): an Atlas set in the lab, launched through
  the codec and flown on bet1scn1. Under Enhanced one tap of group key 1 opens every weapon of the
  group in group fire and group key 2 opens one; the same Mech with no mode set opens one (the
  control); under Classic it opens one.
- `mercs-client`: the touch GROUPS step on three displays with the pad's walk and taps; the
  desktop window worked by the pointer, with fourteen weapons.
