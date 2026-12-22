//! **The campaign's turned boxes** (ADR 0203, amended for `RULE` 102; the
//! owner's answer after FREB: "Yes, the campaign too", under both presets).
//!
//! Both original builds box a kind-0 or kind-1 node by its turned vertices'
//! world box, for shots, a Mech's movement and the support alike
//! (`mercs_app::turned_boxes`). A piece turned off the world's axes so
//! collides, and holds a Mech up, over the axis-aligned box round it. This
//! is the census of every such piece in the campaign's scenes, as a
//! mission's world is assembled for a flight (`world_repair::options`, both
//! presets' columns), measured honestly: the world box's reach beyond the
//! footprint the piece draws, and for a tilted piece how far over its drawn
//! top the world box's top stands.
//!
//! Archive tests: `MERCS_PRJ` names the archive. `TURNED_BOXES_DUMP=<dir>`
//! writes each piece, its own box and the faces drawn round it, for a plot.
//!
//! ```text
//! cargo test --release -p mercs-session --test turned_boxes -- --ignored --nocapture
//! ```

// A test may measure by the system's own functions; the crates may not (ADR 0317).
#![allow(clippy::disallowed_methods)]

use std::collections::{BTreeMap, HashMap};
use std::fmt::Write as _;

use mercs_app::turned_boxes::TurnedBoxes;
use mercs_app::world::MissionWorld;
use mercs_campaign::ruleset::Ruleset;
use mercs_session::rules::FlightRules;
use mercs_sim::movement::Vector3;

fn archive() -> Vec<u8> {
    let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ names the archive");
    std::fs::read(&path).expect("the archive")
}

/// The scene's world as a flight under `ruleset` assembles it, with its
/// turned boxes measured as `turned` says.
fn world(
    bytes: &[u8],
    closure: &[(String, Vec<u8>)],
    ruleset: Ruleset,
    turned: TurnedBoxes,
) -> MissionWorld {
    let rules = FlightRules::of(ruleset);
    let options = mercs_app::world_repairs::AssembleOptions {
        turned_boxes: turned,
        ..mercs_session::world_repair::options(&rules)
    };
    mercs_app::world::assemble_with(bytes, closure, options)
}

/// Each placement's `POLY` name, by its resource (upper-cased) and its
/// authored instance key.
fn poly_names(bytes: &[u8], closure: &[(String, Vec<u8>)]) -> HashMap<(String, i16), String> {
    let group = mercs_formats::prj_directory::parse_group(bytes, "POLY").expect("POLY");
    let names: HashMap<u16, &str> = group
        .symbols
        .iter()
        .map(|s| (s.resource_id, s.name.as_str()))
        .collect();
    let mut out = HashMap::new();
    for resource in mercs_assets::scene::resolve_closure(closure) {
        let Some(resolution) = &resource.resolution else {
            continue;
        };
        for placement in &resolution.placements {
            let record = &placement.record;
            let name = u16::try_from(record.geometry_id)
                .ok()
                .and_then(|id| names.get(&id))
                .map_or_else(|| format!("#{}", record.geometry_id), |n| (*n).to_owned());
            out.insert(
                (
                    resource.name.to_ascii_uppercase(),
                    record.authored_instance_key,
                ),
                name,
            );
        }
    }
    out
}

/// A point in the ground plane, in world units.
type P2 = [f64; 2];

/// The convex hull of `points`, counter-clockwise (Andrew's monotone chain).
fn hull(points: &[P2]) -> Vec<P2> {
    let mut p: Vec<P2> = points.to_vec();
    p.sort_by(|a, b| a[0].total_cmp(&b[0]).then(a[1].total_cmp(&b[1])));
    p.dedup_by(|a, b| (a[0] - b[0]).abs() < 1e-6 && (a[1] - b[1]).abs() < 1e-6);
    if p.len() < 3 {
        return p;
    }
    let cross = |o: P2, a: P2, b: P2| (a[0] - o[0]) * (b[1] - o[1]) - (a[1] - o[1]) * (b[0] - o[0]);
    let mut lower: Vec<P2> = Vec::new();
    for &q in &p {
        while lower.len() >= 2 && cross(lower[lower.len() - 2], lower[lower.len() - 1], q) <= 0.0 {
            lower.pop();
        }
        lower.push(q);
    }
    let mut upper: Vec<P2> = Vec::new();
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

fn area(polygon: &[P2]) -> f64 {
    let n = polygon.len();
    (0..n)
        .map(|i| {
            let (a, b) = (polygon[i], polygon[(i + 1) % n]);
            a[0] * b[1] - b[0] * a[1]
        })
        .sum::<f64>()
        .abs()
        / 2.0
}

/// How far `q` lies outside the convex polygon `polygon` (0 inside).
fn outside(polygon: &[P2], q: P2) -> f64 {
    let n = polygon.len();
    let inside = (0..n).all(|i| {
        let (a, b) = (polygon[i], polygon[(i + 1) % n]);
        (b[0] - a[0]) * (q[1] - a[1]) - (b[1] - a[1]) * (q[0] - a[0]) >= -1e-9
    });
    if inside {
        return 0.0;
    }
    (0..n)
        .map(|i| {
            let (a, b) = (polygon[i], polygon[(i + 1) % n]);
            let d = [b[0] - a[0], b[1] - a[1]];
            let len2 = (d[0] * d[0] + d[1] * d[1]).max(1e-12);
            let t = (((q[0] - a[0]) * d[0] + (q[1] - a[1]) * d[1]) / len2).clamp(0.0, 1.0);
            let c = [a[0] + d[0] * t, a[1] + d[1] * t];
            ((q[0] - c[0]).powi(2) + (q[1] - c[1]).powi(2)).sqrt()
        })
        .fold(f64::MAX, f64::min)
}

/// The height of the highest of `faces` over `(x, z)`, if any covers it.
fn top_of(faces: &[[Vector3; 3]], x: f64, z: f64) -> Option<f64> {
    let mut best: Option<f64> = None;
    for [a, b, c] in faces {
        let (ax, az, bx, bz, cx, cz) = (
            f64::from(a.x),
            f64::from(a.z),
            f64::from(b.x),
            f64::from(b.z),
            f64::from(c.x),
            f64::from(c.z),
        );
        let det = (bz - cz) * (ax - cx) + (cx - bx) * (az - cz);
        if det.abs() < 1e-9 {
            continue;
        }
        let l1 = ((bz - cz) * (x - cx) + (cx - bx) * (z - cz)) / det;
        let l2 = ((cz - az) * (x - cx) + (ax - cx) * (z - cz)) / det;
        let l3 = 1.0 - l1 - l2;
        if l1 < -1e-6 || l2 < -1e-6 || l3 < -1e-6 {
            continue;
        }
        let y = l1 * f64::from(a.y) + l2 * f64::from(b.y) + l3 * f64::from(c.y);
        best = Some(best.map_or(y, |b: f64| b.max(y)));
    }
    best
}

fn upward(face: &[Vector3; 3]) -> bool {
    let [a, b, c] = face;
    (b.z - a.z) * (c.x - a.x) - (b.x - a.x) * (c.z - a.z) > 0.0
}

/// **One turned piece, measured.**
struct Piece {
    resource: String,
    key: i16,
    poly: String,
    support: bool,
    /// Moved by a path task: its box is re-measured as it moves, and the
    /// own frame leaves it alone.
    moved: bool,
    centre: Vector3,
    /// The turn about `y` of the frame axis nearest the ground's, and how
    /// far its most upright axis leans off `y`, in degrees.
    yaw: f64,
    tilt: f64,
    /// Its own box's extents along its own axes, in metres.
    own: [f64; 3],
    min: Vector3,
    max: Vector3,
    corners: Vec<Vector3>,
    /// The farthest the world box's footprint reaches beyond the piece's
    /// own (its eight corners' hull in the ground plane), in metres.
    reach: f64,
    /// The world box's footprint less the piece's own, in square metres.
    extra: f64,
    /// The most the world box's top stands over the piece's own top
    /// anywhere over its footprint, in metres: a tilted piece's.
    lift: f64,
    /// The world box's farthest corner from the piece, 30 cm in from it:
    /// what holds a Mech up there under each measure (`None`, nothing
    /// within reach), and whether a level shot through it at the box's
    /// middle height meets the piece.
    corner: P2,
    held_world: f32,
    held_own: f32,
    shot_world: bool,
    shot_own: bool,
    /// The own box's corners outside the world box (checked to hold
    /// nothing up there).
    beyond: usize,
}

/// The box of `pair`'s drawn faces along its placement frame's axes: its
/// eight corners (corner `i` takes axis `k`'s high end where bit `k` is
/// set, as `mercs_app::turned_boxes::own_box` orders them) and its twelve
/// faces wound out. `None` when it draws nothing.
fn own_frame_box(
    world: &MissionWorld,
    pair: &(String, i16),
) -> Option<(Vec<Vector3>, Vec<[Vector3; 3]>)> {
    let frame = world.placement_frames.get(pair)?.rows;
    let axes: [[f64; 3]; 3] = std::array::from_fn(|c| {
        let v = [frame[0][c], frame[1][c], frame[2][c]];
        let n = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt().max(1e-12);
        [v[0] / n, v[1] / n, v[2] / n]
    });
    let mut low = [f64::MAX; 3];
    let mut high = [f64::MIN; 3];
    for face in &world.faces[world.placement_faces.get(pair)?.clone()] {
        for p in &face.positions[..face.corners] {
            for (k, a) in axes.iter().enumerate() {
                let d = f64::from(p.x) * a[0] + f64::from(p.y) * a[1] + f64::from(p.z) * a[2];
                low[k] = low[k].min(d);
                high[k] = high[k].max(d);
            }
        }
    }
    if low[0] > high[0] {
        return None;
    }
    let corners: Vec<Vector3> = (0..8)
        .map(|i| {
            let pick = |k: usize| if i & (1 << k) != 0 { high[k] } else { low[k] };
            let (u, v, w) = (pick(0), pick(1), pick(2));
            let c = |k: usize| (u * axes[0][k] + v * axes[1][k] + w * axes[2][k]) as f32;
            Vector3 {
                x: c(0),
                y: c(1),
                z: c(2),
            }
        })
        .collect();
    let centre = corners.iter().fold([0.0f32; 3], |s, c| {
        [s[0] + c.x / 8.0, s[1] + c.y / 8.0, s[2] + c.z / 8.0]
    });
    let mut faces = Vec::new();
    for quad in [
        [0, 2, 6, 4],
        [1, 3, 7, 5],
        [0, 1, 5, 4],
        [2, 3, 7, 6],
        [0, 1, 3, 2],
        [4, 5, 7, 6],
    ] {
        let [a, b, c, d] = quad.map(|i| corners[i]);
        let middle = [
            (a.x + b.x + c.x + d.x) / 4.0,
            (a.y + b.y + c.y + d.y) / 4.0,
            (a.z + b.z + c.z + d.z) / 4.0,
        ];
        let out = [
            middle[0] - centre[0],
            middle[1] - centre[1],
            middle[2] - centre[2],
        ];
        for t in [[a, b, c], [a, c, d]] {
            let n = [
                (t[1].y - t[0].y) * (t[2].z - t[0].z) - (t[1].z - t[0].z) * (t[2].y - t[0].y),
                (t[1].z - t[0].z) * (t[2].x - t[0].x) - (t[1].x - t[0].x) * (t[2].z - t[0].z),
                (t[1].x - t[0].x) * (t[2].y - t[0].y) - (t[1].y - t[0].y) * (t[2].x - t[0].x),
            ];
            let facing = n[0] * out[0] + n[1] * out[1] + n[2] * out[2];
            faces.push(if facing >= 0.0 { t } else { [t[0], t[2], t[1]] });
        }
    }
    Some((corners, faces))
}

/// **One turned box collider measured**: `pair` in `world` (both builds'
/// world box) and, for a piece that stands still, in `own_world` (its own
/// frame's); a piece a path task moves (`own_world` `None`) keeps its world
/// box under either.
fn measure(
    world: &MissionWorld,
    own_world: Option<&MissionWorld>,
    names: &HashMap<(String, i16), String>,
    pair: &(String, i16),
) -> Piece {
    let index_in = |w: &MissionWorld, own: bool| {
        (0..w.scenery.len())
            .find(|&i| &w.scenery_keys[i] == pair && w.scenery[i].polygons.is_some() == own)
            .expect("the piece")
    };
    let world_index = index_in(world, false);
    let target = &world.scenery[world_index];
    let (resource, key) = pair.clone();
    let (corners, faces) = own_frame_box(world, pair).expect("the piece draws");
    let footprint = hull(
        &corners
            .iter()
            .map(|c| [f64::from(c.x), f64::from(c.z)])
            .collect::<Vec<_>>(),
    );
    let (min, max) = (target.min, target.max);
    let r = [
        [f64::from(min.x), f64::from(min.z)],
        [f64::from(min.x), f64::from(max.z)],
        [f64::from(max.x), f64::from(min.z)],
        [f64::from(max.x), f64::from(max.z)],
    ];
    let (mut reach, mut corner) = (0.0f64, r[0]);
    for q in r {
        let d = outside(&footprint, q);
        if d > reach {
            reach = d;
            corner = q;
        }
    }
    let world_area = f64::from(max.x - min.x) * f64::from(max.z - min.z);
    let extra = (world_area - area(&footprint)) / 1e4;
    // The world box's top over the piece's own top, sampled over its
    // footprint.
    let tops: Vec<[Vector3; 3]> = faces.iter().copied().filter(upward).collect();
    let mut lift = 0.0f64;
    let steps = 60;
    for i in 0..=steps {
        for j in 0..=steps {
            let x = f64::from(min.x) + f64::from(max.x - min.x) * f64::from(i) / f64::from(steps);
            let z = f64::from(min.z) + f64::from(max.z - min.z) * f64::from(j) / f64::from(steps);
            if let Some(y) = top_of(&tops, x, z) {
                lift = lift.max(f64::from(max.y) - y);
            }
        }
    }
    // 30 cm in from the farthest corner, toward the box's middle.
    let inward = |v: f64, lo: f32, hi: f32| {
        let mid = (f64::from(lo) + f64::from(hi)) / 2.0;
        v + (mid - v).signum() * 30.0
    };
    let corner = [
        inward(corner[0], min.x, max.x),
        inward(corner[1], min.z, max.z),
    ];
    let (cx, cz) = (corner[0] as f32, corner[1] as f32);
    let held_world = world.support.height_below(cx, cz, max.y + 50.0);
    let held_own = own_world.map_or(held_world, |w| w.support.height_below(cx, cz, max.y + 50.0));
    // Where the own box's corners stand outside the world box (a piece
    // that is not itself a box), the own frame holds nothing up that the
    // world box did not: the support stays within the world box.
    let beyond = own_world.map_or(0, |w| {
        corners
            .iter()
            .filter(|c| c.x < min.x - 50.0 || c.x > max.x + 50.0 || c.z < min.z - 50.0 || c.z > max.z + 50.0)
            .inspect(|c| {
                let (world_y, own_y) = (
                    world.support.height_below(c.x, c.z, max.y + 50.0),
                    w.support.height_below(c.x, c.z, max.y + 50.0),
                );
                assert!(
                    own_y <= world_y + 1.0,
                    "{pair:?}: held at {own_y} beyond its world box, where the world box holds {world_y}"
                );
            })
            .count()
    });
    // A level shot through the corner along the box's longer ground side.
    let mid_y = (min.y + max.y) / 2.0;
    let along_x = max.x - min.x >= max.z - min.z;
    let (from, to) = if along_x {
        (
            Vector3 {
                x: min.x - 500.0,
                y: mid_y,
                z: cz,
            },
            Vector3 {
                x: max.x + 500.0,
                y: mid_y,
                z: cz,
            },
        )
    } else {
        (
            Vector3 {
                x: cx,
                y: mid_y,
                z: min.z - 500.0,
            },
            Vector3 {
                x: cx,
                y: mid_y,
                z: max.z + 500.0,
            },
        )
    };
    let shot_world = mercs_sim::projectiles::segment_hit(
        from,
        to,
        &world.scenery[world_index],
        &world.scenery_polygons,
    )
    .is_some();
    let shot_own = own_world.map_or(shot_world, |w| {
        mercs_sim::projectiles::segment_hit(
            from,
            to,
            &w.scenery[index_in(w, true)],
            &w.scenery_polygons,
        )
        .is_some()
    });
    // The frame's axes from the box's own edges.
    let frame = world.placement_frames[pair].rows;
    let axes: [[f64; 3]; 3] = std::array::from_fn(|c| {
        let v = [frame[0][c], frame[1][c], frame[2][c]];
        let n = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt().max(1e-12);
        [v[0] / n, v[1] / n, v[2] / n]
    });
    let up = (0..3)
        .max_by(|&a, &b| axes[a][1].abs().total_cmp(&axes[b][1].abs()))
        .unwrap_or(1);
    let tilt = axes[up][1].abs().clamp(0.0, 1.0).acos().to_degrees();
    let flat = (0..3).find(|&a| a != up).unwrap_or(0);
    let yaw = axes[flat][2].atan2(axes[flat][0]).to_degrees();
    let mut own = [0.0f64; 3];
    for (axis, extent) in axes.iter().zip(own.iter_mut()) {
        let along = corners.iter().map(|c| {
            f64::from(c.x) * axis[0] + f64::from(c.y) * axis[1] + f64::from(c.z) * axis[2]
        });
        let (lo, hi) = along.fold((f64::MAX, f64::MIN), |(lo, hi), v| (lo.min(v), hi.max(v)));
        *extent = (hi - lo) / 100.0;
    }
    Piece {
        poly: names
            .get(&(resource.clone(), key))
            .cloned()
            .unwrap_or_else(|| "?".to_owned()),
        resource,
        key,
        support: target.contributes_support,
        moved: own_world.is_none(),
        centre: target.sphere_centre,
        yaw,
        tilt,
        own,
        min,
        max,
        corners,
        reach: reach / 100.0,
        extra,
        lift: lift / 100.0,
        corner,
        held_world,
        held_own,
        shot_world,
        shot_own,
        beyond,
    }
}

/// The faces drawn within `margin` units of any of `pieces`' world boxes,
/// each with the piece it belongs to, if one.
fn faces_round(world: &MissionWorld, pieces: &[Piece], margin: f32) -> String {
    let mut owner: HashMap<usize, String> = HashMap::new();
    for piece in pieces {
        if let Some(range) = world
            .placement_faces
            .get(&(piece.resource.clone(), piece.key))
        {
            for i in range.clone() {
                owner.insert(i, format!("{}:{}", piece.resource, piece.key));
            }
        }
    }
    let mut out = String::from("piece\tr\tg\tb\tpoints\n");
    for (i, face) in world.faces.iter().enumerate() {
        let points = &face.positions[..face.corners];
        let (mut x0, mut x1, mut z0, mut z1) = (f32::MAX, f32::MIN, f32::MAX, f32::MIN);
        for p in points {
            x0 = x0.min(p.x);
            x1 = x1.max(p.x);
            z0 = z0.min(p.z);
            z1 = z1.max(p.z);
        }
        let near = pieces.iter().any(|piece| {
            x1 >= piece.min.x - margin
                && x0 <= piece.max.x + margin
                && z1 >= piece.min.z - margin
                && z0 <= piece.max.z + margin
        });
        if !near {
            continue;
        }
        let [r, g, b] = face.albedo;
        let _ = write!(
            out,
            "{}\t{r}\t{g}\t{b}\t",
            owner.get(&i).map_or("-", String::as_str)
        );
        for p in points {
            let _ = write!(out, "{:.1},{:.1},{:.1};", p.x, p.y, p.z);
        }
        out.push('\n');
    }
    out
}

/// **Every turned box collider in the campaign, measured** (the census the
/// owner asked to see before the campaign's turned boxes change, `RULE`
/// 102). Both presets' worlds turn the same pieces; each is printed with its
/// `POLY`, where it stands, its turn and tilt, its own extents, the world
/// box's reach beyond its drawn footprint and the floor area that adds,
/// the world box's top over its drawn top (a tilted piece's), and at the
/// world box's farthest corner what holds a Mech up and whether a level
/// shot meets the piece, under the world box (both builds') and the own
/// frame's.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn the_campaigns_turned_boxes() {
    let bytes = archive();
    let resources = mercs_assets::mission_runtime::bwd_resources(&bytes);
    let dump = std::env::var("TURNED_BOXES_DUMP").ok();
    let mut table = String::from(
        "scene\tresource\tkey\tpoly\tsupport\tmoved\tcx\tcy\tcz\tyaw\ttilt\town_a\town_b\town_c\t\
         min\tmax\treach\textra\tlift\tcorner\theld_world\theld_own\tshot_world\tshot_own\tcorners\n",
    );
    let mut by_scene: BTreeMap<String, usize> = BTreeMap::new();
    let (mut standing_pieces, mut moved_pieces, mut standing_scenes) = (0, 0, 0);
    let mut beyond_pieces = 0;
    let (mut reaching, mut lifted, mut held_changes, mut shot_changes) = (0, 0, 0, 0);
    for scene in mercs_assets::mission_runtime::mission_scenes(&resources) {
        let closure = mercs_assets::mission_runtime::closure_of(&resources, &scene);
        let own = world(&bytes, &closure, Ruleset::ENHANCED, TurnedBoxes::OwnFrame);
        let own_classic = world(&bytes, &closure, Ruleset::CLASSIC, TurnedBoxes::OwnFrame);
        let turned = |w: &MissionWorld| -> Vec<(String, i16)> {
            w.turned_boxes
                .iter()
                .map(|&i| w.scenery_keys[i].clone())
                .collect()
        };
        assert_eq!(
            turned(&own),
            turned(&own_classic),
            "{scene}: both presets turn the same pieces"
        );
        // Every box collider turned off the world's axes (any axis off a
        // world axis, as `own_box` reads a frame), and whether a path task
        // moves it.
        let boxed = world(&bytes, &closure, Ruleset::ENHANCED, TurnedBoxes::World);
        assert!(boxed.turned_boxes.is_empty());
        let mut turned: Vec<((String, i16), bool)> = Vec::new();
        for (i, target) in boxed.scenery.iter().enumerate() {
            if target.polygons.is_some() {
                continue;
            }
            let pair = &boxed.scenery_keys[i];
            let Some(frame) = boxed.placement_frames.get(pair) else {
                continue;
            };
            let r = frame.rows;
            let off_axis = (0..3).any(|c| {
                let v = [r[0][c], r[1][c], r[2][c]];
                let n = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt().max(1e-12);
                !v.iter().any(|x| ((x / n).abs() - 1.0).abs() <= 1e-4)
            });
            if !off_axis {
                continue;
            }
            let moved = boxed.path_tasks.iter().any(|task| {
                task.resource.eq_ignore_ascii_case(&pair.0) && task.subtree.contains(&pair.1)
            });
            turned.push((pair.clone(), moved));
        }
        let standing: Vec<(String, i16)> = turned
            .iter()
            .filter(|t| !t.1)
            .map(|t| t.0.clone())
            .collect();
        assert_eq!(
            standing,
            own.turned_boxes
                .iter()
                .map(|&i| own.scenery_keys[i].clone())
                .collect::<Vec<_>>(),
            "{scene}: the own frame measures every standing turned box and no other"
        );
        if turned.is_empty() {
            continue;
        }
        let names = poly_names(&bytes, &closure);
        let pieces: Vec<Piece> = turned
            .iter()
            .map(|(pair, moved)| measure(&boxed, (!moved).then_some(&own), &names, pair))
            .collect();
        by_scene.insert(scene.clone(), pieces.len());
        let moving = pieces.iter().filter(|p| p.moved).count();
        println!(
            "{scene}: {} turned, {} standing, {moving} moved by a path task",
            pieces.len(),
            pieces.len() - moving
        );
        standing_pieces += pieces.len() - moving;
        moved_pieces += moving;
        if moving < pieces.len() {
            standing_scenes += 1;
        }
        for p in &pieces {
            let corners: String = p
                .corners
                .iter()
                .map(|c| format!("{:.1},{:.1},{:.1};", c.x, c.y, c.z))
                .collect();
            let _ = writeln!(
                table,
                "{scene}\t{}\t{}\t{}\t{}\t{}\t{:.1}\t{:.1}\t{:.1}\t{:.2}\t{:.2}\t{:.2}\t{:.2}\t{:.2}\t\
                 {:.1},{:.1},{:.1}\t{:.1},{:.1},{:.1}\t{:.2}\t{:.1}\t{:.2}\t{:.1},{:.1}\t{:.1}\t{:.1}\t{}\t{}\t{corners}",
                p.resource,
                p.key,
                p.poly,
                u8::from(p.support),
                u8::from(p.moved),
                p.centre.x,
                p.centre.y,
                p.centre.z,
                p.yaw,
                p.tilt,
                p.own[0],
                p.own[1],
                p.own[2],
                p.min.x,
                p.min.y,
                p.min.z,
                p.max.x,
                p.max.y,
                p.max.z,
                p.reach,
                p.extra,
                p.lift,
                p.corner[0],
                p.corner[1],
                p.held_world,
                p.held_own,
                u8::from(p.shot_world),
                u8::from(p.shot_own),
            );
            if p.moved {
                println!(
                    "    {}:{} {} moves (path task), at load at ({:.0}, {:.1}, {:.0}) m, yaw {:.1} tilt {:.1}, \
                     own {:.1} x {:.1} x {:.1} m, world {:.1} x {:.1} x {:.1} m; reach {:.1} m, lift {:.1} m: unchanged",
                    p.resource,
                    p.key,
                    p.poly,
                    p.centre.x / 100.0,
                    p.centre.y / 100.0,
                    p.centre.z / 100.0,
                    p.yaw,
                    p.tilt,
                    p.own[0],
                    p.own[1],
                    p.own[2],
                    (p.max.x - p.min.x) / 100.0,
                    (p.max.y - p.min.y) / 100.0,
                    (p.max.z - p.min.z) / 100.0,
                    p.reach,
                    p.lift,
                );
                continue;
            }
            reaching += usize::from(p.reach > 1.0);
            beyond_pieces += usize::from(p.beyond > 0);
            lifted += usize::from(p.lift > 0.5);
            held_changes += usize::from((p.held_world - p.held_own).abs() > 10.0);
            shot_changes += usize::from(p.shot_world != p.shot_own);
            println!(
                "    {}:{} {} ({}) at ({:.0}, {:.1}, {:.0}) m, yaw {:.1} tilt {:.1}, own {:.1} x {:.1} x {:.1} m, \
                 world {:.1} x {:.1} x {:.1} m; reach {:.1} m, extra {:.0} m2, lift {:.1} m; \
                 at the far corner held {:.1} m (world) / {:.1} m (own), shot {} / {}",
                p.resource,
                p.key,
                p.poly,
                if p.support { "kind 0" } else { "kind 1" },
                p.centre.x / 100.0,
                p.centre.y / 100.0,
                p.centre.z / 100.0,
                p.yaw,
                p.tilt,
                p.own[0],
                p.own[1],
                p.own[2],
                (p.max.x - p.min.x) / 100.0,
                (p.max.y - p.min.y) / 100.0,
                (p.max.z - p.min.z) / 100.0,
                p.reach,
                p.extra,
                p.lift,
                p.held_world / 100.0,
                p.held_own / 100.0,
                if p.shot_world { "stops" } else { "passes" },
                if p.shot_own { "stops" } else { "passes" },
            );
        }
        if let Some(dir) = &dump {
            let path = format!("{dir}/{scene}-faces.tsv");
            std::fs::write(&path, faces_round(&own, &pieces, 4_000.0)).expect("the faces");
        }
    }
    if let Some(dir) = &dump {
        std::fs::write(format!("{dir}/pieces.tsv"), &table).expect("the pieces");
    }
    let pieces: usize = by_scene.values().sum();
    println!(
        "census: {pieces} turned box colliders in {} campaign scenes: {moved_pieces} moved by a path \
         task (left as they are), {standing_pieces} standing in {standing_scenes} scenes (the own \
         frame's); of these {reaching} reach over 1 m beyond their drawn footprint, {lifted} stand \
         over 0.5 m above their drawn top, and at the far corner {held_changes} hold a Mech at \
         another height and {shot_changes} meet a shot differently",
        by_scene.len()
    );
    assert_eq!(
        (
            pieces,
            by_scene.len(),
            moved_pieces,
            standing_pieces,
            standing_scenes
        ),
        (50, 15, 24, 26, 8)
    );
    assert_eq!(
        held_changes, standing_pieces,
        "every standing piece's far corner changes"
    );
    println!(
        "{beyond_pieces} standing pieces' own boxes reach past their world box at a corner; none holds a Mech up there"
    );
}
