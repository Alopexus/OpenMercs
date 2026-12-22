//! The installation directory is always the launcher's own. No executable
//! is searched for on PATH, in an addon, or in the player's original game.
use crate::machine::{self, Machine, Media, Reply, Request};
use std::{
    fs::{self, File},
    io::Write,
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
};

#[cfg(any(windows, test))]
mod steamvr;

#[derive(Clone)]
pub struct Install {
    pub root: PathBuf,
    pub version: String,
}

pub struct Output {
    pub code: i32,
    pub text: String,
}

pub struct Offer {
    pub digest: String,
    version: String,
    bytes: u64,
}

impl Offer {
    pub fn parse(text: &str) -> Result<Self, String> {
        let bad = "Invalid staged update. Check again.";
        let fields: Vec<_> = text.split_ascii_whitespace().collect();
        let ["READY", digest, version, size] = fields.as_slice() else {
            return Err(bad.into());
        };
        if digest.len() != 64
            || !digest
                .bytes()
                .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
            || !version
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b".-+".contains(&b))
            || !size.bytes().all(|b| b.is_ascii_digit())
        {
            return Err(bad.into());
        }
        let bytes = size.parse::<u64>().ok().filter(|n| *n > 0).ok_or(bad)?;
        Ok(Self {
            digest: digest.to_string(),
            version: version.to_string(),
            bytes,
        })
    }

    pub fn summary(&self) -> String {
        format!(
            "Version {} ready ({:.1} MiB, {} bytes)",
            self.version,
            self.bytes as f64 / 1048576.,
            self.bytes
        )
    }
}

/// One report of a running update, as `mercs-update --progress` writes it.
#[derive(Clone, Debug, PartialEq, serde::Deserialize)]
pub struct Progress {
    pub stage: String,
    pub version: String,
    pub done: u64,
    pub total: u64,
}

impl Progress {
    /// None for a line that is part of the command's own answer.
    fn parse(line: &str) -> Option<Self> {
        serde_json::from_str(line.strip_prefix("OPENMERCS-PROGRESS/1 ")?).ok()
    }
}

fn answer(code: Option<i32>, said: &str, errors: &str) -> Output {
    Output {
        code: code.unwrap_or(1),
        // Only stdout can authorize a staged update.
        text: if code == Some(10) {
            said.trim().into()
        } else {
            format!("{said}{errors}").trim().into()
        },
    }
}

fn tool_failure(tool: &str, error: &std::io::Error) -> String {
    // ERROR_VIRUS_INFECTED and ERROR_VIRUS_DELETED. Access denied or a
    // missing file alone is not evidence of an antivirus detection.
    if cfg!(windows) && matches!(error.raw_os_error(), Some(225 | 226)) {
        return format!(
            "Windows security blocked {tool}. Check Protection History before retrying. Keep antivirus protection on."
        );
    }
    format!("{tool} unavailable: {error}")
}

impl Install {
    pub fn here() -> Result<Self, String> {
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        let root = exe.parent().ok_or("No installation folder")?.to_owned();
        let version = match fs::read_to_string(root.join("version.txt")) {
            Ok(text) => text.trim().to_owned(),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                env!("CARGO_PKG_VERSION").to_owned()
            }
            Err(e) => return Err(e.to_string()),
        };
        Ok(Self { root, version })
    }

    fn command(&self, name: &str) -> Command {
        let mut command = Command::new(
            self.root
                .join(format!("{name}{}", std::env::consts::EXE_SUFFIX)),
        );
        command.current_dir(&self.root);
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            command.creation_flags(0x08000000); // CREATE_NO_WINDOW
        }
        command
    }

    pub fn ask(&self, request: Request) -> Result<Reply, String> {
        let bytes = serde_json::to_vec(&request).map_err(|e| e.to_string())?;
        let mut child = self
            .command("mercs-client")
            .arg("--launcher-json")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| format!("Cannot start mercs-client. Verify the installation. {e}"))?;
        let write = child.stdin.take().expect("piped input").write_all(&bytes);
        let output = child.wait_with_output().map_err(|e| e.to_string())?;
        write.map_err(|e| e.to_string())?;
        let stdout = String::from_utf8_lossy(&output.stdout);
        if output.status.success()
            && let Some(json) = stdout
                .lines()
                .rev()
                .find_map(|line| line.strip_prefix("OPENMERCS/1 "))
        {
            return serde_json::from_str::<Result<Reply, String>>(json)
                .map_err(|e| format!("Client response: {e}"))?;
        }
        Err(format!(
            "Client settings unavailable ({}). {}",
            output.status,
            String::from_utf8_lossy(&output.stderr)
                .chars()
                .take(400)
                .collect::<String>()
        ))
    }

    /// Progress and the final verification are distinct protocol frames.
    /// Closing the cancel sender also stops the job if the launcher exits.
    pub fn prepare(
        &self,
        archive: PathBuf,
        cancel: std::sync::mpsc::Receiver<()>,
        progress: std::sync::mpsc::Sender<machine::TextureStatus>,
    ) -> Result<machine::TextureStatus, String> {
        use std::io::{BufRead, BufReader};
        let _lease = GameLock::start(self)?;
        let bytes = serde_json::to_vec(&Request::Textures {
            archive,
            prepare: true,
        })
        .map_err(|e| e.to_string())?;
        let mut child = self
            .command("mercs-client")
            .arg("--launcher-json")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| tool_failure("mercs-client", &e))?;
        let mut input = child.stdin.take().expect("piped input");
        let output = child.stdout.take().expect("piped output");
        let sent = input.write_all(&bytes).and_then(|_| input.write_all(b"\n"));
        if let Err(error) = sent {
            drop(input);
            let _ = child.wait();
            return Err(error.to_string());
        }
        let listener = std::thread::spawn(move || {
            let _ = cancel.recv();
            let _ = input.write_all(b"cancel\n");
        });
        drop(listener);
        let mut reply = None;
        for line in BufReader::new(output).lines().map_while(Result::ok) {
            if let Some(json) = line.strip_prefix("OPENMERCS-PROGRESS/1 ") {
                if let Ok(value) = serde_json::from_str(json) {
                    let _ = progress.send(value);
                }
            } else if let Some(json) = line.strip_prefix("OPENMERCS/1 ") {
                reply = serde_json::from_str::<Result<Reply, String>>(json).ok();
            }
        }
        if !child.wait().map_err(|e| e.to_string())?.success() {
            return Err("Texture worker stopped. Retry to resume.".into());
        }
        match reply.ok_or("No verified result. Retry to check the cache.")?? {
            Reply::Textures(status) => Ok(status),
            _ => Err("Unexpected texture response.".into()),
        }
    }

    pub fn media(&self, request: Request) -> Result<Media, String> {
        match self.ask(request)? {
            Reply::Media(media) => Ok(media),
            _ => Err("Expected an original media check".into()),
        }
    }

    pub fn play(
        &self,
        machine: &Machine,
        archive: &Path,
        mode: &str,
        args: &[String],
    ) -> Result<(Child, GameLock), String> {
        if !archive.is_file() {
            return Err(format!(
                "The original has moved. Check {} in Game Files.",
                archive.display()
            ));
        }
        let mut command = self.command("mercs-client");
        command
            .env("MERCS_PRJ", archive)
            .env("MERCS_SUPERVISED", "1")
            .args(args);
        match mode {
            #[cfg(windows)]
            "vr" => {
                steamvr::configure(&mut command, &self.root, |key| std::env::var_os(key))?;
            }
            #[cfg(not(windows))]
            "vr" if std::env::var_os("MERCS_VR").is_none() => {
                command.env("MERCS_VR", "openxr");
            }
            "controls" | "multiplayer" => {
                command.env("MERCS_START_PAGE", mode);
            }
            "server" => {
                command.arg("--server-window");
            }
            _ => {}
        }
        if let Some(adapter) = &machine.adapter
            && std::env::var_os("MERCS_ADAPTER").is_none()
        {
            command.env("MERCS_ADAPTER", adapter);
        }
        if std::env::var_os("MERCS_ADDONS_ROOT").is_none()
            && let Ok(root) = addons_root()
            && root.is_dir()
        {
            command.env("MERCS_ADDONS_ROOT", root);
        }
        if std::env::var_os("MERCS_ADDONS_PROFILE").is_none() {
            command.env("MERCS_ADDONS_PROFILE", &machine.addons_profile);
        }
        if machine.safe {
            command.env("MERCS_ADDONS_SAFE", "1");
        }
        let lease = GameLock::start(self)?;
        command
            .spawn()
            .map(|child| (child, lease))
            .map_err(|e| format!("Cannot start the installed client: {e}"))
    }

    pub fn tool(&self, tool: &str, args: &[&str]) -> Result<Output, String> {
        let output = self
            .command(tool)
            .args(args)
            .output()
            .map_err(|e| tool_failure(tool, &e))?;
        Ok(answer(
            output.status.code(),
            &String::from_utf8_lossy(&output.stdout),
            &String::from_utf8_lossy(&output.stderr),
        ))
    }

    /// The updater, telling how far it has come while it works.
    pub fn update(
        &self,
        args: &[&str],
        progress: &std::sync::mpsc::Sender<Progress>,
        orders: std::sync::mpsc::Receiver<&'static str>,
    ) -> Result<Output, String> {
        use std::io::{BufRead, BufReader, Read};
        const TOOL: &str = "mercs-update";
        let mut child = self
            .command(TOOL)
            .args(args)
            .arg("--progress")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| tool_failure(TOOL, &e))?;
        // "pause" and "cancel". Closing this end stops nothing: a download
        // goes on after the launcher has closed.
        let mut input = child.stdin.take().expect("piped input");
        std::thread::spawn(move || {
            for order in orders {
                if writeln!(input, "{order}").is_err() {
                    break;
                }
            }
        });
        // Read beside the reports, so that a long error cannot fill its pipe.
        let mut errors = child.stderr.take().expect("piped errors");
        let errors = std::thread::spawn(move || {
            let mut bytes = Vec::new();
            let _ = errors.read_to_end(&mut bytes);
            String::from_utf8_lossy(&bytes).into_owned()
        });
        let mut said = String::new();
        for line in BufReader::new(child.stdout.take().expect("piped output"))
            .lines()
            .map_while(Result::ok)
        {
            match Progress::parse(&line) {
                Some(report) => {
                    let _ = progress.send(report);
                }
                None => {
                    said.push_str(&line);
                    said.push('\n');
                }
            }
        }
        let status = child.wait().map_err(|e| e.to_string())?;
        Ok(answer(
            status.code(),
            &said,
            &errors.join().unwrap_or_default(),
        ))
    }

    pub fn installed(&self) -> bool {
        self.root
            .parent()
            .is_some_and(|p| p.join("current.json").is_file())
            && self
                .root
                .file_name()
                .is_some_and(|n| n.to_string_lossy().starts_with("slot-"))
    }

    pub fn health(&self) -> Result<(), String> {
        if self.installed() {
            let output = self.tool("mercs-update", &["health"])?;
            if output.code != 0 {
                return Err(output.text);
            }
        }
        Ok(())
    }

    pub fn restart(&self) -> Result<(), String> {
        if !self.installed() {
            return Err("Open the updated launcher from the installation folder.".into());
        }
        let parent = self.root.parent().unwrap();
        let mut command =
            Command::new(parent.join(format!("mercs-update{}", std::env::consts::EXE_SUFFIX)));
        command
            .current_dir(parent)
            .arg("start")
            .spawn()
            .map(|_| ())
            .map_err(|e| e.to_string())
    }
}

#[cfg(windows)]
pub fn space(path: &Path) -> Option<u64> {
    use std::os::windows::ffi::OsStrExt;
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetDiskFreeSpaceExW(
            path: *const u16,
            available: *mut u64,
            total: *mut u64,
            free: *mut u64,
        ) -> i32;
    }
    let dir: Vec<u16> = path.as_os_str().encode_wide().chain([0]).collect();
    let mut bytes = 0;
    // SAFETY: the directory is NUL terminated, the output lives through the
    // call and both unused optional outputs are null.
    let ok = unsafe {
        GetDiskFreeSpaceExW(
            dir.as_ptr(),
            &mut bytes,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
        )
    };
    (ok != 0).then_some(bytes)
}

#[cfg(unix)]
pub fn space(path: &Path) -> Option<u64> {
    let output = Command::new("df").arg("-kP").arg(path).output().ok()?;
    let text = std::str::from_utf8(&output.stdout).ok()?;
    text.lines()
        .last()?
        .split_whitespace()
        .nth(3)?
        .parse::<u64>()
        .ok()?
        .checked_mul(1024)
}

pub fn addons_root() -> Result<PathBuf, String> {
    let root = machine::paths::env_path("MERCS_ADDONS_ROOT")
        .or_else(|| machine::paths::data_dir().map(|p| p.join("Mercs/addons")))
        .ok_or("No ADDONS folder")?;
    if !root.is_absolute() {
        return Err("The ADDONS folder must be absolute.".into());
    }
    Ok(root)
}

pub fn checked(media: &Media) -> Result<(), String> {
    println!("{}", media.archive.display());
    for (_, name, words) in &media.checks {
        println!("{name}  {words}");
    }
    if media.usable {
        Ok(())
    } else {
        Err("Choose the original Mercenaries folder containing MW2.PRJ.".into())
    }
}

pub struct GameLock(Option<File>, PathBuf);

impl GameLock {
    fn start(install: &Install) -> Result<Self, String> {
        Self::acquire(install, "game.lock")
    }

    pub fn launcher(install: &Install) -> Result<Self, String> {
        Self::acquire(install, "launcher.lock")
    }

    fn acquire(install: &Install, name: &str) -> Result<Self, String> {
        // Packaged versions share a helper-visible lock. Standalone or
        // read-only development bundles only need the user profile lease.
        if !install.installed() {
            return Ok(Self(None, PathBuf::new()));
        }
        let path = install.root.join(name);
        let handle = machine::exclusive(&path)?;
        let state: serde_json::Value = serde_json::from_slice(
            &fs::read(install.root.parent().unwrap().join("current.json"))
                .map_err(|e| e.to_string())?,
        )
        .map_err(|e| e.to_string())?;
        if state["active"].as_str() != install.root.file_name().and_then(|s| s.to_str()) {
            return Err("The active installation changed. Reopen the launcher.".into());
        }
        Ok(Self(Some(handle), path))
    }
}

impl Drop for GameLock {
    fn drop(&mut self) {
        // Windows denies unlink if another launcher already acquired the lease.
        // Unix must retain a stable inode for flock across concurrent opens.
        if self.0.take().is_some() && cfg!(windows) {
            let _ = fs::remove_file(&self.1);
        }
    }
}

pub struct Profile {
    pub machine: Machine,
    file: PathBuf,
}

impl Profile {
    pub fn load() -> Result<Self, String> {
        let file = machine::path()?;
        Ok(Self {
            machine: Machine::read(&file)?,
            file,
        })
    }

    // The open handle, not the presence of a lock file, owns the lease.
    // The OS releases it on a crash. Keep it while supervising a child.
    pub fn lock(&self) -> Result<File, String> {
        let path = self.file.with_extension("launcher.lock");
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir).map_err(|e| e.to_string())?
        }
        let lock = machine::exclusive(&path)?;
        if Machine::read(&self.file)? != self.machine {
            return Err("Settings changed in another instance. Reopen the launcher.".into());
        }
        Ok(lock)
    }

    pub fn save(&mut self, next: Machine) -> Result<(), String> {
        if Machine::read(&self.file)? != self.machine {
            return Err("Settings changed. Reopen the launcher.".into());
        }
        // Creating the file records completion of first run, even when the
        // player accepts every default. Later confirmations are read-only.
        if next == self.machine && self.file.is_file() {
            return Ok(());
        }
        let bytes = serde_json::to_vec_pretty(&next).map_err(|e| e.to_string())?;
        let pending = self
            .file
            .with_extension(format!("{}.pending", std::process::id()));
        let mut f = File::create_new(&pending).map_err(|e| e.to_string())?;
        let write = f.write_all(&bytes).and_then(|_| f.sync_all());
        drop(f);
        write
            .and_then(|_| fs::rename(&pending, &self.file))
            .inspect_err(|_| {
                let _ = fs::remove_file(&pending);
            })
            .map_err(|e| format!("Settings unchanged: {e}"))?;
        self.machine = next;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn progress_lines_are_told_from_the_answer() {
        let line =
            r#"OPENMERCS-PROGRESS/1 {"done":5,"stage":"download","total":9,"version":"1.0.2"}"#;
        let report = Progress::parse(line).unwrap();
        assert_eq!(
            (&*report.stage, report.done, report.total),
            ("download", 5, 9)
        );
        for other in [
            "READY ab 1.0.2 9",
            "1.0.1 installed",
            "OPENMERCS-PROGRESS/1 {",
        ] {
            assert_eq!(Progress::parse(other), None, "{other}");
        }
        assert_eq!(answer(Some(10), "READY x\n", "curl: note").text, "READY x");
        assert_eq!(
            answer(Some(1), "", "download failed\n").text,
            "download failed"
        );
    }

    /// Run against an installation whose feed is a slow local server.
    #[test]
    #[ignore = "needs MERCS_TEST_INSTALL, an installed version folder, and its OPENMERCS_FIXTURE"]
    fn a_real_update_reports_while_it_downloads() {
        let root = PathBuf::from(std::env::var_os("MERCS_TEST_INSTALL").unwrap());
        let install = Install {
            root,
            version: "1.0.0".into(),
        };
        // Pause it as soon as bytes arrive, as the button does.
        let (sender, reports) = std::sync::mpsc::channel();
        let (orders, heard) = std::sync::mpsc::channel();
        let first = install.clone();
        let paused = std::thread::spawn(move || first.update(&["check"], &sender, heard));
        while reports.recv().unwrap().done == 0 {}
        orders.send("pause").unwrap();
        assert_eq!(paused.join().unwrap().unwrap().code, 11);
        let held = reports.try_iter().last().unwrap();
        assert_eq!(held.stage, "paused");
        assert!(held.done > 0 && held.done < held.total);
        let (sender, reports) = std::sync::mpsc::channel();
        let output = install
            .update(&["check"], &sender, std::sync::mpsc::channel().1)
            .unwrap();
        assert_eq!(output.code, 10, "{}", output.text);
        let offer = Offer::parse(&output.text).unwrap();
        let seen: Vec<_> = reports.try_iter().collect();
        println!(
            "{} reports, first {:?}, last {:?}",
            seen.len(),
            seen[0],
            seen.last()
        );
        assert!(
            seen.windows(2)
                .all(|p| p[0].stage != p[1].stage || p[0].done <= p[1].done),
            "went back"
        );
        assert!(seen.iter().filter(|p| p.stage == "download").count() > 5);
        assert!(seen[0].done >= held.done, "what was kept was fetched again");
        assert_eq!(seen.last().unwrap().done, offer.bytes);
        let (sender, reports) = std::sync::mpsc::channel();
        let output = install
            .update(
                &["apply", &offer.digest],
                &sender,
                std::sync::mpsc::channel().1,
            )
            .unwrap();
        assert_eq!((output.code, &*output.text), (0, "Installed 1.0.1"));
        assert!(reports.try_iter().all(|p| p.stage == "verify"));
    }
    #[test]
    fn only_windows_malware_blocks_point_to_protection_history() {
        for code in [2, 5, 225, 226] {
            let error = std::io::Error::from_raw_os_error(code);
            let message = tool_failure("mercs-update", &error);
            assert!(message.contains("mercs-update"));
            assert_eq!(
                message.contains("Protection History"),
                cfg!(windows) && matches!(code, 225 | 226)
            );
        }
    }

    #[test]
    fn offer_is_unambiguous_and_digest_bound() {
        let digest = "abc123ef".repeat(8);
        let valid = format!("READY {digest} 1.0.0-rc.1 1048576");
        let offer = Offer::parse(&valid).unwrap();
        assert_eq!(offer.digest, digest);
        assert!(offer.summary().contains("1.0.0-rc.1 ready (1.0 MiB"));
        for bad in [
            valid.replace('a', "A"),
            valid.replace(&digest, "abcd"),
            valid.replace("1048576", "0"),
            valid.replace("1048576", "9999999999999999999999"),
            format!("{valid} extra"),
            format!("{valid}\\n{valid}"),
        ] {
            assert!(Offer::parse(&bad).is_err());
        }
    }

    #[test]
    fn launcher_lease_excludes_removal_but_allows_game_and_writer() {
        let dir = std::env::temp_dir().join(format!("mercs-slot-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let install = Install {
            root: dir.join("slot-test"),
            version: String::new(),
        };
        fs::create_dir(&install.root).unwrap();
        let pointer = dir.join("current.json");
        fs::write(&pointer, br#"{"active":"slot-test"}"#).unwrap();
        let lock = GameLock::launcher(&install).unwrap();
        assert!(machine::exclusive(&install.root.join("launcher.lock")).is_err());
        assert!(GameLock::start(&install).is_ok());
        assert!(machine::exclusive(&dir.join("writer.lock")).is_ok());
        drop(lock);
        assert!(GameLock::launcher(&install).is_ok());
        fs::write(pointer, br#"{"active":"slot-other"}"#).unwrap();
        assert!(GameLock::launcher(&install).is_err());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn first_setup_persists_defaults_then_preserves_unchanged_settings() {
        let dir = std::env::temp_dir().join(format!("mercs-noop-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let file = dir.join("launcher.json");
        let mut profile = Profile {
            machine: Machine::default(),
            file: file.clone(),
        };
        let guard = profile.lock().unwrap();
        profile.save(Machine::default()).unwrap();
        assert!(file.is_file());
        let compact = serde_json::to_vec(&profile.machine).unwrap();
        fs::write(&file, &compact).unwrap();
        profile.save(profile.machine.clone()).unwrap();
        assert_eq!(fs::read(&file).unwrap(), compact);
        fs::write(&file, br#"{"preset":"Classic"}"#).unwrap();
        assert!(profile.save(profile.machine.clone()).is_err());
        drop(guard);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn exclusive_writer_releases_on_exit_and_rejects_stale_and_future_data() {
        let dir = std::env::temp_dir().join(format!("mercs-launcher-{}-ä", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let file = dir.join("launcher.json");
        let mut profile = Profile {
            machine: Machine::default(),
            file: file.clone(),
        };
        let stale = Profile {
            machine: Machine::default(),
            file: file.clone(),
        };
        let guard = profile.lock().unwrap();
        assert!(stale.lock().is_err());
        let next = Machine {
            preset: machine::Preset::Classic,
            ..Machine::default()
        };
        profile.save(next.clone()).unwrap();
        assert_eq!(Machine::read(&file).unwrap(), next);
        drop(guard);
        assert!(stale.lock().is_err());
        assert!(profile.lock().is_ok());
        fs::write(&file, br#"{"schema":2}"#).unwrap();
        assert!(profile.save(Machine::default()).is_err());
        assert_eq!(fs::read(&file).unwrap(), br#"{"schema":2}"#);
        fs::remove_dir_all(dir).unwrap();
    }
}
