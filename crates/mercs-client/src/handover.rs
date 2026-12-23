//! **One window and one device for the whole run, handed between the shell
//! and each flight** (macOS; the M2, 2026-11-30).
//!
//! The shell and each flight are runs of their own on the one event loop.
//! winit closed every window when a run ended on macOS, so each run opened a
//! window and a device of its own (`campaign::reusable`), and a flight drawn
//! in the process's second window with a Metal layer, after the shell's,
//! drew wrongly: its HUD missing from about half its frames, the ground in
//! blocks seen from above over the view, a dash screen's square in a corner,
//! the compass twice over; and its presents were no longer held to the
//! display (54 to 190 frames a second under vsync). Instant Action and every
//! campaign mission took that path; a flight started from the command line
//! never did. Neither a shared device, nor the surface let go and its layer
//! taken off before the close, nor the first window hidden or kept open in
//! another window's place changed it (six runs each); the flight drawing in
//! the first window with the first window's own device did, six of six.
//!
//! So winit is patched to close no window when a run ends
//! (`third_party/winit-0.30.13/OPENMERCS_PATCH.md`), and an app that is done
//! ([`finish`]) leaves its window and device in a slot for the next, which
//! takes them up in its `resumed` ([`take`]) instead of opening its own. A
//! window still closes when it is dropped. (Pumping the loop instead of
//! ending its runs kept the window too, but its presents were not held to
//! the display: 62 frames a second, 99% of them off the refresh, where a run
//! to its end held 40 with each image waited for.)
//!
//! **`MERCS_HANDOVER=off`** leaves each app to open its own window and
//! device, as before. Elsewhere than macOS, nothing is handed on.

use std::cell::RefCell;
use std::sync::Arc;

use winit::event_loop::ActiveEventLoop;
use winit::window::Window;

use crate::hardware::Hardware;

/// The lever: `off` leaves each app a window and a device of its own.
pub const LEVER: &str = "MERCS_HANDOVER";

thread_local! {
    /// The window and device the last app left for the next.
    static SLOT: RefCell<Option<(Arc<Window>, Hardware)>> = const { RefCell::new(None) };
}

/// Whether the window and device are handed on.
#[must_use]
pub fn enabled() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| {
        cfg!(target_os = "macos")
            && !std::env::var(LEVER).is_ok_and(|v| v.trim().eq_ignore_ascii_case("off"))
    })
}

/// **The running app is done**: its window and device left for the next app
/// where it has both, and its run asked to end.
pub fn finish(
    event_loop: &ActiveEventLoop,
    window: Option<&Arc<Window>>,
    device: &mut Option<Hardware>,
) {
    if enabled()
        && let (Some(window), Some(device)) = (window, device.take())
    {
        SLOT.with(|slot| *slot.borrow_mut() = Some((Arc::clone(window), device)));
    }
    event_loop.exit();
}

/// The window and device that wait in the slot, if they do, looked at where
/// they are: the loading picture borrows the surface between two apps
/// (`crate::flight_loading::moving`).
pub(crate) fn with_waiting(look: impl FnOnce(&Arc<Window>, &mut Hardware)) {
    SLOT.with(|slot| {
        if let Some((window, device)) = slot.borrow_mut().as_mut() {
            look(window, device);
        }
    });
}

/// **The window and device the last app left**, for an app taking them up.
#[must_use]
pub fn take() -> Option<(Arc<Window>, Hardware)> {
    SLOT.with(|slot| slot.borrow_mut().take())
}
