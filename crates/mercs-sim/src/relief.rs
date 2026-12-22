//! **Ground detail in the simulation**: the relief as kind-5 polygons in fixed
//! tiles ([ADR 0048](../../../docs/decisions/0048-ground-relief.md), task G3
//! of the Enhanced world plan).
//!
//! **A departure, and an Enhanced rule.** The original's floor is one flat
//! plane at `y = 0` and the support query answers the compiled constant `0.0`
//! where nothing placed is under a point ([`crate::support`]). With the rule
//! on, a mission's ground carries the relief function's heights, and they
//! reach the simulation the way an authored terrain sheet does, as ordinary
//! polygons:
//!
//! - **the support** reads them through [`ReliefField`], so a Mech stands on
//!   them and a shot that has dropped under the test height lands on them;
//! - **the scenery** holds one [`Target`] per tile, a kind-5 candidate with
//!   its own box and sphere and its triangles in
//!   [`MissionRuntime::scenery_polygons`], contributing support, so a shot,
//!   the reticle ray, the AI's line of fire and the avoidance probes meet
//!   rising ground with the same `segment_hit` they meet a sheet with, and
//!   the walkable dismissal (`cos 40°`) lets an AI walk over it.
//!
//! **This crate never computes a height.** The function is
//! `mercs_terrain`'s, which the simulation does not depend on; the caller
//! that assembles the world hands the runtime a [`ReliefSource`] that gives a
//! tile's heights, and nothing else crosses.
//!
//! # Tiles, and why the order they are built in cannot matter
//!
//! A tile is [`TILE_SIZE`] square with a vertex every [`TILE_STEP`], at
//! integer world coordinates fixed by the tile's index alone, so its heights
//! depend only on where it is. Each cell is split along the diagonal from
//! its `+x` corner to its `+z` corner, the split `mercs_terrain`'s own cap
//! test measures and the drawn terrain (G4) must use. **A cell whose four
//! corners are all exactly zero contributes nothing**: there the ground is
//! the original's own, so a pit an authored sheet makes below the floor
//! plane, or the floor plane under a structure, is untouched.
//!
//! - **The support never depends on what was built before.** It asks
//!   [`ReliefField::height_at`], which builds a missing tile on the spot from
//!   the source (a cache, shared by every copy of the field).
//! - **The scenery is built as things come near**, which is the plan's
//!   "the first time any Mech, shot or AI ray comes near it". Every query a
//!   tick makes is preceded by an ensure that covers it: a ring round every
//!   actor (wider than its avoidance probe reaches) and every live shot at
//!   the start of the tick ([`MissionRuntime::ensure_relief_for_tick`]), and
//!   the tiles along each long ray before it is cast (the reticle's, an AI's
//!   aim ray, the convergence ray and the AI's two line-of-fire casts). A
//!   tile no query reaches cannot change an answer, so building more tiles
//!   than needed changes nothing; `mission_fight`'s eager-against-lazy test
//!   checks it over a whole fight.
//!
//! There is **no play-area edge**: anywhere a Mech walks, a tile is built.
//! A tile's scenery index is the order it was built in, which a replay
//! reproduces; nothing reads a relief target's index but to name it.

use std::collections::{BTreeSet, HashMap};
use std::sync::{Arc, Mutex};

use crate::mission_runtime::{MissionRuntime, SCENERY_TARGET_BASE};
use crate::movement::Vector3;
use crate::projectiles::{PolygonRange, Target};

/// The side of one tile, 64 m, as `mercs_terrain::relief::TILE_SIZE`
/// offers it (a test in `mercs-app` holds the two equal).
pub const TILE_SIZE: i64 = 6_400;
/// The spacing of a tile's vertices, 4 m.
pub const TILE_STEP: i64 = 400;
/// Cells along one side of a tile.
pub const TILE_CELLS: usize = (TILE_SIZE / TILE_STEP) as usize;
/// Vertices along one side of a tile, both edges included.
pub const TILE_VERTICES: usize = TILE_CELLS + 1;

/// **The relief's heights, as the simulation sees them**: one tile at a
/// time. Implemented over `mercs_terrain::Relief` by the world's assembly.
pub trait ReliefSource: Send + Sync {
    /// Tile `(tx, tz)`'s vertex heights in world units above the floor
    /// plane, row by row along `z`, each row along `x`: [`TILE_VERTICES`]²
    /// values. Vertex `(i, j)` stands at
    /// `(tx·TILE_SIZE + i·TILE_STEP, tz·TILE_SIZE + j·TILE_STEP)`.
    fn tile_heights(&self, tx: i64, tz: i64) -> Vec<f64>;

    /// No height is further than this from the floor plane, in world units:
    /// the amplitude in force.
    fn bound(&self) -> f64;

    /// **The water's surface over `(x, z)`**, world units above the floor
    /// plane, where a river or a lake stands there (item 11, recipe 7);
    /// `None` elsewhere, and from every source without water.
    fn water(&self, x: f64, z: f64) -> Option<f64> {
        let _ = (x, z);
        None
    }

    /// **The nearest point standing in water within `reach` of `(x, z)`**
    /// (item 11: where a hot AI Mech walks to cool), `[x, z]`; `None`
    /// where there is none, and from every source without water.
    fn water_near(&self, x: f64, z: f64, reach: f64) -> Option<[f64; 2]> {
        let _ = (x, z, reach);
        None
    }
}

/// The tile a world point lies in.
#[must_use]
pub fn tile_of(x: f64, z: f64) -> (i64, i64) {
    (
        (x / TILE_SIZE as f64).floor() as i64,
        (z / TILE_SIZE as f64).floor() as i64,
    )
}

/// One tile's heights, as `f32`, the simulation's own precision.
#[derive(Debug, Clone, PartialEq)]
pub struct ReliefTile {
    heights: Vec<f32>,
    /// Cells with a corner off the floor plane: the ones that contribute.
    cells: usize,
}

impl ReliefTile {
    /// From the source's heights.
    ///
    /// # Panics
    ///
    /// When the source gives other than [`TILE_VERTICES`]² heights.
    #[must_use]
    pub fn new(heights: &[f64]) -> Self {
        assert_eq!(
            heights.len(),
            TILE_VERTICES * TILE_VERTICES,
            "a relief tile has {TILE_VERTICES}² heights"
        );
        #[allow(clippy::cast_possible_truncation)]
        let heights: Vec<f32> = heights.iter().map(|h| *h as f32).collect();
        let mut tile = Self { heights, cells: 0 };
        tile.cells = (0..TILE_CELLS)
            .flat_map(|j| (0..TILE_CELLS).map(move |i| (i, j)))
            .filter(|(i, j)| !tile.cell_is_flat(*i, *j))
            .count();
        tile
    }

    /// The height of vertex `(i, j)`.
    #[must_use]
    pub fn height(&self, i: usize, j: usize) -> f32 {
        self.heights[j * TILE_VERTICES + i]
    }

    /// Whether cell `(i, j)`'s four corners are all exactly on the floor
    /// plane, so that it contributes nothing.
    #[must_use]
    pub fn cell_is_flat(&self, i: usize, j: usize) -> bool {
        self.height(i, j) == 0.0
            && self.height(i + 1, j) == 0.0
            && self.height(i, j + 1) == 0.0
            && self.height(i + 1, j + 1) == 0.0
    }

    /// How many of its cells contribute.
    #[must_use]
    pub fn cells(&self) -> usize {
        self.cells
    }

    /// The surface over `(x, z)`, which must lie in tile `(tx, tz)`, or
    /// `None` over a flat cell.
    ///
    /// Each cell is two triangles split along the diagonal from vertex
    /// `(i + 1, j)` to `(i, j + 1)`, and the point is interpolated on the one
    /// it lies in, so every point of the tile falls in exactly one and two
    /// triangles agree along the edge they share: no crack for a foot to fall
    /// through. In `f64`, from the tile's own corner, so a point far from the
    /// origin loses nothing.
    #[must_use]
    pub fn height_at(&self, tx: i64, tz: i64, x: f64, z: f64) -> Option<f32> {
        let (i, j, fx, fz) = self.cell_at(tx, tz, x, z)?;
        let h = |i: usize, j: usize| f64::from(self.height(i, j));
        let height = if fx + fz <= 1.0 {
            let a = h(i, j);
            a + (h(i + 1, j) - a) * fx + (h(i, j + 1) - a) * fz
        } else {
            let d = h(i + 1, j + 1);
            d + (h(i, j + 1) - d) * (1.0 - fx) + (h(i + 1, j) - d) * (1.0 - fz)
        };
        #[allow(clippy::cast_possible_truncation)]
        Some(height as f32)
    }

    /// The cell `(x, z)` lies in, and where in it, `0..1` each way, or
    /// `None` over a flat cell: what [`Self::height_at`] and
    /// [`Self::normal_at`] both read, so they take the same triangle.
    fn cell_at(&self, tx: i64, tz: i64, x: f64, z: f64) -> Option<(usize, usize, f64, f64)> {
        let step = TILE_STEP as f64;
        let local_x = x - (tx * TILE_SIZE) as f64;
        let local_z = z - (tz * TILE_SIZE) as f64;
        let cell = |local: f64| -> usize {
            let index = (local / step).floor();
            if index.is_nan() || index < 0.0 {
                0
            } else {
                #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                let index = index as usize;
                index.min(TILE_CELLS - 1)
            }
        };
        let (i, j) = (cell(local_x), cell(local_z));
        if self.cell_is_flat(i, j) {
            return None;
        }
        let fx = (local_x - i as f64 * step) / step;
        let fz = (local_z - j as f64 * step) / step;
        Some((i, j, fx, fz))
    }

    /// **The unit normal of the triangle [`Self::height_at`] interpolates
    /// on** at `(x, z)`, up (`y` positive), or `None` over a flat cell (ADR
    /// 0174: the slope the drive feels).
    #[must_use]
    pub fn normal_at(&self, tx: i64, tz: i64, x: f64, z: f64) -> Option<Vector3> {
        let (i, j, fx, fz) = self.cell_at(tx, tz, x, z)?;
        let step = TILE_STEP as f64;
        let h = |i: usize, j: usize| f64::from(self.height(i, j));
        // The height's rise a unit along `x` and along `z` on the triangle.
        let (along_x, along_z) = if fx + fz <= 1.0 {
            let a = h(i, j);
            ((h(i + 1, j) - a) / step, (h(i, j + 1) - a) / step)
        } else {
            let d = h(i + 1, j + 1);
            ((d - h(i, j + 1)) / step, (d - h(i + 1, j)) / step)
        };
        let length = (along_x * along_x + 1.0 + along_z * along_z).sqrt();
        #[allow(clippy::cast_possible_truncation)]
        Some(Vector3 {
            x: (-along_x / length) as f32,
            y: (1.0 / length) as f32,
            z: (-along_z / length) as f32,
        })
    }

    /// Every contributing cell's two triangles, in world space, each wound
    /// so that its face points up (`projectiles::winding_normal` gives `+y`):
    /// a shot meets the ground from above, and from underneath it is not
    /// there, as for any polygon in the game.
    #[must_use]
    pub fn triangles(&self, tx: i64, tz: i64) -> Vec<[Vector3; 3]> {
        let mut triangles = Vec::with_capacity(self.cells * 2);
        #[allow(clippy::cast_precision_loss)]
        let vertex = |i: usize, j: usize| Vector3 {
            x: (tx * TILE_SIZE + i as i64 * TILE_STEP) as f32,
            y: self.height(i, j),
            z: (tz * TILE_SIZE + j as i64 * TILE_STEP) as f32,
        };
        for j in 0..TILE_CELLS {
            for i in 0..TILE_CELLS {
                if self.cell_is_flat(i, j) {
                    continue;
                }
                let (a, b, c, d) = (
                    vertex(i, j),
                    vertex(i + 1, j),
                    vertex(i, j + 1),
                    vertex(i + 1, j + 1),
                );
                triangles.push([a, c, b]);
                triangles.push([b, c, d]);
            }
        }
        triangles
    }
}

/// Every tile built so far, by its index, shared by every copy of a field.
type TileCache = Arc<Mutex<HashMap<(i64, i64), Arc<ReliefTile>>>>;

/// **The relief the support reads**: the source, and every tile built from
/// it so far. Cloning shares the cache, which is safe because a tile is a
/// pure function of where it is.
#[derive(Clone)]
pub struct ReliefField {
    source: Arc<dyn ReliefSource>,
    tiles: TileCache,
    bound: f32,
}

impl ReliefField {
    #[must_use]
    pub fn new(source: Arc<dyn ReliefSource>) -> Self {
        #[allow(clippy::cast_possible_truncation)]
        let bound = source.bound() as f32;
        Self {
            source,
            tiles: Arc::new(Mutex::new(HashMap::new())),
            bound,
        }
    }

    /// **The water's surface over `(x, z)`** (item 11): the source's, at
    /// the simulation's precision.
    #[must_use]
    pub fn water(&self, x: f32, z: f32) -> Option<f32> {
        #[allow(clippy::cast_possible_truncation)]
        self.source
            .water(f64::from(x), f64::from(z))
            .map(|level| level as f32)
    }

    /// **The nearest point in water within `reach` of `(x, z)`** (item 11):
    /// the source's, at the simulation's precision.
    #[must_use]
    pub fn water_near(&self, x: f32, z: f32, reach: f32) -> Option<[f32; 2]> {
        #[allow(clippy::cast_possible_truncation)]
        self.source
            .water_near(f64::from(x), f64::from(z), f64::from(reach))
            .map(|p| [p[0] as f32, p[1] as f32])
    }

    /// Tile `(tx, tz)`, built now if it has not been.
    ///
    /// **Built outside the cache's lock** (2026-10-12), which is held only to
    /// look a tile up and to put one in: a tile is a pure function of where
    /// it is, so another thread building the same tile meanwhile builds the
    /// same one, and the first put in is kept. So a thread building ahead
    /// ([`Self::build_ahead`]) never holds up the simulation's queries.
    #[must_use]
    pub fn tile(&self, tx: i64, tz: i64) -> Arc<ReliefTile> {
        if let Some(tile) = self.cache().get(&(tx, tz)) {
            return Arc::clone(tile);
        }
        let built = Arc::new(ReliefTile::new(&self.source.tile_heights(tx, tz)));
        Arc::clone(self.cache().entry((tx, tz)).or_insert(built))
    }

    /// **Build every tile of `tiles` not yet built**, in its order, until
    /// `stop` says to: for a thread ahead of the simulation, which then finds
    /// them built. Changes no answer, only when a tile is made. Returns how
    /// many it built.
    pub fn build_ahead(
        &self,
        tiles: impl IntoIterator<Item = (i64, i64)>,
        stop: &dyn Fn() -> bool,
    ) -> usize {
        let mut built = 0;
        for (tx, tz) in tiles {
            if stop() {
                break;
            }
            if self.cache().contains_key(&(tx, tz)) {
                continue;
            }
            let _ = self.tile(tx, tz);
            built += 1;
        }
        built
    }

    fn cache(&self) -> std::sync::MutexGuard<'_, HashMap<(i64, i64), Arc<ReliefTile>>> {
        self.tiles
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// The relief's surface over `(x, z)`, or `None` where its cell is flat.
    #[must_use]
    pub fn height_at(&self, x: f32, z: f32) -> Option<f32> {
        let (x, z) = (f64::from(x), f64::from(z));
        let (tx, tz) = tile_of(x, z);
        self.tile(tx, tz).height_at(tx, tz, x, z)
    }

    /// The unit normal of the relief's triangle over `(x, z)`, up, or `None`
    /// where its cell is flat: [`ReliefTile::normal_at`].
    #[must_use]
    pub fn normal_at(&self, x: f32, z: f32) -> Option<Vector3> {
        let (x, z) = (f64::from(x), f64::from(z));
        let (tx, tz) = tile_of(x, z);
        self.tile(tx, tz).normal_at(tx, tz, x, z)
    }

    /// No height is further than this from the floor plane.
    #[must_use]
    pub fn bound(&self) -> f32 {
        self.bound
    }

    /// How many tiles have been built.
    #[must_use]
    pub fn tiles_built(&self) -> usize {
        self.cache().len()
    }
}

impl std::fmt::Debug for ReliefField {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ReliefField")
            .field("bound", &self.bound)
            .field("tiles_built", &self.tiles_built())
            .finish_non_exhaustive()
    }
}

/// Two fields are the same field when they share one cache.
impl PartialEq for ReliefField {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.tiles, &other.tiles)
    }
}

/// **The relief's targets in the scenery**: which tiles have one, and
/// where.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ReliefScenery {
    /// Every tile ensured so far, with its target's index in
    /// [`MissionRuntime::scenery`], or `None` for a tile whose every cell is
    /// flat, which has none.
    targets: HashMap<(i64, i64), Option<usize>>,
    /// The scenery indices that are relief targets.
    indices: std::collections::HashSet<usize>,
    /// The triangles pushed into [`MissionRuntime::scenery_polygons`].
    pub triangles: usize,
}

impl ReliefScenery {
    /// How many tiles have been ensured, and how many of them hold a target.
    #[must_use]
    pub fn counts(&self) -> (usize, usize) {
        (
            self.targets.len(),
            self.targets.values().filter(|t| t.is_some()).count(),
        )
    }

    /// Whether tile `(tx, tz)` has been ensured.
    #[must_use]
    pub fn has(&self, tx: i64, tz: i64) -> bool {
        self.targets.contains_key(&(tx, tz))
    }

    /// Whether the scenery's `index` is a relief tile's target.
    #[must_use]
    pub fn is_relief(&self, index: usize) -> bool {
        self.indices.contains(&index)
    }
}

/// How far round an actor its tiles are ensured beyond the reach of its
/// avoidance probe: one tile, which also covers its swept step, its
/// muzzles and the first tick of every shot it fires.
const ACTOR_MARGIN: f32 = TILE_SIZE as f32;
/// How much faster than it moves at the tick's start an actor's probe is
/// taken to reach, against its speed changing within the tick.
const PROBE_SPEED_MARGIN: f32 = 1.5;
/// **The triangles the scenery's list is given room for** when its first
/// tile is ensured (65 MB of address space, used only as tiles are built).
/// The list grew by doubling, and the doubling copies all of it inside one
/// step: 1.18 million triangles nineteen seconds into sig2scn1, 50 to 60 ms
/// on a phone. That flight adds 600,000 to 1.8 million in its seventy
/// seconds.
const RELIEF_ROOM: usize = 1_800_000;

impl MissionRuntime {
    /// **Put the relief under this mission**: its support reads it from now
    /// on, and its scenery is built as things come near. Only while
    /// [`crate::mission_runtime::StandIns::ground_relief`] is on; otherwise
    /// nothing changes and this returns `false`.
    pub fn install_relief(&mut self, source: Arc<dyn ReliefSource>) -> bool {
        if !self.stand_ins().ground_relief {
            return false;
        }
        self.support.set_relief(Some(ReliefField::new(source)));
        self.relief = Some(ReliefScenery::default());
        true
    }

    /// Whether the relief is under this mission.
    #[must_use]
    pub fn relief_active(&self) -> bool {
        self.stand_ins().ground_relief && self.relief.is_some() && self.support.relief().is_some()
    }

    /// **Every tile a tick's queries can reach near the things that make
    /// them**, built before the tick runs: a ring round each actor wider
    /// than its avoidance probe, and one round each live shot. The long rays
    /// ensure their own ([`Self::ensure_relief_along`]).
    pub(crate) fn ensure_relief_for_tick(&mut self) {
        if !self.relief_active() {
            return;
        }
        let mut wanted = BTreeSet::new();
        let mut near = |position: Vector3, radius: f32| {
            tiles_within(position.x, position.z, radius, &mut wanted);
        };
        let reach = |mech: &crate::mech::MechState| {
            let (vx, vz) = (mech.motion_x.velocity, mech.motion_z.velocity);
            let speed = (vx * vx + vz * vz).sqrt() * PROBE_SPEED_MARGIN;
            let probe = crate::steering::classic_probe_length(crate::steering::classic_lookahead(
                speed,
                crate::steering::PRIMARY_MOBILITY_CLASS,
            ));
            probe.max(0.0) + ACTOR_MARGIN
        };
        for pilot in &self.pilots {
            near(pilot.mech.position, reach(&pilot.mech));
        }
        for actor in &self.ai {
            near(actor.mech.position, reach(&actor.mech));
        }
        for placed in &self.actors {
            near(
                Vector3 {
                    x: placed.x,
                    y: placed.y,
                    z: placed.z,
                },
                ACTOR_MARGIN,
            );
        }
        for shot in self.projectiles.iter() {
            near(shot.position, ACTOR_MARGIN);
        }
        self.ensure_relief_tiles(wanted);
    }

    /// **The tiles a ray from `from` to `to` can meet**, built before it is
    /// cast: every tile within one of the part of the segment that lies
    /// within the relief's bound of the floor plane. A ray that never comes
    /// that low meets no relief and builds nothing.
    pub(crate) fn ensure_relief_along(&mut self, from: Vector3, to: Vector3) {
        if !self.relief_active() {
            return;
        }
        let Some(bound) = self.support.relief().map(ReliefField::bound) else {
            return;
        };
        let Some((from, to)) = clip_to_band(from, to, bound + 1.0) else {
            return;
        };
        let mut wanted = BTreeSet::new();
        let (dx, dz) = (f64::from(to.x - from.x), f64::from(to.z - from.z));
        let length = (dx * dx + dz * dz).sqrt();
        // Every half tile along it, and the tiles round each sample: a
        // segment crossing a tile passes within half a tile of a sample, so
        // that tile is a neighbour of the sample's.
        let steps = (length / (TILE_SIZE as f64 / 2.0)).ceil().max(1.0);
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let count = steps as usize;
        for k in 0..=count {
            let t = k as f64 / steps;
            let x = f64::from(from.x) + dx * t;
            let z = f64::from(from.z) + dz * t;
            let (tx, tz) = tile_of(x, z);
            for oz in -1..=1 {
                for ox in -1..=1 {
                    wanted.insert((tx + ox, tz + oz));
                }
            }
        }
        self.ensure_relief_tiles(wanted);
    }

    /// **Build the relief's targets over the square of half side `radius`
    /// round `centre` now**, ahead of anything coming near it. It changes no
    /// answer the simulation gives, only how early the tiles exist, which is
    /// what `mission_fight` checks it by: a fight with the tiles built ahead
    /// matches one with them built as things come near.
    pub fn build_relief_ahead(&mut self, centre: Vector3, radius: f32) {
        if !self.relief_active() {
            return;
        }
        let mut wanted = BTreeSet::new();
        tiles_within(centre.x, centre.z, radius, &mut wanted);
        self.ensure_relief_tiles(wanted);
    }

    /// Build the scenery's target for every tile in `wanted` not yet built,
    /// in the order of their indices.
    fn ensure_relief_tiles(&mut self, wanted: BTreeSet<(i64, i64)>) {
        let Some(field) = self.support.relief().cloned() else {
            return;
        };
        let Some(scenery) = self.relief.as_mut() else {
            return;
        };
        if scenery.targets.is_empty() {
            self.scenery_polygons.reserve(RELIEF_ROOM);
        }
        for (tx, tz) in wanted {
            if scenery.has(tx, tz) {
                continue;
            }
            let tile = field.tile(tx, tz);
            let triangles = tile.triangles(tx, tz);
            if triangles.is_empty() {
                scenery.targets.insert((tx, tz), None);
                continue;
            }
            let start = self.scenery_polygons.len();
            let index = self.scenery.len();
            let mut min = triangles[0][0];
            let mut max = min;
            for vertex in triangles.iter().flatten() {
                min.x = min.x.min(vertex.x);
                min.y = min.y.min(vertex.y);
                min.z = min.z.min(vertex.z);
                max.x = max.x.max(vertex.x);
                max.y = max.y.max(vertex.y);
                max.z = max.z.max(vertex.z);
            }
            // A box with no height would let a level segment through its
            // slab test edge-on; a unit either way keeps it a volume.
            min.y -= 1.0;
            max.y += 1.0;
            let half = Vector3 {
                x: (max.x - min.x) * 0.5,
                y: (max.y - min.y) * 0.5,
                z: (max.z - min.z) * 0.5,
            };
            let centre = Vector3 {
                x: min.x + half.x,
                y: min.y + half.y,
                z: min.z + half.z,
            };
            #[allow(clippy::cast_possible_truncation)]
            let actor = SCENERY_TARGET_BASE + index as u32;
            scenery.triangles += triangles.len();
            #[allow(clippy::cast_possible_truncation)]
            let range = PolygonRange {
                start: start as u32,
                count: triangles.len() as u32,
            };
            self.scenery_polygons.extend(triangles);
            self.scenery.push(Target {
                min,
                max,
                polygons: Some(range),
                // A kind-5 candidate: what the support query walks, and what
                // the avoidance pass dismisses where it is walkable.
                contributes_support: true,
                ..Target::boxed(actor, centre, half)
            });
            // **No static stands behind the ground**: it takes no damage and
            // the reticle names nothing on it. Kept parallel only where the
            // caller made the join.
            if self.scenery_statics.len() == index {
                self.scenery_statics.push(None);
            }
            scenery.targets.insert((tx, tz), Some(index));
            scenery.indices.insert(index);
        }
    }

    /// Whether the ground relief is raised under `at`: its cell there is not
    /// flat, so a shot that died on the ground there died on the relief.
    #[must_use]
    pub fn relief_under(&self, at: Vector3) -> bool {
        self.relief_active()
            && self
                .support
                .relief()
                .is_some_and(|field| field.height_at(at.x, at.z).is_some())
    }

    /// The relief's census for a log: tiles the support has built, tiles the
    /// scenery has ensured and how many hold a target, and their triangles.
    #[must_use]
    pub fn relief_census(&self) -> Option<(usize, usize, usize, usize)> {
        let field = self.support.relief()?;
        let scenery = self.relief.as_ref()?;
        let (ensured, targets) = scenery.counts();
        Some((field.tiles_built(), ensured, targets, scenery.triangles))
    }
}

/// Every tile that overlaps the square of half side `radius` round `(x, z)`.
fn tiles_within(x: f32, z: f32, radius: f32, wanted: &mut BTreeSet<(i64, i64)>) {
    let (x, z, radius) = (f64::from(x), f64::from(z), f64::from(radius));
    if !(x.is_finite() && z.is_finite() && radius.is_finite()) {
        return;
    }
    let (low_x, low_z) = tile_of(x - radius, z - radius);
    let (high_x, high_z) = tile_of(x + radius, z + radius);
    for tz in low_z..=high_z {
        for tx in low_x..=high_x {
            wanted.insert((tx, tz));
        }
    }
}

/// The part of the segment with `|y| <= bound`, or `None` when it has
/// none.
fn clip_to_band(from: Vector3, to: Vector3, bound: f32) -> Option<(Vector3, Vector3)> {
    if !(from.x.is_finite()
        && from.y.is_finite()
        && from.z.is_finite()
        && to.x.is_finite()
        && to.y.is_finite()
        && to.z.is_finite())
    {
        return None;
    }
    let dy = to.y - from.y;
    let (mut low, mut high) = (0.0f32, 1.0f32);
    if dy == 0.0 {
        if from.y.abs() > bound {
            return None;
        }
    } else {
        let a = (-bound - from.y) / dy;
        let b = (bound - from.y) / dy;
        low = low.max(a.min(b));
        high = high.min(a.max(b));
        if low > high {
            return None;
        }
    }
    let at = |t: f32| Vector3 {
        x: from.x + (to.x - from.x) * t,
        y: from.y + dy * t,
        z: from.z + (to.z - from.z) * t,
    };
    Some((at(low), at(high)))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A made-up relief: a ramp along `x` inside one square, flat outside.
    struct Ramp;

    impl ReliefSource for Ramp {
        fn tile_heights(&self, tx: i64, tz: i64) -> Vec<f64> {
            let mut heights = Vec::new();
            for j in 0..TILE_VERTICES as i64 {
                for i in 0..TILE_VERTICES as i64 {
                    let x = tx * TILE_SIZE + i * TILE_STEP;
                    let z = tz * TILE_SIZE + j * TILE_STEP;
                    let inside = (0..=12_800).contains(&x) && (0..=12_800).contains(&z);
                    #[allow(clippy::cast_precision_loss)]
                    heights.push(if inside { x as f64 * 0.25 } else { 0.0 });
                }
            }
            heights
        }

        fn bound(&self) -> f64 {
            3_200.0
        }
    }

    /// **Built ahead on another thread, a tile is the one built on demand**
    /// (2026-10-12): a thread builds a block of tiles while this one queries
    /// the same block through a copy of the field; every height answers as a
    /// fresh field's, to the bit, and the thread built some of them first.
    #[test]
    fn tiles_built_ahead_on_another_thread_answer_as_on_demand() {
        let shared = ReliefField::new(Arc::new(Ramp));
        let fresh = ReliefField::new(Arc::new(Ramp));
        let block: Vec<(i64, i64)> = (-2..4)
            .flat_map(|tz| (-2..4).map(move |tx| (tx, tz)))
            .collect();
        let ahead = shared.clone();
        let wanted = block.clone();
        let builder = std::thread::spawn(move || ahead.build_ahead(wanted, &|| false));
        for k in 0..4_000 {
            let x = (k % 97) as f32 * 131.0 - 12_000.0;
            let z = (k % 89) as f32 * 149.0 - 12_000.0;
            assert_eq!(
                shared.height_at(x, z).map(f32::to_bits),
                fresh.height_at(x, z).map(f32::to_bits),
                "({x}, {z})"
            );
        }
        builder.join().expect("the thread finishes");
        assert!(
            shared.tiles_built() >= block.len(),
            "every tile asked is built"
        );
        // A stop that says yes at once builds nothing.
        let stopped = ReliefField::new(Arc::new(Ramp));
        assert_eq!(stopped.build_ahead(block.clone(), &|| true), 0);
        assert_eq!(stopped.tiles_built(), 0);
    }

    #[test]
    fn a_tile_interpolates_its_triangles_and_skips_flat_cells() {
        let field = ReliefField::new(Arc::new(Ramp));
        // On the ramp: a quarter of x.
        let h = field.height_at(1_000.0, 500.0).unwrap();
        assert!((h - 250.0).abs() < 1e-3, "{h}");
        // Far from it, flat cells: nothing.
        assert_eq!(field.height_at(-50_000.0, 70_000.0), None);
        // Points on cell edges and on the diagonal answer, and agree with
        // the plane: no cracks anywhere in a dense sweep.
        for k in 0..=2_000 {
            let x = k as f32 * 6.4;
            let z = (k * 7 % 2_000) as f32 * 6.4;
            let h = field.height_at(x, z).expect("on the ramp");
            assert!((h - x * 0.25).abs() < 0.05, "{x},{z}: {h}");
        }
    }

    #[test]
    fn triangles_face_up_and_cover_only_raised_cells() {
        let field = ReliefField::new(Arc::new(Ramp));
        let tile = field.tile(0, 0);
        assert_eq!(tile.cells(), TILE_CELLS * TILE_CELLS);
        let triangles = tile.triangles(0, 0);
        assert_eq!(triangles.len(), tile.cells() * 2);
        // The ramp's far edge: only the cells touching x = 12,800 are raised.
        assert_eq!(field.tile(2, 0).cells(), TILE_CELLS);
        for [a, b, c] in &triangles {
            let up = (b.z - a.z) * (c.x - a.x) - (b.x - a.x) * (c.z - a.z);
            assert!(up > 0.0, "a triangle faces down: {a:?} {b:?} {c:?}");
        }
        assert!(field.tile(10, 10).triangles(10, 10).is_empty());
    }

    #[test]
    fn a_ray_above_the_band_builds_nothing_and_one_through_it_is_clipped() {
        let above = clip_to_band(
            Vector3 {
                x: 0.0,
                y: 5_000.0,
                z: 0.0,
            },
            Vector3 {
                x: 100_000.0,
                y: 4_000.0,
                z: 0.0,
            },
            3_200.0,
        );
        assert_eq!(above, None);
        let (from, to) = clip_to_band(
            Vector3 {
                x: 0.0,
                y: 10_000.0,
                z: 0.0,
            },
            Vector3 {
                x: 100_000.0,
                y: -10_000.0,
                z: 0.0,
            },
            2_000.0,
        )
        .unwrap();
        assert!((from.x - 40_000.0).abs() < 1.0 && (to.x - 60_000.0).abs() < 1.0);
    }

    /// A made-up relief with a different slope in every cell.
    struct Bumps;

    impl ReliefSource for Bumps {
        fn tile_heights(&self, tx: i64, tz: i64) -> Vec<f64> {
            let mut heights = Vec::new();
            for j in 0..TILE_VERTICES as i64 {
                for i in 0..TILE_VERTICES as i64 {
                    #[allow(clippy::cast_precision_loss)]
                    let (x, z) = (
                        (tx * TILE_SIZE + i * TILE_STEP) as f64,
                        (tz * TILE_SIZE + j * TILE_STEP) as f64,
                    );
                    heights.push(300.0 * (x / 900.0).sin() + 200.0 * (z / 1_300.0).cos() + 250.0);
                }
            }
            heights
        }

        fn bound(&self) -> f64 {
            1_000.0
        }
    }

    /// **The normal is the slope its triangle's heights rise by** (ADR
    /// 0174): at each triangle's middle, in every cell of a few tiles, the
    /// unit normal faces up and its run over rise is the height's own rise
    /// a unit each way, read from [`ReliefField::height_at`] a unit either
    /// side inside the same triangle; and a plane's (the ramp's) is the
    /// plane's.
    #[test]
    fn a_triangles_normal_is_the_slope_its_heights_rise_by() {
        let field = ReliefField::new(Arc::new(Bumps));
        let step = TILE_STEP as f32;
        let mut checked = 0;
        for tz in -1..2_i64 {
            for tx in -1..2_i64 {
                for j in 0..TILE_CELLS {
                    for i in 0..TILE_CELLS {
                        for middle in [1.0 / 3.0, 2.0 / 3.0] {
                            #[allow(clippy::cast_precision_loss)]
                            let (x, z) = (
                                (tx * TILE_SIZE) as f32 + (i as f32 + middle) * step,
                                (tz * TILE_SIZE) as f32 + (j as f32 + middle) * step,
                            );
                            let n = field.normal_at(x, z).expect("no flat cell");
                            let length = (n.x * n.x + n.y * n.y + n.z * n.z).sqrt();
                            assert!((length - 1.0).abs() < 1e-5 && n.y > 0.0, "{n:?}");
                            let h = |x: f32, z: f32| field.height_at(x, z).unwrap();
                            let rise_x = (h(x + 1.0, z) - h(x - 1.0, z)) / 2.0;
                            let rise_z = (h(x, z + 1.0) - h(x, z - 1.0)) / 2.0;
                            assert!(
                                (-n.x / n.y - rise_x).abs() < 2e-3,
                                "{x} {z}: {n:?} {rise_x}"
                            );
                            assert!(
                                (-n.z / n.y - rise_z).abs() < 2e-3,
                                "{x} {z}: {n:?} {rise_z}"
                            );
                            checked += 1;
                        }
                    }
                }
            }
        }
        assert_eq!(checked, 9 * TILE_CELLS * TILE_CELLS * 2);
        let ramp = ReliefField::new(Arc::new(Ramp));
        let n = ramp.normal_at(5_000.0, 3_000.0).unwrap();
        assert!((-n.x / n.y - 0.25).abs() < 1e-6 && n.z == 0.0, "{n:?}");
        assert_eq!(ramp.normal_at(-5_000.0, 3_000.0), None, "a flat cell");
    }

    #[test]
    fn the_tiles_within_a_square_are_every_one_it_overlaps() {
        let mut wanted = BTreeSet::new();
        tiles_within(100.0, -100.0, 6_400.0, &mut wanted);
        assert_eq!(wanted.len(), 9);
        assert!(wanted.contains(&(-1, -2)) && wanted.contains(&(1, 0)));
    }
}
