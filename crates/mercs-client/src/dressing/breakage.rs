//! **The dressing's props, broken** (item 10 of the remaining tasks; the
//! owner's note of wave 5, "small detail objects (trees, rocks, etc)
//! destructible (destroyed via mech contact or weapon fire)").
//!
//! **Presentation only**, as the props are (the owner's scope answer,
//! 2026-10-25): what breaks a prop is read from the simulation after each
//! step, the live actors' collision boxes, and nothing is written back. A
//! replay breaks the same props because it drives the same actors; the
//! soak, the fight suites and a recording are the same with the dressing on
//! or off.
//!
//! **What breaks, so far**: a Mech's or a ground vehicle's box walking
//! through a prop. A tree topples away from what struck it, pivoting on its
//! foot like a falling rod, quicker the faster the body was moving (the
//! owner, 2026-10-25: "perhaps the fall speed can be influenced by the
//! speed at which the mech or vehicle that runs into it is moving"; a
//! weapon's fall keeps the default), and lies there for the rest of the
//! mission at 85°, as he approved from the first stills; a
//! shrub or a grass tuft is pressed flat and stays flat.
//!
//! **And a shot** ([`Weapon`]): one whose path passes a tree's trunk, or
//! that lands within its weapon's reach of a prop. By the owner's rules
//! (2026-10-25): a large or medium laser, or a flamer, sets a tree burning
//! and topples it in one hit; a small laser sets it burning, and a second
//! hit topples it; a missile, an autocannon, a gauss rifle or a PPC
//! splinters it at the trunk in one hit, and a machine gun in
//! [`MACHINE_GUN_HITS`]. A weapon's tree falls at the default pace along
//! the shot, or away from where the shot landed. A landing shot presses
//! the shrubs and tufts in its reach flat.
//!
//! **A burning tree** ([`burn_at`]) carries flames along its trunk, leaning
//! with it as it falls, chars, and burns up: its leaves and branches thin
//! away to nothing, and its smoke goes on a while after (the owner: "burst
//! into flame and burn as it topple over, eventually buring up on the
//! ground"). A splintered tree breaks into a stump and a falling top and
//! throws its branches and splinters ([`super::splinters`]). A rock
//! shatters into chunks ([`super::rubble`]).
//!
//! **A shrub** ([`Breakage::strike_shrub`]; the owner: "lasers and flamers
//! should set the shrubs burning and heavy weapons fire should shread them.
//! Grass tufts still only flattening is fine"): a laser or a flamer sets it
//! burning, at [`SHRUB_BURN_PACE`] a tree's; a missile, an autocannon, a
//! gauss rifle or a PPC shreds it at once, and a machine gun at its
//! [`SHRUB_MACHINE_GUN_HITS`]th round: it is gone in a burst of twigs and
//! leafy pieces of itself.
//!
//! **Once**: a prop already broken is not broken again, however many ticks
//! a body stands in it (the 181 Hz step against a 60 fps frame).

use std::collections::HashMap;

/// A body that breaks what it walks through: its feet, its heading, and its
/// collision box about the feet, as the simulation's `ActorVolume` holds it
/// (the box's centre and half-sizes in the chassis's own frame).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Body {
    /// Which actor it is, so a body that has not moved is not tested again.
    pub actor: usize,
    pub at: [f64; 3],
    pub heading_degrees: f64,
    pub centre: [f64; 3],
    pub half: [f64; 3],
}

impl Body {
    /// Whether a prop standing at `foot`, `top` tall, comes within `margin`
    /// of the box: the foot turned into the chassis's frame about the box's
    /// centre, and the heights overlapping.
    #[must_use]
    pub fn touches(&self, foot: [f64; 3], margin: f64, top: f64) -> bool {
        let (sin, cos) = self.heading_degrees.to_radians().sin_cos();
        // The chassis's frame to the world's, as `ActorVolume::in_world`
        // turns it: `(x cos + z sin, -x sin + z cos)`.
        let centre = [
            self.at[0] + self.centre[0] * cos + self.centre[2] * sin,
            self.at[1] + self.centre[1],
            self.at[2] - self.centre[0] * sin + self.centre[2] * cos,
        ];
        let (dx, dz) = (foot[0] - centre[0], foot[2] - centre[2]);
        let (x, z) = (dx * cos - dz * sin, dx * sin + dz * cos);
        x.abs() <= self.half[0] + margin
            && z.abs() <= self.half[2] + margin
            && foot[1] <= centre[1] + self.half[1]
            && foot[1] + top >= centre[1] - self.half[1]
    }
}

/// What broke a prop.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cause {
    /// A Mech's or a vehicle's box walked through it.
    Contact,
    /// A laser or a flamer: it burns as it falls.
    Burn,
    /// A missile, an autocannon, a gauss rifle, a PPC or a machine gun's
    /// last hit: it splinters at the trunk.
    Splinter,
    /// A shot landed in its reach (a shrub or a tuft).
    Blast,
    /// A rock broken into chunks ([`super::rubble`]).
    Shatter,
    /// A street car kicked along the road by a foot, whole
    /// ([`super::urban::kicked`]); its [`Break::pace`] how far it slides,
    /// metres.
    Kick,
    /// A kicked car crushed where it came to rest.
    KickedCrush,
    /// A kicked car burnt where it came to rest (a shot's).
    KickedBurn,
}

impl Cause {
    /// Whether it was kicked first: drawn, touched and shot where it lies.
    #[must_use]
    pub fn kicked(self) -> bool {
        matches!(self, Cause::Kick | Cause::KickedCrush | Cause::KickedBurn)
    }

    /// Whether it burns to its wreck.
    #[must_use]
    pub fn burnt(self) -> bool {
        matches!(self, Cause::Burn | Cause::KickedBurn)
    }
}

/// **What a shot does to a tree**, by its weapon: the projectile's weapon
/// type (the family nibble, `weapons::WeaponClass::weapon_type`) and
/// whether it falls under gravity, which among type 5 is the machine gun
/// (and the `AMS`, a gun only in a recording made before `RULE` 112);
/// the autocannons fly flat.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Weapon {
    /// Type 0, the large and large pulse lasers; type 1, the medium.
    Laser,
    /// Type 2, the small and small pulse lasers.
    SmallLaser,
    /// Type 8.
    Flamer,
    /// Type 5, falling.
    MachineGun,
    /// Type 5 flat (the autocannons, LB-X and ultra), 6 (the PPCs), 7 (the
    /// gauss rifles) and the missiles: 3 and 4 (SRMs and LRMs), 9 (the
    /// torpedo), 10 (the Arrow IV).
    Splinters,
    /// Type 12, the NARC's beacon, and any other: breaks nothing.
    Nothing,
}

/// The machine gun's hits that splinter a tree (the owner: "a few hits ...
/// Not many though").
pub const MACHINE_GUN_HITS: u8 = 3;
/// The small laser's hits that topple a tree: the first sets it burning.
pub const SMALL_LASER_HITS: u8 = 2;
/// The machine gun's rounds that shred a shrub.
pub const SHRUB_MACHINE_GUN_HITS: u8 = 2;
/// How much faster than a tree a shrub burns through its timeline.
pub const SHRUB_BURN_PACE: f64 = 2.0;

impl Weapon {
    #[must_use]
    pub fn of(weapon_type: i32, falls: bool) -> Self {
        match weapon_type {
            0 | 1 => Weapon::Laser,
            2 => Weapon::SmallLaser,
            8 => Weapon::Flamer,
            5 if falls => Weapon::MachineGun,
            3..=7 | 9 | 10 => Weapon::Splinters,
            _ => Weapon::Nothing,
        }
    }
}

/// **How far from a trunk a shot's path passes and still hits it**, world
/// units, beside the trunk's own 40 at the copy's scale: a bolt or a round
/// is about half a metre across, a missile or a PPC's ball more.
#[must_use]
pub fn path_reach(weapon_type: i32) -> f64 {
    match weapon_type {
        3 | 4 | 6 | 9 | 10 => 80.0,
        _ => 50.0,
    }
}

/// **How far from where a shot lands it breaks a prop**, world units: a
/// small blast for the bolts and rounds, more for a PPC, a gauss slug and
/// the missiles, most for the torpedo and the Arrow IV.
#[must_use]
pub fn splash_reach(weapon_type: i32, falls: bool) -> f64 {
    match weapon_type {
        2 => 80.0,
        1 => 120.0,
        0 => 150.0,
        5 if falls => 50.0,
        5 | 7 => 150.0,
        8 => 200.0,
        3 | 6 => 250.0,
        4 => 300.0,
        9 => 400.0,
        10 => 600.0,
        _ => 0.0,
    }
}

/// **One shot's step**: where it was and where it is (or where it struck),
/// its weapon type, whether it falls, and whether it struck this step.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Shot {
    pub from: [f64; 3],
    pub to: [f64; 3],
    pub weapon_type: i32,
    pub falls: bool,
    pub struck: bool,
}

impl Shot {
    #[must_use]
    pub fn weapon(&self) -> Weapon {
        Weapon::of(self.weapon_type, self.falls)
    }

    /// The way along the ground the shot flew, or `None` for one that went
    /// straight up or down.
    #[must_use]
    pub fn along(&self) -> Option<[f64; 2]> {
        let (dx, dz) = (self.to[0] - self.from[0], self.to[2] - self.from[2]);
        let length = dx.hypot(dz);
        (length > 1e-6).then(|| [dx / length, dz / length])
    }

    /// **Whether its path passes a trunk**: the point of the path nearest
    /// the trunk's line along the ground within `reach` of it, at a height
    /// between the foot and three quarters of the tree's `top`.
    #[must_use]
    pub fn passes(&self, foot: [f64; 3], top: f64, reach: f64) -> bool {
        let at = self.nearest(foot);
        (at[0] - foot[0]).hypot(at[2] - foot[2]) <= reach
            && at[1] >= foot[1] - reach
            && at[1] <= foot[1] + top * 0.75
    }

    /// The point of its path nearest a trunk standing at `foot`, along the
    /// ground.
    #[must_use]
    pub fn nearest(&self, foot: [f64; 3]) -> [f64; 3] {
        let (dx, dz) = (self.to[0] - self.from[0], self.to[2] - self.from[2]);
        let length = dx * dx + dz * dz;
        let t = if length < 1e-9 {
            0.0
        } else {
            (((foot[0] - self.from[0]) * dx + (foot[2] - self.from[2]) * dz) / length)
                .clamp(0.0, 1.0)
        };
        std::array::from_fn(|i| self.from[i] + (self.to[i] - self.from[i]) * t)
    }

    /// **Whether where it struck reaches a prop**: within `reach` of the
    /// prop's upright line from its foot to its `top`.
    #[must_use]
    pub fn reaches(&self, foot: [f64; 3], top: f64, reach: f64) -> bool {
        let y = self.to[1].clamp(foot[1], foot[1] + top);
        let d = [self.to[0] - foot[0], self.to[1] - y, self.to[2] - foot[2]];
        (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt() <= reach
    }
}

/// One broken prop: the tick it broke, the way along the ground it falls
/// (a unit vector, `x` and `z`), why, and its fall's length over the
/// default's ([`pace_of`]; 1 for a weapon's).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Break {
    pub tick: i32,
    pub away: [f64; 2],
    pub cause: Cause,
    pub pace: f64,
    /// **Where a splintered tree broke**, world units above its foot: its
    /// stump stands below, its top falls from there
    /// ([`super::splinters::top_rows`]). `0` for a tree that falls whole.
    pub cut: f64,
}

/// A tree come down, for its sound ([`super::fall_sound`]): its foot, its
/// height, metres, and its fall's pace ([`Break::pace`]).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Fall {
    pub at: [f64; 3],
    pub metres: f64,
    pub pace: f64,
}

/// A metal street or roof prop toppled, for its sound
/// ([`super::metal_fall`]): its foot, the tick it lands on, whether it
/// stood on a roof, and how tall it is, metres.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MetalFall {
    pub at: [f64; 3],
    pub lands: i32,
    pub roof: bool,
    pub metres: f64,
}

/// A street prop crushed under a foot, for its sound: where, and whether
/// it blew up ([`super::urban::Stomp::Explode`]).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Crush {
    pub at: [f64; 3],
    pub explodes: bool,
}

/// Falls kept for the next sound pass at most: a grove walked through is a
/// few, so this only bounds a run whose sound pass never comes (a review).
pub const FALLS_KEPT: usize = 16;

/// The flight's broken props, by copy, where each body was last tested,
/// how fast each is moving, and the trees broken since the last sound pass.
#[derive(Debug, Default)]
pub struct Breakage {
    pub broken: HashMap<u32, Break>,
    pub falls: Vec<Fall>,
    /// Each body's feet when its box was last tested: a body that has moved
    /// less than [`MOVED`] since is not tested again.
    tested: HashMap<usize, [f64; 3]>,
    /// Each body's feet and tick when last seen, and its speed along the
    /// ground, metres a second, smoothed over about ten steps.
    paces: HashMap<usize, ([f64; 3], i32, f64)>,
    /// The trees burning, by copy, and the tick each caught: a laser's or a
    /// flamer's, standing or fallen.
    pub burning: HashMap<u32, i32>,
    /// Each tree's machine gun and small laser hits so far.
    wear: HashMap<u32, [u8; 2]>,
    /// The splintered trees' bursts of branches and splinters
    /// ([`super::splinters`]).
    pub bursts: Vec<super::splinters::Burst>,
    /// The shattered rocks' chunks, and the machine gun's sparks off rocks
    /// ([`super::rubble`]).
    pub shatters: Vec<super::rubble::Shatter>,
    pub sparks: Vec<super::rubble::Spark>,
    /// The rocks shattered since the last sound pass: where, and which.
    pub cracks: Vec<([f64; 3], u32)>,
    /// The metal props toppled since the last sound pass, and those heard
    /// falling that have not yet landed.
    pub metal_falls: Vec<MetalFall>,
    pub metal_landing: Vec<MetalFall>,
    /// The street props crushed under a foot since the last sound pass.
    pub crushes: Vec<Crush>,
    /// The street props burnt to their wrecks ([`super::urban`]), by copy,
    /// and the tick each caught: their fire and smoke.
    pub wrecks: Vec<(u32, i32)>,
    /// The stomped cars blown up since the debris last took them: where,
    /// and when ([`super::urban::Stomp::Explode`]).
    pub pops: Vec<([f64; 3], i32)>,
    /// The vehicles a foot came down on since the debris last took them,
    /// but those it blew up (a blast throws its own): where, and when, for
    /// a ring of dust ([`super::urban::strike`]).
    pub stomps: Vec<([f64; 3], i32)>,
}

/// How far a body moves, world units, before its box is tested again.
pub const MOVED: f64 = 20.0;

impl Breakage {
    /// **A shot from `weapon` hits tree `index`** at `tick`, falling along
    /// `away`: it may set the tree burning, and the break it makes, if it
    /// fells the tree. A fallen tree a laser or a flamer hits catches fire.
    pub fn strike(
        &mut self,
        index: u32,
        weapon: Weapon,
        away: [f64; 2],
        tick: i32,
    ) -> Option<Break> {
        let fire = matches!(weapon, Weapon::Laser | Weapon::SmallLaser | Weapon::Flamer);
        if fire {
            self.burning.entry(index).or_insert(tick);
        }
        if self.broken.contains_key(&index) {
            return None;
        }
        let wear = self.wear.entry(index).or_default();
        let cause = match weapon {
            Weapon::Laser | Weapon::Flamer => Cause::Burn,
            Weapon::SmallLaser => {
                wear[1] += 1;
                if wear[1] < SMALL_LASER_HITS {
                    return None;
                }
                Cause::Burn
            }
            Weapon::MachineGun => {
                wear[0] += 1;
                if wear[0] < MACHINE_GUN_HITS {
                    return None;
                }
                Cause::Splinter
            }
            Weapon::Splinters => Cause::Splinter,
            Weapon::Nothing => return None,
        };
        let broke = Break {
            tick,
            away,
            cause,
            pace: 1.0,
            cut: 0.0,
        };
        self.broken.insert(index, broke);
        Some(broke)
    }

    /// **A shot from `weapon` hits shrub `index`** at `tick`: a laser or a
    /// flamer sets it burning; a heavy weapon, or the machine gun's
    /// [`SHRUB_MACHINE_GUN_HITS`]th round, shreds it (a pressed shrub too),
    /// putting out any fire. Whether it shredded it now.
    pub fn strike_shrub(&mut self, index: u32, weapon: Weapon, away: [f64; 2], tick: i32) -> bool {
        if self
            .broken
            .get(&index)
            .is_some_and(|b| b.cause == Cause::Splinter)
        {
            return false;
        }
        match weapon {
            Weapon::Laser | Weapon::SmallLaser | Weapon::Flamer => {
                self.burning.entry(index).or_insert(tick);
                return false;
            }
            Weapon::MachineGun => {
                let wear = self.wear.entry(index).or_default();
                wear[0] += 1;
                if wear[0] < SHRUB_MACHINE_GUN_HITS {
                    return false;
                }
            }
            Weapon::Splinters => {}
            Weapon::Nothing => return false,
        }
        self.burning.remove(&index);
        self.broken.insert(
            index,
            Break {
                tick,
                away,
                cause: Cause::Splinter,
                pace: 1.0,
                cut: 0.0,
            },
        );
        true
    }

    /// **A shot of `weapon_type` (falling, for the machine gun) hits rock
    /// `index`** at `tick`: how hard it throws the chunks if it shatters
    /// it ([`super::rubble::throw_of`]); the machine gun's at its
    /// [`super::rubble::MACHINE_GUN_HITS`]th round. A rock breaks once.
    pub fn strike_rock(
        &mut self,
        index: u32,
        weapon_type: i32,
        falls: bool,
        tick: i32,
    ) -> Option<f64> {
        if self.broken.contains_key(&index) {
            return None;
        }
        let throw = super::rubble::throw_of(weapon_type, falls)?;
        if weapon_type == 5 && falls {
            let wear = self.wear.entry(index).or_default();
            wear[0] += 1;
            if wear[0] < super::rubble::MACHINE_GUN_HITS {
                return None;
            }
        }
        self.broken.insert(
            index,
            Break {
                tick,
                away: [1.0, 0.0],
                cause: Cause::Shatter,
                pace: 1.0,
                cut: 0.0,
            },
        );
        Some(throw)
    }

    /// **One more machine gun round on prop `index`**: whether it is the
    /// `needed`th, the one that breaks it.
    pub fn worn(&mut self, index: u32, needed: u8) -> bool {
        let wear = self.wear.entry(index).or_default();
        wear[0] = wear[0].saturating_add(1);
        wear[0] >= needed
    }

    /// A rock shattered, kept for the next sound pass.
    pub fn cracked(&mut self, at: [f64; 3], rock: u32) {
        self.cracks.push((at, rock));
        let excess = self.cracks.len().saturating_sub(FALLS_KEPT);
        self.cracks.drain(..excess);
    }

    /// A street prop crushed under a foot at `at`, blown up or not, kept
    /// for the next sound pass.
    pub fn crushed(&mut self, at: [f64; 3], explodes: bool) {
        self.crushes.push(Crush { at, explodes });
        let excess = self.crushes.len().saturating_sub(FALLS_KEPT);
        self.crushes.drain(..excess);
    }

    /// A metal prop toppled, kept for the next sound pass.
    pub fn toppled_metal(&mut self, fall: MetalFall) {
        self.metal_falls.push(fall);
        let excess = self.metal_falls.len().saturating_sub(FALLS_KEPT);
        self.metal_falls.drain(..excess);
    }

    /// **The metal falls to hear** at `tick`: those toppled since the last
    /// pass, which start falling; and those landed by `tick`, which hit the
    /// ground. A fall started is kept until it lands.
    pub fn metal_due(&mut self, tick: i32) -> (Vec<MetalFall>, Vec<MetalFall>) {
        let started = std::mem::take(&mut self.metal_falls);
        self.metal_landing.extend(&started);
        let excess = self.metal_landing.len().saturating_sub(FALLS_KEPT);
        self.metal_landing.drain(..excess);
        let (landed, falling) = self
            .metal_landing
            .iter()
            .partition(|fall| fall.lands <= tick);
        self.metal_landing = falling;
        (started, landed)
    }

    /// A tree come down, kept for the next sound pass.
    pub fn fell(&mut self, fall: Fall) {
        self.falls.push(fall);
        let excess = self.falls.len().saturating_sub(FALLS_KEPT);
        self.falls.drain(..excess);
    }

    /// **How fast `body` moves**, metres a second along the ground, from
    /// where it was when last seen: measured here rather than read off the
    /// simulation, so a Mech, a vehicle and a review's placed Mech are
    /// measured alike. Call once a step for every body.
    pub fn track(&mut self, body: &Body, tick: i32) -> f64 {
        let speed = match self.paces.get(&body.actor) {
            Some(&(at, then, speed)) if tick > then => {
                let metres = (body.at[0] - at[0]).hypot(body.at[2] - at[2]) / 100.0;
                let now = metres * STEPS_PER_SECOND / f64::from(tick - then);
                speed + (now - speed) * 0.1
            }
            Some(&(_, _, speed)) => speed,
            None => 0.0,
        };
        self.paces.insert(body.actor, (body.at, tick, speed));
        speed
    }

    /// Whether `body` has moved far enough since its last test to be
    /// tested again; notes where it is if so.
    pub fn moved(&mut self, body: &Body) -> bool {
        match self.tested.get(&body.actor) {
            Some(last)
                if (body.at[0] - last[0]).hypot(body.at[2] - last[2]) < MOVED
                    && (body.at[1] - last[1]).abs() < MOVED =>
            {
                false
            }
            _ => {
                self.tested.insert(body.actor, body.at);
                true
            }
        }
    }
}

/// The simulation's steps a second.
pub const STEPS_PER_SECOND: f64 = 181.0;

/// **A burning tree's timeline**, seconds from when it caught: its flames
/// grow over [`BURN_GROW`], burn at full until [`BURN_FULL`], die down by
/// [`BURN_OUT`]; its smoke goes on to [`BURN_SMOKE`]. It chars over
/// [`BURN_CHAR`] and is consumed between [`BURN_CONSUME`]'s two times.
pub const BURN_GROW: f64 = 2.0;
pub const BURN_FULL: f64 = 22.0;
pub const BURN_OUT: f64 = 28.0;
pub const BURN_SMOKE: f64 = 43.0;
pub const BURN_CHAR: f64 = 10.0;
pub const BURN_CONSUME: [f64; 2] = [12.0, 24.0];
/// The share of its colour a charred tree keeps.
pub const CHARRED: f64 = 0.16;

/// **Where a burning tree is in its burning**, `seconds` after it caught.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Burn {
    /// The flames' size, `0` to `1`.
    pub flames: f64,
    /// The smoke's, `0` to `1`, once the flames are down.
    pub smoke: f64,
    /// The share of its colour it keeps.
    pub colour: f64,
    /// The share of its leaves and branches left; `0` is gone.
    pub left: f64,
}

/// [`Burn`] at `seconds` after the tree caught.
#[must_use]
pub fn burn_at(seconds: f64) -> Burn {
    let ramp = |a: f64, b: f64| ((seconds - a) / (b - a)).clamp(0.0, 1.0);
    let flames = if seconds < BURN_FULL {
        ramp(0.0, BURN_GROW)
    } else {
        1.0 - ramp(BURN_FULL, BURN_OUT)
    };
    let smoke = if seconds < BURN_OUT {
        ramp(BURN_FULL, BURN_OUT)
    } else {
        1.0 - ramp(BURN_OUT, BURN_SMOKE)
    };
    Burn {
        flames,
        smoke,
        colour: 1.0 - (1.0 - CHARRED) * ramp(0.0, BURN_CHAR),
        left: 1.0 - ramp(BURN_CONSUME[0], BURN_CONSUME[1]),
    }
}

/// **A contact's fall over the default's**, for a body moving `speed`
/// metres a second: 1 at the review's walk the owner approved (6 units a
/// step, 10.9 m/s), shorter by the square root as the body is faster, from
/// a 4 m/s nudge (1.65, about 3.6 s for a ten-metre tree) to 30 m/s (0.6,
/// about 1.3 s).
#[must_use]
pub fn pace_of(speed: f64) -> f64 {
    (APPROVED_SPEED / speed.clamp(4.0, 30.0)).sqrt()
}

/// The walk of the stills the owner approved, metres a second.
const APPROVED_SPEED: f64 = 6.0 * STEPS_PER_SECOND / 100.0;

/// The lean a toppled tree comes to rest at, radians from upright: short
/// of flat, as a crown holds a trunk off the ground.
pub const REST: f64 = 1.48;

/// **How far a toppled tree leans**, radians, `seconds` after it broke,
/// taking `fall` seconds to come down ([`fall_seconds`] by its height). It
/// tips like a rod pivoting on its foot, pushed: slowly at first, then
/// faster, landing after `fall`, then a small rebound off the ground that
/// dies away.
#[must_use]
pub fn lean(seconds: f64, fall: f64) -> f64 {
    lean_to(seconds, fall, REST)
}

/// [`lean`], coming to rest at `rest` radians from upright: a street
/// prop's pole lies flat, with no crown to hold it up.
#[must_use]
pub fn lean_to(seconds: f64, fall: f64, rest: f64) -> f64 {
    if seconds <= 0.0 {
        return 0.0;
    }
    if seconds < fall {
        let u = seconds / fall;
        return rest * (0.2 * u + 0.8 * u * u);
    }
    let after = seconds - fall;
    let rebound = 0.06 * (after * std::f64::consts::PI / 0.35).sin() * (-after * 4.0).exp();
    rest - rebound.max(0.0)
}

/// The seconds a tree `metres` tall takes to come down: about two for a
/// ten-metre tree, longer for a taller one.
#[must_use]
pub fn fall_seconds(metres: f64) -> f64 {
    0.5 * metres.max(1.0).sqrt() + 0.6
}

/// The share of its height a pressed shrub or tuft keeps, `seconds` after
/// it was walked through: down to a quarter in a fifth of a second.
#[must_use]
pub fn pressed(seconds: f64) -> f64 {
    1.0 - 0.75 * (seconds / 0.2).clamp(0.0, 1.0)
}

/// **A copy's basis turned to lean `angle` along `away`**: the three
/// columns (right, up, forward, each already scaled) rotated about the
/// horizontal axis across the fall, through the foot, so up tips toward
/// `away`.
#[must_use]
pub fn toppled(columns: [[f64; 3]; 3], away: [f64; 2], angle: f64) -> [[f64; 3]; 3] {
    // The axis is up × away: `(away z, 0, -away x)`.
    let k = [away[1], 0.0, -away[0]];
    let (sin, cos) = angle.sin_cos();
    columns.map(|v| {
        let dot = k[0] * v[0] + k[1] * v[1] + k[2] * v[2];
        let cross = [
            k[1] * v[2] - k[2] * v[1],
            k[2] * v[0] - k[0] * v[2],
            k[0] * v[1] - k[1] * v[0],
        ];
        std::array::from_fn(|i| v[i] * cos + cross[i] * sin + k[i] * dot * (1.0 - cos))
    })
}

/// The way a prop at `foot` falls from a body at `from`: straight away from
/// it along the ground, or along `+x` when they stand at one point.
#[must_use]
pub fn away_from(from: [f64; 3], foot: [f64; 3]) -> [f64; 2] {
    let (dx, dz) = (foot[0] - from[0], foot[2] - from[2]);
    let length = dx.hypot(dz);
    if length < 1e-6 {
        [1.0, 0.0]
    } else {
        [dx / length, dz / length]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_toppled_tree_tips_its_up_toward_the_fall_and_keeps_its_length() {
        let up = [[1.0, 0.0, 0.0], [0.0, 2.0, 0.0], [0.0, 0.0, 1.0]];
        let away = [0.6, 0.8];
        let [_, tipped, _] = toppled(up, away, std::f64::consts::FRAC_PI_2);
        assert!((tipped[0] - 1.2).abs() < 1e-9, "{tipped:?}");
        assert!(tipped[1].abs() < 1e-9, "{tipped:?}");
        assert!((tipped[2] - 1.6).abs() < 1e-9, "{tipped:?}");
        let [_, part, _] = toppled(up, away, 0.3);
        let length = part.iter().map(|v| v * v).sum::<f64>().sqrt();
        assert!((length - 2.0).abs() < 1e-9);
    }

    #[test]
    fn a_tree_falls_faster_as_it_goes_and_comes_to_rest() {
        let fall = fall_seconds(10.0);
        assert!((1.5..3.0).contains(&fall), "{fall}");
        let early = lean(fall * 0.25, fall);
        let late = lean(fall * 0.75, fall) - lean(fall * 0.5, fall);
        assert!(late > early, "it speeds up: {early} then {late}");
        assert_eq!(lean(0.0, fall), 0.0);
        assert!((lean(fall + 5.0, fall) - REST).abs() < 1e-3);
        assert!((0..400).all(|k| lean(f64::from(k) * 0.01, fall) <= REST + 1e-12));
    }

    #[test]
    fn a_faster_body_fells_a_tree_quicker_and_the_approved_walk_keeps_its_fall() {
        assert!((pace_of(APPROVED_SPEED) - 1.0).abs() < 1e-12);
        assert!(pace_of(20.0) < pace_of(10.0));
        assert!((pace_of(0.0) - pace_of(4.0)).abs() < 1e-12);
        assert!((pace_of(100.0) - pace_of(30.0)).abs() < 1e-12);
        let mut breakage = Breakage::default();
        let mut body = Body {
            actor: 1,
            at: [0.0; 3],
            heading_degrees: 0.0,
            centre: [0.0; 3],
            half: [1.0; 3],
        };
        let mut speed = 0.0;
        for tick in 0..200 {
            body.at[2] = f64::from(tick) * 6.0;
            speed = breakage.track(&body, tick);
        }
        assert!((speed - APPROVED_SPEED).abs() < 0.01, "{speed}");
    }

    #[test]
    fn a_box_touches_what_stands_inside_it_turned_with_its_heading() {
        // A box 2 m wide, 6 m long, ahead of the feet by 1 m, turned 90°.
        let body = Body {
            actor: 0,
            at: [0.0, 0.0, 0.0],
            heading_degrees: 90.0,
            centre: [0.0, 400.0, 100.0],
            half: [100.0, 400.0, 300.0],
        };
        // Turned 90°, the chassis's +z lies along the world's +x.
        assert!(body.touches([350.0, 0.0, 0.0], 0.0, 500.0));
        assert!(!body.touches([0.0, 0.0, 350.0], 0.0, 500.0));
        assert!(body.touches([0.0, 0.0, 150.0], 60.0, 500.0));
        // A prop far below the box (a flyer overhead) is not touched.
        assert!(!body.touches([100.0, -2_000.0, 0.0], 0.0, 500.0));
    }

    #[test]
    fn a_burning_tree_flares_chars_burns_up_and_smoulders() {
        let caught = burn_at(0.0);
        assert_eq!((caught.flames, caught.colour, caught.left), (0.0, 1.0, 1.0));
        let full = burn_at(BURN_GROW + 1.0);
        assert_eq!(full.flames, 1.0);
        assert!(full.colour < 1.0 && full.left == 1.0);
        let consumed = burn_at(BURN_CONSUME[1]);
        assert_eq!(consumed.left, 0.0);
        assert!((consumed.colour - CHARRED).abs() < 1e-12);
        assert!(consumed.flames > 0.0, "it burns on as it is consumed");
        let out = burn_at(BURN_OUT);
        assert_eq!(out.flames, 0.0);
        assert_eq!(out.smoke, 1.0);
        assert_eq!(burn_at(BURN_SMOKE).smoke, 0.0);
    }

    /// Audit step: 2 tests folded into one; each block is one of them, named in its
    /// assertion messages.
    #[test]
    fn weapons_burn_shred_and_fell_plants_by_the_owners_rules() {
        // a_shrub_burns_from_a_laser_and_shreds_from_a_heavy_weapon
        {
            let away = [1.0, 0.0];
            let mut b = Breakage::default();
            assert!(
                !b.strike_shrub(0, Weapon::SmallLaser, away, 3),
                "a_shrub_burns_from_a_laser_and_shreds_from_a_heavy_weapon"
            );
            assert_eq!(
                b.burning[&0], 3,
                "a_shrub_burns_from_a_laser_and_shreds_from_a_heavy_weapon"
            );
            assert!(
                !b.broken.contains_key(&0),
                "a_shrub_burns_from_a_laser_and_shreds_from_a_heavy_weapon: it burns where it stands"
            );
            assert!(
                !b.strike_shrub(1, Weapon::MachineGun, away, 1),
                "a_shrub_burns_from_a_laser_and_shreds_from_a_heavy_weapon"
            );
            assert!(
                b.strike_shrub(1, Weapon::MachineGun, away, 2),
                "a_shrub_burns_from_a_laser_and_shreds_from_a_heavy_weapon"
            );
            assert!(
                b.strike_shrub(0, Weapon::Splinters, away, 9),
                "a_shrub_burns_from_a_laser_and_shreds_from_a_heavy_weapon: burning, then shredded"
            );
            assert!(
                !b.burning.contains_key(&0),
                "a_shrub_burns_from_a_laser_and_shreds_from_a_heavy_weapon: its fire goes with it"
            );
            assert!(
                !b.strike_shrub(0, Weapon::Splinters, away, 10),
                "a_shrub_burns_from_a_laser_and_shreds_from_a_heavy_weapon: once"
            );
            assert_eq!(
                b.broken[&0].cause,
                Cause::Splinter,
                "a_shrub_burns_from_a_laser_and_shreds_from_a_heavy_weapon"
            );
        }
        // each_weapon_fells_a_tree_by_the_owners_rules
        {
            let away = [1.0, 0.0];
            let mut b = Breakage::default();
            // A large or medium laser, or a flamer: burning and down at once.
            for (index, weapon) in [(0, Weapon::Laser), (1, Weapon::Flamer)] {
                let broke = b.strike(index, weapon, away, 5).unwrap();
                assert_eq!(
                    broke.cause,
                    Cause::Burn,
                    "each_weapon_fells_a_tree_by_the_owners_rules"
                );
                assert_eq!(
                    b.burning[&index], 5,
                    "each_weapon_fells_a_tree_by_the_owners_rules"
                );
            }
            // A small laser: burning, then down at the second hit.
            assert!(
                b.strike(2, Weapon::SmallLaser, away, 5).is_none(),
                "each_weapon_fells_a_tree_by_the_owners_rules"
            );
            assert_eq!(
                b.burning[&2], 5,
                "each_weapon_fells_a_tree_by_the_owners_rules"
            );
            assert_eq!(
                b.strike(2, Weapon::SmallLaser, away, 9).unwrap().cause,
                Cause::Burn,
                "each_weapon_fells_a_tree_by_the_owners_rules"
            );
            assert_eq!(
                b.burning[&2], 5,
                "each_weapon_fells_a_tree_by_the_owners_rules: it caught at the first hit"
            );
            // A machine gun: a few hits, then splintered; never burning.
            assert!(
                b.strike(3, Weapon::MachineGun, away, 1).is_none(),
                "each_weapon_fells_a_tree_by_the_owners_rules"
            );
            assert!(
                b.strike(3, Weapon::MachineGun, away, 2).is_none(),
                "each_weapon_fells_a_tree_by_the_owners_rules"
            );
            assert_eq!(
                b.strike(3, Weapon::MachineGun, away, 3).unwrap().cause,
                Cause::Splinter,
                "each_weapon_fells_a_tree_by_the_owners_rules"
            );
            assert!(
                !b.burning.contains_key(&3),
                "each_weapon_fells_a_tree_by_the_owners_rules"
            );
            // A missile, an autocannon, a gauss rifle, a PPC: splintered at once.
            assert_eq!(
                b.strike(4, Weapon::Splinters, away, 1).unwrap().cause,
                Cause::Splinter,
                "each_weapon_fells_a_tree_by_the_owners_rules"
            );
            // A fallen tree breaks once, and a laser then sets it burning.
            assert!(
                b.strike(4, Weapon::Splinters, away, 2).is_none(),
                "each_weapon_fells_a_tree_by_the_owners_rules"
            );
            assert!(
                b.strike(4, Weapon::Laser, away, 3).is_none(),
                "each_weapon_fells_a_tree_by_the_owners_rules"
            );
            assert_eq!(
                b.burning[&4], 3,
                "each_weapon_fells_a_tree_by_the_owners_rules"
            );
            assert!(
                b.strike(5, Weapon::Nothing, away, 1).is_none(),
                "each_weapon_fells_a_tree_by_the_owners_rules"
            );
            assert!(
                !b.broken.contains_key(&5),
                "each_weapon_fells_a_tree_by_the_owners_rules"
            );
        }
    }

    #[test]
    fn the_weapon_types_read_as_the_owner_named_them() {
        assert_eq!(Weapon::of(0, false), Weapon::Laser);
        assert_eq!(Weapon::of(1, false), Weapon::Laser);
        assert_eq!(Weapon::of(2, false), Weapon::SmallLaser);
        assert_eq!(Weapon::of(8, false), Weapon::Flamer);
        assert_eq!(Weapon::of(5, true), Weapon::MachineGun);
        for t in [3, 4, 5, 6, 7, 9, 10] {
            assert_eq!(Weapon::of(t, false), Weapon::Splinters, "{t}");
        }
        assert_eq!(Weapon::of(12, false), Weapon::Nothing);
    }

    #[test]
    fn a_shot_passes_a_trunk_it_flies_by_and_reaches_what_it_lands_beside() {
        let foot = [1_000.0, 0.0, 0.0];
        let shot = |from: [f64; 3], to: [f64; 3]| Shot {
            from,
            to,
            weapon_type: 1,
            falls: false,
            struck: false,
        };
        // Across the trunk at 3 m up, 40 units to its side.
        assert!(shot([900.0, 300.0, 40.0], [1_100.0, 300.0, 40.0]).passes(foot, 1_000.0, 50.0));
        // 2 m to its side, or over the crown's three quarters: missed.
        assert!(!shot([900.0, 300.0, 200.0], [1_100.0, 300.0, 200.0]).passes(foot, 1_000.0, 50.0));
        assert!(!shot([900.0, 900.0, 0.0], [1_100.0, 900.0, 0.0]).passes(foot, 1_000.0, 50.0));
        // A step that ends short of the trunk does not pass it.
        assert!(!shot([500.0, 300.0, 0.0], [800.0, 300.0, 0.0]).passes(foot, 1_000.0, 50.0));
        // Landing on the ground 1 m from the foot, and 3 m.
        let landed = shot([0.0; 3], [1_100.0, 0.0, 0.0]);
        assert!(landed.reaches(foot, 1_000.0, 150.0));
        assert!(!shot([0.0; 3], [1_300.0, 0.0, 0.0]).reaches(foot, 1_000.0, 150.0));
        assert_eq!(landed.along(), Some([1.0, 0.0]));
    }

    #[test]
    fn a_body_that_stands_still_is_tested_once() {
        let mut breakage = Breakage::default();
        let mut body = Body {
            actor: 3,
            at: [0.0; 3],
            heading_degrees: 0.0,
            centre: [0.0; 3],
            half: [1.0; 3],
        };
        assert!(breakage.moved(&body));
        assert!(!breakage.moved(&body));
        body.at[0] = MOVED + 1.0;
        assert!(breakage.moved(&body));
    }
}
