# ADR 0272: Enhanced's held group keys each fire their own group (RULE 137)

Status: built, unflown (2026-12-10, lane wr12-groupfire). `RULE` version 137, Enhanced's column: a sixth value of
`RULE` 129's `group_keys` byte (no byte appended), `GroupKeys::Together`. Classic does not change (`RULE` 134, ADR
[0266](0266-classic-s-group-keys-follow-the-chain-fire-toggle.md): "Leave it so"). **A departure**, the owner's ask,
Enhanced's only.

## His words

Checklist 9, block 8, flown 2026-12-10 on `bet1scn1` in the Atlas, Enhanced, of `RULE` 135 (ADR
[0267](0267-enhanced-s-weapon-groups-each-have-a-fire-mode.md)): "This is good, however I still want to be able to
fire other weapon groups while one is already being fired (trigger button held down, in this case, left click) for
example, group 1 is on group fire, the player is holding down left click to keep all weapons in group 1 firing
constantly, and then they also press fire for weapon group 2 (right click) weapon group 1 should continue firing
and weapon group 2 (in either group fire or chain fire mode, as it is currently set) should then also fire."

## The cause

Seen, headless: his flight of that block (`<flight-runs>\fleet-e-bet1scn1-20261210-200818`, recorded at
136) replayed into the Atlas mission under Enhanced's 135, printed tick by tick from 12,700 (an instrument kept
out of the tree). His groups then: group 1 (slots 4 to 9) in group fire, group 2 (slots 0, 2, 3) in chain fire,
group 3 in group fire; weapon 3 selected.

- Group 1 held from tick 12,752: the volley, then each weapon re-opening as it recycled.
- Group 2 pressed at tick 13,262 with group 1 held: **nothing of group 2 opened** in four presses held together
  with group 1 (13,262 to 14,038). The client names one held group a frame in turn (`next_group` in the client's
  `main.rs`: the simulation, the recording and the wire carry one group command a tick), so the simulation saw
  `fire_group` 2, 1, 2, 1 and never none. **The Mech's one fire latch** (`MechState::group_latched`, the
  original's `+0xE40` bit 0), set by group 1's press, never cleared; on group 2's ticks the walk's press
  (`MechState::resolve_group_fire`, `mech.rs`) returned at the latch, and the walk's held re-fire is the one
  group cursor, which was in no group.
- At tick 14,825 one weapon of group 2 opened beside group 1: only because an earlier tap had left the cursor
  on it, and only that one.
- The highlight was not the cause: the HUD's row (the number keys' weapon) stayed on weapon 3 throughout.

A group key in group fire pressed while another is held did fire under 135, through the volley's sustain on its
own frames: the fault was a chain fire key, and any key's press beside a held one.

## The rule

Enhanced's column from 137 (`mercs_sim::group_keys::GroupKeys::Together`): everything 135 does (the modes, the
toggle on the selected weapon's group, the HUD's squares), and **each held group key fires its own group in that
group's own mode, whatever other group keys are held**.

- The client sends every held key, a bit a group (`MechInput::fire_groups`, from every device: keys, mouse
  buttons, pad, stick), beside the frame's one `fire_group` as before.
- Each key has **its own fire latch** (`MechState::key_latches`): set by its press, cleared on an update it is
  not held. Its press, in its group's mode:
  - **group fire**: every ready weapon of the group opens (`weapons::group_volley`); held, each re-opens as its
    recycle ends (the volley's sustain, now on every tick rather than on its frames in turn);
  - **chain fire**: the walk's press on its group (select into it unless the cursor is there, step, fire the
    weapon stepped to: the first press on a group the cursor is not in fires its second weapon, as flown); held,
    the weapon its press fired re-fires at its recycle (`MechState::key_slots`).
- **The trigger and `;`** keep the Mech's latch and see no group key: beside a held key they do exactly what they
  do alone under 135 (the trigger fires the selected weapon under chain fire, is promoted into `;` under group
  fire).
- **The highlight**: the HUD outlines the number keys' weapon, else the group cursor. The number keys' weapon does
  not move for a group key, so with two keys held the row stays where it was: no flicker. Where no weapon is
  selected (`MERCS_START_WEAPON=none`) the row follows the cursor, which moves only on a chain fire key's
  press (to the weapon it fired), never while keys are held. Chosen as the least surprising: the row is the
  pilot's own choice and the group keys never took it.

No `classic_*` function changes; the walk's functions are called as before and unchanged.

## The measure

One behaviour test, an archive instrument in a session: `crates/mercs-session/tests/trigger_cursor.rs`,
`held_group_keys_each_fire_their_own_group` (feature `instruments`, `MERCS_PRJ` the archive; bet1scn1, the Atlas,
Enhanced's column, slots 6 to 9 put in group 2, group 1 in group fire; the keys sent as the client sends them).

Group 1 held alone 2 s, then group key 2 held beside it 4 s (both keys held as two mouse buttons are: a frame
three ticks, each frame's `fire_group` one of the two in turn, `fire_groups` both). Opened cycles counted by
group, the heat's top, the rounds the bins gave:

| case | group 1 opened | group 2 opened | heat top | rounds |
| --- | --- | --- | --- | --- |
| 137, group 1 alone 2 s | 15 (all six, then re-opening) | 0 | 44.1 | 0 |
| 137, + group 2 in chain fire 4 s | 26 | 12 (slot 7, the machine gun, the group's second: the walk's press, then its held re-fire) | 129.2 | 12 |
| 137, + group 2 in group fire 4 s | 26 | 26 (slots 6 to 9 at the press, then each as it recycles) | 141.2 | 64 |
| 137, trigger on slot 7 (group 2, chain fire) + group 1 held 2 s | 15 | 6 (slot 7, the trigger's) | 44.1 | 6 |
| **135 as flown** (`groups`), + group 2 in chain fire 4 s | 26 | **0** | 129.2 | **0** |

The last row is his report reproduced (the control: the same inputs under the lever back fire nothing of group
2). The HUD's row stayed on weapon 1 in every 137 case; the cursor went to slot 7 at group 2's chain fire press.
135's own instrument (`each_group_has_its_own_fire_mode`) passes unchanged under 137's column: one key at a time
is 135's.

**His own flight under 137** (the same instrument, the recording's inputs from tick 12,700 to 15,000; a recording
at 136 holds no `fire_groups`, so the held keys were inferred: every group its `fire_group` names within four ticks
either side, inferred and not recorded): group 1 opened 87 cycles under both rules; group 2 opened 4 under 135
(three lone taps and the one the cursor happened to be on) and 11 under 137, one for each of his group 2 presses
made while group 1 was held (13,262, 13,371, 13,525, 14,766, 14,809, 14,857 and 14,900 to 14,943 among them),
each about 55 ticks after the press as his lone taps are. The HUD's row stayed on weapon 3 throughout.

## Recordings, careers, the lever

- No byte is appended; 129's byte takes the value 5 (`save.rs`, `RULESET_VERSION` 137,
  `ENHANCED_KEYS_TOGETHER_VERSION`). **An Enhanced career saved at 135 or 136**, which stored 135's modes (4) as
  its column, takes 5 and reads as Enhanced (`take_corrections`); one saved before 135 with the walk moves through
  135's correction to today's column; a Custom career keeps its value. **A recording made at 136 or older replays
  as flown**: it decodes its stored byte. A recording made at 137 holds `fire_groups` in each step's actions
  (written only when a key is held, so a flight with no group key held is stored as before). The save fixture's
  fingerprint moves with the version (the fixture is Enhanced): `0xac1e_a3f9_feb5_f7b7` to `0x720f_4c7b_7b03_3451`.
- **`MERCS_GROUP_KEYS=groups` is the lever back**: 135 as flown, a Custom flight. `together` (or `both`, `held`,
  `all`) gives 137's under Classic too, a Custom flight.

## A net game

The wire carries one group a tick (`mercs_net::msg::InputState::fire_group`), not every held key, and a net game
already flies the walk with the whole Mech's toggle in place of 135 (ADR 0267): `MatchSettings::ruleset` takes the
walk in place of 137 too. Nothing moves there.

## Not built

- The wire's held keys (a protocol change), so a net game could fly 135 or 137.
- Classic: nothing (134 stands).
- Not flown.
