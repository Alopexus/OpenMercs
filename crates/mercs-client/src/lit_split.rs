//! **The lit phase split, for measuring** (2026-10-12). The profile and the
//! frame trace time the lit phase whole; at a headset fight's impacts it
//! rose from about 2 to 7-10 ms on single frames, and the mesh gate was
//! not it (`hardware::world::light_gate`'s figures). With
//! `MERCS_LIT_SPLIT=<ms>` each part of the phase is timed: the point lights'
//! gather, the shadow casters, and for each view its setup, the far scenery,
//! the world, the floor, the relief ground, the dressing, the remade Mechs
//! and the translucent tail. **And the cockpit phase's** (named `cockpit:`):
//! the Mech cards, the readings, the instruments' update and their hand-over
//! to the device, the interior's parts and draw, the shell's faces, and the
//! frame boundary. **Finer, since 2026-10-29** (item 17, the PC's CPU
//! frame): the dressing's props (`props:` their setup and fit, the
//! selection, the instances handed over, the rest), the device's pass
//! (`device:` its pipelines, each upload, the recording and the submit,
//! wherever a pass is encoded) and the original HUD's tail (`hud:` the
//! palette, the original drawn, the Enhanced, the screen laid). **And the
//! rest of the CPU's frame, since 2026-11-05** (lane cpu960, the GTX 960's
//! i7-6700T): the steps (`step:` the simulation, the props struck,
//! Enhanced's pieces, the client's rest, and the poses kept for the
//! interpolation), a net game's (`net:` the socket pumped, the inputs
//! stamped, the prediction, the others sampled), the window's frame before
//! the drawing (`predraw:` the music and rumble, the menu and toolkit, the
//! cameras, the interpolation, the Mechs' gaits), the gather before the
//! lit phase (`gather:`, the wait for the window's image left out), the
//! sprites phase (`sprites:` the shadows, the water, the plumes gathered
//! and drawn, the explosions), the props' fit apart from their setup (and
//! `n: props refits`; the shadow map's casters' as `props casting:`), the
//! shadow map's cascades' casters by kind (`casters:` the world, the
//! ground, the props, the Mechs, the faces), and the Enhanced HUD element
//! by element (`hud:`). A frame whose parts sum past `<ms>` prints its
//! split; every [`EVERY`] frames (or `MERCS_LIT_SPLIT_EVERY`'s count) a
//! line gives each part's mean and worst. Off, each mark is one
//! thread-local read.

use std::cell::RefCell;
use std::time::Instant;

/// The lever, and its threshold in milliseconds.
pub const LEVER: &str = "MERCS_LIT_SPLIT";

/// How many frames each line of means sums.
pub const EVERY: u64 = 900;

/// `MERCS_LIT_SPLIT_EVERY=<frames>`: another count for the line, for a run
/// shorter than [`EVERY`] (the debris review's cost run draws 360).
fn every() -> u64 {
    static EVERY_SET: std::sync::OnceLock<u64> = std::sync::OnceLock::new();
    *EVERY_SET.get_or_init(|| {
        std::env::var("MERCS_LIT_SPLIT_EVERY")
            .ok()
            .and_then(|v| v.trim().parse::<u64>().ok())
            .filter(|n| *n > 0)
            .unwrap_or(EVERY)
    })
}

/// The threshold over which a frame's split is printed, when the lever is
/// set.
fn threshold() -> Option<f64> {
    static ON: std::sync::OnceLock<Option<f64>> = std::sync::OnceLock::new();
    *ON.get_or_init(|| {
        std::env::var(LEVER)
            .ok()
            .and_then(|v| v.trim().parse::<f64>().ok())
            .filter(|ms| ms.is_finite() && *ms >= 0.0)
    })
}

#[derive(Default)]
struct State {
    last: Option<Instant>,
    /// This frame's parts, in order, milliseconds (a name once a view).
    parts: Vec<(&'static str, f64)>,
    /// Over the current run of frames: each part's sum and worst a frame.
    sums: Vec<(&'static str, f64, f64)>,
    frames: u64,
    frame: u64,
}

thread_local! {
    static STATE: RefCell<State> = RefCell::new(State::default());
}

/// The phase begins: the clock starts and the frame's parts are cleared.
pub fn begin() {
    if threshold().is_none() {
        return;
    }
    STATE.with(|s| {
        // What was marked after the last end (the HUD's tail) is kept for
        // this frame's sums.
        s.borrow_mut().last = Some(Instant::now());
    });
}

/// The part `name` ends here: the time since the last mark is its.
pub fn mark(name: &'static str) {
    if threshold().is_none() {
        return;
    }
    STATE.with(|s| {
        let mut s = s.borrow_mut();
        let now = Instant::now();
        if let Some(last) = s.last {
            let ms = now.duration_since(last).as_secs_f64() * 1e3;
            s.parts.push((name, ms));
        }
        s.last = Some(now);
    });
}

/// Whether the split is on ([`LEVER`] set): for a part that times a share
/// of itself.
#[must_use]
pub fn on() -> bool {
    threshold().is_some()
}

/// **A count**, `value` under `name`, the clock left alone: its line gives
/// its mean a frame as a part's. A name `in <part>: ...` is a share of that
/// part's time, in milliseconds, timed inside it: not added to the frame's
/// sum again.
pub fn tally(name: &'static str, value: f64) {
    if threshold().is_none() {
        return;
    }
    STATE.with(|s| s.borrow_mut().parts.push((name, value)));
}

/// Time outside the phase ends here: the clock restarts, nothing recorded.
pub fn skip() {
    if threshold().is_none() {
        return;
    }
    STATE.with(|s| s.borrow_mut().last = Some(Instant::now()));
}

/// The phase is over for this frame: its parts are summed by name, printed
/// past the threshold, and added to the run's means.
pub fn end() {
    let Some(limit) = threshold() else {
        return;
    };
    STATE.with(|s| {
        let mut s = s.borrow_mut();
        s.frame += 1;
        let mut by_name: Vec<(&'static str, f64)> = Vec::new();
        for (name, ms) in std::mem::take(&mut s.parts) {
            match by_name.iter_mut().find(|(n, _)| *n == name) {
                Some((_, sum)) => *sum += ms,
                None => by_name.push((name, ms)),
            }
        }
        // Counts ([`tally`], `n: ...`) are not time, and a share timed
        // inside a part (`in ...`) is already the part's.
        let total: f64 = by_name
            .iter()
            .filter(|(name, _)| !name.starts_with("n: ") && !name.starts_with("in "))
            .map(|(_, ms)| ms)
            .sum();
        if total > limit {
            let parts: Vec<String> = by_name
                .iter()
                .filter(|(_, ms)| *ms >= 0.05)
                .map(|(name, ms)| format!("{name} {ms:.2}"))
                .collect();
            println!(
                "lit split: frame {} lit {total:.2} ms: {}",
                s.frame,
                parts.join(", ")
            );
        }
        for (name, ms) in by_name {
            match s.sums.iter_mut().find(|(n, _, _)| *n == name) {
                Some((_, sum, worst)) => {
                    *sum += ms;
                    *worst = worst.max(ms);
                }
                None => s.sums.push((name, ms, ms)),
            }
        }
        s.frames += 1;
        if s.frames >= every() {
            let n = s.frames as f64;
            let parts: Vec<String> = s
                .sums
                .iter()
                .map(|(name, sum, worst)| format!("{name} {:.3} (worst {worst:.2})", sum / n))
                .collect();
            println!(
                "lit split: {} frames, a frame's mean: {}",
                s.frames,
                parts.join(", ")
            );
            s.sums.clear();
            s.frames = 0;
        }
    });
}
