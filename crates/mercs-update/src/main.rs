//! Versioned desktop installs. Switch a small pointer, never overwrite a running image.
//! A package is an ordered stream split into individually verified release assets.
use ring::signature::{ED25519, UnparsedPublicKey};
use semver::Version;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeSet,
    env,
    fs::{self, File, OpenOptions},
    io::{self, Read, Write},
    path::{Path, PathBuf},
    process::{Child, Command, ExitCode, Stdio},
    sync::atomic::{AtomicBool, AtomicU8, Ordering::Relaxed},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
mod fetch;
mod own;
use own::Own;
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
fn require(ok: bool, msg: &str) -> Result<()> {
    if ok { Ok(()) } else { Err(msg.into()) }
}
/// How far a long operation has come, for a launcher that asks with
/// `--progress`. Each report is one line on standard output, apart from the
/// command's own answer. Without the flag nothing here prints.
#[derive(Default)]
struct Progress {
    on: bool,
    stage: &'static str,
    version: String,
    done: u64,
    total: u64,
    said: Option<Instant>,
    /// Someone reads the reports as they are, and not the launcher.
    words: Option<fetch::Words>,
}
/// What marks a progress line, so that a reader can tell it from the answer.
const PROGRESS: &str = "OPENMERCS-PROGRESS/1 ";
/// The least time between two reports of one stage. A report is repeated while
/// nothing arrives, so that a reader sees a stalled connection as one.
const REPORT_EVERY: Duration = Duration::from_millis(250);
impl Progress {
    /// Quiet for every command but those a launcher waits on.
    fn quiet() -> Self {
        Self::default()
    }
    fn begin(&mut self, stage: &'static str, version: &str, total: u64) {
        self.carry_on(stage, version, 0, total);
    }
    /// A stage that starts with some of it already done.
    fn carry_on(&mut self, stage: &'static str, version: &str, done: u64, total: u64) {
        self.stage = stage;
        version.clone_into(&mut self.version);
        (self.done, self.total) = (done, total);
        self.say(true);
    }
    fn reach(&mut self, done: u64) {
        self.done = done.min(self.total);
        self.say(self.done == self.total);
    }
    fn line(&self) -> String {
        let mut report = serde_json::json!({
            "stage": self.stage, "version": self.version,
            "done": self.done, "total": self.total,
        });
        if let Some(words) = &self.words {
            report["words"] = words.of(self).into();
        }
        format!("{PROGRESS}{report}")
    }
    fn say(&mut self, now: bool) {
        if !self.on || !now && self.said.is_some_and(|at| at.elapsed() < REPORT_EVERY) {
            return;
        }
        self.said = Some(Instant::now());
        if let Some(mut words) = self.words.take() {
            words.note(Instant::now(), self);
            let shown = words.show(self);
            self.words = Some(words);
            if shown {
                return;
            }
        }
        // The launcher may have closed. The work goes on without a reader.
        let _ = writeln!(io::stdout(), "{}", self.line());
    }
}
/// The exit code of a download that waits for the player: paused, or cancelled.
const HELD: u8 = 11;
/// What the launcher asked of a running download: 0 for nothing yet.
static ASKED: AtomicU8 = AtomicU8::new(0);
const PAUSE_IT: u8 = 1;
const CANCEL_IT: u8 = 2;
/// Whether whoever started the download stays with it: a setup does.
static ATTENDED: AtomicBool = AtomicBool::new(false);
/// Hear the launcher on standard input. Its end means only that the launcher
/// has closed, and the download goes on. A setup that has closed installs
/// nothing more: there its end is a pause.
fn listen() {
    std::thread::spawn(|| {
        for line in io::stdin().lines().map_while(io::Result::ok) {
            match line.trim_start_matches('\u{feff}').trim() {
                "pause" => ASKED.store(PAUSE_IT, Relaxed),
                "cancel" => ASKED.store(CANCEL_IT, Relaxed),
                _ => {}
            }
        }
        if ATTENDED.load(Relaxed) && ASKED.load(Relaxed) == 0 {
            ASKED.store(PAUSE_IT, Relaxed);
        }
    });
}
/// The player asked for the download to end here. Not a failure.
#[derive(Debug)]
struct Asked;
impl std::fmt::Display for Asked {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("ended by the player")
    }
}
impl std::error::Error for Asked {}
fn heed() -> Result<()> {
    if ASKED.load(Relaxed) == 0 {
        Ok(())
    } else {
        Err(Asked.into())
    }
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Manifest {
    schema: u32,
    channel: String,
    version: String,
    revision: String,
    build: String,
    target: String,
    minimum_launcher: String,
    rules: u16,
    protocol: u16,
    master: u16,
    sdk: u16,
    content: String,
    sequence: u64,
    key_id: String,
    rollback: String,
    files: Vec<Entry>,
    parts: Vec<Part>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Entry {
    path: String,
    size: u64,
    sha256: String,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Part {
    name: String,
    size: u64,
    sha256: String,
}
#[derive(Serialize, Deserialize, Clone, Default)]
#[serde(deny_unknown_fields)]
struct State {
    active: String,
    previous: Option<String>,
    high: u64,
    pending: bool,
}
fn target() -> Result<&'static str> {
    match (env::consts::OS, env::consts::ARCH) {
        ("windows", "x86_64") => Ok("windows-x64"),
        ("macos", "aarch64") => Ok("macos-arm64"),
        ("linux", "x86_64") => Ok("linux-x64"),
        _ => Err("unsupported target".into()),
    }
}
fn channel() -> &'static str {
    option_env!("OPENMERCS_CHANNEL").unwrap_or("local")
}

// Build-time only. An offline rehearsal never looks up the public feed.
fn repository() -> &'static str {
    option_env!("OPENMERCS_REPOSITORY").unwrap_or("Alopexus/OpenMercs")
}

const TRUSTED_KEYS: &str = match option_env!("OPENMERCS_UPDATE_KEYS") {
    Some(keys) => keys,
    None => "",
};
fn hash(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}
fn valid_hex(s: &str, len: usize) -> bool {
    s.len() == len
        && s.bytes()
            .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
}
fn safe_path(s: &str) -> bool {
    !s.is_empty()
        && s.len() < 240
        && s.chars()
            .all(|c| c.is_alphanumeric() || " ._-+(),@/'".contains(c))
        && s.split('/').all(|p| {
            let stem = p
                .split('.')
                .next()
                .unwrap_or("")
                .trim()
                .to_ascii_uppercase();
            !p.is_empty()
                && !p.ends_with([' ', '.'])
                && !matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL")
                && !(stem.len() == 4
                    && (stem.starts_with("COM") || stem.starts_with("LPT"))
                    && stem.as_bytes()[3].is_ascii_digit())
        })
}
fn clean(p: &Path) -> Result<()> {
    let m = fs::symlink_metadata(p)?;
    require(!m.is_symlink(), "link in install")?;
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        require(m.file_attributes() & 1024 == 0, "reparse point in install")?;
    }
    Ok(())
}
fn checked(root: &Path, s: &str) -> Result<PathBuf> {
    require(safe_path(s), "unsafe file name")?;
    let mut p = root.to_owned();
    for part in s.split('/') {
        p.push(part);
        clean(&p)?;
    }
    Ok(p)
}
fn verify_signature(data: &[u8], sig: &[u8], keys: &str) -> Result<Manifest> {
    require(
        data.len() <= 16 * 1024 * 1024 && sig.len() == 64,
        "manifest size",
    )?;
    for key in keys.split(',').filter(|s| valid_hex(s, 64)) {
        let bytes = (0..64)
            .step_by(2)
            .map(|i| u8::from_str_radix(&key[i..i + 2], 16))
            .collect::<std::result::Result<Vec<_>, _>>()?;
        if UnparsedPublicKey::new(&ED25519, &bytes)
            .verify(data, sig)
            .is_ok()
        {
            let m: Manifest = serde_json::from_slice(data)?;
            require(m.key_id == hash(&bytes)[..16], "key identity")?;
            return Ok(m);
        }
    }
    Err("untrusted release signature or no configured key".into())
}
fn manifest(dir: &Path) -> Result<Manifest> {
    described(
        &fs::read(checked(dir, "release.json")?)?,
        &fs::read(checked(dir, "release.sig")?)?,
    )
}
/// A release's list, its signature and everything it says checked.
fn described(data: &[u8], sig: &[u8]) -> Result<Manifest> {
    let m = verify_signature(data, sig, TRUSTED_KEYS)?;
    require(
        m.schema == 1
            && m.channel == channel()
            && m.target == target()?
            && m.rollback == "previous-healthy",
        "channel, format or platform mismatch",
    )?;
    require(
        valid_hex(&m.revision, 40)
            && m.build == m.revision[..10]
            && m.rules > 0
            && m.protocol > 0
            && m.master == 1
            && m.sdk == 1
            && valid_hex(&m.content, 64),
        "release identity",
    )?;
    require(
        Version::parse(&m.minimum_launcher)? <= Version::parse(env!("CARGO_PKG_VERSION"))?,
        "newer setup required",
    )?;
    let version = Version::parse(&m.version)?;
    require(
        version.build.is_empty()
            && (version.pre.is_empty()
                || version
                    .pre
                    .as_str()
                    .strip_prefix("rc.")
                    .is_some_and(|n| n.parse::<u32>().is_ok())),
        "bad release version",
    )?;
    let mut names = BTreeSet::new();
    let mut total = 0u64;
    for f in &m.files {
        require(
            safe_path(&f.path) && names.insert(f.path.to_lowercase()) && valid_hex(&f.sha256, 64),
            "unsafe, duplicate or invalid entry",
        )?;
        total = total.checked_add(f.size).ok_or("overflow")?;
    }
    for name in ["client", "server", "bot", "launcher", "update"] {
        require(
            names.contains(&format!("mercs-{name}{}", env::consts::EXE_SUFFIX)),
            "incomplete release",
        )?;
    }
    require(
        names.contains("version.txt") && total <= 64 << 30 && m.parts.len() <= 1024,
        "release bounds",
    )?;
    for (i, p) in m.parts.iter().enumerate() {
        require(
            p.name == format!("{}-{i:04}.pack", m.target)
                && p.size > 0
                && p.size < 2 << 30
                && valid_hex(&p.sha256, 64),
            "invalid part",
        )?;
        total = total.checked_sub(p.size).ok_or("unexpected bytes")?;
    }
    require(total == 0, "incomplete parts")?;
    Ok(m)
}
fn transfer(
    reader: &mut impl Read,
    writer: &mut impl Write,
    n: u64,
    expected: &str,
    whole: &mut Sha256,
) -> Result<()> {
    let mut left = n;
    let mut h = Sha256::new();
    let mut buf = [0u8; 65536];
    while left > 0 {
        let take = left.min(buf.len() as u64) as usize;
        reader.read_exact(&mut buf[..take])?;
        h.update(&buf[..take]);
        whole.update(&buf[..take]);
        writer.write_all(&buf[..take])?;
        left -= take as u64;
    }
    require(
        format!("{:x}", h.finalize()) == expected,
        "file digest mismatch",
    )
}
fn verify_file(dir: &Path, e: &Entry, whole: &mut Sha256) -> Result<()> {
    let mut f = File::open(checked(dir, &e.path)?)?;
    require(f.metadata()?.len() == e.size, "installed size changed")?;
    transfer(&mut f, &mut io::sink(), e.size, &e.sha256, whole)
}
fn verify(dir: &Path, m: &Manifest, progress: &mut Progress) -> Result<()> {
    let mut whole = Sha256::new();
    let mut done = 0;
    progress.begin("verify", &m.version, m.files.iter().map(|e| e.size).sum());
    for e in &m.files {
        verify_file(dir, e, &mut whole).map_err(|error| {
            format!(
                "Cannot verify {}. Run Repair from the original setup folder. ({error})",
                e.path
            )
        })?;
        done += e.size;
        progress.reach(done);
    }
    require(
        format!("{:x}", whole.finalize()) == m.content
            && fs::read_to_string(dir.join("version.txt"))? == m.version,
        "installed content identity",
    )
}
/// What a player reads when the system has no curl to fetch an update with.
const NO_CURL: &str = "updates are fetched with curl, which is not installed (the package is curl on Debian, Ubuntu, Fedora and Arch)";
/// Whether the program updates are fetched with is there. Windows carries its
/// own; elsewhere a system may have none.
fn fetcher(curl: &Path) -> Result<()> {
    require(cfg!(windows) || curl.is_file(), NO_CURL)
}
/// Why curl ended without the whole file.
#[derive(Debug)]
struct Stopped {
    code: Option<i32>,
    why: String,
    /// Of a pack, whose bytes so far are kept.
    pack: bool,
}
impl std::fmt::Display for Stopped {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if self.pack {
            write!(
                f,
                "The download stopped: {}. What has arrived is kept.",
                self.why
            )
        } else {
            write!(f, "download failed ({})", self.why)
        }
    }
}
impl std::error::Error for Stopped {}
/// Fetch one address into one file, telling how much of the file is there. An
/// error from `arrived` ends it.
fn curl(
    file: &Path,
    url: &str,
    max: u64,
    limits: &[&str],
    arrived: &mut dyn FnMut(u64) -> Result<()>,
) -> Result<std::result::Result<(), Stopped>> {
    let local = channel() == "local" && url.starts_with("http://127.0.0.1:");
    require(local || url.starts_with("https://"), "HTTPS required")?;
    let program = if cfg!(windows) {
        PathBuf::from(env::var_os("SystemRoot").ok_or("SystemRoot")?).join("System32/curl.exe")
    } else {
        PathBuf::from("/usr/bin/curl")
    };
    // A fresh Ubuntu desktop carries no curl. Say so, not "No such file".
    fetcher(&program)?;
    let mut cmd = Command::new(program);
    cmd.args(["-q", "--fail", "--silent", "--show-error"])
        .args(limits)
        .args(["--max-filesize", &max.to_string()])
        .args(["--proto", if local { "=http" } else { "=https" }]);
    if !local {
        cmd.args(["--location", "--max-redirs", "4", "--proto-redir", "=https"]);
    } else {
        cmd.args(["--noproxy", "*"]);
    }
    cmd.arg("--output")
        .arg(file)
        .arg("--url")
        .arg(url)
        .stderr(Stdio::piped());
    let mut child = tied(&mut cmd)?;
    let status = loop {
        if let Some(status) = child.try_wait()? {
            break status;
        }
        if let Err(asked) = arrived(length(file)) {
            let _ = child.kill();
            let _ = child.wait();
            return Err(asked);
        }
        std::thread::sleep(Duration::from_millis(100));
    };
    if status.success() {
        return Ok(Ok(()));
    }
    // One short line, so it cannot fill the pipe while curl runs.
    let mut why = String::new();
    if let Some(mut said) = child.stderr.take() {
        let _ = said.read_to_string(&mut why);
    }
    Ok(Err(Stopped {
        code: status.code(),
        why: spoken(&why),
        pack: false,
    }))
}
/// Start curl so that it ends when this program does, however that comes
/// about. Left alone it would go on writing the file the next start resumes.
/// macOS has no such tie; there the pack's digest finds what two wrote.
fn tied(cmd: &mut Command) -> Result<Child> {
    #[cfg(target_os = "linux")]
    {
        use std::os::unix::process::CommandExt;
        unsafe extern "C" {
            fn prctl(option: i32, ...) -> i32;
        }
        // SAFETY: one system call, PR_SET_PDEATHSIG with SIGKILL, in the child.
        unsafe {
            cmd.pre_exec(|| {
                prctl(1, 9usize);
                Ok(())
            });
        }
    }
    let child = cmd.spawn()?;
    #[cfg(windows)]
    {
        use std::os::windows::io::AsRawHandle;
        /// JOBOBJECT_EXTENDED_LIMIT_INFORMATION.
        #[repr(C)]
        #[derive(Default)]
        struct Limits {
            times: [i64; 2],
            flags: u32,
            set: [usize; 2],
            processes: u32,
            affinity: usize,
            classes: [u32; 2],
            io: [u64; 6],
            memory: [usize; 4],
        }
        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn CreateJobObjectW(security: *const u8, name: *const u16) -> isize;
            fn SetInformationJobObject(job: isize, class: i32, info: *const Limits, n: u32) -> i32;
            fn AssignProcessToJobObject(job: isize, process: isize) -> i32;
        }
        static JOB: std::sync::OnceLock<isize> = std::sync::OnceLock::new();
        // SAFETY: a private job whose only handle closes with this program,
        // told (class 9) to end its processes then. Should any call fail,
        // curl runs as it did without a job.
        unsafe {
            let job = *JOB.get_or_init(|| {
                let job = CreateJobObjectW(std::ptr::null(), std::ptr::null());
                let limits = Limits {
                    flags: 0x2000,
                    ..Limits::default()
                };
                SetInformationJobObject(job, 9, &raw const limits, size_of::<Limits>() as u32);
                job
            });
            AssignProcessToJobObject(job, child.as_raw_handle() as isize);
        }
    }
    Ok(child)
}
/// curl's message without its name and number: "curl: (28) Too slow" says
/// "Too slow".
fn spoken(message: &str) -> String {
    let m = message.trim().trim_start_matches("curl: ");
    m.strip_prefix('(')
        .and_then(|m| m.split_once(") "))
        .map_or(m, |(_, words)| words)
        .to_owned()
}
/// Nothing is there until the first bytes are.
fn length(file: &Path) -> u64 {
    fs::metadata(file).map_or(0, |m| m.len())
}
/// The release's description: small, so its time is bounded and it starts anew.
fn network(file: &Path, url: &str, max: u64) -> Result<()> {
    let limits = ["--connect-timeout", "5", "--max-time", "300"];
    // The launcher's word waits for the packs, where it can be kept.
    let mut heard = |_| {
        if ATTENDED.load(Relaxed) {
            heed()
        } else {
            Ok(())
        }
    };
    curl(file, url, max, &limits, &mut heard)??;
    require(length(file) <= max, "download failed or oversized")
}
/// A pack has no time limit. A slow connection is not a broken one: only 30
/// seconds with next to nothing arriving ends an attempt.
const PACK_LIMITS: [&str; 8] = [
    "--connect-timeout",
    "15",
    "--speed-limit",
    "1024",
    "--speed-time",
    "30",
    "--continue-at",
    "-",
];
/// Attempts in a row that bring next to nothing before the download gives up.
const TRIES: u32 = 5;
/// What an attempt, or several together, must bring to count as going on.
const HEADWAY: u64 = 64 << 10;
/// The first pause between them. Each one after is twice as long.
const PAUSE: Duration = Duration::from_secs(1);
/// curl's own codes: the server cannot resume, and the disk took no more.
const CANNOT_RESUME: i32 = 33;
const CANNOT_WRITE: i32 = 23;
fn whole(file: &Path, p: &Part) -> bool {
    length(file) == p.size
        && File::open(file).is_ok_and(|mut f| {
            transfer(
                &mut f,
                &mut io::sink(),
                p.size,
                &p.sha256,
                &mut Sha256::new(),
            )
            .is_ok()
        })
}
/// Bring one pack to its full length and digest, from wherever it stands.
fn fetch_pack(
    file: &Path,
    url: &str,
    p: &Part,
    arrived: &mut dyn FnMut(u64) -> Result<()>,
) -> Result<()> {
    let mut best = length(file);
    let mut tries = 0;
    let mut spoiled = false;
    loop {
        if length(file) >= p.size {
            if whole(file, p) {
                return Ok(());
            }
            // What was kept, or what came, is not this pack. Fetch it once more.
            remove_if_present(file)?;
            require(!spoiled, "a downloaded part does not match the release")?;
            (spoiled, best) = (true, 0);
        }
        let Err(stopped) = curl(file, url, p.size, &PACK_LIMITS, arrived)? else {
            require(length(file) >= p.size, "a downloaded part is short")?;
            continue;
        };
        if stopped.code == Some(CANNOT_RESUME) {
            remove_if_present(file)?;
        }
        if length(file) >= best + HEADWAY {
            (best, tries) = (length(file), 0);
        } else {
            tries += 1;
        }
        if tries == TRIES || stopped.code == Some(CANNOT_WRITE) {
            return Err(Stopped {
                pack: true,
                ..stopped
            }
            .into());
        }
        let resume = Instant::now() + PAUSE * 2u32.pow(tries.saturating_sub(1));
        while Instant::now() < resume {
            arrived(length(file))?;
            std::thread::sleep(Duration::from_millis(100));
        }
    }
}
/// Where the packs of an update wait until all of it is unpacked, so that a
/// download can be carried on after the launcher, or the computer, has closed.
///
/// It stands beside the installation, on the same disk, and not in it: a copy
/// installed by an earlier version keeps that version's uninstaller, which
/// would leave these files behind, and a setup refuses a folder that holds any.
struct Packs(PathBuf);
/// What the folder says of itself, so that a pause and a cancel outlast the
/// launcher. A download that only broke off stays "active": it goes on by
/// itself at the next check.
#[derive(Serialize, Deserialize)]
struct Kept {
    state: String,
    digest: String,
    version: String,
    done: u64,
    total: u64,
}
impl Kept {
    const FILE: &str = "download.json";
    fn read(root: &Path) -> Option<Self> {
        let file = Packs::home(root).ok()?.join(Self::FILE);
        clean(&file).ok()?;
        serde_json::from_slice(&fs::read(file).ok()?).ok()
    }
    fn held(root: &Path) -> Option<Self> {
        Self::read(root).filter(|k| matches!(&*k.state, "paused" | "stopped"))
    }
    fn write(&self, root: &Path) -> Result<()> {
        let home = Packs::home(root)?;
        fs::create_dir_all(&home)?;
        clean(&home)?;
        write_record(&home, Self::FILE, self)
    }
    /// Answer the launcher with it.
    fn report(&self, progress: &mut Progress) -> u8 {
        let stage = if self.state == "paused" {
            "paused"
        } else {
            "stopped"
        };
        progress.carry_on(stage, &self.version, self.done, self.total);
        HELD
    }
}
impl Packs {
    /// Throw the packs away and remember that the player did not want them.
    fn cancel(root: &Path, mut kept: Kept) -> Kept {
        Self::discard(root, None);
        kept.state = "stopped".into();
        kept.done = 0;
        // Without a place to say so, it is only cancelled for now.
        let _ = kept.write(root);
        kept
    }
    fn home(root: &Path) -> Result<PathBuf> {
        let name = root.file_name().and_then(|n| n.to_str()).ok_or("folder")?;
        Ok(root.with_file_name(format!(".{name}-download")))
    }
    /// The folder for one signed release. Packs of any other are thrown away.
    fn open(root: &Path, work: &Path, digest: &str) -> Result<Self> {
        let release = &digest[..16];
        let home = Self::home(root)?;
        Self::discard(root, Some(release));
        let made = fs::create_dir_all(home.join(release)).is_ok()
            && clean(&home).is_ok()
            && clean(&home.join(release)).is_ok();
        if made {
            return Ok(Self(home.join(release)));
        }
        // Beside it nothing can be written. The download then lasts as long
        // as this attempt does.
        let dir = work.join(".packs");
        fs::create_dir(&dir)?;
        Ok(Self(dir))
    }
    /// Take away what [`Self::open`] makes, and nothing else.
    fn discard(root: &Path, except: Option<&str>) {
        let Ok(home) = Self::home(root) else { return };
        if clean(&home).is_err() {
            return;
        }
        for release in fs::read_dir(&home).into_iter().flatten().flatten() {
            let name = release.file_name();
            // What a setup was unpacking when it, or the computer, ended.
            if except.is_none()
                && let Some(half) = name.to_str().filter(|n| owned_path(&home, n).is_ok())
            {
                let _ = fs::remove_dir_all(home.join(half));
            }
            let Some(name) = name.to_str().filter(|n| valid_hex(n, 16)) else {
                continue;
            };
            if Some(name) == except || clean(&release.path()).is_err() {
                continue;
            }
            for pack in fs::read_dir(release.path()).into_iter().flatten().flatten() {
                if pack.path().extension().is_some_and(|e| e == "pack") {
                    let _ = fs::remove_file(pack.path());
                }
            }
            let _ = fs::remove_dir(release.path());
        }
        if except.is_none() {
            let _ = fs::remove_file(home.join(Kept::FILE));
            let _ = fs::remove_file(home.join(fetch::LOCK));
        }
        let _ = fs::remove_dir(home);
    }
    fn path(&self, p: &Part) -> Result<PathBuf> {
        let file = self.0.join(&p.name);
        if fs::symlink_metadata(&file).is_ok() {
            clean(&file)?;
        }
        Ok(file)
    }
    /// Every pack, whole and checked. What an earlier attempt left is used.
    /// Those the player has already are copied, and only the rest is fetched.
    fn fill(
        &self,
        feed: &Feed,
        own: Option<&Own>,
        m: &Manifest,
        progress: &mut Progress,
    ) -> Result<()> {
        let copy = self.0.join("own.pack");
        remove_if_present(&copy)?;
        let mut here = Vec::new();
        for p in &m.parts {
            heed()?;
            let file = self.path(p)?;
            if length(&file) >= p.size && !whole(&file, p) {
                fs::remove_file(&file)?;
            }
            here.push(length(&file));
        }
        let total = m.parts.iter().map(|p| p.size).sum();
        if let Some(own) = own {
            progress.carry_on("copy", &m.version, here.iter().sum(), total);
            for (i, p) in m.parts.iter().enumerate() {
                let others = here.iter().sum::<u64>() - here[i];
                if here[i] < p.size
                    && own.copy(p, &copy, &mut |n| {
                        progress.reach(others + n);
                        heed()
                    })?
                {
                    fs::rename(&copy, self.path(p)?)?;
                    here[i] = p.size;
                }
            }
        }
        progress.carry_on("download", &m.version, here.iter().sum(), total);
        for (i, p) in m.parts.iter().enumerate() {
            if here[i] < p.size {
                let others = here.iter().sum::<u64>() - here[i];
                fetch_pack(&self.path(p)?, feed.address(&p.name)?, p, &mut |n| {
                    progress.reach(others + n);
                    heed()
                })?;
                here[i] = p.size;
                progress.reach(others + p.size);
            }
        }
        Ok(())
    }
}
enum Feed {
    Folder(Own),
    Assets(serde_json::Value),
}
impl Feed {
    fn discover(dir: &Path) -> Result<Self> {
        let endpoint = if channel() == "local" {
            let url =
                env::var("OPENMERCS_FIXTURE").map_err(|_| "offline, no local release fixture")?;
            require(
                url.strip_prefix("http://127.0.0.1:")
                    .is_some_and(|p| p.parse::<u16>().is_ok()),
                "fixture must use loopback",
            )?;
            format!("{url}/repos/local/openmercs/releases/latest")
        } else {
            let repo = repository();
            require(
                repo.split('/').count() == 2
                    && repo.split('/').all(|s| {
                        !s.is_empty()
                            && s.bytes()
                                .all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b))
                    }),
                "repository",
            )?;
            match channel() {
                "stable" => format!("https://api.github.com/repos/{repo}/releases/latest"),
                "preview" => format!("https://api.github.com/repos/{repo}/releases?per_page=30"),
                _ => return Err("unconfigured channel".into()),
            }
        };
        let path = dir.join("discovery.json");
        network(&path, &endpoint, 2 << 20)?;
        let json: serde_json::Value = serde_json::from_slice(&fs::read(path)?)?;
        Self::select(json, channel())
    }
    fn select(json: serde_json::Value, stream: &str) -> Result<Self> {
        let json = if stream == "preview" {
            json.as_array()
                .ok_or("expected releases")?
                .iter()
                .filter(|r| r["draft"] == false && r["prerelease"] == true)
                .filter_map(|r| {
                    let v = Version::parse(r["tag_name"].as_str()?.strip_prefix('v')?).ok()?;
                    v.pre.as_str().starts_with("rc.").then_some((v, r))
                })
                .max_by(|a, b| a.0.cmp(&b.0))
                .map(|(_, r)| r.clone())
                .ok_or("no published candidate")?
        } else {
            json
        };
        if stream == "stable" {
            require(json["prerelease"] == false, "prerelease on stable feed")?;
        }
        require(
            json["draft"] == false && json["assets"].is_array(),
            "release is unavailable",
        )?;
        Ok(Self::Assets(json))
    }
    fn address(&self, name: &str) -> Result<&str> {
        let Self::Assets(j) = self else {
            return Err("a folder has no address".into());
        };
        let mut found = j["assets"]
            .as_array()
            .ok_or("assets")?
            .iter()
            .filter(|a| a["name"] == name);
        let url = found
            .next()
            .and_then(|a| a["browser_download_url"].as_str())
            .ok_or("missing release asset")?;
        require(found.next().is_none(), "duplicate asset")?;
        if channel() == "local" {
            require(
                url.starts_with(&(env::var("OPENMERCS_FIXTURE")? + "/")),
                "fixture escaped loopback",
            )?;
        }
        Ok(url)
    }
    fn get(&self, name: &str, to: &Path, max: u64) -> Result<()> {
        require(safe_path(name) && !name.contains('/'), "bad asset")?;
        network(to, self.address(name)?, max)
    }
    fn fetch(&self, dir: &Path) -> Result<Manifest> {
        if let Self::Folder(own) = self {
            own.list(dir)?;
        } else {
            self.get(
                &format!("{}.json", target()?),
                &dir.join("release.json"),
                16 << 20,
            )?;
            self.get(&format!("{}.sig", target()?), &dir.join("release.sig"), 64)?;
        }
        let m = manifest(dir)?;
        if let Self::Assets(json) = self {
            require(
                json["tag_name"] == format!("v{}", m.version),
                "release tag mismatch",
            )?;
        }
        Ok(m)
    }
}
/// Unpack a release into `dir`, one pack at a time, each gone before the next
/// unless `keep` holds them back.
/// The packs come from `packs`, already checked, or are copied from a folder.
fn expand(
    feed: &Feed,
    packs: Option<&Packs>,
    keep: bool,
    dir: &Path,
    m: &Manifest,
    progress: &mut Progress,
) -> Result<()> {
    let mut index = 0;
    let mut offset = 0;
    let mut whole_release = Sha256::new();
    let mut input = None;
    let mut unpacked = 0;
    progress.begin("unpack", &m.version, m.files.iter().map(|e| e.size).sum());
    for (i, p) in m.parts.iter().enumerate() {
        let file = if let Some(packs) = packs {
            packs.path(p)?
        } else {
            let copy = dir.join(format!(".part-{i}"));
            let Feed::Folder(own) = feed else {
                return Err("a download has its packs".into());
            };
            if !own.copy(p, &copy, &mut |_| Ok(()))? {
                return Err(format!("{} is missing, or is not whole", p.name).into());
            }
            copy
        };
        let mut src = File::open(&file)?;
        let mut left = p.size;
        while index < m.files.len() && (left > 0 || m.files[index].size == 0) {
            let e = &m.files[index];
            let path = dir.join(&e.path);
            if input.is_none() {
                fs::create_dir_all(path.parent().ok_or("bad path")?)?;
                input = Some(File::create_new(&path)?);
            }
            let n = (e.size - offset).min(left);
            require(
                io::copy(
                    &mut Read::by_ref(&mut src).take(n),
                    input.as_mut().ok_or("output")?,
                )? == n,
                "short part",
            )?;
            offset += n;
            left -= n;
            unpacked += n;
            progress.reach(unpacked);
            if offset == e.size {
                input.take().ok_or("output")?.sync_all()?;
                let mut f = File::open(&path)?;
                transfer(
                    &mut f,
                    &mut io::sink(),
                    e.size,
                    &e.sha256,
                    &mut whole_release,
                )?;
                #[cfg(unix)]
                if e.path.starts_with("mercs-") && !e.path.contains('/') {
                    use std::os::unix::fs::PermissionsExt;
                    fs::set_permissions(path, fs::Permissions::from_mode(0o755))?;
                }
                index += 1;
                offset = 0;
            }
        }
        drop(src);
        if !keep {
            fs::remove_file(file)?;
        }
    }
    require(
        index == m.files.len()
            && format!("{:x}", whole_release.finalize()) == m.content
            && fs::read_to_string(dir.join("version.txt"))? == m.version,
        "assembled content mismatch",
    )
}
fn unique() -> Result<String> {
    Ok(format!(
        "slot-{}-{}",
        std::process::id(),
        SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos()
    ))
}
fn save(root: &Path, state: &State) -> Result<()> {
    let tmp = root.join(unique()?);
    let mut f = File::create_new(&tmp)?;
    f.write_all(&serde_json::to_vec(state)?)?;
    f.sync_all()?;
    drop(f);
    fs::rename(tmp, root.join("current.json"))?;
    Ok(())
}
fn slot(root: &Path, name: &str) -> Result<PathBuf> {
    let dir = owned_path(root, name)?;
    require(dir.is_dir(), "missing installation slot")?;
    Ok(dir)
}
fn newer(new: &Manifest, old: &Manifest, high: u64) -> Result<bool> {
    if new.sequence == old.sequence && new.content == old.content && new.revision == old.revision {
        return Ok(false);
    }
    require(
        new.sequence > high && Version::parse(&new.version)? > Version::parse(&old.version)?,
        "replayed or downgraded release",
    )?;
    Ok(true)
}
fn program(dir: &Path, name: &str) -> PathBuf {
    dir.join(format!("mercs-{name}{}", env::consts::EXE_SUFFIX))
}
// The live state is a tiny replaceable pointer. Retain the four-field format
// so an rc.0 bootstrap can still start or roll back a later installation.
#[derive(Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Journal {
    #[serde(default)]
    owned: BTreeSet<String>,
    staged: Option<(String, String, String)>, // base, slot, signed manifest hash
    attempted: Option<String>,
    repair_source: Option<PathBuf>,
    #[serde(default)]
    removing: bool,
}
const JOURNAL: &str = "install-inventory.json";
const REMOVED: &str = ".openmercs-removed";
const MARK: &[u8] = b"OpenMercs review 1";
fn write_record(root: &Path, name: &str, data: &impl Serialize) -> Result<()> {
    let tmp = root.join(unique()?);
    let mut f = File::create_new(&tmp)?;
    f.write_all(&serde_json::to_vec(data)?)?;
    f.sync_all()?;
    drop(f);
    fs::rename(tmp, root.join(name))?;
    Ok(())
}
fn read_record<T: serde::de::DeserializeOwned>(root: &Path, name: &str) -> Result<T> {
    Ok(serde_json::from_slice(&fs::read(checked(root, name)?)?)?)
}
fn lease(dir: &Path, name: &str, writer: bool) -> Result<File> {
    let path = dir.join(name);
    let mut options = OpenOptions::new();
    options.write(true);
    if writer {
        options.create_new(true);
    } else {
        if path.try_exists()? {
            clean(&path)?;
        }
        options.create(true).truncate(false);
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        options.share_mode(0);
        // Only a brand-new file created by this process is ever
        // delete-on-close. A pre-existing lock or symlink fails closed.
        if writer {
            options.custom_flags(0x04000000).access_mode(0x40010000);
        }
    }
    let file = options.open(&path).map_err(|e| {
        format!("Close the game, launcher and server before retrying ({name}: {e})")
    })?;
    #[cfg(unix)]
    {
        use std::os::fd::AsRawFd;
        unsafe extern "C" {
            fn flock(fd: i32, operation: i32) -> i32;
        }
        // SAFETY: valid descriptor and non-blocking exclusive advisory lock.
        require(
            unsafe { flock(file.as_raw_fd(), 6) } == 0,
            "installation is busy",
        )?;
    }
    Ok(file)
}
fn exclusive(dir: &Path, launcher: bool) -> Result<Vec<File>> {
    let mut held = vec![
        lease(dir, "game.lock", false)?,
        lease(dir, "host.lock", false)?,
    ];
    if launcher {
        held.push(lease(dir, "launcher.lock", false)?);
    }
    Ok(held)
}
fn remove_if_present(p: &Path) -> Result<()> {
    match fs::remove_file(p) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        other => Ok(other?),
    }
}
fn manifest_id(dir: &Path) -> Result<String> {
    Ok(hash(&fs::read(checked(dir, "release.json")?)?))
}
fn owned_path(root: &Path, name: &str) -> Result<PathBuf> {
    let mut segments = name.split('-');
    require(
        segments.next() == Some("slot")
            && segments
                .next()
                .and_then(|n| n.parse::<u32>().ok())
                .is_some()
            && segments
                .next()
                .and_then(|n| n.parse::<u128>().ok())
                .is_some()
            && segments.next().is_none(),
        "invalid slot name",
    )?;
    let dir = root.join(name);
    if dir.try_exists()? {
        clean(&dir)?;
    }
    Ok(dir)
}
// Only a verified release manifest authorizes removal. Unlisted or changed
// player files are left alone, including on a retry after interruption.
fn retire(root: &Path, name: &str) -> Result<()> {
    let dir = owned_path(root, name)?;
    if !dir.try_exists()? {
        return Ok(());
    }
    let held = exclusive(&dir, true)?;
    if dir.join("release.json").is_file() && dir.join("release.sig").is_file() {
        let m = manifest(&dir)?;
        let mut parents = BTreeSet::new();
        for file in &m.files {
            let path = dir.join(&file.path);
            if path.try_exists()? {
                let path = checked(&dir, &file.path)?;
                let mut f = File::open(&path)?;
                if f.metadata()?.len() == file.size
                    && transfer(
                        &mut f,
                        &mut io::sink(),
                        file.size,
                        &file.sha256,
                        &mut Sha256::new(),
                    )
                    .is_ok()
                {
                    drop(f);
                    fs::remove_file(path)?;
                } else {
                    println!("Preserved modified file {}", file.path);
                }
            }
            let mut parent = path.parent();
            while let Some(p) = parent.filter(|p| *p != dir) {
                parents.insert(p.to_path_buf());
                parent = p.parent();
            }
        }
        for parent in parents.iter().rev() {
            if parent.try_exists()? {
                let rel = parent
                    .strip_prefix(&dir)?
                    .to_str()
                    .ok_or("invalid folder")?
                    .replace('\\', "/");
                let _ = fs::remove_dir(checked(&dir, &rel)?);
            }
        }
        fs::remove_file(dir.join("release.json"))?;
    }
    remove_if_present(&dir.join("release.sig"))?;
    remove_if_present(&dir.join("discovery.json"))?;
    drop(held);
    for lock in ["game.lock", "host.lock", "launcher.lock"] {
        let p = dir.join(lock);
        if p.metadata().is_ok_and(|m| m.len() == 0) {
            remove_if_present(&p)?;
        }
    }
    let _ = fs::remove_dir(dir);
    Ok(())
}
/// The versions that are kept: the one in use, the one before it for a way
/// back, and one that waits to be installed. The others may go.
fn stale(state: &State, journal: &Journal) -> Vec<String> {
    let waiting = journal.staged.as_ref().map(|(_, name, _)| name);
    let kept = [Some(&state.active), state.previous.as_ref(), waiting];
    let other = |name: &&String| !kept.contains(&Some(*name));
    journal.owned.iter().filter(other).cloned().collect()
}
struct Pending(PathBuf, bool);
impl Pending {
    fn create(root: &Path) -> Result<Self> {
        let p = root.join(unique()?);
        fs::create_dir(&p)?;
        Ok(Self(p, true))
    }
}
impl Drop for Pending {
    fn drop(&mut self) {
        // This unique, never-published staging directory was created by us.
        if self.1 && clean(&self.0).is_ok() {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
}
/// The full path of a folder to install into. Its parent has to exist.
fn place(dest: &Path) -> Result<PathBuf> {
    let parent = dest
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."))
        .canonicalize()?;
    Ok(parent.join(
        dest.file_name()
            .ok_or("choose a new installation directory")?,
    ))
}
fn install(source: PathBuf, dest: PathBuf) -> Result<u8> {
    let root = place(&dest)?;
    let work = Pending::create(root.parent().ok_or("folder")?)?;
    let feed = Feed::Folder(Own::scan(&source)?);
    let dir = Pending::create(&work.0)?;
    let m = feed.fetch(&dir.0)?;
    expand(&feed, None, false, &dir.0, &m, &mut Progress::quiet())?;
    let Feed::Folder(source) = feed else {
        return Err("a folder was asked for".into());
    };
    settle(&root, work, dir, &m, Some(source.root))?;
    fetch::done_with(&root);
    println!("Installed {} to {}", m.version, root.display());
    Ok(0)
}
/// Whether a folder that exists may be installed into: removal left it.
fn vacant(root: &Path) -> Result<()> {
    clean(root)?;
    require(
        fs::read(checked(root, REMOVED)?)? == MARK && !root.join("current.json").exists(),
        "choose a new destination",
    )
}
/// Rename a folder that was just written. A security program may still be
/// reading it, and Windows refuses the rename for as long as it does.
fn rename_soon(from: &Path, to: &Path) -> Result<()> {
    let give_up = Instant::now() + Duration::from_secs(20);
    loop {
        match fs::rename(from, to) {
            Err(e)
                if cfg!(windows)
                    && matches!(e.raw_os_error(), Some(5 | 32))
                    && Instant::now() < give_up =>
            {
                std::thread::sleep(Duration::from_millis(250));
            }
            other => return Ok(other?),
        }
    }
}
/// Make the verified, unpacked `dir` the installation in `root`. Until the
/// last rename there is none.
fn settle(
    root: &Path,
    mut work: Pending,
    mut dir: Pending,
    m: &Manifest,
    repair_source: Option<PathBuf>,
) -> Result<()> {
    let name = dir
        .0
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or("slot")?
        .to_owned();
    let journal = Journal {
        owned: BTreeSet::from([name.clone()]),
        repair_source,
        ..Journal::default()
    };
    let state = State {
        active: name.clone(),
        high: m.sequence,
        ..State::default()
    };
    if root.try_exists()? {
        vacant(root)?;
        let _writer = lease(root, "writer.lock", true)?;
        #[cfg(not(windows))]
        let _cleanup = Cleanup(root.join("writer.lock"));
        let helper = program(root, "update");
        if helper.try_exists()? {
            clean(&helper)?;
            require(
                fs::read(&helper)? == fs::read(program(&dir.0, "update"))?,
                "old setup differs; choose a new folder",
            )?;
        } else {
            fs::copy(program(&dir.0, "update"), helper)?;
        }
        rename_soon(&dir.0, &root.join(&name))?;
        dir.1 = false;
        write_record(root, JOURNAL, &journal)?;
        save(root, &state)?;
        remove_if_present(&root.join(REMOVED))?;
    } else {
        fs::copy(program(&dir.0, "update"), program(&work.0, "update"))?;
        write_record(&work.0, JOURNAL, &journal)?;
        save(&work.0, &state)?;
        rename_soon(&work.0, root)?;
        dir.1 = false;
        work.1 = false;
    }
    Ok(())
}
fn restore(root: &Path, state: &mut State) -> Result<()> {
    let prev = state.previous.take().ok_or("no previous installation")?;
    let dir = slot(root, &prev)?;
    verify(&dir, &manifest(&dir)?, &mut Progress::quiet())?;
    state.active = prev;
    state.pending = false;
    save(root, state)?;
    println!("Restored previous installation");
    Ok(())
}
fn run() -> Result<u8> {
    let mut args = env::args_os().skip(1);
    let action=args.next().ok_or("install SOURCE DEST | latest | survey FOLDER | fetch DEST [--from FOLDER] | forget DEST | vouch ROOT | start | check | apply HASH | repair [SOURCE] | verify | rollback | health | tidy | remove | held | cancel")?;
    let op = action.to_str().ok_or("command")?;
    if op == "--release-info" {
        // Only public key IDs are reported, never keys or credentials.
        let key_ids: Vec<_> = TRUSTED_KEYS
            .split(',')
            .filter(|s| valid_hex(s, 64))
            .map(|s| {
                let bytes: Vec<_> = (0..64)
                    .step_by(2)
                    .map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap())
                    .collect();
                hash(&bytes)[..16].to_owned()
            })
            .collect();
        let feed = (channel() != "local").then(repository);
        println!(
            "{}",
            serde_json::json!({
                "build": option_env!("MERCS_BUILD_ID").unwrap_or("nogit"),
                "version": env!("CARGO_PKG_VERSION"),
                "channel": channel(), "repository": feed, "key_ids":key_ids,
            })
        );
        return Ok(0);
    }
    if op == "--build-id" {
        println!(
            "mercs-update build {}",
            option_env!("MERCS_BUILD_ID").unwrap_or("nogit")
        );
        return Ok(0);
    }
    // Only the commands a launcher waits on report. `start` hands every
    // argument after it to the launcher.
    let mut progress = Progress::quiet();
    let mut args = args.collect::<Vec<_>>();
    // A check made by itself, at start-up, leaves a held download held.
    let mut by_itself = false;
    if matches!(
        op,
        "check" | "apply" | "verify" | "repair" | "held" | "cancel" | "fetch" | "latest" | "survey"
    ) {
        let (mut attended, mut words) = (false, None);
        args.retain(|a| {
            progress.on |= a == "--progress" || a == "--words";
            by_itself |= a == "--unless-held";
            attended |= a == "--attended";
            if a == "--words" || a == "--attended" {
                words = Some(fetch::Words::new(a == "--words"));
            }
            !["--progress", "--words", "--unless-held", "--attended"]
                .iter()
                .any(|own| a == own)
        });
        progress.words = words;
        ATTENDED.store(attended, Relaxed);
        if attended || progress.on && op == "check" {
            listen();
        }
    }
    let mut args = args.into_iter();
    if matches!(op, "latest" | "survey" | "fetch" | "forget" | "vouch") {
        return fetch::run(op, &args.collect::<Vec<_>>(), &mut progress);
    }
    if op == "install" {
        return install(
            args.next().ok_or("missing source")?.into(),
            args.next().ok_or("missing destination")?.into(),
        );
    }
    let exe = env::current_exe()?;
    let home = exe.parent().ok_or("missing folder")?;
    let root = if home.join("current.json").is_file() {
        home
    } else {
        home.parent().ok_or("installation")?
    };
    clean(root)?;
    let initial: State = read_record(root, "current.json")?;
    let location = owned_path(root, &initial.active)?;
    require(
        (home == root || home == location) && program(root, "update").is_file(),
        "run from the active installation",
    )?;
    let writer = lease(root, "writer.lock", true)?;
    #[cfg(not(windows))]
    let cleanup = Cleanup(root.join("writer.lock"));
    let mut state: State = read_record(root, "current.json")?;
    require(
        state.active == initial.active,
        "active installation changed",
    )?;
    let mut journal: Journal = if root.join(JOURNAL).try_exists()? {
        read_record(root, JOURNAL)?
    } else {
        Journal::default()
    };
    journal.owned.insert(state.active.clone());
    journal.owned.extend(state.previous.iter().cloned());
    if op == "remove" {
        require(home == root, "run remove from the installed bootstrap")?;
        // Preflight all leases before the first removal. Record the plan
        // first so an interrupted operation can be repeated idempotently.
        for name in &journal.owned {
            let p = owned_path(root, name)?;
            if p.try_exists()? {
                drop(exclusive(&p, true)?);
            }
        }
        journal.removing = true;
        write_record(root, JOURNAL, &journal)?;
        for name in &journal.owned {
            retire(root, name)?;
        }
        let marker = root.join(REMOVED);
        if !marker.try_exists()? {
            File::create_new(&marker)?.write_all(MARK)?;
        }
        require(fs::read(checked(root, REMOVED)?)? == MARK, "unknown marker")?;
        remove_if_present(&root.join(JOURNAL))?;
        fs::remove_file(root.join("current.json"))?;
        Packs::discard(root, None);
        println!("Removed verified program files. User changes, setup and bootstrap retained.");
        return Ok(0);
    }
    require(
        !journal.removing,
        "repeat remove to finish interrupted removal",
    )?;
    let mut active = slot(root, &state.active)?;
    let _leases = if matches!(op, "apply" | "repair" | "rollback") {
        exclusive(&active, false)?
    } else {
        vec![]
    };
    if op == "rollback" {
        restore(root, &mut state)?;
        return Ok(0);
    }
    if op == "start" {
        if state.pending
            && state.previous.is_some()
            && (journal.attempted.as_ref() == Some(&state.active)
                || manifest(&active)
                    .and_then(|m| verify(&active, &m, &mut Progress::quiet()))
                    .is_err())
        {
            let _owned = exclusive(&active, true)?;
            restore(root, &mut state)?;
            active = slot(root, &state.active)?;
        }
        verify(&active, &manifest(&active)?, &mut Progress::quiet())?;
        if state.pending {
            journal.attempted = Some(state.active.clone());
            write_record(root, JOURNAL, &journal)?;
        }
        drop(writer);
        #[cfg(not(windows))]
        drop(cleanup);
        let status = Command::new(program(&active, "launcher"))
            .args(args)
            .current_dir(active)
            .status()?;
        return Ok(if status.success() { 0 } else { 1 });
    }
    let current = manifest(&active)?;
    if op == "verify" {
        verify(&active, &current, &mut progress)?;
        println!("Verified {}", current.version);
        return Ok(0);
    }
    if op == "health" {
        require(home == active, "health must come from active installation")?;
        if state.pending {
            verify(&active, &current, &mut Progress::quiet())?;
            state.pending = false;
            save(root, &state)?;
        }
        return Ok(0);
    }
    // Once a version has proved healthy, those before the last one go. The
    // launcher asks at each start, so what is held now goes the next time.
    if op == "tidy" {
        if state.pending {
            return Ok(0);
        }
        let known = journal.owned.len();
        journal
            .owned
            .retain(|name| *name == state.active || root.join(name).exists());
        if journal.owned.len() != known {
            write_record(root, JOURNAL, &journal)?;
        }
        let stale = stale(&state, &journal);
        // Nothing comes back to a stale version, so the installation is not
        // held while its files are read and deleted: it may start again.
        drop(writer);
        #[cfg(not(windows))]
        drop(cleanup);
        for name in &stale {
            if let Err(e) = retire(root, name) {
                println!("Kept {name} for now: {e}");
            }
        }
        return Ok(0);
    }
    if op == "apply" {
        let approved = args.next().ok_or("missing approved manifest digest")?;
        let (base, name, digest) = journal.staged.take().ok_or("no verified update")?;
        require(
            base == state.active && approved == digest.as_str() && !state.pending,
            "approval expired; check again",
        )?;
        let dir = slot(root, &name)?;
        require(manifest_id(&dir)? == digest, "approved release changed")?;
        let m = manifest(&dir)?;
        require(newer(&m, &current, state.high)?, "update is stale")?;
        verify(&dir, &m, &mut progress)?;
        state.previous = Some(state.active.clone());
        state.active = name;
        state.high = m.sequence;
        state.pending = true;
        journal.attempted = None;
        write_record(root, JOURNAL, &journal)?;
        save(root, &state)?;
        println!("Installed {}", m.version);
        return Ok(0);
    }
    if op == "held" {
        return Ok(Kept::held(root).map_or(0, |k| k.report(&mut progress)));
    }
    if op == "cancel" {
        let kept = Kept::read(root).ok_or("no download to cancel")?;
        return Ok(Packs::cancel(root, kept).report(&mut progress));
    }
    require(matches!(op, "check" | "repair"), "unknown action")?;
    let offline = channel() == "local" && env::var_os("OPENMERCS_FIXTURE").is_none();
    if op == "check" && offline {
        if let Some((base, name, digest)) = &journal.staged
            && base == &state.active
        {
            let dir = slot(root, name)?;
            require(manifest_id(&dir)? == *digest, "staged release changed")?;
            let m = manifest(&dir)?;
            verify(&dir, &m, &mut progress)?;
            return ready(&m, digest);
        }
        println!("Offline review build. Play remains available.");
        return Ok(0);
    }
    let mut work = Pending::create(root)?;
    let dir = &work.0;
    let feed = match (op, args.next()) {
        ("repair", Some(src)) => Feed::Folder(Own::scan(Path::new(&src))?),
        ("repair", None) if offline => Feed::Folder(Own::scan(
            journal
                .repair_source
                .as_deref()
                .ok_or("supply a local package")?,
        )?),
        _ => match (Feed::discover(dir), Kept::held(root)) {
            // Offline, a held download is still there to be shown.
            (Err(_), Some(kept)) if by_itself => return Ok(kept.report(&mut progress)),
            (feed, _) => feed?,
        },
    };
    let m = feed.fetch(dir)?;
    released(&m)?;
    let digest = manifest_id(dir)?;
    if op == "repair" {
        require(
            digest == manifest_id(&active)?,
            "repair requires the original signed release",
        )?;
    } else {
        if !newer(&m, &current, state.high)? {
            Packs::discard(root, None);
            println!("{} installed", m.version);
            return Ok(0);
        }
        require(!state.pending, "restart or roll back before another update")?;
        if let Some((base, name, hash)) = &journal.staged
            && base == &state.active
            && hash == &digest
        {
            let existing = slot(root, name)?;
            if manifest_id(&existing).is_ok_and(|h| h == digest)
                && verify(&existing, &m, &mut progress).is_ok()
            {
                return ready(&m, &digest);
            }
        }
    }
    if by_itself
        && let Some(kept) = Kept::held(root)
        && kept.digest == digest
    {
        return Ok(kept.report(&mut progress));
    }
    let packs = match feed {
        Feed::Assets(_) => {
            let packs = Packs::open(root, dir, &digest)?;
            let mut kept = Kept {
                state: "active".into(),
                digest: digest.clone(),
                version: m.version.clone(),
                done: 0,
                total: m.parts.iter().map(|p| p.size).sum(),
            };
            // Without a place beside the installation there is nothing to keep.
            let _ = kept.write(root);
            match packs.fill(&feed, None, &m, &mut progress) {
                Err(e) if e.is::<Asked>() => {
                    if ASKED.load(Relaxed) == CANCEL_IT {
                        kept = Packs::cancel(root, kept);
                    } else {
                        kept.state = "paused".into();
                        kept.done = m
                            .parts
                            .iter()
                            .map(|p| packs.path(p).map_or(0, |f| length(&f)))
                            .sum();
                        let _ = kept.write(root);
                    }
                    return Ok(kept.report(&mut progress));
                }
                other => other?,
            }
            Some(packs)
        }
        Feed::Folder(_) => None,
    };
    expand(&feed, packs.as_ref(), false, dir, &m, &mut progress)?;
    if let Some(Packs(own)) = &packs
        && own.starts_with(dir)
    {
        fs::remove_dir(own)?;
    }
    let name = dir
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or("slot")?
        .to_owned();
    journal.owned.insert(name.clone());
    if op == "check" {
        journal.staged = Some((state.active, name, digest.clone()));
        write_record(root, JOURNAL, &journal)?;
        work.1 = false;
        Packs::discard(root, None);
        return ready(&m, &digest);
    }
    if let Feed::Folder(own) = feed {
        journal.repair_source = Some(own.root);
    }
    state.active = name;
    state.pending = true;
    journal.attempted = None;
    journal.staged = None;
    write_record(root, JOURNAL, &journal)?;
    work.1 = false;
    save(root, &state)?;
    Packs::discard(root, None);
    println!("Repaired {}", m.version);
    Ok(0)
}
/// The stable feed carries no prerelease, whatever signed it.
fn released(m: &Manifest) -> Result<()> {
    require(
        channel() != "stable" || Version::parse(&m.version)?.pre.is_empty(),
        "prerelease on stable feed",
    )
}
fn ready(m: &Manifest, digest: &str) -> Result<u8> {
    let size = m.parts.iter().map(|p| p.size).sum::<u64>();
    // The update is kept whether or not a launcher is still there to be told.
    let _ = writeln!(io::stdout(), "READY {digest} {} {size}", m.version);
    Ok(10)
}

#[cfg(not(windows))]
struct Cleanup(PathBuf);
#[cfg(not(windows))]
impl Drop for Cleanup {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}
fn main() -> ExitCode {
    match run() {
        Ok(code) => ExitCode::from(code),
        // Only a setup's word is heard before there is a download to keep.
        Err(e) if e.is::<Asked>() => ExitCode::from(HELD),
        Err(e) => {
            if fetch::PLAIN.load(Relaxed) {
                eprintln!("OpenMercs setup: {}", fetch::plain(e.as_ref()));
            } else if fetch::blocked(e.as_ref()) {
                eprintln!("{}", fetch::BLOCKED);
            } else {
                eprintln!("OpenMercs setup: {e}");
            }
            ExitCode::FAILURE
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_missing_curl_is_named_off_windows() {
        let missing = fetcher(Path::new("no-such-folder/curl"));
        if cfg!(windows) {
            assert!(missing.is_ok());
        } else {
            assert_eq!(missing.unwrap_err().to_string(), NO_CURL);
        }
    }
    #[test]
    fn github_stable_discovery_rejects_drafts_and_prereleases() {
        let release = serde_json::json!({
            "draft":false, "prerelease":false, "tag_name":"v1.0.0", "assets":[]
        });
        assert!(Feed::select(release.clone(), "stable").is_ok());
        for flag in ["draft", "prerelease"] {
            let mut bad = release.clone();
            bad[flag] = true.into();
            assert!(Feed::select(bad, "stable").is_err());
        }
        let mut missing = release;
        missing["assets"] = serde_json::Value::Null;
        assert!(Feed::select(missing, "stable").is_err());
    }

    #[test]
    fn github_preview_selects_the_highest_published_rc() {
        let candidates = serde_json::json!([
            {"draft":false,"prerelease":true,"tag_name":"v1.0.0-rc.2","assets":[]},
            {"draft":true,"prerelease":true,"tag_name":"v1.0.0-rc.99","assets":[]},
            {"draft":false,"prerelease":false,"tag_name":"v2.0.0","assets":[]},
            {"draft":false,"prerelease":true,"tag_name":"v1.0.0-rc.10","assets":[]},
            {"draft":false,"prerelease":true,"tag_name":"v1.0.0-beta.11","assets":[]}
        ]);
        let Feed::Assets(found) = Feed::select(candidates, "preview").unwrap() else {
            panic!("expected GitHub release metadata");
        };
        assert_eq!(found["tag_name"], "v1.0.0-rc.10");
    }

    /// A stable manifest as `tools/release/pack.py` writes one, signed with a
    /// fixture key. `newer` reads the version, sequence, content and revision.
    fn signed(version: &str, sequence: u64, content: char) -> Manifest {
        use ring::signature::{Ed25519KeyPair, KeyPair};
        let pair = Ed25519KeyPair::from_seed_unchecked(&[7; 32]).unwrap();
        let public = pair.public_key().as_ref();
        let key: String = public.iter().map(|b| format!("{b:02x}")).collect();
        let revision = content.to_string().repeat(40);
        let data = serde_json::to_vec(&serde_json::json!({
            "schema":1, "channel":"stable", "version":version, "revision":revision,
            "build":&revision[..10], "target":"windows-x64", "minimum_launcher":"1.0.0-rc.0",
            "rules":146, "protocol":31, "master":1, "sdk":1,
            "content":content.to_string().repeat(64), "sequence":sequence,
            "key_id":&hash(public)[..16], "rollback":"previous-healthy", "files":[], "parts":[]
        }))
        .unwrap();
        verify_signature(&data, pair.sign(&data).as_ref(), &key).unwrap()
    }

    /// The release this tree builds must reach the copies of the first
    /// Community Preview already installed: stable 1.0.0 at sequence
    /// 1000003, whose updater is 1.0.0 and whose rules cannot change now.
    #[test]
    fn this_release_updates_an_installed_first_community_preview() {
        let installed = signed("1.0.0", 1_000_003, 'a');
        let next = signed(env!("CARGO_PKG_VERSION"), 1_000_004, 'b');
        assert_eq!(
            newer(&next, &installed, 1_000_003).ok(),
            Some(true),
            "{} at 1000004 over 1.0.0 at 1000003",
            next.version
        );
        // The same new content numbered as the installed release, or
        // versioned as it, is a replay or a downgrade.
        let replayed = signed(env!("CARGO_PKG_VERSION"), 1_000_003, 'b');
        assert!(newer(&replayed, &installed, 1_000_003).is_err());
        let same_version = signed("1.0.0", 1_000_004, 'b');
        assert!(newer(&same_version, &installed, 1_000_003).is_err());
        // A plain version (no prerelease on the stable feed), a minimum
        // launcher the installed 1.0.0 updater meets, and a stable release
        // tagged `v` + version.
        let version = Version::parse(&next.version).unwrap();
        assert!(version.pre.is_empty() && version.build.is_empty());
        assert!(
            Version::parse(&next.minimum_launcher).unwrap() <= Version::parse("1.0.0").unwrap()
        );
        let tag = format!("v{}", next.version);
        let release = serde_json::json!({
            "draft":false, "prerelease":false, "tag_name":tag, "assets":[]
        });
        let Feed::Assets(found) = Feed::select(release, "stable").unwrap() else {
            panic!("expected GitHub release metadata");
        };
        assert_eq!(found["tag_name"], tag);
    }

    pub(crate) fn package(
        version: &str,
        contents: &[(&str, &[u8])],
        part: usize,
    ) -> (Manifest, Vec<u8>) {
        let mut m = signed(version, 5, 'a');
        let mut files = vec![("version.txt", version.as_bytes())];
        files.extend_from_slice(contents);
        let stream: Vec<u8> = files.iter().flat_map(|(_, b)| b.to_vec()).collect();
        m.files = files
            .iter()
            .map(|(path, b)| Entry {
                path: (*path).to_owned(),
                size: b.len() as u64,
                sha256: hash(b),
            })
            .collect();
        m.parts = stream
            .chunks(part)
            .enumerate()
            .map(|(i, b)| Part {
                name: format!("{}-{i:04}.pack", target().unwrap()),
                size: b.len() as u64,
                sha256: hash(b),
            })
            .collect();
        m.content = hash(&stream);
        (m, stream)
    }

    #[test]
    fn the_version_in_use_the_one_before_and_a_waiting_one_are_kept() {
        let names = |names: &[&str]| names.iter().map(|n| (*n).to_owned()).collect();
        let mut state = State {
            active: "slot-1-3".into(),
            previous: Some("slot-1-2".into()),
            ..State::default()
        };
        let mut journal = Journal {
            owned: names(&["slot-1-0", "slot-1-1", "slot-1-2", "slot-1-3", "slot-1-4"]),
            staged: Some(("slot-1-3".into(), "slot-1-4".into(), String::new())),
            ..Journal::default()
        };
        assert_eq!(stale(&state, &journal), ["slot-1-0", "slot-1-1"]);
        // A download that was replaced by a later one goes too.
        journal.staged = None;
        assert_eq!(stale(&state, &journal).last().unwrap(), "slot-1-4");
        state.previous = None;
        journal.owned = names(&["slot-1-3"]);
        assert!(stale(&state, &journal).is_empty());
    }

    #[test]
    fn progress_is_silent_unless_asked_for_and_one_line_a_report() {
        let mut p = Progress::quiet();
        p.begin("download", "1.0.2", 10);
        p.reach(4);
        assert!(p.said.is_none(), "a quiet command reported");
        p.reach(40);
        let line = p.line();
        assert!(!line.contains('\n'));
        let json: serde_json::Value =
            serde_json::from_str(line.strip_prefix(PROGRESS).unwrap()).unwrap();
        assert_eq!(
            json,
            serde_json::json!({"stage":"download","version":"1.0.2","done":10,"total":10})
        );
    }

    #[test]
    fn a_report_waits_its_turn_except_for_a_new_stage_and_the_end() {
        let mut p = Progress {
            on: true,
            ..Progress::default()
        };
        p.begin("download", "1.0.2", 1000);
        let first = p.said.unwrap();
        p.reach(1);
        assert_eq!(p.said, Some(first), "reported again at once");
        p.said = first.checked_sub(REPORT_EVERY);
        p.reach(1);
        assert!(
            p.said >= Some(first),
            "nothing new arrived, and no report said so"
        );
        let before = p.said;
        p.carry_on("download", "1.0.2", 600, 1000);
        assert!(p.said >= before && p.done == 600, "lost what was kept");
        p.said = Some(first);
        p.reach(1000);
        assert!(p.said >= Some(first) && p.done == p.total);
    }

    #[test]
    fn unpacking_a_package_counts_every_byte_of_it_once() {
        let root = env::temp_dir().join(unique().unwrap());
        let (source, dest) = (root.join("source"), root.join("dest"));
        fs::create_dir_all(&source).unwrap();
        fs::create_dir_all(&dest).unwrap();
        let (m, stream) = package(
            "1.0.2",
            &[("a/one.bin", &[7; 900]), ("two.bin", &[9; 300])],
            500,
        );
        for (p, b) in m.parts.iter().zip(stream.chunks(500)) {
            fs::write(source.join(&p.name), b).unwrap();
        }
        let mut progress = Progress::quiet();
        expand(
            &Feed::Folder(Own::scan(&source).unwrap()),
            None,
            false,
            &dest,
            &m,
            &mut progress,
        )
        .unwrap();
        assert_eq!((progress.stage, &*progress.version), ("unpack", "1.0.2"));
        assert_eq!((progress.done, progress.total), (1205, 1205));
        verify(&dest, &m, &mut progress).unwrap();
        assert_eq!((progress.stage, progress.done), ("verify", 1205));
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn kept_packs_are_of_one_release_and_nothing_else_is_taken_away() {
        let parent = env::temp_dir().join(unique().unwrap());
        let root = parent.join("OpenMercs");
        fs::create_dir_all(&root).unwrap();
        let (one, two) = ("a".repeat(64), "b".repeat(64));
        let packs = Packs::open(&root, &root, &one).unwrap();
        assert!(!packs.0.starts_with(&root), "kept inside the installation");
        fs::write(packs.0.join("x-0000.pack"), b"kept").unwrap();
        let again = Packs::open(&root, &root, &one).unwrap();
        assert_eq!(fs::read(again.0.join("x-0000.pack")).unwrap(), b"kept");
        // Another release takes its place. A stranger's files stay.
        let home = Packs::home(&root).unwrap();
        fs::write(home.join("note.txt"), b"mine").unwrap();
        fs::write(again.0.join("note.txt"), b"mine").unwrap();
        let next = Packs::open(&root, &root, &two).unwrap();
        assert!(!again.0.join("x-0000.pack").exists() && again.0.join("note.txt").exists());
        fs::write(next.0.join("x-0000.pack"), b"kept").unwrap();
        Packs::discard(&root, None);
        assert!(!next.0.exists() && home.join("note.txt").exists());
        fs::remove_dir_all(&home).unwrap();
        Packs::open(&root, &root, &two).unwrap();
        Packs::discard(&root, None);
        assert!(!home.exists(), "an empty folder was left behind");
        fs::remove_dir_all(parent).unwrap();
    }

    #[test]
    fn a_pause_and_a_cancel_outlast_the_launcher_and_a_broken_download_does_not_hold() {
        let parent = env::temp_dir().join(unique().unwrap());
        let root = parent.join("OpenMercs");
        fs::create_dir_all(&root).unwrap();
        let digest = "a".repeat(64);
        let packs = Packs::open(&root, &root, &digest).unwrap();
        fs::write(packs.0.join("x-0000.pack"), b"1234").unwrap();
        let mut kept = Kept {
            state: "active".into(),
            digest,
            version: "1.0.2".into(),
            done: 4,
            total: 10,
        };
        kept.write(&root).unwrap();
        assert!(Kept::held(&root).is_none() && Kept::read(&root).is_some());
        kept.state = "paused".into();
        kept.write(&root).unwrap();
        let mut progress = Progress::quiet();
        assert_eq!(Kept::held(&root).unwrap().report(&mut progress), HELD);
        assert_eq!((progress.stage, progress.done), ("paused", 4));
        assert!(packs.0.join("x-0000.pack").exists());
        Packs::cancel(&root, kept);
        assert!(!packs.0.exists(), "a cancelled download kept its packs");
        Kept::held(&root).unwrap().report(&mut progress);
        assert_eq!((progress.stage, progress.done), ("stopped", 0));
        Packs::discard(&root, None);
        assert!(!Packs::home(&root).unwrap().exists());
        fs::remove_dir_all(parent).unwrap();
    }

    #[test]
    fn a_stopped_download_is_told_in_words() {
        assert_eq!(
            spoken("curl: (28) Operation too slow\n"),
            "Operation too slow"
        );
        assert_eq!(spoken("no route"), "no route");
    }

    #[test]
    fn a_pack_has_no_time_limit_and_the_small_files_do() {
        assert!(!PACK_LIMITS.contains(&"--max-time"));
        assert!(PACK_LIMITS.contains(&"--speed-time"));
    }

    #[test]
    fn refuses_unsafe_paths_and_unsigned_channels() {
        for path in [
            "../x", "/tmp", "C:/x", r"a\b", "nul.txt", "lpt1.a", "a:stream", "a//b", "data/..",
            "x.",
        ] {
            assert!(!safe_path(path), "{path}");
        }
        assert!(safe_path("shell-environments/HQ/runtime/scene.json"));
        assert!(verify_signature(b"{}", &[0; 64], &"00".repeat(32)).is_err());
    }
}
