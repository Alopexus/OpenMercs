# ADR 0162: The router asked to forward the game's port

- Status: **Built**, 2026-11-06, by the fleet's `portmap` lane (round
  nine). The plan's *Getting through NAT*, step 1, which ADR 0160 §6 left
  waiting. No `RULE` version, nothing the simulation reads. **No wire
  change** (protocol 22): the game's messages are untouched; the master's
  API is unchanged (the registration's `port` was always "as seen from the
  internet, after any router mapping"). **No new crate in the lock**: PCP,
  NAT-PMP, SSDP, the description's XML and SOAP are hand-rolled over
  `mercs-master`'s own HTTP client; the default gateway comes from
  `windows-sys`'s IP Helper (two features on the version already in the
  lock) and Linux's `/proc/net/route`.
- Related: [ADR 0160](0160-through-the-hosts-router.md) (STUN, the
  rendezvous, the punches and the verdict this extends),
  [ADR 0157](0157-the-game-on-the-master-server.md) (the listing),
  [ADR 0159](0159-the-dedicated-server-in-a-window.md) (the server
  window's switch), `tools/master-server/PROTOCOL.md` (`port`), the
  multiplayer plan's *Getting through NAT* and phase 5.

## Context

Round eight's nat lane built hole punching and left port mapping for the
owner: NAT-PMP/PCP needs the default gateway's address, UPnP-IGD (most
home routers) needs SSDP and SOAP, `igd-next` in the plan, a new crate.
The owner chose the lane's recommendation (FLIGHT_CHECKLIST_8, round
nine): **all three hand-rolled, no crate**. His second answer: a **second
default STUN server**, `stun.l.google.com:19302`, because Cloudflare's
name resolved to one IPv4 address on the R2 and the verdict there said
"reachable by hole punching (mapping untested)": the symmetric-NAT check
needs two STUN addresses.

## Decision

### 1. Where: `mercs_master::portmap` and `mercs_master::gateway`

Beside the HTTP client the SOAP calls ride, and the rendezvous and the
way in (ADR 0160): blocking, thread-free, a caller's thread.

- **`gateway::default_gateway()`**: Windows asks IP Helper's
  `GetBestRoute` toward a public address (1.1.1.1) and takes the row's
  next hop; Linux reads `/proc/net/route`'s default route with the
  gateway flag, the lowest metric (`parse_proc_net_route`, tested on a
  sample table); elsewhere (macOS) an error that says to name the router
  (`--portmap <address>`). Reading the table sends nothing. On this PC it
  says `192.168.7.1` (`gateway::tests::this_machines_gateway_reads`).
- **`portmap::pmp`**: **PCP** (RFC 6887) `MAP`: 60 bytes, this side's
  address IPv4-mapped, a 12-byte nonce from ring, UDP, the internal port,
  a suggested external address (none at first, the granted one on a
  renewal); its answer's lease and external address and port. **NAT-PMP**
  (RFC 6886): the external address (opcode 0), then "map UDP" (opcode 1).
  A deletion is either with a lease of zero. A NAT-PMP-only router answers
  PCP's version-2 request with NAT-PMP's "unsupported version": the
  failure says *the router speaks NAT-PMP, not PCP* and NAT-PMP is asked
  next, at once; a PCP-only router answers NAT-PMP with a version-2 header
  (*speaks PCP, not NAT-PMP*). Each request is sent again after 250, 500
  and 1000 ms (1.75 s; RFC 6886 doubles from 250 ms up to 64 s, cut short
  as STUN's are: a host should not wait a minute). The socket is
  **connected** to the gateway, so a router where nothing listens on 5351
  answers "port unreachable" and the try ends in a millisecond (`nothing
  answers there`). The result codes are said in words (*not authorised
  (NAT-PMP may be off on the router)*, *no resources left*, ...).
- **`portmap::upnp`**: **SSDP**'s `M-SEARCH` for
  `InternetGatewayDevice:1` and `:2` to `239.255.255.250:1900` (TTL 2),
  2 s for the first answer and 250 ms more for others (a mesh, a modem
  beside the router); each `LOCATION`'s description read with a tag
  scanner of its own (local names, prefixes dropped, comments,
  declarations and CDATA, entities decoded); the WAN connection services
  kept in the order **WANIPConnection:2, WANIPConnection:1,
  WANPPPConnection:1**, each control address resolved against `URLBase` or
  the description's own address (absolute, `/path`, or relative with a
  query). For each in turn: `GetExternalIPAddress` (none or `0.0.0.0`: a
  connection that is not up, skipped), then `AddPortMapping` of UDP, the
  external port the internal one, `NewInternalClient` this side's address
  toward the router (a connected UDP socket's, nothing sent), the
  description `OpenMercs`. A refusal is the router's `UPnPError` code and
  words. **725** (only permanent leases): asked again with a lease of zero.
  **718** (the port mapped to another computer): version 2 asks
  `AddAnyPortMapping` and takes `NewReservedPort`; version 1 says so.
- **`portmap::map(config, protocols, port)`**: the protocols in turn,
  **PCP, NAT-PMP, UPnP-IGD**, until one maps; every failure kept in order
  with its reason. PCP first: it is NAT-PMP's successor on the same port
  and a NAT-PMP router turns it away in one exchange; UPnP last: most
  routers speak it, but it costs a search and HTTP.
- **`Mapped`**: `renew_at` (half the lease after the grant, never for a
  permanent one), `renew` (PCP with the same nonce and the granted address
  suggested; NAT-PMP with the granted port suggested; UPnP the same
  `AddPortMapping` again; the router may move it), `delete`, `line`.
- **The lease asked is an hour** (`LIFETIME`, 3600 s), renewed at half: a
  mapping a crashed server leaves behind lapses within the hour. A UPnP
  router that grants only permanent leases keeps one until it is deleted;
  the log says so if the deletion fails.
- **`MapConfig`**: the gateway (none: the routing table's), the SSDP
  address, the address every socket binds (the game's own bind address),
  the protocols, the lease, the waits, the HTTP limits (2 s connect, 3 s
  a read, 4 s the exchange). **`allowed_from(local)`**: a game bound to the
  loopback asks only a router that is itself on the loopback (PCP and
  NAT-PMP when the gateway named is there, UPnP when the SSDP address is):
  a test's stand-ins, never a real router.
- **`portmap::stand_in`**: a PCP/NAT-PMP **`Gateway`** and a UPnP
  **`Igd`** (an SSDP socket, the description and SOAP on
  `crate::stand_in::StandIn`), on loopback addresses alone, each keeping
  the mappings asked of it and every request; rules for each protocol
  spoken or not, a refusal, silence, a lease cap, connections up or not,
  permanent leases only, a port held elsewhere; a mapping may open a real
  way in (`Open`, `Close`: the userspace NAT's `Nat::open`). Three
  descriptions shaped as real routers' are: miniupnpd's IGD:2
  (WANIPConnection:2 among other services), a version-1 router with a
  `URLBase` and both WANIPConnection:1 and WANPPPConnection:1 (AVM's
  shape), and an older WANPPPConnection:1 router with prefixed tags, CRLF,
  comments, an entity and a relative control address. The stand-in serves
  a `URLBase` naming itself, so nothing leaves the loopback.

### 2. When it runs: with `--master`, never on the loopback

**`--portmap on|off|<router address>[:port]`** (`mercs_server::mapping::option`).
By default (no `--portmap`) **the router is asked only when the server
lists itself on the internet** (`--master`): a mapping opens a port on the
host's network to anyone, which is worth doing only when the host has
asked strangers in. `--portmap on` maps an unlisted server too (a host
whose friends type the address), with the STUN checks beside it;
`--portmap off` never asks; `--portmap 192.168.1.1` asks PCP and NAT-PMP at
that router (where the routing table is not read, or another router).
**A game bound to the loopback never asks a router** (`allowed_from`):
nothing beyond the machine reaches it, so there is nothing to forward;
`--bind 0.0.0.0` (or a LAN address) is the host's step to take players,
as ADR 0160's loopback line says. The option is in the usage line (`--help`).
A config file says `portmap never` (or `portmap "off"`): a config's bare
`off` leaves an option out (ADR 0159), which here would be the default.

**The server window** has the switch under *List on the internet* (shown
while that is on): *Ask the router to open the port (PCP, NAT-PMP,
UPnP-IGD)*, on by default; off writes `portmap "off"` into the server's
config. The note under it no longer says a port must be forwarded by hand
(hole punching lets most players in since ADR 0160).

### 3. The mapping's thread (`mercs_server::mapping`)

`Mapper::spawn` starts **`mercs-server portmap`** beside the listing's
thread (ADR 0157's) when `NatConfig::portmap` asks and the game port may
ask: it maps the game port's UDP port (the internal port is the one bound),
says each protocol's failure and the mapping in the log, renews at half the
lease (a moved mapping said; a failed renewal asks again, the protocol that
mapped first; nothing mapping again is *lost*), and **deletes the mapping
when the server stops**: the `ListingThread`'s end stops the listing and
the mapping together (the removal from the master and the deletion side by
side), at `quit`, at Ctrl+C under the plain console (which ADR 0157's
handler turns into a stop; installed now also for `--portmap on` without
`--master`), and when the server window closes (it drops the listing).
Its state is **`PortMap`** in the listing's state (`ListingNow::mapping`):
`Asking`, `Mapped` (protocol, internal, external, lease), `Failed` (each
protocol's reason), `Lost`, `Removed`. A router that maps nothing leaves
the server exactly as ADR 0160 made it.

### 4. The verdict, the listing and the punch

- **The registration waits for the mapping's first answer**, after STUN
  and at most `MAP_WAIT` (8 s; nothing answering at all costs about 5.5 s:
  PCP's and NAT-PMP's 1.75 s each and SSDP's 2 s, and a router where
  nothing listens on 5351 ends its two at once). A mapping that comes
  later, moves or is lost is followed every 2 s while listed
  (`Through::follow_mapping`): when the port to list changes, the server is
  listed again (`Waited::Relist`). `Removed` at the stop is not followed.
- **`Verdict::Mapped(protocol)`**: the router forwards the game port from
  an address the internet reaches, *whatever STUN said of the mapping's
  kind* (a symmetric router with a forward takes players at the forward).
  "Reaches" means the mapping's external address is not private or
  carrier-grade (else another NAT beyond the router), and STUN and the
  master, when they answered, see that same IPv4 address (else a NAT or a
  VPN beyond). Otherwise the verdict stays STUN's and the mapping's line
  says why (`Reach::mapping_blocked`): *UDP 47100 forwarded from
  10.0.0.2:47100 by NAT-PMP, but the router's own address 10.0.0.2 shows a
  second NAT beyond the router (a private address); players still come in
  by hole punching*. The plan's "router address against STUN's" check
  (ADR 0160 §3 could not make it: no router was asked) is this.
- **The port listed is the mapping's external port** when the verdict is
  `Mapped`; else STUN's as before. Why: PROTOCOL.md's `port` is "as seen
  from the internet, after any router mapping", and the explicit mapping
  is exactly that; STUN's port is the router's dynamic mapping, which lets
  a stranger in only after a punch, while the forward takes a direct
  connection, so the joining client's first step (straight to the listed
  endpoint, ADR 0160 §4) gets in and the rendezvous is never needed. A
  STUN refresh that sees the dynamic port move no longer lists again while
  the forward stands (the listed port did not move); a moved public
  address still does.
- **The punch is unchanged**: the rendezvous socket stays open and a
  client the master introduces is punched toward from the game port, as
  before. A client asks for an introduction only when its direct attempt
  failed (its own network, a router whose forward does not work), and the
  punch costs nothing then.
- **The lines** (status, the full-screen console's match pane, the server
  window's match panel, under the verdict): the verdict *internet: the
  router forwards the game port by NAT-PMP from 203.0.113.5:47100, so
  players connect directly*, and the mapping's own line: *port mapping:
  asking the router (PCP, NAT-PMP, UPnP-IGD)*; *port mapping: UDP 47100
  forwarded from 203.0.113.5:47100 by NAT-PMP (a lease of 3600 s, renewed
  at half)*; *port mapping: none (PCP: 192.168.1.1:5351: no answer (3
  tries over 1.8 s); NAT-PMP: ...; UPnP-IGD: no router answered the search
  in 2.0 s (UPnP may be off on the router)); players still come in by hole
  punching*; *lost (...)*; *removed from the router*. The log says each
  protocol's failure as its own line, the mapping and where it was asked,
  a moved mapping, a failed renewal, and the removal.

### 5. The second default STUN server

`mercs_net::stun::DEFAULT_SERVER` is
**`stun.cloudflare.com:3478,stun.l.google.com:19302`**, and
`stun::resolve` now puts **one address of each server first** (each
server's first, then each one's second, ...), so the host's two queries go
to one address of each of the two servers (a single server named still
gives its own first two). The joining client asks the first that answers,
Cloudflare's, as before, Google's when it does not. `--stun` without a
value or `on` is the default; the usage line names both.

## Verification

Loopback only on this PC; no mapping was asked of a real router.

- `mercs-master/tests/portmap.rs` (11, stand-ins): **PCP** maps, renews
  (one mapping kept, the nonce repeated) and deletes, no SSDP sent once
  PCP mapped; a **NAT-PMP-only** router (PCP told so, NAT-PMP maps, the
  router's 120 s lease taken over the 3600 asked, renewed at 60 s); a
  **PCP-only** router (NAT-PMP told so); **every protocol refused** (each
  reason in order: PCP's and NAT-PMP's *not authorised*, UPnP's 606 with
  the router's words); **silence** everywhere said in under 3 s; nothing
  at the gateway's port fails in about 1.5 ms; **UPnP IGD:2** maps, renews
  and deletes, the SOAP requests' `SOAPAction`, `Content-Type` and every
  argument checked; **IGD:1 with URLBase** skips the WANIPConnection that
  is not up and maps on WANPPPConnection; **an old PPP router** (relative
  control address with a query) with **permanent leases only** (725, then
  0); **a port held elsewhere** (718: version 2's `AddAnyPortMapping`,
  version 1's refusal said); **the third protocol maps** after the first
  two fail. Unit tests: PCP's and NAT-PMP's bytes as the RFCs lay them
  out, a PCP answer read, the three descriptions, SSDP answers, SOAP
  answers and faults, entities, URL resolution, the loopback rule, a
  permanent lease never renewed.
- `mercs-net`: `stun::tests::one_address_of_each_server_first`;
  `nat_relay::tests::an_opened_mapping_lets_anyone_in` (the userspace NAT's
  forward, even through a symmetric NAT, and closed again).
- `mercs-server/tests/nat.rs` (the listing's own thread, a userspace NAT,
  two STUN stand-ins, the stand-in master):
  `a_symmetric_nat_whose_router_maps_by_natpmp_is_joined_directly` (the
  verdict `Mapped(NatPmp)`, the forward's port listed, the player in with
  the stages `[Direct]` alone and no introduction; at the end the mapping
  `Removed(Ok)`, the gateway's table empty, its last request `delete`, a
  stranger at the old forward dropped by the NAT again);
  `a_router_that_speaks_upnp_alone_maps_after_pcp_and_natpmp_fail`
  (nothing at the gateway's port, UPnP maps through `AddAnyPortMapping`
  after the forward's port conflicts, `[Direct]`, deleted);
  `a_router_that_refuses_leaves_hole_punching` (`Failed` with all three,
  STUN's port listed, the player in by the punch); and the loopback game
  with the default mapping asks no router (`mapping` none, still listed
  within 1 s). Unit tests: the mapped verdict and each reason it is
  blocked, the option, the lines.
- **The R2** (STUN only, `--portmap off`): not made, see *The R2's run:
  not made* below.
- The server suite (release, `MERCS_PRJ`, `--include-ignored
  --test-threads=1`): 123 passed, 0 failed (round eight's 116 and this
  lane's; the real-Worker test returns at once without its URL).

The test helper's join now keeps the client until the server has seen it:
a client dropped at once may never open its stream, and the server says
`Connected` only then (round eight's punch test failed that way once in
four parallel runs here; 4 of 4 since).

## The R2's run: not made

The brief allowed one STUN-only run on the R2 (`--portmap off`) to see the
two default servers give the symmetric check a verdict. The R2 was held
for the owner's desk session through the whole lane (the R2 lock since
14:52; the run waited an hour behind it and timed out at 16:49 without
starting): nothing was copied to the R2 and nothing ran there. The run, for
whoever has the R2 next (`<lane-scratch>\portmap2-run.sh`, under
`tools/r2-gpu-lock.sh`): the release server of this branch to
`C:\OpenMercsleet-portmap\`, then `mercs-server.exe --map FRE2 --bind
0.0.0.0 --port 47100 --discovery-port 0 --stun on --portmap off --seconds
15 --plain`; expected: a `STUN 162.159.207.0:3478` line and a
`STUN <Google's address>:19302` line, then a verdict without "(mapping
untested)". The resolution's order is tested
(`one_address_of_each_server_first`).

**Live on this PC** (the release exe, `--bind 127.0.0.1 --master
http://127.0.0.1:9`, nothing at the master): `internet: not checked (bound
to 127.0.0.1, which only this machine reaches)` and no `port mapping` line
at all: a loopback game with the default mapping asks no router; `--help`
names `--portmap on|off|never|<router address>`.

## Not done

- **No real router was asked** (the owner's home router is shared by this
  PC and the R2, and a mapping opens a port on it): the owner's command to
  see one is in the lane's report and `notes\questions.md`.
- IPv6: PCP can open an IPv6 firewall pinhole and UPnP has
  WANIPv6FirewallControl; a game bound to IPv6 is not mapped (IPv4 alone,
  where NAT is).
- NAT-PMP's announcements (224.0.0.1:5350) and PCP's epoch are not
  followed: a router that restarts loses the mapping until the next
  renewal, at most half an hour, while hole punching still lets players
  in.
- macOS's routing table is not read: `--portmap <router>` there.

## Consequences

- A host whose router speaks PCP, NAT-PMP or UPnP-IGD is listed at a
  forwarded port and joined directly, whatever its NAT's kind; one whose
  router speaks none is as before (hole punching, the verdict, the
  advice).
- A listed server sends a few UDP datagrams to its gateway (or an SSDP
  search and a few HTTP requests to its router) at the start, again every
  half hour, and at the stop.
- The symmetric-NAT check asks two STUN servers by default, so the R2's
  "mapping untested" becomes a verdict.
