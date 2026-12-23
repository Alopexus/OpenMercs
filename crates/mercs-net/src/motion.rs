//! **A pilot's own Mech's movement state, exact** (protocol 3; ADR 0112,
//! *Prediction and reconciliation*).
//!
//! The client predicts its own Mech with the simulation's own step and
//! reconciles with the server's state at each snapshot's tick: when its
//! prediction for that tick differs, it takes this state and replays its
//! unacknowledged inputs on top. [`OwnMotion`] mirrors every field of
//! `mercs_sim::mech::MechState` that the movement step reads and writes
//! (the mapping is the predictor's crate, `mercs-netclient`), and travels
//! inside [`crate::msg::OwnStatus`], to the Mech's own pilot alone.
//!
//! **The floats travel as their bits**, as input does (decision 4): a
//! rounded state would put every replay a rounding away from the server's,
//! and the prediction could never agree with it exactly. Each float is a
//! two-bit code for `+0`, `+1` or the value it most often equals (the
//! position for the integrated position, the target for a ramp's current,
//! the heading for the step before's), or else its 32 bits; each integer is
//! a signed variable-length number, a tick as its distance back from the
//! Mech's own.
//!
//! **Against a baseline** (protocol 5, [`OwnMotion::write_delta`]): the
//! state the client acknowledged with the snapshot the view is encoded
//! against. A float is a two-bit code for the baseline's bits, the value it
//! most often equals now (as above; `+0` where it has none), the
//! difference of its bits from the baseline's as a signed variable-length
//! number (a coordinate that moved a few hundred units in the last bits of
//! its mantissa), or its 32 bits; an integer a bit for the baseline's,
//! else its difference from it; each optional field and the flags a bit for
//! the baseline's, else in full. Still exact: the client's copy is the
//! server's, bit for bit.

use crate::bits::{BitError, BitReader, BitWriter};

/// One of the Mech's four ramps (throttle, the legs' yaw, torso pan and
/// tilt): the tick it was last wound, its target and where it stands.
#[derive(Debug, Clone, Copy, Default)]
pub struct MotionRamp {
    pub last_tick: i32,
    pub target: f32,
    pub current: f32,
}

/// A topple in progress: its angle and rate (fixed point) and whether it
/// is down.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct MotionFall {
    pub angle: i32,
    pub rate: i32,
    pub down: bool,
}

/// **A pilot's MASC and where his walk cycle stands** (protocol 32, `RULE`
/// 147, ADR 0319): the switch, a press the reactor has yet to take, and the
/// cycle's phase, field for field (`mercs_sim::animation::GaitPhase`), since
/// the drive is pushed on two keys of the stride's six. The malfunction's
/// roll is the server's, so the time of the last one does not travel.
///
/// **And its gauge** (protocol 33, `RULE` 148, ADR 0320), which a client
/// steps as the server does. That rule does not read the stride, so under it
/// the cycle's fields stand at nothing; the damage the gauge costs is the
/// server's, told with the rest of the Mech's damage.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct MotionMasc {
    pub engaged: bool,
    pub requested: bool,
    /// The key the cycle stands on (`-1` none) and the ticks left of it.
    pub key: i32,
    pub ticks_left: i32,
    pub active: bool,
    /// The gait reached and the gait asked for.
    pub gait: i32,
    pub requested_gait: i32,
    /// The tempo asked for, `0..=3`, and a key's length under it.
    pub rate: u8,
    pub key_ticks: i32,
    /// The gauge, `mercs_sim::masc::MascState::charge`.
    pub charge: i32,
    /// Ticks until the key is taken again after MASC switched itself off
    /// (`mercs_sim::masc::MascState::held_off`), one byte at rest.
    pub held_off: i32,
}

impl MotionMasc {
    /// Everything but the key, the ticks left of it and the gauge, which
    /// move on every tick; the rest of a stride's fields seldom do.
    fn slow(&self) -> Self {
        Self {
            key: 0,
            ticks_left: 0,
            charge: 0,
            held_off: 0,
            ..*self
        }
    }

    fn write(&self, w: &mut BitWriter, base: Option<&Self>) {
        let same = base.is_some_and(|base| base.slow() == self.slow());
        w.write_bool(same);
        if !same {
            for on in [self.engaged, self.requested, self.active] {
                w.write_bool(on);
            }
            w.write_var_signed(i64::from(self.gait));
            w.write_var_signed(i64::from(self.requested_gait));
            w.write_bits(u64::from(self.rate), 2);
            w.write_var_signed(i64::from(self.key_ticks));
        }
        w.write_var_signed(i64::from(self.key));
        w.write_var_signed(i64::from(self.ticks_left));
        w.write_var_signed(i64::from(self.charge) - base.map_or(0, |b| i64::from(b.charge)));
        w.write_var_signed(i64::from(self.held_off));
    }

    fn read(r: &mut BitReader, base: Option<&Self>) -> Result<Self, BitError> {
        let mut read = if r.read_bool()? {
            *base.ok_or(BitError::Invalid)?
        } else {
            let mut on = || r.read_bool();
            let (engaged, requested, active) = (on()?, on()?, on()?);
            Self {
                engaged,
                requested,
                active,
                gait: read_i32(r)?,
                requested_gait: read_i32(r)?,
                rate: r.read_bits(2)? as u8,
                key_ticks: read_i32(r)?,
                ..Self::default()
            }
        };
        read.key = read_i32(r)?;
        read.ticks_left = read_i32(r)?;
        read.charge = i32::try_from(
            base.map_or(0, |b| i64::from(b.charge))
                .checked_add(r.read_var_signed()?)
                .ok_or(BitError::Invalid)?,
        )
        .map_err(|_| BitError::Invalid)?;
        read.held_off = read_i32(r)?;
        Ok(read)
    }

    /// An optional one against the baseline's: a flag, then the record.
    fn write_opt(now: Option<&Self>, base: Option<&Self>, w: &mut BitWriter) {
        w.write_bool(now.is_some());
        if let Some(now) = now {
            now.write(w, base);
        }
    }

    fn read_opt(base: Option<&Self>, r: &mut BitReader) -> Result<Option<Self>, BitError> {
        Ok(if r.read_bool()? {
            Some(Self::read(r, base)?)
        } else {
            None
        })
    }
}

/// **A pilot's own Mech's movement state**: what the simulation's movement
/// step reads and writes, field for field. Equality is bit for bit.
#[derive(Debug, Clone, Copy, Default)]
pub struct OwnMotion {
    /// The Mech's own update count, the ramps' clock.
    pub ticks: i32,
    pub position: [f32; 3],
    /// Where the step's integration put it before the ground settled it,
    /// which the collision sweep reads.
    pub integrated: [f32; 3],
    pub velocity: [f32; 3],
    /// The legs' heading, and the step before's, in degrees.
    pub heading: f32,
    pub previous_heading: f32,
    /// The topple's pitch, in degrees.
    pub pitch: f32,
    /// Throttle, legs' yaw, torso pan, torso tilt.
    pub ramps: [MotionRamp; 4],
    pub throttle_band: i32,
    pub movement_mode: i32,
    pub fall: Option<MotionFall>,
    pub jump_fuel: i32,
    pub jump_fuel_before: i32,
    pub jump_recovery_remainder: i32,
    pub jump_acceleration: f32,
    /// The lifecycle (`PowerState`) and its timer.
    pub power_state: i32,
    pub power_timer: i32,
    /// The heat, which gates the drive through the shutdown.
    pub heat: f32,
    pub heat_input: f32,
    pub heat_dissipation: f32,
    pub overheat_since: Option<i32>,
    pub shutdown_since: Option<i32>,
    /// The legs' damage impairment of the throttle.
    pub impairment: f32,
    pub landing_impact: Option<f32>,
    /// [`Self::FLAG_REVERSE`] and the rest.
    pub flags: u16,
    /// **The sideways drive's command** (protocol 30, item 30, `RULE` 143):
    /// `MechState::strafe_command`, units a tick along the pilot's left; zero
    /// on every Mech but an armed hovercraft seat. Written last: two bits at
    /// zero in full, one bit when it is the baseline's.
    pub strafe: f32,
    /// **His MASC** (protocol 32): `None`, one bit, on every Mech without
    /// the equipment or under a ruleset without it.
    pub masc: Option<MotionMasc>,
}

const FLOAT_NAMES: [&str; 25] = [
    "position.x",
    "position.y",
    "position.z",
    "integrated.x",
    "integrated.y",
    "integrated.z",
    "velocity.x",
    "velocity.y",
    "velocity.z",
    "heading",
    "previous_heading",
    "pitch",
    "throttle.target",
    "throttle.current",
    "yaw.target",
    "yaw.current",
    "torso_pan.target",
    "torso_pan.current",
    "torso_tilt.target",
    "torso_tilt.current",
    "jump_acceleration",
    "heat",
    "heat_input",
    "heat_dissipation",
    "impairment",
];

const INT_NAMES: [&str; 12] = [
    "ticks",
    "throttle.last_tick",
    "yaw.last_tick",
    "torso_pan.last_tick",
    "torso_tilt.last_tick",
    "throttle_band",
    "movement_mode",
    "jump_fuel",
    "jump_fuel_before",
    "jump_recovery_remainder",
    "power_state",
    "power_timer",
];

impl OwnMotion {
    pub const FLAG_REVERSE: u16 = 1;
    pub const FLAG_SUPPORTED: u16 = 1 << 1;
    pub const FLAG_OFF_EDGE: u16 = 1 << 2;
    pub const FLAG_FEET_TO_TORSO: u16 = 1 << 3;
    pub const FLAG_SPAWN_LANDING_GRACE: u16 = 1 << 4;
    pub const FLAG_CRASH_PENDING: u16 = 1 << 5;
    pub const FLAG_JETS_FIRING: u16 = 1 << 6;
    pub const FLAG_SHUT_DOWN: u16 = 1 << 7;
    pub const FLAG_SHUTDOWN_INHIBITED: u16 = 1 << 8;
    pub const FLAG_POWERED_DOWN: u16 = 1 << 9;
    pub const FLAG_DESTROYED: u16 = 1 << 10;
    pub const FLAG_SCATTERED: u16 = 1 << 11;
    pub const FLAG_SCATTER_PENDING: u16 = 1 << 12;
    pub const FLAG_WRECK_FALLS: u16 = 1 << 13;
    /// How many flag bits travel.
    pub const FLAG_BITS: u32 = 14;

    /// Every float, in [`FLOAT_NAMES`]' order, as bits.
    fn float_bits(&self) -> [u32; 25] {
        let r = &self.ramps;
        [
            self.position[0],
            self.position[1],
            self.position[2],
            self.integrated[0],
            self.integrated[1],
            self.integrated[2],
            self.velocity[0],
            self.velocity[1],
            self.velocity[2],
            self.heading,
            self.previous_heading,
            self.pitch,
            r[0].target,
            r[0].current,
            r[1].target,
            r[1].current,
            r[2].target,
            r[2].current,
            r[3].target,
            r[3].current,
            self.jump_acceleration,
            self.heat,
            self.heat_input,
            self.heat_dissipation,
            self.impairment,
        ]
        .map(f32::to_bits)
    }

    /// Every integer, in [`INT_NAMES`]' order.
    fn ints(&self) -> [i32; 12] {
        let r = &self.ramps;
        [
            self.ticks,
            r[0].last_tick,
            r[1].last_tick,
            r[2].last_tick,
            r[3].last_tick,
            self.throttle_band,
            self.movement_mode,
            self.jump_fuel,
            self.jump_fuel_before,
            self.jump_recovery_remainder,
            self.power_state,
            self.power_timer,
        ]
    }

    /// **The fields that differ from `other`'s, by name**: what a
    /// prediction got wrong, for the instrument. Empty when equal.
    #[must_use]
    pub fn differences(&self, other: &Self) -> Vec<&'static str> {
        let mut out = Vec::new();
        for (i, (a, b)) in self.float_bits().iter().zip(other.float_bits()).enumerate() {
            if *a != b {
                out.push(FLOAT_NAMES[i]);
            }
        }
        for (i, (a, b)) in self.ints().iter().zip(other.ints()).enumerate() {
            if *a != b {
                out.push(INT_NAMES[i]);
            }
        }
        if self.fall != other.fall {
            out.push("fall");
        }
        if self.overheat_since != other.overheat_since {
            out.push("overheat_since");
        }
        if self.shutdown_since != other.shutdown_since {
            out.push("shutdown_since");
        }
        if self.landing_impact.map(f32::to_bits) != other.landing_impact.map(f32::to_bits) {
            out.push("landing_impact");
        }
        if self.flags != other.flags {
            out.push("flags");
        }
        if self.strafe.to_bits() != other.strafe.to_bits() {
            out.push("strafe");
        }
        if self.masc != other.masc {
            out.push("masc");
        }
        out
    }

    pub fn write(&self, w: &mut BitWriter) {
        w.write_var_signed(i64::from(self.ticks));
        let back = |w: &mut BitWriter, t: i32| {
            w.write_var_signed(i64::from(self.ticks) - i64::from(t));
        };
        for k in 0..3 {
            write_coded(w, self.position[k], None);
        }
        for k in 0..3 {
            write_coded(w, self.integrated[k], Some(self.position[k]));
        }
        for k in 0..3 {
            write_coded(w, self.velocity[k], None);
        }
        write_coded(w, self.heading, None);
        write_coded(w, self.previous_heading, Some(self.heading));
        write_coded(w, self.pitch, None);
        for ramp in &self.ramps {
            back(w, ramp.last_tick);
            write_coded(w, ramp.target, None);
            write_coded(w, ramp.current, Some(ramp.target));
        }
        w.write_var_signed(i64::from(self.throttle_band));
        w.write_var_signed(i64::from(self.movement_mode));
        w.write_bool(self.fall.is_some());
        if let Some(f) = self.fall {
            w.write_var_signed(i64::from(f.angle));
            w.write_var_signed(i64::from(f.rate));
            w.write_bool(f.down);
        }
        w.write_var_signed(i64::from(self.jump_fuel));
        w.write_var_signed(i64::from(self.jump_fuel_before) - i64::from(self.jump_fuel));
        w.write_var_signed(i64::from(self.jump_recovery_remainder));
        write_coded(w, self.jump_acceleration, None);
        w.write_var_signed(i64::from(self.power_state));
        back(w, self.power_timer);
        write_coded(w, self.heat, None);
        write_coded(w, self.heat_input, None);
        write_coded(w, self.heat_dissipation, None);
        for since in [self.overheat_since, self.shutdown_since] {
            w.write_bool(since.is_some());
            if let Some(s) = since {
                back(w, s);
            }
        }
        write_coded(w, self.impairment, None);
        w.write_bool(self.landing_impact.is_some());
        if let Some(l) = self.landing_impact {
            w.write_u32(l.to_bits());
        }
        w.write_bits(u64::from(self.flags), Self::FLAG_BITS);
        write_coded(w, self.strafe, None);
        MotionMasc::write_opt(self.masc.as_ref(), None, w);
    }

    pub fn read(r: &mut BitReader) -> Result<Self, BitError> {
        let ticks = read_i32(r)?;
        let back = |r: &mut BitReader| -> Result<i32, BitError> {
            let d = r.read_var_signed()?;
            i32::try_from(i64::from(ticks) - d).map_err(|_| BitError::Invalid)
        };
        let mut position = [0.0; 3];
        for p in &mut position {
            *p = read_coded(r, None)?;
        }
        let mut integrated = [0.0; 3];
        for (k, p) in integrated.iter_mut().enumerate() {
            *p = read_coded(r, Some(position[k]))?;
        }
        let mut velocity = [0.0; 3];
        for v in &mut velocity {
            *v = read_coded(r, None)?;
        }
        let heading = read_coded(r, None)?;
        let previous_heading = read_coded(r, Some(heading))?;
        let pitch = read_coded(r, None)?;
        let mut ramps = [MotionRamp::default(); 4];
        for ramp in &mut ramps {
            ramp.last_tick = back(r)?;
            ramp.target = read_coded(r, None)?;
            ramp.current = read_coded(r, Some(ramp.target))?;
        }
        let throttle_band = read_i32(r)?;
        let movement_mode = read_i32(r)?;
        let fall = if r.read_bool()? {
            Some(MotionFall {
                angle: read_i32(r)?,
                rate: read_i32(r)?,
                down: r.read_bool()?,
            })
        } else {
            None
        };
        let jump_fuel = read_i32(r)?;
        let jump_fuel_before = i32::try_from(i64::from(jump_fuel) + r.read_var_signed()?)
            .map_err(|_| BitError::Invalid)?;
        let jump_recovery_remainder = read_i32(r)?;
        let jump_acceleration = read_coded(r, None)?;
        let power_state = read_i32(r)?;
        let power_timer = back(r)?;
        let heat = read_coded(r, None)?;
        let heat_input = read_coded(r, None)?;
        let heat_dissipation = read_coded(r, None)?;
        let overheat_since = if r.read_bool()? { Some(back(r)?) } else { None };
        let shutdown_since = if r.read_bool()? { Some(back(r)?) } else { None };
        let impairment = read_coded(r, None)?;
        let landing_impact = if r.read_bool()? {
            Some(f32::from_bits(r.read_u32()?))
        } else {
            None
        };
        let flags = r.read_bits(Self::FLAG_BITS)? as u16;
        let strafe = read_coded(r, None)?;
        let masc = MotionMasc::read_opt(None, r)?;
        Ok(Self {
            ticks,
            position,
            integrated,
            velocity,
            heading,
            previous_heading,
            pitch,
            ramps,
            throttle_band,
            movement_mode,
            fall,
            jump_fuel,
            jump_fuel_before,
            jump_recovery_remainder,
            jump_acceleration,
            power_state,
            power_timer,
            heat,
            heat_input,
            heat_dissipation,
            overheat_since,
            shutdown_since,
            impairment,
            landing_impact,
            flags,
            strafe,
            masc,
        })
    }
}

impl OwnMotion {
    /// The integers as they travel in full: the update count, each ramp's
    /// tick back from it, the rest as they are, the fuel before as a
    /// difference, the power timer back.
    fn travelling_ints(&self) -> [i64; 12] {
        let t = i64::from(self.ticks);
        let r = &self.ramps;
        [
            t,
            t - i64::from(r[0].last_tick),
            t - i64::from(r[1].last_tick),
            t - i64::from(r[2].last_tick),
            t - i64::from(r[3].last_tick),
            i64::from(self.throttle_band),
            i64::from(self.movement_mode),
            i64::from(self.jump_fuel),
            i64::from(self.jump_fuel_before) - i64::from(self.jump_fuel),
            i64::from(self.jump_recovery_remainder),
            i64::from(self.power_state),
            t - i64::from(self.power_timer),
        ]
    }

    /// Each float's "most often equal" reference, in [`FLOAT_NAMES`]'
    /// order, from the floats themselves (written before it).
    fn same_of(bits: &[u32; 25], k: usize) -> Option<u32> {
        match k {
            3..=5 => Some(bits[k - 3]),
            10 => Some(bits[9]),
            13 | 15 | 17 | 19 => Some(bits[k - 1]),
            _ => None,
        }
    }

    /// **The state against `base`**, the baseline the client holds: see
    /// the module's notes. [`Self::read_delta`] with the same `base` reads
    /// it back bit for bit.
    pub fn write_delta(&self, base: &Self, w: &mut BitWriter) {
        let now = self.float_bits();
        let was = base.float_bits();
        for k in 0..now.len() {
            let v = now[k];
            if v == was[k] {
                w.write_bits(0, 2);
            } else if v == Self::same_of(&now, k).unwrap_or(0.0f32.to_bits()) {
                w.write_bits(1, 2);
            } else {
                let d = crate::bits::zigzag(i64::from(v.wrapping_sub(was[k]) as i32));
                // Seven bits and a continuation a group: a difference of
                // more than 28 bits is dearer than the value.
                if d < 1 << 28 {
                    w.write_bits(2, 2);
                    w.write_var(d);
                } else {
                    w.write_bits(3, 2);
                    w.write_u32(v);
                }
            }
        }
        let now = self.travelling_ints();
        let was = base.travelling_ints();
        for k in 0..now.len() {
            let same = now[k] == was[k];
            w.write_bool(same);
            if !same {
                w.write_var_signed(now[k] - was[k]);
            }
        }
        let t = self.ticks;
        let back = |w: &mut BitWriter, at: i32| {
            w.write_var_signed(i64::from(t) - i64::from(at));
        };
        let fall_same = self.fall == base.fall;
        w.write_bool(fall_same);
        if !fall_same {
            w.write_bool(self.fall.is_some());
            if let Some(f) = self.fall {
                w.write_var_signed(i64::from(f.angle));
                w.write_var_signed(i64::from(f.rate));
                w.write_bool(f.down);
            }
        }
        for (now, was) in [
            (self.overheat_since, base.overheat_since),
            (self.shutdown_since, base.shutdown_since),
        ] {
            w.write_bool(now == was);
            if now != was {
                w.write_bool(now.is_some());
                if let Some(s) = now {
                    back(w, s);
                }
            }
        }
        let landing = self.landing_impact.map(f32::to_bits);
        w.write_bool(landing == base.landing_impact.map(f32::to_bits));
        if landing != base.landing_impact.map(f32::to_bits) {
            w.write_bool(landing.is_some());
            if let Some(l) = landing {
                w.write_u32(l);
            }
        }
        w.write_bool(self.flags == base.flags);
        if self.flags != base.flags {
            w.write_bits(u64::from(self.flags), Self::FLAG_BITS);
        }
        let strafe_same = self.strafe.to_bits() == base.strafe.to_bits();
        w.write_bool(strafe_same);
        if !strafe_same {
            write_coded(w, self.strafe, None);
        }
        MotionMasc::write_opt(self.masc.as_ref(), base.masc.as_ref(), w);
    }

    /// The state written by [`Self::write_delta`] against `base`.
    pub fn read_delta(base: &Self, r: &mut BitReader) -> Result<Self, BitError> {
        let was = base.float_bits();
        let mut bits = [0u32; 25];
        for k in 0..bits.len() {
            bits[k] = match r.read_bits(2)? {
                0 => was[k],
                1 => Self::same_of(&bits, k).unwrap_or(0.0f32.to_bits()),
                2 => {
                    let d = crate::bits::unzigzag(r.read_var()?);
                    let d = i32::try_from(d).map_err(|_| BitError::Invalid)?;
                    was[k].wrapping_add(d as u32)
                }
                _ => r.read_u32()?,
            };
        }
        let was_ints = base.travelling_ints();
        let mut ints = [0i64; 12];
        for k in 0..ints.len() {
            ints[k] = if r.read_bool()? {
                was_ints[k]
            } else {
                was_ints[k]
                    .checked_add(r.read_var_signed()?)
                    .ok_or(BitError::Invalid)?
            };
        }
        let i32_of = |v: i64| i32::try_from(v).map_err(|_| BitError::Invalid);
        let ticks = i32_of(ints[0])?;
        let back = |d: i64| i32_of(i64::from(ticks) - d);
        let fall = if r.read_bool()? {
            base.fall
        } else if r.read_bool()? {
            Some(MotionFall {
                angle: read_i32(r)?,
                rate: read_i32(r)?,
                down: r.read_bool()?,
            })
        } else {
            None
        };
        let mut since = [base.overheat_since, base.shutdown_since];
        for s in &mut since {
            if !r.read_bool()? {
                *s = if r.read_bool()? {
                    Some(back(r.read_var_signed()?)?)
                } else {
                    None
                };
            }
        }
        let landing_impact = if r.read_bool()? {
            base.landing_impact
        } else if r.read_bool()? {
            Some(f32::from_bits(r.read_u32()?))
        } else {
            None
        };
        let flags = if r.read_bool()? {
            base.flags
        } else {
            r.read_bits(Self::FLAG_BITS)? as u16
        };
        let strafe = if r.read_bool()? {
            base.strafe
        } else {
            read_coded(r, None)?
        };
        let masc = MotionMasc::read_opt(base.masc.as_ref(), r)?;
        let f = bits.map(f32::from_bits);
        let ramp = |k: usize, i: usize| -> Result<MotionRamp, BitError> {
            Ok(MotionRamp {
                last_tick: back(ints[i])?,
                target: f[12 + 2 * k],
                current: f[13 + 2 * k],
            })
        };
        let jump_fuel = i32_of(ints[7])?;
        Ok(Self {
            ticks,
            position: [f[0], f[1], f[2]],
            integrated: [f[3], f[4], f[5]],
            velocity: [f[6], f[7], f[8]],
            heading: f[9],
            previous_heading: f[10],
            pitch: f[11],
            ramps: [ramp(0, 1)?, ramp(1, 2)?, ramp(2, 3)?, ramp(3, 4)?],
            throttle_band: i32_of(ints[5])?,
            movement_mode: i32_of(ints[6])?,
            fall,
            jump_fuel,
            jump_fuel_before: i32_of(i64::from(jump_fuel) + ints[8])?,
            jump_recovery_remainder: i32_of(ints[9])?,
            jump_acceleration: f[20],
            power_state: i32_of(ints[10])?,
            power_timer: back(ints[11])?,
            heat: f[21],
            heat_input: f[22],
            heat_dissipation: f[23],
            overheat_since: since[0],
            shutdown_since: since[1],
            impairment: f[24],
            landing_impact,
            flags,
            strafe,
            masc,
        })
    }
}

impl PartialEq for OwnMotion {
    /// Bit for bit: `-0.0` is not `+0.0`, and a `NaN` is itself.
    fn eq(&self, other: &Self) -> bool {
        self.differences(other).is_empty()
    }
}

impl Eq for OwnMotion {}

fn read_i32(r: &mut BitReader) -> Result<i32, BitError> {
    i32::try_from(r.read_var_signed()?).map_err(|_| BitError::Invalid)
}

/// A float as a two-bit code: `+0`, `+1`, the bits of `same`, or its 32
/// bits.
fn write_coded(w: &mut BitWriter, v: f32, same: Option<f32>) {
    let bits = v.to_bits();
    if bits == 0.0f32.to_bits() {
        w.write_bits(0, 2);
    } else if bits == 1.0f32.to_bits() {
        w.write_bits(1, 2);
    } else if same.is_some_and(|s| s.to_bits() == bits) {
        w.write_bits(2, 2);
    } else {
        w.write_bits(3, 2);
        w.write_u32(bits);
    }
}

fn read_coded(r: &mut BitReader, same: Option<f32>) -> Result<f32, BitError> {
    Ok(match r.read_bits(2)? {
        0 => 0.0,
        1 => 1.0,
        2 => same.ok_or(BitError::Invalid)?,
        _ => f32::from_bits(r.read_u32()?),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn walking() -> OwnMotion {
        OwnMotion {
            ticks: 12_345,
            position: [1_234.5, 87.25, -55_000.125],
            integrated: [1_234.5, 86.0, -55_000.125],
            velocity: [3.5, 0.0, -0.000_123],
            heading: 271.75,
            previous_heading: 271.5,
            pitch: 0.0,
            ramps: [
                MotionRamp {
                    last_tick: 12_344,
                    target: 1.0,
                    current: 1.0,
                },
                MotionRamp {
                    last_tick: 12_344,
                    target: -45.0,
                    current: -12.5,
                },
                MotionRamp {
                    last_tick: 12_000,
                    target: 0.0,
                    current: -0.0,
                },
                MotionRamp {
                    last_tick: 12_344,
                    target: 3.0,
                    current: 3.0,
                },
            ],
            throttle_band: 0,
            movement_mode: 0,
            fall: None,
            jump_fuel: 900,
            jump_fuel_before: 905,
            jump_recovery_remainder: 7,
            jump_acceleration: 0.031,
            power_state: 2,
            power_timer: 11_000,
            heat: 140.5,
            heat_input: 0.0,
            heat_dissipation: 0.12,
            overheat_since: None,
            shutdown_since: Some(9_000),
            impairment: 1.0,
            landing_impact: None,
            flags: OwnMotion::FLAG_SUPPORTED | OwnMotion::FLAG_REVERSE,
            strafe: 0.0,
            masc: None,
        }
    }

    fn round_trip(m: &OwnMotion) -> (OwnMotion, usize) {
        let mut w = BitWriter::new();
        m.write(&mut w);
        let bytes = w.finish();
        let back = OwnMotion::read(&mut BitReader::new(&bytes)).expect("decodes");
        (back, bytes.len())
    }

    #[test]
    fn a_motion_round_trips_bit_for_bit() {
        let m = walking();
        let (back, bytes) = round_trip(&m);
        assert_eq!(back, m);
        assert!(back.differences(&m).is_empty());
        // The minus zero stays a minus zero.
        assert_eq!(back.ramps[2].current.to_bits(), (-0.0f32).to_bits());
        // Walking and turning, the heat up: 88 bytes, most of it the
        // floats that move every tick, in full.
        assert!(bytes <= 88, "{bytes} bytes");

        let mut falling = m;
        falling.fall = Some(MotionFall {
            angle: -40_000,
            rate: 123,
            down: true,
        });
        falling.landing_impact = Some(f32::NAN);
        falling.overheat_since = Some(12_345);
        falling.flags = (1 << OwnMotion::FLAG_BITS) - 1;
        falling.heading = f32::NAN;
        falling.previous_heading = f32::NAN;
        let (back, _) = round_trip(&falling);
        assert_eq!(back, falling, "a NaN is itself, bit for bit");

        // A hovercraft's sideways command (item 30) travels, and differs.
        let mut strafing = m;
        strafing.strafe = -4.120_5;
        let (back, _) = round_trip(&strafing);
        assert_eq!(back, strafing);
        assert_eq!(strafing.differences(&m), ["strafe"]);

        // A pilot's MASC and his stride (protocol 32), and nothing but a bit
        // of it on a Mech without.
        let mut fast = m;
        fast.masc = Some(MotionMasc {
            engaged: true,
            requested: false,
            key: 17,
            ticks_left: -3,
            active: true,
            gait: 1,
            requested_gait: -1,
            rate: 3,
            key_ticks: 32,
            charge: 6_826,
            held_off: 181,
        });
        let (back, _) = round_trip(&fast);
        assert_eq!(back, fast);
        assert_eq!(fast.differences(&m), ["masc"]);
    }

    fn delta_trip(m: &OwnMotion, base: &OwnMotion) -> (OwnMotion, usize) {
        let mut w = BitWriter::new();
        m.write_delta(base, &mut w);
        let bytes = w.finish();
        let back = OwnMotion::read_delta(base, &mut BitReader::new(&bytes)).expect("decodes");
        (back, bytes.len())
    }

    /// **Against a baseline, exact and small**: the same state is a few
    /// bytes; six ticks of walking and turning later, the moved floats as
    /// differences of their bits; every field changed at once, the NaNs,
    /// the minus zeros, the options appearing and going, and the ticks
    /// running backwards all read back bit for bit.
    #[test]
    fn a_motion_against_its_baseline_round_trips_bit_for_bit() {
        let base = walking();
        let (back, same) = delta_trip(&base, &base);
        assert_eq!(back, base);
        assert!(same <= 10, "unchanged: {same} bytes");

        let mut later = base;
        later.ticks += 6;
        for k in [0, 2] {
            later.position[k] += 21.375;
            later.integrated[k] = later.position[k];
        }
        later.previous_heading = later.heading;
        later.heading += 0.75;
        later.ramps[0].last_tick += 6;
        later.ramps[1].last_tick += 6;
        later.ramps[1].current -= 2.5;
        later.ramps[3].last_tick += 6;
        later.power_timer -= 3;
        later.jump_fuel_before = later.jump_fuel;
        later.heat -= 0.0625;
        let (back, moved) = delta_trip(&later, &base);
        assert_eq!(back, later);
        let (_, full) = round_trip(&later);
        println!("against the baseline: unchanged {same} bytes, walking {moved} (in full {full})");
        assert!(moved * 2 < full, "{moved} bytes against {full} in full");

        let mut wild = later;
        wild.ticks = base.ticks - 1_000;
        wild.position = [f32::NAN, -0.0, f32::INFINITY];
        wild.integrated = [1.0, 0.0, -1.0e30];
        wild.velocity = [f32::MIN_POSITIVE, -0.0, f32::MAX];
        wild.fall = Some(MotionFall {
            angle: 5,
            rate: -7,
            down: false,
        });
        wild.overheat_since = Some(wild.ticks - 3);
        wild.shutdown_since = None;
        wild.landing_impact = Some(-0.0);
        wild.flags = (1 << OwnMotion::FLAG_BITS) - 1;
        wild.throttle_band = i32::MIN;
        wild.jump_fuel = i32::MAX;
        wild.jump_fuel_before = i32::MIN;
        wild.strafe = -0.0;
        wild.masc = Some(MotionMasc {
            engaged: true,
            key: -1,
            ticks_left: i32::MIN,
            key_ticks: i32::MAX,
            charge: i32::MIN,
            ..MotionMasc::default()
        });
        later.masc = Some(MotionMasc {
            engaged: true,
            key: 8,
            ticks_left: 12,
            key_ticks: 32,
            ..MotionMasc::default()
        });
        let mut next = later;
        next.masc.as_mut().unwrap().ticks_left = 6;
        next.masc.as_mut().unwrap().charge += 30;
        let (back, stride) = delta_trip(&next, &later);
        assert_eq!(back, next);
        assert!(stride <= 10 + 3, "a stride against its own: {stride} bytes");
        for b in [&base, &later, &wild] {
            for m in [&base, &later, &wild] {
                let (back, _) = delta_trip(m, b);
                assert_eq!(&back, m);
                assert!(back.differences(m).is_empty());
            }
        }
    }

    #[test]
    fn differences_name_each_field() {
        let a = walking();
        let mut b = a;
        assert!(a.differences(&b).is_empty());
        b.position[1] = 87.250_01;
        b.ramps[1].current = -0.0;
        b.power_timer += 1;
        b.flags ^= OwnMotion::FLAG_SUPPORTED;
        assert_eq!(
            a.differences(&b),
            vec!["position.y", "yaw.current", "power_timer", "flags"]
        );
        let mut c = a;
        c.velocity[1] = -0.0;
        assert_eq!(a.differences(&c), vec!["velocity.y"], "-0 is not +0");
    }
}
