//! **The log, the crash report and the problem report a tester can send**
//! (item 1 of the next ten; ADR 0195).
//!
//! - **The log.** A game played keeps what the client prints in a file of
//!   its own each start, `log-<time>.log` in a `logs` folder beside the
//!   saves (`%APPDATA%\Mercs\logs`), the newest ten kept. Nothing prints
//!   differently: on Windows the game's standard output and error go
//!   through two pipes to a watcher process (`watch`), which writes them to
//!   the console as before and to the log, and outlives the game, so a
//!   crash loses no line. Each log opens with the start's `report:` lines
//!   (the build, the system, the arguments, the levers), and the GPU
//!   adapter and the graphics settings are added as they are known, in the
//!   file alone.
//! - **The crash report.** A panic writes `crash-<time>.txt` beside the
//!   logs: the message, where, the backtrace, the frames as module and
//!   offset, and the start's `report:` lines. A crash no panic hook sees
//!   (an access violation, an abort) is written by the watcher from the
//!   exit code and the log's last lines.
//! - **The problem report.** `mercs-client --report`, or REPORT A PROBLEM
//!   under the title's Options, makes `report-<time>.zip` beside the logs:
//!   the newest logs and crash reports, `graphics.json`, `controls.json`,
//!   `install.json` and a system summary, with the user's and the
//!   computer's names replaced by `<user>` and `<computer>` in every file.
//!   The Options button then opens a form (`mercs_master::report::form`, the
//!   launcher's too) that sends it, after the player has read what becomes
//!   public and pressed SEND. Nothing is sent otherwise.
//!
//! **A run with nobody at it writes nothing here** (a self-test, a review,
//! a probe, a `--compare`, a `--make`), unless [`LOGS_LEVER`] names a
//! folder; `MERCS_LOGS=off` turns a game played's log off.

pub mod relay;
pub mod system;
#[cfg(windows)]
pub mod watch;
pub mod zip;

use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use mercs_master::report::names::{self, Names};
use system::Civil;

/// The logs' folder, or `off`: `MERCS_LOGS=<folder>|off`. A game played
/// keeps its logs beside the saves without it; a run with nobody at it
/// keeps none without it.
pub const LOGS_LEVER: &str = "MERCS_LOGS";
/// **A crash asked for**, to see the reports work: `start` (a panic as
/// the log begins), `adapter` (a panic once the GPU adapter is known) or
/// `abort` (a crash no panic hook sees, as the log begins).
pub const CRASH_TEST_LEVER: &str = "MERCS_TEST_CRASH";
/// `mercs-client --report [--no-open]`: the problem report made, and its
/// folder opened unless `--no-open`.
pub const REPORT_FLAG: &str = "--report";
pub const NO_OPEN_FLAG: &str = "--no-open";
/// The watcher's own start (`watch`), which a start that logs makes.
pub const WATCH_FLAG: &str = "--log-watch";

/// The logs kept, this start's among them.
const KEEP_LOGS: usize = 10;
const KEEP_CRASHES: usize = 10;
const KEEP_REPORTS: usize = 3;
/// What a problem report holds of them.
const REPORT_LOGS: usize = 3;
const REPORT_CRASHES: usize = 5;
/// A log stops growing here (a print in a loop must not fill a disk).
#[cfg_attr(not(windows), allow(dead_code))]
pub const MAX_LOG: u64 = 32 << 20;
/// A log in a problem report: its start and its end past this.
const REPORT_LOG_MOST: usize = 8 << 20;
const REPORT_LOG_HEAD: usize = 1 << 20;

/// **Where the logs go**, from the lever's word: a folder it names, none
/// for `off`, else `logs` beside the saves for a game played and none for
/// a run with nobody at it.
#[must_use]
pub fn folder_of(lever: Option<&str>, played: bool, data: Option<PathBuf>) -> Option<PathBuf> {
    match lever.map(str::trim) {
        Some(word) if word.eq_ignore_ascii_case("off") => None,
        Some(path) if !path.is_empty() => Some(PathBuf::from(path)),
        _ if played => data.map(|dir| dir.join("Mercs").join("logs")),
        _ => None,
    }
}

/// [`folder_of`] for this process.
#[must_use]
pub fn folder(played: bool) -> Option<PathBuf> {
    folder_of(
        std::env::var(LOGS_LEVER).ok().as_deref(),
        played,
        crate::campaign::data_dir(),
    )
}

/// This start's log, once it keeps one.
struct Started {
    folder: PathBuf,
    log: PathBuf,
    /// The `report:` lines of the start, for a crash report.
    lines: Vec<String>,
}

static STARTED: Mutex<Option<Started>> = Mutex::new(None);
/// What the Options page's REPORT A PROBLEM last made, or why not.
#[cfg(not(test))]
static MENU_NOTICE: Mutex<Option<String>> = Mutex::new(None);
// A test's line is its own thread's: every test is its own client, and one
// that opens the Options page takes the line down under another's eyes.
#[cfg(test)]
thread_local! {
    static MENU_NOTICE: std::cell::RefCell<Option<String>> =
        const { std::cell::RefCell::new(None) };
}

/// The line under REPORT A PROBLEM, read or changed.
fn menu_line<R>(with: impl FnOnce(&mut Option<String>) -> R) -> Option<R> {
    #[cfg(not(test))]
    {
        MENU_NOTICE.lock().ok().map(|mut line| with(&mut line))
    }
    #[cfg(test)]
    {
        Some(MENU_NOTICE.with_borrow_mut(with))
    }
}

/// **Before anything else of a start**: the watcher's own run, and
/// `--report`. `Some(code)` to leave with.
#[must_use]
pub fn before_start(arguments: &[String]) -> Option<i32> {
    if let Some(at) = arguments.iter().position(|a| a == WATCH_FLAG) {
        let spec = arguments.get(at + 1).cloned().unwrap_or_default();
        #[cfg(windows)]
        return Some(watch::run(&spec));
        #[cfg(not(windows))]
        {
            let _ = spec;
            return Some(2);
        }
    }
    if arguments.iter().any(|a| a == REPORT_FLAG) {
        return Some(report_command(arguments));
    }
    None
}

/// **The log begun**, for a game played or where [`LOGS_LEVER`] names a
/// folder. The dedicated server's window and the setup's window are
/// processes of their own and keep none (the setup's lines are in the log
/// of the start that runs it).
pub fn start(arguments: &[String], played: bool) {
    if crate::server_window::wanted(arguments) || arguments.iter().any(|a| a == "--install-setup") {
        return;
    }
    let Some(folder) = folder(played) else {
        return;
    };
    start_in(&folder, arguments, Launch::client().as_ref());
}

#[cfg(windows)]
pub use watch::Launch;

/// Elsewhere the console is not copied yet (ADR 0195).
#[cfg(not(windows))]
pub struct Launch;

#[cfg(not(windows))]
impl Launch {
    #[must_use]
    pub fn client() -> Option<Launch> {
        Some(Launch)
    }
}

/// [`start`] into `folder`, the watcher started by `launch`. The log's
/// path, where one was begun.
pub fn start_in(folder: &Path, arguments: &[String], launch: Option<&Launch>) -> Option<PathBuf> {
    if let Err(error) = std::fs::create_dir_all(folder) {
        let _ = writeln!(
            std::io::stderr(),
            "report: no log this start: {} could not be made: {error}",
            folder.display()
        );
        return None;
    }
    prune(folder, "log-", ".log", KEEP_LOGS - 1);
    prune(folder, "crash-", ".txt", KEEP_CRASHES);
    let now = Civil::now();
    let log = unique(folder, "log-", &now.stamp(), ".log");
    let lines = start_lines(arguments);
    let mut text = format!("OpenMercs log, started {}\n", now.readable());
    for line in &lines {
        text.push_str(line);
        text.push('\n');
    }
    if let Err(error) = std::fs::write(&log, text) {
        let _ = writeln!(
            std::io::stderr(),
            "report: no log this start: {} could not be written: {error}",
            log.display()
        );
        return None;
    }
    if let Ok(mut started) = STARTED.lock() {
        *started = Some(Started {
            folder: folder.to_owned(),
            log: log.clone(),
            lines,
        });
    }
    install_hook();
    #[cfg(windows)]
    let copied = match launch {
        Some(launch) => watch::begin(&log, launch),
        None => Err("no exe to start the watcher from".to_owned()),
    };
    #[cfg(not(windows))]
    let copied: Result<(), String> = {
        let _ = launch;
        Err("the console is copied to the log on Windows alone so far".to_owned())
    };
    if let Err(error) = copied {
        append(
            &log,
            &format!("report: the console is not in this log: {error}"),
        );
        #[cfg(windows)]
        let _ = writeln!(
            std::io::stderr(),
            "report: the console is not copied to {} this start: {error}",
            log.display()
        );
    }
    match crash_test().as_deref() {
        Some("start") => {
            panic!("{CRASH_TEST_LEVER}=start: a crash asked for, to see the crash report")
        }
        Some("abort") => std::process::abort(),
        _ => {}
    }
    Some(log)
}

fn crash_test() -> Option<String> {
    std::env::var(CRASH_TEST_LEVER)
        .ok()
        .map(|word| word.trim().to_ascii_lowercase())
}

/// The `report:` lines a log opens with.
fn start_lines(arguments: &[String]) -> Vec<String> {
    let mut levers: Vec<String> = std::env::vars_os()
        .filter_map(|(name, value)| {
            let name = name.to_string_lossy().into_owned();
            name.starts_with("MERCS_")
                .then(|| format!("{name}={}", value.to_string_lossy()))
        })
        .collect();
    levers.sort();
    vec![
        format!("report: build {}", mercs_net::BUILD),
        format!("report: system {}", system::summary()),
        format!(
            "report: arguments {}",
            if arguments.is_empty() {
                "none".to_owned()
            } else {
                arguments.join(" ")
            }
        ),
        format!(
            "report: levers {}",
            if levers.is_empty() {
                "none".to_owned()
            } else {
                levers.join(" ")
            }
        ),
    ]
}

fn append(log: &Path, line: &str) {
    if let Ok(mut file) = std::fs::OpenOptions::new().append(true).open(log) {
        let _ = writeln!(file, "{line}");
    }
}

/// A `report:` line added to this start's log (the file alone) and kept
/// for a crash report; nothing where the start keeps no log.
fn note(line: String) {
    let Ok(mut started) = STARTED.lock() else {
        return;
    };
    let Some(started) = started.as_mut() else {
        return;
    };
    if started.lines.contains(&line) {
        return;
    }
    append(&started.log, &line);
    started.lines.push(line);
}

/// **A mission load's account** (ADR 0315: `flight_loading::breathing` on
/// Linux, `flight_loading::moving` on macOS), one `report:` line a load in
/// the log, so a load that kept the desktop waiting, or a picture that stood
/// still, can be read after the fact.
pub(crate) fn note_loading(account: &str) {
    if logging() {
        note(format!("report: {account}"));
    }
}

fn logging() -> bool {
    STARTED.lock().is_ok_and(|started| started.is_some())
}

/// **The GPU adapter**, as the device is brought up.
pub fn note_adapter(info: &wgpu::AdapterInfo) {
    if !logging() {
        return;
    }
    note(format!(
        "report: GPU adapter {} ({:?}, {:?}), driver {} {}, vendor {:#06x} device {:#06x}",
        info.name,
        info.backend,
        info.device_type,
        info.driver,
        info.driver_info,
        info.vendor,
        info.device
    ));
    if crash_test().as_deref() == Some("adapter") {
        panic!("{CRASH_TEST_LEVER}=adapter: a crash asked for once the GPU adapter was known");
    }
}

/// **The graphics settings the start plays under**, once they are read.
pub fn note_settings(graphics: Option<&crate::graphics_settings::Graphics>) {
    if !logging() {
        return;
    }
    note(match graphics.and_then(|g| serde_json::to_string(g).ok()) {
        Some(json) => format!("report: graphics settings {json}"),
        None => "report: graphics settings none (a run that reads no settings file and names no level draws what its levers say)".to_owned(),
    });
}

// ------------------------------------------------------------ crash reports

fn install_hook() {
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        previous(info);
        panic_report(info);
    }));
}

/// The start's log, its folder and its lines, if no thread is holding
/// them (a panic must not wait on a lock).
fn started_now() -> Option<(PathBuf, PathBuf, Vec<String>)> {
    let started = STARTED.try_lock().ok()?;
    let started = started.as_ref()?;
    Some((
        started.folder.clone(),
        started.log.clone(),
        started.lines.clone(),
    ))
}

/// **A panic's report**, written beside the logs. Nothing in here may
/// panic: a panic inside a panic hook ends the process at once.
fn panic_report(info: &std::panic::PanicHookInfo<'_>) {
    let Some((folder, log, lines)) = started_now() else {
        return;
    };
    let payload = info.payload();
    let message = payload
        .downcast_ref::<&str>()
        .map(|text| (*text).to_owned())
        .or_else(|| payload.downcast_ref::<String>().cloned())
        .unwrap_or_else(|| "(a panic with no message)".to_owned());
    let location = info.location().map_or_else(
        || "not known".to_owned(),
        |at| format!("{}:{}:{}", at.file(), at.line(), at.column()),
    );
    let thread = std::thread::current();
    let now = Civil::now();
    let mut text = format!(
        "OpenMercs crash report\n\nA panic in thread '{}', {}.\nmessage: {message}\nat: {location}\nthis start's log: {}\n\nbacktrace:\n{}\n",
        thread.name().unwrap_or("unnamed"),
        now.readable(),
        log.file_name()
            .map_or_else(String::new, |name| name.to_string_lossy().into_owned()),
        std::backtrace::Backtrace::force_capture()
    );
    let frames = system::frames();
    if !frames.is_empty() {
        text.push_str("\nthe frames as module and offset (the build's symbols name them):\n");
        for (index, frame) in frames.iter().enumerate() {
            text.push_str(&format!("{index:>4}  {frame}\n"));
        }
    }
    text.push_str("\nthis start:\n");
    for line in &lines {
        text.push_str(line);
        text.push('\n');
    }
    let path = unique(&folder, "crash-", &now.stamp(), ".txt");
    if std::fs::write(&path, text).is_ok() {
        let _ = writeln!(
            std::io::stderr(),
            "report: a crash report is written: {}",
            path.display()
        );
    }
}

/// **A crash no panic hook saw**, written by the watcher from the game's
/// exit code and the log it kept.
#[cfg_attr(not(windows), allow(dead_code))]
pub fn write_hard_crash(log: &Path, code: u32, what: &str) {
    let Some(folder) = log.parent() else {
        return;
    };
    let kept = std::fs::read(log)
        .map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
        .unwrap_or_default();
    let lines: Vec<&str> = kept.lines().collect();
    let now = Civil::now();
    let mut text = format!(
        "OpenMercs crash report\n\nThe game ended with exit code {code:#010X}: {what}, {}.\nA crash outside Rust's own checks leaves no panic message and no backtrace; the log's last lines are below. Windows Error Reporting may also keep a crash dump.\nthis start's log: {}\n\nthis start:\n",
        now.readable(),
        log.file_name()
            .map_or_else(String::new, |name| name.to_string_lossy().into_owned()),
    );
    for line in lines.iter().filter(|line| line.starts_with("report: ")) {
        text.push_str(line);
        text.push('\n');
    }
    text.push_str("\nthe log's last lines:\n");
    for line in &lines[lines.len().saturating_sub(60)..] {
        text.push_str(line);
        text.push('\n');
    }
    let _ = std::fs::write(unique(folder, "crash-", &now.stamp(), ".txt"), text);
}

// --------------------------------------------------------------- the folder

/// Whether `middle` opens with a [`Civil::stamp`], and the number after it
/// (`-2` for a second file that second; 1 for none).
fn stamp_key(middle: &str) -> Option<(String, u32)> {
    let stamp = middle.get(..19)?;
    let shape = stamp.bytes().enumerate().all(|(at, byte)| match at {
        4 | 7 | 13 | 16 => byte == b'-',
        10 => byte == b'_',
        _ => byte.is_ascii_digit(),
    });
    if !shape {
        return None;
    }
    let number = match &middle[19..] {
        "" => 1,
        rest => rest.strip_prefix('-')?.parse().ok()?,
    };
    Some((stamp.to_owned(), number))
}

/// The files in `folder` named `<prefix><stamp><suffix>`, oldest first.
fn kept(folder: &Path, prefix: &str, suffix: &str) -> Vec<String> {
    let Ok(entries) = std::fs::read_dir(folder) else {
        return Vec::new();
    };
    let mut found: Vec<((String, u32), String)> = entries
        .filter_map(|entry| {
            let entry = entry.ok()?;
            if !entry.file_type().ok()?.is_file() {
                return None;
            }
            let name = entry.file_name().to_str()?.to_owned();
            let middle = name.strip_prefix(prefix)?.strip_suffix(suffix)?;
            Some((stamp_key(middle)?, name))
        })
        .collect();
    found.sort();
    found.into_iter().map(|(_, name)| name).collect()
}

/// **The oldest of them deleted** down to `keep`; nothing else in the
/// folder is touched.
fn prune(folder: &Path, prefix: &str, suffix: &str, keep: usize) {
    let names = kept(folder, prefix, suffix);
    for name in &names[..names.len().saturating_sub(keep)] {
        let _ = std::fs::remove_file(folder.join(name));
    }
}

/// `<prefix><stamp><suffix>` in `folder`, or with `-2`, `-3` ... where
/// one is there already.
fn unique(folder: &Path, prefix: &str, stamp: &str, suffix: &str) -> PathBuf {
    let first = folder.join(format!("{prefix}{stamp}{suffix}"));
    if !first.exists() {
        return first;
    }
    (2..1000)
        .map(|n| folder.join(format!("{prefix}{stamp}-{n}{suffix}")))
        .find(|path| !path.exists())
        .unwrap_or(first)
}

// --------------------------------------------------------- the problem report

/// What [`make_report`] made.
#[derive(Debug)]
pub struct Made {
    pub zip: PathBuf,
    /// The names in it, `system.txt` first.
    pub files: Vec<String>,
}

/// A file for the report, read as text with every name replaced; a log
/// past [`REPORT_LOG_MOST`] keeps its start and its end.
fn report_text(path: &Path, names: &Names, log: bool) -> Option<String> {
    let bytes = std::fs::read(path).ok()?;
    let text = if log && bytes.len() > REPORT_LOG_MOST {
        let tail = REPORT_LOG_MOST - REPORT_LOG_HEAD;
        format!(
            "{}\n[report: {} bytes of the log left out here]\n{}",
            String::from_utf8_lossy(&bytes[..REPORT_LOG_HEAD]),
            bytes.len() - REPORT_LOG_MOST,
            String::from_utf8_lossy(&bytes[bytes.len() - tail..])
        )
    } else {
        String::from_utf8_lossy(&bytes).into_owned()
    };
    Some(names.redact(&text))
}

/// **The problem report**: `report-<time>.zip` in `folder`, holding the
/// newest logs and crash reports there, each of `settings` that is there
/// (a name in the zip and the file), and `system.txt`, every name in every
/// file replaced through `names`. The newest three reports are kept.
pub fn make_report(
    folder: &Path,
    settings: &[(&str, Option<PathBuf>)],
    names: &Names,
    now: Civil,
) -> Result<Made, String> {
    std::fs::create_dir_all(folder)
        .map_err(|error| format!("{} could not be made: {error}", folder.display()))?;
    let mut entries = Vec::new();
    let mut listed = Vec::new();
    let mut gpu = None;
    let logs = kept(folder, "log-", ".log");
    for name in logs[logs.len().saturating_sub(REPORT_LOGS)..].iter().rev() {
        if let Some(text) = report_text(&folder.join(name), names, true) {
            if gpu.is_none() {
                gpu = text
                    .lines()
                    .rev()
                    .find_map(|line| line.strip_prefix("report: GPU adapter "))
                    .map(str::to_owned);
            }
            entries.push((name.clone(), text));
        }
    }
    let crashes = kept(folder, "crash-", ".txt");
    for name in crashes[crashes.len().saturating_sub(REPORT_CRASHES)..]
        .iter()
        .rev()
    {
        if let Some(text) = report_text(&folder.join(name), names, false) {
            entries.push((name.clone(), text));
        }
    }
    let mut missing = Vec::new();
    for (name, path) in settings {
        match path
            .as_deref()
            .and_then(|path| report_text(path, names, false))
        {
            Some(text) => entries.push(((*name).to_owned(), text)),
            None => missing.push(match path {
                Some(path) => format!(
                    "{name} (none at {})",
                    names.redact(&path.display().to_string())
                ),
                None => format!("{name} (no folder to keep it in)"),
            }),
        }
    }
    let mut summary = format!(
        "OpenMercs problem report, made {}\n\nbuild: {}\nsystem: {}\nGPU: {}\nthe logs' folder: {}\n\nIn this report:\n",
        now.readable(),
        mercs_net::BUILD,
        system::summary(),
        gpu.as_deref()
            .unwrap_or("not known (no log here names one: a start that reached the GPU adds it)"),
        names.redact(&folder.display().to_string()),
    );
    for (name, text) in &entries {
        summary.push_str(&format!("  {name} ({} bytes)\n", text.len()));
        listed.push(name.clone());
    }
    if !missing.is_empty() {
        summary.push_str("\nNot found:\n");
        for line in &missing {
            summary.push_str(&format!("  {line}\n"));
        }
    }
    summary.push_str(&format!(
        "\nThe user's name and the computer's name are replaced by {} and {} in every file. Nothing is sent unless you press SEND in REPORT A PROBLEM; you can also attach this zip to a message yourself.\n",
        names::USER,
        names::COMPUTER
    ));
    let summary = names.redact(&summary);
    let when = now.dos();
    let mut files = vec![zip::Entry {
        name: "system.txt".to_owned(),
        bytes: summary.into_bytes(),
        modified: when,
    }];
    files.extend(entries.into_iter().map(|(name, text)| zip::Entry {
        name,
        bytes: text.into_bytes(),
        modified: when,
    }));
    let bytes = zip::write(&files).ok_or("the report is too large for a zip")?;
    let path = unique(folder, "report-", &now.stamp(), ".zip");
    std::fs::write(&path, bytes)
        .map_err(|error| format!("{} could not be written: {error}", path.display()))?;
    prune(folder, "report-", ".zip", KEEP_REPORTS);
    let mut names_in = vec!["system.txt".to_owned()];
    names_in.extend(listed);
    Ok(Made {
        zip: path,
        files: names_in,
    })
}

/// The settings files a report holds, wherever this process reads them.
fn settings_files() -> Vec<(&'static str, Option<PathBuf>)> {
    vec![
        ("graphics.json", crate::graphics_settings::path()),
        ("controls.json", crate::pad_bindings::path()),
        ("install.json", crate::install::remembered_file()),
        // What the launcher's look for the original game came to (ADR 0341).
        (
            "game-search.log",
            crate::machine::path()
                .ok()
                .map(|file| file.with_file_name("game-search.log")),
        ),
    ]
}

/// The report made in this process's logs folder.
pub(crate) fn make_report_here(folder: &Path) -> Result<Made, String> {
    make_report(
        folder,
        &settings_files(),
        &Names::of_this_machine(),
        Civil::now(),
    )
}

/// **The folder holding `zip` opened**, the zip chosen in it where the
/// system's file manager can.
pub(crate) fn open_folder(zip: &Path) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt as _;
        let _ = std::process::Command::new("explorer.exe")
            .raw_arg(format!("/select,\"{}\"", zip.display()))
            .spawn();
    }
    #[cfg(target_os = "macos")]
    {
        let _ = std::process::Command::new("open")
            .arg("-R")
            .arg(zip)
            .spawn();
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        if let Some(folder) = zip.parent() {
            let _ = std::process::Command::new("xdg-open").arg(folder).spawn();
        }
    }
}

/// `mercs-client --report`: before the archive is read, so a game that
/// does not start can still be reported.
fn report_command(arguments: &[String]) -> i32 {
    let Some(folder) = folder(true) else {
        eprintln!("report: {LOGS_LEVER}=off, so there is no logs folder to make a report in");
        return 1;
    };
    match make_report_here(&folder) {
        Ok(made) => {
            println!(
                "report: {} made, holding {}; nothing is sent anywhere: attach it to your message",
                made.zip.display(),
                made.files.join(", ")
            );
            if !arguments.iter().any(|a| a == NO_OPEN_FLAG) {
                open_folder(&made.zip);
            }
            0
        }
        Err(error) => {
            eprintln!("report: no report made: {error}");
            1
        }
    }
}

/// **REPORT A PROBLEM**, from the title's Options: the report made in this
/// start's logs folder (or the player's, where this start keeps no log),
/// its folder opened, and a line for the page to show.
pub fn report_from_menu() {
    let folder = STARTED
        .lock()
        .ok()
        .and_then(|started| started.as_ref().map(|s| s.folder.clone()))
        .or_else(|| folder(true));
    let notice = match folder {
        None => format!("Logs are off ({LOGS_LEVER}=off): no report to make"),
        Some(folder) => match make_report_here(&folder) {
            Ok(made) => {
                println!("report: {} made from the Options page", made.zip.display());
                // The zip is offered to the relay in a form (nothing is sent
                // before SEND). With the relay off the folder opens and the
                // page says which file to attach.
                if let Some(relay) = relay::relay() {
                    relay::open(&made.zip, relay);
                    menu_line(|line| *line = None);
                    return;
                }
                // A test's click opens no window on the desk.
                if !cfg!(test) {
                    open_folder(&made.zip);
                }
                format!(
                    "{} is in the folder now open; attach it to your message",
                    made.zip
                        .file_name()
                        .map_or_else(String::new, |n| n.to_string_lossy().into_owned())
                )
            }
            Err(error) => format!("No report made: {error}"),
        },
    };
    menu_line(|line| *line = Some(notice));
}

/// The line REPORT A PROBLEM left, for the Options page's footer.
#[must_use]
pub fn menu_notice() -> Option<String> {
    menu_line(|line| line.clone()).flatten()
}

/// The line taken down, as the Options page opens again.
pub fn clear_menu_notice() {
    menu_line(|line| *line = None);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "mercs-reporting-{name}-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn the_logs_go_beside_the_saves_for_a_game_played_alone() {
        let data = Some(PathBuf::from("D:/data"));
        let beside = Some(PathBuf::from("D:/data").join("Mercs").join("logs"));
        assert_eq!(folder_of(None, true, data.clone()), beside);
        assert_eq!(folder_of(Some(""), true, data.clone()), beside);
        assert_eq!(
            folder_of(None, false, data.clone()),
            None,
            "nobody at it: no log"
        );
        assert_eq!(folder_of(Some("off"), true, data.clone()), None);
        assert_eq!(folder_of(Some(" OFF "), false, data.clone()), None);
        for played in [true, false] {
            assert_eq!(
                folder_of(Some("D:/scratch/logs"), played, data.clone()),
                Some(PathBuf::from("D:/scratch/logs")),
                "the lever's folder, whoever is at it"
            );
        }
        assert_eq!(folder_of(None, true, None), None);
    }

    #[test]
    fn the_oldest_logs_go_and_nothing_else_is_touched() {
        let dir = scratch("prune");
        let mut made = Vec::new();
        for minute in 0..14 {
            let name = format!("log-2026-11-12_01-{minute:02}-00.log");
            std::fs::write(dir.join(&name), "x").unwrap();
            made.push(name);
        }
        // A second start in one second, and files that are not logs.
        std::fs::write(dir.join("log-2026-11-12_01-13-00-2.log"), "x").unwrap();
        for other in [
            "log-notes.log",
            "my.log",
            "crash-2026-11-12_01-00-00.txt",
            "log-2026.log",
        ] {
            std::fs::write(dir.join(other), "x").unwrap();
        }
        std::fs::create_dir(dir.join("log-2026-11-12_00-00-00.log")).unwrap();
        prune(&dir, "log-", ".log", 9);
        let left = kept(&dir, "log-", ".log");
        assert_eq!(left.len(), 9);
        assert_eq!(left[0], "log-2026-11-12_01-06-00.log", "{left:?}");
        assert_eq!(left[7], "log-2026-11-12_01-13-00.log");
        assert_eq!(
            left[8], "log-2026-11-12_01-13-00-2.log",
            "the second of a second last"
        );
        for other in [
            "log-notes.log",
            "my.log",
            "crash-2026-11-12_01-00-00.txt",
            "log-2026.log",
        ] {
            assert!(dir.join(other).exists(), "{other}");
        }
        assert!(dir.join("log-2026-11-12_00-00-00.log").is_dir());
        // A name taken has a number after it.
        assert_eq!(
            unique(&dir, "log-", "2026-11-12_01-13-00", ".log"),
            dir.join("log-2026-11-12_01-13-00-3.log")
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_report_holds_the_newest_logs_and_the_settings_with_the_names_replaced() {
        let dir = scratch("bundle");
        let logs = dir.join("logs");
        std::fs::create_dir_all(&logs).unwrap();
        let profile = r"C:\Users\Ann\AppData\Roaming\Mercs";
        for minute in 0..5 {
            std::fs::write(
                logs.join(format!("log-2026-11-12_01-{minute:02}-00.log")),
                format!(
                    "OpenMercs log, started\nreport: build x\nreport: GPU adapter card {minute}\nsaves in {profile} on ANN-PC\n"
                ),
            )
            .unwrap();
        }
        std::fs::write(
            logs.join("crash-2026-11-12_01-04-30.txt"),
            "A panic in thread 'main'\nat C:/Users/ann/x.rs\n",
        )
        .unwrap();
        let graphics = dir.join("graphics.json");
        std::fs::write(&graphics, r#"{"version":9,"path":"C:\\Users\\Ann\\x"}"#).unwrap();
        let settings = [
            ("graphics.json", Some(graphics)),
            ("controls.json", Some(dir.join("controls.json"))),
            ("install.json", None),
        ];
        let names = Names::new(&["Ann".to_owned()], &["ANN-PC".to_owned()]);
        let now = Civil::of_unix(1_762_910_625);
        let made = make_report(&logs, &settings, &names, now).unwrap();
        assert_eq!(
            made.zip.file_name().unwrap().to_str().unwrap(),
            format!("report-{}.zip", now.stamp())
        );
        let read = zip::tests::read(&std::fs::read(&made.zip).unwrap());
        let listed: Vec<&str> = read.iter().map(|(name, _)| name.as_str()).collect();
        assert_eq!(
            listed,
            [
                "system.txt",
                "log-2026-11-12_01-04-00.log",
                "log-2026-11-12_01-03-00.log",
                "log-2026-11-12_01-02-00.log",
                "crash-2026-11-12_01-04-30.txt",
                "graphics.json",
            ]
        );
        assert_eq!(made.files, listed);
        for (name, bytes) in &read {
            let text = String::from_utf8(bytes.clone()).unwrap();
            assert!(
                !text.to_ascii_lowercase().contains("ann"),
                "{name} keeps a name: {text}"
            );
        }
        let text = |name: &str| {
            String::from_utf8(read.iter().find(|(n, _)| n == name).unwrap().1.clone()).unwrap()
        };
        assert!(text("log-2026-11-12_01-04-00.log").contains(r"C:\Users\<user>\AppData"));
        assert!(text("log-2026-11-12_01-04-00.log").contains("on <computer>"));
        assert!(text("graphics.json").contains(r"C:\\Users\\<user>\\x"));
        assert!(text("crash-2026-11-12_01-04-30.txt").contains("C:/Users/<user>/x.rs"));
        let system = text("system.txt");
        assert!(system.contains("GPU: card 4"), "{system}");
        assert!(system.contains("controls.json (none at"), "{system}");
        assert!(system.contains("install.json (no folder"), "{system}");
        assert!(
            system.contains("Nothing is sent unless you press SEND"),
            "{system}"
        );
        // The newest three reports kept.
        for second in 1..5 {
            make_report(
                &logs,
                &settings,
                &names,
                Civil::of_unix(1_762_910_625 + second),
            )
            .unwrap();
        }
        assert_eq!(kept(&logs, "report-", ".zip").len(), 3);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_long_log_keeps_its_start_and_its_end() {
        let dir = scratch("long");
        let path = dir.join("log-2026-11-12_01-00-00.log");
        let mut bytes = b"report: build first\n".to_vec();
        bytes.resize(REPORT_LOG_MOST + 5000, b'.');
        bytes.extend_from_slice(b"\nthe last line\n");
        std::fs::write(&path, &bytes).unwrap();
        let text = report_text(&path, &Names::default(), true).unwrap();
        assert!(text.starts_with("report: build first"));
        assert!(text.ends_with("the last line\n"));
        assert!(text.contains("bytes of the log left out here"));
        assert!(text.len() < REPORT_LOG_MOST + 200);
        let _ = std::fs::remove_dir_all(&dir);
    }

    // ------------------------------------------------- a start in a child

    /// The variable that makes [`a_start_in_a_child`] run, naming its
    /// folder and how it ends.
    const CHILD: &str = "MERCS_REPORT_TEST_CHILD";
    /// The variable that makes [`the_watcher_in_a_child`] run.
    #[cfg(windows)]
    const WATCHER: &str = "MERCS_REPORT_TEST_WATCH";

    /// **A start that logs, in a process of its own**, its watcher the
    /// test binary again: prints to both streams, then ends as `CHILD`
    /// says (`panic` or `abort`).
    #[test]
    #[ignore = "a child process of the crash reports' tests"]
    fn a_start_in_a_child() {
        let Ok(spec) = std::env::var(CHILD) else {
            return;
        };
        let (how, folder) = spec.split_once('|').unwrap();
        #[cfg(windows)]
        let launch = Launch {
            exe: std::env::current_exe().unwrap(),
            args: [
                "--exact",
                "reporting::tests::the_watcher_in_a_child",
                "--ignored",
                "--nocapture",
                "--test-threads=1",
            ]
            .map(str::to_owned)
            .to_vec(),
            spec_variable: Some(WATCHER),
        };
        #[cfg(not(windows))]
        let launch = Launch;
        let arguments = ["--from-the-test".to_owned()];
        start_in(Path::new(folder), &arguments, Some(&launch)).unwrap();
        println!("the first line \u{2014} out");
        eprintln!("the second line \u{2014} err");
        print!("a line in two ");
        println!("writes");
        match how {
            "abort" => {
                println!("the last line before the abort");
                // No Windows Error Reporting for a crash made on purpose.
                #[cfg(windows)]
                {
                    #[link(name = "kernel32")]
                    unsafe extern "system" {
                        fn GetErrorMode() -> u32;
                        fn SetErrorMode(mode: u32) -> u32;
                    }
                    // SAFETY: reads and sets this process's error mode.
                    unsafe {
                        SetErrorMode(GetErrorMode() | 0x0002);
                    }
                }
                std::process::abort();
            }
            _ => panic!("the crash the test asked for"),
        }
    }

    /// The watcher, for [`a_start_in_a_child`].
    #[cfg(windows)]
    #[test]
    #[ignore = "a child process of the crash reports' tests"]
    fn the_watcher_in_a_child() {
        if let Ok(spec) = std::env::var(WATCHER) {
            std::process::exit(watch::run(&spec));
        }
    }

    /// Runs [`a_start_in_a_child`] ending as `how`, into a fresh folder.
    fn child(how: &str) -> (std::process::Output, PathBuf) {
        let dir = scratch(how);
        let output = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "reporting::tests::a_start_in_a_child",
                "--ignored",
                "--nocapture",
                "--test-threads=1",
            ])
            .env(CHILD, format!("{how}|{}", dir.display()))
            .env_remove(CRASH_TEST_LEVER)
            .output()
            .unwrap();
        (output, dir)
    }

    fn only(dir: &Path, prefix: &str, suffix: &str) -> String {
        let found = kept(dir, prefix, suffix);
        assert_eq!(found.len(), 1, "{prefix}*{suffix}: {found:?}");
        std::fs::read_to_string(dir.join(&found[0])).unwrap()
    }

    /// **A panic writes its crash report, and the console is what it
    /// was**: the child's standard output and error, captured here as a
    /// launcher captures them, hold its lines as they were printed, and
    /// the log holds both streams' lines and the panic's message.
    #[test]
    fn a_panic_writes_a_crash_report_and_the_console_is_kept() {
        let (output, dir) = child("panic");
        let stdout = String::from_utf8_lossy(&output.stdout);
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert_eq!(output.status.code(), Some(101), "{stdout}\n{stderr}");
        assert!(stdout.contains("the first line \u{2014} out\n"), "{stdout}");
        assert!(stdout.contains("a line in two writes\n"), "{stdout}");
        assert!(!stdout.contains("err"), "{stdout}");
        assert!(
            stderr.contains("the second line \u{2014} err\n"),
            "{stderr}"
        );
        assert!(stderr.contains("the crash the test asked for"), "{stderr}");
        assert!(
            stderr.contains("report: a crash report is written: "),
            "{stderr}"
        );
        let crash = only(&dir, "crash-", ".txt");
        assert!(
            crash.contains("message: the crash the test asked for"),
            "{crash}"
        );
        assert!(crash.contains("at: crates"), "{crash}");
        assert!(crash.contains("reporting.rs:"), "{crash}");
        assert!(crash.contains("backtrace:\n"), "{crash}");
        assert!(crash.contains("report: build openmercs "), "{crash}");
        assert!(
            crash.contains("report: arguments --from-the-test"),
            "{crash}"
        );
        #[cfg(windows)]
        {
            assert!(crash.contains(".exe+0x"), "{crash}");
            let log = only(&dir, "log-", ".log");
            assert!(log.starts_with("OpenMercs log, started "), "{log}");
            for line in [
                "report: system ",
                "the first line \u{2014} out\n",
                "the second line \u{2014} err\n",
                "a line in two writes\n",
                "the crash the test asked for",
                "report: a crash report is written: ",
            ] {
                assert!(log.contains(line), "{line:?} not in {log}");
            }
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// **A crash no panic hook sees**: the watcher reads the pipes to
    /// their end after the game has gone, so the line printed just before
    /// the abort reaches the console and the log, and it writes a crash
    /// report from the exit code.
    #[cfg(windows)]
    #[test]
    fn an_abort_leaves_its_last_line_and_a_crash_report() {
        let (output, dir) = child("abort");
        let stdout = String::from_utf8_lossy(&output.stdout);
        assert_eq!(
            output.status.code().map(|code| code as u32),
            Some(0xC000_0409),
            "{stdout}"
        );
        assert!(
            stdout.contains("the last line before the abort\n"),
            "{stdout}"
        );
        let log = only(&dir, "log-", ".log");
        assert!(log.contains("the last line before the abort\n"), "{log}");
        let crash = only(&dir, "crash-", ".txt");
        assert!(
            crash.contains("exit code 0xC0000409: a fast fail"),
            "{crash}"
        );
        assert!(
            crash.contains("report: arguments --from-the-test"),
            "{crash}"
        );
        assert!(crash.contains("the last line before the abort"), "{crash}");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
