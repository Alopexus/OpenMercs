//! **The VR frame trace** (N07 of
//! [the next-phase plan](../../../docs/PLAN_ENHANCED_WORLD_NEXT_PHASE.md)):
//! `MERCS_VR_TRACE=<file>` writes one CSV row for every frame the runtime
//! (or the stand-in) paced, so a headset flight can say what its head
//! tracking did frame by frame.
//!
//! The owner reported the tracked view as jittery, "as if shifting between
//! positions in integer steps". That is an impression, not a diagnosis, and
//! four explanations predict it: rounding at large world coordinates, poses
//! sampled at the simulation's rate rather than each frame's, frames the
//! runtime repeated or reprojected, and frames handed back late. Each row
//! carries what tells them apart:
//!
//! - **The pacing**: the wall clock (nanoseconds from the trace's start) as
//!   `xrWaitFrame` was entered and returned, as the views were located, and
//!   as the frame was handed back and `xrEndFrame` returned; the runtime's
//!   predicted display time and period, and the display time's advance on
//!   the last frame's in periods (two or more: the runtime showed a frame
//!   twice, reprojecting it); whether it wanted the frame drawn.
//! - **The runtime's raw views**, as `xrLocateViews` returned them, `f32`
//!   printed so that each value reads back to the bit, and its view-state
//!   flags (valid and tracked, orientation and position).
//! - **Each stage of the client's path**: the recentred reference; each eye
//!   against it (`vr_head::compose`: its turn and its place in metres, the
//!   lean's clamp included); each eye placed in the cockpit's frame in world
//!   units (`views::View`: forward, up, and its offset from the frame's eye,
//!   and the cockpit pass's own offset); the frame's eye (the untracked
//!   cockpit eye, `Client::placement`) and each eye's absolute place as the
//!   draw takes it, in `f32` (`View::eye_of`) and `f64` (`View::eye_f64`);
//!   the view matrix's translation as the stage's absolute faces take it;
//!   and the relief ground's origin rebasing (`terrain_tiles::anchor`, its
//!   whole-unit anchor, and the eye less it).
//! - **The simulation**: the steps the frame ran, the interpolation's alpha
//!   and the tick, so a pose that moved only on frames that stepped is seen.
//! - **The status HUD's placement** (N06, `vr_hud_place`): what it is
//!   anchored to, its distance and width; and in each eye the HUD's middle
//!   in the eye's own axes (metres) and its pixel, and the aim's pixel. A
//!   HUD that follows the head holds its cells still while the aim's move
//!   with the head. Empty where no status HUD was drawn. And the glance
//!   (N15): whether the option hides the HUD on a glance at the dash, the
//!   head's pitch below the cockpit's level in degrees, and the hide's
//!   weight (0 shown, 1 hidden). And the layout (N20,
//!   `vr_hud_place::layout`): its word, and for the compass, the weapons
//!   table and the lance list where each one's pin fell from the head
//!   (yaw right, pitch up) and how far its plane leans from level, degrees;
//!   empty for the single plane.
//!
//! - **The frame's CPU phases and GPU rows** (N08): the wall clock as the
//!   simulation's steps were done, as the world's composition began and
//!   ended, and as the window's present returned; where the GPU timers run,
//!   the composition's own phases (the profile's, `FrameProfile::PHASES`)
//!   and the device passes' uploads, recording and submission; and, where the GPU timers
//!   run in the flight (`MERCS_GPU_TIMERS`, `hardware::gpu_timer`), the
//!   frame's GPU span, its busy time and each row, each eye's share of the
//!   rows a stereo frame splits. The timers' figures come back a frame or
//!   more late, so a row is held until they do (at most [`GPU_LAG`] frames;
//!   then its GPU cells are left empty).
//!
//! `tools/world-review/vr_trace_report.py` reads a trace and says, per
//! stage, how finely the head's motion survives, how the display times
//! advanced, how the steps fell, and where the frame's time went.
//!
//! **Written off the window's thread** (B11, [`writer`]): the rows are
//! formatted here and written to the file by a thread of their own, so a
//! frame never waits on the file system (the owner's stutters all fell on
//! a frame whose tail wrote the trace); `MERCS_VR_TRACE_WRITER=inline`
//! writes them here, as before.
//!
//! **Presentation only, and off by default**: the trace reads what the frame
//! already computed and writes a file; nothing it records reaches the
//! simulation, a replay or the picture. With the lever unset nothing here
//! runs.

use std::collections::VecDeque;
use std::fs::File;
use std::path::PathBuf;
use std::time::Instant;

use mercs_render::math::Vec3;
use mercs_xr::session::frame_loop::{BegunFrame, EyeView};
use mercs_xr::session::swapchain::EYES;

use crate::hardware::gpu_timer::{FlightFrame, Timed};
use crate::views::{Pose, View};
use crate::vr_head::Lean;

/// The lever: the file the trace is written to.
pub const TRACE_ENV: &str = "MERCS_VR_TRACE";

/// Rows between flushes, so a flight that ends badly keeps most of its
/// trace: about a second at 90 Hz.
const FLUSH_EVERY: u64 = 90;

/// Frames a row waits for its GPU timers before it is written without
/// them.
pub const GPU_LAG: usize = 8;

/// **A moment of the window's frame on the CPU** (N08), traced beside the
/// pacing's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    /// The simulation's steps for the frame are done.
    Stepped,
    /// The world's composition begins.
    Compose,
    /// It is recorded and submitted, the HUD and the comfort mask with it.
    Composed,
    /// The window's present (the mirror) returned.
    Presented,
}

/// **What the frame's simulation did**, handed in by the window's frame
/// once the interpolation has placed the poses: the steps, the alpha, the
/// tick, and the frame's own eye the views are placed about (world units).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Simulation {
    pub steps: u32,
    pub alpha: f32,
    pub tick: i32,
    pub anchor: [f32; 3],
}

/// One frame's row, filled in as the frame goes.
#[derive(Debug, Clone, Default)]
struct Row {
    frame: u64,
    wait_start: i64,
    wait_end: i64,
    display_time: i64,
    period: i64,
    display_delta: Option<i64>,
    should_render: bool,
    located: Option<i64>,
    flags: Option<u64>,
    raw: Option<[EyeView; EYES]>,
    recentred: Option<&'static str>,
    reference: Option<Pose>,
    simulation: Option<Simulation>,
    composed: Option<([View; EYES], Lean)>,
    hud: Option<crate::vr_hud_place::Noted>,
    /// The layout's placement (N20).
    layout: Option<crate::vr_hud_place::layout::Noted>,
    /// [`Phase`]'s moments, in its order.
    phases: [Option<i64>; 4],
    /// The composition's phases, milliseconds (`FrameProfile::PHASES`).
    cpu: Option<Vec<f64>>,
    /// **The frame's interval split** (B7, `vr_stall`), and the process's
    /// page faults over it with its memory.
    split: crate::vr_stall::Split,
    faults: Option<u64>,
    memory: Option<crate::vr_stall::Memory>,
}

/// A row written but for its GPU cells: `None` until the frame's timers say
/// which of their frames it was, then that (`None` again: not timed).
struct Held {
    line: String,
    gpu_frame: Option<Option<u64>>,
    gpu: Option<String>,
    passes: Option<([f64; 3], u32)>,
}

/// **The trace being written.**
pub struct Trace {
    path: PathBuf,
    /// Its writer (B11, [`writer`]): on a thread of its own unless
    /// [`writer::WRITER_ENV`] says `inline`.
    out: Option<writer::Writer>,
    epoch: Instant,
    row: Option<Row>,
    rows: u64,
    /// Rows written without their GPU timers (B11): their frame was not
    /// timed (the timers' sets all in flight), or its timings were not back
    /// within [`GPU_LAG`] frames and are dropped.
    untimed: u64,
    late: u64,
    /// Rows waiting for their GPU timers, oldest first; empty unless the
    /// timers run in the flight.
    held: VecDeque<Held>,
    expect_gpu: bool,
    /// The last frame handed back, and the page faults then (B7).
    last_end_done: Option<i64>,
    last_faults: Option<u64>,
}

impl Trace {
    /// From the lever: `None` with it unset or empty, or when the file
    /// cannot be made (said once).
    #[must_use]
    pub fn from_env() -> Option<Self> {
        let path = std::env::var(TRACE_ENV).ok()?;
        let path = path.trim();
        if path.is_empty() {
            return None;
        }
        Self::create(PathBuf::from(path))
    }

    /// A trace written to `path`, its header first.
    #[must_use]
    pub fn create(path: PathBuf) -> Option<Self> {
        if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
            let _ = std::fs::create_dir_all(parent);
        }
        let file = match File::create(&path) {
            Ok(file) => file,
            Err(error) => {
                println!(
                    "vr: {TRACE_ENV}={} could not be made ({error}); no trace",
                    path.display()
                );
                return None;
            }
        };
        Self::start(
            path,
            Box::new(file),
            writer::Mode::from_env(),
            writer::QUEUE_ROWS,
        )
    }

    /// **A trace written to `out`** (named `path`), its header first, its
    /// rows written as `mode` says through a queue of `queue_rows`.
    fn start(
        path: PathBuf,
        out: Box<dyn std::io::Write + Send>,
        mode: writer::Mode,
        queue_rows: usize,
    ) -> Option<Self> {
        let out = match writer::Writer::start(out, &header(), mode, FLUSH_EVERY, queue_rows) {
            Ok(out) => out,
            Err(error) => {
                println!("vr: the trace's header could not be written ({error}); no trace");
                return None;
            }
        };
        println!(
            "vr: tracing every frame's pacing, poses and stages to {} ({TRACE_ENV}), the rows written {} ({})",
            path.display(),
            mode.says(),
            writer::WRITER_ENV
        );
        Some(Self {
            path,
            out: Some(out),
            epoch: Instant::now(),
            row: None,
            rows: 0,
            untimed: 0,
            late: 0,
            held: VecDeque::new(),
            expect_gpu: crate::hardware::gpu_timer::flight_requested(),
            last_end_done: None,
            last_faults: crate::vr_stall::memory().map(|m| m.page_faults),
        })
    }

    fn nanos(&self, at: Instant) -> i64 {
        i64::try_from(at.saturating_duration_since(self.epoch).as_nanos()).unwrap_or(i64::MAX)
    }

    /// **A frame begun**: `frame` its number, `returned` when the wait gave
    /// it back, `delta` its display time less the last frame's.
    pub fn begun(&mut self, frame: u64, begun: &BegunFrame, returned: Instant, delta: Option<i64>) {
        let wait_end = self.nanos(returned);
        let waited = i64::try_from(begun.waited.as_nanos()).unwrap_or(i64::MAX);
        self.row = Some(Row {
            frame,
            wait_start: wait_end.saturating_sub(waited),
            wait_end,
            display_time: begun.timing.display_time_nanos,
            period: begun.timing.period_nanos,
            display_delta: delta,
            should_render: begun.timing.should_render,
            ..Row::default()
        });
    }

    /// **The views located** at `at`, as the runtime returned them, its
    /// flags with them.
    pub fn located(&mut self, at: Instant, views: &[EyeView; EYES], flags: Option<u64>) {
        let at = self.nanos(at);
        if let Some(row) = self.row.as_mut() {
            row.located = Some(at);
            row.raw = Some(*views);
            row.flags = flags;
        }
    }

    /// **The reference the frame's views are taken against**, and why it
    /// moved this frame where it did.
    pub fn reference(&mut self, reference: Option<Pose>, recentred: Option<&'static str>) {
        if let Some(row) = self.row.as_mut() {
            row.reference = reference;
            row.recentred = recentred;
        }
    }

    /// **The frame's simulation** ([`Simulation`]).
    pub fn simulation(&mut self, simulation: Simulation) {
        if let Some(row) = self.row.as_mut() {
            row.simulation = Some(simulation);
        }
    }

    /// Whether the GPU timers run in the flight, so rows wait for them.
    #[must_use]
    pub fn expects_gpu(&self) -> bool {
        self.expect_gpu
    }

    /// **A CPU moment of the frame** ([`Phase`]) at `at`.
    pub fn phase(&mut self, phase: Phase, at: Instant) {
        let at = self.nanos(at);
        if let Some(row) = self.row.as_mut() {
            row.phases[phase as usize] = Some(at);
        }
    }

    /// **The composition's CPU phases** (`FrameProfile::phase_seconds`).
    pub fn cpu(&mut self, seconds: &[f64]) {
        if let Some(row) = self.row.as_mut() {
            row.cpu = Some(seconds.iter().map(|s| s * 1e3).collect());
        }
    }

    /// **The eyes placed in the cockpit** (`vr_head::compose`'s views and
    /// lean).
    pub fn composed(&mut self, views: &[View; EYES], lean: &Lean) {
        if let Some(row) = self.row.as_mut() {
            row.composed = Some((*views, *lean));
        }
    }

    /// **The frame handed back**: `started` as the eyes were given to the
    /// runtime and `done` as `xrEndFrame` returned, whether they took the
    /// world, and whether the runtime accepted the frame. Writes the row.
    pub fn ended(&mut self, started: Instant, done: Instant, world: bool, accepted: bool) {
        let Some(mut row) = self.row.take() else {
            return;
        };
        // **The tail opens** (B10): what follows, to the redraw's end, is
        // split by `vr_stall::Tail`'s marks in the next frame's row.
        crate::vr_stall::mark_tail(crate::vr_stall::Tail::Handed);
        row.hud = crate::vr_hud_place::take_noted();
        row.layout = crate::vr_hud_place::layout::take_noted();
        // **The interval split, and the page faults over it** (B7): a stall
        // named in the log as in the row.
        let (end_start, end_done) = (self.nanos(started), self.nanos(done));
        let stamps = crate::vr_stall::Stamps {
            last_end_done: self.last_end_done,
            wait_start: row.wait_start,
            wait_end: row.wait_end,
            stepped: row.phases[Phase::Stepped as usize],
            compose: row.phases[Phase::Compose as usize],
            composed: row.phases[Phase::Composed as usize],
            presented: row.phases[Phase::Presented as usize],
            end_start,
            end_done,
        };
        row.split = crate::vr_stall::split(&stamps, &crate::vr_stall::marks(), |at| self.nanos(at));
        row.memory = crate::vr_stall::memory();
        crate::vr_stall::mark_tail(crate::vr_stall::Tail::MemoryRead);
        let faults = row.memory.map(|m| m.page_faults);
        row.faults = faults
            .zip(self.last_faults)
            .map(|(now, then)| now.saturating_sub(then));
        self.last_faults = faults.or(self.last_faults);
        self.last_end_done = Some(end_done);
        if let (Some(phase), Some(interval)) = (row.split.stall, row.split.interval) {
            let took = crate::vr_stall::PHASES
                .iter()
                .position(|p| *p == phase)
                .and_then(|k| row.split.phases[k])
                .unwrap_or(0.0);
            // **Of a tail, its own largest phase and the thread's time**
            // (B10).
            let of_tail = if phase == "tail" {
                tail_words(&row.split)
            } else {
                String::new()
            };
            println!(
                "vr: a {interval:.0} ms stall to frame {} handed back, the most of it in {phase} ({took:.1} ms{of_tail}); {} window events, {} device events, {} page faults over it ({TRACE_ENV})",
                row.frame,
                row.split.window_events,
                row.split.device_events,
                row.faults
                    .map_or_else(|| "unknown".to_owned(), |f| f.to_string())
            );
        }
        let line = row_line(&row, end_start, end_done, world, accepted);
        if self.expect_gpu {
            self.held.push_back(Held {
                line,
                gpu_frame: None,
                gpu: None,
                passes: None,
            });
            self.write_held(false);
        } else {
            self.write(&line, None, None);
        }
        crate::vr_stall::mark_tail(crate::vr_stall::Tail::RowWritten);
    }

    /// **The GPU timers' frame** (N08): the frame just ended is theirs
    /// `ended.frame` (the row last ended), and `ended.timed` came back; held
    /// rows that are complete, or held too long, are written.
    pub fn gpu(&mut self, ended: &FlightFrame) {
        // **The timers' frame end, in the tail** (B10): its moments, marked
        // as they ran (`Hardware::gpu_timer_flight_end`).
        use crate::vr_stall::{Tail, mark_tail_at};
        let moments = ended.moments;
        for (tail, at) in [
            (Tail::TimerStart, moments.started),
            (Tail::TimerSubmitted, moments.submitted),
            (Tail::TimerPolled, moments.polled),
            (Tail::TimerEnd, moments.ended),
        ] {
            if let Some(at) = at {
                mark_tail_at(tail, at);
            }
        }
        if let Some(last) = self.held.back_mut()
            && last.gpu_frame.is_none()
        {
            last.gpu_frame = Some(ended.frame);
            last.passes = ended.cpu;
        }
        for timed in &ended.timed {
            if let Some(held) = self
                .held
                .iter_mut()
                .find(|held| held.gpu_frame == Some(Some(timed.frame)))
            {
                held.gpu = Some(timed.fields());
            }
        }
        self.write_held(false);
        crate::vr_stall::mark_tail(crate::vr_stall::Tail::TraceGpuEnd);
    }

    /// The held rows from the oldest that are done: their timers came back,
    /// they were not timed, or they waited [`GPU_LAG`] frames; all of them
    /// with `all`.
    fn write_held(&mut self, all: bool) {
        while let Some(front) = self.held.front() {
            let done = front.gpu.is_some()
                || front.gpu_frame == Some(None)
                || self.held.len() > GPU_LAG
                || all;
            if !done {
                break;
            }
            let held = self.held.pop_front().expect("front above");
            // **Timings never waited for** (B11): a frame the timers did not
            // time, or whose timings were not back in [`GPU_LAG`] frames, is
            // written without them, counted.
            if held.gpu.is_none() {
                if held.gpu_frame == Some(None) {
                    self.untimed += 1;
                } else if !all {
                    self.late += 1;
                }
            }
            self.write(&held.line, held.passes, held.gpu.as_deref());
        }
    }

    /// One row, the device passes' CPU cells and its GPU cells after it
    /// (empty where they are `None`), handed to the writer (B11: on its own
    /// thread, never waited for).
    fn write(&mut self, line: &str, passes: Option<([f64; 3], u32)>, gpu: Option<&str>) {
        let Some(out) = self.out.as_mut() else {
            return;
        };
        let passes = match passes {
            Some((ms, count)) => format!("{:.4},{:.4},{:.4},{count}", ms[0], ms[1], ms[2]),
            None => ",,,".to_owned(),
        };
        let empty;
        let gpu = match gpu {
            Some(gpu) => gpu,
            None => {
                empty = Timed::empty_fields();
                &empty
            }
        };
        match out.row(format!("{line},{passes},{gpu}")) {
            Ok(()) => self.rows += 1,
            Err(error) => {
                println!(
                    "vr: the trace {} stopped after {} rows ({error})",
                    self.path.display(),
                    self.rows
                );
                self.out = None;
            }
        }
    }

    /// The rows handed to the writer.
    #[cfg(test)]
    #[must_use]
    pub fn rows(&self) -> u64 {
        self.rows
    }
}

impl Drop for Trace {
    fn drop(&mut self) {
        self.write_held(true);
        if let Some(mut out) = self.out.take() {
            let finished = out.finish();
            println!(
                "vr: the trace {} holds {} frames; {} rows dropped for a writer held past its queue's {} rows; {} frames' GPU timings not taken (the timers' sets all in flight) and {} not back within {GPU_LAG} frames, written without them{}",
                self.path.display(),
                finished.written,
                finished.dropped,
                writer::QUEUE_ROWS,
                self.untimed,
                self.late,
                finished.error.map_or_else(String::new, |e| format!(
                    "; the writing stopped early ({e})"
                ))
            );
        }
    }
}

/// The trace's writer (B11): its rows on a thread of their own.
#[path = "vr_trace_writer.rs"]
pub mod writer;

/// The columns each eye adds, after its `e<n>_` prefix.
const EYE_COLUMNS: &[&str] = &[
    "raw_qx",
    "raw_qy",
    "raw_qz",
    "raw_qw",
    "raw_px",
    "raw_py",
    "raw_pz",
    "fov_l",
    "fov_r",
    "fov_u",
    "fov_d",
    "turn_qx",
    "turn_qy",
    "turn_qz",
    "turn_qw",
    "place_x",
    "place_y",
    "place_z",
    "fwd_x",
    "fwd_y",
    "fwd_z",
    "up_x",
    "up_y",
    "up_z",
    "off_x",
    "off_y",
    "off_z",
    "cock_off_x",
    "cock_off_y",
    "cock_off_z",
    "eye_x",
    "eye_y",
    "eye_z",
    "eye64_x",
    "eye64_y",
    "eye64_z",
    "viewt_x",
    "viewt_y",
    "viewt_z",
    "ground_anchor_x",
    "ground_anchor_z",
    "ground_eye_x",
    "ground_eye_y",
    "ground_eye_z",
    "hud_x",
    "hud_y",
    "hud_z",
    "hud_px",
    "hud_py",
    "aim_px",
    "aim_py",
];

/// **The stall instrument's frame columns** (B7), before each phase's
/// `split_<phase>_ms` ([`crate::vr_stall::PHASES`]): the interval from the
/// last frame handed back, the phase a stall over 100 ms fell in, the
/// window's and device events between frames, the page faults over the
/// interval, and the process's working set and committed memory.
pub const STALL_COLUMNS: [&str; 7] = [
    "interval_ms",
    "stall_phase",
    "window_events",
    "device_events",
    "page_faults",
    "working_set_mb",
    "committed_mb",
];

/// **The tail's columns** (B10), after the phases and before each tail
/// phase's `tail_<phase>_ms` ([`crate::vr_stall::TAIL_PHASES`]): the tail
/// phase that took the most of the last frame's tail, the thread's kernel
/// and user time over that tail, and the machine's available physical
/// memory and commit left at the hand-back.
pub const TAIL_COLUMNS: [&str; 5] = [
    "tail_phase",
    "tail_kernel_ms",
    "tail_user_ms",
    "available_physical_mb",
    "commit_left_mb",
];

/// **A tail's words for the stall line** (B10): its largest phase and the
/// thread's time over it.
fn tail_words(split: &crate::vr_stall::Split) -> String {
    let largest = split.tail_phase.and_then(|name| {
        crate::vr_stall::TAIL_PHASES
            .iter()
            .position(|p| *p == name)
            .and_then(|k| split.tail[k])
            .map(|ms| format!("; of the tail, {ms:.1} ms in {name}"))
    });
    let cpu = split.tail_cpu.map(|(kernel, user)| {
        format!(
            ", the thread running {:.1} ms of it ({kernel:.1} in the kernel)",
            kernel + user
        )
    });
    format!("{}{}", largest.unwrap_or_default(), cpu.unwrap_or_default())
}

/// **The trace's header**: the frame's columns, then each eye's.
#[must_use]
pub fn header() -> String {
    let mut columns: Vec<String> = [
        "frame",
        "wait_start_ns",
        "wait_end_ns",
        "located_ns",
        "end_start_ns",
        "end_done_ns",
        "display_ns",
        "period_ns",
        "display_delta_ns",
        "should_render",
        "accepted",
        "world",
        "view_flags",
        "steps",
        "alpha",
        "tick",
        "anchor_x",
        "anchor_y",
        "anchor_z",
        "recentred",
        "ref_qx",
        "ref_qy",
        "ref_qz",
        "ref_qw",
        "ref_px",
        "ref_py",
        "ref_pz",
        "lean_x",
        "lean_y",
        "lean_z",
        "lean_clamped",
        "hud_anchor",
        "hud_distance_m",
        "hud_size_deg",
        "hud_dash_hide",
        "hud_pitch_down_deg",
        "hud_hide",
        "hud_layout",
        "compass_yaw_deg",
        "compass_pitch_deg",
        "compass_tilt_deg",
        "weapons_yaw_deg",
        "weapons_pitch_deg",
        "weapons_tilt_deg",
        "lance_yaw_deg",
        "lance_pitch_deg",
        "lance_tilt_deg",
        "hud_gaze_yaw_deg",
        "hud_gaze_below_deg",
        "hud_dash_edge_deg",
        "hud_hide_below_deg",
        "hud_show_above_deg",
        "hud_hide_scope",
        "compass_lean_deg",
        "weapons_lean_deg",
        "lance_lean_deg",
        "map_on_display",
        "cockpit_ride_cm",
        "map_drift_px",
        "compass_drift_px",
        "weapons_drift_px",
        "lance_drift_px",
        "stepped_ns",
        "compose_ns",
        "composed_ns",
        "presented_ns",
    ]
    .iter()
    .map(|c| (*c).to_owned())
    .collect();
    // **The stall instrument's columns** (B7, `vr_stall`).
    columns.extend(STALL_COLUMNS.iter().map(|c| (*c).to_owned()));
    columns.extend(
        crate::vr_stall::PHASES
            .iter()
            .map(|p| format!("split_{p}_ms")),
    );
    // **The tail's split** (B10).
    columns.extend(TAIL_COLUMNS.iter().map(|c| (*c).to_owned()));
    columns.extend(
        crate::vr_stall::TAIL_PHASES
            .iter()
            .map(|p| format!("tail_{p}_ms")),
    );
    columns.extend(
        crate::FrameProfile::PHASES
            .iter()
            .map(|p| format!("cpu_{p}_ms")),
    );
    for eye in 0..EYES {
        columns.extend(EYE_COLUMNS.iter().map(|c| format!("e{eye}_{c}")));
    }
    columns.extend(
        crate::hardware::gpu_timer::CpuPart::ALL
            .iter()
            .map(|p| format!("cpu_{}_ms", p.column())),
    );
    columns.push("cpu_passes".to_owned());
    columns.push(Timed::header());
    columns.join(",")
}

/// A value, or nothing.
fn opt<T: std::fmt::Debug>(value: Option<T>) -> String {
    value.map_or_else(String::new, |v| format!("{v:?}"))
}

/// Values printed so that each reads back to the bit (`{:?}` is Rust's
/// shortest round-trip form), or as many empty cells.
fn cells<T: std::fmt::Debug + Copy, const N: usize>(values: Option<[T; N]>) -> Vec<String> {
    match values {
        Some(values) => values.iter().map(|v| format!("{v:?}")).collect(),
        None => vec![String::new(); N],
    }
}

fn vec3(v: Vec3) -> [f32; 3] {
    [v.x, v.y, v.z]
}

/// **One row**, `end_start` and `end_done` the hand-back's clock.
fn row_line(row: &Row, end_start: i64, end_done: i64, world: bool, accepted: bool) -> String {
    let simulation = row.simulation;
    let mut out: Vec<String> = vec![
        row.frame.to_string(),
        row.wait_start.to_string(),
        row.wait_end.to_string(),
        opt(row.located),
        end_start.to_string(),
        end_done.to_string(),
        row.display_time.to_string(),
        row.period.to_string(),
        opt(row.display_delta),
        u8::from(row.should_render).to_string(),
        u8::from(accepted).to_string(),
        u8::from(world).to_string(),
        opt(row.flags),
        opt(simulation.map(|s| s.steps)),
        opt(simulation.map(|s| s.alpha)),
        opt(simulation.map(|s| s.tick)),
    ];
    out.extend(cells(simulation.map(|s| s.anchor)));
    out.push(row.recentred.unwrap_or("").replace(',', ";"));
    out.extend(cells(row.reference.map(|r| r.orientation)));
    out.extend(cells(row.reference.map(|r| r.position)));
    let lean = row.composed.as_ref().map(|(_, lean)| lean);
    out.extend(cells(lean.map(|l| l.head)));
    out.push(opt(lean.map(|l| l.clamped)));
    out.push(row.hud.map_or("", |h| h.anchor.word()).to_owned());
    out.push(opt(row
        .hud
        .map(|h| f32::from(h.placement.distance_cm) / 100.0)));
    out.push(opt(row.hud.map(|h| h.placement.size_degrees)));
    out.push(
        row.hud
            .map_or("", |h| if h.placement.dash_hide { "on" } else { "off" })
            .to_owned(),
    );
    out.push(opt(row.hud.and_then(|h| h.pitch_down)));
    out.push(opt(row.hud.map(|h| h.hide)));
    out.push(row.layout.map_or("", |l| l.layout.word()).to_owned());
    for k in 0..crate::vr_hud_place::layout::PLACED.len() {
        let placed = row.layout.map(|l| l.placed[k]);
        out.extend(cells(placed.map(|p| [p.yaw, p.pitch, p.tilt])));
    }
    // **The dash glance where the head looks, the panels' lean and the map
    // on the centre display** (B5).
    let gaze = row.hud.and_then(|h| h.gaze);
    let at = row.hud.and_then(|h| h.at);
    out.push(opt(gaze.map(|g| g.yaw)));
    out.push(opt(gaze.map(|g| g.below)));
    out.push(opt(at.and_then(|t| t.edge)));
    out.push(opt(at.map(|t| t.hide_below)));
    out.push(opt(at.map(|t| t.show_above)));
    out.push(
        row.hud
            .map_or("", |h| if h.centre_only { "centre" } else { "all" })
            .to_owned(),
    );
    for k in 0..crate::vr_hud_place::layout::PLACED.len() {
        out.push(opt(row.layout.map(|l| l.placed[k].lean)));
    }
    out.push(opt(row.hud.map(|h| u8::from(h.map_on_display))));
    // **What rides the cockpit, and how far B5's placement stood off it**
    // (B6).
    out.push(opt(row.hud.and_then(|h| h.ride_cm)));
    out.push(opt(row.hud.and_then(|h| h.map_drift_px)));
    for k in 0..crate::vr_hud_place::layout::PLACED.len() {
        out.push(opt(row.layout.and_then(|l| l.placed[k].drift_px)));
    }
    out.extend(row.phases.iter().map(|at| opt(*at)));
    // **The stall instrument** (B7): `STALL_COLUMNS`, then each phase.
    let ms = |v: Option<f64>| v.map_or_else(String::new, |v| format!("{v:.3}"));
    #[allow(clippy::cast_precision_loss)]
    let mb =
        |v: Option<u64>| v.map_or_else(String::new, |v| format!("{:.1}", v as f64 / 1_048_576.0));
    let split = &row.split;
    out.push(ms(split.interval));
    out.push(split.stall.unwrap_or("").to_owned());
    out.push(split.window_events.to_string());
    out.push(split.device_events.to_string());
    out.push(opt(row.faults));
    out.push(mb(row.memory.map(|m| m.working_set)));
    out.push(mb(row.memory.map(|m| m.committed)));
    out.extend(split.phases.iter().map(|p| ms(*p)));
    // **The tail's split** (B10): `TAIL_COLUMNS`, then each tail phase.
    out.push(split.tail_phase.unwrap_or("").to_owned());
    out.push(ms(split.tail_cpu.map(|(k, _)| k)));
    out.push(ms(split.tail_cpu.map(|(_, u)| u)));
    out.push(mb(row.memory.and_then(|m| m.available_physical)));
    out.push(mb(row.memory.and_then(|m| m.commit_left)));
    out.extend(split.tail.iter().map(|p| ms(*p)));
    match &row.cpu {
        Some(cpu) if cpu.len() == crate::FrameProfile::PHASES.len() => {
            out.extend(cpu.iter().map(|ms| format!("{ms:.4}")));
        }
        _ => out.extend(std::iter::repeat_n(
            String::new(),
            crate::FrameProfile::PHASES.len(),
        )),
    }
    for eye in 0..EYES {
        out.extend(eye_cells(row, eye));
    }
    out.join(",")
}

/// One eye's cells, [`EYE_COLUMNS`] of them.
fn eye_cells(row: &Row, eye: usize) -> Vec<String> {
    let raw = row.raw.map(|views| views[eye]);
    let composed = row
        .composed
        .as_ref()
        .map(|(views, lean)| (views[eye], lean.eyes[eye]));
    let anchor = row
        .simulation
        .map(|s| Vec3::new(s.anchor[0], s.anchor[1], s.anchor[2]));
    let mut out = Vec::with_capacity(EYE_COLUMNS.len());
    out.extend(cells(raw.map(|v| v.orientation)));
    out.extend(cells(raw.map(|v| v.position)));
    out.extend(cells(
        raw.map(|v| [v.fov.left, v.fov.right, v.fov.up, v.fov.down]),
    ));
    out.extend(cells(composed.map(|(_, stage)| stage.turn)));
    out.extend(cells(composed.map(|(_, stage)| stage.place)));
    out.extend(cells(composed.map(|(view, _)| vec3(view.forward))));
    out.extend(cells(composed.map(|(view, _)| vec3(view.up))));
    out.extend(cells(composed.map(|(view, _)| vec3(view.offset))));
    out.extend(cells(composed.map(|(view, _)| {
        vec3(view.cockpit.map_or(view.offset, |aim| aim.offset))
    })));
    let placed = composed
        .zip(anchor)
        .map(|((view, _), anchor)| (view, anchor, view.eye_of(anchor), view.eye_f64(anchor)));
    out.extend(cells(placed.map(|(_, _, eye, _)| vec3(eye))));
    out.extend(cells(placed.map(|(_, _, _, eye64)| eye64)));
    out.extend(cells(placed.map(|(view, anchor, _, _)| {
        let m = view.view_matrix(anchor).0;
        [m[3], m[7], m[11]]
    })));
    // **The relief ground's rebasing**, as `relief_ground` takes it: the
    // view's `f32` eye widened, its whole-unit anchor, and the eye less it.
    let ground = placed.map(|(_, _, eye, _)| {
        let at = [f64::from(eye.x), f64::from(eye.y), f64::from(eye.z)];
        let anchor = crate::terrain_tiles::anchor(at);
        (anchor, crate::terrain_tiles::eye_from(anchor, at))
    });
    out.extend(cells(ground.map(|(anchor, _)| [anchor[0], anchor[2]])));
    out.extend(cells(ground.map(|(_, eye)| eye)));
    // **The status HUD's placement in this eye** (N06).
    let hud = row.hud.map(|h| h.eyes[eye]);
    out.extend(cells(hud.map(|h| h.centre)));
    out.extend(cells(hud.and_then(|h| h.pixel)));
    out.extend(cells(hud.and_then(|h| h.aim)));
    debug_assert_eq!(out.len(), EYE_COLUMNS.len());
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::views::{self, Lens, Tangents};
    use crate::vr_head::{self, HeadFrames};
    use mercs_render::camera::direction;
    use mercs_xr::session::frame_loop::{FrameTiming, HeadPose, StandIn};

    fn begun(display: i64) -> BegunFrame {
        BegunFrame {
            timing: FrameTiming {
                display_time_nanos: display,
                period_nanos: 11_111_111,
                should_render: true,
            },
            waited: std::time::Duration::from_micros(250),
        }
    }

    /// **A frame's row reads back to the bit**: the header and each row
    /// have one cell per column, the raw `f32` pose and the composed
    /// offsets read back exactly, and a frame with no views leaves their
    /// cells empty rather than inventing them.
    #[test]
    fn a_traced_frame_reads_back_to_the_bit() {
        let dir = std::env::temp_dir().join(format!("mercs-vr-trace-{}", std::process::id()));
        let path = dir.join("trace.csv");
        let eyes = StandIn::eyes_at(
            HeadPose {
                yaw_degrees: 12.345_678,
                pitch_degrees: -3.25,
                roll_degrees: 0.5,
                position: [0.012_345_67, -0.001, 0.000_1],
            },
            1.0,
        );
        let forward = direction(37.0, -2.0);
        let reference = vr_head::reference_of(&Pose::between(&eyes[0], &eyes[1]));
        let (views, lean) = vr_head::compose(
            &HeadFrames::plain(forward),
            &reference,
            &eyes,
            None,
            views::side_by_side(8, 8),
        );
        let anchor = [164_677.3_f32, 812.25, -98_123.7];
        {
            let mut trace = Trace::create(path.clone()).expect("the trace is made");
            let now = Instant::now();
            trace.begun(1, &begun(1_000_000_000), now, None);
            trace.located(now, &eyes, Some(0xF));
            trace.reference(Some(reference), Some("at the session's first located pose"));
            trace.simulation(Simulation {
                steps: 2,
                alpha: 0.375,
                tick: 181,
                anchor,
            });
            trace.composed(&views, &lean);
            let placed = crate::vr_hud_place::Resolved::default();
            let plane =
                crate::vr_hud_place::plane(&placed, vr_head::Frame::looking(forward), &views);
            crate::vr_hud_place::note(Some(crate::vr_hud_place::Noted {
                pitch_down: Some(22.5),
                hide: 0.375,
                gaze: Some(crate::vr_hud_place::glance::Gaze {
                    yaw: 30.25,
                    below: 22.5,
                }),
                at: Some(crate::vr_hud_place::glance::Thresholds {
                    edge: Some(9.5),
                    hide_below: 14.5,
                    show_above: 8.5,
                }),
                centre_only: true,
                map_on_display: true,
                ride_cm: Some(1.5),
                map_drift_px: Some(23.25),
                ..crate::vr_hud_place::noted(&placed, &plane, &views, None)
            }));
            {
                use crate::vr_hud_place::layout::{ElementNote, Layout, Noted, note};
                note(Some(Noted {
                    layout: Layout::Helmet,
                    placed: [
                        ElementNote {
                            yaw: 0.0,
                            pitch: 14.0,
                            tilt: 0.0,
                            lean: 0.0,
                            drift_px: Some(0.75),
                        },
                        ElementNote {
                            yaw: 12.5,
                            pitch: 1.0,
                            tilt: -0.5,
                            lean: 37.25,
                            drift_px: None,
                        },
                        ElementNote {
                            yaw: -26.5,
                            pitch: 1.0,
                            tilt: 0.5,
                            lean: 14.5,
                            drift_px: None,
                        },
                    ],
                }));
            }
            trace.ended(now, now, true, true);
            // A frame the runtime did not want drawn: no views.
            trace.begun(2, &begun(1_011_111_111), now, Some(11_111_111));
            trace.ended(now, now, false, true);
            assert_eq!(trace.rows(), 2);
        }
        let text = std::fs::read_to_string(&path).expect("the trace reads");
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(lines.len(), 3);
        let columns: Vec<&str> = lines[0].split(',').collect();
        let gpu_columns = Timed::header().split(',').count();
        assert_eq!(
            columns.len(),
            66 + STALL_COLUMNS.len()
                + crate::vr_stall::PHASES.len()
                + TAIL_COLUMNS.len()
                + crate::vr_stall::TAIL_PHASES.len()
                + crate::FrameProfile::PHASES.len()
                + EYES * EYE_COLUMNS.len()
                + 4
                + gpu_columns
        );
        let column = |name: &str| {
            columns
                .iter()
                .position(|c| *c == name)
                .unwrap_or_else(|| panic!("no column {name}"))
        };
        // The stall instrument (B7): the second frame's interval from the
        // first's hand-back, its phases (the wait among them) and the page
        // faults over it, each in its column.
        let second: Vec<&str> = lines[2].split(',').collect();
        assert_eq!(second[column("interval_ms")], "0.000");
        assert!(second[column("split_wait_ms")].parse::<f64>().is_ok());
        assert!(second[column("split_end_ms")].parse::<f64>().is_ok());
        assert_eq!(second[column("stall_phase")], "");
        #[cfg(windows)]
        assert!(second[column("page_faults")].parse::<u64>().is_ok());
        for line in &lines[1..] {
            assert_eq!(line.split(',').count(), columns.len(), "{line}");
        }
        let first: Vec<&str> = lines[1].split(',').collect();
        let read = |name: &str| first[column(name)].parse::<f32>().expect(name);
        assert_eq!(read("e0_raw_px"), eyes[0].position[0]);
        assert_eq!(read("e1_raw_qy"), eyes[1].orientation[1]);
        assert_eq!(read("e1_off_x"), views[1].offset.x);
        assert_eq!(
            read("e0_eye_z"),
            views[0]
                .eye_of(Vec3::new(anchor[0], anchor[1], anchor[2]))
                .z
        );
        assert_eq!(first[column("steps")], "2");
        // The HUD's stage: the default distance ahead of each eye (10 m
        // since 2026-10-12), its middle in the eye; no aim was noted, so its
        // cells are empty.
        assert_eq!(first[column("hud_anchor")], "head");
        let ahead = f32::from(crate::vr_hud_place::DEFAULT_DISTANCE_CM) / 100.0;
        assert!(
            (read("e0_hud_z") - ahead).abs() < 1e-4 * ahead,
            "{}",
            read("e0_hud_z")
        );
        assert!(read("e1_hud_px") > 0.0);
        // The glance (N15): on by default since B5, with the pitch and the
        // hide as noted.
        assert_eq!(first[column("hud_dash_hide")], "on");
        assert_eq!(read("hud_pitch_down_deg"), 22.5);
        assert_eq!(read("hud_hide"), 0.375);
        // The layout (N20): its word and each placed element's pin.
        assert_eq!(first[column("hud_layout")], "helmet");
        assert_eq!(read("compass_pitch_deg"), 14.0);
        assert_eq!(read("weapons_yaw_deg"), 12.5);
        assert_eq!(read("lance_tilt_deg"), 0.5);
        // B5: the gaze where it looks, the thresholds there, what the hide
        // fades, each element's lean and the map on the centre display.
        assert_eq!(read("hud_gaze_yaw_deg"), 30.25);
        assert_eq!(read("hud_gaze_below_deg"), 22.5);
        assert_eq!(read("hud_dash_edge_deg"), 9.5);
        assert_eq!(read("hud_hide_below_deg"), 14.5);
        assert_eq!(read("hud_show_above_deg"), 8.5);
        assert_eq!(first[column("hud_hide_scope")], "centre");
        assert_eq!(read("compass_lean_deg"), 0.0);
        assert_eq!(read("weapons_lean_deg"), 37.25);
        assert_eq!(read("lance_lean_deg"), 14.5);
        assert_eq!(read("cockpit_ride_cm"), 1.5);
        assert_eq!(read("map_drift_px"), 23.25);
        assert_eq!(read("compass_drift_px"), 0.75);
        assert_eq!(first[column("weapons_drift_px")], "");
        assert_eq!(first[column("map_on_display")], "1");
        assert_eq!(first[column("e0_aim_px")], "");
        assert_eq!(first[column("view_flags")], "15");
        assert_eq!(first[column("display_delta_ns")], "");
        // The relief ground's anchor is the eye's whole unit, and the eye
        // less it under a unit.
        let ground = read("e0_ground_eye_x");
        assert!((0.0..1.0).contains(&ground), "{ground}");
        let second: Vec<&str> = lines[2].split(',').collect();
        assert_eq!(second[column("display_delta_ns")], "11111111");
        assert_eq!(second[column("e0_raw_px")], "");
        assert_eq!(second[column("e1_eye64_z")], "");
        assert_eq!(second[column("hud_anchor")], "", "no HUD noted, no cells");
        assert_eq!(
            second[column("hud_layout")],
            "",
            "no layout noted, no cells"
        );
        assert_eq!(second[column("compass_yaw_deg")], "");
        assert_eq!(second[column("hud_gaze_yaw_deg")], "");
        assert_eq!(second[column("weapons_lean_deg")], "");
        assert_eq!(second[column("map_on_display")], "");
        let _ = std::fs::remove_dir_all(&dir);
        // The lens is the eye's own field (a check that the trace's views
        // are the composition's, not a stand-in for them).
        assert_eq!(
            views[0].lens,
            Lens::OffAxis(Tangents::of_angles(
                eyes[0].fov.left,
                eyes[0].fov.right,
                eyes[0].fov.down,
                eyes[0].fov.up
            ))
        );
    }

    /// **The lever is off unless it names a file.**
    #[test]
    fn the_lever_is_off_unless_it_names_a_file() {
        // Read through `from_env` only when set; an empty value is off.
        if std::env::var(TRACE_ENV).is_err() {
            assert!(Trace::from_env().is_none());
        }
    }

    /// **A file system that holds every call** for `hold` (a `WriteFile`
    /// the system keeps, as the owner's traces show), keeping what it was
    /// given and counting the calls.
    #[derive(Clone)]
    struct HeldDisk {
        hold: std::time::Duration,
        bytes: std::sync::Arc<std::sync::Mutex<Vec<u8>>>,
        calls: std::sync::Arc<std::sync::atomic::AtomicU64>,
    }

    impl HeldDisk {
        fn new(hold: std::time::Duration) -> Self {
            Self {
                hold,
                bytes: std::sync::Arc::default(),
                calls: std::sync::Arc::default(),
            }
        }

        fn lines(&self) -> Vec<String> {
            String::from_utf8(self.bytes.lock().unwrap().clone())
                .unwrap()
                .lines()
                .map(str::to_owned)
                .collect()
        }
    }

    impl std::io::Write for HeldDisk {
        fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
            self.calls
                .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            std::thread::sleep(self.hold);
            self.bytes.lock().unwrap().extend_from_slice(buf);
            Ok(buf.len())
        }

        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    /// **The trace never waits on its file** (B11, the owner's stutter):
    /// the frames' tails as the flight runs them with the GPU timers on
    /// (each row handed back, held, then written as the timers' frame comes
    /// back: the tail's `row` and `trace_gpu` phases), over a file system
    /// that holds every call 60 ms. **The control**: written on the window's
    /// thread (`MERCS_VR_TRACE_WRITER=inline`, the writer before B11) the
    /// frames whose rows reach the file wait the hold (one in three of a
    /// flight's 2.2 KB rows; fewer of these shorter ones); on the writer's
    /// thread none waits, though it calls the file system as it flushes,
    /// and every row still reaches the file in order after the header.
    /// Printed: the waits per frame each way.
    #[test]
    fn the_trace_never_waits_on_its_file() {
        use std::time::Duration;
        // Past two of the writer's flushes (every 90 rows), so its thread
        // calls the held file system while the frames run.
        const FRAMES: u64 = 200;
        let hold = Duration::from_millis(60);
        let mut waits = Vec::new();
        for mode in [writer::Mode::Inline, writer::Mode::Thread] {
            let disk = HeldDisk::new(hold);
            let mut trace = Trace::start(
                PathBuf::from("held-disk.csv"),
                Box::new(disk.clone()),
                mode,
                writer::QUEUE_ROWS,
            )
            .expect("the trace starts");
            trace.expect_gpu = true;
            let (mut waited, mut longest) = (0_u32, Duration::ZERO);
            for frame in 1..=FRAMES {
                let now = Instant::now();
                #[allow(clippy::cast_possible_wrap)]
                trace.begun(frame, &begun(frame as i64 * 11_111_111), now, None);
                let tail = Instant::now();
                trace.ended(now, now, true, true);
                trace.gpu(&FlightFrame::default());
                let took = tail.elapsed();
                longest = longest.max(took);
                if took >= hold / 2 {
                    waited += 1;
                }
            }
            assert_eq!(trace.rows(), FRAMES, "{mode:?}: every row handed on");
            drop(trace);
            let lines = disk.lines();
            assert_eq!(
                lines.len() as u64,
                FRAMES + 1,
                "{mode:?}: the header and every row"
            );
            assert_eq!(lines[0], header(), "{mode:?}: the header first");
            for (k, line) in lines[1..].iter().enumerate() {
                assert!(
                    line.starts_with(&format!("{},", k + 1)),
                    "{mode:?}: row {} in order",
                    k + 1
                );
            }
            println!(
                "b11 trace writer: {mode:?}: {waited} of {FRAMES} frames' tails waited the file system's {} ms hold (the longest tail {:.1} ms); {} calls on the file system",
                hold.as_millis(),
                longest.as_secs_f64() * 1e3,
                disk.calls.load(std::sync::atomic::Ordering::Relaxed)
            );
            waits.push(waited);
        }
        assert!(
            waits[0] > 0,
            "the control: written on the window's thread, a frame waits on the file"
        );
        assert_eq!(waits[1], 0, "on the writer's thread, no frame waits");
    }
}

/// The tracked view's regression cases (N07): small motion, an origin
/// boundary, the eyes' consistency, and the drawn picture under a creep.
#[cfg(test)]
#[path = "vr_motion_tests.rs"]
mod motion_tests;

/// What the simulation does tick by tick round a landing (B6): counted
/// from the owner's recorded flight.
#[cfg(all(test, feature = "instruments"))]
#[path = "vr_landing_census_tests.rs"]
mod landing_census;
