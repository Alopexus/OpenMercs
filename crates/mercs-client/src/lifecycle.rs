//! **The app on and off the screen** (the android lane, 2026-11-27).
//!
//! Android takes the window away whenever the app leaves the screen (home,
//! another app, the screen off) and sends winit's `Suspended`; it gives a
//! new one with `Resumed`. The handlers drop their surface and make a new
//! one (`Hardware::suspend_surface`, `Hardware::resume_surface`), and set
//! this flag between the two so that:
//!
//! - every sound stream's callback writes silence and leaves its voices
//!   where they are ([`silence_if_off_screen`]): the four streams (the
//!   flight's sound, the shell's, the music and a video's sound) have four
//!   owners, and a callback is the one place they share;
//! - the handlers stop asking for frames.
//!
//! The desktop platforms never send `Suspended`, so on them the flag stays
//! down and every callback renders as before.

use std::sync::atomic::{AtomicBool, Ordering};

static OFF_SCREEN: AtomicBool = AtomicBool::new(false);

/// Whether the app is off the screen (between `Suspended` and `Resumed`).
#[must_use]
pub fn off_screen() -> bool {
    OFF_SCREEN.load(Ordering::Relaxed)
}

/// Say the app left the screen, or came back, once per change.
pub fn set_off_screen(off: bool) {
    if OFF_SCREEN.swap(off, Ordering::Relaxed) != off {
        println!(
            "lifecycle: {}",
            if off {
                "off the screen; the surface let go, the sound held"
            } else {
                "back on the screen"
            }
        );
    }
}

/// **A sound callback's first line**: silence in `out`, and `true` so the
/// callback returns before it renders (its voices held where they are),
/// while the app is off the screen.
pub fn silence_if_off_screen<T: cpal::Sample>(out: &mut [T]) -> bool {
    if !off_screen() {
        return false;
    }
    out.fill(T::EQUILIBRIUM);
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The flag silences a buffer only while it is up, and is down again
    /// after. (The one test that raises it; a parallel test's sound callback
    /// would hear silence for its duration, and none renders through cpal.)
    #[test]
    fn off_screen_silences_and_lets_go() {
        let mut buffer = [0.5f32; 4];
        assert!(!silence_if_off_screen(&mut buffer));
        assert_eq!(buffer, [0.5; 4]);
        set_off_screen(true);
        assert!(silence_if_off_screen(&mut buffer));
        assert_eq!(buffer, [0.0; 4]);
        set_off_screen(false);
        let mut buffer = [0.5f32; 4];
        assert!(!silence_if_off_screen(&mut buffer));
        assert_eq!(buffer, [0.5; 4]);
    }
}
