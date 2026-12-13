//! **The flight devices connected now** (ADR 0110), behind the device
//! snapshot: the joystick library's readings ([`super::sdl`], under the
//! client's `sdl3` feature, on by default) made into [`DeviceSnapshot`]s
//! with a stable identity, and **two identical sticks** told apart.
//!
//! - **The identity** ([`identity`]): on Windows SDL's path (the device
//!   interface path, which holds across a restart and a replug into the same
//!   port); elsewhere SDL's serial when the device has one, else on Linux
//!   the device's port from `/dev/input/by-path`; else the device's model
//!   (vendor, product, name and shape), which two identical devices share.
//! - **Twins** ([`Twins`]): where two connected devices would have one
//!   identity (macOS, or any platform where SDL gives no path), the shell's
//!   main menu asks the player to pull the trigger on the left stick
//!   ([`twin_question`]), and the answer names them `<identity>#left` and
//!   `#right` for the session (the owner's rule, 2026-11-07). Until then,
//!   or when the player skips, they are `#1` and `#2` in the order SDL
//!   found them. `MERCS_DEVICES_TWIN_PROMPT=force` takes every device's
//!   model for its identity, so this PC's vJoy 3 and 4 (one shape) are
//!   twins and the question can be seen on Windows; `=off` never asks.
//! - **The pad's devices are not these** (ADR 0034): the library leaves
//!   any device it calls a gamepad to `gilrs`, and the pad leaves to this
//!   any device this reads ([`reads`]).
//!
//! `MERCS_JOYSTICKS=off` leaves the flight devices unread. A test never
//! opens the library: the machine running it may have devices plugged in.
//! One handle per process, on the main thread (the library's helper window
//! is that thread's), kept across the shell and the flight.
//!
//! **A test's arrival** ([`Arrival`], `MERCS_DEVICES_ARRIVE=<text>@<seconds>`,
//! round fifteen): a connected device whose identity holds `<text>` is left
//! out of every reading until `<seconds>` after the devices were opened,
//! and then arrives as a device plugged in would, so the first-connect
//! prompt over the mission menu can be run on devices that are always
//! connected (this PC's vJoy) without unplugging one, which needs an
//! administrator. Off unless set; a player never sets it.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::time::Instant;

use super::DeviceSnapshot;

/// `off` leaves the flight devices unread.
pub const LEVER: &str = "MERCS_JOYSTICKS";
/// `force` takes every device's model for its identity (twins seen on
/// Windows); `off` never asks which twin is which.
pub const TWIN_LEVER: &str = "MERCS_DEVICES_TWIN_PROMPT";
/// `<identity text>@<seconds>`: a test's arrival ([`Arrival`]).
pub const ARRIVE_LEVER: &str = "MERCS_DEVICES_ARRIVE";

/// **A test's arrival** (`MERCS_DEVICES_ARRIVE`): the connected devices
/// whose identity holds `text` are hidden until `at` seconds after the
/// devices were opened.
#[derive(Debug, Clone, PartialEq)]
pub struct Arrival {
    pub text: String,
    pub at: f64,
    /// Whether the arrival has been said in the log.
    said: bool,
}

impl Arrival {
    /// `<text>@<seconds>` (split at the last `@`; the text non-empty, the
    /// seconds not negative).
    pub fn parse(value: &str) -> Result<Self, String> {
        let (text, at) = value
            .trim()
            .rsplit_once('@')
            .ok_or_else(|| format!("{value:?} is not <identity text>@<seconds>"))?;
        let at: f64 = at
            .trim()
            .parse()
            .map_err(|_| format!("{value:?}: no seconds after the @"))?;
        if text.is_empty() || !at.is_finite() || at < 0.0 {
            return Err(format!(
                "{value:?}: the text is empty or the seconds negative"
            ));
        }
        Ok(Self {
            text: text.to_owned(),
            at,
            said: false,
        })
    }

    fn from_env() -> Option<Self> {
        let value = std::env::var(ARRIVE_LEVER)
            .ok()
            .filter(|v| !v.trim().is_empty())?;
        match Self::parse(&value) {
            Ok(arrival) => Some(arrival),
            Err(why) => {
                eprintln!("devices: {ARRIVE_LEVER}: {why}; no device hidden");
                None
            }
        }
    }

    /// Whether the device of `identity` is hidden `seconds` after the
    /// devices were opened.
    #[must_use]
    pub fn hides(&self, identity: &str, seconds: f64) -> bool {
        seconds < self.at && identity.contains(&self.text)
    }

    /// The readings (and their identities) seen `seconds` in: the hidden
    /// ones left out; the arrival said once, when it comes.
    fn filter(
        &mut self,
        readings: Vec<Reading>,
        base: Vec<String>,
        seconds: f64,
        say: &mut dyn FnMut(String),
    ) -> (Vec<Reading>, Vec<String>) {
        if seconds >= self.at && !self.said {
            self.said = true;
            say(format!(
                "devices: {ARRIVE_LEVER}: the device(s) whose identity holds {:?} arrive now, {seconds:.1} s in",
                self.text
            ));
        }
        readings
            .into_iter()
            .zip(base)
            .filter(|(_, identity)| !self.hides(identity, seconds))
            .unzip()
    }
}

/// **One device as the library reads it**, before it has an identity.
#[derive(Debug, Clone, PartialEq)]
pub struct Reading {
    /// The library's own number for this connection (a session counter).
    pub instance: u32,
    pub path: Option<String>,
    pub serial: Option<String>,
    /// Its name, vendor, product, shape and values; `identity` empty.
    pub snapshot: DeviceSnapshot,
}

/// How identities are made: the lever's choice.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TwinRule {
    /// Ask when two devices share an identity.
    #[default]
    Ask,
    /// Every device by its model, so identical devices are twins.
    Force,
    /// Never ask: twins are numbered in the order they were found.
    Off,
}

impl TwinRule {
    fn from_env() -> Self {
        match std::env::var(TWIN_LEVER).as_deref().map(str::trim) {
            Ok("force") => Self::Force,
            Ok("off") => Self::Off,
            _ => Self::Ask,
        }
    }
}

/// A device's model: what two identical devices share.
#[must_use]
pub fn model(snapshot: &DeviceSnapshot) -> String {
    let hex = |v: Option<u16>| v.map_or_else(|| "-".to_owned(), |v| format!("{v:04x}"));
    format!(
        "model:{}:{}:{}:{}/{}/{}",
        hex(snapshot.vendor),
        hex(snapshot.product),
        snapshot.name.replace(char::is_whitespace, "_"),
        snapshot.axes.len(),
        snapshot.buttons.len(),
        snapshot.hats.len()
    )
}

/// **A device's identity**, before twins are told apart: see the module's
/// head. `port` is the Linux port found for its path, if any.
#[must_use]
pub fn identity(reading: &Reading, port: Option<&str>, rule: TwinRule) -> String {
    if rule == TwinRule::Force {
        return model(&reading.snapshot);
    }
    let unstable_path = reading
        .path
        .as_deref()
        .is_some_and(|p| p.starts_with("/dev/input/event"));
    match (&reading.path, &reading.serial, port) {
        (Some(path), _, _) if !unstable_path => format!("path:{path}"),
        (_, Some(serial), _) => format!(
            "serial:{}:{}",
            model(&reading.snapshot).trim_start_matches("model:"),
            serial.replace(char::is_whitespace, "_")
        ),
        (_, None, Some(port)) => format!("port:{port}"),
        _ => model(&reading.snapshot),
    }
}

/// **The port a Linux device is plugged into**: the name of the link in
/// `/dev/input/by-path` that leads to its `/dev/input/eventN`, which holds
/// across a restart and a replug into the same port.
#[cfg(target_os = "linux")]
fn port(path: Option<&str>) -> Option<String> {
    let path = std::fs::canonicalize(path?).ok()?;
    std::fs::read_dir("/dev/input/by-path")
        .ok()?
        .flatten()
        .find(|entry| std::fs::canonicalize(entry.path()).is_ok_and(|to| to == path))
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
}

#[cfg(not(target_os = "linux"))]
fn port(_path: Option<&str>) -> Option<String> {
    None
}

/// **The question the main menu asks**: which of two (or more) identical
/// devices is the left one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TwinQuestion {
    pub name: String,
    pub count: usize,
}

/// **Identical devices told apart**, for the session. Each family of
/// devices sharing an identity keeps its answer as sides (left, right, then
/// third...), by the library's instance numbers; a side left by an unplugged
/// device is taken by the next one of the family to arrive while it is the
/// only side free.
#[derive(Debug, Default)]
pub struct Twins {
    /// Identity to its sides, `None` where that side's device is gone.
    answers: BTreeMap<String, Vec<Option<u32>>>,
    /// The family being asked about, and its buttons a frame ago.
    asking: Option<String>,
    buttons_before: BTreeMap<u32, Vec<bool>>,
    /// The player chose not to answer for these: numbered as found.
    skipped: Vec<String>,
}

impl Twins {
    /// Give every reading its identity (`base[i]`), telling twins apart;
    /// lines to log go to `say`.
    pub fn name(
        &mut self,
        readings: &[Reading],
        base: &[String],
        rule: TwinRule,
        say: &mut dyn FnMut(String),
    ) -> Vec<DeviceSnapshot> {
        let mut families: BTreeMap<&str, Vec<usize>> = BTreeMap::new();
        for (i, b) in base.iter().enumerate() {
            families.entry(b.as_str()).or_default().push(i);
        }
        let mut out: Vec<DeviceSnapshot> = readings
            .iter()
            .zip(base)
            .map(|(r, b)| DeviceSnapshot {
                identity: b.clone(),
                ..r.snapshot.clone()
            })
            .collect();
        let mut still_asking = false;
        for (family, members) in &families {
            if members.len() < 2 && !self.answers.contains_key(*family) {
                continue;
            }
            let instances: Vec<u32> = members.iter().map(|&i| readings[i].instance).collect();
            let mut sides = self.sides(family, &instances);
            let numbered = rule == TwinRule::Off || self.skipped.iter().any(|s| s == family);
            if sides.is_none() && !numbered {
                if self.asking.is_none() {
                    say(format!(
                        "devices: {} identical devices ({:?}) share {family}; asking which is the \
                         left",
                        members.len(),
                        readings[members[0]].snapshot.name
                    ));
                    self.asking = Some((*family).to_owned());
                }
                if self.asking.as_deref() == Some(*family) {
                    if let Some(left) = self.pressed(readings, members) {
                        let mut answer = vec![Some(left)];
                        answer.extend(instances.iter().filter(|&&i| i != left).map(|&i| Some(i)));
                        say(format!(
                            "devices: SDL instance {left} is the left of {family} (its button \
                             pressed first)"
                        ));
                        self.answers.insert((*family).to_owned(), answer.clone());
                        self.asking = None;
                        sides = Some(answer);
                    } else {
                        still_asking = true;
                    }
                }
            }
            let Some(sides) = sides else {
                // Not told apart: numbered in the order they were found.
                for (n, &i) in members.iter().enumerate() {
                    out[i].identity = format!("{family}#{}", n + 1);
                }
                continue;
            };
            for (n, side) in sides.iter().enumerate() {
                let Some(instance) = side else { continue };
                if let Some(&i) = members.iter().find(|&&i| readings[i].instance == *instance) {
                    out[i].identity = format!("{family}#{}", side_name(n));
                }
            }
        }
        if !still_asking && self.asking.take().is_some() {
            say("devices: the identical devices asked about are no longer both here".to_owned());
        }
        self.buttons_before = readings
            .iter()
            .map(|r| (r.instance, r.snapshot.buttons.clone()))
            .collect();
        for (family, sides) in &mut self.answers {
            if !families.contains_key(family.as_str()) {
                sides.iter_mut().for_each(|s| *s = None);
            }
        }
        out
    }

    /// The family's answer for these instances, its gone sides cleared and
    /// a lone free side given to a lone newcomer; `None` when it must ask.
    fn sides(&mut self, family: &str, instances: &[u32]) -> Option<Vec<Option<u32>>> {
        let sides = self.answers.get_mut(family)?;
        for side in sides.iter_mut() {
            if side.is_some_and(|s| !instances.contains(&s)) {
                *side = None;
            }
        }
        let newcomers: Vec<u32> = instances
            .iter()
            .copied()
            .filter(|i| !sides.contains(&Some(*i)))
            .collect();
        let free = sides.iter().filter(|s| s.is_none()).count();
        match (newcomers.as_slice(), free) {
            ([], _) => Some(sides.clone()),
            ([one], 1) => {
                *sides.iter_mut().find(|s| s.is_none())? = Some(*one);
                Some(sides.clone())
            }
            _ => {
                self.answers.remove(family);
                None
            }
        }
    }

    /// The first of `members` with a button gone down since the last frame.
    fn pressed(&self, readings: &[Reading], members: &[usize]) -> Option<u32> {
        members.iter().map(|&i| &readings[i]).find_map(|r| {
            let before = self.buttons_before.get(&r.instance)?;
            r.snapshot
                .buttons
                .iter()
                .zip(before)
                .any(|(now, was)| *now && !*was)
                .then_some(r.instance)
        })
    }

    /// The question to show, if one is being asked.
    #[must_use]
    pub fn question(&self, snapshots: &[DeviceSnapshot]) -> Option<TwinQuestion> {
        let family = self.asking.as_deref()?;
        let members: Vec<&DeviceSnapshot> = snapshots
            .iter()
            .filter(|s| {
                s.identity
                    .rsplit_once('#')
                    .is_some_and(|(f, _)| f == family)
            })
            .collect();
        Some(TwinQuestion {
            name: members.first()?.name.clone(),
            count: members.len(),
        })
    }

    /// The player chose not to answer: the family is numbered as found.
    pub fn skip(&mut self) {
        if let Some(family) = self.asking.take() {
            self.skipped.push(family);
        }
    }
}

fn side_name(n: usize) -> String {
    match n {
        0 => "left".to_owned(),
        1 => "right".to_owned(),
        n => (n + 1).to_string(),
    }
}

/// What reads the devices: the library, or nothing.
trait Backend {
    fn poll(&mut self, say: &mut dyn FnMut(String)) -> Vec<Reading>;
    fn reads(&self, vendor: Option<u16>, product: Option<u16>, name: &str) -> bool;
}

#[cfg(feature = "sdl3")]
impl Backend for super::sdl::Sdl {
    fn poll(&mut self, say: &mut dyn FnMut(String)) -> Vec<Reading> {
        super::sdl::Sdl::poll(self, say)
    }

    fn reads(&self, vendor: Option<u16>, product: Option<u16>, name: &str) -> bool {
        super::sdl::Sdl::reads(self, vendor, product, name)
    }
}

/// The open devices, their twins, and what was last read.
struct Live {
    backend: Option<Box<dyn Backend>>,
    rule: TwinRule,
    twins: Twins,
    ports: BTreeMap<u32, Option<String>>,
    snapshots: Vec<DeviceSnapshot>,
    /// A test's arrival, and when the devices were opened.
    arrival: Option<Arrival>,
    opened: Instant,
}

impl Live {
    fn open() -> Self {
        let off = cfg!(test) || std::env::var(LEVER).is_ok_and(|v| v.trim() == "off");
        let backend = if off { None } else { open_backend() };
        let rule = TwinRule::from_env();
        if backend.is_some() && rule != TwinRule::Ask {
            println!("devices: {TWIN_LEVER}={rule:?}");
        }
        let arrival = backend.as_ref().and_then(|_| Arrival::from_env());
        if let Some(arrival) = &arrival {
            println!(
                "devices: {ARRIVE_LEVER}: a device whose identity holds {:?} is hidden until {:.1} s in (a test's arrival)",
                arrival.text, arrival.at
            );
        }
        let mut live = Self {
            backend,
            rule,
            twins: Twins::default(),
            ports: BTreeMap::new(),
            snapshots: Vec::new(),
            arrival,
            opened: Instant::now(),
        };
        // Read once at once, so the pad knows from its first look which
        // devices are these.
        live.poll();
        live
    }

    fn poll(&mut self) {
        let Some(backend) = self.backend.as_mut() else {
            return;
        };
        let mut lines = Vec::new();
        let readings = backend.poll(&mut |line| lines.push(line));
        self.ports
            .retain(|instance, _| readings.iter().any(|r| r.instance == *instance));
        let base: Vec<String> = readings
            .iter()
            .map(|r| {
                let port = self
                    .ports
                    .entry(r.instance)
                    .or_insert_with(|| port(r.path.as_deref()));
                identity(r, port.as_deref(), self.rule)
            })
            .collect();
        let (readings, base) = match self.arrival.as_mut() {
            Some(arrival) => arrival.filter(
                readings,
                base,
                self.opened.elapsed().as_secs_f64(),
                &mut |line| lines.push(line),
            ),
            None => (readings, base),
        };
        let before: Vec<String> = self.snapshots.iter().map(|s| s.identity.clone()).collect();
        self.snapshots = self
            .twins
            .name(&readings, &base, self.rule, &mut |line| lines.push(line));
        for snapshot in &self.snapshots {
            if !before.contains(&snapshot.identity) {
                lines.push(format!(
                    "devices: {:?} is {}",
                    snapshot.name, snapshot.identity
                ));
            }
        }
        for line in lines {
            println!("{line}");
        }
    }
}

#[cfg(feature = "sdl3")]
fn open_backend() -> Option<Box<dyn Backend>> {
    match super::sdl::Sdl::start() {
        Ok(sdl) => {
            println!(
                "devices: flight devices through {} (joystick subsystem)",
                super::sdl::Sdl::version()
            );
            Some(Box::new(sdl))
        }
        Err(why) => {
            eprintln!("devices: no flight devices: {why}");
            None
        }
    }
}

#[cfg(not(feature = "sdl3"))]
fn open_backend() -> Option<Box<dyn Backend>> {
    println!("devices: built without the `sdl3` feature; no flight devices");
    None
}

thread_local! {
    static LIVE: RefCell<Option<Live>> = const { RefCell::new(None) };
}

fn with<T>(f: impl FnOnce(&mut Live) -> T) -> T {
    LIVE.with(|live| f(live.borrow_mut().get_or_insert_with(Live::open)))
}

/// **Read the devices now** and hand back their snapshots. Each loop reads
/// once a frame (the shell's and the flight's).
pub fn poll() -> Vec<DeviceSnapshot> {
    with(|live| {
        live.poll();
        live.snapshots.clone()
    })
}

/// Whether a library reads real devices here at all.
#[must_use]
pub fn available() -> bool {
    with(|live| live.backend.is_some())
}

/// The question the main menu asks now, if any.
#[must_use]
pub fn twin_question() -> Option<TwinQuestion> {
    with(|live| live.twins.question(&live.snapshots))
}

/// The player skipped the question.
pub fn skip_twin_question() {
    with(|live| {
        live.twins.skip();
        println!("devices: the question of the identical devices skipped; numbered as found");
    });
}

/// **Whether the flight devices read this device**, so the pad leaves it
/// alone: by vendor and product when both are known, else by name.
#[must_use]
pub fn reads(vendor: Option<u16>, product: Option<u16>, name: &str) -> bool {
    with(|live| {
        live.backend
            .as_ref()
            .is_some_and(|b| b.reads(vendor, product, name))
    })
}

/// Close the devices and the library, while the process can still do so
/// cleanly (the pad's `ShutdownGuard`).
pub fn shut_down() {
    let live = LIVE.with(|live| live.borrow_mut().take());
    drop(live);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::devices::{DeviceKind, Hat};

    fn reading(instance: u32, path: Option<&str>, buttons: &[bool]) -> Reading {
        Reading {
            instance,
            path: path.map(str::to_owned),
            serial: None,
            snapshot: DeviceSnapshot {
                identity: String::new(),
                name: "Twin Stick".to_owned(),
                kind: DeviceKind::Unknown,
                vendor: Some(0x1234),
                product: Some(0xbead),
                axes: vec![0.0; 6],
                buttons: buttons.to_vec(),
                hats: vec![Hat::Centre; 2],
            },
        }
    }

    fn named(twins: &mut Twins, readings: &[Reading], rule: TwinRule) -> Vec<String> {
        let base: Vec<String> = readings.iter().map(|r| identity(r, None, rule)).collect();
        twins
            .name(readings, &base, rule, &mut |_| {})
            .into_iter()
            .map(|s| s.identity)
            .collect()
    }

    #[test]
    fn an_identity_is_the_path_then_the_serial_then_the_port_then_the_model() {
        let mut r = reading(1, Some(r"\\?\HID#COL03"), &[]);
        assert_eq!(identity(&r, None, TwinRule::Ask), r"path:\\?\HID#COL03");
        assert_eq!(
            identity(&r, None, TwinRule::Force),
            "model:1234:bead:Twin_Stick:6/0/2"
        );
        // Linux's event node is no identity; the serial, then the port, are.
        r.path = Some("/dev/input/event7".to_owned());
        assert_eq!(
            identity(
                &r,
                Some("pci-0000:00:14.0-usb-0:2:1.0-event-joystick"),
                TwinRule::Ask
            ),
            "port:pci-0000:00:14.0-usb-0:2:1.0-event-joystick"
        );
        r.serial = Some("A1 B2".to_owned());
        assert_eq!(
            identity(&r, Some("ignored"), TwinRule::Ask),
            "serial:1234:bead:Twin_Stick:6/0/2:A1_B2"
        );
        r.serial = None;
        r.path = None;
        assert_eq!(
            identity(&r, None, TwinRule::Ask),
            "model:1234:bead:Twin_Stick:6/0/2"
        );
    }

    /// Audit step: 2 tests folded into one; each block is one of them, named in its
    /// assertion messages.
    #[test]
    fn twins_with_paths_or_forced_are_named_by_identity() {
        // devices_with_their_own_paths_are_not_twins
        {
            let mut twins = Twins::default();
            let readings = [
                reading(1, Some("a"), &[false]),
                reading(2, Some("b"), &[false]),
            ];
            assert_eq!(
                named(&mut twins, &readings, TwinRule::Ask),
                ["path:a", "path:b"],
                "devices_with_their_own_paths_are_not_twins"
            );
            assert!(
                twins.asking.is_none(),
                "devices_with_their_own_paths_are_not_twins"
            );
        }
        // forced_twins_share_their_model_only_with_their_own_shape
        {
            let mut stick = reading(1, Some("a"), &[false]);
            stick.snapshot.hats = vec![Hat::Centre];
            let pair = [
                reading(2, Some("b"), &[false]),
                reading(3, Some("c"), &[false]),
            ];
            let readings = [stick, pair[0].clone(), pair[1].clone()];
            let mut twins = Twins::default();
            let names = named(&mut twins, &readings, TwinRule::Force);
            assert_eq!(
                names[0], "model:1234:bead:Twin_Stick:6/1/1",
                "forced_twins_share_their_model_only_with_their_own_shape"
            );
            assert_eq!(
                names[1], "model:1234:bead:Twin_Stick:6/1/2#1",
                "forced_twins_share_their_model_only_with_their_own_shape"
            );
            assert!(
                twins.asking.is_some(),
                "forced_twins_share_their_model_only_with_their_own_shape"
            );
        }
    }

    /// Audit step: 2 tests folded into one; each block is one of them, named in its
    /// assertion messages.
    #[test]
    fn twins_are_asked_about_unless_skipped_or_off() {
        // twins_are_asked_about_and_the_first_trigger_is_the_left
        {
            let model = "model:1234:bead:Twin_Stick:6/1/2";
            let mut twins = Twins::default();
            let idle = [reading(5, None, &[false]), reading(6, None, &[false])];
            assert_eq!(
                named(&mut twins, &idle, TwinRule::Ask),
                [format!("{model}#1"), format!("{model}#2")],
                "twins_are_asked_about_and_the_first_trigger_is_the_left"
            );
            let snapshots = twins.name(
                &idle,
                &[model.to_owned(), model.to_owned()],
                TwinRule::Ask,
                &mut |_| {},
            );
            assert_eq!(
                twins.question(&snapshots),
                Some(TwinQuestion {
                    name: "Twin Stick".to_owned(),
                    count: 2
                }),
                "twins_are_asked_about_and_the_first_trigger_is_the_left"
            );
            // The second found pulls its trigger: it is the left.
            let pulled = [reading(5, None, &[false]), reading(6, None, &[true])];
            assert_eq!(
                named(&mut twins, &pulled, TwinRule::Ask),
                [format!("{model}#right"), format!("{model}#left")],
                "twins_are_asked_about_and_the_first_trigger_is_the_left"
            );
            assert!(
                twins.asking.is_none(),
                "twins_are_asked_about_and_the_first_trigger_is_the_left"
            );
            // And it stays so, the trigger let go.
            assert_eq!(
                named(&mut twins, &idle, TwinRule::Ask),
                [format!("{model}#right"), format!("{model}#left")],
                "twins_are_asked_about_and_the_first_trigger_is_the_left"
            );
        }
        // skipped_or_off_twins_are_numbered_as_found
        {
            let model = "model:1234:bead:Twin_Stick:6/1/2";
            let idle = [reading(5, None, &[false]), reading(6, None, &[false])];
            let mut twins = Twins::default();
            assert_eq!(
                named(&mut twins, &idle, TwinRule::Off),
                [format!("{model}#1"), format!("{model}#2")],
                "skipped_or_off_twins_are_numbered_as_found"
            );
            assert!(
                twins.asking.is_none(),
                "skipped_or_off_twins_are_numbered_as_found"
            );
            let mut twins = Twins::default();
            named(&mut twins, &idle, TwinRule::Ask);
            twins.skip();
            assert_eq!(
                named(&mut twins, &idle, TwinRule::Ask),
                [format!("{model}#1"), format!("{model}#2")],
                "skipped_or_off_twins_are_numbered_as_found"
            );
            assert!(
                twins.asking.is_none(),
                "skipped_or_off_twins_are_numbered_as_found"
            );
        }
    }

    #[test]
    fn a_held_button_is_no_answer() {
        let mut twins = Twins::default();
        let held = [reading(5, None, &[true]), reading(6, None, &[false])];
        named(&mut twins, &held, TwinRule::Ask);
        named(&mut twins, &held, TwinRule::Ask);
        assert!(twins.asking.is_some());
    }

    /// Audit step: 2 tests folded into one; each block is one of them, named in its
    /// assertion messages.
    #[test]
    fn a_replugged_twin_takes_its_side_and_both_are_asked_again() {
        // a_replugged_twin_takes_the_side_it_left
        {
            let model = "model:1234:bead:Twin_Stick:6/1/2";
            let mut twins = Twins::default();
            named(
                &mut twins,
                &[reading(5, None, &[false]), reading(6, None, &[false])],
                TwinRule::Ask,
            );
            named(
                &mut twins,
                &[reading(5, None, &[true]), reading(6, None, &[false])],
                TwinRule::Ask,
            );
            // The left one is unplugged, and comes back as a new instance.
            assert_eq!(
                named(&mut twins, &[reading(6, None, &[false])], TwinRule::Ask),
                [format!("{model}#right")],
                "a_replugged_twin_takes_the_side_it_left"
            );
            assert_eq!(
                named(
                    &mut twins,
                    &[reading(6, None, &[false]), reading(9, None, &[false])],
                    TwinRule::Ask
                ),
                [format!("{model}#right"), format!("{model}#left")],
                "a_replugged_twin_takes_the_side_it_left"
            );
            assert!(
                twins.asking.is_none(),
                "a_replugged_twin_takes_the_side_it_left"
            );
        }
        // both_twins_replugged_are_asked_about_again
        {
            let mut twins = Twins::default();
            named(
                &mut twins,
                &[reading(5, None, &[false]), reading(6, None, &[false])],
                TwinRule::Ask,
            );
            named(
                &mut twins,
                &[reading(5, None, &[true]), reading(6, None, &[false])],
                TwinRule::Ask,
            );
            named(&mut twins, &[], TwinRule::Ask);
            named(
                &mut twins,
                &[reading(8, None, &[false]), reading(9, None, &[false])],
                TwinRule::Ask,
            );
            assert!(
                twins.asking.is_some(),
                "both_twins_replugged_are_asked_about_again"
            );
        }
    }

    /// **A twin's bindings by its side** (phase 4), where SDL gives no path:
    /// the bindings kept for `#left` and `#right` fly once the question is
    /// answered (numbered twins fly neither side's), and a twin replugged
    /// takes its side and its bindings again.
    #[test]
    fn a_twins_bindings_hold_by_its_side_across_a_replug() {
        use crate::devices::bindings::{Binder, Bindings};
        let model = "model:1234:bead:Twin_Stick:6/1/2";
        let bindings = Bindings::parse(&format!(
            r#"{{ "version": 1, "bindings": [
                {{ "device": "{model}#left", "control": "axis 0", "action": "legs_turn", "dead_zone": 0 }},
                {{ "device": "{model}#right", "control": "axis 0", "action": "torso_pan", "dead_zone": 0 }} ] }}"#
        ))
        .unwrap();
        let mut binder = Binder::new(bindings);
        let mut twins = Twins::default();
        let stick = |instance: u32, x: f32, trigger: bool| {
            let mut r = reading(instance, None, &[trigger]);
            r.snapshot.axes[0] = x;
            r
        };
        let mut fly = |readings: &[Reading]| {
            let base: Vec<String> = readings
                .iter()
                .map(|r| identity(r, None, TwinRule::Ask))
                .collect();
            let snapshots = twins.name(readings, &base, TwinRule::Ask, &mut |_| {});
            let ids: Vec<String> = snapshots.iter().map(|s| s.identity.clone()).collect();
            (ids, binder.frame(&snapshots))
        };
        fly(&[stick(5, 0.0, false), stick(6, 0.0, false)]);
        let (ids, frame) = fly(&[stick(5, 0.6, false), stick(6, 0.4, false)]);
        assert_eq!(ids, [format!("{model}#1"), format!("{model}#2")]);
        assert!(frame.idle(), "numbered, neither side's bindings: {frame:?}");
        // Instance 6's trigger first: it is the left.
        fly(&[stick(5, 0.0, false), stick(6, 0.0, true)]);
        let (ids, frame) = fly(&[stick(5, 0.5, false), stick(6, 0.6, true)]);
        assert_eq!(ids, [format!("{model}#right"), format!("{model}#left")]);
        assert!((frame.turn + 0.6).abs() < 1e-4, "the left walks");
        assert!(
            (frame.pan_rate + 0.5 * crate::pad_bindings::AIM_PAN_DEGREES_PER_SECOND).abs() < 1e-3
        );
        // The right unplugged: the left flies on alone.
        let (_, frame) = fly(&[stick(6, 0.6, false)]);
        assert!(frame.pan_rate == 0.0 && (frame.turn + 0.6).abs() < 1e-4);
        // Back as a new instance: the free side, the right's bindings.
        let (ids, frame) = fly(&[stick(6, 0.0, false), stick(9, -0.3, false)]);
        assert_eq!(ids, [format!("{model}#left"), format!("{model}#right")]);
        assert!(frame.turn == 0.0);
        assert!(
            (frame.pan_rate - 0.3 * crate::pad_bindings::AIM_PAN_DEGREES_PER_SECOND).abs() < 1e-3
        );
    }

    #[test]
    fn a_tests_arrival_hides_its_device_until_its_time() {
        let arrival = Arrival::parse("COL01@40").unwrap();
        assert_eq!((arrival.text.as_str(), arrival.at), ("COL01", 40.0));
        // Split at the last @, so the text may hold one.
        assert_eq!(Arrival::parse(" a@b@3.5 ").unwrap().text, "a@b");
        for bad in ["COL01", "@3", "COL01@", "COL01@-1", "COL01@soon"] {
            assert!(Arrival::parse(bad).is_err(), "{bad}");
        }
        let mut arrival = arrival;
        let readings = vec![
            reading(1, Some(r"\\?\HID#HIDCLASS&COL01#1&0"), &[false]),
            reading(2, Some(r"\\?\HID#HIDCLASS&COL02#1&1"), &[false]),
        ];
        let base: Vec<String> = readings
            .iter()
            .map(|r| identity(r, None, TwinRule::Ask))
            .collect();
        let mut said = Vec::new();
        let (before, ids) =
            arrival.filter(readings.clone(), base.clone(), 39.9, &mut |l| said.push(l));
        assert_eq!(before.len(), 1);
        assert_eq!(before[0].instance, 2);
        assert!(ids[0].contains("COL02"));
        assert!(said.is_empty());
        for _ in 0..2 {
            let (after, _) =
                arrival.filter(readings.clone(), base.clone(), 40.0, &mut |l| said.push(l));
            assert_eq!(after.len(), 2);
        }
        // Said once, when it comes.
        assert_eq!(said.len(), 1, "{said:?}");
        assert!(said[0].contains("arrive now"), "{}", said[0]);
    }
}
