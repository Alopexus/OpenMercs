# ADR 0157: The game on the master server

- Status: **Built**, 2026-11-05, by the fleet's `master-client` lane (round
  seven). The game's side of the master server, first part: a crate
  `mercs-master` and the dedicated server listing itself (`--master`). No
  `RULE` version, nothing the simulation reads, no wire change (protocol
  22). **No new crate in the lock**: `mercs-master` uses `rustls`, `ring`,
  `serde_json`, `windows-sys` and (in its tests) `rcgen`, all already
  there; `mercs-server` adds `mercs-master`, and `windows-sys` and `libc`
  for its interrupt.
- **Amended** 2026-11-06 by the fleet's `roots` lane (round eight): the
  trust roots are the system's **joined by a list built in**,
  `webpki-roots` 1.0.9, the one crate this amendment adds to the lock (the
  owner's word, 2026-11-06). §2 and *Verification* say what changed.
- Related: [ADR 0143](0143-the-dedicated-server-for-strangers.md) (the
  server for strangers, §3 its options and config file, §4 what the
  handshake checks), [ADR 0154](0154-the-dedicated-servers-full-screen-console.md)
  (the status model and the console), [ADR 0114](0114-the-windowed-client-joins-a-match.md)
  (the strict build match), the multiplayer plan's *Finding a game* and
  phase 5, `tools/master-server/PROTOCOL.md` (the contract) and its
  `README.md`.

## Context

The master server (a Cloudflare Worker and one Durable Object in
`tools/master-server/`) was built and tested locally on 2026-10-31 and is
not deployed. Nothing on the game's side existed: no HTTP client in the
workspace, no TLS client outside QUIC, and no root-certificate store in the
lock (no `webpki-roots`, `rustls-native-certs` or
`rustls-platform-verifier`). This round the title's MULTIPLAYER page gains
an internet list (lane `net-browser`, ADR 0158) and the dedicated server is
put in a window (lane `server-gui`, ADR 0159); both need the master's
calls, and the server needs to list itself. The fleet's rule this round:
no crate enters `Cargo.lock`.

## Decision

### 1. A crate of its own, blocking, on `std::net`

`crates/mercs-master` holds everything both sides share:

- `http`: **a small blocking HTTP/1.1 client** over `std::net::TcpStream`.
  GET, POST, PUT, DELETE; one connection a request with `Connection:
  close`; bodies by `Content-Length`, `Transfer-Encoding: chunked` (chunk
  extensions and trailers read past) or up to the close; interim 1xx
  answers skipped; at most 8 MiB of body. Timeouts on each address's
  connect (5 s), on each read and write (10 s) and on **the whole
  exchange** (20 s), so a master that drips a byte at a time cannot hold
  a thread. **No redirect is followed**: a 3xx is a response like any
  other, and the master's calls treat it as unexpected. `http://` and
  `https://`; TLS through the lock's `rustls 0.23` with the **ring**
  provider, its features `ring` and `std` only (no `aws_lc_rs`, and no
  `logging`, which would add `log` to rustls's entry in the lock). The
  handshake is completed before the request is written, so a refused
  certificate reads as a TLS error, not an I/O one.
- `roots`: the trust roots (§2).
- `protocol`: PROTOCOL.md's bodies field for field (`Registration`,
  `Registered`, `Heartbeat`, `HeartbeatAck`, `ListedServer`, `ServerList`,
  `ListQuery` with `Region`, `MasterInfo`) and **every error code**
  (`ErrorCode`, its documented status, and `Action`, PROTOCOL.md's "what
  the game does" column). What the game reads ignores fields it does not
  know and an unknown `state` reads as `Unknown`, so the master can grow
  without breaking a build in players' hands; what it sends is exact (the
  master refuses an unknown field). The modes are constants here:
  `MODE_FREE_FOR_ALL` = `melee` (PROTOCOL.md's own example) and
  `MODE_TEAM` = `team`.
- `sign`: the signature (HMAC-SHA-256 through `ring` over the scheme's
  name, the method, the path, the millisecond timestamp and the body's
  SHA-256), with PROTOCOL.md's test vector as a unit test that also reads
  the figures out of PROTOCOL.md, so the document and the code cannot part.
- `master`: `Master::{info, list, register, heartbeat, remove}`. A
  `Listing` holds the id, the secret (in memory only; its `Debug` prints
  `<kept>`) and the last timestamp, and signs with `max(now, last + 1)`.
  A base address with a path (`https://example/master`) signs the full
  path the master sees. `MasterError` is the network (`Http`), the
  master's refusal (`Refused`, with its code, message, field and
  `Retry-After`), an answer that is neither (`Unexpected`: a proxy's page,
  a redirect) or one that did not parse; `transient()` says "retry at the
  next interval" (network or 5xx).
- `stand_in`: **a loopback master for tests**: a listener on
  `127.0.0.1:0` that answers with a test's handler and keeps every request.
  The crate's tests and the server's use it, and the browser's may.

Blocking and thread-free: the caller runs it on a thread of its own (the
server's listing thread; the browser's refresh), never on a frame or the
match. No async runtime, so nothing here touches `tokio`.

Why not a crate from crates.io: every HTTP client (`ureq`, `reqwest`,
`attohttpc`) adds several lock entries, and the round's rule is none. What
the master needs (four methods, JSON, one host) is small enough to own.

### 2. The trust roots: the system's own joined by a list built in, one module

`roots::system_roots()` decides them, once, and keeps them (amended
2026-11-06; below, *The list built in*):

- **`SSL_CERT_FILE`**, when set, names a PEM bundle used alone, on every
  system, the built-in list left out: whoever sets it names exactly what
  to trust.
- Otherwise **the system's roots, then each root of the built-in list the
  system's lack** (`roots::joined`):
- **Windows**: the current user's `ROOT` store (which includes the
  machine's) through crypt32 (`CertOpenSystemStoreW`,
  `CertEnumCertificatesInStore`), via the lock's `windows-sys 0.61`
  (feature `Win32_Security_Cryptography`; a feature adds no lock entry).
  A certificate whose enhanced key usage leaves out server authentication
  is skipped, as `rustls-native-certs` does. On this PC: well over the
  test's floor of ten roots, every one parsed by rustls.
- **Linux, the BSDs and macOS**: the first PEM bundle that exists of
  `/etc/ssl/certs/ca-certificates.crt` (Debian, Ubuntu),
  `/etc/pki/tls/certs/ca-bundle.crt` (Fedora, RHEL), `/etc/ssl/ca-bundle.pem`
  (openSUSE), `/etc/pki/ca-trust/extracted/pem/tls-ca-bundle.pem`,
  `/etc/pki/tls/cacert.pem`, `/etc/ssl/cert.pem` (Alpine, and **macOS**,
  which keeps its system roots there) and
  `/usr/local/share/certs/ca-root-nss.crt` (FreeBSD), parsed with
  rustls-pki-types' PEM reader.
- **The built-in list**: `webpki-roots` 1.0.9's `TLS_SERVER_ROOTS`
  (Mozilla's list as rustls trust anchors; 121 roots), each added unless
  a system root of the same subject and key is already held, so a root
  both carry is held once.

**Why the list built in.** The first build (round seven) read the system's
roots alone, and could not see two cases: Windows fetches a root it lacks
from Windows Update the first time its own chain builder meets it (rustls
does not use that builder), so a fresh install that has never browsed may
lack the master's root and fail with an unknown issuer; and a Linux system
without a CA bundle (a bare container) has no roots at all. The master's
certificate on a Cloudflare custom domain chains to Google Trust Services,
Let's Encrypt's ISRG or SSL.com, all three in the built-in list (a test
checks the names). The lane asked whether `webpki-roots` might enter the
lock (`notes\questions.md`, round seven, master-client); **the owner's
answer, 2026-11-06: yes**. The join is a union rather than a fallback
tried after a failure: one store, built once, covers both cases with no
second handshake, and keeps every system root, so a local or corporate
authority the system trusts is still trusted. On this PC the ROOT store
holds 58 roots for servers; joined, 147 (32 of the 121 built-in ones were
already held, 89 added). A root a system has removed may come back through
the list while Mozilla still carries it; Mozilla removes the roots it
distrusts, and a build takes the list's updates with the crate's.

**The error.** With the list built in, `system_roots()` fails only when
`SSL_CERT_FILE` names a bundle with no certificate ("no trusted root
certificates in SSL_CERT_FILE <path> (a PEM bundle, used alone); unset it
to use the system's roots and the built-in list"). A server whose
authority neither the system nor the list trusts is refused with
rustls's own words, `TLS: invalid peer certificate: UnknownIssuer`, as
before.

**The crate.** `webpki-roots` 1.0.9 (rustls's project) brings one lock
entry, itself: its one dependency, `rustls-pki-types`, is rustls's own and
already resolved. **Its licence is CDLA-Permissive-2.0** (the Community
Data License Agreement, permissive; round seven's question said MPL-2.0,
the crate's licence before 0.26). It asks one thing: whoever shares the
data makes the agreement's text available with it; it puts nothing on
results. The repository keeps no licence list for its crates (no
`deny.toml`, `about.toml` or third-party notice; `third_party/` holds the
vendored C libraries' own `COPYING`), so this ADR is where it is named. A
build given to others carries the roots compiled in; shipping the
agreement's text beside it (the crate's `LICENSE`) meets the condition.

The TLS path is tested against a rustls server on `127.0.0.1` with an
authority made by `rcgen` in the test: the request through a trusted
authority, a refusal for an authority not trusted (another key under the
same name: its signature fails), and a refusal for a certificate whose
names leave out the address asked for.

### 3. `listing_version()`: the contract between a server and a browser

The listing's `version` is the one string a server registers and a
browser filters or marks by, and both sides call
`mercs_master::listing_version()` for it. It carries what the handshake
refuses on (ADR 0143 §4, ADR 0114): the wire's protocol and the build
(`mercs_net::BUILD`, the version and the commit), as
`<version>-p<protocol>-<commit>[-dirty]`: `0.1.0-p22-80ea3683ab`. The
master accepts `^[A-Za-z0-9][A-Za-z0-9._+-]{0,31}$`; a character it would
refuse (a `MERCS_BUILD_ID` may hold any) becomes `_`, and a version over
32 characters ends instead in `h` and twelve hex digits of the build's
SHA-256, so two builds still differ. The archive's hash, the handshake's
third check, is not the build's to know; every player holds the same
Titanium archive, and a client with another is refused at the handshake
with its reason, as on the LAN. `ListedServer::joinable()` is the
browser's test.

### 4. Where the master is: one lever

`mercs_master::master_url()`: `MERCS_MASTER_URL` when set and not empty,
else `https://master.openmercs.com` (`DEFAULT_MASTER_URL`, the owner's
domain). The server's `--master on` and the browser both ask it, so one
lever moves both (a local `wrangler dev`, a test).

### 5. The dedicated server lists itself: `--master`

`mercs-server --master on|<url>` (in a `--config` file `master on` or
`master <url>`; `master off` leaves it off; a bare `master` is refused, as
for every option that takes a value). Off by default. The module
`mercs_server::listing`, on a thread of its own, never the match's:

- **Registers** once the host has published its first status: the name
  (control characters dropped, trimmed, at most 48 characters), the game
  port it binds, the mode (`melee`, or `team` for a team game), the map's
  id (`FRE2`, or the scene's), the pilot slots, the rules' name
  (`enhanced`, `classic`, `custom`), `listing_version()` and the
  certificate's fingerprint, with the players and state of the moment.
  The line says the id, the address the master saw and the interval.
- **Heartbeats** every `heartbeat_s` the master asks for (30 s), with the
  pilots seated, the map, the state (`lobby` with nobody seated, `playing`,
  `debrief` once the match is over) and `reached`: true when the
  status's new `connections` (every QUIC handshake completed since the
  start, counted on the match's thread) grew since the last heartbeat.
- **On a refusal**, by its code's `Action`: `not_found`,
  `address_changed` and `bad_signature` register again at once;
  `too_frequent`, `rate_limited`, `too_many_servers` and `registry_full`
  wait `Retry-After` (else the interval); a 5xx or a network error retries
  at the next interval (30 s before the master has named one), one line
  for a streak and one when it is heard again; `stale_timestamp` says to
  check the clock and retries; a heartbeat's other refusals (its players
  over the slots, say) retry at the next interval; `banned`, and a
  registration whose fields are refused, stop the listing with a line
  saying why. **The match runs on in every case.**
- **Removes itself** when the server stops: after `end` (the host stops
  once the match is over), `quit`, Ctrl+C. The full-screen console reads
  Ctrl+C as a key and stops as `quit` does. Under the plain console a
  Ctrl+C would end the process before any removal, so while the server
  lists itself the module takes the interrupt (Windows'
  `SetConsoleCtrlHandler`, Unix's `SIGINT` and `SIGTERM`): the first stops
  the host as `quit` does, the second ends the process at once; a console
  window closed waits up to 4.5 s of Windows' 5 for the removal. The
  removal has its own 5 s deadline, and the server's shutdown waits at
  most 8 s for it before going on (the entry then expires in 90 s).
- **Its state** is the status model's new `Listing` (ADR 0154 §3): `Off`,
  `Registering { master }`, `Listed { master, id, heartbeat_age_s }` or
  `Failed { master, error }`. `HostHandle::status()` fills it as of the
  moment it is read (the age), from the listing thread's cell, which the
  new `HostHandle::watch()` (a `HostWatch`: the status, the stop and that
  cell, for another thread) hands out. The full-screen console's match
  pane shows it below the build (`master: listed as 0fc53593, heartbeat
  12 s ago`) and `status` ends with it, the id in full; neither shows a
  line when the server does not list itself. Every line goes through
  `say!`, so the log file keeps them.

The bin's change is the option in its usage and one call
(`let _listing = mercs_server::listing::start(args, &handle)?;`), whose
guard removes the listing when `run` returns, on every path; the rest is
`listing.rs`, so lane `server-gui`'s move of the start path into the
library carries one line.

### 6. Found on the way: the Worker did not start under `wrangler dev`

`tools/master-server/src/index.ts` exported `PROTOCOL_VERSION`, and
workerd takes every named value the main module exports as an entrypoint:
`wrangler dev` failed with "Incorrect type for map entry
'PROTOCOL_VERSION'". The Vitest pool never starts the Worker that way, so
the 114 tests passed. The constant moved to `src/limits.ts`, and a test in
`test/smoke.test.ts` checks that the main module exports nothing but
entrypoints (its control, an `export const` put back, was caught). A
deploy starts the Worker in the same runtime and would most likely have
failed the same way. Under `wrangler dev` Miniflare sets
`CF-Connecting-IP` to the caller's own address (`127.0.0.1`), so a
loopback server registers and is listed at `127.0.0.1:<port>`; it also
passes on a `CF-Connecting-IP` the caller sends, which Cloudflare's edge
never does. And Miniflare downloads `request.cf`'s stand-in once from
`workers.cloudflare.com/cf.json` (kept in `node_modules/.mf/` for 30
days), so a local server's region is the machine's own continent. The
README's *Running it locally* says so.

## What waits (not this round)

**Built in round eight** ([ADR 0160](0160-through-the-hosts-router.md)):
the rendezvous socket, hole punching, STUN and the carrier-grade NAT check
below. Port mapping: built in round nine ([ADR 0162](0162-the-router-asked-to-forward-the-port.md)).

- **The rendezvous socket** (PROTOCOL.md's server steps 2 and 4, client
  step 3): a WebSocket client. No WebSocket crate is in the lock;
  `tungstenite` would be one (plus `sha1`, `data-encoding`, `utf-8`, ...),
  or a hand-rolled RFC 6455 client over this crate's connection (the
  upgrade with its key, masked frames, text, ping and close: a few hundred
  lines, the TLS stream already here). The server keeps it open while
  listed, reconnects with a fresh signed timestamp, and registers again on
  `not_found`.
- **Hole punching**: on a `punch` the server sends from its game port to
  the client's address. The port's socket belongs to quinn: the server's
  endpoint would open its NAT by starting a QUIC connection towards the
  client (an endpoint given a client configuration), or quinn would be
  handed a socket the server also sends raw packets on. The client's side
  needs its STUN address from the same socket it plays on, so it binds a
  `std::net::UdpSocket`, runs STUN on it, and hands it to quinn
  (`Endpoint::new` takes one).
- **STUN** (`stun.cloudflare.com:3478`): a binding request and its
  XOR-MAPPED-ADDRESS, about 100 lines with no crate.
- **Port mapping**: NAT-PMP/PCP is a few UDP messages to the gateway (no
  crate); UPnP-IGD (`igd-next` in the plan) is SSDP, HTTP and SOAP, which
  this crate's client could carry. Until then the listed port is the one
  the server binds, right only with a port forwarded by hand.
- **The carrier-grade NAT check**: the registration's `address` (the
  master's view, already in the server's line) against the router's
  external address and STUN's, as the plan describes.

## Consequences

- The browser (ADR 0158) takes `Master::from_env()?.list(&ListQuery {
  version: Some(listing_version()), .. })` on a thread of its own and
  `ListedServer::{socket_addr, fingerprint_bytes, joinable}`.
- A server built from a dirty tree lists a `-dirty` version, which only
  the same dirty build joins: as the handshake already refuses.
- `ServerStatus` gained `connections` and `listing`; `HostHandle` gained
  `watch()`, and `HostWatch` its `status`, `stop`, `stopping` and
  `listing`.

## Verification

- `cargo test -p mercs-master`: **30 passed**. The HTTP client against the
  loopback stand-in: a body by length, PUT and DELETE with an empty body
  (`Content-Length: 0`), a chunked body in 7-byte chunks with extensions
  and a trailer, a body to the close after a `100 Continue`, a redirect
  returned and not followed, a silent server timing out on the read
  (500 ms) and a server dripping a byte every 200 ms stopped by the whole
  exchange's deadline (3 s), a closed port, and five bad answers (not
  HTTP, a short body, two lengths, a bad chunk size, a body over the
  limit). TLS against a rustls server on 127.0.0.1 with an `rcgen`
  authority: trusted, an untrusted authority refused, a certificate for
  another name refused. The system's roots load on this PC (Windows'
  store). Every error code of PROTOCOL.md's table (read from the file)
  mapped to its status and action; the list's example, a field added
  later and an unknown state read; the registration and heartbeat bodies
  as written; PROTOCOL.md's signature test vector (its figures read from
  the file too); register, heartbeat and remove signed and checked by the
  stand-in with `sign::verify`, the timestamps strictly increasing; a
  base path signed with the call; a refusal's code, field and
  `Retry-After`; a proxy's 502 page as unexpected and transient; a master
  not there as a network error. `listing_version()` is this build's
  `0.1.0-p22-<commit>`, and other builds' versions (dirty, another
  protocol, characters the master refuses, one too long) are accepted
  and distinct.
- `cargo test -p mercs-server`: **47 passed, 0 failed** (58 ignored: the
  archive's, below). The listing's loop against a
  stand-in master that counts its calls: the registration's every field,
  a heartbeat `reached false`, then `players 1 reached true` once after a
  client's connection and never again, the removal last; `not_found` on
  the second heartbeat registers again and the removal names the new id;
  a master not there leaves a `Failed` state (`registering: no
  connection`) and the stop is prompt; `banned` gives up after one try;
  `too_frequent` waits its `Retry-After` and keeps its place (one
  registration). The status's facts (the state from the seats and the
  match's end, the mode, the rules), the name's bounds, the heartbeat's
  age, the option (`on`, a URL, a bad one, a config file's `master on`
  and `master off`, a bare `master` refused), and `status`'s and the
  pane's listing line.
- **Against the real Worker, locally** (`npx wrangler dev --ip 127.0.0.1
  --port 18787`; outputs in `<lane-scratch>\master-client
un-quit\`
  and `run-break\`, the driver `scripts\wrangler_run.py`): a release
  `mercs-server --bind 127.0.0.1 --port 47160 --map FRE2 --master
  http://127.0.0.1:18787 --plain` (MERCS_PRJ set) registered 0.4 s after
  wrangler was ready (`listed as 6c380f75... (the master sees 127.0.0.1;
  a heartbeat every 30 s)`) and `curl /v1/servers` listed it (`players`
  0, `lobby`, `version` `0.1.0-p22-b3f7c01cb1`, its fingerprint); a
  `mercs-bot` joined; the heartbeat 30 s after the registration made the
  list say `players` 1, `playing`, `last_reached_s` 1; `status` ended
  with `master: listed as 6c380f7587232cfae0887504a5660806, heartbeat 2 s
  ago`; `quit` printed `master: removed 6c380f75... from the list`, the
  server exited 0, and the next list was empty. Wrangler's log: one POST
  201, one PUT 200, one DELETE 200. A second run sent the server a
  Ctrl+Break (the plain console, a process group of its own) instead:
  `stopping (Ctrl+C)`, `removed ... from the list`, exit 0, the list
  empty. Every process (wrangler, workerd, the server, the bot) was killed
  with its tree after each run.
- The server's archive suite (`archive-one.sh ... mercs-server`, release,
  `--ignored --test-threads=1`, the archive's environment): **58 passed,
  0 failed**, so with the 47 above the server's tests are 105 of 105 (98
  last round, and this lane's seven).
- `tools/master-server`: `npm test` 115 passed (114 and the main
  module's exports), `npm run typecheck` clean.
- `cargo clippy --workspace --all-targets -- -D warnings` clean; `cargo
  fmt --all -- --check` clean; `linux-check.sh -p mercs-server -p
  mercs-master --all-targets` clean; `git diff Cargo.lock` shows the
  `mercs-master` entry and `mercs-server`'s three new edges alone. The
  architecture test passes with both entries in `authorised()`.
- Not run: `lane-sp-check.sh` (nothing on the simulation's path); a
  Ctrl+C by key under the plain console (Ctrl+Break, the same handler
  arm, was); the full-screen console with `--master` (its pane line is a
  unit test, and its Ctrl+C is `quit`'s path); a server whose master is
  unreachable outside the stand-in test; https to any public host (none
  may be contacted from here).
- **The amendment (2026-11-06, the list built in)**: `cargo test -p
  mercs-master`: **34 passed** (30, less the old roots test replaced, and
  five new). The built-in list loads (121 roots, ISRG Root X1, GTS Root R1
  and SSL.com's among them) and, joined to nothing (the bare container),
  is every root alone; an `rcgen` authority given as a system root joins
  it first, the built-in list after it unchanged; this PC's roots load and
  join the list, every system root kept and the overlap held once (58,
  121, 147); `SSL_CERT_FILE` is used alone (one root from its bundle) and
  a bundle with no certificate says so, naming the file; and the TLS path
  with the default roots refuses an `rcgen` authority on 127.0.0.1 that
  neither trusts, `TLS: invalid peer certificate: UnknownIssuer`, no
  request read. The three TLS tests before it pass unchanged. `git diff
  Cargo.lock` shows `webpki-roots` 1.0.9's entry (its one dependency
  `rustls-pki-types`, already there) and `mercs-master`'s new edge alone;
  the architecture test passes with `webpki-roots` in `mercs-master`'s
  entry; `linux-check.sh -p mercs-master -p mercs-server --all-targets`,
  workspace clippy and fmt clean. No public host was contacted.
  `lane-sp-check.sh` not run (nothing on the simulation's path).

## Amendment, 2026-12-08: co-op lobbies in the list, and the report relay beside it

Built and run locally under `wrangler dev` (no account, a stand-in for the
tracker); **nothing is deployed**. Registry protocol still 1, every addition
optional; the game's protocol stays 27 (nothing on the wire between game
peers moved).

- A registration may say `locked: true` (the host asks for a password); the
  list reads `locked` on every entry (false for an entry that never said).
  `Registration::locked` is sent only when true, and `Master::register`
  registers again without it when a master from before the field refuses it
  (`unknown_field`), so a locked server is then listed unmarked, as every
  passworded server was before. `Facts::locked` (the dedicated server's
  listing) is the status's `password`, so a passworded free-for-all or team
  game now carries the lock too.
- A co-op lobby registers as `mode` `coop` (`MODE_COOP`): the contract's
  scene as `map` (`lobby` before one is chosen), 4 `slots` (the commander
  and three), the pilots in, the preset as `rules`, the lock; it leaves the
  list while a mission is flown (`mercs_coop::CoopLobby::listing_facts`; the
  client's `coop_host` starts and ends the listing thread).
- A second route on the Worker, `POST /v1/reports`, takes the game's bug
  reports (ADR 0195's amendment); `GET /v1/admin/reports/{id}` hands the
  zip to the project. Both are in `tools/master-server/PROTOCOL.md`.
- The stale pin `lib.rs` kept (`-p26-` in the listing version's test) was
  moved to `-p27-`: the MercNet terrain merge made the protocol 27, and the
  test had not followed. Not this change's doing.
