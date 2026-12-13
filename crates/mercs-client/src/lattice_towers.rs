//! **mcc1's and mcc2's lattice towers as real lattice geometry** (wave 5,
//! V13; the owner's Q16 of stage 8: "fine for classic, lets redo the
//! lattice for enhanced, perhaps with real geometry to get a better look as
//! the lattice image was a cheap solution for era computers, while we can do
//! a bit better now.").
//!
//! **What the archive draws.** The control towers `S_ATFBSI` (`MCC1ARE3`
//! #3 on mcc1scn1, `MCC2ARE2` #4 and `MCC2ARE4` #4 on mcc2scn1) stand on a
//! frustum of four keyed panels, 51.6 m tall, 40.8 m square at the ground
//! and 29.3 m at the top, each panel drawn twice (an outer face and a
//! reversed twin 5 cm inside it). Their class 2 word `0x24C6` names channel
//! `0x1C6`, one keyed image here (`M1TWLEGS` on mcc1, `UTRWLD13` on mcc2, the
//! same 64 x 64 alpha, 55% clear): a braced panel whose bars, laid on the
//! panel by the face's texels (mode 2, V rebased), are a top bar, a bottom
//! bar, a horizontal at 0.43 of the height through the crossing of an X
//! drawn corner to corner, and legs that widen from almost nothing at the
//! top to about 6 m at the ground. A destroyed tower shows its stump
//! `SAATFBSI` and seven thrown parts `SCFTFBSI`, crumpled faces wearing the
//! same image at other scales. V12 ([`crate::class2_world`]) draws them
//! keyed, which Classic keeps.
//!
//! **What this builds, under Enhanced only**, at load and from the archive's
//! own faces (no package, no file: so it reaches a flight whatever
//! `MERCS_WORLD_ASSETS` says):
//! - **a standing tower's frustum** (a drawn block whose lattice faces hold
//!   four outer panels about a vertical axis) **as a structure**: four
//!   L-angle legs on the frustum's edges, their flanges in the two panels'
//!   planes, tapering from [`LEG_BOTTOM`] at the ground to [`LEG_TOP`],
//!   each widened below [`FOOT_HEIGHT`] by a gusset foot as the image's
//!   band widens; on each panel a top ring, a bottom ring, the X from the
//!   top corners down onto the feet ([`FOOT_INSET`]) and a mid ring
//!   through its crossing, T-section members of the widths measured
//!   from the image on the model, each set back behind the legs so no two
//!   members share a plane. The outer faces lie in the archive's panel
//!   planes, so the silhouette is the archive's;
//! - **any other lattice face** (the stump and the thrown parts) **as its
//!   image's bars**: each bar of [`BARS`] (measured on the 64 x 64 image)
//!   laid on the face through its own texels, tile by tile, clipped to the
//!   face and given depth behind it, so a crumpled panel shows bent
//!   members where it showed their picture.
//!
//! Every member wears **painted steel**: the face's own keyed image with its
//! clear texels filled from the nearest painted ones, so the archive's
//! colour and its weathering ([`painted_steel`]). They are drawn through
//! [`crate::world_assets`]' substitutes, so the GPU world draws them in
//! place of the keyed faces' run, a destroyed tower's reveal and a thrown
//! part's flight move them as they moved the keyed faces, and **they cast
//! the modern shadow** the keyed faces could not (ADR 0064, Consequences).
//! The tank and the rest of each block keep the archive's faces and images.
//!
//! [`LEVER`]`=keyed` keeps V12's keyed faces under Enhanced; **Classic keeps
//! them always**. The CPU stage, which draws no substitute, keeps them too.
//! Nothing here reaches the simulation: a structure collides with its box,
//! measured from the archive's vertices, as before.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::ops::Range;
use std::path::PathBuf;
use std::sync::Arc;

use mercs_app::world::MissionWorld;
use mercs_assets::mesh::{self, Mesh};
use mercs_assets::scene::{self, SCENE_BASIS};
use mercs_formats::poly::{self, SurfaceClass};
use mercs_formats::prj_directory;
use mercs_render::raster::{Face, MAX_FACE_CORNERS};
use mercs_render::texture::{self, SkyAnimation, Texture};

use crate::world_assets::{
    Binding, Matched, MaterialName, Package, Primitive, Substitute, block_runs, drawn_blocks,
};

/// `MERCS_WORLD_LATTICE=geometry|keyed`: `geometry`, the default, builds
/// the towers under Enhanced; `keyed` keeps V12's keyed faces.
pub const LEVER: &str = "MERCS_WORLD_LATTICE";

/// The lattice image's biased channel, the class 2 word `0x24C6`'s.
pub const LATTICE_CHANNEL: u16 = 0x1C6;

/// Archive units in a metre.
const METRE: f64 = 100.0;

/// **The legs' flange width in each panel**, at the ground and at the top
/// (metres). Measured on `S_ATFBSI`'s outer panel as the archive draws it:
/// the leg's band is 1.4-2.4 m wide at the top and about 2 m at 23 m up.
pub const LEG_BOTTOM: f64 = 2.2;
pub const LEG_TOP: f64 = 1.5;
/// **A leg's foot**: below about 23 m the archive's band widens into a
/// wedge, 3.1 m wide 21 m up, 3.6 m at 16 m, 4.8 m at 10 m and 6.0 m at 5 m
/// (the two sides' mean); built as a gusset plate in each panel, from the
/// leg's edge [`FOOT_WIDTH`] across at the ground to nothing
/// [`FOOT_HEIGHT`] up.
pub const FOOT_WIDTH: f64 = 7.0;
pub const FOOT_HEIGHT: f64 = 24.0;
/// **Where the X stands on the ground**: the image's X runs from the
/// panel's top corners down onto the feet, its lower ends 7.4 m (left) and
/// 10.5 m (right) in from the corners 5 m up and, carried down, about 6.2 m
/// in at the ground; the mid ring goes through its crossing, about half way
/// up (the image's horizontal, 0.43 of the way up, is drawn 2.5 m wide
/// round a crossing the face's two fan triangles bend).
pub const FOOT_INSET: f64 = 6.2;
/// The legs' flange thickness (metres).
pub const LEG_THICKNESS: f64 = 0.45;
/// The rings' widths (metres): the top bar 1.6 m, the bottom 0.9-1.7 m, the
/// mid horizontal 2.55 m, as measured on the panel.
pub const TOP_RING: f64 = 1.6;
pub const BOTTOM_RING: f64 = 1.3;
pub const MID_RING: f64 = 2.5;
/// The X's members across (metres): 2.6-3.3 m along a row at 57 degrees
/// from the horizontal, 2.2-2.7 m across the member.
pub const DIAGONAL: f64 = 2.3;
/// A brace's flange thickness, its stem's depth behind the flange and the
/// stem's thickness (metres).
pub const BRACE_THICKNESS: f64 = 0.35;
pub const STEM_DEPTH: f64 = 0.9;
pub const STEM_THICKNESS: f64 = 0.35;
/// How far a brace runs on behind a leg's flange (metres), so its end is
/// hidden behind the leg however the leg tapers.
const INTO_LEG: f64 = 0.3;
/// A crumpled panel's bars: their thickness behind the face (metres), and
/// the range their width is held to.
pub const BAR_THICKNESS: f64 = 0.35;
const BAR_WIDTH: (f64, f64) = (0.25, 3.0);
/// The shortest bar piece drawn (metres).
const BAR_SHORTEST: f64 = 0.25;
/// One repeat of the painted steel along a member (metres).
const STEEL_REPEAT: f64 = 8.0;

/// **The image's bars**, in texels of one 64 x 64 tile (column, row from
/// the top), each a centreline and its width across: measured on
/// `M1TWLEGS`, whose alpha `UTRWLD13` shares texel for texel (the 8-bit
/// archive's `STRWLD13` is another drawing, never bound by this one).
pub const BARS: [([f64; 2], [f64; 2], f64); 7] = [
    // The top bar (rows 0-1) and the bottom (rows 60-63).
    ([0.0, 0.8], [64.0, 0.8], 1.6),
    ([0.0, 62.0], [64.0, 62.0], 3.0),
    // The horizontal through the crossing (rows 25-27).
    ([0.0, 26.3], [64.0, 26.3], 3.0),
    // The frame's sides, where the clear trapezoid ends.
    ([12.5, 1.0], [5.0, 62.0], 3.0),
    ([51.5, 1.0], [59.0, 62.0], 3.0),
    // The X.
    ([10.5, 0.0], [60.5, 58.0], 2.8),
    ([53.5, 0.0], [3.5, 58.0], 2.8),
];
/// The tile [`BARS`] are measured on.
const TILE: f64 = 64.0;

/// Whether [`LEVER`] asks for the keyed faces.
#[must_use]
pub fn keyed_requested() -> bool {
    std::env::var(LEVER).is_ok_and(|v| lever_keyed(&v))
}

/// The lever's word: `keyed` (or `image`, `off`, `classic`) keeps the keyed
/// faces; anything else builds the geometry.
#[must_use]
pub fn lever_keyed(value: &str) -> bool {
    matches!(
        value.trim().to_ascii_lowercase().as_str(),
        "keyed" | "image" | "off" | "classic" | "0"
    )
}

/// Whether a mesh face is a lattice panel: class 2 on the lattice channel.
fn is_lattice(face: &mesh::MeshFace) -> bool {
    face.class == SurfaceClass::Class2 && face.biased_channel == LATTICE_CHANNEL
}

// ---------------------------------------------------------------- vectors

type V = [f64; 3];

fn add(a: V, b: V) -> V {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
fn sub(a: V, b: V) -> V {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn mul(a: V, s: f64) -> V {
    [a[0] * s, a[1] * s, a[2] * s]
}
fn dot(a: V, b: V) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn cross(a: V, b: V) -> V {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
fn length(a: V) -> f64 {
    dot(a, a).sqrt()
}
fn unit(a: V) -> V {
    let l = length(a);
    if l > 0.0 { mul(a, 1.0 / l) } else { a }
}

// ---------------------------------------------------------------- the mesh

/// **Triangles of steel**, in a block's own archive units, each corner with
/// its texel pair in image repeats; every box is wound so its faces' normal
/// (the archive's `(b - a) x (c - a)` in the scene's basis) points out.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Steel {
    pub positions: Vec<[f32; 3]>,
    pub uvs: Vec<[f32; 2]>,
    pub triangles: Vec<[u32; 3]>,
    /// Members made, by kind: legs, braces, bars.
    pub legs: usize,
    pub braces: usize,
    pub bars: usize,
    /// The heights every corner is held between (a frustum's ground and
    /// top), if any: a member set back behind a leaning panel would
    /// otherwise reach under the ground or into the tank.
    heights: Option<(f64, f64)>,
}

impl Steel {
    /// A quad `a b c d` (in order round it, its normal out), its texels laid
    /// along `a -> b` and `a -> d` from `offset`.
    fn quad(&mut self, corners: [V; 4], offset: [f64; 2]) {
        let corners = match self.heights {
            Some((low, high)) => corners.map(|p| [p[0], p[1].clamp(low, high), p[2]]),
            None => corners,
        };
        let [a, b, _, d] = corners;
        let along = length(sub(b, a)) / (STEEL_REPEAT * METRE);
        let across = length(sub(d, a)) / (STEEL_REPEAT * METRE);
        let uvs = [
            [offset[0], offset[1]],
            [offset[0] + along, offset[1]],
            [offset[0] + along, offset[1] + across],
            [offset[0], offset[1] + across],
        ];
        let first = self.positions.len() as u32;
        for (p, uv) in corners.iter().zip(uvs) {
            self.positions.push(p.map(|v| v as f32));
            self.uvs.push(uv.map(|v| v as f32));
        }
        let area = |i: usize, j: usize, k: usize| {
            length(cross(
                sub(corners[j], corners[i]),
                sub(corners[k], corners[i]),
            ))
        };
        for (i, j, k) in [(0, 1, 2), (0, 2, 3)] {
            if area(i, j, k) > 1e-3 {
                self.triangles
                    .push([first + i as u32, first + j as u32, first + k as u32]);
            }
        }
    }

    /// **A six-sided solid**: `bottom` four corners at one end, `top` the
    /// matching four at the other, each end in order round it. Wound out
    /// whichever way the ends were given.
    fn solid(&mut self, bottom: [V; 4], top: [V; 4], offset: [f64; 2]) {
        let centre = mul(
            bottom.iter().chain(&top).fold([0.0; 3], |s, p| add(s, *p)),
            1.0 / 8.0,
        );
        let mut quads = vec![
            [bottom[0], bottom[3], bottom[2], bottom[1]],
            [top[0], top[1], top[2], top[3]],
        ];
        for k in 0..4 {
            let n = (k + 1) % 4;
            quads.push([bottom[k], bottom[n], top[n], top[k]]);
        }
        for quad in quads {
            let middle = mul(quad.iter().fold([0.0; 3], |s, p| add(s, *p)), 0.25);
            let normal = cross(sub(quad[1], quad[0]), sub(quad[2], quad[0]));
            let normal = if length(normal) < 1e-9 {
                cross(sub(quad[2], quad[0]), sub(quad[3], quad[0]))
            } else {
                normal
            };
            if dot(normal, sub(middle, centre)) >= 0.0 {
                self.quad(quad, offset);
            } else {
                self.quad([quad[0], quad[3], quad[2], quad[1]], offset);
            }
        }
    }

    /// **A straight member** from `from` to `to` lying on a plane: `width`
    /// across in the plane (along `side`, a unit vector in the plane across
    /// the member), between `behind`'s two depths behind the plane.
    fn bar(&mut self, from: V, to: V, side: V, width: f64, behind: Behind, seed: u32) {
        let Behind { normal, depths } = behind;
        let half = mul(side, width / 2.0);
        let end = |p: V| -> [V; 4] {
            let outer = sub(p, mul(normal, depths[0]));
            let inner = sub(p, mul(normal, depths[1]));
            [
                sub(outer, half),
                add(outer, half),
                add(inner, half),
                sub(inner, half),
            ]
        };
        self.solid(end(from), end(to), seed_offset(seed));
    }

    fn append(&mut self, other: Steel) {
        let base = self.positions.len() as u32;
        self.positions.extend(other.positions);
        self.uvs.extend(other.uvs);
        self.triangles
            .extend(other.triangles.into_iter().map(|t| t.map(|i| i + base)));
        self.legs += other.legs;
        self.braces += other.braces;
        self.bars += other.bars;
    }
}

/// Where a member lies behind its plane: the plane's outward normal and the
/// member's depths behind it (archive units).
#[derive(Debug, Clone, Copy)]
struct Behind {
    normal: V,
    depths: [f64; 2],
}

/// A member's texel offset, so no two show the same stretch of paint.
fn seed_offset(seed: u32) -> [f64; 2] {
    let h = seed.wrapping_mul(0x9E37_79B9).rotate_left(13) ^ 0x5bd1_e995;
    [
        f64::from(h & 0xFFFF) / 65_536.0,
        f64::from(h >> 16) / 65_536.0,
    ]
}

// ---------------------------------------------------------------- the frustum

/// **A standing tower's frustum**, found among a block's lattice panels:
/// its four corners at the ground and at the top, in order round it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Frustum {
    pub bottom: [V; 4],
    pub top: [V; 4],
}

/// **The frustum of `panels`**, if they hold one: four quads about a
/// vertical axis, each with two corners at the lowest height and two at the
/// highest, the outermost of each side taken (the reversed twin inside it
/// left), sharing their corners round the ring.
#[must_use]
pub fn frustum(panels: &[[V; 4]]) -> Option<Frustum> {
    if panels.len() < 4 {
        return None;
    }
    let all: Vec<V> = panels.iter().flatten().copied().collect();
    let low = all.iter().map(|p| p[1]).fold(f64::INFINITY, f64::min);
    let high = all.iter().map(|p| p[1]).fold(f64::NEG_INFINITY, f64::max);
    if high - low < 100.0 {
        return None;
    }
    let tolerance = 2.0;
    let centre = mul(
        all.iter().fold([0.0; 3], |s, p| add(s, *p)),
        1.0 / all.len() as f64,
    );
    // The outermost panel on each of four sides, by the bearing of its
    // middle from the axis.
    let mut sides: [Option<([V; 4], f64)>; 4] = [None; 4];
    for panel in panels {
        let lows = panel
            .iter()
            .filter(|p| (p[1] - low).abs() < tolerance)
            .count();
        let highs = panel
            .iter()
            .filter(|p| (p[1] - high).abs() < tolerance)
            .count();
        if lows != 2 || highs != 2 {
            return None;
        }
        let middle = mul(panel.iter().fold([0.0; 3], |s, p| add(s, *p)), 0.25);
        let out = [middle[0] - centre[0], middle[2] - centre[2]];
        let reach = out[0].hypot(out[1]);
        let bearing = out[1].atan2(out[0]);
        let side = ((bearing / std::f64::consts::FRAC_PI_2).round() as i64).rem_euclid(4) as usize;
        if sides[side].is_none_or(|(_, r)| reach > r) {
            sides[side] = Some((*panel, reach));
        }
    }
    let sides: Vec<[V; 4]> = sides
        .iter()
        .map(|s| s.map(|(p, _)| p))
        .collect::<Option<_>>()?;
    // The ring's corners at the ground and at the top, by bearing.
    let ring = |height: f64| -> Option<[V; 4]> {
        let mut corners: Vec<V> = Vec::new();
        for p in sides.iter().flatten() {
            if (p[1] - height).abs() < tolerance
                && !corners
                    .iter()
                    .any(|q| length(sub(*q, *p)) < tolerance * 4.0)
            {
                corners.push(*p);
            }
        }
        if corners.len() != 4 {
            return None;
        }
        corners.sort_by(|a, b| {
            let ba = (a[2] - centre[2]).atan2(a[0] - centre[0]);
            let bb = (b[2] - centre[2]).atan2(b[0] - centre[0]);
            ba.total_cmp(&bb)
        });
        Some([corners[0], corners[1], corners[2], corners[3]])
    };
    let bottom = ring(low)?;
    let top_unordered = ring(high)?;
    // Each top corner above its ground corner: the nearest in plan.
    let mut top = [[0.0; 3]; 4];
    for (k, b) in bottom.iter().enumerate() {
        top[k] = *top_unordered.iter().min_by(|p, q| {
            let d = |t: &V| (t[0] - b[0]).hypot(t[2] - b[2]);
            d(p).total_cmp(&d(q))
        })?;
    }
    // Each side must be a panel: two neighbours' corners.
    for k in 0..4 {
        let n = (k + 1) % 4;
        let wanted = [bottom[k], bottom[n], top[k], top[n]];
        let found = sides.iter().any(|panel| {
            wanted
                .iter()
                .all(|w| panel.iter().any(|p| length(sub(*p, *w)) < tolerance * 4.0))
        });
        if !found {
            return None;
        }
    }
    Some(Frustum { bottom, top })
}

impl Frustum {
    /// The axis's middle at the ground.
    fn centre(&self) -> V {
        mul(self.bottom.iter().fold([0.0; 3], |s, p| add(s, *p)), 0.25)
    }

    /// Panel `k`'s outward normal (between corners `k` and `k + 1`).
    fn normal(&self, k: usize) -> V {
        let n = (k + 1) % 4;
        let a = self.bottom[k];
        let normal = unit(cross(sub(self.bottom[n], a), sub(self.top[k], a)));
        let middle = mul(
            add(add(a, self.bottom[n]), add(self.top[k], self.top[n])),
            0.25,
        );
        if dot(normal, sub(middle, self.centre())) >= 0.0 {
            normal
        } else {
            mul(normal, -1.0)
        }
    }

    /// **The structure**: four legs and five braces a panel.
    #[must_use]
    pub fn steel(&self) -> Steel {
        let (y0, y1) = (self.bottom[0][1], self.top[0][1]);
        let mut steel = Steel {
            heights: Some((y0, y1)),
            ..Steel::default()
        };
        let height = self.top[0][1] - self.bottom[0][1];
        let width_at = |y: f64| -> f64 {
            let t = ((y - self.bottom[0][1]) / height).clamp(0.0, 1.0);
            (LEG_BOTTOM + (LEG_TOP - LEG_BOTTOM) * t) * METRE
        };
        let leg_thick = LEG_THICKNESS * METRE;
        // A point of leg `k`'s edge at height `y`.
        let edge = |k: usize, y: f64| -> V {
            let t = (y - self.bottom[k][1]) / (self.top[k][1] - self.bottom[k][1]);
            add(self.bottom[k], mul(sub(self.top[k], self.bottom[k]), t))
        };
        // In panel `k`'s plane, the level direction from corner `k` towards
        // corner `k + 1`.
        let level = |k: usize| -> V {
            let n = (k + 1) % 4;
            let d = sub(self.bottom[n], self.bottom[k]);
            unit([d[0], 0.0, d[2]])
        };
        // **The legs**: at each corner an L whose flanges lie in the two
        // panels' planes, each from the edge across the panel by the
        // tapering width, then inward by the flange's thickness. The second
        // flange starts behind the first, so the two never share a plane.
        // Below FOOT_HEIGHT each flange widens into its foot, a gusset in
        // the same plane from the flange's edge to FOOT_WIDTH at the ground.
        let foot_top = (y0 + FOOT_HEIGHT * METRE).min(y1);
        for k in 0..4 {
            let previous = (k + 3) % 4;
            let towards_next = level(k);
            let towards_previous = mul(level(previous), -1.0);
            let normal_next = self.normal(k);
            let normal_previous = self.normal(previous);
            // A level step that moves a point `d` behind a panel's plane.
            let inward = |normal: V| -> V {
                let flat = unit([-normal[0], 0.0, -normal[2]]);
                let per = dot(flat, mul(normal, -1.0)).max(0.2);
                mul(flat, 1.0 / per)
            };
            let in_next = inward(normal_next);
            let in_previous = inward(normal_previous);
            let flange = |y: f64, along: V, into: V, from: f64| -> [V; 4] {
                let e = edge(k, y);
                let w = width_at(y);
                let a = add(e, mul(along, from));
                let b = add(e, mul(along, w));
                [
                    a,
                    b,
                    add(b, mul(into, leg_thick)),
                    add(a, mul(into, leg_thick)),
                ]
            };
            steel.solid(
                flange(y0, towards_next, in_next, 0.0),
                flange(y1, towards_next, in_next, 0.0),
                seed_offset(k as u32 * 2),
            );
            // Where the first flange's inner face crosses the second panel,
            // along that panel's level direction.
            let start = leg_thick / dot(towards_previous, mul(normal_next, -1.0)).max(0.2);
            steel.solid(
                flange(y0, towards_previous, in_previous, start),
                flange(y1, towards_previous, in_previous, start),
                seed_offset(k as u32 * 2 + 1),
            );
            for (along, into, seed) in [
                (towards_next, in_next, k as u32 * 2 + 100),
                (towards_previous, in_previous, k as u32 * 2 + 101),
            ] {
                let plate = |y: f64, reach: f64| -> [V; 4] {
                    let e = edge(k, y);
                    let a = add(e, mul(along, width_at(y)));
                    let b = add(e, mul(along, reach.max(width_at(y))));
                    [
                        a,
                        b,
                        add(b, mul(into, leg_thick)),
                        add(a, mul(into, leg_thick)),
                    ]
                };
                steel.solid(
                    plate(y0, FOOT_WIDTH * METRE),
                    plate(foot_top, 0.0),
                    seed_offset(seed),
                );
            }
            steel.legs += 1;
        }
        // **The braces**, panel by panel, in the panel's own plane: from a
        // leg's inner line to the other's, each kind set back further.
        let depth = |layer: f64| -> [f64; 2] {
            let front = leg_thick + layer * BRACE_THICKNESS * METRE;
            [front, front + BRACE_THICKNESS * METRE]
        };
        for k in 0..4 {
            let n = (k + 1) % 4;
            let normal = self.normal(k);
            let along = level(k);
            // The panel's up: in its plane, across the level.
            let up = unit(cross(normal, along));
            let up = if up[1] < 0.0 { mul(up, -1.0) } else { up };
            // A leg's inner line on this panel at height `y`, run on behind
            // the leg by INTO_LEG.
            let inner = |leg: usize, y: f64| -> V {
                let sign = if leg == k { 1.0 } else { -1.0 };
                add(
                    edge(leg, y),
                    mul(along, sign * (width_at(y) - INTO_LEG * METRE)),
                )
            };
            // A point of the panel at height `y` by its slant: a step up
            // the panel rises `up[1]`.
            let ring = |steel: &mut Steel, y: f64, width: f64, layer: f64, seed: u32| {
                let a = inner(k, y);
                let b = inner(n, y);
                let side = up;
                let behind = Behind {
                    normal,
                    depths: depth(layer),
                };
                steel.bar(a, b, side, width * METRE, behind, seed);
                tee(steel, a, b, side, normal, depth(layer)[1], seed);
                steel.braces += 1;
            };
            let slant = |metres: f64| metres * METRE * up[1];
            // Top and bottom rings flush with the panel's ends; the X from
            // above the bottom ring to below the top ring, leg to leg.
            ring(
                &mut steel,
                y1 - slant(TOP_RING / 2.0),
                TOP_RING,
                0.0,
                10 + k as u32,
            );
            ring(
                &mut steel,
                y0 + slant(BOTTOM_RING / 2.0),
                BOTTOM_RING,
                0.0,
                20 + k as u32,
            );
            let low = y0 + slant(BOTTOM_RING);
            let high = y1 - slant(TOP_RING);
            // The X: from the legs' inner lines under the top ring down to
            // the bottom ring FOOT_INSET in from the corners, on the feet.
            let inset = FOOT_INSET * METRE;
            let diagonals = [
                (add(edge(k, low), mul(along, inset)), inner(n, high)),
                (add(edge(n, low), mul(along, -inset)), inner(k, high)),
            ];
            // The mid ring through the X's crossing.
            if let Some(y) = crossing_height(diagonals[0], diagonals[1]) {
                ring(&mut steel, y, MID_RING, 1.0, 30 + k as u32);
            }
            for (layer, (a, b)) in diagonals.into_iter().enumerate() {
                let axis = unit(sub(b, a));
                let side = unit(cross(normal, axis));
                let layer = 2.0 + layer as f64;
                let seed = 40 + 2 * k as u32 + layer as u32;
                let behind = Behind {
                    normal,
                    depths: depth(layer),
                };
                steel.bar(a, b, side, DIAGONAL * METRE, behind, seed);
                tee(&mut steel, a, b, side, normal, depth(layer)[1], seed);
                steel.braces += 1;
            }
        }
        steel
    }
}

/// A brace's stem: a narrow plate behind its flange, from `behind` inward.
fn tee(steel: &mut Steel, a: V, b: V, side: V, normal: V, behind: f64, seed: u32) {
    let behind = Behind {
        normal,
        depths: [behind, behind + STEM_DEPTH * METRE],
    };
    steel.bar(a, b, side, STEM_THICKNESS * METRE, behind, seed + 1000);
}

/// The height where two segments cross in plan-and-height (closest
/// approach), if they do within their lengths.
fn crossing_height(a: (V, V), b: (V, V)) -> Option<f64> {
    let d1 = sub(a.1, a.0);
    let d2 = sub(b.1, b.0);
    let r = sub(a.0, b.0);
    let (aa, bb, ab) = (dot(d1, d1), dot(d2, d2), dot(d1, d2));
    let (ar, br) = (dot(d1, r), dot(d2, r));
    let det = aa * bb - ab * ab;
    if det.abs() < 1e-9 {
        return None;
    }
    let s = (ab * br - bb * ar) / det;
    let t = (aa * br - ab * ar) / det;
    ((0.0..=1.0).contains(&s) && (0.0..=1.0).contains(&t)).then(|| {
        let p = add(a.0, mul(d1, s));
        let q = add(b.0, mul(d2, t));
        (p[1] + q[1]) / 2.0
    })
}

// ---------------------------------------------------------------- the bars

/// **The image's bars on one face**: `corners` (block units) and their
/// texels in image texels (normalised as the game normalises them, times
/// the image's size), fanned from the first corner as the device fans it.
#[must_use]
pub fn bars_on_face(corners: &[V], texels: &[[f64; 2]], seed: u32) -> Steel {
    let mut steel = Steel::default();
    if corners.len() < 3 || corners.len() != texels.len() {
        return steel;
    }
    let normal = unit(cross(
        sub(corners[1], corners[0]),
        sub(corners[2], corners[0]),
    ));
    if length(normal) < 0.5 {
        return steel;
    }
    let mut piece = 0u32;
    for k in 1..corners.len() - 1 {
        let p = [corners[0], corners[k], corners[k + 1]];
        let t = [texels[0], texels[k], texels[k + 1]];
        // The affine map from texels to the face's plane.
        let e1 = [t[1][0] - t[0][0], t[1][1] - t[0][1]];
        let e2 = [t[2][0] - t[0][0], t[2][1] - t[0][1]];
        let det = e1[0] * e2[1] - e1[1] * e2[0];
        if det.abs() < 1e-6 {
            continue;
        }
        let q1 = sub(p[1], p[0]);
        let q2 = sub(p[2], p[0]);
        let map_vector = |d: [f64; 2]| -> V {
            // Solve d = s e1 + r e2.
            let s = (d[0] * e2[1] - d[1] * e2[0]) / det;
            let r = (e1[0] * d[1] - e1[1] * d[0]) / det;
            add(mul(q1, s), mul(q2, r))
        };
        let map = |x: [f64; 2]| -> V { add(p[0], map_vector([x[0] - t[0][0], x[1] - t[0][1]])) };
        let lo = [
            t.iter().map(|x| x[0]).fold(f64::INFINITY, f64::min),
            t.iter().map(|x| x[1]).fold(f64::INFINITY, f64::min),
        ];
        let hi = [
            t.iter().map(|x| x[0]).fold(f64::NEG_INFINITY, f64::max),
            t.iter().map(|x| x[1]).fold(f64::NEG_INFINITY, f64::max),
        ];
        // Tiles the triangle reaches, held to a sane count.
        let tiles = |a: f64, b: f64| ((a / TILE).floor() as i64)..=((b / TILE).floor() as i64);
        let (us, vs) = (tiles(lo[0], hi[0]), tiles(lo[1], hi[1]));
        if us.clone().count() * vs.clone().count() > 256 {
            continue;
        }
        for i in us {
            for j in vs.clone() {
                let shift = [i as f64 * TILE, j as f64 * TILE];
                for (from, to, width) in BARS {
                    let a = [from[0] + shift[0], from[1] + shift[1]];
                    let b = [to[0] + shift[0], to[1] + shift[1]];
                    let Some((a, b)) = clip_to_triangle(a, b, t) else {
                        continue;
                    };
                    let (wa, wb) = (map(a), map(b));
                    let axis = sub(wb, wa);
                    if length(axis) < BAR_SHORTEST * METRE {
                        continue;
                    }
                    let axis_unit = unit(axis);
                    // The bar's width across, as the face stretches it.
                    let d = [b[0] - a[0], b[1] - a[1]];
                    let dl = d[0].hypot(d[1]);
                    let across = map_vector([-d[1] / dl * width, d[0] / dl * width]);
                    let across = sub(across, mul(axis_unit, dot(across, axis_unit)));
                    let w = length(across).clamp(BAR_WIDTH.0 * METRE, BAR_WIDTH.1 * METRE);
                    let side = unit(cross(normal, axis_unit));
                    piece += 1;
                    let behind = Behind {
                        normal,
                        depths: [0.0, BAR_THICKNESS * METRE],
                    };
                    let seed = seed.wrapping_mul(97).wrapping_add(piece);
                    steel.bar(wa, wb, side, w, behind, seed);
                    steel.bars += 1;
                }
            }
        }
    }
    steel
}

/// The part of segment `a -> b` inside triangle `t` (Cyrus-Beck).
fn clip_to_triangle(a: [f64; 2], b: [f64; 2], t: [[f64; 2]; 3]) -> Option<([f64; 2], [f64; 2])> {
    let orientation =
        (t[1][0] - t[0][0]) * (t[2][1] - t[0][1]) - (t[1][1] - t[0][1]) * (t[2][0] - t[0][0]);
    let sign = orientation.signum();
    let d = [b[0] - a[0], b[1] - a[1]];
    let (mut lo, mut hi) = (0.0f64, 1.0f64);
    for k in 0..3 {
        let p = t[k];
        let q = t[(k + 1) % 3];
        // Inside: the left of p -> q for a counter-clockwise triangle.
        let n = [-(q[1] - p[1]) * sign, (q[0] - p[0]) * sign];
        let num = n[0] * (a[0] - p[0]) + n[1] * (a[1] - p[1]);
        let den = n[0] * d[0] + n[1] * d[1];
        if den.abs() < 1e-12 {
            if num < 0.0 {
                return None;
            }
            continue;
        }
        let s = -num / den;
        if den > 0.0 {
            lo = lo.max(s);
        } else {
            hi = hi.min(s);
        }
        if lo > hi {
            return None;
        }
    }
    let at = |s: f64| [a[0] + d[0] * s, a[1] + d[1] * s];
    (hi - lo > 1e-6).then(|| (at(lo), at(hi)))
}

// ---------------------------------------------------------------- the paint

/// **Painted steel from a keyed image**: every clear texel takes the mean of
/// its painted neighbours, ring by ring, until none is left; opaque, mode 0.
/// The paint and its weathering are the archive's own texels.
#[must_use]
pub fn painted_steel(keyed: &Texture) -> Texture {
    let (w, h) = (usize::from(keyed.width), usize::from(keyed.height));
    let mut texels = keyed.texels.clone();
    let mut painted: Vec<bool> = texels.iter().map(|t| t[3] >= 128).collect();
    if !painted.iter().any(|&p| p) {
        let grey = [96, 90, 86, 255];
        return Texture {
            width: keyed.width,
            height: keyed.height,
            mode_word: 0,
            texels: vec![grey; w * h],
        };
    }
    while painted.iter().any(|&p| !p) {
        let mut next = painted.clone();
        let mut filled = texels.clone();
        for y in 0..h {
            for x in 0..w {
                let i = y * w + x;
                if painted[i] {
                    continue;
                }
                let mut sum = [0u32; 3];
                let mut count = 0u32;
                for (dx, dy) in [(1i64, 0i64), (-1, 0), (0, 1), (0, -1)] {
                    let nx = (x as i64 + dx).rem_euclid(w as i64) as usize;
                    let ny = (y as i64 + dy).rem_euclid(h as i64) as usize;
                    let j = ny * w + nx;
                    if painted[j] {
                        for c in 0..3 {
                            sum[c] += u32::from(texels[j][c]);
                        }
                        count += 1;
                    }
                }
                if let (Some(r), Some(g), Some(b)) = (
                    sum[0].checked_div(count),
                    sum[1].checked_div(count),
                    sum[2].checked_div(count),
                ) {
                    filled[i] = [r as u8, g as u8, b as u8, 255];
                    next[i] = true;
                }
            }
        }
        texels = filled;
        painted = next;
    }
    for t in &mut texels {
        t[3] = 255;
    }
    Texture {
        width: keyed.width,
        height: keyed.height,
        mode_word: 0,
        texels,
    }
}

// ---------------------------------------------------------------- the binding

/// What [`with_towers`] built, for the load log.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Census {
    /// `POLY#block at RESOURCE#key: N keyed faces -> L legs, B braces, b bars, T triangles`.
    pub lines: Vec<String>,
    pub placements: usize,
    pub keyed_faces: usize,
    pub triangles: usize,
    /// Why a lattice placement keeps its keyed faces, if one does.
    pub kept: Vec<String>,
}

/// **Build the lattice towers under Enhanced** and add them to the world's
/// remade substitutes (`remade`, whatever `MERCS_WORLD_ASSETS` made, or
/// none): a substitute for every drawn block that carries a lattice face, at
/// every placement the world drew; the painted steel images appended to
/// `world.images`. `classic`: the flight's look is Classic's, which keeps
/// the keyed faces, as [`LEVER`]`=keyed` does. Prints what it built.
#[must_use]
pub fn with_towers(
    remade: Option<Arc<Matched>>,
    archive: &[u8],
    closure: &[(String, Vec<u8>)],
    world: &mut MissionWorld,
    classic: bool,
) -> Option<Arc<Matched>> {
    if classic || keyed_requested() {
        if world_has_lattice(world) {
            println!(
                "lattice: the towers keep V12's keyed faces ({})",
                if classic {
                    "Classic's look"
                } else {
                    "MERCS_WORLD_LATTICE=keyed"
                }
            );
        }
        return remade;
    }
    let (substitutes, census) = build(archive, closure, world);
    if census.placements == 0 && census.kept.is_empty() {
        return remade;
    }
    for line in &census.lines {
        println!("lattice: {line}");
    }
    for line in &census.kept {
        println!("lattice: {line}");
    }
    println!(
        "lattice: {} placements' lattices built as geometry, {} keyed faces in place of {} triangles of painted steel; the GPU world draws them and they cast the modern shadow ({LEVER}=keyed keeps the keyed faces)",
        census.placements, census.keyed_faces, census.triangles
    );
    if !crate::resident_world::requested() {
        println!(
            "lattice: only the GPU world draws the lattices; the CPU stage draws the keyed faces"
        );
    }
    let mut matched = match remade {
        Some(arc) => Arc::try_unwrap(arc).unwrap_or_else(|shared| Matched {
            substitutes: shared.substitutes.clone(),
            report: shared.report.clone(),
        }),
        None => Matched::default(),
    };
    for substitute in substitutes {
        let overlaps = matched.substitutes.iter().any(|s| {
            s.original.start < substitute.original.end && substitute.original.start < s.original.end
        });
        if overlaps {
            println!(
                "lattice: {} at {}#{} has a remade package of its own; the package drawn",
                substitute.package.poly, substitute.placement.0, substitute.placement.1
            );
            continue;
        }
        matched.substitutes.push(substitute);
    }
    matched.substitutes.sort_by_key(|s| s.original.start);
    Some(Arc::new(matched))
}

/// Whether the world drew any lattice face (the keyed towers' log line).
fn world_has_lattice(world: &MissionWorld) -> bool {
    world
        .class2
        .world
        .iter()
        .any(|f| f.channel() == LATTICE_CHANNEL)
        || world.faces.iter().any(|f| f.channel == LATTICE_CHANNEL)
}

/// One lattice resource: its mesh and package, per drawn block whose faces
/// were proved at its first placement.
struct Built {
    package: Arc<Package>,
    /// Per remade block: the primitive count before the steel (one per kept
    /// face that is not a lattice face).
    blocks: BTreeMap<usize, BlockPlan>,
}

struct BlockPlan {
    /// Kept face offsets in the block's run that the archive's primitives
    /// stand for, in primitive order.
    others: Vec<usize>,
    /// The kept lattice faces' offsets in the run.
    lattice: Vec<usize>,
}

/// [`with_towers`]'s work: the substitutes and the census.
fn build(
    archive: &[u8],
    closure: &[(String, Vec<u8>)],
    world: &mut MissionWorld,
) -> (Vec<Substitute>, Census) {
    let mut census = Census::default();
    let mut out = Vec::new();
    let Ok(group) = prj_directory::parse_group(archive, "POLY") else {
        return (out, census);
    };
    let entries: HashMap<u16, &prj_directory::PrjResourceEntry> =
        group.resources.iter().map(|e| (e.id, e)).collect();
    let names: HashMap<u16, &str> = group
        .symbols
        .iter()
        .map(|s| (s.resource_id, s.name.as_str()))
        .collect();
    let resolved = scene::resolve_closure(closure);
    // Every geometry placed, parsed once; kept when a drawn block carries a
    // lattice face.
    let mut meshes: HashMap<i16, Option<Mesh>> = HashMap::new();
    for resource in &resolved {
        for placement in resource.resolution.iter().flat_map(|r| &r.placements) {
            let id = placement.record.geometry_id;
            if id < 0 || meshes.contains_key(&id) {
                continue;
            }
            let mesh = u16::try_from(id)
                .ok()
                .and_then(|id| entries.get(&id))
                .and_then(|entry| prj_directory::resource_content(archive, entry).ok())
                .and_then(|content| poly::parse(content).ok())
                .map(|resource| mesh::build(&resource, SCENE_BASIS))
                .filter(|mesh| {
                    drawn_blocks(mesh)
                        .iter()
                        .any(|&b| mesh.blocks[b].faces.iter().any(is_lattice))
                });
            meshes.insert(id, mesh);
        }
    }
    if meshes.values().all(Option::is_none) {
        return (out, census);
    }
    let mut built: HashMap<i16, Built> = HashMap::new();
    let mut refused: BTreeSet<i16> = BTreeSet::new();
    let mut steel_of: HashMap<usize, usize> = HashMap::new();
    for resource in &resolved {
        let Some(resolution) = resource.resolution.as_ref() else {
            continue;
        };
        let worlds = scene::world_matrices(resolution, SCENE_BASIS);
        for placement in &resolution.placements {
            let id = placement.record.geometry_id;
            let Some(Some(mesh)) = meshes.get(&id) else {
                continue;
            };
            if refused.contains(&id) {
                continue;
            }
            let name = u16::try_from(id)
                .ok()
                .and_then(|id| names.get(&id).copied())
                .unwrap_or("?")
                .to_ascii_uppercase();
            let pair = (
                resource.name.to_ascii_uppercase(),
                placement.record.authored_instance_key,
            );
            let (Some(Some(matrix)), Some(run)) = (
                worlds.get(placement.index),
                world.placement_faces.get(&pair).cloned(),
            ) else {
                continue;
            };
            let scale = placement.record.build_scale.map(|s| s as f32);
            let runs = match block_runs(mesh, matrix, scale, &world.faces, run.clone()) {
                Ok(runs) => runs,
                Err(why) => {
                    census.kept.push(format!(
                        "{name} at {}#{} keeps its keyed faces ({why})",
                        pair.0, pair.1
                    ));
                    continue;
                }
            };
            if let std::collections::hash_map::Entry::Vacant(slot) = built.entry(id) {
                match make_package(&name, mesh, &runs, world, &mut steel_of) {
                    Some(made) => {
                        for (block, plan) in &made.blocks {
                            census.lines.push(format!(
                                "{name} block {block}: {} lattice faces as {}",
                                plan.lattice.len(),
                                describe(&made.package, *block)
                            ));
                        }
                        slot.insert(made);
                    }
                    None => {
                        census.kept.push(format!(
                            "{name} at {}#{} keeps its keyed faces (a face the stage animates, or no image)",
                            pair.0, pair.1
                        ));
                        refused.insert(id);
                        continue;
                    }
                }
            }
            let made = &built[&id];
            census.placements += 1;
            for (block, original) in runs {
                let Some(plan) = made.blocks.get(&block) else {
                    continue;
                };
                let faces = &world.faces[original.clone()];
                let lattice = plan.lattice.first().map(|&o| &faces[o]);
                let steel = lattice_image(world).and_then(|image| steel_of.get(&image).copied());
                let mut bindings: Vec<Binding> = plan
                    .others
                    .iter()
                    .map(|&o| Binding {
                        image: faces[o].image,
                        albedo: faces[o].albedo,
                        channel: faces[o].channel,
                    })
                    .collect();
                bindings.push(Binding {
                    image: steel,
                    albedo: lattice.map_or([96, 90, 86], |f| f.albedo),
                    channel: LATTICE_CHANNEL,
                });
                census.keyed_faces += plan.lattice.len();
                census.triangles += made.package.blocks[&block]
                    .last()
                    .map_or(0, |p| p.triangles.len());
                out.push(Substitute {
                    placement: pair.clone(),
                    original: original.clone(),
                    package: made.package.clone(),
                    block,
                    world: *matrix,
                    scale,
                    bindings,
                    buried: false,
                });
            }
        }
    }
    census.lines.push(format!(
        "built at {}",
        out.iter()
            .map(|s| format!(
                "{}#{} ({} block {})",
                s.placement.0, s.placement.1, s.package.poly, s.block
            ))
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect::<Vec<_>>()
            .join(", ")
    ));
    (out, census)
}

/// A block's steel, said for the log.
fn describe(package: &Package, block: usize) -> String {
    let steel = package.blocks[&block].last();
    format!(
        "{} triangles of steel",
        steel.map_or(0, |p| p.triangles.len())
    )
}

/// **The package of one lattice resource**, from its first proved
/// placement: per drawn block with a lattice face, a primitive for each of
/// the block's other kept faces (the archive's, as it is) and one of steel
/// last. `None` if a face of a block is one the stage animates or the
/// lattice binds no image.
fn make_package(
    name: &str,
    mesh: &Mesh,
    runs: &[(usize, Range<usize>)],
    world: &mut MissionWorld,
    steel_of: &mut HashMap<usize, usize>,
) -> Option<Built> {
    let drawn = drawn_blocks(mesh);
    let total: usize = drawn.iter().map(|&b| mesh.blocks[b].vertices.len()).sum();
    let mut blocks = BTreeMap::new();
    let mut plans = BTreeMap::new();
    let mut base = 0usize;
    for &index in &drawn {
        let block = &mesh.blocks[index];
        let block_base = base;
        base += block.vertices.len();
        if !block.faces.iter().any(is_lattice) {
            continue;
        }
        let run = runs.iter().find(|(b, _)| *b == index)?.1.clone();
        // The block's kept faces, in the order the world drew them.
        let mut kept: Vec<&mesh::MeshFace> = Vec::new();
        for face in &block.faces {
            let corners = face.corners.min(MAX_FACE_CORNERS);
            if corners < 3
                || face.live_indices()[..corners]
                    .iter()
                    .any(|&i| i as usize + block_base >= total)
            {
                continue;
            }
            kept.push(face);
        }
        if kept.len() != run.len() {
            return None;
        }
        let vertex = |i: u32| -> V {
            let v = vertex_at(mesh, &drawn, i as usize + block_base);
            [f64::from(v.x), f64::from(v.y), f64::from(v.z)]
        };
        let mut primitives = Vec::new();
        let mut others = Vec::new();
        let mut lattice = Vec::new();
        let mut panels: Vec<[V; 4]> = Vec::new();
        let mut steel = Steel::default();
        for (offset, face) in kept.iter().enumerate() {
            let index_in_world = run.start + offset;
            if world.restored.animates(face.biased_channel)
                || world.face_tasks.covers(index_in_world)
            {
                return None;
            }
            let drawn_face = world.faces[index_in_world];
            let corners: Vec<V> = face.live_indices()[..face.corners.min(MAX_FACE_CORNERS)]
                .iter()
                .map(|&i| vertex(i))
                .collect();
            if is_lattice(face) {
                lattice.push(offset);
                let image = lattice_image(world)?;
                if let std::collections::hash_map::Entry::Vacant(slot) = steel_of.entry(image) {
                    let paint = painted_steel(world.images.get(image)?);
                    slot.insert(world.images.len());
                    world.images.push(paint);
                }
                if corners.len() == 4 {
                    panels.push([corners[0], corners[1], corners[2], corners[3]]);
                }
                continue;
            }
            others.push(offset);
            let uvs = normalised(&drawn_face, &world.images);
            let count = corners.len();
            let triangles: Vec<[u32; 3]> = (1..count.saturating_sub(1))
                .map(|k| [0, k as u32, k as u32 + 1])
                .collect();
            primitives.push(Primitive {
                material: MaterialName::Flat(face.surface_word),
                words: vec![face.surface_word],
                positions: corners.iter().map(|p| p.map(|v| v as f32)).collect(),
                normals: Vec::new(),
                uvs,
                triangles,
                wall_tops: Vec::new(),
                tint: None,
            });
        }
        // The standing frustum as a structure; any lattice face it does not
        // account for, and every face of a block that holds none, as bars.
        let found = frustum(&panels);
        if let Some(found) = found {
            steel.append(found.steel());
        } else {
            for (k, &offset) in lattice.iter().enumerate() {
                let face = kept[offset];
                let drawn_face = world.faces[run.start + offset];
                let Some(image) = lattice_image(world).and_then(|i| world.images.get(i)) else {
                    continue;
                };
                let size = [f64::from(image.width), f64::from(image.height)];
                let corners: Vec<V> = face.live_indices()[..face.corners.min(MAX_FACE_CORNERS)]
                    .iter()
                    .map(|&i| vertex(i))
                    .collect();
                let mut uvs: Vec<[f32; 2]> = drawn_face.texels[..drawn_face.corners].to_vec();
                texture::normalise_face(image, LATTICE_CHANNEL, SkyAnimation::STILL, &mut uvs);
                let texels: Vec<[f64; 2]> = uvs
                    .iter()
                    .map(|uv| [f64::from(uv[0]) * size[0], f64::from(uv[1]) * size[1]])
                    .collect();
                steel.append(bars_on_face(&corners, &texels, (index * 1000 + k) as u32));
            }
        }
        if steel.triangles.is_empty() {
            continue;
        }
        primitives.push(Primitive {
            material: MaterialName::Flat(0x24C6),
            words: vec![0x24C6],
            positions: steel.positions,
            normals: Vec::new(),
            uvs: steel.uvs,
            triangles: steel.triangles,
            wall_tops: Vec::new(),
            tint: None,
        });
        blocks.insert(index, primitives);
        plans.insert(index, BlockPlan { others, lattice });
    }
    if blocks.is_empty() {
        return None;
    }
    Some(Built {
        package: Arc::new(Package {
            dir: PathBuf::from(format!("<{name}'s lattice, built at load>")),
            poly: name.to_owned(),
            key: mercs_assets::geometry_key::geometry_key(mesh),
            sheet: false,
            slope_band: None,
            seat: None,
            mountain: false,
            bare: false,
            road_key: None,
            road_edge: false,
            blocks,
            lods: None,
        }),
        blocks: plans,
    })
}

/// **The lattice's keyed image** in this mission: the frame of
/// [`LATTICE_CHANNEL`] its registry binds first (`M1TWLEGS` on mcc1,
/// `UTRWLD13` on mcc2), as [`crate::class2_world`] binds it; found from the
/// bindings, so the flat control (`MERCS_WORLD_CLASS2=flat`) builds the
/// same steel.
fn lattice_image(world: &MissionWorld) -> Option<usize> {
    world
        .bindings
        .resolve_frame(LATTICE_CHANNEL, 0)
        .ok()
        .and_then(|slot| world.image_index.get(slot).copied().flatten())
}

/// A world face's texels as the game normalises them for its image (zeros
/// for a face with none).
fn normalised(face: &Face, images: &[Texture]) -> Vec<[f32; 2]> {
    let mut texels: Vec<[f32; 2]> = face.texels[..face.corners].to_vec();
    match face.image.and_then(|i| images.get(i)) {
        Some(image) if !face.texels_normalised => {
            texture::normalise_face(image, face.channel, SkyAnimation::STILL, &mut texels);
            texels
        }
        Some(_) => texels,
        None => vec![[0.0; 2]; face.corners],
    }
}

/// The vertex at `flat` in the drawn blocks' vertices laid end to end.
fn vertex_at(mesh: &Mesh, drawn: &[usize], mut flat: usize) -> mesh::MeshVertex {
    for &index in drawn {
        let vertices = &mesh.blocks[index].vertices;
        if flat < vertices.len() {
            return vertices[flat];
        }
        flat -= vertices.len();
    }
    mesh::MeshVertex::at(f32::NAN, f32::NAN, f32::NAN)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `S_ATFBSI`'s outer panels as the scene's basis holds them (z
    /// negated), in archive units: 40.8 m square at the ground, 29.3 m at
    /// 51.63 m.
    fn tower() -> Vec<[V; 4]> {
        let (b0, b1, t0, t1) = (-2059.0, 2021.0, -1484.0, 1447.0);
        let (bz0, bz1, tz0, tz1) = (-2688.0, 1392.0, -2114.0, 818.0);
        let h = 5163.0;
        let p = |x: f64, y: f64, z: f64| [x, y, z];
        vec![
            [
                p(t1, h, tz1),
                p(t1, h, tz0),
                p(b1, 0.0, bz0),
                p(b1, 0.0, bz1),
            ],
            [
                p(t0, h, tz0),
                p(t0, h, tz1),
                p(b0, 0.0, bz1),
                p(b0, 0.0, bz0),
            ],
            [
                p(t0, h, tz1),
                p(t1, h, tz1),
                p(b1, 0.0, bz1),
                p(b0, 0.0, bz1),
            ],
            [
                p(t1, h, tz0),
                p(t0, h, tz0),
                p(b0, 0.0, bz0),
                p(b1, 0.0, bz0),
            ],
            // A reversed twin 5 units inside the first.
            [
                p(t1 - 4.0, h, tz1 - 4.0),
                p(t1 - 4.0, h, tz0 + 4.0),
                p(b1 - 5.0, 0.0, bz0 + 5.0),
                p(b1 - 5.0, 0.0, bz1 - 5.0),
            ],
        ]
    }

    #[test]
    fn the_lever_reads_its_words() {
        assert!(lever_keyed("keyed"));
        assert!(lever_keyed(" Image "));
        assert!(lever_keyed("off"));
        assert!(!lever_keyed("geometry"));
        assert!(!lever_keyed(""));
    }

    /// **The frustum is found** among the panels and their twins, its
    /// corners the outer panels' corners round the ring.
    #[test]
    fn a_standing_tower_s_frustum_is_found_and_its_twin_left() {
        let found = frustum(&tower()).expect("a frustum");
        for corner in found.bottom {
            assert_eq!(corner[1], 0.0);
            assert!(corner[0].abs() > 2000.0 && (corner[2] + 648.0).abs() > 2000.0);
        }
        for corner in found.top {
            assert_eq!(corner[1], 5163.0);
        }
        // Each top corner stands over its ground corner's quarter.
        for k in 0..4 {
            assert_eq!(found.bottom[k][0].signum(), found.top[k][0].signum());
        }
        // A crumpled panel set holds none.
        let mut bent = tower();
        bent[0][0][1] = 3000.0;
        assert!(frustum(&bent).is_none());
        assert!(frustum(&tower()[..3]).is_none());
    }

    /// **The structure keeps the archive's silhouette**: every corner of
    /// its steel lies on or inside the frustum (within a centimetre), its
    /// outer flanges in the panels' planes; four legs and five braces a
    /// panel, a few hundred triangles.
    #[test]
    fn the_structure_lies_within_the_archive_s_silhouette() {
        let found = frustum(&tower()).unwrap();
        let steel = found.steel();
        assert_eq!(steel.legs, 4);
        assert_eq!(steel.braces, 20);
        assert!(
            (400..900).contains(&steel.triangles.len()),
            "{}",
            steel.triangles.len()
        );
        let mut on_plane = 0;
        for p in &steel.positions {
            let p = p.map(f64::from);
            assert!(p[1] >= -1.0 && p[1] <= 5164.0, "{p:?}");
            for k in 0..4 {
                let normal = found.normal(k);
                let distance = dot(sub(p, found.bottom[k]), normal);
                assert!(distance <= 1.0, "panel {k}: {distance} out at {p:?}");
                if distance.abs() < 1.0 {
                    on_plane += 1;
                }
            }
        }
        assert!(on_plane > 0);
        // Every triangle has area and is wound out of its solid.
        for t in &steel.triangles {
            let [a, b, c] = t.map(|i| steel.positions[i as usize].map(f64::from));
            assert!(length(cross(sub(b, a), sub(c, a))) > 1e-3);
        }
    }

    /// **The X crosses about half way up**, its feet on the feet: from a
    /// 26 m top to a 28 m spread at the ground it crosses at 0.52 of the
    /// height; corner to corner of the whole frustum it would cross at 0.58.
    #[test]
    fn the_x_crosses_about_half_way_up() {
        let a = ([-1400.0, 0.0, 0.0], [1300.0, 5000.0, 0.0]);
        let b = ([1400.0, 0.0, 0.0], [-1300.0, 5000.0, 0.0]);
        let y = crossing_height(a, b).unwrap();
        assert!((y / 5000.0 - 0.519).abs() < 1e-3, "{}", y / 5000.0);
        let corner = crossing_height(
            ([-2040.0, 0.0, 0.0], [1466.0, 5000.0, 0.0]),
            ([2040.0, 0.0, 0.0], [-1466.0, 5000.0, 0.0]),
        )
        .unwrap();
        assert!((corner / 5000.0 - 0.58).abs() < 0.01);
        // The structure's mid ring stands there.
        let steel = frustum(&tower()).unwrap().steel();
        assert_eq!(steel.braces, 20);
    }

    /// **The image's bars on a face mapped one tile to one panel**: all
    /// seven, each within the face; a face mapped to half a tile holds only
    /// what reaches that half; a face with no texel area holds none.
    #[test]
    fn the_image_s_bars_lie_on_the_face_they_are_mapped_to() {
        let corners = [
            [0.0, 0.0, 0.0],
            [6400.0, 0.0, 0.0],
            [6400.0, 6400.0, 0.0],
            [0.0, 6400.0, 0.0],
        ];
        let texels = [[0.0, 64.0], [64.0, 64.0], [64.0, 0.0], [0.0, 0.0]];
        let steel = bars_on_face(&corners, &texels, 1);
        assert!(steel.bars >= 7, "{}", steel.bars);
        for p in &steel.positions {
            let p = p.map(f64::from);
            assert!(p[0] >= -200.0 && p[0] <= 6600.0 && p[1] >= -200.0 && p[1] <= 6600.0);
            assert!(
                p[2].abs() <= 1.0 + BAR_THICKNESS * METRE,
                "{p:?} is off the face"
            );
        }
        let flat = bars_on_face(&corners, &[[1.0, 1.0]; 4], 1);
        assert!(flat.triangles.is_empty());
        let half = bars_on_face(
            &corners,
            &[[0.0, 64.0], [32.0, 64.0], [32.0, 32.0], [0.0, 32.0]],
            1,
        );
        assert!(half.bars > 0 && half.bars < steel.bars);
    }

    /// **The towers are built where the archive places them** (archive):
    /// mcc1scn1's tower, stump and thrown parts (3 placements, 9 blocks),
    /// mcc2scn1's two of each (6, 18); every lattice face of them replaced,
    /// each standing tower's frustum found and built as the structure, the
    /// tank's faces kept; the steel's triangles counted. `MERCS_LATTICE_DUMP`
    /// names a folder to write each block's steel to as `.obj` (block units).
    #[test]
    #[ignore = "needs original MW2.PRJ"]
    fn the_towers_are_built_where_the_archive_places_them() {
        let bytes = std::fs::read(std::env::var("MERCS_PRJ").unwrap()).unwrap();
        let resources = crate::assembly::bwd_resources(&bytes);
        let dump = std::env::var("MERCS_LATTICE_DUMP").ok().map(PathBuf::from);
        let structure = frustum(&tower()).unwrap().steel().triangles.len();
        for (scene, placements, blocks, keyed) in
            [("mcc1scn1", 3, 9, 105), ("mcc2scn1", 6, 18, 210)]
        {
            let closure = crate::assembly::closure_of(&resources, scene);
            let mut world = mercs_app::world::assemble(&bytes, &closure);
            let images = world.images.len();
            let (substitutes, census) = build(&bytes, &closure, &mut world);
            println!("{scene}: {census:?}");
            assert!(census.kept.is_empty(), "{:?}", census.kept);
            assert_eq!(census.placements, placements, "{scene}");
            assert_eq!(substitutes.len(), blocks, "{scene}");
            assert_eq!(census.keyed_faces, keyed, "{scene}");
            // One painted steel image, opaque, appended.
            assert_eq!(world.images.len(), images + 1);
            assert!(!world.images[images].carries_alpha());
            for s in &substitutes {
                let primitives = &s.package.blocks[&s.block];
                let steel = primitives.last().unwrap();
                assert_eq!(s.bindings.len(), primitives.len());
                assert_eq!(s.bindings.last().unwrap().image, Some(images));
                if s.package.poly == "S_ATFBSI" {
                    // The structure, and the tank's eleven faces as they were.
                    assert_eq!(steel.triangles.len(), structure);
                    assert_eq!(primitives.len(), 12);
                } else {
                    assert!(steel.triangles.len() > 100, "{}", s.package.poly);
                }
                if let Some(dir) = &dump {
                    std::fs::create_dir_all(dir).unwrap();
                    let mut obj = String::new();
                    for p in &steel.positions {
                        obj += &format!("v {} {} {}\n", p[0], p[1], p[2]);
                    }
                    for t in &steel.triangles {
                        obj += &format!("f {} {} {}\n", t[0] + 1, t[1] + 1, t[2] + 1);
                    }
                    let name = format!(
                        "{scene}-{}-{}-{}-block{}.obj",
                        s.placement.0, s.placement.1, s.package.poly, s.block
                    );
                    std::fs::write(dir.join(name), obj).unwrap();
                }
            }
        }
    }

    #[test]
    fn a_segment_is_clipped_to_a_triangle() {
        let t = [[0.0, 0.0], [10.0, 0.0], [0.0, 10.0]];
        let (a, b) = clip_to_triangle([-5.0, 2.0], [15.0, 2.0], t).unwrap();
        assert!((a[0] - 0.0).abs() < 1e-9 && (b[0] - 8.0).abs() < 1e-9);
        assert!(clip_to_triangle([20.0, 20.0], [30.0, 30.0], t).is_none());
        // Either winding.
        let r = [[0.0, 0.0], [0.0, 10.0], [10.0, 0.0]];
        assert!(clip_to_triangle([-5.0, 2.0], [15.0, 2.0], r).is_some());
    }

    /// **The paint is the image's own**: opaque, every painted texel kept,
    /// every clear one filled from painted ones.
    #[test]
    fn painted_steel_keeps_the_paint_and_fills_the_gaps() {
        let mut texels = vec![[0, 0, 0, 0]; 16];
        texels[5] = [100, 50, 40, 255];
        texels[10] = [60, 30, 20, 255];
        let keyed = Texture {
            width: 4,
            height: 4,
            mode_word: 2,
            texels,
        };
        let paint = painted_steel(&keyed);
        assert_eq!(paint.mode_word, 0);
        assert!(paint.texels.iter().all(|t| t[3] == 255));
        assert_eq!(paint.texels[5], [100, 50, 40, 255]);
        assert_eq!(paint.texels[10], [60, 30, 20, 255]);
        assert!(
            paint
                .texels
                .iter()
                .all(|t| (20..=100).contains(&t[0]) && (10..=50).contains(&t[1]))
        );
        assert!(!paint.carries_alpha());
    }
}
