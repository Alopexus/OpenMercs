# ADR 0291: A host listens on every interface by default

- Status: **built, unflown** (2026-12-20). Part 1, the dedicated server and its window: built. Part 2, the co-op
  host: built. No `RULE`, no protocol change (30), no save, design-file or recording
  change: where a game listens is the host's, and nothing a client is sent changes.

## Context

The owner: "Multiplayer servers should default to 0.0.0.0 not 127.0.0.1 (testing players are not setting their
network interface and then not understanding why it doesn't work)." And of co-op: "Co-op hosting currently defaults
to using 127.0.0.1, but needs to either let the user select for from their list of network interfaces or broadcast
on all interfaces by default (0.0.0.0)."

The dedicated server (`mercs-server`) and its window (`mercs-client --server-window`) both start a match through
`mercs_server::launch` (ADR 0159), which read `--bind` with `127.0.0.1` as its default. That default dates from the
first network rounds, when the servers ran on the owner's PC unattended: a program that listens beyond the loopback
there raises Windows' firewall prompt, nobody answers it, and Windows adds a Block rule for that program (the
2026-10-31 rounds; ADR 0141 asks the owner to answer the prompt at the desk). A server for the LAN was always started with `--bind 0.0.0.0` by
hand. Testers start one with no setting touched, and nobody can join it.

## Decision, part 1: the dedicated server and its window

1. **The default is every IPv4 address**, `0.0.0.0` (`mercs_server::addresses::DEFAULT_BIND`), read in one place,
   `launch::bind_ip`. `--bind` still chooses: `127.0.0.1` keeps a server to this machine, `::` listens on IPv6 (and,
   where the system allows, IPv4 too, ADR 0143), an adapter's address on that adapter alone. The usage line says the
   new default. A config file saved by the window with the bind field empty holds no `bind` line, so it takes the new
   default; one that names an address keeps it.
2. **The host says where friends join.** `mercs_server::addresses::join_at` finds this machine's addresses once, when
   the host starts (`HostHandle::join_at`, `ServerStatus::join_at`):
   - bound to one address (the loopback, or an adapter's): that address alone, and nothing is opened to find it;
   - bound to every address: the source address the system's routes pick toward each of a fixed list of probes
     (`PROBES_V4`: the default route by a documentation address, the LAN broadcast's route for a LAN with no
     internet, the three private ranges, the shared range `100.64.0.0/10` and Hamachi's `25.0.0.0/8`; `PROBES_V6`
     for `::`: the default route and the unique local range). Each probe is a UDP socket connected toward the
     address, with nothing sent (`mercs_net::discovery::route_source`, what LAN discovery's replies already use).
     The unspecified, the loopback, IPv6 link-local addresses and repeats are left out; at most six.

   `0.0.0.0` lists IPv4 alone, as it listens on IPv4 alone; `::` lists IPv6.

   *Why routes and not the adapters' list*: nothing in the standard library lists a machine's adapters, and the
   platforms' calls (`getifaddrs`, `GetAdaptersAddresses`) would be new unsafe code on each, one of them only built on
   the other machine. A route names the adapter a friend's packets would come in by, which is the address to give
   him. An adapter on a range no probe falls in, and off the default route (a second LAN on `192.168.56.0/24`, say), is
   not listed; it still listens there.
3. **Where it is said.** The headless server's start says `join at 192.168.7.32:47100 or ...` under its `listening
   on` line; the console's `status` says it under the seats; the full-screen console's pane lists the addresses a line
   each under the address, or `this machine alone (the loopback)`; the window's running page puts the first address
   in its header (`JOIN AT ...`) and the line in its pane. A server bound to the loopback says `join at
   127.0.0.1:47100: this machine alone (bound to the loopback)`.
4. **The loopback verdict stays** for a host who asks for the loopback: a listed server bound there is still not
   checked by STUN and is told why (ADR 0160); its advice now says that starting without `--bind` takes players.
   With the new default a listed server (`--master`) is checked and asks the router for its port (ADR 0162) without
   `--bind 0.0.0.0` having to be given.
5. **The firewall.** On Windows the first start of a server on every address raises the firewall's prompt once for
   that program; the manual says to allow it. The window's settings page says it under the bind field.
6. **Tests never listen beyond the loopback.** Every test that starts a server names `127.0.0.1` (or a loopback
   address) for it; the one that relied on the old default (`mercnet_sheets`'s `serve`) now names it. The new
   default is tested by reading the address a server given no `--bind` would bind (`launch::bind_ip`), never by
   binding it; the addresses' list is tested over a stand-in route, which opens nothing.

## Decision, part 2: the co-op host

The commander's co-op lobby (`crates/mercs-client/src/coop_host.rs`, ADR 0222 §11) listened on `127.0.0.1:47100`
unless `MERCS_COOP_BIND` named another address, and the CO-OP page told the host to set that variable. Each mission's
match listened beside it on the next port, on the same address.

1. **Every address by default.** HOST CO-OP listens on port 47100 of `0.0.0.0` (`Listen::Every`, the address of part
   1's `DEFAULT_BIND`); each mission's match on 47101 of the same address. The commander's own client still joins his
   match at `127.0.0.1` when it listens on every address.
2. **Or one address, picked on the page.** The CO-OP page, not yet hosting, has a LISTEN ON control (desktop: a button
   under the "Listen on" label; touch: `LISTEN ON: ...` under the page's words). Its choices, in order: EVERY ADDRESS
   (first, and the default), each address of this machine part 1's routes find (`join_addresses(0.0.0.0)`, looked for
   once a run, when the page is first drawn), an address picked before that is no longer found (so a pick is never
   silently changed), and THIS COMPUTER ONLY (`127.0.0.1`, the old default) last. A press steps to the next choice and
   round to the first; one stop for a finger, the mouse and the pad alike.
3. **The pick is remembered** in the multiplayer settings the client already keeps (`multiplayer.txt`, beside the
   callsign), as one new line: `coop_bind=every` or `coop_bind=<address>`. A file from before it has no such line and
   loads as every address; an unreadable value or `0.0.0.0` reads as every address. The MULTIPLAYER page rewrites that
   file on its own changes and now keeps the line. No new file and no change to any other line.
4. **`MERCS_COOP_BIND` still overrides** (address and port, as before); the page then shows its address in place of
   the control and says so.
5. **Where a friend joins, never `0.0.0.0`.** Before hosting, under the control: `Join at 192.168.7.32:47100 or ...`
   for every address (the addresses found), the address alone for one, `...: this machine alone (bound to the
   loopback)` for THIS COMPUTER ONLY, and, when none was found, that none was found and the lobby still listens on
   every address. Hosting, the lobby's addresses are found once at its start (`join_at`, as part 1's host): the
   desktop's header reads `Join at ...`; the touch status reads `HOSTING · <the first address>` with `also at ...` for
   the rest. The start's log says the same line.
6. **The announcements.** The co-op lobby answered no LAN discovery when this was written (it never had: a lobby was
   joined by its address or from the master's list, and the LAN list's rows joined a match, not a lobby). **Since ADR
   0299 it answers the LAN search** with a reply of its own, on what this part's pick listens on (every address, one
   address, or the loopback alone), and the LAN list shows it as a co-op lobby joined by the co-op join.
   Its internet listing, STUN and port mapping go out of the lobby's own UDP port (ADR 0160) and so leave by what it
   listens on; with every address the default, a listed lobby is no longer one bound to the loopback.
7. **Tests never listen beyond the loopback.** The co-op tests and self-tests that host a lobby name `127.0.0.1` (port
   `0`); the default is checked by reading the address HOST CO-OP would bind (`bind_address`), never by binding it.
   The picker's addresses are never looked for in a test (`Host::found` gives none under `cfg(test)`), and the CO-OP
   page's self-test gives the picker a stand-in machine's addresses (`Host::set_found`).

On Windows the first HOST CO-OP on every address raises the firewall's prompt for the client once, as part 1's server
does; the manual says to allow it.

## Checked

- `mercs-server`'s unit tests: `launch::tests::a_server_given_no_bind_would_listen_on_every_interface`,
  `addresses::tests::*`, `status::tests::the_status_says_where_friends_join`,
  `screen::tests::the_pane_says_where_friends_join`; the client's
  `server_window::tests::an_empty_bind_field_says_and_gives_every_interface`. Each failed before the change.
- Part 2, the client's: `coop_host::tests::the_lobby_binds_every_interface_unless_told_and_the_match_the_next_port`
  and `shell_touch::tests::coop_hosting_never_says_the_wildcard` (each failed before the change: the lobby's default
  was `127.0.0.1:47100`, and the touch status read `HOSTING · 0.0.0.0:47100`);
  `coop_host::tests::the_picker_offers_every_address_first_then_each_found_then_this_computer`,
  `the_page_says_real_addresses_to_give_a_friend_never_the_wildcard`,
  `the_pick_is_remembered_beside_the_callsign_and_an_older_file_loads`; `shell_touch::tests::coop_hosting_is_the_boards`
  now taps LISTEN ON and walks the pad to it.
- Not checked here: a server started with no `--bind` joined from a second machine on the LAN, and the Windows
  firewall's prompt on its first start. Both are the owner's.
- Not checked here, part 2: a co-op lobby hosted with nothing touched joined from a second machine; one address
  picked, a join at another address of the host refused; the pick kept across a restart of the client.
