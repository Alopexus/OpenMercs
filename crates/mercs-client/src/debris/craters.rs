//! **Craters pressed into the drawn ground by heavy hits** (ADR 0125; the
//! owner, 2026-11-02: blow a piece out of the drawn geometry itself, "a
//! hole or a crater", entirely visual, Enhanced only).
//!
//! Each shot the simulation reports as striking the ground this step
//! (`MissionRuntime::step_impacts`, presentation only) and that the hit
//! chunks class ([`Class::of`]) leaves a [`Crater`]: a shallow bowl with a
//! slightly raised rim and a scorch about it, sized by its class
//! ([`Class::crater`], by eye, for the owner to judge in flight), never
//! deeper than [`DEEPEST`] so a Mech's planted feet, which stand on the
//! simulation's undented ground, still look right. **They stay for the
//! whole mission**: past [`PER_AREA`] within [`AREA`] of a new one, or
//! [`MOST`] in all, the oldest goes.
//!
//! The ground's look draws them (`hardware/craters.wgsl`): the bowl as a
//! slope the relief ground is lit by and a parallax that sinks its
//! texels, and the scorch as a term in its colour. Nothing is stepped and
//! nothing is read back: the simulation, collision and the walk's ground
//! are untouched. `MERCS_CRATERS=off` is the control.

use super::chunks::Class;
use mercs_render::device::TerrainCrater;

/// **`MERCS_CRATERS=off`**: no craters (the control).
pub const LEVER: &str = "MERCS_CRATERS";
/// **The look's levers**, for the owner to judge in flight: every
/// crater's radius and depth scaled (`MERCS_CRATERS_SIZE`,
/// `MERCS_CRATERS_DEPTH`, the depth still held to [`DEEPEST`]), and how
/// dark the scorch is at its darkest (`MERCS_CRATERS_SCORCH`, 0 to 1).
pub const SIZE_LEVER: &str = "MERCS_CRATERS_SIZE";
pub const DEPTH_LEVER: &str = "MERCS_CRATERS_DEPTH";
pub const SCORCH_LEVER: &str = "MERCS_CRATERS_SCORCH";
/// How much harder than its slope a bowl bends the light
/// (`MERCS_CRATERS_BEND`, 1 as it is), as a normal map is strengthened: a
/// half-metre bowl seen from a cockpit barely shades at its own slope.
pub const BEND_LEVER: &str = "MERCS_CRATERS_BEND";
/// How much a bowl's cavity darkens at its centre (`MERCS_CRATERS_CAVITY`,
/// 0 to 1).
pub const CAVITY_LEVER: &str = "MERCS_CRATERS_CAVITY";
/// **The missiles' craters scaled** (`MERCS_CRATERS_MISSILES`, radius and
/// depth, on top of the size and depth levers): an LRM's and an SRM's.
/// 1 is the defaults below; 0.5 gives round two's LRM (0.6 m, 4 cm), which
/// the owner's flight could not see (2026-11-03).
pub const MISSILES_LEVER: &str = "MERCS_CRATERS_MISSILES";
/// **The churned dirt in the bowl** (`MERCS_CRATERS_DIRT`, the owner,
/// 2026-11-04: "use a dirt texture where the crater is formed rather than
/// an indent of the existing texture"): its share over the struck ground's
/// own colour, 0 to 1; `off` (or 0) draws round three's indent of the
/// ground's own texture, `on` the default.
pub const DIRT_LEVER: &str = "MERCS_CRATERS_DIRT";
/// The dirt's share unless its lever says.
pub const DIRT: f32 = 1.0;
/// The scorch's darkest, the bend and the cavity, unless the levers say
/// (by eye).
pub const SCORCH: f32 = 0.5;
pub const BEND: f32 = 2.5;
pub const CAVITY: f32 = 0.3;
/// The most craters held in a mission, the oldest going first: what the
/// ground's buffer holds.
pub const MOST: usize = crate::hardware::craters::CRATERS_MOST;
/// The most craters within [`AREA`] of a new one; past it the oldest of
/// them goes.
pub const PER_AREA: usize = 12;
/// The area's reach about a new crater (world units, 12 m).
pub const AREA: f64 = 1_200.0;
/// The deepest the ground is pressed anywhere, however craters overlap
/// (world units, half a metre).
pub const DEEPEST: f32 = crate::hardware::craters::DEEPEST;

impl Class {
    /// **Its crater**: the bowl's radius and its depth at the centre, in
    /// metres (by eye; the owner judges them in flight). An LRM's and an
    /// SRM's are shallow; the AC/20's and Arrow IV's are the largest. A
    /// torpedo's warhead above water is an AC/20's. The missiles' were
    /// doubled on 2026-11-03 (LRM 0.6 m and 4 cm, SRM 0.9 m and 8 cm
    /// before): from the cockpit at 25 m round two's read as the blast
    /// marks the hits always left, and after the marks fade (a minute) as
    /// specks.
    #[must_use]
    pub fn crater(self) -> (f32, f32) {
        match self {
            Self::Lrm => (1.2, 0.08),
            Self::Srm => (1.4, 0.12),
            Self::Ac10 => (1.5, 0.18),
            Self::Ppc => (1.6, 0.2),
            Self::Gauss => (1.4, 0.22),
            Self::Ac20 | Self::Torpedo => (2.4, 0.38),
            Self::ArrowIv => (3.4, 0.5),
        }
    }
}

/// **The craters' look**: the radius's and the depth's scales, and the
/// scorch's darkest.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Look {
    pub size: f32,
    pub depth: f32,
    pub scorch: f32,
    pub bend: f32,
    pub cavity: f32,
    /// The missiles' craters' scale ([`MISSILES_LEVER`]).
    pub missiles: f32,
    /// The dirt's share in the bowl ([`DIRT_LEVER`]).
    pub dirt: f32,
}

impl Default for Look {
    fn default() -> Self {
        Self {
            size: 1.0,
            depth: 1.0,
            scorch: SCORCH,
            bend: BEND,
            cavity: CAVITY,
            missiles: 1.0,
            dirt: DIRT,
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
            bend: read(BEND_LEVER).unwrap_or(default.bend),
            cavity: read(CAVITY_LEVER).map_or(default.cavity, |c| c.min(1.0)),
            missiles: read(MISSILES_LEVER).unwrap_or(default.missiles),
            dirt: dirt_of(std::env::var(DIRT_LEVER).ok().as_deref()),
        }
    }
}

/// **The dirt's share a [`DIRT_LEVER`] value gives**: `off` none (round
/// three's indent), `on` or nothing [`DIRT`], a number from 0 to 1 that
/// share (above 1 held to 1); anything else [`DIRT`].
#[must_use]
pub fn dirt_of(value: Option<&str>) -> f32 {
    match value.map(str::trim) {
        Some("off") => 0.0,
        Some(text) => text
            .parse::<f32>()
            .ok()
            .filter(|d| d.is_finite() && *d >= 0.0)
            .map_or(DIRT, |d| d.min(1.0)),
        None => DIRT,
    }
}

/// **One crater**: where (world `x`, `z`), its class's radius and depth
/// (world units), its seed, its look's scorch, bend and cavity, and the
/// tick it was made on.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Crater {
    pub at: [f64; 2],
    /// The ground's height it was pressed into (world `y`).
    pub height: f32,
    pub radius: f32,
    pub depth: f32,
    pub seed: u32,
    pub scorch: f32,
    pub bend: f32,
    pub cavity: f32,
    /// The dirt's share in the bowl.
    pub dirt: f32,
    pub tick: i32,
    /// Its hit's class (whether it smokes, ADR 0152).
    pub class: Class,
}

impl Crater {
    /// A crater of `class` at `(x, z)` on ground at `height`, in `look`.
    #[must_use]
    pub fn new(class: Class, look: Look, at: [f64; 2], height: f32, seed: u32, tick: i32) -> Self {
        let (radius, depth) = class.crater();
        let missile = if matches!(class, Class::Lrm | Class::Srm) {
            look.missiles
        } else {
            1.0
        };
        let (radius, depth) = (radius * missile, depth * missile);
        Self {
            at,
            height,
            radius: radius * 100.0 * look.size,
            depth: (depth * 100.0 * look.depth).min(DEEPEST),
            seed,
            scorch: look.scorch,
            bend: look.bend,
            cavity: look.cavity,
            dirt: look.dirt,
            tick,
            class,
        }
    }

    /// What the device draws of it.
    #[must_use]
    pub fn drawn(&self) -> TerrainCrater {
        TerrainCrater {
            at: self.at,
            height: self.height,
            radius: self.radius,
            depth: self.depth,
            seed: self.seed,
            scorch: self.scorch,
            bend: self.bend,
            cavity: self.cavity,
            dirt: self.dirt,
            print: None,
        }
    }
}

/// **The mission's craters**, oldest first, what the device is handed,
/// and their look.
#[derive(Debug, Clone, Default)]
pub struct Craters {
    list: Vec<Crater>,
    drawn: Vec<TerrainCrater>,
    /// The ones added since [`Craters::take_fresh`] last took them (their
    /// smoke's, ADR 0152).
    fresh: Vec<Crater>,
    pub look: Look,
}

impl Craters {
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
    pub fn add(&mut self, crater: Crater) {
        let near: Vec<usize> = self
            .list
            .iter()
            .enumerate()
            .filter(|(_, c)| {
                let (dx, dz) = (c.at[0] - crater.at[0], c.at[1] - crater.at[1]);
                dx * dx + dz * dz < AREA * AREA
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
        self.list.push(crater);
        self.fresh.push(crater);
        self.drawn = self.list.iter().map(Crater::drawn).collect();
    }

    /// **The ones added since this was last asked**, oldest first.
    pub fn take_fresh(&mut self) -> Vec<Crater> {
        std::mem::take(&mut self.fresh)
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
    pub fn list(&self) -> &[Crater] {
        &self.list
    }

    /// What the ground draws, oldest first.
    #[must_use]
    pub fn drawn(&self) -> &[TerrainCrater] {
        &self.drawn
    }
}

/// **`MERCS_CRATERS_TRACE=1`**: a line for every heavy hit the chunks
/// class, wherever it struck (the ground, a relief tile, other scenery, an
/// actor), saying whether it pressed a crater, how far from the player,
/// and how high the ground's top stands over it (an instrument).
pub const TRACE_LEVER: &str = "MERCS_CRATERS_TRACE";

fn traced() -> bool {
    static TRACED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *TRACED.get_or_init(|| std::env::var(TRACE_LEVER).is_ok_and(|v| v.trim() == "1"))
}

/// **What a heavy hit struck**, as the craters read it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Struck {
    /// The ground the simulation's ground test met.
    Ground,
    /// A tile of the ground relief (a scenery target under Enhanced's
    /// relief): the drawn ground too.
    Relief,
    /// **A terrain sheet's top** (a scenery target its polygons refine,
    /// holding up what stands on it, not a static object), struck where
    /// the support stands within a metre of the hit: the world's faces draw
    /// it (`world.wgsl`'s `cratered_face`).
    Sheet,
    /// Other scenery (a building, a box's side), an actor or a thrown part:
    /// none.
    Else,
}

/// What `impact` struck.
#[must_use]
pub fn struck(
    runtime: &mercs_sim::mission_runtime::MissionRuntime,
    impact: &mercs_sim::projectiles::Impact,
) -> Struck {
    use mercs_sim::mission_runtime::{SCENERY_TARGET_BASE, THROWN_PART_TARGET_BASE};
    if impact.target == mercs_sim::projectiles::GROUND_TARGET {
        return Struck::Ground;
    }
    if (SCENERY_TARGET_BASE..THROWN_PART_TARGET_BASE).contains(&impact.target) {
        let index = (impact.target - SCENERY_TARGET_BASE) as usize;
        if runtime.relief.as_ref().is_some_and(|r| r.is_relief(index)) {
            return Struck::Relief;
        }
        let p = impact.position;
        let sheet = runtime
            .scenery
            .get(index)
            .is_some_and(|target| target.polygons.is_some() && target.contributes_support)
            && !matches!(runtime.scenery_statics.get(index), Some(Some(_)));
        if sheet && (runtime.support.height_at(p.x, p.z, p.y) - p.y).abs() < 100.0 {
            return Struck::Sheet;
        }
    }
    Struck::Else
}

/// **A crater for every heavy hit on the ground this step**: each impact
/// the chunks class, not in water, on the ground the simulation's ground
/// test met, a relief tile or a terrain sheet's top ([`Struck`]). Before
/// 2026-11-03 only the first pressed one: under Enhanced's relief a hit on
/// raised ground strikes the relief tile, a scenery target, and none of the
/// owner's flight's hits pressed a crater.
pub fn answer(
    craters: &mut Craters,
    runtime: &mercs_sim::mission_runtime::MissionRuntime,
    wet: &impl Fn([f64; 3]) -> bool,
) {
    let tick = runtime.tick;
    for (k, impact) in runtime.step_impacts.iter().enumerate() {
        let Some(class) = Class::of(impact.weapon_type, impact.impact_effect, impact.damage) else {
            continue;
        };
        let what = struck(runtime, impact);
        let p = impact.position;
        let at = [f64::from(p.x), f64::from(p.y), f64::from(p.z)];
        let pressed = what != Struck::Else && !wet(at);
        if traced() {
            let me = runtime.pilots.first().map(|pilot| pilot.mech.position);
            let away = me.map_or(f32::NAN, |m| {
                ((m.x - p.x).powi(2) + (m.z - p.z).powi(2)).sqrt() / 100.0
            });
            let top = runtime.support.height_below(p.x, p.z, p.y + 100_000.0);
            // A scenery piece's box, whether its polygons refine it and it
            // holds a support (a terrain sheet), and whether it is a static.
            let piece = impact
                .target
                .checked_sub(mercs_sim::mission_runtime::SCENERY_TARGET_BASE)
                .and_then(|index| {
                    let index = index as usize;
                    let target = runtime.scenery.get(index)?;
                    Some(format!(
                        " (scenery {index}: {:.0} x {:.0} x {:.0} m, polygons {}, support {}, a static {})",
                        (target.max.x - target.min.x) / 100.0,
                        (target.max.y - target.min.y) / 100.0,
                        (target.max.z - target.min.z) / 100.0,
                        target.polygons.is_some(),
                        target.contributes_support,
                        matches!(runtime.scenery_statics.get(index), Some(Some(_))),
                    ))
                })
                .filter(|_| impact.target < mercs_sim::mission_runtime::THROWN_PART_TARGET_BASE)
                .unwrap_or_default();
            println!(
                "craters trace: tick {tick} {class:?} struck {what:?} (target {:#x}{piece}) at ({:.0}, {:.0}, {:.0}), {away:.1} m from the player, the ground's top {:.0} over it, relief under {}, wet {}: {}",
                impact.target,
                p.x,
                p.y,
                p.z,
                top - p.y,
                runtime.relief_under(p),
                wet(at),
                if pressed { "pressed" } else { "none" },
            );
        }
        if !pressed {
            continue;
        }
        #[allow(clippy::cast_sign_loss, clippy::cast_possible_truncation)]
        let seed = (tick as u32).wrapping_mul(0x9E37_79B9)
            ^ (impact.entry as u32).wrapping_mul(0x85EB_CA6B)
            ^ (k as u32).wrapping_mul(0xC2B2_AE35)
            ^ 0x00C7_0000;
        let look = craters.look;
        craters.add(Crater::new(class, look, [at[0], at[2]], p.y, seed, tick));
    }
}

/// **`MERCS_CRATERS_STRESS=<n>`**: n Arrow IV craters stamped at the
/// mission's first step on an 8 m grid about the player, for timing the
/// ground with craters in view (a cost run's instrument).
pub const STRESS_LEVER: &str = "MERCS_CRATERS_STRESS";

/// **The stress's craters**: `n` of them on a square grid 8 m apart
/// centred on `centre` (world `x`, `z`), as many as fit a whole square,
/// each on the ground `height` gives there.
#[must_use]
pub fn stress(
    n: usize,
    centre: [f64; 2],
    look: Look,
    height: impl Fn(f64, f64) -> f32,
) -> Vec<Crater> {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let side = (n as f64).sqrt().floor() as usize;
    let half = (side as f64 - 1.0) * 0.5;
    (0..side * side)
        .map(|k| {
            let (i, j) = ((k % side) as f64 - half, (k / side) as f64 - half);
            #[allow(clippy::cast_possible_truncation)]
            let seed = (k as u32).wrapping_mul(0x9E37_79B9) ^ 0x00C7_5000;
            let at = [centre[0] + i * 800.0, centre[1] + j * 800.0];
            Crater::new(Class::ArrowIv, look, at, height(at[0], at[1]), seed, 0)
        })
        .collect()
}

/// **`MERCS_CRATERS_STRESS_MIX=on`**: the stress's craters of mixed sizes
/// instead (ADR 0125's "Cost", the realistic case beside the Arrow IV
/// grid): the weapons' classes in turn, each moved up to 3 m off its
/// place on the 8 m grid, `n` of them (not a whole square).
pub const STRESS_MIX_LEVER: &str = "MERCS_CRATERS_STRESS_MIX";

/// Whether [`STRESS_MIX_LEVER`] asks for the mixed stress.
#[must_use]
pub fn stress_mixed() -> bool {
    std::env::var(STRESS_MIX_LEVER).is_ok_and(|v| v.trim().eq_ignore_ascii_case("on"))
}

/// **The mixed stress's craters**: `n` of them about `centre`, as
/// [`stress`] but of every class in turn and jittered.
#[must_use]
pub fn stress_mix(
    n: usize,
    centre: [f64; 2],
    look: Look,
    height: impl Fn(f64, f64) -> f32,
) -> Vec<Crater> {
    const CLASSES: [Class; 7] = [
        Class::Lrm,
        Class::Srm,
        Class::Ac10,
        Class::Ppc,
        Class::Gauss,
        Class::Ac20,
        Class::ArrowIv,
    ];
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let side = (n as f64).sqrt().ceil() as usize;
    let half = (side as f64 - 1.0) * 0.5;
    (0..n)
        .map(|k| {
            #[allow(clippy::cast_possible_truncation)]
            let seed = (k as u32).wrapping_mul(0x9E37_79B9) ^ 0x00C7_5100;
            let jitter = |bits: u32| f64::from((seed >> bits) & 255) / 255.0 * 600.0 - 300.0;
            let (i, j) = ((k % side) as f64 - half, (k / side) as f64 - half);
            let at = [
                centre[0] + i * 800.0 + jitter(8),
                centre[1] + j * 800.0 + jitter(16),
            ];
            let class = CLASSES[k % CLASSES.len()];
            Crater::new(class, look, at, height(at[0], at[1]), seed, 0)
        })
        .collect()
}

/// How many craters `MERCS_CRATERS_STRESS` asks for; none when unset.
#[must_use]
pub fn stress_count() -> usize {
    std::env::var(STRESS_LEVER)
        .ok()
        .and_then(|v| v.trim().parse().ok())
        .unwrap_or(0)
}

/// **`MERCS_CRATERS_STRESS_AT=<x>,<z>`** (world metres): where the
/// stress's square is centred instead of about the player at the first
/// step (the city's slab for a cost run, ADR 0125's round four).
pub const STRESS_AT_LEVER: &str = "MERCS_CRATERS_STRESS_AT";

/// Where [`STRESS_AT_LEVER`] centres the stress (world units), if given.
#[must_use]
pub fn stress_at() -> Option<[f64; 2]> {
    let text = std::env::var(STRESS_AT_LEVER).ok()?;
    let parts: Vec<f64> = text
        .split(',')
        .filter_map(|v| v.trim().parse().ok())
        .collect();
    match parts[..] {
        [x, z] => Some([x * 100.0, z * 100.0]),
        _ => None,
    }
}

/// **Whether craters are pressed**: not under `MERCS_CRATERS=off`.
#[must_use]
pub fn chosen() -> bool {
    !std::env::var(LEVER).is_ok_and(|v| v.trim().eq_ignore_ascii_case("off"))
}

#[cfg(test)]
mod tests {
    use super::*;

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

    /// **Shallow, and sized by the weapon**: none deeper than half a metre,
    /// an LRM's the least, Arrow IV's the largest and deepest, an AC/20's
    /// next.
    #[test]
    fn the_craters_are_shallow_and_grow_with_the_weapon() {
        for class in CLASSES {
            let crater = Crater::new(class, Look::default(), [0.0, 0.0], 0.0, 0, 0);
            assert!(crater.depth <= DEEPEST, "{class:?}");
            assert!(
                crater.depth > 0.0 && crater.radius > crater.depth,
                "{class:?}"
            );
        }
        let (lrm, arrow, ac20) = (
            Class::Lrm.crater(),
            Class::ArrowIv.crater(),
            Class::Ac20.crater(),
        );
        for class in CLASSES {
            let (radius, depth) = class.crater();
            assert!(radius >= lrm.0 && depth >= lrm.1, "{class:?}");
            assert!(radius <= arrow.0 && depth <= arrow.1, "{class:?}");
            if class != Class::ArrowIv {
                assert!(radius <= ac20.0 && depth <= ac20.1, "{class:?}");
            }
        }
        assert!((arrow.1 - 0.5).abs() < 1e-6);
    }

    /// **The missiles' lever scales an LRM's and an SRM's alone**: at 0.5
    /// round two's LRM (0.6 m, 4 cm); an AC/20's is untouched.
    #[test]
    fn the_missiles_lever_scales_the_missiles_alone() {
        let half = Look {
            missiles: 0.5,
            ..Look::default()
        };
        let lrm = Crater::new(Class::Lrm, half, [0.0, 0.0], 0.0, 0, 0);
        assert!((lrm.radius - 60.0).abs() < 1e-3 && (lrm.depth - 4.0).abs() < 1e-3);
        let ac20 = Crater::new(Class::Ac20, half, [0.0, 0.0], 0.0, 0, 0);
        let plain = Crater::new(Class::Ac20, Look::default(), [0.0, 0.0], 0.0, 0, 0);
        assert_eq!((ac20.radius, ac20.depth), (plain.radius, plain.depth));
    }

    /// **The dirt's lever**: `off` draws round three's indent, a share
    /// between, and a crater carries its look's share to the device.
    #[test]
    fn the_dirt_lever_reads_off_on_and_a_share() {
        assert_eq!(dirt_of(None), DIRT);
        assert_eq!(dirt_of(Some("off")), 0.0);
        assert_eq!(dirt_of(Some(" on ")), DIRT);
        assert_eq!(dirt_of(Some("0.4")), 0.4);
        assert_eq!(dirt_of(Some("3")), 1.0);
        assert_eq!(dirt_of(Some("-1")), DIRT);
        let indent = Look {
            dirt: 0.0,
            ..Look::default()
        };
        let crater = Crater::new(Class::Ac20, indent, [0.0, 0.0], 0.0, 0, 0);
        assert_eq!(crater.drawn().dirt, 0.0);
        let dirt = Crater::new(Class::Ac20, Look::default(), [0.0, 0.0], 0.0, 0, 0);
        assert_eq!(dirt.drawn().dirt, 1.0);
    }

    /// **The oldest in an area goes past its cap**, the others stay; and
    /// past the mission's cap the oldest of all.
    #[test]
    fn the_oldest_goes_past_the_caps() {
        let mut craters = Craters::default();
        let look = Look::default();
        let far = Crater::new(Class::Ac20, look, [50_000.0, 0.0], 0.0, 1, 0);
        craters.add(far);
        for tick in 1..=PER_AREA as i32 + 3 {
            craters.add(Crater::new(
                Class::Ac20,
                look,
                [f64::from(tick) * 10.0, 0.0],
                0.0,
                2,
                tick,
            ));
        }
        assert_eq!(craters.list().len(), PER_AREA + 1);
        assert_eq!(craters.list()[0], far, "a crater elsewhere stays");
        assert_eq!(craters.list()[1].tick, 4, "the area's three oldest went");
        assert_eq!(craters.drawn().len(), craters.list().len());
        let mut spread = Craters::default();
        for k in 0..MOST + 5 {
            spread.add(Crater::new(
                Class::Srm,
                look,
                [k as f64 * 2.0 * AREA, 0.0],
                0.0,
                0,
                k as i32,
            ));
        }
        assert_eq!(spread.list().len(), MOST);
        assert_eq!(spread.list()[0].tick, 5);
    }

    /// **The stress's grid**: a whole square, 8 m apart, about the centre,
    /// none lost to the area's cap.
    #[test]
    fn the_stress_stamps_a_square() {
        let stamped = stress(150, [1_000.0, -2_000.0], Look::default(), |_, _| 0.0);
        assert_eq!(stamped.len(), 144);
        let mut craters = Craters::default();
        for crater in stamped {
            craters.add(crater);
        }
        assert_eq!(craters.list().len(), 144);
        let xs: Vec<f64> = craters.list().iter().map(|c| c.at[0]).collect();
        assert_eq!(xs[0], 1_000.0 - 5.5 * 800.0);
        assert_eq!(xs[11], 1_000.0 + 5.5 * 800.0);
    }

    /// **The mixed stress**: `n` craters, every class, none lost to the
    /// area's cap, none more than 3 m off its place.
    #[test]
    fn the_mixed_stress_mixes() {
        let stamped = stress_mix(60, [0.0, 0.0], Look::default(), |_, _| 0.0);
        assert_eq!(stamped.len(), 60);
        let radii: std::collections::BTreeSet<u32> =
            stamped.iter().map(|c| c.radius.to_bits()).collect();
        assert!(radii.len() >= 6, "{radii:?}");
        let mut craters = Craters::default();
        for crater in stamped {
            craters.add(crater);
        }
        assert_eq!(craters.list().len(), 60);
        assert!(
            craters
                .list()
                .iter()
                .all(|c| c.at[0].abs() <= 3.5 * 800.0 + 300.0)
        );
    }
}
