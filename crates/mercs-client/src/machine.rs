//! Small, versioned desktop contract. The client alone owns graphics,
//! soundtrack validation, media discovery, and local report generation.
//! Both binaries include this file, so no renderer reaches the launcher.
use serde::{Deserialize, Serialize};
use std::{
    fs,
    path::{Path, PathBuf},
};

#[path = "crc32.rs"]
pub mod crc32;
#[path = "data_paths.rs"]
pub mod paths;
#[path = "titanium.rs"]
pub mod titanium;

#[derive(Debug, Default, Clone, Copy, Eq, PartialEq, Serialize, Deserialize)]
pub enum Preset {
    Classic,
    #[default]
    Enhanced,
}

#[derive(Debug, Default, Clone, Copy, Eq, PartialEq, Serialize, Deserialize)]
pub enum Track {
    Original,
    #[default]
    Remade,
}

#[derive(Debug, Clone, Eq, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Machine {
    pub schema: u8,
    pub preset: Preset,
    pub soundtrack: Track,
    pub seamless: bool,
    pub adapter: Option<String>,
    pub check_updates: bool,
    pub addons_profile: String,
    pub safe: bool,
}

impl Default for Machine {
    fn default() -> Self {
        Self {
            schema: 1,
            preset: Preset::Enhanced,
            soundtrack: Track::Remade,
            seamless: true,
            adapter: None,
            check_updates: true,
            addons_profile: "default".into(),
            safe: false,
        }
    }
}

pub fn path() -> Result<PathBuf, String> {
    paths::env_path("MERCS_LAUNCHER")
        .or_else(|| paths::data_dir().map(|d| d.join("Mercs/launcher.json")))
        .ok_or_else(|| "No settings folder. Set MERCS_LAUNCHER to a writable file path.".to_owned())
}

impl Machine {
    pub fn read(file: &Path) -> Result<Self, String> {
        let bytes = match fs::read(file) {
            Ok(bytes) => bytes,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Self::default()),
            Err(e) => return Err(format!("{}: {e}", file.display())),
        };
        let settings: Self =
            serde_json::from_slice(&bytes).map_err(|e| format!("{}: {e}", file.display()))?;
        if settings.schema != 1 {
            return Err(format!(
                "Unknown launcher settings version {}",
                settings.schema
            ));
        }
        Ok(settings)
    }
}

#[derive(Serialize, Deserialize, Debug)]
pub enum Request {
    Textures {
        archive: PathBuf,
        prepare: bool,
    },
    State,
    Find(Option<PathBuf>),
    Remember(PathBuf),
    Graphics {
        id: String,
        change: Change,
    },
    Sound {
        volume: Option<u8>,
        library: Option<String>,
        originals: Option<PathBuf>,
    },
    Adapters,
    Report(String),
}

#[derive(Serialize, Deserialize, Debug)]
pub enum Change {
    Choice(usize),
    Number(u8),
    Step(i8),
}

#[derive(Serialize, Deserialize, Debug)]
pub enum Control {
    Choices(Vec<String>, Option<usize>),
    Steps(String, bool, bool),
    Track(u8, u8, u8, String),
}

#[derive(Serialize, Deserialize, Debug)]
pub struct Row {
    pub group: String,
    pub id: String,
    pub label: String,
    pub help: String,
    pub locked: Option<String>,
    pub control: Control,
}

#[derive(Serialize, Deserialize, Debug, Default)]
pub struct Media {
    pub archive: PathBuf,
    pub usable: bool,
    pub tested: bool,
    #[serde(default)]
    pub edition: Option<String>,
    pub checks: Vec<(bool, String, String)>,
}

#[derive(Serialize, Deserialize, Debug, Default)]
pub struct State {
    #[serde(default)]
    pub texture_preparation: bool,
    pub rows: Vec<Row>,
    pub display: String,
    #[serde(default)]
    pub overrides: String,
    pub volume: u8,
    pub library: String,
    pub originals: Option<PathBuf>,
    pub music: String,
    pub logs: Option<PathBuf>,
    pub saves: PathBuf,
    pub bindings: Vec<(String, String)>,
}

#[derive(Serialize, Deserialize, Debug)]
pub enum Reply {
    Textures(TextureStatus),
    State(State),
    Media(Media),
    Adapters(Vec<String>),
    Report(PathBuf, Vec<String>, String),
}

#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextureStatus {
    pub completed: usize,
    pub total: usize,
    pub size: u32,
    pub cancelled: bool,
}

/// **Names the file a dedicated server's window tells the launcher that
/// started it how it stands** (ADR 0340). A file and not the window's
/// output: the match's threads print there, and a print into a pipe whose
/// reader has gone ends the thread, so a server would fall with its launcher.
pub const SERVER_STATE: &str = "MERCS_SERVER_STATE";

#[derive(Serialize, Deserialize, Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum ServerStage {
    /// The window's settings page: no match yet.
    #[default]
    Settings,
    Starting,
    Open,
    Ended,
}

#[derive(Serialize, Deserialize, Debug, Default, Clone, PartialEq, Eq)]
pub struct ServerState {
    pub stage: ServerStage,
    /// Where a game on this computer joins, and the certificate it finds
    /// there, while the match is open.
    pub join: Option<std::net::SocketAddr>,
    pub fingerprint: String,
    /// A password is asked. Which one is not written here.
    pub password: bool,
}

use std::fs::File;

pub fn exclusive(path: &Path) -> Result<File, String> {
    let mut options = File::options();
    options.read(true).write(true).create(true).truncate(false);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        options.share_mode(0);
    }
    let lock = options
        .open(path)
        .map_err(|e| format!("Cannot lock settings. Close any other launcher. {e}"))?;
    #[cfg(unix)]
    {
        use std::os::fd::AsRawFd;
        unsafe extern "C" {
            fn flock(fd: i32, operation: i32) -> i32;
        }
        // A program being started holds a copy of every open file, and so of
        // a lock just let go, until it runs: a moment, waited out here.
        let refused = (0..15).all(|turn| {
            if turn > 0 {
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
            // SAFETY: our open file lives through this nonblocking LOCK_EX | LOCK_NB.
            unsafe { flock(lock.as_raw_fd(), 2 | 4) != 0 }
        });
        if refused {
            return Err("Another launcher is running.".into());
        }
    }
    Ok(lock)
}
