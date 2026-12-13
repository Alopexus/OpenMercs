# ADR 0154: The dedicated server's full-screen console

- Status: **Built**, 2026-11-05, by the fleet's `server-tui` lane (round
  six). The dedicated server's console only: no `RULE` version, nothing
  the simulation reads, no wire change (protocol 22). **One external
  dependency, the owner's word (2026-11-05): `crossterm`**, in
  `mercs-server` alone.
- Related: [ADR 0143](0143-the-dedicated-server-for-strangers.md) (the
  console's commands, `status`, `--config`, `--log`), [ADR 0112](0112-the-network-layer.md)
  (the server), [ADR 0133](0133-sixteen-pilots-under-both-presets.md)
  (sixteen pilots). The graphical server this status model was built for
  is [ADR 0159](0159-the-dedicated-server-in-a-window.md) (round seven:
  the client's `--server-window`, the same snapshot, tones, commands and
  Tab; the start path moved to `mercs_server::launch`).

## Context

The owner, hosting from the server's terminal: "more of an ncurses-like
layout with the command input field held at the bottom, the server and
game stats and other useful information displayed in a pane on the right
and the command results and output displayed neatly on the left." A
graphical dedicated server comes later; "I would like to ensure that the
terminal/headless server hosting pathway is also solid."

Until now the console was standard input read a line at a time and every
line printed: the replies to `status`, `kick` and `ban` among a figures
line every second (`server: <n> s ticks ...`) and, every fifth second,
the AI's targets, so a reply scrolled away within seconds.

## Decision

### 1. The layout

```text
 mercs-server · R2 server · Frozen Plains (FRE2) · 0:12:00 · 3 of 16 pilots
 server: Bot2 joined as pilot 1 (slot 1, …  │ MATCH
 server: refused connection 4: banned Bot3  │ R2 server
 > status                                   │ FRE2  Frozen Plains
 R2 server on FRE2, Frozen Plains (enhance… │ free for all · enhanced
                                            │ clock 0:12:00  tick 131040
                                            │ running 0:12:30  password on
                                            │ 127.0.0.1:47100  discovery 47199
                                            │ protocol 22  build 0e9f8a13
                                            │
                                            │ PILOTS  3 of 16 · 1 ban(s)
                                            │ name      mech     tm ping  loss   K score  time
                                            │ Bot1      cat00std  -   12  0.4%   0     0  1:05
                                            │ ...
                                            │ HEALTH  the last second
                                            │ tick mean 0.412 ms  max 1.20 ms
                                            │ busy 7.3 %  overruns 0
                                            │ KB/s up 12.4  down 3.1
                                            │ view lag max 12 ticks  rewound 0
 ───────────────────────────────────────────────────────────────────────────
 > kick Bot2
 status · kick <who> · ban <who> · unban <who> · bans · end · quit · Tab completes · …
```

- **The title bar**: the server's name, the map, the match's clock and the
  pilots seated, so a folded pane still leaves them in sight.
- **The left pane**: every line the server says and every line typed
  (`> status`), wrapped at a space, scrolled with PgUp and PgDn (Esc back
  to the newest; a page held still while lines arrive, the rule below
  saying how many rows are newer). Coloured by the line's tone
  (`status::tone`): refusals, connections the server closed, the limits'
  line and an unknown command red; leaves, kicks, bans and kept slots
  yellow; joins and rejoins green; typed lines white. 5,000 lines kept.
- **The right pane** (from 100 columns; 5/12 of the width, 48 to 60): the
  match (name, map, mode, rules, clock and tick, how long the server has
  run, the password on or off, the address and the discovery port, the
  protocol and build); the pilots and watchers by slot (name, Mech, squad
  in a team game, ping, packets lost, kills line, score, time connected;
  `load` while one builds the match, `kept 41 s` for a leaver's kept
  slot); and at its foot the last second's health: the step's mean and
  most, busy per cent, overruns, KB/s up and down, the most view lag and
  the shots rewound, which is what the figures line carried. A table
  longer than the pane ends `+N more: status lists them`.
- **The command line** and **a hint row** naming the commands. Up and Down
  walk the history; Tab completes a command's name (`st` gives `status`,
  `k` gives `kick `) and, after `kick` or `ban`, a name in the match or a
  kept slot, after `unban` a banned name. Several candidates are taken in
  turn (`kick B`, Tab: `Bot1`, Tab: `Bot2`; Shift+Tab back), the hint row
  naming them all with the current one in brackets. Home, End, Left,
  Right, Backspace, Delete edit; Ctrl+U empties the line; Ctrl+L draws
  everything again (a stray line printed by another crate is painted over
  within a second anyway).
- **Below 100 columns** the right pane folds away and F2 shows it in the
  log's place (F2 again for the log); on a wide window F2 hides and shows
  it. A resize draws the new size at once: the terminal's resize event,
  and the window's size asked every 50 ms besides (Windows' conhost sends
  no event when its window changes and its buffer does not, found in the
  real run). Under 30 by 8 the screen asks for a larger window.
- **`NO_COLOR`** set (any value) keeps the screen in the terminal's own
  colour, as crossterm honours it; the title bar stays reversed. (The
  agents' own shell sets it: the run's first capture had no colour.)

### 2. Plain whenever it should be

The full screen is drawn only when **standard input and standard output
are both a terminal** (`std::io::IsTerminal`) and `TERM` is not `dumb`.
Output redirected, a pipe (the launcher's `tee`), a service, SSH without
a terminal and the tests all get the plain console of ADR 0143, unchanged:
a command a line, every line printed, the figures line included. **`--plain`**
forces it in a terminal (a screen reader reads a line console better).
A terminal that refuses raw mode falls back to the plain console with a
line saying so.

`--log` is unchanged under either: every line the server says, the
figures of every second included, and every typed line (`console: kick
Bot2`; `console: Ctrl+C`).

### 3. The status is a model of its own

`mercs_server::status::ServerStatus` is one snapshot of the match, every
seated connection and kept slot (`Person`), and the health (the last
second's `SecondStats`). The host builds it on its own thread
(`Host::snapshot`) and publishes it four times a second
(`host::PUBLISH_EVERY`) and after every console command;
`HostHandle::status()` returns a copy. The screen draws it; the console's
`status` command prints `ServerStatus::lines()`, the same text as before
(ADR 0143's test of it holds); a graphical server reads the same
snapshot and colours its log with the same `status::tone`. The Mech is
the slot's configuration (`HostConfig::slot_mechs`), the squad the
pilot's group in a team game (`WorldView::player_groups`), ping and loss
the QUIC connection's round trip and lost of sent packets, kills and
score the score board's.

**A connection's figures without a wait** (`mercs-net`'s transport). A
connection's `LinkStats` were asked of the transport's thread and the
answer waited for (`Command::Stats`, a channel round trip). The status
did that for every connection four times a second on the match's thread,
and the server's suite then failed timing tests on the busy machine (the
view lag the server took against the bot's, a kept slot's grace). The
endpoint now holds the connection table it shares with the transport's
thread and reads quinn's figures under its lock (`Endpoint::stats`; the
`Stats` command is gone). `Server::stats` and `Client::stats` keep their
signatures and answers.

### 4. The commands are shared

`mercs_server::console` holds the commands' meaning (`parse`, `run`), the
unknown command's line and Tab's candidates (`candidates`). The plain
console and the screen both carry a line out through `console::run`, so
`end`, `quit`, `status`, `kick`, `ban`, `unban` and `bans` mean the same
in either, and their answers are said (`say!`) the same way.

### 5. Where the lines go

Every server line still goes through `say!` (`log::line`). Under the
screen, `log::capture` takes them: the last 2,000 lines said so far (the
assembly's, the certificate, the listening line: the screen opens on
them) and every one after, sent to the screen instead of standard output,
until `log::release`. **The figures said every second** (the figures
line, ADR 0117's census lines, the AI's targets every fifth second) go
through `say_stats!` (`log::stats_line`): printed and logged as before on
the plain console; under the screen, to the log file alone, the status
pane showing them.

Lines other crates print with `println!` (the assembly's report, before
the screen opens) reach standard output as before; one printed while the
screen is up is painted over at the next second's redraw.

### 6. The terminal is always given back

Raw mode on the alternate screen, lines not wrapped, the cursor shown at
the command line. `screen::restore` gives it all back, once, whichever way
out comes first: the screen's return, an error, the guard's drop, and a
panic on any thread (a panic hook restores before the old hook reports,
and the screen then stops drawing). Back on its own screen the terminal is
shown the last lines said and typed under the screen (up to 40; the lines
said before it opened were printed already), then the end report as
before.

**Ctrl+C** stopped the server at once (the console's default handler
ending the process). In raw mode it reaches the screen as a key, and it
stops the server at once as `quit` does (`mercs-server: stopping
(Ctrl+C)`), the terminal given back and the end report printed; a second
Ctrl+C before the host stops ends the process (exit 130). `end` and `quit`
are unchanged.

### 7. The dependency

`crossterm 0.29` with its default features off and `events` and `windows`
on (the default's `derive-more` and `bracketed-paste` off: no proc-macro
crates). It unifies with the lock's `mio 1.2`, `rustix 1.1`, `libc`,
`parking_lot 0.12`, `bitflags 2`, `document-features` and `errno`; the
lock gains eight crates: `crossterm 0.29.0`, `crossterm_winapi 0.9.1`,
`winapi 0.3.9`, `winapi-i686-pc-windows-gnu 0.4.0`,
`winapi-x86_64-pc-windows-gnu 0.4.0` (Windows), `signal-hook 0.3.18`,
`signal-hook-mio 0.2.5`, `signal-hook-registry 1.4.8` (Unix; the resize
signal), and `mio` takes its `log` dependency (`log 0.4`, already in the
lock). (0.28 would have pulled the lock's older `rustix 0.38` into the
server too; 0.27 a second `mio`.) `crates/mercs-app/tests/integration/architecture.rs`
authorises it for `mercs-server` alone.

### 8. The log lines say "their"

The server's own lines no longer say "his": `left early: their entry
closed`, `a Mech of their own`, `rejoins their slot`, `their Mech stands
(through their grace)`, `their Mech destroyed with no attacker, their
entry closed`, `(they left)`, and the kill lines' `destroyed their own
Mech`, `killed their teammate`, `on their kills line`.

## Consequences

- A host at a terminal sees the match and the pilots without asking, and
  a command's answer stays on the screen.
- What starts the server with its output piped (`Fly-Fleet.ps1`'s window
  pipes through `tee`) still gets the plain console; to get the screen
  there, the window runs the server with `--log <file>` and no pipe.
- A name's width is counted a character a cell; a name of double-width
  characters draws wider than its column.
- A server killed from outside (`kill`, Task Manager) does not give its
  terminal back; on Unix `reset` mends a terminal left in raw mode. The
  window's close button and a closed SSH session end the terminal with it.
- `tests/admin.rs`'s status test waited a fixed two seconds for its pilot
  to be seated and failed on the busy machine when the first step built
  the ground's relief for longer (the status answered at tick 1, before
  the hello was read); it now waits on the published status
  (`HostHandle::status().pilots()`).

## Verification

**Drawn into a buffer** (`screen::tests`, no terminal): the panes at 120 by
40 (the rule at column 69, the pane's 50 columns, the health at its foot,
the log's newest at the body's foot coloured by tone, the cursor on the
command line); at 80 by 24 the pane folded, F2 showing it at the full
width with the names given 16 columns, the short hint row; 300 lines
scrolled two pages (lines 194 to 229 shown, "70 rows newer below"), held
while a line arrives, stopped at the oldest, Esc back; a table of sixteen
(a kept slot, one building the match), and in 30 rows its first eight and
`+8 more`; a resize from 120 by 40 to 80 by 24 rewrapping a long line from
three rows to two, and a window too small; the command line's editing,
history and Tab (`statu` gives `status`, `kick B` gives `Bot1`, `Bot2`,
Shift+Tab back, `k` gives `kick `, `z` nothing); the terminal's keys mapped
(AltGr's Ctrl+Alt a character, a release ignored). `status::tests`: the
`status` command's text as before; the host's lines' tones.
`console::tests`: every command's meaning, Tab's candidates.
`log::tests`: a screen takes the said lines, the figures of every second
reach only the file, and printing comes back.

**Run for real** (2026-11-05, this PC, release build at the code's
commit): `mercs-server --map FRE2 --pilots 4 --bind 127.0.0.1 --port 47163
--discovery-port 47164 --password mercs --fresh-cert --bans <scratch>
--log <scratch>` in a conhost window, three `mercs-bot`s, the window driven
from outside (keys written to its console input, the window captured with
`PrintWindow`). Seen: the start (the assembly's lines, the three joins
green, the pilots table, the health); `status`; `kick B`, Tab twice
(`kick Bot2`, the hint row `Tab: Bot1 [Bot2] Bot3`) and Enter; `ban Bot3`;
`bans`; `unban B`, Tab (`unban Bot3`) and Enter; `frob Bot1` in red; PgUp
("25 rows newer below"); F2 hiding the pane; the window dragged from 120 by
30 to 120 by 40 and to 80 by 24 (the pane folded, F2 showing it); Up
recalling `bans`; Ctrl+C (`mercs-server: stopping (Ctrl+C)`, the report,
the bots told the match ended); `end` (the match ended by the host, the
server stopped); `kick 1` and `quit` in a window kept open after, showing
the terminal given back with the screen's lines and the end report.

The run found two things the buffer tests could not: the agents' shell
sets `NO_COLOR`, so the first captures had no colour (crossterm honours
it; the evidence was run without it), and conhost sent no resize when its
window was dragged while its buffer kept its size (the screen now asks the
size every 50 ms).

**The plain console**: the same server with standard input a pipe
(`status`, `kick Bot1`, `frob`, `quit`) and standard output a file printed
every line as before, the figures line every second included (17 in 17
seconds), and stopped on `quit`.

**The server's suite** (`cargo test -p mercs-server -- --include-ignored
--test-threads=1`, `MERCS_PRJ` set, 2026-11-05 with the fleet's other
lanes building): 91 of 95 passed. The four that failed fail the same at
`fleet/main` d890ce31, before this lane, run straight after on the same
machine (a detached worktree): `lag_hits`' view lag (the bot's 48.7 ticks
against the server's 45.9, the test's margin 2), `leaving`'s kept slot
freed after its grace, and `loopback`'s four pilots clear and lossy ("the
flight fired": the debug server stepped about 125 ticks a second, so the
flight's scripted fire was not reached in 45 s). With the status's
publishing switched off (`PUBLISH_EVERY` an hour) the view-lag test failed
the same way (47.1 against 43.8). They are timing tests the loaded machine
fails, not this change.

## Launching it from `Fly-Fleet.ps1`

The script's server window runs `mercs-server ... 2>&1 | tee server.log`,
so its standard output is a pipe and the server keeps the plain console.
For the screen in that window, `Start-Logged`'s `-Window` branch writes
the server's line without the pipe and gives the server the log instead:
`"$Exe" $Arguments --log "$Log"` (the `listening on` wait reads the same
file, whose lines now carry their UTC times). What the file then lacks is
the assembly's own `println!` lines (the scene's report) and standard
error (an argument the server refused is shown in the window).
