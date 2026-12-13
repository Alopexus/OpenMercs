//! **The stall instrument** (B7; the owner's Q10 of 2026-10-14 evening,
//! "yes", to B6's question; ADR 0046, section 22).
//!
//! B6 found the headset's 250 to 350 ms stalls outside the frame's own
//! work: 249 ms between one frame handed back and the next one begun, and
//! 358 ms between the runtime's wait returning and the simulation's steps
//! done, with ordinary steps, composition and GPU time either side, standing
//! as well as landing (the performance measurements). Its hypotheses: the
//! window's event loop, the controller read, or the operating system paging
//! (the machine runs near its commit limit).
//!
//! So **the time between frames is split** by marks the window's frame
//! leaves as it goes ([`mark`], [`busy`]) and the VR trace reads once a
//! frame (`vr_trace`'s stall columns): after the last frame was handed back,
//! the rest of its redraw; the window's events and the mouse's device
//! events, timed and counted; `about_to_wait`; the event loop's own time
//! between (winit and the operating system's message pump, waiting
//! included); the redraw's head up to the runtime's frame; the runtime's
//! events and checks (`xrPollEvent`) up to its wait; the wait itself
//! (`xrWaitFrame`, `xrBeginFrame`); following the runtime's frame; the
//! pad's read, split into `gilrs` and the headset's controllers
//! (`xrSyncActions` behind `pad::XrPad`); the aim and the rest before the
//! steps; the steps; and the composition, present and hand-back the trace
//! already stamps. And **the process's page faults** over each frame
//! (`GetProcessMemoryInfo`'s count, soft and hard together; Windows only)
//! with its working set and committed bytes, for the paging hypothesis.
//!
//! **A stall** is a frame whose interval, from the last frame handed back
//! to this one handed back, passes [`STALL_MS`]: the log names the phase
//! that took the most of it, and the trace's `stall_phase` column says the
//! same.
//!
//! **Presentation only, and only while the VR trace runs**: marks cost a
//! clock read each; nothing here reaches the simulation, a replay or the
//! picture.
//!
//! **B10, the tail split.** The owner's stage 4 and stage 5 headset traces
//! put 90 to 99% of every stall over 100 ms in `tail`, the rest of the
//! window's redraw after the frame was handed back (`xrEndFrame` returned):
//! 26 of 30 stalls, up to 1.68 s, some while paused, with page faults from
//! none to tens. That stretch runs the trace's own row (the process's
//! counters read, the row formatted and written), the rest of
//! `VrFrames::end` (an eye shot, the five-second report), the GPU timers'
//! frame end (their timestamps resolved and submitted, a map asked for,
//! the device polled, what came back harvested), the trace taking those
//! timers (held rows written), and the redraw's own end. So **the tail is
//! split by [`Tail`]'s marks** into [`TAIL_PHASES`], and **the thread's
//! CPU time over it** is read (`GetThreadTimes`, kernel and user): a tail
//! the thread spent running is work, one it spent off the processor is a
//! wait (a lock, the file system, the driver, the scheduler). And the
//! machine's memory beside the process's ([`Memory`]): its available
//! physical memory and its commit headroom, for the paging hypothesis.

use std::cell::{Cell, RefCell};
use std::time::Instant;

/// **A stall**, milliseconds of a frame's interval.
pub const STALL_MS: f64 = 100.0;

/// **A moment of the window's frame** the instrument marks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mark {
    /// The redraw begins (the window's `RedrawRequested`).
    RedrawStart,
    /// The runtime's frame is asked for (`VrFrames::begin`).
    Begin,
    /// The runtime's frame is followed (`follow_vr_frame`).
    Followed,
    /// The pad's read begins.
    PadStart,
    /// `gilrs` is read; the headset's controllers follow.
    PadSecond,
    /// The pad's read is done.
    PadEnd,
    /// The simulation's steps begin.
    StepsStart,
    /// The redraw returns.
    RedrawEnd,
}

const MARKS: usize = 8;

/// **A moment of the tail** (B10): after the frame is handed back, until
/// the redraw ends (`Mark::RedrawEnd`), in the order they come.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tail {
    /// The trace takes the hand-back (`Trace::ended` begins).
    Handed,
    /// The process's counters are read ([`memory`]).
    MemoryRead,
    /// The trace's row is written, or held for its GPU timers.
    RowWritten,
    /// The GPU timers' frame end begins (`Hardware::gpu_timer_flight_end`).
    TimerStart,
    /// Their timestamps' resolve and copy are submitted.
    TimerSubmitted,
    /// The device is polled for the maps that came back.
    TimerPolled,
    /// The timers' frame is handed out.
    TimerEnd,
    /// The trace has taken it (`Trace::gpu`: held rows written).
    TraceGpuEnd,
}

const TAILS: usize = 8;

/// **The tail's phases** (B10), each from one [`Tail`] mark to the next
/// (the last to the redraw's end); a mark not reached hands its time to
/// the next phase reached.
pub const TAIL_PHASES: [&str; TAILS] = [
    "memory",
    "row",
    "end_rest",
    "timer_submit",
    "timer_poll",
    "timer_harvest",
    "trace_gpu",
    "rest",
];

/// **The tail's marks and the thread's CPU time over it** (B10).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct TailMarks {
    pub at: [Option<Instant>; TAILS],
    /// The thread's kernel and user time, 100 ns units, at the hand-back.
    start_cpu: Option<(u64, u64)>,
    /// The thread's kernel and user time over the tail, milliseconds, from
    /// the hand-back to the redraw's end.
    pub cpu_ms: Option<(f64, f64)>,
}

/// **Work the event loop does between frames**, timed and counted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Part {
    /// A window event other than the redraw.
    WindowEvent,
    /// A device event (the mouse's motion).
    DeviceEvent,
    /// `about_to_wait`.
    AboutToWait,
}

const PARTS: usize = 3;

/// **What one stretch between redraws held**: each part's time and count.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Between {
    pub seconds: [f64; PARTS],
    pub count: [u32; PARTS],
}

/// **One frame's marks**, as the trace takes them: this frame's moments,
/// the last redraw's end, and what ran between.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Marks {
    pub at: [Option<Instant>; MARKS],
    /// The last frame's redraw's end.
    pub last_redraw_end: Option<Instant>,
    /// What ran between that and this frame's redraw.
    pub between: Between,
    /// The last frame's tail (B10).
    pub last_tail: TailMarks,
}

impl Marks {
    /// The moment of `mark`.
    #[must_use]
    pub fn at(&self, mark: Mark) -> Option<Instant> {
        self.at[mark as usize]
    }
}

#[derive(Default)]
struct State {
    /// This frame's marks, from its redraw's start.
    current: Marks,
    /// What runs between redraws, since the last one ended.
    between: Between,
    last_redraw_end: Option<Instant>,
    /// This redraw's tail, from the hand-back (B10).
    tail: TailMarks,
}

thread_local! {
    static STATE: RefCell<State> = RefCell::new(State::default());
    static ON: Cell<Option<bool>> = const { Cell::new(None) };
}

/// Whether the instrument runs: the VR trace's lever is set.
fn on() -> bool {
    ON.with(|on| {
        on.get().unwrap_or_else(|| {
            let wanted = std::env::var_os(crate::vr_trace::TRACE_ENV).is_some();
            on.set(Some(wanted));
            wanted
        })
    })
}

/// **Mark `mark` now**, while the instrument runs. A redraw's start opens
/// the frame's marks with what ran since the last redraw ended.
pub fn mark(mark: Mark) {
    if !on() {
        return;
    }
    mark_at(mark, Instant::now());
}

fn mark_at(mark: Mark, now: Instant) {
    let cpu = (mark == Mark::RedrawEnd).then(thread_times).flatten();
    STATE.with(|state| {
        let mut state = state.borrow_mut();
        match mark {
            Mark::RedrawStart => {
                let between = std::mem::take(&mut state.between);
                let last_tail = std::mem::take(&mut state.tail);
                state.current = Marks {
                    last_redraw_end: state.last_redraw_end,
                    between,
                    last_tail,
                    ..Marks::default()
                };
            }
            Mark::RedrawEnd => {
                state.last_redraw_end = Some(now);
                if let (Some((k0, u0)), Some((k1, u1))) = (state.tail.start_cpu, cpu) {
                    #[allow(clippy::cast_precision_loss)]
                    let ms = |a: u64, b: u64| b.saturating_sub(a) as f64 / 1e4;
                    state.tail.cpu_ms = Some((ms(k0, k1), ms(u0, u1)));
                }
            }
            _ => {}
        }
        state.current.at[mark as usize] = Some(now);
    });
}

/// **Mark the tail's moment `tail` now** (B10), while the instrument runs.
/// The hand-back opens the tail afresh and reads the thread's CPU time.
pub fn mark_tail(tail: Tail) {
    if !on() {
        return;
    }
    let cpu = (tail == Tail::Handed).then(thread_times).flatten();
    mark_tail_with(tail, Instant::now(), cpu);
}

/// **Mark the tail's moment `tail` at `at`**, taken where it ran (the GPU
/// timers' frame end, which lives in the hardware module), while the
/// instrument runs. Not the hand-back.
pub fn mark_tail_at(tail: Tail, at: Instant) {
    if !on() || tail == Tail::Handed {
        return;
    }
    mark_tail_with(tail, at, None);
}

fn mark_tail_with(tail: Tail, now: Instant, cpu: Option<(u64, u64)>) {
    STATE.with(|state| {
        let mut state = state.borrow_mut();
        if tail == Tail::Handed {
            state.tail = TailMarks {
                start_cpu: cpu,
                ..TailMarks::default()
            };
        }
        state.tail.at[tail as usize] = Some(now);
    });
}

/// **The thread's kernel and user time so far**, 100 ns units
/// (`GetThreadTimes`); `None` off Windows or where the call fails.
#[cfg(windows)]
#[must_use]
pub fn thread_times() -> Option<(u64, u64)> {
    #[repr(C)]
    #[derive(Default)]
    struct FileTime {
        low: u32,
        high: u32,
    }
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetCurrentThread() -> *mut std::ffi::c_void;
        fn GetThreadTimes(
            thread: *mut std::ffi::c_void,
            creation: *mut FileTime,
            exit: *mut FileTime,
            kernel: *mut FileTime,
            user: *mut FileTime,
        ) -> i32;
    }
    let (mut creation, mut exit, mut kernel, mut user) = (
        FileTime::default(),
        FileTime::default(),
        FileTime::default(),
        FileTime::default(),
    );
    // SAFETY: reads this thread's times through its pseudo-handle into four
    // structs of the size the call writes.
    let ok = unsafe {
        GetThreadTimes(
            GetCurrentThread(),
            &raw mut creation,
            &raw mut exit,
            &raw mut kernel,
            &raw mut user,
        )
    };
    let whole = |t: &FileTime| (u64::from(t.high) << 32) | u64::from(t.low);
    (ok != 0).then(|| (whole(&kernel), whole(&user)))
}

/// **The thread's kernel and user time so far**; `None` off Windows.
#[cfg(not(windows))]
#[must_use]
pub fn thread_times() -> Option<(u64, u64)> {
    None
}

/// **This frame's marks**, as they stand.
#[must_use]
pub fn marks() -> Marks {
    STATE.with(|state| state.borrow().current)
}

/// **Time `part`** until the guard drops, while the instrument runs.
#[must_use]
pub fn busy(part: Part) -> Busy {
    Busy(on().then(|| (part, Instant::now())))
}

/// The guard [`busy`] returns.
pub struct Busy(Option<(Part, Instant)>);

impl Drop for Busy {
    fn drop(&mut self) {
        if let Some((part, since)) = self.0 {
            add(part, since.elapsed().as_secs_f64());
        }
    }
}

fn add(part: Part, seconds: f64) {
    STATE.with(|state| {
        let mut state = state.borrow_mut();
        state.between.seconds[part as usize] += seconds;
        state.between.count[part as usize] += 1;
    });
}

/// **Mark `mark` when the guard drops**: a redraw's end, whatever way it
/// returns.
#[must_use]
pub fn on_return(mark: Mark) -> OnReturn {
    OnReturn(mark)
}

/// The guard [`on_return`] returns.
pub struct OnReturn(Mark);

impl Drop for OnReturn {
    fn drop(&mut self) {
        mark(self.0);
    }
}

/// **The process's memory**, as `GetProcessMemoryInfo` gives it: its page
/// faults so far (soft and hard together), its working set and its
/// committed bytes (`PagefileUsage`); and **the machine's** (B10), as
/// `GlobalMemoryStatusEx` gives it: its available physical memory and the
/// commit it has left before its limit (`ullAvailPageFile`), each `None`
/// where that call fails.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Memory {
    pub page_faults: u64,
    pub working_set: u64,
    pub committed: u64,
    pub available_physical: Option<u64>,
    pub commit_left: Option<u64>,
}

/// **The process's memory now**; `None` off Windows or where the call
/// fails.
#[cfg(windows)]
#[must_use]
pub fn memory() -> Option<Memory> {
    #[repr(C)]
    #[allow(non_snake_case)]
    struct ProcessMemoryCounters {
        cb: u32,
        PageFaultCount: u32,
        PeakWorkingSetSize: usize,
        WorkingSetSize: usize,
        QuotaPeakPagedPoolUsage: usize,
        QuotaPagedPoolUsage: usize,
        QuotaPeakNonPagedPoolUsage: usize,
        QuotaNonPagedPoolUsage: usize,
        PagefileUsage: usize,
        PeakPagefileUsage: usize,
    }
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetCurrentProcess() -> *mut std::ffi::c_void;
        fn K32GetProcessMemoryInfo(
            process: *mut std::ffi::c_void,
            counters: *mut ProcessMemoryCounters,
            size: u32,
        ) -> i32;
    }
    let size = u32::try_from(std::mem::size_of::<ProcessMemoryCounters>()).ok()?;
    let mut counters = ProcessMemoryCounters {
        cb: size,
        PageFaultCount: 0,
        PeakWorkingSetSize: 0,
        WorkingSetSize: 0,
        QuotaPeakPagedPoolUsage: 0,
        QuotaPagedPoolUsage: 0,
        QuotaPeakNonPagedPoolUsage: 0,
        QuotaNonPagedPoolUsage: 0,
        PagefileUsage: 0,
        PeakPagefileUsage: 0,
    };
    // SAFETY: reads this process's counters into a struct of the size it
    // is told, through the pseudo-handle of the current process.
    let ok = unsafe { K32GetProcessMemoryInfo(GetCurrentProcess(), &raw mut counters, size) };
    let machine = machine_memory();
    (ok != 0).then(|| Memory {
        page_faults: u64::from(counters.PageFaultCount),
        working_set: counters.WorkingSetSize as u64,
        committed: counters.PagefileUsage as u64,
        available_physical: machine.map(|m| m.0),
        commit_left: machine.map(|m| m.1),
    })
}

/// **The machine's available physical memory and commit left**, bytes
/// (`GlobalMemoryStatusEx`).
#[cfg(windows)]
fn machine_memory() -> Option<(u64, u64)> {
    #[repr(C)]
    #[allow(non_snake_case)]
    struct MemoryStatusEx {
        dwLength: u32,
        dwMemoryLoad: u32,
        ullTotalPhys: u64,
        ullAvailPhys: u64,
        ullTotalPageFile: u64,
        ullAvailPageFile: u64,
        ullTotalVirtual: u64,
        ullAvailVirtual: u64,
        ullAvailExtendedVirtual: u64,
    }
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GlobalMemoryStatusEx(status: *mut MemoryStatusEx) -> i32;
    }
    let mut status = MemoryStatusEx {
        dwLength: u32::try_from(std::mem::size_of::<MemoryStatusEx>()).ok()?,
        dwMemoryLoad: 0,
        ullTotalPhys: 0,
        ullAvailPhys: 0,
        ullTotalPageFile: 0,
        ullAvailPageFile: 0,
        ullTotalVirtual: 0,
        ullAvailVirtual: 0,
        ullAvailExtendedVirtual: 0,
    };
    // SAFETY: fills a struct whose length field says its size, as the call
    // asks.
    let ok = unsafe { GlobalMemoryStatusEx(&raw mut status) };
    (ok != 0).then_some((status.ullAvailPhys, status.ullAvailPageFile))
}

/// **The process's memory now**; `None` off Windows.
#[cfg(not(windows))]
#[must_use]
pub fn memory() -> Option<Memory> {
    None
}

/// **The phases of one frame's interval**, milliseconds, in order: from the
/// last frame handed back to this one handed back.
pub const PHASES: [&str; 18] = [
    "tail",
    "window_events",
    "device_events",
    "about_to_wait",
    "loop",
    "redraw_head",
    "pump",
    "wait",
    "follow",
    "pad_gilrs",
    "pad_xr",
    "aim",
    "steps",
    "after_steps",
    "compose",
    "present",
    "hand",
    "end",
];

/// **What the trace knows of a frame**, nanoseconds from its start (each
/// `None` where it was not stamped).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Stamps {
    pub last_end_done: Option<i64>,
    pub wait_start: i64,
    pub wait_end: i64,
    pub stepped: Option<i64>,
    pub compose: Option<i64>,
    pub composed: Option<i64>,
    pub presented: Option<i64>,
    pub end_start: i64,
    pub end_done: i64,
}

/// **A frame's split**: each of [`PHASES`] in milliseconds (`None` where
/// its ends were not marked), the counts of window and device events, the
/// interval, and the stall's phase where the interval passes [`STALL_MS`].
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Split {
    pub phases: [Option<f64>; PHASES.len()],
    pub window_events: u32,
    pub device_events: u32,
    pub interval: Option<f64>,
    pub stall: Option<&'static str>,
    /// **The tail's phases** (B10), milliseconds ([`TAIL_PHASES`]), the
    /// one that took the most of it, and the thread's kernel and user time
    /// over it.
    pub tail: [Option<f64>; TAILS],
    pub tail_phase: Option<&'static str>,
    pub tail_cpu: Option<(f64, f64)>,
}

/// **The tail's phases**, milliseconds: each from the last mark reached to
/// the next (`end` the redraw's end); `None` for a mark not reached, whose
/// time goes to the next phase reached.
fn tail_phases(tail: &TailMarks, end: Option<Instant>) -> [Option<f64>; TAILS] {
    let mut out = [None; TAILS];
    let mut from = tail.at[0];
    for (k, cell) in out.iter_mut().enumerate() {
        let to = if k + 1 < TAILS { tail.at[k + 1] } else { end };
        if let (Some(a), Some(b)) = (from, to) {
            *cell = Some(b.saturating_duration_since(a).as_secs_f64() * 1e3);
        }
        if to.is_some() {
            from = to;
        }
    }
    out
}

/// **Split one frame's interval**: `stamps` from the trace, `marks` from
/// the window's frame, `nanos` taking a moment to the trace's clock.
#[must_use]
pub fn split(stamps: &Stamps, marks: &Marks, nanos: impl Fn(Instant) -> i64) -> Split {
    let ms = |from: Option<i64>, to: Option<i64>| match (from, to) {
        #[allow(clippy::cast_precision_loss)]
        (Some(a), Some(b)) => Some((b - a) as f64 / 1e6),
        _ => None,
    };
    let at = |m: Mark| marks.at(m).map(&nanos);
    let between = marks.between;
    let events = between.seconds.map(|s| s * 1e3);
    let last_redraw_end = marks.last_redraw_end.map(&nanos);
    // The loop's own time: the stretch between redraws less what it ran.
    let gap = ms(last_redraw_end, at(Mark::RedrawStart));
    let loop_ms = gap.map(|g| g - events.iter().sum::<f64>());
    let pad = ms(at(Mark::PadStart), at(Mark::PadEnd));
    let (gilrs, xr) = match at(Mark::PadSecond) {
        Some(second) => (
            ms(at(Mark::PadStart), Some(second)),
            ms(Some(second), at(Mark::PadEnd)),
        ),
        None => (pad, Some(0.0)),
    };
    let follow = ms(Some(stamps.wait_end), at(Mark::Followed));
    let before_steps = ms(Some(stamps.wait_end), at(Mark::StepsStart));
    let aim = before_steps.map(|b| b - follow.unwrap_or(0.0) - pad.unwrap_or(0.0));
    let phases = [
        ms(stamps.last_end_done, last_redraw_end),
        Some(events[Part::WindowEvent as usize]),
        Some(events[Part::DeviceEvent as usize]),
        Some(events[Part::AboutToWait as usize]),
        loop_ms,
        ms(at(Mark::RedrawStart), at(Mark::Begin)),
        ms(at(Mark::Begin), Some(stamps.wait_start)),
        ms(Some(stamps.wait_start), Some(stamps.wait_end)),
        follow,
        gilrs,
        xr,
        aim,
        ms(at(Mark::StepsStart), stamps.stepped),
        ms(stamps.stepped, stamps.compose),
        ms(stamps.compose, stamps.composed),
        ms(stamps.composed, stamps.presented),
        ms(stamps.presented, Some(stamps.end_start)),
        ms(Some(stamps.end_start), Some(stamps.end_done)),
    ];
    let interval = ms(stamps.last_end_done, Some(stamps.end_done));
    let stall = interval.filter(|i| *i > STALL_MS).and_then(|_| {
        phases
            .iter()
            .zip(PHASES)
            .filter_map(|(p, name)| p.map(|p| (p, name)))
            .max_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, name)| name)
    });
    let tail = tail_phases(&marks.last_tail, marks.last_redraw_end);
    let tail_phase = tail
        .iter()
        .zip(TAIL_PHASES)
        .filter_map(|(p, name)| p.map(|p| (p, name)))
        .max_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, name)| name);
    Split {
        phases,
        window_events: between.count[Part::WindowEvent as usize],
        device_events: between.count[Part::DeviceEvent as usize],
        interval,
        stall,
        tail,
        tail_phase,
        tail_cpu: marks.last_tail.cpu_ms,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    /// **The split adds up and names the stall**: a frame laid out moment by
    /// moment, 300 ms in the event loop's own time, splits into each phase
    /// as laid, the phases sum to the interval, and the stall is the loop's;
    /// moved to the pad's controllers, it is theirs; under 100 ms, none.
    #[test]
    fn a_frame_splits_into_its_phases_and_names_its_stall() {
        let t0 = Instant::now();
        let at = |ms: f64| t0 + Duration::from_secs_f64(ms / 1e3);
        let nanos = |i: Instant| i64::try_from(i.duration_since(t0).as_nanos()).unwrap();
        let n = |ms: f64| nanos(at(ms));
        let frame = |loop_ms: f64, xr_ms: f64| {
            // The last frame handed back at 0, its redraw over at 1.
            let mut between = Between::default();
            between.seconds[Part::WindowEvent as usize] = 0.002;
            between.count[Part::WindowEvent as usize] = 2;
            between.seconds[Part::DeviceEvent as usize] = 0.001;
            between.count[Part::DeviceEvent as usize] = 5;
            between.seconds[Part::AboutToWait as usize] = 0.0005;
            between.count[Part::AboutToWait as usize] = 1;
            let start = 1.0 + 3.5 + loop_ms;
            let mut marks = Marks {
                last_redraw_end: Some(at(1.0)),
                between,
                ..Marks::default()
            };
            let mut t = start;
            for (mark, step) in [
                (Mark::RedrawStart, 0.0),
                (Mark::Begin, 0.2),
                // pump 0.3, wait 8: followed 0.1 after the wait's end
                (Mark::Followed, 8.4),
                (Mark::PadStart, 0.3),
                (Mark::PadSecond, 0.2),
                (Mark::PadEnd, xr_ms),
                (Mark::StepsStart, 0.4),
            ] {
                t += step;
                marks.at[mark as usize] = Some(at(t));
            }
            let wait_start = start + 0.2 + 0.3;
            let stamps = Stamps {
                last_end_done: Some(0),
                wait_start: n(wait_start),
                wait_end: n(wait_start + 8.0),
                stepped: Some(n(t + 2.0)),
                compose: Some(n(t + 2.5)),
                composed: Some(n(t + 6.5)),
                presented: Some(n(t + 7.0)),
                end_start: n(t + 7.5),
                end_done: n(t + 8.5),
            };
            (split(&stamps, &marks, nanos), t + 8.5)
        };
        let (quiet, total) = frame(300.0, 1.0);
        let p = |s: &Split, name: &str| {
            s.phases[PHASES.iter().position(|x| *x == name).unwrap()].unwrap()
        };
        for (name, expected) in [
            ("tail", 1.0),
            ("window_events", 2.0),
            ("device_events", 1.0),
            ("about_to_wait", 0.5),
            ("loop", 300.0),
            ("redraw_head", 0.2),
            ("pump", 0.3),
            ("wait", 8.0),
            ("follow", 0.1),
            ("pad_gilrs", 0.2),
            ("pad_xr", 1.0),
            ("aim", 0.3 + 0.4),
            ("steps", 2.0),
            ("after_steps", 0.5),
            ("compose", 4.0),
            ("present", 0.5),
            ("hand", 0.5),
            ("end", 1.0),
        ] {
            assert!(
                (p(&quiet, name) - expected).abs() < 1e-3,
                "{name}: {}",
                p(&quiet, name)
            );
        }
        let sum: f64 = quiet.phases.iter().map(|p| p.unwrap()).sum();
        assert!((sum - total).abs() < 1e-3, "{sum} {total}");
        assert!((quiet.interval.unwrap() - total).abs() < 1e-3);
        assert_eq!((quiet.window_events, quiet.device_events), (2, 5));
        assert_eq!(quiet.stall, Some("loop"));
        let (pad, _) = frame(1.0, 250.0);
        assert_eq!(pad.stall, Some("pad_xr"));
        let (none, _) = frame(1.0, 1.0);
        assert_eq!(none.stall, None);
    }

    /// **The guards and marks**: a redraw's start takes what ran since the
    /// last one ended, and starts the next stretch empty.
    #[test]
    fn a_redraw_takes_what_ran_between() {
        let t = Instant::now();
        mark_at(Mark::RedrawEnd, t);
        add(Part::DeviceEvent, 0.25);
        add(Part::DeviceEvent, 0.25);
        add(Part::AboutToWait, 0.125);
        mark_at(Mark::RedrawStart, t + std::time::Duration::from_millis(5));
        let m = marks();
        assert_eq!(m.last_redraw_end, Some(t));
        assert_eq!(m.between.count[Part::DeviceEvent as usize], 2);
        assert!((m.between.seconds[Part::DeviceEvent as usize] - 0.5).abs() < 1e-12);
        assert!((m.between.seconds[Part::AboutToWait as usize] - 0.125).abs() < 1e-12);
        mark_at(Mark::RedrawStart, t + std::time::Duration::from_millis(9));
        assert_eq!(marks().between, Between::default());
    }

    /// **The tail splits by its marks** (B10): a tail laid out mark by
    /// mark splits into each phase as laid and sums to the stretch from the
    /// hand-back to the redraw's end; a mark not reached (the GPU timers
    /// off: no submit, no poll) hands its time to the next phase reached;
    /// the largest phase is named; and the next redraw's start carries the
    /// tail, with the thread's time over it, into its frame's marks, then
    /// starts the next one empty.
    #[test]
    fn the_tail_splits_by_its_marks() {
        let t0 = Instant::now();
        let at = |ms: f64| t0 + Duration::from_secs_f64(ms / 1e3);
        let laid = |marks: &[(Tail, f64)], end: f64| {
            let mut tail = TailMarks::default();
            for (mark, ms) in marks {
                tail.at[*mark as usize] = Some(at(*ms));
            }
            tail_phases(&tail, Some(at(end)))
        };
        let every = [
            (Tail::Handed, 0.0),
            (Tail::MemoryRead, 0.5),
            (Tail::RowWritten, 1.5),
            (Tail::TimerStart, 2.0),
            (Tail::TimerSubmitted, 3.0),
            (Tail::TimerPolled, 903.0),
            (Tail::TimerEnd, 904.0),
            (Tail::TraceGpuEnd, 906.0),
        ];
        let phases = laid(&every, 910.0);
        for (k, expected) in [0.5, 1.0, 0.5, 1.0, 900.0, 1.0, 2.0, 4.0]
            .iter()
            .enumerate()
        {
            assert!(
                (phases[k].unwrap() - expected).abs() < 1e-6,
                "{}: {:?}",
                TAIL_PHASES[k],
                phases[k]
            );
        }
        let sum: f64 = phases.iter().flatten().sum();
        assert!((sum - 910.0).abs() < 1e-6);
        // The timers off: their submit and poll never marked.
        let off: Vec<(Tail, f64)> = every
            .iter()
            .copied()
            .filter(|(m, _)| !matches!(m, Tail::TimerSubmitted | Tail::TimerPolled))
            .collect();
        let phases = laid(&off, 910.0);
        assert_eq!(phases[3], None);
        assert_eq!(phases[4], None);
        assert!((phases[5].unwrap() - 902.0).abs() < 1e-6, "{phases:?}");
        let sum: f64 = phases.iter().flatten().sum();
        assert!((sum - 910.0).abs() < 1e-6);
        // No hand-back: no tail.
        assert_eq!(laid(&[], 910.0), [None; TAILS]);
        // Carried by the next redraw's start, with the thread's time.
        mark_tail_with(Tail::Handed, at(0.0), Some((1_000, 2_000)));
        mark_tail_with(Tail::RowWritten, at(1.0), None);
        STATE.with(|state| {
            let mut state = state.borrow_mut();
            state.tail.cpu_ms = Some((0.25, 0.5));
        });
        mark_at(Mark::RedrawStart, at(20.0));
        let m = marks();
        assert_eq!(m.last_tail.at[Tail::Handed as usize], Some(at(0.0)));
        assert_eq!(m.last_tail.cpu_ms, Some((0.25, 0.5)));
        mark_at(Mark::RedrawStart, at(30.0));
        assert_eq!(marks().last_tail, TailMarks::default());
    }

    /// **The thread's time reads** on Windows, and grows with work.
    #[cfg(windows)]
    #[test]
    fn the_thread_times_read() {
        let (k0, u0) = thread_times().expect("GetThreadTimes");
        let start = Instant::now();
        let mut x = 0u64;
        while start.elapsed() < Duration::from_millis(100) {
            x = std::hint::black_box(x.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1));
        }
        let (k1, u1) = thread_times().expect("GetThreadTimes");
        assert!(k1 + u1 > k0 + u0, "{k0} {u0} {k1} {u1}");
    }

    /// **The page faults read** on Windows, and only grow.
    #[cfg(windows)]
    #[test]
    fn the_page_faults_read() {
        let a = memory().expect("GetProcessMemoryInfo");
        // 64 MB touched page by page, kept from the optimiser.
        let mut touched: Vec<u8> = vec![0; 64 << 20];
        for page in touched.chunks_mut(4096) {
            page[0] = std::hint::black_box(1);
        }
        std::hint::black_box(&touched);
        let b = memory().expect("GetProcessMemoryInfo");
        assert!(b.page_faults > a.page_faults, "{a:?} {b:?}");
        assert!(a.working_set > 0 && a.committed > 0);
        drop(touched);
    }
}
