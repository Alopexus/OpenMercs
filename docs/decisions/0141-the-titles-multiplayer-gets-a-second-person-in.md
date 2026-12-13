# ADR 0141: The title's MULTIPLAYER gets a second person in: the LAN's games, a direct connect, a callsign and a Mech

- Status: **Accepted**, 2026-11-03, built by the fleet's `net-shell` lane
  (round three) as the first piece of the multiplayer gaps' group 7, *the
  shell and the lobby*. No `RULE` version: nothing here reaches the
  simulation. **Protocol 19**: the hello carries the Mech the pilot asks
  for (`ClientHello::mech`); server, bots and client fly from one build.
  19 on its branch; merged after ADR 0142's 19 as **protocol 20** (the
  round's candidate; `PROTOCOL_VERSION`'s doc comment keeps the steps).
  **Amended 2026-11-04** (the fleet's `net-join` lane, round four, after
  the owner's flight of 6592c5df): a found game is joined at an address it
  plays at, and the page takes a password. **Protocol 22** on its branch
  (discovery's reply says where the game plays; discovery's own format
  version 2). See *Round four* at the end.
  **Extended 2026-11-05** by [ADR 0158](0158-the-multiplayer-page-lists-the-internets-games.md)
  (the fleet's `net-browser` lane, round seven): the page's games list is
  one of four under a switch (this network, the internet's from the
  master server, favourites, recent servers), every row with a star.
- Related: [ADR 0114](0114-the-windowed-client-joins-a-match.md) (the
  windowed client's join, which this page takes, and its *Joining and
  leaving* sections, whose refusals the page tells),
  [ADR 0112](0112-the-network-layer.md) (LAN discovery, the server's
  book of certificates), [ADR 0133](0133-sixteen-pilots-under-both-presets.md)
  (the seats a map's match is assembled with),
  project notes
  items 10 and 12 and section 6, group 7;
  [docs/behavior/netmech.md](../behavior/netmech.md), *Session flow*.

## Context

The title's MULTIPLAYER button played its press and did nothing; a net
game started only from the command line (`--connect <host[:port]>` or
`--find`), so a friend had to be handed a shortcut with the right flags.
Each player's Mech was the host's `--mech` list in join order, and the
wire's `ChooseMech` was ignored (item 10).

The original's NetMech shell (`netshell.dll`) began with a callsign and a
transport, then the game list with each game's player count; the Mech was
chosen later, in the ready room with the squads, and launch froze the
session (`netmech.md`, *Session flow*). OpenMercs' server assembles its
match before anyone joins and lets players join a running match (ADR
0114), so the ready room is a later piece and the Mech has to be chosen
before the hello.

## Decision

1. **MULTIPLAYER opens a page beside the title**, the menu pages' look
   (`menu_pages`, the owner's title pages of 2026-09-24), with the column's button held
   lit: the **callsign** (empty: `net_play`'s default, `Pilot` and four hex
   digits of the identity key's hash, the gaps' item 7), the **Mech** asked
   for between arrows (the server's choice first, then every Mech the
   archive's own spawns fly, lightest first: what a server's `--mech`
   takes), the **games on this network** that LAN discovery finds (name,
   map, pilots of slots, rules, address and ping; a game on another
   protocol or build says it will refuse this one), and a **direct
   connect** by address. A game picked and an address typed give way to
   each other; JOIN goes to the one left, and the footer says where, as
   whom and in what.
2. **Joining takes the command line's path.** JOIN writes the arguments
   `--connect` takes (`--connect <address>`, a found game's `--fingerprint`,
   `--name`, `--mech`, and `--net-shell`) and the shell's loop leaves for
   `net_play::play`, which runs `net_play`'s own `run_inner` on the
   shell's event loop and in its window. A direct connect pins the
   certificate on first use as before. When the match ends or is left
   (*Abort mission*, offered since there is a shell behind it), the window
   comes back to the page; *Quit* closes the game.
3. **Refusals and lost connections are told on the page**: the same
   notice the command line shows in a window of its own (`net_notice`,
   group 3a), title and lines, in a box under the direct connect. From the
   page a taken name's advice is "Choose another callsign" instead of the
   `--name` flag.
4. **His Mech reaches the server in the hello** (the gaps' item 10's
   stopgap). The match is assembled before anyone joins, so the choice is
   among the seats: the server seats him in the first free slot that flies
   his configuration, else one that flies his chassis, else the first
   free slot as before (`host::mech_slot`); a slot kept for a leaver's
   identity is still his. The server prints either case
   (`server: Hanson asked for tbr00std: slot 1 flies it` / `...: no free
   slot flies it; slot 0, cat00std`) and keeps it in its report
   (`HostReport::seated_mechs`). The client compares the Mech it built for
   its slot with the one it asked for, and when they differ the match's
   first bar line says so: `No free seat flies the Timber Wolf (tbr00std):
   the server seated you in its Catapult (cat00std).` `--mech
   <configuration>` with `--connect`
   or `--find` asks the same from the command line, and `mercs-bot --mech`
   from a bot.
5. **What a server offers** is what it assembled: on a MercNet map seat
   `p` flies the `p`th of `--mech`'s list (looping), on a scene slot 0
   flies `--mech` and the others the scene's Mechs. The server prints the
   list at its start (`mercs-server: a joiner may ask for ...`). A host who
   wants players to choose gives `--mech` several Mechs.

### Discovery and the firewall

The page's browser is made when the page opens and dropped when it
closes: nothing is sent while nobody is looking. Its socket is bound to
the wildcard (it must hear replies from the LAN), which on Windows raises
the firewall's prompt the first time; at a desk, answer it (Allow on
Private). `MERCS_NET_FIND_AT=<address:port>[,...]` asks those addresses
alone in place of the broadcast (a VPN, or a server the broadcast does not
reach), and a browser whose targets are all loopback binds the loopback:
the self-tests' way on a desk where a prompt would go unanswered. `--find`
reads the same lever.

## Consequences

- A friend joins from the title: no shortcut, no flags. The host still
  starts `mercs-server` by hand (no listen server in the client yet).
- The wire changed (protocol 19): an older client or server refuses the
  other with the protocol's notice.
- The choice is real only where the host offered it: with the default
  `--mech cat00std` on a map, every seat flies a Catapult and the player
  is told so. The lobby (below) replaces this with a choice before launch.
- While the client connects and builds the match the window is not
  pumped (a few seconds, as a campaign launch; up to 10 s on an address
  nobody answers). The next piece connects on a thread.

## What the next piece needs (group 7, the lobby)

- **A lobby on the wire**: the server's `LobbyRequest` (`ChooseMech`,
  `SetReady`) and a lobby message listing seats, names, Mechs and ready
  states; the server holding the match unassembled until launch (or
  re-seating a seat's Mech before the first tick), so a Mech can be chosen
  freely within the host's legality (weight limit, Clan or Inner Sphere by
  logo, no Elementals, `netmech.md`) instead of among pre-assembled seats.
- **The connection kept across the page**: `net_play::run_inner` split at
  the welcome, the connect and hello on a thread while the page draws, and
  the `NetClient` handed to the match on launch; the page's JOIN becomes
  "enter the lobby".
- **Discovery's reply** has no room for a Mech list (it must fit
  `QUERY_BYTES`, 200): the lobby carries it.
- Teams and squads, ready and launch, chat with MercNet's four scopes,
  the results screen and the way back to the lobby; the listen server
  inside the client (which binds a LAN address: the firewall's prompt at
  the host's desk).
- *Abort mission* in a net game should read "Leave the match"; the
  certificate-changed notice still names `--net-forget-certificate`, and
  the page has no button for it.

## As built (2026-11-03)

- **The page**: `mercs-client/src/net_shell.rs` (its state: the
  browser, the list, the picked game, the address, callsign and Mech, the
  last refusal; JOIN's arguments; `multiplayer.txt` in the settings
  directory remembers the callsign, address and Mech) and `net_page.rs`
  (drawn with `menu_pages`' controls, three of which became `pub(super)`;
  the Mech row is the resolution row's arrows over a list). The title's
  `main_menu` holds the column's MULTIPLAYER lit while the page is open,
  over the title alone; any other button closes it. The menu pages'
  fields now draw their hint in the muted ink.
- **The join**: `net_play::play` runs `run_inner` with the shell's event
  loop and window and hands the window back; `campaign::run` takes the
  page's join before the shell's effects and goes back to the page after.
  The command line's `run` behaves as before.
- **The main thread's stack**: the first join from the page overflowed
  the release client's 1 MiB main stack while the match built (the shell's
  frames sit under the net game's). `mercs-client/build.rs` now reserves
  16 MiB for the client's main thread on MSVC (`/STACK:16777216`): a
  reserve, committed only as reached. It also ends the debug build's
  overflow that sessions worked round with `editbin` on private copies.
- **The Mech**: `ClientHello::mech` (protocol 19), `HostConfig::slot_mechs`
  filled by `world_view::slot_mechs` (pilot 0's from the report's player
  configuration: the launch puts `--mech`'s Mech there and leaves the
  actor's authored entry, which the archive test caught offering
  bet1scn1's slot 0 as its authored Timber Wolf), `host::mech_slot`,
  `host::same_mech`, `HostReport::seated_mechs`; the client's `mech_note`
  names both Mechs by their chassis (`designations::chassis_name`).
- **The Mech list**: `spawnable_mechs` sorted by tonnage, one row a
  configuration, named by its chassis from the designations table (55 on
  the 16-bit archive, listed in 0.06 s).

### Seen working

All on this PC, bound to `127.0.0.1` only; the stills are under
`<lane-scratch>\net-shell\`:

- `--selftest-net-shell` (no window; `stills\net-shell-empty.png`,
  `net-shell-found.png`, `net-shell-connect.png`,
  `net-shell-refusal.png`): nothing found against a loopback port nobody
  answers; a discovery responder on the loopback found by the page's own
  browser in 20 ms; an address typed giving the picked game way; a refusal
  at the page's top.
- **A join from the page into a match** (`live-join\`): `mercs-server
  --map FRE2 --mech cat00std,tbr00std --pilots 2` on the loopback with
  discovery on `127.0.0.1:47199`; the shell started with no arguments,
  `MERCS_NET_FIND_AT=127.0.0.1:47199` and the self-test's
  `MERCS_NET_SHELL_AUTO=found`. The page found the server and joined
  asking for `tbr00std`. The server: `Hanson asked for tbr00std: slot 1
  flies it`; the client: `welcomed to FRE2 as slot 1`, `the presentation's
  pilot 0 is slot 1's (timbrwlf)`; the cockpit's card reads TIMBER WOLF
  PRIME (`frames\window-800.png`); the prediction agreed 553 of 553 over
  20 s. After `--net-seconds 25` the window came back to the page
  (`page-back.png`, captured from the screen).
- **The server's choice, said** (`live-other\`): the same with `--mech
  cat00std` alone. The server: `no free slot flies it; slot 0, cat00std`;
  the bar's first line: `No free seat flies the tbr00std: the server
  seated you in its cat00std.` (`frames\window-200.png`). Rerun at
  94e9c5a4 with the chassis named (`live-other2\`): `No free seat flies the
  Timber Wolf (tbr00std): the server seated you in its Catapult
  (cat00std).`, on the bar at tick 669, and back to the page after.
- **A refusal on the page** (`live-refusal\page-back.png`): FRE2 with one
  pilot slot and no watchers, a bot seated first; the page's join was
  refused (`The server is full.`) and the page said so. An earlier run met
  a real build mismatch (a server built before the commit) and told it the
  same way.
- `mech_choice` (archive, release): three bots on bet1scn1's three slots
  (`cat00std`, `cmd00std`, `crb00std`). Asking for `crb00std` seats slot
  2; asking for a Mech no slot flies seats the first free slot (0); asking
  for none seats the next (1).

### For the owner's flight

- **LAN discovery from the page was not exercised on this PC**: its
  browser binds the wildcard to hear the LAN, which raises the firewall's
  prompt on an empty desk. Open MULTIPLAYER at the desk once and answer
  the prompt (Allow, Private). Then start a server on the R2 with `--bind
  0.0.0.0` and see it listed; join it from the page, then by its address
  typed.
- Pick a Mech the R2's `--mech` list offers and one it does not; read the
  first bar line in the second case.
- Leave the match with *Abort mission* and see the page again; try *Quit*.

## Round four: the LAN list joins where the game plays, and a password (2026-11-04)

**The owner's findings** (flight of 6592c5df,
`FLIGHT_CHECKLIST_3.md`): a server on the R2 started with `--bind
0.0.0.0` was listed on the page, and joining it from the list failed:
"Connecting to [fe80::1%20]:47100: timed out." Typing
`192.168.7.32` joined. And a server started with `--password` could not
be joined from the page at all: it had no password field.

**Why the list joined a link-local address.** The page joined where the
reply came from, preferring an IPv4 reply when one came. None came: this
PC has Hyper-V's adapters (`vEthernet (Default Switch)`, `vEthernet (WSL)`)
whose on-link routes to `255.255.255.255` (metric 271) outrank the
Ethernet's (276), so the IPv4 broadcast leaves by a virtual switch and
never reaches the LAN (`route print -4`). The IPv6 group's query left by
the Ethernet (`ff00::/8` on interface 20), the R2 answered it from its
link-local address, and the page joined that address, where a game bound
to `0.0.0.0` does not listen (IPv4 alone).

**Decision.** Discovery's reply says **where the game plays**
(`discovery::ServerInfo::game_families`: IPv4, IPv6, or unsaid;
`game_ips`: up to four addresses, never a link-local IPv6 one, whose zone
is the asker's). The host fills them from its game socket's address
(`ServerInfo::bound_at`); a game bound to one address names it, and one
bound to every address names, per reply, the machine's address on its
route back to the asker (when the asker came by that family) and on its
default route (`reachable_ips`; `route_source` connects a UDP socket to
the target, which sends nothing and names the source its route picks;
IPv4 broadcast's route when there is no default). A client joins at
**`LanServer::join_addresses`**: the IPv4 addresses that answered (when
the game plays on IPv4), then the addresses named, then the IPv6 ones that
answered (only when the game plays on IPv6, a link-local one with its
zone); the address that answered when nothing else is left. The page's
JOIN connects to the first and passes the rest as `--connect-also
<address>[,...]`, which `net_play::connect_first` tries in order when one
does not answer (a pinned certificate refused stops it at once); the
notice when none answers names each address tried. The client's `--find`
and `mercs-bot --find` take the first too. `DISCOVERY_VERSION` 2 (queries
padded to 256 bytes, so no reply outgrows one) and `PROTOCOL_VERSION` 22:
an older client lists no newer server, and is refused by one at its hello.

The notice says "reachable through **their** firewall" (the owner's
words, for "his").

Not done: this PC's own IPv4 broadcast still leaves by the virtual
switch, so a server reachable only over IPv4 (a LAN without IPv6) is still
not listed from here. Sending the broadcast from a socket bound to each
LAN address would reach it, but needs the machine's interface list (no
dependency gives it) and a socket bound to a LAN address, which raises the
firewall's prompt on this desk; a direct connect by address, or
`MERCS_NET_FIND_AT`, reaches such a server.

**The password.** The page has a **Password** field under the direct
connect (drawn as dots: `menu_pages::secret_field`; empty, none). Its
text goes with a join to a found game or an address typed as
`--net-password` does on the command line; it is kept while the client
runs and never written to `multiplayer.txt`, and the console's join line
hides it (`--net-password (hidden)`). A refusal for it comes back on the
page as before, its advice now "Type the host's password in the page's
Password field."

### Seen working (round four)

- `mercs-net` tests: `a_reply_names_the_addresses_the_game_plays_at`
  (the routes faked: the R2's case, an asker on another network, no default
  route, a game bound to one address, IPv6, and `route_source` on the
  loopback), `a_game_is_joined_at_an_address_it_plays_at` (the owner's
  reply, `fe80::1%20` alone with `192.168.7.32` named:
  joined at `192.168.7.32:47100`), `an_ipv6_reply_for_an_ipv4_game_names_its_ipv4_address`
  (a responder and a browser on the loopback, asked over IPv6 only), and
  the round trip at the reply's largest.
- The client's tests: the page's join of the owner's found game
  (`--connect 192.168.7.32:47100`, the rest as `--connect-also`), a
  password riding the join and hidden in the console's line, the refusal's
  advice, and `connect_first` against a silent loopback port, then a
  server's (the second joined), and a pinned certificate refused.
- **On the R2** (`--bind 0.0.0.0 --password mercs`, FRE2, its one
  Ethernet adapter), from the R2 itself: `netprobe find --family 6` (the
  IPv6 group alone, as this PC hears it) listed the game at
  `[fe80::1%10]:47100`, "plays on families 1 at
  [192.168.7.32]; joins at [192.168.7.32:47100]"; asked both ways, the
  same join address. `mercs-bot --find` without a password was refused
  ("none given"); with `--password mercs` it was seated and flew 5 s.
- Not run here: the page's LAN listing from this PC (its browser binds the
  wildcard, which raises the firewall's prompt on this desk). **For the
  owner's flight:** start the R2's server with `--bind 0.0.0.0` (and
  `--password mercs`), open MULTIPLAYER here, see it listed at
  `192.168.7.32:47100` (the row's address), join it from the list with
  the password typed, and once with none: the page says the password is
  missing and to type it in the field.
