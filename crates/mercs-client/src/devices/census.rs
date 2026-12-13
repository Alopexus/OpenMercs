//! **The input census** (`--probe input-census`): what the device library
//! sees of every connected device, written to a small report a tester can
//! send back ([PLAN_FLIGHT_DEVICES.md](../../../../docs/PLAN_FLIGHT_DEVICES.md),
//! *Testing without sticks*).
//!
//! For `MERCS_CENSUS_SECONDS` (15 by default) it records every change of
//! every control while the player moves each one end to end, then writes
//! `input-census.txt` (or `MERCS_CENSUS_OUT`): a comment block naming each
//! device (its name, the library's identity for it, vendor and product,
//! each control seen with its code, the library's own name for it, and its
//! range), then the recording as an input script ([`super::script`]), so
//! `MERCS_INPUT_SCRIPT=input-census.txt` plays the tester's hardware back.
//!
//! **What it reads**: `gilrs`, as the pad does (phase 0's trial of it; see
//! the plan's *The library*). A device's controls are numbered in the order
//! of the codes the library gives them, and only the controls seen moving
//! are counted: `gilrs` 0.11 does not say how many a device has. Values are
//! the device's own, with `gilrs`'s reinterpretations undone where they are
//! known: an axis it maps to a trigger (0..1) is put back to -1..1, and the
//! Y axes it reverses are reversed back. With `MERCS_INPUT_SCRIPT` set, the
//! census reads the scripted devices instead, which is how its tests run.

use std::collections::{BTreeMap, BTreeSet};

use super::script::{DeviceDecl, Event, Op, Script};
use super::{DeviceKind, Hat};

/// `MERCS_CENSUS_SECONDS=<s>`: how long the census records.
pub const SECONDS: &str = "MERCS_CENSUS_SECONDS";
/// `MERCS_CENSUS_OUT=<file>`: where the report goes.
pub const OUT: &str = "MERCS_CENSUS_OUT";
const DEFAULT_SECONDS: f64 = 15.0;
const DEFAULT_OUT: &str = "input-census.txt";
/// Two halves of one hat seen this close together are one movement.
const HAT_PAIR_SECONDS: f64 = 0.002;

/// A control as the library codes it, before it is numbered.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RawControl {
    Axis(u32),
    Button(u32),
    /// A hat's east-west half; the number is the hat's.
    HatX(u32),
    /// A hat's north-south half, negative north as a device reports it.
    HatY(u32),
}

/// What happened, as recorded.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Seen {
    Plug,
    Unplug,
    Control(RawControl, f32),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SeenEvent {
    pub seconds: f64,
    pub device: usize,
    pub what: Seen,
}

/// One device as the census met it.
#[derive(Debug, Clone, Default)]
pub struct SeenDevice {
    /// The key its script lines use (`d0`, or a script's own).
    pub key: String,
    pub identity: String,
    pub name: String,
    pub kind: DeviceKind,
    pub vendor: Option<u16>,
    pub product: Option<u16>,
    /// What else the library says of it, one line each.
    pub notes: Vec<String>,
    /// The library's own name for each control code (`LeftStickX`).
    pub labels: BTreeMap<RawControl, String>,
    /// The counts a source knows without seeing the controls move (a script
    /// does; `gilrs` does not), and with them the codes are the indices.
    pub declared: Option<[usize; 3]>,
}

/// A recording: the devices met and every change, in time order.
#[derive(Debug, Clone, Default)]
pub struct Census {
    /// Which library read the devices, for the report's head.
    pub backend: String,
    pub seconds: f64,
    pub devices: Vec<SeenDevice>,
    pub events: Vec<SeenEvent>,
}

/// A control's numbering and what was seen of it.
struct Numbered {
    axes: BTreeMap<RawControl, usize>,
    buttons: BTreeMap<RawControl, usize>,
    hats: BTreeMap<u32, usize>,
}

impl Census {
    /// Number one device's controls: by the code when the source declared
    /// them, otherwise in code order among those seen.
    fn number(&self, device: usize) -> Numbered {
        let seen: BTreeSet<RawControl> = self
            .events
            .iter()
            .filter(|e| e.device == device)
            .filter_map(|e| match e.what {
                Seen::Control(c, _) => Some(c),
                _ => None,
            })
            .collect();
        let declared = self.devices[device].declared.is_some();
        let index = |code: u32, n: usize| if declared { code as usize } else { n };
        let axes = seen
            .iter()
            .filter(|c| matches!(c, RawControl::Axis(_)))
            .enumerate()
            .map(|(n, c)| {
                let RawControl::Axis(code) = *c else {
                    unreachable!()
                };
                (*c, index(code, n))
            })
            .collect();
        let buttons = seen
            .iter()
            .filter(|c| matches!(c, RawControl::Button(_)))
            .enumerate()
            .map(|(n, c)| {
                let RawControl::Button(code) = *c else {
                    unreachable!()
                };
                (*c, index(code, n))
            })
            .collect();
        let hat_codes: BTreeSet<u32> = seen
            .iter()
            .filter_map(|c| match c {
                RawControl::HatX(h) | RawControl::HatY(h) => Some(*h),
                _ => None,
            })
            .collect();
        let hats = hat_codes
            .into_iter()
            .enumerate()
            .map(|(n, h)| (h, index(h, n)))
            .collect();
        Numbered {
            axes,
            buttons,
            hats,
        }
    }

    /// **The recording as an input script**: each device declared with the
    /// controls seen (or declared), each change a timed line.
    pub fn to_script(&self) -> Script {
        let numbered: Vec<Numbered> = (0..self.devices.len()).map(|d| self.number(d)).collect();
        let devices = self
            .devices
            .iter()
            .zip(&numbered)
            .enumerate()
            .map(|(n, (d, num))| {
                let [axes, buttons, hats] = d.declared.unwrap_or([
                    num.axes.values().max().map_or(0, |m| m + 1),
                    num.buttons.values().max().map_or(0, |m| m + 1),
                    num.hats.values().max().map_or(0, |m| m + 1),
                ]);
                let key = if d.key.is_empty() {
                    format!("d{n}")
                } else {
                    d.key.clone()
                };
                let mut decl = DeviceDecl::new(&key, &d.name, axes, buttons, hats);
                decl.identity = d.identity.clone();
                decl.kind = d.kind;
                decl.vendor = d.vendor;
                decl.product = d.product;
                decl
            })
            .collect();
        // Each hat's halves as last seen, and the direction last written.
        let mut hat_axes: BTreeMap<(usize, u32), (f32, f32, Hat)> = BTreeMap::new();
        let mut events = Vec::new();
        for (at, e) in self.events.iter().enumerate() {
            let num = &numbered[e.device];
            let op = match e.what {
                Seen::Plug => Op::Plug,
                Seen::Unplug => Op::Unplug,
                Seen::Control(c @ RawControl::Axis(_), v) => Op::Axis(num.axes[&c], v),
                Seen::Control(c @ RawControl::Button(_), v) => Op::Button(num.buttons[&c], v > 0.5),
                Seen::Control(RawControl::HatX(h) | RawControl::HatY(h), v) => {
                    let xy = hat_axes.entry((e.device, h)).or_default();
                    match e.what {
                        Seen::Control(RawControl::HatX(_), _) => xy.0 = v,
                        _ => xy.1 = v,
                    }
                    // A hat moved diagonally sends its halves one after
                    // the other: write the direction once both are in.
                    let other_half_follows = self.events.get(at + 1).is_some_and(|next| {
                        next.device == e.device
                            && (next.seconds - e.seconds).abs() < HAT_PAIR_SECONDS
                            && matches!(next.what, Seen::Control(
                                RawControl::HatX(n) | RawControl::HatY(n), _) if n == h)
                    });
                    let now = Hat::from_axes(xy.0, -xy.1);
                    if other_half_follows || now == xy.2 {
                        continue;
                    }
                    xy.2 = now;
                    Op::Hat(num.hats[&h], now)
                }
            };
            events.push(Event {
                seconds: e.seconds,
                device: e.device,
                op,
            });
        }
        Script { devices, events }
    }

    /// **The report**: the comment block, then the script.
    pub fn report(&self) -> String {
        let mut out = String::new();
        out.push_str("# OpenMercs input census, version 1\n");
        out.push_str(&format!(
            "# {} {}, read by {}, {:.1} s recorded\n",
            std::env::consts::OS,
            std::env::consts::ARCH,
            self.backend,
            self.seconds
        ));
        out.push_str(
            "# The lines after this block are an input script: \
             MERCS_INPUT_SCRIPT=<this file> plays it back.\n",
        );
        if self.devices.is_empty() {
            out.push_str("#\n# No device was found.\n");
        }
        let numbered: Vec<Numbered> = (0..self.devices.len()).map(|d| self.number(d)).collect();
        for (n, (d, num)) in self.devices.iter().zip(&numbered).enumerate() {
            out.push_str(&format!("#\n# device {}: {:?}\n", d.key, d.name));
            out.push_str(&format!("#   identity {}\n", d.identity));
            out.push_str(&format!(
                "#   vendor {}, product {}\n",
                d.vendor.map_or("?".to_owned(), |v| format!("{v:04x}")),
                d.product.map_or("?".to_owned(), |p| format!("{p:04x}"))
            ));
            for note in &d.notes {
                out.push_str(&format!("#   {note}\n"));
            }
            let mut rows: Vec<(String, RawControl)> = Vec::new();
            rows.extend(num.axes.iter().map(|(c, i)| (format!("axis {i}"), *c)));
            rows.extend(num.buttons.iter().map(|(c, i)| (format!("button {i}"), *c)));
            for (h, i) in &num.hats {
                rows.push((format!("hat {i} x"), RawControl::HatX(*h)));
                rows.push((format!("hat {i} y"), RawControl::HatY(*h)));
            }
            if rows.is_empty() {
                out.push_str("#   no control was seen moving\n");
            }
            for (label, control) in rows {
                let values: Vec<f32> = self
                    .events
                    .iter()
                    .filter(|e| e.device == n)
                    .filter_map(|e| match e.what {
                        Seen::Control(c, v) if c == control => Some(v),
                        _ => None,
                    })
                    .collect();
                let lo = values.iter().copied().fold(f32::INFINITY, f32::min);
                let hi = values.iter().copied().fold(f32::NEG_INFINITY, f32::max);
                let code = match control {
                    RawControl::Axis(c)
                    | RawControl::Button(c)
                    | RawControl::HatX(c)
                    | RawControl::HatY(c) => c,
                };
                out.push_str(&format!(
                    "#   {label}: code {code:#x} ({}), {} changes, {lo:.3}..{hi:.3}\n",
                    d.labels.get(&control).map_or("-", String::as_str),
                    values.len()
                ));
            }
        }
        out.push_str("#\n");
        out.push_str(&self.to_script().to_text());
        out
    }

    /// **A script's devices, recorded**: what the census would see if the
    /// script's devices were real, at every event, with no clock.
    pub fn of_script(script: &Script) -> Self {
        let devices = script
            .devices
            .iter()
            .map(|d| SeenDevice {
                key: d.key.clone(),
                identity: d.identity.clone(),
                name: d.name.clone(),
                kind: d.kind,
                vendor: d.vendor,
                product: d.product,
                notes: vec!["a scripted device (MERCS_INPUT_SCRIPT)".to_owned()],
                labels: BTreeMap::new(),
                declared: Some([d.axes, d.buttons, d.hats]),
            })
            .collect();
        let mut events = Vec::new();
        for e in &script.events {
            let mut push = |what| {
                events.push(SeenEvent {
                    seconds: e.seconds,
                    device: e.device,
                    what,
                });
            };
            match e.op {
                Op::Plug => push(Seen::Plug),
                Op::Unplug => push(Seen::Unplug),
                Op::Axis(i, v) => push(Seen::Control(RawControl::Axis(i as u32), v)),
                Op::Button(i, b) => push(Seen::Control(
                    RawControl::Button(i as u32),
                    f32::from(u8::from(b)),
                )),
                Op::Hat(i, h) => {
                    let (x, y) = hat_axes(h);
                    push(Seen::Control(RawControl::HatX(i as u32), x));
                    push(Seen::Control(RawControl::HatY(i as u32), -y));
                }
            }
        }
        Census {
            backend: "the scripted backend".to_owned(),
            seconds: script.duration(),
            devices,
            events,
        }
    }
}

/// A hat's two axes, east and north positive.
fn hat_axes(hat: Hat) -> (f32, f32) {
    match hat {
        Hat::Centre => (0.0, 0.0),
        Hat::North => (0.0, 1.0),
        Hat::NorthEast => (1.0, 1.0),
        Hat::East => (1.0, 0.0),
        Hat::SouthEast => (1.0, -1.0),
        Hat::South => (0.0, -1.0),
        Hat::SouthWest => (-1.0, -1.0),
        Hat::West => (-1.0, 0.0),
        Hat::NorthWest => (-1.0, 1.0),
    }
}

/// **The live devices through `gilrs`**, recorded for `seconds`. `say` is
/// told when the recording starts and each device met.
pub fn record_gilrs(seconds: f64, say: &mut dyn FnMut(&str)) -> Result<Census, String> {
    use gilrs::EventType;
    // No filters: the census wants every change, jitter included.
    let mut gilrs = gilrs::GilrsBuilder::new()
        .with_default_filters(false)
        .build()
        .map_err(|e| format!("gilrs did not open: {e}"))?;
    let mut census = Census {
        backend: format!("gilrs 0.11 ({})", platform_backend()),
        seconds,
        ..Census::default()
    };
    let mut keys: BTreeMap<usize, usize> = BTreeMap::new();
    let mut meet = |gilrs: &gilrs::Gilrs, census: &mut Census, id: gilrs::GamepadId| -> usize {
        *keys.entry(usize::from(id)).or_insert_with(|| {
            let pad = gilrs.gamepad(id);
            let uuid: String = pad.uuid().iter().map(|b| format!("{b:02x}")).collect();
            let gamepad = pad.uuid() == [0; 16];
            census.devices.push(SeenDevice {
                key: format!("d{}", census.devices.len()),
                identity: format!("gilrs:{uuid}:{}", usize::from(id)),
                name: pad.name().to_owned(),
                kind: if gamepad {
                    DeviceKind::Gamepad
                } else {
                    DeviceKind::Unknown
                },
                vendor: pad.vendor_id(),
                product: pad.product_id(),
                notes: vec![
                    format!("os name {:?}", pad.os_name()),
                    format!(
                        "gilrs id {}, uuid {uuid}, mapping {:?}{}",
                        usize::from(id),
                        pad.mapping_source(),
                        pad.map_name()
                            .map_or(String::new(), |m| format!(" ({m:?})"))
                    ),
                    format!(
                        "force feedback {}, power {:?}",
                        pad.is_ff_supported(),
                        pad.power_info()
                    ),
                ],
                labels: BTreeMap::new(),
                declared: None,
            });
            census.devices.len() - 1
        })
    };
    let ids: Vec<gilrs::GamepadId> = gilrs.gamepads().map(|(id, _)| id).collect();
    for id in ids {
        let device = meet(&gilrs, &mut census, id);
        census.events.push(SeenEvent {
            seconds: 0.0,
            device,
            what: Seen::Plug,
        });
        say(&format!(
            "census: d{device} {:?} connected",
            census.devices[device].name
        ));
    }
    say(&format!(
        "census: recording for {seconds:.0} s: move every axis end to end, press every button, \
         turn every hat"
    ));
    let start = std::time::Instant::now();
    while start.elapsed().as_secs_f64() < seconds {
        let Some(event) = gilrs.next_event_blocking(Some(std::time::Duration::from_millis(20)))
        else {
            continue;
        };
        let t = start.elapsed().as_secs_f64();
        let device = meet(&gilrs, &mut census, event.id);
        let what = match event.event {
            EventType::Connected => {
                say(&format!(
                    "census: d{device} {:?} connected",
                    census.devices[device].name
                ));
                Seen::Plug
            }
            EventType::Disconnected => {
                say(&format!("census: d{device} disconnected"));
                Seen::Unplug
            }
            EventType::AxisChanged(axis, value, code) => {
                let control = raw_control(code, true);
                census.devices[device]
                    .labels
                    .entry(control)
                    .or_insert_with(|| format!("{axis:?}"));
                // gilrs reverses the Y axes it names; put them back.
                let value = match axis {
                    gilrs::Axis::LeftStickY | gilrs::Axis::RightStickY | gilrs::Axis::DPadY => {
                        -value
                    }
                    _ => value,
                };
                Seen::Control(control, value)
            }
            EventType::ButtonChanged(button, value, code) => {
                let control = raw_control(code, false);
                census.devices[device]
                    .labels
                    .entry(control)
                    .or_insert_with(|| format!("{button:?}"));
                match control {
                    // An axis gilrs maps to a trigger reads 0..1.
                    RawControl::Axis(_) => Seen::Control(control, value * 2.0 - 1.0),
                    _ => Seen::Control(control, value),
                }
            }
            // ButtonPressed and Released repeat what ButtonChanged says.
            _ => continue,
        };
        census.events.push(SeenEvent {
            seconds: t,
            device,
            what,
        });
    }
    Ok(census)
}

/// Which of `gilrs`'s backends this build reads through.
fn platform_backend() -> &'static str {
    if cfg!(windows) {
        "Windows.Gaming.Input"
    } else if cfg!(target_os = "linux") {
        "evdev"
    } else if cfg!(target_os = "macos") {
        "IOKit"
    } else {
        "none"
    }
}

/// **A `gilrs` code as a control.** The code's packing is the platform's:
/// on Windows `kind << 16 | index` with kind 0 a button, 1 an axis and 2 a
/// hat's half (two per hat, x then y); on Linux `type << 16 | code`, the
/// hats `ABS_HAT0X..ABS_HAT3Y`. Elsewhere the event's own kind decides.
fn raw_control(code: gilrs::ev::Code, axis_event: bool) -> RawControl {
    let n = code.into_u32();
    if cfg!(windows) {
        match n >> 16 {
            0 => return RawControl::Button(n),
            1 => return RawControl::Axis(n),
            2 => {
                let half = n & 0xffff;
                return if half % 2 == 0 {
                    RawControl::HatX(half / 2)
                } else {
                    RawControl::HatY(half / 2)
                };
            }
            _ => {}
        }
    }
    if cfg!(target_os = "linux") {
        const EV_ABS: u32 = 3;
        const ABS_HAT0X: u32 = 0x10;
        const ABS_HAT3Y: u32 = 0x17;
        let code = n & 0xffff;
        if n >> 16 == EV_ABS && (ABS_HAT0X..=ABS_HAT3Y).contains(&code) {
            let half = code - ABS_HAT0X;
            return if half % 2 == 0 {
                RawControl::HatX(half / 2)
            } else {
                RawControl::HatY(half / 2)
            };
        }
    }
    if axis_event {
        RawControl::Axis(n)
    } else {
        RawControl::Button(n)
    }
}

/// **`--probe input-census`**: the census of the scripted devices when
/// `MERCS_INPUT_SCRIPT` names some, of the live ones otherwise, written to
/// the report. Returns the census and where it went, or what stopped it.
pub fn run(say: &mut dyn FnMut(&str)) -> Result<(Census, std::path::PathBuf), String> {
    let census = match super::script::ScriptedDevices::from_env() {
        Some(scripted) => Census::of_script(&scripted?.script),
        None => {
            let seconds = std::env::var(SECONDS)
                .ok()
                .and_then(|s| s.parse::<f64>().ok())
                .filter(|s| s.is_finite() && *s > 0.0)
                .unwrap_or(DEFAULT_SECONDS);
            record_gilrs(seconds, say)?
        }
    };
    let out = std::env::var_os(OUT)
        .filter(|v| !v.is_empty())
        .map_or_else(|| std::path::PathBuf::from(DEFAULT_OUT), Into::into);
    std::fs::write(&out, census.report())
        .map_err(|e| format!("{} not written: {e}", out.display()))?;
    Ok((census, out))
}

#[cfg(test)]
mod tests {
    use super::*;

    const PANEL_AND_STICK: &str = r#"
device stick identity=x3d kind=stick axes=4 buttons=12 hats=1 vendor=046d product=c215 name="Logitech Extreme 3D"
device panel kind=panel axes=0 buttons=64 hats=0 name="Button Box"
0 plug stick
0 plug panel
0.1 axis stick 0 -1
0.2 axis stick 0 1
0.3 hat stick 0 ne
0.4 hat stick 0 c
0.5 button panel 63 1
0.6 button panel 63 0
1.0 unplug stick
1.5 plug stick
"#;

    #[test]
    fn a_census_of_a_script_is_the_script() {
        let script = Script::parse(PANEL_AND_STICK).unwrap();
        let census = Census::of_script(&script);
        assert_eq!(census.to_script(), script);
        let report = census.report();
        let again = Script::parse(&report).unwrap();
        assert_eq!(again.events, script.events);
        assert_eq!(again.devices[0].identity, "x3d");
        assert_eq!(again.devices[1].buttons, 64);
        assert!(report.contains("#   button 63: code 0x3f (-), 2 changes, 0.000..1.000"));
    }

    #[test]
    fn a_live_census_numbers_what_it_saw() {
        // As gilrs would give it on Windows: codes `kind << 16 | index`.
        let mut census = Census {
            backend: "test".into(),
            seconds: 1.0,
            devices: vec![SeenDevice {
                identity: "gilrs:0:0".into(),
                name: "vJoy Device".into(),
                ..SeenDevice::default()
            }],
            events: vec![],
        };
        let mut at = |seconds, what| {
            census.events.push(SeenEvent {
                seconds,
                device: 0,
                what,
            });
        };
        at(0.0, Seen::Plug);
        at(0.1, Seen::Control(RawControl::Axis(0x10007), 0.5));
        at(0.2, Seen::Control(RawControl::Axis(0x10002), -1.0));
        at(0.3, Seen::Control(RawControl::Button(5), 1.0));
        at(0.4, Seen::Control(RawControl::HatY(1), -1.0));
        at(0.5, Seen::Control(RawControl::HatX(1), 1.0));
        let script = census.to_script();
        let d = &script.devices[0];
        assert_eq!((d.axes, d.buttons, d.hats), (2, 1, 1));
        let ops: Vec<Op> = script.events.iter().map(|e| e.op).collect();
        assert_eq!(
            ops,
            vec![
                Op::Plug,
                Op::Axis(1, 0.5),
                Op::Axis(0, -1.0),
                Op::Button(0, true),
                Op::Hat(0, Hat::North),
                Op::Hat(0, Hat::NorthEast),
            ]
        );
    }
}
