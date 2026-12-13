//! **A flight's frame log** (item 17; the owner, 2026-10-29: the 3090
//! "achieves a held 144 hz at 5220 x 1440 most of the time (only dipping
//! when there are explosions on-screen and heavy lighting work)").
//!
//! The self-test's profile cannot say what a flight's frame costs: it
//! waits for the GPU every frame so that each phase is charged, and so adds
//! the CPU's frame to the GPU's, where a flight keeps two frames in flight
//! and overlaps them. And its means hide a dip. `MERCS_FRAME_LOG=<file>`
//! writes **one CSV row for every frame the window draws**, so a dip can
//! be found and charged:
//!
//! - **`interval_ms`**, the present before to this one's: what is seen.
//! - **`compose_ms`**, the frame's start to the present being asked for
//!   (the input, the simulation's steps, the drawing recorded and
//!   submitted: the CPU's frame), and **`present_ms`**, the present itself
//!   (where vsync, or a GPU two frames behind, holds the CPU).
//! - **`steps`**, the simulation steps the frame ran.
//! - **The CPU's frame in [`STAGES`]**: the frame's start to its steps done
//!   (the input and the simulation), to the sound pass done (the sky, the
//!   palette, the sounds), to the drawing begun (the cameras, the poses),
//!   the drawing (recorded and submitted); and within the drawing
//!   **`acquire_ms`**, the wait for the window's image (where vsync, or a
//!   GPU two frames behind, holds it), and the drawing's own phases
//!   (`FrameProfile::PHASES`, `phase_<name>_ms`).
//! - Where the GPU timers run in the flight (`MERCS_GPU_TIMERS=parts`,
//!   [`crate::hardware::gpu_timer`]), **the frame's GPU busy time, its
//!   span and each pass**, joined to the frame they timed when they come
//!   back (a frame or more later; after [`GPU_LAG`] frames the row is
//!   written without them).
//!
//! Every [`SUMMARY_SECONDS`] a line in the log: the intervals' median, 95th
//! and 99th percentile and worst, how many frames took longer than
//! [`DIP`] times the median, the CPU's compose and the GPU's busy time
//! alike, and the worst frame's own figures with its three largest passes.
//!
//! Nothing here waits on the GPU or changes a pixel.

use std::collections::VecDeque;
use std::io::Write;
use std::time::{Duration, Instant};

use crate::hardware::gpu_timer::{FlightFrame, Part};

/// `MERCS_FRAME_LOG=<file>`: the log's CSV.
pub const LEVER: &str = "MERCS_FRAME_LOG";
/// Frames a row waits for its GPU figures.
pub const GPU_LAG: u64 = 8;
/// The summary line's period.
pub const SUMMARY_SECONDS: f64 = 5.0;
/// A frame longer than this many times the period's median is a dip.
pub const DIP: f64 = 1.5;

/// One frame's figures; `gpu` its busy time, span and each pass in
/// [`Part::ALL`]'s order, once they came back.
#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    pub frame: u64,
    pub seconds: f64,
    pub interval: f64,
    pub compose: f64,
    pub present: f64,
    pub steps: u32,
    /// [`STAGES`]' milliseconds, then the acquire's.
    pub stages: [f64; STAGES.len() + 1],
    /// The drawing's phases, milliseconds (zero where not measured).
    pub phases: [f64; PHASES],
    pub timer_frame: Option<u64>,
    pub gpu: Option<Vec<f64>>,
}

/// The CPU frame's stages, each mark to the next: the steps, the sound
/// pass, the rest before the drawing, the drawing.
pub const STAGES: [&str; 4] = ["steps", "sound", "predraw", "draw"];
/// The drawing's phases.
const PHASES: usize = crate::FrameProfile::PHASES.len();

/// **A frame's moments** in the window's loop (`App::redraw`), and what
/// the device and the profile measured.
pub struct Marks {
    pub began: Instant,
    pub stepped: Instant,
    pub heard: Instant,
    pub drawing: Instant,
    pub composed: Instant,
    pub presented: Instant,
    pub acquire_seconds: f64,
    pub phases: Option<[f64; PHASES]>,
}

impl Row {
    fn csv(&self) -> String {
        let mut line = format!(
            "{},{:.4},{:.3},{:.3},{:.3},{}",
            self.frame, self.seconds, self.interval, self.compose, self.present, self.steps
        );
        for value in self.stages.iter().chain(&self.phases) {
            line.push_str(&format!(",{value:.3}"));
        }
        match &self.gpu {
            Some(gpu) => {
                for value in gpu {
                    line.push_str(&format!(",{value:.3}"));
                }
            }
            None => line.push_str(&",".repeat(Part::ALL.len() + 2)),
        }
        line
    }
}

/// The CSV's header.
#[must_use]
pub fn header() -> String {
    let mut line = "frame,seconds,interval_ms,compose_ms,present_ms,steps".to_owned();
    for stage in STAGES {
        line.push_str(&format!(",{stage}_ms"));
    }
    line.push_str(",acquire_ms");
    for phase in crate::FrameProfile::PHASES {
        line.push_str(&format!(",phase_{phase}_ms"));
    }
    line.push_str(",gpu_busy_ms,gpu_span_ms");
    for part in Part::ALL {
        line.push(',');
        line.push_str(part.column());
    }
    line
}

/// **The rows held for their GPU figures**, written in order: a row goes
/// once its figures are in, or [`GPU_LAG`] frames on without them, or at
/// once where it was not timed.
#[derive(Default)]
pub struct Joiner {
    held: VecDeque<Row>,
}

impl Joiner {
    /// `row` in; each of `timed` (timer frame, figures) onto the row it
    /// timed; the rows now due out.
    pub fn push(&mut self, row: Row, timed: Vec<(u64, Vec<f64>)>) -> Vec<Row> {
        let newest = row.frame;
        self.held.push_back(row);
        for (frame, gpu) in timed {
            if let Some(row) = self.held.iter_mut().find(|r| r.timer_frame == Some(frame)) {
                row.gpu = Some(gpu);
            }
        }
        let mut out = Vec::new();
        while let Some(front) = self.held.front() {
            let due = front.gpu.is_some()
                || front.timer_frame.is_none()
                || newest.saturating_sub(front.frame) >= GPU_LAG;
            if !due {
                break;
            }
            out.extend(self.held.pop_front());
        }
        out
    }
}

/// The value at share `p` of `sorted`.
fn at(sorted: &[f64], p: f64) -> f64 {
    if sorted.is_empty() {
        return 0.0;
    }
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        clippy::cast_precision_loss
    )]
    let index = ((sorted.len() - 1) as f64 * p).round() as usize;
    sorted[index]
}

fn spread(values: &[f64]) -> (String, f64) {
    let mut sorted = values.to_vec();
    sorted.sort_by(f64::total_cmp);
    let median = at(&sorted, 0.5);
    (
        format!(
            "median {median:.2} p95 {:.2} p99 {:.2} worst {:.2} ms",
            at(&sorted, 0.95),
            at(&sorted, 0.99),
            sorted.last().copied().unwrap_or(0.0)
        ),
        median,
    )
}

/// **A period's summary line** over `rows`, `seconds` long.
#[must_use]
pub fn summary(rows: &[Row], seconds: f64) -> String {
    let intervals: Vec<f64> = rows.iter().map(|r| r.interval).collect();
    let (interval, median) = spread(&intervals);
    let dips = rows.iter().filter(|r| r.interval > DIP * median).count();
    let (compose, _) = spread(&rows.iter().map(|r| r.compose).collect::<Vec<_>>());
    let busy: Vec<f64> = rows
        .iter()
        .filter_map(|r| r.gpu.as_ref().map(|g| g[0]))
        .collect();
    let gpu = if busy.is_empty() {
        "untimed (MERCS_GPU_TIMERS=parts times it)".to_owned()
    } else {
        spread(&busy).0
    };
    let worst = rows
        .iter()
        .max_by(|a, b| a.interval.total_cmp(&b.interval))
        .map(|w| {
            let passes = w.gpu.as_ref().map_or_else(String::new, |g| {
                let mut parts: Vec<(f64, &str)> = Part::ALL
                    .iter()
                    .enumerate()
                    .filter(|(_, p)| **p != Part::Between)
                    .map(|(k, p)| (g[k + 2], p.column()))
                    .collect();
                parts.sort_by(|a, b| b.0.total_cmp(&a.0));
                let top: Vec<String> = parts
                    .iter()
                    .take(3)
                    .map(|(ms, name)| format!("{name} {ms:.2}"))
                    .collect();
                format!(", GPU busy {:.2} ({})", g[0], top.join(", "))
            });
            let mut stages: Vec<(f64, String)> = STAGES
                .iter()
                .map(|s| (*s).to_owned())
                .chain(["acquire".to_owned()])
                .zip(w.stages)
                .map(|(name, ms)| (ms, name))
                .chain(
                    crate::FrameProfile::PHASES
                        .iter()
                        .zip(w.phases)
                        .map(|(name, ms)| (ms, format!("phase {name}"))),
                )
                .collect();
            stages.sort_by(|a, b| b.0.total_cmp(&a.0));
            let cpu: Vec<String> = stages
                .iter()
                .take(4)
                .map(|(ms, name)| format!("{name} {ms:.2}"))
                .collect();
            format!(
                "; the worst, frame {} at {:.1} s: {:.2} ms, compose {:.2} ({}), present {:.2}, {} steps{passes}",
                w.frame,
                w.seconds,
                w.interval,
                w.compose,
                cpu.join(", "),
                w.present,
                w.steps
            )
        })
        .unwrap_or_default();
    format!(
        "frame log: {} frames in {seconds:.1} s: interval {interval}, {dips} over {DIP}x the median; compose {compose}; GPU busy {gpu}{worst}",
        rows.len()
    )
}

/// **The log**: its file, the joiner, and the period's rows.
pub struct FrameLog {
    out: std::io::BufWriter<std::fs::File>,
    started: Instant,
    last_present: Option<Instant>,
    frames: u64,
    joiner: Joiner,
    period: Vec<Row>,
    since: Option<Instant>,
}

impl FrameLog {
    /// From [`LEVER`]; `None` unset, or said once where the file cannot be
    /// made.
    #[must_use]
    pub fn open() -> Option<Self> {
        let path = std::env::var_os(LEVER).filter(|p| !p.is_empty())?;
        let path = std::path::PathBuf::from(path);
        let made = std::fs::File::create(&path).and_then(|file| {
            let mut out = std::io::BufWriter::new(file);
            writeln!(out, "{}", header())?;
            Ok(out)
        });
        match made {
            Ok(out) => {
                println!(
                    "frame log: every frame to {} ({})",
                    path.display(),
                    if std::env::var(crate::hardware::gpu_timer::FLIGHT_ENV).is_ok() {
                        "with the GPU timers"
                    } else {
                        "no GPU figures: MERCS_GPU_TIMERS=parts adds them"
                    }
                );
                Some(Self {
                    out,
                    started: Instant::now(),
                    last_present: None,
                    frames: 0,
                    joiner: Joiner::default(),
                    period: Vec::new(),
                    since: None,
                })
            }
            Err(error) => {
                println!("frame log: {} not made ({error})", path.display());
                None
            }
        }
    }

    /// **A frame drawn**, at `marks`, after `steps`; `ended` the GPU
    /// timers' frame end.
    pub fn frame(&mut self, marks: &Marks, steps: u32, ended: &FlightFrame) {
        let ms = |d: Duration| d.as_secs_f64() * 1e3;
        let Marks {
            began,
            stepped,
            heard,
            drawing,
            composed,
            presented,
            ..
        } = *marks;
        let interval = self
            .last_present
            .map_or(0.0, |last| ms(presented.duration_since(last)));
        self.last_present = Some(presented);
        self.frames += 1;
        let row = Row {
            frame: self.frames,
            seconds: presented.duration_since(self.started).as_secs_f64(),
            interval,
            compose: ms(composed.duration_since(began)),
            present: ms(presented.duration_since(composed)),
            steps,
            stages: [
                ms(stepped.duration_since(began)),
                ms(heard.duration_since(stepped)),
                ms(drawing.duration_since(heard)),
                ms(composed.duration_since(drawing)),
                marks.acquire_seconds * 1e3,
            ],
            phases: marks.phases.map_or([0.0; PHASES], |p| p.map(|s| s * 1e3)),
            timer_frame: ended.frame,
            gpu: None,
        };
        let timed = ended
            .timed
            .iter()
            .map(|t| {
                let mut gpu = vec![t.busy(), t.span()];
                gpu.extend(Part::ALL.iter().map(|p| t.row(*p, None)));
                (t.frame, gpu)
            })
            .collect();
        for row in self.joiner.push(row, timed) {
            let _ = writeln!(self.out, "{}", row.csv());
            // The first frame has no interval before it.
            if row.frame > 1 {
                self.period.push(row);
            }
        }
        let since = *self.since.get_or_insert(presented);
        let seconds = presented.duration_since(since).as_secs_f64();
        if seconds >= SUMMARY_SECONDS && !self.period.is_empty() {
            println!("{}", summary(&self.period, seconds));
            self.period.clear();
            self.since = Some(presented);
            let _ = self.out.flush();
        }
    }
}

impl Drop for FrameLog {
    fn drop(&mut self) {
        let _ = self.out.flush();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(frame: u64, timer_frame: Option<u64>, interval: f64) -> Row {
        Row {
            frame,
            seconds: 0.0,
            interval,
            compose: 3.0,
            present: 1.0,
            steps: 1,
            stages: [0.5, 0.2, 0.1, 2.2, 0.0],
            phases: [0.0; PHASES],
            timer_frame,
            gpu: None,
        }
    }

    /// **A frame's GPU figures join it when they come back**, the rows kept
    /// in order; one that never comes back goes out without them.
    #[test]
    fn a_row_waits_for_its_figures_in_order() {
        let mut joiner = Joiner::default();
        let figures = |v: f64| vec![v; Part::ALL.len() + 2];
        assert!(joiner.push(row(1, Some(10), 7.0), vec![]).is_empty());
        assert!(joiner.push(row(2, Some(11), 7.0), vec![]).is_empty());
        // Frame 11's come back first: held behind frame 10's row.
        assert!(
            joiner
                .push(row(3, Some(12), 7.0), vec![(11, figures(2.0))])
                .is_empty()
        );
        let out = joiner.push(row(4, Some(13), 7.0), vec![(10, figures(1.0))]);
        assert_eq!(out.iter().map(|r| r.frame).collect::<Vec<_>>(), [1, 2]);
        assert_eq!(out[0].gpu.as_ref().map(|g| g[0]), Some(1.0));
        assert_eq!(out[1].gpu.as_ref().map(|g| g[0]), Some(2.0));
        // Frame 12's never come: out after GPU_LAG frames, untimed.
        let mut late = Vec::new();
        for frame in 5..5 + GPU_LAG {
            late.extend(joiner.push(row(frame, None, 7.0), vec![(13, figures(3.0))]));
        }
        assert_eq!(late[0].frame, 3);
        assert_eq!(late[0].gpu, None);
        assert_eq!(late[1].frame, 4);
        assert!(late[1].gpu.is_some());
        // An untimed frame goes at once behind them.
        assert!(late.iter().any(|r| r.frame == 5));
    }

    #[test]
    fn a_rows_csv_has_every_column() {
        let columns = header().split(',').count();
        let mut timed = row(1, Some(1), 6.9);
        assert_eq!(timed.csv().split(',').count(), columns);
        timed.gpu = Some(vec![1.0; Part::ALL.len() + 2]);
        assert_eq!(timed.csv().split(',').count(), columns);
    }

    /// **The summary finds the dips** and says the worst frame's passes.
    #[test]
    fn the_summary_counts_dips_and_names_the_worst() {
        let mut rows: Vec<Row> = (1..=100).map(|f| row(f, None, 6.94)).collect();
        rows[40].interval = 14.0;
        rows[41].interval = 11.0;
        let mut gpu = vec![0.0; Part::ALL.len() + 2];
        gpu[0] = 12.5;
        let pass = Part::ALL
            .iter()
            .position(|p| *p != Part::Between)
            .unwrap_or(0);
        gpu[pass + 2] = 9.0;
        rows[40].gpu = Some(gpu);
        rows[40].stages[1] = 8.5;
        let line = summary(&rows, 5.0);
        assert!(
            line.contains("(sound 8.50, draw 2.20, steps 0.50"),
            "{line}"
        );
        assert!(line.contains("2 over 1.5x the median"), "{line}");
        assert!(line.contains("median 6.94"), "{line}");
        assert!(line.contains("the worst, frame 41"), "{line}");
        assert!(line.contains("GPU busy 12.50"), "{line}");
        assert!(
            line.contains(&format!("{} 9.00", Part::ALL[pass].column())),
            "{line}"
        );
    }
}
