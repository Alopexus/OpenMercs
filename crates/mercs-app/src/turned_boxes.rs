//! **A turned box collider measured in its own frame** (ADR 0203; the
//! owner's net game on FREB, checklist 21: "invisible platforms that block
//! weapon fire and can be stood upon by players along the sides of the
//! bridges between the plateaus").
//!
//! **Both original builds box a node of kind 0 or 1 by its transformed
//! vertices' world box.** The 16-bit build's `0x10004934` writes each
//! vertex's world position (the node's whole matrix, its turn included)
//! into the vertex record's `+0x0C`..`+0x14`; `0x10019E70` takes the box at
//! the object's `+0x4C` over those (refreshed by `0x10019D1F`); the slab test
//! `0x10017F60`, which shots (`0x10018AD5`) and a Mech's swept movement
//! (`0x10018CEC`) reach for kinds 0 and 1, runs three world-axis slabs over
//! it; and the support query's kind-0 arm (`0x10017E21` into `0x10017E85`)
//! tests the point's `x` and `z` against the same box and answers its top.
//! The 8-bit build does the same in 16.16 (`0x1001FF40`, `0x10012700`,
//! `0x10011010`, `0x10010F70`). So a box turned off the world's axes
//! collides, and holds a Mech up, over the whole of the axis-aligned box
//! round it: [`crate::world`]'s support boxes and box colliders, which are
//! that reading, and what [`TurnedBoxes::World`] keeps (every recording
//! made before `RULE` 102, and `MERCS_TURNED_BOXES=world`).
//!
//! **FREB's bridges are such boxes.** `FREBARE1` lays each bridge between
//! the plateaus as a run of kind-0 decks, 30 x 60 x 1 m slabs whose top is
//! 148.9 m up; 26 of its 42 are turned 20 to 50 degrees, so each is boxed
//! at up to 62 x 65 m and the box reaches 29.5 m beside the deck it draws:
//! a floor in the air on both sides of every turned bridge, which stops a
//! shot (once the shot meets the deck's sphere) and holds a Mech up.
//!
//! **[`TurnedBoxes::OwnFrame`] measures such a box in the node's own
//! frame**: the vertices' box along the node's own axes, which for FREB's
//! decks is exactly the slab they draw. It stops a shot and a Mech as a
//! closed set of twelve outward faces under the world box (which stays the
//! root the descent starts from, as a kind-5 node's does), and holds a Mech
//! up by its upward faces. Nothing else about the piece changes: its sphere,
//! its world box, its key and category, and the relief's masks
//! ([`crate::relief_masks`] keeps its world box's footprint). A box that is
//! not turned (every axis on a world axis, a quarter turn included) is its
//! own world box already and is left as it is.
//!
//! **Standing boxes only** (`RULE` 102, the owner's "Standing 26 now,
//! moving later"): a box a path task moves (its placement in a path task's
//! subtree, [`crate::world`]'s `moved_by`) keeps its world box collider
//! under either value (and, moving, holds nothing up under either). The
//! campaign's 50 turned boxes in 15 scenes are 26 standing in 8 (measured
//! in their own frame) and 24 moving.

use mercs_assets::mesh::MeshVertex;
use mercs_formats::bwd_scene::Matrix4;
use mercs_sim::movement::Vector3;

/// **How a box collider turned off the world's axes is measured.**
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TurnedBoxes {
    /// Both original builds': the world box of its transformed vertices,
    /// for shots, a Mech's movement and the support alike.
    #[default]
    World,
    /// Its own frame's box (ADR 0203): the faces of the box along the
    /// node's own axes, which a turned deck draws.
    OwnFrame,
}

/// How far an axis may lean off a world axis and still be on it: the
/// cosine's distance from one. FREB's turns are 20 degrees and more; a
/// matrix written by hand at a quarter turn carries rounding far below this.
const ON_AXIS: f64 = 1e-4;

/// How far past the world box's footprint an upward face may reach before
/// [`OwnBox::upward_within`] cuts it, in world units: a centimetre.
const CLIP_SLACK: f32 = 1.0;

/// **A box in its node's own frame**: its eight corners and its twelve
/// faces, each wound so its winding normal points out of the box (the
/// facing the shot test culls by, `mercs_sim::projectiles`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OwnBox {
    pub corners: [Vector3; 8],
    pub faces: [[Vector3; 3]; 12],
}

impl OwnBox {
    /// The faces that hold a Mech up: those whose winding normal points up
    /// (the support takes a polygon only from above, W15).
    pub fn upward(&self) -> impl Iterator<Item = [Vector3; 3]> + '_ {
        self.faces
            .iter()
            .copied()
            .filter(|face| winding_normal(face).y > 0.0)
    }

    /// **The upward faces within the world box's footprint** (`min_x` to
    /// `max_x`, `min_z` to `max_z`): what holds a Mech up. A shot and a
    /// Mech's movement meet the own faces only inside the world box, the
    /// root the descent starts from; the support has no such root, so its
    /// faces are clipped to the footprint here. The own box of a piece that
    /// is not itself a box (a storage tank's cylinder) reaches past the
    /// world box at its corners, and unclipped would hold a Mech up beside
    /// the piece where both builds' box holds nothing: so the own frame
    /// only ever takes floor away (the census, ADR 0203, `wol2scn1`'s
    /// tanks).
    #[must_use]
    pub fn upward_within(
        &self,
        min_x: f32,
        max_x: f32,
        min_z: f32,
        max_z: f32,
    ) -> Vec<[Vector3; 3]> {
        let mut out = Vec::new();
        for face in self.upward() {
            let mut polygon: Vec<Vector3> = face.to_vec();
            // Each of the footprint's four sides in turn (Sutherland and
            // Hodgman): keep the side's inside and cut each crossing edge,
            // its height carried along the edge (the face is a plane).
            // A centimetre's slack, so a face whose corner is the world
            // box's own extreme, a hair outside it in `f32`, is left whole
            // (a cut there would part the deck's two triangles along their
            // diagonal by a crack a point on it falls through).
            for (axis_x, bound, keep_below) in [
                (true, min_x - CLIP_SLACK, false),
                (true, max_x + CLIP_SLACK, true),
                (false, min_z - CLIP_SLACK, false),
                (false, max_z + CLIP_SLACK, true),
            ] {
                let along = |p: &Vector3| if axis_x { p.x } else { p.z };
                let inside = |p: &Vector3| {
                    if keep_below {
                        along(p) <= bound
                    } else {
                        along(p) >= bound
                    }
                };
                let mut kept = Vec::with_capacity(polygon.len() + 1);
                for (i, a) in polygon.iter().enumerate() {
                    let b = &polygon[(i + 1) % polygon.len()];
                    if inside(a) {
                        kept.push(*a);
                    }
                    if inside(a) != inside(b) {
                        let t = (bound - along(a)) / (along(b) - along(a));
                        kept.push(Vector3 {
                            x: a.x + (b.x - a.x) * t,
                            y: a.y + (b.y - a.y) * t,
                            z: a.z + (b.z - a.z) * t,
                        });
                    }
                }
                polygon = kept;
                if polygon.len() < 3 {
                    break;
                }
            }
            // A fan from the first corner keeps the face's winding.
            for i in 1..polygon.len().saturating_sub(1) {
                out.push([polygon[0], polygon[i], polygon[i + 1]]);
            }
        }
        out
    }

    /// The footprint's area in square world units: the box's extent along
    /// its two axes nearest the ground, for a box turned about `y` alone.
    #[must_use]
    pub fn footprint_area(&self) -> f64 {
        let mut area = 0.0f64;
        for face in self.upward() {
            let [a, b, c] = face;
            area += 0.5
                * (f64::from(b.x - a.x) * f64::from(c.z - a.z)
                    - f64::from(c.x - a.x) * f64::from(b.z - a.z))
                .abs();
        }
        area
    }
}

/// A triangle's winding normal, `(b - a) x (c - a)`, as
/// `mercs_sim::projectiles`' `winding_normal` takes it (not normalised).
fn winding_normal(face: &[Vector3; 3]) -> Vector3 {
    let [a, b, c] = face;
    Vector3 {
        x: (b.y - a.y) * (c.z - a.z) - (b.z - a.z) * (c.y - a.y),
        y: (b.z - a.z) * (c.x - a.x) - (b.x - a.x) * (c.z - a.z),
        z: (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x),
    }
}

/// **The box of `vertices` (world positions) in the frame `frame` turns
/// its model by**, or `None` when the frame is not turned off the world's
/// axes (its box is its world box) or there are no vertices.
///
/// The frame's axes are its matrix's columns (world = matrix x local), so
/// a vertex's coordinate along each is its dot product with the column;
/// the build's scale, if any, is divided out of each axis.
#[must_use]
pub fn own_box(vertices: &[MeshVertex], frame: &Matrix4) -> Option<OwnBox> {
    let r = frame.rows;
    let mut axes = [[0.0f64; 3]; 3];
    for (column, axis) in axes.iter_mut().enumerate() {
        let v = [r[0][column], r[1][column], r[2][column]];
        let length = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
        if length <= f64::EPSILON {
            return None;
        }
        *axis = [v[0] / length, v[1] / length, v[2] / length];
    }
    let on_a_world_axis = |axis: &[f64; 3]| {
        axis.iter()
            .any(|component| (component.abs() - 1.0).abs() <= ON_AXIS)
    };
    if axes.iter().all(on_a_world_axis) || vertices.is_empty() {
        return None;
    }
    let mut low = [f64::MAX; 3];
    let mut high = [f64::MIN; 3];
    for vertex in vertices {
        let p = [
            f64::from(vertex.x),
            f64::from(vertex.y),
            f64::from(vertex.z),
        ];
        for (index, axis) in axes.iter().enumerate() {
            let along = p[0] * axis[0] + p[1] * axis[1] + p[2] * axis[2];
            low[index] = low[index].min(along);
            high[index] = high[index].max(along);
        }
    }
    // Corner `i`: bit 0 takes the first axis's high end, bit 1 the
    // second's, bit 2 the third's.
    let corner = |i: usize| {
        let pick = |index: usize| {
            if i & (1 << index) != 0 {
                high[index]
            } else {
                low[index]
            }
        };
        let (u, v, w) = (pick(0), pick(1), pick(2));
        let world = |component: usize| {
            u * axes[0][component] + v * axes[1][component] + w * axes[2][component]
        };
        Vector3 {
            x: world(0) as f32,
            y: world(1) as f32,
            z: world(2) as f32,
        }
    };
    let corners: [Vector3; 8] = std::array::from_fn(corner);
    let centre = {
        let mut sum = [0.0f32; 3];
        for c in &corners {
            sum[0] += c.x;
            sum[1] += c.y;
            sum[2] += c.z;
        }
        Vector3 {
            x: sum[0] / 8.0,
            y: sum[1] / 8.0,
            z: sum[2] / 8.0,
        }
    };
    // The six sides as corner quads, each split in two and wound out.
    const SIDES: [[usize; 4]; 6] = [
        [0, 2, 6, 4], // the first axis's low end
        [1, 3, 7, 5], // its high end
        [0, 1, 5, 4], // the second axis's low end
        [2, 3, 7, 6], // its high end
        [0, 1, 3, 2], // the third axis's low end
        [4, 5, 7, 6], // its high end
    ];
    let mut faces = [[Vector3 {
        x: 0.0,
        y: 0.0,
        z: 0.0,
    }; 3]; 12];
    for (side, quad) in SIDES.iter().enumerate() {
        let [a, b, c, d] = quad.map(|i| corners[i]);
        let middle = Vector3 {
            x: (a.x + b.x + c.x + d.x) / 4.0,
            y: (a.y + b.y + c.y + d.y) / 4.0,
            z: (a.z + b.z + c.z + d.z) / 4.0,
        };
        let out = Vector3 {
            x: middle.x - centre.x,
            y: middle.y - centre.y,
            z: middle.z - centre.z,
        };
        for (half, triangle) in [[a, b, c], [a, c, d]].into_iter().enumerate() {
            let normal = winding_normal(&triangle);
            let facing = normal.x * out.x + normal.y * out.y + normal.z * out.z;
            faces[side * 2 + half] = if facing >= 0.0 {
                triangle
            } else {
                [triangle[0], triangle[2], triangle[1]]
            };
        }
    }
    Some(OwnBox { corners, faces })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A frame turned `degrees` about `y` and carried to `at`, as the
    /// scene's matrices are laid out (world = matrix x local).
    fn turned(degrees: f64, at: [f64; 3]) -> Matrix4 {
        let (s, c) = degrees.to_radians().sin_cos();
        Matrix4 {
            rows: [
                [c, 0.0, s, at[0]],
                [0.0, 1.0, 0.0, at[1]],
                [-s, 0.0, c, at[2]],
                [0.0, 0.0, 0.0, 1.0],
            ],
        }
    }

    /// FREB's deck, a 30 x 60 x 1 m slab whose top is 148.91 m up, its
    /// eight corners carried into the world by `frame`.
    fn deck(frame: &Matrix4) -> Vec<MeshVertex> {
        let mut out = Vec::new();
        for x in [-1_500.0, 1_500.0] {
            for y in [14_791.0, 14_891.0] {
                for z in [-3_000.0, 3_000.0] {
                    let r = frame.rows;
                    let world =
                        |row: usize| r[row][0] * x + r[row][1] * y + r[row][2] * z + r[row][3];
                    out.push(MeshVertex::at(
                        world(0) as f32,
                        world(1) as f32,
                        world(2) as f32,
                    ));
                }
            }
        }
        out
    }

    fn inside(face: &[Vector3; 3], x: f32, z: f32) -> bool {
        let [a, b, c] = face;
        let side = |p: &Vector3, q: &Vector3| (q.x - p.x) * (z - p.z) - (q.z - p.z) * (x - p.x);
        let (d1, d2, d3) = (side(a, b), side(b, c), side(c, a));
        !((d1 < 0.0 || d2 < 0.0 || d3 < 0.0) && (d1 > 0.0 || d2 > 0.0 || d3 > 0.0))
    }

    /// **A deck turned 40 degrees is measured as the slab it draws.** Its
    /// own box's footprint is the deck's 1,800 m², where the world box's
    /// is 4,016 m²; its top is held up where the deck is, and not 20 m
    /// beside it, inside the world box.
    #[test]
    fn a_turned_deck_is_the_slab_it_draws() {
        let frame = turned(40.0, [18_000.0, 0.0, 15_000.0]);
        let vertices = deck(&frame);
        let own = own_box(&vertices, &frame).expect("the deck is turned");
        let area_m2 = own.footprint_area() / 1e4;
        assert!((area_m2 - 1_800.0).abs() < 1.0, "{area_m2}");
        let (mut x0, mut x1, mut z0, mut z1) = (f32::MAX, f32::MIN, f32::MAX, f32::MIN);
        for v in &vertices {
            x0 = x0.min(v.x);
            x1 = x1.max(v.x);
            z0 = z0.min(v.z);
            z1 = z1.max(v.z);
        }
        let world_m2 = f64::from((x1 - x0) * (z1 - z0)) / 1e4;
        assert!((world_m2 - 4_016.0).abs() < 2.0, "{world_m2}");
        let upward: Vec<_> = own.upward().collect();
        assert_eq!(upward.len(), 2, "the top's two halves");
        assert!(
            upward
                .iter()
                .all(|f| f.iter().all(|c| (c.y - 14_891.0).abs() < 0.5))
        );
        // The deck's middle is held up.
        assert!(upward.iter().any(|f| inside(f, 18_000.0, 15_000.0)));
        // A corner of the world box, inside it and off the deck, is not.
        assert!(!upward.iter().any(|f| inside(f, x0 + 300.0, z0 + 300.0)));
    }

    /// **Every face is wound out of the box**, so the shot test, which
    /// culls a face whose normal does not oppose the shot, meets each side
    /// from outside.
    #[test]
    fn every_face_is_wound_out() {
        let frame = turned(-20.0, [0.0, 0.0, -50_000.0]);
        let own = own_box(&deck(&frame), &frame).expect("turned");
        let centre = own.corners.iter().fold([0.0f32; 3], |s, c| {
            [s[0] + c.x / 8.0, s[1] + c.y / 8.0, s[2] + c.z / 8.0]
        });
        for face in &own.faces {
            let n = winding_normal(face);
            let m = [
                (face[0].x + face[1].x + face[2].x) / 3.0 - centre[0],
                (face[0].y + face[1].y + face[2].y) / 3.0 - centre[1],
                (face[0].z + face[1].z + face[2].z) / 3.0 - centre[2],
            ];
            assert!(n.x * m[0] + n.y * m[1] + n.z * m[2] > 0.0, "{face:?}");
        }
    }

    /// **A box on the world's axes is left as it is**: unturned, a quarter
    /// turn and a half turn are their own world box already.
    #[test]
    fn a_box_on_the_world_axes_is_its_world_box() {
        for degrees in [0.0, 90.0, 180.0, -90.0] {
            let frame = turned(degrees, [1_000.0, 0.0, 2_000.0]);
            assert!(own_box(&deck(&frame), &frame).is_none(), "{degrees}");
        }
        let frame = turned(30.0, [0.0; 3]);
        assert!(own_box(&[], &frame).is_none(), "no vertices");
    }

    /// **The support never reaches past the world box.** A storage tank
    /// (`wol2scn1`'s `S_1BSTNK`, 12.5 m across and 33.7 m long on its side,
    /// its ends narrowing, turned 48 degrees): its own box's flat top reaches past
    /// the box of its vertices at two corners, and clipped to that box's
    /// footprint it holds nothing up outside it; FREB's deck, a box, is
    /// its whole top either way.
    #[test]
    fn the_support_stays_within_the_world_box() {
        let world_box = |vertices: &[MeshVertex]| {
            vertices.iter().fold(
                (f32::MAX, f32::MIN, f32::MAX, f32::MIN),
                |(x0, x1, z0, z1), v| (x0.min(v.x), x1.max(v.x), z0.min(v.z), z1.max(v.z)),
            )
        };
        let area = |faces: &[[Vector3; 3]]| -> f64 {
            faces
                .iter()
                .map(|[a, b, c]| {
                    0.5 * (f64::from(b.x - a.x) * f64::from(c.z - a.z)
                        - f64::from(c.x - a.x) * f64::from(b.z - a.z))
                    .abs()
                })
                .sum()
        };
        let frame = turned(48.0, [11_600.0, 0.0, 4_900.0]);
        let r = frame.rows;
        let mut tank = Vec::new();
        let mut point = |x: f64, y: f64, z: f64| {
            let world = |row: usize| r[row][0] * x + r[row][1] * y + r[row][2] * z + r[row][3];
            tank.push(MeshVertex::at(
                world(0) as f32,
                world(1) as f32,
                world(2) as f32,
            ));
        };
        // The barrel, and its ends drawn to a point on its axis: in plan a
        // barrel with pointed ends, whose own box's corners nothing fills.
        for z in [-1_200.0, 1_200.0] {
            for k in 0..16 {
                let angle = f64::from(k) * std::f64::consts::TAU / 16.0;
                point(625.0 * angle.cos(), 625.0 + 625.0 * angle.sin(), z);
            }
        }
        point(0.0, 625.0, -1_685.0);
        point(0.0, 625.0, 1_685.0);
        let own = own_box(&tank, &frame).expect("turned");
        let (x0, x1, z0, z1) = world_box(&tank);
        let reaches_past = own
            .upward()
            .flatten()
            .any(|p| p.x < x0 - 1.0 || p.x > x1 + 1.0 || p.z < z0 - 1.0 || p.z > z1 + 1.0);
        assert!(
            reaches_past,
            "the tank's own top reaches past its world box"
        );
        let clipped = own.upward_within(x0, x1, z0, z1);
        assert!(!clipped.is_empty());
        for p in clipped.iter().flatten() {
            assert!(
                p.x >= x0 - 1.01 && p.x <= x1 + 1.01 && p.z >= z0 - 1.01 && p.z <= z1 + 1.01,
                "{p:?}"
            );
            assert!((p.y - 1_250.0).abs() < 0.5, "the tank's top: {p:?}");
        }
        let whole: Vec<[Vector3; 3]> = own.upward().collect();
        assert!(
            area(&clipped) < area(&whole) - 10_000.0,
            "a square metre and more taken off"
        );
        let frame = turned(40.0, [0.0, 0.0, 0.0]);
        let vertices = deck(&frame);
        let own = own_box(&vertices, &frame).expect("turned");
        let (x0, x1, z0, z1) = world_box(&vertices);
        let clipped = own.upward_within(x0, x1, z0, z1);
        let whole: Vec<[Vector3; 3]> = own.upward().collect();
        assert!(
            (area(&clipped) - area(&whole)).abs() < 1.0,
            "the deck's whole top"
        );
    }
}
