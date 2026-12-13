# ADR 0110: Flight devices through SDL3's joystick subsystem, in the client alone

- Status: **Accepted** (2026-11-07), proposed 2026-11-06. The owner's
  words: "Accepted. On Mac if two identical sticks are detected, we could
  prompt the player to pull the trigger on the left stick in a modal on
  the shell main menu before proceeding to confirm which stick is which.
  Otherwise the rest of this is accepted." He accepted it before the
  replug run, and ran it as administrator the same day: every identity
  came back (*The replug*). Amended 2026-11-07 with phase 1's bindings
  (*Phase 1's bindings*), 2026-11-08 with phase 2 (*Phase 2: the
  profiles and the controls file*), 2026-11-09 with phase 4's first part
  (*Phase 4, first part*), and the same day with phase 5's first part
  (*Phase 5, first part: the shell navigated by a stick*), phase 4's
  second (*Phase 4, second part*) and phase 5's second (*Phase 5, second
  part: the first-connect prompt*); in round fourteen with *Self-tests
  and the controls file*; and in round fifteen with *The prompt over the
  mission menu, as run*.
- Date: 2026-11-06; accepted 2026-11-07
- Extends [ADR 0034](0034-game-controllers.md), which read game controllers
  through `gilrs` in `mercs-client` alone, and [ADR 0010](0010-windowing-layer.md),
  which kept every device out of `mercs-app`.
- Plan: project notes, *The library*,
  *Phase 0's trial* and *Phase 0's second trial*.

## Context

The flight devices (sticks, throttles, pedals, panels, HOSAS pairs) need a
library that sees non-gamepad devices with all their axes, buttons and
hats, says how many each has, tells two identical devices apart in a way
that survives a restart and a replug, and reports devices coming and going,
on Windows, macOS and Linux.

`gilrs` 0.11, which reads the pad (ADR 0034), was tried on vJoy on
2026-10-31 and fell short: one identity for every vJoy device, no control
counts, a gamepad reading to undo, and on Linux no pedals or panels. On
2026-11-06, with vJoy reshaped into the plan's six devices, it also missed
every hat. SDL3's joystick subsystem was tried on the same rig the same day
(the owner's choice): all six devices with their exact counts, hats as
hats, the 128-button panel, 714 of 714 sent changes in order with a median
delay of a few milliseconds, and a device path per device that told the
HOSAS pair apart and was the same in a second process. Off Windows, read in
SDL 3.4.18's source: Linux gives `/dev/input/eventN` and a serial when the
device has one; macOS gives neither path nor serial.

## Decision

**SDL3's joystick subsystem, through `sdl3-sys`, linked statically, in
`mercs-client` only**, for the flight devices.

- **`sdl3-sys`, not the safe `sdl3` crate**: the safe crate's `Joystick`
  has no path and no serial, the identity this decision is for. SDL is
  built from source by `sdl3-sys` with the joystick and HIDAPI subsystems
  alone (`no-default-subsystems`, `sdl-joystick`, `sdl-hidapi`), no video,
  so it never touches `winit`'s windows. A version a month old or more,
  pinned exactly.
- **Only one module talks to SDL** (the devices backend), as `pad.rs` alone
  talks to `gilrs`. It fills the device-neutral
  [`DeviceSnapshot`](../../crates/mercs-client/src/devices/mod.rs): SDL's
  counts declare each device's shape, its axes read -1..1 from SDL's
  16 bits, its hats SDL's eight directions. Everything after it (bindings,
  modes, the Controls page) reads snapshots and is tested on the scripted
  rig.
- **A device's identity** is an opaque string the backend makes: on
  Windows SDL's path (the device interface path); on Linux SDL's serial
  when there is one, else the device's port from `/dev/input/by-path`;
  on macOS, until our own IOKit code reads each device's location id,
  vendor, product and name, with twins told apart by asking the player
  once per launch (the plan's *Risks*).
- **Two identical sticks the identity cannot tell apart** (the owner's
  rule, 2026-11-07): where two connected devices would have one identity
  (macOS, or any platform where SDL gives no path), a modal on the
  shell's main menu asks the player to pull the trigger on the left
  stick before going on, and the answer names which stick is which for
  the session.
- **The pad stays on `gilrs`** (ADR 0034), and **no device is read twice**,
  either way round: the backend never opens a device SDL calls a gamepad
  (`SDL_IsGamepad`, SDL's own mapping database and its knowledge of XInput
  and HIDAPI pads), and the pad never takes over from a device the backend
  reads (`gilrs` lists every joystick, vJoy's among them; a `gilrs` device
  whose vendor and product, or else name, match a device SDL has open is
  passed over and not announced). Moving the pad to SDL is a separate
  decision.
- **Input in the background** is the game's rule, not SDL's:
  `SDL_HINT_JOYSTICK_ALLOW_BACKGROUND_EVENTS` is set, and the client
  decides what an unfocused window does with the input.

## How it was built (phase 1, 2026-11-07)

- **The `sdl3` feature of `mercs-client`, on by default.** A plain
  `cargo build` gives players their sticks; a machine without CMake builds
  with `--no-default-features` and gets no flight devices, the pad
  unaffected. Chosen over a feature off by default because a default build
  without sticks would be the build the owner and every tester fly.
- **CMake on the owner's PC without installing it**: the repo's
  `.cargo/config.toml` sets `CMAKE_x86_64_pc_windows_msvc` to Visual
  Studio 2026 Build Tools' own `cmake.exe` (`force = false`). The `cmake`
  crate reads the target's variable before `CMAKE` and the PATH, so the
  Mac's and Linux's builds are untouched by it; a variable of that name in
  the environment wins. The generator is the `cmake` crate's choice for
  the compiler found (Visual Studio 18 2026), not the trial's Ninja: no
  `PATH` to set. SDL's sources build in about 50 s at two jobs.
- **`devices/sdl.rs`** is the only module that talks to SDL. SDL's event
  queue is left off: each poll calls `SDL_UpdateJoysticks` (which also
  finds devices plugged in or out) and compares SDL's list with the
  devices open, so a loop that stops polling for a while (a load) misses
  nothing. **`devices/live.rs`** is the device-neutral front: one handle
  per process on the main thread, read once a pass by the shell's loop and
  once a frame by the flight's (`head_look::HatSource`), closed by the
  pad's shutdown guard. `MERCS_JOYSTICKS=off` leaves the devices unread.
- **The identity**: `path:<SDL's path>` where the path is stable (Windows:
  the device interface path); else `serial:<vendor>:<product>:<name>:<shape>:<serial>`;
  else on Linux `port:<the /dev/input/by-path link's name>`; else
  `model:<vendor>:<product>:<name>:<axes>/<buttons>/<hats>`, which two
  identical devices share.
- **Twins**: devices that share an identity are asked about on the main
  menu (the owner's rule). The first of them to have a button go down is
  the left, named `<identity>#left`, the other `#right` (a third and more
  `#3`...); until the answer, or when the player skips (the modal's SKIP,
  or Esc), they are `#1`, `#2` in SDL's order. A twin unplugged leaves its
  side; the next of the family to come while that side alone is free takes
  it, and two newcomers are asked about again. `MERCS_DEVICES_TWIN_PROMPT=force`
  takes every device's model for its identity, so vJoy 3 and 4 (one
  shape) are twins on Windows; `=off` never asks.

## Consequences

- The architecture test's pinned list for `mercs-client` gains `sdl3-sys`;
  `Cargo.lock` gains `sdl3-sys` 0.7.2+SDL-3.4.18, `sdl3-src` 3.4.18,
  `cmake` 0.1.58 and `rpkg-config` 0.1.2 (`cc` was in it).
- **Every machine that builds the client needs CMake and a C compiler**
  (the README's *Building*): on the owner's PC nothing more (the config
  above); another Windows machine sets `CMAKE_x86_64_pc_windows_msvc`; the
  Mac installs CMake (`brew install cmake`); a Linux client build needs
  `cmake` and `libudev-dev` (CI's Ubuntu runner has CMake already). The
  dedicated server's builds are untouched (the server does not depend on
  the client). `cargo clippy --workspace` and `cargo test --workspace`
  build the client, so they need CMake as well, or
  `--no-default-features` on the client.
- SDL's joystick-only build adds about a minute to a clean build (478 C
  files at two jobs) and ships inside the exe: no DLL, and the zlib
  licence asks nothing of a binary.
- On Windows SDL reads non-gamepad devices through DirectInput: 128 buttons
  and 4 hats per device at most, and each stick opened exclusive in the
  background, so another program asking for a stick exclusively is refused
  while the game runs.
- On Linux SDL keeps the devices udev marks as joysticks: button panels
  are kept; button-less pedals with a single axis past Z need a udev rule,
  which the player's documentation would carry.
- macOS twins are told apart only within a launch until the IOKit
  supplement is written.
- **Run**: the replug on Windows (*The replug*, 2026-11-07). **Not yet
  run**: anything on Linux (`uinput_feeder.py`) or macOS.

## Evidence (2026-11-07, the release client at `f705aa6b`, this PC's six vJoy devices)

Kept under `<lane-scratch>\sdl3-in\` (`stills.py`, `twin.py`,
`shot.ps1`; the exe in `exe-f705\`).

| Run | What it shows |
| --- | --- |
| `stills\E-centre20` | the control: Enhanced, a 20 s self-test on sig2scn1, all six vJoy devices opened through SDL (`path:` identities, SDL's counts), the hat centred: no head line, the view ahead |
| `stills\E-vjoy-west` | Enhanced, vJoy 1's hat held west by `vjoy_feeder.py` from the moment the client opened the devices: `hat w`, the view panning 19.5 degrees by frame 15, 42 by 30, 87 by 60, held at ADR 0170's limit of 135 from frame 120; the still looks at the cockpit's left wall, the HUD where it was |
| `stills\C-vjoy-west` | Classic, the same hat: the glance left, eased to 70 degrees (glance 1.000) by frame 225 |
| `twin\force1` | the title with `MERCS_DEVICES_TWIN_PROMPT=force`: vJoy 3 and 4 share `model:...:6/32/2` and are `#1`, `#2`; `1-asked.png` is the modal over the main menu; vJoy 4's button 1 pressed by the feeder: "SDL instance 4 is the left", they become `#left` and `#right`, and `2-answered.png` is the menu without it |
| `twin\pad-control-old`, `twin\pad-new` | the pad: the client before this (`c4e5cca9`) announced "Controller connected: vJoy Device" six times and took vJoy 4's button 1 as the pad's South (A); this build announces none and passes the button over (`MERCS_PAD_LOG=1` still prints the raw event) |

**Found on the way: a control already off centre when the device is opened
reads centre until it moves** (vJoy through DirectInput). SDL polls the
device's state once on its first update, but vJoy sends a report only on a
change, and the hat held by the feeder before the client started was read
as centred for the whole run; a change after the open was seen at once.
Whether a real stick behaves so (most HID devices report only on change
too) is for the owner's first stick; it matters for an absolute throttle
in phase 2, which would read idle until the lever is moved. **Answered in
*Phase 1's bindings***: SDL cannot give the missing state, one change
anywhere on the device brings every control in, and the bindings wait for
it.

## The replug (the owner's run, 2026-11-07)

The owner ran `tools/input-devices/replug_trial.ps1` as administrator with
the SDL3 census (`sdl3-census.exe`), into
`<lane-scratch>\devices-sdl3\replug\`. It lists the devices
(`before.txt`), starts a 25 s census, disables vJoy's node
(`ROOT\HIDCLASS\0001`, `node.txt`) 4 s in and enables it 5 s later, and
lists them again (`after.txt`).

- **Every identity came back the same**: `before.txt` and `after.txt` are
  byte for byte the same file (3,036 bytes; `diff` finds nothing), all six
  vJoy devices with their device paths (`\\?\HID#HIDCLASS&COL01#...` to
  `COL06`) and their counts.
- **The census recorded the unplug and the plug** (`census.log`, the
  script part of `input-census.txt`): six devices `d0`..`d5` at 0.000 s,
  all six `unplug` at **4.511 s**, and six new SDL instances `d6`..`d11`
  `plug` between **9.991 and 10.359 s**, each with the path and counts of
  the one it replaced. (The note that the census started after the replug
  and recorded no plug events does not match these files: the events are
  in both.)
- **What changed across it**: SDL's instance numbers (new ones, as SDL
  gives every connection), the order the devices came back in (`COL02` and
  `COL01` first, then `COL06` down to `COL03`), and **the name of two of
  them**: `COL01` and `COL02` came back as `"vJoy Device"` where every
  device had been `"Shaul Eizikovich vJoy - Virtual Joystick"`. The path
  identity ignores the name, so nothing here moved; but the `model:`
  identity (the fallback where SDL gives no path, and
  `MERCS_DEVICES_TWIN_PROMPT=force`) holds the name, so on such a platform
  a device whose name changes across a replug would come back as another
  identity. Seen only on vJoy, whose driver names its devices two ways.

## Phase 1's bindings (2026-11-07)

**The binding record, the action modes and the axes reaching
`ActionState`**, flown with hand-edited bindings: the format, the merge
and the signs are in the plan (*The binding record, as built*) and the
head of `crates/mercs-client/src/devices/bindings.rs`.

- **Only `ActionState` reaches the simulation**: the bindings move the
  window's held aim and throttle (`Aim::follow_devices`) and lay held
  controls and the legs' turn over the keyboard's and the pad's
  (`merge_devices`); presses go through `FlightCommand` as the pad's do.
  No file, no bindings: keyboard and pad play as before.
- **The devices are read once a frame**: the hat's source
  (`head_look::HatSource`) keeps the frame's snapshots and the bindings
  read the same ones; a hat a binding names does not also look.
- **A control off centre at the open**: SDL cannot report it. Its
  DirectInput driver polls the state once on the first update, but a
  device that reports only on a change has nothing to give then, and
  `SDL_GetJoystickAxisInitialState` returns that same first reading.
  Measured on vJoy 1 (`<lane-scratch>\devices-bind\initial\`):
  held at X 0.7, Y -0.4, slider 0.5, hat west and button 1 before the
  open, every control read at rest; button 6 pressed later, every control
  arrived with its real value in the same instant. **The binding layer
  copes by trusting a device for absolute axes from its first change** (or
  at once, when its first reading is not all at rest): until then an
  absolute throttle or twist sets nothing, so a lever left at half leaves
  the throttle where the keyboard or the mission had it, and the first
  touch of any control on that stick sets it to the lever's real place.
  Reading the HID report ourselves (`HidD_GetInputReport`) is the only way
  past it and is not taken: a device need not answer it, and it would be
  a second reader beside SDL.
- **Not built** (phase 2 and after, listed in the plan): the profiles, the
  throttle's reverse zone, `controls.json` version 2, jets from a stick,
  the Controls page.
- **In the self-test** (`--selftest`), a bindings file makes the devices
  fly the Mech alone (the run's held turn and trigger let go), every 15
  frames said with the Mech's answer (`selftest: devices at frame ...`);
  with live devices bound each frame waits for its 16.667 ms of real
  time, because a hand or the feeder moves them on the wall's clock.

### Evidence (2026-11-07, the release client at `e868133e`)

Kept under `<lane-scratch>\devices-bind\` (`fly.py`, `fly_all.sh`;
the bindings and moves in `flight\`, written by `flight\gen.py`; the runs in
`fly\<run>\`, each with `stdout.log`, the stills and `launch.json`). One
hand-edited file, `flight\bind-stick.json`, names vJoy 1 by its path and
serves both rigs (the script declares its device with that identity): X
turns the legs (rate), Y tilts the torso (rate), Rz sets the torso's twist
(absolute), the slider is the throttle (absolute, inverted), button 1
fires, button 2 the next target. The moves (`flight\moves.txt`): the lever
to 0.6 at 1 s, the stick right 0.6 from 3 to 7 s, the twist to -0.5 at
8 s, the stick forward 0.5 from 10 to 11 s, the trigger from 12 to 14 s,
the lever full at 15 s, the trigger again from 18 s. Sig2scn1, the IS
Catapult, 22 s.

| Run | What it shows |
| --- | --- |
| `E-script-none` | the control: the same moves played on the scripted rig, no bindings file: no binding line and no device line, the moves move nothing, and the self-test's own held input flies (throttle 1.000, a slow left turn: heading 130 at tick 1810, where the bound runs are at 60) |
| `E-script-stick` | Enhanced, the scripted rig: at rest until the lever moves ("heard from" at frame 60), throttle 0.592 (0.6 past the lever's 0.02 dead zone); the legs turn right at -0.579, heading 270 down to 61 by frame 465; the twist sets the torso 0.474 of its limit left, 42.6 degrees; the stick forward tilts it down to -21.3 degrees and it stays (a rate); the trigger fires (15 shots); the lever full, throttle 1.000; the chase still shows the torso turned off the legs and the lasers' lines |
| `E-vjoy-stick` | the same file on **vJoy through SDL3** (the feeder started at the self-test's frame 0, frames paced to the wall): the same path within a few frames (heading 258.5 at frame 210, 66.9 at 435; torso 42.6 left, tilt -21.3; throttle 0.592 then 1.000; 15 shots); its still matches the scripted one |
| `E-script-hotas` | the Enhanced HOTAS layout (`bind-hotas.json`: the stick aims the torso, curve 1.5; the twist turns the legs; the lever the throttle): the stick right turns the torso right to -88 degrees and it stays there, the twist turns the legs right (heading 270 to 22), the trigger fires 15 shots; the still shows the torso across the legs |
| `C-script-stick` | Classic's look with the stick layout: the stick turns the legs as the original's (heading 270 to 60), twist, tilt, lever and trigger as under Enhanced, 15 shots |

The 11 replays and the soak are unchanged at `cad41580` and at
`e868133e` (`lane-sp-check.sh` s1 and s2: 11 of 11 matched, fingerprint
`0x59a0704d2ca632d2`).

## Phase 2: the profiles and the controls file (2026-11-08)

The owner's answers of 2026-11-08: the Classic stick profiles take the
original's dead zone with a full deflection reaching the full range,
adjustable in settings; Classic's hat glances as it does (up glances up),
rebindable; the twin prompt and the pad's passing over SDL's devices
stay. The details are in the plan (*Phase 2, as built*); what this record
decides:

- **The Classic profiles are the original's four presets**, chosen for a
  device as the original's shell chose (its name, else its counts), with
  the original's dead zones (0.125 of the way to an end; 0.25 on the
  rudder) stretched to reach the end, the tilt and the twist absolute (the
  original's, read again: the stick's position is the torso's target), the
  lever's bottom tenth a stop. SDL gives no axis usages, so a four-axis
  stick's third axis is taken for its twist and the fourth for its lever.
- **The original had no reverse zone** (its lever's negative band is a
  stop; its reverse latch is its key's alone). The reverse zone is this
  client's, the owner's answer of 2026-10-31: `reverse_below` on an
  absolute throttle, setting the latch on the frames the lever moves, so
  the keyboard's and the pad's Reverse still flip it while the lever
  rests.
- **The head's actions are bindable** (`glance_*`, `look_*`), so the hat's
  four directions are rebound like any control; a hat no binding names
  keeps the preset's look (ADR 0170).
- **The bindings live in `controls.json`, version 2**, beside a device list
  whose first entry is the pad (its layout, buttons and settings moved
  under it). A version-1 file reads as before; it and a missing file fold
  in the phase-1 `device_bindings.json`, which the next save writes in.
  `MERCS_DEVICE_BINDINGS` names a file to fly with for the run, over the
  file's. `MERCS_DEVICE_PROFILE=auto|<profile>` gives an unbound device a
  profile for the run.
- **Where the bindings come from is said first**: the client's first log
  lines (and stderr when the lever's file is missing or does not read,
  naming a root-only path as a variable left empty), and the Controls
  page's device list (phase 3).

**Consequences**: a build before version 2 reading a version-2 file takes
the pad's defaults, and a save from it drops the devices and bindings;
only `ActionState` and the presentation's head reach anything, so the
replays and the soak cannot move (checked, *Phase 2's evidence* below).

### Phase 2's evidence

Flown 2026-11-08 by devices-p3 (the release client at `7294fea3`, kept
in `<lane-scratch>\devices-p2\exe-7294fea3\`; runner
`<lane-scratch>\devices-p2\fly.py`, the inputs in `flight\`, the
runs in `fly\<run>\`). Sig2scn1, 22 s; vJoy 1 alone moved, never its hat.

| Run | What it shows |
| --- | --- |
| `C-script-profile` | Classic, the scripted rig, `MERCS_DEVICE_PROFILE=auto`: "takes the Classic SideWinder profile (12 binding(s))"; the lever at 0.8 of its travel gives throttle 0.778 (its 120/1202 stop), full 1.000; the stick right 0.6 turns the legs at -0.543 (the 0.125 dead zone stretched to the end), heading 270 to 122.6; the twist 0.5 sets the torso 30 degrees and holds it (absolute, 0.25); the stick forward 0.5 tilts the torso to -38 degrees and back to 0 as the stick centres (absolute); the trigger fires 15 shots; button 4 the next target; the hat's up glances up (pitch 0.994) |
| `C-vjoy-profile` | the same moves on **vJoy 1 through SDL3**, no hat: the same numbers within 6 frames; the other five vJoy devices each take the profile their counts choose |
| `E-vjoy-reverse` and `E-script-reverse` | Enhanced, `bind-reverse.json` (the lever with `reverse_below` 0.2): walking west at throttle 0.617; the lever into the zone at 6 s, "devices set reverse true" (frame 359 scripted, 365 vJoy), throttle 0.5, the Mech backs east (x 40,737 to 41,738 by frame 585); out at 14 s, reverse false, walking west again. Both runs then failed the self-test's own closing check that the Mech turned (a binding of the throttle alone turns nothing; exit 101, no stills), so they were flown again with the legs bound too and a turn at 16 s (`E-*-reverse-turn`, phase 3's build) |
| `E-lever-missing` | `MERCS_DEVICE_BINDINGS=\bind-stick.json`: the first lines say the file is missing, the path starts at the drive's root (a variable left empty?), and the flight flies no device bindings |

The 11 replays and the soak are unchanged at `c2d0dd2e`, phase 3's code
over phase 2's (`lane-sp-check.sh p3-c2d0dd2e`: 11 of 11 matched,
fingerprint `0x59a0704d2ca632d2`).

## Phase 3: the Controls page (2026-11-08)

The plan's *The Controls page, as built* has the page as built; what this
record decides:

- **The page is a half of Options' Controls page**, FLIGHT DEVICES beside
  CONTROLLER on a strip over it, not a page of its own: one place for
  every control, the pad's page left as it was.
- **Every rule is in `controls_page.rs`, the drawing in
  `devices_page.rs`**, so binding by moving, the question of a control
  already bound, the range learned, the settings and the profiles are
  tested without a window, and a desk nobody sits at drives the same calls
  by a file (`MERCS_CONTROLS_PAGE_SCRIPT`).
- **Binding by moving**: a button pressed or a hat's direction pushed
  beats any axis; an axis must move a quarter of its travel from where it
  was when the wait began. A binding to a control that already does
  something asks (REPLACE, KEEP BOTH, CANCEL); two actions kept on one
  control are allowed, and its rows say "bound twice".
- **What the page writes flies from the next mission**: the page saves
  `controls.json` as each change is made, and each mission's window reads
  it as it opens. `MERCS_DEVICE_BINDINGS` still wins for the run it names,
  and the device list says so at its head.
- **A profile's file is the hand-edited bindings format** with
  `"device": "*"`: saved in `device_profiles\`, exported to
  `device_exports\` beside `controls.json`, and flown as it is by
  `MERCS_DEVICE_BINDINGS`.

### Phase 3's evidence

The release client at `a9f19d3c` (kept in
`<lane-scratch>\devices-p2\exe-a9f19d3c\`), its window at the title
driven by `MERCS_CONTROLS_PAGE_SCRIPT` and captured by PrintWindow
(`<lane-scratch>\devices-p2\page_run.py`; the stills, logs and the
controls file each run wrote in `page\<run>\`):

| Run | What it shows |
| --- | --- |
| `vjoy-a9f19d3c` | vJoy 1 through SDL3 among this PC's six vJoy devices, each one line: the SideWinder profile applied (13 bindings with the next); button 6 pressed binds Target nearest; button 2 pressed for Fire group 2 asks (it is Next weapon's), KEEP BOTH, the two rows say "bound twice"; REBIND on the throttle and the lever moved end to end: the range learned, -0.950 to 0.850; the reverse zone set to 0.15; saved to `device_profiles\my vjoy.json` and exported to `device_exports\`. The lever's 120/1202 stop is still 0.09983361 in the file after its settings were opened |
| `hat-a9f19d3c` | the scripted rig: the flightstick profile, then the hat's up pushed for Glance down (asked: it is Glance up's; REPLACE) and its down for Glance up (asked; REPLACE), so the hat now glances as the original presets did; the tilt's Classic dead zone 0.125 set to 0.2; the stick unplugged, listed greyed with its bindings |
| `stills-a9f19d3c` | `--selftest-devices-page` (no window, no device): the list with a missing bindings file in red, waiting, the question, a lever's settings, a range learned, the CONTROLLER half |

The first runs, at `c2d0dd2e` (`page\vjoy`, `page\hat`), found what
`a9f19d3c` fixed: opening a lever's settings rewrote its stop as 0.1 and
saved it (egui's `max_decimals` rounds the value on every draw), both
panels ran past the page's foot, a wrapped line was spread letter by
letter, the source line counted the bindings only as the page opened, and
the scripted moves ran 1 to 2 s behind the page's steps.

The owner's clicks are the page's first real ones (the desk takes none).

## Phase 4, first part: the Enhanced profiles, two identical devices, jets from a stick (2026-11-09)

The plan's *Phase 4, as built* has the profiles control by control; what
this record decides:

- **A setup is a profile per device**, not one profile across devices: a
  binding names one device, SDL tells no throttle or pedals from a stick,
  and the Controls page applies a profile to the device it shows. The
  Enhanced HOTAS is a stick's profile and a throttle's, the HOSAS a left's
  and a right's; a stick alone and pedals with or without their toe brakes
  have their own. Seven Enhanced profiles stand beside Classic's four in
  `Profile::ALL`.
- **The owner's three answers as built**: the stick aims the torso and the
  twist, the walking stick's X or the pedals turn the legs (Classic's four
  presets are untouched: the original's stick turns the legs); the
  throttle's reverse zone is the bottom tenth of the lever, a setting on the
  page; the walking stick's Y is an absolute throttle whose stop is its
  centre, built from the record's existing reverse zone (0.45) and a stop
  band over it, no new shape.
- **The aim is a rate**, as the pad's and the mouse's under Enhanced; a
  question for the owner, with absolute one setting away.
- **Enhanced's choice looks at the devices together** and is
  `MERCS_DEVICE_PROFILE=auto` under Enhanced's look; under Classic's look
  `auto` is the original's choice per device exactly as before. The test of
  the look is the hat's own (`classic_look` of the flight's presentation),
  so a Classic profile and Classic's hat always arrive together.
- **Two identical devices are two identities** wherever SDL gives each its
  own path (Windows), and twins (`#left`, `#right`) where it does not; the
  bindings were always keyed so. Phase 4 adds the tests that show it across
  a replug, and Enhanced's choice reads a twin's side. A HOSAS pair with
  their own paths takes its sides by the lesser path, which the player
  swaps on the page if wrong (a first-connect prompt is phase 5's).
- **Jets from a stick are bindings** (`jet_*`), not a rule on the axes that
  walk: they show on the page, rebind like any action, and no Classic
  profile has them, so Classic's jets are unchanged by construction. While
  the jets are held, the strongest picks the one jet, as the pad's movement
  stick does (the recovered jets are four exclusive cases).
- **Nothing reaches the simulation but `ActionState`**: the jets set the
  four directional jet flags the keyboard's arrows set; the 11 replays and
  the soak are the check.

### Phase 4's evidence

Recorded-snapshot tests (`devices/profiles.rs`, `bindings_tests.rs`,
`live.rs`, `controls_page.rs`, `main.rs`): each Enhanced profile control by
control on this PC's vJoy shapes with a full deflection reaching the full
range; Enhanced's choice for the six vJoy devices in both orders; the lever
reading `auto` by the look; vJoy 3 and 4 by path across a replug; twins
with no path through `live::Twins` and the binder across a replug; the
jets picked while held; the page's Enhanced suggestion and a script's
`profile enhanced_hosas_left`. The 11 replays and the soak at `a3d89112`:
11 of 11, `0x59a0704d2ca632d2` unchanged.

The release client at `a3d89112` (kept in
`<lane-scratch>\devices-p4\exe-a3d89112\`), self-tests on sig2scn1
fed through vJoy (`<lane-scratch>\devices-p4\fly.py`; each run's
log, feed and frames in `fly\<run>\`; every device fed centred after):

| Run | What its log says |
| --- | --- |
| `C-auto-a3d89112` (Classic, `auto`) | the six devices take the original's choices, the same six lines as round twelve's `C-vjoy-profile` (joystick 5 and 3 bindings, SideWinder 12 four times), and vJoy 1's feed gives the same sequence of throttle, turn, pan, tilt and fire values as round twelve's flight: X turns the legs, the tilt and twist absolute |
| `E-hotas-a3d89112` (Enhanced, `auto`) | 1 the HOTAS stick (14 bindings), 2 the HOTAS throttle (10), 3 and 4 the HOSAS left (15) and right (11), 5 the pedals (3), 6 nothing; the lever pushed full: throttle 1.000; the stick full right: the torso at its full rate to its limit (pan -1.000, 90 degrees); the twist full left: the legs' turn 1.000; pulled back: the tilt up at its rate, held where let go; the trigger: group 1; the lever at its bottom: reverse set, throttle 1.000, the Mech backing; at three quarters back, in its stop: throttle 0, reverse cleared |
| `E-hosas-a3d89112` (Enhanced, `auto`) | the left stick's Y full forward: throttle 1.000; centred: 0 and no reverse; pulled full back: reverse at 1.000; its X full right: the legs' turn -1.000; the right's X full: the torso to its limit; its trigger: group 1; **the jets held** (the left's button 1) with Y forward: the forward jet (`jets f`), then X full right and Y at -0.6: the right jet, the stronger (`jets r`), the legs' turn 0 while jumping |
| `E-pedals-a3d89112` (Enhanced, `enhanced_pedals_toes` for every device) | the toes at rest heard: throttle 0; the right toe full: 1.000; the rudder full right: the legs' turn -1.000; the left toe pressed: `FullStop` (the self-test says presses; the window carries them out) |

The page: `--selftest-devices-page` draws `devices-page-enhanced.png` (vJoy
3 given Enhanced's HOSAS left stick from the page: "Started from: Enhanced
HOSAS left stick", its fifteen bindings, the jets on its two axes not
"bound twice") and `devices-page-enhanced-pedals.png` (vJoy 5 given the
pedals with their toes: the rudder, its two jets, the right toe a lever,
the left toe a full stop), in `<lane-scratch>\devices-p4\stills-still\`.
The profile chooser itself sits below the live view, out of a still's
frame (the page scales to a fixed height and scrolls); that it steps
through Enhanced's seven and applies them is the page's test and a page
script's `profile` step.

## Phase 5, first part: the shell navigated by a stick (2026-11-09)

The plan's *Phase 5, as built (first part)* has the rules; what this record
decides:

- **Through the pad's path, not beside it.** The devices' hats and buttons
  become a `MenuInput` (`devices/nav.rs`) that `MenuRepeat::steps_with`
  merges into the pad's steps, so the shell's `UiHost::push_pad_step`, the
  on-screen keyboard and the mission menu's keys take them unchanged, and a
  later page that the pad reaches the stick reaches with it.
- **The hat moves, button 0 accepts, button 1 goes back**, on every device
  SDL reads, under both presets (the shell is not play; no profile
  changes). SDL's buttons 0 and 1 are Windows' "button 1" and "button 2", a
  stick's trigger and thumb button on nearly every stick, as a pad's first
  two face buttons are A and B. The main axes do not step: nothing in a
  snapshot says which axes are sprung to a centre, and a lever or a toe
  brake resting at an end reads as full deflection. Known devices' presets
  may name other buttons later; the constants are `nav::ACCEPT_BUTTON` and
  `BACK_BUTTON`.
- **One repeat for the pad and every device**: the direction held is the
  pad's or else the first device's hat off centre (the hat look's rule), so
  two devices pushing at once step once and the hat's held repeat is the
  D-pad's (0.4 s, then every 0.12 s). A press on two devices, or on a device
  and the pad, the same frame is one step.
- **Handovers let go what is held until released** (`nav::Latch`, the
  pad's `HandoverLatch` for snapshots; axes pass through): for navigation,
  a device first seen and every frame the devices are muted and the one
  after (the Controls page listening for a control to bind, the twin
  question up, the window behind another, the mission menu closed); for the
  flight's bindings and the hat's look (`nav::FlightHandover`), the mission
  menu closing and a live device's first frame in a mission, so the trigger
  that took Resume or LAUNCH does not fire. A script's devices have no hand
  on them and play as written, so the self-tests are unchanged.
- **The hat does not look while the mission menu is up**: it steps the
  menu. A hat bound to an action already did nothing there.
- **The Controls page's wait follows a release**: a control held when BIND
  began (the trigger that accepted BIND) binds when let go and pressed
  again. Learning a range is not muted: it listens to an axis alone, and the
  hat and trigger reach DONE and SKIP.
- **Not here**: the Command Computer (the hat glances while it is open, as
  in flight), known-device presets and button names, the first-connect
  prompt.

### Phase 5's evidence

Recorded-snapshot tests (`devices/nav.rs`, nine): a hat push is one step
whatever the frames it is held under the repeat's delay; a held hat gives
the same steps frame for frame as the pad's D-pad held as long; the
trigger accepts and the thumb button goes back once a press, button 5
nothing; two devices pushing at once, and a hat beside the pad's D-pad,
step once; a device first seen holding its trigger and hat steps nothing
until they are let go; a device being bound on the page (`Page::listening`
in the shell's order) steps nothing while it listens, on the frame the
wait ends, or while the hat stays held after; the trigger that accepted
BIND binds when pressed again; the trigger that takes Resume, bound to
Fire, does not fire on the frames after the menu closes and fires on its
next press (a live device's held on a mission's first frame likewise; a
script's fires as written); a glance held as the mission menu opens steps
nothing. A control with the flight handover's swallow and the page's
release-follow turned off failed the two tests that cover them. Client
1451 passed, 0 failed, 264 ignored. The 11 replays and the soak at
`4076701a`: 11 of 11 matched, the soak `0x59a0704d2ca632d2` unchanged.

The release client at `4076701a` (kept in
`<lane-scratch>\devices-p5\exe-4076701a\`) at the title, fed through
vJoy 1 (`tools/input-devices/shell-nav-2026-11-09/`: the feed, the
runner, the log's lines; stills in `<lane-scratch>\devices-p5\title\t1\`):
six hat pushes down step the column one entry each, MERCENARY COMMANDER to
OPTIONS; the trigger opens the Options page; two pushes step the focus on
the Options screen; the thumb button goes back to the title; a push up
held 1.2 s steps once and then seven times from 0.4 s, every 0.12 s;
button 4 steps nothing. Every vJoy device was centred after.

## Phase 4, second part: a long page grouped, panels, mixed setups (2026-11-09)

Lane devices-p4b, from `cand-r14` `feacc8ce`; the plan's *Phase 4, as built
(second part)* has the detail.

- **The Controls page's FLIGHT DEVICES for a long device**: the profile
  chooser and APPLY before the live view; the live view folding, and
  showing its bound controls alone on request; a device's bindings grouped
  as axes, buttons and hats, each folding; the page script's `live`,
  `unbound`, `fold` and `unfold` steps.
- **A panel profile, `enhanced_panel`**: a box or a panel (buttons and no
  axis, or one axis with sixteen buttons or more) takes rows of eight
  buttons to the pad's one-shot actions, the MFD cycles first (forty
  buttons); Enhanced's choice gives it; its axis and hats are left free. A
  profile rather than a binding helper, so `auto` gives it and the page's
  chooser carries it.
- **Mixed setups**: the pad, the mouse and the devices fly together, as
  they did; **a connected pad counts as a throttle** for Enhanced's choice,
  so pedals beside a pad take no toes (`pad::connected()`, read by the
  binder each frame; `Binder::pad`; `enhanced_choice` and
  `Choice::for_devices` take `pad`). A stick beside a pad keeps the
  Enhanced stick.
- **The HOSAS left stick's twist** turns the legs and picks the side jets
  with four axes or more.
- **Classic is unchanged**: no Classic profile and not the original's
  choice; a pad changes only Enhanced's choice. Questions for the owner:
  `notes\questions.md`, devices-p4b 1 (the pad) and 2 (the twist).

### Phase 4's second part's evidence

The client's tests 1447/0/264 at `b46713a5` and `1ed41150`, 1456/0/264
with phase 5's first part taken in (`6e80af3e`), the whole suite under the
GPU lock each time; workspace clippy `-D warnings` and fmt clean. The
page's stills at 960x600 and 1600x900, in
`<lane-scratch>\devices-p4b\stills-1ed41150-960x600\` and
`-1600x900\`: `devices-page-long.png` (vJoy 6's 128 buttons, the chooser
and both choices' line in sight), `devices-page-grouped.png` and
`devices-page-grouped-folded.png` (vJoy 3's AXES 9, BUTTONS 5 and HATS 4,
each folding). The vJoy flights, in `<lane-scratch>\devices-p4b\fly\`:
the Classic control `C-auto-b46713a5` gave the six devices the original's
profiles and vJoy 1's values as round twelve's, line for line; the
Enhanced flights `E-panel-b46713a5` and `E-panel-1ed41150` gave vJoy 6 the
panel (40 bindings), whose buttons 1 and 10 pressed `CyclePane` and
`TargetNext`, and vJoy 3 the HOSAS left stick (18), whose twist at -0.8
turned the legs at 0.778. No flight here shows the pad's rule (this PC has
no pad); its tests do. `lane-sp-check.sh b46713a5`: 11 of 11 replays
matched and the soak's fingerprint stayed `0x59a0704d2ca632d2`.

## Phase 5, second part: the first-connect prompt (2026-11-09)

The plan's *Phase 5, as built (second part)* has the rules; what this record
decides:

- **Offered, never taken unasked.** Round twelve's question (should a stick
  seen for the first time take its profile by itself?) is answered as
  recommended then: no device takes a profile without the player's answer,
  under either look. A device that no binding in `controls.json` names and
  for which the device list remembers no profile is asked which setup it is;
  the answer, `none` included, is remembered there, so it is asked once.
  `MERCS_DEVICE_PROFILE` keeps its run-only arrivals and turns the prompt
  off, as does `MERCS_DEVICE_BINDINGS` and `MERCS_DEVICE_PROMPT=off`.
- **Over the main menu or the mission menu, never over play**, as the twin
  question holds the main menu. The twin question comes first (the sides it
  names are what the prompt then asks about); the prompt waits hidden while
  it is up. A device arriving in flight is asked about when the mission
  menu opens, and an answer there is flown from the next frame.
- **One question for the devices arriving together**, a row each, offered
  Enhanced's choice for them together under Enhanced's look (the setup is
  what that choice reads: a stick beside a throttle is a HOTAS stick, two
  of one model the HOSAS sides, pedals take the toes only with no other
  throttle), the original's choice under Classic's look; then the other
  look's, the other profiles and none, each row stepped by itself. One pull
  of the trigger takes the setup.
- **Through the menus' own path**: the devices' hats and buttons reach it as
  the pad's steps do (`devices::nav`, `MenuRepeat::steps_with`), and the pad,
  the keys and the mouse answer it too. The trigger applies; the thumb
  button is *not now* (asked again at the next start), not *none*: a reflex
  back press should not leave a stick unbound for good, and none is its own
  choice on each row.
- **Classic's flight is unchanged**: Classic's four profiles and the
  original's choice are as they were; under Classic's look the prompt offers
  the original's choice first, and a Classic flight's devices are bound only
  by what the player answered (none leaves them unbound, as today). Whether
  Classic's look should ask at all is in `notes\questions.md`; built so,
  since asking changes nothing until answered.
- **Not here**: known devices' presets and button names (what they need from
  the prompt is in the plan).

### Phase 5's second part's evidence

Recorded-snapshot tests (`devices/prompt.rs`, ten): a new device is asked
about at the main menu once a session (not again after not now, nor when
unplugged and back; a new session asks again); an answer is remembered,
none included (written, saved, read back: the next session asks about
neither, the stick's bindings the profile's, `none` in the device list);
the twin question comes first (nothing asked or marked while it is up; the
sides it names then asked about as the HOSAS right and left; a twin question
over the prompt hides it and takes no step); no prompt over play (nor behind
another window; the mission menu shows it, its closing hides it, its
opening shows it again); Classic's look offers the original's choice first,
then Enhanced's, Enhanced's look the other way, each with every profile and
none; a stick and a throttle arriving a frame apart are one setup, the
HOTAS stick and throttle, and pedals arriving after a change wait for their
own question; a device the controls set up is not asked about, and pedals
beside a stick bound to the throttle are offered no toes; a device
unplugged while asked about is asked about when back; the hat steps
(one device: up and down step its choice, wrapping through none; several:
up and down choose the device, left and right its choice) and the trigger
and a click apply; a head tracker is not asked about. Client 1468 passed,
0 failed, 264 ignored (at `f084c81d` and `d2104dba`). The 11 replays and the
soak at `f084c81d`: 11 of 11 matched, the soak `0x59a0704d2ca632d2`
unchanged.

The release client at `f084c81d` (kept in
`<lane-scratch>\devices-p5b\exe-f084c81d\`) at the title under the
launcher's Enhanced environment, a controls file that did not exist, fed
through vJoy 1 (`tools/input-devices/first-connect-2026-11-09/`: the
runners, the feeds, the log's lines; stills in
`<lane-scratch>\devices-p5b\title\E-f084c81d\`): the six vJoy devices
were asked about as one setup with Enhanced's choice for them together
(vJoy 6 the panel, 5 the pedals, 4 and 3 the HOSAS right and left, 2 the
HOTAS throttle, 1 the HOTAS stick); four hat pushes down moved the row to
vJoy 2 (the first of five fell inside the live backdrop's load, a stall
longer than the 0.15 s push), a push right stepped its profile to the
original's choice (Classic SideWinder, "the original's choice"), a push
left back; the trigger applied the setup, 96 bindings written with each
device's profile in `controls.json`, and the title came back. A flight
from that file (`fly\E-f084c81d\`, no profile lever) said for each device
the profile the file remembers and flew vJoy 1's X as the HOTAS stick's
torso aim (pan to -1.0, the torso to -89.7 degrees).

The release client at `d2104dba` (kept in
`<lane-scratch>\devices-p5b\exe-d2104dba\`; stills in
`<lane-scratch>\devices-p5b\title\C2-d2104dba\`) under the launcher's
Classic environment: the six asked about under Classic's look with the
original's choice first (vJoy 6 and 5 the Classic joystick, 4 to 1 the
Classic SideWinder, each "the original's choice"); on each row a push left
stepped to none and a push down to the next; the trigger applied: no
binding written, the six remembered as `none`. A Classic flight from that
file (`fly\C2-none-d2104dba\`) says the same device lines as a Classic
flight with no controls file (`fly\C-control-f084c81d\`): "no device
bindings", the devices unbound as before. At `f084c81d` the Classic title
run had asked under Enhanced's look: at the title the shell's ruleset is
the default career's, and the launcher's Classic block is laid over it only
for flights; `d2104dba` resolves the prompt's look as the next flight's
(the ruleset with the environment's overrides). Every vJoy device was
centred after each run.

**Not flown**: the prompt over the mission menu (a device arriving in a
flight, answered there and flown from the next frame). The vJoy devices are
always connected and are known by the time a flight starts, and this desk
opens no mission menu unattended; the unit tests cover its order (no prompt
over play, the menu shows it), and the flight's wiring is the shell's.
Run in round fifteen: *The prompt over the mission menu, as run*.

## Self-tests and the controls file (2026-11-09, round fourteen)

A self-test's binder was the flight's (`Binder::from_env`), so with no
lever it flew the per-user `controls.json`'s device bindings, and a bound
device that was connected flew the Mech alone, with the run's scripted turn
and trigger let go. The owner's controls file binds vJoy 1 (the Classic
SideWinder) and vJoy 6 (the Enhanced panel), and vJoy's six devices are
always connected on this PC. So every world self-test here failed its own
check that the Mech turned unless `MERCS_JOYSTICKS=off` was set. That
included the smoke tests, the review launcher's SelfTest mode and round
twelve's flown exe.

**A self-test flies from flight devices only when asked**
(`Binder::for_selftest`, `SelftestAsk` in `devices/bindings.rs`). It is
asked when `MERCS_DEVICE_BINDINGS` names a file, when `MERCS_DEVICE_PROFILE`
is set to anything but `off`, when the hat's devices are scripted
(`MERCS_INPUT_SCRIPT`), or by `MERCS_SELFTEST_FLIGHT_DEVICES=controls`
(the controls file's bindings, as a flight flies them). That lever is
named apart from the audio's `MERCS_SELFTEST_DEVICE=real`, one letter off.
When asked, the self-test's binder is the flight's, as before, controls
file included. When not, it has no binder: the controls file's bindings
and remembered profiles are not flown, and the run turns and fires as it
did before the devices. The log says which
(`devices: the self-test flies the flight devices (<why>)`, or that it
flies none and which levers ask). The start's source line still counts the
file's bindings. A flight's binder is unchanged under either preset. The
one committed runner that flew from a controls file,
`tools/input-devices/first-connect-2026-11-09/fly.py`, now sets the lever
on every run. `title_run.py` (both copies) runs no self-test and needs
nothing.

Evidence (the release client at the lane's change, on top of `937db668`;
the Enhanced dry-run environment on sig2scn1 with the owner's controls file
as it is: 52 bindings; its sha256 unchanged by every run; every vJoy device
centred after each; `<lane-scratch>\selftest-devices\runs\`):
`none-3`, with no lever, says it flies no flight devices and ends
`selftest: ok` with 16 pictures. `controls-3`, with
`MERCS_SELFTEST_FLIGHT_DEVICES=controls`, flies from the file (vJoy 6 "flies
the Enhanced panel ... profile the controls file remembers", vJoy 1 the
Classic SideWinder) and, with no feed, stops on "the Mech has to have
actually turned", as every self-test here did before. `profile-feed-4`
ran with `MERCS_DEVICE_PROFILE=enhanced`, `MERCS_SELFTEST_SECONDS=22` and
round thirteen's `feed-hotas.txt` on vJoy 1 and 2 through
`vjoy_feeder.py play`. The devices with no binding took Enhanced's
profiles, and the run flew from the devices: the torso panned to 82.5, the
legs turned the Mech from heading 270.0 to 134.7 by frame 300 and to 89.0,
the throttle went to 0.445 and the Mech walked east, the tilt reached 85.6
and the pan went back to -90.0. It ended `selftest: ok`. (`profile-feed-3`,
without the 22 s, ended before the feed's first turn.) Unit tests: `a_selftest_with_no_lever_flies_no_devices` and
`a_selftest_flies_devices_for_each_lever_and_a_scripted_hat`. Client 1471
passed, 0 failed, 264 ignored. The 11 replays matched and the soak
fingerprint was unchanged (`lane-sp-check.sh a`).

## The prompt over the mission menu, as run (2026-11-09, round fifteen)

**A test's arrival.** The six vJoy devices are always connected here, and
unplugging one needs an administrator. The script feed cannot stand in: the
flight's prompt reads the live devices only. So
`MERCS_DEVICES_ARRIVE=<identity text>@<seconds>` (`devices/live.rs`,
`Arrival`) leaves a connected device whose identity holds the text out of
every reading until that many seconds after the client opened its devices.
It then arrives through the readings an SDL arrival gives. Off unless set.
`MERCS_DEVICE_FRAME_LOG=1` (`devices/bindings.rs`, `log_frame`) prints the
bound devices' frame and the Mech's place, heading and throttle once a
second of a window's flight. Both only read and print.

**As run** (the release client built from `9ae237a9`'s code, in
sig2scn1 with the Catapult, windowed under the Enhanced environment; a
controls file in the run folder setting up vJoy 2 to 6, with vJoy 2's
button 31 bound to the mission menu, since this desk takes no key; vJoy 1
arriving 22 s in, about 17 s into play;
`tools/input-devices/connect-replug-2026-11-09/`). In play, nothing was
asked. The flight said vJoy 1 "has 0 binding(s)". Its twist, X and trigger
did nothing (turn 0, heading held, fire false), while the Mech walked on vJoy
2's lever. Its hat panned the view, as any unbound hat does (ADR 0170). This
is the decision above: no device takes a profile unanswered. The menu
opened from vJoy 2's button with the prompt over it ("A NEW FLIGHT
DEVICE", Enhanced's choice the Enhanced HOTAS stick). vJoy 1's trigger
applied it: 14 bindings, remembered in the run's controls file. The trigger
again took Resume, and the twist then turned the legs (turn -1.0, a full
turn in 4 s) and the X panned the torso. In a second run, the thumb button
was *not now*. The thumb again resumed, vJoy 1 flew nothing, and the controls
file was byte for byte the one it started from. The stills are in
`<lane-scratch>\connect-replug\mission\apply-b\` and `notnow-b\`, and
every vJoy device was centred after each run. A first run with the arrival
at 70 s walked the Catapult into the pirates. It ejected before the
arrival's steps, and the prompt still showed over the menu after the
ejection.

**Not run**: an SDL removal and arrival during a flight. The
administrator's replug (`vjoy_setup.ps1 -Replug`, which takes all six vJoy
devices away for 5 s) is on the owner's checklist. Answering from the keys
is not run either, because this desk takes no key. A capture of the prompt
over the menu has about 6,500 pixels of alpha 0 and colour (0,0,0) in the
twice-dimmed backdrop, against 92 under the menu alone. They are not
chased here.

## A throttle-shaped device beside bound ones (2026-11-10, round sixteen)

Round fifteen's run on a copy of the owner's controls file (vJoy 1 the
Classic SideWinder, vJoy 6 the panel) offered vJoy 2 the Enhanced HOTAS
*stick*. With all six devices new (round thirteen) it was offered the HOTAS
throttle. The cause was the HOTAS rule's reach. Enhanced's choice pairs the
setup's twin sticks first, then takes the lever among the sticks left: a
device named a throttle, else, of two or more different sticks, the one
with more axes (then more buttons). The prompt's setup is only the devices
it asks about. With vJoy 1 and 6 bound, the setup was vJoy 2 to 5. vJoy 3
and 4 paired as the HOSAS, which left vJoy 2 the only stick, with nothing
to compare it with, so it took the HOTAS stick. With all six new, vJoy 1
(four axes) stood beside it, and vJoy 2 (five axes) was the lever.

The owner agreed: "a throttle-shaped device is offered the throttle
whatever else is already bound". So the prompt now also passes the devices
connected outside its question, bound or not
(`profiles::enhanced_choice_beside`). A lone stick of the setup, left after
its pairs with no named throttle in the setup, is offered the HOTAS
throttle when it has more axes (then more buttons) than each stick beside
it. This is the HOTAS rule's own comparison, so the choice is the one it
would be were they all new. Nothing else moves. With all devices new
nothing is beside, and the Controls page's choice (every connected device
together) and the profile lever's arrivals still call `enhanced_choice`,
which is unchanged. Beside a device named a throttle, beside
sticks that are twins of each other (a bound HOSAS), or beside a stick of
its own model or a larger one, the lone stick keeps its old offer. Pedals,
panels and pairs are not touched. The original's choice under Classic's
look (`Profile::for_device`) weighs each device alone, by name and then by
counts. It has no throttle profile and nothing bound changes it, so it
needed no fix. Under Classic's look, vJoy 2's second offer, Enhanced's, is
now the throttle.

Tests (two): `prompt.rs`, the desk as SDL lists it, all six new (the offers
of round thirteen) and with vJoy 1 and 6 bound (vJoy 2 the HOTAS throttle,
3 and 4 the HOSAS left and right, 5 the pedals without toes), under both
looks; `profiles.rs`, the rule's cases, with its control (without vJoy 1
beside it, the HOTAS stick) and the cases it leaves alone.

As run (round sixteen, `owner-c`): the release client built at `4791aac7`,
at the title, against a copy of the owner's controls file, logged "asking
about 4 device(s)" with vJoy 5 `enhanced_pedals`, vJoy 4
`enhanced_hosas_right`, vJoy 3 `enhanced_hosas_left` and vJoy 2
`enhanced_hotas_throttle`, where round fifteen's `owner-b` had
`enhanced_hotas_stick`. The still shows "4 NEW FLIGHT DEVICES" with the row
of five axes, 32 buttons and one hat reading ENHANCED HOTAS THROTTLE. NOT
NOW took; the copy and the owner's own file hashed the same before and
after. The run's files are in `<lane-scratch>\throttle-offer\`
(`title\owner-c\1-prompt.png`, `stdout.log`, the runner `title_run.py`).
