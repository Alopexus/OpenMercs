//! **The live devices through SDL3's joystick subsystem**, recorded into
//! the client's [`Census`] beside `record_gilrs`.
//!
//! SDL says how many axes, buttons and hats a device has, so each device
//! is `declared` and SDL's indices are the script's. An axis reads SDL's
//! -32768..32767 as -1..1; a hat is SDL's bitmask split into the census's
//! two halves (east positive, north negative, as `record_gilrs` gives them).
//! Each device's identity is `sdl3:<path>`, the path SDL gives it (on
//! Windows the device interface path), and its notes carry everything else
//! SDL says of it: serial, GUID (with the driver SDL opened it through),
//! instance id, type, versions, player index.

use std::collections::BTreeMap;
use std::ffi::{CStr, c_char, c_int};
use std::time::Instant;

use sdl3_sys::error::SDL_GetError;
use sdl3_sys::events::{
    SDL_EVENT_JOYSTICK_ADDED, SDL_EVENT_JOYSTICK_AXIS_MOTION, SDL_EVENT_JOYSTICK_BUTTON_DOWN,
    SDL_EVENT_JOYSTICK_BUTTON_UP, SDL_EVENT_JOYSTICK_HAT_MOTION, SDL_EVENT_JOYSTICK_REMOVED,
    SDL_Event, SDL_PollEvent, SDL_WaitEventTimeout,
};
use sdl3_sys::guid::{SDL_GUID, SDL_GUIDToString};
use sdl3_sys::hints::{SDL_HINT_JOYSTICK_ALLOW_BACKGROUND_EVENTS, SDL_SetHint};
use sdl3_sys::init::{SDL_INIT_JOYSTICK, SDL_Init, SDL_Quit};
use sdl3_sys::joystick::*;
use sdl3_sys::stdinc::SDL_free;
use sdl3_sys::version::{SDL_GetRevision, SDL_GetVersion};

use crate::devices::DeviceKind;
use crate::devices::census::{Census, RawControl, Seen, SeenDevice, SeenEvent};

fn text(p: *const c_char) -> Option<String> {
    (!p.is_null()).then(|| unsafe { CStr::from_ptr(p) }.to_string_lossy().into_owned())
}

fn error() -> String {
    text(SDL_GetError()).unwrap_or_default()
}

fn guid_text(guid: SDL_GUID) -> String {
    let mut buf = [0 as c_char; 33];
    unsafe { SDL_GUIDToString(guid, buf.as_mut_ptr(), buf.len() as c_int) };
    text(buf.as_ptr()).unwrap_or_default()
}

/// The driver SDL read a device through, from its GUID's signature byte
/// (SDL_joystick.c: `SDL_CreateJoystickGUID`, byte 14).
fn driver(guid: SDL_GUID) -> &'static str {
    match guid.data[14] {
        b'h' => "HIDAPI",
        b'r' => "RAWINPUT",
        b'v' => "virtual",
        b'w' => "WGI",
        b'x' => "XInput",
        b'g' => "GameInput",
        0 => "DirectInput, IOKit or evdev (no signature)",
        _ => "unknown signature",
    }
}

fn type_name(t: SDL_JoystickType) -> &'static str {
    match t {
        SDL_JOYSTICK_TYPE_GAMEPAD => "gamepad",
        SDL_JOYSTICK_TYPE_WHEEL => "wheel",
        SDL_JOYSTICK_TYPE_ARCADE_STICK => "arcade stick",
        SDL_JOYSTICK_TYPE_FLIGHT_STICK => "flight stick",
        SDL_JOYSTICK_TYPE_DANCE_PAD => "dance pad",
        SDL_JOYSTICK_TYPE_GUITAR => "guitar",
        SDL_JOYSTICK_TYPE_DRUM_KIT => "drum kit",
        SDL_JOYSTICK_TYPE_ARCADE_PAD => "arcade pad",
        SDL_JOYSTICK_TYPE_THROTTLE => "throttle",
        _ => "unknown",
    }
}

/// SDL started with the joystick subsystem alone; `SDL_Quit` on drop.
struct Sdl;

impl Sdl {
    fn start() -> Result<Self, String> {
        // The game will have a window; the census has none, and SDL drops a
        // joystick's events while windows exist and none has focus unless
        // this is set. Set it here as the game would.
        unsafe { SDL_SetHint(SDL_HINT_JOYSTICK_ALLOW_BACKGROUND_EVENTS, c"1".as_ptr()) };
        if !unsafe { SDL_Init(SDL_INIT_JOYSTICK) } {
            return Err(format!("SDL_Init(JOYSTICK) failed: {}", error()));
        }
        Ok(Self)
    }

    fn version() -> String {
        let v = SDL_GetVersion();
        format!(
            "SDL {}.{}.{} ({})",
            v / 1_000_000,
            v / 1000 % 1000,
            v % 1000,
            text(SDL_GetRevision()).unwrap_or_default()
        )
    }

    fn joysticks() -> Vec<SDL_JoystickID> {
        let mut n: c_int = 0;
        let list = unsafe { SDL_GetJoysticks(&mut n) };
        if list.is_null() {
            return Vec::new();
        }
        let ids = unsafe { std::slice::from_raw_parts(list, n as usize) }.to_vec();
        unsafe { SDL_free(list.cast()) };
        ids
    }
}

impl Drop for Sdl {
    fn drop(&mut self) {
        unsafe { SDL_Quit() };
    }
}

/// One opened device as SDL describes it.
struct Opened {
    joystick: *mut SDL_Joystick,
    device: SeenDevice,
    counts: [usize; 3],
}

fn open(id: SDL_JoystickID) -> Result<Opened, String> {
    let j = unsafe { SDL_OpenJoystick(id) };
    if j.is_null() {
        return Err(format!("SDL_OpenJoystick({}) failed: {}", id.0, error()));
    }
    let name = text(unsafe { SDL_GetJoystickName(j) }).unwrap_or_default();
    let path = text(unsafe { SDL_GetJoystickPath(j) });
    let serial = text(unsafe { SDL_GetJoystickSerial(j) });
    let guid = unsafe { SDL_GetJoystickGUID(j) };
    let axes = unsafe { SDL_GetNumJoystickAxes(j) }.max(0) as usize;
    let buttons = unsafe { SDL_GetNumJoystickButtons(j) }.max(0) as usize;
    let hats = unsafe { SDL_GetNumJoystickHats(j) }.max(0) as usize;
    let balls = unsafe { SDL_GetNumJoystickBalls(j) };
    let vendor = unsafe { SDL_GetJoystickVendor(j) };
    let product = unsafe { SDL_GetJoystickProduct(j) };
    let identity = match &path {
        Some(p) => format!("sdl3:{}", p.replace(char::is_whitespace, "_")),
        None => format!("sdl3:guid:{}:{}", guid_text(guid), id.0),
    };
    let device = SeenDevice {
        key: String::new(),
        identity,
        name,
        kind: DeviceKind::Unknown,
        vendor: (vendor != 0).then_some(vendor),
        product: (product != 0).then_some(product),
        notes: vec![
            format!("path {path:?}"),
            format!("serial {serial:?}"),
            format!("guid {} (driver {})", guid_text(guid), driver(guid)),
            format!(
                "instance id {}, player index {}, type {}",
                id.0,
                unsafe { SDL_GetJoystickPlayerIndex(j) },
                type_name(unsafe { SDL_GetJoystickType(j) })
            ),
            format!(
                "product version {:#06x}, firmware {:#06x}",
                unsafe { SDL_GetJoystickProductVersion(j) },
                unsafe { SDL_GetJoystickFirmwareVersion(j) }
            ),
            format!("SDL counts: {axes} axes, {buttons} buttons, {hats} hats, {balls} balls"),
        ],
        labels: BTreeMap::new(),
        declared: Some([axes, buttons, hats]),
    };
    Ok(Opened {
        joystick: j,
        device,
        counts: [axes, buttons, hats],
    })
}

/// An axis as -1..1.
fn axis_value(v: i16) -> f32 {
    ((f32::from(v) + 0.5) / 32767.5).clamp(-1.0, 1.0)
}

/// A hat's two halves as the census keeps them: east positive, north
/// negative.
fn hat_halves(bits: u8) -> (f32, f32) {
    let on = |b: u8| f32::from(u8::from(bits & b != 0));
    (
        on(SDL_HAT_RIGHT) - on(SDL_HAT_LEFT),
        on(SDL_HAT_DOWN) - on(SDL_HAT_UP),
    )
}

/// Every control's value now, as events at `seconds`.
fn current(o: &Opened, device: usize, seconds: f64, events: &mut Vec<SeenEvent>) {
    let mut push = |what| {
        events.push(SeenEvent {
            seconds,
            device,
            what,
        })
    };
    let [axes, buttons, hats] = o.counts;
    for a in 0..axes {
        let v = unsafe { SDL_GetJoystickAxis(o.joystick, a as c_int) };
        push(Seen::Control(RawControl::Axis(a as u32), axis_value(v)));
    }
    for b in 0..buttons {
        let down = unsafe { SDL_GetJoystickButton(o.joystick, b as c_int) };
        push(Seen::Control(
            RawControl::Button(b as u32),
            f32::from(u8::from(down)),
        ));
    }
    for h in 0..hats {
        let (x, y) = hat_halves(unsafe { SDL_GetJoystickHat(o.joystick, h as c_int) });
        push(Seen::Control(RawControl::HatX(h as u32), x));
        push(Seen::Control(RawControl::HatY(h as u32), y));
    }
}

/// **`--list`**: every device SDL finds, with what identifies it, opened
/// and closed. Run it twice to see what survives a restart.
pub fn list(say: &mut dyn FnMut(&str)) -> Result<(), String> {
    let _sdl = Sdl::start()?;
    say(&format!("sdl3-census: {}", Sdl::version()));
    let ids = Sdl::joysticks();
    say(&format!("{} joysticks", ids.len()));
    for id in ids {
        let o = open(id)?;
        say(&format!(
            "{:?} identity {}",
            o.device.name, o.device.identity
        ));
        for note in &o.device.notes {
            say(&format!("    {note}"));
        }
        unsafe { SDL_CloseJoystick(o.joystick) };
    }
    Ok(())
}

/// **The census through SDL3**, for `seconds`.
pub fn record_sdl3(seconds: f64, say: &mut dyn FnMut(&str)) -> Result<Census, String> {
    let _sdl = Sdl::start()?;
    let mut census = Census {
        backend: format!("{} (joystick subsystem)", Sdl::version()),
        seconds,
        ..Census::default()
    };
    // Instance id to (census device, the open joystick while plugged).
    let mut known: BTreeMap<u32, (usize, Option<Opened>)> = BTreeMap::new();
    let start = Instant::now();
    let meet = |census: &mut Census,
                known: &mut BTreeMap<u32, (usize, Option<Opened>)>,
                id: SDL_JoystickID,
                t: f64,
                say: &mut dyn FnMut(&str)|
     -> Result<(), String> {
        if known.get(&id.0).is_some_and(|(_, o)| o.is_some()) {
            return Ok(());
        }
        let o = open(id)?;
        let device = match known.get(&id.0) {
            Some((d, _)) => *d,
            None => {
                let mut d = o.device.clone();
                d.key = format!("d{}", census.devices.len());
                census.devices.push(d);
                census.devices.len() - 1
            }
        };
        say(&format!(
            "census: d{device} {:?} connected ({}; {})",
            o.device.name, o.device.identity, o.device.notes[5]
        ));
        census.events.push(SeenEvent {
            seconds: t,
            device,
            what: Seen::Plug,
        });
        current(&o, device, t, &mut census.events);
        known.insert(id.0, (device, Some(o)));
        Ok(())
    };
    for id in Sdl::joysticks() {
        meet(&mut census, &mut known, id, 0.0, say)?;
    }
    say(&format!(
        "census: recording for {seconds:.0} s: move every axis end to end, press every button, \
         turn every hat"
    ));
    let mut event: SDL_Event = unsafe { std::mem::zeroed() };
    while start.elapsed().as_secs_f64() < seconds {
        if !unsafe { SDL_WaitEventTimeout(&mut event, 20) } {
            continue;
        }
        loop {
            let t = start.elapsed().as_secs_f64();
            let kind = unsafe { event.r#type };
            let control = |which: SDL_JoystickID| known.get(&which.0).map(|(d, _)| *d);
            let mut push = |device: Option<usize>, what| {
                if let Some(device) = device {
                    census.events.push(SeenEvent {
                        seconds: t,
                        device,
                        what,
                    });
                }
            };
            if kind == SDL_EVENT_JOYSTICK_AXIS_MOTION.0 {
                let e = unsafe { event.jaxis };
                push(
                    control(e.which),
                    Seen::Control(RawControl::Axis(u32::from(e.axis)), axis_value(e.value)),
                );
            } else if kind == SDL_EVENT_JOYSTICK_BUTTON_DOWN.0
                || kind == SDL_EVENT_JOYSTICK_BUTTON_UP.0
            {
                let e = unsafe { event.jbutton };
                push(
                    control(e.which),
                    Seen::Control(
                        RawControl::Button(u32::from(e.button)),
                        f32::from(u8::from(e.down)),
                    ),
                );
            } else if kind == SDL_EVENT_JOYSTICK_HAT_MOTION.0 {
                let e = unsafe { event.jhat };
                let (x, y) = hat_halves(e.value);
                let d = control(e.which);
                push(d, Seen::Control(RawControl::HatX(u32::from(e.hat)), x));
                push(d, Seen::Control(RawControl::HatY(u32::from(e.hat)), y));
            } else if kind == SDL_EVENT_JOYSTICK_ADDED.0 {
                let e = unsafe { event.jdevice };
                meet(&mut census, &mut known, e.which, t, say)?;
            } else if kind == SDL_EVENT_JOYSTICK_REMOVED.0 {
                let e = unsafe { event.jdevice };
                if let Some((device, open)) = known.get_mut(&e.which.0) {
                    if let Some(o) = open.take() {
                        unsafe { SDL_CloseJoystick(o.joystick) };
                    }
                    say(&format!("census: d{device} disconnected"));
                    census.events.push(SeenEvent {
                        seconds: t,
                        device: *device,
                        what: Seen::Unplug,
                    });
                }
            }
            if !unsafe { SDL_PollEvent(&mut event) } {
                break;
            }
        }
    }
    for (_, open) in known.values_mut() {
        if let Some(o) = open.take() {
            unsafe { SDL_CloseJoystick(o.joystick) };
        }
    }
    Ok(census)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_axis_reads_minus_one_to_one() {
        assert_eq!(axis_value(i16::MIN), -1.0);
        assert_eq!(axis_value(i16::MAX), 1.0);
        assert!(axis_value(0).abs() < 0.0001);
        assert!((axis_value(16384) - 0.5).abs() < 0.0001);
    }

    #[test]
    fn a_hat_splits_into_east_and_south_halves() {
        assert_eq!(hat_halves(SDL_HAT_CENTERED), (0.0, 0.0));
        assert_eq!(hat_halves(SDL_HAT_UP), (0.0, -1.0));
        assert_eq!(hat_halves(SDL_HAT_RIGHTUP), (1.0, -1.0));
        assert_eq!(hat_halves(SDL_HAT_LEFTDOWN), (-1.0, 1.0));
    }
}
