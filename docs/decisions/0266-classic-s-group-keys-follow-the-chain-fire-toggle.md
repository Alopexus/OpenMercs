# ADR 0266: Classic's group keys follow the chain fire toggle (RULE 134)

Status: built, unflown (2026-12-09, lane wr10-chainfire). `RULE` version 134, Classic's column: a fourth value of
`RULE` 129's `group_keys` byte (no byte appended), `GroupKeys::Toggle`. Amends
[0260](0260-classic-s-chain-trigger-and-one-weapon-cursor.md) (`RULE` 133) and, through it,
[0241](0241-an-ai-pilot-with-a-mode-fires-its-whole-group.md) (`RULE` 129). **The owner's correction**: a
departure from the original only in which button carries the behaviour.

## His words

Checklist 8 (2026-12-09), block 1, the line "Rule 129, the group keys sweep", flown in Classic on bet1scn1 in the
Atlas: **"This might not be quite right. All weapons are firing together in chain fire mode which is not the
correct behaviour (recovered or otherwise). What should be happening is our old behaviour, one weapon is fired at
a time and marched through with each click of that weapon group's fire button, they should only fire together in
group fire mode."** Of `RULE` 133's trigger (line 1.4): "Held off until the correction from above." Of its one
cursor (line 1.5): **"Good."**

## What the original does (lane read-chain, 2026-12-09)

The read: `<imports-share>\remake\world\world-remake-10\read-chain\read-chain.md`, both builds, the
same at every point (its sections 1 to 4, seen unless marked):

- **A group key** (`+0x28`-`+0x2A`) selects into its group (`0x1006CFF2`) and sweeps every ready weapon of it
  (`0x1006D4F2`); the chain fire flag `[0x100A1128]` is never tested on that path. ADR 0241's reading stands:
  `RULE` 129 is the original's group keys, under either state of the toggle.
- **The trigger** (`+0x25`) under chain fire fires the highlighted weapon if it is ready (`0x1006BF6D`), else the
  busy sound `0x15D`; its release steps the highlight to the next weapon of the same group (`0x1006C021`). Under
  group fire the held trigger is promoted into `+0x27` and sweeps the highlighted group.
- **The game's help says the same**: "Chain-Fire lets you automatically advance to your next available weapon,
  firing each weapon within that group one at a time"; "Spacebar: Fires a weapon, or group of weapons if
  Group-Fire is engaged".
- **Every shipped input map** puts the left mouse button and the stick's first button on the trigger; the three
  group keys are keypad keys only. In the port his mouse buttons are the group keys (`mercs-client`'s
  `main.rs`, "the left button is no longer the trigger"), and his three Classic bet1scn1 recordings of today hold
  group-key presses and toggles and not one trigger press. **So what he describes is the original's trigger,
  flown here on buttons that are group keys** (inferred by the read: the button he fired with in the original was
  the trigger).

## The rule

Classic's column from 134, `GroupKeys::Toggle` (`mercs_sim::group_keys`; `MechState::group_key_trigger`, set by
the runtime each step for a seated pilot from the rule and his toggle):

- **Under chain fire (the shipped state) a group key is the original's trigger on its group.** The press selects
  into the group as `0x1006CFF2` does (the cursor kept if it is in the group, else the group's first selectable,
  undestroyed slot; a group with none leaves the cursor and opens nothing), then does what `RULE` 133's trigger
  press does on the cursor's slot: it opens if it is ready at the press; else nothing opens on that press however
  long it is held, and the busy sound plays once. Held, only a repeating weapon under the cursor re-fires at its
  recycle. **The release steps the cursor to the next weapon of the group**, so the next press fires the next
  weapon: one weapon a click, the group marched through. The highlight (the one cursor) is always the weapon the
  next press fires.
- **Under group fire a group key sweeps its group**, `RULE` 129's: every ready weapon opens at the press.
- **`;`, the trigger and the one cursor are `RULE` 133's**, unchanged: the trigger fires the cursor's weapon if
  ready under chain fire and is promoted into the sweep under group fire; `;` sweeps the cursor's group; the
  number keys, Tab, `'`, the group keys and every release move the one highlight; `0` does nothing.

**Which weapon a group key fires, and where the highlight goes**: the cursor's weapon after the select, and the
release steps it within the group (`0x1006CC81(mech, 0)`: wraps, passes a destroyed or unselectable slot, not a
recycling one). The first press on a group the cursor is not in fires the group's first weapon. **This is not the
port's walk from before 129**, which stepped on the press and fired the weapon it stepped to (a first press fired
the group's second weapon) and, under group fire, volleyed with `weapons::group_volley`, which opens any weapon of
the group that comes ready while the key is held, launchers included. The walk stays reachable by its lever.

**A recovery or his correction**: his correction. The behaviour is the original's trigger, recovered by 133; that
a group key carries it under chain fire is a departure (the original's group keys sweep in both states), made on
his words because his fire buttons here are the group keys. A no-rule alternative that is the original to the
letter (the read's section 5): bind the trigger to his fire button and choose the group with `'`; it loses one
button a group, which the original never had on a mouse or a stick.

## Enhanced, unchanged (from the code, `MechState::resolve_group_fire` and the volley)

Enhanced's column is the walk (`GroupKeys::Walk`), with `MERCS_GROUP_FIRE` unset:

| | chain fire (shipped) | group fire |
| --- | --- | --- |
| a group key | select into the group, step within it, fire the weapon stepped to (a first press fires the second weapon); held, that weapon re-fires when ready | the whole group together (`group_volley`); held, any weapon of it re-opens when ready |
| `;` | step within the cursor's group and fire that weapon | the same, one weapon a press |
| the trigger | the number keys' weapon, fired as soon as it is ready while held; no sound, no step | promoted into `;`: one weapon a press |
| cursors | two: the number keys' and the group keys' | two |

Classic's column (`Toggle`), side by side:

| | chain fire (shipped) | group fire |
| --- | --- | --- |
| a group key | select, then the cursor's weapon if ready (else the busy sound); the release steps | every ready weapon of the group at the press |
| `;` | every ready weapon of the cursor's group | the same |
| the trigger | the cursor's weapon if ready (else the busy sound); the release steps | promoted: every ready weapon of the cursor's group |
| cursors | one | one |

## The measure

One behaviour test, an archive instrument in a session (so the controller the HUD reads is the one measured):
`crates/mercs-session/tests/trigger_cursor.rs`, `the_group_key_follows_the_toggle` (feature `instruments`,
`MERCS_PRJ` the archive; bet1scn1, the Atlas `atl01std`, Classic's column, headless). After 30 s settled, all ten
weapons in group 1 (`fire_group` 0):

- **Chain fire**: ten taps of the group key, 0.5 s apart, open one weapon each, slots 0 to 9 in order (ER large
  lasers, ER medium, ER small, medium pulse, machine guns, LRM 20s); each release steps the cursor and the HUD's
  row together (9 wraps to 0); no busy sound. Heat: top **6.0** after one tap (the one-weapon press's figure of
  checklist 6); top 14.9 over the ten taps, **7.5** at the end of the tenth.
- **Group fire** (`\` pressed once): one tap opens all ten; heat top **21.2** (129's one-tap figure).
- **The trigger** under chain fire, as 133's: a tap fires the cursor's weapon (slot 0) and the release steps the
  cursor to 1.

The same file's 133 instrument now flies 133 by the field (`group_keys: Cursor`) beside a row for 134: the
trigger rows read the same under both (the first tap acts at 7 s; a press held 3 s on the recycling laser, the
busy sound once). The unit test `under_rule_133_the_chain_trigger_fires_the_one_cursor_if_ready` (`mercs-sim`)
gains the toggle's block: under chain fire group key 1 opens 0, then 1, then nothing on the recycling 2 with the
busy sound, the release marching the cursor (2 wraps to 0); group key 0 selects slot 3 and opens it; under group
fire group key 1 opens 0, 1 and 2 together. The 129 instrument (`tests/group_keys.rs`) flies 129 by the field.

## Recordings, careers, the lever

A Classic career saved at 129 to 133, which stored the sweep (1) or the cursor (2) as its column, takes the toggle
(3) and reads as Classic (`classic_group_keys_of`, at `take_corrections` and the Classic test); a Custom career
keeps its value. **A recording made at 133 or older replays as flown** (the byte as stored). The save fixture's
fingerprint moves with the version (`0x8062_341a_e4d8_9e3a` to `0xf3cf_b0c3_1957_2a27`).

`MERCS_GROUP_KEYS` (every value against the column makes a flight Custom):

| word | gives |
| --- | --- |
| `toggle`, `march`, `chain`, `classic`, `on` | `RULE` 134 (Classic's column) |
| `cursor`, `original` | `RULE` 133 as he flew it on checklist 8: a group key sweeps under either state |
| `sweep` | `RULE` 129 as checklist 6 had it: the sweep, two cursors, the trigger firing the number keys' weapon when ready |
| `walk`, `one`, `before`, `off` | the port's walk before 129 (Enhanced's column), `MERCS_GROUP_FIRE` as before |

## A net game

The wire carries no cursor (ADR 0260), and the toggle's march steps a cursor a client cannot see, whose own
controller would write it back. **A net game under Classic flies the walk** (`MatchSettings::ruleset` takes
`Walk` in place of `Toggle`): the nearest thing to his words that needs no wire change. Under chain fire a group
key fires one weapon a press (the walk's: the select, the step, the weapon stepped to; the first press on a group
fires its second weapon); under group fire the whole group together (the volley). Two cursors, as before 129; the
trigger fires the number keys' weapon. Its recording stores the walk and replays as flown. A net game made under
`MERCS_GROUP_KEYS=cursor` keeps 133's substitute, the sweep. The toggle on the wire is a later change, his word
today.

## Not built, not measured

- Not flown.
- Key autorepeat on a held group key: not measured.
- The busy sound during the reactor's start (133's open question) is unchanged.
