//! **Chunks blown out of the ground and buildings by heavy hits** (ADR
//! 0118's second part; the owner, 2026-11-02: "chunks blow out of
//! buildings and terrain when hit by missiles or heavier weapons", Enhanced
//! only).
//!
//! Each shot the simulation reports as striking the ground or a piece of
//! scenery this step (`MissionRuntime::step_impacts`, presentation only)
//! is classed by its weapon ([`Class::of`]: the missiles, Arrow IV, the
//! AC/10 and AC/20, the PPCs, the Gauss rifles and a torpedo above water)
//! and answered by a [`Blowout`]: so many chunks of what it struck, sized
//! and thrown by its class ([`Class::law`], all by eye, for the owner to
//! judge in flight), out of the surface it entered in a cone about its
//! normal, each falling to the ground under where it comes down (sampled
//! once, at the throw), bouncing once, lying [`LIE_SECONDS`] and sinking
//! away through the pieces' own law ([`super::Fall`]). The AC/10 and up
//! raise a plume of dust in the surface's colour, one a cluster.
//!
//! Like the pieces, a chunk is placed by its blowout's seed, its number and
//! the clock alone: nothing is stepped and nothing is read back.
//! `MERCS_HIT_CHUNKS=off` is the control.

use super::{Fall, Placed, STONES, glancing, material};
use crate::dressing::splinters::unit;

/// **`MERCS_HIT_CHUNKS=off`**: no chunks (the control).
pub const LEVER: &str = "MERCS_HIT_CHUNKS";
/// The most blowouts held, the oldest going first, apart from the
/// throws so a fight's chunks do not push out the clods and parts.
pub const MAX_BLOWOUTS: usize = 96;
/// How long a chunk lies before sinking away: shorter than the clods'.
pub const LIE_SECONDS: f64 = 12.0;
/// The most chunks one blowout throws (Arrow IV's).
pub const MOST: usize = 12;
/// A blowout's dust stands for every other within this of it on its step.
pub const DUST_REACH: f64 = 500.0;
/// A PPC's chunks cool from glowing over this many seconds.
const PPC_COOLING: f64 = 1.5;
/// The cone the chunks leave in about the surface's way out, half across.
const CONE: f64 = 40.0;
/// A Gauss slug's chunks go on along its line in a narrower one.
const GAUSS_CONE: f64 = 25.0;

/// **A heavy hit's class** by its weapon.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Class {
    Lrm,
    Srm,
    Ac10,
    Ppc,
    Gauss,
    Ac20,
    ArrowIv,
    Torpedo,
}

/// **A class's chunks**: how many, their size across (cm), their speed
/// (cm/s), and their dust plume's width (none for a missile's: the burst's
/// own stands).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Law {
    pub count: u32,
    pub across: [f64; 2],
    pub speed: [f64; 2],
    pub dust: f32,
}

impl Class {
    /// **The class of a shot** by its weapon type, its impact's effect and
    /// its damage (`mercs_sim::weapon_catalog`): a missile's warhead (an
    /// LRM's one point, an SRM's or a Streak's two), Arrow IV's, a
    /// torpedo's, a PPC's, a Gauss slug's, an AC/10's or an AC/20's
    /// shell; `None` for a laser, a machine gun, an AC/2 or AC/5, a flamer,
    /// an inferno, the NARC and the nuke.
    #[must_use]
    pub fn of(weapon_type: i32, impact_effect: i32, damage: f32) -> Option<Self> {
        match impact_effect {
            3 if damage < 1.5 => Some(Self::Lrm),
            3 => Some(Self::Srm),
            6 => Some(Self::Ppc),
            11 if weapon_type == 7 => Some(Self::Gauss),
            11 if damage >= 20.0 => Some(Self::Ac20),
            11 if damage >= 10.0 => Some(Self::Ac10),
            34 => Some(Self::Torpedo),
            35 => Some(Self::ArrowIv),
            _ => None,
        }
    }

    /// **Its chunks** (by eye; the owner judges them in flight).
    #[must_use]
    pub fn law(self) -> Law {
        let (count, across, speed, dust) = match self {
            Self::Lrm => (2, [15.0, 35.0], [3.0, 7.0], 0.0),
            Self::Srm => (3, [20.0, 45.0], [4.0, 8.0], 0.0),
            Self::Ac10 => (5, [25.0, 60.0], [5.0, 10.0], 350.0),
            Self::Ppc => (6, [25.0, 70.0], [5.0, 11.0], 400.0),
            Self::Gauss => (8, [30.0, 80.0], [8.0, 16.0], 450.0),
            // A torpedo's warhead above water: as an AC/20's.
            Self::Ac20 | Self::Torpedo => (9, [30.0, 100.0], [6.0, 12.0], 500.0),
            Self::ArrowIv => (12, [30.0, 120.0], [6.0, 14.0], 650.0),
        };
        Law {
            count,
            across,
            speed: speed.map(|s| s * 100.0),
            dust,
        }
    }
}

/// **What a blowout's chunks are of**: the ground (its colour, sRGB
/// `0..1`), or a building's face (its two main colours, sRGB).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Stuff {
    Ground([f32; 3]),
    Building([[u8; 3]; 2]),
}

/// **One heavy hit's chunks**: its class, seed and tick, where it struck,
/// the way out of the surface, what they are of, where each comes to rest,
/// the fall, whether it raises the dust, and whether the player has seen
/// it lately.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Blowout {
    pub class: Class,
    pub seed: u32,
    pub tick: i32,
    pub at: [f64; 3],
    pub out: [f64; 3],
    pub stuff: Stuff,
    pub grounds: [f64; MOST],
    /// Where each chunk's bounce ends (round six, [`Blowout::settle`]):
    /// the same as `grounds` until settled.
    pub settles: [f64; MOST],
    /// When each chunk's first fall comes down, once settled, and how long
    /// its bounce lasts.
    pub firsts: [Option<f64>; MOST],
    pub stops: [Option<f64>; MOST],
    pub gravity: f64,
    pub dust: bool,
    pub seen: i32,
    pub culled: bool,
    /// **The normal of the surface struck** (ADR 0239,
    /// [`super::impact_normal`]), its dust's axis; `None`, the world's up
    /// (the chunks' own cone is `out`, as before).
    pub normal: Option<[f64; 3]>,
}

fn normal(v: [f64; 3]) -> [f64; 3] {
    let l = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt().max(1e-9);
    v.map(|c| c / l)
}

fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

/// **The way out of the ground** at a hit: its `slope` (rise per unit
/// along x and z) leaned back towards the shot's way in (`-direction`,
/// turned up).
#[must_use]
pub fn out_of_ground(slope: [f64; 2], direction: [f64; 3]) -> [f64; 3] {
    let up = normal([-slope[0], 1.0, -slope[1]]);
    let back = normal([-direction[0], direction[1].abs(), -direction[2]]);
    normal([0, 1, 2].map(|i| up[i] + 0.5 * back[i]))
}

/// **The way out of a box's face** the shot entered at `at`: the face
/// nearest it, lifted a little (chunks knocked up and out); `-direction`
/// where the point is nowhere near the box.
#[must_use]
pub fn out_of_box(min: [f64; 3], max: [f64; 3], at: [f64; 3], direction: [f64; 3]) -> [f64; 3] {
    let mut best: Option<(f64, [f64; 3])> = None;
    for axis in 0..3 {
        for (face, sign) in [(min[axis], -1.0), (max[axis], 1.0)] {
            let gap = (at[axis] - face).abs();
            if best.is_none_or(|(b, _)| gap < b) {
                let mut way = [0.0; 3];
                way[axis] = sign;
                best = Some((gap, way));
            }
        }
    }
    let way = match best {
        Some((gap, way)) if gap < 200.0 => way,
        _ => normal(direction.map(|c| -c)),
    };
    normal([way[0], way[1] + 0.35, way[2]])
}

impl Blowout {
    /// **A heavy hit's chunks**: `class` struck at `at` with its way out
    /// `out` (or on along a Gauss slug's `line` off the ground), of
    /// `stuff`, on `tick`; each chunk's rest is `height(x, z)` where its
    /// first fall from `at` reaches `ground` (the surface under the hit).
    #[allow(clippy::too_many_arguments)]
    #[must_use]
    pub fn new(
        class: Class,
        seed: u32,
        tick: i32,
        at: [f64; 3],
        out: [f64; 3],
        stuff: Stuff,
        ground: f64,
        gravity: f64,
        height: impl Fn(f64, f64) -> f64,
    ) -> Self {
        let mut blowout = Self {
            class,
            seed,
            tick,
            at,
            out,
            stuff,
            grounds: [ground; MOST],
            settles: [ground; MOST],
            firsts: [None; MOST],
            stops: [None; MOST],
            gravity,
            dust: class.law().dust > 0.0,
            seen: tick,
            culled: false,
            normal: None,
        };
        for n in 0..class.law().count.min(MOST as u32) {
            let (start, v, ..) = blowout.launch(n);
            let g = gravity;
            let first = (v[1] + (v[1] * v[1] + 2.0 * g * (start[1] - ground).max(0.0)).sqrt()) / g;
            blowout.grounds[n as usize] = height(start[0] + v[0] * first, start[2] + v[2] * first);
        }
        blowout.settles = blowout.grounds;
        blowout
    }

    /// **Each chunk rests where it comes down** (round six): the ground its
    /// fall meets and the ground its bounce ends on, `height(x, z)`
    /// ([`Fall::rests`]), not the ground sampled once where a fall to the
    /// surface under the hit would land.
    pub fn settle(&mut self, height: impl Fn(f64, f64) -> f64) {
        for n in 0..self.count() {
            let (start, v, size, _) = self.launch(n);
            let lift = size * 0.3 * self.thickness(n);
            let [first, met, settle, stop] = Fall::rests(
                self.gravity,
                self.grounds[n as usize],
                start,
                v,
                lift,
                &height,
            );
            self.firsts[n as usize] = Some(first);
            self.grounds[n as usize] = met;
            self.settles[n as usize] = settle;
            self.stops[n as usize] = Some(stop);
        }
    }

    /// Chunk `n`'s thickness as a share of its size: a slab's (a share of
    /// a building's) 0.4.
    fn thickness(&self, n: u32) -> f64 {
        let slab = matches!(self.stuff, Stuff::Building(_)) && unit(self.seed, n, 17) < 0.35;
        if slab { 0.4 } else { 1.0 }
    }

    /// **Chunk `n`'s launch**: where from, its velocity, its size across
    /// and its stone mesh.
    fn launch(&self, n: u32) -> ([f64; 3], [f64; 3], f64, u32) {
        let r = |channel: u32| unit(self.seed, n, channel);
        let law = self.class.law();
        let cone = if self.class == Class::Gauss {
            GAUSS_CONE
        } else {
            CONE
        };
        let a = self.out;
        let helper = if a[1].abs() < 0.9 {
            [0.0, 1.0, 0.0]
        } else {
            [1.0, 0.0, 0.0]
        };
        let u = normal(cross(a, helper));
        let w = cross(a, u);
        let cos = 1.0 - r(2) * (1.0 - cone.to_radians().cos());
        let sin = (1.0 - cos * cos).max(0.0).sqrt();
        let turn = r(3) * std::f64::consts::TAU;
        let d =
            normal([0, 1, 2].map(|i| a[i] * cos + (u[i] * turn.cos() + w[i] * turn.sin()) * sin));
        let speed = law.speed[0] + (law.speed[1] - law.speed[0]) * r(4);
        // Most of them small.
        let size = law.across[0] + (law.across[1] - law.across[0]) * r(1) * r(1);
        let start = [0, 1, 2].map(|i| self.at[i] + a[i] * 15.0);
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let mesh = ((r(14) * f64::from(STONES)) as u32).min(STONES - 1);
        (start, d.map(|c| c * speed), size, mesh)
    }

    /// How many chunks it throws.
    #[must_use]
    pub fn count(&self) -> u32 {
        self.class.law().count.min(MOST as u32)
    }

    /// Whether every chunk has sunk away, `seconds` after the throw.
    #[must_use]
    pub fn over(&self, seconds: f64) -> bool {
        let law = self.class.law();
        let low = self.grounds.iter().copied().fold(self.at[1], f64::min);
        let longest = 2.0 * law.speed[1] / self.gravity
            + 1.0
            + (2.0 * (self.at[1] - low).max(0.0) / self.gravity).sqrt();
        seconds > longest + LIE_SECONDS + super::SINK_SECONDS
    }

    /// **Chunk `n` placed `seconds` after the throw**, and its glow, or
    /// `None` once sunk away: off the ground a clod or a greyed stone of
    /// it, off a building a chunk of its face's colours, some of them
    /// slabs; a PPC's scorched dark and glowing as they cool.
    #[must_use]
    pub fn chunk(&self, n: u32, seconds: f64) -> Option<(Placed, f32)> {
        if n >= self.count() {
            return None;
        }
        let r = |channel: u32| unit(self.seed, n, channel);
        let (start, v, size, mesh) = self.launch(n);
        let mut slab = false;
        #[allow(clippy::cast_possible_truncation)]
        let mut tint = match self.stuff {
            Stuff::Ground(soil) => {
                if r(0) < 0.4 {
                    let grey = 0.2126 * soil[0] + 0.7152 * soil[1] + 0.0722 * soil[2];
                    let shade = (0.85 + 0.35 * r(15)) as f32;
                    soil.map(|c| (c + (grey - c) * 0.6) * shade)
                } else {
                    let shade = (0.65 + 0.4 * r(15)) as f32;
                    soil.map(|c| c * shade)
                }
            }
            Stuff::Building(colours) => {
                slab = r(17) < 0.35;
                material(colours, r(0), r(15))
            }
        };
        let ppc = self.class == Class::Ppc;
        if ppc {
            tint = tint.map(|c| c * 0.3);
        }
        let fall = Fall {
            seed: self.seed,
            gravity: self.gravity,
            ground: self.grounds[n as usize],
            settle: self.settles[n as usize],
            lie: LIE_SECONDS,
            first: self.firsts[n as usize],
            stop: self.stops[n as usize],
        };
        let thick = if slab { 0.4 } else { 1.0 };
        let mut placed = fall.flown(
            n,
            seconds,
            (size, size * 0.3 * thick),
            start,
            v,
            mesh,
            tint,
            false,
        )?;
        if slab {
            for row in &mut placed.rows {
                row[1] *= 0.4;
            }
        }
        // White-hot at first, a dull red by the end of its cooling.
        let glow = if ppc && seconds < PPC_COOLING {
            2.5 * (-seconds / (PPC_COOLING / 3.0)).exp()
        } else {
            0.0
        };
        #[allow(clippy::cast_possible_truncation)]
        Some((placed, glow as f32))
    }

    /// The player's view at `tick`, as the throws'.
    pub fn look(&mut self, in_view: bool, tick: i32) {
        if !self.culled {
            self.culled = super::unseen_too_long(&mut self.seen, in_view, tick);
        }
    }
}

/// **Answer the step's impacts** (`runtime.step_impacts`) on the ground
/// or a piece of scenery by a heavy weapon, out of the water, each by a
/// [`Blowout`] of the ground's `soil` or the scenery's colours
/// (`scenery`), falling at `gravity`; one dust a cluster within
/// [`DUST_REACH`]. A Mech's, a thrown part's or a wet one throws none.
/// `normals` (ADR 0239): each takes the surface's normal for its dust.
#[allow(clippy::too_many_arguments)]
pub fn answer(
    blowouts: &mut Vec<Blowout>,
    runtime: &mercs_sim::mission_runtime::MissionRuntime,
    soil: [f32; 3],
    gravity: f64,
    scenery: &impl Fn(usize) -> [[u8; 3]; 2],
    wet: &impl Fn([f64; 3]) -> bool,
    lying: bool,
    normals: bool,
) {
    use mercs_sim::mission_runtime::{SCENERY_TARGET_BASE, THROWN_PART_TARGET_BASE};
    let tick = runtime.tick;
    let fresh = blowouts.len();
    let v = |p: mercs_sim::movement::Vector3| [f64::from(p.x), f64::from(p.y), f64::from(p.z)];
    for (k, impact) in runtime.step_impacts.iter().enumerate() {
        let Some(class) = Class::of(impact.weapon_type, impact.impact_effect, impact.damage) else {
            continue;
        };
        let at = v(impact.position);
        let direction = normal(v(impact.direction));
        if wet(at) {
            continue;
        }
        let below = super::rest_ground(&runtime.support, at);
        let (stuff, out, ground, reach, on_ground) = if impact.target
            == mercs_sim::projectiles::GROUND_TARGET
        {
            // About its slope over a metre each way, leaned back to
            // the shooter; resting where it comes down, up to 4 m
            // over the hit (a rise of ground, or a roof it flies onto).
            let h = |dx: f64, dz: f64| below(at[0] + dx, at[2] + dz, at[1] + 300.0);
            let slope = [
                (h(100.0, 0.0) - h(-100.0, 0.0)) / 200.0,
                (h(0.0, 100.0) - h(0.0, -100.0)) / 200.0,
            ];
            (
                Stuff::Ground(soil),
                out_of_ground(slope, direction),
                h(0.0, 0.0),
                at[1] + super::REST_OVER,
                true,
            )
        } else if (SCENERY_TARGET_BASE..THROWN_PART_TARGET_BASE).contains(&impact.target) {
            let index = (impact.target - SCENERY_TARGET_BASE) as usize;
            let Some(piece) = runtime.scenery.get(index) else {
                continue;
            };
            // Out of its face; resting under the hit's height, never
            // on its roof. **A tile of the relief or a terrain sheet**
            // is scenery too, and the ground: resting as off the ground,
            // where before 2026-12-23 no chunk of it could rest higher
            // than the hit, and one thrown up its slope hung on the
            // floor plane ([`super::rest_ground`]).
            let reach = if super::craters::struck(runtime, impact) == super::craters::Struck::Else {
                at[1]
            } else {
                at[1] + super::REST_OVER
            };
            (
                Stuff::Building(scenery(index)),
                out_of_box(v(piece.min), v(piece.max), at, direction),
                below(at[0], at[2], reach),
                reach,
                false,
            )
        } else {
            continue;
        };
        #[allow(clippy::cast_sign_loss, clippy::cast_possible_truncation)]
        let seed = (tick as u32).wrapping_mul(0x9E37_79B9)
            ^ (impact.entry as u32).wrapping_mul(0x85EB_CA6B)
            ^ (k as u32).wrapping_mul(0xC2B2_AE35)
            ^ 0x00C4_0000;
        let mut blowout = Blowout::new(
            class,
            seed,
            tick,
            at,
            way(class, on_ground, out, direction),
            stuff,
            ground,
            gravity,
            |x, z| below(x, z, reach),
        );
        // Round six: each chunk where it comes down (not under
        // `MERCS_DEBRIS_REST=hit`).
        if lying {
            blowout.settle(|x, z| below(x, z, reach));
        }
        if normals {
            blowout.normal = super::impact_normal(runtime, impact);
        }
        blowout.dust &= !blowouts[fresh..].iter().any(|b| {
            b.dust
                && (0..3)
                    .map(|i| (b.at[i] - at[i]).powi(2))
                    .sum::<f64>()
                    .sqrt()
                    < DUST_REACH
        });
        blowouts.push(blowout);
    }
}

/// **The way a blowout's chunks go**: a Gauss slug's off the ground on
/// along its line, glancing up; any other's `out`.
#[must_use]
pub fn way(class: Class, on_ground: bool, out: [f64; 3], direction: [f64; 3]) -> [f64; 3] {
    if class == Class::Gauss && on_ground {
        glancing(direction)
    } else {
        out
    }
}

/// **Whether the chunks are thrown**: not under `MERCS_HIT_CHUNKS=off`.
#[must_use]
pub fn chosen() -> bool {
    !std::env::var(LEVER).is_ok_and(|v| v.trim().eq_ignore_ascii_case("off"))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every record of the catalog classed as the plan's table says: the
    /// missiles by their damage, the AC/10 and AC/20 by theirs, the PPCs,
    /// the Gauss rifles, Arrow IV and the torpedo; no laser, machine gun,
    /// AC/2, AC/5, flamer, inferno, NARC, AMS or the nuke.
    #[test]
    fn the_catalog_is_classed_by_weapon() {
        let mut seen = std::collections::BTreeMap::<String, Option<Class>>::new();
        for record in (0..).map_while(mercs_sim::weapon_catalog::entry_at) {
            let c = &record.class;
            seen.insert(
                record.name.to_string(),
                Class::of(c.weapon_type, c.impact_effect, c.damage_per_projectile),
            );
        }
        let class = |name: &str| *seen.get(name).unwrap_or_else(|| panic!("{name}"));
        for name in ["LRM5", "LRM20", "cLRM10"] {
            assert_eq!(class(name), Some(Class::Lrm), "{name}");
        }
        for name in ["SRM2", "SRM6", "SSRM2", "cSRM4", "cSSRM6"] {
            assert_eq!(class(name), Some(Class::Srm), "{name}");
        }
        for name in ["AC10", "LBAC10", "cLBAC10", "cuAC10"] {
            assert_eq!(class(name), Some(Class::Ac10), "{name}");
        }
        for name in ["AC20", "cLBAC20", "cuAC20"] {
            assert_eq!(class(name), Some(Class::Ac20), "{name}");
        }
        for name in ["PPC", "erPPC", "cerPPC"] {
            assert_eq!(class(name), Some(Class::Ppc), "{name}");
        }
        for name in ["GAUSS", "cGAUSS"] {
            assert_eq!(class(name), Some(Class::Gauss), "{name}");
        }
        for name in ["ArrowIV", "cArrowIV"] {
            assert_eq!(class(name), Some(Class::ArrowIv), "{name}");
        }
        assert_eq!(class("cTorpedo"), Some(Class::Torpedo));
        let classed = seen.values().filter(|c| c.is_some()).count();
        assert_eq!(classed, 8 + 10 + 4 + 3 + 3 + 2 + 2 + 1, "{seen:?}");
        for name in [
            "AC2", "AC5", "uAC5", "cLBAC2", "cuAC5", "LLAS", "SPLAS", "MGun", "AMS", "FLAMER",
            "Inf SRM", "cInfSSRM", "NARC", "cNUKE",
        ] {
            assert_eq!(class(name), None, "{name}");
        }
    }

    /// From two small for an LRM to twelve large for Arrow IV; dust from
    /// the AC/10 up only.
    #[test]
    fn the_chunks_grow_with_the_weapon() {
        let order = [
            Class::Lrm,
            Class::Srm,
            Class::Ac10,
            Class::Ppc,
            Class::Gauss,
            Class::Ac20,
            Class::ArrowIv,
        ];
        for pair in order.windows(2) {
            let (a, b) = (pair[0].law(), pair[1].law());
            assert!(a.count < b.count, "{pair:?}");
            assert!(a.across[1] <= b.across[1], "{pair:?}");
        }
        assert_eq!(Class::Lrm.law().count, 2);
        assert_eq!(Class::ArrowIv.law().count as usize, MOST);
        assert!(Class::Lrm.law().dust == 0.0 && Class::Srm.law().dust == 0.0);
        assert!(Class::Ac10.law().dust > 0.0);
    }

    fn blowout(class: Class, out: [f64; 3], ground: f64) -> Blowout {
        Blowout::new(
            class,
            7,
            0,
            [0.0, 300.0, 0.0],
            out,
            Stuff::Ground([0.5, 0.4, 0.3]),
            ground,
            980.0,
            |x, _| if x > 50.0 { ground - 100.0 } else { ground },
        )
    }

    /// Each chunk leaves out of the surface, sized by its class, and comes
    /// to rest on the ground sampled where it comes down, not the
    /// surface under the hit.
    #[test]
    fn a_chunk_flies_out_of_the_surface_and_lands_at_its_own_rest() {
        let out = out_of_box(
            [-500.0, 0.0, -500.0],
            [0.0, 1_000.0, 500.0],
            [0.0, 300.0, 0.0],
            [-1.0, 0.0, 0.0],
        );
        assert!(out[0] > 0.8 && out[1] > 0.0, "{out:?}");
        let b = blowout(Class::Ac20, out, 0.0);
        let mut lower = 0;
        for n in 0..b.count() {
            let (early, _) = b.chunk(n, 0.05).expect("in flight");
            assert!(early.rows[0][3] > 0.0, "chunk {n} out of the face");
            let (late, _) = b.chunk(n, 8.0).expect("lying");
            let size =
                (late.rows[0][0].powi(2) + late.rows[1][0].powi(2) + late.rows[2][0].powi(2))
                    .sqrt();
            assert!((30.0..=100.0).contains(&size), "chunk {n} size {size}");
            let rest = b.grounds[n as usize];
            assert!(
                (late.rows[1][3] - rest - size * 0.3).abs() < 1.0,
                "chunk {n} at rest"
            );
            lower += usize::from(rest < -50.0);
        }
        assert!(lower > 0, "some land beyond the step, lower down");
        assert!(b.chunk(0, 60.0).is_none() && b.over(60.0));
        assert!(!b.over(5.0));
    }

    /// Off the ground they rise, leaning back towards the shooter.
    #[test]
    fn off_the_ground_they_rise_towards_the_shooter() {
        let out = out_of_ground([0.0, 0.0], [1.0, -0.5, 0.0]);
        assert!(out[1] > 0.8 && out[0] < -0.1, "{out:?}");
        let b = blowout(Class::Ac10, out, 300.0);
        for n in 0..b.count() {
            let (start, v, ..) = b.launch(n);
            assert!(start[1] > 300.0 && v[1] > 0.0, "chunk {n}");
        }
    }

    /// A PPC's chunks glow and cool; no other's glow.
    #[test]
    fn a_ppcs_chunks_cool() {
        let ppc = blowout(Class::Ppc, [0.0, 1.0, 0.0], 300.0);
        let hot = ppc.chunk(0, 0.0).expect("thrown").1;
        let cooled = ppc.chunk(0, 1.0).expect("thrown").1;
        assert!(hot > 2.0 && cooled < hot * 0.3 && ppc.chunk(0, 2.0).expect("thrown").1 == 0.0);
        let ac = blowout(Class::Ac20, [0.0, 1.0, 0.0], 300.0);
        assert!(ac.chunk(0, 0.0).expect("thrown").1 == 0.0);
    }
}
