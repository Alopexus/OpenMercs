# MercNet: the original's multiplayer

Status: **a first inventory, 2026-10-27; phase 0's reading, 2026-10-31.**
The modes, host options, maps, player limits, chat and session flow are
read from the help file and the shell, measured unless marked *inferred*.
The second pass read the simulation (`mercsw.dll`, 16-bit) for the option
bytes, every reader of the network flag, the radar, the score and how a
map is loaded, and the unpacked shell image for what the shell writes.
What remains is in *Not determined*; the packet tags beyond the Mech state
and the kills are for interest only. Written for
project notes.

Mercenaries calls its multiplayer **MercNet**; *NetMech* is MechWarrior 2's
name for the same thing, and the project uses both.

## Sources

All in the installed tree (`ref_env/installed-tree/Program Files/Activision/
Mercenaries Titanium/`):

| File | What it is |
| --- | --- |
| `mercnet.exe` | the multiplayer launcher; starts the simulation (its `_spawnlp` import, *inferred*) |
| `netshell.dll` | the multiplayer shell: every screen below |
| `GAME.HLP` | the player's help; its *MercNet* topic describes every screen and option |
| `WINNET.HLP` | network troubleshooting only, not the feature |
| `anet2.dll`, `Anet\` | Activision's ANet networking library and its transport drivers (`wipx2`, `wmodem2`, `wserial2`, `winets2`) |
| `Missions\*.MWM` | the thirteen MercNet maps, each a tar archive. **Not in `MW2.PRJ`** |
| `NETKEY.MAP` | empty (0 bytes); in-flight net keys are in `GAMEKEY.MAP` |
| `MW2NET.CFG` | written by the shell at launch: the host's options |
| `MW2CAR.CFG` | written by the simulation at shutdown: the kill matrix and the winner, for the results screen |

`netshell.dll` and `mercnet.exe` are packed with the same Lee Hasiuk
compressor as the 8-bit `MERCSW.DLL` (source inventory).
The shell addresses below are in the unpacked image (real entry
`0x1002EB00`); the simulation's are in the 16-bit `mercsw.dll`.

## Modes

The limit parser (`0x1001C600`) knows only five words: `FREE`, `TEAM`,
`CLAN`, `IS` / `INNER_SPHERE` and `MAXPLAYERS`. So there are two modes:

- **Free for all**: every warrior against every other. In free for all each
  warrior picks the squad logo painted on their own Mech.
- **Team**: two squads, A and B. The host picks each squad's logo and
  affiliation, and the two may not be the same. Warriors are divided
  between the squads at random, and each may switch their own side.

A team map's goal comes from its mission, not the mode: on BAS1, BAS2 and
BAS4 each squad destroys the other's base and protects its own; on BAS3 one
squad attacks a mobile command post and the other defends it (the maps'
briefing files).

No time limit, kill limit or computer opponents were found in the shell's
options, strings or the help text.

## Host options

From the help text and the shell's option strings (`0x10037EEC` to
`0x100380CC`). The host alone sets them; joiners see them on the Mission
Information screen.

| Option | Values | Effect |
| --- | --- | --- |
| Regeneration | on / off | a destroyed warrior comes back by pressing Spacebar |
| Unlimited ammo | on / off | ballistic and missile ammunition never runs out |
| Heat tracking | on / off | off: Mechs take no heat |
| Splash damage | on / off | off: no damage from nearby explosions |
| Collision damage | on / off | off: no damage from collisions or falls |
| Radar | on / off | off: no radar, and targeting is manual (reticle on the Mech, then Q); on: F2 toggles it in flight |
| Weight limit | 25 to 100 tons, steps of 5, default 100 | per Mech; the shell alone enforces it (below) |
| Gravity | 0.25 to 4.0 g, steps of 0.25, default 1.0 | shown to two decimals; changes jump jets and speed |
| Time of day | dawn, day, dusk, night; default day | the mission's starting time |
| Temperature | cold, normal, hot | how fast Mechs heat and cool |
| Max players | up to the map's limit | |
| Mech level | standard or custom | the host may refuse custom Mechs; **the same shell byte as time of day** (below) |
| Password | set with the `/p` chat command | |

### Where the options go

At launch the shell's `saveOptions` (`0x1001C490`) writes **`MW2NET.CFG`**:
the same 23-byte layout as `mw2dif.cfg`, which the simulation loads into
the difficulty record `[0x100AEA44]` through `0x10024CF0` when the game is
networked ([heat.md](heat.md), the record's section). The options flag
byte's bits land in the record:

| Bit | Record byte | Option | |
| --- | --- | --- | --- |
| 0 | `+8` | regeneration | measured; matches the regenerate prompt's reader |
| 1 | `+0` | unlimited ammo | measured: the round-taking routines `0x1000CE3F` and `0x1006C554` skip the local player's Mech while it is set (`0x1000CF2E`, `0x1006C5D4`, `0x1006C651`), and an empty bin then no longer stops it firing; cheat 2 toggles the same byte |
| 2 | `+4` | heat tracking | measured: nonzero is on; with it zero the heat update `0x10035A9B` holds the local player's heat at zero; the cheat menu's "Heat Tracking" toggles the same byte |
| 3 | `+2` | splash damage | measured; the splash reader ([effects](../../crates/mercs-sim/src/effects.rs) module notes) |
| 4 | `+3` | collision damage | measured; the collision and landing gate |
| 5 | `+9` | radar | measured; in a network game it gates **the whole radar**, not only the map pane: set-up, step, draw and shrink run only when `+9` is set or the game is single player (`0x10016F32` to `0x10017B6A`); [hud.md](hud.md), element 6 |

- **Temperature** is stored at `+0x13` as -50, 10 or 70 for cold, normal
  and hot (`0x1001C53A` to `0x1001C54C`). In a network game the simulation
  takes it **in place of the planet's temperature** `[0x10090160]`
  (`0x10070F95`).
- **Gravity** is stored at `+0xF`, shifted left twelve bits; in a network
  game the simulation takes it in place of the planet's gravity, scaled by
  `value / 65536 × 0.0296` (`0x10070F2F`). The shell's byte is in
  sixteenths of a g, measured: it shows the byte times 0.0625 to two
  decimals (`0x10002787`), and its spinner (`0x1000B5E0`) moves it by 4
  from 4 to 64, default 16.
- **`+0xB` is the time of day**, measured. The shell writes the 0-based
  choice of its time list (default 1). In any network game `0x10071253`
  puts it in place of the planet's `INIT` start stage (the test at
  `0x10071245` checks the record pointer, not the value, so 0 replaces
  too), and `0x1001F546` turns the stage into the clock's starting time
  through the day thresholds 5, 7, 17 and 19 hours (each times the day's
  length over 24): **0 starts at 05:00, 1 at 07:00, 2 at 17:00, 3 at
  19:00**. That the four are dawn, day, dusk and night in that order is
  *inferred* from the help text's order and the hours.
- **The time-of-day byte is also the custom-Mech gate**, in the shell
  (`[0x1004462B]`): at 0 a custom Mech is refused ("the game host has
  decided to disallow custom 'Mechs", `0x1002E2D4`), and only a nonzero
  value lists the player's own Mech files (`0x10010754`). So choosing dawn
  apparently forbids custom Mechs, and the help text's "Mech level" is
  this byte rather than a setting of its own. A shell defect, *inferred*.
- **`+0xA` is "this is a team game"**, measured. The shell copies bit 1 of
  its mode byte into it (`0x1001C556` to `0x1001C582`), the same bit that
  chooses the team or the free-for-all list on the mission screen. The
  simulation reads it in three places: the in-flight message box adds its
  "send to friendly" and "send to enemy" lines when it is set
  (`0x100691A0`); with it clear, the objectives pane labels a lone kind-2
  objective "Target:" rather than "Bonus:" (`0x1006848D`); and with it
  clear, `0x100410DC` names the leader by the score (`0x10041121`, below),
  `-2` on a tie, into `[0x101FD7B2]`.
- **The weight limit never reaches the simulation.** The shell keeps it at
  `[0x10044628]` (default 100, spinner `0x1000B4F0`, 5 tons a click from
  25 to 100) and checks Mechs against it itself; `MW2NET.CFG` has no field
  for it.
- **What else the file carries.** `saveOptions` writes only the six flag
  bits, `+0xA`, `+0xB`, `+0xF` and `+0x13`; the other bytes come over from
  the existing `MW2NET.CFG`, or `mw2dif.cfg` when there is none
  (`0x1001C499` to `0x1001C4E6`). Loading it in a network game,
  `0x10024CF0` forces `+1` (invulnerability) to 0 and `+5` to 2. In single
  player the same loader zeroes the three words at `+0xB`, `+0xF` and
  `+0x13` and sets `+2`, `+3` and `+9` to 1, so splash, collision damage
  and the radar are always on there (`0x10024D68`).

The project already models the record for single player
(`crates/mercs-sim/src/difficulty.rs`, the splash and collision gates), so
most of MercNet's options are bytes the recovered laws already read.

## Maps

Thirteen, one `.MWM` archive each. The shell lists `MISSIONS\*.mwm` and
reads each one's name file, its three limit files (`lim0` to `lim2`) and
its briefing.

| Id | Name | Planet, ground | Mode, players |
| --- | --- | --- | --- |
| BAS1 | Commander's Honor | Bensinger, canyons | team, 8; squad A Clan |
| BAS2 | Eye for an Eye | Rockland, canyons | team, 8; squad A Inner Sphere |
| BAS3 | Scarlet-Flame | Black-Earth, canyons | team, 8; A Inner Sphere, B Clan |
| BAS4 | Iron Siege | Dell, desert scrub | team, 8; squad A Inner Sphere |
| FAL1 | Hallowed Ground | Kurvasa, arena | free for all, 8 |
| FRE1 | Valor | Beta VII, urban | free for all, 8; Clan only |
| FRE2 | Sandbox | Mahone, rolling hills | free for all, 8 |
| FRE3 | Death-Dance | The Rock, cratered vacuum | free for all, 8 |
| FRE5 | Lost Hills | Belladonna, hills | free for all, 8 |
| FRE7 | Lowball | Solaris VII, arena | free for all, **4** |
| FRE8 | The Iron Skull | Solaris VII, arena | free for all, **4** |
| FREA | Rat Trap | Yamarovka, arena maze | free for all, 8 |
| FREB | Curious Gorge | Alshain, canyon | free for all, 8; Clan only |

Each limit file reads as a side (0 Clan, 1 Inner Sphere, 3 any), a player
limit and the mode word. That `lim1` and `lim2` are squads A and B is
*inferred*. Free-for-all maps carry eight start files and eight nav sets;
team maps carry two starts. At launch the shell writes one star file per
player (`en%02dstar.bwd` pattern, `0x100387D0`).

### Starts and star files

Read from the bytes of all thirteen maps (2026-10-31), not from the
shell's code:

- **A start file is a one-marker `BWD`.** `<id>st<g>1` (132 bytes) holds a
  `REV` of `1.22`, an empty `DTBL` and one 80-byte `NAVP` whose owning
  group (`+0x1E`) is `g`, with the start's position (`+0x08`..`+0x10`) and
  its `16.16` heading (`+0x14`: FRE2's `fre2st01` faces 0 at `(0, 14500,
  -50000)`, `fre2st11` 180 at `(0, 12000, 50000)`). On FRE2 its name
  (`+0x24`) is empty where a nav file's reads `Nav Alpha`; other maps name
  some starts (FRE7's and FRE8's `Start Point`, FREA's `Nav Kappa` to `Nav
  Nu`), and seven of FRE7's eight carry a kind (`+0x18`) of 1. The
  placement reads only the position and the heading.
- **Group `g`'s mission table binds it as objective zero** (each map's
  `MTBL` for group `g` names `<id>st<g>1`), so the ordinary group
  placement ([group-placement-and-formations.md](group-placement-and-formations.md),
  *Mission start places every group at a marker*) stands group `g` there.
  Nothing about a start is MercNet's own.
- **The scene includes `en<gg>star` for every group** (`-2`, by name):
  `en00star` to `en07star` on free-for-all maps, `en00star` and `en01star`
  on team maps, each group's `STAR` record hostile and flying `mad1form`.
  So a star file is a group's: on a team map a squad's star file holds the
  squad's Mechs (*inferred*: the shell's writer is not read).
- **A star file is a spawn-only `BWD`.** None ships for MercNet, but the
  random mission generator writes the same names, and its leftovers lie
  beside `MW2.PRJ` (`userstar.bwd`, `en01star.bwd` to `en05star.bwd`, 152
  bytes): a `REV` of `1.22`, an empty `DTBL` and one 100-byte `GPS` record
  per Mech ([bwd-actor-spawn.md](../formats/bwd-actor-spawn.md)). The
  player's (`userstar`) has role `0` (`+0x0E`, selecting its group as the
  player's), the anchor flag, zero serialized state, kind mask `6` and
  contact flags `0x0400`; the generator's enemies carry role `2`.

This project writes the star files a launch would
(`mercs_assets::mwm::star_files`, `MercNetMap::seat`): one per group a
pilot sits in, his record in it with role `0`, so every pilot is the player
of his own group, as each machine's local player is.

### How a map is loaded

Measured in both images (the shell at `0x1001BA9B` to `0x1001BB86`, the
simulation's command-line parser `0x10016200`):

- The shell starts the simulation with **`<id>scn1 [-N=…] -T=MISSIONS\<id>.mwm
  -B=netmech`**. The bare word is the root resource `LoadWorld`
  (`0x10073889`) opens; `-N` sets the network flag; `-T` names the tar.
  `-B=netmech` is stored and cleared before any use (`0x100615D9`): the
  `netmech` launch animation is chosen by the network flag alone.
- **The simulation reads the tar itself** (`0x100579C0`, `0x100657B6`,
  `0x1006567F`): its `ustar` headers into a list of up to 100 members
  (name, offset, size).
- **A `BWD` name is looked up in the archive first and the tar second**
  (`0x10013AC0`, `0x10061C9E`): the archive's name table, then a tar member
  `<name>.bwd` without regard to case (given the resource id `0xF000` plus
  its index). The root (id -1) is fatal when neither holds it. An include
  (id -2) that neither holds falls back to a loose `<name>.BWD` in the
  working directory, which is how the shell's star files arrive.
- **Never loaded**: `basewarN`, `fre4allN`, `falldown` and every map's
  `<id>map1`. No image names them and no include does; they are dead
  weight in the archives (in FRE7, `fre4all7` is an area of five objects
  and four lights rather than the include of the scene the other maps
  carry, and it is dead too).
- **Archive first matters once**: BAS1's own `br0npal1` differs from the
  archive's (its slots 12 to 15 name `PAL` 110 where the archive's name
  108), and the original flies the archive's. The project's census of the
  thirteen maps is in project notes,
  phase 1 notes.

## Players and Mechs

- **At most eight.** The limit parser rejects any other `MAXPLAYERS`
  (`0x100389D0`), and in-flight private chat addresses seven others. Modem
  and null-modem games take two.
- **A Mech** is a chassis and one of its standard variants, or a custom
  Mech built in the Instant Action Mechlab. Custom Mechs are sent to the
  other players before launch. The shell runs about thirty legality checks
  (`0x10033730` to `0x10033BD4`). A Clan logo allows only Clan Mechs, an
  Inner Sphere or mercenary logo only Inner Sphere Mechs (`0x1003CEE0`);
  Elementals are refused. The help text says MercNet offers no full Mech
  building, only chassis and variants plus the Instant Action Mechlab.
- **Here, Mechs alone** (ADR 0298, 2026-12-20): the multiplayer page, the server window, a server's `--mech` and its
  AI bots offer only configurations whose key the chassis table knows as a Mech's row (`mercs_server::a_player_may_fly`,
  which calls `mercs_campaign::catalog::a_players_mech`, the test a career's salvage asks too, ADR 0308), 48 of the
  55 the campaign's spawns fly; a joiner's ask for another is no ask. A campaign scene's own seats still fly what the
  scene casts (sig2scn1's Pegasus), which the original, hosting MercNet maps alone, never met.
- **Here, a design in the join** (protocol 30, 2026-12-17; the owner: "players
  can modify their mech in multiplayer and the mechlab is the way to do
  that"). The hello carries the Mechlab design file (its stock configuration,
  its hash, the lab's edits in order and the weapons' groups, at most 16 KiB).
  A server started with `--custom-designs` builds the stock configuration from
  its own archive, does every edit again under the lab's rules with the
  catalogue it holds, and applies the lab's tonnage gate on leaving; a design
  that fails is refused (`RefuseReason::Design`) with the lab's words, never
  seated. An accepted design is seated only in a free slot that flies its
  base (the match is assembled before anyone joins, so a seat's chassis is
  fixed); its Mech record, the one the server derived, goes to the joiner in
  his welcome and to every other client in the match (`ServerReliable::
  Design`), and each builds it into its copies. A server without the option
  (the default) refuses any design: "This server flies stock configurations
  only." Its LAN reply says which (`ServerInfo::custom_designs`); the master's
  listing does not. Since protocol 31 (ADR 0287) the seated design's record
  goes with what the design wears (`SlotDesign::livery`: its camouflage
  scheme, unit number and windscreen coating, held to what the game offers),
  and each client draws that pilot's remade Mech in it.
- **Here, a server may bar Clan Mechs and technology** (ADR 0296,
  2026-12-20; the owner: "to keep games fair"). Allowed by default, as every
  server before. Started with `--no-clan`, a server refuses at the join
  (`RefuseReason::Design`, a sentence beginning "This server bars Clan Mechs
  and technology") a stock Mech whose chassis's technology base is the
  Clan's (the chassis table's `+0x20`, 0) or that mounts a Clan weapon or
  ammunition (the weapons table's `+0x3C`, 0), and a design whose derived
  Mech does either; it will not start with such a Mech in a pilot slot or
  an AI bot's seat. The logo rule above is not brought back: the switch
  bars the Clan's side for everyone. Its LAN reply carries it in a byte
  after the custom designs' one (`ServerInfo::no_clan`; a reply without it
  reads as allowed); the master's listing does not.
- **Thirty-nine squad logos**: six Clans and thirty-three Inner Sphere
  houses and mercenary units (`0x10030CB0` to `0x10030FC8`).
- **Death**: with regeneration, Spacebar brings the warrior back. Without
  it, the warrior watches: Spacebar cycles through the others' callsigns
  and Ctrl with the arrow keys moves the camera.

## Communication

- **Before launch**: a lounge everyone enters, and a ready room per hosted
  game. Every setup screen has a chat box; team games add all and squad
  channels. Commands: help, password, ping a callsign, and kick (host
  only) (`0x100308AC` to `0x10030A10`).
- **In flight**: Ctrl+F1 or B opens a message box (the key single player
  uses for the lance menu). Enter sends to all, Ctrl+F to the squad,
  Ctrl+E to the enemy; Ctrl+F2 to F8 address one warrior each. The
  message shows in the HUD's communication overlay
  ([hud.md](hud.md), element 20). No canned messages were found.
- **After the mission**, chat continues on the results screen.

## Session flow

1. Enter a callsign and choose a transport.
2. The game list: the lounge and every ready room with its player count.
   Host (which needed the original CD), or join (with the password if
   set).
3. The host sets up the mission and options; joiners see them.
4. Squads, Mech selection, the mission summary.
5. Launch: every warrior presses Launch and picks a cockpit resolution.
   Launch is blocked while the host changes settings, a Mech has become
   invalid, or one squad is empty (`0x100323D8`).
6. The shell writes its configuration files and the per-player star files,
   freezes the network session, and starts the simulation on the map's
   scene with the network flag (`-N`) and the map's tar (`-T`); see *How a
   map is loaded*.
7. The results screen: each callsign's score, the kills between each pair
   of warriors, and who completed the mission.

**No joining after launch** was found: the session is frozen at launch.

## Transport and synchronisation

- **Transports**: IPX, modem, null-modem serial and TCP/IP. Internet play
  read a hand-edited list of server addresses and showed ping, loss and
  player counts. Minimum links: 14.4k modem, 28.8k internet. A hook for
  the DWANGO matchmaking service exists but its DLL is not shipped.
  Titanium plays only against Titanium.
- **The model is state broadcast, not lockstep, and each machine is the
  authority for its own Mech** (measured: *The network flag*, below). The
  simulation imports four ANet calls only: send, receive, player count
  and player enumeration. `0x10020ED3` packs the local Mech's position,
  orientation, pose and status into a 141-byte packet and broadcasts it,
  unreliably, every 36 clock units (`[0x100901F8]`; about five times a
  second if the unit is the 182 Hz tick, *inferred*). The receive loop
  `0x10020760` dispatches on two-letter tags, ten of them (*Packets*).
- **The clock behind the 36 and 910 units** (measured, 2026-11-02): the
  receive loop `0x10020760` reads timer channel `[0x1008F528]` into
  `[0x100A6640]` at its entry (`0x100207C7`). The channel lives in counter
  domain B (`[0x100A0B18]`, allocated with flag `0x100` at `0x10015EA4`),
  whose one writer is the Miles timer callback `0x10069E94`, installed at
  `0x10015E76` with divisor `0x199C` (about 5,494 µs, 182 Hz), adding one
  a call. Every call of the inhibit setter `0x1006A014` passes `0x80`,
  which inhibits domain A only, so this clock never pauses. **So 910
  units are 910 ticks of 182 Hz, five seconds, and 36 are 0.198 s**, five
  broadcasts a second. It is not the mission clock `[0x100A663C]` (which a
  machine not the clock master takes from the master's `DA` packets,
  `+0x55`, `0x10021376`).
- **A silent player** (all of it inside the receive loop `0x10020760`):
  any packet from a known slot sets that slot's last-heard time
  (`[0x10250E80 + slot*4]`, `0x1002095E`), whatever its tag. On the
  broadcast beat (when now passes the next send, then set to now + 36,
  `0x10020D4E`), with the start bit set and the actor's `+0x10` at 1
  (*inferred*: in play), a slot not heard for more than 910 ticks gets
  `0x800` and `0x4000` in its actor's `+0x14` flags (`0x10020D25`), and
  its model tree is taken off the drawn lists (`0x1005AB7F`,
  `0x1005AC25`: `0x1000 | 0x800` on each node's draw record): the Mech
  vanishes from the world, the radar's loop rejects it (`0x1004FF76`) and
  the sensor check rejects `0x800`, so it cannot be targeted. **Only a
  `DA` packet (the Mech's state) clears it** (`0x100209A9` to
  `0x100209E5`: the tree relinked, `0x4800` cleared), not any packet. The
  Mech is held at its last state meanwhile, not extrapolated (*inferred*:
  the `DA` handler `0x10021376` writes position and orientation directly
  and no motion between packets was found; not every writer swept). The
  silence arm also asks the clock-master election to pass over the slot,
  but hands it the slot index where it compares ANet ids (`0x10020D36`
  into `0x10022A33`; *inferred* a slip: the silent player is probably not
  passed over). The `0x4000` bit recorded as the "multiplayer slot bit" in
  [sensor-contacts-and-target-lock.md](sensor-contacts-and-target-lock.md)
  is this.
- **A player who leaves**, by either of two triggers: ANet's delete-player
  message (sender 0, first bytes `d2`, `0x1002081D` to `0x1002083B`;
  that it is ANet's delete-player is *inferred* from ANet's naming), whose
  player id is mapped to a slot (`0x10020326`) and the slot's id
  overwritten with `0xFA01` so his later packets are dropped, and three
  per-slot latches set (`[0x10250EE0]` ready, so a leaver cannot hold up
  the master's `GO`; `[0x10250F00]` departed; `[0x10250F40]` death
  announced); or his own `SS` packet, two bytes, from a known slot
  (`0x10020B2D` to `0x10020B47`), which sets the departed latch only.
  Either way **his Mech is destroyed through the ordinary death routine
  `0x10035EF6` with killer -2** (`0x100208AB`, `0x10020B67`), which marks
  the actor dead (`+0x14 |= 6`, state 4) and which the kill matrix skips
  (-2 is outside 0 to 7), **unless the mission's ending latch
  `[0x100A70B0]` is set** (`0x10020899`, `0x10020B55`; the latch of
  `0x10042414`, the player's group resolved). The players are listed again
  (`0x10022A33`, through `0x10022908`, which refreshes callsigns and elects
  as clock master the lowest ANet id neither excluded nor departed); with
  one player left the network loop shuts off (`[0x100A6C84] = 2`). **The
  HUD says `'%s' exited the game.`**, the name being the ANet player name
  at the actor's `+0x110`, posted with `0x10042D4E` at font 1 for `0x712`
  ticks (1,810, about 9.9 s) at priority `0x50`; the text is the DLL's
  own (two copies, `0x10090208` and `0x10090240`), not a string resource.
  The loop reads no more packets that pass.

## The simulation in a network game

### The network flag `[0x100A6C3C]`

**A player count, not a boolean** (measured). It has 101 relocated
references: 96 reads and 5 writes. The command line's `-N` sets it to 1
(`0x1001640E`); start-up replaces it with the session block's count
(`0x10046982`); it becomes the session's player count when the session goes
live (`0x1002282D`); and start-up adds one and takes it away again around
the launch animation (`0x10046AC5`, `0x10046B1D`), so a session of one
counts as two there. Two readers test it for more than one rather than for
nonzero: the receive loop (`0x100207AB`) and start-up (`0x10046A68`).

What the 96 reads change in a network game, by class (measured unless
marked):

- **Each machine is the authority for its own Mech**, about twenty readers.
  Damage is applied only to the local Mech (`0x10037BF7`); heat runs only
  for it (`0x10035ACD`); section loss and death are decided only for it
  (`0x100369D8`, `0x10036A70`, `0x1003715C`, `0x1003751D`, `0x10037674`);
  only it spends ammunition (`0x1006C669`); only it reads the throttle,
  steering and the pilot's latches (`0x1003A568`, `0x1003B1D2`,
  `0x1003B284`); only its jump jets integrate (`0x10039997`,
  `0x10039FD6`). A collision with another actor sends a `CO` packet
  (`0x100393F4`), and a remote fire packet fires a slot even in state -1
  (`0x1006D459`, from the weapon tag's handler `0x10021E47`).
- **Input and chat**, about twenty-four. Every key action but EXIT_SIM,
  MAIN_MENU and USER_MENU is dropped until the start bit (`[0x100AEAA0] &
  3`, `0x100267DF`); controls are polled only after it (`0x1002C51C`). The
  twelve STARMATE lance orders and both AEROTECHSTRIKE actions do nothing
  (`0x10026F1F` to `0x10026FFF`); STARMATE_MENU addresses a message to all
  and STARMATE_ONE..SEVEN_MENU to player slots 1 to 7 (`0x1002702B` to
  `0x10027197`). The cheat parser is off (`0x100265A6`).
- **The radar**, seven: it runs only with record byte `+9` set
  (`0x10016F32` to `0x10017B6A`; *Where the options go*).
- **Start-up and the session**, about eighteen. No CD check
  (`0x100467CA`); `MW2NET.CFG` in place of `mw2dif.cfg` (`0x10046987`);
  a waiting state at start (`0x10046DEA`) and, after 181 ticks, "Waiting
  for remote players" (`0x1004728B`); **no pause: the simulation steps
  with the menu open** (`0x10047303`); the CD music is never paused
  (`0x1000F564`, `0x1000F7E4`, `0x1000F94E`); the `netmech` launch
  animation and its palette (`0x10061603`, `0x10061652`); no ×8 or ¼
  clock toggle (`0x1001602E`); the receive loop runs, and sends `SS`
  once when the quit flag is set (`0x100207AB`, `0x10022886`; see
  *Packets*); no `MEK` rewrite at teardown
  (`0x100598CE`).
- **Objectives and the mission's end**, eleven. The proximity predicate
  takes a network twin that needs no group leader (`0x10040CA3`,
  `0x10041960`, `0x10041A0F`); a dead group leader does not fail the group
  (`0x100420CA`); a respawn resets the group's objectives (`0x1005200A`);
  the local group's success sends `SU` once, unless one was received first
  (`0x10041305`; *The score*).
- **Regeneration**: a rebuilt Mech keeps its weapon record's `+0xC`
  (`0x1003086E`, `0x10030985`; a fire group, *inferred*) and skips the
  weapon-group reset (`0x1003BD55`).
- **The AI and single-player messages**: no leader re-election
  (`0x100363EB`) and no "lancemate lost" message (`0x100364BD`).
- **The options**: gravity, temperature and the time of day (`0x10070F20`,
  `0x10070F95`, `0x1007123C`), `+0xA` (`0x1004110C`, `0x10068478`), the
  loader (`0x10024D68`).
- **The score**: the kill matrix (`0x10036083`), the HUD's kills line
  (`0x10069557`) and the score list (`0x10027357`); *The score*, below.
- **Not read**: a contact on top of an actor (normal y above 0.866) takes
  another path (`0x10039217`); a construction filter's gains, 0.2 against
  0.6 (`0x10038157`); `mw2snd.cfg`'s word `+0x20` forced to 1
  (`0x10024E98`); two sound calls around the launch animation
  (`0x100618F8`, `0x100619B2`); a damage category `0xB0` exception
  (`0x100353B5`, see [collision-damage.md](collision-damage.md)).

### Who is friend and who is enemy

- **`0x100739F9`**, called once at mission start (`0x10046CB7`), sets the
  local player's group (`[0x10090698]`) to 0, friendly, in the hostility
  table (`0x1024F5D4`, stride `0x3C`) and every other group to 1, hostile
  (`0x10073A20` to `0x10073A4C`). Its loop is bounded by the **actor**
  count, not the group count, and the same pass tallies a start-of-mission
  census of friends, neutrals and enemies (`0x101FD718` to `0x101FD722`),
  so that census can read a group before it is rewritten.
- **Every map authors every group hostile** (1) in its `STAR` chunk
  (`0x10070145`), measured over all thirteen `.MWM` files. So the rewrite's
  real work is making the player's own group friendly, and no group is ever
  neutral in a network game.
- **The player's group is their star file's** `+0xC` (the record with
  `+0xE` of 0, read at `0x100732E9`). Team maps carry two groups, two
  mission tables, two star includes and two starts; free-for-all maps
  eight of each. So **a squad is a group** (*inferred*, strongly): in a
  team game a squadmate is friendly and every other Mech an enemy; in free
  for all every other player is an enemy. The shell's star-file writer,
  which would measure it, is not read.
- **The AI's player force** widens to allegiance zero
  ([ai-targeting-and-navigation.md](ai-targeting-and-navigation.md),
  selector `0x4200`; `classic_is_player_force_candidate` in `ai.rs`).

### The radar in a team game

Measured at `0x1004FF5A`: every actor but the local one is drawn when its
`+0x14` flags carry `0x1400`, carry none of `0x800`, `0x4000` or `0x16`, and
it stands inside the radar's circle (`0x1004FE80`, the descriptor's
`+0x80`). **There is no sensing, line-of-sight or ECM test, and the radar
does not read the network flag**: an enemy inside the circle always shows,
and a player gone silent (`0x800 | 0x4000`, *Transport and
synchronisation*) drops off it. The icon is the actor's group's hostility
(`0x1002A7C1`): 0 draws the friendly icon `RGPF`, 1 the enemy's `RGPE`, 2
the neutral's `RGPN`, and the current target the `RTGT` variants. Nav
points are drawn only where their group is the player's (`0x100504B4`), so
on a team map each squad probably sees its own (*inferred*: the team maps
carry two nav files). That a remote Mech carries the contact bits is
*inferred* from the leftover star files under `RMG`, whose `+0x22` is
`0x0400`.

So under Classic: **a squadmate shows friendly, every other Mech in range
shows enemy, with no sensor test**; with the radar option off there is no
radar at all.

## The score

Measured in the simulation unless marked **shell**:

- **A kill matrix**, 8 by 8 sixteen-bit counts at `0x101FD732`, killer by
  victim. Only the victim's own machine adds to it, when its own Mech dies
  in a network game to a killer 0 to 7 (`0x10035FAB`, in the destruction
  routine `0x10035EF6`); a suicide counts on the diagonal; a player who
  leaves (attacker -2) or a death with no attacker counts nothing. The
  victim then sends its column as an 18-byte `KI` packet, the tag and eight
  words (`0x10021EF2`), and each receiver stores the column
  (`0x100220C1`) and recomputes the scores.
- **A player's score** (eight words at `0x10250E60`, `0x10021F74`) is **one
  for each kill of a Mech in another group, less one for each kill in their
  own group**, team kills and suicides alike (groups are actor `+8`). A
  change to the local score goes to ANet as a score report (`_dax8` with
  `0x1104`; that it is ANet's score report is *inferred* from its
  arguments). An in-flight list shows each name and score (`0x10068E3F`),
  on DISPLAY_OBJECTIVES' second press (`0x10027357`).
- **The HUD's "Kills" line** (`[0x100AD338]`, its format at
  `0x100A0874`, network games only, `0x10069512`) is the killer's own count: +1 for a victim hostile to the
  local player, -1 for one in their own group, kept in `0x10035EF6`. A
  remote Mech reaches that routine from the state packet's handler
  (`0x100219E4`) with the attacker it carries at `+0x13C`.
- **The leader**: in free for all (`+0xA` clear), `0x100410DC` names the
  player with the best score into `[0x101FD7B2]`, -2 on a tie
  (`0x10041121`).
- **The mission's end** (corrected 2026-11-03, ADR 0142): the end latch
  `[0x100A70B0]` has one setter, `0x10042414`, on the pass where the local
  player's group's star is terminal (success 2, failure 3 or time 4) and
  the voice queue is idle. On the local group's **success** alone in a
  network game (`0x1004127F`, once, behind `[0x100AD39C]`) the local index
  goes into `[0x101FD7B2]` and `SU` is sent (`0x1002264E`): the bare two
  bytes, broadcast, the sender known by its ANet source, **unless an `SU`
  has been received first** (`[0x100A6C58]` guards both directions). A
  receiver (`0x1002268E`, from the receive loop at `0x10020B20`) posts
  `'%s' successful.` with the sender's name on the message bar (the
  network lines' priority `0x50`, `0x712` ticks, as `'%s' exited the
  game.`) and stores the sender's index. **A received `SU` ends nobody's
  mission**: each machine ends on its own group's star, so on a team map
  the losing squad ends when its own star fails (the maps' control records
  fail it). The winner `[0x101FD7B2]` is read by nothing in flight (its
  writers: the reset, the free-for-all leader `0x10041275`, a success and a
  received `SU`); it leaves through the stats block. At shutdown `0x1001323D` writes a 214-byte stats block
  (`0x101FD6E0`) to **`MW2CAR.CFG`**: the player count at `+0x50`, the
  matrix at `+0x52`, the winner at `+0xD2`. **shell**: the results screen
  reads those bytes back (`0x1001B1E0`) for its "killed … times" lines and
  the winner's line. How the shell computes its own score line is not
  read.

## Packets (for interest)

The tag table at `0x100902C0` names `KI` (a victim's kill column), `CO` (a
collision), `LA`, `GO`, `SN`, `SU` (a success) and `SS`, **the leaving
notice** (corrected 2026-11-02; it was read as sent once at start):
`0x10022883` sends it once, reliably, at the top of the receive loop when
the quit flag `[0x100AEA38]` is set (`0x10020778`; the flag EXIT_SIM,
CTRL-Q and the modem-loss path `0x10043579` set) and at the network's
teardown `0x10020DF1` (from shutdown `0x100475F9` and `0x10062156`), and
turns the local network loop off; its receiver destroys the sender's Mech
(*Transport and synchronisation*). The rest of the ten the receive loop dispatches, and
what `LA`, `GO` and `SN` carry, are not read. Nothing in the project copies
the protocol.

## Not determined

- the shell's star-file writer, and so each player's group byte (`+0xC`)
  in team and free-for-all games, which would measure *a squad is a group*;
- the temperature list's order (the shell's default, 1, maps to -50, which
  is odd for a default) and the item counts of the shell's time and
  temperature lists, whose labels are images;
- `0x10013254`, which `0x1001280E` calls when heat tracking is on;
- how the shell computes the results screen's score line;
- whether only free-for-all maps author the kind-2 objective `+0xA`
  relabels;
- the reads listed as *not read* above, and `[0x1025F164]`, which the radar
  clears with `+9` off and nothing reads by address;
- the packet tags beyond the Mech state, the kills and the success
  (interest only).
