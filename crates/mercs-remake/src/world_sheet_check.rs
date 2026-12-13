//! Does a remade terrain sheet meet the floor's relief? Stream W's check for
//! the sheets' detail pass (`docs/PLAN_ENHANCED_WORLD_AND_VR.md`, *W3*;
//! `docs/world-assets/sheets.md`).
//!
//! ```text
//! mercs-remake world-sheet-check <MW2.PRJ> <scene> <remade.glb | directory>
//!     [--class <ground class>] [--step <metres>] [--tolerance <metres>]
//!     [--csv <file>] [--views <new directory>] [--markers <file>]
//!     [--outline original|new] [--outside <metres>] [--bury <metres>]
//!     [--structure-rise <metres>]
//! ```
//!
//! **What must hold.** A sheet and the ground round it meet with no seam:
//! wherever the remade sheet's border lies on the floor, it lies at the height
//! the floor's relief (ADR 0048, `mercs_terrain`) has there, in every place
//! the scene puts the sheet. The relief is G2's function itself, built from
//! the mission's own masks (`mercs_app::relief_masks`, with the markers and
//! spawns of the assembled runtime), never a copy of it.
//!
//! **What it measures**, for each remade package and each placement of its
//! `POLY` in the scene (paired by the geometry key, never by name):
//!
//! - **the gap**: every border edge of the remake lying on the floor (both
//!   ends within [`FLOOR_BAND`] of the floor plane in the world) is sampled
//!   every `--step` (default 0.25 m), ends included, and each sample's height
//!   is compared with the relief's at the same `x`, `z`. The largest gap is
//!   reported at the starting strength (1) and at the slope cap, the
//!   strongest relief the rule allows;
//! - **the border kept**: every sample of the remake's border (open edges and
//!   floor edges) against the original's border, and every sample of the
//!   original's border against the remake's, so a remake that dropped or
//!   moved part of its border cannot pass by having less of it;
//! - **under the floor**: the lowest remade vertex, which must not go below
//!   the floor plane, where the floor would show through it;
//! - **outside the footprint**: how far, horizontally, the furthest remade
//!   vertex lies outside the original's footprint. Reported, not judged: the
//!   masks are built from the original's polygons.
//!
//! **The control.** The same gap is measured against a relief whose masks
//! leave the sheets and the roads out. That relief is not zero at the sheets'
//! borders, so the control must find a gap past the tolerance at every
//! placement, or the check is refused as vacuous there. The roads go too because G2's road shape is every
//! drawn triangle lying in the floor plane, which takes in a closed sheet's
//! underside (`TL1WHAMO`'s): with the roads kept, the hill's control read
//! zero all round. Where other masks hold the floor flat round a sheet too
//! (L9a: tra1's dunes stand inside the play area's clearings), that control
//! reads zero; a second control with no masks at all must then find the gap,
//! and the run says at how many placements it took it.
//!
//! **For W5** it prints what the sheet's collision would be under the relief
//! rule: the remake's own triangles, their count and the SHA-256 of their
//! positions.
//!
//! **`--markers`** (L8) writes, per package, every marker in use and every
//! spawn of the scene in the sheet's own model space (glTF axes, archive
//! units), for the detail pass to keep its carve clear of them, and for each
//! one over a placement's footprint the original's and the remake's top
//! surface there: how far the remake let it drop, and the remade ground's
//! slope under it. A marker the remake moves is a marker it may have taken
//! out of reach. With it (L9a), every structure placement in the scene
//! (node kinds 0, 1, 2 and 7) whose footprint, the plan's convex hull of its
//! drawn corners sampled every 2 m, lies over the sheet: its footprint in the
//! sheet's model space (`structures_model`, for the carve to keep clear) and
//! the original's and the remake's ground under every sample over the sheet.
//! A structure stands on the original surface (W11 settles structures
//! against it), so ground under one that moves past the tolerance fails the
//! check. L9b: a sheet the packages leave the original's (no package of its
//! `POLY` under the packages folder) stands on a remade sheet as a structure
//! does, by its footprint: mou1scn1's dish (`T_1MNDSH`, a metal mesh) in the
//! crater of the remade mountain, and rec1scn1's own sheets beside the
//! mountains it shares with mou1scn1. The remade sheets are judged against
//! each other by the border alone.
//!
//! **Under the floor** (L9a): a sheet authored partly under the floor plane
//! (tra1's dunes, to 6.4 m) may lie as low as its original, never lower.
//!
//! **Over the floor** (L9b): a sheet the scene places wholly over the floor
//! band (sur1scn1 lifts six of its hills 0.28 m; mou1scn1's `TMAMNTNA` lies
//! 1 cm up) meets the floor at its own lowest level, the lift, a seam its
//! original keeps: its edges at that level are its floor border, and the gap
//! is measured against the relief raised by the lift.
//!
//! **A mission with no relief** (L11: the space missions, spa1-3, whose
//! relief reads amplitude 0 at the cap): the floor is its plane, so no
//! control can find a gap and none is asked for; a placement is judged by its
//! floor border against the plane (at its lift), its border kept, its lowest
//! point, its markers and its structures. A sheet such a scene lifts wholly
//! off the plane with no edge at its lift (spa1's and spa2's station slab,
//! 1,876 m up, its lowest point one corner) meets nothing and needs no floor
//! border. **A line where the floor plane crosses a sheet** is kept where
//! each of its points lies on the other's surface within the tolerance, not
//! only on the other's line: across a surface meeting the plane at a shallow
//! grade (spa3's slab underside) a hundredth of a unit of height moves the
//! line itself a centimetre. **A structure standing more than the support's
//! band (10 m) over the original ground everywhere under it on a sheet**
//! (spa3's plate on the deck, over the cave's roof and floor in plan) does
//! not stand on that sheet: its row is printed, not judged.
//!
//! **`--outline new`** (terrain made anew): a sheet whose mesh is wholly
//! new has a new outline, inside the original's footprint, and may share a
//! new seam with the sheets it abuts (a crater's rim and its bowl, a range's
//! pieces), so its border is not the original's and the border kept, the gap
//! and the lowest point say nothing of it. `--outline original`, the
//! default, is everything above, unchanged. Under `new` a placement is
//! judged by ([`measure_outline`]):
//!
//! - **inside the footprints**: no sample of the remake's border, and no
//!   remade corner standing over the ground by more than the tolerance, lies
//!   more than `--outside` (default 0.05 m) outside the footprints of the
//!   scene's sheets, all of them together: the relief's own sheet masks
//!   (every kind-5 sheet's polygons in plan), inside which the ground is
//!   flat. A group of abutting sheets cut from one mesh shares its new seam
//!   along that mesh's triangles, so one member may reach into its
//!   neighbour's footprint; none may reach outside them all;
//! - **every border sample seated or joined**: *joined*, within the
//!   tolerance, in space, of the border of another sheet the scene places
//!   (its remake's where the packages hold one, the archive's own
//!   otherwise); or *seated*, the relief's height there less its own, at
//!   strength 1 and at the cap, from the tolerance under zero (never over
//!   the ground, a gap under the edge) to `--bury` (default 0.6 m: a block
//!   the scenes place at different heights has its foot at the lowest
//!   floor any gives it, and under the flat ground in the others). The
//!   ground is the relief itself, not raised by a placement's lift. A
//!   sample that is neither fails, and the worst is printed: where, how
//!   deep, how far the nearest other border;
//! - **nothing sunk**: no remade corner more than `--bury` under the
//!   relief there at either strength, **or than the original's own deepest
//!   corner lies** (a pit the original digs under its floor, lut1scn1's big
//!   rings 4.04 m, may be made anew as deep and no deeper; the owner's
//!   answer of 2026-11-29, "keep it under the floor").
//!
//! **Beyond** (a sheet's back that dives under the ground; the owner's
//! checklist 34 answers, the mcc canyon walls made the canyon's side of a
//! tableland, ADR 0049): a package's `remake.json` may name a region of its
//! plan, `beyond` (polygons of `[x, z]` in metres in the sheet's model
//! frame), where it stands behind its face on ground that is not flat. In
//! that region alone the first and last rules do not hold (a corner there
//! may stand over the ground outside the footprints, or lie deeper than
//! `--bury` under it), and a border sample there that is neither seated nor
//! joined passes as **dived** when it lies under the ground at both
//! strengths, at any depth: an edge that stands over the ground still
//! fails. Outside the region every rule holds as above, so the face and its
//! foot are judged as any sheet's.
//!
//! Its border is its open edges alone ([`open_border`]), the edges one
//! triangle of the package's drawn blocks uses: no floor edge, point or
//! crossing line of the original rule is border here. A mesh made anew has
//! its corners on whole centimetres, so an edge inside its foot can lie
//! exactly at the level the scene lifts the original to, where the
//! original rule would take it for a floor edge. A neighbour the packages
//! leave the archive's keeps the archive's border, floor edges and all.
//! **Its control**: the border lies in the ground, not on it, so what the control
//! must find is the ground itself moving, past the tolerance, under the
//! seated samples when the masks leave the sheets and the
//! roads out (and, as above, with no masks at all where other masks hold
//! the floor flat). A placement with no seated sample (a bowl
//! joined to its rim all round) meets no ground and has no control. The
//! key, the markers and the collision line are as above. **Its structures**
//! ([`structure_rise`]): a structure stands on the floor and the sheet
//! pokes through or round it, and a sheet made anew may be cleared from
//! under it (it then stands on the flat ground) or pass under it a little
//! differently, so the ground under one need not be the original's to the
//! tolerance. It must be nowhere higher than it was by more than
//! `--structure-rise` (default 0.01 m): a structure is never buried deeper
//! than it was. The ground at a footprint sample is the higher of the
//! relief there and the top of the packaged sheets over it, their
//! originals before and their remakes after, all the scene places and not
//! this sheet's alone (a group cut from one mesh hands part of one
//! member's footprint to its neighbour's remake). **Under a roof the
//! ground is the floor** ([`TopIndex::over`]): where an even number of the
//! remade sheets' faces pass over a sample above the structure's own
//! lowest corner, the lowest of them is a roof with rock over it (a bore
//! through a mountain, med1scn1's road under range A), the structure
//! stands in the open space under it, and those samples are counted with
//! the lowest roof over one. Samples with no remade
//! sheet under them are counted, on the floor, and fail nothing; the
//! largest rise and the largest drop are printed with where each is, and
//! written to the markers file beside the fields it had. **A filled
//! opening** ([`structure_rise`]): a package's `remake.json` may name a
//! region of its plan, `filled` (polygons of `[x, z]` metres in the sheet's
//! model frame), where the original's surface was open under a structure
//! and the remake fills it (mou1scn1's shaft under the HPG station, made a
//! pit with its floor at the station's lowest corner); there the ground the
//! structure had is taken as no lower than its own lowest corner.
//! It prints, per placement, the seated, joined (with which sheets, and
//! the furthest a joined sample lies from the border it joins) and failing
//! lengths, the least and the most ground over a sample in it, the
//! remake's highest point against the original's, and the share of the
//! original's footprint the remake covers.
//!
//! **`--views`** writes, per package, what the review renders need
//! (`tools/remake/world_sheet_review.py`): two cameras looking at the
//! remake's floor border nearest the play area, and under each a patch of
//! the floor's relief (flat, at strength 1 and at the cap) with the map's
//! floor image, in the sheet's own model space.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};

use mercs_assets::scene::{self, SCENE_BASIS};
use mercs_assets::{groups, mission_runtime as assembly};
use mercs_formats::bwd_scene::Matrix4;
use mercs_sim::mission_runtime::StandIns;
use mercs_terrain::{GroundClass, MaskInputs, Relief, ReliefParams};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use crate::gltf;
use crate::world_box_check::REMAKE_FORMAT;
use crate::world_census::GeometryCache;
use crate::world_export::{self, UNIT_SCALE};

/// The default tolerance: one archive unit.
pub const DEFAULT_TOLERANCE_M: f64 = 0.01;
/// The default spacing of the border's samples.
pub const DEFAULT_STEP_M: f64 = 0.25;
/// A point within this of the floor plane is on the floor, in archive units
/// (the detail pass pins the same band, `FLOOR_EPS`).
pub const FLOOR_BAND: f64 = 0.5;
/// The strength that reaches the slope cap for every class.
pub const CAP_STRENGTH: f64 = 1.0e6;
/// L11: whether a relief has any height to meet. The space missions' reads
/// amplitude 0 at the cap: their floor is its plane, and the control that
/// keeps the check from being vacuous elsewhere has nothing to find there.
#[must_use]
pub fn relief_present(amplitude_at_cap: f64) -> bool {
    amplitude_at_cap > 0.0
}

/// L11: whether a structure stands on a sheet: its lowest corner no more
/// than the support's band (`mercs_sim::support::SUPPORT_BAND`, 10 m) over
/// the highest original ground under its footprint there (archive metres,
/// as the check's rows give them). One higher stands on something else.
#[must_use]
pub fn stands_on(lowest_m: f64, ground_max_m: f64) -> bool {
    lowest_m <= ground_max_m + metres(f64::from(mercs_sim::support::SUPPORT_BAND))
}

/// L11: whether a placement must have a floor border to meet: always where
/// there is relief, and on the plane of a mission with none unless the
/// scene lifts the sheet wholly off it (spa1scn1 and spa2scn1 stand the
/// station's slab 1,876 m up, its lowest point one corner): a sheet in the
/// air meets nothing, and is judged by its border kept and its lowest point.
#[must_use]
pub fn floor_border_required(relief: bool, lift: f64) -> bool {
    relief || lift <= 0.0
}

/// G1's table: every scene's floor class.
const GROUND_CLASSES: &str = include_str!("../../mercs-terrain/data/ground-classes.csv");

pub type P3 = [f64; 3];

/// A border edge: its two ends, and whether both lie on the floor.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Edge {
    pub ends: [P3; 2],
    pub floor: bool,
}

/// The border of a triangle soup: every edge one triangle alone uses, and
/// every edge on the floor (both ends on it) that a triangle rising off the
/// floor uses: where a closed sheet's sides meet its underside. An edge
/// between two triangles both lying on the floor is inside the underside,
/// which the floor hides, and is not border. (The detail pass pins more: every
/// vertex on the floor.) Corners are welded by their exact bits, so the
/// copies an exporter writes per normal or UV are one vertex. `place` takes a
/// corner to the world; `on_floor` judges a world point.
pub fn border(
    triangles: &[[[f32; 3]; 3]],
    place: &dyn Fn([f32; 3]) -> P3,
    on_floor: &dyn Fn(P3) -> bool,
) -> Vec<Edge> {
    let mut ids: HashMap<[u32; 3], usize> = HashMap::new();
    let mut points: Vec<P3> = Vec::new();
    let mut id = |p: [f32; 3]| {
        let key = p.map(f32::to_bits);
        *ids.entry(key).or_insert_with(|| {
            points.push(place(p));
            points.len() - 1
        })
    };
    // Per edge: how many triangles use it, and how many of those rise.
    let mut uses: BTreeMap<(usize, usize), (usize, usize)> = BTreeMap::new();
    let mut corners = Vec::with_capacity(triangles.len());
    for t in triangles {
        let c = [id(t[0]), id(t[1]), id(t[2])];
        if c[0] != c[1] && c[1] != c[2] && c[0] != c[2] {
            corners.push(c);
        }
    }
    for c in corners {
        let rises = !c.iter().all(|&i| on_floor(points[i]));
        for (a, b) in [(c[0], c[1]), (c[1], c[2]), (c[2], c[0])] {
            let entry = uses.entry((a.min(b), a.max(b))).or_default();
            entry.0 += 1;
            entry.1 += usize::from(rises);
        }
    }
    uses.into_iter()
        .filter_map(|((a, b), (count, rising))| {
            let ends = [points[a], points[b]];
            let floor = on_floor(ends[0]) && on_floor(ends[1]);
            (count == 1 || (floor && rising > 0)).then_some(Edge { ends, floor })
        })
        .collect()
}

/// terrain-1: every distinct placed corner of a triangle soup lying on the
/// floor, as a floor edge of no length, in the soup's order: where a sheet
/// meets the floor at points and along no edge (a crater's bowl, a cone down
/// to one corner on the floor).
pub fn floor_points(
    triangles: &[[[f32; 3]; 3]],
    place: &dyn Fn([f32; 3]) -> P3,
    on_floor: &dyn Fn(P3) -> bool,
) -> Vec<Edge> {
    let mut seen: HashSet<[u32; 3]> = HashSet::new();
    let mut out = Vec::new();
    for c in triangles.iter().flatten() {
        if !seen.insert(c.map(f32::to_bits)) {
            continue;
        }
        let p = place(*c);
        if on_floor(p) {
            out.push(Edge {
                ends: [p, p],
                floor: true,
            });
        }
    }
    out
}

/// Where a placed triangle soup crosses the floor plane (L9a): for every
/// triangle with a corner more than [`FLOOR_BAND`] under the floor and one
/// more than that over it, the segment along which the floor cuts it, as a
/// floor edge. The floor meets such a sheet along that line, not along an
/// edge: tra1's dunes are authored partly under the floor, and gra2scn1
/// sinks TL1GRAVB 10 m. A soup lying on or over the floor has none.
pub fn crossings(triangles: &[[[f32; 3]; 3]], place: &dyn Fn([f32; 3]) -> P3) -> Vec<Edge> {
    let mut out = Vec::new();
    for t in triangles {
        let w = t.map(place);
        let lo = w.iter().map(|c| c[1]).fold(f64::INFINITY, f64::min);
        let hi = w.iter().map(|c| c[1]).fold(f64::NEG_INFINITY, f64::max);
        if lo >= -FLOOR_BAND || hi <= FLOOR_BAND {
            continue;
        }
        let mut points: Vec<P3> = Vec::new();
        for (a, b) in [(w[0], w[1]), (w[1], w[2]), (w[2], w[0])] {
            if a[1].abs() <= FLOOR_BAND {
                points.push([a[0], 0.0, a[2]]);
            } else if b[1].abs() > FLOOR_BAND && (a[1] < 0.0) != (b[1] < 0.0) {
                let s = a[1] / (a[1] - b[1]);
                points.push([a[0] + (b[0] - a[0]) * s, 0.0, a[2] + (b[2] - a[2]) * s]);
            }
        }
        points.dedup();
        if let [a, b, ..] = points[..]
            && distance(a, b) > 0.0
        {
            out.push(Edge {
                ends: [a, b],
                floor: true,
            });
        }
    }
    out
}

/// How near the floor plane a triangle must reach for [`NearFloor`] to hold
/// it, archive units: a point on the plane is never nearer than this to a
/// triangle lying wholly beyond it.
const SURFACE_REACH: f64 = 2.0;
/// [`NearFloor`]'s plan cells, archive units.
const NEAR_CELL: f64 = 5_000.0;

/// L11: the triangles of a placed soup that reach within [`SURFACE_REACH`]
/// of the floor plane, by plan cell, for the distance from a point of the
/// floor's line to the surface.
struct NearFloor {
    triangles: Vec<[P3; 3]>,
    cells: HashMap<(i64, i64), Vec<usize>>,
}

impl NearFloor {
    fn new(triangles: &[[[f32; 3]; 3]], place: &dyn Fn([f32; 3]) -> P3) -> Self {
        let mut out = Self {
            triangles: Vec::new(),
            cells: HashMap::new(),
        };
        for t in triangles {
            let w = t.map(place);
            let lo = w.iter().map(|c| c[1]).fold(f64::INFINITY, f64::min);
            let hi = w.iter().map(|c| c[1]).fold(f64::NEG_INFINITY, f64::max);
            if lo > SURFACE_REACH || hi < -SURFACE_REACH {
                continue;
            }
            let i = out.triangles.len();
            out.triangles.push(w);
            let x = [0, 2].map(|k| w.iter().map(|c| c[k]).fold(f64::INFINITY, f64::min));
            let y = [0, 2].map(|k| w.iter().map(|c| c[k]).fold(f64::NEG_INFINITY, f64::max));
            for cx in cell_of(x[0], NEAR_CELL)..=cell_of(y[0], NEAR_CELL) {
                for cz in cell_of(x[1], NEAR_CELL)..=cell_of(y[1], NEAR_CELL) {
                    out.cells.entry((cx, cz)).or_default().push(i);
                }
            }
        }
        out
    }

    /// The distance from `p` (on the floor plane) to the nearest held
    /// triangle, or infinity past [`SURFACE_REACH`], where a triangle not
    /// held may be nearer.
    fn distance(&self, p: P3) -> f64 {
        let (cx, cz) = (cell_of(p[0], NEAR_CELL), cell_of(p[2], NEAR_CELL));
        let mut best = f64::INFINITY;
        for dx in -1..=1 {
            for dz in -1..=1 {
                for &i in self
                    .cells
                    .get(&(cx + dx, cz + dz))
                    .map_or(&[][..], Vec::as_slice)
                {
                    best = best.min(to_triangle(p, self.triangles[i]));
                }
            }
        }
        if best > SURFACE_REACH {
            f64::INFINITY
        } else {
            best
        }
    }
}

/// The distance from a point to a triangle in space (Ericson's closest
/// point, *Real-Time Collision Detection* 5.1.5).
#[must_use]
pub fn to_triangle(p: P3, t: [P3; 3]) -> f64 {
    let sub = |a: P3, b: P3| [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
    let dot = |a: P3, b: P3| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let [a, b, c] = t;
    let (ab, ac, ap) = (sub(b, a), sub(c, a), sub(p, a));
    let at = |u: f64, v: f64| distance(p, [0, 1, 2].map(|k| a[k] + ab[k] * u + ac[k] * v));
    let (d1, d2) = (dot(ab, ap), dot(ac, ap));
    if d1 <= 0.0 && d2 <= 0.0 {
        return distance(p, a);
    }
    let bp = sub(p, b);
    let (d3, d4) = (dot(ab, bp), dot(ac, bp));
    if d3 >= 0.0 && d4 <= d3 {
        return distance(p, b);
    }
    let vc = d1 * d4 - d3 * d2;
    if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 {
        return at(d1 / (d1 - d3), 0.0);
    }
    let cp = sub(p, c);
    let (d5, d6) = (dot(ab, cp), dot(ac, cp));
    if d6 >= 0.0 && d5 <= d6 {
        return distance(p, c);
    }
    let vb = d5 * d2 - d1 * d6;
    if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 {
        return at(0.0, d2 / (d2 - d6));
    }
    let va = d3 * d6 - d5 * d4;
    if va <= 0.0 && (d4 - d3) >= 0.0 && (d5 - d6) >= 0.0 {
        let w = (d4 - d3) / ((d4 - d3) + (d5 - d6));
        return distance(p, [0, 1, 2].map(|k| b[k] + (c[k] - b[k]) * w));
    }
    let denom = 1.0 / (va + vb + vc);
    at(vb * denom, vc * denom)
}

/// Points along a segment every `step` or closer, both ends included.
#[must_use]
pub fn samples(ends: [P3; 2], step: f64) -> Vec<P3> {
    let [a, b] = ends;
    let length = distance(a, b);
    let n = ((length / step).ceil() as usize).max(1);
    (0..=n)
        .map(|i| {
            let t = i as f64 / n as f64;
            [0, 1, 2].map(|k| a[k] + (b[k] - a[k]) * t)
        })
        .collect()
}

fn distance(a: P3, b: P3) -> f64 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
}

/// The distance from `p` to the segment `ends`.
#[must_use]
pub fn to_segment(p: P3, ends: [P3; 2]) -> f64 {
    let [a, b] = ends;
    let ab = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
    let ap = [p[0] - a[0], p[1] - a[1], p[2] - a[2]];
    let len2 = ab[0] * ab[0] + ab[1] * ab[1] + ab[2] * ab[2];
    let t = if len2 > 0.0 {
        ((ap[0] * ab[0] + ap[1] * ab[1] + ap[2] * ab[2]) / len2).clamp(0.0, 1.0)
    } else {
        0.0
    };
    distance(p, [a[0] + ab[0] * t, a[1] + ab[1] * t, a[2] + ab[2] * t])
}

/// Segments bucketed on the ground plane, for nearest-segment queries.
pub struct SegmentGrid {
    cell: f64,
    segments: Vec<[P3; 2]>,
    cells: HashMap<(i64, i64), Vec<usize>>,
}

impl SegmentGrid {
    #[must_use]
    pub fn new(segments: Vec<[P3; 2]>, cell: f64) -> Self {
        let mut cells: HashMap<(i64, i64), Vec<usize>> = HashMap::new();
        for (index, [a, b]) in segments.iter().enumerate() {
            let (x0, x1) = (cell_of(a[0].min(b[0]), cell), cell_of(a[0].max(b[0]), cell));
            let (z0, z1) = (cell_of(a[2].min(b[2]), cell), cell_of(a[2].max(b[2]), cell));
            for cx in x0..=x1 {
                for cz in z0..=z1 {
                    cells.entry((cx, cz)).or_default().push(index);
                }
            }
        }
        Self {
            cell,
            segments,
            cells,
        }
    }

    /// The distance to the nearest segment but `skip`, by visiting the
    /// cells round `p` and then, if none is that near, every segment.
    #[must_use]
    pub fn nearest_other(&self, p: P3, skip: usize) -> f64 {
        let (cx, cz) = (cell_of(p[0], self.cell), cell_of(p[2], self.cell));
        let mut best = f64::INFINITY;
        for dx in -1..=1 {
            for dz in -1..=1 {
                for &i in self
                    .cells
                    .get(&(cx + dx, cz + dz))
                    .map_or(&[][..], Vec::as_slice)
                {
                    if i != skip {
                        best = best.min(to_segment(p, self.segments[i]));
                    }
                }
            }
        }
        if best <= self.cell {
            return best;
        }
        self.segments
            .iter()
            .enumerate()
            .filter(|(i, _)| *i != skip)
            .map(|(_, s)| to_segment(p, *s))
            .fold(f64::INFINITY, f64::min)
    }

    /// The distance to the nearest segment: exact when one lies within a
    /// cell of `p`, and otherwise found by visiting every segment.
    #[must_use]
    pub fn nearest(&self, p: P3) -> f64 {
        let (cx, cz) = (cell_of(p[0], self.cell), cell_of(p[2], self.cell));
        let mut best = f64::INFINITY;
        for dx in -1..=1 {
            for dz in -1..=1 {
                for &i in self
                    .cells
                    .get(&(cx + dx, cz + dz))
                    .map_or(&[][..], Vec::as_slice)
                {
                    best = best.min(to_segment(p, self.segments[i]));
                }
            }
        }
        if best <= self.cell {
            return best;
        }
        self.segments
            .iter()
            .map(|s| to_segment(p, *s))
            .fold(f64::INFINITY, f64::min)
    }
}

fn cell_of(v: f64, cell: f64) -> i64 {
    (v / cell).floor() as i64
}

/// How far `p` lies outside a triangle on the ground plane (`[x, z]`), zero
/// inside or on it.
#[must_use]
pub fn outside_triangle(p: [f64; 2], t: [[f64; 2]; 3]) -> f64 {
    let cross = |a: [f64; 2], b: [f64; 2], c: [f64; 2]| {
        (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
    };
    let d = [
        cross(t[0], t[1], p),
        cross(t[1], t[2], p),
        cross(t[2], t[0], p),
    ];
    let inside =
        (d[0] >= 0.0 && d[1] >= 0.0 && d[2] >= 0.0) || (d[0] <= 0.0 && d[1] <= 0.0 && d[2] <= 0.0);
    if inside {
        return 0.0;
    }
    let lift = |q: [f64; 2]| [q[0], 0.0, q[1]];
    (0..3)
        .map(|i| to_segment(lift(p), [lift(t[i]), lift(t[(i + 1) % 3])]))
        .fold(f64::INFINITY, f64::min)
}

/// One placement of a sheet in the scene.
#[derive(Debug, Clone)]
pub struct Placement {
    pub resource: String,
    pub index: usize,
    pub kind: i16,
    pub world: Matrix4,
    pub scale: [f64; 3],
}

impl Placement {
    /// A model-space point (archive units) in the world.
    #[must_use]
    pub fn place(&self, p: [f32; 3]) -> P3 {
        let scaled = [0, 1, 2].map(|k| f64::from(p[k]) * self.scale[k]);
        self.world.transform_point(scaled)
    }

    /// A world point back in model space, for a rigid placement: `None` when
    /// the matrix is not a rotation and a translation.
    #[must_use]
    pub fn unplace(&self, w: P3) -> Option<P3> {
        let r = &self.world.rows;
        for i in 0..3 {
            for j in 0..3 {
                let dot: f64 = (0..3).map(|k| r[i][k] * r[j][k]).sum();
                let want = if i == j { 1.0 } else { 0.0 };
                if (dot - want).abs() > 1e-9 {
                    return None;
                }
            }
        }
        let d = [w[0] - r[0][3], w[1] - r[1][3], w[2] - r[2][3]];
        let local: P3 = [0, 1, 2].map(|j| (0..3).map(|i| r[i][j] * d[i]).sum());
        Some([0, 1, 2].map(|k| local[k] / self.scale[k]))
    }
}

/// Every placement of geometry `id` in a closure.
fn placements_of(closure: &[(String, Vec<u8>)], id: i16) -> Vec<Placement> {
    let mut out = Vec::new();
    for resolved in scene::resolve_closure(closure) {
        let Some(resolution) = resolved.resolution.as_ref() else {
            continue;
        };
        let worlds = scene::world_matrices(resolution, SCENE_BASIS);
        for placement in &resolution.placements {
            if placement.record.geometry_id != id {
                continue;
            }
            let Some(world) = worlds.get(placement.index).copied().flatten() else {
                continue;
            };
            out.push(Placement {
                resource: resolved.name.clone(),
                index: placement.index,
                kind: placement.node_kind,
                world,
                scale: placement.record.build_scale.map(f64::from),
            });
        }
    }
    out
}

/// The scene's floor class from G1's table.
#[must_use]
pub fn floor_class(scene: &str) -> Option<GroundClass> {
    GROUND_CLASSES.lines().skip(1).find_map(|line| {
        let cells: Vec<&str> = line.split(',').collect();
        (cells.len() > 4 && cells[0].eq_ignore_ascii_case(scene) && cells[1] == "floor")
            .then(|| GroundClass::from_name(cells[4]))
            .flatten()
    })
}

/// The client's stand-ins, as `mercs-tool relief-preview` takes them: only
/// the placement matters here, since the spawns are where each group put
/// its actors.
fn stand_ins() -> StandIns {
    use mercs_sim::mission_runtime::{FacingHeading, HeatOverridePenalty, LegLoss};
    StandIns {
        target_radius: 3_000.0,
        target_range: 10_000.0,
        destruction_threshold: 40.0,
        player_actor: 0,
        muzzle_height: 1_000.0,
        stand_in_actor: None,
        ai_circle_strafe: false,
        leg_loss: LegLoss::TwoStage,
        facing_heading: FacingHeading::Torso,
        durability_scale: 1.0,
        difficulty: None,
        place_player_at_spawn: true,
        spawn_fall_is_harmless: true,
        convergence: mercs_sim::convergence::Convergence::Converged,
        convergence_minimum: mercs_sim::convergence::MINIMUM_CONVERGENCE_DISTANCE,
        heat_override_penalty: HeatOverridePenalty::CentreTorso,
        heat_override_share: mercs_sim::mission_runtime::OVERRIDE_STRUCTURE_SHARE,
        ai_needs_line_of_fire: false,
        ai_clears_wrecks: false,
        flyers_give_way: false,
        ground_relief: false,
        reticle_takes_first_press: false,
        lock_with_any_launcher: false,
        lock_needs_sight: false,
        narc_plants_beacon: true,
        group_volleys: true,
    }
}

/// What one remade package holds, for the check.
#[derive(Debug, Clone)]
pub struct Package {
    pub key: String,
    pub poly: String,
    /// Every drawn triangle in archive units, model space.
    pub triangles: Vec<[[f32; 3]; 3]>,
    /// `remake.json`'s `beyond` beside the model: the region of its plan
    /// where its back may dive under the ground (polygons of `[x, z]`,
    /// archive units, model space); empty for every other package.
    pub beyond: Vec<Vec<[f64; 2]>>,
    /// `remake.json`'s `filled` beside the model: the region of its plan
    /// where the original's surface was open and the remake fills it (a pit
    /// under a structure that stood over no ground of the sheet), polygons of
    /// `[x, z]`, archive units, model space; empty for every other package
    /// ([`structure_rise`]).
    pub filled: Vec<Vec<[f64; 2]>>,
}

/// `remake.json`'s `beyond` in the package folder `dir`, read as metres and
/// returned in archive units; empty without the file or the field.
///
/// # Errors
/// A `beyond` that is not a list of polygons of three or more `[x, z]`.
pub fn beyond_of(dir: &Path) -> Result<Vec<Vec<[f64; 2]>>, String> {
    region_of(dir, "beyond")
}

/// `remake.json`'s `filled` in the package folder `dir`, as [`beyond_of`]
/// reads `beyond`: a region where the original had an opening a structure
/// stood over, which the remake fills ([`structure_rise`]).
///
/// # Errors
/// A `filled` that is not a list of polygons of three or more `[x, z]`.
pub fn filled_of(dir: &Path) -> Result<Vec<Vec<[f64; 2]>>, String> {
    region_of(dir, "filled")
}

/// A region `field` of `remake.json` in the package folder `dir` (a list of
/// polygons of `[x, z]` metres), returned in archive units; empty without
/// the file or the field.
fn region_of(dir: &Path, field: &str) -> Result<Vec<Vec<[f64; 2]>>, String> {
    let Ok(text) = std::fs::read(dir.join("remake.json")) else {
        return Ok(Vec::new());
    };
    let remake: Value =
        serde_json::from_slice(&text).map_err(|e| format!("{}: {e}", dir.display()))?;
    let Some(list) = remake.get(field) else {
        return Ok(Vec::new());
    };
    let bad = || {
        format!(
            "{}: remake.json's {field} is not a list of polygons of [x, z] metres",
            dir.display()
        )
    };
    let per_metre = (1.0 / f64::from(UNIT_SCALE)).round();
    let mut out = Vec::new();
    for polygon in list.as_array().ok_or_else(bad)? {
        let mut points = Vec::new();
        for p in polygon.as_array().ok_or_else(bad)? {
            let xz = p.as_array().ok_or_else(bad)?;
            match (
                xz.first().and_then(Value::as_f64),
                xz.get(1).and_then(Value::as_f64),
                xz.len(),
            ) {
                (Some(x), Some(z), 2) => points.push([x * per_metre, z * per_metre]),
                _ => return Err(bad()),
            }
        }
        if points.len() < 3 {
            return Err(bad());
        }
        out.push(points);
    }
    Ok(out)
}

/// Whether `p` lies inside any of `polygons` (even-odd, in plan).
#[must_use]
pub fn inside_any(polygons: &[Vec<[f64; 2]>], p: [f64; 2]) -> bool {
    polygons.iter().any(|poly| {
        let mut inside = false;
        let mut j = poly.len() - 1;
        for i in 0..poly.len() {
            let (a, b) = (poly[i], poly[j]);
            if (a[1] > p[1]) != (b[1] > p[1])
                && p[0] < (b[0] - a[0]) * (p[1] - a[1]) / (b[1] - a[1]) + a[0]
            {
                inside = !inside;
            }
            j = i;
        }
        inside
    })
}

/// Read a remade package: its key, `POLY` name and drawn triangles.
pub fn read_package(file: &Path) -> Result<Package, String> {
    let bytes = std::fs::read(file).map_err(|e| format!("{}: {e}", file.display()))?;
    let document = gltf::parse(&bytes)?;
    let extras = document
        .walk()?
        .iter()
        .find(|(_, parent, _)| parent.is_none())
        .map(|(index, _, _)| document.node(*index)["extras"].clone())
        .unwrap_or(Value::Null);
    if extras["format"].as_str() != Some(REMAKE_FORMAT) {
        return Err(format!("{}: not a remade world package", file.display()));
    }
    let key = extras["geometry_key"]
        .as_str()
        .ok_or("the package carries no geometry_key")?
        .to_owned();
    let poly = extras["poly"].as_str().unwrap_or("").to_owned();
    let mut triangles = Vec::new();
    for (name, list) in world_export::node_triangles(&bytes)? {
        if name.starts_with("collision.") {
            continue;
        }
        triangles.extend(list.into_iter().map(|(_, t)| t));
    }
    let (beyond, filled) = match file.parent() {
        Some(dir) => (beyond_of(dir)?, filled_of(dir)?),
        None => (Vec::new(), Vec::new()),
    };
    Ok(Package {
        key,
        poly,
        triangles,
        beyond,
        filled,
    })
}

/// The SHA-256 of a triangle list's positions, little-endian `f32`, in order.
#[must_use]
pub fn positions_sha256(triangles: &[[[f32; 3]; 3]]) -> String {
    let mut hash = Sha256::new();
    for t in triangles {
        for p in t {
            for v in p {
                hash.update(v.to_le_bytes());
            }
        }
    }
    format!("{:x}", hash.finalize())
}

/// One package at one placement, measured.
#[derive(Debug, Clone, Default)]
pub struct Measured {
    pub floor_border_m: f64,
    pub floor_samples: usize,
    /// The largest gap at strength 1, at the cap, and in the control.
    pub gap: [f64; 3],
    pub border_moved: f64,
    pub border_lost: f64,
    pub lowest: f64,
    /// The original's lowest corner (L9a): a sheet authored partly under
    /// the floor (tra1's dunes) may lie as low as its original, no lower.
    pub original_lowest: f64,
    pub outside_footprint: f64,
    /// The original's zero-width cracks (L8): open edges lying along other
    /// open edges, which a remake's weld closes; left out of the border kept.
    pub cracks: usize,
    /// L9b: how far the scene places the original's lowest corner over the
    /// floor, when all of it lies over the floor band (zero otherwise); the
    /// floor border is at that level.
    pub lift: f64,
}

/// The border edges that lie along other border edges for their whole
/// length (between 5% and 95% of it, every `step`, within `tolerance`): the
/// two sides of a zero-width crack, such as `TL1LUTRA`'s T-junction, where
/// one face's edge meets two of its neighbour's collinear ones and the
/// archive never joined them. A remake that welds the crack shut has no
/// border there, and loses nothing.
#[must_use]
pub fn crack_edges(edges: &[Edge], step: f64, tolerance: f64) -> Vec<bool> {
    let grid = SegmentGrid::new(edges.iter().map(|e| e.ends).collect(), 2_000.0);
    edges
        .iter()
        .enumerate()
        .map(|(index, e)| {
            let [a, b] = e.ends;
            let length = distance(a, b);
            if length <= 2.0 * tolerance {
                return false;
            }
            let n = ((0.9 * length / step).ceil() as usize).max(1);
            (0..=n).all(|i| {
                let t = 0.05 + 0.9 * i as f64 / n as f64;
                let p = [0, 1, 2].map(|k| a[k] + (b[k] - a[k]) * t);
                grid.nearest_other(p, index) <= tolerance
            })
        })
        .collect()
}

/// Measure one remake against its original at one placement. Everything in
/// archive units. `reliefs` are strength 1, the cap and the control.
pub fn measure(
    remade: &[[[f32; 3]; 3]],
    original: &[[[f32; 3]; 3]],
    placement: &Placement,
    reliefs: [&Relief; 3],
    step: f64,
) -> Measured {
    let place = |p: [f32; 3]| placement.place(p);
    let mut out = Measured::default();
    // L9b: a sheet the scene places wholly over the floor (sur1scn1 lifts its
    // hills 0.28 m) meets the floor at its own lowest level, the lift, which
    // its original keeps as a seam: its edges there are its floor border,
    // measured against the relief raised by the lift.
    let original_low = original
        .iter()
        .flatten()
        .map(|c| place(*c)[1])
        .fold(f64::INFINITY, f64::min);
    out.lift = if original_low > FLOOR_BAND {
        original_low
    } else {
        0.0
    };
    let lift = out.lift;
    let on_floor = |p: P3| (p[1] - lift).abs() <= FLOOR_BAND;
    let mut edges = border(remade, &place, &on_floor);
    let mut original_border = border(original, &place, &on_floor);
    // terrain-1: a sheet whose original meets the floor at corners only, no
    // edge (the out maps' crater bowls, each a cone from the rim down to one
    // corner on the floor), meets it at those points: each is a floor border
    // of no length, sampled, kept and measured against the relief like any
    // other. Only where the check would otherwise have nothing to measure:
    // no floor edge and no line where the floor crosses the original.
    let remade_crossings = crossings(remade, &place);
    let original_crossings = crossings(original, &place);
    let relief = relief_present(reliefs[1].amplitude());
    if floor_border_required(relief, lift)
        && original_crossings.is_empty()
        && !original_border.iter().any(|e| e.floor)
    {
        edges.extend(floor_points(remade, &place, &on_floor));
        original_border.extend(floor_points(original, &place, &on_floor));
    }
    let first_crossing = edges.len();
    edges.extend(remade_crossings);
    let original_first_crossing = original_border.len();
    original_border.extend(original_crossings);
    // L11: a point of one line where the floor plane crosses a sheet is
    // kept if it lies on the other's surface: across a surface that meets
    // the plane at a shallow grade, the line itself moves far for a tiny
    // height (spa3's slab: its underside crosses the plane at a grade where
    // the f32 rounding of a split corner, a hundredth of a unit, moved the
    // line 1.2 cm).
    let original_near = NearFloor::new(original, &place);
    let remade_near = NearFloor::new(remade, &place);
    // The remake's border is measured against all of the original's; the
    // original's is looked for in the remake's but for its zero-width
    // cracks, which a remake may weld shut.
    let kept_grid = SegmentGrid::new(original_border.iter().map(|e| e.ends).collect(), 2_000.0);
    let crack = crack_edges(&original_border, step, 1.0);
    out.cracks = crack.iter().filter(|c| **c).count();
    let kept: Vec<(Edge, bool)> = original_border
        .into_iter()
        .enumerate()
        .zip(&crack)
        .filter(|(_, c)| !**c)
        .map(|((i, e), _)| (e, i >= original_first_crossing))
        .collect();
    let edge_grid = SegmentGrid::new(edges.iter().map(|e| e.ends).collect(), 2_000.0);
    for (i, e) in edges.iter().enumerate() {
        let points = samples(e.ends, step);
        if e.floor {
            out.floor_border_m += distance(e.ends[0], e.ends[1]);
        }
        let crossing = i >= first_crossing;
        for p in points {
            let mut moved = kept_grid.nearest(p);
            if crossing && moved > 0.0 {
                moved = moved.min(original_near.distance(p));
            }
            out.border_moved = out.border_moved.max(moved);
            if e.floor {
                out.floor_samples += 1;
                for (slot, relief) in reliefs.iter().enumerate() {
                    out.gap[slot] =
                        out.gap[slot].max((p[1] - lift - relief.height(p[0], p[2])).abs());
                }
            }
        }
    }
    for (e, crossing) in &kept {
        for p in samples(e.ends, step) {
            let mut lost = edge_grid.nearest(p);
            if *crossing && lost > 0.0 {
                lost = lost.min(remade_near.distance(p));
            }
            out.border_lost = out.border_lost.max(lost);
        }
    }
    // Under the floor, and outside the original's footprint.
    let footprint: Vec<[[f64; 2]; 3]> = original
        .iter()
        .map(|t| t.map(place).map(|w| [w[0], w[2]]))
        .collect();
    let mut cells: HashMap<(i64, i64), Vec<usize>> = HashMap::new();
    const CELL: f64 = 5_000.0;
    for (i, t) in footprint.iter().enumerate() {
        let lo = [0, 1].map(|k| t.iter().map(|c| c[k]).fold(f64::INFINITY, f64::min));
        let hi = [0, 1].map(|k| t.iter().map(|c| c[k]).fold(f64::NEG_INFINITY, f64::max));
        for cx in cell_of(lo[0], CELL)..=cell_of(hi[0], CELL) {
            for cz in cell_of(lo[1], CELL)..=cell_of(hi[1], CELL) {
                cells.entry((cx, cz)).or_default().push(i);
            }
        }
    }
    out.lowest = f64::INFINITY;
    out.original_lowest = original
        .iter()
        .flatten()
        .map(|c| place(*c)[1])
        .fold(f64::INFINITY, f64::min);
    let mut seen: HashSet<[u32; 3]> = HashSet::new();
    for t in remade {
        for c in t {
            if !seen.insert(c.map(f32::to_bits)) {
                continue;
            }
            let w = place(*c);
            out.lowest = out.lowest.min(w[1]);
            let p = [w[0], w[2]];
            let near = cells
                .get(&(cell_of(p[0], CELL), cell_of(p[1], CELL)))
                .map_or(&[][..], Vec::as_slice);
            let mut best = near
                .iter()
                .map(|&i| outside_triangle(p, footprint[i]))
                .fold(f64::INFINITY, f64::min);
            if best > 0.0 {
                best = best.min(
                    footprint
                        .iter()
                        .map(|t| outside_triangle(p, *t))
                        .fold(f64::INFINITY, f64::min),
                );
            }
            out.outside_footprint = out.outside_footprint.max(best);
        }
    }
    out
}

/// Which outline a remade sheet is judged by (`--outline`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OutlineRule {
    /// The original's: the remake's border is the archive sheet's border,
    /// on the relief ([`measure`]).
    Original,
    /// A new one (terrain made anew): the border lies inside the sheets'
    /// footprints, in the ground or on another sheet's border
    /// ([`measure_outline`]).
    New,
}

/// How far past the scene's sheet footprints a new outline may reach by
/// default, metres.
pub const DEFAULT_OUTSIDE_M: f64 = 0.05;
/// How far under the ground a new outline, or any corner of its sheet, may
/// lie by default, metres.
pub const DEFAULT_BURY_M: f64 = 0.6;

/// [`PlanIndex`]'s cells, archive units.
const PLAN_CELL: f64 = 5_000.0;

/// Plan triangles bucketed on the ground plane: the footprints of every
/// sheet a scene places, together, for how far a point lies outside all of
/// them. A triangle of no area in plan (a face standing on edge) covers
/// nothing and is left out: [`outside_triangle`] has no inside to judge by
/// there.
pub struct PlanIndex {
    triangles: Vec<[[f64; 2]; 3]>,
    cells: HashMap<(i64, i64), Vec<usize>>,
}

impl PlanIndex {
    #[must_use]
    pub fn new(triangles: &[[[f64; 2]; 3]]) -> Self {
        let mut out = Self {
            triangles: Vec::new(),
            cells: HashMap::new(),
        };
        for t in triangles {
            let area = (t[1][0] - t[0][0]) * (t[2][1] - t[0][1])
                - (t[1][1] - t[0][1]) * (t[2][0] - t[0][0]);
            if area == 0.0 {
                continue;
            }
            let i = out.triangles.len();
            out.triangles.push(*t);
            let lo = [0, 1].map(|k| t.iter().map(|c| c[k]).fold(f64::INFINITY, f64::min));
            let hi = [0, 1].map(|k| t.iter().map(|c| c[k]).fold(f64::NEG_INFINITY, f64::max));
            for cx in cell_of(lo[0], PLAN_CELL)..=cell_of(hi[0], PLAN_CELL) {
                for cz in cell_of(lo[1], PLAN_CELL)..=cell_of(hi[1], PLAN_CELL) {
                    out.cells.entry((cx, cz)).or_default().push(i);
                }
            }
        }
        out
    }

    /// How far `p` (`[x, z]`) lies outside every triangle, zero inside or
    /// on one: exact when one lies within a cell of `p`, and otherwise
    /// found by visiting every triangle.
    #[must_use]
    pub fn outside(&self, p: [f64; 2]) -> f64 {
        let (cx, cz) = (cell_of(p[0], PLAN_CELL), cell_of(p[1], PLAN_CELL));
        let mut best = f64::INFINITY;
        // Its own cell first: nearly every point asked about is inside.
        for (dx, dz) in std::iter::once((0, 0)).chain(
            (-1..=1)
                .flat_map(|dx| (-1..=1).map(move |dz| (dx, dz)))
                .filter(|d| *d != (0, 0)),
        ) {
            for &i in self
                .cells
                .get(&(cx + dx, cz + dz))
                .map_or(&[][..], Vec::as_slice)
            {
                best = best.min(outside_triangle(p, self.triangles[i]));
                if best == 0.0 {
                    return 0.0;
                }
            }
        }
        if best <= PLAN_CELL {
            return best;
        }
        self.triangles
            .iter()
            .map(|t| outside_triangle(p, *t))
            .fold(f64::INFINITY, f64::min)
    }
}

/// [`BorderIndex`]'s cells, archive units, and how far it answers exactly.
pub const BORDER_REACH: f64 = 2_000.0;

/// The border segments of every sheet a scene places, each with the sheet
/// it belongs to (an index the caller keeps), bucketed on the ground plane:
/// for whether a point of one sheet's border lies on another's.
pub struct BorderIndex {
    segments: Vec<([P3; 2], usize)>,
    cells: HashMap<(i64, i64), Vec<usize>>,
}

impl BorderIndex {
    /// A segment longer than a cell is held in pieces no longer than one,
    /// so a long edge fills the cells along it, not its whole box.
    #[must_use]
    pub fn new(segments: &[([P3; 2], usize)]) -> Self {
        let mut out = Self {
            segments: Vec::new(),
            cells: HashMap::new(),
        };
        for ([a, b], owner) in segments {
            let pieces = ((distance(*a, *b) / BORDER_REACH).ceil() as usize).max(1);
            let at = |i: usize| {
                let t = i as f64 / pieces as f64;
                [0, 1, 2].map(|k| a[k] + (b[k] - a[k]) * t)
            };
            for i in 0..pieces {
                let (p, q) = (at(i), at(i + 1));
                let index = out.segments.len();
                out.segments.push(([p, q], *owner));
                for cx in
                    cell_of(p[0].min(q[0]), BORDER_REACH)..=cell_of(p[0].max(q[0]), BORDER_REACH)
                {
                    for cz in cell_of(p[2].min(q[2]), BORDER_REACH)
                        ..=cell_of(p[2].max(q[2]), BORDER_REACH)
                    {
                        out.cells.entry((cx, cz)).or_default().push(index);
                    }
                }
            }
        }
        out
    }

    /// The nearest segment of a sheet other than `owner` no further than
    /// [`BORDER_REACH`] from `p`: its distance in space and its sheet.
    #[must_use]
    pub fn nearest_other(&self, p: P3, owner: usize) -> Option<(f64, usize)> {
        let (cx, cz) = (cell_of(p[0], BORDER_REACH), cell_of(p[2], BORDER_REACH));
        let mut best: Option<(f64, usize)> = None;
        for dx in -1..=1 {
            for dz in -1..=1 {
                for &i in self
                    .cells
                    .get(&(cx + dx, cz + dz))
                    .map_or(&[][..], Vec::as_slice)
                {
                    let (ends, other) = self.segments[i];
                    if other == owner {
                        continue;
                    }
                    let d = to_segment(p, ends);
                    if best.is_none_or(|(b, _)| d < b) {
                        best = Some((d, other));
                    }
                }
            }
        }
        best.filter(|(d, _)| *d <= BORDER_REACH)
    }

    /// As [`Self::nearest_other`] with no limit, by visiting every segment.
    #[must_use]
    pub fn nearest_other_anywhere(&self, p: P3, owner: usize) -> Option<(f64, usize)> {
        self.segments
            .iter()
            .filter(|(_, other)| *other != owner)
            .map(|(ends, other)| (to_segment(p, *ends), *other))
            .min_by(|a, b| a.0.total_cmp(&b.0))
    }
}

/// L9b's lift: how far a placement holds the original's lowest corner over
/// the floor, when all of it lies over the floor band; zero otherwise.
#[must_use]
pub fn lift_of(original: &[[[f32; 3]; 3]], placement: &Placement) -> f64 {
    let low = original
        .iter()
        .flatten()
        .map(|c| placement.place(*c)[1])
        .fold(f64::INFINITY, f64::min);
    if low > FLOOR_BAND { low } else { 0.0 }
}

/// A placed sheet's border in the world ([`border`]): its open edges, and
/// its floor edges at the placement's `lift`.
#[must_use]
pub fn placed_border(triangles: &[[[f32; 3]; 3]], placement: &Placement, lift: f64) -> Vec<Edge> {
    border(triangles, &|p| placement.place(p), &|p: P3| {
        (p[1] - lift).abs() <= FLOOR_BAND
    })
}

/// The border of a placed sheet made anew (`--outline new`): its open edges
/// alone, each used by one triangle. No level is the floor's here: a mesh
/// made anew stands in the ground, and with its corners on whole
/// centimetres an edge inside its foot can lie exactly at the level the
/// scene lifts the original to, which [`placed_border`] takes for a floor
/// edge.
#[must_use]
pub fn open_border(triangles: &[[[f32; 3]; 3]], placement: &Placement) -> Vec<Edge> {
    border(triangles, &|p| placement.place(p), &|_| false)
}

/// Whether a border point lies in the ground: `bury` is the ground's height
/// over it at each strength (the relief's there less its own), never under
/// `-tolerance` (the edge would stand over the ground, a gap under it) and
/// never over `limit` (buried deeper than a foot may be).
#[must_use]
pub fn seated(bury: [f64; 2], tolerance: f64, limit: f64) -> bool {
    bury.iter().all(|b| *b >= -tolerance && *b <= limit)
}

/// How far a border point is from lying in the ground: the most, over the
/// two strengths, that `bury` lies outside `0..=limit`; zero when seated
/// with no tolerance.
#[must_use]
pub fn seat_miss(bury: [f64; 2], limit: f64) -> f64 {
    bury.iter()
        .map(|b| (-*b).max(*b - limit))
        .fold(0.0f64, f64::max)
}

/// What a new outline is measured against in one scene: the relief at
/// strength 1 and at the cap, then the control's (no sheet or road masks)
/// and the bare control's (no masks at all), both at the cap; every sheet's
/// footprint; every sheet's border.
pub struct OutlineScene<'a> {
    pub reliefs: [&'a Relief; 4],
    pub sheets: &'a PlanIndex,
    pub borders: &'a BorderIndex,
    /// The package's [`Package::beyond`] (model space): where its back may
    /// dive under the ground.
    pub beyond: &'a [Vec<[f64; 2]>],
}

/// A new outline's limits, archive units.
#[derive(Debug, Clone, Copy)]
pub struct OutlineLimits {
    pub step: f64,
    pub tolerance: f64,
    pub outside: f64,
    pub bury: f64,
    /// How near another sheet's border a border sample must lie to be
    /// joined: the tolerance, but under `--buz1-mended`
    /// ([`crate::buz1_mended::JOIN`]).
    pub join: f64,
}

/// A border sample that is neither seated nor joined.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Stray {
    /// Where, in the world.
    pub at: P3,
    /// The ground over it at strength 1 and at the cap (negative: it stands
    /// over the ground).
    pub bury: [f64; 2],
    /// The nearest border of another sheet and that sheet, if any is placed.
    pub nearest: Option<(f64, usize)>,
    /// How far it is from passing either rule: the lesser of
    /// [`seat_miss`] and the distance to another sheet's border (one
    /// further than [`BORDER_REACH`] does not count).
    pub short: f64,
}

/// One package with a new outline at one placement, measured
/// (`--outline new`). Archive units.
#[derive(Debug, Clone, Default)]
pub struct Outline {
    /// The border's length and its samples.
    pub border: f64,
    pub samples: usize,
    /// The border's length by what its samples are: on another sheet's
    /// border (whatever their height), else in the ground, else neither. An
    /// edge's length is shared among its samples.
    pub joined: f64,
    pub seated: f64,
    pub failing: f64,
    pub failing_samples: usize,
    /// The joined length by the sheet joined (the caller's index).
    pub joined_with: BTreeMap<usize, f64>,
    /// The furthest a joined sample lies from the border it joins.
    pub join_worst: f64,
    /// The seated samples (in the ground, [`seated`], and on no other
    /// sheet's border), and the least and the most ground over one of them
    /// at either strength.
    pub grounded: usize,
    pub bury: [f64; 2],
    /// The sample furthest from passing either rule.
    pub worst: Option<Stray>,
    /// How far the ground under the seated samples moves when the
    /// masks leave the sheets and the roads out, and when there is no mask
    /// at all (the controls): the most, at the cap.
    pub control: [f64; 2],
    /// The furthest outside every sheet's footprint: of the border's
    /// samples, and of the corners standing over the ground by more than
    /// the tolerance; and where.
    pub outside: f64,
    pub outside_at: Option<P3>,
    /// The deepest corner under the ground at either strength (zero when
    /// none is under it), and where.
    pub sunk: f64,
    pub sunk_at: Option<P3>,
    /// The original's own deepest corner under the ground at either
    /// strength (zero when none is under it): a pit the original digs
    /// (lut1scn1's big rings, 4.04 m under their floor) may be made anew as
    /// deep, no deeper.
    pub original_sunk: f64,
    /// The highest corner, the remake's and the original's.
    pub highest: f64,
    pub original_highest: f64,
    /// L9b's lift ([`lift_of`]): reported, the ground is not raised by it.
    pub lift: f64,
    /// The border's length and samples that dive under the ground in the
    /// package's `beyond` region, and the deepest corner there (the rules
    /// of the footprints and of sinking are not applied in that region).
    pub dived: f64,
    pub dived_samples: usize,
    pub dived_deepest: f64,
}

impl Outline {
    /// What fails, empty when the placement meets: no border where one is
    /// required, a point outside the sheets' footprints past
    /// `limits.outside`, a border sample neither seated nor joined, a
    /// corner more than `limits.bury` under the ground.
    #[must_use]
    pub fn faults(&self, limits: &OutlineLimits, border_required: bool) -> Vec<&'static str> {
        let mut out = Vec::new();
        if self.samples == 0 && border_required {
            out.push("no border");
        }
        if self.outside > limits.outside {
            out.push("outside the footprints");
        }
        if self.failing_samples > 0 {
            out.push("border neither seated nor joined");
        }
        if self.sunk > limits.bury.max(self.original_sunk + limits.tolerance) {
            out.push("sunk");
        }
        out
    }
}

/// Measure one remake with a new outline at one placement
/// (`--outline new`): terrain made anew, whose border is not the
/// original's. `owner` is the placement's own sheet in `scene.borders`.
/// Everything in archive units.
///
/// The ground is the relief itself, at strength 1 and at the cap. It is not
/// raised by the placement's lift: a new foot is cut for the lowest floor
/// any scene gives the block, so it lies in the ground where the original's
/// floated over it.
pub fn measure_outline(
    remade: &[[[f32; 3]; 3]],
    original: &[[[f32; 3]; 3]],
    placement: &Placement,
    owner: usize,
    scene: &OutlineScene,
    limits: &OutlineLimits,
) -> Outline {
    let ground = |p: P3| [0, 1].map(|k| scene.reliefs[k].height(p[0], p[2]));
    let mut out = Outline {
        lift: lift_of(original, placement),
        bury: [f64::INFINITY, f64::NEG_INFINITY],
        highest: f64::NEG_INFINITY,
        original_highest: original
            .iter()
            .flatten()
            .map(|c| placement.place(*c)[1])
            .fold(f64::NEG_INFINITY, f64::max),
        original_sunk: original
            .iter()
            .flatten()
            .map(|c| {
                let w = placement.place(*c);
                let heights = ground(w);
                heights[0].max(heights[1]) - w[1]
            })
            .fold(0.0, f64::max),
        ..Outline::default()
    };
    // The package's `beyond` region in the world's plan.
    let beyond: Vec<Vec<[f64; 2]>> = scene
        .beyond
        .iter()
        .map(|poly| {
            poly.iter()
                .map(|q| {
                    #[allow(clippy::cast_possible_truncation)]
                    let w = placement.place([q[0] as f32, 0.0, q[1] as f32]);
                    [w[0], w[2]]
                })
                .collect()
        })
        .collect();
    let in_beyond = |p: P3| !beyond.is_empty() && inside_any(&beyond, [p[0], p[2]]);
    let far = |out: &mut Outline, p: P3| {
        if in_beyond(p) {
            return;
        }
        let d = scene.sheets.outside([p[0], p[2]]);
        if d > out.outside {
            out.outside = d;
            out.outside_at = Some(p);
        }
    };
    for e in open_border(remade, placement) {
        let length = distance(e.ends[0], e.ends[1]);
        let points = samples(e.ends, limits.step);
        let share = length / points.len() as f64;
        out.border += length;
        for p in points {
            out.samples += 1;
            far(&mut out, p);
            let heights = ground(p);
            let bury = heights.map(|h| h - p[1]);
            let nearest = scene.borders.nearest_other(p, owner);
            match nearest {
                Some((d, other)) if d <= limits.join => {
                    out.joined += share;
                    *out.joined_with.entry(other).or_default() += share;
                    out.join_worst = out.join_worst.max(d);
                }
                // In the ground and on no other border: a seam leaving the
                // foot passes through the same heights, joined, and says
                // nothing of how the foot sits.
                _ if seated(bury, limits.tolerance, limits.bury) => {
                    out.seated += share;
                    out.grounded += 1;
                    out.bury[0] = out.bury[0].min(bury[0].min(bury[1]));
                    out.bury[1] = out.bury[1].max(bury[0].max(bury[1]));
                    for k in 0..2 {
                        let moved = (scene.reliefs[2 + k].height(p[0], p[2]) - heights[1]).abs();
                        out.control[k] = out.control[k].max(moved);
                    }
                }
                // Behind the face, in the package's `beyond`: under the
                // ground at both strengths, however deep.
                _ if in_beyond(p) && bury.iter().all(|b| *b >= -limits.tolerance) => {
                    out.dived += share;
                    out.dived_samples += 1;
                }
                _ => {
                    out.failing += share;
                    out.failing_samples += 1;
                    let short =
                        seat_miss(bury, limits.bury).min(nearest.map_or(f64::INFINITY, |n| n.0));
                    if out.worst.is_none_or(|w| short > w.short) {
                        out.worst = Some(Stray {
                            at: p,
                            bury,
                            nearest,
                            short,
                        });
                    }
                }
            }
        }
    }
    if let Some(worst) = out.worst.as_mut()
        && worst.nearest.is_none()
    {
        worst.nearest = scene.borders.nearest_other_anywhere(worst.at, owner);
    }
    let mut seen: HashSet<[u32; 3]> = HashSet::new();
    for c in remade.iter().flatten() {
        if !seen.insert(c.map(f32::to_bits)) {
            continue;
        }
        let w = placement.place(*c);
        out.highest = out.highest.max(w[1]);
        let heights = ground(w);
        let depth = heights[0].max(heights[1]) - w[1];
        if in_beyond(w) {
            out.dived_deepest = out.dived_deepest.max(depth);
        } else if depth > out.sunk {
            out.sunk = depth;
            out.sunk_at = Some(w);
        }
        if w[1] > heights[0].min(heights[1]) + limits.tolerance {
            far(&mut out, w);
        }
    }
    out
}

/// The share of the original's footprint a remake covers, both in the
/// sheet's own model space: of the points of a grid over the original's
/// plan box (256 along its longer side) that lie over the original, how
/// many lie over the remake. `None` when no point lies over the original.
#[must_use]
pub fn footprint_share(original: &[[[f32; 3]; 3]], remade: &[[[f32; 3]; 3]]) -> Option<f64> {
    let own = Placement {
        resource: String::new(),
        index: 0,
        kind: SHEET_KIND,
        world: Matrix4::IDENTITY,
        scale: [1.0; 3],
    };
    let corners = || original.iter().flatten();
    let lo = [0, 2].map(|k| {
        corners()
            .map(|c| f64::from(c[k]))
            .fold(f64::INFINITY, f64::min)
    });
    let hi = [0, 2].map(|k| {
        corners()
            .map(|c| f64::from(c[k]))
            .fold(f64::NEG_INFINITY, f64::max)
    });
    let step = (hi[0] - lo[0]).max(hi[1] - lo[1]) / 256.0;
    if step.is_nan() || step <= 0.0 {
        return None;
    }
    let before = TopIndex::new(original, &own);
    let after = TopIndex::new(remade, &own);
    let (mut over, mut covered) = (0usize, 0usize);
    let mut x = lo[0] + step / 2.0;
    while x < hi[0] {
        let mut z = lo[1] + step / 2.0;
        while z < hi[1] {
            if before.top(x, z).is_some() {
                over += 1;
                covered += usize::from(after.top(x, z).is_some());
            }
            z += step;
        }
        x += step;
    }
    (over > 0).then(|| covered as f64 / over as f64)
}

fn metres(units: f64) -> f64 {
    units * f64::from(UNIT_SCALE)
}

/// The top of a placed triangle soup straight above or below world `x`, `z`:
/// its height and the slope of the triangle there, degrees; `None` off it.
#[must_use]
pub fn top_at(
    triangles: &[[[f32; 3]; 3]],
    placement: &Placement,
    x: f64,
    z: f64,
) -> Option<(f64, f64)> {
    let mut best: Option<(f64, f64)> = None;
    for t in triangles {
        let w = t.map(|c| placement.place(c));
        if let Some((y, slope)) = top_on(&w, x, z)
            && best.is_none_or(|(top, _)| y > top)
        {
            best = Some((y, slope));
        }
    }
    best
}

/// One placed triangle's height and slope straight above or below world
/// `x`, `z`, or `None` off it (or standing on edge).
/// How far outside a triangle's plan a point may lie and still be on it,
/// archive units (L9b): a point on an open edge is on the triangle whatever
/// the rounding, so a remake that split the edge at its midpoint, the same
/// line, answers as its original does (mou1scn1's dish meets the crater's
/// rim along such an edge).
///
/// **L10: half a millimetre, the rounding of a stored corner.** A package's
/// corners are `f32`, so a border edge split at its midpoint puts the new
/// corner up to about 0.02 units off the original's line where a sheet
/// lies 300,000 units out; lut4's valley floor (`TL1LUTRC`, a sheet left
/// the original's, standing on the remade sheets along their floor border)
/// has 366 and 387 footprint samples on that line, which read as having no
/// remade ground at 1e-4 (L8's packages: 230). 0.05 units stays far under
/// any gap the check is for (the border's own tolerance is 1 cm).
pub const ON_EDGE: f64 = 0.05;

fn top_on(w: &[P3; 3], x: f64, z: f64) -> Option<(f64, f64)> {
    let lo = [0, 2].map(|k| w.iter().map(|c| c[k]).fold(f64::INFINITY, f64::min));
    let hi = [0, 2].map(|k| w.iter().map(|c| c[k]).fold(f64::NEG_INFINITY, f64::max));
    // The box test takes the same tolerance as the edge test (L10): a point
    // on a split edge's line can lie just outside the half's box.
    if x < lo[0] - ON_EDGE || x > hi[0] + ON_EDGE || z < lo[1] - ON_EDGE || z > hi[1] + ON_EDGE {
        return None;
    }
    let plan = w.map(|c| [c[0], c[2]]);
    if outside_triangle([x, z], plan) > ON_EDGE {
        return None;
    }
    let e1 = [0, 1, 2].map(|k| w[1][k] - w[0][k]);
    let e2 = [0, 1, 2].map(|k| w[2][k] - w[0][k]);
    let n = [
        e1[1] * e2[2] - e1[2] * e2[1],
        e1[2] * e2[0] - e1[0] * e2[2],
        e1[0] * e2[1] - e1[1] * e2[0],
    ];
    if n[1].abs() < 1e-9 {
        return None;
    }
    // The plane through w[0] with normal n, at (x, z).
    let y = w[0][1] - (n[0] * (x - w[0][0]) + n[2] * (z - w[0][2])) / n[1];
    let length = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
    let slope = (n[1].abs() / length).clamp(0.0, 1.0).acos().to_degrees();
    Some((y, slope))
}

/// A placed triangle soup bucketed on the ground plane, for many [`top_at`]
/// queries over a large sheet: the same answer, each triangle's plane the
/// same arithmetic.
pub struct TopIndex {
    placed: Vec<[P3; 3]>,
    cells: HashMap<(i64, i64), Vec<usize>>,
}

/// The bucket of a [`TopIndex`], archive units.
const TOP_CELL: f64 = 2_000.0;

impl TopIndex {
    #[must_use]
    pub fn new(triangles: &[[[f32; 3]; 3]], placement: &Placement) -> Self {
        Self::from_placed(
            triangles
                .iter()
                .map(|t| t.map(|c| placement.place(c)))
                .collect(),
        )
    }

    /// The same over triangles already in the world: several placed soups
    /// together.
    #[must_use]
    pub fn from_placed(placed: Vec<[P3; 3]>) -> Self {
        let mut cells: HashMap<(i64, i64), Vec<usize>> = HashMap::new();
        for (i, w) in placed.iter().enumerate() {
            let lo = [0, 2].map(|k| w.iter().map(|c| c[k]).fold(f64::INFINITY, f64::min));
            let hi = [0, 2].map(|k| w.iter().map(|c| c[k]).fold(f64::NEG_INFINITY, f64::max));
            for cx in cell_of(lo[0], TOP_CELL)..=cell_of(hi[0], TOP_CELL) {
                for cz in cell_of(lo[1], TOP_CELL)..=cell_of(hi[1], TOP_CELL) {
                    cells.entry((cx, cz)).or_default().push(i);
                }
            }
        }
        Self { placed, cells }
    }

    /// As [`top_at`].
    #[must_use]
    pub fn top(&self, x: f64, z: f64) -> Option<(f64, f64)> {
        let mut best: Option<(f64, f64)> = None;
        let near = self
            .cells
            .get(&(cell_of(x, TOP_CELL), cell_of(z, TOP_CELL)))
            .map_or(&[][..], Vec::as_slice);
        for &i in near {
            if let Some((y, slope)) = top_on(&self.placed[i], x, z)
                && best.is_none_or(|(top, _)| y > top)
            {
                best = Some((y, slope));
            }
        }
        best
    }

    /// **What lies over a point for something standing at `level`**: every
    /// face over `(x, z)` (walls, which have no plan, pass over nothing),
    /// two at one height counted once (a point on a shared edge). None
    /// above `level`: [`Over::Open`]. An odd number: the thing is inside
    /// the solid, and the highest face is the ground over it
    /// ([`Over::Ground`], [`Self::top`]'s answer). An even number: the
    /// lowest is a roof, a face with open space under it and rock over it
    /// ([`Over::Roof`], its height), and the thing stands in that space.
    /// By the count and not by which way a face looks, so it asks nothing
    /// of a package's winding.
    #[must_use]
    pub fn over(&self, x: f64, z: f64, level: f64) -> Over {
        let near = self
            .cells
            .get(&(cell_of(x, TOP_CELL), cell_of(z, TOP_CELL)))
            .map_or(&[][..], Vec::as_slice);
        let mut above: Vec<f64> = near
            .iter()
            .filter_map(|&i| top_on(&self.placed[i], x, z))
            .map(|(y, _)| y)
            .filter(|&y| y > level + OVER_LEVEL)
            .collect();
        above.sort_by(f64::total_cmp);
        above.dedup_by(|a, b| (*a - *b).abs() <= SAME_FACE);
        match (above.first(), above.last()) {
            (Some(&lowest), Some(&highest)) => {
                if above.len() % 2 == 0 {
                    Over::Roof(lowest)
                } else {
                    Over::Ground(highest)
                }
            }
            _ => Over::Open,
        }
    }

    /// The highest face over `(x, z)` no higher than `level` (and
    /// [`OVER_LEVEL`]): the ground under a roof, where a sheet has any.
    #[must_use]
    pub fn top_under(&self, x: f64, z: f64, level: f64) -> Option<f64> {
        let near = self
            .cells
            .get(&(cell_of(x, TOP_CELL), cell_of(z, TOP_CELL)))
            .map_or(&[][..], Vec::as_slice);
        near.iter()
            .filter_map(|&i| top_on(&self.placed[i], x, z))
            .map(|(y, _)| y)
            .filter(|&y| y <= level + OVER_LEVEL)
            .fold(None, |best: Option<f64>, y| {
                Some(best.map_or(y, |b| b.max(y)))
            })
    }
}

/// What [`TopIndex::over`] finds over a point, heights in archive units.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Over {
    /// Nothing over it.
    Open,
    /// A roof at this height, open space under it.
    Roof(f64),
    /// Solid over it; the surface at this height.
    Ground(f64),
}

/// How far over a level a face must pass to be over it, archive units
/// (5 cm): a sheet's outline lies in the floor a structure stands on.
pub const OVER_LEVEL: f64 = 5.0;

/// Two faces this near in height over one point are one surface met at a
/// shared edge, archive units.
pub const SAME_FACE: f64 = 0.5;

/// The node kinds whose placements stand on the ground as structures (L9a):
/// the boxed structures (0, 1) and the face sets (2, 7). Decorations (4)
/// collide on nothing; sheets (5) are the ground.
pub const STANDING_KINDS: [i16; 4] = [0, 1, 2, 7];

/// The spacing of a structure's footprint samples, archive units (2 m).
pub const FOOTING_STEP: f64 = 200.0;

/// One structure placement's footprint (L9a): the plan's convex hull of its
/// drawn, placed corners, sampled every [`FOOTING_STEP`] over its outline
/// and inside it, in the world.
#[derive(Debug, Clone)]
pub struct Footing {
    pub resource: String,
    pub index: usize,
    pub kind: i16,
    pub poly: String,
    /// Its lowest drawn corner in the world, archive units.
    pub lowest: f64,
    pub samples: Vec<[f64; 2]>,
}

/// The convex hull of plan points, counter-clockwise, no repeated corner
/// (Andrew's monotone chain).
#[must_use]
pub fn hull(points: &[[f64; 2]]) -> Vec<[f64; 2]> {
    let mut p: Vec<[f64; 2]> = points.to_vec();
    p.sort_by(|a, b| a[0].total_cmp(&b[0]).then(a[1].total_cmp(&b[1])));
    p.dedup();
    if p.len() < 3 {
        return p;
    }
    let cross = |o: [f64; 2], a: [f64; 2], b: [f64; 2]| {
        (a[0] - o[0]) * (b[1] - o[1]) - (a[1] - o[1]) * (b[0] - o[0])
    };
    let mut lower: Vec<[f64; 2]> = Vec::new();
    for &q in &p {
        while lower.len() >= 2 && cross(lower[lower.len() - 2], lower[lower.len() - 1], q) <= 0.0 {
            lower.pop();
        }
        lower.push(q);
    }
    let mut upper: Vec<[f64; 2]> = Vec::new();
    for &q in p.iter().rev() {
        while upper.len() >= 2 && cross(upper[upper.len() - 2], upper[upper.len() - 1], q) <= 0.0 {
            upper.pop();
        }
        upper.push(q);
    }
    lower.pop();
    upper.pop();
    lower.extend(upper);
    lower
}

/// Samples of a convex polygon every `step` or closer: its corners, its
/// outline, and a grid inside it.
#[must_use]
pub fn polygon_samples(polygon: &[[f64; 2]], step: f64) -> Vec<[f64; 2]> {
    let mut out: Vec<[f64; 2]> = Vec::new();
    let n = polygon.len();
    for i in 0..n {
        let a = polygon[i];
        let b = polygon[(i + 1) % n];
        for p in samples([[a[0], 0.0, a[1]], [b[0], 0.0, b[1]]], step) {
            out.push([p[0], p[2]]);
        }
    }
    if n < 3 {
        return out;
    }
    let lo = [0, 1].map(|k| polygon.iter().map(|c| c[k]).fold(f64::INFINITY, f64::min));
    let hi = [0, 1].map(|k| {
        polygon
            .iter()
            .map(|c| c[k])
            .fold(f64::NEG_INFINITY, f64::max)
    });
    let inside = |q: [f64; 2]| {
        (0..n).all(|i| {
            let a = polygon[i];
            let b = polygon[(i + 1) % n];
            (b[0] - a[0]) * (q[1] - a[1]) - (b[1] - a[1]) * (q[0] - a[0]) >= 0.0
        })
    };
    let mut x = (lo[0] / step).ceil() * step;
    while x <= hi[0] {
        let mut z = (lo[1] / step).ceil() * step;
        while z <= hi[1] {
            if inside([x, z]) {
                out.push([x, z]);
            }
            z += step;
        }
        x += step;
    }
    out
}

/// The node kind of a terrain sheet.
pub const SHEET_KIND: i16 = 5;

/// Whether a placement stands on a remade sheet as a structure: a boxed
/// structure or face set ([`STANDING_KINDS`]), or (L9b) a sheet whose
/// geometry is in `sheets_left`, the sheets the packages leave the
/// original's.
#[must_use]
pub fn stands_as_structure(kind: i16, geometry_id: i16, sheets_left: &HashSet<i16>) -> bool {
    STANDING_KINDS.contains(&kind) || (kind == SHEET_KIND && sheets_left.contains(&geometry_id))
}

/// A sheet's footprint (L9b): every one of its triangles in plan, sampled
/// as [`polygon_samples`] samples a structure's hull, each point once. A
/// sheet is no box: lut4's valley floor winds between the sheets it meets,
/// and its hull would cover them.
#[must_use]
pub fn sheet_samples(plan: &[[f64; 2]]) -> Vec<[f64; 2]> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for t in plan.chunks_exact(3) {
        let corners = hull(t);
        if corners.len() < 3 {
            continue;
        }
        for p in polygon_samples(&corners, FOOTING_STEP) {
            if seen.insert(p.map(f64::to_bits)) {
                out.push(p);
            }
        }
    }
    out
}

/// Every placement in the closure that stands as a structure
/// ([`stands_as_structure`]) and draws a triangle, with its footprint.
fn footings_of(
    closure: &[(String, Vec<u8>)],
    geometry: &mut GeometryCache,
    sheets_left: &HashSet<i16>,
    mended: bool,
) -> Vec<Footing> {
    let mut out = Vec::new();
    for resolved in scene::resolve_closure(closure) {
        let Some(resolution) = resolved.resolution.as_ref() else {
            continue;
        };
        let lowered =
            crate::buz1_mended::lowered(mended, resolution, &resolved.name, &geometry.names);
        let resolution = lowered.as_ref().unwrap_or(resolution);
        let worlds = scene::world_matrices(resolution, SCENE_BASIS);
        for placement in &resolution.placements {
            if !stands_as_structure(
                placement.node_kind,
                placement.record.geometry_id,
                sheets_left,
            ) {
                continue;
            }
            let Some(world) = worlds.get(placement.index).copied().flatten() else {
                continue;
            };
            let id = placement.record.geometry_id;
            let poly = geometry.names.get(&id).cloned().unwrap_or_default();
            let Some(decoded) = geometry.get(id) else {
                continue;
            };
            let triangles = world_export::drawn_triangles(&decoded.mesh);
            if triangles.is_empty() {
                continue;
            }
            let at = Placement {
                resource: resolved.name.clone(),
                index: placement.index,
                kind: placement.node_kind,
                world,
                scale: placement.record.build_scale.map(f64::from),
            };
            let corners: Vec<P3> = triangles.iter().flatten().map(|c| at.place(*c)).collect();
            let lowest = corners.iter().map(|c| c[1]).fold(f64::INFINITY, f64::min);
            let plan: Vec<[f64; 2]> = corners.iter().map(|c| [c[0], c[2]]).collect();
            let samples = if placement.node_kind == SHEET_KIND {
                sheet_samples(&plan)
            } else {
                polygon_samples(&hull(&plan), FOOTING_STEP)
            };
            out.push(Footing {
                resource: resolved.name.clone(),
                index: placement.index,
                kind: placement.node_kind,
                poly,
                lowest,
                samples,
            });
        }
    }
    out
}

/// One structure's ground against one package at one placement (L9a): the
/// original's and the remake's top under every footprint sample over the
/// sheet, `None` when no sample is.
fn footing_row(
    footing: &Footing,
    original: &TopIndex,
    remade: &TopIndex,
    placement: &Placement,
) -> Option<Value> {
    let mut over = 0usize;
    let mut low = f64::INFINITY;
    let mut high = f64::NEG_INFINITY;
    let mut change = 0.0f64;
    let mut change_at = [f64::NAN; 4];
    let mut missing = 0usize;
    for p in &footing.samples {
        let Some((before, _)) = original.top(p[0], p[1]) else {
            continue;
        };
        over += 1;
        low = low.min(before);
        high = high.max(before);
        match remade.top(p[0], p[1]) {
            Some((after, _)) => {
                if (after - before).abs() > change {
                    change = (after - before).abs();
                    change_at = [p[0], p[1], before, after];
                }
            }
            None => missing += 1,
        }
    }
    if over == 0 {
        return None;
    }
    let model: Vec<P3> = footing
        .samples
        .iter()
        .filter_map(|p| placement.unplace([p[0], 0.0, p[1]]))
        .collect();
    Some(json!({
        "resource": footing.resource,
        "placement": footing.index,
        "kind": footing.kind,
        "poly": footing.poly,
        "sheet_placement": format!("{}#{}", placement.resource, placement.index),
        "lowest_m": metres(footing.lowest),
        "samples": footing.samples.len(),
        "samples_over": over,
        "ground_original_min_m": metres(low),
        "ground_original_max_m": metres(high),
        "ground_change_m": metres(change),
        // L9b: where the ground moved most, the world's x and z and the
        // original's and the remake's top there (metres).
        "ground_change_at_m": change_at.map(metres),
        "samples_without_remade_ground": missing,
        "model": model,
    }))
}

/// One marker or spawn against one package at one placement.
fn marker_row(
    package: &Package,
    original: &[[[f32; 3]; 3]],
    placement: &Placement,
    kind: &str,
    point: [f64; 2],
) -> Option<Value> {
    let model = placement.unplace([point[0], 0.0, point[1]])?;
    let before = top_at(original, placement, point[0], point[1]);
    let after = before.and(top_at(&package.triangles, placement, point[0], point[1]));
    Some(json!({
        "kind": kind,
        "resource": placement.resource,
        "placement": placement.index,
        "world": point,
        "model": model,
        "over": before.is_some(),
        "original_m": before.map(|(y, _)| metres(y)),
        "remade_m": after.map(|(y, _)| metres(y)),
        "drop_m": before.zip(after).map(|((a, _), (b, _))| metres(a - b)),
        "original_slope": before.map(|(_, s)| s),
        "remade_slope": after.map(|(_, s)| s),
    }))
}

fn models(root: &Path) -> Result<Vec<PathBuf>, String> {
    if root.is_file() {
        return Ok(vec![root.to_owned()]);
    }
    let mut out = Vec::new();
    let mut stack = vec![root.to_owned()];
    while let Some(dir) = stack.pop() {
        for entry in std::fs::read_dir(&dir).map_err(|e| format!("{}: {e}", dir.display()))? {
            let path = entry.map_err(|e| e.to_string())?.path();
            if path.is_dir() {
                stack.push(path);
            } else if path.file_name().is_some_and(|n| n == "model.glb") {
                out.push(path);
            }
        }
    }
    out.sort();
    Ok(out)
}

/// How far the ground under a structure may rise over the original's by
/// default under `--outline new`, metres.
pub const DEFAULT_STRUCTURE_RISE_M: f64 = 0.01;

/// The ground under one structure over one sheet, before and after
/// (`--outline new`). Archive units; each `_at` is the world's `x` and `z`
/// and the ground there before and after.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rise {
    /// Footprint samples over the sheet's original; of those, how many lie
    /// over a remade sheet and how many on the floor (no remade sheet).
    pub over: usize,
    pub over_remade: usize,
    pub on_floor: usize,
    /// Of those, how many lie under a roof of the remade sheets
    /// ([`TopIndex::over`]), and the lowest roof over one (infinite when
    /// none). They are in neither of the two counts above.
    pub under_roof: usize,
    pub roof_least: f64,
    /// The most the ground rises, and the most it drops; zero when none.
    pub rise: f64,
    pub rise_at: [f64; 4],
    pub drop: f64,
    pub drop_at: [f64; 4],
}

/// The ground under a structure's footprint `samples` where they lie over
/// `sheet` (one placed original), for terrain made anew: a structure stands
/// on the floor and the sheet pokes through or round it, and a sheet made
/// anew may be cleared from under it, so what must hold is that the ground
/// is nowhere higher than it was, not that it is the same.
///
/// The ground at a sample is the higher of the relief there and the top of
/// the sheets over it: `before`, the packaged sheets' originals as the
/// scene places them, and `after`, their remakes. All of them, not this
/// sheet's alone: a group of abutting sheets cut from one mesh hands part
/// of one member's footprint to its neighbour's remake. Where no remade
/// sheet lies the ground is the relief, the flat floor inside the
/// footprints; an original lying under the floor there was under it before
/// as well. Measured at strength 1 and at the cap, the worse of the two.
/// `None` when no sample lies over `sheet`.
///
/// **Under a roof the ground is the floor.** `level` is the structure's
/// own lowest corner. Where the remade sheets pass over a sample as a roof
/// ([`TopIndex::over`]: a bore), the structure stands in the space under
/// it: the ground there is the highest remade face no higher than `level`,
/// or the relief, and the sample is counted in [`Rise::under_roof`]. A
/// sheet with one height over each point never has a roof, and is judged
/// as it always was.
///
/// **A filled opening.** `filled` is the package's `filled` region
/// (polygons in the world's plan, archive units; empty for nearly every
/// package): where the original's surface was open under the structure and
/// the remake fills it (mou1scn1's T_1DSHLD: a shaft 124 by 102 m under the
/// HPG station, nothing under it but the shell's base 465 m down, made a
/// pit with its floor at the station's lowest corner), the ground the
/// structure had there is taken as no lower than its own lowest corner
/// `level`: ground made up to that corner buries nothing. Outside the
/// region, and with none, the rule is as it was.
#[must_use]
pub fn structure_rise(
    samples: &[[f64; 2]],
    level: f64,
    sheet: &TopIndex,
    before: &TopIndex,
    after: &TopIndex,
    reliefs: [&Relief; 2],
    filled: &[Vec<[f64; 2]>],
) -> Option<Rise> {
    let mut out = Rise {
        over: 0,
        over_remade: 0,
        on_floor: 0,
        under_roof: 0,
        roof_least: f64::INFINITY,
        rise: 0.0,
        rise_at: [f64::NAN; 4],
        drop: 0.0,
        drop_at: [f64::NAN; 4],
    };
    for p in samples {
        let Some((own, _)) = sheet.top(p[0], p[1]) else {
            continue;
        };
        out.over += 1;
        let mut was = before.top(p[0], p[1]).map_or(own, |(y, _)| y.max(own));
        if !filled.is_empty() && inside_any(filled, *p) {
            was = was.max(level);
        }
        let is = match after.over(p[0], p[1], level) {
            Over::Roof(roof) => {
                out.under_roof += 1;
                out.roof_least = out.roof_least.min(roof - level);
                after.top_under(p[0], p[1], level)
            }
            Over::Open | Over::Ground(_) => {
                let is = after.top(p[0], p[1]).map(|(y, _)| y);
                if is.is_some() {
                    out.over_remade += 1;
                } else {
                    out.on_floor += 1;
                }
                is
            }
        };
        for relief in reliefs {
            let floor = relief.height(p[0], p[1]);
            let (a, b) = (was.max(floor), is.map_or(floor, |y| y.max(floor)));
            if b - a > out.rise {
                out.rise = b - a;
                out.rise_at = [p[0], p[1], a, b];
            }
            if a - b > out.drop {
                out.drop = a - b;
                out.drop_at = [p[0], p[1], a, b];
            }
        }
    }
    (out.over > 0).then_some(out)
}

/// Whether a structure is buried deeper than it was: the ground under it
/// risen past the allowance (`--structure-rise`).
#[must_use]
pub fn buried_deeper(rise: f64, allowance: f64) -> bool {
    rise > allowance
}

/// The sheets a scene places, for `--outline new`.
struct Sheets {
    neighbours: Vec<Neighbour>,
    borders: BorderIndex,
    /// With `--markers`: the tops of the packaged sheets as the scene
    /// places them, all together, their originals and their remakes
    /// ([`structure_rise`]).
    tops: Option<[TopIndex; 2]>,
}

/// A sheet placed in the scene, as a new outline's neighbour.
struct Neighbour {
    poly: String,
    resource: String,
    index: usize,
}

impl Neighbour {
    fn name(&self) -> String {
        format!("{} {}#{}", self.poly, self.resource, self.index)
    }
}

/// Every sheet the scene places, for `--outline new`: every kind-5
/// placement, and every placement of a packaged `POLY` whatever its kind,
/// each with its border in the world. A packaged sheet's border is its
/// remake's open edges (the package whose key is the archive's), any
/// other's the archive's own, floor edges and all. With `tops`, the packaged sheets' surfaces as well.
fn sheets_placed(
    closure: &[(String, Vec<u8>)],
    geometry: &mut GeometryCache,
    ids: &BTreeMap<String, i16>,
    files: &[PathBuf],
    tops: bool,
    mended: &BTreeMap<String, crate::buz1_mended::MendedSheet>,
) -> Result<Sheets, String> {
    let mut remade: HashMap<i16, Vec<[[f32; 3]; 3]>> = HashMap::new();
    for file in files {
        let package = read_package(file)?;
        let Some(&id) = ids.get(&package.poly.to_ascii_uppercase()) else {
            continue;
        };
        if geometry
            .get(id)
            .is_some_and(|decoded| world_export::geometry_key(&decoded.mesh) == package.key)
        {
            remade.insert(id, package.triangles);
        }
    }
    let mut neighbours = Vec::new();
    let mut segments = Vec::new();
    let mut placed: [Vec<[P3; 3]>; 2] = [Vec::new(), Vec::new()];
    for resolved in scene::resolve_closure(closure) {
        let Some(resolution) = resolved.resolution.as_ref() else {
            continue;
        };
        let lowered = crate::buz1_mended::lowered(
            !mended.is_empty(),
            resolution,
            &resolved.name,
            &geometry.names,
        );
        let resolution = lowered.as_ref().unwrap_or(resolution);
        let worlds = scene::world_matrices(resolution, SCENE_BASIS);
        for placement in &resolution.placements {
            let id = placement.record.geometry_id;
            if placement.node_kind != SHEET_KIND && !remade.contains_key(&id) {
                continue;
            }
            let Some(world) = worlds.get(placement.index).copied().flatten() else {
                continue;
            };
            let poly = geometry.names.get(&id).cloned().unwrap_or_default();
            let Some(decoded) = geometry.get(id) else {
                continue;
            };
            let original = crate::buz1_mended::original(mended, &poly, &decoded.mesh);
            if original.is_empty() {
                continue;
            }
            let at = Placement {
                resource: resolved.name.clone(),
                index: placement.index,
                kind: placement.node_kind,
                world,
                scale: placement.record.build_scale.map(f64::from),
            };
            let owner = neighbours.len();
            let edges = match remade.get(&id) {
                Some(remake) => open_border(remake, &at),
                None => placed_border(&original, &at, lift_of(&original, &at)),
            };
            segments.extend(edges.into_iter().map(|e| (e.ends, owner)));
            if let Some(remake) = remade.get(&id).filter(|_| tops) {
                placed[0].extend(original.iter().map(|t| t.map(|c| at.place(c))));
                placed[1].extend(remake.iter().map(|t| t.map(|c| at.place(c))));
            }
            neighbours.push(Neighbour {
                poly,
                resource: at.resource,
                index: at.index,
            });
        }
    }
    Ok(Sheets {
        neighbours,
        borders: BorderIndex::new(&segments),
        tops: tops.then(|| placed.map(TopIndex::from_placed)),
    })
}

struct Options {
    archive: PathBuf,
    scene: String,
    packages: PathBuf,
    class: Option<GroundClass>,
    step: f64,
    tolerance: f64,
    csv: Option<PathBuf>,
    views: Option<PathBuf>,
    markers: Option<PathBuf>,
    outline: OutlineRule,
    outside: f64,
    bury: f64,
    structure_rise: f64,
    /// `--buz1-mended`: buz1scn1's mesa judged as the mission draws it
    /// ([`crate::buz1_mended`]).
    buz1_mended: bool,
    /// `--recipe N`: the relief recipe the ground is judged under (the
    /// current one by default); recipe 12 lays a driving route's corridor
    /// where the simulation drives it.
    recipe: mercs_terrain::Recipe,
}

fn options(args: Vec<String>) -> Result<Options, String> {
    let mut positional = Vec::new();
    let mut class = None;
    let mut step = DEFAULT_STEP_M;
    let mut tolerance = DEFAULT_TOLERANCE_M;
    let mut csv = None;
    let mut views = None;
    let mut markers = None;
    let mut outline = OutlineRule::Original;
    let mut outside = DEFAULT_OUTSIDE_M;
    let mut bury = DEFAULT_BURY_M;
    let mut structure_rise = DEFAULT_STRUCTURE_RISE_M;
    let mut buz1_mended = false;
    let mut recipe = mercs_terrain::Recipe::CURRENT;
    let mut rest = args.into_iter();
    let metres_value = |v: Option<String>, name: &str| {
        v.and_then(|v| v.parse::<f64>().ok())
            .filter(|t| t.is_finite() && *t > 0.0)
            .ok_or(format!("{name} takes a positive number of metres"))
    };
    while let Some(arg) = rest.next() {
        match arg.as_str() {
            "--class" => {
                let name = rest.next().unwrap_or_default();
                class = Some(GroundClass::from_name(&name).ok_or(format!("--class {name}?"))?);
            }
            "--step" => step = metres_value(rest.next(), "--step")?,
            "--tolerance" => tolerance = metres_value(rest.next(), "--tolerance")?,
            "--csv" => csv = Some(PathBuf::from(rest.next().ok_or("--csv takes a file")?)),
            "--views" => views = Some(PathBuf::from(rest.next().ok_or("--views takes a dir")?)),
            "--markers" => {
                markers = Some(PathBuf::from(rest.next().ok_or("--markers takes a file")?));
            }
            "--outline" => {
                outline = match rest.next().as_deref() {
                    Some("original") => OutlineRule::Original,
                    Some("new") => OutlineRule::New,
                    _ => return Err("--outline takes original or new".to_owned()),
                };
            }
            "--outside" => outside = metres_value(rest.next(), "--outside")?,
            "--bury" => bury = metres_value(rest.next(), "--bury")?,
            "--recipe" => {
                let text = rest.next().ok_or("--recipe takes a number")?;
                recipe = text
                    .parse::<u32>()
                    .ok()
                    .and_then(mercs_terrain::Recipe::from_version)
                    .ok_or(format!("--recipe {text}?"))?;
            }
            "--structure-rise" => {
                structure_rise = metres_value(rest.next(), "--structure-rise")?;
            }
            crate::buz1_mended::FLAG => buz1_mended = true,
            other if other.starts_with("--") => return Err(format!("unknown option {other}")),
            _ => positional.push(arg),
        }
    }
    let [archive, scene, packages]: [String; 3] =
        positional.try_into().map_err(|_| crate::usage())?;
    Ok(Options {
        archive: PathBuf::from(archive),
        scene,
        packages: PathBuf::from(packages),
        class,
        step,
        tolerance,
        csv,
        views,
        markers,
        outline,
        outside,
        bury,
        structure_rise,
        buz1_mended,
        recipe,
    })
}

/// Run the command. `args` follows its name.
pub fn run(args: Vec<String>) -> Result<(), String> {
    let o = options(args)?;
    let bytes = std::fs::read(&o.archive).map_err(|e| format!("{}: {e}", o.archive.display()))?;
    let resources = assembly::bwd_resources(&bytes);
    let closure = assembly::closure_of(&resources, &o.scene);
    if closure.is_empty() {
        return Err(format!("{}: no such scene in the archive", o.scene));
    }
    let class = o.class.or_else(|| floor_class(&o.scene)).ok_or(format!(
        "{}: no floor class in G1's table; pass --class",
        o.scene
    ))?;
    let group_assembly = groups::assemble(&closure, |_| None);
    let catalog = |class: u32| mercs_sim::weapon_catalog::class(class);
    let (runtime, _) = assembly::assemble(&bytes, &closure, &group_assembly, &catalog, stand_ins())
        .ok_or(format!("{}: the mission does not assemble", o.scene))?;
    let world = mercs_app::world::assemble(&bytes, &closure);
    let census = mercs_app::relief_masks::mask_inputs_under(&world, &runtime, o.recipe);
    let inputs = census.inputs;
    // What each point is, for `--markers`' file, in the order the mask's
    // inputs hold them (`relief_masks::mask_inputs`: the markers in use,
    // then every actor): a marker's authored name, radius and owning group,
    // a spawn's actor index. sig2scn1 has a marker inside a mesa's ring,
    // and a survey could not say which.
    let marker_details: Vec<Value> = runtime
        .world
        .markers
        .iter()
        .enumerate()
        .filter(|(_, marker)| marker.in_use)
        .map(|(index, marker)| {
            let end = marker
                .name
                .iter()
                .position(|b| *b == 0)
                .unwrap_or(marker.name.len());
            json!({
                "index": index,
                "name": String::from_utf8_lossy(&marker.name[..end]),
                "radius_m": metres(f64::from(marker.radius)),
                "owning_group": marker.owning_group,
            })
        })
        .collect();
    let spawn_details: Vec<Value> = (0..runtime.actors.len())
        .map(|index| json!({ "actor": index }))
        .collect();
    let control_inputs = MaskInputs {
        sheets: Vec::new(),
        roads: Vec::new(),
        ..inputs.clone()
    };
    let params = |scale: f64| ReliefParams {
        class,
        scale,
        recipe: o.recipe,
        ..ReliefParams::default()
    };
    let at_one = Relief::new(&o.scene, &params(1.0), &inputs);
    let at_cap = Relief::new(&o.scene, &params(CAP_STRENGTH), &inputs);
    let control = Relief::new(&o.scene, &params(CAP_STRENGTH), &control_inputs);
    // L9a: where other masks hold the floor flat round a sheet as well (tra1's
    // dunes stand inside the play area's clearings), the control above finds
    // no gap; a second control with no masks at all must find one there.
    let bare = Relief::new(&o.scene, &params(CAP_STRENGTH), &MaskInputs::default());
    println!(
        "{}: floor class {}, amplitude {:.2} m at strength 1, {:.2} m at the cap; masks {:?}",
        o.scene,
        class.name(),
        metres(at_one.amplitude()),
        metres(at_cap.amplitude()),
        inputs.counts()
    );
    // L11: a mission with no relief at all (the space missions: amplitude 0
    // at the cap) has the flat floor plane for its relief, so no control
    // can find a gap and none is asked for: each placement is judged by its
    // floor border against the plane (at its lift), its border kept, its
    // lowest point, and its markers and structures.
    let no_relief = !relief_present(at_cap.amplitude());
    if no_relief {
        println!(
            "{}: no relief (amplitude 0 at the cap): the floor is its plane, so no control can find a gap; \
             each placement is judged by its floor border against the plane, its border kept, its lowest point, \
             its markers and its structures",
            o.scene
        );
    }

    let mut geometry = GeometryCache::new(&bytes);
    // `--buz1-mended`: the mesa's sheets as the mission draws them, the
    // originals the packages are judged against, and the mesa's top lowered.
    let mended = if o.buz1_mended {
        crate::buz1_mended::sheets(&bytes, &resources)?
    } else {
        BTreeMap::new()
    };
    let ids: BTreeMap<String, i16> = geometry
        .names
        .iter()
        .map(|(id, name)| (name.to_ascii_uppercase(), *id))
        .collect();
    let tolerance = o.tolerance / f64::from(UNIT_SCALE);
    let step = o.step / f64::from(UNIT_SCALE);
    let mut rows = vec![
        "package,poly,geometry_key,resource,placement,kind,remade_triangles,positions_sha256,\
         floor_border_m,floor_samples,gap_strength1_m,gap_cap_m,control_gap_m,border_moved_m,\
         border_lost_m,lowest_m,outside_footprint_m,meets,\
         outline,border_m,border_samples,seated_m,joined_m,failing_m,failing_samples,\
         bury_least_m,bury_most_m,join_worst_m,outside_sheets_m,sunk_m,highest_m,\
         original_highest_m,footprint_share,joined_with"
            .to_owned(),
    ];
    let mut failures = Vec::new();
    let mut checked = 0;
    let mut control_smallest = f64::INFINITY;
    let mut vacuous = Vec::new();
    let mut held_by_others = 0usize;
    let mut bare_smallest = f64::INFINITY;
    let mut view_sets = Vec::new();
    let mut marker_sets = serde_json::Map::new();
    // L9a: the structures standing in the scene, for the carve to keep their
    // footprints clear and for the check to say their ground did not move.
    // L9b: and every sheet the packages leave the original's, which stands on
    // a remade sheet as a structure does.
    let files = models(&o.packages)?;
    let footings = if o.markers.is_some() {
        let mut remade = HashSet::new();
        for file in &files {
            remade.insert(read_package(file)?.poly.to_ascii_uppercase());
        }
        let sheets_left: HashSet<i16> = ids
            .iter()
            .filter(|(name, _)| !remade.contains(*name))
            .map(|(_, id)| *id)
            .collect();
        footings_of(&closure, &mut geometry, &sheets_left, o.buz1_mended)
    } else {
        Vec::new()
    };
    // `--outline new`: every sheet the scene places, its border and its
    // footprint. The footprints are the relief's own sheet masks, every
    // kind-5 sheet's polygons in plan: the ground is flat inside them all,
    // so a sheet cut from one mesh with its neighbours may reach into a
    // neighbour's footprint, and none may reach outside them all.
    let anew = if o.outline == OutlineRule::New {
        let sheets = sheets_placed(
            &closure,
            &mut geometry,
            &ids,
            &files,
            o.markers.is_some(),
            &mended,
        )?;
        println!(
            "{}: a new outline is judged against {} sheets placed here and the {} triangles of their footprints",
            o.scene,
            sheets.neighbours.len(),
            inputs.sheets.len()
        );
        Some((sheets, PlanIndex::new(&inputs.sheets)))
    } else {
        None
    };
    let limits = OutlineLimits {
        step,
        tolerance,
        outside: o.outside / f64::from(UNIT_SCALE),
        bury: o.bury / f64::from(UNIT_SCALE),
        join: if o.buz1_mended {
            crate::buz1_mended::JOIN / f64::from(UNIT_SCALE)
        } else {
            tolerance
        },
    };
    let mut met = 0usize;
    let mut off_the_ground = 0usize;
    for file in files {
        let package = read_package(&file)?;
        let Some(&id) = ids.get(&package.poly.to_ascii_uppercase()) else {
            failures.push(format!(
                "{}: no POLY {} in the archive",
                file.display(),
                package.poly
            ));
            continue;
        };
        let Some(decoded) = geometry.get(id) else {
            failures.push(format!(
                "{}: {} does not decode",
                file.display(),
                package.poly
            ));
            continue;
        };
        if world_export::geometry_key(&decoded.mesh) != package.key {
            failures.push(format!(
                "{}: the key is not {}'s in this archive",
                file.display(),
                package.poly
            ));
            continue;
        }
        let original = crate::buz1_mended::original(&mended, &package.poly, &decoded.mesh);
        let placements = placements_of(&closure, id);
        if placements.is_empty() {
            println!("{}: not placed in {}", package.poly, o.scene);
            continue;
        }
        let sha = positions_sha256(&package.triangles);
        let share = anew
            .as_ref()
            .and_then(|_| footprint_share(&original, &package.triangles));
        for placement in &placements {
            let m = measure(
                &package.triangles,
                &original,
                placement,
                [&at_one, &at_cap, &control],
                step,
            );
            checked += 1;
            let outline = anew.as_ref().map(|(placed, sheets)| {
                let borders = &placed.borders;
                let owner = placed
                    .neighbours
                    .iter()
                    .position(|n| n.resource == placement.resource && n.index == placement.index)
                    .unwrap_or(usize::MAX);
                measure_outline(
                    &package.triangles,
                    &original,
                    placement,
                    owner,
                    &OutlineScene {
                        reliefs: [&at_one, &at_cap, &control, &bare],
                        sheets,
                        borders,
                        beyond: &package.beyond,
                    },
                    &limits,
                )
            });
            if let Some(n) = &outline {
                // The control, for a new outline: the border is not on the
                // ground but in it, so what the control must find is the
                // ground itself moving under the samples that lie in it
                // when the masks leave the sheets and the roads out. A
                // placement with no sample in the ground (every one on
                // another sheet's border) meets no ground, and has none.
                if n.grounded == 0 {
                    off_the_ground += 1;
                } else if !no_relief {
                    control_smallest = control_smallest.min(n.control[0]);
                    if n.control[0] <= tolerance {
                        if n.control[1] <= tolerance {
                            vacuous.push(format!(
                                "{} at {}#{}",
                                package.poly, placement.resource, placement.index
                            ));
                        } else {
                            held_by_others += 1;
                            bare_smallest = bare_smallest.min(n.control[1]);
                        }
                    }
                }
                let faults = n.faults(&limits, floor_border_required(!no_relief, n.lift));
                if faults.is_empty() {
                    met += 1;
                } else {
                    failures.push(format!(
                        "{} at {}#{} ({})",
                        package.poly,
                        placement.resource,
                        placement.index,
                        faults.join(", ")
                    ));
                }
                let names = anew.as_ref().map_or(&[][..], |a| a.0.neighbours.as_slice());
                let name = |i: usize| names.get(i).map_or(String::new(), Neighbour::name);
                println!(
                    "{:<9} {}#{:<4} kind {} {:>7} tris  border {:>7.0} m ({} samples): seated {:.1} m, joined {:.1} m{}, \
                     failing {:.1} m  {}  ({})  outside the sheets' footprints {:.3} m (its own {:.2} m)  \
                     deepest {:.3} m under the ground  highest {:.2} m (original {:.2} m){}  {}{}{}",
                    package.poly,
                    placement.resource,
                    placement.index,
                    placement.kind,
                    package.triangles.len(),
                    metres(n.border),
                    n.samples,
                    metres(n.seated),
                    metres(n.joined),
                    if n.joined_with.is_empty() {
                        String::new()
                    } else {
                        format!(
                            " (within {:.4} m: {})",
                            metres(n.join_worst),
                            n.joined_with
                                .iter()
                                .map(|(i, length)| format!("{} {:.1} m", name(*i), metres(*length)))
                                .collect::<Vec<_>>()
                                .join(", ")
                        )
                    },
                    metres(n.failing),
                    if n.grounded > 0 {
                        format!("bury {:.3}..{:.3} m", metres(n.bury[0]), metres(n.bury[1]))
                    } else {
                        "no seated sample".to_owned()
                    },
                    if n.grounded > 0 && !no_relief {
                        format!("control {:.2} m", metres(n.control[0]))
                    } else {
                        "no control".to_owned()
                    },
                    metres(n.outside),
                    metres(m.outside_footprint),
                    metres(n.sunk),
                    metres(n.highest),
                    metres(n.original_highest),
                    share.map_or(String::new(), |s| format!(
                        "  covers {:.1}% of its footprint",
                        100.0 * s
                    )),
                    if faults.is_empty() {
                        "meets".to_owned()
                    } else {
                        format!("OUTLINE: {}", faults.join(", "))
                    },
                    if n.dived_samples > 0 || !package.beyond.is_empty() {
                        format!(
                            " (beyond: {} region(s) behind the face; {:.1} m of border dived under the ground, \
                             its deepest corner {:.1} m under)",
                            package.beyond.len(),
                            metres(n.dived),
                            metres(n.dived_deepest)
                        )
                    } else {
                        String::new()
                    },
                    if n.lift > 0.0 {
                        format!(
                            " (the original placed {:.3} m over the floor)",
                            metres(n.lift)
                        )
                    } else {
                        String::new()
                    }
                );
                if let Some(worst) = &n.worst {
                    println!(
                        "  {} samples neither seated nor joined; the worst at x {:.2}, z {:.2}, y {:.3} m: bury \
                         {:.3} m at strength 1, {:.3} m at the cap (under zero it stands over the ground){}; {}",
                        n.failing_samples,
                        metres(worst.at[0]),
                        metres(worst.at[2]),
                        metres(worst.at[1]),
                        metres(worst.bury[0]),
                        metres(worst.bury[1]),
                        placement
                            .unplace(worst.at)
                            .map_or(String::new(), |m| format!(
                                "; in the sheet's own space x {:.2}, y {:.2}, z {:.2} m",
                                metres(m[0]),
                                metres(m[1]),
                                metres(m[2])
                            )),
                        worst.nearest.map_or(
                            "no other sheet is placed".to_owned(),
                            |(d, i)| format!(
                                "the nearest other border {:.4} m off ({})",
                                metres(d),
                                name(i)
                            )
                        )
                    );
                }
                if let Some(at) = n.outside_at.filter(|_| n.outside > limits.outside) {
                    println!(
                        "  furthest outside the sheets' footprints at x {:.2}, z {:.2}, y {:.3} m: {:.3} m",
                        metres(at[0]),
                        metres(at[2]),
                        metres(at[1]),
                        metres(n.outside)
                    );
                }
                if let Some(at) = n.sunk_at.filter(|_| n.sunk > limits.bury) {
                    println!(
                        "  deepest under the ground at x {:.2}, z {:.2}, y {:.3} m: {:.3} m",
                        metres(at[0]),
                        metres(at[2]),
                        metres(at[1]),
                        metres(n.sunk)
                    );
                    if n.original_sunk > limits.bury {
                        println!(
                            "  the original itself lies {:.3} m under the ground at its deepest (a pit): \
                             the remake may lie as deep, no deeper",
                            metres(n.original_sunk)
                        );
                    }
                }
                rows.push(format!(
                    "{},{},{},{},{},{},{},{},{:.3},{},{:.6},{:.6},{:.6},{:.6},{:.6},{:.6},{:.4},{},\
                     new,{:.3},{},{:.3},{:.3},{:.3},{},{},{},{:.6},{:.6},{:.6},{:.6},{:.6},{},{}",
                    file.parent()
                        .and_then(Path::file_name)
                        .map_or(String::new(), |n| n.to_string_lossy().into_owned()),
                    package.poly,
                    package.key,
                    placement.resource,
                    placement.index,
                    placement.kind,
                    package.triangles.len(),
                    sha,
                    metres(m.floor_border_m),
                    m.floor_samples,
                    metres(m.gap[0]),
                    metres(m.gap[1]),
                    metres(n.control[0]),
                    metres(m.border_moved),
                    metres(m.border_lost),
                    metres(m.lowest),
                    metres(m.outside_footprint),
                    faults.is_empty(),
                    metres(n.border),
                    n.samples,
                    metres(n.seated),
                    metres(n.joined),
                    metres(n.failing),
                    n.failing_samples,
                    if n.grounded > 0 {
                        format!("{:.6}", metres(n.bury[0]))
                    } else {
                        String::new()
                    },
                    if n.grounded > 0 {
                        format!("{:.6}", metres(n.bury[1]))
                    } else {
                        String::new()
                    },
                    metres(n.join_worst),
                    metres(n.outside),
                    metres(n.sunk),
                    metres(n.highest),
                    metres(n.original_highest),
                    share.map_or(String::new(), |s| format!("{s:.4}")),
                    n.joined_with
                        .iter()
                        .map(|(i, length)| format!("{} {:.3}", name(*i), metres(*length)))
                        .collect::<Vec<_>>()
                        .join("; ")
                ));
                continue;
            }
            control_smallest = control_smallest.min(m.gap[2]);
            if m.gap[2] <= tolerance && !no_relief {
                let bare_gap = measure(
                    &package.triangles,
                    &original,
                    placement,
                    [&at_one, &at_cap, &bare],
                    step,
                )
                .gap[2];
                if bare_gap <= tolerance {
                    vacuous.push(format!(
                        "{} at {}#{}",
                        package.poly, placement.resource, placement.index
                    ));
                } else {
                    held_by_others += 1;
                    bare_smallest = bare_smallest.min(bare_gap);
                }
            }
            let meets = (m.floor_samples > 0 || !floor_border_required(!no_relief, m.lift))
                && m.gap[0] <= tolerance
                && m.gap[1] <= tolerance
                && m.border_moved <= tolerance
                && m.border_lost <= tolerance
                && m.lowest >= m.original_lowest.min(0.0) - tolerance;
            if !meets {
                failures.push(format!(
                    "{} at {}#{}",
                    package.poly, placement.resource, placement.index
                ));
            }
            println!(
                "{:<9} {}#{:<4} kind {} {:>7} tris  floor border {:>7.0} m ({} samples)  gap {:.4} m, {:.4} m at the cap  \
                 (control {:.2} m)  border moved {:.4} m, lost {:.4} m ({} crack edges)  lowest {:.3} m  outside footprint {:.2} m  {}",
                package.poly,
                placement.resource,
                placement.index,
                placement.kind,
                package.triangles.len(),
                metres(m.floor_border_m),
                m.floor_samples,
                metres(m.gap[0]),
                metres(m.gap[1]),
                metres(m.gap[2]),
                metres(m.border_moved),
                metres(m.border_lost),
                m.cracks,
                metres(m.lowest),
                metres(m.outside_footprint),
                match (meets, m.lift > 0.0) {
                    (true, false) => "meets".to_owned(),
                    (false, false) => "SEAM".to_owned(),
                    (true, true) =>
                        format!("meets (placed {:.3} m over the floor)", metres(m.lift)),
                    (false, true) =>
                        format!("SEAM (placed {:.3} m over the floor)", metres(m.lift)),
                }
            );
            rows.push(format!(
                "{},{},{},{},{},{},{},{},{:.3},{},{:.6},{:.6},{:.6},{:.6},{:.6},{:.6},{:.4},{},\
                 original,,,,,,,,,,,,,,,",
                file.parent()
                    .and_then(Path::file_name)
                    .map_or(String::new(), |n| n.to_string_lossy().into_owned()),
                package.poly,
                package.key,
                placement.resource,
                placement.index,
                placement.kind,
                package.triangles.len(),
                sha,
                metres(m.floor_border_m),
                m.floor_samples,
                metres(m.gap[0]),
                metres(m.gap[1]),
                metres(m.gap[2]),
                metres(m.border_moved),
                metres(m.border_lost),
                metres(m.lowest),
                metres(m.outside_footprint),
                meets
            ));
        }
        println!(
            "{}: under the relief rule (W5) its collision would be its own {} triangles, positions SHA-256 {sha}",
            package.poly,
            package.triangles.len()
        );
        if o.markers.is_some() {
            let mut rows = Vec::new();
            for placement in &placements {
                let points = inputs
                    .markers
                    .iter()
                    .zip(&marker_details)
                    .map(|(p, what)| ("marker", *p, what))
                    .chain(
                        inputs
                            .spawns
                            .iter()
                            .zip(&spawn_details)
                            .map(|(p, what)| ("spawn", *p, what)),
                    );
                for (kind, point, what) in points {
                    if let Some(mut row) = marker_row(&package, &original, placement, kind, point) {
                        row["what"] = what.clone();
                        rows.push(row);
                    }
                }
            }
            let over: Vec<&Value> = rows.iter().filter(|r| r["over"] == true).collect();
            let drop = over
                .iter()
                .filter_map(|r| r["drop_m"].as_f64())
                .fold(0.0f64, f64::max);
            let steepest = over
                .iter()
                .filter_map(|r| r["remade_slope"].as_f64())
                .fold(0.0f64, f64::max);
            println!(
                "{}: {} markers and spawns, {} over the sheet; the remake drops one by at most {:.3} m, \
                 the remade ground under one at most {:.1} degrees",
                package.poly,
                rows.len(),
                over.len(),
                drop,
                steepest
            );
            let mut standing = Vec::new();
            for placement in &placements {
                let before = TopIndex::new(&original, placement);
                let after = TopIndex::new(&package.triangles, placement);
                // The package's `filled` region in the world's plan.
                let filled: Vec<Vec<[f64; 2]>> = package
                    .filled
                    .iter()
                    .map(|poly| {
                        poly.iter()
                            .map(|q| {
                                #[allow(clippy::cast_possible_truncation)]
                                let w = placement.place([q[0] as f32, 0.0, q[1] as f32]);
                                [w[0], w[2]]
                            })
                            .collect()
                    })
                    .collect();
                for footing in &footings {
                    if let Some(mut row) = footing_row(footing, &before, &after, placement) {
                        // `--outline new`: how far the ground under it
                        // rises and drops, beside what the row says today.
                        let rise = anew
                            .as_ref()
                            .and_then(|(placed, _)| placed.tops.as_ref())
                            .and_then(|[was, is]| {
                                structure_rise(
                                    &footing.samples,
                                    footing.lowest,
                                    &before,
                                    was,
                                    is,
                                    [&at_one, &at_cap],
                                    &filled,
                                )
                            });
                        if let (Some(rise), Some(fields)) = (rise, row.as_object_mut()) {
                            fields.insert("ground_rise_m".into(), json!(metres(rise.rise)));
                            fields
                                .insert("ground_rise_at_m".into(), json!(rise.rise_at.map(metres)));
                            fields.insert("ground_drop_m".into(), json!(metres(rise.drop)));
                            fields
                                .insert("ground_drop_at_m".into(), json!(rise.drop_at.map(metres)));
                            fields.insert("samples_over_remade".into(), json!(rise.over_remade));
                            fields.insert("samples_on_floor".into(), json!(rise.on_floor));
                            if rise.under_roof > 0 {
                                fields.insert("samples_under_roof".into(), json!(rise.under_roof));
                                fields
                                    .insert("roof_least_m".into(), json!(metres(rise.roof_least)));
                            }
                        }
                        standing.push(row);
                    }
                }
            }
            // L11: a structure whose lowest corner stands more than the
            // support's band over the original ground everywhere under it
            // does not stand on this sheet (spa3's plate on the station's
            // deck, over the cave's roof and floor in plan, 54 m and more
            // above them): reported, not judged.
            let on_it = |r: &Value| {
                stands_on(
                    r["lowest_m"].as_f64().unwrap_or(f64::NEG_INFINITY),
                    r["ground_original_max_m"].as_f64().unwrap_or(f64::INFINITY),
                )
            };
            let most = |key: &str| {
                standing
                    .iter()
                    .filter(|r| on_it(r))
                    .filter_map(|r| r[key].as_f64())
                    .fold(0.0f64, f64::max)
            };
            let moved = most("ground_change_m");
            let holes: u64 = standing
                .iter()
                .filter(|r| on_it(r))
                .filter_map(|r| r["samples_without_remade_ground"].as_u64())
                .sum();
            // `--outline new`: a structure stands on the floor, and a sheet
            // made anew may be cleared from under it or pass under it a
            // little differently; what must hold is that the ground under
            // it is nowhere higher than it was past the allowance.
            let (risen, dropped) = (most("ground_rise_m"), most("ground_drop_m"));
            if anew.is_some() {
                let sum = |key: &str| standing.iter().filter_map(|r| r[key].as_u64()).sum::<u64>();
                println!(
                    "{}: {} structures stand over the sheet ({} footprint samples over it: {} over a remade sheet, \
                     {} on the floor); the ground under one rises by at most {:.3} m and drops by at most {:.3} m",
                    package.poly,
                    standing.len(),
                    sum("samples_over"),
                    sum("samples_over_remade"),
                    sum("samples_on_floor"),
                    risen,
                    dropped
                );
                for row in &standing {
                    let at = |key: &str, at: &str| match row[at].as_array() {
                        Some(v) if row[key].as_f64().unwrap_or(0.0) > 0.0 => {
                            let v: Vec<f64> =
                                v.iter().map(|v| v.as_f64().unwrap_or(f64::NAN)).collect();
                            format!(
                                " (at x {:.2}, z {:.2}: {:.3} -> {:.3} m)",
                                v[0], v[1], v[2], v[3]
                            )
                        }
                        _ => String::new(),
                    };
                    let roof = match (
                        row["samples_under_roof"].as_u64(),
                        row["roof_least_m"].as_f64(),
                    ) {
                        (Some(n), Some(least)) => format!(
                            "; {n} samples under a roof, the lowest {least:.3} m over the structure"
                        ),
                        _ => String::new(),
                    };
                    println!(
                        "  structure {}#{} kind {} {} on {}: lowest corner {:.3} m, ground {:.3}..{:.3} m, \
                         {} of {} samples over the sheet ({} over a remade sheet, {} on the floor), \
                         ground rises {:.3} m{}, drops {:.3} m{}{}{roof}",
                        row["resource"].as_str().unwrap_or_default(),
                        row["placement"],
                        row["kind"],
                        row["poly"].as_str().unwrap_or_default(),
                        row["sheet_placement"].as_str().unwrap_or_default(),
                        row["lowest_m"].as_f64().unwrap_or(f64::NAN),
                        row["ground_original_min_m"].as_f64().unwrap_or(f64::NAN),
                        row["ground_original_max_m"].as_f64().unwrap_or(f64::NAN),
                        row["samples_over"],
                        row["samples"],
                        row["samples_over_remade"],
                        row["samples_on_floor"],
                        row["ground_rise_m"].as_f64().unwrap_or(f64::NAN),
                        at("ground_rise_m", "ground_rise_at_m"),
                        row["ground_drop_m"].as_f64().unwrap_or(f64::NAN),
                        at("ground_drop_m", "ground_drop_at_m"),
                        if on_it(row) {
                            ""
                        } else {
                            " (stands over the sheet's ground by more than the support's band: not on it, not judged)"
                        }
                    );
                }
                if buried_deeper(risen, o.structure_rise) {
                    failures.push(format!(
                        "{}: the ground under a structure rises {risen:.3} m over the original's (allowed {} m)",
                        package.poly, o.structure_rise
                    ));
                }
            } else {
                println!(
                    "{}: {} structures stand over the sheet ({} footprint samples over it); the remake moves \
                 the ground under one by at most {:.3} m{}",
                    package.poly,
                    standing.len(),
                    standing
                        .iter()
                        .filter_map(|r| r["samples_over"].as_u64())
                        .sum::<u64>(),
                    moved,
                    if holes > 0 {
                        format!(", and {holes} samples have no remade ground")
                    } else {
                        String::new()
                    }
                );
                for row in &standing {
                    println!(
                        "  structure {}#{} kind {} {} on {}: lowest corner {:.3} m, ground {:.3}..{:.3} m, \
                     {} of {} samples over the sheet, ground moved {:.3} m{}{}",
                        row["resource"].as_str().unwrap_or_default(),
                        row["placement"],
                        row["kind"],
                        row["poly"].as_str().unwrap_or_default(),
                        row["sheet_placement"].as_str().unwrap_or_default(),
                        row["lowest_m"].as_f64().unwrap_or(f64::NAN),
                        row["ground_original_min_m"].as_f64().unwrap_or(f64::NAN),
                        row["ground_original_max_m"].as_f64().unwrap_or(f64::NAN),
                        row["samples_over"],
                        row["samples"],
                        row["ground_change_m"].as_f64().unwrap_or(f64::NAN),
                        match row["ground_change_at_m"].as_array() {
                            Some(at)
                                if row["ground_change_m"].as_f64().unwrap_or(0.0) > o.tolerance =>
                            {
                                let v: Vec<f64> =
                                    at.iter().map(|v| v.as_f64().unwrap_or(f64::NAN)).collect();
                                format!(
                                    " (most at x {:.2}, z {:.2}: {:.3} -> {:.3} m)",
                                    v[0], v[1], v[2], v[3]
                                )
                            }
                            _ => String::new(),
                        },
                        if on_it(row) {
                            ""
                        } else {
                            " (stands over the sheet's ground by more than the support's band: not on it, not judged)"
                        }
                    );
                }
                if moved > o.tolerance || holes > 0 {
                    failures.push(format!(
                    "{}: the ground under a structure moved {moved:.3} m ({holes} samples without remade ground)",
                    package.poly
                ));
                }
            }
            marker_sets.insert(
                package.poly.to_ascii_uppercase(),
                json!({
                    "scene": o.scene,
                    "geometry_key": package.key,
                    "model": rows.iter().map(|r| r["model"].clone()).collect::<Vec<_>>(),
                    "points": rows,
                    "structures_model": standing
                        .iter()
                        .flat_map(|r| r["model"].as_array().cloned().unwrap_or_default())
                        .collect::<Vec<_>>(),
                    "structures": standing
                        .iter()
                        .map(|r| {
                            let mut r = r.clone();
                            if let Some(o) = r.as_object_mut() {
                                o.remove("model");
                            }
                            r
                        })
                        .collect::<Vec<_>>(),
                }),
            );
        }
        if o.views.is_some() {
            view_sets.push((package, original, placements[0].clone()));
        }
    }
    if let Some(csv) = &o.csv {
        std::fs::write(csv, rows.join("\n") + "\n")
            .map_err(|e| format!("{}: {e}", csv.display()))?;
    }
    if let Some(file) = &o.markers {
        let text =
            serde_json::to_string_pretty(&Value::Object(marker_sets)).map_err(|e| e.to_string())?;
        std::fs::write(file, text + "\n").map_err(|e| format!("{}: {e}", file.display()))?;
    }
    if let Some(dir) = &o.views {
        std::fs::create_dir_all(dir.parent().unwrap_or(Path::new(".")))
            .map_err(|e| e.to_string())?;
        std::fs::create_dir(dir).map_err(|e| {
            format!(
                "{}: {e} (--views writes only into a new directory)",
                dir.display()
            )
        })?;
        let floor = floor_image(&o.archive, &o.scene, &closure, &world);
        let centre = play_centre(&inputs);
        for (package, original, placement) in &view_sets {
            write_views(
                dir,
                package,
                original,
                placement,
                centre,
                [&at_one, &at_cap],
                floor.as_ref(),
            )?;
        }
    }
    if anew.is_some() {
        println!(
            "world-sheet-check: {met} of {checked} placements keep a new outline: no border sample and no corner \
             over the ground more than {} m outside the sheets' footprints, every border sample in the ground (no more than {} m over \
             the relief, no more than {} m under it) or within {} m of another sheet's border, no corner more than \
             {} m under the ground; {}{}",
            o.outside,
            o.tolerance,
            o.bury,
            o.tolerance,
            o.bury,
            if no_relief {
                "no relief: no control".to_owned()
            } else if control_smallest.is_finite() {
                format!(
                    "the control (no sheet or road masks) moves the ground under the border by at least {:.2} m \
                     at every one with a seated border",
                    metres(control_smallest)
                )
            } else {
                "no border is seated, so there is no control".to_owned()
            },
            if off_the_ground > 0 {
                format!("; {off_the_ground} have no seated border sample")
            } else {
                String::new()
            }
        );
    } else if no_relief {
        println!(
            "world-sheet-check: {} of {checked} placements meet the floor's plane within {} m (no relief: no control)",
            checked - failures.len().min(checked),
            o.tolerance
        );
    } else {
        println!(
            "world-sheet-check: {} of {checked} placements meet the relief within {} m; \
             the control (no sheet or road masks) finds a gap of at least {:.2} m at every one",
            checked - failures.len().min(checked),
            o.tolerance,
            metres(control_smallest)
        );
    }
    if held_by_others > 0 {
        println!(
            "world-sheet-check: at {held_by_others} placements other masks (the play area's clearings, \
             structures' boxes) hold the floor flat round the sheet as well, so that control reads no gap; \
             the control with no masks at all finds at least {:.2} m at each",
            metres(bare_smallest)
        );
    }
    if checked == 0 {
        return Err("no remade sheet was checked".to_owned());
    }
    if !vacuous.is_empty() {
        return Err(format!(
            "the control found no gap at {}: the check sees no relief there, so it proves nothing",
            vacuous.join("; ")
        ));
    }
    if !failures.is_empty() {
        return Err(format!(
            "{} failed: {}",
            failures.len(),
            failures.join("; ")
        ));
    }
    Ok(())
}

/// The middle of the play area: the mean of its markers and spawns.
fn play_centre(inputs: &MaskInputs) -> [f64; 2] {
    let points: Vec<&[f64; 2]> = inputs.markers.iter().chain(&inputs.spawns).collect();
    if points.is_empty() {
        return [0.0, 0.0];
    }
    let n = points.len() as f64;
    [
        points.iter().map(|p| p[0]).sum::<f64>() / n,
        points.iter().map(|p| p[1]).sum::<f64>() / n,
    ]
}

/// The map's floor image as PNG, and the world distance it repeats over.
fn floor_image(
    archive: &Path,
    scene: &str,
    closure: &[(String, Vec<u8>)],
    world: &mercs_app::world::MissionWorld,
) -> Option<(Vec<u8>, f64)> {
    let parameters = mercs_app::environment::read_beside(archive);
    let ground = mercs_app::ground::Ground::from_mission(
        closure,
        parameters.for_scene(scene),
        &world.bindings,
        &world.image_index,
    );
    let image = world.images.get(ground.image?)?;
    let png = world_export::png(image).ok()?;
    Some((png, f64::from(ground.extent.repeat_span)))
}

/// The views of one package: cameras and the relief's patches under them.
fn write_views(
    dir: &Path,
    package: &Package,
    original: &[[[f32; 3]; 3]],
    placement: &Placement,
    centre: [f64; 2],
    reliefs: [&Relief; 2],
    floor: Option<&(Vec<u8>, f64)>,
) -> Result<(), String> {
    let place = |p: [f32; 3]| placement.place(p);
    let on_floor = |p: P3| p[1].abs() <= FLOOR_BAND;
    // The original's floor border nearest the play area's centre, and the
    // way out of the sheet there: away from the third corner of the
    // triangle that edge belongs to.
    let mut best: Option<(f64, P3, [f64; 2])> = None;
    for t in original {
        let w = t.map(place);
        for i in 0..3 {
            let (a, b, c) = (w[i], w[(i + 1) % 3], w[(i + 2) % 3]);
            if !(on_floor(a) && on_floor(b)) || on_floor(c) {
                continue;
            }
            let mid = [(a[0] + b[0]) / 2.0, 0.0, (a[2] + b[2]) / 2.0];
            let d = ((mid[0] - centre[0]).powi(2) + (mid[2] - centre[1]).powi(2)).sqrt();
            let edge = [b[0] - a[0], b[2] - a[2]];
            let len = (edge[0] * edge[0] + edge[1] * edge[1]).sqrt();
            if len < 1_000.0 {
                continue;
            }
            let mut out = [edge[1] / len, -edge[0] / len];
            if out[0] * (c[0] - mid[0]) + out[1] * (c[2] - mid[2]) > 0.0 {
                out = [-out[0], -out[1]];
            }
            if best.is_none_or(|(bd, _, _)| d < bd) {
                best = Some((d, mid, out));
            }
        }
    }
    let Some((_, target, out)) = best else {
        println!("{}: no floor border to look at; no views", package.poly);
        return Ok(());
    };
    let folder = dir.join(package.poly.to_ascii_lowercase());
    std::fs::create_dir(&folder).map_err(|e| format!("{}: {e}", folder.display()))?;
    // name, distance out, eye above the floor, look-at height, patch half
    // side, patch step, patch centre's distance out (archive units).
    let shots = [
        (
            "close", 25_000.0, 1_100.0, 7_000.0, 40_000.0, 250.0, 20_000.0,
        ),
        (
            "wide", 90_000.0, 8_000.0, 6_000.0, 130_000.0, 1_000.0, 60_000.0,
        ),
    ];
    let mut cameras = Vec::new();
    for (name, back, eye, look, half, step, ahead) in shots {
        let at = |d: f64| [target[0] + out[0] * d, target[2] + out[1] * d];
        let cam = at(back);
        let cam_y = reliefs[0]
            .height(cam[0], cam[1])
            .max(reliefs[1].height(cam[0], cam[1]))
            + eye;
        let model = |w: P3| placement.unplace(w);
        let (Some(from), Some(to)) = (
            model([cam[0], cam_y, cam[1]]),
            model([target[0], look, target[2]]),
        ) else {
            println!("{}: the placement is not rigid; no views", package.poly);
            return Ok(());
        };
        let patch_centre = at(ahead);
        for (strength, relief) in [
            ("flat", None),
            ("1", Some(reliefs[0])),
            ("cap", Some(reliefs[1])),
        ] {
            let glb = patch(placement, patch_centre, half, step, relief, floor)?;
            let path = folder.join(format!("patch-{name}-{strength}.glb"));
            std::fs::write(&path, glb).map_err(|e| format!("{}: {e}", path.display()))?;
        }
        cameras.push(json!({
            "name": name,
            "from": from,
            "to": to,
            "patches": {"flat": format!("patch-{name}-flat.glb"),
                        "1": format!("patch-{name}-1.glb"),
                        "cap": format!("patch-{name}-cap.glb")},
        }));
    }
    let views = json!({
        "poly": package.poly,
        "geometry_key": package.key,
        "placement": {"resource": placement.resource, "index": placement.index},
        "units": "archive units in the sheet's own model space, glTF axes (y up), as the export",
        "target_world": target,
        "out_world": out,
        "cameras": cameras,
        "relief_amplitude_m": [metres(reliefs[0].amplitude()), metres(reliefs[1].amplitude())],
        "floor_image": floor.is_some(),
    });
    let text = serde_json::to_string_pretty(&views).map_err(|e| e.to_string())?;
    std::fs::write(folder.join("views.json"), text + "\n").map_err(|e| e.to_string())
}

/// A square of the floor's relief about `centre` (world `x`, `z`), as a
/// glTF in the sheet's model space under a root scaled 0.01, with the map's
/// floor image repeating as the game anchors it, by world position.
fn patch(
    placement: &Placement,
    centre: [f64; 2],
    half: f64,
    step: f64,
    relief: Option<&Relief>,
    floor: Option<&(Vec<u8>, f64)>,
) -> Result<Vec<u8>, String> {
    let n = (2.0 * half / step).round() as usize;
    let mut positions = Vec::with_capacity((n + 1) * (n + 1) * 3);
    let mut uvs = Vec::with_capacity((n + 1) * (n + 1) * 2);
    for j in 0..=n {
        for i in 0..=n {
            let x = centre[0] - half + i as f64 * step;
            let z = centre[1] - half + j as f64 * step;
            let y = relief.map_or(0.0, |r| r.height(x, z));
            let m = placement
                .unplace([x, y, z])
                .ok_or("the placement is not rigid")?;
            positions.extend(m.map(|v| v as f32));
            let span = floor.map_or(1.0, |f| f.1);
            uvs.extend([(x / span) as f32, (z / span) as f32]);
        }
    }
    let mut indices = Vec::with_capacity(n * n * 6);
    let row = (n + 1) as u32;
    for j in 0..n as u32 {
        for i in 0..n as u32 {
            let a = j * row + i;
            indices.extend([a, a + row, a + 1, a + 1, a + row, a + row + 1]);
        }
    }
    let mut b = gltf::Builder::new();
    let pos = b.floats(&positions, "VEC3", true);
    let uv = b.floats(&uvs, "VEC2", false);
    let ind = b.indices(&indices);
    let mut material = json!({"name": "floor", "doubleSided": true,
        "pbrMetallicRoughness": {"baseColorFactor": [0.45, 0.3, 0.2, 1.0], "metallicFactor": 0.0}});
    if let Some((png, _)) = floor {
        let texture = b.png_texture("floor", png);
        material["pbrMetallicRoughness"] = json!({"baseColorTexture": {"index": texture}, "metallicFactor": 0.0, "roughnessFactor": 1.0});
    }
    b.materials.push(material);
    b.meshes.push(json!({"name": "floor", "primitives": [{
        "attributes": {"POSITION": pos, "TEXCOORD_0": uv}, "indices": ind,
        "material": 0, "mode": gltf::TRIANGLES}]}));
    b.nodes.push(json!({"name": "floor", "mesh": 0}));
    b.nodes.push(json!({"name": "relief", "children": [0],
        "scale": [UNIT_SCALE, UNIT_SCALE, UNIT_SCALE]}));
    Ok(b.glb(&[1], "mercs-remake world-sheet-check"))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Runs every row of a table whatever the rows before it did, and fails
    /// once, naming every row that failed (each failing row's own assertion
    /// message is printed above that line).
    fn run_rows(rows: &[(&str, fn())]) {
        let mut failed = Vec::new();
        for &(name, row) in rows {
            if std::panic::catch_unwind(row).is_err() {
                failed.push(name);
            }
        }
        assert!(failed.is_empty(), "rows failed: {failed:?}");
    }

    use mercs_terrain::mask::Footprint;

    fn identity() -> Placement {
        Placement {
            resource: "test".into(),
            index: 0,
            kind: 5,
            world: Matrix4 {
                rows: [
                    [1.0, 0.0, 0.0, 0.0],
                    [0.0, 1.0, 0.0, 0.0],
                    [0.0, 0.0, 1.0, 0.0],
                    [0.0, 0.0, 0.0, 1.0],
                ],
            },
            scale: [1.0; 3],
        }
    }

    /// A wall 40 m long rising from the floor to 20 m, leaning back 10 m: two
    /// triangles, its foot on the floor at z = 0.
    fn wall() -> Vec<[[f32; 3]; 3]> {
        let a = [0.0, 0.0, 0.0];
        let b = [4_000.0, 0.0, 0.0];
        let c = [4_000.0, 2_000.0, -1_000.0];
        let d = [0.0, 2_000.0, -1_000.0];
        vec![[a, b, c], [a, c, d]]
    }

    /// The wall refined: its foot split in four, and the face carved back.
    fn remade_wall() -> Vec<[[f32; 3]; 3]> {
        let mut out = Vec::new();
        let foot: Vec<[f32; 3]> = (0..=4).map(|i| [i as f32 * 1_000.0, 0.0, 0.0]).collect();
        // A row 5 m up, carved back 1.5 m behind the face's own slope inside
        // and pinned on it at the two open sides, as the detail pass pins.
        let mid: Vec<[f32; 3]> = (0..=4)
            .map(|i| {
                let back = if i == 0 || i == 4 { 0.0 } else { 150.0 };
                [i as f32 * 1_000.0, 500.0, -250.0 - back]
            })
            .collect();
        let top: Vec<[f32; 3]> = (0..=4)
            .map(|i| [i as f32 * 1_000.0, 2_000.0, -1_000.0])
            .collect();
        for i in 0..4 {
            out.push([foot[i], foot[i + 1], mid[i + 1]]);
            out.push([foot[i], mid[i + 1], mid[i]]);
            out.push([mid[i], mid[i + 1], top[i + 1]]);
            out.push([mid[i], top[i + 1], top[i]]);
        }
        out
    }

    fn relief(inputs: &MaskInputs) -> Relief {
        Relief::new(
            "testscn1",
            &ReliefParams {
                class: GroundClass::Rock,
                scale: CAP_STRENGTH,
                ..ReliefParams::default()
            },
            inputs,
        )
    }

    fn sheet_inputs(triangles: &[[[f32; 3]; 3]]) -> MaskInputs {
        MaskInputs {
            sheets: triangles
                .iter()
                .map(|t| t.map(|c| [f64::from(c[0]), f64::from(c[2])]))
                .collect(),
            ..MaskInputs::default()
        }
    }

    #[test]
    fn a_border_is_its_open_edges_and_its_floor_edges() {
        let place = |p: [f32; 3]| p.map(f64::from);
        let floor = |p: P3| p[1].abs() <= FLOOR_BAND;
        let edges = border(&wall(), &place, &floor);
        // Four open edges; the diagonal is shared and not on the floor.
        assert_eq!(edges.len(), 4);
        assert_eq!(edges.iter().filter(|e| e.floor).count(), 1);
        // A closed tetrahedron standing on the floor: no open edge, its
        // three foot edges on the floor.
        let a = [0.0, 0.0, 0.0];
        let b = [100.0, 0.0, 0.0];
        let c = [0.0, 0.0, 100.0];
        let d = [30.0, 80.0, 30.0];
        let tetra = vec![[a, c, b], [a, b, d], [b, c, d], [c, a, d]];
        let edges = border(&tetra, &place, &floor);
        assert_eq!(edges.len(), 3);
        assert!(edges.iter().all(|e| e.floor));
    }

    fn samples_reach_both_ends_at_the_step_or_closer() {
        let s = samples([[0.0, 0.0, 0.0], [10.0, 0.0, 0.0]], 3.0);
        assert_eq!(s.len(), 5);
        assert_eq!(s[0], [0.0, 0.0, 0.0]);
        assert_eq!(s[4], [10.0, 0.0, 0.0]);
        assert!(
            (to_segment([5.0, 3.0, 0.0], [[0.0, 0.0, 0.0], [10.0, 0.0, 0.0]]) - 3.0).abs() < 1e-12
        );
        assert!(
            (to_segment([13.0, 4.0, 0.0], [[0.0, 0.0, 0.0], [10.0, 0.0, 0.0]]) - 5.0).abs() < 1e-12
        );
    }

    fn a_point_outside_a_footprint_is_measured_and_one_inside_is_zero() {
        let t = [[0.0, 0.0], [10.0, 0.0], [0.0, 10.0]];
        assert_eq!(outside_triangle([1.0, 1.0], t), 0.0);
        assert_eq!(outside_triangle([5.0, 0.0], t), 0.0);
        assert!((outside_triangle([5.0, -2.0], t) - 2.0).abs() < 1e-12);
    }

    #[test]
    fn a_remade_wall_on_its_original_border_meets_the_relief_and_the_control_does_not() {
        let original = wall();
        let remade = remade_wall();
        let inputs = sheet_inputs(&original);
        let with_sheets = relief(&inputs);
        let without = relief(&MaskInputs::default());
        let m = measure(
            &remade,
            &original,
            &identity(),
            [&with_sheets, &with_sheets, &without],
            25.0,
        );
        assert!(m.floor_samples >= 161, "{m:?}");
        assert_eq!(m.gap[0], 0.0, "{m:?}");
        assert!(m.border_moved < 1e-9 && m.border_lost < 1e-9, "{m:?}");
        assert_eq!(m.lowest, 0.0);
        // The control: with no sheet masks the relief rises at the foot.
        assert!(m.gap[2] > 1.0, "the control found no gap: {m:?}");
        // The carve sets the middle row back past the foot's line, still
        // over the original's footprint (the wall leans back 10 m).
        assert_eq!(m.outside_footprint, 0.0);
    }

    fn flat() -> Relief {
        Relief::new(
            "testscn1",
            &ReliefParams {
                class: GroundClass::Rock,
                scale: 0.0,
                ..ReliefParams::default()
            },
            &MaskInputs::default(),
        )
    }

    #[test]
    fn a_mission_with_no_relief_is_judged_by_its_border_and_a_moved_foot_is_caught() {
        // L11: the space missions' relief has no amplitude, so the control
        // finds no gap anywhere; the check judges the border instead.
        let none = flat();
        assert!(!relief_present(none.amplitude()), "{}", none.amplitude());
        assert_eq!(none.height(1_234.0, -5_678.0), 0.0);
        assert!(relief_present(relief(&MaskInputs::default()).amplitude()));
        let m = measure(
            &remade_wall(),
            &wall(),
            &identity(),
            [&none, &none, &none],
            25.0,
        );
        assert_eq!(m.gap, [0.0; 3], "{m:?}");
        assert!(m.floor_samples >= 161 && m.border_moved < 1e-9, "{m:?}");
        // The control: the remake's foot moved 3 m along the floor.
        let moved: Vec<[[f32; 3]; 3]> = remade_wall()
            .into_iter()
            .map(|t| t.map(|c| if c[1] == 0.0 { [c[0], 0.0, 300.0] } else { c }))
            .collect();
        let m = measure(&moved, &wall(), &identity(), [&none, &none, &none], 25.0);
        assert!(m.border_moved > 299.0 && m.border_lost > 299.0, "{m:?}");
    }

    fn a_sheet_in_the_air_over_a_mission_with_no_relief_needs_no_floor_border() {
        assert!(floor_border_required(true, 0.0));
        assert!(floor_border_required(true, 28.0));
        assert!(floor_border_required(false, 0.0));
        assert!(!floor_border_required(false, 187_661.0));
    }

    fn a_structure_far_over_a_sheet_does_not_stand_on_it() {
        // L11: spa3's plate on the deck, over the cave's roof (to 53.32 m)
        // and floor (1.37 m) in plan; on the deck itself (107.76 m) it does;
        // a pillar reaching down to the floor plane under the deck stands.
        assert!(!stands_on(107.77, 53.32));
        assert!(!stands_on(107.77, 1.37));
        assert!(stands_on(107.77, 107.76));
        assert!(stands_on(0.0, 1_997.76));
        assert!(stands_on(63.31, 53.32) && !stands_on(63.33, 53.32));
    }

    #[test]
    fn a_floor_line_across_a_shallow_surface_is_kept_on_the_surface() {
        // L11: a sheet crossing the floor plane at a grade of 0.002 (spa3's
        // slab underside is that shallow where its floor crosses it). A
        // split corner 0.6 units over the original's plane (a rounding)
        // moves the line where the plane cuts it 300 units, yet every point
        // of it lies within 0.6 units of the original's surface.
        let a = [0.0, -100.0, 0.0];
        let b = [100_000.0, 100.0, 0.0];
        let c = [100_000.0, 100.0, 2_000.0];
        let d = [0.0, -100.0, 2_000.0];
        let original = vec![[a, b, c], [a, c, d]];
        let split = |e: f32| {
            let m1 = [50_000.0, e, 0.0];
            let m2 = [50_000.0, e, 2_000.0];
            vec![[a, m1, m2], [a, m2, d], [m1, b, c], [m1, c, m2]]
        };
        let none = flat();
        let place = |p: [f32; 3]| identity().place(p);
        let line = crossings(&split(0.6), &place);
        let kept = crossings(&original, &place);
        let off = line
            .iter()
            .flat_map(|e| e.ends)
            .map(|p| {
                kept.iter()
                    .map(|k| to_segment(p, k.ends))
                    .fold(f64::INFINITY, f64::min)
            })
            .fold(0.0f64, f64::max);
        assert!(off > 290.0, "the line itself moved {off}");
        let m = measure(
            &split(0.6),
            &original,
            &identity(),
            [&none, &none, &none],
            25.0,
        );
        assert!(m.border_moved < 0.61 && m.border_lost < 0.61, "{m:?}");
        // The control: a corner 100 units off the plane is a moved line.
        let m = measure(
            &split(100.0),
            &original,
            &identity(),
            [&none, &none, &none],
            25.0,
        );
        assert!(m.border_moved > 1.0, "{m:?}");
    }

    fn a_point_s_distance_to_a_triangle() {
        let t = [[0.0, 0.0, 0.0], [10.0, 0.0, 0.0], [0.0, 0.0, 10.0]];
        assert!((to_triangle([1.0, 3.0, 1.0], t) - 3.0).abs() < 1e-12);
        assert!((to_triangle([-3.0, 0.0, -4.0], t) - 5.0).abs() < 1e-12);
        assert!((to_triangle([10.0, 0.0, 10.0], t) - 50f64.sqrt()).abs() < 1e-12);
        assert!((to_triangle([5.0, 0.0, -2.0], t) - 2.0).abs() < 1e-12);
    }

    #[test]
    fn a_sheet_placed_over_the_floor_meets_it_at_its_lift_and_a_moved_foot_is_caught() {
        // L9b: sur1scn1 places its hills 28 cm over the floor. The wall and
        // its remake lifted together meet the relief at the lift; with no
        // lift rule there would be no floor border and nothing to prove.
        let up = |t: Vec<[[f32; 3]; 3]>, by: f32| -> Vec<[[f32; 3]; 3]> {
            t.into_iter()
                .map(|t| t.map(|c| [c[0], c[1] + by, c[2]]))
                .collect()
        };
        let original = up(wall(), 28.0);
        let inputs = sheet_inputs(&original);
        let with_sheets = relief(&inputs);
        let without = relief(&MaskInputs::default());
        let m = measure(
            &up(remade_wall(), 28.0),
            &original,
            &identity(),
            [&with_sheets, &with_sheets, &without],
            25.0,
        );
        assert_eq!(m.lift, 28.0, "{m:?}");
        assert!(m.floor_samples >= 161, "{m:?}");
        assert!(m.gap[0] < 1e-9 && m.border_moved < 1e-9, "{m:?}");
        assert!(m.gap[2] > 1.0, "the control found no gap: {m:?}");
        // The remake's foot nudged 0.4 cm within the band: the gap sees it.
        let nudged: Vec<[[f32; 3]; 3]> = up(remade_wall(), 28.0)
            .into_iter()
            .map(|t| t.map(|c| if c[1] == 28.0 { [c[0], 28.4, c[2]] } else { c }))
            .collect();
        let m = measure(
            &nudged,
            &original,
            &identity(),
            [&with_sheets, &with_sheets, &without],
            25.0,
        );
        assert!((m.gap[0] - 0.4).abs() < 1e-4, "{m:?}");
        // A sheet on the floor has no lift.
        let m = measure(
            &remade_wall(),
            &wall(),
            &identity(),
            [&with_sheets, &with_sheets, &without],
            25.0,
        );
        assert_eq!(m.lift, 0.0);
    }

    #[test]
    fn a_bowl_meets_the_floor_at_its_point_and_a_raised_point_is_caught() {
        // terrain-1: the out maps' crater bowls (T_ACRTZM): a cone from a rim
        // 5.47 m up down to one corner on the floor, no edge on it. Without
        // the point there is no floor border and nothing to prove; with it the
        // point is sampled, kept, and measured against the relief.
        let rim: Vec<[f32; 3]> = (0..8)
            .map(|i| {
                let a = i as f32 * std::f32::consts::FRAC_PI_4;
                [5_000.0 * a.cos(), 547.0, 5_000.0 * a.sin()]
            })
            .collect();
        let cone = |apex: [f32; 3]| -> Vec<[[f32; 3]; 3]> {
            (0..8).map(|i| [rim[i], rim[(i + 1) % 8], apex]).collect()
        };
        let original = cone([120.0, 0.0, 0.0]);
        let inputs = sheet_inputs(&original);
        let with_sheets = relief(&inputs);
        let without = relief(&MaskInputs::default());
        let reliefs = [&with_sheets, &with_sheets, &without];
        let m = measure(&original, &original, &identity(), reliefs, 25.0);
        assert_eq!(m.lift, 0.0, "{m:?}");
        assert_eq!(m.floor_border_m, 0.0, "{m:?}");
        assert!(m.floor_samples >= 2, "the point was not sampled: {m:?}");
        assert!(
            m.gap[0] < 1e-9 && m.border_moved < 1e-9 && m.border_lost < 1e-9,
            "{m:?}"
        );
        assert!(m.gap[2] > 1.0, "the control found no gap: {m:?}");
        // The point raised 30 cm: off the floor, the original's point lost
        // (the nearest border the remake keeps is its rim).
        let m = measure(
            &cone([120.0, 30.0, 0.0]),
            &original,
            &identity(),
            reliefs,
            25.0,
        );
        assert!(m.border_lost > 4_000.0, "{m:?}");
        // The point moved 2 m along the floor: moved and lost.
        let m = measure(
            &cone([320.0, 0.0, 0.0]),
            &original,
            &identity(),
            reliefs,
            25.0,
        );
        assert!((m.border_moved - 200.0).abs() < 1e-3, "{m:?}");
        assert!((m.border_lost - 200.0).abs() < 1e-3, "{m:?}");
        // A sheet with a floor edge takes no point: the wall as before.
        let wall_inputs = sheet_inputs(&wall());
        let wall_relief = relief(&wall_inputs);
        let m = measure(
            &remade_wall(),
            &wall(),
            &identity(),
            [&wall_relief, &wall_relief, &without],
            25.0,
        );
        assert!(m.floor_border_m > 0.0, "{m:?}");
    }

    #[test]
    fn a_zero_width_crack_is_not_border_a_remake_must_keep() {
        // L8: TL1LUTRA's T-junction. A wall whose top edge is one face's
        // and, along it, two collinear edges of a strip laid against it:
        // three open edges, the two sides of a crack nothing covers.
        let mut original = wall();
        let a = [0.0, 2_000.0, -1_000.0];
        let m = [2_000.0, 2_000.0, -1_000.0];
        let b = [4_000.0, 2_000.0, -1_000.0];
        let up = |p: [f32; 3]| [p[0], 2_500.0, -2_000.0];
        original.push([a, up(m), m]);
        original.push([m, up(m), b]);
        original.push([a, up(a), up(m)]);
        original.push([b, up(m), up(b)]);
        let place = |p: [f32; 3]| p.map(f64::from);
        let floor = |p: P3| p[1].abs() <= FLOOR_BAND;
        let edges = border(&original, &place, &floor);
        let cracks = crack_edges(&edges, 25.0, 1.0);
        assert_eq!(cracks.iter().filter(|c| **c).count(), 3, "{edges:?}");
        // The same remake welded shut loses nothing; the wall alone, as
        // its own control, has no crack.
        let mut welded: Vec<[[f32; 3]; 3]> = wall();
        welded.push([a, up(m), b]);
        welded.push([a, up(a), up(m)]);
        welded.push([b, up(m), up(b)]);
        let inputs = sheet_inputs(&original);
        let r = relief(&inputs);
        let measured = measure(&welded, &original, &identity(), [&r, &r, &r], 25.0);
        assert_eq!(measured.cracks, 3);
        assert!(measured.border_lost < 1e-6, "{measured:?}");
        let alone = border(&wall(), &place, &floor);
        assert!(crack_edges(&alone, 25.0, 1.0).iter().all(|c| !c));
    }

    #[test]
    fn a_lifted_or_shortened_border_is_caught() {
        let original = wall();
        let inputs = sheet_inputs(&original);
        let r = relief(&inputs);
        // The foot lifted 3 cm: still on the floor band? No: off it, so the
        // floor border is lost and the original's is uncovered.
        let lifted: Vec<[[f32; 3]; 3]> = remade_wall()
            .into_iter()
            .map(|t| t.map(|c| if c[1] == 0.0 { [c[0], 3.0, c[2]] } else { c }))
            .collect();
        let m = measure(&lifted, &original, &identity(), [&r, &r, &r], 25.0);
        assert!(m.border_lost >= 3.0 - 1e-6, "{m:?}");
        // The foot lifted within the band: the gap sees it.
        let nudged: Vec<[[f32; 3]; 3]> = remade_wall()
            .into_iter()
            .map(|t| t.map(|c| if c[1] == 0.0 { [c[0], 0.4, c[2]] } else { c }))
            .collect();
        let m = measure(&nudged, &original, &identity(), [&r, &r, &r], 25.0);
        assert!((m.gap[0] - 0.4).abs() < 1e-6, "{m:?}");
        // Half the wall dropped: the original's border is not covered.
        let half: Vec<[[f32; 3]; 3]> = remade_wall().into_iter().take(8).collect();
        let m = measure(&half, &original, &identity(), [&r, &r, &r], 25.0);
        assert!(m.border_lost >= 1_000.0, "{m:?}");
    }

    #[test]
    fn the_top_is_the_highest_triangle_over_a_point_with_its_slope() {
        // The wall leans back from z = 0 to z = -1,000 rising 2,000: over
        // z = -500 it stands 1,000 up, at atan(2) from level.
        let (y, slope) = top_at(&wall(), &identity(), 2_000.0, -500.0).expect("over the wall");
        assert!((y - 1_000.0).abs() < 1e-6, "{y}");
        assert!((slope - 2.0f64.atan().to_degrees()).abs() < 1e-6, "{slope}");
        // A floor under it is lower, so the wall stays the top.
        let mut both = wall();
        both.push([
            [0.0, 0.0, 0.0],
            [4_000.0, 0.0, -2_000.0],
            [4_000.0, 0.0, 0.0],
        ]);
        assert_eq!(
            top_at(&both, &identity(), 3_000.0, -500.0).map(|t| t.0),
            Some(1_000.0)
        );
        // Off the footprint: nothing.
        assert_eq!(top_at(&wall(), &identity(), 2_000.0, 500.0), None);
        // Placed: moved 500 along x, the same top 500 further on.
        let mut p = identity();
        p.world.rows[0][3] = 500.0;
        let (moved, _) = top_at(&wall(), &p, 2_500.0, -500.0).expect("placed");
        assert!((moved - 1_000.0).abs() < 1e-6);
    }

    #[test]
    fn the_top_index_answers_as_top_at_does() {
        let mut p = identity();
        p.world.rows[0][3] = 500.0;
        p.scale = [1.0, 5.0, 1.0];
        let soup = remade_wall();
        let index = TopIndex::new(&soup, &p);
        let mut over = 0;
        for i in 0..60 {
            for j in 0..30 {
                let (x, z) = (-300.0 + f64::from(i) * 97.0, 250.0 - f64::from(j) * 53.0);
                let want = top_at(&soup, &p, x, z);
                assert_eq!(index.top(x, z), want, "at {x}, {z}");
                over += usize::from(want.is_some());
            }
        }
        assert!(
            over > 100,
            "the control: most samples lie over the wall ({over})"
        );
    }

    #[test]
    fn a_sheet_left_the_originals_stands_as_a_structure_and_a_remade_one_does_not() {
        let left: HashSet<i16> = [7].into_iter().collect();
        for kind in STANDING_KINDS {
            assert!(stands_as_structure(kind, 3, &left), "kind {kind}");
        }
        assert!(
            stands_as_structure(SHEET_KIND, 7, &left),
            "a sheet left alone"
        );
        assert!(!stands_as_structure(SHEET_KIND, 3, &left), "a remade sheet");
        assert!(!stands_as_structure(4, 7, &left), "a decoration never");
    }

    #[test]
    fn a_point_on_an_open_edge_has_the_same_top_after_the_edge_is_split() {
        // L9b: an open edge from (0, 0) to (30,000.3, 70,001.7) in plan, its
        // triangle rising 450 m away from it; a point on the edge by
        // arithmetic that need not land on it exactly, against the triangle
        // and against the two halves the detail pass splits it into.
        let a = [0.0f32, 45_000.0, 0.0];
        let b = [30_000.3f32, 45_600.0, 70_001.7];
        let c = [-20_000.0f32, 46_000.0, 30_000.0];
        let m = [
            (a[0] + b[0]) / 2.0,
            (a[1] + b[1]) / 2.0,
            (a[2] + b[2]) / 2.0,
        ];
        let whole = vec![[a, b, c]];
        let halves = vec![[a, m, c], [m, b, c]];
        for k in 1..50 {
            let t = f64::from(k) / 50.0;
            let x = f64::from(a[0]) + (f64::from(b[0]) - f64::from(a[0])) * t;
            let z = f64::from(a[2]) + (f64::from(b[2]) - f64::from(a[2])) * t;
            let before = top_at(&whole, &identity(), x, z);
            let after = top_at(&halves, &identity(), x, z);
            assert!(
                before.is_some() && after.is_some(),
                "t {t}: {before:?} {after:?}"
            );
            assert!((before.unwrap().0 - after.unwrap().0).abs() < 0.01, "t {t}");
        }
        // Off the edge by a millimetre: off the triangle.
        assert!(top_at(&whole, &identity(), 0.0, -0.1).is_none());
    }

    /// **L10: a border split 300,000 units out**, where a stored corner is
    /// rounded by up to 0.02 units: the remake's two halves, their midpoint
    /// a little off the original's line as an `f32` stores it. Every point
    /// of the original's line finds the remake's ground ([`ON_EDGE`]); the
    /// control, the old 1e-4, misses some.
    #[test]
    fn a_point_on_a_border_split_far_out_has_remade_ground() {
        let a = [298_713.3f32, 0.0, -101_433.7];
        let b = [301_177.9f32, 0.0, -97_018.1];
        let c = [305_000.0f32, 2_000.0, -104_000.0];
        let m = [
            (f64::from(a[0]) / 2.0 + f64::from(b[0]) / 2.0 + 0.013) as f32,
            0.0f32,
            (f64::from(a[2]) / 2.0 + f64::from(b[2]) / 2.0 - 0.011) as f32,
        ];
        let halves = vec![[a, m, c], [m, b, c]];
        let on_line = |t: f64| {
            (
                f64::from(a[0]) + (f64::from(b[0]) - f64::from(a[0])) * t,
                f64::from(a[2]) + (f64::from(b[2]) - f64::from(a[2])) * t,
            )
        };
        let mut missed_old = 0;
        for k in 1..200 {
            let (x, z) = on_line(f64::from(k) / 200.0);
            assert!(top_at(&halves, &identity(), x, z).is_some(), "k {k}");
            let plan =
                halves[if k < 100 { 0 } else { 1 }].map(|q| [f64::from(q[0]), f64::from(q[2])]);
            missed_old += usize::from(outside_triangle([x, z], plan) > 1.0e-4);
        }
        assert!(
            missed_old > 0,
            "the control: 1e-4 misses points of the line"
        );
    }

    #[test]
    fn a_sheets_footprint_is_its_own_triangles_not_their_hull() {
        // Two triangles meeting at a corner, like a bend in a valley floor:
        // the hull covers the notch between them; the sheet does not.
        let plan = [
            [0.0, 0.0],
            [2_000.0, 0.0],
            [0.0, 2_000.0],
            [2_000.0, 0.0],
            [4_000.0, 0.0],
            [4_000.0, 2_000.0],
        ];
        let s = sheet_samples(&plan);
        let notch = [2_000.0, 1_500.0];
        let near = |q: [f64; 2]| (q[0] - notch[0]).hypot(q[1] - notch[1]) < 300.0;
        assert!(!s.iter().any(|q| near(*q)), "a sample in the notch");
        assert!(
            polygon_samples(&hull(&plan), FOOTING_STEP)
                .iter()
                .any(|q| near(*q))
        );
        // The shared corner is sampled once.
        assert_eq!(s.iter().filter(|q| **q == [2_000.0, 0.0]).count(), 1);
    }

    #[test]
    fn a_footprint_is_its_hull_sampled_outline_and_inside() {
        // An L of points: the hull is its bounding square's three corners
        // and the L's outer corner.
        let points = [
            [0.0, 0.0],
            [1_000.0, 0.0],
            [0.0, 1_000.0],
            [100.0, 100.0],
            [500.0, 0.0],
        ];
        let h = hull(&points);
        assert_eq!(h, vec![[0.0, 0.0], [1_000.0, 0.0], [0.0, 1_000.0]]);
        let s = polygon_samples(&h, 200.0);
        // Every sample lies on or inside the triangle, none further apart
        // than the step along the outline, and the grid fills it.
        assert!(
            s.iter()
                .all(|q| q[0] >= -1e-9 && q[1] >= -1e-9 && q[0] + q[1] <= 1_000.0 + 1e-9)
        );
        assert!(s.contains(&[200.0, 200.0]) && s.contains(&[400.0, 400.0]));
        assert!(!s.contains(&[600.0, 600.0]), "outside the hull");
        // Two points, a line: its samples only.
        assert_eq!(hull(&[[0.0, 0.0], [0.0, 0.0], [400.0, 0.0]]).len(), 2);
    }

    #[test]
    fn a_sheet_sunk_through_the_floor_keeps_the_line_the_floor_crosses() {
        // The wall sunk 5 m: the floor crosses it 5 m up its face, at
        // z = -250, along no edge of the original.
        let mut sunk = identity();
        sunk.world.rows[1][3] = -500.0;
        let place = |c: [f32; 3]| sunk.place(c);
        let lines = crossings(&wall(), &place);
        assert_eq!(lines.len(), 2, "{lines:?}");
        assert!(
            lines.iter().all(|e| e
                .ends
                .iter()
                .all(|q| q[1] == 0.0 && (q[2] + 250.0).abs() < 1e-6)),
            "{lines:?}"
        );
        // On the floor, as placed unsunk, it crosses nothing.
        assert!(crossings(&wall(), &|c: [f32; 3]| identity().place(c)).is_empty());
        // A remake cut along that line keeps it ...
        let [a, b, c, d] = [
            [0.0, 0.0, 0.0],
            [4_000.0, 0.0, 0.0],
            [4_000.0, 2_000.0, -1_000.0],
            [0.0, 2_000.0, -1_000.0],
        ];
        let cut = |back: f32| {
            let m1 = [0.0, 500.0, -250.0 - back];
            let m2 = [4_000.0, 500.0, -250.0 - back];
            vec![[a, b, m2], [a, m2, m1], [m1, m2, c], [m1, c, d]]
        };
        let r = relief(&sheet_inputs(&wall()));
        let kept = measure(&cut(0.0), &wall(), &sunk, [&r, &r, &r], 25.0);
        assert!(
            kept.border_moved < 1e-3 && kept.border_lost < 1e-3,
            "{kept:?}"
        );
        // ... and one whose floor line is carved 1 m back has moved it.
        let moved = measure(&cut(100.0), &wall(), &sunk, [&r, &r, &r], 25.0);
        assert!((moved.border_moved - 100.0).abs() < 1.0, "{moved:?}");
    }

    #[test]
    fn a_sheet_under_the_floor_may_lie_as_low_as_its_original() {
        // The wall's foot dug 300 under the floor, original and remake alike.
        let sunk = |t: [[f32; 3]; 3]| t.map(|c| if c[1] == 0.0 { [c[0], -300.0, c[2]] } else { c });
        let original: Vec<[[f32; 3]; 3]> = wall().into_iter().map(sunk).collect();
        let remade: Vec<[[f32; 3]; 3]> = remade_wall().into_iter().map(sunk).collect();
        let inputs = sheet_inputs(&wall());
        let r = relief(&inputs);
        let m = measure(&remade, &original, &identity(), [&r, &r, &r], 25.0);
        assert!(
            (m.lowest + 300.0).abs() < 1e-6 && (m.original_lowest + 300.0).abs() < 1e-6,
            "{m:?}"
        );
        // A remake lower than its original is still caught.
        let deeper: Vec<[[f32; 3]; 3]> = remade
            .iter()
            .map(|t| {
                t.map(|c| {
                    if c[1] == -300.0 {
                        [c[0], -400.0, c[2]]
                    } else {
                        c
                    }
                })
            })
            .collect();
        let m = measure(&deeper, &original, &identity(), [&r, &r, &r], 25.0);
        assert!(m.lowest < m.original_lowest.min(0.0) - 1.0, "{m:?}");
    }

    /// A tent over a square 40 m a side: four faces from its foot up to an
    /// apex 10 m over its middle, the foot `inset` inside the square all
    /// round at height `foot`.
    fn tent(inset: f32, foot: f32) -> Vec<[[f32; 3]; 3]> {
        let (lo, hi) = (inset, 4_000.0 - inset);
        let c = [
            [lo, foot, lo],
            [hi, foot, lo],
            [hi, foot, hi],
            [lo, foot, hi],
        ];
        let apex = [2_000.0, 1_000.0, 2_000.0];
        (0..4).map(|i| [c[i], c[(i + 1) % 4], apex]).collect()
    }

    /// The defaults in archive units: a centimetre, 5 cm outside, 60 cm
    /// under.
    const LIMITS: OutlineLimits = OutlineLimits {
        step: 25.0,
        tolerance: 1.0,
        outside: 5.0,
        bury: 60.0,
        join: 1.0,
    };

    /// A new outline measured where the sheets' masks are `footprints`,
    /// among `others`' borders (each another sheet); the control is the
    /// relief with no masks.
    fn outline_among(
        remade: &[[[f32; 3]; 3]],
        original: &[[[f32; 3]; 3]],
        footprints: &[&[[[f32; 3]; 3]]],
        others: &[&[[[f32; 3]; 3]]],
    ) -> Outline {
        outline_beyond(remade, original, footprints, others, &[])
    }

    /// As [`outline_among`], the package naming `beyond` (archive units,
    /// model space) where its back may dive under the ground.
    fn outline_beyond(
        remade: &[[[f32; 3]; 3]],
        original: &[[[f32; 3]; 3]],
        footprints: &[&[[[f32; 3]; 3]]],
        others: &[&[[[f32; 3]; 3]]],
        beyond: &[Vec<[f64; 2]>],
    ) -> Outline {
        let mut inputs = MaskInputs::default();
        for footprint in footprints {
            inputs.sheets.extend(sheet_inputs(footprint).sheets);
        }
        let ground = relief(&inputs);
        let without = relief(&MaskInputs::default());
        let at = identity();
        let mut segments: Vec<([P3; 2], usize)> = open_border(remade, &at)
            .into_iter()
            .map(|e| (e.ends, 0))
            .collect();
        for (i, other) in others.iter().enumerate() {
            segments.extend(open_border(other, &at).into_iter().map(|e| (e.ends, i + 1)));
        }
        measure_outline(
            remade,
            original,
            &at,
            0,
            &OutlineScene {
                reliefs: [&ground, &ground, &without, &without],
                sheets: &PlanIndex::new(&inputs.sheets),
                borders: &BorderIndex::new(&segments),
                beyond,
            },
            &LIMITS,
        )
    }

    /// A tableland over the tent's 40 m square: its face rises from a foot
    /// 2 m inside the square's near side (x 2 m, 28 cm under the floor) to a
    /// top 10 m up from x 6 m; the top runs on past the square to x 70 m and
    /// its back falls to `back` (archive units) at x 76 m; its sides come
    /// down to the foot's 28 cm under the floor while inside the square
    /// (x under 38 m) and to `back` past it. A height field on a 2 m grid.
    fn tableland(back: f32) -> Vec<[[f32; 3]; 3]> {
        let h = |x: f32, z: f32| {
            let side_low = if x < 3_800.0 { -28.0 } else { back };
            let d = (z - 200.0).min(3_800.0 - z);
            let front = -28.0 + (x - 200.0) / 400.0 * 1_028.0;
            let rear = 1_000.0 + (x - 7_000.0) / 600.0 * (back - 1_000.0);
            let side = side_low + d / 400.0 * (1_000.0 - side_low);
            front.min(rear).min(side).min(1_000.0)
        };
        let xs: Vec<f32> = (0..=37).map(|i| 200.0 + 200.0 * i as f32).collect();
        let zs: Vec<f32> = (0..=18).map(|j| 200.0 + 200.0 * j as f32).collect();
        let p = |x: f32, z: f32| [x, h(x, z), z];
        let mut out = Vec::new();
        for w in xs.windows(2) {
            for v in zs.windows(2) {
                let (a, b, c, d) = (p(w[0], v[0]), p(w[1], v[0]), p(w[1], v[1]), p(w[0], v[1]));
                out.push([a, c, b]);
                out.push([a, d, c]);
            }
        }
        out
    }

    #[test]
    fn a_pit_the_original_digs_may_be_made_anew_as_deep_and_no_deeper() {
        // The tent turned over: its border on the floor, its middle `depth`
        // under it (lut1scn1's big rings, 4.04 m under their floor).
        let pit = |depth: f32| -> Vec<[[f32; 3]; 3]> {
            tent(0.0, 0.0)
                .into_iter()
                .map(|t| t.map(|c| if c[1] > 0.0 { [c[0], -depth, c[2]] } else { c }))
                .collect()
        };
        let original = pit(404.0);
        // As deep as the original's: no fault, though far under `--bury`.
        let n = outline_among(&pit(404.0), &original, &[&original], &[]);
        assert!(n.faults(&LIMITS, true).is_empty(), "{n:?}");
        assert_eq!((n.sunk, n.original_sunk), (404.0, 404.0), "{n:?}");
        // Shallower too.
        let n = outline_among(&pit(250.0), &original, &[&original], &[]);
        assert!(n.faults(&LIMITS, true).is_empty(), "{n:?}");
        // Deeper than the original digs: sunk.
        let n = outline_among(&pit(420.0), &original, &[&original], &[]);
        assert_eq!(n.faults(&LIMITS, true), vec!["sunk"], "{n:?}");
        // And where the original digs no pit, the old limit stands.
        let no_pit = tent(0.0, 0.0);
        let n = outline_among(&pit(100.0), &no_pit, &[&no_pit], &[]);
        assert_eq!(n.original_sunk, 0.0, "{n:?}");
        assert_eq!(n.faults(&LIMITS, true), vec!["sunk"], "{n:?}");
        let n = outline_among(&pit(50.0), &no_pit, &[&no_pit], &[]);
        assert!(n.faults(&LIMITS, true).is_empty(), "{n:?}");
    }

    #[test]
    fn a_back_that_dives_under_the_ground_passes_only_in_its_beyond_region() {
        let original = tent(0.0, 0.0);
        let remade = tableland(-30_000.0);
        // Without a region: the top stands outside the footprint, the back's
        // border neither seated nor joined, its corners sunk.
        let n = outline_among(&remade, &original, &[&original], &[]);
        assert_eq!(
            n.faults(&LIMITS, true),
            vec![
                "outside the footprints",
                "border neither seated nor joined",
                "sunk"
            ],
            "{n:?}"
        );
        // The region behind the face (from x 35 m on, before the sides
        // begin to dive at 36 m): the face and its foot judged as before,
        // the back dived.
        let behind = vec![vec![
            [3_500.0, -1_000.0],
            [9_000.0, -1_000.0],
            [9_000.0, 5_000.0],
            [3_500.0, 5_000.0],
        ]];
        let n = outline_beyond(&remade, &original, &[&original], &[], &behind);
        assert!(n.faults(&LIMITS, true).is_empty(), "{n:?}");
        assert!(n.dived_samples > 0 && n.dived > 0.0, "{n:?}");
        assert!(
            n.grounded > 0 && n.seated > 0.0,
            "the foot inside the square is seated: {n:?}"
        );
        assert_eq!((n.outside, n.sunk), (0.0, 28.0), "{n:?}");
        assert!(n.dived_deepest > 20_000.0, "{n:?}");
        // A region that leaves the far side of the square out: the samples
        // there (x 36 to 41 m) dive deeper than a foot may, and fail.
        let short = vec![vec![
            [4_100.0, -1_000.0],
            [9_000.0, -1_000.0],
            [9_000.0, 5_000.0],
            [4_100.0, 5_000.0],
        ]];
        let n = outline_beyond(&remade, &original, &[&original], &[], &short);
        assert!(
            n.faults(&LIMITS, true)
                .contains(&"border neither seated nor joined"),
            "{n:?}"
        );
        // A back that stands over the ground fails in the region too.
        let n = outline_beyond(&tableland(30_000.0), &original, &[&original], &[], &behind);
        assert!(
            n.faults(&LIMITS, true)
                .contains(&"border neither seated nor joined"),
            "{n:?}"
        );
        // And a region read from remake.json in metres.
        assert!(inside_any(&behind, [5_000.0, 2_000.0]));
        assert!(!inside_any(&behind, [2_000.0, 2_000.0]));
    }

    #[test]
    fn a_packages_beyond_is_read_in_metres_from_its_remake_json() {
        let dir = std::env::temp_dir().join(format!("wsc-beyond-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        assert!(
            beyond_of(&dir).unwrap().is_empty(),
            "no remake.json: no region"
        );
        std::fs::write(
            dir.join("remake.json"),
            r#"{"beyond": [[[1, 2], [3, 2], [3, 5]]]}"#,
        )
        .unwrap();
        assert_eq!(
            beyond_of(&dir).unwrap(),
            vec![vec![[100.0, 200.0], [300.0, 200.0], [300.0, 500.0]]]
        );
        std::fs::write(dir.join("remake.json"), r#"{"beyond": [[[1, 2], [3, 2]]]}"#).unwrap();
        assert!(beyond_of(&dir).is_err(), "two points are no polygon");
        std::fs::write(dir.join("remake.json"), r#"{"only_scenes": ["mcc3scn1"]}"#).unwrap();
        assert!(beyond_of(&dir).unwrap().is_empty());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_border_point_is_seated_from_the_tolerance_over_the_ground_to_the_limit_under_it() {
        assert!(seated([0.0, 0.0], 1.0, 60.0));
        assert!(seated([28.0, 28.0], 1.0, 60.0));
        assert!(seated([-1.0, 60.0], 1.0, 60.0));
        // Over the ground past the tolerance at one strength: a gap under it.
        assert!(!seated([0.0, -1.5], 1.0, 60.0));
        // Buried past the limit at one strength.
        assert!(!seated([61.0, 10.0], 1.0, 60.0));
        assert_eq!(seat_miss([28.0, 28.0], 60.0), 0.0);
        assert_eq!(seat_miss([-3.0, 0.0], 60.0), 3.0);
        assert_eq!(seat_miss([80.0, 20.0], 60.0), 20.0);
    }

    #[test]
    fn a_new_outline_inside_the_footprint_and_buried_is_seated_and_the_control_moves_the_ground() {
        // Terrain made anew: the foot 2 m inside the original's all round
        // and 28 cm under the floor, as a block cut for a scene that places
        // it lower stands in one that does not.
        let original = tent(0.0, 0.0);
        let remade = tent(200.0, -28.0);
        let n = outline_among(&remade, &original, &[&original], &[]);
        assert!((n.border - 4.0 * 3_600.0).abs() < 1e-6, "{n:?}");
        assert!(n.samples == n.grounded && n.failing_samples == 0, "{n:?}");
        assert!(
            (n.seated - n.border).abs() < 1e-6 && n.joined == 0.0,
            "{n:?}"
        );
        assert_eq!(n.bury, [28.0, 28.0], "{n:?}");
        assert_eq!((n.outside, n.sunk), (0.0, 28.0), "{n:?}");
        assert_eq!((n.highest, n.original_highest), (1_000.0, 1_000.0));
        assert!(n.faults(&LIMITS, true).is_empty(), "{n:?}");
        // The control: with no sheet masks the ground under the foot moves.
        assert!(n.control[0] > 1.0, "the control found nothing: {n:?}");
        // The old rule's measures say nothing of it: its border has moved.
        let ground = relief(&sheet_inputs(&original));
        let m = measure(&remade, &original, &identity(), [&ground; 3], 25.0);
        assert!(m.border_moved > 199.0 && m.border_lost > 199.0, "{m:?}");
        // Measured against the masked relief itself, the control finds
        // nothing, and the run would be refused as vacuous.
        let at = identity();
        let own: Vec<([P3; 2], usize)> = open_border(&remade, &at)
            .into_iter()
            .map(|e| (e.ends, 0))
            .collect();
        let same = measure_outline(
            &remade,
            &original,
            &at,
            0,
            &OutlineScene {
                reliefs: [&ground; 4],
                sheets: &PlanIndex::new(&sheet_inputs(&original).sheets),
                borders: &BorderIndex::new(&own),
                beyond: &[],
            },
            &LIMITS,
        );
        assert_eq!(same.control, [0.0, 0.0], "{same:?}");
    }

    #[test]
    fn a_new_outline_outside_every_footprint_is_caught_and_a_neighbours_footprint_holds_it() {
        let original = tent(0.0, 0.0);
        // One side of the foot pushed 1 m past the original's footprint.
        let pushed: Vec<[[f32; 3]; 3]> = tent(200.0, -28.0)
            .into_iter()
            .map(|t| {
                t.map(|c| {
                    if c[0] > 3_000.0 {
                        [4_100.0, c[1], c[2]]
                    } else {
                        c
                    }
                })
            })
            .collect();
        let n = outline_among(&pushed, &original, &[&original], &[]);
        assert!((n.outside - 100.0).abs() < 1e-6, "{n:?}");
        assert!(
            n.faults(&LIMITS, true).contains(&"outside the footprints"),
            "{n:?}"
        );
        // A neighbour's footprint beside it: the ground is flat there too,
        // and a sheet cut from one mesh with its neighbour may reach in.
        let neighbour: Vec<[[f32; 3]; 3]> = original
            .iter()
            .map(|t| t.map(|c| [c[0] + 4_000.0, c[1], c[2]]))
            .collect();
        let n = outline_among(&pushed, &original, &[&original, &neighbour], &[]);
        assert_eq!(n.outside, 0.0, "{n:?}");
        assert!(n.faults(&LIMITS, true).is_empty(), "{n:?}");
        // A corner over the ground outside counts as the border does: the
        // foot inside, the peak leaning 5 m out past the footprint.
        let leaning: Vec<[[f32; 3]; 3]> = tent(200.0, -28.0)
            .into_iter()
            .map(|t| {
                t.map(|c| {
                    if c[1] > 0.0 {
                        [4_500.0, 200_000.0, c[2]]
                    } else {
                        c
                    }
                })
            })
            .collect();
        let n = outline_among(&leaning, &original, &[&original], &[]);
        assert!((n.outside - 500.0).abs() < 1e-6, "{n:?}");
        assert_eq!(
            n.faults(&LIMITS, true),
            vec!["outside the footprints"],
            "{n:?}"
        );
    }

    #[test]
    fn a_foot_buried_too_deep_or_standing_over_the_ground_is_caught() {
        let original = tent(0.0, 0.0);
        let among = |remade: &[[[f32; 3]; 3]]| outline_among(remade, &original, &[&original], &[]);
        // 80 cm under: every sample too deep, and the corners sunk.
        let n = among(&tent(200.0, -80.0));
        assert_eq!(n.failing_samples, n.samples, "{n:?}");
        assert!((n.failing - n.border).abs() < 1e-6, "{n:?}");
        assert_eq!(
            n.faults(&LIMITS, true),
            vec!["border neither seated nor joined", "sunk"]
        );
        let worst = n.worst.expect("a worst sample");
        assert_eq!((worst.bury, worst.nearest), ([80.0, 80.0], None));
        assert_eq!(worst.short, 20.0);
        // At the limit it is seated, and nothing is sunk.
        let n = among(&tent(200.0, -60.0));
        assert!(n.faults(&LIMITS, true).is_empty(), "{n:?}");
        // 3 cm over the ground: a gap under the edge.
        let n = among(&tent(200.0, 3.0));
        assert_eq!(
            n.faults(&LIMITS, true),
            vec!["border neither seated nor joined"]
        );
        let worst = n.worst.expect("a worst sample");
        assert_eq!((worst.at[1], worst.bury), (3.0, [-3.0, -3.0]));
        // Half a centimetre over it is within the tolerance.
        let n = among(&tent(200.0, 0.5));
        assert!(n.faults(&LIMITS, true).is_empty(), "{n:?}");
        assert_eq!(n.bury, [-0.5, -0.5]);
        // A pit: the foot seated, the middle a metre under the ground.
        let pit: Vec<[[f32; 3]; 3]> = tent(200.0, -28.0)
            .into_iter()
            .map(|t| t.map(|c| if c[1] > 0.0 { [c[0], -100.0, c[2]] } else { c }))
            .collect();
        let n = among(&pit);
        assert_eq!(n.failing_samples, 0, "{n:?}");
        assert_eq!(n.sunk, 100.0);
        assert_eq!(n.faults(&LIMITS, true), vec!["sunk"]);
        // No border at all where one is required.
        let n = among(&[]);
        assert_eq!(n.faults(&LIMITS, true), vec!["no border"]);
        assert!(n.faults(&LIMITS, false).is_empty());
    }

    #[test]
    fn a_seam_is_joined_to_the_neighbours_border_and_an_open_one_is_caught() {
        // The tent cut in two along a new seam over its peak, as a crater's
        // rim and bowl or a range's pieces are: each half's seam is open
        // border high over the ground.
        let original = tent(0.0, 0.0);
        let whole = tent(200.0, -28.0);
        let (a, b) = (&whole[..2], &whole[2..]);
        let seam = distance([200.0, -28.0, 200.0], [2_000.0, 1_000.0, 2_000.0]);
        let n = outline_among(a, &original, &[&original], &[b]);
        assert_eq!(n.failing_samples, 0, "{n:?}");
        assert!(n.faults(&LIMITS, true).is_empty(), "{n:?}");
        // Both seams, and the two foot samples at their ends.
        assert!(
            n.joined > 2.0 * seam && n.joined < 2.0 * seam + 60.0,
            "{n:?}"
        );
        assert!((n.joined + n.seated - n.border).abs() < 1e-6, "{n:?}");
        assert_eq!(n.joined_with.keys().copied().collect::<Vec<_>>(), vec![1]);
        assert!(n.join_worst < 1e-9, "{n:?}");
        // The control: alone, its seam is neither in the ground nor on a
        // neighbour, worst at the peak, with no other sheet to be near.
        let n = outline_among(a, &original, &[&original], &[]);
        assert!(n.failing > 2.0 * seam - 400.0, "{n:?}");
        assert_eq!(
            n.faults(&LIMITS, true),
            vec!["border neither seated nor joined"]
        );
        let worst = n.worst.expect("a worst sample");
        assert_eq!((worst.at[1], worst.nearest), (1_000.0, None));
        // The neighbour's peak half a centimetre off: joined, and the run
        // says how nearly not.
        let shifted = |by: f32| -> Vec<[[f32; 3]; 3]> {
            b.iter()
                .map(|t| {
                    t.map(|c| {
                        if c[1] > 0.0 {
                            [c[0] + by, c[1], c[2]]
                        } else {
                            c
                        }
                    })
                })
                .collect()
        };
        let n = outline_among(a, &original, &[&original], &[&shifted(0.5)]);
        assert_eq!(n.failing_samples, 0, "{n:?}");
        assert!(n.join_worst > 0.3 && n.join_worst <= 0.5, "{n:?}");
        // 30 cm off: the seam gapes, and the worst sample names how far the
        // neighbour's border is.
        let n = outline_among(a, &original, &[&original], &[&shifted(30.0)]);
        assert!(n.failing_samples > 0, "{n:?}");
        let worst = n.worst.expect("a worst sample");
        let (off, sheet) = worst.nearest.expect("the neighbour's border");
        assert!(off > 15.0 && off <= 30.0 && sheet == 1, "{worst:?}");
        assert_eq!(worst.short, off);
    }

    #[test]
    fn a_point_outside_every_footprint_is_measured_and_a_face_on_edge_covers_nothing() {
        let near = [[0.0, 0.0], [1_000.0, 0.0], [0.0, 1_000.0]];
        let far = [[90_000.0, 0.0], [91_000.0, 0.0], [90_000.0, 1_000.0]];
        let index = PlanIndex::new(&[near, far]);
        assert_eq!(index.outside([100.0, 100.0]), 0.0);
        assert_eq!(index.outside([90_100.0, 100.0]), 0.0);
        assert!((index.outside([500.0, -30.0]) - 30.0).abs() < 1e-12);
        // Past the cells round it: by every triangle, the nearer of the two.
        assert!((index.outside([70_000.0, 0.0]) - 20_000.0).abs() < 1e-9);
        // A triangle of no area has no inside to be outside of: alone,
        // `outside_triangle` reads every point as on it (the control).
        let point = [[50.0, 50.0]; 3];
        assert_eq!(outside_triangle([7_000.0, -3_000.0], point), 0.0);
        let index = PlanIndex::new(&[near, point]);
        assert!((index.outside([500.0, -30.0]) - 30.0).abs() < 1e-12);
        assert_eq!(
            PlanIndex::new(&[point]).outside([50.0, 50.0]),
            f64::INFINITY
        );
    }

    #[test]
    fn the_nearest_other_border_leaves_out_the_sheets_own() {
        let own = ([[0.0, 0.0, 0.0], [100.0, 0.0, 0.0]], 0);
        let other = ([[0.0, 5.0, 0.0], [100.0, 5.0, 0.0]], 1);
        // A long edge, held in pieces: 300 m, its middle far from its ends.
        let long = ([[0.0, 0.0, 9_000.0], [30_000.0, 0.0, 9_000.0]], 2);
        let index = BorderIndex::new(&[own, other, long]);
        assert_eq!(index.nearest_other([50.0, 0.0, 0.0], 0), Some((5.0, 1)));
        assert_eq!(index.nearest_other([50.0, 0.0, 0.0], 1), Some((0.0, 0)));
        assert_eq!(
            index.nearest_other([15_000.0, 3.0, 9_004.0], 0),
            Some((5.0, 2))
        );
        // Past the reach nothing answers, and a visit to every one does.
        let p = [15_000.0, 0.0, 4_000.0];
        assert_eq!(index.nearest_other(p, 0), None);
        assert_eq!(index.nearest_other_anywhere(p, 0), Some((5_000.0, 2)));
        // With no other sheet there is none anywhere.
        let alone = BorderIndex::new(&[own]);
        assert_eq!(alone.nearest_other_anywhere([50.0, 0.0, 0.0], 0), None);
    }

    fn a_remake_inside_its_original_covers_that_share_of_the_footprint() {
        let original = tent(0.0, 0.0);
        assert_eq!(footprint_share(&original, &original), Some(1.0));
        // 36 m of 40 each way: 81%, to the grid's grain.
        let share = footprint_share(&original, &tent(200.0, -28.0)).expect("a footprint");
        assert!((share - 0.81).abs() < 0.02, "{share}");
        assert_eq!(footprint_share(&[], &original), None);
    }

    #[test]
    fn an_edge_inside_a_new_foot_at_the_lift_level_is_no_border_of_a_mesh_made_anew() {
        // The original placed 10 cm over the floor, as out1scn1 places
        // TLAMTNJC. Made anew, its foot is buried 28 cm and rises gently
        // through a ring of corners snapped to whole centimetres, which
        // happens to stand at exactly 10 cm: the original's lift.
        let original: Vec<[[f32; 3]; 3]> = tent(0.0, 0.0)
            .into_iter()
            .map(|t| t.map(|c| [c[0], c[1] + 10.0, c[2]]))
            .collect();
        let ring = |inset: f32, y: f32| {
            let (lo, hi) = (inset, 4_000.0 - inset);
            [[lo, y, lo], [hi, y, lo], [hi, y, hi], [lo, y, hi]]
        };
        let (foot, inner) = (ring(200.0, -28.0), ring(400.0, 10.0));
        let apex = [2_000.0, 1_010.0, 2_000.0];
        let mut remade = Vec::new();
        for i in 0..4 {
            let j = (i + 1) % 4;
            remade.push([foot[i], foot[j], inner[j]]);
            remade.push([foot[i], inner[j], inner[i]]);
            remade.push([inner[i], inner[j], apex]);
        }
        let at = identity();
        let lift = lift_of(&original, &at);
        assert_eq!(lift, 10.0);
        // The original rule takes the ring for floor edges ...
        let by_the_floor = placed_border(&remade, &at, lift);
        assert_eq!(by_the_floor.len(), 8, "{by_the_floor:?}");
        assert_eq!(by_the_floor.iter().filter(|e| e.floor).count(), 4);
        let ground = relief(&sheet_inputs(&original));
        // (and measures the ring's 128 m as floor border, with the line
        // where the floor plane crosses the buried foot).
        let m = measure(&remade, &original, &at, [&ground; 3], 25.0);
        assert!(m.floor_border_m >= 4.0 * 3_200.0, "{m:?}");
        // ... and a mesh made anew has its open edges alone, the buried foot.
        let open = open_border(&remade, &at);
        assert_eq!(open.len(), 4, "{open:?}");
        assert!(
            open.iter()
                .all(|e| !e.floor && e.ends.iter().all(|c| c[1] == -28.0)),
            "{open:?}"
        );
        let n = outline_among(&remade, &original, &[&original], &[]);
        assert!((n.border - 4.0 * 3_600.0).abs() < 1e-6, "{n:?}");
        assert_eq!((n.failing_samples, n.bury), (0, [28.0, 28.0]), "{n:?}");
        assert!(n.faults(&LIMITS, true).is_empty(), "{n:?}");
        // The control: judged by the ring as well, it would stand 10 cm
        // over the ground along all of it.
        assert!(!seated([-10.0, -10.0], LIMITS.tolerance, LIMITS.bury));
    }

    #[test]
    fn a_structure_over_a_filled_opening_may_stand_on_ground_made_up_to_its_lowest_corner() {
        // mou1scn1's shaft under the HPG station: nothing of the sheet under
        // the station but the shell's base at the floor, the station's lowest
        // corner 465.31 m up. The remake fills the opening with a pit floored
        // at that corner and names the plan `filled`.
        let flat = |y: f32| -> Vec<[[f32; 3]; 3]> {
            let c = [
                [0.0, y, 0.0],
                [4_000.0, y, 0.0],
                [4_000.0, y, 4_000.0],
                [0.0, y, 4_000.0],
            ];
            vec![[c[0], c[1], c[2]], [c[0], c[2], c[3]]]
        };
        let original = flat(0.0);
        let ground = relief(&sheet_inputs(&original));
        let samples = polygon_samples(
            &[
                [1_000.0, 1_000.0],
                [1_400.0, 1_000.0],
                [1_400.0, 1_400.0],
                [1_000.0, 1_400.0],
            ],
            200.0,
        );
        let corner = 46_531.0;
        let at = identity();
        let was = TopIndex::new(&original, &at);
        let rise = |remade: &[[[f32; 3]; 3]], filled: &[Vec<[f64; 2]>]| {
            let is = TopIndex::new(remade, &at);
            structure_rise(
                &samples,
                corner,
                &was,
                &was,
                &is,
                [&ground, &ground],
                filled,
            )
            .expect("over the sheet")
            .rise
        };
        let pit = vec![vec![
            [900.0, 900.0],
            [1_500.0, 900.0],
            [1_500.0, 1_500.0],
            [900.0, 1_500.0],
        ]];
        let elsewhere = vec![vec![
            [2_000.0, 2_000.0],
            [3_000.0, 2_000.0],
            [3_000.0, 3_000.0],
        ]];
        // Without the region the floor at the corner is a rise of 465 m ...
        #[allow(clippy::cast_possible_truncation)]
        let floored = flat(corner as f32);
        assert!((rise(&floored, &[]) - corner).abs() < 1e-6);
        assert!((rise(&floored, &elsewhere) - corner).abs() < 1e-6);
        // Named filled, the floor at the corner buries nothing; a floor over
        // it buries the structure by the difference.
        assert_eq!(rise(&floored, &pit), 0.0);
        #[allow(clippy::cast_possible_truncation)]
        let over = flat((corner + 69.0) as f32);
        assert!((rise(&over, &pit) - 69.0).abs() < 1e-3);
        assert!(buried_deeper(rise(&over, &pit), 1.0));
    }

    #[test]
    fn a_packages_filled_region_is_read_in_metres_from_its_remake_json() {
        let dir = std::env::temp_dir().join(format!("wsc-filled-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        assert!(filled_of(&dir).unwrap().is_empty(), "no remake.json: none");
        std::fs::write(
            dir.join("remake.json"),
            r#"{"beyond": [[[0, 0], [1, 0], [1, 1]]], "filled": [[[1, 2], [3, 2], [3, 5]]]}"#,
        )
        .unwrap();
        assert_eq!(
            filled_of(&dir).unwrap(),
            vec![vec![[100.0, 200.0], [300.0, 200.0], [300.0, 500.0]]]
        );
        assert_eq!(
            beyond_of(&dir).unwrap(),
            vec![vec![[0.0, 0.0], [100.0, 0.0], [100.0, 100.0]]]
        );
        std::fs::write(dir.join("remake.json"), r#"{"filled": [[[1, 2], [3, 2]]]}"#).unwrap();
        assert!(filled_of(&dir).is_err(), "two points are no polygon");
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn a_structure_over_a_sheet_made_anew_may_lose_its_ground_and_may_not_be_buried_deeper() {
        // A structure 4 m square standing on the tent's flank, on the floor
        // with the flank poking through it.
        let original = tent(0.0, 0.0);
        let ground = relief(&sheet_inputs(&original));
        let samples = polygon_samples(
            &[
                [1_000.0, 1_000.0],
                [1_400.0, 1_000.0],
                [1_400.0, 1_400.0],
                [1_000.0, 1_400.0],
            ],
            200.0,
        );
        let at = identity();
        let was = TopIndex::new(&original, &at);
        let over = |remade: &[[[f32; 3]; 3]]| {
            let is = TopIndex::new(remade, &at);
            structure_rise(&samples, 0.0, &was, &was, &is, [&ground, &ground], &[])
                .expect("over the sheet")
        };
        let raised = |by: f32| -> Vec<[[f32; 3]; 3]> {
            original
                .iter()
                .map(|t| t.map(|c| [c[0], c[1] + by, c[2]]))
                .collect()
        };
        // A level patch over the whole square at one height.
        let level = |y: f32| -> Vec<[[f32; 3]; 3]> {
            let c = [
                [0.0, y, 0.0],
                [4_000.0, y, 0.0],
                [4_000.0, y, 4_000.0],
                [0.0, y, 4_000.0],
            ];
            vec![[c[0], c[1], c[2]], [c[0], c[2], c[3]]]
        };
        // Cleared: no sheet under it at all, so it stands on the floor. The
        // ground only drops, by the flank that poked through, and it passes.
        let cleared = over(&[]);
        assert_eq!(
            (cleared.over, cleared.over_remade, cleared.on_floor),
            (samples.len(), 0, samples.len())
        );
        assert_eq!(cleared.rise, 0.0, "{cleared:?}");
        assert!(cleared.drop > 500.0, "{cleared:?}");
        assert!(!buried_deeper(
            cleared.rise,
            DEFAULT_STRUCTURE_RISE_M / f64::from(UNIT_SCALE)
        ));
        // Risen 50 cm under it: buried deeper than it was, past the default
        // allowance of a centimetre.
        let risen = over(&raised(50.0));
        assert_eq!((risen.over_remade, risen.on_floor), (samples.len(), 0));
        assert!((risen.rise - 50.0).abs() < 1e-6, "{risen:?}");
        assert!((risen.rise_at[3] - risen.rise_at[2] - 50.0).abs() < 1e-6);
        assert!(buried_deeper(risen.rise, 1.0));
        // The same within an allowance named for it.
        assert!(!buried_deeper(risen.rise, 60.0));
        // The same sheet again moves nothing.
        let same = over(&original);
        assert_eq!((same.rise, same.drop), (0.0, 0.0), "{same:?}");
        // An original under the floor was under it before as well: cleared
        // or passing under the floor, the ground is the floor both times;
        // 30 cm over the floor, it has risen by that.
        let deep = TopIndex::new(&raised(-800.0), &at);
        let under = |remade: &[[[f32; 3]; 3]]| {
            let is = TopIndex::new(remade, &at);
            structure_rise(&samples, 0.0, &deep, &deep, &is, [&ground, &ground], &[])
                .expect("over it")
        };
        for remade in [vec![], level(-50.0)] {
            let r = under(&remade);
            assert_eq!((r.rise, r.drop), (0.0, 0.0), "{r:?}");
        }
        assert_eq!(under(&level(30.0)).rise, 30.0);
        // Any remade sheet over the footprint counts, a neighbour's too: a
        // surface 9 m up where the flank stood 7 m at most.
        let neighbour = over(&level(900.0));
        assert!(neighbour.rise > 190.0, "{neighbour:?}");
        // A bore: a roof 15 m over the structure with the mountain's
        // surface 40 m up over that. Two faces over each sample, so the
        // lowest is a roof and the structure stands on the floor under it:
        // the ground only drops. Which way the two look changes nothing.
        let turned = |t: Vec<[[f32; 3]; 3]>| -> Vec<[[f32; 3]; 3]> {
            t.into_iter().map(|[a, b, c]| [a, c, b]).collect()
        };
        for roof in [turned(level(1_500.0)), level(1_500.0)] {
            let bore: Vec<[[f32; 3]; 3]> = roof.into_iter().chain(level(4_000.0)).collect();
            let bored = over(&bore);
            assert_eq!(
                (bored.over_remade, bored.on_floor, bored.under_roof),
                (0, 0, samples.len()),
                "{bored:?}"
            );
            assert_eq!(bored.roof_least, 1_500.0, "{bored:?}");
            assert_eq!(bored.rise, 0.0, "{bored:?}");
            assert!(bored.drop > 500.0, "{bored:?}");
        }
        // The same mountain with no bore is the ground 40 m up, as before.
        let solid = over(&level(4_000.0));
        assert_eq!((solid.under_roof, solid.over_remade), (0, samples.len()));
        assert!(solid.rise > 3_000.0, "{solid:?}");
        // What the index says of each: open, a roof, solid, and a point on
        // the edge two triangles share is one face.
        let both: Vec<[[f32; 3]; 3]> = level(1_500.0).into_iter().chain(level(4_000.0)).collect();
        let index = TopIndex::new(&both, &at);
        assert_eq!(index.over(2_000.0, 2_000.0, 0.0), Over::Roof(1_500.0));
        assert_eq!(index.over(2_000.0, 2_000.0, 2_000.0), Over::Ground(4_000.0));
        assert_eq!(index.over(2_000.0, 2_000.0, 4_000.0), Over::Open);
        assert_eq!(index.top_under(2_000.0, 2_000.0, 2_000.0), Some(1_500.0));
        assert_eq!(index.top_under(2_000.0, 2_000.0, 0.0), None);
        // Off the sheet there is nothing to say.
        let off = TopIndex::new(&level(0.0), &at);
        assert_eq!(
            structure_rise(
                &[[9_000.0, 9_000.0]],
                0.0,
                &was,
                &was,
                &off,
                [&ground, &ground],
                &[]
            ),
            None
        );
    }

    #[test]
    fn a_placement_moves_the_sheet_and_unplaces_a_point_back() {
        let mut p = identity();
        // A quarter turn about y and a move.
        p.world.rows = [
            [0.0, 0.0, 1.0, 500.0],
            [0.0, 1.0, 0.0, 0.0],
            [-1.0, 0.0, 0.0, -200.0],
            [0.0, 0.0, 0.0, 1.0],
        ];
        let w = p.place([100.0, 20.0, 30.0]);
        assert_eq!(w, [530.0, 20.0, -300.0]);
        let back = p.unplace(w).unwrap();
        assert!((back[0] - 100.0).abs() < 1e-9 && (back[2] - 30.0).abs() < 1e-9);
        // A sheared matrix is refused.
        p.world.rows[0][1] = 0.5;
        assert!(p.unplace(w).is_none());
    }

    #[test]
    fn the_relief_is_zero_on_a_sheet_footprint_at_every_strength() {
        // G2's rule this check rests on: the sheets' clearance is zero, so
        // the relief is exactly zero on the footprint, whatever the strength.
        let original = wall();
        let mut inputs = sheet_inputs(&original);
        inputs.boxes.push(Footprint {
            min: [-90_000.0, -90_000.0],
            max: [-80_000.0, -80_000.0],
        });
        for scale in [0.5, 1.0, 3.0, CAP_STRENGTH] {
            let r = Relief::new(
                "sig2scn1",
                &ReliefParams {
                    class: GroundClass::Grass,
                    scale,
                    ..ReliefParams::default()
                },
                &inputs,
            );
            for p in samples([[0.0, 0.0, 0.0], [4_000.0, 0.0, 0.0]], 7.0) {
                assert_eq!(r.height(p[0], p[2]), 0.0);
            }
        }
    }

    fn the_floor_class_comes_from_g1s_table() {
        // Dirt since G3, at grass's amplitude, so the check's relief is
        // unchanged.
        assert_eq!(floor_class("sig2scn1"), Some(GroundClass::Dirt));
        assert_eq!(floor_class("bet1scn1"), Some(GroundClass::Grass));
        assert_eq!(floor_class("nosuchscene"), None);
    }

    fn positions_hash_in_order() {
        let a = positions_sha256(&wall());
        let mut swapped = wall();
        swapped.swap(0, 1);
        assert_ne!(a, positions_sha256(&swapped));
        assert_eq!(a.len(), 64);
    }

    /// **The tests' audit, 2026-12-09: 8 tests folded into one table** of
    /// independent rows (the sheet check's small pure measures). Every row runs whatever an earlier row did, and a
    /// failure names each failing row (its own assertion's message is printed
    /// above).
    #[test]
    fn the_small_measures_of_the_sheet_check() {
        run_rows(&[
            (
                "samples_reach_both_ends_at_the_step_or_closer",
                samples_reach_both_ends_at_the_step_or_closer,
            ),
            (
                "a_point_outside_a_footprint_is_measured_and_one_inside_is_zero",
                a_point_outside_a_footprint_is_measured_and_one_inside_is_zero,
            ),
            (
                "a_sheet_in_the_air_over_a_mission_with_no_relief_needs_no_floor_border",
                a_sheet_in_the_air_over_a_mission_with_no_relief_needs_no_floor_border,
            ),
            (
                "a_structure_far_over_a_sheet_does_not_stand_on_it",
                a_structure_far_over_a_sheet_does_not_stand_on_it,
            ),
            (
                "a_point_s_distance_to_a_triangle",
                a_point_s_distance_to_a_triangle,
            ),
            (
                "a_remake_inside_its_original_covers_that_share_of_the_footprint",
                a_remake_inside_its_original_covers_that_share_of_the_footprint,
            ),
            (
                "the_floor_class_comes_from_g1s_table",
                the_floor_class_comes_from_g1s_table,
            ),
            ("positions_hash_in_order", positions_hash_in_order),
        ]);
    }
}
