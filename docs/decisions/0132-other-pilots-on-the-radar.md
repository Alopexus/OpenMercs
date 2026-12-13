# ADR 0132: Another pilot's world actor carries his reactor's lifecycle bits on the client, so the radar shows him

- Status: **Accepted**, 2026-11-03, the owner's flight finding on build
  `0083b769` ("Bots are also not showing up on radar presently, which is
  a bug that also needs to be resolved") and his answer "Classic too",
  built by the fleet's `net-radar` lane under
  [ADR 0107](0107-multiplayer-is-planned.md). Both presets: the radar's
  contacts are one list (`mercs_app::hud::contacts`) that the recovered
  HUD and the Enhanced HUD both draw. No `RULE` version. The other
  pilots' part changed no wire (protocol 15); the AI's part (below,
  "The AI on a campaign scene") adds a bit to a snapshot's drawn states
  (protocol 16). Only the client's presentation copy is written; nothing
  reaches the simulation's step or a single-player flight.
- Related: [ADR 0114](0114-the-windowed-client-joins-a-match.md) (the
  presentation copy, its puppets), [ADR 0113](0113-many-pilots.md)
  (phase 2's D6: every other pilot on the radar; section 12: the silent
  bits), [ADR 0127](0127-a-leavers-mech-stands-and-his-entry-is-kept.md)
  (a leaver silent through his grace).

## Context

The radar's actor loop (`0x1004FF76`–`0x1004FFE0`, `hud::contacts`)
takes a contact whose world flags carry `0x1400` and none of `0x4816`:
not excluded, not a multiplayer slot (silent), not destroyed, and not
`0x0010`, the power-down bit. The server's step writes that bit on every
Mech (`step_lifecycle_flags`): the spawn reset sets it, and it goes when
the reactor first reaches `RUNNING` (and comes back with a shutdown).

The client draws a net game from a copy of the mission it never steps
(ADR 0114); every other actor is a puppet posed from the snapshots. So
nothing ever cleared the spawn's bit on another pilot's actor.

**Measured** (the client's new `net: radar:` lines, a loopback FRE2 game
with three bots from this build): before, every other pilot's actor read
`flags 0x0410` (contact plus power-down), `radar false`, with the match's
radar option on and no silent pilot; the frame shows the target box on
`PILOT 2` at 492 m dead ahead and nothing on the radar's 1000 m scale.
The server's own runtime shows the same pilots (the archive test
`on_sandbox_pilot_zeros_radar_shows_the_other_pilots`) because its
pilots are stepped.

## Decision

**Each frame, every other pilot's world actor on the copy takes the
lifecycle bits his snapshot implies** (`net_puppet::lifecycle`, called
where the puppet is posed or parked):

- posed and not shut down (the wire's `FLAG_SHUT_DOWN` clear): `0x0010`
  off and `0x2000`, the power bit, on, as the server's `RUNNING` arm
  leaves them;
- posed shut down: `0x0010` on and `0x2000` off, as the server's
  `SHUTDOWN` and `OFF` arms leave them, so a shut-down pilot leaves the
  radar as he does in the original;
- parked (no snapshot names him): `0x0010` on, so he is not shown where
  he was last seen (`net_puppet::PARKED_Y`'s promise).

The silent bits (`0x0800 | 0x4000`, `MissionRuntime::set_pilot_silent`)
are not touched, so a stalled pilot after the 910 ticks and a leaver
through his grace still drop off the radar and come back when heard.

An AI actor's `0x0010` is written by its state machine on the server
(`classic_state_entry_goes_dormant`, the state exit), which the
snapshot did not carry; measured and done in "The AI on a campaign
scene" below.

## Evidence

- Unit test `net_puppet::tests::another_pilot_is_on_the_radar_while_his_reactor_runs`:
  the spawn's `0x0410` hides him; running shows him (`0x2400`); shut
  down or parked hides him; silent hides him whatever his pose, heard
  again shows him; an AI actor's and the player's own bits untouched.
- Loopback FRE2, Enhanced, three bots: every other pilot `flags 0x2400
  radar true` from the first frame they are drawn; the still shows them
  as red contacts.
- Loopback FRE2, Classic, Bot1 quiet from 30 s to 45 s of its flight
  (`--quiet 30-45`): pilot 1 `0x2400 radar true` from tick 1675; `net:
  slot 1 silent` and `0x6c00 radar false` at tick 6844; `heard again` and
  `0x2400 radar true` at tick 8668 (10 s later). The radar's crops at 25
  s, 32 s and 42 s of the client's flight show two contacts, one (the
  silent pilot gone), then three.

## The lead marker (the same lane's second part)

The Enhanced HUD's lead marker (`Client::lead_screen`) looked for the held
target among the AI actors alone, and a puppet's velocity was never
written, so a net pilot targeted had no lead. `lead_target` (in
`main.rs`) finds the target's Mech among the AI actors and then the other
pilots (single player has none, so its lead is unchanged), and
`net_puppet::pose` writes the snapshot's velocity as a tick's, as the
simulation keeps it (zero when parked). The particles' drift reads the
same field, so another pilot's dust and exhaust now trail as an AI Mech's
do. Evidence: the unit test
`net_puppet::tests::the_lead_marker_leads_another_pilot_by_his_velocity`
(the pilot is found, a tick's velocity, a lead predicted ahead of him, an
AI actor still found, the player's own not led, parked still).

**Seen in a scripted net run** (loopback FRE2, Enhanced HUD, three
bots, the client with `--net-lock 3 --net-weapon 2`: the nearest pilot
locked every 3 s, slot 2, a medium laser, selected): the weapons list
shows `M LASER` selected and the lead marker's ring stands beside
`PILOT 2`'s box, on his left at 344 m and on his right at 309 m as he
turns (`<lane-scratch>\net-radar\lead-marker-800-920.png`). It is absent where `mercs_sim::lead::predict` writes none: the
target standing still, beyond the shot's lifetime (about 520 m), or a flight
time under one frame of the debug client. The scripted client could not
select a weapon before: a flight's `SelectWeapon` orders went to the
server but not to the copy's controller, which the HUD and
`lead_screen` read. They now do, as a device's do through `order`, and
`--net-weapon <slot>` replaces the flight's selections from the first
tick.

## The AI on a campaign scene

**Measured** (loopback `bet1scn1`, Enhanced, three bots, a server with a
temporary census beside the client's `net: radar: ai` line, the same
build): the server holds three AI actors. At tick 2 one wakes (`0x0400`,
then `0x2400` running from tick 1157) and is on its radar; two stay
dormant (`0x0410`, lifecycle `SHUTDOWN`) and are not. Its radar for the
client's pilot shows that AI actor and the three bots. The client's
copy holds six AI actors (the scene's three plus the three the server
seats pilots in: the copy seats only the player), every one `0x0410`
for the whole game: **none on its radar**, neither the awake AI nor the
bots, who on a campaign scene are AI puppets on the copy, out of reach
of the pilots' lifecycle above.

Nothing in the snapshot told a dormant AI actor from an awake one: its
`FLAG_SHUT_DOWN` is the heat's shutdown or the pilot's key, and the
state machine's dormancy is neither. So **the wire carries it**: the
server's `world_view` sets `FLAG_DORMANT` (32) in an actor's drawn
states while its world actor has `0x0010` (every actor, the truth on
the server), and `net_puppet::lifecycle` gives a copy's AI actor
`0x0010` from it, and also when no snapshot names it (the three the
copy holds that the server does not). A pilot's bits are still taken
from his reactor as above. Protocol 16.

Evidence:

- Unit test `another_pilot_is_on_the_radar_while_his_reactor_runs`,
  extended: an AI actor built with the spawn's bit is off the radar;
  posed awake it is on it (`0x0400`, its reactor's flag aside), posed
  dormant or unnamed it is off.
- After, the same run, Enhanced: the client's line reads `0x0400 x4 (4
  on the radar), 0x0410 x2 (0 on the radar)`, the server's radar's four
  (one AI actor, three bots). The radar's crops
  (`<lane-scratch>\net-radar\strip-after-e.png`: frames 200, 500
  and 700, then the run before at frame 540) show the helicopter as a red contact in
  the target's brackets and the bots in blue; before, nothing.
- After, Classic (`--rules classic`, the recovered HUD): the same four
  from tick 5245; the recovered radar's crops
  (`<lane-scratch>\net-radar\classic-radar-crops.png`) show the
  enemy's red cross at the rim and the bots' green dots.
- Single player unchanged: `mercs-client --selftest bet1scn1` (8 s) with
  the client before this part and after it writes sixteen stills
  identical in RGB, among them the cockpit's radar with the lance in
  blue and an enemy in red (`<lane-scratch>\net-radar\sp-bin2`,
  `sp-bin4`); `lifecycle` is called from the net game alone.
