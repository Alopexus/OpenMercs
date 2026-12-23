//! **The CPU's clock asked for on Android** (the android lane, 2026-11-27,
//! the phone's optimisation work). The phone's frame census found the main
//! thread doing all of the frame's CPU work at about a third of the clock
//! the phone can give it: on the 3.5 GHz cores at 1.3 GHz, the 4.21 GHz
//! prime core idle at 0.43. Android's scheduler does not know a frame is
//! due, and a thread that waits on the GPU half of each frame looks half idle
//! to it.
//!
//! Two levers, both Android's alone (elsewhere every function here does
//! nothing):
//!
//! - `MERCS_ANDROID_HINT=on` (or a target in milliseconds, `=8`): a
//!   **performance hint session** (Android's ADPF, `APerformanceHint_*` in
//!   `libandroid.so`, API 33) for the thread that calls [`frame_work`],
//!   which reports each frame's CPU work against the target, so the system
//!   raises the clock, or moves the thread to a bigger core, to meet it.
//!   `on` is a target of 16.67 ms. The functions are found with `dlsym`, so
//!   an older Android only says it has none. **Unset: 8 ms on Android** (the
//!   owner, 2026-12-23; [`DEFAULT_TARGET`]); `off` for none.
//! - `MERCS_ANDROID_CORES=7` or `4-7` or `4,5,6,7`: the calling thread kept
//!   to those cores (`sched_setaffinity`), from [`pin_this_thread`]. Off by
//!   default.

// Off Android only the tests read the levers' words.
#![cfg_attr(not(target_os = "android"), allow(dead_code))]

use std::time::Duration;

/// The hint's lever: `on`, or the target work in milliseconds.
pub const HINT_LEVER: &str = "MERCS_ANDROID_HINT";

/// The cores' lever: a list of cores and ranges.
pub const CORES_LEVER: &str = "MERCS_ANDROID_CORES";

/// The hint's target from its lever's word: `on` is a sixtieth of a second,
/// a number is milliseconds (0.5 to 100), anything else none.
fn target_of(word: Option<&str>) -> Option<Duration> {
    let word = word?.trim().to_ascii_lowercase();
    if word == "on" {
        return Some(Duration::from_secs_f64(1.0 / 60.0));
    }
    let ms: f64 = word.parse().ok()?;
    (0.5..=100.0)
        .contains(&ms)
        .then(|| Duration::from_secs_f64(ms / 1000.0))
}

/// **The target with the lever unset, on Android.** Android's governor held
/// the main thread to about half of what the fastest core gives in most
/// flights, for the whole flight. With this target all of eight 70 s flights
/// kept the fastest core, and their share of frames over 20 ms fell: `sig2scn1` 14 to 10 %,
/// the city 8.5 to 7, a staged fight 14 to 11, at the same heat
/// (`docs/perf/MALI_REMADE_WORLD.md`). A 16.67 ms target made it worse: the
/// governor takes the slack for leave to slow down.
pub const DEFAULT_TARGET: Duration = Duration::from_millis(8);

/// The hint's target a flight takes: the lever's word, or unset or blank
/// [`DEFAULT_TARGET`] where the build is Android's.
fn flight_target(word: Option<&str>, android: bool) -> Option<Duration> {
    match word.map(str::trim) {
        None | Some("") => android.then_some(DEFAULT_TARGET),
        word => target_of(word),
    }
}

/// The cores a lever's word names (`7`, `4-7`, `0,4-6`), in 0..64.
fn cores_of(word: &str) -> Vec<u32> {
    let mut cores = Vec::new();
    for part in word.split(',').map(str::trim).filter(|p| !p.is_empty()) {
        let (low, high) = part.split_once('-').unwrap_or((part, part));
        if let (Ok(low), Ok(high)) = (low.trim().parse::<u32>(), high.trim().parse::<u32>()) {
            for core in low..=high.min(63) {
                if !cores.contains(&core) {
                    cores.push(core);
                }
            }
        }
    }
    cores
}

/// **This frame's CPU work** (the frame less its waits), reported to the
/// hint session where `MERCS_ANDROID_HINT` asks for one; the session is made
/// for the calling thread at its first report.
pub fn frame_work(work: Duration) {
    #[cfg(target_os = "android")]
    android::report(work);
    #[cfg(not(target_os = "android"))]
    let _ = work;
}

/// **The calling thread kept to `MERCS_ANDROID_CORES`**, where it names any.
pub fn pin_this_thread() {
    #[cfg(target_os = "android")]
    android::pin();
}

#[cfg(target_os = "android")]
mod android {
    use super::{CORES_LEVER, HINT_LEVER, cores_of, flight_target};
    use std::cell::RefCell;
    use std::ffi::{CStr, c_void};
    use std::time::Duration;

    unsafe extern "C" {
        fn dlopen(name: *const std::ffi::c_char, flags: i32) -> *mut c_void;
        fn dlsym(handle: *mut c_void, name: *const std::ffi::c_char) -> *mut c_void;
        fn gettid() -> i32;
        fn sched_setaffinity(pid: i32, size: usize, mask: *const u64) -> i32;
    }

    type GetManager = unsafe extern "C" fn() -> *mut c_void;
    type CreateSession = unsafe extern "C" fn(*mut c_void, *const i32, usize, i64) -> *mut c_void;
    type Report = unsafe extern "C" fn(*mut c_void, i64) -> i32;

    struct Session {
        session: *mut c_void,
        report: Report,
    }

    thread_local! {
        /// `None` before the first report; `Some(None)` where there is no
        /// session to report to (the lever off, or the system has none).
        static SESSION: RefCell<Option<Option<Session>>> = const { RefCell::new(None) };
    }

    fn symbol(handle: *mut c_void, name: &CStr) -> Option<*mut c_void> {
        // SAFETY: `handle` is libandroid's from dlopen, `name` a C string.
        let found = unsafe { dlsym(handle, name.as_ptr()) };
        (!found.is_null()).then_some(found)
    }

    fn open() -> Option<Session> {
        let target = flight_target(std::env::var(HINT_LEVER).ok().as_deref(), true)?;
        // SAFETY: a library name and RTLD_NOW (2); the handle is kept for the
        // process, as libandroid is loaded already.
        let handle = unsafe { dlopen(c"libandroid.so".as_ptr(), 2) };
        if handle.is_null() {
            println!("cpu hint: libandroid.so not opened: no performance hint");
            return None;
        }
        let (Some(get), Some(create), Some(report)) = (
            symbol(handle, c"APerformanceHint_getManager"),
            symbol(handle, c"APerformanceHint_createSession"),
            symbol(handle, c"APerformanceHint_reportActualWorkDuration"),
        ) else {
            println!("cpu hint: this Android has no APerformanceHint (API 33): none asked");
            return None;
        };
        // SAFETY: the symbols are the NDK's functions of these signatures.
        let (get, create, report) = unsafe {
            (
                std::mem::transmute::<*mut c_void, GetManager>(get),
                std::mem::transmute::<*mut c_void, CreateSession>(create),
                std::mem::transmute::<*mut c_void, Report>(report),
            )
        };
        // SAFETY: as documented: a manager, then a session for this thread.
        let manager = unsafe { get() };
        let tid = unsafe { gettid() };
        let nanos = i64::try_from(target.as_nanos()).unwrap_or(i64::MAX);
        let session = if manager.is_null() {
            std::ptr::null_mut()
        } else {
            unsafe { create(manager, &tid, 1, nanos) }
        };
        if session.is_null() {
            println!("cpu hint: no performance hint session (the system refused one)");
            return None;
        }
        println!(
            "cpu hint: a performance hint session for thread {tid}, each frame's CPU work against {:.2} ms ({HINT_LEVER})",
            target.as_secs_f64() * 1000.0
        );
        Some(Session { session, report })
    }

    pub(super) fn report(work: Duration) {
        SESSION.with(|cell| {
            let mut cell = cell.borrow_mut();
            let session = cell.get_or_insert_with(open);
            if let Some(s) = session {
                let nanos = i64::try_from(work.as_nanos()).unwrap_or(i64::MAX).max(1);
                // SAFETY: the session made by `open`, never closed.
                unsafe { (s.report)(s.session, nanos) };
            }
        });
    }

    pub(super) fn pin() {
        let Ok(word) = std::env::var(CORES_LEVER) else {
            return;
        };
        let cores = cores_of(&word);
        if cores.is_empty() {
            println!("cpu hint: {CORES_LEVER}={word} names no cores");
            return;
        }
        let mask = cores.iter().fold(0u64, |m, c| m | (1 << c));
        // SAFETY: this thread (0), a one-word mask.
        let result = unsafe { sched_setaffinity(0, std::mem::size_of::<u64>(), &mask) };
        // SAFETY: as above.
        let tid = unsafe { gettid() };
        println!(
            "cpu hint: thread {tid} kept to cores {cores:?} ({CORES_LEVER}): {}",
            if result == 0 { "done" } else { "refused" }
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `on` is a sixtieth, a number is milliseconds inside 0.5..=100, and
    /// anything else asks for no hint.
    #[test]
    fn the_hints_target_from_its_word() {
        assert_eq!(target_of(None), None);
        assert_eq!(target_of(Some("off")), None);
        assert_eq!(
            target_of(Some("ON")),
            Some(Duration::from_secs_f64(1.0 / 60.0))
        );
        assert_eq!(target_of(Some("8")), Some(Duration::from_millis(8)));
        assert_eq!(target_of(Some("0.1")), None);
        assert_eq!(target_of(Some("500")), None);
    }

    /// Unset is the default on Android and nothing elsewhere; a word is its
    /// own anywhere, `off` among them.
    #[test]
    fn a_flight_on_android_asks_for_eight_milliseconds_unless_told() {
        for word in [None, Some(""), Some("  ")] {
            assert_eq!(flight_target(word, true), Some(DEFAULT_TARGET), "{word:?}");
            assert_eq!(flight_target(word, false), None, "{word:?}");
        }
        assert_eq!(flight_target(Some("off"), true), None);
        assert_eq!(
            flight_target(Some("12"), true),
            Some(Duration::from_millis(12))
        );
    }

    /// Single cores, ranges and lists, each core once.
    #[test]
    fn the_cores_from_their_word() {
        assert_eq!(cores_of("7"), vec![7]);
        assert_eq!(cores_of("4-7"), vec![4, 5, 6, 7]);
        assert_eq!(cores_of("0, 4-5,5"), vec![0, 4, 5]);
        assert!(cores_of("x").is_empty());
    }
}
