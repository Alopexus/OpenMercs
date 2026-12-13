//! **The terrain sheets a scene holds over its floor, set down** (`RULE`
//! version 108, both presets; the owner's checklist 27: "A few of
//! myb1scn1's mountains (especially g-marker) are raised a bit too high
//! above the ground relief ... (same likely goes for the originals in
//! classic)", and his "Yes" in checklist 28 to the rule below).
//!
//! # What the archive does
//!
//! A terrain sheet (a kind-5 placement: what a Mech stands on) is authored
//! at a height of its own in each scene, and some stand wholly over their
//! scene's floor: the out maps' range G 0.43 m up on med1scn1 and myb1scn1
//! and 0.15 m on dom1scn1, range J 8 to 10 cm on out1scn1 itself, sur1scn1's
//! six hills 0.28 m. The original draws them so and stands a Mech on them
//! so: a mountain whose foot hangs in the air, with a gap under it at a low
//! angle. The census (`tests/integration/sheet_floats.rs`) finds 286 such
//! sheets in 30 of 108 scenes.
//!
//! # Why the rule is not "over the floor comes down"
//!
//! Measured over every scene before anything was built:
//!
//! - **A sheet over the floor is not always one in the air.** A crater's
//!   ring stands 0.54 m up on its own apron; a runway's painted lines lie
//!   over its strips. What stands on a sheet that reaches the floor is
//!   where its authors put it.
//! - **One centimetre up is the authors' own margin.** The out maps'
//!   aprons, dom1scn1's `TLAMTNDA` and several other mountains lie exactly
//!   1 cm over the floor's plane: a sheet set on the plane itself would
//!   share it with the floor's quad.
//! - **Some stand high on purpose**: buz1scn1's mesa top, the stations'
//!   slabs, rog1scn1's ledges, sig1scn1's mesas (1.63 m), the training
//!   runway (1.29 m). The greatest lift of anything that reads as a mistake
//!   is 0.43 m; the least of anything that reads as meant is 1.29 m.
//!
//! # The rule
//!
//! Within one resource, the kind-5 placements are sorted into **groups of
//! sheets that touch**: two touch where a corner of one, as placed, lies
//! within a unit of a corner of the other on every axis (a range's sheets
//! along their joins, a ring on its apron). A group's **lift** is its
//! lowest placed corner over the floor's plane. A group whose lift is more
//! than [`MARGIN`] and no more than [`REACH`] is moved down whole, by its
//! lift less the margin, so its lowest corner lies where the authors put
//! the sheets they did seat. A group that reaches the floor, one at the
//! margin already, and one past the reach are left exactly as authored.
//!
//! **And a group that hangs over another sheet, not over the floor**: one
//! whose every lowest corner lies, in plan, over a triangle of a sheet
//! outside the group. A runway's painted lines are quads 32 cm over their
//! strips on mcc4scn1, mcc7scn1 and sig1scn1 (and share no corner with
//! them): what is under them is the strip, and the first cut of this rule
//! laid them a centimetre over the floor, in the strip's own plane.
//!
//! **What the rule cannot mend.** A range's sheets join along whole flanks
//! (5 to 15 corners from the foot to the summit), so a range moves as one
//! body; and the archive's own models are not always level with one
//! another. Range G's `GB` and `GC` are modelled 15 cm over `GD`, which
//! they join: with `GD` on the floor their own outlines still stand 15 cm
//! up (on dom1scn1, where `GD` is on the floor as authored, nothing of the
//! three moves). Range J's `JA` and `JC` stand 2 cm over `JB` the same
//! way. Moving each sheet to the floor on its own would tear a slit up the
//! join. The packages made anew are one mesh a range and have no such
//! step.
//!
//! Only a placement in a block's space or in none is measured and moved; one
//! placed in a parent's space moves with its parent, as it is built.
//!
//! # Where it is applied
//!
//! In [`crate::world::assemble_with`]'s chain, after the footings and the
//! mesa, on the resolved placements before the scene is assembled: the
//! drawing, the support, the collision and the statics all come from the
//! one patched resolution. [`crate::world::MissionWorld::set_down`] keeps
//! what moved, and whatever resolves the closure again to find a
//! placement's matrix replays it with [`replayed`]
//! (`crate::sheet_collision::place`, the client's `world_assets::pair`).
//!
//! **Off by default** ([`AssembleOptions`]'s default is
//! [`SheetFloats::Authored`], as `turned_boxes` is `World`): the soak, the
//! harnesses and every recording made before `RULE` version 108 keep the
//! world they were measured in. A flight's rules choose
//! (`mercs_session::world_repair::options`), [`SheetFloats::SetDown`] in
//! both presets' columns.
//!
//! [`AssembleOptions`]: crate::world_repairs::AssembleOptions

use std::collections::HashMap;

use mercs_assets::mesh::Mesh;
use mercs_assets::scene::{self, SCENE_BASIS};
use mercs_formats::bwd_scene::{PlacementSpace, SceneResolution};

use crate::sheet_collision::{SHEET_KIND, drawn_blocks, place_point};
use crate::world_repairs::Settled;

/// Whether a scene's floating sheets are set down.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SheetFloats {
    /// As the archive places them: both builds' world, and this project's
    /// before `RULE` version 108.
    #[default]
    Authored,
    /// Each group of touching sheets wholly over the floor, within
    /// [`REACH`], moved down to [`MARGIN`] over it.
    SetDown,
}

/// The authors' own margin over the floor's plane, archive units (1 cm):
/// where a group that is set down has its lowest corner.
pub const MARGIN: i32 = 1;

/// How far over the floor a group's lowest corner may lie and still be set
/// down, archive units (1 m). The greatest lift the census reads as a
/// mistake is 43; the least it reads as meant is 129 (the training
/// runway). [`crate::sheet_collision::SEAT_REACH`] is the same metre for
/// the same reason.
pub const REACH: f32 = 100.0;

/// How near two placed corners must lie on every axis for their sheets to
/// touch, archive units.
pub const TOUCH: f32 = 1.0;

/// **How far a group whose lowest corner lies `lift` over the floor is
/// moved down**, archive units: its lift less [`MARGIN`], where that is a
/// unit or more and the lift is within [`REACH`]; `None` for a group that
/// reaches the floor, one at the margin already, and one past the reach.
#[must_use]
pub fn drop_of(lift: f32) -> Option<i32> {
    #[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)]
    let drop = (lift - MARGIN as f32).round() as i32;
    (lift.is_finite() && lift <= REACH && drop >= 1).then_some(drop)
}

/// One sheet the rule moved: its placement and how far down, archive units.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SetDown {
    /// The resource, upper-cased, and the placement's authored key.
    pub resource: String,
    pub key: i16,
    pub poly: String,
    /// How far its `translation[1]` was lowered.
    pub drop: i32,
    /// Its group's lift before, archive units (its lowest placed corner
    /// over the floor's plane; the sheet's own may be higher).
    pub lift: i32,
}

/// One kind-5 placement, measured where the scene places it.
struct Sheet {
    /// Its index in the resolution's placements.
    placement: usize,
    /// Its lowest placed corner.
    low: f32,
    /// Its placed corners, for the groups.
    corners: Vec<[f32; 3]>,
    /// Its placed triangles, for what lies under another sheet's corner.
    triangles: Vec<[[f32; 3]; 3]>,
}

/// How far over its group's lift a corner may lie and still count among
/// the lowest, archive units (the floor's band of the sheet checks).
const LOWEST_BAND: f32 = 0.5;

/// Whether `triangle` lies under `corner`: the corner is inside it in plan
/// (its edges included) and the triangle's surface there is not over it.
fn under(triangle: &[[f32; 3]; 3], corner: [f32; 3]) -> bool {
    let [a, b, c] = triangle.map(|p| p.map(f64::from));
    let p = corner.map(f64::from);
    let area = (b[0] - a[0]) * (c[2] - a[2]) - (b[2] - a[2]) * (c[0] - a[0]);
    if area.abs() < 1e-9 {
        return false;
    }
    let u = ((p[0] - a[0]) * (c[2] - a[2]) - (p[2] - a[2]) * (c[0] - a[0])) / area;
    let v = ((b[0] - a[0]) * (p[2] - a[2]) - (b[2] - a[2]) * (p[0] - a[0])) / area;
    if u < 0.0 || v < 0.0 || u + v > 1.0 {
        return false;
    }
    a[1] + u * (b[1] - a[1]) + v * (c[1] - a[1]) <= p[1]
}

/// **Whether a group hangs over other sheets, not over the floor**: every
/// one of its corners within [`LOWEST_BAND`] of its lift lies over a
/// triangle of a sheet outside the group.
fn over_other_sheets(sheets: &[Sheet], grouped: &[usize], group: usize, lift: f32) -> bool {
    let floor = mercs_sim::support::GROUND_PLANE;
    let mut lowest = sheets
        .iter()
        .zip(grouped)
        .filter(|(_, g)| **g == group)
        .flat_map(|(sheet, _)| sheet.corners.iter())
        .filter(|c| c[1] - floor <= lift + LOWEST_BAND)
        .peekable();
    lowest.peek().is_some()
        && lowest.all(|corner| {
            sheets
                .iter()
                .zip(grouped)
                .filter(|(_, g)| **g != group)
                .any(|(other, _)| other.triangles.iter().any(|t| under(t, *corner)))
        })
}

/// The cell a corner falls in, [`TOUCH`] on a side.
#[allow(clippy::cast_possible_truncation)]
fn cell(corner: [f32; 3]) -> [i64; 3] {
    corner.map(|v| (v / TOUCH).floor() as i64)
}

/// The groups of `sheets` that touch, as each sheet's group's
/// representative (the least index of the group).
fn groups(sheets: &[Sheet]) -> Vec<usize> {
    let mut parent: Vec<usize> = (0..sheets.len()).collect();
    fn find(parent: &mut [usize], mut at: usize) -> usize {
        while parent[at] != at {
            parent[at] = parent[parent[at]];
            at = parent[at];
        }
        at
    }
    // Every corner by its cell; a corner touches every corner within a
    // unit, which lies in its own cell or one of the 26 about it.
    let mut by_cell: HashMap<[i64; 3], Vec<(usize, [f32; 3])>> = HashMap::new();
    for (index, sheet) in sheets.iter().enumerate() {
        for &corner in &sheet.corners {
            by_cell
                .entry(cell(corner))
                .or_default()
                .push((index, corner));
        }
    }
    for (index, sheet) in sheets.iter().enumerate() {
        for &corner in &sheet.corners {
            let [cx, cy, cz] = cell(corner);
            for dx in -1..=1 {
                for dy in -1..=1 {
                    for dz in -1..=1 {
                        let Some(held) = by_cell.get(&[cx + dx, cy + dy, cz + dz]) else {
                            continue;
                        };
                        for &(other, at) in held {
                            if other == index
                                || (0..3).any(|axis| (at[axis] - corner[axis]).abs() > TOUCH)
                            {
                                continue;
                            }
                            let (a, b) = (find(&mut parent, index), find(&mut parent, other));
                            if a != b {
                                parent[a.max(b)] = a.min(b);
                            }
                        }
                    }
                }
            }
        }
    }
    (0..sheets.len()).map(|at| find(&mut parent, at)).collect()
}

/// **`resolved` (the resource `resource`) with every group of floating
/// sheets set down**, what the rule lowered, and every placement whose
/// origin moved (a sheet's own, and anything placed in a sheet's space);
/// `None` under [`SheetFloats::Authored`] and where no group floats.
/// `mesh` builds a geometry identifier's mesh; `poly` names it.
#[must_use]
pub fn set_down<'p>(
    resolved: &SceneResolution,
    resource: &str,
    floats: SheetFloats,
    mut mesh: impl FnMut(i16) -> Option<Mesh>,
    poly: impl Fn(i16) -> Option<&'p str>,
) -> Option<(SceneResolution, Vec<SetDown>, Vec<Settled>)> {
    if floats == SheetFloats::Authored {
        return None;
    }
    let sheets = measure(resolved, &mut mesh);
    let grouped = groups(&sheets);
    let floor = mercs_sim::support::GROUND_PLANE;
    let mut lifts: HashMap<usize, f32> = HashMap::new();
    for (sheet, &group) in sheets.iter().zip(&grouped) {
        let lift = lifts.entry(group).or_insert(f32::INFINITY);
        *lift = lift.min(sheet.low - floor);
    }
    let mut patched = resolved.clone();
    let mut lowered = Vec::new();
    // Which groups hang over another sheet, asked once a group that would
    // otherwise move.
    let mut hangs: HashMap<usize, bool> = HashMap::new();
    for (sheet, group) in sheets.iter().zip(&grouped) {
        let lift = lifts[group];
        let Some(drop) = drop_of(lift) else {
            continue;
        };
        if *hangs
            .entry(*group)
            .or_insert_with(|| over_other_sheets(&sheets, &grouped, *group, lift))
        {
            continue;
        }
        let record = &mut patched.placements[sheet.placement].record;
        record.translation[1] -= drop;
        lowered.push(SetDown {
            resource: resource.to_ascii_uppercase(),
            key: record.authored_instance_key,
            poly: poly(record.geometry_id).unwrap_or("?").to_owned(),
            drop,
            #[allow(clippy::cast_possible_truncation)]
            lift: lift.round() as i32,
        });
    }
    if lowered.is_empty() {
        return None;
    }
    let moved = moved(resolved, &patched, resource, &poly);
    Some((patched, lowered, moved))
}

/// Every kind-5 placement of `resolved` in a block's space or in none,
/// measured where the scene places it.
fn measure(resolved: &SceneResolution, mesh: &mut impl FnMut(i16) -> Option<Mesh>) -> Vec<Sheet> {
    let worlds = scene::world_matrices(resolved, SCENE_BASIS);
    let mut sheets: Vec<Sheet> = Vec::new();
    for placement in &resolved.placements {
        if placement.node_kind != SHEET_KIND
            || placement.record.geometry_id <= 0
            || matches!(placement.space, PlacementSpace::ParentInstance { .. })
        {
            continue;
        }
        let (Some(Some(world)), Some(model)) = (
            worlds.get(placement.index),
            mesh(placement.record.geometry_id),
        ) else {
            continue;
        };
        #[allow(clippy::cast_possible_truncation)]
        let scale = placement.record.build_scale.map(|s| s as f32);
        let corners: Vec<[f32; 3]> = drawn_blocks(&model)
            .into_iter()
            .flat_map(|block| model.blocks[block].vertices.iter())
            .map(|v| {
                let at = place_point(world, scale, [v.x, v.y, v.z]);
                [at.x, at.y, at.z]
            })
            .collect();
        if corners.is_empty() {
            continue;
        }
        let triangles = crate::sheet_collision::original_triangles(&model, world, scale)
            .into_iter()
            .map(|t| t.map(|p| [p.x, p.y, p.z]))
            .collect();
        sheets.push(Sheet {
            placement: placement.index,
            low: corners.iter().map(|c| c[1]).fold(f32::INFINITY, f32::min),
            corners,
            triangles,
        });
    }
    sheets
}

/// **How two sheets of one resource touch**, for the census: their
/// placements' keys, each one's own lowest corner, how many corners of the
/// first lie within [`TOUCH`] of a corner of the second, and the lowest
/// and highest of those.
#[derive(Debug, Clone, PartialEq)]
pub struct Touch {
    pub keys: [i16; 2],
    pub lows: [f32; 2],
    pub shared: usize,
    pub shared_span: [f32; 2],
}

/// Every pair of `resolved`'s kind-5 placements that touch, as [`Touch`].
#[must_use]
pub fn touches(
    resolved: &SceneResolution,
    mut mesh: impl FnMut(i16) -> Option<Mesh>,
) -> Vec<Touch> {
    let sheets = measure(resolved, &mut mesh);
    let mut out = Vec::new();
    for (a, first) in sheets.iter().enumerate() {
        for second in &sheets[a + 1..] {
            let shared: Vec<f32> = first
                .corners
                .iter()
                .filter(|c| {
                    second
                        .corners
                        .iter()
                        .any(|d| (0..3).all(|axis| (c[axis] - d[axis]).abs() <= TOUCH))
                })
                .map(|c| c[1])
                .collect();
            if shared.is_empty() {
                continue;
            }
            out.push(Touch {
                keys: [first.placement, second.placement]
                    .map(|index| resolved.placements[index].record.authored_instance_key),
                lows: [first.low, second.low],
                shared: shared.len(),
                shared_span: [
                    shared.iter().copied().fold(f32::INFINITY, f32::min),
                    shared.iter().copied().fold(f32::NEG_INFINITY, f32::max),
                ],
            });
        }
    }
    out
}

/// Every placement of geometry whose origin `patched` moved, as
/// [`crate::world_repairs::settled`] reports its own.
fn moved<'p>(
    resolved: &SceneResolution,
    patched: &SceneResolution,
    resource: &str,
    poly: &impl Fn(i16) -> Option<&'p str>,
) -> Vec<Settled> {
    let before = scene::placement_origins(resolved, SCENE_BASIS);
    let after = scene::placement_origins(patched, SCENE_BASIS);
    resolved
        .placements
        .iter()
        .enumerate()
        .filter(|(_, p)| p.record.geometry_id > 0)
        .filter_map(|(index, placement)| {
            let (Some(Some(a)), Some(Some(b))) = (before.get(index), after.get(index)) else {
                return None;
            };
            (a != b).then(|| Settled {
                resource: resource.to_ascii_uppercase(),
                key: placement.record.authored_instance_key,
                poly: poly(placement.record.geometry_id).unwrap_or("?").to_owned(),
                shift: [b[0] - a[0], b[1] - a[1], b[2] - a[2]],
            })
        })
        .collect()
}

/// **`resolved` as the world built it**: every placement of `resource` the
/// world set down ([`crate::world::MissionWorld::set_down`]) lowered by the
/// same drop, for whatever resolves the closure again to find a
/// placement's matrix; `None` where the world moved none of this
/// resource's.
#[must_use]
pub fn replayed(
    resolved: &SceneResolution,
    resource: &str,
    set_down: &[SetDown],
) -> Option<SceneResolution> {
    let mut patched: Option<SceneResolution> = None;
    for moved in set_down
        .iter()
        .filter(|m| m.resource.eq_ignore_ascii_case(resource))
    {
        let Some(index) = resolved
            .placements
            .iter()
            .position(|p| p.record.authored_instance_key == moved.key && p.node_kind == SHEET_KIND)
        else {
            continue;
        };
        patched.get_or_insert_with(|| resolved.clone()).placements[index]
            .record
            .translation[1] -= moved.drop;
    }
    patched
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A sheet of one triangle a three corners in turn.
    fn sheet(placement: usize, corners: &[[f32; 3]]) -> Sheet {
        Sheet {
            placement,
            low: corners.iter().map(|c| c[1]).fold(f32::INFINITY, f32::min),
            corners: corners.to_vec(),
            triangles: corners
                .chunks_exact(3)
                .map(|c| [c[0], c[1], c[2]])
                .collect(),
        }
    }

    /// **A line over a strip hangs over the strip; a mountain's foot hangs
    /// over the floor.** The strip is a sheet on the floor, the line a
    /// quad's half 32 units over it and inside it in plan; the hill beside
    /// them is over nothing. A line with one corner past the strip's edge
    /// is over the floor there, and is not left.
    #[test]
    fn a_group_over_another_sheet_is_not_over_the_floor() {
        let strip = sheet(
            0,
            &[[0.0, 0.0, 0.0], [1_000.0, 0.0, 0.0], [0.0, 0.0, 1_000.0]],
        );
        let line = sheet(
            1,
            &[
                [100.0, 32.0, 100.0],
                [300.0, 32.0, 100.0],
                [100.0, 32.0, 300.0],
            ],
        );
        let hill = sheet(
            2,
            &[
                [2_000.0, 43.0, 0.0],
                [3_000.0, 43.0, 0.0],
                [2_500.0, 900.0, 500.0],
            ],
        );
        let past = sheet(
            3,
            &[
                [600.0, 32.0, 100.0],
                [800.0, 32.0, 100.0],
                [-50.0, 32.0, 300.0],
            ],
        );
        let sheets = [strip, line, hill, past];
        let grouped = groups(&sheets);
        assert_eq!(grouped, vec![0, 1, 2, 3]);
        assert!(over_other_sheets(&sheets, &grouped, 1, 32.0));
        assert!(!over_other_sheets(&sheets, &grouped, 2, 43.0));
        assert!(!over_other_sheets(&sheets, &grouped, 3, 32.0));
        // A sheet under the floor's sheet is not over it.
        assert!(under(&sheets[0].triangles[0], [100.0, 32.0, 100.0]));
        assert!(!under(&sheets[0].triangles[0], [100.0, -5.0, 100.0]));
        assert!(!under(&sheets[0].triangles[0], [900.0, 32.0, 900.0]));
    }

    /// Sheets that share a corner to a unit are one group; a sheet a metre
    /// off is its own, and so is one whose corner is over another's in plan
    /// but not at its height (a line over a strip is not a join).
    #[test]
    fn sheets_touch_where_they_share_a_placed_corner() {
        let sheets = [
            sheet(
                0,
                &[[0.0, 10.0, 0.0], [100.0, 10.0, 0.0], [100.0, 300.0, 100.0]],
            ),
            // Joined to the first along a corner, half a unit off.
            sheet(
                1,
                &[[100.5, 10.4, 0.0], [200.0, 8.0, 0.0], [200.0, 400.0, 100.0]],
            ),
            // A metre away.
            sheet(
                2,
                &[
                    [300.0, 43.0, 0.0],
                    [400.0, 43.0, 0.0],
                    [400.0, 900.0, 100.0],
                ],
            ),
            // Over the first's corner in plan, 32 units up.
            sheet(
                3,
                &[[0.0, 42.0, 0.0], [50.0, 42.0, 0.0], [50.0, 42.0, 50.0]],
            ),
            // Joined to the second across a cell's edge (199.6 and 200.4).
            sheet(
                4,
                &[[199.6, 8.3, 0.4], [250.0, 60.0, 0.0], [250.0, 60.0, 50.0]],
            ),
        ];
        assert_eq!(groups(&sheets), vec![0, 0, 2, 3, 0]);
    }

    /// The numbers that decide a group: at the margin and under it nothing
    /// moves; over it, down to the margin; past the reach, nothing.
    #[test]
    fn a_groups_drop_is_its_lift_less_the_margin_within_the_reach() {
        let drop = drop_of;
        assert_eq!(drop(-32.0), None);
        assert_eq!(drop(0.0), None);
        assert_eq!(drop(1.0), None);
        assert_eq!(drop(3.0), Some(2));
        assert_eq!(drop(8.0), Some(7));
        assert_eq!(drop(43.0), Some(42));
        assert_eq!(drop(100.0), Some(99));
        assert_eq!(drop(129.0), None);
        assert_eq!(drop(10_003.0), None);
    }

    /// The default is the archive's world.
    #[test]
    fn the_default_is_the_archives_placing() {
        assert_eq!(SheetFloats::default(), SheetFloats::Authored);
        assert_eq!(
            crate::world_repairs::AssembleOptions::default().sheet_floats,
            SheetFloats::Authored
        );
        assert_eq!(
            crate::world_repairs::AssembleOptions::AUTHORED.sheet_floats,
            SheetFloats::Authored
        );
    }
}
