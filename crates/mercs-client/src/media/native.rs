use std::{
    io::{Read, Write},
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::{
        Arc, Mutex,
        mpsc::{self, Receiver},
    },
};

#[derive(Clone, Debug)]
pub struct Info {
    pub width: u32,
    pub height: u32,
    pub frames: u32,
    pub micros: u32,
    pub scale: u32,
    pub audio: [[u32; 3]; 7],
}
pub struct Frame {
    pub palette: Vec<u8>,
    pub indices: Vec<u8>,
    pub audio: [Vec<u8>; 7],
}
pub enum Event {
    Info(Info),
    Frame(Frame),
    End,
    Error(String),
}
pub struct Worker {
    pub events: Option<Receiver<Event>>,
    child: Arc<Mutex<Child>>,
}
pub fn helper() -> PathBuf {
    if let Some(path) = std::env::var_os("MERCS_SMACKER_HELPER") {
        return path.into();
    }
    let adjacent = std::env::current_exe()
        .unwrap_or_default()
        .with_file_name(if cfg!(windows) {
            "mercs-smacker.exe"
        } else {
            "mercs-smacker"
        });
    if option_env!("OPENMERCS_PACKAGED").is_some() || adjacent.is_file() {
        adjacent
    } else {
        PathBuf::from(env!("MERCS_BUILT_SMACKER"))
    }
}
fn word(r: &mut impl Read) -> Result<u32, String> {
    let mut b = [0; 4];
    r.read_exact(&mut b)
        .map_err(|_| "Video decoder stopped or rejected this clip".to_owned())?;
    Ok(u32::from_le_bytes(b))
}
pub fn info(r: &mut impl Read) -> Result<Info, String> {
    let mut magic = [0; 4];
    r.read_exact(&mut magic).map_err(|e| e.to_string())?;
    if &magic != b"OMV1" {
        return Err("Unsupported video helper protocol".into());
    }
    let mut i = Info {
        width: word(r)?,
        height: word(r)?,
        frames: word(r)?,
        micros: word(r)?,
        scale: word(r)?,
        audio: [[0; 3]; 7],
    };
    if i.width == 0
        || i.height == 0
        || i.width > 2048
        || i.height > 2048
        || i.frames == 0
        || i.frames > 100000
        || !(1000..=10000000).contains(&i.micros)
        || i.scale > 2
    {
        return Err("Video dimensions/timing exceed playback limits".into());
    }
    for a in &mut i.audio {
        for v in a.iter_mut() {
            *v = word(r)?;
        }
        if a[0] != 0 && (a[0] > 192000 || !(1..=2).contains(&a[1]) || ![8, 16].contains(&a[2])) {
            return Err("Unsupported movie audio".into());
        }
    }
    Ok(i)
}
pub fn frame(r: &mut impl Read, i: &Info) -> Result<Frame, String> {
    let mut f = Frame {
        palette: vec![0; 768],
        indices: vec![0; (i.width * i.height) as usize],
        audio: std::array::from_fn(|_| Vec::new()),
    };
    r.read_exact(&mut f.palette)
        .and_then(|()| r.read_exact(&mut f.indices))
        .map_err(|e| e.to_string())?;
    let mut total = 0;
    for (t, a) in f.audio.iter_mut().enumerate() {
        let n = word(r)? as usize;
        total += n;
        if total > 8 * 1024 * 1024 || (n > 0 && i.audio[t][0] == 0) {
            return Err("Movie PCM block exceeds limits".into());
        }
        a.resize(n, 0);
        r.read_exact(a).map_err(|e| e.to_string())?;
    }
    Ok(f)
}
impl Worker {
    pub fn open(path: &Path) -> Result<Self, String> {
        let file = std::fs::File::open(path).map_err(|e| format!("Cannot open video: {e}"))?;
        let n = file.metadata().map_err(|e| e.to_string())?.len();
        if !(104..=64 * 1024 * 1024).contains(&n) {
            return Err("Video file exceeds playback limits".into());
        }
        let mut cmd = Command::new(helper());
        cmd.stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x08000000);
        }
        let mut child = cmd
            .spawn()
            .map_err(|e| format!("Native video helper unavailable: {e}"))?;
        let mut input = child.stdin.take().unwrap();
        let mut output = std::io::BufReader::new(child.stdout.take().unwrap());
        let child = Arc::new(Mutex::new(child));
        let handle = child.clone();
        let (tx, rx) = mpsc::sync_channel(2);
        std::thread::spawn(move || {
            let result = (|| -> Result<(), String> {
                input
                    .write_all(&(n as u32).to_le_bytes())
                    .map_err(|e| e.to_string())?;
                let copied =
                    std::io::copy(&mut file.take(n), &mut input).map_err(|e| e.to_string())?;
                drop(input);
                if copied != n {
                    return Err("Video changed while opening".into());
                }
                let i = info(&mut output)?;
                tx.send(Event::Info(i.clone())).map_err(|e| e.to_string())?;
                for _ in 0..i.frames {
                    tx.send(Event::Frame(frame(&mut output, &i)?))
                        .map_err(|e| e.to_string())?;
                }
                tx.send(Event::End).map_err(|e| e.to_string())?;
                Ok(())
            })();
            if let Err(error) = result {
                let _ = tx.send(Event::Error(error));
            }
            let mut child = handle.lock().unwrap_or_else(|e| e.into_inner());
            let _ = child.kill();
            let _ = child.wait();
        });
        Ok(Self {
            events: Some(rx),
            child,
        })
    }
    pub fn receive(&self) -> Option<Event> {
        self.events.as_ref()?.try_recv().ok()
    }
    #[cfg(test)]
    pub fn wait(&self) -> Result<Event, String> {
        self.events
            .as_ref()
            .unwrap()
            .recv_timeout(std::time::Duration::from_secs(10))
            .map_err(|e| e.to_string())
    }
}
impl Drop for Worker {
    fn drop(&mut self) {
        self.events.take();
        let _ = self.child.lock().unwrap_or_else(|e| e.into_inner()).kill();
    }
}

pub fn resolve(root: &Path, name: &str) -> Result<PathBuf, String> {
    if name.is_empty()
        || !name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
    {
        return Err("No authored video reference".into());
    }
    let wanted = format!("{name}.smk");
    let mut matches = Vec::new();
    for (index, entry) in std::fs::read_dir(root)
        .map_err(|_| "Video folder unavailable; briefing text remains available".to_owned())?
        .take(4097)
        .enumerate()
    {
        if index == 4096 {
            return Err("Video folder contains too many entries".into());
        }
        let entry = entry.map_err(|e| e.to_string())?;
        if entry
            .file_name()
            .to_string_lossy()
            .eq_ignore_ascii_case(&wanted)
            && entry.file_type().map_err(|e| e.to_string())?.is_file()
        {
            matches.push(entry.path());
        }
    }
    choose_alias(matches)
}
pub(super) fn choose_alias(mut matches: Vec<PathBuf>) -> Result<PathBuf, String> {
    matches.sort();
    match matches.len() {
        0 => Err("No video for this briefing; read the mission orders".into()),
        1 => Ok(matches.remove(0)),
        _ => {
            let bounded = |path: &Path| -> Result<Vec<u8>, String> {
                let mut bytes = Vec::new();
                std::fs::File::open(path)
                    .map_err(|e| e.to_string())?
                    .take(64 * 1024 * 1024 + 1)
                    .read_to_end(&mut bytes)
                    .map_err(|e| e.to_string())?;
                if bytes.len() > 64 * 1024 * 1024 {
                    return Err("Oversized video alias".into());
                }
                Ok(bytes)
            };
            let first = bounded(&matches[0])?;
            for path in &matches[1..] {
                if bounded(path)? != first {
                    return Err("Conflicting video aliases; keep one source clip".into());
                }
            }
            Ok(matches.remove(0))
        }
    }
}
