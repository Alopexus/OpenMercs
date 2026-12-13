# ADR 0267: Enhanced's weapon groups each have a fire mode (RULE 135)

Status: built, unflown (2026-12-09, lane wr10-groupmode). `RULE` version 135, Enhanced's column: a fifth value of
`RULE` 129's `group_keys` byte (no byte appended), `GroupKeys::Groups`. Classic does not change (`RULE` 134, ADR
[0266](0266-classic-s-group-keys-follow-the-chain-fire-toggle.md)). **A departure**, the owner's ask, Enhanced's
only.

## His words

2026-12-09, about 21:46, answering whether `RULE` 134 is what he wants: "Our current behaviour for cycling through
weapons in a group under chain fire mode is preferable. We may later add a fuction to switch individual weapon
groups between chain fire and group fire, similar to how mechwarrior 5 does it. Actually.. perhaps we should
explore that, could we have a key for fire-mode toggle of the selected group and have it reflected in the weapon
group selection number squares as it is in Mechwarrior 5 perhaps? That would be a good solution for enhanced mode.
For classic, we may just stick with present behaviour unless you have a good idea for representing this in classic
mode also?" The orchestrator's answer, which he has: yes for Enhanced; Classic keeps the original's one toggle for
the whole Mech (134), because a mode a group is a departure and Classic is the recovery.

## The rule

Enhanced's column from 135 (`mercs_sim::group_keys::GroupKeys::Groups`; the state is the simulation's own,
`PilotRecord::group_fire_by_group`, five flags, every group in chain fire at the start, the shipped state):

- **The toggle** (`TOGGLE_GROUP_FIRE`: `\` on the keyboard, the pad's and the stick's own binding; no new
  binding) **flips the mode of the selected weapon's group**: the group of the slot the number keys, Tab and the
  pad's next weapon select (the row the HUD outlines), else of the group cursor; with neither it does nothing.
  The message bar names the group and the mode it entered, "Group 2: group fire" or "Group 2: chain fire", ten
  seconds at the computer's priority; with speech on the computer also says *Group fire engaged* or *Chain fire
  engaged* (the spoken line cannot name the group, so the bar takes the words either way: a departure from the
  committer's one arm, Enhanced's).
- **A group key follows its own group's mode.** Chain fire: the walk Enhanced flew to 134, unchanged ("our current
  behaviour ... is preferable"): a press selects into the group and steps within it and fires the weapon stepped
  to (the first press on a group the cursor is not in fires its second weapon); held, that weapon re-fires when
  ready. Group fire: the volley Enhanced's group fire flew to 134 (`weapons::group_volley`, `MERCS_GROUP_FIRE`'s),
  every ready weapon of the group at the press, any that comes ready while held.
- **The trigger follows the selected weapon's group's mode**: under chain fire it fires the selected weapon;
  under group fire it is promoted into `;`, as the whole Mech's group fire promoted it. `;` is unchanged (it
  never read the mode).
- The runtime resolves `MechInput::group_fire` to the mode of the group the press names
  (`MissionRuntime::step_weapon_group_commands`), so the Mech's weapon update (`MechState::resolve_group_fire`,
  the volley) is untouched. No `classic_*` function changes.

| Enhanced | chain fire (every group at the start) | group fire |
| --- | --- | --- |
| a group key | that group: select, step, fire the weapon stepped to | that group: every ready weapon together |
| the trigger | the selected weapon | promoted into `;` (one weapon of the cursor's group a press) |
| the toggle | the selected weapon's group to group fire | the selected weapon's group to chain fire |
| the HUD's group square | outlined, numeral green | filled, as before 135 |

**Before 135** (`MERCS_GROUP_KEYS=walk` or `mech`, every Enhanced recording made at 134 or before, a net game):
the same walk and volley with one toggle for the whole Mech (`PilotRecord::chain_fire`), the bar's *Chain fire
engaged* or *Group fire engaged*, every square filled.

## The display

The Enhanced HUD draws a group's number in two places, both now carry its mode at a glance:

1. **The weapons table's GROUP column**: each row's own group's numeral sits on a lit square. Under 135 a group in
   chain fire is that square's **outline** (the lit square's green at a line's strength, 1.5 units) and a group in
   group fire the **lit square** as before. A lost weapon's square stays the dim red one.
2. **The groups' lines beside the left bracket** ("RDY AC/20 + LRM 20 ... [1]"): the numeral's filled square
   under group fire as before; under chain fire its outline with the numeral in the line's green.

Chosen: filled for group fire, outlined for chain fire, because a filled block reads as "together" and an empty
one as "one at a time", it needs no new glyph (the atlas is untouched: memory `glyph-atlas-is-shared`), and it is
the plainest change of a mark that is already there. **Not chosen**: a small link (chain) mark beside the numeral
for a group in chain fire, MechWarrior 5's own wording; it adds a glyph and is a few pixels at the table's size
in the cockpit and in VR. The cockpit's own instruments show no group number (the weapon lamps and the MFD list
the weapons only), so nothing there follows. The VR HUD draws the same table and lines (`draw_vr_grouped`).

**Stills from the seat** (bet1scn1, the remade Atlas `--mech atlas`, Enhanced, the owner's launch environment of
his 16:46 flight that day with both controller levers off, a self-test standing still, the still at 12 s; 1920 by
1080, the Active cockpit's table at the bottom left): `<imports-share>\remake\world\world-remake-10\groupmode\`,
`sheet-groupmode.png` (the table and the groups' line, four rows, 2x) and the whole frames: `r1-before-flown.png`
(the flown build `wr9-1-ad7c5a1b`, every square lit), `r2b-after-chain.png` (135, every group in chain fire: every
square outlined), `r3b-after-group1.png` (`MERCS_SELFTEST_GROUP_FIRE=1`: group 1 in group fire, lit as before),
`r4-after-walk.png` (`MERCS_GROUP_KEYS=walk`: lit as before). Seen: r3b and r4 equal to the pixel; r2b differs
from r3b only within the table and the groups' line (bounding box 299..697 by 403..1009); every after frame
differs from the flown build's also in one patch of ground (1043..1476 by 654..777), the same in all three, which
this rule does not draw (inferred: tonight's merges, such as the ground's early reject). A first version drew the
groups' line numeral unrimmed on the sky under chain fire and it was faint (`sheet-groupmode-v1.png`); it is drawn
with the HUD's rimmed words now. **Not measured**: a still in the headset (the VR HUD draws the same code).

## The measure

One behaviour test, an archive instrument in a session (so the controller the HUD reads is the one measured):
`crates/mercs-session/tests/trigger_cursor.rs`, `each_group_has_its_own_fire_mode` (feature `instruments`,
`MERCS_PRJ` the archive; bet1scn1, the Atlas `atl01std`, Enhanced's column, headless; weapon 1 selected as the
client's first input selects it). The Atlas's ten weapons are all in group 1; the test puts slots 6 to 9 in group
2. After 30 s settled:

- **Chain fire, every group (the start)**: six taps of group key 1, 0.5 s apart, open one weapon each, slots 1, 2,
  3, 4, 5, 0 (ER large laser, ER medium, ER medium, ER small, medium pulse, ER large laser): Enhanced's walk as
  flown, the first tap the group's second weapon. Heat top 6.0 after the first tap, 14.3 by the sixth. A tap of
  group key 2 opens one weapon, slot 7 (machine gun, the group's second).
- **The toggle with weapon 1 selected**: the modes read group 1 in group fire and the four others in chain fire;
  the bar reads "Group 1: group fire". One tap of group key 1 opens all six together, slots 0 to 5; heat top 21.2.
  One tap of group key 2 still opens one weapon, slot 7: group 2 is untouched.
- **The toggle again**: every group in chain fire; the bar reads "Group 1: chain fire" alone (a group's earlier
  line gives way to its new one, so two quick presses never show both).
- **The lever back** (`GroupKeys::Walk`, `MERCS_GROUP_KEYS=walk`): the same toggle is the whole Mech's, and one
  tap of group key 2 opens all four of group 2.

## Recordings, careers, the lever

- No byte is appended; 129's byte takes the value 4 (`save.rs`, `RULESET_VERSION` 135,
  `ENHANCED_GROUP_MODES_VERSION`). **An Enhanced career saved at 129 to 134**, which stored the walk (0) as its
  column, takes 4 and reads as Enhanced (`take_corrections`, an Enhanced check after the Classic one); a career
  of before 129 takes its column; a Custom career keeps its value, and a Classic career that chose the walk
  stays Custom. **A recording made at 134 or older replays as flown**: it decodes its stored byte, the walk with
  one toggle for the whole Mech. A recording made at 135 holds the toggle's presses and the selection, as every
  recording holds the pilot's input, so the group modes replay. The save fixture's fingerprint moves with the
  version (the fixture is Enhanced): `0xf3cf_b0c3_1957_2a27` to `0x3f48_836a_e8ac_c48c`.
- **`MERCS_GROUP_KEYS=walk` (or `mech`) is the lever back**: Enhanced's one toggle for the whole Mech as flown to
  134, a Custom flight. `groups` (or `group`, `each`, `mw5`) gives 135's under Classic too, a Custom flight.
- `MERCS_SELFTEST_GROUP_FIRE=1,3` (a self-test lever) starts those groups in group fire, for a still.

## A net game

The wire carries the toggle's press (`mercs_net::msg::InputState::toggle_group_fire`) and the selection (`Order::SelectWeapon`),
so the server could keep the modes; but a client draws the HUD's squares from its own copy, which the server's
steps do not reach (no snapshot field carries a group's mode or the chain fire flag, and the client's
prediction runs no weapon update). Moving them needs a protocol change. **So a net game under Enhanced flies the
walk with the whole Mech's toggle** (`MatchSettings::ruleset` takes `Walk` in place of `Groups`), as before 135;
its recording stores the walk. Inferred from the code (`mercs-net`'s `msg.rs`, `mercs-netclient`'s
`predict.rs`), not flown.

## Not built

- **A group's mode kept between missions.** It would live on the Mech's record in the career (`save.rs`'s Mech
  chunk, beside the weapons' group assignments, a `MECH_VERSION` 5 with five bits), set from
  `PilotRecord::group_fire_by_group` at the mission's end and given to the runtime at the seat; a recording would
  need the start modes in its head (or an input at tick 0, as the start weapon is). Today every mission starts
  with every group in chain fire.
- Classic: nothing (134 stands).
- Not flown.
