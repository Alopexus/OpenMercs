//! **Every wait the client and the VR crate make on the GPU ends by a
//! deadline.** One home for both (the client reaches it as
//! `hardware::gpu_wait`, which re-exports this module): the two had each
//! carried a copy of it, the client's with one watchdog thread for every
//! wait, this crate's with a thread a wait.
//!
//! `wgpu` 26's `Device::poll(PollType::Wait)` takes no timeout. `wgpu-core`
//! gives up inside it after 60 s, but only when the driver's own wait
//! returns, and a call into a driver that has stopped answering need not
//! return at all; the same holds for bringing a device up and tearing one
//! down. On 2026-10-03 (wave 2, stage A) one test binary held that way kept
//! every other client on the machine from bringing up its device for 25
//! minutes, and a self-test printed `selftest: ok` and never exited.
//!
//! So each wait is [`bounded`]: it runs where it always ran, on the caller's
//! thread, with a watchdog armed for [`deadline`]. A wait that returns in
//! time disarms it and nothing else happens; the cost is a lock and a
//! notify. Past the deadline the watchdog says what was waited for and
//! [`give_up`] ends the process: an exit releases the GPU for every other
//! process on the machine, where a wait that spins holds it. The thread
//! that is stuck cannot be made to return, so ending the process is the
//! one way out that is sure. Nothing here changes a frame, and nothing moves
//! to another thread: a swapchain that needs the window's thread to answer
//! still has it.
//!
//! `MERCS_GPU_DEADLINE=<seconds>` moves the deadline; 30 s by default, under
//! `wgpu-core`'s own 60, and a device's bring-up and its teardown get twice
//! it ([`bring_up_deadline`]), since a cold shader cache compiles there.

use std::future::Future;
use std::sync::mpsc::{self, RecvTimeoutError};
use std::sync::{Condvar, Mutex, MutexGuard, OnceLock};
use std::time::{Duration, Instant};

/// The environment variable that moves the deadline, in seconds.
pub const DEADLINE_ENV: &str = "MERCS_GPU_DEADLINE";

/// How long a wait on the GPU may take before the client gives up on it.
pub const DEFAULT_DEADLINE: Duration = Duration::from_secs(30);

/// The process's exit status when it gives up on the GPU.
pub const STALLED_EXIT: i32 = 3;

/// The deadline: [`DEADLINE_ENV`] when it names a positive number of
/// seconds, else [`DEFAULT_DEADLINE`].
#[must_use]
pub fn deadline() -> Duration {
    deadline_of(std::env::var(DEADLINE_ENV).ok().as_deref())
}

/// The deadline for a device's bring-up and its teardown: twice
/// [`deadline`].
#[must_use]
pub fn bring_up_deadline() -> Duration {
    deadline().saturating_mul(2)
}

fn deadline_of(value: Option<&str>) -> Duration {
    value
        .and_then(|value| value.trim().parse::<f64>().ok())
        .filter(|seconds| seconds.is_finite() && *seconds > 0.0)
        .and_then(|seconds| Duration::try_from_secs_f64(seconds).ok())
        .unwrap_or(DEFAULT_DEADLINE)
}

/// A wait that reached its deadline: what it was waiting for, and how long
/// it was given.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stalled {
    pub what: String,
    pub limit: Duration,
}

impl std::fmt::Display for Stalled {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "the GPU did not answer within ")?;
        if self.limit < Duration::from_secs(1) {
            write!(f, "{} ms", self.limit.as_millis())?;
        } else {
            write!(f, "{:.1} s", self.limit.as_secs_f64())?;
        }
        write!(f, " while {}", self.what)
    }
}

/// One armed wait: its key, when it is due, and what to say if it is not
/// back by then.
struct Armed {
    key: u64,
    due: Instant,
    stalled: Stalled,
}

#[derive(Default)]
struct Watch {
    armed: Vec<Armed>,
    next_key: u64,
}

/// The armed wait due first, if it is due by `now`.
fn overdue(armed: &[Armed], now: Instant) -> Option<&Armed> {
    armed
        .iter()
        .min_by_key(|armed| armed.due)
        .filter(|armed| armed.due <= now)
}

fn lock(watch: &Mutex<Watch>) -> MutexGuard<'_, Watch> {
    watch
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// The watch, and its thread, started on the first wait. The thread sleeps
/// until the earliest armed wait is due, and gives up if it still is.
fn watch() -> &'static (Mutex<Watch>, Condvar) {
    static WATCH: OnceLock<(Mutex<Watch>, Condvar)> = OnceLock::new();
    static STARTED: OnceLock<()> = OnceLock::new();
    let shared = WATCH.get_or_init(|| (Mutex::new(Watch::default()), Condvar::new()));
    STARTED.get_or_init(|| {
        std::thread::Builder::new()
            .name("gpu-watchdog".into())
            .spawn(|| watchdog(WATCH.get().expect("the watch is made first")))
            .expect("the GPU watchdog starts");
    });
    shared
}

fn watchdog((watch, woken): &(Mutex<Watch>, Condvar)) {
    let mut held = lock(watch);
    loop {
        let now = Instant::now();
        if let Some(armed) = overdue(&held.armed, now) {
            let stalled = armed.stalled.clone();
            drop(held);
            give_up(&stalled);
        }
        held = match held.armed.iter().map(|armed| armed.due).min() {
            None => woken
                .wait(held)
                .unwrap_or_else(std::sync::PoisonError::into_inner),
            Some(due) => {
                woken
                    .wait_timeout(held, due.saturating_duration_since(now))
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .0
            }
        };
    }
}

/// An armed wait; dropping it, on return or on a panic, disarms it.
struct Disarm(u64);

impl Drop for Disarm {
    fn drop(&mut self) {
        let (watch, _) = watch();
        lock(watch).armed.retain(|armed| armed.key != self.0);
    }
}

fn arm(what: &str, limit: Duration) -> Disarm {
    let (watch, woken) = watch();
    let mut held = lock(watch);
    let key = held.next_key;
    held.next_key += 1;
    let due = Instant::now() + limit;
    let earliest = held.armed.iter().all(|armed| due < armed.due);
    held.armed.push(Armed {
        key,
        due,
        stalled: Stalled {
            what: what.to_string(),
            limit,
        },
    });
    drop(held);
    if earliest {
        woken.notify_one();
    }
    Disarm(key)
}

/// **Run `work` here, with the watchdog armed for `limit`.** It returns what
/// `work` returns; if `work` is not back by the deadline the process ends
/// at [`give_up`], saying `what` was being waited for.
pub fn bounded<T>(what: &str, limit: Duration, work: impl FnOnce() -> T) -> T {
    let _armed = arm(what, limit);
    work()
}

/// **Drive a `wgpu` future to completion on this thread, for at most
/// `limit`.** The native backends resolve their requests on the first poll;
/// a future that stays pending is polled until the deadline. No executor
/// dependency for a future that never actually waits; `Waker::noop` is
/// stable since Rust 1.85, the workspace's floor.
pub fn block_on_within<F: Future>(
    what: &str,
    future: F,
    limit: Duration,
) -> Result<F::Output, Stalled> {
    use std::task::{Context, Poll, Waker};
    let started = Instant::now();
    let mut context = Context::from_waker(Waker::noop());
    let mut future = std::pin::pin!(future);
    loop {
        if let Poll::Ready(output) = future.as_mut().poll(&mut context) {
            return Ok(output);
        }
        if started.elapsed() >= limit {
            return Err(Stalled {
                what: what.to_string(),
                limit,
            });
        }
        std::thread::yield_now();
    }
}

/// **`device.poll(PollType::Wait)`, bounded**: everything submitted
/// finished and its callbacks run, or the process gives up.
pub fn poll_wait(device: &wgpu::Device, what: &str) -> Result<wgpu::PollStatus, wgpu::PollError> {
    bounded(what, deadline(), || device.poll(wgpu::PollType::Wait))
}

/// **Everything written so far carried and finished**: `queue.write_*`,
/// `create_texture_with_data` and an unmapped buffer's contents wait in a
/// staging copy until a submission carries them, and `poll` alone submits
/// nothing. An empty submission, then [`poll_wait`], lets that copy go
/// (as `stage_albedo` does an actor's albedo).
pub fn settle(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    what: &str,
) -> Result<wgpu::PollStatus, wgpu::PollError> {
    queue.submit([]);
    poll_wait(device, what)
}

/// **Map `slice` for reading and wait for it, bounded.** The errors read as
/// the read-backs' own always did: the device not finishing, the mapping
/// dropped, the mapping failing.
pub fn map_read(
    device: &wgpu::Device,
    slice: wgpu::BufferSlice<'_>,
    what: &str,
) -> Result<(), String> {
    let limit = deadline();
    bounded(what, limit, || {
        let (sender, receiver) = mpsc::channel();
        slice.map_async(wgpu::MapMode::Read, move |result| {
            let _ = sender.send(result);
        });
        device
            .poll(wgpu::PollType::Wait)
            .map_err(|error| format!("the device did not finish: {error}"))?;
        // The callback runs inside the poll; the timeout only keeps this
        // receive from outliving the watchdog's deadline if it did not.
        match receiver.recv_timeout(limit) {
            Ok(result) => result.map_err(|error| format!("the read-back failed: {error}")),
            Err(RecvTimeoutError::Disconnected) => Err("the read-back was dropped".to_string()),
            Err(RecvTimeoutError::Timeout) => give_up(&Stalled {
                what: what.to_string(),
                limit,
            }),
        }
    })
}

/// **Drop what holds a device, bounded.** Tearing a device down waits for
/// its last submission inside the driver.
pub fn release<T>(held: T, what: &str) {
    bounded(what, bring_up_deadline(), move || drop(held));
}

/// The value, or the process ends at [`give_up`].
pub fn or_give_up<T>(result: Result<T, Stalled>) -> T {
    result.unwrap_or_else(|stalled| give_up(&stalled))
}

/// **Say what was waited for, and end the process.** Both streams, flushed,
/// then the process ends without running its libraries' teardown: the
/// driver's would wait on the same GPU. The kernel releases the device.
///
/// The line is written to the streams themselves, not through `println!`
/// and `eprintln!`: under the test harness those go to the capture buffer
/// of the test whose thread started the watchdog, and a process that ends
/// here never prints that buffer. A whole run of the client's tests ended
/// with exit 3 and no line that named its wait (2026-12-08).
pub fn give_up(stalled: &Stalled) -> ! {
    use std::io::Write as _;
    let line = format!(
        "gpu: {stalled}; the process leaves (exit {STALLED_EXIT}) rather than hold the GPU from every other process ({DEADLINE_ENV}=<seconds> moves the deadline)"
    );
    let mut out = std::io::stdout();
    let _ = writeln!(out, "{line}");
    let _ = out.flush();
    let mut err = std::io::stderr();
    let _ = writeln!(err, "{line}");
    let _ = err.flush();
    terminate(STALLED_EXIT)
}

#[cfg(windows)]
fn terminate(code: i32) -> ! {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetCurrentProcess() -> *mut std::ffi::c_void;
        fn TerminateProcess(process: *mut std::ffi::c_void, code: u32) -> i32;
    }
    // SAFETY: the pseudo-handle of this process, which TerminateProcess
    // ends; it does not return when it succeeds.
    unsafe {
        TerminateProcess(GetCurrentProcess(), code as u32);
    }
    std::process::exit(code)
}

#[cfg(not(windows))]
fn terminate(code: i32) -> ! {
    std::process::exit(code)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SHORT: Duration = Duration::from_millis(200);

    #[test]
    fn the_deadline_reads_seconds_and_falls_back_on_anything_else() {
        assert_eq!(deadline_of(None), DEFAULT_DEADLINE);
        assert_eq!(deadline_of(Some("5")), Duration::from_secs(5));
        assert_eq!(deadline_of(Some(" 0.25 ")), Duration::from_millis(250));
        for refused in ["0", "-3", "soon", "NaN", "inf", ""] {
            assert_eq!(deadline_of(Some(refused)), DEFAULT_DEADLINE, "{refused}");
        }
    }

    #[test]
    fn the_wait_due_first_is_the_one_overdue() {
        let at = Instant::now();
        let armed = |key: u64, after: u64| Armed {
            key,
            due: at + Duration::from_millis(after),
            stalled: Stalled {
                what: format!("wait {key}"),
                limit: Duration::from_millis(after),
            },
        };
        let watch = [armed(1, 300), armed(2, 100), armed(3, 200)];
        assert!(overdue(&watch, at).is_none());
        assert!(overdue(&watch, at + Duration::from_millis(99)).is_none());
        assert_eq!(
            overdue(&watch, at + Duration::from_millis(150)).map(|armed| armed.key),
            Some(2)
        );
        assert!(overdue(&[], at + Duration::from_secs(60)).is_none());
    }

    /// A wait back in time returns its value and disarms: the watchdog,
    /// had it fired, would have ended this test binary with status 3.
    #[test]
    fn a_wait_back_in_time_returns_its_value_and_disarms() {
        assert_eq!(bounded("adding", SHORT, || 2 + 2), 4);
        assert_eq!(
            bounded("the outer wait", SHORT, || bounded(
                "the inner wait",
                SHORT,
                || 9
            )),
            9
        );
        std::thread::sleep(SHORT * 3);
        assert_eq!(block_on_within("adding", async { 7 }, SHORT), Ok(7));
    }

    #[test]
    fn a_panic_inside_a_wait_disarms_it() {
        let caught = std::panic::catch_unwind(|| {
            bounded("panicking", SHORT, || panic!("inside the wait"));
        });
        assert!(caught.is_err());
        std::thread::sleep(SHORT * 3);
    }

    #[test]
    fn a_future_that_stays_pending_gives_up_within_its_deadline() {
        let started = Instant::now();
        let waited = block_on_within(
            "a future that stays pending",
            std::future::pending::<()>(),
            SHORT,
        );
        let elapsed = started.elapsed();
        assert!(waited.is_err());
        assert!(elapsed >= SHORT && elapsed < SHORT * 10, "{elapsed:?}");
    }

    /// The child half of the next test: a wait that never completes. It
    /// prints the instant it starts, so the parent can time the give-up
    /// without the child's start-up. Ignored, so only the parent runs it,
    /// in a process of its own.
    #[test]
    #[ignore = "run by a_wait_that_never_completes_gives_up_within_its_deadline"]
    fn a_wait_that_never_completes_in_a_child_process() {
        if std::env::var_os("MERCS_GPU_WAIT_CHILD").is_none() {
            return;
        }
        let since = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap();
        // To the stream itself: the parent runs this child captured, and a
        // process that ends at `give_up` never prints its capture buffer.
        {
            use std::io::Write as _;
            let _ = writeln!(std::io::stdout(), "waiting since {}", since.as_micros());
        }
        let (_held, never) = mpsc::channel::<()>();
        bounded("waiting for nothing", SHORT, move || {
            let _ = never.recv();
        });
        unreachable!("the wait never completes");
    }

    /// **The acceptance test: a wait that never completes gives up within
    /// its deadline**, and the process leaves with [`STALLED_EXIT`] and a
    /// line that says what it waited for, rather than spin. The child runs
    /// with its output captured, as a whole run of the suite does: the line
    /// must reach the stream all the same.
    #[test]
    fn a_wait_that_never_completes_gives_up_within_its_deadline() {
        let output = std::process::Command::new(std::env::current_exe().expect("the test binary"))
            .args([
                "--exact",
                "gpu_wait::tests::a_wait_that_never_completes_in_a_child_process",
                "--ignored",
                "--test-threads=1",
            ])
            .env("MERCS_GPU_WAIT_CHILD", "1")
            .output()
            .expect("the child runs");
        let ended = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap();
        let stdout = String::from_utf8_lossy(&output.stdout);
        assert_eq!(output.status.code(), Some(STALLED_EXIT), "{stdout}");
        assert!(
            stdout.contains("the GPU did not answer within 200 ms while waiting for nothing"),
            "{stdout}"
        );
        let since: u128 = stdout
            .lines()
            .find_map(|line| line.split("waiting since ").nth(1))
            .and_then(|micros| micros.trim().parse().ok())
            .expect("the child says when it began waiting");
        let waited = Duration::from_micros((ended.as_micros() - since) as u64);
        eprintln!("the child gave up {waited:?} after its wait began (deadline {SHORT:?})");
        assert!(waited >= SHORT, "{waited:?}");
        assert!(waited < SHORT * 10, "{waited:?}");
    }

    #[test]
    fn the_stall_names_what_it_waited_for() {
        let stalled = Stalled {
            what: "reading the frame back".into(),
            limit: Duration::from_secs(30),
        };
        assert_eq!(
            stalled.to_string(),
            "the GPU did not answer within 30.0 s while reading the frame back"
        );
    }

    /// **What a bound costs a wait that returns at once**: arming, the
    /// notify and disarming, with the watchdog's own wake on another core.
    /// An instrument (`--ignored --nocapture`, release).
    #[test]
    #[ignore = "an instrument"]
    fn a_bounded_wait_costs_a_lock_and_a_notify() {
        const CALLS: u32 = 100_000;
        let started = Instant::now();
        for call in 0..CALLS {
            std::hint::black_box(bounded("nothing", DEFAULT_DEADLINE, || call));
        }
        let each = started.elapsed() / CALLS;
        eprintln!("a bounded wait that returns at once costs {each:?}");
        assert!(each < Duration::from_millis(1), "{each:?}");
    }
}
