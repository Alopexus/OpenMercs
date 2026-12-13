//! **What each kind of mesh hands the device in one view, and how much of it
//! the view's frustum holds** (L13, the owner's Q15 of stage 7: "Are we also
//! culling any triangles and objects not visible within the frustum
//! per-frame currently?").
//!
//! `--probe shading-review` prints these lines for every view it renders
//! (`reach census: <view>: ...`), from the same gather the frame draws
//! through ([`Client::world`] for the review camera), so the counts are the
//! frame's own and not a model of it. Per kind:
//!
//! - **draws** and **triangles submitted**: what the frame hands the device
//!   (a face of `n` corners is `n − 2` triangles, as the device fans it);
//! - **beyond the far distance**: of those, the triangles whose every corner
//!   lies deeper than the world pass's far distance, which the device's far
//!   test (the stage's emitter, the world shader) then drops face by face;
//! - **in the frustum**: the triangles not wholly outside one of the
//!   frustum's planes (the near plane at `camera::NEAR_PLANE` and the four
//!   sides; no far plane), which is what a perfect cull would keep. A
//!   triangle beside the view whose corners straddle two planes counts as
//!   in, so the figure is an upper bound.
//!
//! The kinds: the world's archive faces the device holds, by what the
//! reach's body is (a terrain sheet, a placement, a path task's or a
//! turbine's moving node, a face no placement claims); the remade runs drawn
//! in place of the original's (sheets, structures); the stage's faces (the
//! archive actors, their parts and shots, and any world face the device does
//! not hold); the remade Mechs; the dressing (its own count after its cell
//! cull, read after the frame). Also the node cull's tally for the view.
//!
//! **The granularity of each cull**, read from the code (the
//! `docs/reverse-engineering/frame-draw-reach.md` amendment, L13, carries the
//! table): a placement and a sheet are culled whole by their bounding
//! sphere; a remade run with the original's body it stands in for, and a
//! remade sheet then by its cells' boxes (L13,
//! `crate::resident_world::sheet_parts`); a path task's or a turbine's node
//! by its carried sphere; the archive actors not at all before the stage,
//! which drops a face by the back-face, near and far tests and leaves the
//! frame's sides to the device's clip; a remade Mech by its reach's box per
//! view (L13; before, not at all); the dressing by its 100 m cells' boxes;
//! the relief ground by its tiles' boxes.

use std::fmt::Write as _;
use std::ops::Range;

use mercs_render::camera;
use mercs_render::math::Vec3;

use crate::{Client, ViewMode, reach};

/// What a face of the device's list is, for the census.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Unplaced,
    Placement,
    Sheet,
    FarScenery,
    Moving,
    RemadeSheet,
    RemadeStructure,
    Stage,
    RemadeMechs,
}

impl Kind {
    const ALL: [Self; 9] = [
        Self::Sheet,
        Self::RemadeSheet,
        Self::Placement,
        Self::RemadeStructure,
        Self::Moving,
        Self::FarScenery,
        Self::Unplaced,
        Self::Stage,
        Self::RemadeMechs,
    ];

    fn name(self) -> &'static str {
        match self {
            Self::Unplaced => "unplaced world faces",
            Self::Placement => "archive placements",
            Self::Sheet => "archive terrain sheets",
            Self::FarScenery => "far scenery",
            Self::Moving => "path-task and turbine nodes",
            Self::RemadeSheet => "remade terrain sheets",
            Self::RemadeStructure => "remade structures",
            Self::Stage => "stage faces (archive actors, parts, shots)",
            Self::RemadeMechs => "remade Mechs",
        }
    }
}

/// One kind's tally for a view.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Tally {
    pub draws: usize,
    pub submitted: usize,
    pub beyond_far: usize,
    pub inside: usize,
}

/// The frustum as planes about the eye, in `f64`.
struct Planes {
    eye: [f64; 3],
    forward: [f64; 3],
    right: [f64; 3],
    up: [f64; 3],
    k_side: f64,
    k_up: f64,
    near: f64,
}

fn d3(v: Vec3) -> [f64; 3] {
    [f64::from(v.x), f64::from(v.y), f64::from(v.z)]
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

impl Planes {
    fn of(frustum: &reach::Frustum) -> Self {
        Self {
            eye: d3(frustum.eye),
            forward: d3(frustum.forward),
            right: d3(frustum.right),
            up: d3(frustum.up),
            k_side: f64::from(frustum.k_side),
            k_up: f64::from(frustum.k_up),
            near: f64::from(camera::NEAR_PLANE),
        }
    }

    fn depth(&self, p: [f64; 3]) -> f64 {
        dot(
            [p[0] - self.eye[0], p[1] - self.eye[1], p[2] - self.eye[2]],
            self.forward,
        )
    }

    /// Whether the corners are not wholly outside any one plane.
    fn holds(&self, corners: &[[f64; 3]]) -> bool {
        let mut out = [true; 5];
        for p in corners {
            let rel = [p[0] - self.eye[0], p[1] - self.eye[1], p[2] - self.eye[2]];
            let depth = dot(rel, self.forward);
            let side = dot(rel, self.right);
            let up = dot(rel, self.up);
            out[0] &= depth < self.near;
            out[1] &= self.k_side * side - depth > 0.0;
            out[2] &= -self.k_side * side - depth > 0.0;
            out[3] &= self.k_up * up - depth > 0.0;
            out[4] &= -self.k_up * up - depth > 0.0;
        }
        !out.iter().any(|o| *o)
    }

    fn beyond(&self, corners: &[[f64; 3]], far: f32) -> bool {
        far.is_finite() && corners.iter().all(|p| self.depth(*p) > f64::from(far))
    }
}

/// One level of a remade run: its device range and its triangles there.
type Level = (Range<usize>, Vec<[Vec3; 3]>);

/// L12: each cell's device range at each level.
type CellRanges = Vec<Vec<Range<usize>>>;

/// The scene's faces, kinded once: the world's by the reach's bodies and
/// the moving nodes, the remade runs' triangles by the device's numbering.
pub struct Prepared {
    kinds: Vec<Kind>,
    /// Each remade run's role (a sheet or not), its levels, and (L12) each
    /// cell's device range at each level where its levels are in cells.
    remade: Vec<(bool, Vec<Level>, CellRanges)>,
}

impl Prepared {
    /// Kind every face the client can hand the device.
    #[must_use]
    pub fn of(client: &Client) -> Self {
        let world = &client.world;
        let mut kinds = vec![Kind::Unplaced; world.faces.len()];
        for body in &client.reach.bodies {
            let kind = if body.far_scenery {
                Kind::FarScenery
            } else if body.sheet {
                Kind::Sheet
            } else {
                Kind::Placement
            };
            kinds[body.faces.clone()].fill(kind);
        }
        for entry in &client.moving_faces {
            for range in &entry.ranges {
                if let Some(slice) = kinds.get_mut(range.clone()) {
                    slice.fill(Kind::Moving);
                }
            }
        }
        for turning in client.turbines.turning(&client.runtime) {
            for range in turning.ranges {
                if let Some(slice) = kinds.get_mut(range.clone()) {
                    slice.fill(Kind::Moving);
                }
            }
        }
        let mut remade = Vec::new();
        if let (Some(resident), Some(assets)) = (&client.resident_world, &client.world_assets) {
            for run in resident.remade_runs() {
                let Some(sub) = assets
                    .substitutes
                    .iter()
                    .find(|s| s.original.start == run.original.start)
                else {
                    continue;
                };
                let levels = run
                    .levels
                    .iter()
                    .enumerate()
                    .map(|(level, range)| {
                        let triangles = if level == 0 {
                            let own = sub.triangles();
                            match &run.order {
                                // A sheet in parts goes up cell by cell.
                                Some(order) => order.iter().map(|&i| own[i as usize]).collect(),
                                None => own,
                            }
                        } else {
                            let own: Vec<[Vec3; 3]> =
                                crate::world_assets::sheet_lod::faces(sub, level)
                                    .iter()
                                    .map(|f| [f.positions[0], f.positions[1], f.positions[2]])
                                    .collect();
                            // L12: a level in cells goes up cell by cell.
                            match run.orders.get(level) {
                                Some(order) => order.iter().map(|&i| own[i as usize]).collect(),
                                None => own,
                            }
                        };
                        (range.clone(), triangles)
                    })
                    .collect();
                remade.push((run.sheet, levels, run.cells.clone()));
            }
        }
        Self { kinds, remade }
    }

    /// The kind and corners of the device's face `index`.
    fn device_face(&self, client: &Client, index: usize, out: &mut Vec<[f64; 3]>) -> Option<Kind> {
        out.clear();
        if let Some(face) = client.world.faces.get(index) {
            out.extend(face.positions[..face.corners].iter().map(|p| d3(*p)));
            return Some(self.kinds[index]);
        }
        for (sheet, levels, _) in &self.remade {
            for (range, triangles) in levels {
                if range.contains(&index) {
                    let t = triangles.get(index - range.start)?;
                    out.extend(t.iter().map(|p| d3(*p)));
                    return Some(if *sheet {
                        Kind::RemadeSheet
                    } else {
                        Kind::RemadeStructure
                    });
                }
            }
        }
        None
    }

    /// L12: the level of a remade sheet's device face `index`, if any.
    fn sheet_level(&self, index: usize) -> Option<usize> {
        self.remade
            .iter()
            .filter(|(sheet, _, _)| *sheet)
            .find_map(|(_, levels, _)| levels.iter().position(|(range, _)| range.contains(&index)))
    }
}

/// Count one face (its corners in `corners`) into `tally`.
fn count(tally: &mut Tally, planes: &Planes, corners: &[[f64; 3]], far: f32) {
    let triangles = corners.len().saturating_sub(2);
    tally.submitted += triangles;
    if planes.beyond(corners, far) {
        tally.beyond_far += triangles;
    } else if planes.holds(corners) {
        tally.inside += triangles;
    }
}

/// **The census of the review camera's view**: one line per kind drawn,
/// and the node cull's tally. Run before the view is composed; the
/// dressing's line is the caller's, after it.
#[must_use]
pub fn view(client: &Client, prepared: &Prepared, name: &str) -> Vec<String> {
    let placement = client.placement(ViewMode::Chase);
    let frustum = reach::Frustum::looking(
        placement.eye,
        placement.forward(),
        client.fov_y(ViewMode::Chase),
        crate::frame_width() as f32 / crate::frame_height() as f32,
    );
    let planes = Planes::of(&frustum);
    let lists = client.world(
        ViewMode::Chase,
        client.remade.is_some(),
        client.resident_world.is_some(),
    );
    let gather = client.last_gather.get();
    let world_far = client.reach.world_reach(placement.eye).far;
    let mut tallies = [Tally::default(); 9];
    let at = |kind: Kind| Kind::ALL.iter().position(|k| *k == kind).unwrap_or(0);
    let mut corners = Vec::with_capacity(8);
    // L12: the remade sheets' triangles by the level they were drawn at.
    let mut by_level = [Tally::default(); 3];
    for (draws, far) in [
        (&lists.resident.scenery, f32::INFINITY),
        (&lists.resident.world, world_far),
    ] {
        for draw in draws {
            let mut kinds_seen = [false; 9];
            let mut levels_seen = [false; 3];
            for index in draw.faces.start as usize..draw.faces.end as usize {
                if let Some(kind) = prepared.device_face(client, index, &mut corners) {
                    let k = at(kind);
                    kinds_seen[k] = true;
                    count(&mut tallies[k], &planes, &corners, far);
                    if kind == Kind::RemadeSheet
                        && let Some(level) = prepared.sheet_level(index).filter(|l| *l < 3)
                    {
                        levels_seen[level] = true;
                        count(&mut by_level[level], &planes, &corners, far);
                    }
                }
            }
            for (k, seen) in kinds_seen.iter().enumerate() {
                tallies[k].draws += usize::from(*seen);
            }
            for (l, seen) in levels_seen.iter().enumerate() {
                by_level[l].draws += usize::from(*seen);
            }
        }
    }
    // **What a cull left out that the frustum holds** (L13's control on
    // the sheets' parts): each remade run's full mesh, its triangles no
    // draw asked for that are not wholly outside one of the planes. L12: a
    // sheet's full-mesh triangle in a cell drawn at any level is drawn.
    let mut left_out = 0usize;
    let draws_all: Vec<Range<usize>> = lists
        .resident
        .scenery
        .iter()
        .chain(&lists.resident.world)
        .map(|draw| draw.faces.start as usize..draw.faces.end as usize)
        .collect();
    for (_, levels, cells) in &prepared.remade {
        let Some((range, triangles)) = levels.first() else {
            continue;
        };
        let mut drawn = vec![false; range.len()];
        for faces in &draws_all {
            for index in faces.start.max(range.start)..faces.end.min(range.end) {
                drawn[index - range.start] = true;
            }
        }
        for ranges in cells {
            let seen = ranges
                .iter()
                .any(|r| draws_all.iter().any(|d| d.start < r.end && r.start < d.end));
            if let (true, Some(full)) = (seen, ranges.first()) {
                for index in full.clone() {
                    drawn[index - range.start] = true;
                }
            }
        }
        if !drawn.iter().any(|d| *d) {
            continue;
        }
        for (t, seen) in triangles.iter().zip(&drawn) {
            if !seen && planes.holds(&t.map(d3)) {
                left_out += 1;
            }
        }
    }
    for translucent in &lists.resident.translucent {
        let index = translucent.face();
        if let Some(kind) = prepared.device_face(client, index, &mut corners) {
            let k = at(kind);
            tallies[k].draws += 1;
            count(&mut tallies[k], &planes, &corners, world_far);
        }
    }
    let stage = at(Kind::Stage);
    for (faces, far) in [(&lists.scenery, f32::INFINITY), (&lists.solid, world_far)] {
        tallies[stage].draws += usize::from(!faces.is_empty());
        for face in faces {
            corners.clear();
            corners.extend(face.positions[..face.corners].iter().map(|p| d3(*p)));
            count(&mut tallies[stage], &planes, &corners, far);
        }
    }
    if let Some(mission) = &client.remade {
        let k = at(Kind::RemadeMechs);
        // The frame's own cull of a remade Mech (`MERCS_REMADE_CULL`), by its
        // reach about its position.
        let reach = crate::modern_shadows::MECH_REACH;
        let culled = crate::remake_mission::view_culled();
        for draw in &lists.remade {
            let low = draw.position.map(|v| (v - reach) as f32);
            let high = draw.position.map(|v| (v + reach) as f32);
            if culled && !frustum.sees_box(low, high) {
                continue;
            }
            let (submitted, inside) = mission.triangles_in(draw, &|c| planes.holds(c));
            tallies[k].draws += 1;
            tallies[k].submitted += submitted;
            tallies[k].inside += inside;
        }
    }
    let mut lines = vec![format!(
        "reach census: {name}: eye ({:.0}, {:.0}, {:.0}); the world pass's far {}; the node cull: {} considered, {} drawn ({} sheets whole), {} beyond the far distance, {} beside, {} behind the near",
        placement.eye.x,
        placement.eye.y,
        placement.eye.z,
        if world_far.is_finite() {
            format!("{world_far:.0}")
        } else {
            "none".to_owned()
        },
        gather.considered,
        gather.drawn,
        gather.whole_sheets,
        gather.beyond_far,
        gather.beside,
        gather.behind_near,
    )];
    let mut total = Tally::default();
    for (kind, tally) in Kind::ALL.iter().zip(&tallies) {
        if tally.submitted == 0 && tally.draws == 0 {
            continue;
        }
        total.draws += tally.draws;
        total.submitted += tally.submitted;
        total.beyond_far += tally.beyond_far;
        total.inside += tally.inside;
        lines.push(line(name, kind.name(), tally));
    }
    lines.push(line(name, "all", &total));
    // L12: where a sheet's levels are in cells, its triangles by level.
    if prepared
        .remade
        .iter()
        .any(|(_, _, cells)| !cells.is_empty())
    {
        for (level, tally) in by_level.iter().enumerate() {
            lines.push(line(name, &format!("remade sheet level {level}"), tally));
        }
    }
    lines.push(format!(
        "reach census: {name}: remade triangles in the frustum that a drawn run's cull left out: {left_out}"
    ));
    lines
}

fn line(view: &str, kind: &str, t: &Tally) -> String {
    let mut s = format!(
        "reach census: {view}: {kind}: {} draws, {} triangles submitted, {} beyond the far distance, {} in the frustum",
        t.draws, t.submitted, t.beyond_far, t.inside
    );
    if t.submitted > 0 {
        let _ = write!(
            s,
            " ({:.1}% of those submitted)",
            100.0 * t.inside as f64 / t.submitted as f64
        );
    }
    s
}

/// The dressing's line, after the view was composed: what its cell cull
/// and its reaches left it to draw.
#[must_use]
pub fn dressing(client: &Client, name: &str) -> Option<String> {
    let dressing = client.dressing.as_ref()?;
    let (triangles, copies) = dressing.last.get();
    Some(format!(
        "reach census: {name}: dressing: {copies} copies, {triangles} triangles submitted (culled by its 100 m cells' boxes and its layers' reaches; not counted per triangle)"
    ))
}

/// **The dressing by layer and level** (L12b, the owner's Q13 of stage 9),
/// after the view was composed: per layer, its instanced draws, copies and
/// triangles, then each level's copies and triangles with the nearest and
/// farthest copy drawn at it, metres from the camera's eye; and the share
/// of the reaches the budget left and the limit they were held to.
#[must_use]
pub fn dressing_detail(client: &Client, name: &str) -> Vec<String> {
    let Some(dressing) = client.dressing.as_ref() else {
        return Vec::new();
    };
    let detail = dressing.last_detail.get();
    let limit = if detail.limit.is_finite() {
        format!("{:.0} m", detail.limit / 100.0)
    } else {
        "none".to_owned()
    };
    let mut lines = vec![format!(
        "reach census: {name}: dressing reaches at {:.0}%, held to {limit}",
        detail.scale * 100.0
    )];
    let names = ["trees", "shrubs", "grass tufts", "rocks", "street props"];
    for (layer, levels) in detail.levels.iter().enumerate() {
        let copies: u64 = levels.iter().map(|l| l.copies).sum();
        let triangles: u64 = levels.iter().map(|l| l.triangles).sum();
        let mut line = format!(
            "reach census: {name}: dressing {}: {} draws, {copies} copies, {triangles} triangles",
            names[layer], detail.draws[layer]
        );
        for (level, tally) in levels.iter().enumerate() {
            let label = ["level 0", "level 1", "level 2", "card"][level];
            if tally.copies == 0 {
                let _ = write!(line, "; {label} none");
            } else {
                let _ = write!(
                    line,
                    "; {label} {} copies, {} triangles, {:.0}-{:.0} m",
                    tally.copies, tally.triangles, tally.nearest, tally.farthest
                );
            }
        }
        lines.push(line);
    }
    lines
}

/// **Every placed body and actor where it stands** (L13's step 1), once
/// for the scene: so a long-range camera can be set at a named thing.
#[must_use]
pub fn listing(client: &Client) -> Vec<String> {
    let world = &client.world;
    let mut names: Vec<(usize, String)> = world
        .placement_faces
        .iter()
        .map(|((resource, key), range)| (range.start, format!("{resource}#{key}")))
        .collect();
    names.sort();
    let name_of = |start: usize| {
        names
            .binary_search_by_key(&start, |(s, _)| *s)
            .ok()
            .map_or("?", |i| names[i].1.as_str())
    };
    let remade = |range: &Range<usize>| {
        client
            .resident_world
            .as_ref()
            .is_some_and(|r| r.remade_covers(range.clone()))
    };
    let mut lines = Vec::new();
    for (i, body) in client.reach.bodies.iter().enumerate() {
        lines.push(format!(
            "reach census: body {i} {}: centre ({:.0}, {:.0}, {:.0}), radius {:.0}, {} faces, {}{}",
            name_of(body.faces.start),
            body.centre.x,
            body.centre.y,
            body.centre.z,
            body.radius,
            body.faces.len(),
            if body.far_scenery {
                "far scenery"
            } else if body.sheet {
                "a terrain sheet"
            } else {
                "a placement"
            },
            if remade(&body.faces) {
                ", drawn remade"
            } else {
                ""
            }
        ));
    }
    for (index, chassis) in client.actor_chassis.iter().enumerate() {
        let (position, _, _) = client.live_placement_with_pitch(index);
        lines.push(format!(
            "reach census: actor {index} {chassis}: at ({:.0}, {:.0}, {:.0}){}",
            position.x,
            position.y,
            position.z,
            if client
                .remade
                .as_ref()
                .is_some_and(|mission| mission.draws(chassis))
            {
                ", drawn remade"
            } else {
                ""
            }
        ));
    }
    for (task, entry) in world.path_tasks.iter().zip(&client.moving_faces) {
        lines.push(format!(
            "reach census: path task {}#{}: baked centre ({:.0}, {:.0}, {:.0}), radius {:.0}",
            task.resource, task.key, entry.centre.x, entry.centre.y, entry.centre.z, entry.radius
        ));
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The frustum's planes keep what is ahead and inside the field, drop
    /// what lies wholly behind the near plane or past one side, and count a
    /// triangle that straddles the view as in.
    #[test]
    fn the_planes_hold_what_the_view_can_see() {
        let frustum = reach::Frustum::looking(
            Vec3::new(0.0, 0.0, 0.0),
            Vec3::new(0.0, 0.0, 1.0),
            std::f32::consts::FRAC_PI_2,
            1.0,
        );
        let planes = Planes::of(&frustum);
        let ahead = [
            [0.0, 0.0, 1_000.0],
            [10.0, 0.0, 1_000.0],
            [0.0, 10.0, 1_000.0],
        ];
        assert!(planes.holds(&ahead));
        let behind = ahead.map(|p| [p[0], p[1], -p[2]]);
        assert!(!planes.holds(&behind));
        let beside = [
            [2_000.0, 0.0, 1_000.0],
            [2_100.0, 0.0, 1_000.0],
            [2_000.0, 5.0, 900.0],
        ];
        assert!(!planes.holds(&beside), "past the right side");
        let across = [
            [-2_000.0, 0.0, 1_000.0],
            [2_000.0, 0.0, 1_000.0],
            [0.0, 5.0, 1_000.0],
        ];
        assert!(planes.holds(&across), "straddling the view");
        let near = [[0.0, 0.0, 50.0], [1.0, 0.0, 50.0], [0.0, 1.0, 50.0]];
        assert!(!planes.holds(&near), "nearer than the near plane");
        assert!(planes.beyond(&ahead, 900.0));
        assert!(!planes.beyond(&ahead, 1_100.0));
        assert!(!planes.beyond(&ahead, f32::INFINITY));
        let mut tally = Tally::default();
        let quad = [
            [0.0, 0.0, 500.0],
            [1.0, 0.0, 500.0],
            [1.0, 1.0, 500.0],
            [0.0, 1.0, 500.0],
        ];
        count(&mut tally, &planes, &quad, f32::INFINITY);
        count(&mut tally, &planes, &behind, f32::INFINITY);
        count(&mut tally, &planes, &ahead, 900.0);
        assert_eq!(
            tally,
            Tally {
                draws: 0,
                submitted: 4,
                beyond_far: 1,
                inside: 2
            }
        );
    }
}
