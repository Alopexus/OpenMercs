# The VR controllers: what each one presses, and what to try

Status: **built 2026-10-03 (V6b), not flown.** A VR flight
(`MERCS_VR=1`, V2's frame loop) installs them as the session is created
(*Where they are installed*, below); `xr_clear --controllers` shows them in
the headset without a mission.

The controllers are read as a gamepad. Every binding, menu and the Command
Computer then work as they do on a pad, and `controls.json` stays the one
place that says what a button does. What changes per controller is how its
controls make the pad's sixteen buttons. That is a **scheme**, and there
are three, so they can be tried in flight. Code:
`crates/mercs-xr/src/input/scheme.rs`. Decision record:
[ADR 0046](decisions/0046-vr-through-openxr.md).

## The pad's L3, R3, View, Menu and D-pad today

The owner's question (answer 8 to wave 1): are the stick clicks free? **No.**
Every control below is already bound by the default layout (layout 3,
`pad_bindings.rs`; the Controls page shows the same). View's tap is the
autopilot, and View held gives every other button its second action.

| Pad control | First layer | View held | This client's keys | The original's keys |
| --- | --- | --- | --- | --- |
| **L3** | full stop | jettison ammunition | `S` stops; `K` | `THROTTLE_STOP` `1`; `JETTISON_AMMO` `k` |
| **R3** | recentre the torso | **the Command Computer** | `Home`; `B` | `torso_pan_reset` and `torso_tilt_reset` keypad 5 (`INPUTW.MAP`); `STARMATE_MENU` `b` and `CTRL+F1` |
| **View** | tap: the autopilot; hold: the second layer | — | `H` | `TOGGLE_AUTOPILOT` `a` |
| **Menu** | the mission menu | objectives | `Esc`; `F12` | `MAIN_MENU` `Esc`; `DISPLAY_OBJECTIVES` `F12` |
| **D-pad ↑** | next nav point | previous nav point | `N`; `Shift+N` | `NEXT_NAVPOINT` `n`; `PREV_NAVPOINT` `SHIFT+n` |
| **D-pad ↓** | reverse | cycle the lower-right pane | `Backspace`; `F1` | `REVERSE_DIRECTION` `` ` `` and `BSP`; `MFD_CYCLE` `F1` |
| **D-pad ←** | next weapon | cockpit zoom | `Tab`; `Z` | `weapon_cycle` `Enter`, `Delete` and the right mouse button (`INPUTW.MAP`); `zoom_factor_plus` `z` (`INPUTW.MAP`) |
| **D-pad →** | radar map | toggle group fire | `F3`; `\` | `RADAR_MAP_TOGGLE` `F3`; `TOGGLE_GROUP_FIRE` `\` |

While the Command Computer is open it takes the D-pad (up and down choose a
row, right takes it, left steps back), A (take) and B (back), and the sticks
and triggers still fly.

**The original has no pad layout to keep.** Both simulation builds read
`gamekey.map` and `inputw.map` by name and no other key file, and both name
every action above. Both read a joystick through Windows' `joyGetPosEx`, with
`Button%d` and the hat's four directions as `INPUTW.MAP` devices, and the
shipped `INPUTW.MAP` binds none of them. So every pad binding is this
project's (the owner's layouts of 2026-09-19 and 2026-09-25,
project notes). The keyboard
column is what a classic configuration is assembled from: no VR scheme moves
a key, and none changes what a pad button does.

## The schemes

`MERCS_VR_SCHEME=grip|stick-click|pad`, read when the controllers are
installed. Unset, it is **`grip`**. A word it does not know says so on the
message bar and takes `grip`.

The Steam Frame has the whole pad under every scheme. The Touch family
(Quest 1, 2 and Pro, Rift S, Pico 4) and the Index lack a D-pad; Touch
lacks View too, and the Index lacks Menu. A scheme makes those:

- **A chord**: two face buttons pressed together, rolled under one thumb,
  are View. Held, View gives the second layer; tapped, the autopilot. Each
  thumb has a pair, so one thumb holds View while the other reaches the
  second action: **A + B** (right thumb) leaves the left thumb X, Y, Menu,
  L3 and the left stick, and **X + Y** (left thumb) leaves the right thumb
  A, B and R3.
- **An overlay**: a control held turns the left stick into a D-pad. Flick
  it past half-way and the direction it leans most is pressed until the
  stick comes back near the centre. The legs stop turning while the overlay
  is up; the throttle lever stays where it was. A stick already leaning when
  the overlay rises presses nothing until it has been back to the centre.

### `grip` (the default)

The owner's suggestion: a grip held to raise an overlay, plus a gesture.

| Pad | Touch | Index | Steam Frame |
| --- | --- | --- | --- |
| LT, RT | triggers | triggers | triggers |
| **LB** | **left grip + left trigger** | **left grip + left trigger** | left shoulder |
| RB | right grip | right grip | right shoulder |
| A, B | A, B | right `a`, `b` | A, B |
| X, Y | X, Y | left `a`, `b` | X, Y |
| **View** | **A + B, or X + Y** | **right trackpad pressed, or left `a` + `b`** | View, **or the left grip** |
| Menu | ≡ (left) | **left trackpad pressed** | ≡ (right) |
| L3, R3 | stick clicks | stick clicks | stick clicks |
| **D-pad** | **left grip held, left stick flicked** | **left grip held, left stick flicked** | D-pad |

- **The left grip is the overlay, not a bumper.** Holding it and pulling
  the left trigger is LB, the fourth fire group: the whole left hand
  squeezed. While the trigger is pulled the stick turns the legs again.
- **View + D-pad** is A + B with the right thumb, the left grip held, and
  the left stick flicked: the second layer's D-pad (previous nav point,
  the lower-right pane, cockpit zoom, group fire).
- **The Command Computer**: X + Y and R3 open it. Then grip and flick
  choose and step, A takes, B goes back.
- **The Frame's left grip is a second View.** Its own View is under the
  left thumb, with the D-pad and L3, so View + D-pad and View + L3 were out
  of reach. Its right grip is spare.

### `stick-click`

The grips stay the bumpers, as V6 mapped them. The left stick's click held
is the overlay; clicked and let go (under 0.4 s, nothing else touched) it is
still L3, the full stop, which then comes on the release rather than the
press. View is the same chords. The Frame is as under `grip`.

### `pad`

Each control to its namesake, V6's map: the grips the bumpers (the Frame's
shoulders), the Index's trackpads Menu (left) and View (right). Nothing is
composed, so Touch has no View or D-pad and the Index no D-pad. It is the
reference.

### What each reaches

Measured by a test (`every_scheme_reaches_what_its_table_says`) that plays
every gesture two hands can make (at most one control a digit, a thumb
rolled across two face buttons, or a stick clicked and flicked) through the
scheme:

| | `grip`, `stick-click` | `pad` |
| --- | --- | --- |
| Touch | all 16, and all 15 with View | no View, no D-pad |
| Index | all 16, and all 15 with View | all but the D-pad; View (right thumb) + A, B or R3 out of reach |
| Steam Frame | all 16, and all 15 with View | all 16; View + D-pad and View + L3 out of reach |
| Simple controller | the triggers and Menu | the same |

### The cost: a chord's buttons wait

A face button that is half of a chord waits **60 ms** for its partner before
it counts on its own. That puts 60 ms on A (the jets), B, X and Y on Touch
and the Index under `grip` and `stick-click`. A quick tap inside the window
still counts, on its release. A button whose partner is already held counts
at once (B while the jets are held is the next target straight away).
`MERCS_VR_CHORD_MS=10..250` sets the window.

## What to try

**First, `xr_clear --controllers`.** It runs V1's red and blue clear,
reads the controllers every frame through the scheme, prints each change of
the pad buttons held (`pad: View + DPadDown`), and turns both eyes green
while any is held:

```powershell
$env:MERCS_VR_SCHEME = 'grip'   # or 'stick-click', 'pad'
cargo run -p mercs-xr --release --example xr_clear -- --controllers --seconds 120
```

It first prints each binding table with **taken** or **REFUSED**. A refused
table means the runtime rejected one of its paths, and that controller then
reads as another profile or not at all. The Steam Frame's table is the one
transcribed from Valve's pages rather than the Khronos registry; if it is
refused, its `shoulder` paths are the first suspect.

**Per controller, under `grip` and then `stick-click`:**

1. **Touch (Quest, Rift S, Pico 4).** A + B and X + Y each give View; a
   quick double tap gives the autopilot's tap. A alone shows after the
   window. Left grip and a flick give each D-pad direction; with the
   trigger pulled the grip gives LB. Does the 60 ms on the jets show?
   Try `MERCS_VR_CHORD_MS=40` and `100`.
2. **Index.** The left trackpad pressed is Menu, the right View: is the
   press firm enough that a thumb resting on the pad never trips it (the
   force must pass 0.5)? Is the left-right split right, or would you rather
   have them swapped? Left `a` + `b` together is View too.
3. **Steam Frame.** The shoulders are the bumpers, the D-pad the D-pad, the
   left grip a second View. Is a use for the right grip wanted?
4. **In a mission:** open the Command Computer
   (View + R3) and order a lance mate with the D-pad; fire group 4; the
   second-layer D-pad (cockpit zoom is View + D-pad ←). A VR flight with a
   scheme:

   ```powershell
   $env:MERCS_VR = '1'; $env:MERCS_VSYNC = 'off'
   $env:MERCS_VR_SCHEME = 'grip'   # or 'stick-click', 'pad'
   cargo run -p mercs-client --release -- sig2scn1 --mech catapult
   ```

   Its log lists the tables taken or refused (`vr: controller table ...`)
   and the scheme; the message bar names the controllers when they connect.

**Your call after flying:** which scheme is the default, the chord window,
and per controller anything that should move. Each is a line in the tables.

## Recentring the head (V4)

The head is recentred at the session's first pose that holds still, on
closing the mission menu, on putting the headset back on
(`MERCS_VR_RECENTRE_ON_RESUME=off` for neither), whenever the runtime's
own recentre moves its seated space (SteamVR's *Reset seated position*),
and on **keypad 5**. Each takes the place the head has upright, so looking
down for the key does no harm (ADR 0333). The action set has a **`recentre`** action ("Recentre
the head" on SteamVR's binding screen), which **no table binds**: bind it
there to a spare control to recentre from the controllers. A scheme can
give it a control too (`scheme::Layout::recentre`); none does yet. The
Steam Frame's right grip, spare under every scheme, is the obvious
candidate, with the schemes' revisit. It is not a pad button: it never
reaches `controls.json` or the menus.

A VR flight from a fresh shell, on the Steam Frame through SteamVR (the
paths are SteamVR's own):

```powershell
$env:XR_RUNTIME_JSON = 'C:\Program Files (x86)\Steam\steamapps\common\SteamVR\steamxr_win64.json'
$env:MERCS_OPENXR_LOADER = 'C:\Program Files (x86)\Steam\steamapps\common\SteamVR\bin\win64\openxr_loader.dll'
$env:MERCS_VR = '1'
& <mercs-client.exe> sig2scn1 --mech catapult
```

## Where they are installed

`crates/mercs-client/src/vr_frames.rs`, as the OpenXR session is created
and before its first frame:

```rust
let (tables, reader) = pacer.attach_controllers()?;   // OpenXrLoop
pad::set_second_source(Some(Box::new(pad::XrPad::new(reader))));
```

`XrPad::new` reads `MERCS_VR_SCHEME` and `MERCS_VR_CHORD_MS`. The reader
syncs the actions on every `pad::poll`, only while the frame loop has the
session running (between `xrBeginSession` and `xrEndSession`), reads
disconnected while the session is not focused, and names the controllers'
profile on the message bar when they connect, with the scheme. The second
source is taken away before the session goes, when the runtime ends it or
the flight does. The stand-in (`MERCS_VR=stand-in`) and a runtime that
fails to start install nothing.

**In the VR shell (2026-12-20).** The hands are the pad's second source
there too, on every route in: a shell started in the headset (the session,
and the hands with it, start after the shell is made) and a shell come back
to from a VR flight (`VrFrames::resume` installs them again, and
`for_shell` no longer takes them away). Until then the second route took
them away, so after a flight the hands no longer walked the focus ring; no
record or comment said that either way was meant (the code's own comment
said only that the shell read the hands directly, from before the shell's
pad existed), so the owner's rule for this case holds: the hands drive the
ring wherever the shell was reached from. What each control does there:

| Control | In the VR shell |
| --- | --- |
| Left stick, D-pad (Frame) | walks the ring, as a pad's; the stick also scrolls what its hand's laser points at |
| A | the pad's A: presses what the ring is on (a text box opens its keys on A; a store row opens the quantity window, ADR 0300) |
| B | the pad's B, once: closes a window, the keys or a page before it leaves the screen |
| Menu (≡) | back, once: the lasers' own, as before; the hands' Menu is no pad step in the shell |
| Triggers | each hand's laser click, never a panel jump (ADR 0301) |
| Right stick | the pad's: turns a preview, scrolls a reading pane; also scrolls what the right laser points at |

B and Menu were taken by both readers of the hands before (the lasers' back
and the pad's step), so on a fresh start one press of B was both the lasers'
back and the pad's Back, and Menu both the lasers' back and the pad's Menu
(LAUNCH on Instant Action's setup page). Now each acts once (test
`the_hands_buttons_act_once_in_the_vr_shell`). A laser's click on a text box focuses it and the panel shows
its keys for the lasers, as before; it types nothing by itself.

**Focus.** The window reads the pad as at rest while it is not in front.
In the headset the window is seldom in front, so a session the runtime
gives the input focus counts as the window's (`vr_frames::session_focused`,
read by the flight's and the shell's pad gates and the rumble's). A
gamepad flown in the headset counts the same way.

**A laser click lands the first time (2026-12-20, ADR 0311).** Squeezing a
trigger turns the hand: the aim dips a degree or two as the finger closes.
The point used to be held only from the press, which comes at 0.65 of the
travel, after most of the dip, so a pull pressed about 10 points below the
aimed spot per degree of dip (one degree of the hand is about 16 points on
the 1920 x 1080 panel): off a small button, or on the next row of a list.
Now **the pull holds the point** from the last frame the trigger rested
(below 0.1) until it opens again, so the press and the release land where
the hand aimed. Turning the aim more than **3 degrees** from that spot lets
it go: the point catches up with the beam over a 0.08 s time constant
(pressed, that is a drag: a slider, a list, a preview's turn). A pull left
unpressed for 0.5 s (a finger resting on the trigger) lets go the same way.
The trigger still presses at 0.65 and releases at 0.35. While the trigger
closes, the marker stays on the pull's spot, a little apart from the beam's
end; it shows where the click lands.

| Lever | Default | Turn it when |
| --- | --- | --- |
| `MERCS_VR_POINTER_HOLD_DEG` | 3.0 | a pull still misses or drags instead of clicking: up (4, 5); a drag feels sticky before it moves: down (2) |
| `MERCS_VR_POINTER_PULL` | 0.1 | the point freezes with a finger resting on the trigger: up (0.2) |
| `MERCS_VR_POINTER_PULL_SECONDS` | 0.5 | a slow squeeze still lands off: up (1.0) |
| `MERCS_VR_POINTER_CATCH_UP` | 0.08 | a drag's start lurches: up; it lags: down (0 follows at once) |
| `MERCS_VR_POINTER_PRESS` | 0.65 | a firm pull is needed to press: down (0.5), keeping it above the release |
| `MERCS_VR_POINTER_RELEASE` | 0.35 | a click needs the trigger opened too far: up, below the press |

The levers are read once, at start; a value out of range keeps the default
and the log says so (`vr pointer:`). The measurement is a model of a hand,
no headset (`vr_shell::pull_model`, run with `--nocapture` for its prints).

## V7 review: recentre and the Frame grip

The owner's stage-A D3 decision supersedes the earlier right-grip proposal:
SteamVR supplies headset recentre, and keypad 5 remains available for
keyboard/mouse use in VR. V7 adds no controller binding. In the existing
Frame `grip` scheme the left grip remains the second View control; the
right grip stays spare. The runtime's reserved buttons are untouched.

The scheme's reachability tests establish which pad combinations can be
produced, not their comfort in the hand. Owner flight should check View plus
D-pad/L3 through the left grip, Command Computer navigation, accidental
View taps, and whether the spare right grip feels natural to leave unused.
No new action is proposed without an owner decision. The existing unbound
OpenXR recentre action remains available only for a user's explicit custom
runtime binding; it gains no suggested binding here.
