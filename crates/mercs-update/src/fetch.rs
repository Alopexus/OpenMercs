//! What a setup downloaded alone asks for: the latest release, found, fetched,
//! checked and installed. The feed, the kept packs, the signature and the
//! unpacking are the updater's own; here are only their order for a folder
//! that has no installation yet, and what a player reads.
use super::{
    ASKED, Asked, CANCEL_IT, Feed, HELD, Manifest, NO_CURL, Packs, Pending, Progress, Result,
    State, Stopped, clean, expand, hash, heed, lease, length, manifest, manifest_id, owned_path,
    place, program, read_record, released, remove_if_present, require, settle, slot, vacant,
};
use crate::own::{self, Own};
use semver::Version;
use std::{
    collections::VecDeque,
    env,
    error::Error,
    ffi::OsString,
    fs,
    io::{self, IsTerminal, Write},
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, Ordering::Relaxed},
    time::{Duration, Instant},
};

/// One setup at a time downloads for a folder. The system lets go of it when
/// the setup ends, however it ends.
pub(super) const LOCK: &str = "download.lock";
pub(super) const PAGE: &str = "https://github.com/Alopexus/OpenMercs/releases";

pub(super) fn run(op: &str, args: &[OsString], progress: &mut Progress) -> Result<u8> {
    PLAIN.store(true, Relaxed);
    if op == "latest" {
        let work = Pending::create(&env::temp_dir())?;
        let m = newest(&Feed::discover(&work.0)?, &work.0)?;
        // Which release, how much there is to fetch, and which packs are its.
        println!(
            "LATEST {} {} {}",
            m.version,
            m.parts.iter().map(|p| p.size).sum::<u64>(),
            &manifest_id(&work.0)?[..16]
        );
        return Ok(0);
    }
    let folder = PathBuf::from(args.first().ok_or("missing folder")?);
    let more = args.get(1).and_then(|a| a.to_str());
    match op {
        "survey" => own::survey(&folder, more == Some("--ask"), progress),
        "fetch" => {
            // The packs a player has already are looked for there first.
            let own = match (more, args.get(2)) {
                (Some("--from"), Some(own)) => Some(Own::scan(Path::new(own))?),
                (None, None) => None,
                _ => return Err("fetch DEST [--from FOLDER]".into()),
            };
            fetch(&place(&folder)?, own.as_ref(), progress)
        }
        "forget" => {
            let root = place(&folder)?;
            let home = Packs::home(&root)?;
            if home.try_exists()? {
                drop(only(&home)?);
                Packs::discard(&root, None);
            }
            Ok(0)
        }
        _ => vouch(&folder),
    }
}
fn only(home: &Path) -> Result<fs::File> {
    lease(home, LOCK, false)
        .map_err(|_| "Another setup is already downloading for this folder. Let it finish, or close it and try again.".into())
}
/// The latest release of the feed, its description verified.
pub(super) fn newest(feed: &Feed, dir: &Path) -> Result<Manifest> {
    let m = feed.fetch(dir)?;
    released(&m)?;
    // A setup is as old as its release. An older one offered as the latest
    // was withdrawn, or put there by someone else.
    let own = env!("CARGO_PKG_VERSION");
    if Version::parse(&m.version)? < Version::parse(own)? {
        return Err(format!(
            "The latest release on GitHub is {}, which is older than this setup ({own}), so it was refused. Download the setup again from the releases page: {PAGE}",
            m.version
        )
        .into());
    }
    Ok(m)
}
fn fetch(root: &Path, own: Option<&Own>, progress: &mut Progress) -> Result<u8> {
    if root.try_exists()? {
        clean(root)?;
        require(
            !root.join("current.json").exists(),
            "OpenMercs is already installed in this folder. Start it there: its UPDATES page brings new versions. Nothing was changed.",
        )?;
        vacant(root)?;
    }
    let home = Packs::home(root)?;
    fs::create_dir_all(&home)?;
    clean(&home)?;
    let alone = only(&home)?;
    // What an earlier setup was unpacking when it, or the computer, ended.
    for half in fs::read_dir(&home)?.flatten() {
        if let Some(name) = half.file_name().to_str()
            && let Ok(dir) = owned_path(&home, name)
        {
            fs::remove_dir_all(dir)?;
        }
    }
    let done = bring(root, &home, own, progress);
    drop(alone);
    match done {
        Ok(m) => {
            Packs::discard(root, None);
            println!("Installed {} to {}", m.version, root.display());
            Ok(0)
        }
        Err(e) => {
            if e.is::<Asked>() && ASKED.load(Relaxed) == CANCEL_IT {
                Packs::discard(root, None);
            }
            // Nothing arrived: leave no empty folders.
            for release in fs::read_dir(&home).into_iter().flatten().flatten() {
                let _ = fs::remove_dir(release.path());
            }
            let _ = remove_if_present(&home.join(LOCK));
            let _ = fs::remove_dir(&home);
            if e.is::<Asked>() { Ok(HELD) } else { Err(e) }
        }
    }
}
fn bring(root: &Path, home: &Path, own: Option<&Own>, progress: &mut Progress) -> Result<Manifest> {
    let work = Pending::create(home)?;
    let dir = Pending::create(&work.0)?;
    let feed = Feed::discover(&dir.0)?;
    let m = newest(&feed, &dir.0)?;
    let packs = Packs::open(root, &dir.0, &manifest_id(&dir.0)?)?;
    require(packs.0.starts_with(home), "the download has no folder")?;
    packs.fill(&feed, own, &m, progress)?;
    heed()?;
    // The packs stay until all of it is installed: a file that a security
    // program holds must not cost the player the download.
    expand(&feed, Some(&packs), true, &dir.0, &m, progress)?;
    settle(root, work, dir, &m, None)?;
    Ok(m)
}
/// An installation from a folder ends a download begun for the same place.
pub(super) fn done_with(root: &Path) {
    if let Ok(home) = Packs::home(root)
        && home.is_dir()
        && let Ok(alone) = only(&home)
    {
        drop(alone);
        Packs::discard(root, None);
    }
}
/// Whether the bootstrap of an installation is the one its signed release
/// names. A setup of an earlier version that fetched a later one asks.
fn vouch(root: &Path) -> Result<u8> {
    clean(root)?;
    let state: State = read_record(root, "current.json")?;
    let m = manifest(&slot(root, &state.active)?)?;
    let name = format!("mercs-update{}", env::consts::EXE_SUFFIX);
    let helper = program(root, "update");
    clean(&helper)?;
    let named = m.files.iter().find(|e| e.path == name).ok_or("updater")?;
    require(
        length(&helper) == named.size && hash(&fs::read(helper)?) == named.sha256,
        "The updater in this folder is not the installed release's.",
    )?;
    Ok(0)
}

/// Set for the commands a player reads the answer of, not the launcher.
pub(super) static PLAIN: AtomicBool = AtomicBool::new(false);
pub(super) const BLOCKED: &str = "Windows security blocked a file. Check Protection History before retrying. Keep antivirus protection on.";
fn system(e: &(dyn Error + 'static)) -> Option<i32> {
    e.downcast_ref::<io::Error>()?.raw_os_error()
}
pub(super) fn blocked(e: &(dyn Error + 'static)) -> bool {
    cfg!(windows) && matches!(system(e), Some(225 | 226))
}
/// A failure as a player reads it: what happened, and what to do.
pub(super) fn plain(e: &(dyn Error + 'static)) -> String {
    const KEPT: &str = " What has arrived is kept: try again to carry on.";
    if let Some(stopped) = e.downcast_ref::<Stopped>() {
        let refused = |codes: &[&str]| {
            stopped.code == Some(22) && codes.iter().any(|c| stopped.why.ends_with(c))
        };
        let said = match stopped.code {
            _ if refused(&["403", "429"]) => {
                "GitHub is refusing this connection for now: too many requests came from it. Wait an hour, then try again."
            }
            _ if refused(&["404"]) => {
                "GitHub has no such file. The release may be changing just now. Try again in a few minutes."
            }
            Some(22) => "GitHub has a fault at the moment. Try again in a few minutes.",
            Some(5..=7) => {
                "GitHub cannot be reached. Check that this computer is on the internet, then try again."
            }
            Some(35 | 51 | 58 | 60 | 77 | 80 | 83 | 90 | 91) => {
                "No secure connection to GitHub could be made, so nothing was fetched over it. Check this computer's date and time, then try again."
            }
            Some(23) => {
                "The download could not be written to the drive. Check that there is room on it, then try again."
            }
            Some(28) => "The connection is too slow, or it stopped. Try again in a few minutes.",
            _ => "The connection to GitHub broke off. Try again in a few minutes.",
        };
        return format!("{said}{}", if stopped.pack { KEPT } else { "" });
    }
    if blocked(e) {
        return format!("{BLOCKED}{KEPT}");
    }
    match system(e) {
        Some(39 | 112) if cfg!(windows) => {
            return format!("The drive is full. Make room on it, then try again.{KEPT}");
        }
        Some(28) if cfg!(unix) => {
            return format!("The drive is full. Make room on it, then try again.{KEPT}");
        }
        Some(5 | 32 | 33) if cfg!(windows) => {
            return format!(
                "Windows would not let the setup use one of its files. Most often a security program is still checking it. Wait a minute, then try again.{KEPT}"
            );
        }
        Some(13 | 30) if cfg!(unix) => {
            return "The setup may not write to that folder. Choose another one.".into();
        }
        _ => {}
    }
    match e.to_string().as_str() {
        "untrusted release signature or no configured key" | "key identity" | "manifest size" => format!(
            "The release on GitHub does not carry OpenMercs' own signature, or its description did not arrive whole, so it was refused. Nothing was installed. Try again later, and if it stays, please report it: {PAGE}"
        ),
        "a downloaded part does not match the release" | "a downloaded part is short" => format!(
            "A file from GitHub is not the one the release was signed with, so it was deleted. Nothing was installed. Try again later, and if it stays, please report it: {PAGE}"
        ),
        "channel, format or platform mismatch"
        | "release identity"
        | "release tag mismatch"
        | "prerelease on stable feed"
        | "release is unavailable" => format!(
            "What GitHub offers as the latest release is not one for this setup, so it was refused. Nothing was installed. Look at the releases page: {PAGE}"
        ),
        "newer setup required" => format!(
            "The latest release needs a newer setup than this one. Download the setup again from the releases page: {PAGE}"
        ),
        "missing release asset" => format!(
            "The latest release has no complete package for this system. It may still be on its way up. Try again in an hour, or look at the releases page: {PAGE}"
        ),
        "offline, no local release fixture" => {
            "This is a test build, and it does not look for releases. Use it with its complete package.".into()
        }
        own::NO_LIST => format!(
            "This folder has no list of a release that OpenMercs signed for this system, or not its signature. Download the .json and the .sig from the releases page: {PAGE}"
        ),
        "choose a new destination" => {
            "This folder is not empty. Choose a new one, or one that OpenMercs was removed from.".into()
        }
        "repair requires the original signed release" => {
            "The installed version is not the latest release, so GitHub no longer offers it for a repair. Update it from the launcher, or use the package of the installed version.".into()
        }
        NO_CURL => {
            "The download is made with a program named curl, which this system does not have. Install the package curl (Debian and Ubuntu: sudo apt install curl), then try again.".into()
        }
        other => other.into(),
    }
}

/// How a report reads: how much, how fast, how long still.
pub(super) struct Words {
    /// Written for a person at a terminal, and not for a setup's window.
    terminal: bool,
    arrived: VecDeque<(Instant, u64)>,
    said: Option<(&'static str, u64)>,
}
/// The speed is that of the last seconds, once there are enough to tell.
const WINDOW: Duration = Duration::from_secs(10);
const SETTLED: Duration = Duration::from_secs(1);
impl Words {
    pub(super) fn new(terminal: bool) -> Self {
        PLAIN.store(true, Relaxed);
        Self {
            terminal,
            arrived: VecDeque::new(),
            said: None,
        }
    }
    pub(super) fn note(&mut self, at: Instant, p: &Progress) {
        if p.stage != "download" {
            self.arrived.clear();
            return;
        }
        self.arrived.push_back((at, p.done));
        while self.arrived.len() > 2 && at.duration_since(self.arrived[1].0) >= WINDOW {
            self.arrived.pop_front();
        }
    }
    pub(super) fn of(&self, p: &Progress) -> String {
        let mut words = format!("{} of {}", amount(p.done), amount(p.total));
        if p.stage == "download"
            && p.done < p.total
            && let (Some((from, had)), Some((to, has))) =
                (self.arrived.front(), self.arrived.back())
            && to.duration_since(*from) >= SETTLED
        {
            let speed = has.saturating_sub(*had) as f64 / to.duration_since(*from).as_secs_f64();
            if speed < 1. {
                words += "  ·  waiting for the connection";
            } else {
                words += &format!(
                    "  ·  {}/s  ·  {}",
                    amount(speed as u64),
                    left((p.total - p.done) as f64 / speed)
                );
            }
        }
        words
    }
    /// On a terminal one line that changes; in a file or a pipe one line for
    /// every tenth. False when it is not for this to show.
    pub(super) fn show(&mut self, p: &Progress) -> bool {
        if !self.terminal {
            return false;
        }
        let percent = p.done * 100 / p.total.max(1);
        let doing = match p.stage {
            "download" => "Downloading",
            "copy" => "Copying your files of",
            "look" => "Looking at your files for",
            "unpack" => "Checking and unpacking",
            _ => "Checking",
        };
        let line = format!(
            "{doing} OpenMercs {}: {percent}%  {}",
            p.version,
            self.of(p)
        );
        let mut out = io::stdout();
        if out.is_terminal() {
            let end = if p.done == p.total { "\n" } else { "" };
            if self.said != Some((p.stage, 100)) {
                let _ = write!(out, "\r{line}\x1b[K{end}");
            }
            self.said = Some((p.stage, percent));
        } else if self.said != Some((p.stage, percent / 10)) {
            self.said = Some((p.stage, percent / 10));
            let _ = writeln!(out, "{line}");
        }
        let _ = out.flush();
        true
    }
}
/// Decimal units, as the release page and most connections count.
pub(super) fn amount(bytes: u64) -> String {
    let n = bytes as f64;
    match bytes {
        0..1_000_000 => format!("{:.0} KB", n / 1e3),
        1_000_000..1_000_000_000 => format!("{:.1} MB", n / 1e6),
        _ => format!("{:.2} GB", n / 1e9),
    }
}
fn left(seconds: f64) -> String {
    let minutes = (seconds / 60.).ceil() as u64;
    match minutes {
        0..=1 if seconds < 50. => "less than a minute left".into(),
        0..=1 => "about a minute left".into(),
        2..=90 => format!("about {minutes} minutes left"),
        _ => format!("about {} hours left", (seconds / 3600.).round().max(2.)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::channel;

    fn stopped(code: i32, why: &str, pack: bool) -> String {
        plain(&Stopped {
            code: Some(code),
            why: why.into(),
            pack,
        })
    }

    #[test]
    fn a_failure_says_what_happened_and_what_is_kept() {
        let said = stopped(6, "Could not resolve host: api.github.com", false);
        assert!(said.contains("on the internet") && !said.contains("kept"));
        let said = stopped(7, "Failed to connect", true);
        assert!(said.contains("on the internet") && said.contains("kept"));
        let limited = "The requested URL returned error: 403";
        assert!(stopped(22, limited, false).contains("Wait an hour"));
        let fault = "The requested URL returned error: 503";
        assert!(stopped(22, fault, false).contains("a fault at the moment"));
        assert!(stopped(60, "certificate", false).contains("date and time"));
        assert!(stopped(23, "Failure writing", true).contains("room"));
        for code in [6, 22, 28, 35, 56, 60] {
            let said = stopped(code, "x", false).to_lowercase();
            for word in ["antivirus", "firewall", "disable", "turn off"] {
                assert!(!said.contains(word), "{code}: {said}");
            }
        }
        let full = if cfg!(windows) { 112 } else { 28 };
        assert!(plain(&io::Error::from_raw_os_error(full)).contains("drive is full"));
        if cfg!(windows) {
            let held = plain(&io::Error::from_raw_os_error(32));
            assert!(held.contains("still checking it") && held.contains("kept"));
        }
        let unsigned: Box<dyn Error> = "untrusted release signature or no configured key".into();
        assert!(plain(unsigned.as_ref()).contains("Nothing was installed"));
        let other: Box<dyn Error> = "something else".into();
        assert_eq!(plain(other.as_ref()), "something else");
    }

    #[test]
    fn a_report_says_how_fast_and_how_long() {
        let mut p = Progress {
            stage: "download",
            version: "1.0.2".into(),
            total: 3_000_000_000,
            ..Progress::default()
        };
        let mut words = Words::new(false);
        let start = Instant::now();
        words.note(start, &p);
        assert_eq!(words.of(&p), "0 KB of 3.00 GB");
        for second in 1..=20 {
            p.done = second * 8_000_000;
            words.note(start + Duration::from_secs(second), &p);
        }
        assert_eq!(
            words.of(&p),
            "160.0 MB of 3.00 GB  ·  8.0 MB/s  ·  about 6 minutes left"
        );
        for second in 21..=40 {
            words.note(start + Duration::from_secs(second), &p);
        }
        assert_eq!(
            words.of(&p),
            "160.0 MB of 3.00 GB  ·  waiting for the connection"
        );
        p.words = Some(words);
        assert!(p.line().contains("waiting for the connection"));
        p.words = None;
        assert!(!p.line().contains("words"), "the launcher's own reports");
        p.stage = "unpack";
        assert_eq!(Words::new(false).of(&p), "160.0 MB of 3.00 GB");
    }

    #[test]
    fn a_local_build_has_no_feed_but_a_loopback_one() {
        if channel() == "local" && env::var_os("OPENMERCS_FIXTURE").is_none() {
            let error = run("latest", &[], &mut Progress::quiet()).unwrap_err();
            assert!(plain(error.as_ref()).contains("test build"), "{error}");
        }
    }
}
