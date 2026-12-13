//! **The world's dressing, drawn** (task D3 of
//! `docs/PLAN_ENHANCED_WORLD_AND_VR.md`, [ADR 0050]): shrubs, trees, rocks
//! and grass tufts from `mercs-dressing`'s library, where D2's scatter puts
//! them, drawn through F6's instanced draw (`crate::hardware::instanced`).
//!
//! [ADR 0050]: ../../../docs/decisions/0050-world-dressing.md
//!
//! **Drawn only.** Nothing here reaches the simulation: the props have no
//! collider, the AI's probes and its line of fire never see them, and shots
//! pass through. The scatter reads the mission's masks and, with ground
//! detail on, the relief's heights; it writes nothing back. A replay, the
//! soak and `mission_fight` are the same with it on or off (D4). **Props
//! break** all the same (item 10, [`breakage`]; ADR 0102): read from the
//! live actors' boxes after each step, a tree toppled, a shrub or tuft
//! pressed flat, drawn so; still nothing written back.
//!
//! **A per-machine graphics option, on by default for a game played**
//! (item 1 of the next ten; the owner's answer of 2026-11-11 to the
//! census's first question, after flying it since October; it was off
//! "until he has flown it", his answer 11 to wave 1): Graphics → Quality →
//! *World dressing* in `graphics.json` (`world_dressing`,
//! `dressing_density`), and the lever [`LEVER`],
//! `MERCS_DRESSING=off|on|<density>` (a share from 0 to 1, or a
//! percentage), over it for a flight. A run that reads no settings (a
//! self-test, a review, a probe) draws none unless the lever asks, as
//! before ([`chosen`]). **Enhanced only**: a flight in the Classic
//! presentation draws none, whatever the option says.
//!
//! **The roof tiers are drawn whatever the option says** (round twelve,
//! the owner's "Yes"; ADR 0173 amended). Where the simulation stands the
//! city roofs' raised tiers solid (RULE 82, Enhanced's rules column, bet1
//! to bet5), a flight under Enhanced's look on the GPU world draws them:
//! with the option off, or on a map the scatter skips, the
//! tiers' own package and copies alone ([`State::Tiers`]: no scatter, no
//! street or roof props, nothing that breaks); with it on and the flight
//! starting bare, those same tiers from before the first frame while the
//! thread makes the rest, which then takes their place. Classic's look and
//! the CPU stage leave them solid and undrawn, and the log says why
//! (`roof tiers: solid but undrawn: ...`); so does a build without their
//! package.
//!
//! **What it needs.** The GPU world renderer (`MERCS_WORLD_RENDERER=gpu`, or
//! Graphics → Display → World renderer): props are drawn through the
//! instanced draw beside the resident world, per view (F5: both eyes and
//! the stereo preview). **The CPU stage draws none**; the log says so. The
//! Solaris arenas, the scenes that are no map, and a random contract's
//! scene take none either.
//!
//! **The library at first use.** The map's biome's package comes from the
//! per-user cache (`mercs_dressing::cache`, `%LOCALAPPDATA%\OpenMercs\
//! dressing-cache`), built into it the first time a biome is flown (about
//! five seconds a biome on the owner's machine). **A flight never waits for
//! it**: the mission starts bare, a thread builds or reads the package,
//! places the props and makes the maps' levels, and the frame after it
//! finishes puts them on the device and draws them. [`WAIT_LEVER`]
//! (`MERCS_DRESSING_WAIT=1`) does all of it before the flight's first frame
//! instead, which the self-tests and the standard run use so their frames
//! hold the props.
//!
//! **Placement**: deterministic clustered scatter, kept clear of roads,
//! structures, routes, markers and spawns. Props stand on the highest visible
//! authored kind-5 terrain or full remade sheet, otherwise the floor/relief.
//! Steep and discontinuous footprints are rejected. Simulation is read only.
//!
//! **Drawing**, each frame and each view: the props in cells of 100 m
//! within their layer's reach of the eye and inside the view's frustum, each
//! at the level its distance picks (level 0 nearest, a tree's card past its
//! level 2, a shrub, tuft or rock not at all past its last), batched by
//! mesh, one instanced call a layer so each sways at its own pace. **A
//! budget per frame** ([`TRIANGLE_BUDGET`]) draws every reach nearer until
//! the frame fits. The wind comes from **presentation time**: the frame's
//! interpolated tick, never the simulation's state. Lit by the world's own
//! light and fogged by its fog; with the remade textures
//! (`MERCS_TEXTURES=remade`) their normal and ORM maps light each fragment
//! as the world's material slots do.

pub mod beacons;
pub mod blast_push;
pub mod breakage;
pub mod carpet;
pub mod fall_sound;
pub mod far_casters;
pub mod foliage;
pub mod ground_blend;
pub mod metal_fall;
mod placing;
pub mod rubble;
pub mod splinters;
pub mod street_light;
mod support;
mod tumbleweeds;
pub mod urban;
pub mod wear;

use crate::hardware::Hardware;
use crate::hardware::instanced::{InstancedMaterial, InstancedMesh, InstancedMorph, about_eye};
use crate::hardware::world_materials::Map;
use mercs_dressing::biome::Biome;
use mercs_dressing::cache::{self, Cache, Source};
use mercs_dressing::package::{self, IMPOSTOR_LEVEL, Sizes};
use mercs_dressing::scatter::{self, Layer, Placement, Scatter, Settings};
use mercs_render::device::{Device, InstanceBatch, ResidentInstance, ResidentWorldFrame, Wind};
use mercs_render::math::Mat4;
use std::collections::{BTreeMap, HashMap};
use std::sync::{Arc, Mutex};
use std::time::Instant;

/// `MERCS_DRESSING=off|on|<density>`: over the Graphics page's row for a
/// flight. `on` takes the page's density (all of it when the page has
/// none); a number is a share, `0.5`, or a percentage, `50`.
pub const LEVER: &str = "MERCS_DRESSING";
/// `MERCS_DRESSING_WAIT=1`: the props ready before the first frame.
pub const WAIT_LEVER: &str = "MERCS_DRESSING_WAIT";
/// `MERCS_DRESSING_BUDGET=<triangles>`: the frame's triangle budget.
pub const BUDGET_LEVER: &str = "MERCS_DRESSING_BUDGET";
/// `MERCS_DRESSING_GRASS_BUDGET=<copies>`: the most grass-layer copies a
/// map keeps, on every biome's map. Unset, the grassland keeps
/// [`GRASSLAND_GRASS_BUDGET`] and every other biome the scatter's
/// [`scatter::Budget::DEFAULT`], 400,000. The grassland's maps reached
/// 400,000 at the grass layer's four passes, so the ground cover's density
/// there was the budget's (item 11, ADR 0201's evidence); with
/// `MERCS_DRESSING_GRASS_GRASSLAND` it is the lever for the meadow's
/// density.
pub const GRASS_BUDGET_LEVER: &str = "MERCS_DRESSING_GRASS_BUDGET";

/// **The grassland's grass copies a map** with [`GRASS_BUDGET_LEVER`]
/// unset: 1,600,000 at the grass layer's eight passes
/// ([`grass_multiplier`]), the owner's choice of the three densities he
/// was shown (2026-11-13, "1.6M now, then near-field cover"; ADR 0201).
/// The other biomes' maps never reached the scatter's 400,000 and keep it.
pub const GRASSLAND_GRASS_BUDGET: usize = 1_600_000;

/// The grass layer's copies a map on `biome`'s: what [`GRASS_BUDGET_LEVER`]
/// asks for, at most 4,000,000; unset, [`GRASSLAND_GRASS_BUDGET`] on the
/// grassland and `None` (the scatter's default) elsewhere.
fn grass_budget(biome: Biome) -> Option<usize> {
    std::env::var(GRASS_BUDGET_LEVER)
        .ok()
        .and_then(|v| v.trim().parse::<usize>().ok())
        .map(|n| n.min(4_000_000))
        .or((biome == Biome::Grassland).then_some(GRASSLAND_GRASS_BUDGET))
}

/// `MERCS_TREE_BREAK_TRACE=1`: a line for every tree a shot hits (item 10).
pub const BREAK_TRACE_LEVER: &str = "MERCS_TREE_BREAK_TRACE";

static TRACE: std::sync::LazyLock<bool> =
    std::sync::LazyLock::new(|| std::env::var(BREAK_TRACE_LEVER).is_ok_and(|v| v.trim() == "1"));
/// `MERCS_DRESSING_TRANSITIONS=morph|dither|off`: how a copy changes level
/// ([`Transitions`]); `morph` unless it says otherwise.
pub const TRANSITIONS_LEVER: &str = "MERCS_DRESSING_TRANSITIONS";
/// `MERCS_DRESSING_SCALE=<both>` or `<grass>,<shrubs>`: the drawn size of
/// grass tufts and shrubs over the library's (N10); trees and rocks keep
/// theirs. [`LOW_SCALE_CANDIDATES`] are the review's; `1` is the reviewed
/// wave 3 size.
pub const SCALE_LEVER: &str = "MERCS_DRESSING_SCALE";
/// `MERCS_DRESSING_SNAGS=full|kept|n10`: how a dead snag's coarser levels
/// keep its branches under the morph ([`Snags`], N21); `kept` unless it
/// says otherwise.
pub const SNAGS_LEVER: &str = "MERCS_DRESSING_SNAGS";

/// **The tuft and shrub sizes offered for review** (N10, the owner's B3:
/// "increase the scale of the grass tufts and bushes a bit"): a factor on
/// each copy's drawn size, its placement, density and footprint unchanged.
/// The largest is the default: the owner flew 1.3 and 1.5 on bet1scn1 and
/// chose 1.5 for both (Q27, 2026-10-13: "I think I preferred case L").
pub const LOW_SCALE_CANDIDATES: [f64; 3] = [1.15, 1.3, 1.5];

/// The default tuft and shrub factor: [`LOW_SCALE_CANDIDATES`]' largest.
pub const LOW_SCALE_DEFAULT: f64 = LOW_SCALE_CANDIDATES[2];

/// **The share of a level's distance its morph takes** (N10): a copy's
/// level morphs onto the next over the last 30% of the distance before
/// the change, the width of D3b's dithered band.
pub const MORPH_BAND: f64 = 0.3;

/// **How a copy changes level** ([`TRANSITIONS_LEVER`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Transitions {
    /// At the distance, at once: wave 2's.
    Off,
    /// D3b's: both levels across a band, each in complementary blocks of a
    /// spatial hash; the legacy library.
    Dither,
    /// N10's: the nested library, a level's vertices slid onto the next
    /// level's surface across [`MORPH_BAND`] so the change itself shows
    /// nothing; a tree's card still meets its last mesh by D3b's blocks,
    /// and grass and shrubs shrink away at their reach.
    Morph,
}

impl Transitions {
    /// The lever's word: `off`, `dither`, or `morph` (also `on`, and
    /// anything else, the default).
    #[must_use]
    pub fn of(lever: Option<&str>) -> Transitions {
        match lever.map(|v| v.trim().to_ascii_lowercase()).as_deref() {
            Some("off" | "0" | "false") => Transitions::Off,
            Some("dither") => Transitions::Dither,
            _ => Transitions::Morph,
        }
    }

    /// The library's form the transitions draw: nested for the morph, its
    /// snags' coarser levels as `snags` asks; the legacy library (and its
    /// snags) otherwise.
    #[must_use]
    pub fn form(self, snags: Snags) -> mercs_dressing::props::Form {
        use mercs_dressing::props::Form;
        match (self, snags) {
            (Transitions::Morph, Snags::N10) => Form::Nested,
            (Transitions::Morph, Snags::Kept) => Form::NestedKept,
            (Transitions::Morph, Snags::Full) => Form::NestedFull,
            (Transitions::Off | Transitions::Dither, _) => Form::Legacy,
        }
    }
}

/// The transitions the environment asks for.
#[must_use]
pub fn transitions_chosen() -> Transitions {
    Transitions::of(std::env::var(TRANSITIONS_LEVER).ok().as_deref())
}

/// **How a dead snag's coarser levels keep its branches** under the morph
/// ([`SNAGS_LEVER`], N21; the owner, after N10: "the branches on the dead
/// trees still just emerge when the player gets close, easier to just use
/// the higher LOD trees at all distances, or redo the LODs so the low LOD
/// versions of the trees keep their small branches"). Every other prop is
/// drawn alike under all three. His second option, `Kept`, is the default
/// since his Q83 to the wave 4 review ("The Kept form is good so we will use
/// that"); his first, `Full`, measured,
/// it costs at most 41,504 triangles a view on the snag maps (all
/// directions round the eye, `dressing::review::n21_snag_instances_and_triangles`),
/// 2% of [`TRIANGLE_BUDGET`], and nothing changes as the eye comes near.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Snags {
    /// N10's: the coarser levels drop the thinnest branches, each growing
    /// out of its parent across the morph as the eye comes near.
    N10,
    /// His second option: every level keeps every branch and twig card of
    /// level 0, as cheaper tubes (`mercs_dressing::props::KEPT_SNAG_DETAIL`),
    /// at 0.4 of `Full`'s triangles; the branches reshape a little across
    /// each morph.
    Kept,
    /// His first option: level 0 at every level, out to the card.
    Full,
}

impl Snags {
    /// The lever's word: `n10`, `kept`, or `full` (and anything else, the
    /// default).
    #[must_use]
    pub fn of(lever: Option<&str>) -> Snags {
        match lever.map(|v| v.trim().to_ascii_lowercase()).as_deref() {
            Some("n10") => Snags::N10,
            Some("full") => Snags::Full,
            _ => Snags::Kept,
        }
    }
}

/// The snags' levels the environment asks for.
#[must_use]
pub fn snags_chosen() -> Snags {
    Snags::of(std::env::var(SNAGS_LEVER).ok().as_deref())
}

/// The lever's grass and shrub factors: one for both, or two; each from
/// 0.25 to 4; the default where it is absent or unread.
#[must_use]
pub fn low_scale_of(lever: Option<&str>) -> [f64; 2] {
    let read = |s: &str| {
        s.trim()
            .parse::<f64>()
            .ok()
            .filter(|v| v.is_finite() && *v > 0.0)
            .map(|v| v.clamp(0.25, 4.0))
    };
    let Some(lever) = lever.filter(|v| !v.trim().is_empty()) else {
        return [LOW_SCALE_DEFAULT; 2];
    };
    match lever.split_once(',') {
        Some((grass, shrub)) => match (read(grass), read(shrub)) {
            (Some(g), Some(s)) => [g, s],
            _ => [LOW_SCALE_DEFAULT; 2],
        },
        None => read(lever).map_or([LOW_SCALE_DEFAULT; 2], |v| [v, v]),
    }
}

fn low_scale() -> [f64; 2] {
    low_scale_of(std::env::var(SCALE_LEVER).ok().as_deref())
}

/// The library's seed: the one D1's packages and the review sheets use.
pub const LIBRARY_SEED: u64 = 0;

/// **The most triangles the dressing draws in one view of a frame**: past
/// it every layer's reach is drawn in until it fits. Two million costs
/// about 1 to 1.5 ms of the RTX 3090 at 4K (ADR 0050 section 7).
pub const TRIANGLE_BUDGET: u64 = 2_000_000;

/// The side of the grid's cells, world units: 100 m.
const CELL: f64 = 10_000.0;

/// The burning trees that light the scene at most (item 10): after the
/// shots', the effects' and the plumes' lights, under the passes' 32.
pub const FIRE_LIGHTS: usize = 6;

/// The grid square a coordinate falls in.
#[allow(clippy::cast_possible_truncation)]
fn square(v: f64) -> i64 {
    (v / CELL).floor() as i64
}

/// Seconds a simulation step stands for in the wind's clock: the
/// simulation's 181 steps a second. Presentation only.
const STEPS_PER_SECOND: f64 = 181.0;

/// **How far each layer's props are drawn, and at which level**, metres:
/// the distances past which level 1, level 2 and (for trees) the card take
/// over, and the reach past which nothing is drawn. A copy's own scale
/// moves its distances with it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Reaches {
    pub levels: [f64; 3],
    pub reach: f64,
}

/// **The layers the frame draws**: the scatter's four, in [`Layer::ALL`]
/// order, then the city's street props ([`URBAN`]), which no scatter makes.
pub const LAYERS: usize = 5;

/// The street props' layer ([`urban`]): after the scatter's four.
pub const URBAN: usize = Layer::ALL.len();

/// The layers' reaches, in [`Layer::ALL`] order, then [`URBAN`].
pub const REACHES: [Reaches; LAYERS] = [
    // Trees: their card from 300 m, out to 2.5 km.
    Reaches {
        levels: [50.0, 120.0, 300.0],
        reach: 2_500.0,
    },
    // Shrubs.
    Reaches {
        levels: [30.0, 80.0, f64::INFINITY],
        reach: 200.0,
    },
    // Grass tufts.
    Reaches {
        levels: [18.0, 40.0, f64::INFINITY],
        reach: 80.0,
    },
    // Rocks and stones.
    Reaches {
        levels: [40.0, 120.0, f64::INFINITY],
        reach: 450.0,
    },
    // Street props: their levels at 100%, 45% and 25% of the triangles; a
    // small prop's last is its second.
    Reaches {
        levels: [35.0, 90.0, f64::INFINITY],
        reach: 500.0,
    },
];

/// The most a layer's tips move with the wind, world units, and the
/// wind's cycles a second for it.
const SWAY: [(f32, f32); LAYERS] = [
    (35.0, 0.16),
    (8.0, 0.3),
    (6.0, 0.45),
    (0.0, 0.0),
    (0.0, 0.0),
];

/// **Gusts across the ground** (item 11, ADR 0201; the owner: "the
/// vegetation should move in the wind"): grass and shrubs swing by their
/// layer's sway times [`gust`] at their place, so a gust's front is seen
/// crossing a field rather than every plant swaying alone; `off` sways
/// every copy by its layer's sway alone, as before.
pub const GUSTS_LEVER: &str = "MERCS_DRESSING_GUSTS";

static GUSTS: std::sync::LazyLock<bool> = std::sync::LazyLock::new(|| {
    std::env::var(GUSTS_LEVER).map_or(true, |v| !v.trim().eq_ignore_ascii_case("off"))
});

/// A gust's wavelength along the wind and its front's speed downwind
/// (metres, metres a second), and the wavelength across the wind of the
/// slow wave that bows its fronts.
pub const GUST: (f64, f64, f64) = (45.0, 7.0, 80.0);

/// **The gust at `(x, z)`** (world units) at `seconds` under a wind along
/// `direction` (a unit vector along `x` and `z`): the share of its layer's
/// sway a copy there swings by. Between gusts 0.5, under a gust's crest
/// 2.2, about 1.03 on average over the ground; the crests travel downwind
/// at [`GUST`]'s speed, their fronts bowed across the wind. A function of
/// the place and the presentation's time alone, so both eyes and a shadow
/// cascade see the same swing.
#[must_use]
pub fn gust(x: f64, z: f64, direction: [f32; 2], seconds: f64) -> f32 {
    let (along, speed, across) = GUST;
    let (dx, dz) = (f64::from(direction[0]), f64::from(direction[1]));
    let (x, z) = (x / 100.0, z / 100.0);
    let downwind = x * dx + z * dz;
    let sideways = z * dx - x * dz;
    let tau = std::f64::consts::TAU;
    let bow = 1.7 * (tau * sideways / across).sin();
    let g = 0.5 + 0.5 * (tau * (downwind - speed * seconds) / along + bow).sin();
    #[allow(clippy::cast_possible_truncation)]
    let share = (0.5 + 1.7 * g * g * g) as f32;
    share
}

/// What the option asks for.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Choice {
    Off,
    /// On, keeping this share of the scatter.
    On {
        density: f64,
    },
}

/// The lever's word over the page's `on` and `density` (percent).
#[must_use]
pub fn choice_of(lever: Option<&str>, page_on: bool, page_density: u8) -> Choice {
    let page_share = if page_density == 0 {
        1.0
    } else {
        f64::from(page_density.min(100)) / 100.0
    };
    match lever.map(|v| v.trim().to_ascii_lowercase()) {
        None => {
            if page_on {
                Choice::On {
                    density: page_share,
                }
            } else {
                Choice::Off
            }
        }
        Some(v) if v.is_empty() => choice_of(None, page_on, page_density),
        Some(v) if matches!(v.as_str(), "off" | "0" | "no" | "false") => Choice::Off,
        Some(v) if matches!(v.as_str(), "on" | "yes" | "true") => Choice::On {
            density: page_share,
        },
        Some(v) => match v.trim_end_matches('%').parse::<f64>() {
            Ok(share) if share.is_finite() && share > 0.0 => Choice::On {
                density: if share > 1.0 {
                    (share / 100.0).min(1.0)
                } else {
                    share
                },
            },
            _ => Choice::Off,
        },
    }
}

/// A choice pinned over the lever and the page, for a probe. See [`pin`].
static PINNED: Mutex<Option<Choice>> = Mutex::new(None);

/// **Pin the choice** for the missions built until it is let go (`None`):
/// what the dressing probe uses to build one mission with the props on and
/// one with them off, whatever the environment says. A pinned mission's
/// props are made before its first step, as under [`WAIT_LEVER`].
pub fn pin(choice: Option<Choice>) {
    if let Ok(mut pinned) = PINNED.lock() {
        *pinned = choice;
    }
}

fn pinned() -> bool {
    PINNED.lock().is_ok_and(|p| p.is_some())
}

/// The choice for the next mission: a pin, else the lever over the page.
#[must_use]
pub fn chosen() -> Choice {
    if let Some(pinned) = PINNED.lock().ok().and_then(|p| *p) {
        return pinned;
    }
    let (on, density) = page_of(crate::graphics_settings::played());
    choice_of(
        crate::graphics_settings::lever(LEVER).as_deref(),
        on,
        density,
    )
}

/// **The page's row for a run**, on or off and its density in percent:
/// the settings the run plays under (`graphics_settings::played`: the
/// file's, a fresh install's, or a level laid over either), whose default
/// is on; and off for a run that plays under none (a self-test, a review,
/// a probe), which draws what it drew before the default moved.
fn page_of(played: Option<crate::graphics_settings::Graphics>) -> (bool, u8) {
    played.map_or((false, 100), |page| (page.dressing, page.dressing_density))
}

fn wait() -> bool {
    pinned()
        || std::env::var(WAIT_LEVER).is_ok_and(|v| matches!(v.trim(), "1" | "on" | "yes" | "true"))
}

fn budget() -> u64 {
    std::env::var(BUDGET_LEVER)
        .ok()
        .and_then(|v| v.trim().parse::<u64>().ok())
        .unwrap_or(TRIANGLE_BUDGET)
}

/// The grass layer's passes on `biome`'s maps,
/// `MERCS_DRESSING_GRASS_<BIOME>` (0 to 8). Unset, the grassland's eight
/// with [`GRASSLAND_GRASS_BUDGET`] (the owner's dense meadow, 2026-11-13,
/// ADR 0201; four before it, the wave 3 review's) and every other biome's
/// one.
fn grass_multiplier(biome: Biome) -> f64 {
    let name = format!("MERCS_DRESSING_GRASS_{}", biome.name().to_ascii_uppercase());
    std::env::var(name)
        .ok()
        .and_then(|v| v.parse::<f64>().ok())
        .filter(|v| v.is_finite())
        .map(|v| v.clamp(0.0, 8.0))
        .unwrap_or(if biome == Biome::Grassland { 8.0 } else { 1.0 })
}

/// **The simulation's own surface** at `(x, z)` under a relief whose
/// heights `height` gives: each cell of the relief's tiles split along the
/// diagonal from its `+x` corner to its `+z` corner, every corner's height
/// rounded to `f32`, as `mercs_sim::relief::ReliefTile::height_at` has it.
#[must_use]
pub fn surface(height: &dyn Fn(f64, f64) -> f64, x: f64, z: f64) -> f64 {
    let step = mercs_sim::relief::TILE_STEP;
    // Vertex `(i, j)` stands at `i·step`, `j·step`: an integer below 2^53,
    // so the same `f64` as the cell's corner plus a step (P5).
    #[allow(clippy::cast_possible_truncation)]
    let corner = |i: i64, j: i64| f64::from(height((i * step) as f64, (j * step) as f64) as f32);
    surface_by(&corner, x, z)
}

/// [`surface`], its corners' heights read from `corner` by vertex: the
/// height at vertex `(i, j)` of the relief's tile grid, rounded to `f32`.
#[must_use]
pub fn surface_by(corner: &dyn Fn(i64, i64) -> f64, x: f64, z: f64) -> f64 {
    let step = mercs_sim::relief::TILE_STEP as f64;
    let (cells_x, cells_z) = ((x / step).floor(), (z / step).floor());
    let (x0, z0) = (cells_x * step, cells_z * step);
    let (fx, fz) = ((x - x0) / step, (z - z0) / step);
    #[allow(clippy::cast_possible_truncation)]
    let (i, j) = (cells_x as i64, cells_z as i64);
    if fx + fz <= 1.0 {
        let a = corner(i, j);
        a + (corner(i + 1, j) - a) * fx + (corner(i, j + 1) - a) * fz
    } else {
        let d = corner(i + 1, j + 1);
        d + (corner(i, j + 1) - d) * (1.0 - fx) + (corner(i + 1, j) - d) * (1.0 - fz)
    }
}

/// One prop standing in the world, as the frame reads it.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Standing {
    at: [f64; 3],
    /// `scale × cos yaw`, `scale × sin yaw`, `scale`.
    turn: [f32; 3],
    prop: u16,
    tint: f32,
    /// A painted prop's colour over its neutral bake ([`urban`]); white for
    /// every other.
    paint: [f32; 3],
    phase: f32,
    up: [f64; 3],
    reach: f64,
}

/// A grid cell of one layer's copies.
#[derive(Debug, Clone, PartialEq)]
struct Cell {
    layer: usize,
    centre: [f64; 2],
    /// The lowest foot and the highest top in it, world units.
    low: f64,
    high: f64,
    copies: std::ops::Range<u32>,
    padding: f64,
    /// **Drawn as far as the world**: the frame's limit (its far distance
    /// and its fog) for its reach, not its layer's, and no budget shrinking
    /// it. The roof tiers' cells (the owner, 2026-10-29: "the blocks on top
    /// of the buildings need to render in at the same view distance that
    /// the buildings themselves are visible").
    whole: bool,
}

/// One library prop as the frame draws it: its meshes per level (the card
/// as level 3), and their triangles.
#[derive(Debug, Clone, PartialEq)]
struct PropDraw {
    name: String,
    layer: usize,
    levels: [Vec<u32>; 4],
    triangles: [u64; 4],
    height: f64,
}

/// What the thread made: the copies in their cells, the props and the
/// device's meshes and materials, and what it took.
struct Built {
    /// The device's set it is put on as ([`Dressing::adopt`]): one a
    /// [`Built`], so the whole dressing taking the place of the tiers alone
    /// is put on the device in its turn.
    key: u64,
    copies: Vec<Standing>,
    cells: Vec<Cell>,
    props: Vec<PropDraw>,
    meshes: Vec<OwnedMesh>,
    materials: Vec<InstancedMaterial>,
    counts: BTreeMap<String, usize>,
    source: Source,
    seconds: [f64; 3],
    /// How a copy changes level: picked with the library's form, so the
    /// two always agree.
    transitions: Transitions,
    /// A splinter's mesh ([`splinters::chip_mesh`], item 10), the last of
    /// [`Self::meshes`].
    chip: u32,
    /// How the street props break ([`urban`]); none without them.
    street: urban::Breaks,
    /// The roof copies' buildings, by their place ([`urban::occluded`]):
    /// a copy its building hides from the eye is not drawn.
    occluded: HashMap<(u64, u64), mercs_dressing::roofs::Occluder>,
    /// The desert's tumbleweeds rolling in the wind (item 11); none on
    /// another biome's map.
    tumbleweeds: Option<tumbleweeds::Tumbleweeds>,
    /// The ground the grassland's foliage stands on (ADR 0209: its
    /// generator, mask, support and kinds' props); none on another biome's
    /// map, or under `MERCS_FOLIAGE=off`.
    carpet: Option<std::sync::Arc<carpet::Carpet>>,
}

impl Built {
    /// Every copy and cell as one number ([`placing::digest`]).
    fn digest(&self) -> u64 {
        placing::digest(&self.copies, &self.cells)
    }
}

/// One mesh's attributes, owned.
struct OwnedMesh {
    positions: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    uvs: Vec<[f32; 2]>,
    sway: Vec<f32>,
    indices: Vec<u32>,
    material: u32,
    /// Its morph targets (N10): positions, normals, coordinates and sway,
    /// or `None` for a mesh with none.
    morph: Option<OwnedMorph>,
    /// **Drawn into the ground** (ADR 0206 section 6,
    /// [`crate::hardware::instanced::InstancedMesh::ground`]): one over its
    /// low plant's height for a grass tuft's, a ground cover's or a shrub's
    /// or bush's, else 0.
    ground: f32,
}

/// One mesh's morph targets, owned.
struct OwnedMorph {
    positions: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    uvs: Vec<[f32; 2]>,
    sway: Vec<f32>,
}

/// Where the library stands.
enum State {
    /// The thread is making it.
    Making,
    /// **The roof tiers alone** (round twelve): their package and copies,
    /// drawn and never broken, nothing else of the dressing. A flight with
    /// the option off keeps it; one with the option on draws it from the
    /// first frame until the thread's [`State::Ready`] takes its place, and
    /// keeps it if the thread makes nothing.
    Tiers(Arc<Built>),
    /// Made, and the device's copy is under its key.
    Ready(Arc<Built>),
    /// It could not be made; said once.
    Failed,
}

/// The selection's terms carried from frame to frame: how far in the
/// budget drew the reaches; the presentation it was last looked at for;
/// and where, when and how far the budget was last fitted, and the
/// triangles that fit chose ([`refit_due`]).
#[derive(Debug, Clone, Copy)]
struct Fit {
    scale: f64,
    stamp: Option<([u64; 3], u64, u64)>,
    at: [f64; 3],
    seconds: f64,
    limit: f64,
    triangles: u64,
}

impl Fit {
    const NEW: Self = Self {
        scale: 1.0,
        stamp: None,
        at: [0.0; 3],
        seconds: 0.0,
        limit: 0.0,
        triangles: 0,
    };
}

/// **A budget with room**: a fit at the full reaches that chose less than
/// this share of the budget is fitted again only when [`refit_due`] says.
const REFIT_ROOM: f64 = 0.5;
/// How far the camera moves (world units: 25 m), how long passes
/// (seconds), and how much the far limit changes (a share) before a fit
/// with room is made again.
const REFIT_UNITS: f64 = 2_500.0;
const REFIT_SECONDS: f64 = 1.0;
const REFIT_LIMIT: f64 = 0.05;

/// **Whether the budget is fitted again** at a new presentation (item 17:
/// in the city it was fitted every frame, two unculled selections, about
/// 1.5 ms, and never bound: at most 321,234 triangles a view against
/// 2,000,000). Always where the last fit drew the reaches in or chose
/// [`REFIT_ROOM`] of `budget` or more, so a budget that binds is fitted
/// every frame as before; otherwise once the camera at `eye` has moved
/// [`REFIT_UNITS`], [`REFIT_SECONDS`] have passed or the far `limit` has
/// changed by [`REFIT_LIMIT`].
fn refit_due(fit: &Fit, eye: [f64; 3], seconds: f64, limit: f64, budget: u64) -> bool {
    #[allow(clippy::cast_precision_loss)]
    let roomy = fit.scale >= 1.0 && (fit.triangles as f64) < budget as f64 * REFIT_ROOM;
    if fit.stamp.is_none() || !roomy {
        return true;
    }
    let moved = (0..3)
        .map(|k| (eye[k] - fit.at[k]).powi(2))
        .sum::<f64>()
        .sqrt();
    let changed = (limit - fit.limit).abs() > REFIT_LIMIT * limit.min(fit.limit);
    moved > REFIT_UNITS || (seconds - fit.seconds).abs() > REFIT_SECONDS || changed
}

/// **One mission's dressing**: the scatter's props, made on a thread, and
/// what the frame needs to draw them.
pub struct Dressing {
    scene: String,
    /// The map's biome; none for the roof tiers alone on a map the scatter
    /// skips.
    biome: Option<Biome>,
    /// The scatter's share; 0 for the roof tiers alone.
    density: f64,
    state: Arc<Mutex<State>>,
    /// **The roof tiers standing solid** (RULE 82), which this dressing
    /// draws ([`State::Tiers`], or among the whole); 0 on a map with none.
    tiers: usize,
    /// **The roof tiers alone, for the whole flight** (round twelve): the
    /// option off, or a map the scatter skips. Nothing of it breaks, so the
    /// flight's step hands it no bodies and no shots ([`Self::breaks`]).
    alone: bool,
    wind: [f32; 2],
    presented: std::cell::Cell<Option<f64>>,
    /// The explosions pushing the trees this frame ([`blast_push`]), given
    /// by [`Self::feel`].
    blasts: std::cell::RefCell<Vec<blast_push::Blast>>,
    /// The view's fit, and the shadows' casters' (which reach differently).
    fit: [std::cell::Cell<Fit>; 2],
    /// The set (its [`Built::key`]) the fits were made over: the whole
    /// dressing taking the tiers' place is fitted afresh.
    fitted: std::cell::Cell<Option<u64>>,
    reported: std::cell::Cell<bool>,
    /// Whether the first frame drawn was said, the whole dressing's and the
    /// tiers alone's.
    drawn_once: std::cell::Cell<bool>,
    tiers_drawn_once: std::cell::Cell<bool>,
    /// Whether the review's street breaks were made ([`urban::REVIEW_LEVER`]).
    reviewed: std::cell::Cell<bool>,
    budget: u64,
    required_sheets: Vec<std::ops::Range<usize>>,
    support_mismatch: std::cell::Cell<bool>,
    /// The triangles and copies the last view drew, for the profile.
    pub last: std::cell::Cell<(u64, u64)>,
    /// The copies and the triangles the last view (or shadow cascade) drew,
    /// by layer ([`LAYERS`]), for the shadows' census (G7).
    pub last_layers: std::cell::Cell<[[u64; LAYERS]; 2]>,
    /// The last view's draws and copies by layer and level, for the reach
    /// census (L12b).
    pub last_detail: std::cell::Cell<Detail>,
    /// Over the flight: the views drawn, their triangles and copies summed,
    /// and the most triangles one drew. Said when the mission ends.
    tally: std::cell::Cell<[u64; 4]>,
    /// The foliage's cells made so far (ADR 0209), kept from frame to
    /// frame.
    foliage_cells: std::cell::RefCell<foliage::Cells>,
    /// Whether the foliage's field was handed to the device (ADR 0209).
    foliage_field: std::cell::Cell<bool>,
    /// What the foliage has been through this mission (ADR 0209 sections
    /// 10 to 12): trodden, cleared and burnt.
    foliage_wear: std::cell::RefCell<wear::Worn>,
    /// The props broken so far (item 10), and the cells by their grid
    /// square, made at the first test.
    breakage: std::cell::RefCell<breakage::Breakage>,
    squares: std::cell::OnceCell<HashMap<(i64, i64), Vec<u32>>>,
    /// The lamps among the copies and their lenses, found at the first
    /// night frame ([`street_light`]).
    lamps: std::cell::OnceCell<Vec<(u32, [f64; 3])>>,
    /// The roof masts among the copies ([`beacons`]), found once.
    masts: std::cell::OnceCell<Vec<u32>>,
    /// The owner's tree fall, played as a tree comes down.
    pub(crate) fall_sound: Option<fall_sound::FallSound>,
    /// A rock's break, made from the archive's sound at the first
    /// ([`rubble::BREAK_SOUND`]).
    pub(crate) rock_sound: std::cell::OnceCell<Option<mercs_audio::own::OwnSound>>,
    /// A metal prop's fall and its landing, and a street prop's crush, the
    /// archive's sounds at the first ([`metal_fall::FALL_SOUND`],
    /// [`metal_fall::LAND_SOUND`], [`metal_fall::CRUSH_SOUND`]).
    pub(crate) metal_sounds: std::cell::OnceCell<Option<metal_fall::Sounds>>,
    /// The owner's metal sounds, clear and through the hull, made on a
    /// thread of their own as the mission loads ([`metal_fall::Own`]).
    pub(crate) own_metal: metal_fall::OwnCell,
    /// The metal falls waiting on their groan's stretch: the fall, the tick
    /// it began and its seconds then ([`metal_fall::ask`]).
    pub(crate) metal_waiting: std::cell::RefCell<Vec<(breakage::MetalFall, i32, f64)>>,
    /// [`crate::debris::FIRE_END_LEVER`]`=shrink`: the burning trees',
    /// shrubs' and street wrecks' flames dying down at their ends as before
    /// (ADR 0122, part three); unset, they go out as a wreck's fire does.
    pub(crate) fires_shrink: bool,
    /// **The low cover drawn into the ground** ([`ground_blend`]), put on
    /// the device with the props; `None` draws it as before.
    ground: Option<crate::hardware::instanced::GroundBlend>,
}

impl Drop for Dressing {
    fn drop(&mut self) {
        let [views, triangles, copies, most] = self.tally.get();
        if views > 0 {
            println!(
                "{}: {} views drawn, a mean of {} props and {} triangles a view, at most {most} triangles",
                if self.alone { "roof tiers" } else { "dressing" },
                views,
                copies / views,
                triangles / views
            );
        }
        if let Some(line) = self.foliage_cells.borrow().census() {
            println!("{line}");
        }
        if let Some(line) = self.foliage_wear.borrow().census() {
            println!("{line}");
        }
    }
}

/// The foliage's look, its lever read once
/// ([`mercs_dressing::foliage::TUNE_LEVER`], ADR 0209).
fn foliage_look() -> foliage::Look {
    static LOOK: std::sync::OnceLock<foliage::Look> = std::sync::OnceLock::new();
    *LOOK.get_or_init(|| {
        std::env::var(mercs_dressing::foliage::TUNE_LEVER).map_or(foliage::Look::BUILT, |text| {
            foliage::Look::BUILT.with(&text)
        })
    })
}

impl std::fmt::Debug for Dressing {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Dressing")
            .field("scene", &self.scene)
            .field("biome", &self.biome)
            .field("density", &self.density)
            .finish_non_exhaustive()
    }
}

/// Counts the sets made, so a device never takes one mission's for
/// another's.
static SETS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

/// A 64-bit mix (splitmix64's finaliser).
fn mix(z: u64) -> u64 {
    let z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    let z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^ (z >> 31)
}

/// `[0, 1)` from a hash.
fn unit(h: u64) -> f64 {
    (h >> 11) as f64 * (1.0 / 9_007_199_254_740_992.0)
}

/// **Which way a scene's wind blows** along the ground (`x`, `z`, a unit
/// vector), by the scene's seed: what the props sway in, and the Enhanced
/// plumes drift with (item 9).
#[must_use]
pub fn scene_wind(scene: &str) -> [f32; 2] {
    let seed = scatter::scene_seed(scene);
    let angle = unit(mix(seed ^ 0x0077_696e_6400)) * std::f64::consts::TAU;
    #[allow(clippy::cast_possible_truncation)]
    [angle.cos() as f32, angle.sin() as f32]
}

/// Whether a flight's presentation is Classic's look: moved into the
/// session (ADR 0111), which the remade sheets' collision reads it in.
pub use mercs_session::rules::classic_look;

/// **Make the mission's dressing ready**, or say why there is none.
/// `masks` makes the mission's masks (`mercs_app::relief_masks`), from its
/// world, spawns and markers, only when the dressing is drawn; `relief` is
/// the relief the simulation stands on, with ground detail on;
/// `presentation` is the flight's ([`classic_look`] draws none);
/// `floor_drawn` is whether the mission draws its floor quad
/// (`mercs_app::ground::Ground::drawn`): a map whose floor is not drawn takes
/// no floor dressing (wave 5, S10: `spa1scn1`'s floor corrected away, as
/// `spa2scn1`'s and `spa3scn1`'s have no floor row). `tiers` are the roof
/// tiers the simulation stands solid (RULE 82): drawn whatever the option
/// says, under Enhanced's look ([`State::Tiers`]; round twelve), and why
/// they are not said otherwise.
#[must_use]
#[allow(clippy::too_many_arguments)]
pub fn prepare(
    scene: &str,
    planet: Option<&crate::generated_planet::Planet>,
    masks: impl FnOnce() -> mercs_app::relief_masks::MaskCensus,
    relief: Option<Arc<mercs_app::relief_install::TerrainRelief>>,
    presentation: &mercs_campaign::ruleset::Presentation,
    world: &mercs_app::world::MissionWorld,
    remade: Option<&crate::world_assets::Matched>,
    floor_drawn: bool,
    tiers: Option<Arc<mercs_app::roof_tiers::Layout>>,
) -> Option<Dressing> {
    let tiers = tiers.filter(|layout| !layout.tiers.is_empty());
    let choice = chosen();
    if classic_look(presentation) {
        if matches!(choice, Choice::On { .. }) {
            println!(
                "dressing: on ({LEVER} or Graphics, Detail, World dressing), but the Classic presentation draws the original's world; none drawn"
            );
        }
        if let Some(layout) = &tiers {
            println!(
                "roof tiers: solid but undrawn: {} stand on {scene} by the rules (Enhanced's roof tiers), and Classic's look draws the original's world (a Custom flight; Gameplay's Classic raises none)",
                layout.tiers.len()
            );
        }
        return None;
    }
    let density = match choice {
        Choice::Off => {
            return tiers.and_then(|layout| {
                tiers_alone(
                    scene,
                    &layout,
                    &format!("World dressing off: Graphics, Detail, or {LEVER}"),
                )
            });
        }
        Choice::On { density } => density,
    };
    // Why a map takes none, said here; the scatter itself is built on the
    // thread, its masks and all.
    let biome = planet.map_or_else(
        || mercs_dressing::biome::for_scene(scene),
        |planet| planet.biome(),
    );
    let class = planet.map_or_else(
        || scatter::floor_class(scene),
        |planet| planet.class.map(mercs_terrain::classes::GroundClass::name),
    );
    let why = if planet.is_none() && !mercs_dressing::biome::is_map(scene) {
        Some("not one of the 81 maps")
    } else if biome.is_none() {
        Some(if planet.is_some() {
            "no ground biome for dressing"
        } else {
            "an arena, bare for now"
        })
    } else if !floor_drawn {
        Some("its floor is not drawn: the void under a space station")
    } else if class.and_then(scatter::density).is_none() {
        Some("no floor class the scatter knows")
    } else {
        None
    };
    let (Some(biome), Some(class), None) = (biome, class, why) else {
        println!("dressing: none for {scene} ({})", why.unwrap_or("no biome"));
        return tiers.and_then(|layout| tiers_alone(scene, &layout, "no dressing on this map"));
    };
    let generated_density = planet.and_then(|_| scatter::density(class));
    // **The training maps' set** (lane wr3-dress, [`mercs_dressing::training`]):
    // a take and a level under its lever, on `tra1scn1` to `tra4scn1` alone;
    // unset R4, the owner's pick (2026-12-06); `off` scatters them as the
    // rock biome always has.
    let training = match mercs_dressing::training::chosen_or_reason() {
        Ok(choice) => mercs_dressing::training::for_scene(scene, choice),
        Err(reason) => {
            if mercs_dressing::training::SCENES.contains(&scene) {
                println!("dressing: {reason}; scattered as the rock biome's");
            }
            None
        }
    };
    let mut settings = Settings {
        density,
        ..Settings::default()
    };
    // **The foliage** (ADR 0209): on a grassland's map the low cover is
    // made round the eye, a cell at a time, so the scatter places no grass
    // and no shrubs there. Under its lever's `off`, the meadow as it was.
    let carpeted = biome == Biome::Grassland
        && scatter::meadow(biome).is_some()
        && mercs_dressing::foliage::chosen();
    if carpeted {
        settings.budget.per_layer[Layer::Shrub as usize] = 0;
        println!(
            "dressing: the foliage (ADR 0209) for the grass and shrub layers; {}=off, the meadow placed over the map",
            mercs_dressing::foliage::LEVER
        );
    } else if let Some(copies) = grass_budget(biome) {
        settings.budget.per_layer[Layer::Grass as usize] = copies;
        println!(
            "dressing: the grass layer kept to {copies} copies a map ({GRASS_BUDGET_LEVER}, {})",
            if std::env::var_os(GRASS_BUDGET_LEVER).is_some() {
                "set"
            } else {
                "the grassland's default"
            }
        );
    }
    let masks = masks();
    // Under a take, each body lying level on the floor masked by its own
    // triangles, as a road, in place of its sphere (`tra1scn1`'s and
    // `tra2scn1`'s road, whose 1.86 km sphere held the play space bare).
    let mut inputs = if training.is_some() {
        masks.level_bodies_as_roads()
    } else {
        masks.inputs
    };
    if let Some(choice) = training {
        println!(
            "dressing: {scene}: the training maps' take {} ({}={}{}): clusters a hectare times {:?} by layer (trees, shrubs, grass, rocks); {} level bod(y/ies) masked by its triangles, not its sphere",
            match choice.take {
                mercs_dressing::training::Take::R =>
                    "R, the rock biome's rocks with the desert's snags, tufts and brush",
                mercs_dressing::training::Take::D => "D, the desert's set",
            },
            mercs_dressing::training::LEVER,
            choice.name(),
            if mercs_dressing::training::defaulted() {
                ", the default; off for the rock biome's"
            } else {
                ""
            },
            choice.multipliers(),
            masks.level_spheres.len(),
        );
    }
    let streets = if planet.is_some() {
        urban::generated(scene, world)
    } else {
        urban::request(scene, world)
    };
    let mut support = support::Ground::from_world(world, remade, &mut inputs);
    support.counting = placing::profiling();
    let support = Arc::new(support);
    let grass_multiplier = if carpeted {
        0.0
    } else {
        grass_multiplier(biome)
    };
    println!(
        "dressing: support {} original / {} full remade triangles; grass clusters x{grass_multiplier}",
        support.original, support.remade
    );
    let area = scatter::mission_area(&inputs.markers, &inputs.spawns);
    let seed = planet.map_or_else(
        || scatter::scene_seed(scene),
        |planet| planet.dressing_seed(),
    );
    // **The roof tiers before the first frame** (round twelve): a flight
    // that starts bare draws its tiers from the first frame, read here (a
    // small package), while the thread makes the whole, which takes their
    // place; a flight that waits for the whole draws them in it.
    let first = match (&tiers, wait()) {
        (Some(layout), false) => match build_tiers(layout, seed) {
            Ok(built) => {
                println!(
                    "roof tiers: {} stood in {:.2} s, drawn from the first frame while the dressing is made",
                    built.copies.len(),
                    built.seconds[0]
                );
                State::Tiers(Arc::new(built))
            }
            Err(error) => {
                println!("roof tiers: solid but undrawn until the dressing is made: {error}");
                State::Making
            }
        },
        _ => State::Making,
    };
    let state = Arc::new(Mutex::new(first));
    println!(
        "dressing: {scene} is {}, floor {}, density {:.0}%, over {:.0} ha; ground {}; the library from the cache ({}){}",
        biome.name(),
        class,
        density * 100.0,
        area.hectares(),
        if relief.is_some() {
            "detail on: relief plus visible authored/full remade sheets"
        } else {
            "detail off: floor plus visible authored sheets"
        },
        Cache::user().map_or("none: no per-user directory".to_owned(), |c| c
            .root()
            .display()
            .to_string()),
        if wait() {
            format!(", made before the first frame ({WAIT_LEVER})")
        } else {
            ", made on a thread while the flight starts bare".to_owned()
        },
    );
    // The load waits for it on the machine's threads; a flight that starts
    // bare makes it on the dressing's own thread alone, as before (P5).
    let waiting = wait();
    let threads = placing::threads(waiting);
    let standing = tiers.as_ref().map_or(0, |layout| layout.tiers.len());
    let job = {
        let state = state.clone();
        let scene = scene.to_owned();
        let tiers = tiers.clone();
        move || {
            // The process's memory round the making (the dense meadow's
            // cost, measured: ADR 0201); on a thread the flight's own load
            // runs beside it and is counted too.
            let held_before = crate::vr_stall::memory();
            let made = match training {
                Some(choice) => Scatter::for_training(&scene, &inputs, settings, choice),
                None => match generated_density {
                    Some(density) => Ok(Scatter::new(seed, biome, density, &inputs, settings)),
                    None => Scatter::for_scene(&scene, &inputs, settings),
                },
            }
            .map_err(|skip| format!("{skip:?}"))
                .and_then(|scatter| {
                    let generator = if carpeted {
                        scatter.carpet(&inputs)
                    } else {
                        None
                    };
                    let mut built = build(
                        &scatter.with_grass_multiplier(grass_multiplier),
                        &area,
                        relief.as_deref(),
                        &support,
                        seed,
                        threads,
                        streets.as_ref().map(|s| (s, &inputs.boxes[..])),
                        tiers.as_deref(),
                        (&inputs.spawns, scene_wind(&scene)),
                    )?;
                    // The foliage's ground (ADR 0209): its generator from
                    // the scatter's meadow and masks, standing on the
                    // support the props stand on.
                    if carpeted {
                        // Its field's table, made here while the map loads:
                        // neither the first frame nor a cell's maker waits
                        // on it.
                        let began = Instant::now();
                        let texels = mercs_dressing::foliage::texels().len();
                        println!(
                            "foliage: the cover field's table ready ({texels} texels, {:.0} ms here)",
                            began.elapsed().as_secs_f64() * 1000.0
                        );
                        built.carpet = generator.map(|generator| {
                            std::sync::Arc::new(carpet::Carpet::new(
                                generator,
                                relief.clone(),
                                support.clone(),
                                &built.props,
                                settings.density,
                            ))
                        });
                        match &built.carpet {
                            Some(c) if c.missing().is_empty() => {
                                println!("dressing: {scene}: the foliage's ground ready");
                            }
                            Some(c) => println!(
                                "dressing: {scene}: the foliage's ground ready, but the library lacks {:?}",
                                c.missing()
                            ),
                            None => println!("dressing: {scene}: no foliage (no meadow)"),
                        }
                    }
                    Ok(built)
                });
            let next = match made {
                Ok(built) => {
                    println!(
                        "dressing: {scene}: {} props placed ({}); the {} library {} in {:.2} s, placed in {:.2} s, maps' levels in {:.2} s",
                        built.copies.len(),
                        built
                            .counts
                            .iter()
                            .filter(|(k, _)| !k.contains('/'))
                            .map(|(k, n)| format!("{n} {k}"))
                            .collect::<Vec<_>>()
                            .join(", "),
                        // The package read: the take's under the training
                        // lever, the map's biome's otherwise.
                        match training.map(|c| c.take) {
                            Some(mercs_dressing::training::Take::R) => {
                                mercs_dressing::cache::TRAINING
                            }
                            Some(mercs_dressing::training::Take::D) => Biome::Desert.name(),
                            None => biome.name(),
                        },
                        match built.source {
                            Source::Cached => "read from the cache",
                            Source::Built => "built into the cache",
                        },
                        built.seconds[0],
                        built.seconds[1],
                        built.seconds[2],
                    );
                    println!(
                        "dressing: {scene}: placement digest {:016x} over {} copies in {} cells",
                        built.digest(),
                        built.copies.len(),
                        built.cells.len()
                    );
                    if let (Some(a), Some(b)) = (held_before, crate::vr_stall::memory()) {
                        let mb = |bytes: u64| bytes as f64 / 1_048_576.0;
                        println!(
                            "dressing: {scene}: memory committed {:.1} MB before the making, {:.1} MB after ({:+.1} MB); working set {:.1} MB, {:.1} MB ({:+.1} MB)",
                            mb(a.committed),
                            mb(b.committed),
                            mb(b.committed) - mb(a.committed),
                            mb(a.working_set),
                            mb(b.working_set),
                            mb(b.working_set) - mb(a.working_set),
                        );
                    }
                    Some(State::Ready(Arc::new(built)))
                }
                Err(error) => {
                    println!("dressing: {scene}: none drawn ({error})");
                    None
                }
            };
            if let Ok(mut held) = state.lock() {
                match next {
                    Some(next) => *held = next,
                    // The tiers drawn from the first frame stay drawn.
                    None if matches!(*held, State::Tiers(_)) => {
                        println!("roof tiers: drawn alone, the dressing made nothing");
                    }
                    None => *held = State::Failed,
                }
            }
        }
    };
    if waiting {
        job();
    } else if let Err(error) = std::thread::Builder::new()
        .name("dressing".to_owned())
        .spawn(job)
    {
        println!("dressing: no thread to make it on ({error}); none drawn");
        return tiers.and_then(|layout| tiers_alone(scene, &layout, "no thread for the dressing"));
    }
    let required_sheets = remade
        .into_iter()
        .flat_map(|m| &m.substitutes)
        .filter(|s| s.package.sheet)
        .map(|s| s.original.clone())
        .collect();
    let mut dressing = Dressing::of(scene, Some(biome), density, state, standing, false);
    dressing.required_sheets = required_sheets;
    dressing.fall_sound = fall_sound::FallSound::load();
    dressing.own_metal = metal_fall::Own::spawn();
    dressing.fires_shrink = crate::debris::fire_end_shrinks(Some(
        "dressing: the burning trees', shrubs' and street wrecks' fires",
    ));
    Some(dressing)
}

/// **The roof tiers alone for the flight** (round twelve): the tiers'
/// package and copies on `scene` ([`build_tiers`]), drawn whatever the
/// option says, nothing else of the dressing; `why` the dressing is not
/// drawn. None, said, where the package is not read: the tiers stand solid
/// and undrawn.
fn tiers_alone(scene: &str, layout: &mercs_app::roof_tiers::Layout, why: &str) -> Option<Dressing> {
    match build_tiers(layout, scatter::scene_seed(scene)) {
        Ok(built) => {
            println!(
                "roof tiers: {} stood in {:.2} s, drawn alone ({why})",
                built.copies.len(),
                built.seconds[0]
            );
            let state = Arc::new(Mutex::new(State::Tiers(Arc::new(built))));
            Some(Dressing::of(
                scene,
                mercs_dressing::biome::for_scene(scene),
                0.0,
                state,
                layout.tiers.len(),
                true,
            ))
        }
        Err(error) => {
            println!("roof tiers: solid but undrawn: {error}");
            None
        }
    }
}

/// **The roof tiers' library and copies alone** (round twelve): the
/// package `build` reads after the street's ([`append_tiers`]), its
/// materials numbered from the first, its copies stood as `build` stands
/// them ([`stand_tier_copies`]: the same seed, so the same tint), and the
/// splinter's mesh last as ever (no tree bursts here; it keeps the set's
/// shape). Nothing in it breaks.
fn build_tiers(layout: &mercs_app::roof_tiers::Layout, seed: u64) -> Result<Built, String> {
    let started = Instant::now();
    let mapped = crate::resident_world::textures::chosen();
    let (mut props, mut meshes) = (Vec::new(), Vec::new());
    let library = append_tiers(&mut props, &mut meshes, 0, mapped)?;
    meshes.push(chip_mesh());
    let (mut copies, mut cells, mut counts, mut occluded) =
        (Vec::new(), Vec::new(), BTreeMap::new(), HashMap::new());
    let materials = stand_tier_copies(
        layout,
        library,
        &props,
        seed,
        (&mut copies, &mut cells),
        &mut counts,
        &mut occluded,
    );
    let chip = meshes.len() as u32 - 1;
    Ok(Built {
        key: SETS.fetch_add(1, std::sync::atomic::Ordering::Relaxed),
        chip,
        copies,
        cells,
        props,
        meshes,
        materials,
        counts,
        source: Source::Cached,
        seconds: [started.elapsed().as_secs_f64(), 0.0, 0.0],
        transitions: transitions_chosen(),
        street: urban::Breaks::default(),
        occluded,
        tumbleweeds: None,
        carpet: None,
    })
}

/// **The roof tiers' package read onto `props` and `meshes`** (ADR 0108),
/// its materials numbered from `first_material`: what [`build`] reads after
/// the street's and the roofs', and [`build_tiers`] alone. Nothing is left
/// of it where it is not read.
fn append_tiers(
    props: &mut Vec<PropDraw>,
    meshes: &mut Vec<OwnedMesh>,
    first_material: usize,
    mapped: bool,
) -> Result<urban::Library, String> {
    let (first_prop, first_mesh) = (props.len(), meshes.len());
    let folder = urban::tier_folder();
    urban::append(
        &folder,
        urban::TIER_FORMAT,
        &urban::tier_kinds(),
        props,
        meshes,
        first_material,
        mapped,
    )
    .map_err(|error| {
        props.truncate(first_prop);
        meshes.truncate(first_mesh);
        format!("no tier package ({}: {error})", folder.display())
    })
}

/// **The roof tiers stood on their roofs**, never broken (ADR 0108): their
/// copies and cells after those already placed, drawn as far as the
/// buildings; their own buildings hide them where no roof props did; and
/// counted. The library's materials, to follow the set's.
fn stand_tier_copies(
    layout: &mercs_app::roof_tiers::Layout,
    library: urban::Library,
    props: &[PropDraw],
    seed: u64,
    (copies, cells): (&mut Vec<Standing>, &mut Vec<Cell>),
    counts: &mut BTreeMap<String, usize>,
    occluded: &mut HashMap<(u64, u64), mercs_dressing::roofs::Occluder>,
) -> Vec<InstancedMaterial> {
    let (standing, mut tier_cells) = urban::stand_tiers(&layout.tiers, &library, props, seed);
    // As far as the buildings they stand on.
    for cell in &mut tier_cells {
        cell.whole = true;
    }
    // Without the roof props' lever, the tiers' own buildings.
    if occluded.is_empty() {
        *occluded = urban::occluded(
            &[],
            &layout.tiers,
            &mercs_dressing::roofs::occluders(&layout.map, &layout.tiers),
        );
    }
    let base = copies.len() as u32;
    for cell in &mut tier_cells {
        cell.copies = cell.copies.start + base..cell.copies.end + base;
    }
    *counts.entry("roof tiers".to_owned()).or_default() += standing.len();
    copies.extend(standing);
    cells.extend(tier_cells);
    library.materials
}

/// The library, the placements and the device's share of them: the
/// thread's work. `streets` asks for the city's street props among the
/// structures' footprints ([`urban`]); `tiers` gives the roof tiers the
/// simulation holds (ADR 0108), drawn whatever the street props' lever.
#[allow(clippy::too_many_arguments)]
fn build(
    scatter: &Scatter,
    area: &scatter::Area,
    relief: Option<&mercs_app::relief_install::TerrainRelief>,
    support: &support::Ground,
    seed: u64,
    threads: usize,
    streets: Option<(&urban::Request, &[mercs_terrain::mask::Footprint])>,
    tiers: Option<&mercs_app::roof_tiers::Layout>,
    (spawns, wind): (&[scatter::Point], [f32; 2]),
) -> Result<Built, String> {
    let started = Instant::now();
    let biome = scatter.biome();
    let transitions = transitions_chosen();
    let snags = snags_chosen();
    let user = Cache::user().ok_or("no per-user cache directory")?;
    let form = transitions.form(snags);
    let (folder, source, _) = match scatter.library() {
        scatter::LibraryKey::Biome(biome) => {
            user.ensure_form(biome, LIBRARY_SEED, Sizes::DEFAULT, form)?
        }
        // The training maps' take R (lane wr3-dress): its own package.
        scatter::LibraryKey::TrainingR => {
            user.ensure_training(LIBRARY_SEED, Sizes::DEFAULT, form)?
        }
    };
    let loaded = cache::load(&folder)?;
    let library_seconds = started.elapsed().as_secs_f64();
    let low = low_scale();
    println!(
        "dressing: transitions {transitions:?}, snags {snags:?} ({}), grass x{} and shrubs x{} their library size",
        folder.display(),
        low[0],
        low[1]
    );

    let mapped = crate::resident_world::textures::chosen();
    let placing = Instant::now();
    let (mut props, mut meshes) = props_of(&loaded)?;
    // The street props' library after the biome's, before the splinter,
    // which stays the last mesh.
    let mut city_seconds = 0.0;
    let mut city_tree_materials = Vec::new();
    let mut city_trees: Vec<u16> = Vec::new();
    let city = match streets {
        Some((request, _)) => {
            let read = Instant::now();
            let chip = meshes.pop();
            // The city's own trees, built into the cache the first time.
            let first_tree = props.len();
            let shared = biome == Biome::Grassland;
            match user
                .ensure_city(LIBRARY_SEED, Sizes::DEFAULT, transitions.form(snags))
                .and_then(|(folder, _, _)| cache::load(&folder))
                .and_then(|trees| {
                    // On the grassland the set's bark, rock and foliage are
                    // the biome's own maps: only its cards are its own.
                    let numbers = if shared { [0, 1, 2, 4] } else { [4, 5, 6, 7] };
                    append_package(&trees, &mut props, &mut meshes, numbers)?;
                    Ok(trees)
                }) {
                Ok(trees) => {
                    city_tree_materials = materials_of(&trees, mapped);
                    if shared {
                        city_tree_materials.drain(..3);
                    }
                    #[allow(clippy::cast_possible_truncation)]
                    city_trees.extend((first_tree..props.len()).map(|k| k as u16));
                }
                Err(error) => {
                    props.truncate(first_tree);
                    println!(
                        "dressing: no city trees ({error}); the street props' own tree stands"
                    );
                }
            }
            let library = urban::append(
                request.folder(),
                urban::FORMAT,
                &urban::street_kinds(),
                &mut props,
                &mut meshes,
                cache::material_names().len() + city_tree_materials.len(),
                mapped,
            );
            // The roofs' package after the street's (layer 3).
            let roofs = match (&library, request.roof_folder()) {
                (Ok(street), Some(folder)) => {
                    let first_prop = props.len();
                    let first_mesh = meshes.len();
                    match urban::append(
                        folder,
                        urban::ROOF_FORMAT,
                        &urban::roof_kinds(),
                        &mut props,
                        &mut meshes,
                        cache::material_names().len()
                            + city_tree_materials.len()
                            + street.materials.len(),
                        mapped,
                    ) {
                        Ok(roofs) => Some(roofs),
                        Err(error) => {
                            props.truncate(first_prop);
                            meshes.truncate(first_mesh);
                            println!("dressing: no roof props ({}: {error})", folder.display());
                            None
                        }
                    }
                }
                _ => None,
            };
            meshes.extend(chip);
            city_seconds = read.elapsed().as_secs_f64();
            match library {
                Ok(library) => {
                    println!(
                        "dressing: the street props' package read in {city_seconds:.2} s ({}){}",
                        request.folder().display(),
                        request
                            .roof_folder()
                            .filter(|_| roofs.is_some())
                            .map_or(String::new(), |f| format!(", the roofs' ({})", f.display()))
                    );
                    Some((library, roofs))
                }
                Err(error) => {
                    println!(
                        "dressing: no street props ({}: {error})",
                        request.folder().display()
                    );
                    None
                }
            }
        }
        None => None,
    };
    // The roof tiers' package (ADR 0108), after the street's and the roofs':
    // the tiers the simulation stands on are drawn whatever the lever.
    let tier_library = match tiers {
        Some(layout) if !layout.tiers.is_empty() => {
            let chip = meshes.pop();
            let first_material = cache::material_names().len()
                + city_tree_materials.len()
                + city.as_ref().map_or(0, |(street, roofs)| {
                    street.materials.len() + roofs.as_ref().map_or(0, |r| r.materials.len())
                });
            let read = append_tiers(&mut props, &mut meshes, first_material, mapped);
            meshes.extend(chip);
            match read {
                Ok(library) => Some(library),
                Err(error) => {
                    println!("roof tiers: solid but undrawn: {error}");
                    None
                }
            }
        }
        _ => None,
    };
    let by_name: HashMap<&str, usize> = props
        .iter()
        .enumerate()
        .map(|(k, p)| (p.name.as_str(), k))
        .collect();
    let placing::Placed {
        mut copies,
        mut cells,
        mut counts,
    } = placing::place(
        scatter, area, relief, support, seed, low, &props, &by_name, threads,
    );
    // The desert's tumbleweeds' lanes (item 11), on the ground the props
    // stand on.
    let tumbleweeds = tumbleweeds::Tumbleweeds::lay(
        &props,
        &by_name,
        spawns,
        wind,
        seed,
        tumbleweeds::count_of(std::env::var(tumbleweeds::LEVER).ok().as_deref()),
        &|x, z| placing::ground(relief, support, x, z),
    );
    if let Some(weeds) = &tumbleweeds {
        println!("dressing: {} tumbleweeds rolling downwind", weeds.len());
    }
    let mut urban_materials = Vec::new();
    let mut succulent_materials = Vec::new();
    let mut street = urban::Breaks::default();
    let mut occluded = HashMap::new();
    if let (Some((library, roofs)), Some((request, structures))) = (city, streets) {
        let started = Instant::now();
        let placements = request.placements(structures);
        let (roof_placements, roof_occluders) = if roofs.is_some() {
            request.roof_placements(tiers)
        } else {
            (Vec::new(), Vec::new())
        };
        occluded = urban::occluded(
            &roof_placements,
            tiers.map_or(&[][..], |l| &l.tiers[..]),
            &roof_occluders,
        );
        let ruled = started.elapsed().as_secs_f64();
        // Upright, so the relief is read once under each, not for a normal.
        let height = |x: f64, z: f64| {
            let under = relief.map_or(0.0, |r| surface(&|a, b| r.relief.height(a, b), x, z));
            support.at(&|_, _| under, x, z).height
        };
        // The city's edge from the biome's own shrubs and broadleaves (or,
        // planted hot with no broadleaf, its dry snags).
        let planting = urban::Planting::chosen(biome == Biome::Desert);
        let edge = request.edge(structures);
        let of_layer = |layer: Layer, prefix: &str| -> Vec<u16> {
            let layer = layer_index(layer);
            #[allow(clippy::cast_possible_truncation)]
            (0..props.len())
                .filter(|&k| props[k].layer == layer && props[k].name.starts_with(prefix))
                .map(|k| k as u16)
                .collect()
        };
        // The biome's shrubs, not the grassland meadow's bushes (ADR 0201
        // section 10): a hedge or a planter takes a shrub, never a 4 m
        // upright bush, so the city stands as it was planted.
        let shrubs: Vec<u16> = of_layer(Layer::Shrub, "")
            .into_iter()
            .filter(|&k| !props[usize::from(k)].name.starts_with("bush_"))
            .collect();
        let broadleaves = of_layer(Layer::Tree, "broadleaf");
        let (edge_trees, tree_scale) = if broadleaves.is_empty() && planting.snags {
            (of_layer(Layer::Tree, "snag"), urban::EDGE_SNAG_SCALE)
        } else {
            (broadleaves, urban::EDGE_TREE_SCALE)
        };
        // The desert city's succulents for the planters it gives no tree
        // (ADR 0180 as amended), built into the cache the first time: after
        // every package's props (the tiers' too, so no other prop moves) and
        // before the splinter, which stays the last mesh; their one map (the
        // package's rock slot) after every other material.
        let first_succulent = props.len();
        if planting.succulents && planting.tree_share < 1.0 {
            let first_material = cache::material_names().len()
                + city_tree_materials.len()
                + library.materials.len()
                + roofs.as_ref().map_or(0, |r| r.materials.len())
                + tier_library.as_ref().map_or(0, |t| t.materials.len());
            let chip = meshes.pop();
            let first_mesh = meshes.len();
            #[allow(clippy::cast_possible_truncation)]
            let number = first_material as u32;
            let read = user
                .ensure_succulents(LIBRARY_SEED, Sizes::DEFAULT, transitions.form(snags))
                .and_then(|(folder, _, _)| cache::load(&folder))
                .and_then(|loaded| {
                    append_package(&loaded, &mut props, &mut meshes, [number; 4])?;
                    Ok(loaded)
                });
            match read {
                Ok(loaded) => {
                    succulent_materials.extend(materials_of(&loaded, mapped).into_iter().nth(1));
                }
                Err(error) => {
                    props.truncate(first_succulent);
                    meshes.truncate(first_mesh);
                    println!("dressing: no succulents ({error}); the planters take the scrub");
                }
            }
            meshes.extend(chip);
        }
        let of_package = |recipes: &[&str]| -> Vec<u16> {
            #[allow(clippy::cast_possible_truncation)]
            (first_succulent..props.len())
                .filter(|&k| recipes.iter().any(|r| props[k].name.starts_with(r)))
                .map(|k| k as u16)
                .collect()
        };
        let rosettes = of_package(&["succulent_agave_", "succulent_aloe_"]);
        let barrels = of_package(&["succulent_barrel_", "succulent_ferocactus_"]);
        let (standing, mut city_cells) = urban::stand(
            &placements,
            &library,
            &props,
            &city_trees,
            &urban::Edge {
                placements: &edge,
                shrubs: &shrubs,
                trees: &edge_trees,
                tree_scale,
            },
            &planting,
            &urban::Succulents {
                rosettes: &rosettes,
                barrels: &barrels,
            },
            roofs.as_ref().map(|r| (&roof_placements[..], r)),
            &height,
            seed,
        );
        println!(
            "dressing: {} street props ({} on roofs) by rule in {ruled:.2} s, stood in {:.2} s; planted {} ({}=temperate|hot), a tree in {:.0}% of the planters, the edge's trees {}, {} succulents",
            standing.len(),
            roof_placements.len(),
            started.elapsed().as_secs_f64() - ruled,
            planting.name(),
            urban::PLANTING_LEVER,
            planting.tree_share * 100.0,
            edge_trees
                .first()
                .map_or("none", |&k| props[k as usize].name.as_str()),
            standing
                .iter()
                .filter(|c| c.prop as usize >= first_succulent)
                .count()
        );
        let base = copies.len() as u32;
        for cell in &mut city_cells {
            cell.copies = cell.copies.start + base..cell.copies.end + base;
        }
        urban::count(&standing, &props, roofs.as_ref(), &mut counts);
        copies.extend(standing);
        cells.extend(city_cells);
        urban_materials = library.materials;
        street = library.breaks;
        if let Some(roofs) = roofs {
            urban_materials.extend(roofs.materials);
            street.props.extend(
                roofs
                    .breaks
                    .props
                    .into_iter()
                    .map(|(prop, s)| (prop, urban::Street { roof: true, ..s })),
            );
        }
        // Their chunks are the biome's first rock, tinted.
        let rock = layer_index(Layer::Rock);
        street.chunk = props.iter().position(|p| p.layer == rock).and_then(|k| {
            let maps = loaded.materials.iter().find(|m| m.name == "rock")?;
            #[allow(clippy::cast_possible_truncation)]
            Some((
                k as u16,
                props[k].height.max(1.0),
                urban::mean_colour(maps.albedo.iter().copied()),
            ))
        });
    }
    // The roof tiers, stood on their roofs, never broken.
    let mut tier_materials = Vec::new();
    if let (Some(layout), Some(library)) = (tiers, tier_library) {
        let before = copies.len();
        tier_materials = stand_tier_copies(
            layout,
            library,
            &props,
            seed,
            (&mut copies, &mut cells),
            &mut counts,
            &mut occluded,
        );
        println!(
            "dressing: {} roof tiers stood (ADR 0108)",
            copies.len() - before
        );
    }
    // The tiers and the roof landmarks, drawn as far as the buildings.
    let whole: usize = cells
        .iter()
        .filter(|c| c.whole)
        .map(|c| c.copies.len())
        .sum();
    if whole > 0 {
        println!(
            "dressing: {whole} copies drawn as far as the world (the roof tiers and landmarks)"
        );
    }
    let placed_seconds = placing.elapsed().as_secs_f64() - city_seconds;

    let levels = Instant::now();
    let mut materials = materials_of(&loaded, mapped);
    materials.extend(city_tree_materials);
    materials.extend(urban_materials);
    materials.extend(tier_materials);
    materials.extend(succulent_materials);
    let level_seconds = levels.elapsed().as_secs_f64();
    let chip = meshes.len() as u32 - 1;
    Ok(Built {
        key: SETS.fetch_add(1, std::sync::atomic::Ordering::Relaxed),
        chip,
        copies,
        cells,
        props,
        meshes,
        materials,
        counts,
        source,
        seconds: [
            library_seconds + city_seconds,
            placed_seconds,
            level_seconds,
        ],
        transitions,
        street,
        occluded,
        tumbleweeds,
        carpet: None,
    })
}

/// The package's props and meshes: every node `<prop>.lod<level>.<material>`
/// read, the material numbered as [`cache::material_names`] numbers them.
fn props_of(loaded: &cache::Loaded) -> Result<(Vec<PropDraw>, Vec<OwnedMesh>), String> {
    let (mut props, mut meshes) = (Vec::new(), Vec::new());
    append_package(loaded, &mut props, &mut meshes, [0, 1, 2, 3])?;
    // A splinter for a splintered tree's burst (item 10), in the bark, last.
    meshes.push(chip_mesh());
    Ok((props, meshes))
}

/// A splinter's mesh ([`splinters::chip_mesh`]), in the set's first
/// material (the biome's bark).
fn chip_mesh() -> OwnedMesh {
    let (positions, normals, uvs, indices) = splinters::chip_mesh();
    OwnedMesh {
        sway: vec![0.0; positions.len()],
        positions,
        normals,
        uvs,
        indices,
        material: 0,
        morph: None,
        ground: 0.0,
    }
}

/// **A package's props and meshes appended** to `props` and `meshes`, its
/// four materials ([`cache::material_names`]' order) numbered as `numbers`
/// says (the city's trees after the biome's, or on the biome's own maps,
/// [`urban`]).
fn append_package(
    loaded: &cache::Loaded,
    props: &mut Vec<PropDraw>,
    meshes: &mut Vec<OwnedMesh>,
    numbers: [u32; 4],
) -> Result<(), String> {
    let glb = crate::remake::glb_meshes(&loaded.glb)?;
    let names = cache::material_names();
    let first_prop = props.len();
    // **The low plants drawn into the ground** (ADR 0206 section 6): the
    // grass tufts, the ground cover's fans and the shrubs and bushes, by
    // their height; a tree, a rock, a piece or a planter's succulent not.
    let mut low: Vec<Option<f32>> = vec![None; first_prop];
    for listed in loaded.manifest["props"]
        .as_array()
        .ok_or("the manifest lists no props")?
    {
        let name = listed["name"].as_str().ok_or("a prop has no name")?;
        let kind = listed["kind"].as_str().unwrap_or("");
        let layer = match kind {
            "broadleaf" | "conifer" | "snag" => Layer::Tree,
            // A succulent stands in a planter as a shrub would (ADR 0180).
            "shrub" | "succulent" => Layer::Shrub,
            "grass" => Layer::Grass,
            _ => Layer::Rock,
        };
        let height = listed["bounds_units"][1][1].as_f64().unwrap_or(0.0);
        #[allow(clippy::cast_possible_truncation)]
        low.push(
            (matches!(kind, "grass" | "cover" | "shrub") && height > 0.0).then_some(height as f32),
        );
        props.push(PropDraw {
            name: name.to_owned(),
            layer: layer_index(layer),
            levels: Default::default(),
            triangles: [0; 4],
            height,
        });
    }
    let index: HashMap<String, usize> = props
        .iter()
        .enumerate()
        .skip(first_prop)
        .map(|(k, p)| (p.name.clone(), k))
        .collect();
    for (node, mesh) in glb {
        let mut parts = node.split('.');
        let (Some(prop), Some(level), Some(material)) = (parts.next(), parts.next(), parts.next())
        else {
            continue;
        };
        let Some(&p) = index.get(prop) else {
            continue;
        };
        let Some(level) = level
            .strip_prefix("lod")
            .and_then(|l| l.parse::<usize>().ok())
            .filter(|l| *l <= IMPOSTOR_LEVEL)
        else {
            continue;
        };
        let Some(material) = names.iter().position(|n| *n == material) else {
            continue;
        };
        let sway = mesh.extra.get("_SWAY").cloned().unwrap_or_default();
        props[p].levels[level].push(meshes.len() as u32);
        props[p].triangles[level] += (mesh.indices.len() / 3) as u64;
        // A nested library's morph targets (N10), whole or not at all.
        let extra = |key: &str| mesh.extra.get(key);
        let morph = match (
            extra("_MORPH_POSITION"),
            extra("_MORPH_NORMAL"),
            extra("_MORPH_UV"),
            extra("_MORPH_SWAY"),
        ) {
            (Some(p), Some(n), Some(t), Some(s)) => Some(OwnedMorph {
                positions: p.chunks_exact(3).map(|c| [c[0], c[1], c[2]]).collect(),
                normals: n.chunks_exact(3).map(|c| [c[0], c[1], c[2]]).collect(),
                uvs: t.chunks_exact(2).map(|c| [c[0], c[1]]).collect(),
                sway: s.clone(),
            }),
            (None, None, None, None) => None,
            _ => return Err(format!("{node}: its morph targets are incomplete")),
        };
        meshes.push(OwnedMesh {
            positions: mesh.positions,
            normals: mesh.normals,
            uvs: mesh.uvs,
            sway,
            indices: mesh.indices,
            material: numbers[material],
            morph,
            ground: low.get(p).copied().flatten().map_or(0.0, |top| 1.0 / top),
        });
    }
    if props[first_prop..].iter().all(|p| p.levels[0].is_empty()) {
        return Err("the package's model holds no props".into());
    }
    Ok(())
}

fn layer_index(layer: Layer) -> usize {
    Layer::ALL.iter().position(|l| *l == layer).unwrap_or(0)
}

/// A layer's drawn size over the library's under the tuft and shrub
/// factors `low` ([`SCALE_LEVER`]): trees and rocks keep theirs.
fn low_factor(low: [f64; 2], layer: Layer) -> f64 {
    match layer {
        Layer::Grass => low[0],
        Layer::Shrub => low[1],
        Layer::Tree | Layer::Rock => 1.0,
    }
}

/// The placements as copies, in cells of [`CELL`] per layer. `grown` is
/// each placement's drawn size over the library's ([`low_factor`]), given
/// its index in `placed` and asked once for each placement with a prop in
/// the library; places and footprints are the scatter's. `tone` is a
/// placement's colour over its prop's ([`Scatter::tone`]: the meadow's
/// green and dry patches, item 11), white for every other.
fn grid(
    placed: &[Placement],
    by_name: &HashMap<&str, usize>,
    props: &[PropDraw],
    seed: u64,
    grown: &dyn Fn(usize, &Placement) -> f64,
    tone: &dyn Fn(&Placement) -> [f32; 3],
) -> (Vec<Standing>, Vec<Cell>) {
    let mut keyed: BTreeMap<(usize, i64, i64), Vec<Standing>> = BTreeMap::new();
    for (index, p) in placed.iter().enumerate() {
        let Some(&prop) = by_name.get(p.prop().as_str()) else {
            continue;
        };
        let h = mix(seed ^ mix(p.position[0].to_bits()) ^ mix(p.position[2].to_bits()));
        let factor = grown(index, p);
        let scale = p.scale * factor;
        #[allow(clippy::cast_possible_truncation)]
        let copy = Standing {
            at: p.position,
            turn: [
                (scale * p.yaw.cos()) as f32,
                (scale * p.yaw.sin()) as f32,
                scale as f32,
            ],
            prop: prop as u16,
            tint: (0.9 + 0.18 * unit(h)) as f32,
            paint: tone(p),
            phase: (unit(mix(h)) * std::f64::consts::TAU) as f32,
            up: [0.0, 1.0, 0.0],
            reach: p.reach * factor,
        };
        let layer = layer_index(p.layer);
        let cx = (p.position[0] / CELL).floor() as i64;
        let cz = (p.position[2] / CELL).floor() as i64;
        keyed.entry((layer, cx, cz)).or_default().push(copy);
    }
    pack(keyed, props, placed.len())
}

/// Copies keyed by their layer and grid square, packed in that order: the
/// copies, and a cell for each key holding its run of them.
fn pack(
    keyed: BTreeMap<(usize, i64, i64), Vec<Standing>>,
    props: &[PropDraw],
    capacity: usize,
) -> (Vec<Standing>, Vec<Cell>) {
    let mut copies = Vec::with_capacity(capacity);
    let mut cells = Vec::with_capacity(keyed.len());
    for ((layer, cx, cz), list) in keyed {
        let start = copies.len() as u32;
        let (mut low, mut high) = (f64::INFINITY, f64::NEG_INFINITY);
        let mut padding = 0.0_f64;
        for c in &list {
            let top = props[c.prop as usize].height * f64::from(c.turn[2]);
            padding = padding.max(c.reach + top * 0.5 + 35.0);
            low = low.min(c.at[1] - c.reach);
            high = high.max(c.at[1] + top);
        }
        copies.extend(list);
        cells.push(Cell {
            layer,
            centre: [(cx as f64 + 0.5) * CELL, (cz as f64 + 0.5) * CELL],
            low,
            high,
            copies: start..copies.len() as u32,
            padding,
            whole: false,
        });
    }
    (copies, cells)
}

/// **Levels for a cut-out map that keep its coverage**: each reduced
/// level's alpha scaled so as many of its texels pass one half as of the
/// full level's, so a tree's crown does not thin away with distance.
fn cutout_chain(width: u32, height: u32, rgba: &[u8]) -> Map {
    let (levels, mut bytes) =
        crate::hardware::image_look::mip_chain(width, height, rgba, true, true);
    let passing = |alpha: &mut dyn Iterator<Item = u8>, scale: f32| -> (usize, usize) {
        let (mut pass, mut all) = (0, 0);
        for a in alpha {
            all += 1;
            pass += usize::from(f32::from(a) * scale >= 127.5);
        }
        (pass, all)
    };
    let full = width as usize * height as usize;
    let (base, _) = passing(
        &mut bytes[..full * 4].iter().skip(3).step_by(4).copied(),
        1.0,
    );
    let share = base as f64 / full.max(1) as f64;
    let (mut w, mut h, mut at) = (width, height, full * 4);
    for _ in 1..levels {
        w = (w / 2).max(1);
        h = (h / 2).max(1);
        let len = (w * h * 4) as usize;
        let level = &mut bytes[at..at + len];
        // The scale whose passing share is nearest the full level's: the
        // shares step, so the search ends either side of a step and the
        // nearer side is kept.
        let share_at = |level: &[u8], scale: f32| {
            let (pass, all) = passing(&mut level.iter().skip(3).step_by(4).copied(), scale);
            pass as f64 / all.max(1) as f64
        };
        let (mut lo, mut hi) = (0.125f32, 8.0f32);
        for _ in 0..16 {
            let mid = 0.5 * (lo + hi);
            if share_at(level, mid) < share {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        let scale = if (share_at(level, lo) - share).abs() < (share_at(level, hi) - share).abs() {
            lo
        } else {
            hi
        };
        for a in level.iter_mut().skip(3).step_by(4) {
            *a = (f32::from(*a) * scale).round().min(255.0) as u8;
        }
        at += len;
    }
    Map {
        width,
        height,
        rgba: bytes,
        levels,
        recipe: None,
    }
}

/// The package's four materials for the device, with their levels made:
/// bark, rock and foliage, and the trees' cards. `mapped` lights them by
/// their normal and ORM maps (the remade textures).
fn materials_of(loaded: &cache::Loaded, mapped: bool) -> Vec<InstancedMaterial> {
    let flat = |texels: &[[u8; 4]]| -> Vec<u8> { texels.iter().flatten().copied().collect() };
    loaded
        .materials
        .iter()
        .map(|maps| {
            let card = maps.name == package::IMPOSTOR;
            let cutout = card || maps.name == "foliage";
            let albedo = if cutout {
                cutout_chain(maps.width, maps.height, &flat(&maps.albedo))
            } else {
                Map {
                    width: maps.width,
                    height: maps.height,
                    rgba: flat(&maps.albedo),
                    levels: 1,
                    recipe: None,
                }
                .chain(true, false)
            };
            let data = |texels: &[[u8; 4]]| {
                Map {
                    width: maps.width,
                    height: maps.height,
                    rgba: flat(texels),
                    levels: 1,
                    recipe: None,
                }
                .chain(false, false)
            };
            InstancedMaterial {
                albedo,
                // A card always reads its normal; the others only under the
                // remade textures' law.
                normal: (card || mapped).then(|| data(&maps.normal)),
                orm: mapped.then(|| data(&maps.orm)),
                cutout,
                card,
                mapped: mapped && !card,
                highlight: 1.0,
                tiles: !cutout,
            }
        })
        .collect()
}

/// **A map fire's flames** (a burning tree's, shrub's or street wreck's),
/// `seconds` into its burn at `pace` (ADR 0122, part three), caught at
/// tick `caught`: their size's share, their plume's kind and their light's
/// share at `tick`, or `None` when none are drawn. Under
/// [`crate::debris::FIRE_END_LEVER`]`=shrink` the burn's own flames
/// ([`breakage::burn_at`]), dying down to nothing by
/// [`breakage::BURN_OUT`]; unset, catching as those do, then full size
/// until [`breakage::BURN_OUT`] and going out there as a wreck's fire does,
/// drawn until its last smoke is done.
fn flames_at(
    shrinks: bool,
    caught: i32,
    seconds: f64,
    pace: f64,
    tick: i32,
) -> Option<(f64, mercs_render::device::PlumeKind, f64)> {
    if shrinks {
        let flames = breakage::burn_at(seconds).flames;
        return (flames > 0.0).then_some((flames, mercs_render::device::PlumeKind::Fire, flames));
    }
    let grown = (seconds / breakage::BURN_GROW).clamp(0.0, 1.0);
    if grown <= 0.0 {
        return None;
    }
    crate::debris::map_fire_out(caught, breakage::BURN_OUT / pace, grown, tick)
        .map(|(size, kind, light)| (size, kind, f64::from(light)))
}

impl Dressing {
    /// The copies placed, once made.
    #[must_use]
    pub fn placed(&self) -> usize {
        self.built().map_or(0, |b| b.copies.len())
    }

    /// Every copy and cell placed, as one number, once made (P5).
    #[cfg(test)]
    #[must_use]
    pub fn digest(&self) -> Option<u64> {
        self.built().map(|b| b.digest())
    }

    /// A dressing over `state` with nothing drawn or broken yet: no sounds,
    /// no sheets required ([`prepare`] sets the whole dressing's).
    fn of(
        scene: &str,
        biome: Option<Biome>,
        density: f64,
        state: Arc<Mutex<State>>,
        tiers: usize,
        alone: bool,
    ) -> Self {
        Self {
            scene: scene.to_owned(),
            biome,
            density,
            state,
            tiers,
            alone,
            wind: scene_wind(scene),
            presented: std::cell::Cell::new(None),
            blasts: std::cell::RefCell::new(Vec::new()),
            fit: [
                std::cell::Cell::new(Fit::NEW),
                std::cell::Cell::new(Fit::NEW),
            ],
            fitted: std::cell::Cell::new(None),
            reported: std::cell::Cell::new(false),
            drawn_once: std::cell::Cell::new(false),
            tiers_drawn_once: std::cell::Cell::new(false),
            reviewed: std::cell::Cell::new(false),
            budget: budget(),
            required_sheets: Vec::new(),
            support_mismatch: std::cell::Cell::new(false),
            last: std::cell::Cell::new((0, 0)),
            last_layers: std::cell::Cell::new([[0; LAYERS]; 2]),
            last_detail: std::cell::Cell::new(Detail::default()),
            tally: std::cell::Cell::new([0; 4]),
            foliage_cells: std::cell::RefCell::default(),
            foliage_field: std::cell::Cell::new(false),
            foliage_wear: std::cell::RefCell::default(),
            breakage: std::cell::RefCell::default(),
            squares: std::cell::OnceCell::new(),
            lamps: std::cell::OnceCell::new(),
            masts: std::cell::OnceCell::new(),
            fall_sound: None,
            rock_sound: std::cell::OnceCell::new(),
            metal_sounds: std::cell::OnceCell::new(),
            own_metal: Arc::default(),
            metal_waiting: std::cell::RefCell::default(),
            fires_shrink: false,
            ground: None,
        }
    }

    /// **The dust in the colour of the ground it rises from** (ADR 0209
    /// section 9): where the foliage's layer draws the ground, a plume of
    /// `plumes` (about `eye`) that carries the map's one ground colour
    /// `soil` (a footstep's dust, an impact's, a shock ring) takes the
    /// layer's colour at its own place instead. Elsewhere, and for every
    /// other plume, nothing changes.
    pub fn dust_over(
        &self,
        soil: [u8; 3],
        eye: [f64; 3],
        plumes: &mut [mercs_render::device::Plume],
    ) {
        use mercs_render::device::PlumeKind;
        if self.biome != Some(Biome::Grassland)
            || self.drawing().is_none()
            || !foliage::ground_layer()
        {
            return;
        }
        let look = mercs_dressing::foliage::ground_look();
        let floor = soil.map(|c| f32::from(c) / 255.0);
        for plume in plumes {
            let (PlumeKind::Dust(colour, _)
            | PlumeKind::Shock(colour)
            | PlumeKind::Puff(colour)
            | PlumeKind::Nuke { soil: colour, .. }) = &mut plume.kind
            else {
                continue;
            };
            if *colour != soil {
                continue;
            }
            let (x, z) = (
                eye[0] + f64::from(plume.base[0]),
                eye[2] + f64::from(plume.base[2]),
            );
            #[allow(clippy::cast_possible_truncation)]
            let dust = look.dust(
                floor,
                mercs_dressing::foliage::cover(x, z) as f32,
                mercs_dressing::foliage::moisture(x, z) as f32,
            );
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            {
                *colour = dust.map(|c| (c.clamp(0.0, 1.0) * 255.0).round() as u8);
            }
        }
    }

    /// **The low cover drawn into `floor`'s colour** ([`ground_blend`]):
    /// the floor image's mean, or bet1's grass where there is none; or as
    /// before under the lever's `off`.
    #[must_use]
    pub fn with_ground(mut self, floor: Option<&mercs_render::texture::Texture>) -> Self {
        self.ground = ground_blend::chosen(floor.and_then(crate::debris::mean_colour));
        self
    }

    /// **The whole dressing, once made**: what breaks, burns, lights and
    /// is reviewed. Not the roof tiers alone ([`State::Tiers`]), which
    /// none of that reads ([`Self::drawn`] draws them).
    fn built(&self) -> Option<Arc<Built>> {
        match self.state.lock().as_deref() {
            Ok(State::Ready(built)) => Some(built.clone()),
            _ => None,
        }
    }

    /// **What is drawn**: the whole dressing once made, else the roof
    /// tiers alone while they stand in for it (round twelve).
    fn drawn(&self) -> Option<Arc<Built>> {
        self.drawing().map(|(built, _)| built)
    }

    /// [`Self::drawn`], and whether it is the whole dressing.
    fn drawing(&self) -> Option<(Arc<Built>, bool)> {
        match self.state.lock().as_deref() {
            Ok(State::Ready(built)) => Some((built.clone(), true)),
            Ok(State::Tiers(built)) => Some((built.clone(), false)),
            _ => None,
        }
    }

    /// **Whether anything of it breaks** (item 10): the whole dressing,
    /// made or being made; not the roof tiers alone for the flight, which
    /// the step need hand no bodies and no shots.
    #[must_use]
    pub fn breaks(&self) -> bool {
        !self.alone
    }

    /// **The trees' feet and reaches**, world units, once made: for the
    /// probe that fires through one.
    #[must_use]
    pub fn trees(&self) -> Vec<([f64; 3], f64)> {
        let Some(built) = self.built() else {
            return Vec::new();
        };
        let tree = layer_index(Layer::Tree);
        built
            .copies
            .iter()
            .filter(|c| built.props[c.prop as usize].layer == tree)
            .map(|c| {
                (
                    c.at,
                    built.props[c.prop as usize].height * f64::from(c.turn[2]),
                )
            })
            .collect()
    }

    /// **The roof tiers drawn** (round twelve), alone or among the whole:
    /// each copy's foot on its roof (world units), the height its model is
    /// drawn to over it, and its reach about the foot; for the probe that
    /// stands a Mech on one (`tier-review`).
    #[must_use]
    pub fn tiers_drawn(&self) -> Vec<([f64; 3], f64, f64)> {
        let Some(built) = self.drawn() else {
            return Vec::new();
        };
        let kinds = urban::tier_kinds();
        built
            .copies
            .iter()
            .filter(|c| kinds.contains(&built.props[c.prop as usize].name.as_str()))
            .map(|c| {
                (
                    c.at,
                    built.props[c.prop as usize].height * f64::from(c.turn[2]),
                    c.reach,
                )
            })
            .collect()
    }

    /// **The rocks' feet and heights**, world units, once made: for the
    /// review that breaks one (item 10).
    #[must_use]
    pub fn rocks(&self) -> Vec<([f64; 3], f64)> {
        self.layer_feet(Layer::Rock)
    }

    /// The shrubs' feet and heights, as [`Self::rocks`].
    #[must_use]
    pub fn shrubs(&self) -> Vec<([f64; 3], f64)> {
        self.layer_feet(Layer::Shrub)
    }

    /// **The street and roof props that shatter** (a bin, a bench, a
    /// hydrant: `urban::Style::Shatter`), their feet, heights and kinds,
    /// once made: for the review that breaks one (round fifteen).
    #[must_use]
    pub fn street_shatters(&self) -> Vec<([f64; 3], f64, String)> {
        let Some(built) = self.built() else {
            return Vec::new();
        };
        built
            .copies
            .iter()
            .filter(|c| {
                built.props[c.prop as usize].layer == URBAN
                    && built
                        .street
                        .props
                        .get(&c.prop)
                        .is_some_and(|s| s.style == urban::Style::Shatter)
            })
            .map(|c| {
                let prop = &built.props[c.prop as usize];
                (c.at, prop.height * f64::from(c.turn[2]), prop.name.clone())
            })
            .collect()
    }

    /// One layer's feet and heights, world units, once made.
    fn layer_feet(&self, layer: Layer) -> Vec<([f64; 3], f64)> {
        let Some(built) = self.built() else {
            return Vec::new();
        };
        let wanted = layer_index(layer);
        built
            .copies
            .iter()
            .filter(|c| built.props[c.prop as usize].layer == wanted)
            .map(|c| {
                (
                    c.at,
                    built.props[c.prop as usize].height * f64::from(c.turn[2]),
                )
            })
            .collect()
    }

    /// The frame's interpolated tick, set while the frame is drawn (V2's
    /// presentation interpolation); `None` draws at the simulation's tick.
    pub fn present_at(&self, tick: Option<f64>) {
        self.presented.set(tick);
    }

    /// **The explosions the frame's trees feel** ([`blast_push`]): the
    /// debris's, given each frame before anything of it is drawn.
    pub fn feel(&self, blasts: Vec<blast_push::Blast>) {
        *self.blasts.borrow_mut() = blasts;
    }

    /// **Break what the bodies walk through** (item 10), at the
    /// simulation's `tick`: each body that has moved since it was last
    /// tested, against the trees, shrubs and tufts in the grid squares its
    /// box reaches. Presentation only ([`breakage`]). Nothing until the
    /// props are made.
    /// **The stomped cars blown up since the last call**, where and when,
    /// for the debris's blasts ([`urban::Stomp::Explode`]).
    pub fn take_pops(&self) -> Vec<([f64; 3], i32)> {
        std::mem::take(&mut self.breakage.borrow_mut().pops)
    }

    /// **The vehicles a foot came down on since the last call**, where and
    /// when, for the debris's rings of dust ([`breakage::Breakage::stomps`]).
    pub fn take_stomps(&self) -> Vec<([f64; 3], i32)> {
        std::mem::take(&mut self.breakage.borrow_mut().stomps)
    }

    pub fn touch(&self, bodies: &[breakage::Body], tick: i32) {
        let Some(built) = self.built() else {
            return;
        };
        let squares = self.squares_of(&built);
        let rock = layer_index(Layer::Rock);
        let tree = layer_index(Layer::Tree);
        let mut breakage = self.breakage.borrow_mut();
        // The review's breaks, at the first step ([`urban::REVIEW_LEVER`]).
        if let Some(share) = urban::review_share()
            && !self.reviewed.replace(true)
        {
            let broken = urban::review(
                &mut breakage,
                &built.street,
                &built.copies,
                &built.props,
                &built.cells,
                share,
                tick,
            );
            println!(
                "dressing: {broken} street props broken for review ({})",
                urban::REVIEW_LEVER
            );
        }
        for body in bodies {
            let speed = breakage.track(body, tick);
            if !breakage.moved(body) {
                continue;
            }
            // The box's farthest reach along the ground, and a prop's.
            let reach =
                body.centre[0].hypot(body.centre[2]) + body.half[0].hypot(body.half[2]) + 500.0;
            for cx in square(body.at[0] - reach)..=square(body.at[0] + reach) {
                for cz in square(body.at[2] - reach)..=square(body.at[2] + reach) {
                    let Some(cells) = squares.get(&(cx, cz)) else {
                        continue;
                    };
                    for &cell in cells {
                        let cell = &built.cells[cell as usize];
                        for index in cell.copies.clone() {
                            // A kicked car may be stepped on again where it lies.
                            let kicked = breakage
                                .broken
                                .get(&index)
                                .is_some_and(|b| b.cause == breakage::Cause::Kick);
                            if breakage.broken.contains_key(&index) && !kicked {
                                continue;
                            }
                            let copy = &built.copies[index as usize];
                            let scale = f64::from(copy.turn[2]);
                            let top = built.props[copy.prop as usize].height * scale;
                            // A street prop: crushed, toppled or shattered.
                            if cell.layer == URBAN {
                                let radius =
                                    built.street.props.get(&copy.prop).map_or(0.0, |s| s.radius)
                                        * f64::from(copy.turn[2]);
                                let at = urban::placed(
                                    copy,
                                    breakage.broken.get(&index),
                                    f64::from(tick),
                                );
                                if body.touches(at, radius * urban::CONTACT_SHARE, top) {
                                    urban::strike(
                                        &mut breakage,
                                        &built.street,
                                        index,
                                        copy,
                                        top,
                                        urban::By::Body {
                                            from: body.at,
                                            pace: breakage::pace_of(speed),
                                            speed,
                                        },
                                        tick,
                                    );
                                }
                                continue;
                            }
                            // A rock: one shorter than the body breaks, its
                            // chunks tumbling out ahead of it.
                            if cell.layer == rock {
                                if rubble::contact_breaks(top, 2.0 * body.half[1])
                                    && body.touches(copy.at, copy.reach * 0.6, top)
                                {
                                    let along = breakage::away_from(body.at, copy.at);
                                    breakage.broken.insert(
                                        index,
                                        breakage::Break {
                                            tick,
                                            away: along,
                                            cause: breakage::Cause::Shatter,
                                            pace: 1.0,
                                            cut: 0.0,
                                        },
                                    );
                                    breakage.cracked(copy.at, index);
                                    breakage.shatters.push(rubble::Shatter {
                                        rock: index,
                                        tick,
                                        foot: copy.at,
                                        height: top,
                                        scale,
                                        along,
                                        throw: rubble::CONTACT_THROW,
                                        glows: false,
                                        seen: tick,
                                        culled: false,
                                    });
                                }
                                continue;
                            }
                            // A tree breaks when the box meets its trunk; a
                            // shrub or a tuft when it meets half its spread.
                            let margin = if cell.layer == tree {
                                40.0 * scale
                            } else {
                                copy.reach * 0.5
                            };
                            if body.touches(copy.at, margin, top) {
                                let pace = breakage::pace_of(speed);
                                if cell.layer == tree {
                                    breakage.fell(breakage::Fall {
                                        at: copy.at,
                                        metres: top / 100.0,
                                        pace,
                                    });
                                }
                                breakage.broken.insert(
                                    index,
                                    breakage::Break {
                                        tick,
                                        away: breakage::away_from(body.at, copy.at),
                                        cause: breakage::Cause::Contact,
                                        pace,
                                        cut: 0.0,
                                    },
                                );
                            }
                        }
                    }
                }
            }
        }
    }

    /// The cells by their grid square, made at the first test.
    fn squares_of(&self, built: &Built) -> &HashMap<(i64, i64), Vec<u32>> {
        self.squares.get_or_init(|| {
            let mut squares: HashMap<(i64, i64), Vec<u32>> = HashMap::new();
            for (index, cell) in built.cells.iter().enumerate() {
                let key = (square(cell.centre[0]), square(cell.centre[1]));
                squares.entry(key).or_default().push(index as u32);
            }
            squares
        })
    }

    /// **Break what the shots hit** (item 10), at the simulation's `tick`:
    /// each shot's step against the trunks of the trees it passes, and where
    /// it struck against every tree, shrub and tuft in its weapon's reach
    /// ([`breakage::Weapon`], [`breakage::splash_reach`]). A tree a shot
    /// passes falls along the shot; one it lands beside, away from where it
    /// landed. Presentation only. Nothing until the props are made.
    pub fn shoot(&self, shots: &[breakage::Shot], tick: i32) {
        let Some(built) = self.built() else {
            return;
        };
        let squares = self.squares_of(&built);
        let rock = layer_index(Layer::Rock);
        let tree = layer_index(Layer::Tree);
        let mut breakage = self.breakage.borrow_mut();
        for shot in shots {
            let weapon = shot.weapon();
            if weapon == breakage::Weapon::Nothing {
                continue;
            }
            let path = breakage::path_reach(shot.weapon_type);
            let splash = if shot.struck {
                breakage::splash_reach(shot.weapon_type, shot.falls)
            } else {
                0.0
            };
            let along = shot.along();
            // The step's box along the ground, out by the reaches and a
            // prop's.
            let out = path.max(splash) + 500.0;
            let (low, high) = (
                [
                    shot.from[0].min(shot.to[0]) - out,
                    shot.from[2].min(shot.to[2]) - out,
                ],
                [
                    shot.from[0].max(shot.to[0]) + out,
                    shot.from[2].max(shot.to[2]) + out,
                ],
            );
            for cx in square(low[0])..=square(high[0]) {
                for cz in square(low[1])..=square(high[1]) {
                    let Some(cells) = squares.get(&(cx, cz)) else {
                        continue;
                    };
                    for &cell in cells {
                        let cell = &built.cells[cell as usize];
                        for index in cell.copies.clone() {
                            let copy = &built.copies[index as usize];
                            let scale = f64::from(copy.turn[2]);
                            let top = built.props[copy.prop as usize].height * scale;
                            if cell.layer == URBAN {
                                // A street prop: struck by a shot through it
                                // or landing beside it; a machine gun's round
                                // throws sparks off it.
                                let radius =
                                    built.street.props.get(&copy.prop).map_or(0.0, |s| s.radius)
                                        * f64::from(copy.turn[2]);
                                // Where it stands now: a kicked car where it lies.
                                let stands = urban::placed(
                                    copy,
                                    breakage.broken.get(&index),
                                    f64::from(tick),
                                );
                                let passed = shot.passes(stands, top * 1.34, path + radius * 0.7);
                                let landed = splash > 0.0
                                    && shot.reaches(stands, top, splash + radius * 0.5);
                                if !passed && !landed {
                                    continue;
                                }
                                let away = if passed {
                                    along.unwrap_or_else(|| breakage::away_from(shot.from, stands))
                                } else {
                                    breakage::away_from(shot.to, stands)
                                };
                                if shot.weapon_type == 5 && shot.falls {
                                    let mut at = if passed {
                                        shot.nearest(stands)
                                    } else {
                                        shot.to
                                    };
                                    at[1] = at[1].clamp(stands[1], stands[1] + top);
                                    breakage.sparks.push(rubble::Spark {
                                        at,
                                        tick,
                                        along: away,
                                        seed: index
                                            ^ u32::from_le_bytes(tick.to_le_bytes())
                                                .wrapping_mul(0x9E37),
                                    });
                                }
                                urban::strike(
                                    &mut breakage,
                                    &built.street,
                                    index,
                                    copy,
                                    top,
                                    urban::By::Shot {
                                        away,
                                        weapon_type: shot.weapon_type,
                                        falls: shot.falls,
                                    },
                                    tick,
                                );
                                continue;
                            }
                            if cell.layer == rock {
                                // A rock: struck by a shot through it or
                                // landing beside it; a machine gun's round
                                // throws sparks off it.
                                if breakage.broken.contains_key(&index) {
                                    continue;
                                }
                                let passed =
                                    shot.passes(copy.at, top * 1.34, path + copy.reach * 0.7);
                                let landed = splash > 0.0
                                    && shot.reaches(copy.at, top, splash + copy.reach * 0.5);
                                if !passed && !landed {
                                    continue;
                                }
                                let along = shot
                                    .along()
                                    .unwrap_or_else(|| breakage::away_from(shot.from, copy.at));
                                if shot.weapon_type == 5 && shot.falls {
                                    let mut at = if passed {
                                        shot.nearest(copy.at)
                                    } else {
                                        shot.to
                                    };
                                    at[1] = at[1].clamp(copy.at[1], copy.at[1] + top);
                                    breakage.sparks.push(rubble::Spark {
                                        at,
                                        tick,
                                        along,
                                        seed: index
                                            ^ u32::from_le_bytes(tick.to_le_bytes())
                                                .wrapping_mul(0x9E37),
                                    });
                                }
                                if let Some(throw) =
                                    breakage.strike_rock(index, shot.weapon_type, shot.falls, tick)
                                {
                                    if let Some(broke) = breakage.broken.get_mut(&index) {
                                        broke.away = along;
                                    }
                                    breakage.cracked(copy.at, index);
                                    breakage.shatters.push(rubble::Shatter {
                                        rock: index,
                                        tick,
                                        foot: copy.at,
                                        height: top,
                                        scale,
                                        along,
                                        throw,
                                        glows: rubble::shatter_glows(
                                            shot.weapon_type,
                                            rubble::shatter_glow_lever(),
                                        ),
                                        seen: tick,
                                        culled: false,
                                    });
                                }
                                continue;
                            }
                            if cell.layer == layer_index(Layer::Shrub) {
                                // A shrub: burnt by a laser or a flamer,
                                // shredded by a heavy weapon, struck by a
                                // shot through it or landing beside it.
                                let passed =
                                    shot.passes(copy.at, top * 1.34, path + copy.reach * 0.5);
                                let landed = splash > 0.0
                                    && shot.reaches(copy.at, top, splash + copy.reach * 0.5);
                                if !passed && !landed {
                                    continue;
                                }
                                let away = along
                                    .unwrap_or_else(|| breakage::away_from(shot.from, copy.at));
                                if breakage.strike_shrub(index, weapon, away, tick) {
                                    breakage.bursts.push(splinters::Burst {
                                        tree: index,
                                        tick,
                                        hit: [copy.at[0], copy.at[1] + top * 0.4, copy.at[2]],
                                        foot: copy.at,
                                        top,
                                        along: away,
                                        heavy: true,
                                        small: true,
                                        seen: tick,
                                        culled: false,
                                    });
                                }
                                continue;
                            }
                            if cell.layer != tree {
                                // A tuft: pressed by a landing.
                                if splash > 0.0
                                    && !breakage.broken.contains_key(&index)
                                    && shot.reaches(copy.at, top, splash + copy.reach * 0.5)
                                {
                                    breakage.broken.insert(
                                        index,
                                        breakage::Break {
                                            tick,
                                            away: breakage::away_from(shot.to, copy.at),
                                            cause: breakage::Cause::Blast,
                                            pace: 1.0,
                                            cut: 0.0,
                                        },
                                    );
                                }
                                continue;
                            }
                            let trunk = 40.0 * scale;
                            let passed = shot.passes(copy.at, top, path + trunk);
                            let away = if passed {
                                along.unwrap_or_else(|| breakage::away_from(shot.from, copy.at))
                            } else if splash > 0.0 && shot.reaches(copy.at, top, splash + trunk) {
                                let (dx, dz) = (copy.at[0] - shot.to[0], copy.at[2] - shot.to[2]);
                                if dx.hypot(dz) > 1.0 {
                                    breakage::away_from(shot.to, copy.at)
                                } else {
                                    along.unwrap_or([1.0, 0.0])
                                }
                            } else {
                                continue;
                            };
                            let broke = breakage.strike(index, weapon, away, tick);
                            if *TRACE {
                                println!(
                                    "dressing: tick {tick}: a type {} shot{} {} tree {index} ({:.1} m) at ({:.0}, {:.0}, {:.0}): {}",
                                    shot.weapon_type,
                                    if shot.falls { " (falling)" } else { "" },
                                    if passed { "passed" } else { "landed beside" },
                                    top / 100.0,
                                    copy.at[0],
                                    copy.at[1],
                                    copy.at[2],
                                    broke.map_or_else(
                                        || {
                                            format!(
                                                "no break (down already {}), burning {}",
                                                breakage.broken.contains_key(&index),
                                                breakage.burning.contains_key(&index)
                                            )
                                        },
                                        |b| format!("{:?}", b.cause)
                                    )
                                );
                            }
                            if let Some(broke) = broke {
                                breakage.fell(breakage::Fall {
                                    at: copy.at,
                                    metres: top / 100.0,
                                    pace: 1.0,
                                });
                                if broke.cause == breakage::Cause::Splinter {
                                    // Bits fly from where it was hit: the
                                    // shot's height on the trunk, or a third
                                    // up it for one that landed beside.
                                    let height = if passed {
                                        shot.nearest(copy.at)[1]
                                            .clamp(copy.at[1] + top * 0.1, copy.at[1] + top * 0.6)
                                    } else {
                                        copy.at[1] + top * 0.3
                                    };
                                    breakage.bursts.push(splinters::Burst {
                                        tree: index,
                                        tick,
                                        hit: [copy.at[0], height, copy.at[2]],
                                        foot: copy.at,
                                        top,
                                        along: broke.away,
                                        heavy: weapon != breakage::Weapon::MachineGun,
                                        small: false,
                                        seen: tick,
                                        culled: false,
                                    });
                                    // Its stump stands to where it was hit.
                                    if let Some(broke) = breakage.broken.get_mut(&index) {
                                        broke.cut = height - copy.at[1];
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    /// **The player's view at the simulation's `tick`** (item 10): each
    /// splintered tree's burst the view sees is seen now, and one unseen
    /// for [`splinters::UNSEEN_SECONDS`] is culled for good. `view_projection`
    /// is the view's camera about `eye`. Called for the views the player
    /// sees, not for the shadows' passes.
    pub fn saw(&self, view_projection: Mat4, eye: [f64; 3], tick: i32) {
        let planes = frustum(view_projection);
        for burst in &mut self.breakage.borrow_mut().bursts {
            // The burst's reach: 30 m round the tree, its height and more.
            let low = [
                burst.foot[0] - 3_000.0 - eye[0],
                burst.foot[1] - 200.0 - eye[1],
                burst.foot[2] - 3_000.0 - eye[2],
            ];
            let high = [
                burst.foot[0] + 3_000.0 - eye[0],
                burst.foot[1] + burst.top + 1_500.0 - eye[1],
                burst.foot[2] + 3_000.0 - eye[2],
            ];
            burst.look(!outside(&planes, low, high), tick);
        }
        for shatter in &mut self.breakage.borrow_mut().shatters {
            let low = [
                shatter.foot[0] - 2_000.0 - eye[0],
                shatter.foot[1] - 200.0 - eye[1],
                shatter.foot[2] - 2_000.0 - eye[2],
            ];
            let high = [
                shatter.foot[0] + 2_000.0 - eye[0],
                shatter.foot[1] + shatter.height + 500.0 - eye[1],
                shatter.foot[2] + 2_000.0 - eye[2],
            ];
            shatter.look(!outside(&planes, low, high), tick);
        }
        // Sparks long out are let go.
        self.breakage
            .borrow_mut()
            .sparks
            .retain(|spark| !spark.over(f64::from(tick - spark.tick) / STEPS_PER_SECOND));
    }

    /// How many trees are burning, standing or fallen.
    #[must_use]
    pub fn burning(&self) -> usize {
        self.breakage.borrow().burning.len()
    }

    /// **Each burning tree's flames and smoke** at the simulation's `tick`
    /// (item 10): two of item 9's fire plumes along its trunk, at two fifths
    /// and seven tenths of its height up the trunk as it leans, sized by the
    /// tree and by its flames ([`breakage::burn_at`]); then one smoke plume
    /// from its middle as the flames die. World axes, unplaced:
    /// `(base, width, height, kind, seed)`.
    #[must_use]
    pub fn fires(
        &self,
        tick: i32,
    ) -> Vec<([f64; 3], f32, f32, mercs_render::device::PlumeKind, u32)> {
        let Some(built) = self.built() else {
            return Vec::new();
        };
        let breakage = self.breakage.borrow();
        let now = f64::from(tick);
        let mut fires = Vec::new();
        let shrub_layer = layer_index(Layer::Shrub);
        for (&index, &caught) in &breakage.burning {
            let copy = &built.copies[index as usize];
            // A shrub burns faster, under one plume over its middle.
            let shrub = built.props[copy.prop as usize].layer == shrub_layer;
            let pace = if shrub {
                breakage::SHRUB_BURN_PACE
            } else {
                1.0
            };
            let seconds = (now - f64::from(caught)) / STEPS_PER_SECOND * pace;
            let burn = breakage::burn_at(seconds);
            let flames = flames_at(self.fires_shrink, caught, seconds, pace, tick);
            if flames.is_none() && burn.smoke <= 0.0 {
                continue;
            }
            let top = built.props[copy.prop as usize].height * f64::from(copy.turn[2]);
            // The trunk's way up as it leans now.
            let up = breakage
                .broken
                .get(&index)
                .map_or([0.0, 1.0, 0.0], |broke| {
                    let since = ((now - f64::from(broke.tick)) / STEPS_PER_SECOND).max(0.0);
                    let lean =
                        breakage::lean(since, breakage::fall_seconds(top / 100.0) * broke.pace);
                    [
                        lean.sin() * broke.away[0],
                        lean.cos(),
                        lean.sin() * broke.away[1],
                    ]
                });
            let along =
                |share: f64| std::array::from_fn::<f64, 3, _>(|i| copy.at[i] + up[i] * top * share);
            #[allow(clippy::cast_possible_truncation)]
            if let Some((size, kind, _)) = flames
                && shrub
            {
                let height = top * 1.4 * size;
                let mut base = along(0.35);
                base[1] -= height * 0.15;
                fires.push((
                    base,
                    (top * 0.9 * size) as f32,
                    height as f32,
                    kind,
                    index.wrapping_mul(2),
                ));
            } else if let Some((size, kind, _)) = flames {
                for (k, share) in [0.4, 0.7].into_iter().enumerate() {
                    let height = top * 0.75 * size;
                    let mut base = along(share);
                    // The flames sit in the plume's lower third: centre
                    // them on the trunk.
                    base[1] -= height * 0.15;
                    fires.push((
                        base,
                        (top * 0.4 * size) as f32,
                        height as f32,
                        kind,
                        index.wrapping_mul(2).wrapping_add(k as u32),
                    ));
                }
            }
            #[allow(clippy::cast_possible_truncation)]
            if burn.smoke > 0.0 {
                fires.push((
                    along(0.5),
                    (top * 0.5 * burn.smoke) as f32,
                    (top * 1.5 * burn.smoke) as f32,
                    mercs_render::device::PlumeKind::Smoke,
                    index.wrapping_mul(2),
                ));
            }
        }
        // A burnt wreck's fire over its middle, then its smoke: a tree's
        // burn, the wreck staying when it is out.
        for &(index, caught) in &breakage.wrecks {
            let copy = &built.copies[index as usize];
            let Some(street) = built.street.props.get(&copy.prop) else {
                continue;
            };
            // A kicked car burns where it lies.
            let at = urban::placed(copy, breakage.broken.get(&index), now);
            let seconds = (now - f64::from(caught)) / STEPS_PER_SECOND;
            let burn = breakage::burn_at(seconds);
            let top = match street.style {
                urban::Style::Wreck(wreck) => built.props[wreck as usize].height,
                _ => built.props[copy.prop as usize].height,
            }
            .max(100.0);
            #[allow(clippy::cast_possible_truncation)]
            if let Some((size, kind, _)) = flames_at(self.fires_shrink, caught, seconds, 1.0, tick)
            {
                let height = top * 2.2 * size;
                fires.push((
                    [at[0], at[1] + top * 0.4 - height * 0.15, at[2]],
                    (street.radius * 0.9 * size) as f32,
                    height as f32,
                    kind,
                    index ^ 0x00F1_2E00,
                ));
            }
            #[allow(clippy::cast_possible_truncation)]
            if burn.smoke > 0.0 || burn.flames > 0.5 {
                let smoke = burn.smoke.max(burn.flames * 0.5);
                fires.push((
                    [at[0], at[1] + top, at[2]],
                    (street.radius * 1.2 * smoke) as f32,
                    (top * 5.0 * smoke) as f32,
                    mercs_render::device::PlumeKind::Smoke,
                    index ^ 0x00F1_2E00,
                ));
            }
        }
        // A shattered rock's dust.
        for shatter in &breakage.shatters {
            let dust = shatter.dust((now - f64::from(shatter.tick)) / STEPS_PER_SECOND);
            #[allow(clippy::cast_possible_truncation)]
            if dust > 0.0 && !shatter.culled {
                fires.push((
                    [shatter.foot[0], shatter.foot[1], shatter.foot[2]],
                    (shatter.height * 2.0 * dust) as f32,
                    (shatter.height * 1.2 * dust) as f32,
                    mercs_render::device::PlumeKind::Smoke,
                    shatter.rock ^ 0x00D0_5700,
                ));
            }
        }
        // The cover's fires (ADR 0209 sections 11 and 12).
        fires.extend(self.foliage_wear.borrow().fires(now / STEPS_PER_SECOND));
        fires
    }

    /// Whether the foliage is drawn on this map: a grassland's, under its
    /// lever, the dressing made.
    fn foliage_grows(&self) -> bool {
        self.biome == Some(Biome::Grassland)
            && mercs_dressing::foliage::chosen()
            && self.drawing().is_some()
    }

    /// **A Mech's foot came down in the cover** (ADR 0209 section 10) at
    /// `at` (world `x`, `z`) at `seconds` of the mission: its sole's
    /// length along `along`, `half` its half length and half width. The
    /// plants under it lie flat and spring back.
    pub fn cover_trodden(&self, at: [f64; 2], along: [f32; 2], half: [f32; 2], seconds: f64) {
        if self.foliage_grows() {
            self.foliage_wear
                .borrow_mut()
                .trodden(at, along, half, seconds);
        }
    }

    /// **The step's strikes on the cover** (ADR 0209 sections 11 and 12):
    /// craters clear it, lasers and flamers light it, a death does both.
    /// `ground` is the ground's height at `(x, z)`, the highest under its
    /// third. The pieces of cover the clearings throw are handed back, for
    /// the debris to fly.
    #[must_use]
    pub fn cover_struck(
        &self,
        strikes: &[wear::Strike],
        ground: &dyn Fn(f64, f64, f64) -> f64,
    ) -> Vec<wear::Thrown> {
        if strikes.is_empty() || !self.foliage_grows() {
            return Vec::new();
        }
        let Some((built, _)) = self.drawing() else {
            return Vec::new();
        };
        let Some(carpet) = built.carpet.as_ref() else {
            return Vec::new();
        };
        // The leaves' colour at a place: the plants' mean over the floor's,
        // tan where the ground is dry, as the far cover's is.
        let floor = self
            .ground
            .map_or(ground_blend::NO_FLOOR.map(|c| f32::from(c) / 255.0), |g| {
                g.colour
            });
        let look = mercs_dressing::foliage::ground_look();
        let lum = 0.299 * floor[0] + 0.587 * floor[1] + 0.114 * floor[2];
        let leaf = |x: f64, z: f64| -> [f32; 3] {
            #[allow(clippy::cast_possible_truncation)]
            let lush = (mercs_dressing::foliage::moisture(x, z) * 2.0).min(1.0) as f32;
            std::array::from_fn(|k| {
                let (green, tan) = (floor[k] * look.canopy[k], lum * look.dry[k]);
                tan + (green - tan) * lush
            })
        };
        self.foliage_wear.borrow_mut().struck(
            strikes,
            STEPS_PER_SECOND,
            &wear::Ground {
                height: ground,
                // Half the mask: where most candidates stand.
                stands: &|x, z| !carpet.masked(x, z, 0.5),
                leaf: &leaf,
            },
        )
    }

    /// **The vehicles on the ground this step** (ADR 0209 section 10):
    /// the cover under each one's box lies flat where it drives, as under
    /// a Mech's foot.
    pub fn cover_rolled(&self, vehicles: &[breakage::Body], tick: i32) {
        if vehicles.is_empty() || !self.foliage_grows() {
            return;
        }
        let seconds = f64::from(tick) / STEPS_PER_SECOND;
        let mut worn = self.foliage_wear.borrow_mut();
        for body in vehicles {
            // The chassis's frame to the world's, as `Body::touches` turns
            // it; its length lies along its heading.
            let (sin, cos) = body.heading_degrees.to_radians().sin_cos();
            let at = [
                body.at[0] + body.centre[0] * cos + body.centre[2] * sin,
                body.at[2] - body.centre[0] * sin + body.centre[2] * cos,
            ];
            worn.rolled(
                body.actor,
                at,
                [sin, cos],
                [body.half[2], body.half[0]],
                seconds,
            );
        }
    }

    /// **The burning trees' lights** at the simulation's `tick`, flickering
    /// as the plumes' fires do ([`crate::plumes::fire_light`]), each as
    /// strong as its flames: the newest [`FIRE_LIGHTS`] only, after every
    /// other light.
    #[must_use]
    pub fn fire_lights(&self, tick: i32, falloff: bool) -> Vec<mercs_render::raster::PointLight> {
        let Some(built) = self.built() else {
            return Vec::new();
        };
        let breakage = self.breakage.borrow();
        let now = f64::from(tick);
        let mut newest: Vec<(u32, i32)> = breakage
            .burning
            .iter()
            .map(|(&i, &t)| (i, t))
            .chain(breakage.wrecks.iter().copied())
            .collect();
        newest.sort_by_key(|&(index, caught)| (std::cmp::Reverse(caught), index));
        #[allow(clippy::cast_possible_truncation)]
        newest
            .into_iter()
            .filter_map(|(index, caught)| {
                let copy = &built.copies[index as usize];
                let shrub = built.props[copy.prop as usize].layer == layer_index(Layer::Shrub);
                let pace = if shrub {
                    breakage::SHRUB_BURN_PACE
                } else {
                    1.0
                };
                let seconds = (now - f64::from(caught)) / STEPS_PER_SECOND * pace;
                flames_at(self.fires_shrink, caught, seconds, pace, tick)
                    .filter(|&(.., light)| light > 0.0)
                    .map(|(.., light)| {
                        let top = built.props[copy.prop as usize].height * f64::from(copy.turn[2]);
                        let at = urban::placed(copy, breakage.broken.get(&index), now);
                        crate::plumes::fire_light(
                            mercs_render::math::Vec3::new(
                                at[0] as f32,
                                (at[1] + top * 0.3) as f32,
                                at[2] as f32,
                            ),
                            index,
                            tick as f32 / STEPS_PER_SECOND as f32,
                            falloff,
                            (light * if shrub { 0.5 } else { 1.0 }) as f32,
                        )
                    })
            })
            .take(FIRE_LIGHTS)
            .collect()
    }

    /// The rocks shattered since the last call, for their sound.
    #[must_use]
    pub fn cracks_due(&self) -> Vec<([f64; 3], u32)> {
        std::mem::take(&mut self.breakage.borrow_mut().cracks)
    }

    /// The metal props toppled since the last call, and those landed by
    /// `tick`, for their sounds ([`breakage::Breakage::metal_due`]).
    #[must_use]
    pub fn metal_due(&self, tick: i32) -> (Vec<breakage::MetalFall>, Vec<breakage::MetalFall>) {
        self.breakage.borrow_mut().metal_due(tick)
    }

    /// The street props crushed under a foot since the last call, for
    /// their sound.
    #[must_use]
    pub fn crushes_due(&self) -> Vec<breakage::Crush> {
        std::mem::take(&mut self.breakage.borrow_mut().crushes)
    }

    /// The trees come down since the last call, for their sound.
    #[must_use]
    pub fn falls_due(&self) -> Vec<breakage::Fall> {
        std::mem::take(&mut self.breakage.borrow_mut().falls)
    }

    /// The props broken so far.
    #[must_use]
    pub fn broken(&self) -> usize {
        self.breakage.borrow().broken.len()
    }

    /// The break of the copy standing at `foot`, if it has broken: for a
    /// review that follows one prop.
    #[must_use]
    pub fn break_at(&self, foot: [f64; 3]) -> Option<breakage::Break> {
        let built = self.built()?;
        self.breakage
            .borrow()
            .broken
            .iter()
            .find(|(index, _)| built.copies[**index as usize].at == foot)
            .map(|(_, broke)| *broke)
    }

    /// The uploaded draw may fall back after package matching (allocation
    /// limits). Never draw props at remade heights over an archive fallback.
    pub fn supported_by(&self, world: &crate::resident_world::ResidentWorld) -> bool {
        let supported = self
            .required_sheets
            .iter()
            .all(|range| world.remade_covers(range.clone()));
        if !supported && !self.support_mismatch.replace(true) {
            println!(
                "dressing: disabled for this resident world: a required full remade support sheet fell back to archive drawing"
            );
            if self.tiers > 0 {
                println!(
                    "roof tiers: solid but undrawn: {} stand, and the dressing that draws them is disabled",
                    self.tiers
                );
            }
        }
        supported
    }

    /// The log's word for it: the roof tiers alone, or the dressing.
    fn label(&self) -> &'static str {
        if self.alone { "roof tiers" } else { "dressing" }
    }

    /// **Put the props on `device`** once they are made and it does not
    /// hold them: the first frame after the thread finishes, or before the
    /// first for the roof tiers alone. Says once what it put there.
    /// `gpu_world` is whether the GPU world draws this flight; the CPU stage
    /// draws no props, nor the roof tiers, and says so once.
    pub fn adopt(&self, device: &mut Hardware, gpu_world: bool) {
        if !gpu_world {
            if !self.reported.replace(true) {
                if !self.alone {
                    println!(
                        "dressing: the CPU stage draws no props; the GPU world renderer does ({}=gpu, or Graphics, Display, World renderer)",
                        crate::graphics_settings::WORLD_RENDERER_LEVER
                    );
                }
                if self.tiers > 0 {
                    println!(
                        "roof tiers: solid but undrawn: {} stand, and the CPU stage draws none; the GPU world renderer does ({}=gpu, or Graphics, Display, World renderer)",
                        self.tiers,
                        crate::graphics_settings::WORLD_RENDERER_LEVER
                    );
                }
            }
            return;
        }
        let Some(built) = self.drawn() else {
            return;
        };
        if device.instanced_key() == Some(built.key) {
            return;
        }
        let started = Instant::now();
        let meshes: Vec<InstancedMesh<'_>> = built
            .meshes
            .iter()
            .map(|m| InstancedMesh {
                positions: &m.positions,
                normals: &m.normals,
                uvs: &m.uvs,
                sway: &m.sway,
                indices: &m.indices,
                material: m.material,
                morph: m.morph.as_ref().map(|t| InstancedMorph {
                    positions: &t.positions,
                    normals: &t.normals,
                    uvs: &t.uvs,
                    sway: &t.sway,
                }),
                ground: m.ground,
            })
            // Item 13: Enhanced's debris pieces after the props, in the
            // white material ([`Self::debris_base`]).
            .chain(crate::debris::instanced_meshes())
            .collect();
        let held = device.upload_instanced_with(&meshes, &built.materials, built.key);
        // The device lets the foliage go with the set it was made beside:
        // the next frame puts it back. Without this, a first frame drawn
        // before the props arrived (the debris's set alone on the device)
        // took the foliage up beside that set, and the props' arrival
        // left the flight without plants (seen on the phone, 2026-11-29,
        // once the pipeline cache had shortened the load).
        self.foliage_cells.borrow_mut().device_lost();
        device.set_instanced_ground(self.ground);
        match held {
            Ok(held) => println!(
                "{}: {held} meshes and {} materials on the device ({} MiB of maps) in {:.1} ms",
                if self.built().is_some() {
                    "dressing"
                } else {
                    "roof tiers"
                },
                built.materials.len(),
                device.instanced_material_bytes() >> 20,
                started.elapsed().as_secs_f64() * 1e3
            ),
            Err(reason) => {
                println!(
                    "{}: the device refused the props ({reason}); none drawn",
                    self.label()
                );
                if self.tiers > 0 {
                    println!("roof tiers: solid but undrawn: the device refused them");
                }
                if let Ok(mut state) = self.state.lock() {
                    *state = State::Failed;
                }
            }
        }
    }

    /// **Where Enhanced's debris meshes start in the device's set** (item
    /// 13), when the set the device holds (`key`) is these props': after
    /// the props' own meshes, as [`Self::adopt`] appends them.
    #[must_use]
    pub fn debris_base(&self, key: Option<u64>) -> Option<u32> {
        let built = self.drawn()?;
        if key != Some(built.key) {
            return None;
        }
        #[allow(clippy::cast_possible_truncation)]
        Some(built.meshes.len() as u32)
    }

    /// **Draw one view's props**: the world's `frame` (its camera about
    /// the view's eye, light and fog), the view's eye and the camera's own
    /// (which picks every level, so both eyes draw the same), and the
    /// simulation's tick. Nothing until the props are made; nothing on a
    /// device that does not hold them.
    pub fn draw(
        &self,
        device: &mut dyn Device,
        frame: &ResidentWorldFrame<'_>,
        view_eye: [f64; 3],
        camera_eye: [f64; 3],
        tick: i32,
    ) {
        self.draw_with(device, frame, view_eye, camera_eye, tick, false);
    }

    /// **The foliage's window on the ground** (ADR 0209 sections 1 and
    /// 10), handed to `device` once a frame before the ground is drawn:
    /// whether the ground takes the layer, the field's table the first
    /// time, and then what the cover's wear changed.
    pub fn foliage_ground(&self, device: &mut dyn Device) {
        // The foliage's ground layer (ADR 0209 section 1), on a grassland.
        let mut shade = mercs_render::device::PlantShade {
            foliage_ground: self.biome == Some(Biome::Grassland)
                && self.drawing().is_some()
                && foliage::ground_layer(),
            blocks: Vec::new(),
        };
        // Its field's table, the first time.
        if shade.foliage_ground && !self.foliage_field.replace(true) {
            shade.blocks = foliage::field_blocks();
        }
        // What the cover has been through (ADR 0209 sections 10 to 12): the
        // window's blocks an event or the eye's walk changed, bare and
        // charred beside the field.
        if shade.foliage_ground && self.foliage_field.get() {
            shade.blocks.extend(self.foliage_wear.borrow_mut().ground());
        }
        device.set_plant_shade(&shade);
    }

    /// **[`Self::draw`] into a shadow cascade** (N19): `frame.far` is the
    /// cascade's sphere, which cuts the copies off and does not fade them.
    /// A copy fades only as the view fades it, at its layer's own reach;
    /// fading it at the sphere dithered a prop's shadow out near the first
    /// cascade's edge and back in as the player came on (the owner,
    /// 2026-10-28). The next cascade's far casters take what the sphere
    /// cuts. The copies are placed about `eye` and chosen, by their
    /// distance and level, about `from`: the eye for a cascade, a blast's
    /// centre for its cube (`frame.far` then its reach).
    pub fn draw_casters(
        &self,
        device: &mut dyn Device,
        frame: &ResidentWorldFrame<'_>,
        eye: [f64; 3],
        from: [f64; 3],
        tick: i32,
    ) {
        self.draw_with(device, frame, eye, from, tick, true);
    }

    fn draw_with(
        &self,
        device: &mut dyn Device,
        frame: &ResidentWorldFrame<'_>,
        view_eye: [f64; 3],
        camera_eye: [f64; 3],
        tick: i32,
        casting: bool,
    ) {
        // The software rasteriser, and a device the props are not on yet,
        // hold none: nothing is drawn.
        let Some((built, whole)) = self.drawing() else {
            return;
        };
        if !device.holds_instances() {
            return;
        }
        // The whole dressing taking the tiers' place is fitted afresh.
        if self.fitted.replace(Some(built.key)) != Some(built.key) {
            for fit in &self.fit {
                fit.set(Fit::NEW);
            }
        }
        let now = self.presented.get().unwrap_or(f64::from(tick));
        let seconds = now / STEPS_PER_SECOND;
        // The blasts' push, placed about this view's eye as its copies are.
        let blasts = blast_push::Law::flight().map_or_else(Default::default, |law| {
            blast_push::wind_blasts(&self.blasts.borrow(), view_eye, now, law)
        });
        let breakage = self.breakage.borrow();
        let broken = (&*breakage, now);
        let far = if frame.far.is_finite() {
            f64::from(frame.far)
        } else {
            f64::INFINITY
        };
        let fog = frame
            .fog
            .filter(|fog| fog.distance > 0.0)
            .map_or(f64::INFINITY, |fog| f64::from(fog.distance));
        let limit = far.min(fog);
        let planes = frustum(frame.view_projection);
        // Budget from the centre-eye distance set, without either eye's
        // frustum. A shared presentation instant chooses/eases it once, so
        // a second eye cannot change levels or density partway through a frame.
        let stamp = (
            camera_eye.map(f64::to_bits),
            seconds.to_bits(),
            limit.to_bits(),
        );
        crate::lit_split::mark(if casting {
            "props casting: setup"
        } else {
            "props: setup"
        });
        let kept = &self.fit[usize::from(casting)];
        let mut fit = kept.get();
        if fit.stamp != Some(stamp) {
            if refit_due(&fit, camera_eye, seconds, limit, self.budget) {
                fit.scale = (fit.scale * 1.05).min(1.0);
                let no_cull = [[0.0; 4]; 4];
                crate::lit_split::tally(
                    if casting {
                        "n: props casting refits"
                    } else {
                        "n: props refits"
                    },
                    1.0,
                );
                for _ in 0..64 {
                    crate::lit_split::tally(
                        if casting {
                            "n: props casting refit selections"
                        } else {
                            "n: props refit selections"
                        },
                        1.0,
                    );
                    let chosen = select_with(
                        &built,
                        &no_cull,
                        camera_eye,
                        camera_eye,
                        (limit, casting),
                        fit.scale,
                        broken,
                    );
                    fit.triangles = chosen.triangles;
                    if chosen.triangles <= self.budget {
                        break;
                    }
                    fit.scale *= 0.85;
                }
                (fit.at, fit.seconds, fit.limit) = (camera_eye, seconds, limit);
            }
            fit.stamp = Some(stamp);
            kept.set(fit);
        }
        crate::lit_split::mark(if casting {
            "props casting: fit"
        } else {
            "props: fit"
        });
        let mut chosen = select_with(
            &built,
            &planes,
            view_eye,
            camera_eye,
            (limit, casting),
            fit.scale,
            broken,
        );
        crate::lit_split::mark(if casting {
            "props casting: select"
        } else {
            "props: select"
        });
        if chosen.triangles > self.budget {
            // A zero/tiny budget still has a strict ceiling.
            chosen = Chosen {
                layers: vec![BTreeMap::new(); LAYERS],
                triangles: 0,
                copies: 0,
                by_layer: [[0; LAYERS]; 2],
                detail: Detail::default(),
            };
        }
        self.last.set((chosen.triangles, chosen.copies));
        self.last_layers.set(chosen.by_layer);
        self.last_detail.set(Detail {
            scale: fit.scale,
            limit,
            ..chosen.detail
        });
        let [views, triangles, copies, most] = self.tally.get();
        self.tally.set([
            views + 1,
            triangles + chosen.triangles,
            copies + chosen.copies,
            most.max(chosen.triangles),
        ]);
        if !whole {
            if !self.tiers_drawn_once.replace(true) {
                println!(
                    "roof tiers: the first frame draws {} of {} tiers, {} triangles ({})",
                    chosen.copies,
                    built.copies.len(),
                    chosen.triangles,
                    if self.alone {
                        "alone for the flight"
                    } else {
                        "alone until the dressing is made"
                    }
                );
            }
        } else if !self.drawn_once.replace(true) {
            println!(
                "dressing: the first frame draws {} of {} props, {} triangles, the reaches at {:.0}% (a budget of {} triangles a view)",
                chosen.copies,
                built.copies.len(),
                chosen.triangles,
                fit.scale * 100.0,
                self.budget
            );
        }
        // The tumbleweeds (item 11), rolled on to this frame, with the rocks.
        if let Some(weeds) = &built.tumbleweeds {
            chosen.triangles += weeds.draw(
                seconds,
                self.wind,
                (view_eye, camera_eye),
                &planes,
                &built.props,
                &mut chosen.layers[layer_index(Layer::Rock)],
            );
        }
        // The gusts (item 11): grass and shrubs swing by the gust at their
        // place, from the copy's world position (its row about the eye and
        // the eye) and the presentation's time.
        if *GUSTS && self.wind != [0.0; 2] {
            for layer in [layer_index(Layer::Grass), layer_index(Layer::Shrub)] {
                for copies in chosen.layers[layer].values_mut() {
                    for copy in copies {
                        let x = f64::from(copy.rows[0][3]) + view_eye[0];
                        let z = f64::from(copy.rows[2][3]) + view_eye[2];
                        copy.sway[0] *= gust(x, z, self.wind, seconds);
                    }
                }
            }
        }
        crate::lit_split::mark(if casting {
            "props casting: gusts"
        } else {
            "props: gusts"
        });
        for (layer, batches) in chosen.layers.iter().enumerate() {
            let calls: Vec<InstanceBatch<'_>> = batches
                .iter()
                .filter(|(_, copies)| !copies.is_empty())
                .map(|(mesh, copies)| InstanceBatch {
                    mesh: *mesh,
                    instances: copies,
                })
                .collect();
            if calls.is_empty() {
                continue;
            }
            #[allow(clippy::cast_possible_truncation)]
            let wind = Wind {
                direction: if SWAY[layer].0 > 0.0 {
                    self.wind
                } else {
                    [0.0; 2]
                },
                seconds: seconds as f32,
                frequency: SWAY[layer].1,
                blasts,
            };
            device.draw_instances(frame, wind, &calls);
        }
        // **The foliage** (ADR 0209): the cells in view, drawn by the
        // device from what it holds. Its plants cast no shadow into the
        // map.
        if !casting
            && mercs_dressing::foliage::chosen()
            && let Some(carpet) = &built.carpet
        {
            let grass = layer_index(Layer::Grass);
            #[allow(clippy::cast_possible_truncation)]
            let wind = Wind {
                direction: self.wind,
                seconds: seconds as f32,
                frequency: SWAY[grass].1,
                blasts,
            };
            let floor = self
                .ground
                .map_or(ground_blend::NO_FLOOR.map(|c| f32::from(c) / 255.0), |g| {
                    g.colour
                });
            // A plant's root is drawn in the ground's colour under it:
            // the layer's, or the floor's where the layer is not drawn.
            let ground = if foliage::ground_layer() {
                mercs_dressing::foliage::ground_look().under_plants(floor)
            } else {
                floor
            };
            foliage::draw(
                carpet,
                &built.props,
                &built.meshes,
                &mut self.foliage_cells.borrow_mut(),
                &mut self.foliage_wear.borrow_mut(),
                built.key,
                device,
                frame,
                wind,
                &foliage::View {
                    planes: &planes,
                    view_eye,
                    camera_eye,
                    limit,
                    ground,
                    seconds,
                },
            );
        }
        crate::lit_split::mark(if casting {
            "props casting: instances"
        } else {
            "props: instances"
        });
    }
}

/// A frame's choice: per layer, per mesh, its copies about the view's eye;
/// and the copies and triangles by layer.
struct Chosen {
    layers: Vec<BTreeMap<u32, Vec<ResidentInstance>>>,
    triangles: u64,
    copies: u64,
    by_layer: [[u64; LAYERS]; 2],
    detail: Detail,
}

/// **The last view's dressing by layer and level** (L12b, for the owner's
/// Q13 of stage 9: the trees and the dressing drawn as far as the world,
/// "as long as they're not hurting performance"): what the census prints
/// beside its one line. Counts only; read after the view, as [`Dressing::last`].
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Detail {
    /// Per layer ([`LAYERS`]), the instanced batches handed the device (one
    /// a mesh drawn).
    pub draws: [u64; LAYERS],
    /// Per layer, per level (0, 1, 2, then a tree's card): what was drawn
    /// at it.
    pub levels: [[LevelTally; 4]; LAYERS],
    /// The share of every reach the frame's budget left (1 is all of it).
    pub scale: f64,
    /// The distance limit the reaches were held to (archive units; the
    /// world pass's far and the fog's, infinite under the world's reach).
    pub limit: f64,
}

/// One layer's copies at one level in a view.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct LevelTally {
    /// Copies drawn at the level (a copy in a dithered hand-over counts at
    /// both its levels).
    pub copies: u64,
    pub triangles: u64,
    /// The nearest and farthest such copy from the camera's eye, metres.
    pub nearest: f64,
    pub farthest: f64,
}

/// The four side planes of a view-projection about the eye, each `[a, b,
/// c, d]` with `a x + b y + c z + d >= 0` inside.
pub(crate) fn frustum(m: Mat4) -> [[f64; 4]; 4] {
    let r = |i: usize| -> [f64; 4] { std::array::from_fn(|k| f64::from(m.0[i * 4 + k])) };
    let (x, y, w) = (r(0), r(1), r(3));
    let add =
        |a: [f64; 4], b: [f64; 4], s: f64| -> [f64; 4] { std::array::from_fn(|k| a[k] + s * b[k]) };
    [
        add(w, x, 1.0),
        add(w, x, -1.0),
        add(w, y, 1.0),
        add(w, y, -1.0),
    ]
}

/// Whether a box about the eye lies wholly outside one of the planes.
pub(crate) fn outside(planes: &[[f64; 4]; 4], low: [f64; 3], high: [f64; 3]) -> bool {
    planes.iter().any(|p| {
        let far = [
            if p[0] >= 0.0 { high[0] } else { low[0] },
            if p[1] >= 0.0 { high[1] } else { low[1] },
            if p[2] >= 0.0 { high[2] } else { low[2] },
        ];
        p[0] * far[0] + p[1] * far[1] + p[2] * far[2] + p[3] < 0.0
    })
}

/// The share of a threshold a copy's own threshold moves by, from its
/// phase: up to ten percent either way, so neighbours change apart.
fn jitter(phase: f32) -> f64 {
    0.9 + f64::from(phase) / std::f64::consts::TAU * 0.2
}

/// **The geomorph's levels** (N10, [`Transitions::Morph`]): the level a
/// copy draws, its coverage and how far it is morphed onto the next. Over
/// the last [`MORPH_BAND`] of each level's distance the morph runs from 0
/// to 1, and at the distance the next level takes over at 0, where the
/// fully morphed level and it draw the same surface: one level a copy, no
/// overlap. A tree's card, which no mesh morphs onto, meets its last mesh
/// level by D3b's complementary coverage across the same 30%.
fn morph_levels(distance: f64, thresholds: [f64; 3], phase: f32) -> [Option<(usize, f32, f32)>; 2] {
    let jitter = jitter(phase);
    for (level, threshold) in thresholds.into_iter().enumerate() {
        let threshold = threshold * jitter;
        if !threshold.is_finite() {
            return [Some((level, 1.0, 0.0)), None];
        }
        if level + 1 == IMPOSTOR_LEVEL {
            let width = threshold * MORPH_BAND * 0.5;
            if distance <= threshold - width {
                return [Some((level, 1.0, 0.0)), None];
            }
            if distance < threshold + width {
                let t = ((distance - threshold + width) / (2.0 * width)) as f32;
                return [Some((level, 1.0 - t, 0.0)), Some((level + 1, -t, 0.0))];
            }
            continue;
        }
        if distance < threshold {
            let start = threshold * (1.0 - MORPH_BAND);
            let m = ((distance - start) / (threshold - start)).clamp(0.0, 1.0) as f32;
            return [Some((level, 1.0, m)), None];
        }
    }
    [Some((IMPOSTOR_LEVEL, 1.0, 0.0)), None]
}

/// Positive coverage keeps the lower hash interval; negative coverage keeps
/// the complementary upper interval. Endpoints draw one level only.
fn levels(
    distance: f64,
    thresholds: [f64; 3],
    phase: f32,
    enabled: bool,
) -> [Option<(usize, f32)>; 2] {
    let jitter = if enabled { jitter(phase) } else { 1.0 };
    for (level, threshold) in thresholds.into_iter().enumerate() {
        let threshold = threshold * jitter;
        if !threshold.is_finite() {
            return [Some((level, 1.0)), None];
        }
        let width = if enabled { threshold * 0.15 } else { 0.0 };
        if distance <= threshold - width {
            return [Some((level, 1.0)), None];
        }
        if distance < threshold + width {
            let t = ((distance - threshold + width) / (2.0 * width)) as f32;
            return [Some((level, 1.0 - t)), Some((level + 1, -t))];
        }
    }
    [Some((IMPOSTOR_LEVEL, 1.0)), None]
}

/// The copies to draw at `scale` of every reach, and at which level.
#[cfg(test)]
fn select(
    built: &Built,
    planes: &[[f64; 4]; 4],
    view_eye: [f64; 3],
    camera_eye: [f64; 3],
    limit: f64,
    scale: f64,
) -> Chosen {
    select_with(
        built,
        planes,
        view_eye,
        camera_eye,
        (limit, false),
        scale,
        (&breakage::Breakage::default(), 0.0),
    )
}

/// **A copy's unit axes in the world**: where its model's `+x`, `+y` and
/// `+z` point, turned by its yaw about its up. A street prop's front is its
/// `+x` ([`urban`]).
fn axes(copy: &Standing) -> [[f64; 3]; 3] {
    let s = f64::from(copy.turn[2]);
    let (c, sn) = (f64::from(copy.turn[0]) / s, f64::from(copy.turn[1]) / s);
    let up = copy.up;
    let mut right = [c, -(up[0] * c - up[2] * sn) / up[1], -sn];
    let length = right.iter().map(|v| v * v).sum::<f64>().sqrt();
    for v in &mut right {
        *v /= length;
    }
    let forward = [
        right[1] * up[2] - right[2] * up[1],
        right[2] * up[0] - right[0] * up[2],
        right[0] * up[1] - right[1] * up[0],
    ];
    [right, up, forward]
}

/// One draw of a copy: its transform's rows and the band of its mesh's
/// heights kept (item 10).
type KeptDraw = ([[f64; 4]; 3], [f32; 2]);

/// [`select`], with the props broken so far and the presentation's tick
/// (item 10): a broken tree leans as far as it has fallen and is drawn as
/// a mesh, never its card; a broken shrub or tuft is pressed flat; neither
/// sways. A burning tree chars and thins away as it is consumed
/// ([`breakage::burn_at`]), and is not drawn once gone.
fn select_with(
    built: &Built,
    planes: &[[f64; 4]; 4],
    view_eye: [f64; 3],
    camera_eye: [f64; 3],
    (limit, casting): (f64, bool),
    scale: f64,
    (breakage, now): (&breakage::Breakage, f64),
) -> Chosen {
    let tree = layer_index(Layer::Tree);
    let mut layers: Vec<BTreeMap<u32, Vec<ResidentInstance>>> = vec![BTreeMap::new(); LAYERS];
    let (mut triangles, mut copies) = (0u64, 0u64);
    let mut by_layer = [[0u64; LAYERS]; 2];
    let mut detail = Detail::default();
    let half = CELL * 0.5;
    let mode = built.transitions;
    let enabled = mode != Transitions::Off;
    let low_layers = [layer_index(Layer::Grass), layer_index(Layer::Shrub)];
    let cull = urban::roof_cull();
    let (mut roof_seen, mut roof_hidden) = (0u64, 0u64);
    for cell in &built.cells {
        // Under the morph, grass and shrubs shrink away at their reach
        // rather than thin out in blocks.
        let shrink = mode == Transitions::Morph && low_layers.contains(&cell.layer);
        let reaches = REACHES[cell.layer];
        // A roof tier's cell reaches as far as the world: the frame's limit,
        // held to 10 km where nothing (no fog, no far distance) limits it.
        let layer_reach = if cell.whole {
            limit.min(1_000_000.0)
        } else {
            reaches.reach * 100.0 * scale
        };
        let reach = layer_reach.min(limit);
        // A shadow cascade's casters fade at the layer's own reach, as the
        // view's copies do; the cascade's sphere only cuts them.
        let fading = if casting { layer_reach } else { reach };
        let dx = (cell.centre[0] - camera_eye[0]).abs() - half;
        let dz = (cell.centre[1] - camera_eye[2]).abs() - half;
        if dx.max(0.0).hypot(dz.max(0.0)) > reach {
            continue;
        }
        let low = [
            cell.centre[0] - half - cell.padding - view_eye[0],
            cell.low - view_eye[1],
            cell.centre[1] - half - cell.padding - view_eye[2],
        ];
        let high = [
            cell.centre[0] + half + cell.padding - view_eye[0],
            cell.high - view_eye[1],
            cell.centre[1] + half + cell.padding - view_eye[2],
        ];
        if outside(planes, low, high) {
            continue;
        }
        for index in cell.copies.clone() {
            let copy = &built.copies[index as usize];
            let d = {
                let v = [
                    copy.at[0] - camera_eye[0],
                    copy.at[1] - camera_eye[1],
                    copy.at[2] - camera_eye[2],
                ];
                (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt()
            };
            if d > reach {
                continue;
            }
            if cell.layer == layer_index(Layer::Rock) && breakage.broken.contains_key(&index) {
                continue;
            }
            // A roof copy its own building hides from the eye (the view
            // only: a hidden copy may still throw a shadow that shows).
            if cell.layer == URBAN && !casting && cull.0 {
                if let Some(occluder) = built
                    .occluded
                    .get(&(copy.at[0].to_bits(), copy.at[2].to_bits()))
                {
                    roof_seen += 1;
                    // Its top, at its nearest to the eye.
                    let top = copy.at[1]
                        + built.props[copy.prop as usize].height * f64::from(copy.turn[2]);
                    let (dx, dz) = (camera_eye[0] - copy.at[0], camera_eye[2] - copy.at[2]);
                    let plan = dx.hypot(dz).max(1.0);
                    let pull = copy.reach.min(plan);
                    let near = [
                        copy.at[0] + dx / plan * pull,
                        top,
                        copy.at[2] + dz / plan * pull,
                    ];
                    if mercs_dressing::roofs::hidden(camera_eye, occluder, near) {
                        roof_hidden += 1;
                        continue;
                    }
                }
            }
            // A broken street prop: gone in chunks, toppled, or its wreck.
            // A kicked car is whole: drawn as itself, slid ([`urban::kicked`]).
            let street = (cell.layer == URBAN)
                .then(|| breakage.broken.get(&index))
                .flatten()
                .filter(|broke| broke.cause != breakage::Cause::Kick)
                .and_then(|broke| {
                    let style = built.street.props.get(&copy.prop)?.style;
                    Some((style, broke.cause.burnt()))
                });
            if matches!(street, Some((urban::Style::Shatter, _))) {
                continue;
            }
            if cell.layer == layer_index(Layer::Shrub)
                && breakage
                    .broken
                    .get(&index)
                    .is_some_and(|b| b.cause == breakage::Cause::Splinter)
            {
                continue;
            }
            let pace = if cell.layer == layer_index(Layer::Shrub) {
                breakage::SHRUB_BURN_PACE
            } else {
                1.0
            };
            let burn = breakage.burning.get(&index).map(|&caught| {
                breakage::burn_at((now - f64::from(caught)) / STEPS_PER_SECOND * pace)
            });
            if burn.is_some_and(|b| b.left <= 0.0) {
                continue;
            }
            let own = f64::from(copy.turn[2]);
            let at = d / (100.0 * scale * own.max(0.25));
            let prop = match street {
                Some((urban::Style::Wreck(wreck), _)) => &built.props[wreck as usize],
                _ => &built.props[copy.prop as usize],
            };
            let s = f64::from(copy.turn[2]);
            let [right, up, forward] = axes(copy);
            let fade = if enabled {
                ((fading - d) / (fading * 0.15).max(1.0)).clamp(0.0, 1.0) as f32
            } else {
                1.0
            };
            let s = if shrink && fade < 1.0 {
                s * f64::from(fade)
            } else {
                s
            };
            let mut columns = [right, up, forward].map(|v| v.map(|v| v * s));
            let broke = breakage.broken.get(&index);
            let whole = |columns: [[f64; 3]; 3]| -> [[f64; 4]; 3] {
                std::array::from_fn(|axis| {
                    [
                        columns[0][axis],
                        columns[1][axis],
                        columns[2][axis],
                        copy.at[axis],
                    ]
                })
            };
            // What the copy draws: itself, or a splintered tree's stump and
            // top from its one mesh, each with the band of the mesh's heights
            // it keeps; and the splinters at the break.
            let mut draws: [Option<KeptDraw>; 2] = [None, None];
            let mut jagged = Vec::new();
            match broke {
                // A planter tree: its planter stands, the tree above the cut
                // falls from it as a splintered tree's top does.
                Some(broke)
                    if cell.layer == URBAN
                        && broke.cut > 0.0
                        && matches!(street, Some((urban::Style::Topple, _))) =>
                {
                    let since = ((now - f64::from(broke.tick)) / STEPS_PER_SECOND).max(0.0);
                    let cut = broke.cut / own;
                    let fall = breakage::fall_seconds((prop.height * own - broke.cut) / 100.0);
                    let lean = breakage::lean(since, fall * broke.pace);
                    let top = splinters::top_rows(columns, copy.at, cut, broke.away, lean);
                    #[allow(clippy::cast_possible_truncation)]
                    let at = cut as f32;
                    draws = [
                        Some((whole(columns), [mercs_render::device::KEEP_ALL[0], at])),
                        Some((top, [at, mercs_render::device::KEEP_ALL[1]])),
                    ];
                }
                // A kicked car, sliding or at rest; crushed or burnt there.
                Some(broke) if cell.layer == URBAN && broke.cause.kicked() => {
                    let since = if broke.cause == breakage::Cause::Kick {
                        ((now - f64::from(broke.tick)) / STEPS_PER_SECOND).max(0.0)
                    } else {
                        f64::INFINITY
                    };
                    let (turned, slid) =
                        urban::kicked(columns, broke.away, index, since, broke.pace);
                    let mut rows = whole(turned);
                    for (row, by) in rows.iter_mut().zip(slid) {
                        row[3] += by;
                    }
                    draws[0] = Some((rows, mercs_render::device::KEEP_ALL));
                }
                Some(broke) if cell.layer == URBAN => {
                    if matches!(street, Some((urban::Style::Topple, _))) {
                        let since = ((now - f64::from(broke.tick)) / STEPS_PER_SECOND).max(0.0);
                        let fall = breakage::fall_seconds(prop.height * own / 100.0) * broke.pace;
                        columns = breakage::toppled(
                            columns,
                            broke.away,
                            breakage::lean_to(since, fall, urban::FLAT),
                        );
                    }
                    draws[0] = Some((whole(columns), mercs_render::device::KEEP_ALL));
                }
                Some(broke) if cell.layer == tree && broke.cut > 0.0 => {
                    let since = ((now - f64::from(broke.tick)) / STEPS_PER_SECOND).max(0.0);
                    let cut = broke.cut / own;
                    let fall = breakage::fall_seconds((prop.height * own - broke.cut) / 100.0);
                    let lean = breakage::lean(since, fall * broke.pace);
                    let stump = whole(columns);
                    let top = splinters::top_rows(columns, copy.at, cut, broke.away, lean);
                    #[allow(clippy::cast_possible_truncation)]
                    let at = cut as f32;
                    draws = [
                        Some((stump, [mercs_render::device::KEEP_ALL[0], at])),
                        Some((top, [at, mercs_render::device::KEEP_ALL[1]])),
                    ];
                    jagged = splinters::spikes(&stump, &top, cut, prop.height, index);
                }
                Some(broke) => {
                    let since = ((now - f64::from(broke.tick)) / STEPS_PER_SECOND).max(0.0);
                    if cell.layer == tree {
                        let fall = breakage::fall_seconds(prop.height * own / 100.0) * broke.pace;
                        columns =
                            breakage::toppled(columns, broke.away, breakage::lean(since, fall));
                    } else {
                        columns[1] = columns[1].map(|v| v * breakage::pressed(since));
                    }
                    draws[0] = Some((whole(columns), mercs_render::device::KEEP_ALL));
                }
                // A city tree's planter: the package's tree below its rim.
                None if cell.layer == URBAN
                    && built
                        .street
                        .props
                        .get(&copy.prop)
                        .is_some_and(|s| s.style == urban::Style::Planter) =>
                {
                    #[allow(clippy::cast_possible_truncation)]
                    let rim = urban::PLANTER_CUT as f32;
                    draws[0] = Some((whole(columns), [mercs_render::device::KEEP_ALL[0], rim]));
                }
                None => draws[0] = Some((whole(columns), mercs_render::device::KEEP_ALL)),
            }
            let toward = [camera_eye[0] - copy.at[0], camera_eye[2] - copy.at[2]];
            let length = toward[0].hypot(toward[1]).max(1e-9);
            let lod_right = [(toward[1] / length) as f32, (-toward[0] / length) as f32];
            let selected = match mode {
                Transitions::Morph => morph_levels(at, reaches.levels, copy.phase),
                Transitions::Off | Transitions::Dither => {
                    levels(at, reaches.levels, copy.phase, enabled)
                        .map(|chosen| chosen.map(|(level, coverage)| (level, coverage, 0.0)))
                }
            };
            // A fallen tree is never its card, which faces the eye upright.
            let selected = match broke {
                Some(_) if cell.layer == tree => {
                    let level = selected[0].map_or(2, |(level, _, _)| level.min(2));
                    [Some((level, 1.0, 0.0)), None]
                }
                _ => selected,
            };
            let terminal_fade = if selected[1].is_none() && !shrink {
                fade
            } else {
                1.0
            };
            for (level, coverage, morph) in selected.into_iter().flatten() {
                if prop.levels[level].is_empty() {
                    continue;
                }
                #[allow(clippy::cast_possible_truncation)]
                let (tint, left) = burn.map_or((copy.tint, 1.0), |b| {
                    (copy.tint * b.colour as f32, b.left as f32)
                });
                let charred = if matches!(street, Some((urban::Style::Wreck(_), true))) {
                    urban::BURNT
                } else {
                    1.0
                };
                let [r, g, b] = copy.paint.map(|p| p * tint * charred);
                // A tree's paint is its leaves' (the city trees' colours):
                // its bark, and every mesh not cut out, as grown.
                let bare = [tint * charred; 3];
                let leaves_only = cell.layer == tree && copy.paint != [1.0; 3];
                for (rows, keep) in draws.iter().flatten() {
                    let instance = ResidentInstance {
                        rows: about_eye(*rows, view_eye),
                        colour: [r, g, b, coverage * terminal_fade * left],
                        sway: [
                            if broke.is_some() {
                                0.0
                            } else {
                                SWAY[cell.layer].0
                            },
                            copy.phase,
                        ],
                        lod_right,
                        morph,
                        keep: *keep,
                        glow: 0.0,
                    };
                    for &mesh in &prop.levels[level] {
                        let mut placed = instance;
                        if leaves_only
                            && !built
                                .meshes
                                .get(mesh as usize)
                                .and_then(|m| built.materials.get(m.material as usize))
                                .is_some_and(|m| m.cutout)
                        {
                            placed.colour = [bare[0], bare[1], bare[2], placed.colour[3]];
                        }
                        layers[cell.layer].entry(mesh).or_default().push(placed);
                    }
                    triangles += prop.triangles[level];
                    by_layer[1][cell.layer] += prop.triangles[level];
                }
                let tally = &mut detail.levels[cell.layer][level];
                let metres = d / 100.0;
                if tally.copies == 0 {
                    tally.nearest = metres;
                }
                tally.nearest = tally.nearest.min(metres);
                tally.farthest = tally.farthest.max(metres);
                tally.copies += 1;
                tally.triangles += prop.triangles[level];
            }
            // The jagged splinters at a stump's break, pale as split wood.
            #[allow(clippy::cast_possible_truncation)]
            let (tint, left) = burn.map_or((copy.tint, 1.0), |b| {
                (copy.tint * b.colour as f32, b.left as f32)
            });
            for rows in &jagged {
                let pale = tint * splinters::SPLIT_WOOD;
                layers[tree]
                    .entry(built.chip)
                    .or_default()
                    .push(ResidentInstance {
                        rows: about_eye(*rows, view_eye),
                        colour: [pale, pale, pale, left],
                        sway: [0.0, copy.phase],
                        lod_right: [1.0, 0.0],
                        morph: 0.0,
                        keep: mercs_render::device::KEEP_ALL,
                        glow: 0.0,
                    });
                triangles += 6;
                by_layer[1][tree] += 6;
            }
            copies += 1;
            by_layer[0][cell.layer] += 1;
        }
    }
    // **The splintered trees' bursts** (item 10): each piece within the
    // trees' reach, a splinter as the chip mesh, a branch as its tree's
    // level 1, drawn with the trees.
    let reach = (REACHES[tree].reach * 100.0 * scale).min(limit);
    for burst in &breakage.bursts {
        let seconds = (now - f64::from(burst.tick)) / STEPS_PER_SECOND;
        let v = [
            burst.foot[0] - camera_eye[0],
            burst.foot[1] - camera_eye[1],
            burst.foot[2] - camera_eye[2],
        ];
        if burst.culled
            || seconds < 0.0
            || burst.over(seconds)
            || (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt() > reach
        {
            continue;
        }
        let copy = &built.copies[burst.tree as usize];
        let prop = &built.props[copy.prop as usize];
        let (count, _) = burst.pieces();
        for n in 0..count {
            let Some(placed) = burst.piece(n, seconds, f64::from(copy.turn[2]), prop.height) else {
                continue;
            };
            let (meshes, level_triangles, tint): (&[u32], u64, f32) = match placed.piece {
                splinters::Piece::Chip => (
                    std::slice::from_ref(&built.chip),
                    6,
                    copy.tint * splinters::SPLIT_WOOD,
                ),
                splinters::Piece::Branch => (&prop.levels[1], prop.triangles[1], copy.tint),
            };
            let instance = ResidentInstance {
                rows: about_eye(placed.rows, view_eye),
                colour: [tint, tint, tint, 1.0],
                sway: [0.0, copy.phase],
                lod_right: [1.0, 0.0],
                morph: 0.0,
                keep: mercs_render::device::KEEP_ALL,
                glow: 0.0,
            };
            for &mesh in meshes {
                layers[tree].entry(mesh).or_default().push(instance);
            }
            triangles += level_triangles;
            by_layer[1][tree] += level_triangles;
        }
    }
    // **The shattered rocks' chunks** (item 10), the library's own rocks,
    // a street prop's in its colours, a laser's glowing only under the
    // lever (`rubble::shatter_glows`); and the machine gun's sparks off
    // rocks.
    let rock = layer_index(Layer::Rock);
    let rock_reach = (REACHES[rock].reach * 100.0 * scale).min(limit);
    for shatter in &breakage.shatters {
        let seconds = (now - f64::from(shatter.tick)) / STEPS_PER_SECOND;
        let v = [
            shatter.foot[0] - camera_eye[0],
            shatter.foot[1] - camera_eye[1],
            shatter.foot[2] - camera_eye[2],
        ];
        if shatter.culled
            || seconds < 0.0
            || (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt() > rock_reach
        {
            continue;
        }
        let copy = &built.copies[shatter.rock as usize];
        #[allow(clippy::cast_possible_truncation)]
        let glow = shatter.glow(seconds) as f32;
        // A street prop's chunks are the biome's rock in the prop's colours.
        let (prop, [r, g, b]) = match built.street.chunk {
            Some((chunk, _, _)) if built.props[copy.prop as usize].layer == URBAN => (
                &built.props[chunk as usize],
                built.street.chunk_tint(copy.prop).map(|c| c * copy.tint),
            ),
            _ => (&built.props[copy.prop as usize], [copy.tint; 3]),
        };
        for n in 0..shatter.chunks() {
            let placed = shatter.chunk(n, seconds);
            let level = if prop.levels[1].is_empty() { 0 } else { 1 };
            let instance = ResidentInstance {
                rows: about_eye(placed.rows, view_eye),
                colour: [r, g, b, 1.0],
                sway: [0.0, copy.phase],
                lod_right: [1.0, 0.0],
                morph: 0.0,
                keep: mercs_render::device::KEEP_ALL,
                glow,
            };
            for &mesh in &prop.levels[level] {
                layers[rock].entry(mesh).or_default().push(instance);
            }
            triangles += prop.triangles[level];
            by_layer[1][rock] += prop.triangles[level];
        }
    }
    for spark in &breakage.sparks {
        let seconds = (now - f64::from(spark.tick)) / STEPS_PER_SECOND;
        for n in 0..rubble::SPARKS {
            let Some((rows, glow)) = spark.spark(n, seconds) else {
                continue;
            };
            #[allow(clippy::cast_possible_truncation)]
            layers[rock]
                .entry(built.chip)
                .or_default()
                .push(ResidentInstance {
                    rows: about_eye(rows, view_eye),
                    colour: [0.0, 0.0, 0.0, 1.0],
                    sway: [0.0, 0.0],
                    lod_right: [1.0, 0.0],
                    morph: 0.0,
                    keep: mercs_render::device::KEEP_ALL,
                    glow: glow as f32,
                });
            triangles += 6;
        }
    }
    for (layer, batches) in layers.iter().enumerate() {
        detail.draws[layer] = batches.values().filter(|c| !c.is_empty()).count() as u64;
    }
    // `MERCS_ROOF_CULL=census`: the roof copies in reach and view, and those
    // their buildings hid, every 60th view.
    if cull.1 && !casting {
        static VIEWS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        if VIEWS.fetch_add(1, std::sync::atomic::Ordering::Relaxed) % 60 == 0 {
            println!(
                "roof cull: {roof_hidden} of {roof_seen} roof copies in reach and view hidden by their buildings, the eye {:.1} m up",
                camera_eye[1] / 100.0
            );
        }
    }
    Chosen {
        layers,
        triangles,
        copies,
        by_layer,
        detail,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// **A gust travels downwind** (item 11): the swing at a place now is
    /// the swing a second later [`GUST`]'s speed downwind of it; it keeps
    /// within its bounds and averages about one over the ground; and a
    /// place across the wind, under a bowed front, differs (the control).
    #[test]
    fn a_gust_travels_downwind_and_averages_about_one() {
        let wind = [0.6_f32, 0.8];
        let (dx, dz) = (f64::from(wind[0]), f64::from(wind[1]));
        let step = GUST.1 * 100.0;
        let (mut sum, mut n, mut least, mut most) = (0.0_f64, 0.0, f32::MAX, f32::MIN);
        for i in 0..200 {
            for j in 0..200 {
                let (x, z) = (
                    f64::from(i) * 173.0 - 9_000.0,
                    f64::from(j) * 211.0 + 4_000.0,
                );
                let now = gust(x, z, wind, 3.0);
                let later = gust(x + dx * step, z + dz * step, wind, 4.0);
                assert!((now - later).abs() < 1e-3, "{now} then {later}");
                sum += f64::from(now);
                n += 1.0;
                least = least.min(now);
                most = most.max(now);
            }
        }
        assert!(least >= 0.5 - 1e-6 && most <= 2.2 + 1e-6, "{least}..{most}");
        assert!((0.95..1.1).contains(&(sum / n)), "mean {}", sum / n);
        let here = gust(2_000.0, 2_000.0, wind, 3.0);
        let across = gust(2_000.0 - dz * 2_000.0, 2_000.0 + dx * 2_000.0, wind, 3.0);
        assert!((here - across).abs() > 1e-3, "{here} and {across}");
    }

    /// Two tiers on one roof, as a layout gives them: a setback and a
    /// plinth, at layout 3's scale, each with a top of its own.
    fn two_tiers() -> mercs_app::roof_tiers::Layout {
        use mercs_terrain::roofs::{Roof, RoofMap, Tier, TierKind};
        let roof = |height: f64, half: f64| Roof {
            height,
            min: [-half, -half],
            max: [half, half],
            cells: (0..16).collect(),
        };
        let tier = |x: f64, kind: TierKind, top: usize| Tier {
            at: [x, 0.0],
            y: 6_000.0,
            facing: [0.0, 1.0],
            kind,
            variant: 0,
            roof: 0,
            top,
            scale: 2.0,
        };
        mercs_app::roof_tiers::Layout {
            map: RoofMap {
                origin: [-4_000.0, -4_000.0],
                columns: 0,
                rows: 0,
                top: Vec::new(),
                roof: Vec::new(),
                roofs: vec![
                    roof(6_000.0, 4_000.0),
                    roof(7_400.0, 1_600.0),
                    roof(6_420.0, 600.0),
                ],
            },
            tiers: vec![
                tier(-2_000.0, TierKind::SetbackSmall, 1),
                tier(2_500.0, TierKind::PlinthSmall, 2),
            ],
            pads: Vec::new(),
            bare: Vec::new(),
        }
    }

    /// **The roof tiers alone** (round twelve; ADR 0173): the shipped tier
    /// package and a copy a tier, in cells drawn as far as the world,
    /// nothing of the scatter, the splinter last, each a set of its own on
    /// the device. Drawn alone, nothing of it breaks, lights or burns
    /// (`built`), and a step's bodies leave its cells unread. The whole
    /// dressing taking its place is drawn, under its own key, and breaks.
    /// The control (with no tier package there is nothing to draw, and the
    /// error says so) is its own test, below.
    #[test]
    fn the_roof_tiers_alone_are_their_package_and_copies() {
        let mut env = crate::test_switches::Environment::hold();
        let remake = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/remake");
        env.set("MERCS_REMAKE", &remake);
        let layout = two_tiers();
        let built = build_tiers(&layout, 7).expect("the shipped tier package");
        assert_eq!(built.copies.len(), 2);
        assert_eq!(built.counts.get("roof tiers"), Some(&2));
        assert!(built.cells.iter().all(|c| c.whole && c.layer == URBAN));
        let kinds = urban::tier_kinds();
        assert!(built.props.iter().all(|p| kinds.contains(&p.name.as_str())));
        assert_eq!(built.chip as usize, built.meshes.len() - 1);
        assert!(
            built
                .meshes
                .iter()
                .all(|m| (m.material as usize) < built.materials.len())
        );
        let mut feet: Vec<[f64; 3]> = built.copies.iter().map(|c| c.at).collect();
        feet.sort_by(|a, b| a[0].total_cmp(&b[0]));
        assert_eq!(
            feet,
            vec![[-2_000.0, 6_000.0, 0.0], [2_500.0, 6_000.0, 0.0]]
        );
        assert_ne!(build_tiers(&layout, 7).unwrap().key, built.key);

        let alone = tiers_alone("bet1scn1", &layout, "a test").expect("drawn alone");
        assert!(alone.alone && !alone.breaks());
        assert_eq!(alone.tiers, 2);
        assert!(alone.built().is_none(), "nothing breaks, lights or burns");
        assert_eq!(alone.placed(), 0);
        let drawn = alone.tiers_drawn();
        assert_eq!(drawn.len(), 2);
        // A setback-16x12 at twice its size: drawn to 6 m over its roof,
        // twice; the plinth to 2.1 m, twice.
        let mut tops: Vec<f64> = drawn.iter().map(|t| t.1).collect();
        tops.sort_by(f64::total_cmp);
        assert_eq!(tops, vec![420.0, 1_200.0]);

        // The tiers standing in while the whole is made, then the whole.
        let state = Arc::new(Mutex::new(State::Tiers(Arc::new(
            build_tiers(&layout, 7).unwrap(),
        ))));
        let dressing = Dressing::of("bet1scn1", None, 1.0, state.clone(), 2, false);
        assert!(dressing.breaks());
        dressing.touch(&[], 0);
        assert!(
            dressing.squares.get().is_none(),
            "the tiers standing in leave the whole's cells unread"
        );
        let first = dressing.drawn().unwrap().key;
        let whole = build_tiers(&layout, 7).unwrap();
        let second = whole.key;
        *state.lock().unwrap() = State::Ready(Arc::new(whole));
        assert_ne!(dressing.drawn().unwrap().key, first);
        assert_eq!(dressing.drawn().unwrap().key, second);
        assert_eq!(
            dressing.debris_base(Some(second)),
            u32::try_from(dressing.drawn().unwrap().meshes.len()).ok()
        );
        assert_eq!(dressing.debris_base(Some(first)), None);
        dressing.touch(&[], 0);
        assert!(dressing.squares.get().is_some());
    }

    /// **The roof tiers' control: with no tier package there is nothing to
    /// draw**, and the error says so. Run in a child process of its own whose
    /// `MERCS_REMAKE` names an empty folder: set so in this process for the
    /// control's length, it left every test that reads the remade packages'
    /// root (the cockpits', the instruments') with no package now and then in
    /// a whole run (`Environment` serialises the writers, not the readers).
    #[test]
    fn with_no_tier_package_there_is_nothing_to_draw() {
        const CHILD: &str = "MERCS_TEST_TIERS_NONE_CHILD";
        const NAME: &str = "dressing::tests::with_no_tier_package_there_is_nothing_to_draw";
        if std::env::var_os(CHILD).is_none() {
            let empty =
                std::env::temp_dir().join(format!("tiers-drawn-none-{}", std::process::id()));
            std::fs::create_dir_all(&empty).unwrap();
            let output = std::process::Command::new(std::env::current_exe().unwrap())
                .args(["--exact", NAME, "--nocapture", "--test-threads=1"])
                .env(CHILD, "1")
                .env("MERCS_REMAKE", &empty)
                .output()
                .unwrap();
            let _ = std::fs::remove_dir(&empty);
            let text = String::from_utf8_lossy(&output.stdout);
            assert!(
                output.status.success() && text.contains("1 passed"),
                "the child run failed:\n{text}\n{}",
                String::from_utf8_lossy(&output.stderr)
            );
            return;
        }
        let layout = two_tiers();
        let error = build_tiers(&layout, 7).err().expect("no package, no tiers");
        assert!(error.starts_with("no tier package"), "{error}");
        assert!(tiers_alone("bet1scn1", &layout, "a test").is_none());
    }

    /// **A budget that binds is fitted every frame; one with room only as
    /// the camera moves, time passes or the far limit changes** (item 17).
    #[test]
    fn a_roomy_budget_is_fitted_again_only_when_due() {
        let budget = 2_000_000;
        let fitted = Fit {
            stamp: Some(([0; 3], 0, 0)),
            at: [0.0; 3],
            seconds: 10.0,
            limit: 50_000.0,
            triangles: 300_000,
            ..Fit::NEW
        };
        let due =
            |fit: &Fit, eye: [f64; 3], seconds, limit| refit_due(fit, eye, seconds, limit, budget);
        assert!(!due(&fitted, [100.0, 0.0, 0.0], 10.5, 50_000.0));
        assert!(due(&fitted, [2_600.0, 0.0, 0.0], 10.5, 50_000.0));
        assert!(due(&fitted, [0.0; 3], 11.1, 50_000.0));
        assert!(due(&fitted, [0.0; 3], 10.5, 45_000.0));
        assert!(!due(&fitted, [0.0; 3], 10.5, 49_000.0));
        // An endless limit kept endless is not a change.
        let endless = Fit {
            limit: f64::INFINITY,
            ..fitted
        };
        assert!(!due(&endless, [0.0; 3], 10.5, f64::INFINITY));
        assert!(due(&endless, [0.0; 3], 10.5, 50_000.0));
        // Never fitted, drawn in, or near the budget: every frame.
        assert!(due(&Fit::NEW, [0.0; 3], 10.5, 50_000.0));
        let drawn_in = Fit {
            scale: 0.85,
            ..fitted
        };
        assert!(due(&drawn_in, [0.0; 3], 10.5, 50_000.0));
        let near = Fit {
            triangles: 1_200_000,
            ..fitted
        };
        assert!(due(&near, [0.0; 3], 10.5, 50_000.0));
    }

    #[test]
    fn transition_endpoints_and_coverage_are_complementary() {
        let thresholds = [50.0, 120.0, 300.0];
        let phase = std::f32::consts::PI;
        for (level, threshold) in thresholds.into_iter().enumerate() {
            let centre = threshold * (0.9 + f64::from(phase) / std::f64::consts::TAU * 0.2);
            assert_eq!(
                levels(centre * 0.85 - 1e-8, thresholds, phase, true),
                [Some((level, 1.0)), None]
            );
            assert_eq!(
                levels(centre * 1.15 + 1e-8, thresholds, phase, true),
                [Some((level + 1, 1.0)), None]
            );
            for step in 1..100 {
                let distance = centre * (0.85 + 0.3 * f64::from(step) / 100.0);
                let [Some((_, near)), Some((_, far))] = levels(distance, thresholds, phase, true)
                else {
                    panic!("inside band");
                };
                assert!((near - far - 1.0).abs() < 1e-6);
                for hash in 0..100 {
                    let h = hash as f32 / 100.0;
                    assert_ne!(h < near, h >= 1.0 + far);
                }
            }
        }
        assert_eq!(
            levels(50.1, thresholds, phase, false),
            [Some((1, 1.0)), None]
        );
    }

    /// **The geomorph's schedule** (N10): one mesh level a copy at every
    /// distance, its morph rising from 0 at the band's start to 1 at the
    /// change and the next level taking over at 0; continuous in distance;
    /// only a tree's card is met by two complementary levels.
    #[test]
    fn the_morph_draws_one_level_and_runs_continuously_into_the_next() {
        let trees = [50.0, 120.0, 300.0];
        let shrubs = [30.0, 80.0, f64::INFINITY];
        let phase = 1.3_f32;
        let jitter = jitter(phase);
        for thresholds in [trees, shrubs] {
            let mut previous: Option<(usize, f32)> = None;
            let far = if thresholds[2].is_finite() {
                // Short of the card's band, which two levels share.
                thresholds[2] * jitter * (1.0 - MORPH_BAND * 0.5) * 0.999
            } else {
                thresholds[1] * jitter * 2.0
            };
            let steps = 20_000;
            for i in 0..=steps {
                let d = far * f64::from(i) / f64::from(steps);
                let chosen = morph_levels(d, thresholds, phase);
                let [Some((level, coverage, m)), None] = chosen else {
                    panic!("{d}: {chosen:?}");
                };
                assert_eq!(coverage, 1.0);
                assert!((0.0..=1.0).contains(&m));
                // A level's distance: the band's start, the change.
                let change = thresholds[level] * jitter;
                if d < change * (1.0 - MORPH_BAND) || !change.is_finite() {
                    assert_eq!(m, 0.0, "{d}");
                }
                if let Some((was, last)) = previous {
                    if was == level {
                        assert!(m >= last && m - last < 0.01, "{d}: {last} to {m}");
                    } else {
                        // The change: from fully morphed to the next at 0.
                        assert_eq!(level, was + 1, "{d}");
                        assert!(last > 0.99 && m == 0.0, "{d}: {last} then {m}");
                    }
                }
                previous = Some((level, m));
            }
        }
        // Past the last mesh level, the card meets it complementarily.
        let card = trees[2] * jitter;
        let [Some((2, near, 0.0)), Some((3, far, 0.0))] = morph_levels(card, trees, phase) else {
            panic!("the card's band");
        };
        assert!((near - far - 1.0).abs() < 1e-6);
        assert_eq!(
            morph_levels(card * 1.2, trees, phase),
            [Some((IMPOSTOR_LEVEL, 1.0, 0.0)), None]
        );
    }

    #[test]
    fn the_transitions_and_scale_levers_read_their_words() {
        assert_eq!(Transitions::of(None), Transitions::Morph);
        assert_eq!(Transitions::of(Some("on")), Transitions::Morph);
        assert_eq!(Transitions::of(Some(" Morph ")), Transitions::Morph);
        assert_eq!(Transitions::of(Some("dither")), Transitions::Dither);
        assert_eq!(Transitions::of(Some("off")), Transitions::Off);
        assert_eq!(Transitions::of(Some("0")), Transitions::Off);
        use mercs_dressing::props::Form;
        assert_eq!(Transitions::Dither.form(Snags::Kept), Form::Legacy);
        assert_eq!(Transitions::Off.form(Snags::Full), Form::Legacy);
        assert_eq!(Transitions::Morph.form(Snags::N10), Form::Nested);
        assert_eq!(Transitions::Morph.form(Snags::Kept), Form::NestedKept);
        assert_eq!(Transitions::Morph.form(Snags::Full), Form::NestedFull);
        assert_eq!(Snags::of(None), Snags::Kept);
        assert_eq!(Snags::of(Some("on")), Snags::Kept);
        assert_eq!(Snags::of(Some(" N10 ")), Snags::N10);
        assert_eq!(Snags::of(Some("full")), Snags::Full);
        assert_eq!(Snags::of(Some("kept")), Snags::Kept);
        assert_eq!(low_scale_of(None), [LOW_SCALE_DEFAULT; 2]);
        assert_eq!(low_scale_of(Some("1")), [1.0, 1.0]);
        assert_eq!(low_scale_of(Some("1.5,1.15")), [1.5, 1.15]);
        assert_eq!(low_scale_of(Some("9")), [4.0, 4.0]);
        assert_eq!(low_scale_of(Some("nonsense")), [LOW_SCALE_DEFAULT; 2]);
        assert_eq!(low_scale_of(Some("1.2,x")), [LOW_SCALE_DEFAULT; 2]);
        assert!(LOW_SCALE_CANDIDATES.contains(&LOW_SCALE_DEFAULT));
        assert!((LOW_SCALE_DEFAULT - 1.5).abs() < f64::EPSILON);
    }

    #[test]
    fn the_lever_reads_off_on_and_a_density_over_the_page() {
        assert_eq!(choice_of(None, false, 100), Choice::Off);
        // The page's row: on for a game played (a fresh install's
        // default), the file's where it says otherwise, and off for a run
        // that plays under no settings.
        {
            use crate::graphics_settings::Graphics;
            assert_eq!(page_of(None), (false, 100));
            assert_eq!(page_of(Some(Graphics::default())), (true, 100));
            let chosen = Graphics {
                dressing: false,
                dressing_density: 50,
                ..Graphics::default()
            };
            assert_eq!(page_of(Some(chosen)), (false, 50));
        }
        assert_eq!(choice_of(None, true, 50), Choice::On { density: 0.5 });
        assert_eq!(choice_of(Some("off"), true, 50), Choice::Off);
        assert_eq!(
            choice_of(Some(" ON "), false, 0),
            Choice::On { density: 1.0 }
        );
        assert_eq!(
            choice_of(Some("on"), false, 25),
            Choice::On { density: 0.25 }
        );
        assert_eq!(
            choice_of(Some("0.4"), false, 100),
            Choice::On { density: 0.4 }
        );
        assert_eq!(
            choice_of(Some("40"), false, 100),
            Choice::On { density: 0.4 }
        );
        assert_eq!(
            choice_of(Some("40%"), false, 100),
            Choice::On { density: 0.4 }
        );
        assert_eq!(
            choice_of(Some("1"), false, 100),
            Choice::On { density: 1.0 }
        );
        assert_eq!(choice_of(Some("0"), true, 100), Choice::Off);
        assert_eq!(choice_of(Some("lots"), true, 100), Choice::Off);
        assert_eq!(choice_of(Some(""), true, 100), Choice::On { density: 1.0 });
    }

    /// **Classic's look draws none**, with the remade Mechs or the faces'
    /// own fan as well (the standard run's Classic columns); Enhanced's,
    /// and a Classic flight with an Enhanced look's field, draw.
    #[test]
    fn the_classic_look_draws_no_dressing_whatever_its_mechs_and_fan() {
        use mercs_campaign::ruleset::{
            HudStyle, LightLaw, MechModels, MusicLoop, Presentation, Soundtrack, WorldFan,
        };
        assert!(classic_look(&Presentation::CLASSIC));
        assert!(classic_look(&Presentation {
            mech_models: MechModels::Remade,
            world_fan: WorldFan::Faces,
            light_law: LightLaw::Falloff,
            soundtrack: Soundtrack::Remade,
            music_loop: MusicLoop::Seamless,
            ..Presentation::CLASSIC
        }));
        assert!(!classic_look(&Presentation::ENHANCED));
        assert!(!classic_look(&Presentation {
            hud: HudStyle::Enhanced,
            ..Presentation::CLASSIC
        }));
        // Classic's three corrections and their controls (K6): the column
        // before them is Classic's look, and the Enhanced column with the
        // nearest filter is not.
        assert!(classic_look(&Presentation::CLASSIC_UNCORRECTED));
        assert!(!classic_look(&Presentation {
            texture_filter: mercs_campaign::ruleset::TextureFilter::Nearest,
            ..Presentation::ENHANCED
        }));
        // Round nine's (ADR 0039): Classic with the fixed death card, its
        // control and its column of before, is Classic's look still.
        assert!(classic_look(&Presentation {
            death_card: mercs_campaign::ruleset::DeathCard::Fixed,
            ..Presentation::CLASSIC
        }));
    }

    /// **The surface is the simulation's**: at a cell's corners the
    /// function's height rounded to `f32`, between them the plane of the
    /// triangle the point is in, split from the `+x` corner to the `+z`.
    #[test]
    fn a_prop_stands_on_the_simulations_own_surface() {
        let h = |x: f64, z: f64| 3.0 * x + 0.5 * z * z / 400.0 + 7.25;
        let step = mercs_sim::relief::TILE_STEP as f64;
        for (x, z) in [(0.0, 0.0), (400.0, 800.0), (-1200.0, 400.0)] {
            assert_eq!(surface(&h, x, z), f64::from(h(x, z) as f32));
        }
        // Inside the lower triangle of the cell at the origin: a plane
        // through its three corners.
        let (x, z) = (100.0, 50.0);
        let a = f64::from(h(0.0, 0.0) as f32);
        let b = f64::from(h(step, 0.0) as f32);
        let c = f64::from(h(0.0, step) as f32);
        let expected = a + (b - a) * x / step + (c - a) * z / step;
        assert!((surface(&h, x, z) - expected).abs() < 1e-9);
        // And the upper one.
        let (x, z) = (350.0, 300.0);
        let d = f64::from(h(step, step) as f32);
        let expected = d + (c - d) * (1.0 - x / step) + (b - d) * (1.0 - z / step);
        assert!((surface(&h, x, z) - expected).abs() < 1e-9);
    }

    /// A cut-out map's reduced levels keep its coverage: leaves scattered
    /// at random over 29% of the map average to a faint alpha, which a
    /// plain chain cuts down to a sixth by its second level (the control).
    #[test]
    fn a_cutout_map_keeps_its_coverage_down_its_levels() {
        let side = 64u32;
        let mut rgba = Vec::new();
        for y in 0..side {
            for x in 0..side {
                let h = (x.wrapping_mul(0x9E37_79B1) ^ y.wrapping_mul(0x85EB_CA77))
                    .wrapping_mul(0xC2B2_AE3D)
                    >> 16;
                let on = h % 100 < 29;
                rgba.extend_from_slice(&[40, 120, 40, if on { 255 } else { 0 }]);
            }
        }
        let map = cutout_chain(side, side, &rgba);
        assert_eq!(map.levels, 7);
        let (_, plain) = crate::hardware::image_look::mip_chain(side, side, &rgba, true, true);
        let second = (side * side * 4 + (side / 2) * (side / 2) * 4) as usize;
        let plain_share = plain[second..second + (side / 4 * side / 4 * 4) as usize]
            .iter()
            .skip(3)
            .step_by(4)
            .filter(|&&a| a >= 128)
            .count();
        // 74 of 256 texels are leaves at full size.
        assert!(plain_share < 18, "the control keeps {plain_share}");
        let full = rgba
            .iter()
            .skip(3)
            .step_by(4)
            .filter(|&&a| a >= 128)
            .count() as f64
            / f64::from(side * side);
        let (mut w, mut at) = (side, (side * side * 4) as usize);
        for _ in 1..4 {
            w /= 2;
            let len = (w * w * 4) as usize;
            let level = &map.rgba[at..at + len];
            let share = level
                .iter()
                .skip(3)
                .step_by(4)
                .filter(|&&a| a >= 128)
                .count() as f64
                / f64::from(w * w);
            assert!((share - full).abs() < 0.15, "{w}: {share} against {full}");
            at += len;
        }
    }

    /// The frustum's planes keep a box ahead and drop one behind.
    #[test]
    fn the_frustum_keeps_what_is_ahead() {
        let m = Mat4::perspective(1.0, 1.5, 10.0, 1.0e6).multiply(Mat4::look_along(
            mercs_render::math::Vec3::new(0.0, 0.0, 0.0),
            mercs_render::math::Vec3::new(0.0, 0.0, -1.0),
            mercs_render::math::Vec3::new(0.0, 1.0, 0.0),
        ));
        let planes = frustum(m);
        assert!(!outside(
            &planes,
            [-10.0, -10.0, -1_010.0],
            [10.0, 10.0, -990.0]
        ));
        assert!(outside(
            &planes,
            [-10.0, -10.0, 990.0],
            [10.0, 10.0, 1_010.0]
        ));
        assert!(outside(
            &planes,
            [5_000.0, -10.0, -1_010.0],
            [5_100.0, 10.0, -990.0]
        ));
    }

    /// **A GPU test that outlives its deadline ends the process**, as the
    /// world's do: a stalled GPU otherwise holds every other process's
    /// device with it.
    pub(super) struct Watchdog(std::sync::mpsc::Sender<()>);

    pub(super) fn watchdog(test: &'static str) -> Watchdog {
        const LIMIT: std::time::Duration = std::time::Duration::from_secs(120);
        let (done, wait) = std::sync::mpsc::channel::<()>();
        std::thread::spawn(move || {
            if let Err(std::sync::mpsc::RecvTimeoutError::Timeout) = wait.recv_timeout(LIMIT) {
                eprintln!("{test}: no result in {LIMIT:?}; aborting to release the GPU");
                std::process::abort();
            }
        });
        Watchdog(done)
    }

    impl Drop for Watchdog {
        fn drop(&mut self) {
            let _ = self.0.send(());
        }
    }

    /// One biome's props scattered as D2 scatters a grass map over open
    /// ground in front of the review's eye, made ready as a flight's are.
    pub(super) fn review_dressing(biome: Biome, mapped: bool) -> Dressing {
        review_dressing_with(
            biome,
            mapped,
            transitions_chosen(),
            snags_chosen(),
            low_scale(),
        )
    }

    /// [`review_dressing`] under named transitions, snags' levels and tuft
    /// and shrub sizes, whatever the environment says (N10's approach
    /// review).
    pub(super) fn review_dressing_with(
        biome: Biome,
        mapped: bool,
        transitions: Transitions,
        snags: Snags,
        low: [f64; 2],
    ) -> Dressing {
        let user = Cache::user().expect("a per-user cache");
        let (folder, _, _) = user
            .ensure_form(biome, LIBRARY_SEED, Sizes::DEFAULT, transitions.form(snags))
            .expect("the library");
        let loaded = cache::load(&folder).expect("the package");
        let class = scatter::density("grass").expect("grass");
        let seed = scatter::scene_seed("review");
        let open = mercs_app::relief_masks::MaskCensus::default().inputs;
        let made = Scatter::new(seed, biome, class, &open, Settings::default());
        let placed = made.place(
            &scatter::Area {
                min: [-40_000.0, 1_500.0],
                max: [40_000.0, 90_000.0],
            },
            |_, _| 0.0,
        );
        let (props, meshes) = props_of(&loaded).expect("the props");
        let by_name: HashMap<&str, usize> = props
            .iter()
            .enumerate()
            .map(|(k, p)| (p.name.as_str(), k))
            .collect();
        let (copies, cells) = grid(
            &placed,
            &by_name,
            &props,
            seed,
            &|_, p| low_factor(low, p.layer),
            &|p| made.tone(p),
        );
        let chip = meshes.len() as u32 - 1;
        let built = Built {
            key: SETS.fetch_add(1, std::sync::atomic::Ordering::Relaxed),
            chip,
            copies,
            cells,
            props,
            meshes,
            materials: materials_of(&loaded, mapped),
            counts: Scatter::census(&placed),
            source: Source::Cached,
            seconds: [0.0; 3],
            transitions,
            street: urban::Breaks::default(),
            occluded: HashMap::new(),
            tumbleweeds: None,
            carpet: None,
        };
        let state = Arc::new(Mutex::new(State::Ready(Arc::new(built))));
        let mut dressing = Dressing::of("review", Some(biome), 1.0, state, 0, false);
        dressing.wind = [0.8, 0.6];
        dressing.budget = TRIANGLE_BUDGET;
        dressing
    }

    /// **The five biomes drawn for review**: an instrument, not a check.
    /// Each biome's props, scattered as a grass map scatters them over open
    /// ground from 15 m to 900 m ahead of an eye 9 m up (a Catapult's
    /// cockpit), drawn through the flight's own path (the levels, the
    /// cards, the budget) on a flat ground of the biome's colour, at
    /// 1920x1080, under the world's default light, with and without the
    /// remade textures' law. `MERCS_RENDER_OUT=<folder>` writes
    /// `<biome>.png` and `<biome>-mapped.png`; the library comes from the
    /// per-user cache (`MERCS_DRESSING_CACHE`), built there if it is not.
    #[test]
    #[ignore = "an instrument: needs a GPU and builds the library"]
    fn the_biomes_drawn_for_review() {
        use crate::hardware::Hardware;
        use mercs_render::device::{TERRAIN_SIDE, TerrainFrame, TerrainTile};
        use mercs_render::math::Vec3;
        use mercs_render::raster::{Fog, Lighting};
        use mercs_render::texture::SkyAnimation;
        let _watchdog = watchdog("the_biomes_drawn_for_review");
        let out = std::env::var("MERCS_RENDER_OUT")
            .ok()
            .map(std::path::PathBuf::from);
        let (width, height) = (1920u32, 1080u32);
        let mut device = Hardware::headless(width, height).expect("an adapter");
        let eye = [0.0f64, 900.0, 0.0];
        let forward = Vec3::new(0.0, -0.08, 1.0).normalised();
        let projection = Mat4::perspective(1.0, width as f32 / height as f32, 30.0, 4_000_000.0);
        let about_eye = projection.multiply(Mat4::look_along(
            Vec3::new(0.0, 0.0, 0.0),
            forward,
            Vec3::new(0.0, 1.0, 0.0),
        ));
        let grounds = [
            (Biome::Desert, [176, 140, 96], [196, 178, 150]),
            (Biome::Ice, [214, 222, 230], [190, 200, 214]),
            (Biome::Grassland, [96, 112, 64], [150, 160, 150]),
            (Biome::Rock, [118, 108, 94], [160, 156, 150]),
            (Biome::BurntForest, [92, 70, 54], [150, 120, 110]),
        ];
        for (biome, ground, sky) in grounds {
            for mapped in [false, true] {
                let dressing = review_dressing(biome, mapped);
                dressing.adopt(&mut device, true);
                let frame = ResidentWorldFrame {
                    view_projection: about_eye,
                    eye: Vec3::new(0.0, 900.0, 0.0),
                    lighting: Lighting {
                        ambient: 0.45,
                        ..Lighting::default()
                    },
                    fog: Some(Fog {
                        distance: 250_000.0,
                        colour: sky,
                        scale: 0.85,
                        curve: mercs_render::raster::FogCurve::Linear,
                        layer: None,
                    }),
                    far: f32::INFINITY,
                    backface: false,
                    sky: SkyAnimation::STILL,
                    floor_texels: None,
                };
                let heights = vec![0.0f32; TERRAIN_SIDE * TERRAIN_SIDE];
                assert_eq!(device.begin_frame([sky[0], sky[1], sky[2], 255]), Ok(true));
                assert!(device.draw_terrain(
                    &TerrainFrame {
                        craters: None,
                        frame,
                        eye: [0.0, 900.0, 0.0],
                        depth_offset_steps: 1.0,
                        contour: 0.0,
                        ground: None,
                    },
                    &[TerrainTile {
                        key: 0x5eed_0000 + biome as u64,
                        heights: &heights,
                        slopes: &[],
                        spacing: 20_000.0,
                        origin: [-160_000.0, 0.0, -20_000.0],
                        edges: [0; 4],
                        raised: ground,
                        flat: Some(ground),
                    }],
                ));
                dressing.draw(&mut device, &frame, eye, eye, 600);
                device.frame_boundary();
                let shot = device.read_back().expect("a read-back");
                let (triangles, copies) = dressing.last.get();
                let built = dressing.built().expect("made");
                let chosen = select(
                    &built,
                    &frustum(about_eye),
                    eye,
                    eye,
                    f64::INFINITY,
                    dressing.fit[0].get().scale,
                );
                let by_layer: Vec<usize> = chosen
                    .layers
                    .iter()
                    .map(|meshes| {
                        meshes
                            .iter()
                            .map(|(mesh, copies)| {
                                // A tree's level draws two meshes a copy.
                                let parts = built
                                    .props
                                    .iter()
                                    .flat_map(|p| p.levels.iter())
                                    .find(|level| level.contains(mesh))
                                    .map_or(1, Vec::len);
                                copies.len() / parts.max(1)
                            })
                            .sum()
                    })
                    .collect();
                println!(
                    "{}{}: {} props placed ({:?}), {copies} drawn (by layer {by_layer:?}), {triangles} triangles",
                    biome.name(),
                    if mapped { " (mapped)" } else { "" },
                    built.copies.len(),
                    built
                        .counts
                        .iter()
                        .filter(|(k, _)| !k.contains('/'))
                        .collect::<Vec<_>>(),
                );
                assert!(copies > 0);
                if let Some(out) = &out {
                    std::fs::create_dir_all(out).expect("the folder");
                    image::save_buffer(
                        out.join(format!(
                            "{}{}.png",
                            biome.name(),
                            if mapped { "-mapped" } else { "" }
                        )),
                        &shot.colour.iter().flatten().copied().collect::<Vec<_>>(),
                        shot.width,
                        shot.height,
                        image::ColorType::Rgba8,
                    )
                    .expect("written");
                }
            }
        }
    }

    /// **The trees pushed by a death's blast, drawn for review**: an
    /// instrument with a check. The grassland's props as
    /// `the_biomes_drawn_for_review` draws them, with no wind, and a
    /// death's blast ([`blast_push::DEATH_WIDTH`]) 3 m up in the thickest
    /// stand of trees, 90 m ahead of the eye, drawn before it and at times
    /// after it went off through
    /// the flight's own path ([`Dressing::feel`], [`Dressing::present_at`]).
    /// `MERCS_RENDER_OUT=<folder>` writes `blast-<ms>.png` (`blast-none`
    /// before it). **The check**: the frame as its front sets out is the
    /// frame before it, and the frames after it has passed the nearest
    /// trees are not.
    #[test]
    #[ignore = "an instrument: needs a GPU and builds the library"]
    fn the_trees_pushed_by_a_blast_drawn_for_review() {
        use crate::hardware::Hardware;
        use mercs_render::device::{TERRAIN_SIDE, TerrainFrame, TerrainTile};
        use mercs_render::math::Vec3;
        use mercs_render::raster::{Fog, Lighting};
        use mercs_render::texture::SkyAnimation;
        let _watchdog = watchdog("the_trees_pushed_by_a_blast_drawn_for_review");
        let out = std::env::var("MERCS_RENDER_OUT")
            .ok()
            .map(std::path::PathBuf::from);
        let (width, height) = (1280u32, 720u32);
        let mut device = Hardware::headless(width, height).expect("an adapter");
        let (ground, sky) = ([96u8, 112, 64], [150u8, 160, 150]);
        let mut dressing = review_dressing(Biome::Grassland, true);
        // Still air, so only the blast moves a tree.
        dressing.wind = [0.0; 2];
        dressing.adopt(&mut device, true);
        // **The blast in the thickest stand of trees** 100 m to 500 m out,
        // the eye 90 m short of it and 9 m up, a Catapult's cockpit,
        // looking at it.
        let trees = dressing.layer_feet(Layer::Tree);
        let crowd = |p: [f64; 3]| {
            trees
                .iter()
                .filter(|(q, _)| (q[0] - p[0]).hypot(q[2] - p[2]) < 6_000.0)
                .count()
        };
        let middle = trees
            .iter()
            .map(|(p, _)| *p)
            .filter(|p| (10_000.0..50_000.0).contains(&p[2]) && p[0].abs() < 30_000.0)
            .max_by_key(|p| crowd(*p))
            .expect("a tree out there");
        println!(
            "the blast among {} trees within 60 m, at ({:.0}, {:.0})",
            crowd(middle),
            middle[0],
            middle[2]
        );
        let at = [middle[0], 300.0, middle[2]];
        let eye = [middle[0], 900.0, middle[2] - 9_000.0];
        #[allow(clippy::cast_possible_truncation)]
        let eye32 = eye.map(|c| c as f32);
        let forward = Vec3::new(0.0, -0.06, 1.0).normalised();
        let projection = Mat4::perspective(1.0, width as f32 / height as f32, 30.0, 4_000_000.0);
        let about_eye = projection.multiply(Mat4::look_along(
            Vec3::new(0.0, 0.0, 0.0),
            forward,
            Vec3::new(0.0, 1.0, 0.0),
        ));
        let frame = ResidentWorldFrame {
            view_projection: about_eye,
            eye: Vec3::new(eye32[0], eye32[1], eye32[2]),
            lighting: Lighting {
                ambient: 0.45,
                ..Lighting::default()
            },
            fog: Some(Fog {
                distance: 250_000.0,
                colour: sky,
                scale: 0.85,
                curve: mercs_render::raster::FogCurve::Linear,
                layer: None,
            }),
            far: f32::INFINITY,
            backface: false,
            sky: SkyAnimation::STILL,
            floor_texels: None,
        };
        let heights = vec![0.0f32; TERRAIN_SIDE * TERRAIN_SIDE];
        let went_off = 1_810;
        let mut shoot = |blast: bool, seconds: f64| {
            dressing.feel(if blast {
                vec![blast_push::Blast {
                    at,
                    tick: went_off,
                    width: blast_push::DEATH_WIDTH,
                }]
            } else {
                Vec::new()
            });
            dressing.present_at(Some(f64::from(went_off) + seconds * STEPS_PER_SECOND));
            assert_eq!(device.begin_frame([sky[0], sky[1], sky[2], 255]), Ok(true));
            assert!(device.draw_terrain(
                &TerrainFrame {
                    craters: None,
                    frame,
                    eye: eye32,
                    depth_offset_steps: 1.0,
                    contour: 0.0,
                    ground: None,
                },
                &[TerrainTile {
                    key: 0x5eed_b1a5,
                    heights: &heights,
                    slopes: &[],
                    spacing: 20_000.0,
                    origin: [-160_000.0, 0.0, -20_000.0],
                    edges: [0; 4],
                    raised: ground,
                    flat: Some(ground),
                }],
            ));
            dressing.draw(&mut device, &frame, eye, eye, went_off);
            device.frame_boundary();
            let shot = device.read_back().expect("a read-back");
            assert!(dressing.last.get().1 > 0, "props drawn");
            if let Some(out) = &out {
                std::fs::create_dir_all(out).expect("the folder");
                let name = if blast {
                    format!("blast-{:04}.png", (seconds * 1_000.0).round())
                } else {
                    "blast-none.png".to_owned()
                };
                image::save_buffer(
                    out.join(name),
                    &shot.colour.iter().flatten().copied().collect::<Vec<_>>(),
                    shot.width,
                    shot.height,
                    image::ColorType::Rgba8,
                )
                .expect("written");
            }
            shot.colour
        };
        let differing = |a: &[[u8; 4]], b: &[[u8; 4]]| {
            a.iter().zip(b).filter(|(a, b)| a[..3] != b[..3]).count()
        };
        let none = shoot(false, 0.0);
        let mut moved = Vec::new();
        for seconds in [0.0, 0.1, 0.2, 0.3, 0.45, 0.6, 0.8, 1.1, 1.5, 2.0, 3.0, 4.5] {
            let shot = shoot(true, seconds);
            moved.push((seconds, differing(&none, &shot)));
        }
        println!("a death's blast 90 m ahead: pixels moved by seconds after, {moved:?}");
        assert_eq!(moved[0].1, 0, "nothing moves as its front sets out");
        assert!(
            moved[2..6].iter().all(|&(_, n)| n > 0),
            "the trees it has reached move"
        );
    }

    /// **A burning tree's, shrub's or street wreck's flames go out rather
    /// than shrinking** (ADR 0122, part three): catching as before, then
    /// full size where the old flames die down, going out at the tick the
    /// old ones reach nothing, unlit once the last flame is out and drawn
    /// until the last smoke is done; under the lever, the old flames.
    #[test]
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    fn a_map_fire_goes_out_where_it_shrank() {
        use mercs_render::device::PlumeKind;
        let caught = 1_000;
        for pace in [1.0, breakage::SHRUB_BURN_PACE] {
            let at = |tick: i32| (f64::from(tick - caught) / STEPS_PER_SECOND * pace, tick);
            let out = caught + (breakage::BURN_OUT / pace * STEPS_PER_SECOND).round() as i32;
            // Under the lever: the burn's own flames, as before.
            for tick in (caught..out + 400).step_by(37) {
                let (seconds, tick) = at(tick);
                let old = breakage::burn_at(seconds).flames;
                assert_eq!(
                    flames_at(true, caught, seconds, pace, tick),
                    (old > 0.0).then_some((old, PlumeKind::Fire, old)),
                    "pace {pace} tick {tick}"
                );
            }
            // Catching as before.
            let (seconds, tick) = at(caught + 90);
            let (size, kind, light) =
                flames_at(false, caught, seconds, pace, tick).expect("caught");
            assert!((size - breakage::burn_at(seconds).flames).abs() < 1e-9);
            assert_eq!(kind, PlumeKind::Fire);
            assert!((light - size).abs() < 1e-6);
            assert_eq!(
                flames_at(false, caught, 0.0, pace, caught),
                None,
                "not yet caught"
            );
            // Full size where the old flames die down, going out.
            let (seconds, tick) = at(out - 120);
            assert!(
                breakage::burn_at(seconds).flames < 0.25,
                "the old flames dying"
            );
            let (size, kind, light) =
                flames_at(false, caught, seconds, pace, tick).expect("burning");
            assert_eq!((size, kind), (1.0, PlumeKind::FireOut(out as u32)));
            assert!(light > 0.0 && light < 1.0, "thinning: {light}");
            let (seconds, tick) = at(out - 200);
            let (.., light) = flames_at(false, caught, seconds, pace, tick).expect("burning");
            assert!(
                (light - 1.0).abs() < 1e-6,
                "full until the flames thin: {light}"
            );
            // Out at the old flames' end: still drawn, unlit once the last
            // flame is out, until its last smoke is done.
            let (seconds, tick) = at(out + 300);
            assert_eq!(breakage::burn_at(seconds).flames, 0.0);
            let (size, kind, light) =
                flames_at(false, caught, seconds, pace, tick).expect("smoking");
            assert_eq!(
                (size, kind, light),
                (1.0, PlumeKind::FireOut(out as u32), 0.0)
            );
            let done = (out..out + 5_000)
                .find(|&t| flames_at(false, caught, at(t).0, pace, t).is_none())
                .expect("dropped");
            assert!(
                done - out > 1_538,
                "the smoulder and the smoke's longest life"
            );
        }
    }
}
#[cfg(test)]
mod approach;
#[cfg(test)]
mod review;
