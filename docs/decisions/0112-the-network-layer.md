# ADR 0112: The network layer: QUIC through `quinn`, and a hand-packed wire

- Status: **Built**, 2026-10-31, the foundations of the multiplayer plan's
  phase 3 in the new crate `crates/mercs-net`. **The transport is the
  owner's choice**: this ADR recommends QUIC with the spike's numbers and
  puts it as a question (`notes/questions.md`, the `net` lane).
- The plan: project notes, *The network
  model* and *Phase 3*. Multiplayer itself: [ADR 0107](0107-multiplayer-is-planned.md).
- The owner's answers it builds on (2026-10-31): QUIC through `quinn`,
  confirmed or overturned by a spike with numbers; an async runtime on the
  networking thread only; a player is a display name and a keypair the
  client makes on first run (no accounts); a Linux dedicated server from
  the start.

## Context

The plan makes the server authoritative and sends each client a filtered,
bit-packed view of the world: input up as datagrams at up to 60 a second,
snapshots down at 30, orders, chat and the lobby on reliable ordered
streams. It named QUIC (`quinn`) as the transport with a spike to confirm
it against a `netcode.io`-style UDP protocol, and estimated a visible Mech
at about 24 bytes in full and 8 to 12 as a delta.

None of this needs the simulation, and the simulation was being moved into
a new crate the same night, so the layer is a crate of its own that
depends on no simulation or client crate.

## Decision

1. **`mercs-net`** holds the wire and the transport, and nothing of the
   simulation: `bits` (the bit packer), `quant` (quantisation per field),
   `delta` (the snapshot's delta encoder), `msg` (the messages), `audience`
   (each message's recipients), `identity` (keys and certificates),
   `conditioner` (the link conditioner) and `transport` (QUIC). The wire
   types mirror what they carry; a later layer maps the simulation's types
   onto them. Its external dependencies are `quinn` 0.11.12 (with
   `quinn-proto` 0.11.19 named for a congestion controller's signature),
   `tokio` 1.53.3 (`rt`, `net`, `time`, `sync`), `ring` 0.17.14 and `rcgen`
   0.13.2, pinned exactly; the lock gained 29 external packages and moved
   none (`gpu-allocator` still names `windows 0.58.0`).
2. **The transport is QUIC through `quinn`** on a thread of its own with a
   current-thread `tokio` runtime; the game thread sees a synchronous API
   (send by connection, poll or wait for events). One connection per
   client: unreliable **datagrams** for input and snapshots, one
   **bidirectional stream** framed by length for everything reliable. TLS
   1.3 always; the server's self-signed certificate is pinned by its
   SHA-256 when the client knows it (from the listing or the LAN reply).
   The spike's numbers are below.
3. **Congestion control is CUBIC with a floor** (`Congestion::GAME`, the
   transport's default): `quinn`'s CUBIC, whose window never falls below
   64 KiB. Plain CUBIC throttled snapshot-sized datagrams badly (below):
   with the game's sending pattern its window sat at its initial 12,000
   bytes in every run, so 1,100-byte datagrams at 60 a second queued
   behind it. The floor covers a client's own stream (a 1,100-byte
   snapshot 60 times a second with up to a second of round trip) and
   leaves traffic above it to CUBIC. BBR removed the throttling too and
   did not throttle even at 480 a second, but `quinn` documents its BBR as
   "Experimental! Use at your own risk"; it is the alternative to try if
   the floor proves wrong. Why CUBIC's window never grew past its initial
   value (whether `quinn` counts a datagram-only sender as
   application-limited) is unread.
4. **Input crosses the wire losslessly.** The client predicts its own Mech
   with the input it sampled, so the server must step with bit-identical
   input. `msg::InputState` mirrors `ActionState` field for field and sends
   each axis's `f32` bits, with two-bit codes for the values a keyboard
   produces (`+0`, `+1`, `-1`; a `-0.0` goes in full, since the fingerprint
   tells it from `+0.0`). A tick equal to the one before costs one bit. The
   alternative, quantising on both sides, would halve an analogue stick's
   cost but only works if every path that predicts rounds first; lossless
   has no such trap. Measured: a keyboard pilot's packet is 12 to 48 bytes
   (1 to 10 frames unacknowledged), four analogue axes 28 to 209; at 60
   packets a second that is 0.7 to 2.9 KB/s and 1.7 to 12.5 KB/s. The plan
   estimated 3 to 4 KB/s; an analogue pilot on a long round trip exceeds it,
   which is the cost of losslessness, and the first thing to revisit if the
   upstream matters (quantise at the source, before prediction).
5. **Quantisation** per the plan: a position to a world unit (a
   centimetre) in 24 bits a axis, signed about the origin (±83.9 km);
   velocity in world units a second, 0.5 a step, 16 bits (±163.8 m/s);
   the legs' heading in 16 bits, torso yaw and pitch in 12 (wrapping),
   the gait phase in 8; flags as bits. Round-trip tests hold every field
   within half a step and check the ends, wrap and `NaN`.
6. **The delta encoder**: per actor, per field, against the last snapshot
   the client acknowledged (`DeltaSender`/`DeltaReceiver`, 32 snapshots
   kept; a client whose acknowledged baseline has gone gets a full view).
   An unchanged actor costs nothing, a changed one a 13-bit field mask and
   each changed field as a short signed difference when it fits and in full
   when not; an actor entering relevance goes in full and one leaving is
   removed by id. **Measured** with eight Mechs walking, running, turning
   and aiming for a minute at 30 Hz: **26 bytes** a Mech in full (27.4
   with its record header; the plan said about 24), **10.2** as a delta
   against the previous snapshot and **12.1** against one six back (150 ms
   of round trip); 2.5 to 2.9 KB/s for the eight before events, headers and
   the player's own status.
7. **Messages and recipients**: the handshake (protocol version, build,
   `MW2.PRJ`'s hash, display name, public key and proof; the server's
   welcome with the map, its `.MWM` hash, the packages' hashes and the
   `Launch` and `Ruleset` bytes of `encode_launch`/`encode_ruleset`; the
   client's ready; a refusal with a plain explanation for each reason),
   input, orders (`SimInput` without its `Viewer`, which is the client's
   own presentation), snapshots (with fire and impact events repeated until
   a snapshot carrying them is acknowledged, delivered once), chat and the
   lobby. `audience` builds each player's snapshot from their relevance set
   and nothing else, and the **recipient tests** assert that another Mech's
   heat, ammunition and internal damage never reach a client, section
   damage only the locked target's for a player who can see it, team chat
   only the team, and no byte any client receives carries another
   player's address or key (no wire type has a field for either).
8. **Identity**: the player's Ed25519 key (`ring`), kept as PKCS#8 on
   first run; the hello carries the public key and a signature over the
   TLS session's exported keying material, which proves the key without a
   round trip and cannot be replayed on another connection. The server's
   certificate (`rcgen`) is made on first run and kept.
9. **The link conditioner** (`latency`, `jitter`, `loss`, `reorder`,
   `reorder-delay`, `duplicate`, `seed`, from a string such as
   `latency=150ms,jitter=20ms,loss=2%,reorder=1%`) wraps every socket the
   transport makes, on what it sends and on what it receives, so a client
   alone can model its whole link; **every figure is per direction**.
   Jitter alone never reorders. The same socket serves the spike's other
   protocol. Tests measure it in virtual time (rates within 0.1 to 0.2 %
   over 200,000 packets, delays within the jitter) and through QUIC and a
   plain socket in real time.

## The spike

`cargo run --release -p mercs-net --example spike` (the full run, on the
owner's PC: Windows 11, 16 logical CPUs, loopback, other lanes building at
the same time). Both transports run on the same `ConditionedSocket` and a
tokio thread each, so the difference measured is the protocol's. **The
alternative** is what `netcode.io` plus a `reliable.io`-style ack header
puts on the wire: a prefix byte, a variable-length sequence number, a
16-bit ack and 32-bit ack field, the payload sealed with ChaCha20-Poly1305
and its 16-byte tag; its handshake has netcode's packets and sizes (a
1,078-byte request, a 308-byte challenge and response, a keep-alive),
resent every 100 ms until answered, without the connect token's crypto. It
has no congestion control and no reliable channel: the floor a hand-written
protocol starts from, not a finished one. The link conditioner is on the
client's socket, both directions, so "150 ms" is 75 ms each way and "2 %
loss" is 2 % each way.

**Connect time** (ms, median / 90th percentile): QUIC 0.85 / 0.94 on
loopback and 154.2 / 156.0 at 150 ms of round trip (one round trip); the
alternative 0.27 / 0.29 and 307.1 / 315.9 (netcode's two).

**Bytes on the wire**, a 40-byte payload 60 times a second one way, UDP
payload as the socket saw it (add 28 for IPv4 and UDP headers):

| | per packet | overhead | coming back, per packet |
| --- | --- | --- | --- |
| QUIC | 73.3 B | 33.3 B | 18.0 B of acknowledgements |
| netcode-style | 64.6 B | 24.6 B | none (no acknowledgement packets of its own) |

QUIC's overhead is 8.7 bytes a packet more, and on a one-way stream its
datagrams are acknowledged; in a game both directions carry traffic and
the acknowledgements ride on it. At 60 input packets a second the
difference is about 0.5 KB/s up.

**Round trip**, a 40-byte echo at 60 a second (ms):

| case | delivered | p50 | p90 | p99 | max |
| --- | --- | --- | --- | --- | --- |
| QUIC, loopback | 100 % | 1.17 | 2.03 | 18.34 | 29.59 |
| netcode-style, loopback | 100 % | 1.17 | 1.60 | 10.44 | 21.58 |
| QUIC, 150 ms, 2 % loss | 96.2 % | 153.9 | 154.8 | 156.7 | 176.1 |
| netcode-style, 150 ms, 2 % loss | 96.3 % | 153.7 | 154.5 | 156.8 | 167.5 |
| QUIC, + 20 ms jitter, 1 % reorder | 96.3 % | 160.1 | 179.5 | 215.1 | 241.6 |
| netcode-style, + 20 ms jitter, 1 % reorder | 96.2 % | 157.8 | 177.4 | 209.6 | 232.8 |

Delivery is the conditioner's (98 % squared is 96 %); the distributions
are the same within the noise of a shared machine (the loopback tails are
other lanes' builds). QUIC with the floor recorded 32 congestion events in
the 150 ms run and did not throttle.

**Does congestion control throttle datagrams?** The server streams to the
client at 150 ms and 2 % loss each way; one-way latency (ms; the
conditioner's 75 ms is the floor):

| case | delivered | p50 | p99 | max |
| --- | --- | --- | --- | --- |
| QUIC CUBIC, 300 B at 30/s | 98.0 % | 76.9 | 100.4 | 103.3 |
| QUIC CUBIC, 1,100 B at 60/s | 97.8 % | **859.2** | **1,956** | 1,990 |
| QUIC CUBIC, 1,100 B at 480/s | **15.5 %** | 1,999 | 4,487 | 4,623 |
| QUIC BBR, 1,100 B at 60/s | 97.9 % | 76.9 | 80.8 | 104.0 |
| QUIC BBR, 1,100 B at 480/s | 98.2 % | 76.1 | 77.7 | 79.2 |
| QUIC CUBIC + 64 KiB floor, 1,100 B at 60/s | 97.9 % | 76.9 | 85.3 | 98.1 |
| QUIC CUBIC + 64 KiB floor, 1,100 B at 480/s | 95.2 % | 1,476 | 2,522 | 2,562 |
| netcode-style, 1,100 B at 60/s | 97.8 % | 76.7 | 88.2 | 124.8 |
| netcode-style, 1,100 B at 480/s | 98.2 % | 75.9 | 77.3 | 78.2 |

So **yes**: `quinn`'s default CUBIC holds unreliable datagrams back (they
queue in the send buffer, and the oldest are dropped when it fills) at a
rate a game reaches. The floor (or BBR) removes it at the game's rates;
480 a second of 1,100 bytes (4.2 Mbit/s to one client) is above anything a
client is sent and shows the floor handing excess back to CUBIC. A quick
run earlier showed the same shape with a smaller delay for plain CUBIC at
60/s (p50 122 ms), so the size of the effect varies between runs; its
presence did not.

**CPU.** Process CPU is read from Windows' per-process times (15.6 ms
ticks), so only long windows mean anything. The 60-a-second echoes cost
both transports alike, 22 to 34 ms of CPU a second for the whole process,
most of it the harness's own polling loop. An idle connected pair cost
under one tick a second either way. Flooding 40,000 40-byte datagrams one
way cost QUIC 31 ms (0.8 ms a thousand) and the alternative 703 ms (17.6 a
thousand): QUIC packs many small datagrams into each UDP packet when they
queue, while the alternative makes one sealed packet and one system call
per datagram. Neither is a cost that matters at a game's packet rates.

**Windows.** A newly made socket answers `WouldBlock` until tokio has seen
its first readiness event; the conditioned socket waits for writability
instead of dropping (the first version lost every first packet that way,
which hung the alternative's handshake). Not seen in these runs but known
of Windows: an ICMP port-unreachable from an earlier send comes back as a
receive error (`WSAECONNRESET`) on a UDP socket; `quinn-udp` deals with it
for QUIC, and a hand-written protocol would have to. Nothing else
Windows-specific showed.

**Recommendation: QUIC.** At equal latency it costs about 9 bytes a packet
more, and buys one-round-trip connects, TLS 1.3 with the certificate
pinning and the identity proof built on it, reliable ordered streams for
orders, chat and the lobby (which the alternative would need written),
connection migration, and a maintained stack, provided its congestion
controller is given the floor. The alternative is cheaper per packet and
needs no async runtime, and everything else would be ours to write and
secure. **This is the owner's choice**, put as a question with these
numbers; the crate is built on QUIC's shape either way (datagrams plus one
reliable stream, behind a synchronous API).

## The Linux server

The crate passes `cargo check --target x86_64-unknown-linux-gnu`, but not
as it stands: `ring` compiles C in its build script and there is no gcc
here. What works is LLVM's clang with `ring`'s own no-libc mode, which its
build script uses for wasm and musl targets:

```sh
export CC_x86_64_unknown_linux_gnu="C:/Program Files/LLVM/bin/clang.exe"
export AR_x86_64_unknown_linux_gnu="C:/Program Files/LLVM/bin/llvm-ar.exe"
export CFLAGS_x86_64_unknown_linux_gnu="-ffreestanding -nostdlibinc -DRING_CORE_NOSTDLIBINC=1"
```

Without the flags clang stops at `assert.h` (no Linux sysroot); without
`-ffreestanding` at `stdlib.h` through `immintrin.h`. These are not put in
a `.cargo/config.toml`: its `[env]` would apply on a Linux build machine
too and point it at a Windows path. A *linked* Linux binary still needs a
Linux linker and C library, so the dedicated server is built on Linux (or
in WSL, or with `cargo zigbuild`); checking from Windows is what the
above gives. A pure-Rust TLS provider (`rustls-rustcrypto`) would remove
the C entirely, but it is young and not needed for this.

## Time, interpolation and LAN discovery

Built by the `net2` lane (2026-10-31) in three modules of the crate, none
wired to the simulation yet.

- **`clock`**: `ServerClock` estimates the server's tick as the best
  (least delayed) snapshot arrival of a 3 s window plus half the smallest
  round trip there, and runs the client's own inputs ahead of it by half
  the smoothed round trip, **one frame** (16.7 ms: an input sampled at a
  frame must cover every tick the server steps before the next frame;
  without it half the ticks were repeated even on a clear link), twice the
  round trip's mean deviation and 8 ms. Both clocks follow their targets
  by running up to 10 % fast or slow and never run backwards; one more
  than 250 ms behind jumps forward. `InputQueue` is the server's late
  rule: the last input repeated with its one-shot presses (alpha strike,
  next group, group fire, assign) cleared, and a press in an input that
  arrives too late carried to the next tick stepped. Tick length 5,494 µs,
  `mercs_app::SIMULATION_STEP_MICROSECONDS` mirrored. In virtual time
  through the conditioner (150 ms round trip, 20 ms jitter, 2 % loss and
  1 % reordering each way, four seeds): within 2.7 ticks of the server, no
  tick repeated in 30 s, inputs arriving 54 to 57 ms before their tick; a
  route going from 150 to 300 ms and then to 40 ms: within 3.6 ticks, at
  most 0.33 % of ticks repeated once settled, never backwards.
- **`interp`**: `Interpolator` draws others behind the stream's best
  arrival line by `max(100 ms, 2 snapshot intervals + the 98th-percentile
  arrival spread)`, at most 300 ms; positions and velocities linearly,
  angles the short way round, the gait phase cyclically (over a long gap
  the rate before it chooses the whole turns), discrete fields stepping
  at the next snapshot. A gap is extrapolated 100 ms along the velocity
  and the angles' rates, then held. An actor absent from a snapshot stops
  being drawn when the render tick reaches it and is never extrapolated
  past it. Measured: 100 ms exactly on a clear link; 102 to 138 ms on the
  bad link above with 99.9 to 100 % of frames interpolated, positions
  within 1.1 cm and angles within 0.0012 rad of the truth; 173 to 181 ms
  with 60 ms of jitter.
- **`discovery`** and **`book`**: the query is broadcast on UDP 47199
  (`255.255.255.255`) and sent to the IPv6 link-local group
  `ff02::4d57:324d`, padded to 200 bytes so no reply (at most about 165)
  amplifies it; a server answers only private, link-local and loopback
  addresses, at most 8 times a second each, with its name, map, mode,
  players and slots, rules preset, protocol and build, game port and
  certificate fingerprint, and sends nothing unasked; the browser queries
  only while ticked, every 3 s, lists a server once however many of its
  addresses answer (IPv4 preferred) and drops one silent for 10 s.
  Servers on one machine share the port (`SO_REUSEADDR` through
  `socket2` 0.6.5, the version already locked for `tokio`; the lock gained
  one dependency edge). Direct connect reads `host[:port]` with 47100 by
  default, pins the fingerprint the book knows, records it on first use
  and refuses a changed certificate until it is forgotten; the book is a
  tab-separated UTF-8 file of 20 recent servers and the favourites.

## Two machines

`examples/netprobe.rs` (2026-10-31, the `net2` lane): `serve` answers
QUIC on UDP 47100 and discovery on 47199 and echoes every probe datagram
at the size it asks for; `measure` takes 20 connect times and then echoes
at 60 packets a second for 20 s in three shapes (40 bytes both ways, 1,100
both ways, 40 up and 1,100 down), the far end counting what arrived so
loss is split by direction; `echo` connects out and has the *server* run
the same measurement against it; `find` runs the LAN browser. Between the
owner's PC (192.168.7.141, wired, Windows 11, 16 threads) and the R2
(192.168.7.224, Wi-Fi, i7-6700T), both quiet apart from other lanes'
builds on the PC.

**Connect** (QUIC and TLS 1.3, ms): PC to R2 clear, 20 of 20: min 5.13,
median 7.20, p90 14.52, max 22.81. With the conditioner on the PC (75 ms,
20 ms jitter, 2 % loss, 1 % reorder each way), 10 of 10: 131.0 / 135.9 /
139.0 / 141.7.

**Round trip at 60 packets a second** (ms; "lost up" is from the
measuring end):

| measured from | link | shape | echoed | lost up | lost down | min | p50 | p90 | p99 | max |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| PC | clear | 40 B both ways | 100 % | 0 | 0 | 2.93 | 5.39 | 16.24 | 20.08 | 25.53 |
| PC | clear | 1,100 B both ways | 100 % | 0 | 0 | 3.00 | 5.47 | 13.84 | 20.62 | 41.30 |
| PC | clear | 40 up, 1,100 down | 100 % | 0 | 0 | 2.93 | 5.25 | 15.67 | 20.83 | 35.04 |
| R2 | clear | 40 B both ways | 100 % | 0 | 0 | 2.03 | 4.78 | 14.53 | 19.98 | 49.99 |
| R2 | clear | 1,100 B both ways | 100 % | 0 | 0 | 2.52 | 6.09 | 15.05 | 19.97 | 32.24 |
| R2 | clear | 40 up, 1,100 down | 100 % | 0 | 0 | 2.59 | 7.42 | 16.35 | 19.42 | 31.43 |
| PC | conditioned on the PC | 40 B both ways | 96.6 % | 1.42 % | 2.03 % | 120.6 | 166.3 | 184.2 | 221.4 | 246.2 |
| PC | conditioned on the PC | 1,100 B both ways | 96.0 % | 1.42 % | 2.62 % | 120.5 | 164.6 | 185.6 | 203.8 | 237.8 |
| PC | conditioned on the PC | 40 up, 1,100 down | 96.0 % | 1.83 % | 2.21 % | 125.8 | 167.3 | 186.8 | 210.5 | 242.8 |
| R2 | conditioned on the R2 | 40 B both ways | 95.9 % | 1.50 % | 2.62 % | 132.3 | 177.1 | 200.3 | 230.3 | 250.8 |
| R2 | conditioned on the R2 | 1,100 B both ways | 95.3 % | 2.08 % | 2.72 % | 133.6 | 177.6 | 200.2 | 217.6 | 264.2 |
| R2 | conditioned on the R2 | 40 up, 1,100 down | 96.0 % | 2.00 % | 2.04 % | 133.7 | 176.0 | 197.6 | 217.1 | 267.3 |

The real link adds 5 to 7 ms at the median and a tail to about 20 ms at
p99 (Wi-Fi), and **loses nothing**: 7,200 clear probes, none lost either
way, QUIC recording no lost packet. Snapshot-sized datagrams cross as
well as input-sized ones (no fragmentation, no throttling under the
congestion floor). Under the conditioner the loss is the conditioner's (2 %
each way, 96 % echoed) and the round trip its 150 ms plus jitter plus the
link; the R2's conditioned runs sit about 10 ms above the PC's, not
explained (its timers or its Wi-Fi under the conditioner's bursts).

**Discovery.** From the PC, the R2 answered within 62 ms of the first
query, on IPv4 broadcast **and** the IPv6 group (from
`fe80::9534:3b9e:78fb:3fb3`), listed once; later replies took up to 188 ms
(the R2's Wi-Fi). From the R2, the PC's server **was not found, and the
R2 could not connect to it** (QUIC timed out): Windows on the PC had made
per-program **Block** inbound rules for `netprobe.exe` (and for the test
executable `mercs_net-*.exe`) when they first listened with nobody at the
desk to answer its prompt, and a program's Block rule overrides the
owner's port rule for 47100-47199. The R2's queries do reach the PC: a
Python listener on UDP 47197 received both its broadcasts and its unicast
queries. So the R2-to-PC direction was measured with the roles reversed
(`echo`: the PC connects out, the R2 measures); a server on the PC and
discovery of it from the R2 wait for the owner to remove those rules. The
game's own server executable will meet the same prompt the first time it
listens on a new path; the rule to allow is per program, or the prompt
answered at the desk.

**Again**, from the worktree (`ssh <test-pc>` reaches the R2; the remote
shell is `cmd.exe`):

```sh
<lane-tools>/with-lock.sh build -- cargo build --release -p mercs-net --example netprobe
P=<build-targets>/net2/release/examples/netprobe.exe   # with-lock.sh build: the lane's target dir
ssh <test-pc> "if not exist C:\OpenMercs\net\net2 mkdir C:\OpenMercs\net\net2"
tar -C "$(dirname $P)" -cf - netprobe.exe | ssh <test-pc> "tar -xf - -C C:\OpenMercs\net\net2"
# The R2 serves; an SSH session held open keeps it alive (it exits after --seconds):
ssh <test-pc> "C:\OpenMercs\net\net2\netprobe.exe serve --port 47100 --discovery-port 47199 --seconds 600" &
ssh <test-pc> "C:\OpenMercs\net\net2\netprobe.exe serve --port 47101 --discovery-port 47198 --seconds 600 --name R2-conditioned --link latency=75ms,jitter=20ms,loss=2%,reorder=1%" &
$P find --seconds 7                                   # the PC finds the R2
$P measure 192.168.7.224:47100 --fingerprint <hex from find> --seconds 20 --connects 20
$P measure 192.168.7.224:47100 --seconds 20 --connects 10 --link latency=75ms,jitter=20ms,loss=2%,reorder=1%
$P echo 192.168.7.224:47100 --measure-seconds 20     # the R2 measures, table in its output
$P echo 192.168.7.224:47101 --measure-seconds 20     # the same, conditioned on the R2
# Once the PC's netprobe Block rules are gone, the other way round:
$P serve --port 47100 --discovery-port 47199 --seconds 600 &
ssh <test-pc> "C:\OpenMercs\net\net2\netprobe.exe find --seconds 7"
ssh <test-pc> "C:\OpenMercs\net\net2\netprobe.exe measure 192.168.7.141:47100 --seconds 20 --connects 20"
# Afterwards, on the R2: wmic process where "name='netprobe.exe'" get ProcessId,CommandLine, then taskkill /PID <pid> /F
```

A server started with PowerShell's `Start-Process` from an SSH session is
ended with the session, hence the held sessions.

## The server and its bots

Built by the `server` lane (2026-10-31) in a new crate, `crates/mercs-server`
(path dependencies only: `mercs-app`, `mercs-assets`, `mercs-campaign`,
`mercs-net`, `mercs-session`, `mercs-sim`; its entry in the architecture
test), with two binaries, `mercs-server` and `mercs-bot`.

- **`host`**: one match's `Session` (ADR 0111, `net_game::assemble` from
  the match's settings alone, the levers sealed, and a `levers::Seal` held
  on the match's thread for its life) stepped at
  `mercs_app::SIMULATION_STEP_MICROSECONDS` on a thread of its own; nothing
  async (the transport keeps its own thread). Each step is due at `start +
  n` ticks; one begun more than a tick late is an **overrun**, and a host
  more than 250 ms behind drops the time. Between steps the thread takes
  the transport's events and sleeps **at most a millisecond**: the
  transport's channel waits at the system timer's resolution, 15.6 ms on an
  idle Windows, and the R2 at first stepped in bursts of three (113
  overruns a second at a mean step of 0.55 ms) until it slept on the
  thread's own high-resolution timer. Per client: the hello against
  `HandshakeTerms` and the identity proof against the connection's keying
  material, a refusal with `RefuseReason::explain` and the connection
  closed a second later; **a pilot slot, or else a watcher's place** (no
  Mech, the first pilot's picture, no private state; seven by default),
  or else `Full`; the ready against the map and packages; an `InputQueue`
  begun at the pilot's first input packet (the slot idle until then);
  orders applied before the step of the tick they carry, or the next step
  when late. At 30 Hz: the runtime's picture once, each client's relevance,
  `audience::snapshot_for`, the events since the last snapshot taken into
  the client's `EventResend`, and the datagram. A line of figures a second
  (UTF-8): ticks, overruns, dropped time, step time, the share of the
  second the match's thread was awake (**busy**), pilots and watchers,
  bytes each way, snapshots, inputs on time, repeated and late.
- **`world_view`**: every read of `MissionRuntime` and every call that
  steps the session, so the pilots work (`runtime.pilots`) lands in one
  file. **One pilot slot** until the session steps one input per pilot.
- **`bot`** and `mercs-bot`: connect (pinning the fingerprint, or found by
  LAN discovery, `--find`), the hello with a fresh identity, the ready;
  then a frame every 16.7 ms: input stamped at `ServerClock`'s input tick
  from a recorded flight's actions (its tick 0 the first stamped, looped),
  every unacknowledged tick resent, the flight's orders on their tick,
  every snapshot decoded, events delivered once, others interpolated; a
  line a second of bytes up and down, snapshots and gaps, events, ticks the
  server repeated, how far ahead the server holds its inputs, frames
  extrapolated or held, round trip and lead. `--count` bots start a second
  apart.
- **The wire, one addition (protocol 2)**: `Snapshot::input_repeats`, how
  many ticks the server has stepped with the pilot's last input repeated.
  `input_ack` cannot say it: the server acknowledges the newest tick it
  **holds** or stepped with the pilot's own input, so a hole a later input
  covers never shows. In the loopback tests the bot hears the server's count
  exactly (6 of 6 in one run, 4 of 4 in another).

**What the server reads, and what it approximates.** Actors are the
player's Mech and every AI actor with a world handle (Mechs, vehicles,
emplacements, craft), by that handle, the id shots and locks already
carry; moving scenery is not sent. Public state: position, a velocity
measured over the last step, leg heading, the torso's articulation (yaw
against the legs, pitch), flags (jets lit, shut down, fallen, destroyed)
and two bits a section of visible damage. **Approximated**: the `class` is
the chassis's raw actor class (the launch's table of what to draw is a
later layer's); the gait **phase is 0** (the walk cycles are the client's
presentation and the simulation keeps none); **relevance is range**,
every actor within 1,750 m of the pilot's Mech (the recovered sensor
model's slant limit for the nearest contact,
`PLAYER_CONTACT_SLANT_LIMIT`), the nearest 32, plus the locked target:
the runtime keeps no per-observer contact list to read, and there is no
occlusion and no radar option; a fire event is aimed 1 km along the
shot's line, and an impact's kind is its effect's number. The private
state is the pilot's heat, rounds per bin, each weapon's cycle, armour
front and rear and structure per section; the pane each section's armour
and structure as fractions. The welcome's map is the scene and its
`mwm_hash` zero (a scene of the archive, which the hello's hash covers);
the build is `openmercs <version>`.

**The loopback** (`crates/mercs-server/tests/loopback.rs`, archive tests
in release, one at a time). A net game on bet1scn1 under Enhanced's rules;
the bot flies the standard run's Catapult (`bet1scn1-enhanced.flight.json`,
with a `TargetNext` added at 5 s: its own `TargetNearest` at 9 s finds no
enemy in reach yet) for 45 s, clear and at `latency=75ms,jitter=10ms,loss=2%`
on the bot's socket (each way, 150 ms round trip). Both cases: every
snapshot the bot decoded is the one the server sent, field for field, its
positions within 0.500 cm of the server's truth; the interpolated picture
against the truth at the tick drawn is within 0.58 to 0.60 cm at p99 (max
1.36 to 1.55, 6.5 actors a snapshot); every tick stepped with the bot's
input was stepped with the input stamped for it, bit for bit, and every
repeated tick with the last input and its one-shot presses cleared; the
pilot's private state was only ever its own Mech's and the pane only its
locked target's (in 1,191 to 1,198 snapshots); all 30 of its own shots and
60 events in all delivered once.

| case | ticks stepped with its input | repeated | snapshots | down | up | bytes a snapshot |
| --- | --- | --- | --- | --- | --- | --- |
| clear | 8,178 | 0 | 1,349 | 5.44 KB/s | 2.81 KB/s | 116 |
| 150 ms, 2 % loss | 8,134 to 8,135 | 4 to 6 (0.05 to 0.07 %), each late | 1,325 | 5.57 KB/s | 3.03 KB/s | 121 |

A second client watched: 240 snapshots, the pilot's Mech in every one,
never a private state or a pane; a third was refused as full ("The server
is full. 1 pilot slot(s) and 1 watcher place(s), all taken") and one with
another archive as such.

**Two machines** (2026-10-31): `mercs-server --bind 0.0.0.0` on the R2
(i7-6700T, 8 threads, 8 GB, Wi-Fi), bots on the owner's PC (wired)
connecting out to it; bet1scn1, Enhanced, the Catapult, 30 snapshots a
second; each bot 60 s with the same flight. The PC found the server by LAN
discovery in 102 to 287 ms, on IPv4 broadcast and the IPv6 group both; the
first try took the IPv6 group's reply, a link-local address, and QUIC to
it timed out (not explained; discovery now waits up to a second for the
IPv4 reply). QUIC connected in 4.3 to 17.6 ms clear and 154 to 157 ms
conditioned. The server's archive and the PC's hash the same
(`1f4410c0...`).

| run | clients | ticks/s | overruns | step mean / max | busy | server up / down | pilot down / up | a watcher's down / up | snapshots missed | ticks repeated |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| no client | 0 | 182.0 | 0 | 0.72 / 1.3 ms | 13.5 % | | | | | |
| one bot, clear | 1 | 182.0 | 470 | 0.89 / 58.9 ms | 16.7 % (max 88) | 2.95 / 5.18 KB/s | 5.11 / 2.84 KB/s | | 0 | 0 |
| one bot, 150 ms, 2 % | 1 | 182.0 | 18 | 0.70 / 50.5 ms | 13.3 % (max 25) | 3.10 / 6.29 KB/s | 6.25 / 3.09 KB/s | | 33 of 1,794 | 3 (late) |
| nine bots, clear | 1 pilot, 7 watchers, 1 refused full | 182.0 | 70 | 0.59 / 83.0 ms | 11.4 % (max 33) | 20.9 / 31.2 KB/s | 6.16 / 2.87 KB/s | 3.50 to 3.57 / 2.51 to 2.54 KB/s | 0 | 1 |
| eight bots, 150 ms, 2 % | 1 pilot, 7 watchers | 182.0 | 48 | 0.64 / 89.5 ms | 12.4 % (max 37) | 20.5 / 37.3 KB/s | 6.86 / 3.09 KB/s | 4.24 to 4.44 / 2.52 KB/s | 29 to 39 a bot | 4 (late) |

Busy is the match thread's share of each second awake, in per cent of one
thread (of the R2's eight); step times are the session's step alone, the
mean over the seconds with every client in. Windows' own CPU time for the
process (`Get-Process`) read 0.5 to 4.3 % of a thread over the same
minutes: it samples at the 15.6 ms tick and misses most of a thread that
wakes for a millisecond, so it is not the figure to trust. Working set 122
to 130 MB. The server never fell 250 ms behind and held 182.0 ticks a
second in every run. **Its overruns are the simulation's long steps**:
single steps of 14 to 89 ms (the relief's tiles built on demand as the
Mech walks, the step-stall line's known cause), and in the first run one
five-second stretch whose mean step rose to 2 to 4.8 ms (busy 67 to 88 %),
not seen again. The bandwidth: a pilot **5.1 to 6.9 KB/s down** with 6.5
actors in reach, events, its own status and its target's pane (the
estimate: 5 to 7 for eight Mechs) and **2.8 to 3.1 up** (3 to 4; a
keyboard flight); a watcher 3.5 to 4.4 down. A watcher's 2.5 KB/s up is
all acknowledgement, an empty input packet every frame, each a QUIC
packet of its own; a client with nothing to send could acknowledge at the
snapshot rate instead.

**Again**, from the worktree (the remote shell is `cmd.exe`):

```sh
<lane-tools>/with-lock.sh build -- cargo build --release -p mercs-server --bins
R=<build-targets>/server/release        # with-lock.sh build: the lane's target dir
ssh <test-pc> "if not exist C:\OpenMercs\net\server mkdir C:\OpenMercs\net\server"
tar -C $R -cf - mercs-server.exe mercs-bot.exe | ssh <test-pc> "tar -xf - -C C:\OpenMercs\net\server"
# The R2 serves; a held SSH session keeps it alive (it exits after --seconds):
ssh <test-pc> "C:\OpenMercs\net\server\mercs-server.exe --prj \"C:\OpenMercs\package\game\Program Files\Activision\Mercenaries Titanium\MW2.PRJ\" --bind 0.0.0.0 --port 47100 --discovery-port 47199 --seconds 1380 --name R2-server" > r2-server.log &
F=tools/perf/standard-run/bet1scn1-enhanced.flight.json
export MERCS_PRJ="/path/to/your/Titanium/MW2.PRJ"
$R/mercs-bot.exe --find 7 --flight $F --seconds 60
$R/mercs-bot.exe --find 7 --flight $F --seconds 60 --link latency=75ms,jitter=10ms,loss=2%
$R/mercs-bot.exe --find 7 --flight $F --seconds 60 --count 9
$R/mercs-bot.exe --find 7 --flight $F --seconds 60 --count 8 --link latency=75ms,jitter=10ms,loss=2%
# Afterwards, on the R2, every process started there, by its command line:
ssh <test-pc> "wmic process where \"CommandLine like '%OpenMercs\\\\net\\\\server%'\" get ProcessId,CommandLine"
ssh <test-pc> "taskkill /PID <pid> /F"
# The loopback tests, on one machine:
MERCS_PRJ=... cargo test --release -p mercs-server --test loopback -- --ignored --test-threads=1 --nocapture
```

The bots on the PC bind the wildcard to connect out and to broadcast
discovery's query; nothing on the PC listened.

### Several pilots (2026-10-31, the `server2` lane)

With phase 2 merged (`MissionRuntime::pilots`, `Session::step_pilots`,
`net_game::assemble_pilots`), **the host seats a pilot slot for each of
the session's pilots**: `mercs-server --pilots N` (or `max`, every Mech
spawn the scene has, at most `MAX_PLAYERS`, 16) assembles the match with
the scene's first N Mech spawns as pilots, the first flying `--mech` and
the others the Mechs the scene gives them. A step is `step_pilots` with
one input per slot from its `InputQueue` (a slot nobody flies is idle);
an order is `Session::apply_input_for(pilot, ..)`, and the lance's
commands refuse every pilot but the first. Every pilot's Mech is an
actor by its `shot_source(p)`; each client's snapshot is built from its
own pilot: its Mech's private state only, its own locked target's pane,
relevance around its own Mech. A client past the slots watches the first
pilot as before. The per-second line gained **relief tiles**, the ground
relief's tiles the steps built on demand that second
(`Stepped::relief_tiles_built`).

**Which scenes seat how many** (`which_scenes_seat_how_many_pilots`, all
108 mission scenes assemble): lut1scn1 17, lut4scn1 12, wol3scn1 and
wol5scn1 11, six scenes 10, ... bet1scn1 **4** (the pilots lane's test seated
two of them), and 42 scenes 1 (the 40 `mis*` scenes among them).
A pilot past the first takes an AI Mech's spawn: on bet1scn1 the four
stand 104 to 1,856 m apart (the first 1,693 m from the second). Every
actor of `MECH_CLASS` counts, `bodyarmr` (battle armour, by its name) on
lut1scn1 and lut4scn1 among them.

**The loopback, several pilots** (`tests/loopback.rs`, bet1scn1, Enhanced,
45 s, each bot a standard run of its own: `bet1scn1-enhanced` with the
added `TargetNext`, then `classic-rules`, `lut4scn1-classic-rules`,
`enhanced`). Every pilot passes the one pilot's checks in its own slot:
every snapshot decoded as sent, positions within 0.500 cm of the truth,
every tick stepped with the input stamped for it or the last repeated by
the late rule, its own Mech's private state and nothing else's in every
snapshot, a pane exactly when it is locked on a target in view, every
shot of its own delivered once, and **the repeats the bot hears equal
the server's, pilot by pilot**.

| case | ticks stepped each | repeated (heard alike) | down KB/s | up KB/s | actors | bytes a snapshot | interpolated p99 |
| --- | --- | --- | --- | --- | --- | --- | --- |
| two, clear | 8,129 | 0, 0 | 5.43 to 5.49 | 2.82 | 5.7 to 6.5 | 119 to 121 | 0.67 to 0.70 cm |
| two, 150 ms, 2 % | 7,948 to 7,952 | 3, 3 | 5.72 to 5.78 | 3.03 to 3.04 | 5.7 to 6.5 | 127 to 128 | 0.60 to 0.61 cm |
| four, clear | 8,133 to 8,139 | 0 to 2 | 5.01 to 5.84 | 2.80 to 2.83 | 5.0 to 6.5 | 103 to 130 | 0.35 to 0.49 cm |
| four, 150 ms, 2 % | 8,085 to 8,090 | 5 to 7 | 5.28 to 6.19 | 3.03 | 5.1 to 6.5 | 111 to 141 | 0.70 to 0.74 cm |

What passed between pilots: each saw every other within 1,750 m in every
snapshot (the pilots 1,793 to 1,856 m apart in some or none); pilot 0's
Mech struck pilot 3's once in each four-pilot run (an impact event; the
laws between pilots are the per-pilot laws lane's). On bet1scn1 the
third pilot (and in one run the fourth) never held a lock: its flight's
`TargetNearest` and `TargetNext` found nothing, so the pane's check asks
a pane only of a pilot who locked.

**Two machines, several pilots** (the server on the R2, bots from the PC,
60 s each, a fresh server per run, discovery off, `--server` and
`--fingerprint`):

| run | pilots | ticks/s | overruns | dropped | step mean / max | busy | server up / down | a pilot's down / up | snapshots missed | ticks repeated (server = bot) | relief tiles |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| bet1scn1, clear | 4 of 4 | 180.8 | 586 | 502 ms | 1.24 / 71.5 ms | 23.6 % (max 100) | 11.5 / 22.7 KB/s | 5.38 to 6.05 / 2.83 to 2.86 KB/s | 0 | 0 | 4,033 |
| bet1scn1, 150 ms, 2 % | 4 of 4 | 180.9 | 554 | 498 ms | 1.11 / 68.5 ms | 22.9 % (max 88) | 12.3 / 23.6 KB/s | 5.61 to 6.33 / 3.09 KB/s | 32 to 41 a bot | 10 (4, 3, 2, 1: each heard exactly) | 4,050 |
| lut4scn1, clear | 12 of 12 | 181.5 | 205 | 246 ms | 1.19 / 30.3 ms | 23.7 % (max 100) | 34.3 / 95.7 KB/s | 7.45 to 8.07 / 2.84 to 2.88 KB/s | 0 | 2 (1, 1: heard exactly) | 4,367 |

QUIC connected in 4.9 to 19.7 ms clear and 152 to 161 ms conditioned.
Before anyone joined, the four or twelve idle slots stepped at 0.6 to 1.3
ms a step (busy 12 to 25 %; one slot's was 0.72 ms, 13.5 %). The steps
are the simulation's, and **the long ones are the relief built on
demand**: every second whose mean step passed 2 ms built 220 to 620
tiles, and two or three such seconds a run put the host 250 ms behind,
so it dropped that time once or twice a run (and 0.68 to 0.70 s at the
first step, which builds the first 305 to 518 tiles). The bandwidth
held to the one pilot's: 5 to 6.3 KB/s down a pilot with four, 7.5 to
8.1 with twelve (more actors in reach), 2.8 to 3.1 up.

**Found: a dropped second freezes every bot's picture.** After the host
drops time, each bot's interpolation draws every actor held for the rest
of the run (R2, run 1: 1,453 of 1,797 snapshots ignored, 17,406 actor
draws held; loopback, four clear: about 1,040 of 1,350 ignored). In
`mercs_net::interp::Interpolator::push`, a snapshot older than the render
tick less two intervals returns **before** it reaches the arrivals and
`render.retarget`, so once the stream falls 45 ticks behind the render
clock nothing steers the clock back, and every later snapshot is too
old. The input side recovers (the server held about 50 ticks of the bot's
input for three seconds, then 3 to 8 again). Not changed here: the fix belongs
to the interpolation (feed the arrivals before the age check, or
re-anchor when every snapshot for a second is too old). The loopback's
interpolated p99 above is over the draws that interpolated.

**Again** (the binaries as above, into `C:\OpenMercs\net\server2`; a
script of the PC's side is `<lane-scratch>\server2\r2run.sh <tag>
<scene> <pilots|max> <bots> <seconds> [link]`):

```sh
F=tools/perf/standard-run
ssh <test-pc> "C:\OpenMercs\net\server2\mercs-server.exe --prj \"C:\OpenMercs\package\game\Program Files\Activision\Mercenaries Titanium\MW2.PRJ\" --scene bet1scn1 --pilots 4 --bind 0.0.0.0 --port 47100 --discovery-port 0 --seconds 89 --name R2-server2" > r2-server.log &
# its fingerprint line, then a bot per slot, a second apart, each its own flight:
for f in bet1scn1-enhanced classic-rules lut4scn1-classic-rules enhanced; do
  $R/mercs-bot.exe --server 192.168.7.224:47100 --fingerprint <hex> --flight $F/$f.flight.json --seconds 60 --name $f [--link latency=75ms,jitter=10ms,loss=2%] > bot-$f.log &
  sleep 1
done
# twelve on lut4scn1: --scene lut4scn1 --pilots max, twelve bots (lut4scn1-enhanced first)
# the loopback, on one machine:
MERCS_PRJ=... cargo test --release -p mercs-server --test loopback -- --ignored --test-threads=1 --nocapture pilots
```

The server ends at `--seconds`; afterwards `wmic process where
"CommandLine like '%OpenMercs%'"` on the R2 listed nothing of these runs.

### The freeze, the long steps and MercNet maps (2026-10-31, the `server3` lane)

**The interpolation freeze, fixed** (`mercs_net::interp`). A snapshot
newer than any before it is never ignored as too old. When such snapshots
keep arriving **behind the render line** (later than the delay covers)
for `InterpConfig::jump_confirm`, 200 ms, and at least three of them, the
stream has jumped back: the arrivals' window starts again from them and
the render clock is set on the new line, back if need be, the one time it
runs backwards (what it drew past the newest data was held or
extrapolated; `InterpStats::jumps` counts it). A burst of late snapshots
arriving together is not a jump: held out of the window while the run
lasts, its arrivals then count as any others. What the render clock has
passed is kept while it lies within the longest delay of the newest
snapshot, so the clock has data where it is set. A stream that jumps
ahead is the render clock's own slewing and snapping forward, as before.
`the_render_clock_follows_the_stream_again_after_the_server_drops_time`
drops 1 s (a 1.25 s stall, the server2 run's), 150 ms and 3 s of server
time through the link conditioner, stalls and catches up, and jumps 1 s
and 150 ms ahead, clear and at 75 ms, 10 ms jitter, 2 % loss: every actor
is drawn from data again **0.20 s after the stream resumes on a clear
link, 0.30 s conditioned**, and interpolated in every frame from a second
after it, within 2.5 cm and 0.01 rad of the truth. The control: the same
test on the old interpolator holds every actor for the rest of the run
(21,177 of 27,753 draws held). On the R2 (below, bet1scn1 cold) each bot
saw its one jump when the host dropped 495 ms and drew 90 to 117 actor
frames held in the minute, against the server2 lane's 17,406.

The client's other clock, `ServerClock`, has the same window: after the
host drops a second its estimate of the server's tick and its input tick
stay on the old line for the window's 3 s and then slew back at 10 %, so
the input runs up to a second ahead (the server holds it, 364 ticks being
allowed) for a few seconds. Not changed here (`clock.rs` is the
prediction's, and its clocks never run backwards by design); the server2
lane saw it recover in about three seconds. (Changed since: the server says
how much time it dropped, and the clock re-anchors on it; *Regeneration,
the host's end and the input clock*, below.)

**The long steps: the relief built before the match opens.** A relief
tile is a pure function of where it is (`mercs_terrain::Relief::tile`: the
heights at integer vertex positions, no state but a constant table), the
field's cache (`ReliefField`) only memoises it, and the simulation reads it
the same whether it finds it built or builds it then. The scenery's
targets, whose indices are the order the steps reach the tiles, are still
made by the steps themselves (`MissionRuntime::ensure_relief_tiles`), from
heights found built; nothing else reads the cache but a count for the
statistics. So **building the heights early cannot change an order, a
draw or a value**, and the server does it for a net game only:

- **`world_view::warm_relief`** builds every tile within 2,500 m and a
  tile of each pilot's and AI Mech's start (`RELIEF_WARM_RADIUS`: the
  convergence's 2,000 m aim ray, the longest that builds tiles, from a
  Mech half a kilometre on) on several threads before `mercs-server`
  listens: 7,369 tiles on bet1scn1 in 1.8 s on the R2's seven threads
  (2.5 s on four here), 7,937 on lut1scn1 (3.7 s on four).
- **The host's relief-ahead thread** (`HostConfig::relief_ahead`) keeps
  the same radius built round every Mech as they walk, nearest first,
  told the Mechs' positions once a second; the per-second line's `relief
  tiles N ahead M` counts the tiles the steps built (with any the thread
  put in while a step ran) and the thread's.
- `mercs-server --relief-warm <metres>` (2,500 by default, 0: off) sets
  both; MercNet maps have no relief (no floor row; 0 tiles), so they
  build nothing.

`tests/relief_warm.rs` (`relief_warm_up_changes_no_checkpoint`): four
pilots on bet1scn1 and sixteen on lut1scn1, each flying a standard run for
40 s, **hash the same at all 41 checkpoints** cold, warmed, and warmed
with another thread building twice the radius while the steps run;
warmed, the steps built **0 tiles** in the 40 s against 3,955 and 4,521
cold.

On the R2, four pilots on bet1scn1 for 60 s, the same build, cold
(`--relief-warm 0`) and warmed:

| bet1scn1, 4 pilots | overruns | dropped | step mean / p99 of the seconds' max / max | busy mean (max) | tiles built in the steps | bots' draws held | jumps |
| --- | --- | --- | --- | --- | --- | --- | --- |
| cold | 552 | 495 ms (2 seconds) | 1.22 / 40.1 / 44.7 ms | 21.6 % (100) | 4,055 | 403 | 1 each |
| warmed | 2 | 0 | 1.02 / 10.9 / 12.3 ms | 19.3 % (29) | 59 (and 396 ahead) | 0 | 0 |

The interpolation delay stayed at 100 to 105 ms warmed (up to 300 cold,
after the drop). The median step is longer warmed (1.04 against 0.84 ms);
not measured further (a larger cache to look in, or the thread beside it).

**MercNet maps in the dedicated server.** `mercs-server --map <id>` finds
`<id>.MWM` (any case) in the `Missions` directory beside the archive
(`mercs_server::find_map`), seats `--pilots` pilots (default and `max`: one
per start) at the map's starts in group order and round them again
(`map_seats`; seat `p` flies the `p`th of `--mech`'s comma list, looping)
and assembles through `net_game::assemble_map` (friend and foe MercNet's,
`World::multiplayer`). The welcome names the map's id and carries its
`.MWM`'s SHA-256 as `mwm_hash` (zero for a scene of the archive, as
before); LAN discovery lists the map's display name
(`HostConfig::map_title`): FRE2 is **"Sandbox"**. `two_pilots_fly_on_a_mercnet_map`
(loopback, 45 s, two pilots on FRE2 1,000 m apart): every check of the
several pilots' passes, clear (0 repeats) and at 75 ms, 10 ms jitter and
2 % loss (6 and 4, heard alike), 5.5 to 5.8 KB/s down and 2.8 to 3.0 up a
pilot, interpolated p99 0.72 to 0.79 cm. The R2's install tree already
held the thirteen maps, byte for byte the PC's (SHA-256).

**Two machines, eight pilots on FRE2** (the server on the R2, eight bots
from the PC, 60 s, each its own standard flight, the Catapult in every
slot):

| FRE2, 8 pilots | overruns | dropped | step mean (p99) / max | busy mean (max) | server down / up | a pilot's down (p99) / up | repeated (server = bots) | draws extrapolated / held | delay |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| clear | 0 | 0 | 0.45 (0.71) / 1.03 ms | 9.2 % (16.5) | 57.6 / 22.9 KB/s | 7.13 (8.30) / 2.85 KB/s | 0 | 0 / 0 | 100 ms |
| 75 ms, 10 ms, 2 % | 0 | 0 | 0.47 (0.83) / 2.90 ms | 9.6 % (17.7) | 65.8 / 24.8 KB/s | 8.07 (12.5) / 3.13 KB/s | 454 (36 to 133 a pilot, each heard exactly) | 1.7 % / 1.6 % | 100 to 300 ms |

The conditioned run's round trips went to 160 to 310 ms (the conditioner's
150 and the R2's Wi-Fi), the delay to its 300 ms cap in a third of the
seconds, and 1.6 % of the draws held; no jump was taken.

### The soak (2026-10-31, the `server3` lane)

The plan's phase 3: sixteen pilots for an hour. lut1scn1,
sixteen pilot slots (the Timber Wolf, Atlases, Warhawks, an Executioner,
a Hellbringer, a Linebacker, a Summoner, four `dumbfuck`s and three
battle armour: the scene's own Mech spawns) on the R2 (i7-6700T, Wi-Fi),
sixteen bots from the PC on a clear link, each looping its own standard
flight, from 22:52 to 23:54 on 2026-10-31; the relief warmed (7,937 tiles,
2.6 s on seven threads) and built ahead. Over the 3,585 seconds every
pilot was in:

| per second | mean | p50 | p90 | p99 | max |
| --- | --- | --- | --- | --- | --- |
| ticks stepped | 182.0 | 182 | 182 | 183 | 183 |
| match thread busy | 37.7 % | 37.5 | 41.2 | 46.4 | 72.3 |
| step mean | 2.01 ms | 2.00 | 2.20 | 2.48 | 3.86 |
| longest step of the second | 2.94 ms | 2.74 | 3.89 | 5.08 | 31.6 |
| server, down to all clients | 118.0 KB/s | 121.4 | 131.6 | 144.7 | 242.5 |
| server, up from all | 48.5 KB/s | 48.7 | 50.5 | 52.4 | 70.1 |
| a pilot's down | 7.36 KB/s | 7.49 | 8.37 | 9.56 | 20.6 |
| a pilot's up | 3.03 KB/s | 3.00 | 3.21 | 3.31 | 4.32 |
| interpolation delay | 128 ms | 100 | 200 | 300 | 300 |

- **No time dropped**; 123 overruns in 11 of the 3,585 seconds; nine
  seconds had a step over 10 ms. The ten-minute blocks hold still: step
  mean 1.99, 1.99, 2.00, 2.02, 2.03, 2.04 ms, busy 37.2 to 38.2 %; the
  server's memory 197 MB ten minutes in and 199 MB at the end (3.7 GB of
  the R2's 8 free throughout). The steps built 80 relief tiles in the
  hour, the thread ahead 335 (79 and 334 in the first ten minutes).
- **Repeats**: 13,971 ticks of 10.48 million stepped with an input
  repeated (0.13 %), **each pilot's count heard by its bot exactly** (814
  to 958 a pilot), none refused as too far ahead. They come in bursts:
  388 seconds had any, 72 more than 50, and the worst three (around 2,416
  s) about 930 each, sixty ticks a pilot at once with every bot's picture
  held at the same moment while the 100 ms round-trip samples stayed at 3
  to 10 ms. By block: 845, 186, 689, 2,683, 2,340, 6,994.
- **Interpolation**: 98.8 % of the draws interpolated, 1.1 %
  extrapolated, 0.1 % held; no snapshot ignored; **15 to 18 jumps a bot**,
  the same moments for all sixteen (the server dropped nothing, so these
  were the link's stalls of a third of a second or more: the round trip
  p50 5.3 ms, p99 97, max 350 at the bot's samples), each followed within
  the jump's 0.2 s; the picture never froze. 946 snapshots of 1.73 million
  never arrived.
- The LAN listing afterwards named the server, `lut1scn1`, 0 of 16
  pilots; for FRE2 it named **Sandbox**.

**Again** (from the worktree; the release binaries into
`C:\OpenMercs\net\server3`; the PC's side is
`<lane-scratch>\server3\r2run.sh <tag> --scene=<scene>|--map=<id>
<pilots> <bots> <seconds> [link] [server args]`, which starts the server
over SSH with `--seconds` past the bots' and ends with a LAN find on the
R2; `summ.py <tag> [block seconds]` prints the distributions above):

```sh
<lane-tools>/with-lock.sh build -- cargo build --release -p mercs-server --bins
R=<build-targets>/server3/release
ssh <test-pc> "if not exist C:\OpenMercs\net\server3 mkdir C:\OpenMercs\net\server3"
tar -C $R -cf - mercs-server.exe mercs-bot.exe | ssh <test-pc> "tar -xf - -C C:\OpenMercs\net\server3"
P="C:\OpenMercs\package\game\Program Files\Activision\Mercenaries Titanium\MW2.PRJ"
# FRE2, eight slots (the maps are in Missions beside the PRJ):
ssh <test-pc> "C:\OpenMercs\net\server3\mercs-server.exe --prj \"$P\" --map FRE2 --pilots 8 --bind 0.0.0.0 --port 47100 --discovery-port 47199 --seconds 200 --name R2-server3" > r2-server.log &
# bet1scn1 cold, then warmed (the default):
ssh <test-pc> "C:\OpenMercs\net\server3\mercs-server.exe --prj \"$P\" --scene bet1scn1 --pilots 4 --relief-warm 0 --bind 0.0.0.0 --port 47100 --discovery-port 47199 --seconds 130 --name R2-server3" > r2-server.log &
# the soak: an hour, sixteen pilots
ssh <test-pc> "C:\OpenMercs\net\server3\mercs-server.exe --prj \"$P\" --scene lut1scn1 --pilots 16 --bind 0.0.0.0 --port 47100 --discovery-port 47199 --seconds 3692 --name R2-server3" > r2-soak-server.log &
# then a bot per slot from the PC, a second apart, each its own flight:
F=tools/perf/standard-run
$R/mercs-bot.exe --server 192.168.7.224:47100 --fingerprint <hex> --flight $F/<flight>.flight.json --seconds 3600 --name Pilot<n> [--link latency=75ms,jitter=10ms,loss=2%] > bot<n>.log &
# afterwards, on the R2:
ssh <test-pc> "wmic process where \"CommandLine like '%OpenMercs%'\" get ProcessId,CommandLine"
# the tests:
MERCS_PRJ=... cargo test --release -p mercs-server -- --include-ignored --test-threads=1 --nocapture
cargo test -p mercs-net interp
```

Every process started on the R2 ended at its `--seconds`; `wmic` listed
none of them afterwards.

### Ethernet, and the server on this PC (2026-11-01)

The owner wired the R2 (Ethernet, `192.168.7.32`; only Ethernet
connected) and cleared the Block rules (question F1).

**The soak again, wired**, with the Wi-Fi hour's own build (server3's
`7ad5616f`: its server on the R2, its bots rebuilt here) and setup
(`lut1scn1`, sixteen pilots, sixteen bots from this PC), for 900 s, so the
link is the one thing changed:

| | Wi-Fi (3,585 s with all in) | Ethernet (885 s) |
| --- | --- | --- |
| inputs the server repeated | 13,971, in bursts at all bots at once | 0 |
| snapshots missed by the bots | 946 | 0 |
| frames held / extrapolated | 3,439 / 38,901 | 0 / 169 |
| re-anchorings a bot | 15-18 | 0 |
| interpolation delay | p50 100, p90 200, p99 300 ms | 100 ms throughout |
| the server | 182 ticks/s, busy 37.7 %, nothing dropped | 182 ticks/s, busy 37.7 %, nothing dropped |
| a pilot down / up | 7.36 / 3.03 KB/s | 7.70 / 2.92 KB/s |

The Wi-Fi hour's bursts were the R2's Wi-Fi, not the code.

**The other way round**: the server on this PC (`main` at `ce5bc5d7`,
`--map FRE2 --pilots 4 --regeneration --bind 0.0.0.0`), four predicting
bots on the R2 connecting in over Ethernet, 60 s. The R2 found it by LAN
discovery in 21 ms (on IPv4 and IPv6 link-local); each bot connected in
1.6-2.0 ms, took 1,800 snapshots with none missed, and the server repeated
none of their inputs (round trip 0.3-0.6 ms; a pilot 6.8-7.2 KB/s down,
2.8 up); 7,195 of 7,196 server states agreed exactly with the prediction,
the one correction Pilot0's regeneration (down at 15 s, flying at 21 s).
No firewall rule appeared.

To run them again: `<lane-scratch>\r2wired\r2run.sh wired --scene=lut1scn1 16 16 900`
(server3's script with the wired address) and
`<lane-scratch>\r2wired\reverse.sh clear 4 60` (the server here,
the bots on the R2 from `C:\OpenMercs\net\reverse`); `summ.py` beside
them prints a run's distributions (`SUMM_DIR=<lane-scratch>/r2wired`).

## Prediction and reconciliation

Built by the `predict` lane (2026-10-31/11-01): the module `predict` of a
new crate, `crates/mercs-netclient` (path dependencies only: `mercs-app`,
`mercs-net`, `mercs-session`, `mercs-sim`; its entry in the architecture
test), the wire's `mercs_net::motion` and **protocol 3**. A client of its
own rather than a module beside the bot, because the game's client will
use it as the bot does, and `mercs-server` (the host) is not a client's
dependency; `mercs-server` depends on it for the mapping below and for the
bot.

**What the client steps.** Its own Mech's movement, with **the
simulation's own step** and nothing written for the client: a `Session`
the client assembles from the welcome's settings exactly as the server
did (`net_game::assemble_pilots` from the launch's bytes, with at least
its slot's pilots), then made its own Mech's alone. Every AI actor is
taken out (`runtime.ai` emptied), every other pilot's Mech is taken out of
the collision table (its `actor_index` cleared), and its spawns count as
settled (the server's state replaces the Mech's at the start). What is left
is the pilot's Mech against the map's static world, which the client has:
the support, the world's collision, the relief, the water. Each tick the
client stamps, the predictor steps that sandbox once with
`Session::step_pilots`, the pilot's actions in its slot: the controller,
the pilot's pass (legs, torso, jump, throttle, the falls, the heat's gate
on the drive) and the world's collision are the server's own code.
**Nothing in the simulation or the session changed for it**: the sandbox
is made through fields the runtime already has public (`ai`,
`pilots[p].actor_index`, `spawns_settled`, `tick`). The client never holds
another actor's state: those come in the snapshot, interpolated
(*Time, interpolation and LAN discovery*), and are the server's.

**What the server sends** its pilot for the snapshot's tick (protocol 3):
`OwnStatus::motion`, the Mech's **movement state, exact**
(`mercs_net::motion::OwnMotion`): every field of `MechState` the movement
step reads and writes. The update count (the ramps' clock); the position,
the integrated position the collision sweep reads, the velocity; the legs'
heading and the step before's, the topple's pitch; the four ramps
(throttle, the legs' yaw, torso pan, torso tilt: each its tick, target and
current); the class 4 band and mode; the fall; the jump fuel, its
remainder, the step before's and the jets' thrust; the lifecycle and its
timer; the heat, its input, its dissipation and its two latches; the legs'
impairment; the landing's impact; and fourteen flags (reverse, supported,
off an edge, feet to torso, the spawn's landing grace, a crash pending,
the jets lit, shut down, shutdown inhibited, powered down, destroyed,
scattered, scatter pending, a falling wreck). The floats travel **as their
bits**, as input does (decision 4), each with a two-bit code for `+0`, `+1`
or the value it most often equals (the position for the integrated
position, the target for a ramp's current, the heading for the step
before's): a rounded state would leave every replay a rounding away from
the server's, so the prediction could never agree with it exactly, and a
rounded comparison would need thresholds that a slow drift passes under.
`mercs_netclient::predict::motion_of` and `apply_motion` are the mapping
both ends use, so they cannot disagree; the server's `world_view` sends it
in the pilot's own status, which only that pilot receives.

**Reconciliation.** The predictor keeps, for every tick it has stepped
and the server has not yet confirmed, its movement state before that tick,
the actions it stepped with and its Mech as it stood (weapons and
ammunition, which the movement state does not carry). Each snapshot's
`motion` is compared **bit for bit** with the prediction's state at the
snapshot's tick. Equal: nothing is done, and everything before that tick
is let go of. Different: a **correction**. The Mech is put back to its
own state at that tick with the server's movement state over it, the
sandbox's clock to that tick, and every step since is taken again with the
same actions (orders are not replayed: a toggle such as the autopilot's
would toggle back; an order's effect stays where the first pass put it).
(Since the `net3` lane the whole pilot is put back and his orders replayed
with his actions: *MercNet maps, the motion's cost, orders in a
correction, and the R2*, below.)
A snapshot for a tick the prediction has not reached (none stamped yet, or
the server stepped past it) starts it again there; one older than the last
reconciled is stale and ignored.

**What is drawn.** The prediction's pose (position, the legs' heading, the
torso's yaw and pitch) plus an offset that eases a correction out
(`predict::Smoothing`): a correction under **5 cm and 0.5°** is drawn at
once (under a frame's walk, not seen as a jump); one over **10 m** at once
too (easing would slide the Mech through whatever moved it); between, the
drawn pose stays where it was and the offset falls by `e` every **60 ms**,
and the pose agrees again once the offset is under 1 cm and 0.05°.

**Deliberately not predicted**, the server's: the heat as shown,
ammunition, damage, weapon cycles, locks and targets, every other actor,
the mission. The movement state carries the heat and the impairment only
because they gate the drive: a Mech the server shut down stops in the
prediction at the next snapshot, not when the client's own sum says.

**What a correction comes from**, each named when it happens: a tick the
server stepped with the pilot's last input repeated (late or lost;
`Snapshot::input_repeats`); something the client does not simulate
touching the Mech (another Mech's collision, a hit's heat, damage to the
legs or jets, a knockdown); an order in the replayed window; and moving
scenery (lifts, spa2's cages), which the sandbox steps on its own clock
and does not rewind.

**Measured** (2026-10-31, bet1scn1, the standard run's Catapult as in
*The server and its bots*; `crates/mercs-server/tests/predict.rs`):

- **The prediction alone against the match**, in one process with no
  network: the match stepped as the server steps it (every AI actor) and a
  predictor 30 ticks ahead with the same input, reconciled every 6 ticks
  (a snapshot's worth), for the two standard flights on bet1scn1 (70 s,
  12,741 ticks each, Enhanced's rules and Classic's; 429 and 436 m
  walked). **2,123 of 2,123 server states agreed bit for bit in each, no
  correction.** No hit landed on the Catapult in either flight.
- **The control**: the same, the prediction given the wrong turn on four
  flight ticks (2,000 to 2,003). One correction, at the first snapshot's
  tick after them (2,004): 0.00 cm and 0.108° apart there (velocity,
  heading, the step before's, the legs' yaw ramp), 30 ticks stepped again,
  drawn 0.27 cm and 1.03°; every one of the other 2,122 states agreed. So a
  state put back from the wire and replayed is the server's again, exactly.
- **Through the loopback** (host and a predicting bot in one process, 45 s,
  each correction put to its cause from the host's truth: a repeated
  input in its window, a hit on the Mech, or the control):

| case | states compared | agreed exactly | corrections | ticks the server repeated | prediction's step, mean (longest) |
| --- | --- | --- | --- | --- | --- |
| clear | 1,349 | 1,349 | 0 | 0 and 7 (two runs) | 117 to 125 µs (3.5 to 3.6 ms) |
| 150 ms, 2 % loss | 1,322 to 1,323 | all | 0 | 6 and 9, none where the input changed | 119 to 122 µs (3.1 to 3.6 ms) |
| control, 150 ms, 20 s | 583 | 580 | 3, the control's, eased | 0 | 85 µs (3.8 ms) |

  The control there: the bot's prediction given the wrong turn on twelve
  flight ticks (66 ms) while the server stepped the right input. Three
  corrections, one at each snapshot whose tick followed wrong ones, 0.07
  to 0.30° apart at the server's tick, 33 to 36 ticks stepped again, drawn
  0.21 to 0.83 cm and 0.58 to 2.06°, so each eased out; **the drawn pose
  agreed with the prediction again 308 ms after the first**. On the clear
  loopback four wrong ticks gave two corrections of 0.12 and 0.19°, four
  ticks stepped again (a clear link's lead), drawn at once.
  A repeated tick costs a correction only when the input changed on it:
  the late rule repeats the last input, and a recorded keyboard flight
  holds its keys for many ticks.
- **What the movement state costs**: 65 bytes a snapshot on the walk, on
  average (at most 88.5), most of it the floats that move every tick in
  full; the pilot's snapshots 164 to 169 bytes against 116 to 121 before,
  **about 2 KB/s more down** (the R2's pilot below: 7.2 to 7.3 KB/s
  against 5.1 to 6.3). Encoding it against the acknowledged snapshot's
  state, as the view is, would send the fields that do not change
  (the dissipation, the jets' thrust, the gates) in a bit each: the first
  thing to revisit if the downstream matters. (Done, protocol 6: about 25
  bytes a snapshot, below.)
- **The relief, built on demand, stalled the prediction** at first:
  predicted steps of up to 21 to 29 ms (p99 6.2 ms, mean 0.29 to 0.47 ms
  over 2,300 to 2,500 tiles), and on the clear loopback the server repeated
  24 to 39 of the bot's ticks, its next input held back behind a long step.
  Three changes, each kept: the input is sent before the frame's ticks are
  predicted; the sandbox steps once, idle, before the client says it is
  ready (the tiles about the spawns, 0.7 s on bet1scn1; the two random
  streams put back after it, since a start-up draws from one and the first
  must be the server's: without that the first power-up's timer differed,
  a correction of 0 cm at tick 6); and **the relief is built ahead of the
  prediction on a thread** (`mercs_netclient::relief_ahead`, the
  single-player client's `relief_ahead` for the sandbox, 2 km round the
  predicted Mech in the bot): the mean step fell to 111 to 119 µs (p50
  85 µs, p99 208 µs), the longest to 3.1 to 3.5 ms (17.3 ms once in the
  harness; p99 0.21 to 0.56 ms over two runs), the clear loopback's
  repeats to 0 to 7, and every state still
  agreed (the thread changes when a tile is made, never what it is). On
  Classic's rules, which have no relief: 9.7 µs at the median, 0.1 ms at
  most.

**Two machines** (the server on the R2 at UDP 47110, `--discovery-port 0`;
the bots on the PC with `--predict`; 60 s each; the `server3` lane's own
server ran on the R2 on 47100 at the same time):

| run | states compared | agreed exactly | corrections | repeated (heard) | pilot down / up |
| --- | --- | --- | --- | --- | --- |
| one pilot, clear | 1,787 | 1,787 | 0 | 0 | 7.21 / 2.86 KB/s |
| one pilot, 150 ms, 2 % | 1,749 | 1,749 | 0 | 51 | 7.31 / 3.11 KB/s |
| the same, no prediction (control) | | | | 39 | 7.31 / 3.10 KB/s |
| four pilots, clear | 7,174 (1,791 to 1,794 each) | 7,173 | 1 | 55 to 63 a bot | 7.39 to 8.14 / 2.87 KB/s |
| the same, no prediction (control) | | | | 18 to 20 a bot | 7.41 to 8.17 / 2.93 KB/s |

- The one correction (four pilots, Pilot0, 37.6 s): two ticks repeated in
  its window, a throttle and turn change among them; 0.011° apart at the
  server's tick, 8 ticks stepped again, drawn 0.03 cm and 0.091°, at once.
  No correction needed easing on the R2, so no settling time was measured
  there; the loopback control's (308 ms) is above.
- **The repeats are the link's, not the prediction's, with one bot**: at
  150 ms the R2's Wi-Fi put the round trip at 155 to 180 ms in the seconds
  the repeats came, and the same bot without prediction heard 39 against
  51. **With four predicting bots in one process the repeats were about
  three times the control's** (55 to 63 against 18 to 20; one second of a
  46 ms round trip gave 27 of them), and the host dropped time in both
  (the relief built on demand under four pilots, 2 to 3 times a run). Not
  resolved tonight: whether the excess is four predictions' CPU on a PC
  other lanes were building on, or chance. A game's client runs one.
- Each bot assembled the match in 0.45 to 0.90 s before its ready and spent
  1 to 4 % of its thread predicting (13 to 44 ms a second).

**Again**:

```sh
# The tests (release, one at a time; MERCS_PRJ the archive):
cargo test --release -p mercs-server --test predict -- --ignored --test-threads=1 --nocapture
# The R2 (binaries into C:\OpenMercs\net\predict as in *The server and its bots*):
ssh <test-pc> "C:\OpenMercs\net\predict\mercs-server.exe --prj \"C:\OpenMercs\package\game\Program Files\Activision\Mercenaries Titanium\MW2.PRJ\" --scene bet1scn1 --pilots 1 --bind 0.0.0.0 --port 47110 --discovery-port 0 --seconds 101 --name R2-predict" > r2-server.log &
# its fingerprint line, then from the PC:
$R/mercs-bot.exe --server 192.168.7.224:47110 --fingerprint <hex> --flight $F/bet1scn1-enhanced.flight.json --seconds 60 --name Pilot0 --predict [--link latency=75ms,jitter=10ms,loss=2%]
# four pilots: --pilots 4 and a bot per slot, a second apart, each its own flight
# (bet1scn1-enhanced, classic-rules, lut4scn1-classic-rules, enhanced); the
# script is <lane-scratch>\predict\r2run.sh <tag> <scene> <pilots> <bots> <seconds> [link]
```

### Regeneration, the host's end and the input clock (2026-11-01, the `net3` lane)

**Regeneration and the match's end on the wire (protocol 4).** ADR 0113
section 7's pilot's death and regeneration and the host's end of the match,
carried through the protocol:

- `Order::Regenerate` (tag 17) is `SimInput::Regenerate` both ways
  (`convert.rs`, which had mapped it to no order).
- Each pilot's own status says **his ending** (`OwnStatus::ending`,
  `PilotEnding`: flying, down, watching, or watching with regeneration
  offered), read from `MissionRuntime::pilot_end(p)` (`world_view`), so a
  client knows when to offer `SPACEBAR`.
- `mercs-server --regeneration` sets the match's `MatchOptions`, which
  `MatchSettings::encode` already carried after the launch, so every
  welcome carries it and a client's own assembly matches the server's.
- **The host ends the match**: `mercs-server --end-after <seconds>`, or
  `end` typed on its console (standard input; `quit` stops it at once),
  or `HostHandle::end_match` (`HostConfig::end_after`): the host calls
  `MissionRuntime::end_match` (`EndReason::Host`), the sequencer ends the
  match two seconds later, the host sends every client
  `ServerReliable::MatchEnded(MatchEnd::Host)` (or `Objectives`, should
  the objectives end it), and stops a second after. A bot's flight ends on
  it. (The console, tried on the loopback: `end` typed 8 s in, the host
  ended the match at tick 1,405, the sequencer at 1,769, 364 ticks on, and
  the server stopped.)
- `mercs-bot --regenerate` asks to be seated again at each offer;
  `--eject <seconds>` adds an `Eject` order to its flight (a death that does
  not wait for a fight).

`a_pilot_dies_watches_and_regenerates_and_the_host_ends_the_match`
(loopback, FRE2, two pilots, the host ending the match at 28 s): pilot 0
ejects two seconds into his flight; clear, the host had him down at tick
1,290 (the ejection's 905-tick hold), offered regeneration at 2,377
(1,087 ticks on, the networked timer `0x43E` and one), and flying again at
2,385, his bot hearing each at ticks 1,294, 2,380 and 2,386 and asking on
2,384; seated again 0.00 units from his start, his Mech whole in every
snapshot after. At 75 ms, 10 ms and 2 %: heard 4, 3 and 1 ticks after the
host, the ask 37 ticks after the offer. The match ended (Host) at tick
5,461 and both bots heard it, their flights ending at 29.2 to 30.0 s of
45. Without the option (the control): down, then watching, never offered,
nothing asked.

**The input clock after the server drops time (protocol 7).** The
server3 lane's finding: `ServerClock` kept the old line for its window's
3 s after the host dropped time, then slewed back at 10 %, the input up to
a second ahead. **A first fix took a run of late snapshots for a drop**,
as the interpolation does (snapshots 200 ms behind the line for 200 ms),
and set both clocks on the new line. It passed its own test and **failed
the loopback suite**: under a loaded PC, a host whose steps slow (the
relief built on demand) falls behind by less than 250 ms and then catches
up, back onto the old line; the clock had gone back with it, and the
server repeated 10.3 % of a pilot's ticks (two pilots clear), 4.2 % (one,
150 ms) and 2.3 % (four, 150 ms), "server holds -212 ticks ahead" in the
bot's line. A late server and one that dropped time look the same from
the arrivals. So **the server says it**: `Snapshot::dropped`, the ticks
it has dropped in all (the host adds each drop, `late - TICK`, in ticks).
`ServerClock::observe_snapshot(now, tick, dropped)` re-anchors when the
count rises: the window restarts from that snapshot and both clocks are
set on its line, back if need be (`ServerClock::jumps`), and again at each
sample for `REANCHOR_SETTLE` (300 ms; the window's best only rises, and
the first snapshots after a drop may be a stall's catch-up burst); a
snapshot carrying an older count is from before the drop and no sample of
the new line. The input clock set back leaves the ticks the client already
stamped ahead of it: it stamps nothing new until the clock passes them,
its own Mech holding for the time the server lost (which every other pilot
saw it lose), and the server steps the inputs it holds meanwhile.
`after_the_server_drops_time_the_input_clock_follows_at_once` (the clock's
virtual-time loop through the link conditioner; the server stalls 0.4,
1.25 and 3.2 s and drops 0.3, 1 and 3 s, clear and at 75 ms, 20 ms jitter,
2 % loss, 1 % reordering): one jump each; the estimate within 0.09 ticks of
the server's (1.72 on the bad link) from 0.6 s after the stream resumed;
the newest input stamped back within 30 ms of its lead **0.26, 0.96 and
2.97 s after it resumed** (0.31, 1.04 and 3.03 on the bad link), the
drop's length; 0 ticks repeated (1 of 3,095 for 3 s on the bad link). **A
server late by 240 ms that catches up**, dropping nothing: no jump, 0 of
3,641 repeated, clear and bad. The control, the drop unsaid: the input
861 ms past its lead three seconds after a 1 s drop. The interpolation
keeps its own detection (the server3 lane's), which only ever moves the
render clock; it could take `dropped` too.

### MercNet maps, the motion's cost, orders in a correction, and the R2 (2026-11-01, the `net3` lane)

**Prediction on MercNet maps (protocol 5).** The welcome names the map
(its id) and its `.MWM`'s hash already; it now lists **every seat** the
match was assembled with (`ServerWelcome::seats`: group, chassis,
configuration, label; empty on a scene), so a predicting bot finds the map
beside its archive (`BotConfig::archive_path`, `mercs_server::find_map`,
the hash checked) and assembles the match with `net_game::assemble_map` as
the server did. `two_pilots_predict_on_a_mercnet_map` (FRE2, two pilots,
45 s): clear, 1,345 of 1,345 server states agreed for each pilot; at 75 ms,
10 ms, 2 %, 1,320 and 1,318 of as many; no correction. The match
assembles in 0.03 s (no relief), a predicted step 45 to 60 µs.

**The motion's cost (protocol 6).** Both ends keep each snapshot's movement
state with its view (`DeltaSender`/`DeltaReceiver::keep_motion`,
`baseline_motion`), and the next is written against the baseline's
(`OwnMotion::write_delta`): a float as a two-bit code for the baseline's
bits, the value it most often equals now (or `+0`), the difference of its
bits from the baseline's as a signed variable-length number (a coordinate
that moved a little changes only its mantissa's last bits), or its 32 bits;
an integer a bit when unchanged, else its difference; each option and the
flags a bit when unchanged. Exact as before: every state in every loopback
since agreed bit for bit. A walking state against one six ticks older: 30
bytes against 88 in full; an unchanged one 9.

| loopback | a pilot's snapshot, bytes | down KB/s |
| --- | --- | --- |
| bet1scn1, one predicting pilot, clear: before / after | 164.6 / 124.9 | 7.07 / 5.81 |
| the same at 150 ms, 2 %: before / after | 169.4 / 131.3 | 7.12 / 5.81 |
| FRE2, two pilots, clear: before / after | | 7.48 to 7.60 / 6.28 to 6.51 |
| FRE2, two pilots, 150 ms, 2 %: before / after | | 7.69 to 7.74 / 6.63 to 6.69 |

So the movement state costs about 25 bytes a snapshot where it cost 65:
on bet1scn1's loopback, one pilot clear, **about 0.4 KB/s down** where it
cost about 1.6 (5.44 KB/s before protocol 3, 7.07 with it, 5.81 now).

**Orders during a correction.** A correction now puts back **the whole
pilot** as he stood before the server's tick (`mercs_sim::mission_runtime::
Pilot`: his Mech and his own state, the autopilot, the power, eject and
jettison requests, the throttle latch, the lock), the server's movement
state over his Mech, and replays every tick since **with its orders and its
actions**. An order in the replayed window then takes effect once, as on
the server. Before, the Mech alone was put back and orders were not
replayed: an order whose effect lands in the Mech (the power key: the
lifecycle) was undone by the rewind and never given again, and one whose
effect is the pilot's own (the autopilot's flag) survived only because the
pilot was not rewound. `an_order_in_the_replayed_window_is_replayed_once`
(in-process, bet1scn1, the control's wrong turn on flight ticks 2,000 to
2,003 forcing a correction at 2,004 while the prediction, 30 ticks ahead,
has given an order on 2,010): the power key and the autopilot each, one
correction (the control's, 30 ticks replayed) and 599 of 600 states
agreed. **Run on the code before**, the power key cost a second correction
at 2,016 (`power_state` and `flags` among its fields: the rewound Mech
never shut down). Cloning the pilot each step costs a little: in the
in-process harness a predicted step's p50 is 112 µs, mean 141 µs (the
`predict` lane measured the bot's at p50 85 µs, mean 111 to 119 µs).

**The R2 once more** (2026-11-01, 02:20 to 02:50): `mercs-server` on the R2
(`--map FRE2 --pilots 8 --mech tbr00std,cat00std --regeneration`, UDP
47100, discovery off), eight predicting bots from the PC (`--predict
--regenerate`, each its own standard flight, a second apart; Pilot0 and
Pilot4 `--eject 10`), 60 s each, a fresh server per run; the same with
`--motion-in-full` (the movement state in full every snapshot, as protocol
3 sent it) for the control:

| FRE2, 8 pilots, 60 s | states agreed / compared | corrections | ticks repeated (server = bots, each pilot) | a pilot's down (p99) / up KB/s | bytes a snapshot | server down / up KB/s | step mean / max, busy |
| --- | --- | --- | --- | --- | --- | --- | --- |
| clear, three runs | 14,390 / 14,392; 14,380 / 14,382; 14,387 / 14,389 | 2 each, the regenerations | 44, 211, 88 | 7.82 to 8.36 (9.2 to 9.8) / 2.83 to 2.89 | 200.0 to 200.6 | 64.3 / 22.8 | 0.65 to 0.73 / 1.9 to 2.6 ms, 13 to 15 % |
| clear, in full (control) | 14,389 / 14,391 | 2, the regenerations | 12 | 8.93 to 9.48 (10.6 to 10.8) / 2.84 to 2.88 | 239.5 | 74.1 / 23.0 | 0.59 / 2.1 ms, 12 % |
| 75 ms, 10 ms, 2 % | 14,084 / 14,086 | 2, the regenerations | 129 | 8.53 to 9.17 (10.8 to 11.4) / 3.11 to 3.12 | 227.2 | 70.8 / 24.5 | 0.66 / 2.3 ms, 14 % |
| the same, in full (control) | 14,073 / 14,075 | 2, the regenerations | 59 | 9.57 to 10.17 (11.8 to 12.2) / 3.09 to 3.10 | 262.9 | 79.6 / 24.4 | 0.75 / 2.4 ms, 16 % |

- **The motion against the baseline saves 1.0 to 1.2 KB/s down a pilot**
  on the R2 (39.5 and 35.7 bytes a snapshot), the server 9 to 10 KB/s down
  for eight. Against the server3 lane's eight on FRE2 before any movement
  state was sent (protocol 2: 7.13 KB/s clear, 8.07 conditioned), the
  movement state now costs about 0.8 KB/s a pilot where it cost about 2.
- **Every server state agreed bit for bit but the regenerations'**: the
  ejection itself is predicted (the bot gives the prediction the `Eject`
  it sends), and so is the regeneration's tick (the `Regenerate` likewise,
  since `d826c2a7`); what differs is where the regenerated Mech stands,
  67 m off at the tick (212 m in the first run, before the bot gave its
  prediction the order): the sandbox counts its spawns as settled
  (`Predictor::new`), and a regenerated Mech starts up as a spawned one
  does. Each is put right at once (over 10 m). Prediction cost 100 to 131 µs
  a step in each bot (longest 0.4 to 0.6 ms; no relief on a MercNet map).
- **Regenerations seen**: two a run, Pilot0 and Pilot4, every one heard by
  its bot in order (down about 5 s after the ejection, offered 1,086 ticks
  later, flying again 8 to 37 ticks after that); no other pilot died.
- **Repeats heard at both ends**: in every run each bot heard exactly the
  repeats the server counted for its slot. Their number varied from run to
  run of the same build and link (44, 211 and 88 clear; the controls 12
  and 59), in bursts over a few seconds with the R2's Wi-Fi round trip
  rising (to 47 ms clear): the link's. No repeat cost a correction (the
  keyboard flights hold their inputs, and the late rule repeats the last).
- The host: 182.0 ticks a second, no overrun and no dropped time in any
  run, so no clock jump was taken (`InterpStats::jumps` 0 everywhere). QUIC
  connected in 4.0 to 42 ms clear and 152 to 182 ms conditioned.

**Again** (from the worktree; the script is
`<lane-scratch>\net3\r2run.sh <tag> <pilots> <bots> <seconds> [link]`,
`SERVER_EXTRA=--motion-in-full` for the control):

```sh
<lane-tools>/with-lock.sh build -- cargo build --release -p mercs-server --bins
R=<build-targets>/net3/release
tar -C $R -cf - mercs-server.exe mercs-bot.exe | ssh <test-pc> "tar -xf - -C C:\OpenMercs\net\net3"
ssh <test-pc> "C:\OpenMercs\net\net3\mercs-server.exe --prj \"C:\OpenMercs\package\game\Program Files\Activision\Mercenaries Titanium\MW2.PRJ\" --map FRE2 --pilots 8 --mech tbr00std,cat00std --regeneration --bind 0.0.0.0 --port 47100 --discovery-port 0 --seconds 108 --name R2-net3 [--motion-in-full]" > r2-server.log &
# its fingerprint line, then a bot per slot, a second apart:
$R/mercs-bot.exe --server 192.168.7.224:47100 --fingerprint <hex> --flight tools/perf/standard-run/<flight>.flight.json --seconds 60 --name Pilot<n> --predict --regenerate [--eject 10] [--link latency=75ms,jitter=10ms,loss=2%]
# the loopback tests, on one machine (MERCS_PRJ the archive):
cargo test --release -p mercs-server --test loopback -- --ignored --test-threads=1 --nocapture a_pilot_dies two_pilots_predict
cargo test --release -p mercs-server --test predict -- --ignored --test-threads=1 --nocapture an_order_in_the_replayed
cargo test -p mercs-net --lib -- --nocapture after_the_server_drops_time
```

Afterwards `wmic process where "CommandLine like '%OpenMercs%'"` and
`tasklist | findstr /i mercs` on the R2 listed nothing of these runs: every
server ended at its `--seconds`.

### A snapshot too big to send, and the drop the server says (2026-11-02, the `net-c` lane)

Group 6 of design notes. No wire change: the
protocol stays where it was.

**The oversize snapshot.** Every unacknowledged event rode in every
snapshot (up to `MAX_EVENTS`, 1,024). A burst larger than a datagram made
the next snapshot too large; QUIC's `send_datagram` refused it (the
transport ignores the error), so nothing acknowledged it and every later
snapshot was as large: that client's picture stopped for good. Reproduced
first over QUIC on loopback
(`crates/mercs-net/tests/snapshot_events.rs`: eight walking Mechs, two
shots a snapshot, and 300 in one snapshot at 1 s): with every pending event
carried, the client's last snapshot arrived at 0.97 s and none after, 90
snapshots over 1,150 bytes, the largest 7,558 (QUIC's largest datagram on
loopback was 1,414 by then). That run stays in the test as its control.

The fix: **a snapshot carries the oldest pending events that fit**
(`msg::SNAPSHOT_BUDGET`, 1,150 bytes, the host's `DATAGRAM_WARNING` before;
QUIC starts at a 1,200-byte path and keeps the budget whatever the path
discovers). `Snapshot::encode_within` writes the header and the view,
measures each event's bits and the private blocks', and carries the
longest run from the first event that keeps the datagram within the
budget; `EventResend::encode_snapshot` fills a snapshot with the pending
events that way and records the last one carried, which an
acknowledgement clears up to, as before. Only a run from the oldest is
carried, so the client's `EventDedup` (it delivers ids above the last it
delivered) never skips one; the rest follow a datagram's worth each round
trip. A snapshot still over the budget is over without events (a view or
private blocks that large) and is counted `oversize` as before; a snapshot
that left events for later is counted `held over` in the server's line a
second (`SecondStats::held_over`). With the fix the same run received a
snapshot to the end, none over the budget, the largest 1,150 bytes, and
all 538 events once and in order, the burst whole **0.10 s** after it on a
clear link and **0.74 s** at 75 ms, 10 ms jitter, 2 % loss.
`a_snapshot_within_a_budget_carries_as_many_events_as_fit` checks the
measure exactly: never over (but where nothing fits), one more event would
have been over, and the datagram decodes to what it says it carried.

**The interpolator reads the drop the server says.** `Interpolator::push`
now takes the snapshot's `dropped` (protocol 7's count, which the input
clock already read) as `ServerClock::observe_snapshot` does: a count higher
than any before is a drop, and the arrivals' window restarts from that
snapshot and the render clock is set on its line at once (a jump,
`InterpStats::jumps`); a snapshot with a lower count, from before the drop,
is data for its tick but no sample of the line. The run of late snapshots
confirmed over `jump_confirm` (*The freeze* above) stays for what the
server cannot say, a route whose latency grew. In
`the_render_clock_follows_the_stream_again_after_the_server_drops_time`,
each case now runs told and guessed: a drop of 150 ms, 1 s or 3 s is drawn
from data again **at once on a clear link (0.20 s guessed) and 0.08 s
conditioned (0.30 s guessed)**, the 0.08 s the conditioned link's latency
to the first snapshot after; a stall that catches up and the jumps ahead
are unchanged. The windowed client (`net_play.rs`) and the bot pass
`s.dropped`.

## Consequences

- The simulation crates stay free of networking and async: `mercs-net`
  depends on none of them and none on it (the architecture test's entry).
- The server loop and its bots are built on this crate (*The server and
  its bots*, `mercs-server`), with time, interpolation, LAN discovery and
  direct connect wired to the simulation, and prediction and
  reconciliation (*Prediction and reconciliation*, `mercs-netclient`);
  the lobby builds on them (a later lane).
- An analogue pilot's input can exceed the plan's upstream estimate on a
  long round trip (decision 4); measured, not hidden.
- The network protocol's version is `msg::PROTOCOL_VERSION`, bumped on any
  layout change; the handshake refuses a mismatch.
