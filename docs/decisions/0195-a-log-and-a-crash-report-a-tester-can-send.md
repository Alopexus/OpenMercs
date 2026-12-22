# ADR 0195: A log and a crash report a tester can send

- Status: **Built**, 2026-11-12, item 1 of the next ten,
  the log and crash bundle. The client's start and the title's Options
  page only: no `RULE` version, nothing the simulation reads, no wire
  change, no new crate. A self-test, a review, a probe, a `--compare` and
  a `--make` print and draw what they did, and write nothing new unless a
  lever asks. Unflown.
- Related: [ADR 0194](0194-finding-the-original-game.md) (the first-run
  setup, whose `install.json` the report holds);
  [ADR 0193](0193-what-a-game-played-draws-by-default.md) (a game played
  told from a run with nobody at it); [ADR 0159](0159-the-dedicated-server-in-a-window.md)
  (another window that is a process of its own); `crash_report.rs` (the
  client lets Windows Error Reporting see a crash, 2026-10-03).

## Context

The client prints to its console and nowhere else. There is no log file
and no panic hook. The review launchers capture standard output and error,
so the owner's flights leave a record, but a tester who double-clicks the
exe and meets a crash is left with a console window that closes with the
game. Nothing they can send says what happened.

Three things were already there to build on: `mercs_net::BUILD`, the
version and the commit the build began from (`-dirty` for a tree with
changes), which the net game already checks; `crash_report.rs`, which
clears the error mode that hid crashes from Windows Error Reporting; and
`campaign::data_dir()`, where the saves, `graphics.json`, `controls.json`
and `install.json` live. (`MERCS_LOG` is something else: a flight's record
of what happened to the player's Mech, written only when asked.)

## Decision

### Where, and for whom

The logs go in a `logs` folder beside the saves (`%APPDATA%\Mercs\logs`
on Windows), one file a start, `log-<time>.log`, named by the start's
time on the player's clock, so the names sort as the starts did. The
newest ten logs are kept, ten crash reports, three problem reports.

**A game played keeps a log; a run with nobody at it does not.** The test
is the one `main` already used to decide whether a start reads the
machine's settings (now `someone_at_the_game`): not a `--selftest...`, a
`--make...`, a `...-probe` or a `--compare`. `MERCS_LOGS=<folder>` makes
any run keep its log there (the tests and this ADR's evidence write to
scratch), and `MERCS_LOGS=off` turns a game played's log off. The
dedicated server's window and the setup's window are processes of their
own and keep none; the setup's lines land in the log of the start that
runs it, since it prints to the same pipes.

### How the console reaches the log

Every print site stays as it is. Three ways to copy them were weighed:

1. **A thread in the game.** Point the game's standard output and error
   at two pipes, and have a thread copy each to the console and the file.
   One process and the least code. But whatever is in a pipe when the game
   dies at once dies with it: an access violation in a driver, a stack
   overflow, an abort, `gpu_wait`'s `TerminateProcess`. That is the line
   that says what happened, and before this change it reached the console.
   Fourteen `std::process::exit` calls would also each need to wait for
   the thread first.
2. **The game as a watched child.** The exe starts itself again as the
   game and copies the child's pipes. Nothing is lost and the exit code of
   any crash is seen. But the process that was started is no longer the
   game: a launcher's `Process.Kill` (Launch-WorldReview.ps1, the package
   check) would leave the game running, a still taken by process id
   (`tools/input-devices/*/title_run.py` hands `-ProcessId` to its shot
   script) would find no window, and the exit code would pass through a
   second process.
3. **Built: a watcher as the child.** The game makes the two pipes, starts
   `mercs-client --log-watch` with the pipes' read ends and a handle on
   itself (inherited; nothing else is), and then points its own standard
   output and error at the pipes. The watcher writes each stream to the
   console, or wherever the game's output went before (a launcher's
   capture, a file), and to the log a whole line at a time. It outlives
   the game, reads the pipes to their end, and reads the game's exit code.
   The game keeps its process id, its window and its exit code, so
   nothing that starts, watches, photographs or ends it changes.

What the watcher costs:

- A second `mercs-client.exe`, with no window, while a game played runs.
  It reads no archive and holds no GPU. It ignores Ctrl+C, so Ctrl+C ends
  the game as before and the watcher stays to read its last lines.
- If the watcher alone were ended (from Task Manager), the game's next
  print would fail, and Rust's `println!` panics on a failed print. It has
  no window to close; a tree kill takes both.
- A line on standard output and a line on standard error printed in the
  same instant can swap places on a shared console and in the log (two
  pipes, two readers); each stream's own lines keep their order. Where
  the two go to two files (the launchers), nothing changes.
- A console takes the watcher's text through the same Windows call Rust
  used (`WriteConsoleW`); a character split between two reads waits for
  its end, and a byte that is no UTF-8 would be shown as U+FFFD (the game
  prints UTF-8 alone, and the one child that shares its output, the setup
  window, is the same exe). Output to a pipe or a file is passed byte for
  byte.
- C code that prints through the C runtime's own handles is not in the
  log (it still reaches the console); none of the client's is known to.
- A log stops growing at 32 MiB with a line that says so; the console
  goes on.
- A shell that started the game in its own console shows its prompt when
  the game has gone, and the watcher may still be writing the game's last
  line then, so that line can land after the prompt. A launcher that reads
  the game's output to its end waits for the watcher as well, which leaves
  within two seconds of the game at the most (a child of the game's still
  holding a pipe), and at once otherwise.

The watcher is Windows only for now. Elsewhere the crash report and the
problem report work, and the log holds the start's lines but not the
console; the Mac's and Linux's packages are still to come in item 1.

### What a log holds

Its first lines, in the file alone (the console shows nothing new):

    OpenMercs log, started 2026-11-12 03:21:31 (UTC+11:00)
    report: build openmercs 0.1.0 b53aaf52fb
    report: system Windows 11 (10.0.26200) (x86_64), AMD Ryzen 7 5800X 8-Core Processor, 16 logical processors, 31.9 GiB of memory
    report: arguments ...
    report: levers MERCS_...=... (every MERCS_ variable set)

then `report: graphics settings {...}` once the settings are read (or
`none` for a run that reads no file), `report: GPU adapter ...` (name,
backend, type, driver and its version, vendor and device ids) as soon as
an adapter is chosen, before anything is built on it, and then everything
the client prints.

### The crash report

**A panic** writes `crash-<time>.txt` beside the logs (a hook laid over
Rust's own, which still prints first): the thread, the message, where, the
backtrace, the frames again as module and offset (`mercs-client.exe+0x1a2b3c`,
which the build's `mercs_client.pdb` names where the exe was shipped
without it), and the start's `report:` lines. It says one line on standard
error naming the file. The hook takes no lock it would wait on.

**A crash no panic hook sees** is written by the watcher when the game's
exit code is an exception's (an `NTSTATUS` of error severity: 0xC0000005
an access violation, 0xC00000FD a stack overflow, 0xC0000409 a fast fail,
and so on; not Ctrl+C's 0xC000013A, and not -1, which .NET's
`Process.Kill` uses): the code and what it means, the start's `report:`
lines, and the log's last 60 lines.

`MERCS_TEST_CRASH=start|adapter|abort` causes one: a panic as the log
begins, a panic once the GPU adapter is known, or an abort (a crash no
hook sees) as the log begins.

### The problem report

**One action makes one zip**, `report-<time>.zip` beside the logs,
holding `system.txt` (the build, the system, the GPU from the newest log
that names one, what is in the zip and what was not found), the newest
three logs, the newest five crash reports, and `graphics.json`,
`controls.json` and `install.json` from wherever this start reads them.
A log past 8 MiB keeps its first megabyte and its last seven.

**Names are replaced in every file**: the user's (`USERNAME`, and the
profile folder's name where it differs) by `<user>`, the computer's
(`COMPUTERNAME`) by `<computer>`, wherever one stands as a word of its own
whatever its letters' case, so `C:\Users\Ann\AppData` loses the name and
`Announce` keeps its letters. The computer's name is replaced first,
whole, where it holds the user's. The files on the player's disk are left
as they are.

**Nothing is sent anywhere.** The zip is stored, not compressed, with the
CRC-32 computed in the client (`reporting/zip.rs`): no crate is added
for either, and `crc32fast` and `flate2` stay out of the client's
dependencies.

It is made two ways:

- **`mercs-client --report`**, before the archive is looked for, so a
  game that does not start can still be reported. It prints the zip's
  path and what it holds and opens its folder with the zip chosen
  (`explorer /select`); `--no-open` leaves the folder closed.
- **REPORT A PROBLEM under the title's Options**, in the page's footer
  beside BACK, under every tab. Options is where a player looks for
  anything that is not play, and the footer is on screen whichever tab
  they opened; the title's own column is the owner's seven entries, and a
  problem report is not a thing to start a game with. The button makes
  the zip, opens its folder, and the footer says which file to attach.

## Checked

**Tests** (`reporting` and its modules, `menu_pages::report_tests`):

- the logs' folder by lever and player: beside the saves for a game
  played, none for a run with nobody at it, the lever's folder for either,
  none for `off`;
- names replaced where they stand as words: a path, JSON's doubled
  separators, another case, forward slashes, quotes, an 8.3 short name, a
  computer named after its user, and `Announce`, `Joann`, `ann_x` kept;
- the oldest logs pruned to the newest nine before a start's own, a
  second start in one second kept last, and nothing else in the folder
  touched (other names, a crash report, a folder named like a log);
- the CRC's standard check value (`CBF43926`) and a long input against a
  CRC computed a bit at a time; a zip written and read back by a small
  reader of its own, from the end record through the directory to each
  local header, every CRC checked;
- a report from a folder of five logs, a crash report and two of three
  settings files: `system.txt` first, the newest three logs newest first,
  the crash report, `graphics.json`; no file holding the name; the GPU
  from the newest log; the two missing files named; the newest three
  reports kept;
- a log past 8 MiB keeping its first line and its last;
- **a start in a child process that panics**, its watcher the test binary
  again: its standard output and error, captured as a launcher captures
  them, hold its lines as printed (an em dash, a line in two writes, each
  stream apart), its log holds both streams and the panic, and its crash
  report holds the message, the place, a backtrace, the frames as
  `.exe+0x...` and the start's lines;
- **a start in a child process that aborts**: exit code 0xC0000409, the
  line printed just before the abort on its standard output and in its
  log, and the watcher's crash report naming the code and holding that
  line;
- REPORT A PROBLEM drawn by the footer's own function in an egui frame and
  clicked: the zip is made in the lever's folder and the line names it;
- the watcher's description of its handles read back and a bad one
  refused; a character split between two reads; the exit codes that are
  crashes and the four that are not; the calendar either side of leap
  days and before 1970, and now with its zone's offset.

**The release client, run for real**, every file of the player's pointed
into `<lane-scratch>\report\evidence\` (`install.json` written there
naming this machine's archive under the user's profile; `graphics.json`
and `controls.json` copies of the owner's, which were read and not
written); the scripts (`evidence-cpu.ps1`, `evidence-gpu.ps1`,
`console-run.ps1`, `console-child.ps1`, `read-console.ps1`) are in
`<lane-scratch>\report\`, the runs' output in the evidence folder's
`runs`:

- A game played with `MERCS_TEST_CRASH=start`, its output captured as a
  launcher captures it: exit 101, the panic and `report: a crash report
  is written: ...\logs\crash-2026-11-12_03-33-12.txt` on its standard
  error, the log opening with its five lines and holding the panic, the
  crash report holding the message, the place
  (`reporting.rs:219:13`), a backtrace with names (the PDB sits beside a
  build's exe) and the start's lines.
- The same in a console window of its own, as a double-click runs it,
  the console's text read back from outside: the panic and the crash
  report's line in the console, then cmd's own line after them.
- `mercs-client --report --no-open`: exit 0 and one line naming
  `report-2026-11-12_03-33-21.zip` and its eight files. Windows' own
  `tar -tvf` lists them; Python's `zipfile` reads every entry as stored
  with a good CRC. `install.json` in it reads
  `C:\\Users\\<user>\\Projects\\...\\MW2.PRJ` where the file on disk
  names the user; no file in the zip holds the user's or the computer's
  name in any case; `system.txt` says the build, the system, that no log
  yet names a GPU, and what it holds.

Then with the GPU (`evidence-gpu.ps1`, under the GPU lock):

- **A game played at the title**, windowed: two `mercs-client.exe` while
  it ran, the game (the started process) and the watcher its child, run as
  `--log-watch 216,196,204,...\log-2026-11-12_04-10-18.log`. A still of
  the window taken by the started process's id (`runs\3-title.png`) shows
  the title. `Process.Kill`, as the launchers end a run: exit -1, no crash
  report, and no `mercs-client.exe` left three seconds later. The log
  holds the start's lines, `report: graphics settings {...}` (the copy's
  rows), `report: GPU adapter NVIDIA GeForce RTX 3090 (Vulkan,
  DiscreteGpu), driver NVIDIA 610.88, vendor 0x10de device 0x2204`, and
  every line the run printed, as its captured standard output has them.
- **A crash once the adapter is known** (`MERCS_TEST_CRASH=adapter`):
  exit 101, and a crash report holding the message, the place, the
  backtrace, the settings and the adapter with its driver.
- **`--report` again**: eleven files (the newest three logs, the four
  crash reports, the three settings files, `system.txt` naming the RTX
  3090 and its driver from the newest log); Python's `zipfile` reads it
  whole, and no file in it holds the user's or the computer's name.
- **The shell's self-test**, a run with nobody at it and no `MERCS_LOGS`:
  its 57 stills, `shell-title-options.png` and
  `shell-title-options-controls.png` with REPORT A PROBLEM beside BACK,
  and still no `logs` folder in `%APPDATA%\Mercs`.
- **A console window of its own** again, crashing once the adapter is
  known: the console holds every line the run printed, the panic, the
  crash report's line, then cmd's. The client's test child run the same
  way prints an em dash to each stream, and the console's text holds both
  dashes and no U+FFFD (`runs\8-console-child.txt`).
- No `mercs-client.exe`, cmd or ping was left running after the runs.
- `%APPDATA%\Mercs` had no `logs` folder before and has none after, and
  the owner's `graphics.json` and `controls.json` kept their times.

## Consequences

- A tester's crash leaves a file that says what happened, and one click
  or one command gathers it with the settings into a zip with no names in
  it.
- The owner's flights through the launcher keep logs in his own
  `%APPDATA%\Mercs\logs`, as any game played does. A driver that plays the
  game with nobody at it (no self-test flag) logs there too unless it sets
  `MERCS_LOGS` to its scratch folder; the fleet's drivers should.
- A packaged build's backtraces are symbol-less without its
  `mercs_client.pdb`; the module and offset lines are there for it.

## The PDB beside the package (the owner, checklist 18, 2026-11-13)

Asked whether each packaged build's `mercs_client.pdb` should be kept beside
the package, not in it, under the build's commit (question 3), he answered
"Yes." `tools/package-client.ps1` now keeps it in `<Output's
parent>\symbols\<commit>\mercs_client.pdb` (or `-Symbols <folder>`) with a
`symbols.json` naming the commit, the exe's sha256, the GUID and where the
PDB came from, and `package.json` says where it was kept. The PDB kept is
the one whose GUID the exe's debug record (`RSDS`) names, read from the PDB's
own info stream; a release exe records the bare name `mercs_client.pdb`, so
the script looks in `<Target>\release` after the linked path, and a PDB a
later build overwrote does not match and is refused (`-NoSymbols` packages
without one). A second build of one commit keeps its PDB as
`<commit>-<GUID's first eight>`.

Checked: packaging the `8e8b77b9` exe from `<build-targets>\flight17`
kept a 12 MB PDB whose GUID (`c8de1a27-...`) matches the exe's, and nothing
of it inside the package; the `b53aaf52` exe against the same target was
refused, its PDB long since overwritten. `8e8b77b9`'s PDB is kept at
`<flight-builds>\symbols\8e8b77b9\`. To name a tester's
`mercs-client.exe+0x...` frames, load the exe of that commit with its PDB
beside it in a debugger or a symbolizer; neither is installed on this PC
yet, and nothing here has named a frame that way.

## Amendment, 2026-12-08: a relay, and a form that sends only where one is configured

**What changed**: REPORT A PROBLEM can offer the zip it makes to a relay, a
second route of the master server's Worker (`POST /v1/reports`,
`tools/master-server/PROTOCOL.md`, *Reports*). The relay stores the zip in R2,
opens an issue at the tracker with the player's text and a link, labelled by
build, and limits an address to 3 reports an hour. The game holds no token.

**Off unless configured.** No address is compiled in. The relay is the
lever `MERCS_REPORT_RELAY`, or `report-relay.json` beside `install.json`
(`{"relay": "https://..."}`); with neither, REPORT A PROBLEM does exactly
what this ADR first built (the zip on the disk, its folder opened, the file
named). With one, the button makes the zip and opens a form instead of the
folder: a title, the player's text, the **consent line** (what is posted:
title, text, build, scene, the zip's file and size, and to which host, "nothing
is sent before you press SEND"), a **preview** of the issue's text, and SEND
or CANCEL. SEND posts on a thread of its own and the form says what came of
it, in words (`mercs_master::report::plain`). The scene a menu report names
is `title`.

**Left to the owner, built into no default**: whether reports go to a public
or a private repository (the issue holds the player's own text, the build and
a link that needs the project's admin token); whether a crash offers the form
at the next start (it does not). The deployment, the account, the repository,
the token and the bucket are his (`tools/master-server/README.md`,
*Reports*); this was built and run only against a stand-in for the tracker.

## Amendment, 2026-12-22: reports open public issues, from the launcher too

**The owner's word**: the launcher's and the game's reports open an issue on
the project's own repository, `Alopexus/OpenMercs`, which is public. This
settles the first question the amendment above left open.

**One form.** The form moved out of the client into `mercs_master::report`
(`form`, `names`), and the launcher and the game both draw it. The launcher
gained an edge to `mercs-master` for it and sends by itself, so a report goes
even where the game cannot open its window; the game still makes the zip
(`--launcher-json`). The launcher's page is two steps: the player's words, then
the form over the zip. EXPORT LOCALLY stays.

**What is public is said first and shown.** The form opens with "YOUR TITLE
AND TEXT WILL BE PUBLIC", the consent line parts what is public (title, text,
build, scene) from what is not (the zip), and the preview shows the words as
they will stand. They are cleaned before the preview, so it shows what is
sent: the user's and the computer's names, as in the zip, and also the folder
after `Users` or `home` whoever it belongs to, a share's computer, e-mail
addresses and IP addresses. What a player writes about themselves in words is
theirs to judge. The scene is one of the program's own words (`title`,
`launcher`), never read from the machine.

**A default address**: `https://master.openmercs.com`. `MERCS_REPORT_RELAY` or
`report-relay.json` names another, or says `off`, which leaves the zip and its
folder as this ADR first built them. `MERCS_MASTER_URL` does not move it: a
master that lists games is not thereby sent reports.

**When it does not go**: relay off, the day's or the address's allowance used,
or no connection. The form says which, keeps the text, offers SEND again and
OPEN THE FOLDER. Where the relay has the report and only the issue failed, it
says so and does not offer SEND. That was not true before: the relay kept the
zip and lost the words. It now stores them under `unopened/`.

**After a crash** nothing opens or is sent by itself. The launcher's line after
a crash has had MAKE A REPORT, which leads to the same page.

**The relay is on** since that evening, on the owner's word, with his token
(`tools/master-server/README.md`, *Reports*). One test report went through the
form to the public issue 2: nothing personal in it, and its zip refused
without the admin token.
