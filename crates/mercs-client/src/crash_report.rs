//! **A crash reaches Windows Error Reporting whoever started the client.**
//!
//! A process inherits its error mode from the one that started it, and Git
//! Bash (MSYS) starts everything with `SEM_NOGPFAULTERRORBOX` set. With that
//! flag an unhandled exception ends the process without Windows Error
//! Reporting seeing it: no Application Error event and no LocalDumps
//! minidump. The launch crash of wave 2 (about one self-test in 15-20, seen
//! as exit 139, Bash's number for an access violation) left no event in the
//! Application log, and a LocalDumps trial started from Bash could never
//! have written one. Measured on 2026-10-03 with a one-line crasher named
//! `mercs-client.exe`: from Bash, error mode `0x3` and no dump; from
//! PowerShell, a dump; from Bash after clearing the flag, a dump.
//!
//! So the client clears the flag first thing. It changes nothing while
//! nothing crashes; a crash is then reported as it is when the owner starts
//! the client from Explorer.

/// Clear `SEM_NOGPFAULTERRORBOX` from this process's error mode, keeping
/// the rest. Returns the mode it found.
#[cfg(windows)]
pub fn let_windows_see_a_crash() -> u32 {
    const SEM_NOGPFAULTERRORBOX: u32 = 0x0002;
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetErrorMode() -> u32;
        fn SetErrorMode(mode: u32) -> u32;
    }
    // SAFETY: both read or set this process's error mode, nothing else.
    unsafe {
        let found = GetErrorMode();
        SetErrorMode(found & !SEM_NOGPFAULTERRORBOX);
        found
    }
}

#[cfg(not(windows))]
pub fn let_windows_see_a_crash() -> u32 {
    0
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetErrorMode() -> u32;
    }

    #[test]
    fn the_flag_that_hides_a_crash_is_cleared_and_the_rest_kept() {
        let found = let_windows_see_a_crash();
        // SAFETY: reads this process's error mode.
        let now = unsafe { GetErrorMode() };
        assert_eq!(now & 0x0002, 0, "SEM_NOGPFAULTERRORBOX is clear");
        assert_eq!(now, found & !0x0002, "the other flags are kept");
    }
}
