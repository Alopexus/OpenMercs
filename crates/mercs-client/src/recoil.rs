//! **The cockpit's recoil** (ADR 0228, plan item 2a; Enhanced only): a short
//! kick of the seat's camera and the cockpit together when a big gun of the
//! player's own fires, sized by the weapon's class. **Presentation only**: it
//! reads the shots the simulation's step left (`MechState::last_shots`) and
//! moves nothing the simulation, the aim or a record sees.
//!
//! **Which weapons** (the owner's list, 2026-12-04, and his calls on the
//! rest that evening): AC/10, AC/20, the LB-X autocannons, the AC/5 and
//! Ultra AC/5, the PPC, the Gauss rifle, Arrow IV, the SRM-6's salvo and a
//! heavy missile salvo, and the Clan's equivalent of each. The classes come
//! from the records ([`class_of`]), not the names, but for the LB-X: an
//! LB-X record carries nothing a plain autocannon's does not (`AC10` and
//! `LBAC10` differ only in their heat), so the light LB-X (`cLBAC2`) is
//! known by its name alone. **A salvo** is a missile launcher's cycle
//! (`weapon_type` 3 or 4, more than one missile) of at least
//! [`SALVO_DAMAGE`] (the SRM-6 and Streak SRM-6), **a heavy salvo** one of
//! at least [`HEAVY_SALVO_DAMAGE`] (the LRM-15 and LRM-20). **Lasers never
//! kick** (his word: "Lasers shouldn't have any kick, ever"), by their type
//! before anything else is asked; nor does the Clan nuke ("can't be fired
//! by a Mech"). Every other record is still ([`census`] prints them all).
//!
//! **The tube's ripple** ([`ripples`], [`TUBE`]): every SRM and LRM
//! launcher of any size, Streaks and infernos with them, shakes the seat a
//! little **as each missile leaves its tube**. The simulation already
//! staggers a salvo: its firing loop lets one missile go each
//! `cadence_ticks` (an LRM-20's every 11 ticks, 61 ms; an SRM-6's every 60),
//! each a [`FiredShot`] of the step it leaves on, so a pulse starts on each
//! missile's own step and nothing is staggered here. The pulses of one step
//! are one pulse; its roll turns the other way each step, so a salvo shakes
//! rather than leans; it rides on the salvo's kick and under the same cap.
//! [`RIPPLE_LEVER`] scales it alone.
//!
//! **The shape** of each class is a named [`Shape`]: the view pitched up, a
//! little yaw and roll toward the side that fired, the eye pushed back along
//! the torso; a fast rise ([`Shape::rise_seconds`], a quarter sine) and a
//! smooth return ([`Shape::settle_seconds`]). A salvo kicks once, at its
//! first missile (as the rumble does); a heavy one is sized by its
//! missiles. The shots of
//! one step are one kick (an alpha strike is one big kick, its sides'
//! yaws cancelling), and a kick within [`MERGE_TICKS`] of the last joins it;
//! later kicks add to those still playing, every channel held under
//! [`CAP`] by a soft knee.
//!
//! **The strength is the owner's**: [`LEVER`] (`MERCS_RECOIL=<strength>`,
//! 1 unset, `0` or `off` none) scales every kick and the cap together.
//! **Classic has none** at any strength ([`in_force`]), and **a headset has
//! none** unless its setting asks (`graphics_settings::vr_recoil`, the VR
//! tab's *Recoil*; off by default: a moving horizon in a headset is the
//! classic cause of sickness).
//!
//! **What moves** (`Client::placement`): the cockpit view's camera, turned
//! and pushed; the cockpit's pass is drawn from the camera less the kick's
//! turn (`Client::cockpit_pass_of`), so the cockpit, its displays and the
//! player's own arms stay put on the screen while the world jumps behind
//! them. The HUD stays on the screen; its reticle is the simulation's aim
//! projected through the kicked camera (`Client::reticle`), so it still
//! marks where the shots go. The outside views never kick.

use mercs_render::math::Vec3;
use mercs_sim::mech::FiredShot;
use mercs_sim::weapons::{WeaponClass, WeaponMount, WeaponSlot};

/// **The strength lever**: `MERCS_RECOIL=<strength>`, a factor on every
/// kick and on the cap (1 unset; `0` or `off` none; at most
/// [`MAX_STRENGTH`]).
pub const LEVER: &str = "MERCS_RECOIL";

/// **The tube ripple's lever**: `MERCS_RECOIL_RIPPLE=<strength>`, a factor
/// on the ripple alone, on top of [`LEVER`]'s (1 unset; `0` or `off` none,
/// the salvos' kicks kept; at most [`MAX_STRENGTH`]).
pub const RIPPLE_LEVER: &str = "MERCS_RECOIL_RIPPLE";

/// The strength with no lever.
pub const DEFAULT_STRENGTH: f32 = 1.0;

/// The most the lever is taken at.
pub const MAX_STRENGTH: f32 = 4.0;

/// `MERCS_SELFTEST_RECOIL=<record>,<milliseconds>[,left|right|centre]`: a
/// render's kick, the record's (`AC20`, `cerPPC`, ...) held that long into
/// its play ([`held`]), for a still.
pub const SELFTEST_LEVER: &str = "MERCS_SELFTEST_RECOIL";

/// The simulation's ticks a second.
const TICKS_PER_SECOND: f32 = crate::boot::TICKS_PER_SECOND;

/// **A kick, or the offset now**: the view pitched up and turned to the
/// pilot's left (degrees, the glance's sign), rolled onto his left shoulder
/// (degrees, the tracked head's sign), and the eye pushed back along the
/// torso (world units, centimetres).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Kick {
    pub pitch_up: f32,
    pub yaw: f32,
    pub roll: f32,
    pub push: f32,
}

impl Kick {
    fn channels(self) -> [f32; 4] {
        [self.pitch_up, self.yaw, self.roll, self.push]
    }

    fn of(c: [f32; 4]) -> Self {
        Self {
            pitch_up: c[0],
            yaw: c[1],
            roll: c[2],
            push: c[3],
        }
    }

    /// Every channel times `by`.
    #[must_use]
    pub fn scaled(self, by: f32) -> Self {
        Self::of(self.channels().map(|c| c * by))
    }

    fn plus(self, other: Self) -> Self {
        let (a, b) = (self.channels(), other.channels());
        Self::of(std::array::from_fn(|i| a[i] + b[i]))
    }

    /// Each channel held under `cap`'s by [`soft_cap`].
    #[must_use]
    pub fn capped(self, cap: Self) -> Self {
        let (a, c) = (self.channels(), cap.channels());
        Self::of(std::array::from_fn(|i| soft_cap(a[i], c[i])))
    }

    /// Whether it moves nothing.
    #[must_use]
    pub fn is_still(self) -> bool {
        self == Self::default()
    }
}

/// **A class's kick**, the owner's to tune: its pitch up, its yaw and roll
/// toward the side that fired (none from the centre), its push back, and
/// its play's two parts.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Shape {
    pub pitch_up_degrees: f32,
    pub yaw_degrees: f32,
    pub roll_degrees: f32,
    pub push_units: f32,
    /// The rise to the full kick, a quarter sine (fast, then easing in).
    pub rise_seconds: f32,
    /// The return to rest after it, smooth at both ends.
    pub settle_seconds: f32,
}

/// The light autocannons, a tap: the AC/5 and Ultra AC/5 (`AC5`, `uAC5`,
/// `cuAC5`) and the light LB-X (`cLBAC2`, `cLBAC5`). The AC/2 is still.
pub const LIGHT_AUTOCANNON: Shape = Shape {
    pitch_up_degrees: 0.35,
    yaw_degrees: 0.12,
    roll_degrees: 0.12,
    push_units: 1.2,
    rise_seconds: 0.04,
    settle_seconds: 0.18,
};

/// AC/10 and its kin (`AC10`, `LBAC10`, `cLBAC10`, `cuAC10`).
pub const AUTOCANNON_10: Shape = Shape {
    pitch_up_degrees: 0.9,
    yaw_degrees: 0.3,
    roll_degrees: 0.35,
    push_units: 3.5,
    rise_seconds: 0.05,
    settle_seconds: 0.25,
};

/// AC/20 and its kin (`AC20`, `cLBAC20`, `cuAC20`): the hardest climb.
pub const AUTOCANNON_20: Shape = Shape {
    pitch_up_degrees: 1.6,
    yaw_degrees: 0.5,
    roll_degrees: 0.6,
    push_units: 6.0,
    rise_seconds: 0.05,
    settle_seconds: 0.32,
};

/// The PPC (`PPC`, `erPPC`, `cerPPC`): a sharp jolt, more roll than climb.
pub const PPC: Shape = Shape {
    pitch_up_degrees: 0.8,
    yaw_degrees: 0.25,
    roll_degrees: 0.4,
    push_units: 2.5,
    rise_seconds: 0.06,
    settle_seconds: 0.25,
};

/// The Gauss rifle (`GAUSS`, `cGAUSS`): the hardest shove back, the
/// quickest rise.
pub const GAUSS: Shape = Shape {
    pitch_up_degrees: 1.2,
    yaw_degrees: 0.4,
    roll_degrees: 0.3,
    push_units: 9.0,
    rise_seconds: 0.035,
    settle_seconds: 0.36,
};

/// A heavy salvo of twenty missiles (`LRM20`, `cLRM20`; an LRM-15 is three
/// quarters of it): a slower lift with a roll.
pub const HEAVY_SALVO: Shape = Shape {
    pitch_up_degrees: 0.7,
    yaw_degrees: 0.2,
    roll_degrees: 0.5,
    push_units: 2.0,
    rise_seconds: 0.10,
    settle_seconds: 0.40,
};

/// The SRM-6's salvo (`SRM6`, `cSRM6`, `cSSRM6`): lighter on every channel
/// than an LRM-15's (three quarters of [`HEAVY_SALVO`]), and quicker.
pub const SALVO: Shape = Shape {
    pitch_up_degrees: 0.42,
    yaw_degrees: 0.12,
    roll_degrees: 0.3,
    push_units: 1.2,
    rise_seconds: 0.06,
    settle_seconds: 0.30,
};

/// Arrow IV (`ArrowIV`, `cArrowIV`): the big thump, at or above the AC/20
/// on every channel and slower to settle; a single one stays under the
/// cap's knee.
pub const ARROW_IV: Shape = Shape {
    pitch_up_degrees: 1.75,
    yaw_degrees: 0.55,
    roll_degrees: 0.75,
    push_units: 8.0,
    rise_seconds: 0.07,
    settle_seconds: 0.50,
};

/// **One step's missiles leaving their tubes** (every SRM and LRM
/// launcher): a small pitch and push, a turn toward the side and a roll
/// that changes its side each step, done in about 80 ms, so an LRM-20's
/// pulses (61 ms apart) run together into a shake and an SRM-6's (330 ms)
/// stand apart. Under the light autocannon's tap on every channel.
pub const TUBE: Shape = Shape {
    pitch_up_degrees: 0.12,
    yaw_degrees: 0.04,
    roll_degrees: 0.10,
    push_units: 0.4,
    rise_seconds: 0.012,
    settle_seconds: 0.07,
};

/// **The cap**: how far all the kicks playing together reach on each
/// channel, at strength 1; a soft knee from [`KNEE`] of it.
pub const CAP: Kick = Kick {
    pitch_up: 3.0,
    yaw: 1.2,
    roll: 1.5,
    push: 15.0,
};

/// The share of the cap below which the kicks add plainly.
pub const KNEE: f32 = 0.6;

/// **A kick within this many ticks of the last one's start joins it**
/// (50 ms): the weapons of an alpha strike that leave a tick or two apart
/// are one kick.
pub const MERGE_TICKS: u32 = 9;

/// The most kicks played at once; the oldest is dropped past it.
const PLAYING_MOST: usize = 8;
/// The most tube pulses played at once (each lives about 15 ticks); the
/// oldest is dropped past it.
const RIPPLE_MOST: usize = 16;

/// The record's `weapon_type` of the three laser families (large, medium,
/// small; the pulse lasers among them), a launcher of unguided missiles
/// (the SRMs, the infernos), of guided ones (the LRMs, the Streaks, the
/// Clan nuke), an autocannon (with the machine gun and the AMS), the PPC,
/// the Gauss rifle and Arrow IV.
const LASER_TYPES: [i32; 3] = [0, 1, 2];
const SRM_LAUNCHER: i32 = 3;
const LRM_LAUNCHER: i32 = 4;
const AUTOCANNON: i32 = 5;
const PPC_TYPE: i32 = 6;
const GAUSS_TYPE: i32 = 7;
const ARROW_IV_TYPE: i32 = 10;

/// An autocannon of at least this damage a shot is of the light class (the
/// AC/5s; the AC/2s and the machine guns under it).
pub const LIGHT_AUTOCANNON_DAMAGE: f32 = 5.0;
/// And of at least this, the AC/10's.
pub const AUTOCANNON_10_DAMAGE: f32 = 10.0;
/// And of at least this, the AC/20's.
pub const AUTOCANNON_20_DAMAGE: f32 = 20.0;
/// **A salvo**: a launcher's cycle of at least this damage (its missiles
/// times each one's), the SRM-6's and the Streak-6's 12; an LRM-10's 10 and
/// an SRM-4's 8 are under it.
pub const SALVO_DAMAGE: f32 = 12.0;
/// **A heavy salvo**: of at least this, the LRM-15's 15 and the LRM-20's 20.
pub const HEAVY_SALVO_DAMAGE: f32 = 15.0;
/// The salvo [`HEAVY_SALVO`] is shaped for.
const HEAVY_SALVO_REFERENCE: f32 = 20.0;

/// The classes that kick.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Class {
    LightAutocannon,
    Autocannon10,
    Autocannon20,
    Ppc,
    Gauss,
    Salvo,
    HeavySalvo,
    ArrowIv,
}

impl Class {
    /// Its words in the census.
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::LightAutocannon => "light autocannon",
            Self::Autocannon10 => "AC/10",
            Self::Autocannon20 => "AC/20",
            Self::Ppc => "PPC",
            Self::Gauss => "Gauss",
            Self::Salvo => "salvo",
            Self::HeavySalvo => "heavy salvo",
            Self::ArrowIv => "Arrow IV",
        }
    }

    /// Its shape.
    #[must_use]
    pub const fn shape(self) -> Shape {
        match self {
            Self::LightAutocannon => LIGHT_AUTOCANNON,
            Self::Autocannon10 => AUTOCANNON_10,
            Self::Autocannon20 => AUTOCANNON_20,
            Self::Ppc => PPC,
            Self::Gauss => GAUSS,
            Self::Salvo => SALVO,
            Self::HeavySalvo => HEAVY_SALVO,
            Self::ArrowIv => ARROW_IV,
        }
    }
}

/// **Whether an LB-X record**, by its name: the one thing that tells it
/// from a plain autocannon.
fn is_lbx(name: &str) -> bool {
    name.trim_start_matches('c').starts_with("LBAC")
}

/// **Whether a laser**, by its type: any record of the three laser
/// families, today's or a future one, whatever else it carries.
#[must_use]
pub fn is_laser(class: &WeaponClass) -> bool {
    LASER_TYPES.contains(&class.weapon_type)
}

/// **Whether a missile launcher of more than one missile a cycle**: every
/// SRM, Streak, inferno and LRM. Not the Clan nuke (one missile), NARC, the
/// torpedo or Arrow IV (types of their own).
fn is_salvo_launcher(class: &WeaponClass) -> bool {
    matches!(class.weapon_type, SRM_LAUNCHER | LRM_LAUNCHER) && class.projectiles_per_cycle > 1
}

/// **The class a weapon kicks with**, from its record (and, for the light
/// LB-X, its name): `None` for a weapon that does not kick. **A laser
/// never**, asked first.
#[must_use]
pub fn class_of(class: &WeaponClass, name: Option<&str>) -> Option<Class> {
    if is_laser(class) {
        return None;
    }
    let damage = class.damage_per_projectile;
    let cycle = damage * class.projectiles_per_cycle as f32;
    match class.weapon_type {
        GAUSS_TYPE => Some(Class::Gauss),
        PPC_TYPE => Some(Class::Ppc),
        ARROW_IV_TYPE => Some(Class::ArrowIv),
        AUTOCANNON if damage >= AUTOCANNON_20_DAMAGE => Some(Class::Autocannon20),
        AUTOCANNON if damage >= AUTOCANNON_10_DAMAGE => Some(Class::Autocannon10),
        AUTOCANNON if damage >= LIGHT_AUTOCANNON_DAMAGE || name.is_some_and(is_lbx) => {
            Some(Class::LightAutocannon)
        }
        _ if is_salvo_launcher(class) && cycle >= HEAVY_SALVO_DAMAGE => Some(Class::HeavySalvo),
        _ if is_salvo_launcher(class) && cycle >= SALVO_DAMAGE => Some(Class::Salvo),
        _ => None,
    }
}

/// **Whether each of a weapon's missiles shakes the seat as it leaves**
/// ([`TUBE`]): every SRM and LRM launcher of any size, the Streaks and the
/// infernos with them. Never a laser.
#[must_use]
pub fn ripples(class: &WeaponClass) -> bool {
    !is_laser(class) && is_salvo_launcher(class)
}

/// How much of its class's shape a weapon kicks with: a heavy salvo by its
/// damage against the LRM-20's, every other whole.
#[must_use]
pub fn weight(class: &WeaponClass, kind: Class) -> f32 {
    match kind {
        Class::HeavySalvo => {
            class.damage_per_projectile * class.projectiles_per_cycle as f32 / HEAVY_SALVO_REFERENCE
        }
        _ => 1.0,
    }
}

/// **The census**: every catalog record, its index, its name, the class
/// it kicks with (`None`: still) and whether its missiles ripple.
#[must_use]
pub fn census() -> Vec<(u32, &'static str, Option<Class>, bool)> {
    mercs_sim::weapon_catalog::CATALOG
        .iter()
        .enumerate()
        .map(|(i, entry)| {
            (
                i as u32,
                entry.name,
                class_of(&entry.class, Some(entry.name)),
                ripples(&entry.class),
            )
        })
        .collect()
}

/// **Its census words**: the class, `+ ripple` where its missiles ripple,
/// `still` for neither.
#[must_use]
pub fn census_words(class: Option<Class>, ripple: bool) -> String {
    match (class, ripple) {
        (Some(c), true) => format!("{} + ripple", c.word()),
        (Some(c), false) => c.word().to_owned(),
        (None, true) => "ripple".to_owned(),
        (None, false) => "still".to_owned(),
    }
}

/// **Where a weapon's missiles leave**, in ticks after the trigger's: one
/// cycle of `class` run through the simulation's own firing loop
/// (`weapons::update_slot`, a tick an update, as the client steps it).
/// One entry a projectile; a launcher's come `cadence_ticks` apart.
#[must_use]
pub fn leaving_ticks(class: &WeaponClass) -> Vec<u32> {
    let mut slot = WeaponSlot::new(mount(*class, None, 2));
    let mut supply = mercs_sim::ammunition::Supply::NotRequired;
    let mut out = Vec::new();
    // A cycle is at most its count's cadences; the bound only guards.
    let bound = (class.cadence_ticks.max(1) * class.projectiles_per_cycle.max(1) + 2) as u32;
    for tick in 0..=bound {
        let outcome = mercs_sim::weapons::update_slot(
            &mut slot,
            tick == 0,
            tick as i32,
            1,
            &mut supply,
            None,
            None,
        );
        out.extend(std::iter::repeat_n(tick, outcome.shots.max(0) as usize));
        if outcome.cycle_completed {
            break;
        }
    }
    out
}

/// A mount of `class` at `location` (`WeaponMount::location`).
fn mount(class: WeaponClass, catalog_index: Option<u32>, location: u8) -> WeaponMount {
    WeaponMount {
        catalog_index,
        group: 0,
        location: Some(location),
        original_location: Some(location),
        class,
        equipment_code: 0,
    }
}

/// Which side of the Mech a weapon is mounted on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    Left,
    Centre,
    Right,
}

impl Side {
    /// From the mount's location (`WeaponMount::location`: the head, the
    /// left torso, the centre torso, the right torso, the left arm, the
    /// right arm, the legs).
    #[must_use]
    pub const fn of(location: Option<u8>) -> Self {
        match location {
            Some(1 | 4 | 6) => Self::Left,
            Some(3 | 5 | 7) => Self::Right,
            _ => Self::Centre,
        }
    }

    /// The sign of a turn toward it, on the glance's convention (positive
    /// to the pilot's left).
    const fn sign(self) -> f32 {
        match self {
            Self::Left => 1.0,
            Self::Centre => 0.0,
            Self::Right => -1.0,
        }
    }
}

/// **A shot's kick**: its class's shape times `weight`, turned toward
/// `side` (the side pushed back turns the view to it) and rolled away from
/// it (that side's muzzle climbs).
#[must_use]
pub fn kick_of(shape: Shape, weight: f32, side: Side) -> Kick {
    let s = side.sign();
    Kick {
        pitch_up: shape.pitch_up_degrees,
        yaw: shape.yaw_degrees * s,
        roll: -shape.roll_degrees * s,
        push: shape.push_units,
    }
    .scaled(weight)
}

/// **The soft cap** of one channel: plain up to [`KNEE`] of `cap`, then
/// bending toward `cap`, which it never passes; the slope is one at the
/// knee.
#[must_use]
pub fn soft_cap(x: f32, cap: f32) -> f32 {
    if cap <= 0.0 {
        return 0.0;
    }
    let knee = KNEE * cap;
    let size = x.abs();
    if size <= knee {
        return x;
    }
    let room = cap - knee;
    (knee + room * ((size - knee) / room).tanh()).copysign(x)
}

/// **The play's envelope** `age` ticks in: a quarter sine up over `rise`,
/// then `1 − 3t² + 2t³` down over `settle`, zero after.
#[must_use]
pub fn envelope(age: f32, rise: f32, settle: f32) -> f32 {
    if age < rise {
        return (std::f32::consts::FRAC_PI_2 * age / rise.max(1e-3)).sin();
    }
    let t = (age - rise) / settle.max(1e-3);
    if t >= 1.0 {
        return 0.0;
    }
    1.0 - t * t * (3.0 - 2.0 * t)
}

/// One kick playing.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Playing {
    amplitude: Kick,
    rise: f32,
    settle: f32,
    age: u32,
}

impl Playing {
    fn now(&self) -> Kick {
        self.amplitude
            .scaled(envelope(self.age as f32, self.rise, self.settle))
    }

    fn done(&self) -> bool {
        self.age as f32 >= self.rise + self.settle
    }
}

/// **The recoil playing**: the kicks under way, the tube pulses under way
/// (never joined to a kick or to each other), how many steps have started
/// pulses (the roll's side), and the last step's shots, so a step whose
/// shots are the last one's again (a net game's prediction presented twice
/// between its steps) kicks nothing.
#[derive(Debug, Clone, Default)]
pub struct Recoil {
    playing: Vec<Playing>,
    ripple: Vec<Playing>,
    pulses: u32,
    previous: Vec<FiredShot>,
}

impl Recoil {
    /// **Start a kick** of `rise` and `settle` seconds: joined to the last
    /// if that started within [`MERGE_TICKS`]. Held under the cap where the
    /// kicks are summed ([`Self::offset`]), once.
    pub fn start(&mut self, kick: Kick, rise: f32, settle: f32) {
        let (rise, settle) = (rise * TICKS_PER_SECOND, settle * TICKS_PER_SECOND);
        if let Some(last) = self.playing.last_mut()
            && last.age <= MERGE_TICKS
        {
            last.amplitude = last.amplitude.plus(kick);
            last.rise = last.rise.max(rise);
            last.settle = last.settle.max(settle);
            return;
        }
        if self.playing.len() == PLAYING_MOST {
            self.playing.remove(0);
        }
        self.playing.push(Playing {
            amplitude: kick,
            rise,
            settle,
            age: 0,
        });
    }

    /// **Start a tube pulse** ([`TUBE`]'s play), never joined to another.
    fn start_pulse(&mut self, kick: Kick) {
        if self.ripple.len() == RIPPLE_MOST {
            self.ripple.remove(0);
        }
        self.ripple.push(Playing {
            amplitude: kick,
            rise: TUBE.rise_seconds * TICKS_PER_SECOND,
            settle: TUBE.settle_seconds * TICKS_PER_SECOND,
            age: 0,
        });
        self.pulses = self.pulses.wrapping_add(1);
    }

    /// `ticks` more of every kick and pulse; the ended dropped.
    pub fn step(&mut self, ticks: u32) {
        for kick in self.playing.iter_mut().chain(self.ripple.iter_mut()) {
            kick.age = kick.age.saturating_add(ticks);
        }
        self.playing.retain(|kick| !kick.done());
        self.ripple.retain(|kick| !kick.done());
    }

    /// Every kick and pulse dropped (the cockpit left, Classic, the lever
    /// at 0).
    pub fn reset(&mut self) {
        self.playing.clear();
        self.ripple.clear();
    }

    /// **The offset now**: the kicks and pulses playing summed and held
    /// under `cap`.
    #[must_use]
    pub fn offset(&self, cap: Kick) -> Kick {
        self.playing
            .iter()
            .chain(&self.ripple)
            .fold(Kick::default(), |sum, kick| sum.plus(kick.now()))
            .capped(cap)
    }

    /// Whether a kick or a pulse plays.
    #[must_use]
    pub fn playing(&self) -> bool {
        !self.playing.is_empty() || !self.ripple.is_empty()
    }

    /// **This step's shots** (`MechState::last_shots`, of the player's
    /// Mech whose `slots` they index), unless they are the last step's
    /// again: the first of each cycle that kicks, summed into one kick at
    /// `strength` and started; and every missile that [`ripples`], summed
    /// into one tube pulse at `strength` times `ripple` and started.
    /// **A laser starts neither.** `strength` 0 starts nothing and keeps
    /// the shots seen. What was started, if anything.
    pub fn observe(
        &mut self,
        shots: &[FiredShot],
        slots: &[WeaponSlot],
        strength: f32,
        ripple: f32,
    ) -> Option<Kick> {
        if !shots.is_empty() && shots == self.previous.as_slice() {
            return None;
        }
        self.previous = shots.to_vec();
        if strength <= 0.0 {
            return None;
        }
        let mut sum = Kick::default();
        let mut timing: Option<(f32, f32)> = None;
        let mut tubes = Kick::default();
        let mut tubed = false;
        // The roll's side for this step's pulse: the other way each step.
        let roll_side = if self.pulses % 2 == 0 { 1.0 } else { -1.0 };
        for shot in shots {
            let Some(slot) = slots.get(shot.slot) else {
                continue;
            };
            let class = &slot.mount.class;
            let side = Side::of(slot.mount.location);
            if ripple > 0.0 && ripples(class) {
                let pulse = kick_of(TUBE, 1.0, side);
                tubes = tubes.plus(Kick {
                    roll: TUBE.roll_degrees * roll_side,
                    ..pulse
                });
                tubed = true;
            }
            if !shot.first_of_cycle {
                continue;
            }
            let name = slot
                .mount
                .catalog_index
                .and_then(mercs_sim::weapon_catalog::entry_at)
                .map(|entry| entry.name);
            let Some(kind) = class_of(class, name) else {
                continue;
            };
            let shape = kind.shape();
            sum = sum.plus(kick_of(shape, weight(class, kind), side));
            timing = Some(
                timing.map_or((shape.rise_seconds, shape.settle_seconds), |(r, s)| {
                    (r.max(shape.rise_seconds), s.max(shape.settle_seconds))
                }),
            );
        }
        let pulse = tubes.scaled(strength * ripple);
        if tubed {
            self.start_pulse(pulse);
        }
        let Some((rise, settle)) = timing else {
            return tubed.then_some(pulse);
        };
        let kick = sum.scaled(strength);
        self.start(kick, rise, settle);
        Some(kick.plus(if tubed { pulse } else { Kick::default() }))
    }
}

/// **Whether the recoil plays, and how hard**: the lever's `strength` under
/// the Enhanced HUD, none in Classic whatever the lever, and none in a
/// headset unless its setting (`vr`) asks.
#[must_use]
pub fn in_force(enhanced: bool, headset: bool, vr: bool, strength: f32) -> f32 {
    if !enhanced || (headset && !vr) || !strength.is_finite() {
        return 0.0;
    }
    strength.clamp(0.0, MAX_STRENGTH)
}

/// **The lever's word as a strength**: unset or empty [`DEFAULT_STRENGTH`],
/// `off` none, a number held inside `0..=MAX_STRENGTH`; any other word the
/// default, said.
#[must_use]
pub fn strength_from(word: Option<&str>) -> f32 {
    factor_from(LEVER, word)
}

/// A lever's word as a factor: unset or empty [`DEFAULT_STRENGTH`], `off`
/// none, a number held inside `0..=MAX_STRENGTH`; any other word the
/// default, said.
pub(crate) fn factor_from(lever: &str, word: Option<&str>) -> f32 {
    let Some(word) = word.map(str::trim).filter(|w| !w.is_empty()) else {
        return DEFAULT_STRENGTH;
    };
    if word.eq_ignore_ascii_case("off") {
        return 0.0;
    }
    match word.parse::<f32>() {
        Ok(v) if v.is_finite() => v.clamp(0.0, MAX_STRENGTH),
        _ => {
            println!("recoil: {lever}={word} does not read; {DEFAULT_STRENGTH} taken");
            DEFAULT_STRENGTH
        }
    }
}

/// [`strength_from`] the environment's word, read once a run.
#[must_use]
pub fn strength() -> f32 {
    static STRENGTH: std::sync::OnceLock<f32> = std::sync::OnceLock::new();
    *STRENGTH.get_or_init(|| strength_from(std::env::var(LEVER).ok().as_deref()))
}

/// **The ripple's factor** ([`RIPPLE_LEVER`]'s word, read as
/// [`strength_from`] reads its own).
#[must_use]
pub fn ripple_from(word: Option<&str>) -> f32 {
    factor_from(RIPPLE_LEVER, word)
}

/// [`ripple_from`] the environment's word, read once a run.
#[must_use]
pub fn ripple_strength() -> f32 {
    static RIPPLE: std::sync::OnceLock<f32> = std::sync::OnceLock::new();
    *RIPPLE.get_or_init(|| ripple_from(std::env::var(RIPPLE_LEVER).ok().as_deref()))
}

/// **The class a record's mount takes where the recoil plays**: Enhanced's
/// pace (`Rules::ENHANCED.weapon_pace`, the range pass), so an LRM-15's
/// missiles ripple at the LRM-20's 11 ticks as they do in flight.
#[must_use]
pub fn enhanced_class(index: u32) -> Option<WeaponClass> {
    use mercs_campaign::ruleset::WeaponPace as Column;
    use mercs_sim::weapons::WeaponPace;
    let class = mercs_sim::weapon_catalog::class(index)?;
    // The column's pace as the session hands it to the simulation.
    let pace = match mercs_campaign::ruleset::Rules::ENHANCED.weapon_pace {
        Column::Recovered => WeaponPace::Recovered,
        Column::Retimed => WeaponPace::Retimed,
        Column::Rebalanced => WeaponPace::Rebalanced,
        Column::Ranged => WeaponPace::Ranged,
    };
    Some(mercs_sim::weapons::paced(class, Some(index), pace))
}

/// One projectile of slot 0 leaving, the `ordinal`th of its cycle (only
/// the slot and the cycle's first are read here).
fn leaving(ordinal: usize, per_cycle: usize) -> FiredShot {
    let zero = mercs_sim::movement::Vector3 {
        x: 0.0,
        y: 0.0,
        z: 0.0,
    };
    FiredShot {
        slot: 0,
        target: None,
        origin: zero,
        direction: zero,
        velocity: zero,
        acceleration: zero,
        damage: 0.0,
        heat_payload: 0.0,
        impact_effect: 0,
        muzzle_effects: [0; 2],
        lifetime_ticks: 0,
        cadence_remainder: 0,
        weapon_type: 0,
        streak: false,
        aim_point: None,
        first_of_cycle: ordinal % per_cycle.max(1) == 0,
    }
}

/// **A record's cycle as the cockpit plays it**: the record (its mount
/// under [`enhanced_class`], on `side`) fired once through the
/// simulation's firing loop ([`leaving_ticks`]), each tick's projectiles
/// observed as the client's step observes them, from the first one's tick
/// to `ticks` after it; the offset each tick (index 0 is the first
/// missile's). `None` where the record does not read, or neither kicks
/// nor ripples.
#[must_use]
pub fn play(name: &str, side: Side, strength: f32, ripple: f32, ticks: u32) -> Option<Vec<Kick>> {
    let index = mercs_sim::weapon_catalog::index_of(name)?;
    let class = enhanced_class(index)?;
    if class_of(&class, Some(name)).is_none() && !ripples(&class) {
        return None;
    }
    let location = match side {
        Side::Left => 4,
        Side::Centre => 2,
        Side::Right => 5,
    };
    let slots = vec![WeaponSlot::new(mount(class, Some(index), location))];
    let leaves = leaving_ticks(&class);
    let first = *leaves.first()?;
    let per_cycle = class.projectiles_per_cycle.max(1) as usize;
    let mut recoil = Recoil::default();
    let mut trace = Vec::with_capacity(ticks as usize + 1);
    for tick in first..=first + ticks {
        if tick > first {
            recoil.step(1);
        }
        let shots: Vec<FiredShot> = leaves
            .iter()
            .enumerate()
            .filter(|&(_, &t)| t == tick)
            .map(|(ordinal, _)| leaving(ordinal, per_cycle))
            .collect();
        recoil.observe(&shots, &slots, strength, ripple);
        trace.push(recoil.offset(CAP.scaled(strength)));
    }
    Some(trace)
}

/// **A render's kick** ([`SELFTEST_LEVER`]): the record named in
/// `word` (`AC20,60` or `cerPPC,40,left`), at `strength` (and the ripple's
/// lever), held its milliseconds after its first projectile left
/// ([`play`]: a launcher's later missiles and their ripple with it); with
/// the record's own side unknown, the right unless the word says. Its
/// class (`None` for a launcher that only ripples), the ticks and the
/// offset. `None` where the record does not read, or neither kicks nor
/// ripples.
#[must_use]
pub fn held(word: &str, strength: f32) -> Option<(Option<Class>, u32, Kick)> {
    let mut parts = word.split(',').map(str::trim);
    let name = parts.next()?;
    let ms: f32 = parts.next()?.parse().ok()?;
    let side = match parts.next().map(str::to_ascii_lowercase).as_deref() {
        Some("left") => Side::Left,
        Some("centre" | "center") => Side::Centre,
        _ => Side::Right,
    };
    let index = mercs_sim::weapon_catalog::index_of(name)?;
    let kind = class_of(&enhanced_class(index)?, Some(name));
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let ticks = (ms.max(0.0) / 1000.0 * TICKS_PER_SECOND).round() as u32;
    let trace = play(name, side, strength, ripple_strength(), ticks)?;
    Some((kind, ticks, *trace.last()?))
}

/// **The push back in the world's axes**: `units` against the torso's
/// facing at `heading_degrees` (the camera's forward at a heading is
/// `(sin, 0, cos)`).
#[must_use]
pub fn push_world(units: f32, heading_degrees: f32) -> [f32; 3] {
    let (sin, cos) = heading_degrees.to_radians().sin_cos();
    [-sin * units, 0.0, -cos * units]
}

/// **`up` rolled `degrees` about `forward`**, positive onto the pilot's
/// left shoulder, as `rolled_up` (`main.rs`) rolls the world's up for the
/// tracked head: Rodrigues' formula.
#[must_use]
pub fn rolled(forward: Vec3, up: Vec3, degrees: f32) -> Vec3 {
    if degrees == 0.0 || forward.length() < 1e-6 {
        return up;
    }
    let axis = forward.normalised();
    let (sin, cos) = (-degrees).to_radians().sin_cos();
    let side = axis.cross(up);
    let along = axis.dot(up) * (1.0 - cos);
    Vec3::new(
        up.x * cos + side.x * sin + axis.x * along,
        up.y * cos + side.y * sin + axis.y * along,
        up.z * cos + side.z * sin + axis.z * along,
    )
}

/// **The turn from one camera to another**, applied to a view's axes: a
/// vector's parts along the first camera's right, up and forward, laid on
/// the second's. The cockpit's pass takes a view's forward and up through
/// the turn from the kicked camera to the one without the kick's turn.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Turn {
    from: [Vec3; 3],
    to: [Vec3; 3],
}

/// A camera's axes along `forward` with `up`: right, up, forward,
/// orthonormal.
fn axes(forward: Vec3, up: Vec3) -> [Vec3; 3] {
    let f = forward.normalised();
    let right = up.cross(f).normalised();
    let up = f.cross(right);
    [right, up, f]
}

impl Turn {
    /// From the camera along `forward` and `up` to the one along
    /// `to_forward` and `to_up`.
    #[must_use]
    pub fn between(forward: Vec3, up: Vec3, to_forward: Vec3, to_up: Vec3) -> Self {
        Self {
            from: axes(forward, up),
            to: axes(to_forward, to_up),
        }
    }

    /// `v` turned.
    #[must_use]
    pub fn apply(&self, v: Vec3) -> Vec3 {
        let c = self.from.map(|axis| axis.dot(v));
        (0..3).fold(Vec3::new(0.0, 0.0, 0.0), |sum, k| {
            Vec3::new(
                sum.x + self.to[k].x * c[k],
                sum.y + self.to[k].y * c[k],
                sum.z + self.to[k].z * c[k],
            )
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn named(name: &str) -> Option<Class> {
        let entry = mercs_sim::weapon_catalog::index_of(name)
            .and_then(mercs_sim::weapon_catalog::entry_at)
            .unwrap_or_else(|| panic!("{name} is a record"));
        class_of(&entry.class, Some(entry.name))
    }

    /// **The census**: every record printed with its class and ripple,
    /// and the set that kicks exactly the owner's list: AC/10, AC/20, the
    /// LB-X, the AC/5 and Ultra AC/5, the PPC, the Gauss rifle, Arrow IV,
    /// the SRM-6's salvo and the heavy salvos, Inner Sphere and Clan; the
    /// set that ripples every SRM and LRM launcher.
    #[test]
    fn the_census_kicks_the_owners_list_and_nothing_else() {
        let census = census();
        assert_eq!(census.len(), mercs_sim::weapon_catalog::CATALOG_LEN);
        for (index, name, kick, ripple) in &census {
            let class = mercs_sim::weapon_catalog::class(*index).unwrap();
            println!(
                "recoil census: {index:>2} {name:<8} type {:>2} damage {:>6.1} x{:<2} cadence {:>3} -> {}",
                class.weapon_type,
                class.damage_per_projectile,
                class.projectiles_per_cycle,
                class.cadence_ticks,
                census_words(*kick, *ripple)
            );
        }
        let kicking: Vec<(&str, Class)> = census
            .iter()
            .filter_map(|(_, name, class, _)| class.map(|c| (*name, c)))
            .collect();
        use Class::*;
        let expected = [
            ("cLRM20", HeavySalvo),
            ("cLRM15", HeavySalvo),
            ("cSRM6", Salvo),
            ("cSSRM6", Salvo),
            ("cGAUSS", Gauss),
            ("cLBAC2", LightAutocannon),
            ("cLBAC5", LightAutocannon),
            ("cLBAC10", Autocannon10),
            ("cLBAC20", Autocannon20),
            ("cuAC5", LightAutocannon),
            ("cuAC10", Autocannon10),
            ("cuAC20", Autocannon20),
            ("cerPPC", Ppc),
            ("cArrowIV", ArrowIv),
            ("LRM20", HeavySalvo),
            ("LRM15", HeavySalvo),
            ("SRM6", Salvo),
            ("GAUSS", Gauss),
            ("AC5", LightAutocannon),
            ("AC10", Autocannon10),
            ("AC20", Autocannon20),
            ("uAC5", LightAutocannon),
            ("LBAC10", Autocannon10),
            ("erPPC", Ppc),
            ("PPC", Ppc),
            ("ArrowIV", ArrowIv),
        ];
        assert_eq!(kicking, expected);
        let rippling: Vec<&str> = census
            .iter()
            .filter(|(_, _, _, ripple)| *ripple)
            .map(|(_, name, _, _)| *name)
            .collect();
        assert_eq!(
            rippling,
            [
                "cLRM20", "cLRM15", "cLRM10", "cLRM5", "cSRM6", "cSRM4", "cSRM2", "cSSRM6",
                "cSSRM4", "cSSRM2", "cInfSRM", "cInfSSRM", "LRM20", "LRM15", "LRM10", "LRM5",
                "SRM6", "SRM4", "SRM2", "SSRM2", "Inf SRM", "InfSSRM",
            ]
        );
        // The neighbours that must stay still: the AC/2s, the machine guns,
        // the AMS, the smaller SRMs and LRMs (they ripple alone), the
        // flamers, the Clan nuke, the torpedo and NARC.
        for name in [
            "AC2", "cuAC2", "MGun", "cMGun", "AMS", "cAMS", "SRM4", "cSSRM4", "LRM10", "cLRM10",
            "LRM5", "cNUKE", "cTorpedo", "NARC", "cNARC", "FLAMER", "cFLAMER",
        ] {
            assert_eq!(named(name), None, "{name} does not kick");
        }
        // **The Clan nuke never** (the owner: "can't be fired by a Mech"):
        // one missile, so neither a salvo nor a ripple.
        let nuke = mercs_sim::weapon_catalog::index_of("cNUKE").unwrap();
        assert!(!ripples(&mercs_sim::weapon_catalog::class(nuke).unwrap()));
        // An LRM-15 is three quarters of an LRM-20's salvo, an SRM-6 whole.
        let lrm15 = mercs_sim::weapon_catalog::class(36).unwrap();
        assert!((weight(&lrm15, HeavySalvo) - 0.75).abs() < 1e-6);
        // **Flight's classes are the census's**: under every pace the
        // simulation lays on a mount (Enhanced's damage rows among them),
        // every record kicks and ripples as its record does.
        use mercs_sim::weapons::{WeaponPace, paced};
        for (index, name, kick, ripple) in &census {
            let record = mercs_sim::weapon_catalog::class(*index).unwrap();
            for pace in [
                WeaponPace::Recovered,
                WeaponPace::Retimed,
                WeaponPace::Rebalanced,
                WeaponPace::Ranged,
            ] {
                let class = paced(record, Some(*index), pace);
                assert_eq!(class_of(&class, Some(name)), *kick, "{name} under {pace:?}");
                assert_eq!(ripples(&class), *ripple, "{name} under {pace:?}");
            }
        }
    }

    /// **The new classes' sizes, the owner's words**: the AC/5 the light
    /// LB-X's tap; the SRM-6 lighter than an LRM-15 on every channel; Arrow
    /// IV at or above the AC/20 on every channel, a single one under the
    /// cap's knee; a tube pulse under the light tap.
    #[test]
    fn the_new_classes_sit_where_he_put_them() {
        assert_eq!(named("AC5"), named("cLBAC5"));
        let lrm15 = HEAVY_SALVO_DAMAGE / HEAVY_SALVO_REFERENCE;
        let ch = |s: Shape, w: f32| kick_of(s, w, Side::Left).channels().map(f32::abs);
        let (srm, lrm) = (ch(SALVO, 1.0), ch(HEAVY_SALVO, lrm15));
        assert!((0..4).all(|i| srm[i] < lrm[i]), "{srm:?} against {lrm:?}");
        let (arrow, ac20) = (ch(ARROW_IV, 1.0), ch(AUTOCANNON_20, 1.0));
        assert!((0..4).all(|i| arrow[i] >= ac20[i]), "{arrow:?}");
        let one = kick_of(ARROW_IV, 1.0, Side::Left);
        assert_eq!(one.capped(CAP), one, "under the knee");
        let (tube, tap) = (ch(TUBE, 1.0), ch(LIGHT_AUTOCANNON, 1.0));
        assert!((0..4).all(|i| tube[i] < tap[i]), "{tube:?}");
    }

    /// **Lasers never kick, ever** (the owner, 2026-12-04): every laser
    /// record, standard, ER and pulse, Inner Sphere and Clan, under every
    /// pace, neither kicks nor ripples; and any future laser, known by its
    /// type, does not either however it is built (a laser of an AC/20's
    /// damage, a twenty-beam cycle, an LB-X's name).
    #[test]
    fn lasers_never_kick() {
        let lasers: Vec<(u32, &str)> = census()
            .iter()
            .map(|&(index, name, _, _)| (index, name))
            .filter(|&(index, _)| is_laser(&mercs_sim::weapon_catalog::class(index).unwrap()))
            .collect();
        let names: Vec<&str> = lasers.iter().map(|&(_, name)| name).collect();
        println!("recoil: the lasers {names:?}");
        assert_eq!(
            names,
            [
                "cerLLAS", "cerMLAS", "cerSLAS", "cLPLAS", "cMPLAS", "cSPLAS", "erLLAS", "LLAS",
                "MLAS", "SLAS", "LPLAS", "MPLAS", "SPLAS"
            ]
        );
        for (index, name) in &lasers {
            for pace in [
                mercs_sim::weapons::WeaponPace::Recovered,
                mercs_sim::weapons::WeaponPace::Ranged,
            ] {
                let class = mercs_sim::weapons::paced(
                    mercs_sim::weapon_catalog::class(*index).unwrap(),
                    Some(*index),
                    pace,
                );
                assert_eq!(class_of(&class, Some(name)), None, "{name}");
                assert!(!ripples(&class), "{name}");
            }
            // Fired, a whole cycle observed: nothing starts.
            assert!(play(name, Side::Right, MAX_STRENGTH, MAX_STRENGTH, 400).is_none());
            let class = enhanced_class(*index).unwrap();
            let slots = vec![WeaponSlot::new(mount(class, Some(*index), 5))];
            let mut recoil = Recoil::default();
            for (i, _) in leaving_ticks(&class).iter().enumerate() {
                let fired = leaving(i, class.projectiles_per_cycle as usize);
                assert!(
                    recoil
                        .observe(&[fired], &slots, MAX_STRENGTH, MAX_STRENGTH)
                        .is_none()
                );
                recoil.step(1);
                recoil.observe(&[], &slots, MAX_STRENGTH, MAX_STRENGTH);
            }
            assert!(!recoil.playing(), "{name}");
        }
        let lbx = mercs_sim::weapon_catalog::class(15).unwrap();
        for weapon_type in LASER_TYPES {
            let future = WeaponClass {
                weapon_type,
                damage_per_projectile: 50.0,
                projectiles_per_cycle: 20,
                ..lbx
            };
            assert_eq!(class_of(&future, Some("LBAC20")), None);
            assert!(!ripples(&future));
        }
    }

    /// **How a salvo's missiles leave, and the ripple on each**: every SRM
    /// and LRM launcher fired once through the simulation's own firing
    /// loop, under the records and under Enhanced's pace. The missiles
    /// leave one at a time, `cadence_ticks` apart (none together), and
    /// each starts one tube pulse on its own tick; the salvo's kick, where
    /// its class has one, starts once, with the first.
    #[test]
    fn each_missile_ripples_as_it_leaves_the_tube() {
        for (index, name, kick, ripple) in census() {
            if !ripple {
                continue;
            }
            for (pace, class) in [
                ("records", mercs_sim::weapon_catalog::class(index).unwrap()),
                ("Enhanced", enhanced_class(index).unwrap()),
            ] {
                let leaves = leaving_ticks(&class);
                let count = class.projectiles_per_cycle as usize;
                assert_eq!(leaves.len(), count, "{name}");
                let gaps: Vec<u32> = leaves.windows(2).map(|w| w[1] - w[0]).collect();
                assert!(
                    gaps.iter().all(|&g| g == class.cadence_ticks as u32),
                    "{name}: {gaps:?}"
                );
                let span = leaves[count - 1] - leaves[0];
                println!(
                    "recoil ripple: {name:<8} {pace:<8} {count:>2} missiles {:>2} ticks ({:>3.0} ms) apart, the first {:>2} ticks after the trigger, the last {:>4.0} ms after the first",
                    class.cadence_ticks,
                    class.cadence_ticks as f32 * 1000.0 / TICKS_PER_SECOND,
                    leaves[0],
                    span as f32 * 1000.0 / TICKS_PER_SECOND,
                );
                // Observed as the client's step does: one pulse a missile,
                // on its tick; the kick once.
                let slots = vec![WeaponSlot::new(mount(class, Some(index), 5))];
                let mut recoil = Recoil::default();
                let mut pulses_at = Vec::new();
                let mut kicks = 0;
                for tick in leaves[0]..=leaves[count - 1] + 30 {
                    recoil.step(1);
                    let shots: Vec<FiredShot> = leaves
                        .iter()
                        .enumerate()
                        .filter(|&(_, &t)| t == tick)
                        .map(|(i, _)| leaving(i, count))
                        .collect();
                    let (before, kicks_before) = (recoil.pulses, recoil.playing.len());
                    recoil.observe(&shots, &slots, 1.0, 1.0);
                    if recoil.pulses > before {
                        pulses_at.push(tick);
                    }
                    kicks += recoil.playing.len().saturating_sub(kicks_before);
                }
                assert_eq!(pulses_at, leaves, "{name}: a pulse a missile, on its tick");
                assert_eq!(kicks, usize::from(kick.is_some()), "{name}: the kick once");
            }
        }
        // Enhanced's LRM-15 and LRM-10 ripple at the LRM-20's 11 ticks.
        for name in ["LRM15", "LRM10", "cLRM15", "cLRM10"] {
            let index = mercs_sim::weapon_catalog::index_of(name).unwrap();
            assert_eq!(enhanced_class(index).unwrap().cadence_ticks, 11, "{name}");
        }
    }

    /// **One LRM-20 salvo's ripple, tick by tick**: the kick at the first
    /// missile with a pulse on top, then a pulse every 11 ticks that lifts
    /// the view off the kick's settle; the roll changing side pulse to
    /// pulse; the whole under the cap; still after the last pulse settles.
    #[test]
    fn an_lrm20_salvo_shakes_through_its_ripple() {
        let ticks = 260;
        let trace = play("LRM20", Side::Right, 1.0, 1.0, ticks).unwrap();
        let without = play("LRM20", Side::Right, 1.0, 0.0, ticks).unwrap();
        for (t, (k, w)) in trace.iter().zip(&without).enumerate() {
            println!(
                "recoil lrm20: tick {t:>3} ({:>4.0} ms) pitch {:>6.3} roll {:>6.3} push {:>5.2}; the kick alone pitch {:>6.3} roll {:>6.3}",
                t as f32 * 1000.0 / TICKS_PER_SECOND,
                k.pitch_up,
                k.roll,
                k.push,
                w.pitch_up,
                w.roll
            );
        }
        // The first pulse's peak rides on the kick's rise.
        let rise = (TUBE.rise_seconds * TICKS_PER_SECOND).round() as usize;
        assert!(trace[rise].pitch_up > without[rise].pitch_up + 0.5 * TUBE.pitch_up_degrees);
        // Each later missile (every 11 ticks) lifts the view off the kick
        // alone, and the rolls of neighbouring pulses lean opposite ways.
        let mut rolls = Vec::new();
        for m in 1..20 {
            let t = m * 11 + rise;
            let lift = trace[t].pitch_up - without[t].pitch_up;
            assert!(lift > 0.5 * TUBE.pitch_up_degrees, "missile {m}: {lift}");
            rolls.push(trace[t].roll - without[t].roll);
        }
        assert!(rolls.windows(2).all(|w| w[0] * w[1] < 0.0), "{rolls:?}");
        assert!(trace.iter().all(|k| k.pitch_up < CAP.pitch_up));
        assert!(trace.last().unwrap().is_still(), "settled");
        // The ripple's lever at 0 keeps the kick and drops the shake.
        assert!(without[200].is_still() && without[rise].pitch_up > 0.0);
    }

    /// **An SRM-6 salvo**: a kick at the first missile, and five more
    /// pulses each 60 ticks after the last, standing apart once the kick
    /// has settled.
    #[test]
    fn an_srm6_salvo_kicks_once_and_ripples_six_times() {
        let trace = play("SRM6", Side::Left, 1.0, 1.0, 320).unwrap();
        let rise = (TUBE.rise_seconds * TICKS_PER_SECOND).round() as usize;
        for m in 1..6 {
            let (at, before) = (m * 60 + rise, m * 60 - 1);
            // The kick has settled (65 ticks) before the third missile.
            if m >= 2 {
                assert!(trace[before].is_still(), "missile {m}: still before it");
            }
            assert!(
                trace[at].pitch_up > 0.5 * TUBE.pitch_up_degrees,
                "missile {m}"
            );
            assert!(trace[at].yaw > 0.0, "toward the left");
        }
        let peak = (SALVO.rise_seconds * TICKS_PER_SECOND).round() as usize;
        assert!(trace[peak].pitch_up > SALVO.pitch_up_degrees);
    }

    /// **The curve**: a quick rise to the full kick, a smooth return, and
    /// nothing once the settle has run.
    #[test]
    fn a_kick_rises_fast_settles_and_ends() {
        let mut recoil = Recoil::default();
        let full = kick_of(AUTOCANNON_20, 1.0, Side::Centre);
        recoil.start(full, 0.05, 0.32);
        let mut trace = vec![recoil.offset(CAP).pitch_up];
        for _ in 0..80 {
            recoil.step(1);
            trace.push(recoil.offset(CAP).pitch_up);
        }
        let rise = (0.05 * TICKS_PER_SECOND).round() as usize;
        let peak_at = trace
            .iter()
            .enumerate()
            .fold((0, f32::MIN), |a, (i, &p)| if p > a.1 { (i, p) } else { a })
            .0;
        assert!(peak_at.abs_diff(rise) <= 1, "the peak at tick {peak_at}");
        assert!((trace[peak_at] - full.pitch_up).abs() < 0.01);
        // Half the kick in under a third of the rise: fast.
        assert!(trace[rise / 3 + 1] > 0.5 * full.pitch_up, "{trace:?}");
        // Down all the way, never below rest.
        assert!(trace[peak_at..].windows(2).all(|w| w[1] <= w[0] + 1e-6));
        assert!(trace.iter().all(|&p| p >= 0.0));
        assert!(!recoil.playing() && recoil.offset(CAP).is_still());
        assert_eq!(trace[70], 0.0, "ended after its 67 ticks");
    }

    /// **Kicks add to a cap**: an AC/20 fired again before the first settles
    /// reaches further than one, and a run of them never passes the cap;
    /// a single AC/20 is under the knee, untouched.
    #[test]
    fn kicks_add_up_to_a_cap() {
        let one = kick_of(AUTOCANNON_20, 1.0, Side::Centre);
        assert_eq!(one.capped(CAP), one, "under the knee");
        let mut recoil = Recoil::default();
        recoil.start(one, 0.05, 0.32);
        recoil.step(9);
        let single = recoil.offset(CAP).pitch_up;
        let mut highest: f32 = 0.0;
        for _ in 0..12 {
            recoil.step(MERGE_TICKS + 1);
            recoil.start(one, 0.05, 0.32);
            for _ in 0..9 {
                recoil.step(1);
                highest = highest.max(recoil.offset(CAP).pitch_up);
            }
        }
        assert!(highest > single * 1.2, "{highest} against {single}");
        assert!(highest < CAP.pitch_up, "{highest}");
        assert!(soft_cap(100.0, 3.0) <= 3.0 && soft_cap(-100.0, 3.0) >= -3.0);
        assert!(soft_cap(3.0, 3.0) < 3.0 && soft_cap(-3.0, 3.0) > -3.0);
        // At strength 2 the cap is twice as far.
        let twice = one.scaled(2.0).capped(CAP.scaled(2.0));
        assert_eq!(twice, one.scaled(2.0));
    }

    /// **An alpha strike is one kick**: the shots of one step, an AC/20 on
    /// each arm and a PPC in each side torso, start one kick whose yaws and
    /// rolls cancel and whose pitch is held under the cap.
    #[test]
    fn an_alpha_strike_is_one_kick() {
        use mercs_sim::weapons::WeaponMount;
        let mount = |name: &str, location: u8| {
            let index = mercs_sim::weapon_catalog::index_of(name).unwrap();
            WeaponSlot::new(WeaponMount {
                catalog_index: Some(index),
                group: 0,
                location: Some(location),
                original_location: Some(location),
                class: mercs_sim::weapon_catalog::class(index).unwrap(),
                equipment_code: 0,
            })
        };
        let slots = vec![
            mount("AC20", 4),
            mount("AC20", 5),
            mount("PPC", 1),
            mount("PPC", 3),
            mount("MLAS", 2),
        ];
        let shots: Vec<FiredShot> = (0..slots.len()).map(shot).collect();
        let mut recoil = Recoil::default();
        let kick = recoil.observe(&shots, &slots, 1.0, 1.0).unwrap();
        assert!(kick.yaw.abs() < 1e-6 && kick.roll.abs() < 1e-6, "{kick:?}");
        assert!(
            (kick.pitch_up - 2.0 * (AUTOCANNON_20.pitch_up_degrees + PPC.pitch_up_degrees)).abs()
                < 1e-5
        );
        assert_eq!(recoil.playing.len(), 1);
        recoil.step(9);
        let peak = recoil.offset(CAP);
        assert!(peak.pitch_up < CAP.pitch_up && peak.pitch_up > 0.9 * CAP.pitch_up);
        // The same shots again (a prediction presented twice) kick nothing.
        assert!(recoil.observe(&shots, &slots, 1.0, 1.0).is_none());
        // A step of the medium laser alone kicks nothing.
        assert!(recoil.observe(&shots[4..], &slots, 1.0, 1.0).is_none());
        // One arm alone turns the view toward it and rolls away from it.
        let right = recoil.observe(&shots[1..2], &slots, 1.0, 1.0).unwrap();
        assert!(right.yaw < 0.0 && right.roll > 0.0, "{right:?}");
        // Strength 0 kicks nothing but keeps the shots seen.
        let mut off = Recoil::default();
        assert!(off.observe(&shots, &slots, 0.0, 1.0).is_none());
        assert!(!off.playing());
        assert!(
            off.observe(&shots, &slots, 1.0, 1.0).is_none(),
            "seen already"
        );
    }

    fn shot(slot: usize) -> FiredShot {
        FiredShot {
            slot,
            ..leaving(0, 1)
        }
    }

    /// **Classic is untouched**: no strength in force without the Enhanced
    /// HUD at any lever value; a headset none unless its setting asks.
    #[test]
    fn classic_never_kicks_and_a_headset_only_by_its_setting() {
        for lever in [
            None,
            Some("0.5"),
            Some("1"),
            Some("2"),
            Some("4"),
            Some("99"),
        ] {
            let s = strength_from(lever);
            assert_eq!(
                in_force(false, false, false, s),
                0.0,
                "Classic at {lever:?}"
            );
            assert_eq!(in_force(false, true, true, s), 0.0, "Classic at {lever:?}");
            assert_eq!(
                in_force(true, true, false, s),
                0.0,
                "a headset at {lever:?}"
            );
            assert_eq!(in_force(true, true, true, s), s);
            assert_eq!(in_force(true, false, false, s), s);
        }
        assert_eq!(strength_from(None), DEFAULT_STRENGTH);
        assert_eq!(strength_from(Some("off")), 0.0);
        assert_eq!(strength_from(Some("0")), 0.0);
        assert_eq!(strength_from(Some("2")), 2.0);
        assert_eq!(strength_from(Some("99")), MAX_STRENGTH);
        assert_eq!(strength_from(Some("hard")), DEFAULT_STRENGTH);
        // In Classic the step observes at strength 0: nothing plays.
        let mut recoil = Recoil::default();
        let slots = vec![WeaponSlot::new(mercs_sim::weapons::WeaponMount {
            catalog_index: Some(48),
            group: 0,
            location: Some(5),
            original_location: Some(5),
            class: mercs_sim::weapon_catalog::class(48).unwrap(),
            equipment_code: 0,
        })];
        let force = in_force(false, false, false, strength_from(Some("2")));
        assert!(recoil.observe(&[shot(0)], &slots, force, 1.0).is_none());
        assert!(recoil.offset(CAP.scaled(force)).is_still());
        // **Nor the new classes nor the ripple**: an AC/5, an SRM-6, an
        // Arrow IV and an LRM-20's whole salvo at Classic's force, at every
        // ripple lever, play nothing.
        for name in ["AC5", "SRM6", "ArrowIV", "LRM20", "SRM2"] {
            for ripple in [None, Some("1"), Some("4")] {
                let trace = play(name, Side::Left, force, ripple_from(ripple), 400).unwrap();
                assert!(trace.iter().all(|k| k.is_still()), "{name} in Classic");
            }
        }
        // The ripple's lever reads as the strength's.
        assert_eq!(ripple_from(None), DEFAULT_STRENGTH);
        assert_eq!(ripple_from(Some("off")), 0.0);
        assert_eq!(ripple_from(Some("0.5")), 0.5);
        assert_eq!(ripple_from(Some("99")), MAX_STRENGTH);
    }

    /// **The VR setting is off by default.**
    #[test]
    fn the_headsets_recoil_is_off_by_default() {
        assert!(!crate::graphics_settings::Graphics::default().vr_recoil);
    }

    /// **A held kick** for a still reads its record and time, and its
    /// peak is the class's kick.
    #[test]
    fn a_held_kick_reads_its_record() {
        let (class, ticks, kick) = held("AC20,50", 1.0).unwrap();
        assert_eq!(class, Some(Class::Autocannon20));
        assert_eq!(ticks, 9);
        assert!((kick.pitch_up - AUTOCANNON_20.pitch_up_degrees).abs() < 0.01);
        assert!(kick.yaw < 0.0, "the right by default");
        assert!(held("MLAS,50", 1.0).is_none());
        assert!(held("AC20", 1.0).is_none());
        let (_, _, late) = held("cGAUSS,2000", 1.0).unwrap();
        assert!(late.is_still());
        // A launcher that only ripples reads, its class none; the new
        // classes read theirs.
        let (class, _, pulse) = held("LRM10,10", 1.0).unwrap();
        assert!(class.is_none() && pulse.pitch_up > 0.0);
        assert_eq!(held("AC5,0", 1.0).unwrap().0, Some(Class::LightAutocannon));
        assert_eq!(held("ArrowIV,0", 1.0).unwrap().0, Some(Class::ArrowIv));
        assert_eq!(held("SRM6,0", 1.0).unwrap().0, Some(Class::Salvo));
        assert!(held("cNUKE,0", 1.0).is_none());
    }

    /// **The turn back** takes the kicked camera's axes onto the still
    /// one's, and a roll turns the up about the forward.
    #[test]
    fn the_turn_back_lays_the_kicked_axes_on_the_still_ones() {
        let up = Vec3::new(0.0, 1.0, 0.0);
        let still = Vec3::new(0.0, 0.0, 1.0);
        let kicked = Vec3::new(0.05, 0.03, 1.0).normalised();
        let kicked_up = rolled(kicked, up, 0.6);
        let turn = Turn::between(kicked, kicked_up, still, up);
        let f = turn.apply(kicked);
        assert!(f.minus(still).length() < 1e-5, "{f:?}");
        // The up as a camera takes it: its part across the forward.
        let u = turn.apply(kicked_up);
        let across = u.minus(Vec3::new(f.x * u.dot(f), f.y * u.dot(f), f.z * u.dot(f)));
        assert!(across.normalised().minus(up).length() < 1e-4, "{u:?}");
        // A roll to the left tips the up toward the pilot's left (+x when
        // looking along +z).
        let left = rolled(still, up, 5.0);
        assert!(
            left.x > 0.0 && (left.length() - 1.0).abs() < 1e-5,
            "{left:?}"
        );
        let [x, _, z] = push_world(6.0, 0.0);
        assert!(x.abs() < 1e-6 && (z + 6.0).abs() < 1e-6);
    }
}
