# ADR 0260: Classic's chain trigger as the original's, with one weapon cursor (RULE 133); the weapon cycle's click

Status: built, unflown (2026-12-08, lane wr8-trigger). `RULE` version 133, Classic's column: a third value of
`RULE` 129's `group_keys` byte (no byte appended). The weapon cycle's click is a sound of both presets, no rule.
Amends [0241](0241-an-ai-pilot-with-a-mode-fires-its-whole-group.md) (its amendment of 2026-12-08, `RULE` 129).

## His words

Checklist 6 (2026-12-08), D3, the chain trigger's own press (the original fires the cursor's weapon only if it is
ready at the press, never later, plays the not-ready sound, the release steps the cursor; flown: fires the
weapon the number keys selected, fires a recycling one when it comes ready if held, no sound, no step):
**"Recover it in classic."** D4, one cursor owned by the simulation: **"One cursor under classic only is fine I
think, we'll see how it lands and then decide."** So it is built with a lever back, and he decides after flying
it. Of the weapon cycle's sound (2026-12-08, about 14:35): **"The weapon cycle sound goes in."**

## What the original does (both builds; `<lane-notes>/wr7-r-trigger.md` section 4, `wr8-r-cycle.md`)

- **The chain trigger** (`+0x25`, a level input; chain fire is the shipped default): on the press
  (`0x1006BF29`, 8-bit `0x100607E7`) the Mech's fire latch (`+0xE40` bit 0) is set; if the cursor's slot is
  ready (state 1) its cycle opens, else the busy sound `WEPNBUSY` (`0x15D`, 0.372 s;
  `0x10007134(0x15D, 100, 0x40, 5, 0x32)` at `0x1006C00A`, 8-bit `0x10060861`) plays and nothing opens. Held, no
  second opening: a repeating class re-fires at each recycle (state 3), a non-repeating one fires once a press,
  and **a weapon not ready at the press never fires on that press**. The release (`0x1006C021`), the first
  update with no fire command held, clears the latch and steps the cursor one slot within its group
  (`0x1006CC81(mech, 0)`), whether or not the press fired. The trigger is the last of the latch's commands
  (`+0x27`, `+0x2D`, the three group keys, `+0x25`).
- **One cursor**, `+0xDE0`: the trigger fires it, the group keys select into it (`0x1006CFF2`, which refuses a
  destroyed slot), every release steps it, the weapon cycle (`weapon_cycle`, `0x1006CD92`, 8-bit
  `0x100610D0`) moves it to the next slot that holds a weapon, wrapping, across any group, skipping nothing
  else; the group cycle (`0x1006CEA4`) to the lowest selectable, undestroyed slot of the next non-empty group.
  The HUD's weapon column (`0x1006BAA3`) and overlay (`0x100333F8`) read it alone. **There is no
  select-by-number action** in the input map (90 records) or GAMEKEY (190 actions).
- **The weapon cycle's click**: `MECWPTG1` (`0x112`, 0.209 s) at volume 50 before the cycle's call
  (`0x1003B8EF`-`0x1003B92E`, 8-bit `0x1002B19A`), gated only by `mech+0xDE8 == 0` (only zero is stored, so
  open): **every press**, also with one weapon. The group cycle plays none.

## The rule

**`GroupKeys::Cursor`** (`mercs_sim::group_keys`, `mercs_campaign::ruleset::GroupKeys`; the byte's value 2) is
**Classic's column from 133**: everything `Sweep` does (`RULE` 129 unchanged), and:

1. **The chain trigger is the latch's last command** (`MechState::sweep_group_keys`, `press_cursor_trigger`):
   on the press, with no group command held and the latch clear, the latch is set and the cursor's slot opens
   if it is ready (`ai_group_fire::sweep` over that slot alone: ready, not destroyed, not parked); else nothing
   opens and `MechState::busy_press` is raised, which the runtime turns into `0x15D` for that pilot,
   non-positional at volume 100, once a press (a destroyed slot included; no cursor, nothing). The slot's own
   `armed` latch is not used: the trigger reaches no slot through `update_slot`'s trigger, only the held
   sustain of what the press opened (a repeating class re-opens at its recycle while held). Under group fire
   the trigger is promoted into `;` as before and sweeps the cursor's group.
2. **The release** steps the cursor within its group after a trigger press as after a group key: one latch,
   one release.
3. **One cursor, design B (the controller mirrors the simulation's cursor)**: at the top of
   `MissionRuntime::step_pilot` a slot the input names (`MechInput::selected_weapon`: a number key, Tab, or the
   mirror) writes `MechState::group_cursor`, none keeps it, and the input every reader takes carries the
   cursor (the trigger, the lock's weapon, the convergence ray, the group assignment); the jettison and the
   player pass's cues read the cursor after the update. After each step `Session::step_pilots` writes every
   pilot's cursor into his `PlayerController`, so the HUD (every one: Classic's, Enhanced's, the cockpit's, the
   VR HUD's, the reticle, the lead marker), Tab's `cycle_weapon` and the next step's input read the one cursor
   with **no client change, no new `SimInput` and no wire change**. Design A (the client reads
   `group_cursor` at its four call sites) would have touched the client and still needed a mirror for a net
   client; B is one seam in the runtime and one write-back in the session.
4. **The number keys** are the port's own (the original has no such action): under 133 a number key writes the
   one cursor to the slot it names; a missing slot is refused (the client's `weapon_count` test and the
   runtime's bound); **`0` does nothing** (`Session::apply_input_for` refuses `SelectWeapon(None)`), because
   the original has no key that empties the cursor.
5. **Tab, the pad's and the stick's next weapon** already step the port's selection to the next slot, wrapping,
   across groups, skipping nothing: the original's `weapon_cycle` (every slot of the port's list carries a
   weapon). Under 133 they read and write the one cursor through the mirror.
6. **The group cycle** (`'`, `next_weapon_group`) already puts the cursor on the lowest selectable, undestroyed
   slot of the next non-empty group. `first_selectable_in` keeps its test without the destroyed check: under
   129 and 133 the group keys' select is `sweep_group_keys`'s own scan, which has it; `first_selectable_in`
   serves the walk and the AI's alpha strike, which this rule does not touch.

**Before** (`Sweep`, `RULE` 129's Classic, every Classic recording made at 129 to 132, `MERCS_GROUP_KEYS=sweep`):
the trigger fired the number keys' slot through its own `armed` latch, a recycling weapon as soon as it came
ready if held, no sound, no step, beside the group keys' cursor. **Enhanced is unchanged** (`Walk`).

## The measure (`crates/mercs-session/tests/trigger_cursor.rs`, feature `instruments`; bet1scn1, an Atlas `atl01std`, a session, so the controller the HUD reads is the one measured)

| | Classic (133) | Classic, `sweep` (129, before) |
|---|---|---|
| log | `group keys: Cursor` | `group keys: Sweep` |
| key 1 | cursor 0, the HUD's row 0 | the group keys' cursor none, the HUD's row 0 |
| trigger tap | the ER large laser (slot 0) opens | the same |
| release | cursor and row step to 1 | nothing steps |
| key 1 again, the trigger held 3 s while the laser recycles | `0x15D` once; the laser never re-opens (only the tap's own cycle's first shot leaves in the phase); Ready at the end | the laser opens as soon as it is ready and re-fires: 3 first shots, no sound |
| release | cursor and row step to 1 | nothing |
| key 0 | cursor and row stay 1 | the row empties |

## Recordings, careers, the lever

- No byte is appended; 129's byte takes the value 2 (`save.rs`, `RULESET_VERSION` 133,
  `CLASSIC_ONE_CURSOR_VERSION`). **A Classic career saved at 129 to 132**, which stored the sweep as its
  column, takes the cursor and reads as Classic (`classic_group_keys_of`, at `take_corrections` and the Classic
  test), as the owner said "Yes." of 127 and 128; one saved before 129 takes the column. **A recording made at
  132 or older replays as flown**: it decodes its stored byte (the sweep, two cursors, or the walk). The state
  hash holds no cursor, so a cursor drift in a replay would go unseen by a checkpoint; the 11 replays and the
  soak pin `Walk` and do not move.
- `MERCS_GROUP_KEYS=sweep` flies `RULE` 129's Classic (a Custom flight); `cursor`, `classic`, `original` and
  `on` the new value; `walk` as before. The review launcher's Classic block sets `MERCS_GROUP_KEYS=classic`,
  which now means the new value: its line does not change. `preset_restart`'s Classic list likewise.

## A net game

The cursor is the simulation's, the server's in a net game, and no message carries it: a net client's HUD reads
its local controller, which the server's steps (a release, a group key's select) would not reach, and its
prediction does not run the weapon cycles (`mercs-netclient/src/predict.rs`). Another lane holds the protocol,
so **a net game resolves the column to `Sweep`** (`MatchSettings::ruleset`: two cursors, as flown and as
merged), and its recording stores the sweep. A question for the owner: one cursor in a net game needs the
cursor on the wire (a snapshot field or an order back to the client).

## The weapon cycle's click (both presets, no rule)

`MissionRuntime::request_weapon_cycle_sound` asks for `0x112` for a pilot, non-positional at volume 50; the
client's `cycle_weapon` (Tab, `FlightCommand::NextWeapon` from the pad and the stick) asks for it on every
press, before the step, also when the cursor does not move. A number key and the group cycle ask for none, as
in the original. **Both presets**: a recovery of what the original plays. It is a sound only: no ruleset byte,
no recording or fingerprint moves. In a net game the pilot who pressed hears it from his own copy's list; no
other pilot hears it (it is non-positional, his own cue). **`MERCS_CYCLE_SOUND=off`** puts the silence back.
The remade sound library does not attach to it (a `SoundCue::Unnamed` request): the archive's sound plays
under both presets, as `0x15D` does.

## What cannot be reproduced exactly

The original samples its inputs once a frame, about 2.5 ticks (memory `a-threshold-is-per-update`); here a
press is a tick's. A tap shorter than a frame there is a tick here; a repeating weapon's state-3 re-fire is
checked per tick and comes up to about 2 ticks sooner. The cursor's starting value was not established when
this rule was built (the port started with no cursor, and a trigger pulled before a number key, Tab or a group
key fired nothing): it is now, slot 0, below (2026-12-08, the cursor's start).

## Not built

`;` swallowed under group fire and an empty bin clearing the latch (D5, D6: he keeps them as built).

## 2026-12-08 (evening): the cursor's start, and an empty group (lane wr8-cursor0; no ruleset version)

**What the original does** (both builds; `<lane-notes>/wr8-r-start.md`, seen). Every writer of `+0xDE0` was
read. The Mech init (`0x100380D0`, 8-bit `0x10028C20`) stores 0 in it (`0x10038219`, 8-bit `0x10028D43`); the
spawner (`0x10051DA0`) runs the loader (`0x1002F9E0`, called at `0x10051F76`; 8-bit `0x100224F0` at
`0x1003C1B2`) and then the init (`0x10052033`; 8-bit `0x1003C22F`). The loader fills the slots contiguously from
0 in the MEK weapon array's order (`0x1003080E`-`0x10030B1F`; 8-bit `0x10022C98`-`0x10022E3A`), so slot 0 holds a
weapon whenever the Mech carries one. No mover (`0x1006CD92`, `0x1006CEA4`, `0x1006CFF2`, `0x1006CC81`,
`0x1006D3C6`) is called on the spawn path, and no -1 is ever stored. Player and AI alike. The HUD (`0x1006B8A0`)
lights the row equal to `+0xDE0` (`0x1006BAA3`): slot 0 on the first frame. So the first trigger press fires
slot 0 if it is ready, else plays `0x15D`. **The port started with nothing selected in both presets**: the
simulation's `group_cursor` and the controller's `selected_weapon` were `None`, so the trigger fired nothing
and no weapon was lit until a weapon key was pressed (under Enhanced `cursor_trigger` needs `selected_weapon`;
under 133 `press_cursor_trigger` returns on `None`). The AI's `unwrap_or(0)` already matched.

A recovery of the original's behaviour, so **both presets**, in three points:

1. **Classic's one cursor (`Cursor`) starts on slot 0**: `MissionRuntime::start_one_cursor`, called by the
   assembly (`assembly::install_world`) where the runtime takes `rules.group_keys`, sets every pilot's
   `group_cursor` to `Some(0)` when his Mech carries a slot; `Session::new` mirrors it into the controllers
   (`Session::mirror_cursor`, the same write-back the step makes), so the HUD lights slot 0 before the first
   step and the first trigger press fires it (or asks for `0x15D`).
2. **Enhanced and `Sweep` start on weapon 1 by an input, not a rule**: a mission started for play
   (`App::new`, every flight that opens a window: a campaign's launch, instant action, a direct scene, a
   preset restart, a net game) gives the pilot's own first input, `SelectWeapon(Some(0))`
   (`Client::select_start_weapon`), applied at once and recorded at the flight's head (tick 0). A replay feeds
   only what was recorded (the input is refused under a playback, as every live input is), and a net client
   flying a recorded flight (`--net-flight`) adds none. **`MERCS_START_WEAPON=none`** (or `off`) puts the start
   before back: no selection, the trigger fires nothing until a weapon key. Under `Cursor` the input repeats
   what the simulation already holds.
3. **Under `Cursor` only, a group key that names a group with no selectable weapon leaves the cursor where it
   is** and opens nothing (`MechState::sweep_group_keys`): the original's `0x1006CFF2` writes `+0xDE0` only
   when it finds a slot (`0x1006D107`); the latch is set as before, so the release steps the cursor within its
   own group, as the original's does. `Sweep` stays `RULE` 129 exactly (it writes `None`).

**No ruleset version.** Point 1 amends 133 itself: 133 has been in no flight build, and no recording stores it
but this rule's own lanes' test recordings, which now start on slot 0. Point 3 is likewise 133's alone. Point 2
is an input the client makes, recorded like any other, so a recording made before holds none and replays as
flown: no byte, no `SimInput` variant, no wire or protocol change, and the state hash (which holds no cursor)
does not move. The 11 replays and the soak do not move.

**A net game.** A joining pilot's `App::new` sends the same selection as his first order
(`Order::SelectWeapon(Some(0))`, which exists): the server's controller for him and his own copy both select
slot 0, so his first trigger press fires it. A net game resolves `Cursor` to `Sweep` (above), so point 1 and
point 3 do not reach it.

**The measure** (`trigger_cursor.rs`, bet1scn1, an Atlas `atl01std`, a session; the client's first input
given as `select_start_weapon` gives it; a tap of the trigger each second with no key):

| | Classic (133) | Classic, `sweep` (129) | Enhanced |
|---|---|---|---|
| before any input: cursor, the HUD's row | 0, 0 | none, none | none, none |
| after the client's first input: the HUD's row | 0 | 0 | 0 |
| the first tap that fires | 7 s: slot 0 (ER large laser) | 7 s: slot 0 | 7 s: slot 0 |
| the same, `MERCS_START_WEAPON=none` (the instrument's `MERCS_TRIGGER_START=none`) | 7 s: slot 0 | none in 30 s | none in 30 s |

Taps at 1 to 6 s do nothing in any column: a mission opens powered down and the reactor is starting (power
state 1, `RUNNING` from about 7 s on bet1scn1); a press while the Mech is not live is no press (no latch, no
`0x15D`, no step). Whether the original's trigger plays `0x15D` during the start-up is not established.

**Tests.** `under_rule_133_the_chain_trigger_fires_the_one_cursor_if_ready` gains the start (the cursor on 0
before any input, a trigger press with no key opens slot 0, the release steps it to 1) and the empty group (a
group key naming group 4, which holds nothing, leaves the cursor on 3 and opens nothing); no assertion of it
moved (its fixture now starts as the assembly does; under the sweep and the walk the cursor stays `None`, as
asserted). The client's archive test `a_scene_plays_its_shots_over_its_flight` flies its recorded flight
through `App::new` and asserts the selection at the flight's head and that a replay adds none.

## 2026-12-09: amended by [0266](0266-classic-s-group-keys-follow-the-chain-fire-toggle.md) (`RULE` 134)

The owner flew this rule on checklist 8 and asked that a group's fire button fire one weapon a press under chain
fire and the group together only under group fire. Classic's column is now the byte's value 3: this rule's
trigger and one cursor ("Good.", line 1.5), and under chain fire a group key selects into its group and acts as
this trigger on it; under group fire it sweeps. This rule as he flew it is `MERCS_GROUP_KEYS=cursor`; a net game
under Classic now flies the walk.
