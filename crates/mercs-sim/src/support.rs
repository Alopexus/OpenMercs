//! What surface is under a position.
//!
//! **The engine has no heightfield, and that is the first thing to know.** The
//! drawn ground is a single flat quad at world `Y = 0`, rebuilt each frame and
//! recentred on the camera; there is no elevation grid, no terrain mesh and no
//! heightmap anywhere in the module or in the archive. Elevation comes **only**
//! from placed world objects. See
//! `docs/formats/environment-parameters.md`, which says so at the top and asks a
//! future contributor not to add a heightfield on the assumption that one was
//! merely not found.
//!
//! So the support query is a scene-graph walk, and it is recovered:
//!
//! ```text
//! gather the nodes near the position
//! for each, dispatch on its node kind:
//!     kind 5  a per-polygon descent, giving the surface it lands on
//!     kind 0  the top of the node's axis-aligned box
//!     other   nothing
//! keep the greatest candidate within a ±1000 vertical band of the query
//! with no candidate, return the compiled constant 0.0
//! ```
//!
//! Three parts of that carry more weight than they look.
//!
//! **The `0.0` is not an error value.** It is exactly the plane the renderer
//! draws, so the walked ground and the drawn ground are the same surface at the
//! same height by construction. A reimplementation that returned `-inf`, or that
//! left an actor where it was, would be inventing a case the original does not
//! have.
//!
//! **The band is what stops a Mech being lifted onto a roof it is nowhere near.**
//! A candidate more than 1,000 units — ten metres — above or below the query is
//! not a surface this position is standing on. It is also what lets a Mech fall
//! *onto* a building: nothing is in band at first, so the support is the ground
//! plane and gravity keeps working, and the roof becomes a candidate only once
//! the Mech is within ten metres of it.
//!
//! **Most placed geometry contributes nothing.** Of the archive's 18,903
//! placements, 1,626 are kind 0 and 2,297 are kind 5; the remaining 14,980 —
//! including all 13,692 that reach kind 4 through the loader's clamp — are not
//! candidates at all. A world is mostly scenery you walk through the *base* of,
//! standing on the flat plane. That is a much smaller set than "the geometry the
//! renderer draws", and treating the two as one is the error this module exists
//! to prevent.
//!
//! # What is deliberately not reproduced
//!
//! The original gathers candidates from **at most four cells of a 12 × 12 spatial
//! grid**, and a node outside those cells is absent from that query rather than
//! absent from the world. The grid's cell size in world units is an open item in
//! [the runtime scene graph](../../../docs/reverse-engineering/scene-graph.md),
//! so reproducing the gather would mean inventing an extent.
//!
//! This walks every candidate instead, which is a **superset** of the original's
//! gather and can therefore only find a surface the original would have missed,
//! never miss one it would have found. For a containment query that difference is
//! small — a node whose footprint covers the position is in the neighbourhood the
//! position maps to unless it is enormous — but it is a difference, and it is
//! recorded here rather than left for someone to discover as a divergence.

use crate::movement::Vector3;

/// How far above or below the query a candidate may lie and still be a surface
/// this position is standing on.
///
/// Ten metres against a Mech eleven and a half metres tall.
pub const SUPPORT_BAND: f32 = 1000.0;

/// The height with no candidate under it: the plane the renderer draws.
pub const GROUND_PLANE: f32 = 0.0;

/// A kind-`0` node's contribution: the top of its axis-aligned box.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SupportBox {
    pub min_x: f32,
    pub max_x: f32,
    pub min_z: f32,
    pub max_z: f32,
    /// The top of the box, which is the whole of what the dispatch reads. The
    /// other five faces are not candidates.
    pub top: f32,
}

impl SupportBox {
    #[must_use]
    pub fn contains(&self, x: f32, z: f32) -> bool {
        x >= self.min_x && x <= self.max_x && z >= self.min_z && z <= self.max_z
    }
}

/// Everything under a mission that an actor can stand on.
///
/// Empty is the ordinary case rather than a degenerate one: a caller with no
/// scene — a unit test, the soak's synthetic world — gets the flat plane at
/// `Y = 0`, which is exactly what the original answers when its own walk finds
/// nothing.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SupportSurface {
    /// Kind-`0` nodes, as boxes.
    boxes: Vec<SupportBox>,
    /// Kind-`5` nodes, as the polygons the descent would land on.
    polygons: Vec<[Vector3; 3]>,
    /// Which candidates a cell can be over. See [`SupportIndex`].
    index: SupportIndex,
    /// **The surfaces a path task is moving**, replaced wherever they are now
    /// on every tick that moves them ([`Self::set_moving`]). Outside the index,
    /// which is built once, and walked whole by every query: there are a
    /// handful of them.
    moving_boxes: Vec<SupportBox>,
    moving_polygons: Vec<[Vector3; 3]>,
    /// **The ground relief, under the Enhanced rule only** (ADR 0048): one
    /// more kind-5 candidate under every point, the relief's surface where
    /// its cell is raised, built from the function on demand. `None`, the
    /// original's flat floor, everywhere else and always under Classic. See
    /// [`crate::relief`].
    relief: Option<crate::relief::ReliefField>,
    /// **Whether a polygon holds an actor up only where its plane faces
    /// up** (wave 5's W15, `RULE` version 55, a placeholder; both presets).
    /// Both builds' descent for a polygon node skips a face whose normal's
    /// `y` is not above zero (16-bit `0x1001AED5`-`0x1001AEE6`, 8-bit
    /// `0x1001321D`-`0x10013222`), so an overhang, a ceiling or a body's
    /// underside is never ground. `false`, a polygon of either facing, is
    /// this project before version 55 and what [`Self::new`] builds; the
    /// runtime sets it from [`crate::world_collision::WorldCollision`]. See
    /// [`Self::set_from_above`].
    from_above: bool,
    /// **The candidates a destroyed static took with it** (W15): one flag
    /// per box and per polygon, empty while none is gone. Both builds'
    /// removal deletes the standing object's node, and the support query
    /// walks the nodes, so it holds nothing up. See [`Self::remove`].
    removed_boxes: Vec<bool>,
    removed_polygons: Vec<bool>,
    /// **Which terrain this is**: a hash of the polygons as built, taken
    /// once ([`Self::new`]). `RULE` 109's profiles are made against one
    /// terrain and made again when a caller installs another, as the client
    /// does when the remade sheets' collision goes in after the world's
    /// (`MissionRuntime::prepare_path_clearance`).
    stamp: u64,
}

impl SupportSurface {
    /// Build a surface from the kind-`0` and kind-`5` nodes of one mission.
    ///
    /// The fields are private and this is the only way in, because the index
    /// below has to be built from exactly the candidates the query walks. A
    /// caller that could push into one without the other would get an index that
    /// silently disagrees with its own contents.
    #[must_use]
    pub fn new(boxes: Vec<SupportBox>, polygons: Vec<[Vector3; 3]>) -> Self {
        let index = SupportIndex::build(&boxes, &polygons);
        let stamp = stamp_of(&polygons);
        Self {
            boxes,
            polygons,
            index,
            moving_boxes: Vec::new(),
            moving_polygons: Vec::new(),
            relief: None,
            from_above: false,
            removed_boxes: Vec::new(),
            removed_polygons: Vec::new(),
            stamp,
        }
    }

    /// Which terrain this is: equal for two surfaces built from the same
    /// polygons in the same order, and another for any other terrain.
    #[must_use]
    pub fn terrain_stamp(&self) -> u64 {
        self.stamp
    }

    /// **Stand an actor on a polygon only where its plane faces up**, as
    /// both builds do (`true`), or on either facing (`false`, this project
    /// before `RULE` version 55). See the field.
    pub fn set_from_above(&mut self, from_above: bool) {
        self.from_above = from_above;
    }

    /// Whether only an upward-facing polygon holds an actor up.
    #[must_use]
    pub fn from_above(&self) -> bool {
        self.from_above
    }

    /// **Take a destroyed static's surfaces out of the support** (W15): every
    /// indexed box equal to one of `boxes` and every indexed polygon equal
    /// to one of `polygons`, found through the index under its middle.
    /// Returns how many candidates went. A surface already gone, or one not
    /// in the index, is skipped.
    pub fn remove(&mut self, boxes: &[SupportBox], polygons: &[[Vector3; 3]]) -> usize {
        let mut found: Vec<Candidate> = Vec::new();
        for shape in boxes {
            let (x, z) = (
                (shape.min_x + shape.max_x) * 0.5,
                (shape.min_z + shape.max_z) * 0.5,
            );
            self.index.for_each_candidate(x, z, |candidate| {
                if let Candidate::Box(slot) = candidate
                    && self.boxes[slot] == *shape
                {
                    found.push(candidate);
                }
            });
        }
        for polygon in polygons {
            let x = (polygon[0].x + polygon[1].x + polygon[2].x) / 3.0;
            let z = (polygon[0].z + polygon[1].z + polygon[2].z) / 3.0;
            self.index.for_each_candidate(x, z, |candidate| {
                if let Candidate::Polygon(slot) = candidate
                    && self.polygons[slot] == *polygon
                {
                    found.push(candidate);
                }
            });
        }
        found.sort_unstable();
        found.dedup();
        let mut removed = 0;
        for candidate in found {
            let (flags, slot, len) = match candidate {
                Candidate::Box(slot) => (&mut self.removed_boxes, slot, self.boxes.len()),
                Candidate::Polygon(slot) => (&mut self.removed_polygons, slot, self.polygons.len()),
            };
            if flags.is_empty() {
                flags.resize(len, false);
            }
            if !flags[slot] {
                flags[slot] = true;
                removed += 1;
            }
        }
        removed
    }

    /// Lay the ground relief under every query, or take it away.
    pub fn set_relief(&mut self, relief: Option<crate::relief::ReliefField>) {
        self.relief = relief;
    }

    /// The ground relief the queries read, if any.
    #[must_use]
    pub fn relief(&self) -> Option<&crate::relief::ReliefField> {
        self.relief.as_ref()
    }

    /// **Where the moving surfaces are now.** A path task carries its
    /// placement's subtree, and a node of a supporting kind in it is still a
    /// surface wherever it has been carried: a Mech can stand on a dropship
    /// that is flying. Replaces the last set.
    pub fn set_moving(&mut self, boxes: Vec<SupportBox>, polygons: Vec<[Vector3; 3]>) {
        self.moving_boxes = boxes;
        self.moving_polygons = polygons;
    }

    /// Every candidate height under `(x, z)`, indexed and moving.
    fn each_height(&self, x: f32, z: f32, mut consider: impl FnMut(f32)) {
        self.each_face(x, z, |height, _| consider(height));
    }

    /// Every candidate height under `(x, z)`, indexed and moving, with the
    /// face it is on, in [`Self::each_height`]'s order.
    fn each_face<'s>(&'s self, x: f32, z: f32, mut consider: impl FnMut(f32, Face<'s>)) {
        self.index.for_each_candidate(x, z, |candidate| {
            self.candidate_face(candidate, x, z, &mut consider);
        });
        self.unindexed_faces(x, z, consider);
    }

    /// One indexed candidate's height under `(x, z)`, if it has one there.
    fn candidate_height(
        &self,
        candidate: Candidate,
        x: f32,
        z: f32,
        consider: &mut impl FnMut(f32),
    ) {
        self.candidate_face(candidate, x, z, &mut |height, _| consider(height));
    }

    /// One indexed candidate's height under `(x, z)`, if it has one there,
    /// with its face.
    fn candidate_face<'s>(
        &'s self,
        candidate: Candidate,
        x: f32,
        z: f32,
        consider: &mut impl FnMut(f32, Face<'s>),
    ) {
        match candidate {
            Candidate::Box(slot) => {
                if self.removed_boxes.get(slot).copied().unwrap_or(false) {
                    return;
                }
                let shape = &self.boxes[slot];
                if shape.contains(x, z) {
                    consider(shape.top, Face::Level);
                }
            }
            Candidate::Polygon(slot) => {
                if self.removed_polygons.get(slot).copied().unwrap_or(false) {
                    return;
                }
                let polygon = &self.polygons[slot];
                if let Some(height) = polygon_height_at(polygon, x, z, self.from_above) {
                    consider(height, Face::Polygon(polygon));
                }
            }
        }
    }

    /// Whether an indexed candidate's footprint meets a region, edges
    /// included: the test the index builds its cells with.
    fn candidate_meets(&self, candidate: Candidate, region: Region) -> bool {
        let (min_x, max_x, min_z, max_z) = match candidate {
            Candidate::Box(slot) => {
                let shape = &self.boxes[slot];
                (shape.min_x, shape.max_x, shape.min_z, shape.max_z)
            }
            Candidate::Polygon(slot) => polygon_footprint(&self.polygons[slot]),
        };
        min_x <= region.max_x
            && max_x >= region.min_x
            && min_z <= region.max_z
            && max_z >= region.min_z
    }

    /// **The support over one small region, for many queries in it**
    /// (N08 of the next-phase plan): each index cell the region touches,
    /// and the index's `everywhere` list, keep only their candidates whose
    /// footprint meets the region, so a query in it tests a handful of
    /// polygons rather than hundreds (the remade terrain sheets put some
    /// 1.4 million triangles into the 48 by 48 grid, and their widest into
    /// `everywhere`, which every query walks). **The answer is
    /// [`Self::height_at`]'s, by the index's own argument**: a candidate
    /// whose footprint misses the region cannot contain a point of it,
    /// exactly as a candidate the index left out of a cell cannot contain a
    /// point of that cell. The region is taken [`LOCAL_MARGIN`] wider each
    /// way, so a point a rounding past its edge is still in it. A
    /// presentation's query (a shadow draped over a Mech's footprint), not
    /// the simulation's.
    #[must_use]
    pub fn local(&self, min_x: f32, max_x: f32, min_z: f32, max_z: f32) -> LocalSupport<'_> {
        let region = Region {
            min_x: min_x - LOCAL_MARGIN,
            max_x: max_x + LOCAL_MARGIN,
            min_z: min_z - LOCAL_MARGIN,
            max_z: max_z + LOCAL_MARGIN,
        };
        let (min_x, max_x, min_z, max_z) = (region.min_x, region.max_x, region.min_z, region.max_z);
        let index = &self.index;
        let everywhere = index
            .everywhere
            .iter()
            .copied()
            .filter(|candidate| self.candidate_meets(*candidate, region))
            .collect();
        let mut cells = Vec::new();
        if index.cell > 0.0 && min_x <= max_x && min_z <= max_z {
            let (first_column, last_column) = index.column_range(min_x, max_x);
            let (first_row, last_row) = index.row_range(min_z, max_z);
            for row in first_row..=last_row {
                for column in first_column..=last_column {
                    let cell = row * index.columns + column;
                    let kept = match index.crowded(cell) {
                        // A crowded cell's sub-cells the region touches, each
                        // candidate once: a point of the region in this cell
                        // is in one of them, and is tested against these.
                        Some(grid) => {
                            let mut kept: Vec<Candidate> = grid.wide.clone();
                            for sub_row in grid.row_of(min_z)..=grid.row_of(max_z) {
                                for sub_column in grid.column_of(min_x)..=grid.column_of(max_x) {
                                    kept.extend(
                                        &grid.cells[sub_row * grid.resolution + sub_column],
                                    );
                                }
                            }
                            kept.retain(|candidate| self.candidate_meets(*candidate, region));
                            kept.sort_unstable();
                            kept.dedup();
                            kept
                        }
                        None => index.cells[cell]
                            .iter()
                            .copied()
                            .filter(|candidate| self.candidate_meets(*candidate, region))
                            .collect(),
                    };
                    cells.push((cell, kept));
                }
            }
        }
        LocalSupport {
            surface: self,
            region,
            everywhere,
            cells,
        }
    }

    /// The candidates outside the index: the moving surfaces and the
    /// relief.
    fn unindexed_heights(&self, x: f32, z: f32, mut consider: impl FnMut(f32)) {
        self.unindexed_faces(x, z, |height, _| consider(height));
    }

    /// The candidates outside the index, with their faces.
    fn unindexed_faces<'s>(&'s self, x: f32, z: f32, mut consider: impl FnMut(f32, Face<'s>)) {
        for shape in &self.moving_boxes {
            if shape.contains(x, z) {
                consider(shape.top, Face::Level);
            }
        }
        for polygon in &self.moving_polygons {
            if let Some(height) = polygon_height_at(polygon, x, z, self.from_above) {
                consider(height, Face::Polygon(polygon));
            }
        }
        if let Some(height) = self.relief.as_ref().and_then(|r| r.height_at(x, z)) {
            consider(height, Face::Relief);
        }
    }

    #[must_use]
    pub fn boxes(&self) -> &[SupportBox] {
        &self.boxes
    }

    /// **The index's shape, for the log**: its cell, the `everywhere` list,
    /// the largest ordinary cell, and each crowded cell's sub-grid summed:
    /// how many, their candidates, the widest resolution, the wide lists'
    /// total and largest, and the largest sub-cell. What a query in the
    /// densest place walks.
    #[must_use]
    pub fn index_census(&self) -> String {
        let index = &self.index;
        let grids: Vec<&SubGrid> = index.crowded.iter().flatten().map(|g| &**g).collect();
        let largest_cell = index.cells.iter().map(Vec::len).max().unwrap_or(0);
        let wide: usize = grids.iter().map(|g| g.wide.len()).sum();
        let widest_list = grids.iter().map(|g| g.wide.len()).max().unwrap_or(0);
        let filed: usize = grids
            .iter()
            .map(|g| g.cells.iter().map(Vec::len).sum::<usize>())
            .sum();
        let largest_sub = grids
            .iter()
            .flat_map(|g| g.cells.iter().map(Vec::len))
            .max()
            .unwrap_or(0);
        let resolution = grids.iter().map(|g| g.resolution).max().unwrap_or(0);
        format!(
            "cell {:.0}, everywhere {}, largest cell {largest_cell}; {} crowded cells to {resolution} a side, {filed} filed, wide {wide} (largest {widest_list}), largest sub-cell {largest_sub}",
            index.cell,
            index.everywhere.len(),
            grids.len(),
        )
    }

    #[must_use]
    pub fn polygons(&self) -> &[[Vector3; 3]] {
        &self.polygons
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.boxes.is_empty() && self.polygons.is_empty()
    }

    /// The surface under `(x, z)` for something currently at `y`.
    ///
    /// Returns [`GROUND_PLANE`] when no candidate lies within [`SUPPORT_BAND`] of
    /// the query, which is the original's own fallback and not a stand-in.
    #[must_use]
    pub fn height_at(&self, x: f32, z: f32, y: f32) -> f32 {
        self.banded_height(x, z, y).unwrap_or(GROUND_PLANE)
    }

    /// [`Self::height_at`]'s walk: the highest candidate under `(x, z)`
    /// within [`SUPPORT_BAND`] of `y`, or `None` where none is.
    fn banded_height(&self, x: f32, z: f32, y: f32) -> Option<f32> {
        let mut best: Option<f32> = None;
        let mut consider = |height: f32| {
            if (height - y).abs() > SUPPORT_BAND {
                return;
            }
            if best.is_none_or(|previous| height > previous) {
                best = Some(height);
            }
        };
        self.each_height(x, z, &mut consider);
        best
    }

    /// **What a shot's ground test asks under it** (`RULE` version 104, ADR
    /// 0210; [`crate::shot_ground`]). Under
    /// [`crate::shot_ground::ShotGround::Plane`], [`Self::height_at`]
    /// exactly: both builds'. Under
    /// [`crate::shot_ground::ShotGround::Relief`], the same where a
    /// candidate lies within [`SUPPORT_BAND`] of `y`, and where none does,
    /// **the relief's own height under `(x, z)`** in place of the plane: a
    /// shot over a relief basin more than the band deep is over the relief,
    /// not under the original's floor. [`GROUND_PLANE`] still where the
    /// relief's cell is flat or no relief is laid (Classic's, always).
    #[must_use]
    pub fn shot_ground_at(
        &self,
        x: f32,
        z: f32,
        y: f32,
        rule: crate::shot_ground::ShotGround,
    ) -> f32 {
        let banded = self.banded_height(x, z, y);
        match rule {
            crate::shot_ground::ShotGround::Plane => banded,
            crate::shot_ground::ShotGround::Relief => {
                banded.or_else(|| self.relief.as_ref().and_then(|r| r.height_at(x, z)))
            }
        }
        .unwrap_or(GROUND_PLANE)
    }

    /// **What an actor's step asks under it** (`RULE` version 105, ADR
    /// 0212; [`crate::actor_ground`]). Under
    /// [`crate::actor_ground::ActorGround::Plane`], [`Self::height_at`]
    /// exactly: both builds'. Under
    /// [`crate::actor_ground::ActorGround::Relief`], the same where a
    /// candidate lies within [`SUPPORT_BAND`] of `y`, and where none does,
    /// **the relief's own height under `(x, z)`** in place of the plane: an
    /// actor in the air over a relief basin more than the band deep is over
    /// the relief, and falls to it, not onto the original's floor.
    /// [`GROUND_PLANE`] still where the relief's cell is flat or no relief
    /// is laid (Classic's, always).
    #[must_use]
    pub fn actor_ground_at(
        &self,
        x: f32,
        z: f32,
        y: f32,
        rule: crate::actor_ground::ActorGround,
    ) -> f32 {
        let banded = self.banded_height(x, z, y);
        match rule {
            crate::actor_ground::ActorGround::Plane => banded,
            crate::actor_ground::ActorGround::Relief => {
                banded.or_else(|| self.relief.as_ref().and_then(|r| r.height_at(x, z)))
            }
        }
        .unwrap_or(GROUND_PLANE)
    }

    /// **The unit normal of the face [`Self::height_at`] answers with**,
    /// facing up, or `None` where that is level: a box's top, the ground
    /// plane, or nothing in band (ADR 0174, the slope the drive feels; both
    /// builds' term reads the winning face's normal). The same walk and the
    /// same choice, the first of the greatest heights in band: a polygon's
    /// plane, or the relief's triangle under the point.
    #[must_use]
    pub fn normal_at(&self, x: f32, z: f32, y: f32) -> Option<Vector3> {
        let mut best: Option<(f32, Face<'_>)> = None;
        self.each_face(x, z, |height, face| {
            if (height - y).abs() > SUPPORT_BAND {
                return;
            }
            if best.is_none_or(|(previous, _)| height > previous) {
                best = Some((height, face));
            }
        });
        match best?.1 {
            Face::Level => None,
            Face::Polygon(polygon) => polygon_normal(polygon),
            Face::Relief => self.relief.as_ref().and_then(|r| r.normal_at(x, z)),
        }
    }

    /// The highest surface under `(x, z)` at or below `y`, with no band: what
    /// something cast straight down from a height lands on. A query for a
    /// mark under a shot in flight, which may be well over [`SUPPORT_BAND`]
    /// above the ground and is standing on nothing. Returns
    /// [`GROUND_PLANE`] when nothing lies below.
    #[must_use]
    pub fn height_below(&self, x: f32, z: f32, y: f32) -> f32 {
        let mut best: Option<f32> = None;
        let mut consider = |height: f32| {
            if height > y {
                return;
            }
            if best.is_none_or(|previous| height > previous) {
                best = Some(height);
            }
        };
        self.each_height(x, z, &mut consider);
        best.unwrap_or(GROUND_PLANE)
    }

    /// **The highest terrain over `(x, z)`**: the greatest height any
    /// static kind-5 polygon has there, of either facing, or `None` where
    /// none is over the point. Not a box's top, not a surface a path task
    /// is moving, not the relief, and not the ground plane. What `RULE`
    /// 109 holds a flying path clear of ([`crate::path_clearance`]).
    #[must_use]
    pub fn terrain_top(&self, x: f32, z: f32) -> Option<f32> {
        let mut best: Option<f32> = None;
        self.index.for_each_candidate(x, z, |candidate| {
            let Candidate::Polygon(slot) = candidate else {
                return;
            };
            if self.removed_polygons.get(slot).copied().unwrap_or(false) {
                return;
            }
            if let Some(height) = polygon_height_at(&self.polygons[slot], x, z, false)
                && best.is_none_or(|previous| height > previous)
            {
                best = Some(height);
            }
        });
        best
    }

    /// **The surface something placed at `y` over `(x, z)` comes to rest
    /// on** (wave 5's G10, [`crate::spawn_drop`]): [`Self::height_at`]'s
    /// answer when a candidate lies within [`SUPPORT_BAND`] of `y`, which is
    /// what the support test catches it on, and otherwise
    /// [`Self::height_below`]'s, the highest surface under it, which is what
    /// a fall from `y` reaches first: a falling actor does not move across,
    /// and each surface it passes stays in band until it lands on the
    /// highest. [`GROUND_PLANE`] with nothing under it.
    ///
    /// `height_at` answers [`GROUND_PLANE`] both for nothing in band and for
    /// a candidate exactly there; either way `height_below` then gives the
    /// same answer, since anything between the plane and `y` would be in
    /// band too.
    #[must_use]
    pub fn settling_height(&self, x: f32, z: f32, y: f32) -> f32 {
        let caught = self.height_at(x, z, y);
        if caught == GROUND_PLANE {
            self.height_below(x, z, y)
        } else {
            caught
        }
    }

    /// **Whether a surface of the world's own stands over `(x, z)` higher
    /// than `floor`**: a static box's top or a static polygon of either
    /// facing, not removed. Not the relief, not anything a path task moves,
    /// and not the ground plane. What `RULE` 114 asks before it rests a
    /// ground vehicle on the relief ([`crate::path_ground`]): a deck it
    /// rides, a roof or a tunnel over it.
    #[must_use]
    pub fn structure_over(&self, x: f32, z: f32, floor: f32) -> bool {
        let mut found = false;
        self.index.for_each_candidate(x, z, |candidate| {
            if found {
                return;
            }
            let height = match candidate {
                Candidate::Box(slot) => {
                    let shape = &self.boxes[slot];
                    if self.removed_boxes.get(slot).copied().unwrap_or(false)
                        || !shape.contains(x, z)
                    {
                        return;
                    }
                    shape.top
                }
                Candidate::Polygon(slot) => {
                    if self.removed_polygons.get(slot).copied().unwrap_or(false) {
                        return;
                    }
                    let Some(height) = polygon_height_at(&self.polygons[slot], x, z, false) else {
                        return;
                    };
                    height
                }
            };
            found = height > floor;
        });
        found
    }

    /// **The ground a scripted craft that lands comes to rest on** (`RULE`
    /// 121, [`crate::path_ground::land`]) under `(x, z)`: the relief's
    /// surface where its cell is raised, else the floor plane, or a terrain
    /// sheet over it no higher than `ceiling` (a static kind-5 polygon as
    /// the support test takes its facing, not removed), whichever is
    /// highest. **Not a box's top** (a building is not ground: big1scn1's
    /// DropShip has two of its thirteen feet over a box 11.77 m tall, both
    /// builds' authoring), and not a surface a path task moves: the craft's
    /// own, or another's.
    #[must_use]
    pub fn landing_ground(&self, x: f32, z: f32, ceiling: f32) -> f32 {
        let mut best = self
            .relief
            .as_ref()
            .and_then(|relief| relief.height_at(x, z))
            .unwrap_or(GROUND_PLANE);
        self.index.for_each_candidate(x, z, |candidate| {
            let Candidate::Polygon(slot) = candidate else {
                return;
            };
            if self.removed_polygons.get(slot).copied().unwrap_or(false) {
                return;
            }
            if let Some(height) = polygon_height_at(&self.polygons[slot], x, z, self.from_above)
                && height <= ceiling
                && height > best
            {
                best = height;
            }
        });
        best
    }
}

/// FNV-1a over every polygon's corners' bits, in order.
fn stamp_of(polygons: &[[Vector3; 3]]) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325_u64;
    for corner in polygons.iter().flatten() {
        for value in [corner.x, corner.y, corner.z] {
            hash = (hash ^ u64::from(value.to_bits())).wrapping_mul(0x0000_0100_0000_01b3);
        }
    }
    hash
}

/// How much wider than asked [`SupportSurface::local`] takes its region,
/// world units each way.
const LOCAL_MARGIN: f32 = 1.0;

/// An axis-aligned region of the ground plane, edges included.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Region {
    min_x: f32,
    max_x: f32,
    min_z: f32,
    max_z: f32,
}

impl Region {
    fn contains(&self, x: f32, z: f32) -> bool {
        x >= self.min_x && x <= self.max_x && z >= self.min_z && z <= self.max_z
    }
}

/// **[`SupportSurface::local`]'s view**: the surface's queries over one
/// region, each cell it touches cut down to the candidates that reach the
/// region.
#[derive(Debug)]
pub struct LocalSupport<'s> {
    surface: &'s SupportSurface,
    region: Region,
    /// The index's `everywhere` candidates that reach the region.
    everywhere: Vec<Candidate>,
    cells: Vec<(usize, Vec<Candidate>)>,
}

impl LocalSupport<'_> {
    /// [`SupportSurface::height_at`], the same answer: from the cut-down
    /// cell inside the region, and from the surface's own query outside it.
    #[must_use]
    pub fn height_at(&self, x: f32, z: f32, y: f32) -> f32 {
        let mut best: Option<f32> = None;
        let mut consider = |height: f32| {
            if (height - y).abs() > SUPPORT_BAND {
                return;
            }
            if best.is_none_or(|previous| height > previous) {
                best = Some(height);
            }
        };
        if !self.each_local_height(x, z, &mut consider) {
            return self.surface.height_at(x, z, y);
        }
        best.unwrap_or(GROUND_PLANE)
    }

    /// [`SupportSurface::height_below`], the same answer, as
    /// [`Self::height_at`] is: what a glow's rim under a shot in flight
    /// lands on (2026-10-12; each rim point walked the whole cell before).
    #[must_use]
    pub fn height_below(&self, x: f32, z: f32, y: f32) -> f32 {
        let mut best: Option<f32> = None;
        let mut consider = |height: f32| {
            if height > y {
                return;
            }
            if best.is_none_or(|previous| height > previous) {
                best = Some(height);
            }
        };
        if !self.each_local_height(x, z, &mut consider) {
            return self.surface.height_below(x, z, y);
        }
        best.unwrap_or(GROUND_PLANE)
    }

    /// Every height the surface's own query considers at `(x, z)`, from the
    /// cut-down cell; `false`, having considered nothing, where the point is
    /// outside the region and the caller asks the surface itself.
    fn each_local_height(&self, x: f32, z: f32, consider: &mut impl FnMut(f32)) -> bool {
        let index = &self.surface.index;
        if index.cell <= 0.0 || !self.region.contains(x, z) {
            return false;
        }
        let cell = index.row_of(z) * index.columns + index.column_of(x);
        let Some((_, kept)) = self.cells.iter().find(|(at, _)| *at == cell) else {
            return false;
        };
        for candidate in self.everywhere.iter().chain(kept) {
            self.surface.candidate_height(*candidate, x, z, consider);
        }
        self.surface.unindexed_heights(x, z, &mut *consider);
        true
    }

    /// The candidates the region kept, for a count.
    #[must_use]
    pub fn kept(&self) -> usize {
        self.everywhere.len() + self.cells.iter().map(|(_, kept)| kept.len()).sum::<usize>()
    }
}

/// Which list a candidate came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Candidate {
    Box(usize),
    Polygon(usize),
}

/// A uniform grid over the candidates, for speed alone.
///
/// **This is not the original's spatial grid and must not be mistaken for it.**
/// The original gathers from at most four cells of a 12 × 12 grid and a node
/// outside those cells is absent from the query — a *behavioural* narrowing whose
/// cell size is an open item. This is the opposite kind of structure: every
/// candidate is registered in every cell its footprint touches, so a query tests
/// a subset of the exhaustive walk that provably contains every candidate the
/// exhaustive walk would have accepted. **The answer is identical and only the
/// cost changes**, which is what makes it safe to add without a measurement.
///
/// It exists because the walk is per actor per tick: the soak's `lut4scn1` has
/// 850 polygons and twelve actors over 327,630 ticks, which is 3.3 billion
/// containment tests and took the soak from four seconds to twenty-six.
#[derive(Debug, Clone, Default, PartialEq)]
struct SupportIndex {
    origin_x: f32,
    origin_z: f32,
    /// Width of one cell. Zero means the index is empty and every query falls
    /// through to `everywhere`.
    cell: f32,
    columns: usize,
    rows: usize,
    cells: Vec<Vec<Candidate>>,
    /// Candidates whose footprint covers so much of the world that bucketing them
    /// would cost more than testing them. Tested by every query.
    everywhere: Vec<Candidate>,
    /// **A crowded cell's finer grid**, one slot a cell, `None` for most
    /// (2026-10-12). The grid spans the map, so the remade terrain sheets,
    /// 1.4 million triangles in a few kilometres of canyon, put tens of
    /// thousands of candidates into each of a few cells, and every query
    /// there, a Mech's footing as much as a glow's rim, walked them all. A
    /// cell with more than [`SUBDIVIDE_AT`] gets a [`SubGrid`] in place of its
    /// list, built on the same terms one level down, so the answer is still
    /// the exhaustive walk's.
    crowded: Vec<Option<Box<SubGrid>>>,
}

/// One crowded cell cut into `resolution` by `resolution` sub-cells, every
/// candidate of the cell written into each sub-cell its footprint touches,
/// or into `wide` where that would be more than [`SUB_SPREAD_LIMIT`] of
/// them. The resolution is the cell's own, from its count
/// ([`SubGrid::resolution_for`]): the remade sheets are meshed at about two
/// metres, so a fixed sixteen left a few thousand candidates in each
/// sub-cell of the canyon.
#[derive(Debug, Clone, Default, PartialEq)]
struct SubGrid {
    origin_x: f32,
    origin_z: f32,
    size: f32,
    resolution: usize,
    cells: Vec<Vec<Candidate>>,
    /// Tested by every query in the cell.
    wide: Vec<Candidate>,
}

impl SubGrid {
    /// Sub-cells across for a cell of `count` candidates: about
    /// [`SUB_TARGET`] a sub-cell, between [`SUB_MIN_RESOLUTION`] and
    /// [`SUB_MAX_RESOLUTION`].
    fn resolution_for(count: usize) -> usize {
        let across = (count as f64 / SUB_TARGET as f64).sqrt().ceil();
        (across as usize).clamp(SUB_MIN_RESOLUTION, SUB_MAX_RESOLUTION)
    }

    fn column_of(&self, x: f32) -> usize {
        SupportIndex::slot((x - self.origin_x) / self.size, self.resolution)
    }

    fn row_of(&self, z: f32) -> usize {
        SupportIndex::slot((z - self.origin_z) / self.size, self.resolution)
    }

    fn insert(&mut self, candidate: Candidate, footprint: (f32, f32, f32, f32)) {
        let (min_x, max_x, min_z, max_z) = footprint;
        let (first_column, last_column) = (self.column_of(min_x), self.column_of(max_x));
        let (first_row, last_row) = (self.row_of(min_z), self.row_of(max_z));
        if (last_column - first_column + 1) * (last_row - first_row + 1) > SUB_SPREAD_LIMIT {
            self.wide.push(candidate);
            return;
        }
        for row in first_row..=last_row {
            for column in first_column..=last_column {
                self.cells[row * self.resolution + column].push(candidate);
            }
        }
    }

    /// The candidates a point of this cell is tested against.
    fn candidates_at(&self, x: f32, z: f32) -> impl Iterator<Item = &Candidate> {
        let cell = self.row_of(z) * self.resolution + self.column_of(x);
        self.wide.iter().chain(&self.cells[cell])
    }
}

/// How many cells across the grid is, in each axis.
const INDEX_RESOLUTION: usize = 48;

/// A cell holding more candidates than this is cut finer ([`SubGrid`]).
const SUBDIVIDE_AT: usize = 256;

/// About how many candidates a crowded cell's sub-cell is sized to hold.
const SUB_TARGET: usize = 32;

/// The fewest and the most sub-cells across a crowded cell, in each axis.
const SUB_MIN_RESOLUTION: usize = 4;
const SUB_MAX_RESOLUTION: usize = 256;

/// A candidate touching more sub-cells than this is tested by every query in
/// its crowded cell rather than written into each sub-cell.
const SUB_SPREAD_LIMIT: usize = 16;

/// A candidate touching more cells than this is put in `everywhere` instead of
/// being written into each of them. A map-spanning ground triangle would
/// otherwise be copied into every cell of the grid.
const INDEX_SPREAD_LIMIT: usize = 64;

impl SupportIndex {
    fn build(boxes: &[SupportBox], polygons: &[[Vector3; 3]]) -> Self {
        let mut bounds: Option<(f32, f32, f32, f32)> = None;
        let mut extend = |min_x: f32, max_x: f32, min_z: f32, max_z: f32| {
            bounds = Some(match bounds {
                None => (min_x, max_x, min_z, max_z),
                Some((a, b, c, d)) => (a.min(min_x), b.max(max_x), c.min(min_z), d.max(max_z)),
            });
        };
        for shape in boxes {
            extend(shape.min_x, shape.max_x, shape.min_z, shape.max_z);
        }
        for polygon in polygons {
            let (min_x, max_x, min_z, max_z) = polygon_footprint(polygon);
            extend(min_x, max_x, min_z, max_z);
        }
        let Some((min_x, max_x, min_z, max_z)) = bounds else {
            return Self::default();
        };
        let span = (max_x - min_x).max(max_z - min_z);
        if !span.is_finite() || span <= 0.0 {
            return Self::default();
        }
        let cell = span / INDEX_RESOLUTION as f32;
        let mut index = Self {
            origin_x: min_x,
            origin_z: min_z,
            cell,
            columns: INDEX_RESOLUTION + 1,
            rows: INDEX_RESOLUTION + 1,
            cells: vec![Vec::new(); (INDEX_RESOLUTION + 1) * (INDEX_RESOLUTION + 1)],
            everywhere: Vec::new(),
            crowded: Vec::new(),
        };
        for (slot, shape) in boxes.iter().enumerate() {
            index.insert(
                Candidate::Box(slot),
                shape.min_x,
                shape.max_x,
                shape.min_z,
                shape.max_z,
            );
        }
        for (slot, polygon) in polygons.iter().enumerate() {
            let (min_x, max_x, min_z, max_z) = polygon_footprint(polygon);
            index.insert(Candidate::Polygon(slot), min_x, max_x, min_z, max_z);
        }
        index.subdivide(boxes, polygons);
        index
    }

    /// **Each crowded cell cut finer** ([`SupportIndex::crowded`]): its
    /// candidates written into the sub-cells their footprints touch, by the
    /// same rounding the query looks a point up with, and the cell's own
    /// list let go.
    fn subdivide(&mut self, boxes: &[SupportBox], polygons: &[[Vector3; 3]]) {
        if !self.cells.iter().any(|cell| cell.len() > SUBDIVIDE_AT) {
            return;
        }
        let footprint = |candidate: Candidate| match candidate {
            Candidate::Box(slot) => {
                let shape = &boxes[slot];
                (shape.min_x, shape.max_x, shape.min_z, shape.max_z)
            }
            Candidate::Polygon(slot) => polygon_footprint(&polygons[slot]),
        };
        self.crowded = vec![None; self.cells.len()];
        for index in 0..self.cells.len() {
            if self.cells[index].len() <= SUBDIVIDE_AT {
                continue;
            }
            let (row, column) = (index / self.columns, index % self.columns);
            let resolution = SubGrid::resolution_for(self.cells[index].len());
            let mut grid = SubGrid {
                origin_x: self.origin_x + column as f32 * self.cell,
                origin_z: self.origin_z + row as f32 * self.cell,
                size: self.cell / resolution as f32,
                resolution,
                cells: vec![Vec::new(); resolution * resolution],
                wide: Vec::new(),
            };
            for candidate in std::mem::take(&mut self.cells[index]) {
                grid.insert(candidate, footprint(candidate));
            }
            self.crowded[index] = Some(Box::new(grid));
        }
    }

    /// The crowded cell's finer grid, where the cell has one.
    fn crowded(&self, cell: usize) -> Option<&SubGrid> {
        self.crowded.get(cell).and_then(Option::as_deref)
    }

    fn insert(&mut self, candidate: Candidate, min_x: f32, max_x: f32, min_z: f32, max_z: f32) {
        let (first_column, last_column) = self.column_range(min_x, max_x);
        let (first_row, last_row) = self.row_range(min_z, max_z);
        let touched = (last_column - first_column + 1) * (last_row - first_row + 1);
        if touched > INDEX_SPREAD_LIMIT {
            self.everywhere.push(candidate);
            return;
        }
        for row in first_row..=last_row {
            for column in first_column..=last_column {
                self.cells[row * self.columns + column].push(candidate);
            }
        }
    }

    fn column_range(&self, min_x: f32, max_x: f32) -> (usize, usize) {
        (self.column_of(min_x), self.column_of(max_x))
    }

    fn row_range(&self, min_z: f32, max_z: f32) -> (usize, usize) {
        (self.row_of(min_z), self.row_of(max_z))
    }

    fn column_of(&self, x: f32) -> usize {
        Self::slot((x - self.origin_x) / self.cell, self.columns)
    }

    fn row_of(&self, z: f32) -> usize {
        Self::slot((z - self.origin_z) / self.cell, self.rows)
    }

    /// Clamped rather than rejected, so a query outside the candidates' own
    /// bounds lands in the edge cell and still sees the candidates that reach it.
    fn slot(value: f32, count: usize) -> usize {
        if !value.is_finite() || value < 0.0 {
            return 0;
        }
        (value as usize).min(count - 1)
    }

    fn for_each_candidate(&self, x: f32, z: f32, mut visit: impl FnMut(Candidate)) {
        for candidate in &self.everywhere {
            visit(*candidate);
        }
        if self.cell <= 0.0 {
            return;
        }
        let cell = self.row_of(z) * self.columns + self.column_of(x);
        if let Some(grid) = self.crowded(cell) {
            for candidate in grid.candidates_at(x, z) {
                visit(*candidate);
            }
            return;
        }
        for candidate in &self.cells[cell] {
            visit(*candidate);
        }
    }
}

/// What a candidate's height lies on, for its slope
/// ([`SupportSurface::normal_at`]).
#[derive(Debug, Clone, Copy)]
enum Face<'s> {
    /// A box's top: level.
    Level,
    /// A polygon's plane.
    Polygon(&'s [Vector3; 3]),
    /// The relief's triangle under the point.
    Relief,
}

/// A polygon's plane's unit normal, turned to face up; `None` for a
/// polygon with no area or seen edge-on from above, which holds nothing up
/// ([`polygon_height_at`]).
fn polygon_normal(polygon: &[Vector3; 3]) -> Option<Vector3> {
    let [a, b, c] = polygon;
    let (u, v) = (
        Vector3 {
            x: b.x - a.x,
            y: b.y - a.y,
            z: b.z - a.z,
        },
        Vector3 {
            x: c.x - a.x,
            y: c.y - a.y,
            z: c.z - a.z,
        },
    );
    let mut normal = Vector3 {
        x: u.y * v.z - u.z * v.y,
        y: u.z * v.x - u.x * v.z,
        z: u.x * v.y - u.y * v.x,
    };
    if normal.y < 0.0 {
        normal = Vector3 {
            x: -normal.x,
            y: -normal.y,
            z: -normal.z,
        };
    }
    let length = (normal.x * normal.x + normal.y * normal.y + normal.z * normal.z).sqrt();
    (length > 0.0 && normal.y > 0.0).then(|| Vector3 {
        x: normal.x / length,
        y: normal.y / length,
        z: normal.z / length,
    })
}

fn polygon_footprint(polygon: &[Vector3; 3]) -> (f32, f32, f32, f32) {
    let mut min_x = polygon[0].x;
    let mut max_x = polygon[0].x;
    let mut min_z = polygon[0].z;
    let mut max_z = polygon[0].z;
    for vertex in polygon {
        min_x = min_x.min(vertex.x);
        max_x = max_x.max(vertex.x);
        min_z = min_z.min(vertex.z);
        max_z = max_z.max(vertex.z);
    }
    (min_x, max_x, min_z, max_z)
}

/// Where a polygon's plane sits above `(x, z)`, if the point is inside it,
/// and, with `from_above`, only if its plane faces up.
///
/// Barycentric in the XZ plane. A polygon seen edge-on from above has zero area
/// there and cannot answer, which is reported as `None` rather than as a division
/// by zero — a wall contributes nothing to a support height and that is correct.
///
/// **The signed area is the facing.** The winding normal's `y` (the face's
/// own plane normal, which the collider culls by: `mercs_sim::projectiles`'
/// `winding_normal`) is `(b.z - a.z)(c.x - a.x) - (b.x - a.x)(c.z - a.z)`,
/// the negation of `area` below, so a polygon faces up where `area` is
/// negative. Both builds' descent takes a face only where its normal's `y`
/// is above zero (W15; see [`SupportSurface::set_from_above`]).
fn polygon_height_at(polygon: &[Vector3; 3], x: f32, z: f32, from_above: bool) -> Option<f32> {
    let [a, b, c] = polygon;
    let area = (b.x - a.x) * (c.z - a.z) - (c.x - a.x) * (b.z - a.z);
    if area.abs() < f32::EPSILON {
        return None;
    }
    if from_above && area >= 0.0 {
        return None;
    }
    let u = ((b.x - x) * (c.z - z) - (c.x - x) * (b.z - z)) / area;
    let v = ((c.x - x) * (a.z - z) - (a.x - x) * (c.z - z)) / area;
    let w = 1.0 - u - v;
    if u < 0.0 || v < 0.0 || w < 0.0 {
        return None;
    }
    Some(u * a.y + v * b.y + w * c.y)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// **The terrain's top is the highest polygon over a point**, whatever
    /// stands on it or moves over it.
    #[test]
    fn the_terrain_top_is_the_highest_static_polygon() {
        let sheet = |y: f32| {
            [
                point(-1_000.0, y, -1_000.0),
                point(-1_000.0, y, 3_000.0),
                point(3_000.0, y, -1_000.0),
            ]
        };
        let mut surface = SupportSurface::new(
            vec![SupportBox {
                min_x: -500.0,
                max_x: 500.0,
                min_z: -500.0,
                max_z: 500.0,
                top: 9_000.0,
            }],
            vec![sheet(700.0), sheet(2_500.0)],
        );
        surface.set_moving(
            vec![SupportBox {
                min_x: -500.0,
                max_x: 500.0,
                min_z: -500.0,
                max_z: 500.0,
                top: 5_000.0,
            }],
            vec![sheet(6_000.0)],
        );
        assert_eq!(surface.terrain_top(0.0, 0.0), Some(2_500.0));
        assert_eq!(surface.terrain_top(-2_000.0, 0.0), None);
        // The stamp is the polygons': the same for the same terrain, whatever
        // moves over it, and another for another terrain.
        let same = SupportSurface::new(Vec::new(), vec![sheet(700.0), sheet(2_500.0)]);
        let other = SupportSurface::new(Vec::new(), vec![sheet(700.0), sheet(2_501.0)]);
        assert_eq!(surface.terrain_stamp(), same.terrain_stamp());
        assert_ne!(surface.terrain_stamp(), other.terrain_stamp());
        // Whichever way a polygon faces, and whatever the standing rule.
        surface.set_from_above(true);
        assert_eq!(surface.terrain_top(0.0, 0.0), Some(2_500.0));
    }

    /// **A moving surface answers every query**, indexed or not, and is
    /// replaced whole when it moves.
    #[test]
    fn a_moving_surface_is_stood_on_where_it_is_now() {
        let mut surface = SupportSurface::new(Vec::new(), Vec::new());
        let deck = |x: f32| SupportBox {
            min_x: x - 500.0,
            max_x: x + 500.0,
            min_z: -500.0,
            max_z: 500.0,
            top: 5_338.0,
        };
        surface.set_moving(vec![deck(0.0)], Vec::new());
        assert_eq!(surface.height_at(0.0, 0.0, 5_400.0), 5_338.0);
        assert_eq!(surface.height_below(0.0, 0.0, 9_000.0), 5_338.0);
        surface.set_moving(vec![deck(2_000.0)], Vec::new());
        assert_eq!(
            surface.height_at(0.0, 0.0, 5_400.0),
            GROUND_PLANE,
            "it has left"
        );
        assert_eq!(surface.height_at(2_000.0, 0.0, 5_400.0), 5_338.0);
    }

    fn slab(top: f32, half: f32) -> SupportBox {
        SupportBox {
            min_x: -half,
            max_x: half,
            min_z: -half,
            max_z: half,
            top,
        }
    }

    fn point(x: f32, y: f32, z: f32) -> Vector3 {
        Vector3 { x, y, z }
    }

    /// **An empty world is the ground plane, not an error.** This is the case
    /// every existing caller is in, and the answer has to be the plane the
    /// renderer draws or the drawn ground and the walked ground come apart.
    #[test]
    fn nothing_under_a_position_is_the_ground_plane() {
        let surface = SupportSurface::default();
        assert_eq!(surface.height_at(0.0, 0.0, 0.0), GROUND_PLANE);
        assert_eq!(surface.height_at(50_000.0, -1_000.0, 9_000.0), GROUND_PLANE);
        assert!(surface.is_empty());
    }

    /// A box contributes its top and nothing else. Standing beside it is standing
    /// on the plane, and the five faces that are not the top are not candidates.
    #[test]
    fn a_box_contributes_its_top_and_only_inside_its_footprint() {
        let surface = SupportSurface::new(vec![slab(800.0, 5_000.0)], Vec::new());
        assert_eq!(surface.height_at(0.0, 0.0, 800.0), 800.0);
        assert_eq!(surface.height_at(6_000.0, 0.0, 800.0), GROUND_PLANE);
    }

    /// **The band is the rule that keeps a Mech off a roof it is nowhere near**,
    /// and it is what lets it fall onto one. A tower 20,000 units up is not a
    /// candidate for something standing on the ground; it becomes one only once
    /// the query is within 1,000 units of it.
    #[test]
    fn a_candidate_outside_the_band_is_not_a_surface_this_position_stands_on() {
        let surface = SupportSurface::new(vec![slab(20_000.0, 5_000.0)], Vec::new());
        assert_eq!(surface.height_at(0.0, 0.0, 0.0), GROUND_PLANE);
        assert_eq!(surface.height_at(0.0, 0.0, 18_999.0), GROUND_PLANE);
        assert_eq!(surface.height_at(0.0, 0.0, 19_001.0), 20_000.0);
        // And from above, on the way down.
        assert_eq!(surface.height_at(0.0, 0.0, 21_000.0), 20_000.0);
        assert_eq!(surface.height_at(0.0, 0.0, 21_001.0), GROUND_PLANE);
    }

    /// **Below has no band.** A shot 3,000 units over a slab still has the
    /// slab under it, where the standing query would say the plane; a slab
    /// above the query is not under it; and the highest of several below
    /// wins.
    #[test]
    fn the_surface_below_a_height_ignores_the_band_and_anything_above() {
        let surface = SupportSurface::new(
            vec![
                slab(200.0, 5_000.0),
                slab(900.0, 5_000.0),
                slab(20_000.0, 5_000.0),
            ],
            Vec::new(),
        );
        assert_eq!(surface.height_at(0.0, 0.0, 3_900.0), GROUND_PLANE);
        assert_eq!(surface.height_below(0.0, 0.0, 3_900.0), 900.0);
        assert_eq!(surface.height_below(0.0, 0.0, 500.0), 200.0);
        assert_eq!(surface.height_below(0.0, 0.0, 25_000.0), 20_000.0);
        assert_eq!(surface.height_below(0.0, 0.0, 100.0), GROUND_PLANE);
        assert_eq!(surface.height_below(6_000.0, 0.0, 3_900.0), GROUND_PLANE);
    }

    /// The greatest candidate in band wins, not the first one found. A walkway
    /// over a floor must answer with the walkway for something standing on it.
    #[test]
    fn the_greatest_candidate_in_band_wins() {
        let surface = SupportSurface::new(
            vec![
                slab(200.0, 5_000.0),
                slab(900.0, 5_000.0),
                slab(400.0, 5_000.0),
            ],
            Vec::new(),
        );
        assert_eq!(surface.height_at(0.0, 0.0, 500.0), 900.0);
    }

    /// A polygon interpolates rather than answering with a vertex, so a slope is
    /// a slope and not a staircase.
    #[test]
    fn a_polygon_interpolates_across_its_face() {
        let surface = SupportSurface::new(
            Vec::new(),
            vec![[
                point(0.0, 0.0, 0.0),
                point(1_000.0, 1_000.0, 0.0),
                point(0.0, 0.0, 1_000.0),
            ]],
        );
        // `(x, z, y)`, and the polygon rises with `x`, so this is halfway up it.
        let height = surface.height_at(500.0, 100.0, 500.0);
        assert!((height - 500.0).abs() < 0.01, "height {height}");
        // Outside the polygon's footprint there is nothing to stand on.
        assert_eq!(surface.height_at(900.0, 900.0, 500.0), GROUND_PLANE);
    }

    /// **The index must not change a single answer**, which is the whole of what
    /// makes it safe to add. It is checked against the exhaustive walk it
    /// replaces, over a query grid dense enough to land inside candidates, on
    /// their edges and outside them all — and with one candidate deliberately
    /// large enough to be pushed into the always-tested list, because that branch
    /// is the one a bucketing bug would hide in.
    #[test]
    fn the_index_answers_exactly_what_an_exhaustive_walk_would() {
        let mut boxes = Vec::new();
        let mut polygons = Vec::new();
        for step in 0..40i32 {
            let x = step as f32 * 900.0 - 18_000.0;
            let z = (step % 7) as f32 * 1_500.0 - 4_500.0;
            boxes.push(SupportBox {
                min_x: x,
                max_x: x + 1_200.0,
                min_z: z,
                max_z: z + 1_200.0,
                top: (step % 5) as f32 * 250.0,
            });
            polygons.push([
                point(x, (step % 3) as f32 * 300.0, z),
                point(x + 2_000.0, (step % 4) as f32 * 200.0, z),
                point(x, (step % 6) as f32 * 150.0, z + 2_000.0),
            ]);
        }
        // One that spans the whole set, so `everywhere` is exercised.
        boxes.push(SupportBox {
            min_x: -40_000.0,
            max_x: 40_000.0,
            min_z: -40_000.0,
            max_z: 40_000.0,
            top: 100.0,
        });
        let surface = SupportSurface::new(boxes.clone(), polygons.clone());

        let exhaustive = |x: f32, z: f32, y: f32| -> f32 {
            let mut best: Option<f32> = None;
            let mut consider = |height: f32| {
                if (height - y).abs() > SUPPORT_BAND {
                    return;
                }
                if best.is_none_or(|previous| height > previous) {
                    best = Some(height);
                }
            };
            for shape in &boxes {
                if shape.contains(x, z) {
                    consider(shape.top);
                }
            }
            for polygon in &polygons {
                if let Some(height) = polygon_height_at(polygon, x, z, false) {
                    consider(height);
                }
            }
            best.unwrap_or(GROUND_PLANE)
        };

        let mut compared = 0;
        for xi in -25..25i32 {
            for zi in -12..12i32 {
                let (x, z) = (xi as f32 * 900.0, zi as f32 * 700.0);
                for y in [0.0f32, 400.0, 900.0, 5_000.0] {
                    assert_eq!(
                        surface.height_at(x, z, y),
                        exhaustive(x, z, y),
                        "the index disagreed at ({x}, {z}) for something at {y}"
                    );
                    compared += 1;
                }
            }
        }
        assert!(compared > 4_000, "only {compared} points compared");
    }

    /// **A crowded cell cut finer answers exactly what the exhaustive walk
    /// does** (2026-10-12): thousands of small triangles packed into a corner
    /// of a wide set, as the remade sheets pack a canyon, so some cells take a
    /// [`SubGrid`]; some triangles wide enough for its `wide` list; both
    /// queries and a local support over the crowded corner, to the bit.
    #[test]
    fn a_crowded_cell_cut_finer_answers_as_the_exhaustive_walk() {
        let boxes = vec![SupportBox {
            min_x: -1_000.0,
            max_x: 1_000.0,
            min_z: -1_000.0,
            max_z: 1_000.0,
            top: 40.0,
        }];
        let mut polygons = Vec::new();
        // The set's extent, so the top grid's cells are wide.
        polygons.push([
            point(-60_000.0, 0.0, -60_000.0),
            point(-59_000.0, 0.0, -60_000.0),
            point(-60_000.0, 0.0, -59_000.0),
        ]);
        polygons.push([
            point(60_000.0, 0.0, 60_000.0),
            point(59_000.0, 0.0, 60_000.0),
            point(60_000.0, 0.0, 59_000.0),
        ]);
        for step in 0..6_000i32 {
            let x = (step % 80) as f32 * 31.0 - 1_200.0;
            let z = (step / 80) as f32 * 29.0 - 1_100.0;
            let size = 25.0 + (step % 7) as f32 * 9.0;
            polygons.push([
                point(x, (step % 5) as f32 * 30.0, z),
                point(x + size, (step % 3) as f32 * 40.0, z + size * 0.4),
                point(x - size * 0.3, (step % 4) as f32 * 25.0, z + size),
            ]);
        }
        // Wider ones, across many sub-cells of a crowded cell.
        for step in 0..12i32 {
            let x = step as f32 * 150.0 - 900.0;
            polygons.push([
                point(x, 60.0, -1_000.0),
                point(x + 1_400.0, 80.0, -800.0),
                point(x + 200.0, 70.0, 1_300.0),
            ]);
        }
        let surface = SupportSurface::new(boxes.clone(), polygons.clone());
        let crowded = surface.index.crowded.iter().flatten().count();
        assert!(crowded > 0, "no cell was cut finer: the test tests nothing");
        assert!(
            surface
                .index
                .crowded
                .iter()
                .flatten()
                .any(|grid| !grid.wide.is_empty()),
            "no candidate reached a crowded cell's wide list"
        );
        let walk = |x: f32, z: f32, keep: &dyn Fn(f32) -> bool| -> f32 {
            let mut best: Option<f32> = None;
            let mut consider = |height: f32| {
                if keep(height) && best.is_none_or(|previous| height > previous) {
                    best = Some(height);
                }
            };
            for shape in &boxes {
                if shape.contains(x, z) {
                    consider(shape.top);
                }
            }
            for polygon in &polygons {
                if let Some(height) = polygon_height_at(polygon, x, z, false) {
                    consider(height);
                }
            }
            best.unwrap_or(GROUND_PLANE)
        };
        let local = surface.local(-1_300.0, 1_400.0, -1_200.0, 1_400.0);
        let mut compared = 0;
        for i in 0..=90 {
            for j in 0..=90 {
                let x = -1_350.0 + i as f32 * 30.7;
                let z = -1_250.0 + j as f32 * 29.3;
                for y in [0.0f32, 45.0, 120.0, 3_000.0] {
                    let band = walk(x, z, &|h| (h - y).abs() <= SUPPORT_BAND);
                    let below = walk(x, z, &|h| h <= y);
                    assert_eq!(
                        surface.height_at(x, z, y).to_bits(),
                        band.to_bits(),
                        "at ({x}, {z}, {y})"
                    );
                    assert_eq!(
                        surface.height_below(x, z, y).to_bits(),
                        below.to_bits(),
                        "below ({x}, {z}, {y})"
                    );
                    assert_eq!(
                        local.height_at(x, z, y).to_bits(),
                        band.to_bits(),
                        "local at ({x}, {z}, {y})"
                    );
                    assert_eq!(
                        local.height_below(x, z, y).to_bits(),
                        below.to_bits(),
                        "local below ({x}, {z}, {y})"
                    );
                    compared += 1;
                }
            }
        }
        assert!(compared > 30_000, "only {compared} points compared");
    }

    /// **A region's local support answers exactly what the surface does**
    /// (N08): over a grid of points in several regions, some across cell
    /// edges and one off the candidates' bounds, with moving surfaces, at
    /// several heights; to the bit.
    #[test]
    fn a_local_support_answers_exactly_what_the_surface_does() {
        let mut boxes = Vec::new();
        let mut polygons = Vec::new();
        for step in 0..400i32 {
            let x = (step % 37) as f32 * 413.0 - 7_000.0;
            let z = (step % 23) as f32 * 377.0 - 4_000.0;
            let size = 150.0 + (step % 9) as f32 * 90.0;
            if step % 5 == 0 {
                boxes.push(SupportBox {
                    min_x: x,
                    max_x: x + size,
                    min_z: z,
                    max_z: z + size,
                    top: (step % 5) as f32 * 120.0,
                });
            }
            polygons.push([
                point(x, (step % 3) as f32 * 300.0, z),
                point(x + size, (step % 4) as f32 * 200.0, z + size * 0.3),
                point(x - size * 0.2, (step % 6) as f32 * 150.0, z + size),
            ]);
            // A sliver, nearly edge-on from above.
            polygons.push([
                point(x, 50.0, z),
                point(x + size, 60.0, z + 0.01),
                point(x + 2.0 * size, 70.0, z + 0.02),
            ]);
        }
        boxes.push(SupportBox {
            min_x: -40_000.0,
            max_x: 40_000.0,
            min_z: -40_000.0,
            max_z: 40_000.0,
            top: 100.0,
        });
        // Two wide polygons for `everywhere`: one over the regions, one in a
        // far corner that reaches none of them.
        polygons.push([
            point(-30_000.0, 200.0, -30_000.0),
            point(30_000.0, 220.0, -30_000.0),
            point(0.0, 240.0, 30_000.0),
        ]);
        polygons.push([
            point(-40_000.0, 300.0, -40_000.0),
            point(-20_000.0, 300.0, -40_000.0),
            point(-40_000.0, 300.0, -20_000.0),
        ]);
        let mut surface = SupportSurface::new(boxes, polygons);
        assert!(
            surface.index.everywhere.len() >= 3,
            "the wide candidates are in everywhere"
        );
        surface.set_moving(
            vec![slab(450.0, 300.0)],
            vec![[
                point(-200.0, 600.0, -200.0),
                point(400.0, 650.0, -100.0),
                point(0.0, 700.0, 500.0),
            ]],
        );
        let regions = [
            (-500.0, 300.0, -400.0, 400.0),
            (2_000.0, 2_800.0, 1_000.0, 1_900.0),
            (-7_400.0, -6_600.0, -4_300.0, -3_500.0),
            (9_000.0, 9_800.0, 6_000.0, 6_800.0),
            (10.0, 10.0, 20.0, 20.0),
        ];
        let mut compared = 0;
        let mut kept = 0;
        for (min_x, max_x, min_z, max_z) in regions {
            let local = surface.local(min_x, max_x, min_z, max_z);
            kept += local.kept();
            for i in 0..=16 {
                for j in 0..=16 {
                    let x = min_x + (max_x - min_x) * i as f32 / 16.0;
                    let z = min_z + (max_z - min_z) * j as f32 / 16.0;
                    for y in [0.0f32, 300.0, 650.0, 5_000.0] {
                        let a = surface.height_at(x, z, y);
                        let b = local.height_at(x, z, y);
                        assert_eq!(
                            a.to_bits(),
                            b.to_bits(),
                            "({x}, {z}) at {y}: {a} against {b}"
                        );
                        let a = surface.height_below(x, z, y);
                        let b = local.height_below(x, z, y);
                        assert_eq!(
                            a.to_bits(),
                            b.to_bits(),
                            "below ({x}, {z}) from {y}: {a} against {b}"
                        );
                        compared += 1;
                    }
                }
            }
            // Outside the region it is the surface's own query.
            assert_eq!(
                local.height_at(min_x - 1_000.0, min_z, 0.0).to_bits(),
                surface.height_at(min_x - 1_000.0, min_z, 0.0).to_bits()
            );
            assert_eq!(
                local.height_below(min_x - 1_000.0, min_z, 900.0).to_bits(),
                surface
                    .height_below(min_x - 1_000.0, min_z, 900.0)
                    .to_bits()
            );
        }
        assert!(compared > 5_000, "only {compared} points compared");
        assert!(
            kept > 0,
            "no region kept a candidate: the test tests nothing"
        );
    }

    /// **A wall contributes no support height.** Seen from above it has no area,
    /// and the barycentric solve would divide by zero rather than declining.
    #[test]
    fn a_vertical_polygon_declines_rather_than_dividing_by_zero() {
        let surface = SupportSurface::new(
            Vec::new(),
            vec![[
                point(0.0, 0.0, 0.0),
                point(1_000.0, 0.0, 0.0),
                point(0.0, 1_000.0, 0.0),
            ]],
        );
        assert_eq!(surface.height_at(500.0, 0.0, 0.0), GROUND_PLANE);
    }

    /// **An overhang holds nothing up from above** (W15): the same plane
    /// 600 units over a floor, wound up and wound down. Either facing is
    /// stood on before `RULE` version 55; from above, only the upward one,
    /// as both builds' descent takes a face. The control is the upward
    /// plane, which holds an actor up either way.
    #[test]
    fn only_an_upward_polygon_holds_an_actor_up_from_above() {
        let up = [
            point(0.0, 600.0, 0.0),
            point(0.0, 600.0, 1_000.0),
            point(1_000.0, 600.0, 0.0),
        ];
        let down = [up[0], up[2], up[1]];
        // The winding normal's y, as `projectiles::winding_normal` forms it.
        let normal_y =
            |[a, b, c]: [Vector3; 3]| (b.z - a.z) * (c.x - a.x) - (b.x - a.x) * (c.z - a.z);
        assert!(normal_y(up) > 0.0 && normal_y(down) < 0.0);
        for (polygon, upward) in [(up, true), (down, false)] {
            let mut surface = SupportSurface::new(Vec::new(), vec![polygon]);
            assert_eq!(
                surface.height_at(300.0, 300.0, 0.0),
                600.0,
                "either facing, before"
            );
            surface.set_from_above(true);
            let expected = if upward { 600.0 } else { GROUND_PLANE };
            assert_eq!(surface.height_at(300.0, 300.0, 0.0), expected);
            assert_eq!(surface.height_below(300.0, 300.0, 900.0), expected);
            let mut moving = SupportSurface::new(Vec::new(), Vec::new());
            moving.set_from_above(true);
            moving.set_moving(Vec::new(), vec![polygon]);
            assert_eq!(moving.height_at(300.0, 300.0, 0.0), expected, "moving too");
        }
    }

    /// **A Mech in a bore stands on the bore's floor** (the owner's checklist
    /// 27: med1scn1's road wants "a walkable tunnel" through range A, "tall
    /// enough for the tallest Mech"): the proof that a tunnel needs no change
    /// to the support, and what its mesh must keep to.
    ///
    /// Three surfaces over one point: the floor at 0 facing up, the bore's
    /// roof 16 m over it facing down, the mountain's own surface facing up
    /// over that. From above (`RULE` 55, what a flight runs) the roof holds
    /// nothing whatever its height, and the mountain's surface holds a Mech
    /// only where it lies within [`SUPPORT_BAND`] of its feet. So:
    ///
    /// - with 30 m of mountain over the road, a Mech on the floor, and one
    ///   that has jumped 12 m inside the bore, are both over the floor;
    /// - **thin rock is the trap**: with the mountain's surface 17 m over the
    ///   road (a metre of rock on the roof), a Mech on the floor still
    ///   stands, but its feet 7 m up are within the band of the surface and
    ///   it is put on top of the mountain. A portal must be cut as a face,
    ///   the rock over the road nowhere thinner than the band less the bore;
    /// - before `RULE` 55 the roof itself is a floor to feet within the band
    ///   (the control: either facing held an actor up).
    #[test]
    fn a_bore_holds_a_mech_on_its_floor_under_enough_rock() {
        let up = |y: f32| {
            [
                point(0.0, y, 0.0),
                point(0.0, y, 4_000.0),
                point(4_000.0, y, 0.0),
            ]
        };
        let down = |y: f32| {
            let [a, b, c] = up(y);
            [a, c, b]
        };
        let (x, z) = (1_000.0, 1_000.0);
        let bore = |rock: f32| {
            let mut surface =
                SupportSurface::new(Vec::new(), vec![up(0.0), down(1_600.0), up(rock)]);
            surface.set_from_above(true);
            surface
        };
        // Thirty metres of mountain over the road.
        let deep = bore(3_000.0);
        assert_eq!(deep.height_at(x, z, 0.0), 0.0, "standing in the bore");
        assert_eq!(deep.height_at(x, z, 1_200.0), 0.0, "a 12 m jump inside");
        assert_eq!(deep.settling_height(x, z, 0.0), 0.0);
        // On the mountain over the bore, a Mech stands on the mountain.
        assert_eq!(deep.height_at(x, z, 3_000.0), 3_000.0);
        // A metre of rock on the roof: the floor holds, a jump does not.
        let thin = bore(1_700.0);
        assert_eq!(thin.height_at(x, z, 0.0), 0.0);
        assert_eq!(thin.height_at(x, z, 699.0), 0.0);
        assert_eq!(thin.height_at(x, z, 700.0), 1_700.0, "within the band");
        // The control: without the facing, the roof is a floor to a jump.
        let mut either = SupportSurface::new(Vec::new(), vec![up(0.0), down(1_600.0)]);
        assert_eq!(either.height_at(x, z, 0.0), 0.0);
        assert_eq!(either.height_at(x, z, 600.0), 1_600.0);
        either.set_from_above(true);
        assert_eq!(either.height_at(x, z, 600.0), 0.0);
        assert_eq!(either.height_at(x, z, 1_500.0), 0.0);
    }

    /// **A destroyed static's surfaces hold nothing up** (W15): a box and
    /// a polygon removed by their own values; the box beside them, equal in
    /// all but its top, stays.
    #[test]
    fn a_removed_surface_holds_nothing_up() {
        let roof = SupportBox {
            min_x: 0.0,
            max_x: 1_000.0,
            min_z: 0.0,
            max_z: 1_000.0,
            top: 500.0,
        };
        let shed = SupportBox { top: 300.0, ..roof };
        let ramp = [
            point(2_000.0, 200.0, 0.0),
            point(2_000.0, 200.0, 1_000.0),
            point(3_000.0, 200.0, 0.0),
        ];
        let mut surface = SupportSurface::new(vec![roof, shed], vec![ramp]);
        assert_eq!(surface.height_at(500.0, 500.0, 0.0), 500.0);
        assert_eq!(surface.height_at(2_200.0, 200.0, 0.0), 200.0);
        assert_eq!(surface.remove(&[roof], &[ramp]), 2);
        assert_eq!(
            surface.height_at(500.0, 500.0, 0.0),
            300.0,
            "the shed stays"
        );
        assert_eq!(surface.height_at(2_200.0, 200.0, 0.0), GROUND_PLANE);
        assert_eq!(surface.remove(&[roof], &[ramp]), 0, "once");
        let local = surface.local(0.0, 3_000.0, 0.0, 1_000.0);
        assert_eq!(local.height_at(500.0, 500.0, 0.0), 300.0);
        assert_eq!(local.height_at(2_200.0, 200.0, 0.0), GROUND_PLANE);
    }

    /// **The normal is the face the height stands on** (ADR 0174, the
    /// slope the drive's pull reads): a polygon's plane, facing up whichever
    /// way it is wound; nothing for a box's top, the ground plane, or a
    /// point out of band; the face the height answers with where two are in
    /// band; and a moving polygon's as an indexed one's.
    #[test]
    fn the_normal_is_the_face_the_height_stands_on() {
        let ramp = [
            point(0.0, 0.0, 0.0),
            point(1_000.0, 1_000.0, 0.0),
            point(0.0, 0.0, 1_000.0),
        ];
        let flipped = [ramp[0], ramp[2], ramp[1]];
        let roof = SupportBox {
            min_x: 0.0,
            max_x: 1_000.0,
            min_z: 2_000.0,
            max_z: 3_000.0,
            top: 400.0,
        };
        let half = std::f32::consts::FRAC_1_SQRT_2;
        let up_the_ramp =
            |n: Vector3| (n.x + half).abs() < 1e-6 && (n.y - half).abs() < 1e-6 && n.z.abs() < 1e-6;
        for polygon in [ramp, flipped] {
            let surface = SupportSurface::new(vec![roof], vec![polygon]);
            let n = surface.normal_at(500.0, 100.0, 500.0).expect("the ramp");
            assert!(up_the_ramp(n), "{n:?}");
            assert_eq!(
                surface.normal_at(500.0, 2_500.0, 400.0),
                None,
                "a box's top"
            );
            assert_eq!(
                surface.normal_at(900.0, 900.0, 0.0),
                None,
                "the ground plane"
            );
            assert_eq!(
                surface.normal_at(500.0, 100.0, 5_000.0),
                None,
                "out of band"
            );
            let mut moving = SupportSurface::new(Vec::new(), Vec::new());
            moving.set_moving(Vec::new(), vec![polygon]);
            assert!(up_the_ramp(moving.normal_at(500.0, 100.0, 500.0).unwrap()));
        }
        // A lid over the ramp's middle: the lid where the height is the lid's,
        // the ramp where the lid is out of band.
        let lid = SupportBox {
            min_x: 400.0,
            max_x: 600.0,
            min_z: 0.0,
            max_z: 200.0,
            top: 1_400.0,
        };
        let surface = SupportSurface::new(vec![lid], vec![ramp]);
        assert_eq!(surface.height_at(500.0, 100.0, 500.0), 1_400.0);
        assert_eq!(surface.normal_at(500.0, 100.0, 500.0), None);
        assert_eq!(surface.height_at(500.0, 100.0, -200.0), 500.0);
        assert!(up_the_ramp(
            surface.normal_at(500.0, 100.0, -200.0).unwrap()
        ));
    }
}
