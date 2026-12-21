//! **The ground relief drawn** (stream G, task G4 of
//! `docs/PLAN_ENHANCED_WORLD_AND_VR.md`, ADR 0048 section 9): with ground
//! detail on (the mission's `Rules`, `MERCS_RELIEF=<strength>` or the
//! Gameplay row), the floor quad is replaced by the relief's own terrain,
//! drawn through the terrain hook (`crate::hardware::terrain`, F6) in the
//! floor's look. With the rule off nothing here is made and the floor is
//! drawn as it always was.
//!
//! **What is drawn.** The tiles round the camera's eye
//! (`crate::terrain_tiles`): within [`REACH`] the simulation's own tiles,
//! each vertex's height the function's rounded to `f32` as
//! `mercs_sim::relief::ReliefTile` rounds it and each cell split as the
//! simulation splits it, so a Mech stands on what is drawn under it;
//! beyond, coarser levels of the same function, stitched without a crack,
//! out to the floor's square (`mercs_app::ground::Ground`'s half extent
//! about the camera), past which nothing is drawn, as nothing of the floor
//! was. A cell whose four corners are all exactly zero, where the
//! simulation leaves the original's floor, is drawn at the floor's height.
//!
//! **The look.** With the original images, the floor's own image at the
//! floor's own texel scale (`world x / repeat span`, anchored to the world
//! as the quad's texels are) and the floor's own light: a flat cell is
//! drawn as the floor quad was, under the light the stage gives the quad
//! (`mercs_render::submit::face_light`), and a raised cell takes the
//! stage's flat term from its own triangle's plane, as the stage lights a
//! face, plus the point lights' share of the floor's light. The fog is the
//! world pass's, read from the mission's parameters as the floor's is; the
//! depth offset is the floor's, so a road in the floor's plane stays in
//! front of the ground where the mask holds it flat.
//!
//! **With the remade textures** (`MERCS_TEXTURES=remade` on the GPU world,
//! T4), the floor image's material (F4's slots) is drawn at the floor's
//! repeat, which is the scale the ground recipes are made for (ADR 0047,
//! decision 4; real-world, the owner's answer 6), lit by the relief's own
//! smooth normal; and **the map's rock on the steep**: the first image the
//! ground-class table (G1) files under the scene as rock, other than the
//! floor's own, blended in by the ground's slope over [`STEEP_DEGREES`]
//! (`MERCS_RELIEF_STEEP=<from>,<to>` in degrees). A map with no rock image
//! blends nothing.
//!
//! **Which renderers.** Any hardware device draws it, under the GPU world
//! and the CPU stage alike (the hook is the device's, not the world's); the
//! materials are the GPU world's alone, so the CPU stage draws the original
//! look. The software rasteriser draws no terrain and keeps the floor.
//!
//! **Drawn per view** (F5): the tiles are chosen from the camera's eye
//! (moved to the middle of the 16 m square it stands in, [`chosen_from`],
//! so a walking Mech chooses them a few times a second) and drawn from each
//! view's, so both eyes of a stereo frame see the same levels. The device
//! draws a view's tiles in one instanced draw.
//!
//! **Prepared at mission load** round the initial camera, including all
//! prefetch levels. After travel beyond that region, newly reached tiles
//! are made and kept; the tiles the eye will reach next, at
//! [`PREFETCH`] times the reach either way, are made ahead within
//! [`BUDGET`] a frame, so walking makes no tile in the frame that draws it.
//! A frame that had to make more than [`HITCH`] says so on the log.
//!
//! `MERCS_RELIEF_GROUND=off` keeps the flat floor with the rule on (a
//! comparison lever, read from the environment only); the relief's debug
//! view, `MERCS_RELIEF_VIEW=1`, draws in its place when asked for.

use crate::terrain_tiles::{self, Selected, TileId};
use mercs_app::ground::Ground;
use mercs_app::relief_install::TerrainRelief;
use mercs_app::world::MissionWorld;
use mercs_render::device::{
    Device, ResidentWorldFrame, TerrainCrater, TerrainCraters, TerrainFrame, TerrainGround,
    TerrainTile,
};
use mercs_render::math::Vec3;
use mercs_render::raster::Face;
use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// `MERCS_RELIEF_GROUND=off` (or `0`, `floor`): the flat floor with the rule
/// on, for a comparison. On otherwise.
pub const LEVER: &str = "MERCS_RELIEF_GROUND";

/// `MERCS_RELIEF_STEEP=<from>,<to>`: the slopes, in degrees, the steep
/// material fades in over.
pub const STEEP_LEVER: &str = "MERCS_RELIEF_STEEP";

/// `MERCS_RELIEF_CLIFF_TEXTURING=own|relief` (R9): recipe 6's cliffs take
/// their material by their own slope (`own`, the default: a riser takes the
/// map's steep rock at any strength), or as the rest of the relief ground
/// does, at the reference strength's slope (`relief`, T6's rule, the look
/// before R9; a comparison lever).
pub const CLIFF_TEXTURING_LEVER: &str = "MERCS_RELIEF_CLIFF_TEXTURING";

/// Whether the cliffs take their material by their own slope: anything but
/// `relief`.
#[must_use]
pub fn cliffs_by_own_slope(word: Option<&str>) -> bool {
    !word.is_some_and(|w| w.trim().eq_ignore_ascii_case("relief"))
}

/// The height at `(x, z)` and the cliffs' share of it, or a share of none
/// where the cliffs take T6's rule ([`CLIFF_TEXTURING_LEVER`]).
fn parts_of(relief: &TerrainRelief, own: bool, x: f64, z: f64) -> [f64; 3] {
    let bed = relief
        .relief
        .rivers()
        .map_or(0.0, |rivers| rivers.bed(x, z));
    if own {
        let [height, cliff] = relief.relief.height_parts(x, z);
        [height, cliff, bed]
    } else {
        [relief.relief.height(x, z), 0.0, bed]
    }
}

/// How far round the eye the simulation's own tiles are drawn: 512 m, as
/// the debug view's (`crate::relief_view::REACH`).
pub const REACH: f64 = crate::relief_view::REACH;

/// **The steep material's slopes**, in degrees: none below the first, all
/// above the second. The relief's measured slopes run to about 6° in open
/// ground and 14° where the masks' falloffs meet large noise at the cap
/// (ADR 0048, *3*), so at the first flights' strengths the rock shows on
/// the steepest rises and on the masks' shoulders. A look, not a rule:
/// [`STEEP_LEVER`] tunes it.
pub const STEEP_DEGREES: [f64; 2] = [5.0, 12.0];

/// The reaches, as fractions of [`REACH`], whose tiles are made ahead: the
/// finer ones the eye walks into and the coarser ones it walks out of.
pub const PREFETCH: [f64; 2] = [0.8, 1.25];

/// What a frame may spend making tiles ahead, where they are made on the
/// frame's thread (`MERCS_GROUND_AHEAD=frame`).
pub const BUDGET: Duration = Duration::from_millis(1);

/// **Where the tiles ahead are made** (2026-10-12): `thread` (the default)
/// on a thread of their own, `frame` within [`BUDGET`] on the frame's, as
/// before. A tile is made about a millisecond at a time and the budget is
/// read between tiles, so on the frame a moving camera spent 1-3 ms of
/// every frame on them, and on the owner's recorded fight the frame that
/// entered another level-0 tile 2.5-3.3 ms. Either way a tile is the same
/// function of where it is, and a tile a frame draws that is not yet held
/// is made on the frame, so nothing drawn changes.
pub const AHEAD_LEVER: &str = "MERCS_GROUND_AHEAD";

/// Whether the tiles ahead are made on a thread: anything but `frame`.
#[must_use]
pub fn ahead_on_thread(word: Option<&str>) -> bool {
    !word.is_some_and(|w| w.trim().eq_ignore_ascii_case("frame"))
}

/// A frame that made more than this of the tiles it draws says so.
pub const HITCH: Duration = Duration::from_millis(4);

/// **The tiles are chosen from the camera's eye moved to the middle of the
/// 16 m square it stands in**, so a walking Mech chooses them again a few
/// times a second rather than every frame. Level 0 then reaches at least
/// 501 m from the eye, never less.
pub const CHOSEN_EVERY: f64 = 1_600.0;

/// The point the tiles are chosen from for a camera at `eye`.
#[must_use]
pub fn chosen_from(eye: [f64; 3]) -> [f64; 3] {
    let snap = |v: f64| (v / CHOSEN_EVERY).floor() * CHOSEN_EVERY + CHOSEN_EVERY / 2.0;
    [snap(eye[0]), eye[1], snap(eye[2])]
}

/// Tiles of heights kept beyond the frame's own and its prefetch before the
/// cache is cut back to them.
const KEPT: usize = 8_192;

/// Whether the lever leaves the ground drawn: anything but `off`, `0`,
/// `floor` or `false`.
#[must_use]
pub fn requested() -> bool {
    lever_on(std::env::var(LEVER).ok().as_deref())
}

fn lever_on(value: Option<&str>) -> bool {
    !value.is_some_and(|v| {
        let v = v.trim();
        v == "0"
            || v.eq_ignore_ascii_case("off")
            || v.eq_ignore_ascii_case("floor")
            || v.eq_ignore_ascii_case("false")
    })
}

/// The steep material's slopes from the lever's `<from>,<to>` in degrees,
/// [`STEEP_DEGREES`] when unset or not two numbers rising within 0-90
/// (`map`, N09, asks for each pair's own band where one has it:
/// `crate::slope_materials::band_for`).
pub(crate) fn steep_degrees(value: Option<&str>) -> [f64; 2] {
    lever_band(value).unwrap_or(STEEP_DEGREES)
}

/// The band the lever names, when it names one: two numbers rising within
/// 0-90 degrees.
pub(crate) fn lever_band(value: Option<&str>) -> Option<[f64; 2]> {
    value.and_then(|v| {
        let (from, to) = v.split_once(',')?;
        let from: f64 = from.trim().parse().ok()?;
        let to: f64 = to.trim().parse().ok()?;
        (from.is_finite() && to.is_finite() && 0.0 <= from && from < to && to <= 90.0)
            .then_some([from, to])
    })
}

/// Counts the grounds made, so a device never takes one mission's tile for
/// another's.
static GROUNDS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// A tile's key for the device: the ground and the tile, mixed, apart from
/// the debug view's keys by the salt.
fn key(ground: u64, id: TileId) -> u64 {
    let mix = |z: u64| {
        let z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        let z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    };
    let mut h = mix(ground ^ 0x6734_6772_6f75_6e64);
    h = mix(h ^ u64::from(id.level));
    h = mix(h ^ id.tx as u64);
    mix(h ^ (id.tz as u64).rotate_left(32))
}

/// The most a relief's heights reach either way, world units, for a shadow
/// cascade's first cull of a tile (N18): past N09's strength 30, 120 m of
/// amplitude, with room to spare.
const REACHING_HEIGHT: f64 = 50_000.0;

/// **Whether each view draws only the tiles in its field** (audit finding
/// 4, [`ReliefGround::draw_seen`]): on by default; `MERCS_RELIEF_CULL=off`
/// draws every chosen tile in every view, as before.
#[must_use]
pub fn culled_per_view() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| {
        !std::env::var("MERCS_RELIEF_CULL").is_ok_and(|v| v.trim().eq_ignore_ascii_case("off"))
    })
}

/// Which of the chosen tiles a draw keeps, by each tile's box in world
/// coordinates.
#[derive(Clone, Copy)]
enum Cull<'k> {
    /// Every one.
    None,
    /// A view's ([`ReliefGround::draw_seen`]): those whose box it takes.
    Seen(&'k dyn Fn([f64; 3], [f64; 3]) -> bool),
    /// A shadow cascade's casters ([`ReliefGround::draw_reaching`]): those
    /// whose box it takes, less any wholly in the floor's plane, and (L12g)
    /// with its light's travel and its box's start along it, any a remade
    /// sheet already shadows.
    Casters(
        &'k dyn Fn([f64; 3], [f64; 3]) -> bool,
        Option<([f64; 3], f64)>,
    ),
}

/// One tile's heights and slopes (the ground's, and the cliffs' alone after
/// them, R9).
struct Built {
    heights: Vec<f32>,
    slopes: Vec<[f32; 4]>,
    /// The lowest and the highest of the heights, the floor's zero among
    /// them: what a shadow cascade's cull reads (N18).
    range: (f32, f32),
    /// L12e: whether a remade sheet covers it, decided the first time a
    /// view keeps it ([`crate::relief_under_sheets`]).
    covered: Cell<Option<bool>>,
}

impl Built {
    /// Tile `id` over the relief's `parts`, its height and the cliffs' share
    /// of it (`mercs_terrain::Relief::height_parts`).
    fn of(id: TileId, parts: impl Fn(f64, f64) -> [f64; 3]) -> Self {
        let (heights, slopes) = terrain_tiles::heights_and_slopes_parted(id, parts);
        let range = heights
            .iter()
            .fold((0.0f32, 0.0f32), |(l, h), &v| (l.min(v), h.max(v)));
        Self {
            heights,
            slopes,
            range,
            covered: Cell::new(None),
        }
    }
}

/// **The thread that makes the tiles ahead** ([`AHEAD_LEVER`]): asked for
/// tiles nearest first, it makes each with [`Built::of`] and hands it back;
/// the frame takes what is done when it next chooses. It ends when the
/// ground is dropped.
struct Worker {
    asks: std::sync::mpsc::Sender<TileId>,
    done: std::sync::mpsc::Receiver<(TileId, Built)>,
    /// The tiles asked for and not yet taken back.
    asked: RefCell<HashSet<TileId>>,
}

impl Worker {
    fn start(relief: Arc<TerrainRelief>, own: bool) -> Option<Self> {
        let (asks, wanted) = std::sync::mpsc::channel::<TileId>();
        let (made, done) = std::sync::mpsc::channel();
        std::thread::Builder::new()
            .name("relief ground ahead".to_owned())
            .spawn(move || {
                while let Ok(id) = wanted.recv() {
                    let built = Built::of(id, |x, z| parts_of(&relief, own, x, z));
                    if made.send((id, built)).is_err() {
                        break;
                    }
                }
            })
            .ok()?;
        Some(Self {
            asks,
            done,
            asked: RefCell::new(HashSet::new()),
        })
    }
}

/// The level-0 tile the tiles ahead were listed for, and those still to
/// make, nearest last.
type Ahead = ((i64, i64), Vec<TileId>);

/// How many cameras' tiles and tiles ahead are kept: the frame's and a
/// pane's (`render_view`), which draw every frame from two places.
const CAMERAS: usize = 2;

/// The tiles chosen for one camera eye.
struct Chosen {
    eye: [u64; 3],
    selected: Vec<Selected>,
}

/// **The relief drawn for one mission**: the function, the floor's look,
/// the steep material, and every tile made so far.
pub struct ReliefGround {
    relief: Arc<TerrainRelief>,
    /// Whether recipe 6's cliffs take their material by their own slope
    /// ([`CLIFF_TEXTURING_LEVER`]).
    cliffs_own: bool,
    ground: u64,
    /// The floor's image and its albedo where it did not bind, its repeat
    /// span and its half extent.
    image: Option<u32>,
    albedo: [u8; 3],
    span: f32,
    half_extent: f32,
    /// The steep material's image and name, and its slopes as `1 − n_y`.
    steep: Option<(u32, String)>,
    steep_slopes: [f32; 2],
    tiles: RefCell<HashMap<TileId, Built>>,
    /// The tiles for the last [`CAMERAS`] eyes, the most recent first.
    chosen: RefCell<Vec<Chosen>>,
    /// The level-0 tile the prefetch was made for, and what it still has
    /// to make, nearest last.
    ahead: RefCell<Vec<Ahead>>,
    /// The camera eye the tiles ahead were last made for, whole, so they
    /// are made within [`BUDGET`] once each time the camera moves.
    prefetched: Cell<[u64; 3]>,
    /// The thread making the tiles ahead, unless they are made on the frame.
    worker: Option<Worker>,
    /// Whether the first frame was reported, and the most a frame spent
    /// making the tiles it draws.
    reported: Cell<bool>,
    worst: Cell<Duration>,
    made: Cell<usize>,
    /// L12e: what the remade sheets cover, left out of the GPU world's views.
    under_sheets: RefCell<crate::relief_under_sheets::Cover>,
    /// Recipe 7's river's water (item 11), where the relief has a river.
    water: Option<crate::river_water::RiverWater>,
}

impl std::fmt::Debug for ReliefGround {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ReliefGround")
            .field("ground", &self.ground)
            .field("tiles", &self.tiles.borrow().len())
            .field("steep", &self.steep)
            .finish_non_exhaustive()
    }
}

/// The image the ground-class table files under `row` as rock, other than
/// the floor's, that this mission holds: its index in `keys` and its name.
fn steep_image(
    row: &str,
    floor: Option<usize>,
    keys: &[Option<mercs_texgen::TextureKey>],
) -> Option<(u32, String)> {
    let floor_key = floor.and_then(|f| keys.get(f).copied().flatten());
    mercs_app::relief_install::rock_images(row)
        .into_iter()
        .filter(|(key, _)| floor_key.is_none_or(|f| f.hex() != *key))
        .find_map(|(key, name)| {
            let index = keys
                .iter()
                .position(|k| k.is_some_and(|k| k.hex() == key))?;
            Some((u32::try_from(index).ok()?, name))
        })
}

impl ReliefGround {
    /// The ground over `relief`, in `ground`'s look, the steep material
    /// found under the table's `row` among `world`'s images.
    #[must_use]
    pub fn new(
        relief: Arc<TerrainRelief>,
        row: Option<&str>,
        world: &MissionWorld,
        ground: &Ground,
        albedo: [u8; 3],
    ) -> Self {
        let keys = crate::resident_world::image_keys(world);
        let steep = row.and_then(|row| steep_image(row, ground.image, &keys));
        let degrees = steep_degrees(std::env::var(STEEP_LEVER).ok().as_deref());
        let cliffs_own = cliffs_by_own_slope(std::env::var(CLIFF_TEXTURING_LEVER).ok().as_deref());
        let relief_for_water = Arc::clone(&relief);
        let worker = ahead_on_thread(std::env::var(AHEAD_LEVER).ok().as_deref())
            .then(|| Worker::start(Arc::clone(&relief), cliffs_own))
            .flatten();
        Self {
            relief,
            cliffs_own,
            ground: GROUNDS.fetch_add(1, std::sync::atomic::Ordering::Relaxed),
            image: ground.image.and_then(|i| u32::try_from(i).ok()),
            albedo,
            span: ground.extent.repeat_span,
            half_extent: ground.extent.half_extent,
            steep,
            steep_slopes: degrees.map(|d| (1.0 - d.to_radians().cos()) as f32),
            tiles: RefCell::new(HashMap::new()),
            chosen: RefCell::new(Vec::new()),
            ahead: RefCell::new(Vec::new()),
            prefetched: Cell::new([u64::MAX; 3]),
            worker,
            reported: Cell::new(false),
            worst: Cell::new(Duration::ZERO),
            made: Cell::new(0),
            under_sheets: RefCell::default(),
            water: crate::river_water::RiverWater::of(&relief_for_water),
        }
    }

    /// **L12e: leave out of the views the tiles `cover` covers**, once the
    /// flight's remade sheets are known.
    pub fn leave_out(&self, cover: crate::relief_under_sheets::Cover) {
        *self.under_sheets.borrow_mut() = cover;
    }

    /// **The ground when the flight has a relief** and the mission draws a
    /// floor for it to replace, unless the lever keeps the floor. Says which
    /// on the log.
    #[must_use]
    pub fn when_on(
        relief: Option<Arc<TerrainRelief>>,
        row: Option<&str>,
        world: &MissionWorld,
        ground: &Ground,
        albedo: [u8; 3],
    ) -> Option<Self> {
        let relief = relief?;
        if !ground.drawn() {
            return None;
        }
        if !requested() {
            println!(
                "relief ground: {LEVER} keeps the flat floor; the relief is in the simulation and not drawn"
            );
            return None;
        }
        let made = Self::new(relief, row, world, ground, albedo);
        let degrees = steep_degrees(std::env::var(STEEP_LEVER).ok().as_deref());
        println!(
            "relief ground: drawn in place of the floor (G4): within {:.0} m of the eye the simulation's own tiles, coarser levels of the same function out to the floor's square ({:.0} m about the camera); the floor's {} at its original repeat of {:.1} m and its light; legacy bound-image steep material: {}",
            REACH / 100.0,
            made.half_extent / 100.0,
            made.image
                .map_or_else(|| "flat colour".to_owned(), |i| format!("image {i}")),
            made.span / 100.0,
            made.steep.as_ref().map_or_else(
                || "none (the table files no rock image for this map)".to_owned(),
                |(image, name)| format!(
                    "{name} (image {image}) from {:.0}° to {:.0}°, where the images carry materials",
                    degrees[0], degrees[1]
                )
            ),
        );
        Some(made)
    }

    /// Prepare the initial camera region and every prefetch level during mission
    /// loading. Later travel still fills the bounded cache incrementally; an
    /// unbounded camera-following floor cannot be prepared in its entirety.
    pub fn prepare_at(&self, eye: [f64; 3]) -> usize {
        let eye = chosen_from(eye);
        let before = self.made.get();
        let mut tiles = self.tiles.borrow_mut();
        for id in self
            .select(eye)
            .into_iter()
            .map(|s| s.id)
            .chain(self.ahead_of(eye))
        {
            // A load turns the window's loop between tiles (ADR 0315).
            crate::flight_loading::breathe();
            self.make(&mut tiles, id);
        }
        let made = self.made.get() - before;
        if made > 0 {
            let mut samples = 0usize;
            let mut blended = 0usize;
            let mut fully_steep = 0usize;
            let mut maximum = 0.0f64;
            for slope in tiles.values().flat_map(|tile| &tile.slopes) {
                let gradient = f64::from(slope[0]).hypot(f64::from(slope[1]));
                let value = 1.0 - 1.0 / (1.0 + gradient * gradient).sqrt();
                samples += 1;
                blended += usize::from(value > f64::from(self.steep_slopes[0]));
                fully_steep += usize::from(value >= f64::from(self.steep_slopes[1]));
                maximum = maximum.max(gradient.atan().to_degrees());
            }
            println!(
                "slope ground census: {samples} sampled tile vertices (shared edges counted per tile), {blended} above blend start, {fully_steep} at full steep weight, maximum {maximum:.3} degrees"
            );
        }
        println!(
            "relief ground: prepared {made} tiles during mission load around ({:.0}, {:.0}); frame cache starts with {} tiles",
            eye[0],
            eye[2],
            tiles.len()
        );
        made
    }

    /// The relief's height at `(x, z)` (the tests' measure; the tiles take
    /// [`ReliefGround::parts`]).
    #[cfg(test)]
    fn height(&self, x: f64, z: f64) -> f64 {
        self.relief.relief.height(x, z)
    }

    /// The river's water, where the relief has a river (item 11).
    pub fn water(&self) -> Option<&crate::river_water::RiverWater> {
        self.water.as_ref()
    }

    /// The relief this ground draws (the river review's).
    pub fn terrain(&self) -> &TerrainRelief {
        &self.relief
    }

    /// **The slope the ground's steep material is chosen by at `(x, z)`**
    /// (ADR 0200's *Snow and ice*, for a print's look), as `1 - n_y`: as
    /// `terrain_ground.wgsl`'s `texturing_normal` reads it from a level-0
    /// vertex's record (T6, R9): the ground's slope by central differences
    /// a vertex step either side, times `scale`
    /// (`terrain_texturing::slope_scale`), the cliffs' own share of it
    /// whole.
    #[must_use]
    pub fn material_slope(&self, x: f64, z: f64, scale: f32) -> f32 {
        #[allow(clippy::cast_precision_loss)]
        let step = mercs_sim::relief::TILE_STEP as f64;
        let [east, west, north, south] = [
            self.parts(x + step, z),
            self.parts(x - step, z),
            self.parts(x, z + step),
            self.parts(x, z - step),
        ];
        let k = f64::from(scale);
        let d = |a: f64, b: f64| (a - b) / (2.0 * step);
        let nx = d(east[0], west[0]) * k + d(east[1], west[1]) * (1.0 - k);
        let nz = d(north[0], south[0]) * k + d(north[1], south[1]) * (1.0 - k);
        #[allow(clippy::cast_possible_truncation)]
        let slope = (1.0 - 1.0 / (1.0 + nx * nx + nz * nz).sqrt()) as f32;
        slope
    }

    /// The relief's height at `(x, z)`, the cliffs' share of it (R9) and
    /// the riverbed's share of the ground (item 11).
    fn parts(&self, x: f64, z: f64) -> [f64; 3] {
        parts_of(&self.relief, self.cliffs_own, x, z)
    }

    /// Make tile `id` unless it is held.
    fn make(&self, tiles: &mut HashMap<TileId, Built>, id: TileId) -> bool {
        if tiles.contains_key(&id) {
            return false;
        }
        tiles.insert(id, Built::of(id, |x, z| self.parts(x, z)));
        self.made.set(self.made.get() + 1);
        true
    }

    /// Take the tiles the thread has made since last asked; one the frame
    /// made meanwhile keeps the frame's, the same heights.
    fn collect(&self, tiles: &mut HashMap<TileId, Built>) {
        let Some(worker) = &self.worker else {
            return;
        };
        let mut asked = worker.asked.borrow_mut();
        while let Ok((id, built)) = worker.done.try_recv() {
            asked.remove(&id);
            if let std::collections::hash_map::Entry::Vacant(slot) = tiles.entry(id) {
                slot.insert(built);
                self.made.set(self.made.get() + 1);
            }
        }
    }

    /// **The tiles for a camera at `eye`**: [`terrain_tiles::select`]'s
    /// round it at [`REACH`], those that reach into the floor's square.
    #[must_use]
    pub fn select(&self, eye: [f64; 3]) -> Vec<Selected> {
        let half = f64::from(self.half_extent);
        terrain_tiles::select(eye[0], eye[2], REACH)
            .into_iter()
            .filter(|s| {
                let (x0, z0) = s.id.vertex(0, 0);
                let size = s.id.size() as f64;
                x0 < eye[0] + half
                    && x0 + size > eye[0] - half
                    && z0 < eye[2] + half
                    && z0 + size > eye[2] - half
            })
            .collect()
    }

    /// The tiles to make ahead for a camera at `eye`, nearest first.
    fn ahead_of(&self, eye: [f64; 3]) -> Vec<TileId> {
        let mut seen = HashSet::new();
        let mut ahead: Vec<TileId> = PREFETCH
            .iter()
            .flat_map(|scale| terrain_tiles::select(eye[0], eye[2], REACH * scale))
            .map(|s| s.id)
            .filter(|id| seen.insert(*id))
            .collect();
        ahead.sort_by(|a, b| {
            a.distance(eye[0], eye[2])
                .total_cmp(&b.distance(eye[0], eye[2]))
                .then(a.cmp(b))
        });
        ahead
    }

    /// **The tiles for this frame**, chosen once for the camera's eye and
    /// made when not held; and the tiles ahead, made within the frame's
    /// budget.
    ///
    /// **Chosen by the eye's square, not its height** (2026-10-12): the
    /// choice and the cut-back read only `x` and `z`, but the key took the
    /// height too, so every frame the camera rose or fell (the walk's bob,
    /// the ground under it) chose again; on the owner's recorded fight that
    /// was 0.8 ms a frame once the cache held more than [`KEPT`] tiles, the
    /// cut-back's list rebuilt each time. **The tiles ahead are still made
    /// each time the camera moves** ([`Self::prefetch`]): held by the square
    /// alone, they fell behind and 39 frames made their own tiles, 6-14 ms.
    fn chosen(&self, eye: [f64; 3]) -> std::cell::Ref<'_, Chosen> {
        let bits = [eye[0].to_bits(), 0, eye[2].to_bits()];
        self.collect(&mut self.tiles.borrow_mut());
        let held = self.chosen.borrow().iter().position(|c| c.eye == bits);
        if let Some(index) = held {
            self.chosen.borrow_mut()[..=index].rotate_right(1);
            self.prefetch(eye);
        } else {
            let selected = self.select(eye);
            let started = Instant::now();
            let mut tiles = self.tiles.borrow_mut();
            let before = self.made.get();
            for s in &selected {
                self.make(&mut tiles, s.id);
            }
            let spent = started.elapsed();
            let made_now = self.made.get() - before;
            if spent > self.worst.get() {
                self.worst.set(spent);
            }
            if spent > HITCH && self.reported.get() {
                println!(
                    "relief ground: {made_now} tiles made for the frame that draws them, in {:.1} ms",
                    spent.as_secs_f64() * 1e3
                );
            }
            drop(tiles);
            self.prefetch(eye);
            let mut tiles = self.tiles.borrow_mut();
            if tiles.len() > KEPT {
                let wanted: HashSet<TileId> = selected
                    .iter()
                    .map(|s| s.id)
                    .chain(self.ahead_of(eye))
                    .collect();
                tiles.retain(|id, _| wanted.contains(id));
            }
            drop(tiles);
            let mut chosen = self.chosen.borrow_mut();
            chosen.insert(
                0,
                Chosen {
                    eye: bits,
                    selected,
                },
            );
            chosen.truncate(CAMERAS);
        }
        std::cell::Ref::map(self.chosen.borrow(), |chosen| &chosen[0])
    }

    /// **The tiles ahead**, listed again when the eye enters another level-0
    /// tile, nearest first, once each time the camera stands somewhere new:
    /// asked of the thread ([`AHEAD_LEVER`]), or made within [`BUDGET`] on
    /// the frame, every frame it moves, as when the choice itself was made
    /// each frame.
    fn prefetch(&self, eye: [f64; 3]) {
        let whole = eye.map(f64::to_bits);
        if self.prefetched.replace(whole) == whole {
            return;
        }
        let here = terrain_tiles::TileId::holding(0, eye[0], eye[2]);
        let here = (here.tx, here.tz);
        let mut ahead = self.ahead.borrow_mut();
        match ahead.iter().position(|(tile, _)| *tile == here) {
            Some(index) => ahead[..=index].rotate_right(1),
            None => {
                let mut list = self.ahead_of(eye);
                list.reverse();
                ahead.insert(0, (here, list));
                ahead.truncate(CAMERAS);
            }
        }
        let mut tiles = self.tiles.borrow_mut();
        if let Some(worker) = &self.worker {
            let mut asked = worker.asked.borrow_mut();
            while let Some(id) = ahead[0].1.pop() {
                if !tiles.contains_key(&id) && asked.insert(id) && worker.asks.send(id).is_err() {
                    break;
                }
            }
            return;
        }
        let started = Instant::now();
        while started.elapsed() < BUDGET {
            let Some(id) = ahead[0].1.pop() else {
                break;
            };
            self.make(&mut tiles, id);
        }
    }

    /// **Draw the ground** for a view at `view_eye` of a camera at
    /// `camera_eye`, with `frame`'s camera, light and fog, the floor quad
    /// `floor` lighting it, at the floor's depth offset. `false` when the
    /// device drew nothing.
    pub fn draw(
        &self,
        device: &mut dyn Device,
        frame: ResidentWorldFrame<'_>,
        camera_eye: Vec3,
        view_eye: Vec3,
        floor: &Face,
        depth_offset_steps: f32,
    ) -> bool {
        self.draw_where(
            device,
            frame,
            camera_eye,
            view_eye,
            floor,
            depth_offset_steps,
            Cull::None,
            &[],
        )
    }

    /// **[`Self::draw`] for the tiles a view can see** (audit finding 4,
    /// 2026-10-11): those whose box `seen` takes, each tile's low and high
    /// corner in world coordinates with its heights' range, flat or not.
    /// Each eye of a headset draws the tiles in its own field, not every
    /// tile about the camera. **With `craters`** pressed into it (ADR
    /// 0125, Enhanced's heavy hits; empty for none).
    #[allow(clippy::too_many_arguments)] // `draw`'s, and the filter
    pub fn draw_seen(
        &self,
        device: &mut dyn Device,
        frame: ResidentWorldFrame<'_>,
        camera_eye: Vec3,
        view_eye: Vec3,
        floor: &Face,
        depth_offset_steps: f32,
        seen: &dyn Fn([f64; 3], [f64; 3]) -> bool,
        craters: &[TerrainCrater],
    ) -> bool {
        self.draw_where(
            device,
            frame,
            camera_eye,
            view_eye,
            floor,
            depth_offset_steps,
            Cull::Seen(seen),
            craters,
        )
    }

    /// **[`Self::draw`] for the tiles whose box `keep` takes** (N18, a
    /// shadow cascade's casters): each tile's low and high corner in world
    /// coordinates, its heights' range included. The first frame's census
    /// is the views' alone. L12g: with `light`, the cascade's light's travel
    /// and its box's start along it, a tile a remade sheet covers and
    /// already shadows is left out ([`crate::relief_under_sheets::Shade`]).
    #[allow(clippy::too_many_arguments)] // `draw`'s, and the filter
    pub fn draw_reaching(
        &self,
        device: &mut dyn Device,
        frame: ResidentWorldFrame<'_>,
        camera_eye: Vec3,
        view_eye: Vec3,
        floor: &Face,
        depth_offset_steps: f32,
        keep: &dyn Fn([f64; 3], [f64; 3]) -> bool,
        light: Option<([f64; 3], f64)>,
    ) -> bool {
        self.draw_where(
            device,
            frame,
            camera_eye,
            view_eye,
            floor,
            depth_offset_steps,
            Cull::Casters(keep, light),
            &[],
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_where(
        &self,
        device: &mut dyn Device,
        frame: ResidentWorldFrame<'_>,
        camera_eye: Vec3,
        view_eye: Vec3,
        floor: &Face,
        depth_offset_steps: f32,
        cull: Cull<'_>,
        craters: &[TerrainCrater],
    ) -> bool {
        let (keep, casting) = match cull {
            Cull::None => (None, false),
            Cull::Seen(keep) => (Some(keep), false),
            Cull::Casters(keep, _) => (Some(keep), true),
        };
        if !device.draws_terrain() {
            return false;
        }
        let camera = [
            f64::from(camera_eye.x),
            f64::from(camera_eye.y),
            f64::from(camera_eye.z),
        ];
        let at = [
            f64::from(view_eye.x),
            f64::from(view_eye.y),
            f64::from(view_eye.z),
        ];
        let anchor = terrain_tiles::anchor(at);
        let chosen = self.chosen(chosen_from(camera));
        let tiles = self.tiles.borrow();
        // relief-cull: the frame split times the cull's own share of the
        // part (`in relief ground: the cull`, a cascade's `in casters:
        // ground: the cull`), with its counts.
        let timing = crate::lit_split::on();
        let spent = Cell::new(std::time::Duration::ZERO);
        let timed = |judge: &mut dyn FnMut() -> bool| {
            if !timing {
                return judge();
            }
            let from = std::time::Instant::now();
            let verdict = judge();
            spent.set(spent.get() + from.elapsed());
            verdict
        };
        // L12e: a GPU world's view leaves out the tiles a sheet hides.
        let cover = self.under_sheets.borrow();
        let seen = matches!(cull, Cull::Seen(_)) && device.holds_world() && !cover.is_empty();
        let mut sight = None;
        timed(&mut || {
            sight = seen.then(|| cover.sight(at));
            true
        });
        // L12g: a cascade leaves out the tiles a sheet already shadows.
        let mut shade = None;
        timed(&mut || {
            shade = match cull {
                Cull::Casters(_, Some((travel, start))) if device.holds_world() => {
                    cover.shade(travel).map(|shade| (shade, start))
                }
                _ => None,
            };
            true
        });
        let shaded = Cell::new(0u32);
        let drawn: Vec<TerrainTile<'_>> = chosen
            .selected
            .iter()
            .filter_map(|s| {
                // A cascade's or a view's cull first by the tile's square
                // with any height a relief gives, then by its own heights.
                let square = keep.map(|_| {
                    let last = (mercs_render::device::TERRAIN_SIDE - 1) as i64;
                    let (x0, z0) = s.id.vertex(0, 0);
                    let (x1, z1) = s.id.vertex(last, last);
                    ([x0.min(x1), z0.min(z1)], [x0.max(x1), z0.max(z1)])
                });
                if let (Some(keep), Some((low, high))) = (keep, square)
                    && !keep(
                        [low[0], -REACHING_HEIGHT, low[1]],
                        [high[0], REACHING_HEIGHT, high[1]],
                    )
                {
                    return None;
                }
                let built = tiles.get(&s.id)?;
                if let (Some(keep), Some((low, high))) = (keep, square) {
                    let (bottom, top) = built.range;
                    // A tile wholly in the floor's plane shadows nothing:
                    // everything stands on it or above it.
                    if casting && bottom == top {
                        // L12g: the tally counts those the cascade's box
                        // holds, and of them those a sheet covers.
                        if crate::ground_tally::on()
                            && keep(
                                [low[0], f64::from(bottom), low[1]],
                                [high[0], f64::from(top), high[1]],
                            )
                        {
                            let covered = cover.covers(s.id, &built.heights, &built.covered);
                            crate::ground_tally::relief_flat(covered);
                        }
                        return None;
                    }
                    if !keep(
                        [low[0], f64::from(bottom), low[1]],
                        [high[0], f64::from(top), high[1]],
                    ) {
                        return None;
                    }
                }
                if let Some(sight) = &sight
                    && timed(&mut || sight.hides(s.id, &built.heights, &built.covered))
                {
                    crate::ground_tally::relief_left_out();
                    return None;
                }
                if let Some((shade, start)) = &shade
                    && timed(&mut || shade.hides(s.id, &built.heights, &built.covered, *start))
                {
                    shaded.set(shaded.get() + 1);
                    crate::ground_tally::relief_left_out();
                    return None;
                }
                // L12d: the ground tally's relief census, a view's tiles
                // (L12g: and a cascade's, under the cascade's context).
                let side = mercs_render::device::TERRAIN_SIDE;
                let step = s.id.step() as f64;
                crate::ground_tally::relief_tile(s.id.vertex(0, 0), step, side, &built.heights);
                Some(TerrainTile {
                    key: key(self.ground, s.id),
                    heights: &built.heights,
                    spacing: s.id.step() as f32,
                    origin: s.id.origin_from(anchor),
                    edges: s.edges,
                    raised: [255; 3],
                    flat: Some([255; 3]),
                    slopes: &built.slopes,
                })
            })
            .collect();
        if timing {
            let ms = spent.get().as_secs_f64() * 1e3;
            if let Some(sight) = &sight {
                let (judged, left_out, near) = sight.counts();
                crate::lit_split::tally("in relief ground: the cull", ms);
                crate::lit_split::tally("n: relief cull judged", f64::from(judged));
                crate::lit_split::tally("n: relief cull left out", f64::from(left_out));
                crate::lit_split::tally("n: relief cull left out near", f64::from(near));
                crate::lit_split::tally("n: relief cull open borders", cover.open_borders() as f64);
            } else if shade.is_some() {
                crate::lit_split::tally("in casters: ground: the cull", ms);
                crate::lit_split::tally(
                    "n: relief cull cascades left out",
                    f64::from(shaded.get()),
                );
            }
        }
        // **Under the falloff the lights are the ground's own, per pixel**
        // (`hardware::terrain`): the floor's light is taken without them, as
        // the box's one share for the whole ground would light all of it.
        let falloff = frame.lighting.dynamic.iter().any(|light| light.falloff);
        let unlit = mercs_render::raster::Lighting {
            dynamic: &[],
            ..frame.lighting
        };
        let (floor_light, dynamic) =
            mercs_render::submit::face_light(floor, if falloff { &unlit } else { &frame.lighting });
        let span = f64::from(self.span);
        let ground = TerrainGround {
            image: self.image,
            albedo: self.albedo,
            texel_origin: [
                (anchor[0] / span).rem_euclid(1.0) as f32,
                (anchor[2] / span).rem_euclid(1.0) as f32,
            ],
            span: self.span,
            floor_light,
            dynamic,
            centre: [(camera[0] - at[0]) as f32, (camera[2] - at[2]) as f32],
            half_extent: self.half_extent,
            steep: self.steep.as_ref().map(|(image, _)| *image),
            steep_slopes: self.steep_slopes,
        };
        let drew = device.draw_terrain(
            &TerrainFrame {
                frame,
                eye: terrain_tiles::eye_from(anchor, at),
                depth_offset_steps,
                contour: 0.0,
                ground: Some(ground),
                craters: (!craters.is_empty()).then_some(TerrainCraters {
                    anchor,
                    list: craters,
                }),
            },
            &drawn,
        );
        // **The first frame's census**, for the log.
        if drew && !casting && !self.reported.replace(true) {
            let mut levels = [0usize; terrain_tiles::COARSEST as usize + 1];
            for s in &chosen.selected {
                levels[usize::from(s.id.level)] += 1;
            }
            println!(
                "relief ground: {} tiles drawn round ({:.0}, {:.0}), by level {levels:?}; {} made, the first frame's in {:.1} ms",
                drawn.len(),
                camera[0],
                camera[2],
                self.made.get(),
                self.worst.get().as_secs_f64() * 1e3,
            );
        }
        drew
    }

    /// **The ground drawn under `(x, z)`**, at level 0, as the device draws
    /// it: the tile's heights interpolated on the triangle of its cell the
    /// point lies in, split as `crate::hardware::terrain::cell_indices`
    /// splits it; `0` over a flat cell, which is drawn at the floor's
    /// height. For a check that what stands there stands on what is drawn.
    #[must_use]
    pub fn drawn_height(&self, x: f64, z: f64) -> f32 {
        self.drawn_height_at(TileId::holding(0, x, z), x, z)
    }

    /// The ground drawn under `(x, z)` by tile `id`, which holds it, at that
    /// tile's level (its edges unstitched).
    #[must_use]
    pub fn drawn_height_at(&self, id: TileId, x: f64, z: f64) -> f32 {
        let mut tiles = self.tiles.borrow_mut();
        self.make(&mut tiles, id);
        drawn_height_in(id, &tiles[&id].heights, x, z)
    }
}

/// The height drawn at `(x, z)` in level-0 tile `id` of `heights`: cell
/// `(i, j)`'s triangles are `a c b` and `b c d` (`a = (i, j)`, `b = (i + 1,
/// j)`, `c = (i, j + 1)`, `d = (i + 1, j + 1)`), split along `b c`, each
/// interpolated linearly over its corners, in `f64` from the tile's corner.
#[must_use]
pub fn drawn_height_in(id: TileId, heights: &[f32], x: f64, z: f64) -> f32 {
    let side = mercs_render::device::TERRAIN_SIDE;
    let step = id.step() as f64;
    let (x0, z0) = id.vertex(0, 0);
    // In `mercs_sim::relief::ReliefTile::height_at`'s order of operations,
    // so a level-0 height is the simulation's to the bit.
    let (local_x, local_z) = (x - x0, z - z0);
    let cell = |local: f64| {
        let index = (local / step).floor();
        if index.is_nan() || index < 0.0 {
            0
        } else {
            (index as usize).min(side - 2)
        }
    };
    let (i, j) = (cell(local_x), cell(local_z));
    let fx = (local_x - i as f64 * step) / step;
    let fz = (local_z - j as f64 * step) / step;
    let h = |i: usize, j: usize| f64::from(heights[j * side + i]);
    let height = if fx + fz <= 1.0 {
        let a = h(i, j);
        a + (h(i + 1, j) - a) * fx + (h(i, j + 1) - a) * fz
    } else {
        let d = h(i + 1, j + 1);
        d + (h(i, j + 1) - d) * (1.0 - fx) + (h(i + 1, j) - d) * (1.0 - fz)
    };
    height as f32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "needs MERCS_PRJ; CPU-only ground loading check"]
    fn load_preparation_covers_the_first_view_without_changing_heights() {
        let mut env = crate::test_switches::Environment::hold();
        env.set("MERCS_RELIEF", "1");
        env.set("MERCS_RELIEF_GROUND", "on");
        env.set("MERCS_MECHS", "archive");
        env.set("MERCS_WORLD_ASSETS", "original");
        env.set("MERCS_DRESSING", "off");
        let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ");
        let bytes = std::fs::read(&path).unwrap();
        let built = crate::build_mission(
            &bytes,
            &path,
            &["sig2scn1".to_owned()],
            Some("catapult".to_owned()),
            None,
            crate::audio::SoundHost::null(&bytes),
        )
        .unwrap();
        let ground = built.client.relief_ground.as_ref().unwrap();
        let at = built.client.runtime.pilots[0].mech.position;
        let eye = [f64::from(at.x), f64::from(at.y), f64::from(at.z)];
        assert!(
            !ground.tiles.borrow().is_empty(),
            "tiles prepared by build_mission"
        );
        assert_eq!(ground.prepare_at(eye), 0, "preparation is idempotent");
        let before = ground.made.get();
        let chosen = ground.chosen(chosen_from(eye));
        assert!(!chosen.selected.is_empty());
        assert_eq!(
            ground.made.get(),
            before,
            "no CPU tile generated in the first draw"
        );
        let tiles = ground.tiles.borrow();
        for selected in &chosen.selected {
            let (expected, _) =
                terrain_tiles::heights_and_slopes(selected.id, |x, z| ground.height(x, z));
            assert_eq!(
                tiles[&selected.id].heights, expected,
                "load preparation preserves geometry"
            );
        }
        // **A camera that only rises or falls chooses nothing again**: the
        // choice is held by the eye's square, so the same square at another
        // height is the held choice, and another square is a new one.
        let first = chosen.selected.iter().map(|s| s.id).collect::<Vec<_>>();
        drop(chosen);
        drop(tiles);
        let higher = chosen_from([eye[0], eye[1] + 37.0, eye[2]]);
        let again = ground.chosen(higher);
        assert_eq!(
            again.selected.iter().map(|s| s.id).collect::<Vec<_>>(),
            first
        );
        drop(again);
        assert_eq!(ground.chosen.borrow().len(), 1, "the same square is held");
        drop(ground.chosen(chosen_from([eye[0] + CHOSEN_EVERY, eye[1], eye[2]])));
        assert_eq!(ground.chosen.borrow().len(), 2, "another square is chosen");
        // **A tile made on the thread is the tile made on the frame**: one
        // far from anything held, asked of the thread and taken back.
        let worker = ground.worker.as_ref().expect("the thread, by default");
        let far = TileId {
            level: 0,
            tx: TileId::holding(0, eye[0], eye[2]).tx + 40,
            tz: TileId::holding(0, eye[0], eye[2]).tz,
        };
        assert!(!ground.tiles.borrow().contains_key(&far));
        worker.asked.borrow_mut().insert(far);
        worker.asks.send(far).unwrap();
        let began = Instant::now();
        while !ground.tiles.borrow().contains_key(&far) {
            assert!(
                began.elapsed() < Duration::from_secs(10),
                "the thread answers"
            );
            std::thread::sleep(Duration::from_millis(5));
            ground.collect(&mut ground.tiles.borrow_mut());
        }
        assert!(worker.asked.borrow().is_empty());
        let direct = Built::of(far, |x, z| ground.parts(x, z));
        let tiles = ground.tiles.borrow();
        assert_eq!(tiles[&far].heights, direct.heights);
        assert_eq!(tiles[&far].slopes, direct.slopes);
        assert_eq!(tiles[&far].range, direct.range);
    }

    #[test]
    fn the_tiles_ahead_are_made_on_a_thread_unless_the_lever_says_frame() {
        for thread in [None, Some(""), Some("thread"), Some("on")] {
            assert!(ahead_on_thread(thread), "{thread:?}");
        }
        for frame in ["frame", " Frame "] {
            assert!(!ahead_on_thread(Some(frame)), "{frame}");
        }
    }

    /// R9: the cliffs take their own slope's material unless the lever says
    /// `relief` (T6's rule for them too).
    #[test]
    fn the_cliffs_take_their_own_slope_unless_the_lever_says_relief() {
        for own in [None, Some(""), Some("own"), Some("on")] {
            assert!(cliffs_by_own_slope(own), "{own:?}");
        }
        for relief in ["relief", " Relief "] {
            assert!(!cliffs_by_own_slope(Some(relief)), "{relief}");
        }
    }

    #[test]
    fn the_lever_keeps_the_ground_unless_it_says_off() {
        for on in [None, Some(""), Some("1"), Some("on"), Some("ground")] {
            assert!(lever_on(on), "{on:?}");
        }
        for off in ["0", "off", " OFF ", "floor", "false"] {
            assert!(!lever_on(Some(off)), "{off}");
        }
    }

    /// The point the tiles are chosen from is the middle of the eye's 16 m
    /// square, within 11.4 m of it, the same for every eye in the square.
    #[test]
    fn the_tiles_are_chosen_from_the_middle_of_the_eyes_square() {
        assert_eq!(chosen_from([0.0, 5.0, 0.0]), [800.0, 5.0, 800.0]);
        assert_eq!(
            chosen_from([-1.0, 0.0, 1_599.9]),
            chosen_from([-1_599.0, 0.0, 0.5])
        );
        for k in 0..1_000 {
            let eye = [
                f64::from(k) * 37.77 - 18_000.0,
                0.0,
                f64::from(k) * -91.3 + 4_000.0,
            ];
            let at = chosen_from(eye);
            assert!((at[0] - eye[0]).hypot(at[2] - eye[2]) <= 1_131.4, "{eye:?}");
        }
    }

    #[test]
    fn the_steep_lever_reads_two_rising_angles() {
        assert_eq!(steep_degrees(None), STEEP_DEGREES);
        assert_eq!(steep_degrees(Some("4, 9.5")), [4.0, 9.5]);
        for bad in ["9,4", "x,4", "4", "-1,3", "10,100", "5,5"] {
            assert_eq!(steep_degrees(Some(bad)), STEEP_DEGREES, "{bad}");
        }
    }

    #[test]
    fn keys_differ_by_ground_and_tile_and_from_the_debug_views() {
        let a = TileId {
            level: 0,
            tx: 1,
            tz: 2,
        };
        let b = TileId { tx: 2, tz: 1, ..a };
        let c = TileId { level: 1, ..a };
        let keys = [key(0, a), key(0, b), key(0, c), key(1, a)];
        for (i, x) in keys.iter().enumerate() {
            for y in &keys[i + 1..] {
                assert_ne!(x, y);
            }
        }
    }

    /// **A GPU test that outlives its deadline ends the process**, as the
    /// world's do (`hardware::world`'s tests).
    struct Watchdog(std::sync::mpsc::Sender<()>);

    fn watchdog(test: &'static str) -> Watchdog {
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

    /// **What the ground costs a frame** (an instrument, G4): at 4K, a
    /// camera 12 m over a rough relief's 1,000 tiles looking at the
    /// horizon, the median wall time of a frame submitted and waited for,
    /// over 30 frames each: nothing drawn, the floor quad through the
    /// stage, the debug view's pipeline, and the ground's. Prints them.
    #[cfg(feature = "instruments")]
    #[test]
    #[ignore = "an instrument: needs a GPU"]
    fn the_grounds_cost() {
        use crate::hardware::{Hardware, TextureFilter};
        use mercs_render::device::{ResidentWorldFrame, TerrainFrame, TerrainGround};
        use mercs_render::math::Mat4;
        use mercs_render::raster::{DrawStats, Lighting, Reach};
        use mercs_render::submit::Stage;
        use mercs_render::texture::{SkyAnimation, Texture};
        let _watchdog = watchdog("the_grounds_cost");
        let (width, height) = (3840u32, 2160u32);
        let image = Texture {
            width: 256,
            height: 256,
            mode_word: 0,
            texels: (0..256u32 * 256)
                .map(|i| {
                    let h = i.wrapping_mul(2_654_435_761) >> 8;
                    [(h & 0xFF) as u8, ((h >> 8) & 0xFF) as u8, 90, 255]
                })
                .collect(),
        };
        let rough = |x: f64, z: f64| {
            let h = (x * 0.0013).sin() * (z * 0.0011).cos() * 900.0;
            if h.abs() < 150.0 { 0.0 } else { h }
        };
        let (span, half) = (5_460.0f32, 640_000.0f32);
        let eye = Vec3::new(183_456.5, 1_200.0, -91_234.25);
        let forward = Vec3::new(0.2, -0.12, -1.0).normalised();
        let at = [f64::from(eye.x), f64::from(eye.y), f64::from(eye.z)];
        let anchor = terrain_tiles::anchor(at);
        let selected = terrain_tiles::select(at[0], at[2], REACH);
        let built: Vec<(Vec<f32>, Vec<[f32; 4]>)> = selected
            .iter()
            .map(|s| terrain_tiles::heights_and_slopes(s.id, rough))
            .collect();
        let projection = Mat4::perspective(1.0, width as f32 / height as f32, 64.0, 4_000_000.0);
        let up = Vec3::new(0.0, 1.0, 0.0);
        let mut floor = Face::triangle([Vec3::new(0.0, 0.0, 0.0); 3], [96, 92, 82]);
        floor.corners = 4;
        floor.image = Some(0);
        floor.texels_normalised = true;
        floor.depth_offset_steps = 1.0;
        for (slot, (x, z)) in [
            (eye.x - half, eye.z + half),
            (eye.x + half, eye.z + half),
            (eye.x + half, eye.z - half),
            (eye.x - half, eye.z - half),
        ]
        .into_iter()
        .enumerate()
        {
            floor.positions[slot] = Vec3::new(x, 0.0, z);
            floor.texels[slot] = [x / span, z / span];
        }
        let lighting = Lighting::default();
        let (floor_light, dynamic) = mercs_render::submit::face_light(&floor, &lighting);
        let mut device =
            Hardware::headless_filtered(width, height, TextureFilter::Linear).expect("an adapter");
        device.upload_images(std::slice::from_ref(&image));
        let time = |device: &mut Hardware, mode: u8| {
            let mut times = Vec::new();
            for frame in 0..35 {
                let started = std::time::Instant::now();
                assert_eq!(device.begin_frame([0, 0, 0, 255]), Ok(true));
                match mode {
                    1 => Stage::new(device, (width, height)).faces(
                        &mut DrawStats::default(),
                        projection.multiply(Mat4::look_along(eye, forward, up)),
                        std::slice::from_ref(&floor),
                        lighting,
                        std::slice::from_ref(&image),
                        SkyAnimation::STILL,
                        Reach {
                            far: f32::INFINITY,
                            fog: None,
                            eye: None,
                        },
                    ),
                    2 | 3 => {
                        let tiles: Vec<TerrainTile<'_>> = selected
                            .iter()
                            .zip(&built)
                            .map(|(s, (h, sl))| TerrainTile {
                                key: super::key(u64::from(mode), s.id),
                                heights: h,
                                spacing: s.id.step() as f32,
                                origin: s.id.origin_from(anchor),
                                edges: s.edges,
                                raised: [200, 120, 40],
                                flat: Some([90, 90, 90]),
                                slopes: sl,
                            })
                            .collect();
                        let ground = (mode == 3).then_some(TerrainGround {
                            image: Some(0),
                            albedo: [96, 92, 82],
                            texel_origin: [0.25, 0.75],
                            span,
                            floor_light,
                            dynamic,
                            centre: [0.0, 0.0],
                            half_extent: half,
                            steep: None,
                            steep_slopes: [0.01, 0.02],
                        });
                        assert!(device.draw_terrain(
                            &TerrainFrame {
                                craters: None,
                                frame: ResidentWorldFrame {
                                    view_projection: projection.multiply(Mat4::look_along(
                                        Vec3::new(0.0, 0.0, 0.0),
                                        forward,
                                        up,
                                    )),
                                    eye,
                                    lighting,
                                    fog: None,
                                    far: f32::INFINITY,
                                    backface: false,
                                    sky: SkyAnimation::STILL,
                                    floor_texels: None,
                                },
                                eye: terrain_tiles::eye_from(anchor, at),
                                depth_offset_steps: 1.0,
                                contour: 0.0,
                                ground,
                            },
                            &tiles,
                        ));
                    }
                    _ => {}
                }
                device.frame_boundary();
                device.wait().expect("the frame finishes");
                if frame >= 5 {
                    times.push(started.elapsed().as_secs_f64() * 1e3);
                }
            }
            times.sort_by(f64::total_cmp);
            times[times.len() / 2]
        };
        let nothing = time(&mut device, 0);
        let floor_ms = time(&mut device, 1);
        let debug = time(&mut device, 2);
        let ground = time(&mut device, 3);
        println!(
            "{} tiles at 4K, median ms a frame: nothing {nothing:.3}, the floor {floor_ms:.3}, the debug view {debug:.3}, the ground {ground:.3}",
            selected.len()
        );
    }

    /// **Flat ground draws as the floor did**: the floor quad as the stage
    /// draws it (built as `mercs_app::ground::Ground::face` builds it, about
    /// a camera 1.8 km from the origin, fogged, under a slanted light and a
    /// point light), against the same view drawn by the ground's pipeline
    /// over level tiles, the floor's image at its repeat and its light.
    /// Under the nearest fetch and the linear filter, all but a sliver of
    /// the pixels agree; the control, the image's repeat 0.3% longer, does
    /// not.
    #[test]
    #[ignore = "needs a GPU or a fallback adapter"]
    fn flat_ground_draws_as_the_floor_did() {
        use crate::hardware::{Hardware, TextureFilter};
        use mercs_render::device::{ResidentWorldFrame, TerrainFrame, TerrainGround};
        use mercs_render::math::Mat4;
        use mercs_render::raster::{DrawStats, Fog, Lighting, PointLight, Reach};
        use mercs_render::submit::Stage;
        use mercs_render::texture::{SkyAnimation, Texture};
        let _watchdog = watchdog("flat_ground_draws_as_the_floor_did");
        let (width, height) = (480u32, 320u32);
        // A noisy image, so a texel picked wrongly shows.
        let image = Texture {
            width: 64,
            height: 64,
            mode_word: 0,
            texels: (0..64u32 * 64)
                .map(|i| {
                    let h = i.wrapping_mul(2_654_435_761) >> 8;
                    [
                        (h & 0xFF) as u8,
                        ((h >> 8) & 0xFF) as u8,
                        ((h >> 16) & 0xFF) as u8,
                        255,
                    ]
                })
                .collect(),
        };
        let (span, half) = (5_460.0f32, 640_000.0f32);
        let eye = Vec3::new(183_456.5, 350.0, -91_234.25);
        let forward = Vec3::new(0.3, -0.35, -1.0).normalised();
        let lights = [PointLight {
            position: Vec3::new(eye.x + 40.0, 200.0, eye.z - 900.0),
            radius: 4_000.0,
            colour: [0.3, 0.15, 0.05],
            falloff: false,
        }];
        let lighting = Lighting {
            dynamic: &lights,
            ..Lighting::default()
        };
        let fog = Fog {
            distance: 300_000.0,
            colour: [120, 130, 150],
            scale: 1.0,
            curve: mercs_render::raster::FogCurve::Linear,
            layer: None,
        };
        let floor_at = |span: f32| {
            let mut face = Face::triangle([Vec3::new(0.0, 0.0, 0.0); 3], [96, 92, 82]);
            face.corners = 4;
            face.image = Some(0);
            face.texels_normalised = true;
            face.depth_offset_steps = 1.0;
            let corners = [
                (eye.x - half, eye.z + half),
                (eye.x + half, eye.z + half),
                (eye.x + half, eye.z - half),
                (eye.x - half, eye.z - half),
            ];
            for (slot, (x, z)) in corners.into_iter().enumerate() {
                face.positions[slot] = Vec3::new(x, 0.0, z);
                face.texels[slot] = [x / span, z / span];
            }
            face
        };
        let projection = Mat4::perspective(1.0, width as f32 / height as f32, 10.0, 4_000_000.0);
        let up = Vec3::new(0.0, 1.0, 0.0);
        let at = [f64::from(eye.x), f64::from(eye.y), f64::from(eye.z)];
        let anchor = terrain_tiles::anchor(at);
        let selected = terrain_tiles::select(at[0], at[2], REACH);
        let flat = vec![0.0f32; mercs_render::device::TERRAIN_SIDE.pow(2)];
        let background = [255, 0, 255, 255];
        for filter in [TextureFilter::Nearest, TextureFilter::Linear] {
            let mut device =
                Hardware::headless_filtered(width, height, filter).expect("an adapter");
            device.upload_images(std::slice::from_ref(&image));
            // The floor, through the stage.
            assert_eq!(device.begin_frame(background), Ok(true));
            let floor = floor_at(span);
            Stage::new(&mut device, (width, height)).faces(
                &mut DrawStats::default(),
                projection.multiply(Mat4::look_along(eye, forward, up)),
                std::slice::from_ref(&floor),
                lighting,
                std::slice::from_ref(&image),
                SkyAnimation::STILL,
                Reach {
                    far: f32::INFINITY,
                    fog: Some(fog),
                    eye: None,
                },
            );
            device.frame_boundary();
            let stage = device.read_back().expect("a read-back").colour;
            // The ground, over level tiles, at the floor's repeat and at the
            // control's.
            let mut ground_at = |span: f32, key: u64| {
                let (floor_light, dynamic) = mercs_render::submit::face_light(&floor, &lighting);
                assert_eq!(device.begin_frame(background), Ok(true));
                let tiles: Vec<TerrainTile<'_>> = selected
                    .iter()
                    .map(|s| TerrainTile {
                        key: super::key(key, s.id),
                        heights: &flat,
                        spacing: s.id.step() as f32,
                        origin: s.id.origin_from(anchor),
                        edges: s.edges,
                        raised: [255; 3],
                        flat: Some([255; 3]),
                        slopes: &[],
                    })
                    .collect();
                let span64 = f64::from(span);
                assert!(device.draw_terrain(
                    &TerrainFrame {
                        craters: None,
                        frame: ResidentWorldFrame {
                            view_projection: projection.multiply(Mat4::look_along(
                                Vec3::new(0.0, 0.0, 0.0),
                                forward,
                                up,
                            )),
                            eye,
                            lighting,
                            fog: Some(fog),
                            far: f32::INFINITY,
                            backface: false,
                            sky: SkyAnimation::STILL,
                            floor_texels: None,
                        },
                        eye: terrain_tiles::eye_from(anchor, at),
                        depth_offset_steps: 1.0,
                        contour: 0.0,
                        ground: Some(TerrainGround {
                            image: Some(0),
                            albedo: [96, 92, 82],
                            texel_origin: [
                                (anchor[0] / span64).rem_euclid(1.0) as f32,
                                (anchor[2] / span64).rem_euclid(1.0) as f32,
                            ],
                            span,
                            floor_light,
                            dynamic,
                            centre: [0.0, 0.0],
                            half_extent: half,
                            steep: None,
                            steep_slopes: [0.1, 0.2],
                        }),
                    },
                    &tiles,
                ));
                device.frame_boundary();
                device.read_back().expect("a read-back").colour
            };
            let ground = ground_at(span, 1);
            let control = ground_at(span * 1.003, 2);
            let floor_pixels = stage.iter().filter(|c| c[..3] != background[..3]).count();
            // A pixel differs when a channel moves by more than `over`: a
            // texel picked otherwise under the nearest fetch, and under the
            // linear filter more than its blend's rounding on this noise.
            let over = if filter == TextureFilter::Nearest {
                0
            } else {
                8
            };
            let differ = |other: &[[u8; 4]], over: u8| {
                stage
                    .iter()
                    .zip(other)
                    .filter(|(a, b)| (0..3).any(|c| a[c].abs_diff(b[c]) > over))
                    .count()
            };
            let (drawn, any, missed) = (
                differ(&ground, over),
                differ(&ground, 0),
                differ(&control, over),
            );
            println!(
                "{filter:?}: the floor covers {floor_pixels} pixels; the flat ground differs from it at {drawn} by more than {over} a channel ({any} at all), the control at {missed}"
            );
            assert!(floor_pixels > 100_000, "{floor_pixels}");
            // Under two per cent: on this noise, a texel far off is picked
            // differently by a hair of `uv` (the stage interpolates the
            // floor's large texels across its fan; the ground reads them
            // off its anchor).
            assert!(drawn * 50 < floor_pixels, "{drawn} of {floor_pixels}");
            assert!(missed > 10 * drawn.max(100), "{missed} against {drawn}");
        }
    }

    /// **The drawn height is the simulation's**: over a made-up relief's
    /// level-0 tiles, at points swept densely across cells, their edges and
    /// their diagonals, the height the device's triangles give equals
    /// `mercs_sim::relief::ReliefTile::height_at` to the bit over a raised
    /// cell, and is zero over a flat one, where the simulation leaves the
    /// floor's.
    #[test]
    fn the_drawn_height_is_the_simulations() {
        use mercs_sim::relief::{ReliefTile, TILE_SIZE, TILE_STEP, TILE_VERTICES};
        let height = |x: f64, z: f64| {
            let h = (x * 0.000_37).sin() * 900.0 + (z * 0.000_81).cos() * 400.0 - 300.0;
            if h < 0.0 { 0.0 } else { h }
        };
        let (mut raised, mut flat) = (0, 0);
        for (tx, tz) in [(0i64, 0i64), (25, -4), (-3, 7), (-90, -61)] {
            let id = TileId { level: 0, tx, tz };
            let drawn = terrain_tiles::heights(id, height);
            let mut source = Vec::new();
            for j in 0..TILE_VERTICES as i64 {
                for i in 0..TILE_VERTICES as i64 {
                    source.push(height(
                        (tx * TILE_SIZE + i * TILE_STEP) as f64,
                        (tz * TILE_SIZE + j * TILE_STEP) as f64,
                    ));
                }
            }
            let tile = ReliefTile::new(&source);
            for k in 0..4_001 {
                let u = f64::from(k) / 4_000.0;
                let v = (f64::from(k) * 0.618_034).fract();
                let (x, z) = (
                    (tx * TILE_SIZE) as f64 + u * (TILE_SIZE as f64 - 1e-6),
                    (tz * TILE_SIZE) as f64 + v * (TILE_SIZE as f64 - 1e-6),
                );
                let drawn = drawn_height_in(id, &drawn, x, z);
                match tile.height_at(tx, tz, x, z) {
                    Some(simulated) => {
                        assert_eq!(drawn.to_bits(), simulated.to_bits(), "{tx},{tz} {x},{z}");
                        raised += 1;
                    }
                    None => {
                        assert_eq!(drawn, 0.0, "{tx},{tz} {x},{z}");
                        flat += 1;
                    }
                }
            }
        }
        assert!(
            raised > 1_000 && flat > 1_000,
            "{raised} raised, {flat} flat"
        );
    }
}
