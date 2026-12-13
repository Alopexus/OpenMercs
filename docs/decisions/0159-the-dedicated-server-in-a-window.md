# ADR 0159: The dedicated server in a window

- Status: **Built**, 2026-11-05, by the fleet's `server-gui` lane (round
  seven). The dedicated server's hosting only: no `RULE` version, nothing
  the simulation reads, no wire change (protocol 22), no new crate in
  `Cargo.lock` (the client gains a path dependency on `mercs-server`).
  **Amended** 2026-11-06 by the fleet's `gui-polish` lane (round eight):
  the owner's answer on the executable (§1), the map list opening on the
  chosen map (§3), the running page's pane at the window's first size
  (§4), and their evidence (*Round eight*).
- Related: [ADR 0154](0154-the-dedicated-servers-full-screen-console.md)
  (the full-screen console, the status model, the shared commands),
  [ADR 0143](0143-the-dedicated-server-for-strangers.md) (kick, ban, the
  `--config` file, `--log`), [ADR 0021](0021-the-shell-ui-system.md) (the
  shell's UI system).

## Context

The owner: "the openmercs dedicated server GUI". Round six gave the
dedicated server a full-screen terminal console (ADR 0154) and built its
status as a model of its own (`mercs_server::status::ServerStatus`,
`HostHandle::status()`) and its commands as a module both consoles share
(`mercs_server::console`), so that a graphical server reads the same
snapshot and means the same by a command.

## Decision

### 1. Where it lives: a mode of the client's executable

ADR 0021 keeps `egui` inside `mercs-client` alone, and the client paints
its UI on the CPU (Route A: `ui::UiHost` runs the toolkit, `UiPaint`
rasterises its meshes into a layer). So the server's window is **a mode
of the client**: `mercs-client --server-window [server options]`. It hosts
the match **in this process** through `mercs-server`'s library, as the
client's listen server will later; the client gains a path dependency on
`mercs-server` (its row in `authorised()`). The headless `mercs-server`
binary keeps its behaviour and links nothing new: `cargo tree -p
mercs-server` has no `egui`, `winit`, `wgpu` or `softbuffer`, and the
Linux check passes.

The window presents through `softbuffer`, the shell's own CPU path, and
opens no GPU device: a server window beside a game holds none of the
GPU's memory or queue, and a hosting machine needs no graphics driver
beyond the desktop's. The page is drawn by `campaign::draw_server_window`
(`screens::server_page`, beside the menu pages whose controls it is made
of); the window's state and its loop are `crate::server_window`.

**The owner's answer** (2026-11-06, `FLIGHT_CHECKLIST_7.md`, question 3:
a mode of the client's exe or an exe of its own): keep it a mode of the
client's exe; "shortcuts can be created for specific running modes for
end users with the installer (not yet built)". So no `mercs-server-window`
binary: the installer, when it is built, gives the window a shortcut of
its own (`mercs-client.exe --server-window`, perhaps with
`--config <file>` or `--server-window-start`), as it may for the other
modes a player starts.

`--server-window` is read before the net game's argument check and before
`MERCS_PRJ` is: every other word is the server's own (any option
`mercs-server` takes, `--config` included), refused as the headless
server refuses a word it does not know. `--server-window-start` opens the
window running the server its options describe, as START would (for a
launcher). With no options at all the window opens on its own config file
(`server.cfg` in the settings directory, `%APPDATA%\Mercs`) if one was
saved.

### 2. One way to start a server: `mercs_server::launch`

What both need of the server's start moved out of `bin/mercs-server.rs`
into the library, unchanged in what it says and in its order:

- `launch::USAGE` and `launch::known_options()` (the options the usage
  names); `launch::options(argv)` (the command line over `--config`'s
  file, the command line winning);
- `launch::begin(args)` (`--log` opened; the `--config` line said);
- `launch::start(args) -> HostHandle` (the archive, the rules, the
  match's assembly, the relief warmed, the certificate, the bans, the
  host's configuration, the host started and its listening line);
- `launch::report_lines(report)` and `launch::say_report` (the end's
  lines);
- `launch::settings_file`, `launch::default_cert_file`.

The binary is now its `main` (`options`, `begin`, `run`), `run` (the help,
`start`, the console, `join`, `say_report`) and the plain console. Its two
unit tests moved with the usage into `launch::tests`, unchanged. The
server's integration tests are untouched.

**The config file both read** (`cli::Args`): `Args::config_text` writes a
config that `Args::parse_config` reads back to the same options, a line an
option in the usage's order, a flag by its name; a value is put in quotes
where it would read otherwise (spaces at its ends, a quote or `=` at its
start, a flag's off-word `false`, `off` or `no`). So that a quoted value
is its value, `parse_config` now takes `name "no"` as the name `no`; an
unquoted off-word leaves an option off as before (`password no` is still
no password), and a flag's off-word in quotes is still off. `Args` gains
`set`, `set_flag`, `remove` and `PartialEq`.

### 3. The settings page

The options a host sets, each field's hint the server's own default (an
empty field is not written, so the server's default holds):

- **The server**: name, password, bind address (127.0.0.1 this machine
  alone; 0.0.0.0 every network, the firewall may ask), port, LAN discovery
  port.
- **The map**: the MercNet maps beside the archive (id, name, the mode,
  the starts), or a scene of the campaign (the archive's mission scenes,
  `mission_runtime::mission_scenes`); the mode is the map's, a scene's a choice (free for all or
  team). **The MercNet maps are a list of their own** (round eight), about
  five rows tall inside the page, which **opens on the chosen map**: its
  row at the list's top (as far as the list goes) when the window opens,
  after LOAD and back from a match (`ServerWindow::show_place`), once the
  archive's maps are read. Round seven's list was the page's own rows,
  BAS1 first, so FRE2 chosen sat seven rows down (the owner's flight).
  The list scrolls itself; the page around it scrolls as before.
- **The match**: the rules (Enhanced, Classic, Custom with its file),
  pilots, regeneration, end after; **the Mechs offered** (`--mech`), the
  archive's spawnable Mechs as chips, seat by seat in the order chosen.
- **Files**: the archive (`--prj`, else `MERCS_PRJ`), the bans file or
  none, the log file, the certificate or a fresh one.
- **Advanced**: a leaver's slot kept, the lag compensation's cap, the
  watchers, the snapshot rate, the ground built ahead and its threads.
- **The config file**: LOAD and SAVE in `--config`'s format
  (`mercs-server --config <file>` starts the same server); options the
  page does not show (the self-test levers, `--link`) are kept as a file
  gave them and written back.

START: `launch::begin` and `launch::start` on a thread of their own, the
page showing the log as the match assembles; a start that fails says why
in the footer and stays on the settings.

### 4. Running

What the full-screen console shows, laid out for a window, resizable:

- **The header**: the server's name, the map, the match's clock, the
  pilots seated of the slots, the address.
- **The log** (left): every line said (`log::capture`, as the full-screen
  console takes them; the figures of every second to the log file alone,
  the health showing them) and every line typed (`> kick 1`), wrapped as
  the console wraps them (`screen::wrap`) and coloured by `status::tone`
  in the shell's palette (joins green, leaves, kicks and bans amber,
  refusals red, typed white); following the newest unless scrolled up (the
  wheel, PgUp, PgDn; Esc back), a mark saying how many rows are newer.
- **The command line** under it: the full-screen console's own
  (`screen::View`: its editing, history and Tab's candidates, the hint row
  naming them, the current one in brackets), carried out through
  `console::run`.
- **The pane** (right): the match (mode, rules, clock and tick, running,
  password, address, discovery, protocol and build); **the pilots and
  watchers**, a row each (name; slot, pilot or watcher, Mech, squad in a
  team game, ping, loss, kills and score, time, key) with **KICK** and
  **BAN**; a kept slot's row ("left: kept 41 s") with BAN alone; **the
  bans** with **UNBAN**; the last second's **health**.
- **The pane's layout** (round eight). Round seven stacked all of it in
  one scrolling pane, so at the window's first size (1280 by 800) with
  four pilots the pilots' rows pushed the health below the pane's fold
  (the owner's flight), and the hint row under the command line ran on
  under the pane. Now **the match and the health are held at the pane's
  head** and **the pilots, watchers, kept slots and bans scroll in a list
  of their own under them**: what says whether the server is well never
  leaves the window, however many pilots. Of the choices (the whole pane
  scrolling with the health pinned, more compact rows, another layout),
  this one is the only one that holds for sixteen pilots without the
  health moving, and it reads top to bottom as the full-screen console's
  pane does (the match, then the people). To keep four pilots in view at
  1280 by 800 as well, the blocks are tighter: the match in four lines
  (the mode, rules and password; the clock, tick and time running; the
  address and discovery; the protocol and build), the listing's line
  under them when listed; the health in two (the tick's mean and max,
  busy and overruns; the bytes up and down, the view lag and the
  rewinds); and a pilot's row in two lines, the name with who it is
  (slot, pilot, Mech, squad) and KICK and BAN on the first, the figures
  across the row's whole width under it (the row grows where they wrap).
  The hint row wraps to two lines at most under the log's width, an
  ellipsis past them.
- **END MATCH** and **STOP SERVER** in the footer.

**Every button is a console line**: KICK is `kick <slot>`, BAN `ban
<slot>`, UNBAN `unban <name>`, END MATCH `end`, STOP SERVER `quit`, each
logged and shown as a typed line is and carried out by `console::run`. A
slot names one seated connection or one kept slot exactly, where two
pilots may share a name. KICK, BAN, END MATCH and STOP SERVER ask to
confirm (Enter confirms, Esc cancels); a confirmed kick or ban whose slot
has changed hands since (another key there) is not carried out and says
so.

Closing the window stops a running server as `quit` does
("mercs-server: stopping (the window closed)") and says its end.

### 5. After the match

The end report: how it ended (its objectives, ended by the host, a
squad's win, or stopped before it ended), the final scores (`HostReport::
scores`, best first), the ticks and overruns, and the lines the headless
server says at its end (`launch::report_lines`), the log beside them.
SETTINGS goes back to the settings; START AGAIN starts the same settings
again. The log file is closed at the host's end and opened again by the
next start.

### 6. Input from a file, for a run nobody sits at

`MERCS_SERVER_WINDOW_INPUT=<file>`: each line appended to the file is
input to the window's toolkit, in the window's pixels, as the platform
would hand it (`click <x> <y>`, `wheel <x> <y> <lines>`, `text <words>`,
`key <name>`; `server_window::Remote`, through `UiHost::push_event`). A
test's lever, like the shell's `MERCS_SHELL_PAD_SCRIPT`. It exists because
neither posted nor real input reached the window from outside on this PC:
winit answers a posted move into the window with `TrackMouseEvent`, and
Windows, the real cursor elsewhere, sends a leave at once, so egui never
had a pointer for the click; and with the real cursor placed, an
Explorer "Backstop Window" lay over every window on the unattended desk,
so real clicks reached that instead. The pictures are still taken from
outside (`PrintWindow` of the window's client area).

### 7. List on the internet (ADR 0157, taken in after the first build)

Lane master-client's `--master on|<url>` and `mercs_server::listing` were
merged in (70874f47) and their start moved into `launch`: `launch::USAGE`
names `--master` (37 options), and `launch::start` returns `Started {
handle, listing }`, the listing (`listing::start`, after the host
listens) kept while the host runs and dropped after it is joined, so it
removes the server from the master's list, by the headless binary and the
window alike. The settings page's **List on the internet** switch writes
`master on`, or `master <url>` when a master is typed in the field it
opens (empty: the default master, `MERCS_MASTER_URL` else
`https://master.openmercs.com`), with a line that strangers need the port
open (bind 0.0.0.0, forwarded). The running page's match panel shows the
listing's line (`ServerStatus::listing`, `Listing::line`), amber when the
last call failed, as the full-screen console's pane does.

### 8. What waits

- **A live listing from the window**: the window was not run against the
  Worker under `wrangler dev` (ADR 0157's local run is the headless
  server's); the window's listing goes through the same `listing::start`.
- **A launcher's start**: `Fly-Fleet.ps1` starts the headless server in a
  console window; starting the window instead (`mercs-client
  --server-window-start <its server options> --log <file>`) is a change the
  orchestrator makes there (the lane's notes give it).

## Consequences

- A host moves between the window and the headless server with one file:
  the window's SAVE is the headless server's `--config`, and a config
  written for the headless server opens in the window.
- The client links `mercs-server` (and through it `crossterm`, already in
  the lock); its executable grows by the server's code. The headless
  server links nothing of the client's: `cargo tree -p mercs-server` has
  no `egui`, `winit`, `wgpu`, `softbuffer`, `cpal` or `gilrs`, and
  `Cargo.lock` gains only the client's new edge.
- A quoted off-word in a config (`name "no"`) is now that value where it
  was the option left off; an unquoted one reads as before.

## Verification

**Tests.** `cli::tests::options_written_as_a_config_read_back_the_same`
(values with spaces at their ends, a quote, an `=`, a flag's off-word; a
line break refused). `launch::tests` (the two tests moved from the
binary, unchanged). `tests/launch.rs`: the binary's `--help` is the usage
line, a misspelt option and a missing config file stop it with the same
lines and exit 2, and with no archive the start's first error (no
archive needed); with the archive, a config written by
`Args::config_text` starts the binary (`--config` and nothing else:
listening on the loopback with the config's name, `quit` on its plain
console), and a server started through `launch::start` listens where it
was told, publishes its status and says its end. In the client,
`server_window::tests`: a config saved by the window, read back by the
headless server's own reading (`launch::options` with `--config`), is the
window's options; a headless config opens in the window with the options
it does not show kept and written back; a pilot's row's Kick and Ban, End
match and Stop server are `kick <slot>`, `ban <slot>`, `end` and `quit` as
`console::parse` reads them, and a confirmed kick whose slot changed hands
is not carried out; the command line's Tab, history and Enter are the
console's; the log takes the console's tones and keeps 5,000 lines.
`status::tests`: the end's client lines are plain.

**Run for real** (2026-11-05, this PC, release build): `mercs-client
--server-window --config <scratch>\gui.cfg --map FRE2 --name "Window
test" --bind 127.0.0.1 --port 47181 --discovery-port 47182 --pilots 4
--mech cat00std,tbr00std --password mercs --fresh-cert --bans <scratch>
--log <scratch> --end-after 900 --rejoin-grace 120`, `MERCS_PRJ` set,
three `mercs-bot`s on the loopback (`--password mercs`, Bot3 flying 50 s),
the window driven through its input file and captured from outside
(`PrintWindow`). Seen, each capture looked at: the settings page (the
MercNet maps with FRE2 chosen, the Mechs offered as chips with the
Catapult and the Timber Wolf lit, the files and the advanced options with
the defaults as hints, the campaign's scenes); START, the log opening on
the assembly's lines and the listening line green; three pilots seated
with their rows; `st`, Tab (`status`), Enter, the status's lines;
`kick B`, Tab twice (`kick Bot2`, the hint row `Tab: Bot1 [Bot2] Bot3`);
Kick on Bot2's row, the question, KICK (`> kick 1`, Bot2 left, kicked);
Bot3's flight ending, its row a kept slot (`left: kept 115 s`, BAN alone);
Ban on it, the question, BAN (`> ban 2`, the slot freed, `bans.txt`
holding its key), the bans with Bot3; Unban (`> unban Bot3`, the file
empty again); PgUp (`17 rows newer below`), Esc back; the window dragged
to 1000 by 680 (the log wrapped again, a row growing to three lines); End
match, the question, END MATCH, the end report (ended by the host at its
tick, the three scores, the end's lines); START AGAIN; Stop server, the
question, STOP SERVER, the report (stopped before the match ended);
SETTINGS, SAVE (the file above). Then `mercs-server --config <that
file>` alone, its input a pipe: the same server (`Window test listening on
127.0.0.1:47181 (UDP), discovery on UDP 47182`, a password, the bans
file, FRE2 with the Catapult and the Timber Wolf), `status`, `quit`.

The run found what the tests had not: the pilot's row clipped its
figures where they wrap (the row now grows), PgUp held at the newest by
the log's own stick to the end (let go for the frame a page is asked), the
end page's log opening scrolled short (it follows the newest when the
match ends), and the end's client lines coloured as refusals (`refused
None`; now plain).

**After master-client's merge** (release build at the merge): the window
opened with `--master http://127.0.0.1:18799` (nothing listening there)
showed the List on the internet switch on with that master in its field;
START listed through `listing::start` (`master: listing "Window test" at
http://127.0.0.1:18799`), the match panel showing the listing's line in
amber (`master: registering: no connection: ... the server runs on and
tries again in 30 s`), and STOP SERVER ended it. `list_on_the_internet_writes_master_on_or_its_url`
holds the config's `master on` and `master <url>` both ways. The window
was not run against the Worker under `wrangler dev`.

**Round eight** (2026-11-06, this PC, release builds, the window at its
first size, 1280 by 800, bound to `127.0.0.1:47185`, discovery 47186,
`--map FRE2 --mech cat00std,tbr00std --password mercs --fresh-cert`,
driven through its input file and captured from outside; every capture
in `<lane-scratch>\gui-polish\` and looked at):

- **Before**, the flight build `8b920b11`: `before4\01-running-4.png`
  (four pilots: the health's heading under the hint row, below the
  pane's fold, and the hint row running on under the pane);
  `before16\01-running-16.png` (fifteen pilots: the rows down to Bot5,
  no health); `beforeset\02-settings-map.png` (the map list as the page's
  own rows, BAS1 first with FRE2 chosen out of sight).
- **After, four pilots** (`after4\`, the lane's first build): the match
  in four lines, the health in two, the four pilots' two-line rows
  and the bans all in view (`01-running-4.png`), the hint on two lines;
  KICK on Bot2's row asks (`02-kick-confirm.png`), Esc cancels
  (`03-cancelled.png`).
- **After, sixteen** (`after16\`, `--server-window-start --pilots 16`,
  fifteen `mercs-bot`s on the loopback, 15 of 16 seated): the match and
  the health at the pane's head (tick mean 0.49 ms, max 0.69 ms, busy
  10.4 %), the pilots' list from Bot1 under them (`01-running-16.png`);
  the wheel on the list, Bot7 to Bot11 shown, the match and the health
  where they were (`02-scrolled.png`); the list's end, Bot12 to Bot15
  and *Bans 0, nobody is banned* (`03-scrolled-end.png`). Closing the
  window ended the match; each bot said "closed by peer: the match
  ended" (Bot1's prediction: 2,059 of 2,059 server states agreed).
- **The settings.** The first capture after the change found the map
  list **one row tall** (`afterset-floor\02-settings-map.png`: FRE2 at its
  top, alone): inside the page's own scroll egui gives a scroll area the
  room left below its top in the page's view, and no less than its
  `min_scrolled_height`, 64 points by default; the list sits near the
  page's foot, so the floor set it. `min_scrolled_height(MAP_LIST)`
  (`00d15175`) makes its height its own. Then (`afterset\`): the page
  opening as before, the list below the fold (`01-settings-open.png`);
  the page wheeled down, FRE2 at the list's top with FRE3 and FRE5 under
  it (`02-settings-map.png`), and further, the list five rows, FRE2 to
  FRE8 (`03-list-whole.png`); the list wheeled to its head, BAS1 chosen
  and SAVE (`05-bas1-saved.png`: "the mode is the map's: a team game",
  the file holding `map BAS1`); the list wheeled to FRE2 and FRE2 chosen
  (`07-list-fre2.png`, `08-fre2-chosen.png`: free for all); **LOAD**:
  BAS1 chosen, the list back from FRE2 to its head where BAS1 sits,
  "Loaded ..." (`09-loaded.png`). With
  the list at its head, the file's map set to FRE5 by hand and LOAD
  again: FRE5 at the list's top, FRE7 under it (`10-loaded-fre5.png`).
  The third place the list is set, back from a match, was not captured.
  The window's build line in these reads `45a6887f58`: the build script
  did not run again for `00d15175`'s one-line change.
- **The client's tests** at `00d15175`: 1,337 passed, 256 ignored, none
  failed (`cargo test -p mercs-client --bin mercs-client`).
