//! **The frame rate cap** (the android lane, 2026-11-27; the owner: "it
//! should use vsync if uncapped, and it should have an option to cap in the
//! settings with a sensible list of frame rate options starting at 30").
//!
//! With no cap the display paces the frames (vertical sync, on by default).
//! With one ([`crate::graphics_settings::frame_cap`]: the Graphics page's
//! *Frame rate cap*, or `MERCS_FRAME_CAP`) each redraw of the shell and the
//! flight first waits, here, until a cap's period has passed since the last
//! began. The simulation steps by its own clock either way, so a cap changes
//! how often the world is drawn, not how it moves. A frame that runs late
//! starts the next period from itself rather than hurrying to catch up.

//!
//! **The display's pace kept where the display does not keep it** (the M2,
//! 2026-11-30): on macOS a flight that opens its window after the shell's
//! presented under vsync without waiting for the display, about 100 to 190
//! frames a second where a flight started alone holds 60, its window's image
//! there at once (the Metal layer's display sync on all the same, and made
//! again, toggled, focused and visible: no difference). The cause was the
//! flight's window being the process's second with a Metal layer; the shell
//! now hands its own window and device to each flight (`crate::handover`),
//! and the flight is paced by the display again, so this guard is a safety
//! net. Where vsync is on, no cap is set, and a second of frames came faster
//! than the display refreshes with almost no wait for the window's image
//! ([`Guard`]), the frames are paced at the display's rate here, said once.
//! `MERCS_DISPLAY_PACE=off` leaves them unpaced.

use std::cell::{Cell, RefCell};
use std::time::{Duration, Instant};

thread_local! {
    /// When the next frame may begin; `None` with no cap.
    static NEXT: Cell<Option<Instant>> = const { Cell::new(None) };
    /// The display's pace kept here, where the display does not.
    static GUARD: RefCell<Guard> = RefCell::new(Guard::default());
}

/// The guard's lever: `off` never paces for the display.
pub const DISPLAY_PACE_LEVER: &str = "MERCS_DISPLAY_PACE";

/// **Whether the display is pacing the frames**, from the frames: the
/// display's refresh rate, a second of frames' intervals and image waits,
/// and the rate the frames are paced at once it is found not to be.
#[derive(Debug, Default)]
pub struct Guard {
    display_hz: Option<f64>,
    frames: Vec<(f64, f64)>,
    pacing: Option<f64>,
}

impl Guard {
    /// **A frame seen**: its interval and its wait for the window's image,
    /// seconds, with vsync on and no cap (`vsync_paced`). Answers the rate
    /// to pace at where it has just been found that the display is not.
    pub fn frame(&mut self, interval: f64, acquire: f64, vsync_paced: bool) -> Option<f64> {
        let hz = self.display_hz?;
        if !vsync_paced || self.pacing.is_some() {
            self.frames.clear();
            return None;
        }
        self.frames.push((interval, acquire));
        let wanted = hz.round().max(1.0) as usize;
        if self.frames.len() < wanted {
            return None;
        }
        let mut intervals: Vec<f64> = self.frames.iter().map(|f| f.0).collect();
        let mut waits: Vec<f64> = self.frames.iter().map(|f| f.1).collect();
        self.frames.clear();
        intervals.sort_by(f64::total_cmp);
        waits.sort_by(f64::total_cmp);
        let period = 1.0 / hz;
        let unpaced =
            intervals[intervals.len() / 2] < 0.8 * period && waits[waits.len() / 2] < 0.001;
        if unpaced {
            self.pacing = Some(hz);
        }
        self.pacing
    }
}

/// **The display's refresh rate**, hertz, where the window's monitor says
/// one; the guard does nothing without it. A new window starts it afresh.
pub fn set_display(hz: Option<f64>) {
    GUARD.with(|g| {
        *g.borrow_mut() = Guard {
            display_hz: hz.filter(|h| h.is_finite() && *h >= 20.0),
            ..Guard::default()
        };
    });
}

/// **A frame's interval and image wait**, seconds, for the guard: vsync
/// asked for (`vsync`) and no cap. Says once when the guard begins to pace.
pub fn observe(interval: f64, acquire: f64, vsync: bool) {
    if std::env::var(DISPLAY_PACE_LEVER).is_ok_and(|v| v.trim().eq_ignore_ascii_case("off")) {
        return;
    }
    let paced = vsync && crate::graphics_settings::frame_cap().is_none();
    let begun = GUARD.with(|g| {
        let mut g = g.borrow_mut();
        let before = g.pacing;
        g.frame(interval, acquire, paced)
            .filter(|_| before.is_none())
    });
    if let Some(hz) = begun {
        println!(
            "frame limit: vsync is on but the display is not pacing the frames (they come faster than its {hz:.0} Hz, the window's image at once), so they are paced at {hz:.0} a second here ({DISPLAY_PACE_LEVER}=off leaves them)"
        );
    }
}

/// The rate the guard paces at, where it does.
#[must_use]
pub fn guard_pacing() -> Option<f64> {
    GUARD.with(|g| g.borrow().pacing)
}

/// **Wait for the cap**, if there is one, before a frame is drawn: the
/// Graphics page's (or `MERCS_FRAME_CAP`), else the display's pace where the
/// guard keeps it.
pub fn wait() {
    let cap = crate::graphics_settings::frame_cap()
        .map(f64::from)
        .or_else(guard_pacing);
    NEXT.with(|next| next.set(pace(next.get(), cap, Instant::now())));
}

/// The pacing itself: sleeps until `next` where it is still ahead of `now`,
/// and answers when the frame after may begin.
fn pace(next: Option<Instant>, cap: Option<f64>, now: Instant) -> Option<Instant> {
    let period = Duration::from_secs_f64(1.0 / cap?);
    let start = match next {
        Some(at) if at > now => {
            std::thread::sleep(at - now);
            at
        }
        _ => now,
    };
    Some(start + period)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// No cap, no pacing; a cap of 60 sets the next frame a sixtieth on, and
    /// a late frame starts the next period from itself.
    #[test]
    fn a_cap_sets_the_next_frame() {
        let now = Instant::now();
        assert_eq!(pace(Some(now), None, now), None);
        let period = Duration::from_secs_f64(1.0 / 60.0);
        assert_eq!(pace(None, Some(60.0), now), Some(now + period));
        let late = now + Duration::from_millis(50);
        assert_eq!(pace(Some(now), Some(60.0), late), Some(late + period));
    }

    /// **The guard**: a second of frames the display paces (16.7 ms, the
    /// image waited for) leaves it alone; a second faster than the display
    /// with the image at once starts it at the display's rate; nothing
    /// without a display rate, or with vsync off or a cap.
    #[test]
    fn the_guard_paces_only_a_display_that_does_not() {
        let paced = |g: &mut Guard, interval: f64, acquire: f64, vsync: bool| {
            (0..60)
                .filter_map(|_| g.frame(interval, acquire, vsync))
                .last()
        };
        let mut g = Guard {
            display_hz: Some(60.0),
            ..Guard::default()
        };
        assert_eq!(paced(&mut g, 1.0 / 60.0, 0.010, true), None);
        assert_eq!(paced(&mut g, 0.008, 0.00002, false), None, "vsync off");
        assert_eq!(
            paced(&mut g, 0.008, 0.012, true),
            None,
            "the image waited for"
        );
        assert_eq!(paced(&mut g, 0.008, 0.00002, true), Some(60.0));
        let mut none = Guard::default();
        assert_eq!(
            paced(&mut none, 0.008, 0.00002, true),
            None,
            "no display rate"
        );
    }
}
