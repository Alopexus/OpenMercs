//! **Packed files opened by the launcher** (ADR 0343): ZIP, 7z and RAR, with
//! the game in them as a folder, an install, a disc's files or a disc image.
//!
//! A ZIP is read here. For the rest the system's own unpacker is asked, or one
//! the player has: it lists what is in the file, then gives the contents to a
//! pipe, one after the other. **No name from inside is ever given to it or
//! written to**: what is wanted is known by its place in the list, and goes to
//! a file with a number for a name, in a folder of ours that is gone
//! afterwards.
use crate::{
    disc::{self, ARCHIVE, At, Folders, Image, Node, Tree},
    trouble::{Kind, Trouble},
};
use std::{
    collections::BTreeMap,
    fs::{self, File},
    io::{self, BufReader, Cursor, Read, Seek, SeekFrom, Write},
    path::{Path, PathBuf},
    process::{Child, ChildStdout, Command, Stdio},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

/// More than any disc of a game has, or a folder of discs.
const MOST_ENTRIES: usize = 20_000;
/// The most a packed file may hold, by its own list.
const MOST_HELD: u64 = 16_000_000_000;
/// The longest disc image taken out of one: above any CD's.
const LONGEST_IMAGE: u64 = 2_000_000_000;
/// The most a list may take, in text.
const LONGEST_LIST: u64 = 16 * 1024 * 1024;
const LIST_TIME: Duration = Duration::from_secs(30);
const OPEN_TIME: Duration = Duration::from_secs(30 * 60);
/// Enough of an image to know its volume by.
const HEAD: u64 = 1024 * 1024;
/// What is made of it in the end: the game's own files.
pub const COPY: u64 = 170_000_000;

/// Whether a file is a packed one of the three kinds players have.
pub fn is(path: &Path) -> bool {
    let mut head = [0; 8];
    File::open(path)
        .and_then(|mut f| f.read(&mut head))
        .is_ok_and(|n| {
            let head = &head[..n];
            head.starts_with(b"PK\x03\x04")
                || head.starts_with(b"PK\x05\x06")
                || head.starts_with(b"PK\x07\x08")
                || head.starts_with(b"7z\xBC\xAF\x27\x1C")
                || head.starts_with(b"Rar!\x1A\x07")
        })
}

/// One thing in a packed file.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Entry {
    /// Its path in capitals, folder by folder. Empty for a name that could
    /// mean another place: such a one is passed over.
    path: Vec<String>,
    /// Its own name as it is written.
    name: String,
    len: u64,
    crc: Option<u32>,
    dir: bool,
    locked: bool,
}

impl Entry {
    fn new(name: &str, len: u64, dir: bool) -> Self {
        let parts: Vec<&str> = name
            .split(['/', '\\'])
            .filter(|p| !p.is_empty() && *p != ".")
            .collect();
        let bad = |p: &&str| *p == ".." || p.contains(':') || p.chars().any(char::is_control);
        let outside = name.starts_with(['/', '\\']) || parts.iter().any(bad);
        Self {
            name: parts.last().copied().unwrap_or_default().to_owned(),
            path: if outside {
                Vec::new()
            } else {
                parts.iter().map(|p| p.to_ascii_uppercase()).collect()
            },
            len,
            crc: None,
            dir,
            locked: false,
        }
    }
}

/// A program that lists a packed file and gives its contents to a pipe, in
/// the order of its list.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Tool {
    program: PathBuf,
    speaks: Speaks,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Speaks {
    /// `bsdtar`, which Windows and macOS have as their own.
    Tar,
    SevenZip,
    #[cfg_attr(windows, allow(dead_code))] // nobody has it there without WinRAR
    Unrar,
}

/// The unpackers of this computer, its own first. Each is named by its whole
/// path in a folder of the system's: what `PATH` leads to is not asked.
fn tools() -> Vec<Tool> {
    let mut found: Vec<(PathBuf, Speaks)> = Vec::new();
    #[cfg(windows)]
    {
        if let Some(system) = system_folder() {
            found.push((system.join("tar.exe"), Speaks::Tar));
        }
        for name in ["ProgramW6432", "ProgramFiles"] {
            if let Some(programs) = crate::machine::paths::env_path(name) {
                found.push((programs.join(r"7-Zip\7z.exe"), Speaks::SevenZip));
            }
        }
    }
    #[cfg(not(windows))]
    for (name, speaks) in [
        ("bsdtar", Speaks::Tar),
        ("7zz", Speaks::SevenZip),
        ("7z", Speaks::SevenZip),
        ("7za", Speaks::SevenZip),
        ("unrar", Speaks::Unrar),
        ("unrar-nonfree", Speaks::Unrar),
    ] {
        for folder in ["/usr/bin", "/usr/local/bin", "/opt/homebrew/bin"] {
            found.push((Path::new(folder).join(name), speaks));
        }
    }
    found.dedup();
    found
        .into_iter()
        .filter(|(program, _)| program.is_file())
        .map(|(program, speaks)| Tool { program, speaks })
        .collect()
}

#[cfg(windows)]
fn system_folder() -> Option<PathBuf> {
    use std::os::windows::ffi::OsStringExt;
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetSystemDirectoryW(buffer: *mut u16, length: u32) -> u32;
    }
    let mut buffer = [0u16; 512];
    // SAFETY: the buffer and its length go together.
    let n = unsafe { GetSystemDirectoryW(buffer.as_mut_ptr(), buffer.len() as u32) } as usize;
    (1..buffer.len())
        .contains(&n)
        .then(|| std::ffi::OsString::from_wide(&buffer[..n]).into())
}

/// A run of a tool, ended when it takes too long, when the player says STOP,
/// and when it is let go.
struct Run {
    child: Arc<Mutex<Child>>,
    out: ChildStdout,
    said: Option<std::thread::JoinHandle<String>>,
    done: Arc<AtomicBool>,
}

impl Run {
    fn start(
        tool: &Tool,
        file: &Path,
        list: bool,
        limit: Duration,
        stop: &Arc<AtomicBool>,
    ) -> io::Result<Self> {
        let mut command = Command::new(&tool.program);
        match (tool.speaks, list) {
            // The file is its input: a path outside the system's own code page
            // does not reach this program. A password is given so that none
            // is asked for.
            (Speaks::Tar, true) => {
                command.args(["--numeric-owner", "--passphrase", "-", "-tvf", "-"])
            }
            (Speaks::Tar, false) => command.args(["--passphrase", "-", "-xOf", "-"]),
            (Speaks::SevenZip, true) => command.args(["l", "-slt", "-ba", "-p-", "--"]),
            (Speaks::SevenZip, false) => command.args(["e", "-so", "-bd", "-p-", "--"]),
            (Speaks::Unrar, true) => command.args(["lt", "-p-", "--"]),
            (Speaks::Unrar, false) => command.args(["p", "-inul", "-p-", "--"]),
        };
        if tool.speaks == Speaks::Tar {
            command.stdin(File::open(file)?);
        } else {
            // Whole, so that it never begins as an option does.
            command.arg(std::path::absolute(file)?);
            command.stdin(Stdio::null());
        }
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            command.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
        }
        #[cfg(target_os = "macos")]
        command.env("LC_ALL", "en_US.UTF-8");
        #[cfg(all(unix, not(target_os = "macos")))]
        command.env("LC_ALL", "C.UTF-8");
        let mut child = command
            .current_dir(tool.program.parent().unwrap_or(Path::new("/")))
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()?;
        let out = child.stdout.take().expect("piped output");
        let mut faults = child.stderr.take().expect("piped faults");
        let said = std::thread::spawn(move || {
            let mut said = Vec::new();
            let _ = faults.by_ref().take(64 * 1024).read_to_end(&mut said);
            // Read on, or it would wait for a reader for ever.
            let _ = io::copy(&mut faults, &mut io::sink());
            // It may say the same of every file in there.
            let said = String::from_utf8_lossy(&said).into_owned();
            let end = said
                .char_indices()
                .nth(1500)
                .map_or(said.len(), |(at, _)| at);
            said[..end].to_owned()
        });
        let child = Arc::new(Mutex::new(child));
        let done = Arc::new(AtomicBool::new(false));
        std::thread::spawn({
            let (child, done, stop) = (child.clone(), done.clone(), stop.clone());
            move || {
                let end = Instant::now() + limit;
                while !done.load(Ordering::Relaxed) {
                    if stop.load(Ordering::Relaxed) || Instant::now() > end {
                        let _ = child.lock().unwrap().kill();
                        return;
                    }
                    std::thread::sleep(Duration::from_millis(50));
                }
            }
        });
        Ok(Self {
            child,
            out,
            said: Some(said),
            done,
        })
    }

    /// End it, whatever it is at, and give what it said of faults.
    fn end(mut self, wait: bool) -> (bool, String) {
        let mut fine = false;
        if wait {
            // Its output is read to the end: it is leaving by itself.
            let end = Instant::now() + Duration::from_secs(5);
            while Instant::now() < end {
                if let Ok(Some(status)) = self.child.lock().unwrap().try_wait() {
                    fine = status.success();
                    break;
                }
                std::thread::sleep(Duration::from_millis(5));
            }
        }
        self.finish();
        let said = self.said.take().and_then(|s| s.join().ok());
        (fine, said.unwrap_or_default())
    }

    fn finish(&mut self) {
        self.done.store(true, Ordering::Relaxed);
        let mut child = self.child.lock().unwrap();
        let _ = child.kill();
        let _ = child.wait();
    }
}

impl Drop for Run {
    fn drop(&mut self) {
        self.finish();
    }
}

/// What a tool's own words about a failure come to.
fn fault(said: &str) -> Kind {
    let said = said.to_lowercase();
    let says = |words: &[&str]| words.iter().any(|w| said.contains(w));
    if says(&["encrypt", "passphrase", "password", "crypto"]) {
        Kind::Locked
    } else if says(&["volume"]) {
        Kind::PartMissing
    } else if says(&[
        "unsupported",
        "not supported",
        "unrecognized",
        "cannot open the file as",
        "can not open the file as",
        "is not rar archive",
    ]) {
        Kind::Packed
    } else {
        Kind::PackedDamaged
    }
}

/// `bsdtar -tv`: mode, links, owner, group, length, a date in the system's
/// own words that ends with a time or a year, the name.
fn tar_line(line: &str) -> Option<Entry> {
    let mut rest = line;
    let mut word = || {
        rest = rest.trim_start_matches(' ');
        let (word, after) = rest.split_once(' ')?;
        rest = after;
        Some(word)
    };
    let mode = word()?.chars().next()?;
    for _ in 0..3 {
        word()?;
    }
    let len = word()?.parse();
    let ends = |w: &str| {
        let digits = |w: &str, n| w.len() == n && w.bytes().all(|b| b.is_ascii_digit());
        digits(w, 4)
            || w.split_once(':')
                .is_some_and(|(h, m)| digits(h, 2) && digits(m, 2))
    };
    for n in 0..7 {
        if ends(word()?) {
            break;
        }
        if n == 6 {
            return None;
        }
    }
    // A link's own length is nothing, and what it leads to is not followed.
    let len = len.ok().filter(|_| mode == '-').unwrap_or(0);
    let mut entry = Entry::new(rest, len, mode == 'd');
    if mode != '-' && mode != 'd' {
        entry.path.clear();
    }
    Some(entry)
}

/// The records of `7z l -slt` and `unrar lt`: a line for each property, an
/// empty one between two things.
fn records(text: &str, mark: &str) -> Vec<BTreeMap<String, String>> {
    let mut all = vec![BTreeMap::new()];
    for line in text.lines() {
        if line.trim().is_empty() {
            all.push(BTreeMap::new());
        } else if let Some((key, value)) = line.split_once(mark) {
            all.last_mut()
                .unwrap()
                .entry(key.trim().to_owned())
                .or_insert_with(|| value.to_owned());
        }
    }
    all.retain(|r| !r.is_empty());
    all
}

fn seven_line(row: &BTreeMap<String, String>) -> Option<Entry> {
    let of = |key: &str| row.get(key).map_or("", String::as_str).trim();
    let attributes = of("Attributes");
    let dir = of("Folder") == "+" || attributes.starts_with('D');
    let mut entry = Entry::new(row.get("Path")?, of("Size").parse().unwrap_or(0), dir);
    entry.crc = u32::from_str_radix(of("CRC"), 16).ok();
    entry.locked = of("Encrypted") == "+";
    if attributes.split(' ').any(|a| a.starts_with('l')) || !of("Symbolic Link").is_empty() {
        entry.path.clear();
    }
    Some(entry)
}

fn unrar_line(row: &BTreeMap<String, String>) -> Option<Entry> {
    let of = |key: &str| row.get(key).map_or("", String::as_str).trim();
    let kind = of("Type");
    if kind.is_empty() {
        return None;
    }
    let file = kind == "File";
    let mut entry = Entry::new(
        row.get("Name")?,
        of("Size").parse().ok().filter(|_| file).unwrap_or(0),
        kind == "Directory",
    );
    entry.crc = u32::from_str_radix(of("CRC32"), 16).ok();
    entry.locked = of("Flags").contains("encrypted");
    if !file && kind != "Directory" {
        entry.path.clear();
    }
    Some(entry)
}

impl Tool {
    /// The list, and whether names were passed over in it.
    fn list(&self, file: &Path, stop: &Arc<AtomicBool>) -> Result<(Vec<Entry>, bool), Trouble> {
        let trouble = |kind, said: &str| {
            let program = self.program.display();
            Trouble::new(kind, format!("{program}: {}", said.trim()))
        };
        let mut run = Run::start(self, file, true, LIST_TIME, stop)
            .map_err(|e| trouble(Kind::Packed, &e.to_string()))?;
        let mut text = Vec::new();
        let _ = (&mut run.out).take(LONGEST_LIST).read_to_end(&mut text);
        let long = text.len() as u64 == LONGEST_LIST;
        let (fine, said) = run.end(!long);
        if long {
            return Err(trouble(Kind::TooMuch, "a list without an end"));
        }
        let text = String::from_utf8_lossy(&text);
        let entries: Vec<Entry> = match self.speaks {
            Speaks::Tar => text.lines().filter_map(tar_line).collect(),
            Speaks::SevenZip => records(&text, " = ")
                .iter()
                .filter_map(seven_line)
                .collect(),
            Speaks::Unrar => records(&text, ": ").iter().filter_map(unrar_line).collect(),
        };
        // Names the system's code page has no letters for are passed over by
        // this tool, in its list and in what it gives: the rest still stands.
        let passed = said.contains("unreadable filename")
            && !said.lines().any(|l| {
                !l.trim().is_empty()
                    && !l.contains("unreadable")
                    && !l.contains("Error exit delayed")
            });
        if fine || passed {
            Ok((entries, passed))
        } else if stop.load(Ordering::Relaxed) {
            Err(trouble(Kind::NotCopied, "stopped"))
        } else {
            Err(trouble(fault(&said), &said))
        }
    }
}

/// How a packed file is read.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Way {
    /// Here: where each thing's record is, and how it is packed.
    Zip(Vec<(u64, u64, u16)>),
    Tool(Tool),
}

/// **A packed file and the list of what is in it.** Nothing is unpacked yet.
#[derive(Debug)]
pub struct Packed {
    path: PathBuf,
    entries: Vec<Entry>,
    way: Way,
    /// The unpacker could not read every name in it.
    passed: bool,
    /// The unpackers not asked yet: one may list a file and then not know how
    /// what is in it is packed.
    rest: Vec<Tool>,
}

/// What is taken out of a packed file, in the order it is tried.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Plan {
    /// The game's own files.
    Files(Vec<usize>),
    /// Files that may be disc images: which is one, the contents say.
    Images(Vec<usize>),
    /// Packed files in the packed file.
    Inner(Vec<usize>),
}

/// What a card says of a packed file nobody has opened yet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Holds {
    pub what: String,
    /// The room it takes while it is open, and what stays.
    pub room: u64,
    /// The archive in it is the Titanium Edition's, by the sum in the list.
    pub titanium: bool,
}

/// Whether a name is that of one part of several.
pub fn part(path: &Path) -> bool {
    parts(path).is_some()
}

/// The parts of one packed file, where this is one of several: the first, and
/// whether one is missing between those that are there.
fn parts(path: &Path) -> Option<(PathBuf, bool)> {
    let up = path.parent().unwrap_or(Path::new("."));
    let name = path.file_name()?.to_str()?;
    let lower = name.to_ascii_lowercase();
    let there = |n: &str| super::find::entry(up, n).filter(|p| p.is_file());
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    // `make(n)` is the part with that number, counted from `from`.
    let judge = |first: String, from: usize, make: &dyn Fn(usize) -> String| {
        let have: Vec<bool> = (from..from + 1000)
            .map(|n| there(&make(n)).is_some())
            .collect();
        let last = have.iter().rposition(|&h| h);
        let gap = last.is_some_and(|last| have[..last].iter().any(|h| !h));
        let first = there(&first);
        let missing = first.is_none() || gap;
        Some((first.unwrap_or_else(|| path.to_owned()), missing))
    };
    if let Some(stem) = lower.strip_suffix(".rar")
        && let Some((base, number)) = stem.rsplit_once(".part")
        && digits(number)
    {
        let (base, width) = (&name[..base.len()], number.len());
        let make = |n: usize| format!("{base}.part{n:0width$}.rar");
        return judge(make(1), 1, &make);
    }
    let (stem, ending) = lower.rsplit_once('.')?;
    let base = &name[..stem.len()];
    if ending.len() == 3 && digits(ending) && disc::ending(Path::new(stem), &["7z", "zip", "rar"]) {
        let make = |n: usize| format!("{base}.{n:03}");
        return judge(make(1), 1, &make);
    }
    for (whole, letter, from) in [("rar", 'r', 0), ("zip", 'z', 1)] {
        let make = |n: usize| format!("{base}.{letter}{n:02}");
        let one = ending
            .strip_prefix(letter)
            .is_some_and(|n| n.len() == 2 && digits(n));
        if one || ending == whole && there(&make(from)).is_some() {
            return judge(format!("{base}.{whole}"), from, &make);
        }
    }
    None
}

impl Packed {
    /// The list of `path`, with whichever unpacker of this computer reads it.
    pub fn open(path: &Path, stop: &Arc<AtomicBool>) -> Result<Self, Trouble> {
        Self::open_with(path, &tools(), stop)
    }

    fn open_with(path: &Path, tools: &[Tool], stop: &Arc<AtomicBool>) -> Result<Self, Trouble> {
        let mut path = path.to_owned();
        let split = parts(&path);
        if let Some((first, missing)) = &split {
            if *missing {
                return Err(Trouble::new(Kind::PartMissing, path.display().to_string()));
            }
            path.clone_from(first);
        }
        let (mut why, mut some) = (None, None);
        if split.is_none() {
            match zip(&path) {
                Ok(Some(packed)) => return packed.bounded(),
                Ok(None) => {}
                // An odd packing in it: a program may know that one.
                Err(trouble) if trouble.kind == Kind::Packed => why = Some(trouble),
                Err(trouble) => return Err(trouble),
            }
        }
        for (n, tool) in tools.iter().enumerate() {
            // This one reads each part as if it were the whole.
            if split.is_some() && tool.speaks == Speaks::Tar {
                continue;
            }
            match tool.list(&path, stop) {
                Ok((entries, passed)) => {
                    let packed = Self {
                        path: path.clone(),
                        entries,
                        way: Way::Tool(tool.clone()),
                        passed,
                        rest: tools[n + 1..].to_vec(),
                    };
                    if !passed {
                        return packed.bounded();
                    }
                    // Another one may read them all.
                    some.get_or_insert(packed);
                }
                // It took the parts there are, and they did not do: the last one
                // is what no name tells of.
                Err(Trouble {
                    kind: Kind::Packed | Kind::PackedDamaged,
                    detail,
                }) if split.is_some() => return Err(Trouble::new(Kind::PartMissing, detail)),
                Err(trouble) if trouble.kind == Kind::Packed => why = Some(trouble),
                Err(trouble) => return Err(trouble),
            }
        }
        if let Some(packed) = some {
            return packed.bounded();
        }
        let detail = why.map_or_else(|| "no program for it here".into(), |t| t.detail);
        let kind = if split.is_some() {
            Kind::Parts
        } else {
            Kind::Packed
        };
        Err(Trouble::new(kind, detail))
    }

    fn bounded(self) -> Result<Self, Trouble> {
        let held = self
            .entries
            .iter()
            .fold(0u64, |n, e| n.saturating_add(e.len));
        if self.entries.len() > MOST_ENTRIES || held > MOST_HELD {
            return Err(Trouble::new(
                Kind::TooMuch,
                format!("{} entries, {held} bytes", self.entries.len()),
            ));
        }
        Ok(self)
    }

    /// The folders in it, by the list alone.
    fn folders(&self) -> Folders {
        let mut folders = Folders::from([(Vec::new(), BTreeMap::new())]);
        for (index, entry) in self.entries.iter().enumerate() {
            if entry.path.len() > 12 {
                continue;
            }
            for depth in 0..entry.path.len() {
                let last = depth + 1 == entry.path.len();
                let node = Node {
                    len: if last { entry.len as usize } else { 0 },
                    dir: !last || entry.dir,
                    at: At::Packed(index),
                };
                if node.dir {
                    folders.entry(entry.path[..=depth].to_vec()).or_default();
                }
                folders
                    .entry(entry.path[..depth].to_vec())
                    .or_default()
                    .entry(entry.path[depth].clone())
                    .or_insert(node);
            }
        }
        folders
    }

    fn plans(&self, folders: &Folders, inner: bool) -> Vec<Plan> {
        let mut plans = Vec::new();
        let mut games: Vec<_> = folders
            .iter()
            .filter_map(|(path, files)| Some((path, files.get(ARCHIVE).filter(|f| !f.dir)?)))
            .collect();
        games.sort_by_key(|(path, f)| {
            let titanium = f.len as u64 == crate::machine::titanium::ARCHIVE_BYTES;
            (!titanium, path.len())
        });
        let mut files: Vec<usize> = games
            .iter()
            .take(3)
            .filter_map(|(path, _)| disc::selection(folders, path).ok())
            .flat_map(|files| files.into_values())
            .filter_map(|node| match node.at {
                At::Packed(index) => Some(index),
                _ => None,
            })
            .collect();
        files.sort_unstable();
        files.dedup();
        if !files.is_empty() {
            plans.push(Plan::Files(files));
        }
        let of = |test: &dyn Fn(&Path, u64) -> bool, most: usize| {
            self.entries
                .iter()
                .enumerate()
                .filter(|(_, e)| !e.dir && !e.path.is_empty() && e.len <= LONGEST_IMAGE)
                .filter(|(_, e)| test(Path::new(&e.name), e.len))
                .map(|(index, _)| index)
                .take(most)
                .collect::<Vec<_>>()
        };
        let packed = |name: &Path| disc::ending(name, &["zip", "7z", "rar"]);
        let images = of(
            &|name, len| {
                !packed(name)
                    && !disc::ending(name, &["cue", "ccd", "mds"])
                    && (disc::named(name) && len > 17 * 2048 || len >= super::find::SMALLEST)
            },
            100,
        );
        if !images.is_empty() {
            plans.push(Plan::Images(images));
        }
        let packed = of(&|name, _| packed(name), 3);
        if inner && !packed.is_empty() {
            plans.push(Plan::Inner(packed));
        }
        plans
    }

    /// **What the list alone tells**, for a copy found and not yet opened:
    /// `hinted` says whether a name speaks of the game.
    pub fn holds(&self, hinted: &dyn Fn(&Path) -> bool) -> Result<Option<Holds>, Trouble> {
        let folders = self.folders();
        let Some(plan) = self.plans(&folders, false).into_iter().next() else {
            return Ok(None);
        };
        let name = |i: usize| self.entries[i].name.clone();
        let (Plan::Files(all) | Plan::Images(all) | Plan::Inner(all)) = &plan;
        if all.iter().any(|&i| self.entries[i].locked) {
            return Err(Trouble::new(Kind::Locked, name(all[0])));
        }
        Ok(match plan {
            Plan::Files(files) => {
                let archive = files
                    .iter()
                    .find(|&&i| self.entries[i].name.eq_ignore_ascii_case(ARCHIVE));
                let sum = archive.and_then(|&i| self.entries[i].crc);
                if sum == Some(0xC309_D592) {
                    return Err(Trouble::new(
                        Kind::DosVersion,
                        self.path.display().to_string(),
                    ));
                }
                if !super::find::mercenaries(&folders) && !hinted(&self.path) {
                    return Ok(None);
                }
                Some(Holds {
                    what: "In this file: the game’s folder.".into(),
                    room: self.room(&files) + COPY,
                    titanium: sum == Some(0xE975_F27A),
                })
            }
            Plan::Images(images) => {
                let largest = images.iter().copied().max_by_key(|&i| self.entries[i].len);
                let speaks = hinted(&self.path)
                    || images
                        .iter()
                        .any(|&i| hinted(Path::new(&self.entries[i].name)));
                largest.filter(|_| speaks).map(|i| Holds {
                    what: format!(
                        "In this file: a disc image, {}.",
                        crate::pages::middle(&name(i), 50)
                    ),
                    room: self.entries[i].len + COPY,
                    titanium: false,
                })
            }
            Plan::Inner(_) => None,
        })
    }

    fn room(&self, files: &[usize]) -> u64 {
        files.iter().map(|&i| self.entries[i].len).sum()
    }

    /// Give each of `wanted` in turn to `take`, until it says that is enough.
    /// What is before and between them is read past; `tell` hears how far.
    fn give(
        &self,
        wanted: &[usize],
        stop: &Arc<AtomicBool>,
        tell: &dyn Fn(u64, u64),
        take: &mut dyn FnMut(usize, &mut dyn Read) -> Result<bool, Trouble>,
    ) -> Result<(), Trouble> {
        let stopped = || Trouble::new(Kind::NotCopied, "stopped");
        if let Some(&index) = wanted.iter().find(|&&i| self.entries[i].locked) {
            return Err(Trouble::new(Kind::Locked, self.entries[index].name.clone()));
        }
        let tool = match &self.way {
            Way::Zip(places) => {
                let total = self.room(wanted);
                let mut before = 0;
                for &index in wanted {
                    let far = |n: u64| tell(before + n, total);
                    let len = self.entries[index].len;
                    let mut data = unzip(&self.path, places[index], len)?;
                    let mut reader = Watched::new(&mut data, len, stop, &far);
                    let more = take(index, &mut reader);
                    if stop.load(Ordering::Relaxed) {
                        return Err(stopped());
                    }
                    if !more? {
                        return Ok(());
                    }
                    before += len;
                }
                return Ok(());
            }
            Way::Tool(tool) => tool,
        };
        let Some(&last) = wanted.last() else {
            return Ok(());
        };
        let total: u64 = self.entries[..=last].iter().map(|e| e.len).sum();
        let mut run = Run::start(tool, &self.path, false, OPEN_TIME, stop)
            .map_err(|e| Trouble::reading(&tool.program, &e))?;
        let (mut before, mut result) = (0, Ok(true));
        for (index, entry) in self.entries.iter().enumerate().take(last + 1) {
            let far = |n: u64| tell(before + n, total);
            let mut reader = Watched::new(&mut run.out, entry.len, stop, &far);
            if wanted.binary_search(&index).is_ok() {
                result = take(index, &mut reader);
            }
            // To the next one's beginning, whatever was made of this.
            if matches!(result, Ok(true)) {
                let past = io::copy(&mut reader, &mut io::sink());
                if past.is_err() || reader.left > 0 {
                    result = Err(Trouble::new(Kind::PackedDamaged, entry.name.clone()));
                }
            }
            if !matches!(result, Ok(true)) {
                break;
            }
            before += entry.len;
        }
        let wait = matches!(&result, Err(t) if t.kind == Kind::PackedDamaged);
        let (_, said) = run.end(wait);
        if stop.load(Ordering::Relaxed) {
            return Err(stopped());
        }
        match result {
            // It ended too early: its own words say why.
            Err(t) if t.kind == Kind::PackedDamaged => Err(Trouble::new(
                fault(&said),
                format!("{}: {}", t.detail, said.trim()),
            )),
            other => other.map(|_| ()),
        }
    }

    /// Write one thing to `file`, held to its length and its sum.
    fn write(&self, index: usize, from: &mut dyn Read, file: &Path) -> Result<(), Trouble> {
        let entry = &self.entries[index];
        let short = |n: u64| {
            let detail = format!("{}: {n} of {} bytes", entry.name, entry.len);
            Trouble::new(Kind::PackedDamaged, detail)
        };
        let mut out = File::create_new(file).map_err(|e| Trouble::writing(file, &e))?;
        let (mut sum, mut n, mut buffer) = (flate2::Crc::new(), 0, vec![0; 256 * 1024]);
        loop {
            match from.read(&mut buffer) {
                Ok(0) => break,
                Ok(got) => {
                    sum.update(&buffer[..got]);
                    n += got as u64;
                    out.write_all(&buffer[..got])
                        .map_err(|e| Trouble::writing(file, &e))?;
                }
                Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
                Err(_) => return Err(short(n)),
            }
        }
        if n != entry.len || entry.crc.is_some_and(|crc| crc != sum.sum()) {
            return Err(short(n));
        }
        Ok(())
    }

    /// **The game out of it, copied below `root`**: what is in it is written to
    /// a folder of its own there first, which is gone again at the end.
    pub fn bring(
        &self,
        root: &Path,
        stop: &Arc<AtomicBool>,
        tell: &dyn Fn(String),
    ) -> Result<PathBuf, Trouble> {
        let shown = self
            .path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        self.bring_from(root, stop, &shown, tell, true)
    }

    fn bring_from(
        &self,
        root: &Path,
        stop: &Arc<AtomicBool>,
        shown: &str,
        tell: &dyn Fn(String),
        inner: bool,
    ) -> Result<PathBuf, Trouble> {
        match self.bring_once(root, stop, shown, tell, inner) {
            Err(trouble) if trouble.kind == Kind::Packed && !self.rest.is_empty() => {
                match Self::open_with(&self.path, &self.rest, stop) {
                    Ok(other) => other.bring_from(root, stop, shown, tell, inner),
                    Err(_) => Err(trouble),
                }
            }
            done => done,
        }
    }

    fn bring_once(
        &self,
        root: &Path,
        stop: &Arc<AtomicBool>,
        shown: &str,
        tell: &dyn Fn(String),
        inner: bool,
    ) -> Result<PathBuf, Trouble> {
        let folders = self.folders();
        let work = Work::new(root)?;
        let mut why = None;
        for plan in self.plans(&folders, inner) {
            let done = match plan {
                Plan::Files(files) => {
                    let room = self.room(&files);
                    self.files(
                        &folders,
                        &files,
                        root,
                        &work,
                        stop,
                        &opening(shown, room, tell),
                    )
                }
                Plan::Images(images) => {
                    let room = images.iter().map(|&i| self.entries[i].len).max();
                    let tell = opening(shown, room.unwrap_or(0), tell);
                    self.images(&images, root, &work, stop, &tell)
                }
                Plan::Inner(packed) => self.inner(&packed, root, &work, stop, shown, tell),
            };
            match done {
                Ok(folder) => return Ok(folder),
                Err(trouble) if ends(trouble.kind) => return Err(trouble),
                Err(trouble) => {
                    // The first that is about a copy of the game.
                    if why
                        .as_ref()
                        .is_none_or(|w: &Trouble| w.kind == Kind::NotInHere)
                    {
                        why = Some(trouble);
                    }
                }
            }
        }
        if self.passed && why.as_ref().is_none_or(|w| w.kind == Kind::NotInHere) {
            return Err(Trouble::new(
                Kind::Packed,
                "not every name in it could be read",
            ));
        }
        Err(why.unwrap_or_else(|| {
            let kind = super::find::without(&folders);
            Trouble::new(kind, format!("{} entries", self.entries.len()))
        }))
    }

    fn files(
        &self,
        folders: &Folders,
        wanted: &[usize],
        root: &Path,
        work: &Work,
        stop: &Arc<AtomicBool>,
        tell: &dyn Fn(u64, u64),
    ) -> Result<PathBuf, Trouble> {
        disc::room(root, self.room(wanted) + COPY)?;
        self.give(wanted, stop, tell, &mut |index, from| {
            self.write(index, from, &work.file(index)).map(|()| true)
        })?;
        let mut tree = Taken(work);
        let game = disc::best(&mut tree, folders)?;
        let game = super::find::judged(game, folders, &tree)?;
        disc::copy(&mut tree, folders, &game, root, stop)
    }

    fn images(
        &self,
        wanted: &[usize],
        root: &Path,
        work: &Work,
        stop: &Arc<AtomicBool>,
        tell: &dyn Fn(u64, u64),
    ) -> Result<PathBuf, Trouble> {
        let (mut kept, mut why) = (None::<super::find::Find>, None::<Trouble>);
        self.give(wanted, stop, tell, &mut |index, from| {
            let mut head = Vec::new();
            let read = from.take(HEAD).read_to_end(&mut head);
            if read.is_err() {
                return Err(Trouble::new(
                    Kind::PackedDamaged,
                    self.entries[index].name.clone(),
                ));
            }
            // Music and everything else is read past, and never written.
            if !matches!(Image::open(Cursor::new(&head)), Ok(Some(_))) {
                let len = self.entries[index].len;
                if let disc::Looks::OtherImage = disc::looks(&head, &head, len, true) {
                    why.get_or_insert(Trouble::new(
                        Kind::OtherImage,
                        self.entries[index].name.clone(),
                    ));
                }
                return Ok(true);
            }
            disc::room(root, self.entries[index].len + COPY)?;
            let file = work.file(index);
            self.write(index, &mut Cursor::new(&head).chain(from), &file)?;
            let looked = super::find::look(&file, stop);
            if stop.load(Ordering::Relaxed) {
                return Ok(false);
            }
            match looked {
                Ok(find) if kept.as_ref().is_none_or(|k| find.edition < k.edition) => {
                    let best = find.edition == disc::Edition::Titanium;
                    if let Some(old) = kept.replace(find) {
                        let _ = fs::remove_file(old.path());
                    }
                    return Ok(!best);
                }
                Ok(_) => {}
                Err(trouble) => {
                    if why.as_ref().is_none_or(|w| w.kind == Kind::NotInHere) {
                        why = Some(trouble);
                    }
                }
            }
            let _ = fs::remove_file(&file);
            Ok(true)
        })?;
        match (kept, why) {
            (Some(find), _) => super::find::bring(&find, root, stop, &|_| ()),
            (None, Some(why)) => Err(why),
            (None, None) => Err(Trouble::new(Kind::NotInHere, "no disc image in it")),
        }
    }

    /// One packed file in another, and no deeper.
    fn inner(
        &self,
        wanted: &[usize],
        root: &Path,
        work: &Work,
        stop: &Arc<AtomicBool>,
        shown: &str,
        tell: &dyn Fn(String),
    ) -> Result<PathBuf, Trouble> {
        let (mut done, mut why) = (None, None);
        let far = opening(shown, self.room(wanted), tell);
        self.give(wanted, stop, &far, &mut |index, from| {
            disc::room(root, self.entries[index].len + COPY)?;
            let file = work.file(index);
            self.write(index, from, &file)?;
            match Self::open(&file, stop)
                .and_then(|p| p.bring_from(root, stop, &self.entries[index].name, tell, false))
            {
                Ok(folder) => done = Some(folder),
                Err(trouble) if ends(trouble.kind) => return Err(trouble),
                Err(trouble) => {
                    why.get_or_insert(trouble);
                }
            }
            let _ = fs::remove_file(&file);
            Ok(done.is_none())
        })?;
        done.ok_or_else(|| why.unwrap_or_else(|| Trouble::new(Kind::NotInHere, "")))
    }
}

/// A failure of the computer's or the player's own STOP: nothing else in the
/// file would do better.
fn ends(kind: Kind) -> bool {
    matches!(kind, Kind::NoRoom | Kind::NotCopied | Kind::Locked)
}

/// What the page says while `shown` is opened, once for each hundredth.
fn opening<'a>(shown: &str, room: u64, tell: &'a dyn Fn(String)) -> impl Fn(u64, u64) + 'a {
    let begin = format!(
        "Opening {}. This takes {} MB of room for a moment.",
        crate::pages::middle(shown, 44),
        room.div_ceil(1_000_000)
    );
    let last = std::cell::Cell::new(u64::MAX);
    move |n, total| {
        let percent = (n * 100).checked_div(total).unwrap_or(0).min(100);
        if last.replace(percent) != percent {
            tell(format!("{begin}  {percent} %"));
        }
    }
}

/// The next `left` bytes of a stream, with an ear for STOP.
struct Watched<'a, R: ?Sized> {
    from: &'a mut R,
    left: u64,
    len: u64,
    stop: &'a AtomicBool,
    far: &'a dyn Fn(u64),
}
impl<'a, R: Read + ?Sized> Watched<'a, R> {
    fn new(from: &'a mut R, len: u64, stop: &'a AtomicBool, far: &'a dyn Fn(u64)) -> Self {
        Self {
            from,
            left: len,
            len,
            stop,
            far,
        }
    }
}
impl<R: Read + ?Sized> Read for Watched<'_, R> {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        if self.stop.load(Ordering::Relaxed) {
            return Err(io::Error::other("stopped"));
        }
        let most = buffer
            .len()
            .min(usize::try_from(self.left).unwrap_or(usize::MAX));
        if most == 0 {
            return Ok(0);
        }
        let n = self.from.read(&mut buffer[..most])?;
        self.left -= n as u64;
        (self.far)(self.len - self.left);
        Ok(n)
    }
}

/// **The folder things are unpacked to**, gone with everything in it when it
/// is let go. One a launcher left behind when it was ended is cleared by the
/// next: a lock tells it from one in use.
struct Work {
    folder: PathBuf,
    lock: Option<File>,
}
const WORK: &str = "opening-";

impl Work {
    fn new(root: &Path) -> Result<Self, Trouble> {
        let fault = |e: io::Error| Trouble::writing(root, &e);
        fs::create_dir_all(root).map_err(fault)?;
        sweep(root);
        static COUNT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let folder = root.join(format!(
            "{WORK}{}-{}-{}",
            std::process::id(),
            crate::news::now(),
            COUNT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&folder).map_err(fault)?;
        let mut work = Self { folder, lock: None };
        let lock = crate::machine::exclusive(&work.folder.join("lock"));
        work.lock = Some(lock.map_err(|e| Trouble::new(Kind::NotCopied, e))?);
        Ok(work)
    }
    fn file(&self, index: usize) -> PathBuf {
        self.folder.join(index.to_string())
    }
}
impl Drop for Work {
    fn drop(&mut self) {
        self.lock = None;
        let _ = fs::remove_dir_all(&self.folder);
    }
}

/// Clear what launchers that were ended in the middle left below `root`.
pub fn sweep(root: &Path) {
    for row in fs::read_dir(root).into_iter().flatten().flatten() {
        let old = row.file_name().to_string_lossy().starts_with(WORK)
            && row.file_type().is_ok_and(|t| t.is_dir());
        // One without its lock yet is being made this very moment.
        let lock = row.path().join("lock");
        if old && lock.is_file() && crate::machine::exclusive(&lock).is_ok() {
            let _ = fs::remove_dir_all(row.path());
        }
    }
}

/// The things taken out, as the tree the list describes.
struct Taken<'a>(&'a Work);
impl Tree for Taken<'_> {
    fn root(&self) -> Node {
        Node {
            len: 0,
            dir: true,
            at: At::Packed(usize::MAX),
        }
    }
    fn list(&mut self, _: &Node) -> Result<disc::Listing, Trouble> {
        Err(Trouble::new(Kind::PackedDamaged, "listed already"))
    }
    fn read(&mut self, file: &Node) -> Result<Vec<u8>, Trouble> {
        let At::Packed(index) = file.at else {
            return Err(Trouble::new(Kind::PackedDamaged, "not of this file"));
        };
        let path = self.0.file(index);
        fs::read(&path).map_err(|e| Trouble::reading(&path, &e))
    }
}

/// The list of a ZIP, from the directory at its end. `None` for a file that is
/// no ZIP.
fn zip(path: &Path) -> Result<Option<Packed>, Trouble> {
    let fault = |e: io::Error| Trouble::reading(path, &e);
    let bad = |why: &str| Trouble::new(Kind::PackedDamaged, format!("{}: {why}", path.display()));
    let mut file = BufReader::new(File::open(path).map_err(fault)?);
    let mut magic = [0; 4];
    if file.read_exact(&mut magic).is_err()
        || !matches!(&magic, b"PK\x03\x04" | b"PK\x05\x06" | b"PK\x07\x08")
    {
        return Ok(None);
    }
    let len = file.seek(SeekFrom::End(0)).map_err(fault)?;
    let back = len.min(22 + 65_535 + 20);
    file.seek(SeekFrom::Start(len - back)).map_err(fault)?;
    let mut tail = Vec::new();
    file.read_to_end(&mut tail).map_err(fault)?;
    let end = tail
        .windows(4)
        .rposition(|w| w == b"PK\x05\x06")
        .filter(|at| at + 22 <= tail.len())
        .ok_or_else(|| bad("its end is missing"))?;
    let short = |b: &[u8], at: usize| u64::from(u16::from_le_bytes([b[at], b[at + 1]]));
    let word =
        |b: &[u8], at: usize| u64::from(u32::from_le_bytes(b[at..at + 4].try_into().unwrap()));
    let long = |b: &[u8], at: usize| u64::from_le_bytes(b[at..at + 8].try_into().unwrap());
    let row = &tail[end..];
    if short(row, 4) != 0 && short(row, 4) != 0xFFFF {
        return Err(Trouble::new(
            Kind::Parts,
            format!("{}: disc {}", path.display(), short(row, 4)),
        ));
    }
    let (mut count, mut size, mut start) = (short(row, 10), word(row, 12), word(row, 16));
    let mut directory_end = len - back + end as u64;
    if count == 0xFFFF || size == 0xFFFF_FFFF || start == 0xFFFF_FFFF {
        // The longer record of a large ZIP, found through its pointer.
        let at = end.checked_sub(20).ok_or_else(|| bad("a cut directory"))?;
        if tail[at..at + 4] == *b"PK\x06\x07" {
            directory_end = long(&tail, at + 8);
            let mut row = [0; 56];
            file.seek(SeekFrom::Start(directory_end)).map_err(fault)?;
            file.read_exact(&mut row)
                .map_err(|_| bad("a cut directory"))?;
            if row[..4] != *b"PK\x06\x06" {
                return Err(bad("no large directory"));
            }
            (count, size, start) = (long(&row, 32), long(&row, 40), long(&row, 48));
        }
    }
    if count > MOST_ENTRIES as u64 || size > LONGEST_LIST {
        return Err(Trouble::new(
            Kind::TooMuch,
            format!("{count} entries, {size} bytes of names"),
        ));
    }
    // Something may stand before the first record: a program, for one.
    let shift = directory_end
        .checked_sub(size)
        .and_then(|at| at.checked_sub(start))
        .ok_or_else(|| bad("a directory outside it"))?;
    file.seek(SeekFrom::Start(shift + start)).map_err(fault)?;
    let mut directory = vec![0; size as usize];
    file.read_exact(&mut directory)
        .map_err(|_| bad("a cut directory"))?;
    let (mut entries, mut places, mut rest) = (Vec::new(), Vec::new(), &directory[..]);
    for _ in 0..count {
        let cut = || bad("a cut directory");
        let row = rest
            .get(..46)
            .filter(|r| r.starts_with(b"PK\x01\x02"))
            .ok_or_else(cut)?;
        let (name, extra) = (short(row, 28) as usize, short(row, 30) as usize);
        let whole = 46 + name + extra + short(row, 32) as usize;
        let (flags, method, crc) = (short(row, 8), short(row, 10) as u16, word(row, 16) as u32);
        let (mut packed, mut len, mut at) = (word(row, 20), word(row, 24), word(row, 42));
        let unix = short(row, 4) >> 8 == 3 && word(row, 38) >> 28 == 0xA;
        let all = rest.get(..whole).ok_or_else(cut)?;
        let mut fields = &all[46 + name..46 + name + extra];
        while fields.len() >= 4 {
            let (id, n) = (short(fields, 0), short(fields, 2) as usize);
            let Some(field) = fields.get(4..4 + n) else {
                break;
            };
            if id == 1 {
                let mut numbers = field.chunks_exact(8).map(|c| long(c, 0));
                for value in [&mut len, &mut packed, &mut at] {
                    if *value == 0xFFFF_FFFF {
                        *value = numbers.next().ok_or_else(cut)?;
                    }
                }
            }
            fields = &fields[4 + n..];
        }
        let text = String::from_utf8_lossy(&all[46..46 + name]).into_owned();
        let dir = text.ends_with(['/', '\\']);
        let mut entry = Entry::new(&text, len, dir);
        entry.crc = Some(crc);
        entry.locked = flags & 1 != 0;
        if unix {
            entry.path.clear();
        }
        if !dir && !entry.locked && !matches!(method, 0 | 8) {
            return Err(Trouble::new(
                Kind::Packed,
                format!("{text}: packed by way {method}"),
            ));
        }
        entries.push(entry);
        places.push((at.saturating_add(shift), packed, method));
        rest = &rest[whole..];
    }
    Ok(Some(Packed {
        path: path.to_owned(),
        entries,
        way: Way::Zip(places),
        passed: false,
        rest: Vec::new(),
    }))
}

/// The contents of one thing in a ZIP.
fn unzip(
    path: &Path,
    (at, packed, method): (u64, u64, u16),
    len: u64,
) -> Result<Box<dyn Read>, Trouble> {
    let bad = || Trouble::new(Kind::PackedDamaged, format!("{}: at {at}", path.display()));
    let mut file = File::open(path).map_err(|e| Trouble::reading(path, &e))?;
    let mut row = [0; 30];
    file.seek(SeekFrom::Start(at)).map_err(|_| bad())?;
    file.read_exact(&mut row).map_err(|_| bad())?;
    if row[..4] != *b"PK\x03\x04" {
        return Err(bad());
    }
    let skip = u16::from_le_bytes([row[26], row[27]]);
    let more = u16::from_le_bytes([row[28], row[29]]);
    file.seek(SeekFrom::Current(i64::from(skip) + i64::from(more)))
        .map_err(|_| bad())?;
    let data = BufReader::with_capacity(256 * 1024, file).take(packed);
    Ok(match method {
        0 => Box::new(data.take(len)),
        _ => Box::new(flate2::bufread::DeflateDecoder::new(data).take(len)),
    })
}

#[cfg(test)]
#[path = "packed_tests.rs"]
mod tests;
