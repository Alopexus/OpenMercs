//! **The pilot's head off the keyboard** (ADR 0170): a flight device's hat,
//! which glances under Classic and pans the view under Enhanced, and the
//! head tracked by **OpenTrack** over its "UDP over network" output.
//!
//! All of it is presentation, as the glance and free look are (ADR 0044):
//! it turns and moves the cockpit view about the eye and nothing else. The
//! aim, the HUD, the targeting and the simulation never read it, and the
//! eye the simulation is told of (`SimInput::Viewer`, the trails' range
//! test, which draws from its random stream) is the eye before the head's
//! move (`Client::viewer_eye`).
//!
//! - **The hat's binding** ([`look_hat`]): the first connected device's
//!   first hat off centre, read from a [`DeviceSnapshot`], so it is the
//!   same for whichever joystick library fills the snapshots: the scripted
//!   backend (`MERCS_INPUT_SCRIPT`) where it is set, else the live devices
//!   SDL3 reads (ADR 0110, `crate::devices::live`; [`HatSource`]).
//! - **Classic** ([`Glances`]): the original's flightstick profile
//!   (`FLTSTCK.MAP`: hat to `glance_up`, `_down`, `_left`, `_right`), one
//!   glance at a time in the original's order, eased as the keypad's glances
//!   are (`0x10023C7D`; `docs/behavior/external-camera.md`, *Mode 0: the
//!   glance*).
//! - **Enhanced** ([`HatPan`]): held, the view pans that way at a steady
//!   rate, eight ways, up to a limit; released, it springs back ahead
//!   ([`PanTuning`], `MERCS_HAT_LOOK_RATE`, `_LIMITS`, `_RETURN`).
//!   `MERCS_HAT_LOOK=pan|glance` picks either under any preset.
//! - **OpenTrack** ([`OpenTrack`], [`Tracker`]): six little-endian `f64`s a
//!   packet (x, y, z in centimetres; yaw, pitch, roll in degrees) on
//!   `127.0.0.1:4242` by default, turning and moving the view, each axis the
//!   way the head moved by OpenTrack's own signs ([`parse_packet`]); a recentre
//!   key, and a timeout that eases back ahead when the packets stop. Off
//!   unless the Controls page or `MERCS_OPENTRACK` turns it on; under both
//!   presets. A headset's pose wins: under VR the tracked head is ahead.

use std::net::{SocketAddr, UdpSocket};

use crate::devices::script::Script;
use crate::devices::{DeviceSnapshot, Hat};

// ---------------------------------------------------------------------------
// The hat's binding.

/// **The hat that looks**: the first connected device's first hat that is
/// off centre, or centre. The binding layer's: a later Controls page may
/// name a device and a hat, and any library's snapshots read the same.
#[must_use]
pub fn look_hat(devices: &[DeviceSnapshot]) -> Hat {
    devices
        .iter()
        .find_map(|device| device.hats.iter().copied().find(|h| *h != Hat::Centre))
        .unwrap_or(Hat::Centre)
}

/// **Where the hat's devices come from**: the scripted backend's script
/// (`MERCS_INPUT_SCRIPT`), played against the flight's own frame clock
/// rather than the wall's, so a self-test's frames see the same hat on
/// every run; or, without one, **the live devices** (ADR 0110), read once
/// a frame. Either fills [`DeviceSnapshot`]s and [`look_hat`] reads them.
pub struct HatSource {
    /// `None`: the live devices.
    script: Option<Script>,
    played: f64,
    /// The live devices' last look, connected or not.
    live_seen: bool,
    /// The devices at the last look, for the bindings (ADR 0110) to read
    /// the same frame's snapshots.
    last: Vec<DeviceSnapshot>,
}

impl HatSource {
    /// The script `MERCS_INPUT_SCRIPT` names, or else the live devices
    /// where a library reads them; a script that does not read is said
    /// once and left out (and the live devices are not taken in its place).
    #[must_use]
    pub fn from_env() -> Option<Self> {
        let Some(path) = std::env::var_os(crate::devices::script::LEVER).filter(|v| !v.is_empty())
        else {
            return crate::devices::live::available().then(Self::live);
        };
        let read = std::fs::read_to_string(&path)
            .map_err(|e| e.to_string())
            .and_then(|text| Script::parse(&text));
        match read {
            Ok(script) => {
                println!(
                    "devices: {} plays {} device(s) for the hat's look",
                    path.to_string_lossy(),
                    script.devices.len()
                );
                Some(Self::new(script))
            }
            Err(error) => {
                eprintln!(
                    "devices: {}={} does not read ({error}); no scripted devices",
                    crate::devices::script::LEVER,
                    path.to_string_lossy()
                );
                None
            }
        }
    }

    #[must_use]
    pub fn new(script: Script) -> Self {
        Self {
            script: Some(script),
            played: 0.0,
            live_seen: false,
            last: Vec::new(),
        }
    }

    /// The live devices (ADR 0110).
    #[must_use]
    pub fn live() -> Self {
        Self {
            script: None,
            played: 0.0,
            live_seen: false,
            last: Vec::new(),
        }
    }

    /// Whether this plays a script (else it reads the live devices).
    #[must_use]
    pub fn scripted(&self) -> bool {
        self.script.is_some()
    }

    /// Whether a live device was connected at the last look.
    #[must_use]
    pub fn live_seen(&self) -> bool {
        self.live_seen
    }

    /// The looking hat after `seconds` more of the flight.
    pub fn advance(&mut self, seconds: f32) -> Hat {
        self.played += f64::from(seconds);
        self.last = match &self.script {
            Some(script) => script.at(self.played),
            None => {
                let devices = crate::devices::live::poll();
                self.live_seen = !devices.is_empty();
                devices
            }
        };
        look_hat(&self.last)
    }

    /// The devices as the last [`Self::advance`] read them.
    #[must_use]
    pub fn devices(&self) -> &[DeviceSnapshot] {
        &self.last
    }
}

/// **Which way a hat points**, as the view's two angles: yaw positive to
/// the pilot's left (as the glance), pitch positive up; each -1, 0 or 1.
#[must_use]
pub fn hat_axes(hat: Hat) -> [f32; 2] {
    match hat {
        Hat::Centre => [0.0, 0.0],
        Hat::North => [0.0, 1.0],
        Hat::NorthEast => [-1.0, 1.0],
        Hat::East => [-1.0, 0.0],
        Hat::SouthEast => [-1.0, -1.0],
        Hat::South => [0.0, -1.0],
        Hat::SouthWest => [1.0, -1.0],
        Hat::West => [1.0, 0.0],
        Hat::NorthWest => [1.0, 1.0],
    }
}

/// `MERCS_HAT_LOOK=pan|glance`: the hat's look under any preset.
pub const HAT_LOOK_LEVER: &str = "MERCS_HAT_LOOK";

/// What the hat does in the cockpit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HatMode {
    /// Classic's four snap glances, the original's flightstick profile.
    Glances,
    /// Enhanced's free look: held pans, released springs back.
    Pan,
}

impl HatMode {
    /// The flight's: [`HAT_LOOK_LEVER`] where it names one, else glances
    /// under Classic's look and the pan otherwise.
    #[must_use]
    pub fn of(classic: bool, lever: Option<&str>) -> Self {
        match lever.map(|v| v.trim().to_ascii_lowercase()).as_deref() {
            Some("pan" | "free" | "enhanced") => Self::Pan,
            Some("glance" | "glances" | "classic") => Self::Glances,
            _ if classic => Self::Glances,
            _ => Self::Pan,
        }
    }

    #[must_use]
    pub fn words(self) -> &'static str {
        match self {
            Self::Glances => "the original's four glances (Classic's flightstick profile)",
            Self::Pan => "free look, held to pan and springing back ahead (Enhanced)",
        }
    }
}

// ---------------------------------------------------------------------------
// Classic: the four glances.

/// **A glance up**, degrees: the original sets the pilot's tilt to -50 for
/// `glance_up` (`0x10023C7D`, its tilt negative up).
pub const GLANCE_UP_DEGREES: f32 = 50.0;
/// **A glance down**, degrees: the original's +40 for `glance_down`.
pub const GLANCE_DOWN_DEGREES: f32 = 40.0;

/// **The four glance actions a hat holds**, as `FLTSTCK.MAP` binds them; a
/// diagonal holds two.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Glances {
    pub left: bool,
    pub right: bool,
    pub up: bool,
    pub down: bool,
}

impl Glances {
    #[must_use]
    pub fn of_hat(hat: Hat) -> Self {
        let [yaw, pitch] = hat_axes(hat);
        Self {
            left: yaw > 0.0,
            right: yaw < 0.0,
            up: pitch > 0.0,
            down: pitch < 0.0,
        }
    }

    /// Each glance held by either.
    #[must_use]
    pub fn or(self, other: Self) -> Self {
        Self {
            left: self.left || other.left,
            right: self.right || other.right,
            up: self.up || other.up,
            down: self.down || other.down,
        }
    }

    /// **The one glance shown**, as the glance's two progresses (yaw `1`
    /// left, `-1` right; pitch `1` up, `-1` down): the original takes one at
    /// a time, in the order left, right, up, down (`0x10023C7D`), so a
    /// diagonal glances to its side.
    #[must_use]
    pub fn target(self) -> [f32; 2] {
        if self.left {
            [1.0, 0.0]
        } else if self.right {
            [-1.0, 0.0]
        } else if self.up {
            [0.0, 1.0]
        } else if self.down {
            [0.0, -1.0]
        } else {
            [0.0, 0.0]
        }
    }
}

/// **The glance's tilt** in degrees for its progress: up to
/// [`GLANCE_UP_DEGREES`], down to [`GLANCE_DOWN_DEGREES`].
#[must_use]
pub fn glance_pitch_degrees(progress: f32) -> f32 {
    let progress = progress.clamp(-1.0, 1.0);
    if progress >= 0.0 {
        progress * GLANCE_UP_DEGREES
    } else {
        progress * GLANCE_DOWN_DEGREES
    }
}

// ---------------------------------------------------------------------------
// Enhanced: the hat's pan.

/// `MERCS_HAT_LOOK_RATE=<degrees a second>`.
pub const RATE_LEVER: &str = "MERCS_HAT_LOOK_RATE";
/// `MERCS_HAT_LOOK_LIMITS=<side>,<up>,<down>`, degrees.
pub const LIMITS_LEVER: &str = "MERCS_HAT_LOOK_LIMITS";
/// `MERCS_HAT_LOOK_RETURN=<per second>`.
pub const RETURN_LEVER: &str = "MERCS_HAT_LOOK_RETURN";

/// **The hat's pan, tuned**: its rate, its limits and how fast it springs
/// back. Each a lever, for the owner to judge in flight.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PanTuning {
    /// Degrees a second the view turns while the hat is held, along the
    /// hat's direction (a diagonal's two angles share it).
    pub rate: f32,
    /// How far it turns: to either side, up and down, degrees.
    pub limits: [f32; 3],
    /// How fast it springs back on release: the share of the way left
    /// falls by `e` this many times a second.
    pub spring: f32,
}

impl Default for PanTuning {
    /// **90 degrees a second**, the keyboard's torso pan rate, so a full
    /// look to the side takes a second and a half and a short tap moves it
    /// a few degrees; **the mouse's free-look limits** (135 to the side, 60
    /// up, 50 down), the same head; **back at 8 a second**, about 95% of the
    /// way in 0.37 s: quicker than the original's glance ease (0.2 s time
    /// constant, 95% at 0.6 s), slower than the mouse's snap (12).
    fn default() -> Self {
        Self {
            rate: 90.0,
            limits: [135.0, 60.0, 50.0],
            spring: 8.0,
        }
    }
}

impl PanTuning {
    /// The levers over the defaults.
    #[must_use]
    pub fn from_env() -> Self {
        let read = |name: &str| std::env::var(name).ok();
        Self::read(
            read(RATE_LEVER).as_deref(),
            read(LIMITS_LEVER).as_deref(),
            read(RETURN_LEVER).as_deref(),
        )
    }

    /// The levers' words over the defaults; a word that does not read keeps
    /// its default.
    #[must_use]
    pub fn read(rate: Option<&str>, limits: Option<&str>, spring: Option<&str>) -> Self {
        let number = |v: &str| v.trim().parse::<f32>().ok().filter(|v| v.is_finite());
        let mut tuning = Self::default();
        if let Some(rate) = rate.and_then(number) {
            tuning.rate = rate.clamp(1.0, 720.0);
        }
        if let Some(limits) = limits {
            let parts: Vec<Option<f32>> = limits.split(',').map(number).collect();
            if let [Some(side), Some(up), Some(down)] = parts[..] {
                tuning.limits = [
                    side.clamp(0.0, 180.0),
                    up.clamp(0.0, 89.0),
                    down.clamp(0.0, 89.0),
                ];
            }
        }
        if let Some(spring) = spring.and_then(number) {
            tuning.spring = spring.clamp(0.1, 100.0);
        }
        tuning
    }
}

/// **The hat's pan**: the view's yaw (positive left) and pitch (positive
/// up), degrees.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct HatPan {
    pub angles: [f32; 2],
}

impl HatPan {
    /// One frame of `seconds` with `hat` held: held, the view turns along
    /// the hat at the tuning's rate (a diagonal at the same speed, split
    /// between its two angles) inside its limits; centred, it springs back
    /// ahead.
    pub fn step(&mut self, hat: Hat, seconds: f32, tuning: &PanTuning) {
        let [yaw, pitch] = hat_axes(hat);
        let seconds = seconds.max(0.0);
        if yaw == 0.0 && pitch == 0.0 {
            let keep = (-tuning.spring * seconds).exp();
            for angle in &mut self.angles {
                *angle *= keep;
                if angle.abs() < 0.05 {
                    *angle = 0.0;
                }
            }
            return;
        }
        let length = yaw.hypot(pitch);
        let turn = tuning.rate * seconds / length;
        let [side, up, down] = tuning.limits;
        self.angles[0] = (self.angles[0] + yaw * turn).clamp(-side, side);
        self.angles[1] = (self.angles[1] + pitch * turn).clamp(-down, up);
    }
}

// ---------------------------------------------------------------------------
// OpenTrack.

/// `MERCS_OPENTRACK=on|off|<address:port>`: over the Controls page's
/// setting; an address turns it on there (bind `127.0.0.1` on a PC whose
/// firewall must not be asked).
pub const OPENTRACK_LEVER: &str = "MERCS_OPENTRACK";
/// The loopback at OpenTrack's own default port for its "UDP over network"
/// output. OpenTrack's default address there is `192.168.0.2`
/// (`proto-udp/ftnoir_protocol_ftn.h`), so a player sets it to `127.0.0.1`
/// on that output's settings (ADR 0170, *Which setups work*).
pub const DEFAULT_ADDRESS: &str = "127.0.0.1:4242";
/// `MERCS_OPENTRACK_INVERT=yaw,pitch,roll,x,y,z` (any of them).
pub const INVERT_LEVER: &str = "MERCS_OPENTRACK_INVERT";
/// `MERCS_OPENTRACK_MOVE=<factor>` on the head's move; 0 turns only.
pub const MOVE_LEVER: &str = "MERCS_OPENTRACK_MOVE";
/// `MERCS_OPENTRACK_TIMEOUT=<seconds>`.
pub const TIMEOUT_LEVER: &str = "MERCS_OPENTRACK_TIMEOUT";

/// The bytes of one packet: six `f64`s. A sender may append more (some
/// add a frame number); those are left unread.
pub const PACKET_BYTES: usize = 48;

/// **The largest move a packet may hold**, centimetres, past which it is
/// garbage. OpenTrack's Mapping window offers a move's output range up to
/// 600 cm (`spline/axis-opts.hpp`, `o_t600`, at 30 cm in by default), and
/// its zero position adds to that, so a profile set that wide sends its
/// deep leans past 5 m (ADR 0170, *Which setups work*, 2026-11-08): those
/// are read and held to the reach, not refused.
pub const MOVE_BOUND: f64 = 1000.0;

/// **A head pose**: yaw (positive left, as the glance), pitch (positive
/// up) and roll (positive to the pilot's left, the head tipped onto the
/// left shoulder), degrees; and the head's move in centimetres, right, up
/// and back, in the cockpit's own axes.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Pose {
    pub yaw: f32,
    pub pitch: f32,
    pub roll: f32,
    pub shift: [f32; 3],
}

impl Pose {
    fn minus(self, other: Self) -> Self {
        Self {
            yaw: self.yaw - other.yaw,
            pitch: self.pitch - other.pitch,
            roll: self.roll - other.roll,
            shift: std::array::from_fn(|i| self.shift[i] - other.shift[i]),
        }
    }

    fn scaled(self, keep: f32) -> Self {
        Self {
            yaw: self.yaw * keep,
            pitch: self.pitch * keep,
            roll: self.roll * keep,
            shift: self.shift.map(|s| s * keep),
        }
    }

    /// Whether it is ahead and still, to within a hair.
    #[must_use]
    pub fn is_centre(self) -> bool {
        self.yaw.abs() < 0.01
            && self.pitch.abs() < 0.01
            && self.roll.abs() < 0.01
            && self.shift.iter().all(|s| s.abs() < 0.01)
    }

    /// **The pose in a player's words**, for a still's name and a log line:
    /// each axis half a degree or centimetre off centre, as
    /// `turned-right-30`, `chin-up-20`, `tipped-left-20`, `moved-back-10`,
    /// joined by `_`; `ahead` for none.
    #[must_use]
    pub fn words(self) -> String {
        let axes = [
            (-self.yaw, "turned-right", "turned-left"),
            (self.pitch, "chin-up", "chin-down"),
            (self.roll, "tipped-left", "tipped-right"),
            (self.shift[0], "moved-right", "moved-left"),
            (self.shift[1], "moved-up", "moved-down"),
            (self.shift[2], "moved-back", "moved-forward"),
        ];
        let said: Vec<String> = axes
            .iter()
            .filter(|(value, _, _)| value.abs() >= 0.5)
            .map(|&(value, positive, negative)| {
                let way = if value > 0.0 { positive } else { negative };
                format!("{way}-{:.0}", value.abs())
            })
            .collect();
        if said.is_empty() {
            "ahead".to_owned()
        } else {
            said.join("_")
        }
    }
}

/// **The self-test's head stills** (`MERCS_SELFTEST_HEAD_STILLS=1`, ADR
/// 0170): a sender's tour holds each axis at each extreme a while, and a
/// still is due once the tracked head has held one pose for
/// [`HeldPoses::HOLD_FRAMES`] frames and differs from the last still's. A
/// pose ahead is taken first (the control) and once the head is home again
/// after the packets stopped (the ease), not each time the tour passes
/// through the centre. None in the first [`HeldPoses::SETTLE_FRAMES`]: the
/// mission's opening fade is still darkening the frame then.
#[derive(Debug, Clone, Default)]
pub struct HeldPoses {
    last: Option<Pose>,
    held: u32,
    taken: Option<Pose>,
    count: u32,
    frames: u32,
}

impl HeldPoses {
    /// A third of a second at the self-test's 60 frames.
    pub const HOLD_FRAMES: u32 = 20;
    /// Three seconds at 60 frames, past the opening fade's two.
    pub const SETTLE_FRAMES: u32 = 180;

    /// One frame's shown pose, and whether the tracker had lost its
    /// packets. The still's name when one is due: `head-<n>-<words>`.
    pub fn frame(&mut self, pose: Pose, lost: bool) -> Option<String> {
        self.frames += 1;
        if self.last == Some(pose) {
            self.held += 1;
        } else {
            self.last = Some(pose);
            self.held = 1;
        }
        let centre_wanted = self.taken.is_none() || lost;
        if self.held < Self::HOLD_FRAMES
            || self.frames < Self::SETTLE_FRAMES
            || self.taken == Some(pose)
            || (pose.is_centre() && !centre_wanted)
        {
            return None;
        }
        self.taken = Some(pose);
        self.count += 1;
        let home = if pose.is_centre() && lost {
            "home-"
        } else {
            ""
        };
        Some(format!("head-{:02}-{home}{}", self.count, pose.words()))
    }
}

/// **One OpenTrack packet**: six little-endian `f64`s, x, y, z (cm), yaw,
/// pitch, roll (degrees), in OpenTrack's order, turned into the view's
/// [`Pose`]. `None` for a packet short of [`PACKET_BYTES`], or one holding a
/// value that is not a number or that no head reaches (an angle past 360
/// degrees, a move past [`MOVE_BOUND`] cm): garbage.
///
/// **OpenTrack's own axes** (read from its source, github.com/opentrack/opentrack
/// `master`, 2026-11-07; ADR 0170, *The axes' signs*): `proto-udp` writes
/// the pipeline's pose as it stands (`udp::pose`, the six doubles in
/// `api/plugin-api.hpp`'s order `TX, TY, TZ, Yaw, Pitch, Roll`), in
/// centimetres and degrees (`proto-flightgear` and `proto-simconnect` scale
/// the moves by `1e-2` to metres, `proto-ft` by 10 to millimetres; `proto-wine`
/// the angles by pi/180). Its signs, as its trackers fill them from their
/// devices' documented frames (`tracker-rift-140`, `tracker-steamvr`,
/// `tracker-tobii`) and as its game outputs undo them (`proto-mouse`,
/// `proto-fsuipc`, `proto-simconnect`, `proto-flightgear`):
///
/// - **yaw** positive with the head turned **right**; **pitch** positive
///   chin **up**; **roll** positive with the head tipped onto the **left**
///   shoulder;
/// - **x** positive moved **left**, **y** up, **z** back (away from the
///   screen).
///
/// The view's [`Pose`] turns left for a positive yaw (as the glance) and
/// moves right for a positive `shift[0]`, so those two are reversed here;
/// pitch, roll, y and z read as they come. `MERCS_OPENTRACK_INVERT` reverses
/// any axis after this, for a tracker set up the other way.
#[must_use]
pub fn parse_packet(bytes: &[u8]) -> Option<Pose> {
    if bytes.len() < PACKET_BYTES {
        return None;
    }
    let values: [f64; 6] = std::array::from_fn(|i| {
        bytes
            .get(i * 8..i * 8 + 8)
            .and_then(|b| <[u8; 8]>::try_from(b).ok())
            .map_or(f64::NAN, f64::from_le_bytes)
    });
    let [x, y, z, yaw, pitch, roll] = values;
    let sane = |v: f64, bound: f64| v.is_finite() && v.abs() <= bound;
    if ![x, y, z].iter().all(|v| sane(*v, MOVE_BOUND))
        || ![yaw, pitch, roll].iter().all(|v| sane(*v, 360.0))
    {
        return None;
    }
    #[allow(clippy::cast_possible_truncation)]
    let f = |v: f64| v as f32;
    Some(Pose {
        yaw: -f(yaw),
        pitch: f(pitch),
        roll: f(roll),
        shift: [-f(x), f(y), f(z)],
    })
}

/// **The tracked head, tuned**: which axes are reversed, how far it may
/// turn and move, how long without a packet before it eases back, and how
/// fast.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TrackTuning {
    /// Yaw, pitch, roll, x, y, z reversed.
    pub invert: [bool; 6],
    /// To either side, up, down and the roll's either way, degrees.
    pub limits: [f32; 4],
    /// How far the head may move each way, centimetres (archive units: the
    /// world is drawn at 100 to the metre).
    pub reach: f32,
    /// A factor on the head's move; 0 turns the view only.
    pub move_scale: f32,
    /// Seconds without a packet before the head eases back ahead.
    pub timeout: f32,
    /// How fast it eases back: the share left falls by `e` this many times a
    /// second.
    pub spring: f32,
}

impl Default for TrackTuning {
    /// None reversed (OpenTrack's own Output page reverses an axis); the
    /// free look's limits with 45 degrees of roll; 30 cm of reach, about
    /// what a seated pilot leans; the move at one to one; half a second
    /// without a packet (OpenTrack sends at 60 to 250 a second) before it
    /// eases back at 4 a second, about a second home, gently, since a lost
    /// tracker is not the player turning his head.
    fn default() -> Self {
        Self {
            invert: [false; 6],
            limits: [135.0, 60.0, 50.0, 45.0],
            reach: 30.0,
            move_scale: 1.0,
            timeout: 0.5,
            spring: 4.0,
        }
    }
}

impl TrackTuning {
    #[must_use]
    pub fn from_env() -> Self {
        let read = |name: &str| std::env::var(name).ok();
        Self::read(
            read(INVERT_LEVER).as_deref(),
            read(MOVE_LEVER).as_deref(),
            read(TIMEOUT_LEVER).as_deref(),
        )
    }

    #[must_use]
    pub fn read(invert: Option<&str>, move_scale: Option<&str>, timeout: Option<&str>) -> Self {
        let number = |v: &str| v.trim().parse::<f32>().ok().filter(|v| v.is_finite());
        let mut tuning = Self::default();
        for word in invert.unwrap_or("").split(',') {
            let axis = ["yaw", "pitch", "roll", "x", "y", "z"]
                .iter()
                .position(|name| word.trim().eq_ignore_ascii_case(name));
            if let Some(axis) = axis {
                tuning.invert[axis] = true;
            }
        }
        if let Some(scale) = move_scale.and_then(number) {
            tuning.move_scale = scale.clamp(0.0, 4.0);
        }
        if let Some(timeout) = timeout.and_then(number) {
            tuning.timeout = timeout.clamp(0.05, 10.0);
        }
        tuning
    }

    /// A pose from the centre turned into the view's: reversed, scaled and
    /// held inside the limits.
    fn shown(&self, pose: Pose) -> Pose {
        let sign = |i: usize, v: f32| if self.invert[i] { -v } else { v };
        let [side, up, down, roll] = self.limits;
        let reach = self.reach;
        Pose {
            yaw: sign(0, pose.yaw).clamp(-side, side),
            pitch: sign(1, pose.pitch).clamp(-down, up),
            roll: sign(2, pose.roll).clamp(-roll, roll),
            shift: std::array::from_fn(|i| {
                (sign(3 + i, pose.shift[i]) * self.move_scale).clamp(-reach, reach)
            }),
        }
    }
}

/// **The tracked head's state**, without a socket: the last pose received,
/// how long since, the centre the player set, and the pose shown.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Tracker {
    raw: Option<Pose>,
    since: f32,
    centre: Pose,
    shown: Pose,
    /// Whether the last frame was easing back for want of packets.
    lost: bool,
}

impl Tracker {
    /// A packet's pose arrived.
    pub fn feed(&mut self, pose: Pose) {
        self.raw = Some(pose);
        self.since = 0.0;
    }

    /// Whether the last frame was easing back for want of packets.
    #[must_use]
    pub fn lost(&self) -> bool {
        self.lost
    }

    /// **Recentre**: the head as it is now becomes ahead.
    pub fn recentre(&mut self) {
        if let Some(raw) = self.raw {
            self.centre = raw;
        }
    }

    /// One frame of `seconds`: the last pose from the centre while packets
    /// come, or past the timeout eased back ahead. Returns the pose to show,
    /// and whether the head is lost (eased back for want of packets).
    pub fn step(&mut self, seconds: f32, tuning: &TrackTuning) -> (Pose, bool) {
        self.since += seconds.max(0.0);
        match self.raw {
            // A hair over, so a timeout of whole frames is not lost to
            // the frames' rounding.
            Some(raw) if self.since <= tuning.timeout + 1e-3 => {
                self.shown = tuning.shown(raw.minus(self.centre));
                self.lost = false;
            }
            _ => {
                let keep = (-tuning.spring * seconds.max(0.0)).exp();
                self.shown = self.shown.scaled(keep);
                if self.shown.is_centre() {
                    self.shown = Pose::default();
                }
                self.lost = self.raw.is_some();
            }
        }
        (self.shown, self.lost)
    }
}

/// **The head tracking setting**, as the Controls page keeps it in
/// `controls.json`: off, and OpenTrack's default address.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct HeadTracking {
    /// OpenTrack's "UDP over network" output read.
    pub opentrack: bool,
    /// The address its packets come to; bind `127.0.0.1` here unless the
    /// tracker runs on another machine.
    pub address: String,
}

impl Default for HeadTracking {
    fn default() -> Self {
        Self {
            opentrack: false,
            address: DEFAULT_ADDRESS.to_owned(),
        }
    }
}

impl HeadTracking {
    /// The address to read, with [`OPENTRACK_LEVER`] over the setting:
    /// `on` the setting's address, `off` none, an address that one.
    #[must_use]
    pub fn wanted(&self, lever: Option<&str>) -> Option<String> {
        match lever.map(str::trim) {
            Some(v) if v.eq_ignore_ascii_case("off") || v == "0" => None,
            Some(v) if v.eq_ignore_ascii_case("on") || v == "1" => Some(self.address.clone()),
            Some(v) if v.parse::<SocketAddr>().is_ok() => Some(v.to_owned()),
            _ => self.opentrack.then(|| self.address.clone()),
        }
    }
}

/// **The address the Controls page's field takes**: an `address:port`
/// (`127.0.0.1:4242`, `[::1]:4242`), the port 1 to 65535; anything else is
/// refused, in words a player can act on.
pub fn parse_address(text: &str) -> Result<SocketAddr, String> {
    let text = text.trim();
    if let Ok(address) = text.parse::<SocketAddr>() {
        if address.port() == 0 {
            return Err(format!(
                "{text}: port 0 is no port a tracker can send to; give one from 1 to 65535"
            ));
        }
        return Ok(address);
    }
    Err(match text.parse::<std::net::IpAddr>() {
        Ok(ip) => format!("{text} needs its port, as {}", SocketAddr::new(ip, 4242)),
        Err(_) if text.is_empty() => "Type an address and port, such as 127.0.0.1:4242".to_owned(),
        Err(_) => format!("\"{text}\" is not an address and port, such as 127.0.0.1:4242"),
    })
}

/// **Whether the game can open `address` on this PC**: the flight's own
/// bind ([`OpenTrack::bind`]), made and let go at once, its failure in
/// the page's words. An address that is not this PC's fails in the bind
/// (`WSAEADDRNOTAVAIL`) with nothing bound.
pub fn check_open(address: SocketAddr) -> Result<(), String> {
    let error = match UdpSocket::bind(address) {
        Ok(_) => return Ok(()),
        Err(error) => error,
    };
    let port = address.port();
    let why = match error.kind() {
        std::io::ErrorKind::AddrInUse => format!(
            "another program holds port {port}{}; pick another, here and on OpenTrack's output",
            if port == 4242 {
                " (OpenTrack's own UDP input, for a phone's tracker, listens on 4242 too)"
            } else {
                ""
            }
        ),
        std::io::ErrorKind::AddrNotAvailable => format!(
            "{} is not one of this PC's addresses. With OpenTrack on this PC, use 127.0.0.1; with it on another machine, this PC's own network address",
            address.ip()
        ),
        std::io::ErrorKind::PermissionDenied => format!(
            "Windows refuses port {port} (a program holds it for itself, or Windows keeps it reserved): pick another, here and on OpenTrack's output"
        ),
        _ => error.to_string(),
    };
    Err(format!(
        "The game can't open {address}: {why}. Head tracking stays off until it can."
    ))
}

/// **What to set in OpenTrack** for the game's `address`: the output, and
/// the address and port on its settings. OpenTrack's output starts at
/// `192.168.0.2` and sends only to IPv4 (`proto-udp`, four numbers).
#[must_use]
pub fn opentrack_side(address: &str) -> String {
    const START: &str = "OpenTrack starts at 192.168.0.2, which nothing here reads.";
    let to = match address.trim().parse::<SocketAddr>() {
        Ok(SocketAddr::V4(v4)) if v4.ip().is_unspecified() => format!(
            "address 127.0.0.1 (or, from another machine, this PC's network address), port {}",
            v4.port()
        ),
        Ok(SocketAddr::V4(v4)) => format!("address {}, port {}", v4.ip(), v4.port()),
        Ok(SocketAddr::V6(_)) => {
            return "OpenTrack's output sends only to an IPv4 address (four numbers): use 127.0.0.1 here for OpenTrack on this PC.".to_owned();
        }
        Err(_) => "address 127.0.0.1, port 4242 (this field's default)".to_owned(),
    };
    format!(
        "In OpenTrack: Output \"UDP over network\", then its settings (the button beside it): {to}. {START}"
    )
}

/// **What the page last said of the address**: fine, refused as typed
/// (the row keeps its address), or kept but not opened here.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Said {
    Opens(String),
    Refused(String),
    WontOpen(String),
}

/// **The Controls page's address field** (ADR 0170, *The Controls page and
/// the address*): the text being typed, and what the last check said.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AddressField {
    pub text: String,
    pub said: Option<Said>,
    /// The page scrolls the row into view on its next frame: the page's
    /// script sets it, so a still on a desk nobody sits at shows the row.
    pub reveal: bool,
}

impl AddressField {
    /// The field for `setting`, as the page opens: its address, checked
    /// when head tracking is on (a program may have taken the port since).
    #[must_use]
    pub fn of(setting: &HeadTracking) -> Self {
        let mut field = Self {
            text: setting.address.clone(),
            ..Self::default()
        };
        if setting.opentrack {
            field.check(setting);
        }
        field
    }

    /// Check the setting's address now.
    pub fn check(&mut self, setting: &HeadTracking) {
        self.said = Some(match parse_address(&setting.address) {
            Err(refused) => Said::WontOpen(format!(
                "{refused}. The controls file's address does not read: type one here."
            )),
            Ok(address) => match check_open(address) {
                Ok(()) => Said::Opens(format!("{address} opens on this PC.")),
                Err(why) => Said::WontOpen(why),
            },
        });
    }

    /// The box ticked: checked when on, quiet when off.
    pub fn ticked(&mut self, setting: &HeadTracking) {
        if setting.opentrack {
            self.check(setting);
        } else {
            self.said = None;
        }
    }

    /// **The typed text applied**: refused unless it parses (the setting
    /// unchanged), else written as read and checked. Returns whether the
    /// setting changed, to be saved.
    pub fn apply(&mut self, setting: &mut HeadTracking) -> bool {
        match parse_address(&self.text) {
            Err(refused) => {
                self.said = Some(Said::Refused(format!(
                    "{refused}. Kept {}.",
                    setting.address
                )));
                false
            }
            Ok(address) => {
                let address = address.to_string();
                let changed = setting.address != address;
                setting.address.clone_from(&address);
                self.text = address;
                self.check(setting);
                changed
            }
        }
    }
}

/// **OpenTrack's receiver**: a non-blocking UDP socket and the tracker it
/// feeds.
pub struct OpenTrack {
    socket: UdpSocket,
    pub tracker: Tracker,
    pub tuning: TrackTuning,
    received: u64,
    refused: u64,
    reported_lost: bool,
}

impl OpenTrack {
    /// **The receiver the setting asks for**, with [`OPENTRACK_LEVER`] over
    /// it, bound and said; none where it is off or will not bind.
    #[must_use]
    pub fn open(setting: &HeadTracking) -> Option<Self> {
        let address = setting.wanted(std::env::var(OPENTRACK_LEVER).ok().as_deref())?;
        match Self::bind(&address, TrackTuning::from_env()) {
            Ok(track) => {
                let on = track
                    .local_address()
                    .map_or(address, |bound| bound.to_string());
                println!("opentrack: reading OpenTrack's UDP output on {on}; Insert recentres");
                Some(track)
            }
            Err(error) => {
                eprintln!("opentrack: {address} will not bind ({error}); no head tracking");
                None
            }
        }
    }

    /// Bind `address` (`127.0.0.1:4242` by default).
    pub fn bind(address: &str, tuning: TrackTuning) -> std::io::Result<Self> {
        let address: SocketAddr = address
            .parse()
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidInput, e))?;
        let socket = UdpSocket::bind(address)?;
        socket.set_nonblocking(true)?;
        Ok(Self {
            socket,
            tracker: Tracker::default(),
            tuning,
            received: 0,
            refused: 0,
            reported_lost: false,
        })
    }

    #[must_use]
    pub fn local_address(&self) -> Option<SocketAddr> {
        self.socket.local_addr().ok()
    }

    /// Every packet waiting, the last good one fed; then one frame of
    /// `seconds`. Returns the pose to show.
    pub fn frame(&mut self, seconds: f32) -> Pose {
        let mut buffer = [0u8; 256];
        // Until nothing is waiting (or, on Windows, a send's echo of an
        // unreachable port): the frame goes on.
        while let Ok((length, _)) = self.socket.recv_from(&mut buffer) {
            match parse_packet(&buffer[..length]) {
                Some(pose) => {
                    if self.received == 0 {
                        println!(
                            "opentrack: the first head pose arrived (turned {:.1} right, {:.1} up, tipped {:.1} left; moved {:.1} right, {:.1} up, {:.1} back, cm)",
                            -pose.yaw,
                            pose.pitch,
                            pose.roll,
                            pose.shift[0],
                            pose.shift[1],
                            pose.shift[2]
                        );
                    }
                    self.received += 1;
                    self.tracker.feed(pose);
                }
                None => {
                    if self.refused == 0 {
                        println!(
                            "opentrack: a packet of {length} bytes is not six numbers a head reaches; such packets are left out"
                        );
                    }
                    self.refused += 1;
                }
            }
        }
        let (pose, lost) = self.tracker.step(seconds, &self.tuning);
        if lost != self.reported_lost {
            self.reported_lost = lost;
            if lost {
                println!(
                    "opentrack: no packet for {:.1} s; the view eases back ahead",
                    self.tuning.timeout
                );
            } else {
                println!("opentrack: packets again; the head is tracked");
            }
        }
        pose
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn packet(values: [f64; 6]) -> Vec<u8> {
        values.iter().flat_map(|v| v.to_le_bytes()).collect()
    }

    /// **OpenTrack's order and signs** (ADR 0170, *The axes' signs*): its
    /// yaw is positive to the right and its x to the left, the view's pose
    /// the other way round for both; pitch, roll, y and z read as sent.
    #[test]
    fn a_good_packet_reads_in_opentracks_order() {
        let pose = parse_packet(&packet([1.5, -2.0, 3.0, 20.0, -10.0, 5.0])).unwrap();
        assert_eq!(
            pose,
            Pose {
                yaw: -20.0,
                pitch: -10.0,
                roll: 5.0,
                shift: [-1.5, -2.0, 3.0],
            }
        );
        // A sender that appends a frame number is read the same.
        let mut longer = packet([0.0, 0.0, 0.0, 1.0, 2.0, 3.0]);
        longer.extend_from_slice(&7u32.to_le_bytes());
        assert_eq!(parse_packet(&longer).unwrap().roll, 3.0);
    }

    /// **Each of OpenTrack's axes, as a player says it**: a packet holding
    /// one axis at a time, with OpenTrack's meaning of its sign, reads as
    /// the head moved that way.
    #[test]
    fn each_opentrack_axis_reads_the_way_the_head_moved() {
        let cases: [([f64; 6], &str); 12] = [
            ([0.0, 0.0, 0.0, 30.0, 0.0, 0.0], "turned-right-30"),
            ([0.0, 0.0, 0.0, -30.0, 0.0, 0.0], "turned-left-30"),
            ([0.0, 0.0, 0.0, 0.0, 20.0, 0.0], "chin-up-20"),
            ([0.0, 0.0, 0.0, 0.0, -20.0, 0.0], "chin-down-20"),
            ([0.0, 0.0, 0.0, 0.0, 0.0, 20.0], "tipped-left-20"),
            ([0.0, 0.0, 0.0, 0.0, 0.0, -20.0], "tipped-right-20"),
            ([-10.0, 0.0, 0.0, 0.0, 0.0, 0.0], "moved-right-10"),
            ([10.0, 0.0, 0.0, 0.0, 0.0, 0.0], "moved-left-10"),
            ([0.0, 8.0, 0.0, 0.0, 0.0, 0.0], "moved-up-8"),
            ([0.0, -8.0, 0.0, 0.0, 0.0, 0.0], "moved-down-8"),
            ([0.0, 0.0, 10.0, 0.0, 0.0, 0.0], "moved-back-10"),
            ([0.0, 0.0, -10.0, 0.0, 0.0, 0.0], "moved-forward-10"),
        ];
        for (values, words) in cases {
            assert_eq!(parse_packet(&packet(values)).unwrap().words(), words);
        }
        assert_eq!(Pose::default().words(), "ahead");
        assert_eq!(
            parse_packet(&packet([0.0, 0.0, 0.0, 25.0, 10.0, 0.0]))
                .unwrap()
                .words(),
            "turned-right-25_chin-up-10"
        );
    }

    /// **The self-test's stills**: one ahead first, then each pose held for
    /// its frames, once; the centre again only once the packets have
    /// stopped and the head is home.
    #[test]
    fn a_still_is_due_for_each_pose_held() {
        let mut stills = HeldPoses::default();
        let right = Pose {
            yaw: -30.0,
            ..Pose::default()
        };
        let mut play = |pose: Pose, lost: bool, frames: u32| -> Vec<String> {
            (0..frames)
                .filter_map(|_| stills.frame(pose, lost))
                .collect()
        };
        let fading = play(Pose::default(), false, HeldPoses::SETTLE_FRAMES - 1);
        assert!(
            fading.is_empty(),
            "none while the opening fades: {fading:?}"
        );
        let names: Vec<String> = [
            play(Pose::default(), false, 1),
            play(right, false, 10),
            play(Pose::default(), false, 5),
            play(right, false, 40),
            play(Pose::default(), false, 40),
            play(Pose { yaw: 30.0, ..right }, false, 40),
            play(Pose::default(), true, 40),
        ]
        .concat();
        assert_eq!(
            names,
            [
                "head-01-ahead",
                "head-02-turned-right-30",
                "head-03-turned-left-30",
                "head-04-home-ahead",
            ]
        );
    }

    #[test]
    fn a_short_or_garbage_packet_is_refused() {
        let good = packet([0.0; 6]);
        assert!(parse_packet(&good[..47]).is_none());
        assert!(parse_packet(&[]).is_none());
        assert!(parse_packet(b"hello opentrack, this is not a pose at all!!!!!!").is_none());
        assert!(parse_packet(&packet([0.0, 0.0, 0.0, f64::NAN, 0.0, 0.0])).is_none());
        assert!(parse_packet(&packet([0.0, 0.0, 0.0, 0.0, f64::INFINITY, 0.0])).is_none());
        assert!(parse_packet(&packet([0.0, 0.0, 0.0, 400.0, 0.0, 0.0])).is_none());
        assert!(parse_packet(&packet([1200.0, 0.0, 0.0, 0.0, 0.0, 0.0])).is_none());
        assert!(parse_packet(&packet([0.0, 0.0, 0.0, 359.0, -90.0, 180.0])).is_some());
    }

    /// **OpenTrack's widest move range** (its Mapping window's 600 cm
    /// output, ADR 0170, *Which setups work*): a lean sent at 600 cm is a
    /// head moved, read and held to the reach, so the view leans as far as
    /// it may instead of easing home as if the packets had stopped.
    #[test]
    fn opentracks_widest_move_range_is_read_and_held_to_the_reach() {
        let mut tracker = Tracker::default();
        let tuning = TrackTuning::default();
        for (values, shift) in [
            ([-600.0, 0.0, 0.0, 0.0, 0.0, 0.0], [30.0, 0.0, 0.0]),
            ([0.0, 550.0, -600.0, 0.0, 0.0, 0.0], [0.0, 30.0, -30.0]),
        ] {
            tracker.feed(parse_packet(&packet(values)).expect("a move OpenTrack can send"));
            let (shown, lost) = tracker.step(1.0 / 60.0, &tuning);
            assert_eq!(shown.shift, shift);
            assert!(!lost);
        }
    }

    #[test]
    fn the_hat_glances_one_at_a_time_in_the_originals_order() {
        assert_eq!(Glances::of_hat(Hat::Centre).target(), [0.0, 0.0]);
        assert_eq!(Glances::of_hat(Hat::West).target(), [1.0, 0.0]);
        assert_eq!(Glances::of_hat(Hat::East).target(), [-1.0, 0.0]);
        assert_eq!(Glances::of_hat(Hat::North).target(), [0.0, 1.0]);
        assert_eq!(Glances::of_hat(Hat::South).target(), [0.0, -1.0]);
        // A diagonal glances to its side: left and right come first.
        assert_eq!(Glances::of_hat(Hat::NorthWest).target(), [1.0, 0.0]);
        assert_eq!(Glances::of_hat(Hat::SouthEast).target(), [-1.0, 0.0]);
        assert_eq!(glance_pitch_degrees(1.0), 50.0);
        assert_eq!(glance_pitch_degrees(-1.0), -40.0);
        assert_eq!(glance_pitch_degrees(0.5), 25.0);
    }

    #[test]
    fn the_hat_pans_at_its_rate_to_its_limit() {
        let tuning = PanTuning::default();
        let mut pan = HatPan::default();
        // Half a second held left: 45 degrees.
        for _ in 0..30 {
            pan.step(Hat::West, 1.0 / 60.0, &tuning);
        }
        assert!((pan.angles[0] - 45.0).abs() < 1e-3, "{:?}", pan.angles);
        assert_eq!(pan.angles[1], 0.0);
        // Held on, it stops at the limit.
        for _ in 0..600 {
            pan.step(Hat::West, 1.0 / 60.0, &tuning);
        }
        assert_eq!(pan.angles, [135.0, 0.0]);
        // Down and right on a diagonal: the same speed, split.
        let mut pan = HatPan::default();
        for _ in 0..30 {
            pan.step(Hat::SouthEast, 1.0 / 60.0, &tuning);
        }
        let each = 45.0 / std::f32::consts::SQRT_2;
        assert!((pan.angles[0] + each).abs() < 1e-3, "{:?}", pan.angles);
        assert!((pan.angles[1] + each).abs() < 1e-3, "{:?}", pan.angles);
        for _ in 0..600 {
            pan.step(Hat::South, 1.0 / 60.0, &tuning);
        }
        assert_eq!(pan.angles[1], -50.0);
        for _ in 0..600 {
            pan.step(Hat::North, 1.0 / 60.0, &tuning);
        }
        assert_eq!(pan.angles[1], 60.0);
    }

    #[test]
    fn the_hat_springs_back_ahead_on_release() {
        let tuning = PanTuning::default();
        let mut pan = HatPan {
            angles: [90.0, -30.0],
        };
        // A quarter of a second: e^-2 of the way left, about 13.5%.
        for _ in 0..15 {
            pan.step(Hat::Centre, 1.0 / 60.0, &tuning);
        }
        let share = (-2.0f32).exp();
        assert!(
            (pan.angles[0] - 90.0 * share).abs() < 0.01,
            "{:?}",
            pan.angles
        );
        assert!(
            (pan.angles[1] + 30.0 * share).abs() < 0.01,
            "{:?}",
            pan.angles
        );
        // A second and a half: home, exactly.
        for _ in 0..75 {
            pan.step(Hat::Centre, 1.0 / 60.0, &tuning);
        }
        assert_eq!(pan.angles, [0.0, 0.0]);
    }

    #[test]
    fn the_pan_levers_read_and_hold_their_ranges() {
        let tuning = PanTuning::read(Some("120"), Some("90, 45 ,30"), Some("6"));
        assert_eq!(tuning.rate, 120.0);
        assert_eq!(tuning.limits, [90.0, 45.0, 30.0]);
        assert_eq!(tuning.spring, 6.0);
        let stray = PanTuning::read(Some("fast"), Some("90,45"), Some("NaN"));
        assert_eq!(stray, PanTuning::default());
        assert_eq!(PanTuning::read(Some("5000"), None, None).rate, 720.0);
    }

    #[test]
    fn the_mode_follows_the_look_and_the_lever() {
        assert_eq!(HatMode::of(true, None), HatMode::Glances);
        assert_eq!(HatMode::of(false, None), HatMode::Pan);
        assert_eq!(HatMode::of(true, Some(" Pan ")), HatMode::Pan);
        assert_eq!(HatMode::of(false, Some("glance")), HatMode::Glances);
        assert_eq!(HatMode::of(false, Some("sideways")), HatMode::Pan);
    }

    #[test]
    fn the_looking_hat_is_the_first_off_centre() {
        let device = |hats: Vec<Hat>| DeviceSnapshot {
            identity: "d".into(),
            name: "d".into(),
            kind: crate::devices::DeviceKind::Stick,
            vendor: None,
            product: None,
            axes: vec![],
            buttons: vec![],
            hats,
        };
        assert_eq!(look_hat(&[]), Hat::Centre);
        let devices = [
            device(vec![]),
            device(vec![Hat::Centre, Hat::South]),
            device(vec![Hat::West]),
        ];
        assert_eq!(look_hat(&devices), Hat::South);
    }

    #[test]
    fn a_scripted_hat_plays_on_the_flights_clock() {
        let script = Script::parse(
            "device s kind=stick axes=2 buttons=1 hats=1 name=\"stick\"\n0 plug s\n0.5 hat s 0 w\n1.0 hat s 0 c\n",
        )
        .unwrap();
        let mut source = HatSource::new(script);
        assert_eq!(source.advance(0.25), Hat::Centre);
        assert_eq!(source.advance(0.25), Hat::West);
        assert_eq!(source.advance(0.4), Hat::West);
        assert_eq!(source.advance(0.1), Hat::Centre);
    }

    #[test]
    fn the_tracker_follows_packets_and_recentres() {
        let tuning = TrackTuning::default();
        let mut tracker = Tracker::default();
        let pose = Pose {
            yaw: 30.0,
            pitch: 10.0,
            roll: -5.0,
            shift: [2.0, 1.0, -3.0],
        };
        tracker.feed(pose);
        let (shown, lost) = tracker.step(1.0 / 60.0, &tuning);
        assert_eq!(shown, pose);
        assert!(!lost);
        tracker.recentre();
        assert!(tracker.step(1.0 / 60.0, &tuning).0.is_centre());
        tracker.feed(Pose { yaw: 40.0, ..pose });
        assert_eq!(tracker.step(1.0 / 60.0, &tuning).0.yaw, 10.0);
    }

    #[test]
    fn the_tracker_holds_its_limits_and_inverts() {
        let tuning = TrackTuning::read(Some("yaw, Z"), Some("0.5"), None);
        let mut tracker = Tracker::default();
        tracker.feed(Pose {
            yaw: 170.0,
            pitch: -80.0,
            roll: 90.0,
            shift: [100.0, 10.0, 8.0],
        });
        let (shown, _) = tracker.step(0.01, &tuning);
        assert_eq!(shown.yaw, -135.0);
        assert_eq!(shown.pitch, -50.0);
        assert_eq!(shown.roll, 45.0);
        assert_eq!(shown.shift, [30.0, 5.0, -4.0]);
    }

    #[test]
    fn the_tracker_eases_back_after_its_timeout() {
        let tuning = TrackTuning::default();
        let mut tracker = Tracker::default();
        tracker.feed(Pose {
            yaw: 60.0,
            ..Pose::default()
        });
        // Packets stop: held for the timeout's half second.
        let mut shown = Pose::default();
        for _ in 0..30 {
            shown = tracker.step(1.0 / 60.0, &tuning).0;
        }
        assert_eq!(shown.yaw, 60.0);
        // Then eased back: a quarter of a second later e^-1 of the way left.
        let mut lost = false;
        for _ in 0..15 {
            (shown, lost) = tracker.step(1.0 / 60.0, &tuning);
        }
        assert!(lost);
        let share = (-1.0f32).exp();
        assert!((shown.yaw - 60.0 * share).abs() < 0.05, "{shown:?}");
        // Home in a few seconds, exactly.
        for _ in 0..400 {
            shown = tracker.step(1.0 / 60.0, &tuning).0;
        }
        assert_eq!(shown, Pose::default());
        // A packet again: tracked at once.
        tracker.feed(Pose {
            yaw: 12.0,
            ..Pose::default()
        });
        assert_eq!(
            tracker.step(1.0 / 60.0, &tuning),
            (
                Pose {
                    yaw: 12.0,
                    ..Pose::default()
                },
                false
            )
        );
    }

    #[test]
    fn the_setting_and_its_lever() {
        let off = HeadTracking::default();
        assert_eq!(off.wanted(None), None);
        assert_eq!(off.wanted(Some("on")).as_deref(), Some(DEFAULT_ADDRESS));
        assert_eq!(
            off.wanted(Some("127.0.0.1:5000")).as_deref(),
            Some("127.0.0.1:5000")
        );
        let on = HeadTracking {
            opentrack: true,
            ..HeadTracking::default()
        };
        assert_eq!(on.wanted(None).as_deref(), Some(DEFAULT_ADDRESS));
        assert_eq!(on.wanted(Some("off")), None);
        assert_eq!(on.wanted(Some("perhaps")).as_deref(), Some(DEFAULT_ADDRESS));
        let read: HeadTracking = serde_json::from_str("{}").unwrap();
        assert_eq!(read, off);
    }

    /// **The receiver on the loopback**: a packet sent to its port is the
    /// pose it shows; a garbage one is left out.
    #[test]
    fn the_receiver_reads_packets_on_the_loopback() {
        let mut track = OpenTrack::bind("127.0.0.1:0", TrackTuning::default()).unwrap();
        let to = track.local_address().unwrap();
        let sender = UdpSocket::bind("127.0.0.1:0").unwrap();
        sender.send_to(b"garbage", to).unwrap();
        sender
            .send_to(&packet([0.0, 0.0, 0.0, 25.0, -5.0, 0.0]), to)
            .unwrap();
        let mut shown = Pose::default();
        for _ in 0..200 {
            shown = track.frame(0.0);
            if shown.yaw != 0.0 {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        // OpenTrack's 25 to the right is the view's 25 to the right.
        assert_eq!((shown.yaw, shown.pitch), (-25.0, -5.0));
        assert_eq!((track.received, track.refused), (1, 1));
    }

    // The Controls page's address field. Only the loopback is bound here
    // (this PC's firewall; LANE_RULES), and the address that is not this
    // PC's is TEST-NET-1's (RFC 5737), which no machine is given.

    /// **The field takes an address and port and refuses the rest**, each
    /// refusal saying what to type; a refused text changes nothing.
    #[test]
    fn the_address_field_takes_an_address_and_port_and_refuses_the_rest() {
        assert_eq!(
            parse_address(" 127.0.0.1:4243 "),
            Ok("127.0.0.1:4243".parse().unwrap())
        );
        assert_eq!(
            parse_address("[::1]:4242"),
            Ok("[::1]:4242".parse().unwrap())
        );
        for (text, says) in [
            ("127.0.0.1", "127.0.0.1 needs its port, as 127.0.0.1:4242"),
            ("::1", "::1 needs its port, as [::1]:4242"),
            ("127.0.0.1:0", "port 0 is no port"),
            ("127.0.0.1:70000", "is not an address and port"),
            ("localhost:4242", "is not an address and port"),
            ("opentrack", "is not an address and port"),
            ("", "Type an address and port"),
        ] {
            let refused = parse_address(text).unwrap_err();
            assert!(refused.contains(says), "{text:?}: {refused}");
        }

        let mut setting = HeadTracking {
            opentrack: true,
            address: "127.0.0.1:4243".to_owned(),
        };
        let kept = setting.clone();
        let mut field = AddressField {
            text: "127.0.0.1".to_owned(),
            ..AddressField::default()
        };
        assert!(!field.apply(&mut setting), "a refusal saves nothing");
        assert_eq!(setting, kept);
        assert_eq!(
            field.said,
            Some(Said::Refused(
                "127.0.0.1 needs its port, as 127.0.0.1:4242. Kept 127.0.0.1:4243.".to_owned()
            ))
        );
        assert_eq!(field.text, "127.0.0.1", "the typed text stays to be fixed");
    }

    /// **Applied, the address is saved to `controls.json` as read and
    /// reads back**, and the page's script types and applies it the same.
    #[test]
    fn an_applied_address_is_saved_to_the_controls_file_and_reads_back() {
        let free = UdpSocket::bind("127.0.0.1:0").unwrap();
        let address = free.local_addr().unwrap();
        drop(free);
        let mut page = crate::controls_page::Page::default();
        for (_, step) in crate::controls_page::PageScript::parse(&format!(
            "1 view controller\n2 head on\n3 head_address  {address} \n"
        )) {
            page.run(&step);
        }
        assert_eq!(page.flight.view, crate::controls_page::View::Controller);
        assert!(page.controls.head.opentrack);
        assert_eq!(page.controls.head.address, address.to_string());
        assert_eq!(page.head.text, address.to_string());
        assert_eq!(
            page.head.said,
            Some(Said::Opens(format!("{address} opens on this PC.")))
        );

        let file = std::env::temp_dir().join(format!(
            "mercs-head-address-{}-{:?}.json",
            std::process::id(),
            std::thread::current().id()
        ));
        page.controls.save_to(&file).unwrap();
        let text = std::fs::read_to_string(&file).unwrap();
        let back = crate::pad_bindings::Controls::load_from(&file);
        let _ = std::fs::remove_file(&file);
        assert!(
            text.contains(&format!("\"address\": \"{address}\"")),
            "{text}"
        );
        assert_eq!(back.head, page.controls.head);
        assert_eq!(AddressField::of(&back.head).text, address.to_string());
    }

    /// **The page says when the game can't open the address**: the
    /// loopback port held by a socket of the test's own (as another program
    /// would hold 4242), and an address that is not this PC's. The address
    /// is still saved (the port may be let go), and the message is red.
    #[test]
    fn the_page_says_when_the_address_will_not_open() {
        let held = UdpSocket::bind("127.0.0.1:0").unwrap();
        let address = held.local_addr().unwrap();
        let said = check_open(address).unwrap_err();
        assert_eq!(
            said,
            format!(
                "The game can't open {address}: another program holds port {}; pick another, here and on OpenTrack's output. Head tracking stays off until it can.",
                address.port()
            )
        );
        // The page opened with the box on checks it; ticked off, it is quiet.
        let mut setting = HeadTracking {
            opentrack: true,
            address: address.to_string(),
        };
        let mut field = AddressField::of(&setting);
        assert_eq!(field.said, Some(Said::WontOpen(said.clone())));
        setting.opentrack = false;
        field.ticked(&setting);
        assert_eq!(field.said, None);
        assert_eq!(AddressField::of(&setting).said, None, "off: no bind at all");
        // Typed and applied: saved, and said.
        let mut page = crate::controls_page::Page::default();
        page.run(&crate::controls_page::Step::HeadAddress(
            address.to_string(),
        ));
        assert_eq!(page.controls.head.address, address.to_string());
        assert_eq!(page.head.said, Some(Said::WontOpen(said)));
        drop(held);
        page.run(&crate::controls_page::Step::HeadAddress(
            address.to_string(),
        ));
        assert!(
            matches!(page.head.said, Some(Said::Opens(_))),
            "let go, it opens: {:?}",
            page.head.said
        );

        let elsewhere: SocketAddr = "192.0.2.1:4242".parse().unwrap();
        assert_eq!(
            check_open(elsewhere).unwrap_err(),
            "The game can't open 192.0.2.1:4242: 192.0.2.1 is not one of this PC's addresses. With OpenTrack on this PC, use 127.0.0.1; with it on another machine, this PC's own network address. Head tracking stays off until it can."
        );
    }

    /// **What to set in OpenTrack** follows the address: its IPv4 address
    /// and port, the loopback for a wildcard, and IPv6 named as out of its
    /// reach.
    #[test]
    fn the_opentrack_line_follows_the_address() {
        assert_eq!(
            opentrack_side(DEFAULT_ADDRESS),
            "In OpenTrack: Output \"UDP over network\", then its settings (the button beside it): address 127.0.0.1, port 4242. OpenTrack starts at 192.168.0.2, which nothing here reads."
        );
        assert!(opentrack_side("0.0.0.0:4243").contains(
            "address 127.0.0.1 (or, from another machine, this PC's network address), port 4243"
        ));
        assert!(opentrack_side("[::1]:4242").contains("only to an IPv4 address"));
        assert!(opentrack_side("garbage").contains("address 127.0.0.1, port 4242"));
    }
}
