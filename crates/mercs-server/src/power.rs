//! **The process asks Windows not to throttle it** (ADR 0175, round ten's
//! lane power-throttle), behind `MERCS_POWER_THROTTLE`, for the client and
//! the dedicated server alike (the client depends on this crate already;
//! this crate has `windows-sys`).
//!
//! The R2's desk census (the GTX 960's i7-6700T) found the Balanced power
//! plan behind its slow CPU frames: frames with more than 16.7 ms of CPU
//! work fell from about 6.5% under Balanced to 0.1% under High
//! performance, the median unchanged. Changing the plan is the machine's
//! business, not the game's; these are the requests a process may make of
//! Windows for itself, without administrator rights:
//!
//! - **HighQoS** (`qos`): `SetProcessInformation(ProcessPowerThrottling)`
//!   with `PROCESS_POWER_THROTTLING_EXECUTION_SPEED` in the control mask
//!   and out of the state mask, Microsoft's documented way of tagging a
//!   process HighQoS, so Windows never takes it for background work
//!   (Medium when its window is visible but not in focus, Low when hidden,
//!   EcoQoS) whatever its window does.
//! - **MMCSS's Games task for the frame thread** (`mmcss`):
//!   `AvSetMmThreadCharacteristicsW("Games")` on the thread that calls
//!   [`ask_at_start`], the client's main thread, which steps, draws and
//!   presents every frame. MMCSS raises its priority while the game is in
//!   the foreground and tags multimedia threads with its own QoS levels.
//!   The server joins no task: it has no frame thread.
//! - `on`: both. `off` (the default, and the lever unset): nothing asked,
//!   nothing printed, today's behaviour.
//!
//! Left out, with the reasons in the ADR: `SetThreadInformation` (the
//! process's tag covers its threads), `timeBeginPeriod` and the
//! timer-resolution flag (the client paces by the swap chain's present,
//! the server by `std::thread::sleep`, which Rust runs on a
//! high-resolution waitable timer), and `PowerSetRequest` (it keeps the
//! machine and the display awake; it does not touch the processor's
//! frequency or its parked cores).
//!
//! Elsewhere it is compiled out: the lever's line says there is nothing
//! to ask on this platform.

/// The lever's name.
pub const LEVER: &str = "MERCS_POWER_THROTTLE";

/// **What the lever asks for.**
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ask {
    /// Nothing asked (the default).
    Off,
    /// The process tagged HighQoS.
    Qos,
    /// The frame thread in MMCSS's Games task.
    Mmcss,
    /// Both.
    On,
}

impl Ask {
    /// The lever's word: `off` (or unset or empty), `on`, `qos` or
    /// `mmcss`, in any case; another word is refused with a line saying
    /// so.
    ///
    /// # Errors
    /// The line when the word is none of the four.
    pub fn parse(value: Option<&str>) -> Result<Self, String> {
        let Some(value) = value else {
            return Ok(Self::Off);
        };
        match value.trim().to_ascii_lowercase().as_str() {
            "" | "off" => Ok(Self::Off),
            "on" => Ok(Self::On),
            "qos" => Ok(Self::Qos),
            "mmcss" => Ok(Self::Mmcss),
            _ => Err(format!(
                "{LEVER}={value:?} is not off, on, qos or mmcss: nothing asked of Windows"
            )),
        }
    }

    /// Whether the process is tagged HighQoS.
    #[must_use]
    pub fn high_qos(self) -> bool {
        matches!(self, Self::On | Self::Qos)
    }

    /// Whether the frame thread joins MMCSS's Games task.
    #[must_use]
    pub fn games_task(self) -> bool {
        matches!(self, Self::On | Self::Mmcss)
    }

    /// The lever's word for this ask.
    #[must_use]
    pub fn word(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::On => "on",
            Self::Qos => "qos",
            Self::Mmcss => "mmcss",
        }
    }
}

/// **What was asked at the start**: the line to print once (`None` when
/// the lever is unset: nothing asked, nothing said), and the frame
/// thread's place in MMCSS's Games task, which the caller keeps for as
/// long as the thread should hold it (dropping it leaves the task).
pub struct Asked {
    pub line: Option<String>,
    pub games: Option<GamesTask>,
}

/// **Read the lever and ask what it says**, from the thread whose frames
/// matter (`frame_thread`: the client's main thread; the server passes
/// `false` and joins no task).
#[must_use]
pub fn ask_at_start(frame_thread: bool) -> Asked {
    let value = std::env::var(LEVER).ok();
    ask(value.as_deref(), frame_thread)
}

/// [`ask_at_start`] for a given lever value (`None`: unset).
#[must_use]
pub fn ask(value: Option<&str>, frame_thread: bool) -> Asked {
    let Some(word) = value else {
        return Asked {
            line: None,
            games: None,
        };
    };
    let ask = match Ask::parse(Some(word)) {
        Ok(ask) => ask,
        Err(line) => {
            return Asked {
                line: Some(format!("power: {line}")),
                games: None,
            };
        }
    };
    let head = format!("power: {LEVER}={}", ask.word());
    if ask == Ask::Off {
        return Asked {
            line: Some(format!("{head}: nothing asked of Windows")),
            games: None,
        };
    }
    if !cfg!(windows) {
        return Asked {
            line: Some(format!(
                "{head}: nothing to ask on this platform (Windows only, ADR 0175)"
            )),
            games: None,
        };
    }
    let mut parts = Vec::new();
    if ask.high_qos() {
        parts.push(match high_qos() {
            Ok(Some((control, state))) => format!(
                "the process tagged HighQoS (execution-speed throttling off): accepted, read back control {control:#x} state {state:#x}"
            ),
            Ok(None) => "the process tagged HighQoS (execution-speed throttling off): accepted, not read back".to_owned(),
            Err(error) => format!(
                "the process tagged HighQoS (execution-speed throttling off): refused, {error}"
            ),
        });
    }
    let mut games = None;
    if ask.games_task() {
        if frame_thread {
            parts.push(match join_games_task() {
                Ok(task) => {
                    let line = format!(
                        "the frame thread in MMCSS's Games task: accepted, task index {}",
                        task.index
                    );
                    games = Some(task);
                    line
                }
                Err(error) => format!("the frame thread in MMCSS's Games task: refused, {error}"),
            });
        } else {
            parts.push("MMCSS's Games task: not asked here (no frame thread)".to_owned());
        }
    }
    Asked {
        line: Some(format!("{head}: {}", parts.join("; "))),
        games,
    }
}

/// **The process tagged HighQoS**: execution-speed throttling turned off
/// for the process, and what Windows then says of it (`Some((control,
/// state))` when it answers `GetProcessInformation`: the request took
/// when the control mask holds `PROCESS_POWER_THROTTLING_EXECUTION_SPEED`
/// and the state mask does not).
///
/// # Errors
/// Windows' error code when it refuses, or the platform when it is not
/// Windows.
#[cfg(windows)]
pub fn high_qos() -> Result<Option<(u32, u32)>, String> {
    use windows_sys::Win32::System::Threading::{
        PROCESS_POWER_THROTTLING_CURRENT_VERSION, PROCESS_POWER_THROTTLING_EXECUTION_SPEED,
        PROCESS_POWER_THROTTLING_STATE,
    };
    set_process_throttling(PROCESS_POWER_THROTTLING_STATE {
        Version: PROCESS_POWER_THROTTLING_CURRENT_VERSION,
        ControlMask: PROCESS_POWER_THROTTLING_EXECUTION_SPEED,
        StateMask: 0,
    })?;
    Ok(process_throttling())
}

/// Not Windows: nothing to ask.
///
/// # Errors
/// Always: the platform has no such request.
#[cfg(not(windows))]
pub fn high_qos() -> Result<Option<(u32, u32)>, String> {
    Err("not on this platform".to_owned())
}

/// **The process's throttling given back to Windows' own heuristics**
/// (both masks clear), as before any request: the tests' way back.
///
/// # Errors
/// Windows' error code when it refuses, or the platform when it is not
/// Windows.
#[cfg(windows)]
pub fn let_windows_decide() -> Result<(), String> {
    use windows_sys::Win32::System::Threading::{
        PROCESS_POWER_THROTTLING_CURRENT_VERSION, PROCESS_POWER_THROTTLING_STATE,
    };
    set_process_throttling(PROCESS_POWER_THROTTLING_STATE {
        Version: PROCESS_POWER_THROTTLING_CURRENT_VERSION,
        ControlMask: 0,
        StateMask: 0,
    })
}

/// Not Windows: nothing to give back.
///
/// # Errors
/// Always: the platform has no such request.
#[cfg(not(windows))]
pub fn let_windows_decide() -> Result<(), String> {
    Err("not on this platform".to_owned())
}

#[cfg(windows)]
fn set_process_throttling(
    state: windows_sys::Win32::System::Threading::PROCESS_POWER_THROTTLING_STATE,
) -> Result<(), String> {
    use windows_sys::Win32::Foundation::GetLastError;
    use windows_sys::Win32::System::Threading::{
        GetCurrentProcess, PROCESS_POWER_THROTTLING_STATE, ProcessPowerThrottling,
        SetProcessInformation,
    };
    // SAFETY: the pseudo-handle of this process (full access) and a
    // pointer to a live structure of the size given.
    let ok = unsafe {
        SetProcessInformation(
            GetCurrentProcess(),
            ProcessPowerThrottling,
            std::ptr::from_ref(&state).cast(),
            std::mem::size_of::<PROCESS_POWER_THROTTLING_STATE>() as u32,
        )
    };
    if ok == 0 {
        // SAFETY: reads this thread's last error, nothing else.
        return Err(format!("error {}", unsafe { GetLastError() }));
    }
    Ok(())
}

/// **What Windows says of this process's throttling**: `(control,
/// state)`, or `None` when it does not answer (`GetProcessInformation`
/// gives `ProcessPowerThrottling` from Windows 11).
#[cfg(windows)]
#[must_use]
pub fn process_throttling() -> Option<(u32, u32)> {
    use windows_sys::Win32::System::Threading::{
        GetCurrentProcess, GetProcessInformation, PROCESS_POWER_THROTTLING_CURRENT_VERSION,
        PROCESS_POWER_THROTTLING_STATE, ProcessPowerThrottling,
    };
    let mut state = PROCESS_POWER_THROTTLING_STATE {
        Version: PROCESS_POWER_THROTTLING_CURRENT_VERSION,
        ControlMask: 0,
        StateMask: 0,
    };
    // SAFETY: the pseudo-handle of this process and a pointer to a live
    // structure of the size given, which Windows fills.
    let ok = unsafe {
        GetProcessInformation(
            GetCurrentProcess(),
            ProcessPowerThrottling,
            std::ptr::from_mut(&mut state).cast(),
            std::mem::size_of::<PROCESS_POWER_THROTTLING_STATE>() as u32,
        )
    };
    (ok != 0).then_some((state.ControlMask, state.StateMask))
}

/// Not Windows: nothing to say.
#[cfg(not(windows))]
#[must_use]
pub fn process_throttling() -> Option<(u32, u32)> {
    None
}

/// **A thread's place in MMCSS's Games task**: the thread leaves the task
/// when this drops, on the thread that joined it (it is not `Send`).
pub struct GamesTask {
    /// MMCSS's index for the task.
    pub index: u32,
    #[cfg(windows)]
    handle: windows_sys::Win32::Foundation::HANDLE,
}

impl Drop for GamesTask {
    fn drop(&mut self) {
        #[cfg(windows)]
        {
            // SAFETY: the handle AvSetMmThreadCharacteristicsW gave this
            // thread, reverted once, on the same thread (the guard is not
            // Send: a raw handle).
            unsafe {
                windows_sys::Win32::System::Threading::AvRevertMmThreadCharacteristics(self.handle);
            }
        }
    }
}

/// **The calling thread joins MMCSS's Games task.**
///
/// # Errors
/// Windows' error code when MMCSS refuses (its service stopped, the task
/// missing from the registry), or the platform when it is not Windows.
#[cfg(windows)]
pub fn join_games_task() -> Result<GamesTask, String> {
    use windows_sys::Win32::Foundation::GetLastError;
    use windows_sys::Win32::System::Threading::AvSetMmThreadCharacteristicsW;
    let name: Vec<u16> = "Games".encode_utf16().chain(std::iter::once(0)).collect();
    let mut index = 0u32;
    // SAFETY: a NUL-terminated UTF-16 name that outlives the call, and the
    // index MMCSS fills (0 on the first call, as its documentation asks).
    let handle = unsafe { AvSetMmThreadCharacteristicsW(name.as_ptr(), &raw mut index) };
    if handle.is_null() {
        // SAFETY: reads this thread's last error, nothing else.
        return Err(format!("error {}", unsafe { GetLastError() }));
    }
    Ok(GamesTask { index, handle })
}

/// Not Windows: no MMCSS.
///
/// # Errors
/// Always: the platform has no such service.
#[cfg(not(windows))]
pub fn join_games_task() -> Result<GamesTask, String> {
    Err("not on this platform".to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The lever's four words in any case and with spaces, unset and empty
    /// as off, and another word refused.
    #[test]
    fn the_levers_words() {
        assert_eq!(Ask::parse(None), Ok(Ask::Off));
        assert_eq!(Ask::parse(Some("")), Ok(Ask::Off));
        assert_eq!(Ask::parse(Some("off")), Ok(Ask::Off));
        assert_eq!(Ask::parse(Some(" ON ")), Ok(Ask::On));
        assert_eq!(Ask::parse(Some("qos")), Ok(Ask::Qos));
        assert_eq!(Ask::parse(Some("MMCSS")), Ok(Ask::Mmcss));
        assert!(Ask::parse(Some("1")).is_err());
        assert!(Ask::parse(Some("high")).is_err());
        assert!(Ask::On.high_qos() && Ask::On.games_task());
        assert!(Ask::Qos.high_qos() && !Ask::Qos.games_task());
        assert!(!Ask::Mmcss.high_qos() && Ask::Mmcss.games_task());
        assert!(!Ask::Off.high_qos() && !Ask::Off.games_task());
    }

    /// Unset: nothing asked and nothing said (today's behaviour); `off`
    /// says so; another word says it was refused and asks nothing.
    #[test]
    fn off_asks_nothing() {
        let unset = ask(None, true);
        assert!(unset.line.is_none() && unset.games.is_none());
        let off = ask(Some("off"), true);
        assert_eq!(
            off.line.as_deref(),
            Some("power: MERCS_POWER_THROTTLE=off: nothing asked of Windows")
        );
        assert!(off.games.is_none());
        let wrong = ask(Some("fast"), true);
        assert!(
            wrong
                .line
                .as_deref()
                .is_some_and(|l| l.contains("is not off, on, qos or mmcss"))
        );
        assert!(wrong.games.is_none());
    }

    /// **The requests on this PC**: Windows accepts the HighQoS tag and
    /// reads it back (execution speed in the control mask, out of the
    /// state mask), and MMCSS takes the thread into its Games task. Each
    /// changes only this test process's own throttling and this thread's
    /// scheduling; both are given back at the end.
    #[cfg(windows)]
    #[test]
    fn windows_accepts_the_requests() {
        use windows_sys::Win32::System::Threading::PROCESS_POWER_THROTTLING_EXECUTION_SPEED;
        let read = high_qos().expect("Windows accepts the HighQoS tag");
        println!("HighQoS read back: {read:?}");
        let (control, state) = read.expect("Windows 11 reads the process's throttling back");
        assert_eq!(
            control & PROCESS_POWER_THROTTLING_EXECUTION_SPEED,
            PROCESS_POWER_THROTTLING_EXECUTION_SPEED
        );
        assert_eq!(state & PROCESS_POWER_THROTTLING_EXECUTION_SPEED, 0);
        let task = join_games_task().expect("MMCSS takes the thread into its Games task");
        println!("Games task index {}", task.index);
        drop(task);
        let asked = ask(Some("on"), true);
        let line = asked.line.expect("a line");
        println!("{line}");
        assert!(
            line.contains("HighQoS (execution-speed throttling off): accepted"),
            "{line}"
        );
        assert!(line.contains("Games task: accepted"), "{line}");
        assert!(asked.games.is_some());
        drop(asked.games);
        let server = ask(Some("on"), false);
        assert!(server.games.is_none());
        assert!(
            server
                .line
                .is_some_and(|l| l.contains("not asked here (no frame thread)"))
        );
        let_windows_decide().expect("the throttling given back");
        assert_eq!(process_throttling().map(|(control, _)| control), Some(0));
    }

    /// Elsewhere the lever only says there is nothing to ask.
    #[cfg(not(windows))]
    #[test]
    fn nothing_to_ask_elsewhere() {
        let asked = ask(Some("on"), true);
        assert!(asked.games.is_none());
        assert!(
            asked
                .line
                .is_some_and(|l| l.contains("nothing to ask on this platform"))
        );
    }
}
