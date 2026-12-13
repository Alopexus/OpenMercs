//! **Motion telemetry** (ADR 0202, item 12 of the next ten): a UDP packet
//! a presented frame for a motion rig and its bass shakers, read by
//! **SimHub** (the owner's software) or by anything that reads the packet
//! `docs/telemetry.md` lays out.
//!
//! It reads the flight and changes nothing in it: the player's Mech as the
//! last step left it, the rumble's cues the frame's steps raised
//! (footfalls, landings, shots, blasts; `Client::feel`) and the blows the
//! player took, with their section (`Client::player_hits`). Off unless the
//! Options page's row (Presentation, *Motion rig*; `graphics.json`) or a
//! lever turns it on:
//!
//! - `MERCS_TELEMETRY=off|on|<host>:<port>|<port>` ([`LEVER`]): `on` sends
//!   to this PC, `127.0.0.1:47160` ([`DEFAULT_PORT`]); a bare port is this
//!   PC's.
//! - `MERCS_TELEMETRY_FORMAT=openmercs|simhub` ([`FORMAT_LEVER`]):
//!   [`Format::OpenMercs`], this project's packet ([`Packet`]), or
//!   [`Format::SimHub`], SimHub's external sim feed, laid out by a SimHub
//!   game definition ([`Layout`]). Without it, the row's, else openmercs.
//! - `MERCS_TELEMETRY_SIMDEF=<path>` ([`SIMDEF_LEVER`]): the definition the
//!   SimHub feed is laid out by, over the one SimHub has registered or
//!   dropped in, and over the copy built in
//!   (`tools/simhub/OpenMercs.simdef`; [`find_layout`]).
//!
//! **The socket listens for nothing**: bound to the loopback when the
//! target is the loopback (a wildcard bind on the owner's PC raises the
//! firewall's prompt), else to the unspecified address of the target's
//! family on a port the system picks; connected to the target, never read,
//! and non-blocking, so a frame never waits on it.

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr, ToSocketAddrs, UdpSocket};
use std::path::PathBuf;

use crate::graphics_settings::TelemetryOutput;
use crate::rumble::Cue;

/// `MERCS_TELEMETRY=off|on|<host>:<port>|<port>`.
pub const LEVER: &str = "MERCS_TELEMETRY";
/// `MERCS_TELEMETRY_FORMAT=openmercs|simhub`.
pub const FORMAT_LEVER: &str = "MERCS_TELEMETRY_FORMAT";
/// `MERCS_TELEMETRY_SIMDEF=<path>`.
pub const SIMDEF_LEVER: &str = "MERCS_TELEMETRY_SIMDEF";
/// `MERCS_TELEMETRY_FRAME=cockpit|legs`: the motion in the cockpit's frame
/// (the torso's, the default) or the legs' (the twist left out of it).
pub const FRAME_LEVER: &str = "MERCS_TELEMETRY_FRAME";
/// **A piece of damage that counts as a blow**, points: a missile's or a
/// shell's hit. A splash and a fire deal theirs a little every step to each
/// section they reach (a fight's replay: some 150 pieces a second, most of
/// them hundredths of a point); those add to the damage and not the count.
pub const BLOW_POINTS: f32 = 1.0;
/// **The port both formats go to by default**, on this PC: inside the
/// project's UDP range (47100-47199), clear of the server's 47100 and the
/// LAN discovery's 47199. The SimHub definition names it too.
pub const DEFAULT_PORT: u16 = 47160;
/// The OpenMercs packet's first four bytes.
pub const MAGIC: [u8; 4] = *b"OMTL";
/// **The OpenMercs packet's version**: raised whenever a field moves or
/// changes its meaning; a field added at the end raises it too, and the
/// length at offset 6 says how long this version's packet is.
pub const VERSION: u16 = 1;
/// The OpenMercs packet's length in bytes, version 1.
pub const PACKET_BYTES: usize = 144;
/// The SimHub feed's header ahead of its fields, in bytes.
pub const SIMHUB_HEADER_BYTES: usize = 55;
/// The simulation's steps a second.
const TICKS_PER_SECOND: f32 = 181.0;
/// The world's units in a metre.
const UNITS_PER_METRE: f32 = mercs_sim::audio::UNITS_PER_METRE;
/// **An acceleration is held inside this**, m/s² (about 10 g): a collision
/// replaces a velocity in one step, and a rig is not thrown by a number.
pub const ACCELERATION_BOUND: f32 = 100.0;

/// The flag word's bits (OpenMercs packet, offset 28).
pub mod flags {
    /// The flight steps: not paused, no menu over it.
    pub const RUNNING: u32 = 1;
    /// The feet are on the ground (the simulation's `supported`).
    pub const ON_GROUND: u32 = 1 << 1;
    /// The jump jets are firing.
    pub const JETS: u32 = 1 << 2;
    /// A topple is under way (a leg lost).
    pub const FALLING: u32 = 1 << 3;
    /// The reactor is shut down on heat.
    pub const SHUT_DOWN: u32 = 1 << 4;
    /// The player's Mech is destroyed.
    pub const DESTROYED: u32 = 1 << 5;
    /// The view is the cockpit's (not the chase camera's).
    pub const COCKPIT: u32 = 1 << 6;
    /// The drive is latched in reverse.
    pub const REVERSE: u32 = 1 << 7;
    /// The chassis has jump jets.
    pub const HAS_JETS: u32 = 1 << 8;
}

/// Which packet goes out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    /// This project's own packet ([`Packet`], `docs/telemetry.md`).
    OpenMercs,
    /// SimHub's external sim feed ([`Layout`]).
    SimHub,
}

impl Format {
    /// What a lever's word asks for.
    #[must_use]
    pub fn of(word: &str) -> Option<Self> {
        match word.trim().to_ascii_lowercase().as_str() {
            "openmercs" | "mercs" => Some(Self::OpenMercs),
            "simhub" => Some(Self::SimHub),
            _ => None,
        }
    }
}

/// **Where the packets go and which**: `address` `None` is this PC at the
/// format's port ([`DEFAULT_PORT`], or the SimHub definition's).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Target {
    pub address: Option<SocketAddr>,
    pub format: Format,
}

/// **The flight's target** from the row and the levers' words: the lever
/// over the row, `None` for off. An unreadable word is an error the caller
/// prints, and nothing is sent.
pub fn target(
    row: TelemetryOutput,
    lever: Option<&str>,
    format_lever: Option<&str>,
) -> Result<Option<Target>, String> {
    let format = match format_lever.map(str::trim).filter(|w| !w.is_empty()) {
        Some(word) => Some(
            Format::of(word)
                .ok_or_else(|| format!("{FORMAT_LEVER}={word}: neither openmercs nor simhub"))?,
        ),
        None => None,
    };
    let row_format = match row {
        TelemetryOutput::Off => None,
        TelemetryOutput::SimHub => Some(Format::SimHub),
        TelemetryOutput::OpenMercs => Some(Format::OpenMercs),
    };
    let address = match lever.map(str::trim).filter(|w| !w.is_empty()) {
        None if row_format.is_none() => return Ok(None),
        None => None,
        Some(word) if word.eq_ignore_ascii_case("off") => return Ok(None),
        Some(word) if word.eq_ignore_ascii_case("on") => None,
        Some(word) => Some(parse_address(word)?),
    };
    Ok(Some(Target {
        address,
        format: format.or(row_format).unwrap_or(Format::OpenMercs),
    }))
}

/// `<host>:<port>`, `[<v6>]:<port>` or a bare port (this PC's).
pub fn parse_address(text: &str) -> Result<SocketAddr, String> {
    let address = if let Ok(port) = text.parse::<u16>() {
        SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), port)
    } else {
        text.to_socket_addrs()
            .map_err(|error| format!("{LEVER}={text}: {error}"))?
            .next()
            .ok_or_else(|| format!("{LEVER}={text}: names no address"))?
    };
    if address.port() == 0 {
        return Err(format!("{LEVER}={text}: port 0"));
    }
    Ok(address)
}

/// **The address the sending socket binds**: the loopback's own for a
/// loopback target, else the target family's unspecified address; the
/// port the system's.
#[must_use]
pub fn local_for(target: SocketAddr) -> SocketAddr {
    let ip = match target.ip() {
        ip if ip.is_loopback() => ip,
        IpAddr::V4(_) => IpAddr::V4(Ipv4Addr::UNSPECIFIED),
        IpAddr::V6(_) => IpAddr::V6(Ipv6Addr::UNSPECIFIED),
    };
    SocketAddr::new(ip, 0)
}

// ---------------------------------------------------------------------------
// What a frame reads of the flight.

/// **The player's Mech as the frame's last step left it**, in the
/// simulation's own terms.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Reading {
    pub tick: i32,
    pub running: bool,
    pub cockpit: bool,
    /// The legs' heading, degrees; rising turns right (the world is X
    /// right, Y up, Z ahead, left-handed).
    pub legs_heading: f32,
    /// The torso's pan from the legs, degrees, the heading's way.
    pub torso_twist: f32,
    /// The body's pitch, degrees: zero standing, a fall's topple; positive
    /// tips the top forward.
    pub pitch: f32,
    /// The world velocity, units a step.
    pub velocity: [f32; 3],
    pub supported: bool,
    pub jets_firing: bool,
    pub has_jets: bool,
    pub falling: bool,
    pub shut_down: bool,
    pub destroyed: bool,
    /// The drive ramp, 0 to 1, and the reverse latch.
    pub throttle: f32,
    pub reverse: bool,
    /// The heat as the HUD's bar reads it (80 the overheat's threshold).
    pub heat: f32,
    /// The jets' fuel, 0 to 1; −1 for a chassis without jets.
    pub jump_fuel: f32,
    pub tons: f32,
    /// The speed the HUD's gauge shows, its kph (a running speed).
    pub hud_kph: f32,
}

impl Reading {
    /// The player's Mech in `client`'s flight.
    #[must_use]
    pub fn of(client: &crate::Client, running: bool, cockpit: bool) -> Self {
        let runtime = &client.sim.runtime;
        let mech = &runtime.pilots[0].mech;
        let velocity = mercs_sim::movement::Vector3 {
            x: mech.motion_x.velocity,
            y: mech.motion_y.velocity,
            z: mech.motion_z.velocity,
        };
        let has_jets = mech.jump_capable();
        #[allow(clippy::cast_precision_loss)]
        let jump_fuel = if has_jets {
            (mech.jump_fuel as f32 / mercs_sim::movement::JUMP_FUEL_CAPACITY as f32).clamp(0.0, 1.0)
        } else {
            -1.0
        };
        Self {
            tick: runtime.tick,
            running,
            cockpit,
            legs_heading: mech.heading_degrees,
            torso_twist: mech.torso_pan_ramp.current,
            pitch: mech.pitch_degrees,
            velocity: [velocity.x, velocity.y, velocity.z],
            supported: mech.supported,
            jets_firing: mech.jets_firing,
            has_jets,
            falling: mech.fall.is_some(),
            shut_down: mech.heat.shut_down,
            destroyed: mech.destroyed,
            throttle: mech.throttle_ramp.current,
            reverse: mech.reverse_direction,
            heat: mech.heat.current,
            jump_fuel,
            tons: mech.spec.tonnage as f32,
            hud_kph: mercs_sim::movement::classic_displayed_speed(velocity) as f32,
        }
    }

    /// The flag word ([`flags`]).
    #[must_use]
    pub fn flags(&self) -> u32 {
        [
            (self.running, flags::RUNNING),
            (self.supported, flags::ON_GROUND),
            (self.jets_firing, flags::JETS),
            (self.falling, flags::FALLING),
            (self.shut_down, flags::SHUT_DOWN),
            (self.destroyed, flags::DESTROYED),
            (self.cockpit, flags::COCKPIT),
            (self.reverse, flags::REVERSE),
            (self.has_jets, flags::HAS_JETS),
        ]
        .iter()
        .filter(|(on, _)| *on)
        .fold(0, |word, (_, bit)| word | bit)
    }

    /// The throttle, negative in reverse.
    #[must_use]
    pub fn signed_throttle(&self) -> f32 {
        if self.reverse {
            -self.throttle
        } else {
            self.throttle
        }
    }

    /// Whether the reactor runs.
    #[must_use]
    pub fn powered(&self) -> bool {
        !self.shut_down && !self.destroyed
    }
}

/// **Which side a blow landed on**, by its section (the simulation's
/// index: 0 the head, 1 the left torso, 2 the centre, 3 the right, 4 and 5
/// the arms, 6 and 7 the legs).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Side {
    #[default]
    None = 0,
    Left = 1,
    Centre = 2,
    Right = 3,
}

impl Side {
    #[must_use]
    pub const fn of_section(section: usize) -> Self {
        match section {
            1 | 4 | 6 => Self::Left,
            3 | 5 | 7 => Self::Right,
            _ => Self::Centre,
        }
    }
}

/// **What happened to the pilot since the last packet.**
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Events {
    pub footfalls: u32,
    pub shots: u32,
    pub landings: u32,
    /// The nearest explosion the original moves its light to, metres.
    pub nearest_blast: Option<f32>,
    pub hits: u32,
    /// The blows' damage, armour and structure, in points.
    pub damage: f32,
    /// The side of the largest blow.
    pub side: Side,
    largest: f32,
}

impl Events {
    /// The rumble's cues the frame's steps raised ([`Cue`]); their hits
    /// are left to [`Self::add_hit`], which knows the section.
    pub fn add_cues(&mut self, cues: &[Cue]) {
        for cue in cues {
            match *cue {
                Cue::Footfall { .. } => self.footfalls += 1,
                Cue::Fire(_) => self.shots += 1,
                Cue::Landing => self.landings += 1,
                Cue::Blast { metres } => {
                    self.nearest_blast =
                        Some(self.nearest_blast.map_or(metres, |near| near.min(metres)));
                }
                Cue::Hit { .. } | Cue::Shutdown | Cue::Destroyed => {}
            }
        }
    }

    /// One blow the player took.
    pub fn add_hit(&mut self, damage: f32, section: usize) {
        self.hits += u32::from(damage >= BLOW_POINTS);
        self.damage += damage;
        if damage >= self.largest {
            self.largest = damage;
            self.side = Side::of_section(section);
        }
    }
}

// ---------------------------------------------------------------------------
// The motion: rates and accelerations between frames.

/// **One frame's motion in the cockpit's frame**: the torso's, the legs'
/// heading turned by the twist, where the pilot sits.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Sample {
    /// The cockpit's heading, degrees 0 to 360, clockwise from above.
    pub yaw: f32,
    /// Degrees, nose up positive.
    pub pitch: f32,
    /// Degrees, right side down positive: the simulation keeps no roll.
    pub roll: f32,
    /// Degrees a second: turning right, nose rising, rolling right.
    pub yaw_rate: f32,
    pub pitch_rate: f32,
    pub roll_rate: f32,
    /// m/s², ahead, right and up; no gravity in them.
    pub surge: f32,
    pub sway: f32,
    pub heave: f32,
    /// m/s, ahead, right and up.
    pub forward: f32,
    pub right: f32,
    pub up: f32,
    /// m/s.
    pub speed: f32,
    /// The simulation's seconds since the last frame that stepped.
    pub seconds: f32,
}

/// **The rates and accelerations, by differences** over the simulation's
/// own time (its ticks), so a self-test's unpaced frames read what a live
/// flight's do. A frame with no step between holds the last; a frame that
/// does not run reads none. `legs`: in the legs' frame, the torso's twist
/// left out ([`FRAME_LEVER`]).
#[derive(Debug, Default)]
pub struct Motion {
    pub legs: bool,
    last: Option<Reading>,
    held: Sample,
}

/// An angle's difference inside ±180°.
fn wrapped(degrees: f32) -> f32 {
    (degrees + 180.0).rem_euclid(360.0) - 180.0
}

impl Motion {
    pub fn sample(&mut self, reading: &Reading) -> Sample {
        let legs = self.legs;
        let twist = move |r: &Reading| if legs { 0.0 } else { r.torso_twist };
        let yaw = (reading.legs_heading + twist(reading)).rem_euclid(360.0);
        let pitch = -reading.pitch;
        let (sin, cos) = yaw.to_radians().sin_cos();
        let metres_a_second = TICKS_PER_SECOND / UNITS_PER_METRE;
        let [vx, vy, vz] = reading.velocity.map(|v| v * metres_a_second);
        let mut sample = Sample {
            yaw,
            pitch,
            forward: vx * sin + vz * cos,
            right: vx * cos - vz * sin,
            up: vy,
            speed: (vx * vx + vy * vy + vz * vz).sqrt(),
            ..Sample::default()
        };
        let Some(previous) = self.last.replace(*reading) else {
            self.held = sample;
            return sample;
        };
        let ticks = reading.tick - previous.tick;
        if !reading.running || ticks < 0 {
            self.held = sample;
            return sample;
        }
        if ticks == 0 {
            sample.yaw_rate = self.held.yaw_rate;
            sample.pitch_rate = self.held.pitch_rate;
            sample.surge = self.held.surge;
            sample.sway = self.held.sway;
            sample.heave = self.held.heave;
            return sample;
        }
        #[allow(clippy::cast_precision_loss)]
        let seconds = ticks as f32 / TICKS_PER_SECOND;
        let before_yaw = (previous.legs_heading + twist(&previous)).rem_euclid(360.0);
        sample.yaw_rate = wrapped(yaw - before_yaw) / seconds;
        sample.pitch_rate = (pitch + previous.pitch) / seconds;
        let [px, py, pz] = previous.velocity.map(|v| v * metres_a_second);
        let (ax, ay, az) = (
            (vx - px) / seconds,
            (vy - py) / seconds,
            (vz - pz) / seconds,
        );
        let bound = |a: f32| a.clamp(-ACCELERATION_BOUND, ACCELERATION_BOUND);
        sample.surge = bound(ax * sin + az * cos);
        sample.sway = bound(ax * cos - az * sin);
        sample.heave = bound(ay);
        sample.seconds = seconds;
        self.held = sample;
        sample
    }
}

/// **Counts since the flight began**, so a reader that drops a packet
/// still counts every footfall.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Totals {
    pub footfalls: u32,
    pub hits: u32,
    pub landings: u32,
    pub falls: u32,
    pub shots: u32,
}

// ---------------------------------------------------------------------------
// The OpenMercs packet.

/// **This project's packet**, version [`VERSION`]: [`PACKET_BYTES`] bytes,
/// little-endian, packed, the fields in this order (`docs/telemetry.md`
/// gives each its offset).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Packet {
    pub sequence: u64,
    /// The flight's simulation seconds.
    pub time: f64,
    pub tick: u32,
    pub flags: u32,
    pub yaw: f32,
    pub pitch: f32,
    pub roll: f32,
    pub yaw_rate: f32,
    pub pitch_rate: f32,
    pub roll_rate: f32,
    pub surge: f32,
    pub sway: f32,
    pub heave: f32,
    pub forward: f32,
    pub right: f32,
    pub up: f32,
    pub speed: f32,
    pub hud_kph: f32,
    pub throttle: f32,
    pub legs_heading: f32,
    pub torso_twist: f32,
    pub heat: f32,
    pub jump_fuel: f32,
    pub tons: f32,
    /// The blows' damage since the last packet.
    pub damage: f32,
    /// [`Side`] of the largest of them.
    pub hit_side: u8,
    /// Since the last packet, each held at 255.
    pub footfalls: u8,
    pub hits: u8,
    pub landings: u8,
    pub footfalls_total: u32,
    pub hits_total: u32,
    pub landings_total: u32,
    pub falls_total: u32,
    pub shots_total: u32,
    /// The nearest blast since the last packet, metres; −1 for none.
    pub nearest_blast: f32,
}

fn saturated(count: u32) -> u8 {
    u8::try_from(count).unwrap_or(u8::MAX)
}

impl Packet {
    #[must_use]
    pub fn of(
        sequence: u64,
        reading: &Reading,
        sample: &Sample,
        events: &Events,
        totals: &Totals,
    ) -> Self {
        let tick = u32::try_from(reading.tick).unwrap_or(0);
        Self {
            sequence,
            time: f64::from(tick) / f64::from(TICKS_PER_SECOND),
            tick,
            flags: reading.flags(),
            yaw: sample.yaw,
            pitch: sample.pitch,
            roll: sample.roll,
            yaw_rate: sample.yaw_rate,
            pitch_rate: sample.pitch_rate,
            roll_rate: sample.roll_rate,
            surge: sample.surge,
            sway: sample.sway,
            heave: sample.heave,
            forward: sample.forward,
            right: sample.right,
            up: sample.up,
            speed: sample.speed,
            hud_kph: reading.hud_kph,
            throttle: reading.signed_throttle(),
            legs_heading: reading.legs_heading.rem_euclid(360.0),
            torso_twist: reading.torso_twist,
            heat: reading.heat,
            jump_fuel: reading.jump_fuel,
            tons: reading.tons,
            damage: events.damage,
            hit_side: events.side as u8,
            footfalls: saturated(events.footfalls),
            hits: saturated(events.hits),
            landings: saturated(events.landings),
            footfalls_total: totals.footfalls,
            hits_total: totals.hits,
            landings_total: totals.landings,
            falls_total: totals.falls,
            shots_total: totals.shots,
            nearest_blast: events.nearest_blast.unwrap_or(-1.0),
        }
    }

    #[must_use]
    pub fn encode(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(PACKET_BYTES);
        out.extend_from_slice(&MAGIC);
        out.extend_from_slice(&VERSION.to_le_bytes());
        let length = PACKET_BYTES as u16;
        out.extend_from_slice(&length.to_le_bytes());
        out.extend_from_slice(&self.sequence.to_le_bytes());
        out.extend_from_slice(&self.time.to_le_bytes());
        out.extend_from_slice(&self.tick.to_le_bytes());
        out.extend_from_slice(&self.flags.to_le_bytes());
        for value in self.floats() {
            out.extend_from_slice(&value.to_le_bytes());
        }
        out.extend_from_slice(&[self.hit_side, self.footfalls, self.hits, self.landings]);
        for value in [
            self.footfalls_total,
            self.hits_total,
            self.landings_total,
            self.falls_total,
            self.shots_total,
        ] {
            out.extend_from_slice(&value.to_le_bytes());
        }
        out.extend_from_slice(&self.nearest_blast.to_le_bytes());
        out
    }

    /// The 21 floats from offset 32, in their order.
    fn floats(&self) -> [f32; 21] {
        [
            self.yaw,
            self.pitch,
            self.roll,
            self.yaw_rate,
            self.pitch_rate,
            self.roll_rate,
            self.surge,
            self.sway,
            self.heave,
            self.forward,
            self.right,
            self.up,
            self.speed,
            self.hud_kph,
            self.throttle,
            self.legs_heading,
            self.torso_twist,
            self.heat,
            self.jump_fuel,
            self.tons,
            self.damage,
        ]
    }

    /// **A packet read back**: `None` for another magic, another version or
    /// a short packet. The reference reader; `tools/telemetry/receive.py`
    /// is the same in Python.
    #[must_use]
    #[cfg_attr(not(test), allow(dead_code))]
    pub fn decode(bytes: &[u8]) -> Option<Self> {
        if bytes.len() < PACKET_BYTES || bytes[..4] != MAGIC {
            return None;
        }
        let u16_at = |at: usize| u16::from_le_bytes([bytes[at], bytes[at + 1]]);
        let u32_at = |at: usize| u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap_or([0; 4]));
        let f32_at = |at: usize| f32::from_le_bytes(bytes[at..at + 4].try_into().unwrap_or([0; 4]));
        let u64_at = |at: usize| u64::from_le_bytes(bytes[at..at + 8].try_into().unwrap_or([0; 8]));
        if u16_at(4) != VERSION || usize::from(u16_at(6)) != PACKET_BYTES {
            return None;
        }
        let f = |index: usize| f32_at(32 + 4 * index);
        Some(Self {
            sequence: u64_at(8),
            time: f64::from_bits(u64_at(16)),
            tick: u32_at(24),
            flags: u32_at(28),
            yaw: f(0),
            pitch: f(1),
            roll: f(2),
            yaw_rate: f(3),
            pitch_rate: f(4),
            roll_rate: f(5),
            surge: f(6),
            sway: f(7),
            heave: f(8),
            forward: f(9),
            right: f(10),
            up: f(11),
            speed: f(12),
            hud_kph: f(13),
            throttle: f(14),
            legs_heading: f(15),
            torso_twist: f(16),
            heat: f(17),
            jump_fuel: f(18),
            tons: f(19),
            damage: f(20),
            hit_side: bytes[116],
            footfalls: bytes[117],
            hits: bytes[118],
            landings: bytes[119],
            footfalls_total: u32_at(120),
            hits_total: u32_at(124),
            landings_total: u32_at(128),
            falls_total: u32_at(132),
            shots_total: u32_at(136),
            nearest_blast: f32_at(140),
        })
    }
}

// ---------------------------------------------------------------------------
// SimHub's external sim feed.

/// **The definition built in**, this repository's
/// `tools/simhub/OpenMercs.simdef`: the layout the feed takes where SimHub
/// has none registered or dropped in.
pub const BUILT_IN_SIMDEF: &str = include_str!("../../../tools/simhub/OpenMercs.simdef");
/// The built-in definition's `UniqueId`, which names its registration
/// link (`ExternalSims\Registrations\<id>.simlink`).
pub const UNIQUE_ID: &str = "125d1582-eae7-4e12-8d89-b9000e965e11";
/// The folder SimHub's drop-in definitions go in, under its
/// `ExternalSims\Definitions`.
pub const DROP_IN_FOLDER: &str = "OpenMercs";

/// A SimHub field's binary type, as SimHub's definition editor lists it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Float32,
    Byte,
    UInt16,
}

impl Kind {
    #[must_use]
    pub const fn bytes(self) -> usize {
        match self {
            Self::Float32 => 4,
            Self::Byte => 1,
            Self::UInt16 => 2,
        }
    }
}

/// **The standard fields this build fills**, with their types: the ones a
/// working definition is known to carry (ADR 0202, *The SimHub feed*). A
/// definition naming another is refused: its size is not known here.
#[must_use]
pub fn standard_field(name: &str) -> Option<Kind> {
    Some(match name {
        "YawRateDegreesPerSecond"
        | "PitchRateDegreesPerSecond"
        | "RollRateDegreesPerSecond"
        | "LocalSurgeMs2"
        | "LocalSwayMs2"
        | "LocalHeaveMs2"
        | "LocalVelocityForwardMps"
        | "LocalVelocityLateralMps"
        | "LocalVelocityUpMps"
        | "SpeedKmh"
        | "GroundSpeedKmh"
        | "EngineRpm"
        | "EngineMaxRpm"
        | "Throttle"
        | "SuspensionVelocityFrontLeftMps"
        | "SuspensionVelocityFrontRightMps"
        | "SuspensionVelocityRearLeftMps"
        | "SuspensionVelocityRearRightMps" => Kind::Float32,
        "EngineStarted" | "EngineIgnitionOn" | "FlightIsOnGround" => Kind::Byte,
        "TyreContactSurfaceFrontLeft"
        | "TyreContactSurfaceFrontRight"
        | "TyreContactSurfaceRearLeft"
        | "TyreContactSurfaceRearRight" => Kind::UInt16,
        _ => return None,
    })
}

/// **A SimHub game definition's layout** (`*.simdef`, JSON): the
/// signatures and versions the header carries and the fields in order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Layout {
    pub name: String,
    pub unique_id: String,
    pub game_signature: u32,
    pub telemetry_signature: u32,
    pub major: u16,
    pub minor: u16,
    pub port: Option<u16>,
    pub fields: Vec<(String, Kind)>,
    /// Where it was read from, for the log.
    pub source: String,
}

/// **SimHub's game signature**: the CRC-32 of the definition's
/// `UniqueId`, as its text (reproduced on a definition SimHub wrote).
#[must_use]
pub fn game_signature(unique_id: &str) -> u32 {
    crate::reporting::zip::crc32(unique_id.as_bytes())
}

impl Layout {
    /// A definition's text read. Its `GameSignature` where nonzero, else
    /// [`game_signature`]; its `TelemetrySignature` as it stands, which only
    /// SimHub computes (0 until its editor has saved the definition).
    pub fn parse(text: &str, source: &str) -> Result<Self, String> {
        let text = text.trim_start_matches('\u{feff}');
        let json: serde_json::Value =
            serde_json::from_str(text).map_err(|error| format!("{source}: {error}"))?;
        let unsigned = |value: &serde_json::Value| {
            value
                .as_i64()
                .map(|v| (v & 0xFFFF_FFFF) as u32)
                .or_else(|| value.as_u64().map(|v| (v & 0xFFFF_FFFF) as u32))
        };
        let unique_id = json["UniqueId"]
            .as_str()
            .ok_or_else(|| format!("{source}: no UniqueId"))?
            .to_owned();
        let definition = &json["TelemetryDefinition"];
        let mut fields = Vec::new();
        for field in definition["Fields"]
            .as_array()
            .ok_or_else(|| format!("{source}: no TelemetryDefinition.Fields"))?
        {
            let name = field["FieldType"].as_str().unwrap_or("").to_owned();
            if field["TypeName"].as_str() != Some("StandardField") {
                return Err(format!(
                    "{source}: field {name:?} is not a standard field; this build fills standard fields alone"
                ));
            }
            let kind = standard_field(&name)
                .ok_or_else(|| format!("{source}: field {name:?} is not one this build fills"))?;
            if fields.iter().any(|(n, _)| *n == name) {
                return Err(format!("{source}: field {name:?} twice"));
            }
            fields.push((name, kind));
        }
        let version = |key: &str, default: u16| {
            definition[key]
                .as_u64()
                .and_then(|v| u16::try_from(v).ok())
                .unwrap_or(default)
        };
        let game_signature = unsigned(&json["GameSignature"])
            .filter(|&s| s != 0)
            .unwrap_or_else(|| game_signature(&unique_id));
        Ok(Self {
            name: json["Name"].as_str().unwrap_or("").to_owned(),
            game_signature,
            telemetry_signature: unsigned(&json["TelemetrySignature"]).unwrap_or(0),
            major: version("LayoutMajorVersion", 1),
            minor: version("LayoutMinorVersion", 0),
            port: json["DefaultUDPPort"]
                .as_u64()
                .and_then(|p| u16::try_from(p).ok())
                .filter(|&p| p != 0),
            unique_id,
            fields,
            source: source.to_owned(),
        })
    }

    /// The feed's packet length.
    #[must_use]
    pub fn packet_bytes(&self) -> usize {
        SIMHUB_HEADER_BYTES
            + self
                .fields
                .iter()
                .map(|(_, kind)| kind.bytes())
                .sum::<usize>()
    }
}

/// SimHub's `ExternalSims` folder in this user's local app data.
fn external_sims() -> Option<PathBuf> {
    std::env::var_os("LOCALAPPDATA")
        .map(|local| PathBuf::from(local).join("SimHub").join("ExternalSims"))
}

/// **The definition to lay the feed out by**: `MERCS_TELEMETRY_SIMDEF`'s
/// file; else the file SimHub's registration link for [`UNIQUE_ID`] names
/// (`Registrations\<id>.simlink`, or `.shlink`, as SimHub's manual spells
/// it once); else the drop-in (`Definitions\OpenMercs\OpenMercs.simdef`);
/// else [`BUILT_IN_SIMDEF`].
pub fn find_layout() -> Result<Layout, String> {
    let read = |path: &std::path::Path| {
        std::fs::read_to_string(path)
            .map_err(|error| format!("{}: {error}", path.display()))
            .and_then(|text| Layout::parse(&text, &path.display().to_string()))
    };
    if let Some(path) = std::env::var_os(SIMDEF_LEVER).filter(|p| !p.is_empty()) {
        return read(std::path::Path::new(&path));
    }
    if let Some(sims) = external_sims() {
        for extension in ["simlink", "shlink"] {
            let link = sims
                .join("Registrations")
                .join(format!("{UNIQUE_ID}.{extension}"));
            if let Ok(text) = std::fs::read_to_string(&link) {
                let named = text.trim_start_matches('\u{feff}').trim().trim_matches('"');
                return read(std::path::Path::new(named));
            }
        }
        let dropped = sims
            .join("Definitions")
            .join(DROP_IN_FOLDER)
            .join(format!("{DROP_IN_FOLDER}.simdef"));
        if dropped.is_file() {
            return read(&dropped);
        }
    }
    Layout::parse(BUILT_IN_SIMDEF, "the built-in OpenMercs.simdef")
}

/// **The haptic pulses** SimHub's suspension fields carry: a footfall on
/// every corner, sized by the Mech's tons; a blow on its side's two (the
/// centre's on all four), sized by its damage; a landing and a fall on all
/// four. Each decays over [`PULSE_SECONDS`] of the simulation's time.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Haptics {
    /// Front left, front right, rear left, rear right, m/s.
    pub corners: [f32; 4],
}

/// A pulse's decay, simulation seconds to `1/e`.
pub const PULSE_SECONDS: f32 = 0.08;
/// A 100-ton Mech's footfall, m/s.
pub const FOOTFALL_PULSE: f32 = 1.0;
/// A full blow's pulse, m/s, and the damage that is full.
pub const HIT_PULSE: f32 = 1.5;
pub const FULL_HIT_POINTS: f32 = 20.0;
/// A landing's and a fall's.
pub const LANDING_PULSE: f32 = 2.0;
pub const FALL_PULSE: f32 = 2.5;

impl Haptics {
    pub fn step(&mut self, running: bool, seconds: f32, tons: f32, events: &Events, fell: bool) {
        if !running {
            self.corners = [0.0; 4];
            return;
        }
        let decay = (-seconds / PULSE_SECONDS).exp();
        for corner in &mut self.corners {
            *corner *= decay;
        }
        let mut raise = |corners: &[usize], size: f32| {
            for &c in corners {
                self.corners[c] = self.corners[c].max(size);
            }
        };
        if events.footfalls > 0 {
            raise(&[0, 1, 2, 3], FOOTFALL_PULSE * tons / 100.0);
        }
        if events.damage > 0.0 {
            let size = HIT_PULSE * (events.damage / FULL_HIT_POINTS).clamp(0.1, 1.0);
            match events.side {
                Side::Left => raise(&[0, 2], size),
                Side::Right => raise(&[1, 3], size),
                Side::Centre | Side::None => raise(&[0, 1, 2, 3], size),
            }
        }
        if events.landings > 0 {
            raise(&[0, 1, 2, 3], LANDING_PULSE);
        }
        if fell {
            raise(&[0, 1, 2, 3], FALL_PULSE);
        }
    }
}

/// The engine's stand-in for SimHub's engine effects: the drive's share
/// from idle to the top, the top while the jets fire, none shut down.
pub const IDLE_RPM: f32 = 1000.0;
pub const MAX_RPM: f32 = 8000.0;

fn engine_rpm(reading: &Reading) -> f32 {
    if !reading.powered() {
        0.0
    } else if reading.jets_firing {
        MAX_RPM
    } else {
        IDLE_RPM + (MAX_RPM - IDLE_RPM) * reading.throttle.clamp(0.0, 1.0)
    }
}

/// **A standard field's value**, before its type.
fn simhub_value(name: &str, reading: &Reading, sample: &Sample, haptics: &Haptics) -> f32 {
    let flag = |on: bool| if on { 1.0 } else { 0.0 };
    match name {
        "YawRateDegreesPerSecond" => sample.yaw_rate,
        "PitchRateDegreesPerSecond" => sample.pitch_rate,
        "RollRateDegreesPerSecond" => sample.roll_rate,
        "LocalSurgeMs2" => sample.surge,
        "LocalSwayMs2" => sample.sway,
        "LocalHeaveMs2" => sample.heave,
        "LocalVelocityForwardMps" => sample.forward,
        "LocalVelocityLateralMps" => sample.right,
        "LocalVelocityUpMps" => sample.up,
        "SpeedKmh" | "GroundSpeedKmh" => sample.speed * 3.6,
        "EngineRpm" => engine_rpm(reading),
        "EngineMaxRpm" => MAX_RPM,
        "Throttle" => reading.throttle.clamp(0.0, 1.0),
        "EngineStarted" | "EngineIgnitionOn" => flag(reading.powered()),
        "FlightIsOnGround" => flag(reading.supported),
        "SuspensionVelocityFrontLeftMps" => haptics.corners[0],
        "SuspensionVelocityFrontRightMps" => haptics.corners[1],
        "SuspensionVelocityRearLeftMps" => haptics.corners[2],
        "SuspensionVelocityRearRightMps" => haptics.corners[3],
        _ => 0.0,
    }
}

/// **The feed's per-run state**: who sends (fixed for the process, as
/// SimHub's demo sender keeps its emitter), the packet count, and the
/// session: one a flight, renewed when the simulation's step goes back (a
/// new mission, or the same one restarted), not when a pause ends.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Feed {
    pub emitter: u64,
    pub session: u64,
    pub counter: u64,
    /// SimHub's `PhysicsDiscontinuityCounter`: raised when the motion jumps
    /// in a way a rig should not follow. Nothing in a flight counts as one
    /// yet (a net game's respawn would), so it stays 0.
    pub discontinuities: u32,
    last_tick: Option<i32>,
}

/// A random 64-bit number, never 0: the standard library's per-process
/// hash keys over the clock.
fn random_u64() -> u64 {
    use std::hash::{BuildHasher, Hasher};
    let mut hasher = std::collections::hash_map::RandomState::new().build_hasher();
    hasher.write_u128(
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos()),
    );
    hasher.finish().max(1)
}

impl Default for Feed {
    fn default() -> Self {
        Self {
            emitter: random_u64(),
            session: random_u64(),
            counter: 0,
            discontinuities: 0,
            last_tick: None,
        }
    }
}

impl Feed {
    /// **One packet of SimHub's feed**: the header as SimHub lays it (its
    /// `ExternalSims.Fields.TelemetryHeader`, sequential and packed, read
    /// from SimHub 9.13.5's own assembly: ADR 0202), then the definition's
    /// fields in its order. The session runs for the whole flight; a pause
    /// or the menu is `IsSessionPaused` with the pilot not in control.
    pub fn encode(
        &mut self,
        layout: &Layout,
        reading: &Reading,
        sample: &Sample,
        haptics: &Haptics,
    ) -> Vec<u8> {
        if self.last_tick.is_some_and(|last| reading.tick < last) {
            self.session = random_u64();
        }
        self.last_tick = Some(reading.tick);
        let mut out = Vec::with_capacity(layout.packet_bytes());
        out.extend_from_slice(&layout.game_signature.to_le_bytes());
        out.extend_from_slice(&layout.telemetry_signature.to_le_bytes());
        out.extend_from_slice(&layout.major.to_le_bytes());
        out.extend_from_slice(&layout.minor.to_le_bytes());
        out.extend_from_slice(&self.emitter.to_le_bytes());
        // PacketId.
        out.push(0);
        out.extend_from_slice(&self.counter.to_le_bytes());
        // IsSessionRunning, IsSessionPaused.
        out.extend_from_slice(&[1, u8::from(!reading.running)]);
        out.extend_from_slice(&self.session.to_le_bytes());
        // IsReplay, IsUserInControl, IsAIInControl, IsSpectator.
        out.extend_from_slice(&[0, u8::from(reading.running), 0, 0]);
        let seconds =
            f64::from(u32::try_from(reading.tick).unwrap_or(0)) / f64::from(TICKS_PER_SECOND);
        out.extend_from_slice(&seconds.to_le_bytes());
        out.extend_from_slice(&self.discontinuities.to_le_bytes());
        for (name, kind) in &layout.fields {
            let value = simhub_value(name, reading, sample, haptics);
            match kind {
                Kind::Float32 => out.extend_from_slice(&value.to_le_bytes()),
                Kind::Byte => out.push(value.clamp(0.0, 255.0) as u8),
                Kind::UInt16 => {
                    out.extend_from_slice(&(value.clamp(0.0, 65535.0) as u16).to_le_bytes())
                }
            }
        }
        self.counter += 1;
        out
    }
}

// ---------------------------------------------------------------------------
// The sender.

/// What goes out.
#[derive(Debug)]
enum Out {
    OpenMercs,
    SimHub(Box<Layout>, Feed),
}

/// **The flight's telemetry sender**: one packet a call to [`Self::frame`].
#[derive(Debug)]
pub struct Telemetry {
    socket: UdpSocket,
    target: SocketAddr,
    out: Out,
    motion: Motion,
    totals: Totals,
    haptics: Haptics,
    sequence: u64,
    /// The last tick whose blows were read.
    hits_seen: i32,
    was_falling: bool,
    sent: u64,
    failed: u64,
}

impl Telemetry {
    /// **The flight's sender**, where the row or the levers ask for one,
    /// said in one line; an error said and nothing sent.
    #[must_use]
    pub fn open(row: TelemetryOutput) -> Option<Self> {
        let lever = std::env::var(LEVER).ok();
        let format = std::env::var(FORMAT_LEVER).ok();
        let target = match target(row, lever.as_deref(), format.as_deref()) {
            Ok(Some(target)) => target,
            Ok(None) => return None,
            Err(error) => {
                eprintln!("telemetry: {error}; nothing is sent");
                return None;
            }
        };
        match Self::to(target) {
            Ok(sender) => {
                println!("telemetry: {}", sender.describe());
                if let Out::SimHub(layout, _) = &sender.out
                    && layout.telemetry_signature == 0
                {
                    println!(
                        "telemetry: the definition's TelemetrySignature is 0, which SimHub refuses; save the definition once in SimHub's editor (docs/telemetry.md)"
                    );
                }
                Some(sender)
            }
            Err(error) => {
                eprintln!("telemetry: {error}; nothing is sent");
                None
            }
        }
    }

    /// A sender to `target`, its socket bound by [`local_for`].
    pub fn to(target: Target) -> Result<Self, String> {
        let out = match target.format {
            Format::OpenMercs => Out::OpenMercs,
            Format::SimHub => Out::SimHub(Box::new(find_layout()?), Feed::default()),
        };
        let port = match &out {
            Out::SimHub(layout, _) => layout.port.unwrap_or(DEFAULT_PORT),
            Out::OpenMercs => DEFAULT_PORT,
        };
        let address = target
            .address
            .unwrap_or(SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), port));
        let socket = UdpSocket::bind(local_for(address))
            .and_then(|socket| {
                socket.connect(address)?;
                socket.set_nonblocking(true)?;
                Ok(socket)
            })
            .map_err(|error| format!("a socket to {address}: {error}"))?;
        Ok(Self {
            socket,
            target: address,
            out,
            motion: Motion {
                legs: std::env::var(FRAME_LEVER)
                    .is_ok_and(|v| v.trim().eq_ignore_ascii_case("legs")),
                ..Motion::default()
            },
            totals: Totals::default(),
            haptics: Haptics::default(),
            sequence: 0,
            hits_seen: i32::MIN,
            was_falling: false,
            sent: 0,
            failed: 0,
        })
    }

    /// The run's line: what goes where, from where.
    #[must_use]
    pub fn describe(&self) -> String {
        let from = self
            .socket
            .local_addr()
            .map_or_else(|_| "?".to_owned(), |a| a.to_string());
        let frame = if self.motion.legs {
            "legs'"
        } else {
            "cockpit's"
        };
        match &self.out {
            Out::OpenMercs => format!(
                "openmercs packets, version {VERSION}, {PACKET_BYTES} bytes, to {} from {from}, one a frame, in the {} frame",
                self.target, frame
            ),
            Out::SimHub(layout, _) => format!(
                "SimHub feed for {:?} (id {}, {} fields, {} bytes; GameSignature {:#010x}, TelemetrySignature {:#010x}, layout {}.{}; {}) to {} from {from}, one a frame, in the {} frame",
                layout.name,
                layout.unique_id,
                layout.fields.len(),
                layout.packet_bytes(),
                layout.game_signature,
                layout.telemetry_signature,
                layout.major,
                layout.minor,
                layout.source,
                self.target,
                frame
            ),
        }
    }

    /// **A presented frame's packet**: `client`'s flight read, with the
    /// rumble's cues its steps raised since the last call (`cues`) and its
    /// blows since the last tick read.
    pub fn frame(&mut self, client: &crate::Client, running: bool, cockpit: bool, cues: &[Cue]) {
        let reading = Reading::of(client, running, cockpit);
        let mut events = Events::default();
        events.add_cues(cues);
        if reading.tick < self.hits_seen {
            self.hits_seen = i32::MIN;
        }
        for (tick, hit) in client.player_hits.borrow().iter() {
            if *tick > self.hits_seen {
                events.add_hit(hit.damage, hit.section);
            }
        }
        self.hits_seen = reading.tick;
        self.send(&reading, &events);
    }

    /// One packet from a reading and its events.
    pub fn send(&mut self, reading: &Reading, events: &Events) {
        let sample = self.motion.sample(reading);
        let fell = reading.falling && !self.was_falling;
        self.was_falling = reading.falling;
        self.totals.footfalls += events.footfalls;
        self.totals.hits += events.hits;
        self.totals.landings += events.landings;
        self.totals.shots += events.shots;
        self.totals.falls += u32::from(fell);
        self.haptics
            .step(reading.running, sample.seconds, reading.tons, events, fell);
        let bytes = match &mut self.out {
            Out::OpenMercs => {
                Packet::of(self.sequence, reading, &sample, events, &self.totals).encode()
            }
            Out::SimHub(layout, feed) => feed.encode(layout, reading, &sample, &self.haptics),
        };
        self.sequence += 1;
        match self.socket.send(&bytes) {
            Ok(_) => self.sent += 1,
            Err(error) => {
                if self.failed == 0 {
                    eprintln!("telemetry: a packet to {} not sent: {error}", self.target);
                }
                self.failed += 1;
            }
        }
    }
}

impl Drop for Telemetry {
    fn drop(&mut self) {
        println!(
            "telemetry: {} packets sent to {}, {} not; footfalls {}, hits {}, landings {}, falls {}, shots {}",
            self.sent,
            self.target,
            self.failed,
            self.totals.footfalls,
            self.totals.hits,
            self.totals.landings,
            self.totals.falls,
            self.totals.shots
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_levers_pick_the_target_over_the_row() {
        use TelemetryOutput as Row;
        assert_eq!(target(Row::Off, None, None), Ok(None));
        assert_eq!(target(Row::SimHub, Some("off"), None), Ok(None));
        assert_eq!(
            target(Row::SimHub, None, None),
            Ok(Some(Target {
                address: None,
                format: Format::SimHub
            }))
        );
        assert_eq!(
            target(Row::Off, Some("on"), None),
            Ok(Some(Target {
                address: None,
                format: Format::OpenMercs
            }))
        );
        let lan: SocketAddr = "192.0.2.7:20777".parse().unwrap();
        assert_eq!(
            target(Row::OpenMercs, Some("192.0.2.7:20777"), Some("simhub")),
            Ok(Some(Target {
                address: Some(lan),
                format: Format::SimHub
            }))
        );
        assert_eq!(
            target(Row::Off, Some("47161"), None)
                .unwrap()
                .unwrap()
                .address,
            Some("127.0.0.1:47161".parse().unwrap())
        );
        assert!(target(Row::Off, Some("on"), Some("dbox")).is_err());
        assert!(target(Row::Off, Some("127.0.0.1:0"), None).is_err());
    }

    #[test]
    fn the_socket_binds_the_loopback_for_the_loopback() {
        let local = local_for("127.0.0.1:47160".parse().unwrap());
        assert_eq!(local, "127.0.0.1:0".parse().unwrap());
        assert_eq!(
            local_for("[::1]:47160".parse().unwrap()),
            "[::1]:0".parse().unwrap()
        );
        assert_eq!(
            local_for("192.0.2.7:47160".parse().unwrap()),
            "0.0.0.0:0".parse().unwrap()
        );
    }

    fn walking(tick: i32, heading: f32, velocity: [f32; 3]) -> Reading {
        Reading {
            tick,
            running: true,
            cockpit: true,
            legs_heading: heading,
            velocity,
            supported: true,
            throttle: 1.0,
            tons: 65.0,
            jump_fuel: -1.0,
            ..Reading::default()
        }
    }

    #[test]
    fn a_right_turn_reads_a_right_yaw_and_a_pull_to_the_right() {
        let mut motion = Motion::default();
        // Heading 0 faces +Z; three steps on, the heading has risen a
        // degree and the velocity has swung toward +X with it.
        let speed = 10.0;
        motion.sample(&walking(0, 0.0, [0.0, 0.0, speed]));
        let turned = 1.0_f32.to_radians();
        let sample = motion.sample(&walking(
            3,
            1.0,
            [speed * turned.sin(), 0.0, speed * turned.cos()],
        ));
        assert!((sample.yaw_rate - 181.0 / 3.0).abs() < 0.01, "{sample:?}");
        assert!(sample.sway > 0.0, "{sample:?}");
        assert!(sample.surge.abs() < sample.sway * 0.05, "{sample:?}");
        // 10 units a step is 18.1 m/s, all of it ahead.
        assert!((sample.forward - 18.1).abs() < 0.01, "{sample:?}");
        assert!(sample.right.abs() < 0.01, "{sample:?}");
        // No step between: held; not running: none.
        let held = motion.sample(&walking(
            3,
            1.0,
            [speed * turned.sin(), 0.0, speed * turned.cos()],
        ));
        assert_eq!(held.yaw_rate, sample.yaw_rate);
        let mut paused = walking(4, 1.0, [0.0; 3]);
        paused.running = false;
        assert_eq!(motion.sample(&paused).surge, 0.0);
    }

    #[test]
    fn the_torso_twist_turns_the_frame_and_a_jump_heaves() {
        let mut motion = Motion::default();
        let mut twisted = walking(0, 0.0, [0.0, 0.0, 10.0]);
        twisted.torso_twist = 90.0;
        let sample = motion.sample(&twisted);
        // Walking ahead with the torso turned right: the pilot moves to
        // his left.
        assert!((sample.right + 18.1).abs() < 0.01, "{sample:?}");
        assert!((sample.yaw - 90.0).abs() < 1e-4);
        let mut up = twisted;
        up.tick = 1;
        up.velocity = [0.0, 1.0, 10.0];
        let sample = motion.sample(&up);
        // A unit a step gained in one step is 327 m/s², held at the bound.
        assert_eq!(sample.heave, ACCELERATION_BOUND);
    }

    #[test]
    fn the_packet_reads_back_at_its_documented_offsets() {
        let mut events = Events::default();
        events.add_cues(&[
            Cue::Footfall { tons: 65.0 },
            Cue::Footfall { tons: 65.0 },
            Cue::Landing,
            Cue::Blast { metres: 40.0 },
            Cue::Blast { metres: 12.5 },
        ]);
        events.add_hit(3.0, 4);
        events.add_hit(9.0, 5);
        let reading = Reading {
            jets_firing: true,
            has_jets: true,
            reverse: true,
            ..walking(362, 270.0, [1.0, 2.0, 3.0])
        };
        let mut motion = Motion::default();
        let sample = motion.sample(&reading);
        let totals = Totals {
            footfalls: 7,
            hits: 2,
            landings: 1,
            falls: 0,
            shots: 5,
        };
        let packet = Packet::of(41, &reading, &sample, &events, &totals);
        let bytes = packet.encode();
        assert_eq!(bytes.len(), PACKET_BYTES);
        assert_eq!(&bytes[..4], b"OMTL");
        assert_eq!(u64::from_le_bytes(bytes[8..16].try_into().unwrap()), 41);
        assert_eq!(f64::from_le_bytes(bytes[16..24].try_into().unwrap()), 2.0);
        let f32_at = |at: usize| f32::from_le_bytes(bytes[at..at + 4].try_into().unwrap());
        assert_eq!(f32_at(32), 270.0);
        assert_eq!(f32_at(68), sample.forward);
        assert_eq!(f32_at(88), -1.0);
        assert_eq!(f32_at(108), 65.0);
        assert_eq!(f32_at(112), 12.0);
        assert_eq!(bytes[116], Side::Right as u8);
        assert_eq!(bytes[117], 2);
        assert_eq!(f32_at(140), 12.5);
        let flags = u32::from_le_bytes(bytes[28..32].try_into().unwrap());
        assert_eq!(
            flags,
            flags::RUNNING
                | flags::ON_GROUND
                | flags::JETS
                | flags::COCKPIT
                | flags::REVERSE
                | flags::HAS_JETS
        );
        assert_eq!(Packet::decode(&bytes), Some(packet));
        assert_eq!(Packet::decode(&bytes[..PACKET_BYTES - 1]), None);
    }

    #[test]
    fn the_built_in_definition_lays_out_the_feed() {
        let layout = Layout::parse(BUILT_IN_SIMDEF, "built in").unwrap();
        assert_eq!(layout.unique_id, UNIQUE_ID);
        assert_eq!(layout.port, Some(DEFAULT_PORT));
        assert_eq!(layout.game_signature, game_signature(UNIQUE_ID));
        assert_eq!(layout.fields.len(), 19);
        assert_eq!(layout.packet_bytes(), SIMHUB_HEADER_BYTES + 17 * 4 + 2);
        // SimHub's game signature is the CRC-32 of the id: a definition it
        // wrote (ADR 0202's source) says 0x450BC1A7 for this one.
        assert_eq!(
            game_signature("2f10c0be-479b-4b35-8671-a1b16ce4b874"),
            0x450B_C1A7
        );
        let mut feed = Feed::default();
        let reading = walking(181, 0.0, [0.0, 0.0, 10.0]);
        let sample = Motion::default().sample(&reading);
        let bytes = feed.encode(&layout, &reading, &sample, &Haptics::default());
        assert_eq!(bytes.len(), layout.packet_bytes());
        assert_eq!(
            u32::from_le_bytes(bytes[..4].try_into().unwrap()),
            layout.game_signature
        );
        // SimHub's TelemetryHeader: IsSessionRunning 29, IsSessionPaused 30,
        // IsReplay 39, IsUserInControl 40, IsAIInControl 41, IsSpectator 42.
        assert_eq!(&bytes[29..31], &[1, 0], "a session running, not paused");
        assert_eq!(&bytes[39..43], &[0, 1, 0, 0], "the pilot in control");
        assert_eq!(f64::from_le_bytes(bytes[43..51].try_into().unwrap()), 1.0);
        assert_eq!(u32::from_le_bytes(bytes[51..55].try_into().unwrap()), 0);
        // The seventh field, ahead, is the speed in m/s.
        let forward = f32::from_le_bytes(bytes[55 + 24..55 + 28].try_into().unwrap());
        assert!((forward - 18.1).abs() < 0.01);
        assert_eq!(bytes[55 + 36], 1, "on the ground");
        assert_eq!(feed.counter, 1);
        let session = |bytes: &[u8]| u64::from_le_bytes(bytes[31..39].try_into().unwrap());
        let first = session(&bytes);

        // Paused or under the menu: the same session, paused, out of the
        // pilot's hands; and running again, the same session still.
        let paused = Reading {
            running: false,
            ..reading
        };
        let bytes = feed.encode(&layout, &paused, &sample, &Haptics::default());
        assert_eq!(&bytes[29..31], &[1, 1]);
        assert_eq!(&bytes[39..43], &[0, 0, 0, 0]);
        assert_eq!(session(&bytes), first);
        let bytes = feed.encode(&layout, &reading, &sample, &Haptics::default());
        assert_eq!(session(&bytes), first, "a pause is not a new session");

        // A new mission (the step goes back): a new session.
        let again = walking(1, 0.0, [0.0, 0.0, 10.0]);
        let bytes = feed.encode(&layout, &again, &sample, &Haptics::default());
        assert_ne!(session(&bytes), first);
        assert_eq!(feed.counter, 4);
    }

    /// **The signature SimHub writes for the shipped fields**: the owner's
    /// SimHub 9.13.5 saved this definition's 19 fields with 0x6647B22D
    /// (`%LOCALAPPDATA%\SimHub\ExternalSims\Definitions\OpenMercs`,
    /// 2026-11-14), so the shipped copy carries it and a game without the
    /// saved file still sends what SimHub expects.
    #[test]
    fn the_built_in_definition_carries_simhubs_signature() {
        let layout = Layout::parse(BUILT_IN_SIMDEF, "built in").unwrap();
        assert_eq!(layout.telemetry_signature, 0x6647_B22D);
    }

    /// **The process SimHub watches for**, in the shape SimHub reads: each
    /// entry of `DetectionProcesses` is an `ExternalSimProcessDetection`
    /// (`SimHub.Plugins.dll` 9.13.5: `ProcessName`, `FileChecks`), the name
    /// without `.exe` as SimHub's own entries write it. A bare string there
    /// stopped SimHub opening the definition (the owner, checklist 23: "Error
    /// converting value \"mercs-client\" to type
    /// 'SimHub.Plugins.ExternalSims.ExternalSimProcessDetection'").
    #[test]
    fn the_built_in_definition_names_the_process_as_simhub_reads_it() {
        let json: serde_json::Value = serde_json::from_str(BUILT_IN_SIMDEF).unwrap();
        let processes = json["DetectionProcesses"].as_array().unwrap();
        assert_eq!(processes.len(), 1);
        let entry = processes[0].as_object().unwrap();
        assert_eq!(entry["ProcessName"], "mercs-client");
        assert!(entry["FileChecks"].as_array().unwrap().is_empty());
        let mut keys: Vec<&str> = entry.keys().map(String::as_str).collect();
        keys.sort_unstable();
        assert_eq!(keys, ["FileChecks", "ProcessName"]);
    }

    #[test]
    fn a_definition_with_a_field_unknown_here_is_refused() {
        let text = BUILT_IN_SIMDEF.replace("\"Throttle\"", "\"Brake\"");
        assert!(
            Layout::parse(&text, "edited")
                .unwrap_err()
                .contains("Brake")
        );
        let text = BUILT_IN_SIMDEF.replace(
            "\"TelemetrySignature\": 1715974701",
            "\"TelemetrySignature\": 3302911901",
        );
        assert_eq!(
            Layout::parse(&text, "saved").unwrap().telemetry_signature,
            3_302_911_901
        );
    }

    #[test]
    fn a_splash_adds_damage_but_no_blow_and_the_legs_frame_drops_the_twist() {
        let mut events = Events::default();
        events.add_hit(0.004, 3);
        events.add_hit(7.0, 1);
        events.add_hit(0.01, 5);
        assert_eq!((events.hits, events.side), (1, Side::Left));
        assert!((events.damage - 7.014).abs() < 1e-5);
        let mut motion = Motion {
            legs: true,
            ..Motion::default()
        };
        let mut twisted = walking(0, 10.0, [0.0, 0.0, 10.0]);
        twisted.torso_twist = 90.0;
        assert_eq!(motion.sample(&twisted).yaw, 10.0);
        twisted.tick = 3;
        twisted.torso_twist = 60.0;
        assert_eq!(motion.sample(&twisted).yaw_rate, 0.0);
    }

    #[test]
    fn footfalls_and_blows_pulse_the_corners() {
        let mut haptics = Haptics::default();
        let mut events = Events::default();
        events.add_cues(&[Cue::Footfall { tons: 50.0 }]);
        haptics.step(true, 3.0 / 181.0, 50.0, &events, false);
        assert_eq!(haptics.corners, [0.5; 4]);
        let mut events = Events::default();
        events.add_hit(20.0, 1);
        haptics.step(true, 0.08, 50.0, &events, false);
        assert_eq!(haptics.corners[0], HIT_PULSE);
        assert!((haptics.corners[1] - 0.5 / std::f32::consts::E).abs() < 1e-4);
        haptics.step(false, 0.0, 50.0, &Events::default(), false);
        assert_eq!(haptics.corners, [0.0; 4]);
    }

    #[test]
    fn packets_reach_a_receiver_on_the_loopback() {
        let receiver = UdpSocket::bind("127.0.0.1:0").unwrap();
        receiver
            .set_read_timeout(Some(std::time::Duration::from_secs(5)))
            .unwrap();
        let address = receiver.local_addr().unwrap();
        let mut sender = Telemetry::to(Target {
            address: Some(address),
            format: Format::OpenMercs,
        })
        .unwrap();
        assert!(sender.socket.local_addr().unwrap().ip().is_loopback());
        let mut events = Events::default();
        events.add_cues(&[Cue::Footfall { tons: 65.0 }]);
        sender.send(&walking(3, 0.0, [0.0, 0.0, 5.0]), &events);
        sender.send(&walking(6, 2.0, [0.0, 0.0, 6.0]), &Events::default());
        let mut buffer = [0; 512];
        let length = receiver.recv(&mut buffer).unwrap();
        let first = Packet::decode(&buffer[..length]).unwrap();
        let length = receiver.recv(&mut buffer).unwrap();
        let second = Packet::decode(&buffer[..length]).unwrap();
        assert_eq!((first.sequence, second.sequence), (0, 1));
        assert_eq!((first.footfalls, second.footfalls_total), (1, 1));
        assert!(second.yaw_rate > 0.0 && second.surge > 0.0, "{second:?}");
        assert_eq!(sender.sent, 2);
    }
}
