# ADR 0291: A host listens on every interface by default

- Status: **built, unflown** (2026-12-20). Part 1, the dedicated server and its window: built. Part 2, the co-op
  host: to follow, in its own section below. No `RULE`, no protocol change (30), no save, design-file or recording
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

To follow (the co-op host's bind and its choice of address).

## Checked

- `mercs-server`'s unit tests: `launch::tests::a_server_given_no_bind_would_listen_on_every_interface`,
  `addresses::tests::*`, `status::tests::the_status_says_where_friends_join`,
  `screen::tests::the_pane_says_where_friends_join`; the client's
  `server_window::tests::an_empty_bind_field_says_and_gives_every_interface`. Each failed before the change.
- Not checked here: a server started with no `--bind` joined from a second machine on the LAN, and the Windows
  firewall's prompt on its first start. Both are the owner's.
