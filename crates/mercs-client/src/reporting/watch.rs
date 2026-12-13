//! **The log's watcher** (ADR 0195), Windows: a second process of the
//! same exe, `mercs-client --log-watch`, started by a start that keeps a
//! log. The game's standard output and error go into two pipes, and the
//! watcher reads them and writes each to the console (or wherever the
//! game's output went before: a launcher's capture, a file) and to the log.
//!
//! **Why a second process, and why that one is not the game**: a thread in
//! the game could copy the pipes as well, but whatever is in a pipe when
//! the game dies at once (an access violation in a driver, a stack
//! overflow, an abort, a `TerminateProcess`) dies with it, and that is the
//! line that says what happened. The watcher outlives the game, reads the
//! pipes to their end, and sees the game's exit code, so it writes a crash
//! report for a crash no panic hook sees. The game stays the process that
//! was started: its id, its window and its exit code are what a launcher,
//! a still taken by process and `Process.Kill` already know.
//!
//! The watcher takes nothing but the pipes' read ends and a handle on the
//! game, inherited at its start; it reads no archive and opens no window,
//! and Ctrl+C goes to the game alone.

use std::ffi::c_void;
use std::io::{IsTerminal, Read, Write};
use std::os::windows::io::{FromRawHandle, RawHandle};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, mpsc};
use std::time::{Duration, Instant};

type Handle = *mut c_void;

#[repr(C)]
struct SecurityAttributes {
    length: u32,
    descriptor: *mut c_void,
    inherit: i32,
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn CreatePipe(
        read: *mut Handle,
        write: *mut Handle,
        attributes: *const SecurityAttributes,
        size: u32,
    ) -> i32;
    fn SetHandleInformation(handle: Handle, mask: u32, flags: u32) -> i32;
    fn GetCurrentProcess() -> Handle;
    fn DuplicateHandle(
        source_process: Handle,
        source: Handle,
        target_process: Handle,
        target: *mut Handle,
        access: u32,
        inherit: i32,
        options: u32,
    ) -> i32;
    fn SetStdHandle(which: u32, handle: Handle) -> i32;
    fn CloseHandle(handle: Handle) -> i32;
    fn WaitForSingleObject(handle: Handle, milliseconds: u32) -> u32;
    fn GetExitCodeProcess(process: Handle, code: *mut u32) -> i32;
    fn SetConsoleCtrlHandler(routine: *const c_void, add: i32) -> i32;
    fn GetConsoleWindow() -> Handle;
}

const STD_OUTPUT_HANDLE: u32 = -11_i32 as u32;
const STD_ERROR_HANDLE: u32 = -12_i32 as u32;
const HANDLE_FLAG_INHERIT: u32 = 0x1;
const SYNCHRONIZE: u32 = 0x0010_0000;
const PROCESS_QUERY_LIMITED_INFORMATION: u32 = 0x1000;
const INFINITE: u32 = 0xFFFF_FFFF;
const CREATE_NO_WINDOW: u32 = 0x0800_0000;
/// A pipe's buffer: a burst of lines that size goes in without the game
/// waiting on the watcher.
const PIPE_BYTES: u32 = 64 * 1024;
/// How long the watcher reads on after the game has gone, for a pipe whose
/// other end a child of the game's still holds.
const LAST_READS: Duration = Duration::from_secs(2);

/// How the watcher is started: the client's own exe with `--log-watch`
/// and the handles' description, or (in a test) the test binary running
/// one test, handed the description in the environment.
pub struct Launch {
    pub exe: PathBuf,
    pub args: Vec<String>,
    /// The variable that carries the description, where an argument
    /// cannot.
    pub spec_variable: Option<&'static str>,
}

impl Launch {
    /// The client: `mercs-client --log-watch <description>`.
    pub fn client() -> Option<Launch> {
        Some(Launch {
            exe: std::env::current_exe().ok()?,
            args: vec![super::WATCH_FLAG.to_owned()],
            spec_variable: None,
        })
    }
}

fn pipe() -> Result<(Handle, Handle), String> {
    let attributes = SecurityAttributes {
        length: std::mem::size_of::<SecurityAttributes>() as u32,
        descriptor: std::ptr::null_mut(),
        inherit: 1,
    };
    let (mut read, mut write) = (std::ptr::null_mut(), std::ptr::null_mut());
    // SAFETY: makes a pipe and writes its two handles.
    if unsafe { CreatePipe(&mut read, &mut write, &attributes, PIPE_BYTES) } == 0 {
        return Err(format!("no pipe: {}", std::io::Error::last_os_error()));
    }
    // The write end stays this process's alone, so the pipe ends when the
    // game (and what it starts) has gone.
    // SAFETY: changes one flag of a handle this process owns.
    unsafe { SetHandleInformation(write, HANDLE_FLAG_INHERIT, 0) };
    Ok((read, write))
}

fn close(handle: Handle) {
    if !handle.is_null() {
        // SAFETY: closes a handle this process owns and uses no more.
        unsafe { CloseHandle(handle) };
    }
}

/// **The game's side**: the two pipes made, the watcher started with
/// their read ends and a handle on this process, and this process's
/// standard output and error then pointed at the pipes. What the game
/// prints goes on reaching the console, through the watcher.
pub fn begin(log: &Path, launch: &Launch) -> Result<(), String> {
    let _ = std::io::stdout().flush();
    let _ = std::io::stderr().flush();
    let (out_read, out_write) = pipe()?;
    let (err_read, err_write) = match pipe() {
        Ok(pair) => pair,
        Err(error) => {
            close(out_read);
            close(out_write);
            return Err(error);
        }
    };
    let mut game = std::ptr::null_mut();
    // SAFETY: an inheritable handle on this process, for waiting on it
    // and reading its exit code.
    let duplicated = unsafe {
        DuplicateHandle(
            GetCurrentProcess(),
            GetCurrentProcess(),
            GetCurrentProcess(),
            &mut game,
            SYNCHRONIZE | PROCESS_QUERY_LIMITED_INFORMATION,
            1,
            0,
        )
    };
    let spec = format!(
        "{},{},{},{}",
        game as usize,
        out_read as usize,
        err_read as usize,
        log.display()
    );
    let spawned = if duplicated == 0 {
        Err(format!(
            "no handle on the game: {}",
            std::io::Error::last_os_error()
        ))
    } else {
        let mut command = std::process::Command::new(&launch.exe);
        command.args(&launch.args);
        match launch.spec_variable {
            Some(variable) => command.env(variable, &spec),
            None => command.arg(&spec),
        };
        command.stdin(std::process::Stdio::null());
        // With no console of the game's to share, none of its own.
        // SAFETY: asks for this process's console window, if it has one.
        if unsafe { GetConsoleWindow() }.is_null() {
            std::os::windows::process::CommandExt::creation_flags(&mut command, CREATE_NO_WINDOW);
        }
        command
            .spawn()
            .map_err(|error| format!("the watcher did not start: {error}"))
    };
    // The watcher holds its own copies now.
    close(out_read);
    close(err_read);
    close(game);
    match spawned {
        Ok(_watcher) => {
            // SAFETY: this process's standard handles, pointed at the
            // pipes' write ends, which stay open as long as it runs.
            unsafe {
                SetStdHandle(STD_OUTPUT_HANDLE, out_write);
                SetStdHandle(STD_ERROR_HANDLE, err_write);
            }
            Ok(())
        }
        Err(error) => {
            close(out_write);
            close(err_write);
            Err(error)
        }
    }
}

/// The watcher's description of what it was handed.
fn parse(spec: &str) -> Option<(usize, usize, usize, PathBuf)> {
    let mut parts = spec.splitn(4, ',');
    let mut number = || parts.next()?.trim().parse::<usize>().ok();
    let (game, out, err) = (number()?, number()?, number()?);
    let log = PathBuf::from(parts.next()?);
    (game != 0 && out != 0 && err != 0 && !log.as_os_str().is_empty())
        .then_some((game, out, err, log))
}

/// **The log as the watcher writes it**: whole lines, up to
/// [`super::MAX_LOG`] bytes, then one line that says it stops there.
struct Sink {
    file: Option<std::fs::File>,
    written: u64,
}

impl Sink {
    fn open(log: &Path) -> Sink {
        let file = std::fs::OpenOptions::new()
            .append(true)
            .create(true)
            .open(log)
            .ok();
        let written = file
            .as_ref()
            .and_then(|file| file.metadata().ok())
            .map_or(0, |meta| meta.len());
        Sink { file, written }
    }

    fn write(&mut self, bytes: &[u8]) {
        let Some(file) = &mut self.file else {
            return;
        };
        if self.written + bytes.len() as u64 > super::MAX_LOG {
            let _ = writeln!(
                file,
                "report: the log stops here, at {} MiB; the console goes on",
                super::MAX_LOG >> 20
            );
            self.file = None;
            return;
        }
        if file.write_all(bytes).is_ok() {
            self.written += bytes.len() as u64;
        } else {
            self.file = None;
        }
    }
}

/// **Text for a console** from bytes that arrive in pieces: a character
/// split between two reads waits for its end, and a byte that is no
/// UTF-8 becomes U+FFFD, since a console takes text alone.
#[derive(Default)]
pub(super) struct Utf8Carry {
    carried: Vec<u8>,
}

impl Utf8Carry {
    pub(super) fn push(&mut self, bytes: &[u8]) -> String {
        self.carried.extend_from_slice(bytes);
        let mut text = String::new();
        loop {
            match std::str::from_utf8(&self.carried) {
                Ok(whole) => {
                    text.push_str(whole);
                    self.carried.clear();
                    return text;
                }
                Err(error) => {
                    let good = error.valid_up_to();
                    // The prefix is whole UTF-8, by the error's word.
                    text.push_str(&String::from_utf8_lossy(&self.carried[..good]));
                    match error.error_len() {
                        // An unfinished character at the end: kept.
                        None => {
                            self.carried.drain(..good);
                            return text;
                        }
                        Some(bad) => {
                            text.push(char::REPLACEMENT_CHARACTER);
                            self.carried.drain(..good + bad);
                        }
                    }
                }
            }
        }
    }
}

/// One of the game's two streams: to its console as it comes, and to the
/// log a whole line at a time, so the two streams' lines never split each
/// other there.
fn relay(mut pipe: std::fs::File, errors: bool, sink: &Mutex<Sink>) {
    let terminal = if errors {
        std::io::stderr().is_terminal()
    } else {
        std::io::stdout().is_terminal()
    };
    let mut carry = Utf8Carry::default();
    let mut partial: Vec<u8> = Vec::new();
    let mut buffer = vec![0u8; PIPE_BYTES as usize];
    loop {
        let read = match pipe.read(&mut buffer) {
            Ok(0) | Err(_) => break,
            Ok(read) => read,
        };
        let chunk = &buffer[..read];
        let text;
        let shown: &[u8] = if terminal {
            text = carry.push(chunk);
            text.as_bytes()
        } else {
            chunk
        };
        if errors {
            let mut stderr = std::io::stderr().lock();
            let _ = stderr.write_all(shown).and_then(|()| stderr.flush());
        } else {
            let mut stdout = std::io::stdout().lock();
            let _ = stdout.write_all(shown).and_then(|()| stdout.flush());
        }
        partial.extend_from_slice(chunk);
        if let Some(last) = partial.iter().rposition(|&byte| byte == b'\n') {
            let lines: Vec<u8> = partial.drain(..=last).collect();
            if let Ok(mut sink) = sink.lock() {
                sink.write(&lines);
            }
        }
    }
    if !partial.is_empty() {
        partial.push(b'\n');
        if let Ok(mut sink) = sink.lock() {
            sink.write(&partial);
        }
    }
}

/// **The watcher's side**: `spec` names the game, the two pipes and the
/// log. It relays until the game has gone and the pipes are read to their
/// end, writes a crash report when the game's exit code is an exception's,
/// and leaves with 0.
pub fn run(spec: &str) -> i32 {
    let Some((game, out, err, log)) = parse(spec) else {
        let _ = writeln!(
            std::io::stderr(),
            "mercs-client: --log-watch takes the handles a start hands it, not {spec:?}"
        );
        return 2;
    };
    // Ctrl+C is the game's: this process stays to read what it printed.
    // SAFETY: ignores Ctrl+C in this process alone.
    unsafe { SetConsoleCtrlHandler(std::ptr::null(), 1) };
    let sink = Arc::new(Mutex::new(Sink::open(&log)));
    let (done, finished) = mpsc::channel();
    for (handle, errors) in [(out, false), (err, true)] {
        // SAFETY: the pipe's read end, inherited from the game and owned
        // by this process from here on.
        let pipe = unsafe { std::fs::File::from_raw_handle(handle as RawHandle) };
        let sink = Arc::clone(&sink);
        let done = done.clone();
        std::thread::spawn(move || {
            relay(pipe, errors, &sink);
            let _ = done.send(());
        });
    }
    let game = game as Handle;
    let mut code = 0u32;
    // SAFETY: waits on the inherited handle on the game, then reads its
    // exit code.
    unsafe {
        WaitForSingleObject(game, INFINITE);
        GetExitCodeProcess(game, &mut code);
        CloseHandle(game);
    }
    let deadline = Instant::now() + LAST_READS;
    for _ in 0..2 {
        if finished
            .recv_timeout(deadline.saturating_duration_since(Instant::now()))
            .is_err()
        {
            break;
        }
    }
    if let Ok(mut sink) = sink.lock() {
        sink.file = None;
    }
    if let Some(what) = exception(code) {
        super::write_hard_crash(&log, code, what);
    }
    0
}

/// **What an exit code says, where it is an exception's**: the codes a
/// crash leaves (an `NTSTATUS` of error severity), apart from the two a
/// process is ended with on purpose: Ctrl+C's, and -1, which .NET's
/// `Process.Kill` hands `TerminateProcess`.
#[must_use]
pub fn exception(code: u32) -> Option<&'static str> {
    let named = match code {
        0xC000_0005 => {
            "an access violation: a read or write of memory the process does not own, often in a graphics driver"
        }
        0xC000_00FD => "a stack overflow",
        0xC000_0409 => {
            "a fast fail: the process ended itself at once (Rust's abort, or a security check)"
        }
        0xC000_001D => "an illegal instruction",
        0xC000_0374 => "a corrupted heap",
        0xC000_0094 => "an integer divided by zero",
        0xC000_0135 => "a library the exe needs was not found",
        0xC000_0142 => "a library the exe needs did not start",
        0xC000_0602 => "a fail-fast exception",
        0x8000_0003 => "a breakpoint",
        0xE06D_7363 => "a C++ exception nothing caught",
        0xC000_013A | 0xFFFF_FFFF => return None,
        _ if code >= 0xC000_0000 => "an exception",
        _ => return None,
    };
    Some(named)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_description_reads_back_and_a_bad_one_is_refused() {
        assert_eq!(
            parse(r"12,34,56,D:\x, y\log-1.log"),
            Some((12, 34, 56, PathBuf::from(r"D:\x, y\log-1.log")))
        );
        assert_eq!(parse("12,34,56,"), None);
        assert_eq!(parse("0,34,56,a.log"), None);
        assert_eq!(parse("x,34,56,a.log"), None);
        assert_eq!(parse(""), None);
    }

    #[test]
    fn a_character_split_between_reads_waits_for_its_end() {
        let dash = "a \u{2014} b".as_bytes();
        let mut carry = Utf8Carry::default();
        let first = carry.push(&dash[..3]);
        assert_eq!(first, "a ");
        assert_eq!(carry.push(&dash[3..]), "\u{2014} b");
        assert_eq!(carry.push(&[b'x', 0xFF, b'y']), "x\u{FFFD}y");
    }

    #[test]
    fn exit_codes_that_are_crashes_are_named() {
        assert!(exception(0xC000_0005).is_some_and(|what| what.contains("access violation")));
        assert!(exception(0xC000_0409).is_some());
        assert!(exception(0xC000_1234).is_some());
        for ended in [0, 1, 2, 101, 0xC000_013A, 0xFFFF_FFFF] {
            assert_eq!(exception(ended), None, "{ended:#x}");
        }
    }
}
