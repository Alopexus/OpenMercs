# ADR 0143: The dedicated server for strangers

- Status: **Accepted**, 2026-11-03, built by the fleet's `net-host` lane
  (round three). A net game's server, not a ruleset's rule: no `RULE`
  version. **Protocol 19** on its branch (the hello's password and two
  refusals); merged after ADRs 0142 and 0141 as **protocol 21** (the
  round's candidate; `PROTOCOL_VERSION`'s doc comment keeps the steps).
  **Amended 2026-11-04** (the fleet's `net-join` lane, round four): an
  argument the server or a bot does not know stops it; see *Round four*
  at the end. **Amended 2026-11-04** (the fleet's `net-limits` lane,
  round five): a client's sends the moment it connects are no longer
  lost, which `tests/limits.rs` failed on now and then; see *Round five*
  at the end. **Amended 2026-11-05** (the fleet's `server-tui` lane,
  round six): in a terminal the console is a full screen, the plain one
  kept elsewhere and with `--plain`; see
  [ADR 0154](0154-the-dedicated-servers-full-screen-console.md).
  **Amended 2026-11-05** (the fleet's `net-args` lane, round six): the
  client's own net game refuses a word it does not know; see *Round six*
  at the end.
- Related: [ADR 0112](0112-the-network-layer.md) (the transport, the
  server, the handshake), [ADR 0133](0133-sixteen-pilots-under-both-presets.md)
  (sixteen pilots under both presets),
  project notes
  section 3 (*Robustness and security*, *Running a dedicated server*,
  *Classic and Enhanced*) and section 6, group 9.

## Context

The dedicated server was a LAN server for the owner's own machines. The
gaps review listed what a server open to strangers lacks: no limit on
connections, on clients that never say hello, on frame sizes or rates; no
password; an identity key proven and then used for nothing but rejoining;
a console of `end` and `quit`; the command line as its only configuration;
standard output as its only log; a Linux build checked and never linked;
remade packages unchecked in the handshake.

## Decision

### 1. Limits, and what a breach costs

The transport holds every client to `mercs_net::limits::Limits`
(`TransportOptions::limits`), a public server's by default:

| Limit | Default | On a breach |
| --- | --- | --- |
| Connections at once, in all (handshakes count) | 48 | refused at QUIC's door (`CONNECTION_REFUSED`), before its handshake |
| Connections at once from one address | 24 | refused at the door |
| Connections begun from one address in a minute | 60 | refused, and **the address held off** for a minute |
| A reliable frame's size | 32 KiB | the connection closed ("a message too large"), its address held off |
| Reliable frames a second | 60, a burst of 120 | closed ("too many messages"), held off |
| Datagrams a second | 2,000, a burst of as many | dropped; past 20,000 dropped, closed ("too many packets"), held off |
| Streams a peer may open | one bidirectional, no unidirectional | QUIC refuses the stream |

The defaults let a whole fleet of bots join from one machine (sixteen
pilots, a rejoin, watchers: `Fly-Fleet.ps1` starts them a second apart
from 127.0.0.1) and bound what anyone else can make the server hold. A
client sends an input packet a frame, so 2,000 a second is past any
display; a hello, a ready and an order a key press are far under 60
frames a second. The event channel to the match's thread stays unbounded,
but what reaches it is now bounded by these rates and counts.

The host adds its own: a connection that says no hello within **10 s**
(`HostConfig::hello_timeout`) or no ready within **90 s** of its welcome
(`ready_timeout`; the client builds the match first) is closed and its
place freed; an order stamped past `MAX_INPUT_AHEAD` ticks ahead, or past
`MAX_HELD_ORDERS` (256) waiting, is dropped and counted
(`ClientRecord::orders_dropped`). Input itself was already safe (its axes
are sanitised before the simulation). The host prints what the limits did
(`server: limits: ...`) on the second line after it changes.

### 2. A password, and kick and ban by identity key

`mercs-server --password <text>`: the hello carries
`identity::password_proof(keying material, password)`, the SHA-256 of a
label, the connection's exported keying material and the password. The
password never crosses the wire, and a proof heard on one connection is
worth nothing on another; no password is all zeros. A hello whose proof
differs is refused with `RefuseReason::Password` ("none given" or
"wrong"), after the identity proof and **after the ban check**, so a
banned player learns nothing of the password. The client's
`--net-password`, the bot's `--password`; the client's notice window
says the refusal and "Start the game with --net-password and the host's
password."

The console's `kick <name|slot|key>` closes a client's connection ("kicked
by the server's host", which the client's lost-connection notice shows).
A kicked pilot's slot is **not kept for him**: his Mech falls with no
attacker and his entry closes, as a leaver's past his grace; he may join
again, as a newcomer. `ban <name|slot|key>` kicks him and bans his
identity key (also a pilot who has left and whose slot is kept for him:
the slot is freed at once). A banned key is refused
(`RefuseReason::Banned`, its short hash in the detail) whatever name it
gives; a new key is a new player (no accounts). `unban <name|key>` lifts
a ban, `bans` lists them. The bans are kept in a file (`--bans <file>`;
by default `bans.txt` in the settings directory beside `server.cert`;
`--no-bans` keeps none): a key's 64 hexadecimal digits and the name it
was banned under, a line each. A name is matched in any case; a key by
the start of its **short hash**, the first eight hexadecimal digits of
the key's SHA-256 (`bans::short_key`), which `status` shows.

### 3. The status console, a config file, a log file

`status` prints the server's name, the map, the rules preset, the match's
time and tick, how long the server has run, the pilots seated of the
pilot slots, watchers, bans and whether a password is asked; then a line
per seated client (slot, name, pilot or watcher, key's short hash, the
QUIC round trip as its ping, "building the match" before its ready), a
line per slot kept for a leaver (how long it is kept), and how many
connections wait before their hello. `end` and `quit` are unchanged
(`Fly-Fleet.ps1` types them into the server's window).

`--config <file>`: any option the usage names, one a line (`port 47100`,
`name = R2 server`, `--regeneration`, `regeneration off`), quotes around a
value dropped, `#` a comment. **The command line wins.** A misspelt option
is an error naming its line, not a silent default.

`--log <file>`: every line the server prints, appended with its time in
UTC (`2026-11-03 21:04:17.250Z server: ...`), and every line typed at the
console (`console: ban Griefer`). The file is appended to, never
truncated. Printing is unchanged: the host's lines go through
`mercs_server::say!`, which prints and logs. The assembly's own lines
(`scene bet1scn1: 7 actors placed`, the rules' report) are printed by the
simulation's crates and reach only standard output. UTC, because the
standard library gives no local time zone and no dependency was added.

### 4. Custom rules and package hashes: what the handshake checks

**Rules.** The welcome already carries the match's ruleset
(`ServerWelcome::ruleset`), and the client's own ruleset and levers never
reach a net game's simulation (ADR 0111's seal). So a client cannot fly
other rules than the server's: there is nothing for the handshake to
refuse, and no check was added. What was missing was a way to run
**Custom** rules (the owner asked for presets and Custom): `--rules custom
--rules-from <file>` takes a career save's rules (the player's own, as
the client's settings left them; `save::decode`) or a ruleset's own bytes
(`save::encode_ruleset`, as a recorded flight keeps them;
`mercs_server::ruleset_from_bytes`). No text form of `Rules` exists, so a
Custom ruleset is made in the client's settings and handed over as its
save. The listing and `status` call it `custom`.

**Packages.** The wire has carried the packages since protocol 1
(`ServerWelcome::packages`, `ClientReady::packages`,
`HandshakeTerms::check_ready`). Today **no net game's simulation uses a
remade package**: the server and the client's sandbox both collide with
the original's terrain sheets (`net_game::assemble_*` installs no remade
sheet; only a single-player flight under the ground relief rule with
`MERCS_WORLD_ASSETS=remade` does, `mercs-client/src/sheet_collision.rs`),
and the presentation is the client's own. So the server's list is rightly
empty, and nothing would be refused. The client echoes the welcome's list
in its ready; once a server collides with remade sheets, the client must
instead send the packages it holds (each sheet's `RecordedSheet` digest,
as a replay pins them) and the server name its own.

### 5. Classic's player cap: not wanted

The owner chose sixteen pilots under both presets (ADR 0133). Classic
keeps no cap of its own; nothing was built.

### 6. A linked Linux build

`tools/linux-check.sh -p mercs-net -p mercs-server --all-targets` checks
that the server's crates compile for `x86_64-unknown-linux-gnu` from this
PC (LLVM clang for `ring`'s C, in its no-libc mode). Linking needs a
Linux C runtime and linker, which Windows has not: a linked server is
built on Linux. See *Building the Linux server* below for what was found
on this machine.

## Consequences

- A stranger cannot hold places by connecting and saying nothing, flood
  the match's thread, make the server hold orders or frames, or come back
  after a ban under another name with the same key.
- A breach closes the connection with a reason the client's notice shows.
- **Not built:** chat moderation (chat is still dropped), a `say` command,
  a change of map, rate limits on the discovery responder, kick and ban by
  address (a key is free to make; an address hold-off follows a flood
  only), a ban list reloaded while running.

## Verification

- `cargo test -p mercs-net`: `limits` (the door's counts in all and per
  address, a join flood held off and no other address, joins a minute
  apart, the bucket's burst and rate) and `tests/limits.rs` over the
  loopback (a third connection from one address refused and a freed place
  taken; a fourth join in a minute refused and the address held off; an
  oversized frame and a frame flood closed with their reasons; a datagram
  flood dropped past its rate and closed while a polite client beside it
  keeps every datagram). `reliable_frames_survive_loss_in_order` sends 300
  frames at once, past the frame rate, so its server allows them.
- `cargo test -p mercs-server --lib --bins`: the ban list's file
  (kept, read back, lifted by name and by short key; a bad line named),
  the config file (every option, the command line winning, `off`, a
  misspelt option), the log's times (UTC dates, a leap day) and its file,
  a Custom ruleset's bytes, and that a config file may give every option
  the usage names.
- `tests/admin.rs` (archive): a connection silent past its hello's
  timeout closed and the next seated; 50 orders stamped far ahead dropped
  and 2 for now kept; a password refused when none or wrong is given and
  a hello with it seated; kick, return under another name with the same
  key, ban by slot, the key in the file, refused under any name, unbanned
  and seated; `status` naming the slot, key and ping and then the slot
  kept for the leaver, and the log file holding the lines with times.
- A real run of `mercs-server --config <file> --log <file>` with `status`,
  `bans`, an unknown command, `end` and `quit` typed into it: every line
  in the log with its time, the options listed under the command line's.
  And `--rules custom --rules-from` the owner's autosave (a copy): its
  rules read (Enhanced, as his career is); a missing file and a file that
  is neither each refused with the reason.
- **Over the LAN** (2026-11-03): the server on the R2 (`--bind 0.0.0.0`,
  `--password`, from a config file, logging), bots from this PC: no
  password and a wrong one refused with their details, the right one
  seated (2.4 ms to connect); then 60 joins from this PC's address within
  a minute were answered and the 61st and every one after were refused at
  the door ("the server refused to accept a new connection"), the server
  saying `limits: 3 connection(s) refused, 1 address(es) held off`.
- `Fly-Fleet.ps1` needs nothing new: it types `end` and `quit`, which are
  unchanged, waits for `listening on`, unchanged, and starts its bots from
  127.0.0.1 a second apart, within every default limit. It may pass
  `--log` to keep times beside its tee'd `server.log`.

## Building the Linux server

**Checked, not linked, 2026-11-03.** `tools/linux-check.sh -p mercs-net
-p mercs-server --all-targets` passes at this ADR's commits (every crate
the server needs: mercs-net, -netclient, -session, -app, -sim, -assets,
-campaign, -formats, -terrain, -render). Nothing in the server is
Windows-only: its settings directory falls back to `$XDG_DATA_HOME/Mercs`
or `~/.local/share/Mercs` (the certificate, `bans.txt`), its console is
standard input, and its log is a plain file.

**What linking takes.** The Windows toolchain has the
`x86_64-unknown-linux-gnu` standard library but no Linux C runtime or
linker. This PC's WSL has an Ubuntu 24.04 with `cc`, `clang` and `ld`
(enough for `ring`'s C and for linking against glibc) and **no Rust
toolchain**, so nothing was built. To build one there:

```text
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal
git clone <the repository> ~/openmercs && cd ~/openmercs   # in WSL's own disk, not /mnt/c
cargo build --release -p mercs-server --bin mercs-server --bin mercs-bot
```

The workspace pins no toolchain file; it needs Rust 1.85 or later
(`rust-version`), and the stable rustup installs is newer. The server reads the archive from `--prj` or
`MERCS_PRJ`, and a MercNet map's `.MWM` from `Missions/` beside it, so a
Linux server needs the same game files the clients hold (the handshake
compares their hashes). A server on a Linux machine with a firewall
allows UDP 47100 (and 47199 for LAN discovery) in; `--bind 0.0.0.0`
listens on IPv4 only, `--bind ::` on both where the system allows.

The second way, cross-linking from Windows (`-C linker` pointed at a
wrapper that runs WSL's `cc` on translated paths), was not tried: it is
brittle and a Linux build belongs on Linux. Whether to install Rust in
WSL, or to build on the owner's Linux host, is the owner's call.

## Round four: an argument it does not know stops it (2026-11-04)

**The owner's finding** (flight of 6592c5df): he started the R2's server
as `mercs-server.exe ... --pilots 4 -ServerExtra '--password','mercs'
-ClientExtra '--net-password','mercs'` (`Fly-Fleet.ps1`'s switches, put on
the server's own line by a confusing checklist). It started normally,
with no password: the parser dropped every word that did not start with
`--` and took any `--key` it was given.

**Decision.** `mercs-server` and `mercs-bot` know their options from
their usage lines (`cli::options_from_usage`: each `--name` opening a
bracket, a parenthesis or an alternative; a flag where only the bracket's
end or a `|` follows the name, else it takes a value; `--help` always).
`cli::Args::parse_known` stops the binary (exit 2) with one line naming
every argument it does not know (`--net-password: no such option`, its
value taken as its own), every stray word (`-ServerExtra: not an option`,
or `yes: not an option (--regeneration takes no value)`), and every option
that takes a value given none (`--password needs a value`), ending "an
option starts with --; --help lists them" when a word was stray. The
owner's line now ends at once: `-ServerExtra: not an option;
'--password','mercs': not an option; -ClientExtra: not an option;
'--net-password','mercs': not an option`. The config file keeps its
line-numbered errors and adds `line N: <option> needs a value`. The bot
gained a usage string (`USAGE`) and `--help`.

The client's net arguments (`--connect`, `--net-password`, ...) are read
by the client's own scan of its command line, not this parser, and are
unchanged (round six refuses them too: *Round six*).

**What starts these binaries passes only options they know** (checked
2026-11-04): `Fly-Fleet.ps1` (the server's `--prj --scene|--map --pilots
--regeneration --rules --bind --port --seconds --name --discovery-port
--rewind-ms`, then `-ServerExtra`'s words; the bots' `--server --prj
--flight --seconds --name --predict --regenerate --identity --quiet`),
`tools/perf/net-client-selftest.sh` (server and bots), the R2's
`sixteen.ps1`; the server's tests drive `host` as a library. Each of the
checklists' `-ServerExtra` uses (`'--fell','1@60'`, `'--password','mercs'`)
is a known option. `Fly-Fleet.ps1` needs nothing to run; only a server's
own line given its switches now stops instead of starting without them.

## Round five: a send the moment a client connects (2026-11-04)

**The finding.** Two tests in `tests/limits.rs` failed now and then on
the PC, alone on an idle machine too: the oversized frame's test (the
200-byte frame within the limit never reached the server) and the frame
flood's (no close in 5 s after 40 sends). Instrumented, 2 runs of 30 of
the file failed, and in each the **client's** command loop had dropped
the sends: the flood's 40 of 40, the oversized test's one. The server saw
only `Connected`, read no frame and counted nothing (`LimitStats` all
zero). No passing run dropped a send, and each test alone passed 30 of
30. The limits were never at fault.

**The cause.** `Client::connect` signalled its caller ready and only then
spawned the task that registers the connection where the command loop
looks for it. On the transport's one-thread runtime the command loop runs
first, so a send queued before it yields met no connection and was
dropped without a word. A caller that sends at once (the tests; a bot's
or the client's hello, could the machine be slow enough) lost those
sends.

**Decision.** The connection is registered (`transport::register`)
before `connect` returns; the server's side registers as before, ahead of
its `Connected` event. The tests wait for what they need instead of a
window: the oversized test for the frame (up to 5 s), the flood's for the
server's own `Disconnected`, counting what was delivered before it (still
at most the burst of 10) and the one close. A new transport test,
`a_frame_sent_the_moment_connect_returns_arrives` (24 clients on their own
threads, each sending the moment it connects, three rounds) failed 20
runs of 20 against the old transport (1 to 10 of the 24 frames lost, in
the first round 14 times and the second 6) and passes against the new.

## Round six: the client's net game refuses a word it does not know (2026-11-05)

**The gap** (round four's report): the server and the bots stop on an
argument they do not know, but the client's net game read its options by
scanning for each (`net_play::net_args`) and dropped the rest, so
`mercs-client --connect host --net-pasword mercs` joined with no
password, the mistake round four's finding was about.

**Why the refusal is scoped to the net game.** Single player's command
line is free-form: its scene is the first bare word
(`mercs_session::assembly::start`), and dozens of self-tests, makes and
probes are flags matched anywhere in it, several with optional values
(`--make-save [slot]`, `--selftest-surfaces [prefix]`,
`--prune-texture-caches <n> [--remove]`) or free paths (`--replay
<file>`). A closed table there would break whichever harness passes a
word nobody listed.

**Decision** (`crates/mercs-client/src/net_options.rs`, checked first in
`main`, before the archive is read or a window opens):

- **In a net game** (`--connect` or `--find` among the arguments) every
  word is one of the net game's options (`net_options::OPTIONS`, the 23
  `net_args` reads) or the value one takes. An unknown `--word` (the word
  after it taken as its value), a stray word, and an option that takes a
  value given none stop the client, exit 2, one line naming each, the
  server's wording: `mercs-client: --net-pasword: no such option
  (--net-password?) (--help lists the options)`, or with a stray word
  `-ClientExtra: not an option; ... (an option starts with --; --help
  lists them)`. The nearest option within two edits is offered. `--find`'s
  seconds are taken only when the next word is a number. `net_args` runs
  the same check, so a join from the title's page (with
  `MERCS_NET_SHELL_ARGS`) is refused in the page's notice.
- **Outside a net game** only what can be nothing but a net word is
  refused: a net game's option (all but `--mech`, which single player
  reads too), any `--net-...`, and a near miss of `--connect` (two edits)
  or `--find` (one): `--conect 127.0.0.1:47100 --net-password mercs`
  stops with `--conect: no such option (--connect or --find?);
  --net-password: a net game's option, without --connect or --find`,
  where it flew single player before.
- **`--help`** prints the net game's usage (`net_options::USAGE`) and
  exits; the client had no `--help`.

**What starts the client passes only words it keeps** (the census,
2026-11-05): `Fly-Fleet.ps1` (`--connect`, `-ClientExtra`'s words,
`--name`), `tools/perf/net-client-selftest.sh` (`--connect --name
--net-flight --net-seek --net-seconds --net-regenerate`, and its
`CLIENT_EXTRA`s: `--net-lock --net-fire --net-face --net-face-scenery
--net-stand-off --net-weapon`), `tools/perf/census960/census960.ps1`'s
net case, the title's page (`--connect --fingerprint --connect-also
--net-shell --name --mech --net-password`), the checklists'
`-ClientExtra '--net-password','mercs'`, the ADRs' client lines and the
45 lane scripts under `<lane-scratch>` and `<lane-scratch>` that
start a net client. Single player's callers (`Launch-WorldReview.ps1`,
`lane-sp-check.sh` and the replays' `--replay-check`, the soak, the
self-test and census scripts) pass no net word. The tests:
`net_options::tests::every_callers_arguments_are_accepted` (each of those
lines, net and single player), `no_single_player_flag_reads_as_a_net_word`
(every `"--word"` literal in `main.rs` and `probe.rs` passes outside a net
game, so a new self-test named like a net word fails there, not in a
harness), and `a_misspelled_net_argument_is_refused`.
