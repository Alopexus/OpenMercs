# ADR 0160: Through the host's router

- Status: **Built**, 2026-11-06, by the fleet's `nat` lane (round eight).
  Phase 5's next step: a player behind a home router can host for internet
  players, and a joining player reaches a listed server behind NAT. No
  `RULE` version, nothing the simulation reads. **No wire change**
  (protocol 22): the game's messages are untouched; only QUIC's own
  transport parameters change (the fixed bit is no longer greased, §1),
  which both ends of one build agree on. **No new crate in the lock**:
  STUN, the WebSocket client, SHA-1 (ring's) and base64 are hand-rolled or
  already there.
- Related: [ADR 0157](0157-the-game-on-the-master-server.md) (the
  game's side of the master; its *What waits* is this),
  [ADR 0158](0158-the-multiplayer-page-lists-the-internets-games.md) (the
  internet list), [ADR 0154](0154-the-dedicated-servers-full-screen-console.md)
  and [ADR 0159](0159-the-dedicated-server-in-a-window.md) (where the
  status is shown), [ADR 0112](0112-the-network-layer.md) (the transport),
  `tools/master-server/PROTOCOL.md` (`GET /v1/servers/{id}/connect`), the
  multiplayer plan's *Getting through NAT* and phase 5.

## Context

Round seven listed a server and listed it to the browser, but the port
listed was the one bound, right only with a port forwarded by hand, and
nothing used the master's rendezvous (built and tested on the master's
side since 2026-10-31). The owner's design (the plan, 2026-10-27): no
relay; STUN at `stun.cloudflare.com:3478`; hole punching through the
master's WebSocket; and a host told plainly when players probably cannot
reach the game.

## Decision

### 1. The game port shared: `SidePort` beside quinn

quinn owns the UDP socket, and STUN and punches must leave from that very
port (a NAT maps per source port). Every socket was already a
`ConditionedSocket` (the link conditioner), quinn's `AsyncUdpSocket`; it
now takes STUN **answers** aside before quinn sees them, into a small inbox
(32 at most, oldest dropped), and a server's `Server::side()` gives a
`SidePort`: `send_to` (queued to the transport's thread, sent from the
game port) and `recv_from` (the next STUN answer). The demultiplexing is
RFC 7983's: a STUN message's first two bits are zero and bytes 4 to 8 the
magic cookie `0x2112A442`, and its length field is the datagram's; QUIC's
first byte always has the fixed bit (0x40). quinn greases that bit by
default once the peer allows it, so the endpoints now say
`grease_quic_bit(false)`: a QUIC packet can then never look like STUN.
Only binding answers are taken; a STUN request to the game port goes to
quinn, which drops it. mercs-net's tests hold (91 + 5 + 1 + 8), with one
more: a query and a punch from the game port while a client plays on it,
clear and through the conditioner.

The client needs no demultiplexing: `Client::connect_on(socket, ...)`
connects on a `std::net::UdpSocket` already bound, so the way in (§4)
binds one, runs STUN and punches on it, then hands it to quinn.
`Client::connect` binds and calls it, as before.

### 2. STUN, hand-rolled (`mercs_net::stun`)

A binding request (the header alone, a random transaction id from
ring) and its answer's XOR-MAPPED-ADDRESS (MAPPED-ADDRESS from an RFC 3489
server), IPv4 and IPv6, an error answer's code; RFC 5769's sample answer
reads. `query` retransmits after 250, 500, 1000 and 1500 ms (3.25 s, not
the RFC's 39.5 s: a join should not wait that long). `mapping_of` two
answers: the same public address and port toward two STUN addresses is an
endpoint-independent mapping (hole punching passes it), another port a
"symmetric" one (it does not). `PUNCH` is eight bytes whose first is zero
(neither STUN nor QUIC; quinn drops it). `StandIn` is a loopback STUN
server for tests.

### 3. The server: checks, the listed port, the rendezvous, the punches

On the listing's own thread (ADR 0157's), in `mercs_server::nat`:

- **Before it registers**: two STUN queries from the game port to the
  first two addresses `--stun` resolves to (default
  `stun.cloudflare.com:3478`; `off` for none). The port registered is STUN's
  public port (PROTOCOL.md: "as seen from the internet, after any router
  mapping"), unless the mapping is symmetric or STUN did not answer (then
  the bound port, as before).
- **After it registers**: the verdict again, with the master's
  `Registered.address`.
- **While listed**: the rendezvous socket kept open by
  `mercs_master::rendezvous::Keeper` between heartbeats, on the same
  thread, so every signed call (heartbeat, socket) takes its timestamp in
  turn (the master refuses one not later than the last). Closed: opened
  again a second later; failing: 2, 4 ... 60 s; `not_found` or a
  `removed` message: registered again. The socket says `ping` every 30 s.
  On a `punch`, 30 punches from the game port toward the client, 100 ms
  apart (three seconds), on a short thread of their own. STUN is asked
  again every 20 s, which keeps the router's mapping alive while nobody
  plays; a port the router moved is removed and listed again.
- `--stun` without `--master`: the checks once, unlisted (for a host who
  wants to know, and for the R2's run below).
- **A game bound to the loopback** (`--bind 127.0.0.1`, `::1`) asks no
  STUN server that is not itself on the loopback, with `--master` or
  `--stun` alone, whether `--stun` was given or not (round eight: *A
  loopback game asks no STUN*, below).

**The verdict** (`Reach`, `judge`), the plan's *Telling a player they
cannot host*:

| What the checks saw | Verdict |
| --- | --- |
| STUN's address is the game port's own | no NAT (a firewall may still stand in the way) |
| one mapping toward both STUN addresses | behind a router, reachable by hole punching |
| only one answer | the same, "mapping untested" |
| a carrier-grade address (`100.64.0.0/10`) | probably unreachable: the provider's NAT |
| a private or link-local address | probably unreachable: a second NAT |
| the master saw another address of the same family | probably unreachable: a second NAT, a VPN or a proxy |
| another port toward each STUN address | probably unreachable: a symmetric NAT |
| no STUN answer | not known; said so |
| nothing asked: the game port is bound to the loopback (round eight) | not checked: only this machine reaches it; said so, with `--bind 0.0.0.0` as the way to take others |

"Probably unreachable" carries the plan's advice: *Players on the internet
probably cannot reach this game; a friend may be better placed to host. A
LAN game still works.* The verdict is the status's `reach` (`status`
prints its line and advice), a line in the full-screen console's match
pane (amber when it warns) and in the server window's match panel with the
advice beneath; the log says it once, and again when it changes.

The router's own external address (NAT-PMP, UPnP-IGD) is not asked (§6),
so the plan's "router address against STUN's" check is the master's
address against STUN's, and STUN's own address checked for a private or
carrier-grade range.

### 4. The client's way in (`mercs_master::reach`)

PROTOCOL.md's client step 3: connect directly to the listing's `endpoint`
with its fingerprint pinned; when that times out (QUIC's handshake, the
idle timeout, 10 s), bind a fresh socket, STUN from it, open `/connect`
unsigned, send `{"type":"punch","addr":...}`, and on the master's answer
send five punches to `server` from that socket and connect on it
(`connect_on`). A pinned certificate refused gives up at once. `Stage`
names each step (`connecting`, `no direct answer; learning this
computer's internet address`, `asking the master to introduce us to the
host`, `reaching through the host's router`), and `ReachError::plain` the
failure: STUN unanswered, the server taking no introductions
(`server_not_listening`), gone from the master, too many joining, or no
answer even after the punch ("Their router (or yours) may be one that hole
punching cannot pass, such as a "symmetric" or a carrier's NAT. The host
can forward the game's UDP port on their router, or a friend whose
connection accepts players may be better placed to host.").

**The MULTIPLAYER page** joins a listed server (picked from the internet
list, or a favourite or recent server the master lists now) by running
that way in on a thread of its own: the page keeps drawing, its joining
line says the stage ("Joining Roughriders at ...: reaching through the
host's router…"), and on success the connection is handed to the join
(`net_play::hand_over`), which takes it instead of connecting again; a
failure is the page's notice ("Could not reach the server" and the plain
sentence). The join's arguments carry `--net-listed <id>`, and from the
command line `--connect <endpoint> --fingerprint <hex> --net-listed <id>`
runs the same way in, its stages on the console. A LAN game, a typed
address and a kept server the master does not list connect as before.

### 5. The WebSocket (`mercs_master::ws`)

RFC 6455's client over `mercs-master`'s own HTTP connection (`http.rs`'s
`connect` and `Conn` made `pub(crate)`, TLS included): the upgrade with a
random key and the accept value checked (SHA-1 from ring, base64 here),
masked frames, text and binary, fragments, ping answered, close answered
and reported, a message at most 64 KiB, and `recv(wait)` that waits no
longer than asked (the socket's read timeout). A refused upgrade comes back
whole, so `not_found`, `server_not_listening` and `rate_limited` read as
any call's refusal. The server's side of the framing is there too for the
loopback stand-ins. `mercs_master::rendezvous` has the calls
(`Master::open_rendezvous`, signed; `Master::introduce`), the `Keeper`, and
`StandIn`, a loopback master with registration, heartbeat, removal and both
roles of `/connect` (signatures checked; a joining client's `addr` must
carry its connection's IP, as the Worker's rule).

### 6. Port mapping: built in ADR 0162

NAT-PMP and PCP are a few UDP messages to the gateway, but finding the
gateway needs the routing table (Windows' IP Helper, Linux's
`/proc/net/route`); UPnP-IGD needs SSDP and SOAP, `igd-next` in the plan, a
new crate. Left for the owner (the questions file): the manual forward and
hole punching cover most homes meanwhile.

**Built in round nine**: [ADR 0162](0162-the-router-asked-to-forward-the-port.md)
(PCP, NAT-PMP and UPnP-IGD hand-rolled, no crate; the gateway from IP
Helper and `/proc/net/route`; by default with `--master`, never for a
loopback bind, `--portmap on|off|<router>`). A mapped port is the one
listed and the verdict `Mapped` (*the router forwards the game port ...,
so players connect directly*); the router's own address is now checked
against STUN's (§3's last paragraph). The second default STUN server
(`stun.l.google.com:19302`, one address of each server first) is there
too.

## The test harness: a userspace NAT (`mercs_net::nat_relay`)

A UDP relay on the loopback for a home router: an inside host reaches an
outside address `X` by sending to `route(X)` (the relay's stand-in for `X`;
a real NAT needs none, a test on one machine cannot route otherwise); what
it sends leaves from its **mapping** at the NAT's outside address, which is
what `X` (a STUN stand-in) sees; what comes back to a mapping is let in
only as the kind allows: **address-restricted** (from an IP the inside has
sent to), **port-restricted** (from an address and port), **symmetric** (a
mapping per destination, in only from it). Everything else is dropped and
counted. Where the system has the whole `127.0.0.0/8` (Windows, Linux),
each NAT and STUN server sits at its own loopback address, so an
address-restricted NAT means something; on a system without (macOS) the
address-restricted case says it skipped.

## Verification

Loopback only on this PC (every socket `127.0.0.x`):

- `mercs-master/tests/reach.rs` (stand-in master): a server behind a
  **port-restricted** NAT: the client's direct attempt dropped by the NAT
  (stages `Direct, Stun, Introducing, Punching`), then in after the punch,
  the server seeing the connection; **address-restricted** host NAT with the
  client behind its own port-restricted NAT: in; **symmetric**: the
  introduction made and the connection failing, `ReachError::Punched`, its
  plain sentence naming the symmetric NAT; a server without its socket:
  "not taking introductions"; **the control**: the same port-restricted NAT
  and introduction with the host sending nothing back: the client stays
  out, so the punch is what lets it in.
- `mercs-server/tests/nat.rs` (the listing's own thread): behind a
  port-restricted NAT with two STUN stand-ins: one mapping for both, the
  **router's port registered** (not the bound one), the verdict
  "reachable by hole punching", the rendezvous open, a player in, "1
  introduction(s)" in the line, the socket reopened after the master drops
  it, still one registration; behind a symmetric NAT: two mappings, the
  verdict `Unlikely(Symmetric)` with the friend advice, the bound port
  registered.
- **Through the real Worker** (`wrangler dev --ip 127.0.0.1 --port 8797`,
  the ignored `both_behind_routers_through_the_real_worker`): host and
  player each behind a port-restricted NAT, all at `127.0.0.1`; the Worker
  listed the server at the router's port (`127.0.0.1:58007`, bound
  `57999`), the player's direct attempt dropped (the host's NAT dropped 6),
  `[Direct, Stun, Introducing, Punching]`, connected to `127.0.0.1:58007`,
  the server's `Connected`, the introduction counted; removed from the
  list at the end.
- The page: `an_internet_game_is_joined_at_its_endpoint_with_its_certificate_pinned`
  now sees the way in start (no join leaves yet, `--net-listed <id>` on
  the arguments, the joining line's stage moving to "reaching through the
  host's router"), then a failure become the page's notice.

**On the R2** (the owner's second PC, behind the home router; the only
contact with a public host): `mercs-server --map FRE2 --bind 0.0.0.0
--port 47100 --discovery-port 0 --stun stun.cloudflare.com:3478 --seconds
15` (no `--master`: the checks once, unlisted) logged

```text
mercs-server: STUN 162.159.207.0:3478: the game port 0.0.0.0:47100 is <the home's public IPv4>:47100 on the internet
mercs-server: internet: behind a router at <the home's public IPv4>:47100, reachable by hole punching (mapping untested)
mercs-server: ended after 2731 ticks, 5 overruns
```

The router keeps the port (47100 out as 47100). `stun.cloudflare.com`
resolves to one IPv4 address (162.159.207.0) and one IPv6, so with
Cloudflare alone the mapping's kind stays untested: a second STUN server is
the owner's question. The first run there found a fault the loopback tests
had not: the host's status locked the listing's state twice in one
expression (the first guard lives to the expression's end) and the host's
thread deadlocked as soon as it published; one lock now serves both
fields, and the run above is the fixed build.

## Round eight: a loopback game asks no STUN

The orchestrator's smoke test of round eight's flight build (a server on
`--bind 127.0.0.1 --master http://127.0.0.1:8787`, the Worker under
`wrangler dev`) logged `listening` at :09.370, then `STUN
162.159.207.0:3478: no STUN answer (4 tries over 3.3 s)` and the "not
known" advice at :12.636, and `master: listed as ...` at :12.655: the
registration waited 3.3 s on queries a loopback-bound port can never get
answered, and the client, which had asked the master meanwhile, was told
0 games (and then never asked again: ADR 0158's *Round eight*).

**The rule** (`Through::check`, `nat::all_on_loopback`): when the game
port is bound to a loopback address, STUN is asked only if every server
`--stun` names (or the default, `stun.cloudflare.com:3478`) is itself on
the loopback (an address there, or `localhost`); otherwise nothing is
asked, the verdict is `Verdict::Loopback(<address>)` and the server
registers at once. The line, logged once and shown wherever the verdict
is (status, console pane, server window): `internet: not checked (bound
to 127.0.0.1, which only this machine reaches)`, with the advice *This
game is bound to 127.0.0.1, so only this machine can join it; to take
players from the LAN or the internet, start it with --bind 0.0.0.0.* It
warns, as "not known" did. `--stun` alone takes the same rule (its
checks are the same call).

Why the line is drawn at the STUN servers' addresses and not at whether
`--stun` was given: an explicit `--stun stun.cloudflare.com:3478` on a
loopback game cannot be answered either, and the tests that run STUN over
a loopback bind (`mercs-server/tests/nat.rs`, `mercs-master/tests/reach.rs`,
the userspace NAT of `mercs_net::nat_relay`) name stand-ins on `127.0.0.x`,
so they keep running theirs. A game bound to `0.0.0.0` or a LAN address is
unchanged.

- **The tests**: `nat::tests::a_loopback_game_asks_only_a_loopback_stun`
  (the rule's cases, the line and the advice);
  `tests/nat.rs::a_loopback_game_registers_without_asking_stun` (a
  loopback server with the default STUN, its listing thread against the
  stand-in master: registered within 1 s of the thread's start, at the
  port bound, the verdict `Loopback(127.0.0.1)`).
- **Live** (the smoke test's server against this lane's release build and
  `wrangler dev` on 127.0.0.1:8797, `<lane-scratch>\net-refresh\run-first\server-stamped.log`):
  `listening on 127.0.0.1:47163` at 21:07:27.766, `internet: not checked
  (bound to 127.0.0.1, which only this machine reaches)` at :27.766,
  `master: listed as ...` at :27.790: listed 24 ms after listening, where
  the smoke test's took 3.29 s. The client, asking at :29.134, was told 1
  game and joined. (`run-late\`: listening :31.534, listed :31.547.)

## Consequences

- A host behind an ordinary home router is listed at the port the internet
  sees and reached by hole punching without forwarding a port; one behind a
  carrier's NAT, a second NAT or a symmetric router is told so in plain
  words.
- Every QUIC endpoint stops greasing the fixed bit: compatible with older
  builds of this game in both directions (greasing is only ever done
  toward a peer that advertised it).
- The rendezvous socket and the STUN refresh add, per listed server, a
  `ping` every 30 s and a 20-byte query every 20 s.
