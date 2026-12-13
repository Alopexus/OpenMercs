//! **The frame no larger than the panel** (macOS; the M2's frame,
//! 2026-11-30, the owner's go).
//!
//! On a Mac whose display is set to a scaled mode with more space than the
//! panel ("Looks like 1680 × 1050" on a 2560 × 1600 MacBook Pro), the
//! window's backing store is the mode's points at twice the scale, 3360 ×
//! 2100, and macOS shrinks that to the panel when it composes the screen.
//! A fullscreen frame that followed the window drew 1.7 times the pixels
//! the panel shows: replaying the owner's recorded fight on `bet1scn1`
//! with vsync off, 18.0 ms a frame (median) at 3360 × 2100 against 12.7 at
//! 2560 × 1600 (`MERCS_RENDER_SIZE`).
//!
//! So where the window is larger than the panel's own pixels (the display's
//! native mode, by CoreGraphics' `kDisplayModeNativeFlag`), the frame is
//! the window scaled down to fit them, its aspect kept, and the hardware
//! device shows it fitted to the window (`hardware::mirror`), as it does a
//! `MERCS_RENDER_SIZE` frame. The render scale's share (ADR 0186) is then of
//! this frame. A window no larger than the panel, a display at its default
//! or native mode, another platform, or softbuffer: the frame follows the
//! window as before.
//!
//! **`MERCS_PANEL_SIZE=off`** draws the window's pixels, as before.

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

/// The lever: `off` lets the frame follow the window whatever its size.
pub const LEVER: &str = "MERCS_PANEL_SIZE";

/// The panel's own pixels for the window's current display, where known.
static PANEL: Mutex<Option<(u32, u32)>> = Mutex::new(None);
/// Whether the last frame asked for was made smaller than its window.
static ENGAGED: AtomicBool = AtomicBool::new(false);
/// A window's size and the frame drawn for it, in pixels.
type Pair = ((u32, u32), (u32, u32));
/// The last line said, so a repeated `Resized` says nothing new.
static SAID: Mutex<Option<Pair>> = Mutex::new(None);

fn enabled() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| {
        cfg!(target_os = "macos")
            && !std::env::var(LEVER).is_ok_and(|v| v.trim().eq_ignore_ascii_case("off"))
    })
}

/// **The window's display noted**: its panel's own pixels read for
/// [`frame_for`]. Called as a window is taken up and on each `Resized`
/// (the window may have moved to another display). Elsewhere than macOS,
/// or under the lever's `off`, nothing.
pub fn observe(window: &winit::window::Window) {
    if !enabled() {
        return;
    }
    let native = native_of(window);
    if let Ok(mut panel) = PANEL.lock() {
        *panel = native;
    }
}

#[cfg(target_os = "macos")]
fn native_of(window: &winit::window::Window) -> Option<(u32, u32)> {
    use winit::platform::macos::MonitorHandleExtMacOS as _;
    mac::native_pixels(window.current_monitor()?.native_id())
}

#[cfg(not(target_os = "macos"))]
fn native_of(_window: &winit::window::Window) -> Option<(u32, u32)> {
    None
}

/// **The frame for a window of `window` pixels**: the window's, or, where
/// it is larger than the panel [`observe`] read, the window scaled down to
/// fit the panel. Says so once for each new pair.
pub fn frame_for(window: (u32, u32)) -> (u32, u32) {
    let panel = if enabled() {
        PANEL.lock().ok().and_then(|p| *p)
    } else {
        None
    };
    let frame = capped(window, panel);
    ENGAGED.store(frame != window, Ordering::Relaxed);
    if frame != window
        && let Ok(mut said) = SAID.lock()
        && *said != Some((window, frame))
    {
        *said = Some((window, frame));
        println!(
            "frame: drawn at {}x{}, the panel's own pixels, for a {}x{} window, and fitted to it \
             ({LEVER}=off draws the window's)",
            frame.0, frame.1, window.0, window.1
        );
    }
    frame
}

/// Whether the last [`frame_for`] made the frame smaller than its window.
#[must_use]
pub fn engaged() -> bool {
    ENGAGED.load(Ordering::Relaxed)
}

/// **`window` scaled down to fit inside `panel`**, its aspect kept; as it
/// is where it already fits or no panel is known.
#[must_use]
pub fn capped(window: (u32, u32), panel: Option<(u32, u32)>) -> (u32, u32) {
    let Some(panel) = panel.filter(|p| p.0 > 0 && p.1 > 0) else {
        return window;
    };
    if window.0 <= panel.0 && window.1 <= panel.1 {
        return window;
    }
    let share =
        (f64::from(panel.0) / f64::from(window.0)).min(f64::from(panel.1) / f64::from(window.1));
    let side = |v: u32| ((f64::from(v) * share).round() as u32).max(1);
    (side(window.0), side(window.1))
}

/// CoreGraphics' display modes, through the framework winit already links.
#[cfg(target_os = "macos")]
mod mac {
    use std::ffi::c_void;

    /// `kDisplayModeNativeFlag` (IOKit's `IOGraphicsTypes.h`): the mode
    /// that is the panel's own resolution.
    const NATIVE: u32 = 0x0200_0000;

    #[link(name = "CoreGraphics", kind = "framework")]
    unsafe extern "C" {
        fn CGDisplayCopyAllDisplayModes(display: u32, options: *const c_void) -> *const c_void;
        fn CGDisplayModeGetIOFlags(mode: *const c_void) -> u32;
        fn CGDisplayModeGetPixelWidth(mode: *const c_void) -> usize;
        fn CGDisplayModeGetPixelHeight(mode: *const c_void) -> usize;
    }

    #[link(name = "CoreFoundation", kind = "framework")]
    unsafe extern "C" {
        fn CFArrayGetCount(array: *const c_void) -> isize;
        fn CFArrayGetValueAtIndex(array: *const c_void, index: isize) -> *const c_void;
        fn CFRelease(object: *const c_void);
    }

    /// The pixels of `display`'s native mode, if it lists one. Without the
    /// options dictionary the list holds the panel's 1x native mode (on the
    /// owner's M2: 3 modes, the native one 2560 × 1600).
    pub fn native_pixels(display: u32) -> Option<(u32, u32)> {
        // SAFETY: `CGDisplayCopyAllDisplayModes` returns null or a CFArray
        // of CGDisplayModes that we own and release once; each element is
        // borrowed from the array only while it lives, and read by the
        // getters CoreGraphics documents for it.
        unsafe {
            let modes = CGDisplayCopyAllDisplayModes(display, std::ptr::null());
            if modes.is_null() {
                return None;
            }
            let mut found = None;
            for index in 0..CFArrayGetCount(modes) {
                let mode = CFArrayGetValueAtIndex(modes, index);
                if mode.is_null() || CGDisplayModeGetIOFlags(mode) & NATIVE == 0 {
                    continue;
                }
                let width = u32::try_from(CGDisplayModeGetPixelWidth(mode)).unwrap_or(0);
                let height = u32::try_from(CGDisplayModeGetPixelHeight(mode)).unwrap_or(0);
                if width > 0 && height > 0 {
                    found = Some((width, height));
                    break;
                }
            }
            CFRelease(modes);
            found
        }
    }
}

#[cfg(test)]
mod tests {
    use super::capped;

    #[test]
    fn a_window_larger_than_the_panel_is_scaled_down_to_it() {
        // The owner's M2 in "more space": 3360x2100 on a 2560x1600 panel.
        assert_eq!(capped((3360, 2100), Some((2560, 1600))), (2560, 1600));
    }

    #[test]
    fn a_window_that_fits_is_left_alone() {
        assert_eq!(capped((2560, 1600), Some((2560, 1600))), (2560, 1600));
        assert_eq!(capped((1920, 1200), Some((2560, 1600))), (1920, 1200));
        // A notched MacBook's fullscreen, below the notch.
        assert_eq!(capped((3024, 1890), Some((3024, 1964))), (3024, 1890));
        assert_eq!(capped((3360, 2100), None), (3360, 2100));
    }

    #[test]
    fn the_aspect_is_kept_when_one_side_alone_is_too_large() {
        // A wide window: its width decides, its height follows.
        assert_eq!(capped((3200, 1000), Some((2560, 1600))), (2560, 800));
    }
}
