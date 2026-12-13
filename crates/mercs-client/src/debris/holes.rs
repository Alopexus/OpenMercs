//! **Holes blown in buildings' drawn faces by heavy hits** (ADR 0125's
//! building holes; the owner, 2026-11-02: blow a chunk out of the
//! building's or the terrain's drawn geometry on a heavy hit, visual only,
//! "leaving a hole or crater, the chunk thrown as debris"; the craters came
//! first, these second).
//!
//! Each shot the simulation reports as striking a piece of scenery this
//! step (`MissionRuntime::step_impacts`, presentation only) that the
//! craters leave alone (not the ground, a relief tile or a terrain sheet's
//! top: [`super::craters::Struck::Else`]) and that the hit chunks class
//! ([`Class::of`]) leaves a [`Hole`] on the **drawn face** its line meets
//! within [`MEET`] of the hit ([`Faces::meet`]): the simulation's box and
//! the face drawn need not coincide. Sized by its class ([`Class::hole`],
//! by eye, for the owner to judge). **They stay for the whole mission**:
//! past [`PER_AREA`] within [`AREA`] of a new one, or [`MOST`] in all, the
//! oldest goes; a piece blown up takes its holes with it.
//!
//! The world's faces draw them (`hardware/holes.wgsl`): a cavity seen
//! through the face, its broken rim and a scorch. Nothing is stepped and
//! nothing is read back: the scenery's geometry, its collision and the
//! simulation are untouched. `MERCS_HOLES=off` is the control.

use super::chunks::Class;
use mercs_render::device::WallHole;
use mercs_render::raster::Face;
use std::collections::HashMap;

/// **`MERCS_HOLES=off`**: no building holes (the control).
pub const LEVER: &str = "MERCS_HOLES";
/// **The look's levers**, for the owner to judge in flight: every hole's
/// radius and depth scaled (`MERCS_HOLES_SIZE`, `MERCS_HOLES_DEPTH`), and
/// how dark the scorch is at its darkest (`MERCS_HOLES_SCORCH`, 0 to 1).
pub const SIZE_LEVER: &str = "MERCS_HOLES_SIZE";
pub const DEPTH_LEVER: &str = "MERCS_HOLES_DEPTH";
pub const SCORCH_LEVER: &str = "MERCS_HOLES_SCORCH";
/// The scorch's darkest unless the lever says (by eye).
pub const SCORCH: f32 = 0.5;
/// The most holes held in a mission, the oldest going first: what the
/// world's buffer holds.
pub const MOST: usize = crate::hardware::holes::MOST;
/// The most holes within [`AREA`] of a new one; past it the oldest of
/// them goes.
pub const PER_AREA: usize = 10;
/// The area's reach about a new hole (world units, 4 m).
pub const AREA: f64 = 400.0;
/// How far along the shot's line, each way from the hit, a drawn face is
/// looked for (world units, 3 m).
pub const MEET: f64 = 300.0;

impl Class {
    /// **Its hole**: the cavity's radius across the face and its depth
    /// into it, in metres (by eye; the owner judges them in flight). An
    /// LRM's the smallest, a Gauss slug's narrow and deep, an AC/20's and
    /// an Arrow IV's the largest; a torpedo's warhead an AC/20's.
    #[must_use]
    pub fn hole(self) -> (f32, f32) {
        match self {
            Self::Lrm => (0.7, 0.5),
            Self::Srm => (0.8, 0.6),
            Self::Ac10 => (0.9, 0.8),
            Self::Ppc => (1.0, 0.7),
            Self::Gauss => (0.8, 1.4),
            Self::Ac20 | Self::Torpedo => (1.4, 1.2),
            Self::ArrowIv => (2.2, 1.8),
        }
    }
}

/// **The holes' look**: the radius's and the depth's scales, and the
/// scorch's darkest.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Look {
    pub size: f32,
    pub depth: f32,
    pub scorch: f32,
}

impl Default for Look {
    fn default() -> Self {
        Self {
            size: 1.0,
            depth: 1.0,
            scorch: SCORCH,
        }
    }
}

impl Look {
    /// From the levers, each a finite number at or above zero (the scorch
    /// at most 1); the default's where one is unset or unread.
    #[must_use]
    pub fn from_env() -> Self {
        let read = |name: &str| {
            std::env::var(name)
                .ok()
                .and_then(|v| v.trim().parse::<f32>().ok())
                .filter(|v| v.is_finite() && *v >= 0.0)
        };
        let default = Self::default();
        Self {
            size: read(SIZE_LEVER).unwrap_or(default.size),
            depth: read(DEPTH_LEVER).unwrap_or(default.depth),
            scorch: read(SCORCH_LEVER).map_or(default.scorch, |s| s.min(1.0)),
        }
    }
}

/// **One hole**: where on the drawn face (world coordinates), the face's
/// unit normal towards the shooter, its class's radius and depth (world
/// units), its seed, its scorch, the piece of scenery it was blown in and
/// the tick it was made on.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Hole {
    pub at: [f64; 3],
    pub normal: [f32; 3],
    pub radius: f32,
    pub depth: f32,
    pub seed: u32,
    pub scorch: f32,
    pub piece: usize,
    pub tick: i32,
}

impl Hole {
    /// A hole of `class` at `met` on scenery `piece`, in `look`.
    #[must_use]
    pub fn new(class: Class, look: Look, met: Met, piece: usize, seed: u32, tick: i32) -> Self {
        let (radius, depth) = class.hole();
        Self {
            at: met.at,
            normal: met.normal,
            radius: radius * 100.0 * look.size,
            depth: depth * 100.0 * look.depth,
            seed,
            scorch: look.scorch,
            piece,
            tick,
        }
    }

    /// What the device draws of it.
    #[must_use]
    pub fn drawn(&self) -> WallHole {
        WallHole {
            at: self.at,
            normal: self.normal,
            radius: self.radius,
            depth: self.depth,
            seed: self.seed,
            scorch: self.scorch,
        }
    }
}

/// **The mission's holes**, oldest first, what the device is handed, and
/// their look.
#[derive(Debug, Clone, Default)]
pub struct Holes {
    list: Vec<Hole>,
    drawn: Vec<WallHole>,
    /// The ones added since [`Holes::take_fresh`] last took them (their
    /// smoke's, ADR 0152).
    fresh: Vec<Hole>,
    pub look: Look,
}

impl Holes {
    /// None yet, in `look`.
    #[must_use]
    pub fn new(look: Look) -> Self {
        Self {
            look,
            ..Self::default()
        }
    }

    /// **Add one**, the oldest within [`AREA`] going past [`PER_AREA`], and
    /// the oldest of all past [`MOST`].
    pub fn add(&mut self, hole: Hole) {
        let near: Vec<usize> = self
            .list
            .iter()
            .enumerate()
            .filter(|(_, h)| {
                (0..3).map(|i| (h.at[i] - hole.at[i]).powi(2)).sum::<f64>() < AREA * AREA
            })
            .map(|(i, _)| i)
            .collect();
        // Oldest first, so the first of the near ones is the oldest.
        if near.len() >= PER_AREA {
            self.list.remove(near[0]);
        }
        if self.list.len() >= MOST {
            self.list.remove(0);
        }
        self.list.push(hole);
        self.fresh.push(hole);
        self.redraw();
    }

    /// **The ones added since this was last asked**, oldest first.
    pub fn take_fresh(&mut self) -> Vec<Hole> {
        std::mem::take(&mut self.fresh)
    }

    /// **A piece of scenery blown up** takes its holes with it.
    pub fn remove_piece(&mut self, piece: usize) {
        let before = self.list.len();
        self.list.retain(|h| h.piece != piece);
        if self.list.len() != before {
            self.redraw();
        }
    }

    fn redraw(&mut self) {
        self.drawn = self.list.iter().map(Hole::drawn).collect();
    }

    /// Every one, from a mission begun again.
    pub fn clear(&mut self) {
        self.list.clear();
        self.drawn.clear();
        self.fresh.clear();
    }

    /// Every one, oldest first (the tests' view).
    #[cfg(test)]
    #[must_use]
    pub fn list(&self) -> &[Hole] {
        &self.list
    }

    /// What the world's faces draw, oldest first.
    #[must_use]
    pub fn drawn(&self) -> &[WallHole] {
        &self.drawn
    }
}

/// **Where a shot's line meets a drawn face**: the point (world
/// coordinates), the face's unit normal turned towards the shot's origin,
/// the face's number in the world's faces, and how far along the line from
/// the hit (world units, negative before it).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Met {
    pub at: [f64; 3],
    pub normal: [f32; 3],
    pub face: usize,
    pub along: f64,
}

/// **The drawn faces a hole may be blown in**, found by a grid of
/// [`FACE_CELL`] squares (world `x`, `z`): every face of the world but
/// those `hidden` (a static's destroyed form and the parts its wreck
/// throws, which stand drawn only once it is blown up, and the faces a
/// path task moves). A face wider than [`BROAD`] cells is kept aside and
/// always tried.
#[derive(Debug, Clone, Default)]
pub struct Faces {
    cells: HashMap<(i32, i32), Vec<u32>>,
    broad: Vec<u32>,
}

/// A cell of the faces' grid (world units, 8 m).
pub const FACE_CELL: f64 = 800.0;
/// The most cells a face spans along a side before it is kept aside.
pub const BROAD: i32 = 16;

fn cell_of(c: f64) -> i32 {
    #[allow(clippy::cast_possible_truncation)]
    let cell = (c / FACE_CELL).floor() as i32;
    cell
}

impl Faces {
    /// The grid over `faces`, those in `hidden` left out.
    #[must_use]
    pub fn new(faces: &[Face], hidden: &[std::ops::Range<usize>]) -> Self {
        let mut out = Self::default();
        let mut skip = vec![false; faces.len()];
        for range in hidden {
            for s in skip.get_mut(range.clone()).unwrap_or_default() {
                *s = true;
            }
        }
        for (k, face) in faces.iter().enumerate() {
            if skip[k] || face.corners < 3 {
                continue;
            }
            let corners = &face.positions[..face.corners];
            let (mut lo, mut hi) = ([f64::MAX; 2], [f64::MIN; 2]);
            for p in corners {
                for (i, c) in [f64::from(p.x), f64::from(p.z)].into_iter().enumerate() {
                    lo[i] = lo[i].min(c);
                    hi[i] = hi[i].max(c);
                }
            }
            let (x0, x1, z0, z1) = (
                cell_of(lo[0]),
                cell_of(hi[0]),
                cell_of(lo[1]),
                cell_of(hi[1]),
            );
            #[allow(clippy::cast_possible_truncation)]
            let number = k as u32;
            if x1 - x0 > BROAD || z1 - z0 > BROAD {
                out.broad.push(number);
                continue;
            }
            for i in x0..=x1 {
                for j in z0..=z1 {
                    out.cells.entry((i, j)).or_default().push(number);
                }
            }
        }
        out
    }

    /// **The drawn face the shot's line meets nearest the hit**: along
    /// `way` (a unit direction) through `at`, from `before` back to `after`
    /// on (world units), a face of `faces` (the same as [`Faces::new`]
    /// took).
    #[must_use]
    pub fn meet(
        &self,
        faces: &[Face],
        at: [f64; 3],
        way: [f64; 3],
        before: f64,
        after: f64,
    ) -> Option<Met> {
        let from = [0, 1, 2].map(|i| at[i] - way[i] * before);
        let to = [0, 1, 2].map(|i| at[i] + way[i] * after);
        let (x0, x1) = (cell_of(from[0].min(to[0])), cell_of(from[0].max(to[0])));
        let (z0, z1) = (cell_of(from[2].min(to[2])), cell_of(from[2].max(to[2])));
        let mut tried: Vec<u32> = self.broad.clone();
        for i in x0..=x1 {
            for j in z0..=z1 {
                if let Some(list) = self.cells.get(&(i, j)) {
                    tried.extend_from_slice(list);
                }
            }
        }
        tried.sort_unstable();
        tried.dedup();
        let mut best: Option<Met> = None;
        for number in tried {
            let Some(face) = faces.get(number as usize) else {
                continue;
            };
            let Some((along, normal)) = cross_face(face, at, way) else {
                continue;
            };
            if along < -before || along > after {
                continue;
            }
            if best.is_none_or(|b| along.abs() < b.along.abs()) {
                best = Some(Met {
                    at: [0, 1, 2].map(|i| at[i] + way[i] * along),
                    normal,
                    face: number as usize,
                    along,
                });
            }
        }
        best
    }
}

/// **Where the line through `at` along `way` crosses `face`**, either
/// side: how far along from `at`, and the face's unit normal turned
/// against `way` (towards where the shot came from); `None` when it misses
/// or runs along it.
fn cross_face(face: &Face, at: [f64; 3], way: [f64; 3]) -> Option<(f64, [f32; 3])> {
    let v = |k: usize| {
        let p = face.positions[k];
        [f64::from(p.x), f64::from(p.y), f64::from(p.z)]
    };
    let sub = |a: [f64; 3], b: [f64; 3]| [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
    let cross = |a: [f64; 3], b: [f64; 3]| {
        [
            a[1] * b[2] - a[2] * b[1],
            a[2] * b[0] - a[0] * b[2],
            a[0] * b[1] - a[1] * b[0],
        ]
    };
    let dot = |a: [f64; 3], b: [f64; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let origin = v(0);
    for k in 1..face.corners - 1 {
        // Möller and Trumbore's test against the fan's triangle.
        let (e1, e2) = (sub(v(k), origin), sub(v(k + 1), origin));
        let h = cross(way, e2);
        let a = dot(e1, h);
        if a.abs() < 1e-9 {
            continue;
        }
        let s = sub(at, origin);
        let u = dot(s, h) / a;
        if !(0.0..=1.0).contains(&u) {
            continue;
        }
        let q = cross(s, e1);
        let w = dot(way, q) / a;
        if w < 0.0 || u + w > 1.0 {
            continue;
        }
        let along = dot(e2, q) / a;
        let n = cross(e1, e2);
        let length = dot(n, n).sqrt();
        if length < 1e-9 {
            continue;
        }
        let sign = if dot(n, way) > 0.0 { -1.0 } else { 1.0 };
        #[allow(clippy::cast_possible_truncation)]
        let normal = n.map(|c| (c * sign / length) as f32);
        return Some((along, normal));
    }
    None
}

/// **`MERCS_HOLES_TRACE=1`**: a line for every heavy hit on scenery the
/// craters leave alone, saying which piece, where, how far from the
/// player, and the drawn face it was blown in (or none within [`MEET`]):
/// an instrument.
pub const TRACE_LEVER: &str = "MERCS_HOLES_TRACE";

fn traced() -> bool {
    static TRACED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *TRACED.get_or_init(|| std::env::var(TRACE_LEVER).is_ok_and(|v| v.trim() == "1"))
}

/// **A hole for every heavy hit on a building this step**: each impact
/// the chunks class on a piece of scenery the craters leave alone
/// ([`super::craters::Struck::Else`]), not in water, where `meet` finds a
/// drawn face on the shot's line within [`MEET`] of the hit.
pub fn answer(
    holes: &mut Holes,
    runtime: &mercs_sim::mission_runtime::MissionRuntime,
    wet: &impl Fn([f64; 3]) -> bool,
    meet: &impl Fn([f64; 3], [f64; 3], f64, f64) -> Option<Met>,
) {
    use mercs_sim::mission_runtime::{SCENERY_TARGET_BASE, THROWN_PART_TARGET_BASE};
    let tick = runtime.tick;
    for (k, impact) in runtime.step_impacts.iter().enumerate() {
        let Some(class) = Class::of(impact.weapon_type, impact.impact_effect, impact.damage) else {
            continue;
        };
        if !(SCENERY_TARGET_BASE..THROWN_PART_TARGET_BASE).contains(&impact.target) {
            continue;
        }
        if super::craters::struck(runtime, impact) != super::craters::Struck::Else {
            continue;
        }
        let piece = (impact.target - SCENERY_TARGET_BASE) as usize;
        let p = impact.position;
        let at = [f64::from(p.x), f64::from(p.y), f64::from(p.z)];
        let d = impact.direction;
        let length = f64::from(d.x * d.x + d.y * d.y + d.z * d.z).sqrt();
        let met = if wet(at) || length < 1e-6 {
            None
        } else {
            let way = [d.x, d.y, d.z].map(|c| f64::from(c) / length);
            meet(at, way, MEET, MEET)
        };
        if traced() {
            let me = runtime.pilots.first().map(|pilot| pilot.mech.position);
            let away = me.map_or(f32::NAN, |m| {
                ((m.x - p.x).powi(2) + (m.z - p.z).powi(2)).sqrt() / 100.0
            });
            let piece_box = runtime.scenery.get(piece).map_or(String::new(), |target| {
                format!(
                    " ({:.0} x {:.0} x {:.0} m)",
                    (target.max.x - target.min.x) / 100.0,
                    (target.max.y - target.min.y) / 100.0,
                    (target.max.z - target.min.z) / 100.0,
                )
            });
            let what = met.map_or_else(
                || format!("no drawn face within {:.0} m", MEET / 100.0),
                |m| {
                    format!(
                        "face {} at {:.0} cm along the line, normal ({:.2}, {:.2}, {:.2})",
                        m.face, m.along, m.normal[0], m.normal[1], m.normal[2]
                    )
                },
            );
            println!(
                "holes trace: tick {tick} {class:?} struck scenery {piece}{piece_box} at ({:.0}, {:.0}, {:.0}), {away:.1} m from the player: {what}",
                p.x, p.y, p.z,
            );
        }
        let Some(met) = met else {
            continue;
        };
        #[allow(clippy::cast_sign_loss, clippy::cast_possible_truncation)]
        let seed = (tick as u32).wrapping_mul(0x9E37_79B9)
            ^ (impact.entry as u32).wrapping_mul(0x85EB_CA6B)
            ^ (k as u32).wrapping_mul(0xC2B2_AE35)
            ^ 0x00B0_1E00;
        let look = holes.look;
        holes.add(Hole::new(class, look, met, piece, seed, tick));
    }
}

/// **`MERCS_HOLES_STRESS=<n>`**: n Arrow IV holes stamped at the
/// mission's first step where a fan of lines from 8 m over the player's
/// feet meets the drawn faces ahead within 300 m, for timing the world's faces with
/// holes in view (a cost run's instrument), and for the stills.
pub const STRESS_LEVER: &str = "MERCS_HOLES_STRESS";
/// **`MERCS_HOLES_STRESS_CLASS`**: the stress's holes' class by name
/// (`lrm`, `srm`, `ac10`, `ppc`, `gauss`, `ac20`, `arrow`; Arrow IV's when
/// unset).
pub const STRESS_CLASS_LEVER: &str = "MERCS_HOLES_STRESS_CLASS";
/// **`MERCS_HOLES_STRESS_TICK`**: the mission's tick the stress waits for
/// (the first step's when unset): a probe that stands the player elsewhere
/// first (the debris review's wall) stamps them where it stood him.
pub const STRESS_TICK_LEVER: &str = "MERCS_HOLES_STRESS_TICK";

/// The tick `MERCS_HOLES_STRESS_TICK` names; none when unset.
#[must_use]
pub fn stress_tick() -> i32 {
    std::env::var(STRESS_TICK_LEVER)
        .ok()
        .and_then(|v| v.trim().parse().ok())
        .unwrap_or(i32::MIN)
}

/// How many holes `MERCS_HOLES_STRESS` asks for; none when unset.
#[must_use]
pub fn stress_count() -> usize {
    std::env::var(STRESS_LEVER)
        .ok()
        .and_then(|v| v.trim().parse().ok())
        .unwrap_or(0)
}

/// The stress's class (`MERCS_HOLES_STRESS_CLASS`).
#[must_use]
pub fn stress_class() -> Class {
    match std::env::var(STRESS_CLASS_LEVER)
        .unwrap_or_default()
        .trim()
        .to_ascii_lowercase()
        .as_str()
    {
        "lrm" => Class::Lrm,
        "srm" => Class::Srm,
        "ac10" => Class::Ac10,
        "ppc" => Class::Ppc,
        "gauss" => Class::Gauss,
        "ac20" => Class::Ac20,
        _ => Class::ArrowIv,
    }
}

/// **The stress's lines**: `n` unit directions in a fan about `heading`
/// (radians, world `x` towards `z` as `atan2(z, x)`), a square of them 40
/// degrees across and 16 degrees from level down to below it.
#[must_use]
pub fn stress_lines(n: usize, heading: f64) -> Vec<[f64; 3]> {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let side = (n as f64).sqrt().ceil().max(1.0) as usize;
    (0..n)
        .map(|k| {
            let (i, j) = ((k % side) as f64, (k / side) as f64);
            let spread = |c: f64| {
                if side > 1 {
                    c / (side - 1) as f64 - 0.5
                } else {
                    0.0
                }
            };
            let yaw = heading + spread(i) * 40f64.to_radians();
            let pitch = 4f64.to_radians() - (spread(j) + 0.5) * 16f64.to_radians();
            [
                yaw.cos() * pitch.cos(),
                pitch.sin(),
                yaw.sin() * pitch.cos(),
            ]
        })
        .collect()
}

/// **Whether holes are blown**: not under `MERCS_HOLES=off`.
#[must_use]
pub fn chosen() -> bool {
    !std::env::var(LEVER).is_ok_and(|v| v.trim().eq_ignore_ascii_case("off"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use mercs_render::math::Vec3;

    const CLASSES: [Class; 8] = [
        Class::Lrm,
        Class::Srm,
        Class::Ac10,
        Class::Ppc,
        Class::Gauss,
        Class::Ac20,
        Class::ArrowIv,
        Class::Torpedo,
    ];

    fn met(x: f64) -> Met {
        Met {
            at: [x, 500.0, 0.0],
            normal: [0.0, 0.0, -1.0],
            face: 0,
            along: 0.0,
        }
    }

    /// **Sized by the weapon**: an LRM's the smallest across, Arrow IV's
    /// the largest and deepest, an AC/20's next; every one deeper than a
    /// hand and within the device's deepest.
    #[test]
    fn the_holes_grow_with_the_weapon() {
        let (lrm, arrow, ac20) = (Class::Lrm.hole(), Class::ArrowIv.hole(), Class::Ac20.hole());
        for class in CLASSES {
            let (radius, depth) = class.hole();
            assert!(radius >= lrm.0 && radius <= arrow.0, "{class:?}");
            assert!(depth >= lrm.1 && depth <= arrow.1, "{class:?}");
            if class != Class::ArrowIv {
                assert!(radius <= ac20.0 && depth <= ac20.1 + 0.2, "{class:?}");
            }
            let hole = Hole::new(class, Look::default(), met(0.0), 3, 0, 0);
            assert!(hole.depth <= crate::hardware::holes::DEEPEST, "{class:?}");
            assert!(hole.radius <= crate::hardware::holes::WIDEST, "{class:?}");
        }
        let big = Look {
            size: 2.0,
            depth: 0.5,
            scorch: 0.2,
        };
        let hole = Hole::new(Class::Ac20, big, met(0.0), 3, 0, 0);
        assert!((hole.radius - 280.0).abs() < 1e-3 && (hole.depth - 60.0).abs() < 1e-3);
        assert!((hole.drawn().scorch - 0.2).abs() < 1e-6);
    }

    /// **The oldest in an area goes past its cap**, and past the mission's
    /// the oldest of all; a piece blown up takes its own.
    #[test]
    fn the_oldest_goes_past_the_caps() {
        let mut holes = Holes::default();
        let look = Look::default();
        let far = Hole::new(Class::Ac20, look, met(50_000.0), 1, 1, 0);
        holes.add(far);
        for tick in 1..=PER_AREA as i32 + 3 {
            holes.add(Hole::new(
                Class::Lrm,
                look,
                met(f64::from(tick) * 10.0),
                2,
                2,
                tick,
            ));
        }
        assert_eq!(holes.list().len(), PER_AREA + 1);
        assert_eq!(holes.list()[0], far, "a hole elsewhere stays");
        assert_eq!(holes.list()[1].tick, 4, "the area's three oldest went");
        holes.remove_piece(2);
        assert_eq!(holes.list(), &[far]);
        assert_eq!(holes.drawn().len(), 1);
        let mut spread = Holes::default();
        for k in 0..MOST + 5 {
            spread.add(Hole::new(
                Class::Srm,
                look,
                met(k as f64 * 2.0 * AREA),
                0,
                0,
                k as i32,
            ));
        }
        assert_eq!(spread.list().len(), MOST);
        assert_eq!(spread.list()[0].tick, 5);
    }

    fn quad(corners: [[f32; 3]; 4]) -> Face {
        let mut face = Face::triangle([Vec3::new(0.0, 0.0, 0.0); 3], [128, 128, 128]);
        for (k, c) in corners.iter().enumerate() {
            face.positions[k] = Vec3::new(c[0], c[1], c[2]);
        }
        face.corners = 4;
        face
    }

    /// **A shot's line meets the drawn wall** nearest the hit, either side
    /// of it, its normal turned to the shooter; a hidden face is passed
    /// over, and a wall beyond the reach is not met.
    #[test]
    fn the_line_meets_the_drawn_face() {
        // A wall at z = 1000 facing -z, 20 m wide, 10 m tall; another
        // behind it at z = 1150; the first's twin hidden at z = 1050.
        let wall = |z: f32| {
            quad([
                [-1000.0, 0.0, z],
                [1000.0, 0.0, z],
                [1000.0, 1000.0, z],
                [-1000.0, 1000.0, z],
            ])
        };
        let faces = vec![wall(1000.0), wall(1150.0), wall(1050.0)];
        let grid = Faces::new(&faces, &[std::ops::Range { start: 2, end: 3 }]);
        // A shot travelling +z, its hit reported at z = 1040 (the box's
        // face beyond the drawn wall): the wall at 1000 is 40 back.
        let met = grid
            .meet(&faces, [100.0, 500.0, 1040.0], [0.0, 0.0, 1.0], MEET, MEET)
            .expect("met");
        assert_eq!(met.face, 0);
        assert!((met.along + 40.0).abs() < 1e-6, "{}", met.along);
        assert!((met.at[2] - 1000.0).abs() < 1e-6);
        assert_eq!(met.normal, [0.0, 0.0, -1.0]);
        // Nearer the second: it is met.
        let met = grid
            .meet(&faces, [100.0, 500.0, 1120.0], [0.0, 0.0, 1.0], MEET, MEET)
            .expect("met");
        assert_eq!(met.face, 1);
        // Past the wall's edge, or beyond the reach: none.
        assert!(
            grid.meet(&faces, [1500.0, 500.0, 1000.0], [0.0, 0.0, 1.0], MEET, MEET)
                .is_none()
        );
        assert!(
            grid.meet(&faces, [0.0, 500.0, 2000.0], [0.0, 0.0, 1.0], MEET, MEET)
                .is_none()
        );
    }

    /// **The stress's fan**: as many lines as asked, unit, about the
    /// heading.
    #[test]
    fn the_stress_fans_about_the_heading() {
        let lines = stress_lines(9, 0.0);
        assert_eq!(lines.len(), 9);
        for l in &lines {
            let length = (l[0] * l[0] + l[1] * l[1] + l[2] * l[2]).sqrt();
            assert!((length - 1.0).abs() < 1e-9);
            assert!(l[0] > 0.9);
        }
        assert!(lines[0][2] < 0.0 && lines[2][2] > 0.0);
    }
}
