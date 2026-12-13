//! Where the relief is allowed: one in open ground, zero near anything a
//! mission put there.
//!
//! The inputs are a neutral struct of shapes on the ground plane ([`MaskInputs`]),
//! so this crate knows nothing of placements, node kinds or markers. G3 fills
//! it from world assembly; `mercs_app::relief_masks` fills it for the preview
//! today. Each shape keeps the ground flat within a clearance of itself, and
//! the relief then rises over a falloff:
//!
//! ```text
//! mask = min over shapes of fade(clamp((distance - clearance) / falloff, 0, 1))
//! ```
//!
//! with the same quintic [`crate::noise::fade`] the noise uses. Distance is
//! horizontal, in `x` and `z`, and is 1-Lipschitz for every shape, so the
//! mask's gradient never exceeds `FADE_SLOPE_MAX / falloff`. That is the
//! term the slope cap adds for the mask.
//!
//! **Everything is `f64`**, with `+`, `-`, `*`, `/` and `sqrt`, all exact or
//! correctly rounded under IEEE 754, so the mask is the same on every
//! machine. `min` over shapes does not depend on the order they are visited
//! in, which is what lets the grid index below change the visiting order
//! freely.

use std::collections::HashMap;

use crate::noise::fade;

/// A point on the ground plane, `[x, z]`, in world units.
pub type Point = [f64; 2];
/// A triangle on the ground plane: its corners' `[x, z]`.
pub type Triangle = [Point; 3];

/// An axis-aligned box's footprint on the ground plane.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Footprint {
    pub min: Point,
    pub max: Point,
}

/// A sphere's footprint: its centre's `[x, z]` and its radius.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Circle {
    pub centre: Point,
    pub radius: f64,
}

/// Everything the mask keeps flat, as shapes on the ground plane.
///
/// Neutral on purpose: G3 fills it from world assembly, and this crate never
/// learns what a placement or a marker is.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct MaskInputs {
    /// Structures' boxes: every placed collider's axis-aligned box.
    pub boxes: Vec<Footprint>,
    /// Structures' spheres: placements with no collider box, by their
    /// bounding sphere.
    pub spheres: Vec<Circle>,
    /// Road triangles: the horizontal triangles authored in the floor's plane.
    pub roads: Vec<Triangle>,
    /// Path-task routes, each a polyline through its points in order.
    pub routes: Vec<Vec<Point>>,
    /// Navigation markers.
    pub markers: Vec<Point>,
    /// Spawn points: where each actor of each group is placed.
    pub spawns: Vec<Point>,
    /// The footprints of authored kind-5 terrain sheets, as their triangles.
    pub sheets: Vec<Triangle>,
}

impl MaskInputs {
    /// How many shapes of each kind, in field order.
    #[must_use]
    pub fn counts(&self) -> [(&'static str, usize); 7] {
        [
            ("boxes", self.boxes.len()),
            ("spheres", self.spheres.len()),
            ("roads", self.roads.len()),
            (
                "route_segments",
                self.routes
                    .iter()
                    .map(|route| {
                        route
                            .len()
                            .saturating_sub(1)
                            .max(usize::from(!route.is_empty()))
                    })
                    .sum(),
            ),
            ("markers", self.markers.len()),
            ("spawns", self.spawns.len()),
            ("sheets", self.sheets.len()),
        ]
    }
}

/// How far each kind of shape keeps the ground flat, and how wide the rise
/// beyond it is. All in world units (centimetres).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MaskRules {
    pub structure_clearance: f64,
    pub road_clearance: f64,
    pub route_clearance: f64,
    pub marker_clearance: f64,
    pub spawn_clearance: f64,
    pub sheet_clearance: f64,
    /// The width of the rise from flat to full relief, for every kind.
    ///
    /// One width for all, because the slope cap takes the steepest mask
    /// slope, `FADE_SLOPE_MAX / falloff`, and a narrower falloff for one kind
    /// would lower the amplitude everywhere.
    pub falloff: f64,
}

impl MaskRules {
    /// Version 1 of the rule.
    ///
    /// - Structures: flat for 10 m beyond the box or sphere, so a building
    ///   stands on level ground with room to walk round it.
    /// - Roads: flat for 5 m either side, the verge.
    /// - Routes: flat for 15 m either side of a path task's line, wide
    ///   enough for the vehicles that drive them.
    /// - Markers and spawns: flat for 30 m round each, so a lance spawns and
    ///   a navigation point is reached on level ground.
    /// - Sheets: flat right up to the edge of the footprint, where W's
    ///   remade sheets meet the relief.
    /// - Falloff: 100 m for every kind.
    pub const V1: MaskRules = MaskRules {
        structure_clearance: 1_000.0,
        road_clearance: 500.0,
        route_clearance: 1_500.0,
        marker_clearance: 3_000.0,
        spawn_clearance: 3_000.0,
        sheet_clearance: 0.0,
        falloff: 10_000.0,
    };
}

impl Default for MaskRules {
    fn default() -> Self {
        MaskRules::V1
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Shape {
    Footprint(Footprint),
    Circle(Circle),
    Triangle(Triangle),
    Segment(Point, Point),
    Point(Point),
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Primitive {
    shape: Shape,
    clearance: f64,
    /// The thing the shape is part of, for recipe 3's rounding: each box,
    /// sphere, marker and spawn its own, a route's segments one, every road
    /// triangle one and every sheet triangle one. Two parts of one thing
    /// meet sharply, as they did; only different things are rounded.
    group: u32,
}

/// The groups every road triangle and every sheet triangle share.
const ROADS_GROUP: u32 = 0;
const SHEETS_GROUP: u32 = 1;

/// The grid cell the index buckets shapes in: 128 m.
const CELL: f64 = 12_800.0;
/// A shape whose reach covers more cells than this goes in the list every
/// query visits instead of the grid. A kind-5 sheet can be 100 km across.
const LARGE_CELLS: i64 = 1_024;

/// **How far recipe 3 rounds the creases** (N16): where two shapes are
/// within half a falloff of equally near, their distances meet in a smooth
/// minimum instead of a sharp one ([`Mask::smoothed`]), in units of the
/// falloff.
pub const CREASE_ROUNDING: f64 = 0.5;

/// The mask, built once from its inputs and then read anywhere.
#[derive(Debug, Clone, Default)]
pub struct Mask {
    primitives: Vec<Primitive>,
    falloff: f64,
    /// The smooth minimum's width in units of the falloff: `0.0` is the
    /// sharp `min` of recipes 1 and 2.
    rounding: f64,
    /// Shapes whose reach overlaps each cell, by cell.
    grid: HashMap<(i64, i64), Vec<u32>>,
    /// Shapes too large to bucket, visited by every query.
    large: Vec<u32>,
}

impl Mask {
    /// Build the mask for `inputs` under `rules`.
    ///
    /// Shapes that are not finite are dropped, so one bad vertex cannot
    /// spread `NaN` across a map.
    #[must_use]
    pub fn new(inputs: &MaskInputs, rules: &MaskRules) -> Mask {
        Mask::build(inputs, rules, 0.0)
    }

    /// **Recipe 3's mask** (N16): as [`Mask::new`], with the two nearest
    /// things' distances met in a smooth minimum `rounding` falloffs wide
    /// ([`CREASE_ROUNDING`]), so the straight crease where two things are
    /// equally near is rounded.
    ///
    /// ```text
    /// u = (distance - clearance) / falloff, per shape
    /// a = the least u; b = the least u of any other thing than a's
    /// s = a - h² rounding / 4,  h = max(rounding - (b - a), 0) / rounding
    /// mask = fade(clamp(s, 0, 1))
    /// ```
    ///
    /// A thing is each box, sphere, marker and spawn, each route's segments
    /// together, all the road triangles together and all the sheet
    /// triangles together. **Parts of one thing meet sharply, as in
    /// [`Mask::new`]**: a sheet of many triangles is many shapes at once
    /// equally near, and rounding between them would score a line out from
    /// every vertex they share.
    ///
    /// - **Never less flat than [`Mask::new`]**: `s ≤ a`, so what the sharp
    ///   mask holds flat stays flat, every clearance included; between two
    ///   shapes less than a falloff apart a little more is flat.
    /// - **Its slope keeps the cap's bound**: `∂s/∂a = 1 - h/2` and
    ///   `∂s/∂b = h/2` are both in `[0, 1]` and sum to one, so `s` is
    ///   1-Lipschitz as `a` and `b` are, and the mask's gradient stays under
    ///   `FADE_SLOPE_MAX / falloff`.
    /// - **Order-free**: the two least of a set do not depend on the order it
    ///   is visited in, so the grid may still visit shapes in any order.
    /// - A shape with `(distance - clearance) / falloff` of `1 + rounding` or
    ///   more cannot change `s` below one, so it is skipped exactly; the
    ///   grid's reach grows by `rounding` falloffs to match.
    #[must_use]
    pub fn smoothed(inputs: &MaskInputs, rules: &MaskRules, rounding: f64) -> Mask {
        let rounding = if rounding.is_finite() && rounding > 0.0 {
            rounding
        } else {
            0.0
        };
        Mask::build(inputs, rules, rounding)
    }

    fn build(inputs: &MaskInputs, rules: &MaskRules, rounding: f64) -> Mask {
        let mut primitives = Vec::new();
        let mut push = |shape: Shape, clearance: f64, group: u32| {
            if shape_is_finite(&shape) {
                primitives.push(Primitive {
                    shape,
                    clearance,
                    group,
                });
            }
        };
        let mut next_group = SHEETS_GROUP;
        let mut own = || {
            next_group += 1;
            next_group
        };
        for footprint in &inputs.boxes {
            push(
                Shape::Footprint(*footprint),
                rules.structure_clearance,
                own(),
            );
        }
        for circle in &inputs.spheres {
            push(Shape::Circle(*circle), rules.structure_clearance, own());
        }
        for triangle in &inputs.roads {
            push(
                Shape::Triangle(*triangle),
                rules.road_clearance,
                ROADS_GROUP,
            );
        }
        for route in &inputs.routes {
            let group = own();
            match route.as_slice() {
                [] => {}
                [only] => push(Shape::Point(*only), rules.route_clearance, group),
                points => {
                    for pair in points.windows(2) {
                        push(
                            Shape::Segment(pair[0], pair[1]),
                            rules.route_clearance,
                            group,
                        );
                    }
                }
            }
        }
        for point in &inputs.markers {
            push(Shape::Point(*point), rules.marker_clearance, own());
        }
        for point in &inputs.spawns {
            push(Shape::Point(*point), rules.spawn_clearance, own());
        }
        for triangle in &inputs.sheets {
            push(
                Shape::Triangle(*triangle),
                rules.sheet_clearance,
                SHEETS_GROUP,
            );
        }

        let falloff = if rules.falloff.is_finite() && rules.falloff > 0.0 {
            rules.falloff
        } else {
            1.0
        };
        let mut grid: HashMap<(i64, i64), Vec<u32>> = HashMap::new();
        let mut large = Vec::new();
        for (index, primitive) in primitives.iter().enumerate() {
            let reach = primitive.clearance.max(0.0) + falloff * (1.0 + rounding);
            let (min, max) = bounds(&primitive.shape);
            let x0 = cell_of(min[0] - reach);
            let x1 = cell_of(max[0] + reach);
            let z0 = cell_of(min[1] - reach);
            let z1 = cell_of(max[1] + reach);
            let span_x = x1.saturating_sub(x0).saturating_add(1);
            let span_z = z1.saturating_sub(z0).saturating_add(1);
            if span_x > LARGE_CELLS
                || span_z > LARGE_CELLS
                || span_x.saturating_mul(span_z) > LARGE_CELLS
            {
                large.push(index as u32);
                continue;
            }
            for cx in x0..=x1 {
                for cz in z0..=z1 {
                    grid.entry((cx, cz)).or_default().push(index as u32);
                }
            }
        }
        Mask {
            primitives,
            falloff,
            rounding,
            grid,
            large,
        }
    }

    /// The mask at `(x, z)`: zero on and near every shape, one in open
    /// ground, the quintic fade between.
    #[must_use]
    pub fn value(&self, x: f64, z: f64) -> f64 {
        if self.rounding > 0.0 {
            return self.smooth_value(x, z);
        }
        let mut mask: f64 = 1.0;
        let p = [x, z];
        let cell = (cell_of(x), cell_of(z));
        let near = self.grid.get(&cell).map_or(&[][..], Vec::as_slice);
        for index in near.iter().chain(self.large.iter()) {
            let primitive = &self.primitives[*index as usize];
            let distance = distance(&primitive.shape, p);
            let u = (distance - primitive.clearance) / self.falloff;
            if u >= 1.0 {
                continue;
            }
            let m = if u <= 0.0 { 0.0 } else { fade(u) };
            if m < mask {
                mask = m;
                if mask == 0.0 {
                    break;
                }
            }
        }
        mask
    }

    /// [`Mask::smoothed`]'s value: the two least normalised distances of
    /// different things met in a smooth minimum.
    ///
    /// `a` is the least over every shape and `b` the least over the shapes
    /// of every other thing than `a`'s, kept as the shapes are visited:
    /// a shape of `a`'s thing can only lower `a`; one of another thing below
    /// `a` makes `a`'s thing the runner-up; one of `b`'s thing can only lower
    /// `b`. Each update keeps both true of the shapes seen, so the result
    /// does not depend on the order.
    fn smooth_value(&self, x: f64, z: f64) -> f64 {
        let s = self.smooth_reach(x, z);
        if s >= 1.0 {
            1.0
        } else if s <= 0.0 {
            0.0
        } else {
            fade(s)
        }
    }

    /// **How far into its rise a point is, unfaded** (recipe 5's envelope,
    /// R8): the smoothed normalised distance `s` of [`Mask::smoothed`],
    /// before the fade, held to `[0, 1]`. Zero on and within every shape's
    /// clearance, one at a falloff and more from the nearest. `s` is
    /// 1-Lipschitz in world units over the falloff, so `s × falloff` is a
    /// distance a slope can be built on. The sharp mask (no rounding) gives
    /// the least shape's `u`, held the same way.
    #[must_use]
    pub fn reach(&self, x: f64, z: f64) -> f64 {
        if self.rounding > 0.0 {
            return self.smooth_reach(x, z).clamp(0.0, 1.0);
        }
        let mut least: f64 = 1.0;
        let p = [x, z];
        let cell = (cell_of(x), cell_of(z));
        let near = self.grid.get(&cell).map_or(&[][..], Vec::as_slice);
        for index in near.iter().chain(self.large.iter()) {
            let primitive = &self.primitives[*index as usize];
            let u = (distance(&primitive.shape, p) - primitive.clearance) / self.falloff;
            if u < least {
                least = u.max(0.0);
                if least == 0.0 {
                    break;
                }
            }
        }
        least
    }

    /// [`Mask::smoothed`]'s `s`: `0.0` held flat by a shape's clearance,
    /// `1.0` with no shape within reach, else the smooth minimum of the two
    /// least things' normalised distances.
    fn smooth_reach(&self, x: f64, z: f64) -> f64 {
        let k = self.rounding;
        let skip = 1.0 + k;
        let (mut a, mut a_group) = (f64::INFINITY, u32::MAX);
        let (mut b, mut b_group) = (f64::INFINITY, u32::MAX);
        let p = [x, z];
        let cell = (cell_of(x), cell_of(z));
        let near = self.grid.get(&cell).map_or(&[][..], Vec::as_slice);
        for index in near.iter().chain(self.large.iter()) {
            let primitive = &self.primitives[*index as usize];
            let u = (distance(&primitive.shape, p) - primitive.clearance) / self.falloff;
            if u >= skip {
                continue;
            }
            if u <= 0.0 {
                // `s ≤ a ≤ 0` whatever else is near: held flat.
                return 0.0;
            }
            let group = primitive.group;
            if group == a_group {
                a = a.min(u);
            } else if u < a {
                (b, b_group) = (a, a_group);
                (a, a_group) = (u, group);
            } else if group == b_group {
                b = b.min(u);
            } else if u < b {
                (b, b_group) = (u, group);
            }
        }
        if a >= skip {
            // No shape near: open ground (and `b - a` would be `∞ - ∞`).
            return 1.0;
        }
        let gap = b - a;
        if gap >= k {
            a
        } else {
            let h = (k - gap) / k;
            a - h * h * k * 0.25
        }
    }

    /// The smooth minimum's width, in falloffs: `0.0` for the sharp mask.
    #[must_use]
    pub fn rounding(&self) -> f64 {
        self.rounding
    }

    /// The width of the rise from flat to full relief.
    #[must_use]
    pub fn falloff(&self) -> f64 {
        self.falloff
    }

    /// How many shapes the mask holds.
    #[must_use]
    pub fn len(&self) -> usize {
        self.primitives.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.primitives.is_empty()
    }
}

fn cell_of(coordinate: f64) -> i64 {
    (coordinate / CELL).floor() as i64
}

fn shape_is_finite(shape: &Shape) -> bool {
    let finite = |p: &Point| p[0].is_finite() && p[1].is_finite();
    match shape {
        Shape::Footprint(f) => finite(&f.min) && finite(&f.max),
        Shape::Circle(c) => finite(&c.centre) && c.radius.is_finite(),
        Shape::Triangle(t) => t.iter().all(finite),
        Shape::Segment(a, b) => finite(a) && finite(b),
        Shape::Point(p) => finite(p),
    }
}

fn bounds(shape: &Shape) -> (Point, Point) {
    match shape {
        Shape::Footprint(f) => (
            [f.min[0].min(f.max[0]), f.min[1].min(f.max[1])],
            [f.min[0].max(f.max[0]), f.min[1].max(f.max[1])],
        ),
        Shape::Circle(c) => {
            let r = c.radius.max(0.0);
            (
                [c.centre[0] - r, c.centre[1] - r],
                [c.centre[0] + r, c.centre[1] + r],
            )
        }
        Shape::Triangle(t) => (
            [
                t[0][0].min(t[1][0]).min(t[2][0]),
                t[0][1].min(t[1][1]).min(t[2][1]),
            ],
            [
                t[0][0].max(t[1][0]).max(t[2][0]),
                t[0][1].max(t[1][1]).max(t[2][1]),
            ],
        ),
        Shape::Segment(a, b) => (
            [a[0].min(b[0]), a[1].min(b[1])],
            [a[0].max(b[0]), a[1].max(b[1])],
        ),
        Shape::Point(p) => (*p, *p),
    }
}

/// Horizontal distance from `p` to a shape; zero inside it.
fn distance(shape: &Shape, p: Point) -> f64 {
    match shape {
        Shape::Footprint(_) => {
            // Through `bounds`, so a box authored max-first still has an inside.
            let (min, max) = bounds(shape);
            let dx = (min[0] - p[0]).max(p[0] - max[0]).max(0.0);
            let dz = (min[1] - p[1]).max(p[1] - max[1]).max(0.0);
            (dx * dx + dz * dz).sqrt()
        }
        Shape::Circle(c) => (point_distance(c.centre, p) - c.radius.max(0.0)).max(0.0),
        Shape::Triangle(t) => triangle_distance(t, p),
        Shape::Segment(a, b) => segment_distance(*a, *b, p),
        Shape::Point(q) => point_distance(*q, p),
    }
}

fn point_distance(a: Point, p: Point) -> f64 {
    let dx = p[0] - a[0];
    let dz = p[1] - a[1];
    (dx * dx + dz * dz).sqrt()
}

fn segment_distance(a: Point, b: Point, p: Point) -> f64 {
    let vx = b[0] - a[0];
    let vz = b[1] - a[1];
    let wx = p[0] - a[0];
    let wz = p[1] - a[1];
    let length_squared = vx * vx + vz * vz;
    let t = if length_squared > 0.0 {
        ((wx * vx + wz * vz) / length_squared).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let dx = wx - vx * t;
    let dz = wz - vz * t;
    (dx * dx + dz * dz).sqrt()
}

/// Which side of the edge `a → b` the point `p` lies on: the `y` of the
/// cross product of the edge and `a → p` in the `x`-`z` plane.
fn side(a: Point, b: Point, p: Point) -> f64 {
    (b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0])
}

fn triangle_distance(t: &Triangle, p: Point) -> f64 {
    let s0 = side(t[0], t[1], p);
    let s1 = side(t[1], t[2], p);
    let s2 = side(t[2], t[0], p);
    let area = side(t[0], t[1], t[2]);
    // Inside, edges included, whichever way the triangle winds. A degenerate
    // triangle has no inside and is measured by its edges.
    if area != 0.0 {
        let inside = (s0 >= 0.0 && s1 >= 0.0 && s2 >= 0.0) || (s0 <= 0.0 && s1 <= 0.0 && s2 <= 0.0);
        if inside {
            return 0.0;
        }
    }
    segment_distance(t[0], t[1], p)
        .min(segment_distance(t[1], t[2], p))
        .min(segment_distance(t[2], t[0], p))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rules() -> MaskRules {
        MaskRules::V1
    }

    /// Audit step: 3 tests folded into one; each block is one of them, named in its
    /// assertion messages.
    #[test]
    fn the_rules_fixture_holds() {
        // an_empty_mask_is_one_everywhere
        {
            let mask = Mask::new(&MaskInputs::default(), &rules());
            assert_eq!(mask.value(0.0, 0.0), 1.0, "an_empty_mask_is_one_everywhere");
            assert_eq!(
                mask.value(-640_000.0, 640_000.0),
                1.0,
                "an_empty_mask_is_one_everywhere"
            );
        }
        // a_route_is_flat_along_its_whole_length
        {
            let inputs = MaskInputs {
                routes: vec![vec![[0.0, 0.0], [50_000.0, 0.0], [50_000.0, 50_000.0]]],
                ..MaskInputs::default()
            };
            let mask = Mask::new(&inputs, &rules());
            for i in 0..=100 {
                let t = f64::from(i) * 500.0;
                assert_eq!(
                    mask.value(t, 1_400.0),
                    0.0,
                    "a_route_is_flat_along_its_whole_length: first leg at {t}"
                );
                assert_eq!(
                    mask.value(51_400.0, t),
                    0.0,
                    "a_route_is_flat_along_its_whole_length: second leg at {t}"
                );
            }
            assert_eq!(
                mask.value(25_000.0, 20_000.0),
                1.0,
                "a_route_is_flat_along_its_whole_length"
            );
        }
        // non_finite_shapes_are_dropped
        {
            let inputs = MaskInputs {
                markers: vec![[f64::NAN, 0.0], [0.0, 0.0]],
                ..MaskInputs::default()
            };
            let mask = Mask::new(&inputs, &rules());
            assert_eq!(mask.len(), 1, "non_finite_shapes_are_dropped");
            assert_eq!(mask.value(10.0, 10.0), 0.0, "non_finite_shapes_are_dropped");
        }
    }

    #[test]
    fn a_box_is_flat_inside_and_through_its_clearance() {
        let inputs = MaskInputs {
            boxes: vec![Footprint {
                min: [100_000.0, -2_000.0],
                max: [104_000.0, 2_000.0],
            }],
            ..MaskInputs::default()
        };
        let mask = Mask::new(&inputs, &rules());
        assert_eq!(mask.value(102_000.0, 0.0), 0.0);
        // Just inside the clearance beyond the east wall.
        assert_eq!(mask.value(104_000.0 + 999.0, 0.0), 0.0);
        // Half-way through the falloff: the fade's midpoint.
        assert_eq!(mask.value(104_000.0 + 1_000.0 + 5_000.0, 0.0), 0.5);
        // Beyond the falloff.
        assert_eq!(mask.value(104_000.0 + 11_001.0, 0.0), 1.0);
    }

    #[test]
    fn triangles_are_flat_inside_whichever_way_they_wind() {
        let a = [0.0, 0.0];
        let b = [10_000.0, 0.0];
        let c = [0.0, 10_000.0];
        for triangle in [[a, b, c], [a, c, b]] {
            let inputs = MaskInputs {
                sheets: vec![triangle],
                ..MaskInputs::default()
            };
            let mask = Mask::new(&inputs, &rules());
            assert_eq!(mask.value(2_000.0, 2_000.0), 0.0);
            assert_eq!(mask.value(5_000.0, 5_000.0), 0.0, "on the hypotenuse");
            assert!(mask.value(5_100.0, 5_100.0) > 0.0);
            assert_eq!(mask.value(-10_001.0, 2_000.0), 1.0);
        }
    }

    #[test]
    fn large_shapes_are_found_everywhere_they_reach() {
        // A sheet 200 km across, far too big for the grid.
        let inputs = MaskInputs {
            sheets: vec![[
                [-10_000_000.0, -10_000_000.0],
                [10_000_000.0, -10_000_000.0],
                [-10_000_000.0, 10_000_000.0],
            ]],
            ..MaskInputs::default()
        };
        let mask = Mask::new(&inputs, &rules());
        assert_eq!(mask.large.len(), 1);
        assert_eq!(mask.value(640_000.0, -640_000.0), 0.0);
        assert_eq!(mask.value(9_000_000.0, 9_000_000.0), 1.0);
    }

    /// Two markers 120 m apart, and a sweep through the crease between them.
    fn two_markers() -> MaskInputs {
        MaskInputs {
            markers: vec![[0.0, 0.0], [12_000.0, 0.0]],
            ..MaskInputs::default()
        }
    }

    /// **Recipe 3's rounded mask is never less flat than the sharp one**: on
    /// a grid over a whole made-up mission, wherever the sharp mask is zero
    /// the rounded one is too, and it is nowhere higher.
    #[test]
    fn the_rounded_mask_never_lifts_what_the_sharp_one_holds() {
        let inputs = MaskInputs {
            boxes: vec![Footprint {
                min: [10_000.0, -2_000.0],
                max: [14_000.0, 2_000.0],
            }],
            roads: vec![[[0.0, -30_000.0], [40_000.0, -30_000.0], [0.0, -27_000.0]]],
            markers: vec![[0.0, 0.0], [5_000.0, 9_000.0]],
            spawns: vec![[30_000.0, 10_000.0]],
            ..MaskInputs::default()
        };
        let sharp = Mask::new(&inputs, &rules());
        let rounded = Mask::smoothed(&inputs, &rules(), CREASE_ROUNDING);
        let mut lower = 0;
        for i in -60..=120 {
            for j in -80..=80 {
                let (x, z) = (f64::from(i) * 500.0, f64::from(j) * 500.0);
                let (s, r) = (sharp.value(x, z), rounded.value(x, z));
                assert!(r <= s, "{r} > {s} at {x},{z}");
                if s == 0.0 {
                    assert_eq!(r, 0.0, "lifted at {x},{z}");
                }
                lower += usize::from(r < s);
            }
        }
        assert!(lower > 100, "the rounding changed only {lower} points");
    }

    /// **The crease is rounded**: across the line where two markers are
    /// equally near, the sharp mask's slope turns over in one step (a
    /// crease) and the rounded one's turns smoothly; and the rounded mask
    /// keeps the slope bound the cap relies on.
    #[test]
    fn the_rounded_mask_rounds_the_crease_and_keeps_the_bound() {
        let inputs = two_markers();
        let sharp = Mask::new(&inputs, &rules());
        let rounded = Mask::smoothed(&inputs, &rules(), CREASE_ROUNDING);
        // Along x through both markers at z = 4,000: the crease is at x = 6,000.
        let step = 10.0;
        let limit = crate::noise::FADE_SLOPE_MAX / rules().falloff;
        let bend = |mask: &Mask| {
            let mut greatest: f64 = 0.0;
            for i in 0..1_200 {
                let x = f64::from(i) * step;
                let (a, b, c) = (
                    mask.value(x - step, 4_000.0),
                    mask.value(x, 4_000.0),
                    mask.value(x + step, 4_000.0),
                );
                assert!(((c - b) / step).abs() <= limit * 1.000_001, "slope at {x}");
                greatest = greatest.max((a - 2.0 * b + c).abs() / (step * step));
            }
            greatest
        };
        let (sharp_bend, rounded_bend) = (bend(&sharp), bend(&rounded));
        println!("greatest bend: sharp {sharp_bend:e}, rounded {rounded_bend:e}");
        assert!(
            rounded_bend * 4.0 < sharp_bend,
            "rounded {rounded_bend:e} against sharp {sharp_bend:e}"
        );
        assert_eq!(rounded.rounding(), CREASE_ROUNDING);
        assert_eq!(sharp.rounding(), 0.0);
    }

    /// **Parts of one thing are not rounded**: a sheet of four triangles
    /// sharing vertices, alone, gives the sharp mask to the bit, where a
    /// rounding between its own triangles would lower the ground along every
    /// line out of a shared vertex. Two sheets are one thing too.
    #[test]
    fn one_thing_s_parts_meet_sharply() {
        let (a, b, c, d, e) = (
            [0.0, 0.0],
            [10_000.0, 0.0],
            [10_000.0, 10_000.0],
            [0.0, 10_000.0],
            [5_000.0, 5_000.0],
        );
        let inputs = MaskInputs {
            sheets: vec![[a, b, e], [b, c, e], [c, d, e], [d, a, e]],
            roads: vec![[[40_000.0, 0.0], [50_000.0, 0.0], [40_000.0, 3_000.0]]],
            routes: vec![vec![
                [-30_000.0, 0.0],
                [-30_000.0, 20_000.0],
                [-20_000.0, 30_000.0],
            ]],
            ..MaskInputs::default()
        };
        let sharp = Mask::new(&inputs, &rules());
        let rounded = Mask::smoothed(&inputs, &rules(), CREASE_ROUNDING);
        for i in -80..=120 {
            for j in -60..=80 {
                let (x, z) = (f64::from(i) * 350.0, f64::from(j) * 350.0);
                assert_eq!(
                    sharp.value(x, z).to_bits(),
                    rounded.value(x, z).to_bits(),
                    "{x},{z}"
                );
            }
        }
    }

    /// The rounded mask does not depend on the order shapes are given in.
    #[test]
    fn the_rounded_mask_is_order_free() {
        let mut inputs = two_markers();
        inputs.markers.push([6_000.0, 9_000.0]);
        let forward = Mask::smoothed(&inputs, &rules(), CREASE_ROUNDING);
        inputs.markers.reverse();
        let backward = Mask::smoothed(&inputs, &rules(), CREASE_ROUNDING);
        for i in -50..150 {
            for j in -50..150 {
                let (x, z) = (f64::from(i) * 137.0, f64::from(j) * 151.0);
                assert_eq!(
                    forward.value(x, z).to_bits(),
                    backward.value(x, z).to_bits(),
                    "{x},{z}"
                );
            }
        }
    }

    #[test]
    fn the_mask_is_one_lipschitz_in_distance() {
        // The cap relies on the mask's slope never exceeding
        // FADE_SLOPE_MAX / falloff. Walk out from a sphere and check it.
        let inputs = MaskInputs {
            spheres: vec![Circle {
                centre: [300_000.0, -200_000.0],
                radius: 2_500.0,
            }],
            ..MaskInputs::default()
        };
        let mask = Mask::new(&inputs, &rules());
        let step = 10.0;
        let limit = crate::noise::FADE_SLOPE_MAX / rules().falloff;
        let mut previous = mask.value(300_000.0, -200_000.0);
        for i in 1..1_200 {
            let x = 300_000.0 + f64::from(i) * step;
            let value = mask.value(x, -200_000.0);
            let slope = (value - previous) / step;
            assert!(slope <= limit * 1.000_001, "{slope} > {limit} at {x}");
            previous = value;
        }
    }
}
