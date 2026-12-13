# ADR 0158: The MULTIPLAYER page lists the internet's games, favourites and recent servers

- Status: **Accepted**, 2026-11-05, built by the fleet's `net-browser` lane
  (round seven). **Amended** 2026-11-06 by the fleet's `gui-polish` lane
  (round eight): the star by the pad and the keys (*Round eight*). No
  `RULE` version: nothing here reaches the simulation.
  The wire is unchanged (protocol 22); the master's protocol is unchanged
  (version 1).
- Related: [ADR 0141](0141-the-titles-multiplayer-gets-a-second-person-in.md)
  (the page this extends: the LAN's games, the direct connect, the
  callsign and the Mech, and its join by the command line's path),
  ADR 0157 (the `mercs-master` crate: the HTTP client, the list's JSON,
  the filters' query, `listing_version()`, `master_url()`),
  [PROTOCOL.md](../../tools/master-server/PROTOCOL.md) (`GET /v1/servers`;
  *What the game's side needs to do*, the client's steps 1 and 2),
  project notes, *Finding a game* and
  *Phase 5*.

## Context

The owner's words: "the shell's multiplayer server browser, that will list
servers that are acquired from our Cloudflare master server once that's
online, though not yet live". The page of ADR 0141 lists the games LAN
discovery finds and takes an address; a game on the internet could be
joined only by its address typed. The master server
(`tools/master-server/`) is built and tested but not deployed, so for now
the master unreachable is the page's normal state, and it is what the
owner's flight will show.

## Decision

1. **One list at a time, under a switch**: THIS NETWORK (ADR 0141's LAN
   list, unchanged), INTERNET (the master's), FAVOURITES and RECENT, the
   menu pages' segments under the page's *Games* heading. The callsign,
   the Mech, the direct connect and the password stay where they were.
   Another list shown drops the row picked in the last, so JOIN never
   goes to a row that is not on the screen; a row the filters hide gives
   way too.
2. **The internet's list** (`net_browser.rs`): each row is the game's
   name and map over its pilots of slots, mode, rules preset, region and
   endpoint. A game on another version says "Another version (...): it
   refuses this one"; one the master marks `unreached` says "Nobody has
   reached this server in a while"; both in the danger ink under the
   figures. Above the rows: REFRESH, a line saying what the list is
   doing ("5 games listed by master.openmercs.com, 12 s ago · 3 shown",
   "Asking the master server at ...", "No answer from ...; asked 4 s
   ago"), the filters and the order as chips: RULES (any, classic,
   enhanced), MODE and MAP (any, then each the master has listed since
   the client started), REGION (any, then the seven continents), NOT
   FULL, THIS VERSION ONLY (on by default), CLEAR when any differs from
   the defaults, and SORT (pilots, most first; name; map; region, an
   unplaced server last; then by name). A game this build cannot join is
   not sunk below the rest: THIS VERSION ONLY hides it, and with that off
   he asked to see it where it falls.
3. **When the master is asked** (`net_browser::Internet::tick`): only
   while the internet's list, the favourites or the recent servers are
   shown (the last two for the live entries of what they keep); on first
   showing one of them, on REFRESH, on a filter changed, and every
   **15 s** while shown; **never twice within 5 s** (PROTOCOL.md's floor:
   a REFRESH inside it waits for it); nothing while the LAN's list is
   shown or the page is closed (ADR 0141's rule for the LAN). The
   internet's list sends the filters as the query (and applies them to
   the rows it holds, so a filter narrows at once); the favourites and
   the recent servers ask for every entry.
4. **The page never waits on the network**: the request goes to a thread
   of the list's own (`master-list`, made on the first request and kept
   idle on a channel), which calls `mercs_master::Master::list`; the page
   reads the answer when it comes and draws its progress meanwhile.
5. **The master unreachable** (today's normal state): a box under REFRESH,
   "THE MASTER SERVER CANNOT BE REACHED", the host and the reason as the
   client met it, that the page asks again every 15 s while the list is
   shown, and that the LAN's games, the direct connect, the favourites
   and the recent servers all work without it. The last list's rows stay
   when a later request fails ("The games below are from its last
   answer"). The filters are not drawn over no list at all. The
   favourites and the recent servers say in one line that they are
   joined at the address kept.
6. **JOIN an internet game** takes ADR 0141's path: `--connect
   <endpoint> --fingerprint <its certificate>` (the listing's endpoint and
   fingerprint, pinned, PROTOCOL.md's client step 2), with the callsign,
   Mech and password as before. Step 3 (STUN and hole punching) is not
   built.
7. **Favourites and recent servers** are kept in `multiplayer.txt`, where
   the callsign is (`favourite=` and `recent=` lines: address,
   certificate or `-`, name, between tabs). A star on every row of every
   list toggles a favourite (kept at once); the last ten servers joined,
   from any list or a direct connect, newest first and each server once
   (the same certificate, else the same address), are the recent ones.
   Each is joinable without the master: at its kept address with its kept
   certificate pinned (a direct connect keeps none: the first connection
   records it, as before), or, when the master lists the same certificate
   now, at its listed endpoint, and when the LAN's browser hears it, as a
   found game. A kept server the master or the LAN lists shows its live
   entry (pilots, map, "listed now"); one listed nowhere says "not listed
   now" and how it will be joined.
8. **The master's address** is `mercs_master::master_url()`: the default
   `https://master.openmercs.com`, the lever `MERCS_MASTER_URL`. Whether
   a listed game can be joined is `mercs_master::listing_version()`
   against its listed `version`.

### Ping

The internet's rows show a ping only when the LAN's browser hears the
same certificate (a listed server on this network), from that browser's
own query. Otherwise there is no ping column, for three reasons: the
listing carries no discovery port (and the master's protocol was not to
change this round); a server's discovery responder answers only its own
networks (`ResponderOptions::answer_anyone` is false in `mercs-server`),
so a query from the internet is refused even at the default port; and a
home host forwards the game's port, rarely 47199. A column of dashes
would have been the honest result. A later ping can come from the game's
own handshake (a QUIC connect to the endpoint measures the round trip
without joining), or from the responder answering anyone when its server
is listed, with the listing naming its discovery port.

## Consequences

- The internet's games can be found and joined from the title once the
  master is deployed; until then the page says it cannot reach it, and
  everything else works.
- A favourite whose server moved keeps working when the master lists its
  certificate at the new address; one whose certificate changed (a server
  started with `--fresh-cert`) is refused at the pin, as a found game
  would be.
- `multiplayer.txt` gains lines an older build ignores (it reads only
  `name`, `address` and `mech`); an older build that saves the file drops
  them.

## As built

- **`mercs-client/src/net_browser.rs`** (new): the row (`Listed`, from
  and to `mercs_master::ListedServer`), the filters (`Filters`, their
  `Query` and its `mercs_master::ListQuery`), the order (`Sort`), the
  `Source` trait with the master's (`Master`, `mercs_master::Master::list`)
  and the tests' fakes, the list's thread and its timing (`Internet`:
  `tick`, `refresh`, `take`, `shown`), the kept servers (`Saved`, its
  settings line, `remember`, `toggle_favourite`), and the self-test's
  stand-in (`stand_in`: `mercs_master::stand_in::StandIn` serving the
  rows; `stand_in_unreachable`: a loopback port nobody answers).
- **`net_shell.rs`**: the page's `list` (`List`), the pick in whichever
  list (`Pick`), `Target::Pinned` (a listed game, a favourite, a recent
  server), the favourites and recent servers read and written with the
  callsign (`load_from`, `save_to`), `star`, `master_query` (what the
  master is asked while the list shown needs it, `None` otherwise),
  `lan_ping`, `live`, `live_lan`; the self-test's lever
  `MERCS_NET_SHELL_AUTO=internet` (the page opens on its internet list and
  joins the first joinable game listed).
- **`net_page.rs`**: the list switch, the LAN list as before (now with a
  star), the internet list (REFRESH and its line, the unreachable box,
  the chips, the rows), the kept lists, the row with a star
  (`server_row`, the saved-career row's look with a warning line and a
  star that takes its own press), the chips. The strap reads "A NET GAME
  ON THIS NETWORK OR THE INTERNET, OR AT AN ADDRESS" (`campaign.rs`).
- **The client depends on `mercs-master`** (a path dependency, its
  `authorised()` entry in `mercs-app`'s architecture test); `Cargo.lock`
  gains only that edge.
- Not built: the star by the pad and the keys (round eight built it:
  *Round eight* below); no ping for a game the LAN does not hear
  (*Ping*); STUN and hole punching (PROTOCOL.md's client step 3).

### Seen working

All on this PC, bound to `127.0.0.1` only; nothing asked a public host.

- **The client's tests** (`net_browser`, `net_shell`, 16): the 5 s floor
  (a REFRESH held to 5 s, the list asked again at 15 s while shown, a
  filter change asked at the floor), nothing asked while the LAN's list is
  shown or the page is closed (a minute of frames, none sent), the
  filters (each, and in the query; this version only by default), the
  version mismatch's and the unreached server's lines, the order, the
  master unreachable keeping the last rows, an internet game joined at its
  endpoint with its certificate pinned (`--connect [2001:db8::7]:47100
  --fingerprint ...`) and remembered first among the recent, a favourite
  joined where the master lists its certificate now or where it was kept,
  favourites and recent servers written to `multiplayer.txt` and read back
  the same, the ten recent kept; and the list read from
  `mercs_master`'s stand-in on the loopback through the list's thread (the
  query carried `version=...&region=OC&not_full=1`), an absent master's
  reason ("no connection: 127.0.0.1:...: ... actively refused it").
- **Stills** (`--selftest-net-shell`, `MERCS_RENDER_SIZE=1920x1200`,
  `<lane-scratch>\net-browser\stills\`), the master
  `mercs_master`'s stand-in on the loopback, asked by the page's own list
  thread: `net-shell-internet.png` (five games, this version only off: one
  on `0.1.0-p21-...` saying it refuses this one, one saying nobody has
  reached it), `net-shell-internet-filter.png` (MAP FRE2, NOT FULL, THIS
  VERSION ONLY: two shown of five), `net-shell-favourites.png` (one the
  master lists now at a new address, "listed now"; the LAN's game; one
  listed nowhere), `net-shell-recent.png` (a listed game, a direct
  connect, a game at an IPv6 endpoint), `net-shell-internet-unreachable.png` (the box,
  the reason as met), `net-shell-favourites-no-master.png`; ADR 0141's
  four stills as before.
- **A live join through the real Worker**
  (`<lane-scratch>\net-browser\live-join\`, driver
  `tools\live_join.py` beside it): `wrangler dev --ip 127.0.0.1` from
  this worktree's `tools/master-server`; a release `mercs-server --map
  FRE2 --mech cat00std,tbr00std --pilots 2 --bind 127.0.0.1 --port 47170
  --fresh-cert --master http://127.0.0.1:18797` ("master: listed as ...
  as version 0.1.0-p22-077f5a1e4f-dirty"); the release client with no
  arguments, `MERCS_MASTER_URL` at the Worker,
  `MERCS_NET_SHELL_AUTO=internet`, LAN discovery at a dead loopback port.
  The page asked the master ("the master lists 1 game(s) (43 ms)"),
  joined `--connect 127.0.0.1:47170 --fingerprint 5586cef1... --name
  Hanson --mech tbr00std`; the server: "Hanson asked for tbr00std: slot 1
  flies it", "Hanson joined as pilot 1 (slot 1, connection 1)"; the
  client: "welcomed to FRE2 as slot 1", the prediction agreeing 583 of
  583 over 20 s; back on the page, which asked the master again. The
  window's capture after it missed the client's window (it caught the
  desktop), so the page back is told by the log alone. Every process
  stopped after.

### Round eight

The owner's round-seven flight: the star answered the mouse alone. Before
the change the pad's Right from a row already reached the star, and Tab
did; the keys' arrows did not (egui's ArrowRight left the focus on the
row: the test below failed there on round seven's row). The star is now
a control beside its row: the row's own press stops short of it, and the
star is lit when it has the focus, so ArrowRight and ArrowLeft move
between a row and its star as the pad's Right and Left do.

- **The test**: `campaign::screens::net_page::tests::the_star_is_reached_by_the_pad_and_the_keys`
  (the pad's Down to a row, Right to its star, A stars the server, A
  again unstars it, Left back to the row; ArrowRight and ArrowLeft the
  same; Tab from a row to its star, then to the next row and its star;
  Space presses it).
- **Stills** (`--selftest-net-shell`'s star stage, the release build of
  `00d15175`'s tree, `MERCS_RENDER_SIZE=1920x1200`,
  `<lane-scratch>\gui-polish\stills\`, each looked at): the pad's
  Down eight times put the focus on Gray Death Legion's row (the title's
  own buttons never took it, so the stage needed no change), Right on
  its star (44 points square, right of the row), A starred it:
  `net-shell-internet-star-pad.png` (the focus ring round the filled
  star). Then Tab to Eridani Light Horse's row, Tab to its star, Space:
  favourites Gray Death Legion and Eridani Light Horse,
  `net-shell-internet-star-keys.png` (both stars filled, the ring on the
  second). The stage's log names each focus's rectangle; which controls
  the first seven Downs passed through is not printed.

### Round eight: the page draws what comes without input

The orchestrator's smoke test of round eight's flight build
(`Fly-Fleet.ps1 -Net -Title -LocalMaster -Map FRE2`, the page set to join
from INTERNET by itself) never joined: the page asked the master once, was
told "0 game(s)" (the server registered 3 s after it listened, ADR 0160's
*Round eight*), and asked nothing more in three minutes. The shell's loop
draws a frame on input, an immediate repaint, media, a budget, the
environment busy or the title animating; "a settled screen repaints on
input alone". The page's tick (the master's answers read, the 15 s
refresh sent, the LAN's replies read, the way in's stage and end) ran only
inside a frame, and the 100 ms repaint the page asked egui for was never
drawn (the loop honours only a repaint asked for at once). So nothing on
the page moved without input: not the internet list's refresh, not an
answer from its thread, not a LAN game found, not a join's way in ending.

**Decision.** The loop already polls (`ControlFlow::Poll`: the pad is read
on every pass), so the fix is a cheap look in `about_to_wait`, not a
`WaitUntil`, which would change how often the pad is read. While the
title shows, each pass asks `net_shell::Page::wants_frame(now)`:

- a closed page: no;
- a join waiting for its "joining" line to be drawn (the frame that draws
  it is the one the loop leaves after): yes, at once;
- otherwise at most every `LOOK_EVERY` (100 ms) the page ticks (the same
  tick a frame runs: replies and answers read, a due request sent) and
  compares what it draws that its threads, sockets and clock change
  (`Shown`: the LAN's games with their pings to the millisecond, the
  master's requests sent, one in flight, the last answer, how old the
  answers read, the way in's stage, a refusal, the pick): a frame only
  when it differs. The frame's own tick records the same, so a frame
  drawn for input is not followed by another.

The look comes first in `about_to_wait`, ahead of the other reasons for
a frame, and a frame it wants is a **repaint due**, not a redraw alone.
The first build of this fix put it last among them as one more reason to
request a redraw: its unit tests passed and the live run below did not
ask again. The live title asks for every frame, so the look after it
never ran; and a redraw presents the last UI layer without running the
screens (the page's tick among them) unless a repaint is due.

A settled page asks for nothing but its age line ("just now", "2 s ago",
...): about one frame a second while a list needing the master is shown,
which is the line being true. The LAN's list draws when a game comes, goes
or its ping changes (a query every 3 s). The look itself is a channel's
`try_recv`, two non-blocking socket reads and a short comparison, ten times
a second.

- **The tests** (`net_shell::tests`):
  `the_open_page_asks_for_frames_only_while_it_waits_on_something` (the
  first ask, its answer drawn with no input; between it and 15 s, 12 or 13
  frames, the age line's, and no request; the request at 15 s; a game
  listed after the first ask drawn, picked and its way in started by the
  self-test's lever; the way in's stage and its refusal each drawn),
  `a_join_asks_for_the_frame_that_draws_its_line`,
  `a_lan_reply_is_drawn_without_input` (a loopback responder found by the
  page's browser, looked at only).
- **Live** (the smoke test's arguments against this lane's release build,
  `<lane-scratch>\net-refresh\live.sh`: `wrangler dev --ip 127.0.0.1
  --port 8797` with a fresh state per run, a `mercs-server --bind
  127.0.0.1 --master http://127.0.0.1:8797 --map FRE2 --pilots 4`, three
  bots, the client at the title with the flight's environment and
  `MERCS_NET_SHELL_AUTO=internet`; nobody touching it; client lines
  stamped as they came). The server started 5 s after the client's first
  ask (`run-late\`): `08:06:26.061 asking the master`, `08:06:26.184 the
  master lists 0 game(s)`; the server listed at :31.547;
  `08:06:41.101 asking the master` (15.04 s after the first),
  `08:06:41.204 the master lists 1 game(s)`, `joining the master's
  "OpenMercs-fleet"`, `reached`, `08:06:41.449 welcomed to FRE2 as slot
  2`; the server: "Hanson joined as pilot 2". The same run with the first
  build of this fix (`run-late-first-build\`) asked once and never again
  (the fault above). The server first (`run-first\`): asked at :29.134,
  1 game, welcomed at :29.497. Every process stopped after each run
  (client, server, bots, wrangler and workerd; none left).

### For the owner's flight

- Open MULTIPLAYER, press INTERNET: the box says the master server
  cannot be reached, with the reason this PC meets for
  `master.openmercs.com` (not deployed). THIS NETWORK, the direct
  connect, FAVOURITES and RECENT work as before.
- Join the R2's server by its address, then open RECENT: it is there;
  star it, quit, start again: FAVOURITES has it, and joins it.
- With a local Worker (`tools/master-server/README.md`, *Running it
  locally*) and `MERCS_MASTER_URL=http://127.0.0.1:<port>` on this PC, a
  server started on this PC with `--bind 127.0.0.1 --master
  http://127.0.0.1:<port>` is listed under INTERNET and joins from it.
- Leave INTERNET open without touching anything and start a server
  then: it appears within 15 s, and the line beside REFRESH counts the
  seconds ("4 s ago"). THIS NETWORK likewise shows a LAN game found with
  no input.

## Amendment, 2026-12-08: co-op lobbies and the lock

- **How a passworded game appeared before**: listed with nothing marking it.
  The page's PASSWORD field went with the join to any game, and a game that
  wanted one refused a join without it (`RefuseReason::Password`, the page's
  line "Type the host's password in the page's Password field"). A passworded
  co-op lobby takes the nearest thing: **listed**, with a padlock on its row
  (a drawn padlock, so the glyph atlas is untouched), and the password asked
  at the join. The owner's open question (a lock in the list, or hidden and
  joined by a code) stays open: the host has a setting, off by default,
  that hides a locked lobby from the list (HIDE A LOCKED LOBBY on the CO-OP
  tab).
- The MODE filter steps through `melee`, `team` and `coop`. A `coop` row
  reads "n of 4 pilots, co-op, preset, region". Picking one changes the
  footer's JOIN to JOIN CO-OP; a locked one with the password field empty
  says "<name> is locked: type its password in the Password field" and
  offers no button yet. JOIN CO-OP takes the way in a listed game takes
  (directly, then through the host's router, ADR 0160) with the row's
  certificate pinned, then the lobby's own hello with the password's proof;
  the lobby's refusal for a wrong one is the lobby page's error as before.
  The password also rides the match's join the lobby launches
  (`--net-password`), because the match host asks the same one.
- Not done: a co-op lobby kept as a favourite or among the recent servers
  joins as a net game (its row has no co-op join there).
