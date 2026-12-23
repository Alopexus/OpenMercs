//! **`mercs-server`**: the dedicated server (the multiplayer plan's phase 4;
//! ADR 0112, *The server and its bots*).
//!
//! ```text
//! mercs-server [--prj <MW2.PRJ>] [--scene bet1scn1 | --map FRE2]
//!              [--mech cat00std[,tbr00std...]] [--pilots 1|max]
//!              [--rules enhanced|classic|custom] [--rules-from <file>]
//!              [--name OpenMercs]
//!              [--bind 0.0.0.0] [--port 47100] [--discovery-port 47199]
//!              [--link latency=75ms,jitter=10ms,loss=2%] [--seconds 0]
//!              [--snapshot-hz 30] [--watchers 7] [--cert <file> | --fresh-cert]
//!              [--rejoin-grace 60] [--rewind-ms 200]
//!              [--relief-warm 2500] [--warm-threads 2]
//!              [--regeneration] [--team] [--end-after <seconds>]
//!              [--password <text>] [--bans <file> | --no-bans]
//!              [--config <file>] [--log <file>] [--plain] [--master on|<url>]
//!              [--kill <id>@<seconds>[:head],...]
//!              [--weaken <id>@<seconds>,...] [--fell <squad>@<seconds>,...]
//!              [--strike <id>@<seconds>:<section>[:<past>],...]
//! ```
//!
//! It assembles the match from its settings alone (the levers sealed, ADR
//! 0111) with `--pilots` pilot slots: on a scene, the scene's first Mech
//! spawns, the first flying `--mech`, the others the Mechs the scene gives
//! them (`max`: every Mech spawn the scene has, at most `MAX_PLAYERS`); on a
//! MercNet map (`--map`, its `.MWM` in the `Missions` directory beside the
//! archive), a seat per start and round them again, seat `p` flying the
//! `p`th of `--mech`'s list (looping), friend and foe MercNet's
//! (`net_game::assemble_map`; `max` and the default: one per start; up to
//! sixteen under either ruleset, a free-for-all map's seats past its starts
//! each in a group of his own, ADR 0133). It
//! builds the ground relief round every Mech before it opens and keeps it
//! built ahead of them as they walk (`--relief-warm` metres, 0: off;
//! `world_view::warm_relief` and the host's relief-ahead thread, which
//! change no answer), listens for clients at `--bind`:`--port` and answers LAN
//! discovery on `--discovery-port` (0: none), prints its certificate's
//! fingerprint, then a line of figures a second (ticks stepped, overruns,
//! step time, clients, bytes, inputs) until `--seconds` pass (0: until it
//! is stopped). `--regeneration` is the host's option (`MW2NET.CFG`'s flag:
//! a dead pilot may be seated again), carried in the match's settings and so
//! in every welcome. **A team game** (ADR 0142) is a team map's (BAS1 to
//! BAS4, each squad a group and friend to itself), or `--team` on a scene;
//! it ends when each squad's goals have ended, the winner the squad whose
//! goals succeeded. **The host ends the match** after `--end-after`
//! seconds, or when `end` is typed on its console (standard input; `quit`
//! stops it at once): the sequencer ends it two seconds later, every client
//! is told, and the server stops. `--kill <id>@<seconds>[:head]` (a self-test's
//! lever) kills that actor through its centre torso, or its head, that long
//! after the start, a death nobody is credited with; `--weaken <id>@<seconds>`
//! leaves it no armour and a sliver of structure, so the next shot kills it
//! and scores; `--fell <squad>@<seconds>` destroys the statics that squad's
//! goal binds (the other squad's base), credited to nobody; `--strike <id>@<seconds>:<section>[:<past>]` puts a blow
//! on a pilot's Mech (section 0 head to 7 right leg), enough to empty the
//! section, or its armour and `past` more, as a shot's goes through the
//! damage dispatcher. **Its certificate is kept** (`--cert`'s file, or by
//! default `server.cert` in the settings directory, `%APPDATA%\Mercs` or
//! `$XDG_DATA_HOME/Mercs`, made on the first start), so a client that
//! pinned it on first use knows the server again; `--fresh-cert` makes a
//! new one for this run alone. **A leaver's slot is kept for his identity**
//! for `--rejoin-grace` seconds (60; 0: none). **A remote pilot's direct-fire
//! shots meet the others as his client drew them** (lag compensation, ADR
//! 0135), rewound at most `--rewind-ms` (200; 0: none). Each kill and change of score is printed (`server: kill:`,
//! `server: scores:`), and the final scores at the match's end. **It binds every IPv4 address unless told otherwise**
//! (ADR 0291; before, the loopback, and testers' servers took nobody): it
//! says this machine's addresses a friend joins at, and Windows asks once
//! to let it through the firewall. `--bind 127.0.0.1` keeps it to this
//! machine. Tests name the loopback: the owner's PC answers a new listener
//! with a prompt nobody is at the desk for, and Windows then blocks it.
//!
//! **For strangers** (ADR 0143): a client is held to the transport's
//! limits (`mercs_net::limits`: connections from an address, a join flood,
//! message sizes and rates); `--password` refuses a hello that does not
//! prove it; the console's `kick <name|slot|key>` closes a client's
//! connection (a pilot's slot not kept for him), `ban <name|slot|key>`
//! kicks him and bans his identity key, `unban <name|key>` lifts it and
//! `bans` lists them, the bans kept in `--bans`' file (by default
//! `bans.txt` beside the certificate; `--no-bans`: none kept). `status`
//! says the match, its time and every connection (slot, name, key's short
//! hash, ping). `--config <file>` gives any option, one a line (`port
//! 47100`, `name = R2 server`, `regeneration`), the command line winning;
//! `--log <file>` appends every line the server prints, with its time in
//! UTC, and every line typed at the console. `--rules custom --rules-from
//! <file>` runs a Custom ruleset: a career save's rules, or a ruleset's
//! own bytes as a recorded flight keeps them; the welcome carries it.
//!
//! **On the master's list** (ADR 0157): `--master on` (the master
//! `MERCS_MASTER_URL` names, else `https://master.openmercs.com`) or
//! `--master <url>` registers the server there, heartbeats and removes it
//! again when the server stops (`mercs_server::listing`, a thread of its
//! own); a master that cannot be reached leaves the server running.
//! Listed and bound beyond the loopback, it also asks the home router to
//! forward the game's UDP port (PCP, NAT-PMP, UPnP-IGD; ADR 0162) and
//! deletes the mapping when it stops; `--portmap off` never asks,
//! `--portmap on` asks unlisted too, `--portmap <router>` names the router.
//!
//! **In a terminal** (ADR 0154) the console is a full screen
//! (`mercs_server::screen`): the server's lines on the left, scrolling;
//! the match, the pilots and the server's health on the right (the
//! figures of every second there, no longer among the lines); the command
//! line at the bottom with its history and Tab's completion. Whenever
//! standard input or output is not a terminal (a pipe, a file, a service,
//! SSH without a terminal), or with `--plain`, it is the plain console: a
//! line a command, every line printed. `--log` keeps every line either way.
//!
//! **How it starts is the library's** (`mercs_server::launch`, ADR 0159):
//! the options, the config file, the log, the match's assembly and the
//! host's start, so the client's server window starts a server the same
//! way. This binary adds the console.

use std::process::ExitCode;
use std::time::Duration;

use mercs_server::cli::Args;
use mercs_server::host;
use mercs_server::launch;

// Hold a shared read lease for the lifetime of a dedicated Windows host.
// Setup takes an exclusive writer before changing slots. Development
// worktrees and server-only folders without the bootstrap are unaffected.
#[cfg(windows)]
fn host_lease() -> std::io::Result<Option<std::fs::File>> {
    use std::os::windows::fs::OpenOptionsExt;
    let exe = std::env::current_exe()?;
    let Some(folder) = exe.parent() else {
        return Ok(None);
    };
    let Some(root) = folder.parent() else {
        return Ok(None);
    };
    if !root.join("current.json").is_file() || !root.join("mercs-update.exe").is_file() {
        return Ok(None);
    }
    let state = std::fs::read(root.join("current.json"))?;
    let file = std::fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .read(true)
        .share_mode(3)
        .open(folder.join("host.lock"))?;
    if state != std::fs::read(root.join("current.json"))? {
        return Err(std::io::Error::other("installation changed"));
    }
    Ok(Some(file))
}

fn main() -> ExitCode {
    #[cfg(windows)]
    let _host_lease = match host_lease() {
        Ok(lease) => lease,
        Err(e) => {
            eprintln!(
                "Setup or the launcher's server holds this installation. Close it and start the server again: {e}"
            );
            return ExitCode::FAILURE;
        }
    };
    let args = match launch::options(std::env::args().skip(1)) {
        Ok(args) => args,
        Err(e) => {
            eprintln!("mercs-server: {e}");
            return ExitCode::from(2);
        }
    };
    if let Err(e) = launch::begin(&args) {
        eprintln!("mercs-server: {e}");
        return ExitCode::from(2);
    }
    // **The process asks Windows not to throttle it** (ADR 0175), behind
    // `MERCS_POWER_THROTTLE` (unset or `off`: nothing asked): a server has
    // no window of its own and plays no sound, the work Windows' own
    // heuristics are made to throttle. No frame thread joins MMCSS here.
    let power = mercs_server::power::ask_at_start(false);
    if let Some(line) = &power.line {
        mercs_server::say!("{line}");
    }
    match run(&args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("mercs-server: {e}");
            mercs_server::log::to_file(&format!("mercs-server: {e}"));
            ExitCode::from(2)
        }
    }
}

fn run(args: &Args) -> Result<(), String> {
    if args.has("help") {
        mercs_server::say!("{}", launch::USAGE);
        return Ok(());
    }
    // `_listing`: on the master's list with `--master` (ADR 0157), until
    // this returns.
    let launch::Started {
        handle,
        listing: _listing,
    } = launch::start(args)?;
    // The console: `end` ends the match, `quit` stops the server; the
    // full screen in a terminal, else (or with `--plain`) a line at a time.
    if !args.has("plain") && mercs_server::screen::possible() {
        match mercs_server::screen::run(&handle) {
            Ok(()) => {}
            // The terminal would not be held: the plain console instead.
            Err(e) => {
                mercs_server::say!("mercs-server: the full-screen console: {e}; the plain one");
                plain_console(&handle);
            }
        }
    } else {
        plain_console(&handle);
    }
    let report = handle.join();
    launch::say_report(&report);
    Ok(())
}

/// **The plain console** (ADR 0143): a command a line on standard input,
/// until the host stops. A closed input (a server started in the
/// background) leaves it to the clock.
fn plain_console(handle: &host::HostHandle) {
    let (lines, typed) = std::sync::mpsc::channel::<String>();
    std::thread::spawn(move || {
        for line in std::io::stdin().lines() {
            let Ok(line) = line else { break };
            // What was typed, in the log file (the window shows it).
            if !line.trim().is_empty() {
                mercs_server::log::to_file(&format!("console: {}", line.trim()));
            }
            if lines.send(line).is_err() {
                break;
            }
        }
    });
    while !handle.is_finished() {
        match typed.recv_timeout(Duration::from_millis(200)) {
            Ok(line) => mercs_server::console::run(handle, &line),
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {}
            Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => {
                std::thread::sleep(Duration::from_millis(200));
            }
        }
    }
}
