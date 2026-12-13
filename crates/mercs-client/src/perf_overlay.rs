//! **The performance overlay** (the owner, 2026-11-30: "a framerate overlay
//! to the top left corner of the screen (togglable from graphics settings)
//! which also displays any other useful information"), the Graphics page's
//! *Performance overlay* row and `MERCS_PERF_OVERLAY`.
//!
//! A [`Meter`] is handed each flight frame's marks (its start, the drawing
//! recorded and submitted, the present, and the wait for the window's image
//! inside the drawing) and keeps the last second of them. Twice a second
//! it writes its lines, which the frame's tail draws after the HUD in the
//! top left corner through the HUD's own glyph atlas (`draw_perf_overlay`
//! in `main.rs`), on the GPU at the frame's size: no layer painted on the
//! CPU, no upload but the instances.
//!
//! - **The frame rate**, the mean frame and the worst of the last second.
//! - **Where the frame went**: the CPU's share (the frame's start to its
//!   present asked for, less the wait for the window's image) and the wait
//!   (that wait and the present: the GPU still drawing an earlier frame, or
//!   vsync holding it). A wait near the whole frame is a GPU-bound frame; a
//!   CPU share near it, a CPU-bound one.
//! - **The slow frames**: how many of the last second's took more than
//!   1.5 times its median, the hitch the frame log counts as a dip.
//! - **The sizes**: the frame, and the scene inside it under a render scale
//!   with its scale-up and anti-aliasing.
//! - **The display's pacing**: vsync, the frame cap.

use std::collections::VecDeque;
use std::time::{Duration, Instant};

/// How long a window of frames the figures are taken over.
pub const WINDOW: Duration = Duration::from_secs(1);
/// How often the lines are written again.
pub const REFRESH: Duration = Duration::from_millis(500);
/// A frame longer than this many times the window's median is slow.
pub const SLOW: f64 = 1.5;

/// One frame's figures, milliseconds.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Sample {
    at: Instant,
    interval: f64,
    cpu: f64,
    wait: f64,
}

/// What the lines say besides the timings.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Setup {
    pub frame: (u32, u32),
    /// The scene's size where it is drawn smaller than the frame, and the
    /// render scale's percent.
    pub scene: Option<((u32, u32), u8)>,
    /// The scale-up's name ("FSR ONE PASS"), where there is a scale-up.
    pub upscaling: &'static str,
    pub smaa: bool,
    pub vsync: bool,
    pub frame_cap: Option<u16>,
    /// The simulation's steps the frames have fallen behind.
    pub behind: u64,
}

/// **The overlay's figures**: the last second's frames, and the lines
/// written from them.
#[derive(Debug, Default)]
pub struct Meter {
    samples: VecDeque<Sample>,
    last_start: Option<Instant>,
    written: Option<Instant>,
}

/// The figures of a window of frames.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Figures {
    pub fps: f64,
    pub mean: f64,
    pub worst: f64,
    pub cpu: f64,
    pub wait: f64,
    pub slow: usize,
}

impl Meter {
    /// **A frame's marks**: its start, the present asked for (`composed`),
    /// the present done, and its wait for the window's image, seconds.
    pub fn frame(&mut self, began: Instant, composed: Instant, presented: Instant, acquire: f64) {
        let ms = |d: Duration| d.as_secs_f64() * 1e3;
        if let Some(last) = self.last_start {
            let compose = ms(composed.saturating_duration_since(began));
            let acquire = acquire * 1e3;
            self.samples.push_back(Sample {
                at: began,
                interval: ms(began.saturating_duration_since(last)),
                cpu: (compose - acquire).max(0.0),
                wait: acquire + ms(presented.saturating_duration_since(composed)),
            });
        }
        self.last_start = Some(began);
        while self
            .samples
            .front()
            .is_some_and(|s| began.saturating_duration_since(s.at) > WINDOW)
        {
            self.samples.pop_front();
        }
    }

    /// The last frame's interval, seconds, where there was a frame before.
    #[must_use]
    pub fn last_interval(&self) -> Option<f64> {
        self.samples.back().map(|s| s.interval / 1e3)
    }

    /// The last second's figures, where it has any frames.
    #[must_use]
    pub fn figures(&self) -> Option<Figures> {
        figures_of(self.samples.iter().map(|s| (s.interval, s.cpu, s.wait)))
    }

    /// **The lines, where they are due again** (every [`REFRESH`]), else
    /// none: the caller keeps what it last had.
    pub fn lines_due(&mut self, now: Instant, setup: &Setup) -> Option<Vec<String>> {
        if self
            .written
            .is_some_and(|at| now.saturating_duration_since(at) < REFRESH)
        {
            return None;
        }
        self.written = Some(now);
        Some(lines(self.figures(), setup))
    }
}

/// [`Meter::figures`] for `(interval, cpu, wait)` triples, milliseconds.
#[must_use]
pub fn figures_of(frames: impl Iterator<Item = (f64, f64, f64)>) -> Option<Figures> {
    let frames: Vec<_> = frames.collect();
    if frames.is_empty() {
        return None;
    }
    let n = frames.len() as f64;
    let total: f64 = frames.iter().map(|f| f.0).sum();
    let mut intervals: Vec<f64> = frames.iter().map(|f| f.0).collect();
    intervals.sort_by(f64::total_cmp);
    let median = intervals[intervals.len() / 2];
    Some(Figures {
        fps: if total > 0.0 { n * 1e3 / total } else { 0.0 },
        mean: total / n,
        worst: intervals[intervals.len() - 1],
        cpu: frames.iter().map(|f| f.1).sum::<f64>() / n,
        wait: frames.iter().map(|f| f.2).sum::<f64>() / n,
        slow: intervals.iter().filter(|&&v| v > SLOW * median).count(),
    })
}

/// **The overlay's lines** for `figures` (none yet: dashes) and `setup`.
#[must_use]
pub fn lines(figures: Option<Figures>, setup: &Setup) -> Vec<String> {
    let mut out = Vec::with_capacity(4);
    match figures {
        Some(f) => {
            out.push(format!(
                "{:.0} FPS   {:.1} MS   WORST {:.1} MS",
                f.fps, f.mean, f.worst
            ));
            out.push(format!(
                "CPU {:.1} MS   WAITING {:.1} MS   {} SLOW",
                f.cpu, f.wait, f.slow
            ));
        }
        None => {
            out.push("-- FPS".to_owned());
            out.push("CPU --   WAITING --".to_owned());
        }
    }
    let (w, h) = setup.frame;
    let aa = if setup.smaa { ", SMAA" } else { "" };
    out.push(match setup.scene {
        Some(((sw, sh), percent)) => format!(
            "{w}X{h}   SCENE {sw}X{sh} ({percent}%, {}{aa})",
            setup.upscaling
        ),
        None => format!("{w}X{h}   SCENE WHOLE{aa}"),
    });
    let cap = match setup.frame_cap {
        Some(fps) => format!("CAP {fps}"),
        None => "NO CAP".to_owned(),
    };
    let mut pacing = format!("VSYNC {}   {cap}", if setup.vsync { "ON" } else { "OFF" });
    if setup.behind > 0 {
        pacing.push_str(&format!("   SIM {} STEPS BEHIND", setup.behind));
    }
    out.push(pacing);
    out
}

/// **The colour of the frame rate's line**: green at 55 and over, amber
/// from 30, red under it.
#[must_use]
pub fn rate_colour(lines: &[String]) -> [u8; 4] {
    let fps = lines
        .first()
        .and_then(|l| l.split_whitespace().next())
        .and_then(|w| w.parse::<f64>().ok());
    match fps {
        Some(f) if f >= 55.0 => [120, 235, 140, 255],
        Some(f) if f >= 30.0 => [240, 200, 90, 255],
        Some(_) => [245, 105, 95, 255],
        None => [220, 220, 220, 255],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_figures_are_the_windows() {
        // Three frames at 60 Hz and one held to 30: 4 frames over 83.3 ms.
        let f = figures_of(
            [
                (16.7, 8.0, 8.7),
                (16.7, 8.0, 8.7),
                (16.6, 8.0, 8.6),
                (33.3, 8.0, 25.3),
            ]
            .into_iter(),
        )
        .unwrap();
        assert!((f.fps - 48.0).abs() < 0.1, "{}", f.fps);
        assert!((f.mean - 20.825).abs() < 1e-6);
        assert_eq!(f.worst, 33.3);
        assert_eq!(f.slow, 1);
        assert!((f.cpu - 8.0).abs() < 1e-9);
        assert!(figures_of(std::iter::empty()).is_none());
    }

    #[test]
    fn the_lines_say_the_sizes_and_the_pacing() {
        let setup = Setup {
            frame: (2560, 1600),
            scene: Some(((1920, 1200), 75)),
            upscaling: "FSR ONE PASS",
            smaa: true,
            vsync: true,
            frame_cap: None,
            behind: 0,
        };
        let f = Figures {
            fps: 59.6,
            mean: 16.8,
            worst: 33.4,
            cpu: 7.9,
            wait: 8.9,
            slow: 2,
        };
        let lines = lines(Some(f), &setup);
        assert_eq!(lines[0], "60 FPS   16.8 MS   WORST 33.4 MS");
        assert_eq!(lines[1], "CPU 7.9 MS   WAITING 8.9 MS   2 SLOW");
        assert_eq!(
            lines[2],
            "2560X1600   SCENE 1920X1200 (75%, FSR ONE PASS, SMAA)"
        );
        assert_eq!(lines[3], "VSYNC ON   NO CAP");
        assert_eq!(rate_colour(&lines), [120, 235, 140, 255]);
        let whole = super::lines(
            None,
            &Setup {
                scene: None,
                smaa: false,
                behind: 3,
                frame_cap: Some(30),
                ..setup
            },
        );
        assert_eq!(whole[2], "2560X1600   SCENE WHOLE");
        assert_eq!(whole[3], "VSYNC ON   CAP 30   SIM 3 STEPS BEHIND");
        assert_eq!(rate_colour(&whole), [220, 220, 220, 255]);
    }

    #[test]
    fn the_lines_come_twice_a_second() {
        let mut meter = Meter::default();
        let setup = Setup {
            frame: (960, 600),
            scene: None,
            upscaling: "",
            smaa: false,
            vsync: true,
            frame_cap: None,
            behind: 0,
        };
        let t0 = Instant::now();
        assert!(meter.lines_due(t0, &setup).is_some());
        assert!(
            meter
                .lines_due(t0 + Duration::from_millis(100), &setup)
                .is_none()
        );
        assert!(meter.lines_due(t0 + REFRESH, &setup).is_some());
    }
}
