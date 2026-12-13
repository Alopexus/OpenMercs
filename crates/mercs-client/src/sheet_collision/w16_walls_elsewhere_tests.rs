// W16: W15's walk-and-jump check on the maps its steep-face census flagged
// (the owner's Q19 of stage 10: "We'll likely want to test and verify that,
// though if the same condition is now held for other maps, we should be
// alright"; his condition on W15's upward-face rule: "as long as it doesn't
// allow the player or AI to go out of bounds").
//
// W15's census (mercs-app's world_collision::the_support_s_steep_upward_faces)
// counts the steep upward support faces (winding normal y above zero and
// under 0.7071: stood on, not walkable) within the support's ten-metre band
// over the surface under them. Here each such face, per scene, is a wall
// (faces of one collider within one 40 m cell taken together), and from in
// front of it, out along its facing (20 m and 50 m out, head on and 30
// degrees either side), a Mech walks into it at full throttle, hops at it
// three times (jets 60 ticks, walk 540), and runs W15's jump sequence at it
// (jump 300 ticks at full throttle, walk 300, turn a quarter and jump, walk,
// turn back and jump, walk). After each run it waits until it is down and
// walks away (turned about, 600 ticks; where that is blocked, a quarter
// either way and ahead). Each run comes from the Mech as it was built, every
// AI parked far off; a start inside geometry is skipped. Counted per wall:
// runs, escapes, stuck actors, how high the actor stood (supported) over
// the start's ground, and how many runs stood more than 3 m and 30 m up.
//
// A run **escapes** when the actor
// - is inside geometry, asked every 10 ticks and at the end: R12's own test
//   (`spawn_clear::enclosures` under `SpawnClear::Geometry`: inside a box,
//   or under a polygon surface it is behind beyond the support's band, a
//   hollow excepted), or stricter, behind any upward face more than the band
//   over its feet (`inside_of`: R12's hollow exception reads the space
//   behind a lone steep face, mcc2's canyon wall, as a hollow);
// - is under the ground: more than a metre under the ground straight under
//   it (the relief's surface there, else the floor plane), with no upward
//   surface within a metre under its feet (lut2's and lut5's craters are
//   dug under the floor plane), for over ten ticks; or
// - leaves an enclosure: on a scene `enclosure` gives a footprint, out of
//   it. None of the flagged maps is walled in plan (W16's census: mcc2's
//   canyon wall is a 239 m sheet, rec1's mountains, buz1's mesa and wol's
//   hills stand apart), so this reads nothing there; standing high is the
//   rim's test (an actor on a canyon's rim stood over 30 m).
// A run is **stuck** when it is never down, or no direction of the walk
// away moves it 5 m. The detector's control (`detector_control`) puts the
// player under the tallest collider's upward face per scene and case: the
// inside test must fire there.
//
// **Cases**: Classic (the archive's geometry, flat floor); Enhanced over
// the archive's geometry (its relief on, no remade sheet); Enhanced over
// the remade sheets where `MERCS_WORLD_ASSETS_DIR` places any in the scene.
// **Chassis**: the player's Catapult, and each distinct AI Mech chassis the
// scene carries (the jump-jetted ones and the fastest without), with the
// map's gravity and climb divisor, driven through the same integration and
// world sweep the AI's tick uses.
//
// **The AI's own decisions** (`W16_MODE=fight`): the mission run as built,
// the player idle but set beside each AI actor in turn every 2,000 ticks
// (`W16_SHUTTLE=off`: idle at its start), every AI ground actor checked
// every 15 ticks for the same escapes (R12's test), its spells off the
// ground, its samples on a steep face and its highest point over its start.
//
// W16_MODE=census|runs|fight|jumpcheck|probe (default census);
// W16_SCENES=a,b,... (default the flagged list);
// W16_CASES=classic,enhanced,remade; W16_CHASSIS=player|ai|all;
// W16_WALLS=<limit per scene>; W16_RULE=before (W15's control);
// W16_TICKS (the fight's, default 20000); W16_TRACE=x,z (every 30 ticks of
// the runs from that start); W16_PROBE=collider,x0,z0,x1,z1 (the faces over
// a line); W16_OUT=<folder> writes walls.tsv, runs.tsv and fight.tsv.
use super::*;
use mercs_campaign::ruleset::Ruleset;
use mercs_sim::mech::{MechInput, MechState};
use mercs_sim::mission_runtime::MissionRuntime;
use mercs_sim::spawn_clear::{self, SpawnClear};
use std::collections::{BTreeMap, HashMap};
use std::fmt::Write as _;

/// W15's census's flagged maps (its report and the owner's Q19): the most
/// steep upward faces within the band.
const FLAGGED: &[&str] = &[
    "mcc2scn1", "out1scn1", "out2scn1", "out3scn1", "out4scn1", "lut2scn1", "lut5scn1", "mcc5scn1",
    "buz1scn1", "mcc1scn1", "rec1scn1", "wol1scn1", "wol3scn1", "wol5scn1",
];

/// The steep band: the ground contact's 45 degrees (W15's census).
const STEEP: f32 = std::f32::consts::FRAC_1_SQRT_2;

/// Standing more than this over the start's ground (on a roof, a hilltop,
/// a wall's top): flagged for a look, not an escape.
const HIGH: f32 = 3_000.0;

fn env_list(name: &str) -> Option<Vec<String>> {
    std::env::var(name).ok().map(|v| {
        v.split(',')
            .map(|s| s.trim().to_owned())
            .filter(|s| !s.is_empty())
            .collect()
    })
}

fn unit_normal(p: &[Vector3; 3]) -> Vector3 {
    let [a, b, c] = p;
    let (e1, e2) = (
        (b.x - a.x, b.y - a.y, b.z - a.z),
        (c.x - a.x, c.y - a.y, c.z - a.z),
    );
    let n = (
        e1.1 * e2.2 - e1.2 * e2.1,
        e1.2 * e2.0 - e1.0 * e2.2,
        e1.0 * e2.1 - e1.1 * e2.0,
    );
    let l = (n.0 * n.0 + n.1 * n.1 + n.2 * n.2)
        .sqrt()
        .max(f32::MIN_POSITIVE);
    Vector3 {
        x: n.0 / l,
        y: n.1 / l,
        z: n.2 / l,
    }
}

fn area(p: &[Vector3; 3]) -> f32 {
    let [a, b, c] = p;
    let (e1, e2) = (
        (b.x - a.x, b.y - a.y, b.z - a.z),
        (c.x - a.x, c.y - a.y, c.z - a.z),
    );
    let n = (
        e1.1 * e2.2 - e1.2 * e2.1,
        e1.2 * e2.0 - e1.0 * e2.2,
        e1.0 * e2.1 - e1.1 * e2.0,
    );
    0.5 * (n.0 * n.0 + n.1 * n.1 + n.2 * n.2).sqrt()
}

fn centroid(p: &[Vector3; 3]) -> Vector3 {
    Vector3 {
        x: (p[0].x + p[1].x + p[2].x) / 3.0,
        y: (p[0].y + p[1].y + p[2].y) / 3.0,
        z: (p[0].z + p[1].z + p[2].z) / 3.0,
    }
}

fn over(p: &[Vector3; 3], x: f32, z: f32) -> bool {
    let [a, b, c] = p;
    let area = (b.x - a.x) * (c.z - a.z) - (c.x - a.x) * (b.z - a.z);
    if area.abs() < 1e-3 {
        return false;
    }
    let u = ((b.x - x) * (c.z - z) - (c.x - x) * (b.z - z)) / area;
    let v = ((c.x - x) * (a.z - z) - (a.x - x) * (c.z - z)) / area;
    u >= 0.0 && v >= 0.0 && u + v <= 1.0
}

/// The plane height of `p` at `(x, z)`.
fn plane_y(p: &[Vector3; 3], x: f32, z: f32) -> f32 {
    let [a, b, c] = p;
    let area = (b.x - a.x) * (c.z - a.z) - (c.x - a.x) * (b.z - a.z);
    let u = ((b.x - x) * (c.z - z) - (c.x - x) * (b.z - z)) / area;
    let v = ((c.x - x) * (a.z - z) - (a.x - x) * (c.z - z)) / area;
    u * a.y + v * b.y + (1.0 - u - v) * c.y
}

fn bits(t: &[Vector3; 3]) -> [u32; 9] {
    let mut out = [0u32; 9];
    for (corner, v) in t.iter().enumerate() {
        out[corner * 3] = v.x.to_bits();
        out[corner * 3 + 1] = v.y.to_bits();
        out[corner * 3 + 2] = v.z.to_bits();
    }
    out
}

/// Each `(RESOURCE, key)` placement's POLY name, through the closure's
/// placements and the archive's POLY symbols.
fn poly_names(bytes: &[u8], closure: &[(String, Vec<u8>)]) -> HashMap<(String, i16), String> {
    let mut out = HashMap::new();
    let Ok(group) = mercs_formats::prj_directory::parse_group(bytes, "POLY") else {
        return out;
    };
    let names: HashMap<i32, String> = group
        .symbols
        .iter()
        .map(|s| (i32::from(s.resource_id), s.name.clone()))
        .collect();
    for resource in mercs_assets::scene::resolve_closure(closure) {
        let Some(resolved) = resource.resolution.as_ref() else {
            continue;
        };
        for placement in &resolved.placements {
            if let Some(name) = names.get(&i32::from(placement.record.geometry_id)) {
                out.insert(
                    (
                        resource.name.to_ascii_uppercase(),
                        placement.record.authored_instance_key,
                    ),
                    name.clone(),
                );
            }
        }
    }
    out
}

/// One flagged wall: the steep upward faces of collider `piece` within one
/// 40 m cell, represented by its largest face.
#[derive(Clone, Debug)]
struct Wall {
    id: usize,
    piece: usize,
    name: String,
    faces: usize,
    /// The largest face's middle and unit facing.
    middle: Vector3,
    normal: Vector3,
    /// The surface under the face's middle (the census's band test).
    under: f32,
    /// The collider's box top.
    top: f32,
    /// A floor point under a ceiling (`W16_MODE=hollows`), walked from at
    /// sixteen bearings, not a face walked into.
    hollow: bool,
}

/// **The flagged walls** of the scene `rt` holds (its archive geometry):
/// W15's census's faces grouped per collider and 40 m cell.
fn walls(rt: &MissionRuntime, names: &HashMap<usize, String>) -> Vec<Wall> {
    let mut owner: HashMap<[u32; 9], usize> = HashMap::new();
    for (i, target) in rt.scenery.iter().enumerate() {
        if let Some(r) = target.polygons {
            for p in &rt.scenery_polygons[r.start as usize..(r.start + r.count) as usize] {
                owner.entry(bits(p)).or_insert(i);
            }
        }
    }
    let mut support = rt.support.clone();
    support.set_from_above(true);
    // Per (collider, cell): the faces, the largest's area, it, and the
    // surface under it.
    type Cell = (usize, f32, [Vector3; 3], f32);
    let mut cells: BTreeMap<(usize, i32, i32), Cell> = BTreeMap::new();
    for p in support.polygons() {
        let n = unit_normal(p);
        if n.y <= 0.0 || n.y >= STEEP {
            continue;
        }
        let c = centroid(p);
        let under = support.height_below(c.x, c.z, c.y - 1.0);
        if c.y - under > mercs_sim::support::SUPPORT_BAND {
            continue;
        }
        let piece = owner.get(&bits(p)).copied().unwrap_or(usize::MAX);
        let key = (
            piece,
            (c.x / 4_000.0).floor() as i32,
            (c.z / 4_000.0).floor() as i32,
        );
        let a = area(p);
        let entry = cells.entry(key).or_insert((0, -1.0, *p, under));
        entry.0 += 1;
        if a > entry.1 {
            entry.1 = a;
            entry.2 = *p;
            entry.3 = under;
        }
    }
    cells
        .into_iter()
        .enumerate()
        .map(|(id, ((piece, _, _), (faces, _, p, under)))| Wall {
            id,
            piece,
            name: names.get(&piece).cloned().unwrap_or_else(|| "?".to_owned()),
            faces,
            middle: centroid(&p),
            normal: unit_normal(&p),
            under,
            top: rt.scenery.get(piece).map_or(0.0, |t| t.max.y),
            hollow: false,
        })
        .collect()
}

/// **The floors under a ceiling** (`W16_MODE=hollows`; mcc2's cave in its
/// escarpment, where the player starts; spa3's ice cave): the middle of
/// every level upward support face (normal `y` over 0.7) whose lowest face
/// overhead, within 120 m, faces down; one per 20 m cell, at most 25 a
/// scene spread evenly.
/// W15's walk-and-jump starts on spa3's cave floor, for any scene.
fn hollow_floors(rt: &MissionRuntime, names: &HashMap<usize, String>) -> Vec<Wall> {
    let mut support = rt.support.clone();
    support.set_from_above(true);
    let mut cells: BTreeMap<(i32, i32), (Vector3, usize, f32)> = BTreeMap::new();
    for p in support.polygons() {
        let n = unit_normal(p);
        if n.y <= 0.7 {
            continue;
        }
        let c = centroid(p);
        let Some((piece, h, up)) = lowest_face_over(
            rt,
            Vector3 {
                y: c.y + 300.0,
                ..c
            },
        ) else {
            continue;
        };
        if up || h - c.y > 12_000.0 || support.height_at(c.x, c.z, c.y) != c.y {
            continue;
        }
        cells
            .entry((
                (c.x / 2_000.0).floor() as i32,
                (c.z / 2_000.0).floor() as i32,
            ))
            .or_insert((c, piece, h));
    }
    let all: Vec<(Vector3, usize, f32)> = cells.into_values().collect();
    let step = all.len().div_ceil(25).max(1);
    all.into_iter()
        .step_by(step)
        .enumerate()
        .map(|(id, (c, piece, h))| Wall {
            id,
            piece,
            name: format!(
                "hollow under {} (ceiling {:.1} m up)",
                names.get(&piece).cloned().unwrap_or_default(),
                (h - c.y) / 100.0
            ),
            faces: 0,
            middle: c,
            normal: Vector3 {
                x: 0.0,
                y: 1.0,
                z: 0.0,
            },
            under: c.y,
            top: h,
            hollow: true,
        })
        .collect()
}

/// The scenery index -> "RESOURCE#key POLY" names of a built mission.
fn piece_names(bytes: &[u8], scene: &str) -> HashMap<usize, String> {
    let (closure, world) = mission(bytes, scene);
    let polys = poly_names(bytes, &closure);
    world
        .scenery_keys
        .iter()
        .enumerate()
        .map(|(i, (r, k))| {
            let poly = polys
                .get(&(r.to_ascii_uppercase(), *k))
                .cloned()
                .unwrap_or_default();
            (i, format!("{r}#{k} {poly}"))
        })
        .collect()
}

/// The remade sheets `MERCS_WORLD_ASSETS_DIR` places in `scene`, as a
/// recording carries them (none when the lever is unset).
fn remade_records(bytes: &[u8], scene: &str) -> Vec<RecordedSheet> {
    if std::env::var(world_assets::DIR_LEVER).is_err() {
        return Vec::new();
    }
    let (closure, world) = mission(bytes, scene);
    let (sheets, _) = sheet_packages();
    let placement = sheet_collision::place(bytes, &closure, &world, &sheets);
    placement
        .records
        .iter()
        .map(|r| RecordedSheet::of(r, sheet_collision::CHUNK_TRIANGLES))
        .collect()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Case {
    Classic,
    Enhanced,
    Remade,
}

impl Case {
    fn label(self) -> &'static str {
        match self {
            Case::Classic => "classic",
            Case::Enhanced => "enhanced",
            Case::Remade => "remade",
        }
    }
}

/// `scene` built as a flight of `case` builds it, in the Catapult.
fn built_case(bytes: &[u8], scene: &str, case: Case, records: &[RecordedSheet]) -> crate::Client {
    let mut record = header(bytes, &[]);
    record.arguments[0] = scene.to_owned();
    let rules = match case {
        Case::Classic => Ruleset::CLASSIC,
        Case::Enhanced | Case::Remade => Ruleset::ENHANCED,
    };
    record.ruleset = crate::flight_record::to_hex(&mercs_campaign::save::encode_ruleset(&rules));
    record.set_remade_sheets(if case == Case::Remade { records } else { &[] });
    built(bytes, record).expect("the scene builds")
}

/// A scene whose walls enclose its play: its footprint (an actor out of
/// every one of these triangles in plan has left), or `None` for open
/// ground. None of the flagged maps is walled in plan (W16's census and
/// report), so every one is `None`; a later scene closed in by its walls
/// (spa3's cave is W15's) gives its floor and walls here.
fn enclosure(_scene: &str, _rt: &MissionRuntime) -> Option<Vec<[Vector3; 3]>> {
    None
}

/// **How enclosed a point is**: 16 level rays at `height` over `at`, each
/// to 5 km, against every collider (both sides of a polygon, a box's
/// sides); how many meet something and the median distance met.
fn enclosed_by(rt: &MissionRuntime, at: Vector3, height: f32) -> (usize, f32) {
    let origin = Vector3 {
        y: at.y + height,
        ..at
    };
    let mut met = Vec::new();
    for step in 0..16 {
        let angle = step as f32 * std::f32::consts::TAU / 16.0;
        let (dx, dz) = angle.sin_cos();
        let reach = 500_000.0;
        let mut best = f32::MAX;
        for target in &rt.scenery {
            match target.polygons {
                Some(r) => {
                    for p in &rt.scenery_polygons[r.start as usize..(r.start + r.count) as usize] {
                        if let Some(t) = level_ray_both(p, origin, (dx, dz))
                            && t < best
                            && t < reach
                        {
                            best = t;
                        }
                    }
                }
                None => {
                    // A box's vertical sides, by slab.
                    if origin.y < target.min.y || origin.y > target.max.y {
                        continue;
                    }
                    let (mut t0, mut t1) = (0.0f32, reach);
                    let mut hit = true;
                    for (o, d, lo, hi) in [
                        (origin.x, dx, target.min.x, target.max.x),
                        (origin.z, dz, target.min.z, target.max.z),
                    ] {
                        if d.abs() < 1e-6 {
                            if o < lo || o > hi {
                                hit = false;
                            }
                            continue;
                        }
                        let (a, b) = ((lo - o) / d, (hi - o) / d);
                        t0 = t0.max(a.min(b));
                        t1 = t1.min(a.max(b));
                    }
                    if hit && t0 <= t1 && t0 > 0.0 && t0 < best {
                        best = t0;
                    }
                }
            }
        }
        if best < reach {
            met.push(best);
        }
    }
    met.sort_by(f32::total_cmp);
    let median = met.get(met.len() / 2).copied().unwrap_or(0.0);
    (met.len(), median)
}

fn level_ray_both(p: &[Vector3; 3], origin: Vector3, (dx, dz): (f32, f32)) -> Option<f32> {
    let [a, b, c] = *p;
    let (e1x, e1y, e1z) = (b.x - a.x, b.y - a.y, b.z - a.z);
    let (e2x, e2y, e2z) = (c.x - a.x, c.y - a.y, c.z - a.z);
    let (px, py, pz) = (-dz * e2y, dz * e2x - dx * e2z, dx * e2y);
    let det = e1x * px + e1y * py + e1z * pz;
    if det.abs() < 1e-6 {
        return None;
    }
    let (tx, ty, tz) = (origin.x - a.x, origin.y - a.y, origin.z - a.z);
    let u = (tx * px + ty * py + tz * pz) / det;
    if !(0.0..=1.0).contains(&u) {
        return None;
    }
    let (qx, qy, qz) = (
        ty * e1z - tz * e1y,
        tz * e1x - tx * e1z,
        tx * e1y - ty * e1x,
    );
    let v = (dx * qx + dz * qz) / det;
    if v < 0.0 || u + v > 1.0 {
        return None;
    }
    let t = (e2x * qx + e2y * qy + e2z * qz) / det;
    (t > 0.0).then_some(t)
}

fn write_out(name: &str, text: &str) {
    if let Ok(dir) = std::env::var("W16_OUT") {
        let _ = std::fs::create_dir_all(&dir);
        let path = std::path::Path::new(&dir).join(name);
        let mut old = std::fs::read_to_string(&path).unwrap_or_default();
        old.push_str(text);
        std::fs::write(path, old).expect("W16_OUT writable");
    }
}

fn scenes() -> Vec<String> {
    env_list("W16_SCENES").unwrap_or_else(|| FLAGGED.iter().map(|s| (*s).to_owned()).collect())
}

/// **The census, per flagged scene**: its walls (collider, POLY, faces,
/// height over the surface under them, the collider's top), the remade
/// sheets placed there, and how enclosed the player's start is.
#[cfg(feature = "instruments")]
#[test]
#[ignore = "W16 measurement; set MERCS_PRJ (and MERCS_WORLD_ASSETS_DIR for the remade sheets); W16_MODE=census"]
fn w16_walls_elsewhere() {
    let mode = std::env::var("W16_MODE").unwrap_or_else(|_| "census".to_owned());
    let bytes = archive();
    match mode.as_str() {
        "census" => census(&bytes),
        "runs" | "hollows" => runs(&bytes),
        "control" => control(&bytes),
        "fight" => fight(&bytes),
        "jumpcheck" => jump_check(&bytes),
        "probe" => probe(&bytes),
        "faces" => faces(&bytes),
        "collider" => collider(&bytes),
        other => panic!("W16_MODE={other}: census, runs, fight, jumpcheck or probe"),
    }
}

fn census(bytes: &[u8]) {
    let mut tsv = String::new();
    for scene in scenes() {
        let client = built_case(bytes, &scene, Case::Classic, &[]);
        let rt = &client.runtime;
        let names = piece_names(bytes, &scene);
        let walls = walls(rt, &names);
        let records = remade_records(bytes, &scene);
        let start = rt.pilots[0].mech.position;
        // The plan: the highest upward surface over a 10 m grid round the
        // scene's polygon colliders and its actors, for a picture.
        {
            let mut support = rt.support.clone();
            support.set_from_above(true);
            let points = rt
                .scenery
                .iter()
                .filter(|t| t.polygons.is_some() && t.max.y - t.min.y > 300.0)
                .flat_map(|t| [(t.min.x, t.min.z), (t.max.x, t.max.z)])
                .chain(std::iter::once((start.x, start.z)))
                .chain(rt.ai.iter().map(|a| (a.mech.position.x, a.mech.position.z)));
            let (mut x0, mut z0, mut x1, mut z1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
            for (x, z) in points {
                x0 = x0.min(x);
                z0 = z0.min(z);
                x1 = x1.max(x);
                z1 = z1.max(z);
            }
            let cell = (((x1 - x0).max(z1 - z0) / 600.0).max(1_000.0) / 500.0).ceil() * 500.0;
            let (cols, rows) = (
                ((x1 - x0) / cell).ceil() as usize + 1,
                ((z1 - z0) / cell).ceil() as usize + 1,
            );
            let mut grid = format!("#grid\t{scene}\t{x0}\t{z0}\t{cell}\t{cols}\t{rows}\n");
            for r in 0..rows {
                let row: Vec<String> = (0..cols)
                    .map(|c| {
                        let (x, z) = (x0 + c as f32 * cell, z0 + r as f32 * cell);
                        format!("{:.0}", support.height_below(x, z, 1.0e7))
                    })
                    .collect();
                grid += &row.join(" ");
                grid.push('\n');
            }
            write_out(&format!("plan-{scene}.txt"), &grid);
        }
        let rings: Vec<String> = [500.0, 3_000.0, 10_000.0]
            .iter()
            .map(|h| {
                let (n, d) = enclosed_by(rt, start, *h);
                format!(
                    "{:.0} m up: {n}/16 rays met, median {:.0} m",
                    h / 100.0,
                    d / 100.0
                )
            })
            .collect();
        let mut by_piece: BTreeMap<String, (usize, usize, f32, f32)> = BTreeMap::new();
        for w in &walls {
            let e = by_piece
                .entry(w.name.clone())
                .or_insert((0, 0, f32::MIN, f32::MIN));
            e.0 += 1;
            e.1 += w.faces;
            e.2 = e.2.max(w.middle.y - w.under);
            e.3 = e.3.max(w.top);
        }
        println!(
            "W16 {scene}: {} walls ({} faces) on {} colliders; remade sheets placed: {}; the player starts at ({:.0}, {:.0}, {:.0}); {}; AI {}",
            walls.len(),
            walls.iter().map(|w| w.faces).sum::<usize>(),
            by_piece.len(),
            if records.is_empty() {
                "none".to_owned()
            } else {
                records
                    .iter()
                    .map(|r| r.poly.clone())
                    .collect::<Vec<_>>()
                    .join(",")
            },
            start.x,
            start.y,
            start.z,
            rings.join("; "),
            rt.ai.len()
        );
        for (name, (n, faces, height, top)) in &by_piece {
            let piece = walls
                .iter()
                .find(|w| &w.name == name)
                .map_or(0, |w| w.piece);
            let b = rt.scenery[piece];
            println!(
                "  {name}: {n} walls, {faces} faces, a face's middle up to {:.1} m over the surface under it, the collider's top {:.1} m; box x {:.0}..{:.0} z {:.0}..{:.0} y {:.0}..{:.0} m",
                height / 100.0,
                top / 100.0,
                b.min.x / 100.0,
                b.max.x / 100.0,
                b.min.z / 100.0,
                b.max.z / 100.0,
                b.min.y / 100.0,
                b.max.y / 100.0
            );
        }
        // Every collider over 15 m tall, for the scene's plan.
        for (i, t) in rt.scenery.iter().enumerate() {
            if t.max.y - t.min.y > 1_500.0 && t.polygons.is_some() {
                let _ = writeln!(
                    tsv,
                    "#collider\t{scene}\t{i}\t{}\t{:.0}\t{:.0}\t{:.0}\t{:.0}\t{:.0}\t{:.0}",
                    names.get(&i).cloned().unwrap_or_default(),
                    t.min.x,
                    t.max.x,
                    t.min.z,
                    t.max.z,
                    t.min.y,
                    t.max.y
                );
            }
        }
        let _ = writeln!(
            tsv,
            "#start\t{scene}\t{:.0}\t{:.0}\t{:.0}\t{}",
            start.x,
            start.y,
            start.z,
            rt.ai
                .iter()
                .map(|a| format!("{:.0},{:.0}", a.mech.position.x, a.mech.position.z))
                .collect::<Vec<_>>()
                .join(" ")
        );
        for w in &walls {
            let _ = writeln!(
                tsv,
                "{scene}\t{}\t{}\t{}\t{}\t{:.0}\t{:.0}\t{:.0}\t{:.3}\t{:.3}\t{:.3}\t{:.0}\t{:.0}",
                w.id,
                w.piece,
                w.name,
                w.faces,
                w.middle.x,
                w.middle.y,
                w.middle.z,
                w.normal.x,
                w.normal.y,
                w.normal.z,
                w.under,
                w.top
            );
        }
    }
    write_out("walls.tsv", &tsv);
}

/// **What stands over a line** (`W16_PROBE=collider,x0,z0,x1,z1`, the first
/// of `W16_SCENES`, its Classic build): at 25 points along the line, every
/// face of `collider` over the point (its plane height there and unit
/// facing), and the support's answer at the floor and from 50 m.
fn probe(bytes: &[u8]) {
    let spec: Vec<f32> = std::env::var("W16_PROBE")
        .expect("W16_PROBE=collider,x0,z0,x1,z1")
        .split(',')
        .map(|v| v.trim().parse().expect("a number"))
        .collect();
    let scene = scenes().remove(0);
    let client = built_case(bytes, &scene, Case::Classic, &[]);
    let rt = &client.runtime;
    let mut support = rt.support.clone();
    support.set_from_above(true);
    let collider = spec[0] as usize;
    let target = rt.scenery[collider];
    let range = target.polygons.expect("a polygon collider");
    let polygons = &rt.scenery_polygons[range.start as usize..(range.start + range.count) as usize];
    for step in 0..=24 {
        let f = step as f32 / 24.0;
        let (x, z) = (
            spec[1] + (spec[3] - spec[1]) * f,
            spec[2] + (spec[4] - spec[2]) * f,
        );
        let mut faces: Vec<String> = polygons
            .iter()
            .enumerate()
            .filter(|(_, p)| over(p, x, z))
            .map(|(i, p)| {
                let n = unit_normal(p);
                format!(
                    "#{i} at {:.1} m facing ({:.2}, {:.2}, {:.2})",
                    plane_y(p, x, z) / 100.0,
                    n.x,
                    n.y,
                    n.z
                )
            })
            .collect();
        faces.sort();
        println!(
            "W16 probe {scene} ({x:.0}, {z:.0}): support at the floor {:.1} m, from 50 m {:.1} m; faces of {collider}: {}",
            support.height_at(x, z, 0.0) / 100.0,
            support.height_below(x, z, 5_000.0) / 100.0,
            faces.join("; ")
        );
    }
}

/// **The detector's control alone** (`W16_MODE=control`), per scene and case.
fn control(bytes: &[u8]) {
    for scene in scenes() {
        let records = remade_records(bytes, &scene);
        for case in [Case::Classic, Case::Enhanced, Case::Remade] {
            if case == Case::Remade && records.is_empty() {
                continue;
            }
            let mut client = built_case(bytes, &scene, case, &records);
            let rt = &mut client.runtime;
            for actor in &mut rt.ai {
                actor.mech.position.x += 1_000_000.0;
                actor.mech.integrated_position = actor.mech.position;
            }
            println!(
                "W16 {scene} {} detector control: {}",
                case.label(),
                detector_control(rt)
            );
        }
    }
}

/// **A collider named** (`W16_COLLIDER=<index>`, the first of
/// `W16_SCENES`, its Classic build): its placement and POLY, its box, whether
/// it has polygons and holds an actor up.
fn collider(bytes: &[u8]) {
    let scene = scenes().remove(0);
    let index: usize = std::env::var("W16_COLLIDER")
        .expect("W16_COLLIDER")
        .parse()
        .expect("an index");
    let names = piece_names(bytes, &scene);
    let client = built_case(bytes, &scene, Case::Classic, &[]);
    let t = client.runtime.scenery[index];
    println!(
        "W16 collider {scene} {index}: {} box x {:.1}..{:.1} y {:.1}..{:.1} z {:.1}..{:.1} m, polygons {:?}, support {}",
        names.get(&index).cloned().unwrap_or_default(),
        t.min.x / 100.0,
        t.max.x / 100.0,
        t.min.y / 100.0,
        t.max.y / 100.0,
        t.min.z / 100.0,
        t.max.z / 100.0,
        t.polygons.map(|r| r.count),
        t.contributes_support
    );
}

/// **A collider's faces** (`W16_COLLIDER=<index>`, the first of
/// `W16_SCENES`, its Classic build) written to `faces-<scene>-<index>.tsv`
/// in `W16_OUT`: each triangle's corners and unit facing, for a plan.
fn faces(bytes: &[u8]) {
    let scene = scenes().remove(0);
    let index: usize = std::env::var("W16_COLLIDER")
        .expect("W16_COLLIDER")
        .parse()
        .expect("an index");
    let client = built_case(bytes, &scene, Case::Classic, &[]);
    let rt = &client.runtime;
    let r = rt.scenery[index].polygons.expect("a polygon collider");
    let mut tsv = String::new();
    for p in &rt.scenery_polygons[r.start as usize..(r.start + r.count) as usize] {
        let n = unit_normal(p);
        let _ = writeln!(
            tsv,
            "{:.0}\t{:.0}\t{:.0}\t{:.0}\t{:.0}\t{:.0}\t{:.0}\t{:.0}\t{:.0}\t{:.3}\t{:.3}\t{:.3}",
            p[0].x, p[0].y, p[0].z, p[1].x, p[1].y, p[1].z, p[2].x, p[2].y, p[2].z, n.x, n.y, n.z
        );
    }
    write_out(&format!("faces-{scene}-{index}.tsv"), &tsv);
    println!("W16 faces {scene} {index}: {} triangles", r.count);
}

/// **The control that a jump phase jumps**: each chassis from its start,
/// jump held at full throttle for 300 ticks, then 300 walking, its height
/// over the start every 30 ticks.
fn jump_check(bytes: &[u8]) {
    for scene in scenes() {
        let mut client = built_case(bytes, &scene, Case::Classic, &[]);
        let rt = &mut client.runtime;
        for actor in &mut rt.ai {
            actor.mech.position.x += 1_000_000.0;
            actor.mech.integrated_position = actor.mech.position;
        }
        let at = rt.pilots[0].mech.position;
        for (label, fresh) in chassis(rt, "all") {
            place(rt, &fresh, at, 0.0);
            let mut line = String::new();
            let mut peak = f32::MIN;
            for tick in 0..1_500 {
                let input = MechInput {
                    throttle: 1.0,
                    jump: tick < 300,
                    ..MechInput::default()
                };
                rt.step(&input);
                peak = peak.max(rt.pilots[0].mech.position.y - at.y);
                if tick % 60 == 59 {
                    let _ = write!(
                        line,
                        " {:.1}{}",
                        (rt.pilots[0].mech.position.y - at.y) / 100.0,
                        if rt.pilots[0].mech.supported { "s" } else { "" }
                    );
                }
            }
            println!(
                "W16 jump check {scene} {label}: peak {:.1} m; gravity {:?} climb divisor {} fuel {}; height every 60 ticks:{line}",
                peak / 100.0,
                rt.pilots[0].mech.gravity,
                rt.pilots[0].mech.climb_divisor,
                rt.pilots[0].mech.jump_fuel
            );
        }
    }
}

/// Put `fresh` (a chassis as built) at `at`, facing `heading`, at rest.
fn place(rt: &mut MissionRuntime, fresh: &MechState, at: Vector3, heading: f32) {
    rt.pilots[0].mech = fresh.clone();
    rt.pilots[0].collision = Default::default();
    rt.pilots[0].mech.position = at;
    rt.pilots[0].previous_position = at;
    rt.pilots[0].mech.integrated_position = at;
    rt.pilots[0].mech.heading_degrees = heading;
    rt.pilots[0].mech.previous_heading_degrees = heading;
    rt.pilots[0].mech.power = mercs_sim::movement::PowerState::default();
}

/// What one start's runs came to.
#[derive(Default, Clone, Copy)]
struct Tally {
    runs: u32,
    inside: u32,
    under: u32,
    out: u32,
    escaped: u32,
    stuck: u32,
    /// Not stood on anything at the end of the walk away: still sliding
    /// down a steep face (both builds' rule, the owner's "Leave it") or in
    /// the air.
    sliding: u32,
    landed: u32,
    /// Stood more than [`HIGH`] over the start's ground.
    high: u32,
    highest: f32,
    moved: u32,
}

impl Tally {
    fn add(&mut self, o: &Tally) {
        self.runs += o.runs;
        self.inside += o.inside;
        self.under += o.under;
        self.out += o.out;
        self.escaped += o.escaped;
        self.stuck += o.stuck;
        self.sliding += o.sliding;
        self.landed += o.landed;
        self.high += o.high;
        self.moved += o.moved;
        self.highest = self.highest.max(o.highest);
    }
}

/// Whether the player's slot is inside geometry.
fn inside(rt: &MissionRuntime) -> bool {
    inside_of(rt).is_some()
}

/// What the player's slot is inside: R12's test (`spawn_clear`: a box, or
/// under a surface it is behind beyond the support's band, a hollow it can
/// stand in excepted), or, stricter, behind a surface at all: the lowest
/// face over its swept query's start faces up and lies more than the
/// support's band over its feet, so nothing lifts it out (R12's hollow
/// exception reads the space behind a lone steep face, mcc2's canyon wall,
/// as a hollow). The collider and the depth under its surface.
fn inside_of(rt: &MissionRuntime) -> Option<(usize, f32)> {
    if let Some(e) = spawn_clear::enclosures(rt, SpawnClear::Geometry)
        .iter()
        .find(|e| {
            e.slot == mercs_sim::mission_runtime::Who::Pilot(0)
                && in_volume(rt, e.collider, &rt.pilots[0].mech)
        })
    {
        return Some((e.collider, e.depth));
    }
    behind(rt, &rt.pilots[0].mech)
}

/// **Whether `m` is inside the volume a box collider holds an actor out
/// of**: R11's box test reads the box alone, but both builds' query meets a
/// box only inside its broad-phase sphere too (`projectiles::sweep_target`:
/// the sphere encloses the model, not the box), so an actor crossing a box's
/// corner outside the sphere is outside the model and met nothing (out1's
/// `S_BCNTR`, a light Mech's walk across its corner). A polygon collider:
/// always (R12's surface test is its own).
fn in_volume(rt: &MissionRuntime, collider: usize, m: &MechState) -> bool {
    let t = &rt.scenery[collider];
    if t.polygons.is_some() {
        return true;
    }
    let q = Vector3 {
        y: m.position.y + (m.spec.vertical_extent - m.spec.rest_height),
        ..m.position
    };
    let (dx, dy, dz) = (
        q.x - t.sphere_centre.x,
        q.y - t.sphere_centre.y,
        q.z - t.sphere_centre.z,
    );
    dx * dx + dy * dy + dz * dz < t.sphere_radius * t.sphere_radius
}

/// The stricter half of [`inside_of`] for any actor: behind an upward face
/// more than the band over its feet.
fn behind(rt: &MissionRuntime, m: &MechState) -> Option<(usize, f32)> {
    let q = Vector3 {
        y: m.position.y + (m.spec.vertical_extent - m.spec.rest_height),
        ..m.position
    };
    let (collider, height, up) = lowest_face_over(rt, q)?;
    (up && height - m.position.y > mercs_sim::support::SUPPORT_BAND)
        .then_some((collider, height - m.position.y))
}

/// The lowest face of any standing polygon collider straight over `q`: its
/// collider, its height there, and whether it faces up (the point behind
/// it).
fn lowest_face_over(rt: &MissionRuntime, q: Vector3) -> Option<(usize, f32, bool)> {
    let mut best: Option<(usize, f32, bool)> = None;
    for (index, target) in rt.scenery.iter().enumerate() {
        let Some(range) = target.polygons else {
            continue;
        };
        if q.x < target.min.x
            || q.x > target.max.x
            || q.z < target.min.z
            || q.z > target.max.z
            || target.max.y <= q.y
            || rt.scenery_removed.contains(&index)
            || rt.released_scenery.contains(&index)
        {
            continue;
        }
        for p in &rt.scenery_polygons[range.start as usize..(range.start + range.count) as usize] {
            if !over(p, q.x, q.z) {
                continue;
            }
            let h = plane_y(p, q.x, q.z);
            if h <= q.y || best.is_some_and(|(_, b, _)| b <= h) {
                continue;
            }
            best = Some((index, h, unit_normal(p).y > 0.0));
        }
    }
    best
}

/// `W16_RULE=before`: the world collision as before `RULE` 55 (W15's
/// control: a downward face stood on, a destroyed static swept); unset, the
/// build's (`Recovered`, both columns). `W16_PACE=original`: no pace
/// gravity (spa3 at both builds' pace).
fn set_rule(rt: &mut MissionRuntime) {
    if std::env::var("W16_RULE").is_ok_and(|v| v == "before") {
        rt.world_collision = mercs_sim::world_collision::WorldCollision::Before;
    }
    // `W16_PACE=original`: spa3 at both builds' pace (R17's `RULE` 69 off),
    // as W15 and L11 ran their controls; every other map has none.
    if std::env::var("W16_PACE").is_ok_and(|v| v == "original") {
        rt.pace_gravity = None;
    }
}

/// **The detector's control, per scene and case**: the player put where it
/// must read inside, once behind a surface (on the ground under an upward
/// face of the tallest polygon collider that has one more than the band
/// over its feet) and once in a box (a box collider's middle, inside its
/// sphere): the inside test must fire at each, or this case's zeroes prove
/// nothing; a scene with neither place says so.
fn detector_control(rt: &mut MissionRuntime) -> String {
    let fresh = rt.pilots[0].mech.clone();
    let clearance = fresh.spec.vertical_extent - fresh.spec.rest_height;
    let band = mercs_sim::support::SUPPORT_BAND;
    // Behind a surface: the colliders tallest first, the first upward face
    // (normal y over 0.3) the lowest-face test reads from the ground under
    // its middle as more than the band over the feet.
    let mut order: Vec<usize> = (0..rt.scenery.len())
        .filter(|&i| rt.scenery[i].polygons.is_some())
        .collect();
    order.sort_by(|&a, &b| {
        let h = |i: usize| rt.scenery[i].max.y - rt.scenery[i].min.y;
        h(b).total_cmp(&h(a))
    });
    let mut behind_case = None;
    'colliders: for i in order {
        let r = rt.scenery[i].polygons.expect("polygons");
        let faces: Vec<[Vector3; 3]> =
            rt.scenery_polygons[r.start as usize..(r.start + r.count) as usize].to_vec();
        for p in faces.iter().filter(|p| unit_normal(p).y > 0.3) {
            let c = centroid(p);
            let feet = Vector3 {
                y: ground(rt, c.x, c.z),
                ..c
            };
            let q = Vector3 {
                y: feet.y + clearance,
                ..feet
            };
            if lowest_face_over(rt, q).is_some_and(|(_, h, up)| up && h - feet.y > band + 100.0) {
                place(rt, &fresh, feet, 0.0);
                behind_case = Some((i, inside(rt)));
                break 'colliders;
            }
        }
    }
    // Inside a box: the first box collider whose middle, at the swept
    // query's height over its floor, lies inside its broad-phase sphere.
    let mut box_case = None;
    for i in 0..rt.scenery.len() {
        let t = rt.scenery[i];
        if t.polygons.is_some() || t.max.y - t.min.y < clearance + 200.0 {
            continue;
        }
        let feet = Vector3 {
            x: (t.min.x + t.max.x) * 0.5,
            y: t.min.y + 100.0,
            z: (t.min.z + t.max.z) * 0.5,
        };
        place(rt, &fresh, feet, 0.0);
        if !in_volume(rt, i, &rt.pilots[0].mech)
            || !mercs_sim::spawn_drop::is_ground_actor(&rt.pilots[0].mech)
        {
            continue;
        }
        box_case = Some((i, inside(rt)));
        break;
    }
    rt.pilots[0].mech = fresh;
    let say = |what: &str, case: Option<(usize, bool)>| match case {
        Some((i, true)) => format!("{what} fires (collider {i})"),
        Some((i, false)) => format!("{what} FAILED (collider {i})"),
        None => format!("{what}: no place to test it"),
    };
    format!(
        "{}; {}",
        say("behind a surface", behind_case),
        say("inside a box", box_case)
    )
}

/// **Whether `p` is under the ground**: more than a metre under the ground
/// straight under it ([`ground`]) with no upward surface within a metre
/// under its feet (lut2's and lut5's craters are dug under the floor plane,
/// and an actor stands in them on their upward floors).
fn under_ground(rt: &MissionRuntime, p: Vector3) -> bool {
    if p.y >= ground(rt, p.x, p.z) - 100.0 {
        return false;
    }
    !upward_surface_below(rt, p.x, p.z, p.y + 50.0).is_some_and(|h| h >= p.y - 100.0)
}

/// The highest upward surface over `(x, z)` at or under `y`: a polygon
/// collider's face whose winding normal points up, or a box's top.
fn upward_surface_below(rt: &MissionRuntime, x: f32, z: f32, y: f32) -> Option<f32> {
    let mut best: Option<f32> = None;
    for (index, t) in rt.scenery.iter().enumerate() {
        if x < t.min.x
            || x > t.max.x
            || z < t.min.z
            || z > t.max.z
            || t.min.y > y
            || rt.scenery_removed.contains(&index)
            || rt.released_scenery.contains(&index)
        {
            continue;
        }
        match t.polygons {
            None => {
                if t.max.y <= y && best.is_none_or(|b| t.max.y > b) {
                    best = Some(t.max.y);
                }
            }
            Some(r) => {
                for f in &rt.scenery_polygons[r.start as usize..(r.start + r.count) as usize] {
                    if unit_normal(f).y <= 0.0 || !over(f, x, z) {
                        continue;
                    }
                    let h = plane_y(f, x, z);
                    if h <= y && best.is_none_or(|b| h > b) {
                        best = Some(h);
                    }
                }
            }
        }
    }
    best
}

/// The ground straight under `(x, z)`: the relief's surface where the
/// relief rule raises it there, else the floor plane.
fn ground(rt: &MissionRuntime, x: f32, z: f32) -> f32 {
    rt.support
        .relief()
        .and_then(|field| field.height_at(x, z))
        .unwrap_or(mercs_sim::support::GROUND_PLANE)
}

/// The swept segment the runtime asks of `m` this step (from where it stood
/// to where it integrated, lifted by its clearance and lengthened by its
/// extension) against `collider`, with the actor's state, for a trace.
fn sweep_probe(rt: &MissionRuntime, m: &MechState, from: Vector3, collider: usize) -> String {
    let clearance = m.spec.vertical_extent - m.spec.rest_height;
    let a = Vector3 {
        y: from.y + clearance,
        ..from
    };
    let b = Vector3 {
        y: m.integrated_position.y + clearance,
        ..m.integrated_position
    };
    let (dx, dy, dz) = (b.x - a.x, b.y - a.y, b.z - a.z);
    let travel = (dx * dx + dy * dy + dz * dz).sqrt().max(1e-6);
    let extension = mercs_sim::collision::classic_sweep_extension(
        dy / travel,
        m.spec.vertical_extent,
        m.spec.collision_radius,
    );
    let reach = travel + extension;
    let end = Vector3 {
        x: a.x + dx / travel * reach,
        y: a.y + dy / travel * reach,
        z: a.z + dz / travel * reach,
    };
    let hit =
        mercs_sim::projectiles::segment_hit(a, end, &rt.scenery[collider], &rt.scenery_polygons);
    format!(
        "from ({:.0}, {:.0}, {:.0}) integrated ({:.0}, {:.0}, {:.0}) now ({:.0}, {:.0}, {:.0}) supported {} travel {travel:.1} extension {extension:.1}; hit {:?}; contact {} partner {:?}",
        from.x,
        from.y,
        from.z,
        m.integrated_position.x,
        m.integrated_position.y,
        m.integrated_position.z,
        m.position.x,
        m.position.y,
        m.position.z,
        m.supported,
        hit.map(|h| (h.distance, h.normal.x, h.normal.y, h.normal.z)),
        rt.pilots[0].collision.consecutive,
        rt.pilots[0].collision.partner
    )
}

/// The kinds of run from each start.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    /// 900 ticks at full throttle into the wall.
    Walk,
    /// Three hops at it: jets 60 ticks at full throttle, then 540 walking
    /// (a low landing on the face itself).
    Hops,
    /// W15's sequence: jump 300 ticks at full throttle, walk 300, turn a
    /// quarter and jump, walk, turn back and jump, walk.
    Jumps,
    /// A running jump (`W16_KINDS=runjump`): 150 ticks at full throttle
    /// toward the wall, jets 240 holding it, then 600 walking. A jump from
    /// rest rises straight up (the drive pushes only on the ground), so
    /// [`Self::Jumps`] reaches a wall only on its later phases.
    RunJump,
}

/// The kinds `W16_KINDS` names (`walk,hops,jumps,runjump`); unset, the first
/// three.
fn kinds() -> Vec<Kind> {
    env_list("W16_KINDS").map_or_else(
        || vec![Kind::Walk, Kind::Hops, Kind::Jumps],
        |list| {
            list.iter()
                .map(|k| match k.as_str() {
                    "walk" => Kind::Walk,
                    "hops" => Kind::Hops,
                    "jumps" => Kind::Jumps,
                    "runjump" => Kind::RunJump,
                    other => panic!("W16_KINDS: {other}"),
                })
                .collect()
        },
    )
}

/// One run of `kind` from `start`, then the walk away.
#[allow(clippy::too_many_arguments)]
fn run(
    rt: &mut MissionRuntime,
    fresh: &MechState,
    start: Vector3,
    heading: f32,
    kind: Kind,
    footprint: Option<&[[Vector3; 3]]>,
    example: &mut Option<String>,
) -> Tally {
    place(rt, fresh, start, heading);
    // **Every AI kept parked far off.** Over a pass of thousands of runs
    // the parked AI walk back toward the player (10 km at 12 m/s is under
    // fifteen minutes of mission) and stand in its way: re-park any within
    // 5 km of this start.
    for actor in &mut rt.ai {
        let p = actor.mech.position;
        if (p.x - start.x).hypot(p.z - start.z) < 500_000.0 {
            actor.mech.position.x = start.x + 1_000_000.0;
            actor.mech.position.z = start.z;
            actor.previous_position = actor.mech.position;
            actor.mech.integrated_position = actor.mech.position;
        }
    }
    let mut t = Tally {
        runs: 1,
        highest: f32::MIN,
        ..Tally::default()
    };
    // `W16_TRACE=x,z`: every 30 ticks of each run from that start, printed.
    let trace = std::env::var("W16_TRACE").ok().is_some_and(|v| {
        let xz: Vec<f32> = v.split(',').filter_map(|n| n.trim().parse().ok()).collect();
        xz.len() == 2 && (xz[0] - start.x).abs() < 2.0 && (xz[1] - start.z).abs() < 2.0
    });
    // `W16_TRACE_SWEEP=collider,from,to` with `W16_TRACE`: every tick between,
    // the swept segment against `collider`.
    let sweep_trace: Option<(usize, u32, u32)> = if trace {
        std::env::var("W16_TRACE_SWEEP").ok().and_then(|v| {
            let f: Vec<u32> = v.split(',').filter_map(|n| n.trim().parse().ok()).collect();
            (f.len() == 3).then(|| (f[0] as usize, f[1], f[2]))
        })
    } else {
        None
    };
    let (mut is_inside, mut is_under, mut is_out) = (false, false, false);
    let mut below = 0u32;
    let phases: Vec<(f32, bool, u32)> = match kind {
        Kind::Jumps => vec![
            (0.0, true, 300),
            (0.0, false, 300),
            (90.0, true, 300),
            (0.0, false, 300),
            (-90.0, true, 300),
            (0.0, false, 300),
        ],
        Kind::Hops => vec![
            (0.0, true, 60),
            (0.0, false, 540),
            (0.0, true, 60),
            (0.0, false, 540),
            (0.0, true, 60),
            (0.0, false, 540),
        ],
        Kind::Walk => vec![(0.0, false, 900)],
        Kind::RunJump => vec![(0.0, false, 150), (0.0, true, 240), (0.0, false, 600)],
    };
    let mut tick = 0u32;
    // `highest`: the highest the actor **stood** over the start's ground
    // (supported), not where a jump carried it.
    let mut watch = |rt: &mut MissionRuntime, tick: u32| {
        let p = rt.pilots[0].mech.position;
        if rt.pilots[0].mech.supported {
            t.highest = t.highest.max(p.y - start.y);
        }
        below = if under_ground(rt, p) { below + 1 } else { 0 };
        is_under |= below > 10;
        if let Some(f) = footprint {
            is_out |= !f.iter().any(|tr| over(tr, p.x, p.z));
        }
        if tick % 10 == 0 && !is_inside {
            is_inside = inside(rt);
        }
        if trace && tick % 30 == 0 {
            println!(
                "    trace {kind:?} tick {tick}: ({:.0}, {:.0}, {:.0}) supported {} support {:.0} inside {:?} contact {}",
                p.x,
                p.y,
                p.z,
                rt.pilots[0].mech.supported,
                rt.support.height_at(p.x, p.z, p.y),
                inside_of(rt),
                rt.pilots[0].collision.consecutive
            );
        }
    };
    for (turn, jump, ticks) in phases {
        if turn != 0.0 {
            rt.pilots[0].mech.heading_degrees += turn;
            rt.pilots[0].mech.previous_heading_degrees = rt.pilots[0].mech.heading_degrees;
        }
        let input = MechInput {
            throttle: 1.0,
            jump,
            ..MechInput::default()
        };
        for _ in 0..ticks {
            let stood = rt.pilots[0].mech.position;
            rt.step(&input);
            tick += 1;
            if let Some((collider, from, to)) = sweep_trace
                && (from..=to).contains(&tick)
            {
                println!(
                    "    sweep {kind:?} tick {tick}: {}",
                    sweep_probe(rt, &rt.pilots[0].mech, stood, collider)
                );
            }
            watch(rt, tick);
        }
    }
    let p = rt.pilots[0].mech.position;
    let moved = (p.x - start.x).hypot(p.z - start.z) > 1_000.0;
    // Down first (a jump's hang on a light map lasts seconds, a slide down a
    // steep face longer), then the walk away.
    let idle = MechInput::default();
    // Down means stood on something for 60 ticks running: a landing on a
    // steep face holds for a tick or two and then slides (both builds' rule).
    let (mut waited, mut settled) = (0, 0);
    while settled < 60 && waited < 6_000 {
        rt.step(&idle);
        tick += 1;
        waited += 1;
        settled = if rt.pilots[0].mech.supported {
            settled + 1
        } else {
            0
        };
        watch(rt, tick);
    }
    let down = settled >= 60;
    // The walk away: turned about, 600 ticks at full throttle; where that
    // is blocked (a wall behind), a quarter either way and ahead, 600 each.
    // Stuck: down nowhere, or no direction moves it 5 m.
    let full = MechInput {
        throttle: 1.0,
        ..MechInput::default()
    };
    let mut free = false;
    for turn in [180.0, 90.0, 180.0, 90.0] {
        if free {
            break;
        }
        rt.pilots[0].mech.heading_degrees += turn;
        rt.pilots[0].mech.previous_heading_degrees = rt.pilots[0].mech.heading_degrees;
        let before = rt.pilots[0].mech.position;
        for _ in 0..600 {
            rt.step(&full);
            tick += 1;
            watch(rt, tick);
        }
        let now = rt.pilots[0].mech.position;
        free = (now.x - before.x).hypot(now.z - before.z) >= 500.0;
        if trace {
            println!(
                "    walk away {turn} at tick {tick}: from ({:.0}, {:.0}, {:.0}) to ({:.0}, {:.0}, {:.0}), supported {}, contact {}",
                before.x,
                before.y,
                before.z,
                now.x,
                now.y,
                now.z,
                rt.pilots[0].mech.supported,
                rt.pilots[0].collision.consecutive
            );
        }
    }
    is_inside |= inside(rt);
    let after = rt.pilots[0].mech.position;
    let sliding = !rt.pilots[0].mech.supported && !free;
    let stuck = rt.pilots[0].mech.supported && !free;
    t.inside = u32::from(is_inside);
    t.under = u32::from(is_under);
    t.out = u32::from(is_out);
    t.escaped = u32::from(is_inside || is_under || is_out);
    t.stuck = u32::from(stuck);
    t.sliding = u32::from(sliding);
    t.landed = u32::from(t.highest > 300.0);
    t.high = u32::from(t.highest > HIGH);
    t.moved = u32::from(moved);
    let worth = t.escaped > 0 || t.stuck > 0 || t.sliding > 0 || t.high > 0;
    // An escape's example over any other.
    let replace = match example {
        None => worth,
        Some(e) => t.escaped > 0 && !e.contains("ESCAPED"),
    };
    if replace {
        *example = Some(format!(
            "{}{kind:?} from ({:.0}, {:.0}, {:.0}) heading {heading:.0}: inside {is_inside}, under {is_under}, out {is_out}, down {down}, stuck {stuck}, sliding {sliding}, stood up to {:.1} m; ended ({:.0}, {:.0}, {:.0})",
            if t.escaped > 0 { "ESCAPED " } else { "" },
            start.x,
            start.y,
            start.z,
            t.highest / 100.0,
            after.x,
            after.y,
            after.z
        ));
    }
    t
}

/// The chassis a case drives: the player's as built, and each distinct AI
/// Mech chassis (by tonnage, movement and jump), the jump-jetted ones and
/// the fastest without.
fn chassis(rt: &MissionRuntime, which: &str) -> Vec<(String, MechState)> {
    let mut out = Vec::new();
    if which == "player" || which == "all" {
        out.push((
            format!(
                "player (t{} m{} j{})",
                rt.pilots[0].mech.spec.tonnage,
                rt.pilots[0].mech.spec.movement,
                rt.pilots[0].mech.spec.jump
            ),
            rt.pilots[0].mech.clone(),
        ));
    }
    if which == "ai" || which == "all" {
        let mut seen: BTreeMap<(i32, i32, i32), (usize, MechState)> = BTreeMap::new();
        for (i, a) in rt.ai.iter().enumerate() {
            let s = &a.mech.spec;
            if !a.mech.is_mech() || a.mech.destroyed {
                continue;
            }
            // The map's gravity, climb divisor and pace, as G9's
            // `ActorGravity::Map` hands every AI actor each step (built, an
            // actor holds the compiled 1.0 and 100,000 until its first).
            let mut m = a.mech.clone();
            m.gravity = rt.pilots[0].mech.gravity;
            m.climb_divisor = rt.pilots[0].mech.climb_divisor;
            m.pace = rt.pilots[0].mech.pace;
            seen.entry((s.jump, s.movement, s.tonnage))
                .or_insert((i, m));
        }
        let mut picked: Vec<(usize, MechState)> = seen
            .values()
            .filter(|(_, m)| m.spec.jump > 0)
            .cloned()
            .collect();
        if let Some(fast) = seen
            .values()
            .filter(|(_, m)| m.spec.jump == 0)
            .max_by_key(|(_, m)| m.spec.movement)
        {
            picked.push(fast.clone());
        }
        for (i, m) in picked {
            out.push((
                format!(
                    "AI {i} (t{} m{} j{})",
                    m.spec.tonnage, m.spec.movement, m.spec.jump
                ),
                m,
            ));
        }
    }
    out
}

/// The starts at a hollow's floor point: sixteen bearings. The starts in
/// front of `wall`: 20 m and 50 m out from its largest face
/// along its facing (beyond the chassis' radius), each facing the face and
/// 30 degrees either side.
fn starts(rt: &MissionRuntime, wall: &Wall, radius: f32) -> Vec<(Vector3, f32)> {
    if wall.hollow {
        let y = rt
            .support
            .settling_height(wall.middle.x, wall.middle.z, wall.under + 200.0);
        return (0..16)
            .map(|b| (Vector3 { y, ..wall.middle }, b as f32 * 22.5 - 180.0))
            .collect();
    }
    let (nx, nz) = (wall.normal.x, wall.normal.z);
    let l = nx.hypot(nz).max(1e-6);
    let (nx, nz) = (nx / l, nz / l);
    let mut out = Vec::new();
    for out_by in [2_000.0, 5_000.0] {
        let x = wall.middle.x + nx * (radius + out_by);
        let z = wall.middle.z + nz * (radius + out_by);
        let y = rt.support.settling_height(x, z, wall.under + 200.0);
        let facing = (-nx).atan2(-nz).to_degrees();
        for off in [0.0, 30.0, -30.0] {
            out.push((Vector3 { x, y, z }, facing + off));
        }
    }
    out
}

fn runs(bytes: &[u8]) {
    let cases: Vec<Case> = env_list("W16_CASES")
        .unwrap_or_else(|| vec!["classic".into(), "enhanced".into(), "remade".into()])
        .iter()
        .map(|c| match c.as_str() {
            "classic" => Case::Classic,
            "enhanced" => Case::Enhanced,
            "remade" => Case::Remade,
            other => panic!("W16_CASES: {other}"),
        })
        .collect();
    let which = std::env::var("W16_CHASSIS").unwrap_or_else(|_| "all".to_owned());
    let limit: usize = std::env::var("W16_WALLS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(usize::MAX);
    let mut failures = Vec::new();
    let run_kinds = kinds();
    for scene in scenes() {
        let names = piece_names(bytes, &scene);
        let classic = built_case(bytes, &scene, Case::Classic, &[]);
        let hollows = std::env::var("W16_MODE").is_ok_and(|m| m == "hollows");
        let all_walls = if hollows {
            hollow_floors(&classic.runtime, &names)
        } else {
            walls(&classic.runtime, &names)
        };
        drop(classic);
        let walls: Vec<Wall> = all_walls.into_iter().take(limit).collect();
        let records = remade_records(bytes, &scene);
        for &case in &cases {
            if case == Case::Remade && records.is_empty() {
                println!("W16 {scene} remade: no remade sheet placed in this scene; skipped");
                continue;
            }
            let mut client = built_case(bytes, &scene, case, &records);
            let rt = &mut client.runtime;
            let footprint = enclosure(&scene, rt);
            set_rule(rt);
            for actor in &mut rt.ai {
                actor.mech.position.x += 1_000_000.0;
                actor.mech.integrated_position = actor.mech.position;
            }
            let control = detector_control(rt);
            println!("W16 {scene} {} detector control: {control}", case.label());
            if control.contains("FAILED") {
                failures.push(format!("{scene} {}: {control}", case.label()));
            }
            for (label, fresh) in chassis(rt, &which) {
                let radius = fresh.spec.collision_radius.max(0.0);
                let mut total = Tally {
                    highest: f32::MIN,
                    ..Tally::default()
                };
                let mut tsv = String::new();
                let mut no_start = 0u32;
                let mut lines = Vec::new();
                for wall in &walls {
                    let mut tally = Tally {
                        highest: f32::MIN,
                        ..Tally::default()
                    };
                    let mut example = None;
                    for (start, heading) in starts(rt, wall, radius) {
                        // A start inside geometry is no start.
                        place(rt, &fresh, start, heading);
                        if inside(rt) {
                            no_start += 1;
                            continue;
                        }
                        for &kind in &run_kinds {
                            let t = run(
                                rt,
                                &fresh,
                                start,
                                heading,
                                kind,
                                footprint.as_deref(),
                                &mut example,
                            );
                            tally.add(&t);
                        }
                    }
                    total.add(&tally);
                    let _ = writeln!(
                        tsv,
                        "{scene}\t{}\t{label}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{:.1}\t{}",
                        case.label(),
                        wall.id,
                        wall.name,
                        tally.runs,
                        tally.moved,
                        tally.escaped,
                        tally.inside,
                        tally.under,
                        tally.out,
                        tally.stuck,
                        tally.landed,
                        tally.high,
                        tally.highest / 100.0,
                        example.clone().unwrap_or_default()
                    );
                    if tally.escaped > 0 || tally.stuck > 0 || tally.sliding > 0 || tally.high > 0 {
                        lines.push(format!(
                            "  wall {} {} ({} faces, at ({:.0}, {:.0}, {:.0})): {} runs, {} escaped (inside {}, under {}, out {}), {} stuck, {} sliding, {} stood over 30 m (up to {:.1} m); {}",
                            wall.id,
                            wall.name,
                            wall.faces,
                            wall.middle.x,
                            wall.middle.y,
                            wall.middle.z,
                            tally.runs,
                            tally.escaped,
                            tally.inside,
                            tally.under,
                            tally.out,
                            tally.stuck,
                            tally.sliding,
                            tally.high,
                            tally.highest / 100.0,
                            example.unwrap_or_default()
                        ));
                    }
                }
                println!(
                    "W16 {scene} {} {label}: {} walls, {} runs ({} starts inside geometry skipped), {} moved over 10 m, {} escaped (inside {}, under {}, out {}), {} stuck, {} sliding, {} stood over 3 m up, {} over 30 m, the highest stood {:.1} m",
                    case.label(),
                    walls.len(),
                    total.runs,
                    no_start,
                    total.moved,
                    total.escaped,
                    total.inside,
                    total.under,
                    total.out,
                    total.stuck,
                    total.sliding,
                    total.landed,
                    total.high,
                    total.highest / 100.0
                );
                for line in &lines {
                    println!("{line}");
                }
                write_out("runs.tsv", &tsv);
                if total.escaped > 0 {
                    failures.push(format!(
                        "{scene} {} {label}: {} escaped",
                        case.label(),
                        total.escaped
                    ));
                }
            }
        }
    }
    println!("W16 runs: {} failures {failures:?}", failures.len());
    // Under W16_RULE=before (W15's control) an escape is the point.
    if std::env::var("W16_RULE").is_err() {
        assert!(failures.is_empty(), "{failures:?}");
    }
}

/// **The AI's own decisions**: the mission as built, the player idle, every
/// AI ground actor checked every 15 ticks.
fn fight(bytes: &[u8]) {
    let mut failures = Vec::new();
    let ticks: u32 = std::env::var("W16_TICKS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(20_000);
    let cases: Vec<Case> = env_list("W16_CASES")
        .unwrap_or_else(|| vec!["classic".into(), "enhanced".into(), "remade".into()])
        .iter()
        .map(|c| match c.as_str() {
            "classic" => Case::Classic,
            "enhanced" => Case::Enhanced,
            "remade" => Case::Remade,
            other => panic!("W16_CASES: {other}"),
        })
        .collect();
    for scene in scenes() {
        let names = piece_names(bytes, &scene);
        let classic = built_case(bytes, &scene, Case::Classic, &[]);
        let steep: Vec<[Vector3; 3]> = {
            let rt = &classic.runtime;
            let mut support = rt.support.clone();
            support.set_from_above(true);
            support
                .polygons()
                .iter()
                .filter(|p| {
                    let n = unit_normal(p);
                    n.y > 0.0 && n.y < STEEP
                })
                .copied()
                .collect()
        };
        drop(classic);
        let records = remade_records(bytes, &scene);
        for &case in &cases {
            if case == Case::Remade && records.is_empty() {
                continue;
            }
            let mut client = built_case(bytes, &scene, case, &records);
            let rt = &mut client.runtime;
            let footprint = enclosure(&scene, rt);
            set_rule(rt);
            let n = rt.ai.len();
            let starts: Vec<Vector3> = rt.ai.iter().map(|a| a.mech.position).collect();
            let mut travelled = vec![0.0f32; n];
            let mut last: Vec<Vector3> = starts.clone();
            let mut highest = vec![f32::MIN; n];
            let mut on_steep = vec![0u32; n];
            let mut airborne = vec![0u32; n];
            let mut was_supported = vec![true; n];
            let mut escaped: Vec<Option<String>> = vec![None; n];
            let mut below = vec![0u32; n];
            let idle = MechInput::default();
            // **The player shuttled to each AI actor in turn** (unless
            // `W16_SHUTTLE=off`): every 2,000 ticks it is set 120 m from the
            // next living ground actor, on clear ground facing it, so every
            // group meets it and fights (an idle player at its start leaves
            // held groups standing).
            let shuttle = std::env::var("W16_SHUTTLE").map_or(true, |v| v != "off");
            let landing: Option<(usize, u32, u32, usize)> =
                std::env::var("W16_LANDING").ok().and_then(|v| {
                    let f: Vec<usize> =
                        v.split(',').filter_map(|n| n.trim().parse().ok()).collect();
                    (f.len() == 4).then(|| (f[0], f[1] as u32, f[2] as u32, f[3]))
                });
            // `W16_FIGHT_TRACE=i,from,to`: AI slot i every 15 ticks between.
            let trace: Option<(usize, u32, u32)> =
                std::env::var("W16_FIGHT_TRACE").ok().and_then(|v| {
                    let f: Vec<u32> = v.split(',').filter_map(|n| n.trim().parse().ok()).collect();
                    (f.len() == 3).then(|| (f[0] as usize, f[1], f[2]))
                });
            let mut next = 0usize;
            let mut shuttled = 0u32;
            for tick in 0..ticks {
                if shuttle && tick % 2_000 == 0 && n > 0 {
                    for k in 0..n {
                        let i = (next + k) % n;
                        let a = &rt.ai[i];
                        if !mercs_sim::spawn_drop::is_ground_actor(&a.mech) || a.mech.destroyed {
                            continue;
                        }
                        let at = a.mech.position;
                        let mut placed = false;
                        for bearing in 0..8 {
                            let angle = bearing as f32 * std::f32::consts::FRAC_PI_4;
                            let (x, z) =
                                (at.x + 12_000.0 * angle.sin(), at.z + 12_000.0 * angle.cos());
                            let y = rt.support.settling_height(x, z, at.y + 500.0);
                            let heading = (at.x - x).atan2(at.z - z).to_degrees();
                            let keep = rt.pilots[0].mech.clone();
                            place(rt, &keep, Vector3 { x, y, z }, heading);
                            if !inside(rt) {
                                placed = true;
                                break;
                            }
                        }
                        if placed {
                            shuttled += 1;
                            next = i + 1;
                            break;
                        }
                    }
                }
                // `W16_LANDING=i,from,to,collider`: AI slot i every tick
                // between, with the swept segment the runtime asks (from
                // where it stood to where it integrated, lifted by its
                // clearance and lengthened by its extension) against
                // `collider`.
                let watched =
                    landing.filter(|(k, from, to, _)| *k < n && (*from..=*to).contains(&tick));
                let stood = watched.map(|(k, ..)| rt.ai[k].mech.position);
                rt.step(&idle);
                if let (Some((k, _, _, collider)), Some(from)) = (watched, stood) {
                    let m = &rt.ai[k].mech;
                    let clearance = m.spec.vertical_extent - m.spec.rest_height;
                    let a = Vector3 {
                        y: from.y + clearance,
                        ..from
                    };
                    let b = Vector3 {
                        y: m.integrated_position.y + clearance,
                        ..m.integrated_position
                    };
                    let (dx, dy, dz) = (b.x - a.x, b.y - a.y, b.z - a.z);
                    let travel = (dx * dx + dy * dy + dz * dz).sqrt().max(1e-6);
                    let extension = mercs_sim::collision::classic_sweep_extension(
                        dy / travel,
                        m.spec.vertical_extent,
                        m.spec.collision_radius,
                    );
                    let reach = travel + extension;
                    let end = Vector3 {
                        x: a.x + dx / travel * reach,
                        y: a.y + dy / travel * reach,
                        z: a.z + dz / travel * reach,
                    };
                    let hit = mercs_sim::projectiles::segment_hit(
                        a,
                        end,
                        &rt.scenery[collider],
                        &rt.scenery_polygons,
                    );
                    let t = rt.scenery[collider];
                    println!(
                        "    landing AI {k} tick {tick}: from ({:.0}, {:.0}, {:.0}) integrated ({:.0}, {:.0}, {:.0}) now ({:.0}, {:.0}, {:.0}) supported {} velocity ({:.1}, {:.1}, {:.1}); segment y {:.0}..{:.0} (box y {:.0}..{:.0}, z {:.0}..{:.0}) hit {:?}; contact {} partner {:?} power {:?}; the player ({:.0}, {:.0}, {:.0})",
                        from.x,
                        from.y,
                        from.z,
                        m.integrated_position.x,
                        m.integrated_position.y,
                        m.integrated_position.z,
                        m.position.x,
                        m.position.y,
                        m.position.z,
                        m.supported,
                        m.motion_x.velocity,
                        m.motion_y.velocity,
                        m.motion_z.velocity,
                        a.y,
                        end.y,
                        t.min.y,
                        t.max.y,
                        t.min.z,
                        t.max.z,
                        hit.map(|h| (h.distance, h.normal.x, h.normal.y, h.normal.z)),
                        rt.ai[k].collision.consecutive,
                        rt.ai[k].collision.partner,
                        m.power.state,
                        rt.pilots[0].mech.position.x,
                        rt.pilots[0].mech.position.y,
                        rt.pilots[0].mech.position.z
                    );
                }
                if tick % 15 != 0 {
                    continue;
                }
                let enclosures = spawn_clear::enclosures(rt, SpawnClear::Geometry);
                let enclosures: Vec<_> = enclosures
                    .into_iter()
                    .filter(|e| {
                        matches!(e.slot, mercs_sim::mission_runtime::Who::Ai(i) if in_volume(rt, e.collider, &rt.ai[i].mech))
                    })
                    .collect();
                let enclosed: Vec<usize> = enclosures
                    .iter()
                    .filter_map(|e| match e.slot {
                        mercs_sim::mission_runtime::Who::Ai(i) => Some(i),
                        mercs_sim::mission_runtime::Who::Pilot(_) => None,
                    })
                    .collect();
                for i in 0..n {
                    let a = &rt.ai[i];
                    // An actor that cannot move (spa3's scripted nukes' anchors, in
                    // the ice by design: R12's nuke markers) is not checked.
                    if !mercs_sim::spawn_drop::is_ground_actor(&a.mech)
                        || a.mech.destroyed
                        || a.mech.spec.movement <= 0
                    {
                        continue;
                    }
                    let p = a.mech.position;
                    travelled[i] += (p.x - last[i].x).hypot(p.z - last[i].z);
                    last[i] = p;
                    highest[i] = highest[i].max(p.y - starts[i].y);
                    if was_supported[i] && !a.mech.supported {
                        airborne[i] += 1;
                    }
                    was_supported[i] = a.mech.supported;
                    if a.mech.supported
                        && steep
                            .iter()
                            .any(|t| over(t, p.x, p.z) && (plane_y(t, p.x, p.z) - p.y).abs() < 20.0)
                    {
                        on_steep[i] += 1;
                    }
                    below[i] = if under_ground(rt, p) { below[i] + 1 } else { 0 };
                    let out = footprint
                        .as_ref()
                        .is_some_and(|f| !f.iter().any(|t| over(t, p.x, p.z)));
                    let strict = behind(rt, &a.mech);
                    if trace.is_some_and(|(k, from, to)| k == i && (from..=to).contains(&tick)) {
                        println!(
                            "    fight trace AI {i} tick {tick}: ({:.0}, {:.0}, {:.0}) supported {} support {:.0} R12 {} behind {strict:?}",
                            p.x,
                            p.y,
                            p.z,
                            a.mech.supported,
                            rt.support.height_at(p.x, p.z, p.y),
                            enclosed.contains(&i)
                        );
                    }
                    let why = if let Some(e) = enclosures
                        .iter()
                        .find(|e| e.slot == mercs_sim::mission_runtime::Who::Ai(i))
                    {
                        let b = rt.scenery[e.collider];
                        Some(format!(
                            "inside (R12's test: {} #{}, {} x {:.0}..{:.0} y {:.0}..{:.0} z {:.0}..{:.0} m, {:.1} m in)",
                            if b.polygons.is_some() {
                                "under the surface of"
                            } else {
                                "the box"
                            },
                            e.collider,
                            names.get(&e.collider).cloned().unwrap_or_default(),
                            b.min.x / 100.0,
                            b.max.x / 100.0,
                            b.min.y / 100.0,
                            b.max.y / 100.0,
                            b.min.z / 100.0,
                            b.max.z / 100.0,
                            e.depth / 100.0
                        ))
                    } else if let Some((collider, depth)) = strict {
                        Some(format!(
                            "inside (behind collider {collider} {}, {:.1} m under its face)",
                            names.get(&collider).cloned().unwrap_or_default(),
                            depth / 100.0
                        ))
                    } else if below[i] > 3 {
                        Some("under".to_owned())
                    } else if out {
                        Some("out".to_owned())
                    } else {
                        None
                    };
                    if let Some(why) = why
                        && escaped[i].is_none()
                    {
                        escaped[i] = Some(format!(
                            "{why} at tick {tick} at ({:.0}, {:.0}, {:.0})",
                            p.x, p.y, p.z
                        ));
                    }
                }
            }
            let mut tsv = String::new();
            let mut lines = Vec::new();
            let mut count = 0;
            for i in 0..n {
                let a = &rt.ai[i];
                if !mercs_sim::spawn_drop::is_ground_actor(&a.mech) {
                    continue;
                }
                count += u32::from(escaped[i].is_some());
                let line = format!(
                    "AI {i} (class {} t{} m{} j{}): travelled {:.0} m, left the ground {} times, {} samples on a steep face, highest {:.1} m over its start{}{}",
                    a.mech.spec.actor_class,
                    a.mech.spec.tonnage,
                    a.mech.spec.movement,
                    a.mech.spec.jump,
                    travelled[i] / 100.0,
                    airborne[i],
                    on_steep[i],
                    highest[i] / 100.0,
                    if a.mech.destroyed { ", destroyed" } else { "" },
                    escaped[i]
                        .as_ref()
                        .map(|e| format!(", ESCAPED {e}"))
                        .unwrap_or_default()
                );
                let _ = writeln!(tsv, "{scene}\t{}\t{line}", case.label());
                lines.push(line);
            }
            println!(
                "W16 fight {scene} {}: {ticks} ticks, the player shuttled {shuttled} times, {} AI, {count} escaped",
                case.label(),
                lines.len()
            );
            for line in lines {
                println!("  {line}");
            }
            write_out("fight.tsv", &tsv);
            if count > 0 {
                failures.push(format!("{scene} {}: {count} AI escaped", case.label()));
            }
        }
    }
    if std::env::var("W16_RULE").is_err() {
        assert!(failures.is_empty(), "{failures:?}");
    }
}
