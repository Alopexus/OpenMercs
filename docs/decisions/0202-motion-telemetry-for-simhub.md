# ADR 0202: Motion telemetry over UDP, read by SimHub as an external sim

- Status: **Built** on the game's side, 2026-11-13 (round twenty-two, lane
  telemetry); **the SimHub side is untried**: SimHub is not installed on the
  machine it was built on. Off by default. It reads the flight and changes
  nothing in it: no `RULE` version, no wire change, the simulation's path
  untouched.
- Related: [ADR 0170](0170-free-look-on-the-hat-and-opentrack.md) (the
  other UDP device, OpenTrack, received); `docs/telemetry.md` (the packets
  and the owner's steps); `crate::telemetry` in the client.

## Context

Item 12 of the next ten. The owner: "Add an option to output UDP telemetry
for motion simulators." Asked which software reads it: **SimHub**.

SimHub does not know this game. The question was how SimHub takes a game it
does not know, with the least setup for him to use its motion outputs and
its bass shakers (ShakeIt).

## The routes looked at

1. **SimHub's external sim integration** (SimHub 9.11.5 or later, marked
   beta in its manual). A game definition (`*.simdef`, JSON: the game's
   name and id, a default UDP port, the fields it sends) and a binary UDP
   feed in the definition's order. The manual: SimHub "now allows declaring
   external simulations", and its release notes: they "can drive all
   features just like native integrations". The definition is dropped into
   `%LOCALAPPDATA%\SimHub\ExternalSims\Definitions\<name>\`, or registered by
   a link file. At least 60 packets a second.
2. **A SimHub plugin** (C#, the SDK SimHub installs). A plugin can read our
   packet and publish properties, but SimHub's forum says the game-reader
   API a plugin would need to feed the motion engine as a game is not
   public: the motion and ShakeIt effects would each be set up by hand from
   formulas over the plugin's properties. It needs SimHub's own assemblies
   to build, and a build per SimHub update.
3. **Another game's packet** (Codemasters' "extradata" format, which
   SimHub reads for DiRT): it works in SimHub today, but the game is then
   a rally car to SimHub, its fields fit a car's, and SimHub tries to edit
   that game's own configuration file.

**Chosen: 1**, the external sim integration. It is SimHub's own documented
answer to this question, needs no plugin and no build, and puts the game in
SimHub's game list beside the native ones, so the motion and ShakeIt
profiles work as for any game. Its cost: the feature is beta, and the
feed's header is laid out by SimHub's generator, not by its manual (below).

Beside it the game sends **its own packet** (format `openmercs`), complete
and documented, for any other reader (another motion program, a dashboard)
and for the tests: SimHub's standard fields cannot carry a footfall's
count, a blow's side or the torso's twist.

## Decision

- **The client's sender** (`crates/mercs-client/src/telemetry.rs`): one
  packet a presented frame, from the window's loop (`App::redraw`, where the
  rumble takes the steps' cues) and from a self-test's frames. It reads the
  player's Mech as the frame's last step left it, the rumble's cues the
  steps raised since the last packet (footfalls, landings, shots, blasts)
  and the blows the player took with their sections (`Client::player_hits`,
  by tick). `Client::step` is not touched.
- **Off by default.** The Options page's row (Presentation, *Motion rig*:
  OFF, SIMHUB, OPENMERCS; `graphics.json`, beside the machine's other
  settings) sends to `127.0.0.1:47160`; `MERCS_TELEMETRY=off|on|<host>:<port>`
  over it, `MERCS_TELEMETRY_FORMAT=openmercs|simhub`,
  `MERCS_TELEMETRY_SIMDEF=<path>`.
- **The port, 47160**: inside the project's UDP range (47100 to 47199), clear
  of the dedicated server's 47100 and the LAN discovery's 47199. The SimHub
  definition names it as its default.
- **The socket listens for nothing.** To a target on this PC it is bound to
  `127.0.0.1` (or `::1`): a wildcard bind raises Windows' firewall prompt,
  which, unanswered at an empty desk, adds inbound Block rules for the exe.
  To another PC it is bound to the unspecified address of the target's
  family (`0.0.0.0:0` or `[::]:0`), which a datagram to a LAN address needs;
  that may raise the same prompt once, at the owner's desk when he asks for
  it; an inbound Block rule does not stop an outbound datagram. Either way
  the socket is connected to the target, never read and non-blocking.
- **The motion is the cockpit's**: the torso's heading (the legs' turned by
  the twist), its rates, and the accelerations in its frame, by differences
  between frames over the simulation's own steps, held inside ±100 m/s²
  (a collision replaces a velocity in one step). No gravity in the heave:
  0 standing, about −9.7 in a jump's free fall.
  No roll: the simulation keeps none; the hit's jolt and the walk's bob are
  the view's. The torso pans fast (in the standard run's replay, 200 to 350
  degrees a second, a recentre at about 700), and the yaw rate carries it;
  `MERCS_TELEMETRY_FRAME=legs` takes the legs' frame instead, for the owner
  to compare on the rig.
- **A blow is a piece of damage of a point or more.** A splash and a fire
  deal theirs a little every step to each section (the replay: 10,892
  pieces in 70 s, against the rumble's 516 steps with damage); those add to
  the damage and pulse the shakers, but do not count as blows.
- **The OpenMercs packet, version 1**: 144 bytes, laid out in
  `docs/telemetry.md`, with a version and a length, events since the last
  packet and totals since the flight began.
- **SimHub's feed** is laid out by a definition: the one SimHub has
  registered or dropped in for the game's id, else
  `tools/simhub/OpenMercs.simdef` built in. Its 19 fields are standard ones a
  working definition is known to carry, typed as SimHub's editor types them:
  the three rates, the three accelerations, the three velocities, the
  speed, the throttle, an engine stand-in (from idle to the top with the
  drive, the top under the jets), the reactor's state, on the ground, and
  four suspension velocities carrying the haptic pulses (a footfall on all
  four sized by the tons, a blow on its side's two sized by its damage, a
  landing and a fall). A definition naming a field the game does not know
  is refused.

## The SimHub feed's header, and what is not known

SimHub's manual describes the feed but not its bytes: its editor's "copy
demo code" generates the packet's structure for a definition. SimHub was not
installed here (checked: no install folder, no uninstall entry), so the
generator was not run. The one public reading of the header is a working
third-party sender for another game (*Sources*): 55 bytes,
`<IIHHQBQBBQBBBBdI`, then the fields in the definition's order. The game
sends the same header, the bytes whose meaning is unknown as that sender
sends them, and its own values for the rest: the game and telemetry
signatures, the layout's version, a random sender id, a packet count, a
random session id renewed when the flight runs again after a pause, a
running byte, the simulation's seconds and the count of renewals.

- **The game signature** is the CRC-32 of the definition's `UniqueId`:
  reproduced on that sender's definition (`0x450BC1A7`), and a unit test
  pins it.
- **The telemetry signature** (over the fields) was not reproduced from the
  CRC-32 of any serialisation tried, so the game reads it from the
  definition. The shipped copy carries 0; SimHub recomputes the signatures
  when it loads a definition (its manual), and the third-party sender reads
  them from the file SimHub keeps, so its editor is taken to write them
  there when it saves: the owner saves the definition once
  (`docs/telemetry.md`, *The steps*). That is an inference, not seen. The
  game says in its log which definition it read and what it sends.
- **Not tried against SimHub.** What was tried: the client's unit tests
  (the levers, the binding, the motion's signs, both packets' layouts, a
  definition read and refused, a send and a receive on the loopback) and
  three self-tests whose packets a receiver of our own decoded on the
  loopback (`tools/telemetry/receive.py`; *Evidence*). The receiver tester
  in SimHub's editor is the first check of the feed itself; where it
  disagrees, the header is one function (`telemetry::Feed::encode`).
  *(Amended 2026-11-14: tried against SimHub 9.13.5 on the owner's PC, and
  the header read from SimHub's own type; see* Against SimHub 9.13.5*.)*

## Evidence

The debug client's self-tests, `MERCS_TELEMETRY=on` (so `127.0.0.1:47160`),
the receiver bound to `127.0.0.1:47160` (`<lane-scratch>\telemetry\run-*`):

| Run | Packets sent, decoded, gaps | What moved |
| --- | --- | --- |
| The IS Jenner on bet1scn1, 30 s, the self-test's walk (full throttle, a quarter turn right, the torso panned), jets from 8 to 11 s; openmercs, at `102af05d` | 1800, 1800, 0 | the yaw round the compass at 22.5 degrees a second, the torso's twist from 3 to 45, speed to 25.7 m/s, 39 footfalls, the jets' flag and fuel (1 to 0.70), off the ground and down (a heave of −9.7 in the fall, the bound at the landing), 1 landing, 37 shots, heat to 14 |
| The standard run's replay (sig2scn1, the Catapult, 70 s, a fight); openmercs, at `b31042bc` | 4200, 4200, 0 | 27 blows (11 left, 8 right, 7 centre) and 198.9 points of damage over 183 packets, 76 footfalls, 8 landings, the nearest blasts, a collision's deceleration at the bound |
| The IS Jenner, 12 s, jets from 4 to 6 s; simhub, the built-in definition, at `102af05d` | 720, 720, 0 | the header's counter, running byte and seconds; every field of the 19, the engine stand-in from 1456 to 8000, the suspension pulses to 2 at the landing, on the ground |

Signs checked against the data: turning right, the yaw rate is positive;
with the torso twisted 45 degrees right of legs turning right at 22.5
degrees a second, the velocity sits about 11 degrees left of the legs'
facing (the simulation's velocity trails its heading by about half a
second) and the pull toward the turn's centre, the speed times the rate
(8.05 m/s²), splits as surge 6.69 and sway 4.48 in the torso's frame.
The first replay, at `102af05d`, counted every splash and fire piece as a
blow (10,892); `b31042bc` counts a blow from a point.

## Against SimHub 9.13.5 (amended 2026-11-14)

The owner installed SimHub 9.13.5, copied and saved the definition, and
flew (checklist 22: "Got part way through this, but I don't think SimHub is
seeing the OpenMercs process").

- **What reached SimHub.** His save wrote `TelemetrySignature` 1715974701
  (`0x6647B22D`) into the drop-in; the flight (bet1scn1 through the title,
  14:03 to 14:17) read that file and sent 120,477 packets with it, 0
  failed. SimHub's log: the OpenMercs game manager created at 14:03:36,
  "Game connected" at 14:03:43; the manager restarted at 14:03:51,
  connected 14:04:07, disconnected 14:04:32; connected again 14:08:08,
  disconnected 14:19:04 (the gap from 14:04:32 is not explained by the
  game's log, which has no clock). So SimHub took the packets: the header
  and both signatures were accepted. *(Corrected the same day: it did not.
  Those lines were a* custom game *called OpenMercs switched on and off, not
  packets; see* What SimHub was running*, below.)*
- **Why it looked unseen.** After 14:19 SimHub held no UDP socket at all (its
  only port the web server's 8888), and a 25 s synthetic feed laid out as
  `Feed::encode` lays it drew no answer and no log line. SimHub's own text
  for such a game (its `CustomSupportedGameManagerConfigurationUI`
  strings): "this game having no telemetry, you need to activate it
  manually; alternatively you can configure automatic switching and/or
  activation based on process", and "SimHub will detect the configured
  processes to automatically start or stop the telemetry generation". The
  shipped definition named no process (`DetectionProcesses: []`), so SimHub
  could not see the game run, and listened only while the game was
  activated by hand. **Now** the definition names `mercs-client`, and
  `docs/telemetry.md`'s steps say to press *Activate* or turn on the
  activation by process. *(Corrected the same day: the text quoted is a
  custom game's, and the activation it describes opens no port; see below.
  The process name stays in the definition: SimHub uses it to see the game
  run.)*
- **What SimHub was running** (found the same afternoon). Pressing
  *Activate* changed nothing: SimHub still held no UDP socket, and its log
  named the manager as `SimHub.Plugins.CustomGames.ControllerGameManager`
  under the id `Custom_72c93222-...`, while our definition's id is
  `125d1582-...`. SimHub runs a definition through its own managers
  (`ExternalSims.Runtime.ExternalSimManagerV3`, whose
  `ExternalSimUDPReader` holds the port); `ControllerGameManager` is a
  *custom game's*, which SimHub's own text says is "intended to be used for
  motion generation based on controllers" for "a game with no native
  telemetry": switched on and off by *Activate*, no port. The OpenMercs he
  had chosen was such a custom game (a gamepad badge on its tile), not the
  definition's. When he chose the other OpenMercs, SimHub logged
  "External_125d1582-eae7-4e12-8d89-b9000e965e11 game manager created" and
  "[ExternalSimUDPReader] UDP Reader on port 47160 bound successfully"
  (16:45:53), its home page showed `UDP 47160`, Running, and it has no
  *Activate* button. A 30 s synthetic feed laid out as `Feed::encode` now
  lays it, with the saved signature, drew "UDP Reader on port 47160 started
  receiving valid data", "state changed. Running=True, Paused=False" and
  "Game connected" (16:47:11): **SimHub reads the feed**, header, both
  signatures and the session flags. The steps now say to choose the
  definition's entry and never to make a custom game of the same name.
- **The header, from SimHub itself.** SimHub's assembly declares the
  header as `SimHub.Plugins.ExternalSims.Fields.TelemetryHeader`
  (sequential, packed to 1): `GameSignature`, `TelemetrySignature`,
  `LayoutMajorVersion`, `LayoutMinorVersion`, `EmitterInstanceId`,
  `PacketId`, `PacketsCounter`, `IsSessionRunning`, `IsSessionPaused`,
  `SessionId`, `IsReplay`, `IsUserInControl`, `IsAIInControl`,
  `IsSpectator`, `SessionTimeSeconds`, `PhysicsDiscontinuityCounter`: 55
  bytes, the layout this ADR took from the third-party sender (read from
  the type's metadata, no method bodies). Two meanings differed from what
  the game sent: a pause was `IsUserInControl` 0 with `IsSessionPaused`
  still 0, and every end of a pause renewed the session and raised the
  discontinuity count, so SimHub saw a new session at each unpause.
  **Now** a pause is `IsSessionPaused` 1 with the pilot not in control; the
  session is one a flight, renewed when the simulation's step goes back (a
  new mission or a restart: `App` keeps one sender for the run); the
  discontinuity count stays 0 (a net game's respawn would be one; not
  counted yet).
- **The signature shipped.** The shipped definition carries `0x6647B22D`,
  what SimHub 9.13.5 computed for its 19 fields, so a game without the
  saved file still sends what SimHub expects; a test pins it.
- **Not yet seen**: the fields' values as SimHub shows them (its receiver
  tester or *Available properties*) and a device driven by them; the owner
  has no rig or shakers set up in SimHub yet.

## The process entry's shape (amended 2026-11-15)

The definition flown in checklist 23 (`cc372d8c`) named the process as a
bare string, `"DetectionProcesses": ["mercs-client"]`, and SimHub would not
open it. The owner: "Failed to open definition. Error converting value
"mercs-client" to type 'SimHub.Plugins.ExternalSims.ExternalSimProcessDetection'.
Path 'DetectionProcesses[0]'". The string had been written by guess, and the
test beside it pinned the guess.

SimHub 9.13.5's `SimHub.Plugins.dll` declares the entry as a class,
`ExternalSimProcessDetection`, with two properties: `ProcessName` (a
string) and `FileChecks` (a list of `ExternalGameProcessDetectionFileCheck`).
SimHub's own entries name a process without `.exe` (`FlatoutX1US`). So the
definition now reads `"DetectionProcesses": [{ "ProcessName": "mercs-client",
"FileChecks": [] }]`, and a test pins that shape.

Checked with SimHub's own reader: its `Newtonsoft.Json` 13.0.4 read the
definition, without the telemetry block, into its own
`ExternalSimManifest`. The flown file failed with "Could not cast or convert
from System.String to SimHub.Plugins.ExternalSims.ExternalSimProcessDetection"
(the cause under his error), and the new one loaded with one process,
`mercs-client`, and no file checks. The telemetry block is the part his
SimHub had already opened in checklist 22's definition. Outside SimHub, that
block needs SimHub's field-type registry, so the check leaves it out.

## Consequences

- Nothing moves in the simulation, the replays or the soak; the frame pays
  for a few dozen bytes encoded and one non-blocking send.
- A frame rate under 60 sends under SimHub's 60 a second. The owner's two
  machines run at 60 and over; a fixed-rate sender on its own thread is the
  remedy if one does not.
- The SimHub route depends on a beta feature; a change in its contract is a
  change to `Feed::encode` and the shipped definition.

## Sources

- SimHub's manual, *External sim integration*:
  <https://manual.simhubdash.com/external-sim-integration> (the definition,
  registration, the drop-in folder, the 60 Hz floor, the receiver tester,
  "never change" the signatures, which are recomputed on load).
- SimHub's downloads and release notes (9.11.5 to 9.11.7):
  <https://www.simhubdash.com/download-2/>.
- SimHub's forum on plugins and game readers:
  <https://simhubdash.com/community-2/simhub/api-for-custom-modules>.
- The working third-party sender read for the header (GPL-3.0; its facts
  about the format read, none of its code taken):
  <https://github.com/DMUSER15/SC-Motion-Haptic-Bridge>, `docs/ARCHITECTURE.md`
  (*SimHub packet*) and `config/simhub/Star Citizen.simdef`.
