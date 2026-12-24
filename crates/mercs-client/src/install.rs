//! **Finding the original game** (item 1 of the next ten, the first-run
//! setup; ADR 0194).
//!
//! OpenMercs plays the player's own copy of the game and ships none of its
//! files, so the first thing a start needs is where that copy is. Until
//! now it was `MERCS_PRJ` or nothing: the client printed a console line
//! and left, which is a wall for anyone but the owner.
//!
//! A start now takes the archive's path from, in order:
//!
//! 1. `MERCS_PRJ`, as ever, which wins over everything;
//! 2. the path remembered from an earlier start, kept in `install.json`
//!    beside the saves and never in the install ([`remembered`]);
//! 3. a search of the places the original installs itself and of the
//!    client's own folder ([`candidates`]), the first usable one
//!    remembered;
//! 4. the player, asked in a window that says what was looked for and
//!    what is missing (`install_window`), for a start that has a window
//!    to ask in.
//!
//! A run with nobody at it (a self-test, a review, a probe, a `--make`)
//! takes `MERCS_PRJ` alone and stops without it, as before, so what it
//! reads never depends on what a machine happens to remember.
//!
//! [`check`] is what "usable" means: the archive is there and is an
//! archive, and each loose file the game reads beside it is found or
//! named with what is lost without it. Nothing is ever written into the
//! install.

use std::path::{Path, PathBuf};

/// The archive's lever: its path, which wins over what is remembered.
pub const LEVER: &str = "MERCS_PRJ";
/// Where the remembered path is kept, for a test or a second install:
/// `install.json` beside the saves without it.
pub const FILE_LEVER: &str = "MERCS_INSTALL";
/// The archive's name.
pub const ARCHIVE: &str = "MW2.PRJ";
/// **The archive every check of this project is run against**: the
/// Titanium edition's (`docs/reference-scenes.md`), by its SHA-256 and
/// its size. Another edition's is used, and said to be untested.
pub const TESTED_SHA256: &str = "1F4410C0B80F5AB62BFF64F1919B44E9123D8822365C4E77FD0D10A7FA178985";
pub const TESTED_BYTES: u64 = 51_841_737;

/// What was found of one thing the game reads.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum State {
    /// The archive, and it is the one this project is tested against.
    Tested,
    /// The archive, and it reads as one, but it is not the tested one.
    Untested,
    QuadrilogyCatalogue,
    Preview(&'static str),
    /// A loose file or folder, there.
    Found,
    Missing,
    /// There, but not what it should be, or not readable: why.
    Unreadable(String),
}

/// One thing the game reads from the install.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item {
    /// Its name in the install.
    pub name: &'static str,
    /// What it holds.
    pub what: &'static str,
    /// What is lost without it; empty for the archive, which nothing
    /// runs without.
    pub without: &'static str,
    pub state: State,
}

impl Item {
    /// Whether the game cannot start without it.
    #[must_use]
    pub fn needed(&self) -> bool {
        self.without.is_empty()
    }

    /// Whether it is there and usable.
    #[must_use]
    pub fn found(&self) -> bool {
        matches!(
            self.state,
            State::Tested
                | State::Untested
                | State::Preview(_)
                | State::Found
                | State::QuadrilogyCatalogue
        )
    }

    /// Its state in words, for the window and the log.
    #[must_use]
    pub fn words(&self) -> String {
        match &self.state {
            State::Tested => {
                "found: the Titanium edition's, the one this is tested with".to_owned()
            }
            State::Preview(name) => {
                format!("found: {name}. Compatibility is limited to the tested disc data.")
            }
            State::Untested => {
                "found, but not the edition this is tested with: it may play, and may not"
                    .to_owned()
            }
            State::Found => "found".to_owned(),
            State::QuadrilogyCatalogue => {
                "Verified Quadrilogy catalogue (Titanium compatible).".into()
            }
            State::Missing if self.needed() => "missing".to_owned(),
            State::Missing => format!("missing: {}", self.without),
            State::Unreadable(why) => why.clone(),
        }
    }
}

/// The loose files and folders the game reads beside the archive: each
/// one's name, what it holds, and what is lost without it.
const BESIDE: [(&str, &str, &str); 6] = [
    (
        "SKYGND.PAR",
        "the skies' and the grounds' colours",
        "every sky is black",
    ),
    (
        "MW2SHELL.DLL",
        "the random contracts' catalogue",
        "a career plays, and offers no random contracts",
    ),
    ("DATABASE.MW2", "the menus' sounds", "the menus are silent"),
    ("SMK", "the videos", "no briefing or story video plays"),
    (
        "KEATING",
        "training audio",
        "Sgt. Unther's training voice lines will be unavailable",
    ),
    (
        "Missions",
        "the MercNet maps",
        "multiplayer has only the campaign's scenes",
    ),
];

/// What a check of an install found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Report {
    /// The archive's path, as checked.
    pub archive: PathBuf,
    /// The archive first, then each loose file.
    pub items: Vec<Item>,
}

impl Report {
    /// Import is stricter than discovery. Preserve separately recognised
    /// preview editions and never register an unknown build as Titanium.
    pub fn verify_import(mut self) -> Self {
        use crate::machine::titanium;
        let folder = self.archive.parent().unwrap_or(Path::new("."));
        let state = &self.items[0].state;
        if matches!(state, State::Preview(_) | State::Missing) {
            return self;
        }
        if matches!(state, State::Untested) {
            let reason = std::fs::read(&self.archive)
                .ok()
                .and_then(|data| titanium::mismatch(ARCHIVE, &data))
                .unwrap_or_else(|| "Unknown archive.".to_owned());
            self.items[0].state = State::Unreadable(format!("{reason} {}", titanium::HELP));
        }
        let missions = entry(folder, "Missions");
        let mut missing = Vec::new();
        for &(name, len, _, _) in titanium::FILES {
            if name == ARCHIVE {
                continue;
            }
            let mission = name.strip_prefix("Missions/");
            let file = match mission {
                Some(map) => missions.as_ref().and_then(|dir| entry(dir, map)),
                None => entry(folder, name),
            };
            let problem = match file {
                None if mission.is_some() => {
                    missing.push(name);
                    continue;
                }
                None => Some("Required file missing.".to_string()),
                Some(path) => match std::fs::metadata(&path) {
                    Ok(m) if m.len() > len + 1024 * 1024 => {
                        Some(format!("Expected {len} bytes, got {}.", m.len()))
                    }
                    _ => match std::fs::read(path) {
                        Ok(data) if titanium::quadrilogy(name, &data) => {
                            if let Some(item) = self.items.iter_mut().find(|item| item.name == name)
                            {
                                item.state = State::QuadrilogyCatalogue;
                            }
                            None
                        }
                        Ok(data) => titanium::mismatch(name, &data),
                        Err(e) => Some(format!("Cannot read file. {e}")),
                    },
                },
            };
            if let Some(reason) = problem {
                let item = Item {
                    name,
                    what: "Titanium verification",
                    without: "",
                    state: State::Unreadable(format!("{reason} {}", titanium::HELP)),
                };
                if let Some(old) = self.items.iter_mut().find(|i| i.name == name) {
                    *old = item
                } else {
                    self.items.push(item)
                }
            }
        }
        if !missing.is_empty()
            && let Some(item) = self
                .items
                .iter_mut()
                .find(|i| i.name == "Missions" && i.found())
        {
            item.state =
                State::Unreadable(format!("Missing optional maps: {}", missing.join(", ")));
        }
        self
    }

    /// **Whether the game can start from it**: the archive is there and
    /// reads as one. A missing loose file costs what its line says and
    /// stops nothing.
    #[must_use]
    pub fn usable(&self) -> bool {
        self.items.iter().all(|item| item.found() || !item.needed())
    }

    /// The report as lines, for the log.
    #[must_use]
    pub fn lines(&self) -> Vec<String> {
        self.items
            .iter()
            .map(|item| format!("{} ({}): {}", item.name, item.what, item.words()))
            .collect()
    }
}

/// A file's or folder's entry in `folder` by its name, whatever its case:
/// the original's own names are upper case on its disc and mixed once
/// installed, and not every file system forgives that.
fn entry(folder: &Path, name: &str) -> Option<PathBuf> {
    let exact = folder.join(name);
    if exact.exists() {
        return Some(exact);
    }
    std::fs::read_dir(folder)
        .ok()?
        .filter_map(Result::ok)
        .find(|e| e.file_name().to_string_lossy().eq_ignore_ascii_case(name))
        .map(|e| e.path())
}

/// **The archive a typed or dropped path means**: the path itself where it
/// is a file, the archive inside it where it is a folder (the install's
/// folder is what a player knows).
#[must_use]
pub fn archive_in(given: &Path) -> PathBuf {
    if given.is_dir() {
        entry(given, ARCHIVE).unwrap_or_else(|| given.join(ARCHIVE))
    } else {
        given.to_path_buf()
    }
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02X}")).collect()
}

/// The archive's state: read whole, scanned as an archive, and compared
/// with the tested one by its SHA-256.
fn archive_state(archive: &Path) -> State {
    if !archive.exists() {
        return State::Missing;
    }
    let bytes = match std::fs::read(archive) {
        Ok(bytes) => bytes,
        Err(error) => {
            return State::Unreadable(format!("found, but it could not be read: {error}"));
        }
    };
    if let Err(error) = mercs_formats::prj::scan(&bytes) {
        return State::Unreadable(format!(
            "found, but it is not a MechWarrior 2 archive: {error}"
        ));
    }
    let state = fingerprint(
        bytes.len() as u64,
        &hex(&mercs_texgen::key::sha256(&[&bytes])),
    );
    if state == State::Tested && crate::machine::crc32::crc32(&bytes) != 0xE975_F27A {
        return State::Unreadable("MW2.PRJ failed Titanium CRC-32 verification.".into());
    }
    state
}

use mercs_campaign::random_contract::{FX, ORIGINAL};

fn fingerprint(bytes: u64, hash: &str) -> State {
    match (bytes, hash) {
        (TESTED_BYTES, TESTED_SHA256) => State::Tested,
        (TESTED_BYTES, FX) => State::Preview("3Dfx Interactive Edition (preview)"),
        (41_479_843, ORIGINAL) => State::Preview("Original disc (incomplete graphics)"),
        _ => State::Untested,
    }
}

#[test]
fn equal_length_is_not_an_edition() {
    assert_eq!(fingerprint(TESTED_BYTES, TESTED_SHA256), State::Tested);
    assert!(matches!(fingerprint(TESTED_BYTES, FX), State::Preview(_)));
    assert!(matches!(
        fingerprint(41_479_843, ORIGINAL),
        State::Preview(_)
    ));
    assert_eq!(fingerprint(TESTED_BYTES, ORIGINAL), State::Untested);
    assert_eq!(fingerprint(TESTED_BYTES, "unknown"), State::Untested);
}

/// **Check an install by its archive's path**: the archive itself, and
/// each loose file the game reads beside it.
#[must_use]
pub fn check(archive: &Path) -> Report {
    let mut items = vec![Item {
        name: ARCHIVE,
        what: "the game's archive: its missions, Mechs, sounds and screens",
        without: "",
        state: archive_state(archive),
    }];
    let folder = archive.parent().unwrap_or(Path::new("."));
    for (name, what, without) in BESIDE {
        let found = entry(folder, name);
        let extension = match name {
            "SMK" => Some("smk"),
            "KEATING" => Some("sfl"),
            _ => None,
        };
        let state = match (found, extension) {
            (None, _) => State::Missing,
            (Some(dir), Some(ext))
                if !std::fs::read_dir(&dir)
                    .into_iter()
                    .flatten()
                    .flatten()
                    .any(|entry| {
                        entry
                            .path()
                            .extension()
                            .is_some_and(|s| s.eq_ignore_ascii_case(ext))
                            && std::fs::File::open(entry.path())
                                .and_then(|f| f.metadata())
                                .is_ok_and(|m| m.is_file() && m.len() > 0)
                    }) =>
            {
                State::Unreadable(format!("No readable .{ext} files. {without}."))
            }
            _ => State::Found,
        };
        items.push(Item {
            name,
            what,
            without,
            state,
        });
    }
    Report {
        archive: archive.to_path_buf(),
        items,
    }
}

/// The folders the original's installers use, under a drive's root.
const INSTALL_FOLDERS: [&str; 5] = [
    r"Program Files\Activision\Mercenaries Titanium",
    r"Program Files (x86)\Activision\Mercenaries Titanium",
    r"Activision\Mercenaries Titanium",
    r"Games\Mercenaries Titanium",
    "MERCS",
];

/// `folder` of [`INSTALL_FOLDERS`] under `drive`. Off Windows each part is
/// matched whatever its case, as Windows would have: a Wine drive is a
/// folder on a file system that tells `Program Files` from `program files`.
fn under(drive: &Path, folder: &str) -> PathBuf {
    folder.split('\\').fold(drive.to_path_buf(), |path, part| {
        if cfg!(windows) {
            path.join(part)
        } else {
            entry(&path, part).unwrap_or_else(|| path.join(part))
        }
    })
}

/// **Where the game is looked for**, in order: beside the client and one
/// folder up (a player who unpacks OpenMercs into the game's folder, or
/// beside it), then the installers' own folders on each drive that is
/// there. `exe` is the running client's path; `drives` the roots to try.
#[must_use]
pub fn candidates_from(exe: Option<&Path>, drives: &[PathBuf]) -> Vec<PathBuf> {
    let mut folders = Vec::new();
    if let Some(beside) = exe.and_then(Path::parent) {
        folders.push(beside.to_path_buf());
        if let Some(up) = beside.parent() {
            folders.push(up.to_path_buf());
        }
    }
    for drive in drives {
        for folder in INSTALL_FOLDERS {
            folders.push(under(drive, folder));
        }
    }
    folders
}

/// **The C: drives Wine keeps**, for a system the original never installed
/// itself on: a player there has the game where a Windows installer put it,
/// inside a Wine prefix. In order: `prefix` (Wine's own `WINEPREFIX`, when
/// set), Wine's default prefix in `home`, then each prefix Lutris and
/// Bottles made, which keep one a game. Only drives that are there.
#[must_use]
pub fn wine_drives(home: Option<&Path>, prefix: Option<&Path>) -> Vec<PathBuf> {
    let mut prefixes: Vec<PathBuf> = prefix.map(Path::to_path_buf).into_iter().collect();
    if let Some(home) = home {
        prefixes.push(home.join(".wine"));
        for shelf in [
            "Games",
            ".local/share/bottles/bottles",
            ".var/app/com.usebottles.bottles/data/bottles/bottles",
        ] {
            let mut made: Vec<PathBuf> = std::fs::read_dir(home.join(shelf))
                .into_iter()
                .flatten()
                .filter_map(Result::ok)
                .map(|e| e.path())
                .collect();
            made.sort();
            prefixes.extend(made);
        }
    }
    let mut drives = Vec::new();
    for prefix in prefixes {
        let drive = prefix.join("drive_c");
        if drive.is_dir() && !drives.contains(&drive) {
            drives.push(drive);
        }
    }
    drives
}

/// The fixed drives' roots on Windows, `C:` to `Z:`, that are there;
/// elsewhere [`wine_drives`].
fn drives() -> Vec<PathBuf> {
    if !cfg!(windows) {
        return wine_drives(
            std::env::var_os("HOME").map(PathBuf::from).as_deref(),
            std::env::var_os("WINEPREFIX").map(PathBuf::from).as_deref(),
        );
    }
    ('C'..='Z')
        .map(|letter| PathBuf::from(format!(r"{letter}:\")))
        .filter(|root| root.is_dir())
        .collect()
}

/// [`candidates_from`] for this run.
#[must_use]
pub fn candidates() -> Vec<PathBuf> {
    candidates_from(std::env::current_exe().ok().as_deref(), &drives())
}

/// **Search `folders`** for a usable install: the first one's report, and
/// every folder looked in, for the window to list.
#[must_use]
pub fn search(folders: &[PathBuf]) -> Option<Report> {
    folders
        .iter()
        .filter_map(|folder| entry(folder, ARCHIVE))
        .map(|archive| check(&archive))
        .find(Report::usable)
}

/// What `install.json` holds.
#[derive(Debug, serde::Serialize, serde::Deserialize)]
struct Remembered {
    archive: PathBuf,
}

/// Where the remembered path is kept: [`FILE_LEVER`]'s file, or
/// `install.json` beside the saves.
#[must_use]
pub fn remembered_file() -> Option<PathBuf> {
    crate::campaign::env_path(FILE_LEVER)
        .or_else(|| crate::campaign::data_dir().map(|dir| dir.join("Mercs").join("install.json")))
}

/// The archive's path as `file` remembers it, where it does.
pub(crate) fn remembered_in(file: &Path) -> Option<PathBuf> {
    let text = std::fs::read_to_string(file).ok()?;
    serde_json::from_str::<Remembered>(&text)
        .ok()
        .map(|remembered| remembered.archive)
}

/// **The archive's path remembered from an earlier start**, where one is
/// and the archive is still there.
#[must_use]
pub fn remembered() -> Option<PathBuf> {
    remembered_in(&remembered_file()?).filter(|archive| archive.is_file())
}

/// Remember `archive` in `file`, whole or not at all.
fn remember_in(file: &Path, archive: &Path) -> Result<(), String> {
    if remembered_in(file).as_deref() == Some(archive) {
        return Ok(());
    }
    let write = || -> std::io::Result<()> {
        if let Some(parent) = file.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let text = serde_json::to_string_pretty(&Remembered {
            archive: archive.to_path_buf(),
        })
        .map_err(std::io::Error::other)?;
        let temporary = file.with_extension(format!("pending-{}", std::process::id()));
        std::fs::write(&temporary, text)?;
        std::fs::rename(&temporary, file).inspect_err(|_| {
            let _ = std::fs::remove_file(&temporary);
        })
    };
    write().map_err(|error| format!("install.json: {error}"))
}

/// **Remember where the game is**, beside the saves.
pub fn remember(archive: &Path) -> Result<(), String> {
    let Some(file) = remembered_file() else {
        return Err("no data directory to keep install.json in".to_owned());
    };
    remember_in(&file, archive)
}

/// The archive this start plays ([`set_start`]).
static START: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();

/// **This start's archive**, set once by `main`, so whatever reads a file
/// beside the archive reads it beside the one being played, however the
/// start came by it.
///
/// **The loose sounds too** (`KEATING`, the training instructor's whole
/// part): their registry found its folder beside `MERCS_PRJ` alone, so a
/// start from the remembered or searched archive had none, and Deadeye was
/// silent (the owner, 2026-11-30, on the Mac). `MERCS_LOOSE_SOUNDS`
/// still names the folder outright.
pub fn set_start(archive: &Path) {
    let _ = START.set(archive.to_path_buf());
    if std::env::var_os(mercs_assets::loose_sounds::DIRECTORY_ENV).is_none() {
        mercs_assets::loose_sounds::install(mercs_assets::loose_sounds::Registry::beside_archive(
            archive,
        ));
    }
}

/// **The archive whose folder the loose files are read from**: this
/// start's, else the lever's (a test, which names it and starts nothing),
/// else an empty path.
#[must_use]
pub fn start_archive() -> PathBuf {
    START
        .get()
        .cloned()
        .or_else(|| crate::campaign::env_path(LEVER))
        .unwrap_or_default()
}

/// How a start came by its archive.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Found {
    /// `MERCS_PRJ` named it.
    Lever(PathBuf),
    /// An earlier start remembered it.
    Remembered(PathBuf),
    /// The search found it, with what its check said.
    Searched(Report),
    /// Nowhere: the player has to say. With the lever's path where the
    /// lever named one that is not there.
    Nowhere(Option<PathBuf>),
}

/// **Where a start's archive is**, without asking anyone: the lever's
/// where it is set (and there), else the remembered one, else the first
/// usable install the search finds in `folders`.
#[must_use]
pub fn find(lever: Option<PathBuf>, remembered: Option<PathBuf>, folders: &[PathBuf]) -> Found {
    if let Some(named) = lever {
        return if named.is_file() {
            Found::Lever(named)
        } else {
            Found::Nowhere(Some(named))
        };
    }
    if let Some(archive) = remembered {
        return Found::Remembered(archive);
    }
    match search(folders) {
        Some(report) => Found::Searched(report),
        None => Found::Nowhere(None),
    }
}

/// **The archive's path for this start**, or `None` where there is none
/// and the start should stop (having said why). `interactive`: someone is
/// at the game, so what is remembered and found may be used, and where
/// nothing is found the setup's window asks (`install_window`, run as a
/// child of this client so the game's own window is the only one this
/// process opens).
#[must_use]
pub fn archive_for_start(interactive: bool) -> Option<PathBuf> {
    let lever = crate::campaign::env_path(LEVER);
    if !interactive {
        // As before: the lever alone, so a self-test reads what its
        // environment names and nothing a machine remembers.
        return lever.or_else(|| {
            eprintln!("{LEVER} is not set; point it at an original {ARCHIVE}");
            None
        });
    }
    let found = find(lever, remembered(), &candidates());
    match found {
        Found::Lever(path) | Found::Remembered(path) => Some(path),
        Found::Searched(report) => {
            println!(
                "install: found the original game at {}",
                report.archive.display()
            );
            for line in report.lines() {
                println!("install: {line}");
            }
            if let Err(error) = remember(&report.archive) {
                eprintln!("install: {error}");
            }
            Some(report.archive)
        }
        Found::Nowhere(named) => {
            match &named {
                Some(path) => println!(
                    "install: {LEVER} is {}, which is not there; asking in the setup's window",
                    path.display()
                ),
                None => println!(
                    "install: the original game was not found; asking in the setup's window"
                ),
            }
            crate::install_window::ask(named.as_deref())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A folder of its own under the temporary directory.
    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("mercs-install-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// Bytes that scan as an archive: a real one's header is what the
    /// scanner wants, and the smallest that passes stands in for it.
    fn archive_bytes() -> Option<Vec<u8>> {
        let path = std::env::var_os(LEVER)?;
        std::fs::read(path).ok()
    }

    /// **A folder means the archive inside it**, whatever its case, and a
    /// file means itself.
    #[test]
    fn a_folder_names_the_archive_inside_it() {
        let dir = scratch("folder");
        assert_eq!(archive_in(&dir), dir.join(ARCHIVE), "not there yet");
        std::fs::write(dir.join("mw2.prj"), b"x").unwrap();
        let found = archive_in(&dir);
        assert!(
            found
                .file_name()
                .is_some_and(|n| n.to_string_lossy().eq_ignore_ascii_case(ARCHIVE)),
            "{found:?}"
        );
        assert!(found.is_file());
        assert_eq!(archive_in(&found), found);
        std::fs::remove_dir_all(&dir).ok();
    }

    /// **A check names each thing and what is lost without it**: no
    /// archive is not usable; a file that is no archive says so; the loose
    /// files are found whatever their case and stop nothing when missing.
    #[test]
    fn bad_titanium_files_are_reported_together_without_touching_the_copy() {
        let dir = scratch("bad-titanium");
        let archive = dir.join(ARCHIVE);
        std::fs::write(&archive, b"fixture").unwrap();
        std::fs::write(dir.join("mw2shell.dll"), b"changed").unwrap();
        std::fs::write(dir.join("database.mw2"), b"changed").unwrap();
        let mut report = check(&archive);
        report.items[0].state = State::Tested;
        let checked = report.verify_import();
        assert!(!checked.usable());
        for name in ["DATABASE.MW2", "MW2SHELL.DLL", "SKYGND.PAR"] {
            let bad = checked.items.iter().find(|i| i.name == name).unwrap();
            assert!(bad.needed() && !bad.found() && bad.words().contains("Quadrilogy"));
        }
        assert_eq!(std::fs::read(dir.join("mw2shell.dll")).unwrap(), b"changed");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_check_says_what_is_there_and_what_is_lost() {
        let dir = scratch("check");
        let archive = dir.join(ARCHIVE);
        let empty = check(&archive);
        assert!(!empty.usable());
        assert_eq!(empty.items[0].state, State::Missing);
        assert_eq!(empty.items.len(), 1 + BESIDE.len());
        assert!(empty.items[1..].iter().all(|i| i.state == State::Missing));
        assert!(empty.items[1..].iter().all(|i| !i.needed()));
        assert!(empty.items[0].needed());
        assert!(empty.lines()[1].contains("every sky is black"));

        std::fs::write(&archive, b"not an archive").unwrap();
        let wrong = check(&archive);
        assert!(!wrong.usable());
        assert!(
            matches!(&wrong.items[0].state, State::Unreadable(why) if why.contains("not a MechWarrior 2 archive")),
            "{:?}",
            wrong.items[0].state
        );

        std::fs::write(dir.join("skygnd.par"), b"x").unwrap();
        std::fs::create_dir(dir.join("smk")).unwrap();
        let some = check(&archive);
        let state = |name: &str| {
            some.items
                .iter()
                .find(|i| i.name == name)
                .map(|i| i.state.clone())
        };
        assert_eq!(state("SKYGND.PAR"), Some(State::Found));
        assert!(matches!(state("SMK"), Some(State::Unreadable(_))));
        assert_eq!(state("KEATING"), Some(State::Missing));
        std::fs::write(dir.join("smk/intro.SmK"), b"movie").unwrap();
        std::fs::create_dir(dir.join("keating")).unwrap();
        std::fs::write(dir.join("keating/training.SfL"), b"speech").unwrap();
        assert!(
            check(&archive)
                .items
                .iter()
                .filter(|i| matches!(i.name, "SMK" | "KEATING"))
                .all(Item::found)
        );
        assert_eq!(state("MW2SHELL.DLL"), Some(State::Missing));
        std::fs::remove_dir_all(&dir).ok();
    }

    /// **The search looks beside the client first, then where the
    /// installers put the game**, drive by drive, and finds nothing where
    /// no archive is.
    #[test]
    fn the_search_looks_beside_the_client_then_on_each_drive() {
        // The client's own path as the system spells one: a Windows path
        // has no parent elsewhere, where `\` is no separator. The drives'
        // half joins as it is everywhere, though only Windows searches them.
        let (exe, beside, up) = if cfg!(windows) {
            (
                r"D:\OpenMercs\bin\mercs-client.exe",
                r"D:\OpenMercs\bin",
                r"D:\OpenMercs",
            )
        } else {
            (
                "/opt/OpenMercs/bin/mercs-client",
                "/opt/OpenMercs/bin",
                "/opt/OpenMercs",
            )
        };
        let drives = [PathBuf::from(r"C:\"), PathBuf::from(r"E:\")];
        let folders = candidates_from(Some(Path::new(exe)), &drives);
        assert_eq!(folders[0], Path::new(beside));
        assert_eq!(folders[1], Path::new(up));
        assert_eq!(folders.len(), 2 + 2 * INSTALL_FOLDERS.len());
        assert_eq!(
            folders[2],
            Path::new(r"C:\")
                .join("Program Files")
                .join("Activision")
                .join("Mercenaries Titanium")
        );
        assert!(folders.iter().any(|f| f.starts_with(r"E:\")));
        assert_eq!(candidates_from(None, &[]), Vec::<PathBuf>::new());
        let dir = scratch("search");
        assert_eq!(search(&[dir.clone(), dir.join("nowhere")]), None);
        std::fs::write(dir.join(ARCHIVE), b"not an archive").unwrap();
        assert_eq!(
            search(std::slice::from_ref(&dir)),
            None,
            "there, but no archive"
        );
        std::fs::remove_dir_all(&dir).ok();
    }

    /// **Off Windows the search reaches into Wine's C: drives**: the prefix
    /// Wine was told to use, its default, and the ones Lutris and Bottles
    /// keep a game each; a prefix without a drive is passed over. Inside a
    /// drive the installer's folders are found whatever their case.
    #[test]
    fn wine_prefixes_are_drives_and_their_folders_match_in_any_case() {
        let home = scratch("wine");
        let named = home.join("elsewhere").join("prefix");
        for prefix in [
            named.clone(),
            home.join(".wine"),
            home.join("Games").join("mercs"),
            home.join(".local/share/bottles/bottles").join("Old games"),
        ] {
            std::fs::create_dir_all(prefix.join("drive_c")).unwrap();
        }
        std::fs::create_dir_all(home.join("Games").join("native-game")).unwrap();
        assert_eq!(
            wine_drives(Some(&home), Some(&named)),
            [
                named.join("drive_c"),
                home.join(".wine").join("drive_c"),
                home.join("Games").join("mercs").join("drive_c"),
                home.join(".local/share/bottles/bottles")
                    .join("Old games")
                    .join("drive_c"),
            ]
        );
        assert_eq!(wine_drives(Some(&home), Some(&home.join(".wine"))).len(), 3);
        assert_eq!(wine_drives(None, None), Vec::<PathBuf>::new());

        let drive = home.join(".wine").join("drive_c");
        let installed = drive
            .join("program files")
            .join("ACTIVISION")
            .join("Mercenaries Titanium");
        std::fs::create_dir_all(&installed).unwrap();
        let folders = candidates_from(None, std::slice::from_ref(&drive));
        assert_eq!(folders.len(), INSTALL_FOLDERS.len());
        assert!(folders[0].is_dir(), "{} is there", folders[0].display());
        // The same folder everywhere, and spelt as it is on the disk where the
        // disk tells the cases apart: its own affair, whatever the system.
        std::fs::write(installed.join("mark"), b"x").unwrap();
        assert!(folders[0].join("mark").is_file());
        std::fs::create_dir(home.join("Case")).unwrap();
        if !home.join("cASE").exists() {
            assert_eq!(folders[0], installed);
        }
        assert_eq!(folders[4], drive.join("MERCS"), "absent, named as is");
        std::fs::remove_dir_all(&home).ok();
    }

    /// **The path is remembered beside the saves and forgotten when the
    /// archive is gone**; a file that does not read remembers nothing.
    #[test]
    fn the_path_is_remembered_and_read_back() {
        let dir = scratch("remember");
        let file = dir.join("deeper").join("install.json");
        let archive = dir.join(ARCHIVE);
        assert_eq!(remembered_in(&file), None);
        remember_in(&file, &archive).unwrap();
        assert_eq!(remembered_in(&file), Some(archive.clone()));
        let text = std::fs::read_to_string(&file).unwrap();
        assert!(text.contains("\"archive\""), "{text}");
        let original = format!("{text}\n");
        std::fs::write(&file, &original).unwrap();
        remember_in(&file, &archive).unwrap();
        assert_eq!(std::fs::read_to_string(&file).unwrap(), original);
        std::fs::write(&file, "{").unwrap();
        assert_eq!(remembered_in(&file), None);
        std::fs::remove_dir_all(&dir).ok();
    }

    /// **The order a start looks in**: the lever where it names a file,
    /// and nowhere (with its path) where it names none; then what is
    /// remembered; then the search; then nowhere.
    #[test]
    fn a_start_takes_the_lever_then_the_remembered_then_the_search() {
        let dir = scratch("find");
        let archive = dir.join(ARCHIVE);
        std::fs::write(&archive, b"x").unwrap();
        let other = dir.join("other.prj");
        assert_eq!(
            find(Some(archive.clone()), Some(other.clone()), &[]),
            Found::Lever(archive.clone())
        );
        assert_eq!(
            find(Some(other.clone()), Some(archive.clone()), &[]),
            Found::Nowhere(Some(other)),
            "a lever naming nothing is not passed over"
        );
        assert_eq!(
            find(None, Some(archive.clone()), std::slice::from_ref(&dir)),
            Found::Remembered(archive)
        );
        assert_eq!(
            find(None, None, std::slice::from_ref(&dir)),
            Found::Nowhere(None)
        );
        std::fs::remove_dir_all(&dir).ok();
    }

    /// **The tested archive is known by its hash** (the suite's
    /// environment names it): the check says so, the search finds its
    /// folder, and one changed byte makes it an untested one.
    #[test]
    #[ignore = "needs MERCS_PRJ"]
    fn the_tested_archive_is_known_by_its_hash() {
        let bytes = archive_bytes().expect("MERCS_PRJ");
        let real = PathBuf::from(std::env::var_os(LEVER).unwrap());
        let report = check(&real);
        let verified = report.clone().verify_import();
        assert!(verified.usable(), "{:?}", verified.lines());
        assert_eq!(report.items[0].state, State::Tested, "{:?}", report.lines());
        assert!(report.usable());
        assert!(report.items.iter().all(Item::found), "{:?}", report.lines());
        let folder = real.parent().unwrap().to_path_buf();
        assert_eq!(search(&[folder]).map(|r| r.archive), Some(real));
        let dir = scratch("untested");
        let mut changed = bytes;
        let last = changed.len() - 1;
        changed[last] ^= 1;
        std::fs::write(dir.join(ARCHIVE), &changed).unwrap();
        let other = check(&dir.join(ARCHIVE));
        assert!(!other.clone().verify_import().usable());
        assert_eq!(other.items[0].state, State::Untested);
        assert!(
            other.usable(),
            "another edition is used, and said to be untested"
        );
        std::fs::remove_dir_all(&dir).ok();
    }
}
