//! **The input script**: timed device snapshots in a small text file, the
//! format the scripted backend plays (`MERCS_INPUT_SCRIPT=<file>`), the
//! census writes (`--probe input-census`) and the vJoy feeder plays on
//! virtual joysticks (`tools/input-devices/vjoy_feeder.py`). A tester's
//! census report is a script, so his hardware can be played back here.
//!
//! ```text
//! # comments run to the end of a timed line (a device line has none)
//! device <key> [identity=<text>] [kind=<kind>] axes=<n> buttons=<n> hats=<n>
//!        [vendor=<hex>] [product=<hex>] [noise=<amplitude>] [vjoy=<n>] name="<text>"
//! <seconds> plug <key>
//! <seconds> unplug <key>
//! <seconds> axis <key> <index> <value, -1..1>
//! <seconds> button <key> <index> <0|1>
//! <seconds> hat <key> <index> <c|n|ne|e|se|s|sw|w|nw>
//! ```
//!
//! A `device` line declares a device and its shape; it is not connected
//! until a `plug` line. A control keeps its last value while unplugged, as a
//! physical one does. `identity` defaults to the key: two devices with one
//! name and one vendor and product are two identities, which is what a HOSAS
//! of identical sticks needs. `noise` adds a deterministic jitter of that
//! amplitude to every axis, because a real pot is never still. Keys of the
//! line the script does not know (`vjoy=`) are kept for the tools that do.

use super::{DeviceKind, DeviceSnapshot, Hat};

/// One `device` line.
#[derive(Debug, Clone, PartialEq)]
pub struct DeviceDecl {
    pub key: String,
    pub identity: String,
    pub name: String,
    pub kind: DeviceKind,
    pub vendor: Option<u16>,
    pub product: Option<u16>,
    pub axes: usize,
    pub buttons: usize,
    pub hats: usize,
    pub noise: f32,
    /// `key=value` pairs this module does not read (`vjoy=1`), in order.
    pub extra: Vec<(String, String)>,
}

impl DeviceDecl {
    /// A device of `axes`, `buttons` and `hats`, its identity its key.
    pub fn new(key: &str, name: &str, axes: usize, buttons: usize, hats: usize) -> Self {
        Self {
            key: key.to_owned(),
            identity: key.to_owned(),
            name: name.to_owned(),
            kind: DeviceKind::Unknown,
            vendor: None,
            product: None,
            axes,
            buttons,
            hats,
            noise: 0.0,
            extra: Vec::new(),
        }
    }
}

/// What a timed line does.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Op {
    Plug,
    Unplug,
    Axis(usize, f32),
    Button(usize, bool),
    Hat(usize, Hat),
}

/// One timed line: at `seconds`, `op` on the `device`-th declared device.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Event {
    pub seconds: f64,
    pub device: usize,
    pub op: Op,
}

/// A parsed script: its devices and its events, in time order (lines of one
/// time keep the file's order).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Script {
    pub devices: Vec<DeviceDecl>,
    pub events: Vec<Event>,
}

/// One device's controls at a moment, and whether it is plugged in.
#[derive(Debug, Clone)]
struct Live {
    plugged: bool,
    axes: Vec<f32>,
    buttons: Vec<bool>,
    hats: Vec<Hat>,
}

impl Script {
    /// Read a script; an error names the line.
    pub fn parse(text: &str) -> Result<Self, String> {
        let mut script = Script::default();
        for (number, raw) in text.lines().enumerate() {
            let number = number + 1;
            let line = raw.trim();
            if let Some(rest) = line.strip_prefix("device ") {
                let decl = parse_device(rest).map_err(|e| format!("line {number}: {e}"))?;
                if script.devices.iter().any(|d| d.key == decl.key) {
                    return Err(format!("line {number}: device {} declared twice", decl.key));
                }
                script.devices.push(decl);
                continue;
            }
            let line = line.split('#').next().unwrap_or("").trim();
            if line.is_empty() {
                continue;
            }
            let event = script
                .parse_event(line)
                .map_err(|e| format!("line {number}: {e}: {raw:?}"))?;
            script.events.push(event);
        }
        script
            .events
            .sort_by(|a, b| a.seconds.total_cmp(&b.seconds));
        Ok(script)
    }

    fn parse_event(&self, line: &str) -> Result<Event, String> {
        let words: Vec<&str> = line.split_whitespace().collect();
        let [time, op, key, rest @ ..] = words.as_slice() else {
            return Err("a timed line is `<seconds> <op> <device> ...`".to_owned());
        };
        let seconds: f64 = time.parse().map_err(|_| "no time".to_owned())?;
        if !seconds.is_finite() || seconds < 0.0 {
            return Err("a time is seconds from the start, not negative".to_owned());
        }
        let device = self
            .devices
            .iter()
            .position(|d| d.key == *key)
            .ok_or_else(|| format!("no device {key} declared above"))?;
        let decl = &self.devices[device];
        let index = |limit: usize, what: &str| -> Result<usize, String> {
            let index: usize = rest
                .first()
                .and_then(|i| i.parse().ok())
                .ok_or_else(|| format!("{what} needs an index"))?;
            if index >= limit {
                return Err(format!("{key} has {limit} {what}s, not {}", index + 1));
            }
            Ok(index)
        };
        let value = || rest.get(1).copied().ok_or_else(|| "no value".to_owned());
        let op = match *op {
            "plug" => Op::Plug,
            "unplug" => Op::Unplug,
            "axis" => {
                let at = index(decl.axes, "axis")?;
                let v: f32 = value()?.parse().map_err(|_| "an axis value is a number")?;
                Op::Axis(at, v.clamp(-1.0, 1.0))
            }
            "button" => {
                let at = index(decl.buttons, "button")?;
                Op::Button(
                    at,
                    match value()? {
                        "1" => true,
                        "0" => false,
                        _ => return Err("a button is 0 or 1".to_owned()),
                    },
                )
            }
            "hat" => {
                let at = index(decl.hats, "hat")?;
                Op::Hat(
                    at,
                    Hat::from_name(value()?).ok_or("a hat is c, n, ne, e, se, s, sw, w or nw")?,
                )
            }
            other => return Err(format!("no op {other:?}")),
        };
        Ok(Event {
            seconds,
            device,
            op,
        })
    }

    /// The script as text, which [`Script::parse`] reads back to the same.
    pub fn to_text(&self) -> String {
        let mut out = String::new();
        for d in &self.devices {
            out.push_str(&format!("device {}", d.key));
            if d.identity != d.key {
                out.push_str(&format!(" identity={}", d.identity));
            }
            out.push_str(&format!(
                " kind={} axes={} buttons={} hats={}",
                d.kind.name(),
                d.axes,
                d.buttons,
                d.hats
            ));
            if let Some(v) = d.vendor {
                out.push_str(&format!(" vendor={v:04x}"));
            }
            if let Some(p) = d.product {
                out.push_str(&format!(" product={p:04x}"));
            }
            if d.noise > 0.0 {
                out.push_str(&format!(" noise={}", d.noise));
            }
            for (k, v) in &d.extra {
                out.push_str(&format!(" {k}={v}"));
            }
            out.push_str(&format!(" name=\"{}\"\n", d.name.replace('"', "'")));
        }
        for e in &self.events {
            let key = &self.devices[e.device].key;
            let t = e.seconds;
            match e.op {
                Op::Plug => out.push_str(&format!("{t:.3} plug {key}\n")),
                Op::Unplug => out.push_str(&format!("{t:.3} unplug {key}\n")),
                Op::Axis(i, v) => out.push_str(&format!("{t:.3} axis {key} {i} {v:.4}\n")),
                Op::Button(i, b) => {
                    out.push_str(&format!("{t:.3} button {key} {i} {}\n", u8::from(b)));
                }
                Op::Hat(i, h) => out.push_str(&format!("{t:.3} hat {key} {i} {}\n", h.name())),
            }
        }
        out
    }

    /// The time of the last event.
    pub fn duration(&self) -> f64 {
        self.events.last().map_or(0.0, |e| e.seconds)
    }

    /// **The connected devices at `seconds`**: every event up to and at that
    /// time applied, the devices plugged in then, in declaration order.
    pub fn at(&self, seconds: f64) -> Vec<DeviceSnapshot> {
        let mut live: Vec<Live> = self
            .devices
            .iter()
            .map(|d| Live {
                plugged: false,
                axes: vec![0.0; d.axes],
                buttons: vec![false; d.buttons],
                hats: vec![Hat::Centre; d.hats],
            })
            .collect();
        for e in self.events.iter().take_while(|e| e.seconds <= seconds) {
            let l = &mut live[e.device];
            match e.op {
                Op::Plug => l.plugged = true,
                Op::Unplug => l.plugged = false,
                Op::Axis(i, v) => l.axes[i] = v,
                Op::Button(i, b) => l.buttons[i] = b,
                Op::Hat(i, h) => l.hats[i] = h,
            }
        }
        self.devices
            .iter()
            .zip(live)
            .enumerate()
            .filter(|(_, (_, l))| l.plugged)
            .map(|(n, (d, l))| DeviceSnapshot {
                identity: d.identity.clone(),
                name: d.name.clone(),
                kind: d.kind,
                vendor: d.vendor,
                product: d.product,
                axes: l
                    .axes
                    .iter()
                    .enumerate()
                    .map(|(i, v)| (v + d.noise * jitter(n, i, seconds)).clamp(-1.0, 1.0))
                    .collect(),
                buttons: l.buttons,
                hats: l.hats,
            })
            .collect()
    }
}

/// A deterministic jitter in `-1..1` for device `n`'s axis `i` at a moment
/// (a new value each millisecond), so a noisy script plays the same twice.
fn jitter(n: usize, i: usize, seconds: f64) -> f32 {
    let tick = (seconds * 1000.0) as u64;
    let mut x = tick ^ ((n as u64) << 48) ^ ((i as u64) << 40) ^ 0x9E37_79B9_7F4A_7C15;
    x ^= x >> 33;
    x = x.wrapping_mul(0xFF51_AFD7_ED55_8CCD);
    x ^= x >> 33;
    x = x.wrapping_mul(0xC4CE_B9FE_1A85_EC53);
    x ^= x >> 33;
    (x >> 40) as f32 / (1u64 << 23) as f32 - 1.0
}

fn parse_device(rest: &str) -> Result<DeviceDecl, String> {
    let (head, name) = match rest.split_once(" name=\"") {
        Some((head, tail)) => (
            head,
            tail.strip_suffix('"')
                .ok_or("a device's name ends with a quote")?,
        ),
        None => (rest, ""),
    };
    let mut words = head.split_whitespace();
    let key = words.next().ok_or("a device line names its key")?;
    let mut decl = DeviceDecl::new(key, name, 0, 0, 0);
    for word in words {
        let (k, v) = word
            .split_once('=')
            .ok_or_else(|| format!("{word:?} is not key=value"))?;
        let count = || v.parse::<usize>().map_err(|_| format!("{k} is a count"));
        let hex = || {
            u16::from_str_radix(v, 16)
                .map(Some)
                .map_err(|_| format!("{k} is four hex digits"))
        };
        match k {
            "identity" => decl.identity = v.to_owned(),
            "kind" => decl.kind = DeviceKind::from_name(v).ok_or("no such kind")?,
            "axes" => decl.axes = count()?,
            "buttons" => decl.buttons = count()?,
            "hats" => decl.hats = count()?,
            "vendor" => decl.vendor = hex()?,
            "product" => decl.product = hex()?,
            "noise" => decl.noise = v.parse().map_err(|_| "noise is a number")?,
            _ => decl.extra.push((k.to_owned(), v.to_owned())),
        }
    }
    Ok(decl)
}

/// **The scripted backend**: a script played against the clock from when it
/// was opened, as if its devices were connected. Phase 0 has no reader of
/// its clock but its tests and the census; phase 1's device read takes a
/// snapshot of it each frame.
#[cfg_attr(not(test), allow(dead_code))]
pub struct ScriptedDevices {
    pub script: Script,
    start: std::time::Instant,
}

/// `MERCS_INPUT_SCRIPT=<file>`: the script the scripted backend plays.
pub const LEVER: &str = "MERCS_INPUT_SCRIPT";

#[cfg_attr(not(test), allow(dead_code))]
impl ScriptedDevices {
    /// The script `MERCS_INPUT_SCRIPT` names, opened now; `None` when the
    /// lever is unset, an error when the file is missing or malformed.
    pub fn from_env() -> Option<Result<Self, String>> {
        let path = std::env::var_os(LEVER).filter(|v| !v.is_empty())?;
        Some(
            std::fs::read_to_string(&path)
                .map_err(|e| format!("{LEVER}={}: {e}", path.to_string_lossy()))
                .and_then(|text| Script::parse(&text))
                .map(Self::new),
        )
    }

    pub fn new(script: Script) -> Self {
        Self {
            script,
            start: std::time::Instant::now(),
        }
    }

    /// Seconds since the script was opened.
    pub fn elapsed(&self) -> f64 {
        self.start.elapsed().as_secs_f64()
    }

    /// The devices connected now.
    pub fn snapshot(&self) -> Vec<DeviceSnapshot> {
        self.script.at(self.elapsed())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HOSAS: &str = r#"
# two identical sticks: one name, one vendor and product, two identities
device left identity=hosas-left kind=stick axes=3 buttons=4 hats=1 vendor=231d product=0200 name="VKB-Sim Gladiator"
device right identity=hosas-right kind=stick axes=3 buttons=4 hats=1 vendor=231d product=0200 vjoy=2 name="VKB-Sim Gladiator"
0 plug left
0 plug right
0.5 axis left 1 -0.75   # the walking stick's Y
0.5 button right 0 1
1.0 hat right 0 nw
2.0 unplug right
3.0 plug right
3.5 button right 0 0
"#;

    #[test]
    fn two_identical_devices_are_two_identities() {
        let script = Script::parse(HOSAS).unwrap();
        let now = script.at(0.75);
        assert_eq!(now.len(), 2);
        assert_eq!(now[0].name, now[1].name);
        assert_eq!(now[0].vendor, now[1].vendor);
        assert_ne!(now[0].identity, now[1].identity);
        assert_eq!(now[0].axes, vec![0.0, -0.75, 0.0]);
        assert!(now[1].buttons[0] && !now[0].buttons[0]);
        assert_eq!(script.devices[1].extra, vec![("vjoy".into(), "2".into())]);
    }

    #[test]
    fn a_replug_keeps_identity_and_controls() {
        let script = Script::parse(HOSAS).unwrap();
        assert_eq!(script.at(1.5)[1].hats, vec![Hat::NorthWest]);
        let unplugged = script.at(2.5);
        assert_eq!(unplugged.len(), 1);
        assert_eq!(unplugged[0].identity, "hosas-left");
        let back = script.at(3.0);
        assert_eq!(back[1].identity, "hosas-right");
        assert!(
            back[1].buttons[0],
            "a held button is still held after a replug"
        );
        assert!(!script.at(4.0)[1].buttons[0]);
        assert_eq!(script.duration(), 3.5);
    }

    #[test]
    fn the_text_reads_back_the_same() {
        let script = Script::parse(HOSAS).unwrap();
        let again = Script::parse(&script.to_text()).unwrap();
        assert_eq!(script, again);
    }

    #[test]
    fn a_bad_line_names_itself() {
        let bad = "device a axes=2 name=\"A\"\n0 axis a 2 0.5\n";
        let error = Script::parse(bad).unwrap_err();
        assert!(error.starts_with("line 2:"), "{error}");
        assert!(Script::parse("0 plug nobody\n").is_err());
        assert!(Script::parse("device a hats=1 name=\"A\"\n0 hat a 0 up\n").is_err());
    }

    #[test]
    fn the_backend_plays_against_its_clock() {
        let backend = ScriptedDevices::new(Script::parse(HOSAS).unwrap());
        // Opened just now: both sticks plugged, nothing moved yet.
        let now = backend.snapshot();
        assert!(backend.elapsed() < 0.5);
        assert_eq!(now.len(), 2);
        assert_eq!(now[0].axes, vec![0.0; 3]);
    }

    #[test]
    fn noise_moves_an_axis_but_plays_the_same_twice() {
        let text = "device a axes=1 noise=0.02 name=\"A\"\n0 plug a\n0 axis a 0 0.5\n";
        let script = Script::parse(text).unwrap();
        let samples: Vec<f32> = (0..50)
            .map(|i| script.at(i as f64 * 0.01)[0].axes[0])
            .collect();
        assert!(samples.iter().all(|v| (v - 0.5).abs() <= 0.02));
        assert!(
            samples.iter().any(|v| (v - 0.5).abs() > 0.001),
            "{samples:?}"
        );
        let again: Vec<f32> = (0..50)
            .map(|i| script.at(i as f64 * 0.01)[0].axes[0])
            .collect();
        assert_eq!(samples, again);
    }
}
