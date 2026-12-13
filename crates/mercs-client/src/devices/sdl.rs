//! **The flight devices through SDL3's joystick subsystem** (ADR 0110): the
//! one module that talks to SDL, as `pad.rs` alone talks to `gilrs`.
//!
//! SDL is started with its joystick subsystem alone (`sdl3-sys` builds it
//! with the joystick and HIDAPI subsystems and nothing else: no video, so it
//! never touches the window). Its event queue is left off: each
//! [`Sdl::poll`] asks SDL to update its joysticks (which also finds devices
//! plugged in or out, through its helper window's `WM_DEVICECHANGE` on
//! Windows, udev's monitor on Linux, IOKit's callbacks on macOS), compares
//! SDL's list with the devices open, and reads every open device's controls
//! as they stand. A device SDL calls a gamepad (`SDL_IsGamepad`) is never
//! opened here: the pad is `gilrs`'s (ADR 0034), so no pad is read twice.
//!
//! What it hands on is a [`Reading`] per device: SDL's own counts declare
//! its shape, its axes read -1..1 from SDL's 16 bits, its hats SDL's eight
//! directions, and its identity is what [`super::live`] makes of SDL's path
//! and serial.

use std::ffi::{CStr, c_char, c_int};

use sdl3_sys::error::SDL_GetError;
use sdl3_sys::events::{
    SDL_EVENT_FIRST, SDL_EVENT_JOYSTICK_UPDATE_COMPLETE, SDL_EVENT_LAST, SDL_FlushEvents,
    SDL_SetEventEnabled,
};
use sdl3_sys::gamepad::SDL_IsGamepad;
#[cfg(target_os = "macos")]
use sdl3_sys::hints::SDL_HINT_JOYSTICK_HIDAPI;
use sdl3_sys::hints::{
    SDL_HINT_JOYSTICK_ALLOW_BACKGROUND_EVENTS, SDL_HINT_NO_SIGNAL_HANDLERS, SDL_SetHint,
};
use sdl3_sys::init::{SDL_INIT_JOYSTICK, SDL_Init, SDL_Quit};
use sdl3_sys::joystick::{
    SDL_CloseJoystick, SDL_GetJoystickAxis, SDL_GetJoystickButton, SDL_GetJoystickHat,
    SDL_GetJoystickName, SDL_GetJoystickPath, SDL_GetJoystickProduct, SDL_GetJoystickSerial,
    SDL_GetJoystickVendor, SDL_GetJoysticks, SDL_GetNumJoystickAxes, SDL_GetNumJoystickButtons,
    SDL_GetNumJoystickHats, SDL_HAT_DOWN, SDL_HAT_LEFT, SDL_HAT_RIGHT, SDL_HAT_UP, SDL_Joystick,
    SDL_JoystickConnected, SDL_JoystickID, SDL_OpenJoystick, SDL_SetJoystickEventsEnabled,
    SDL_UpdateJoysticks,
};
use sdl3_sys::stdinc::SDL_free;
use sdl3_sys::version::SDL_GetVersion;

use super::live::Reading;
use super::{DeviceKind, DeviceSnapshot, Hat};

fn text(p: *const c_char) -> Option<String> {
    // SAFETY: SDL hands back either null or a NUL-terminated string it owns
    // for at least as long as the call that returned it.
    (!p.is_null()).then(|| unsafe { CStr::from_ptr(p) }.to_string_lossy().into_owned())
}

fn error() -> String {
    text(SDL_GetError()).unwrap_or_default()
}

/// An axis as -1..1.
fn axis_value(v: i16) -> f32 {
    ((f32::from(v) + 0.5) / 32767.5).clamp(-1.0, 1.0)
}

/// SDL's hat bits as one of the eight directions or centre.
fn hat_value(bits: u8) -> Hat {
    let on = |b: u8| if bits & b != 0 { 1.0 } else { 0.0 };
    Hat::from_axes(
        on(SDL_HAT_RIGHT) - on(SDL_HAT_LEFT),
        on(SDL_HAT_UP) - on(SDL_HAT_DOWN),
    )
}

/// One device open in SDL.
struct Opened {
    instance: SDL_JoystickID,
    joystick: *mut SDL_Joystick,
    path: Option<String>,
    serial: Option<String>,
    snapshot: DeviceSnapshot,
}

/// **SDL started**, with the devices it has open; `SDL_Quit` on drop. Lives
/// on the main thread (SDL's helper window is that thread's).
pub struct Sdl {
    open: Vec<Opened>,
    /// Instances SDL calls gamepads, left to the pad, said once each.
    gamepads: Vec<SDL_JoystickID>,
    /// Instances SDL would not open, tried once each.
    refused: Vec<SDL_JoystickID>,
}

impl Sdl {
    /// SDL's joystick subsystem, or why not.
    pub fn start() -> Result<Self, String> {
        // SAFETY: plain calls into SDL with static NUL-terminated strings;
        // SDL is initialised once per process, on this (the main) thread.
        unsafe {
            // **Input in the background is the game's rule, not SDL's**
            // (ADR 0110): SDL would drop a joystick's events whenever none of
            // its own windows has focus, and it has no windows.
            SDL_SetHint(SDL_HINT_JOYSTICK_ALLOW_BACKGROUND_EVENTS, c"1".as_ptr());
            // **No HIDAPI joystick drivers on macOS**: SDL's macOS
            // `hid_enumerate` runs the main thread's run loop in its default
            // mode, and SDL is started and polled from inside `winit`'s
            // event handlers, so `winit` is handed a second event while it
            // is still in the first and panics ("tried to handle event while
            // another event is currently being handled"), at the main
            // menu's first draw and again on any hotplug. With the hint off
            // every HIDAPI driver is disabled and SDL never enumerates; the
            // flight devices come through SDL's IOKit driver, which runs the
            // run loop in its own `SDLJoystick` mode. The HIDAPI drivers are
            // for gamepads, which are `gilrs`'s anyway (ADR 0034).
            #[cfg(target_os = "macos")]
            SDL_SetHint(SDL_HINT_JOYSTICK_HIDAPI, c"0".as_ptr());
            // **SIGINT and SIGTERM stay the process's**: SDL would catch
            // them (POSIX) and turn each into a quit event in a queue
            // nothing here drains, so Ctrl+C in a terminal and `kill` no
            // longer ended the client once the joystick subsystem was up
            // (the M2, 2026-11-30: a measuring run's `kill` ignored).
            SDL_SetHint(SDL_HINT_NO_SIGNAL_HANDLERS, c"1".as_ptr());
            if !SDL_Init(SDL_INIT_JOYSTICK) {
                return Err(format!("SDL_Init(JOYSTICK) failed: {}", error()));
            }
            // The state is read, not the events: nothing would drain them.
            SDL_SetJoystickEventsEnabled(false);
            SDL_SetEventEnabled(SDL_EVENT_JOYSTICK_UPDATE_COMPLETE.0, false);
        }
        Ok(Self {
            open: Vec::new(),
            gamepads: Vec::new(),
            refused: Vec::new(),
        })
    }

    /// The library's name and version, for the log.
    pub fn version() -> String {
        let v = SDL_GetVersion();
        format!("SDL {}.{}.{}", v / 1_000_000, v / 1000 % 1000, v % 1000)
    }

    fn listed() -> Vec<SDL_JoystickID> {
        let mut n: c_int = 0;
        // SAFETY: SDL returns null or an array of `n` ids that we free.
        unsafe {
            let list = SDL_GetJoysticks(&raw mut n);
            if list.is_null() {
                return Vec::new();
            }
            let ids = std::slice::from_raw_parts(list, usize::try_from(n).unwrap_or(0)).to_vec();
            SDL_free(list.cast());
            ids
        }
    }

    /// **This moment's devices**, with the lines to log for any that came,
    /// went or were left to the pad.
    pub fn poll(&mut self, say: &mut dyn FnMut(String)) -> Vec<Reading> {
        // SAFETY: SDL is started; this updates its own joystick state.
        unsafe {
            SDL_UpdateJoysticks();
            SDL_FlushEvents(SDL_EVENT_FIRST.0, SDL_EVENT_LAST.0);
        }
        let listed = Self::listed();
        self.open.retain(|o| {
            // SAFETY: `o.joystick` is open until closed here.
            let connected = unsafe { SDL_JoystickConnected(o.joystick) };
            if connected && listed.contains(&o.instance) {
                return true;
            }
            say(format!(
                "devices: {:?} disconnected (SDL instance {})",
                o.snapshot.name, o.instance.0
            ));
            // SAFETY: closed once, and dropped from the list with it.
            unsafe { SDL_CloseJoystick(o.joystick) };
            false
        });
        self.gamepads.retain(|id| listed.contains(id));
        for id in listed {
            if self.open.iter().any(|o| o.instance == id)
                || self.gamepads.contains(&id)
                || self.refused.contains(&id)
            {
                continue;
            }
            // SAFETY: `id` is one SDL just listed.
            if unsafe { SDL_IsGamepad(id) } {
                say(format!(
                    "devices: {:?} is a gamepad, left to the pad (SDL instance {})",
                    text(unsafe { sdl3_sys::joystick::SDL_GetJoystickNameForID(id) })
                        .unwrap_or_default(),
                    id.0
                ));
                self.gamepads.push(id);
                continue;
            }
            match open(id) {
                Ok(o) => {
                    say(format!(
                        "devices: {:?} connected (SDL instance {}; {} axes, {} buttons, {} hats; \
                         path {:?}, serial {:?})",
                        o.snapshot.name,
                        id.0,
                        o.snapshot.axes.len(),
                        o.snapshot.buttons.len(),
                        o.snapshot.hats.len(),
                        o.path,
                        o.serial
                    ));
                    self.open.push(o);
                }
                Err(why) => {
                    say(format!("devices: {why}"));
                    self.refused.push(id);
                }
            }
        }
        self.open
            .iter_mut()
            .map(|o| {
                read(o);
                Reading {
                    instance: o.instance.0,
                    path: o.path.clone(),
                    serial: o.serial.clone(),
                    snapshot: o.snapshot.clone(),
                }
            })
            .collect()
    }

    /// Whether SDL has `vendor:product` open as a flight device (both
    /// known), or else a device of that name.
    pub fn reads(&self, vendor: Option<u16>, product: Option<u16>, name: &str) -> bool {
        self.open.iter().any(|o| match (vendor, product) {
            (Some(v), Some(p)) => o.snapshot.vendor == Some(v) && o.snapshot.product == Some(p),
            _ => o.snapshot.name == name,
        })
    }
}

impl Drop for Sdl {
    fn drop(&mut self) {
        // SAFETY: each joystick closed once, then SDL shut down once.
        unsafe {
            for o in self.open.drain(..) {
                SDL_CloseJoystick(o.joystick);
            }
            SDL_Quit();
        }
    }
}

fn open(id: SDL_JoystickID) -> Result<Opened, String> {
    // SAFETY: `id` is one SDL listed; a null return is an error.
    let j = unsafe { SDL_OpenJoystick(id) };
    if j.is_null() {
        return Err(format!(
            "SDL would not open its instance {}: {}",
            id.0,
            error()
        ));
    }
    // SAFETY: `j` is open; each getter reads SDL's own record of it.
    let (name, path, serial, counts, vendor, product) = unsafe {
        let count = |n: c_int| usize::try_from(n).unwrap_or(0);
        (
            text(SDL_GetJoystickName(j)).unwrap_or_default(),
            text(SDL_GetJoystickPath(j)).filter(|p| !p.is_empty()),
            text(SDL_GetJoystickSerial(j)).filter(|s| !s.trim().is_empty()),
            [
                count(SDL_GetNumJoystickAxes(j)),
                count(SDL_GetNumJoystickButtons(j)),
                count(SDL_GetNumJoystickHats(j)),
            ],
            SDL_GetJoystickVendor(j),
            SDL_GetJoystickProduct(j),
        )
    };
    Ok(Opened {
        instance: id,
        joystick: j,
        path,
        serial,
        snapshot: DeviceSnapshot {
            identity: String::new(),
            name,
            kind: DeviceKind::Unknown,
            vendor: (vendor != 0).then_some(vendor),
            product: (product != 0).then_some(product),
            axes: vec![0.0; counts[0]],
            buttons: vec![false; counts[1]],
            hats: vec![Hat::Centre; counts[2]],
        },
    })
}

/// Every control of `o` as it stands.
fn read(o: &mut Opened) {
    let j = o.joystick;
    let index = |i: usize| c_int::try_from(i).unwrap_or(c_int::MAX);
    // SAFETY: `j` is open, and each index is below SDL's own count.
    unsafe {
        for (i, axis) in o.snapshot.axes.iter_mut().enumerate() {
            *axis = axis_value(SDL_GetJoystickAxis(j, index(i)));
        }
        for (i, button) in o.snapshot.buttons.iter_mut().enumerate() {
            *button = SDL_GetJoystickButton(j, index(i));
        }
        for (i, hat) in o.snapshot.hats.iter_mut().enumerate() {
            *hat = hat_value(SDL_GetJoystickHat(j, index(i)));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sdl3_sys::joystick::{SDL_HAT_CENTERED, SDL_HAT_LEFTDOWN, SDL_HAT_RIGHTUP};

    #[test]
    fn an_axis_reads_minus_one_to_one() {
        assert!((axis_value(i16::MIN) + 1.0).abs() < f32::EPSILON);
        assert!((axis_value(i16::MAX) - 1.0).abs() < f32::EPSILON);
        assert!(axis_value(0).abs() < 0.0001);
        assert!((axis_value(16384) - 0.5).abs() < 0.0001);
    }

    #[test]
    fn a_hat_is_one_of_eight_directions() {
        assert_eq!(hat_value(SDL_HAT_CENTERED), Hat::Centre);
        assert_eq!(hat_value(SDL_HAT_UP), Hat::North);
        assert_eq!(hat_value(SDL_HAT_RIGHTUP), Hat::NorthEast);
        assert_eq!(hat_value(SDL_HAT_LEFTDOWN), Hat::SouthWest);
        assert_eq!(hat_value(SDL_HAT_LEFT), Hat::West);
    }
}
