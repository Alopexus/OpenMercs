# ADR 0170: Free look on a flight device's hat, and the head tracked by OpenTrack

- Status: **Built**, 2026-11-06, by the fleet's `free-look` lane (round
  nine). Drawing only: no `RULE` version, nothing the simulation reads, no
  wire change, no new crate. The hat under both presets (Classic glances,
  Enhanced pans); OpenTrack under both, off unless turned on (the owner's
  word, round nine: "Both").
- Amended 2026-11-07 by the `opentrack-sim` lane (round eleven): OpenTrack's
  axis signs checked against its source and two corrected (*The axes'
  signs*); a head moved by hand and a named tour for a desk with no
  tracker (`tools/input-devices/opentrack_head.py`); the self-test's head
  stills (`MERCS_SELFTEST_HEAD_STILLS`).
- Amended 2026-11-08 by the `opentrack-real` lane (round twelve): OpenTrack
  2026.1.0 itself installed on the fleet's PC and sending to the game, end
  to end under both presets, every axis the way the stand-in sends it; the
  owner's question answered (*Which setups work*): OpenTrack's default
  address is `192.168.0.2`, not the loopback, and no OpenTrack input reads
  a TrackIR camera; a move's bound widened from 5 m to 10 m, as OpenTrack's
  mapping can send 6 m.
- Amended 2026-11-09 by the `head-address` lane (round thirteen), on the
  owner's "Yes" to round twelve's question: the Controls page's Head
  tracking row has an address and port field, saved to `controls.json`
  and refused unless it parses, a line saying what to set in OpenTrack,
  and a message on the page when the game can't open the address (*The
  Controls page and the address*).
- Related: [ADR 0044](0044-the-pilot-sits-inside-the-remade-mech.md) (the cockpit glance and
  free look, presentation only), [ADR 0046](0046-vr-through-openxr.md) (a
  headset's head pose, which wins), [ADR 0153](0153-a-field-of-view-setting.md)
  (the field of view, which none of this changes),
  project notes (the device-neutral
  snapshots the hat is read from; ADR 0110 is held for its library).

## Context

The owner's list (2026-11-06): "Free look support with a joystick hat,
trackIR and Opentrack." His answers the same day:

- **Head tracking: OpenTrack's "UDP over network" output first**, no
  crate. TrackIR's own interface waits until he has asked NaturalPoint.
- **The hat**, as proposed: under **Enhanced**, holding the hat pans the
  view smoothly and it springs back to centre on release; **Classic keeps
  the original's four snap glances** on the hat (the Classic flightstick
  profile, `FLTSTCK.MAP`: hat to `glance_up`, `_down`, `_left`, `_right`).

## What drove the view before this

- **The glance** (`Client::glance`, ADR 0044): keypad 7 and 9 held,
  `INPUTW.MAP`'s `glance_left` and `glance_right`, a signed progress eased
  toward the held side over 36.2 ticks of the gap a tick (the original's
  `0x100253ED`) inside `Client::step`, times 70 degrees. The cockpit's
  alone; out of it, ahead. There was no glance up or down: no file the
  game reads binds one.
- **Free look** (`Client::free_look`): `C` held gives the mouse to the
  head, inside 135 degrees to the side, 60 up and 50 down, springing back
  at 12 a second.
- Both reach the camera as `ViewSubject::glance_degrees` and
  `look_pitch_degrees` (`Client::view_subject`), which turn the cockpit
  view about the eye. The aim, the reticle, the targeting and the torso do
  not read them; the hit jolt's Enhanced kick reads the glance's facing
  (drawn).
- **The headset** (`vr_head::head_frames`): under VR the head pose turns
  the eyes, and by default (`Glance::Replace`) the glance and free look are
  left out.
- **The eye is an input of the simulation's**: `SimInput::Viewer` tells
  the effects pool where the camera stands, and the missile trails' range
  test draws from its random stream (`effects::shed_missile_trail`), so a
  recorded flight keeps the eye. Turning the view does not move it; moving
  the head would.
- **No flight device reaches the game yet**: the devices module is phase
  0's rig (`DeviceSnapshot`, the scripted backend, the census); `gilrs`
  reads vJoy's hats as axes (lane devices-sdl3's trial, 2026-11-06), and
  the pad has no glance binding (its d-pad is nav, reverse, the weapon and
  the radar map), so nothing else shares the glances.

## Decision

All of it in `crates/mercs-client/src/head_look.rs`, presentation only.

### The hat, on the binding layer

`head_look::look_hat` reads the first connected device's first hat off
centre from `DeviceSnapshot`s, so whichever library fills the snapshots
(SDL3 is on trial) drives it unchanged. Today only the scripted backend
does (`MERCS_INPUT_SCRIPT`, played on the flight's own frame clock by
`HatSource`, so a self-test sees the same hat every run). A later
Controls page may name a device and a hat; the rule below is the action
it binds.

**Which rule** (`HatMode`): Classic's glances under Classic's look
(`dressing::classic_look`, the predicate the other Enhanced-only drawn
departures use), the pan otherwise; `MERCS_HAT_LOOK=pan|glance` over it.
No `Presentation` field and no save change: a Custom flight with Classic's
look takes the glances.

**Classic** (`Glances`): the four actions as `FLTSTCK.MAP` binds them, a
diagonal holding two, **one glance at a time in the original's order,
left, right, up, down** (`0x10023C7D`), so a north-west hat glances left.
Left and right are the keypad's glance (70 degrees); up and down are new
to this client and take the original's angles, **50 up and 40 down**
(`glance_up` sets the pilot's tilt to -50, `glance_down` to +40, the
original's tilt negative up). The tilt eases beside the turn
(`Client::glance_pitch`, the same 36.2-tick ease in `Client::step`, and
interpolated between steps as the turn is). Held, they hold; released,
they ease back, as the keypad's do. The keypad's 7 and 9 win while held;
the hat glances where they do not.

**Enhanced** (`HatPan`): held, the view turns along the hat at a steady
**90 degrees a second** (the keyboard's torso pan rate; a diagonal at the
same speed, split between its angles), inside **free look's limits** (135
to the side, 60 up, 50 down), and released it springs back at **8 a
second** (95% of the way in 0.37 s). The pan adds to the mouse's free
look, the two held inside the limits together: one head.
`MERCS_HAT_LOOK_RATE=<deg/s>`, `MERCS_HAT_LOOK_LIMITS=<side>,<up>,<down>`
and `MERCS_HAT_LOOK_RETURN=<per second>` tune it for the owner's flight.

The keyboard's glances are unchanged; they share the glance's state with
the Classic hat, as the same actions.

### OpenTrack's UDP output

`head_look::OpenTrack` binds a non-blocking UDP socket, by default on
**`127.0.0.1:4242`** (OpenTrack's own default port; its default address
is `192.168.0.2`, which the player changes, *Which setups work*), and
drains it once a frame. A packet is **six little-endian `f64`s, x, y, z
in centimetres and yaw, pitch, roll in degrees** (`parse_packet`; a longer
packet, as some senders append a frame number, is read for its first 48
bytes; a shorter one, or one holding a value that is not a number or no
head reaches, past 360 degrees or 10 m, is left out and said once; 5 m
until 2026-11-08).

- **Turn**: the yaw adds to the glance and free look, the pitch to the
  look's tilt, so the view turns about the eye as a glance does. **Roll**
  tips the view's up about the look (`rolled_up`,
  `camera::Placement::oriented`); the desktop's views take the
  placement's up (`compose_world`, `compose_hardware_views`; the world's
  up, to the bit, without a roll), so a rolled frame draws through the
  views' own frustum as a headset's eyes do. The HUD stays on the screen. **Move**: x, y, z (right, up, back) move
  the eye in the cockpit's frame (`Client::head_shift_world`), 1 cm to 1
  archive unit, and the interior is held to the Mech as the hit jolt's
  shift holds it (`Client::jolt_shift` carries the head's move).
- **Limits**: 135 degrees to the side, 60 up, 50 down, 45 of roll, 30 cm
  each way; `MERCS_OPENTRACK_INVERT=yaw,pitch,roll,x,y,z` reverses axes
  (OpenTrack's Output page can too), `MERCS_OPENTRACK_MOVE=<factor>`
  scales the move (0 turns only).
- **Recentre**: `Insert` makes the head as it is now ahead (a key no
  shipped file binds; OpenTrack's own centre key does the same on its
  side).
- **Timeout**: half a second without a packet and the view eases back
  ahead at 4 a second (about a second home); packets again, tracked at
  once. `MERCS_OPENTRACK_TIMEOUT=<seconds>`.
- **The simulation's eye is the eye before the head's move**
  (`Client::viewer_eye`, at each `SimInput::Viewer` and effects-viewer
  site), so a pilot leaning in his seat changes nothing in play: the
  placement's eye to the bit without a tracker.
- **A headset wins**: while a VR frame is running the tracked pose is held
  ahead; nothing on the VR path changes.
- **Off unless asked**: the Controls page's "Head tracking" row
  (`controls.json`'s `head_tracking`: `opentrack`, `address`; a file
  without it reads off), read at the flight's start, or
  `MERCS_OPENTRACK=on|off|<address:port>` over it. An address other than
  the loopback works for a tracker on another machine; on the fleet's PC
  only the loopback is bound (the firewall).

**Both presets.** It changes nothing unless the player runs OpenTrack and
turns the row on, it is a device's input rather than a look, and the
original's own era had no head tracking to recover; a Classic purist
leaves it off. (The lane's recommendation; the owner may hold it to
Enhanced.)

### The axes' signs (amended 2026-11-07, round eleven)

Read from OpenTrack's source, `github.com/opentrack/opentrack` at
`master` on 2026-11-07, not from memory:

- **The packet**: `proto-udp/ftnoir_protocol_ftn.cpp`, `udp::pose`, writes
  the pipeline's pose as it stands, `sizeof(double[6])` bytes, in
  `api/plugin-api.hpp`'s `enum Axis` order `TX, TY, TZ, Yaw, Pitch, Roll`.
  Nothing is turned or scaled on the way out.
- **The units**: centimetres and degrees. `proto-flightgear` and
  `proto-simconnect` scale the moves by `1e-2` to metres (`to_meters`),
  `proto-ft` by 10 to millimetres; `proto-wine` the angles by pi/180.
- **The signs**, as OpenTrack's trackers fill them from their devices'
  documented frames and as its game outputs undo them for games whose
  frames are known:

| Axis | Positive is | Where read |
| --- | --- | --- |
| yaw | head turned **right** | `tracker-rift-140` (`-` the Oculus SDK's yaw, positive anticlockwise from above), `tracker-tobii` (`-rotation_xyz[1]`), `tracker-steamvr` (`atan2(m[2][0], m[0][0])`); `proto-mouse` sends it unchanged as the mouse's x (right); `proto-simconnect`, `proto-fsuipc` unchanged as the sim's heading (right); `proto-flightgear` `h = -Yaw` (FlightGear's heading offset is positive left) |
| pitch | chin **up** | `tracker-rift-140` and `tracker-tobii` unchanged from their right-handed x; `proto-mouse` reverses it to the mouse's y (down); `proto-simconnect` and `proto-fsuipc` `-Pitch` (the sims' pitch is positive down) |
| roll | head tipped onto the **left** shoulder | `tracker-rift-140` and `tracker-tobii` unchanged from a right-handed roll about the axis pointing back (the head's right side up); `tracker-steamvr` `asin(m[1][0])`; `proto-fsuipc` unchanged as FSUIPC's bank (positive left) |
| x | head moved **left** | `tracker-rift-140` (`-x`), `tracker-tobii` (`-position_xyz[0]`), `tracker-steamvr` (`-m[0][3]`), each device's x being right; `proto-flightgear` and `proto-simconnect` send `-TX` to sims whose x is right |
| y | head moved **up** | every tracker above unchanged |
| z | head moved **back**, away from the screen | the trackers' z (toward the user) unchanged; `proto-simconnect` `-TZ` to a sim whose z is forward |

The client's `Pose` keeps its own frame (yaw positive left as the glance,
pitch up, roll positive to the left shoulder, a move right, up and back),
so **yaw and x are reversed in `parse_packet`** and the rest read as they
come. Round nine took all six unreversed, so a head turned right turned
the view left and a lean left moved the eye right; nobody could have seen
it, as nobody had flown it with a tracker. `MERCS_OPENTRACK_INVERT`
reverses any axis after this, as OpenTrack's own Output page does before
it.

Tests: `head_look`'s `a_good_packet_reads_in_opentracks_order` and
`each_opentrack_axis_reads_the_way_the_head_moved` (a packet per axis per
way, read as the player says it), and `main`'s
`opentracks_turns_and_tips_turn_the_view_the_same_way` (each turn and tip
through the cockpit camera and `rolled_up`: OpenTrack's yaw +30 looks to
the pilot's right, pitch +20 up, roll +20 leans the view's up to his
left). Two of OpenTrack's own modules disagree on x
(`tracker-kinect-face` passes the Kinect's x, whose positive is the
user's right; `x-plane-plugin` hands all six to X-Plane unchanged); the
device trackers and the four game outputs above agree, and they are what
a player's tracker and OpenTrack's own curves are set up against.

### A head without a tracker (amended 2026-11-07, round eleven)

`tools/input-devices/opentrack_head.py` (Python's standard library;
tkinter for the window) sends OpenTrack's packet, with OpenTrack's signs,
to `127.0.0.1:4242`, binding only `127.0.0.1`:

- **The window**: a drag on the pad turns the head and tips the chin, the
  wheel or Q and E tip it onto a shoulder, the arrows lean it, Page Up and
  Page Down raise and lower it, Space or the right button brings it ahead,
  P pauses the packets; closing the window stops them, and the game eases
  home.
- **`--tour`**: each axis to one side and the other (yaw 40, pitch 25,
  roll 20 degrees; x 15, y 10, z 15 cm), each held `--hold` seconds (3),
  named on the console with what the game should show; last a pose held
  off centre (turned right 30, chin up 10, tipped left 10) where the
  packets stop, as a tracker lost mid-turn, so the ease home is seen.
  `--axes`, `--delay`, `--loop`.

`opentrack_sender.py` (a fixed pose, a yaw sweep, garbage) stays for
scripts; it now binds `127.0.0.1` for a loopback target too.

**The self-test's head stills**: `MERCS_SELFTEST_HEAD_STILLS=1` draws the
cockpit (`selftest_hardware_frame`) whenever the tracked head has held a
pose for 20 frames and differs from the last still (`HeldPoses`): one
ahead first, one at each of the tour's held extremes, and one once the
packets have stopped and the head is home, named `head-<n>-<pose in
words>.png` under `MERCS_RENDER_OUT`; none in the first three seconds,
while the mission's opening fade darkens the frame. While it is on the
self-test's loop is paced to the wall clock's 60 frames a second, so the
sender's seconds (its holds, the tracker's half-second timeout) are the
run's; unpaced the loop runs several hundred frames a second and caught
the tour's ramps as holds. A self-test path only, outside `Client::step`.

### Which setups work (amended 2026-11-08, round twelve)

The owner asked (2026-11-08) whether this works for every device and setup
that uses OpenTrack. Read from OpenTrack's source at the release tag
`opentrack-2026.1.0`, and tried with that release installed on the fleet's
PC (*Evidence*, 2026-11-08).

**Any tracker OpenTrack reads works, sent through its "UDP over network"
output.** The game reads OpenTrack's output, never its input. OpenTrack's
pipeline (its centre, filter, mapping curves and inverts) runs between the
tracker and the output, and the output writes the pipeline's pose as six
doubles whatever the tracker was (`logic/pipeline.cpp`, `pipeline::logic`,
then `proto-udp`'s `udp::pose`): 48 bytes, 250 a second in this release.
Its Windows build ships these inputs: PointTracker (IR LEDs or a
reflective clip seen by a webcam or a PS3 Eye), neuralnet (a webcam's face),
aruco (a printed marker), easy, Tobii, SteamVR, Oculus Rift, Razer Hydra,
Wii, Intel RealSense, Kinect's face tracker (it needs Kinect's runtime; its
module did not load here), Eyeware Beam, FreePIE UDP (phone apps), Hatire
(an Arduino), UDP (another sender), joystick, s2bot, fusion (two trackers
combined) and test. They differ only before the pipeline. The joystick
input was the one tried end to end here.

**What does not work:**

- **TrackIR's own software without OpenTrack.** NaturalPoint's software
  answers games that load its NPClient interface, and this game does not
  (that waits on NaturalPoint, *Context*). No OpenTrack input reads a
  TrackIR camera or NaturalPoint's software either: the `NPClient` and
  `TrackIR.exe` in its tree, at the tag and on `master`, belong to its
  outputs, which pose as TrackIR to games. So a TrackIR camera has no
  route into this game today.
- **OpenTrack's other outputs**: "freetrack 2.0 Enhanced" (FreeTrack's
  shared memory and the TrackIR emulation), "Joystick emulation (vJoy)",
  "Mouse emulation", SimConnect, FlightGear, OSC and wine. Only "UDP over
  network" turns the head. vJoy's emulation would reach the game as a
  stick's axes and the mouse emulation as the mouse; neither is the head.

**What a player sets:**

1. **OpenTrack's Output**: "UDP over network", then on its settings (the
   button beside it) the address **127.0.0.1** and port **4242**.
   OpenTrack's defaults there are `192.168.0.2` and 4242
   (`proto-udp/ftnoir_protocol_ftn.h`), so choosing the output alone sends
   to an address nothing here listens on. This is the step a player will
   miss.
2. **The game**: Controls, "Head tracking" ticked, or `MERCS_OPENTRACK=on`;
   read from the next flight. The field under the box holds the address
   and port (`127.0.0.1:4242`), and the line under it repeats step 1 for
   whatever the field holds (*The Controls page and the address*).
3. **Start tracking** with OpenTrack's Start, or let it start itself:
   Options, "Game detection", a row `mercs-client.exe` with the profile,
   and "Start tracking automatically when a game starts with selected
   profile, and stop when the game exits" ticked (`gui/process_detector.cpp`).
   That is how the tests here started it without a click.
4. **Centre**: OpenTrack takes its centre at the first pose after Start
   ("Center at startup", on by default; *Evidence*), and on its Center
   shortcut. The game's Insert recentres on its side as well.
5. **An axis the wrong way round**: OpenTrack's Options, the Output tab,
   the axis's "Pre-invert" box, or `MERCS_OPENTRACK_INVERT`. None should
   be needed: OpenTrack's trackers fill its axes with the signs the game
   reads (*The axes' signs*), and its pipeline passed every axis through
   with its sign here (*Evidence*, 2026-11-08).
6. **How far the view goes**: OpenTrack's mapping curves. By default a turn
   passes 1:1 (180 degrees in, 180 out; pitch 90) and a move is multiplied
   by 2.5 (30 cm in, 75 out; `spline/axis-opts.cpp`), so with OpenTrack's
   defaults the game's 30 cm reach is met at 12 cm of real lean.
   `MERCS_OPENTRACK_MOVE=0.4`, or flatter x, y and z curves, makes the
   move 1:1. Players usually steepen the yaw curve (a 30-degree turn of the
   head looking 90); the game takes what it is sent, inside 135 degrees to
   a side, 60 up, 50 down and 45 of roll.

**A tracker on another machine**: OpenTrack there sends to this PC's LAN
address, port 4242, and the game binds that address or `0.0.0.0:4242`
(the Controls page's field since 2026-11-09, which is `controls.json`'s
`head_tracking.address`; or `MERCS_OPENTRACK=0.0.0.0:4242`). Windows'
firewall then asks once about `mercs-client.exe`; allow it on a private
network. Since the page checks an address by opening it, that question
comes when the field is applied (or the page opens with the box on), on
the menu, rather than as the flight starts. Not tried: the fleet's PC
binds only the loopback.

**OpenTrack's UDP input on the same port**: OpenTrack's UDP input (a phone
app's packets, `tracker-udp`) also defaults to 4242, bound on every
address. A player who feeds it and sends the output to this game moves one
of the two, for example the output to `127.0.0.1:4243` and the game's
field to `127.0.0.1:4243`. Not tried: it binds a wildcard. Where the game
then can't open its address, the page says so (*The Controls page and the
address*); whether Windows lets the game's `127.0.0.1:4242` sit beside the
input's wildcard on the same port depends on how the input shares it, which
was not read.

**OpenTrack's joystick input**, for a test without a tracker: its axis
lists are one off in this release. "Joystick axis #1" reads nothing and
"#n" reads the stick's (n-1)th axis (`tracker-joystick/ftnoir_tracker_joystick.cpp`
subtracts 1 twice; unchanged on `master`). And a centred vJoy axis reads
exactly 0, while "Center at startup" waits for the first pose that is not
exactly zero, so the tests nudge one axis at the start. A camera's first
pose is never exactly zero.

**The Controls page and the address.** ~~The row shows the address in its
label and keeps it in `controls.json`; changing it means editing the file
or the lever. **Recommendation: expose it**, as one "address:port" field
under the row, defaulting to `127.0.0.1:4242` and refused unless it
parses, with a line naming OpenTrack's side ("OpenTrack: Output 'UDP over
network', address 127.0.0.1, port 4242"). Three setups need it: OpenTrack's
UDP input on 4242, a tracker on another machine, and another program
holding 4242. In the last case the game says "will not bind" on its
console, which a player never sees, so the page or the HUD should say it
too. The Controls page is lane devices-p2's this round (phase 3); this lane
changed nothing there, and the question is in the fleet's
`notes\questions.md`.~~ The owner said "Yes" (round thirteen), and it is
built (2026-11-09, `head_look::AddressField`; the row is
`head_tracking_row` in `campaign.rs`). Under the box, on the CONTROLLER
half's left panel:

- **"Address and port"**, a field holding `controls.json`'s
  `head_tracking.address` (`127.0.0.1:4242` by default). APPLY, or leaving
  the field changed (Enter, Tab, a click elsewhere), applies it; Escape
  gives the typing up and shows the row's address again. **Refused
  unless it parses** as an address and port with a port from 1 to 65535
  (`head_look::parse_address`): `127.0.0.1` alone is told it needs its
  port, as `127.0.0.1:4242`; port 0, a name such as `localhost:4242` and
  anything else are told what to type; the row keeps the address it had
  ("Kept ..."), and the typed text stays to be fixed. Taken, it is written
  as read (`[::1]:4242`, `127.0.0.1:4243`) and saved to `controls.json` at
  once, as the page's other settings are.
- **What the game found**, under the field: "127.0.0.1:4242 opens on this
  PC.", or in red "The game can't open ...: another program holds port
  4242 (OpenTrack's own UDP input, for a phone's tracker, listens on 4242
  too); pick another, here and on OpenTrack's output." for a port held
  (the remark on OpenTrack's input only for 4242),
  "... is not one of this PC's addresses. With OpenTrack on this PC, use
  127.0.0.1; with it on another machine, this PC's own network address."
  for an address that is not this PC's, and "Windows refuses port ... (a
  program holds it for itself, or Windows keeps it reserved)" for
  Windows' access refusal (`WSAEACCES`, as for a port in a range Windows
  reserves); each ends "Head tracking stays off until it can." An address
  that opens nowhere is still saved: the port may be let go before the
  flight.
- **What to set in OpenTrack**, for whatever the field holds: "In
  OpenTrack: Output "UDP over network", then its settings (the button
  beside it): address 127.0.0.1, port 4242. OpenTrack starts at
  192.168.0.2, which nothing here reads." For `0.0.0.0` it names
  127.0.0.1 or, from another machine, this PC's network address; for an
  IPv6 address it says OpenTrack's output sends only to IPv4 (its settings
  are four numbers and a port, `proto-udp/ftnoir_protocol_ftn.h`), which
  is not refused, since another sender may use it.
- `MERCS_OPENTRACK=...`, where it is set, is named under the row as
  flying over it for the run.

**How the page learns that the game can't open the address: a check, by
opening it.** When the field is applied (the box ticked or not), when the
box is ticked on, and when the page opens with the box on, the page makes
the flight's own bind (`UdpSocket::bind` on the address, as
`OpenTrack::bind` does) and lets it go at once (`head_look::check_open`);
the box ticked off clears what it said, and a page opened with the box off
binds nothing. Chosen over carrying the last flight's failure back because the
player is at the page when he types the address, so he learns it there
and before a flight flown without head tracking, not after one; because
it is the flight's own bind, it says what the flight would; and nothing
has to cross from the mission's window back to the shell. Its limit: a
program that takes the port after the check is found only by the
flight's console line ("will not bind ... no head tracking") and by the
page's next check, which comes the next time the page is opened. An
address that is not this PC's fails in the bind itself
(`WSAEADDRNOTAVAIL`) with nothing bound, so the check needs no list of
the PC's addresses. Opening a LAN address or a wildcard is what raises
Windows' firewall question, so for a player who types one, the question
now comes as the field is applied, on the menu.

**The receiver's one change**: a move past 5 m was refused as garbage, but
OpenTrack's Mapping window offers a move's output range up to 600 cm
(`o_t600`), so a profile set that wide had its deep leans refused and, half
a second later, the view eased home mid-lean. The bound is now 10 m
(`head_look::MOVE_BOUND`), and such a lean is read and held to the 30 cm
reach (`opentracks_widest_move_range_is_read_and_held_to_the_reach`;
`a_short_or_garbage_packet_is_refused` now refuses 12 m). Nothing else in
the receiver needed changing. A frame's seconds are counted after the
packets are drained, so a frame longer than the timeout would read as a
lost tracker for that frame, but the window holds a frame to 0.25 s and the
timeout is 0.5 s by default.

## Consequences

- The simulation's inputs are as they were: the glance's tilt eases in
  `Client::step` beside its turn, a drawn quantity; the soak and the
  standard replays are unchanged (`lane-sp-check.sh`).
- ~~A real stick's hat waits for the devices library (ADR 0110).~~ Since
  2026-11-07 (ADR 0110, accepted) SDL3 reads every stick's hats into the
  snapshots, and the hat looks without a script: vJoy device 1's hat
  panned the view under Enhanced and glanced under Classic (ADR 0110,
  *Evidence*). A script (`MERCS_INPUT_SCRIPT`) still wins where set.
- ~~OpenTrack's axis signs are taken as the client's (yaw positive left,
  pitch up, roll to the left shoulder, x right, y up, z back) without a
  real tracker to check them against; a reversed axis is one word of
  `MERCS_OPENTRACK_INVERT` or one box on OpenTrack's Output page.~~ Two of
  them were the wrong way round: OpenTrack's yaw is positive to the right
  and its x to the left (*The axes' signs*, round eleven); both are
  reversed in `parse_packet` since 2026-11-07. `MERCS_OPENTRACK_INVERT`
  and OpenTrack's Output page still reverse any axis.
- TrackIR's own interface (NaturalPoint's SDK) is not built. ~~OpenTrack can
  already read a TrackIR camera and send it here.~~ It cannot: no OpenTrack
  input reads a TrackIR camera or NaturalPoint's software (2026-11-08,
  *Which setups work*), so a TrackIR camera reaches this game neither
  through OpenTrack nor through NaturalPoint's software until that
  interface is built.

## Evidence (2026-11-06, the release client at `c4e5cca9`, roll at the fix after it)

Self-tests on sig2scn1 at 1280x720 under the launcher's dry-run
environments (`<lane-scratch>\free-look\stills.py`), the hat from a
scripted device (`MERCS_INPUT_SCRIPT`), OpenTrack from
`tools/input-devices/opentrack_sender.py` on the loopback; each run's
`stdout.log` prints the head every 15 frames.

| Run | What it shows |
| --- | --- |
| `E-centre`, `C-centre` | the controls: no hat, no tracker |
| `E-hat-west` | Enhanced, the hat held left from 0.5 s: the view panned about 45 degrees left, the HUD where it was |
| `E-hat-ne` | the diagonal: about 32 up and 32 right, one speed |
| `E-hat-release` | held 0.6 s and released: 39 degrees, then springing back, near ahead at 1 s |
| `C-hat-west`, `C-hat-ne` | Classic: the glance left, and the diagonal glancing right only (the original's order), eased to 0.75 of 70 by frame 45 |
| `C-hat-north` | Classic's glance up, eased toward 50 degrees (45.4 at frame 45) |
| `E-track`, `C-track` | OpenTrack's yaw and pitch turning the view under both presets |
| `E-track-roll3` | roll 15 and a 15 cm lean right: world and cockpit tipped, the dash moved |
| `E-track-timeout2` | packets for 0.3 s then none: "no packet for 0.5 s", 40 degrees easing to 15.7, 5.8, 2.1 and home |

Round nine's `E-track` and `E-track-roll3` were sent by the stand-in with
the client's signs, not OpenTrack's: their yaw 30 and x 15 read as a turn
left and a lean right then, and read as a turn right and a lean left now.

## Evidence (2026-11-07, round eleven, the release client at `98f9e020`)

Self-tests on sig2scn1 at 1280x720 under the launcher's dry-run
environments from this worktree, the Mech held still
(`MERCS_SELFTEST_HELD=0,0,0,0`), `MERCS_OPENTRACK=on`,
`MERCS_SELFTEST_HEAD_STILLS=1`, and `opentrack_head.py --tour --hold 2.5
--delay 3` started at the loop's first frame (`<lane-scratch>\opentrack-sim\stills.py`,
`tours.sh`). Each run left 15 stills: ahead, each axis's two extremes,
the last held pose, and home. Every one was looked at.

| Run | What it shows |
| --- | --- |
| `E-tour3`, `C-tour3` | yaw 40 right: the dash slides left and the target goes to the left edge, the compass (090) and the HUD where they were; left 40 the other way. Chin up 25 shows the sky (Classic: the canopy's struts), down 25 the dash's screens. Tipped onto the left shoulder 20: cockpit and world tip clockwise, the horizon falling to the right; the right shoulder anticlockwise; the HUD level in both. Moved left 15 cm: the dash slides right; right, left. Up 10: the dash drops; down 10, it rises. Back 15: the dash smaller, its whole rim in view; forward 15: larger, cut by the frame's foot. The last pose, right 30, up 10, tipped left 10, held; the packets stop there, the view holds half a second ("no packet for 0.5 s; the view eases back ahead"), then eases home: 30 degrees to 4.6 (Enhanced) or 17.6 (Classic) at the next 30-frame mark, 0.6 or 2.4 at the one after, home within about 2 s; the home still matches the first |
| `E-tour2`, `C-tour2` | the same tour before its last pose was added (it came back to centre before stopping, so no ease to see) |

Each run ends with exit 101 on the self-test's own check that the Mech
turned (`the Mech has to have actually turned`), which a held Mech never
does; the head stills are all written before it. The first, unpaced run
(`E-tour`) took the tour's ramps as holds and its first still in the
opening fade: why the loop is paced and the first three seconds skipped.

## Evidence (2026-11-08, round twelve, OpenTrack 2026.1.0 itself)

**OpenTrack**: the portable build of the release `opentrack-2026.1.0`
(`opentrack-2026.1.0-win32-portable.7z`, sha256 `92ed738f...71813`, the
release's own digest), unpacked in
`<lane-scratch>\opentrack-real\opentrack\install\` with a
`portable.txt` beside `opentrack.exe`, so its settings stay in that folder
(`globals.ini`, `ini\OpenMercs.ini`) and not in the owner's Documents and
registry. The profile `OpenMercs.ini`, written while OpenTrack was closed
(`<lane-scratch>\opentrack-real\scripts\otconf.py`): input "Joystick
input" on vJoy device 3 (DirectInput's instance
`{28BF2FC0-D9F1-11F1-8005-444553540000}`, vJoy's collection 3), its axis
lists 2 to 7 (X, Y, Z, Rx, Ry, Rz to x, y, z, yaw, pitch, roll), no filter,
OpenTrack's default curves, output "UDP over network" to `127.0.0.1:4242`;
game detection on, `mercs-client.exe` to that profile, so tracking started
when the client did, without a click. vJoy 3 was moved by
`tools/input-devices/vjoy_feeder.py play`, axes only, from scripts written
by `scripts\tour.py`: the stand-in's tour in OpenTrack's output units (the
joystick input's full scale is 180 degrees or 100 cm, and the default
curves pass a turn 1:1 and a move times 2.5, so a turn of d degrees is
d/180 of the stick and a move of c cm c/250).

**Its packets, raw** (`scripts\calib.py`: a listener of its own on
`127.0.0.1:4242`; detection on `explorer.exe` so tracking started at
once): 48 bytes each, 250 a second. The tour came out as the stand-in
sends it, each axis alone on its own axis with its sign: yaw +39.987 and
-40.001, pitch +24.988 and -25.005, roll +19.990 and -20.006, x +14.988
and -15.015, y +9.995 and -9.983, z +14.988 and -15.015, the last pose
29.987, 9.989, 9.989 (`calib\B-tour\summary.txt`). The first calibration,
on OpenTrack's default axis lists, found the joystick input's list one off
and the exactly zero centre (`calib\A2-defaults`).

**The game**: the flight build `85e91a8f` (the code of this lane's base
`3898f1b4`; a copy in `<lane-scratch>\opentrack-real\exe\`, so before
the bound's change above), self-tests on sig2scn1 at 1280x720 under the
launcher's dry-run environments, `MERCS_OPENTRACK=on`,
`MERCS_SELFTEST_HEAD_STILLS=1`, the Mech held, `MERCS_JOYSTICKS=off` (vJoy
3 moved OpenTrack and nothing in the game), the feeder started at the
loop's first frame (`scripts\run.py`, `runs.sh`). Stills in
`<lane-scratch>\opentrack-real\stills\`, sheets
`sheet-E-tour.png` and `sheet-C-tour.png` beside them. Every still was
looked at.

| Run | What it shows |
| --- | --- |
| `E-tour`, `C-tour` | 15 stills each, named by the game's own reading of OpenTrack's packets: ahead; turned right 40 and left 40; chin up 25 and down 25; tipped left 20 and right 20; moved left 15 and right 15, up 10 and down 10, back 15 and forward 15; the last pose (right 30, chin up 10, tipped left 10); home. That is the stand-in's tour, name for name. Each still is nearest (mean RGB difference at 160x90, `scripts\nearest.py`) to round eleven's still of the same name (`E-tour3`, `C-tour3`), 15 of 15 in each preset; the same pose is 0.0 to 18.7 apart, the nearest other pose 8.8 to 55.5. OpenTrack was terminated 2.5 s into the last pose: the client said "no packet for 0.5 s" 0.55 s later, then eased 30 degrees to 11.0, 4.1, 1.5 and 0.5 at quarter seconds (Classic, whose mark fell later: 16.5, 6.1, 2.2, 0.8). The home still is ahead again, nearer the run's first still (18.0 Enhanced, 24.4 Classic; the world has moved on) than the last pose (37.3, 51.0) |
| `E-centre` | OpenTrack's centre: the stick turned right 30 before the client started. Detection started tracking with the client and took the centre there, so the game's first pose was ahead ("turned 0.0 right"). The stick to centre: the view turned left 30; to 60: right 30; back to 30: ahead. The fourth still (left 30) is the feeder letting go of the stick at its end |

Each run ends with exit 101 on the self-test's check that the Mech turned,
as in round eleven; the stills are all written before it. No Windows
Firewall prompt appeared and no rule for `opentrack.exe` exists after
seven runs of its UDP output, which binds every address on a port the
system picks before it sends (`QHostAddress::Any, 0`).

## Evidence (2026-11-09, round thirteen, the Controls page's address field)

**Tests** (`cargo test -p mercs-client --bin mercs-client`, `head_look`):
`the_address_field_takes_an_address_and_port_and_refuses_the_rest` (each
refusal's words, and a refusal changing nothing),
`an_applied_address_is_saved_to_the_controls_file_and_reads_back` (the
page's script typing and applying a free loopback port, then
`controls.json` written and read back), `the_page_says_when_the_address_will_not_open`
(the loopback port held by the test's own socket: the message, said when
the page opens with the box on, quiet ticked off, and gone once the
socket lets the port go; and `192.0.2.1:4242`, TEST-NET-1 of RFC 5737,
which no machine is given, refused in the bind as not this PC's), and
`the_opentrack_line_follows_the_address`. Only the loopback is bound.

**The release client at `87e536af`** at the title, 1600x900, under the
launcher's Enhanced dry-run environment, its controls file in the run's
own folder (`MERCS_CONTROLS`), the page driven by
`MERCS_CONTROLS_PAGE_SCRIPT` (`<lane-scratch>\head-address\flight\page-head.txt`)
and captured from outside with PrintWindow
(`<lane-scratch>\head-address\page_run.py`, which also held
`127.0.0.1:4242` with a socket of its own from the script's `say hold`).
Stills in `<lane-scratch>\head-address\page\head-87e536af\`, each
looked at:

| Still | What it shows |
| --- | --- |
| `01-default-opens` | the box ticked, the field `127.0.0.1:4242`, "127.0.0.1:4242 opens on this PC.", the OpenTrack line (address 127.0.0.1, port 4242; starts at 192.168.0.2) |
| `02-port-held` | 4242 held by the run's socket, the field applied again: in red, "The game can't open 127.0.0.1:4242: another program holds port 4242 (OpenTrack's own UDP input, for a phone's tracker, listens on 4242 too); pick another, here and on OpenTrack's output. Head tracking stays off until it can." |
| `03-not-this-pc` | `192.0.2.1:4242` applied: in red, "... 192.0.2.1 is not one of this PC's addresses. With OpenTrack on this PC, use 127.0.0.1; with it on another machine, this PC's own network address. ..."; it is saved, and the OpenTrack line follows it |
| `04-refused` | `127.0.0.1` typed: in red, "127.0.0.1 needs its port, as 127.0.0.1:4242. Kept 192.0.2.1:4242."; the typed text stays in the field |
| `05-applied` | `127.0.0.1:4243` applied: "127.0.0.1:4243 opens on this PC.", the OpenTrack line at port 4243; the run's `controls.json` then holds `"head_tracking": {"opentrack": true, "address": "127.0.0.1:4243"}` |

No firewall rule names this lane's test or release executables after
these runs (`netsh advfirewall firewall show rule name=all verbose`, read
only). The owner's own clicks and typing in the field are the first real
ones: the desk takes no clicks, so every still above was driven by the
script.
