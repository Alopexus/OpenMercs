// RULE 126 (ADR 0248): **sig3scn1's pirate DropShip flies the middle of the
// canyon to Nav Alpha** (the owner on checklist 4: "the pirate dropship on
// sig3scn1 scrapes along the canyon wall on it's way to Nav Alpha"; shown the
// line down the canyon's centre: "That's what we'll use."). Archive-backed:
// MERCS_PRJ and MERCS_WORLD_ASSETS_DIR (the folders his flight read, which
// hold sig2's canyon sheets that sig3scn1 places).
use super::*;
use mercs_sim::craft_routes::CraftRoutes;
use mercs_sim::mech::MechInput;
use mercs_sim::movement::Vector3;

/// The scenes, their craft's AI slot and the marker of its leg (the
/// table's rows).
const SCENE: &str = "sig3scn1";
const SIG4: &str = "sig4scn1";
const SLOT: usize = 1;
const NAV_ALPHA: u16 = 0x0100 | 14;
/// Go-direct (state 8).
const GO_DIRECT: i16 = 8;
/// Past his flight's arrival (tick 29,384) and the route's 1.4 s later.
const TICKS: i32 = 31_000;

/// `scene`'s remade sheets, as a recording would carry them.
fn scene_records(bytes: &[u8], scene: &str) -> Vec<RecordedSheet> {
    let (closure, world) = mission(bytes, scene);
    let placement = sheet_collision::place(bytes, &closure, &world, &packages());
    placement
        .records
        .iter()
        .map(|record| RecordedSheet::of(record, sheet_collision::CHUNK_TRIANGLES))
        .collect()
}

/// A flight's header on `scene` in his Catapult under `ruleset` (encoded,
/// then cut back to `version` when that is older), colliding with `sheets`.
fn scene_header(
    bytes: &[u8],
    scene: &str,
    ruleset: mercs_campaign::ruleset::Ruleset,
    version: Option<u16>,
    sheets: &[RecordedSheet],
) -> crate::flight_record::Header {
    let mut header = header(bytes, sheets);
    header.arguments = vec![scene.to_owned(), "--mech".to_owned(), "catapult".to_owned()];
    // His flight's ground relief: recipe 11, the launcher's (a header that
    // names none replays under recipe 1, another floor).
    header.set_relief_recipe(Some(11));
    let mut encoded = mercs_campaign::save::encode_ruleset(&ruleset);
    if let Some(version) = version {
        // A recording made at `version`: its later bytes were never written.
        // The cut is found, not counted: not every version appends a byte
        // (127, 128, 130 and 133 append none), and a byte a version cut
        // from 133 back to 125 lost four bytes too many, into the fields
        // 125 itself reads (2026-12-09, the archive suites). The decoder
        // takes a chunk longer than its version reads and refuses a shorter
        // one: the chunk as `version` wrote it is the shortest it takes.
        encoded[..2].copy_from_slice(&version.to_le_bytes());
        assert!(
            mercs_campaign::save::decode_ruleset(&encoded).is_ok(),
            "the chunk decodes at {version} before the cut"
        );
        while mercs_campaign::save::decode_ruleset(&encoded[..encoded.len() - 1]).is_ok() {
            encoded.pop();
        }
    }
    header.ruleset = crate::flight_record::to_hex(&encoded);
    header
}

/// Ericson's closest point on a triangle: the squared distance from `p`.
fn triangle_distance2(p: [f64; 3], t: &[Vector3; 3]) -> f64 {
    let v = |q: Vector3| [f64::from(q.x), f64::from(q.y), f64::from(q.z)];
    let (a, b, c) = (v(t[0]), v(t[1]), v(t[2]));
    let sub = |x: [f64; 3], y: [f64; 3]| [x[0] - y[0], x[1] - y[1], x[2] - y[2]];
    let dot = |x: [f64; 3], y: [f64; 3]| x[0] * y[0] + x[1] * y[1] + x[2] * y[2];
    let at = |r: [f64; 3]| {
        let d = sub(p, r);
        dot(d, d)
    };
    let (ab, ac, ap) = (sub(b, a), sub(c, a), sub(p, a));
    let (d1, d2) = (dot(ab, ap), dot(ac, ap));
    if d1 <= 0.0 && d2 <= 0.0 {
        return at(a);
    }
    let bp = sub(p, b);
    let (d3, d4) = (dot(ab, bp), dot(ac, bp));
    if d3 >= 0.0 && d4 <= d3 {
        return at(b);
    }
    let vc = d1 * d4 - d3 * d2;
    if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 {
        let s = d1 / (d1 - d3);
        return at([a[0] + s * ab[0], a[1] + s * ab[1], a[2] + s * ab[2]]);
    }
    let cp = sub(p, c);
    let (d5, d6) = (dot(ab, cp), dot(ac, cp));
    if d6 >= 0.0 && d5 <= d6 {
        return at(c);
    }
    let vb = d5 * d2 - d1 * d6;
    if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 {
        let s = d2 / (d2 - d6);
        return at([a[0] + s * ac[0], a[1] + s * ac[1], a[2] + s * ac[2]]);
    }
    let va = d3 * d6 - d5 * d4;
    if va <= 0.0 && (d4 - d3) >= 0.0 && (d5 - d6) >= 0.0 {
        let s = (d4 - d3) / ((d4 - d3) + (d5 - d6));
        let bc = sub(c, b);
        return at([b[0] + s * bc[0], b[1] + s * bc[1], b[2] + s * bc[2]]);
    }
    let d = 1.0 / (va + vb + vc);
    let (s, w) = (vb * d, vc * d);
    at([
        a[0] + ab[0] * s + ac[0] * w,
        a[1] + ab[1] * s + ac[1] * w,
        a[2] + ab[2] * s + ac[2] * w,
    ])
}

/// What one flight of the craft's leg to Nav Alpha showed, metres.
#[derive(Debug)]
struct Leg {
    /// Samples taken on the leg (every 18 ticks, a tenth of a second, in
    /// go-direct to Nav Alpha), and how many had a hull point under the
    /// ground's top.
    samples: usize,
    in_rock: usize,
    /// The nearest any hull point came to a support polygon, from outside.
    nearest: f64,
    /// The lowest hull point over the ground's top under it, at cruise
    /// (the ship under 40 m over the plane, after its descent).
    belly: f64,
    /// Its lowest height over the floor plane at cruise, metres.
    cruise: f64,
    /// The waypoints behind it when the leg ended.
    waypoints_flown: usize,
    /// The tick it reached Nav Alpha (the go-direct order ended).
    arrived: Option<i32>,
}

/// The craft's leg in the mission `header` builds, the player standing.
fn fly(bytes: &[u8], header: crate::flight_record::Header) -> Leg {
    let mut client = built(bytes, header).expect("the mission builds");
    let runtime = &mut client.runtime;
    let model = mercs_assets::chassis_model::geometry_placed(
        bytes,
        "dropz",
        mercs_assets::chassis_model::NEAREST_DETAIL_LEVEL,
        mercs_app::geometry::root_place(runtime),
    );
    // Hull points about 8 m apart over the model's triangles.
    let mut hull: Vec<Vector3> = Vec::new();
    for t in &model.triangles {
        let reach = |dx: f32, dy: f32, dz: f32| dx.hypot(dy).hypot(dz);
        let ab = reach(t[1].x - t[0].x, t[1].y - t[0].y, t[1].z - t[0].z);
        let ac = reach(t[2].x - t[0].x, t[2].y - t[0].y, t[2].z - t[0].z);
        let n = ((ab.max(ac) / 800.0).ceil() as i32).max(1);
        for i in 0..=n {
            for j in 0..=(n - i) {
                let (u, v) = (i as f32 / n as f32, j as f32 / n as f32);
                let w = 1.0 - u - v;
                hull.push(Vector3 {
                    x: t[0].x * w + t[1].x * u + t[2].x * v,
                    y: t[0].y * w + t[1].y * u + t[2].y * v,
                    z: t[0].z * w + t[1].z * u + t[2].z * v,
                });
            }
        }
    }
    let polygons: Vec<[Vector3; 3]> = runtime.support.polygons().to_vec();
    let mut leg = Leg {
        samples: 0,
        in_rock: 0,
        nearest: f64::INFINITY,
        belly: f64::INFINITY,
        cruise: f64::INFINITY,
        waypoints_flown: 0,
        arrived: None,
    };
    let mut on_leg = false;
    for tick in 0..TICKS {
        let _ = runtime.step(&MechInput::default());
        let actor = &runtime.ai[SLOT];
        let going = actor.rules.state == GO_DIRECT && actor.rules.targets.working == NAV_ALPHA;
        if on_leg && !going {
            leg.arrived = Some(runtime.tick);
            break;
        }
        on_leg = going;
        if !going || tick % 18 != 0 {
            continue;
        }
        let mech = &actor.mech;
        let points: Vec<Vector3> = hull.iter().map(|p| mech.body_point(*p)).collect();
        let (lo, hi) = points.iter().fold(
            ([f32::INFINITY; 2], [f32::NEG_INFINITY; 2]),
            |(lo, hi), p| {
                (
                    [lo[0].min(p.x), lo[1].min(p.z)],
                    [hi[0].max(p.x), hi[1].max(p.z)],
                )
            },
        );
        let near: Vec<&[Vector3; 3]> = polygons
            .iter()
            .filter(|t| {
                let margin = 10_000.0;
                t.iter().any(|q| q.x > lo[0] - margin)
                    && t.iter().any(|q| q.x < hi[0] + margin)
                    && t.iter().any(|q| q.z > lo[1] - margin)
                    && t.iter().any(|q| q.z < hi[1] + margin)
            })
            .collect();
        let cruise = mech.position.y < 4_000.0;
        if cruise && tick > 26_000 {
            leg.cruise = leg.cruise.min(f64::from(mech.position.y) / 100.0);
        }
        let mut rock = false;
        for p in &points {
            let over = p.y - runtime.support.height_below(p.x, p.z, 1.0e7);
            if over < 0.0 {
                rock = true;
                continue;
            }
            if cruise {
                leg.belly = leg.belly.min(f64::from(over) / 100.0);
            }
            let at = [f64::from(p.x), f64::from(p.y), f64::from(p.z)];
            for t in &near {
                leg.nearest = leg.nearest.min(triangle_distance2(at, t).sqrt() / 100.0);
            }
        }
        leg.samples += 1;
        leg.in_rock += usize::from(rock);
    }
    leg.waypoints_flown = runtime
        .craft_route_legs
        .iter()
        .find(|l| l.actor == SLOT)
        .map_or(0, |l| l.next);
    leg
}

/// **The DropShip flies the table's waypoints down the canyon under
/// Enhanced, clear of the rock; Classic and a recording made before 126 fly
/// the straight line.** Enhanced over sig3's remade sheets, the player
/// standing: seven waypoints behind it at Nav Alpha (the eighth lies past
/// the marker's arrival circle, so it makes no turn there), no hull point in
/// rock, the nearest sheet 40 m or more, the belly 15 m or more over the
/// ground at cruise, level at its own 26.35 m. sig4scn1 the same, 7 m
/// higher over its own relief. The same mission recorded at version 125 (the rule
/// decodes straight) and under Classic (the original's canyon): no waypoint
/// flown, and the wing in the rock as he saw it.
#[test]
#[ignore = "needs an original MW2.PRJ and the remade sheets; set MERCS_PRJ and MERCS_WORLD_ASSETS_DIR"]
fn sig3_s_dropship_flies_the_middle_of_the_canyon_under_enhanced() {
    let mut env = crate::test_switches::Environment::hold();
    env.set(world_assets::LEVER, "remade");
    env.set(world_assets::SHEETS_LEVER, "relief");
    let bytes = archive();
    let sheets = scene_records(&bytes, SCENE);
    assert!(!sheets.is_empty(), "sig3scn1 places sig2's canyon sheets");
    let enhanced = mercs_campaign::ruleset::Ruleset::ENHANCED;
    assert_eq!(
        mercs_session::rules::FlightRules::of(enhanced).craft_routes,
        CraftRoutes::Routed
    );

    let routed = fly(&bytes, scene_header(&bytes, SCENE, enhanced, None, &sheets));
    println!("Enhanced, routed: {routed:?}");
    // The last waypoint lies past Nav Alpha's arrival circle: the craft
    // reaches the marker on its way to it.
    assert_eq!(
        routed.waypoints_flown, 7,
        "every waypoint flown but the last"
    );
    assert!(routed.arrived.is_some(), "it reaches Nav Alpha");
    assert!(routed.samples > 200, "the leg is sampled");
    assert_eq!(routed.in_rock, 0, "no hull point in rock");
    assert!(routed.nearest >= 40.0, "the nearest sheet 40 m or more");
    assert!(
        routed.belly >= 15.0,
        "the belly 15 m or more over the ground"
    );

    assert!(
        (routed.cruise - 26.35).abs() < 0.05,
        "level at its own cruise"
    );

    // sig4scn1: the same leg, 7 m higher over its own relief's hills.
    let sig4 = scene_records(&bytes, SIG4);
    let lifted = fly(&bytes, scene_header(&bytes, SIG4, enhanced, None, &sig4));
    println!("sig4scn1, routed and lifted: {lifted:?}");
    assert_eq!(lifted.waypoints_flown, 7);
    assert!(lifted.arrived.is_some());
    assert_eq!(lifted.in_rock, 0);
    assert!(lifted.nearest >= 40.0);
    assert!(lifted.belly >= 15.0, "15 m over sig4's hills");
    assert!(
        (lifted.cruise - 33.35).abs() < 0.05,
        "7 m over its own cruise"
    );

    let recorded = fly(
        &bytes,
        scene_header(&bytes, SCENE, enhanced, Some(125), &sheets),
    );
    println!("a recording at 125: {recorded:?}");
    assert_eq!(
        recorded.waypoints_flown, 0,
        "a recording before 126 flies straight"
    );
    assert!(
        recorded.in_rock > 0,
        "and its wing is in the rock, as he saw"
    );

    let classic = mercs_campaign::ruleset::Ruleset::CLASSIC;
    let original = fly(&bytes, scene_header(&bytes, SCENE, classic, None, &[]));
    println!("Classic: {original:?}");
    assert_eq!(original.waypoints_flown, 0, "Classic flies straight");
    assert!(
        original.in_rock > 0,
        "and its wing is in the original's rock"
    );
}
