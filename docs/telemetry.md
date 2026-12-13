# Motion telemetry: the packets the game sends

ADR 0202. The game can send a UDP packet every presented frame for a motion
rig and its bass shakers: in its own documented format (**OpenMercs**, below)
for any reader, or as **SimHub's external sim feed**, which SimHub reads as a
game it knows. It reads the flight and changes nothing in it.

## Turning it on

- **Options, Presentation, *Motion rig***: OFF (the default), SIMHUB or
  OPENMERCS, to this PC (`127.0.0.1`) on port **47160**. Kept in
  `graphics.json` with this machine's other settings; from the next flight.
- **`MERCS_TELEMETRY=off|on|<host>:<port>|<port>`** over the row: `on` is
  `127.0.0.1:47160`, a bare port is this PC's, and a host sends elsewhere
  (another PC on the network running SimHub, say).
- **`MERCS_TELEMETRY_FORMAT=openmercs|simhub`**: the format, over the row's.
  With the lever and no row, openmercs.
- **`MERCS_TELEMETRY_SIMDEF=<path>`**: the SimHub definition to lay SimHub's
  feed out by (see *Where the game finds the definition*).
- **`MERCS_TELEMETRY_FRAME=cockpit|legs`**: the motion in the cockpit's
  frame (the default, below) or the legs' (the torso's twist left out of
  the yaw, the rates and the accelerations).

The flight's log says what it sends, where and from where, in one line at
the start (`telemetry: openmercs packets, version 1, 144 bytes, to
127.0.0.1:47160 from 127.0.0.1:61234, one a frame, in the cockpit's frame`),
and the count at the
end (`telemetry: 5412 packets sent to ..., 0 not; footfalls 310, hits 12,
...`). An unreadable lever is said there too, and nothing is sent.

**The game listens for nothing.** For a target on this PC its socket is
bound to `127.0.0.1` (or `::1`); for another PC, to the unspecified address
of the target's family on a port the system picks. Either way it is
connected to the target and never read.

## Timing and frames

- **One packet a presented frame**, and one while the flight is paused or
  under the menu (its running flag clear, its rates and accelerations zero).
  A self-test sends one a scripted frame, as fast as it runs.
- **Time is the simulation's**: the step count (`tick`, 181 a second) and
  seconds from it. Rates and accelerations are differences between frames
  over the steps between them; a frame with no step since the last holds
  the last frame's.
- **The cockpit's frame**: the pilot sits in the torso, so yaw, the
  velocities and the accelerations are the torso's (the legs' heading turned
  by the twist). The legs' heading and the twist come separately. The
  torso pans fast: in the standard run's replay (sig2scn1, the Catapult)
  its twist moved at 200 to 350 degrees a second and recentred at about
  700, and the yaw rate carries that; `MERCS_TELEMETRY_FRAME=legs` leaves
  it out.
- **Signs**: yaw rises turning right (clockwise seen from above); pitch is
  nose up; roll right side down (always 0: the simulation keeps no roll,
  and the hit's jolt and the walk's bob are the view's, not the Mech's).
  Surge is ahead, sway right, heave up, in m/s², each held inside
  ±100 m/s²: the Mech's own acceleration, gravity not added, so standing
  or walking level the heave is 0, in a jump's free fall about −9.7, and a
  landing is a spike (the self-test's IS Jenner's landing reached the
  bound). In a turn the pull toward the turn's centre is the
  speed times the turn's rate, and with the torso twisted it is split
  between surge and sway as the pilot feels it.
- **Events** (footfalls, blows, landings) count since the last packet, and
  the totals since the flight began, so a reader that misses a packet still
  counts them.

## The OpenMercs packet, version 1

144 bytes, little-endian, packed. A reader checks the magic and the version
and the length; a later version raises the version and says its length.

| Offset | Type | Field | Meaning |
| --- | --- | --- | --- |
| 0 | 4 bytes | magic | `OMTL` |
| 4 | u16 | version | 1 |
| 6 | u16 | length | 144 |
| 8 | u64 | sequence | 0 for the flight's first packet, then one more each |
| 16 | f64 | time | the simulation's seconds (`tick / 181`) |
| 24 | u32 | tick | the simulation's step |
| 28 | u32 | flags | below |
| 32 | f32 | yaw | the cockpit's heading, degrees 0 to 360 |
| 36 | f32 | pitch | degrees, nose up (a fall's topple) |
| 40 | f32 | roll | degrees, right side down (0) |
| 44 | f32 | yaw rate | degrees a second, turning right |
| 48 | f32 | pitch rate | degrees a second, nose rising |
| 52 | f32 | roll rate | degrees a second (0) |
| 56 | f32 | surge | m/s², ahead |
| 60 | f32 | sway | m/s², right |
| 64 | f32 | heave | m/s², up |
| 68 | f32 | velocity ahead | m/s |
| 72 | f32 | velocity right | m/s |
| 76 | f32 | velocity up | m/s |
| 80 | f32 | speed | m/s |
| 84 | f32 | HUD speed | kph, as the speed gauge shows it (a running speed) |
| 88 | f32 | throttle | the drive, −1 to 1, negative in reverse |
| 92 | f32 | legs' heading | degrees 0 to 360 |
| 96 | f32 | torso twist | degrees from the legs, positive right |
| 100 | f32 | heat | as the HUD's bar reads it (80 the overheat's threshold) |
| 104 | f32 | jump fuel | 0 to 1; −1 for a chassis without jets |
| 108 | f32 | tons | the chassis's tonnage |
| 112 | f32 | damage | all the damage taken since the last packet, points, a splash's and a fire's included |
| 116 | u8 | hit side | of the largest of them: 0 none, 1 left, 2 centre, 3 right |
| 117 | u8 | footfalls | since the last packet (held at 255) |
| 118 | u8 | hits | blows of a point or more since the last packet |
| 119 | u8 | landings | since the last packet (from a jump or a drop) |
| 120 | u32 | footfalls total | since the flight began |
| 124 | u32 | hits total | |
| 128 | u32 | landings total | |
| 132 | u32 | falls total | topples begun |
| 136 | u32 | shots total | weapon cycles opened (a salvo once) |
| 140 | f32 | nearest blast | metres, the nearest explosion since the last packet; −1 none |

The flags (offset 28), bit by bit: 0 running (not paused, no menu), 1 on
the ground, 2 the jets firing, 3 falling, 4 shut down on heat, 5 destroyed,
6 the cockpit view, 7 reversing, 8 the chassis has jets.

A blow is a piece of damage of a point or more (a missile's or a shell's
hit). A splash and a fire deal theirs a little every step to each section
they reach, some 150 pieces a second in the replay's fight, most of them
hundredths of a point: they add to the damage and not to the count. A
blow's side is its section's: the left torso, arm and leg are left; the
head and the centre torso are centre. Python's `struct` reads the packet as
`<4sHHQdII21fBBBB5If`; `tools/telemetry/receive.py` is a reader, and
`telemetry::Packet::decode` in the client is the reference.

## SimHub

SimHub (9.11.5 or later) reads a game it does not know through its
**external sim integration**: a game definition (`*.simdef`, JSON) names
the game and the fields it sends, and the game sends a binary UDP feed in
that order. SimHub's manual says such a game "can drive all features just
like native integrations": the motion outputs and ShakeIt's bass shakers
both. No plugin is needed. The definition is
`tools/simhub/OpenMercs.simdef`.

### The steps

1. Install SimHub 9.11.5 or later (9.13.5 is the one tried) and close it.
2. Make the folder `%LOCALAPPDATA%\SimHub\ExternalSims\Definitions\OpenMercs\`
   and copy `tools/simhub/OpenMercs.simdef` into it as `OpenMercs.simdef`.
3. Start SimHub; OpenMercs is among its games (its log,
   `C:\Program Files (x86)\SimHub\Logs\SimHub.txt`, says "External sim
   definition loaded: ... OpenMercs"). The shipped definition already
   carries the telemetry signature SimHub 9.13.5 computes for its fields
   (`0x6647B22D`). If SimHub's *Sim definition editor* ever shows another,
   or you change the fields there, open the definition in the editor and
   save it once: the game reads the signature from the saved file.
4. **Choose the OpenMercs the definition made** as SimHub's active game
   (*Change active game*). It has *Launch Game* and *Game config.* and **no
   Activate button**; its home page shows `UDP 47160` and its log says
   "Creating OpenMercs game manager", "External_125d1582-...  game manager
   created" and "[ExternalSimUDPReader] UDP Reader on port 47160 bound
   successfully". It listens for as long as it is the active game. **Do not
   make a custom game called OpenMercs**: a custom game (a gamepad badge on
   its tile, an *Activate* button) is SimHub's game for controllers alone,
   opens no port and never reads the feed. (*Launch Game* needs a start
   command, which the definition leaves unset: start the game yourself.)
5. In the game, Options, Presentation, *Motion rig*: **SIMHUB**. Start a
   flight. The game's log names the definition it read and the signatures
   it sends; SimHub's log says "[ExternalSimUDPReader] UDP Reader on port
   47160 started receiving valid data" when the packets arrive, then "Game
   connected".
6. In SimHub's editor, open the **Telemetry Receiver Tester** while the
   flight runs: it shows the fields it reads, or what is wrong. *Available
   properties* shows the same values as SimHub's own properties.
7. SimHub drives only the devices it has set up (its home page's *My
   devices*): add the motion rig or the bass shakers there, then set up the
   Motion and ShakeIt profiles as for any game.

### Where the game finds the definition

In order: `MERCS_TELEMETRY_SIMDEF`'s file; the file SimHub's registration
link for the game's id names
(`%LOCALAPPDATA%\SimHub\ExternalSims\Registrations\125d1582-eae7-4e12-8d89-b9000e965e11.simlink`,
or `.shlink`); the drop-in,
`%LOCALAPPDATA%\SimHub\ExternalSims\Definitions\OpenMercs\OpenMercs.simdef`;
else the copy built into the game. A definition naming a field the game
does not fill (below) is refused, and nothing is sent: its size is not
known to the game. Editing the field list in SimHub's editor reorders what
the game sends at the next flight, among the fields it knows.

### The feed

A 55-byte header, little-endian, packed (`<IIHHQBQBBQBBBBdI`), then the
definition's fields in its order, each a float32, a byte or a u16:

| Offset | Type | SimHub's name | Value |
| --- | --- | --- | --- |
| 0 | u32 | `GameSignature` | the CRC-32 of the definition's `UniqueId` |
| 4 | u32 | `TelemetrySignature` | as SimHub saved it in the definition |
| 8 | u16, u16 | `LayoutMajorVersion`, `LayoutMinorVersion` | 1.0 |
| 12 | u64 | `EmitterInstanceId` | random, fixed for the game's run |
| 20 | u8 | `PacketId` | 0 |
| 21 | u64 | `PacketsCounter` | the packet count |
| 29 | u8 | `IsSessionRunning` | 1 |
| 30 | u8 | `IsSessionPaused` | 1 paused or under the menu, else 0 |
| 31 | u64 | `SessionId` | random, one a flight: renewed when the simulation's step goes back (a new mission, or one restarted), not after a pause |
| 39 | u8 | `IsReplay` | 0 |
| 40 | u8 | `IsUserInControl` | 1 flying, 0 paused or under the menu |
| 41 | u8 | `IsAIInControl` | 0 |
| 42 | u8 | `IsSpectator` | 0 |
| 43 | f64 | `SessionTimeSeconds` | the simulation's seconds |
| 51 | u32 | `PhysicsDiscontinuityCounter` | 0 (nothing in a flight jumps yet; a net game's respawn would) |

**The header is SimHub's own**: its manual does not lay it out, and the
layout and names here are SimHub 9.13.5's `TelemetryHeader` type
(`SimHub.Plugins.ExternalSims.Fields`, sequential and packed to 1), read
from its assembly's metadata, which agree with the third-party sender the
first version followed (ADR 0202, *Sources*). The game signature's rule was
checked on that sender's definition; the telemetry signature is the one the
owner's SimHub saved for these fields.

The fields the game fills:

| Field | Type | From |
| --- | --- | --- |
| `YawRateDegreesPerSecond`, `PitchRateDegreesPerSecond`, `RollRateDegreesPerSecond` | float32 | the packet's rates |
| `LocalSurgeMs2`, `LocalSwayMs2`, `LocalHeaveMs2` | float32 | the packet's accelerations |
| `LocalVelocityForwardMps`, `LocalVelocityLateralMps`, `LocalVelocityUpMps` | float32 | ahead, right, up |
| `SpeedKmh`, `GroundSpeedKmh` | float32 | the speed, kph |
| `Throttle` | float32 | the drive, 0 to 1 |
| `EngineRpm`, `EngineMaxRpm` | float32 | a stand-in for the engine effects: 1000 idle to 8000 with the drive, 8000 under the jets, 0 shut down; the top 8000 |
| `EngineStarted`, `EngineIgnitionOn` | byte | 1 while the reactor runs |
| `FlightIsOnGround` | byte | 1 on the ground |
| `SuspensionVelocity{FrontLeft,FrontRight,RearLeft,RearRight}Mps` | float32 | the haptic pulses, below |
| `TyreContactSurface{...}` | u16 | 0 |

**The haptic pulses** in the suspension fields: a footfall on all four
corners, `tons / 100` m/s (a 100-ton Mech's step is 1); a blow on its
side's two (left: front and rear left; right: the right pair; centre: all
four), 1.5 m/s for 20 points of damage or more in a frame, down to a tenth
of that for any damage at all (a splash's or a fire's included); a
landing 2 and a fall 2.5 on all four. Each decays to `1/e` in 0.08 s of the
simulation's time. SimHub's own effects scale and shape them; the game
does not.

The shipped definition's `TelemetryBehaviour` (`GameFamily` 2, a top speed
of 30, no rumble strips) is a starting point; the family's values are not
documented, and 2 is the one the working definition uses with rates rather
than angles. Change them in SimHub's editor if its motion asks for others.

## Reading it yourself

`python -I tools/telemetry/receive.py --port 47160 --csv out.csv` listens on
`127.0.0.1:47160`, decodes either format (the SimHub feed by the definition
named with `--simdef`), stops ten seconds after the last packet and prints
each field's range and how often it changed.
